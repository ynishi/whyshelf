//! Whether the ledger of one end of a change is kept whole at the other: [`kept`], and
//! its answer [`Kept`].
//!
//! The ledger is an append-only record of what people decided: a decision is taken back
//! by a revocation, which is a record too, and the record it withdraws stays. So
//! nothing a change leaves out of the ledger can be a decision taken back. This is the
//! one statement of the rule, and the command line, the README and the manual point
//! here:
//!
//! > Every record of the ledger before, by its identity and the hash of its content
//! > ([`RecordChanges`]), is in the ledger after.
//!
//! A record the change adds is no breach (a withdrawal adds a revocation; a record that
//! makes another conflict is a problem of the ledger that `check` tells, not a loss). A
//! record that is gone, or rewritten, or one of two that conflicted and is gone, is
//! [`Lost`](Kept::Lost): without it, an approval is gone, a revocation is gone and the
//! approval it withdrew is back, a quorum is short of one, or a denial is gone and the
//! document is pending again. Whether a document's standing changes is not asked, since
//! each of those is a record gone, and the standings of one end say nothing of a record
//! that is not in the ledger any longer.
//!
//! | a record before is missing after | a file of the ledger after cannot be read | a record of a newer form before is not one at its path after | answer |
//! |---|---|---|---|
//! | no | (any) | no | [`Kept::Whole`] |
//! | yes | no | no | [`Kept::Lost`] |
//! | yes | yes | (any) | [`Kept::CannotTell`] |
//! | (any) | (any) | yes | [`Kept::CannotTell`] |
//!
//! A file of the ledger after that cannot be read as a record ([`LedgerSide::unreadable`])
//! might hold the record that is missing, whatever it reads as now. A file before is
//! told by what it may hold ([`UnreadFile`]). A record of a newer form than this
//! whyshelf reads is a record nobody here can read: if it is not a record of a newer
//! form at its path after, it may be gone or rewritten, and the domain cannot tell
//! which. A file before that is no record holds nothing that can be lost, so a change
//! that removes it or writes it to be read (the repair `check` asks for) is no breach.
//! The ledger is not told whole while a file stands in the way, and it does not pass
//! ([`Kept::passes`]): the same direction as the gate of [`within`](super::within),
//! which does not pass what it cannot read.
//!
//! A record of a newer form at one path at both ends is no change: its content cannot be
//! read, so a rewrite of it is not seen. Run the gate with a whyshelf at least as new as
//! the one that writes the records, and every record is read.
//!
//! No exception is declared. A deletion of a record that was meant (one that held a
//! secret, one of two that conflict) is a change a person reads and decides on; the
//! gate says what it found, and merging is the project's decision.
//!
//! The domain reads no file: it is given the records and the paths that could not be
//! read as records, by the use case that read them.

use std::collections::BTreeSet;

use crate::domain::id::DocId;
use crate::domain::location::RelPath;
use crate::domain::nonempty::NonEmptyVec;

use super::ledger::changes::{RecordChange, RecordChanges};
use super::ledger::{JudgementId, Record};

/// The ledger at one end of a change, as it was read.
#[derive(Debug, Clone, Copy)]
pub struct LedgerSide<'a> {
    /// Every record that could be read.
    pub records: &'a [Record],
    /// The files of the ledger that are no record that could be read.
    pub unreadable: &'a [UnreadFile],
}

/// A file of the ledger that cannot be read as a record, by what it may hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnreadFile {
    /// A record of a form newer than this whyshelf reads: a record is there, unread.
    NewerRecord(RelPath),
    /// No record: text that is not one, or not text.
    NoRecord(RelPath),
}

impl UnreadFile {
    /// The file, relative to the project root.
    pub fn path(&self) -> &RelPath {
        match self {
            Self::NewerRecord(path) | Self::NoRecord(path) => path,
        }
    }
}

