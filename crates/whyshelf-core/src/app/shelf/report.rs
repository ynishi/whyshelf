//! The answers of the use cases, as values of the domain.
//!
//! A report holds domain types and no text: how a key or a cause is written, and in
//! what format, is the surface's business. Every report that speaks of a document
//! carries what the model said about it that changes no freshness (its
//! [`Notice`]s), and every report carries a [`Health`], the faults around the
//! documents that no one document owns: files that could not be read as documents,
//! cycles, records of the ledger that contradict one another or could not be read. A
//! decision that cannot be read is a decision the answer does not know of, so no
//! answer leaves it out.

use std::collections::{BTreeMap, BTreeSet};

use crate::domain::actor::Actor;
use crate::domain::id::DocId;
use crate::domain::location::RelPath;
use crate::domain::nonempty::{NonBlank, NonEmptySet, NonEmptyVec};
use crate::domain::shape::FileShape;
use crate::domain::shelf::artifact::{Artifact, ArtifactKey, ArtifactName, ListingPart, Untold};
use crate::domain::shelf::build::{BookTally, DocPresence, InvalidDoc, NowNamed, SkippedFile};
use crate::domain::shelf::commits::BaseUnusable;
use crate::domain::shelf::committed::Committed;
use crate::domain::shelf::contrast::{BookContrast, ContrastGate, ContrastRow, LinkContrast};
use crate::domain::shelf::coverage::{CoverAssessment, CoverGap, DocCover, LinkCover, LinkProblem};
use crate::domain::shelf::doc::{Doc, DocKey, KeyCollision, UnresolvedLink};
use crate::domain::shelf::doctor::Findings;
use crate::domain::shelf::filter::StatusFilterAsk;
use crate::domain::shelf::freshness::{
    Degradation, DirFaultTold, Holding, LinkFaultCount, Notice, OriginGroup, RootCause, Severity,
    Standing, StandingKind, Successors, ToldFault,
};
use crate::domain::shelf::graph::Cycle;
use crate::domain::shelf::impact::ImpactEntry;
use crate::domain::shelf::kept::Kept;
use crate::domain::shelf::ledger::{
    Candidates, Decision, DeclaredStatus, FramePin, FrameRefusal, JudgementId, LeaveOut,
    LedgerProblem, MoveSuggestions, NotAdmitted, PinName, Record, ReinterpretationWarning,
    SettledReinterpretation, ShortSameMeaning,
};
use crate::domain::shelf::lookup::Reference;
use crate::domain::shelf::map::ShelfMap;
use crate::domain::shelf::order::HeldBack;
use crate::domain::shelf::place::InPlace;
use crate::domain::shelf::placement::Placement;
use crate::domain::shelf::reach::Unwalked;
use crate::domain::shelf::related::{Related, RelatedQuery};
use crate::domain::shelf::schema::{
    Approvals, BookDir, BookName, CheckRules, CoverSeverity, EntryName, FaultSeverity,
    PartSeverity, Propagation, SchemaProblem, Undeclared,
};
use crate::domain::shelf::settle::{Settlement, Withheld};
use crate::domain::shelf::sharing::{SharingCheck, Unshared};
use crate::domain::shelf::snapshot::{ItemCompared, Retrieval, Snapshot, SnapshotItem};
use crate::domain::shelf::stats::Stats;
use crate::domain::shelf::store::StoreNotice;
use crate::domain::shelf::units::Units;
use crate::domain::shelf::unmet::{UnmetCheck, UnmetEntry, UnmetTold};
use crate::domain::shelf::untold::UntoldName;
use crate::domain::shelf::vocabulary_use::VocabularyUse;
use crate::domain::shelf::within::Within;

use super::ports::UnreadableRecord;
use super::state::ReadWay;

/// The keys of the valid documents of the shelf, so that a surface can write a
/// document by its key and not only by its identity, and what each upstream a record
/// of the ledger pinned comes to now, so that it can name a pin by the key its
/// upstream has.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Names {
    pub(super) keys: BTreeMap<DocId, DocKey>,
    pub(super) pinned: BTreeMap<DocId, NowNamed>,
}

impl Names {
    /// The names of the documents with these keys, and of no pinned upstream: for an
    /// answer that names only the documents of one list it carries
    /// ([`UnmetTold::keys`]).
    pub fn keyed(keys: BTreeMap<DocId, DocKey>) -> Names {
        Names {
            keys,
            pinned: BTreeMap::new(),
        }
    }

    /// The key of a valid document; none for one that is not valid or not there.
    pub fn key_of(&self, id: DocId) -> Option<&DocKey> {
        self.keys.get(&id)
    }

    /// How an answer names the upstream a pin stands on: what that upstream comes to
    /// now ([`Shelf::now_named`](crate::domain::shelf::build::Shelf::now_named)), read
    /// by [`FramePin::named`]. An upstream these names hold nothing of (names made
    /// for no ledger) is named as it was pinned.
    pub fn pin_name(&self, pin: &FramePin) -> PinName {
        match self.pinned.get(&pin.target()) {
            Some(now) => pin.named(now),
            None => PinName::Same(pin.key().clone()),
        }
    }
}

/// What is wrong around the documents, as the shelf and the ledger set it aside.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Health {
    /// The directory of each book that is not there, with what follows from it
    /// ([`Assessment::dir_faults`](crate::domain::shelf::freshness::Assessment::dir_faults)): in every answer that carries the health, so a
    /// mistyped `dir` is never read as a book with no document.
    pub dirs: Vec<DirFaultTold>,
    /// Every file that could not be made a valid document, with why. Those whose
    /// front matter or identity could not be read follow the order the books'
    /// directories are read in, which is the order the declaration writes the
    /// books.
    pub invalid: Vec<InvalidDoc>,
    /// The cycles among the links of the documents and among the frames of the
    /// approvals.
    pub cycles: Vec<Cycle>,
    /// The records of the ledger that contradict one another, set aside.
    pub ledger_problems: Vec<LedgerProblem>,
    /// The files of the ledger that are not a record.
    pub unreadable_records: Vec<UnreadableRecord>,
}

