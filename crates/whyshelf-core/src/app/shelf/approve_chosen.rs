//! The use case that approves, in one run and upstream first, the documents two rules
//! take: `judge approve --stale` (every approval that no longer holds) and
//! `judge approve --pending` (every pending document, or those named and the pending
//! ones they stand on), alone or together.
//!
//! ```text
//!   load ── --until after now? ── the references resolve, each pending? ── assess
//!     --stale:   stale ──► expired or stale ─────────┐   broken ──► left out (Broken)
//!     --pending: pending, or pending_upstream ───────┤
//!                                                    ▼
//!     the actor, asked once ──► upstream_first ──► one at a time:
//!        held_back by an upstream, as the run left it ──► left out (StandsOn)
//!        frame_approve refuses ─────────────────────────► left out (Refused)
//!        would repeat the actor's own reading ──────────► left out (Repeats)
//!        would be another actor's second reading ───────► left out (SecondReading)
//!        has not met a related approved document, at error ─► left out (Unmet)
//!        the actor may not approve in its book ─────────► left out (NotAdmitted)
//!        otherwise decided, on the ledger the ones before it left
//!   every one decided ──► written, all together
//! ```
//!
//! Which documents are taken is the domain's, one rule each ([`stale`], [`pending`],
//! [`pending_upstream`]); this use case only joins the two sets. They are apart: a
//! stale document has an approval that stands, a pending one has none.
//!
//! Only what would hold once approved is approved. A broken approval is not: what it
//! stood on is gone, refused or cannot be trusted (an artifact pinned there that is
//! gone, an upstream that is not valid, a cycle). Nor is one whose frame the model
//! refuses now, nor one a `Depends` link of which names a document that is broken,
//! pending or stale and not in the run (approve it first), approved and awaiting the
//! approvals of other names (another name is to approve it first), or itself left out
//! for any reason but a repeat or a second reading ([`held_back`]). Nor is one stale only
//! through its upstream's upstream, whose hash is new, when the run approved its
//! upstream again: what it pinned is unchanged, so an approval now would repeat it
//! ([`ApprovalKind::Repeat`]), and it holds again without one. Nor is an approval of
//! the content that stands by an actor who has not read it
//! ([`ApprovalKind::SecondReading`]): the run chose the document by a rule and did
//! not read it, so it writes no second reading (one is said by naming the document,
//! with `judge approve <ref>`); one stale only through an upstream the run approved
//! again, taken by another actor's run, is left out so. An expired approval is not:
//! anyone's approval of it approves it again ([`ApprovalKind::Renewal`]).
//! Such a document stands, so it holds back nothing on it; whether a run leaves it
//! out is the domain's ([`ApprovalKind::left_out`]). Nor is an approval the rules of
//! who may decide do not admit for the actor in the document's book
//! ([`Ledger::accept`]): the run still approves the others, and exits as it would
//! (a named `judge approve` is refused instead), and what stands on it is held back.
//! So is a pending document that has not met a related approved document when
//! `[check] unmet` counts that at `error` ([`LeftOutWhy::Unmet`]); its list is made on
//! the ledger the earlier ones of the run left, so a document approved earlier in the
//! run is a candidate of the later ones.
//! Each is left out with why, never
//! passed over in silence. What neither rule takes is not touched: `--stale` alone
//! touches no pending document, and `--pending` alone approves nothing again.
//!
//! The actor, and who ran the command, are asked once, after what the run is asked is
//! checked and before any document is decided, even when nothing is taken: what an
//! approval is depends on who makes it.
//!
//! The documents are taken upstream first ([`upstream_first`]), so every upstream of
//! the set is decided, or left out, before what stands on it, and one pass is the
//! whole closure: nothing left out later could have held back one decided earlier.
//! The run is decided whole before anything is written, as
//! [`judge_all`](super::ShelfApp::judge_all)'s is.
//!
//! Each document is decided on the ledger the earlier ones of the run left, and so
//! is what holds it back: after each approval decided, the ledger is built again
//! with it (as the frame and [`Ledger::kind_of`] read it) and assessed again, by the
//! one [`assess`](crate::domain::shelf::freshness::assess), so an upstream stale only
//! through a pending one the run approved holds nothing back. Which documents the
//! run takes is read once, from the assessment before the run. That costs one
//! assessment of the whole project per approval made.
//!
//! An artifact a link names with nothing there is pinned as absent, as any approval
//! pins it, and told in [`Judged::absent`]; what is never approved again is an
//! approval whose artifact was pinned there and is gone.
//!
//! [`stale`]: crate::domain::shelf::order::stale
//! [`pending`]: crate::domain::shelf::order::pending
//! [`pending_upstream`]: crate::domain::shelf::order::pending_upstream
//! [`upstream_first`]: crate::domain::shelf::order::upstream_first
//! [`held_back`]: crate::domain::shelf::order::held_back
//! [`ApprovalKind::Repeat`]: crate::domain::shelf::ledger::ApprovalKind::Repeat
//! [`ApprovalKind::SecondReading`]: crate::domain::shelf::ledger::ApprovalKind::SecondReading
//! [`ApprovalKind::left_out`]: crate::domain::shelf::ledger::ApprovalKind::left_out
//! [`Ledger::kind_of`]: crate::domain::shelf::ledger::Ledger::kind_of
//! [`Ledger::accept`]: crate::domain::shelf::ledger::Ledger::accept

