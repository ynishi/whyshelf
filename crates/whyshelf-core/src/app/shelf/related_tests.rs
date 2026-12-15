//! Tests of `related` over the in-memory fake: a document and a draft are answered with
//! their candidates, each as a row; a draft of nothing has none; a reference to a
//! document with no text and a word no vocabulary has are refused, as requests; and
//! nothing is written.

use crate::domain::nonempty::{NonBlank, NonEmptyVec};
use crate::domain::shelf::artifact::ArtifactName;
use crate::domain::shelf::freshness::StandingKind;
use crate::domain::shelf::lookup::Reference;
use crate::domain::shelf::related::{Asked, TagMiss};

use super::fake_tests::{FakeShelf, aname, block_on, docid, fr};
use super::{ErrorClass, JudgeRequest, Judgement, RelatedRequest, ShelfApp, ShelfError};

fn approve(reference: &str) -> JudgeRequest {
    JudgeRequest {
        judgement: Judgement::Approve {
            until: None,
            reason: None,
            again: false,
            amendment: None,
        },
        reference: reference.parse::<Reference>().unwrap(),
        by: Default::default(),
    }
}

/// FR-1 `alpha beta`, FR-2 `alpha gamma`, FR-3 `delta`, each approved.
fn approved() -> ShelfApp<FakeShelf> {
    let mut app = ShelfApp::new(FakeShelf::new().with_files(vec![
        fr(1, "alpha beta", &[]),
        fr(2, "alpha gamma", &[]),
        fr(3, "delta", &[]),
    ]));
    block_on(app.judge_all(NonEmptyVec::new(
        approve("FR-1"),
        vec![approve("FR-2"), approve("FR-3")],
    )))
    .unwrap();
    app
}

/// A draft of `text` with these words of tags and names of artifacts.
fn draft(text: &str, tags: Vec<NonBlank>, artifacts: Vec<ArtifactName>) -> RelatedRequest {
    RelatedRequest::Draft {
        text: text.to_owned(),
        tags,
        artifacts,
    }
}

fn doc(reference: &str) -> RelatedRequest {
    RelatedRequest::Doc(reference.parse().unwrap())
}

#[test]
fn a_document_is_answered_with_its_candidates_each_as_a_row_and_nothing_is_written() {
    let app = approved();
    let records = app.ports().record_count();
    let report = block_on(app.related(&doc("FR-1"), None)).unwrap();
    assert_eq!(report.query.asked(), Asked::Doc(docid(1)));
    assert_eq!(report.places, None, "no place asked");
    // FR-2 shares `alpha`; FR-3 shares nothing.
    let [only] = report.related.as_slice() else {
        panic!("one candidate: {report:?}");
    };
    assert_eq!(only.row.id, docid(2));
    assert_eq!(only.related.id(), docid(2));
    assert!(matches!(
        only.row.standing.kind(),
        StandingKind::Approved(_)
    ));
    assert_eq!(only.related.words(), ["alpha"]);
    assert_eq!(app.ports().record_count(), records);
}

#[test]
fn a_draft_is_answered_and_a_draft_of_nothing_has_no_candidate() {
    let app = approved();
    let report = block_on(app.related(
        &draft("gamma", Vec::new(), vec![aname("src/none.rs")]),
        None,
    ))
    .unwrap();
    let Asked::Draft(asked) = report.query.asked() else {
        panic!("a draft: {report:?}");
    };
    // No document writes the name: it is taken as no artifact, and is no error.
    assert_eq!(asked.artifacts().len(), 1);
    assert!(asked.artifacts()[0].keys().is_empty());
    let ids: Vec<_> = report.related.iter().map(|row| row.row.id).collect();
    assert_eq!(ids, [docid(2)]);

    let nothing = block_on(app.related(&draft("", Vec::new(), Vec::new()), None)).unwrap();
    assert!(nothing.related.is_empty(), "{nothing:?}");
}

#[test]
fn a_reference_to_a_document_with_no_text_is_a_request_of_no_text() {
    // FR-2 writes no title, which its book requires: it is no valid document.
    let app = ShelfApp::new(FakeShelf::new().with_files(vec![fr(1, "alpha", &[]), fr(2, "", &[])]));
    let refused = block_on(app.related(&doc("FR-2"), None)).unwrap_err();
    assert!(
        matches!(&refused, ShelfError::NoText { reference } if reference.to_string() == "FR-2"),
        "{refused:?}"
    );
    assert_eq!(refused.class(), ErrorClass::Request);
    assert_eq!(refused.reference(), None);

    // A reference that names nothing is the error it is for `get`.
    let missing = block_on(app.related(&doc("FR-9"), None)).unwrap_err();
    assert!(
        matches!(missing, ShelfError::NotFound { .. }),
        "{missing:?}"
    );
}

#[test]
fn a_tag_when_the_declaration_has_no_vocabulary_is_a_request_of_no_tag() {
    let app = approved();
    let tags = vec![NonBlank::new("gate").unwrap()];
    let refused = block_on(app.related(&draft("alpha", tags, Vec::new()), None)).unwrap_err();
    assert!(
        matches!(&refused, ShelfError::NotATag(not) if not.why == TagMiss::NoVocabulary),
        "{refused:?}"
    );
    assert_eq!(refused.class(), ErrorClass::Request);
    assert_eq!(refused.reference(), None);
}
