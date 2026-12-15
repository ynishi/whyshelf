//! What a shelf shows of what it costs to keep, and where to look first: [`findings`]
//! tells the signs the ledger, the declaration, the listings of the adapters and the
//! links among the documents show, and nothing they do not. It never says what an edit
//! meant (whyshelf does not guess it): a sign is a count, a declaration that is there
//! or not, what an adapter listed, or a place in an order of the links and of the
//! approvals. The kinds that tell where to look first
//! ([`Finding::LeftBehind`], [`Finding::DeepChain`], [`Finding::Wide`] and
//! [`Finding::OldTop`]) read the links and the order of the approvals alone, and are
//! defined in [the shape of the links](#the-shape-of-the-links).
//!
//! # The findings
//!
//! | finding | when | what it carries |
//! |---|---|---|
//! | [`Finding::WholeFiles`] | a document's `Depends` link in the space `file` names a file; the adapter of another space lists one name or more in that file alone (all of them, or at least those); and no link of the document in that space names one of them | the document, the link, the file, the space, whether the names listed are all of them ([`WholeListing`]), and how many approvals made again the file is an origin of |
//! | (none) | as above, but the file is a part of the listing ([`NameListing::Parted`]) and a cover of the document's book in that space, whose own listing has the file as a part, takes its parts whole through the link that names the file ([`ArtifactCover::parts_whole`](super::schema::ArtifactCover::parts_whole); the cover's listing is [`PartsTaken`]'s). A file the selection of the cover does not take is not one of its parts, so it is told | the part is taken whole, as the cover reads it |
//! | [`Finding::Unlisted`] | the adapter of a space reads the selection of the file alone, and can tell no name of it: it lists nothing ([`NameListing::CannotList`]), a listing cut short ([`NameListing::Some`]) or in parts ([`NameListing::Parted`]) found no name, or the part that is the file could not be read ([`PartRead::Unread`]); only a listing that is the whole ([`NameListing::All`]) with no name is a file with no name in it, and no finding; nor is a file that is a part of the listing and which a cover of that space takes whole ([`PartsTaken`]), since the cover reads it by the name of the file | the file, the space, and why; never read as a file with no name in it |
//! | [`Finding::AgainUndeclared`] | a document or an artifact is the origin of at least [`AGAIN_AT_LEAST`] approvals made again ([`stats::of`]), and no declaration names it ([`Ledger::declarations_naming_doc`], [`Ledger::declarations_naming_artifact`]) | the origin and the count |
//! | [`Finding::SharedArtifact`] | an artifact two documents or more name in a `Depends` link is the origin of an approval made again | the artifact, the documents, the count |
//! | [`Finding::Absent`] | a name pinned by an approval that stands has nothing behind it now ([`GoneNames`]) | the name and the documents that pin it |
//! | [`Finding::LeftBehind`] | a document is approved, and some document below it was approved after it | the document, how many below it were approved after it, how many are below it, and the rank |
//! | [`Finding::DeepChain`] | a document stands on no valid document outside itself and a chain of links goes down from it | the document at the top, the depth of the chain, one document at the end of a longest chain, and the rank |
//! | [`Finding::Wide`] | a document is named by the `Depends` links of one document or more | the document, how many name it, how many are below it, and the rank |
//! | [`Finding::OldTop`] | a document is approved and has one document below it or more | the document, the place `within` three orders, its depth, how many are below it, and the rank |
//!
//! A space whose adapter reads no selection at all
//! ([`SelectionCheck::CannotList`](super::artifact::SelectionCheck::CannotList)) is not
//! asked about any file, and is named in [`Findings::not_asked_spaces`]. A space that
//! does not read the selection of one file ([`FileListing::NotASelection`]) is no
//! space that file is listed in, and no finding.
//!
//! What is asked of the adapters is [`ListingAsks::of`]: each file a `Depends` link in
//! the space `file` names, each with the selection of it alone, put to every other
//! space. The space `file` is the one [`PATH_ONLY_SPACE`] names, the space of the
//! adapter of the files.
//!
//! # The order
//!
//! The findings are in the order of the table, one kind after another. Within each of
//! the first five kinds the costliest come first, with every tie broken by a key so
//! the order is the same every time ([`Rank::InOrder`]). [`findings`] returns them
//! all; a cap is the answer's to put.
//!
//! - `WholeFiles`: the most approvals made again (`again`) first, then by file, space,
//!   document (by identity) and link.
//! - `Unlisted`: by file and space.
//! - `AgainUndeclared`: the most approvals made again (`count`) first, then documents
//!   before artifacts, documents by key then identity, artifacts by space and name
//!   (as [`stats::of`] orders its origins).
//! - `SharedArtifact`: the most documents standing on it first, then the most
//!   approvals made again (`again`), then by space and name.
//! - `Absent`: by space and name.
//!
//! The kinds of the shape of the links are in the order each of them says below, and a
//! key never breaks a tie in it: entries that are equal in the whole order share a
//! rank ([`Rank::Tied`]), so what is shown of a kind does not depend on a key, a book,
//! a file or the day a document was added.
//!
//! # The shape of the links
//!
//! The kinds [`Finding::LeftBehind`], [`Finding::DeepChain`], [`Finding::Wide`] and
//! [`Finding::OldTop`] are where to look first. Each reads the `Depends` links among
//! the valid documents of the shelf and the order of the approvals in the ledger, and
//! nothing else: no threshold, no score, nothing read from the clock, and none of them
//! is a failure of `check`. Two runs over the same shelf and ledger tell the same
//! list on any day.
//!
//! - **below** a document: the valid documents whose `Depends` links reach it,
//!   transitively, the document itself left out: what `reach` finds downstream of it.
//! - **dependants** of a document: the valid documents whose `Depends` links name it,
//!   the document itself left out.
//! - **depth** of a document: how many links the longest chain down from it has,
//!   each link from a document to one that stands on it. Documents that stand on one
//!   another in a cycle are one level (`check` tells the cycle).
//! - **approved** of a document: the time of the earliest approval of the content that
//!   stands now ([`Readers::earliest`](super::ledger::Readers::earliest)); none when
//!   no approval stands (it was never approved, or its latest decision is no
//!   approval). Times are only compared with each other: the clock and the day a
//!   document was added are not read.
//! - **after** a document: the documents below it whose approved time is strictly
//!   later than its own. Approvals made in one run of `judge` have one time, so they
//!   were made together and none is after another. A document below with no approval
//!   standing, or whose earliest approval standing is not later, is not counted.
//!
//! | kind | listed when | order |
//! |---|---|---|
//! | `LeftBehind` | the document is approved and `after` is one or more | `after` first (the most), then below (the most), then approved (the earliest) |
//! | `DeepChain` | the document stands on no valid document outside itself (for a cycle, outside the cycle) and its depth is one or more; one entry for a chain, by its top (the first member by key then identity when the top is a cycle), with `bottom` the end of a longest chain down from it: at each step the dependant whose depth is one less, the first by key then identity | depth (the deepest), then the earliest approved of the members of the top (the earliest, none last), so which member names a cycle never moves it |
//! | `Wide` | the document has one dependant or more | dependants (the most), then below (the most), then approved (the earliest, none last) |
//! | `OldTop` | the document is approved and has one document below it or more | `within` (the least), then approved (the earliest) |
//!
//! `within` of an `OldTop` is the smallest `k` such that the document is among the
//! first `k` of each of three orders of the documents listed for it: the deepest
//! (depth, the most first), the widest (below, the most first) and the oldest
//! (approved, the earliest first). It is a place, not a score, and it is relative to
//! the shelf: a document added elsewhere can move the `within` of every other.
//!
//! Each of the four kinds carries `rank`, the competition rank of the entry in its
//! order: entries equal in the whole order of the kind share a rank, and the next
//! takes the place after them (1, 2, 2, 4). [`Finding::rank`] tells it as
//! [`Rank::Tied`]. Inside a tie the entries are listed by key, then identity, which is
//! how they are presented and never what is shown: the cut is the answer's, and it
//! keeps a tie whole.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroUsize;

