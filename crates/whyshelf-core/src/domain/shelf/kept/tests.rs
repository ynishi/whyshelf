//! Tests of whether the ledger before is kept whole after ([`kept`]): each way a record
//! is lost and the documents it is about, what is no loss, and what a file of the
//! ledger that cannot be read does to the answer.

use crate::domain::nonempty::{NonBlank, NonEmptySet};
use crate::domain::shelf::artifact::InterpretationVersion;
use crate::domain::shelf::build::Shelf;
use crate::domain::shelf::fixtures_tests::{
    approve, by, docid, file_space, fr, jid, ledger, name, path, shelf,
};
use crate::domain::shelf::ledger::{
    JudgedAt, Moved, MovedOf, PinReinterpretation, Reinterpreted, Revocation,
};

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

/// The declaration `judgement` that raises a pin of the approval `approval`.
fn reinterpret(judgement: u128, approval: u128) -> Record {
    Record::Reinterpreted(
        Reinterpreted::new(
            jid(judgement),
            jid(approval),
            NonEmptyVec::new(
                PinReinterpretation::Own {
                    from: InterpretationVersion::new(1).unwrap(),
                    to: InterpretationVersion::new(2).unwrap(),
                },
                Vec::new(),
            ),
            by(),
            JudgedAt::new(70),
            NonBlank::new("the hashes hold").unwrap(),
        )
        .unwrap(),
    )
}

/// The declaration `judgement` that the file `from` moved to `to`: about no document.
fn moved(judgement: u128, from: &str, to: &str) -> Record {
    Record::Moved(Moved::new(
        jid(judgement),
        MovedOf::new(file_space(), name(from), name(to)).unwrap(),
        by(),
        JudgedAt::new(80),
        NonBlank::new("renamed").unwrap(),
    ))
}

/// Whether the ledger of `before` is kept whole in that of `after`, with the files of
/// each that are no record.
fn run(before: (&[Record], &[UnreadFile]), after: (&[Record], &[UnreadFile])) -> Kept {
    kept(
        LedgerSide {
            records: before.0,
            unreadable: before.1,
        },
        LedgerSide {
            records: after.0,
            unreadable: after.1,
        },
    )
}

/// The file `file`, a record of a newer form than this whyshelf reads.
fn newer(file: &str) -> UnreadFile {
    UnreadFile::NewerRecord(path(file))
}

/// The file `file`, which is no record.
fn junk(file: &str) -> UnreadFile {
    UnreadFile::NoRecord(path(file))
}

/// The record `id`, lost how, about these documents.
fn lost(id: u128, how: LostHow, docs: &[u128]) -> LostRecord {
    LostRecord {
        id: jid(id),
        how,
        docs: docs.iter().map(|n| docid(*n)).collect(),
    }
}

/// What is lost, when the answer is `Lost`.
fn lost_of(kept: Kept) -> Vec<LostRecord> {
    match kept {
        Kept::Lost(records) => records.into_vec(),
        other => panic!("lost, got {other:?}"),
    }
}

#[test]
fn the_same_records_are_whole() {
    let (a, b) = (approval(1, 1001, 10), approval(2, 1002, 10));
    let answer = run((&[a.clone(), b.clone()], &[]), (&[b, a], &[]));
    assert_eq!(answer, Kept::Whole);
    assert!(answer.passes());
}

#[test]
fn a_revocation_added_is_whole() {
    let a = approval(1, 1001, 10);
    // A withdrawal adds a revocation, and the approval it withdraws stays.
    let answer = run(
        (std::slice::from_ref(&a), &[]),
        (&[a.clone(), withdraw(1002, 1001)], &[]),
    );
    assert_eq!(answer, Kept::Whole);
}

#[test]
fn a_decision_gone_is_lost_and_names_its_document() {
    let (a, b) = (approval(1, 1001, 10), approval(2, 1002, 10));
    let answer = run((&[a.clone(), b.clone()], &[]), (&[b], &[]));
    assert_eq!(lost_of(answer.clone()), [lost(1001, LostHow::Gone, &[1])]);
    assert!(!answer.passes());
}

#[test]
fn a_revocation_gone_is_lost_and_names_the_document_it_withdrew() {
    let a = approval(1, 1001, 10);
    let answer = run(
        (&[a.clone(), withdraw(1002, 1001)], &[]),
        (std::slice::from_ref(&a), &[]),
    );
    assert_eq!(lost_of(answer), [lost(1002, LostHow::Gone, &[1])]);
}

#[test]
fn a_reinterpretation_gone_is_lost_and_names_the_document_of_the_approval() {
    let a = approval(1, 1001, 10);
    let answer = run(
        (&[a.clone(), reinterpret(1003, 1001)], &[]),
        (std::slice::from_ref(&a), &[]),
    );
    assert_eq!(lost_of(answer), [lost(1003, LostHow::Gone, &[1])]);
}

#[test]
fn a_move_gone_is_lost_and_is_about_no_document() {
    let m = moved(1004, "tests/a.rs", "tests/b.rs");
    let answer = run((std::slice::from_ref(&m), &[]), (&[], &[]));
    assert_eq!(lost_of(answer), [lost(1004, LostHow::Gone, &[])]);
}

