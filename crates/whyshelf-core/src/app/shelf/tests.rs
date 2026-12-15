//! Tests of the use cases of the shelf, over the in-memory fake.

use crate::domain::canon::Canon;
use crate::domain::nonempty::NonBlank;
use crate::domain::shelf::freshness::{Against, Cause, Freshness, Severity, Standing};
use crate::domain::shelf::ledger::{DeclaredStatus, JudgedAt, NotStanding, Record};

use super::fake_tests::{FakeShelf, block_on, decls, docid, fr, sp};
use super::{
    CommitsCheck, DeclarationCheck, ErrorClass, JudgeRequest, Judgement, MapReport, ShelfApp,
    ShelfError,
};
use crate::domain::shelf::build::DocPresence;
use crate::domain::shelf::lookup::Reference;

fn app(files: Vec<crate::domain::shelf::build::DocReading>) -> ShelfApp<FakeShelf> {
    ShelfApp::new(FakeShelf::new().with_files(files))
}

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

#[test]
fn books_check_of_a_sound_shelf_is_clean_and_counts_the_documents() {
    let app = app(vec![fr(1, "slow", &[]), sp(2, "cache", &["FR-1"])]);
    let check = block_on(app.books_check()).unwrap();
    assert!(check.is_clean());
    let DeclarationCheck::Checked { books, .. } = check.declaration else {
        panic!("the declaration is sound");
    };
    assert_eq!(books.len(), 2);
    assert!(
        books
            .iter()
            .all(|book| book.tally.valid == 1 && book.tally.invalid == 0)
    );
}

#[test]
fn books_check_lists_the_files_a_book_skips_and_stays_clean() {
    use crate::domain::shelf::build::{DocReading, RawProblem, ReadId};
    use crate::domain::shelf::schema::ScopeDecl;
    let none = |file: &str| DocReading::Unparsed {
        origin: file.parse().unwrap(),
        id: ReadId::Unreadable,
        why: RawProblem::NoFrontMatter,
    };
    let broken = DocReading::Unparsed {
        origin: "findings/broken.md".parse().unwrap(),
        id: ReadId::Unreadable,
        why: RawProblem::Unclosed,
    };
    let files = || {
        vec![
            fr(1, "slow", &[]),
            none("findings/notes.md"),
            none("findings/old/a.md"),
        ]
    };
    let skipping = ScopeDecl {
        include: None,
        exclude: None,
        without_front_matter: Some("skip".to_owned()),
    };

    let fake = FakeShelf::new().with_files(files());
    fake.decls.lock().unwrap()[0].scope = skipping.clone();
    let check = block_on(ShelfApp::new(fake).books_check()).unwrap();
    assert!(check.is_clean(), "{check:?}");
    let DeclarationCheck::Checked { books, .. } = &check.declaration else {
        panic!("the declaration is sound");
    };
    let finding = &books[0];
    assert_eq!((finding.tally.valid, finding.tally.invalid), (1, 0));
    let skipped: Vec<&str> = finding
        .skipped
        .iter()
        .map(|file| file.origin().as_str())
        .collect();
    assert_eq!(skipped, ["findings/notes.md", "findings/old/a.md"]);
    assert!(books[1].skipped.is_empty());

    // A broken front matter is still invalid under `skip`.
    let mut with_broken = files();
    with_broken.push(broken);
    let fake = FakeShelf::new().with_files(with_broken);
    fake.decls.lock().unwrap()[0].scope = skipping;
    let check = block_on(ShelfApp::new(fake).books_check()).unwrap();
    assert!(!check.is_clean());

    // Without `skip`, the same files make the check fail, as before.
    let check = block_on(app(files()).books_check()).unwrap();
    assert!(!check.is_clean());
    let DeclarationCheck::Checked { books, .. } = &check.declaration else {
        panic!("the declaration is sound");
    };
    assert_eq!(books[0].tally.invalid, 2);
    assert!(books[0].skipped.is_empty());
}

#[test]
fn a_link_to_a_key_only_an_excluded_file_writes_is_unresolved_as_missing() {
    use crate::domain::shelf::doc::{LinkState, UnresolvedWhy};
    use crate::domain::shelf::schema::ScopeDecl;
    let hidden = super::fake_tests::file("findings/hidden/fr-2.md", 2, "FR-2", "hidden", &[]);
    let fake = FakeShelf::new().with_files(vec![fr(1, "slow", &["FR-2"]), hidden]);
    fake.decls.lock().unwrap()[0].scope = ScopeDecl {
        include: None,
        exclude: Some(vec!["hidden/**".to_owned()]),
        without_front_matter: None,
    };
    let app = ShelfApp::new(fake);
    let check = block_on(app.books_check()).unwrap();
    let DeclarationCheck::Checked { books, .. } = &check.declaration else {
        panic!("the declaration is sound");
    };
    // The excluded file is no document: neither valid nor invalid.
    assert_eq!((books[0].tally.valid, books[0].tally.invalid), (1, 0));

    let doc = block_on(app.get(&r("FR-1"))).unwrap().doc.unwrap();
    let states = doc.links()["base"].states();
    let [LinkState::Unresolved(link)] = states else {
        panic!("{states:?}");
    };
    assert_eq!(link.written(), "FR-2");
    assert_eq!(link.why(), &UnresolvedWhy::Missing);
    // Nothing answers to its identity either.
    assert!(block_on(app.get(&r("FR-2"))).is_err());
}