use std::collections::{BTreeMap, BTreeSet};

use crate::domain::id::DocId;
use crate::domain::nonempty::{NonBlank, NonEmptyVec};
use crate::domain::shelf::artifact::Listings;
use crate::domain::shelf::freshness::{Origin, OriginGroup};
use crate::domain::shelf::ledger::{JudgedAt, Taking};
use crate::domain::shelf::lookup::Reference;
use crate::domain::shelf::order::{
    Lapse, Rule, TakenAs, held_back, pending, pending_of, pending_upstream, stale, upstream_first,
};

use super::ShelfApp;
use super::attribution::AttributionAsk;
use super::error::ShelfError;
use super::judge::{
    Decided, JudgeRequest, Judgement, RunRevision, RunStandings, expires_after_now,
};
use super::load::load;
use super::ports::ShelfWrite;
use super::read::identity;
use super::report::{Judged, LeftOut, LeftOutKind, LeftOutWhy, Names};

/// Which pending documents `--pending` takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PendingScope {
    /// Every pending document.
    All,
    /// The documents named, each of which must be pending, and every pending
    /// document they stand on through `Depends` links, transitively.
    UpstreamOf(NonEmptyVec<Reference>),
}

/// Which rules take the documents of the run: at least one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choose {
    /// `--stale`: the approvals that are expired or stale.
    Stale,
    /// `--pending`: the pending documents of the scope.
    Pending(PendingScope),
    /// Both, in one run.
    StaleAndPending(PendingScope),
}

impl Choose {
    fn stale(&self) -> bool {
        matches!(self, Self::Stale | Self::StaleAndPending(_))
    }

    fn pending(&self) -> Option<&PendingScope> {
        match self {
            Self::Stale => None,
            Self::Pending(scope) | Self::StaleAndPending(scope) => Some(scope),
        }
    }
}

/// A request to approve, in one run, what the rules chosen take.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApproveChosenRequest {
    /// Which rules take the documents.
    pub choose: Choose,
    /// Why, for every approval made. Required.
    pub reason: NonBlank,
    /// Who judges, and who runs the command.
    pub by: AttributionAsk,
    /// When every approval made lapses, if they do: one expiry for the whole run. An
    /// expiry an approval had before is not carried over.
    pub until: Option<JudgedAt>,
}

/// A request to approve again every approval that is expired or stale: the run of
/// [`Choose::Stale`] alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApproveStaleRequest {
    /// Why, for every approval made. Required.
    pub reason: NonBlank,
    /// Who judges, and who runs the command.
    pub by: AttributionAsk,
    /// When every approval made lapses, if they do: one expiry for the whole run. An
    /// expiry an approval had before is not carried over.
    pub until: Option<JudgedAt>,
}

