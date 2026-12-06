//! Tests of [`GitSharing`], of [`Git::repository`] and of the revision read through
//! it: a repository made for each test, its Git kept apart from the person's settings
//! (no global or system configuration, no excludes file of theirs, no repository
//! above the place a test makes).

use std::path::{Path, PathBuf};
use std::time::Duration;

use whyshelf_core::app::shelf::{RevisionSource, SharingSource};
use whyshelf_core::domain::location::RelPath;
use whyshelf_core::domain::shelf::sharing::{
    Asked, LeftOut, LinkLeads, PathFound, PathReading, Reached, SharedPart, SharingReading, Unasked,
};

use super::git::{Git, GitError, Repository};
use super::sharing::{GitSharing, SharingError};
use super::state::ProjectTree;
use super::state::files::FileStates;

fn rel(text: &str) -> RelPath {
    text.parse().unwrap()
}

/// Whether `git` can be run here; a case that needs it passes without it.
pub(super) async fn git_runs() -> bool {
    tokio::process::Command::new("git")
        .arg("--version")
        .output()
        .await
        .is_ok_and(|out| out.status.success())
}

/// A place apart for one test: the project's root `root` (a directory under it, not
/// yet a repository), and the environment every Git of the test runs with.
pub(super) struct Isolated {
    pub(super) tmp: tempfile::TempDir,
    pub(super) root: PathBuf,
    pub(super) env: Vec<(String, String)>,
}

/// The place apart: a global configuration whose excludes file is an empty one of the
/// test's, no system configuration, a home and a configuration directory of the
/// test's, and no repository looked for above the place.
pub(super) async fn isolated_git() -> Isolated {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path().to_path_buf();
    let no_ignore = base.join("no-ignore");
    tokio::fs::write(&no_ignore, "").await.unwrap();
    let config = base.join("gitconfig");
    let excludes = no_ignore.display().to_string().replace('\\', "/");
    tokio::fs::write(&config, format!("[core]\n\texcludesFile = {excludes}\n"))
        .await
        .unwrap();
    tokio::fs::create_dir(base.join("xdg")).await.unwrap();
    let root = base.join("project");
    tokio::fs::create_dir(&root).await.unwrap();
    let text = |path: &Path| path.display().to_string();
    let env = vec![
        ("GIT_CONFIG_GLOBAL".to_owned(), text(&config)),
        ("GIT_CONFIG_NOSYSTEM".to_owned(), "1".to_owned()),
        ("HOME".to_owned(), text(&base)),
        ("XDG_CONFIG_HOME".to_owned(), text(&base.join("xdg"))),
        ("GIT_CEILING_DIRECTORIES".to_owned(), text(&base)),
    ];
    Isolated { tmp, root, env }
}

impl Isolated {
    pub(super) fn env(&self) -> Vec<(&str, &str)> {
        self.env
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect()
    }

    /// The adapter's Git at `root`.
    pub(super) fn git_at(&self, root: &Path) -> Git {
        Git::new(root.to_path_buf()).with_env(&self.env())
    }

    /// The adapter's Git at the project's root.
    pub(super) fn git(&self) -> Git {
        self.git_at(&self.root)
    }

    /// What the version control leaves out of the project at `root`, asked of `git`.
    pub(super) fn sharing_at(&self, root: &Path, git: Git) -> GitSharing {
        GitSharing::on(
            ProjectTree::files(FileStates::new(root.to_path_buf())),
            git,
            rel(".whyshelf/books.toml"),
            rel(".whyshelf/ledger"),
            rel(".whyshelf/commits.toml"),
        )
    }

    pub(super) fn sharing(&self) -> GitSharing {
        self.sharing_at(&self.root, self.git())
    }

    /// Git run on `dir` for the fixture, with no `GIT_*` variable of the caller and
    /// the test's environment: its stdout. It must succeed.
    pub(super) async fn run(&self, dir: &Path, args: &[&str]) -> String {
        let mut command = tokio::process::Command::new("git");
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("GIT_") {
                command.env_remove(&name);
            }
        }
        let out = command
            .envs(self.env.iter().map(|(k, v)| (k, v)))
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(["-c", "core.autocrlf=false"])
            .args(args)
            .output()
            .await
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
        String::from_utf8(out.stdout).unwrap()
    }

    /// A repository at the project's root.
    pub(super) async fn init(&self) {
        self.run(&self.root, &["init", "-q"]).await;
    }

    /// A repository at the project's root with one commit.
    async fn init_with_commit(&self) {
        self.init().await;
        self.run(
            &self.root,
            &["commit", "-q", "--allow-empty", "-m", "first"],
        )
        .await;
    }

    /// The file of the branch `HEAD` names.
    async fn branch_ref(&self) -> PathBuf {
        let name = self.run(&self.root, &["symbolic-ref", "HEAD"]).await;
        self.root.join(".git").join(name.trim())
    }

    /// `text` written at `at` under the project's root, its directories made.
    pub(super) async fn write(&self, at: &str, text: &str) {
        write_at(&self.root, at, text).await;
    }
}

