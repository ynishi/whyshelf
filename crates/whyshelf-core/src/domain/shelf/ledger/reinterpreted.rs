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

use crate::domain::actor::{Actor, Attribution};
use crate::domain::id::DocId;
use crate::domain::nonempty::{NonBlank, NonEmptyVec};

use super::super::artifact::{ArtifactInterpretation, ArtifactKey, InterpretationVersion};
use super::super::drift::{Interpretation, InterpretationCheck, interpretation_of};
use super::super::schema::EntryName;
use super::{ApprovalView, ArtifactPin, FramePin, JudgedAt, JudgementId, NameForm, RecordOrder};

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

impl ApprovalView<'_> {
    /// The version `pin` (a pin of this approval) is read as made under: its own,
    /// raised by each declaration of a reinterpretation of this approval, not revoked,
    /// in the order of the records, whose `from` is the version it is read as so far.
    /// The one place it is decided: what a pin comes to now, what `diff` compares, and
    /// what the load refuses as newer than this build all read it.
    pub fn effective_interpretation<P: ReinterpretablePin>(&self, pin: P) -> P::Version {
        self.walk(pin).0
    }

    /// The walk of [`ApprovalView::effective_interpretation`], with the pins of the
    /// declarations that raised the pin on the way.
    pub(super) fn walk<P: ReinterpretablePin>(&self, pin: P) -> (P::Version, Vec<DeclaredPin>) {
        let mut version = pin.written(self);
        let mut applied = Vec::new();
        let mut steps: Vec<(P::Version, P::Version)> = Vec::new();
        for declared in self.ledger.reinterpretations_of(self.judgement()) {
            for (at, named) in declared.pins.iter().enumerate() {
                let Some((from, to)) = pin.raised_by(named) else {
                    continue;
                };
                if from == version {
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
        (version, applied)
    }
}
