//! `contrast --exit-code` on the binary: whether the ledger before is kept whole after.
//! A project the sample makes has its four documents approved and committed; the next
//! commit deletes every record of the ledger (exit 1, with the four documents named),
//! or withdraws an approval with `judge withdraw` (exit 0: a record is added and the one
//! it withdraws stays), or deletes the whole `.whyshelf/` (a side with no declaration,
//! exit 1), or rewrites the reason of a record (exit 1, `rewritten`). Without
//! `--exit-code` the answer is the same and the exit is 0, and a side before `init`,
//! with no ledger at all, loses nothing.

mod common;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::{Project, apart_from_git, json};
use serde_json::Value;

const LEDGER: &str = ".whyshelf/ledger";

/// The four documents of the sample, by key.
const SAMPLE: [&str; 4] = [
    "decision:DEC-1",
    "finding:F-1",
    "requirement:REQ-1",
    "verification:V-1",
];

fn git_installed() -> bool {
    Command::new("git")
        .arg("--version")
        .output()
        .is_ok_and(|out| out.status.success())
}

/// Git run in the project `dir`, kept apart from the person's settings as the binary
/// is ([`apart_from_git`]), so both read the same rules.
fn git(dir: &Path, args: &[&str]) {
    let mut command = Command::new("git");
    let out = apart_from_git(&mut command, dir)
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(["-c", "init.defaultBranch=main", "-c", "core.autocrlf=false"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

/// Everything in the project, as one commit.
fn commit(project: &Project, message: &str) {
    git(&project.0, &["add", "-A"]);
    git(&project.0, &["commit", "-q", "-m", message]);
}

/// A repository whose first commit is before `init`, and whose second is the project
/// the sample makes with its four documents approved, each with `reason`.
fn approved_sample(name: &str, reason: &str) -> Project {
    let project = Project::empty(name);
    git(&project.0, &["init", "-q"]);
    fs::write(project.0.join("README"), "before the books\n").unwrap();
    commit(&project, "before init");
    let init = project.run(&["init", "--sample"]);
    assert_eq!(init.status.code(), Some(0), "{init:?}");
    let approved = project.run(&["judge", "approve", "--pending", "--reason", reason]);
    assert_eq!(approved.status.code(), Some(0), "{approved:?}");
    commit(&project, "the sample, approved");
    project
}

/// The files of the ledger, by name.
fn records(project: &Project) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(project.0.join(LEDGER))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    files.sort();
    files
}

/// The keys of the documents the records lost are about.
fn about(answer: &Value) -> BTreeSet<String> {
    answer["ledger"]["lost"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|lost| lost["docs"].as_array().unwrap())
        .map(|doc| doc["key"].as_str().unwrap().to_owned())
        .collect()
}

fn sample_keys() -> BTreeSet<String> {
    SAMPLE.iter().map(|key| (*key).to_owned()).collect()
}

/// The sample approved, then every record of the ledger deleted in the next commit.
fn ledger_deleted(name: &str) -> Project {
    let project = approved_sample(name, "it holds");
    fs::remove_dir_all(project.0.join(LEDGER)).unwrap();
    commit(&project, "delete the ledger");
    project
}

#[test]
fn deleting_every_record_of_the_ledger_fails_the_gate_and_names_the_documents() {
    if !git_installed() {
        return;
    }
    let project = ledger_deleted("kept-deleted");
    let output = project.run(&["contrast", "--since", "HEAD~1", "--exit-code"]);
    let answer = json(&output);
    assert_eq!(output.status.code(), Some(1), "{answer}");
    assert_eq!(answer["ledger"]["kept"], "lost", "{answer}");
    let lost = answer["ledger"]["lost"].as_array().unwrap();
    assert_eq!(lost.len(), 4, "{answer}");
    assert!(
        lost.iter().all(|record| record["how"] == "gone"),
        "{answer}"
    );
    assert_eq!(about(&answer), sample_keys(), "{answer}");
    assert_eq!(answer["ledger"]["unreadable"], serde_json::json!([]));
}

#[test]
fn withdrawing_an_approval_adds_a_record_and_passes() {
    if !git_installed() {
        return;
    }
    let project = approved_sample("kept-withdrawn", "it holds");
    let record = records(&project)[0]
        .file_stem()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let withdrawn = project.run(&["judge", "withdraw", &record, "--reason", "not needed"]);
    assert_eq!(withdrawn.status.code(), Some(0), "{withdrawn:?}");
    commit(&project, "withdraw an approval");
    let output = project.run(&["contrast", "--since", "HEAD~1", "--exit-code"]);
    let answer = json(&output);
    assert_eq!(output.status.code(), Some(0), "{answer}");
    assert_eq!(answer["ledger"]["kept"], "whole", "{answer}");
    assert_eq!(answer["ledger"]["lost"], serde_json::json!([]));
    assert_eq!(answer["ledger"]["unreadable"], serde_json::json!([]));
}

#[test]
fn without_the_flag_the_answer_is_the_same_and_the_exit_is_0() {
    if !git_installed() {
        return;
    }
    let project = ledger_deleted("kept-no-flag");
    let gated = project.run(&["contrast", "--since", "HEAD~1", "--exit-code"]);
    let plain = project.run(&["contrast", "--since", "HEAD~1"]);
    assert_eq!(gated.status.code(), Some(1));
    assert_eq!(plain.status.code(), Some(0), "{}", json(&plain));
    assert_eq!(json(&plain), json(&gated));
    assert_eq!(json(&plain)["ledger"]["kept"], "lost");
}

#[test]
fn deleting_the_whole_whyshelf_directory_fails_the_gate() {
    if !git_installed() {
        return;
    }
    let project = approved_sample("kept-no-declaration", "it holds");
    fs::remove_dir_all(project.0.join(".whyshelf")).unwrap();
    commit(&project, "delete .whyshelf");
    let output = project.run(&["contrast", "--since", "HEAD~1", "--exit-code"]);
    let answer = json(&output);
    // The side after has no declaration, and its ledger is read all the same.
    assert_eq!(answer["declared_after"]["declared"], "missing", "{answer}");
    assert_eq!(output.status.code(), Some(1), "{answer}");
    assert_eq!(answer["ledger"]["kept"], "lost", "{answer}");
    assert_eq!(
        answer["ledger"]["lost"].as_array().unwrap().len(),
        4,
        "{answer}"
    );
    assert_eq!(about(&answer), sample_keys(), "{answer}");
}

#[test]
fn a_side_before_init_has_no_ledger_and_loses_nothing() {
    if !git_installed() {
        return;
    }
    let project = approved_sample("kept-before-init", "it holds");
    let output = project.run(&["contrast", "--since", "HEAD~1", "--exit-code"]);
    let answer = json(&output);
    assert_eq!(answer["declared_before"]["declared"], "missing", "{answer}");
    assert_eq!(output.status.code(), Some(0), "{answer}");
    assert_eq!(answer["ledger"]["kept"], "whole", "{answer}");
}

#[test]
fn rewriting_a_record_fails_the_gate_as_rewritten() {
    if !git_installed() {
        return;
    }
    let project = approved_sample("kept-rewritten", "checked by hand");
    let file = records(&project)[0].clone();
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains("checked by hand"), "{text}");
    fs::write(&file, text.replace("checked by hand", "checked twice")).unwrap();
    commit(&project, "change a reason");
    let output = project.run(&["contrast", "--since", "HEAD~1", "--exit-code"]);
    let answer = json(&output);
    assert_eq!(output.status.code(), Some(1), "{answer}");
    assert_eq!(answer["ledger"]["kept"], "lost", "{answer}");
    let lost = answer["ledger"]["lost"].as_array().unwrap();
    assert_eq!(lost.len(), 1, "{answer}");
    assert_eq!(lost[0]["how"], "rewritten", "{answer}");
    assert_eq!(
        lost[0]["record"],
        file.file_stem().unwrap().to_string_lossy().as_ref(),
        "{answer}"
    );
    assert_eq!(lost[0]["docs"].as_array().unwrap().len(), 1, "{answer}");
}
