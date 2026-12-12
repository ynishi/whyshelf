//! What the covering links expect and do not reach: the one assessment of coverage,
//! for documents and for artifacts alike.
//!
//! A link declared with `cover` expects its targets to be reached by a document that
//! counts: every document of the book a link into a book points into that no
//! decision went against ([`LinkKind::cover`]), and every name its selection takes in
//! the space of a link to artifacts ([`ArtifactLinkKind::cover`]). [`assess`] is the
//! one place that
//! says which of them nobody reaches, which exemptions stand and what each reads as,
//! which are repeated, and how complete each listing of names is:
//!
//! ```text
//!   cover      covering_reach ──► Reached { docs, artifacts }
//!   exemption  exemption_reading, by_subject ──► what each exemption that stands reads as
//!   coverage   assess(shelf, ledger, &Listings) ──► CoverAssessment
//!                ├─ gaps          target, link, strength: expected, not reached, not exempt
//!                ├─ exemptions    each (subject, link): its readings, and whether repeated
//!                ├─ links         each covering link to artifacts: how complete its listing
//!                │                is, and what it is assessed as (Assessed: whole, with
//!                │                each name and part and how it stands; not whole; or
//!                │                unsound, with its problems)
//!                └─ listed        the ListedNames the answer was made from
//!   freshness  assess ──► Assessment, which holds the CoverAssessment and tells the notices
//!              of documents from it; a report and a command read it from there
//! ```
//!
//! The rules, each decided here and nowhere else:
//!
//! - **Gap.** A target a covering link expects, that no document that counts reaches
//!   through that link, and that no exemption that stands exempts it
//!   from ([`ExemptionReading::Needed`]). A document is a target of every link into
//!   its book when it counts (no decision was made against it, as the module `cover`
//!   reads it); a name is a target of a link to artifacts
//!   when the listing of its selection is the whole ([`Completeness::All`]) and
//!   holds it. A listing that is not the whole proves no gap and no absence of one:
//!   it is told as its [`Completeness`], and a gate on it is the report's.
//! - **Part.** A cover that declares `parts = { whole = "<link>" }`
//!   ([`ArtifactCover::parts_whole`]) reads a listing in parts
//!   ([`NameListing::Parted`]) as assessed whole: each name listed is a target as
//!   above, and each part is one target, the artifact the part is, reached only
//!   through `<link>` (by a document that counts and writes the part's name under it,
//!   the one way a name is reached, by the one rule `cover::part_reach`, which the
//!   reading of an exemption of a part reads too). A part that is not reached is a
//!   gap of the covering link, with its strength, or `warn` when its `parts` lower
//!   it ([`ArtifactCover::part_severity`]), whatever was read of it and whatever
//!   kept it from being listed whole ([`PartRead`]): one read with no name found in
//!   it is no exception, since what keeps it from being listed whole may make a name,
//!   so whether it holds one cannot be told; a person who holds it to hold none says
//!   so with an exemption from the covering link, with a reason. A part in another space than `<link>`'s cannot be
//!   reached at all: it is a problem of the link
//!   ([`CoverProblem::PartOfAnotherSpace`]), whatever its strength, and nothing of
//!   the link is assessed ([`Assessed::Unsound`]). A cover that declares no `parts`
//!   reads a listing in parts as one that is not the whole ([`Assessed::NotWhole`]).
//! - **Repeated.** Two or more exemptions that stand of one subject from one link
//!   (branches merged leave them), told once, whatever the subject.
//! - **Selects nothing.** A link to artifacts whose selection takes nothing of what
//!   is assessed whole.
//! - **Surplus.** What of the exemptions that stand of one subject from one link can
//!   be withdrawn with no decision of a person ([`ExemptionGroup::surplus`]): of two
//!   or more that stand (repeated), every one but the one that is kept, whatever they
//!   read as, since one is enough and the group reads the same whichever is kept; and
//!   the kept one too, when it reads as unneeded for a reason that leaves nothing to
//!   look at again. An exemption unneeded because a document is not valid now, because
//!   a selection does not list the artifact now, or because names are found in a part
//!   is not surplus: what it says may come back, or is to be looked at again, and
//!   that is for a person to decide.
//!
//! The listings are an argument: [`Listings::NotAsked`] for a command that reads no
//! cover of artifacts, which then has the completeness [`Completeness::NotAsked`],
//! and never a gap of an artifact. Nothing here reads a listing but through
//! [`ListedNames::of`].
//!
//! [`LinkKind::cover`]: super::schema::LinkKind::cover
//! [`ArtifactLinkKind::cover`]: super::schema::ArtifactLinkKind::cover
//! [`ArtifactCover::parts_whole`]: super::schema::ArtifactCover::parts_whole
//! [`ArtifactCover::part_severity`]: super::schema::ArtifactCover::part_severity
//! [`NameListing::Parted`]: super::artifact::NameListing::Parted
//! [`PartRead`]: super::artifact::PartRead

