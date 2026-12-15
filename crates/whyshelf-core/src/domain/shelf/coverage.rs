//! What the covering links expect and do not reach: the one assessment of coverage,
//! for documents and for artifacts alike.
//!
//! A link declared with `cover` expects its targets to be reached by a document that
//! counts: the documents of the book a link into a book points into that
//! [`BookCover`] says it expects ([`LinkKind::cover`]), and every name its selection
//! takes in the space of a link to artifacts ([`ArtifactLinkKind::cover`]). [`assess`]
//! is the one place that
//! says which of them nobody reaches and how complete each listing of names is:
//!
//! ```text
//!   cover      covering_reach ──► Reached { docs, artifacts }
//!   coverage   assess(shelf, ledger, &Listings) ──► CoverAssessment
//!                ├─ by_doc        each document that counts, with each covering link into its
//!                │                book: reached, a gap, or not selected (DocCover)
//!                ├─ gaps          target, link, strength: expected and not reached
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
//!   through that link. Nothing else takes a target out: a record of the kind exempt,
//!   which a release before 0.6.0 wrote, is not read here, so what it names is a gap
//!   as if it were not there; what a selection leaves out (its `exclude`) is no
//!   target at all. Which documents are targets of a link into a book is
//!   [`BookCover`]'s to say; a document that counts and that a link does not expect
//!   is no gap of it ([`DocStands::NotSelected`]). A name is a target of a link to
//!   artifacts when the listing of its selection is the whole ([`Completeness::All`])
//!   and holds it. A listing that is not the whole proves no gap and no absence of one:
//!   it is told as its [`Completeness`], and a gate on it is the report's.
//! - **Part.** A cover that declares `parts = { whole = "<link>" }`
//!   ([`ArtifactCover::parts_whole`]) reads a listing in parts
//!   ([`NameListing::Parted`]) as assessed whole: each name listed is a target as
//!   above, and each part is one target, the artifact the part is, reached only
//!   through `<link>` (by a document that counts and writes the part's name under it,
//!   the one way a name is reached, by the one rule `cover::part_reach`). A part that
//!   is not reached is a
//!   gap of the covering link, with its strength, or `warn` when its `parts` lower
//!   it ([`ArtifactCover::part_severity`]), whatever was read of it and whatever
//!   kept it from being listed whole ([`PartRead`]): one read with no name found in
//!   it is no exception, since what keeps it from being listed whole may make a name,
//!   so whether it holds one cannot be told. A part in another space than `<link>`'s
//!   cannot be reached at all: it is a problem of the link
//!   ([`CoverProblem::PartOfAnotherSpace`]), whatever its strength, and nothing of
//!   the link is assessed ([`Assessed::Unsound`]). A cover that declares no `parts`
//!   reads a listing in parts as one that is not the whole ([`Assessed::NotWhole`]).
//! - **Selects nothing.** A link to artifacts whose selection takes nothing of what
//!   is assessed whole.
//!
//! The listings are an argument: [`Listings::NotAsked`] for a command that reads no
//! cover of artifacts, which then has the completeness [`Completeness::NotAsked`],
//! and never a gap of an artifact. Nothing here reads a listing but through
//! [`ListedNames::of`].
//!
//! [`BookCover`]: super::schema::BookCover
//! [`LinkKind::cover`]: super::schema::LinkKind::cover
//! [`ArtifactLinkKind::cover`]: super::schema::ArtifactLinkKind::cover
//! [`ArtifactCover::parts_whole`]: super::schema::ArtifactCover::parts_whole
//! [`ArtifactCover::part_severity`]: super::schema::ArtifactCover::part_severity
//! [`NameListing::Parted`]: super::artifact::NameListing::Parted
//! [`PartRead`]: super::artifact::PartRead

use std::collections::BTreeMap;

use crate::domain::id::DocId;
use crate::domain::nonempty::{NonEmptySet, NonEmptyVec};

use super::artifact::{
    ArtifactKey, ArtifactName, Completeness, ListedNames, ListingPart, Listings, Selection, Space,
};
use super::build::Shelf;
pub use super::cover::CoverMiss;
use super::cover::{
    ListingRead, counts, covering_reach, decided_of, part_reach, read_listing, whole_space_of,
};
use super::ledger::Ledger;
use super::schema::{ArtifactCover, BookCover, BookName, CoverSeverity, EntryName, PartSeverity};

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

/// How a document that counts stands with one covering link into its book: the
/// link, and how the document stands with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocCover {
    link: CoverLink,
    severity: CoverSeverity,
    stands: DocStands,
}

impl DocCover {
    /// The covering link.
    pub fn link(&self) -> &CoverLink {
        &self.link
    }

    /// How strongly the link expects the documents it selects to be reached, whether
    /// or not this document stands in a gap of it.
    pub fn severity(&self) -> CoverSeverity {
        self.severity
    }

