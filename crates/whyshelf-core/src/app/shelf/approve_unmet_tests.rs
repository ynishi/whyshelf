//! Tests of what an approval does with the related approved documents a pending
//! document has not met, over the in-memory fake: a named approval at `error` is
//! refused and writes nothing, one at `warn` is written and carries the list, a run of
//! `--pending` at `error` leaves the document out and holds back what stands on it,
//! and a project that declares nothing is told nothing. A denied document never
//! approved is asked as a pending one is; one approved before and then denied is not.
//!
//! The findings declare the field `unrelated` (a list) that `[check] unmet` names. FR-2
//! is approved, FR-3 is about something else, and FR-1, pending, is about what FR-2 is
//! about and has not met it.

use crate::domain::shelf::build::DocReading;
use crate::domain::shelf::order::Hold;
use crate::domain::shelf::schema::{
    CheckDecl, FieldEntryDecl, FieldPresence, FieldTypeDecl, ShelfDecl, UnmetDecl,
};
use crate::domain::shelf::unmet::UnmetTold;

use super::fake_tests::{FakeShelf, block_on, decls, docid, file, fr, reason, sp};
use super::{
    ApproveChosenRequest, Choose, ErrorClass, JudgeRequest, Judgement, LeftOutKind, LeftOutWhy,
    PendingScope, ShelfApp, ShelfError,
};

fn approve(reference: &str) -> JudgeRequest {
    JudgeRequest {
        judgement: Judgement::Approve {
            until: None,
            reason: None,
            again: false,
            amendment: None,
        },
        reference: reference.parse().unwrap(),
        by: Default::default(),
    }
}

fn deny(reference: &str) -> JudgeRequest {
    JudgeRequest {
        judgement: Judgement::Deny { reason: None },
        reference: reference.parse().unwrap(),
        by: Default::default(),
    }
}

/// The key a told list holds of the document `n`.
fn key_of(told: &UnmetTold, n: u128) -> String {
    told.keys
        .get(&docid(n))
        .map(ToString::to_string)
        .unwrap_or_default()
}

/// FR-1, pending, and FR-3, which is about something else, and these other files; with
/// `[check] unmet` at `strength` when `Some`, and nothing declared when `None`. FR-2,
/// about what FR-1 is about, is approved.
fn app(strength: Option<&str>, more: Vec<DocReading>) -> ShelfApp<FakeShelf> {
    let mut books = decls();
    books[0].fields.push(FieldEntryDecl {
        name: "unrelated".to_owned(),
        ty: FieldTypeDecl::Word("list".to_owned()),
        presence: FieldPresence::Optional,
    });
    let nothing: &[&str] = &[];
    let mut files = vec![
        file(
            "findings/fr-1.md",
            1,
            "FR-1",
            "alpha beta gamma",
            &[("unrelated", nothing)],
        ),
        fr(2, "alpha beta gamma", &[]),
        fr(3, "zeta", &[]),
    ];
    files.extend(more);
    let fake = FakeShelf::new().with_files(files);
    // The field is declared either way, so that FR-1 is valid; only `[check] unmet`
    // depends on `strength`.
    *fake.written.lock().unwrap() = Some(ShelfDecl {
        check: CheckDecl {
            unmet: strength.map(|strength| UnmetDecl {
                candidates: 3,
                field: "unrelated".to_owned(),
                strength: Some(strength.to_owned()),
            }),
            ..CheckDecl::default()
        },
        ..ShelfDecl::of_books(books)
    });
    let mut app = ShelfApp::new(fake);
    block_on(app.judge(approve("FR-2"))).unwrap();
    app
}

#[test]
fn a_named_approval_at_error_is_refused_with_the_list_and_writes_nothing() {
    let mut app = app(Some("error"), Vec::new());
    let before = app.ports().record_count();

    let err = block_on(app.judge(approve("FR-1"))).unwrap_err();

    let ShelfError::Unmet(told) = &err else {
        panic!("a document not met refuses the approval, not {err:?}");
    };
    assert_eq!(err.class(), ErrorClass::Refused);
    assert_eq!(told.entry.doc, docid(1));
    assert_eq!(told.entry.unmet.len(), 1);
    assert_eq!(told.entry.unmet[0].related.id(), docid(2));
    assert_eq!(told.field.as_str(), "unrelated");
    assert_eq!(key_of(told, 1), "finding:FR-1");
    assert_eq!(key_of(told, 2), "finding:FR-2");
    assert!(
        err.to_string().starts_with("finding:FR-1 has not met"),
        "{err}"
    );
    assert_eq!(app.ports().record_count(), before);
}

