//! Tests of who committed what a change wrote: the units [`CommittedAsk::of`] finds and
//! whether it asks, what [`Pending::answer`] makes of the writers, and the one
//! classification ([`Committed::verdict`]).

use crate::domain::location::RelPath;
use crate::domain::shelf::build::Shelf;
use crate::domain::shelf::commits::{
    AuthorEmail, CommitRefusal, CommitsDecl, CommitsUnread, CommitsUnusable, IdentityDecl,
    KeepRefusal, NotAFile, RanForDecl,
};
use crate::domain::shelf::fixtures_tests::{approve_as, fr, ledger, path, shelf};
use crate::domain::shelf::ledger::Record;
use crate::domain::shelf::stored::{StoredContent, StoredName};

use super::*;

fn s() -> Shelf {
    shelf(vec![fr(1, &[]), fr(2, &[])])
}

/// The approval `judgement` of FR-`subject` whose actor is `name`.
fn approval(name: &str, subject: u128, judgement: u128) -> Record {
    approve_as(
        &s(),
        &ledger(Vec::new()),
        subject,
        judgement,
        (name, 10, None),
    )
}

fn file_of(judgement: u128) -> RelPath {
    path(&format!(".whyshelf/ledger/{judgement}.json"))
}

/// The files of `records`, each read from the file of its judgement number.
fn files_of(records: &[(&Record, u128)]) -> RecordFiles {
    let mut files = RecordFiles::new();
    for (record, judgement) in records {
        files.insert(record.id(), record.hash(), file_of(*judgement));
    }
    files
}

fn identity(id: &str, email: &str, names: &[&str]) -> IdentityDecl {
    IdentityDecl {
        id: id.to_owned(),
        emails: vec![email.to_owned()],
        names: names.iter().map(|n| (*n).to_owned()).collect(),
        ran_for: None,
    }
}

/// The map of the examples: ana keeps it; the agent writes as coder, and may write
/// records of the kind `same` for ana.
fn example_decl() -> CommitsDecl {
    let mut agent = identity("agent", "agent@example.org", &["coder"]);
    agent.ran_for = Some(RanForDecl {
        names: vec!["ana".to_owned()],
        kinds: vec!["same".to_owned()],
    });
    CommitsDecl {
        keepers: vec!["ana".to_owned()],
        identities: vec![identity("ana", "ana@example.org", &["ana"]), agent],
    }
}

fn named(name: &str) -> StoredContent {
    StoredContent::Named(StoredName::from_validated(name.to_owned()))
}

/// The map of the examples, its content named `stored`.
fn rule_at(stored: &str) -> CommitsFile {
    CommitsFile::Rule {
        rule: CommitRule::from_decl(example_decl()).unwrap(),
        stored: named(stored),
    }
}

fn unusable_at(stored: &str) -> CommitsFile {
    CommitsFile::Unusable {
        stored: named(stored),
        why: CommitsUnusable::NotRead(CommitsUnread::NotText),
    }
}

fn commit(name: &str, email: &str) -> CommitBy {
    CommitBy {
        commit: CommitName::new(name).unwrap(),
        author: CommitAuthor::Email(AuthorEmail::new(email).unwrap()),
    }
}

fn ana() -> CommitBy {
    commit("c-ana", "ana@example.org")
}

fn agent() -> CommitBy {
    commit("c-agent", "agent@example.org")
}

/// What one commit wrote and was the only one to touch.
fn wrote(by: CommitBy) -> PathWriters {
    PathWriters::Wrote {
        wrote_after: NonEmptyVec::new(by.clone(), Vec::new()),
        touched: NonEmptyVec::new(by, Vec::new()),
    }
}

fn unread(file: &str, stored: StoredAt) -> UnreadAt {
    UnreadAt {
        file: UnreadFile::NoRecord(path(file)),
        stored,
    }
}

/// The two ends of a change.
struct Ends<'a> {
    maps: (&'a CommitsFile, &'a CommitsFile),
    ledgers: (&'a [Record], &'a [Record]),
    unread: (&'a [UnreadAt], &'a [UnreadAt]),
    files: &'a RecordFiles,
}

