//! A decision about one document: [`Decision`], what it does ([`DecisionVerb`]), and
//! why it cannot be made ([`DecisionProblem`]). Every way of making one goes through
//! `Decision::assemble`, which holds its invariants, the expiry's among them.

use std::collections::BTreeSet;

use thiserror::Error;

use crate::domain::actor::{Actor, Attribution};
use crate::domain::id::DocId;
use crate::domain::nonempty::NonBlank;

use super::super::artifact::{ArtifactKey, ContentAddress, InterpretationVersion, Revision};
use super::super::doc::DocHash;
use super::super::schema::{BookName, EntryName};
use super::{
    ApproveFrame, ArtifactPin, FramePin, JudgedAt, JudgementId, PresentFrame, RetireFrame, Seen,
};

/// What a decision does.
///
/// Each verb holds what only it can have: an approval stands on a frame and may
/// expire, a retirement may have seen a document that is no longer valid, the others
/// saw one hash. An approval, a deprecation and a retirement may be made within an
/// amendment and name it; a denial cannot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecisionVerb {
    /// The document is sound as it was seen.
    Approve {
        /// The hash that was read and approved.
        seen: DocHash,
        /// The version of a document's interpretation `seen` and the hash of each pin
        /// of `frame` were made under (its key `interpretation`, written only when it
        /// is not the first).
        interpretation: InterpretationVersion,
        /// The upstreams the approval stands on.
        frame: BTreeSet<FramePin>,
        /// The artifacts the approval stands on (rule A2).
        artifacts: BTreeSet<ArtifactPin>,
        /// When the approval lapses, if it does.
        expires: Option<JudgedAt>,
        /// Where the content of the approved document's file, as it was approved,
        /// can be read back (rule A5).
        seen_address: Option<ContentAddress>,
        /// The point of the project's history the approval was made at, as a hint
        /// (rule A5).
        revision: Option<Revision>,
        /// The amendment the approval is made within, if any (its key `amendment`).
        amendment: Option<JudgementId>,
    },
    /// The document is refused as it was seen.
    Deny {
        /// The hash that was read.
        seen: DocHash,
    },
    /// The document is to be replaced.
    Deprecate {
        /// The hash that was read.
        seen: DocHash,
        /// The amendment the deprecation is made within, if any (its key `amendment`).
        amendment: Option<JudgementId>,
    },
    /// The document is no longer kept.
    Retire {
        /// What was seen of it.
        seen: Seen,
        /// The amendment the retirement is made within, if any (its key `amendment`).
        amendment: Option<JudgementId>,
    },
}

/// Why a decision cannot be made.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DecisionProblem {
    /// An approval that lapses at or before the moment it is made.
    #[error("an approval that expires must expire after it is made")]
    ExpiresNotAfter {
        /// When it is made.
        at: JudgedAt,
        /// When it would lapse.
        expires: JudgedAt,
    },
    /// An approval that stands on the document it approves.
    #[error("an approval's frame does not name the approved document")]
    FrameNamesSubject,
    /// An approval whose frame pins one link to one document twice (with two
    /// hashes): it cannot say which it saw.
    #[error("an approval's frame pins `{link}` to {target} twice")]
    FramePinsTwice {
        /// The link.
        link: EntryName,
        /// The document.
        target: DocId,
    },
    /// An approval whose frame pins one artifact of one link twice (with two
    /// states): it cannot say which it saw.
    #[error("an approval's frame pins `{link}` to {artifact} twice")]
    ArtifactPinsTwice {
        /// The link.
        link: EntryName,
        /// The artifact.
        artifact: ArtifactKey,
    },
}

/// Where a record is in the order of the records of a ledger: by time, and of one time
/// by identity. The one key of that order, for a decision and a declaration of a move
/// alike: the decision that stands about a document is the latest in it
/// ([`Ledger::standing_decision`](super::Ledger::standing_decision)), and a cut
/// ([`Before`](super::Before)) keeps the records before one.
///
/// Only the ledger makes one, from a record; what it holds is not read apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct RecordOrder(JudgedAt, JudgementId);

