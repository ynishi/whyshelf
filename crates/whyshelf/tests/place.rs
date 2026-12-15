//! `status --place` and `related --place`, on the binary and a project the tests write:
//! a place is a filter over documents, never a ranking. A file or an area (`dir/**`)
//! lists the documents that stand on an artifact living in it, by a link that depends
//! or a pin of an approval; a link that only informs and the document's own file do not
//! count; places are any of several, and combine with the other filters by AND. The
//! answer says which artifact put each document there, and tells the artifacts whose
//! place cannot be told. With no place the answer holds no `places`, and `related` keeps
//! the order of its ranking with the candidates left out that stand on nothing in the
//! place. A pattern that is none is a request error.
//!
//! Whether one document passes a place is tested beside the rule, in the domain.

mod common;

use std::collections::BTreeSet;

use common::{Project, doc, json, succeeded};
use serde_json::{Value, json as value};

/// Two books: a spec stands on the files its `files` names, a note only informs of them.
const BOOKS: &str = r#"[[book]]
name = "spec"
dir = "specs"
key = { prefix = "S" }
[[book.field]]
name = "title"
type = "text"
required = true
[[book.link]]
name = "files"
target = "artifact"
space = "file"
means = "depends"

[[book]]
name = "note"
dir = "notes"
key = { prefix = "N" }
[[book.field]]
name = "title"
type = "text"
required = true
[[book.link]]
name = "files"
target = "artifact"
space = "file"
means = "informs"
"#;

/// The text of a draft that is about what the specs are about.
const DRAFT: &str = "The gate holds the ledger.\n";

/// The project: S-1 on `src/a.rs`; S-2 on `src/a.rs` and `lib/c.rs`; S-3 on `src/b.rs`;
/// S-4 on nothing; S-6, which shares nothing; and the note N-1, which only informs of
/// `src/a.rs`. S-1 to S-4 and N-1 hold the words `gate` and `ledger`, which S-6 lacks,
/// so each is about the others. Every document is approved.
fn project(name: &str) -> Project {
    let project = Project::empty(name);
    project.write(".whyshelf/books.toml", BOOKS);
    for file in ["src/a.rs", "src/b.rs", "lib/c.rs"] {
        project.write(file, "pub fn x() {}\n");
    }
    let spec = |n: u32, entries: &str| {
        project.write(
            &format!("specs/S-{n}.md"),
            doc(
                "S",
                0,
                n,
                &format!("Gate {n}"),
                entries,
                "The gate holds the ledger.",
            ),
        );
    };
    spec(1, "files: [src/a.rs]\n");
    spec(2, "files: [src/a.rs, lib/c.rs]\n");
    spec(3, "files: [src/b.rs]\n");
    spec(4, "");
    project.write(
        "specs/S-6.md",
        doc("S", 0, 6, "Other", "", "Nothing alike."),
    );
    project.write(
        "notes/N-1.md",
        doc(
            "N",
            1,
            1,
            "Gate note",
            "files: [src/a.rs]\n",
            "The gate holds the ledger.",
        ),
    );
    succeeded(&project.run(&["judge", "approve", "S-1", "S-2", "S-3", "S-4", "S-6", "N-1"]));
    project
}

/// The keys of the documents of a list of `status` rows or of a list of the entries
/// of `places.docs`, as a set.
fn keys(list: &Value) -> BTreeSet<String> {
    list.as_array()
        .unwrap_or_else(|| panic!("a list of documents: {list}"))
        .iter()
        .map(|entry| entry["doc"]["key"].as_str().unwrap().to_owned())
        .collect()
}

/// The keys of the documents `status` lists with these arguments.
fn listed(project: &Project, args: &[&str]) -> BTreeSet<String> {
    let output = project.run(&[&["status"][..], args].concat());
    succeeded(&output);
    keys(&json(&output)["docs"])
}

/// The keys as a set of the texts given.
fn set(keys: &[&str]) -> BTreeSet<String> {
    keys.iter().map(|key| (*key).to_owned()).collect()
}

/// The names of the artifacts of an entry of `places.docs`, in the order given.
fn names(entry: &Value) -> Vec<&str> {
    entry["artifacts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|artifact| artifact["name"].as_str().unwrap())
        .collect()
}

/// The entry of `places.docs` of the document `key`.
fn placed<'a>(answer: &'a Value, key: &str) -> &'a Value {
    answer["places"]["docs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["doc"]["key"] == key)
        .unwrap_or_else(|| panic!("{key} is placed: {answer}"))
}

