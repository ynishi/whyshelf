//! Whether what was decided still holds: derived, never stored.
//!
//! [`assess`] is the one entry. It reads the shelf (what the documents are now) and
//! the ledger (what people decided) and returns an [`Assessment`] of every document.
//! Nothing it computes is written down: ask again and it is derived again, which is
//! why two worktrees that decided differently cannot leave a stale answer behind.
//!
//! # What it separates
//!
//! The ledger's [`DeclaredStatus`] says what people decided. A [`Standing`] says
//! where the document is now: only an approval has a [`Freshness`], and an approval
//! that no longer holds is [`Degraded`](Freshness::Degraded) with the [`Cause`]s that
//! say why, each a single fact. How strong a cause is is
//! [`Cause::severity`]'s table, and the level of a [`Degradation`] is the strongest
//! of its causes, computed from them ([`Degradation::level`]); no other place assigns
//! either, and [`Freshness::from_causes`] is the only maker of a degradation.
//!
//! # The graph it travels
//!
//! Staleness travels along the *frames* of approvals (what each approval pinned), in
//! the order of the ledger's graph of frames, upstream first. It does not travel along the
//! links the shelf holds now: an approval stands on what it saw, and a link rewritten
//! since is told by [`Cause::LinksChanged`], not followed.
//!
//! ```text
//!            frame edges (what each approval pinned)
//!
//!      A ◄──── B ◄──── C            A changed:   B is UpstreamChanged (Stale)
//!      │       │       │                          C is Via B         (Stale)
//!      │       └───────┘ D          roots_of(C):  [C, B] UpstreamChanged
//!      └──────────────► D
//!
//!      cycle of frames:  X ◄──► Y   X and Y are InCycle (Broken), and no Via
//!                                   passes between them
//! ```
//!
//! # Which causes a document has
//!
//! Only an approved document has any. If its own file is gone, invalid, or cannot be
//! told about, the cause is that alone (and an expiry) and the frame is not looked
//! at: the document cannot be trusted to have one. If it is valid, the rules are, in
//! the order the causes are listed:
//!
//! - its own hash differs from the approved one;
//! - for each pinned upstream, the edge rules: an upstream that is gone, invalid or
//!   unknowable is that fact alone; otherwise every rule that applies is kept (the
//!   upstream's hash changed, its declared status is not an approval, its approval
//!   awaits other names, its own freshness is stale or broken), so a hash change and
//!   a broken upstream are both reported;
//! - for each `Depends` link name, the set of what it names now against what the
//!   frame pinned ([`Cause::LinksChanged`]), leaving out what an edge rule already
//!   said about the same upstream (matched by key, not by count);
//! - for each pinned artifact still written under its link: when its adapter cannot
//!   tell about it now, nothing (it is a [`Notice::ArtifactUnknown`], and the
//!   freshness is unchanged); when it is there then and now and the link declares
//!   another [`Comparison`] than the one the pin was made with,
//!   [`Cause::ArtifactComparisonChanged`] and no comparison of hashes; otherwise rule
//!   A3: an artifact whose hash differs is [`Cause::ArtifactChanged`], one that went
//!   is [`Cause::ArtifactGone`], one that came where there was none is
//!   [`Cause::ArtifactArrived`], and nothing then and nothing now is nothing; a link
//!   that writes a name a pin was moved away from is [`Cause::ArtifactMoved`]; for
//!   each `Depends` link to artifacts, the names it writes now against those pinned,
//!   leaving out what a move accounts for ([`Cause::ArtifactLinksChanged`]);
//! - a cycle the document is in, among links or among frames;
//! - an expiry: `now >= expires`.
//!
//! What each pin comes to now is read once, by the kind of its content (a document,
//! the approved one or an upstream alike, and an artifact), of the approval that
//! stands (`StandingApproval::compared`, by the rules of [`drift`](super::drift));
//! the rules above are the words each role tells it in.
//!
//! A hash that differs is a change unless people declared the edit keeps the
//! meaning ([`SameMeaning`]): when the ledger joins the pinned hash to the hash now
//! ([`Ledger::doc_same_meaning`], and for an artifact the ledger's own reading of a
//! pin, which takes the declarations of every name of the way of the pin as it is
//! read now), the
//! `SelfChanged`, `UpstreamChanged` or `ArtifactChanged` is not a cause, and a
//! [`Notice`] names the declarations instead. The same three comparisons decide
//! both, so an edit is either a cause or a notice, never both.
//!
//! [`SameMeaning`]: super::ledger::SameMeaning
//!
//! A pinned artifact is read by the name it is read as ([`ReadPin::read_as`]): when
//! people declared it moved after it was pinned ([`Moved`]), the new name, with the
//! hash and state it pinned, so an unchanged move is no cause, a move with an edit is
//! an `ArtifactChanged` at the new name, and a link that still writes a name the move
//! left (the old name, or one a chain passed) is one fact, [`Cause::ArtifactMoved`],
//! and no `ArtifactLinksChanged`. The reading is the view's
//! ([`ApprovalView::read_pins`](super::ledger::ApprovalView::read_pins)); nothing here
//! follows a move. An artifact cause carries the [`ReadPin`]: the pin as it was
//! made, and the name it is read as.
//!
//! [`Moved`]: super::ledger::Moved
//!
//! Freshness is decided by hashes alone (rule A4): the [`ContentAddress`] a pin may
//! carry and the [`Revision`] of a record are never read here, so a project outside
//! any version control has the same freshness as one inside.
//!
//! [`ContentAddress`]: super::artifact::ContentAddress
//! [`Revision`]: super::artifact::Revision
//!
//! Every fact is said once. Notices ([`Notice`]) are what is worth knowing and does
//! not change a freshness: they come from `collect_notices`'s table, and the edits a
//! declaration kept from being causes from the comparisons above.
//!
//! # Who has read it
//!
//! Beside its freshness, an approval that stands has a [`Quorum`]: whether as many
//! different names read its content as the rule of who may decide asks for
//! ([`StandingApproval::quorum`]; one name where no rule asks for more, so it is
//! always met there), and the names that read it ([`Standing::read_by`]), from the
//! same walk ([`StandingApproval::reading`]).
//!
//! [`StandingApproval::quorum`]: super::ledger::StandingApproval::quorum
//! [`StandingApproval::reading`]: super::ledger::StandingApproval::reading
//!
//! Freshness and quorum are apart: a [`Freshness`] is fresh or
//! degraded by its causes alone, and a quorum short of its names is no cause of the
//! approval itself. What
//! is shown of both is [`Standing::kind`]'s: a fresh approval short of names is
//! [`FreshnessLevel::Awaiting`]; a degraded one keeps the level of its causes, and
//! its quorum is told beside it. Downstream, an upstream whose approval is short, at
//! any freshness, is one that does not stand as a settled approval, as a pending one
//! is: [`Cause::UpstreamDeclared`] of [`UpstreamStatus::Unseconded`].

use std::collections::{BTreeMap, BTreeSet};

use crate::domain::id::DocId;
use crate::domain::nonempty::{NonEmptySet, NonEmptyVec, TwoOrMore};

use super::artifact::{
    ArtifactHash, ArtifactKey, Comparison, InterpretationVersion, Listings, Untold,
};
use super::build::{DirFault, DocFailure, FailureTag, InvalidDoc, Shelf};
use super::cover::{Counted, Decided, counts, decided_of};
use super::coverage::{CoverAssessment, CoverTarget, ExemptionGroup, assess as assess_cover};
use super::doc::{DependsNow, Doc, DocHash, LinkState, UnresolvedLink, UnresolvedWhy};
use super::drift::{
    ArtifactChange, ArtifactDrift, ArtifactReinterpretation, DocDrift, Edit, Interpretations,
    WayOut,
};
use super::exemption::{ExemptionReading, Unneeded};
use super::graph::{Cycle, CycleId};
use super::ledger::{
    ApprovalPins, DeclaredNow, DeclaredStatus, FramePin, JudgedAt, JudgementId, Ledger,
    LedgerProblem, NotStanding, PinNow, Quorum, ReadBy, ReadPin, Reading, SubjectPins,
};
use super::schema::{
    ArtifactPropagation, BookName, CoverSeverity, EntryName, FaultSeverity, Propagation,
};

/// The documents that take the place of a deprecated one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Successors {
    /// None does.
    None,
    /// These do.
    Some(NonEmptyVec<DocId>),
}

impl Successors {
    /// The successors of `id`.
    ///
    /// The one place a successor is decided: a document that [`Shelf::replacers_of`]
    /// names, and that no decision went against ([`NotStanding`]). One that was is not
    /// counted, and the chain is not followed (a successor that is itself deprecated
    /// has none of its own counted here). It depends on declared statuses only, so no
    /// order of travel and no cycle can change it.
    pub fn of(shelf: &Shelf, ledger: &Ledger, id: DocId) -> Self {
        let candidates: Vec<DocId> = shelf
            .replacers_of(id)
            .into_iter()
            .filter(|c| counts(decided_of(ledger, *c)))
            .collect();
        match NonEmptyVec::from_vec(candidates) {
            Ok(successors) => Self::Some(successors),
            Err(_) => Self::None,
        }
    }
}

/// How strongly a cause degrades an approval: `Expired < Stale < Broken`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    /// The approval lapsed by the clock only.
    Expired,
    /// What the approval stood on has changed or is not settled: look again.
    Stale,
    /// What the approval stood on is gone, refused, or cannot be trusted.
    Broken,
}

/// The status of an upstream, when it does not stand as a settled approval.
///
/// The two groups a person can tell apart in what they do about it: no approval of it
/// stands ([`Unapproved`]), or one does and awaits other names ([`UpstreamStatus::Unseconded`]).
/// Each [`Cause::UpstreamDeclared`] of one is an event ([`Cause::located`]) and a
/// strength ([`Cause::severity`]), one for one with the variants here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpstreamStatus {
    /// No approval of it stands.
    Unapproved(Unapproved),
    /// Its approval stands with fewer different names than the rule of who may decide
    /// asks for ([`Quorum::Short`]), at any freshness, an expired one included: it
    /// awaits the approvals of other names, and what stands on it waits with it.
    Unseconded,
}

/// Why no approval of an upstream stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unapproved {
    /// No decision stands about it.
    Pending,
    /// It was deprecated, and these take its place: what stands on it is to move to
    /// them.
    Superseded {
        /// The successors.
        successors: NonEmptyVec<DocId>,
    },
    /// It was decided against with nothing in its place.
    Refused(Refused),
}

/// How an upstream was decided against with nothing in its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// It was denied.
    Denied,
    /// It was retired.
    Retired,
    /// It was deprecated, and nothing takes its place.
    Unreplaced,
}

/// The degradation of a pinned upstream's approval that passes to what stands on it:
/// that it is stale or broken. An approval that only expired passes none, so there is
/// no value of it here ([`Cause::Via`] holds one of these, never an expiry).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Carried {
    /// The upstream's approval is stale.
    Stale,
    /// The upstream's approval is broken.
    Broken,
}

impl From<Carried> for Severity {
    fn from(carried: Carried) -> Self {
        match carried {
            Carried::Stale => Severity::Stale,
            Carried::Broken => Severity::Broken,
        }
    }
}

/// What the standing of a pinned upstream is to an approval that stands on it: read
/// from the upstream alone, by [`UpstreamReading::of`], the one place it is made. What
/// the cause of the approval says of it ([`standing_cause`], with the one condition of
/// a cycle) and what holds a run back ([`held_back`](super::order::held_back)) are
/// read from it.
///
/// An approval is not [`Unapproved`], and so has no group of that kind to carry, and an
/// upstream with no approval carries no degradation: the type holds no such pair.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum UpstreamReading {
    /// No approval of it stands.
    Unapproved(Unapproved),
    /// An approval of it stands.
    Approval {
        /// Whether its quorum is short ([`Quorum::Short`]), at any freshness.
        awaiting: bool,
        /// What of its degradation passes to what stands on it, if any.
        carried: Option<Carried>,
    },
}

