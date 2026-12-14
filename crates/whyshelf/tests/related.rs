//! `related`, on the binary and a project the tests write: a document and a draft (from
//! the standard input and from a file) list the approved documents that share their
//! tags, words or artifacts, ranked, each with what it shares and no score; pending,
//! retired and invalid documents are no candidates; two runs give the same bytes; ten
//! are shown, with the counts and the command that shows every one; and the errors
//! are answered with their class.

mod common;

use std::collections::BTreeSet;

use common::{Project, doc, json, succeeded};
use serde_json::{Value, json as value};

/// A vocabulary, and two books with a field of tags of it and a link to files.
const BOOKS: &str = r#"[[vocabulary]]
name = "topics"
words = ["gate", "ledger", "release", "docs"]

[[book]]
name = "note"
dir = "notes"
key = { prefix = "N" }
[[book.field]]
name = "title"
type = "text"
required = true
[[book.field]]
name = "about"
type = { tags = "topics" }
[[book.link]]
name = "files"
target = "artifact"
space = "file"
means = "informs"

[[book]]
name = "memo"
dir = "memos"
key = { prefix = "M" }
[[book.field]]
name = "title"
type = "text"
required = true
[[book.field]]
name = "about"
type = { tags = "topics" }
[[book.link]]
name = "files"
target = "artifact"
space = "file"
means = "informs"
"#;

/// The text of a draft that is about what N-1 is about.
const DRAFT: &str = "Gate rules. The gate holds.\n";

/// The project: N-1, the one asked about (`gate`, `src/gate.rs`); N-2 to N-12, which
/// share `gate` and the word `gate`; N-13 pending and N-14 retired, which share them
/// too; N-15, which writes a word the vocabulary lacks, and is no valid document; N-16,
/// which shares nothing; M-1, which shares `src/gate.rs` alone. Every valid document
/// but N-13 is approved.
fn project(name: &str) -> Project {
    let project = Project::empty(name);
    project.write(".whyshelf/books.toml", BOOKS);
    let note = |n: u32, title: &str, entries: &str, body: &str| {
        project.write(
            &format!("notes/N-{n}.md"),
            doc("N", 0, n, title, entries, body),
        );
    };
    note(
        1,
        "Gate rules",
        "about: [gate]\nfiles: [src/gate.rs]\n",
        "The gate holds.",
    );
    for n in 2..=14 {
        note(
            n,
            &format!("Gate note {n}"),
            "about: [gate]\n",
            "Another gate note.",
        );
    }
    note(15, "Broken", "about: [nope]\n", "Not valid.");
    note(16, "Unrelated", "about: [docs]\n", "Nothing shared here.");
    project.write(
        "memos/M-1.md",
        doc(
            "M",
            1,
            1,
            "Memo",
            "about: [release]\nfiles: [src/gate.rs]\n",
            "Code.",
        ),
    );
    let mut approve: Vec<String> = vec!["judge".to_owned(), "approve".to_owned()];
    approve.extend((1..=12).map(|n| format!("N-{n}")));
    approve.extend(["N-14", "N-16", "M-1"].map(str::to_owned));
    let approve: Vec<&str> = approve.iter().map(String::as_str).collect();
    succeeded(&project.run(&approve));
    succeeded(&project.run(&["judge", "retire", "N-14"]));
    project
}

/// The keys of the documents an answer lists, in order.
fn keys(answer: &Value) -> Vec<String> {
    answer["related"]
        .as_array()
        .unwrap_or_else(|| panic!("a list of related documents: {answer}"))
        .iter()
        .map(|related| related["doc"]["key"].as_str().unwrap().to_owned())
        .collect()
}

/// The candidates N-1 is about: every note that shares `gate` and is approved, and M-1.
fn candidates() -> BTreeSet<String> {
    let mut expected: BTreeSet<String> = (2..=12).map(|n| format!("note:N-{n}")).collect();
    expected.insert("memo:M-1".to_owned());
    expected
}

/// The entry of `key` in an answer.
fn entry<'a>(answer: &'a Value, key: &str) -> &'a Value {
    answer["related"]
        .as_array()
        .unwrap()
        .iter()
        .find(|related| related["doc"]["key"] == key)
        .unwrap_or_else(|| panic!("{key} is listed: {answer}"))
}

#[test]
fn a_document_lists_the_approved_documents_that_share_its_tags_words_or_artifacts() {
    let project = project("related-doc");
    let output = project.run(&["related", "N-1", "--all"]);
    succeeded(&output);
    let answer = json(&output);
    assert_eq!(answer["query"]["doc"]["key"], "note:N-1");
    let listed: BTreeSet<String> = keys(&answer).into_iter().collect();
    // Not N-1 itself, not pending N-13, not retired N-14, not invalid N-15, not N-16.
    assert_eq!(listed, candidates());

    let memo = entry(&answer, "memo:M-1");
    assert_eq!(memo["standing"], "fresh");
    assert_eq!(memo["tags"], value!([]));
    assert_eq!(memo["artifacts"][0]["space"], "file");
    assert_eq!(memo["artifacts"][0]["name"], "src/gate.rs");
    let note = entry(&answer, "note:N-2");
    assert_eq!(
        note["tags"],
        value!([{"vocabulary": "topics", "word": "gate"}])
    );
    assert!(
        note["words"]["shared"]
            .as_array()
            .unwrap()
            .contains(&value!("gate")),
        "{note}"
    );
    // The order only ranks: no entry carries a number of it.
    for related in answer["related"].as_array().unwrap() {
        let fields: BTreeSet<&str> = related
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            fields,
            BTreeSet::from(["doc", "standing", "tags", "words", "artifacts"]),
            "{related}"
        );
    }
}