async fn write_at(root: &Path, at: &str, text: &str) {
    let path = root.join(at);
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await.unwrap();
    }
    tokio::fs::write(path, text).await.unwrap();
}

/// A link at `at` under `root` to `target`, as written.
#[cfg(unix)]
async fn link(root: &Path, target: impl AsRef<Path>, at: &str) {
    let path = root.join(at);
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await.unwrap();
    }
    tokio::fs::symlink(target, path).await.unwrap();
}

/// The `git` on the path, by its absolute path, or none.
#[cfg(unix)]
async fn real_git() -> Option<PathBuf> {
    for dir in std::env::split_paths(&std::env::var_os("PATH")?) {
        let path = dir.join("git");
        if let Ok(meta) = tokio::fs::metadata(&path).await {
            // arch-lint: allow(no-sync-io) reason="`meta` is Metadata fetched with `.await`: a pure accessor, no I/O"
            if meta.is_file() {
                return Some(path);
            }
        }
    }
    None
}

/// A script at `dir` that stands in for Git: `body` after the line of the shell.
#[cfg(unix)]
pub(super) async fn stand_in(dir: &Path, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let script = dir.join("git-stand-in");
    tokio::fs::write(&script, format!("#!/bin/sh\n{body}"))
        .await
        .unwrap();
    tokio::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))
        .await
        .unwrap();
    script
}

/// A Git that is the real one but for `check-ignore`, which fails with exit 128.
#[cfg(unix)]
async fn failing_check_ignore(dir: &Path, real: &Path) -> PathBuf {
    let body = format!(
        "case \"$*\" in\n  *check-ignore*) echo 'fatal: cannot check' >&2; exit 128 ;;\nesac\nexec '{}' \"$@\"\n",
        real.display()
    );
    stand_in(dir, &body).await
}

/// What was asked and found, for the declaration and the ledger.
async fn read(sharing: &GitSharing) -> Vec<PathReading> {
    match sharing.ignored(&SharedPart::GATE).await.unwrap() {
        SharingReading::Read(readings) => readings,
        other => panic!("{other:?}"),
    }
}

fn found<'a>(readings: &'a [PathReading], asked: &Asked) -> &'a PathFound {
    readings
        .iter()
        .find(|reading| reading.asked == *asked)
        .map(|reading| &reading.found)
        .unwrap_or_else(|| panic!("{asked:?} not asked: {readings:?}"))
}

/// The rule that leaves an ask out: its file, line and pattern, and where it reached.
fn rule_of(found: &PathFound) -> (String, u32, String, Reached) {
    match found {
        PathFound::LeftOut(LeftOut::Ignored { rule, reached }) => (
            rule.file().as_str().to_owned(),
            rule.line().get(),
            rule.pattern().as_str().to_owned(),
            reached.clone(),
        ),
        other => panic!("{other:?}"),
    }
}

fn asks(readings: &[PathReading]) -> Vec<Asked> {
    readings
        .iter()
        .map(|reading| reading.asked.clone())
        .collect()
}

fn declaration() -> Asked {
    Asked::Declaration(rel(".whyshelf/books.toml"))
}

fn new_records() -> Asked {
    Asked::NewRecords(rel(".whyshelf/ledger"))
}

fn record_name(n: u32) -> String {
    format!("{n:08x}-0000-7000-8000-00000000000a.json")
}

// Where the root is.

#[tokio::test]
async fn outside_a_repository_is_unasked_not_a_repository() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    assert_eq!(iso.git().repository().await.unwrap(), Repository::Outside);
    assert_eq!(
        iso.sharing().ignored(&SharedPart::GATE).await.unwrap(),
        SharingReading::Unasked(Unasked::NotARepository)
    );
}