#[test]
fn a_file_lists_the_documents_that_stand_on_an_artifact_in_it_and_says_which() {
    let project = project("place-file");
    let output = project.run(&["status", "--place", "src/a.rs"]);
    succeeded(&output);
    let answer = json(&output);
    // S-1 and S-2 depend on it; N-1 only informs of it, so it is no footing.
    assert_eq!(keys(&answer["docs"]), set(&["spec:S-1", "spec:S-2"]));
    assert_eq!(answer["filters"]["places"], value!(["src/a.rs"]));
    assert_eq!(answer["places"]["asked"], value!(["src/a.rs"]));
    assert_eq!(
        keys(&answer["places"]["docs"]),
        set(&["spec:S-1", "spec:S-2"])
    );
    // Each document, with the artifact that put it there, where it lives, and the files
    // of that place the pattern takes. S-2 stands on `lib/c.rs` too, which is no help.
    let one = value!([{
        "space": "file",
        "name": "src/a.rs",
        "place": {"place": "only", "files": ["src/a.rs"]},
        "in_place": ["src/a.rs"],
    }]);
    assert_eq!(placed(&answer, "spec:S-1")["artifacts"], one);
    assert_eq!(placed(&answer, "spec:S-2")["artifacts"], one);
    assert_eq!(answer["places"]["unplaced"], value!([]));
}

#[test]
fn an_area_lists_the_documents_that_stand_on_an_artifact_under_it() {
    let project = project("place-area");
    assert_eq!(
        listed(&project, &["--place", "src/**"]),
        set(&["spec:S-1", "spec:S-2", "spec:S-3"])
    );
    assert_eq!(listed(&project, &["--place", "lib/**"]), set(&["spec:S-2"]));
    // A pattern is matched whole: the directory alone takes only a file of that path.
    assert!(listed(&project, &["--place", "src"]).is_empty());
    // No file matches.
    assert!(listed(&project, &["--place", "docs/**"]).is_empty());
}

#[test]
fn several_places_are_any_of_them_and_each_artifact_in_one_is_told() {
    let project = project("place-several");
    let output = project.run(&["status", "--place", "src/a.rs", "--place", "lib/c.rs"]);
    succeeded(&output);
    let answer = json(&output);
    assert_eq!(keys(&answer["docs"]), set(&["spec:S-1", "spec:S-2"]));
    assert_eq!(
        answer["filters"]["places"],
        value!(["src/a.rs", "lib/c.rs"])
    );
    assert_eq!(answer["places"]["asked"], value!(["src/a.rs", "lib/c.rs"]));
    // S-2 stands on an artifact in each place, sorted by name.
    assert_eq!(names(placed(&answer, "spec:S-2")), ["lib/c.rs", "src/a.rs"]);
    assert_eq!(names(placed(&answer, "spec:S-1")), ["src/a.rs"]);
}

#[test]
fn a_document_that_only_informs_of_a_file_or_is_in_the_place_itself_is_not_listed() {
    let project = project("place-not-footing");
    // N-1 informs of `src/a.rs`.
    for args in [
        &["--place", "src/a.rs", "--book", "note"][..],
        &["--place", "notes/**"],
        &["--place", "specs/**"],
        &["--place", "specs/S-1.md"],
    ] {
        let output = project.run(&[&["status"][..], args].concat());
        succeeded(&output);
        let answer = json(&output);
        assert_eq!(keys(&answer["docs"]), set(&[]), "{args:?}: {answer}");
        // The place was asked: its answer is there, with nothing in it.
        assert_eq!(answer["places"]["docs"], value!([]), "{args:?}");
        assert_eq!(answer["places"]["unplaced"], value!([]), "{args:?}");
    }
}

#[test]
fn a_place_is_one_more_condition_beside_the_others() {
    let project = project("place-and");
    assert_eq!(
        listed(&project, &["--place", "src/a.rs", "--book", "spec"]),
        set(&["spec:S-1", "spec:S-2"])
    );
    assert!(listed(&project, &["--place", "src/a.rs", "--book", "note"]).is_empty());
    assert_eq!(
        listed(&project, &["--place", "src/a.rs", "--standing", "fresh"]),
        set(&["spec:S-1", "spec:S-2"])
    );
    assert!(listed(&project, &["--place", "src/a.rs", "--standing", "pending"]).is_empty());
    assert_eq!(
        listed(&project, &["--place", "src/**", "--where", "title=Gate 3"]),
        set(&["spec:S-3"])
    );
}

#[test]
fn with_no_place_the_answer_has_no_places_and_lists_every_document() {
    let project = project("place-none");
    let output = project.run(&["status"]);
    succeeded(&output);
    let answer = json(&output);
    assert_eq!(
        keys(&answer["docs"]),
        set(&[
            "spec:S-1", "spec:S-2", "spec:S-3", "spec:S-4", "spec:S-6", "note:N-1",
        ])
    );
    assert_eq!(answer["filters"]["places"], value!([]));
    assert!(answer.get("places").is_none(), "{answer}");
}

