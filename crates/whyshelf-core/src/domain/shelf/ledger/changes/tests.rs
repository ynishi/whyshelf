//! Tests of how the records of two ends differ ([`RecordChanges::between`]), one for
//! each way an identity can change and for the identities that do not, and of the
//! documents the records of some identities reach ([`RecordChanges::docs_reached`]).

use crate::domain::nonempty::{NonBlank, NonEmptySet};
use crate::domain::shelf::build::Shelf;
use crate::domain::shelf::fixtures_tests::{approve, by, docid, fr, jid, ledger, shelf};
use crate::domain::shelf::ledger::{JudgedAt, Revocation};

use super::*;

fn s() -> Shelf {
    shelf(vec![fr(1, &[]), fr(2, &[])])
}

/// The approval `judgement` of FR-`subject`, made at `at`: two of one identity made at
/// other times are two records that differ.
fn approval(subject: u128, judgement: u128, at: i64) -> Record {
    approve(&s(), &ledger(Vec::new()), subject, judgement, at, None)
}

/// The revocation `judgement` of the record `target`.
fn withdraw(judgement: u128, target: u128) -> Record {
    Record::Revocation(Revocation::new(
        jid(judgement),
        NonEmptySet::new(jid(target), []),
        by(),
        JudgedAt::new(60),
        NonBlank::new("not needed").unwrap(),
    ))
}

/// Each identity that differs between `before` and `after`, with how.
fn changed(before: &[Record], after: &[Record]) -> Vec<(JudgementId, RecordChange)> {
    RecordChanges::between(before, after).iter().collect()
}

#[test]
fn an_identity_only_the_end_after_has_is_added() {
    let a = approval(1, 1001, 10);
    assert_eq!(
        changed(&[], std::slice::from_ref(&a)),
        [(jid(1001), RecordChange::Added)]
    );
}

#[test]
fn an_identity_only_the_end_before_has_is_gone() {
    let a = approval(1, 1001, 10);
    assert_eq!(
        changed(std::slice::from_ref(&a), &[]),
        [(jid(1001), RecordChange::Gone)]
    );
}

#[test]
fn a_record_before_that_is_not_there_after_is_dropped_whether_rewritten_or_one_of_a_conflict() {
    let (a, rewritten) = (approval(1, 1001, 10), approval(1, 1001, 20));
    assert_ne!(a.hash(), rewritten.hash());
    // The same identity with other content.
    assert_eq!(
        changed(std::slice::from_ref(&a), std::slice::from_ref(&rewritten)),
        [(jid(1001), RecordChange::Dropped)]
    );
    // One of two records that conflict is gone.
    assert_eq!(
        changed(&[a.clone(), rewritten.clone()], std::slice::from_ref(&a)),
        [(jid(1001), RecordChange::Dropped)]
    );
}

#[test]
fn a_record_of_the_identity_added_beside_the_one_before_grows_it() {
    let (a, other) = (approval(1, 1001, 10), approval(1, 1001, 20));
    assert_eq!(
        changed(std::slice::from_ref(&a), &[a.clone(), other]),
        [(jid(1001), RecordChange::Grown)]
    );
}

#[test]
fn identities_with_the_same_records_at_both_ends_are_not_listed() {
    let (a, b) = (approval(1, 1001, 10), approval(2, 1002, 10));
    assert!(changed(&[], &[]).is_empty());
    assert!(changed(&[a.clone(), b.clone()], &[b, a.clone()]).is_empty());
    // The same record twice is one record, as the ledger reads it: taking a copy away
    // changes nothing.
    assert!(changed(&[a.clone(), a.clone()], std::slice::from_ref(&a)).is_empty());
    assert!(changed(std::slice::from_ref(&a), &[a.clone(), a.clone()]).is_empty());
}

#[test]
fn every_identity_that_differs_is_listed_in_the_order_of_the_identities() {
    let (a, b, c) = (
        approval(1, 1001, 10),
        approval(2, 1002, 10),
        approval(2, 1003, 10),
    );
    let b_later = approval(2, 1002, 20);
    assert_eq!(
        changed(&[b, c], &[a, b_later]),
        [
            (jid(1001), RecordChange::Added),
            (jid(1002), RecordChange::Dropped),
            (jid(1003), RecordChange::Gone),
        ]
    );
}

#[test]
fn the_documents_reached_follow_a_revocation_to_what_it_withdraws() {
    let a = approval(1, 1001, 10);
    let w = withdraw(1002, 1001);
    let after = [a.clone(), w];
    let changes = RecordChanges::between(std::slice::from_ref(&a), &after);
    // The revocation is the only change, and the approval it withdraws, which is the
    // same at both ends, is where it leads.
    assert_eq!(changes.get(jid(1001)), None);
    assert_eq!(changes.get(jid(1002)), Some(RecordChange::Added));
    assert_eq!(
        changes.docs_reached([jid(1002)]),
        BTreeSet::from([docid(1)])
    );
    assert_eq!(
        changes.docs_reached([jid(1001)]),
        BTreeSet::from([docid(1)])
    );
    assert_eq!(changes.docs_reached([]), BTreeSet::new());
    // An identity no record has at either end reaches nothing.
    assert_eq!(changes.docs_reached([jid(9999)]), BTreeSet::new());
}

#[test]
fn the_new_records_are_those_of_the_end_after_whose_identity_and_hash_the_end_before_has_not() {
    let (a, b) = (approval(1, 1001, 10), approval(2, 1002, 10));
    let rewritten = approval(1, 1001, 20);
    let gone = approval(2, 1003, 10);
    let new = approval(2, 1004, 10);
    let before = [a.clone(), gone];
    // `b` twice is one record; `rewritten` is `a`'s identity with another hash.
    let after = [a, rewritten.clone(), b.clone(), b.clone(), new.clone()];
    let changes = RecordChanges::between(&before, &after);
    let ids_and_hashes: Vec<(JudgementId, RecordHash)> = changes
        .new_records()
        .into_iter()
        .map(|record| (record.id(), record.hash()))
        .collect();
    let mut expected = vec![
        (rewritten.id(), rewritten.hash()),
        (b.id(), b.hash()),
        (new.id(), new.hash()),
    ];
    expected.sort();
    assert_eq!(ids_and_hashes, expected);
    // A record before that is after too, and one before only, are no new record.
    assert!(
        RecordChanges::between(&before, &before)
            .new_records()
            .is_empty()
    );
    assert!(
        RecordChanges::between(&before, &[])
            .new_records()
            .is_empty()
    );
}

#[test]
fn the_documents_reached_are_read_from_the_records_of_both_ends() {
    let (a, b) = (approval(1, 1001, 10), approval(2, 1002, 10));
    let w = withdraw(1003, 1002);
    // The revocation is at the end before only, and the record it withdraws at the end
    // after only: the walk finds each at the end it is at.
    let (before, after) = ([a.clone(), w.clone()], [a, b]);
    let changes = RecordChanges::between(&before, &after);
    assert_eq!(changes.get(jid(1003)), Some(RecordChange::Gone));
    assert_eq!(
        changes.docs_reached([jid(1003)]),
        BTreeSet::from([docid(2)])
    );
}
