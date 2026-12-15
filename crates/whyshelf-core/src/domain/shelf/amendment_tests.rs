//! Tests of what an amendment comes to now ([`Amended`]): its members and their roles,
//! how each was judged within it, what the text approved came to since ([`Since`]),
//! whether a document may be judged within it ([`Membership`]) and its [`Progress`].

use crate::domain::nonempty::{NonBlank, NonEmptySet};

use super::amendment::{Amended, Judged, Membership, Progress, Role, Since, Verdict};
use super::build::Shelf;
use super::fixtures_tests::{approve, by, deny, docid, fr, fr_titled, jid, ledger, reading, shelf};
use super::ledger::{
    Amendment, Decision, JudgedAt, Record, frame_amend, frame_approve, frame_present, frame_retire,
};

/// The approvals of `subjects`, in order (upstream first), at time 10, with judgement
/// ids `1000 + subject`.
fn approvals(shelf: &Shelf, subjects: &[u128]) -> Vec<Record> {
    let mut records = Vec::new();
    for subject in subjects {
        let so_far = ledger(records.clone());
        records.push(approve(shelf, &so_far, *subject, 1000 + subject, 10, None));
    }
    records
}

/// An amendment of `docs`, with the identity `judgement`, made at `at` on `records`.
fn amend(shelf: &Shelf, records: &[Record], docs: &[u128], judgement: u128, at: i64) -> Amendment {
    let ids = NonEmptySet::from_set(docs.iter().map(|n| docid(*n)).collect()).unwrap();
    let frame = frame_amend(shelf, &ledger(records.to_vec()), ids).unwrap();
    Amendment::new(
        jid(judgement),
        frame,
        by(),
        JudgedAt::new(at),
        NonBlank::new("the wording of the rule changed").unwrap(),
    )
}

/// An approval of `subject` within the amendment `amendment`, on the frame `records`
/// give.
fn approve_within(
    shelf: &Shelf,
    records: &[Record],
    subject: u128,
    (judgement, at): (u128, i64),
    amendment: u128,
) -> Record {
    let frame = frame_approve(shelf, &ledger(records.to_vec()), docid(subject)).unwrap();
    Record::Decision(
        Decision::approve(
            jid(judgement),
            frame,
            None,
            Some(jid(amendment)),
            by(),
            JudgedAt::new(at),
            None,
        )
        .unwrap(),
    )
}

/// A deprecation of `subject` within the amendment `amendment`.
fn deprecate_within(
    shelf: &Shelf,
    subject: u128,
    (judgement, at): (u128, i64),
    amendment: u128,
) -> Record {
    let frame = frame_present(shelf, docid(subject)).unwrap();
    Record::Decision(
        Decision::deprecate(
            jid(judgement),
            frame,
            Some(jid(amendment)),
            by(),
            JudgedAt::new(at),
            None,
        )
        .unwrap(),
    )
}

/// The decision a record is.
fn decision(record: Record) -> Decision {
    match record {
        Record::Decision(decision) => decision,
        other => panic!("a decision, got {other:?}"),
    }
}

/// How the member `n` was judged, with its role.
fn of(amended: &Amended, n: u128) -> (Role, Judged) {
    let member = amended
        .members()
        .iter()
        .find(|member| member.id == docid(n))
        .unwrap_or_else(|| panic!("FR-{n} is a member"));
    (member.role, member.judged)
}

/// FR-1, FR-2 on it, FR-3 on FR-2, and FR-4 on nothing.
fn four() -> Shelf {
    shelf(vec![
        fr(1, &[]),
        fr(2, &["FR-1"]),
        fr(3, &["FR-2"]),
        fr(4, &[]),
    ])
}

#[test]
fn the_members_are_the_named_and_what_depends_on_them_upstream_first_each_open() {
    let s = four();
    let mut records = approvals(&s, &[1, 2, 3, 4]);
    let amendment = amend(&s, &records, &[1], 2001, 20);
    records.push(Record::Amendment(amendment.clone()));
    let amended = Amended::of(&s, &ledger(records), &amendment);

    assert_eq!(amended.amendment(), &amendment);
    let members: Vec<_> = amended
        .members()
        .iter()
        .map(|member| (member.id, member.role, member.judged))
        .collect();
    assert_eq!(
        members,
        vec![
            (docid(1), Role::Named, Judged::Open),
            (docid(2), Role::Below, Judged::Open),
            (docid(3), Role::Below, Judged::Open),
        ]
    );
    assert_eq!(amended.untold(), None);
    assert_eq!(amended.progress(), Progress::Open { count: 3 });
    assert!(matches!(
        amended.member(docid(2)),
        Membership::Member(member) if member.id == docid(2)
    ));
    assert_eq!(amended.member(docid(4)), Membership::Outside);
}

