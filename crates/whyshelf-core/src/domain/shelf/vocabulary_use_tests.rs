//! The count of the use of each word of each vocabulary ([`VocabularyUse::of`]).

use super::build::Shelf;
use super::fixtures_tests::{docid, ledger, retire};
use super::ledger::DeclaredNow;
use super::tags_fixtures_tests::{fr_about, sp_about, tagged_shelf};
use super::vocabulary_use::VocabularyUse;

/// What a count says, as plain values: each vocabulary with each of its words, how many
/// documents hold it, and by (book, field) how many.
type Said<'a> = Vec<(
    &'a str,
    Vec<(&'a str, usize, Vec<(&'a str, &'a str, usize)>)>,
)>;

fn said(used: &[VocabularyUse]) -> Said<'_> {
    used.iter()
        .map(|vocabulary| {
            (
                vocabulary.vocabulary.as_str(),
                vocabulary
                    .words
                    .iter()
                    .map(|word| {
                        (
                            word.word.as_str(),
                            word.documents,
                            word.fields
                                .iter()
                                .map(|field| {
                                    (field.book.as_str(), field.field.as_str(), field.documents)
                                })
                                .collect(),
                        )
                    })
                    .collect(),
            )
        })
        .collect()
}

fn counted(shelf: &Shelf) -> Vec<VocabularyUse> {
    VocabularyUse::of(shelf)
}

#[test]
fn every_word_is_listed_with_its_count_and_none_for_unused() {
    let shelf = tagged_shelf(vec![
        fr_about(1, &["gate", "ledger"]),
        fr_about(2, &["gate"]),
        sp_about(3, &["gate"]),
    ]);
    let used = counted(&shelf);
    assert_eq!(
        said(&used),
        [(
            "topics",
            vec![
                (
                    "gate",
                    3,
                    vec![("finding", "about", 2), ("spec", "about", 1)]
                ),
                ("ledger", 1, vec![("finding", "about", 1)]),
                ("release", 0, vec![]),
            ]
        )]
    );
}

#[test]
fn an_invalid_document_is_not_counted() {
    // A document that writes a word the vocabulary lacks is no valid document, so it
    // holds no word at all, the words it wrote that the vocabulary has included.
    let shelf = tagged_shelf(vec![
        fr_about(1, &["gate"]),
        fr_about(2, &["gate", "medium"]),
    ]);
    let used = counted(&shelf);
    assert_eq!(
        said(&used),
        [(
            "topics",
            vec![
                ("gate", 1, vec![("finding", "about", 1)]),
                ("ledger", 0, vec![]),
                ("release", 0, vec![]),
            ]
        )]
    );
}

#[test]
fn a_retired_document_is_counted() {
    let shelf = tagged_shelf(vec![fr_about(1, &["gate"]), fr_about(2, &["gate"])]);
    // The decision is of the ledger; the count reads the shelf, so it holds whatever
    // the standing of a document is.
    let decided = ledger(vec![retire(&shelf, 2, 100, 10)]);
    assert!(matches!(
        decided.declared(docid(2)),
        DeclaredNow::Against { .. }
    ));
    let used = counted(&shelf);
    assert_eq!(
        said(&used)[0].1[0],
        ("gate", 2, vec![("finding", "about", 2)])
    );
}