impl RecordOrder {
    /// The place of a record made at `at` with the identity `id`.
    pub(in crate::domain::shelf) fn of(at: JudgedAt, id: JudgementId) -> Self {
        Self(at, id)
    }
}

/// A decision about a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    id: JudgementId,
    subject: DocId,
    verb: DecisionVerb,
    by: Attribution,
    at: JudgedAt,
    reason: Option<NonBlank>,
    book: Option<BookName>,
}

impl Decision {
    /// An approval, within the amendment `amendment` when one is given.
    ///
    /// `expires` must be after `at`.
    pub fn approve(
        id: JudgementId,
        frame: ApproveFrame,
        expires: Option<JudgedAt>,
        amendment: Option<JudgementId>,
        by: Attribution,
        at: JudgedAt,
        reason: Option<NonBlank>,
    ) -> Result<Self, DecisionProblem> {
        let verb = DecisionVerb::Approve {
            seen: frame.seen,
            interpretation: frame.interpretation,
            frame: frame.frame,
            artifacts: frame.artifacts,
            expires,
            seen_address: frame.seen_address,
            revision: frame.revision,
            amendment,
        };
        Self::assemble(id, frame.subject, verb, by, at, reason, frame.book)
    }

    /// A denial.
    pub fn deny(
        id: JudgementId,
        frame: PresentFrame,
        by: Attribution,
        at: JudgedAt,
        reason: Option<NonBlank>,
    ) -> Result<Self, DecisionProblem> {
        let verb = DecisionVerb::Deny { seen: frame.seen };
        Self::assemble(id, frame.subject, verb, by, at, reason, frame.book)
    }

    /// A deprecation, within the amendment `amendment` when one is given.
    pub fn deprecate(
        id: JudgementId,
        frame: PresentFrame,
        amendment: Option<JudgementId>,
        by: Attribution,
        at: JudgedAt,
        reason: Option<NonBlank>,
    ) -> Result<Self, DecisionProblem> {
        let verb = DecisionVerb::Deprecate {
            seen: frame.seen,
            amendment,
        };
        Self::assemble(id, frame.subject, verb, by, at, reason, frame.book)
    }

    /// A retirement, within the amendment `amendment` when one is given.
    pub fn retire(
        id: JudgementId,
        frame: RetireFrame,
        amendment: Option<JudgementId>,
        by: Attribution,
        at: JudgedAt,
        reason: Option<NonBlank>,
    ) -> Result<Self, DecisionProblem> {
        let verb = DecisionVerb::Retire {
            seen: frame.seen,
            amendment,
        };
        Self::assemble(id, frame.subject, verb, by, at, reason, frame.book)
    }

    /// The one place the invariants of a decision are checked (the expiry's by
    /// [`DecisionProblem::expires_after`]): every constructor and the reader of the canonical form go
    /// through it. `book` is the book of the subject the record names (its key `book`),
    /// when it names one.
    pub(super) fn assemble(
        id: JudgementId,
        subject: DocId,
        verb: DecisionVerb,
        by: Attribution,
        at: JudgedAt,
        reason: Option<NonBlank>,
        book: Option<BookName>,
    ) -> Result<Self, DecisionProblem> {
        if let DecisionVerb::Approve {
            frame,
            artifacts,
            expires,
            ..
        } = &verb
        {
            let mut pinned = BTreeSet::new();
            for pin in artifacts {
                if !pinned.insert((pin.link(), pin.artifact())) {
                    return Err(DecisionProblem::ArtifactPinsTwice {
                        link: pin.link().clone(),
                        artifact: pin.artifact().clone(),
                    });
                }
            }
            DecisionProblem::expires_after(at, *expires)?;
            if frame.iter().any(|pin| pin.target() == subject) {
                return Err(DecisionProblem::FrameNamesSubject);
            }
            let mut seen = BTreeSet::new();
            for pin in frame {
                if !seen.insert((pin.link(), pin.target())) {
                    return Err(DecisionProblem::FramePinsTwice {
                        link: pin.link().clone(),
                        target: pin.target(),
                    });
                }
            }
        }
        Ok(Self {
            id,
            subject,
            verb,
            by,
            at,
            reason,
            book,
        })
    }

