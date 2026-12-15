//! Tests of the related approved documents a pending document has not met
//! ([`of`], [`met`], [`NamedItem::read`]).
//!
//! The documents are findings with a `title` and the field `tags` (a `list`) that the
//! declaration names under `[check] unmet`, unless a test says otherwise. A finding is
//! about what its title says, so two findings with words in common are related.

use std::collections::{BTreeMap, BTreeSet};

use crate::domain::id::DocId;
use crate::domain::nonempty::{NonBlank, NonEmptySet};

use super::build::{DocReading, RawValue, Shelf};
use super::doc::Doc;
use super::fixtures_tests::{
    approve, by, decls, deny, docid, jid, ledger, list, reading, sided, spaces, text,
};
use super::freshness::{FreshnessLevel, Standing, StandingKind, assess_unasked};
use super::ledger::{JudgedAt, Ledger, Record, Revocation};
use super::schema::{
    BuiltinPresets, Cardinality, CheckDecl, EntryName, FaultSeverity, Propagation, Schema,
    ShelfDecl, UnmetDecl,
};
use super::unmet::{
    AtApproval, Met, NameMiss, NamedItem, NamedMiss, Unmet, UnmetCheck, UnmetEntry, UnmetPair,
    UnmetTold, Way, met, of,
};

/// The declaration of the three books with `[check] unmet` asking for `candidates`
/// documents in the field `tags`, at the strength `strength` (`warn` when none).
fn decl(candidates: i64, strength: Option<&str>) -> ShelfDecl {
    ShelfDecl {
        check: CheckDecl {
            unmet: Some(UnmetDecl {
                candidates,
                field: "tags".to_owned(),
                strength: strength.map(str::to_owned),
            }),
            ..CheckDecl::default()
        },
        ..ShelfDecl::of_books(decls())
    }
}

fn schema_of(decl: ShelfDecl) -> Schema {
    Schema::declared(
        decl,
        &BuiltinPresets::new(),
        &spaces(),
        &Default::default(),
        &Default::default(),
    )
    .unwrap()
}

fn shelf_of(candidates: i64, readings: Vec<DocReading>) -> Shelf {
    super::fixtures_tests::shelf_of(&schema_of(decl(candidates, None)), readings)
}

/// A finding `FR-<n>` with identity `n`, a title and these other entries.
fn finding(n: u128, title: &str, more: &[(&str, RawValue)]) -> DocReading {
    let mut extra = vec![("title", text(title))];
    extra.extend(more.iter().cloned());
    reading(
        &format!("findings/fr-{n}.md"),
        n,
        &format!("FR-{n}"),
        &extra,
    )
}

/// A spec `SP-<n>` with identity `n` and a title.
fn spec(n: u128, title: &str) -> DocReading {
    reading(
        &format!("specs/sp-{n}.md"),
        n,
        &format!("SP-{n}"),
        &[("title", text(title))],
    )
}

/// The approvals of `subjects`, each on its own frame, at time 10.
fn approvals(shelf: &Shelf, subjects: &[u128]) -> Vec<Record> {
    let none = ledger(Vec::new());
    subjects
        .iter()
        .map(|n| approve(shelf, &none, *n, 1000 + *n, 10, None))
        .collect()
}

fn standings(shelf: &Shelf, ledger: &Ledger) -> BTreeMap<DocId, Standing> {
    assess_unasked(shelf, ledger, JudgedAt::new(100))
        .standings()
        .clone()
}

/// What `of` makes of `shelf` when `approved` are approved and no other document is.
fn listed(shelf: &Shelf, approved: &[u128]) -> Option<UnmetCheck> {
    let decided = ledger(approvals(shelf, approved));
    of(shelf, &decided, &standings(shelf, &decided))
}

/// What `of` makes of `shelf`, which has entries.
fn entries(shelf: &Shelf, approved: &[u128]) -> Vec<UnmetEntry> {
    listed(shelf, approved)
        .expect("`[check] unmet` is declared")
        .entries
}

