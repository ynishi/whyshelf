//! Who wrote what the side after holds at each path the rule asks about, between the two
//! sides of a change: [`GitWriters`], the one place Git's facts are told in the words of
//! the domain ([`PathWriters`], [`NotCommits`]).
//!
//! | what the run reads | answer |
//! |---|---|
//! | two directories | [`NotCommits::Directories`]: no history of who wrote what |
//! | the index after | [`NotCommits::NotYetCommitted`] |
//! | two commits, the repository shallow | [`NotCommits::HistoryCutShort`] |
//! | two commits, the one before no ancestor of the one after | [`NotCommits::EndsNotInLine`] |
//! | two commits | for each path, from the listing after (`AfterEntry`) and the commits between (`Git::change_writes`): a link on its way is [`PathWriters::ThroughLink`]; a tree, a gitlink or a conflict is [`PathWriters::NotAFile`]; else every commit that touched the path, and those that left there what the side after holds (the same blob, or for nothing there, a deletion), or [`PathWriters::NoCommit`] when none did |
//!
//! Git is asked only for the paths that are a file, or nothing, after: a run whose every
//! path is a link or no file starts no process. The author of a commit is its email as
//! Git recorded it, when it is UTF-8 and an email ([`AuthorEmail::new`]); otherwise the
//! commit names no author ([`CommitAuthor::Unnamed`]).

use std::collections::BTreeMap;

use whyshelf_core::app::shelf::ChangeWriters;
use whyshelf_core::domain::location::RelPath;
use whyshelf_core::domain::nonempty::NonEmptyVec;
use whyshelf_core::domain::shelf::change_gate::CommitName;
use whyshelf_core::domain::shelf::commits::{AuthorEmail, CommitAuthor};
use whyshelf_core::domain::shelf::committed::{
    ChangeCommits, CommitBy, NotCommits, PathWriters, WriterAsk, WriterAsks,
};

use super::git::{ChangeStatus, ChangeWrites, CommitChanges, GitError};
use super::state::git::{AfterEntry, GitEnds};
use super::state::{ProjectTree, StateError};

/// Who wrote what between the two sides of the tree of the project.
#[derive(Debug, Clone)]
pub struct GitWriters {
    /// The tree the run reads.
    state: ProjectTree,
    /// The file of the map, as the project names it (`.whyshelf/commits.toml`).
    commits_file: RelPath,
}

impl GitWriters {
    /// Who wrote what between the sides `state` reads, the map at `commits_file`.
    pub fn on(state: ProjectTree, commits_file: RelPath) -> Self {
        Self {
            state,
            commits_file,
        }
    }

    /// The path of an ask.
    fn path_of<'a>(&'a self, ask: &'a WriterAsk) -> &'a RelPath {
        match ask {
            WriterAsk::LedgerFile(path) => path,
            WriterAsk::CommitsFile => &self.commits_file,
        }
    }
}