#[test]
fn books_check_of_an_unsound_declaration_is_an_answer_and_reads_nothing_else() {
    let app = app(vec![fr(1, "slow", &[])]);
    let mut twice = decls();
    twice.push(decls().remove(0));
    *app.ports().decls.lock().unwrap() = twice;
    match block_on(app.books_check()).unwrap().declaration {
        DeclarationCheck::SchemaInvalid(problems) => assert!(!problems.is_empty()),
        other => panic!("expected an invalid declaration, got {other:?}"),
    }
}

#[test]
fn map_answers_the_declaration_in_its_order() {
    let app = app(vec![fr(1, "slow", &[])]);
    // Declared out of the order of their names, so the answer cannot be in that
    // order by chance.
    let mut reversed = decls();
    reversed.reverse();
    *app.ports().decls.lock().unwrap() = reversed;
    let MapReport::Mapped(map) = block_on(app.map()).unwrap() else {
        panic!("the declaration is sound");
    };
    let books: Vec<&str> = map.books.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(books, ["spec", "finding"]);
    let holders: Vec<&str> = map.links.iter().map(|l| l.from.as_str()).collect();
    assert_eq!(holders.first(), Some(&"spec"));
    assert!(!map.links.is_empty());
    assert_eq!(block_on(app.map()).unwrap(), MapReport::Mapped(map));
    assert_eq!(app.ports().artifact_read_count(), 0);
}

#[test]
fn books_check_lists_the_books_in_the_order_of_the_declaration() {
    let app = app(vec![fr(1, "slow", &[])]);
    let mut reversed = decls();
    reversed.reverse();
    *app.ports().decls.lock().unwrap() = reversed;
    let DeclarationCheck::Checked { books, .. } = block_on(app.books_check()).unwrap().declaration
    else {
        panic!("the declaration is sound");
    };
    let names: Vec<&str> = books.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, ["spec", "finding"]);
}

#[test]
fn map_of_an_unsound_declaration_is_its_problems_as_check_answers_them() {
    let app = app(vec![fr(1, "slow", &[])]);
    let mut twice = decls();
    twice.push(decls().remove(0));
    *app.ports().decls.lock().unwrap() = twice;
    let DeclarationCheck::SchemaInvalid(checked) = block_on(app.books_check()).unwrap().declaration
    else {
        panic!("expected an invalid declaration");
    };
    assert_eq!(
        block_on(app.map()).unwrap(),
        MapReport::SchemaInvalid(checked)
    );
}

#[test]
fn status_lists_every_document_pending_before_any_decision() {
    let app = app(vec![fr(1, "slow", &[]), sp(2, "cache", &["FR-1"])]);
    let report = block_on(app.status()).unwrap();
    assert_eq!(report.rows.len(), 2);
    assert!(
        report
            .rows
            .iter()
            .all(|row| row.standing == Standing::Pending)
    );
    assert!(report.health.is_clean());
    assert_eq!(app.ports().append_count(), 0);
}

#[test]
fn get_finds_a_document_by_its_key_and_says_what_is_not_there() {
    let app = app(vec![fr(1, "slow", &[])]);
    let report = block_on(app.get(&r("FR-1"))).unwrap();
    assert_eq!(report.row.id, docid(1));
    assert!(matches!(report.row.presence, DocPresence::Valid { .. }));
    assert!(report.doc.is_some());

    let err = block_on(app.get(&r("FR-99"))).unwrap_err();
    assert!(matches!(err, ShelfError::NotFound { .. }));
    assert_eq!(err.class(), ErrorClass::Request);
}

#[test]
fn get_of_a_document_a_side_of_a_conflict_shows_tells_it_unknown_and_an_approval_is_refused() {
    use crate::domain::shelf::build::{DocFailure, DocReading, RawProblem, ReadId};
    use crate::domain::shelf::ledger::FrameRefusal;
    // The file holds both sides of 1 and 2; neither has a record.
    let mut app = app(vec![DocReading::Unparsed {
        origin: "findings/x.md".parse().unwrap(),
        id: ReadId::of_sides([docid(1), docid(2)]),
        why: RawProblem::ConflictMarkers,
    }]);
    let report = block_on(app.get(&r(&docid(1).to_string()))).unwrap();
    assert_eq!(report.row.id, docid(1));
    let DocPresence::Unknown(may) = &report.row.presence else {
        panic!("unknown: {:?}", report.row.presence);
    };
    assert_eq!(may.shown(), ["findings/x.md".parse().unwrap()]);
    assert!(may.any().is_empty());
    assert!(report.doc.is_none());
    let err = block_on(app.judge(approve(&docid(2).to_string()))).unwrap_err();
    assert!(
        matches!(
            &err,
            ShelfError::Refused(FrameRefusal::NotValid(DocFailure::Unknown(_)))
        ),
        "{err:?}"
    );
    assert_eq!(app.ports().append_count(), 0);
    // An identity no side shows names nothing.
    let err = block_on(app.get(&r(&docid(3).to_string()))).unwrap_err();
    assert!(matches!(err, ShelfError::NotFound { .. }), "{err:?}");
}