#[test]
fn an_approval_at_warn_is_written_and_carries_the_list() {
    let mut app = app(Some("warn"), Vec::new());
    let before = app.ports().record_count();

    let done = block_on(app.judge(approve("FR-1"))).unwrap();

    assert_eq!(app.ports().record_count(), before + 1);
    assert!(done.left_out.is_empty());
    assert_eq!(done.judged.len(), 1);
    let told = done.judged[0].unmet.as_ref().expect("the list is told");
    assert_eq!(told.entry.doc, docid(1));
    assert_eq!(told.entry.unmet.len(), 1);
    assert_eq!(told.entry.unmet[0].related.id(), docid(2));
    assert_eq!(told.field.as_str(), "unrelated");
    assert_eq!(key_of(told, 2), "finding:FR-2");
}

#[test]
fn a_document_with_nothing_to_say_is_approved_at_error_and_tells_nothing() {
    let mut app = app(Some("error"), Vec::new());

    let done = block_on(app.judge(approve("FR-3"))).unwrap();

    assert_eq!(done.judged.len(), 1);
    assert_eq!(done.judged[0].unmet, None);
}

#[test]
fn a_pending_run_at_error_leaves_out_the_document_not_met_and_holds_back_what_stands_on_it() {
    // SP-4 stands on FR-1; the book of the specs does not declare the field.
    let mut app = app(Some("error"), vec![sp(4, "cache", &["FR-1"])]);
    let before = app.ports().record_count();

    let done = block_on(app.approve_chosen(ApproveChosenRequest {
        choose: Choose::Pending(PendingScope::All),
        reason: reason("reviewed"),
        by: Default::default(),
        until: None,
    }))
    .unwrap();

    let why_of = |n: u128| {
        &done
            .left_out
            .iter()
            .find(|l| l.left.doc == docid(n))
            .unwrap_or_else(|| panic!("{n} is left out"))
            .left
            .why
    };
    let LeftOutWhy::Unmet(told) = why_of(1) else {
        panic!("FR-1 is left out as not met, not {:?}", why_of(1));
    };
    assert_eq!(told.entry.doc, docid(1));
    assert_eq!(told.entry.unmet[0].related.id(), docid(2));
    let LeftOutWhy::StandsOn { held, .. } = why_of(4) else {
        panic!("SP-4 is held back, not {:?}", why_of(4));
    };
    assert_eq!(held.upstream, docid(1));
    assert_eq!(held.hold, Hold::LeftOut);
    // FR-3 has nothing to say and is approved: one record written.
    let approved: Vec<_> = done.judged.iter().map(|j| j.judged.subject).collect();
    assert_eq!(approved, [docid(3)]);
    assert_eq!(app.ports().record_count(), before + 1);
    assert_eq!(done.summary.left_out.get(&LeftOutKind::Unmet), Some(&1));
    assert_eq!(done.summary.left_out.get(&LeftOutKind::StandsOn), Some(&1));
}

#[test]
fn a_denied_document_never_approved_is_refused_at_error_and_writes_nothing() {
    let mut app = app(Some("error"), Vec::new());
    block_on(app.judge(deny("FR-1"))).unwrap();
    let before = app.ports().record_count();

    let err = block_on(app.judge(approve("FR-1"))).unwrap_err();

    let ShelfError::Unmet(told) = &err else {
        panic!("a denied document never approved is asked, not {err:?}");
    };
    assert_eq!(told.entry.doc, docid(1));
    assert_eq!(told.entry.unmet[0].related.id(), docid(2));
    assert_eq!(app.ports().record_count(), before);
}

#[test]
fn a_document_approved_before_and_then_denied_is_approved_at_error_and_tells_nothing() {
    // FR-1 is approved and denied while the project declares no `unmet`; then the
    // declaration counts the list at `error`.
    let declared = app(Some("error"), Vec::new())
        .ports()
        .written
        .lock()
        .unwrap()
        .clone();
    let mut shelf = app(None, Vec::new());
    block_on(shelf.judge(approve("FR-1"))).unwrap();
    block_on(shelf.judge(deny("FR-1"))).unwrap();
    *shelf.ports().written.lock().unwrap() = declared;
    let before = shelf.ports().record_count();

    let done = block_on(shelf.judge(approve("FR-1"))).unwrap();

    assert_eq!(done.judged.len(), 1);
    assert_eq!(done.judged[0].unmet, None);
    assert_eq!(shelf.ports().record_count(), before + 1);
}

#[test]
fn nothing_is_told_when_the_project_declares_no_unmet() {
    let mut app = app(None, Vec::new());

    let done = block_on(app.judge(approve("FR-1"))).unwrap();

    assert_eq!(done.judged.len(), 1);
    assert_eq!(done.judged[0].unmet, None);
}
