//! A declaration of an amendment: [`Amendment`], that a change of one or more approved
//! documents was meant, with its reason. It names the documents changed, made from an
//! [`AmendFrame`] ([`frame_amend`](super::frame_amend)), and nothing else: which
//! documents it reaches below them is read again from the shelf each time, and each of
//! those is judged by a decision of its own that names the amendment
//! ([`Decision::amendment`](super::Decision::amendment)). The record settles nothing
//! by itself, so no freshness reads it.

use crate::domain::actor::{Actor, Attribution};
use crate::domain::id::DocId;
use crate::domain::nonempty::{NonBlank, NonEmptySet};

use super::{AmendFrame, JudgedAt, JudgementId, RecordOrder};

/// A declaration that a change of the approved documents it names was meant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Amendment {
    pub(super) id: JudgementId,
    pub(super) docs: NonEmptySet<DocId>,
    pub(super) by: Attribution,
    pub(super) at: JudgedAt,
    pub(super) reason: NonBlank,
}

impl Amendment {
    /// An amendment of the documents of `frame`, which are approved and valid.
    pub fn new(
        id: JudgementId,
        frame: AmendFrame,
        by: Attribution,
        at: JudgedAt,
        reason: NonBlank,
    ) -> Self {
        Self {
            id,
            docs: frame.docs,
            by,
            at,
            reason,
        }
    }

    /// The identity of the record.
    pub fn id(&self) -> JudgementId {
        self.id
    }

    /// The documents it names, the changed ones, as declared.
    pub fn docs(&self) -> &NonEmptySet<DocId> {
        &self.docs
    }

    /// Who declared it.
    pub fn actor(&self) -> &Actor {
        self.by.actor()
    }

    /// Who declared it, and who ran the command when it was another.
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

    /// Why the documents were changed.
    pub fn reason(&self) -> &NonBlank {
        &self.reason
    }
}
