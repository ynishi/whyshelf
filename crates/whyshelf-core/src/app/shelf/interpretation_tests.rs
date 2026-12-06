//! Tests of the versions of the interpretation through the use cases: a pin made under
//! a version newer than this build is refused by every reading of the ledger, a record
//! of a newer form stops every write and no read, and a pin made under an older version
//! is counted by `check`, told apart from an edit by `stale` and raised by
//! `judge reinterpret`.

use crate::domain::nonempty::NonBlank;
use crate::domain::shelf::artifact::InterpretationVersion;
use crate::domain::shelf::freshness::{Cause, Freshness, Standing};
use crate::domain::shelf::ledger::{NotComparedWhy, RecordProblem, SameMeaningRefusal};
use crate::domain::shelf::lookup::Reference;

use super::fake_tests::{FakeShelf, aname, block_on, docid, file_space, fr, path, sp_tested};
use super::ports::{UnreadableRecord, UnreadableWhy};
use super::{
    DeclarationCheck, ErrorClass, JudgeRequest, Judgement, ReinterpretRequest, SameMeaningAbout,
    SameMeaningRequest, ShelfApp, ShelfError,
};
use crate::domain::shelf::stored::StoredAt;

fn r(text: &str) -> Reference {
    text.parse().unwrap()
}

fn v(n: u32) -> InterpretationVersion {
    InterpretationVersion::new(n).unwrap()
}

fn approve(reference: &str) -> JudgeRequest {
    JudgeRequest {
        judgement: Judgement::Approve {
            until: None,
            reason: None,
            again: false,
        },
        reference: r(reference),
        by: Default::default(),
    }
}

/// The space `file` read under `version` from now on.
fn space_at(app: &ShelfApp<FakeShelf>, version: u32) {
    app.ports()
        .interpretations
        .lock()
        .unwrap()
        .insert(file_space(), v(version));
}

/// FR-1, and SP-2 on it tested by `tests/a.rs`, both approved with the space `file`
/// at `version`.
fn approved_at(version: u32) -> ShelfApp<FakeShelf> {
    let fake = FakeShelf::new().with_files(vec![
        fr(1, "slow", &[]),
        sp_tested(2, "cache", &["FR-1"], &["tests/a.rs"]),
    ]);
    fake.put_file("tests/a.rs", b"assert!(fast);\n");
    let mut app = ShelfApp::new(fake);
    space_at(&app, version);
    block_on(app.judge_all(vec![approve("FR-1"), approve("SP-2")])).unwrap();
    app
}

fn reinterpretable(app: &ShelfApp<FakeShelf>) -> usize {
    match block_on(app.books_check()).unwrap().declaration {
        DeclarationCheck::Checked {
            reinterpretable, ..
        } => reinterpretable,
        DeclarationCheck::SchemaInvalid(problems) => {
            panic!("the declaration is sound: {problems:?}")
        }
    }
}

fn reinterpret_all() -> ReinterpretRequest {
    ReinterpretRequest {
        references: Vec::new(),
        by: Default::default(),
    }
}

fn causes_of_sp_2(app: &ShelfApp<FakeShelf>) -> Vec<Cause> {
    let stale = block_on(app.stale()).unwrap();
    let entry = stale
        .entries
        .iter()
        .find(|e| e.row.id == docid(2))
        .expect("SP-2 is stale");
    match &entry.row.standing {
        Standing::Approved {
            freshness: Freshness::Degraded(d),
            ..
        } => d.causes().iter().cloned().collect(),
        other => panic!("SP-2 does not hold, got {other:?}"),
    }
}

#[test]
fn a_pin_of_a_newer_version_than_this_build_knows_is_refused_by_every_reading() {
    let mut app = approved_at(2);
    space_at(&app, 1);
    let refused = |result: Result<(), ShelfError>| match result {
        Err(error @ ShelfError::NewerInterpretation(_)) => {
            assert_eq!(error.class(), ErrorClass::Request);
            assert!(
                error.to_string().contains("install a newer whyshelf"),
                "{error}"
            );
        }
        other => panic!("refused as newer, got {other:?}"),
    };
    refused(block_on(app.books_check()).map(drop));
    refused(block_on(app.stale()).map(drop));
    let before = app.ports().record_count();
    refused(block_on(app.judge_all(vec![approve("FR-1")])).map(drop));
    assert_eq!(app.ports().record_count(), before);
}

