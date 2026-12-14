//! How strongly a name with nothing there counts (#326), on the binary and a small
//! project of files: with no `[check]`, or `absent = "warn"`, `check` lists the name
//! and stays clean, with a line on stderr; with `absent = "error"` the name is a fault
//! of `check` and of the gate, with no line, and its entry of `absent` is the same and
//! still carries what settles it; a word that is no strength is a problem of the
//! declaration.

mod common;

use common::{BOOKS, NOTE, Project, json, stderr_lines};

/// The project of one note that names `later.rs` under `files`, with nothing there,
/// and `check` written after the books as it is.
fn project(name: &str, check: &str) -> Project {
    let books = format!(
        "{BOOKS}[[book.link]]\nname = \"files\"\ntarget = \"artifact\"\nspace = \"file\"\nmeans = \"depends\"\n{check}"
    );
    let note = NOTE.replace(
        "title: \"A note\"\n",
        "title: \"A note\"\nfiles: [\"later.rs\"]\n",
    );
    Project::with(name, &books, &note)
}

/// The lines of stderr that tell a name with nothing there.
fn nothing_lines(output: &std::process::Output) -> Vec<String> {
    stderr_lines(output)
        .into_iter()
        .filter(|line| line.contains("which has nothing behind it"))
        .collect()
}

#[test]
fn with_no_strength_declared_or_warn_a_name_with_nothing_there_leaves_check_clean() {
    for (name, check) in [
        ("absent-none", ""),
        ("absent-table", "[check]\n"),
        ("absent-warn", "[check]\nabsent = \"warn\"\n"),
    ] {
        let project = project(name, check);
        let out = project.run(&["check"]);
        assert_eq!(out.status.code(), Some(0), "{check:?}: {}", json(&out));
        let answer = json(&out);
        assert_eq!(answer["clean"], true, "{check:?}");
        assert_eq!(answer["faults"], serde_json::json!([]), "{check:?}");
        assert_eq!(answer["absent"][0]["name"], "later.rs", "{check:?}");
        assert_eq!(
            nothing_lines(&out),
            ["warning: note:N-1 names later.rs in file, which has nothing behind it"],
            "{check:?}"
        );
    }
}

#[test]
fn declared_at_error_a_name_with_nothing_there_fails_check_and_keeps_what_settles_it() {
    let warned = project("absent-warned", "");
    let warned = json(&warned.run(&["check"]));
    let project = project("absent-error", "[check]\nabsent = \"error\"\n");
    let out = project.run(&["check"]);
    assert_eq!(out.status.code(), Some(1), "{}", json(&out));
    let answer = json(&out);
    assert_eq!(answer["clean"], false);
    let faults = answer["faults"].as_array().unwrap();
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert_eq!(faults[0]["kind"], "absent");
    assert_eq!(faults[0]["doc"]["key"], "note:N-1");
    assert_eq!(faults[0]["link"], "files");
    assert_eq!(faults[0]["name"], "later.rs");
    assert_eq!(faults[0]["space"], "file");
    assert_eq!(
        faults[0]["detail"],
        "note:N-1 names later.rs in file, which has nothing behind it"
    );
    // The entry is the one a project that declares nothing gets, with what settles it.
    assert_eq!(answer["absent"], warned["absent"]);
    assert!(answer["absent"][0].get("next").is_some(), "{answer}");
    assert!(answer["absent"][0].get("steps").is_some(), "{answer}");
    // It fails, and the answer is shown: no line on stderr says it.
    assert_eq!(nothing_lines(&out), Vec::<String>::new());
}

#[test]
fn declared_at_error_a_name_with_nothing_there_fails_the_gate() {
    let gate = |project: &Project| {
        let out = project.run(&["gate"]);
        (out.status.code(), json(&out))
    };
    let (code, answer) = gate(&project(
        "absent-gate-error",
        "[check]\nabsent = \"error\"\n",
    ));
    assert_eq!(code, Some(1), "{answer}");
    assert_eq!(answer["parts"]["check"]["verdict"], "fails", "{answer}");
    assert_eq!(
        answer["parts"]["check"]["answer"]["faults"][0]["kind"], "absent",
        "{answer}"
    );
    let (_, answer) = gate(&project("absent-gate-none", ""));
    assert_eq!(answer["parts"]["check"]["verdict"], "passes", "{answer}");
}

#[test]
fn a_strength_that_is_no_word_of_one_is_a_problem_of_the_declaration() {
    let project = project("absent-fatal", "[check]\nabsent = \"fatal\"\n");
    let out = project.run(&["check"]);
    assert_eq!(out.status.code(), Some(1), "{}", json(&out));
    let answer = json(&out);
    assert_eq!(answer["clean"], false);
    assert_eq!(
        answer["schema_problems"],
        serde_json::json!([
            "`[check]`: the strength of `absent` is \"fatal\", and it takes one of \"warn\", \"error\""
        ])
    );
}