/// One thing that keeps the health from being clean: an entry of one of its lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthFault<'a> {
    /// The directory of a book that is not there ([`Health::dirs`]).
    BookDir(&'a DirFaultTold),
    /// A file that could not be made a valid document ([`Health::invalid`]).
    Invalid(&'a InvalidDoc),
    /// A cycle ([`Health::cycles`]).
    Cycle(&'a Cycle),
    /// Records of the ledger that contradict one another ([`Health::ledger_problems`]).
    LedgerProblem(&'a LedgerProblem),
    /// A file of the ledger that is not a record ([`Health::unreadable_records`]).
    UnreadableRecord(&'a UnreadableRecord),
}

impl Health {
    /// Every entry that keeps it from being clean, list by list in the order of the
    /// fields: the one place that says which lists count.
    pub fn faults(&self) -> Vec<HealthFault<'_>> {
        let mut faults: Vec<HealthFault<'_>> = self.dirs.iter().map(HealthFault::BookDir).collect();
        faults.extend(self.invalid.iter().map(HealthFault::Invalid));
        faults.extend(self.cycles.iter().map(HealthFault::Cycle));
        faults.extend(self.ledger_problems.iter().map(HealthFault::LedgerProblem));
        faults.extend(
            self.unreadable_records
                .iter()
                .map(HealthFault::UnreadableRecord),
        );
        faults
    }

    /// Whether there is nothing wrong: no fault.
    pub fn is_clean(&self) -> bool {
        self.faults().is_empty()
    }
}

/// A document as the answers show it: what it is, what was decided about it, where
/// it stands, and what is worth knowing that changes nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The identity.
    pub id: DocId,
    /// What the shelf has for it ([`DocState::presence`]).
    ///
    /// [`DocState::presence`]: crate::domain::shelf::build::DocState::presence
    pub presence: DocPresence,
    /// What the ledger says people decided.
    pub declared: DeclaredStatus,
    /// The decision that stands about it ([`Ledger::standing_decision`]), the one
    /// `declared` is read from, with who made it, when and why; none while it is
    /// pending.
    ///
    /// [`Ledger::standing_decision`]: crate::domain::shelf::ledger::Ledger::standing_decision
    pub decision: Option<Decision>,
    /// Where it stands now, with the causes when an approval does not hold.
    pub standing: Standing,
    /// What is worth knowing that changes no freshness.
    pub notices: Vec<Notice>,
}

/// One book of a checked shelf, counted ([`Shelf::tally_by_book`]).
///
/// [`Shelf::tally_by_book`]: crate::domain::shelf::build::Shelf::tally_by_book
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookCount {
    /// The book.
    pub name: BookName,
    /// Its directory.
    pub dir: BookDir,
    /// What it holds.
    pub tally: BookTally,
    /// The files in its range that are not its documents, each with why, in the
    /// order they were read ([`Shelf::skipped`]): never counted as valid or invalid,
    /// and never left unsaid. Empty unless the book says
    /// `without_front_matter = "skip"`.
    ///
    /// [`Shelf::skipped`]: crate::domain::shelf::build::Shelf::skipped
    pub skipped: Vec<SkippedFile>,
}

/// The result of `check`: what is wrong with the map of who commits under which name,
/// read first and apart from the declaration, and the declaration, with everything read
/// through it when it is sound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BooksCheck {
    /// What is wrong with the map of committers, read first and apart from the
    /// declaration: told whether the declaration is sound or not.
    pub commits: Vec<CommitsCheck>,
    /// The declaration, and when it is sound everything read through it.
    pub declaration: DeclarationCheck,
}

/// One problem of the map of who commits under which name as `check` tells it: the
/// reasons are the domain's [`BaseUnusable`], not a copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommitsCheck {
    /// The map is there and cannot be used, and why
    /// ([`CommitsFile::state`](crate::domain::shelf::commits::CommitsFile::state)).
    Unusable(BaseUnusable),
    /// The directory of the ledger, or a directory above it, is a link while the map
    /// is there: who wrote a record read through it cannot be told.
    LedgerThroughLink,
}

/// The part of `check` read through the declaration.
// `Checked` holds a list of each kind inline (the enum is as large as that), and a
// `check` makes one answer: boxing the lists would add an allocation and a deref to
// each read of it and save nothing.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeclarationCheck {
    /// The declaration of the books is not sound. Nothing was read through it.
    SchemaInvalid(NonEmptyVec<SchemaProblem>),
    /// The declaration is sound; the documents and the ledger were read.
    Checked {
        /// Each book, counted, in the order the declaration writes them.
        books: Vec<BookCount>,
        /// What is wrong around them.
        health: Health,
        /// What the run tells beside the answer ([`StoreNotice`]): not a fault, and
        /// not in `health`. It is the load's and the listings': a gate that fails the
        /// run makes no report at all.
        notice: StoreNotice,
        /// Every link of a valid document that cannot be followed, whatever it means,
        /// as [`Assessment::link_faults`](crate::domain::shelf::freshness::Assessment::link_faults) made them, copied in the order it gives
        /// ([`is_clean`](BooksCheck::is_clean) says which fail the check).
        unresolved: Vec<ToldFault>,
        /// The documents a covering link is expected to reach and does not (the
        /// [`Notice::NotCovered`](crate::domain::shelf::freshness::Notice::NotCovered)
        /// notices of every document), of either strength;
        /// [`is_clean`](BooksCheck::is_clean) says which of them fail the check.
        uncovered: Vec<Uncovered>,
        /// The names of pending and approved documents with nothing there (the
        /// [`Notice::ArtifactAbsent`](crate::domain::shelf::freshness::Notice::ArtifactAbsent)
        /// notices of every document). They leave the check clean, since a name may be
        /// of evidence not written yet, unless `rules` says they count at
        /// [`Error`](FaultSeverity::Error) ([`is_clean`](BooksCheck::is_clean)).
        absent: Vec<Absent>,
        /// How strongly the notices of `check` count, as the declaration says
        /// ([`Schema::check_rules`](crate::domain::shelf::schema::Schema::check_rules)):
        /// one strength for each notice, for the whole project.
        rules: CheckRules,
        /// The related approved documents the pending documents have not met, as
        /// `[check] unmet` asks for them ([`unmet::of`](crate::domain::shelf::unmet)):
        /// none when the declaration does not write `unmet`, and then nothing was
        /// computed. Each entry that has a document not met fails the check when its
        /// strength ([`UnmetCheck::strength`]) is [`Error`](FaultSeverity::Error)
        /// ([`is_clean`](BooksCheck::is_clean)); the names an entry lists that name
        /// no document never fail it.
        unmet: Option<UnmetCheck>,
        /// The names of pending and approved documents their adapter cannot tell
        /// about now (the
        /// [`Notice::ArtifactUnknown`](crate::domain::shelf::freshness::Notice::ArtifactUnknown)
        /// notices of every document). They leave the check clean too.
        unknown: Vec<Unknown>,
        /// The names links write that a pin of an approval was moved away from since
        /// (the
        /// [`Cause::ArtifactMoved`](crate::domain::shelf::freshness::Cause::ArtifactMoved)
        /// causes of every approval): the approval is stale, and the link is to
        /// write the name the pin is read as. They leave the check clean too.
        moved: Vec<MovedAway>,
        /// The approvals whose content fewer different names read than the rule of
        /// who may decide asks for, at any freshness (the
        /// [`Quorum::Short`](crate::domain::shelf::ledger::Quorum::Short) of every
        /// approval), by identity. They leave the check clean: another name is to
        /// approve them.
        awaiting: Vec<Awaiting>,
        /// The edits declared to keep the meaning by fewer different names than
        /// they need, which join nothing yet, that a pin that stale reads now meets
        /// ([`Ledger::same_meaning_short`](crate::domain::shelf::ledger::Ledger::same_meaning_short)).
        /// They leave the check clean too.
        same_meaning_short: Vec<ShortSameMeaning>,
        /// How many pins of approvals that stand `judge reinterpret` may raise
        /// ([`Ledger::reinterpret_candidates`](crate::domain::shelf::ledger::Ledger::reinterpret_candidates)):
        /// those whose hash is the one pinned under this build's interpretation and
        /// were made under an older version of it, and those it checks under the
        /// version of their space they were made under. They leave the check clean.
        reinterpretable: Candidates,
        /// The raises of an artifact pin's space whose declarations are none of them
        /// whole
        /// ([`Ledger::reinterpretation_warnings`](crate::domain::shelf::ledger::Ledger::reinterpretation_warnings)):
        /// `judge reinterpret` makes them whole. They leave the check clean.
        reinterpretation_warnings: Vec<ReinterpretationWarning>,
        /// The keys that two or more files write ([`Shelf::collisions`]), one for each
        /// key, with every file and the identity of each that could be read. Each of
        /// the files is invalid (it is in `health`), so they leave the check as it
        /// was.
        ///
        /// [`Shelf::collisions`]: crate::domain::shelf::build::Shelf::collisions
        collisions: Vec<KeyCollision>,
        /// The assessment of coverage the lists above and below are made from, for
        /// documents and for names of artifacts alike: what
        /// [`is_clean`](BooksCheck::is_clean) reads, and how complete the listing of
        /// each covering link to artifacts is.
        cover: CoverAssessment,
        /// What the covering links to artifacts expect to reach and do not, read as
        /// for documents.
        artifacts: ArtifactCoverLists,
        /// The keys of the valid documents, for the documents the entries name.
        names: Names,
        /// The parts a clone must have that the version control leaves out, each for
        /// one reason, or why it was not asked
        /// ([`SharingCheck::of`](crate::domain::shelf::sharing::SharingCheck::of)):
        /// [`is_clean`](BooksCheck::is_clean) reads it.
        sharing: SharingCheck,
    },
}

