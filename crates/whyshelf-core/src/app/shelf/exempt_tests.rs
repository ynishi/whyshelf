//! Tests of `exempt` over the in-memory fake: an exemption under a `true` cover makes
//! `check` clean and is listed apart; a run of several is written whole; a refusal
//! writes nothing; a link added later makes the exemption unneeded; `withdraw` takes
//! it back; an artifact's name is taken for a part only as the cover reads the
//! listing.

use std::collections::BTreeSet;

use crate::domain::actor::{Actor, Attribution};
use crate::domain::nonempty::{NonBlank, NonEmptySet, NonEmptyVec};
use crate::domain::shelf::artifact::{ListingPart, NameListing, PartRead, Space};
use crate::domain::shelf::build::DocReading;
use crate::domain::shelf::exemption::{CoverMiss, ExemptRefusal, Unneeded};
use crate::domain::shelf::freshness::Notice;
use crate::domain::shelf::ledger::{Exempt, ExemptOf, JudgedAt, JudgementId, Record, RecordAbout};
use crate::domain::shelf::lookup::Reference;
use crate::domain::shelf::schema::{BookName, CoverDecl, CoverSeverity, EntryName, PartsDecl};
use crate::domain::shelf::settle::{ExemptTarget, Settlement, WithdrawTargets};

use super::fake_tests::{
    FakeShelf, aname, artifact, block_on, decls, docid, eid, file, file_space, fr, other_space,
    reason, sp,
};
use super::{
    BooksCheck, DeclarationCheck, ErrorClass, ExemptAsk, ExemptRequest, JudgeRequest, Judgement,
    ShelfApp, ShelfError, SurplusWithdrawn, WithdrawRequest, WithdrawSurplusRequest,
};

/// The fake's books with `cover = true` on the spec's `grounds`, over these files.
fn app(files: Vec<DocReading>) -> ShelfApp<FakeShelf> {
    let mut covering = decls();
    covering
        .iter_mut()
        .find(|b| b.name == "spec")
        .and_then(|b| b.links.iter_mut().find(|l| l.name == "grounds"))
        .expect("the fake declares it")
        .cover = Some(CoverDecl::Truth(true));
    let fake = FakeShelf::new().with_files(files);
    *fake.decls.lock().unwrap() = covering;
    ShelfApp::new(fake)
}

/// FR-1 grounded by SP-3; FR-2 and FR-4 alone.
fn two_alone() -> ShelfApp<FakeShelf> {
    app(vec![
        fr(1, "grounded", &[]),
        fr(2, "kept", &[]),
        fr(4, "also kept", &[]),
        sp(3, "cache", &["FR-1"]),
    ])
}

fn exempt_from(reference: &str, book: &str, link: &str) -> ExemptRequest {
    ExemptRequest {
        subject: ExemptAsk::Doc(reference.parse::<Reference>().unwrap()),
        book: BookName::new(book).unwrap(),
        link: EntryName::new(link).unwrap(),
        reason: NonBlank::new("kept on purpose").unwrap(),
        by: Default::default(),
    }
}

fn exempt(reference: &str) -> ExemptRequest {
    exempt_from(reference, "spec", "grounds")
}

fn check(app: &ShelfApp<FakeShelf>) -> BooksCheck {
    block_on(app.books_check()).unwrap()
}

