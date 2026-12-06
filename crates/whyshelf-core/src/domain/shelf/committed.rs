//! Whether what a change wrote was committed by an identity the map of the base lets
//! write it: [`CommittedAsk::of`], which tells what the change wrote that the rule asks
//! about (the units) and whether the writers must be asked; [`Pending::answer`], which
//! reads the writers; and [`Committed::verdict`], the one classification.
//!
//! The rule is read from the map of the end before (the base), never from the change:
//! a change cannot loosen the rule that judges it, and a change of the map is judged by
//! the keepers of the base. What a change wrote is asked about, and nothing the base
//! held:
//!
//! | unit | when | passes when |
//! |---|---|---|
//! | a record | the end after has it and the end before has not, by (identity, hash) ([`RecordChanges::new_records`]) | each file it was read from was written by a commit of the change (no link on the way, a file at the end after), and every commit of the change that touched the file is by an identity that may write the record's names ([`CommitRule::admits`]) |
//! | a file of the ledger that cannot be read | the end before has no file at its path whose content is the same ([`StoredAt::same`]) | never: its names cannot be read, so it cannot tell |
//! | the map | its file differs at the two ends ([`CommitsFile::changed`]) | it was written by a commit of the change (no link on the way, a file or nothing at the end after), and every commit of the change that touched it is by a keeper ([`CommitRule::keeps`]) |
//!
//! What cannot be told to have been written so does not pass: a unit whose writers
//! cannot be read, a file read through a link or that is no file at the end after, a
//! content no commit of the change wrote (a merge's resolution), ends between which no
//! history of who wrote what can be read ([`NotCommits`]).
//!
//! | the base's map ([`CommitsFile::state`]) | answer |
//! |---|---|
//! | absent | [`Committed::NoRule`]: nothing is asked |
//! | there and cannot be used | [`Committed::BaseUnusable`], with every unit told and none asked: it passes only when there is none |
//! | a rule | [`Committed::Judged`], each unit with what its writers came to |
//!
//! The domain reads no history: the writers come from the adapter as an answer made
//! from the asks only ([`WriterAsks::answered`]), so no ask is left without an answer
//! and none is added.

use std::collections::{BTreeMap, BTreeSet};

use crate::domain::actor::Attribution;
use crate::domain::id::DocId;
use crate::domain::location::RelPath;
use crate::domain::nonempty::{NonEmptySet, NonEmptyVec};

use super::change_gate::CommitName;
use super::commits::{
    BaseUnusable, CommitAuthor, CommitPermission, CommitRule, CommitsFile, KeepPermission, MapState,
};
use super::kept::UnreadFile;
use super::ledger::changes::RecordChanges;
use super::ledger::{JudgementId, RecordHash};
use super::schema::DecideKind;
use super::stored::StoredAt;

/// The files each record of the end after was read from, by (id, hash).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecordFiles(BTreeMap<(JudgementId, RecordHash), NonEmptySet<RelPath>>);

impl RecordFiles {
    /// No file of any record.
    pub fn new() -> Self {
        Self::default()
    }

    /// One more file the record of `id` and `hash` was read from.
    pub fn insert(&mut self, id: JudgementId, hash: RecordHash, file: RelPath) {
        match self.0.get_mut(&(id, hash)) {
            Some(files) => files.insert(file),
            None => {
                self.0.insert((id, hash), NonEmptySet::new(file, []));
            }
        }
    }

    /// The files the record of `id` and `hash` was read from; none when it was read from
    /// no path of the project.
    pub fn get(&self, id: JudgementId, hash: RecordHash) -> Option<&NonEmptySet<RelPath>> {
        self.0.get(&(id, hash))
    }
}

/// A file of the ledger that cannot be read as a record, with its content's identity
/// at its end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnreadAt {
    /// The file, by what it may hold.
    pub file: UnreadFile,
    /// Its content's identity, or that it was read through a link.
    pub stored: StoredAt,
}

/// What the rule reads of the ledger after, beside the records [`RecordChanges`] holds.
#[derive(Debug, Clone, Copy)]
pub struct CommittedLedger<'a> {
    /// The files each record was read from.
    pub files: &'a RecordFiles,
    /// The files that cannot be read as a record.
    pub unreadable: &'a [UnreadAt],
}

