//! Tests of [`GitWriters`] on repositories made for each test: who wrote what the side
//! after holds, through merges, rebases, deletions, root commits and links; the ends
//! whose history cannot be read; and the paths read as written.

use std::collections::BTreeSet;

use uuid::Uuid;
use whyshelf_core::app::shelf::ChangeWriters;
use whyshelf_core::domain::actor::{Actor, Attribution};
use whyshelf_core::domain::id::EntityId;
use whyshelf_core::domain::location::RelPath;
use whyshelf_core::domain::nonempty::{NonBlank, NonEmptySet, NonEmptyVec};
use whyshelf_core::domain::shelf::commits::{
    CommitAuthor, CommitRule, CommitsDecl, CommitsFile, IdentityDecl,
};
use whyshelf_core::domain::shelf::committed::{
    ChangeCommits, CommitBy, CommittedAsk, CommittedLedger, NotCommits, PathWriters, RecordFiles,
    WriterAsk, WriterAsks,
};
use whyshelf_core::domain::shelf::ledger::changes::RecordChanges;
use whyshelf_core::domain::shelf::ledger::{JudgedAt, JudgementId, Record, Revocation};
use whyshelf_core::domain::shelf::stored::{StoredContent, StoredName};

use super::super::git::{ChangeStatus, ChangeWrites, Git};
#[cfg(unix)]
use super::super::sharing_tests::stand_in;
use super::super::sharing_tests::{Isolated, git_runs, isolated_git};
use super::super::state::files::FileStates;
use super::super::state::git::GitStates;
use super::super::state::{GitAfter, ProjectTree};
use super::GitWriters;

const RECORD: &str = ".whyshelf/ledger/01a1c3ab-b4ed-73a3-b256-57a0410ebfa4.json";
const MAP: &str = ".whyshelf/commits.toml";
const ANA: &str = "ana@example.org";
const AGENT: &str = "agent@example.org";

fn rel(text: &str) -> RelPath {
    text.parse().unwrap()
}

/// Git on the project's root as `email`, in the test's environment: whether it
/// succeeded, and its stdout.
async fn git_as(iso: &Isolated, email: &str, args: &[&str]) -> (bool, String) {
    let mut command = tokio::process::Command::new("git");
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            command.env_remove(&name);
        }
    }
    let out = command
        .envs(iso.env.iter().map(|(k, v)| (k, v)))
        .arg("-C")
        .arg(&iso.root)
        .args(["-c", "user.name=t", "-c"])
        .arg(format!("user.email={email}"))
        .args(["-c", "core.autocrlf=false", "-c", "init.defaultBranch=main"])
        .args(args)
        .output()
        .await
        .unwrap();
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).trim().to_owned(),
    )
}

async fn git(iso: &Isolated, args: &[&str]) -> String {
    let (ok, out) = git_as(iso, "t@example.com", args).await;
    assert!(ok, "git {args:?}");
    out
}

/// Everything written, committed by `email`; the commit's name.
async fn commit_as(iso: &Isolated, email: &str, message: &str) -> String {
    git(iso, &["add", "-A"]).await;
    let (ok, _) = git_as(
        iso,
        email,
        &["commit", "-q", "--allow-empty", "-m", message],
    )
    .await;
    assert!(ok, "commit {message}");
    git(iso, &["rev-parse", "HEAD"]).await
}

/// A repository on the branch `main` with one commit by the keeper, ana: the map and
/// the declaration. Its name.
async fn base(iso: &Isolated) -> String {
    git(iso, &["init", "-q"]).await;
    iso.write(MAP, "keepers = [\"ana\"]\n").await;
    iso.write(".whyshelf/books.toml", "[books]\n").await;
    commit_as(iso, ANA, "base").await
}

async fn writers_to(iso: &Isolated, since: &str, until: GitAfter) -> GitWriters {
    let states = GitStates::open(iso.root.clone(), since, &until)
        .await
        .unwrap();
    GitWriters::on(ProjectTree::git(states), rel(MAP))
}

fn jid(n: u128) -> JudgementId {
    let bits = (n & 0x0fff_ffff_ffff_ffff) | (0x7u128 << 76) | (0b10u128 << 62);
    JudgementId::new(EntityId::new(Uuid::from_u128(bits)).unwrap())
}

