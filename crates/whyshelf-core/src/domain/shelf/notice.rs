//! What a notice of `check` is about: the one place that says which kind of notice
//! each name with nothing there comes to, for what can settle it
//! ([`settle_notice`](super::settle::settle_notice)).
//!
//! Of the notices `check` tells about the covering links and the names of documents,
//! one has something that can settle it: a name a link writes with nothing there. A
//! gap (a document or a name a covering link does not reach, of either strength) has
//! no command that settles it, and says in words what does. [`subjects`] reads what
//! the assessment says of the names with nothing there (the notices of its
//! [`Assessment`]) and says, for each, what it is about ([`NoticeSubject`]):
//!
//! | notice | subject |
//! |---|---|
//! | a name with nothing there, that an approval that stands pinned | [`NoticeSubject::AbsentGone`] |
//! | a name with nothing there, that no approval pinned | [`NoticeSubject::AbsentNever`] |
//!
//! A notice is found by its [`NoticeKey`]: the document, the link and the name. The
//! two kinds of subject are variants of [`NoticeSubject`], and no subject holds a flag
//! or an option that tells them apart.

use crate::domain::id::DocId;

use super::artifact::ArtifactKey;
use super::freshness::{Assessment, Notice};
use super::ledger::{AbsentName, GoneName, GoneNames};
use super::schema::EntryName;

/// Which notice a subject is of, a name a link of a document writes with nothing
/// there: what an answer finds its subject by.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct NoticeKey {
    /// The document.
    pub doc: DocId,
    /// The link.
    pub link: EntryName,
    /// The space and the name as written.
    pub artifact: ArtifactKey,
}

/// What a notice is about, for what can settle it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoticeSubject {
    /// A name with nothing there, that an approval that stands pinned.
    AbsentGone(Box<GoneName>),
    /// A name with nothing there, that no approval that stands pinned: nothing is to
    /// be found.
    AbsentNever,
}

/// The subject of each notice of `assessment` that has one, with the key of the notice,
/// in the order of the documents.
///
/// `gone` is the names pinned with nothing behind them ([`GoneNames::absent`] tells a
/// name with nothing there by it). A notice a command does not tell has a subject all
/// the same; the one that asks reads the keys it tells.
pub fn subjects(assessment: &Assessment, gone: &GoneNames) -> Vec<(NoticeKey, NoticeSubject)> {
    let mut subjects = Vec::new();
    for (doc, notices) in assessment.noticed() {
        for notice in notices {
            let Notice::ArtifactAbsent { link, artifact } = notice else {
                continue;
            };
            let subject = match gone.absent(artifact) {
                AbsentName::Gone(name) => NoticeSubject::AbsentGone(Box::new(name)),
                AbsentName::Never => NoticeSubject::AbsentNever,
            };
            subjects.push((
                NoticeKey {
                    doc,
                    link: link.clone(),
                    artifact: artifact.clone(),
                },
                subject,
            ));
        }
    }
    subjects
}