impl UpstreamReading {
    /// What `standing`, of an upstream, is to what stands on it.
    pub(super) fn of(standing: &Standing) -> Self {
        match standing {
            Standing::Pending => Self::Unapproved(Unapproved::Pending),
            Standing::Against(Against::Denied) => {
                Self::Unapproved(Unapproved::Refused(Refused::Denied))
            }
            Standing::Against(Against::Retired) => {
                Self::Unapproved(Unapproved::Refused(Refused::Retired))
            }
            Standing::Against(Against::Deprecated { successors }) => match successors {
                Successors::Some(successors) => Self::Unapproved(Unapproved::Superseded {
                    successors: successors.clone(),
                }),
                Successors::None => Self::Unapproved(Unapproved::Refused(Refused::Unreplaced)),
            },
            Standing::Approved {
                freshness, quorum, ..
            } => Self::Approval {
                awaiting: matches!(quorum, Quorum::Short { .. }),
                carried: match freshness {
                    Freshness::Fresh => None,
                    Freshness::Degraded(degradation) => match degradation.level() {
                        Severity::Expired => None,
                        Severity::Stale => Some(Carried::Stale),
                        Severity::Broken => Some(Carried::Broken),
                    },
                },
            },
        }
    }
}

/// One fact that makes an approval not hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cause {
    /// The document is not what was approved.
    SelfChanged {
        /// The hash that was approved.
        approved: DocHash,
        /// The hash it has now.
        now: DocHash,
    },
    /// The document itself is no valid document now: its files are invalid (with
    /// every problem of every file with its identity), no file has it, or it cannot
    /// be told whether one has.
    SelfNotValid(DocFailure),
    /// A pinned upstream is no valid document now, in the same three ways.
    UpstreamNotValid {
        /// The pin.
        pin: FramePin,
        /// Why it is not valid.
        failure: DocFailure,
    },
    /// A pinned upstream is not what was pinned.
    UpstreamChanged {
        /// The pin.
        pin: FramePin,
        /// The hash it has now.
        now: DocHash,
    },
    /// A pinned upstream is not approved.
    UpstreamDeclared {
        /// The pin.
        pin: FramePin,
        /// What stands about it.
        status: UpstreamStatus,
    },
    /// A pinned upstream is itself stale or broken.
    Via {
        /// The pin.
        pin: FramePin,
        /// What of the upstream's degradation this takes.
        carried: Carried,
    },
    /// What a `Depends` link names now is not what the approval pinned for it.
    LinksChanged {
        /// The link.
        link: EntryName,
        /// What it names now that was not pinned.
        added: Vec<DocId>,
        /// What was pinned that it no longer names (leaving out an upstream another
        /// cause already says is gone, invalid or unknown).
        removed: Vec<DocId>,
        /// Keys it writes now that cannot be followed (leaving out those of an
        /// upstream another cause already says is gone, invalid or unknown).
        unresolved: Vec<UnresolvedLink>,
    },
    /// A pinned artifact is there and is not what was pinned (rule A3).
    ArtifactChanged {
        /// The pin, with its space and its name.
        pin: ReadPin,
        /// The hash it has now.
        now: ArtifactHash,
    },
    /// A pinned artifact was there when it was pinned and is not now (rule A3).
    ArtifactGone {
        /// The pin.
        pin: ReadPin,
    },
    /// A pinned artifact was not there when it was pinned and is now: the evidence
    /// came, so look again (rule A3).
    ArtifactArrived {
        /// The pin.
        pin: ReadPin,
        /// The hash it has now.
        now: ArtifactHash,
    },
    /// The link a pinned artifact was pinned for now declares another comparison: the
    /// hash pinned and the hash now were made differently and are not compared. Look
    /// again, as for a change.
    ArtifactComparisonChanged {
        /// The pin, with the comparison it was made with.
        pin: ReadPin,
        /// The comparison the link declares now.
        now: Comparison,
    },
    /// The link a pin was made under writes a name people declared the artifact
    /// moved away from since (the name pinned, or one a chain of moves passed), and
    /// not only the name the pin is read as now: the link is to write that name.
    ArtifactMoved {
        /// The link.
        link: EntryName,
        /// The name the link writes, which the pin's way left.
        written: ArtifactKey,
        /// The pin, with the name it is read as and the moves it is read through.
        pin: ReadPin,
    },
    /// What a `Depends` link to artifacts names now is not what the approval pinned
    /// for it: names written since, and names pinned that it no longer writes. A name
    /// a pin was moved away from is not counted here ([`Cause::ArtifactMoved`]).
    ArtifactLinksChanged {
        /// The link.
        link: EntryName,
        /// Artifacts it names now that were not pinned.
        added: Vec<ArtifactKey>,
        /// Artifacts that were pinned and that it no longer names.
        removed: Vec<ArtifactKey>,
    },
    /// The document is in a cycle.
    InCycle {
        /// The cycle, which says whether it is among links or among frames.
        cycle: CycleId,
    },
    /// The approval lapsed by the clock.
    Expired {
        /// When it was to lapse.
        since: JudgedAt,
    },
    /// The document's hash differs from the one approved, which was made under an
    /// older version of whyshelf's interpretation of a document: whether its content
    /// changed too cannot be told.
    SelfReinterpreted {
        /// The version the approval's hash is read as made under.
        pinned: InterpretationVersion,
        /// This build's.
        now: InterpretationVersion,
    },
    /// A pinned upstream's hash differs from the one pinned, which was made under an
    /// older version of whyshelf's interpretation of a document.
    UpstreamReinterpreted {
        /// The pin.
        upstream: FramePin,
        /// The version the pin is read as made under.
        pinned: InterpretationVersion,
        /// This build's.
        now: InterpretationVersion,
    },
    /// A pinned artifact's hash differs from the one pinned, which was made under an
    /// older version of whyshelf's interpretation (of its space, of its comparison, or
    /// both).
    ArtifactReinterpreted {
        /// The pin.
        pin: ReadPin,
        /// Which versions changed, each from and to.
        changed: ArtifactReinterpretation,
        /// How it is taken out of stale.
        way_out: WayOut,
    },
}

/// What happened at an origin, as far as it decides what can settle it.
///
/// Why: an [`Origin`] says where and not what, and what can settle a document that
/// was edited is not what can settle an artifact that is gone. A value per kind of
/// cause would be too fine to settle by (an edit of a document and of an artifact
/// are settled alike), and the three ways a pinned upstream can be declared (not
/// decided, replaced, refused) differ in what a person can do, so the events group
/// the [`Cause`]s that are settled alike. The one place a cause becomes an event is
/// [`Cause::located`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OriginEvent {
    /// A document or an artifact is not what was pinned: [`Cause::SelfChanged`],
    /// [`Cause::UpstreamChanged`], [`Cause::ArtifactChanged`].
    Edited,
    /// An artifact pinned as not there is there now: [`Cause::ArtifactArrived`].
    Arrived,
    /// An artifact pinned as there is not there now: [`Cause::ArtifactGone`].
    Gone,
    /// An approval lapsed: [`Cause::Expired`].
    Expired,
    /// What a link names, or how it compares, is not what was pinned:
    /// [`Cause::LinksChanged`], [`Cause::ArtifactLinksChanged`],
    /// [`Cause::ArtifactComparisonChanged`].
    Relinked,
    /// A link writes a name the artifact was declared moved away from:
    /// [`Cause::ArtifactMoved`].
    LinkBehindMove,
    /// A pinned upstream has no decision: [`Cause::UpstreamDeclared`] of
    /// [`Unapproved::Pending`].
    UpstreamPending,
    /// A pinned upstream's approval awaits the approvals of other names:
    /// [`Cause::UpstreamDeclared`] of [`UpstreamStatus::Unseconded`]. Only a name
    /// that has not approved it settles it: the same name again would repeat its
    /// reading.
    UpstreamAwaiting,
    /// A pinned upstream was deprecated and others take its place:
    /// [`Cause::UpstreamDeclared`] of [`Unapproved::Superseded`].
    UpstreamSuperseded,
    /// A pinned upstream was decided against with nothing in its place:
    /// [`Cause::UpstreamDeclared`] of [`Unapproved::Refused`].
    UpstreamRefused,
    /// A document is no valid document now: [`Cause::SelfNotValid`],
    /// [`Cause::UpstreamNotValid`].
    NotValid,
    /// A cycle: [`Cause::InCycle`].
    Cycle,
    /// whyshelf's interpretation of a document or an artifact changed since its hash
    /// was pinned, and the hash differs: [`Cause::SelfReinterpreted`],
    /// [`Cause::UpstreamReinterpreted`], [`Cause::ArtifactReinterpreted`].
    Reinterpreted,
}

impl Cause {
    /// Where this cause starts and what happened there, held by the document
    /// `holder`: the upstream a pin names, the artifact an artifact pin names, the
    /// declaration for a comparison changed, the cycle for a cycle, else the holder
    /// itself (its own text, links or expiry). A `Via` starts nowhere of its own (it
    /// leads to its upstream's causes), so it has neither.
    ///
    /// The one match over the kinds of cause for both answers, so that the origin a
    /// cause is under and the event it is cannot come apart: a new kind of cause is
    /// not built until it says both. An `UpstreamDeclared` is one event for each
    /// variant of its [`UpstreamStatus`] and of the [`Unapproved`] in it.
    pub fn located(&self, holder: DocId) -> Option<(Origin, OriginEvent)> {
        match self {
            Self::Via { .. } => None,
            Self::SelfChanged { .. } => Some((Origin::Doc(holder), OriginEvent::Edited)),
            Self::SelfNotValid(_) => Some((Origin::Doc(holder), OriginEvent::NotValid)),
            Self::LinksChanged { .. } | Self::ArtifactLinksChanged { .. } => {
                Some((Origin::Doc(holder), OriginEvent::Relinked))
            }
            Self::ArtifactMoved { .. } => Some((Origin::Doc(holder), OriginEvent::LinkBehindMove)),
            Self::Expired { .. } => Some((Origin::Doc(holder), OriginEvent::Expired)),
            Self::UpstreamNotValid { pin, .. } => {
                Some((Origin::Doc(pin.target()), OriginEvent::NotValid))
            }
            Self::UpstreamChanged { pin, .. } => {
                Some((Origin::Doc(pin.target()), OriginEvent::Edited))
            }
            Self::UpstreamDeclared { pin, status } => Some((
                Origin::Doc(pin.target()),
                match status {
                    UpstreamStatus::Unapproved(Unapproved::Pending) => OriginEvent::UpstreamPending,
                    UpstreamStatus::Unseconded => OriginEvent::UpstreamAwaiting,
                    UpstreamStatus::Unapproved(Unapproved::Superseded { .. }) => {
                        OriginEvent::UpstreamSuperseded
                    }
                    UpstreamStatus::Unapproved(Unapproved::Refused(_)) => {
                        OriginEvent::UpstreamRefused
                    }
                },
            )),
            // The name the pin is read as: an edit after a move is of the new name,
            // whichever name each approval pinned.
            Self::ArtifactChanged { pin, .. } => {
                Some((Origin::Artifact(pin.read_as().clone()), OriginEvent::Edited))
            }
            Self::ArtifactGone { pin } => {
                Some((Origin::Artifact(pin.read_as().clone()), OriginEvent::Gone))
            }
            Self::ArtifactArrived { pin, .. } => Some((
                Origin::Artifact(pin.read_as().clone()),
                OriginEvent::Arrived,
            )),
            Self::ArtifactComparisonChanged { .. } => {
                Some((Origin::Declaration, OriginEvent::Relinked))
            }
            Self::InCycle { cycle } => Some((Origin::Cycle(*cycle), OriginEvent::Cycle)),
            Self::SelfReinterpreted { .. } => {
                Some((Origin::Doc(holder), OriginEvent::Reinterpreted))
            }
            Self::UpstreamReinterpreted { upstream, .. } => {
                Some((Origin::Doc(upstream.target()), OriginEvent::Reinterpreted))
            }
            Self::ArtifactReinterpreted { pin, .. } => Some((
                Origin::Artifact(pin.read_as().clone()),
                OriginEvent::Reinterpreted,
            )),
        }
    }