/// The documents an entry lists as not met, in its order.
fn unmet_of(entry: &UnmetEntry) -> Vec<DocId> {
    entry.unmet.iter().map(|pair| pair.related.id()).collect()
}

/// The shelf of the main scenario: FR-1 is pending and the others are approved.
///
/// ```text
///   FR-1  alpha beta gamma   (pending; `more` are its other entries)
///   FR-2  alpha beta gamma   most related to FR-1
///   FR-3  alpha beta         then this
///   FR-4  zeta               unrelated
/// ```
fn scenario(candidates: i64, more: &[(&str, RawValue)]) -> Shelf {
    shelf_of(
        candidates,
        vec![
            finding(1, "alpha beta gamma", more),
            finding(2, "alpha beta gamma", &[]),
            finding(3, "alpha beta", &[]),
            finding(4, "zeta", &[]),
        ],
    )
}

fn doc(shelf: &Shelf, n: u128) -> &Doc {
    shelf.doc(docid(n)).unwrap()
}

fn item(text: &str) -> NonBlank {
    NonBlank::new(text).unwrap()
}

#[test]
fn nothing_is_computed_when_check_does_not_declare_unmet() {
    let shelf = super::fixtures_tests::shelf(vec![
        finding(1, "alpha beta gamma", &[]),
        finding(2, "alpha beta gamma", &[]),
    ]);
    assert_eq!(listed(&shelf, &[2]), None);
}

#[test]
fn a_declaration_with_no_pending_document_to_look_at_lists_no_entry() {
    // Every finding is approved, and a pending spec is of a book that does not
    // declare the field.
    let shelf = shelf_of(
        3,
        vec![
            finding(1, "alpha beta gamma", &[]),
            finding(2, "alpha beta gamma", &[]),
            spec(3, "alpha beta gamma"),
        ],
    );
    assert_eq!(
        listed(&shelf, &[1, 2]),
        Some(UnmetCheck {
            strength: FaultSeverity::Warn,
            entries: Vec::new(),
        })
    );
}

#[test]
fn only_pending_documents_of_a_book_that_declares_the_field_are_looked_at() {
    let shelf = shelf_of(
        3,
        vec![
            finding(1, "alpha beta gamma", &[]),
            finding(2, "alpha beta gamma", &[]),
            finding(3, "alpha beta gamma", &[]),
            spec(4, "alpha beta gamma"),
            finding(5, "zeta", &[]),
        ],
    );
    // FR-1 is pending; FR-2 is approved and FR-3 is denied; SP-4 is pending, and the
    // book of the specs has no such field. FR-5 (approved) shares no word: without it
    // every document would have every word, and no word would count.
    let mut records = approvals(&shelf, &[2, 5]);
    records.push(super::fixtures_tests::deny(&shelf, 3, 2003, 20));
    let decided = ledger(records);
    let check = of(&shelf, &decided, &standings(&shelf, &decided)).unwrap();
    assert_eq!(check.entries.len(), 1);
    assert_eq!(check.entries[0].doc, docid(1));
    assert_eq!(unmet_of(&check.entries[0]), [docid(2)]);
}

#[test]
fn the_strength_is_the_one_the_declaration_says() {
    let schema = schema_of(decl(3, Some("error")));
    let shelf = super::fixtures_tests::shelf_of(&schema, vec![finding(1, "alpha", &[])]);
    assert_eq!(
        listed(&shelf, &[]).map(|check| check.strength),
        Some(FaultSeverity::Error)
    );
}

