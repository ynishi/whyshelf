//! The dispatch of the asks of the use cases to the adapters of the spaces, and the
//! answers for a space with no adapter.
//!
//! ```text
//!   use cases ──ArtifactSource, MoveSource, EarlierSource──► Spaces ──Visit / AsyncVisit at a number──► SpaceRegistry
//!                                               │                                          └ the adapters
//!                                               └ a space no adapter names: the fixed answer of each ask
//! ```
//!
//! [`Spaces`] is built once over a [`SpaceRegistry`], a list of adapters that holds no
//! rule: each adapter names its space and its presets ([`SpaceAdapter::space`],
//! [`SpaceAdapter::presets`]), and the dispatch keys the adapters by those names and
//! refuses what does not fit ([`DispatchError`]). After that it hands each ask of a
//! space to the adapter that named it. A space no adapter names is answered here:
//!
//! | ask | answer for a space with no adapter |
//! |---|---|
//! | [`resolve`](ArtifactSource::resolve) | cannot tell, each name, with why; nothing told beside |
//! | [`current`](ArtifactSource::current) | none |
//! | [`renamed`](ArtifactSource::renamed) | the answer of [`NoPrefixes`] |
//! | [`suggest`](MoveSource::suggest) | the answer of [`CannotSuggest`] |
//! | [`read_back`](Spaces::read_back) | the answer of [`NoReadBack`] |
//! | [`select`](ArtifactSource::select) | [`SelectionCheck::CannotList`], "no adapter offers the space" |
//! | [`list`](ArtifactSource::list) | [`NameListing::CannotList`], "no adapter offers the space" |
//! | [`places`](ArtifactSource::places) | [`Placement::Unplaced`], each name, with why |
//! | [`resolve_earlier`](EarlierSource::resolve_earlier) | [`EarlierAnswer::NotKept`] (also for a version its adapter does not keep, with no adapter asked) |
//! | [`vouch`](ArtifactSource::vouch) | the answer of [`VouchesNothing`] |
//!
//! The asks that read a name ([`resolve`](ArtifactSource::resolve),
//! [`current`](ArtifactSource::current), [`list`](ArtifactSource::list),
//! [`resolve_earlier`](EarlierSource::resolve_earlier)) are given the words of every
//! space ([`VouchedSpaces`]), and hand each adapter the words of its own space
//! ([`VouchedSpaces::of`]).

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::future::Future;

use crate::domain::error::ValueError;
use crate::domain::nonempty::{NonBlank, NonEmptySet, TextLiteral};
use crate::domain::shelf::artifact::{
    ArtifactAsks, ArtifactKey, ArtifactName, ArtifactReading, ArtifactReadings, ContentAddress,
    EarlierAnswer, EarlierAsks, EarlierReadings, InterpretationVersion, KeptInterpretations,
    KnownSpaces, NameListing, PrefixAnswers, PrefixAsks, PrefixMove, Selection, SelectionCheck,
    Space, SpaceAsks, SpacePrefixes, SpaceProblem, SpaceReadings, SpaceRenamed, VouchCheck,
    Vouched, VouchedSpaces,
};
use crate::domain::shelf::ledger::{GoneName, SpaceSuggestions};
use crate::domain::shelf::placement::Placement;
use crate::domain::shelf::schema::{BuiltinPresets, PresetName};
use crate::domain::shelf::store::{Noticed, StoreAnswer, StoreNotice};

use super::adapter::{
    AsyncVisit, CannotSuggest, EarlierWay, ListWay, NoEarlier, NoPrefixes, NoReadBack, PlacesWay,
    PrefixesWay, ReadBackWay, SpaceAdapter, SuggestWay, Visit, VouchWay, VouchesNothing,
};
use super::ports::{ArtifactSource, EarlierSource, MoveSource};
use super::state::Side;

/// The adapters of the spaces, as a list: what [`Spaces`] dispatches to. It holds no
/// rule and names no space; it hands an ask to the adapter at a number, whatever its
/// type. It also says the spaces kept for later ([`reserved`](Self::reserved)), which
/// have no adapter: the dispatch holds them beside the spaces the adapters name, as
/// [`KnownSpaces`].
pub trait SpaceRegistry: Send + Sync {
    /// The registry's error, which the error of every adapter goes into. A reason the
    /// dispatch could not write goes into it too (a bug if it ever happens: the
    /// dispatch writes no blank reason).
    type Error: Error + Send + Sync + From<ValueError> + 'static;

    /// The answer of the adapter at `at`, numbered from 0, or none past the last. The
    /// same number is the same adapter each time.
    fn visit<V: Visit<Self::Error>>(&self, at: usize, visit: V) -> Option<V::Output>;

    /// The answer of the adapter at `at`, as [`visit`](Self::visit), for an ask that
    /// reads.
    fn visit_async<V: AsyncVisit<Self::Error>>(
        &self,
        at: usize,
        visit: V,
    ) -> impl Future<Output = Option<V::Output>> + Send;

    /// The spaces kept for later, which no adapter reads: each with what it is kept
    /// for. A registry that keeps none returns none; a space is never both kept and
    /// named by an adapter ([`DispatchError::ReservedAndOffered`]).
    fn reserved(&self) -> Vec<ReservedText>;
}

/// A space kept for later, as a registry says it: the text of its name, which
/// [`Spaces::new`] reads as a [`Space`], and what it is kept for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReservedText {
    /// The name of the space, as a text.
    pub space: &'static str,
    /// What the space is kept for.
    pub held_for: TextLiteral,
}

/// Why the adapters of a registry cannot be dispatched to: each space has one adapter
/// and each built-in preset one name, for the adapter's own space, so that no adapter
/// silently takes the place of another.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DispatchError {
    /// An adapter names, as its space, a text that is no space.
    #[error("an adapter names no space")]
    NotASpace(#[source] SpaceProblem),
    /// Two adapters name one space, or the registry keeps one space for later twice.
    #[error("two adapters name the space `{0}`")]
    SpaceTwice(Space),
    /// A space is both named by an adapter and kept for later.
    #[error("the space `{0}` is both named by an adapter and kept for later")]
    ReservedAndOffered(Space),
    /// The adapters of two spaces offer a built-in preset of one name.
    #[error("the adapters of `{first}` and `{second}` both offer a built-in preset `{preset}`")]
    PresetTwice {
        /// The name of the preset.
        preset: PresetName,
        /// The space of the adapter that offers it first, in the order of the registry.
        first: Space,
        /// The space of the other.
        second: Space,
    },
    /// An adapter offers a built-in preset that is not for its own space.
    #[error(
        "the adapter of `{space}` offers a built-in preset `{preset}` for {}",
        of.as_deref().map_or_else(|| "no space".to_owned(), |of| format!("the space `{of}`"))
    )]
    PresetOfAnotherSpace {
        /// The name of the preset.
        preset: PresetName,
        /// The space of the adapter.
        space: Space,
        /// The space the preset says it is for, if it says one.
        of: Option<String>,
    },
}