/// A record whose identity is told by `n`.
fn new_record(n: u128) -> Record {
    Record::Revocation(Revocation::new(
        jid(n),
        NonEmptySet::from_set(BTreeSet::from([jid(1)])).unwrap(),
        Attribution::one(Actor::new("ana").unwrap()),
        JudgedAt::new(1_700_000_000_000),
        NonBlank::new("wrong file").unwrap(),
    ))
}

/// A map whose rule has ana as its one identity, its content named `stored`.
fn map_at(stored: &str) -> CommitsFile {
    let decl = CommitsDecl {
        keepers: vec!["ana".to_owned()],
        identities: vec![IdentityDecl {
            id: "ana".to_owned(),
            emails: vec![ANA.to_owned()],
            names: vec!["ana".to_owned()],
            ran_for: None,
        }],
    };
    CommitsFile::Rule {
        rule: CommitRule::from_decl(decl).unwrap(),
        stored: StoredContent::Named(StoredName::from_validated(stored.to_owned())),
    }
}

/// The asks `of`, as the domain makes them: by `CommittedAsk::of`, over a change that
/// adds one record read from each file asked, and changes the map when it is asked.
/// Nobody else makes an ask.
fn asks(of: &[WriterAsk]) -> WriterAsks {
    let mut files = RecordFiles::new();
    let mut after: Vec<Record> = Vec::new();
    for (n, ask) in of.iter().enumerate() {
        if let WriterAsk::LedgerFile(file) = ask {
            let record = new_record(u128::try_from(n).unwrap() + 2);
            files.insert(record.id(), record.hash(), file.clone());
            after.push(record);
        }
    }
    let before = map_at("m1");
    let map_after = if of.contains(&WriterAsk::CommitsFile) {
        map_at("m2")
    } else {
        map_at("m1")
    };
    let changes = RecordChanges::between(&[], &after);
    let asked = CommittedAsk::of(
        &before,
        &map_after,
        &[],
        CommittedLedger {
            files: &files,
            unreadable: &[],
        },
        &changes,
    );
    let made = match asked {
        CommittedAsk::NeedsWriters(pending) => pending.asks().clone(),
        other @ CommittedAsk::Answered(_) => panic!("{other:?}"),
    };
    let got: BTreeSet<WriterAsk> = made.iter().cloned().collect();
    assert_eq!(got, of.iter().cloned().collect::<BTreeSet<_>>());
    made
}

fn record() -> WriterAsk {
    WriterAsk::LedgerFile(rel(RECORD))
}

/// What the writers between `since` and the commit `until` answer for `ask`.
async fn answer(iso: &Isolated, since: &str, until: &str, ask: WriterAsk) -> ChangeCommits {
    writers_to(iso, since, GitAfter::Commit(until.to_owned()))
        .await
        .writers(&asks(&[ask]))
        .await
        .unwrap()
}

/// Who wrote `ask` between `since` and the commit `until`.
async fn writers(iso: &Isolated, since: &str, until: &str, ask: WriterAsk) -> PathWriters {
    match answer(iso, since, until, ask.clone()).await {
        ChangeCommits::Read(answers) => answers.get(&ask).cloned().unwrap(),
        other => panic!("{other:?}"),
    }
}

/// The emails of the commits in `list`, in order (`-` for one that names none).
fn emails(list: &NonEmptyVec<CommitBy>) -> Vec<String> {
    list.iter()
        .map(|by| match &by.author {
            CommitAuthor::Email(email) => email.as_str().to_owned(),
            CommitAuthor::Unnamed => "-".to_owned(),
        })
        .collect()
}

/// The emails of the commits that wrote what is there after, and of those that touched
/// it.
fn wrote(writers: &PathWriters) -> (Vec<String>, Vec<String>) {
    match writers {
        PathWriters::Wrote {
            wrote_after,
            touched,
        } => (emails(wrote_after), emails(touched)),
        other => panic!("{other:?}"),
    }
}

fn strings(of: &[&str]) -> Vec<String> {
    of.iter().map(|s| (*s).to_owned()).collect()
}