    /// The identity of the record.
    pub fn id(&self) -> JudgementId {
        self.id
    }

    /// The document it is about.
    pub fn subject(&self) -> DocId {
        self.subject
    }

    /// What it does, with what only that verb has.
    pub fn verb(&self) -> &DecisionVerb {
        &self.verb
    }

    /// Who decided.
    pub fn actor(&self) -> &Actor {
        self.by.actor()
    }

    /// Who decided, and who ran the command when it was another.
    pub fn attribution(&self) -> &Attribution {
        &self.by
    }

    /// When.
    pub fn at(&self) -> JudgedAt {
        self.at
    }

    /// Where it is in the order of the records ([`RecordOrder`]).
    pub(in crate::domain::shelf) fn order(&self) -> RecordOrder {
        RecordOrder::of(self.at, self.id)
    }

    /// Why, as it was given, if it was.
    pub fn reason(&self) -> Option<&NonBlank> {
        self.reason.as_ref()
    }

    /// The amendment it is made within, as the record names it (its key
    /// `amendment`): none for a denial, and for a decision made within none. Whether the
    /// ledger holds that amendment is not asked here.
    pub fn amendment(&self) -> Option<JudgementId> {
        match &self.verb {
            DecisionVerb::Approve { amendment, .. }
            | DecisionVerb::Deprecate { amendment, .. }
            | DecisionVerb::Retire { amendment, .. } => *amendment,
            DecisionVerb::Deny { .. } => None,
        }
    }

    /// The text of its document an approval approved: the hash it saw, with the version
    /// of a document's interpretation its record wrote for it. None for a decision that
    /// is no approval.
    pub fn approved_text(&self) -> Option<(&DocHash, InterpretationVersion)> {
        match &self.verb {
            DecisionVerb::Approve {
                seen,
                interpretation,
                ..
            } => Some((seen, *interpretation)),
            _ => None,
        }
    }

    /// The text of its document the decision saw: the hash, with the version of a
    /// document's interpretation it was read under. A denial, a deprecation and a
    /// retirement keep no version: their hash is read as made under the first. None for
    /// a retirement that saw no valid document.
    pub fn seen_text(&self) -> Option<(&DocHash, InterpretationVersion)> {
        match &self.verb {
            DecisionVerb::Approve {
                seen,
                interpretation,
                ..
            } => Some((seen, *interpretation)),
            DecisionVerb::Deny { seen }
            | DecisionVerb::Deprecate { seen, .. }
            | DecisionVerb::Retire {
                seen: Seen::At(seen),
                ..
            } => Some((seen, InterpretationVersion::FIRST)),
            DecisionVerb::Retire {
                seen: Seen::Not(_), ..
            } => None,
        }
    }

    /// The book its document was in when it was made, as the record names it (its
    /// key `book`): none for a record made before records named one, or of a
    /// document whose book the shelf could not tell. Only who may decide reads it.
    pub fn book(&self) -> Option<&BookName> {
        self.book.as_ref()
    }
}

impl DecisionProblem {
    /// An approval made at `at` that lapses at `expires` has not lapsed by then
    /// ([`JudgedAt::lapsed_by`]), or has no expiry: the check of
    /// [`DecisionProblem::ExpiresNotAfter`], made by a decision as it is assembled and
    /// by a run before it asks for its actor.
    pub fn expires_after(at: JudgedAt, expires: Option<JudgedAt>) -> Result<(), Self> {
        match expires {
            Some(expires) if expires.lapsed_by(at) => {
                Err(DecisionProblem::ExpiresNotAfter { at, expires })
            }
            _ => Ok(()),
        }
    }
}