/// A commit, and who wrote it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitBy {
    /// The commit.
    pub commit: CommitName,
    /// Who wrote it.
    pub author: CommitAuthor,
}

/// One path the rule asks about who wrote it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WriterAsk {
    /// A file of the ledger a new record was read from.
    LedgerFile(RelPath),
    /// The file of the map.
    CommitsFile,
}

/// The asks of one judgement; the answers can only be made from them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriterAsks(NonEmptySet<WriterAsk>);

impl WriterAsks {
    /// Every ask, in order.
    pub fn iter(&self) -> std::collections::btree_set::Iter<'_, WriterAsk> {
        self.0.as_set().iter()
    }

    /// The answers, one per ask, made by `answer` (the adapter): no ask is left
    /// without one and none is added.
    pub fn answered(&self, mut answer: impl FnMut(&WriterAsk) -> PathWriters) -> WriterAnswers {
        WriterAnswers(self.iter().map(|ask| (ask.clone(), answer(ask))).collect())
    }
}

/// The answers to [`WriterAsks`], one per ask: made by [`WriterAsks::answered`] only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriterAnswers(BTreeMap<WriterAsk, PathWriters>);

impl WriterAnswers {
    /// The answer for `ask`; none for an ask these answers were not made from.
    pub fn get(&self, ask: &WriterAsk) -> Option<&PathWriters> {
        self.0.get(ask)
    }
}

/// Who wrote what the end after holds at one path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathWriters {
    /// The commits between the ends that wrote what the end after holds there, and
    /// every commit between the ends that touched the path.
    Wrote {
        /// The commits that wrote what the end after holds there.
        wrote_after: NonEmptyVec<CommitBy>,
        /// Every commit that touched the path.
        touched: NonEmptyVec<CommitBy>,
    },
    /// No commit between the ends wrote what the end after holds there.
    NoCommit,
    /// The path, or a directory above it, is a link at the end after.
    ThroughLink,
    /// The end after holds no file there (a directory, another kind).
    NotAFile,
}

/// What the adapter answers: who wrote each path asked, or why who wrote what between
/// the ends cannot be told at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangeCommits {
    /// Who wrote each path asked.
    Read(WriterAnswers),
    /// Why it cannot be told.
    NotCommits(NotCommits),
}

/// Why who wrote what between the ends cannot be told at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NotCommits {
    /// The end after is not a commit yet: what it holds was written by no one the
    /// history names.
    NotYetCommitted,
    /// The ends are directories: they keep no history of who wrote what.
    Directories,
    /// The history between the ends is not all there.
    HistoryCutShort,
    /// The earlier end is not before the later one: there is no history between them
    /// to read.
    EndsNotInLine,
}

/// One unit the change wrote, as the rule judged it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnitCommitted {
    /// A record the change added.
    Record {
        /// Its identity.
        id: JudgementId,
        /// The names it is written under.
        by: Attribution,
        /// Its kind.
        kind: DecideKind,
        /// The documents it is about ([`RecordChanges::docs_reached`]).
        docs: BTreeSet<DocId>,
        /// Who wrote its files.
        writes: RecordWrites,
    },
    /// A file of the ledger that cannot be read as a record: it cannot tell (its path
    /// is [`UnreadFile::path`]).
    Unreadable(UnreadFile),
    /// The map.
    Map {
        /// Who wrote it.
        writes: MapWrites,
    },
}

/// Who wrote the files of a record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordWrites {
    /// Each file the record was read from, with who wrote it.
    Files(NonEmptyVec<RecordFileWrites>),
    /// Who wrote what between the ends cannot be told at all.
    NotCommits(NotCommits),
    /// The record was read from no path of the project.
    Unplaced,
}

/// One file of a record, with who wrote it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordFileWrites {
    /// The file.
    pub file: RelPath,
    /// Who wrote it.
    pub writes: FileWrites,
}

