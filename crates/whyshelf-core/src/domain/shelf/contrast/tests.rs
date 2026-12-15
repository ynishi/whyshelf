//! Tests of [`contrast`]: which side each document is on (C1, C2), what it is there
//! (C3), whether its content is the same (C4), the books (C5) and the covering links
//! (C6, C7) of each side, and a side whose declaration cannot be used.

use std::collections::{BTreeMap, BTreeSet};

use crate::domain::nonempty::NonBlank;
use crate::domain::shelf::artifact::{
    ArtifactHash, ArtifactReading, Comparison, Listings, NameListing, Selection, SelectionCheck,
    SelectionChecks,
};
use crate::domain::shelf::build::DocReading;
use crate::domain::shelf::fixtures_tests::{
    approved, decls, docid, file_space, fr, fr_titled, ledger, name, reading, shelf,
    shelf_answered, shelf_of, shelf_with, sided, sp_testing, spaces, text,
};
use crate::domain::shelf::freshness::{FreshnessLevel, assess, assess_unasked};
use crate::domain::shelf::ledger::{JudgedAt, Ledger};
use crate::domain::shelf::schema::{BookSchemaDecl, CoverDecl, Schema, ShelfDecl};
use crate::domain::shelf::sides::On;

use super::*;

fn at() -> JudgedAt {
    JudgedAt::new(100)
}

fn h(text: &str) -> ArtifactHash {
    Comparison::Bytes.fingerprint(text.as_bytes())
}

/// The contrast of two sides, each read and assessed with no listing asked.
fn of(before: (&Shelf, &Ledger), after: (&Shelf, &Ledger)) -> Contrast {
    let was = assess_unasked(before.0, before.1, at());
    let is = assess_unasked(after.0, after.1, at());
    contrast(
        EndView::Read {
            shelf: before.0,
            assessment: &was,
        },
        EndView::Read {
            shelf: after.0,
            assessment: &is,
        },
    )
}

/// The row of `FR-<n>`, `SP-<n>`, ... by its identity `n`.
fn row(contrast: &Contrast, n: u128) -> &ContrastRow {
    contrast
        .rows
        .iter()
        .find(|row| row.id() == docid(n))
        .unwrap_or_else(|| panic!("a row of {n}"))
}

fn has_row(contrast: &Contrast, n: u128) -> bool {
    contrast.rows.iter().any(|row| row.id() == docid(n))
}

fn book<'c>(contrast: &'c Contrast, name: &str) -> &'c BookContrast {
    contrast
        .books
        .iter()
        .find(|book| book.book().as_str() == name)
        .unwrap_or_else(|| panic!("the book {name}"))
}

fn link<'c>(contrast: &'c Contrast, book: &str, link: &str) -> &'c LinkContrast {
    contrast
        .links
        .iter()
        .find(|l| l.book().as_str() == book && l.link().as_str() == link)
        .unwrap_or_else(|| panic!("the link {book}.{link}"))
}

/// The fixtures' declarations, with `cover` on these links, as (book, link, cover).
fn decls_covering(links: &[(&str, &str, CoverDecl)]) -> Vec<BookSchemaDecl> {
    let mut decls = decls();
    for (book, link, cover) in links {
        decls
            .iter_mut()
            .find(|b| b.name == *book)
            .and_then(|b| b.links.iter_mut().find(|l| l.name == *link))
            .expect("the fixtures declare it")
            .cover = Some(cover.clone());
    }
    decls
}

/// The schema where a spec's `grounds` covers the findings.
fn grounds_covering() -> Schema {
    Schema::validate(
        decls_covering(&[("spec", "grounds", CoverDecl::Truth(true))]),
        &spaces(),
    )
    .unwrap()
}

#[test]
fn a_document_on_one_side_only_is_on_that_side_and_has_no_content_to_compare() {
    let before = shelf(vec![fr(1, &[])]);
    let after = shelf(vec![fr(1, &[]), fr(2, &[])]);
    let none = ledger(vec![]);
    let contrast = of((&before, &none), (&after, &none));
    assert_eq!(row(&contrast, 2).sides().on(), On::After);
    assert_eq!(row(&contrast, 2).content(), Content::OnlyOneSide);
    assert_eq!(row(&contrast, 1).sides().on(), On::Both);
}