/// A name of an artifact a covering link expects to reach and nobody does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UncoveredArtifact {
    /// The book that declares the link.
    pub book: BookName,
    /// The link.
    pub link: EntryName,
    /// What it is of the link's listing, a name or a part taken whole, with its
    /// artifact and its strength.
    pub of: UncoveredOf,
}

impl UncoveredArtifact {
    /// The space and the name: of a part, the artifact the part is.
    pub fn artifact(&self) -> &ArtifactKey {
        match &self.of {
            UncoveredOf::Name { artifact, .. } => artifact,
            UncoveredOf::Part { part, .. } => part.key(),
        }
    }

    /// How strongly the link expects to reach it: of a part, the strength its cover
    /// gives a part ([`PartSeverity::severity`]).
    pub fn severity(&self) -> CoverSeverity {
        match &self.of {
            UncoveredOf::Name { severity, .. } => *severity,
            UncoveredOf::Part { severity, .. } => severity.severity(),
        }
    }
}

/// What an artifact a covering link expects and nobody reaches is of its listing, as
/// the assessment of coverage told it, with its strength copied from the link: a
/// name's is the link's, a part's is what the link's cover gives a part
/// ([`LinkCover::part_severity`]), so that what is said of a part can tell a part
/// lowered to `warn` from a cover that only warns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UncoveredOf {
    /// A name the listing holds, in the space of the link.
    Name {
        /// The space and the name.
        artifact: ArtifactKey,
        /// How strongly the link expects to reach it.
        severity: CoverSeverity,
    },
    /// A part the listing could not list whole, which the cover takes whole: reached
    /// only through the link `whole` of the book.
    Part {
        /// The part, with why it is not listed whole and what was read of it.
        part: ListingPart,
        /// The link the cover takes each part whole through.
        whole: EntryName,
        /// The strength its cover gives a part.
        severity: PartSeverity,
    },
}

/// What the covering links to artifacts come to, as the assessment of coverage read
/// them: for `check` and for `cover`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ArtifactCoverLists {
    /// The names a covering link expects and nobody reaches, of either strength,
    /// in the order of the links, then of the names.
    pub uncovered: Vec<UncoveredArtifact>,
}

/// An approval whose content awaits the approvals of other names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Awaiting {
    /// The document.
    pub doc: DocId,
    /// Its key, when it is valid.
    pub key: Option<DocKey>,
    /// Where it stands, as shown ([`Standing::kind`]): awaiting when it is fresh,
    /// else the level of its freshness.
    pub standing: StandingKind,
    /// The names whose reading counts now.
    pub readers: NonEmptySet<Actor>,
    /// How many different names the rule asks for.
    pub need: Approvals,
}

/// A name a link writes that an approval pinned, declared moved since.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovedAway {
    /// The document.
    pub doc: DocId,
    /// Its key.
    pub key: Option<DocKey>,
    /// The link.
    pub link: EntryName,
    /// The space and the name the link writes, which the pin's way left (the name
    /// pinned, or one a chain of moves passed).
    pub artifact: ArtifactKey,
    /// The name the pin is read as now.
    pub moved_to: ArtifactKey,
    /// The declarations of the moves, in order.
    pub declared: NonEmptyVec<JudgementId>,
}

/// A name a link to artifacts writes that has nothing there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Absent {
    /// The document.
    pub doc: DocId,
    /// Its key.
    pub key: Option<DocKey>,
    /// The link.
    pub link: EntryName,
    /// The space and the name as written.
    pub artifact: ArtifactKey,
    /// What can settle it: where the name went, when an approval pinned it, else
    /// nothing.
    pub next: Vec<Settlement>,
}

/// A name a link to artifacts writes that its adapter cannot tell about now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unknown {
    /// The document.
    pub doc: DocId,
    /// Its key.
    pub key: Option<DocKey>,
    /// The link.
    pub link: EntryName,
    /// The space and the name as written.
    pub artifact: ArtifactKey,
    /// Why it cannot be told.
    pub why: Untold,
}

impl UntoldName for Unknown {
    fn doc(&self) -> DocId {
        self.doc
    }

    fn artifact(&self) -> &ArtifactKey {
        &self.artifact
    }

    fn why(&self) -> &Untold {
        &self.why
    }
}

/// A document a covering link is expected to reach and does not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Uncovered {
    /// The document.
    pub doc: DocId,
    /// Its key.
    pub key: Option<DocKey>,
    /// The book whose link is expected to reach it.
    pub book: BookName,
    /// The link.
    pub link: EntryName,
    /// How strongly the link expects to reach it.
    pub severity: CoverSeverity,
}

impl BooksCheck {
    /// Whether the check found nothing wrong: no problem of the map of who commits
    /// under which name, and a declaration that is clean
    /// ([`DeclarationCheck::is_clean`]). It is clean exactly when it has no fault
    /// ([`faults`](Self::faults)).
    pub fn is_clean(&self) -> bool {
        self.faults().is_empty()
    }

    /// Every fault that keeps the check from being clean, one for each: each problem of
    /// the map of who commits under which name first, then each fault of the
    /// declaration ([`DeclarationCheck::faults`]). The one place the check is told clean
    /// or not ([`is_clean`](Self::is_clean) reads it).
    pub fn faults(&self) -> Vec<CheckFault<'_>> {
        let mut faults: Vec<CheckFault<'_>> =
            self.commits.iter().map(CheckFault::Commits).collect();
        faults.extend(self.declaration.faults());
        faults
    }
}

