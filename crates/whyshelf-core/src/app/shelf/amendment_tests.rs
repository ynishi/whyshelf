//! Tests of `judge amend`, of judgements within an amendment and of `amendments` over
//! the in-memory fake. What an amendment comes to ([`Amended`]) is tested in the
//! domain, in `domain/shelf/amendment_tests.rs`.
//!
//! [`Amended`]: crate::domain::shelf::amendment::Amended

use crate::domain::nonempty::NonEmptyVec;
use crate::domain::shelf::amendment::{Judged, Progress, Role, Since, Verdict};
use crate::domain::shelf::freshness::{Freshness, Standing};
use crate::domain::shelf::ledger::{AmendRefusal, JudgementId};
use crate::domain::shelf::lookup::Reference;

use super::fake_tests::{FakeShelf, block_on, docid, fr, reason, sp};
use super::{
    AmendReport, AmendRequest, AmendedRows, ErrorClass, JudgeRequest, Judgement, ShelfApp,
    ShelfError,
};

fn r(text: &str) -> Reference {
    text.parse().unwrap()
}

fn approve(reference: &str, amendment: Option<JudgementId>) -> JudgeRequest {
    JudgeRequest {
        judgement: Judgement::Approve {
            until: None,
            reason: None,
            again: false,
            amendment,
        },
        reference: r(reference),
        by: Default::default(),
    }
}

fn deprecate(reference: &str, amendment: Option<JudgementId>) -> JudgeRequest {
    JudgeRequest {
        judgement: Judgement::Deprecate {
            successor: None,
            reason: None,
            amendment,
        },
        reference: r(reference),
        by: Default::default(),
    }
}

// The error is the use case's own, read once by each test.
#[allow(clippy::result_large_err)]
fn amend(app: &mut ShelfApp<FakeShelf>, refs: &[&str]) -> Result<AmendReport, ShelfError> {
    let refs = NonEmptyVec::from_vec(refs.iter().map(|text| r(text)).collect()).unwrap();
    block_on(app.amend(AmendRequest {
        refs,
        reason: reason("the rule was reworded"),
        by: Default::default(),
    }))
}

/// FR-1, SP-2 grounded in it, and SP-3 grounded in nothing, every one approved at
/// time 1000.
fn approved() -> ShelfApp<FakeShelf> {
    let mut app = ShelfApp::new(FakeShelf::new().with_files(vec![
        fr(1, "rule", &[]),
        sp(2, "use", &["FR-1"]),
        sp(3, "other", &[]),
    ]));
    app.ports().set_now(1_000);
    block_on(app.judge_all(NonEmptyVec::new(
        approve("FR-1", None),
        vec![approve("SP-2", None), approve("SP-3", None)],
    )))
    .unwrap();
    app
}

/// [`approved`], with FR-1 edited at time 2000 and amended at time 3000: the identity
/// of the amendment.
fn amended(app: &mut ShelfApp<FakeShelf>) -> JudgementId {
    app.ports().set_now(2_000);
    app.ports().edit(fr(1, "rule, reworded", &[]), 1);
    app.ports().set_now(3_000);
    amend(app, &["FR-1"])
        .unwrap()
        .amendment
        .amended
        .amendment()
        .id()
}

/// The one amendment that stands, read by `amendments`.
fn the_one(app: &ShelfApp<FakeShelf>) -> AmendedRows {
    let mut read = block_on(app.amendments(Vec::new())).unwrap();
    assert_eq!(read.amendments.len(), 1);
    read.amendments.remove(0)
}

/// How the member `id` was judged.
fn judged(rows: &AmendedRows, n: u128) -> Judged {
    rows.amended
        .members()
        .iter()
        .find(|member| member.id == docid(n))
        .map(|member| member.judged)
        .unwrap_or_else(|| panic!("{n} is a member"))
}