#[test]
fn a_document_valid_at_both_sides_has_the_same_content_or_a_different_one() {
    let before = shelf(vec![fr_titled(1, "one", &[]), fr_titled(2, "two", &[])]);
    let after = shelf(vec![fr_titled(1, "one", &[]), fr_titled(2, "edited", &[])]);
    let none = ledger(vec![]);
    let contrast = of((&before, &none), (&after, &none));
    assert_eq!(row(&contrast, 1).content(), Content::Same);
    assert_eq!(row(&contrast, 2).content(), Content::Differs);
    let OnSides::Both { before, after } = row(&contrast, 2).sides() else {
        panic!("on both sides");
    };
    assert_ne!(before.file(), after.file());
}

#[test]
fn a_document_renamed_or_moved_with_the_same_content_is_not_the_same_at_both_sides() {
    let titled = [("title", text("title"))];
    let before = shelf(vec![
        reading("findings/fr-1.md", 1, "FR-1", &titled),
        reading("findings/fr-2.md", 2, "FR-2", &titled),
    ]);
    // FR-1 is renamed FR-9 in its file; FR-2 keeps its key in another file.
    let after = shelf(vec![
        reading("findings/fr-1.md", 1, "FR-9", &titled),
        reading("findings/moved.md", 2, "FR-2", &titled),
    ]);
    let none = ledger(vec![]);
    let contrast = of((&before, &none), (&after, &none));
    for n in [1, 2] {
        let row = row(&contrast, n);
        assert_eq!(row.content(), Content::Same, "the hash covers neither");
        let OnSides::Both { before, after } = row.sides() else {
            panic!("on both sides: {row:?}");
        };
        assert_ne!(before, after, "so it is not hidden as unchanged");
    }
}

#[test]
fn a_document_invalid_at_one_side_is_there_and_its_content_cannot_be_compared() {
    // No title, which the book requires: invalid, its identity read.
    let invalid = reading("findings/fr-1.md", 1, "FR-1", &[]);
    let before = shelf(vec![invalid]);
    let after = shelf(vec![fr(1, &[])]);
    let none = ledger(vec![]);
    let contrast = of((&before, &none), (&after, &none));
    let row = row(&contrast, 1);
    assert!(matches!(
        row.sides().before().map(SideDoc::file),
        Some(DocFile::Invalid { .. })
    ));
    assert_eq!(row.content(), Content::Unreadable(OnSides::Before(())));
}

#[test]
fn a_document_a_side_of_a_merge_conflict_shows_is_on_that_side_and_cannot_be_compared() {
    let valid = shelf(vec![fr(1, &[])]);
    let records = approved(&valid, &[1]);
    // Before, the file is left in a merge conflict whose sides show FR-1 and FR-3.
    let conflicted = shelf(vec![sided("findings/fr-1.md", &[1, 3])]);
    let contrast = of((&conflicted, &records), (&valid, &records));
    let row = row(&contrast, 1);
    let Some(DocFile::Unknown(may)) = row.sides().before().map(SideDoc::file) else {
        panic!("unknown before: {row:?}");
    };
    assert_eq!(may.shown().len(), 1);
    assert_eq!(row.sides().on(), On::Both);
    assert_eq!(row.content(), Content::Unreadable(OnSides::Before(())));
}

#[test]
fn an_identity_gone_at_a_side_is_not_on_it_and_one_gone_at_both_is_no_row() {
    let then = shelf(vec![fr(1, &[]), fr(2, &[]), fr(3, &[])]);
    let records = approved(&then, &[1, 2, 3]);
    let before = shelf(vec![fr(1, &[]), fr(2, &[])]);
    let after = shelf(vec![fr(1, &[])]);
    let contrast = of((&before, &records), (&after, &records));
    // FR-2's file is gone after; only its records are left there.
    assert_eq!(row(&contrast, 2).sides().on(), On::Before);
    assert_eq!(row(&contrast, 2).content(), Content::OnlyOneSide);
    // FR-3 has records at both sides and a file at neither.
    assert!(!has_row(&contrast, 3));
}