    /// How the document stands with the link.
    pub fn stands(&self) -> &DocStands {
        &self.stands
    }
}

/// How a document that counts stands with a covering link into its book
/// ([`DocCover`]): decided by [`assess`] alone, and the gap of the document is made
/// from the same decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocStands {
    /// The link expects the document, and these documents that count reach it.
    Reached(NonEmptySet<DocId>),
    /// The link expects the document and nobody reaches it: a gap, of the strength of
    /// the link ([`DocCover::severity`]).
    Gap,
    /// The link does not expect the document ([`BookCover`] says which it expects):
    /// no gap, and no notice.
    ///
    /// [`BookCover`]: super::schema::BookCover
    NotSelected,
}

/// How a name that a selection takes stands with the covering link that expects it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameCover {
    /// A document that counts writes it under the link.
    Reached,
    /// Nobody reaches it: a gap.
    Gap,
}

/// How a part that a listing could not list whole stands with the cover that takes
/// it whole, through the link the cover names for its parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartCover {
    /// A document that counts writes the part's name under that link.
    Reached,
    /// Nobody reaches it: a gap, whatever was read of it. A part read with no name
    /// found in it is no exception: something in it may make a name the adapter does
    /// not see, so whether it holds one cannot be told.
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

/// The answer of [`assess`]: what the covering links expect and do not reach, and how
/// complete each listing of names is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverAssessment {
    /// How each document that counts stands with each covering link into its book.
    by_doc: BTreeMap<DocId, Vec<DocCover>>,
    gaps: BTreeMap<(CoverTarget, BookName, EntryName), CoverGap>,
    links: Vec<LinkCover>,
    listed: ListedNames,
}

impl Default for CoverAssessment {
    /// The assessment of a shelf where no link covers: nothing is expected, so
    /// nothing is a gap, and no listing was asked.
    fn default() -> Self {
        Self {
            by_doc: BTreeMap::new(),
            gaps: BTreeMap::new(),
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

    /// How the document `id` stands with each covering link into its book, in the
    /// order the declaration writes the books and their links; none when the document
    /// does not count or no link covers its book.
    pub fn covers_of(&self, id: DocId) -> &[DocCover] {
        self.by_doc.get(&id).map_or(&[], Vec::as_slice)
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
/// The one place a gap, the completeness of a listing and a selection that takes
/// nothing are decided (the rules are on the module page). It reads what the covering
/// links reach from the documents that count, once, from the same shelf and ledger;
/// of the ledger it reads what was decided of each document, and no record of the
/// kind exempt.
pub fn assess(shelf: &Shelf, ledger: &Ledger, listings: &Listings) -> CoverAssessment {
    let decided = |id| decided_of(ledger, id);
    let reached = covering_reach(shelf, decided);
    let listed = ListedNames::of(listings);

    let mut gaps = BTreeMap::new();

    // The documents: each that counts stands with every covering link into its book as
    // the link's cover says (`BookCover`): not selected, reached, or a gap. The gap is
    // made in the branch that decides it.
    let mut covering: BTreeMap<&BookName, Vec<(&BookName, &EntryName, &BookCover)>> =
        BTreeMap::new();
    for (book, schema) in shelf.schema().books() {
        for (name, kind) in schema.links() {
            if let Some(cover) = &kind.cover {
                covering
                    .entry(&kind.target)
                    .or_default()
                    .push((book, name, cover));
            }
        }
    }
    let mut by_doc: BTreeMap<DocId, Vec<DocCover>> = BTreeMap::new();
    for doc in shelf.docs().values() {
        if !counts(decided(doc.id())) {
            continue;
        }
        for (book, link, cover) in covering.get(&doc.key().book).into_iter().flatten() {
            let stands = if !doc.is_expected_by(cover) {
                DocStands::NotSelected
            } else if let Some(from) = reached
                .doc_from(doc.id(), book, link)
                .and_then(|from| NonEmptySet::from_set(from.clone()).ok())
            {
                DocStands::Reached(from)
            } else {
                let target = CoverTarget::Doc(doc.id());
                gaps.insert(
                    (target.clone(), (*book).clone(), (*link).clone()),
                    CoverGap {
                        target,
                        book: (*book).clone(),
                        link: (*link).clone(),
                        severity: cover.severity(),
                    },
                );
                DocStands::Gap
            };
            by_doc.entry(doc.id()).or_default().push(DocCover {
                link: CoverLink {
                    book: (*book).clone(),
                    link: (*link).clone(),
                },
                severity: cover.severity(),
                stands,
            });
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
                ListingRead::NotWhole => Assessed::NotWhole,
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
                            PartCover::Gap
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
                        let state = if reached.artifact_from(book, link, name).is_some() {
                            NameCover::Reached
                        } else {
                            NameCover::Gap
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
        by_doc,
        gaps,
        links,
        listed,
    }
}