use std::collections::BTreeMap;

use crate::domain::id::DocId;
use crate::domain::nonempty::{NonEmptyVec, TwoOrMore};

use super::artifact::{
    ArtifactKey, ArtifactName, Completeness, ListedNames, ListingPart, Listings, Selection, Space,
};
use super::build::Shelf;
use super::cover::{
    ListingRead, counts, covering_reach, decided_of, part_reach, read_listing, whole_space_of,
};
use super::exemption::{CoverMiss, ExemptionReading, Unneeded, by_subject, read_exemption};
use super::ledger::{ExemptOf, JudgementId, Ledger};
use super::schema::{ArtifactCover, BookName, CoverSeverity, EntryName, PartSeverity};

/// What a covering link expects to be reached: a document, a name of an artifact, or
/// a part its listing could not list whole.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CoverTarget {
    /// A document, by its identity.
    Doc(DocId),
    /// A name in the space of the covering link.
    Artifact(ArtifactName),
    /// A part the listing of the link's selection could not list whole, expected to be
    /// reached whole through the link the cover names for its parts.
    Part(ArtifactKey),
}

/// A target that a covering link expects and nobody reaches, with the strength of the
/// link (of a part, the strength its cover gives a part:
/// [`ArtifactCover::part_severity`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverGap {
    target: CoverTarget,
    book: BookName,
    link: EntryName,
    severity: CoverSeverity,
}

impl CoverGap {
    /// What is not reached.
    pub fn target(&self) -> &CoverTarget {
        &self.target
    }

    /// The book that declares the covering link.
    pub fn book(&self) -> &BookName {
        &self.book
    }

    /// The covering link.
    pub fn link(&self) -> &EntryName {
        &self.link
    }

    /// How strongly the link expects the target to be reached: of a part, as its cover
    /// holds a part.
    pub fn severity(&self) -> CoverSeverity {
        self.severity
    }
}

/// A covering link by the book that declares it and its name.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct CoverLink {
    book: BookName,
    link: EntryName,
}

impl CoverLink {
    /// The book that declares the link.
    pub fn book(&self) -> &BookName {
        &self.book
    }

    /// The link.
    pub fn link(&self) -> &EntryName {
        &self.link
    }
}

/// One exemption that stands, with what it reads as now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadExemption {
    id: JudgementId,
    reading: ExemptionReading,
}

impl ReadExemption {
    /// The record.
    pub fn id(&self) -> JudgementId {
        self.id
    }

    /// How it reads now.
    pub fn reading(&self) -> &ExemptionReading {
        &self.reading
    }
}

/// The exemptions that stand of one subject from one covering link, each read, in
/// the order of the ledger; and, when there are two or more, that they are repeated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExemptionGroup {
    of: ExemptOf,
    reads: Vec<ReadExemption>,
    repeated: Option<TwoOrMore<JudgementId>>,
}

impl ExemptionGroup {
    /// What they are of: the subject and the link.
    pub fn of(&self) -> &ExemptOf {
        &self.of
    }