/// One approval of the run, with why its document was taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChosenJudged {
    /// Why the run took the document.
    pub taken: TakenAs,
    /// The approval, as `judge` makes it.
    pub judged: Judged,
}

impl ChosenJudged {
    /// The rule that took the document.
    pub fn rule(&self) -> Rule {
        self.taken.rule()
    }
}

/// One document the run took and did not approve, with the rule that took it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChosenLeftOut {
    /// The rule.
    pub rule: Rule,
    /// The document and why.
    pub left: LeftOut,
}

/// What a run of `judge approve --stale` or `--pending` wrote, and what it left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChosenApproved {
    /// The approvals made, upstream first; empty when nothing could be approved.
    pub judged: Vec<ChosenJudged>,
    /// The documents taken and not approved, by identity.
    pub left_out: Vec<ChosenLeftOut>,
    /// The keys of the documents, as the project was read.
    pub names: Names,
    /// The run counted: by rule, by where the lapses started, by why a document was
    /// left out.
    pub summary: RunSummary,
}

/// What a run did, counted once, from the list it answers ([`ChosenApproved::judged`]
/// and [`ChosenApproved::left_out`]) and from the origins of the project before the
/// run, which the run's own approvals take away.
///
/// The three of [`approved`](Self::approved) add up to the number of approvals made,
/// and the counts of [`left_out`](Self::left_out) to the number of documents left out.
/// The counts of [`origins`](Self::origins) need not add up to either: an approval
/// under two origins is counted under both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunSummary {
    /// The approvals made, by how the document was taken.
    pub approved: ApprovedCounts,
    /// The origins of the lapses that the approvals made again, as the project stood
    /// before the run: the one with the most approvals made again first, and
    /// otherwise in the order [`Assessment::origins`] gives. An origin under which
    /// nothing was approved again is not here.
    ///
    /// [`Assessment::origins`]: crate::domain::shelf::freshness::Assessment::origins
    pub origins: Vec<OriginApproved>,
    /// The documents left out, by the kind of reason. Only a kind that occurred is a
    /// key; one that is not is none.
    pub left_out: BTreeMap<LeftOutKind, usize>,
}

/// The approvals of a run, by how the document was taken.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ApprovedCounts {
    /// Approved with no decision standing about it before.
    pub pending: usize,
    /// Approved again, the approval having expired.
    pub expired: usize,
    /// Approved again, the approval having gone stale.
    pub stale: usize,
}

/// One origin of the lapses, with the approvals the run made again under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OriginApproved {
    /// Where the lapses started.
    pub origin: Origin,
    /// The approvals of the run that were degraded under this origin before it: never
    /// 0.
    pub approved: usize,
}

/// Count a run, once: the one place the counts of [`RunSummary`] are made. `before` is
/// the origins of the project as the run found it.
fn summarize(
    judged: &[ChosenJudged],
    left_out: &[ChosenLeftOut],
    before: &[OriginGroup],
) -> RunSummary {
    let mut approved = ApprovedCounts::default();
    for one in judged {
        match one.taken {
            TakenAs::Pending => approved.pending += 1,
            TakenAs::Again(Lapse::Expired) => approved.expired += 1,
            TakenAs::Again(Lapse::Stale) => approved.stale += 1,
        }
    }
    let again: BTreeSet<DocId> = judged
        .iter()
        .filter(|one| matches!(one.taken, TakenAs::Again(_)))
        .map(|one| one.judged.subject)
        .collect();
    let mut origins: Vec<OriginApproved> = before
        .iter()
        .filter_map(|group| {
            let approved = group.degraded.intersection(&again).count();
            (approved > 0).then(|| OriginApproved {
                origin: group.origin.clone(),
                approved,
            })
        })
        .collect();
    // A stable sort: the origins with as many keep the order `origins()` gave.
    origins.sort_by_key(|one| std::cmp::Reverse(one.approved));
    let mut by_kind: BTreeMap<LeftOutKind, usize> = BTreeMap::new();
    for one in left_out {
        *by_kind.entry(one.left.why.kind()).or_default() += 1;
    }
    RunSummary {
        approved,
        origins,
        left_out: by_kind,
    }
}