/// What the rule makes of `ends`, the writers answered by `writers` when asked: the
/// asks (none when it did not ask) and the answer.
fn judge(
    ends: &Ends<'_>,
    writers: impl FnOnce(&WriterAsks) -> ChangeCommits,
) -> (Option<Vec<WriterAsk>>, Committed) {
    let changes = RecordChanges::between(ends.ledgers.0, ends.ledgers.1);
    let asked = CommittedAsk::of(
        ends.maps.0,
        ends.maps.1,
        ends.unread.0,
        CommittedLedger {
            files: ends.files,
            unreadable: ends.unread.1,
        },
        &changes,
    );
    match asked {
        CommittedAsk::Answered(committed) => (None, committed),
        CommittedAsk::NeedsWriters(pending) => {
            let asks: Vec<WriterAsk> = pending.asks().iter().cloned().collect();
            let commits = writers(pending.asks());
            (Some(asks), pending.answer(commits))
        }
    }
}

/// Every path answered the same way.
fn all(answer: PathWriters) -> impl FnOnce(&WriterAsks) -> ChangeCommits {
    move |asks| ChangeCommits::Read(asks.answered(|_| answer.clone()))
}

fn never() -> impl FnOnce(&WriterAsks) -> ChangeCommits {
    |asks| panic!("asked {asks:?}")
}

/// One record added by a change, read from its file, the map the same at both ends.
fn one_record(
    record: &Record,
    writers: impl FnOnce(&WriterAsks) -> ChangeCommits,
) -> (Option<Vec<WriterAsk>>, Committed) {
    let map = rule_at("m1");
    let files = files_of(&[(record, 1001)]);
    let after = [record.clone()];
    judge(
        &Ends {
            maps: (&map, &map),
            ledgers: (&[], &after),
            unread: (&[], &[]),
            files: &files,
        },
        writers,
    )
}

/// The writes of the one record of `committed`.
fn record_writes(committed: &Committed) -> &RecordWrites {
    match committed {
        Committed::Judged(units) => match units.as_slice() {
            [UnitCommitted::Record { writes, .. }] => writes,
            other => panic!("{other:?}"),
        },
        other => panic!("{other:?}"),
    }
}

/// The writes of the one file of the one record of `committed`.
fn file_writes(committed: &Committed) -> &FileWrites {
    match record_writes(committed) {
        RecordWrites::Files(files) if files.len() == 1 => &files.first().writes,
        other => panic!("{other:?}"),
    }
}

/// The writes of the map, the last unit of `committed`.
fn map_writes(committed: &Committed) -> &MapWrites {
    match committed {
        Committed::Judged(units) => match units.last() {
            Some(UnitCommitted::Map { writes }) => writes,
            other => panic!("{other:?}"),
        },
        other => panic!("{other:?}"),
    }
}

// 1
#[test]
fn a_base_with_no_map_has_no_rule_and_asks_nothing() {
    let record = approval("coder", 1, 1001);
    let after = [record.clone()];
    let files = files_of(&[(&record, 1001)]);
    let map_after = rule_at("m1");
    let (asks, committed) = judge(
        &Ends {
            maps: (&CommitsFile::Absent, &map_after),
            ledgers: (&[], &after),
            unread: (&[], &[]),
            files: &files,
        },
        never(),
    );
    assert_eq!(asks, None);
    assert_eq!(committed, Committed::NoRule);
    assert_eq!(committed.verdict(), CommittedVerdict::NoRule);
    assert!(committed.passes());
}

// 2
#[test]
fn a_change_that_writes_nothing_under_a_rule_is_judged_empty_and_admitted() {
    let record = approval("ana", 1, 1001);
    let both = [record.clone()];
    let files = files_of(&[(&record, 1001)]);
    let map = rule_at("m1");
    let (asks, committed) = judge(
        &Ends {
            maps: (&map, &map),
            ledgers: (&both, &both),
            unread: (&[], &[]),
            files: &files,
        },
        never(),
    );
    assert_eq!(asks, None);
    assert_eq!(committed, Committed::Judged(Vec::new()));
    assert_eq!(committed.verdict(), CommittedVerdict::Admitted);
    assert!(committed.passes());
}

