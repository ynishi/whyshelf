//! What a pinned content comes to now: the one place the hash an approval pinned and
//! what is there now are told the same, edited, edited and kept in its meaning, or
//! made under another version of whyshelf's interpretation, and for an artifact, gone,
//! arrived, still absent, not told now, or remade by another comparison.
//!
//! There are two kinds of content, a document's and an artifact's, and one place for
//! each: [`DocDrift`] for a document (the approved one, or an upstream, alike) and
//! [`ArtifactChange`] for an artifact. Which role a content has in an approval, and the
//! words of what it came to, are its readers': freshness makes causes and notices of
//! it, and `diff` shows it.
//!
//! ```text
//!   the hash pinned ──┐
//!   the versions ─────┤ (the pin's, as the ledger reads it; this build's: Interpretations)
//!   what is there now ┼─► Edit: Same | Reinterpreted | Edited | KeptMeaning
//!   the declarations ─┘      │
//!                            ├─► DocDrift       (a document, or why it is no valid document)
//!                            └─► ArtifactChange (Content | Gone | Arrived | StillAbsent | Untold)
//!                                  under ArtifactDrift (Remade | Change)
//! ```
//!
//! The order of the questions, for an artifact: what is there now cannot be told
//! (`Untold`); gone or arrived; remade by another comparison (`Remade`); then the
//! versions; then the declarations (`KeptMeaning`) or an edit. A document asks the last
//! two. Two hashes that are the same are the same, whatever the versions
//! (`Same`, which carries what the versions came to); two that differ under a pin made
//! by an older version are [`Edit::Reinterpreted`], whatever a declaration says: a
//! reading compares with this build's rule alone, so whether the content changed too
//! cannot be told here. An earlier version a space keeps is read by `judge reinterpret`
//! alone, which sets the pinned hash beside what that version makes of the content now
//! (`earlier_check`, whose answer is an [`EarlierCheck`]).
//!
//! # Versions of the interpretation
//!
//! A hash is made by a rule of whyshelf's, the *interpretation*, and each owner of
//! such a rule has a version ([`InterpretationVersion`]): a document
//! ([`DOC_INTERPRETATION`]), a comparison
//! ([`Comparison::interpretation`]) and a space (its adapter's). A pin of an artifact
//! is made by two of them ([`ArtifactInterpretation`]). Two versions are compared in
//! one place, [`interpretation_of`], by drift and by the load that refuses a version
//! newer than this build knows, and nowhere else: what it says
//! ([`InterpretationCheck`]) is read, never made again. The version a pin is read
//! with is the ledger's to say (a declaration may raise it) and is handed in as a
//! value; this build's versions are [`Interpretations`].
//!
//! It asks nothing: what is there now, and which declarations join two hashes, are
//! handed in. The evidence that a declaration joins them is the caller's `D`, and a
//! caller that asks no declaration (`diff`) says so with
//! [`Infallible`](std::convert::Infallible), so that it can hold no
//! [`Edit::KeptMeaning`]. Why a document is not valid now is the caller's `F`, carried
//! as it is.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt;

use super::artifact::{
    ArtifactHash, ArtifactInterpretation, ArtifactSeen, Comparison, InterpretationVersion,
    KeptInterpretations, Space, Untold,
};
use super::doc::{DOC_INTERPRETATION, DocHash};

/// A version of one owner's interpretation a pin was made under, beside the one this
/// build has: older or newer, as [`InterpretationCheck`] says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VersionChange {
    /// The version the pin was made under.
    pub pinned: InterpretationVersion,
    /// The version this build has.
    pub now: InterpretationVersion,
}

/// Which owners of the interpretation of an artifact pin are of another version now
/// than the pin was made under: its space's, its comparison's, or both (so that one
/// is not lost when both are).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ArtifactReinterpretation {
    /// What the adapter of the space takes out of what it reads.
    Space(VersionChange),
    /// How the comparison counts it.
    Comparison(VersionChange),
    /// Both.
    Both {
        /// The space's.
        space: VersionChange,
        /// The comparison's.
        comparison: VersionChange,
    },
}

