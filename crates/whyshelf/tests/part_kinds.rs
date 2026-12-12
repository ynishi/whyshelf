//! What keeps a part of a listing from being listed whole, and how strongly a part is
//! held, on the binary and a small project in a Git repository: a link with the preset
//! `test` covers the `.rs` files under `src`, taking each part of the listing whole
//! through `tests`.
//!
//! A file whose top calls a macro of a crate may hold tests the scan does not see and
//! docs it cannot name; a file whose docs are made by `concat!` has docs the scan does
//! not read. `cover` answers the kinds of each part as `kinds`, and `check` as
//! `part_kinds` of each part nobody reaches. An `error` cover whose `parts` say
//! `strength = "warn"` lists such a part at `warn`, leaves `check` clean and says so on
//! stderr, while a test of a file listed whole that nobody names is still a gap at
//! `error`; `parts` held above a `warn` cover, and a word that is no strength, are
//! refused with the declaration; `parts` with no strength hold a part at the cover's.

mod common;

use std::fs;
use std::process::{Command, Output};

use common::{BOOKS, NOTE, Project, apart_from_git, json};

/// The link `tests` to files, and the link `cases` to tests that covers the `.rs`
/// files under `src` at `strength`, taking each part whole through `tests` with
/// `parts_more` written after `whole`.
fn covering(strength: &str, parts_more: &str) -> String {
    format!(
        "{BOOKS}[[book.link]]\nname = \"tests\"\ntarget = \"artifact\"\nspace = \"file\"\nmeans = \"depends\"\ncompare = \"lines\"\n\n[[book.link]]\nname = \"cases\"\ntarget = \"artifact\"\npreset = \"test\"\ncover = {{ strength = \"{strength}\", include = [\"src/**/*.rs\"], parts = {{ whole = \"tests\"{parts_more} }} }}\n"
    )
}

/// A file whose top calls a macro of a crate, beside its test.
const ARCH: &str = "arch_lint::check!();\n\n#[test]\nfn holds() {}\n";

/// A file whose docs are made by `concat!`, and that holds no test.
const DOCS: &str = "#[doc = concat!(\"a\", \"b\")]\npub fn f() {}\n";

/// A file listed whole: one plain test.
const PLAIN: &str = "#[test]\nfn one() {}\n";

/// The note, its link `cases` naming `cases`, and no file under `tests`.
fn note_on(cases: &[&str]) -> String {
    let quoted: Vec<String> = cases.iter().map(|c| format!("\"{c}\"")).collect();
    NOTE.replace(
        "title: \"A note\"\n",
        &format!(
            "title: \"A note\"\ncases: [{}]\ntests: []\n",
            quoted.join(", ")
        ),
    )
}

/// A project of `books`, the note naming the test of `src/plain.rs`, `src/arch.rs`,
/// `src/docs.rs` and `src/plain.rs`, in a Git repository.
fn project(name: &str, books: &str) -> Project {
    let project = Project::with(
        &format!("part-kinds-{name}"),
        books,
        &note_on(&["src/plain.rs::one"]),
    );
    fs::create_dir_all(project.0.join("src")).unwrap();
    fs::write(project.0.join("src/arch.rs"), ARCH).unwrap();
    fs::write(project.0.join("src/docs.rs"), DOCS).unwrap();
    fs::write(project.0.join("src/plain.rs"), PLAIN).unwrap();
    let status = apart_from_git(&mut Command::new("git"), &project.0)
        .arg("-C")
        .arg(&project.0)
        .args(["init", "-q"])
        .status()
        .expect("git runs");
    assert!(status.success(), "git init");
    project
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// What `check` answers of each part nobody reaches: its name, its strength and its
/// kinds.
fn uncovered(answer: &serde_json::Value) -> Vec<serde_json::Value> {
    answer["artifact_uncovered"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| serde_json::json!([u["name"], u["of"], u["severity"], u["part_kinds"]]))
        .collect()
}

#[test]
fn a_part_tells_its_kinds_in_cover_and_check_at_the_strength_of_its_cover() {
    // `parts` with no strength: each part is a gap at the cover's, as before.
    let project = project("kinds", &covering("error", ""));
    let output = project.run(&["check"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let answer = json(&output);
    assert_eq!(answer["clean"], false, "{answer}");
    assert_eq!(
        uncovered(&answer),
        [
            serde_json::json!([
                "src/arch.rs",
                "part",
                "error",
                ["unseen_names", "unnamed_docs"]
            ]),
            serde_json::json!(["src/docs.rs", "part", "error", ["unnamed_docs"]]),
        ]
    );
    // `cover` tells the kinds of each part beside the adapter's sentence.
    let output = project.run(&["cover"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let cover = json(&output);
    let parts: Vec<serde_json::Value> = cover["links"][0]["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|part| serde_json::json!([part["name"], part["read"], part["kinds"]]))
        .collect();
    assert_eq!(
        parts,
        [
            serde_json::json!(["src/arch.rs", "found", ["unseen_names", "unnamed_docs"]]),
            serde_json::json!(["src/docs.rs", "found", ["unnamed_docs"]]),
        ]
    );
}

#[test]
fn an_error_cover_whose_parts_are_lowered_to_warn_leaves_check_clean_and_says_so_on_stderr() {
    let project = project("lowered", &covering("error", ", strength = \"warn\""));
    let output = project.run(&["check"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let answer = json(&output);
    assert_eq!(answer["clean"], true, "{answer}");
    assert_eq!(
        uncovered(&answer),
        [
            serde_json::json!([
                "src/arch.rs",
                "part",
                "warn",
                ["unseen_names", "unnamed_docs"]
            ]),
            serde_json::json!(["src/docs.rs", "part", "warn", ["unnamed_docs"]]),
        ]
    );
    let said = stderr(&output);
    assert!(
        said.contains(
            "warning: `src/arch.rs` in `file` is reached by no note.cases (parts = { strength = \"warn\" }), a part taken whole through note.tests"
        ),
        "{said}"
    );
    // A name of a file listed whole that nobody reaches keeps the strength of the
    // cover, and fails the check, while the parts stay at `warn`.
    fs::write(project.0.join("notes/N-1.md"), note_on(&[])).unwrap();
    let output = project.run(&["check"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let answer = json(&output);
    assert_eq!(answer["clean"], false, "{answer}");
    // The names of a link come before its parts.
    assert_eq!(
        uncovered(&answer),
        [
            serde_json::json!(["src/plain.rs::one", "name", "error", null]),
            serde_json::json!([
                "src/arch.rs",
                "part",
                "warn",
                ["unseen_names", "unnamed_docs"]
            ]),
            serde_json::json!(["src/docs.rs", "part", "warn", ["unnamed_docs"]]),
        ]
    );
}

#[test]
fn parts_held_above_a_warn_cover_or_at_no_strength_are_refused_with_the_declaration() {
    for (name, books, word) in [
        ("above", covering("warn", ", strength = \"error\""), "error"),
        (
            "no-word",
            covering("error", ", strength = \"sometimes\""),
            "sometimes",
        ),
    ] {
        let project = project(name, &books);
        let output = project.run(&["check"]);
        assert_ne!(output.status.code(), Some(0), "{}", stderr(&output));
        let said = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            stderr(&output)
        );
        assert!(
            said.contains(&format!("have the strength \\\"{word}\\\""))
                || said.contains(&format!("have the strength \"{word}\"")),
            "{name}: {said}"
        );
    }
}
