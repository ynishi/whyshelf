//! The reading commands where Git is there and cannot read the repository (#261): each
//! answers as it did, with the same exit code and the same keys, and says so once on
//! stderr with Git's words; outside a repository nothing is said. One project, on the
//! binary, its Git kept apart from the person's settings (`common::apart_from_git`);
//! the repository is made unreadable by a `.git` file that names a directory that is
//! not there.

mod common;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use common::{BOOKS, NOTE, Project, apart_from_git, json};

/// The start of the line a run writes when Git cannot read the repository.
const WARNING: &str = "warning: git cannot read the repository";

/// The start of the line Git stops with, which the run carries as Git's words. What
/// follows it differs between versions of Git (a broken `.git` file is `not a git
/// repository: <path>` to one, `gitfile does not point to a valid repository:
/// <path>` to another), so only the start is asked for.
const GIT_STOPS: &str = "fatal: ";

/// Git run in the project `dir`, kept apart as the binary is.
fn git(dir: &Path, args: &[&str]) {
    let mut command = Command::new("git");
    let out = apart_from_git(&mut command, dir)
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(["-c", "core.autocrlf=false"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

fn git_runs() -> bool {
    Command::new("git")
        .arg("--version")
        .output()
        .is_ok_and(|out| out.status.success())
}

/// The declaration of a note book whose link `files` to the space `file` covers the
/// `.rs` files under `src`.
fn covering() -> String {
    format!(
        "{BOOKS}[[book.link]]\nname = \"files\"\ntarget = \"artifact\"\nspace = \"file\"\nmeans = \"depends\"\ncover = {{ include = [\"src/**/*.rs\"] }}\n"
    )
}

/// The note, linking `src/a.rs` (moved away later, so `moves` has a gone name) and
/// `src/b.rs` (kept, so every reading asks Git for the address of a file there).
fn note() -> String {
    NOTE.replace(
        "title: \"A note\"\n",
        "title: \"A note\"\nfiles: [\"src/a.rs\", \"src/b.rs\"]\n",
    )
}

/// The lines of stderr that say Git cannot read the repository.
fn warnings(output: &Output) -> Vec<String> {
    String::from_utf8_lossy(&output.stderr)
        .lines()
        .filter(|line| line.starts_with(WARNING))
        .map(str::to_owned)
        .collect()
}

/// The keys of the JSON answer of a run.
fn keys(output: &Output) -> BTreeSet<String> {
    json(output)
        .as_object()
        .unwrap_or_else(|| panic!("an object: {}", String::from_utf8_lossy(&output.stdout)))
        .keys()
        .cloned()
        .collect()
}

/// A directory beside the project holding what the project held before the change:
/// the declaration, the note and the code, outside any repository.
fn before_of(project: &Project) -> PathBuf {
    let before = project.0.with_file_name(format!(
        "{}-before",
        project.0.file_name().unwrap().to_string_lossy()
    ));
    for (at, text) in [
        (".whyshelf/books.toml", covering()),
        ("notes/N-1.md", note()),
        ("src/a.rs", "one\n".to_owned()),
        ("src/b.rs", "two\n".to_owned()),
    ] {
        let path = before.join(at);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    before
}

#[test]
fn in_a_repository_git_cannot_read_reading_commands_tell_it_once_and_answer_as_before() {
    if !git_runs() {
        return;
    }
    // 1. A repository Git reads: N-1 approved on `src/a.rs` and `src/b.rs`, committed,
    // and `src/a.rs` moved since in the work tree; `src/b.rs` stays, so a reading
    // asks Git for its address.
    let project = Project::with("git-unreadable", &covering(), &note());
    fs::create_dir_all(project.0.join("src")).unwrap();
    fs::write(project.0.join("src/a.rs"), "one\n").unwrap();
    fs::write(project.0.join("src/b.rs"), "two\n").unwrap();
    git(&project.0, &["init", "-q"]);
    git(&project.0, &["add", "."]);
    git(&project.0, &["commit", "-q", "-m", "start"]);
    let approve = project.run(&["judge", "approve", "N-1"]);
    assert_eq!(approve.status.code(), Some(0), "{approve:?}");
    git(&project.0, &["add", "."]);
    git(&project.0, &["commit", "-q", "-m", "approved"]);
    fs::rename(project.0.join("src/a.rs"), project.0.join("src/c.rs")).unwrap();
    let before = before_of(&project);
    let before_arg = before.to_str().unwrap().to_owned();
    let runs: [&[&str]; 6] = [
        &["status"],
        &["get", "N-1", "--approved"],
        &["cover"],
        &["moves"],
        &["contrast", "--before", &before_arg],
        &["impact", "--before", &before_arg],
    ];
    let read: Vec<Output> = runs.iter().map(|args| project.run(args)).collect();
    for (args, output) in runs.iter().zip(&read) {
        assert_eq!(warnings(output), Vec::<String>::new(), "{args:?}");
    }

    // 2. Git is there and cannot read the repository.
    fs::remove_dir_all(project.0.join(".git")).unwrap();
    let nowhere = project.0.join("nowhere-git-dir");
    fs::write(
        project.0.join(".git"),
        format!("gitdir: {}\n", nowhere.display()),
    )
    .unwrap();
    let again: Vec<Output> = runs.iter().map(|args| project.run(args)).collect();
    fs::remove_dir_all(&before).unwrap();
    for ((args, was), now) in runs.iter().zip(&read).zip(&again) {
        assert_eq!(now.status.code(), was.status.code(), "{args:?}: {now:?}");
        assert_eq!(keys(now), keys(was), "{args:?}");
    }
    let [status, approved, cover, moves, contrast, impact] = &again[..] else {
        unreachable!("six runs");
    };

    // 3. `status`: one line, with Git's words.
    let told = warnings(status);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains(GIT_STOPS), "{told:?}");

    // 4. `contrast` reads the listings of two sides, and tells one line.
    assert_eq!(warnings(contrast).len(), 1, "{contrast:?}");

    // 5. `get --approved`: the content is not read back.
    assert_eq!(warnings(approved).len(), 1, "{approved:?}");
    let answer = json(approved);
    let items = answer["items"].as_array().unwrap();
    assert!(
        items
            .iter()
            .any(|item| item["retrieval"]["state"] == "address_not_readable"),
        "{answer}"
    );

    // 6. `cover`: the listing says Git's words.
    assert_eq!(warnings(cover).len(), 1, "{cover:?}");
    let answer = json(cover);
    let why = answer["links"][0]["why"].as_str().unwrap_or_default();
    assert!(why.contains(GIT_STOPS), "{answer}");

    // 7. `moves`: the files are walked, and the note of renames says Git's words.
    assert_eq!(moves.status.code(), Some(0));
    assert_eq!(warnings(moves).len(), 1, "{moves:?}");
    let answer = json(moves);
    let notes = answer["absent"][0]["notes"].as_array().unwrap();
    assert!(
        notes.iter().any(|note| note["kind"] == "history_unreadable"
            && note["detail"]
                .as_str()
                .is_some_and(|detail| detail.contains(GIT_STOPS))),
        "{answer}"
    );

    // 8. `impact` reads nothing through Git here: nothing is said.
    assert_eq!(warnings(impact), Vec::<String>::new(), "{impact:?}");
}

#[test]
fn outside_a_repository_no_warning_is_written() {
    let project = Project::with("git-unreadable-outside", &covering(), &note());
    fs::create_dir_all(project.0.join("src")).unwrap();
    fs::write(project.0.join("src/a.rs"), "one\n").unwrap();
    fs::write(project.0.join("src/b.rs"), "two\n").unwrap();
    let status = project.run(&["status"]);
    assert_eq!(warnings(&status), Vec::<String>::new(), "{status:?}");
}
