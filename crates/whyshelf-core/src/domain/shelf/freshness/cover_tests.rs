//! Tests of `Notice::NotCovered`: a document of a book a covering link (`cover =
//! true`) points into, that no document no decision went against reaches through it.

use std::collections::BTreeSet;

use crate::domain::nonempty::NonEmptySet;
use crate::domain::shelf::artifact::ArtifactReadings;
use crate::domain::shelf::build::{DocReading, RawValue};
use crate::domain::shelf::coverage::CoverTarget;
use crate::domain::shelf::fixtures_tests::{
    approved, decls, deny, deprecate, docid, fr, ledger, list, reading, retire, spaces, text,
};
use crate::domain::shelf::ledger::{JudgedAt, Ledger, Record};
use crate::domain::shelf::schema::{BookSchemaDecl, CoverDecl, CoverSeverity, Schema, WhereDecl};

use super::assess_unasked as assess;
use super::*;

/// The fixtures' schema with `cover = true` on these links, as (book, link).
fn schema_covering(links: &[(&str, &str)]) -> Schema {
    let links: Vec<_> = links
        .iter()
        .map(|(book, link)| (*book, *link, CoverDecl::Truth(true)))
        .collect();
    schema_covering_as(&links)
}

/// The fixtures' schema with these `cover`s, as (book, link, cover).
fn schema_covering_as(links: &[(&str, &str, CoverDecl)]) -> Schema {
    let mut decls: Vec<BookSchemaDecl> = decls();
    for (book, link, cover) in links {
        decls
            .iter_mut()
            .find(|b| b.name == *book)
            .and_then(|b| b.links.iter_mut().find(|l| l.name == *link))
            .expect("the fixtures declare it")
            .cover = Some(cover.clone());
    }
    Schema::validate(decls, &spaces()).unwrap()
}

/// A shelf where a spec's `grounds` covers the findings.
fn shelf(readings: Vec<DocReading>) -> Shelf {
    shelf_of(&schema_covering(&[("spec", "grounds")]), readings)
}

fn shelf_of(schema: &Schema, readings: Vec<DocReading>) -> Shelf {
    Shelf::build_listed(schema, readings, &ArtifactReadings::new())
}

/// A spec `SP-<n>` with identity `n`, grounded in these findings.
fn sp(n: u128, grounds: &[&str]) -> DocReading {
    reading(
        &format!("specs/sp-{n}.md"),
        n,
        &format!("SP-{n}"),
        &[("title", text("spec")), ("grounds", list(grounds))],
    )
}

/// The `NotCovered` notices of `n`, as (book, link).
fn not_covered(shelf: &Shelf, ledger: &Ledger, n: u128) -> BTreeSet<(String, String)> {
    assess(shelf, ledger, JudgedAt::new(100))
        .notices_of(docid(n))
        .iter()
        .filter_map(|notice| match notice {
            Notice::NotCovered { book, link, .. } => Some((book.to_string(), link.to_string())),
            _ => None,
        })
        .collect()
}

fn grounds() -> BTreeSet<(String, String)> {
    BTreeSet::from([("spec".to_owned(), "grounds".to_owned())])
}

#[test]
fn a_covered_document_gets_no_notice() {
    let shelf = shelf(vec![fr(1, &[]), sp(2, &["FR-1"])]);
    assert!(not_covered(&shelf, &ledger(vec![]), 1).is_empty());
    let both = approved(&shelf, &[1, 2]);
    assert!(not_covered(&shelf, &both, 1).is_empty());
}

