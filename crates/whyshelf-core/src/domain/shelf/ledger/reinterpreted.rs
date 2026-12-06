//! Declarations that the hashes an approval pinned hold under a later version of
//! whyshelf's interpretation: [`Reinterpreted`], and the one rule of which version a pin
//! is read as made under ([`ApprovalView::effective_interpretation`]).
//!
//! A pin keeps the version of the interpretation its hash was made under
//! ([`InterpretationVersion`] for a document, [`ArtifactInterpretation`] for an
//! artifact). When whyshelf's rule changes and the hash it makes now is still the one
//! pinned, the pin is fresh ([`Edit::Same`](super::super::drift::Edit::Same), older),
//! but a later edit of it would be told as a change of the rule. `judge reinterpret`
//! raises such pins: one declaration for each approval, naming each pin raised with the
//! version it was read as and the version of this build. The approval is not written
//! again, so who made it, why, when it lapses, who read it and how many did are as they
//! were; nothing here is a judgement of the content.
//!
//! The version a pin is read as made under is its own, then raised by each declaration
//! about it that is not revoked, in the order of the records, whose `from` is the
//! version it is read as so far (a chain 1 → 2 → 3 is read to its end). A declaration
//! of a step an earlier one already made (the same `from` and `to`, as two branches
//! that each declared it leave once merged) raises nothing more and is no problem. Any
//! other declaration whose `from` is not that version raises nothing, and is a
//! [`LedgerProblem::NotReinterpreted`](super::LedgerProblem::NotReinterpreted) that
//! `check` tells.
//!
//! ```text
//!   pin (version written, 1 when none) ─► Reinterpreted (from 1, to 2) ─► Reinterpreted (from 2, to 3)
//!                                         in the order of the records      ─► read as made under 3
//! ```
//!
//! A step that raises the version of an artifact pin's space may change its hash: the
//! space reads the content otherwise. Such a step needs, beside its declaration, a
//! record of what the hash is under the version raised to ([`ReinterpretedHashes`],
//! written in the same run, before the declaration), and applies only when the pair is
//! whole ([`Ledger::raised_step`](super::Ledger::raised_step)). The walk that reads the
//! version reads the hash and the address with it
//! ([`ApprovalView::effective_artifact`]): the hash the record gives under the version
//! raised to, or the pin's own when the record says it is the one pinned. Every
//! other step applies by its declaration alone, with the hash the same.

use crate::domain::actor::{Actor, Attribution};
use crate::domain::id::DocId;
use crate::domain::nonempty::{NonBlank, NonEmptyVec};

use super::super::artifact::{
    ArtifactHash, ArtifactInterpretation, ArtifactKey, ContentAddress, InterpretationVersion,
};
use super::super::drift::{Interpretation, InterpretationCheck, interpretation_of};
use super::super::schema::EntryName;
use super::{
    ApprovalView, ArtifactPin, FramePin, JudgedAt, JudgementId, NameForm, PinnedArtifact,
    RaisedStep, RecordOrder,
};

/// One pin of an approval a declaration raises, with the version it was read as made
/// under (`from`) and the one it is read as made under after (`to`), later than
/// `from`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PinReinterpretation {
    /// The approved document's own hash.
    Own {
        /// The version it was read as made under.
        from: InterpretationVersion,
        /// The version it is read as made under after.
        to: InterpretationVersion,
    },
    /// An upstream, by its link and its identity.
    Upstream {
        /// The link of the approved document the pin was taken for.
        link: EntryName,
        /// The upstream.
        target: DocId,
        /// The version it was read as made under.
        from: InterpretationVersion,
        /// The version it is read as made under after.
        to: InterpretationVersion,
    },
    /// An artifact, by its link and its space and name as the approval's record wrote
    /// them (in the form the record wrote them).
    Artifact {
        /// The link of the approved document the pin was taken for.
        link: EntryName,
        /// The space and the name, as the pin wrote them.
        artifact: ArtifactKey,
        /// How the approval's record wrote the name, kept so the declaration is written
        /// the same way.
        form: NameForm,
        /// The versions it was read as made under.
        from: ArtifactInterpretation,
        /// The versions it is read as made under after.
        to: ArtifactInterpretation,
    },
}

