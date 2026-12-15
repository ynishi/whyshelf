//! How the records of a ledger differ between two ends of a change: [`RecordChanges`],
//! which ids differ and in what way ([`RecordChange`]), and the documents the records
//! of those ids reach ([`RecordChanges::docs_reached`]).
//!
//! Two ends are compared per identity, by the set of [`RecordHash`]es the records of
//! that identity have at each end, the way [`Ledger::build`] sees them: the same record
//! twice is one record, so deleting a copy of a file that holds a record already there
//! changes nothing. Two different records of one identity are not one record (they
//! conflict), and which of them is at which end is told by their hashes.
//!
//! | the hashes before | the hashes after | the change |
//! |---|---|---|
//! | none | some | [`RecordChange::Added`] |
//! | some | none | [`RecordChange::Gone`] |
//! | some | the same | none: the identity is not listed |
//! | some | every one of them, and more | [`RecordChange::Grown`] |
//! | some | not every one of them | [`RecordChange::Dropped`] |
//!
//! Two rules read this and decide on it, each by what it means for a ledger: whether the
//! change reaches a document ([`within`](super::super::within), which counts every
//! identity listed here), and whether the ledger before is kept whole after
//! ([`kept`](super::super::kept), which counts those that went away or were rewritten).
//! The one place a change of an identity is told, and the one walk from a record to the
//! documents it is about, are here, so neither rule keeps a copy of either.
//!
//! [`Ledger::build`]: super::Ledger::build

use std::collections::{BTreeMap, BTreeSet};

use crate::domain::id::DocId;

use super::{JudgementId, Record, RecordAbout, RecordHash};

/// How the records of one identity differ between two ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordChange {
    /// No record of the identity before, and some after.
    Added,
    /// Some record of the identity before, and none after.
    Gone,
    /// Records of the identity at both ends, and a record before is not after: it was
    /// rewritten (the same identity with other content), or it was one of the records
    /// that conflict and is gone.
    Dropped,
    /// Records of the identity at both ends, each record before is after too, and there
    /// are more after: a record of another content with the same identity was added,
    /// which makes the records conflict.
    Grown,
}

/// The identities whose records are not the same at two ends, each with how they
/// differ, and the records of both ends by identity, so that the documents they reach
/// can be walked to.
#[derive(Debug, Clone)]
pub struct RecordChanges<'a> {
    changes: BTreeMap<JudgementId, RecordChange>,
    /// The records of both ends, by identity.
    records: BTreeMap<JudgementId, Vec<&'a Record>>,
    /// The records of the end after whose (identity, hash) the end before does not
    /// have, one per (identity, hash), in that order.
    added: Vec<&'a Record>,
}

impl<'a> RecordChanges<'a> {
    /// How the records of each identity differ between `before` and `after`; an
    /// identity whose records are the same at both ends (by their hashes) is not
    /// listed.
    pub fn between(before: &'a [Record], after: &'a [Record]) -> Self {
        fn hashes(records: &[Record]) -> BTreeMap<JudgementId, BTreeSet<RecordHash>> {
            let mut by_id: BTreeMap<JudgementId, BTreeSet<RecordHash>> = BTreeMap::new();
            for record in records {
                by_id.entry(record.id()).or_default().insert(record.hash());
            }
            by_id
        }
        let (was, is) = (hashes(before), hashes(after));
        let mut changes = BTreeMap::new();
        for id in was.keys().chain(is.keys()) {
            let change = match (was.get(id), is.get(id)) {
                (None, Some(_)) => RecordChange::Added,
                (Some(_), None) => RecordChange::Gone,
                (Some(then), Some(now)) if then == now => continue,
                (Some(then), Some(now)) if then.is_subset(now) => RecordChange::Grown,
                (Some(_), Some(_)) => RecordChange::Dropped,
                (None, None) => continue,
            };
            changes.insert(*id, change);
        }
        let mut records: BTreeMap<JudgementId, Vec<&'a Record>> = BTreeMap::new();
        for record in before.iter().chain(after) {
            records.entry(record.id()).or_default().push(record);
        }
        // Which records are the end after's is known here only: `records` mixes the ends.
        let mut added: BTreeMap<(JudgementId, RecordHash), &'a Record> = BTreeMap::new();
        for record in after {
            let (id, hash) = (record.id(), record.hash());
            if was.get(&id).is_some_and(|then| then.contains(&hash)) {
                continue;
            }
            added.entry((id, hash)).or_insert(record);
        }
        Self {
            changes,
            records,
            added: added.into_values().collect(),
        }
    }

    /// The records the end after has and the end before does not, by (identity, hash):
    /// a record of a new identity, and a record that rewrites one of an identity there
    /// before. The same record twice is one; in the order of (identity, hash).
    pub fn new_records(&self) -> Vec<&'a Record> {
        self.added.clone()
    }

    /// How the records of `id` differ, when they do.
    pub fn get(&self, id: JudgementId) -> Option<RecordChange> {
        self.changes.get(&id).copied()
    }

    /// Every identity whose records differ, in the order of the identities, with how.
    pub fn iter(&self) -> impl Iterator<Item = (JudgementId, RecordChange)> + '_ {
        self.changes.iter().map(|(id, change)| (*id, *change))
    }

    /// The documents the records of `ids`, at either end, are about
    /// ([`Record::about`]): a revocation is about what the records it withdraws are
    /// about, and a declaration of a reinterpretation about what the approval it raises
    /// is about, so the walk follows them to the records they name, whether or not those
    /// differ.
    pub fn docs_reached(&self, ids: impl IntoIterator<Item = JudgementId>) -> BTreeSet<DocId> {
        let mut docs = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut next: Vec<JudgementId> = ids.into_iter().collect();
        while let Some(id) = next.pop() {
            if !seen.insert(id) {
                continue;
            }
            for record in self.records.get(&id).into_iter().flatten() {
                match record.about() {
                    RecordAbout::Doc(doc) => {
                        docs.insert(doc);
                    }
                    RecordAbout::Docs(named) => docs.extend(named.iter().copied()),
                    RecordAbout::Records(targets) => next.extend(targets.iter().copied()),
                    RecordAbout::Approval(approval) => next.push(approval),
                    RecordAbout::Artifact => {}
                }
            }
        }
        docs
    }
}

#[cfg(test)]
mod tests;
