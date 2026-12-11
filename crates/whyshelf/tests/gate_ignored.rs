//! The gate: `check` fails when Git leaves the declaration or the ledger out of a
//! clone, by a rule or behind a symbolic link (#248, DEC-132), and `init` says so; a
//! Git that is there and cannot read the repository fails the run of `check`,
//! `init` and `judge approve`, and writes nothing. One project per test, run on the
//! binary, its Git kept apart from the person's settings (`common::apart_from_git`).

mod common;

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use common::{Project, apart_from_git, json, note, stderr_lines, succeeded};
use serde_json::Value;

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

fn code(output: &Output) -> Option<i32> {
    output.status.code()
}

/// The entries of `ignored.faults` of an answer.
fn faults(answer: &Value) -> Vec<Value> {
    answer["ignored"]["faults"]
        .as_array()
        .unwrap_or_else(|| panic!("{answer}"))
        .clone()
}

/// The kinds of what a fault asked, in order.
fn kinds(fault: &Value) -> Vec<String> {
    fault["asked"]
        .as_array()
        .unwrap()
        .iter()
        .map(|asked| asked["kind"].as_str().unwrap().to_owned())
        .collect()
}

/// The files of the ledger, by name.
fn ledger_files(project: &Project) -> usize {
    fs::read_dir(project.0.join(".whyshelf/ledger")).map_or(0, Iterator::count)
}

#[test]
fn a_project_whose_gitignore_holds_whyshelf_fails_check_naming_path_and_rule_and_passes_once_the_rule_is_gone()
 {
    if !git_runs() {
        return;
    }
    let project = Project::new("gate-ignored");
    succeeded(&project.run(&["judge", "approve", "N-1"]));
    let stale = code(&project.run(&["stale", "--exit-code"]));
    let fmt = code(&project.run(&["fmt", "--check"]));
    fs::write(project.0.join(".gitignore"), ".whyshelf/\n").unwrap();
    git(&project.0, &["init", "-q"]);
    git(&project.0, &["add", "-A"]);
    git(&project.0, &["commit", "-q", "-m", "one"]);

    let out = project.run(&["check"]);
    let answer = json(&out);
    assert_eq!(code(&out), Some(1), "{answer}");
    assert_eq!(answer["clean"], false);
    assert_eq!(answer["ignored"]["state"], "asked");
    let faults = faults(&answer);
    assert_eq!(faults.len(), 2, "{answer}");
    let (declaration, ledger) = (&faults[0], &faults[1]);
    assert_eq!(declaration["part"], "declaration");
    assert_eq!(declaration["why"], "ignored");
    assert_eq!(declaration["asked"][0]["path"], ".whyshelf/books.toml");
    for fault in &faults {
        assert_eq!(fault["rule"]["file"], ".gitignore", "{fault}");
        assert_eq!(fault["rule"]["line"], 1, "{fault}");
        assert_eq!(fault["rule"]["pattern"], ".whyshelf/", "{fault}");
        assert!(fault.get("link").is_none(), "{fault}");
        let detail = fault["detail"].as_str().unwrap();
        assert!(detail.contains(".whyshelf/"), "{detail}");
    }
    assert_eq!(ledger["part"], "ledger");
    assert_eq!(kinds(ledger), ["new_records", "record"], "{ledger}");
    // The gate is `check`: the other commands answer as they did.
    assert_eq!(code(&project.run(&["stale", "--exit-code"])), stale);
    assert_eq!(code(&project.run(&["fmt", "--check"])), fmt);

    // The rule gone, the files untracked still: nothing leaves them out.
    fs::write(project.0.join(".gitignore"), "").unwrap();
    let out = project.run(&["check"]);
    let answer = json(&out);
    assert_eq!(code(&out), Some(0), "{answer}");
    assert_eq!(answer["ignored"]["state"], "asked");
    assert_eq!(answer["ignored"]["faults"], serde_json::json!([]));
}

#[test]
fn only_the_ledger_ignored_fails_check_with_the_ledger_alone() {
    if !git_runs() {
        return;
    }
    let project = Project::new("gate-ledger-ignored");
    succeeded(&project.run(&["judge", "approve", "N-1"]));
    fs::write(project.0.join(".gitignore"), ".whyshelf/ledger/\n").unwrap();
    git(&project.0, &["init", "-q"]);
    let out = project.run(&["check"]);
    let answer = json(&out);
    assert_eq!(code(&out), Some(1), "{answer}");
    let faults = faults(&answer);
    assert_eq!(faults.len(), 1, "{answer}");
    assert_eq!(faults[0]["part"], "ledger");
    assert_eq!(faults[0]["rule"]["pattern"], ".whyshelf/ledger/");
    assert_eq!(kinds(&faults[0]), ["new_records", "record"]);
}

#[test]
fn outside_git_check_passes_and_says_not_a_repository() {
    let project = Project::new("gate-outside-git");
    let out = project.run(&["check"]);
    let answer = json(&out);
    assert_eq!(code(&out), Some(0), "{answer}");
    let state = if git_runs() {
        "not_a_repository"
    } else {
        "no_git"
    };
    assert_eq!(answer["ignored"]["state"], state, "{answer}");
    assert_eq!(answer["ignored"]["faults"], serde_json::json!([]));
}