/// Who wrote one file of a record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileWrites {
    /// Every commit that touched it, each with whether its author may write the
    /// record's names.
    Commits(NonEmptyVec<(CommitBy, CommitPermission)>),
    /// No commit between the ends wrote what the end after holds there.
    NoCommit,
    /// The path, or a directory above it, is a link at the end after.
    ThroughLink,
    /// The end after holds no file there.
    NotAFile,
}

/// Who wrote the map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MapWrites {
    /// Every commit that touched it, each with whether its author may change it.
    Commits(NonEmptyVec<(CommitBy, KeepPermission)>),
    /// No commit between the ends wrote what the end after holds there.
    NoCommit,
    /// The path, or a directory above it, is a link at the end after.
    ThroughLink,
    /// The end after holds no file there.
    NotAFile,
    /// Who wrote what between the ends cannot be told at all.
    NotCommits(NotCommits),
}

/// A unit the change wrote while the base's map cannot be read: told, never asked
/// about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnaskedUnit {
    /// A record the change added.
    Record {
        /// Its identity.
        id: JudgementId,
        /// The names it is written under.
        by: Attribution,
        /// Its kind.
        kind: DecideKind,
        /// The documents it is about.
        docs: BTreeSet<DocId>,
    },
    /// A file of the ledger that cannot be read as a record.
    Unreadable(UnreadFile),
    /// The map.
    Map,
}

/// Who committed what the change wrote, against the map of the base.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Committed {
    /// The base has no map: no rule.
    NoRule,
    /// The base's map cannot be used: carried whether or not the change wrote a unit.
    BaseUnusable {
        /// Why.
        why: BaseUnusable,
        /// Every unit the change wrote (none, too).
        units: Vec<UnaskedUnit>,
    },
    /// The base's map is a rule.
    Judged(Vec<UnitCommitted>),
}

/// The verdict of one unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UnitVerdict {
    /// It was written by those the map lets write it.
    Admitted,
    /// A commit of it is by one the map does not let write it.
    Refused,
    /// Who wrote it cannot be told.
    CannotTell,
}

/// The verdict of who committed what the change wrote.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CommittedVerdict {
    /// The base has no map.
    NoRule,
    /// Every unit is admitted, or there is none.
    Admitted,
    /// A unit is refused.
    Refused,
    /// No unit is refused, and a unit cannot be told.
    CannotTell,
}

impl UnitCommitted {
    /// The verdict of the unit: refused when a commit of it is refused, else cannot
    /// tell when who wrote it cannot be told, else admitted.
    pub fn verdict(&self) -> UnitVerdict {
        match self {
            Self::Record { writes, .. } => match writes {
                RecordWrites::Files(files) => {
                    let refused = files.iter().any(|file| match &file.writes {
                        FileWrites::Commits(commits) => commits
                            .iter()
                            .any(|(_, said)| matches!(said, CommitPermission::Refused(_))),
                        FileWrites::NoCommit | FileWrites::ThroughLink | FileWrites::NotAFile => {
                            false
                        }
                    });
                    let untold = files
                        .iter()
                        .any(|file| !matches!(file.writes, FileWrites::Commits(_)));
                    if refused {
                        UnitVerdict::Refused
                    } else if untold {
                        UnitVerdict::CannotTell
                    } else {
                        UnitVerdict::Admitted
                    }
                }
                RecordWrites::NotCommits(_) | RecordWrites::Unplaced => UnitVerdict::CannotTell,
            },
            Self::Unreadable(_) => UnitVerdict::CannotTell,
            Self::Map { writes } => match writes {
                MapWrites::Commits(commits) => {
                    if commits
                        .iter()
                        .any(|(_, said)| matches!(said, KeepPermission::Refused(_)))
                    {
                        UnitVerdict::Refused
                    } else {
                        UnitVerdict::Admitted
                    }
                }
                MapWrites::NoCommit
                | MapWrites::ThroughLink
                | MapWrites::NotAFile
                | MapWrites::NotCommits(_) => UnitVerdict::CannotTell,
            },
        }
    }
}