/// What the version a pin was made under comes to beside the one this build has: the
/// same, older (this build has another rule, and its hash may differ for that alone),
/// or newer (made by a later build; this one does not know its rule). `C` says which
/// versions, by the kind of content: [`VersionChange`] for a document,
/// [`ArtifactReinterpretation`] for an artifact.
///
/// Made only by [`interpretation_of`]; read, never made again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InterpretationCheck<C> {
    /// The pin was made under the versions this build has.
    Current,
    /// The pin was made under older versions, and none newer.
    Older(C),
    /// The pin was made under a version newer than this build knows (only those).
    Newer(C),
}

/// What the version of a document's pin comes to.
pub type DocInterpretationCheck = InterpretationCheck<VersionChange>;

/// What the versions of an artifact's pin come to.
pub type ArtifactInterpretationCheck = InterpretationCheck<ArtifactReinterpretation>;

/// The versions a kind of content is made under: [`InterpretationVersion`] for a
/// document, [`ArtifactInterpretation`] for an artifact. Its `Change` says which of its
/// versions differ, and its `check` is what [`interpretation_of`] reads; nothing else
/// calls it.
pub trait Interpretation: Copy + Eq + fmt::Debug {
    /// Which versions differ, as [`InterpretationCheck`] carries them.
    type Change: Copy + Eq + fmt::Debug;

    /// What `pinned` comes to beside `now`. Read through [`interpretation_of`].
    fn check(pinned: Self, now: Self) -> InterpretationCheck<Self::Change>;
}

impl Interpretation for InterpretationVersion {
    type Change = VersionChange;

    fn check(pinned: Self, now: Self) -> DocInterpretationCheck {
        let change = VersionChange { pinned, now };
        match pinned.cmp(&now) {
            Ordering::Equal => InterpretationCheck::Current,
            Ordering::Less => InterpretationCheck::Older(change),
            Ordering::Greater => InterpretationCheck::Newer(change),
        }
    }
}

impl Interpretation for ArtifactInterpretation {
    type Change = ArtifactReinterpretation;

    /// Each owner is compared as a document's version is, and the two are put
    /// together: newer when either is (with those that are), else older when either
    /// is (with those that are).
    fn check(pinned: Self, now: Self) -> ArtifactInterpretationCheck {
        let space = InterpretationVersion::check(pinned.space, now.space);
        let comparison = InterpretationVersion::check(pinned.comparison, now.comparison);
        let of = |space: Option<VersionChange>, comparison: Option<VersionChange>| match (
            space, comparison,
        ) {
            (Some(space), Some(comparison)) => {
                Some(ArtifactReinterpretation::Both { space, comparison })
            }
            (Some(space), None) => Some(ArtifactReinterpretation::Space(space)),
            (None, Some(comparison)) => Some(ArtifactReinterpretation::Comparison(comparison)),
            (None, None) => None,
        };
        let newer = |check: DocInterpretationCheck| match check {
            InterpretationCheck::Newer(change) => Some(change),
            InterpretationCheck::Current | InterpretationCheck::Older(_) => None,
        };
        let older = |check: DocInterpretationCheck| match check {
            InterpretationCheck::Older(change) => Some(change),
            InterpretationCheck::Current | InterpretationCheck::Newer(_) => None,
        };
        if let Some(change) = of(newer(space), newer(comparison)) {
            return InterpretationCheck::Newer(change);
        }
        match of(older(space), older(comparison)) {
            Some(change) => InterpretationCheck::Older(change),
            None => InterpretationCheck::Current,
        }
    }
}

/// What the versions a pin was made under (`pinned`) come to beside this build's
/// (`now`): the one comparison of two versions, read by drift and by the load that
/// refuses a version this build does not know.
pub fn interpretation_of<I: Interpretation>(pinned: I, now: I) -> InterpretationCheck<I::Change> {
    I::check(pinned, now)
}

/// The versions of the interpretation this build has: the document's, and the one of
/// each space an adapter offers (each adapter says its own), with the earlier versions
/// each space keeps. A comparison's version is [`Comparison::interpretation`]'s.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interpretations {
    doc: InterpretationVersion,
    spaces: BTreeMap<Space, InterpretationVersion>,
    kept: KeptInterpretations,
}

impl Default for Interpretations {
    /// The document's version, and no space.
    fn default() -> Self {
        Self::new(BTreeMap::new(), KeptInterpretations::new())
    }
}