impl DeclarationCheck {
    /// Whether the check found nothing wrong: a sound declaration, a clean health,
    /// and nothing the covering links of strength [`Error`](CoverSeverity::Error)
    /// fail at. It reads the assessment of coverage only, not what the adapters
    /// listed:
    ///
    /// | an `error` cover | is clean when |
    /// |---|---|
    /// | of documents, or of names of artifacts | no document and no name is a gap of it |
    /// | of names of artifacts | the listing of the names its selection takes is assessed whole ([`LinkCover::is_whole`]): the whole ([`Completeness::All`](crate::domain::shelf::artifact::Completeness::All)), or in parts that the cover takes whole (`parts`); a listing that is partial, cannot be made or was not asked proves no absence of a gap, so it fails |
    /// | of names of artifacts | no part of its listing is a gap of it at `error`: a part, whatever was read of it, that no document reaches through the link of `parts`, unless its `parts` lower it to `warn` ([`LinkCover::part_severity`]) |
    /// | of names of artifacts | its selection takes at least one name or part: one that takes none expects nothing, which is a mistake of the declaration more than a fulfilled one |
    ///
    /// A covering link to artifacts with a problem
    /// ([`Assessed::Unsound`](crate::domain::shelf::coverage::Assessed::Unsound): a
    /// part in another space than the link of `parts`) fails it whatever its
    /// strength. A document, a name or a part a link of strength
    /// [`Warn`](CoverSeverity::Warn) fails to reach is listed in `uncovered`
    /// (`artifacts.uncovered` for a name or a part) with its strength and leaves the
    /// check clean, as `unknown` does, and `absent` unless the declaration says
    /// otherwise (below). So does a part an `error` cover
    /// lowers to `warn` (`parts = { strength = "warn" }`), listed at `warn`, and so do
    /// a `warn` cover that selects nothing or whose listing is not assessed whole. A
    /// record of the kind exempt changes none of it: it has no effect since 0.6.0.
    ///
    /// Beside the cover, the check is not clean when the directory of a book is not
    /// there (`health.dirs`, DEC-130), nor when a link of a document that counts cannot
    /// be followed at strength [`Error`](FaultSeverity::Error) (`unresolved`, DEC-131).
    /// A fault of a document decided against is listed and counts for nothing. Nor is
    /// it clean when a name of a pending or approved document has nothing there and the
    /// declaration says such a name counts at [`Error`](FaultSeverity::Error)
    /// (`[check] absent = "error"`, [`CheckRules::absent`]); by default it counts at
    /// [`Warn`](FaultSeverity::Warn) and is only listed. Nor is it clean when a pending
    /// document has not met a related approved document and `[check] unmet` says such
    /// a document counts at [`Error`](FaultSeverity::Error) (`unmet`,
    /// [`UnmetCheck::strength`]); the names its field lists that name no document are
    /// told and never fail the check.
    ///
    /// Nor is it clean when the version control leaves out the declaration or the
    /// ledger (`sharing`, DEC-132): the gate would read what a clone does not have. A
    /// project outside a repository, or with no version control to ask, is not asked,
    /// and that is clean; one whose version control is there and cannot be asked has
    /// no check at all, as the run failed.
    ///
    /// It is clean exactly when it has no fault ([`faults`](Self::faults)), which says
    /// each of the above.
    ///
    /// [`LinkCover::is_whole`]: crate::domain::shelf::coverage::LinkCover::is_whole
    pub fn is_clean(&self) -> bool {
        self.faults().is_empty()
    }

    /// Every fault that keeps the part of the declaration from being clean, one for
    /// each, in this order: each problem of a declaration that is not sound; each part
    /// the version control leaves out; each fault of the health ([`Health::faults`]);
    /// each link that cannot be followed at strength [`Error`](FaultSeverity::Error);
    /// each name with nothing there, when the declaration says it counts at
    /// [`Error`](FaultSeverity::Error) ([`CheckRules::absent`]), in the order of
    /// `absent`; each entry of `unmet` that has a document not met, when the strength
    /// of the declaration is [`Error`](FaultSeverity::Error) ([`UnmetCheck::strength`]),
    /// in its order (an entry that has only names that name no document is no fault);
    /// each gap of a cover of strength [`Error`](CoverSeverity::Error); and each
    /// covering link to artifacts with a problem ([`LinkCover::problem`]) that fails the
    /// check: unsound at any strength, not whole or selecting nothing at strength
    /// `error`. The one place this part is told clean or not
    /// ([`is_clean`](Self::is_clean) reads it, and [`BooksCheck::faults`] follows the
    /// problems of the map with it).
    ///
    /// [`LinkCover::problem`]: crate::domain::shelf::coverage::LinkCover::problem
    pub fn faults(&self) -> Vec<CheckFault<'_>> {
        match self {
            Self::SchemaInvalid(problems) => problems.iter().map(CheckFault::Schema).collect(),
            Self::Checked {
                health,
                cover,
                unresolved,
                absent,
                rules,
                unmet,
                sharing,
                ..
            } => {
                let mut faults: Vec<CheckFault<'_>> =
                    sharing.unshared().iter().map(CheckFault::LeftOut).collect();
                faults.extend(health.faults().into_iter().map(CheckFault::Health));
                faults.extend(
                    unresolved
                        .iter()
                        .filter(|told| {
                            told.fault.count == LinkFaultCount::Fails(FaultSeverity::Error)
                        })
                        .map(CheckFault::Unresolved),
                );
                if rules.absent() == FaultSeverity::Error {
                    faults.extend(absent.iter().map(CheckFault::Absent));
                }
                if let Some(unmet) = unmet {
                    faults.extend(
                        unmet
                            .entries
                            .iter()
                            .filter(|entry| entry.fails(unmet.strength))
                            .map(CheckFault::Unmet),
                    );
                }
                faults.extend(
                    cover
                        .gaps()
                        .filter(|gap| gap.severity() == CoverSeverity::Error)
                        .map(CheckFault::Gap),
                );
                faults.extend(cover.links().iter().filter_map(|link| {
                    let problem = link.problem()?;
                    let fails = match problem {
                        LinkProblem::Unsound => true,
                        LinkProblem::NotWhole | LinkProblem::SelectsNothing => {
                            link.severity() == CoverSeverity::Error
                        }
                    };
                    fails.then_some(CheckFault::Link { link, problem })
                }));
                faults
            }
        }
    }
}

/// One fault that keeps a check from being clean ([`BooksCheck::faults`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckFault<'a> {
    /// A problem of the map of who commits under which name (each of
    /// [`BooksCheck::commits`]).
    Commits(&'a CommitsCheck),
    /// A problem of the declaration that is not sound (each of
    /// [`DeclarationCheck::SchemaInvalid`]).
    Schema(&'a SchemaProblem),
    /// A part a clone must have that the version control leaves out, for one reason.
    LeftOut(&'a Unshared),
    /// A fault of the health ([`Health::faults`]), in its order.
    Health(HealthFault<'a>),
    /// A link of a document that counts that cannot be followed at strength
    /// [`Error`](FaultSeverity::Error).
    Unresolved(&'a ToldFault),
    /// A name of a pending or approved document with nothing there, where the
    /// declaration says such a name counts at [`Error`](FaultSeverity::Error)
    /// ([`CheckRules::absent`]).
    Absent(&'a Absent),
    /// A pending document that has not met a related approved document, where the
    /// declaration says such a document counts at [`Error`](FaultSeverity::Error)
    /// (`[check] unmet`, [`UnmetCheck::strength`]).
    Unmet(&'a UnmetEntry),
    /// A target a cover of strength [`Error`](CoverSeverity::Error) expects and
    /// nobody reaches.
    Gap(&'a CoverGap),
    /// A covering link to artifacts with a problem that fails the check: unsound at
    /// any strength, not whole or selecting nothing at strength `error`.
    Link {
        /// The link.
        link: &'a LinkCover,
        /// Its problem ([`LinkCover::problem`]).
        problem: LinkProblem,
    },
}

/// The result of `cover`: what the covering links to artifacts expect, and how each
/// stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoverReport {
    /// The declaration of the books is not sound, as `check` answers it. Nothing was
    /// read through it.
    SchemaInvalid(NonEmptyVec<SchemaProblem>),
    /// The declaration is sound; the documents, the ledger and the listings were read.
    Covered {
        /// Each covering link to artifacts (the one asked for, when one was), in the
        /// order the declaration writes the books and their links, with its
        /// selection, how complete the listing is and, when it is the whole, each
        /// name with how it stands.
        links: Vec<LinkCover>,
        /// The gaps of those links.
        lists: ArtifactCoverLists,
        /// The keys of the valid documents.
        names: Names,
        /// What is wrong around them.
        health: Health,
        /// What the run tells beside the answer ([`StoreNotice`]): not a fault, and
        /// not in `health`.
        notice: StoreNotice,
    },
}

/// The result of `map`: what the declaration says, or why it cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MapReport {
    /// The declaration of the books is not sound, as `check` answers it.
    SchemaInvalid(NonEmptyVec<SchemaProblem>),
    /// The declaration is sound: its books and links, in its order.
    Mapped(ShelfMap),
}

/// What the front matter of the documents of each book may hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrontMatterShapes {
    /// Each book, in the order the declaration writes them.
    pub books: Vec<BookFrontMatter>,
}

/// What the front matter of the documents of one book may hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookFrontMatter {
    /// The book.
    pub book: BookName,
    /// The directory its documents are under.
    pub dir: BookDir,
    /// The shape of the front matter of a document; the project's people write it.
    pub file: FileShape,
}

/// A document `unlinked` lists: the book it is in, and the document as the answers
/// show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnlinkedEntry {
    /// The book.
    pub book: BookName,
    /// The document.
    pub row: Row,
}

/// The three disjoint lists of `unlinked`, each in the order the declaration writes
/// the books, then by identity. Which document goes in which is the rule of
/// [`Linkage`](crate::domain::shelf::trace::Linkage).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UnlinkedLists {
    /// Linked neither way ([`Linkage::isolated`]); always answered.
    ///
    /// [`Linkage::isolated`]: crate::domain::shelf::trace::Linkage::isolated
    pub isolated: Vec<UnlinkedEntry>,
    /// Reached by no link ([`Linkage::unreached`]); none when not asked.
    ///
    /// [`Linkage::unreached`]: crate::domain::shelf::trace::Linkage::unreached
    pub no_incoming: Option<Vec<UnlinkedEntry>>,
    /// Holding no link ([`Linkage::holds_none`]); none when not asked.
    ///
    /// [`Linkage::holds_none`]: crate::domain::shelf::trace::Linkage::holds_none
    pub no_outgoing: Option<Vec<UnlinkedEntry>>,
}

/// The result of `unlinked`: the documents that are not linked, each way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnlinkedReport {
    /// The declaration of the books is not sound, as `check` answers it. Nothing was
    /// read through it.
    SchemaInvalid {
        /// Its problems.
        problems: NonEmptyVec<SchemaProblem>,
        /// The lists asked for, empty, for the documents that stand and those
        /// decided against alike.
        lists: UnlinkedLists,
    },
    /// The declaration is sound; the documents and the ledger were read.
    Answered {
        /// The documents that [stand](crate::domain::shelf::freshness::Standing::stands):
        /// those no decision went against.
        standing: UnlinkedLists,
        /// The documents decided against
        /// ([`NotStanding`](crate::domain::shelf::ledger::NotStanding)), apart, so
        /// that they do not crowd out the ones that stand.
        decided_against: UnlinkedLists,
        /// The keys of the valid documents.
        names: Names,
        /// What is wrong around them.
        health: Health,
        /// What the run tells beside the answer ([`StoreNotice`]): not a fault, and
        /// not in `health`.
        notice: StoreNotice,
    },
}

