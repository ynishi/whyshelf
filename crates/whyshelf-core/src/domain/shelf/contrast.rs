//! The shelf at two revisions, side by side: each document on the side or sides it is
//! on, with what it is there, and per book and per covering link what each side
//! holds. Each side is read and assessed by its own declaration and ledger, and
//! compared by nothing but the values its assessment gave.
//!
//! | # | rule |
//! |---|---|
//! | C1 | a row for every identity the standings of a side that was read list, the identities taken in the one place [`impact`](super::impact) takes them; a side whose declaration cannot be used ([`EndView::Undeclared`]) gives no row, no book and no link |
//! | C2 | an identity is on a side when its file there is valid, invalid, or may be held by a file whose identity cannot be read or by a side of a merge conflict ([`DocPresence`], other than `Gone`); it is on neither when it is gone at both (only a record has it), and then it is no row |
//! | C3 | what a document is on a side ([`SideDoc`]): its file ([`DocFile`], the presence of it; a valid one with its key and its file there, which its hash does not cover, so a document renamed or moved is not the same at both), its standing ([`Assessment::standing_of`]) and its holding ([`Assessment::holding`], with the names it stands on that cannot be told), all of one side |
//! | C4 | whether the content is the same ([`ContrastRow::content`]): on both sides and valid at both, the hashes compared, [`Content::Same`] or [`Content::Differs`]; on both and not valid at one or both, [`Content::Unreadable`] naming those sides; on one side only, [`Content::OnlyOneSide`] |
//! | C5 | a book of a side's declaration ([`BookSide`]): its files counted ([`Shelf::tally_by_book`]), the documents on that side in the book by the kind of their standing, and how many of them cannot be told ([`Holding::CannotTell`]; one that does not hold is not counted, whatever names it stands on that cannot be told) |
//! | C6 | a covering link of a side's declaration ([`LinkSide`]): its strength, its gaps (the targets of the gaps of [`Assessment::cover`] through it), and, for a link to artifacts, how complete the listing of its selection is and what it is assessed as, both from [`Assessment::cover`]; a covering link into a book lists no names |
//! | C7 | the gaps of a link on one side only ([`LinkContrast::only_gaps`], a [`GapsCompared`]): the targets that are gaps at one side and not at the other, compared only for a link both sides declare (else one side) and, for a link to artifacts, only when both sides listed every name its selection takes (else not listed whole: a side that could not list them whole proves no gap of a name, so a difference against it would call every gap of the other side new) |
//!
//! A book or a link is on the sides whose declaration declares it ([`OnSides`]); a side
//! that is not read declares none.

use std::collections::{BTreeMap, BTreeSet};

use crate::domain::id::DocId;
use crate::domain::location::RelPath;
use crate::domain::nonempty::NonEmptyVec;

use super::artifact::Completeness;
use super::build::{BookTally, DocPresence, DocProblem, MayHold, Shelf};
use super::committed::Committed;
use super::coverage::{Assessed, CoverTarget};
use super::doc::{DocHash, DocKey};
use super::ends::rows_of;
use super::freshness::{Assessment, Holding, Standing, StandingKind};
use super::kept::Kept;
use super::schema::{BookName, CoverSeverity, EntryName, Undeclared};
use super::sides::OnSides;

/// One side as [`contrast`] reads it: its shelf and its assessment, or why its
/// declaration cannot be used.
#[derive(Debug, Clone, Copy)]
pub enum EndView<'a> {
    /// The side was read and assessed by its own declaration.
    Read {
        /// The shelf, built by the side's declaration.
        shelf: &'a Shelf,
        /// The assessment of the shelf and the side's ledger.
        assessment: &'a Assessment,
    },
    /// The side's declaration has problems, or there is none.
    Undeclared(&'a Undeclared),
}

/// The file of a document on one side: the presence of it, of a document that is
/// there ([`DocPresence`] but `Gone`, which is on no side).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocFile {
    /// A valid document.
    Valid {
        /// Its key there.
        key: DocKey,
        /// Its file there.
        origin: RelPath,
        /// Its hash (which covers neither the key nor the place of the file).
        hash: DocHash,
    },
    /// One or more files carry the identity, and they are invalid.
    Invalid {
        /// Every problem of every file.
        problems: NonEmptyVec<DocProblem>,
    },
    /// No file is known to carry it, and these may.
    Unknown(MayHold),
}