// 1, 2
#[tokio::test]
async fn the_commit_that_adds_a_record_wrote_it_under_its_raw_email() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    let since = base(&iso).await;
    iso.write(".mailmap", "Ana <ana@example.org> <agent@example.org>\n")
        .await;
    iso.write(RECORD, "{}\n").await;
    let until = commit_as(&iso, AGENT, "record").await;
    let (after, touched) = wrote(&writers(&iso, &since, &until, record()).await);
    assert_eq!(after, strings(&[AGENT]));
    assert_eq!(touched, strings(&[AGENT]));
}

// 3, 12
#[tokio::test]
async fn the_last_writer_wrote_what_is_there_and_every_writer_touched_it() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    let since = base(&iso).await;
    iso.write(RECORD, "{}\n").await;
    commit_as(&iso, AGENT, "add").await;
    iso.write(RECORD, "{\"v\":1}\n").await;
    let until = commit_as(&iso, ANA, "rewrite").await;
    let (after, touched) = wrote(&writers(&iso, &since, &until, record()).await);
    assert_eq!(after, strings(&[ANA]));
    let mut touched = touched;
    touched.sort();
    assert_eq!(touched, strings(&[AGENT, ANA]));

    // A deletion is what wrote nothing there.
    tokio::fs::remove_file(iso.root.join(MAP)).await.unwrap();
    let removed = commit_as(&iso, ANA, "remove the map").await;
    let (after, _) = wrote(&writers(&iso, &until, &removed, WriterAsk::CommitsFile).await);
    assert_eq!(after, strings(&[ANA]));
}

/// A branch `pr` from `since` that writes `map` to the map as `email`, and back on
/// `main`.
async fn pr_writes_map(iso: &Isolated, since: &str, map: &str, email: &str) -> String {
    git(iso, &["checkout", "-q", "-b", "pr", since]).await;
    iso.write(MAP, map).await;
    let pr = commit_as(iso, email, "pr").await;
    git(iso, &["checkout", "-q", "main"]).await;
    pr
}

/// The merge of `pr` into `main`, its conflicts resolved to `resolved` for the map.
async fn merge(iso: &Isolated, resolved: Option<&str>) -> String {
    let (ok, _) = git_as(iso, ANA, &["merge", "-q", "--no-ff", "-m", "merge", "pr"]).await;
    if !ok {
        iso.write(MAP, resolved.unwrap()).await;
        git(iso, &["add", "-A"]).await;
        let (ok, _) = git_as(iso, ANA, &["commit", "-q", "--no-edit"]).await;
        assert!(ok);
    }
    git(iso, &["rev-parse", "HEAD"]).await
}

// 5
#[tokio::test]
async fn a_change_of_the_map_merged_beside_another_change_is_written_by_its_own_commit() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    let since = base(&iso).await;
    pr_writes_map(&iso, &since, "keepers = [\"ana\", \"bo\"]\n", ANA).await;
    iso.write(".whyshelf/books.toml", "[books]\n# main\n").await;
    let main = commit_as(&iso, "bo@example.org", "main").await;
    let merged = merge(&iso, None).await;
    let (after, touched) = wrote(&writers(&iso, &main, &merged, WriterAsk::CommitsFile).await);
    assert_eq!(after, strings(&[ANA]));
    assert_eq!(touched, strings(&[ANA]));
}

// 4, 6
#[tokio::test]
async fn a_map_only_a_merge_resolved_was_written_by_no_commit_until_rebased() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    let since = base(&iso).await;
    pr_writes_map(&iso, &since, "keepers = [\"pr\"]\n", ANA).await;
    iso.write(MAP, "keepers = [\"main\"]\n").await;
    let main = commit_as(&iso, ANA, "main").await;
    let merged = merge(&iso, Some("keepers = [\"both\"]\n")).await;
    assert_eq!(
        writers(&iso, &main, &merged, WriterAsk::CommitsFile).await,
        PathWriters::NoCommit
    );
    // Rebased onto main: the pull request's commit writes what is there.
    git(&iso, &["checkout", "-q", "-B", "rebased", &main]).await;
    iso.write(MAP, "keepers = [\"both\"]\n").await;
    let rebased = commit_as(&iso, ANA, "rebased").await;
    let (after, _) = wrote(&writers(&iso, &main, &rebased, WriterAsk::CommitsFile).await);
    assert_eq!(after, strings(&[ANA]));
}

