//! What can settle an origin of stale approvals, and what can settle a notice of
//! `check` about the covering links and the names of documents: the things a person can
//! say or do about it, in the order a person would try them.
//!
//! [`origins_asked`], then [`Foreseen::of`], then [`settle_all`] is the one way: it
//! reads the [`OriginGroup`]s (where degradations start, what happened there and who
//! holds each cause there) and what the approving commands would approve, foreseen
//! once for the shelf ([`Foreseen`]: the approvals `judge approve --stale` would make
//! again, [`stale_taken`], and what the frame says of each approval by name), and
//! returns the [`Settled`] of each origin: its [`Settlement`]s, and the approvals the
//! frame refuses. whyshelf does not guess what an edit means: it lists what can be
//! said and says none of it, and it runs none of it.
//!
//! # What settles what
//!
//! One row per [`OriginEvent`]; the rule is stated here and nowhere else. `h` is the
//! smallest identity among the approvals that hold a cause of an `Edited`,
//! `Arrived`, `Relinked` or `Reinterpreted` event of the origin themselves ([`OriginGroup::held`]),
//! whose `diff` shows what happened; `d` the document the origin is, and `k` the
//! artifact it is.
//!
//! | what happened | what can settle it | can approving again settle it (`ApproveStale`) |
//! |---|---|---|
//! | `Edited` | `ReadDiff(h)`, and `DeclareSame` of `d` (an origin that is a document) or of `k` (an artifact) | yes |
//! | `Arrived`, `Relinked`, `Reinterpreted` | `ReadDiff(h)` | yes |
//! | `Gone` | `FindMoves`, `DeclareMoved(k)` | no: it is broken, and `--stale` leaves a broken approval out |
//! | `Expired` | [`Approval::Until`] of `d` | no: `--stale` approves with no expiry unless told one, so a lapsed approval is approved again with [`Approval::Until`] |
//! | `UpstreamPending` | [`Approval::Pending`] of `d`, the upstream | no: until the upstream is decided, approving again changes nothing and is left out as repeated |
//! | `UpstreamAwaiting` | [`Approval::AsAnother`] of `d`, the upstream, by a name that has not approved it | no: until another name approves the upstream, `--stale` holds back what stands on it (`stands_on`, `upstream_is` `awaiting`) |
//! | `UpstreamSuperseded` | none: write the link to the successor, and the change of the link is a stale approval of its own | no: the frame refuses an approval on an upstream decided against, a deprecated one with successors included, so `--stale` leaves it out as refused |
//! | `LinkBehindMove` | none: write the link to the new name, and the change of the link is a stale approval of its own | no: as above, repeated |
//! | `UpstreamRefused`, `NotValid`, `Cycle` | none: mend the file, or look at the decision again, until there is something to say | no: it is broken |
//!
//! The third column is one private function over the events, so an event cannot be
//! added without saying it.
//!
//! # What the list says
//!
//! - **The order is read, then declare, then approve.** A person reads what changed
//!   before saying the meaning is kept, and says that before approving what is left.
//!   Each settlement is listed once, however many events or approvals lead to it.
//! - **`ApproveStale` is last, and only when it would take something of this
//!   origin.** The event can be settled by approving again (the third column), and at
//!   least one approval degraded by the origin is one `--stale` would make again
//!   ([`stale_taken`]; strengths are not read again here).
//! - **`ApproveStale` acts on the whole shelf.** `judge approve --stale` takes every
//!   approval that is expired or stale, not those of this origin, and approves them
//!   with no expiry: an approval that had one loses it. When an origin holds both an
//!   expiry and an edit, [`Approval::Until`] and [`Settlement::ApproveStale`] are both
//!   listed, and the second drops the expiry that the first keeps.
//! - **An approval by name is listed only when the frame takes it.**
//!   [`Approval::Until`], [`Approval::Pending`] and [`Approval::AsAnother`] each
//!   approve one document by naming it, in a run of one (`judge approve <d>`), and each
//!   is listed in [`Settled::next`] only when [`Foreseen`] says the frame takes an
//!   approval of it ([`origins_asked`] says which documents it is asked about), since
//!   a command the frame refuses settles nothing (REQ-31); what it does not foresee is
//!   on [`Foreseen`]. One the frame refuses is not listed as a command, since no other
//!   command settles that event: it is told in [`Settled::withheld`], with the
//!   [`FrameRefusal`] that says why. One the frame was not asked about is in neither.
//!   [`Settled::withheld`] is in the order of the list, each once.
//! - **`DeclareSame` may be refused.** `judge same` refuses when approvals pinned
//!   several earlier hashes that do not mean the same and `--from` names none, and
//!   says which hashes there are. The settlement does not choose one: choosing the
//!   hash the edit is read from is a person's, and the refusal lists the candidates.
//! - **An origin that is the declaration** (a link that now declares another
//!   comparison) is no one document or artifact, so there is nothing to declare the
//!   meaning of: it has [`Settlement::ReadDiff`] and, when the shelf takes them,
//!   [`Settlement::ApproveStale`]. A cycle has no settlement.
//!
//! The words a settlement is typed as belong to the command line, not to this
//! module: a settlement is a fact of the model, and the command that carries it out
//! is its surface's.
//!
//! # What settles a notice
//!
//! [`settle_notice`] is the one place that says what can settle a notice of `check`,
//! from what the notice is about ([`NoticeSubject`], which [`subjects`] makes). One row
//! per subject, in the order a person would try them:
//!
//! | what the notice is about | what can settle it |
//! |---|---|
//! | an exemption not needed that is surplus ([`NoticeSubject::UnneededSurplus`]) | `Withdraw` of it, and `WithdrawSurplus` |
//! | an exemption not needed that a person is to look at ([`NoticeSubject::UnneededHeld`]) | `Withdraw` of it |
//! | exemptions repeated ([`NoticeSubject::Repeated`]) | `Withdraw` of the surplus (every one but the one that stays), and `WithdrawSurplus` |
//! | a document, a name or a part no covering link reaches, of either strength ([`NoticeSubject::Uncovered`]) | `Exempt` it from the link; an error strength included, since the gap is a state an exemption is for, and the frame takes it |
//! | a name with nothing there that an approval pinned ([`NoticeSubject::AbsentGone`]) | `FindMoves`, `DeclareMoved` of the name: the same as an origin that is gone |
//! | a name with nothing there that none pinned ([`NoticeSubject::AbsentNever`]) | none: it is mended by editing the document that writes it |
//!
//! `WithdrawSurplus` acts on the whole shelf, as `ApproveStale` does: it withdraws
//! every exemption that [`ExemptionGroup::surplus`] names, not only those of the
//! notice, and decides nothing of what a person is to look at. It is listed beside
//! the `Withdraw` of the notice so that a person who sees the notice can settle all
//! of them in one run, and knows that it is all of them.
//!
//! # What carrying one out does
//!
//! [`Settlement::effect`] says, for each settlement, what carrying it out acts on
//! ([`EffectScope`]), what it writes ([`EffectWrites`]) and what becomes of an
//! expiry ([`EffectExpiry`]). The rule is this table and the one match beside it:
//!
//! | settlement | acts on | writes | expiry |
//! |---|---|---|---|
//! | `ReadDiff(h)` | one document, the approval of `h` | nothing | untouched |
//! | `DeclareSame` of `d` | one document | a declaration of one edit, from the earlier hash to now; no approval | untouched |
//! | `DeclareSame` of `k` | one artifact | a declaration of one edit, as above | untouched |
//! | `FindMoves` | every name of the shelf pinned with nothing behind it | nothing | untouched |
//! | `DeclareMoved(k)` | one artifact | a declaration that it moved | untouched |
//! | [`Approval::Pending`] | one document | an approval | untouched |
//! | [`Approval::AsAnother`] | one document | an approval | dropped: the approval made has no expiry unless `--until` is given, and one with another expiry than the approval that stands renews it |
//! | [`Approval::Until`] | one document | an approval | given: a new expiry |
//! | `ApproveStale` | every stale or expired approval of the shelf | approvals | dropped: no expiry unless `--until` is given |
//! | `Withdraw` | the records named | a withdrawal of them, one revocation | untouched |
//! | `WithdrawSurplus` | every exemption of the shelf that is surplus | a withdrawal of them, one revocation (none when there is none) | untouched |
//! | `Exempt` of a document | one document | an exemption | untouched |
//! | `Exempt` of an artifact | one artifact | an exemption | untouched |
//!
//! What a settlement costs later is not part of its effect: it is what the ledger
//! and [`stats`](super::stats) read of what it wrote. An approval is counted by
//! `stats` as made again, with the pins that changed under it as its origins; a
//! declaration of the same meaning or of a move writes no approval, so it makes none
//! again, and it declares one edit only: the next edit is stale again.
//!
//! [`stale_taken`]: super::order::stale_taken
//! [`order::stale`]: super::order::stale
//! [`subjects`]: super::notice::subjects
//! [`ExemptionGroup::surplus`]: super::coverage::ExemptionGroup::surplus