#[tokio::test]
async fn with_no_git_program_is_unasked_no_version_control() {
    let iso = isolated_git().await;
    let nowhere = iso.tmp.path().join("no-such-git");
    let git = iso.git().with_program(nowhere);
    assert_eq!(git.repository().await.unwrap(), Repository::NoGit);
    assert_eq!(
        iso.sharing_at(&iso.root, git)
            .ignored(&SharedPart::GATE)
            .await
            .unwrap(),
        SharingReading::Unasked(Unasked::NoVersionControl)
    );
}

#[tokio::test]
async fn inside_the_git_dir_is_unasked_not_a_repository() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init().await;
    let inside = iso.root.join(".git");
    assert_eq!(
        iso.git_at(&inside).repository().await.unwrap(),
        Repository::Outside
    );
    assert_eq!(
        iso.sharing_at(&inside, iso.git_at(&inside))
            .ignored(&SharedPart::GATE)
            .await
            .unwrap(),
        SharingReading::Unasked(Unasked::NotARepository)
    );
}

/// A `.git` file naming a directory that is not there: Git says it is no repository,
/// without the words of a search that found none.
pub(super) async fn broken_gitdir(iso: &Isolated) {
    let nowhere = iso.tmp.path().join("nowhere");
    iso.write(".git", &format!("gitdir: {}\n", nowhere.display()))
        .await;
}

#[tokio::test]
async fn a_broken_gitdir_file_is_an_error_not_outside() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    broken_gitdir(&iso).await;
    let asked = iso.sharing().ignored(&SharedPart::GATE).await;
    assert!(
        matches!(asked, Err(SharingError::Git(GitError::Unusable { .. }))),
        "{asked:?}"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_git_that_refuses_the_repository_is_an_error_not_outside() {
    let iso = isolated_git().await;
    let program = stand_in(
        iso.tmp.path(),
        "echo \"fatal: detected dubious ownership in repository at '$PWD'\" >&2\nexit 128\n",
    )
    .await;
    let git = iso.git().with_program(program);
    let asked = iso
        .sharing_at(&iso.root, git)
        .ignored(&SharedPart::GATE)
        .await;
    match asked {
        Err(SharingError::Git(GitError::Unusable { stderr })) => {
            assert!(stderr.contains("dubious ownership"), "{stderr}");
        }
        other => panic!("{other:?}"),
    }
}

/// Git's words of a search that found no repository, after a warning line (a
/// settings file it cannot read): outside, not a repository it cannot read.
#[cfg(unix)]
#[tokio::test]
async fn no_repository_found_after_a_warning_line_is_outside() {
    let iso = isolated_git().await;
    let program = stand_in(
        iso.tmp.path(),
        "echo \"warning: unable to access '$HOME/.config/git/attributes': Permission denied\" >&2\necho \"fatal: not a git repository (or any of the parent directories): .git\" >&2\nexit 128\n",
    )
    .await;
    let git = iso.git().with_program(program);
    assert!(
        matches!(git.repository().await, Ok(Repository::Outside)),
        "{:?}",
        git.repository().await
    );
    let asked = iso
        .sharing_at(&iso.root, git)
        .ignored(&SharedPart::GATE)
        .await
        .unwrap();
    assert_eq!(asked, SharingReading::Unasked(Unasked::NotARepository));
}

// The revision, read through `Git::repository`.

#[tokio::test]
async fn revision_in_a_repository_git_cannot_read_is_an_error() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    broken_gitdir(&iso).await;
    let revision = iso.git().revision().await;
    assert!(
        matches!(revision, Err(GitError::Unusable { .. })),
        "{revision:?}"
    );
}

#[tokio::test]
async fn revision_before_the_first_commit_is_none() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init().await;
    assert_eq!(iso.git().revision().await.unwrap(), None);
}

/// An unborn branch with a ref under its name (`refs/heads/trunk/feature` while
/// `HEAD` names `refs/heads/trunk`): `for-each-ref` lists the one under it, and the
/// branch is still unborn.
#[tokio::test]
async fn revision_of_an_unborn_branch_with_a_ref_under_its_name_is_none() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init().await;
    let root = &iso.root;
    iso.run(root, &["symbolic-ref", "HEAD", "refs/heads/side"])
        .await;
    iso.run(root, &["commit", "-q", "--allow-empty", "-m", "first"])
        .await;
    iso.run(
        root,
        &["update-ref", "refs/heads/trunk/feature", "refs/heads/side"],
    )
    .await;
    iso.run(root, &["symbolic-ref", "HEAD", "refs/heads/trunk"])
        .await;
    assert_eq!(iso.git().revision().await.unwrap(), None);
}