#[test]
fn the_candidates_are_cut_first_and_a_document_met_does_not_bring_the_next_one_in() {
    // FR-1 has met FR-2, the first of its candidates: with one candidate looked at, there
    // is nothing to say, and FR-3 is not looked at.
    let shelf = scenario(1, &[("base", list(&["FR-2"]))]);
    assert!(entries(&shelf, &[2, 3, 4]).is_empty());

    // With two looked at, FR-3 is the one not met.
    let shelf = scenario(2, &[("base", list(&["FR-2"]))]);
    let entries = entries(&shelf, &[2, 3, 4]);
    assert_eq!(entries.len(), 1);
    assert_eq!(unmet_of(&entries[0]), [docid(3)]);

    // With none met, the first N are listed in the order of `related`, and FR-4,
    // which shares nothing, is none of them.
    let shelf = scenario(2, &[]);
    let entries = self::entries(&shelf, &[2, 3, 4]);
    assert_eq!(unmet_of(&entries[0]), [docid(2), docid(3)]);
    let shelf = scenario(9, &[]);
    assert_eq!(
        unmet_of(&self::entries(&shelf, &[2, 3, 4])[0]),
        [docid(2), docid(3)]
    );
}

#[test]
fn a_pair_has_the_related_document_and_where_its_approval_stands() {
    let shelf = scenario(1, &[]);
    let entries = entries(&shelf, &[2, 3, 4]);
    let pair: &UnmetPair = &entries[0].unmet[0];
    assert_eq!(pair.related.id(), docid(2));
    assert_eq!(pair.standing, StandingKind::Approved(FreshnessLevel::Fresh));
    assert_eq!(pair.related.words(), ["gamma", "alpha", "beta"]);
}

#[test]
fn a_link_of_any_meaning_meets_a_candidate() {
    for (link, name) in [
        ("base", "base"),
        ("related", "related"),
        ("supersedes", "supersedes"),
    ] {
        let shelf = scenario(1, &[(link, list(&["FR-2"]))]);
        assert!(
            entries(&shelf, &[2, 3, 4]).is_empty(),
            "a link `{link}` meets"
        );
        assert_eq!(
            met(doc(&shelf, 1), &[], docid(2)),
            Some(Met::Linked(EntryName::new(name).unwrap()))
        );
    }
}

#[test]
fn the_first_link_by_name_is_the_one_that_met() {
    let shelf = scenario(
        1,
        &[("related", list(&["FR-2"])), ("base", list(&["FR-2"]))],
    );
    assert_eq!(
        met(doc(&shelf, 1), &[], docid(2)),
        Some(Met::Linked(EntryName::new("base").unwrap()))
    );
}

#[test]
fn the_field_meets_a_candidate_by_key_book_and_key_or_identity() {
    let by_identity = docid(2).to_string();
    for written in ["FR-2", "finding:FR-2", by_identity.as_str()] {
        let shelf = scenario(1, &[("tags", list(&[written]))]);
        assert!(entries(&shelf, &[2, 3, 4]).is_empty(), "`{written}` meets");
        let items = [NamedItem::read(
            &shelf,
            &ledger(Vec::new()),
            doc(&shelf, 1),
            &item(written),
        )];
        assert_eq!(
            items,
            [NamedItem::Doc {
                written: item(written),
                id: docid(2)
            }]
        );
        assert_eq!(met(doc(&shelf, 1), &items, docid(2)), Some(Met::Named));
        assert_eq!(met(doc(&shelf, 1), &items, docid(3)), None);
    }
}

#[test]
fn a_link_from_the_candidate_to_the_pending_document_does_not_meet() {
    // FR-2 informs of FR-1; FR-1 writes nothing of FR-2.
    let shelf = shelf_of(
        1,
        vec![
            finding(1, "alpha beta gamma", &[]),
            finding(2, "alpha beta gamma", &[("related", list(&["FR-1"]))]),
            finding(3, "zeta", &[]),
        ],
    );
    assert_eq!(met(doc(&shelf, 1), &[], docid(2)), None);
    let entries = entries(&shelf, &[2, 3]);
    assert_eq!(unmet_of(&entries[0]), [docid(2)]);
}