    /// The names of the artifact pin this cause stands on, through the moves declared
    /// of it: the name it wrote, each name a move took it from, and the name it is
    /// read as now; none for a cause that stands on no artifact pin. What tells
    /// whether a cause stands on a name that, written another way before a move,
    /// could not be told.
    pub fn pin_names(&self) -> Vec<&ArtifactKey> {
        let pin = match self {
            Self::ArtifactChanged { pin, .. }
            | Self::ArtifactGone { pin }
            | Self::ArtifactArrived { pin, .. }
            | Self::ArtifactComparisonChanged { pin, .. }
            | Self::ArtifactMoved { pin, .. }
            | Self::ArtifactReinterpreted { pin, .. } => pin,
            Self::Via { .. }
            | Self::SelfReinterpreted { .. }
            | Self::UpstreamReinterpreted { .. }
            | Self::SelfChanged { .. }
            | Self::SelfNotValid(_)
            | Self::LinksChanged { .. }
            | Self::ArtifactLinksChanged { .. }
            | Self::Expired { .. }
            | Self::UpstreamNotValid { .. }
            | Self::UpstreamChanged { .. }
            | Self::UpstreamDeclared { .. }
            | Self::InCycle { .. } => return Vec::new(),
        };
        let mut names = vec![pin.pin().artifact()];
        names.extend(pin.moved().into_iter().flat_map(|moved| moved.moved_from()));
        names.push(pin.read_as());
        names.dedup();
        names
    }

    /// Where this cause starts ([`Cause::located`] without the event); the origin is
    /// assigned there and nowhere else.
    pub fn origin(&self, holder: DocId) -> Option<Origin> {
        self.located(holder).map(|(origin, _)| origin)
    }

    /// How strongly this cause degrades an approval. The one place a strength is
    /// assigned.
    ///
    /// | cause | strength |
    /// |---|---|
    /// | `SelfChanged`, `UpstreamChanged` | `Stale` |
    /// | `SelfNotValid` (invalid, gone or unknown) | `Broken` |
    /// | `UpstreamNotValid` (invalid, gone or unknown) | `Broken` |
    /// | `UpstreamDeclared` of `Unseconded`, or of `Unapproved` as `Pending` or `Superseded` | `Stale` |
    /// | `UpstreamDeclared` of `Unapproved` as `Refused` | `Broken` |
    /// | `Via` | the strength of the [`Carried`] it holds (`Stale` or `Broken`; an upstream that is only `Expired` carries nothing, so makes no `Via`) |
    /// | `LinksChanged` | `Broken` when some key cannot be followed, otherwise `Stale` |
    /// | `ArtifactChanged`, `ArtifactArrived`, `ArtifactComparisonChanged`, `ArtifactLinksChanged`, `ArtifactMoved` | `Stale` |
    /// | `SelfReinterpreted`, `UpstreamReinterpreted`, `ArtifactReinterpreted` | `Stale` |
    /// | `ArtifactGone` | `Broken` |
    /// | `InCycle` | `Broken` |
    /// | `Expired` | `Expired` |
    ///
    /// A pinned artifact that was not there and still is not is no cause at all
    /// (rule A3), nor is one its adapter cannot tell about now (a notice), so they
    /// have no row.
    pub fn severity(&self) -> Severity {
        match self {
            Self::SelfChanged { .. }
            | Self::UpstreamChanged { .. }
            | Self::ArtifactChanged { .. }
            | Self::ArtifactArrived { .. }
            | Self::ArtifactComparisonChanged { .. }
            | Self::ArtifactLinksChanged { .. }
            | Self::ArtifactMoved { .. }
            | Self::SelfReinterpreted { .. }
            | Self::UpstreamReinterpreted { .. }
            | Self::ArtifactReinterpreted { .. } => Severity::Stale,
            Self::SelfNotValid(_) | Self::UpstreamNotValid { .. } | Self::ArtifactGone { .. } => {
                Severity::Broken
            }
            Self::UpstreamDeclared { status, .. } => match status {
                UpstreamStatus::Unseconded
                | UpstreamStatus::Unapproved(Unapproved::Pending | Unapproved::Superseded { .. }) => {
                    Severity::Stale
                }
                UpstreamStatus::Unapproved(Unapproved::Refused(_)) => Severity::Broken,
            },
            Self::Via { carried, .. } => (*carried).into(),
            Self::LinksChanged { unresolved, .. } => {
                if unresolved.is_empty() {
                    Severity::Stale
                } else {
                    Severity::Broken
                }
            }
            Self::InCycle { .. } => Severity::Broken,
            Self::Expired { .. } => Severity::Expired,
        }
    }
}

/// Why an approval does not hold: one or more causes, and the level they come to.
///
/// The causes are private and the level is computed from them, so a degradation
/// cannot claim a level its causes do not have. [`Freshness::from_causes`] is the
/// only way to make one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Degradation {
    causes: NonEmptyVec<Cause>,
}

impl Degradation {
    /// The strongest [`Cause::severity`] among the causes.
    pub fn level(&self) -> Severity {
        let first = self.causes.first().severity();
        self.causes
            .iter()
            .map(Cause::severity)
            .fold(first, Severity::max)
    }

    /// The causes, in the order they were found.
    pub fn causes(&self) -> &NonEmptyVec<Cause> {
        &self.causes
    }
}

/// Whether an approval holds.
// `Degraded` holds its first `Cause` inline (the enum is as large as that), and `Fresh`
// holds nothing. There is one `Freshness` per approved document, kept in a map by
// `assess`: the cost is the size of the largest variant once per document, and boxing
// the causes would trade it for an allocation in each degraded approval and a deref at
// each access to its causes.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Freshness {
    /// It holds.
    Fresh,
    /// It does not, for these causes, at the level of the strongest.
    Degraded(Degradation),
}

impl Freshness {
    /// The freshness of an approval with these causes: `Fresh` when there are none,
    /// otherwise degraded at the strongest of them.
    ///
    /// The only place a [`Degradation`] is made.
    pub fn from_causes(causes: Vec<Cause>) -> Self {
        match NonEmptyVec::from_vec(causes) {
            Ok(causes) => Self::Degraded(Degradation { causes }),
            Err(_) => Self::Fresh,
        }
    }

    /// The level, with the causes left out.
    pub fn level(&self) -> FreshnessLevel {
        match self {
            Self::Fresh => FreshnessLevel::Fresh,
            Self::Degraded(degradation) => match degradation.level() {
                Severity::Expired => FreshnessLevel::Expired,
                Severity::Stale => FreshnessLevel::Stale,
                Severity::Broken => FreshnessLevel::Broken,
            },
        }
    }
}

/// A [`Freshness`] without its causes, for a display and for a notice; and
/// `Awaiting`, which only [`Standing::kind`] gives.
///
/// The order (`Fresh`, `Awaiting`, `Expired`, `Stale`, `Broken`, as declared) is for
/// sorting only, not a weight: how strong a degradation is, is a [`Severity`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FreshnessLevel {
    /// It holds.
    Fresh,
    /// It holds, and its content awaits approvals of other names before it settles
    /// ([`Quorum::Short`]). It is no level of a [`Freshness`], which knows nothing of
    /// who read it: [`Standing::kind`] gives it to a fresh approval whose quorum is
    /// short, and to no other.
    Awaiting,
    /// It lapsed by the clock only.
    Expired,
    /// What it stood on has changed or is not settled.
    Stale,
    /// What it stood on is gone, refused or cannot be trusted.
    Broken,
}

/// Where a document stands: what was decided, and for an approval whether it holds.
// As for `Freshness`, which `Approved` holds inline: one `Standing` per document, and
// boxing the approval would add an allocation to each one.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// No decision stands.
    Pending,
    /// A decision against it stands ([`NotStanding`] names them; [`Against`] adds the
    /// successors of a deprecated one).
    Against(Against),
    /// Approved: whether it holds, and whether as many names read it as the rule
    /// asks for, two facts apart (the module page says why), and which names do.
    Approved {
        /// Whether it holds.
        freshness: Freshness,
        /// Whether enough different names read its content
        /// ([`StandingApproval::quorum`](super::ledger::StandingApproval::quorum)).
        quorum: Quorum,
        /// The names that read its content now, from the walk that told its quorum
        /// ([`StandingApproval::reading`](super::ledger::StandingApproval::reading)).
        read_by: ReadBy,
    },
}

/// A decision against a document that stands, as [`Standing`] has it: the
/// [`NotStanding`] of it, and for a deprecated document its successors, which only that
/// decision has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Against {
    /// Denied.
    Denied,
    /// Deprecated, with its successors.
    Deprecated {
        /// The documents that take its place.
        successors: Successors,
    },
    /// Retired.
    Retired,
}

impl Against {
    /// Which decision against the document this is, without what only some carry: the
    /// one place a standing is turned back to a [`NotStanding`].
    pub fn status(&self) -> NotStanding {
        match self {
            Self::Denied => NotStanding::Denied,
            Self::Deprecated { .. } => NotStanding::Deprecated,
            Self::Retired => NotStanding::Retired,
        }
    }
}

impl Standing {
    /// Whether no decision went against it ([`NotStanding`]): pending, or approved at
    /// any freshness. The statement coverage reads of what the ledger declares, read
    /// of the standing, not a second one.
    pub fn stands(&self) -> bool {
        counts(Decided::from(self))
    }

    /// The standing without the causes and the successors: the one place the level
    /// shown of an approval is read from its freshness and its quorum. A fresh
    /// approval whose quorum is short is [`FreshnessLevel::Awaiting`]; any other
    /// approval is at the level of its freshness, so a degraded one short of names is
    /// shown as degraded (its quorum is told beside it, as [`Standing::quorum`]).
    pub fn kind(&self) -> StandingKind {
        match self {
            Self::Pending => StandingKind::Pending,
            Self::Against(against) => against.status().into(),
            Self::Approved {
                freshness: Freshness::Fresh,
                quorum: Quorum::Short { .. },
                ..
            } => StandingKind::Approved(FreshnessLevel::Awaiting),
            Self::Approved { freshness, .. } => StandingKind::Approved(freshness.level()),
        }
    }

    /// The freshness of an approval; none for a standing that is no approval.
    pub fn freshness(&self) -> Option<&Freshness> {
        match self {
            Self::Approved { freshness, .. } => Some(freshness),
            Self::Pending | Self::Against(_) => None,
        }
    }

    /// The quorum of an approval; none for a standing that is no approval.
    pub fn quorum(&self) -> Option<&Quorum> {
        match self {
            Self::Approved { quorum, .. } => Some(quorum),
            Self::Pending | Self::Against(_) => None,
        }
    }

    /// The names that read the content of an approval now; none for a standing that
    /// is no approval.
    pub fn read_by(&self) -> Option<&ReadBy> {
        match self {
            Self::Approved { read_by, .. } => Some(read_by),
            Self::Pending | Self::Against(_) => None,
        }
    }
}