#[tokio::test]
async fn revision_outside_a_repository_is_none() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    assert_eq!(iso.git().revision().await.unwrap(), None);
}

#[tokio::test]
async fn revision_with_a_corrupt_branch_ref_is_an_error() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init_with_commit().await;
    tokio::fs::write(iso.branch_ref().await, "not-a-hash\n")
        .await
        .unwrap();
    let revision = iso.git().revision().await;
    assert!(
        matches!(revision, Err(GitError::Unusable { .. })),
        "{revision:?}"
    );
}

/// A branch ref no one may read. Run as the superuser, every file can be read, so
/// the case is not checked there (nor where the file is read though closed).
#[cfg(unix)]
#[tokio::test]
async fn revision_with_an_unreadable_branch_ref_is_an_error() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init_with_commit().await;
    let branch = iso.branch_ref().await;
    let owner = tokio::fs::metadata(&branch).await.unwrap();
    // arch-lint: allow(no-sync-io) reason="`owner` is Metadata fetched with `.await`: a pure accessor, no I/O"
    if owner.uid() == 0 {
        eprintln!("not checked: run as the superuser, who reads every file");
        return;
    }
    tokio::fs::set_permissions(&branch, std::fs::Permissions::from_mode(0o000))
        .await
        .unwrap();
    if tokio::fs::read(&branch).await.is_ok() {
        tokio::fs::set_permissions(&branch, std::fs::Permissions::from_mode(0o644))
            .await
            .unwrap();
        eprintln!("not checked: a closed file is still read here");
        return;
    }
    let revision = iso.git().revision().await;
    tokio::fs::set_permissions(&branch, std::fs::Permissions::from_mode(0o644))
        .await
        .unwrap();
    assert!(
        matches!(revision, Err(GitError::Unusable { .. })),
        "{revision:?}"
    );
}

#[tokio::test]
async fn revision_with_corrupt_packed_refs_is_an_error() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init_with_commit().await;
    iso.run(&iso.root, &["pack-refs", "--all"]).await;
    iso.write(".git/packed-refs", "this is no line of packed refs\n")
        .await;
    let revision = iso.git().revision().await;
    assert!(
        matches!(revision, Err(GitError::Unusable { .. })),
        "{revision:?}"
    );
}

#[tokio::test]
async fn revision_with_a_born_head_is_its_object_name() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init_with_commit().await;
    let head = iso.run(&iso.root, &["rev-parse", "HEAD"]).await;
    let revision = iso.git().revision().await.unwrap().unwrap();
    assert_eq!(revision.as_str(), head.trim());
}

// Links.

#[cfg(unix)]
#[tokio::test]
async fn a_whyshelf_dir_linked_inside_the_tree_is_asked_where_it_leads_and_kept() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init().await;
    iso.write("conf/ws/books.toml", "[books]\n").await;
    link(&iso.root, "conf/ws", ".whyshelf").await;
    let readings = read(&iso.sharing()).await;
    assert_eq!(asks(&readings), [declaration(), new_records()]);
    for reading in &readings {
        assert_eq!(reading.found, PathFound::Kept, "{reading:?}");
    }
}

#[cfg(unix)]
#[tokio::test]
async fn a_rule_on_where_an_inside_link_leads_is_named_at_that_path() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init().await;
    iso.write("conf/ws/books.toml", "[books]\n").await;
    link(&iso.root, "conf/ws", ".whyshelf").await;
    iso.write(".gitignore", "conf/\n").await;
    let readings = read(&iso.sharing()).await;
    assert_eq!(
        rule_of(found(&readings, &declaration())),
        (
            ".gitignore".to_owned(),
            1,
            "conf/".to_owned(),
            Reached::At(rel("conf/ws/books.toml"))
        )
    );
    // The ledger is not there yet: the rule is met at the directory it would be in.
    assert_eq!(
        rule_of(found(&readings, &new_records())).3,
        Reached::At(rel("conf/ws/ledger"))
    );
}

#[cfg(unix)]
#[tokio::test]
async fn an_ignored_link_entry_is_left_out() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init().await;
    iso.write("conf/ws/books.toml", "[books]\n").await;
    link(&iso.root, "conf/ws", ".whyshelf").await;
    // A link is no directory to Git: a pattern of a file names it.
    iso.write(".gitignore", "/.whyshelf\n").await;
    let readings = read(&iso.sharing()).await;
    for asked in [declaration(), new_records()] {
        assert_eq!(
            rule_of(found(&readings, &asked)),
            (
                ".gitignore".to_owned(),
                1,
                "/.whyshelf".to_owned(),
                Reached::At(rel(".whyshelf"))
            )
        );
    }
}