#[test]
fn the_name_of_a_document_met_is_no_miss_and_each_miss_is_told_with_its_reason() {
    let ghost = docid(7).to_string();
    let sided_id = docid(8).to_string();
    let written = [
        "FR-99",           // no document
        "finding:FR-99",   // no document
        "nobook:FR-1",     // no book
        "SP-1",            // a key of the grammar of another book only: no document
        "FR-5",            // two documents
        ghost.as_str(),    // known by the ledger, held by no file
        sided_id.as_str(), // shown by a conflict
        "FR-1",            // the pending document itself
        "bad key",         // no reference
        "abcdef12",        // a short identity
    ];
    let shelf = shelf_of(
        3,
        vec![
            finding(1, "alpha beta gamma", &[("tags", list(&written))]),
            finding(2, "alpha beta gamma", &[]),
            // Shares no word, so that the words of FR-1 and FR-2 count.
            finding(3, "zeta", &[]),
            finding(5, "x", &[]),
            reading(
                "findings/fr-5-again.md",
                15,
                "FR-5",
                &[("title", text("y"))],
            ),
            sided("findings/fr-8.md", &[8, 9]),
        ],
    );
    // FR-7 was approved when a file held it.
    let before = shelf_of(3, vec![finding(7, "w", &[])]);
    let mut records = approvals(&shelf, &[2, 3]);
    records.push(approve(&before, &ledger(Vec::new()), 7, 1007, 10, None));
    let decided = ledger(records);
    let standings = standings(&shelf, &decided);
    let check = of(&shelf, &decided, &standings).unwrap();

    let entry = &check.entries[0];
    assert_eq!(entry.doc, docid(1));
    let told: Vec<(&str, &str)> = entry
        .names_nothing
        .iter()
        .map(|miss| (miss.written.as_str(), miss.why.word()))
        .collect();
    assert_eq!(
        told,
        [
            ("FR-99", "no_document"),
            ("finding:FR-99", "no_document"),
            ("nobook:FR-1", "no_document"),
            ("SP-1", "no_document"),
            ("FR-5", "ambiguous"),
            (ghost.as_str(), "no_file"),
            (sided_id.as_str(), "unreadable"),
            ("FR-1", "itself"),
            ("bad key", "not_a_reference"),
            ("abcdef12", "not_a_reference"),
        ]
    );
    // The documents it has not met are listed all the same.
    assert_eq!(unmet_of(entry), [docid(2)]);
}

#[test]
fn an_entry_that_has_only_names_that_name_nothing_is_still_listed() {
    let shelf = scenario(1, &[("base", list(&["FR-2"])), ("tags", list(&["FR-99"]))]);
    let entries = entries(&shelf, &[2, 3, 4]);
    assert_eq!(entries.len(), 1);
    assert!(entries[0].unmet.is_empty());
    assert_eq!(
        entries[0].names_nothing,
        [NameMiss {
            written: item("FR-99"),
            why: NamedMiss::NoDocument,
        }]
    );
}

#[test]
fn a_pending_document_that_has_met_everything_has_no_entry() {
    let shelf = scenario(2, &[("base", list(&["FR-2"])), ("tags", list(&["FR-3"]))]);
    assert!(entries(&shelf, &[2, 3, 4]).is_empty());
}

#[test]
fn the_ways_are_the_links_that_inform_then_depend_then_replace_each_by_name() {
    let shelf = scenario(1, &[]);
    let entries = entries(&shelf, &[2, 3, 4]);
    let name = |text: &str| EntryName::new(text).unwrap();
    assert_eq!(
        entries[0].unmet[0].of.ways,
        [
            Way::Link {
                name: name("related"),
                means: Propagation::Informs
            },
            Way::Link {
                name: name("base"),
                means: Propagation::Depends
            },
            Way::Replace {
                name: name("supersedes")
            },
        ]
    );
}