/// A retirement asks nothing of the state of its document, so one a side of a conflict
/// shows, with no record, is retired: the record keeps that it cannot be told, names
/// the book of the file, and the document is then one the ledger knows.
#[test]
fn a_document_a_side_of_a_conflict_shows_is_retired_with_the_book_of_the_file_and_then_has_a_record()
 {
    use super::load::load;
    use crate::domain::shelf::build::{DocReading, FailureTag, RawProblem, ReadId};
    use crate::domain::shelf::ledger::{DecisionVerb, Seen};
    use crate::domain::shelf::lookup::{Absence, Resolution, resolve};
    use crate::domain::shelf::schema::{
        BookRuleDecl, DecideDecl, GroupDecl, MemberDecl, RuleDecl, ShelfDecl,
    };
    let fake = FakeShelf::new().with_files(vec![DocReading::Unparsed {
        origin: "findings/x.md".parse().unwrap(),
        id: ReadId::of_sides([docid(1), docid(2)]),
        why: RawProblem::ConflictMarkers,
    }]);
    // A rule is declared, so a record names its book.
    let alice = || RuleDecl {
        default: Some(vec!["us".to_owned()]),
        ..RuleDecl::default()
    };
    let books = fake.decls.lock().unwrap().clone();
    *fake.written.lock().unwrap() = Some(ShelfDecl {
        decide: DecideDecl {
            groups: vec![GroupDecl {
                name: "us".to_owned(),
                members: vec![MemberDecl {
                    name: "alice".to_owned(),
                    from: None,
                    until: None,
                }],
            }],
            shelf: Some(alice()),
            books: vec![BookRuleDecl {
                book: "finding".to_owned(),
                rule: alice(),
            }],
        },
        ..ShelfDecl::of_books(books)
    });
    let mut app = ShelfApp::new(fake);
    block_on(app.judge(JudgeRequest {
        judgement: Judgement::Retire {
            reason: None,
            amendment: None,
        },
        reference: r(&docid(1).to_string()),
        by: Default::default(),
    }))
    .unwrap();
    let records = app.ports().records();
    let [Record::Decision(decision)] = records.as_slice() else {
        panic!("one decision: {records:?}");
    };
    assert_eq!(decision.subject(), docid(1));
    assert_eq!(
        decision.verb(),
        &DecisionVerb::Retire {
            seen: Seen::Not(FailureTag::Unknown),
            amendment: None,
        }
    );
    assert_eq!(decision.book().map(|b| b.as_str()), Some("finding"));
    // Then the ledger knows it: named by the ledger, and still unknown in the file.
    let loaded = block_on(load(app.ports())).unwrap().answer;
    let Resolution::LedgerOnly {
        id,
        state: Absence::Unknown(may),
    } = resolve(&loaded.shelf, &loaded.ledger, &r(&docid(1).to_string()))
    else {
        panic!("ledger only, unknown");
    };
    assert_eq!(id, docid(1));
    assert_eq!(may.shown(), ["findings/x.md".parse().unwrap()]);
}

#[test]
fn get_of_a_book_nobody_declared_is_an_unknown_book() {
    let app = app(vec![fr(1, "slow", &[])]);
    let err = block_on(app.get(&r("nobook:X-1"))).unwrap_err();
    assert!(matches!(&err, ShelfError::UnknownBook { book, .. } if book.as_str() == "nobook"));
    assert_eq!(err.class(), ErrorClass::Request);
}

#[test]
fn get_of_a_short_id_two_documents_end_with_is_ambiguous() {
    let other = 0x1_0000_0001;
    let app = app(vec![fr(1, "slow", &[]), fr(other, "fast", &[])]);
    let err = block_on(app.get(&r("00000001"))).unwrap_err();
    match err {
        ShelfError::Ambiguous { candidates, .. } => assert_eq!(candidates.len(), 2),
        other => panic!("expected an ambiguous reference, got {other:?}"),
    }
}

#[test]
fn an_approval_is_appended_and_holds_until_an_upstream_is_edited() {
    let mut app = app(vec![fr(1, "slow", &[]), sp(2, "cache", &["FR-1"])]);
    block_on(app.judge(approve("FR-1"))).unwrap();
    let judged = block_on(app.judge(approve("SP-2")))
        .unwrap()
        .judged
        .remove(0);
    assert_eq!(judged.subject, docid(2));
    assert!(matches!(judged.record, Record::Decision(_)));
    assert_eq!(app.ports().record_count(), 2);

    let report = block_on(app.stale()).unwrap();
    assert!(report.entries.is_empty());
    let row = block_on(app.get(&r("SP-2"))).unwrap().row;
    assert!(row.standing.is_fresh_met());

    // The finding is edited: its approval no longer holds, and the spec that stands
    // on it is told which upstream changed.
    app.ports().edit(fr(1, "slower", &[]), 1);
    let report = block_on(app.stale()).unwrap();
    let ids: Vec<_> = report.entries.iter().map(|e| e.row.id).collect();
    assert_eq!(ids, vec![docid(1), docid(2)]);

    let spec = report
        .entries
        .iter()
        .find(|e| e.row.id == docid(2))
        .unwrap();
    let Standing::Approved {
        freshness: Freshness::Degraded(degradation),
        ..
    } = &spec.row.standing
    else {
        panic!("the approval of the spec should be degraded");
    };
    let causes = degradation.causes();
    assert_eq!(degradation.level(), Severity::Stale);
    assert!(causes.iter().any(
        |cause| matches!(cause, Cause::UpstreamChanged { pin, .. } if pin.target() == docid(1))
    ));
    // Where it starts: the finding that changed.
    assert!(spec.roots.iter().any(|root| {
        root.path.last() == Some(&docid(1)) && matches!(root.cause, Cause::SelfChanged { .. })
    }));
}