/// The asks of the use cases, each handed to the adapter of its space.
///
/// It answers [`ArtifactSource`] and [`MoveSource`], and reads content back for
/// [`ContentStore`](super::ports::ContentStore) ([`read_back`](Self::read_back)); the
/// ports keep their shape, and the use cases do not see the adapters.
#[derive(Debug, Clone)]
pub struct Spaces<R> {
    adapters: R,
    /// The number of the adapter of each space.
    at: BTreeMap<Space, usize>,
    /// The spaces the adapters name and the spaces the registry keeps for later.
    known: KnownSpaces,
    /// The built-in presets of every adapter, each for its own space.
    presets: BuiltinPresets,
    /// The version of the interpretation of each space, as its adapter says it.
    interpretations: BTreeMap<Space, InterpretationVersion>,
    /// The earlier versions each space keeps, as its adapter says them.
    kept: KeptInterpretations,
}

impl<R: SpaceRegistry> Spaces<R> {
    /// The dispatch over `adapters`: each adapter keyed by the space it names, with
    /// the presets it offers, the version of its interpretation and the earlier
    /// versions it keeps; then the spaces the registry keeps for later. A text that is
    /// no space, a space two adapters name, a space kept twice, a space both named by
    /// an adapter and kept, a preset of one name two adapters offer, and a preset an
    /// adapter offers for another space than its own are each an error.
    pub fn new(adapters: R) -> Result<Self, DispatchError> {
        let mut at = BTreeMap::new();
        let mut presets = BuiltinPresets::new();
        let mut interpretations = BTreeMap::new();
        let mut kept = KeptInterpretations::new();
        let mut owner: BTreeMap<PresetName, Space> = BTreeMap::new();
        let mut number = 0;
        while let Some((text, offered, interpretation, earlier)) = adapters.visit(number, Named) {
            let space = Space::new(&text).map_err(DispatchError::NotASpace)?;
            if at.insert(space.clone(), number).is_some() {
                return Err(DispatchError::SpaceTwice(space));
            }
            interpretations.insert(space.clone(), interpretation);
            if let Ok(versions) = NonEmptySet::from_set(earlier) {
                kept.insert(space.clone(), versions);
            }
            for (preset, values) in offered {
                if values.space.as_deref() != Some(space.as_str()) {
                    return Err(DispatchError::PresetOfAnotherSpace {
                        preset,
                        space,
                        of: values.space,
                    });
                }
                match owner.entry(preset.clone()) {
                    Entry::Occupied(first) => {
                        return Err(DispatchError::PresetTwice {
                            preset,
                            first: first.get().clone(),
                            second: space,
                        });
                    }
                    Entry::Vacant(free) => {
                        free.insert(space.clone());
                    }
                }
                presets.insert(preset, values);
            }
            number += 1;
        }
        let mut reserved = BTreeMap::new();
        for kept in adapters.reserved() {
            let space = Space::new(kept.space).map_err(DispatchError::NotASpace)?;
            if reserved
                .insert(space.clone(), NonBlank::from(kept.held_for))
                .is_some()
            {
                return Err(DispatchError::SpaceTwice(space));
            }
        }
        let known = KnownSpaces::new(at.keys().cloned().collect(), reserved)
            .map_err(DispatchError::ReservedAndOffered)?;
        Ok(Self {
            adapters,
            at,
            known,
            presets,
            interpretations,
            kept,
        })
    }

    /// The answer of the adapter of `space` to `visit`, or none when no adapter names
    /// the space.
    fn ask<V: Visit<R::Error>>(&self, space: &Space, visit: V) -> Option<V::Output> {
        let at = *self.at.get(space)?;
        self.adapters.visit(at, visit)
    }

    /// The answer of the adapter of `space` to `visit`, or none when no adapter names
    /// the space.
    async fn ask_reading<V: AsyncVisit<R::Error>>(
        &self,
        space: &Space,
        visit: V,
    ) -> Option<V::Output> {
        let at = *self.at.get(space)?;
        self.adapters.visit_async(at, visit).await
    }

    /// The content of an artifact of `space` at `address`, read back by the adapter of
    /// the space: nothing kept when no adapter names the space, its adapter reads
    /// nothing back ([`NoReadBack`]), or its store holds nothing at the address; the
    /// adapter's answer as it gave it otherwise; an error when the adapter could not ask
    /// its store.
    pub async fn read_back(
        &self,
        space: &Space,
        address: &ContentAddress,
    ) -> Result<StoreAnswer<Vec<u8>>, R::Error> {
        match self.ask_reading(space, ReadBack { address }).await {
            Some(content) => content,
            None => Ok(NoReadBack::answer()),
        }
    }
}

impl<R: SpaceRegistry> ArtifactSource for Spaces<R> {
    type Error = R::Error;

    fn spaces(&self) -> KnownSpaces {
        self.known.clone()
    }

    fn presets(&self) -> BuiltinPresets {
        self.presets.clone()
    }

    fn interpretations(&self) -> BTreeMap<Space, InterpretationVersion> {
        self.interpretations.clone()
    }

    async fn resolve(
        &self,
        side: Side,
        asks: &ArtifactAsks,
        vouched: &VouchedSpaces,
    ) -> Result<Noticed<ArtifactReadings>, R::Error> {
        let mut readings = ArtifactReadings::new();
        let mut notice = StoreNotice::Quiet;
        for (space, names) in asks.spaces() {
            let resolve = Resolve {
                side,
                asks: names,
                vouched: vouched.of(space),
            };
            let found = match self.ask_reading(space, resolve).await {
                Some(found) => found?,
                None => {
                    let why = NonBlank::new(format!("no adapter offers the space `{space}`"))?;
                    Noticed::quiet(
                        names
                            .keys()
                            .map(|name| (name.clone(), ArtifactReading::cannot_tell(why.clone())))
                            .collect(),
                    )
                }
            };
            readings.extend_space(space.clone(), found.answer);
            notice = notice.merge(found.notice);
        }
        Ok(Noticed {
            answer: readings,
            notice,
        })
    }

    fn renamed(&self, asks: &PrefixAsks, of: &PrefixMove) -> Result<PrefixAnswers, R::Error> {
        let mut answers = PrefixAnswers::new(of.clone());
        for (space, names) in asks.spaces() {
            let (prefixes, renamed) = match self.ask(space, Rename { names, of }) {
                Some(answer) => answer?,
                None => NoPrefixes::answer(),
            };
            answers.answer(space.clone(), prefixes, renamed);
        }
        Ok(answers)
    }

