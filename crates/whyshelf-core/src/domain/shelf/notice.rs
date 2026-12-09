//! What a notice of `check` is about: the one place that says which kind of notice
//! each gap, exemption and name with nothing there comes to, for what can settle it
//! ([`settle_notice`](super::settle::settle_notice)).
//!
//! `check` tells four kinds of notice about the covering links and the names of
//! documents: a document or a name a covering link does not reach (a gap, of either
//! strength), an exemption that is not needed now, exemptions that are repeated, and a
//! name a link writes with nothing there. [`subjects`] reads what the assessment says
//! of them ([`Assessment`], whose [`CoverAssessment`](super::coverage::CoverAssessment)
//! has the gaps and the exemptions, and whose notices have the names with nothing
//! there) and says, for each, what it is about ([`NoticeSubject`]):
//!
//! | notice | subject |
//! |---|---|
//! | a gap | [`NoticeSubject::Uncovered`], with what to exempt, and from which link |
//! | an exemption not needed, which [`ExemptionGroup::surplus`] names | [`NoticeSubject::UnneededSurplus`] |
//! | an exemption not needed, which it does not name: a person is to look at it | [`NoticeSubject::UnneededHeld`] |
//! | two or more exemptions of one subject from one link | [`NoticeSubject::Repeated`], with the surplus, which is never empty: one of them stays, whatever they read as |
//! | a name with nothing there, that an approval that stands pinned | [`NoticeSubject::AbsentGone`] |
//! | a name with nothing there, that no approval pinned | [`NoticeSubject::AbsentNever`] |
//!
//! Whether an exemption not needed is surplus is not decided here: it is whether
//! [`ExemptionGroup::surplus`] has it. The kinds are variants, and no subject holds a
//! flag or an option that tells them apart.
//!
//! [`ExemptionGroup::surplus`]: super::coverage::ExemptionGroup::surplus

use crate::domain::id::DocId;
use crate::domain::nonempty::NonEmptyVec;

use super::artifact::ArtifactKey;
use super::coverage::{CoverTarget, Surplus};
use super::exemption::{ExemptionReading, Unneeded};
use super::freshness::{Assessment, Notice};
use super::ledger::{AbsentName, ExemptOf, GoneName, GoneNames, JudgementId};
use super::schema::{BookName, EntryName};

/// Which notice a subject is of: what an answer finds its subject by.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum NoticeKey {
    /// A gap: the document, name or part the link does not reach, and the link.
    Uncovered {
        /// What is not reached.
        target: CoverTarget,
        /// The book that declares the covering link.
        book: BookName,
        /// The covering link.
        link: EntryName,
    },
    /// An exemption that is not needed now.
    Unneeded(JudgementId),
    /// Two or more exemptions of one subject from one link.
    Repeated(ExemptOf),
    /// A name a link of a document writes, with nothing there.
    Absent {
        /// The document.
        doc: DocId,
        /// The link.
        link: EntryName,
        /// The space and the name as written.
        artifact: ArtifactKey,
    },
}

/// What a notice is about, for what can settle it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoticeSubject {
    /// An exemption not needed, which is surplus: it can be withdrawn with no decision
    /// of a person.
    UnneededSurplus {
        /// The exemption, and why it is surplus.
        surplus: Surplus,
    },
    /// An exemption not needed, which is not surplus: a person is to look at it, and
    /// withdraws it by naming it.
    UnneededHeld {
        /// The exemption.
        id: JudgementId,
        /// Why it is not needed.
        why: Unneeded,
    },
    /// Two or more exemptions of one subject from one link: the surplus, which is
    /// never empty.
    Repeated {
        /// What can be withdrawn, in the order of identity.
        surplus: NonEmptyVec<Surplus>,
    },
    /// A document, a name or a part no covering link reaches, of either strength.
    Uncovered {
        /// What an exemption of it from the link would be of.
        of: ExemptOf,
    },
    /// A name with nothing there, that an approval that stands pinned.
    AbsentGone(GoneName),
    /// A name with nothing there, that no approval that stands pinned: nothing is to
    /// be found.
    AbsentNever,
}

/// The subject of each notice of `assessment` that has one, with the key of the notice,
/// in the order of the gaps, the exemptions and then the names with nothing there.
///
/// `gone` is the names pinned with nothing behind them ([`GoneNames::absent`] tells a
/// name with nothing there by it). A notice a command does not tell has a subject all
/// the same; the one that asks reads the keys it tells.
pub fn subjects(assessment: &Assessment, gone: &GoneNames) -> Vec<(NoticeKey, NoticeSubject)> {
    let cover = assessment.cover();
    let mut subjects = Vec::new();
    for gap in cover.gaps() {
        let of = match gap.target() {
            CoverTarget::Doc(id) => {
                Some(ExemptOf::new(*id, gap.book().clone(), gap.link().clone()))
            }
            CoverTarget::Artifact(name) => cover
                .links()
                .iter()
                .find(|link| link.book() == gap.book() && link.link() == gap.link())
                .map(|link| {
                    ExemptOf::of_artifact(
                        ArtifactKey::new(link.space().clone(), name.clone()),
                        gap.book().clone(),
                        gap.link().clone(),
                    )
                }),
            CoverTarget::Part(part) => Some(ExemptOf::of_artifact(
                part.clone(),
                gap.book().clone(),
                gap.link().clone(),
            )),
        };
        if let Some(of) = of {
            subjects.push((
                NoticeKey::Uncovered {
                    target: gap.target().clone(),
                    book: gap.book().clone(),
                    link: gap.link().clone(),
                },
                NoticeSubject::Uncovered { of },
            ));
        }
    }
    for group in cover.exemptions() {
        let surplus = group.surplus();
        for read in group.reads() {
            let ExemptionReading::Unneeded(why) = read.reading() else {
                continue;
            };
            let subject = match surplus.iter().find(|one| one.id() == read.id()) {
                Some(one) => NoticeSubject::UnneededSurplus {
                    surplus: one.clone(),
                },
                None => NoticeSubject::UnneededHeld {
                    id: read.id(),
                    why: why.clone(),
                },
            };
            subjects.push((NoticeKey::Unneeded(read.id()), subject));
        }
        if group.repeated().is_some()
            && let Ok(surplus) = NonEmptyVec::from_vec(surplus)
        {
            subjects.push((
                NoticeKey::Repeated(group.of().clone()),
                NoticeSubject::Repeated { surplus },
            ));
        }
    }
    for (doc, notices) in assessment.noticed() {
        for notice in notices {
            let Notice::ArtifactAbsent { link, artifact } = notice else {
                continue;
            };
            let subject = match gone.absent(artifact) {
                AbsentName::Gone(name) => NoticeSubject::AbsentGone(name),
                AbsentName::Never => NoticeSubject::AbsentNever,
            };
            subjects.push((
                NoticeKey::Absent {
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