use crate::domain::id::DocId;
use crate::domain::nonempty::NonBlank;

use super::artifact::{ArtifactKey, ArtifactName, NameListing, PartRead, Selection, Space};
use super::build::Shelf;
use super::coverage::{Assessed, CoverAssessment};
use super::ledger::{GoneNames, Ledger, PATH_ONLY_SPACE};
use super::schema::{ArtifactPropagation, BookName, EntryName};
use super::stats::{self, Origin};

/// How many approvals made again a document or an artifact is the origin of, at
/// least, before it is a [`Finding::AgainUndeclared`] when no declaration names it.
pub const AGAIN_AT_LEAST: usize = 2;

/// What the adapter of a space said of the names in one file, asked with the
/// selection of that file alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileListing {
    /// The space does not read that selection, with why: the file is no candidate of
    /// the space, and no finding.
    NotASelection(NonBlank),
    /// What it listed. Its reading (all, at least, in parts, none could be listed) is
    /// [`findings`]', in one place.
    Listed(NameListing),
}

/// What was asked of the adapters, by [`ListingAsks::of`]: the files, each with the
/// selection of it alone, and the spaces they are put to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListingAsks {
    files: BTreeMap<ArtifactKey, Selection>,
    spaces: Vec<Space>,
}

impl ListingAsks {
    /// The files a `Depends` link in the space `file` names in a valid document of
    /// `shelf`, each once, and the spaces of `spaces` but `file`, in their order.
    pub fn of(shelf: &Shelf, spaces: &BTreeSet<Space>) -> Self {
        let mut files = BTreeMap::new();
        for doc in shelf.docs().values() {
            for (_, link) in doc.artifact_links_of(ArtifactPropagation::Depends) {
                for artifact in link {
                    let key = artifact.key();
                    if !is_file_space(key.space()) || files.contains_key(key) {
                        continue;
                    }
                    // A name is never empty, so the selection of it alone is one.
                    if let Some(selection) = alone(key.name()) {
                        files.insert(key.clone(), selection);
                    }
                }
            }
        }
        let spaces = spaces
            .iter()
            .filter(|space| !is_file_space(space))
            .cloned()
            .collect();
        Self { files, spaces }
    }

