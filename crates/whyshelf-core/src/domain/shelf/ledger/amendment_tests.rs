//! Tests of a declaration of an amendment: the documents it may name (`frame_amend`),
//! its canonical form and that of the key `amendment` of a decision, and the decision
//! that stood just before it (`Ledger::standing`).

use crate::domain::canon::Canon;
use crate::domain::shelf::fixtures_tests::{approve, by, deny, docid, fr, jid, ledger, shelf};

use super::*;

/// An amendment of `docs`, with the identity `judgement`, made at `at` on `ledger`.
fn amend(shelf: &Shelf, ledger: &Ledger, docs: &[u128], judgement: u128, at: i64) -> Amendment {
    let ids = NonEmptySet::from_set(docs.iter().map(|n| docid(*n)).collect()).unwrap();
    let frame = frame_amend(shelf, ledger, ids).unwrap();
    Amendment::new(
        jid(judgement),
        frame,
        by(),
        JudgedAt::new(at),
        NonBlank::new("the wording of the rule changed").unwrap(),
    )
}

fn ids(docs: &[u128]) -> NonEmptySet<DocId> {
    NonEmptySet::from_set(docs.iter().map(|n| docid(*n)).collect()).unwrap()
}

/// The map of a record's canonical form.
fn map_of(record: &Record) -> BTreeMap<String, Canon> {
    let Canon::Map(map) = record.to_canon() else {
        panic!("a record is a map");
    };
    map
}

#[test]
fn an_amendment_names_only_documents_that_are_valid_and_approved() {
    // FR-1 approved, FR-2 pending, FR-3 denied.
    let s = shelf(vec![fr(1, &[]), fr(2, &[]), fr(3, &[])]);
    let first = approve(&s, &ledger(vec![]), 1, 1001, 10, None);
    let l = ledger(vec![first, deny(&s, 3, 1003, 10)]);

    assert!(frame_amend(&s, &l, ids(&[1])).is_ok());
    assert_eq!(
        frame_amend(&s, &l, ids(&[1, 2])),
        Err(AmendRefusal::NotApproved {
            doc: docid(2),
            declared: DeclaredStatus::Pending,
        })
    );
    assert!(matches!(
        frame_amend(&s, &l, ids(&[1, 3])),
        Err(AmendRefusal::NotApproved {
            doc,
            declared: DeclaredStatus::Against { .. },
        }) if doc == docid(3)
    ));

    // FR-1 is gone from the shelf now: the first refusal, in the order of the ids, is
    // that it is not valid, before FR-2 is pending.
    let after = shelf(vec![fr(2, &[]), fr(3, &[])]);
    assert_eq!(
        frame_amend(&after, &l, ids(&[1, 2])),
        Err(AmendRefusal::NotValid { doc: docid(1) })
    );
}

#[test]
fn an_amendment_and_a_decision_within_it_read_back_as_written() {
    let s = shelf(vec![fr(1, &[])]);
    let first = approve(&s, &ledger(vec![]), 1, 1001, 10, None);
    let l = ledger(vec![first]);
    let amendment = Record::Amendment(amend(&s, &l, &[1], 2001, 20));
    assert_eq!(Record::from_canon(&amendment.to_canon()), Ok(amendment));

    let frame = frame_approve(&s, &l, docid(1)).unwrap();
    let within = Record::Decision(
        Decision::approve(
            jid(1002),
            frame,
            None,
            Some(jid(2001)),
            by(),
            JudgedAt::new(30),
            None,
        )
        .unwrap(),
    );
    assert_eq!(
        map_of(&within).get("amendment"),
        Some(&Canon::str(jid(2001).to_string()))
    );
    assert_eq!(Record::from_canon(&within.to_canon()), Ok(within.clone()));
    let Record::Decision(decision) = &within else {
        panic!("a decision");
    };
    assert_eq!(decision.amendment(), Some(jid(2001)));

    let retire = Record::Decision(
        Decision::retire(
            jid(1003),
            frame_retire(&s, docid(1)),
            Some(jid(2001)),
            by(),
            JudgedAt::new(40),
            None,
        )
        .unwrap(),
    );
    assert_eq!(Record::from_canon(&retire.to_canon()), Ok(retire));

    // A decision made within none writes no key, so its form is as before.
    let Record::Decision(made) = approve(&s, &l, 1, 1004, 50, None) else {
        panic!("a decision");
    };
    assert_eq!(made.amendment(), None);
    assert!(!map_of(&Record::Decision(made)).contains_key("amendment"));
}