    async fn current(
        &self,
        side: Side,
        artifact: &ArtifactKey,
        vouched: &VouchedSpaces,
    ) -> Result<Option<Vec<u8>>, R::Error> {
        let current = Current {
            side,
            name: artifact.name(),
            vouched: vouched.of(artifact.space()),
        };
        match self.ask_reading(artifact.space(), current).await {
            Some(bytes) => bytes,
            None => Ok(None),
        }
    }

    fn select(&self, space: &Space, selection: &Selection) -> Result<SelectionCheck, R::Error> {
        match self.ask(space, Select { selection }) {
            Some(check) => Ok(check),
            None => Ok(SelectionCheck::CannotList(NonBlank::from(NO_ADAPTER))),
        }
    }

    fn vouch(&self, space: &Space, vouched: &Vouched) -> Result<VouchCheck, R::Error> {
        match self.ask(space, Vouch { vouched }) {
            Some(check) => Ok(check),
            None => Ok(VouchesNothing::answer(vouched)),
        }
    }

    async fn list(
        &self,
        side: Side,
        space: &Space,
        selection: &Selection,
        vouched: &VouchedSpaces,
    ) -> Result<Noticed<NameListing>, R::Error> {
        let list = ListNames {
            side,
            selection,
            vouched: vouched.of(space),
        };
        match self.ask_reading(space, list).await {
            Some(listing) => listing,
            None => Ok(Noticed::quiet(NameListing::CannotList(NonBlank::from(
                NO_ADAPTER,
            )))),
        }
    }

    async fn places(
        &self,
        side: Side,
        artifacts: &BTreeSet<ArtifactKey>,
    ) -> Result<BTreeMap<ArtifactKey, Placement>, R::Error> {
        let mut by_space: BTreeMap<&Space, BTreeSet<ArtifactName>> = BTreeMap::new();
        for artifact in artifacts {
            by_space
                .entry(artifact.space())
                .or_default()
                .insert(artifact.name().clone());
        }
        let mut placements = BTreeMap::new();
        for (space, names) in by_space {
            let placed = match self
                .ask_reading(
                    space,
                    Places {
                        side,
                        names: &names,
                    },
                )
                .await
            {
                Some(placed) => placed?,
                None => {
                    let why = NonBlank::new(format!("no adapter offers the space `{space}`"))?;
                    names
                        .iter()
                        .map(|name| (name.clone(), Placement::Unplaced(why.clone())))
                        .collect()
                }
            };
            placements.extend(
                placed
                    .into_iter()
                    .map(|(name, placement)| (ArtifactKey::new(space.clone(), name), placement)),
            );
        }
        Ok(placements)
    }
}

/// The reason of the answers of a selection and a listing for a space no adapter
/// names.
const NO_ADAPTER: TextLiteral = TextLiteral::new("no adapter offers the space");

impl<R: SpaceRegistry> MoveSource for Spaces<R> {
    type Error = R::Error;

    async fn suggest(
        &self,
        space: &Space,
        gone: &[GoneName],
    ) -> Result<Noticed<SpaceSuggestions>, R::Error> {
        match self.ask_reading(space, Suggest { gone }).await {
            Some(suggestions) => suggestions,
            None => Ok(Noticed::quiet(CannotSuggest::answer())),
        }
    }
}

impl<R: SpaceRegistry> EarlierSource for Spaces<R> {
    type Error = R::Error;

    fn kept(&self) -> KeptInterpretations {
        self.kept.clone()
    }

    async fn resolve_earlier(
        &self,
        side: Side,
        asks: &EarlierAsks,
        vouched: &VouchedSpaces,
    ) -> Result<Noticed<EarlierReadings>, R::Error> {
        let mut readings = EarlierReadings::new();
        let mut notice = StoreNotice::Quiet;
        for (space, version, names) in asks.iter() {
            // A version the adapter of the space does not keep, or a space no adapter
            // names: not kept, and no adapter is asked.
            if !self.kept.keeps(space, version) {
                readings.insert(space.clone(), version, NoEarlier::answer());
                continue;
            }
            let earlier = ResolveEarlier {
                version,
                side,
                asks: names,
                vouched: vouched.of(space),
            };
            let found = match self.ask_reading(space, earlier).await {
                Some(found) => found?,
                None => Noticed::quiet(NoEarlier::answer()),
            };
            readings.insert(space.clone(), version, found.answer);
            notice = notice.merge(found.notice);
        }
        Ok(Noticed {
            answer: readings,
            notice,
        })
    }
}

/// The space an adapter names, as written, the presets it offers, the version of its
/// interpretation, and the earlier versions it keeps.
struct Named;

impl<E> Visit<E> for Named {
    type Output = (
        String,
        BuiltinPresets,
        InterpretationVersion,
        BTreeSet<InterpretationVersion>,
    );

    fn visit<A: SpaceAdapter>(self, adapter: &A) -> Self::Output
    where
        E: From<A::Error>,
    {
        (
            adapter.space().to_owned(),
            adapter.presets(),
            adapter.interpretation(),
            A::Earlier::kept(adapter),
        )
    }
}

/// The reading of the names of the adapter's space under an earlier version of its
/// interpretation.
struct ResolveEarlier<'a> {
    version: InterpretationVersion,
    side: Side,
    asks: &'a SpaceAsks,
    vouched: &'a Vouched,
}

impl<E: Send> AsyncVisit<E> for ResolveEarlier<'_> {
    type Output = Result<Noticed<EarlierAnswer>, E>;

    async fn visit<A: SpaceAdapter>(self, adapter: &A) -> Self::Output
    where
        E: From<A::Error>,
    {
        A::Earlier::resolve_earlier(adapter, self.version, self.side, self.asks, self.vouched)
            .await
            .map_err(E::from)
    }
}

/// A move of a prefix, for the names of the adapter's space.
struct Rename<'a> {
    names: &'a BTreeSet<ArtifactName>,
    of: &'a PrefixMove,
}

impl<E> Visit<E> for Rename<'_> {
    type Output = Result<(SpacePrefixes, SpaceRenamed), E>;

    fn visit<A: SpaceAdapter>(self, adapter: &A) -> Self::Output
    where
        E: From<A::Error>,
    {
        A::Prefixes::renamed(adapter, self.names, self.of).map_err(E::from)
    }
}

/// The reading of the names of the adapter's space.
struct Resolve<'a> {
    side: Side,
    asks: &'a SpaceAsks,
    vouched: &'a Vouched,
}

