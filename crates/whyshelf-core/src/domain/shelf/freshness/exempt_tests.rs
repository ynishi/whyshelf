//! Tests that a record of the kind exempt, which a release before 0.6.0 wrote, has no
//! effect on the assessment: the gap it named stays, and no notice tells it.

use crate::domain::nonempty::NonBlank;
use crate::domain::shelf::artifact::ArtifactReadings;
use crate::domain::shelf::build::DocReading;
use crate::domain::shelf::coverage::CoverTarget;
use crate::domain::shelf::fixtures_tests::{
    by, decls, deny, docid, fr, jid, ledger, list, reading, spaces, text,
};
use crate::domain::shelf::ledger::{Exempt, ExemptOf, Record};
use crate::domain::shelf::schema::{BookSchemaDecl, CoverDecl, Schema};

use super::assess_unasked as assess;
use super::*;

/// The fixtures' schema with the spec's `grounds` covering the findings as `cover`
/// says (none: declared with no cover).
fn schema_with(cover: Option<CoverDecl>) -> Schema {
    let mut decls: Vec<BookSchemaDecl> = decls();
    decls
        .iter_mut()
        .find(|b| b.name == "spec")
        .and_then(|b| b.links.iter_mut().find(|l| l.name == "grounds"))
        .expect("the fixtures declare it")
        .cover = cover;
    Schema::validate(decls, &spaces()).unwrap()
}

fn covering() -> Schema {
    schema_with(Some(CoverDecl::Truth(true)))
}

fn shelf_of(schema: &Schema, readings: Vec<DocReading>) -> Shelf {
    Shelf::build_listed(schema, readings, &ArtifactReadings::new())
}

/// A spec `SP-<n>` grounded in these findings.
fn sp(n: u128, grounds: &[&str]) -> DocReading {
    reading(
        &format!("specs/sp-{n}.md"),
        n,
        &format!("SP-{n}"),
        &[("title", text("spec")), ("grounds", list(grounds))],
    )
}

/// The exemption `judgement` of `doc` from the link `link` of `book`, as a release
/// before 0.6.0 wrote it.
fn exempt_from(judgement: u128, doc: u128, book: &str, link: &str) -> Record {
    Record::Exempt(Exempt::new(
        jid(judgement),
        ExemptOf::new(
            docid(doc),
            BookName::new(book).unwrap(),
            EntryName::new(link).unwrap(),
        ),
        by(),
        JudgedAt::new(50),
        NonBlank::new("kept on purpose").unwrap(),
    ))
}

/// Every identity with notices, with them.
fn noticed(shelf: &Shelf, ledger: &Ledger) -> Vec<(DocId, Vec<Notice>)> {
    assess(shelf, ledger, JudgedAt::new(100))
        .noticed()
        .map(|(id, n)| (id, n.to_vec()))
        .collect()
}

#[test]
fn an_exemption_record_leaves_the_gap_of_a_document_and_tells_nothing() {
    let shelf = shelf_of(&covering(), vec![fr(1, &[])]);
    let without = ledger(vec![]);
    let with = ledger(vec![
        exempt_from(2001, 1, "spec", "grounds"),
        exempt_from(2002, 1, "spec", "grounds"),
    ]);
    // The document is a gap of the link, as if no exemption were there.
    let before = noticed(&shelf, &without);
    let (book, link) = (
        BookName::new("spec").unwrap(),
        EntryName::new("grounds").unwrap(),
    );
    assert_eq!(
        before,
        [(
            docid(1),
            vec![Notice::NotCovered {
                book,
                link,
                severity: CoverSeverity::Error,
            }]
        )]
    );
    assert_eq!(noticed(&shelf, &with), before);
    let gaps = |l: &Ledger| -> Vec<CoverTarget> {
        assess(&shelf, l, JudgedAt::new(100))
            .cover()
            .gaps()
            .map(|gap| gap.target().clone())
            .collect()
    };
    assert_eq!(gaps(&with), [CoverTarget::Doc(docid(1))]);
    assert_eq!(gaps(&with), gaps(&without));
    // Nor does it change a freshness.
    let assessment = assess(&shelf, &with, JudgedAt::new(100));
    assert_eq!(assessment.standing_of(docid(1)), Standing::Pending);
}

#[test]
fn an_exemption_record_of_a_document_no_link_expects_tells_nothing_either() {
    // Reached: the spec grounds the finding.
    let reached = shelf_of(&covering(), vec![fr(1, &[]), sp(2, &["FR-1"])]);
    // No cover: the link expects nothing.
    let no_cover = shelf_of(&schema_with(None), vec![fr(1, &[])]);
    // Another book: the design's `specs` covers the specs, and FR-1 is a finding.
    let mut decls: Vec<BookSchemaDecl> = decls();
    decls
        .iter_mut()
        .find(|b| b.name == "design")
        .and_then(|b| b.links.iter_mut().find(|l| l.name == "specs"))
        .expect("the fixtures declare it")
        .cover = Some(CoverDecl::Truth(true));
    let other_book = shelf_of(
        &Schema::validate(decls, &spaces()).unwrap(),
        vec![fr(1, &[])],
    );
    for (shelf, book, link) in [
        (&reached, "spec", "grounds"),
        (&no_cover, "spec", "grounds"),
        (&other_book, "design", "specs"),
    ] {
        let with = ledger(vec![exempt_from(2001, 1, book, link)]);
        assert_eq!(
            noticed(shelf, &with),
            noticed(shelf, &ledger(vec![])),
            "{book}.{link}"
        );
    }
    // Of a document decided against, and of an identity no file and no decision
    // has: nothing is told of either.
    let shelf = shelf_of(&covering(), vec![fr(1, &[])]);
    let denied = ledger(vec![
        deny(&shelf, 1, 1001, 10),
        exempt_from(2001, 1, "spec", "grounds"),
    ]);
    assert_eq!(
        noticed(&shelf, &denied),
        noticed(&shelf, &ledger(vec![deny(&shelf, 1, 1001, 10)]))
    );
    let gone = ledger(vec![exempt_from(2001, 9, "spec", "grounds")]);
    assert!(
        noticed(&shelf, &gone).iter().all(|(id, _)| *id != docid(9)),
        "an identity no file and no decision has is told nothing"
    );
}