    /// Each exemption that stands, with what it reads as, in the order of the ledger.
    pub fn reads(&self) -> &[ReadExemption] {
        &self.reads
    }

    /// The exemptions, in the order of identity, when two or more stand: one is
    /// enough, so the others are to be withdrawn.
    pub fn repeated(&self) -> Option<&TwoOrMore<JudgementId>> {
        self.repeated.as_ref()
    }

    /// The one of them that is kept when only one is: the first, in the order of
    /// identity. Every record of the group reads the same (the reading is of the
    /// subject and the link), so the one rule of which stays is this, whether the
    /// reader asks which one exempts ([`exempting`](Self::exempting)) or which are
    /// surplus ([`surplus`](Self::surplus)).
    fn kept(&self) -> Option<&ReadExemption> {
        self.reads.first()
    }

    /// The one of them that makes the subject exempt from the link: the one that is
    /// kept, when it is needed.
    fn exempting(&self) -> Option<JudgementId> {
        self.kept()
            .filter(|read| read.reading.is_needed())
            .map(|read| read.id)
    }

    /// The exemptions of the group that can be withdrawn with no decision of a person,
    /// in the order of identity: the rule is on the page of the module (Surplus), and
    /// decided here and nowhere else.
    ///
    /// | the group | surplus |
    /// |---|---|
    /// | two or more stand | every one but the kept one: [`Surplus::Repeats`], whatever it reads as |
    /// | the kept one reads as unneeded: reached now, the link no covering link of the subject (declared no more, no cover, another book or space), or the document decided against | the kept one too: [`Surplus::Unneeded`] |
    /// | the kept one reads as unneeded: the document is not valid now, the selection does not list the artifact now, or names are found in the part | not the kept one: it is for a person to look at again |
    /// | the kept one reads as needed, or cannot be told | not the kept one |
    ///
    /// Withdrawing the surplus leaves what the group reads as it was: the kept one is
    /// the one that exempts, when one does.
    pub fn surplus(&self) -> Vec<Surplus> {
        let Some(kept) = self.kept() else {
            return Vec::new();
        };
        let mut surplus = Vec::new();
        if let ExemptionReading::Unneeded(why) = &kept.reading
            && withdrawn_without_deciding(why)
        {
            surplus.push(Surplus::Unneeded {
                id: kept.id,
                why: why.clone(),
            });
        }
        if self.repeated.is_some() {
            surplus.extend(self.reads.iter().skip(1).map(|read| Surplus::Repeats {
                id: read.id,
                kept: kept.id,
            }));
        }
        surplus
    }
}

/// An exemption of a group that can be withdrawn with no decision of a person
/// ([`ExemptionGroup::surplus`]), and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Surplus {
    /// One of two or more that stand of one subject from one link: one is enough, and
    /// `kept` stays.
    Repeats {
        /// The exemption.
        id: JudgementId,
        /// The one that stays.
        kept: JudgementId,
    },
    /// The only one, or the kept one of several, that is not needed now, for a reason
    /// that leaves nothing to look at again.
    Unneeded {
        /// The exemption.
        id: JudgementId,
        /// Why it is not needed.
        why: Unneeded,
    },
}

impl Surplus {
    /// The exemption.
    pub fn id(&self) -> JudgementId {
        match self {
            Self::Repeats { id, .. } | Self::Unneeded { id, .. } => *id,
        }
    }
}

/// Whether an exemption that is not needed for this reason is withdrawn with no
/// decision of a person: the one match that says it for every reason, so that a reason
/// cannot be added without saying it.
///
/// Withdrawn: the link reaches the subject now (the evidence is there), the link is no
/// covering link of the subject (what the declaration says changed, which is written
/// down), and the document was decided against (nothing expects it to be reached).
/// Not withdrawn: the document is not valid now (an edit may be half way), the
/// selection does not list the artifact now (a listing may change for a while), and
/// names are found in the part (the part is a gap again, which a person is to look
/// at).
fn withdrawn_without_deciding(why: &Unneeded) -> bool {
    match why {
        Unneeded::Reached { .. } | Unneeded::DecidedAgainst(_) => true,
        Unneeded::Cover(miss) => match miss {
            CoverMiss::NotDeclared
            | CoverMiss::NotDeclaredToArtifacts
            | CoverMiss::NoCover
            | CoverMiss::OtherBook { .. }
            | CoverMiss::OtherSpace { .. } => true,
            CoverMiss::NotListed => false,
        },
        Unneeded::NotValid(_) | Unneeded::NamesFound { .. } => false,
    }
}

