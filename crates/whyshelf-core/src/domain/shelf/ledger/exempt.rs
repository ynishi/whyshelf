//! The record of an exemption, [`Exempt`]: written by a release before 0.6.0; read
//! and kept whole as a record, of no effect on any cover.
//!
//! A release before 0.6.0 let a person say, for one document or one name and one
//! covering link ([`LinkKind::cover`], [`ArtifactLinkKind::cover`]), that it was meant
//! to stay unreached, and why. No command writes one now, and nothing assesses a
//! cover with one ([`coverage::assess`](super::super::coverage::assess)). A record of
//! the kind is read as every record is: its canonical form and its hash are checked,
//! it is written back byte for byte, two of one identity conflict, it is admitted by
//! who may decide with the kind exempt and the book of its link, and it is withdrawn
//! by a [`Revocation`](super::Revocation), as a decision is. The ledger keeps the
//! identities of those that stand, and counts them
//! ([`Ledger::exemption_records`](super::Ledger::exemption_records)). Its canonical
//! form is the ledger's, beside the other records': the subject is a text (the
//! identity of a document) or a map of the space and the name (an artifact).
//!
//! [`LinkKind::cover`]: super::super::schema::LinkKind::cover
//! [`ArtifactLinkKind::cover`]: super::super::schema::ArtifactLinkKind::cover

use crate::domain::actor::{Actor, Attribution};
use crate::domain::id::DocId;
use crate::domain::nonempty::NonBlank;

use super::super::artifact::ArtifactKey;
use super::super::schema::{BookName, EntryName};
use super::{JudgedAt, JudgementId};

/// What an exemption is about: a document, or an artifact (a name in a space).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExemptSubject {
    /// A document, by its identity.
    Doc(DocId),
    /// An artifact, by its space and its name.
    Artifact(ArtifactKey),
}

/// What an exemption is of: one subject (a document or an artifact), and the
/// covering link, by its book and its name, that is not expected to reach it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ExemptOf {
    subject: ExemptSubject,
    book: BookName,
    link: EntryName,
}

impl ExemptOf {
    /// The document `doc`, from the link `link` of the book `book`.
    pub fn new(doc: DocId, book: BookName, link: EntryName) -> Self {
        Self {
            subject: ExemptSubject::Doc(doc),
            book,
            link,
        }
    }

    /// The artifact `artifact`, from the link `link` of the book `book`.
    pub fn of_artifact(artifact: ArtifactKey, book: BookName, link: EntryName) -> Self {
        Self {
            subject: ExemptSubject::Artifact(artifact),
            book,
            link,
        }
    }

    /// The document or the artifact.
    pub fn subject(&self) -> &ExemptSubject {
        &self.subject
    }

    /// The document, when the subject is one.
    pub fn doc(&self) -> Option<DocId> {
        match &self.subject {
            ExemptSubject::Doc(id) => Some(*id),
            ExemptSubject::Artifact(_) => None,
        }
    }

    /// The artifact, when the subject is one.
    pub fn artifact(&self) -> Option<&ArtifactKey> {
        match &self.subject {
            ExemptSubject::Artifact(key) => Some(key),
            ExemptSubject::Doc(_) => None,
        }
    }

    /// The book that declares the link.
    pub fn book(&self) -> &BookName {
        &self.book
    }

    /// The link.
    pub fn link(&self) -> &EntryName {
        &self.link
    }
}

/// A person's declaration, written by a release before 0.6.0, that a document or an
/// artifact was not expected to be reached by one covering link. It has no effect now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exempt {
    pub(super) id: JudgementId,
    pub(super) of: ExemptOf,
    pub(super) by: Attribution,
    pub(super) at: JudgedAt,
    pub(super) reason: NonBlank,
}

impl Exempt {
    /// An exemption. The reason is required: an exemption is a claim a reader must be
    /// able to check.
    pub fn new(
        id: JudgementId,
        of: ExemptOf,
        by: Attribution,
        at: JudgedAt,
        reason: NonBlank,
    ) -> Self {
        Self {
            id,
            of,
            by,
            at,
            reason,
        }
    }

    /// The identity of the record.
    pub fn id(&self) -> JudgementId {
        self.id
    }

    /// The document and the link.
    pub fn of(&self) -> &ExemptOf {
        &self.of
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

    /// Why.
    pub fn reason(&self) -> &NonBlank {
        &self.reason
    }
}
