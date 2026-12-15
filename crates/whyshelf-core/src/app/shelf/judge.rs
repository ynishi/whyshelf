//! The use case that writes decisions to the ledger: `judge` (the ledger is also
//! written by [`same_meaning`](super::ShelfApp::same_meaning), a declaration that an
//! edit keeps the meaning, and by [`withdraw`](super::ShelfApp::withdraw), a
//! revocation of records named by their identity; the other writes are
//! [`new_doc`](super::ShelfApp::new_doc), which makes a document's file, and
//! [`fmt`](super::ShelfApp::fmt), which writes documents' files over in the form).
//!
//! A judgement is made in seven steps, and the application decides none of them; it
//! only answers what the model held back by how the run took the document (a named
//! one refused, a chosen one left out):
//!
//! ```text
//!   reference ---- resolve ----------------------> the document's identity
//!   identity  ---- frame_approve / frame_present
//!                  / frame_retire / status_of ----> the facts the decision stands on,
//!                                                   or a FrameRefusal
//!   an approval of a document never approved
//!             ---- Unmet::at_approval -----------> its list told, or the approval held
//!                                                   back (a named one is refused, a
//!                                                   chosen one left out)
//!   frame + time + actor + new id
//!             ---- Decision::approve / deny /
//!                  deprecate / retire,
//!                  Revocation::new ---------------> a Record, or a DecisionProblem
//!   record    ---- Loaded::take (Ledger::accept) -> a TakenRecord, or NewerRecords (a
//!                                                   record of a newer form is in the
//!                                                   ledger) or NotAdmitted (who may
//!                                                   decide), on the ledger the run has
//!                                                   left
//!   taken     ---- RunWrites::record --------------> the ledger (create-only), every
//!                                                   record put on disk once, at the end
//! ```
//!
//! A record whose name the rules of who may decide do not admit for its kind and its
//! book is refused ([`ShelfError::NotAdmitted`]), and the run writes nothing
//! ([`Ledger::accept`]). So is every record while the ledger holds one of a form newer
//! than this whyshelf reads ([`ShelfError::NewerRecords`]).
//!
//! An approval is given, between the frame and the record, the address of each thing
//! it stands on and the revision now ([`ApproveFrame::addressed`], rule A5): the
//! addresses of the artifacts from the load (what the
//! [`ArtifactSource`](super::ArtifactSource) answered),
//! those of the documents' files from the [`DocSource`], the revision from the
//! [`RevisionSource`]. None of them changes what is refused.
//!
//! The time is the one the project was read at. A run first checks what it is asked
//! (every reference resolves, every expiry is after now), then asks for the actor
//! once, before any judgement is decided, since what an approval is depends on who
//! makes it ([`Ledger::kind_of`]): with no name the run fails, whatever it would have
//! written. The identity of each record is fetched after its frame (or what stands to
//! be revoked, or the successor) is checked, and before the decision's own
//! invariants are, which may still refuse it. The write is the last step, for every
//! judgement of a run after all of them are decided, so a refusal writes nothing.
//!
//! **`--successor`.** A deprecation records only that the document is to be replaced;
//! who replaces it is a fact of the links ([`Shelf::replacers_of`]) and a verdict of
//! [`Successors::of`], and is not written into the record. A successor named with a
//! deprecation is therefore a check: the judgement is refused unless the document
//! named is one of [`Successors::of`] the document deprecated.
//!
//! **Within an amendment.** An approval, a deprecation and a retirement may name the
//! amendment they are made within ([`Judgement::amendment`]). The amendment must stand
//! ([`ShelfError::NoAmendment`], checked with the request, before the actor is asked),
//! and after the frame, the document must be one it reaches on the ledger the run has
//! left ([`Amended::member`]): one it does not reach is
//! [`ShelfError::NotInAmendment`], and one it cannot tell of
//! [`ShelfError::AmendmentUntold`]. The decision then carries the amendment's
//! identity in its record.
//!
//! **An approval that adds nothing.** Between the frame and the record, an approval
//! is asked of the domain what it would be beside the readers of the content that
//! stands ([`Ledger::kind_of`]), and whether a run that named the document leaves it
//! out ([`ApprovalKind::left_out`]): a repeat of the reading of the one who approves
//! is, unless the request says `again` ([`LeftOutWhy::Repeats`]: no record, no
//! refusal). Another actor's approval of the same content is a second reading and is
//! written.
//!
//! **The documents not met.** When `[check]` declares `unmet`, an approval of a document
//! never approved (no approval of it that a revocation has not withdrawn, whatever its
//! standing, a denied one included) is asked, before its id
//! and its addresses are, what it does with the list of the related approved documents
//! it has not met ([`Unmet::at_approval`]): the list
//! is told in the answer ([`Judged::unmet`]), or, when `[check] unmet` counts it at
//! `error`, the approval is not made. A named approval is then refused
//! ([`ShelfError::Unmet`]); a chosen one is left out ([`LeftOutWhy::Unmet`]). The list
//! is made on the ledger the run has left, as `check` would make it for a pending
//! document after the run (`check` lists no other). A
//! project that declares nothing asks nothing and assesses nothing more.
//!
//! **`revoke`.** A revocation withdraws a decision, not a document, so the reference
//! names the document and the decision withdrawn is the one that stands about it now
//! ([`Ledger::status_of`]).
//!
//! [`Amended::member`]: crate::domain::shelf::amendment::Amended::member
//! [`Shelf::replacers_of`]: crate::domain::shelf::build::Shelf::replacers_of
//! [`Successors::of`]: crate::domain::shelf::freshness::Successors::of
//! [`Ledger::status_of`]: crate::domain::shelf::ledger::Ledger::status_of
//! [`Ledger::kind_of`]: crate::domain::shelf::ledger::Ledger::kind_of
//! [`Ledger::accept`]: crate::domain::shelf::ledger::Ledger::accept
//! [`ApprovalKind::left_out`]: crate::domain::shelf::ledger::ApprovalKind::left_out
//! [`Unmet::at_approval`]: crate::domain::shelf::unmet::Unmet::at_approval