use crate::domain::id::DocId;
use crate::domain::nonempty::NonEmptySet;

use super::artifact::ArtifactKey;
use super::coverage::Surplus;
use super::freshness::{Origin, OriginEvent, OriginGroup};
use super::ledger::{ExemptOf, ExemptSubject, FrameRefusal, JudgementId};
use super::notice::NoticeSubject;
use super::order::{Foreseen, Framed, OriginsAsked};

/// One thing a person can say or do that may settle an origin.
///
/// Why a type and not a command: what can settle an origin is a fact of the model,
/// and the words that say it (a command line, a menu) are the surface's. whyshelf
/// does not guess what an edit means: it lists what can be said and says none of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Settlement {
    /// Read what changed, in the approval of this document (one that holds a cause
    /// of the origin, so that its `diff` shows the change).
    ReadDiff(DocId),
    /// Declare that the edit keeps the meaning: of this document, or of this
    /// artifact. A person may be asked to name the earlier hash it is read from.
    DeclareSame(SameSubject),
    /// Look for where the gone artifacts went.
    FindMoves,
    /// Declare that this artifact moved, to a new name a person gives.
    DeclareMoved(ArtifactKey),
    /// Approve one document by naming it, in a run of one.
    Approve(Approval),
    /// Approve again every approval of the shelf that an edit made stale (`judge
    /// approve --stale`): not only those of this origin, and with no expiry.
    ApproveStale,
    /// Withdraw these records by their identity (`judge withdraw`), with one
    /// revocation.
    Withdraw(WithdrawTargets),
    /// Withdraw every exemption of the shelf that is surplus (`judge withdraw
    /// --surplus`): not only those of the notice, and none that a person is to look at
    /// ([`ExemptionGroup::surplus`](super::coverage::ExemptionGroup::surplus)).
    WithdrawSurplus,
    /// Declare that a document or an artifact is not expected to be reached by one
    /// covering link (`judge exempt`).
    Exempt(ExemptTarget),
}

/// The records a [`Settlement::Withdraw`] withdraws: at least one, each once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WithdrawTargets(NonEmptySet<JudgementId>);

impl WithdrawTargets {
    /// The records to withdraw.
    pub fn new(ids: NonEmptySet<JudgementId>) -> Self {
        Self(ids)
    }

    /// The records, smallest identity first.
    pub fn ids(&self) -> impl Iterator<Item = JudgementId> + '_ {
        self.0.iter().copied()
    }
}

/// What a [`Settlement::Exempt`] declares an exemption of: a document or an artifact,
/// and the covering link it is not expected to be reached by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExemptTarget(ExemptOf);

impl ExemptTarget {
    /// The exemption to make.
    pub fn new(of: ExemptOf) -> Self {
        Self(of)
    }

    /// What it is of: the subject, the book that declares the link and its name.
    pub fn of(&self) -> &ExemptOf {
        &self.0
    }
}

/// An approval of one document by naming it, in a run of one (`judge approve <d>`):
/// the three kinds a [`Settlement`] can be, each with the document it approves. The one
/// place the kinds are written side by side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Approval {
    /// Approve the pending upstream this origin is.
    Pending(DocId),
    /// Approve the upstream this origin is, by a name that has not approved it: its
    /// approval awaits the approvals of other names, and the same name approving it
    /// again would only repeat its reading, and write nothing.
    AsAnother(DocId),
    /// Approve this document again, with a new expiry.
    Until(DocId),
}

impl Approval {
    /// The document the approval is of.
    pub fn doc(&self) -> DocId {
        match self {
            Self::Pending(doc) | Self::AsAnother(doc) | Self::Until(doc) => *doc,
        }
    }
}

/// An approval by name that would settle an origin and is not listed in
/// [`Settled::next`], because the frame refuses it now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Withheld {
    /// The approval that is not offered.
    pub approval: Approval,
    /// Why the frame refuses it.
    pub why: FrameRefusal,
}

/// What can be said of one origin: what settles it, and what would, if the frame did
/// not refuse it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settled {
    /// What can settle the origin, in the order a person would try it: read first,
    /// then declare, then approve; each once.
    pub next: Vec<Settlement>,
    /// The approvals by name that would settle it and the frame refuses, in the order
    /// of `next`, each with the refusal. Not commands: nothing is offered to be typed.
    pub withheld: Vec<Withheld>,
}