#[test]
fn an_exemption_under_a_true_cover_makes_check_clean_and_is_listed_apart() {
    let mut app = two_alone();
    let before = check(&app);
    assert!(!before.is_clean());

    let done = block_on(app.exempt(vec![exempt("FR-2"), exempt("FR-4")])).unwrap();
    assert_eq!(done.len(), 2);
    assert_eq!(app.ports().append_count(), 2);
    assert_eq!(done[0].doc(), Some(docid(2)));
    assert_eq!(
        done[0].key.as_ref().map(ToString::to_string).as_deref(),
        Some("finding:FR-2")
    );
    assert_eq!(done[0].record.actor().as_str(), "alice");
    assert_eq!(done[0].record.at().millis(), 1000);
    assert_eq!(
        app.ports().records(),
        done.iter()
            .map(|d| Record::Exempt(d.record.clone()))
            .collect::<Vec<_>>()
    );

    let after = check(&app);
    assert!(after.is_clean(), "{after:?}");
    let DeclarationCheck::Checked {
        uncovered,
        exempt,
        unneeded,
        ..
    } = &after.declaration
    else {
        panic!("the declaration is sound");
    };
    assert!(uncovered.is_empty(), "{uncovered:?}");
    assert!(unneeded.is_empty(), "{unneeded:?}");
    let listed: Vec<_> = exempt.iter().map(|e| (e.doc, e.severity)).collect();
    assert_eq!(
        listed,
        [
            (docid(2), CoverSeverity::Error),
            (docid(4), CoverSeverity::Error)
        ]
    );
    assert_eq!(exempt[0].record, done[0].record);
    assert_eq!(exempt[0].record.reason().as_str(), "kept on purpose");

    let row = block_on(app.get(&"FR-2".parse().unwrap())).unwrap().row;
    assert!(
        matches!(row.notices.as_slice(), [Notice::Exempt { exemption, .. }]
            if *exemption == done[0].record.id()),
        "{:?}",
        row.notices
    );
}

#[test]
fn a_refused_exemption_writes_nothing_of_its_run() {
    let mut app = two_alone();
    // The second names the first's document again: decided on what the first left,
    // it is a second exemption, refused, and the first is not written either.
    let err = block_on(app.exempt(vec![exempt("FR-2"), exempt("FR-2")])).unwrap_err();
    // Its id was never written, so the refusal names the run, not a record.
    let ShelfError::ExemptRefused(refusal) = &err else {
        panic!("refused: {err:?}");
    };
    assert!(
        matches!(refusal, ExemptRefusal::AlreadyExemptInRun { .. }),
        "{refusal:?}"
    );
    assert_eq!(
        refusal.to_string(),
        "an earlier exemption of this run already exempts it from spec.grounds"
    );
    assert_eq!(err.class(), ErrorClass::Request);
    assert_eq!(app.ports().append_count(), 0);

    // One written before the run is named by its id.
    let first = block_on(app.exempt(vec![exempt("FR-2")])).unwrap();
    let err = block_on(app.exempt(vec![exempt("FR-2")])).unwrap_err();
    assert!(
        matches!(
            &err,
            ShelfError::ExemptRefused(ExemptRefusal::AlreadyExempt { record, .. })
                if *record == first[0].record.id()
        ),
        "{err:?}"
    );
    app.ports().records.lock().unwrap().clear();
    *app.ports().appends.lock().unwrap() = 0;

    let err = block_on(app.exempt(vec![exempt("FR-4"), exempt_from("FR-2", "spec", "related")]))
        .unwrap_err();
    assert!(
        matches!(
            &err,
            ShelfError::ExemptRefused(ExemptRefusal::NotCovering {
                miss: CoverMiss::NoCover,
                ..
            })
        ),
        "{err:?}"
    );
    assert_eq!(err.class(), ErrorClass::Request);
    assert_eq!(app.ports().append_count(), 0);

    let err = block_on(app.exempt(vec![exempt("FR-9")])).unwrap_err();
    assert!(matches!(err, ShelfError::NotFound { .. }), "{err:?}");
    assert_eq!(app.ports().append_count(), 0);

    let err = block_on(app.exempt(Vec::new())).unwrap_err();
    assert!(matches!(err, ShelfError::NothingRequested), "{err:?}");
    assert_eq!(app.ports().record_count(), 0);
}

/// An exemption of `doc` from `spec.grounds` as merged branches can leave it.
fn written(n: u128, doc: u128) -> Record {
    Record::Exempt(Exempt::new(
        JudgementId::new(eid(n)),
        ExemptOf::new(
            docid(doc),
            BookName::new("spec").unwrap(),
            EntryName::new("grounds").unwrap(),
        ),
        Attribution::one(Actor::new("bob").unwrap()),
        JudgedAt::new(500),
        NonBlank::new("kept on a branch").unwrap(),
    ))
}