/// The result of `status`: the documents that pass the filter, each with what was
/// decided and where it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusReport {
    /// Every document the shelf or the ledger knows that passes the filter, by
    /// identity: all of them when the filter is empty.
    pub rows: Vec<Row>,
    /// The filter as it was given, so that the rows are read with what they were
    /// chosen by.
    pub filters: StatusFilterAsk,
    /// Present when a place was asked: each document admitted, with the artifacts
    /// that put it there, and the artifacts that could not be placed, with why.
    pub places: Option<InPlace>,
    /// The keys of the valid documents, of the whole project.
    pub names: Names,
    /// What is wrong around the documents, of the whole project and not of the rows.
    pub health: Health,
    /// What the run tells beside the answer ([`StoreNotice`]): not a fault, and not in
    /// `health`.
    pub notice: StoreNotice,
}

/// The result of `get`: one document in full.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetReport {
    /// The document as the answers show it.
    pub row: Row,
    /// The document itself, when it is valid.
    pub doc: Option<Doc>,
    /// Where the degradation of an approval starts.
    pub roots: Vec<RootCause>,
    /// How the document stands with each covering link into its book, in the order of
    /// the declaration ([`CoverAssessment::covers_of`]); none when it does not count
    /// or no link covers its book.
    pub covering: Vec<DocCover>,
    /// The keys of the valid documents.
    pub names: Names,
    /// What is wrong around them.
    pub health: Health,
    /// What the run tells beside the answer ([`StoreNotice`]): not a fault, and not in
    /// `health`.
    pub notice: StoreNotice,
    /// The declarations of reinterpretations and records of their hashes of the
    /// document's approvals that are settled, in the order of the records
    /// ([`Ledger::settled_of`](crate::domain::shelf::ledger::Ledger::settled_of)).
    pub settled: Vec<SettledReinterpretation>,
}

/// The result of [`book_links`](super::ShelfApp::book_links): what each document of
/// one book names in its links to artifacts, and the files of the book that are no
/// valid document, read once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookLinksReport {
    /// The valid documents of the book, each with its links to artifacts.
    pub docs: Vec<BookLinks>,
    /// The files of the book that are no valid document
    /// ([`Shelf::invalid_files_in`](crate::domain::shelf::build::Shelf::invalid_files_in)):
    /// what they name cannot be told, and `check` says why.
    pub not_valid: Vec<RelPath>,
    /// What the run tells beside the answer ([`StoreNotice`]): not a fault.
    pub notice: StoreNotice,
}

/// What one valid document of a book names in its links to artifacts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookLinks {
    /// The key of the document.
    pub key: DocKey,
    /// The file it is read from.
    pub file: RelPath,
    /// Each link in which the document names an artifact, with the artifacts it
    /// names, in the order written, as [`Doc::links_named`] reads them: by their space
    /// and name. A link it names no artifact in is not there.
    pub links: BTreeMap<EntryName, Vec<ArtifactKey>>,
}

/// The result of `vocabulary`: each vocabulary asked for, with how many documents hold
/// each of its words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VocabularyReport {
    /// The vocabularies, in the order the declaration writes them
    /// ([`VocabularyUse::of`]); none when the declaration has none.
    pub vocabularies: Vec<VocabularyUse>,
    /// The keys of the valid documents, for the documents `health` names.
    pub names: Names,
    /// What is wrong around the documents, of the whole project: a file that is no
    /// valid document holds no word, and is told here, not in `vocabularies`.
    pub health: Health,
    /// What the run tells beside the answer ([`StoreNotice`]): not a fault, and not in
    /// `health`.
    pub notice: StoreNotice,
}

/// What `related` is asked about: a document, or a draft. Only what can be asked: the
/// text of a draft is given as text (reading a file is the caller's), and a draft of
/// nothing is a request of nothing, answered with no candidate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelatedRequest {
    /// The document a reference names, whatever its standing.
    Doc(Reference),
    /// A draft: a text that is no document yet.
    Draft {
        /// The text, whole.
        text: String,
        /// The words of its tags, each read in every vocabulary that has it.
        tags: Vec<NonBlank>,
        /// The names of the artifacts it is about, each taken in every space a document
        /// writes it in.
        artifacts: Vec<ArtifactName>,
    },
}

/// The result of `related`: what was asked, and every approved document it is about,
/// ranked ([`rank`](crate::domain::shelf::related::rank)). Nothing is cut, but by a
/// place, which leaves candidates out and changes no order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelatedReport {
    /// What was asked, with the tags and the artifacts a draft was read as.
    pub query: RelatedQuery,
    /// Every candidate listed, in the order of the ranking, each with its row.
    pub related: Vec<RelatedRow>,
    /// Present when a place was asked: each candidate admitted, with the artifacts
    /// that put it there, and the artifacts that could not be placed, with why.
    pub places: Option<InPlace>,
    /// The keys of the valid documents, for the documents `related` and `health` name.
    pub names: Names,
    /// What is wrong around the documents, of the whole project: a file that is no
    /// valid document is no candidate, and is told here.
    pub health: Health,
    /// What the run tells beside the answer ([`StoreNotice`]): not a fault, and not in
    /// `health`.
    pub notice: StoreNotice,
}