/// What carrying out a [`Settlement`] does: what it acts on, what it writes and what
/// becomes of an expiry. Made by [`Settlement::effect`] alone; the words that say it
/// are the surface's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Effect {
    /// What it acts on.
    pub scope: EffectScope,
    /// What it writes.
    pub writes: EffectWrites,
    /// What becomes of an expiry.
    pub expiry: EffectExpiry,
}

/// What carrying out a settlement acts on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectScope {
    /// One document, by naming it.
    OneDoc,
    /// One artifact, by its name.
    OneArtifact,
    /// The whole shelf: every approval that is stale or expired, not only those of
    /// the origin.
    EveryStale,
    /// The whole shelf: every name pinned with nothing behind it, not only those of
    /// the origin.
    EveryMissingName,
    /// The records named, each by its identity.
    NamedRecords,
    /// The whole shelf: every exemption that is surplus, not only those of the
    /// notice.
    EverySurplusExemption,
}

/// What carrying out a settlement writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectWrites {
    /// Nothing: it reads.
    Nothing,
    /// A declaration that one edit keeps the meaning, from the earlier hash to now;
    /// no approval.
    SameMeaning,
    /// A declaration that an artifact moved; no approval.
    Moved,
    /// Approvals, each with a reason.
    Approvals,
    /// A withdrawal of records, one revocation with a reason; none when there is
    /// nothing to withdraw.
    Withdrawal,
    /// An exemption, with a reason.
    Exemption,
}

/// What carrying out a settlement does to an expiry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectExpiry {
    /// Nothing: an expiry stays as it was.
    Untouched,
    /// The approval is given a new expiry.
    Given,
    /// The approval made has no expiry unless `--until` is given, so a document
    /// whose approval had an expiry loses it.
    Dropped,
}

impl Settlement {
    /// What carrying it out does: the table of the module page, and the one place it
    /// is decided.
    pub fn effect(&self) -> Effect {
        let (scope, writes, expiry) = match self {
            Self::ReadDiff(_) => (
                EffectScope::OneDoc,
                EffectWrites::Nothing,
                EffectExpiry::Untouched,
            ),
            Self::DeclareSame(SameSubject::Doc(_)) => (
                EffectScope::OneDoc,
                EffectWrites::SameMeaning,
                EffectExpiry::Untouched,
            ),
            Self::DeclareSame(SameSubject::Artifact(_)) => (
                EffectScope::OneArtifact,
                EffectWrites::SameMeaning,
                EffectExpiry::Untouched,
            ),
            Self::FindMoves => (
                EffectScope::EveryMissingName,
                EffectWrites::Nothing,
                EffectExpiry::Untouched,
            ),
            Self::DeclareMoved(_) => (
                EffectScope::OneArtifact,
                EffectWrites::Moved,
                EffectExpiry::Untouched,
            ),
            Self::Approve(Approval::Pending(_)) => (
                EffectScope::OneDoc,
                EffectWrites::Approvals,
                EffectExpiry::Untouched,
            ),
            Self::Approve(Approval::AsAnother(_)) => (
                EffectScope::OneDoc,
                EffectWrites::Approvals,
                EffectExpiry::Dropped,
            ),
            Self::Approve(Approval::Until(_)) => (
                EffectScope::OneDoc,
                EffectWrites::Approvals,
                EffectExpiry::Given,
            ),
            Self::ApproveStale => (
                EffectScope::EveryStale,
                EffectWrites::Approvals,
                EffectExpiry::Dropped,
            ),
            Self::Withdraw(_) => (
                EffectScope::NamedRecords,
                EffectWrites::Withdrawal,
                EffectExpiry::Untouched,
            ),
            Self::WithdrawSurplus => (
                EffectScope::EverySurplusExemption,
                EffectWrites::Withdrawal,
                EffectExpiry::Untouched,
            ),
            Self::Exempt(target) => (
                match target.of().subject() {
                    ExemptSubject::Doc(_) => EffectScope::OneDoc,
                    ExemptSubject::Artifact(_) => EffectScope::OneArtifact,
                },
                EffectWrites::Exemption,
                EffectExpiry::Untouched,
            ),
        };
        Effect {
            scope,
            writes,
            expiry,
        }
    }
}

/// What a declaration that an edit keeps the meaning is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SameSubject {
    /// A document.
    Doc(DocId),
    /// An artifact.
    Artifact(ArtifactKey),
}

/// The origins, with the documents their settlements approve by naming them, each in
/// a run of one: what is to be foreseen of them ([`Foreseen::of`]) before they are
/// settled ([`settle_all`]).
pub fn origins_asked(groups: Vec<OriginGroup>) -> OriginsAsked {
    let named = groups
        .iter()
        .flat_map(candidates)
        .filter_map(|settlement| by_name(&settlement).map(|approval| approval.doc()))
        .collect();
    OriginsAsked::new(groups, named)
}

/// What can settle each origin `foreseen` was asked about, in the order a person
/// would try it, and the approvals the frame refuses, with what was foreseen of it.
/// The one way to settle origins: the origins settled are those foreseen; what is
/// offered of a document it was not asked about is [`Foreseen`]'s.
pub fn settle_all(foreseen: Foreseen) -> Vec<(OriginGroup, Settled)> {
    let settled: Vec<Settled> = foreseen
        .groups()
        .iter()
        .map(|group| settlements(group, &foreseen))
        .collect();
    foreseen.into_groups().into_iter().zip(settled).collect()
}

/// What can settle one origin, in the order a person would try it: read first,
/// then declare, then approve; each once. The approvals by name the frame refuses are
/// told apart, in that order, with why.
///
/// `foreseen` is what the approving commands would approve ([`Foreseen`]). The rule
/// is the table and the list of the module page.
pub(super) fn settlements(group: &OriginGroup, foreseen: &Foreseen) -> Settled {
    let mut found = candidates(group);
    let again_takes_one = group
        .degraded
        .iter()
        .any(|id| foreseen.again().contains(id));
    if again_takes_one && group.events().iter().any(|e| approving_again_settles(*e)) {
        found.push(Settlement::ApproveStale);
    }
    found.sort_by_key(rank);
    found.dedup();
    let mut settled = Settled {
        next: Vec::new(),
        withheld: Vec::new(),
    };
    for settlement in found {
        let Some(approval) = by_name(&settlement) else {
            settled.next.push(settlement);
            continue;
        };
        match foreseen.framed(approval.doc()) {
            Framed::Taken => settled.next.push(settlement),
            Framed::Refused(why) => settled.withheld.push(Withheld {
                approval,
                why: why.clone(),
            }),
            Framed::NotAsked => {}
        }
    }
    settled
}