use std::collections::{BTreeMap, BTreeSet};

use crate::domain::actor::Attribution;
use crate::domain::nonempty::{NonBlank, NonEmptySet, NonEmptyVec};
use crate::domain::shelf::artifact::Listings;
use crate::domain::shelf::artifact::Revision;
use crate::domain::shelf::freshness::{Assessment, Successors};
use crate::domain::shelf::ledger::{
    ApproveFrame, Asked, Before, Decision, DecisionProblem, DeclaredStatus, JudgedAt, JudgementId,
    PresentFrame, Record, RetireFrame, Revocation, Taking, frame_approve, frame_present,
    frame_retire,
};
use crate::domain::shelf::lookup::Reference;
use crate::domain::shelf::store::{Noticed, StoreAnswer, StoreNotice};
use crate::domain::shelf::unmet::{AtApproval, Unmet};

use super::ShelfApp;
use super::amendment::{standing_amendment, within};
use super::attribution::{AttributionAsk, PortNames};
use super::error::ShelfError;
use super::load::{Loaded, TakenRecord, load};
use super::ports::{DocSource, IdSource, RevisionSource, ShelfPort, ShelfWrite, port};
use super::read::identity;
use super::report::{Judged, JudgedAll, LeftOut, LeftOutWhy};
use super::run_writes::RunWrites;
use super::state::Side;

/// What a request asks, checked before the run asks for its actor: its reference and
/// a deprecation's successor resolve, and an approval's expiry is after now. The rest
/// of what may refuse it is checked as it is decided.
// The error is read once and ends the use case; it is not a hot path.
#[allow(clippy::result_large_err)]
fn checked(loaded: &Loaded, request: &JudgeRequest) -> Result<(), ShelfError> {
    identity(loaded, &request.reference)?;
    if let Some(amendment) = request.judgement.amendment() {
        standing_amendment(&loaded.ledger, amendment)?;
    }
    match &request.judgement {
        Judgement::Approve { until, .. } => expires_after_now(loaded, *until),
        Judgement::Deprecate {
            successor: Some(successor),
            ..
        } => identity(loaded, successor).map(|_| ()),
        Judgement::Deny { .. }
        | Judgement::Deprecate { .. }
        | Judgement::Retire { .. }
        | Judgement::Revoke { .. } => Ok(()),
    }
}

/// An approval's expiry, when it has one, is after the time the project was read at
/// ([`DecisionProblem::ExpiresNotAfter`]): checked before a run asks for its actor.
#[allow(clippy::result_large_err)]
pub(super) fn expires_after_now(
    loaded: &Loaded,
    until: Option<JudgedAt>,
) -> Result<(), ShelfError> {
    DecisionProblem::expires_after(loaded.now, until).map_err(Into::into)
}