/// Why who wrote what could not be read at all.
#[derive(Debug, thiserror::Error)]
pub enum WritersError {
    /// No `git` can be started.
    #[error("no git can be run here")]
    NoGit,
    /// Git could not be asked.
    #[error(transparent)]
    Git(#[from] GitError),
    /// The listing of the side after could not be read.
    #[error(transparent)]
    State(#[from] StateError),
}

/// The author of a commit, as the rule reads it.
fn author_of(raw: &[u8]) -> CommitAuthor {
    std::str::from_utf8(raw)
        .ok()
        .and_then(AuthorEmail::new)
        .map_or(CommitAuthor::Unnamed, CommitAuthor::Email)
}

/// Whether a mode of Git is that of a regular file (not a link, a gitlink, or nothing).
fn is_regular_file(mode: &str) -> bool {
    matches!(mode, "100644" | "100755")
}

/// The commit `commit` names, or that it names none the domain can hold.
fn commit_name(commit: &str) -> Result<CommitName, GitError> {
    CommitName::new(commit).map_err(|_| GitError::BadName {
        text: commit.to_owned(),
    })
}

/// Who wrote `entry` at the path written `full` (from the top of the work tree), among
/// `commits`. A commit wrote a file only when it left there the blob the side after
/// holds as a regular file: the same blob left as a link is no write of the file.
fn writers_of(
    entry: &AfterEntry,
    full: &[u8],
    commits: &[CommitChanges],
) -> Result<PathWriters, GitError> {
    let mut touched: Vec<CommitBy> = Vec::new();
    let mut wrote_after: Vec<CommitBy> = Vec::new();
    for commit in commits {
        let by = || -> Result<CommitBy, GitError> {
            Ok(CommitBy {
                commit: commit_name(&commit.commit)?,
                author: author_of(&commit.author),
            })
        };
        let mut touches = false;
        let mut wrote = false;
        for change in commit.changes.iter().filter(|change| change.path == full) {
            touches = true;
            wrote |= match entry {
                AfterEntry::Blob(name) => {
                    change.status != ChangeStatus::Deleted
                        && change.dst == name.as_str()
                        && is_regular_file(&change.dst_mode)
                }
                AfterEntry::Absent => change.status == ChangeStatus::Deleted,
                AfterEntry::Linked | AfterEntry::NotAFile => false,
            };
        }
        if touches {
            touched.push(by()?);
        }
        if wrote {
            wrote_after.push(by()?);
        }
    }
    Ok(
        match (
            NonEmptyVec::from_vec(wrote_after),
            NonEmptyVec::from_vec(touched),
        ) {
            (Ok(wrote_after), Ok(touched)) => PathWriters::Wrote {
                wrote_after,
                touched,
            },
            _ => PathWriters::NoCommit,
        },
    )
}

impl ChangeWriters for GitWriters {
    type Error = WritersError;

    async fn writers(&self, asks: &WriterAsks) -> Result<ChangeCommits, WritersError> {
        let Some(states) = self.state.git_states() else {
            return Ok(ChangeCommits::NotCommits(NotCommits::Directories));
        };
        let (before, after) = match states.ends() {
            GitEnds::AfterIndex { .. } => {
                return Ok(ChangeCommits::NotCommits(NotCommits::NotYetCommitted));
            }
            GitEnds::Commits { before, after } => (before, after),
        };
        let mut entries: BTreeMap<WriterAsk, AfterEntry> = BTreeMap::new();
        for ask in asks.iter() {
            entries.insert(ask.clone(), states.after_entry(self.path_of(ask)).await?);
        }
        // Git is asked of the paths that are a file, or nothing, after.
        let asked: Vec<&RelPath> = asks
            .iter()
            .filter(|ask| {
                matches!(
                    entries.get(*ask),
                    Some(AfterEntry::Blob(_) | AfterEntry::Absent)
                )
            })
            .map(|ask| self.path_of(ask))
            .collect();
        let prefix = states.prefix();
        let commits: Vec<CommitChanges> = if asked.is_empty() {
            Vec::new()
        } else {
            match states
                .git()
                .change_writes(before, after, prefix, &asked)
                .await?
            {
                None => return Err(WritersError::NoGit),
                Some(ChangeWrites::Shallow) => {
                    return Ok(ChangeCommits::NotCommits(NotCommits::HistoryCutShort));
                }
                Some(ChangeWrites::NotAncestor) => {
                    return Ok(ChangeCommits::NotCommits(NotCommits::EndsNotInLine));
                }
                Some(ChangeWrites::Commits(commits)) => commits,
            }
        };
        // `answered` takes no failing answer: a failure is kept and told after.
        let mut failed: Option<GitError> = None;
        let answers = asks.answered(|ask| match entries.get(ask) {
            Some(AfterEntry::Linked) => PathWriters::ThroughLink,
            Some(AfterEntry::NotAFile) | None => PathWriters::NotAFile,
            Some(entry) => {
                let mut full = prefix.to_vec();
                full.extend_from_slice(self.path_of(ask).as_str().as_bytes());
                writers_of(entry, &full, &commits).unwrap_or_else(|error| {
                    failed.get_or_insert(error);
                    PathWriters::NoCommit
                })
            }
        });
        match failed {
            Some(error) => Err(error.into()),
            None => Ok(ChangeCommits::Read(answers)),
        }
    }
}

#[cfg(test)]
#[path = "writers_tests.rs"]
mod tests;