#[tokio::test]
async fn a_rule_on_the_path_itself_is_reached_itself() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init().await;
    iso.write(".whyshelf/books.toml", "[books]\n").await;
    iso.write(".gitignore", ".whyshelf/books.toml\n").await;
    let readings = read(&iso.sharing()).await;
    assert_eq!(rule_of(found(&readings, &declaration())).3, Reached::Itself);
    assert_eq!(*found(&readings, &new_records()), PathFound::Kept);
}

#[cfg(unix)]
#[tokio::test]
async fn a_whyshelf_dir_linked_out_of_the_tree_is_beyond_link_outside_and_git_is_not_asked() {
    if !git_runs().await {
        return;
    }
    let Some(real) = real_git().await else {
        eprintln!("not checked: no git found on the path");
        return;
    };
    let iso = isolated_git().await;
    iso.init().await;
    let elsewhere = iso.tmp.path().join("elsewhere/ws");
    write_at(&elsewhere, "books.toml", "[books]\n").await;
    link(&iso.root, &elsewhere, ".whyshelf").await;
    // Were `check-ignore` run, the reading would fail.
    let program = failing_check_ignore(iso.tmp.path(), &real).await;
    let sharing = iso.sharing_at(&iso.root, iso.git().with_program(program));
    let readings = read(&sharing).await;
    let beyond = PathFound::LeftOut(LeftOut::BeyondLink {
        link: rel(".whyshelf"),
        leads: LinkLeads::Outside,
    });
    assert_eq!(asks(&readings), [declaration(), new_records()]);
    for reading in &readings {
        assert_eq!(reading.found, beyond, "{reading:?}");
    }
}

#[cfg(unix)]
#[tokio::test]
async fn a_broken_link_is_beyond_link_nowhere() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init().await;
    link(&iso.root, "conf/nothing", ".whyshelf").await;
    let readings = read(&iso.sharing()).await;
    assert_eq!(
        *found(&readings, &declaration()),
        PathFound::LeftOut(LeftOut::BeyondLink {
            link: rel(".whyshelf"),
            leads: LinkLeads::Nowhere,
        })
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_link_loop_is_beyond_link_nowhere() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init().await;
    link(&iso.root, "b", "a").await;
    link(&iso.root, "a", "b").await;
    link(&iso.root, "a", ".whyshelf").await;
    let readings = read(&iso.sharing()).await;
    for asked in [declaration(), new_records()] {
        assert!(
            matches!(
                found(&readings, &asked),
                PathFound::LeftOut(LeftOut::BeyondLink {
                    leads: LinkLeads::Nowhere,
                    ..
                })
            ),
            "{readings:?}"
        );
    }
}

/// The root a subdirectory of the repository, its whyshelf directory a link to
/// another part of the repository: the tree read is the root's, so the link leaves
/// it, though Git holds where it leads.
#[cfg(unix)]
#[tokio::test]
async fn a_link_out_of_a_subdirectory_root_into_the_repository_is_beyond_link_outside() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init().await;
    iso.write("shared/ws/books.toml", "[books]\n").await;
    let sub = iso.root.join("sub");
    link(&sub, "../shared/ws", ".whyshelf").await;
    let readings = read(&iso.sharing_at(&sub, iso.git_at(&sub))).await;
    assert_eq!(
        *found(&readings, &declaration()),
        PathFound::LeftOut(LeftOut::BeyondLink {
            link: rel(".whyshelf"),
            leads: LinkLeads::Outside,
        })
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_ledger_dir_linked_inside_lists_ignored_records_where_it_leads() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init().await;
    iso.write(".whyshelf/books.toml", "[books]\n").await;
    let record = format!("store/ledger/{}", record_name(1));
    iso.write(&record, "{}\n").await;
    // Neither is a record: one is no `.json`, one is under a directory of the ledger.
    iso.write("store/ledger/notes.txt", "x\n").await;
    iso.write(&format!("store/ledger/old/{}", record_name(2)), "{}\n")
        .await;
    link(&iso.root, "../store/ledger", ".whyshelf/ledger").await;
    iso.write(".gitignore", "store/\n").await;
    let readings = read(&iso.sharing()).await;
    assert_eq!(
        asks(&readings),
        [declaration(), new_records(), Asked::Record(rel(&record))]
    );
    assert_eq!(*found(&readings, &declaration()), PathFound::Kept);
    assert_eq!(
        rule_of(found(&readings, &new_records())),
        (
            ".gitignore".to_owned(),
            1,
            "store/".to_owned(),
            Reached::At(rel("store/ledger"))
        )
    );
    assert_eq!(
        rule_of(found(&readings, &Asked::Record(rel(&record)))).3,
        Reached::Itself
    );
}