// 3
#[test]
fn ana_committing_her_own_approval_is_admitted() {
    let record = approval("ana", 1, 1001);
    let (asks, committed) = one_record(&record, all(wrote(ana())));
    assert_eq!(asks, Some(vec![WriterAsk::LedgerFile(file_of(1001))]));
    let Committed::Judged(units) = &committed else {
        panic!("{committed:?}");
    };
    let [
        UnitCommitted::Record {
            id, by, kind, docs, ..
        },
    ] = units.as_slice()
    else {
        panic!("{units:?}");
    };
    assert_eq!(*id, record.id());
    assert_eq!(by, record.attribution());
    assert_eq!(*kind, DecideKind::Approve);
    assert_eq!(
        docs,
        &BTreeSet::from([crate::domain::shelf::fixtures_tests::docid(1)])
    );
    assert_eq!(
        file_writes(&committed),
        &FileWrites::Commits(NonEmptyVec::new(
            (ana(), CommitPermission::AsItself),
            Vec::new()
        ))
    );
    assert_eq!(committed.verdict(), CommittedVerdict::Admitted);
}

// 4
#[test]
fn the_agent_committing_anas_approval_is_refused() {
    let record = approval("ana", 1, 1001);
    let (_, committed) = one_record(&record, all(wrote(agent())));
    let FileWrites::Commits(commits) = file_writes(&committed) else {
        panic!("{committed:?}");
    };
    assert!(matches!(
        commits.first().1,
        CommitPermission::Refused(CommitRefusal::NotItsName { .. })
    ));
    assert_eq!(committed.verdict(), CommittedVerdict::Refused);
    assert!(!committed.passes());
}

// 5
#[test]
fn an_agent_among_the_commits_that_touched_the_file_is_refused() {
    let record = approval("ana", 1, 1001);
    let (_, committed) = one_record(
        &record,
        all(PathWriters::Wrote {
            wrote_after: NonEmptyVec::new(ana(), Vec::new()),
            touched: NonEmptyVec::new(agent(), vec![ana()]),
        }),
    );
    assert_eq!(committed.verdict(), CommittedVerdict::Refused);
}

// 6, 7, 7b
#[test]
fn no_commit_a_link_or_no_file_at_the_end_after_cannot_tell() {
    let record = approval("ana", 1, 1001);
    for (answer, writes) in [
        (PathWriters::NoCommit, FileWrites::NoCommit),
        (PathWriters::ThroughLink, FileWrites::ThroughLink),
        (PathWriters::NotAFile, FileWrites::NotAFile),
    ] {
        let (_, committed) = one_record(&record, all(answer));
        assert_eq!(file_writes(&committed), &writes);
        assert_eq!(committed.verdict(), CommittedVerdict::CannotTell);
    }
}

// 8
#[test]
fn ends_between_which_no_history_of_writers_is_read_cannot_tell() {
    let record = approval("ana", 1, 1001);
    for not in [
        NotCommits::NotYetCommitted,
        NotCommits::Directories,
        NotCommits::HistoryCutShort,
        NotCommits::EndsNotInLine,
    ] {
        let (asks, committed) = one_record(&record, move |_| ChangeCommits::NotCommits(not));
        assert!(asks.is_some());
        assert_eq!(record_writes(&committed), &RecordWrites::NotCommits(not));
        assert_eq!(committed.verdict(), CommittedVerdict::CannotTell);
    }
}

// 9
#[test]
fn a_record_read_from_no_path_is_unplaced_and_nothing_is_asked() {
    let record = approval("ana", 1, 1001);
    let after = [record];
    let map = rule_at("m1");
    let (asks, committed) = judge(
        &Ends {
            maps: (&map, &map),
            ledgers: (&[], &after),
            unread: (&[], &[]),
            files: &RecordFiles::new(),
        },
        never(),
    );
    assert_eq!(asks, None);
    assert_eq!(record_writes(&committed), &RecordWrites::Unplaced);
    assert_eq!(committed.verdict(), CommittedVerdict::CannotTell);
}

