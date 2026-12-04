//! The gate: `check` fails for a book whose directory is not there (#245) and for a
//! link to a key no document has (#246), each told once and by one rule, in every
//! answer. One project per test, run on the binary.

mod common;

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use common::{BOOKS, NOTE, Project, json, succeeded};

/// The declaration of the one book `note` with its three links into itself: `base`
/// (depends), `see` (informs) and `after` (replaces).
fn linked() -> String {
    format!(
        "{BOOKS}\
[[book.link]]\nname = \"base\"\ntarget = \"note\"\nmeans = \"depends\"\n\
[[book.link]]\nname = \"see\"\ntarget = \"note\"\nmeans = \"informs\"\n\
[[book.link]]\nname = \"after\"\ntarget = \"note\"\nmeans = \"replaces\"\n"
    )
}

/// A note `N-<n>` (identity from `n`) with this extra front matter.
fn note(n: u32, extra: &str) -> String {
    format!(
        "---\nid: \"01a1c4f0-0000-7000-8000-00000000000{n}\"\nkey: \"N-{n}\"\ntitle: \"Note {n}\"\n{extra}---\nThe body.\n"
    )
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Git run in `dir` with no `GIT_*` variable of the caller.
fn git(dir: &Path, args: &[&str]) {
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
        .args(["-c", "init.defaultBranch=main", "-c", "core.autocrlf=false"])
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

#[test]
fn a_mistyped_dir_with_nothing_approved_fails_check_naming_book_and_dir() {
    let project = Project::empty("gate-mistyped");
    fs::create_dir_all(project.0.join(".whyshelf")).unwrap();
    fs::write(project.0.join(".whyshelf/books.toml"), BOOKS).unwrap();
    // The declaration names `notes`, and nothing is there.
    let out = project.run(&["check"]);
    assert_eq!(out.status.code(), Some(1), "{}", json(&out));
    let answer = json(&out);
    assert_eq!(answer["clean"], false);
    let dirs = answer["health"]["book_dirs"].as_array().unwrap();
    assert_eq!(dirs.len(), 1, "{answer}");
    assert_eq!(dirs[0]["book"], "note");
    assert_eq!(dirs[0]["dir"], "notes");
    assert_eq!(dirs[0]["why"], "missing");
    // The book is counted as it was: its fault is the health's.
    assert_eq!(answer["books"][0]["valid"], 0);
    assert_eq!(answer["books"][0]["invalid"], 0);
    assert_eq!(answer["version"], 1);
}

#[test]
fn a_mistyped_dir_with_documents_approved_fails_check_once_and_stale_says_the_cause() {
    let project = Project::new("gate-approved");
    succeeded(&project.run(&["judge", "approve", "N-1"]));
    assert_eq!(project.run(&["check"]).status.code(), Some(0));
    // The directory is mistyped from here on.
    fs::rename(project.0.join("notes"), project.0.join("noted")).unwrap();
    let out = project.run(&["check"]);
    assert_eq!(out.status.code(), Some(1), "{}", json(&out));
    let dirs = json(&out)["health"]["book_dirs"].clone();
    assert_eq!(dirs.as_array().unwrap().len(), 1, "told once: {dirs}");
    assert_eq!(dirs[0]["dir"], "notes");
    // `stale` tells the approval gone, as it did, and says the directory first.
    let stale = project.run(&["stale", "--exit-code"]);
    assert_eq!(stale.status.code(), Some(1));
    let answer = json(&stale);
    assert_eq!(answer["stale"][0]["row"]["standing"], "broken");
    assert_eq!(answer["health"]["book_dirs"][0]["book"], "note");
    assert!(
        stderr(&stale).starts_with("warning: the directory notes of the book note is not there"),
        "{}",
        stderr(&stale)
    );
}

#[test]
fn an_empty_book_dir_passes_locally_and_fails_in_a_clone_with_the_mend() {
    if !git_runs() {
        return;
    }
    let project = Project::empty("gate-empty");
    fs::create_dir_all(project.0.join(".whyshelf")).unwrap();
    fs::write(project.0.join(".whyshelf/books.toml"), BOOKS).unwrap();
    // An empty directory, with no keep file: Git keeps none.
    fs::create_dir_all(project.0.join("notes")).unwrap();
    git(&project.0, &["init", "-q"]);
    git(&project.0, &["add", "-A"]);
    git(&project.0, &["commit", "-q", "-m", "one"]);
    assert_eq!(project.run(&["check"]).status.code(), Some(0));

    let clone = Project::empty("gate-empty-clone");
    git(&clone.0, &["clone", "-q", project.0.to_str().unwrap(), "."]);
    let out = clone.run(&["check"]);
    assert_eq!(out.status.code(), Some(1), "{}", json(&out));
    let detail = json(&out)["health"]["book_dirs"][0]["detail"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(
        detail.contains("with a file in it since Git keeps no empty directory"),
        "{detail}"
    );
    assert!(detail.contains("correct `dir`"), "{detail}");
}

#[test]
fn a_depends_link_to_no_document_fails_check_pending_and_approved() {
    let project = Project::with("gate-depends", &linked(), NOTE);
    // Pending: N-2 stands on a key no document has.
    fs::write(project.0.join("notes/N-2.md"), note(2, "base: [\"N-9\"]\n")).unwrap();
    let out = project.run(&["check"]);
    assert_eq!(out.status.code(), Some(1), "{}", json(&out));
    let listed = json(&out)["unresolved"].clone();
    let [pending] = listed.as_array().unwrap().as_slice() else {
        panic!("{listed}");
    };
    assert_eq!(pending["doc"]["key"], "note:N-2");
    assert_eq!(pending["means"], "depends");
    assert_eq!(pending["counts"], "fails");
    assert_eq!(pending["severity"], "error");
    assert_eq!(pending["told_by"], "notice");
    assert_eq!(pending["why"], "missing");

    // Approved: N-1 is approved, and then writes a link to a key no document has
    // (links are outside the hash). Its row says it once, by its cause.
    fs::remove_file(project.0.join("notes/N-2.md")).unwrap();
    succeeded(&project.run(&["judge", "approve", "N-1"]));
    fs::write(
        project.0.join("notes/N-1.md"),
        note(1, "base: [\"N-8\"]\n").replace("Note 1", "A note"),
    )
    .unwrap();
    let out = project.run(&["check"]);
    assert_eq!(out.status.code(), Some(1), "{}", json(&out));
    let listed = json(&out)["unresolved"].clone();
    let [approved] = listed.as_array().unwrap().as_slice() else {
        panic!("{listed}");
    };
    assert_eq!(approved["told_by"], "cause");
    assert_eq!(approved["counts"], "fails");
    // The sentence is the one `get` tells of the link.
    let got = json(&project.run(&["get", "N-1"]));
    let base = got["content"]["links"]
        .as_array()
        .unwrap()
        .iter()
        .find(|link| link["name"] == "base")
        .unwrap()
        .clone();
    assert_eq!(approved["detail"], base["targets"][0]["why"]);
    // `stale` tells it by `links_changed`, and the row has no notice for it.
    let stale = json(&project.run(&["stale"]));
    assert_eq!(
        stale["stale"][0]["roots"][0]["cause"]["kind"],
        "links_changed"
    );
    let notices = got["row"]["notices"].as_array().unwrap();
    assert!(
        notices
            .iter()
            .all(|n| !n["kind"].as_str().unwrap().ends_with("_unresolved")),
        "{notices:?}"
    );
}

#[test]
fn an_informs_link_to_no_document_fails_check() {
    let project = Project::with("gate-informs", &linked(), NOTE);
    fs::write(project.0.join("notes/N-2.md"), note(2, "see: [\"N-9\"]\n")).unwrap();
    let out = project.run(&["check"]);
    assert_eq!(out.status.code(), Some(1), "{}", json(&out));
    let listed = json(&out)["unresolved"].clone();
    assert_eq!(listed[0]["means"], "informs");
    assert_eq!(listed[0]["severity"], "error");
    // And a link of `replaces`, which no command told before.
    fs::write(
        project.0.join("notes/N-2.md"),
        note(2, "after: [\"N-9\"]\n"),
    )
    .unwrap();
    let out = project.run(&["check"]);
    assert_eq!(out.status.code(), Some(1), "{}", json(&out));
    assert_eq!(json(&out)["unresolved"][0]["means"], "replaces");
    let status = json(&project.run(&["status"]));
    let notices = status["docs"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|row| row["notices"].as_array().unwrap().clone())
        .map(|n| n["kind"].as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    assert!(
        notices.contains(&"replaces_unresolved".to_owned()),
        "{notices:?}"
    );
}

#[test]
fn a_retired_document_s_unresolved_link_is_listed_aside_and_check_stays_clean() {
    let project = Project::with("gate-retired", &linked(), NOTE);
    fs::write(project.0.join("notes/N-2.md"), note(2, "base: [\"N-9\"]\n")).unwrap();
    assert_eq!(project.run(&["check"]).status.code(), Some(1));
    succeeded(&project.run(&["judge", "retire", "N-2"]));
    let out = project.run(&["check"]);
    assert_eq!(out.status.code(), Some(0), "{}", json(&out));
    let answer = json(&out);
    assert_eq!(answer["clean"], true);
    let entry = &answer["unresolved"][0];
    assert_eq!(entry["counts"], "aside");
    assert_eq!(entry["aside"], "retired");
    // The field of the other variant is absent, not null.
    assert!(entry.get("severity").is_none(), "{entry}");
}

#[test]
fn init_alone_and_qa_first_still_check_clean_with_the_keep_file() {
    for template in [None, Some("qa-first")] {
        let project = Project::empty("gate-init");
        let mut args = vec!["init"];
        if let Some(template) = template {
            args.extend(["--template", template]);
        }
        succeeded(&project.run(&args));
        let keeps: Vec<_> = project
            .files()
            .into_keys()
            .filter(|path| path.ends_with(".gitkeep"))
            .collect();
        assert_eq!(keeps.len(), 1, "{template:?}: {keeps:?}");
        let check = project.run(&["check"]);
        assert_eq!(
            check.status.code(),
            Some(0),
            "{template:?}: {}",
            json(&check)
        );
        assert_eq!(json(&check)["health"]["book_dirs"], serde_json::json!([]));
        if !git_runs() {
            continue;
        }
        // The keep file is what Git keeps: a clone of the new project checks clean too.
        git(&project.0, &["init", "-q"]);
        git(&project.0, &["add", "-A"]);
        git(&project.0, &["commit", "-q", "-m", "one"]);
        let clone = Project::empty("gate-init-clone");
        git(&clone.0, &["clone", "-q", project.0.to_str().unwrap(), "."]);
        let check = clone.run(&["check"]);
        assert_eq!(
            check.status.code(),
            Some(0),
            "{template:?} clone: {}",
            json(&check)
        );
    }
}

#[test]
fn a_directory_that_is_a_file_is_an_answer_not_a_failed_run() {
    let project = Project::new("gate-file");
    fs::remove_dir_all(project.0.join("notes")).unwrap();
    fs::write(project.0.join("notes"), "not a directory\n").unwrap();
    let check = project.run(&["check"]);
    assert_eq!(check.status.code(), Some(1), "{}", json(&check));
    assert_eq!(
        json(&check)["health"]["book_dirs"][0]["why"],
        "not_a_directory"
    );
    // Every other command answers, with the fault in its health, instead of exit 3.
    let status = project.run(&["status"]);
    assert_eq!(status.status.code(), Some(0), "{}", stderr(&status));
    assert_eq!(
        json(&status)["health"]["book_dirs"][0]["why"],
        "not_a_directory"
    );
}