    /// The files, each with the selection of it alone, by name.
    pub fn files(&self) -> impl Iterator<Item = (&ArtifactKey, &Selection)> {
        self.files.iter()
    }

    /// The spaces the files are put to.
    pub fn spaces(&self) -> &[Space] {
        &self.spaces
    }
}

/// The selection that takes the name `name` alone; none for no text, which no name is.
fn alone(name: &ArtifactName) -> Option<Selection> {
    Selection::new(vec![name.as_str().to_owned()], Vec::new()).ok()
}

/// Whether `space` is the space of the files.
fn is_file_space(space: &Space) -> bool {
    space.as_str() == PATH_ONLY_SPACE
}

/// What the adapters answered of [`ListingAsks`]: for each file and space asked, what
/// was listed, and the spaces that read no selection, not asked further.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FileListings {
    listed: BTreeMap<(ArtifactKey, Space), FileListing>,
    not_asked: BTreeSet<Space>,
}

impl FileListings {
    /// No answer yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// What `space` said of `file`; nothing is kept of a space that was told not asked
    /// ([`not_asked`](Self::not_asked)).
    pub fn insert(&mut self, file: ArtifactKey, space: Space, listing: FileListing) {
        if !self.not_asked.contains(&space) {
            self.listed.insert((file, space), listing);
        }
    }

    /// That `space` reads no selection, so no file was put to it: what it said of the
    /// files before is dropped, so a space is never both not asked and a source of
    /// findings.
    pub fn not_asked(&mut self, space: Space) {
        self.listed.retain(|(_, of), _| *of != space);
        self.not_asked.insert(space);
    }
}