#[test]
fn a_link_that_holds_one_document_and_does_so_already_is_no_way() {
    let mut books = decls();
    for link in &mut books[0].links {
        if link.name == "related" {
            link.cardinality = Cardinality::Optional;
        }
    }
    let schema = schema_of(ShelfDecl {
        check: decl(1, None).check,
        ..ShelfDecl::of_books(books)
    });
    let readings = |extra: &[(&str, RawValue)]| {
        vec![
            finding(1, "alpha beta gamma", extra),
            finding(2, "alpha beta gamma", &[]),
            finding(3, "alpha beta", &[]),
            // Shares no word: without it every word would be in every document, and
            // none would count.
            finding(4, "zeta", &[]),
        ]
    };
    // FR-1 informs of FR-3 already, and that is the one `related` it may write; FR-2,
    // the most related, is the one candidate.
    let held = super::fixtures_tests::shelf_of(&schema, readings(&[("related", list(&["FR-3"]))]));
    let entries = entries(&held, &[2, 3, 4]);
    let ways: Vec<&Way> = entries[0].unmet[0].of.ways.iter().collect();
    assert!(
        ways.iter().all(|way| !matches!(
            way,
            Way::Link { name, .. } if name.as_str() == "related"
        )),
        "{ways:?}"
    );
    // With none written, it may.
    let free = super::fixtures_tests::shelf_of(&schema, readings(&[]));
    let entries = self::entries(&free, &[2, 3, 4]);
    assert!(entries[0].unmet[0].of.ways.iter().any(|way| matches!(
        way,
        Way::Link { name, .. } if name.as_str() == "related"
    )));
}

#[test]
fn a_candidate_of_a_book_the_pending_document_has_no_link_to_has_no_way() {
    let shelf = shelf_of(
        1,
        vec![
            finding(1, "alpha beta gamma", &[]),
            spec(2, "alpha beta gamma"),
            finding(3, "zeta", &[]),
        ],
    );
    let entries = entries(&shelf, &[2, 3]);
    assert_eq!(unmet_of(&entries[0]), [docid(2)]);
    assert!(entries[0].unmet[0].of.ways.is_empty());
}

#[test]
fn the_entries_are_in_the_order_of_the_keys_of_the_pending_documents() {
    // The identities are the other way round to the keys.
    let shelf = shelf_of(
        1,
        vec![
            reading(
                "findings/fr-2.md",
                1,
                "FR-2",
                &[("title", text("alpha beta gamma"))],
            ),
            reading(
                "findings/fr-1.md",
                2,
                "FR-1",
                &[("title", text("alpha beta gamma"))],
            ),
            finding(3, "alpha beta gamma", &[]),
            finding(4, "zeta", &[]),
        ],
    );
    let entries = entries(&shelf, &[3, 4]);
    let docs: Vec<DocId> = entries.iter().map(|entry| entry.doc).collect();
    assert_eq!(docs, [docid(2), docid(1)]);
}

/// The shelf of the main scenario, with `[check] unmet` at the strength `strength`.
fn scenario_at(strength: &str, candidates: i64, more: &[(&str, RawValue)]) -> Shelf {
    super::fixtures_tests::shelf_of(
        &schema_of(decl(candidates, Some(strength))),
        vec![
            finding(1, "alpha beta gamma", more),
            finding(2, "alpha beta gamma", &[]),
            finding(3, "alpha beta", &[]),
            finding(4, "zeta", &[]),
        ],
    )
}

/// The `Unmet` of a shelf that declares it, and the standings of the ledger in which
/// `approved` are approved and no other document is.
fn asked<'s>(
    shelf: &'s Shelf,
    approved: &[u128],
) -> (Unmet<'s>, Ledger, BTreeMap<DocId, Standing>) {
    let decided = ledger(approvals(shelf, approved));
    let standings = standings(shelf, &decided);
    (
        Unmet::declared(shelf).expect("`[check] unmet` is declared"),
        decided,
        standings,
    )
}