/// The settlements of the events of an origin, as the second column of the table
/// gives them, before anything foreseen is read.
fn candidates(group: &OriginGroup) -> Vec<Settlement> {
    // The approval whose `diff` shows the change: one that holds a cause of an event
    // a `diff` shows, never one that is degraded only through an upstream, nor one
    // that holds only another event here (a lapse of an approval made on the edit).
    let read = group
        .held
        .iter()
        .filter(|(event, _)| shown_by_diff(*event))
        .map(|(_, holder)| *holder)
        .min();
    group
        .events()
        .iter()
        .flat_map(|event| of_event(*event, &group.origin, read))
        .collect()
}

/// The approval a settlement is, when it approves one document by naming it, in a
/// run of one; none for one that approves nothing, and for `ApproveStale`, which takes
/// what the rule of `--stale` takes.
fn by_name(settlement: &Settlement) -> Option<Approval> {
    match settlement {
        Settlement::Approve(approval) => Some(*approval),
        Settlement::ReadDiff(_)
        | Settlement::DeclareSame(_)
        | Settlement::FindMoves
        | Settlement::DeclareMoved(_)
        | Settlement::ApproveStale
        | Settlement::Withdraw(_)
        | Settlement::WithdrawSurplus
        | Settlement::Exempt(_) => None,
    }
}

/// Whether a `diff` of an approval that holds a cause of the event shows it: the
/// events whose settlements start with `ReadDiff`.
fn shown_by_diff(event: OriginEvent) -> bool {
    match event {
        OriginEvent::Edited
        | OriginEvent::Arrived
        | OriginEvent::Relinked
        | OriginEvent::Reinterpreted => true,
        OriginEvent::Gone
        | OriginEvent::Expired
        | OriginEvent::UpstreamPending
        | OriginEvent::UpstreamAwaiting
        | OriginEvent::UpstreamSuperseded
        | OriginEvent::LinkBehindMove
        | OriginEvent::UpstreamRefused
        | OriginEvent::NotValid
        | OriginEvent::Cycle => false,
    }
}

/// The settlements of one event at an origin: the second column of the table.
/// `read` is the approval whose `diff` shows it, for an event [`shown_by_diff`].
fn of_event(event: OriginEvent, origin: &Origin, read: Option<DocId>) -> Vec<Settlement> {
    match event {
        OriginEvent::Edited => {
            let mut out: Vec<Settlement> = read.map(Settlement::ReadDiff).into_iter().collect();
            out.extend(
                match origin {
                    Origin::Doc(doc) => Some(SameSubject::Doc(*doc)),
                    Origin::Artifact(artifact) => Some(SameSubject::Artifact(artifact.clone())),
                    // Neither one document nor one artifact: nothing to declare it about.
                    Origin::Declaration | Origin::Cycle(_) => None,
                }
                .map(Settlement::DeclareSame),
            );
            out
        }
        OriginEvent::Arrived | OriginEvent::Relinked | OriginEvent::Reinterpreted => {
            read.map(Settlement::ReadDiff).into_iter().collect()
        }
        OriginEvent::Gone => match origin {
            Origin::Artifact(artifact) => gone(artifact),
            Origin::Doc(_) | Origin::Declaration | Origin::Cycle(_) => Vec::new(),
        },
        OriginEvent::Expired => match origin {
            Origin::Doc(doc) => vec![Settlement::Approve(Approval::Until(*doc))],
            Origin::Artifact(_) | Origin::Declaration | Origin::Cycle(_) => Vec::new(),
        },
        OriginEvent::UpstreamPending => match origin {
            Origin::Doc(doc) => vec![Settlement::Approve(Approval::Pending(*doc))],
            Origin::Artifact(_) | Origin::Declaration | Origin::Cycle(_) => Vec::new(),
        },
        OriginEvent::UpstreamAwaiting => match origin {
            Origin::Doc(doc) => vec![Settlement::Approve(Approval::AsAnother(*doc))],
            Origin::Artifact(_) | Origin::Declaration | Origin::Cycle(_) => Vec::new(),
        },
        OriginEvent::UpstreamSuperseded
        | OriginEvent::LinkBehindMove
        | OriginEvent::UpstreamRefused
        | OriginEvent::NotValid
        | OriginEvent::Cycle => Vec::new(),
    }
}

/// The settlements of an artifact that is gone, an origin and a notice alike: look for
/// where it went, and declare that it moved. The one place the row is written.
fn gone(artifact: &ArtifactKey) -> Vec<Settlement> {
    vec![
        Settlement::FindMoves,
        Settlement::DeclareMoved(artifact.clone()),
    ]
}

/// What can settle a notice of `check`, in the order a person would try it: the rows
/// of the second table of the module page. A notice nothing can settle has none.
pub fn settle_notice(subject: &NoticeSubject) -> Vec<Settlement> {
    let withdraw = |ids: NonEmptySet<JudgementId>| Settlement::Withdraw(WithdrawTargets::new(ids));
    match subject {
        NoticeSubject::UnneededSurplus { surplus } => vec![
            withdraw(NonEmptySet::new(surplus.id(), [])),
            Settlement::WithdrawSurplus,
        ],
        NoticeSubject::UnneededHeld { id, .. } => vec![withdraw(NonEmptySet::new(*id, []))],
        NoticeSubject::Repeated { surplus } => vec![
            withdraw(NonEmptySet::new(
                surplus.first().id(),
                surplus.iter().map(Surplus::id),
            )),
            Settlement::WithdrawSurplus,
        ],
        NoticeSubject::Uncovered { of } => vec![Settlement::Exempt(ExemptTarget::new(of.clone()))],
        NoticeSubject::AbsentGone(name) => gone(name.artifact()),
        NoticeSubject::AbsentNever => Vec::new(),
    }
}

/// Whether approving again settles the event: the third column of the table.
///
/// An approval of an event that stays (an upstream not decided, a link that writes an
/// old name) is repeated by one made now, which `--stale` leaves out; one on an
/// upstream that was deprecated is refused by the frame, which `--stale` leaves out
/// with that refusal; a broken one is left out; an expired one is approved again by
/// `--stale` without its expiry, which is not what settles it.
fn approving_again_settles(event: OriginEvent) -> bool {
    match event {
        OriginEvent::Edited
        | OriginEvent::Arrived
        | OriginEvent::Relinked
        | OriginEvent::Reinterpreted => true,
        OriginEvent::Gone
        | OriginEvent::Expired
        | OriginEvent::UpstreamPending
        | OriginEvent::UpstreamAwaiting
        | OriginEvent::UpstreamSuperseded
        | OriginEvent::LinkBehindMove
        | OriginEvent::UpstreamRefused
        | OriginEvent::NotValid
        | OriginEvent::Cycle => false,
    }
}

