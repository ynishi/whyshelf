//! The macros rust-test knows to write no test, on the binary and a small package in a
//! Git repository: a link with the preset `test` covers the `.rs` files under `src`,
//! taking each part of the listing whole through `tests`.
//!
//! A file whose macros are all known (a derive of `serde` brought in by a `use`, with
//! its helper attribute, and `#[tokio::main]`) is listed whole, so `check` is clean once
//! a document names its tests, and the doc test on the derived item is listed and found
//! when it is named. Beside a glob `use`, the same derive written by its path is a part
//! again, and `cover` says why. A test named that is not there is absent when only known
//! macros are on its way, and cannot be told when one rust-test does not know is.

mod common;

use std::fs;
use std::process::{Command, Output};

use common::{BOOKS, NOTE, Project, apart_from_git, json};

/// The declaration of a note book whose link `cases` names tests (the preset `test`)
/// and covers those of the `.rs` files under `src`, taking each part of the listing
/// whole through `tests`, a link to files.
const COVERING: &str = "[[book.link]]\nname = \"tests\"\ntarget = \"artifact\"\nspace = \"file\"\nmeans = \"depends\"\ncompare = \"lines\"\n\n[[book.link]]\nname = \"cases\"\ntarget = \"artifact\"\npreset = \"test\"\ncover = { include = [\"src/**/*.rs\"], parts = { whole = \"tests\" } }\n";

/// The manifest of a package `demo` with a library at `src/lib.rs` and a binary at
/// `src/main.rs`.
const MANIFEST: &str = "[package]\nname = \"demo\"\nedition = \"2021\"\n";

/// A library whose struct carries a derive of `serde`, brought in by a `use`, and its
/// helper attribute, with a doc test, and a test.
const LIB: &str = "use serde::Serialize;\n\n/// A value.\n///\n/// ```\n/// let _ = demo::Value;\n/// ```\n#[derive(Debug, Serialize)]\n#[serde(rename_all = \"snake_case\")]\npub struct Value;\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn one() {}\n}\n";

/// A binary whose `main` carries `#[tokio::main]`, and a test.
const MAIN: &str = "#[tokio::main]\nasync fn main() {}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn runs() {}\n}\n";

/// Every name of the two files: the tests, and the doc test of `Value`.
const ALL: [&str; 3] = [
    "src/lib.rs::tests::one",
    "src/lib.rs::Value#1",
    "src/main.rs::tests::runs",
];

/// A list of names, as the front matter writes one.
fn quoted(names: &[&str]) -> String {
    let quoted: Vec<String> = names.iter().map(|t| format!("\"{t}\"")).collect();
    format!("[{}]", quoted.join(", "))
}

/// The note, its link `cases` writing `cases` and its link `tests` writing `files`.
fn note_with(cases: &[&str], files: &[&str]) -> String {
    NOTE.replace(
        "title: \"A note\"\n",
        &format!(
            "title: \"A note\"\ncases: {}\ntests: {}\n",
            quoted(cases),
            quoted(files)
        ),
    )
}

/// The package above in a Git repository, its note naming `cases` under `cases`.
fn project(name: &str, cases: &[&str]) -> Project {
    let project = Project::with(
        &format!("rust-test-known-{name}"),
        &format!("{BOOKS}{COVERING}"),
        &note_with(cases, &[]),
    );
    fs::create_dir_all(project.0.join("src")).unwrap();
    fs::write(project.0.join("Cargo.toml"), MANIFEST).unwrap();
    fs::write(project.0.join("src/lib.rs"), LIB).unwrap();
    fs::write(project.0.join("src/main.rs"), MAIN).unwrap();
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
fn a_file_whose_macros_rust_test_knows_is_listed_whole_with_the_doc_test_of_its_derived_item() {
    let project = project("whole", &ALL);
    let output = project.run(&["check"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let answer = json(&output);
    assert_eq!(answer["clean"], true, "{answer}");
    assert_eq!(answer["artifact_uncovered"], serde_json::json!([]));
    let link = &answer["artifact_cover"][0];
    assert_eq!(link["completeness"], "all", "{link}");
    assert_eq!(link["selected"], 3, "{link}");
    assert_eq!(link["gaps"], 0, "{link}");
    // Each name is there: the doc test on the derived item among them.
    assert_eq!(answer["absent"], serde_json::json!([]), "{answer}");
    assert_eq!(answer["unknown"], serde_json::json!([]), "{answer}");
}

#[test]
fn beside_a_glob_use_a_derive_of_a_crate_by_its_path_keeps_its_file_a_part_and_says_why() {
    let project = project("glob", &ALL);
    fs::write(
        project.0.join("src/glob.rs"),
        "use other::*;\n\n#[derive(serde::Serialize)]\npub struct S;\n\n#[test]\nfn one() {}\n",
    )
    .unwrap();
    let output = project.run(&["check"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let answer = json(&output);
    assert_eq!(
        answer["artifact_uncovered"][0]["name"], "src/glob.rs",
        "{answer}"
    );
    assert_eq!(answer["artifact_uncovered"][0]["of"], "part", "{answer}");
    let cover = json(&project.run(&["cover"]));
    let part = &cover["links"][0]["parts"][0];
    assert_eq!(part["name"], "src/glob.rs", "{cover}");
    assert_eq!(
        part["found"],
        serde_json::json!(["src/glob.rs::one"]),
        "{part}"
    );
    let why = part["why"].as_str().unwrap_or_default();
    assert!(
        why.contains(
            "the attribute `#[derive(serde::Serialize)]` on an item at the top of the file, where a glob `use` of the module may bring in an item named `serde`"
        ),
        "{why}"
    );
    // Named whole under `tests`, the part is reached and the check passes.
    fs::write(
        project.0.join("notes/N-1.md"),
        note_with(&ALL, &["src/glob.rs"]),
    )
    .unwrap();
    let output = project.run(&["check"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
}

#[test]
fn a_test_named_that_is_not_there_is_absent_past_known_macros_and_cannot_be_told_past_others() {
    let project = project("gone", &["src/main.rs::main", "src/made.rs::main"]);
    fs::write(
        project.0.join("src/made.rs"),
        "#[my_runtime::main]\nasync fn main() {}\n",
    )
    .unwrap();
    let answer = json(&project.run(&["check"]));
    // The function of the name carries `#[tokio::main]`, which writes no test: there is
    // no test of the name.
    let absent: Vec<&str> = answer["absent"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|told| told["name"].as_str())
        .collect();
    assert_eq!(absent, ["src/main.rs::main"], "{answer}");
    // One of a macro rust-test does not know may make the test.
    let unknown = answer["unknown"].as_array().unwrap();
    assert_eq!(unknown.len(), 1, "{answer}");
    assert_eq!(unknown[0]["name"], "src/made.rs::main", "{answer}");
    let why = unknown[0]["why"].as_str().unwrap_or_default();
    assert!(
        why.contains("the attribute `#[my_runtime::main]` on the function `main`"),
        "{why}"
    );
}