/// What an approval of FR-`n` does when `approved` are approved.
fn at_approval(shelf: &Shelf, approved: &[u128], n: u128) -> AtApproval {
    let (unmet, decided, standings) = asked(shelf, approved);
    unmet.at_approval(&decided, &standings, docid(n))
}

#[test]
fn nothing_is_asked_when_check_does_not_declare_unmet() {
    let shelf = super::fixtures_tests::shelf(vec![finding(1, "alpha", &[])]);
    assert!(Unmet::declared(&shelf).is_none());
}

#[test]
fn only_a_valid_pending_document_of_a_book_that_declares_the_field_is_looked_at() {
    let shelf = shelf_of(
        3,
        vec![
            finding(1, "alpha beta gamma", &[]),
            finding(2, "alpha beta gamma", &[]),
            spec(3, "alpha beta gamma"),
        ],
    );
    let (unmet, decided, standings) = asked(&shelf, &[2]);
    // FR-1 is pending; FR-2 is approved; SP-3 is pending, and the book of the specs
    // has no such field.
    assert!(unmet.looks_at(&standings, doc(&shelf, 1)));
    assert!(!unmet.looks_at(&standings, doc(&shelf, 2)));
    assert!(!unmet.looks_at(&standings, doc(&shelf, 3)));
    // A document the standings know nothing of is not looked at.
    assert!(!unmet.looks_at(&BTreeMap::new(), doc(&shelf, 1)));
    // A document that is not a document of the shelf has no list.
    assert_eq!(unmet.entry(&decided, &standings, docid(99)), None);
}

#[test]
fn the_entry_of_a_document_is_the_one_check_lists_for_it() {
    let shelf = scenario(2, &[("tags", list(&["FR-99"]))]);
    let (unmet, decided, standings) = asked(&shelf, &[2, 3, 4]);
    let listed = entries(&shelf, &[2, 3, 4]);
    assert_eq!(listed.len(), 1);
    assert_eq!(
        unmet.entry(&decided, &standings, docid(1)),
        Some(listed[0].clone())
    );
    // An approved document is not looked at: it has no list.
    assert_eq!(unmet.entry(&decided, &standings, docid(2)), None);
}

#[test]
fn a_document_with_nothing_to_say_has_no_entry() {
    let shelf = scenario(2, &[("base", list(&["FR-2"])), ("tags", list(&["FR-3"]))]);
    let (unmet, decided, standings) = asked(&shelf, &[2, 3, 4]);
    assert_eq!(unmet.entry(&decided, &standings, docid(1)), None);
}

#[test]
fn a_list_fails_at_error_when_it_has_a_document_not_met_and_at_no_other_time() {
    let shelf = scenario(2, &[]);
    let with_pairs = &entries(&shelf, &[2, 3, 4])[0];
    assert!(!with_pairs.unmet.is_empty());
    assert!(with_pairs.fails(FaultSeverity::Error));
    assert!(!with_pairs.fails(FaultSeverity::Warn));

    // Items that name no document fail at no strength.
    let shelf = scenario(1, &[("base", list(&["FR-2"])), ("tags", list(&["FR-99"]))]);
    let only_misses = &entries(&shelf, &[2, 3, 4])[0];
    assert!(only_misses.unmet.is_empty());
    assert!(!only_misses.names_nothing.is_empty());
    assert!(!only_misses.fails(FaultSeverity::Error));
    assert!(!only_misses.fails(FaultSeverity::Warn));
}

#[test]
fn an_approval_of_a_document_that_is_not_looked_at_or_has_nothing_to_say_is_silent() {
    // FR-2 is approved already.
    let shelf = scenario_at("error", 2, &[]);
    assert_eq!(at_approval(&shelf, &[2, 3, 4], 2), AtApproval::Silent);
    // FR-1 has met both of its candidates.
    let shelf = scenario_at(
        "error",
        2,
        &[("base", list(&["FR-2"])), ("tags", list(&["FR-3"]))],
    );
    assert_eq!(at_approval(&shelf, &[2, 3, 4], 1), AtApproval::Silent);
}