#[test]
fn two_exemptions_of_one_document_from_one_link_are_listed_as_repeated() {
    let app = two_alone();
    app.ports()
        .records
        .lock()
        .unwrap()
        .extend([written(7001, 2), written(7002, 2)]);
    let check = check(&app);
    let DeclarationCheck::Checked {
        exempt, repeated, ..
    } = &check.declaration
    else {
        panic!("the declaration is sound");
    };
    assert_eq!(exempt.len(), 2, "{exempt:?}");
    assert_eq!(repeated.len(), 1, "{repeated:?}");
    assert_eq!(repeated[0].doc, docid(2));
    assert_eq!(
        repeated[0].exemptions.iter().copied().collect::<Vec<_>>(),
        [JudgementId::new(eid(7001)), JudgementId::new(eid(7002))]
    );
    // It is a notice: the check is as the gaps make it (FR-4 is one, of `true`).
    assert!(!check.is_clean());
}

#[test]
fn an_exemption_unneeded_at_once_is_refused_and_writes_nothing() {
    let mut app = two_alone();
    // FR-1 is grounded by SP-3 now.
    let err = block_on(app.exempt(vec![exempt("FR-2"), exempt("FR-1")])).unwrap_err();
    let ShelfError::ExemptRefused(ExemptRefusal::Reached { by, .. }) = &err else {
        panic!("refused as reached: {err:?}");
    };
    assert_eq!(
        by.iter().map(ToString::to_string).collect::<Vec<_>>(),
        ["spec:SP-3"]
    );
    assert_eq!(err.class(), ErrorClass::Request);
    assert_eq!(app.ports().append_count(), 0);

    // FR-2 denied: no covering link expects it.
    block_on(app.judge_all(vec![JudgeRequest {
        judgement: Judgement::Deny { reason: None },
        reference: "FR-2".parse().unwrap(),
        by: Default::default(),
    }]))
    .unwrap();
    let appended = app.ports().append_count();
    let err = block_on(app.exempt(vec![exempt("FR-4"), exempt("FR-2")])).unwrap_err();
    assert!(
        matches!(
            &err,
            ShelfError::ExemptRefused(ExemptRefusal::DecidedAgainst { id, .. }) if *id == docid(2)
        ),
        "{err:?}"
    );
    assert_eq!(err.class(), ErrorClass::Request);
    assert_eq!(app.ports().append_count(), appended);
}

#[test]
fn an_exemption_is_unneeded_once_the_link_reaches_the_document() {
    let mut app = two_alone();
    let done = block_on(app.exempt(vec![exempt("FR-2"), exempt("FR-4")])).unwrap();
    app.ports().edit(sp(3, "cache", &["FR-1", "FR-2"]), 3);

    // An exemption not needed is a notice: it leaves the check clean.
    let after = check(&app);
    assert!(after.is_clean(), "{after:?}");
    let DeclarationCheck::Checked {
        uncovered,
        exempt,
        unneeded,
        ..
    } = &after.declaration
    else {
        panic!("the declaration is sound");
    };
    // FR-4 is still exempt; FR-2 is reached, and its exemption is not needed.
    assert!(uncovered.is_empty(), "{uncovered:?}");
    assert_eq!(exempt.iter().map(|e| e.doc).collect::<Vec<_>>(), [docid(4)]);
    assert_eq!(unneeded.len(), 1, "{unneeded:?}");
    assert_eq!(unneeded[0].doc, docid(2));
    assert_eq!(unneeded[0].record, done[0].record);
    assert!(
        matches!(&unneeded[0].why, Unneeded::Reached { by } if by.clone().into_vec() == [docid(3)]),
        "{:?}",
        unneeded[0].why
    );
}

#[test]
fn an_exemption_is_withdrawn_by_its_record_id() {
    let mut app = two_alone();
    let done = block_on(app.exempt(vec![exempt("FR-2"), exempt("FR-4")])).unwrap();
    let ids: Vec<JudgementId> = done.iter().map(|d| d.record.id()).collect();
    block_on(app.withdraw(WithdrawRequest {
        records: NonEmptySet::from_set(ids.into_iter().collect()).unwrap(),
        reason: NonBlank::new("to be grounded").unwrap(),
        by: Default::default(),
    }))
    .unwrap();
    let after = check(&app);
    assert!(!after.is_clean());
    let DeclarationCheck::Checked {
        uncovered,
        exempt: listed,
        ..
    } = &after.declaration
    else {
        panic!("the declaration is sound");
    };
    assert_eq!(uncovered.len(), 2, "{uncovered:?}");
    assert!(listed.is_empty(), "{listed:?}");
    // Withdrawn, the document may be exempted again.
    assert!(block_on(app.exempt(vec![exempt("FR-2")])).is_ok());
}