#[cfg(test)]
impl Standing {
    /// An approval that holds and whose quorum is met, read by the actor of the
    /// fixtures: the input of a test that needs one.
    pub(crate) fn fresh() -> Self {
        let counted =
            std::collections::BTreeSet::from([crate::domain::shelf::fixtures_tests::actor()]);
        Self::Approved {
            freshness: Freshness::Fresh,
            quorum: Quorum::Met,
            read_by: ReadBy::of_counted(counted),
        }
    }

    /// Whether this is an approval that holds and whose quorum is met, whoever read
    /// it: how a test reads what `assess` gave.
    pub(crate) fn is_fresh_met(&self) -> bool {
        matches!(
            self,
            Self::Approved {
                freshness: Freshness::Fresh,
                quorum: Quorum::Met,
                ..
            }
        )
    }
}

impl From<&Standing> for Decided {
    fn from(standing: &Standing) -> Self {
        match standing {
            Standing::Pending => Self::Pending,
            Standing::Approved { .. } => Self::Approved,
            Standing::Against(against) => Self::Against(against.status()),
        }
    }
}

/// A [`Standing`] without its causes, for a display and for a notice.
///
/// The order (as declared, an approval after the other kinds and by its level) is
/// for sorting only, not a weight: how strong a degradation is, is a [`Severity`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StandingKind {
    /// No decision stands.
    Pending,
    /// Denied.
    Denied,
    /// Deprecated.
    Deprecated,
    /// Retired.
    Retired,
    /// Approved, at this level.
    Approved(FreshnessLevel),
}

impl From<NotStanding> for StandingKind {
    /// The kind of a standing decided against, which the decision alone says: the one
    /// place a [`NotStanding`] is turned to a kind, for a standing and for a declared
    /// status alike.
    fn from(status: NotStanding) -> Self {
        match status {
            NotStanding::Denied => Self::Denied,
            NotStanding::Deprecated => Self::Deprecated,
            NotStanding::Retired => Self::Retired,
        }
    }
}

impl StandingKind {
    /// Every kind, in their order: the one list of them, so that a surface that
    /// names each kind (in words, as an answer prints them) reads them all from here
    /// and a word can be read back. A test checks that it holds each kind once.
    pub const ALL: [StandingKind; 9] = [
        StandingKind::Pending,
        StandingKind::Denied,
        StandingKind::Deprecated,
        StandingKind::Retired,
        StandingKind::Approved(FreshnessLevel::Fresh),
        StandingKind::Approved(FreshnessLevel::Awaiting),
        StandingKind::Approved(FreshnessLevel::Expired),
        StandingKind::Approved(FreshnessLevel::Stale),
        StandingKind::Approved(FreshnessLevel::Broken),
    ];
}

/// Whether a link fault counts for the gate: the one value `check` reads, made from the
/// one rule of which documents count (`Decided::counted`, the one `Standing::stands`
/// reads) and the one strength of each meaning ([`Propagation::when_unresolved`]), by
/// `collect_notices` only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkFaultCount {
    /// It counts, at this strength.
    Fails(FaultSeverity),
    /// It is set aside, because a decision went against the document that holds the
    /// link: this one. It is listed and counts for nothing.
    Aside(NotStanding),
}

/// A link of a valid document that cannot be followed, with its meaning, how strongly
/// it counts and whether it does: made once, by `collect_notices`, in one walk of
/// [`Doc::unresolved_links`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkFault {
    /// The link.
    pub link: EntryName,
    /// What the link means for freshness.
    pub means: Propagation,
    /// What was written and why it cannot be followed.
    pub unresolved: UnresolvedLink,
    /// Whether it counts for the gate.
    pub count: LinkFaultCount,
}

/// Where the row of a document says a link fault, so that each is said once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowTeller {
    /// By [`Notice::LinkUnresolved`].
    Notice,
    /// By the cause of the approval ([`Cause::LinksChanged`], or the edge cause an
    /// edge rule gave): no notice is made.
    ///
    /// Chosen from the standing and the meaning alone: an approved document's `Depends`
    /// link. This is sound because every unresolved `Depends` link of an approved
    /// document is told by [`Cause::LinksChanged`] (`link_changes` runs over every such
    /// link name and keeps every unresolved state, less what an edge cause of the same
    /// key or target already says), whatever the frame holds.
    Cause,
}

/// A link fault with the document that holds it and where its row says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToldFault {
    /// The document.
    pub doc: DocId,
    /// The fault.
    pub fault: LinkFault,
    /// Where its row says it.
    pub row: RowTeller,
}

/// The directory of a book that is not there, with what follows from it, told once
/// ([`Assessment::dir_faults`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirFaultTold {
    /// The fault of the shelf.
    pub fault: DirFault,
    /// The documents with a link into the book that cannot be followed for that reason
    /// ([`UnresolvedWhy::NoBookDir`]), read from the link faults.
    pub unfollowed: BTreeSet<DocId>,
    /// The covering links into the book, whose gaps cannot be seen while it has no
    /// document, each by the book that declares it and the name of the link (two books
    /// may each declare a link of one name).
    pub gaps: Vec<(BookName, EntryName)>,
    /// The approved documents that are gone and that the pin of another approval ties to
    /// the book (a pin keeps the key of what it pinned). A gone approval no pin ties to
    /// a book is told gone as before and is in none.
    pub gone: BTreeSet<DocId>,
}

/// Something worth knowing about a document that changes no freshness.
// `ArtifactSameMeaning` holds a pin as it is read now inline (the enum is as large as
// that), the others an upstream's pin or less. A notice is made once per edit kept in
// its meaning and read where it is told: boxing the pin would add an allocation to
// each and a deref at each reading, for little.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    /// A document it informs of is not an approval that holds.
    InformsNotFresh {
        /// The link.
        link: EntryName,
        /// The document.
        target: DocId,
        /// Where it stands.
        standing: StandingKind,
    },
    /// A link cannot be followed, whatever it means, and its row says it by this
    /// notice ([`RowTeller::Notice`]): every fault but a `Depends` link of an approved
    /// document, which its cause tells.
    LinkUnresolved(LinkFault),
    /// A pinned upstream's approval has lapsed by the clock.
    UpstreamExpired {
        /// The pin.
        pin: FramePin,
        /// When it was to lapse.
        since: JudgedAt,
    },
    /// A link of a book declares that it covers this document's book
    /// ([`LinkKind::cover`](super::schema::LinkKind::cover)), and no pending or
    /// approved document of that book reaches this one through it: a hole in the
    /// chain of reasons. The document's freshness is unchanged, whatever the
    /// strength. (A link of a book into itself is met only by another document of
    /// that book.) The notices of one document come in the order the declaration
    /// writes the books, and their links.
    NotCovered {
        /// The book whose link is expected to reach this document.
        book: BookName,
        /// The link.
        link: EntryName,
        /// How strongly the link expects to reach it.
        severity: CoverSeverity,
    },
    /// A covering link does not reach this document, and people declared it is not
    /// expected to ([`Exempt`](super::ledger::Exempt)): no [`Notice::NotCovered`] for that link, whatever
    /// its strength. Given in the place the `NotCovered` would be.
    Exempt {
        /// The book whose link would be expected to reach it.
        book: BookName,
        /// The link.
        link: EntryName,
        /// How strongly the link expects to reach the documents of its book.
        severity: CoverSeverity,
        /// The exemption.
        exemption: JudgementId,
    },
    /// An exemption of this document is no longer needed ([`Unneeded`] says why):
    /// the link reaches it now, or no longer expects to. As Rust's `#[expect]` tells
    /// an expectation no longer met; withdraw the exemption.
    ExemptionUnneeded {
        /// The book the exemption names.
        book: BookName,
        /// The link it names.
        link: EntryName,
        /// The exemption.
        exemption: JudgementId,
        /// Why it is not needed.
        why: Unneeded,
    },
    /// Two or more exemptions that stand are of this document from the same link,
    /// as branches merged can leave them (`judge exempt` refuses a second): one is
    /// enough, so withdraw the others. Each is read and told as well.
    ExemptionRepeated {
        /// The book the exemptions name.
        book: BookName,
        /// The link they name.
        link: EntryName,
        /// The exemptions, in the order of identity.
        exemptions: TwoOrMore<JudgementId>,
    },
    /// A name a link to artifacts writes has nothing there now
    /// ([`Doc::absent_artifacts`]): the evidence is not written yet, or the name is
    /// wrong.
    ArtifactAbsent {
        /// The link.
        link: EntryName,
        /// The space and the name as written.
        artifact: ArtifactKey,
    },
    /// The adapter of the space cannot tell about a name a link to artifacts writes
    /// now ([`Doc::unknown_artifacts`]). Pinned or not, it changes no freshness; an
    /// approval cannot be made on it while it lasts.
    ArtifactUnknown {
        /// The link.
        link: EntryName,
        /// The space and the name as written.
        artifact: ArtifactKey,
        /// Why it cannot be told.
        why: Untold,
    },
    /// The document is not what was approved, and people declared that the edit
    /// keeps the meaning: no [`Cause::SelfChanged`].
    SelfSameMeaning {
        /// The hash that was approved.
        approved: DocHash,
        /// The hash it has now.
        now: DocHash,
        /// The declarations that join the two, in order.
        declared: NonEmptyVec<JudgementId>,
    },
    /// A pinned upstream is not what was pinned, and people declared that the edit
    /// keeps the meaning: no [`Cause::UpstreamChanged`].
    UpstreamSameMeaning {
        /// The pin.
        pin: FramePin,
        /// The hash it has now.
        now: DocHash,
        /// The declarations that join the two, in order.
        declared: NonEmptyVec<JudgementId>,
    },
    /// A pinned artifact is not what was pinned, and people declared that the edit
    /// keeps the meaning: no [`Cause::ArtifactChanged`].
    ArtifactSameMeaning {
        /// The pin.
        pin: ReadPin,
        /// The hash it has now.
        now: ArtifactHash,
        /// The declarations that join the two, in order.
        declared: NonEmptyVec<JudgementId>,
    },
}

/// The root of a degradation: where it starts, and the way from the document asked
/// about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootCause {
    /// The documents from the one asked about to the one the cause belongs to.
    pub path: Vec<DocId>,
    /// The cause, which is not a `Via`.
    pub cause: Cause,
}

/// Where an event that degrades approvals starts. It names the thing, not what
/// happened to it ([`OriginEvent`] says that), so every approval one edit reaches is
/// under one origin.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Origin {
    /// A document: edited, invalid or gone, declared about, or holding a link or an
    /// expiry of its own.
    Doc(DocId),
    /// An artifact a document pins, by its space and its name: edited, gone or
    /// arrived.
    Artifact(ArtifactKey),
    /// The declaration of the books: a link to artifacts that now declares another
    /// comparison than a pin was made with.
    Declaration,
    /// A cycle, one origin for all its members.
    Cycle(CycleId),
}

/// One origin, with the approvals it degrades, the ones that hold a cause there
/// themselves, and what happened there.
///
/// Why `held` is kept beside `degraded`: `degraded` says who is hurt, and settling
/// the origin needs two more facts. The approval that holds the cause itself is the
/// one whose `diff` shows the change (one degraded only through an upstream shows
/// none), and the kind of event decides what can settle it ([`settle`](super::settle)
/// reads both). They are kept as pairs, since the approval whose `diff` shows one
/// event of an origin may show nothing of another (an approval made again on the
/// edited text, which lapsed, holds the lapse and not the edit).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OriginGroup {
    /// Where it starts.
    pub origin: Origin,
    /// The degraded approvals one of whose roots starts there.
    pub degraded: BTreeSet<DocId>,
    /// Each event of a cause under this origin, with an approval that holds that
    /// cause itself (the last document of a root's path), event first: the
    /// approvals are a subset of `degraded`, those whose `diff` shows that event.
    pub held: NonEmptySet<(OriginEvent, DocId)>,
}