/// How a name that a selection takes stands with the covering link that expects it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameCover {
    /// A document that counts writes it under the link.
    Reached,
    /// Nobody reaches it, and an exemption that stands exempts it.
    Exempt(JudgementId),
    /// Nobody reaches it, and nothing exempts it: a gap.
    Gap,
}

/// How a part that a listing could not list whole stands with the cover that takes
/// it whole, through the link the cover names for its parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartCover {
    /// A document that counts writes the part's name under that link.
    Reached,
    /// Nobody reaches it, and an exemption that stands exempts it from the covering
    /// link.
    Exempt(JudgementId),
    /// Nobody reaches it, and nothing exempts it: a gap, whatever was read of it. A
    /// part read with no name found in it is no exception: something in it may make
    /// a name the adapter does not see, so whether it holds one cannot be told.
    Gap,
}

/// What a covering link to artifacts is assessed as: everything its selection takes,
/// nothing (its listing is not the whole, and the cover does not take its parts
/// whole), or nothing for a problem of what the adapter answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Assessed {
    /// Everything the selection takes is assessed: the listing is the whole, or it is
    /// in parts and the cover takes each part whole through the link it declares for
    /// parts.
    Whole {
        /// Each name listed with how it stands, in the order of the names.
        names: Vec<(ArtifactName, NameCover)>,
        /// Each part with how it stands, in the order the adapter gave them; none
        /// when the listing is the whole.
        parts: Vec<(ListingPart, PartCover)>,
    },
    /// The listing is not the whole, and the cover does not take it whole: no gap is
    /// told, and the completeness of the link says why.
    NotWhole,
    /// What the adapter answered does not meet the declaration: nothing is assessed,
    /// and the link fails a check whatever its strength.
    Unsound(NonEmptyVec<CoverProblem>),
}

/// What keeps a covering link from being assessed as it declares: a problem of what
/// the adapter answered against the declaration, of the error strength whatever the
/// strength of the link (a check is not clean on one).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CoverProblem {
    /// A part is in another space than that of the link the cover takes parts whole
    /// through, so no document can reach it there.
    #[error(
        "the part {part} is not in `{space}`, the space of `{whole}`, through which the cover takes each part whole"
    )]
    PartOfAnotherSpace {
        /// The part, as the adapter named it.
        part: ArtifactKey,
        /// The link the cover takes parts whole through.
        whole: EntryName,
        /// The space of that link.
        space: Space,
    },
}

/// A covering link to artifacts, with how complete the listing of the names its
/// selection takes is.
///
/// It keeps the link's cover as declared ([`ArtifactCover`]) and answers its strength,
/// its selection, its link of parts and the strength of a part from it, so that no
/// copy of them drifts from the one rule ([`ArtifactCover::part_severity`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkCover {
    book: BookName,
    link: EntryName,
    cover: ArtifactCover,
    space: Space,
    completeness: Completeness,
    assessed: Assessed,
}

impl LinkCover {
    /// The book that declares the link.
    pub fn book(&self) -> &BookName {
        &self.book
    }

    /// The link.
    pub fn link(&self) -> &EntryName {
        &self.link
    }

    /// How strongly the link expects its names to be reached.
    pub fn severity(&self) -> CoverSeverity {
        self.cover.severity()
    }

    /// The strength of the gap of a part no document reaches
    /// ([`ArtifactCover::part_severity`]).
    pub fn part_severity(&self) -> PartSeverity {
        self.cover.part_severity()
    }