#[test]
fn each_side_stands_by_its_own_ledger_and_its_book_counts_the_kinds() {
    let both = shelf(vec![fr(1, &[])]);
    let contrast = of((&both, &ledger(vec![])), (&both, &approved(&both, &[1])));
    let OnSides::Both { before, after } = row(&contrast, 1).sides() else {
        panic!("on both sides");
    };
    assert_eq!(before.standing().kind(), StandingKind::Pending);
    assert_eq!(
        after.standing().kind(),
        StandingKind::Approved(FreshnessLevel::Fresh)
    );
    assert_eq!(before.holding(), &Holding::Pending);
    // The content is the same; what the two sides decided is not.
    assert_eq!(row(&contrast, 1).content(), Content::Same);
    let OnSides::Both { before, after } = book(&contrast, "finding").sides() else {
        panic!("declared at both sides");
    };
    assert_eq!(
        before.kinds(),
        &BTreeMap::from([(StandingKind::Pending, 1)])
    );
    assert_eq!(
        after.kinds(),
        &BTreeMap::from([(StandingKind::Approved(FreshnessLevel::Fresh), 1)])
    );
    assert_eq!(after.tally().valid, 1);
}

#[test]
fn a_document_on_a_name_that_cannot_be_told_cannot_be_told_and_is_counted() {
    let docs = || vec![fr(1, &[]), sp_testing(2, &["FR-1"], &["tests/a.rs"])];
    let before = shelf_with(docs(), &[("tests/a.rs", Some(h("a")))]);
    let records = approved(&before, &[1, 2]);
    // After, the adapter cannot tell the name (a build that is not there).
    let untold = ArtifactReading::cannot_tell(NonBlank::new("not built").unwrap());
    let after = shelf_answered(docs(), &[("tests/a.rs", untold)]);
    let contrast = of((&before, &records), (&after, &records));
    let after_doc = row(&contrast, 2).sides().after().unwrap();
    assert!(
        matches!(after_doc.holding(), Holding::CannotTell { .. }),
        "{after_doc:?}"
    );
    let OnSides::Both { before, after } = book(&contrast, "spec").sides() else {
        panic!("declared at both sides");
    };
    assert_eq!(before.cannot_tell(), 0);
    assert_eq!(after.cannot_tell(), 1);
}

#[test]
fn a_document_that_does_not_hold_on_a_name_that_cannot_be_told_is_not_counted_as_untold() {
    let docs = || {
        vec![
            fr(1, &[]),
            sp_testing(2, &["FR-1"], &["tests/a.rs", "tests/b.rs"]),
        ]
    };
    let before = shelf_with(
        docs(),
        &[("tests/a.rs", Some(h("a"))), ("tests/b.rs", Some(h("b")))],
    );
    let records = approved(&before, &[1, 2]);
    // After, one name is edited and the adapter cannot tell the other.
    let edited =
        ArtifactReading::of_hashes(BTreeMap::from([(Comparison::Bytes, h("edited"))]), None);
    let untold = ArtifactReading::cannot_tell(NonBlank::new("not built").unwrap());
    let after = shelf_answered(docs(), &[("tests/a.rs", edited), ("tests/b.rs", untold)]);
    let contrast = of((&before, &records), (&after, &records));
    let after_doc = row(&contrast, 2).sides().after().unwrap();
    let Holding::DoesNotHold { untold, .. } = after_doc.holding() else {
        panic!("does not hold: {after_doc:?}");
    };
    assert!(
        !untold.is_empty(),
        "it stands on a name that cannot be told"
    );
    let after_book = book(&contrast, "spec").sides().after().unwrap();
    assert_eq!(after_book.cannot_tell(), 0);
}