/// Why a declaration of a reinterpretation cannot be made.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ReinterpretedProblem {
    /// A pin whose `to` is not later than its `from` (for an artifact, not later in one
    /// of its versions and earlier in none): it raises nothing.
    #[error(
        "a pin of a declaration of a reinterpretation is not raised: its `to` is not later than its `from`"
    )]
    NotRaised,
    /// A pin named twice.
    #[error("a declaration of a reinterpretation names one pin twice")]
    PinTwice,
}

/// A declaration that the hashes of some pins of one approval hold under later
/// versions of the interpretation (see the module page).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reinterpreted {
    pub(super) id: JudgementId,
    pub(super) approval: JudgementId,
    pub(super) pins: NonEmptyVec<PinReinterpretation>,
    pub(super) by: Attribution,
    pub(super) at: JudgedAt,
    pub(super) reason: NonBlank,
}

impl PinReinterpretation {
    /// Whether it raises its pin: `to` is later than `from`, as [`interpretation_of`]
    /// reads the two (`from` is older).
    fn raises(&self) -> bool {
        fn older<I: Interpretation>(from: I, to: I) -> bool {
            matches!(interpretation_of(from, to), InterpretationCheck::Older(_))
        }
        match self {
            Self::Own { from, to } | Self::Upstream { from, to, .. } => older(*from, *to),
            Self::Artifact { from, to, .. } => older(*from, *to),
        }
    }

    /// Which pin it names, apart from the versions.
    fn pin(&self) -> (Option<&EntryName>, Option<DocId>, Option<&ArtifactKey>) {
        match self {
            Self::Own { .. } => (None, None, None),
            Self::Upstream { link, target, .. } => (Some(link), Some(*target), None),
            Self::Artifact { link, artifact, .. } => (Some(link), None, Some(artifact)),
        }
    }
}

impl Reinterpreted {
    /// A declaration of a reinterpretation of pins of the approval `approval`. Each pin
    /// is raised, and named once.
    pub fn new(
        id: JudgementId,
        approval: JudgementId,
        pins: NonEmptyVec<PinReinterpretation>,
        by: Attribution,
        at: JudgedAt,
        reason: NonBlank,
    ) -> Result<Self, ReinterpretedProblem> {
        if !pins.iter().all(PinReinterpretation::raises) {
            return Err(ReinterpretedProblem::NotRaised);
        }
        let named: Vec<_> = pins.iter().map(PinReinterpretation::pin).collect();
        if named
            .iter()
            .enumerate()
            .any(|(i, pin)| named[..i].contains(pin))
        {
            return Err(ReinterpretedProblem::PinTwice);
        }
        Ok(Self {
            id,
            approval,
            pins,
            by,
            at,
            reason,
        })
    }

    /// The identity of the record.
    pub fn id(&self) -> JudgementId {
        self.id
    }

    /// The approval whose pins it raises.
    pub fn approval(&self) -> JudgementId {
        self.approval
    }

    /// The pins it raises.
    pub fn pins(&self) -> &NonEmptyVec<PinReinterpretation> {
        &self.pins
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

    /// Where it is in the order of the records.
    pub(super) fn order(&self) -> RecordOrder {
        RecordOrder::of(self.at, self.id)
    }
}

impl PinReinterpretation {
    /// Whether it raises the version of an artifact pin's space: the one kind of step
    /// that needs a record of its hashes beside its declaration, as the space reads the
    /// content otherwise under the version it raises to.
    pub fn raises_space(&self) -> bool {
        match self {
            Self::Artifact { from, to, .. } => from.space < to.space,
            Self::Own { .. } | Self::Upstream { .. } => false,
        }
    }
}

/// What the hash of an artifact pin is under the version of its space a declaration
/// raises it to, as the record of the hashes of that declaration says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RaisedHash {
    /// The hash the pin has is its hash under the version raised to.
    Pinned,
    /// The hash, and where its content can be read back, under the version raised to.
    Now {
        /// The hash.
        hash: ArtifactHash,
        /// Where the content it was made of can be read back, when the reading said.
        address: Option<ContentAddress>,
    },
}

/// One entry of a record of the hashes of a reinterpretation: an artifact pin, by its
/// link and its space and name (in the form the approval's record wrote them), and
/// what its hash is under the version of its space raised to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RaisedEntry {
    pub(super) link: EntryName,
    pub(super) artifact: ArtifactKey,
    pub(super) form: NameForm,
    pub(super) hash: RaisedHash,
}

impl RaisedEntry {
    /// The link of the approved document the pin was taken for.
    pub fn link(&self) -> &EntryName {
        &self.link
    }