/// How a record of the ledger before is not in the ledger after.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LostHow {
    /// No record of its identity is there after.
    Gone,
    /// Records of its identity are there after, and this one is not: its content was
    /// rewritten, or it was one of the records that conflict and is gone.
    Rewritten,
}

/// A record of the ledger before that is not in the ledger after.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LostRecord {
    id: JudgementId,
    how: LostHow,
    docs: BTreeSet<DocId>,
}

impl LostRecord {
    /// The identity of the record.
    pub fn id(&self) -> JudgementId {
        self.id
    }

    /// How it is not there.
    pub fn how(&self) -> LostHow {
        self.how
    }

    /// The documents it is about ([`RecordChanges::docs_reached`]): the subject of a
    /// decision, and for a revocation or a reinterpretation what it withdraws or raises.
    /// None for a record about an artifact alone.
    pub fn docs(&self) -> &BTreeSet<DocId> {
        &self.docs
    }
}

/// Whether the ledger before is whole after, the page of the module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kept {
    /// Every record before is after.
    Whole,
    /// These records are not after, and no file of the ledger stands in the way of
    /// telling it.
    Lost(NonEmptyVec<LostRecord>),
    /// Whether a record is lost cannot be told: a file of the ledger that cannot be read
    /// stands where the record may be.
    CannotTell {
        /// The records before that are not among those read after: lost, if no
        /// unreadable file holds them. Empty when only a file before has no account
        /// after.
        missing: Vec<LostRecord>,
        /// The files that stand in the way: those of the ledger after that cannot be
        /// read, and the records of a newer form before that are not one at their path
        /// after.
        unreadable: NonEmptyVec<RelPath>,
    },
}

impl Kept {
    /// Whether the ledger is kept whole: only [`Kept::Whole`]. The one place the answer
    /// is read as passing; a ledger that cannot be told whole does not pass.
    pub fn passes(&self) -> bool {
        matches!(self, Self::Whole)
    }
}

/// Whether the ledger `before` is kept whole in the ledger `after` (the page of the
/// module).
pub fn kept(before: LedgerSide<'_>, after: LedgerSide<'_>) -> Kept {
    let changes = RecordChanges::between(before.records, after.records);
    let missing: Vec<LostRecord> = changes
        .iter()
        .filter_map(|(id, change)| {
            let how = match change {
                RecordChange::Gone => LostHow::Gone,
                RecordChange::Dropped => LostHow::Rewritten,
                RecordChange::Added | RecordChange::Grown => return None,
            };
            Some(LostRecord {
                id,
                how,
                docs: changes.docs_reached([id]),
            })
        })
        .collect();
    // A record of a newer form before that is not one at its path after: it may be gone,
    // or rewritten, and nothing here tells which. A file before that is no record holds
    // nothing to lose.
    let unaccounted: Vec<&RelPath> = before
        .unreadable
        .iter()
        .filter_map(|file| match file {
            UnreadFile::NewerRecord(path) => Some(path),
            UnreadFile::NoRecord(_) => None,
        })
        .filter(|path| {
            !after
                .unreadable
                .contains(&UnreadFile::NewerRecord((*path).clone()))
        })
        .collect();
    let cannot_tell =
        !unaccounted.is_empty() || (!missing.is_empty() && !after.unreadable.is_empty());
    if cannot_tell {
        let in_the_way: BTreeSet<&RelPath> = unaccounted
            .into_iter()
            .chain(after.unreadable.iter().map(UnreadFile::path))
            .collect();
        if let Ok(unreadable) =
            NonEmptyVec::from_vec(in_the_way.into_iter().cloned().collect::<Vec<_>>())
        {
            return Kept::CannotTell {
                missing,
                unreadable,
            };
        }
    }
    match NonEmptyVec::from_vec(missing) {
        Ok(lost) => Kept::Lost(lost),
        Err(_) => Kept::Whole,
    }
}

#[cfg(test)]
mod tests;