impl Committed {
    /// The one classification: `NoRule`; `BaseUnusable` -> `CannotTell` when a unit is
    /// there, else `Admitted`; `Judged` -> `Refused` if a unit is, else `CannotTell` if
    /// a unit is, else `Admitted` (an empty `Judged` is `Admitted`).
    pub fn verdict(&self) -> CommittedVerdict {
        match self {
            Self::NoRule => CommittedVerdict::NoRule,
            Self::BaseUnusable { units, .. } => {
                if units.is_empty() {
                    CommittedVerdict::Admitted
                } else {
                    CommittedVerdict::CannotTell
                }
            }
            Self::Judged(units) => {
                let verdicts: Vec<UnitVerdict> = units.iter().map(UnitCommitted::verdict).collect();
                if verdicts.contains(&UnitVerdict::Refused) {
                    CommittedVerdict::Refused
                } else if verdicts.contains(&UnitVerdict::CannotTell) {
                    CommittedVerdict::CannotTell
                } else {
                    CommittedVerdict::Admitted
                }
            }
        }
    }

    /// Whether it passes: no rule, or admitted.
    pub fn passes(&self) -> bool {
        matches!(
            self.verdict(),
            CommittedVerdict::NoRule | CommittedVerdict::Admitted
        )
    }
}

/// The first stage: answered without asking, or the asks of who wrote what.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommittedAsk<'a> {
    /// Nothing is to be asked.
    Answered(Committed),
    /// Who wrote these paths is to be asked, and the answer read by
    /// [`Pending::answer`].
    NeedsWriters(Pending<'a>),
}

/// A record the change added, as the rule reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct NewRecord {
    id: JudgementId,
    by: Attribution,
    kind: DecideKind,
    docs: BTreeSet<DocId>,
    /// The files it was read from, in order; none when it was read from no path of the
    /// project.
    files: Option<NonEmptyVec<RelPath>>,
}

/// The rule, the units and the asks, waiting for who wrote what.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pending<'a> {
    rule: &'a CommitRule,
    records: Vec<NewRecord>,
    unreadable: Vec<UnreadFile>,
    asks: WriterAsks,
}

impl<'a> CommittedAsk<'a> {
    /// The units the change wrote, and whether who wrote them is to be asked; the state
    /// of the base's map is read from [`CommitsFile::state`] alone.
    pub fn of(
        map_before: &'a CommitsFile,
        map_after: &'a CommitsFile,
        unread_before: &'a [UnreadAt],
        after: CommittedLedger<'a>,
        changes: &RecordChanges<'a>,
    ) -> Self {
        let state = map_before.state();
        let records: Vec<NewRecord> = changes
            .new_records()
            .into_iter()
            .map(|record| NewRecord {
                id: record.id(),
                by: record.attribution().clone(),
                kind: record.kind(),
                docs: changes.docs_reached([record.id()]),
                files: after
                    .files
                    .get(record.id(), record.hash())
                    .and_then(|files| NonEmptyVec::from_vec(files.iter().cloned().collect()).ok()),
            })
            .collect();
        let unreadable: Vec<UnreadFile> = after
            .unreadable
            .iter()
            .filter(|now| {
                !unread_before.iter().any(|then| {
                    then.file.path() == now.file.path() && StoredAt::same(&then.stored, &now.stored)
                })
            })
            .map(|now| now.file.clone())
            .collect();
        let map = CommitsFile::changed(map_before, map_after);
        let rule = match state {
            MapState::Absent => return Self::Answered(Committed::NoRule),
            MapState::Unusable(why) => {
                let mut units: Vec<UnaskedUnit> = records
                    .into_iter()
                    .map(|record| UnaskedUnit::Record {
                        id: record.id,
                        by: record.by,
                        kind: record.kind,
                        docs: record.docs,
                    })
                    .collect();
                units.extend(unreadable.into_iter().map(UnaskedUnit::Unreadable));
                if map {
                    units.push(UnaskedUnit::Map);
                }
                return Self::Answered(Committed::BaseUnusable { why, units });
            }
            MapState::Rule(rule) => rule,
        };
        let mut asks: BTreeSet<WriterAsk> = records
            .iter()
            .filter_map(|record| record.files.as_ref())
            .flat_map(|files| files.iter().cloned().map(WriterAsk::LedgerFile))
            .collect();
        if map {
            asks.insert(WriterAsk::CommitsFile);
        }
        match NonEmptySet::from_set(asks) {
            Ok(asks) => Self::NeedsWriters(Pending {
                rule,
                records,
                unreadable,
                asks: WriterAsks(asks),
            }),
            // Nothing to ask: every record is unplaced, and the map is the same.
            Err(_) => {
                let mut units: Vec<UnitCommitted> = records
                    .into_iter()
                    .map(|record| UnitCommitted::Record {
                        id: record.id,
                        by: record.by,
                        kind: record.kind,
                        docs: record.docs,
                        writes: RecordWrites::Unplaced,
                    })
                    .collect();
                units.extend(unreadable.into_iter().map(UnitCommitted::Unreadable));
                Self::Answered(Committed::Judged(units))
            }
        }
    }
}