    /// The space and the name, as the pin wrote them.
    pub fn artifact(&self) -> &ArtifactKey {
        &self.artifact
    }

    /// What the hash is under the version raised to.
    pub fn hash(&self) -> &RaisedHash {
        &self.hash
    }
}

/// The record of the hashes of one declaration of a reinterpretation (see the module
/// page): for each artifact pin whose space the declaration raises, what its hash is
/// under the version raised to. It names the declaration and its approval; it judges
/// nothing of the content, and a declaration it is not paired with uses none of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReinterpretedHashes {
    pub(super) id: JudgementId,
    pub(super) declaration: JudgementId,
    pub(super) approval: JudgementId,
    pub(super) pins: NonEmptyVec<RaisedEntry>,
    pub(super) by: Attribution,
    pub(super) at: JudgedAt,
    pub(super) reason: NonBlank,
}

impl ReinterpretedHashes {
    /// The identity of the record.
    pub fn id(&self) -> JudgementId {
        self.id
    }

    /// The declaration whose hashes it holds.
    pub fn declaration(&self) -> JudgementId {
        self.declaration
    }

    /// The approval of that declaration.
    pub fn approval(&self) -> JudgementId {
        self.approval
    }

    /// Its entries, one for each pin, in the order of the declaration's pins.
    pub fn pins(&self) -> &NonEmptyVec<RaisedEntry> {
        &self.pins
    }

    /// Who wrote it.
    pub fn actor(&self) -> &Actor {
        self.by.actor()
    }

    /// Who wrote it, and who ran the command when it was another.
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

    /// Where it is in the order of the records.
    pub(super) fn order(&self) -> RecordOrder {
        RecordOrder::of(self.at, self.id)
    }
}

/// The versions, the hash and the address an artifact pin is read with now: what the
/// walk of the declarations of its approval makes of it
/// ([`ApprovalView::effective_artifact`]), the one maker. Every reader of a pin's hash
/// or address reads it from here ([`ReadPin::seen`](super::ReadPin::seen)); the record
/// of the approval keeps what it wrote.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EffectiveArtifact {
    version: ArtifactInterpretation,
    seen: PinnedArtifact,
}

impl EffectiveArtifact {
    /// The versions the pin is read as made under.
    pub fn version(&self) -> ArtifactInterpretation {
        self.version
    }

    /// What the pin is read as having seen: its hash and address under those versions,
    /// or nothing there.
    pub fn seen(&self) -> &PinnedArtifact {
        &self.seen
    }
}

/// A pin of an approval, as a declaration of a reinterpretation names it: the
/// approved document's own hash ([`OwnPin`]), an upstream ([`FramePin`]) or an artifact
/// ([`ArtifactPin`]), each with the kind of its versions.
pub trait ReinterpretablePin: sealed::Sealed + Copy {
    /// The kind of its versions.
    type Version: Interpretation;

    /// The version the approval's record wrote for it.
    fn written(self, approval: &ApprovalView<'_>) -> Self::Version;

    /// The versions `declared` raises it from and to, when it names this pin.
    fn raised_by(self, declared: &PinReinterpretation) -> Option<(Self::Version, Self::Version)>;
}

mod sealed {
    pub trait Sealed {}
    impl Sealed for super::OwnPin {}
    impl Sealed for &super::FramePin {}
    impl Sealed for &super::ArtifactPin {}
}

/// The approved document's own hash, as a pin of its approval.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnPin;

impl ReinterpretablePin for OwnPin {
    type Version = InterpretationVersion;

    fn written(self, approval: &ApprovalView<'_>) -> InterpretationVersion {
        approval.interpretation()
    }

    fn raised_by(
        self,
        declared: &PinReinterpretation,
    ) -> Option<(InterpretationVersion, InterpretationVersion)> {
        match declared {
            PinReinterpretation::Own { from, to } => Some((*from, *to)),
            PinReinterpretation::Upstream { .. } | PinReinterpretation::Artifact { .. } => None,
        }
    }
}

impl ReinterpretablePin for &FramePin {
    type Version = InterpretationVersion;

    fn written(self, approval: &ApprovalView<'_>) -> InterpretationVersion {
        approval.interpretation()
    }