/// The parts the covers of the books take whole, as the assessment of coverage read
/// them from what the adapter listed of each cover's selection: for a covering link
/// of a book that declares `parts = { whole = "<link>" }`, each file the listing of
/// its selection could not list whole, which the cover takes whole through `<link>`.
///
/// [`findings`] reads it for the one question of whether a part is the cover's to
/// read: a document that names a file whole through `<link>` is not told for it
/// ([`Finding::WholeFiles`]), and a part no name can be told of is not unlisted
/// ([`Finding::Unlisted`]). A file the selection of the cover does not take is not in
/// it, so such a file is a finding as any other.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PartsTaken(BTreeSet<(BookName, Space, EntryName, ArtifactKey)>);

impl PartsTaken {
    /// None taken.
    pub fn new() -> Self {
        Self::default()
    }

    /// What the covers take whole, as the assessment of coverage read it: for each
    /// covering link that declares a link for its parts, each part of its listing, when
    /// the listing is assessed ([`Assessed::Whole`]). This is the one place that reads
    /// it; `cover` and `check` tell the same parts from the same assessment.
    pub fn of(cover: &CoverAssessment) -> Self {
        let mut taken = Self::new();
        for link in cover.links() {
            let (Some(whole), Assessed::Whole { parts, .. }) =
                (link.parts_whole(), link.assessed())
            else {
                continue;
            };
            for (part, _) in parts {
                taken.insert(
                    link.book().clone(),
                    link.space().clone(),
                    whole.clone(),
                    part.key().clone(),
                );
            }
        }
        taken
    }

    /// That a covering link of `book` in `space` takes `part` whole through the link
    /// `whole` of the book.
    pub fn insert(&mut self, book: BookName, space: Space, whole: EntryName, part: ArtifactKey) {
        self.0.insert((book, space, whole, part));
    }

    /// Whether a cover of `book` in `space` takes `part` whole through `whole`.
    fn through(
        &self,
        book: &BookName,
        space: &Space,
        whole: &EntryName,
        part: &ArtifactKey,
    ) -> bool {
        self.0
            .iter()
            .any(|(b, s, w, p)| b == book && s == space && w == whole && p == part)
    }

    /// Whether any cover in `space` takes `part` whole, through whatever link.
    fn anywhere(&self, space: &Space, part: &ArtifactKey) -> bool {
        self.0.iter().any(|(_, s, _, p)| s == space && p == part)
    }
}

/// Whether the names a listing found in a file are all of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WholeListing {
    /// Every name there is.
    All,
    /// Those, and others may be there ([`NameListing::Some`] or
    /// [`NameListing::Parted`]), with why.
    AtLeast {
        /// Why the listing is not the whole.
        why: NonBlank,
    },
}