    /// The space of the names.
    pub fn space(&self) -> &Space {
        &self.space
    }

    /// The selection of the names the link expects, as it declares it.
    pub fn selection(&self) -> &Selection {
        self.cover.selection()
    }

    /// How complete the listing of the names the selection takes is, as the adapter
    /// answered it (a listing in parts is partial, whether or not the cover takes
    /// its parts whole: [`assessed`](Self::assessed) says).
    pub fn completeness(&self) -> &Completeness {
        &self.completeness
    }

    /// The link the cover takes each part whole through, when it declares one.
    pub fn parts_whole(&self) -> Option<&EntryName> {
        self.cover.parts_whole()
    }

    /// What the link is assessed as: each name and part with how it stands, nothing
    /// (not the whole), or nothing for a problem.
    pub fn assessed(&self) -> &Assessed {
        &self.assessed
    }

    /// Whether everything the selection takes is assessed ([`Assessed::Whole`]):
    /// only then can the link be fulfilled.
    pub fn is_whole(&self) -> bool {
        matches!(self.assessed, Assessed::Whole { .. })
    }

    /// Whether the selection takes nothing of what is assessed whole: a cover that
    /// expects nothing, which is a mistake of the declaration more than a fulfilled
    /// one.
    pub fn selects_nothing(&self) -> bool {
        matches!(&self.assessed, Assessed::Whole { names, parts } if names.is_empty() && parts.is_empty())
    }

    /// The problem of the link, when it has one: unsound first
    /// ([`Assessed::Unsound`]; its problems are in [`assessed`](Self::assessed)), then
    /// not whole, then a selection that takes nothing. The one place the three are told
    /// apart and ordered; the strength is not read here, and a reader tells the
    /// strengths apart.
    pub fn problem(&self) -> Option<LinkProblem> {
        if matches!(self.assessed, Assessed::Unsound(_)) {
            Some(LinkProblem::Unsound)
        } else if !self.is_whole() {
            Some(LinkProblem::NotWhole)
        } else if self.selects_nothing() {
            Some(LinkProblem::SelectsNothing)
        } else {
            None
        }
    }
}

/// The problem of one covering link to artifacts ([`LinkCover::problem`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkProblem {
    /// What the adapter answered does not meet the declaration ([`Assessed::Unsound`]).
    Unsound,
    /// The listing is not the whole, and the cover does not take it whole.
    NotWhole,
    /// The selection takes nothing of what is assessed whole.
    SelectsNothing,
}

/// The answer of [`assess`]: what the covering links expect and do not reach, which
/// exemptions stand and what each reads as, which are repeated, and how complete each
/// listing of names is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverAssessment {
    /// The covering links into a book that expect each document that counts.
    expected: BTreeMap<DocId, Vec<CoverLink>>,
    gaps: BTreeMap<(CoverTarget, BookName, EntryName), CoverGap>,
    exemptions: BTreeMap<ExemptOf, ExemptionGroup>,
    links: Vec<LinkCover>,
    listed: ListedNames,
}

impl Default for CoverAssessment {
    /// The assessment of a shelf where no link covers: nothing is expected, so
    /// nothing is a gap, and no listing was asked.
    fn default() -> Self {
        Self {
            expected: BTreeMap::new(),
            gaps: BTreeMap::new(),
            exemptions: BTreeMap::new(),
            links: Vec::new(),
            listed: ListedNames::of(&Listings::NotAsked),
        }
    }
}

impl CoverAssessment {
    /// Every gap, in the order of the target (documents, then names), then the link.
    pub fn gaps(&self) -> impl Iterator<Item = &CoverGap> {
        self.gaps.values()
    }

    /// The gap of `target` through the link `link` of the book `book`, when there is
    /// one.
    pub fn gap_of(
        &self,
        target: &CoverTarget,
        book: &BookName,
        link: &EntryName,
    ) -> Option<&CoverGap> {
        self.gaps.get(&(target.clone(), book.clone(), link.clone()))
    }