/// What a person decides about a document, with what only that decision has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Judgement {
    /// The document is sound as it is now, and the approval stands on what it links to.
    Approve {
        /// When the approval lapses, if it does.
        until: Option<JudgedAt>,
        /// Why, if the person says.
        reason: Option<NonBlank>,
        /// Make it even when it would only repeat the reading of the one who approves
        /// ([`ApprovalKind::Repeat`]): for a person who read the document again and
        /// wants that recorded. Without it, such an approval is left out.
        ///
        /// [`ApprovalKind::Repeat`]: crate::domain::shelf::ledger::ApprovalKind::Repeat
        again: bool,
        /// The amendment it is made within, if any: one that stands, and that reaches
        /// the document ([`Amended::member`]).
        ///
        /// [`Amended::member`]: crate::domain::shelf::amendment::Amended::member
        amendment: Option<JudgementId>,
    },
    /// The document is refused as it is now.
    Deny {
        /// Why, if the person says.
        reason: Option<NonBlank>,
    },
    /// The document is to be replaced.
    Deprecate {
        /// A document that is said to replace it: checked, not recorded.
        successor: Option<Reference>,
        /// Why, if the person says.
        reason: Option<NonBlank>,
        /// The amendment it is made within, if any, as for an approval.
        amendment: Option<JudgementId>,
    },
    /// The document is no longer kept. It need not be valid, nor have a file.
    Retire {
        /// Why, if the person says.
        reason: Option<NonBlank>,
        /// The amendment it is made within, if any, as for an approval.
        amendment: Option<JudgementId>,
    },
    /// The decision that stands about the document is withdrawn.
    Revoke {
        /// Why. A withdrawal without a reason is not made.
        reason: NonBlank,
    },
}

impl Judgement {
    /// The amendment it is to be made within, if any: none for a denial and a
    /// revocation, which cannot be made within one.
    pub fn amendment(&self) -> Option<JudgementId> {
        match self {
            Self::Approve { amendment, .. }
            | Self::Deprecate { amendment, .. }
            | Self::Retire { amendment, .. } => *amendment,
            Self::Deny { .. } | Self::Revoke { .. } => None,
        }
    }
}

/// A request to judge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JudgeRequest {
    /// What is decided.
    pub judgement: Judgement,
    /// The document.
    pub reference: Reference,
    /// Who judges, and who runs the command.
    pub by: AttributionAsk,
}

/// The standings of the ledger as the run has left it, which an approval asks of the
/// documents it has not met ([`Unmet`]).
pub(super) enum RunStandings<'a> {
    /// Those a run that keeps its assessment up to date already has (the chosen run).
    Of(&'a Assessment),
    /// None kept: they are assessed, and only when the project declares `unmet`.
    Ask,
}

/// One judgement decided: a record to write, or an approval left out.
pub(super) enum Decided {
    /// The judgement, with the record to write.
    Judged(Judged),
    /// An approval not made, with why.
    LeftOut(LeftOut),
}

/// How [`judge_all`](ShelfApp::judge_all) takes the documents of a run, in the words of
/// the domain: in the order given, each decided on the ledger as the ones before it
/// left it, on one reading of the project, and all written together, or none when one
/// is refused. The help of the verbs that take documents says it.
///
/// What holds each phrase: a refusal later in the run writes nothing
/// (`a_refusal_later_in_the_run_still_writes_nothing`), and a judgement is decided on
/// the ledger the ones before it left (`a_document_named_twice_in_a_run_is_approved_once`).
/// That the project is read once for the run, and the documents taken in the order
/// given, no test holds: it is read in [`judge_all`](ShelfApp::judge_all).
pub const RUN_ORDER: &str = "each decided on the ledger as the ones before it left it, on one \
                             reading of the project, and all written together or none when one \
                             is refused";

impl<P: ShelfWrite> ShelfApp<P> {
    /// Make a judgement and append it to the ledger, or leave out an approval that
    /// would only repeat the one that stands: a run of one, as
    /// [`judge_all`](ShelfApp::judge_all) makes it.
    ///
    /// A judgement the model refuses (a document that is not valid, a link that
    /// cannot be followed, a cycle, an expiry that is not in the future, nothing to
    /// revoke, a successor that is none, a name who may decide does not admit) writes
    /// nothing.
    pub async fn judge(&mut self, request: JudgeRequest) -> Result<JudgedAll, ShelfError> {
        self.judge_all(NonEmptyVec::new(request, Vec::new())).await
    }

