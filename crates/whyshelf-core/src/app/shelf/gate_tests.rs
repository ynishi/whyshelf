//! Tests of the gate on a change as a use case ([`ShelfApp::gate_tree`],
//! [`ShelfApp::gate_change`]), over the in-memory fake: the verdict of each part, how
//! an error of `within` is told (a fault of the change, or the run's), the port of the
//! declarations that fails or is not read, the ties between what is named and the part
//! `within`, the parts of the work tree that both entries share, and the outcome and
//! exit folded from every part. Each report comes from an entry and is read through
//! its accessors alone.

use std::fmt::Debug;

use crate::domain::nonempty::NonEmptyVec;
use crate::domain::shelf::build::{DirAbsent, DocReading};
use crate::domain::shelf::change_gate::{
    CommitDeclaration, CommitName, Declarations, Named, NamedAnswer, NamedFault, NamedFrom,
    Outcome, Part, PartVerdict, SkipWhy,
};
use crate::domain::shelf::lookup::Reference;

use super::error::{ErrorClass, ShelfError};
use super::fake_tests::{FakeBefore, FakeShelf, block_on, fr, sp};
use super::ports::{ShelfPort, ShelfRead};
use super::{
    ChangeAsk, ChangeFault, GateChange, GateExit, GateReport, GitAfter, JudgeRequest, Judgement,
    PartError, PartView, ShelfApp,
};

fn reference(text: &str) -> Reference {
    text.parse().unwrap()
}

fn owned(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

/// The references a caller gives, as the one maker of them reads them.
fn flag(texts: &[&str]) -> NamedFrom {
    NamedFrom::Flag(Named::of_flag(&NonEmptyVec::from_vec(owned(texts)).unwrap()).unwrap())
}

/// The commits `(name, values)` of a change, as an adapter reads them.
fn declared(of: &[(&str, &[&str])]) -> Declarations {
    Declarations::Commits(
        of.iter()
            .map(|(name, values)| CommitDeclaration {
                commit: CommitName::new(*name).unwrap(),
                values: owned(values),
            })
            .collect(),
    )
}

/// The ends the caller names.
fn git() -> ChangeAsk {
    ChangeAsk::Git {
        since: "HEAD~1".to_owned(),
        until: GitAfter::Commit("HEAD".to_owned()),
    }
}

/// A fake whose end before holds `before` and whose end after, the work tree too,
/// holds `after`, every file of it in the form, with no record at either end.
fn change(before: Vec<DocReading>, after: Vec<DocReading>) -> ShelfApp<FakeShelf> {
    let origins: Vec<String> = after
        .iter()
        .map(|reading| reading.origin().as_str().to_owned())
        .collect();
    let ports = FakeShelf::new().with_files(after);
    for origin in &origins {
        ports.put_in_form(origin);
    }
    *ports.before.lock().unwrap() = Some(FakeBefore {
        readings: before,
        ..FakeBefore::default()
    });
    ShelfApp::new(ports)
}

/// A change that edits SP-2, which depends on FR-1.
fn edit_of_sp2() -> ShelfApp<FakeShelf> {
    change(
        vec![fr(1, "slow", &[]), sp(2, "cache", &["FR-1"])],
        vec![fr(1, "slow", &[]), sp(2, "cached", &["FR-1"])],
    )
}

/// A change that edits FR-1, which SP-2 depends on.
fn edit_of_fr1() -> ShelfApp<FakeShelf> {
    change(
        vec![fr(1, "slow", &[]), sp(2, "cache", &["FR-1"])],
        vec![fr(1, "slower", &[]), sp(2, "cache", &["FR-1"])],
    )
}

/// The gate on the change the fake reads, its work tree the same fake.
fn gate(app: &ShelfApp<FakeShelf>, named: NamedFrom) -> GateReport {
    block_on(app.gate_change(app, git(), named))
}

fn approve(text: &str) -> JudgeRequest {
    JudgeRequest {
        judgement: Judgement::Approve {
            until: None,
            reason: None,
            again: false,
            amendment: None,
        },
        reference: reference(text),
        by: Default::default(),
    }
}

/// The report a part answered with.
fn answered<'a, R: Debug>(view: PartView<'a, R>) -> &'a R {
    match view {
        PartView::Answered(report) => report,
        other => panic!("the part answered: {other:?}"),
    }
}

/// Why a part could not answer.
fn error_of<'a, R: Debug>(view: PartView<'a, R>) -> &'a PartError {
    match view {
        PartView::Error(error) => error,
        other => panic!("the part could not answer: {other:?}"),
    }
}