/// One candidate of `related`: the document as every answer shows it, and what it
/// shares with what was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelatedRow {
    /// The document, with its standing.
    pub row: Row,
    /// What it shares with what was asked.
    pub related: Related,
}

/// What a link of a document, followed upstream, comes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpstreamEnd {
    /// A document it names.
    Doc(Box<Row>),
    /// A key that cannot be followed.
    Unresolved(UnresolvedLink),
    /// An artifact, there, not there, or not told now.
    Artifact(Artifact),
}

/// One link followed upstream: `from` holds `link`, and it comes to `to`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpstreamEdge {
    /// The document that holds the link.
    pub from: DocId,
    /// The link.
    pub link: EntryName,
    /// What the link means for freshness.
    pub propagation: Propagation,
    /// How many links from the document asked about (1 is a link of its own).
    pub depth: usize,
    /// What it comes to.
    pub to: UpstreamEnd,
}

/// One link followed downstream: `holder` has a link `link` to `to`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownstreamEdge {
    /// The document the link names.
    pub to: DocId,
    /// The link.
    pub link: EntryName,
    /// What the link means for freshness.
    pub propagation: Propagation,
    /// How many links from the document asked about (1 is a link to it).
    pub depth: usize,
    /// The document that holds the link.
    pub holder: Box<Row>,
}

/// The result of `trace`: what a document is linked to, up and down.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceReport {
    /// The document asked about.
    pub root: Row,
    /// What it links to, and what those link to, each link once.
    pub upstream: Vec<UpstreamEdge>,
    /// What links to it, and what links to those, each link once.
    pub downstream: Vec<DownstreamEdge>,
    /// The keys of the valid documents.
    pub names: Names,
    /// What is wrong around them.
    pub health: Health,
    /// What the run tells beside the answer ([`StoreNotice`]): not a fault, and not in
    /// `health`.
    pub notice: StoreNotice,
}

/// One document a reach reached ([`ReachReport`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReachedDoc {
    /// The document as the answers show it.
    pub row: Row,
    /// Whether it was named; one not named depends on one that was, transitively.
    pub named: bool,
    /// The files it may be in: its file, the files of an invalid one, or every file
    /// whose identity cannot be read when it may be in any of them; none when it is
    /// gone.
    pub files: BTreeSet<RelPath>,
}

/// One artifact the documents a reach reached stand on ([`ReachReport`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReachedArtifact {
    /// Its space and name.
    pub artifact: ArtifactKey,
    /// The documents reached that stand on it: their `Depends` links to artifacts name
    /// it now, or the approval that stands about them pinned it.
    pub by: BTreeSet<DocId>,
    /// Where it lives in the files of the project, as the adapter of its space says.
    pub placement: Placement,
}

/// The result of `reach`: what depends on the named documents, what all of them stand
/// on, and the files of the project that holds it, read at the side after.
///
/// The rules are on the page of [`reach`](crate::domain::shelf::reach): the documents
/// reached are the named and every document whose `Depends` links name one reached;
/// the artifacts are those each of them stands on; the files are every file a document
/// reached may be in and every file of the placement of an artifact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReachReport {
    /// Every document reached, by identity.
    pub docs: Vec<ReachedDoc>,
    /// Every artifact they stand on, by space and name.
    pub artifacts: Vec<ReachedArtifact>,
    /// The files: those of the documents and those of the placements of the
    /// artifacts, whole or in part.
    pub files: BTreeSet<RelPath>,
    /// The documents reached that are gone: no file carries them.
    pub gone: Vec<DocId>,
    /// What may depend on the named and could not be read, when anything may: the
    /// reach may be more than these documents.
    pub untold: Option<Unwalked>,
    /// The keys of the valid documents.
    pub names: Names,
    /// What is wrong around them.
    pub health: Health,
    /// What the run tells beside the answer ([`StoreNotice`]): not a fault, and not in
    /// `health`.
    pub notice: StoreNotice,
}

impl ReachReport {
    /// The artifacts whose place the adapter of their space cannot say, each with
    /// why.
    pub fn unplaced(&self) -> impl Iterator<Item = (&ArtifactKey, &NonBlank)> {
        self.artifacts
            .iter()
            .filter_map(|reached| match &reached.placement {
                Placement::Unplaced(why) => Some((&reached.artifact, why)),
                Placement::Only(_) | Placement::Partly(_) => None,
            })
    }
}

/// The result of `units`: what does not hold, divided into units of work that share
/// nothing, read at the side after. The rules are on the page of
/// [`units`](crate::domain::shelf::units).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitsReport {
    /// The units, and the artifacts whose place cannot be told.
    pub units: Units,
    /// The keys of the valid documents.
    pub names: Names,
    /// What is wrong around them.
    pub health: Health,
    /// What the run tells beside the answer ([`StoreNotice`]): not a fault, and not in
    /// `health`.
    pub notice: StoreNotice,
}

/// The result of `contrast`: two revisions of the project, read the one way the run
/// names, each by its own declaration and ledger, side by side. The rules are on the
/// page of [`contrast`](crate::domain::shelf::contrast).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContrastReport {
    /// How the two sides were read, as the composition root names it.
    pub way: ReadWay,
    /// Every document either side has, on the sides it is on.
    pub rows: Vec<ContrastRow>,
    /// Every book either side declares.
    pub books: Vec<BookContrast>,
    /// Every covering link either side declares.
    pub links: Vec<LinkContrast>,
    /// Why the declaration of the side before cannot be used; none when it can.
    pub declared_before: Option<Undeclared>,
    /// Why the declaration of the side after cannot be used; none when it can.
    pub declared_after: Option<Undeclared>,
    /// The keys of the valid documents before (none when the side was not read).
    pub names_before: Names,
    /// The keys of the valid documents after (none when the side was not read).
    pub names_after: Names,
    /// What is wrong around the documents before; none when the side was not read.
    pub health_before: Option<Health>,
    /// What is wrong around the documents after; none when the side was not read.
    pub health_after: Option<Health>,
    /// What the run tells beside the answer ([`StoreNotice`]), of both sides merged,
    /// the side before first: not a fault, and not in either health.
    pub notice: StoreNotice,
    /// Whether the ledger before is kept whole after: every record of it is in the
    /// ledger after ([`kept`](crate::domain::shelf::kept)). Read for every pair of
    /// sides, whether or not a side's declaration can be used.
    pub kept: Kept,
    /// Whether what the change wrote to the ledger, and a change of the map of who
    /// commits under which name, were committed by those the map of the side before
    /// lets write them ([`committed`](crate::domain::shelf::committed)). Read for every
    /// pair of sides, whether or not a side's declaration can be used.
    pub committed: Committed,
    /// Whether the gate of `contrast` passes, read from `kept` and `committed`
    /// ([`ContrastGate::of`]).
    pub gate: ContrastGate,
}

/// The result of `impact`: the two ends of a change, read the one way the run names,
/// and for every document whether its approval held, holds, and whether the change
/// adds a cause that makes it not hold. The rules are on the page of
/// [`impact`](crate::domain::shelf::impact). Asked of named documents, it comes with
/// the gate on them ([`ImpactWithin`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImpactReport {
    /// How the two ends were read, as the composition root names it.
    pub way: ReadWay,
    /// Every document either end lists, by identity.
    pub entries: Vec<ImpactEntry>,
    /// The keys of the valid documents before the change.
    pub names_before: Names,
    /// The keys of the valid documents after it.
    pub names_after: Names,
    /// What is wrong around them before the change.
    pub health_before: Health,
    /// What is wrong around them after it.
    pub health_after: Health,
    /// What the run tells beside the answer ([`StoreNotice`]), of both ends merged,
    /// the end before first: not a fault, and not in either health.
    pub notice: StoreNotice,
}