#[test]
fn a_draft_from_the_standard_input_or_a_file_lists_the_same() {
    let project = project("related-draft");
    let args = |draft: &str| -> Vec<String> {
        [
            "related",
            "--draft",
            draft,
            "--tag",
            "gate",
            "--artifact",
            "src/gate.rs",
            "--artifact",
            "src/none.rs",
            "--all",
        ]
        .map(str::to_owned)
        .to_vec()
    };
    let from_stdin = args("-");
    let from_stdin: Vec<&str> = from_stdin.iter().map(String::as_str).collect();
    let output = project.run_with_stdin(&from_stdin, DRAFT);
    succeeded(&output);
    let stdin = json(&output);

    // A draft is no document: N-1 is a candidate of it too.
    let mut expected = candidates();
    expected.insert("note:N-1".to_owned());
    let listed: BTreeSet<String> = keys(&stdin).into_iter().collect();
    assert_eq!(listed, expected);
    assert_eq!(
        stdin["query"]["draft"]["tags"],
        value!([{"vocabulary": "topics", "word": "gate"}])
    );
    let names = &stdin["query"]["draft"]["artifacts"];
    assert_eq!(names[0]["name"], "src/gate.rs");
    assert_eq!(names[0]["keys"][0]["space"], "file");
    assert_eq!(names[0]["keys"][0]["name"], "src/gate.rs");
    // A name no document writes is taken as no artifact, and is no error.
    assert_eq!(names[1]["name"], "src/none.rs");
    assert_eq!(names[1]["keys"], value!([]));
    // The standard input cannot be read again: no command asks it again.
    assert_eq!(stdin["next"], value!([]));

    let file = project.write("drafts/draft.md", DRAFT);
    let from_file = args(&file.display().to_string());
    let from_file: Vec<&str> = from_file.iter().map(String::as_str).collect();
    let output = project.run(&from_file);
    succeeded(&output);
    let read = json(&output);
    assert_eq!(read["related"], stdin["related"]);
    assert_eq!(read["counts"], stdin["counts"]);
}

#[test]
fn two_runs_give_the_same_bytes() {
    let project = project("related-twice");
    let first = project.run(&["related", "N-1"]);
    let second = project.run(&["related", "N-1"]);
    succeeded(&first);
    assert_eq!(first.stdout, second.stdout);
}

#[test]
fn ten_are_shown_with_the_counts_and_the_command_that_shows_every_one() {
    let project = project("related-cut");
    let output = project.run(&["related", "N-1"]);
    succeeded(&output);
    let answer = json(&output);
    assert_eq!(keys(&answer).len(), 10);
    assert_eq!(answer["counts"], value!({"total": 12, "shown": 10}));
    let root = project.0.display().to_string();
    assert_eq!(
        answer["next"],
        value!([format!("whyshelf --root={root} related note:N-1 --all")])
    );

    let output = project.run(&["related", "N-1", "--all"]);
    succeeded(&output);
    let answer = json(&output);
    assert_eq!(keys(&answer).len(), 12);
    assert_eq!(answer["counts"], value!({"total": 12, "shown": 12}));
    assert_eq!(answer["next"], value!([]));

    // A draft of a file is asked again with its file, its words and its names.
    let file = project
        .write("drafts/draft.md", DRAFT)
        .display()
        .to_string();
    let output = project.run(&["related", "--draft", &file, "--tag", "gate"]);
    succeeded(&output);
    assert_eq!(
        json(&output)["next"],
        value!([format!(
            "whyshelf --root={root} related --draft={file} --tag=gate --all"
        )])
    );
}

#[test]
fn the_errors_are_answered_with_their_class() {
    let project = project("related-errors");
    let request = |output: &std::process::Output| {
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        assert_eq!(json(output)["error"], "request");
    };
    // A word no vocabulary has.
    request(&project.run_with_stdin(&["related", "--draft", "-", "--tag", "nope"], DRAFT));
    // A reference that names nothing.
    request(&project.run(&["related", "N-99"]));
    // A document that is not valid has no text to rank by.
    request(&project.run(&["related", "N-15"]));

    // A draft whose file cannot be read: the run failed.
    let gone = project.0.join("drafts/gone.md").display().to_string();
    let output = project.run(&["related", "--draft", &gone]);
    assert_eq!(output.status.code(), Some(3), "{output:?}");
    assert_eq!(json(&output)["error"], "failed");
}

#[test]
fn an_invalid_document_is_no_candidate_and_the_health_tells_it() {
    let project = project("related-health");
    let output = project.run(&["related", "N-1", "--all"]);
    succeeded(&output);
    let answer = json(&output);
    assert!(!keys(&answer).contains(&"note:N-15".to_owned()));
    let invalid: Vec<&str> = answer["health"]["invalid"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file["file"].as_str().unwrap())
        .collect();
    assert_eq!(invalid, ["notes/N-15.md"]);
}