fn jid(n: u128) -> JudgementId {
    JudgementId::new(eid(n))
}

/// A `Withdraw` of the records `ids`, as a notice is given it.
fn withdraw_of(ids: &[u128]) -> Settlement {
    Settlement::Withdraw(WithdrawTargets::new(NonEmptySet::new(
        jid(ids[0]),
        ids.iter().map(|n| jid(*n)),
    )))
}

fn surplus_request() -> WithdrawSurplusRequest {
    WithdrawSurplusRequest {
        reason: NonBlank::new("nothing of them is to be looked at again").unwrap(),
        by: Default::default(),
    }
}

/// What `withdraw_surplus` withdrew: the exemptions, in the order told, and the
/// revocation that withdrew them.
fn withdrawn_ids(done: &SurplusWithdrawn) -> (JudgementId, Vec<JudgementId>) {
    let SurplusWithdrawn::Withdrawn {
        record, withdrawn, ..
    } = done
    else {
        panic!("something was withdrawn");
    };
    (
        *record,
        withdrawn.iter().map(|one| one.surplus.id()).collect(),
    )
}

/// The last record written: a revocation, with the records it withdraws.
fn last_revocation(app: &ShelfApp<FakeShelf>) -> (JudgementId, Vec<JudgementId>) {
    let last = app.ports().records().pop().expect("a record was written");
    let RecordAbout::Records(targets) = last.about() else {
        panic!("the last record is a revocation: {last:?}");
    };
    (last.id(), targets.iter().copied().collect())
}

#[test]
fn one_run_withdraws_what_needs_no_decision_and_leaves_what_a_person_is_to_look_at() {
    let mut app = two_alone();
    // 7001: FR-1 is grounded by SP-3, so its exemption is not needed: reached.
    // 7002 and 7003: two of FR-2, which nothing reaches. 7004: of a document no file
    // holds, which is for a person to look at. FR-4 is a gap.
    app.ports().records.lock().unwrap().extend([
        written(7001, 1),
        written(7002, 2),
        written(7003, 2),
        written(7004, 9),
    ]);

    // Each notice is given what can settle it.
    let before = check(&app);
    let DeclarationCheck::Checked {
        uncovered,
        unneeded,
        repeated,
        ..
    } = &before.declaration
    else {
        panic!("the declaration is sound");
    };
    let unneeded_next: Vec<(JudgementId, Vec<Settlement>)> = unneeded
        .iter()
        .map(|one| (one.record.id(), one.next.clone()))
        .collect();
    assert_eq!(
        unneeded_next,
        [
            (
                jid(7001),
                vec![withdraw_of(&[7001]), Settlement::WithdrawSurplus]
            ),
            // Not valid: named, and not withdrawn with the rest.
            (jid(7004), vec![withdraw_of(&[7004])]),
        ]
    );
    assert_eq!(repeated.len(), 1, "{repeated:?}");
    assert_eq!(
        repeated[0].next,
        [withdraw_of(&[7003]), Settlement::WithdrawSurplus]
    );
    assert_eq!(uncovered.len(), 1, "{uncovered:?}");
    assert_eq!(
        uncovered[0].next,
        [Settlement::Exempt(ExemptTarget::new(ExemptOf::new(
            docid(4),
            BookName::new("spec").unwrap(),
            EntryName::new("grounds").unwrap(),
        )))]
    );

    // One run, one revocation, of the two that need no decision.
    let appends = app.ports().append_count();
    let done = block_on(app.withdraw_surplus(surplus_request())).unwrap();
    let (record, ids) = withdrawn_ids(&done);
    assert_eq!(ids, [jid(7001), jid(7003)]);
    assert_eq!(app.ports().append_count(), appends + 1);
    assert_eq!(last_revocation(&app), (record, vec![jid(7001), jid(7003)]));

    // The next `check` says neither the reached one nor the repeated one; the one for a
    // person to look at is told still, and the one that stays exempts.
    let after = check(&app);
    let DeclarationCheck::Checked {
        unneeded,
        repeated,
        exempt,
        ..
    } = &after.declaration
    else {
        panic!("the declaration is sound");
    };
    assert_eq!(
        unneeded
            .iter()
            .map(|one| one.record.id())
            .collect::<Vec<_>>(),
        [jid(7004)]
    );
    assert!(repeated.is_empty(), "{repeated:?}");
    assert_eq!(
        exempt.iter().map(|e| e.record.id()).collect::<Vec<_>>(),
        [jid(7002)]
    );

    // Run again: nothing to withdraw is no error and writes nothing.
    let again = block_on(app.withdraw_surplus(surplus_request())).unwrap();
    assert_eq!(again, SurplusWithdrawn::Nothing);
    assert_eq!(app.ports().append_count(), appends + 1);
}