#[test]
fn a_book_and_a_covering_link_one_side_declares_are_on_that_side_only() {
    let mut without_design = decls();
    without_design.retain(|book| book.name != "design");
    let declared_before = Schema::validate(without_design, &spaces()).unwrap();
    let declared_after = grounds_covering();
    let before = shelf_of(&declared_before, vec![fr(1, &[])]);
    let after = shelf_of(&declared_after, vec![fr(1, &[])]);
    let none = ledger(vec![]);
    let contrast = of((&before, &none), (&after, &none));
    assert_eq!(book(&contrast, "design").sides().on(), On::After);
    assert_eq!(book(&contrast, "finding").sides().on(), On::Both);
    let grounds = link(&contrast, "spec", "grounds");
    assert_eq!(grounds.sides().on(), On::After);
    assert_eq!(
        grounds.only_gaps(),
        GapsCompared::OneSide,
        "nothing to compare with"
    );
    let after_side = grounds.sides().after().unwrap();
    assert_eq!(after_side.listing(), &CoverListing::Docs);
    assert_eq!(
        after_side.gaps(),
        &BTreeSet::from([CoverTarget::Doc(docid(1))])
    );
}

#[test]
fn the_gaps_at_one_side_only_are_told_for_a_link_both_sides_declare() {
    let schema = grounds_covering();
    let before = shelf_of(&schema, vec![fr(1, &[]), sp_testing(2, &[], &[])]);
    let after = shelf_of(&schema, vec![fr(1, &[]), sp_testing(2, &["FR-1"], &[])]);
    let none = ledger(vec![]);
    let contrast = of((&before, &none), (&after, &none));
    let grounds = link(&contrast, "spec", "grounds");
    assert_eq!(grounds.sides().on(), On::Both);
    assert_eq!(
        grounds.only_gaps(),
        GapsCompared::Compared(OnlyGaps {
            before: BTreeSet::from([CoverTarget::Doc(docid(1))]),
            after: BTreeSet::new(),
        })
    );
}

/// The contrast of one shelf whose spec's `tests` covers `tests/**`, the names listed
/// as `before` at the side before and as `after` at the side after.
fn artifacts_covered(before: NameListing, after: NameListing) -> Contrast {
    let selection = Selection::new(vec!["tests/**".to_owned()], Vec::new()).unwrap();
    let decls = decls_covering(&[(
        "spec",
        "tests",
        CoverDecl::Table {
            strength: None,
            include: vec!["tests/**".to_owned()],
            exclude: Vec::new(),
            parts: None,
            where_: Vec::new(),
        },
    )]);
    let checks = SelectionChecks::from([((file_space(), selection.clone()), SelectionCheck::Ok)]);
    let schema = Schema::declared(
        ShelfDecl::of_books(decls),
        &Default::default(),
        &spaces(),
        &checks,
        &Default::default(),
    )
    .unwrap();
    let docs: Vec<DocReading> = vec![fr(1, &[])];
    let both = shelf_of(&schema, docs);
    let none = ledger(vec![]);
    let listed = |listing: NameListing| {
        Listings::Asked(BTreeMap::from([(
            (file_space(), selection.clone()),
            listing,
        )]))
    };
    let (was, is) = (
        assess(&both, &none, at(), &listed(before)),
        assess(&both, &none, at(), &listed(after)),
    );
    contrast(
        EndView::Read {
            shelf: &both,
            assessment: &was,
        },
        EndView::Read {
            shelf: &both,
            assessment: &is,
        },
    )
}

fn all_of(names: &[&str]) -> NameListing {
    NameListing::All(names.iter().map(|n| name(n)).collect())
}

#[test]
fn a_cover_of_artifacts_carries_how_complete_each_sides_listing_is() {
    // Before, the listing was cut short; after, it is whole and nobody reaches its name.
    let partial = NameListing::Some {
        found: BTreeSet::from([name("tests/a.rs")]),
        why: NonBlank::new("cut at a bound").unwrap(),
    };
    let contrast = artifacts_covered(partial, all_of(&["tests/a.rs"]));
    let tests = link(&contrast, "spec", "tests");
    let OnSides::Both { before, after } = tests.sides() else {
        panic!("declared at both sides");
    };
    let CoverListing::Names { completeness, .. } = before.listing() else {
        panic!("a cover of names");
    };
    assert!(matches!(completeness, Completeness::Partial(_)));
    assert!(before.gaps().is_empty(), "a partial listing proves no gap");
    let CoverListing::Names { completeness, .. } = after.listing() else {
        panic!("a cover of names");
    };
    assert_eq!(completeness, &Completeness::All);
    let gap = BTreeSet::from([CoverTarget::Artifact(name("tests/a.rs"))]);
    assert_eq!(after.gaps(), &gap);
    // The side before proves no gap, so the gap after is not told as new.
    assert_eq!(tests.only_gaps(), GapsCompared::NotListedWhole);
}