impl DocFile {
    /// The file of a presence; none for one that is gone (C2).
    fn of(presence: DocPresence) -> Option<Self> {
        match presence {
            DocPresence::Valid { key, origin, hash } => Some(Self::Valid { key, origin, hash }),
            DocPresence::Invalid { problems, .. } => Some(Self::Invalid { problems }),
            DocPresence::Unknown(may) => Some(Self::Unknown(may)),
            DocPresence::Gone => None,
        }
    }

    /// The hash of a valid document; none otherwise.
    fn valid_hash(&self) -> Option<&DocHash> {
        match self {
            Self::Valid { hash, .. } => Some(hash),
            Self::Invalid { .. } | Self::Unknown(_) => None,
        }
    }
}

/// What a document is on one side (C3). Made by [`contrast`] alone, from one side's
/// shelf and assessment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SideDoc {
    file: DocFile,
    standing: Standing,
    holding: Holding,
}

impl SideDoc {
    /// Its file there.
    pub fn file(&self) -> &DocFile {
        &self.file
    }

    /// Where it stands there.
    pub fn standing(&self) -> &Standing {
        &self.standing
    }

    /// Whether its approval holds there, with the names that cannot be told.
    pub fn holding(&self) -> &Holding {
        &self.holding
    }
}

/// Whether the content of a document is the same at both sides (C4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    /// Valid at both, with one hash.
    Same,
    /// Valid at both, with two hashes.
    Differs,
    /// Not valid at these sides, so the content cannot be compared.
    Unreadable(OnSides<()>),
    /// On one side only.
    OnlyOneSide,
}

/// One document, on the side or sides it is on. Made by [`contrast`] alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContrastRow {
    id: DocId,
    sides: OnSides<SideDoc>,
}

impl ContrastRow {
    /// The document.
    pub fn id(&self) -> DocId {
        self.id
    }

    /// What it is on each side it is on.
    pub fn sides(&self) -> &OnSides<SideDoc> {
        &self.sides
    }

    /// Whether its content is the same at both sides (C4): the one place it is told.
    pub fn content(&self) -> Content {
        let OnSides::Both { before, after } = &self.sides else {
            return Content::OnlyOneSide;
        };
        match (before.file.valid_hash(), after.file.valid_hash()) {
            (Some(was), Some(is)) if was == is => Content::Same,
            (Some(_), Some(_)) => Content::Differs,
            (None, Some(_)) => Content::Unreadable(OnSides::Before(())),
            (Some(_), None) => Content::Unreadable(OnSides::After(())),
            (None, None) => Content::Unreadable(OnSides::Both {
                before: (),
                after: (),
            }),
        }
    }
}

/// A book on one side (C5). Made by [`contrast`] alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookSide {
    tally: BookTally,
    kinds: BTreeMap<StandingKind, usize>,
    cannot_tell: usize,
}

impl BookSide {
    /// Its files, counted.
    pub fn tally(&self) -> BookTally {
        self.tally
    }

    /// Its documents on the side, by the kind of their standing; a kind no document
    /// has is not listed.
    pub fn kinds(&self) -> &BTreeMap<StandingKind, usize> {
        &self.kinds
    }

    /// How many of its documents cannot be told ([`Holding::CannotTell`]).
    pub fn cannot_tell(&self) -> usize {
        self.cannot_tell
    }
}

/// A book, on the sides that declare it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookContrast {
    book: BookName,
    sides: OnSides<BookSide>,
}

impl BookContrast {
    /// The book.
    pub fn book(&self) -> &BookName {
        &self.book
    }

    /// What it is on each side that declares it.
    pub fn sides(&self) -> &OnSides<BookSide> {
        &self.sides
    }
}

/// What a covering link expects, on one side: documents of a book, or the names a
/// selection takes in a space, with how complete their listing is and what the link is
/// assessed as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoverListing {
    /// A covering link into a book: the documents of the book.
    Docs,
    /// A covering link to artifacts.
    Names {
        /// How complete the listing of the names its selection takes is.
        completeness: Completeness,
        /// What the link is assessed as.
        assessed: Assessed,
    },
}

/// A covering link on one side (C6). Made by [`contrast`] alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkSide {
    severity: CoverSeverity,
    gaps: BTreeSet<CoverTarget>,
    listing: CoverListing,
}

impl LinkSide {
    /// How strongly the link expects its targets to be reached.
    pub fn severity(&self) -> CoverSeverity {
        self.severity
    }

    /// The targets it expects that nobody reaches and nothing exempts.
    pub fn gaps(&self) -> &BTreeSet<CoverTarget> {
        &self.gaps
    }

