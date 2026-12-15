//! Tests of who may decide, read against the records: a record whose name the rule
//! of its book does not admit is not used and is a problem, until a revocation the
//! rule admits withdraws it; the write path accepts only what is admitted; `since`,
//! the times of a member, the kinds a rule does not name, and the book a record is
//! read with (the key `book`, the book its document is in now, `[decide]`).

use std::collections::BTreeSet;

use crate::domain::actor::{Actor, Attribution};
use crate::domain::canon::Canon;
use crate::domain::shelf::artifact::ArtifactReadings;
use crate::domain::shelf::fixtures_tests::{decls, docid, fr, jid, shelf, spaces};
use crate::domain::shelf::schema::{
    BookRuleDecl, BuiltinPresets, DecideDecl, DecideKind, EntryName, GroupDecl, GroupName,
    MemberDecl, RuleDecl, RuleTime, Schema, ShelfDecl,
};

use super::*;

fn member(name: &str, until: Option<i64>) -> MemberDecl {
    MemberDecl {
        name: name.to_owned(),
        from: None,
        until: until.map(RuleTime::from_millis),
    }
}

/// Who may decide: `maintainers` (`ana`, and `cy` until 20) and `others` (`dee`);
/// in the book `finding`, `kinds` (each to `maintainers`), with `since`; the records
/// of no book, `others`.
fn rule(kinds: &[DecideKind], since: Option<i64>) -> DecideDecl {
    let maintainers = vec!["maintainers".to_owned()];
    DecideDecl {
        groups: vec![
            GroupDecl {
                name: "maintainers".to_owned(),
                members: vec![member("ana", None), member("cy", Some(20))],
            },
            GroupDecl {
                name: "others".to_owned(),
                members: vec![member("dee", None)],
            },
        ],
        shelf: Some(RuleDecl {
            default: Some(vec!["others".to_owned()]),
            ..RuleDecl::default()
        }),
        books: vec![BookRuleDecl {
            book: "finding".to_owned(),
            rule: RuleDecl {
                kinds: kinds.iter().map(|k| (*k, maintainers.clone())).collect(),
                default: None,
                since: since.map(RuleTime::from_millis),
                approvals: None,
            },
        }],
    }
}

/// The findings `FR-1` and `FR-2`, under `decide`.
fn ruled(decide: DecideDecl) -> Shelf {
    let mut decl = ShelfDecl::of_books(decls());
    decl.decide = decide;
    let schema = Schema::declared(
        decl,
        &BuiltinPresets::new(),
        &spaces(),
        &Default::default(),
        &Default::default(),
    )
    .unwrap();
    Shelf::build_listed(
        &schema,
        vec![fr(1, &[]), fr(2, &[])],
        &ArtifactReadings::new(),
    )
}

fn approve_by(shelf: &Shelf, subject: u128, judgement: u128, by: &str, at: i64) -> Record {
    let frame = frame_approve(
        shelf,
        &Ledger::build(Vec::new(), &Admit::of(shelf)),
        docid(subject),
    )
    .unwrap();
    Record::Decision(
        Decision::approve(
            jid(judgement),
            frame,
            None,
            None,
            Attribution::one(Actor::new(by).unwrap()),
            JudgedAt::new(at),
            None,
        )
        .unwrap(),
    )
}

fn deny_by(shelf: &Shelf, subject: u128, judgement: u128, by: &str, at: i64) -> Record {
    Record::Decision(
        Decision::deny(
            jid(judgement),
            frame_present(shelf, docid(subject)).unwrap(),
            Attribution::one(Actor::new(by).unwrap()),
            JudgedAt::new(at),
            None,
        )
        .unwrap(),
    )
}

fn revoke_by(judgement: u128, targets: &[u128], by: &str, at: i64) -> Record {
    let targets: BTreeSet<JudgementId> = targets.iter().map(|n| jid(*n)).collect();
    Record::Revocation(Revocation::new(
        jid(judgement),
        NonEmptySet::from_set(targets).unwrap(),
        Attribution::one(Actor::new(by).unwrap()),
        JudgedAt::new(at),
        NonBlank::new("not admitted").unwrap(),
    ))
}