impl<E: Send> AsyncVisit<E> for Resolve<'_> {
    type Output = Result<Noticed<SpaceReadings>, E>;

    async fn visit<A: SpaceAdapter>(self, adapter: &A) -> Self::Output
    where
        E: From<A::Error>,
    {
        adapter
            .resolve(self.side, self.asks, self.vouched)
            .await
            .map_err(E::from)
    }
}

/// The bytes of a name of the adapter's space at a side.
struct Current<'a> {
    side: Side,
    name: &'a ArtifactName,
    vouched: &'a Vouched,
}

impl<E: Send> AsyncVisit<E> for Current<'_> {
    type Output = Result<Option<Vec<u8>>, E>;

    async fn visit<A: SpaceAdapter>(self, adapter: &A) -> Self::Output
    where
        E: From<A::Error>,
    {
        adapter
            .current(self.side, self.name, self.vouched)
            .await
            .map_err(E::from)
    }
}

/// Where the gone names of the adapter's space moved.
struct Suggest<'a> {
    gone: &'a [GoneName],
}

impl<E: Send> AsyncVisit<E> for Suggest<'_> {
    type Output = Result<Noticed<SpaceSuggestions>, E>;

    async fn visit<A: SpaceAdapter>(self, adapter: &A) -> Self::Output
    where
        E: From<A::Error>,
    {
        A::Suggest::suggest(adapter, self.gone)
            .await
            .map_err(E::from)
    }
}

/// Whether the adapter reads a selection.
struct Select<'a> {
    selection: &'a Selection,
}

impl<E> Visit<E> for Select<'_> {
    type Output = SelectionCheck;

    fn visit<A: SpaceAdapter>(self, adapter: &A) -> Self::Output
    where
        E: From<A::Error>,
    {
        A::List::select(adapter, self.selection)
    }
}

/// Whether the adapter reads the words a project vouches for in its space.
struct Vouch<'a> {
    vouched: &'a Vouched,
}

impl<E> Visit<E> for Vouch<'_> {
    type Output = VouchCheck;

    fn visit<A: SpaceAdapter>(self, adapter: &A) -> Self::Output
    where
        E: From<A::Error>,
    {
        A::Vouch::vouch(adapter, self.vouched)
    }
}

/// The names of the adapter's space that a selection takes.
struct ListNames<'a> {
    side: Side,
    selection: &'a Selection,
    vouched: &'a Vouched,
}

impl<E: Send> AsyncVisit<E> for ListNames<'_> {
    type Output = Result<Noticed<NameListing>, E>;

    async fn visit<A: SpaceAdapter>(self, adapter: &A) -> Self::Output
    where
        E: From<A::Error>,
    {
        A::List::list(adapter, self.side, self.selection, self.vouched)
            .await
            .map_err(E::from)
    }
}

/// Where names of the adapter's space live, at a side.
struct Places<'a> {
    side: Side,
    names: &'a BTreeSet<ArtifactName>,
}

impl<E: Send> AsyncVisit<E> for Places<'_> {
    type Output = Result<BTreeMap<ArtifactName, Placement>, E>;

    async fn visit<A: SpaceAdapter>(self, adapter: &A) -> Self::Output
    where
        E: From<A::Error>,
    {
        A::Places::places(adapter, self.side, self.names)
            .await
            .map_err(E::from)
    }
}

/// The content at an address the adapter gave.
struct ReadBack<'a> {
    address: &'a ContentAddress,
}

impl<E: Send> AsyncVisit<E> for ReadBack<'_> {
    type Output = Result<StoreAnswer<Vec<u8>>, E>;

    async fn visit<A: SpaceAdapter>(self, adapter: &A) -> Self::Output
    where
        E: From<A::Error>,
    {
        A::ReadBack::read_back(adapter, self.address)
            .await
            .map_err(E::from)
    }
}

#[cfg(test)]
#[path = "dispatch_notice_tests.rs"]
mod notice_tests;

#[cfg(test)]
mod tests {
    use crate::app::shelf::adapter::{
        Answers, CannotList, CannotPlace, NameList, NamePlaces, NamePrefixes, SpaceEarlier,
        SpaceReadBack, SpaceSuggest, SpaceVouch,
    };
    use crate::domain::location::RelPath;
    use crate::domain::nonempty::NonEmptySet;
    use crate::domain::shelf::artifact::{
        ArtifactState, Comparison, NamePrefix, NotASelection, NotAVouch, Renamed, SpaceStanding,
        Untold,
    };
    use crate::domain::shelf::ledger::NameSuggestions;
    use crate::domain::shelf::schema::{PresetValues, Propagation};
    use crate::domain::shelf::store::StoreRefusal;

    use super::super::fake_tests::{FakeError, block_on};
    use super::*;

    pub(super) fn space(text: &str) -> Space {
        Space::new(text).unwrap()
    }

    pub(super) fn name(text: &str) -> ArtifactName {
        ArtifactName::new(text).unwrap()
    }

    fn preset(text: &str) -> PresetName {
        PresetName::new(text).unwrap()
    }

    fn address() -> ContentAddress {
        ContentAddress::from_validated("a".repeat(40)).unwrap()
    }

    fn moving(from: &str, to: &str) -> PrefixMove {
        PrefixMove::new(NamePrefix::new(from).unwrap(), NamePrefix::new(to).unwrap()).unwrap()
    }

    /// The presets of a fake: each preset's name, and the space it says it is for.
    fn presets_of(offered: &[(&str, Option<&str>)]) -> BuiltinPresets {
        offered
            .iter()
            .map(|(text, of)| {
                let values = PresetValues {
                    space: of.map(str::to_owned),
                    compare: Some("bytes".to_owned()),
                    ignore: None,
                    means: Some(Propagation::Depends),
                };
                (preset(text), values)
            })
            .collect()
    }

    /// Every name there, with its own text as its content.
    fn there(asks: &SpaceAsks) -> SpaceReadings {
        asks.iter()
            .map(|(name, comparisons)| {
                let reading =
                    ArtifactReading::of_bytes(name.as_str().as_bytes(), comparisons, None);
                (name.clone(), reading)
            })
            .collect()
    }

    /// The text a selection of the fakes is refused for, and a word of them is.
    const NOT_A_PATTERN: &str = "!";

    fn selecting(include: &str) -> Selection {
        Selection::new(vec![include.to_owned()], vec![]).unwrap()
    }

    /// The words `words`, as a declaration writes them.
    fn vouching(words: &[&str]) -> Vouched {
        Vouched::new(words.iter().map(|word| (*word).to_owned()).collect())
    }