// 10
#[test]
fn a_record_the_end_before_has_is_no_unit() {
    let before_only = approval("coder", 1, 1001);
    let both = approval("coder", 2, 1002);
    let before = [before_only.clone(), both.clone()];
    let after = [both.clone()];
    let files = files_of(&[(&both, 1002)]);
    let map = rule_at("m1");
    let (asks, committed) = judge(
        &Ends {
            maps: (&map, &map),
            ledgers: (&before, &after),
            unread: (&[], &[]),
            files: &files,
        },
        never(),
    );
    assert_eq!(asks, None);
    assert_eq!(committed, Committed::Judged(Vec::new()));
}

/// The units a change makes of the unreadable files `before` and `after`, nothing
/// else written.
fn unreadable_units(
    before: &[UnreadAt],
    after: &[UnreadAt],
) -> (Option<Vec<WriterAsk>>, Committed) {
    let map = rule_at("m1");
    judge(
        &Ends {
            maps: (&map, &map),
            ledgers: (&[], &[]),
            unread: (before, after),
            files: &RecordFiles::new(),
        },
        never(),
    )
}

// 11
#[test]
fn a_new_file_that_cannot_be_read_is_a_unit_that_cannot_tell() {
    let file = ".whyshelf/ledger/x.json";
    let (asks, committed) = unreadable_units(&[], &[unread(file, StoredAt::Content(named("u1")))]);
    assert_eq!(asks, None);
    assert_eq!(
        committed,
        Committed::Judged(vec![UnitCommitted::Unreadable(UnreadFile::NoRecord(path(
            file
        )))])
    );
    assert_eq!(committed.verdict(), CommittedVerdict::CannotTell);
}

// 12, 13, 13b
#[test]
fn a_file_that_cannot_be_read_is_a_unit_unless_the_end_before_has_the_same_content_at_its_path() {
    let file = ".whyshelf/ledger/x.json";
    let content = |name: &str| StoredAt::Content(named(name));
    // Another content at the same path.
    let (_, other) = unreadable_units(
        &[unread(file, content("u1"))],
        &[unread(file, content("u2"))],
    );
    assert_eq!(other.verdict(), CommittedVerdict::CannotTell);
    // The same content at the same path.
    let (_, same) = unreadable_units(
        &[unread(file, content("u1"))],
        &[unread(file, content("u1"))],
    );
    assert_eq!(same, Committed::Judged(Vec::new()));
    // A link at both ends: equal values, and not the same content.
    let (_, linked) = unreadable_units(
        &[unread(file, StoredAt::ThroughLink)],
        &[unread(file, StoredAt::ThroughLink)],
    );
    assert_eq!(
        linked,
        Committed::Judged(vec![UnitCommitted::Unreadable(UnreadFile::NoRecord(path(
            file
        )))])
    );
}

/// The map changed from `before` to `after`, nothing else written.
fn map_change(
    before: &CommitsFile,
    after: &CommitsFile,
    writers: impl FnOnce(&WriterAsks) -> ChangeCommits,
) -> (Option<Vec<WriterAsk>>, Committed) {
    judge(
        &Ends {
            maps: (before, after),
            ledgers: (&[], &[]),
            unread: (&[], &[]),
            files: &RecordFiles::new(),
        },
        writers,
    )
}

// 14
#[test]
fn the_agent_changing_the_map_is_refused() {
    let (asks, committed) = map_change(&rule_at("m1"), &rule_at("m2"), all(wrote(agent())));
    assert_eq!(asks, Some(vec![WriterAsk::CommitsFile]));
    let MapWrites::Commits(commits) = map_writes(&committed) else {
        panic!("{committed:?}");
    };
    assert!(matches!(
        commits.first().1,
        KeepPermission::Refused(KeepRefusal::NotAKeeper { .. })
    ));
    assert_eq!(committed.verdict(), CommittedVerdict::Refused);
}