#[test]
fn an_amendment_not_named_by_a_rule_takes_the_groups_of_approve_then_the_default() {
    // `[decide]` names `approve` for `maintainers` (`ana`), and `others` (`dee`) for
    // the kinds it does not name; an amendment is read with `[decide]`.
    let mut decide = rule(&[DecideKind::Approve], None);
    decide.shelf = Some(RuleDecl {
        kinds: vec![(DecideKind::Approve, vec!["maintainers".to_owned()])],
        default: Some(vec!["others".to_owned()]),
        ..RuleDecl::default()
    });
    let shelf = ruled(decide);
    let ledger = Ledger::build(
        vec![approve_by(&shelf, 1, 1001, "ana", 10)],
        &Admit::of(&shelf),
    );
    let amendment = |by: &str| {
        let frame = frame_amend(&shelf, &ledger, NonEmptySet::new(docid(1), [])).unwrap();
        Record::Amendment(Amendment::new(
            jid(2001),
            frame,
            Attribution::one(Actor::new(by).unwrap()),
            JudgedAt::new(20),
            NonBlank::new("the rule changed").unwrap(),
        ))
    };
    assert!(ledger.accept(amendment("ana")).is_ok());
    let refused = ledger.accept(amendment("dee")).unwrap_err();
    assert_eq!(refused.kind, DecideKind::Amend);
    assert_eq!(refused.book, RecordBook::Shelf);

    // Named, `amend` takes its own groups.
    let mut decide = rule(&[DecideKind::Approve], None);
    decide.shelf = Some(RuleDecl {
        kinds: vec![
            (DecideKind::Approve, vec!["maintainers".to_owned()]),
            (DecideKind::Amend, vec!["others".to_owned()]),
        ],
        ..RuleDecl::default()
    });
    let shelf = ruled(decide);
    let ledger = Ledger::build(
        vec![approve_by(&shelf, 1, 1001, "ana", 10)],
        &Admit::of(&shelf),
    );
    let frame = frame_amend(&shelf, &ledger, NonEmptySet::new(docid(1), [])).unwrap();
    let by_dee = Record::Amendment(Amendment::new(
        jid(2001),
        frame,
        Attribution::one(Actor::new("dee").unwrap()),
        JudgedAt::new(20),
        NonBlank::new("the rule changed").unwrap(),
    ));
    assert!(ledger.accept(by_dee).is_ok());
}

/// The record with its key `book` taken out, or set to `book`.
fn with_book(record: &Record, book: Option<&str>) -> Record {
    let Canon::Map(mut map) = record.to_canon() else {
        panic!("a record is a map");
    };
    match book {
        None => map.remove("book"),
        Some(book) => map.insert("book".to_owned(), Canon::str(book)),
    };
    Record::from_canon(&Canon::Map(map)).unwrap()
}