#[test]
fn of_two_exemptions_not_needed_for_a_reason_that_leaves_nothing_to_look_at_both_are_withdrawn() {
    let mut app = two_alone();
    // Both are of FR-1, which SP-3 grounds: reached.
    app.ports()
        .records
        .lock()
        .unwrap()
        .extend([written(7001, 1), written(7002, 1)]);

    let before = check(&app);
    let DeclarationCheck::Checked {
        unneeded, repeated, ..
    } = &before.declaration
    else {
        panic!("the declaration is sound");
    };
    // Each is surplus, the one that stays too: its notice has the run beside it.
    for (one, id) in unneeded.iter().zip([7001, 7002]) {
        assert_eq!(
            one.next,
            [withdraw_of(&[id]), Settlement::WithdrawSurplus],
            "{id}"
        );
    }
    assert_eq!(
        repeated[0].next,
        [withdraw_of(&[7001, 7002]), Settlement::WithdrawSurplus]
    );

    let done = block_on(app.withdraw_surplus(surplus_request())).unwrap();
    assert_eq!(withdrawn_ids(&done).1, [jid(7001), jid(7002)]);

    let after = check(&app);
    let DeclarationCheck::Checked {
        unneeded,
        repeated,
        exempt,
        ..
    } = &after.declaration
    else {
        panic!("the declaration is sound");
    };
    assert!(unneeded.is_empty(), "{unneeded:?}");
    assert!(repeated.is_empty(), "{repeated:?}");
    assert!(exempt.is_empty(), "{exempt:?}");
}

#[test]
fn of_exemptions_repeated_every_one_but_the_one_that_stays_is_withdrawn_whatever_they_read_as() {
    // Of a document no file holds: not valid, which a person is to look at, so the one
    // that stays is named by itself, and the other is withdrawn with the run.
    let mut app = two_alone();
    app.ports()
        .records
        .lock()
        .unwrap()
        .extend([written(7001, 9), written(7002, 9)]);
    let before = check(&app);
    let DeclarationCheck::Checked {
        unneeded, repeated, ..
    } = &before.declaration
    else {
        panic!("the declaration is sound");
    };
    let unneeded_next: Vec<(JudgementId, Vec<Settlement>)> = unneeded
        .iter()
        .map(|one| (one.record.id(), one.next.clone()))
        .collect();
    assert_eq!(
        unneeded_next,
        [
            (jid(7001), vec![withdraw_of(&[7001])]),
            (
                jid(7002),
                vec![withdraw_of(&[7002]), Settlement::WithdrawSurplus]
            ),
        ]
    );
    assert_eq!(
        repeated[0].next,
        [withdraw_of(&[7002]), Settlement::WithdrawSurplus]
    );
    let done = block_on(app.withdraw_surplus(surplus_request())).unwrap();
    assert_eq!(withdrawn_ids(&done).1, [jid(7002)]);
    let after = check(&app);
    let DeclarationCheck::Checked {
        unneeded, repeated, ..
    } = &after.declaration
    else {
        panic!("the declaration is sound");
    };
    assert_eq!(
        unneeded
            .iter()
            .map(|one| one.record.id())
            .collect::<Vec<_>>(),
        [jid(7001)]
    );
    assert!(repeated.is_empty(), "{repeated:?}");

    // Of an artifact the listing of which is not the whole: it cannot be told, and the
    // repeat is withdrawn all the same.
    let mut app = app_cases(NameListing::Some {
        found: BTreeSet::from([aname("src/z.rs::t")]),
        why: reason("cut at a bound"),
    });
    let of = ExemptOf::of_artifact(
        artifact(&other_space(), "src/b.rs"),
        BookName::new("spec").unwrap(),
        EntryName::new("cases").unwrap(),
    );
    let by_other = |n: u128| {
        Record::Exempt(Exempt::new(
            jid(n),
            of.clone(),
            Attribution::one(Actor::new("bob").unwrap()),
            JudgedAt::new(500),
            NonBlank::new("holds no test").unwrap(),
        ))
    };
    app.ports()
        .records
        .lock()
        .unwrap()
        .extend([by_other(7001), by_other(7002)]);
    let before = check(&app);
    let DeclarationCheck::Checked { artifacts, .. } = &before.declaration else {
        panic!("the declaration is sound");
    };
    assert!(artifacts.unneeded.is_empty(), "{:?}", artifacts.unneeded);
    assert_eq!(artifacts.repeated.len(), 1, "{:?}", artifacts.repeated);
    assert_eq!(
        artifacts.repeated[0].next,
        [withdraw_of(&[7002]), Settlement::WithdrawSurplus]
    );
    let done = block_on(app.withdraw_surplus(surplus_request())).unwrap();
    assert_eq!(withdrawn_ids(&done).1, [jid(7002)]);
    let SurplusWithdrawn::Withdrawn { withdrawn, .. } = &done else {
        panic!("something was withdrawn");
    };
    assert_eq!(withdrawn.first().of, of);
    let after = check(&app);
    let DeclarationCheck::Checked { artifacts, .. } = &after.declaration else {
        panic!("the declaration is sound");
    };
    assert!(artifacts.repeated.is_empty(), "{:?}", artifacts.repeated);
}