#[test]
fn a_denial_that_names_an_amendment_is_no_record() {
    let s = shelf(vec![fr(1, &[])]);
    let mut map = map_of(&deny(&s, 1, 1001, 10));
    map.insert("amendment".to_owned(), Canon::str(jid(2001).to_string()));
    match Record::from_canon(&Canon::Map(map)) {
        Err(RecordForm::Broken(RecordProblem::KeyNotAllowed { key, .. })) => {
            assert_eq!(key, "amendment");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_amendment_needs_a_reason_and_one_or_more_documents_none_twice() {
    let s = shelf(vec![fr(1, &[])]);
    let l = ledger(vec![approve(&s, &ledger(vec![]), 1, 1001, 10, None)]);
    let record = Record::Amendment(amend(&s, &l, &[1], 2001, 20));

    let mut no_reason = map_of(&record);
    no_reason.remove("reason");
    assert_eq!(
        Record::from_canon(&Canon::Map(no_reason)),
        Err(RecordForm::Broken(RecordProblem::MissingKey {
            key: "reason".to_owned()
        }))
    );

    let mut no_docs = map_of(&record);
    no_docs.insert("docs".to_owned(), Canon::List(Vec::new()));
    assert_eq!(
        Record::from_canon(&Canon::Map(no_docs)),
        Err(RecordForm::Broken(RecordProblem::EmptyDocs))
    );

    let twice = Canon::List(vec![
        Canon::str(docid(1).to_string()),
        Canon::str(docid(1).to_string()),
    ]);
    let mut repeated = map_of(&record);
    repeated.insert("docs".to_owned(), twice);
    assert_eq!(
        Record::from_canon(&Canon::Map(repeated)),
        Err(RecordForm::Broken(RecordProblem::DocsRepeated))
    );
}

#[test]
fn the_decision_that_stood_just_before_an_amendment_is_chosen_by_its_order() {
    let s = shelf(vec![fr(1, &[])]);
    let first = approve(&s, &ledger(vec![]), 1, 1001, 10, None);
    let before = ledger(vec![first.clone()]);
    let amendment = amend(&s, &before, &[1], 2001, 20);
    let again = approve(&s, &before, 1, 1003, 30, None);
    let l = ledger(vec![first, Record::Amendment(amendment.clone()), again]);

    let stood = l.standing(docid(1), Before::Record(amendment.order()));
    assert_eq!(stood.map(Decision::id), Some(jid(1001)));
    assert_eq!(
        l.standing(docid(1), Before::Now).map(Decision::id),
        Some(jid(1003))
    );
    assert_eq!(
        l.standing_decision(docid(1)).map(Decision::id),
        Some(jid(1003))
    );
    assert_eq!(l.amendment(jid(2001)), Some(&amendment));
    assert_eq!(l.amendments().count(), 1);

    // A revocation withdraws it, as any declaration.
    assert_eq!(l.check_withdraw(jid(2001)), Ok(()));
    let revocation = Record::Revocation(Revocation::new(
        jid(3001),
        NonEmptySet::new(jid(2001), []),
        by(),
        JudgedAt::new(40),
        NonBlank::new("declared by mistake").unwrap(),
    ));
    let withdrawn = ledger(vec![Record::Amendment(amendment), revocation]);
    assert_eq!(withdrawn.amendment(jid(2001)), None);
    assert_eq!(withdrawn.amendments().count(), 0);
    assert!(withdrawn.problems().is_empty());
}