/// The keys of the candidates of an answer of `related`, in order.
fn candidates(answer: &Value) -> Vec<String> {
    answer["related"]
        .as_array()
        .unwrap_or_else(|| panic!("a list of related documents: {answer}"))
        .iter()
        .map(|related| related["doc"]["key"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn related_with_a_place_leaves_out_what_stands_on_nothing_in_it_and_keeps_the_order() {
    let project = project("place-related");
    let output = project.run(&["related", "S-1", "--all"]);
    succeeded(&output);
    let without = json(&output);
    assert!(without.get("places").is_none(), "{without}");
    let ranked = candidates(&without);
    for key in ["spec:S-2", "spec:S-3", "spec:S-4", "note:N-1"] {
        assert!(ranked.contains(&key.to_owned()), "{key}: {ranked:?}");
    }

    let asks: [(&[&str], &[&str]); 3] = [
        (&["--place", "src/b.rs"], &["spec:S-3"]),
        (&["--place", "src/**"], &["spec:S-2", "spec:S-3"]),
        (
            &["--place", "lib/c.rs", "--place", "src/b.rs"],
            &["spec:S-2", "spec:S-3"],
        ),
    ];
    for (place, expected) in asks {
        let output = project.run(&[&["related", "S-1", "--all"][..], place].concat());
        succeeded(&output);
        let answer = json(&output);
        let kept = candidates(&answer);
        assert_eq!(
            kept.iter().cloned().collect::<BTreeSet<_>>(),
            set(expected),
            "{place:?}: {answer}"
        );
        // The order of the others is the order without the place.
        let in_order: Vec<String> = ranked
            .iter()
            .filter(|key| kept.contains(key))
            .cloned()
            .collect();
        assert_eq!(kept, in_order, "{place:?}");
        // The counts are of what is left, and the answer says what asked and why.
        assert_eq!(
            answer["counts"],
            value!({"total": kept.len(), "shown": kept.len()}),
            "{place:?}"
        );
        // Each pattern is two words of the arguments: `--place` and the pattern.
        assert_eq!(
            answer["places"]["asked"].as_array().unwrap().len(),
            place.len() / 2,
            "{place:?}"
        );
        assert_eq!(keys(&answer["places"]["docs"]), set(expected), "{place:?}");
    }
}

#[test]
fn a_draft_is_left_with_the_candidates_in_the_place() {
    let project = project("place-draft");
    let output = project.run_with_stdin(&["related", "--draft", "-", "--all"], DRAFT);
    succeeded(&output);
    assert!(candidates(&json(&output)).len() > 1);

    let output = project.run_with_stdin(
        &["related", "--draft", "-", "--place", "lib/**", "--all"],
        DRAFT,
    );
    succeeded(&output);
    let answer = json(&output);
    assert_eq!(candidates(&answer), ["spec:S-2"]);
    assert_eq!(answer["places"]["asked"], value!(["lib/**"]));
    assert_eq!(names(placed(&answer, "spec:S-2")), ["lib/c.rs"]);
}

#[test]
fn a_pattern_that_is_none_is_a_request_error_for_both_commands() {
    let project = project("place-refused");
    for given in ["a/../b", "/abs", ""] {
        let refused = |output: &std::process::Output| {
            assert_eq!(output.status.code(), Some(2), "{given:?}: {output:?}");
            assert_eq!(json(output)["error"], "request", "{given:?}");
            let said = String::from_utf8_lossy(&output.stderr);
            assert!(
                said.contains(&format!("--place `{given}`")),
                "{given:?}: {said}"
            );
        };
        refused(&project.run(&["status", "--place", given]));
        refused(&project.run(&["related", "S-1", "--place", given]));
        refused(&project.run_with_stdin(&["related", "--draft", "-", "--place", given], DRAFT));
    }
}

/// A link that cannot be followed is an artifact whose place is told as unknown, with
/// why, and the documents that stand on it; the document another artifact admits is
/// listed beside it. (A link to a path that leaves the project, which only a system
/// with links can make.)
#[cfg(unix)]
#[test]
fn an_artifact_whose_place_cannot_be_told_is_listed_with_why_and_the_documents_on_it() {
    let project = project("place-unplaced");
    std::os::unix::fs::symlink("/nowhere/at/all", project.0.join("src/dangling.rs")).unwrap();
    // S-5 is pending: it stands on the link, and on a file in the place.
    project.write(
        "specs/S-5.md",
        doc(
            "S",
            0,
            5,
            "Gate 5",
            "files: [src/dangling.rs, src/a.rs]\n",
            "The gate holds the ledger.",
        ),
    );
    let output = project.run(&["status", "--place", "src/a.rs"]);
    succeeded(&output);
    let answer = json(&output);
    // S-5 stands on `src/a.rs` too, so it is admitted, and its other artifact is told.
    assert_eq!(
        keys(&answer["docs"]),
        set(&["spec:S-1", "spec:S-2", "spec:S-5"])
    );
    assert_eq!(names(placed(&answer, "spec:S-5")), ["src/a.rs"]);
    let unplaced = answer["places"]["unplaced"].as_array().unwrap();
    assert_eq!(unplaced.len(), 1, "{answer}");
    assert_eq!(unplaced[0]["space"], "file");
    assert_eq!(unplaced[0]["name"], "src/dangling.rs");
    assert!(
        !unplaced[0]["why"].as_str().unwrap().trim().is_empty(),
        "{answer}"
    );
    let on_it: Vec<&str> = unplaced[0]["docs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|doc| doc["key"].as_str().unwrap())
        .collect();
    assert_eq!(on_it, ["spec:S-5"]);
}