    /// An adapter that answers every ask: a name is there with its text as content,
    /// every name is outside a prefix, no name moved, every address reads back, a
    /// selection takes the name "a.rs" (but for [`NOT_A_PATTERN`], which no selection is),
    /// every word is read (but for [`NOT_A_PATTERN`]), and a name lives in the file of
    /// its own text. Its readings tell `notice` beside them.
    pub(super) struct Answering {
        space: &'static str,
        presets: Vec<(&'static str, Option<&'static str>)>,
        notice: StoreNotice,
    }

    impl SpaceAdapter for Answering {
        type Error = FakeError;
        type Prefixes = Answers;
        type Suggest = Answers;
        type ReadBack = Answers;
        type List = Answers;
        type Places = Answers;
        type Earlier = Answers;
        type Vouch = Answers;

        fn space(&self) -> &str {
            self.space
        }

        fn presets(&self) -> BuiltinPresets {
            presets_of(&self.presets)
        }

        fn interpretation(&self) -> InterpretationVersion {
            InterpretationVersion::FIRST
        }

        async fn resolve(
            &self,
            _: Side,
            asks: &SpaceAsks,
            _: &Vouched,
        ) -> Result<Noticed<SpaceReadings>, FakeError> {
            Ok(Noticed {
                answer: there(asks),
                notice: self.notice.clone(),
            })
        }

        async fn current(
            &self,
            _: Side,
            name: &ArtifactName,
            _: &Vouched,
        ) -> Result<Option<Vec<u8>>, FakeError> {
            Ok(Some(name.as_str().as_bytes().to_vec()))
        }
    }

    impl SpaceVouch for Answering {
        fn vouch(&self, vouched: &Vouched) -> Result<(), NotAVouch> {
            match vouched
                .words()
                .iter()
                .position(|word| word == NOT_A_PATTERN)
            {
                Some(at) => {
                    let why = NonBlank::new("a bang is no word").unwrap();
                    Err(NotAVouch::new(at, why))
                }
                None => Ok(()),
            }
        }
    }

    impl NamePrefixes for Answering {
        fn renamed(
            &self,
            names: &BTreeSet<ArtifactName>,
            _: &PrefixMove,
        ) -> Result<(SpacePrefixes, SpaceRenamed), FakeError> {
            let renamed = names
                .iter()
                .map(|name| (name.clone(), Renamed::Outside))
                .collect();
            Ok((SpacePrefixes::Answered, renamed))
        }
    }

    impl SpaceSuggest for Answering {
        async fn suggest(
            &self,
            _: &[GoneName],
        ) -> Result<Noticed<BTreeMap<ArtifactName, NameSuggestions>>, FakeError> {
            Ok(Noticed::quiet(BTreeMap::new()))
        }
    }

    impl SpaceReadBack for Answering {
        async fn read_back(&self, _: &ContentAddress) -> Result<StoreAnswer<Vec<u8>>, FakeError> {
            Ok(StoreAnswer::Found(b"kept".to_vec()))
        }
    }

    impl NameList for Answering {
        fn select(&self, selection: &Selection) -> Result<(), NotASelection> {
            match selection.include().iter().any(|text| text == NOT_A_PATTERN) {
                true => Err(NotASelection::new(
                    NonBlank::new("a bang is no pattern").unwrap(),
                )),
                false => Ok(()),
            }
        }

        async fn list(
            &self,
            _: Side,
            selection: &Selection,
            _: &Vouched,
        ) -> Result<Noticed<NameListing>, FakeError> {
            Ok(Noticed::quiet(match self.select(selection) {
                Ok(()) => NameListing::All(BTreeSet::from([name("a.rs")])),
                Err(not) => NameListing::CannotList(not.why().clone()),
            }))
        }
    }

    impl NamePlaces for Answering {
        async fn places(
            &self,
            _: Side,
            names: &BTreeSet<ArtifactName>,
        ) -> Result<BTreeMap<ArtifactName, Placement>, FakeError> {
            Ok(names
                .iter()
                .map(|n| (n.clone(), placed_in(n.as_str())))
                .collect())
        }
    }

    /// The version [`Answering`] keeps beside its own.
    const KEPT: InterpretationVersion = match InterpretationVersion::new(7) {
        Some(version) => version,
        None => panic!("7 is a version"),
    };

    impl SpaceEarlier for Answering {
        fn earlier(&self) -> NonEmptySet<InterpretationVersion> {
            NonEmptySet::new(KEPT, [])
        }

        /// Every name there, its content its text after the version read under, so a
        /// reading under it is told from one of `resolve`.
        async fn resolve_earlier(
            &self,
            version: InterpretationVersion,
            _: Side,
            asks: &SpaceAsks,
            _: &Vouched,
        ) -> Result<Noticed<SpaceReadings>, FakeError> {
            Ok(Noticed {
                answer: asks
                    .iter()
                    .map(|(name, comparisons)| {
                        let content = format!("{version}:{name}");
                        let reading =
                            ArtifactReading::of_bytes(content.as_bytes(), comparisons, None);
                        (name.clone(), reading)
                    })
                    .collect(),
                notice: self.notice.clone(),
            })
        }
    }

    /// The placement of a name that lives in the file of its own text.
    fn placed_in(text: &str) -> Placement {
        let file: RelPath = text.parse().unwrap();
        Placement::Only(NonEmptySet::new(file, []))
    }

    /// The version of the interpretation [`Silent`] says: not the first, so the
    /// dispatch is seen to keep each adapter's own.
    const SILENT_INTERPRETATION: InterpretationVersion = match InterpretationVersion::new(2) {
        Some(version) => version,
        None => panic!("2 is a version"),
    };

    /// An adapter that names the not-answering type of each ask it may answer, and
    /// still has a way to answer each, which must never be called.
    pub(super) struct Silent;

    impl SpaceAdapter for Silent {
        type Error = FakeError;
        type Prefixes = NoPrefixes;
        type Suggest = CannotSuggest;
        type ReadBack = NoReadBack;
        type List = CannotList;
        type Places = CannotPlace;
        type Earlier = NoEarlier;
        type Vouch = VouchesNothing;

        fn space(&self) -> &str {
            "quiet"
        }

        fn interpretation(&self) -> InterpretationVersion {
            SILENT_INTERPRETATION
        }

        fn presets(&self) -> BuiltinPresets {
            BuiltinPresets::new()
        }

        async fn resolve(
            &self,
            _: Side,
            asks: &SpaceAsks,
            _: &Vouched,
        ) -> Result<Noticed<SpaceReadings>, FakeError> {
            Ok(Noticed::quiet(there(asks)))
        }

        async fn current(
            &self,
            _: Side,
            _: &ArtifactName,
            _: &Vouched,
        ) -> Result<Option<Vec<u8>>, FakeError> {
            Ok(None)
        }
    }