#[test]
fn an_approval_at_warn_tells_the_list_whatever_it_has() {
    let shelf = scenario_at("warn", 2, &[]);
    let AtApproval::Told(told) = at_approval(&shelf, &[2, 3, 4], 1) else {
        panic!("a list with documents not met is told at warn");
    };
    assert_eq!(told.entry, entries(&scenario(2, &[]), &[2, 3, 4])[0]);
    assert_eq!(told.field.as_str(), "tags");
}

#[test]
fn an_approval_at_error_tells_a_list_that_has_only_items_that_name_nothing() {
    let shelf = scenario_at(
        "error",
        1,
        &[("base", list(&["FR-2"])), ("tags", list(&["FR-99"]))],
    );
    let AtApproval::Told(told) = at_approval(&shelf, &[2, 3, 4], 1) else {
        panic!("a list that cannot fail is told");
    };
    assert!(told.entry.unmet.is_empty());
    assert_eq!(told.entry.names_nothing.len(), 1);
}

#[test]
fn an_approval_at_error_is_held_back_by_a_document_not_met() {
    let shelf = scenario_at("error", 2, &[]);
    let AtApproval::HeldBack(told) = at_approval(&shelf, &[2, 3, 4], 1) else {
        panic!("a document not met holds an approval back at error");
    };
    assert_eq!(told.entry.doc, docid(1));
    assert_eq!(unmet_of(&told.entry), [docid(2), docid(3)]);
}

/// A revocation `judgement` of the record `target`, made at `at`.
fn revoke(judgement: u128, target: u128, at: i64) -> Record {
    Record::Revocation(Revocation::new(
        jid(judgement),
        NonEmptySet::from_set(BTreeSet::from([jid(target)])).unwrap(),
        by(),
        JudgedAt::new(at),
        NonBlank::new("withdrawn").unwrap(),
    ))
}

/// The ledger in which FR-2, FR-3 and FR-4 are approved at time 10, followed by what
/// `then` makes of it for FR-1, with the `Unmet` of `shelf` and the standings.
fn after<'s>(
    shelf: &'s Shelf,
    then: impl FnOnce(&Ledger) -> Vec<Record>,
) -> (Unmet<'s>, Ledger, BTreeMap<DocId, Standing>) {
    let mut records = approvals(shelf, &[2, 3, 4]);
    records.extend(then(&ledger(records.clone())));
    let decided = ledger(records);
    let standings = standings(shelf, &decided);
    (
        Unmet::declared(shelf).expect("`[check] unmet` is declared"),
        decided,
        standings,
    )
}

#[test]
fn an_approval_of_a_denied_document_never_approved_is_asked_and_check_does_not_list_it() {
    let shelf = scenario_at("error", 2, &[]);
    let (unmet, decided, standings) = after(&shelf, |_| vec![deny(&shelf, 1, 2001, 20)]);
    assert_eq!(standings[&docid(1)].kind(), StandingKind::Denied);
    assert!(!unmet.looks_at(&standings, doc(&shelf, 1)));
    assert!(unmet.asks_at_approval(&decided, &standings, doc(&shelf, 1)));
    let AtApproval::HeldBack(told) = unmet.at_approval(&decided, &standings, docid(1)) else {
        panic!("a denied document never approved is held back at error");
    };
    assert_eq!(told.entry.doc, docid(1));
    assert_eq!(unmet_of(&told.entry), [docid(2), docid(3)]);
    // `check` looks only at pending documents: it lists nothing for FR-1.
    let check = of(&shelf, &decided, &standings).expect("`[check] unmet` is declared");
    assert_eq!(check.entries, Vec::new());
}