    /// What it expects, and for a link to artifacts how complete their listing is.
    pub fn listing(&self) -> &CoverListing {
        &self.listing
    }

    /// Whether its gaps are all there are: always for documents of a book, and for
    /// names only when every name the selection takes was listed.
    fn listed_whole(&self) -> bool {
        match &self.listing {
            CoverListing::Docs => true,
            CoverListing::Names { completeness, .. } => completeness.is_all(),
        }
    }
}

/// The gaps of a link that are at one side and not at the other (C7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnlyGaps {
    /// Gaps before and not after.
    pub before: BTreeSet<CoverTarget>,
    /// Gaps after and not before.
    pub after: BTreeSet<CoverTarget>,
}

/// Whether the gaps of a link were compared between the sides, and if not why (C7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GapsCompared {
    /// Both sides declare it and their gaps are all there are: the gaps at one side only.
    Compared(OnlyGaps),
    /// One side alone declares it: there is nothing to compare with.
    OneSide,
    /// Both sides declare it, a link to artifacts, and a side did not list every name
    /// its selection takes: that side proves no gap of a name, so a difference against
    /// it would tell every gap of the other as new.
    NotListedWhole,
}

/// A covering link, on the sides that declare it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkContrast {
    book: BookName,
    link: EntryName,
    sides: OnSides<LinkSide>,
}

impl LinkContrast {
    /// The book that declares the link.
    pub fn book(&self) -> &BookName {
        &self.book
    }

    /// The link.
    pub fn link(&self) -> &EntryName {
        &self.link
    }

    /// What it is on each side that declares it.
    pub fn sides(&self) -> &OnSides<LinkSide> {
        &self.sides
    }

    /// The gaps at one side and not at the other (C7): the one place they are told, or
    /// why they are not compared.
    pub fn only_gaps(&self) -> GapsCompared {
        let OnSides::Both { before, after } = &self.sides else {
            return GapsCompared::OneSide;
        };
        if !(before.listed_whole() && after.listed_whole()) {
            return GapsCompared::NotListedWhole;
        }
        GapsCompared::Compared(OnlyGaps {
            before: before.gaps.difference(&after.gaps).cloned().collect(),
            after: after.gaps.difference(&before.gaps).cloned().collect(),
        })
    }
}

/// The two sides, side by side: every document in the order of the identities, every
/// book and every covering link in the order of their names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contrast {
    /// Every document either side has (C1, C2).
    pub rows: Vec<ContrastRow>,
    /// Every book either side declares (C5).
    pub books: Vec<BookContrast>,
    /// Every covering link either side declares (C6).
    pub links: Vec<LinkContrast>,
}

/// A side that was read.
#[derive(Debug, Clone, Copy)]
struct Read<'a> {
    shelf: &'a Shelf,
    assessment: &'a Assessment,
}

impl<'a> Read<'a> {
    fn of(end: EndView<'a>) -> Option<Self> {
        match end {
            EndView::Read { shelf, assessment } => Some(Self { shelf, assessment }),
            EndView::Undeclared(_) => None,
        }
    }

    /// What the document `id` is on this side, or none when it is not on it (C2, C3).
    fn doc(self, id: DocId) -> Option<SideDoc> {
        let file = DocFile::of(self.shelf.state_of(id).presence())?;
        Some(SideDoc {
            file,
            standing: self.assessment.standing_of(id),
            holding: self.assessment.holding(self.shelf, id),
        })
    }

    /// Every book this side declares, with its documents among `docs` (C5).
    fn books<'d>(
        self,
        docs: impl Iterator<Item = (DocId, &'d SideDoc)>,
    ) -> BTreeMap<BookName, BookSide> {
        let mut books: BTreeMap<BookName, BookSide> = self
            .shelf
            .tally_by_book()
            .into_iter()
            .map(|(book, tally)| {
                let side = BookSide {
                    tally,
                    kinds: BTreeMap::new(),
                    cannot_tell: 0,
                };
                (book, side)
            })
            .collect();
        for (id, doc) in docs {
            let Some(side) = self.shelf.book_of(id).and_then(|book| books.get_mut(book)) else {
                continue;
            };
            *side.kinds.entry(doc.standing.kind()).or_default() += 1;
            if matches!(doc.holding, Holding::CannotTell { .. }) {
                side.cannot_tell += 1;
            }
        }
        books
    }