#[test]
fn a_member_is_within_only_while_the_decision_that_stands_names_the_amendment() {
    let s = four();
    let mut records = approvals(&s, &[1, 2, 3, 4]);
    let amendment = amend(&s, &records, &[1], 2001, 20);
    records.push(Record::Amendment(amendment.clone()));

    // FR-1 edited; FR-5 new below it, never decided before.
    let edited = shelf(vec![
        fr_titled(1, "a new wording", &[]),
        fr(2, &["FR-1"]),
        fr(3, &["FR-2"]),
        fr(4, &[]),
        fr(5, &["FR-1"]),
    ]);
    let one = approve_within(&edited, &records, 1, (3001, 30), 2001);
    records.push(one);
    let two = approve_within(&edited, &records, 2, (3002, 31), 2001);
    records.push(two);
    // Approved again without the key, as `--stale` would: fresh, and open.
    let three = approve(&edited, &ledger(records.clone()), 3, 3003, 32, None);
    records.push(three);
    let five = approve_within(&edited, &records, 5, (3005, 33), 2001);
    records.push(five);
    let amended = Amended::of(&edited, &ledger(records), &amendment);

    assert_eq!(amended.members()[0].id, docid(1));
    let within = |decision: u128, since: Since| Judged::Within {
        decision: jid(decision),
        verdict: Verdict::Approved(since),
    };
    assert_eq!(of(&amended, 1), (Role::Named, within(3001, Since::Edited)));
    assert_eq!(of(&amended, 2), (Role::Below, within(3002, Since::Same)));
    assert_eq!(of(&amended, 3), (Role::Below, Judged::Open));
    assert_eq!(
        of(&amended, 5),
        (Role::Below, within(3005, Since::NoneBefore))
    );
    assert_eq!(amended.progress(), Progress::Open { count: 1 });
}

#[test]
fn a_deprecation_within_a_member_unlinked_since_and_a_walk_that_cannot_follow_all() {
    let s = four();
    let mut records = approvals(&s, &[1, 2, 3, 4]);
    let amendment = amend(&s, &records, &[1], 2001, 20);
    records.push(Record::Amendment(amendment.clone()));
    // FR-3 first: an approval on a deprecated upstream is refused by its frame.
    let three = approve_within(&s, &records, 3, (3003, 30), 2001);
    records.push(three);
    records.push(deprecate_within(&s, 2, (3002, 31), 2001));

    let amended = Amended::of(&s, &ledger(records.clone()), &amendment);
    assert_eq!(
        of(&amended, 2),
        (
            Role::Below,
            Judged::Within {
                decision: jid(3002),
                verdict: Verdict::Deprecated,
            }
        )
    );
    assert_eq!(amended.progress(), Progress::Open { count: 1 });

    // FR-3 no longer stands on FR-2: it is left, judged as it was, and outside.
    let unlinked = shelf(vec![fr(1, &[]), fr(2, &["FR-1"]), fr(3, &[]), fr(4, &[])]);
    let amended = Amended::of(&unlinked, &ledger(records.clone()), &amendment);
    assert_eq!(
        of(&amended, 3),
        (
            Role::Left,
            Judged::Within {
                decision: jid(3003),
                verdict: Verdict::Approved(Since::Same),
            }
        )
    );
    assert_eq!(amended.member(docid(3)), Membership::Outside);
    assert_eq!(amended.progress(), Progress::Open { count: 1 });

    // A document whose links cannot be read may be below FR-1 unseen.
    let mut readings = vec![fr(1, &[]), fr(2, &["FR-1"]), fr(3, &["FR-2"]), fr(4, &[])];
    readings.push(reading("findings/fr-9.md", 9, "FR-9", &[]));
    let untold = shelf(readings);
    let amended = Amended::of(&untold, &ledger(records), &amendment);
    assert!(amended.untold().is_some());
    assert!(matches!(amended.member(docid(4)), Membership::Untold(_)));
    assert_eq!(amended.progress(), Progress::Untold { open: 1 });
}

#[test]
fn the_text_since_is_compared_with_what_the_decision_before_saw() {
    let s = shelf(vec![fr(1, &[])]);
    let denial = decision(deny(&s, 1, 1001, 10));
    let approval = decision(approve(&s, &ledger(Vec::new()), 1, 1002, 20, None));
    let edited = shelf(vec![fr_titled(1, "a new wording", &[])]);
    let edited_approval = decision(approve(&edited, &ledger(Vec::new()), 1, 1003, 30, None));

    assert_eq!(Since::of(&approval, None), Since::NoneBefore);
    assert_eq!(Since::of(&approval, Some(&denial)), Since::Same);
    assert_eq!(Since::of(&edited_approval, Some(&denial)), Since::Edited);
    assert_eq!(Since::of(&edited_approval, Some(&approval)), Since::Edited);
    // A retirement that saw no valid document has nothing to compare.
    let unseen = Decision::retire(
        jid(1004),
        frame_retire(&s, docid(7)),
        None,
        by(),
        JudgedAt::new(5),
        None,
    )
    .unwrap();
    assert_eq!(Since::of(&approval, Some(&unseen)), Since::NotCompared);
    // A decision that is no approval approved no text.
    assert_eq!(Since::of(&denial, None), Since::NotCompared);
}