#[test]
fn an_amendment_is_one_record_and_answers_the_documents_it_reaches() {
    let mut app = approved();
    assert_eq!(app.ports().record_count(), 3);
    app.ports().set_now(3_000);
    let report = amend(&mut app, &["FR-1"]).unwrap();
    assert_eq!(app.ports().record_count(), 4);

    let members: Vec<_> = report
        .amendment
        .amended
        .members()
        .iter()
        .map(|member| (member.id, member.role, member.judged))
        .collect();
    assert_eq!(
        members,
        vec![
            (docid(1), Role::Named, Judged::Open),
            (docid(2), Role::Below, Judged::Open),
        ]
    );
    let rows: Vec<_> = report.amendment.rows.iter().map(|row| row.id).collect();
    assert_eq!(rows, vec![docid(1), docid(2)]);
    assert_eq!(
        report.amendment.amended.progress(),
        Progress::Open { count: 2 }
    );
    assert_eq!(the_one(&app), report.amendment);
}

#[test]
fn an_amendment_of_a_pending_document_is_refused_and_writes_nothing() {
    let mut app = ShelfApp::new(FakeShelf::new().with_files(vec![fr(1, "rule", &[])]));
    let err = amend(&mut app, &["FR-1"]).unwrap_err();
    assert!(
        matches!(
            &err,
            ShelfError::Amend(AmendRefusal::NotApproved { doc, .. }) if *doc == docid(1)
        ),
        "{err:?}"
    );
    assert_eq!(err.class(), ErrorClass::Refused);
    assert_eq!(app.ports().record_count(), 0);
}

#[test]
fn an_approval_within_the_amendment_settles_a_stale_member_and_is_told_within() {
    let mut app = approved();
    let amendment = amended(&mut app);
    app.ports().set_now(4_000);
    block_on(app.judge(approve("FR-1", Some(amendment)))).unwrap();
    app.ports().set_now(5_000);
    let judged_two = block_on(app.judge(approve("SP-2", Some(amendment)))).unwrap();
    assert_eq!(judged_two.judged.len(), 1);

    let read = the_one(&app);
    assert_eq!(
        judged(&read, 1),
        Judged::Within {
            decision: app.ports().records()[4].id(),
            verdict: Verdict::Approved(Since::Edited),
        }
    );
    assert!(matches!(
        judged(&read, 2),
        Judged::Within {
            verdict: Verdict::Approved(Since::Same),
            ..
        }
    ));
    assert!(matches!(
        read.rows[1].standing,
        Standing::Approved {
            freshness: Freshness::Fresh,
            ..
        }
    ));
    assert_eq!(read.amended.progress(), Progress::All);
}

#[test]
fn a_judgement_within_an_amendment_of_a_document_it_does_not_reach_is_refused() {
    let mut app = approved();
    let amendment = amended(&mut app);
    let written = app.ports().record_count();
    app.ports().set_now(4_000);
    let err = block_on(app.judge(approve("SP-3", Some(amendment)))).unwrap_err();
    assert!(
        matches!(
            &err,
            ShelfError::NotInAmendment { amendment: named, doc }
                if *named == amendment && *doc == docid(3)
        ),
        "{err:?}"
    );
    assert_eq!(err.class(), ErrorClass::Refused);
    assert_eq!(app.ports().record_count(), written);
}

#[test]
fn an_amendment_that_is_none_is_a_request_to_mend() {
    let mut app = approved();
    // The identity of a record that is no amendment.
    let none = app.ports().records()[0].id();
    let err = block_on(app.judge(approve("SP-2", Some(none)))).unwrap_err();
    assert!(
        matches!(&err, ShelfError::NoAmendment { id } if *id == none),
        "{err:?}"
    );
    assert_eq!(err.class(), ErrorClass::Request);
    assert_eq!(app.ports().record_count(), 3);
    let err = block_on(app.amendments(vec![none])).unwrap_err();
    assert!(matches!(err, ShelfError::NoAmendment { .. }), "{err:?}");
}

#[test]
fn a_deprecation_within_the_amendment_is_told_deprecated() {
    let mut app = approved();
    let amendment = amended(&mut app);
    app.ports().set_now(4_000);
    block_on(app.judge(deprecate("SP-2", Some(amendment)))).unwrap();
    let read = the_one(&app);
    assert!(matches!(
        judged(&read, 2),
        Judged::Within {
            verdict: Verdict::Deprecated,
            ..
        }
    ));
    assert_eq!(judged(&read, 1), Judged::Open);
    assert_eq!(read.amended.progress(), Progress::Open { count: 1 });
}
