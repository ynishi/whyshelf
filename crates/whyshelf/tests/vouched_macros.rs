//! The macros a project vouches for, on the binary and a small project in a Git
//! repository: a link with the preset `test` covers the `.rs` files under `src`,
//! taking each part of the listing whole through `tests`, and the declaration says
//! `[space.rust-test] vouch = ["call arch_lint::check"]`.
//!
//! A file whose top calls `arch_lint::check!` is listed whole, so `check` is clean
//! once the note names its test, with no document naming the file whole; with no word
//! it is a part of the listing, a gap until the file is named whole. `map` answers the
//! words of each space as written. A key the table of a space does not know is refused
//! with the declaration.

mod common;

use std::fs;
use std::process::{Command, Output};

use common::{BOOKS, NOTE, Project, apart_from_git, json};

/// The link `tests` to files, and the link `cases` to tests that covers the `.rs`
/// files under `src`, taking each part whole through `tests`.
const COVERING: &str = "[[book.link]]\nname = \"tests\"\ntarget = \"artifact\"\nspace = \"file\"\nmeans = \"depends\"\ncompare = \"lines\"\n\n[[book.link]]\nname = \"cases\"\ntarget = \"artifact\"\npreset = \"test\"\ncover = { include = [\"src/**/*.rs\"], parts = { whole = \"tests\" } }\n";

/// What the declaration says to the space `rust-test`.
const VOUCHED: &str = "\n[space.rust-test]\nvouch = [\"call arch_lint::check\"]\n";

/// A file whose top calls a macro of a crate, beside its test.
const ARCH: &str = "arch_lint::check!();\n\n#[test]\nfn holds() {}\n";

/// The note, its link `cases` naming the test of `src/arch.rs`.
fn note() -> String {
    NOTE.replace(
        "title: \"A note\"\n",
        "title: \"A note\"\ncases: [\"src/arch.rs::holds\"]\ntests: []\n",
    )
}

/// A project of `books`, the note and `src/arch.rs`, in a Git repository.
fn project(name: &str, books: &str) -> Project {
    let project = Project::with(&format!("vouched-macros-{name}"), books, &note());
    fs::create_dir_all(project.0.join("src")).unwrap();
    fs::write(project.0.join("src/arch.rs"), ARCH).unwrap();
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

#[test]
fn a_call_the_declaration_vouches_for_makes_its_file_whole_and_map_says_the_words() {
    // With no word, the call may make a test: the file is a part, a gap of the cover.
    let bare = project("bare", &format!("{BOOKS}{COVERING}"));
    let output = bare.run(&["check"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let answer = json(&output);
    assert_eq!(
        answer["artifact_uncovered"][0]["name"], "src/arch.rs",
        "{answer}"
    );
    assert_eq!(answer["artifact_uncovered"][0]["of"], "part", "{answer}");

    // Vouched for: the file is listed whole, its test reached by the note.
    let vouched = project("vouched", &format!("{BOOKS}{COVERING}{VOUCHED}"));
    let output = vouched.run(&["check"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let answer = json(&output);
    assert_eq!(answer["clean"], true, "{answer}");
    assert_eq!(answer["artifact_uncovered"], serde_json::json!([]));
    let link = &answer["artifact_cover"][0];
    assert_eq!(link["completeness"], "all", "{link}");
    assert_eq!(link["selected"], 1, "{link}");
    assert_eq!(link["gaps"], 0, "{link}");

    // `map` answers the words, by space, as written; none for a project with none.
    let output = vouched.run(&["map"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        json(&output)["vouch"],
        serde_json::json!({"rust-test": ["call arch_lint::check"]})
    );
    let output = bare.run(&["map"]);
    assert_eq!(json(&output)["vouch"], serde_json::json!({}));
    // A declaration that cannot be read (a word for `file`, which reads none): its
    // problems, and no word.
    let invalid = project(
        "invalid",
        &format!("{BOOKS}{COVERING}\n[space.file]\nvouch = [\"call x\"]\n"),
    );
    let answer = json(&invalid.run(&["map"]));
    assert_ne!(answer["schema_problems"], serde_json::json!([]), "{answer}");
    assert_eq!(answer["vouch"], serde_json::json!({}), "{answer}");
}

#[test]
fn a_key_the_table_of_a_space_does_not_know_is_refused_with_the_declaration() {
    let books =
        format!("{BOOKS}{COVERING}\n[space.rust-test]\nmacros = [\"call arch_lint::check\"]\n");
    let project = project("unknown-key", &books);
    let output = project.run(&["check"]);
    assert_ne!(output.status.code(), Some(0), "{}", stderr(&output));
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        stderr(&output)
    );
    assert!(said.contains("macros"), "{said}");
}