#[test]
fn every_part_passes_on_a_change_that_stays_inside_what_it_names() {
    let report = gate(&edit_of_sp2(), flag(&["FR-1"]));
    for part in Part::ALL {
        assert_eq!(report.verdict(*part), PartVerdict::Passes, "{part:?}");
    }
    assert_eq!(report.outcome(), Outcome::Passes);
    assert_eq!(report.exit(), GateExit::Passes);
}

#[test]
fn the_part_check_fails_when_the_check_is_not_clean() {
    let app = edit_of_sp2();
    app.ports().set_dir_absent("specs", DirAbsent::Missing);
    let report = gate(&app, flag(&["FR-1"]));
    assert!(!answered(report.check()).is_clean());
    assert_eq!(report.verdict(Part::Check), PartVerdict::Fails);
}

#[test]
fn the_part_form_fails_when_a_file_is_not_in_the_form() {
    let ports = FakeShelf::new().with_files(vec![fr(1, "slow", &[])]);
    *ports.before.lock().unwrap() = Some(FakeBefore {
        readings: vec![fr(1, "slow", &[])],
        ..FakeBefore::default()
    });
    let report = gate(&ShelfApp::new(ports), NamedFrom::Trailers);
    assert!(!answered(report.form()).all_in_form());
    assert_eq!(report.verdict(Part::Form), PartVerdict::Fails);
}

#[test]
fn the_part_approvals_fails_when_an_approval_no_longer_holds() {
    let mut app = change(vec![fr(1, "slow", &[])], vec![fr(1, "slow", &[])]);
    block_on(app.judge_all(NonEmptyVec::new(approve("FR-1"), Vec::new()))).unwrap();
    app.ports().edit(fr(1, "slower", &[]), 1);
    let report = gate(&app, NamedFrom::Trailers);
    assert!(!answered(report.approvals()).gate().passes());
    assert_eq!(report.verdict(Part::Approvals), PartVerdict::Fails);
}

#[test]
fn the_part_ledger_fails_when_a_record_before_is_gone_after() {
    let mut app = change(vec![fr(1, "slow", &[])], vec![fr(1, "slow", &[])]);
    block_on(app.judge_all(NonEmptyVec::new(approve("FR-1"), Vec::new()))).unwrap();
    let records = app.ports().records();
    *app.ports().before.lock().unwrap() = Some(FakeBefore {
        readings: vec![fr(1, "slow", &[])],
        records,
        ..FakeBefore::default()
    });
    app.ports().records.lock().unwrap().clear();
    let report = gate(&app, NamedFrom::Trailers);
    assert!(!answered(report.ledger()).kept.passes());
    assert_eq!(report.verdict(Part::Ledger), PartVerdict::Fails);
}

/// The part `within` is the last of the list, and is folded too: it alone fails, and
/// the gate fails.
#[test]
fn the_part_within_fails_alone_and_the_outcome_folds_it() {
    let report = gate(&edit_of_fr1(), flag(&["SP-2"]));
    assert_eq!(report.verdict(Part::Within), PartVerdict::Fails);
    for part in Part::ALL.iter().filter(|part| **part != Part::Within) {
        assert_eq!(report.verdict(*part), PartVerdict::Passes, "{part:?}");
    }
    assert_eq!(report.outcome(), Outcome::Fails);
    assert_eq!(report.exit(), GateExit::Fails);
}

#[test]
fn a_word_the_commits_declare_that_is_no_reference_is_a_fault_of_the_change() {
    let app = edit_of_sp2();
    app.ports().declare(declared(&[("c1", &["FR-1 a:"])]));
    let report = gate(&app, NamedFrom::Trailers);
    assert_eq!(
        report.named(),
        &NamedAnswer::Fault(NamedFault::NotAReference {
            commit: CommitName::new("c1").unwrap(),
            word: "a:".to_owned(),
        })
    );
    assert!(matches!(
        error_of(report.within()),
        PartError::OfChange(ChangeFault::Unreadable)
    ));
    assert_eq!(report.verdict(Part::Within), PartVerdict::FaultOfChange);
    assert_eq!(report.outcome(), Outcome::Fails);
}

#[test]
fn a_reference_the_commits_declare_that_names_nothing_is_a_fault_with_its_commit() {
    let app = edit_of_sp2();
    app.ports()
        .declare(declared(&[("c1", &["FR-1"]), ("c2", &["FR-99"])]));
    let report = gate(&app, NamedFrom::Trailers);
    let PartError::OfChange(ChangeFault::NamesNothing { declared, error }) =
        error_of(report.within())
    else {
        panic!("a fault of the change");
    };
    assert_eq!(declared.reference, reference("FR-99"));
    assert_eq!(
        declared.commits.clone().into_vec(),
        [CommitName::new("c2").unwrap()]
    );
    assert!(matches!(error, ShelfError::NotFound { .. }), "{error:?}");
    assert_eq!(report.verdict(Part::Within), PartVerdict::FaultOfChange);
}

