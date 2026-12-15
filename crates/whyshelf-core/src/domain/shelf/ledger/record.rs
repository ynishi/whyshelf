//! A record of the ledger: [`Record`], one of the kinds of judgement, with its
//! identity, what it is about ([`RecordAbout`]), the [`Revocation`] that withdraws
//! others, and the [`RecordHash`] that tells two records of one identity apart. Each
//! method of a record reads every kind in one match, so a new kind is told in each.
//! Their canonical form is `canon.rs`'s.

use crate::domain::actor::Attribution;
use crate::domain::hash::ContentHash;
use crate::domain::nonempty::{NonBlank, NonEmptySet};

use crate::domain::id::DocId;

use super::super::schema::DecideKind;
use super::{
    Amendment, Decision, DecisionVerb, Exempt, JudgedAt, JudgementId, Moved, Reinterpreted,
    ReinterpretedHashes, SameMeaning, SameMeaningOf,
};

/// The withdrawal of earlier decisions and declarations of the same meaning,
/// whoever made them and whatever they are about. It has no subject and no frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Revocation {
    pub(super) id: JudgementId,
    pub(super) targets: NonEmptySet<JudgementId>,
    pub(super) by: Attribution,
    pub(super) at: JudgedAt,
    pub(super) reason: NonBlank,
}

impl Revocation {
    /// A revocation of one or more decisions or declarations.
    pub fn new(
        id: JudgementId,
        targets: NonEmptySet<JudgementId>,
        by: Attribution,
        at: JudgedAt,
        reason: NonBlank,
    ) -> Self {
        Self {
            id,
            targets,
            by,
            at,
            reason,
        }
    }
}

/// One record of the ledger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Record {
    /// A decision about a document.
    Decision(Decision),
    /// A withdrawal of decisions or declarations.
    Revocation(Revocation),
    /// A declaration that an edit keeps the meaning.
    SameMeaning(SameMeaning),
    /// A declaration that an artifact moved from one name to another.
    Moved(Moved),
    /// A declaration, written by a release before 0.6.0, that a document or an
    /// artifact was not expected to be reached by one covering link: read and kept
    /// as a record, of no effect on any cover.
    Exempt(Exempt),
    /// A declaration that the hashes of an approval's pins hold under later versions
    /// of the interpretation.
    Reinterpreted(Reinterpreted),
    /// What the hashes of the pins a declaration of a reinterpretation raises the space
    /// of are under the version raised to, written in the same run as the declaration.
    ReinterpretedHashes(ReinterpretedHashes),
    /// A declaration that a change of approved documents was meant, which the
    /// judgements of the documents it reaches name.
    Amendment(Amendment),
}

/// The hash of a record's canonical form, which tells two records of one id apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RecordHash(pub(super) ContentHash);

impl RecordHash {
    /// The digest: of
    /// [`HashKind::ShelfJudgement`](crate::domain::hash::HashKind::ShelfJudgement) over
    /// the canonical form.
    pub fn hash(&self) -> &ContentHash {
        &self.0
    }
}

/// What a record is about, as the record itself says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordAbout<'a> {
    /// One document: a decision's subject, the document a declaration of the same
    /// meaning or an exemption is about.
    Doc(DocId),
    /// The documents it names: an amendment, about the documents it changed.
    Docs(&'a NonEmptySet<DocId>),
    /// The records it withdraws (a revocation).
    Records(&'a NonEmptySet<JudgementId>),
    /// An artifact alone: a move, a declaration of the same meaning or an exemption of
    /// an artifact.
    Artifact,
    /// The approval whose pins it raises (a declaration of a reinterpretation): it is
    /// about what that approval is about.
    Approval(JudgementId),
}

impl Record {
    /// The identity of the record.
    pub fn id(&self) -> JudgementId {
        match self {
            Self::Decision(d) => d.id(),
            Self::Revocation(r) => r.id,
            Self::SameMeaning(s) => s.id,
            Self::Moved(m) => m.id,
            Self::Exempt(e) => e.id,
            Self::Reinterpreted(r) => r.id,
            Self::ReinterpretedHashes(h) => h.id,
            Self::Amendment(a) => a.id,
        }
    }

    /// What the record is about, read from its own fields: the one place it is told.
    pub fn about(&self) -> RecordAbout<'_> {
        match self {
            Self::Decision(d) => RecordAbout::Doc(d.subject()),
            Self::Revocation(r) => RecordAbout::Records(&r.targets),
            Self::SameMeaning(s) => match s.of() {
                SameMeaningOf::Doc { id, .. } => RecordAbout::Doc(*id),
                SameMeaningOf::Artifact { .. } => RecordAbout::Artifact,
            },
            Self::Moved(_) => RecordAbout::Artifact,
            Self::Exempt(e) => e.of().doc().map_or(RecordAbout::Artifact, RecordAbout::Doc),
            Self::Reinterpreted(r) => RecordAbout::Approval(r.approval),
            Self::ReinterpretedHashes(h) => RecordAbout::Approval(h.approval),
            Self::Amendment(a) => RecordAbout::Docs(&a.docs),
        }
    }

    /// Who made the record, and who ran it for them: the one place it is read of
    /// every kind.
    pub fn attribution(&self) -> &Attribution {
        match self {
            Self::Decision(d) => d.attribution(),
            Self::Revocation(r) => &r.by,
            Self::SameMeaning(s) => s.attribution(),
            Self::Moved(m) => m.attribution(),
            Self::Exempt(e) => e.attribution(),
            Self::Reinterpreted(r) => r.attribution(),
            Self::ReinterpretedHashes(h) => h.attribution(),
            Self::Amendment(a) => a.attribution(),
        }
    }

    /// The kind of judgement the record is, as a rule names it: the one place it is
    /// read of every kind.
    pub fn kind(&self) -> DecideKind {
        match self {
            Self::Decision(d) => match d.verb() {
                DecisionVerb::Approve { .. } => DecideKind::Approve,
                DecisionVerb::Deny { .. } => DecideKind::Deny,
                DecisionVerb::Deprecate { .. } => DecideKind::Deprecate,
                DecisionVerb::Retire { .. } => DecideKind::Retire,
            },
            Self::Revocation(_) => DecideKind::Revoke,
            Self::SameMeaning(_) => DecideKind::Same,
            Self::Moved(_) => DecideKind::Moved,
            Self::Exempt(_) => DecideKind::Exempt,
            // Written with its declaration, by whoever may declare it.
            Self::Reinterpreted(_) | Self::ReinterpretedHashes(_) => DecideKind::Reinterpret,
            Self::Amendment(_) => DecideKind::Amend,
        }
    }

    /// When the record was made: the one place it is read of every kind.
    pub fn at(&self) -> JudgedAt {
        match self {
            Self::Decision(d) => d.at(),
            Self::Revocation(r) => r.at,
            Self::SameMeaning(s) => s.at(),
            Self::Moved(m) => m.at(),
            Self::Exempt(e) => e.at(),
            Self::Reinterpreted(r) => r.at(),
            Self::ReinterpretedHashes(h) => h.at(),
            Self::Amendment(a) => a.at,
        }
    }
}