// 15
#[test]
fn a_keeper_changing_the_map_is_admitted() {
    let (_, committed) = map_change(&rule_at("m1"), &rule_at("m2"), all(wrote(ana())));
    assert_eq!(
        map_writes(&committed),
        &MapWrites::Commits(NonEmptyVec::new(
            (ana(), KeepPermission::Keeper),
            Vec::new()
        ))
    );
    assert_eq!(committed.verdict(), CommittedVerdict::Admitted);
}

// 16, 16b
#[test]
fn a_map_no_commit_wrote_or_that_is_no_file_after_cannot_tell() {
    for (answer, writes) in [
        (PathWriters::NoCommit, MapWrites::NoCommit),
        (PathWriters::NotAFile, MapWrites::NotAFile),
        (PathWriters::ThroughLink, MapWrites::ThroughLink),
    ] {
        let after = match answer {
            PathWriters::NotAFile => CommitsFile::NotAFile(NotAFile::Dir),
            _ => rule_at("m2"),
        };
        let (_, committed) = map_change(&rule_at("m1"), &after, all(answer));
        assert_eq!(map_writes(&committed), &writes);
        assert_eq!(committed.verdict(), CommittedVerdict::CannotTell);
    }
}

// 17
#[test]
fn a_keeper_removing_the_map_is_admitted() {
    let (asks, committed) = map_change(&rule_at("m1"), &CommitsFile::Absent, all(wrote(ana())));
    assert_eq!(asks, Some(vec![WriterAsk::CommitsFile]));
    assert_eq!(committed.verdict(), CommittedVerdict::Admitted);
}

// 18, 19
#[test]
fn a_change_of_the_map_under_a_base_whose_map_cannot_be_used_cannot_tell() {
    for after in [CommitsFile::Absent, rule_at("m2")] {
        let (asks, committed) = map_change(&unusable_at("m1"), &after, never());
        assert_eq!(asks, None);
        assert_eq!(
            committed,
            Committed::BaseUnusable {
                why: BaseUnusable::Unusable(CommitsUnusable::NotRead(CommitsUnread::NotText)),
                units: vec![UnaskedUnit::Map],
            }
        );
        assert_eq!(committed.verdict(), CommittedVerdict::CannotTell);
    }
}

// 20
#[test]
fn a_base_whose_map_cannot_be_used_and_a_change_that_writes_nothing_pass_and_say_why() {
    let base = unusable_at("m1");
    let (asks, committed) = map_change(&base, &base, never());
    assert_eq!(asks, None);
    assert_eq!(
        committed,
        Committed::BaseUnusable {
            why: BaseUnusable::Unusable(CommitsUnusable::NotRead(CommitsUnread::NotText)),
            units: Vec::new(),
        }
    );
    assert_eq!(committed.verdict(), CommittedVerdict::Admitted);
    assert!(committed.passes());
}

// 21
#[test]
fn the_rule_reads_the_map_alone_and_no_declaration_of_the_books() {
    // The judgement is given no declaration: what the base's declaration is, sound or
    // not, does not reach it. A record committed by its name under a sound map passes.
    let record = approval("ana", 1, 1001);
    let (_, committed) = one_record(&record, all(wrote(ana())));
    assert_eq!(committed.verdict(), CommittedVerdict::Admitted);
}

// 22, 22b
#[test]
fn a_base_whose_map_is_a_link_or_a_directory_cannot_be_used() {
    let record = approval("ana", 1, 1001);
    let after = [record.clone()];
    let files = files_of(&[(&record, 1001)]);
    for (base, why) in [
        (CommitsFile::ThroughLink, BaseUnusable::ThroughLink),
        (
            CommitsFile::NotAFile(NotAFile::Dir),
            BaseUnusable::NotAFile(NotAFile::Dir),
        ),
    ] {
        let (asks, committed) = judge(
            &Ends {
                maps: (&base, &base),
                ledgers: (&[], &after),
                unread: (&[], &[]),
                files: &files,
            },
            never(),
        );
        assert_eq!(asks, None);
        let Committed::BaseUnusable { why: told, units } = &committed else {
            panic!("{committed:?}");
        };
        assert_eq!(told, &why);
        // The record, and the map itself: a map that is a link or no file at both ends
        // is not the same at them (`CommitsFile::changed`), so its "change" is a unit too.
        assert!(
            matches!(
                units.as_slice(),
                [UnaskedUnit::Record { .. }, UnaskedUnit::Map]
            ),
            "{units:?}"
        );
        assert_eq!(committed.verdict(), CommittedVerdict::CannotTell);
    }
}