/// A word the commits declare that no book's grammar reads as a key names nothing, as
/// a key that is read and found nowhere does: the reason does not change whose fault it
/// is. `XX-1` has a prefix neither book (`FR`, `SP`) has.
#[test]
fn a_key_the_commits_declare_that_no_book_reads_is_a_fault_with_its_commit() {
    let app = edit_of_sp2();
    app.ports().declare(declared(&[("c1", &["XX-1"])]));
    let report = gate(&app, NamedFrom::Trailers);
    let PartError::OfChange(ChangeFault::NamesNothing { declared, error }) =
        error_of(report.within())
    else {
        panic!("a fault of the change");
    };
    assert_eq!(declared.reference, reference("XX-1"));
    assert_eq!(
        declared.commits.clone().into_vec(),
        [CommitName::new("c1").unwrap()]
    );
    assert!(
        matches!(
            error,
            ShelfError::NotAKeyOfAnyBook { reference: found } if *found == reference("XX-1")
        ),
        "{error:?}"
    );
    assert_eq!(report.verdict(Part::Within), PartVerdict::FaultOfChange);
    assert_eq!(report.outcome(), Outcome::Fails);
}

/// A reference the commits declare that writes a book the schema does not declare names
/// nothing too.
#[test]
fn a_book_the_commits_declare_that_is_not_declared_is_a_fault_with_its_commit() {
    let app = edit_of_sp2();
    app.ports().declare(declared(&[("c1", &["nobook:X-1"])]));
    let report = gate(&app, NamedFrom::Trailers);
    let PartError::OfChange(ChangeFault::NamesNothing { declared, error }) =
        error_of(report.within())
    else {
        panic!("a fault of the change");
    };
    assert_eq!(declared.reference, reference("nobook:X-1"));
    assert_eq!(
        declared.commits.clone().into_vec(),
        [CommitName::new("c1").unwrap()]
    );
    assert!(
        matches!(
            error,
            ShelfError::UnknownBook { reference: Some(found), .. }
                if *found == reference("nobook:X-1")
        ),
        "{error:?}"
    );
    assert_eq!(report.verdict(Part::Within), PartVerdict::FaultOfChange);
    assert_eq!(report.outcome(), Outcome::Fails);
}

/// The caller's own reference that names nothing is the caller's mistake, as it is
/// for `impact --within`: the run's error, of the class of a request.
#[test]
fn a_reference_the_caller_gives_that_names_nothing_is_the_runs_error() {
    let report = gate(&edit_of_sp2(), flag(&["FR-99"]));
    assert!(matches!(
        report.named(),
        NamedAnswer::Named(Named::Flag(refs)) if *refs.first() == reference("FR-99")
    ));
    let PartError::Run(error) = error_of(report.within()) else {
        panic!("the run's error");
    };
    assert_eq!(error.class(), ErrorClass::Request);
    assert_eq!(
        report.verdict(Part::Within),
        PartVerdict::Unanswered(ErrorClass::Request)
    );
    assert_eq!(report.outcome(), Outcome::Unanswered(ErrorClass::Request));
}

#[test]
fn declarations_that_cannot_be_read_leave_what_is_named_unread_and_within_failed() {
    let app = edit_of_sp2();
    app.ports().fail_declarations("no history to read");
    let report = gate(&app, NamedFrom::Trailers);
    assert_eq!(report.named(), &NamedAnswer::Unread);
    assert!(matches!(
        error_of(report.within()),
        PartError::Run(ShelfError::Port {
            port: ShelfPort::Declarations,
            ..
        })
    ));
    assert_eq!(
        report.verdict(Part::Within),
        PartVerdict::Unanswered(ErrorClass::Failed)
    );
    assert_eq!(report.outcome(), Outcome::Unanswered(ErrorClass::Failed));
    assert_eq!(report.exit(), GateExit::Run(ErrorClass::Failed));
}

/// With a flag, the declarations are not read: a port that would fail is never asked.
#[test]
fn the_flag_is_read_and_the_declarations_are_not() {
    let app = edit_of_sp2();
    app.ports().fail_declarations("asked");
    let report = gate(&app, flag(&["FR-1"]));
    assert!(matches!(
        report.named(),
        NamedAnswer::Named(Named::Flag(refs)) if refs.clone().into_vec() == [reference("FR-1")]
    ));
    // An answer of the part is the gate on the documents named.
    answered(report.within());
}