#[test]
fn a_declaration_that_is_not_sound_is_an_error_and_writes_nothing() {
    // The fake lists nothing for `other`: a cover over it is refused by `declared`.
    let mut covering = decls();
    let link = covering
        .iter_mut()
        .find(|b| b.name == "spec")
        .and_then(|b| b.links.iter_mut().find(|l| l.name == "tests"))
        .expect("the fake declares it");
    link.space = Some("other".to_owned());
    link.cover = Some(CoverDecl::Table {
        strength: None,
        include: vec!["src/**".to_owned()],
        exclude: Vec::new(),
        parts: None,
    });
    let fake = FakeShelf::new();
    *fake.decls.lock().unwrap() = covering;
    let mut app = ShelfApp::new(fake);
    let err = block_on(app.withdraw_surplus(surplus_request())).unwrap_err();
    assert!(matches!(err, ShelfError::Schema(_)), "{err:?}");
    assert_eq!(app.ports().append_count(), 0);
}

#[test]
fn a_name_with_nothing_there_is_settled_by_looking_for_where_it_went_only_when_it_was_pinned() {
    let fake = FakeShelf::new().with_files(vec![
        fr(1, "slow", &[]),
        file(
            "specs/sp-2.md",
            2,
            "SP-2",
            "cache",
            &[("grounds", &["FR-1"]), ("tests", &["tests/a.rs"])],
        ),
    ]);
    fake.put_file("tests/a.rs", b"a");
    let mut app = ShelfApp::new(fake);
    let approve = |reference: &str| JudgeRequest {
        judgement: Judgement::Approve {
            until: None,
            reason: None,
            again: false,
        },
        reference: reference.parse::<Reference>().unwrap(),
        by: Default::default(),
    };
    block_on(app.judge_all(vec![approve("FR-1"), approve("SP-2")])).unwrap();
    // `tests/a.rs` was pinned and is gone; `tests/new.rs` is only written, with nothing
    // there.
    app.ports().remove_file("tests/a.rs");
    app.ports().edit(
        file(
            "specs/sp-2.md",
            2,
            "SP-2",
            "cache",
            &[
                ("grounds", &["FR-1"]),
                ("tests", &["tests/a.rs", "tests/new.rs"]),
            ],
        ),
        2,
    );

    let checked = check(&app);
    let DeclarationCheck::Checked { absent, .. } = &checked.declaration else {
        panic!("the declaration is sound");
    };
    let next_of = |name: &str| {
        absent
            .iter()
            .find(|a| a.artifact.name().as_str() == name)
            .map(|a| a.next.clone())
    };
    assert_eq!(
        next_of("tests/a.rs"),
        Some(vec![
            Settlement::FindMoves,
            Settlement::DeclareMoved(artifact(&file_space(), "tests/a.rs")),
        ])
    );
    assert_eq!(next_of("tests/new.rs"), Some(Vec::new()));
}