/// Where a settlement stands in the list: read, then declare, then approve.
fn rank(settlement: &Settlement) -> u8 {
    match settlement {
        Settlement::ReadDiff(_) => 0,
        Settlement::DeclareSame(_) => 1,
        Settlement::FindMoves => 2,
        Settlement::DeclareMoved(_) => 3,
        Settlement::Approve(Approval::Pending(_)) => 4,
        Settlement::Approve(Approval::AsAnother(_)) => 5,
        Settlement::Approve(Approval::Until(_)) => 6,
        Settlement::ApproveStale => 7,
        Settlement::Withdraw(_) => 8,
        Settlement::WithdrawSurplus => 9,
        Settlement::Exempt(_) => 10,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use crate::domain::nonempty::{NonEmptySet, NonEmptyVec};
    use crate::domain::shelf::artifact::Untold;
    use crate::domain::shelf::build::{DocFailure, FailureTag};
    use crate::domain::shelf::exemption::Unneeded;
    use crate::domain::shelf::fixtures_tests::{
        approve, deny, docid, file_artifact, fr, jid, ledger, shelf,
    };
    use crate::domain::shelf::graph::{CycleId, CycleSource};
    use crate::domain::shelf::ledger::frame_approve;
    use crate::domain::shelf::schema::{BookName, EntryName};

    use super::*;

    /// Every event, written out so that a new one fails to compile here until the
    /// tests say what they expect of it.
    fn every_event() -> [OriginEvent; 13] {
        let all = [
            OriginEvent::Reinterpreted,
            OriginEvent::Edited,
            OriginEvent::Arrived,
            OriginEvent::Gone,
            OriginEvent::Expired,
            OriginEvent::Relinked,
            OriginEvent::LinkBehindMove,
            OriginEvent::UpstreamPending,
            OriginEvent::UpstreamAwaiting,
            OriginEvent::UpstreamSuperseded,
            OriginEvent::UpstreamRefused,
            OriginEvent::NotValid,
            OriginEvent::Cycle,
        ];
        for event in all {
            match event {
                OriginEvent::Edited
                | OriginEvent::Arrived
                | OriginEvent::Gone
                | OriginEvent::Expired
                | OriginEvent::Relinked
                | OriginEvent::LinkBehindMove
                | OriginEvent::UpstreamPending
                | OriginEvent::UpstreamAwaiting
                | OriginEvent::UpstreamSuperseded
                | OriginEvent::UpstreamRefused
                | OriginEvent::NotValid
                | OriginEvent::Cycle
                | OriginEvent::Reinterpreted => {}
            }
        }
        all
    }

    /// An origin where each of `holders` holds a cause of each of `events`.
    fn group(
        origin: Origin,
        degraded: &[u128],
        holders: &[u128],
        events: &[OriginEvent],
    ) -> OriginGroup {
        let mut pairs = events
            .iter()
            .flat_map(|event| holders.iter().map(|n| (*event, docid(*n))));
        OriginGroup {
            origin,
            degraded: degraded.iter().map(|n| docid(*n)).collect(),
            held: NonEmptySet::new(pairs.next().unwrap(), pairs),
        }
    }

    /// What is foreseen: the approvals `--stale` would make again, and what the frame
    /// says of an approval of each document asked about.
    fn foreseen(again: &[u128], framed: &[(u128, Result<(), FrameRefusal>)]) -> Foreseen {
        Foreseen::of_parts(
            again.iter().map(|n| docid(*n)).collect::<BTreeSet<_>>(),
            framed
                .iter()
                .map(|(n, said)| (docid(*n), said.clone()))
                .collect::<BTreeMap<_, _>>(),
        )
    }

    /// A refusal of the frame, as any refusal reads here.
    fn refusal() -> FrameRefusal {
        FrameRefusal::NotValid(DocFailure::Gone)
    }

    /// The refusal of an approval of FR-2 that stands on FR-1, which was denied.
    fn upstream_not_standing() -> FrameRefusal {
        let shelf = shelf(vec![fr(1, &[]), fr(2, &["FR-1"])]);
        let ledger = ledger(vec![deny(&shelf, 1, 1001, 10)]);
        let refusal = frame_approve(&shelf, &ledger, docid(2)).expect_err("FR-1 is denied");
        assert!(matches!(refusal, FrameRefusal::UpstreamNotStanding { .. }));
        refusal
    }

    /// The refusal of an approval of FR-2 that would close a cycle among the frames of
    /// approvals: FR-1 stood on FR-2 and both were approved, and then the links turned
    /// round.
    fn in_cycle() -> FrameRefusal {
        let before = shelf(vec![fr(1, &["FR-2"]), fr(2, &[])]);
        let first = approve(&before, &ledger(vec![]), 2, 1002, 10, None);
        let second = approve(&before, &ledger(vec![first.clone()]), 1, 1001, 10, None);
        let after = shelf(vec![fr(1, &[]), fr(2, &["FR-1"])]);
        let refusal = frame_approve(&after, &ledger(vec![first, second]), docid(2))
            .expect_err("a cycle of frames");
        assert!(matches!(refusal, FrameRefusal::InCycle(_)));
        refusal
    }

    /// The refusal of an approval that stands on an artifact nobody can tell about now.
    fn artifact_unknown() -> FrameRefusal {
        FrameRefusal::ArtifactUnknown {
            link: EntryName::new("tests").expect("a link name"),
            artifact: file_artifact("tests/a.rs"),
            why: Untold::NoAnswer,
        }
    }

    /// A [`Settled`] with nothing in it.
    fn nothing() -> Settled {
        Settled {
            next: Vec::new(),
            withheld: Vec::new(),
        }
    }

    /// The settlements of an origin that is document 1, held by 1, with `--stale`
    /// taking it and the frame taking an approval of it.
    fn of_doc(events: &[OriginEvent]) -> Vec<Settlement> {
        settlements(
            &group(Origin::Doc(docid(1)), &[1], &[1], events),
            &foreseen(&[1], &[(1, Ok(()))]),
        )
        .next
    }

    fn of_file(events: &[OriginEvent]) -> Vec<Settlement> {
        settlements(
            &group(
                Origin::Artifact(file_artifact("tests/a.rs")),
                &[2],
                &[2],
                events,
            ),
            &foreseen(&[2], &[]),
        )
        .next
    }

    #[test]
    fn an_edited_document_is_read_declared_and_approved_again_in_that_order() {
        assert_eq!(
            of_doc(&[OriginEvent::Edited]),
            vec![
                Settlement::ReadDiff(docid(1)),
                Settlement::DeclareSame(SameSubject::Doc(docid(1))),
                Settlement::ApproveStale,
            ]
        );
    }

    #[test]
    fn an_edited_artifact_is_declared_about_by_its_name() {
        assert_eq!(
            of_file(&[OriginEvent::Edited]),
            vec![
                Settlement::ReadDiff(docid(2)),
                Settlement::DeclareSame(SameSubject::Artifact(file_artifact("tests/a.rs"))),
                Settlement::ApproveStale,
            ]
        );
    }

    #[test]
    fn an_artifact_that_arrived_or_a_link_that_changed_is_read_and_approved_again() {
        for event in [
            OriginEvent::Arrived,
            OriginEvent::Relinked,
            OriginEvent::Reinterpreted,
        ] {
            assert_eq!(
                of_file(&[event]),
                vec![Settlement::ReadDiff(docid(2)), Settlement::ApproveStale],
                "{event:?}"
            );
        }
    }

    #[test]
    fn a_gone_artifact_is_looked_for_and_declared_moved_and_never_approved_again() {
        assert_eq!(
            of_file(&[OriginEvent::Gone]),
            vec![
                Settlement::FindMoves,
                Settlement::DeclareMoved(file_artifact("tests/a.rs")),
            ]
        );
    }

    #[test]
    fn a_lapsed_approval_is_approved_again_with_a_new_expiry_and_not_by_stale() {
        assert_eq!(
            of_doc(&[OriginEvent::Expired]),
            vec![Settlement::Approve(Approval::Until(docid(1)))]
        );
    }

    #[test]
    fn a_pending_upstream_is_approved_and_approving_again_would_change_nothing() {
        assert_eq!(
            of_doc(&[OriginEvent::UpstreamPending]),
            vec![Settlement::Approve(Approval::Pending(docid(1)))]
        );
    }

    #[test]
    fn an_upstream_that_awaits_is_approved_by_another_name_and_not_by_stale() {
        assert_eq!(
            of_doc(&[OriginEvent::UpstreamAwaiting]),
            vec![Settlement::Approve(Approval::AsAnother(docid(1)))]
        );
    }

    #[test]
    fn what_has_no_command_has_no_settlement() {
        for event in [
            OriginEvent::UpstreamSuperseded,
            OriginEvent::LinkBehindMove,
            OriginEvent::UpstreamRefused,
            OriginEvent::NotValid,
        ] {
            assert_eq!(of_doc(&[event]), Vec::new(), "{event:?}");
        }
        let cycle = group(
            Origin::Cycle(CycleId {
                source: CycleSource::Frames,
                min: docid(1),
            }),
            &[1, 2],
            &[1],
            &[OriginEvent::Cycle],
        );
        assert_eq!(settlements(&cycle, &foreseen(&[1, 2], &[])), nothing());
    }

    #[test]
    fn approving_again_is_listed_only_for_the_events_it_settles() {
        for event in every_event() {
            let listed = of_doc(&[event]).contains(&Settlement::ApproveStale);
            assert_eq!(
                listed,
                matches!(
                    event,
                    OriginEvent::Edited
                        | OriginEvent::Arrived
                        | OriginEvent::Relinked
                        | OriginEvent::Reinterpreted
                ),
                "{event:?}"
            );
        }
        // Whatever stands next to it: an upstream not decided, a link behind a move,
        // a gone artifact have no `ApproveStale`, with the shelf taking them.
        for event in [
            OriginEvent::UpstreamPending,
            OriginEvent::UpstreamAwaiting,
            OriginEvent::UpstreamSuperseded,
            OriginEvent::LinkBehindMove,
        ] {
            assert!(!of_doc(&[event]).contains(&Settlement::ApproveStale));
        }
        assert!(!of_file(&[OriginEvent::Gone]).contains(&Settlement::ApproveStale));
    }

    #[test]
    fn an_expiry_beside_an_edit_lists_both_and_the_second_drops_the_expiry() {
        assert_eq!(
            of_doc(&[OriginEvent::Edited, OriginEvent::Expired]),
            vec![
                Settlement::ReadDiff(docid(1)),
                Settlement::DeclareSame(SameSubject::Doc(docid(1))),
                Settlement::Approve(Approval::Until(docid(1))),
                Settlement::ApproveStale,
            ]
        );
    }

    #[test]
    fn an_origin_none_of_whose_approvals_the_shelf_takes_has_no_approve_stale() {
        // Broken by another origin: the shelf leaves these out of `--stale`.
        let edited = group(Origin::Doc(docid(1)), &[2, 3], &[2], &[OriginEvent::Edited]);
        assert_eq!(
            settlements(&edited, &foreseen(&[], &[])).next,
            vec![
                Settlement::ReadDiff(docid(2)),
                Settlement::DeclareSame(SameSubject::Doc(docid(1))),
            ]
        );
        // One of them is taken: `--stale` approves it again.
        assert_eq!(
            settlements(&edited, &foreseen(&[3], &[])).next.last(),
            Some(&Settlement::ApproveStale)
        );
        // An approval the shelf takes that is not under the origin does not count.
        assert!(
            !settlements(&edited, &foreseen(&[9], &[]))
                .next
                .contains(&Settlement::ApproveStale)
        );
    }

    #[test]
    fn the_declaration_is_read_and_approved_again_and_nothing_is_declared_about_it() {
        let declaration = group(Origin::Declaration, &[2], &[2], &[OriginEvent::Relinked]);
        assert_eq!(
            settlements(&declaration, &foreseen(&[2], &[])).next,
            vec![Settlement::ReadDiff(docid(2)), Settlement::ApproveStale]
        );
        // Even an edit there is nothing to declare the meaning of.
        let edited = group(Origin::Declaration, &[2], &[2], &[OriginEvent::Edited]);
        assert!(
            settlements(&edited, &foreseen(&[2], &[]))
                .next
                .iter()
                .all(|s| !matches!(s, Settlement::DeclareSame(_)))
        );
    }

    #[test]
    fn the_diff_is_of_the_smallest_approval_that_holds_the_cause_and_not_one_below_it() {
        // 1, 3 and 5 are degraded by an edit of 7; 3 and 5 hold it, and 1 only sees it
        // through 3, so its diff shows nothing.
        let edited = group(
            Origin::Doc(docid(7)),
            &[1, 3, 5],
            &[5, 3],
            &[OriginEvent::Edited],
        );
        assert_eq!(
            settlements(&edited, &foreseen(&[1, 3, 5], &[]))
                .next
                .first(),
            Some(&Settlement::ReadDiff(docid(3)))
        );
    }

    #[test]
    fn the_diff_is_of_an_approval_that_holds_the_edit_and_not_of_one_that_only_lapsed() {
        // Document 1 was approved again on its edited text, and that approval lapsed:
        // it holds the lapse. 2 still pins the text before the edit: it holds the
        // edit, and its diff is the one that shows it.
        let mixed = OriginGroup {
            origin: Origin::Doc(docid(1)),
            degraded: [docid(1), docid(2)].into(),
            held: NonEmptySet::new(
                (OriginEvent::Expired, docid(1)),
                [(OriginEvent::Edited, docid(2))],
            ),
        };
        assert_eq!(
            settlements(&mixed, &foreseen(&[1, 2], &[(1, Ok(()))])).next,
            vec![
                Settlement::ReadDiff(docid(2)),
                Settlement::DeclareSame(SameSubject::Doc(docid(1))),
                Settlement::Approve(Approval::Until(docid(1))),
                Settlement::ApproveStale,
            ]
        );
    }

    #[test]
    fn many_events_and_approvals_list_a_settlement_once() {
        let many = group(
            Origin::Artifact(file_artifact("tests/a.rs")),
            &[2, 3, 4],
            &[2, 3],
            &[
                OriginEvent::Edited,
                OriginEvent::Arrived,
                OriginEvent::Relinked,
            ],
        );
        assert_eq!(
            settlements(&many, &foreseen(&[2, 3, 4], &[])).next,
            vec![
                Settlement::ReadDiff(docid(2)),
                Settlement::DeclareSame(SameSubject::Artifact(file_artifact("tests/a.rs"))),
                Settlement::ApproveStale,
            ]
        );
    }

    #[test]
    fn an_approval_by_name_the_frame_refuses_is_not_listed_and_is_withheld_with_why() {
        // Beside an edit, so that what is not an approval by name is seen to stay, in
        // the order it has without the approval, and the approval is told apart.
        for (event, approval) in [
            (OriginEvent::Expired, Approval::Until(docid(1))),
            (OriginEvent::UpstreamPending, Approval::Pending(docid(1))),
            (OriginEvent::UpstreamAwaiting, Approval::AsAnother(docid(1))),
        ] {
            let origin = group(
                Origin::Doc(docid(1)),
                &[1],
                &[1],
                &[OriginEvent::Edited, event],
            );
            assert_eq!(
                settlements(&origin, &foreseen(&[1], &[(1, Err(refusal()))])),
                Settled {
                    next: vec![
                        Settlement::ReadDiff(docid(1)),
                        Settlement::DeclareSame(SameSubject::Doc(docid(1))),
                        Settlement::ApproveStale,
                    ],
                    withheld: vec![Withheld {
                        approval,
                        why: refusal()
                    }],
                },
                "{event:?}"
            );
        }
    }

    #[test]
    fn a_pending_upstream_the_frame_refuses_is_withheld_whatever_the_refusal() {
        for why in [upstream_not_standing(), in_cycle(), artifact_unknown()] {
            let upstream = group(
                Origin::Doc(docid(2)),
                &[1],
                &[1],
                &[OriginEvent::UpstreamPending],
            );
            assert_eq!(
                settlements(&upstream, &foreseen(&[1], &[(2, Err(why.clone()))])),
                Settled {
                    next: Vec::new(),
                    withheld: vec![Withheld {
                        approval: Approval::Pending(docid(2)),
                        why: why.clone()
                    }],
                },
                "{why}"
            );
        }
    }

    #[test]
    fn an_approval_the_frame_takes_is_listed_and_nothing_is_withheld() {
        let upstream = group(
            Origin::Doc(docid(2)),
            &[1],
            &[1],
            &[OriginEvent::UpstreamPending],
        );
        assert_eq!(
            settlements(&upstream, &foreseen(&[1], &[(2, Ok(()))])),
            Settled {
                next: vec![Settlement::Approve(Approval::Pending(docid(2)))],
                withheld: Vec::new(),
            }
        );
    }

    #[test]
    fn two_approvals_of_one_document_the_frame_refuses_are_two_withheld_in_the_order_of_the_list() {
        let origin = group(
            Origin::Doc(docid(1)),
            &[1],
            &[1],
            &[OriginEvent::Expired, OriginEvent::UpstreamAwaiting],
        );
        assert_eq!(
            settlements(&origin, &foreseen(&[1], &[(1, Err(refusal()))])),
            Settled {
                next: Vec::new(),
                withheld: vec![
                    Withheld {
                        approval: Approval::AsAnother(docid(1)),
                        why: refusal()
                    },
                    Withheld {
                        approval: Approval::Until(docid(1)),
                        why: refusal()
                    },
                ],
            }
        );
    }

    #[test]
    fn by_name_is_the_approval_of_each_kind_and_none_of_the_other_settlements() {
        for approval in [
            Approval::Pending(docid(1)),
            Approval::AsAnother(docid(1)),
            Approval::Until(docid(1)),
        ] {
            assert_eq!(by_name(&Settlement::Approve(approval)), Some(approval));
            assert_eq!(approval.doc(), docid(1));
        }
        for other in [
            Settlement::ReadDiff(docid(1)),
            Settlement::DeclareSame(SameSubject::Doc(docid(1))),
            Settlement::FindMoves,
            Settlement::DeclareMoved(file_artifact("tests/a.rs")),
            Settlement::ApproveStale,
            withdraw(&[2001]),
            Settlement::WithdrawSurplus,
            Settlement::Exempt(ExemptTarget::new(grounds_of_doc())),
        ] {
            assert_eq!(by_name(&other), None, "{other:?}");
        }
    }

    #[test]
    fn each_settlement_has_the_effect_of_the_table() {
        use EffectExpiry::{Dropped, Given, Untouched};
        use EffectScope::{
            EveryMissingName, EveryStale, EverySurplusExemption, NamedRecords, OneArtifact, OneDoc,
        };
        use EffectWrites::{Approvals, Exemption, Moved, Nothing, SameMeaning, Withdrawal};
        let effect = |scope, writes, expiry| Effect {
            scope,
            writes,
            expiry,
        };
        let artifact = file_artifact("tests/a.rs");
        let book = BookName::new("spec").unwrap();
        let link = EntryName::new("grounds").unwrap();
        for (settlement, expected) in [
            (
                Settlement::ReadDiff(docid(1)),
                effect(OneDoc, Nothing, Untouched),
            ),
            (
                Settlement::DeclareSame(SameSubject::Doc(docid(1))),
                effect(OneDoc, SameMeaning, Untouched),
            ),
            (
                Settlement::DeclareSame(SameSubject::Artifact(artifact.clone())),
                effect(OneArtifact, SameMeaning, Untouched),
            ),
            (
                Settlement::FindMoves,
                effect(EveryMissingName, Nothing, Untouched),
            ),
            (
                Settlement::DeclareMoved(artifact),
                effect(OneArtifact, Moved, Untouched),
            ),
            (
                Settlement::Approve(Approval::Pending(docid(1))),
                effect(OneDoc, Approvals, Untouched),
            ),
            (
                Settlement::Approve(Approval::AsAnother(docid(1))),
                effect(OneDoc, Approvals, Dropped),
            ),
            (
                Settlement::Approve(Approval::Until(docid(1))),
                effect(OneDoc, Approvals, Given),
            ),
            (
                Settlement::ApproveStale,
                effect(EveryStale, Approvals, Dropped),
            ),
            (
                withdraw(&[2001, 2002]),
                effect(NamedRecords, Withdrawal, Untouched),
            ),
            (
                Settlement::WithdrawSurplus,
                effect(EverySurplusExemption, Withdrawal, Untouched),
            ),
            (
                Settlement::Exempt(ExemptTarget::new(ExemptOf::new(
                    docid(1),
                    book.clone(),
                    link.clone(),
                ))),
                effect(OneDoc, Exemption, Untouched),
            ),
            (
                Settlement::Exempt(ExemptTarget::new(ExemptOf::of_artifact(
                    file_artifact("tests/a.rs"),
                    book,
                    link,
                ))),
                effect(OneArtifact, Exemption, Untouched),
            ),
        ] {
            assert_eq!(settlement.effect(), expected, "{settlement:?}");
        }
    }

    /// A `Withdraw` of the records `ids`.
    fn withdraw(ids: &[u128]) -> Settlement {
        Settlement::Withdraw(WithdrawTargets::new(NonEmptySet::new(
            jid(ids[0]),
            ids.iter().map(|n| jid(*n)),
        )))
    }

    /// The exemption of document 1 from `spec.grounds`.
    fn grounds_of_doc() -> ExemptOf {
        ExemptOf::new(
            docid(1),
            BookName::new("spec").unwrap(),
            EntryName::new("grounds").unwrap(),
        )
    }

    fn surplus_unneeded(id: u128) -> Surplus {
        Surplus::Unneeded {
            id: jid(id),
            why: Unneeded::Reached {
                by: NonEmptyVec::new(docid(2), Vec::new()),
            },
        }
    }

    #[test]
    fn an_exemption_not_needed_that_is_surplus_is_withdrawn_by_name_or_with_all_the_surplus() {
        let subject = NoticeSubject::UnneededSurplus {
            surplus: surplus_unneeded(2001),
        };
        assert_eq!(
            settle_notice(&subject),
            vec![withdraw(&[2001]), Settlement::WithdrawSurplus]
        );
        // A surplus that is a repeat is of the same row.
        let repeats = NoticeSubject::UnneededSurplus {
            surplus: Surplus::Repeats {
                id: jid(2002),
                kept: jid(2001),
            },
        };
        assert_eq!(
            settle_notice(&repeats),
            vec![withdraw(&[2002]), Settlement::WithdrawSurplus]
        );
    }

    #[test]
    fn an_exemption_not_needed_that_a_person_is_to_look_at_is_withdrawn_by_name_alone() {
        let held = NoticeSubject::UnneededHeld {
            id: jid(2001),
            why: Unneeded::NotValid(FailureTag::Gone),
        };
        assert_eq!(settle_notice(&held), vec![withdraw(&[2001])]);
    }

    #[test]
    fn exemptions_repeated_are_withdrawn_but_the_one_that_stays_or_with_all_the_surplus() {
        let repeated = NoticeSubject::Repeated {
            surplus: NonEmptyVec::new(
                Surplus::Repeats {
                    id: jid(2002),
                    kept: jid(2001),
                },
                vec![Surplus::Repeats {
                    id: jid(2003),
                    kept: jid(2001),
                }],
            ),
        };
        assert_eq!(
            settle_notice(&repeated),
            vec![withdraw(&[2002, 2003]), Settlement::WithdrawSurplus]
        );
        // When the one that stays is surplus too, every one is named.
        let all = NoticeSubject::Repeated {
            surplus: NonEmptyVec::new(
                surplus_unneeded(2001),
                vec![Surplus::Repeats {
                    id: jid(2002),
                    kept: jid(2001),
                }],
            ),
        };
        assert_eq!(
            settle_notice(&all),
            vec![withdraw(&[2001, 2002]), Settlement::WithdrawSurplus]
        );
    }

    #[test]
    fn a_gap_is_exempted_from_its_link_whatever_its_strength() {
        let doc = NoticeSubject::Uncovered {
            of: grounds_of_doc(),
        };
        assert_eq!(
            settle_notice(&doc),
            vec![Settlement::Exempt(ExemptTarget::new(grounds_of_doc()))]
        );
        let of_artifact = ExemptOf::of_artifact(
            file_artifact("tests/a.rs"),
            BookName::new("spec").unwrap(),
            EntryName::new("tests").unwrap(),
        );
        assert_eq!(
            settle_notice(&NoticeSubject::Uncovered {
                of: of_artifact.clone()
            }),
            vec![Settlement::Exempt(ExemptTarget::new(of_artifact))]
        );
    }

    #[test]
    fn a_name_with_nothing_there_that_no_approval_pinned_has_nothing_to_settle_it() {
        assert_eq!(settle_notice(&NoticeSubject::AbsentNever), Vec::new());
    }

    #[test]
    fn what_a_gone_name_is_settled_by_is_what_a_gone_origin_is_settled_by() {
        let artifact = file_artifact("tests/a.rs");
        assert_eq!(
            gone(&artifact),
            of_file(&[OriginEvent::Gone]),
            "a notice and an origin say one row"
        );
        assert_eq!(
            gone(&artifact),
            vec![
                Settlement::FindMoves,
                Settlement::DeclareMoved(artifact.clone())
            ]
        );
    }

    #[test]
    fn origins_asked_names_the_documents_the_settlements_approve_by_name() {
        let groups = vec![
            group(Origin::Doc(docid(1)), &[1], &[1], &[OriginEvent::Expired]),
            group(
                Origin::Doc(docid(2)),
                &[4],
                &[4],
                &[OriginEvent::UpstreamPending],
            ),
            group(Origin::Doc(docid(3)), &[3], &[3], &[OriginEvent::Edited]),
            group(
                Origin::Artifact(file_artifact("tests/a.rs")),
                &[5],
                &[5],
                &[OriginEvent::Gone],
            ),
        ];
        assert_eq!(
            origins_asked(groups.clone()),
            OriginsAsked::new(groups, [docid(1), docid(2)].into())
        );
    }

    #[test]
    fn a_document_not_asked_about_is_neither_listed_nor_withheld() {
        let expired = group(Origin::Doc(docid(1)), &[1], &[1], &[OriginEvent::Expired]);
        assert_eq!(settlements(&expired, &foreseen(&[1], &[])), nothing());
    }
}
