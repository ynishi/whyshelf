//! `stats` on the binary and a small project of files: the answer has its version,
//! counts two approvals of one note as one approved again and two runs, carries a
//! drawing, is the same (its drawing too) twice, echoes `--since` and lists no
//! approval before it, is the error of a request for a `--since` that is no time,
//! and creates and changes no file.
//!
//! The project is made under the system's temporary directory with the standard
//! library only, and removed when the test ends.

mod common;

use common::{Project, json};

/// One book of notes, with no field of a title.
const STATS_BOOKS: &str = "[[book]]\nname = \"note\"\ndir = \"notes\"\nkey = { prefix = \"N\" }\n";

/// The note N-1, with no title.
const STATS_NOTE: &str =
    "---\nid: \"01a1c4f0-0000-7000-8000-000000000001\"\nkey: \"N-1\"\n---\nThe body.\n";

const READS: [&[&str]; 2] = [&["stats"], &["stats", "--since", "2020-01-01"]];

#[test]
fn stats_answers_from_the_ledger_and_the_same_twice() {
    let project = Project::with("stats-answer", STATS_BOOKS, STATS_NOTE);
    // The second approval repeats the first (it is fresh), so it is made with
    // `--again`, as a person who read the document again makes it.
    for again in [&[][..], &["--again"][..]] {
        let mut args = vec!["judge", "approve", "N-1"];
        args.extend_from_slice(again);
        assert_eq!(project.run(&args).status.code(), Some(0));
    }
    let first = project.run(&["stats"]);
    assert_eq!(first.status.code(), Some(0));
    let answer = json(&first);
    assert_eq!(answer["version"], 2);
    assert_eq!(answer["since"], serde_json::Value::Null);
    let doc = &answer["approvals"]["docs"][0];
    assert_eq!(doc["doc"]["key"], "note:N-1");
    assert_eq!(
        (doc["approvals"].as_u64(), doc["again"].as_u64()),
        (Some(2), Some(1))
    );
    assert_eq!(answer["approvals"]["books"][0]["book"], "note");
    assert_eq!(answer["pending"][0]["count"], 1);
    // Two `judge approve` runs, each one run.
    assert_eq!(answer["runs"]["count"], 2);
    // The drawing is text for a person, and the same on another run.
    let drawing = answer["drawing"].as_str().expect("the drawing is a string");
    assert!(!drawing.is_empty());
    assert_eq!(
        json(&project.run(&["stats"]))["drawing"].as_str(),
        Some(drawing),
        "the same drawing twice"
    );
    assert_eq!(
        first.stdout,
        project.run(&["stats"]).stdout,
        "the same twice"
    );

    let since = json(&project.run(&["stats", "--since", "2999-01-01"]));
    assert_eq!(since["since"], "2999-01-01");
    assert_eq!(since["approvals"]["docs"], serde_json::json!([]));
    let wrong = project.run(&["stats", "--since", "never"]);
    assert_eq!(wrong.status.code(), Some(2));
    assert_eq!(json(&wrong)["error"], "request");
}

#[test]
fn stats_creates_and_changes_no_file() {
    let project = Project::with("stats-reads", STATS_BOOKS, STATS_NOTE);
    // Before any approval: no ledger directory exists, and none may be made.
    let before = project.files();
    for args in READS {
        assert_eq!(json(&project.run(args))["version"], 2, "{args:?}");
    }
    assert_eq!(project.files(), before, "before an approval");
    assert!(!project.0.join(".whyshelf/ledger").exists());

    assert_eq!(
        project.run(&["judge", "approve", "N-1"]).status.code(),
        Some(0)
    );
    let before = project.files();
    for args in READS {
        project.run(args);
    }
    assert_eq!(project.files(), before, "after an approval");
}
