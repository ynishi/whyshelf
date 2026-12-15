//! Tests of the versions of the interpretation through the use cases: a pin made under
//! a version newer than this build is refused by every reading of the ledger, a record
//! of a newer form stops every write and no read, and a pin made under an older version
//! is counted by `check`, told apart from an edit by `stale` and raised by
//! `judge reinterpret`.

use crate::domain::nonempty::{NonBlank, NonEmptyVec};
use crate::domain::shelf::artifact::{ArtifactHash, ContentAddress, InterpretationVersion};
use crate::domain::shelf::drift::WayOut;
use crate::domain::shelf::freshness::{Cause, Freshness, Standing};
use crate::domain::shelf::ledger::{
    Candidates, Declared, KeptStale, NotComparedWhy, PinRaise, Record, RecordProblem,
    SameMeaningRefusal, SpaceRaise,
};
use crate::domain::shelf::lookup::Reference;
use crate::domain::shelf::snapshot::{ItemKind, Retrieval};

use super::fake_tests::{
    FakeShelf, aname, block_on, docid, fake_address, file_space, fr, path, sp_tested,
};
use super::ports::{ShelfPort, UnreadableRecord, UnreadableWhy};
use super::{
    DeclarationCheck, ErrorClass, JudgeRequest, Judgement, ReinterpretMode, ReinterpretRequest,
    SameMeaningAbout, SameMeaningRun, SameSubjects, ShelfApp, ShelfError,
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
            amendment: None,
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
    block_on(app.judge_all(NonEmptyVec::new(approve("FR-1"), vec![approve("SP-2")]))).unwrap();
    app
}

fn reinterpretable(app: &ShelfApp<FakeShelf>) -> usize {
    candidates(app).same
}

fn candidates(app: &ShelfApp<FakeShelf>) -> Candidates {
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
        mode: ReinterpretMode::Write,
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
    refused(block_on(app.judge_all(NonEmptyVec::new(approve("FR-1"), Vec::new()))).map(drop));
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
        amendment: None,
    };
    match block_on(app.judge_all(NonEmptyVec::new(again, Vec::new()))) {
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
        amendment: None,
    };
    block_on(app.judge_all(NonEmptyVec::new(again, Vec::new()))).unwrap();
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
    let raised = block_on(app.reinterpret(reinterpret_all())).unwrap().raised;
    assert_eq!(raised.len(), 1, "{raised:?}");
    assert_eq!(raised[0].subject, docid(2));
    // The space of the pin is raised: the declaration and its record of hashes.
    assert!(matches!(raised[0].declared, Declared::WithHashes(..)));
    assert_eq!(app.ports().record_count(), before + 2);
    assert_eq!(reinterpretable(&app), 0);

    // Nothing more to raise: nothing is written.
    let none = block_on(app.reinterpret(reinterpret_all())).unwrap();
    assert!(none.raised.is_empty());
    assert_eq!(app.ports().record_count(), before + 2);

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
        block_on(app.reinterpret(reinterpret_all()))
            .unwrap()
            .raised
            .len(),
        1
    );
    // A build that knows only the first version reads the pin as raised past it.
    space_at(&app, 1);
    assert!(matches!(
        block_on(app.stale()),
        Err(ShelfError::NewerInterpretation(_))
    ));
}

/// FR-1, and SP-2 on it tested by `tests/a.rs`, both approved with the space `file` at
/// version 1, a space whose hash depends on its version and keeps version 1; then the
/// space is at version 2, under which the hash of the same content differs.
fn raised_space() -> ShelfApp<FakeShelf> {
    raised_space_addressed(true)
}

/// [`raised_space`], with the fake giving an address of each content (`addressed`) or
/// none.
fn raised_space_addressed(addressed: bool) -> ShelfApp<FakeShelf> {
    let mut fake = FakeShelf::new().with_files(vec![
        fr(1, "slow", &[]),
        sp_tested(2, "cache", &["FR-1"], &["tests/a.rs"]),
    ]);
    fake.versioned = addressed;
    fake.put_file("tests/a.rs", b"assert!(fast);\n");
    fake.read_by_version(&file_space(), &[v(1)]);
    let mut app = ShelfApp::new(fake);
    space_at(&app, 1);
    block_on(app.judge_all(NonEmptyVec::new(approve("FR-1"), vec![approve("SP-2")]))).unwrap();
    space_at(&app, 2);
    app
}

fn dry_run() -> ReinterpretRequest {
    ReinterpretRequest {
        mode: ReinterpretMode::DryRun,
        ..reinterpret_all()
    }
}

fn is_stale(app: &ShelfApp<FakeShelf>) -> bool {
    block_on(app.stale())
        .unwrap()
        .entries
        .iter()
        .any(|e| e.row.id == docid(2))
}