/// One sign of the table of the module page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Finding {
    /// A document names a file whole where another space lists names in it, and names
    /// none of them.
    WholeFiles {
        /// The document.
        doc: DocId,
        /// Its link that names the file.
        link: EntryName,
        /// The file.
        file: ArtifactKey,
        /// The space that lists names in it.
        space: Space,
        /// Whether those are all of them.
        listing: WholeListing,
        /// How many approvals made again the file is an origin of.
        again: usize,
    },
    /// The adapter of a space could tell no name of a file, with why: it listed nothing,
    /// a listing cut short or in parts found none, or the part that is the file could
    /// not be read.
    Unlisted {
        /// The file.
        file: ArtifactKey,
        /// The space.
        space: Space,
        /// Why.
        why: NonBlank,
    },
    /// An origin of approvals made again that no declaration names.
    AgainUndeclared {
        /// The document or the artifact.
        origin: Origin,
        /// How many approvals made again it is an origin of.
        count: usize,
    },
    /// An artifact several documents stand on that changed under approvals made again.
    SharedArtifact {
        /// The artifact.
        artifact: ArtifactKey,
        /// The documents whose `Depends` links name it, two or more.
        documents: BTreeSet<DocId>,
        /// How many approvals made again it is an origin of.
        again: usize,
    },
    /// A pinned name with nothing behind it now.
    Absent {
        /// The name.
        name: ArtifactKey,
        /// The documents whose approvals that stand pin it.
        documents: BTreeSet<DocId>,
    },
    /// A document stands under others approved after it, as the page defines
    /// ("The shape of the links"): its own approval is earlier than that of at least
    /// one document below it.
    LeftBehind {
        /// The document, approved.
        doc: DocId,
        /// How many documents below it were approved after it: strictly later than its
        /// earliest approval of the content that stands now, one or more.
        after: usize,
        /// How many documents are below it, transitively.
        below: usize,
        /// Its competition rank in the order of the kind (the page, "The shape of the
        /// links").
        rank: NonZeroUsize,
    },
    /// A chain of links that goes down from a document that stands on no valid
    /// document outside itself.
    DeepChain {
        /// The document at the top: it stands on no valid document outside itself; when the
        /// top is a cycle, its first member by key then identity.
        top: DocId,
        /// The number of links of the longest chain down from it, one or more; a cycle
        /// is one level.
        depth: usize,
        /// The end of a longest chain down from it: at each step, the dependant whose
        /// depth is one less, the first by key then identity.
        bottom: DocId,
        /// Its competition rank in the order of the kind (the page, "The shape of the
        /// links").
        rank: NonZeroUsize,
    },
    /// A document named directly by the `Depends` links of one document or more.
    Wide {
        /// The document.
        doc: DocId,
        /// How many documents name it directly, one or more.
        dependants: usize,
        /// How many documents are below it, transitively.
        below: usize,
        /// Its competition rank in the order of the kind (the page, "The shape of the
        /// links").
        rank: NonZeroUsize,
    },
    /// An approved document with documents below it, placed among the deepest, the
    /// widest and the oldest of such documents: the list to read first.
    OldTop {
        /// The document, approved.
        doc: DocId,
        /// The smallest `k` such that the document is among the first `k` of each of
        /// three orders of the documents of the kind: the deepest (depth, the most
        /// first), the widest (below, the most first) and the oldest (approved, the
        /// earliest first), each ranked as `rank` is. A place, not a score; it is
        /// relative to the shelf, so a document added elsewhere can move it.
        within: usize,
        /// The depth of the document: the number of links of the longest chain down
        /// from it.
        depth: usize,
        /// How many documents are below it, transitively, one or more.
        below: usize,
        /// Its competition rank in the order of the kind (the page, "The shape of the
        /// links").
        rank: NonZeroUsize,
    },
}

/// How a finding places among the findings of its kind, which the answer cuts by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rank {
    /// In the order of the kind, each in a place of its own: a cut at a number keeps
    /// the first of them.
    InOrder,
    /// With the entries equal to it in the whole order of the kind, at this
    /// competition rank (1, 2, 2, 4): a cut at a number keeps every entry whose rank is
    /// within it, so a tie is never cut in two.
    Tied(NonZeroUsize),
}

impl Finding {
    /// How the finding places among those of its kind: in the order of the kind
    /// ([`Rank::InOrder`]) for the kinds ordered by their cost, and by competition rank
    /// ([`Rank::Tied`]) for the kinds of the shape of the links, whose entries equal in
    /// their order are not told apart.
    pub fn rank(&self) -> Rank {
        match self {
            Self::WholeFiles { .. }
            | Self::Unlisted { .. }
            | Self::AgainUndeclared { .. }
            | Self::SharedArtifact { .. }
            | Self::Absent { .. } => Rank::InOrder,
            Self::LeftBehind { rank, .. }
            | Self::DeepChain { rank, .. }
            | Self::Wide { rank, .. }
            | Self::OldTop { rank, .. } => Rank::Tied(*rank),
        }
    }
}

/// What [`findings`] tells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Findings {
    /// The findings, in the order of the module page.
    pub findings: Vec<Finding>,
    /// The spaces that read no selection, so no file was put to them, by name.
    pub not_asked_spaces: Vec<Space>,
}