#[test]
fn a_record_gone_while_a_file_of_the_ledger_after_cannot_be_read_cannot_be_told() {
    let (a, b) = (approval(1, 1001, 10), approval(2, 1002, 10));
    let answer = run(
        (&[a.clone(), b.clone()], &[]),
        (&[b], &[junk("ledger/broken.json")]),
    );
    assert_eq!(
        answer,
        Kept::CannotTell {
            missing: vec![lost(1001, LostHow::Gone, &[1])],
            unreadable: NonEmptyVec::new(path("ledger/broken.json"), Vec::new()),
        }
    );
    assert!(!answer.passes());
}

#[test]
fn a_file_that_cannot_be_read_after_is_no_loss_while_every_record_is_there() {
    let a = approval(1, 1001, 10);
    let answer = run(
        (std::slice::from_ref(&a), &[]),
        (std::slice::from_ref(&a), &[junk("ledger/broken.json")]),
    );
    assert_eq!(answer, Kept::Whole);
}

#[test]
fn an_empty_ledger_before_is_whole_whatever_is_after() {
    let a = approval(1, 1001, 10);
    assert_eq!(run((&[], &[]), (&[], &[])), Kept::Whole);
    assert_eq!(
        run((&[], &[]), (&[a, withdraw(1002, 1001)], &[])),
        Kept::Whole
    );
}

#[test]
fn a_record_rewritten_under_its_identity_is_lost_as_rewritten() {
    let (first, rewritten) = (approval(1, 1001, 10), approval(1, 1001, 20));
    assert_ne!(first.hash(), rewritten.hash());
    let answer = run((&[first], &[]), (&[rewritten], &[]));
    assert_eq!(lost_of(answer), [lost(1001, LostHow::Rewritten, &[1])]);
}

#[test]
fn one_of_two_records_that_conflict_gone_is_lost_as_rewritten() {
    let (first, other) = (approval(1, 1001, 10), approval(1, 1001, 20));
    let answer = run((&[first.clone(), other], &[]), (&[first], &[]));
    assert_eq!(lost_of(answer), [lost(1001, LostHow::Rewritten, &[1])]);
}

#[test]
fn a_record_of_another_content_added_under_an_identity_is_whole() {
    let (first, other) = (approval(1, 1001, 10), approval(1, 1001, 20));
    // The two now conflict, which `check` tells as a problem of the ledger; no record
    // before is gone.
    let answer = run(
        (std::slice::from_ref(&first), &[]),
        (&[first.clone(), other], &[]),
    );
    assert_eq!(answer, Kept::Whole);
}

#[test]
fn a_record_of_a_newer_form_before_that_is_not_one_after_cannot_be_told() {
    let a = approval(1, 1001, 10);
    // No record is missing, and the record nobody here can read may be gone, or
    // rewritten: as a record now read, or as a file that is no record.
    for after in [Vec::new(), vec![junk("ledger/newer.json")]] {
        let answer = run(
            (std::slice::from_ref(&a), &[newer("ledger/newer.json")]),
            (std::slice::from_ref(&a), &after),
        );
        assert_eq!(
            answer,
            Kept::CannotTell {
                missing: Vec::new(),
                unreadable: NonEmptyVec::new(path("ledger/newer.json"), Vec::new()),
            }
        );
        assert!(!answer.passes());
    }
}

#[test]
fn a_file_before_that_is_no_record_removed_or_repaired_is_no_loss() {
    let a = approval(1, 1001, 10);
    // Removed.
    assert_eq!(
        run(
            (std::slice::from_ref(&a), &[junk("ledger/broken.json")]),
            (std::slice::from_ref(&a), &[]),
        ),
        Kept::Whole
    );
    // Written to be read: a record the change adds.
    assert_eq!(
        run(
            (std::slice::from_ref(&a), &[junk("ledger/broken.json")]),
            (&[a.clone(), approval(2, 1002, 10)], &[]),
        ),
        Kept::Whole
    );
}

#[test]
fn a_file_that_cannot_be_read_at_both_ends_by_one_path_is_no_change() {
    let a = approval(1, 1001, 10);
    for file in [newer("ledger/broken.json"), junk("ledger/broken.json")] {
        let answer = run(
            (std::slice::from_ref(&a), std::slice::from_ref(&file)),
            (std::slice::from_ref(&a), std::slice::from_ref(&file)),
        );
        assert_eq!(answer, Kept::Whole);
    }
}

#[test]
fn a_record_gone_beside_a_file_that_cannot_be_read_at_either_end_names_every_file_in_the_way() {
    let (a, b) = (approval(1, 1001, 10), approval(2, 1002, 10));
    let answer = run(
        (
            &[a, b.clone()],
            &[newer("ledger/old.json"), newer("ledger/same.json")],
        ),
        (&[b], &[junk("ledger/new.json"), newer("ledger/same.json")]),
    );
    assert_eq!(
        answer,
        Kept::CannotTell {
            missing: vec![lost(1001, LostHow::Gone, &[1])],
            unreadable: NonEmptyVec::new(
                path("ledger/new.json"),
                vec![path("ledger/old.json"), path("ledger/same.json")]
            ),
        }
    );
}

#[test]
fn every_record_lost_is_listed_in_the_order_of_the_identities() {
    let (a, b, c) = (
        approval(1, 1001, 10),
        approval(2, 1002, 10),
        approval(2, 1003, 10),
    );
    let b_later = approval(2, 1002, 20);
    let answer = run((&[c, b, a], &[]), (&[b_later], &[]));
    assert_eq!(
        lost_of(answer),
        [
            lost(1001, LostHow::Gone, &[1]),
            lost(1002, LostHow::Rewritten, &[2]),
            lost(1003, LostHow::Gone, &[2]),
        ]
    );
}
