//! The kinds of `doctor` that read the shape of the links, on the binary and a small
//! project of notes in a chain: the first note approved in a run of `judge approve` of
//! its own and the two that stand on it in a later run (each run is a process, so the
//! two have different times), `doctor` tells the base left behind, the deep chain, the
//! documents with dependants and the old documents with documents below them, each
//! with the commands that name the document; two runs of `doctor` give the same JSON;
//! and `check` gives the same answer before and after, as `doctor` fails nothing.

mod common;

use std::thread::sleep;
use std::time::Duration;

use common::{Project, json, linked_books, note, succeeded};
use serde_json::Value;

/// Three notes in a chain: `N-2` stands on `N-1`, and `N-3` on `N-2`.
fn chain(name: &str) -> Project {
    let project = Project::with(name, &linked_books(), &note(1, ""));
    project.write("notes/N-2.md", note(2, "on: [N-1]\n"));
    project.write("notes/N-3.md", note(3, "on: [N-2]\n"));
    project
}

/// The `kind` of each finding of an answer of `doctor`, in the order told.
fn kinds(answer: &Value) -> Vec<&str> {
    answer["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["kind"].as_str().unwrap())
        .collect()
}

#[test]
fn doctor_tells_where_to_look_first_from_the_links_and_the_order_of_the_approvals() {
    let project = chain("doctor-shape");
    succeeded(&project.run(&["judge", "approve", "N-1"]));
    sleep(Duration::from_millis(20));
    succeeded(&project.run(&["judge", "approve", "N-2", "N-3"]));

    let checked = project.run(&["check"]);
    let output = project.run(&["doctor"]);
    succeeded(&output);
    let answer = json(&output);

    assert_eq!(
        kinds(&answer),
        [
            "left_behind",
            "deep_chain",
            "wide",
            "wide",
            "old_top",
            "old_top"
        ]
    );
    let findings = answer["findings"].as_array().unwrap();
    // N-1 was approved before both notes that stand on it; N-2 and N-3 were approved
    // in one run, so neither is after the other.
    assert_eq!(findings[0]["doc"]["key"], "note:N-1");
    assert_eq!(findings[0]["after"], 2);
    assert_eq!(findings[0]["below"], 2);
    assert_eq!(findings[0]["rank"], 1);
    // The chain goes down from N-1 to N-3.
    assert_eq!(findings[1]["top"]["key"], "note:N-1");
    assert_eq!(findings[1]["bottom"]["key"], "note:N-3");
    assert_eq!(findings[1]["depth"], 2);
    // N-1 is named by one note and has two below it; N-2 by one, with one below.
    assert_eq!(findings[2]["doc"]["key"], "note:N-1");
    assert_eq!(findings[2]["dependants"], 1);
    assert_eq!(findings[2]["below"], 2);
    assert_eq!(findings[3]["doc"]["key"], "note:N-2");
    // N-1 is first in the three orders, N-2 is not.
    assert_eq!(findings[4]["doc"]["key"], "note:N-1");
    assert_eq!(findings[4]["within"], 1);
    assert_eq!(findings[5]["doc"]["key"], "note:N-2");
    assert_eq!(findings[5]["within"], 2);
    // The commands of each name its document.
    let next = findings[0]["next"].as_array().unwrap();
    assert_eq!(next.len(), 2, "{next:?}");
    assert!(next[0].as_str().unwrap().contains("reach"), "{next:?}");
    assert!(next[1].as_str().unwrap().contains("trace"), "{next:?}");
    for finding in findings {
        assert!(
            finding["next"]
                .as_array()
                .unwrap()
                .iter()
                .all(|command| command.as_str().unwrap().contains("N-")),
            "{finding}"
        );
    }
    for kind in ["left_behind", "deep_chain"] {
        assert_eq!(
            answer["counts"][kind],
            serde_json::json!({"total": 1, "shown": 1})
        );
    }
    for kind in ["wide", "old_top"] {
        assert_eq!(
            answer["counts"][kind],
            serde_json::json!({"total": 2, "shown": 2})
        );
    }

    // The same shelf and ledger tell the same, and `doctor` changes nothing `check` says.
    let again = project.run(&["doctor"]);
    succeeded(&again);
    assert_eq!(json(&again), answer);
    let checked_after = project.run(&["check"]);
    assert_eq!(checked_after.status.code(), checked.status.code());
    assert_eq!(checked_after.stdout, checked.stdout);
}