#[test]
fn the_gaps_of_a_cover_of_artifacts_are_compared_only_when_both_sides_list_every_name() {
    // Both whole: tests/b.rs is a gap after only.
    let whole = artifacts_covered(
        all_of(&["tests/a.rs"]),
        all_of(&["tests/a.rs", "tests/b.rs"]),
    );
    assert_eq!(
        link(&whole, "spec", "tests").only_gaps(),
        GapsCompared::Compared(OnlyGaps {
            before: BTreeSet::new(),
            after: BTreeSet::from([CoverTarget::Artifact(name("tests/b.rs"))]),
        })
    );
    // Before could not be listed: nothing is compared.
    let cannot = artifacts_covered(
        NameListing::CannotList(NonBlank::new("nothing to list from").unwrap()),
        all_of(&["tests/a.rs", "tests/b.rs"]),
    );
    assert_eq!(
        link(&cannot, "spec", "tests").only_gaps(),
        GapsCompared::NotListedWhole
    );
}

#[test]
fn a_side_whose_declaration_cannot_be_used_has_no_row_book_or_link() {
    let schema = grounds_covering();
    let after = shelf_of(&schema, vec![fr(1, &[])]);
    let none = ledger(vec![]);
    let is = assess_unasked(&after, &none, at());
    let missing = Undeclared::Missing;
    let contrast = contrast(
        EndView::Undeclared(&missing),
        EndView::Read {
            shelf: &after,
            assessment: &is,
        },
    );
    assert!(!contrast.rows.is_empty());
    assert!(
        contrast
            .rows
            .iter()
            .all(|row| row.sides().on() == On::After)
    );
    assert!(!contrast.books.is_empty());
    assert!(
        contrast
            .books
            .iter()
            .all(|book| book.sides().on() == On::After)
    );
    assert_eq!(link(&contrast, "spec", "grounds").sides().on(), On::After);
    // Neither side read: nothing.
    let nothing = contrast_of_nothing(&missing);
    assert!(nothing.rows.is_empty() && nothing.books.is_empty() && nothing.links.is_empty());
}

#[test]
fn the_gate_reads_whether_the_ledger_is_whole_and_whether_who_committed_passes() {
    use crate::domain::shelf::commits::BaseUnusable;
    use crate::domain::shelf::committed::{Committed, UnaskedUnit};
    use crate::domain::shelf::kept::Kept;

    let whole = Kept::Whole;
    let not_whole = Kept::CannotTell {
        missing: Vec::new(),
        unreadable: NonEmptyVec::new(".whyshelf/ledger/x.json".parse().unwrap(), Vec::new()),
    };
    let passes = Committed::NoRule;
    let fails = Committed::BaseUnusable {
        why: BaseUnusable::ThroughLink,
        units: vec![UnaskedUnit::Map],
    };
    assert_eq!(ContrastGate::of(&whole, &passes), ContrastGate::Passes);
    assert!(ContrastGate::of(&whole, &passes).passes());
    assert_eq!(
        ContrastGate::of(&not_whole, &passes),
        ContrastGate::Stopped(NonEmptyVec::new(GateStop::LedgerNotWhole, Vec::new()))
    );
    assert_eq!(
        ContrastGate::of(&whole, &fails),
        ContrastGate::Stopped(NonEmptyVec::new(
            GateStop::NotCommittedByTheirNames,
            Vec::new()
        ))
    );
    let both = ContrastGate::of(&not_whole, &fails);
    assert_eq!(
        both,
        ContrastGate::Stopped(NonEmptyVec::new(
            GateStop::LedgerNotWhole,
            vec![GateStop::NotCommittedByTheirNames]
        ))
    );
    assert!(!both.passes());
}

fn contrast_of_nothing(undeclared: &Undeclared) -> Contrast {
    contrast(
        EndView::Undeclared(undeclared),
        EndView::Undeclared(undeclared),
    )
}