#[test]
fn a_refused_judgement_writes_nothing() {
    let mut app = app(vec![sp(2, "cache", &["FR-1"])]);
    // The link of the spec cannot be followed: there is no FR-1.
    let err = block_on(app.judge(approve("SP-2"))).unwrap_err();
    assert!(matches!(err, ShelfError::Refused(_)));
    assert_eq!(err.class(), ErrorClass::Refused);
    let err = block_on(app.judge(approve("SP-9"))).unwrap_err();
    assert!(matches!(err, ShelfError::NotFound { .. }));
    assert_eq!(app.ports().append_count(), 0);
    assert_eq!(app.ports().record_count(), 0);
}

#[test]
fn a_denial_and_a_retirement_are_recorded_with_their_reasons() {
    let mut app = app(vec![fr(1, "slow", &[])]);
    let reason = NonBlank::new("not what we saw").unwrap();
    block_on(app.judge(JudgeRequest {
        judgement: Judgement::Deny {
            reason: Some(reason),
        },
        reference: r("FR-1"),
        by: Default::default(),
    }))
    .unwrap();
    let row = block_on(app.get(&r("FR-1"))).unwrap().row;
    assert_eq!(row.standing, Standing::Against(Against::Denied));
    assert!(matches!(
        row.declared,
        DeclaredStatus::Against {
            status: NotStanding::Denied,
            ..
        }
    ));
    let records = app.ports().records();
    assert_eq!(records.len(), 1);
    assert!(matches!(&records[0], Record::Decision(_)));
    assert!(
        matches!(records[0].to_canon(), Canon::Map(m) if matches!(m.get("reason"), Some(Canon::Str(_))))
    );
}

#[test]
fn a_row_carries_the_decision_that_stands_with_who_when_and_why() {
    let mut app = app(vec![fr(1, "slow", &[])]);
    let row = block_on(app.get(&r("FR-1"))).unwrap().row;
    assert_eq!(row.decision, None, "pending: no decision");

    let mut approval = approve("FR-1");
    approval.judgement = Judgement::Approve {
        until: None,
        reason: Some(NonBlank::new("as seen").unwrap()),
        again: false,
        amendment: None,
    };
    let approved = block_on(app.judge(approval)).unwrap().judged.remove(0);
    let row = block_on(app.get(&r("FR-1"))).unwrap().row;
    let decision = row.decision.expect("approved: a decision");
    assert_eq!(decision.id(), approved.record.id());
    assert_eq!(decision.reason().map(NonBlank::as_str), Some("as seen"));

    // A later denial is the decision that stands, the one `declared` is read from.
    let denied = block_on(app.judge(JudgeRequest {
        judgement: Judgement::Deny { reason: None },
        reference: r("FR-1"),
        by: Default::default(),
    }))
    .unwrap()
    .judged
    .remove(0);
    let row = block_on(app.get(&r("FR-1"))).unwrap().row;
    let decision = row.decision.expect("denied: a decision");
    assert_eq!(decision.id(), denied.record.id());
    assert_eq!(decision.reason(), None);
    assert!(matches!(
        row.declared,
        DeclaredStatus::Against { judgement, status: NotStanding::Denied } if judgement == decision.id()
    ));
    assert!(
        block_on(app.status())
            .unwrap()
            .rows
            .iter()
            .all(|row| row.decision.is_some())
    );

    // Withdrawing the denial brings the approval back as the decision that stands;
    // withdrawing that too leaves none.
    let revoke = || JudgeRequest {
        judgement: Judgement::Revoke {
            reason: NonBlank::new("withdrawn").unwrap(),
        },
        reference: r("FR-1"),
        by: Default::default(),
    };
    block_on(app.judge(revoke())).unwrap();
    let row = block_on(app.get(&r("FR-1"))).unwrap().row;
    assert_eq!(
        row.decision.map(|d| d.id()),
        Some(approved.record.id()),
        "the approval stands again"
    );
    assert!(
        matches!(&row.declared, DeclaredStatus::Approved(approval) if approval.judgement() == approved.record.id())
    );
    block_on(app.judge(revoke())).unwrap();
    let row = block_on(app.get(&r("FR-1"))).unwrap().row;
    assert_eq!(row.decision, None);
    assert_eq!(row.declared, DeclaredStatus::Pending);
}

#[test]
fn an_approval_with_an_expiry_lapses_when_the_clock_reaches_it() {
    let mut app = app(vec![fr(1, "slow", &[])]);
    block_on(app.judge(JudgeRequest {
        judgement: Judgement::Approve {
            until: Some(JudgedAt::new(2000)),
            reason: None,
            again: false,
            amendment: None,
        },
        reference: r("FR-1"),
        by: Default::default(),
    }))
    .unwrap();
    let held = block_on(app.get(&r("FR-1"))).unwrap().row;
    assert!(held.standing.is_fresh_met());

    app.ports().set_now(3000);
    let report = block_on(app.stale()).unwrap();
    assert_eq!(report.entries.len(), 1);
    assert_eq!(report.entries[0].level, Severity::Expired);
}