/// The fake's books with a link `cases` of the spec, to the space `other`, covering
/// `src/**` and taking each part whole through `tests` (to the files); `other` lists
/// `listing`.
fn app_cases(listing: NameListing) -> ShelfApp<FakeShelf> {
    let mut covering = decls();
    let spec = covering
        .iter_mut()
        .find(|b| b.name == "spec")
        .expect("the fake declares it");
    let mut cases = spec
        .links
        .iter()
        .find(|l| l.name == "tests")
        .expect("the fake declares it")
        .clone();
    cases.name = "cases".to_owned();
    cases.space = Some("other".to_owned());
    cases.cover = Some(CoverDecl::Table {
        strength: None,
        include: vec!["src/**".to_owned()],
        exclude: Vec::new(),
        parts: Some(PartsDecl {
            whole: "tests".to_owned(),
            strength: None,
        }),
    });
    spec.links.push(cases);
    let fake = FakeShelf::new().with_files(vec![file(
        "specs/sp-3.md",
        3,
        "SP-3",
        "t",
        &[("cases", &["src/z.rs::t"])],
    )]);
    *fake.decls.lock().unwrap() = covering;
    fake.list_names(&other_space(), listing);
    ShelfApp::new(fake)
}

/// A listing of `other` with the name `src/z.rs::t` and one part, `b.rs`, unread, in
/// `space_of_parts`.
fn parted(space_of_parts: &Space) -> NameListing {
    NameListing::Parted {
        found: BTreeSet::from([aname("src/z.rs::t")]),
        parts: NonEmptyVec::new(
            ListingPart::new(
                artifact(space_of_parts, "b.rs"),
                reason("a macro"),
                PartRead::Unread,
            ),
            Vec::new(),
        ),
    }
}

fn exempt_artifact(name: &str) -> ExemptRequest {
    ExemptRequest {
        subject: ExemptAsk::Artifact(aname(name)),
        book: BookName::new("spec").unwrap(),
        link: EntryName::new("cases").unwrap(),
        reason: NonBlank::new("holds no test").unwrap(),
        by: Default::default(),
    }
}

#[test]
fn a_name_is_taken_for_a_part_only_when_the_cover_reads_the_listing_whole_with_its_parts() {
    // Read whole with its parts: the name of a part is that part, in the space of the
    // link of parts.
    let mut app = app_cases(parted(&file_space()));
    let done = block_on(app.exempt(vec![exempt_artifact("b.rs")])).unwrap();
    assert_eq!(done[0].artifact(), Some(&artifact(&file_space(), "b.rs")));

    // A part in another space than the link of parts: nothing of the link is
    // assessed, so no part is taken; the name is read in the link's space, and the
    // exemption is refused as one that cannot be told.
    let mut app = app_cases(parted(&Space::new("third").unwrap()));
    let err = block_on(app.exempt(vec![exempt_artifact("b.rs")])).unwrap_err();
    assert!(
        matches!(
            &err,
            ShelfError::ExemptRefused(ExemptRefusal::CannotTell { .. })
        ),
        "{err:?}"
    );
    assert_eq!(app.ports().append_count(), 0);

    // A listing that is not the whole: the name is read in the link's space, and
    // refused alike.
    let mut app = app_cases(NameListing::Some {
        found: BTreeSet::from([aname("src/z.rs::t")]),
        why: reason("cut at a bound"),
    });
    let err = block_on(app.exempt(vec![exempt_artifact("b.rs")])).unwrap_err();
    assert!(
        matches!(
            &err,
            ShelfError::ExemptRefused(ExemptRefusal::CannotTell { .. })
        ),
        "{err:?}"
    );
    assert_eq!(app.ports().append_count(), 0);
}