    impl SpaceVouch for Silent {
        fn vouch(&self, _: &Vouched) -> Result<(), NotAVouch> {
            panic!("an adapter that names VouchesNothing is asked whether it reads a word")
        }
    }

    impl NamePrefixes for Silent {
        fn renamed(
            &self,
            _: &BTreeSet<ArtifactName>,
            _: &PrefixMove,
        ) -> Result<(SpacePrefixes, SpaceRenamed), FakeError> {
            panic!("an adapter that names NoPrefixes is asked for a move of a prefix")
        }
    }

    impl SpaceSuggest for Silent {
        async fn suggest(
            &self,
            _: &[GoneName],
        ) -> Result<Noticed<BTreeMap<ArtifactName, NameSuggestions>>, FakeError> {
            panic!("an adapter that names CannotSuggest is asked to suggest")
        }
    }

    impl SpaceReadBack for Silent {
        async fn read_back(&self, _: &ContentAddress) -> Result<StoreAnswer<Vec<u8>>, FakeError> {
            panic!("an adapter that names NoReadBack is asked to read back")
        }
    }

    impl NameList for Silent {
        fn select(&self, _: &Selection) -> Result<(), NotASelection> {
            panic!("an adapter that names CannotList is asked whether it reads a selection")
        }

        async fn list(
            &self,
            _: Side,
            _: &Selection,
            _: &Vouched,
        ) -> Result<Noticed<NameListing>, FakeError> {
            panic!("an adapter that names CannotList is asked to list")
        }
    }

    impl NamePlaces for Silent {
        async fn places(
            &self,
            _: Side,
            _: &BTreeSet<ArtifactName>,
        ) -> Result<BTreeMap<ArtifactName, Placement>, FakeError> {
            panic!("an adapter that names CannotPlace is asked where its names live")
        }
    }

    impl SpaceEarlier for Silent {
        fn earlier(&self) -> NonEmptySet<InterpretationVersion> {
            panic!("an adapter that names NoEarlier is asked the versions it keeps")
        }

        async fn resolve_earlier(
            &self,
            _: InterpretationVersion,
            _: Side,
            _: &SpaceAsks,
            _: &Vouched,
        ) -> Result<Noticed<SpaceReadings>, FakeError> {
            panic!("an adapter that names NoEarlier is asked to read under an earlier version")
        }
    }

    /// One adapter of the fake registry.
    pub(super) enum Fake {
        Answering(Answering),
        Silent(Silent),
    }

