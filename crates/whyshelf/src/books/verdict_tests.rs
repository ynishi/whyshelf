//! Tests of what an answer that can fail what it was asked says of it (`Passing`): the
//! one field each reads, as its mapper fills it, and the verdict the status is made
//! from (`respond::Verdict`).

use whyshelf_core::app::shelf::{
    FmtReport, Gate, GateExit, Health, MapReport, Names, StaleReport, UnlinkedLists,
};
use whyshelf_core::domain::location::RelPath;
use whyshelf_core::domain::shelf::schema::SchemaProblem;
use whyshelf_core::domain::shelf::store::StoreNotice;

use super::respond::{Passing, Verdict};
use super::*;

/// The problems of a declaration that cannot be used.
fn problems() -> NonEmptyVec<SchemaProblem> {
    NonEmptyVec::from_vec(vec![SchemaProblem::ReservedBookName]).expect("a problem")
}

/// A report of `stale` with nothing in it but the fold of the holdings, `held`.
fn stale_report(held: Gate) -> StaleReport {
    StaleReport {
        entries: Vec::new(),
        origins: Vec::new(),
        unknown: Vec::new(),
        held,
        names: Names::default(),
        health: Health::default(),
        notice: StoreNotice::Quiet,
    }
}

#[test]
fn a_boolean_is_a_verdict_that_passes_or_fails() {
    assert_eq!(Verdict::from(true), Verdict::Passes);
    assert_eq!(Verdict::from(false), Verdict::Fails);
}

#[test]
fn the_exit_of_the_gate_is_a_verdict_and_a_part_that_could_not_answer_keeps_its_class() {
    assert_eq!(Verdict::from(GateExit::Passes), Verdict::Passes);
    assert_eq!(Verdict::from(GateExit::Fails), Verdict::Fails);
    for class in [ErrorClass::Request, ErrorClass::Refused, ErrorClass::Failed] {
        assert_eq!(
            Verdict::from(GateExit::Run(class)),
            Verdict::Unanswered(class),
            "{class:?}"
        );
        assert_eq!(
            Verdict::Unanswered(class).exit() as u8,
            exit_of(class) as u8,
            "{class:?}"
        );
    }
}

#[test]
fn the_answer_of_fmt_says_whether_every_file_is_in_the_form() {
    let all_in = FmtReport::default();
    for check in [false, true] {
        assert!(output::fmt(&all_in, check).says(), "check: {check}");
    }
    let one_out = FmtReport {
        not_in_form: vec!["notes/a.md".parse::<RelPath>().expect("a path")],
        ..FmtReport::default()
    };
    // The field is made the same with or without `--check`.
    for check in [false, true] {
        let answer = output::fmt(&one_out, check);
        assert!(!answer.says(), "check: {check}");
        assert_eq!(answer.all_in_form, one_out.all_in_form(), "check: {check}");
    }
}

#[test]
fn the_answers_of_map_cover_and_unlinked_say_whether_the_declaration_can_be_used() {
    let mut map = output::map(&MapReport::SchemaInvalid(problems()));
    assert!(!map.says());
    map.schema_problems.clear();
    assert!(map.says());

    let mut cover = output::cover(&CoverReport::SchemaInvalid(problems()));
    assert!(!cover.says());
    cover.schema_problems.clear();
    assert!(cover.says());

    let mut unlinked = output::unlinked(&UnlinkedReport::SchemaInvalid {
        problems: problems(),
        lists: UnlinkedLists::default(),
    });
    assert!(!unlinked.says());
    unlinked.schema_problems.clear();
    assert!(unlinked.says());
}

#[test]
fn the_answer_of_impact_with_no_within_has_no_gate_to_fail() {
    let health = || output::HealthOut {
        clean: true,
        book_dirs: Vec::new(),
        invalid: Vec::new(),
        cycles: Vec::new(),
        ledger_problems: Vec::new(),
        unreadable_records: Vec::new(),
    };
    let answer = output::ImpactOut {
        way: "git: HEAD~1 -> HEAD".to_owned(),
        docs: Vec::new(),
        health_before: health(),
        health_after: health(),
        within: None,
    };
    assert!(answer.says());
}

#[test]
fn the_answer_of_stale_says_whether_a_gate_can_say_the_approvals_hold() {
    for (held, passes) in [
        (Gate::Holds, true),
        (Gate::DoesNotHold, false),
        (Gate::CannotTell, false),
    ] {
        let answer = output::stale(&stale_report(held), output::NextRoot::Current);
        assert_eq!(answer.passes, passes, "{held:?}");
        assert_eq!(answer.says(), passes, "{held:?}");
    }
}