#[test]
fn a_record_of_a_newer_form_stops_every_write_and_no_reading() {
    let mut app = approved_at(1);
    app.ports()
        .unreadable
        .lock()
        .unwrap()
        .push(UnreadableRecord {
            file: path("ledger/newer.json"),
            why: UnreadableWhy::NewerForm(RecordProblem::UnknownKey {
                key: "mood".to_owned(),
            }),
            stored: StoredAt::ThroughLink,
        });
    block_on(app.books_check()).unwrap();
    block_on(app.stale()).unwrap();
    let before = app.ports().record_count();
    // A judgement that writes (one that would only repeat writes nothing to stop).
    let mut again = approve("FR-1");
    again.judgement = Judgement::Approve {
        until: None,
        reason: None,
        again: true,
    };
    match block_on(app.judge_all(vec![again])) {
        Err(error @ ShelfError::NewerRecords(_)) => {
            assert_eq!(error.class(), ErrorClass::Request);
            assert!(error.to_string().contains("ledger/newer.json"), "{error}");
        }
        other => panic!("refused for the newer record, got {other:?}"),
    }
    assert_eq!(app.ports().record_count(), before);
}

#[test]
fn a_record_that_is_no_record_is_told_and_stops_no_write() {
    let mut app = approved_at(1);
    app.ports()
        .unreadable
        .lock()
        .unwrap()
        .push(UnreadableRecord {
            file: path("ledger/broken.json"),
            why: UnreadableWhy::NotARecord(RecordProblem::NotAMap),
            stored: StoredAt::ThroughLink,
        });
    let mut again = approve("FR-1");
    again.judgement = Judgement::Approve {
        until: None,
        reason: None,
        again: true,
    };
    block_on(app.judge_all(vec![again])).unwrap();
}

#[test]
fn a_pin_of_an_older_version_is_counted_raised_once_and_then_an_edit_is_an_edit() {
    let mut app = approved_at(1);
    assert_eq!(reinterpretable(&app), 0);
    space_at(&app, 2);
    // The hash is the one pinned: SP-2 holds, and its pin can be raised.
    assert_eq!(reinterpretable(&app), 1);

    // Edited before it is raised, whether it was edited cannot be told.
    app.ports().put_file("tests/a.rs", b"assert!(slow);\n");
    assert!(
        causes_of_sp_2(&app)
            .iter()
            .any(|c| matches!(c, Cause::ArtifactReinterpreted { .. }))
    );
    app.ports().put_file("tests/a.rs", b"assert!(fast);\n");

    let before = app.ports().record_count();
    let raised = block_on(app.reinterpret(reinterpret_all())).unwrap();
    assert_eq!(raised.len(), 1, "{raised:?}");
    assert_eq!(raised[0].subject, docid(2));
    assert_eq!(app.ports().record_count(), before + 1);
    assert_eq!(reinterpretable(&app), 0);

    // Nothing more to raise: nothing is written.
    let none = block_on(app.reinterpret(reinterpret_all())).unwrap();
    assert!(none.is_empty());
    assert_eq!(app.ports().record_count(), before + 1);

    // Raised, an edit is an edit.
    app.ports().put_file("tests/a.rs", b"assert!(slow);\n");
    assert!(
        causes_of_sp_2(&app)
            .iter()
            .any(|c| matches!(c, Cause::ArtifactChanged { .. }))
    );
}

#[test]
fn a_pin_raised_to_a_version_newer_than_this_build_knows_is_refused() {
    let mut app = approved_at(1);
    space_at(&app, 2);
    assert_eq!(
        block_on(app.reinterpret(reinterpret_all())).unwrap().len(),
        1
    );
    // A build that knows only the first version reads the pin as raised past it.
    space_at(&app, 1);
    assert!(matches!(
        block_on(app.stale()),
        Err(ShelfError::NewerInterpretation(_))
    ));
}

#[test]
fn an_edit_of_a_pin_of_an_older_version_cannot_be_declared_to_keep_the_meaning() {
    let mut app = approved_at(1);
    space_at(&app, 2);
    app.ports().put_file("tests/a.rs", b"assert!(slow);\n");
    let before = app.ports().record_count();
    let err = block_on(app.same_meaning(vec![SameMeaningRequest {
        about: SameMeaningAbout::Artifact(aname("tests/a.rs")),
        reason: NonBlank::new("renamed").unwrap(),
        by: Default::default(),
        from: None,
    }]))
    .unwrap_err();
    assert!(
        matches!(
            &err,
            ShelfError::SameMeaningRefused(SameMeaningRefusal::NotComparedNow {
                why: NotComparedWhy::Reinterpreted,
                ..
            })
        ),
        "{err:?}"
    );
    assert_eq!(err.class(), ErrorClass::Request);
    assert_eq!(app.ports().record_count(), before);
}
