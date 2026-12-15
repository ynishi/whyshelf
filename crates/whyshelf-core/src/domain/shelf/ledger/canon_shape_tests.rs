//! The shape of a record of the ledger: made from the tables the reader and the writer
//! of a record use, and told apart by the `kind` of a record, and for a decision by its
//! `verb`. What the shape holds is written out here, so that a change of it is a change
//! of this test.

use std::borrow::Cow;

use super::*;
use crate::domain::shape::{Presence, Table, Writer};

/// The branches of the shape of a record: a table each.
fn branches() -> Vec<Table> {
    let Shape::OneOf(branches) = record_shape().shape else {
        panic!("a record is one of several forms");
    };
    branches
        .into_iter()
        .map(|branch| match branch {
            Shape::Table(table) => table,
            other => panic!("a form of a record is a table: {other:?}"),
        })
        .collect()
}

fn words_of<'a>(table: &'a Table, key: &str) -> Option<Vec<&'a str>> {
    let entry = table.entries.iter().find(|entry| entry.name == key)?;
    match &entry.shape {
        Shape::Words(words) => Some(words.iter().map(Cow::as_ref).collect()),
        _ => None,
    }
}

#[test]
fn a_record_is_written_by_whyshelf_and_is_one_of_the_forms_of_the_table() {
    assert_eq!(record_shape().writer, Writer::Whyshelf);
    assert_eq!(branches().len(), RECORD_FORMS.len());
}

#[test]
fn every_form_names_the_version_it_is_written_in() {
    for table in branches() {
        let v = table
            .entries
            .iter()
            .find(|entry| entry.name == "v")
            .unwrap_or_else(|| panic!("no `v` in {}", table.about));
        assert_eq!(v.presence, Presence::Required, "{}", table.about);
        assert_eq!(v.shape, Shape::IntegerIs(VERSION), "{}", table.about);
    }
}

#[test]
fn every_form_says_what_it_is_about() {
    for table in branches() {
        assert!(!table.about.is_empty());
        assert!(table.entries.iter().all(|entry| !entry.name.is_empty()));
    }
}

#[test]
fn the_forms_are_told_apart_by_the_kind_and_for_a_decision_by_the_verb() {
    let mut told: Vec<(Vec<&str>, Option<Vec<&str>>)> = Vec::new();
    let all = branches();
    for table in &all {
        let kind = words_of(table, "kind").unwrap_or_else(|| panic!("{}", table.about));
        told.push((kind, words_of(table, "verb")));
    }
    // A decision has four forms, told apart by their verbs: no verb is in two forms. (A
    // denial has a form of its own: it names no amendment.)
    let decisions: Vec<&Vec<&str>> = told
        .iter()
        .filter(|(kind, _)| kind == &["decision"])
        .filter_map(|(_, verb)| verb.as_ref())
        .collect();
    assert_eq!(decisions.len(), 4);
    let mut verbs: Vec<&str> = decisions.iter().flat_map(|v| v.iter().copied()).collect();
    verbs.sort_unstable();
    let before = verbs.len();
    verbs.dedup();
    assert_eq!(verbs.len(), before, "a verb is in two forms: {verbs:?}");
    assert_eq!(
        verbs,
        ["approve", "deny", "deprecate", "retire"],
        "the verbs of a decision"
    );
    // The other kinds: each is a kind of its own, but the two forms of a declaration of
    // the same meaning, which a subject tells apart.
    for kind in [
        "revocation",
        "moved",
        "exempt",
        "reinterpreted",
        "reinterpreted_hashes",
        "amendment",
    ] {
        let forms = told.iter().filter(|(listed, _)| listed == &[kind]).count();
        assert_eq!(forms, 1, "{kind}");
    }
    let same = told
        .iter()
        .filter(|(listed, _)| listed == &["same_meaning"])
        .count();
    assert_eq!(same, 2);
}

#[test]
fn a_form_that_narrows_a_map_leaves_out_the_keys_it_does_not_allow() {
    // The form of a declaration of the same meaning of an artifact has no `book`: an
    // artifact is of no book. The form of a document has it.
    let all = branches();
    let same: Vec<&Table> = all
        .iter()
        .filter(|table| words_of(table, "kind") == Some(vec!["same_meaning"]))
        .collect();
    assert_eq!(same.len(), 2);
    let with_book = same
        .iter()
        .filter(|table| table.entries.iter().any(|entry| entry.name == "book"))
        .count();
    assert_eq!(with_book, 1);
    // The form with no `book` says why, in the words the reader refuses the key with.
    let without = same
        .iter()
        .find(|table| !table.entries.iter().any(|entry| entry.name == "book"))
        .expect("a form with no book");
    for refused in SAME_MEANING_ARTIFACT.not_allowed {
        assert!(without.about.contains(refused.why), "{}", without.about);
    }
}

#[test]
fn every_form_that_refuses_a_key_says_why_and_does_not_hold_it() {
    for narrowed in [
        &ARTIFACT_PIN_ABSENT,
        &ARTIFACT_PIN_ABSENT_PATH,
        &SAME_MEANING_ARTIFACT,
        &RAISED_ENTRY_PINNED,
        &RAISED_ENTRY_PINNED_PATH,
        &DECISION_DENY,
    ] {
        let Shape::Table(table) = narrowed.shape() else {
            panic!("a form is a table");
        };
        for refused in narrowed.not_allowed {
            assert!(table.about.contains(refused.why), "{}", table.about);
            assert!(
                !table.entries.iter().any(|entry| entry.name == refused.key),
                "{}: {}",
                refused.key,
                table.about
            );
        }
    }
}