impl<P: ShelfWrite> ShelfApp<P> {
    /// Approve again, in one run and upstream first, every approval that is expired or
    /// stale and would hold once approved again: [`approve_chosen`] with
    /// [`Choose::Stale`] alone, which touches no pending document.
    ///
    /// [`approve_chosen`]: ShelfApp::approve_chosen
    pub async fn approve_stale(
        &mut self,
        request: ApproveStaleRequest,
    ) -> Result<ChosenApproved, ShelfError> {
        self.approve_chosen(ApproveChosenRequest {
            choose: Choose::Stale,
            reason: request.reason,
            by: request.by,
            until: request.until,
        })
        .await
    }

    /// Approve, in one run and upstream first, every document the rules chosen take
    /// that would hold once approved; leave out the rest, each with why (the rule is
    /// on the module page).
    ///
    /// Every approval of the run takes one time, the time of the reading, as
    /// [`judge_all`](ShelfApp::judge_all)'s records do.
    ///
    /// `until` applies to every approval of the run, and must be after now: one that
    /// is not is refused before anything is selected, even when nothing is taken
    /// ([`DecisionProblem::ExpiresNotAfter`](crate::domain::shelf::ledger::DecisionProblem::ExpiresNotAfter)).
    /// Then each reference of the
    /// [`PendingScope`] is resolved, and one that names nothing, or a document that is
    /// not pending ([`ShelfError::NotPending`]), fails the request. Then the names of
    /// who judges are asked once (the request's, else the actor port's), and no actor
    /// fails the run.
    /// Nothing to approve is an empty run, which writes nothing. No refusal of a
    /// frame fails the run (the document is left out); a port that fails, or a
    /// decision that breaks an invariant, does, and then nothing is written.
    pub async fn approve_chosen(
        &mut self,
        request: ApproveChosenRequest,
    ) -> Result<ChosenApproved, ShelfError> {
        // Kept with what the load told: an approval stops where the store refused
        // (`decide`).
        let mut loaded = load(&self.ports).await?;
        expires_after_now(&loaded.answer, request.until)?;
        let assessment = loaded.answer.assess(&Listings::NotAsked);
        // The origins before the run: its approvals take them away, so they are kept for
        // the summary, which is made once at the end.
        let before = assessment.origins();
        let names = loaded.answer.names();
        let key_of = |id: DocId| names.key_of(id).cloned();

        let mut rules: BTreeMap<DocId, TakenAs> = BTreeMap::new();
        if let Some(scope) = request.choose.pending() {
            let chosen = match scope {
                PendingScope::All => pending(&loaded.answer.shelf, &assessment),
                PendingScope::UpstreamOf(references) => {
                    let mut named = BTreeSet::new();
                    for reference in references.iter() {
                        let id = identity(&loaded.answer, reference)?;
                        pending_of(&loaded.answer.shelf, &assessment, id).map_err(|why| {
                            ShelfError::NotPending {
                                reference: reference.clone(),
                                subject: id,
                                why,
                            }
                        })?;
                        named.insert(id);
                    }
                    pending_upstream(&loaded.answer.shelf, &assessment, &named)
                }
            };
            rules.extend(chosen.into_iter().map(|id| (id, TakenAs::Pending)));
        }
        let mut left_out: Vec<ChosenLeftOut> = Vec::new();
        if request.choose.stale() {
            let choice = stale(&assessment);
            rules.extend(
                choice
                    .again
                    .into_iter()
                    .map(|(id, lapse)| (id, TakenAs::Again(lapse))),
            );
            left_out.extend(
                choice
                    .broken
                    .into_iter()
                    .map(|(id, degradation)| ChosenLeftOut {
                        rule: Rule::Stale,
                        left: LeftOut {
                            doc: id,
                            key: key_of(id),
                            why: LeftOutWhy::Broken(degradation),
                        },
                    }),
            );
        }
        let by = self.attribution(request.by).await?;
        let run: BTreeSet<DocId> = rules.keys().copied().collect();
        // upstream_first orders exactly the members of `run`, the keys of `rules`, so
        // each comes with why it was taken.
        let order: Vec<(DocId, TakenAs)> =
            upstream_first(&loaded.answer.shelf, &loaded.answer.ledger, &run)
                .into_iter()
                .filter_map(|id| rules.get(&id).map(|taken| (id, *taken)))
                .collect();

        // Hold-back reads standings as the run has left them: the assessment is made
        // again of the ledger each approval decided leaves, the ledger the frame and
        // `kind_of` already read.
        let mut now = assessment;
        let mut judged: Vec<ChosenJudged> = Vec::new();
        let mut admitted = Vec::new();
        let mut revision = RunRevision::default();
        for (id, taken) in order {
            // An upstream left out because an approval would repeat a reading, or be
            // a second one, stands, and holds nothing back: what stands on it is
            // decided as any other.
            let left: BTreeSet<DocId> = left_out
                .iter()
                .filter(|l| {
                    !matches!(
                        l.left.why,
                        LeftOutWhy::Repeats { .. } | LeftOutWhy::SecondReading { .. }
                    )
                })
                .map(|l| l.left.doc)
                .collect();
            let leave = |why: LeftOutWhy| ChosenLeftOut {
                rule: taken.rule(),
                left: LeftOut {
                    doc: id,
                    key: key_of(id),
                    why,
                },
            };
            if let Some(held) = held_back(&loaded.answer.shelf, &now, id, &run, &left) {
                left_out.push(leave(LeftOutWhy::StandsOn {
                    key: key_of(held.upstream),
                    held,
                }));
                continue;
            }
            let decided = self
                .decide(
                    &loaded,
                    JudgeRequest {
                        judgement: Judgement::Approve {
                            until: request.until,
                            reason: Some(request.reason.clone()),
                            again: false,
                            amendment: None,
                        },
                        reference: Reference::Id(id),
                        by: AttributionAsk {
                            actor: Some(by.actor().clone()),
                            ran_by: by.ran_by().cloned(),
                        },
                    },
                    by.clone(),
                    Taking::Chosen,
                    RunStandings::Of(&now),
                    &mut revision,
                )
                .await;
            match decided {
                Ok(Decided::Judged(one)) => match loaded.answer.take(one.record.clone()) {
                    Ok(record) => {
                        now = loaded.answer.assess(&Listings::NotAsked);
                        admitted.push(record);
                        judged.push(ChosenJudged { taken, judged: one });
                    }
                    // The actor may not approve in the document's book: the others are
                    // approved, and what stands on it is held back.
                    Err(ShelfError::NotAdmitted(not)) => {
                        left_out.push(leave(LeftOutWhy::NotAdmitted(not)));
                    }
                    Err(other) => return Err(other),
                },
                // A candidate whose approval now would repeat the actor's own reading
                // (stale only through its upstream's upstream, whose hash is new,
                // when this run approved its upstream again on the same hash), or be
                // another actor's second reading, which a chosen run does not write.
                Ok(Decided::LeftOut(left)) => left_out.push(ChosenLeftOut {
                    rule: taken.rule(),
                    left,
                }),
                Err(ShelfError::Refused(refusal)) => {
                    left_out.push(leave(LeftOutWhy::Refused(refusal)));
                }
                Err(other) => return Err(other),
            }
        }
        self.write(&admitted).await?;
        left_out.sort_by_key(|l| l.left.doc);
        let summary = summarize(&judged, &left_out, &before);
        Ok(ChosenApproved {
            judged,
            left_out,
            names,
            summary,
        })
    }
}
