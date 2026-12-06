//! Tests of who committed what a change wrote, through `contrast` over the in-memory
//! fake: the writers are not asked when the domain answers, and asked once with its asks
//! when it does not; the map is read at a side whose declaration cannot be used; what
//! the ledger port gives (the files of each record, the content of a file that is no
//! record) reaches the rule.

use crate::domain::nonempty::NonEmptyVec;
use crate::domain::shelf::change_gate::CommitName;
use crate::domain::shelf::commits::{AuthorEmail, CommitAuthor, CommitsDecl, IdentityDecl};
use crate::domain::shelf::committed::{
    CommitBy, Committed, CommittedVerdict, PathWriters, RecordFiles, UnitCommitted, WriterAsk,
};
use crate::domain::shelf::contrast::ContrastGate;
use crate::domain::shelf::kept::UnreadFile;
use crate::domain::shelf::ledger::RecordProblem;
use crate::domain::shelf::schema::ShelfDecl;
use crate::domain::shelf::stored::{StoredAt, StoredContent, StoredName};

use super::fake_tests::{FakeBefore, FakeShelf, block_on, decls, fr, path};
use super::ports::{CommitsReading, LedgerAppend, LedgerContents, UnreadableRecord, UnreadableWhy};
use super::state::Side;
use super::{ContrastReport, JudgeRequest, Judgement, ShelfApp};

fn named(name: &str) -> StoredContent {
    StoredContent::Named(StoredName::from_validated(name.to_owned()))
}

/// A map in which `alice` (the fake's actor) commits as `alice@example.org` and keeps
/// it.
fn map() -> CommitsReading {
    CommitsReading::Read {
        decl: Ok(CommitsDecl {
            keepers: vec!["alice".to_owned()],
            identities: vec![IdentityDecl {
                id: "alice".to_owned(),
                emails: vec!["alice@example.org".to_owned()],
                names: vec!["alice".to_owned()],
                ran_for: None,
            }],
        }),
        stored: named("m1"),
    }
}

fn alice() -> CommitBy {
    CommitBy {
        commit: CommitName::new("c1").unwrap(),
        author: CommitAuthor::Email(AuthorEmail::new("alice@example.org").unwrap()),
    }
}

/// FR-1, with nothing before, and the same declaration at both sides.
fn app() -> ShelfApp<FakeShelf> {
    let fake = FakeShelf::new().with_files(vec![fr(1, "slow", &[])]);
    *fake.before.lock().unwrap() = Some(FakeBefore {
        readings: vec![fr(1, "slow", &[])],
        ..FakeBefore::default()
    });
    ShelfApp::new(fake)
}

/// The same, with FR-1 denied at the side after: a record the change added.
fn app_with_a_record() -> ShelfApp<FakeShelf> {
    let mut app = app();
    block_on(app.judge(JudgeRequest {
        judgement: Judgement::Deny { reason: None },
        reference: "FR-1".parse().unwrap(),
        by: Default::default(),
    }))
    .unwrap();
    app
}

fn contrast(app: &ShelfApp<FakeShelf>) -> ContrastReport {
    block_on(app.contrast()).unwrap()
}

#[test]
fn a_judgement_the_domain_answers_asks_no_writer() {
    // No map: no rule.
    let added = app_with_a_record();
    let report = contrast(&added);
    assert_eq!(report.committed, Committed::NoRule);
    assert!(added.ports().writers_asked().is_empty());
    // A map the same at both sides, and nothing added.
    let same = app();
    same.ports().map_at(Side::Before, map());
    same.ports().map_at(Side::After, map());
    let report = contrast(&same);
    assert_eq!(report.committed, Committed::Judged(Vec::new()));
    assert_eq!(report.gate, ContrastGate::Passes);
    assert!(same.ports().writers_asked().is_empty());
}

#[test]
fn the_writers_are_asked_once_with_the_files_the_ledger_port_gave() {
    let app = app_with_a_record();
    app.ports().map_at(Side::Before, map());
    app.ports().map_at(Side::After, map());
    app.ports().answer_writers(Ok(PathWriters::Wrote {
        wrote_after: NonEmptyVec::new(alice(), Vec::new()),
        touched: NonEmptyVec::new(alice(), Vec::new()),
    }));
    let report = contrast(&app);
    let record = app.ports().records().remove(0);
    // The file of the record, as the ledger port read it (`LedgerContents.files`).
    let file = app.ports().path_of(&record);
    assert_eq!(
        app.ports().writers_asked(),
        [vec![WriterAsk::LedgerFile(file)]]
    );
    assert_eq!(report.committed.verdict(), CommittedVerdict::Admitted);
    assert!(report.gate.passes());
    // Both sides' maps were read.
    let reads = app
        .ports()
        .commits_calls()
        .into_iter()
        .filter(|call| *call == "commits.read")
        .count();
    assert_eq!(reads, 2);
}

#[test]
fn the_map_is_read_at_a_side_whose_declaration_cannot_be_used() {
    let app = app_with_a_record();
    let mut twice = decls();
    twice.push(decls().remove(0));
    app.ports().before.lock().unwrap().as_mut().unwrap().decl = Some(ShelfDecl::of_books(twice));
    app.ports().map_at(Side::Before, map());
    app.ports().map_at(Side::After, map());
    let report = contrast(&app);
    assert!(report.declared_before.is_some());
    // The rule of the map before reads the record the change added: no commit wrote it.
    assert_eq!(app.ports().writers_asked().len(), 1);
    assert_eq!(report.committed.verdict(), CommittedVerdict::CannotTell);
    assert!(!report.gate.passes());
}

/// A file of the ledger that is no record, whose content at its side is `stored`.
fn broken(stored: &str) -> UnreadableRecord {
    UnreadableRecord {
        file: path(".whyshelf/ledger/broken.json"),
        why: UnreadableWhy::NotARecord(RecordProblem::NotAMap),
        stored: StoredAt::Content(named(stored)),
    }
}

#[test]
fn the_content_of_a_file_that_is_no_record_reaches_the_rule() {
    for (before, after, unit) in [("u1", "u1", false), ("u1", "u2", true)] {
        let app = app();
        app.ports().map_at(Side::Before, map());
        app.ports().map_at(Side::After, map());
        app.ports()
            .unreadable_before
            .lock()
            .unwrap()
            .push(broken(before));
        app.ports().unreadable.lock().unwrap().push(broken(after));
        let report = contrast(&app);
        let expected = if unit {
            Committed::Judged(vec![UnitCommitted::Unreadable(UnreadFile::NoRecord(path(
                ".whyshelf/ledger/broken.json",
            )))])
        } else {
            Committed::Judged(Vec::new())
        };
        assert_eq!(report.committed, expected, "{before} {after}");
    }
}

#[test]
fn a_ledger_read_by_default_holds_no_file_of_a_record() {
    assert_eq!(LedgerContents::default().files, RecordFiles::new());
}