#[test]
fn an_approval_of_a_document_approved_before_and_then_denied_asks_nothing() {
    let shelf = scenario_at("error", 2, &[]);
    let (unmet, decided, standings) = after(&shelf, |so_far| {
        vec![
            approve(&shelf, so_far, 1, 2001, 15, None),
            deny(&shelf, 1, 2002, 20),
        ]
    });
    assert_eq!(standings[&docid(1)].kind(), StandingKind::Denied);
    assert!(!unmet.asks_at_approval(&decided, &standings, doc(&shelf, 1)));
    assert_eq!(
        unmet.at_approval(&decided, &standings, docid(1)),
        AtApproval::Silent
    );
}

#[test]
fn a_revoked_approval_counts_as_never_made() {
    let shelf = scenario_at("error", 2, &[]);
    // Approved, the approval revoked, then denied: asked.
    let (unmet, decided, standings) = after(&shelf, |so_far| {
        vec![
            approve(&shelf, so_far, 1, 2001, 15, None),
            revoke(3001, 2001, 18),
            deny(&shelf, 1, 2002, 20),
        ]
    });
    assert_eq!(standings[&docid(1)].kind(), StandingKind::Denied);
    assert!(matches!(
        unmet.at_approval(&decided, &standings, docid(1)),
        AtApproval::HeldBack(_)
    ));
    // Approved and the approval revoked: pending, looked at by `check` and asked.
    let (unmet, decided, standings) = after(&shelf, |so_far| {
        vec![
            approve(&shelf, so_far, 1, 2001, 15, None),
            revoke(3001, 2001, 18),
        ]
    });
    assert_eq!(standings[&docid(1)].kind(), StandingKind::Pending);
    assert!(unmet.looks_at(&standings, doc(&shelf, 1)));
    assert!(unmet.asks_at_approval(&decided, &standings, doc(&shelf, 1)));
}

#[test]
fn every_document_check_looks_at_is_asked_at_its_approval() {
    let shelf = shelf_of(
        3,
        vec![
            finding(1, "alpha beta gamma", &[]),
            finding(2, "alpha beta gamma", &[]),
            finding(3, "alpha beta gamma", &[]),
            spec(4, "alpha beta gamma"),
            finding(5, "zeta", &[]),
            finding(6, "alpha beta gamma", &[]),
        ],
    );
    // FR-1 pending, FR-2 and FR-5 approved, FR-3 denied, SP-4 of a book without the
    // field, FR-6 deprecated; neither FR-3 nor FR-6 was ever approved.
    let mut records = approvals(&shelf, &[2, 5]);
    records.push(deny(&shelf, 3, 2003, 20));
    records.push(super::fixtures_tests::deprecate(&shelf, 6, 2006, 20));
    let decided = ledger(records);
    let standings = standings(&shelf, &decided);
    let unmet = Unmet::declared(&shelf).expect("`[check] unmet` is declared");
    let looked: Vec<DocId> = shelf
        .docs()
        .values()
        .filter(|p| unmet.looks_at(&standings, p))
        .map(Doc::id)
        .collect();
    let asked: Vec<DocId> = shelf
        .docs()
        .values()
        .filter(|p| unmet.asks_at_approval(&decided, &standings, p))
        .map(Doc::id)
        .collect();
    assert_eq!(looked, [docid(1)]);
    assert_eq!(asked, [docid(1), docid(3), docid(6)]);
}

#[test]
fn a_told_list_has_the_keys_of_the_pending_document_and_of_each_document_it_names() {
    let shelf = scenario_at("error", 2, &[]);
    let AtApproval::HeldBack(told) = at_approval(&shelf, &[2, 3, 4], 1) else {
        panic!("a document not met holds an approval back at error");
    };
    let keys = BTreeMap::from([
        (docid(1), doc(&shelf, 1).key().clone()),
        (docid(2), doc(&shelf, 2).key().clone()),
        (docid(3), doc(&shelf, 3).key().clone()),
    ]);
    assert_eq!(
        told,
        UnmetTold {
            field: EntryName::new("tags").unwrap(),
            entry: told.entry.clone(),
            keys,
        }
    );
}