/// The signs of the module page, from the documents of `shelf`, every record of
/// `ledger` ([`stats::of`], over the whole ledger), the pinned names that are gone,
/// and what the adapters listed of each file asked.
pub fn findings(
    shelf: &Shelf,
    ledger: &Ledger,
    absent: &GoneNames,
    listed: &FileListings,
    taken: &PartsTaken,
) -> Findings {
    let stats = stats::of(ledger, shelf, None);
    let again_of: BTreeMap<&ArtifactKey, usize> = stats
        .origins
        .iter()
        .filter_map(|o| match &o.origin {
            Origin::Artifact(artifact) => Some((artifact, o.count)),
            Origin::Doc { .. } => None,
        })
        .collect();

    // Each kind is made with the key it is ordered by (see "The order" on the page),
    // and ordered once, below.
    let mut wholes: Vec<(WholeKey, Finding)> = Vec::new();
    let mut unlisted = Vec::new();
    for ((file, space), listing) in &listed.listed {
        let read = match listing {
            FileListing::NotASelection(_) => continue,
            FileListing::Listed(listing) => read_listing(listing, file),
        };
        let (names, whole, taken_whole) = match read {
            Read::Names {
                names,
                whole,
                is_part,
            } => (names, whole, is_part),
            Read::Cannot { why, is_part } => {
                // A part the cover of a book takes whole is the cover's to read: it is
                // reached by the name of the file, whatever the adapter finds in it.
                if !(is_part && taken.anywhere(space, file)) {
                    unlisted.push(Finding::Unlisted {
                        file: file.clone(),
                        space: space.clone(),
                        why,
                    });
                }
                continue;
            }
        };
        // Only a listing that is the whole (`All`) can hold no name: the other readings
        // of no name are `Read::Cannot` above.
        if names.is_empty() {
            continue;
        }
        for doc in shelf.docs().values() {
            let links = doc.artifact_links();
            let in_space: Vec<_> = links
                .values()
                .filter(|link| link.kind().space == *space)
                .collect();
            let names_one = in_space
                .iter()
                .flat_map(|link| link.artifacts())
                .any(|artifact| names.contains(artifact.key().name()));
            if names_one {
                continue;
            }
            for (name, link) in links {
                let kind = link.kind();
                let names_file = is_file_space(&kind.space)
                    && kind.propagation == ArtifactPropagation::Depends
                    && link.artifacts().iter().any(|a| a.key() == file);
                if !names_file {
                    continue;
                }
                // The file is a part of the listing, and a cover of the document's
                // book in this space takes it whole through the link that names it.
                let parts_through_it =
                    taken_whole && taken.through(&doc.key().book, space, name, file);
                if parts_through_it {
                    continue;
                }
                let again = again_of.get(file).copied().unwrap_or(0);
                wholes.push((
                    (
                        Reverse(again),
                        file.clone(),
                        space.clone(),
                        doc.id(),
                        name.clone(),
                    ),
                    Finding::WholeFiles {
                        doc: doc.id(),
                        link: name.clone(),
                        file: file.clone(),
                        space: space.clone(),
                        listing: whole.clone(),
                        again,
                    },
                ));
            }
        }
    }
    wholes.sort_by(|a, b| a.0.cmp(&b.0));

    let mut undeclared: Vec<(usize, &Origin)> = Vec::new();
    for counted in &stats.origins {
        if counted.count < AGAIN_AT_LEAST {
            continue;
        }
        let declared = match &counted.origin {
            Origin::Doc { doc, .. } => ledger.declarations_naming_doc(*doc),
            Origin::Artifact(artifact) => ledger.declarations_naming_artifact(artifact),
        };
        if declared.is_empty() {
            undeclared.push((counted.count, &counted.origin));
        }
    }
    undeclared.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| stats::by_origin(a.1, b.1)));

    let mut shared: Vec<(usize, ArtifactKey, BTreeSet<DocId>)> = Vec::new();
    for counted in &stats.origins {
        let Origin::Artifact(artifact) = &counted.origin else {
            continue;
        };
        let documents: BTreeSet<DocId> = shelf
            .docs()
            .values()
            .filter(|doc| {
                doc.artifact_links_of(ArtifactPropagation::Depends)
                    .iter()
                    .any(|(_, named)| named.iter().any(|a| a.key() == artifact))
            })
            .map(|doc| doc.id())
            .collect();
        if documents.len() >= 2 {
            shared.push((counted.count, artifact.clone(), documents));
        }
    }
    shared.sort_by(|a, b| {
        b.2.len()
            .cmp(&a.2.len())
            .then_with(|| b.0.cmp(&a.0))
            .then_with(|| a.1.cmp(&b.1))
    });

    let mut gone: Vec<(ArtifactKey, BTreeSet<DocId>)> = absent
        .names()
        .map(|gone| (gone.artifact().clone(), gone.pinned_by()))
        .collect();
    gone.sort_by(|a, b| a.0.cmp(&b.0));

    let mut out: Vec<Finding> = wholes.into_iter().map(|(_, finding)| finding).collect();
    out.append(&mut unlisted);
    out.extend(
        undeclared
            .into_iter()
            .map(|(count, origin)| Finding::AgainUndeclared {
                origin: origin.clone(),
                count,
            }),
    );
    out.extend(
        shared
            .into_iter()
            .map(|(again, artifact, documents)| Finding::SharedArtifact {
                artifact,
                documents,
                again,
            }),
    );
    out.extend(
        gone.into_iter()
            .map(|(name, documents)| Finding::Absent { name, documents }),
    );
    out.extend(shape::shape(shelf, ledger));

    Findings {
        findings: out,
        not_asked_spaces: listed.not_asked.iter().cloned().collect(),
    }
}