// Rules.

#[tokio::test]
async fn a_whyshelf_dir_rule_leaves_out_the_declaration_and_the_ledger_with_file_line_pattern() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init().await;
    iso.write(".whyshelf/books.toml", "[books]\n").await;
    iso.write(".gitignore", ".whyshelf/\n").await;
    let readings = read(&iso.sharing()).await;
    // The ledger is not there yet: a record written now would be left out.
    assert_eq!(asks(&readings), [declaration(), new_records()]);
    for asked in [declaration(), new_records()] {
        assert_eq!(
            rule_of(found(&readings, &asked)),
            (
                ".gitignore".to_owned(),
                1,
                ".whyshelf/".to_owned(),
                Reached::Itself
            )
        );
    }
}

#[tokio::test]
async fn only_the_ledger_left_out() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init().await;
    iso.write(".whyshelf/books.toml", "[books]\n").await;
    tokio::fs::create_dir_all(iso.root.join(".whyshelf/ledger"))
        .await
        .unwrap();
    iso.write(".gitignore", ".whyshelf/ledger/\n").await;
    let readings = read(&iso.sharing()).await;
    assert_eq!(*found(&readings, &declaration()), PathFound::Kept);
    assert_eq!(
        rule_of(found(&readings, &new_records())).2,
        ".whyshelf/ledger/"
    );
}

#[tokio::test]
async fn a_negated_rule_keeps_the_declaration() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init().await;
    iso.write(".whyshelf/books.toml", "[books]\n").await;
    iso.write(".gitignore", ".whyshelf/*\n!.whyshelf/books.toml\n")
        .await;
    let readings = read(&iso.sharing()).await;
    assert_eq!(*found(&readings, &declaration()), PathFound::Kept);
    assert_eq!(
        rule_of(found(&readings, &new_records())),
        (
            ".gitignore".to_owned(),
            1,
            ".whyshelf/*".to_owned(),
            Reached::Itself
        )
    );
}

#[tokio::test]
async fn a_tracked_record_matching_a_rule_is_kept_and_an_untracked_one_is_not() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init().await;
    iso.write(".whyshelf/books.toml", "[books]\n").await;
    let tracked = format!(".whyshelf/ledger/{}", record_name(1));
    let untracked = format!(".whyshelf/ledger/{}", record_name(2));
    iso.write(&tracked, "{}\n").await;
    iso.write(&untracked, "{}\n").await;
    iso.write(".gitignore", ".whyshelf/ledger/\n").await;
    // The fixture puts one in the index past the rule.
    iso.run(&iso.root, &["add", "-f", &tracked]).await;
    let readings = read(&iso.sharing()).await;
    assert_eq!(
        asks(&readings),
        [declaration(), new_records(), Asked::Record(rel(&untracked))]
    );
    assert_eq!(
        rule_of(found(&readings, &Asked::Record(rel(&untracked)))).2,
        ".whyshelf/ledger/"
    );
}

#[tokio::test]
async fn a_record_not_ignored_and_not_committed_is_kept() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init().await;
    iso.write(".whyshelf/books.toml", "[books]\n").await;
    iso.write(&format!(".whyshelf/ledger/{}", record_name(1)), "{}\n")
        .await;
    let readings = read(&iso.sharing()).await;
    // Only a record a rule leaves out, or a link, is asked of one by one.
    assert_eq!(asks(&readings), [declaration(), new_records()]);
    for reading in &readings {
        assert_eq!(reading.found, PathFound::Kept, "{reading:?}");
    }
}

