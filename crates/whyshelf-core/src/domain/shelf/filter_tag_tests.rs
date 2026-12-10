//! `status` over a field of tags: a word selects the documents that hold it, and a word
//! no book that declares the field reads is a problem of the request.

use super::build::Shelf;
use super::filter::{FieldAsk, FieldWant, FilterProblem, StatusFilter, StatusFilterAsk};
use super::fixtures_tests::{docid, reading, text};
use super::freshness::Standing;
use super::schema::EntryName;
use super::tags_fixtures_tests::{fr_about, sp_about, tagged_schema, tagged_shelf};

fn about() -> EntryName {
    EntryName::new("about").unwrap()
}

fn asking(value: FieldWant) -> StatusFilterAsk {
    StatusFilterAsk {
        fields: vec![FieldAsk {
            field: about(),
            value,
        }],
        ..StatusFilterAsk::default()
    }
}

fn filter(value: FieldWant) -> StatusFilter {
    StatusFilter::new(&tagged_schema(), asking(value)).expect("a filter that fits")
}

fn admits(filter: &StatusFilter, shelf: &Shelf, n: u128) -> bool {
    filter.admits(shelf, docid(n), &Standing::Pending)
}

/// Findings 1 to 3 and specs 4 and 5: 1 and 4 hold `gate`, 2 holds `release` and 3
/// writes no word; spec 5 holds `ledger`.
fn shelf() -> Shelf {
    tagged_shelf(vec![
        fr_about(1, &["gate", "ledger"]),
        fr_about(2, &["release"]),
        reading("findings/fr-3.md", 3, "FR-3", &[("title", text("t"))]),
        sp_about(4, &["gate"]),
        sp_about(5, &["ledger"]),
    ])
}

#[test]
fn status_selects_the_documents_holding_a_tag() {
    let shelf = shelf();
    let gate = filter(FieldWant::Value("gate".to_owned()));
    let holding: Vec<u128> = (1..=5).filter(|n| admits(&gate, &shelf, *n)).collect();
    // Whichever book holds the field, and in whichever place the word is written.
    assert_eq!(holding, [1, 4]);
    let release = filter(FieldWant::Value("release".to_owned()));
    let holding: Vec<u128> = (1..=5).filter(|n| admits(&release, &shelf, *n)).collect();
    assert_eq!(holding, [2]);
    // The conditions of no value and of any value are those of every other field.
    let none = filter(FieldWant::NoValue);
    let held: Vec<u128> = (1..=5).filter(|n| admits(&none, &shelf, *n)).collect();
    assert_eq!(held, [3]);
    let any = filter(FieldWant::AnyValue);
    let held: Vec<u128> = (1..=5).filter(|n| admits(&any, &shelf, *n)).collect();
    assert_eq!(held, [1, 2, 4, 5]);
}

#[test]
fn status_refuses_a_word_no_book_reads() {
    for value in ["medium", "Gate", "two words"] {
        let problems =
            StatusFilter::new(&tagged_schema(), asking(FieldWant::Value(value.to_owned())))
                .expect_err("a word no book reads")
                .into_vec();
        assert_eq!(
            problems,
            [FilterProblem::ValueNotOfField {
                field: about(),
                value: value.to_owned(),
            }],
            "{value:?}"
        );
    }
}