#[test]
fn init_in_a_repository_that_ignores_whyshelf_warns_and_answers_what_to_commit() {
    if !git_runs() {
        return;
    }
    let project = Project::empty("gate-init-ignored");
    fs::write(project.0.join(".gitignore"), ".whyshelf/\n").unwrap();
    git(&project.0, &["init", "-q"]);
    let out = project.run(&["init", "--sample"]);
    let answer = json(&out);
    assert_eq!(code(&out), Some(0), "{answer}");
    assert_eq!(answer["ledger"], ".whyshelf/ledger");
    let commit: Vec<&str> = answer["commit"]
        .as_array()
        .unwrap()
        .iter()
        .map(|path| path.as_str().unwrap())
        .collect();
    assert_eq!(commit.first(), Some(&".whyshelf/books.toml"), "{answer}");
    for document in answer["documents"].as_array().unwrap() {
        let path = document["path"].as_str().unwrap();
        assert!(commit.contains(&path), "{path}: {answer}");
    }
    let faults = faults(&answer);
    assert!(!faults.is_empty(), "{answer}");
    let warnings: Vec<String> = stderr_lines(&out)
        .into_iter()
        .filter(|line| line.starts_with("warning: "))
        .collect();
    assert_eq!(warnings.len(), faults.len(), "{warnings:?}");
    for (warning, fault) in warnings.iter().zip(&faults) {
        assert_eq!(
            warning.strip_prefix("warning: "),
            fault["detail"].as_str(),
            "{warning}"
        );
    }
}

/// Moved out of the project, the whyshelf directory a link to it: `check` fails with
/// the link (exit 1, not a run that failed); moved inside the project, the link to it
/// passes.
#[cfg(unix)]
#[test]
fn a_whyshelf_dir_linked_out_of_the_project_fails_check_with_beyond_link_and_one_linked_inside_passes()
 {
    if !git_runs() {
        return;
    }
    let project = Project::new("gate-linked");
    let elsewhere = Project::empty("gate-linked-target");
    let books = fs::read(project.0.join(".whyshelf/books.toml")).unwrap();
    fs::remove_dir_all(project.0.join(".whyshelf")).unwrap();
    fs::write(elsewhere.0.join("books.toml"), &books).unwrap();
    let link = project.0.join(".whyshelf");
    std::os::unix::fs::symlink(&elsewhere.0, &link).unwrap();
    git(&project.0, &["init", "-q"]);

    let out = project.run(&["check"]);
    let answer = json(&out);
    assert_eq!(code(&out), Some(1), "{answer}");
    let faults = faults(&answer);
    assert!(!faults.is_empty(), "{answer}");
    for fault in &faults {
        assert_eq!(fault["why"], "beyond_link", "{fault}");
        assert_eq!(fault["link"]["path"], ".whyshelf", "{fault}");
        assert_eq!(fault["link"]["leads"], "outside", "{fault}");
        assert!(fault.get("rule").is_none(), "{fault}");
    }

    fs::remove_file(&link).unwrap();
    fs::create_dir_all(project.0.join("conf/ws")).unwrap();
    fs::write(project.0.join("conf/ws/books.toml"), &books).unwrap();
    std::os::unix::fs::symlink("conf/ws", &link).unwrap();
    let out = project.run(&["check"]);
    let answer = json(&out);
    assert_eq!(code(&out), Some(0), "{answer}");
    assert_eq!(answer["ignored"]["faults"], serde_json::json!([]));
}

/// A `.git` file naming a directory that is not there: Git is there and cannot read
/// the repository.
fn broken_gitdir(project: &Project) {
    let nowhere = project.0.join("nowhere-git-dir");
    fs::write(
        project.0.join(".git"),
        format!("gitdir: {}\n", nowhere.display()),
    )
    .unwrap();
}

#[test]
fn in_a_repository_git_cannot_read_judge_check_and_init_fail_the_run_and_write_nothing() {
    if !git_runs() {
        return;
    }
    let project = Project::new("gate-unusable");
    fs::write(project.0.join("notes/N-2.md"), note(2, "")).unwrap();
    broken_gitdir(&project);

    // An approval would lose its revision: it is not written.
    let before = project.files();
    let approve = project.run(&["judge", "approve", "N-1"]);
    assert_eq!(code(&approve), Some(3), "{}", json(&approve));
    assert_eq!(project.files(), before);

    // Another judgement carries no revision, and is written as before.
    let deny = project.run(&["judge", "deny", "N-2", "--reason", "not a note"]);
    succeeded(&deny);
    assert_eq!(ledger_files(&project), 1);

    let check = project.run(&["check"]);
    assert_eq!(code(&check), Some(3), "{}", json(&check));

    // `init` asks before it writes: nothing is written.
    let empty = Project::empty("gate-unusable-init");
    broken_gitdir(&empty);
    let before = empty.files();
    let init = empty.run(&["init"]);
    assert_eq!(code(&init), Some(3), "{}", json(&init));
    assert_eq!(empty.files(), before);

    // A reading command answers as it did.
    assert_ne!(code(&project.run(&["status"])), Some(3));
}