fn warnings(app: &ShelfApp<FakeShelf>) -> usize {
    match block_on(app.books_check()).unwrap().declaration {
        DeclarationCheck::Checked {
            reinterpretation_warnings,
            ..
        } => reinterpretation_warnings.len(),
        DeclarationCheck::SchemaInvalid(problems) => {
            panic!("the declaration is sound: {problems:?}")
        }
    }
}

#[test]
fn a_pin_of_a_kept_version_is_raised_by_its_content_under_it_and_a_dry_run_writes_nothing() {
    let mut app = raised_space();
    assert!(
        causes_of_sp_2(&app).iter().any(|c| matches!(
            c,
            Cause::ArtifactReinterpreted {
                way_out: WayOut::Reinterpret,
                ..
            }
        )),
        "{:?}",
        causes_of_sp_2(&app)
    );
    assert_eq!(
        candidates(&app),
        Candidates {
            same: 0,
            to_check: 1
        }
    );

    // The dry run asks who acts and makes the records, and writes none.
    let before = app.ports().record_count();
    let asked = app.ports().names_asked().0;
    let dry = block_on(app.reinterpret(dry_run())).unwrap();
    assert_eq!(dry.mode, ReinterpretMode::DryRun);
    assert_eq!(app.ports().record_count(), before);
    assert!(app.ports().names_asked().0 > asked);
    assert_eq!(dry.raised.len(), 1, "{dry:?}");
    assert!(dry.kept.is_empty(), "{dry:?}");
    match &dry.raised[0].declared {
        Declared::WithHashes(_, hashes) => assert_eq!(hashes.pins().len(), 1),
        other => panic!("a declaration with its hashes, got {other:?}"),
    }
    assert!(dry.raised[0].raised.iter().any(|raise| matches!(
        raise,
        PinRaise::ArtifactSpace {
            raise: SpaceRaise::SameUnderEarlier { version, .. },
            ..
        } if *version == v(1)
    )));

    // The run that writes decides the same, and writes the record of hashes first.
    let written = block_on(app.reinterpret(reinterpret_all())).unwrap();
    assert_eq!(written.mode, ReinterpretMode::Write);
    assert_eq!(written.raised[0].raised, dry.raised[0].raised);
    assert_eq!(app.ports().record_count(), before + 2);
    {
        let records = app.ports().records.lock().unwrap();
        assert!(matches!(
            records[records.len() - 2],
            Record::ReinterpretedHashes(_)
        ));
        assert!(matches!(
            records[records.len() - 1],
            Record::Reinterpreted(_)
        ));
    }
    assert!(!is_stale(&app));
    assert_eq!(warnings(&app), 0);

    // Raised, an edit is an edit.
    app.ports().put_file("tests/a.rs", b"assert!(slow);\n");
    assert!(
        causes_of_sp_2(&app)
            .iter()
            .any(|c| matches!(c, Cause::ArtifactChanged { .. }))
    );
}

#[test]
fn a_content_changed_since_the_approval_is_left_stale_with_why() {
    let mut app = raised_space();
    app.ports().put_file("tests/a.rs", b"assert!(slow);\n");
    let before = app.ports().record_count();
    let answer = block_on(app.reinterpret(reinterpret_all())).unwrap();
    assert!(answer.raised.is_empty(), "{answer:?}");
    assert_eq!(answer.kept.len(), 1, "{answer:?}");
    assert_eq!(answer.kept[0].subject, docid(2));
    assert_eq!(
        answer.kept[0].why,
        KeptStale::EarlierDiffers { version: v(1) }
    );
    assert_eq!(app.ports().record_count(), before);
    assert!(is_stale(&app));
}

#[test]
fn only_judge_reinterpret_reads_under_an_earlier_version_and_its_failure_stops_it() {
    let mut app = raised_space();
    *app.ports().earlier_failing.lock().unwrap() = Some("the earlier reading failed");
    block_on(app.books_check()).unwrap();
    block_on(app.stale()).unwrap();
    assert_eq!(app.ports().earlier_asked(), 0);
    let before = app.ports().record_count();
    match block_on(app.reinterpret(reinterpret_all())) {
        Err(ShelfError::Port {
            port: ShelfPort::Earlier,
            ..
        }) => {}
        other => panic!("the earlier port's failure, got {other:?}"),
    }
    assert_eq!(app.ports().earlier_asked(), 1);
    assert_eq!(app.ports().record_count(), before);
}