impl Interpretations {
    /// The versions of this build: [`DOC_INTERPRETATION`], and the version of each
    /// space as its adapter says it, with the earlier versions each space keeps (values,
    /// no I/O: what the adapters declare).
    pub fn new(spaces: BTreeMap<Space, InterpretationVersion>, kept: KeptInterpretations) -> Self {
        Self {
            doc: DOC_INTERPRETATION,
            spaces,
            kept,
        }
    }

    /// Whether `space` keeps the earlier version `version` of its interpretation: what
    /// `WayOut::of` reads, and nothing else.
    fn keeps(&self, space: &Space, version: InterpretationVersion) -> bool {
        self.kept.keeps(space, version)
    }

    /// The earlier versions each space keeps.
    pub fn kept(&self) -> &KeptInterpretations {
        &self.kept
    }

    /// The same, with another version of a document: for a test of what an older or a
    /// newer pin of a document comes to.
    #[cfg(test)]
    pub(crate) fn with_doc(self, doc: InterpretationVersion) -> Self {
        Self { doc, ..self }
    }

    /// The version of a document's interpretation.
    pub fn doc(&self) -> InterpretationVersion {
        self.doc
    }

    /// The version of the space `space`, when an adapter offers it.
    pub fn space(&self, space: &Space) -> Option<InterpretationVersion> {
        self.spaces.get(space).copied()
    }

    /// The versions a hash of an artifact of `space` made by `comparison` is made
    /// under now; none when no adapter offers the space (what is there then cannot be
    /// told, and no version is compared).
    pub fn artifact(
        &self,
        space: &Space,
        comparison: &Comparison,
    ) -> Option<ArtifactInterpretation> {
        self.space(space).map(|space| ArtifactInterpretation {
            space,
            comparison: comparison.interpretation(),
        })
    }
}

/// How a pin whose hash was made under an older version of whyshelf's interpretation
/// is taken out of stale, from whether the space keeps the version the pin was made
/// under: decided in one place (`WayOut::of`), and carried by the cause of stale, the
/// refusal of `judge same` and the raise of `judge reinterpret`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WayOut {
    /// The space keeps the version the pin was made under: `judge reinterpret` checks it.
    Reinterpret,
    /// It does not, or the comparison changed: read the content and approve it again.
    ApproveAgain,
}

impl WayOut {
    /// The way out of a pin of `space` whose versions `changed`:
    /// [`WayOut::Reinterpret`] when only its space's version changed and
    /// `interpretations` keeps the one it was made under, else [`WayOut::ApproveAgain`].
    /// The one place it is decided.
    pub(in crate::domain::shelf) fn of(
        space: &Space,
        changed: &ArtifactReinterpretation,
        interpretations: &Interpretations,
    ) -> Self {
        match changed {
            ArtifactReinterpretation::Space(change)
                if interpretations.keeps(space, change.pinned) =>
            {
                Self::Reinterpret
            }
            ArtifactReinterpretation::Space(_)
            | ArtifactReinterpretation::Comparison(_)
            | ArtifactReinterpretation::Both { .. } => Self::ApproveAgain,
        }
    }
}

/// The versions a pinned content is read with: the one its pin was made under, as the
/// ledger reads it (a declaration may have raised it), and this build's, when it has
/// one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Versions<I> {
    /// The version the pin is read as made under.
    pub pinned: I,
    /// This build's, when it has one for the content.
    pub now: Option<I>,
}

impl<I: Interpretation> Versions<I> {
    /// What they come to: [`interpretation_of`] when this build has a version, else
    /// current (nothing to compare).
    fn check(self) -> InterpretationCheck<I::Change> {
        match self.now {
            Some(now) => interpretation_of(self.pinned, now),
            None => InterpretationCheck::Current,
        }
    }
}

