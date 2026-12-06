//! Tests of [`Git::trailer_values`]: the commits of a range read through every
//! parent, the key matched whatever its case, a value written over two lines, a
//! commit with no trailer, and two trailers of one commit. The ends are always
//! object names [`Git::commit`] resolved, as the gate gives them.
//!
//! Each test makes its own repository in a temporary directory, and passes without a
//! check where no `git` runs.

use std::path::Path;
use std::process::Stdio;

use tokio::process::Command;

use super::{Git, ObjectName};

const KEY: &str = "Whyshelf-Within";

/// Whether `git` can be run here; the tests that need it pass without it.
async fn git_installed() -> bool {
    Command::new("git")
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await
        .is_ok_and(|s| s.success())
}

/// Git run on `dir` with no `GIT_*` variable of the caller, its output trimmed.
async fn git(dir: &Path, args: &[&str]) -> String {
    let mut command = Command::new("git");
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            command.env_remove(&name);
        }
    }
    let out = command
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args([
            "-c",
            "init.defaultBranch=main",
            "-c",
            "commit.gpgSign=false",
        ])
        .args(args)
        .output()
        .await
        .unwrap();
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// A new repository, or none where no `git` runs.
async fn repository() -> Option<tempfile::TempDir> {
    if !git_installed().await {
        eprintln!("note: no git runs here, the test is skipped");
        return None;
    }
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q"]).await;
    Some(dir)
}

/// An empty commit of `dir` whose message is the subject `subject` and, when given,
/// the paragraph `trailers` after it; its full object name.
async fn commit(dir: &Path, subject: &str, trailers: Option<&str>) -> String {
    let mut args = vec!["commit", "-q", "--allow-empty", "-m", subject];
    if let Some(trailers) = trailers {
        args.extend(["-m", trailers]);
    }
    git(dir, &args).await;
    git(dir, &["rev-parse", "HEAD"]).await
}

/// The commit `rev` names, resolved as the gate resolves an end.
async fn end(git: &Git, rev: &str) -> ObjectName {
    git.commit(rev).await.unwrap().expect("a commit")
}

/// The values of `KEY` between `since` and `until`.
async fn values(dir: &Path, since: &str, until: &str) -> Vec<(String, Vec<String>)> {
    // Kept apart from the caller's `GIT_*` variables, as the fixture is.
    let git = Git::new(dir.to_path_buf()).with_env(&[("GIT_CONFIG_NOSYSTEM", "1")]);
    let (since, until) = (end(&git, since).await, end(&git, until).await);
    git.trailer_values(&since, &until, KEY).await.unwrap()
}

fn owned(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

#[tokio::test]
async fn the_commits_after_since_up_to_until_are_read_newest_first_and_since_is_not() {
    let Some(dir) = repository().await else {
        return;
    };
    let a = commit(dir.path(), "a", Some("Whyshelf-Within: DEC-1")).await;
    let b = commit(dir.path(), "b", Some("Whyshelf-Within: DEC-2")).await;
    let c = commit(dir.path(), "c", Some("Whyshelf-Within: DEC-3")).await;
    assert_eq!(
        values(dir.path(), &a, &c).await,
        [(c, owned(&["DEC-3"])), (b, owned(&["DEC-2"]))]
    );
}

#[tokio::test]
async fn a_commit_a_merge_brings_in_through_its_second_parent_is_read() {
    let Some(dir) = repository().await else {
        return;
    };
    let a = commit(dir.path(), "a", None).await;
    git(dir.path(), &["checkout", "-q", "-b", "side"]).await;
    let s = commit(dir.path(), "s", Some("Whyshelf-Within: DEC-5")).await;
    git(dir.path(), &["checkout", "-q", "main"]).await;
    git(
        dir.path(),
        &[
            "merge",
            "-q",
            "--no-ff",
            "-m",
            "m",
            "-m",
            "Whyshelf-Within: DEC-6",
            "side",
        ],
    )
    .await;
    let m = git(dir.path(), &["rev-parse", "HEAD"]).await;
    assert_eq!(
        values(dir.path(), &a, &m).await,
        [(m, owned(&["DEC-6"])), (s, owned(&["DEC-5"]))]
    );
}

#[tokio::test]
async fn the_key_is_matched_whatever_its_case() {
    let Some(dir) = repository().await else {
        return;
    };
    let a = commit(dir.path(), "a", None).await;
    let b = commit(dir.path(), "b", Some("whyshelf-within: DEC-1")).await;
    assert_eq!(values(dir.path(), &a, &b).await, [(b, owned(&["DEC-1"]))]);
}

#[tokio::test]
async fn a_value_written_over_two_lines_is_one() {
    let Some(dir) = repository().await else {
        return;
    };
    let a = commit(dir.path(), "a", None).await;
    let b = commit(dir.path(), "b", Some("Whyshelf-Within: DEC-1,\n DEC-2")).await;
    assert_eq!(
        values(dir.path(), &a, &b).await,
        [(b, owned(&["DEC-1, DEC-2"]))]
    );
}

#[tokio::test]
async fn a_commit_with_no_trailer_has_no_value_and_is_no_error() {
    let Some(dir) = repository().await else {
        return;
    };
    let a = commit(dir.path(), "a", None).await;
    let b = commit(dir.path(), "b", None).await;
    assert_eq!(values(dir.path(), &a, &b).await, [(b, Vec::new())]);
}

#[tokio::test]
async fn two_trailers_of_one_commit_are_two_values() {
    let Some(dir) = repository().await else {
        return;
    };
    let a = commit(dir.path(), "a", None).await;
    let b = commit(
        dir.path(),
        "b",
        Some("Whyshelf-Within: DEC-1\nWhyshelf-Within: REQ-2"),
    )
    .await;
    assert_eq!(
        values(dir.path(), &a, &b).await,
        [(b, owned(&["DEC-1", "REQ-2"]))]
    );
}