#[test]
fn revoke_withdraws_the_standing_decision_and_needs_one() {
    let mut app = app(vec![fr(1, "slow", &[])]);
    let revoke = |why: &str| JudgeRequest {
        judgement: Judgement::Revoke {
            reason: NonBlank::new(why).unwrap(),
        },
        reference: r("FR-1"),
        by: Default::default(),
    };
    let err = block_on(app.judge(revoke("changed my mind"))).unwrap_err();
    assert!(matches!(err, ShelfError::NothingToRevoke { .. }));
    assert_eq!(app.ports().append_count(), 0);

    block_on(app.judge(approve("FR-1"))).unwrap();
    let judged = block_on(app.judge(revoke("changed my mind")))
        .unwrap()
        .judged
        .remove(0);
    assert!(matches!(judged.record, Record::Revocation(_)));
    let row = block_on(app.get(&r("FR-1"))).unwrap().row;
    assert_eq!(row.standing, Standing::Pending);
    assert_eq!(app.ports().record_count(), 2);
}

#[test]
fn judge_all_approves_an_upstream_and_its_downstream_in_one_run() {
    let mut app = app(vec![fr(1, "slow", &[]), sp(2, "cache", &["FR-1"])]);
    let judged = block_on(app.judge_all(crate::domain::nonempty::NonEmptyVec::new(
        approve("FR-1"),
        vec![approve("SP-2")],
    )))
    .unwrap()
    .judged;
    assert_eq!(judged.len(), 2);
    assert_eq!(judged[0].subject, docid(1));
    assert_eq!(judged[1].subject, docid(2));
    assert_eq!(app.ports().append_count(), 2);
    assert_eq!(app.ports().record_count(), 2);

    // The spec was framed on the approval of the finding made one step before it, so
    // it holds, and it is told when that finding is edited.
    let row = block_on(app.get(&r("SP-2"))).unwrap().row;
    assert!(row.standing.is_fresh_met());
    assert!(block_on(app.stale()).unwrap().entries.is_empty());
    app.ports().edit(fr(1, "slower", &[]), 1);
    let ids: Vec<_> = block_on(app.stale())
        .unwrap()
        .entries
        .iter()
        .map(|e| e.row.id)
        .collect();
    assert_eq!(ids, vec![docid(1), docid(2)]);
}

#[test]
fn judge_all_writes_nothing_when_a_later_request_is_refused() {
    let mut app = app(vec![fr(1, "slow", &[]), sp(2, "cache", &["FR-1"])]);
    let err = block_on(app.judge_all(crate::domain::nonempty::NonEmptyVec::new(
        approve("FR-1"),
        vec![approve("SP-9")],
    )))
    .unwrap_err();
    assert!(matches!(err, ShelfError::NotFound { .. }));
    assert_eq!(app.ports().append_count(), 0);
    assert_eq!(app.ports().record_count(), 0);
    // The first, alone, was sound: the refusal is the second's.
    block_on(app.judge(approve("FR-1"))).unwrap();
    assert_eq!(app.ports().record_count(), 1);
}

// ---- the gate: a book's directory, and a link that cannot be followed ---------------

#[test]
fn books_check_of_a_book_with_no_directory_is_not_clean_and_names_book_and_dir() {
    use crate::domain::shelf::build::DirAbsent;
    // Nothing approved.
    let fake = FakeShelf::new().with_files(vec![sp(2, "cache", &[])]);
    fake.set_dir_absent("findings", DirAbsent::Missing);
    let check = block_on(ShelfApp::new(fake).books_check()).unwrap();
    assert!(!check.is_clean());
    let DeclarationCheck::Checked { health, books, .. } = &check.declaration else {
        panic!("the declaration is sound");
    };
    let [told] = health.dirs.as_slice() else {
        panic!("{:?}", health.dirs);
    };
    assert_eq!(told.fault.book().as_str(), "finding");
    assert_eq!(told.fault.dir().as_rel().as_str(), "findings");
    assert_eq!(told.fault.why(), DirAbsent::Missing);
    // The book is counted as it was, and says nothing: its fault is in the health.
    assert_eq!((books[0].tally.valid, books[0].tally.invalid), (0, 0));

    // With a document approved.
    let fake = FakeShelf::new().with_files(vec![sp(2, "cache", &[])]);
    let mut app = ShelfApp::new(fake);
    block_on(app.judge(approve("SP-2"))).unwrap();
    app.ports()
        .set_dir_absent("specs", DirAbsent::NotADirectory);
    let check = block_on(app.books_check()).unwrap();
    assert!(!check.is_clean());
    let DeclarationCheck::Checked { health, .. } = &check.declaration else {
        panic!("the declaration is sound");
    };
    assert_eq!(health.dirs[0].fault.why(), DirAbsent::NotADirectory);
}

#[test]
fn status_carries_the_dir_fault_in_health() {
    use crate::domain::shelf::build::DirAbsent;
    let fake = FakeShelf::new().with_files(vec![sp(2, "cache", &[])]);
    fake.set_dir_absent("findings", DirAbsent::Missing);
    let status = block_on(ShelfApp::new(fake).status()).unwrap();
    assert_eq!(status.health.dirs.len(), 1);
    assert!(!status.health.is_clean());
}

