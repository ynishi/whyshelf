//! Tests of the kinds that read the shape of the links: which documents are listed,
//! in which order and at which rank, on small shelves of findings that stand on one
//! another (`FR-<n>` has the identity `n`) and ledgers of approvals made in runs.

use std::collections::BTreeMap;

use crate::domain::shelf::fixtures_tests::{
    approve, deprecate, docid, fr, fr_titled, ledger, list, reading, shelf, text,
};
use crate::domain::shelf::ledger::Record;

use super::*;

/// The shelf of findings `FR-<n>`, each with the findings it stands on.
fn links(pairs: &[(u128, &[u128])]) -> Shelf {
    shelf(
        pairs
            .iter()
            .map(|(n, on)| {
                let keys: Vec<String> = on.iter().map(|m| format!("FR-{m}")).collect();
                let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
                fr(*n, &keys)
            })
            .collect(),
    )
}

/// One run: the shelf the documents are approved on, when, and which of them, upstream
/// first.
type Run<'a> = (&'a Shelf, i64, &'a [u128]);

/// The records of approvals made in these runs, in order.
fn records_of(runs: &[Run<'_>]) -> Vec<Record> {
    let mut records = Vec::new();
    for (on, at, subjects) in runs {
        for subject in *subjects {
            let so_far = ledger(records.clone());
            let judgement = 100 + u128::try_from(records.len()).unwrap();
            records.push(approve(on, &so_far, *subject, judgement, *at, None));
        }
    }
    records
}

/// What the four kinds tell of `shelf` once these runs were made.
fn told(shelf: &Shelf, runs: &[Run<'_>]) -> Vec<Finding> {
    shape(shelf, &ledger(records_of(runs)))
}

fn rk(n: usize) -> NonZeroUsize {
    NonZeroUsize::new(n).unwrap()
}

fn left(doc: u128, after: usize, below: usize, rank: usize) -> Finding {
    Finding::LeftBehind {
        doc: docid(doc),
        after,
        below,
        rank: rk(rank),
    }
}

fn chain(top: u128, depth: usize, bottom: u128, rank: usize) -> Finding {
    Finding::DeepChain {
        top: docid(top),
        depth,
        bottom: docid(bottom),
        rank: rk(rank),
    }
}

fn wide(doc: u128, dependants: usize, below: usize, rank: usize) -> Finding {
    Finding::Wide {
        doc: docid(doc),
        dependants,
        below,
        rank: rk(rank),
    }
}

fn old(doc: u128, within: usize, depth: usize, below: usize, rank: usize) -> Finding {
    Finding::OldTop {
        doc: docid(doc),
        within,
        depth,
        below,
        rank: rk(rank),
    }
}

/// The findings of `found` that `is` picks, in the order they are told.
fn picked(found: &[Finding], is: fn(&Finding) -> bool) -> Vec<Finding> {
    found
        .iter()
        .filter(|finding| is(finding))
        .cloned()
        .collect()
}

/// The findings of the kind `LeftBehind`, in the order they are told.
fn left_behind_of(found: &[Finding]) -> Vec<Finding> {
    picked(found, |finding| {
        matches!(finding, Finding::LeftBehind { .. })
    })
}

/// The findings of the kind `DeepChain`, in the order they are told.
fn deep_chain_of(found: &[Finding]) -> Vec<Finding> {
    picked(found, |finding| {
        matches!(finding, Finding::DeepChain { .. })
    })
}

/// The findings of the kind `Wide`, in the order they are told.
fn wide_of(found: &[Finding]) -> Vec<Finding> {
    picked(found, |finding| matches!(finding, Finding::Wide { .. }))
}

/// The findings of the kind `OldTop`, in the order they are told.
fn old_top_of(found: &[Finding]) -> Vec<Finding> {
    picked(found, |finding| matches!(finding, Finding::OldTop { .. }))
}

/// The documents of the findings of one kind, in the order they are told, each with its
/// rank.
fn ranks_of(found: &[Finding]) -> Vec<(DocId, NonZeroUsize)> {
    found
        .iter()
        .filter_map(|finding| match finding {
            Finding::LeftBehind { doc, rank, .. }
            | Finding::Wide { doc, rank, .. }
            | Finding::OldTop { doc, rank, .. } => Some((*doc, *rank)),
            Finding::DeepChain { top, rank, .. } => Some((*top, *rank)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_shelf_with_no_link_tells_nothing() {
    let s = links(&[(1, &[]), (2, &[]), (3, &[])]);
    assert_eq!(told(&s, &[(&s, 10, &[1, 2, 3])]), []);
}

#[test]
fn a_shelf_whose_links_name_only_the_document_itself_or_one_not_valid_tells_nothing() {
    // FR-1 names itself; FR-2 names FR-9, which has no title and so is not valid.
    let not_valid = reading("findings/fr-9.md", 9, "FR-9", &[]);
    let s = shelf(vec![fr(1, &["FR-1"]), fr(2, &["FR-9"]), not_valid]);
    assert_eq!(told(&s, &[]), []);
}

#[test]
fn documents_approved_in_the_same_run_are_not_after_one_another() {
    let s = links(&[(1, &[]), (2, &[1]), (3, &[2])]);
    let found = told(&s, &[(&s, 10, &[1, 2, 3])]);
    assert_eq!(left_behind_of(&found), []);
    // Approved in a later run, both below are after FR-1; FR-3 is not after FR-2.
    let found = told(&s, &[(&s, 10, &[1]), (&s, 20, &[2, 3])]);
    assert_eq!(left_behind_of(&found), [left(1, 2, 2, 1)]);
}

#[test]
fn a_dependant_not_approved_or_approved_before_the_content_that_stands_is_not_after() {
    let s = links(&[(1, &[]), (2, &[1]), (3, &[2])]);
    // FR-3 is pending: only FR-2 is after FR-1, of the two below it.
    let found = told(&s, &[(&s, 10, &[1]), (&s, 15, &[2])]);
    assert_eq!(left_behind_of(&found), [left(1, 1, 2, 1)]);
    // FR-1 is edited and approved again after FR-2 was approved: its earliest approval
    // of the content that stands is now later, so FR-2, stale, is not after it.
    let edited = shelf(vec![
        fr_titled(1, "edited", &[]),
        fr(2, &["FR-1"]),
        fr(3, &["FR-2"]),
    ]);
    let found = told(
        &edited,
        &[(&s, 10, &[1]), (&s, 15, &[2]), (&edited, 20, &[1])],
    );
    assert_eq!(left_behind_of(&found), []);
}

#[test]
fn an_approval_made_again_of_the_same_content_keeps_the_earliest_time() {
    let s = links(&[(1, &[]), (2, &[1])]);
    // FR-1 is approved again after FR-2: it is approved from the first time.
    let found = told(&s, &[(&s, 10, &[1]), (&s, 20, &[2]), (&s, 30, &[1])]);
    assert_eq!(left_behind_of(&found), [left(1, 1, 1, 1)]);
}

#[test]
fn a_document_with_no_approval_standing_is_not_left_behind() {
    let s = links(&[(1, &[]), (2, &[1])]);
    let mut records = records_of(&[(&s, 10, &[1]), (&s, 20, &[2])]);
    records.push(deprecate(&s, 1, 900, 30));
    let found = shape(&s, &ledger(records));
    assert_eq!(left_behind_of(&found), []);
    // It is still named by FR-2, and not approved, so last among the equal.
    assert_eq!(wide_of(&found), [wide(1, 1, 1, 1)]);
    // Never approved at all.
    let found = told(&s, &[]);
    assert_eq!(left_behind_of(&found), []);
    assert_eq!(old_top_of(&found), []);
}

#[test]
fn below_is_transitive_and_dependants_are_direct() {
    // FR-2 and FR-4 stand on FR-1; FR-3 on FR-2.
    let s = links(&[(1, &[]), (2, &[1]), (3, &[2]), (4, &[1])]);
    let found = told(&s, &[]);
    assert_eq!(wide_of(&found), [wide(1, 2, 3, 1), wide(2, 1, 1, 2)]);
    let found = told(&s, &[(&s, 10, &[1]), (&s, 20, &[2, 4]), (&s, 30, &[3])]);
    // All three below FR-1 are approved after it, and the one below FR-2 after it too.
    assert_eq!(left_behind_of(&found), [left(1, 3, 3, 1), left(2, 1, 1, 2)]);
}

#[test]
fn a_chain_is_listed_by_its_top_with_the_end_of_a_longest_chain() {
    // FR-1 is the top of two branches: FR-2, FR-3, FR-4 down, and FR-5 alone.
    let s = links(&[(1, &[]), (2, &[1]), (3, &[2]), (4, &[3]), (5, &[1])]);
    assert_eq!(deep_chain_of(&told(&s, &[])), [chain(1, 3, 4, 1)]);
    // Two branches as deep: the end is the first by key.
    let s = links(&[(1, &[]), (2, &[1]), (3, &[2]), (5, &[1]), (6, &[5])]);
    assert_eq!(deep_chain_of(&told(&s, &[])), [chain(1, 2, 3, 1)]);
    // A document that stands on another is no top, and a document in no link is none.
    let s = links(&[(1, &[]), (2, &[1]), (7, &[])]);
    assert_eq!(deep_chain_of(&told(&s, &[])), [chain(1, 1, 2, 1)]);
}

#[test]
fn chains_are_ordered_by_depth_then_by_the_earliest_approval_of_the_top_none_last() {
    let s = links(&[
        (1, &[]),
        (2, &[1]),
        (3, &[2]),
        (4, &[]),
        (5, &[4]),
        (6, &[]),
        (7, &[6]),
        (8, &[]),
        (9, &[8]),
    ]);
    // FR-6 was approved before FR-4; FR-8 never; FR-1 is the deepest, never approved.
    let found = told(&s, &[(&s, 5, &[6]), (&s, 10, &[4])]);
    assert_eq!(
        deep_chain_of(&found),
        [
            chain(1, 2, 3, 1),
            chain(6, 1, 7, 2),
            chain(4, 1, 5, 3),
            chain(8, 1, 9, 4),
        ]
    );
}

#[test]
fn a_cycle_is_one_level_and_a_chain_down_from_it_is_measured_from_it() {
    // FR-1 and FR-2 stand on each other; FR-3 on FR-2, FR-4 on FR-3.
    let s = links(&[(1, &[2]), (2, &[1]), (3, &[2]), (4, &[3])]);
    // The top is its first member by key; the chain is two links long below the cycle.
    assert_eq!(deep_chain_of(&told(&s, &[])), [chain(1, 2, 4, 1)]);
    // A document that names itself stands on no other.
    let s = links(&[(1, &[1]), (2, &[1])]);
    assert_eq!(deep_chain_of(&told(&s, &[])), [chain(1, 1, 2, 1)]);
    assert_eq!(wide_of(&told(&s, &[])), [wide(1, 1, 1, 1)]);
}

#[test]
fn wide_tells_the_direct_dependants_and_all_below() {
    // FR-1 is named by three, and FR-2 by FR-5, which FR-6 stands on.
    let s = links(&[
        (1, &[]),
        (2, &[1]),
        (3, &[1]),
        (4, &[1]),
        (5, &[2]),
        (6, &[5]),
    ]);
    assert_eq!(
        wide_of(&told(&s, &[])),
        [wide(1, 3, 5, 1), wide(2, 1, 2, 2), wide(5, 1, 1, 3)]
    );
}

#[test]
fn wide_shares_a_rank_between_equal_entries_and_the_next_takes_the_place_after() {
    // FR-1 has two dependants. FR-4, FR-6 and FR-8 have one each, and were approved at
    // 10, 10 and 20.
    let s = links(&[
        (1, &[]),
        (2, &[1]),
        (3, &[1]),
        (4, &[]),
        (5, &[4]),
        (6, &[]),
        (7, &[6]),
        (8, &[]),
        (9, &[8]),
    ]);
    let found = told(
        &s,
        &[
            (&s, 10, &[1, 4, 6]),
            (&s, 20, &[8]),
            (&s, 30, &[2, 3, 5, 7, 9]),
        ],
    );
    assert_eq!(
        wide_of(&found),
        [
            wide(1, 2, 2, 1),
            wide(4, 1, 1, 2),
            wide(6, 1, 1, 2),
            wide(8, 1, 1, 4),
        ]
    );
}

#[test]
fn old_top_places_a_document_among_the_deepest_the_widest_and_the_oldest() {
    // FR-1 has FR-2 and FR-3 below it, one under the other; FR-4 has FR-5.
    let s = links(&[(1, &[]), (2, &[1]), (3, &[2]), (4, &[]), (5, &[4])]);
    let found = told(&s, &[(&s, 10, &[1]), (&s, 20, &[4]), (&s, 30, &[2, 3, 5])]);
    // FR-1 is first in all three. FR-4 and FR-2 are as deep and as wide, FR-4 older.
    assert_eq!(
        old_top_of(&found),
        [old(1, 1, 2, 2, 1), old(4, 2, 1, 1, 2), old(2, 3, 1, 1, 3)]
    );
}

#[test]
fn old_top_lists_only_approved_documents_with_documents_below() {
    // FR-2 has none below it, FR-3 is in no link, and FR-4 is not approved.
    let s = links(&[(1, &[]), (2, &[1]), (3, &[]), (4, &[]), (5, &[4])]);
    let found = told(&s, &[(&s, 10, &[1, 3]), (&s, 20, &[2])]);
    assert_eq!(old_top_of(&found), [old(1, 1, 1, 1, 1)]);
}

/// The shelf of two chains alike, FR-1 and FR-2, FR-3 and FR-4, whose keys are `keys`
/// (the keys of FR-1 to FR-4, in order); the identities are the same.
fn twin_chains(keys: [&str; 4]) -> Shelf {
    let doc = |n: u128, key: &str, on: Option<&str>| {
        let mut extra = vec![("title", text("t"))];
        if let Some(on) = on {
            extra.push(("base", list(&[on])));
        }
        reading(&format!("findings/fr-{n}.md"), n, key, &extra)
    };
    shelf(vec![
        doc(1, keys[0], None),
        doc(2, keys[1], Some(keys[0])),
        doc(3, keys[2], None),
        doc(4, keys[3], Some(keys[2])),
    ])
}

#[test]
fn entries_equal_in_their_order_share_a_rank_whatever_their_keys() {
    let runs = |s: &Shelf| -> Vec<Finding> { told(s, &[(s, 10, &[1, 3]), (s, 20, &[2, 4])]) };
    let alike = twin_chains(["FR-1", "FR-2", "FR-3", "FR-4"]);
    let swapped = twin_chains(["FR-9", "FR-8", "FR-2", "FR-1"]);
    let (first, second) = (runs(&alike), runs(&swapped));
    // Every kind tells the two chains, equal in all they are ordered by, at one rank.
    for found in [&first, &second] {
        for kind in [left_behind_of, deep_chain_of, wide_of, old_top_of] {
            let ranks: Vec<NonZeroUsize> = ranks_of(&kind(found))
                .into_iter()
                .map(|(_, rank)| rank)
                .collect();
            assert_eq!(ranks, [rk(1), rk(1)]);
        }
    }
    // The key only orders the two inside the tie.
    let order = |found: &[Finding]| -> Vec<DocId> {
        ranks_of(&wide_of(found))
            .into_iter()
            .map(|(doc, _)| doc)
            .collect()
    };
    assert_eq!(order(&first), [docid(1), docid(3)]);
    assert_eq!(order(&second), [docid(3), docid(1)]);
    // Nothing else differs between the two.
    let by_doc = |found: &[Finding]| -> BTreeMap<DocId, Vec<NonZeroUsize>> {
        let mut by_doc: BTreeMap<DocId, Vec<NonZeroUsize>> = BTreeMap::new();
        for (doc, rank) in ranks_of(found) {
            by_doc.entry(doc).or_default().push(rank);
        }
        by_doc
    };
    assert_eq!(by_doc(&first), by_doc(&second));
}

/// The shelf of two cycles, FR-1 and FR-2 with FR-5 on FR-1, and FR-3 and FR-4 with
/// FR-6 on FR-3, whose keys are `keys` (the keys of FR-1 to FR-6, in order); the
/// identities are the same.
fn twin_cycles(keys: [&str; 6]) -> Shelf {
    let doc = |n: u128, on: &str| {
        let key = keys[usize::try_from(n - 1).unwrap()];
        let extra = vec![("title", text("t")), ("base", list(&[on]))];
        reading(&format!("findings/fr-{n}.md"), n, key, &extra)
    };
    shelf(vec![
        doc(1, keys[1]),
        doc(2, keys[0]),
        doc(3, keys[3]),
        doc(4, keys[2]),
        doc(5, keys[0]),
        doc(6, keys[2]),
    ])
}

#[test]
fn the_order_of_a_chain_from_a_cycle_does_not_depend_on_which_member_names_it() {
    // FR-2 of the first cycle was approved before FR-3 of the second, both before any
    // link was written (a document in a cycle cannot be approved); FR-1 and FR-4
    // never. Whichever member a key makes the top, the first cycle's chain comes first.
    let unlinked = links(&[(1, &[]), (2, &[]), (3, &[]), (4, &[]), (5, &[]), (6, &[])]);
    let runs =
        |s: &Shelf| -> Vec<Finding> { told(s, &[(&unlinked, 10, &[2]), (&unlinked, 20, &[3])]) };
    for keys in [
        ["FR-1", "FR-2", "FR-3", "FR-4", "FR-5", "FR-6"],
        ["FR-2", "FR-1", "FR-4", "FR-3", "FR-5", "FR-6"],
    ] {
        let found = deep_chain_of(&runs(&twin_cycles(keys)));
        let ranks: Vec<NonZeroUsize> = ranks_of(&found).into_iter().map(|(_, r)| r).collect();
        assert_eq!(ranks, [rk(1), rk(2)], "{keys:?}");
        let first = match &found[0] {
            Finding::DeepChain { top, .. } => *top,
            _ => unreachable!(),
        };
        assert!([docid(1), docid(2)].contains(&first), "{keys:?}");
    }
}

#[test]
fn shifting_the_time_of_every_approval_changes_nothing() {
    let s = links(&[(1, &[]), (2, &[1]), (3, &[2]), (4, &[]), (5, &[4])]);
    let at = |shift: i64| {
        told(
            &s,
            &[
                (&s, 10 + shift, &[1]),
                (&s, 20 + shift, &[4]),
                (&s, 30 + shift, &[2, 3, 5]),
            ],
        )
    };
    let found = at(0);
    assert!(!found.is_empty());
    assert_eq!(found, at(1_000_000_000_000));
    assert_eq!(found, at(-5));
}
