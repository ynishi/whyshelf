//! What the version control leaves out of a clone, of the parts a clone must have:
//! the declaration, the ledger, and the map of who commits under which name when the
//! tree holds one ([`SharingSource`]).
//!
//! ```text
//!   Git::repository        outside / no git  -->  Unasked
//!        | inside
//!   each path asked, walked along its links in the project's tree (look_through_links)
//!        | reached inside the tree             | a link leaves the tree, or leads nowhere
//!        v                                     v
//!   Git::ignored: where it is reached,       LeftOut::BeyondLink (Git is not asked)
//!   and each link entry on the way
//!        v
//!   the first rule that leaves one out  -->  LeftOut::Ignored, or Kept
//! ```
//!
//! | asked | the path Git is asked of |
//! |---|---|
//! | [`Asked::Declaration`] | the declaration's file, where it is reached |
//! | [`Asked::NewRecords`] | a record's name, as the ledger names its files, in the directory where the ledger is reached |
//! | [`Asked::Record`] | each record there that no commit tracks and a rule leaves out ([`Git::ignored_untracked`](super::git::Git)), as Git names it, and each record there that is a link, tracked or not, walked along its links like any path (the reading of the ledger follows it, out of the tree too) |
//! | [`Asked::Commits`] | the map's file, where it is reached, as the declaration's; not asked at all when nothing is at its path (a project with no map has none to share, and `init` writes none) |
//!
//! A path that is tracked is never left out: Git keeps it, whatever a rule says. A
//! link inside the tree is no fault: what it leads to is asked, and the link entry
//! with it, for a clone needs both. A link out of the tree is one, though the
//! repository holds where it leads (the root a subdirectory of the repository): the
//! tree is what is read, and past it nothing is asked.

use std::collections::BTreeSet;

use whyshelf_core::app::shelf::{AtSide, EntryKind, SharingSource, Side, StateRead};
use whyshelf_core::domain::error::ValueError;
use whyshelf_core::domain::location::RelPath;
use whyshelf_core::domain::shelf::sharing::{
    Asked, LeftOut, LinkLeads, PathFound, PathReading, Reached, SharedPart, SharingReading, Unasked,
};

use super::git::{Git, GitError, Repository};
use super::ledger::{is_record, record_file};
use super::state::paths::{Followed, Listed, list_allowed, look_through_links, nothing_allowed};
use super::state::{ProjectTree, StateError};

/// The identity a record is asked by before any is written: the form of a record's
/// name, and no record's.
const TRIAL_RECORD: &str = "00000000-0000-7000-8000-000000000000";

/// The most bytes of the listing of the records a rule leaves out that are read: a
/// ledger of tens of thousands of records lists far less.
const RECORDS_CAP: usize = 64 * 1024 * 1024;

/// What the version control leaves out of the declaration and the ledger of the
/// project: the paths walked in the project's tree, and asked of Git where they are
/// reached.
#[derive(Debug, Clone)]
pub struct GitSharing {
    tree: ProjectTree,
    git: Git,
    /// The declaration's file, as the project names it.
    declaration: RelPath,
    /// The ledger's directory, as the project names it.
    ledger: RelPath,
    /// The file of the map of who commits under which name, as the project names it.
    commits: RelPath,
}

impl GitSharing {
    /// The parts of the project `tree` reads, at `declaration`, `ledger` and `commits`,
    /// asked of `git`.
    pub fn on(
        tree: ProjectTree,
        git: Git,
        declaration: RelPath,
        ledger: RelPath,
        commits: RelPath,
    ) -> Self {
        Self {
            tree,
            git,
            declaration,
            ledger,
            commits,
        }
    }

    /// The ask of the map: none when nothing is at its path (a project with no map has
    /// none to share), else its walk, as the declaration's.
    async fn commits_ask(&self) -> Result<Option<(Asked, Walked)>, StateError> {
        let names = BTreeSet::from([self.commits.clone()]);
        let looked = self
            .tree
            .look(Side::After, &names)
            .await?
            .remove(&self.commits)
            .transpose()?;
        match looked {
            None | Some(AtSide::Absent) => return Ok(None),
            // A link on the way: nothing behind it is nothing to share. A link that
            // cannot be followed (a loop, a place it may not look at) is not known to
            // lead to nothing, so the map is asked about and its walk says the link.
            Some(AtSide::Elsewhere { .. })
                if matches!(
                    nothing_allowed(&self.tree, Side::After, &self.commits).await,
                    Ok(true)
                ) =>
            {
                return Ok(None);
            }
            Some(_) => {}
        }
        let walked = self.walk(&self.commits).await?;
        Ok(Some((Asked::Commits(self.commits.clone()), walked)))
    }