    /// The covering links into a book that expect the document `id`, in the order the
    /// declaration writes the books and their links; none when the document does not
    /// count or none expects it.
    pub fn expected_of(&self, id: DocId) -> &[CoverLink] {
        self.expected.get(&id).map_or(&[], Vec::as_slice)
    }

    /// Every group of exemptions that stand, in the order of the subject and the link.
    pub fn exemptions(&self) -> impl Iterator<Item = &ExemptionGroup> {
        self.exemptions.values()
    }

    /// The exemptions that stand of `of`, when some do.
    pub fn exemptions_of(&self, of: &ExemptOf) -> Option<&ExemptionGroup> {
        self.exemptions.get(of)
    }

    /// Every covering link to artifacts, in the order the declaration writes the
    /// books and their links.
    pub fn links(&self) -> &[LinkCover] {
        &self.links
    }

    /// The covering links to artifacts whose selection takes no name of a listing
    /// that is the whole.
    pub fn nothing_selected(&self) -> impl Iterator<Item = &LinkCover> {
        self.links.iter().filter(|link| link.selects_nothing())
    }
}

/// The assessment of coverage of a shelf and a ledger, with the listings the command
/// asked of the adapters.
///
/// The one place a gap, a repeated exemption, the completeness of a listing and a
/// selection that takes nothing are decided (the rules are on the module page). It
/// reads what the covering links reach from the documents that count, and each
/// exemption as [`exemption_reading`](super::exemption::exemption_reading) does,
/// once, from the same shelf and ledger.
pub fn assess(shelf: &Shelf, ledger: &Ledger, listings: &Listings) -> CoverAssessment {
    let decided = |id| decided_of(ledger, id);
    let reached = covering_reach(shelf, decided);
    let listed = ListedNames::of(listings);

    // Each exemption that stands, read once, with whether it is repeated.
    let exemptions: BTreeMap<ExemptOf, ExemptionGroup> = by_subject(ledger)
        .into_iter()
        .map(|(of, group)| {
            // The reading is of the subject and the link, the same for each record.
            let reading = read_exemption(shelf, decided, &reached, &listed, of);
            let reads = group
                .iter()
                .map(|exempt| ReadExemption {
                    id: exempt.id(),
                    reading: reading.clone(),
                })
                .collect();
            let repeated = match group.as_slice() {
                [first, second, rest @ ..] => Some(TwoOrMore::new(
                    first.id(),
                    second.id(),
                    rest.iter().map(|e| e.id()).collect(),
                )),
                _ => None,
            };
            let group = ExemptionGroup {
                of: of.clone(),
                reads,
                repeated,
            };
            (of.clone(), group)
        })
        .collect();
    let exempting = |of: ExemptOf| exemptions.get(&of).and_then(ExemptionGroup::exempting);

    let mut gaps = BTreeMap::new();

    // The documents: each that counts is expected by every covering link into its
    // book.
    let mut covering: BTreeMap<&BookName, Vec<(&BookName, &EntryName, CoverSeverity)>> =
        BTreeMap::new();
    for (book, schema) in shelf.schema().books() {
        for (name, kind) in schema.links() {
            if let Some(severity) = kind.cover {
                covering
                    .entry(&kind.target)
                    .or_default()
                    .push((book, name, severity));
            }
        }
    }
    let mut expected: BTreeMap<DocId, Vec<CoverLink>> = BTreeMap::new();
    for doc in shelf.docs().values() {
        if !counts(decided(doc.id())) {
            continue;
        }
        for (book, link, severity) in covering.get(&doc.key().book).into_iter().flatten() {
            expected.entry(doc.id()).or_default().push(CoverLink {
                book: (*book).clone(),
                link: (*link).clone(),
            });
            let missing = reached.doc_from(doc.id(), book, link).is_none()
                && exempting(ExemptOf::new(doc.id(), (*book).clone(), (*link).clone())).is_none();
            if missing {
                let target = CoverTarget::Doc(doc.id());
                gaps.insert(
                    (target.clone(), (*book).clone(), (*link).clone()),
                    CoverGap {
                        target,
                        book: (*book).clone(),
                        link: (*link).clone(),
                        severity: *severity,
                    },
                );
            }
        }
    }

    // The names of artifacts: each that the listing of a selection holds is expected
    // by its link.
    let mut links = Vec::new();
    for (book, schema) in shelf.schema().books() {
        for (link, kind) in schema.artifact_links() {
            let Some(cover) = &kind.cover else {
                continue;
            };
            let (space, selection) = (&kind.space, cover.selection());
            let parts_whole = cover.parts_whole();
            // A part's gap has the strength the cover's one rule gives it, once a link.
            let part_severity = cover.part_severity().severity();
            let whole_space = whole_space_of(shelf, book, cover);
            // The listing as this cover reads it: by name, and by part when it takes
            // each part whole through a link (the one rule, `read_listing`).
            let assessed = match read_listing(&listed, space, cover, whole_space) {
                ListingRead::NotWhole(_) => Assessed::NotWhole,
                // A part in another space than the link of parts can be reached by no
                // document: nothing of the link is assessed.
                ListingRead::OtherSpace(other) => {
                    let problems = match (parts_whole, whole_space) {
                        (Some(whole), Some(whole_space)) => other
                            .into_iter()
                            .map(|part| CoverProblem::PartOfAnotherSpace {
                                part: part.key().clone(),
                                whole: whole.clone(),
                                space: whole_space.clone(),
                            })
                            .collect(),
                        _ => Vec::new(),
                    };
                    match NonEmptyVec::from_vec(problems) {
                        Ok(problems) => Assessed::Unsound(problems),
                        Err(_) => Assessed::NotWhole,
                    }
                }
                ListingRead::Whole {
                    names,
                    parts: listed_parts,
                } => {
                    let mut covered = Vec::new();
                    let mut parts = Vec::new();
                    for part in listed_parts {
                        let key = part.key();
                        // No link to reach it through: nobody reaches it.
                        let reached_through =
                            parts_whole.and_then(|whole| part_reach(&reached, book, whole, key));
                        let state = if reached_through.is_some() {
                            PartCover::Reached
                        } else {
                            match exempting(ExemptOf::of_artifact(
                                key.clone(),
                                book.clone(),
                                link.clone(),
                            )) {
                                Some(id) => PartCover::Exempt(id),
                                None => PartCover::Gap,
                            }
                        };
                        if state == PartCover::Gap {
                            let target = CoverTarget::Part(key.clone());
                            gaps.insert(
                                (target.clone(), book.clone(), link.clone()),
                                CoverGap {
                                    target,
                                    book: book.clone(),
                                    link: link.clone(),
                                    severity: part_severity,
                                },
                            );
                        }
                        parts.push((part.clone(), state));
                    }
                    for name in names {
                        let key = ArtifactKey::new(space.clone(), name.clone());
                        let state = if reached.artifact_from(book, link, name).is_some() {
                            NameCover::Reached
                        } else {
                            match exempting(ExemptOf::of_artifact(key, book.clone(), link.clone()))
                            {
                                Some(id) => NameCover::Exempt(id),
                                None => NameCover::Gap,
                            }
                        };
                        if state == NameCover::Gap {
                            let target = CoverTarget::Artifact(name.clone());
                            gaps.insert(
                                (target.clone(), book.clone(), link.clone()),
                                CoverGap {
                                    target,
                                    book: book.clone(),
                                    link: link.clone(),
                                    severity: cover.severity(),
                                },
                            );
                        }
                        covered.push((name.clone(), state));
                    }
                    Assessed::Whole {
                        names: covered,
                        parts,
                    }
                }
            };
            links.push(LinkCover {
                book: book.clone(),
                link: link.clone(),
                cover: cover.clone(),
                space: space.clone(),
                completeness: listed.completeness(space, selection),
                assessed,
            });
        }
    }

    CoverAssessment {
        expected,
        gaps,
        exemptions,
        links,
        listed,
    }
}

#[cfg(test)]
mod tests;
