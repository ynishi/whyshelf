//! `contrast`, on the binary. One Git project is built once with two branches: on
//! `main`, two requirements approved and no verification; on `feature`, a
//! verification that checks one of them, approved, and the other requirement edited.
//! Read from one branch to the other, the covering link has a gap at one side only, the
//! edited requirement differs with its standing at each side, the new verification is
//! on one side, and the requirement nobody touched is hidden unless `--all`; a commit
//! before the books were declared is a side with no declaration (exit 0). Read through
//! two directories too. Both ways at once, or neither, is a request error (exit 2), and
//! a root with no declaration still stops a command of one side (exit 3). Nothing is
//! written.

mod common;

use std::fs;
use std::path::Path;
use std::process::Command;

use common::{Project, json};
use serde_json::Value;

const BOOKS: &str = r#"[[book]]
name = "requirement"
dir = "reqs"
key = { prefix = "R" }
[[book.field]]
name = "title"
type = "line"
required = true

[[book]]
name = "verification"
dir = "vers"
key = { prefix = "V" }
[[book.field]]
name = "title"
type = "line"
required = true
[[book.link]]
name = "checks"
target = "requirement"
means = "depends"
cover = true
"#;

/// The document `<prefix>-<n>` of `dir`, with identity `id`, this title, and these
/// requirements in `checks`.
fn doc(project: &Path, dir: &str, prefix: &str, n: u8, id: u8, title: &str, checks: &[&str]) {
    let checks = if checks.is_empty() {
        String::new()
    } else {
        let keys: Vec<String> = checks.iter().map(|key| format!("\"{key}\"")).collect();
        format!("checks: [{}]\n", keys.join(", "))
    };
    let text = format!(
        "---\nid: \"01a1c4f0-0000-7000-8000-0000000000{id:02}\"\nkey: \"{prefix}-{n}\"\ntitle: \"{title}\"\n{checks}---\nThe body.\n"
    );
    fs::create_dir_all(project.join(dir)).unwrap();
    fs::write(project.join(format!("{dir}/{prefix}-{n}.md")), text).unwrap();
}

/// The requirements R-1 and R-2, both approved.
fn approved_requirements(project: &Project) {
    fs::create_dir_all(project.0.join(".whyshelf")).unwrap();
    fs::write(project.0.join(".whyshelf/books.toml"), BOOKS).unwrap();
    doc(&project.0, "reqs", "R", 1, 1, "one", &[]);
    doc(&project.0, "reqs", "R", 2, 2, "two", &[]);
    let approved = project.run(&["judge", "approve", "R-1", "R-2"]);
    assert_eq!(approved.status.code(), Some(0), "{approved:?}");
}

/// Whether `git` can be run here.
fn git_installed() -> bool {
    Command::new("git")
        .arg("--version")
        .output()
        .is_ok_and(|out| out.status.success())
}

/// Git run on `dir` with no `GIT_*` variable of the caller.
fn git(dir: &Path, args: &[&str]) {
    let mut command = Command::new("git");
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            command.env_remove(&name);
        }
    }
    let status = command
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(["-c", "core.autocrlf=false", "-c", "init.defaultBranch=main"])
        .args(args)
        .status()
        .expect("git runs");
    assert!(status.success(), "git {args:?}");
}

/// Every file and directory under `from`, copied under `to`.
fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if fs::read_dir(&path).is_ok() {
            copy(&path, &target);
        } else {
            fs::copy(&path, &target).unwrap();
        }
    }
}

/// The document `key` (`book:KEY`) among the `docs` of an answer, if it is listed.
fn listed<'a>(answer: &'a Value, key: &str) -> Option<&'a Value> {
    answer["docs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|doc| doc["doc"]["key"] == key)
}

fn entry<'a>(answer: &'a Value, key: &str) -> &'a Value {
    listed(answer, key).unwrap_or_else(|| panic!("{key} in {answer}"))
}