impl Pending<'_> {
    /// Who is to be asked about which paths.
    pub fn asks(&self) -> &WriterAsks {
        &self.asks
    }

    /// The second stage: what the writers come to, each commit that touched a unit read
    /// by [`CommitRule::admits`] (a record) or [`CommitRule::keeps`] (the map).
    pub fn answer(self, commits: ChangeCommits) -> Committed {
        let rule = self.rule;
        let mut units: Vec<UnitCommitted> = Vec::new();
        for record in self.records {
            let writes = match (&record.files, &commits) {
                (None, _) => RecordWrites::Unplaced,
                (Some(_), ChangeCommits::NotCommits(not)) => RecordWrites::NotCommits(*not),
                (Some(files), ChangeCommits::Read(answers)) => {
                    RecordWrites::Files(files_written(files, answers, |by| {
                        rule.admits(&by.author, &record.by, record.kind)
                    }))
                }
            };
            units.push(UnitCommitted::Record {
                id: record.id,
                by: record.by,
                kind: record.kind,
                docs: record.docs,
                writes,
            });
        }
        units.extend(self.unreadable.into_iter().map(UnitCommitted::Unreadable));
        if self.asks.0.as_set().contains(&WriterAsk::CommitsFile) {
            let writes = match &commits {
                ChangeCommits::NotCommits(not) => MapWrites::NotCommits(*not),
                ChangeCommits::Read(answers) => match answers.get(&WriterAsk::CommitsFile) {
                    Some(PathWriters::Wrote { touched, .. }) => {
                        MapWrites::Commits(touched.map(|by| (by.clone(), rule.keeps(&by.author))))
                    }
                    Some(PathWriters::ThroughLink) => MapWrites::ThroughLink,
                    Some(PathWriters::NotAFile) => MapWrites::NotAFile,
                    // An answer not made from these asks has nothing for it: it cannot
                    // be told, as when no commit wrote it.
                    Some(PathWriters::NoCommit) | None => MapWrites::NoCommit,
                },
            };
            units.push(UnitCommitted::Map { writes });
        }
        Committed::Judged(units)
    }
}

/// Each file of a record with who wrote it, each commit that touched it read by
/// `said`.
fn files_written(
    files: &NonEmptyVec<RelPath>,
    answers: &WriterAnswers,
    said: impl Fn(&CommitBy) -> CommitPermission,
) -> NonEmptyVec<RecordFileWrites> {
    files.map(|file| {
        let writes = match answers.get(&WriterAsk::LedgerFile(file.clone())) {
            Some(PathWriters::Wrote { touched, .. }) => {
                FileWrites::Commits(touched.map(|by| (by.clone(), said(by))))
            }
            Some(PathWriters::ThroughLink) => FileWrites::ThroughLink,
            Some(PathWriters::NotAFile) => FileWrites::NotAFile,
            // An answer not made from these asks has nothing for it: it cannot be told,
            // as when no commit wrote it.
            Some(PathWriters::NoCommit) | None => FileWrites::NoCommit,
        };
        RecordFileWrites {
            file: file.clone(),
            writes,
        }
    })
}

#[cfg(test)]
mod tests;