#[test]
fn books_check_copies_every_link_fault_in_the_domain_s_order_and_is_not_clean_on_one_that_fails_at_error()
 {
    let app = app(vec![
        fr(1, "slow", &["FR-9"]),
        fr(3, "fast", &["FR-8"]),
        sp(2, "cache", &["FR-1"]),
    ]);
    let check = block_on(app.books_check()).unwrap();
    assert!(!check.is_clean());
    let DeclarationCheck::Checked { unresolved, .. } = &check.declaration else {
        panic!("the declaration is sound");
    };
    let written: Vec<&str> = unresolved
        .iter()
        .map(|told| told.fault.unresolved.written())
        .collect();
    assert_eq!(written, ["FR-9", "FR-8"]);
    assert!(unresolved.windows(2).all(|pair| pair[0].doc < pair[1].doc));
}

#[test]
fn books_check_of_only_set_aside_faults_is_clean() {
    let mut app = app(vec![fr(1, "slow", &["FR-9"])]);
    block_on(app.judge(JudgeRequest {
        judgement: Judgement::Retire {
            reason: None,
            amendment: None,
        },
        reference: r("FR-1"),
        by: Default::default(),
    }))
    .unwrap();
    let check = block_on(app.books_check()).unwrap();
    assert!(check.is_clean(), "{check:?}");
    let DeclarationCheck::Checked { unresolved, .. } = &check.declaration else {
        panic!("the declaration is sound");
    };
    // Listed, and counted for nothing.
    assert_eq!(unresolved.len(), 1);
}

// ---- the gate: what the version control leaves out -----------------------------------

#[test]
fn books_check_with_an_ignored_ledger_is_not_clean_and_carries_it() {
    use crate::domain::shelf::sharing::{
        Asked, IgnoreRule, LeftOut, PathFound, PathReading, Reached, SharedPart, SharingCheck,
        SharingReading,
    };
    let app = app(vec![fr(1, "slow", &[])]);
    let rule = IgnoreRule::new(
        NonBlank::new(".gitignore").unwrap(),
        std::num::NonZeroU32::new(1).unwrap(),
        NonBlank::new(".whyshelf/ledger/").unwrap(),
    );
    let reading = SharingReading::Read(vec![
        PathReading {
            asked: Asked::Declaration(".whyshelf/books.toml".parse().unwrap()),
            found: PathFound::Kept,
        },
        PathReading {
            asked: Asked::NewRecords(".whyshelf/ledger".parse().unwrap()),
            found: PathFound::LeftOut(LeftOut::Ignored {
                rule,
                reached: Reached::Itself,
            }),
        },
    ]);
    app.ports().share(reading.clone());
    let check = block_on(app.books_check()).unwrap();
    assert!(!check.is_clean());
    let DeclarationCheck::Checked { sharing, .. } = &check.declaration else {
        panic!("the declaration is sound");
    };
    // What the domain makes of the reading, as it is.
    assert_eq!(sharing, &SharingCheck::of(reading));
    let [one] = sharing.unshared() else {
        panic!("{sharing:?}");
    };
    assert_eq!(one.part(), SharedPart::Ledger);
    assert_eq!(app.ports().sharing_ask_count(), 1);
}

#[test]
fn books_check_outside_a_repository_is_clean_and_says_unasked() {
    use crate::domain::shelf::sharing::{SharingCheck, SharingReading, Unasked};
    let app = app(vec![fr(1, "slow", &[])]);
    app.ports()
        .share(SharingReading::Unasked(Unasked::NotARepository));
    let check = block_on(app.books_check()).unwrap();
    assert!(check.is_clean(), "{check:?}");
    let DeclarationCheck::Checked { sharing, .. } = &check.declaration else {
        panic!("the declaration is sound");
    };
    assert_eq!(sharing, &SharingCheck::Unasked(Unasked::NotARepository));
}

#[test]
fn books_check_of_a_declaration_that_cannot_be_used_asks_nothing() {
    let app = app(vec![fr(1, "slow", &[])]);
    let mut twice = decls();
    twice.push(decls().remove(0));
    *app.ports().decls.lock().unwrap() = twice;
    let check = block_on(app.books_check()).unwrap();
    assert!(matches!(
        check.declaration,
        DeclarationCheck::SchemaInvalid(_)
    ));
    assert_eq!(app.ports().sharing_ask_count(), 0);
}

#[test]
fn books_check_fails_the_run_when_the_version_control_cannot_be_asked() {
    use super::ShelfPort;
    let app = app(vec![fr(1, "slow", &[])]);
    app.ports()
        .fail_sharing("detected dubious ownership in repository");
    let err = block_on(app.books_check()).unwrap_err();
    assert!(
        matches!(
            err,
            ShelfError::Port {
                port: ShelfPort::Sharing,
                ..
            }
        ),
        "{err:?}"
    );
    assert_eq!(err.class(), ErrorClass::Failed);
}