/// What the approval of SP-2 is read as having seen of `tests/a.rs`: the address of
/// its item, its hash, what `get --approved` reads back of it, and whether `diff`
/// reads back the same.
fn approved_artifact(
    app: &ShelfApp<FakeShelf>,
) -> (
    Option<ContentAddress>,
    Option<ArtifactHash>,
    Retrieval,
    bool,
) {
    let approved = block_on(app.show_approved(&r("SP-2"))).unwrap();
    let item = approved
        .items
        .iter()
        .find(|item| matches!(item.item.kind(), ItemKind::Artifact(_)))
        .expect("the item of tests/a.rs");
    let ItemKind::Artifact(read) = item.item.kind() else {
        panic!("an artifact");
    };
    let diff = block_on(app.diff(&r("SP-2"))).unwrap();
    let in_diff = diff.items.iter().any(|one| one.approved == item.retrieval);
    (
        item.item.address().cloned(),
        read.seen().state().hash().copied(),
        item.retrieval.clone(),
        in_diff,
    )
}

#[test]
fn a_raised_pin_is_read_back_by_the_address_of_its_content_under_the_version_raised_to() {
    let framed = |version: u32| {
        let mut bytes = format!("v{version}\n").into_bytes();
        bytes.extend_from_slice(b"assert!(fast);\n");
        bytes
    };
    // `now`: the hash and the address under version 2, never version 1's address.
    let mut app = raised_space();
    block_on(app.reinterpret(reinterpret_all())).unwrap();
    let under_2 = framed(2);
    app.ports()
        .committed
        .lock()
        .unwrap()
        .insert(fake_address(&under_2), under_2.clone());
    let (address, hash, retrieval, in_diff) = approved_artifact(&app);
    assert_eq!(address, Some(fake_address(&under_2)));
    assert_eq!(hash, Some(ArtifactHash::of_content(&under_2)));
    assert_eq!(retrieval, Retrieval::Read(under_2));
    assert!(in_diff);

    // A reading that gives no address: nothing to read back.
    let mut app = raised_space_addressed(false);
    block_on(app.reinterpret(reinterpret_all())).unwrap();
    let (address, hash, retrieval, _) = approved_artifact(&app);
    assert_eq!(address, None);
    assert_eq!(hash, Some(ArtifactHash::of_content(&framed(2))));
    assert_eq!(retrieval, Retrieval::NoAddress);

    // `pinned`: the pin's own hash and address.
    let mut app = approved_at(1);
    space_at(&app, 2);
    block_on(app.reinterpret(reinterpret_all())).unwrap();
    let (address, hash, _, _) = approved_artifact(&app);
    assert_eq!(address, Some(fake_address(b"assert!(fast);\n")));
    assert_eq!(hash, Some(ArtifactHash::of_content(b"assert!(fast);\n")));
}

#[test]
fn no_command_but_judge_reinterpret_reads_under_an_earlier_version() {
    let mut app = raised_space();
    *app.ports().earlier_failing.lock().unwrap() = Some("the earlier reading failed");
    block_on(app.status()).unwrap();
    app.ports().put_file("tests/a.rs", b"assert!(slow);\n");
    block_on(app.same_meaning(SameMeaningRun {
        subjects: SameSubjects::Each(NonEmptyVec::new(
            SameMeaningAbout::Artifact(aname("tests/a.rs")),
            Vec::new(),
        )),
        reason: NonBlank::new("renamed").unwrap(),
        by: Default::default(),
    }))
    .unwrap_err();
    assert_eq!(app.ports().earlier_asked(), 0);
}

#[test]
fn judge_reinterpret_raises_and_keeps_the_pins_of_the_documents_named_alone() {
    let fake = FakeShelf::new().with_files(vec![
        fr(1, "slow", &[]),
        sp_tested(2, "cache", &["FR-1"], &["tests/a.rs"]),
        sp_tested(3, "store", &["FR-1"], &["tests/b.rs"]),
    ]);
    fake.put_file("tests/a.rs", b"assert!(fast);\n");
    fake.put_file("tests/b.rs", b"assert!(kept);\n");
    fake.read_by_version(&file_space(), &[v(1)]);
    let mut app = ShelfApp::new(fake);
    space_at(&app, 1);
    block_on(app.judge_all(NonEmptyVec::new(
        approve("FR-1"),
        vec![approve("SP-2"), approve("SP-3")],
    )))
    .unwrap();
    space_at(&app, 2);
    // SP-3's test changed: left stale when every document is asked.
    app.ports().put_file("tests/b.rs", b"assert!(lost);\n");
    let all = block_on(app.reinterpret(dry_run())).unwrap();
    assert_eq!(
        all.kept.iter().map(|kept| kept.subject).collect::<Vec<_>>(),
        [docid(3)]
    );

    let named = block_on(app.reinterpret(ReinterpretRequest {
        references: vec![r("SP-2")],
        ..dry_run()
    }))
    .unwrap();
    assert_eq!(
        named
            .raised
            .iter()
            .map(|one| one.subject)
            .collect::<Vec<_>>(),
        [docid(2)]
    );
    assert!(named.kept.is_empty(), "{named:?}");
}