    /// Make several judgements in order, on one reading of the project, and append
    /// them all, or none.
    ///
    /// Every record of the run takes one time, the time of the reading: the clock
    /// is read once, by the load, and never again in the run. So the records of one
    /// run share their time and their actor, which is how
    /// [`stats`](crate::domain::shelf::stats) tells a run.
    ///
    /// Each is decided on the ledger as the ones before it left it, so a run that
    /// approves a finding and then the spec that stands on it frames the spec on
    /// that approval. Every judgement is decided before anything is written: when one
    /// is refused, the error names it and nothing is written. (A port that fails
    /// half-way through the writes can still leave the first of them written, each
    /// whole and put on disk; the answer then says which were written
    /// ([`ShelfError::PartWay`]), and each is a record of its own, so what is there
    /// is sound.)
    ///
    /// Before any is decided, the run checks what it is asked: every reference
    /// resolves (a successor's too), and every approval's expiry is after now
    /// ([`DecisionProblem::ExpiresNotAfter`]). Then it asks the actor port once, for
    /// the requests that name no actor, whatever they would write: what an approval
    /// is depends on who makes it, so a run with no name fails even when it would
    /// leave out every document.
    ///
    /// An approval that would only repeat the reading of the one who approves
    /// ([`ApprovalKind::Repeat`]: by a reader of the content that stands, whose
    /// reading and the approval that stands have not lapsed and lapse when the new
    /// one would) is not made unless
    /// the request says `again`: it is left out with why ([`LeftOutWhy::Repeats`]),
    /// and no record is written for it. Another actor's approval of the same content
    /// is a second reading and is written. A document left out is no refusal: the
    /// others of the run are judged and written as before, and a run that leaves out
    /// every one writes nothing and fails nothing.
    ///
    /// [`ApprovalKind::Repeat`]: crate::domain::shelf::ledger::ApprovalKind::Repeat
    pub async fn judge_all(
        &mut self,
        requests: NonEmptyVec<JudgeRequest>,
    ) -> Result<JudgedAll, ShelfError> {
        let requests = requests.into_vec();
        // Kept with what the load told: an approval stops where the store refused
        // (`addressed`).
        let mut loaded = load(&self.ports).await?;
        for request in &requests {
            checked(&loaded.answer, request)?;
        }
        // The port is asked at most once a run for each name, however the requests ask.
        let mut asked = PortNames::default();
        let mut attributions = Vec::with_capacity(requests.len());
        for request in &requests {
            attributions.push(self.attribution_in(request.by.clone(), &mut asked).await?);
        }
        let mut judged = Vec::with_capacity(requests.len());
        let mut admitted = Vec::with_capacity(requests.len());
        let mut left_out = Vec::new();
        let mut revision = RunRevision::default();
        for (request, by) in requests.into_iter().zip(attributions) {
            match self
                .decide(
                    &loaded,
                    request,
                    by,
                    Taking::Named,
                    RunStandings::Ask,
                    &mut revision,
                )
                .await?
            {
                Decided::Judged(one) => {
                    admitted.push(loaded.answer.take(one.record.clone())?);
                    judged.push(one);
                }
                Decided::LeftOut(left) => left_out.push(left),
            }
        }
        self.write(&admitted).await?;
        Ok(JudgedAll { judged, left_out })
    }