impl OriginGroup {
    /// What happened here: the events of every cause under this origin, each once.
    pub fn events(&self) -> BTreeSet<OriginEvent> {
        self.held.iter().map(|(event, _)| *event).collect()
    }

    /// The approvals that hold a cause of this origin themselves, of any event.
    pub fn holders(&self) -> BTreeSet<DocId> {
        self.held.iter().map(|(_, holder)| *holder).collect()
    }
}

/// The degradation of a standing that is a degraded approval: the one judgement of
/// whether an approval does not hold, which [`Assessment::degraded`] and
/// [`Assessment::holding`] both read.
fn degradation_of(standing: &Standing) -> Option<&Degradation> {
    match standing.freshness() {
        Some(Freshness::Degraded(degradation)) => Some(degradation),
        Some(Freshness::Fresh) | None => None,
    }
}

/// A name an approval stands on through a `depends` link that its adapter cannot tell
/// about now ([`Notice::ArtifactUnknown`]): whether the approval holds cannot be said
/// while it lasts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UntoldPin {
    /// The link.
    pub link: EntryName,
    /// The space and the name as written.
    pub artifact: ArtifactKey,
    /// Why it cannot be told.
    pub why: Untold,
}

/// Whether the approval of one document holds, at one side, as `stale` and its gate
/// read it (DEC-26). Not what holds an approval back from being made, which is
/// [`order::Hold`](super::order::Hold). Made by [`Assessment::holding`] alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Holding {
    /// The assessment of that side lists no standing for the identity (no file and no
    /// record there): a fact, not a judgement of a standing.
    NotThere,
    /// No decision stands.
    Pending,
    /// A decision against it stands.
    Against(NotStanding),
    /// It holds.
    Holds(HoldsAs),
    /// It holds as far as can be told, and it stands on names that cannot be told
    /// about now.
    CannotTell {
        /// How it holds.
        holds_as: HoldsAs,
        /// The names that cannot be told.
        untold: NonEmptyVec<UntoldPin>,
    },
    /// It does not hold, at this level, starting there; with the names it stands on
    /// that cannot be told too.
    DoesNotHold {
        /// How strongly.
        level: Severity,
        /// Where it starts ([`Assessment::roots_of`]).
        roots: Vec<RootCause>,
        /// The names that cannot be told.
        untold: Vec<UntoldPin>,
    },
}

/// How an approval that holds holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldsAs {
    /// Fresh, its quorum met.
    Fresh,
    /// Fresh, awaiting approvals of other names ([`FreshnessLevel::Awaiting`]).
    Awaiting,
}

/// The standing of every document, and what is wrong around them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assessment {
    standings: BTreeMap<DocId, Standing>,
    notices: BTreeMap<DocId, Vec<Notice>>,
    cycles: Vec<Cycle>,
    invalid: Vec<InvalidDoc>,
    ledger_problems: Vec<LedgerProblem>,
    cover: CoverAssessment,
    link_faults: Vec<ToldFault>,
    dir_faults: Vec<DirFaultTold>,
}

impl Assessment {
    /// Every link of a valid document that cannot be followed, whatever it means, each
    /// once with where its row says it and whether it counts for the gate: by the
    /// document, then the link, in the order written. Made by `collect_notices` only;
    /// `check` copies it and reads no strength of its own.
    pub fn link_faults(&self) -> &[ToldFault] {
        &self.link_faults
    }

    /// The directory of each book that is not there ([`Shelf::dir_faults`]), with the
    /// documents, covering links and approvals that follow from it, told once.
    pub fn dir_faults(&self) -> &[DirFaultTold] {
        &self.dir_faults
    }

    /// What the covering links expect and do not reach, as the one assessment of
    /// coverage ([`coverage::assess`](super::coverage::assess)) decided it, for the
    /// same shelf and ledger: the notices of documents about it are made from this.
    pub fn cover(&self) -> &CoverAssessment {
        &self.cover
    }

    /// The standing of every document the ledger or the shelf knows: the ledger's
    /// subjects, and the identities of the shelf's valid and readable invalid files.
    pub fn standings(&self) -> &BTreeMap<DocId, Standing> {
        &self.standings
    }

    /// Every approval that no longer holds ([`Freshness::Degraded`]), by identity,
    /// with its degradation: the one place the set of degraded approvals is read from
    /// the standings. What `--stale` takes ([`order::stale`](super::order::stale)),
    /// the origins ([`Assessment::origins`]), the moves `check` lists and the
    /// documents `units` divides are all read from it; the entries of `stale` read the
    /// same one judgement of a document through [`Assessment::holding`], which shares
    /// it (`degradation_of`).
    pub(crate) fn degraded(&self) -> impl Iterator<Item = (DocId, &Degradation)> {
        self.standings
            .iter()
            .filter_map(|(id, standing)| degradation_of(standing).map(|d| (*id, d)))
    }

    /// The names the approval of `id` stands on through a `depends` link that their
    /// adapter cannot tell about now ([`Notice::ArtifactUnknown`]), in the order of its
    /// notices: none for a document that is no approval. The one place they are
    /// picked out; [`Assessment::holding`] reads them.
    pub(crate) fn untold_of(&self, shelf: &Shelf, id: DocId) -> Vec<UntoldPin> {
        if !matches!(self.standings.get(&id), Some(Standing::Approved { .. })) {
            return Vec::new();
        }
        let depends: BTreeSet<&EntryName> = shelf
            .doc(id)
            .map(|doc| {
                doc.artifact_links_of(ArtifactPropagation::Depends)
                    .into_iter()
                    .map(|(link, _)| link)
                    .collect()
            })
            .unwrap_or_default();
        self.notices_of(id)
            .iter()
            .filter_map(|notice| match notice {
                Notice::ArtifactUnknown {
                    link,
                    artifact,
                    why,
                } if depends.contains(link) => Some(UntoldPin {
                    link: link.clone(),
                    artifact: artifact.clone(),
                    why: why.clone(),
                }),
                _ => None,
            })
            .collect()
    }

    /// Whether the approval of `id` holds, as `stale` and its gate read it (DEC-26):
    /// the one entry, for one document, of whether it holds, does not, or cannot be
    /// told. It judges nothing of its own; it reads, in this order, the standings
    /// (none listed: [`Holding::NotThere`]), the one judgement of a degraded approval
    /// (the set of degraded approvals is read from the same one, `degraded`, with its
    /// level and [`Assessment::roots_of`]), the decision of one that is no approval,
    /// and of a fresh one whether it awaits names ([`Standing::kind`]); the names that
    /// cannot be told are picked out in one place (`untold_of`), which this alone
    /// reads.
    pub fn holding(&self, shelf: &Shelf, id: DocId) -> Holding {
        let Some(standing) = self.standings.get(&id) else {
            return Holding::NotThere;
        };
        if let Some(degradation) = degradation_of(standing) {
            return Holding::DoesNotHold {
                level: degradation.level(),
                roots: self.roots_of(id),
                untold: self.untold_of(shelf, id),
            };
        }
        match standing {
            Standing::Pending => Holding::Pending,
            Standing::Against(against) => Holding::Against(against.status()),
            Standing::Approved { .. } => {
                let holds_as =
                    if standing.kind() == StandingKind::Approved(FreshnessLevel::Awaiting) {
                        HoldsAs::Awaiting
                    } else {
                        HoldsAs::Fresh
                    };
                match NonEmptyVec::from_vec(self.untold_of(shelf, id)) {
                    Ok(untold) => Holding::CannotTell { holds_as, untold },
                    Err(_) => Holding::Holds(holds_as),
                }
            }
        }
    }

    /// Where one identity stands: the one answer for any identity, listed or not.
    ///
    /// The assessment lists every identity the ledger or the shelf knows. One it does
    /// not list has no file and no record, so no one decided anything about it: it is
    /// [`Standing::Pending`], as [`Ledger::status_of`] says of an identity with no
    /// decision.
    pub fn standing_of(&self, id: DocId) -> Standing {
        self.standings
            .get(&id)
            .cloned()
            .unwrap_or(Standing::Pending)
    }

    /// The notices about one identity; none when it has none or is not listed.
    pub fn notices_of(&self, id: DocId) -> &[Notice] {
        self.notices.get(&id).map_or(&[], Vec::as_slice)
    }

    /// Every identity that has notices, with them, by identity. Among them may be an
    /// identity [`Assessment::standings`] does not list: one an exemption names that
    /// no file and no decision has, whose exemption is then unneeded.
    pub fn noticed(&self) -> impl Iterator<Item = (DocId, &[Notice])> {
        self.notices.iter().map(|(id, n)| (*id, n.as_slice()))
    }

    /// The cycles among links and among frames.
    pub fn cycles(&self) -> &[Cycle] {
        &self.cycles
    }

    /// Every invalid file, whether or not its identity could be read.
    pub fn invalid(&self) -> &[InvalidDoc] {
        &self.invalid
    }

    /// The contradictions the ledger set aside.
    pub fn ledger_problems(&self) -> &[LedgerProblem] {
        &self.ledger_problems
    }

    /// Where the degradation of `id` starts.
    ///
    /// Follows each `Via` to the upstream it came from, until a cause that is not a
    /// `Via`, and returns the way and that cause. Every cause of the document asked
    /// about is a root. Of an upstream only a cause that is `Stale` or stronger is
    /// (a `Via` is made only when the upstream is, so an expiry that does not
    /// propagate is not a root). A document is visited once, so a diamond of
    /// upstreams returns its root once and a large graph cannot make a large answer.
    ///
    /// One event is one root. An `UpstreamChanged` is the edit of the upstream seen
    /// from below; when the upstream's own causes hold the same edit (a `SelfChanged`
    /// from the hash this approval pinned to the hash it has now), the `Via` beside it
    /// leads to that edit and the `UpstreamChanged` is not a root of its own. When the
    /// upstream was approved again after the edit, it holds no such `SelfChanged`, and
    /// the edit is a root: the approval below saw the older text. Nor is there a
    /// `Via` across a cycle both are in, so there too the `UpstreamChanged` is a root.
    /// When two ways up reach one event (the same edit, from the same hash to the
    /// same hash, or the same cycle), it is named once.
    pub fn roots_of(&self, id: DocId) -> Vec<RootCause> {
        let mut roots = Vec::new();
        let mut visited = BTreeSet::new();
        self.collect_roots(id, vec![id], true, &mut visited, &mut roots);
        // Two ways up can reach one event: a member of a cycle that sees an edit of
        // another member from below, beside the edit reached directly; two members
        // of one cycle, each in it. Of an edit the upstream's own `SelfChanged` is
        // kept; of a cycle, the first found.
        let edits: BTreeSet<(DocId, DocHash, DocHash)> = roots
            .iter()
            .filter_map(|root| match &root.cause {
                Cause::SelfChanged { approved, now } => {
                    root.path.last().map(|holder| (*holder, *approved, *now))
                }
                _ => None,
            })
            .collect();
        let mut cycles = BTreeSet::new();
        roots.retain(|root| match &root.cause {
            Cause::UpstreamChanged { pin, now } => {
                !edits.contains(&(pin.target(), *pin.hash(), *now))
            }
            Cause::InCycle { cycle } => cycles.insert(*cycle),
            _ => true,
        });
        roots
    }