/// The hash a content was pinned with, beside its hash now: the same, made under
/// another version of the interpretation, edited, or edited and kept in its meaning by
/// the declarations `declared` (of type `D`). `I` is the kind of versions of the
/// content.
///
/// Two hashes that are the same are the same (with what the versions came to), and no
/// declaration is asked of them; two that differ under a pin of an older version are
/// reinterpreted; else they are an edit unless a declaration joins them. The one place
/// that rule is applied, for both kinds of content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Edit<H, D, I: Interpretation> {
    /// The hash is the one pinned.
    Same {
        /// The hash, then and now.
        then: H,
        /// What the version the pin was made under comes to: current, or older (the
        /// pin can be raised: `judge reinterpret`). A pin of a newer version never
        /// comes here: the load refuses it.
        interpretation: InterpretationCheck<I::Change>,
    },
    /// The hash differs, and the pin was made under an older version: whyshelf's rule
    /// changed, and whether the content changed too cannot be told by this reading
    /// (reading under the earlier version is `judge reinterpret`'s, [`EarlierCheck`]).
    Reinterpreted {
        /// The hash pinned.
        then: H,
        /// The hash now.
        now: H,
        /// Which versions.
        changed: I::Change,
    },
    /// The hash differs, and no declaration joins the two.
    Edited {
        /// The hash pinned.
        then: H,
        /// The hash now.
        now: H,
    },
    /// The hash differs, and declarations join the two: the edit keeps the meaning.
    KeptMeaning {
        /// The hash pinned.
        then: H,
        /// The hash now.
        now: H,
        /// The declarations that join them.
        declared: D,
    },
}

impl<H: Copy, D, I: Interpretation> Edit<H, D, I> {
    /// The hash pinned.
    pub fn then(&self) -> H {
        match self {
            Self::Same { then, .. }
            | Self::Reinterpreted { then, .. }
            | Self::Edited { then, .. }
            | Self::KeptMeaning { then, .. } => *then,
        }
    }

    /// The hash now.
    pub fn now(&self) -> H {
        match self {
            Self::Same { then: now, .. }
            | Self::Reinterpreted { now, .. }
            | Self::Edited { now, .. }
            | Self::KeptMeaning { now, .. } => *now,
        }
    }
}

/// The [`Edit`] from `then` to `now`, read with `versions`: `join` is asked whether
/// declarations join the two only when they differ and the pin is of no older version.
pub(crate) fn edit_of<H: Eq + Copy, D, I: Interpretation>(
    then: H,
    now: H,
    versions: Versions<I>,
    join: impl FnOnce(&H, &H) -> Option<D>,
) -> Edit<H, D, I> {
    let interpretation = versions.check();
    if then == now {
        return Edit::Same {
            then,
            interpretation,
        };
    }
    if let InterpretationCheck::Older(changed) = interpretation {
        return Edit::Reinterpreted { then, now, changed };
    }
    match join(&then, &now) {
        Some(declared) => Edit::KeptMeaning {
            then,
            now,
            declared,
        },
        None => Edit::Edited { then, now },
    }
}

/// What the hash an artifact was pinned with comes to beside the hash an earlier
/// version of its space's interpretation makes of the content now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EarlierCheck<D> {
    /// The same hash: the content did not change since the approval.
    Same,
    /// Another hash, joined to the pinned one by declarations of the same meaning.
    KeptMeaning(D),
    /// Another hash, and nothing joins them.
    Differs,
    /// Nothing there under the earlier version.
    Absent,
    /// What is there cannot be told under the earlier version.
    Untold(Untold),
}

/// What the pinned hash `then` (the pin's hash as the ledger reads it) comes to beside
/// what the earlier version made of the content now (`earlier`, or why it cannot be
/// told): the same, kept in its meaning by the declarations `join` finds, different,
/// absent, or not told. The one place the two are compared; `judge reinterpret` reads
/// it, and no reading of the shelf does.
pub(crate) fn earlier_check<D>(
    then: ArtifactHash,
    earlier: Result<ArtifactSeen, &Untold>,
    join: impl FnOnce(&ArtifactHash, &ArtifactHash) -> Option<D>,
) -> EarlierCheck<D> {
    match earlier {
        Err(why) => EarlierCheck::Untold(why.clone()),
        Ok(ArtifactSeen::Absent) => EarlierCheck::Absent,
        Ok(ArtifactSeen::Present(now)) if now == then => EarlierCheck::Same,
        Ok(ArtifactSeen::Present(now)) => match join(&then, &now) {
            Some(declared) => EarlierCheck::KeptMeaning(declared),
            None => EarlierCheck::Differs,
        },
    }
}