    /// Append the records of a run, every one decided and admitted, in order, and put
    /// them on disk once, at the end ([`RunWrites::run`]). The one write of every use
    /// case that writes records to the ledger.
    pub(super) async fn write<'a>(
        &mut self,
        admitted: impl IntoIterator<Item = &'a TakenRecord>,
    ) -> Result<(), ShelfError> {
        let records = admitted.into_iter().collect::<Vec<_>>();
        RunWrites::run(&self.ports, |writes| {
            Box::pin(async move {
                for record in records {
                    writes.record(record).await?;
                }
                Ok(())
            })
        })
        .await
    }

    /// One judgement by `by`, decided on what is loaded, of a document the run
    /// took by `taking`; nothing is written. The request's own names are not read:
    /// the run asked for them first. An approval carries the revision of the run
    /// (`revision`, asked at its first approval), and is given what the load told
    /// (`addressed`), so the notice cannot be left behind.
    pub(super) async fn decide(
        &self,
        loaded: &Noticed<Loaded>,
        request: JudgeRequest,
        by: Attribution,
        taking: Taking,
        standings: RunStandings<'_>,
        revision: &mut RunRevision,
    ) -> Result<Decided, ShelfError> {
        let subject = identity(&loaded.answer, &request.reference)?;
        let key = loaded
            .answer
            .shelf
            .doc(subject)
            .map(|doc| doc.key().clone());
        let now = loaded.answer.now;

        // Every check first: the frame (or what stands to be revoked) and, for a
        // deprecation, the successor.
        enum Plan {
            Approve(ApproveFrame, Option<JudgedAt>, Option<JudgementId>),
            Deny(PresentFrame),
            Deprecate(PresentFrame, Option<JudgementId>),
            Retire(RetireFrame, Option<JudgementId>),
            Revoke(NonEmptySet<JudgementId>, NonBlank),
        }
        // A decision within an amendment: the document is one it reaches, on the ledger
        // the run has left ([`within`]). The refusal is the answer, made once per
        // judgement; it is not a hot path.
        #[allow(clippy::result_large_err)]
        let within_amendment = |amendment: Option<JudgementId>| match amendment {
            Some(amendment) => within(&loaded.answer, amendment, subject),
            None => Ok(()),
        };
        let mut successors = None;
        let mut unmet_told = None;
        let (plan, reason) = match request.judgement {
            Judgement::Approve {
                until,
                reason,
                again,
                amendment,
            } => {
                // The frame first, so what the model refuses stays refused; then
                // the amendment it is made within; then what the approval would be
                // and whether the run leaves it out, which are the domain's.
                let frame = frame_approve(&loaded.answer.shelf, &loaded.answer.ledger, subject)?;
                within_amendment(amendment)?;
                let kind = loaded.answer.ledger.kind_of(
                    &Asked::frame(&frame, by.actor(), until, now).within(amendment),
                    Before::Now,
                );
                if let Some(leave) = kind.left_out(taking, again) {
                    return Ok(Decided::LeftOut(LeftOut {
                        doc: subject,
                        key,
                        why: LeftOutWhy::from(leave),
                    }));
                }
                // The documents not met, before the id and the addresses are asked:
                // an approval held back asks nothing and writes nothing.
                if let Some(unmet) = Unmet::declared(&loaded.answer.shelf) {
                    let asked;
                    let standings = match standings {
                        RunStandings::Of(now) => now,
                        RunStandings::Ask => {
                            asked = loaded.answer.assess(&Listings::NotAsked);
                            &asked
                        }
                    };
                    match unmet.at_approval(&loaded.answer.ledger, standings.standings(), subject) {
                        AtApproval::Silent => {}
                        AtApproval::Told(told) => unmet_told = Some(told),
                        AtApproval::HeldBack(told) => match taking {
                            Taking::Named => return Err(ShelfError::Unmet(Box::new(told))),
                            Taking::Chosen => {
                                return Ok(Decided::LeftOut(LeftOut {
                                    doc: subject,
                                    key,
                                    why: LeftOutWhy::Unmet(told),
                                }));
                            }
                        },
                    }
                }
                (Plan::Approve(frame, until, amendment), reason)
            }
            Judgement::Deny { reason } => (
                Plan::Deny(frame_present(&loaded.answer.shelf, subject)?),
                reason,
            ),
            Judgement::Deprecate {
                successor,
                reason,
                amendment,
            } => {
                let frame = frame_present(&loaded.answer.shelf, subject)?;
                within_amendment(amendment)?;
                let of = Successors::of(&loaded.answer.shelf, &loaded.answer.ledger, subject);
                if let Some(successor) = successor {
                    let named = identity(&loaded.answer, &successor)?;
                    let listed = match &of {
                        Successors::None => false,
                        Successors::Some(ids) => ids.iter().any(|id| *id == named),
                    };
                    if !listed {
                        return Err(ShelfError::NotASuccessor {
                            subject,
                            successor: named,
                        });
                    }
                }
                successors = Some(of);
                (Plan::Deprecate(frame, amendment), reason)
            }
            Judgement::Retire { reason, amendment } => {
                let frame = frame_retire(&loaded.answer.shelf, subject);
                within_amendment(amendment)?;
                (Plan::Retire(frame, amendment), reason)
            }
            Judgement::Revoke { reason } => {
                let standing = match loaded.answer.ledger.status_of(subject) {
                    DeclaredStatus::Pending => return Err(ShelfError::NothingToRevoke { subject }),
                    DeclaredStatus::Approved(approval) => approval.judgement(),
                    DeclaredStatus::Against { judgement, .. } => judgement,
                };
                let targets = NonEmptySet::from_set(BTreeSet::from([standing]))?;
                (Plan::Revoke(targets, reason), None)
            }
        };

        let id = self
            .ports
            .ids()
            .new_judgement_id()
            .await
            .map_err(port(ShelfPort::Ids))?;

        // An approval pins a name of a depends link with nothing there as absent; say
        // so, since a wrong name is pinned in the same way as evidence not written yet.
        let (record, absent) = match plan {
            Plan::Approve(frame, until, amendment) => {
                let frame = self.addressed(loaded, frame, revision).await?;
                let absent = loaded
                    .answer
                    .shelf
                    .doc(subject)
                    .map_or_else(Vec::new, |doc| {
                        doc.absent_artifacts()
                            .into_iter()
                            .map(|(link, artifact)| (link.clone(), artifact.clone()))
                            .collect()
                    });
                (
                    Record::Decision(Decision::approve(
                        id, frame, until, amendment, by, now, reason,
                    )?),
                    absent,
                )
            }
            Plan::Deny(frame) => (
                Record::Decision(Decision::deny(id, frame, by, now, reason)?),
                Vec::new(),
            ),
            Plan::Deprecate(frame, amendment) => (
                Record::Decision(Decision::deprecate(id, frame, amendment, by, now, reason)?),
                Vec::new(),
            ),
            Plan::Retire(frame, amendment) => (
                Record::Decision(Decision::retire(id, frame, amendment, by, now, reason)?),
                Vec::new(),
            ),
            Plan::Revoke(targets, reason) => (
                Record::Revocation(Revocation::new(id, targets, by, now, reason)),
                Vec::new(),
            ),
        };
        Ok(Decided::Judged(Judged {
            record,
            subject,
            key,
            successors,
            absent,
            unmet: unmet_told,
        }))
    }

    /// The frame of an approval with the address of each document and artifact it
    /// stands on and the revision now (rule A5); which address goes on which item is
    /// the domain's ([`ApproveFrame::addressed`]).
    ///
    /// The address of an artifact is the one its adapter answered with its hash when
    /// the project was loaded, so the two are of one reading; the files of the
    /// documents are asked of the [`DocSource`] now. Outside version control, or with
    /// no Git, or where an address is held back, the record is written without one;
    /// that is no error. Where the store is there and cannot be read (what the load
    /// read, or the files of the documents), the approval is not written: the run fails
    /// at that answer ([`ShelfError::StoreRefused`]), before the revision is
    /// asked, so an approval never loses its address silently. When HEAD cannot be read
    /// though it was born, `revision` fails the run the same way. Only an approval asks
    /// this; the other judgements carry no address and are written as before. The
    /// revision is asked once a run ([`RunRevision`]), at its first approval, and every
    /// approval of the run carries the same.
    async fn addressed(
        &self,
        loaded: &Noticed<Loaded>,
        frame: ApproveFrame,
        revision: &mut RunRevision,
    ) -> Result<ApproveFrame, ShelfError> {
        if let StoreNotice::Refused(refusal) = &loaded.notice {
            return Err(ShelfError::StoreRefused(refusal.clone()));
        }
        let addresses = match self
            .ports
            .docs()
            .addresses(Side::After, &frame.files())
            .await
            .map_err(port(ShelfPort::Docs))?
        {
            StoreAnswer::Found(addresses) => addresses,
            StoreAnswer::NotKept | StoreAnswer::Withheld(_) => BTreeMap::new(),
            StoreAnswer::Refused(refusal) => return Err(ShelfError::StoreRefused(refusal)),
        };
        let revision = revision.of(self.ports.revisions()).await?;
        Ok(frame.addressed(&addresses, &loaded.answer.artifacts, revision))
    }
}

/// The revision of one run of judgements: asked of the [`RevisionSource`] at the first
/// approval that needs it, and kept for every other approval of the run, so the run
/// asks once and its approvals agree. A run that approves nothing never asks.
#[derive(Debug, Default)]
pub(super) struct RunRevision(Option<Option<Revision>>);

impl RunRevision {
    /// The revision of the run, asked of `source` the first time. A source that fails
    /// is [`ShelfError::Port`], and is asked again by the next approval of the run, if
    /// the run goes on.
    async fn of<R: RevisionSource>(&mut self, source: &R) -> Result<Option<Revision>, ShelfError> {
        if let Some(asked) = &self.0 {
            return Ok(asked.clone());
        }
        let asked = source.revision().await.map_err(port(ShelfPort::Revision))?;
        self.0 = Some(asked.clone());
        Ok(asked)
    }
}