    /// Where the degradations of the approvals start, each origin with every
    /// degraded approval one of whose roots ([`Assessment::roots_of`]) starts there;
    /// the origin that degrades the most first, then by origin. An approval with
    /// roots at two origins is under both. Each group also keeps each event of the
    /// causes under it ([`Cause::located`]) with the approvals that hold such a
    /// cause themselves (the last document of a root's path).
    ///
    /// The one place roots are grouped across documents: an edit of one file that
    /// several approvals pin, or of one document seen from several below, is one
    /// origin, read once.
    pub fn origins(&self) -> Vec<OriginGroup> {
        /// The degraded approvals of an origin, and its events with who holds each.
        type Gathered = (BTreeSet<DocId>, NonEmptySet<(OriginEvent, DocId)>);
        // An origin exists only once a cause is under it, so what it holds is made
        // with that cause's event and holder, and the rest are added to it.
        let mut by_origin: BTreeMap<Origin, Gathered> = BTreeMap::new();
        for (id, _) in self.degraded() {
            for root in self.roots_of(id) {
                // A root's path runs from the document asked about to the one that
                // holds the cause, and is never empty.
                let Some(&holder) = root.path.last() else {
                    continue;
                };
                if let Some((origin, event)) = root.cause.located(holder) {
                    let (degraded, held) = by_origin.entry(origin).or_insert_with(|| {
                        (BTreeSet::new(), NonEmptySet::new((event, holder), []))
                    });
                    degraded.insert(id);
                    held.insert((event, holder));
                }
            }
        }
        let mut groups: Vec<OriginGroup> = by_origin
            .into_iter()
            .map(|(origin, (degraded, held))| OriginGroup {
                origin,
                degraded,
                held,
            })
            .collect();
        groups.sort_by(|a, b| {
            b.degraded
                .len()
                .cmp(&a.degraded.len())
                .then_with(|| a.origin.cmp(&b.origin))
        });
        groups
    }

    fn collect_roots(
        &self,
        id: DocId,
        path: Vec<DocId>,
        is_start: bool,
        visited: &mut BTreeSet<DocId>,
        roots: &mut Vec<RootCause>,
    ) {
        if !visited.insert(id) {
            return;
        }
        let Some(Freshness::Degraded(degradation)) =
            self.standings.get(&id).and_then(Standing::freshness)
        else {
            return;
        };
        for cause in degradation.causes().iter() {
            if let Cause::Via { pin, .. } = cause {
                let mut onward = path.clone();
                onward.push(pin.target());
                self.collect_roots(pin.target(), onward, false, visited, roots);
            } else if let Cause::UpstreamChanged { pin, now } = cause
                && self.upstream_holds_edit(pin, now)
                && degradation.causes().iter().any(
                    |other| matches!(other, Cause::Via { pin: via, .. } if via.target() == pin.target()),
                )
            {
                // The same edit is a root further up, through the `Via` beside it.
                // Inside a cycle no `Via` passes, and the change is a root here.
            } else if is_start || cause.severity() >= Severity::Stale {
                roots.push(RootCause {
                    path: path.clone(),
                    cause: cause.clone(),
                });
            }
        }
    }

    /// Whether the upstream `pin` names counts, among its own causes, the edit from
    /// the pinned hash to `now`.
    fn upstream_holds_edit(&self, pin: &FramePin, now: &DocHash) -> bool {
        let Some(Freshness::Degraded(degradation)) = self
            .standings
            .get(&pin.target())
            .and_then(Standing::freshness)
        else {
            return false;
        };
        degradation.causes().iter().any(|cause| {
            matches!(cause, Cause::SelfChanged { approved, now: then }
                if approved == pin.hash() && then == now)
        })
    }
}

/// What `assess` reads while it works.
struct Cx<'a> {
    shelf: &'a Shelf,
    ledger: &'a Ledger,
    now: JudgedAt,
    in_cycle: BTreeMap<DocId, Vec<CycleId>>,
    component: BTreeMap<DocId, usize>,
}

/// The standings, and the declared statuses they were made from, of every document.
struct Standings {
    standings: BTreeMap<DocId, Standing>,
    /// What each was read as, once: a notice asks it again of nobody.
    statuses: BTreeMap<DocId, DeclaredStatus>,
    /// The edits a declaration kept from being a cause, found while the causes were:
    /// told as notices, so each comparison is made once.
    same_meaning: BTreeMap<DocId, Vec<Notice>>,
}

/// The standing of every document, from the shelf and the ledger, at `now`.
///
/// The one entry of freshness: nothing is stored, so it is computed every time. See
/// the module page for the graph it travels and the causes it finds.
///
/// It calls [`coverage::assess`](super::coverage::assess) once, for this shelf and this
/// ledger, with `listings` (what the command asked of the adapters; a command that
/// reads no cover of artifacts passes [`Listings::NotAsked`]), makes the notices of
/// documents from its answer and returns it as [`Assessment::cover`].
pub fn assess(shelf: &Shelf, ledger: &Ledger, now: JudgedAt, listings: &Listings) -> Assessment {
    let graph = ledger.frame_graph();
    let mut cycles: Vec<Cycle> = shelf.cycles().to_vec();
    cycles.extend(graph.cycles());
    let components = graph.components();
    let cx = Cx {
        shelf,
        ledger,
        now,
        in_cycle: cycle_ids_by_member(&cycles),
        component: component_of_each(&components),
    };

    let order = travel_order(shelf, ledger, components);
    let Standings {
        standings,
        statuses,
        same_meaning,
    } = stand_in_order(&cx, order);
    // The one assessment of coverage, from the same shelf and ledger: the notices of
    // documents about it are made from its answer, and it is returned beside them.
    let cover = assess_cover(shelf, ledger, listings);
    let Noticed {
        notices,
        link_faults,
    } = collect_notices(&cx, &standings, &statuses, same_meaning, &cover);
    let dir_faults = dirs_told(&cx, &standings, &statuses, &link_faults);
    Assessment {
        standings,
        notices,
        cycles,
        invalid: shelf.invalid_files(),
        ledger_problems: ledger.problems().to_vec(),
        cover,
        link_faults,
        dir_faults,
    }
}

/// The directory faults of the shelf, each with what follows from it, told from the
/// link faults `collect_notices` made (the link states are not walked again), the
/// covering links the schema declares, and the approvals that are gone.
fn dirs_told(
    cx: &Cx<'_>,
    standings: &BTreeMap<DocId, Standing>,
    statuses: &BTreeMap<DocId, DeclaredStatus>,
    link_faults: &[ToldFault],
) -> Vec<DirFaultTold> {
    // The approved documents that are gone, tied to a book by the key a pin of another
    // approval kept for them: a pin keeps the key of what it pinned.
    let gone: BTreeSet<DocId> = standings
        .iter()
        .filter(|(_, standing)| {
            degradation_of(standing).is_some_and(|degradation| {
                degradation.causes().iter().any(|cause| {
                    matches!(cause, Cause::SelfNotValid(failure) if failure.tag() == FailureTag::Gone)
                })
            })
        })
        .map(|(id, _)| *id)
        .collect();
    let pinned: Vec<&FramePin> = statuses
        .values()
        .filter_map(|status| match status {
            DeclaredStatus::Approved(approval) => Some(approval.frame()),
            DeclaredStatus::Pending | DeclaredStatus::Against { .. } => None,
        })
        .flatten()
        .collect();
    cx.shelf
        .dir_faults()
        .iter()
        .map(|fault| DirFaultTold {
            fault: fault.clone(),
            unfollowed: link_faults
                .iter()
                .filter(|told| told.fault.unresolved.lacks_dir_of(fault.book()))
                .map(|told| told.doc)
                .collect(),
            gaps: cx
                .shelf
                .schema()
                .books()
                .values()
                .flat_map(|book| {
                    book.links()
                        .into_iter()
                        .filter(|(_, kind)| kind.cover.is_some() && kind.target == *fault.book())
                        .map(move |(name, _)| (book.name().clone(), name.clone()))
                })
                .collect(),
            gone: pinned
                .iter()
                .filter(|pin| pin.key().book == *fault.book() && gone.contains(&pin.target()))
                .map(|pin| pin.target())
                .collect(),
        })
        .collect()
}

/// The cycles each document is a member of.
fn cycle_ids_by_member(cycles: &[Cycle]) -> BTreeMap<DocId, Vec<CycleId>> {
    let mut in_cycle: BTreeMap<DocId, Vec<CycleId>> = BTreeMap::new();
    for cycle in cycles {
        for member in cycle.ids() {
            in_cycle.entry(member).or_default().push(cycle.id());
        }
    }
    in_cycle
}

/// The place in the components of the frame graph of each document that is in it.
fn component_of_each(components: &[Vec<DocId>]) -> BTreeMap<DocId, usize> {
    components
        .iter()
        .enumerate()
        .flat_map(|(i, members)| members.iter().map(move |id| (*id, i)))
        .collect()
}

/// The order the documents are judged in: those of the frame graph upstream first,
/// then every other identity the ledger or the shelf knows.
fn travel_order(shelf: &Shelf, ledger: &Ledger, components: Vec<Vec<DocId>>) -> Vec<DocId> {
    let ids: BTreeSet<DocId> = ledger
        .subjects()
        .iter()
        .copied()
        .chain(shelf.ids())
        .collect();
    let mut order: Vec<DocId> = components
        .into_iter()
        .flatten()
        .filter(|id| ids.contains(id))
        .collect();
    let ordered: BTreeSet<DocId> = order.iter().copied().collect();
    order.extend(ids.iter().filter(|id| !ordered.contains(*id)).copied());
    order
}

/// The standing of each document in `order`, an approval after what it stands on.
fn stand_in_order(cx: &Cx<'_>, order: Vec<DocId>) -> Standings {
    let ledger = cx.ledger;
    let mut standings: BTreeMap<DocId, Standing> = BTreeMap::new();
    let mut statuses = BTreeMap::new();
    let mut same_meaning = BTreeMap::new();
    for id in order {
        let declared = ledger.declared(id);
        let mut kept = Vec::new();
        let standing = match declared {
            DeclaredNow::Pending => Standing::Pending,
            // The one carrying of a decision against to the standing: which one is
            // read already, and only a deprecated document has successors.
            DeclaredNow::Against {
                status: against, ..
            } => Standing::Against(match against {
                NotStanding::Denied => Against::Denied,
                NotStanding::Deprecated => Against::Deprecated {
                    successors: Successors::of(cx.shelf, ledger, id),
                },
                NotStanding::Retired => Against::Retired,
            }),
            DeclaredNow::Approved(standing) => {
                // The one walk of its readers, for who reads it and whether enough do.
                let Reading { read_by, quorum } = standing.reading(cx.now);
                Standing::Approved {
                    // What its pins come to now, each read once.
                    freshness: freshness_of(cx, standing.compared(cx.shelf), &standings, &mut kept),
                    quorum,
                    read_by,
                }
            }
        };
        standings.insert(id, standing);
        statuses.insert(id, declared.to_status());
        if !kept.is_empty() {
            same_meaning.insert(id, kept);
        }
    }
    Standings {
        standings,
        statuses,
        same_meaning,
    }
}

/// The freshness of the approval that stands, from what its pins come to now
/// (`pins`), each told in the words of its role.
fn freshness_of(
    cx: &Cx<'_>,
    pins: ApprovalPins<'_>,
    standings: &BTreeMap<DocId, Standing>,
    kept: &mut Vec<Notice>,
) -> Freshness {
    let mut causes = Vec::new();
    let ApprovalPins { approval, subject } = pins;
    match subject {
        Ok(pins) => {
            let SubjectPins {
                doc,
                depends,
                seen,
                frame,
                artifacts,
            } = pins;
            let found = Found {
                causes: &mut causes,
                kept,
            };
            valid_causes(cx, doc, seen, approval.frame(), frame, standings, found);
            let found = Found {
                causes: &mut causes,
                kept,
            };
            artifact_causes(&depends, &artifacts, cx.shelf.interpretations(), found);
            if let Some(ids) = cx.in_cycle.get(&doc.id()) {
                causes.extend(ids.iter().map(|cycle| Cause::InCycle { cycle: *cycle }));
            }
        }
        Err(failure) => causes.push(Cause::SelfNotValid(failure)),
    }
    if let Some(since) = approval.expires()
        && since.lapsed_by(cx.now)
    {
        causes.push(Cause::Expired { since });
    }
    Freshness::from_causes(causes)
}