#[test]
fn judge_approve_stops_before_writing_when_the_revision_cannot_be_asked() {
    use super::ShelfPort;
    let mut app = app(vec![fr(1, "slow", &[]), fr(3, "fast", &[])]);
    app.ports()
        .fail_revision("not a git repository: .git/worktrees/gone");
    let err = block_on(app.judge_all(crate::domain::nonempty::NonEmptyVec::new(
        approve("FR-1"),
        vec![approve("FR-3")],
    )))
    .unwrap_err();
    assert!(
        matches!(
            err,
            ShelfError::Port {
                port: ShelfPort::Revision,
                ..
            }
        ),
        "{err:?}"
    );
    assert_eq!(err.class(), ErrorClass::Failed);
    assert_eq!(app.ports().append_count(), 0);
    assert_eq!(app.ports().record_count(), 0);

    // Where it can be asked, a run of two approvals asks it once, and both carry it.
    let mut app = app_with_revision(vec![fr(1, "slow", &[]), fr(3, "fast", &[])]);
    let run = block_on(app.judge_all(crate::domain::nonempty::NonEmptyVec::new(
        approve("FR-1"),
        vec![approve("FR-3")],
    )))
    .unwrap();
    assert_eq!(run.judged.len(), 2);
    assert_eq!(app.ports().revision_ask_count(), 1);
}

#[test]
fn judge_deny_writes_though_the_revision_cannot_be_asked() {
    let mut app = app(vec![fr(1, "slow", &[])]);
    app.ports()
        .fail_revision("not a git repository: .git/worktrees/gone");
    block_on(app.judge(JudgeRequest {
        judgement: Judgement::Deny { reason: None },
        reference: r("FR-1"),
        by: Default::default(),
    }))
    .unwrap();
    assert_eq!(app.ports().record_count(), 1);
    assert_eq!(app.ports().revision_ask_count(), 0);
}

/// A shelf of `files` whose version control names a revision.
fn app_with_revision(files: Vec<crate::domain::shelf::build::DocReading>) -> ShelfApp<FakeShelf> {
    let fake = FakeShelf::new().with_files(files);
    fake.commit("r1");
    ShelfApp::new(fake)
}

#[test]
fn a_failing_port_is_an_error_of_the_run_not_an_answer() {
    let mut fake = FakeShelf::new().with_files(vec![fr(1, "slow", &[])]);
    fake.failing = Some("disk");
    let app = ShelfApp::new(fake);
    let err = block_on(app.status()).unwrap_err();
    assert!(matches!(err, ShelfError::Port { .. }));
    assert_eq!(err.class(), ErrorClass::Failed);
}

#[test]
fn a_run_that_failed_is_heavier_than_a_request_and_a_request_than_a_refusal() {
    let (failed, request, refused) = (ErrorClass::Failed, ErrorClass::Request, ErrorClass::Refused);
    assert!(failed.severity() > request.severity() && request.severity() > refused.severity());
    assert!(failed > request && request > refused && failed > refused);
    assert_eq!([refused, failed, request].into_iter().max(), Some(failed));
}

#[test]
fn an_error_that_names_nothing_gives_the_reference_and_any_other_gives_none() {
    use crate::domain::shelf::schema::{BookName, KeyProblem};
    let reference = r("FR-99");
    let book = || BookName::new("spec").unwrap();
    let names_nothing = [
        ShelfError::NotFound {
            reference: reference.clone(),
        },
        ShelfError::UnknownBook {
            reference: Some(reference.clone()),
            book: book(),
        },
        ShelfError::NotAKeyOf {
            reference: reference.clone(),
            book: book(),
            problem: KeyProblem::NoSeparator,
        },
        ShelfError::NotAKeyOfAnyBook {
            reference: reference.clone(),
        },
    ];
    for error in &names_nothing {
        assert_eq!(error.reference(), Some(&reference), "{error:?}");
    }
    let by_name = ShelfError::UnknownBook {
        reference: None,
        book: book(),
    };
    assert_eq!(by_name.reference(), None);
    assert_eq!(ShelfError::EmptyName.reference(), None);
}

// ---- the gate: the map of who commits under which name -------------------------------

mod map_of_committers {
    use crate::domain::nonempty::NonEmptyVec;
    use crate::domain::shelf::commits::{
        BaseUnusable, CommitsDecl, CommitsProblem, CommitsUnusable, IdentityDecl, NotAFile,
    };
    use crate::domain::shelf::stored::{StoredContent, StoredName};

    use super::super::BooksCheck;
    use super::super::ports::{CommitsReading, Linked};
    use super::super::state::Side;
    use super::*;

    fn stored() -> StoredContent {
        StoredContent::Named(StoredName::from_validated("m1".to_owned()))
    }

    fn sound() -> CommitsReading {
        CommitsReading::Read {
            decl: Ok(CommitsDecl {
                keepers: vec!["ana".to_owned()],
                identities: vec![IdentityDecl {
                    id: "ana".to_owned(),
                    emails: vec!["ana@example.org".to_owned()],
                    names: vec!["ana".to_owned()],
                    ran_for: None,
                }],
            }),
            stored: stored(),
        }
    }

    /// A map that declares nothing.
    fn unsound() -> CommitsReading {
        CommitsReading::Read {
            decl: Ok(CommitsDecl::default()),
            stored: stored(),
        }
    }

    fn unsound_told() -> CommitsCheck {
        CommitsCheck::Unusable(BaseUnusable::Unusable(CommitsUnusable::Problems(
            NonEmptyVec::new(CommitsProblem::NoIdentity, vec![CommitsProblem::NoKeepers]),
        )))
    }