    /// Where `path` is asked of Git, or why it is not ([`walked`]), its links walked in
    /// the project's tree.
    async fn walk(&self, path: &RelPath) -> Result<Walked, StateError> {
        let (followed, links) = look_through_links(&self.tree, Side::After, path).await?;
        Ok(walked(path, came(followed), links))
    }

    /// The asks of the ledger: the place a new record goes, and each record there that
    /// no commit tracks and a rule leaves out. None when no `git` runs.
    async fn ledger_asks(&self) -> Result<Option<Vec<(Asked, Walked)>>, SharingError> {
        let (followed, links) = look_through_links(&self.tree, Side::After, &self.ledger).await?;
        let new_records = Asked::NewRecords(self.ledger.clone());
        let (at, is_dir) = match followed {
            Followed::Reached { at, answer } => (at, matches!(answer, AtSide::Dir)),
            other => {
                let beyond = walked(&self.ledger, came(other), links);
                return Ok(Some(vec![(new_records, beyond)]));
            }
        };
        let trial = record_file(at.as_ref(), TRIAL_RECORD)?;
        // Where the rule is met is the directory the ledger is reached at; the trial's
        // name is no record's and is not told. At the top of the tree (a link to the
        // root) there is no directory to name, and the trial is.
        let reached = match (&at, links.is_empty()) {
            (_, true) => Reached::Itself,
            (Some(dir), false) => Reached::At(dir.clone()),
            (None, false) => Reached::At(trial.clone()),
        };
        let mut paths = vec![(trial, reached)];
        paths.extend(
            links
                .into_iter()
                .map(|link| (link.clone(), Reached::At(link))),
        );
        let mut asks = vec![(new_records, Walked::Asks(paths))];
        // The records are the files of the directory itself; at the top of the tree
        // every file of the project would be listed, and none is a record there.
        let Some(dir) = at.filter(|_| is_dir) else {
            return Ok(Some(asks));
        };
        let Some(listing) = self.git.ignored_untracked(&dir, RECORDS_CAP).await? else {
            return Ok(None);
        };
        // The records a rule leaves out and no commit tracks, and every record that is
        // a link, tracked or not: the reading of the ledger follows a record's link
        // out of the tree too, and a clone cannot. A record that is a plain file and
        // tracked, or not left out, is kept, and is not asked.
        let mut records: BTreeSet<RelPath> = listing.files.into_iter().collect();
        records.extend(self.record_links(&dir).await);
        records.retain(|file| is_record_in(&dir, file));
        for file in records {
            let walked = self.walk(&file).await?;
            asks.push((Asked::Record(file), walked));
        }
        Ok(Some(asks))
    }

    /// The entries of the ledger's directory `dir` (reached in the tree, with no link on
    /// the way) that are links, by their names in the project. A directory that cannot
    /// be listed gives none: the reading of the ledger tells that fault itself.
    async fn record_links(&self, dir: &RelPath) -> Vec<RelPath> {
        match list_allowed(&self.tree, Side::After, dir).await {
            Listed::Entries(entries) => entries
                .named
                .into_iter()
                .filter(|(_, kind)| matches!(kind, EntryKind::Link))
                .map(|(name, _)| name)
                .collect(),
            Listed::Absent | Listed::File | Listed::Untold(_) | Listed::Failed(_) => Vec::new(),
        }
    }
}

/// Whether `file` is a record of the ledger's directory `dir`: an entry of it, not of
/// a directory under it, named as a record is (the reading of the ledger's rule).
fn is_record_in(dir: &RelPath, file: &RelPath) -> bool {
    file.as_str()
        .strip_prefix(dir.as_str())
        .and_then(|rest| rest.strip_prefix('/'))
        .is_some_and(|name| !name.contains('/') && is_record(name))
}

/// Where an ask is asked of Git, or why it is not.
#[derive(Debug)]
enum Walked {
    /// The paths Git is asked of, in order, each with how a rule on it reaches the
    /// ask: the first one a rule leaves out says why the ask is.
    Asks(Vec<(RelPath, Reached)>),
    /// A link on the way leaves the tree, or leads nowhere: nothing is asked.
    Beyond(LeftOut),
}

/// What a walk along the links of a name came to, with where it was reached and not
/// what is there.
enum Came {
    Reached(Option<RelPath>),
    Left,
    Nowhere,
}