/// Where the facts about one approval go as they are found: a cause, or an edit a
/// declaration kept from being one.
struct Found<'f> {
    causes: &'f mut Vec<Cause>,
    kept: &'f mut Vec<Notice>,
}

/// The causes of a valid document's own hash and of its upstreams (`pins`, what each
/// pin of `frame` comes to now), and the change of what its `Depends` links name.
fn valid_causes(
    cx: &Cx<'_>,
    doc: &Doc,
    seen: Edit<DocHash, NonEmptyVec<JudgementId>, InterpretationVersion>,
    frame: &BTreeSet<FramePin>,
    pins: Vec<(&FramePin, DocDrift<NonEmptyVec<JudgementId>, DocFailure>)>,
    standings: &BTreeMap<DocId, Standing>,
    found: Found<'_>,
) {
    let Found { causes, kept } = found;
    match seen {
        Edit::Same { .. } => {}
        Edit::Reinterpreted { changed, .. } => causes.push(Cause::SelfReinterpreted {
            pinned: changed.pinned,
            now: changed.now,
        }),
        Edit::Edited { then, now } => causes.push(Cause::SelfChanged {
            approved: then,
            now,
        }),
        Edit::KeptMeaning {
            then,
            now,
            declared,
        } => kept.push(Notice::SelfSameMeaning {
            approved: then,
            now,
            declared,
        }),
    }

    let mut lost: Vec<(&FramePin, FailureTag)> = Vec::new();
    for (pin, now) in pins {
        let found = Found {
            causes: &mut *causes,
            kept: &mut *kept,
        };
        pin_causes(cx, doc, pin, now, standings, found, &mut lost);
    }

    causes.extend(link_changes(doc, frame, &lost));
}

/// The causes the pinned artifacts of a valid document add (rule A3), and the change
/// of what its `Depends` links to artifacts name.
///
/// Only the [`ArtifactSeen`] is compared: an address in a pin is never read (A4).
/// A pin is taken by the name it is read as ([`ReadPin::read_as`]): the name it
/// wrote, or the one a declared move took it to, with the hash and state it pinned.
/// An artifact still named under the link it was pinned for is compared with what
/// is there now, unless its adapter cannot tell now (no cause: the notice
/// [`Notice::ArtifactUnknown`] says so). A link that writes a name the pin's way left
/// ([`ReadPin::left_behind`]: the name pinned, or one a chain of moves passed) is one
/// fact, [`Cause::ArtifactMoved`]. What is left, a pinned artifact the link names in
/// no way, and a name the link writes that no pin accounts for, is an
/// [`Cause::ArtifactLinksChanged`] of that link. A hash made under an older version is
/// told with its way out ([`WayOut`]), read from this build's `interpretations`.
fn artifact_causes(
    depends: &DependsNow<'_>,
    pinned: &[(ReadPin, PinNow)],
    interpretations: &Interpretations,
    found: Found<'_>,
) {
    let Found { causes: out, kept } = found;

    let mut causes = Vec::new();
    // Each pin with what it comes to and the names its way left that its link still
    // writes.
    let mut behind_of: Vec<(&ReadPin, &PinNow, Vec<&ArtifactKey>)> = Vec::new();
    for (read, now) in pinned {
        let pin = read.pin();
        let behind: Vec<&ArtifactKey> = read
            .left_behind()
            .filter(|name| depends.get(pin.link(), name).is_some())
            .collect();
        causes.extend(behind.iter().map(|written| Cause::ArtifactMoved {
            link: pin.link().clone(),
            written: (*written).clone(),
            pin: read.clone(),
        }));
        behind_of.push((read, now, behind));
        // A pin its link no longer writes is told by the change of the link's names
        // below; a name that cannot be told now is no cause (the notice says so); and
        // two hashes are compared only when they were made the same way.
        let drift = match now {
            PinNow::Written(drift) => drift,
            PinNow::NotWritten => continue,
        };
        match drift {
            ArtifactDrift::Remade { now } => causes.push(Cause::ArtifactComparisonChanged {
                pin: read.clone(),
                now: now.clone(),
            }),
            ArtifactDrift::Change(change) => match change {
                ArtifactChange::Content(Edit::Edited { now, .. }) => {
                    causes.push(Cause::ArtifactChanged {
                        pin: read.clone(),
                        now: *now,
                    });
                }
                ArtifactChange::Content(Edit::Reinterpreted { changed, .. }) => {
                    causes.push(Cause::ArtifactReinterpreted {
                        pin: read.clone(),
                        changed: *changed,
                        way_out: WayOut::of(read.read_as().space(), changed, interpretations),
                    });
                }
                ArtifactChange::Content(Edit::KeptMeaning { now, declared, .. }) => {
                    kept.push(Notice::ArtifactSameMeaning {
                        pin: read.clone(),
                        now: *now,
                        declared: declared.clone(),
                    });
                }
                ArtifactChange::Gone { .. } => {
                    causes.push(Cause::ArtifactGone { pin: read.clone() });
                }
                ArtifactChange::Arrived { now } => causes.push(Cause::ArtifactArrived {
                    pin: read.clone(),
                    now: *now,
                }),
                ArtifactChange::Content(Edit::Same { .. })
                | ArtifactChange::StillAbsent
                | ArtifactChange::Untold(_) => {}
            },
        }
    }

    let mut names: BTreeSet<&EntryName> = pinned.iter().map(|(r, _)| r.pin().link()).collect();
    names.extend(depends.links());
    for name in names {
        let is: BTreeSet<&ArtifactKey> = depends.names(name).collect();
        // What each pin of the link accounts for of what it writes now: the name it
        // is read as, and the names behind it (each an `ArtifactMoved` already). A pin
        // the link writes in no way is removed, as the name the link wrote then (the
        // name pinned), which is written now by no way of it.
        let mut accounted: BTreeSet<&ArtifactKey> = BTreeSet::new();
        let mut gone: BTreeSet<&ArtifactKey> = BTreeSet::new();
        for (read, now, behind) in behind_of.iter().filter(|(r, _, _)| r.pin().link() == name) {
            if matches!(now, PinNow::Written(_)) {
                accounted.insert(read.read_as());
            } else if behind.is_empty() {
                gone.insert(read.pin().artifact());
            }
            accounted.extend(behind.iter().copied());
        }
        let added: Vec<ArtifactKey> = is.difference(&accounted).map(|a| (*a).clone()).collect();
        let removed: Vec<ArtifactKey> = gone.into_iter().cloned().collect();
        if !added.is_empty() || !removed.is_empty() {
            causes.push(Cause::ArtifactLinksChanged {
                link: name.clone(),
                added,
                removed,
            });
        }
    }
    out.extend(causes);
}

/// The causes one pin of the frame of a valid document adds, from what its upstream
/// comes to now (`now`): it is no valid document (then that is the cause alone, and the
/// pin is `lost`), or every rule that applies to the upstream that is one.
fn pin_causes<'p>(
    cx: &Cx<'_>,
    doc: &Doc,
    pin: &'p FramePin,
    now: DocDrift<NonEmptyVec<JudgementId>, DocFailure>,
    standings: &BTreeMap<DocId, Standing>,
    found: Found<'_>,
    lost: &mut Vec<(&'p FramePin, FailureTag)>,
) {
    let Found { causes, kept } = found;
    let target = pin.target();
    match now {
        Err(failure) => {
            lost.push((pin, failure.tag()));
            causes.push(Cause::UpstreamNotValid {
                pin: pin.clone(),
                failure,
            });
        }
        Ok(edit) => {
            match edit {
                Edit::Same { .. } => {}
                Edit::Reinterpreted { changed, .. } => {
                    causes.push(Cause::UpstreamReinterpreted {
                        upstream: pin.clone(),
                        pinned: changed.pinned,
                        now: changed.now,
                    });
                }
                Edit::Edited { now, .. } => causes.push(Cause::UpstreamChanged {
                    pin: pin.clone(),
                    now,
                }),
                Edit::KeptMeaning { now, declared, .. } => {
                    kept.push(Notice::UpstreamSameMeaning {
                        pin: pin.clone(),
                        now,
                        declared,
                    });
                }
            }
            let same_cycle = cx
                .component
                .get(&target)
                .is_some_and(|c| cx.component.get(&doc.id()) == Some(c));
            causes.extend(standing_cause(pin, standings.get(&target), same_cycle));
        }
    }
}

/// What the standing of a pinned upstream makes of an approval, as
/// [`UpstreamReading::of`] reads it: the group an upstream with no approval is in; for
/// an approval, [`UpstreamStatus::Unseconded`] when its quorum is short, at any
/// freshness, and a `Via` of what it carries when it is itself stale or broken (not
/// across a cycle both are in, where no `Via` passes: the one condition of the
/// relation this adds), each that applies.
fn standing_cause(pin: &FramePin, upstream: Option<&Standing>, same_cycle: bool) -> Vec<Cause> {
    let declared = |status| Cause::UpstreamDeclared {
        pin: pin.clone(),
        status,
    };
    match upstream.map(UpstreamReading::of) {
        Some(UpstreamReading::Unapproved(unapproved)) => {
            vec![declared(UpstreamStatus::Unapproved(unapproved))]
        }
        Some(UpstreamReading::Approval { awaiting, carried }) => {
            let mut causes = Vec::new();
            if awaiting {
                causes.push(declared(UpstreamStatus::Unseconded));
            }
            if let Some(carried) = carried
                && !same_cycle
            {
                causes.push(Cause::Via {
                    pin: pin.clone(),
                    carried,
                });
            }
            causes
        }
        None => Vec::new(),
    }
}

/// The `LinksChanged` causes of a document: for each `Depends` link name (those of
/// the frame and those the document holds now), what it names now against what the
/// frame pinned.
///
/// A pinned upstream an edge rule has already said is gone, invalid or unknown is not
/// said again as removed, and a key written now that is that upstream's (the key the
/// build read it as, matched with the key the pin kept) is not said again as
/// unresolved.
fn link_changes(
    doc: &Doc,
    frame: &BTreeSet<FramePin>,
    lost: &[(&FramePin, FailureTag)],
) -> Vec<Cause> {
    let current = doc.links_of(Propagation::Depends);
    let mut names: BTreeSet<&EntryName> = frame.iter().map(FramePin::link).collect();
    names.extend(current.iter().map(|(name, _)| *name));

    names
        .into_iter()
        .filter_map(|name| {
            let states: &[LinkState] = current
                .iter()
                .find(|(n, _)| *n == name)
                .map_or(&[], |(_, states)| *states);
            link_change(name, states, frame, lost)
        })
        .collect()
}