/// The covering link `book.link` of an answer.
fn link<'a>(answer: &'a Value, book: &str, link: &str) -> &'a Value {
    answer["links"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["book"] == book && l["link"] == link)
        .unwrap_or_else(|| panic!("{book}.{link} in {answer}"))
}

/// The keys of the documents of a list of gaps.
fn gap_keys(gaps: &Value) -> Vec<String> {
    gaps.as_array()
        .unwrap()
        .iter()
        .map(|gap| gap["doc"]["key"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn two_branches_read_through_git_are_told_side_by_side() {
    if !git_installed() {
        return;
    }
    let project = Project::empty("contrast-git");
    git(&project.0, &["init", "-q"]);
    fs::write(project.0.join("README"), "before the books\n").unwrap();
    git(&project.0, &["add", "-A"]);
    git(&project.0, &["commit", "-q", "-m", "nothing declared"]);
    approved_requirements(&project);
    git(&project.0, &["add", "-A"]);
    git(&project.0, &["commit", "-q", "-m", "two requirements"]);
    git(&project.0, &["checkout", "-q", "-b", "feature"]);
    doc(&project.0, "vers", "V", 1, 11, "checks one", &["R-1"]);
    doc(&project.0, "reqs", "R", 2, 2, "two, edited", &[]);
    let approved = project.run(&["judge", "approve", "V-1"]);
    assert_eq!(approved.status.code(), Some(0), "{approved:?}");
    git(&project.0, &["add", "-A"]);
    git(&project.0, &["commit", "-q", "-m", "a verification"]);
    let files = project.files();

    let output = project.run(&["contrast", "--since", "main", "--until", "feature"]);
    let answer = json(&output);
    assert_eq!(output.status.code(), Some(0), "{answer}");
    assert_eq!(answer["way"], "git: main -> feature");
    assert_eq!(answer["declared_before"]["declared"], "sound");
    assert_eq!(answer["declared_after"]["declared"], "sound");
    // The verification covers R-1 on `feature` only: a gap at one side only.
    let checks = link(&answer, "verification", "checks");
    assert_eq!(checks["sides"]["on"], "both", "{checks}");
    assert_eq!(
        gap_keys(&checks["sides"]["before"]["gaps"]),
        ["requirement:R-1", "requirement:R-2"]
    );
    assert_eq!(
        gap_keys(&checks["sides"]["after"]["gaps"]),
        ["requirement:R-2"]
    );
    assert_eq!(checks["only_gaps"]["compared"], "yes", "{checks}");
    assert_eq!(
        gap_keys(&checks["only_gaps"]["before"]),
        ["requirement:R-1"]
    );
    assert_eq!(
        gap_keys(&checks["only_gaps"]["after"]),
        Vec::<String>::new()
    );
    assert_eq!(checks["sides"]["after"]["targets"], "docs");
    // What only a listing of names has is not there for documents.
    assert!(
        checks["sides"]["after"].get("completeness").is_none(),
        "{checks}"
    );
    // R-2 was edited on `feature`: its content differs, fresh before and stale after.
    let two = entry(&answer, "requirement:R-2");
    assert_eq!(two["content"], "differs", "{two}");
    assert_eq!(two["sides"]["on"], "both");
    assert_eq!(two["sides"]["before"]["standing"], "fresh");
    assert_eq!(two["sides"]["after"]["standing"], "stale");
    assert_eq!(two["sides"]["after"]["holding"], "does_not_hold");
    // V-1 is on one side.
    let one_side = entry(&answer, "verification:V-1");
    assert_eq!(one_side["sides"]["on"], "after");
    assert_eq!(one_side["content"], "one_side");
    let file = &one_side["sides"]["after"];
    assert_eq!(file["file"], "valid");
    assert_eq!(file["key"], "verification:V-1", "{file}");
    assert!(
        file["path"]
            .as_str()
            .is_some_and(|path| path.ends_with(".md")),
        "{file}"
    );
    // R-1 is the same at both sides: counted, not listed, unless `--all`.
    assert!(listed(&answer, "requirement:R-1").is_none(), "{answer}");
    assert_eq!(answer["hidden"], 1);
    let verifications = answer["books"]
        .as_array()
        .unwrap()
        .iter()
        .find(|book| book["book"] == "verification")
        .unwrap();
    assert_eq!(verifications["sides"]["before"]["valid"], 0);
    assert_eq!(verifications["sides"]["after"]["valid"], 1);
    assert_eq!(verifications["sides"]["after"]["standings"]["fresh"], 1);

    let output = project.run(&["contrast", "--since", "main", "--until", "feature", "--all"]);
    let answer = json(&output);
    assert_eq!(output.status.code(), Some(0), "{answer}");
    assert_eq!(answer["hidden"], 0);
    assert_eq!(entry(&answer, "requirement:R-1")["content"], "same");

    // The commit before the books were declared: no declaration before, and every
    // document, book and link on the side after.
    let output = project.run(&["contrast", "--since", "main~1", "--until", "main"]);
    let answer = json(&output);
    assert_eq!(output.status.code(), Some(0), "{answer}");
    assert_eq!(answer["declared_before"]["declared"], "missing");
    assert_eq!(answer["health_before"], Value::Null);
    for list in ["docs", "books", "links"] {
        let all_after = answer[list]
            .as_array()
            .unwrap()
            .iter()
            .all(|item| item["sides"]["on"] == "after");
        assert!(all_after, "{list}: {answer}");
    }
    assert_eq!(answer["books"].as_array().unwrap().len(), 2);
    let links = answer["links"].as_array().unwrap();
    assert!(!links.is_empty(), "{answer}");
    assert!(
        links
            .iter()
            .all(|link| link["only_gaps"]["compared"] == "one_side"),
        "{answer}"
    );

    // `.git` changes as Git keeps its own state; the project's files do not.
    let unchanged = |files: &std::collections::BTreeMap<std::path::PathBuf, Option<Vec<u8>>>| {
        files
            .iter()
            .filter(|(path, _)| !path.starts_with(project.0.join(".git")))
            .map(|(path, bytes)| (path.clone(), bytes.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        unchanged(&project.files()),
        unchanged(&files),
        "nothing is written"
    );
}

#[test]
fn two_directories_are_told_side_by_side() {
    let project = Project::empty("contrast-files");
    approved_requirements(&project);
    let before = project.0.with_file_name(format!(
        "{}-before",
        project.0.file_name().unwrap().to_string_lossy()
    ));
    copy(&project.0, &before);
    doc(&project.0, "reqs", "R", 1, 1, "one, edited", &[]);
    let files = project.files();
    let output = project.run(&["contrast", "--before", before.to_str().unwrap()]);
    let answer = json(&output);
    fs::remove_dir_all(&before).unwrap();
    assert_eq!(output.status.code(), Some(0), "{answer}");
    assert_eq!(project.files(), files, "nothing is written");
    assert_eq!(
        answer["way"],
        format!("files: {} -> the project root", before.display())
    );
    let one = entry(&answer, "requirement:R-1");
    assert_eq!(one["content"], "differs");
    assert_eq!(one["sides"]["after"]["standing"], "stale");
    assert_eq!(answer["hidden"], 1, "R-2 is the same at both");
}

#[test]
fn a_change_not_named_as_one_way_is_a_request_error() {
    let project = Project::empty("contrast-request");
    approved_requirements(&project);
    for args in [
        &["contrast"][..],
        &["contrast", "--since", "HEAD", "--before", "."],
        &["contrast", "--before", "/no/such/directory/here"],
    ] {
        let output = project.run(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
    }
}

#[test]
fn a_root_with_no_declaration_still_stops_a_command_of_one_side() {
    let project = Project::empty("contrast-undeclared-root");
    let output = project.run(&["status"]);
    let answer = json(&output);
    assert_eq!(output.status.code(), Some(3), "{answer}");
    assert_eq!(answer["error"], "failed");
    assert!(
        answer["messages"][0]
            .as_str()
            .unwrap()
            .contains("no declaration of the books"),
        "{answer}"
    );
}