/// Where a walk came to: a broken link, a loop, a chain too long and a part on the
/// way that is no directory are one, none a clone can follow.
fn came<A>(followed: Followed<RelPath, A>) -> Came {
    match followed {
        Followed::Reached { at, .. } => Came::Reached(at),
        Followed::Left => Came::Left,
        Followed::Broken | Followed::TooMany => Came::Nowhere,
    }
}

/// Where `path`, walked to `came` through `links`, is asked of Git: where it is
/// reached (the path itself when no link was on the way) and each link entry, or the
/// last link when one leaves the tree or leads nowhere.
fn walked(path: &RelPath, came: Came, mut links: Vec<RelPath>) -> Walked {
    let leads = match came {
        Came::Reached(at) => {
            let mut paths = Vec::new();
            if let Some(to) = at {
                let reached = if links.is_empty() {
                    Reached::Itself
                } else {
                    Reached::At(to.clone())
                };
                paths.push((to, reached));
            }
            paths.extend(
                links
                    .into_iter()
                    .map(|link| (link.clone(), Reached::At(link))),
            );
            return Walked::Asks(paths);
        }
        Came::Left => LinkLeads::Outside,
        Came::Nowhere => LinkLeads::Nowhere,
    };
    match links.pop() {
        Some(link) => Walked::Beyond(LeftOut::BeyondLink { link, leads }),
        // A walk leaves the tree only through a link; were none told, the path is
        // asked as it is.
        None => Walked::Asks(vec![(path.clone(), Reached::Itself)]),
    }
}

/// Why the version control could not be asked what it leaves out.
#[derive(Debug, thiserror::Error)]
pub enum SharingError {
    /// Git is there and could not be asked, or answered in a form not read.
    #[error(transparent)]
    Git(#[from] GitError),
    /// The project's tree could not be looked at.
    #[error(transparent)]
    State(#[from] StateError),
    /// The name of a record could not be made in the ledger's directory.
    #[error("the name of a record cannot be made in the ledger's directory")]
    Name(#[from] ValueError),
}

/// Outside a repository, or with no `git` to run, nothing is asked; a Git that is
/// there and cannot read the repository is an error ([`GitError::Unusable`]), never
/// a repository left unasked. Inside, Git is asked once of every path, in one call.
impl SharingSource for GitSharing {
    type Error = SharingError;

    async fn ignored(&self, parts: &[SharedPart]) -> Result<SharingReading, SharingError> {
        match self.git.repository().await? {
            Repository::Inside => {}
            Repository::Outside => return Ok(SharingReading::Unasked(Unasked::NotARepository)),
            Repository::NoGit => return Ok(SharingReading::Unasked(Unasked::NoVersionControl)),
            Repository::Refused(refusal) => {
                return Err(SharingError::Git(GitError::from(refusal)));
            }
        }
        let mut asks: Vec<(Asked, Walked)> = Vec::new();
        for part in parts {
            match part {
                SharedPart::Declaration => {
                    let walked = self.walk(&self.declaration).await?;
                    asks.push((Asked::Declaration(self.declaration.clone()), walked));
                }
                SharedPart::Ledger => match self.ledger_asks().await? {
                    Some(ledger) => asks.extend(ledger),
                    None => return Ok(SharingReading::Unasked(Unasked::NoVersionControl)),
                },
                SharedPart::Commits => asks.extend(self.commits_ask().await?),
            }
        }
        let questions: Vec<&RelPath> = asks
            .iter()
            .flat_map(|(_, walked)| match walked {
                Walked::Asks(paths) => paths.iter().map(|(path, _)| path).collect(),
                Walked::Beyond(_) => Vec::new(),
            })
            .collect();
        let Some(answers) = self.git.ignored(&questions).await? else {
            return Ok(SharingReading::Unasked(Unasked::NoVersionControl));
        };
        let mut answers = answers.into_iter();
        let mut read = Vec::with_capacity(asks.len());
        for (asked, walked) in asks {
            let found = match walked {
                Walked::Beyond(left_out) => PathFound::LeftOut(left_out),
                Walked::Asks(paths) => {
                    let mut found = PathFound::Kept;
                    for (_, reached) in paths {
                        let Some((_, rule)) = answers.next() else {
                            return Err(GitError::Unreadable {
                                command: "check-ignore",
                            }
                            .into());
                        };
                        if let (PathFound::Kept, Some(rule)) = (&found, rule) {
                            found = PathFound::LeftOut(LeftOut::Ignored { rule, reached });
                        }
                    }
                    found
                }
            };
            read.push(PathReading { asked, found });
        }
        Ok(SharingReading::Read(read))
    }
}