#[test]
fn the_notices_are_made_from_the_gaps_of_the_assessment_of_coverage_it_returns() {
    // FR-1 is reached by SP-2, FR-3 by nobody: the one gap is FR-3, and the notice is
    // its gap told (the answer is the one `coverage::assess` gave, with no listing
    // asked).
    let shelf = shelf(vec![fr(1, &[]), sp(2, &["FR-1"]), fr(3, &[])]);
    let ledger = ledger(vec![]);
    let assessment = assess(&shelf, &ledger, JudgedAt::new(100));
    let gaps: Vec<_> = assessment
        .cover()
        .gaps()
        .map(|gap| (gap.target().clone(), gap.book().to_string(), gap.severity()))
        .collect();
    assert_eq!(
        gaps,
        [(
            CoverTarget::Doc(docid(3)),
            "spec".to_owned(),
            CoverSeverity::Error
        )]
    );
    assert!(not_covered(&shelf, &ledger, 1).is_empty());
    assert_eq!(not_covered(&shelf, &ledger, 3), grounds());
    assert_eq!(
        assessment.cover(),
        &crate::domain::shelf::coverage::assess(&shelf, &ledger, &Listings::NotAsked)
    );
}

#[test]
fn an_uncovered_pending_document_gets_the_notice() {
    let shelf = shelf(vec![fr(1, &[])]);
    let none = ledger(vec![]);
    assert_eq!(not_covered(&shelf, &none, 1), grounds());
    assert_eq!(
        assess(&shelf, &none, JudgedAt::new(100)).standing_of(docid(1)),
        Standing::Pending
    );
}

#[test]
fn an_uncovered_approved_document_gets_the_notice_and_stays_fresh() {
    let shelf = shelf(vec![fr(1, &[])]);
    let ledger = approved(&shelf, &[1]);
    assert_eq!(not_covered(&shelf, &ledger, 1), grounds());
    assert!(
        assess(&shelf, &ledger, JudgedAt::new(100))
            .standing_of(docid(1))
            .is_fresh_met()
    );
}

#[test]
fn a_source_that_is_denied_retired_or_deprecated_does_not_count() {
    type Judge = fn(&Shelf) -> Record;
    let cases: [(&str, Judge); 3] = [
        ("denied", |s| deny(s, 2, 1002, 10)),
        ("retired", |s| retire(s, 2, 1002, 10)),
        ("deprecated", |s| deprecate(s, 2, 1002, 10)),
    ];
    for (what, judge) in cases {
        let shelf = shelf(vec![fr(1, &[]), sp(2, &["FR-1"])]);
        let ledger = ledger(vec![judge(&shelf)]);
        assert_eq!(not_covered(&shelf, &ledger, 1), grounds(), "a {what} spec");
    }
}

#[test]
fn a_target_that_is_denied_retired_or_deprecated_is_not_expected() {
    type Judge = fn(&Shelf) -> Record;
    let cases: [(&str, Judge); 3] = [
        ("denied", |s| deny(s, 1, 1001, 10)),
        ("retired", |s| retire(s, 1, 1001, 10)),
        ("deprecated", |s| deprecate(s, 1, 1001, 10)),
    ];
    for (what, judge) in cases {
        let shelf = shelf(vec![fr(1, &[])]);
        let ledger = ledger(vec![judge(&shelf)]);
        assert!(
            not_covered(&shelf, &ledger, 1).is_empty(),
            "a {what} finding"
        );
    }
}

#[test]
fn a_link_that_cannot_be_followed_does_not_count() {
    let shelf = shelf(vec![fr(1, &[]), sp(2, &["FR-9"])]);
    assert_eq!(not_covered(&shelf, &ledger(vec![]), 1), grounds());
}

#[test]
fn two_covering_links_into_one_book_are_each_expected() {
    let schema = schema_covering(&[("spec", "grounds"), ("finding", "base")]);
    let both = BTreeSet::from([
        ("finding".to_owned(), "base".to_owned()),
        ("spec".to_owned(), "grounds".to_owned()),
    ]);

    let alone = shelf_of(&schema, vec![fr(1, &[])]);
    assert_eq!(not_covered(&alone, &ledger(vec![]), 1), both);

    // A spec grounds FR-1: only `base` is still expected.
    let grounded = shelf_of(&schema, vec![fr(1, &[]), sp(3, &["FR-1"])]);
    assert_eq!(
        not_covered(&grounded, &ledger(vec![]), 1),
        BTreeSet::from([("finding".to_owned(), "base".to_owned())])
    );

    // FR-2 stands on FR-1 too: FR-1 is covered by both, and FR-2 by neither.
    let full = shelf_of(
        &schema,
        vec![fr(1, &[]), fr(2, &["FR-1"]), sp(3, &["FR-1"])],
    );
    assert!(not_covered(&full, &ledger(vec![]), 1).is_empty());
    assert_eq!(not_covered(&full, &ledger(vec![]), 2), both);
}