/// The `LinksChanged` cause of one link name, when what `states` name now is not what
/// the frame pinned for it.
fn link_change(
    name: &EntryName,
    states: &[LinkState],
    frame: &BTreeSet<FramePin>,
    lost: &[(&FramePin, FailureTag)],
) -> Option<Cause> {
    let pinned: BTreeSet<DocId> = frame
        .iter()
        .filter(|p| p.link() == name)
        .map(FramePin::target)
        .collect();
    let resolved: BTreeSet<DocId> = states
        .iter()
        .filter_map(|s| match s {
            LinkState::Resolved(target) => Some(target.id()),
            LinkState::Unresolved(_) => None,
        })
        .collect();
    let lost_here: Vec<(&FramePin, FailureTag)> = lost
        .iter()
        .filter(|(p, _)| p.link() == name)
        .copied()
        .collect();

    let added: Vec<DocId> = resolved.difference(&pinned).copied().collect();
    let removed: Vec<DocId> = pinned
        .difference(&resolved)
        .filter(|t| !lost_here.iter().any(|(p, _)| p.target() == **t))
        .copied()
        .collect();
    let unresolved: Vec<UnresolvedLink> = states
        .iter()
        .filter_map(|s| match s {
            LinkState::Unresolved(u) => Some(u),
            LinkState::Resolved(_) => None,
        })
        .filter(|u| !already_said(u, &lost_here))
        .cloned()
        .collect();

    if added.is_empty() && removed.is_empty() && unresolved.is_empty() {
        return None;
    }
    Some(Cause::LinksChanged {
        link: name.clone(),
        added,
        removed,
        unresolved,
    })
}

/// Whether an edge rule has already said what an unresolved link says: the key the
/// build read the link as is a lost pin's key, or the document it names is a lost
/// pin that is invalid. Fields are compared; the written text is not read again.
fn already_said(unresolved: &UnresolvedLink, lost_here: &[(&FramePin, FailureTag)]) -> bool {
    let by_key = unresolved
        .key()
        .is_some_and(|key| lost_here.iter().any(|(p, _)| p.key() == key));
    if by_key {
        return true;
    }
    let invalid_target = |t: &DocId| {
        lost_here
            .iter()
            .any(|(p, how)| *how == FailureTag::Invalid && p.target() == *t)
    };
    match unresolved.why() {
        UnresolvedWhy::TargetInvalid(t) => invalid_target(t),
        // The writers of a key that could be told apart by their identities; a file
        // with no readable identity names no pin, so it says nothing of one.
        UnresolvedWhy::Ambiguous(collision) => collision.ids().iter().any(invalid_target),
        // As `Missing`: no file writes the key, so no pin of a document is said.
        UnresolvedWhy::NoIdentity(_)
        | UnresolvedWhy::Malformed(_)
        | UnresolvedWhy::Missing
        | UnresolvedWhy::NoBookDir(_) => false,
    }
}

/// Whether the document `id` counts for coverage: its standing
/// [stands](Standing::stands). What was decided against ([`NotStanding`]) neither
/// reaches nor is expected to be reached.
fn counted(standings: &BTreeMap<DocId, Standing>, id: DocId) -> bool {
    standings.get(&id).is_some_and(Standing::stands)
}

/// The notices of the exemptions that stand of one document from one link, as the
/// assessment of coverage read them: `Exempt`, in the place of a `NotCovered`, or
/// `ExemptionUnneeded`, each; then `ExemptionRepeated` when two or more stand. An
/// exemption that cannot be told (of an artifact, whose listing is not the whole) is
/// no notice of a document.
fn exemption_notices(group: &ExemptionGroup) -> Vec<Notice> {
    let of = group.of();
    let mut notices: Vec<Notice> = group
        .reads()
        .iter()
        .filter_map(|read| match read.reading() {
            ExemptionReading::Needed(severity) => Some(Notice::Exempt {
                book: of.book().clone(),
                link: of.link().clone(),
                severity: *severity,
                exemption: read.id(),
            }),
            ExemptionReading::Unneeded(why) => Some(Notice::ExemptionUnneeded {
                book: of.book().clone(),
                link: of.link().clone(),
                exemption: read.id(),
                why: why.clone(),
            }),
            ExemptionReading::CannotTell(_) => None,
        })
        .collect();
    if let Some(repeated) = group.repeated() {
        notices.push(Notice::ExemptionRepeated {
            book: of.book().clone(),
            link: of.link().clone(),
            exemptions: repeated.clone(),
        });
    }
    notices
}

/// The notices of the valid documents, and those of the exemptions. They change no
/// freshness.
///
/// What the covering links expect and do not reach, and what each exemption reads as,
/// is decided once, by [`coverage::assess`](super::coverage::assess); the notices
/// about it are made from that answer, not decided again.
///
/// | case | notice |
/// |---|---|
/// | an `Informs` link names a document whose standing is not `Approved(Fresh)` | `InformsNotFresh` |
/// | a link of any meaning cannot be followed, but a `Depends` link of an approved document | `LinkUnresolved` (and a `LinkFault`) |
/// | a `Depends` link of an approved document cannot be followed | none: its cause says it (and a `LinkFault`) |
/// | a pinned upstream's causes include `Expired` | `UpstreamExpired` |
/// | a `Replaces` link that resolves | none |
/// | a gap of the assessment of coverage at a document: a document no decision went against, of a book a covering link points into, that no such document reaches through it, and that no exemption exempts from it | `NotCovered` |
/// | an exemption that stands, of a document a covering link does not reach | `Exempt` (see `exemption_notices`) |
/// | an exemption that stands and is not needed now | `ExemptionUnneeded` (see `exemption_notices`) |
/// | two or more exemptions that stand of one document from one link, after their own notices | `ExemptionRepeated` |
/// | a document no decision went against whose link to artifacts writes a name with nothing there | `ArtifactAbsent` |
/// | a document no decision went against whose link to artifacts writes a name its adapter cannot tell about now, pinned or not | `ArtifactUnknown` |
///
/// They are given whatever the document's own standing is, except `NotCovered`,
/// `ArtifactAbsent` and `ArtifactUnknown`: a document decided against
/// ([`NotStanding`]) is not expected to be reached, nor its evidence to be kept. To
/// them are added, first, the notices of an approval's edits that a declaration kept
/// from being causes (`SelfSameMeaning`, `UpstreamSameMeaning`,
/// `ArtifactSameMeaning`): those are made where the hashes are compared, so only an
/// approved document has them.
///
/// It is also the only maker of a [`LinkFault`]: one walk of [`Doc::unresolved_links`]
/// for every valid document, whatever its standing and the link's meaning. The strength
/// is [`Propagation::when_unresolved`]'s, whether it counts is [`Decided::counted`]'s
/// (the one rule of which documents count), and where the row says it is chosen from
/// the standing and the meaning alone: an approved document's `Depends` link is told by
/// its cause and makes no notice ([`RowTeller::Cause`]); every other is a
/// [`Notice::LinkUnresolved`].
fn collect_notices(
    cx: &Cx<'_>,
    standings: &BTreeMap<DocId, Standing>,
    statuses: &BTreeMap<DocId, DeclaredStatus>,
    mut same_meaning: BTreeMap<DocId, Vec<Notice>>,
    cover: &CoverAssessment,
) -> Noticed {
    let mut all: BTreeMap<DocId, Vec<Notice>> = BTreeMap::new();
    let mut link_faults: Vec<ToldFault> = Vec::new();
    let pending = Standing::Pending;
    // The exemptions of documents that stand, each told from its reading; those of a
    // document with a valid file that a covering link expects are told in the place
    // of the `NotCovered` they take, the rest after every document. Two or more of
    // one document and link are told as repeated, after their readings.
    let mut exemptions: BTreeMap<(DocId, BookName, EntryName), Vec<Notice>> = BTreeMap::new();
    for group in cover.exemptions() {
        let of = group.of();
        if let Some(doc) = of.doc() {
            exemptions.insert(
                (doc, of.book().clone(), of.link().clone()),
                exemption_notices(group),
            );
        }
    }
    for doc in cx.shelf.docs().values() {
        let mut notices = same_meaning.remove(&doc.id()).unwrap_or_default();
        if counted(standings, doc.id()) {
            for expecting in cover.expected_of(doc.id()) {
                let at = (doc.id(), expecting.book().clone(), expecting.link().clone());
                if let Some(gap) = cover.gap_of(
                    &CoverTarget::Doc(doc.id()),
                    expecting.book(),
                    expecting.link(),
                ) {
                    notices.push(Notice::NotCovered {
                        book: gap.book().clone(),
                        link: gap.link().clone(),
                        severity: gap.severity(),
                    });
                }
                notices.extend(exemptions.remove(&at).unwrap_or_default());
            }
            for (link, artifact) in doc.absent_artifacts() {
                notices.push(Notice::ArtifactAbsent {
                    link: link.clone(),
                    artifact: artifact.clone(),
                });
            }
            for (link, artifact, why) in doc.unknown_artifacts() {
                notices.push(Notice::ArtifactUnknown {
                    link: link.clone(),
                    artifact: artifact.clone(),
                    why: why.clone(),
                });
            }
        }
        for (link, states) in doc.links_of(Propagation::Informs) {
            for state in states {
                if let LinkState::Resolved(target) = state {
                    let standing = standings.get(&target.id()).map(Standing::kind);
                    if let Some(standing) = standing
                        && standing != StandingKind::Approved(FreshnessLevel::Fresh)
                    {
                        notices.push(Notice::InformsNotFresh {
                            link: link.clone(),
                            target: target.id(),
                            standing,
                        });
                    }
                }
            }
        }
        let standing = standings.get(&doc.id()).unwrap_or(&pending);
        for at in doc.unresolved_links() {
            let count = match Decided::from(standing).counted() {
                Counted::Counts => LinkFaultCount::Fails(at.means.when_unresolved()),
                Counted::Aside(how) => LinkFaultCount::Aside(how),
            };
            let row = match (standing, at.means) {
                (Standing::Approved { .. }, Propagation::Depends) => RowTeller::Cause,
                _ => RowTeller::Notice,
            };
            let fault = LinkFault {
                link: at.link.clone(),
                means: at.means,
                unresolved: at.unresolved.clone(),
                count,
            };
            if row == RowTeller::Notice {
                notices.push(Notice::LinkUnresolved(fault.clone()));
            }
            link_faults.push(ToldFault {
                doc: doc.id(),
                fault,
                row,
            });
        }
        if let Some(DeclaredStatus::Approved(approval)) = statuses.get(&doc.id()) {
            for pin in approval.frame() {
                if let Some(Freshness::Degraded(degradation)) =
                    standings.get(&pin.target()).and_then(Standing::freshness)
                {
                    notices.extend(degradation.causes().iter().filter_map(|cause| match cause {
                        Cause::Expired { since } => Some(Notice::UpstreamExpired {
                            pin: pin.clone(),
                            since: *since,
                        }),
                        _ => None,
                    }));
                }
            }
        }
        if !notices.is_empty() {
            all.insert(doc.id(), notices);
        }
    }
    // The exemptions of no expectation now: every one is unneeded, of a document
    // whose file is valid or not.
    for ((doc, _, _), read) in exemptions {
        all.entry(doc).or_default().extend(read);
    }
    Noticed {
        notices: all,
        link_faults,
    }
}

/// What [`collect_notices`] made: the notices of every document, and the link faults.
struct Noticed {
    notices: BTreeMap<DocId, Vec<Notice>>,
    link_faults: Vec<ToldFault>,
}

/// [`assess`] for a test that reads no cover of artifacts: [`Listings::NotAsked`], as
/// every command that does not ask the adapters for names passes it.
#[cfg(test)]
pub(crate) fn assess_unasked(shelf: &Shelf, ledger: &Ledger, now: JudgedAt) -> Assessment {
    assess(shelf, ledger, now, &Listings::NotAsked)
}

#[cfg(test)]
mod absent_tests;
#[cfg(test)]
mod artifact_tests;
#[cfg(test)]
mod comparison_tests;
#[cfg(test)]
mod cover_tests;
#[cfg(test)]
mod exempt_tests;
#[cfg(test)]
mod moved_tests;
#[cfg(test)]
mod notice_tests;
#[cfg(test)]
mod origin_tests;
#[cfg(test)]
mod quorum_tests;
#[cfg(test)]
mod same_meaning_tests;
#[cfg(test)]
mod severity_tests;
#[cfg(test)]
mod successor_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod upstream_tests;