// 23
#[test]
fn a_unit_refused_and_one_that_cannot_tell_are_refused() {
    let refused = approval("ana", 1, 1001);
    let untold = approval("ana", 2, 1002);
    let after = [refused.clone(), untold.clone()];
    let files = files_of(&[(&refused, 1001), (&untold, 1002)]);
    let map = rule_at("m1");
    let (_, committed) = judge(
        &Ends {
            maps: (&map, &map),
            ledgers: (&[], &after),
            unread: (&[], &[]),
            files: &files,
        },
        |asks| {
            ChangeCommits::Read(asks.answered(|ask| {
                if *ask == WriterAsk::LedgerFile(file_of(1001)) {
                    wrote(agent())
                } else {
                    PathWriters::NoCommit
                }
            }))
        },
    );
    assert_eq!(committed.verdict(), CommittedVerdict::Refused);
}

// 24
#[test]
fn the_answers_are_one_per_ask_with_the_asks_as_keys() {
    let asks = WriterAsks(NonEmptySet::new(
        WriterAsk::CommitsFile,
        [
            WriterAsk::LedgerFile(file_of(1)),
            WriterAsk::LedgerFile(file_of(2)),
        ],
    ));
    let mut seen = Vec::new();
    let answers = asks.answered(|ask| {
        seen.push(ask.clone());
        PathWriters::NoCommit
    });
    let keys: Vec<WriterAsk> = answers.0.keys().cloned().collect();
    let asked: Vec<WriterAsk> = asks.iter().cloned().collect();
    assert_eq!(keys, asked);
    assert_eq!(seen, asked);
    assert_eq!(answers.0.len(), 3);
}

// 25
#[test]
fn a_map_whose_stored_content_is_the_same_at_both_ends_is_no_unit() {
    // The content a reading sees differs (as when a change of the attributes turns it
    // otherwise), and what the ends keep is the same: no change of the map.
    let (asks, committed) = map_change(&rule_at("m1"), &rule_at("m1"), never());
    assert_eq!(asks, None);
    assert_eq!(committed, Committed::Judged(Vec::new()));
    assert_eq!(committed.verdict(), CommittedVerdict::Admitted);
}

// 26
#[test]
fn a_new_persons_record_is_refused_until_the_base_knows_their_email() {
    let record = approval("bo", 1, 1001);
    let bo = || commit("c-bo", "bo@example.org");
    let (_, unknown) = one_record(&record, all(wrote(bo())));
    let FileWrites::Commits(commits) = file_writes(&unknown) else {
        panic!("{unknown:?}");
    };
    assert_eq!(
        commits.first().1,
        CommitPermission::Refused(CommitRefusal::UnknownAuthor)
    );
    assert_eq!(unknown.verdict(), CommittedVerdict::Refused);

    // A base whose map holds bo's identity.
    let mut decl = example_decl();
    decl.identities
        .push(identity("bo", "bo@example.org", &["bo"]));
    let map = CommitsFile::Rule {
        rule: CommitRule::from_decl(decl).unwrap(),
        stored: named("m2"),
    };
    let files = files_of(&[(&record, 1001)]);
    let after = [record.clone()];
    let (_, known) = judge(
        &Ends {
            maps: (&map, &map),
            ledgers: (&[], &after),
            unread: (&[], &[]),
            files: &files,
        },
        all(wrote(bo())),
    );
    assert_eq!(
        file_writes(&known),
        &FileWrites::Commits(NonEmptyVec::new(
            (bo(), CommitPermission::AsItself),
            Vec::new()
        ))
    );
    assert_eq!(known.verdict(), CommittedVerdict::Admitted);
}