#[test]
fn each_notice_carries_the_strength_its_link_declares() {
    let schema = schema_covering_as(&[
        ("spec", "grounds", CoverDecl::Word("warn".to_owned())),
        ("finding", "base", CoverDecl::Truth(true)),
    ]);
    let shelf = shelf_of(&schema, vec![fr(1, &[])]);
    let strengths: BTreeSet<(String, CoverSeverity)> =
        assess(&shelf, &ledger(vec![]), JudgedAt::new(100))
            .notices_of(docid(1))
            .iter()
            .filter_map(|notice| match notice {
                Notice::NotCovered { link, severity, .. } => Some((link.to_string(), *severity)),
                _ => None,
            })
            .collect();
    assert_eq!(
        strengths,
        BTreeSet::from([
            ("base".to_owned(), CoverSeverity::Error),
            ("grounds".to_owned(), CoverSeverity::Warn),
        ])
    );
    // Whatever the strength, the freshness is unchanged.
    assert_eq!(
        assess(&shelf, &ledger(vec![]), JudgedAt::new(100)).standing_of(docid(1)),
        Standing::Pending
    );
}

/// The fixtures' schema where `spec.grounds` covers the findings that write `field` as
/// `value`.
fn schema_selecting(field: &str, value: &str) -> Schema {
    schema_selecting_all(&[(field, value)])
}

/// The fixtures' schema where `spec.grounds` covers the findings that meet every one of
/// these conditions, as (field, value).
fn schema_selecting_all(conditions: &[(&str, &str)]) -> Schema {
    schema_covering_as(&[(
        "spec",
        "grounds",
        CoverDecl::Table {
            strength: None,
            include: Vec::new(),
            exclude: Vec::new(),
            parts: None,
            where_: conditions
                .iter()
                .map(|(field, value)| WhereDecl {
                    field: (*field).to_owned(),
                    value: (*value).to_owned(),
                })
                .collect(),
        },
    )])
}

/// A finding `FR-<n>` with identity `n`, a title and these other fields.
fn fr_with(n: u128, extra: &[(&str, RawValue)]) -> DocReading {
    let mut all = vec![("title", text("title"))];
    all.extend(extra.iter().cloned());
    reading(&format!("findings/fr-{n}.md"), n, &format!("FR-{n}"), &all)
}

/// How `n` stands with each covering link into its book.
fn stands_of(shelf: &Shelf, ledger: &Ledger, n: u128) -> Vec<DocStands> {
    assess(shelf, ledger, JudgedAt::new(100))
        .cover()
        .covers_of(docid(n))
        .iter()
        .map(|covering| covering.stands().clone())
        .collect()
}

#[test]
fn a_document_the_where_does_not_select_is_no_gap_and_gets_no_notice() {
    let schema = schema_selecting("level", "high");
    let shelf = shelf_of(
        &schema,
        vec![
            fr_with(1, &[("level", text("high"))]),
            fr_with(2, &[("level", text("low"))]),
            fr_with(3, &[]),
        ],
    );
    let none = ledger(vec![]);
    assert_eq!(not_covered(&shelf, &none, 1), grounds());
    assert_eq!(stands_of(&shelf, &none, 1), [DocStands::Gap]);
    for n in [2, 3] {
        assert!(not_covered(&shelf, &none, n).is_empty(), "FR-{n}");
        assert_eq!(
            stands_of(&shelf, &none, n),
            [DocStands::NotSelected],
            "FR-{n}"
        );
    }
    // The one gap is the selected document, in the assessment of coverage as in the
    // notices.
    let assessment = assess(&shelf, &none, JudgedAt::new(100));
    let gaps: Vec<_> = assessment
        .cover()
        .gaps()
        .map(|gap| gap.target().clone())
        .collect();
    assert_eq!(gaps, [CoverTarget::Doc(docid(1))]);
}