    /// The check of a sound shelf whose map at the side after reads as `map` and whose
    /// ledger's directory is `linked`; and what was read, in order.
    fn checked(map: CommitsReading, linked: Linked) -> (BooksCheck, Vec<&'static str>) {
        let app = app(vec![fr(1, "slow", &[])]);
        app.ports().map_at(Side::After, map);
        app.ports().ledger_linked(linked);
        let check = block_on(app.books_check()).unwrap();
        (check, app.ports().commits_calls())
    }

    #[test]
    fn each_problem_of_the_map_is_told_and_the_check_is_not_clean() {
        for (map, linked, told) in [
            (unsound(), Linked::Direct, unsound_told()),
            (
                CommitsReading::NotAFile(NotAFile::Dir),
                Linked::Direct,
                CommitsCheck::Unusable(BaseUnusable::NotAFile(NotAFile::Dir)),
            ),
            (
                CommitsReading::ThroughLink,
                Linked::Direct,
                CommitsCheck::Unusable(BaseUnusable::ThroughLink),
            ),
            (
                sound(),
                Linked::ThroughLink,
                CommitsCheck::LedgerThroughLink,
            ),
        ] {
            let (check, _) = checked(map, linked);
            assert_eq!(check.commits, std::slice::from_ref(&told), "{told:?}");
            assert!(!check.is_clean(), "{told:?}");
            assert!(matches!(
                check.declaration,
                DeclarationCheck::Checked { .. }
            ));
        }
    }

    #[test]
    fn with_no_map_a_ledger_through_a_link_is_no_problem_and_is_not_looked_at() {
        let (check, calls) = checked(CommitsReading::Absent, Linked::ThroughLink);
        assert!(check.commits.is_empty());
        assert!(check.is_clean(), "{check:?}");
        assert!(!calls.contains(&"commits.ledger_linked"), "{calls:?}");
    }

    #[test]
    fn a_map_through_a_link_is_one_problem_and_the_ledger_is_not_looked_at() {
        // The shape of a `.whyshelf` that is a link: both go through it.
        let (check, calls) = checked(CommitsReading::ThroughLink, Linked::ThroughLink);
        assert_eq!(
            check.commits,
            [CommitsCheck::Unusable(BaseUnusable::ThroughLink)]
        );
        assert!(!calls.contains(&"commits.ledger_linked"), "{calls:?}");
    }

    #[test]
    fn a_map_the_version_control_leaves_out_is_a_part_left_out_and_every_part_is_asked() {
        use crate::domain::shelf::sharing::{
            Asked, IgnoreRule, LeftOut, PathFound, PathReading, Reached, SharedPart, SharingReading,
        };
        let app = app(vec![fr(1, "slow", &[])]);
        app.ports().map_at(Side::After, sound());
        let rule = IgnoreRule::new(
            NonBlank::new(".gitignore").unwrap(),
            std::num::NonZeroU32::new(1).unwrap(),
            NonBlank::new("*.toml").unwrap(),
        );
        app.ports().share(SharingReading::Read(vec![PathReading {
            asked: Asked::Commits(".whyshelf/commits.toml".parse().unwrap()),
            found: PathFound::LeftOut(LeftOut::Ignored {
                rule,
                reached: Reached::Itself,
            }),
        }]));
        let check = block_on(app.books_check()).unwrap();
        assert!(check.commits.is_empty());
        assert!(!check.is_clean());
        let DeclarationCheck::Checked { sharing, .. } = &check.declaration else {
            panic!("the declaration is sound");
        };
        let [one] = sharing.unshared() else {
            panic!("{sharing:?}");
        };
        assert_eq!(one.part(), SharedPart::Commits);
        assert_eq!(
            *app.ports().sharing_parts.lock().unwrap(),
            [SharedPart::GATE.to_vec()]
        );
        assert_eq!(SharedPart::GATE.len(), 3);
    }

    #[test]
    fn a_broken_map_and_a_broken_declaration_are_both_told_the_map_read_first() {
        let app = app(vec![fr(1, "slow", &[])]);
        let mut twice = decls();
        twice.push(decls().remove(0));
        *app.ports().decls.lock().unwrap() = twice;
        app.ports().map_at(Side::After, unsound());
        let check = block_on(app.books_check()).unwrap();
        assert!(matches!(
            check.declaration,
            DeclarationCheck::SchemaInvalid(_)
        ));
        assert_eq!(check.commits, [unsound_told()]);
        assert!(!check.is_clean());
        let calls = app.ports().commits_calls();
        assert_eq!(calls.first(), Some(&"commits.read"), "{calls:?}");
        assert_eq!(
            calls.iter().filter(|call| **call == "commits.read").count(),
            1
        );
        assert_eq!(app.ports().sharing_ask_count(), 0);
    }

    #[test]
    fn a_broken_map_beside_a_sound_declaration_is_told_and_the_declaration_is_checked_as_ever() {
        let (check, _) = checked(unsound(), Linked::Direct);
        let DeclarationCheck::Checked { books, health, .. } = &check.declaration else {
            panic!("the declaration is sound");
        };
        assert_eq!(books.len(), 2);
        assert!(health.is_clean());
        assert_eq!(check.commits, [unsound_told()]);
        assert!(!check.is_clean());
    }
}
