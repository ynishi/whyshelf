//! Tests of what the store of content by address tells a run, over the in-memory fake:
//! a reading command carries the notice of every answer it read, merged by the one
//! rule, beside an answer that is as it would be without it; and `judge approve` stops
//! at a refusal before it asks for the revision or writes, while `deny` writes.

use std::collections::{BTreeMap, BTreeSet};

use crate::domain::nonempty::{NonBlank, NonEmptyVec};
use crate::domain::shelf::artifact::NameListing;
use crate::domain::shelf::build::DocReading;
use crate::domain::shelf::lookup::Reference;
use crate::domain::shelf::schema::{BookName, CoverDecl};
use crate::domain::shelf::snapshot::Retrieval;
use crate::domain::shelf::store::{StoreAnswer, StoreNotice, StoreRefusal, StoreWithheld};
use crate::domain::shelf::vocabulary_use::VocabularyAsk;

use super::fake_tests::{
    FakeBefore, FakeShelf, aname, block_on, decls, file, file_space, fr, other_space, path,
    sp_tested,
};
use super::{CoverReport, DeclarationCheck, JudgeRequest, Judgement, ShelfApp, ShelfError};

fn r(text: &str) -> Reference {
    text.parse().unwrap()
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

fn refusal(words: &str) -> StoreRefusal {
    StoreRefusal::new(NonBlank::new(words).unwrap())
}

fn refused(words: &str) -> StoreNotice {
    StoreNotice::Refused(refusal(words))
}

fn withheld(why: &str) -> StoreWithheld {
    StoreWithheld::new(NonBlank::new(why).unwrap())
}

/// FR-1, and SP-2 grounded in it and tested by `src/a.rs`.
fn docs() -> Vec<DocReading> {
    vec![
        fr(1, "slow", &[]),
        sp_tested(2, "cache", &["FR-1"], &["src/a.rs"]),
    ]
}

/// [`docs`], with `src/a.rs` there and committed at `r1`.
fn app() -> ShelfApp<FakeShelf> {
    let fake = FakeShelf::new().with_files(docs());
    fake.put_file("src/a.rs", b"one");
    fake.commit("r1");
    ShelfApp::new(fake)
}

/// [`app`], with SP-2 approved.
fn approved() -> ShelfApp<FakeShelf> {
    let mut app = app();
    block_on(app.judge_all(NonEmptyVec::new(approve("SP-2"), Vec::new()))).unwrap();
    app
}

/// The next reading of the artifacts tells `notice`: the one a load makes first.
fn tell_at_the_next_reading(app: &ShelfApp<FakeShelf>, notice: StoreNotice) {
    let next = app.ports().artifact_read_count() + 1;
    app.ports().tell_at_resolve(next, notice);
}

// The reading commands.

#[test]
fn a_refused_load_leaves_the_rows_and_the_health_as_they_are_and_tells_the_run() {
    let app = approved();
    let quiet = block_on(app.status()).unwrap();
    assert_eq!(quiet.notice, StoreNotice::Quiet);
    tell_at_the_next_reading(&app, refused("fatal: cannot read"));
    let told = block_on(app.status()).unwrap();
    assert_eq!(told.notice, refused("fatal: cannot read"));
    assert_eq!(told.rows, quiet.rows);
    assert_eq!(told.health, quiet.health);
    assert_eq!(told.names, quiet.names);
}

/// What a reading command tells: the notice of its report.
type Told = fn(&ShelfApp<FakeShelf>) -> StoreNotice;

#[test]
fn every_reading_report_carries_the_notice_of_its_load() {
    let cases: [(&str, Told); 14] = [
        ("status", |app| block_on(app.status()).unwrap().notice),
        ("vocabulary", |app| {
            block_on(app.vocabulary(&VocabularyAsk::default()))
                .unwrap()
                .notice
        }),
        ("get", |app| block_on(app.get(&r("SP-2"))).unwrap().notice),
        ("trace", |app| {
            block_on(app.trace(&r("SP-2"))).unwrap().notice
        }),
        ("reach", |app| {
            block_on(app.reach(&NonEmptyVec::new(r("SP-2"), vec![])))
                .unwrap()
                .notice
        }),
        ("stale", |app| block_on(app.stale()).unwrap().notice),
        ("stats", |app| block_on(app.stats(None)).unwrap().notice),
        ("book links", |app| {
            block_on(app.book_links(&BookName::new("spec").unwrap()))
                .unwrap()
                .notice
        }),
        ("moves", |app| block_on(app.moves()).unwrap().notice),
        ("doctor", |app| block_on(app.doctor()).unwrap().notice),
        ("get --approved", |app| {
            block_on(app.show_approved(&r("SP-2"))).unwrap().notice
        }),
        ("diff", |app| block_on(app.diff(&r("SP-2"))).unwrap().notice),
        ("check", |app| {
            match block_on(app.books_check()).unwrap().declaration {
                DeclarationCheck::Checked { notice, .. } => notice,
                other => panic!("{other:?}"),
            }
        }),
        ("cover", |app| match block_on(app.cover(None)).unwrap() {
            CoverReport::Covered { notice, .. } => notice,
            other => panic!("{other:?}"),
        }),
    ];
    for (command, told) in cases {
        let app = approved();
        assert_eq!(told(&app), StoreNotice::Quiet, "{command}");
        tell_at_the_next_reading(&app, refused("fatal: cannot read"));
        assert_eq!(told(&app), refused("fatal: cannot read"), "{command}");
    }
}

/// The fake's books with a link `cases` of the spec to the space `other`, covering
/// `src/**`; SP-3 names nothing through it, and `other` lists `src/z.rs::t`.
fn app_covering() -> ShelfApp<FakeShelf> {
    let mut covering = decls();
    let spec = covering.iter_mut().find(|b| b.name == "spec").unwrap();
    let mut cases = spec
        .links
        .iter()
        .find(|l| l.name == "tests")
        .unwrap()
        .clone();
    cases.name = "cases".to_owned();
    cases.space = Some("other".to_owned());
    cases.cover = Some(CoverDecl::Table {
        strength: None,
        include: vec!["src/**".to_owned()],
        exclude: Vec::new(),
        parts: None,
        where_: Vec::new(),
    });
    spec.links.push(cases);
    let fake = FakeShelf::new().with_files(vec![file("specs/sp-3.md", 3, "SP-3", "t", &[])]);
    *fake.decls.lock().unwrap() = covering;
    fake.list_names(
        &other_space(),
        NameListing::All(BTreeSet::from([aname("src/z.rs::t")])),
    );
    ShelfApp::new(fake)
}

#[test]
fn cover_merges_the_notice_of_a_listing() {
    let app = app_covering();
    app.ports()
        .tell_at_list(&other_space(), refused("fatal: cannot list"));
    let CoverReport::Covered { notice, .. } = block_on(app.cover(None)).unwrap() else {
        panic!("the declaration is sound");
    };
    assert_eq!(notice, refused("fatal: cannot list"));
}

/// [`approved`], and `src/a.rs` gone since.
fn gone() -> ShelfApp<FakeShelf> {
    let app = approved();
    app.ports().remove_file("src/a.rs");
    app
}

#[test]
fn moves_tells_a_refusal_met_only_by_the_pinned_names() {
    let app = gone();
    // The load reads first, and tells nothing; the pinned names are read next.
    let load = app.ports().artifact_read_count() + 1;
    app.ports()
        .tell_at_resolve(load + 1, refused("fatal: pinned"));
    let report = block_on(app.moves()).unwrap();
    assert_eq!(report.notice, refused("fatal: pinned"));
}

#[test]
fn moves_tells_a_refusal_met_only_by_a_suggestion() {
    let app = gone();
    app.ports()
        .tell_at_suggest(&file_space(), refused("fatal: suggested"));
    let report = block_on(app.moves()).unwrap();
    assert_eq!(app.ports().suggest_asked().len(), 1);
    assert_eq!(report.notice, refused("fatal: suggested"));
}

#[test]
fn doctor_tells_a_refusal_met_only_by_the_listing_of_a_file() {
    // A link `cases` to `other`, which lists any file the link to the files names.
    let mut books = decls();
    let spec = books.iter_mut().find(|b| b.name == "spec").unwrap();
    let mut cases = spec
        .links
        .iter()
        .find(|l| l.name == "tests")
        .unwrap()
        .clone();
    cases.name = "cases".to_owned();
    cases.space = Some("other".to_owned());
    spec.links.push(cases);
    let fake = FakeShelf::new().with_files(docs());
    *fake.decls.lock().unwrap() = books;
    fake.put_file("src/a.rs", b"one");
    fake.list_names(
        &other_space(),
        NameListing::All(BTreeSet::from([aname("src/a.rs::one")])),
    );
    fake.tell_at_list(&other_space(), refused("fatal: listed"));
    let app = ShelfApp::new(fake);
    let report = block_on(app.doctor()).unwrap();
    assert!(!app.ports().listed().is_empty());
    assert_eq!(report.notice, refused("fatal: listed"));
}

#[test]
fn diff_tells_a_refusal_met_only_by_the_artifacts_now() {
    let app = approved();
    // The load reads first, and tells nothing; the artifacts now are read next.
    let load = app.ports().artifact_read_count() + 1;
    app.ports().tell_at_resolve(load + 1, refused("fatal: now"));
    let report = block_on(app.diff(&r("SP-2"))).unwrap();
    assert_eq!(report.notice, refused("fatal: now"));
}

#[test]
fn approved_content_the_store_refused_is_not_readable_and_tells_why() {
    let app = approved();
    app.ports()
        .answer_read_back(StoreAnswer::Refused(refusal("error: unable to unpack")));
    let report = block_on(app.show_approved(&r("SP-2"))).unwrap();
    assert_eq!(report.notice, refused("error: unable to unpack"));
    assert!(!report.items.is_empty());
    for item in &report.items {
        assert!(
            matches!(
                item.retrieval,
                Retrieval::AddressNotReadable(_) | Retrieval::NoAddress
            ),
            "{:?}",
            item.retrieval
        );
    }
    assert!(
        report
            .items
            .iter()
            .any(|item| matches!(item.retrieval, Retrieval::AddressNotReadable(_)))
    );
}

#[test]
fn contrast_tells_one_notice_for_two_sides() {
    let app = approved();
    *app.ports().before.lock().unwrap() = Some(FakeBefore {
        decl: None,
        readings: docs(),
        records: Vec::new(),
        files: BTreeMap::from([(path("src/a.rs"), b"one".to_vec())]),
    });
    // The end before is read first, then the end after.
    let before = app.ports().artifact_read_count() + 1;
    app.ports()
        .tell_at_resolve(before, refused("fatal: before"));
    app.ports()
        .tell_at_resolve(before + 1, refused("fatal: after"));
    let report = block_on(app.contrast()).unwrap();
    assert_eq!(report.notice, refused("fatal: before"));
}

#[test]
fn books_check_carries_the_notice_of_its_load() {
    let app = approved();
    tell_at_the_next_reading(&app, refused("fatal: cannot read"));
    let DeclarationCheck::Checked { notice, .. } = block_on(app.books_check()).unwrap().declaration
    else {
        panic!("the declaration is sound");
    };
    assert_eq!(notice, refused("fatal: cannot read"));
}

// `judge`.

#[test]
fn judge_approve_stops_at_a_refused_address_and_asks_no_revision() {
    let mut app = app();
    app.ports()
        .answer_doc_addresses(StoreAnswer::Refused(refusal("fatal: dubious")));
    let err = block_on(app.judge_all(NonEmptyVec::new(approve("SP-2"), Vec::new()))).unwrap_err();
    assert!(
        matches!(&err, ShelfError::StoreRefused(r) if *r == refusal("fatal: dubious")),
        "{err:?}"
    );
    assert_eq!(app.ports().revision_ask_count(), 0);
    assert_eq!(app.ports().record_count(), 0);
}

#[test]
fn judge_approve_stops_at_a_refused_load() {
    let mut app = app();
    tell_at_the_next_reading(&app, refused("fatal: dubious"));
    let err = block_on(app.judge_all(NonEmptyVec::new(approve("SP-2"), Vec::new()))).unwrap_err();
    assert!(
        matches!(&err, ShelfError::StoreRefused(r) if *r == refusal("fatal: dubious")),
        "{err:?}"
    );
    assert_eq!(app.ports().record_count(), 0);
}

#[test]
fn judge_approve_writes_without_an_address_held_back() {
    let mut app = app();
    app.ports()
        .answer_doc_addresses(StoreAnswer::Withheld(withheld("a driver")));
    block_on(app.judge_all(NonEmptyVec::new(approve("SP-2"), Vec::new()))).unwrap();
    assert_eq!(app.ports().record_count(), 1);
}

#[test]
fn judge_deny_writes_though_the_store_refused() {
    let mut app = app();
    tell_at_the_next_reading(&app, refused("fatal: dubious"));
    app.ports()
        .answer_doc_addresses(StoreAnswer::Refused(refusal("fatal: dubious")));
    block_on(app.judge(JudgeRequest {
        judgement: Judgement::Deny { reason: None },
        reference: r("SP-2"),
        by: Default::default(),
    }))
    .unwrap();
    assert_eq!(app.ports().record_count(), 1);
}