/// A record that is a link out of the tree, committed: the reading of the ledger
/// follows it, a clone cannot.
#[cfg(unix)]
#[tokio::test]
async fn a_committed_record_that_links_out_of_the_tree_is_beyond_link_outside() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init().await;
    iso.write(".whyshelf/books.toml", "[books]\n").await;
    let elsewhere = iso.tmp.path().join("elsewhere");
    write_at(&elsewhere, &record_name(1), "{}\n").await;
    let record = format!(".whyshelf/ledger/{}", record_name(1));
    let target = elsewhere.join(record_name(1));
    link(&iso.root, &target, &record).await;
    iso.run(&iso.root, &["add", "-A"]).await;
    iso.run(&iso.root, &["commit", "-q", "-m", "one"]).await;
    let readings = read(&iso.sharing()).await;
    let asked = Asked::Record(rel(&record));
    assert_eq!(
        asks(&readings),
        [declaration(), new_records(), asked.clone()]
    );
    assert_eq!(
        *found(&readings, &asked),
        PathFound::LeftOut(LeftOut::BeyondLink {
            link: rel(&record),
            leads: LinkLeads::Outside,
        })
    );
    assert_eq!(*found(&readings, &declaration()), PathFound::Kept);
    assert_eq!(*found(&readings, &new_records()), PathFound::Kept);
}

/// A record that is a link to a path of the tree a rule leaves out, the link
/// committed: what it leads to is asked, and the rule there is named.
#[cfg(unix)]
#[tokio::test]
async fn a_committed_record_that_links_to_an_ignored_path_is_left_out_by_that_rule() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init().await;
    iso.write(".whyshelf/books.toml", "[books]\n").await;
    iso.write(".gitignore", "store/\n").await;
    iso.write("store/one.json", "{}\n").await;
    let record = format!(".whyshelf/ledger/{}", record_name(1));
    link(&iso.root, "../../store/one.json", &record).await;
    iso.run(&iso.root, &["add", "-A"]).await;
    iso.run(&iso.root, &["commit", "-q", "-m", "one"]).await;
    let readings = read(&iso.sharing()).await;
    let asked = Asked::Record(rel(&record));
    assert_eq!(
        asks(&readings),
        [declaration(), new_records(), asked.clone()]
    );
    assert_eq!(
        rule_of(found(&readings, &asked)),
        (
            ".gitignore".to_owned(),
            1,
            "store/".to_owned(),
            Reached::At(rel("store/one.json"))
        )
    );
    assert_eq!(*found(&readings, &new_records()), PathFound::Kept);
}

#[tokio::test]
async fn a_rule_of_info_exclude_is_named() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init().await;
    iso.write(".whyshelf/books.toml", "[books]\n").await;
    iso.write(".git/info/exclude", ".whyshelf/\n").await;
    let readings = read(&iso.sharing()).await;
    let (file, line, pattern, _) = rule_of(found(&readings, &declaration()));
    assert!(file.ends_with("info/exclude"), "{file}");
    assert_eq!((line, pattern.as_str()), (1, ".whyshelf/"));
}

#[tokio::test]
async fn a_rule_of_the_global_excludes_file_is_named() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init().await;
    iso.write(".whyshelf/books.toml", "[books]\n").await;
    tokio::fs::write(
        iso.tmp.path().join("no-ignore"),
        "# kept apart\n.whyshelf/\n",
    )
    .await
    .unwrap();
    let readings = read(&iso.sharing()).await;
    let (file, line, pattern, _) = rule_of(found(&readings, &declaration()));
    assert!(file.ends_with("no-ignore"), "{file}");
    assert_eq!((line, pattern.as_str()), (2, ".whyshelf/"));
}

#[tokio::test]
async fn new_records_are_asked_as_the_ledger_directory_and_answered_as_asked() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init().await;
    iso.write(".whyshelf/books.toml", "[books]\n").await;
    iso.write(".gitignore", "*.json\n").await;
    let readings = read(&iso.sharing()).await;
    assert_eq!(asks(&readings), [declaration(), new_records()]);
    assert_eq!(*found(&readings, &declaration()), PathFound::Kept);
    // The rule is met by a record's name; the name asked by is in no answer.
    assert_eq!(
        rule_of(found(&readings, &new_records())),
        (
            ".gitignore".to_owned(),
            1,
            "*.json".to_owned(),
            Reached::Itself
        )
    );
    let told = format!("{readings:?}");
    assert!(!told.contains("00000000-0000"), "{told}");
}

#[tokio::test]
async fn a_negation_only_match_is_kept_though_check_ignore_exits_0() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init().await;
    iso.write(".whyshelf/books.toml", "[books]\n").await;
    iso.write(".gitignore", "!.whyshelf/books.toml\n").await;
    let path = rel(".whyshelf/books.toml");
    assert_eq!(
        iso.git().ignored(&[&path]).await.unwrap(),
        Some(vec![(path.clone(), None)])
    );
    let readings = read(&iso.sharing()).await;
    assert_eq!(*found(&readings, &declaration()), PathFound::Kept);
}