    fn raised_by(
        self,
        declared: &PinReinterpretation,
    ) -> Option<(InterpretationVersion, InterpretationVersion)> {
        match declared {
            PinReinterpretation::Upstream {
                link,
                target,
                from,
                to,
            } if link == self.link() && *target == self.target() => Some((*from, *to)),
            PinReinterpretation::Own { .. }
            | PinReinterpretation::Upstream { .. }
            | PinReinterpretation::Artifact { .. } => None,
        }
    }
}

impl ReinterpretablePin for &ArtifactPin {
    type Version = ArtifactInterpretation;

    fn written(self, _: &ApprovalView<'_>) -> ArtifactInterpretation {
        self.interpretation
    }

    fn raised_by(
        self,
        declared: &PinReinterpretation,
    ) -> Option<(ArtifactInterpretation, ArtifactInterpretation)> {
        match declared {
            PinReinterpretation::Artifact {
                link,
                artifact,
                from,
                to,
                ..
            } if *link == self.link && *artifact == self.artifact => Some((*from, *to)),
            PinReinterpretation::Own { .. }
            | PinReinterpretation::Upstream { .. }
            | PinReinterpretation::Artifact { .. } => None,
        }
    }
}

/// Where one pin of a declaration is: the record and the place of the pin in it.
pub(super) type DeclaredPin = (JudgementId, usize);

/// What the walk of one pin found: the version it is read as made under, the pins of
/// the declarations it read on the way (none of them a problem), and the hash and
/// address the last step that raised its space with a hash of its own gave it.
pub(super) struct Walked<V> {
    pub(super) version: V,
    pub(super) applied: Vec<DeclaredPin>,
    raised: Option<PinnedArtifact>,
}

impl ApprovalView<'_> {
    /// The version `pin` (a pin of this approval) is read as made under: its own,
    /// raised by each declaration of a reinterpretation of this approval, not revoked,
    /// in the order of the records, whose `from` is the version it is read as so far;
    /// a step that raises an artifact's space only when its pair is whole
    /// ([`Ledger::raised_step`](super::Ledger::raised_step)). The one place it is
    /// decided: what a pin comes to now, what `diff` compares, and what the load refuses
    /// as newer than this build all read it.
    pub fn effective_interpretation<P: ReinterpretablePin>(&self, pin: P) -> P::Version {
        self.walk(pin).version
    }

    /// The versions, the hash and the address the artifact pin `pin` (a pin of this
    /// approval) is read with: the walk of [`ApprovalView::effective_interpretation`],
    /// with the hash and address of the last step whose record gives one under the
    /// version raised to (never the address of an earlier version with that hash), else
    /// the pin's own.
    pub fn effective_artifact(&self, pin: &ArtifactPin) -> EffectiveArtifact {
        let walked = self.walk(pin);
        EffectiveArtifact {
            version: walked.version,
            seen: walked.raised.unwrap_or_else(|| pin.seen.clone()),
        }
    }

    /// The walk of [`ApprovalView::effective_interpretation`], with the pins of the
    /// declarations read on the way and the hash a paired step gave.
    pub(super) fn walk<P: ReinterpretablePin>(&self, pin: P) -> Walked<P::Version> {
        let mut version = pin.written(self);
        let mut applied = Vec::new();
        let mut raised = None;
        let mut steps: Vec<(P::Version, P::Version)> = Vec::new();
        for declared in self.ledger.reinterpretations_of(self.judgement()) {
            for (at, named) in declared.pins.iter().enumerate() {
                let Some((from, to)) = pin.raised_by(named) else {
                    continue;
                };
                if from == version {
                    match self.ledger.raised_step(self.judgement(), named) {
                        // A step of its declaration alone.
                        None => {}
                        Some(RaisedStep::Applied { hash, .. }) => match hash {
                            RaisedHash::Now { hash, address } => {
                                raised = Some(PinnedArtifact::Present {
                                    hash: *hash,
                                    address: address.clone(),
                                });
                            }
                            RaisedHash::Pinned => {}
                        },
                        // No declaration of the step is whole: it does not apply, and
                        // `check` warns of it; it is no problem of the ledger.
                        Some(RaisedStep::NotApplied { .. }) => {
                            applied.push((declared.id, at));
                            continue;
                        }
                    }
                    version = to;
                    steps.push((from, to));
                    applied.push((declared.id, at));
                } else if steps.contains(&(from, to)) {
                    // The same step declared again (two branches that each ran
                    // `judge reinterpret`, merged): it raises nothing more and is no problem.
                    applied.push((declared.id, at));
                }
            }
        }
        Walked {
            version,
            applied,
            raised,
        }
    }
}