/// What a [`Finding::WholeFiles`] is ordered by: the approvals made again, the most
/// first, then the file, the space, the document (by identity) and the link.
type WholeKey = (Reverse<usize>, ArtifactKey, Space, DocId, EntryName);

/// A listing of one file, read: the names found in it, whether they are all, and
/// whether the file is a part of it; or why no name of it can be told (none could be
/// listed, or the listing is not the whole and found none).
enum Read {
    Names {
        names: BTreeSet<ArtifactName>,
        whole: WholeListing,
        is_part: bool,
    },
    Cannot {
        why: NonBlank,
        /// Whether the file is a part of the listing.
        is_part: bool,
    },
}

/// `why`, said of what `what` is.
fn said(what: &str, why: &NonBlank) -> NonBlank {
    NonBlank::new(format!("{what}: {why}")).unwrap_or_else(|_| why.clone())
}

/// The one reading of a [`NameListing`] of the file `file`: all the names (none among
/// them, it may be), at least those (cut, or in parts, the names found in each part
/// read among them), or no name can be told: none could be listed, a listing that is
/// not the whole found none, or the part that is the file could not be read. Only
/// [`NameListing::All`] reads as no name in the file; a listing that is less than the
/// whole is never read as that.
fn read_listing(listing: &NameListing, file: &ArtifactKey) -> Read {
    match listing {
        NameListing::All(names) => Read::Names {
            names: names.clone(),
            whole: WholeListing::All,
            is_part: false,
        },
        NameListing::Some { found, why } if found.is_empty() => Read::Cannot {
            why: said("the listing was cut and found no name", why),
            is_part: false,
        },
        NameListing::Some { found, why } => Read::Names {
            names: found.clone(),
            whole: WholeListing::AtLeast { why: why.clone() },
            is_part: false,
        },
        NameListing::Parted { found, parts } => {
            let this = parts.iter().find(|part| part.key() == file);
            let unread = this.filter(|part| matches!(part.read(), PartRead::Unread));
            if let Some(part) = unread {
                return Read::Cannot {
                    why: said("the file could not be read", part.why()),
                    is_part: true,
                };
            }
            let mut names = found.clone();
            for part in parts.iter() {
                if let PartRead::Found { names: more, .. } = part.read() {
                    names.extend(more.iter().cloned());
                }
            }
            let why = this.unwrap_or_else(|| parts.first()).why().clone();
            if names.is_empty() {
                return Read::Cannot {
                    why: said("the listing is in parts and found no name", &why),
                    is_part: this.is_some(),
                };
            }
            Read::Names {
                names,
                whole: WholeListing::AtLeast { why },
                is_part: this.is_some(),
            }
        }
        NameListing::CannotList(why) => Read::Cannot {
            why: why.clone(),
            is_part: false,
        },
    }
}

mod shape;

#[cfg(test)]
mod tests;