/// A path holding `*`, `?` or `[...]`, or starting with `:`, is asked as itself: a
/// rule on another path does not leave it out (`:ab` is not `ab`), and a rule on it
/// does.
#[tokio::test]
async fn a_path_with_glob_characters_or_a_leading_colon_is_asked_as_itself() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init().await;
    iso.write(".gitignore", "ab\n/:x\n").await;
    let paths: Vec<RelPath> = [":ab", ":(top)ab", "a*", "a?", "a[b]", ":x", "ab"]
        .into_iter()
        .map(rel)
        .collect();
    let asked: Vec<&RelPath> = paths.iter().collect();
    let answers = iso.git().ignored(&asked).await.unwrap().unwrap();
    let named: Vec<(&str, Option<&str>)> = answers
        .iter()
        .map(|(path, rule)| {
            (
                path.as_str(),
                rule.as_ref().map(|rule| rule.pattern().as_str()),
            )
        })
        .collect();
    assert_eq!(
        named,
        [
            (":ab", None),
            (":(top)ab", None),
            ("a*", None),
            ("a?", None),
            ("a[b]", None),
            (":x", Some("/:x")),
            ("ab", Some("ab")),
        ]
    );
}

#[cfg(unix)]
#[tokio::test]
async fn check_ignore_failing_is_an_error() {
    if !git_runs().await {
        return;
    }
    let Some(real) = real_git().await else {
        eprintln!("not checked: no git found on the path");
        return;
    };
    let iso = isolated_git().await;
    iso.init().await;
    iso.write(".whyshelf/books.toml", "[books]\n").await;
    let program = failing_check_ignore(iso.tmp.path(), &real).await;
    let asked = iso
        .sharing_at(&iso.root, iso.git().with_program(program))
        .ignored(&SharedPart::GATE)
        .await;
    assert!(
        matches!(
            asked,
            Err(SharingError::Git(GitError::Failed {
                command: "check-ignore",
                ..
            }))
        ),
        "{asked:?}"
    );
}

/// More paths than a pipe holds, each answered: the paths are written while the
/// answers are read, so neither side waits on the other for ever.
#[tokio::test]
async fn a_large_fed_input_does_not_block() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init().await;
    iso.write(".gitignore", "*.json\n").await;
    let paths: Vec<RelPath> = (0..3200)
        .map(|n| rel(&format!(".whyshelf/ledger/{}", record_name(n))))
        .collect();
    let asked: Vec<&RelPath> = paths.iter().collect();
    let git = iso.git().with_timeout(Duration::from_secs(10));
    let answers = git.ignored(&asked).await.unwrap().unwrap();
    assert_eq!(answers.len(), paths.len());
    for ((path, rule), asked) in answers.iter().zip(&paths) {
        assert_eq!(path, asked);
        let rule = rule.as_ref().unwrap();
        assert_eq!(rule.pattern().as_str(), "*.json");
    }
}

// The map of who commits under which name.

fn commits() -> Asked {
    Asked::Commits(rel(".whyshelf/commits.toml"))
}

#[tokio::test]
async fn an_untracked_map_a_rule_leaves_out_is_left_out_with_its_rule() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init().await;
    iso.write(".whyshelf/commits.toml", "keepers = []\n").await;
    iso.write(".gitignore", "*.toml\n").await;
    let readings = read(&iso.sharing()).await;
    assert_eq!(asks(&readings), [declaration(), new_records(), commits()]);
    assert_eq!(
        rule_of(found(&readings, &commits())),
        (
            ".gitignore".to_owned(),
            1,
            "*.toml".to_owned(),
            Reached::Itself
        )
    );
}

#[tokio::test]
async fn a_tracked_map_is_kept_whatever_the_rule() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init().await;
    iso.write(".whyshelf/commits.toml", "keepers = []\n").await;
    iso.run(&iso.root, &["add", ".whyshelf/commits.toml"]).await;
    iso.write(".gitignore", "*.toml\n").await;
    let readings = read(&iso.sharing()).await;
    assert_eq!(*found(&readings, &commits()), PathFound::Kept);
}

#[tokio::test]
async fn with_no_map_nothing_of_it_is_asked() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init().await;
    iso.write(".whyshelf/books.toml", "[books]\n").await;
    iso.write(".gitignore", "*.toml\n").await;
    let readings = read(&iso.sharing()).await;
    // As `init` asks, before it writes any map: no ask more.
    assert_eq!(asks(&readings), [declaration(), new_records()]);
}