// 7
#[tokio::test]
async fn both_sides_writing_the_same_map_both_wrote_it() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    let since = base(&iso).await;
    pr_writes_map(&iso, &since, "keepers = [\"same\"]\n", ANA).await;
    iso.write(MAP, "keepers = [\"same\"]\n").await;
    commit_as(&iso, ANA, "main").await;
    let merged = merge(&iso, None).await;
    let (after, _) = wrote(&writers(&iso, &since, &merged, WriterAsk::CommitsFile).await);
    assert_eq!(after.len(), 2, "{after:?}");
}

// 8
#[tokio::test]
async fn a_change_a_merge_threw_away_still_touched_the_map() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    let since = base(&iso).await;
    pr_writes_map(&iso, &since, "keepers = [\"agent\"]\n", AGENT).await;
    iso.write(MAP, "keepers = [\"keeper\"]\n").await;
    commit_as(&iso, ANA, "main").await;
    let merged = merge(&iso, Some("keepers = [\"keeper\"]\n")).await;
    let (after, touched) = wrote(&writers(&iso, &since, &merged, WriterAsk::CommitsFile).await);
    assert_eq!(after, strings(&[ANA]));
    assert!(touched.contains(&AGENT.to_owned()), "{touched:?}");
}

// 9
#[tokio::test]
async fn the_index_after_or_two_directories_have_no_history_of_writers() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    let since = base(&iso).await;
    let index = writers_to(&iso, &since, GitAfter::Index).await;
    assert_eq!(
        index.writers(&asks(&[record()])).await.unwrap(),
        ChangeCommits::NotCommits(NotCommits::NotYetCommitted)
    );
    let dirs = GitWriters::on(
        ProjectTree::files(FileStates::between(iso.root.clone(), iso.root.clone())),
        rel(MAP),
    );
    assert_eq!(
        dirs.writers(&asks(&[record()])).await.unwrap(),
        ChangeCommits::NotCommits(NotCommits::Directories)
    );
}

// 10
#[tokio::test]
async fn a_shallow_history_is_cut_short() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    base(&iso).await;
    iso.write(RECORD, "{}\n").await;
    commit_as(&iso, ANA, "two").await;
    iso.write(".whyshelf/books.toml", "[books]\n# 3\n").await;
    commit_as(&iso, ANA, "three").await;
    let shallow = iso.tmp.path().join("shallow");
    let source = format!("file://{}", iso.root.display());
    let (ok, _) = git_as(
        &iso,
        ANA,
        &[
            "clone",
            "-q",
            "--depth",
            "2",
            &source,
            shallow.to_str().unwrap(),
        ],
    )
    .await;
    assert!(ok);
    let states = GitStates::open(shallow, "HEAD~1", &GitAfter::Commit("HEAD".to_owned()))
        .await
        .unwrap();
    let writers = GitWriters::on(ProjectTree::git(states), rel(MAP));
    assert_eq!(
        writers.writers(&asks(&[record()])).await.unwrap(),
        ChangeCommits::NotCommits(NotCommits::HistoryCutShort)
    );
}

// 11
#[tokio::test]
async fn a_base_that_is_no_ancestor_has_no_history_between() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    let since = base(&iso).await;
    iso.write(RECORD, "{}\n").await;
    let until = commit_as(&iso, ANA, "record").await;
    assert_eq!(
        answer(&iso, &until, &since, record()).await,
        ChangeCommits::NotCommits(NotCommits::EndsNotInLine)
    );
}

// 13
#[tokio::test]
async fn settings_of_the_log_change_nothing() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    let since = base(&iso).await;
    for (key, value) in [
        ("log.showRoot", "false"),
        ("log.follow", "true"),
        ("log.mailmap", "true"),
    ] {
        git(&iso, &["config", key, value]).await;
    }
    iso.write(".mailmap", "Ana <ana@example.org> <agent@example.org>\n")
        .await;
    iso.write(RECORD, "{}\n").await;
    let until = commit_as(&iso, AGENT, "record").await;
    let (after, _) = wrote(&writers(&iso, &since, &until, record()).await);
    assert_eq!(after, strings(&[AGENT]));
}