    /// Every covering link this side declares (C6).
    fn links(self) -> BTreeMap<(BookName, EntryName), LinkSide> {
        let cover = self.assessment.cover();
        let gaps = |book: &BookName, link: &EntryName| -> BTreeSet<CoverTarget> {
            cover
                .gaps()
                .filter(|gap| gap.book() == book && gap.link() == link)
                .map(|gap| gap.target().clone())
                .collect()
        };
        let mut links = BTreeMap::new();
        for book in self.shelf.schema().books().values() {
            for (link, kind) in book.links().iter() {
                if let Some(severity) = kind.cover {
                    let side = LinkSide {
                        severity,
                        gaps: gaps(book.name(), link),
                        listing: CoverListing::Docs,
                    };
                    links.insert((book.name().clone(), link.clone()), side);
                }
            }
        }
        for found in cover.links() {
            let side = LinkSide {
                severity: found.severity(),
                gaps: gaps(found.book(), found.link()),
                listing: CoverListing::Names {
                    completeness: found.completeness().clone(),
                    assessed: found.assessed().clone(),
                },
            };
            links.insert((found.book().clone(), found.link().clone()), side);
        }
        links
    }
}

/// The two sides side by side (the rules on the page of the module): the one maker of
/// a [`ContrastRow`], a [`SideDoc`], a [`BookSide`] and a [`LinkSide`].
pub fn contrast(before: EndView<'_>, after: EndView<'_>) -> Contrast {
    let (was, is) = (Read::of(before), Read::of(after));
    let ids = rows_of([was, is].into_iter().flatten().map(|end| end.assessment));
    let rows: Vec<ContrastRow> = ids
        .into_iter()
        .filter_map(|id| {
            let sides = OnSides::of(
                was.and_then(|end| end.doc(id)),
                is.and_then(|end| end.doc(id)),
            )?;
            Some(ContrastRow { id, sides })
        })
        .collect();
    let mut books_before = was
        .map(|end| {
            end.books(
                rows.iter()
                    .filter_map(|row| row.sides.before().map(|doc| (row.id, doc))),
            )
        })
        .unwrap_or_default();
    let mut books_after = is
        .map(|end| {
            end.books(
                rows.iter()
                    .filter_map(|row| row.sides.after().map(|doc| (row.id, doc))),
            )
        })
        .unwrap_or_default();
    let names: BTreeSet<BookName> = books_before
        .keys()
        .chain(books_after.keys())
        .cloned()
        .collect();
    let books = names
        .into_iter()
        .filter_map(|book| {
            let sides = OnSides::of(books_before.remove(&book), books_after.remove(&book))?;
            Some(BookContrast { book, sides })
        })
        .collect();
    let mut links_before = was.map(Read::links).unwrap_or_default();
    let mut links_after = is.map(Read::links).unwrap_or_default();
    let keys: BTreeSet<(BookName, EntryName)> = links_before
        .keys()
        .chain(links_after.keys())
        .cloned()
        .collect();
    let links = keys
        .into_iter()
        .filter_map(|key| {
            let sides = OnSides::of(links_before.remove(&key), links_after.remove(&key))?;
            let (book, link) = key;
            Some(LinkContrast { book, link, sides })
        })
        .collect();
    Contrast { rows, books, links }
}

/// What stops the gate of `contrast`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GateStop {
    /// The ledger before is not kept whole after ([`Kept::passes`]).
    LedgerNotWhole,
    /// What the change wrote was not committed by those the base's map lets write it,
    /// or who did cannot be told ([`Committed::passes`]).
    NotCommittedByTheirNames,
}

/// Whether the gate of `contrast` passes: the one place its pass and fail are read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContrastGate {
    /// Nothing stops it.
    Passes,
    /// What stops it, in the order of [`GateStop`].
    Stopped(NonEmptyVec<GateStop>),
}

impl ContrastGate {
    /// The gate of a change whose ledger is `kept` and whose writers are `committed`:
    /// it reads whether each passes, and nothing else.
    pub fn of(kept: &Kept, committed: &Committed) -> Self {
        let mut stops = Vec::new();
        if !kept.passes() {
            stops.push(GateStop::LedgerNotWhole);
        }
        if !committed.passes() {
            stops.push(GateStop::NotCommittedByTheirNames);
        }
        match NonEmptyVec::from_vec(stops) {
            Ok(stops) => Self::Stopped(stops),
            Err(_) => Self::Passes,
        }
    }

    /// Whether it passes: [`ContrastGate::Passes`].
    pub fn passes(&self) -> bool {
        matches!(self, Self::Passes)
    }
}

#[cfg(test)]
#[path = "contrast/tests.rs"]
mod tests;