#[test]
fn a_run_that_stopped_with_one_of_the_pair_is_made_whole_by_judge_reinterpret() {
    // The record of hashes alone (the run stopped before the declaration).
    let mut app = raised_space();
    let dry = block_on(app.reinterpret(dry_run())).unwrap();
    let Declared::WithHashes(declaration, hashes) = dry.raised[0].declared.clone() else {
        panic!("a declaration with its hashes");
    };
    app.ports()
        .records
        .lock()
        .unwrap()
        .push(Record::ReinterpretedHashes(hashes.clone()));
    assert!(is_stale(&app));
    assert_eq!(warnings(&app), 0);
    let settled = block_on(app.get(&r("SP-2"))).unwrap().settled;
    assert_eq!(
        settled,
        vec![
            crate::domain::shelf::ledger::SettledReinterpretation::Unused {
                record: hashes.id()
            }
        ]
    );
    block_on(app.reinterpret(reinterpret_all())).unwrap();
    assert!(!is_stale(&app));

    // The declaration alone (its record of hashes lost): check warns, the pin stays of
    // the earlier version, and a new pair settles the old declaration.
    let mut app = raised_space();
    app.ports()
        .records
        .lock()
        .unwrap()
        .push(Record::Reinterpreted(declaration.clone()));
    assert!(is_stale(&app));
    assert_eq!(warnings(&app), 1);
    // A dry run takes the identities the lost run took, so the pair written next is
    // later in the order of the records than the declaration left alone.
    block_on(app.reinterpret(dry_run())).unwrap();
    let written = block_on(app.reinterpret(reinterpret_all())).unwrap();
    let Declared::WithHashes(by, _) = &written.raised[0].declared else {
        panic!("a declaration with its hashes");
    };
    assert!(!is_stale(&app));
    assert_eq!(warnings(&app), 0);
    assert_eq!(
        block_on(app.get(&r("SP-2"))).unwrap().settled,
        vec![
            crate::domain::shelf::ledger::SettledReinterpretation::Superseded {
                declaration: declaration.id(),
                by: by.id(),
            }
        ]
    );
}

#[test]
fn an_edit_of_a_pin_of_an_older_version_cannot_be_declared_to_keep_the_meaning() {
    let mut app = approved_at(1);
    space_at(&app, 2);
    app.ports().put_file("tests/a.rs", b"assert!(slow);\n");
    let before = app.ports().record_count();
    let err = block_on(app.same_meaning(SameMeaningRun {
        subjects: SameSubjects::Each(NonEmptyVec::new(
            SameMeaningAbout::Artifact(aname("tests/a.rs")),
            Vec::new(),
        )),
        reason: NonBlank::new("renamed").unwrap(),
        by: Default::default(),
    }))
    .unwrap_err();
    // The space keeps no earlier version: mend it, or approve again.
    assert!(
        matches!(
            &err,
            ShelfError::SameMeaningRefused(SameMeaningRefusal::NotComparedNow {
                why: NotComparedWhy::Reinterpreted {
                    way_out: WayOut::ApproveAgain
                },
                ..
            })
        ),
        "{err:?}"
    );
    assert!(
        refused(&err).contains("mend that, or approve again"),
        "{err:?}"
    );
    assert_eq!(err.class(), ErrorClass::Request);
    assert_eq!(app.ports().record_count(), before);

    // A space that keeps the version the pin was made under points at
    // `judge reinterpret`.
    let mut app = raised_space();
    app.ports().put_file("tests/a.rs", b"assert!(slow);\n");
    let err = block_on(app.same_meaning(SameMeaningRun {
        subjects: SameSubjects::Each(NonEmptyVec::new(
            SameMeaningAbout::Artifact(aname("tests/a.rs")),
            Vec::new(),
        )),
        reason: NonBlank::new("renamed").unwrap(),
        by: Default::default(),
    }))
    .unwrap_err();
    assert!(
        matches!(
            &err,
            ShelfError::SameMeaningRefused(SameMeaningRefusal::NotComparedNow {
                why: NotComparedWhy::Reinterpreted {
                    way_out: WayOut::Reinterpret
                },
                ..
            })
        ),
        "{err:?}"
    );
    assert!(
        refused(&err).contains("run `whyshelf judge reinterpret --dry-run`"),
        "{err:?}"
    );
    assert!(!refused(&err).contains("approve again"), "{err:?}");
}

/// The words of the refusal of a declaration of the same meaning.
fn refused(err: &ShelfError) -> String {
    match err {
        ShelfError::SameMeaningRefused(refusal) => refusal.to_string(),
        other => panic!("a refusal of the same meaning, got {other:?}"),
    }
}