// 14
#[cfg(unix)]
#[tokio::test]
async fn a_path_through_a_link_after_is_told_so() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    let since = base(&iso).await;
    iso.write("elsewhere/record.json", "{}\n").await;
    tokio::fs::create_dir_all(iso.root.join(".whyshelf/ledger"))
        .await
        .unwrap();
    tokio::fs::symlink("../../elsewhere/record.json", iso.root.join(RECORD))
        .await
        .unwrap();
    tokio::fs::remove_file(iso.root.join(MAP)).await.unwrap();
    tokio::fs::symlink("books.toml", iso.root.join(MAP))
        .await
        .unwrap();
    let until = commit_as(&iso, ANA, "links").await;
    let answered = match answer(&iso, &since, &until, record()).await {
        ChangeCommits::Read(answers) => answers,
        other => panic!("{other:?}"),
    };
    assert_eq!(answered.get(&record()), Some(&PathWriters::ThroughLink));
    assert_eq!(
        writers(&iso, &since, &until, WriterAsk::CommitsFile).await,
        PathWriters::ThroughLink
    );
}

// 16
#[tokio::test]
async fn a_root_commit_merged_in_wrote_what_it_added() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    let since = base(&iso).await;
    git(&iso, &["checkout", "-q", "--orphan", "other"]).await;
    git(&iso, &["rm", "-q", "-r", "--cached", "."]).await;
    tokio::fs::remove_dir_all(iso.root.join(".whyshelf"))
        .await
        .unwrap();
    iso.write(RECORD, "{}\n").await;
    commit_as(&iso, AGENT, "unrelated root").await;
    git(&iso, &["checkout", "-q", "-f", "main"]).await;
    let (ok, _) = git_as(
        &iso,
        ANA,
        &[
            "merge",
            "-q",
            "--allow-unrelated-histories",
            "-m",
            "merge",
            "other",
        ],
    )
    .await;
    assert!(ok);
    let merged = git(&iso, &["rev-parse", "HEAD"]).await;
    let (after, touched) = wrote(&writers(&iso, &since, &merged, record()).await);
    assert_eq!(after, strings(&[AGENT]));
    assert_eq!(touched, strings(&[AGENT]));
}

// 17
#[tokio::test]
async fn a_directory_after_is_no_file() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    let since = base(&iso).await;
    tokio::fs::remove_file(iso.root.join(MAP)).await.unwrap();
    iso.write(&format!("{MAP}/inside"), "x\n").await;
    let until = commit_as(&iso, ANA, "a directory").await;
    assert_eq!(
        writers(&iso, &since, &until, WriterAsk::CommitsFile).await,
        PathWriters::NotAFile
    );
}

// 18 (`*` is no name of a file on every system)
#[cfg(unix)]
#[tokio::test]
async fn paths_are_read_as_written() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    let since = base(&iso).await;
    iso.write("a*", "star\n").await;
    iso.write("ab", "ab\n").await;
    iso.write(":x", "colon\n").await;
    iso.write("x", "x\n").await;
    commit_as(&iso, ANA, "names").await;
    let git_of = Git::new(iso.root.clone()).with_env(&iso.env());
    let before = git_of.commit(&since).await.unwrap().unwrap();
    let after = git_of.commit("HEAD").await.unwrap().unwrap();
    let star = rel("a*");
    let colon = rel(":x");
    let Some(ChangeWrites::Commits(commits)) = git_of
        .change_writes(&before, &after, b"", &[&star, &colon])
        .await
        .unwrap()
    else {
        panic!("no commits read");
    };
    let mut paths: Vec<Vec<u8>> = commits
        .iter()
        .flat_map(|commit| commit.changes.iter().map(|change| change.path.clone()))
        .collect();
    paths.sort();
    // Neither `ab` (which `a*` matches as a pattern) nor `x` (which `:x` names as a
    // magic) is read.
    assert_eq!(paths, [b":x".to_vec(), b"a*".to_vec()]);
    assert!(
        commits
            .iter()
            .flat_map(|commit| &commit.changes)
            .all(|change| change.status == ChangeStatus::Added)
    );
}