/// With no base, the declarations are not read either, and neither the ledger nor the
/// documents named are asked.
#[test]
fn the_gate_with_no_base_asks_neither_the_ledger_nor_the_documents_named() {
    let app = edit_of_sp2();
    app.ports().fail_declarations("asked");
    let report = block_on(app.gate_tree());
    assert_eq!(report.named(), &NamedAnswer::Named(Named::None));
    assert_eq!(report.change(), None);
    assert!(matches!(
        report.ledger(),
        PartView::Skipped(SkipWhy::NoBase)
    ));
    assert!(matches!(
        report.within(),
        PartView::Skipped(SkipWhy::NoBase)
    ));
    assert_eq!(
        report.verdict(Part::Ledger),
        PartVerdict::Skipped(SkipWhy::NoBase)
    );
    assert_eq!(report.outcome(), Outcome::Passes);
}

/// Each tie of what is named and the part `within`, one for each arm that writes
/// them, and under a base the ends are there whatever is named.
#[test]
fn what_is_named_and_the_part_within_are_tied_and_the_base_is_there_for_each() {
    let ends = |report: &GateReport| {
        assert_eq!(
            report.change().map(|change| &change.ask),
            Some(&git()),
            "the ends are there under a base"
        );
    };
    // Nothing named: within is not asked.
    let app = edit_of_sp2();
    let report = gate(&app, NamedFrom::Trailers);
    ends(&report);
    assert_eq!(report.named(), &NamedAnswer::Named(Named::None));
    assert!(matches!(
        report.within(),
        PartView::Skipped(SkipWhy::NoneNamed)
    ));
    // Declared: within is asked about it.
    app.ports().declare(declared(&[("c1", &["FR-1"])]));
    let report = gate(&app, NamedFrom::Trailers);
    ends(&report);
    assert!(matches!(
        report.named(),
        NamedAnswer::Named(Named::Declared(_))
    ));
    // An answer of the part is the gate on the documents named.
    answered(report.within());
    // Named by the flag: within is asked about it.
    let report = gate(&app, flag(&["FR-1"]));
    ends(&report);
    // An answer of the part is the gate on the documents named.
    answered(report.within());
    // A fault of what is named: within is that fault.
    app.ports().declare(declared(&[("c1", &["a:"])]));
    let report = gate(&app, NamedFrom::Trailers);
    ends(&report);
    assert!(matches!(report.named(), NamedAnswer::Fault(_)));
    assert!(matches!(
        error_of(report.within()),
        PartError::OfChange(ChangeFault::Unreadable)
    ));
    // Unread: within is the port's error.
    app.ports().fail_declarations("unreadable");
    let report = gate(&app, NamedFrom::Trailers);
    ends(&report);
    assert_eq!(report.named(), &NamedAnswer::Unread);
    assert!(matches!(error_of(report.within()), PartError::Run(_)));
}

#[test]
fn both_entries_answer_the_parts_of_the_work_tree_alike() {
    let app = edit_of_sp2();
    let tree = block_on(app.gate_tree());
    let changed = gate(&app, NamedFrom::Trailers);
    assert_eq!(answered(tree.check()), answered(changed.check()));
    assert_eq!(answered(tree.form()), answered(changed.form()));
    assert_eq!(answered(tree.approvals()), answered(changed.approvals()));
}

/// The ends stay in the report when a part that reads the change cannot answer (here
/// the fake reads no end before).
#[test]
fn the_ends_stay_when_a_part_of_the_change_cannot_answer() {
    let app = ShelfApp::new(FakeShelf::new().with_files(vec![fr(1, "slow", &[])]));
    let report = gate(&app, flag(&["FR-1"]));
    assert!(matches!(error_of(report.ledger()), PartError::Run(_)));
    assert!(matches!(error_of(report.within()), PartError::Run(_)));
    assert_eq!(
        report.change(),
        Some(&GateChange {
            way: app.ports().way(),
            ask: git(),
        })
    );
}

#[test]
fn the_exit_is_the_outcome_and_nothing_else() {
    let passes = gate(&edit_of_sp2(), flag(&["FR-1"]));
    let fails = gate(&edit_of_fr1(), flag(&["SP-2"]));
    let unread = {
        let app = edit_of_sp2();
        app.ports().fail_declarations("unreadable");
        gate(&app, NamedFrom::Trailers)
    };
    for report in [passes, fails, unread] {
        let expected = match report.outcome() {
            Outcome::Passes => GateExit::Passes,
            Outcome::Fails => GateExit::Fails,
            Outcome::Unanswered(class) => GateExit::Run(class),
        };
        assert_eq!(report.exit(), expected);
    }
}