#[test]
fn a_selected_document_that_a_document_reaches_stands_reached_by_it() {
    let schema = schema_selecting("level", "high");
    let shelf = shelf_of(
        &schema,
        vec![fr_with(1, &[("level", text("high"))]), sp(4, &["FR-1"])],
    );
    let none = ledger(vec![]);
    assert_eq!(
        stands_of(&shelf, &none, 1),
        [DocStands::Reached(NonEmptySet::new(docid(4), []))]
    );
    assert!(not_covered(&shelf, &none, 1).is_empty());
}

#[test]
fn a_where_on_a_list_selects_the_documents_that_hold_the_item() {
    let schema = schema_selecting("tags", "x");
    let shelf = shelf_of(
        &schema,
        vec![
            fr_with(1, &[("tags", list(&["x", "y"]))]),
            fr_with(2, &[("tags", list(&["y"]))]),
            fr_with(3, &[]),
        ],
    );
    let none = ledger(vec![]);
    assert_eq!(not_covered(&shelf, &none, 1), grounds());
    for n in [2, 3] {
        assert!(not_covered(&shelf, &none, n).is_empty(), "FR-{n}");
        assert_eq!(
            stands_of(&shelf, &none, n),
            [DocStands::NotSelected],
            "FR-{n}"
        );
    }
}

#[test]
fn several_conditions_of_a_where_select_only_the_documents_that_meet_them_all() {
    let schema = schema_selecting_all(&[("level", "high"), ("tags", "x")]);
    let shelf = shelf_of(
        &schema,
        vec![
            fr_with(1, &[("level", text("high")), ("tags", list(&["x"]))]),
            fr_with(2, &[("level", text("high")), ("tags", list(&["y"]))]),
            fr_with(3, &[("level", text("low")), ("tags", list(&["x"]))]),
            fr_with(4, &[("level", text("high"))]),
        ],
    );
    let none = ledger(vec![]);
    assert_eq!(stands_of(&shelf, &none, 1), [DocStands::Gap]);
    assert_eq!(not_covered(&shelf, &none, 1), grounds());
    // Meeting one condition of two is not enough.
    for n in [2, 3, 4] {
        assert_eq!(
            stands_of(&shelf, &none, n),
            [DocStands::NotSelected],
            "FR-{n}"
        );
        assert!(not_covered(&shelf, &none, n).is_empty(), "FR-{n}");
    }
}

#[test]
fn a_where_on_a_bool_or_an_integer_field_reads_its_text_in_the_type_of_the_field() {
    let none = ledger(vec![]);
    for (field, value, selected, other) in [
        ("flag", "true", RawValue::Bool(true), RawValue::Bool(false)),
        ("count", "3", RawValue::Integer(3), RawValue::Integer(4)),
    ] {
        let schema = schema_selecting(field, value);
        let shelf = shelf_of(
            &schema,
            vec![
                fr_with(1, &[(field, selected.clone())]),
                fr_with(2, &[(field, other.clone())]),
                fr_with(3, &[]),
            ],
        );
        assert_eq!(stands_of(&shelf, &none, 1), [DocStands::Gap], "{field}");
        assert_eq!(not_covered(&shelf, &none, 1), grounds(), "{field}");
        for n in [2, 3] {
            assert_eq!(
                stands_of(&shelf, &none, n),
                [DocStands::NotSelected],
                "{field}: FR-{n}"
            );
        }
    }
}

#[test]
fn a_link_without_cover_expects_nothing() {
    let schema = Schema::validate(decls(), &spaces()).unwrap();
    let shelf = shelf_of(&schema, vec![fr(1, &[]), fr(2, &[])]);
    let assessment = assess(&shelf, &ledger(vec![]), JudgedAt::new(100));
    for n in [1, 2] {
        assert!(assessment.notices_of(docid(n)).is_empty(), "FR-{n}");
    }
}