/// The result of `impact` asked of named documents
/// ([`ShelfApp::impact_within`]): the impact of the change, and the gate on it,
/// which is always there. The rules of the gate are on the page of
/// [`within`](crate::domain::shelf::within).
///
/// [`ShelfApp::impact_within`]: super::ShelfApp::impact_within
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImpactWithin {
    /// The impact of the change, as [`ShelfApp::impact`](super::ShelfApp::impact)
    /// answers it.
    pub impact: ImpactReport,
    /// Whether the change stays inside the reach of the named documents before it.
    pub within: Within,
}

/// An approval that does not hold, with where it starts to fail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaleEntry {
    /// The document, with all its causes in its standing.
    pub row: Row,
    /// How strongly its approval is degraded.
    pub level: Severity,
    /// Where the degradation starts.
    pub roots: Vec<RootCause>,
}

/// An origin of stale approvals with what can settle it, and the approvals the frame
/// refuses.
///
/// Why they come together: what can settle an origin, and what the frame refuses of
/// it, are read once, in the domain ([`settle_all`]), from the origin and from what
/// the approving commands are foreseen to approve, and a surface writes them in its
/// own words; the application only puts them side by side.
///
/// [`settle_all`]: crate::domain::shelf::settle::settle_all
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettledOrigin {
    /// Where the degradations start, and what they degrade.
    pub group: OriginGroup,
    /// What can settle it, in the order a person would try it.
    pub next: Vec<Settlement>,
    /// The approvals that would settle it and are not in `next`, because the frame
    /// refuses them, each with the refusal.
    pub withheld: Vec<Withheld>,
}

/// The result of `stale`: the approvals that no longer hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaleReport {
    /// The documents, the strongest degradation first.
    pub entries: Vec<StaleEntry>,
    /// Where their degradations start ([`Assessment::origins`]), each with what can
    /// settle it.
    ///
    /// [`Assessment::origins`]: crate::domain::shelf::freshness::Assessment::origins
    pub origins: Vec<SettledOrigin>,
    /// The names that approved documents stand on through a `depends` link and
    /// that their adapter cannot tell about now: their freshness is unchanged, and
    /// whether their approvals hold cannot be said.
    pub unknown: Vec<Unknown>,
    /// The fold of every document's holding ([`Gate::fold`] of each
    /// [`Gate::from`]), made as the use case asks each document: what
    /// [`StaleReport::gate`] answers.
    pub held: Gate,
    /// The keys of the valid documents.
    pub names: Names,
    /// What is wrong around them.
    pub health: Health,
    /// What the run tells beside the answer ([`StoreNotice`]): not a fault, and not in
    /// `health`.
    pub notice: StoreNotice,
}

impl StaleReport {
    /// Whether a gate can say the approvals hold, as DEC-26 decides: the one place
    /// the rule is read, so that a surface maps the answer to its own signal (the
    /// command line to an exit status) instead of reading the fields again.
    ///
    /// An approval that does not hold, or that only expired, is
    /// [`Gate::DoesNotHold`]; with none, one that pins a name its adapter cannot
    /// tell about now is [`Gate::CannotTell`], since whether it holds cannot be
    /// said while its freshness is unchanged; otherwise [`Gate::Holds`]. A document
    /// still pending has no approval and is no reason to fail, and neither is a
    /// fresh approval still awaiting names (DEC-89): another name settles it.
    ///
    /// It is the fold of every document's [`Holding`] ([`Gate::fold`] of
    /// [`Gate::from`] each), which the use case made as it asked each document.
    pub fn gate(&self) -> Gate {
        self.held
    }
}

impl From<&Holding> for Gate {
    /// What one document's holding says to a gate: the one mapping. A document with
    /// no approval (none there, pending, decided against) is no reason to fail.
    fn from(holding: &Holding) -> Self {
        match holding {
            Holding::DoesNotHold { .. } => Self::DoesNotHold,
            Holding::CannotTell { .. } => Self::CannotTell,
            Holding::NotThere | Holding::Pending | Holding::Against(_) | Holding::Holds(_) => {
                Self::Holds
            }
        }
    }
}

/// What a gate can say about the approvals of a shelf ([`StaleReport::gate`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    /// No approval is degraded, and none pins a name that cannot be told about
    /// now; pending documents and fresh approvals still awaiting names pass too.
    Holds,
    /// An approval does not hold, or only expired.
    DoesNotHold,
    /// No approval is known not to hold, but one pins a name that cannot be told
    /// about now.
    CannotTell,
}

impl Gate {
    /// The gate of many: the one place they are folded (DEC-26). One that does not
    /// hold makes it [`DoesNotHold`](Self::DoesNotHold); else one that cannot be told
    /// makes it [`CannotTell`](Self::CannotTell); else it [`Holds`](Self::Holds),
    /// none at all too.
    pub fn fold(gates: impl IntoIterator<Item = Gate>) -> Gate {
        gates
            .into_iter()
            .fold(Self::Holds, |folded, gate| match (folded, gate) {
                (Self::DoesNotHold, _) | (_, Self::DoesNotHold) => Self::DoesNotHold,
                (Self::CannotTell, _) | (_, Self::CannotTell) => Self::CannotTell,
                (Self::Holds, Self::Holds) => Self::Holds,
            })
    }

    /// Whether the gate passes: only when it [`Holds`](Self::Holds).
    pub fn passes(self) -> bool {
        matches!(self, Self::Holds)
    }
}

/// The result of `stats`: how the work went, as the ledger tells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatsReport {
    /// The measures ([`stats::of`](crate::domain::shelf::stats::of)).
    pub stats: Stats,
    /// The keys of the valid documents, for the documents `health` names.
    pub names: Names,
    /// What is wrong around the documents.
    pub health: Health,
    /// What the run tells beside the answer ([`StoreNotice`]): not a fault, and not in
    /// `health`.
    pub notice: StoreNotice,
}

/// The result of `moves`: the names approvals pinned something at that have nothing
/// behind them now, each with where its space's adapter suggests it moved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovesReport {
    /// The gone names with their candidates, and the spaces that cannot suggest
    /// ([`GoneNames::suggest`](crate::domain::shelf::ledger::GoneNames::suggest)).
    pub suggestions: MoveSuggestions,
    /// The keys of the valid documents, for the documents that pin a gone name and
    /// those `health` names.
    pub names: Names,
    /// What is wrong around the documents.
    pub health: Health,
    /// What the run tells beside the answer ([`StoreNotice`]): not a fault, and not in
    /// `health`.
    pub notice: StoreNotice,
}

/// The result of `doctor`: the signs of what the shelf costs to keep.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoctorReport {
    /// The findings, and the spaces that read no selection
    /// ([`findings`](crate::domain::shelf::doctor::findings)).
    pub findings: Findings,
    /// The keys of the valid documents, for the documents the findings and `health`
    /// name.
    pub names: Names,
    /// What is wrong around the documents.
    pub health: Health,
    /// How many records of the kind exempt stand in the ledger
    /// ([`Ledger::exemption_records`](crate::domain::shelf::ledger::Ledger::exemption_records)):
    /// written by a release before 0.6.0, they have no effect.
    pub exemption_records: usize,
    /// What the run tells beside the answer ([`StoreNotice`]): not a fault, and not in
    /// `health`.
    pub notice: StoreNotice,
}

/// One item of what an approval saw, with what reading its content back came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovedItem {
    /// The item: what it is in the approval, its hash and its address.
    pub item: SnapshotItem,
    /// The content as it was approved, or why it could not be read back.
    pub retrieval: Retrieval,
}

