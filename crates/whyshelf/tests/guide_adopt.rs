//! The topic `adopt`, followed on the binary: on a project that has a spec file and a
//! changelog, the declaration and the lines the topic shows (the same files it puts
//! in its text) make documents that are all pending and pass `check`, with one
//! requirement no verification reaches listed as a warning, and approve nothing and
//! change no file of the project. The declaration lets only the group `maintainers`
//! exempt: a name outside it is refused (exit 1, no record written), also after
//! another book is added to the declaration, and a name in it exempts.

mod common;

use std::fs;
use std::process::{Command, Output};

use common::{Project, apart_from_git, json, succeeded};

/// The declaration the topic shows, as the topic puts it in its text.
const DECLARATION: &str = include_str!("../src/books/guide/adopt-books.toml");
/// The lines the topic shows, as the topic puts them in its text.
const LINES: &str = include_str!("../src/books/guide/adopt-lines.jsonl");

const SPEC: &str = "# Tasks\n\n## Task ids\n\nA new task takes the next id.\n";
const CHANGELOG: &str = "# Changelog\n\n## 0.2.0\n\n- Completing a completed task succeeds.\n";
const README: &str = "# Tasks\n\nA small task list.\n";
const TESTS: &str = "def test_add_assigns_next_id():\n    assert True\n\n\ndef test_complete_twice():\n    assert True\n";

/// The binary run on the project as the person `actor`, who writes that name.
fn run_as(project: &Project, actor: &str, args: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_whyshelf"));
    apart_from_git(&mut command, &project.0)
        .arg("--root")
        .arg(&project.0)
        .args(args)
        .env("WHYSHELF_ACTOR", actor)
        .output()
        .expect("the binary runs")
}

/// How many records the ledger holds.
fn records(project: &Project) -> usize {
    fs::read_dir(project.0.join(".whyshelf/ledger"))
        .map(|dir| dir.count())
        .unwrap_or(0)
}

/// A refusal of `judge exempt` of REQ-2, from the link `checks`, by `actor`: it
/// exits 1 and writes no record.
fn exempt_is_refused(project: &Project, actor: &str) {
    let before = records(project);
    let output = run_as(
        project,
        actor,
        &[
            "judge",
            "exempt",
            "REQ-2",
            "--from",
            "verification.checks",
            "--reason",
            "no test yet, kept on purpose",
        ],
    );
    assert_eq!(
        output.status.code(),
        Some(1),
        "{actor}: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert_eq!(records(project), before, "{actor}: a record was written");
}

#[test]
fn following_adopt_gives_pending_documents_that_pass_check_and_approves_nothing() {
    let project = Project::empty("guide-adopt");
    let root = &project.0;
    for (path, text) in [
        ("docs/spec.md", SPEC),
        ("CHANGELOG.md", CHANGELOG),
        ("README.md", README),
        ("tests/test_store.py", TESTS),
    ] {
        let file = root.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
    let mut git = Command::new("git");
    let init = apart_from_git(&mut git, root)
        .current_dir(root)
        .args(["init", "-q"])
        .output()
        .expect("git runs");
    assert!(init.status.success(), "{init:?}");

    fs::create_dir_all(root.join(".whyshelf")).unwrap();
    fs::write(root.join(".whyshelf/books.toml"), DECLARATION).unwrap();
    let lines = root.join("adopt-lines.jsonl");
    fs::write(&lines, LINES).unwrap();
    let spec_before = fs::read(root.join("docs/spec.md")).unwrap();

    // The topic puts both examples in its text, as they are.
    let guide = project.run(&["guide", "adopt"]);
    succeeded(&guide);
    let text = json(&guide)["text"].as_str().unwrap().to_owned();
    assert!(text.contains(DECLARATION), "{text}");
    assert!(text.contains(LINES), "{text}");

    // One run writes every document.
    let new = project.run(&["new", "--from", lines.to_str().unwrap()]);
    succeeded(&new);

    // `check` passes, and lists the requirement no verification reaches.
    let check = project.run(&["check"]);
    succeeded(&check);
    let answer = json(&check);
    assert_eq!(answer["clean"], true, "{answer}");
    let uncovered = answer["uncovered"].as_array().unwrap();
    assert_eq!(uncovered.len(), 1, "{answer}");
    assert_eq!(uncovered[0]["doc"]["key"], "requirement:REQ-2", "{answer}");
    assert_eq!(uncovered[0]["severity"], "warn", "{answer}");
    let tests = answer["artifact_uncovered"].as_array().unwrap();
    assert_eq!(tests.len(), 1, "{answer}");
    assert_eq!(
        tests[0]["name"], "tests/test_store.py::test_complete_twice",
        "{answer}"
    );

    // Every document is pending, and nothing was approved.
    let status = json(&project.run(&["status"]));
    let docs = status["docs"].as_array().unwrap();
    assert_eq!(docs.len(), 3, "{status}");
    assert!(
        docs.iter().all(|doc| doc["declared"] == "pending"),
        "{status}"
    );
    assert_eq!(records(&project), 0);
    // The spec file is as it was.
    assert_eq!(fs::read(root.join("docs/spec.md")).unwrap(), spec_before);

    // A name outside the group is refused.
    exempt_is_refused(&project, "mallory");

    // A book added to the end of the declaration takes no rule: the rule stays with
    // the book it was written in. The book has its directory, since `check` is not run.
    let books = fs::read_to_string(root.join(".whyshelf/books.toml")).unwrap();
    fs::write(
        root.join(".whyshelf/books.toml"),
        format!(
            "{books}\n[[book]]\nname = \"note\"\ndir = \"books/note\"\nkey = {{ prefix = \"N\" }}\n"
        ),
    )
    .unwrap();
    fs::create_dir_all(root.join("books/note")).unwrap();
    exempt_is_refused(&project, "mallory");

    // A name of the group exempts, and one record is written.
    let output = run_as(
        &project,
        "ana",
        &[
            "judge",
            "exempt",
            "REQ-2",
            "--from",
            "verification.checks",
            "--reason",
            "no test yet, kept on purpose",
        ],
    );
    succeeded(&output);
    assert_eq!(records(&project), 1);
}