    /// Why the fake registry failed: an adapter's error, or a reason of the dispatch.
    #[derive(Debug, thiserror::Error)]
    pub(super) enum Fault {
        #[error(transparent)]
        Adapter(#[from] FakeError),
        #[error(transparent)]
        Reason(#[from] ValueError),
    }

    /// The fake registry: the adapters in a list, and the two matches, and the
    /// spaces it keeps for later.
    pub(super) struct Registry(Vec<Fake>, Vec<ReservedText>);

    impl SpaceRegistry for Registry {
        type Error = Fault;

        fn reserved(&self) -> Vec<ReservedText> {
            self.1.clone()
        }

        fn visit<V: Visit<Fault>>(&self, at: usize, visit: V) -> Option<V::Output> {
            Some(match self.0.get(at)? {
                Fake::Answering(adapter) => visit.visit(adapter),
                Fake::Silent(adapter) => visit.visit(adapter),
            })
        }

        async fn visit_async<V: AsyncVisit<Fault>>(
            &self,
            at: usize,
            visit: V,
        ) -> Option<V::Output> {
            Some(match self.0.get(at)? {
                Fake::Answering(adapter) => visit.visit(adapter).await,
                Fake::Silent(adapter) => visit.visit(adapter).await,
            })
        }
    }

    pub(super) fn answering(
        space: &'static str,
        presets: &[(&'static str, Option<&'static str>)],
    ) -> Fake {
        Fake::Answering(Answering {
            space,
            presets: presets.to_vec(),
            notice: StoreNotice::Quiet,
        })
    }

    /// An adapter that answers as [`answering`] and tells that its store refused, in
    /// `said`, beside every reading.
    pub(super) fn refusing(space: &'static str, said: &str) -> Fake {
        Fake::Answering(Answering {
            space,
            presets: Vec::new(),
            notice: refusal(said),
        })
    }

    pub(super) fn refusal(said: &str) -> StoreNotice {
        StoreNotice::Refused(StoreRefusal::new(NonBlank::new(said).unwrap()))
    }

    pub(super) fn dispatch(adapters: Vec<Fake>) -> Spaces<Registry> {
        Spaces::new(Registry(adapters, Vec::new())).unwrap()
    }

    fn refused(adapters: Vec<Fake>) -> DispatchError {
        match Spaces::new(Registry(adapters, Vec::new())) {
            Ok(_) => panic!("the registry is dispatched to"),
            Err(e) => e,
        }
    }

    /// A space kept for later, for what.
    fn kept(space: &'static str, held_for: &'static str) -> ReservedText {
        ReservedText {
            space,
            held_for: TextLiteral::new(held_for),
        }
    }

    /// The dispatch over `adapters` that keeps `reserved` for later.
    fn keeping(
        adapters: Vec<Fake>,
        reserved: Vec<ReservedText>,
    ) -> Result<Spaces<Registry>, DispatchError> {
        Spaces::new(Registry(adapters, reserved))
    }

    #[test]
    fn the_spaces_kept_for_later_are_known_beside_the_ones_the_adapters_name() {
        let spaces = keeping(
            vec![answering("file", &[])],
            vec![kept("beta", "the second"), kept("alpha", "the first")],
        )
        .unwrap();
        let known = spaces.spaces();
        assert_eq!(known.offered(), &BTreeSet::from([space("file")]));
        assert_eq!(
            known
                .reserved()
                .map(|(space, held_for)| (space.as_str(), held_for.as_str()))
                .collect::<Vec<_>>(),
            [("alpha", "the first"), ("beta", "the second")]
        );
        assert_eq!(known.standing(&space("file")), SpaceStanding::Offered);
        assert!(matches!(
            known.standing(&space("alpha")),
            SpaceStanding::Reserved { held_for } if held_for.as_str() == "the first"
        ));
        assert_eq!(known.standing(&space("other")), SpaceStanding::Unknown);
    }

    #[test]
    fn a_space_kept_twice_or_kept_and_named_or_not_a_space_is_refused() {
        assert_eq!(
            keeping(
                Vec::new(),
                vec![kept("alpha", "the first"), kept("alpha", "the same again")]
            )
            .err(),
            Some(DispatchError::SpaceTwice(space("alpha")))
        );
        assert_eq!(
            keeping(
                vec![answering("file", &[])],
                vec![kept("file", "something else")]
            )
            .err(),
            Some(DispatchError::ReservedAndOffered(space("file")))
        );
        assert!(matches!(
            keeping(Vec::new(), vec![kept("Not A Space", "nothing")]).err(),
            Some(DispatchError::NotASpace(_))
        ));
    }

    #[test]
    fn the_spaces_and_presets_are_the_ones_the_adapters_name() {
        let spaces = dispatch(vec![
            answering("file", &[("file", Some("file")), ("code", Some("file"))]),
            answering("rust-test", &[("test", Some("rust-test"))]),
            Fake::Silent(Silent),
        ]);
        assert_eq!(
            spaces.spaces(),
            KnownSpaces::from(BTreeSet::from([
                space("file"),
                space("quiet"),
                space("rust-test")
            ]))
        );
        assert_eq!(
            spaces.presets(),
            presets_of(&[
                ("code", Some("file")),
                ("file", Some("file")),
                ("test", Some("rust-test"))
            ])
        );
        assert_eq!(
            spaces.interpretations(),
            BTreeMap::from([
                (space("file"), InterpretationVersion::FIRST),
                (space("quiet"), SILENT_INTERPRETATION),
                (space("rust-test"), InterpretationVersion::FIRST),
            ])
        );
    }

    #[test]
    fn a_space_with_no_adapter_has_the_fixed_answer_of_each_ask() {
        let spaces = dispatch(vec![answering("file", &[])]);
        let other = space("other");
        let none = VouchedSpaces::none();

        let mut asks = ArtifactAsks::new();
        asks.ask(space("file"), name("a.rs"), Comparison::Bytes);
        asks.ask(other.clone(), name("a.rs"), Comparison::Bytes);
        let found = block_on(spaces.resolve(Side::After, &asks, &none))
            .unwrap()
            .answer;
        assert!(
            found
                .get(&space("file"), &name("a.rs"))
                .unwrap()
                .is_present()
        );
        // The same name in another space is another artifact, and no adapter names
        // that space.
        assert!(matches!(
            found.get(&other, &name("a.rs")).unwrap().state(&Comparison::Bytes),
            ArtifactState::Unknown(Untold::Said(why)) if why.as_str().contains("`other`")
        ));

        let key = ArtifactKey::new(other.clone(), name("a.rs"));
        assert_eq!(
            block_on(spaces.current(Side::After, &key, &none)).unwrap(),
            None
        );
        assert_eq!(
            block_on(spaces.suggest(&other, &[])).unwrap(),
            Noticed::quiet(SpaceSuggestions::CannotSuggest)
        );
        assert_eq!(
            block_on(spaces.read_back(&other, &address())).unwrap(),
            StoreAnswer::NotKept
        );
        let why = NonBlank::new("no adapter offers the space").unwrap();
        assert_eq!(
            spaces.select(&other, &selecting("*.rs")).unwrap(),
            SelectionCheck::CannotList(why.clone())
        );
        assert_eq!(
            block_on(spaces.list(Side::After, &other, &selecting("*.rs"), &none)).unwrap(),
            Noticed::quiet(NameListing::CannotList(why))
        );
        assert_eq!(
            spaces.vouch(&other, &Vouched::none()).unwrap(),
            VouchCheck::Ok
        );
        assert_eq!(
            spaces.vouch(&other, &vouching(&["call tags"])).unwrap(),
            VouchCheck::VouchesNothing
        );
        let placed = block_on(spaces.places(
            Side::After,
            &BTreeSet::from([key.clone(), ArtifactKey::new(space("file"), name("a.rs"))]),
        ))
        .unwrap();
        assert!(matches!(
            &placed[&key],
            Placement::Unplaced(why) if why.as_str().contains("`other`")
        ));
        assert_eq!(
            placed[&ArtifactKey::new(space("file"), name("a.rs"))],
            placed_in("a.rs")
        );

        let mut asks = PrefixAsks::new();
        asks.ask(other.clone(), name("src/a/x.rs"));
        let answers = spaces.renamed(&asks, &moving("src/a", "src/b")).unwrap();
        assert_eq!(
            answers.prefixes_of(&other),
            Some(&SpacePrefixes::NoPrefixes)
        );
        assert_eq!(answers.renamed(&other, &name("src/a/x.rs")), None);
    }

    #[test]
    fn an_adapter_that_answers_an_ask_is_asked_it() {
        let spaces = dispatch(vec![answering("file", &[])]);
        let file = space("file");
        let none = VouchedSpaces::none();
        let key = ArtifactKey::new(file.clone(), name("a.rs"));
        assert_eq!(
            block_on(spaces.current(Side::After, &key, &none))
                .unwrap()
                .as_deref(),
            Some(&b"a.rs"[..])
        );
        assert_eq!(
            spaces.vouch(&file, &vouching(&["call tags"])).unwrap(),
            VouchCheck::Ok
        );
        assert_eq!(
            spaces
                .vouch(&file, &vouching(&["call tags", NOT_A_PATTERN]))
                .unwrap(),
            VouchCheck::NotAVouch(NotAVouch::new(
                1,
                NonBlank::new("a bang is no word").unwrap()
            ))
        );
        assert_eq!(
            block_on(spaces.suggest(&file, &[])).unwrap(),
            Noticed::quiet(SpaceSuggestions::Suggested(BTreeMap::new()))
        );
        assert_eq!(
            block_on(spaces.read_back(&file, &address())).unwrap(),
            StoreAnswer::Found(b"kept".to_vec())
        );
        assert_eq!(
            spaces.select(&file, &selecting("*.rs")).unwrap(),
            SelectionCheck::Ok
        );
        assert_eq!(
            spaces.select(&file, &selecting(NOT_A_PATTERN)).unwrap(),
            SelectionCheck::NotASelection(NonBlank::new("a bang is no pattern").unwrap())
        );
        assert_eq!(
            block_on(spaces.list(Side::After, &file, &selecting("*.rs"), &none)).unwrap(),
            Noticed::quiet(NameListing::All(BTreeSet::from([name("a.rs")])))
        );
        assert_eq!(
            block_on(spaces.places(Side::After, &BTreeSet::from([key.clone()]))).unwrap(),
            BTreeMap::from([(key, placed_in("a.rs"))])
        );
    }

    #[test]
    fn an_adapter_that_names_a_not_answering_type_is_not_called_for_that_ask() {
        let spaces = dispatch(vec![Fake::Silent(Silent)]);
        let quiet = space("quiet");
        let mut asks = PrefixAsks::new();
        asks.ask(quiet.clone(), name("a"));
        let answers = spaces.renamed(&asks, &moving("a", "b")).unwrap();
        assert_eq!(
            answers.prefixes_of(&quiet),
            Some(&SpacePrefixes::NoPrefixes)
        );
        assert_eq!(answers.renamed(&quiet, &name("a")), None);
        assert_eq!(
            block_on(spaces.suggest(&quiet, &[])).unwrap(),
            Noticed::quiet(SpaceSuggestions::CannotSuggest)
        );
        assert_eq!(
            block_on(spaces.read_back(&quiet, &address())).unwrap(),
            StoreAnswer::NotKept
        );
        // The fixed answers of the not-answering type, with no call of the adapter.
        assert_eq!(
            spaces.select(&quiet, &selecting("*.rs")).unwrap(),
            CannotList::selection()
        );
        let none = VouchedSpaces::none();
        assert_eq!(
            block_on(spaces.list(Side::After, &quiet, &selecting("*.rs"), &none)).unwrap(),
            Noticed::quiet(CannotList::listing())
        );
        assert_eq!(
            spaces.vouch(&quiet, &vouching(&["call tags"])).unwrap(),
            VouchesNothing::answer(&vouching(&["call tags"]))
        );
        let names = BTreeSet::from([name("a")]);
        let key = ArtifactKey::new(quiet.clone(), name("a"));
        assert_eq!(
            block_on(spaces.places(Side::After, &BTreeSet::from([key.clone()]))).unwrap(),
            BTreeMap::from([(key, CannotPlace::answer(&names)[&name("a")].clone())])
        );
        // The asks every adapter answers still reach it.
        let mut asks = ArtifactAsks::new();
        asks.ask(quiet.clone(), name("a"), Comparison::Bytes);
        let found = block_on(spaces.resolve(Side::After, &asks, &none))
            .unwrap()
            .answer;
        assert!(found.get(&quiet, &name("a")).unwrap().is_present());
    }

    #[test]
    fn every_space_asked_for_a_move_of_a_prefix_is_answered_and_no_other() {
        let spaces = dispatch(vec![answering("file", &[]), Fake::Silent(Silent)]);
        let mut asks = PrefixAsks::new();
        asks.ask(space("file"), name("src/a/x.rs"));
        asks.ask(space("other"), name("src/a/x.rs"));
        asks.ask(space("quiet"), name("src/a/x.rs"));
        let answers = spaces.renamed(&asks, &moving("src/a", "src/b")).unwrap();
        assert_eq!(answers.of(), &moving("src/a", "src/b"));
        assert_eq!(
            answers.prefixes_of(&space("file")),
            Some(&SpacePrefixes::Answered)
        );
        assert_eq!(
            answers.renamed(&space("file"), &name("src/a/x.rs")),
            Some(&Renamed::Outside)
        );
        assert_eq!(
            answers.prefixes_of(&space("other")),
            Some(&SpacePrefixes::NoPrefixes)
        );
        assert_eq!(
            answers.prefixes_of(&space("quiet")),
            Some(&SpacePrefixes::NoPrefixes)
        );
        // A space not asked has no answer.
        assert_eq!(answers.prefixes_of(&space("js-test")), None);
    }

    #[test]
    fn two_adapters_that_name_one_space_are_refused() {
        assert_eq!(
            refused(vec![answering("file", &[]), answering("file", &[])]),
            DispatchError::SpaceTwice(space("file"))
        );
    }

    #[test]
    fn two_adapters_that_offer_a_built_in_preset_of_one_name_are_refused() {
        assert_eq!(
            refused(vec![
                answering("file", &[("test", Some("file"))]),
                answering("rust-test", &[("test", Some("rust-test"))]),
            ]),
            DispatchError::PresetTwice {
                preset: preset("test"),
                first: space("file"),
                second: space("rust-test"),
            }
        );
    }

    #[test]
    fn a_built_in_preset_for_another_space_than_the_adapters_own_is_refused() {
        assert_eq!(
            refused(vec![answering("file", &[("test", Some("rust-test"))])]),
            DispatchError::PresetOfAnotherSpace {
                preset: preset("test"),
                space: space("file"),
                of: Some("rust-test".to_owned()),
            }
        );
        assert_eq!(
            refused(vec![answering("file", &[("test", None)])]),
            DispatchError::PresetOfAnotherSpace {
                preset: preset("test"),
                space: space("file"),
                of: None,
            }
        );
    }

    #[test]
    fn only_a_version_an_adapter_keeps_is_asked_of_it_and_every_other_is_not_kept() {
        let spaces = dispatch(vec![answering("file", &[]), Fake::Silent(Silent)]);
        // What each adapter keeps, gathered: the one that names NoEarlier keeps none.
        let kept = spaces.kept();
        assert!(kept.keeps(&space("file"), KEPT));
        assert!(!kept.keeps(&space("file"), InterpretationVersion::FIRST));
        assert_eq!(kept.iter().count(), 1);

        let mut asks = EarlierAsks::new();
        asks.ask(space("file"), KEPT, name("a.rs"), Comparison::Bytes);
        // A version the adapter does not keep, a space whose adapter keeps none, and a
        // space no adapter names: none is asked of an adapter (Silent panics if it is).
        asks.ask(
            space("file"),
            InterpretationVersion::FIRST,
            name("a.rs"),
            Comparison::Bytes,
        );
        asks.ask(space("quiet"), KEPT, name("a"), Comparison::Bytes);
        asks.ask(space("other"), KEPT, name("a"), Comparison::Bytes);
        let read = block_on(spaces.resolve_earlier(Side::After, &asks, &VouchedSpaces::none()))
            .unwrap()
            .answer;
        match read.get(&space("file"), KEPT) {
            Some(EarlierAnswer::Read(readings)) => {
                let bytes = Comparison::Bytes;
                assert_eq!(
                    readings[&name("a.rs")].state(&bytes),
                    ArtifactReading::of_bytes(b"7:a.rs", &BTreeSet::from([bytes.clone()]), None)
                        .state(&bytes)
                );
            }
            other => panic!("read under the version kept, got {other:?}"),
        }
        for (of, version) in [
            ("file", InterpretationVersion::FIRST),
            ("quiet", KEPT),
            ("other", KEPT),
        ] {
            assert_eq!(
                read.get(&space(of), version),
                Some(&EarlierAnswer::NotKept),
                "{of} under {version}"
            );
        }
    }

    #[test]
    fn an_adapter_that_names_no_space_is_refused() {
        assert!(matches!(
            refused(vec![answering("No Space", &[])]),
            DispatchError::NotASpace(problem) if problem.found == "No Space"
        ));
    }
}