fn not_admitted(problems: &[LedgerProblem]) -> Vec<(JudgementId, Option<JudgementId>)> {
    problems
        .iter()
        .filter_map(|p| match p {
            LedgerProblem::NotAdmitted(not) => Some((not.record, not.target)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_project_that_declares_no_rule_admits_every_name() {
    let shelf = shelf(vec![fr(1, &[])]);
    let record = approve_by(&shelf, 1, 1001, "bo", 10);
    let ledger = Ledger::build(vec![record.clone()], &Admit::of(&shelf));
    assert!(ledger.problems().is_empty());
    assert!(matches!(
        ledger.status_of(docid(1)),
        DeclaredStatus::Approved(_)
    ));
    assert!(ledger.accept(record).is_ok());
}

#[test]
fn a_record_the_rule_does_not_admit_is_not_used_and_is_a_problem_of_the_ledger() {
    let shelf = ruled(rule(&[DecideKind::Approve], None));
    let by_bo = approve_by(&shelf, 1, 1001, "bo", 10);
    let ledger = Ledger::build(vec![by_bo.clone()], &Admit::of(&shelf));
    assert_eq!(ledger.status_of(docid(1)), DeclaredStatus::Pending);
    assert!(ledger.decisions().next().is_none());
    let [LedgerProblem::NotAdmitted(not)] = ledger.problems() else {
        panic!("one problem: {:?}", ledger.problems());
    };
    assert_eq!(not.record, jid(1001));
    assert_eq!(not.kind, DecideKind::Approve);
    assert_eq!(
        not.book,
        RecordBook::Named(BookName::new("finding").unwrap())
    );
    assert_eq!(
        not.groups,
        NonEmptySet::new(GroupName::new("maintainers").unwrap(), [])
    );
    assert!(not.to_string().contains("`bo` may not approve"), "{not}");

    let by_ana = approve_by(&shelf, 1, 1002, "ana", 10);
    let ledger = Ledger::build(vec![by_bo, by_ana], &Admit::of(&shelf));
    assert!(matches!(
        ledger.status_of(docid(1)),
        DeclaredStatus::Approved(approval) if approval.judgement() == jid(1002)
    ));
}

#[test]
fn who_ran_the_command_is_not_read_by_who_may_decide() {
    // `ana` may approve and `bo` may not. A record by `ana` that `bo` ran is admitted,
    // and one by `bo` that `ana` ran is not: only the name that answers for a record
    // is read.
    let shelf = ruled(rule(&[DecideKind::Approve], None));
    let ran_by = |record: Record, name: &str| {
        let Canon::Map(mut map) = record.to_canon() else {
            panic!("a record is a map");
        };
        map.insert("ran_by".to_owned(), Canon::str(name));
        Record::from_canon(&Canon::Map(map)).unwrap()
    };
    let ana_run_by_bo = ran_by(approve_by(&shelf, 1, 1001, "ana", 10), "bo");
    let bo_run_by_ana = ran_by(approve_by(&shelf, 2, 1002, "bo", 10), "ana");

    let ledger = Ledger::build(
        vec![ana_run_by_bo.clone(), bo_run_by_ana.clone()],
        &Admit::of(&shelf),
    );
    assert_eq!(not_admitted(ledger.problems()), vec![(jid(1002), None)]);
    let base = Ledger::build(Vec::new(), &Admit::of(&shelf));
    assert!(base.accept(ana_run_by_bo).is_ok());
    assert!(base.accept(bo_run_by_ana).is_err());
}

#[test]
fn a_record_is_accepted_for_writing_only_when_the_rule_admits_it() {
    let shelf = ruled(rule(&[DecideKind::Approve], None));
    let ledger = Ledger::build(Vec::new(), &Admit::of(&shelf));
    let refused = ledger
        .accept(approve_by(&shelf, 1, 1001, "bo", 10))
        .unwrap_err();
    assert_eq!((refused.record, refused.target), (jid(1001), None));
    let admitted = ledger
        .accept(approve_by(&shelf, 1, 1002, "ana", 10))
        .unwrap();
    assert_eq!(admitted.record().id(), jid(1002));
}

#[test]
fn a_record_not_admitted_is_withdrawn_by_a_name_admitted_to_revoke_and_by_no_other() {
    let shelf = ruled(rule(&[DecideKind::Approve, DecideKind::Revoke], None));
    let admit = Admit::of(&shelf);
    let by_bo = approve_by(&shelf, 1, 1001, "bo", 10);
    let base = Ledger::build(vec![by_bo.clone()], &admit);
    assert_eq!(base.check_withdraw(jid(1001)), Ok(()));

    // bo may not revoke in the book: the revocation withdraws nothing, and is refused.
    let refused = revoke_by(2001, &[1001], "bo", 20);
    let not = base.accept(refused.clone()).unwrap_err();
    assert_eq!((not.record, not.target), (jid(2001), Some(jid(1001))));
    let ledger = Ledger::build(vec![by_bo.clone(), refused], &admit);
    assert_eq!(
        not_admitted(ledger.problems()),
        [(jid(2001), Some(jid(1001))), (jid(1001), None)]
    );

    // ana may: the problem is gone.
    let withdrawn = revoke_by(2002, &[1001], "ana", 20);
    assert!(base.accept(withdrawn.clone()).is_ok());
    let ledger = Ledger::build(vec![by_bo.clone(), withdrawn.clone()], &admit);
    assert!(ledger.problems().is_empty(), "{:?}", ledger.problems());
    assert_eq!(ledger.status_of(docid(1)), DeclaredStatus::Pending);

    // bo's refused revocation, written by hand beside it, is put right with the
    // record: a revocation is never withdrawn, so it would otherwise fail check for
    // ever.
    let refused = revoke_by(2001, &[1001], "bo", 20);
    let ledger = Ledger::build(vec![by_bo, refused, withdrawn], &admit);
    assert!(ledger.problems().is_empty(), "{:?}", ledger.problems());
}

#[test]
fn a_kind_the_rule_neither_names_nor_defaults_is_open() {
    let shelf = ruled(rule(&[DecideKind::Approve], None));
    let ledger = Ledger::build(vec![deny_by(&shelf, 1, 1001, "bo", 10)], &Admit::of(&shelf));
    assert!(ledger.problems().is_empty());
    assert!(matches!(
        ledger.status_of(docid(1)),
        DeclaredStatus::Against {
            status: NotStanding::Denied,
            ..
        }
    ));
}

#[test]
fn a_record_made_before_since_is_unruled() {
    let shelf = ruled(rule(&[DecideKind::Approve], Some(100)));
    let admit = Admit::of(&shelf);
    let before = Ledger::build(vec![approve_by(&shelf, 1, 1001, "bo", 99)], &admit);
    assert!(before.problems().is_empty());
    let from = Ledger::build(vec![approve_by(&shelf, 1, 1001, "bo", 100)], &admit);
    assert_eq!(not_admitted(from.problems()), [(jid(1001), None)]);
}

#[test]
fn a_member_is_in_the_group_only_for_the_records_made_in_its_time() {
    let shelf = ruled(rule(&[DecideKind::Approve], None));
    let admit = Admit::of(&shelf);
    let early = Ledger::build(vec![approve_by(&shelf, 1, 1001, "cy", 19)], &admit);
    assert!(early.problems().is_empty());
    let late = Ledger::build(vec![approve_by(&shelf, 1, 1001, "cy", 20)], &admit);
    assert_eq!(not_admitted(late.problems()), [(jid(1001), None)]);
}

#[test]
fn a_record_is_read_with_the_book_it_names_else_the_one_its_document_is_in_else_decide() {
    let shelf = ruled(rule(&[DecideKind::Approve], None));
    let admit = Admit::of(&shelf);
    let by_ana = approve_by(&shelf, 1, 1001, "ana", 10);
    let Record::Decision(decision) = &by_ana else {
        panic!("a decision");
    };
    assert_eq!(decision.book().map(BookName::as_str), Some("finding"));

    // Naming no book (as a record made before records named one), it is read with
    // the book its document is in now.
    let unnamed = with_book(&by_ana, None);
    assert_eq!(
        admit.book_of(&unnamed),
        RecordBook::Now(BookName::new("finding").unwrap())
    );
    assert!(Ledger::build(vec![unnamed], &admit).problems().is_empty());

    // Naming a book not declared now, it is read with `[decide]`, where only `dee` may.
    let elsewhere = with_book(&by_ana, Some("gone"));
    assert_eq!(admit.book_of(&elsewhere), RecordBook::Shelf);
    let ledger = Ledger::build(vec![elsewhere], &admit);
    let [LedgerProblem::NotAdmitted(not)] = ledger.problems() else {
        panic!("one problem: {:?}", ledger.problems());
    };
    assert_eq!(not.book, RecordBook::Shelf);
}

/// A record that names no book is read with `[decide]` while the only file that may
/// hold its document is one whose identity cannot be told (one whose `id:` is broken,
/// a file left in a merge conflict whose sides show no identity that can be read): the
/// document is in no book the shelf knows.
#[test]
fn a_record_naming_no_book_is_read_with_decide_when_only_a_file_without_an_identity_may_hold_its_document()
 {
    use crate::domain::shelf::build::{DocReading, RawProblem, ReadId};

    let shelf = ruled(rule(&[DecideKind::Approve], None));
    let unnamed = with_book(&approve_by(&shelf, 1, 1001, "ana", 10), None);
    assert_eq!(
        Admit::of(&shelf).book_of(&unnamed),
        RecordBook::Now(BookName::new("finding").unwrap())
    );

    let mut decl = ShelfDecl::of_books(decls());
    decl.decide = rule(&[DecideKind::Approve], None);
    let schema = Schema::declared(
        decl,
        &BuiltinPresets::new(),
        &spaces(),
        &Default::default(),
        &Default::default(),
    )
    .unwrap();
    let unreadable = Shelf::build_listed(
        &schema,
        vec![DocReading::Unparsed {
            origin: "findings/fr-1.md".parse().unwrap(),
            id: ReadId::Unreadable,
            why: RawProblem::ConflictMarkers,
        }],
        &ArtifactReadings::new(),
    );
    assert_eq!(Admit::of(&unreadable).book_of(&unnamed), RecordBook::Shelf);
}

/// A record that names no book is read with the book of the file a side of a merge
/// conflict shows its document in, when no file carries it.
#[test]
fn a_record_naming_no_book_is_read_with_the_book_of_the_file_whose_side_shows_its_document() {
    use crate::domain::shelf::build::{DocReading, RawProblem, ReadId};

    let shelf = ruled(rule(&[DecideKind::Approve], None));
    let unnamed = with_book(&approve_by(&shelf, 1, 1001, "ana", 10), None);
    let mut decl = ShelfDecl::of_books(decls());
    decl.decide = rule(&[DecideKind::Approve], None);
    let schema = Schema::declared(
        decl,
        &BuiltinPresets::new(),
        &spaces(),
        &Default::default(),
        &Default::default(),
    )
    .unwrap();
    let conflicted = Shelf::build_listed(
        &schema,
        vec![DocReading::Unparsed {
            origin: "findings/fr-1.md".parse().unwrap(),
            id: ReadId::of_sides([docid(1), docid(2)]),
            why: RawProblem::ConflictMarkers,
        }],
        &ArtifactReadings::new(),
    );
    assert_eq!(
        Admit::of(&conflicted).book_of(&unnamed),
        RecordBook::Now(BookName::new("finding").unwrap())
    );
}

#[test]
fn a_record_that_names_no_book_keeps_its_form_and_one_that_names_one_reads_back() {
    let shelf = ruled(rule(&[DecideKind::Approve], None));
    let by_ana = approve_by(&shelf, 1, 1001, "ana", 10);
    // In a project that declares a rule, a decision made now names its book.
    let Canon::Map(named) = by_ana.to_canon() else {
        panic!("a map");
    };
    assert!(named.contains_key("book"));
    let unnamed = with_book(&by_ana, None);
    let Canon::Map(map) = unnamed.to_canon() else {
        panic!("a map");
    };
    assert!(!map.contains_key("book"));
    assert_eq!(Record::from_canon(&by_ana.to_canon()).unwrap(), by_ana);
    assert_ne!(unnamed.hash(), by_ana.hash());
}

/// An exemption, as a release before 0.6.0 wrote one, of `FR-1` from the link `link`
/// of the book `book`, by `by`.
fn exempt_by(judgement: u128, book: &str, link: &str, by: &str) -> Record {
    Record::Exempt(Exempt::new(
        jid(judgement),
        ExemptOf::new(
            docid(1),
            BookName::new(book).unwrap(),
            EntryName::new(link).unwrap(),
        ),
        Attribution::one(Actor::new(by).unwrap()),
        JudgedAt::new(10),
        NonBlank::new("kept on purpose").unwrap(),
    ))
}

#[test]
fn an_exemption_record_is_admitted_as_before_by_the_book_of_its_link_or_else_by_decide() {
    // `finding` limits exempt to `maintainers` (`ana`); `spec` is declared with no
    // rule; `gone` is not declared, and `[decide]` lets only `others` (`dee`) write.
    let shelf = ruled(rule(&[DecideKind::Exempt], None));
    let admit = Admit::of(&shelf);
    let only_problem = |ledger: &Ledger| -> NotAdmitted {
        let [LedgerProblem::NotAdmitted(not)] = ledger.problems() else {
            panic!("one problem: {:?}", ledger.problems());
        };
        not.clone()
    };

    // (a) A name outside the group the rule of the book of its link names.
    let by_eve = Ledger::build(vec![exempt_by(2001, "finding", "base", "eve")], &admit);
    let not = only_problem(&by_eve);
    assert_eq!(not.record, jid(2001));
    assert_eq!(not.kind, DecideKind::Exempt);
    assert_eq!(
        not.book,
        RecordBook::Named(BookName::new("finding").unwrap())
    );
    assert_eq!(by_eve.exemption_records(), 0);

    // (b) A name in it.
    let ana = exempt_by(2002, "finding", "base", "ana");
    assert_eq!(
        admit.book_of(&ana),
        RecordBook::Named(BookName::new("finding").unwrap())
    );
    let by_ana = Ledger::build(vec![ana], &admit);
    assert!(by_ana.problems().is_empty(), "{:?}", by_ana.problems());
    assert_eq!(by_ana.exemption_records(), 1);

    // (c) The book of its link is not declared now: read with `[decide]`.
    let elsewhere = Ledger::build(vec![exempt_by(2003, "gone", "grounds", "eve")], &admit);
    let not = only_problem(&elsewhere);
    assert_eq!(not.record, jid(2003));
    assert_eq!(not.book, RecordBook::Shelf);

    // (d) The book of its link is declared with no rule: unruled, any name may.
    let unruled = exempt_by(2004, "spec", "grounds", "eve");
    assert_eq!(
        admit.book_of(&unruled),
        RecordBook::Named(BookName::new("spec").unwrap())
    );
    let ledger = Ledger::build(vec![unruled], &admit);
    assert!(ledger.problems().is_empty(), "{:?}", ledger.problems());
    assert_eq!(ledger.exemption_records(), 1);
}