/// What a pinned document comes to now: an [`Edit`] of its hash when it is a valid
/// document, else why it is not (`F`, as the caller carries it).
pub type DocDrift<D, F> = Result<Edit<DocHash, D, InterpretationVersion>, F>;

/// The [`DocDrift`] of a document pinned with `then`, whose hash is `now` when it is a
/// valid document, read with `versions`.
pub(crate) fn doc_drift<D, F>(
    then: DocHash,
    now: Result<DocHash, F>,
    versions: Versions<InterpretationVersion>,
    join: impl FnOnce(&DocHash, &DocHash) -> Option<D>,
) -> DocDrift<D, F> {
    now.map(|now| edit_of(then, now, versions, join))
}

/// What a pinned artifact comes to now, its hashes made by the comparison it was
/// pinned with (rule A3): there then and now ([`Edit`]), gone, arrived where there was
/// nothing, nothing then and nothing now, or not told now, with why. A name that cannot
/// be told now is not read as absent (DEC-45).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArtifactChange<D> {
    /// There then and there now.
    Content(Edit<ArtifactHash, D, ArtifactInterpretation>),
    /// There then, nothing there now.
    Gone {
        /// The hash pinned.
        then: ArtifactHash,
    },
    /// Nothing there then, there now.
    Arrived {
        /// The hash now.
        now: ArtifactHash,
    },
    /// Nothing there then, nothing there now.
    StillAbsent,
    /// What is there cannot be told now.
    Untold(Untold),
}

impl<D> ArtifactChange<D> {
    /// What an artifact pinned as `seen` comes to, given what is there now (`now`, or
    /// why it cannot be told), read with `versions`; `join` is asked only of two hashes
    /// there that differ under a pin of no older version.
    pub(crate) fn of(
        seen: ArtifactSeen,
        now: Result<ArtifactSeen, &Untold>,
        versions: Versions<ArtifactInterpretation>,
        join: impl FnOnce(&ArtifactHash, &ArtifactHash) -> Option<D>,
    ) -> Self {
        match now {
            Err(why) => Self::Untold(why.clone()),
            Ok(now) => match (seen, now) {
                (ArtifactSeen::Present(then), ArtifactSeen::Present(now)) => {
                    Self::Content(edit_of(then, now, versions, join))
                }
                (ArtifactSeen::Present(then), ArtifactSeen::Absent) => Self::Gone { then },
                (ArtifactSeen::Absent, ArtifactSeen::Present(now)) => Self::Arrived { now },
                (ArtifactSeen::Absent, ArtifactSeen::Absent) => Self::StillAbsent,
            },
        }
    }
}

/// What a pinned artifact comes to under the comparison its link declares now: remade
/// by another comparison than the one it was pinned with, when it is there then and
/// now (two hashes made differently are not compared), else its [`ArtifactChange`]
/// (whose [`Edit::Reinterpreted`] says a hash made under an older version).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ArtifactDrift<D> {
    /// There then and now, and the link declares another comparison than the pin's.
    Remade {
        /// The comparison the link declares now.
        now: Comparison,
    },
    /// What it came to, its hashes made the same way.
    Change(ArtifactChange<D>),
}

impl<D> ArtifactDrift<D> {
    /// What an artifact pinned as `seen` by the comparison `pinned` comes to, given
    /// what is there now under the comparison its link `declared`, read with
    /// `versions`: a name that cannot be told now is not told whatever the comparison,
    /// and one gone or come has no two hashes to compare, so only one there then and
    /// now is remade.
    pub(crate) fn of(
        seen: ArtifactSeen,
        pinned: &Comparison,
        now: Result<ArtifactSeen, &Untold>,
        declared: &Comparison,
        versions: Versions<ArtifactInterpretation>,
        join: impl FnOnce(&ArtifactHash, &ArtifactHash) -> Option<D>,
    ) -> Self {
        match (seen, now) {
            (ArtifactSeen::Present(_), Ok(ArtifactSeen::Present(_))) if pinned != declared => {
                Self::Remade {
                    now: declared.clone(),
                }
            }
            (seen, now) => Self::Change(ArtifactChange::of(seen, now, versions, join)),
        }
    }
}

#[cfg(test)]
mod earlier_tests;
#[cfg(test)]
mod interpretation_tests;
#[cfg(test)]
mod tests;