// 12
#[tokio::test]
async fn the_commit_that_deletes_the_path_wrote_its_absence() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    let since = base(&iso).await;
    iso.write(RECORD, "{}\n").await;
    commit_as(&iso, AGENT, "add").await;
    tokio::fs::remove_file(iso.root.join(RECORD)).await.unwrap();
    let until = commit_as(&iso, ANA, "delete").await;
    // The file is nothing after: the deletion, through its `D` record, is what wrote
    // that, and the commit that added the file touched the path without writing it.
    let (after, touched) = wrote(&writers(&iso, &since, &until, record()).await);
    assert_eq!(after, strings(&[ANA]));
    let mut touched = touched;
    touched.sort();
    assert_eq!(touched, strings(&[AGENT, ANA]));
}

// 19 (a link is no file: the same blob left as a link wrote nothing of the file)
#[cfg(unix)]
#[tokio::test]
async fn a_commit_that_left_the_same_blob_as_a_link_did_not_write_the_file() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    let since = base(&iso).await;
    tokio::fs::create_dir_all(iso.root.join(".whyshelf/ledger"))
        .await
        .unwrap();
    tokio::fs::symlink("elsewhere", iso.root.join(RECORD))
        .await
        .unwrap();
    commit_as(&iso, AGENT, "a link").await;
    // The same blob (the text of the link), now as a file.
    tokio::fs::remove_file(iso.root.join(RECORD)).await.unwrap();
    iso.write(RECORD, "elsewhere").await;
    let until = commit_as(&iso, ANA, "a file").await;
    let (after, touched) = wrote(&writers(&iso, &since, &until, record()).await);
    assert_eq!(after, strings(&[ANA]));
    let mut touched = touched;
    touched.sort();
    assert_eq!(touched, strings(&[AGENT, ANA]));
}

/// The calls of Git that read who wrote what (`Git::change_writes`) when `of` is asked
/// between `since` and `until`: a stand-in for Git logs each call and runs the real
/// one.
#[cfg(unix)]
async fn change_writes_calls(iso: &Isolated, since: &str, until: &str, of: &[WriterAsk]) -> usize {
    let log = iso.tmp.path().join("calls.log");
    // The calls of one run only: the log of an earlier run in this repository is not its.
    let _ = tokio::fs::remove_file(&log).await;
    let program = stand_in(
        iso.tmp.path(),
        &format!(
            "printf '%s\\n' \"$*\" >> '{}'\nexec git \"$@\"\n",
            log.display()
        ),
    )
    .await;
    let states = GitStates::open_with_program(
        iso.root.clone(),
        since,
        &GitAfter::Commit(until.to_owned()),
        program,
    )
    .await
    .unwrap();
    let writers = GitWriters::on(ProjectTree::git(states), rel(MAP));
    writers.writers(&asks(of)).await.unwrap();
    let calls = tokio::fs::read_to_string(&log).await.unwrap_or_default();
    calls
        .lines()
        .filter(|call| {
            [
                "--is-shallow-repository",
                "--is-ancestor",
                " rev-list ",
                " diff-tree ",
            ]
            .iter()
            .any(|word| call.contains(word))
        })
        .count()
}

// 15
#[cfg(unix)]
#[tokio::test]
async fn at_most_four_calls_of_git_are_made_and_none_when_no_path_is_a_file_or_nothing() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    let since = base(&iso).await;
    iso.write(RECORD, "{}\n").await;
    iso.write(".whyshelf/ledger/dir/inside", "x\n").await;
    tokio::fs::remove_file(iso.root.join(MAP)).await.unwrap();
    tokio::fs::symlink("books.toml", iso.root.join(MAP))
        .await
        .unwrap();
    let until = commit_as(&iso, ANA, "a file, a directory and a link").await;
    let directory = WriterAsk::LedgerFile(rel(".whyshelf/ledger/dir"));
    // A file asked: the shallow check, the ancestor check, the list and the diff.
    assert_eq!(
        change_writes_calls(&iso, &since, &until, &[record()]).await,
        4
    );
    // Beside paths that are a link and no file, which Git is not asked of.
    assert_eq!(
        change_writes_calls(
            &iso,
            &since,
            &until,
            &[record(), WriterAsk::CommitsFile, directory.clone()]
        )
        .await,
        4
    );
    // Every path a link or no file: no call.
    assert_eq!(
        change_writes_calls(&iso, &since, &until, &[WriterAsk::CommitsFile, directory]).await,
        0
    );
}