/// The result of `get --approved`: what the approval that stands saw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovedReport {
    /// The document as the answers show it now.
    pub row: Row,
    /// What the approval saw.
    pub snapshot: Snapshot,
    /// Each item of it, in the order of the snapshot, with its content.
    pub items: Vec<ApprovedItem>,
    /// The keys of the valid documents.
    pub names: Names,
    /// What is wrong around them.
    pub health: Health,
    /// What the run tells beside the answer ([`StoreNotice`]): not a fault, and not in
    /// `health`.
    pub notice: StoreNotice,
}

/// One item of an approval set beside what it is now: values, not a text (the text
/// of a difference is the surface's work).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffItem {
    /// The item as it was approved, beside what it is now: its hash now, whether it
    /// changed, and for a document the file that holds it now
    /// ([`SnapshotItem::compared`]).
    pub compared: ItemCompared,
    /// The content as it was approved, or why it could not be read back.
    pub approved: Retrieval,
    /// The bytes of the document's file, or of the artifact, now; none when nothing
    /// is there.
    pub current: Option<Vec<u8>>,
}

/// The result of `diff`: each item of the approval that stands, then and now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffReport {
    /// The document as the answers show it now.
    pub row: Row,
    /// What the approval saw.
    pub snapshot: Snapshot,
    /// Each item, then and now, in the order of the snapshot.
    pub items: Vec<DiffItem>,
    /// The keys of the valid documents.
    pub names: Names,
    /// What is wrong around them.
    pub health: Health,
    /// What the run tells beside the answer ([`StoreNotice`]): not a fault, and not in
    /// `health`.
    pub notice: StoreNotice,
}

/// What `judge` wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Judged {
    /// The record that was appended.
    pub record: Record,
    /// The document it is about; for a revocation, the document whose standing
    /// decision was withdrawn.
    pub subject: DocId,
    /// The key of the document, when it is valid.
    pub key: Option<DocKey>,
    /// For a deprecation, the documents that take the place of the one deprecated.
    pub successors: Option<Successors>,
    /// For an approval, the names of the document's links to artifacts with nothing
    /// there ([`Doc::absent_artifacts`]); a `depends` link pins each as absent.
    /// Empty otherwise.
    pub absent: Vec<(EntryName, ArtifactKey)>,
    /// For the approval of a document never approved, its list of the related approved
    /// documents it has not met, when `[check] unmet` is declared and the list has
    /// something to say. None otherwise.
    pub unmet: Option<UnmetTold>,
}

/// What a run of `judge` wrote, and the approvals it left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JudgedAll {
    /// The records written, in the order the documents were named.
    pub judged: Vec<Judged>,
    /// The approvals not made, in the order the documents were named: each would
    /// have repeated the reading of the one who approves ([`LeftOutWhy::Repeats`]).
    /// Only an approval is left out; every other verb is judged or refused. (A named
    /// approval that [`LeftOutWhy::Unmet`] would leave out is refused instead:
    /// [`ShelfError::Unmet`](super::ShelfError::Unmet).)
    pub left_out: Vec<LeftOut>,
}

/// Why an approval asked for was not made.
// A `Degradation` holds every cause inline (the enum is as large as that), and a run
// leaves out few approvals: boxing it would add an allocation and a deref to each read
// of it, to save copying a few words. (A link that cannot be followed shrank when its
// collision of keys was boxed, which narrowed the other variants and so the lint.)
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LeftOutWhy {
    /// Of `judge approve --stale`: its approval is broken now.
    Broken(Degradation),
    /// Of `judge approve --stale` or `--pending`: the model refuses its frame now (an
    /// upstream decided against, an artifact that cannot be told, a link that cannot
    /// be followed, a cycle it would close).
    Refused(FrameRefusal),
    /// Of `judge approve --stale` or `--pending`: a `Depends` link names an upstream
    /// that is broken, pending or stale and not in the run, or left out.
    StandsOn {
        /// The link, the upstream and why.
        held: HeldBack,
        /// The upstream's key, when it is valid.
        key: Option<DocKey>,
    },
    /// Of `judge approve`, and of `--stale` for one stale only through what an
    /// earlier approval of the run approved again: an approval made now would be a
    /// [`Repeat`], by one who already read the content that stands and with the
    /// expiry of that reading, so it would add nothing. That one may be fresh or not
    /// (stale over a pending upstream, say): it is the repeat that is told, not a
    /// freshness. It stands, and holds back nothing that stands on it.
    ///
    /// [`Repeat`]: crate::domain::shelf::ledger::ApprovalKind::Repeat
    Repeats {
        /// The approval that stands.
        approval: JudgementId,
    },
    /// Of `judge approve --stale`: an approval made now would be a
    /// [`SecondReading`], of the content that stands by one who has not read it,
    /// which a run that chose the document by a rule does not write; it is said by
    /// naming the document. It stands, and holds back nothing that stands on it.
    ///
    /// [`SecondReading`]: crate::domain::shelf::ledger::ApprovalKind::SecondReading
    SecondReading {
        /// The approval that stands.
        approval: JudgementId,
    },
    /// Of `judge approve --stale` or `--pending`: the rules of who may decide do not
    /// admit the actor to approve in the document's book. It is not approved, and
    /// holds back what stands on it; `judge approve <ref>` refuses such an approval
    /// instead ([`ShelfError::NotAdmitted`](super::ShelfError::NotAdmitted)).
    NotAdmitted(NotAdmitted),
    /// Of `judge approve --pending`: `[check] unmet` counts at `error` and the document
    /// has not met a related approved document. It is not approved, and holds back what
    /// stands on it; `judge approve <ref>` refuses such an approval instead
    /// ([`ShelfError::Unmet`](super::ShelfError::Unmet)).
    Unmet(UnmetTold),
}

/// The kind of a [`LeftOutWhy`], without what it carries: the one place the kinds
/// of reason are listed, and the one place a reason is put under one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LeftOutKind {
    /// [`LeftOutWhy::Broken`].
    Broken,
    /// [`LeftOutWhy::Refused`].
    Refused,
    /// [`LeftOutWhy::StandsOn`].
    StandsOn,
    /// [`LeftOutWhy::Repeats`].
    Repeats,
    /// [`LeftOutWhy::SecondReading`].
    SecondReading,
    /// [`LeftOutWhy::NotAdmitted`].
    NotAdmitted,
    /// [`LeftOutWhy::Unmet`].
    Unmet,
}

impl LeftOutWhy {
    /// The kind of this reason.
    pub fn kind(&self) -> LeftOutKind {
        match self {
            Self::Broken(_) => LeftOutKind::Broken,
            Self::Refused(_) => LeftOutKind::Refused,
            Self::StandsOn { .. } => LeftOutKind::StandsOn,
            Self::Repeats { .. } => LeftOutKind::Repeats,
            Self::SecondReading { .. } => LeftOutKind::SecondReading,
            Self::NotAdmitted(_) => LeftOutKind::NotAdmitted,
            Self::Unmet(_) => LeftOutKind::Unmet,
        }
    }
}

impl From<LeaveOut> for LeftOutWhy {
    fn from(leave: LeaveOut) -> Self {
        match leave {
            LeaveOut::Repeats { approval } => Self::Repeats { approval },
            LeaveOut::SecondReading { approval } => Self::SecondReading { approval },
        }
    }
}

/// An approval asked for that was not made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftOut {
    /// The document.
    pub doc: DocId,
    /// Its key, when it is valid.
    pub key: Option<DocKey>,
    /// Why it was left out.
    pub why: LeftOutWhy,
}
