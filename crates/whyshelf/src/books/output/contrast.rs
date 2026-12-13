//! The answer of `contrast` ([`ContrastOut`]): how the two sides were read, every
//! document on the side or sides it is on (those the same at both counted in
//! `hidden` unless `--all`), every book and every covering link on the sides that
//! declare it, why a side's declaration cannot be used, whether the ledger before
//! is kept whole after (`ledger`, whose three keys are always there), and whether who
//! committed what the change wrote may write it (`committed`, whose keys are fixed).
//!
//! `committed` copies the library's verdicts and reasons and decides none: each value
//! is an enum of its own here, written from the domain's variants by one exhaustive
//! match, so its words are the variant names alone and `schema` lists them.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::Serialize;
use whyshelf_core::app::shelf::ContrastReport;
use whyshelf_core::domain::id::DocId;
use whyshelf_core::domain::shelf::commits::{
    BaseUnusable, CommitAuthor, CommitPermission, CommitRefusal, KeepPermission, KeepRefusal,
};
use whyshelf_core::domain::shelf::committed::{
    CommitBy, Committed, CommittedVerdict, FileWrites, MapWrites, NotCommits, RecordWrites,
    UnaskedUnit, UnitCommitted, UnitVerdict,
};
use whyshelf_core::domain::shelf::contrast::{
    BookSide, Content, ContrastRow, CoverListing, DocFile, GapsCompared, LinkContrast, LinkSide,
    SideDoc,
};
use whyshelf_core::domain::shelf::coverage::{Assessed, CoverTarget};
use whyshelf_core::domain::shelf::freshness::Holding;
use whyshelf_core::domain::shelf::kept::{Kept, LostHow, LostRecord, UnreadFile};
use whyshelf_core::domain::shelf::schema::Undeclared;
use whyshelf_core::domain::shelf::sides::OnSides;

use super::cover::{completeness_why, completeness_word};
use super::impact::{UntoldPinOut, doc_of, untold_out};
use super::words::{content_word, holding_word, ran_by, schema_problem, standing};
use super::{DocRef, HealthOut, Namer};
use crate::books::respond::Passing;

/// The map of committers, relative to the project root: the file a unit `map` is of,
/// and the file `check` names for a problem of the map.
pub(super) const COMMITS_FILE: &str = ".whyshelf/commits.toml";

/// What is on which side: `on` is `before`, `after` or `both`, beside what each side
/// it is on holds.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "on", rename_all = "snake_case")]
pub enum OnSidesOut<T> {
    /// On the side before only.
    Before {
        /// What the side before holds.
        before: T,
    },
    /// On the side after only.
    After {
        /// What the side after holds.
        after: T,
    },
    /// On both sides.
    Both {
        /// What the side before holds.
        before: T,
        /// What the side after holds.
        after: T,
    },
}

impl<T> OnSidesOut<T> {
    /// The sides of `sides`, each written by `f`, with the side it is of
    /// (`false` before, `true` after).
    fn of<U>(sides: &OnSides<U>, mut f: impl FnMut(bool, &U) -> T) -> Self {
        match sides {
            OnSides::Before(before) => Self::Before {
                before: f(false, before),
            },
            OnSides::After(after) => Self::After {
                after: f(true, after),
            },
            OnSides::Both { before, after } => Self::Both {
                before: f(false, before),
                after: f(true, after),
            },
        }
    }
}

/// The file of a document on one side: `file` is `valid` (with its key and path),
/// `invalid`, or `unknown`.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "file", rename_all = "snake_case")]
pub enum FileOut {
    /// A valid document.
    Valid {
        /// Its key there (`book:KEY`).
        key: String,
        /// The path of its file there.
        path: String,
    },
    /// A file that is no valid document.
    Invalid,
    /// No file is known to carry it; a file whose identity cannot be read, or a side of
    /// a merge conflict, may.
    Unknown,
}

/// What a document is on one side.
#[derive(Debug, Serialize, JsonSchema)]
pub struct SideDocOut {
    /// Its file there.
    #[serde(flatten)]
    pub file: FileOut,
    /// Where it stands there: `pending`, `denied`, `deprecated`, `retired`, or for an
    /// approval `fresh`, `awaiting`, `expired`, `stale` or `broken`.
    pub standing: &'static str,
    /// Whether its approval holds there, as `impact` and `stale` read it: `pending`,
    /// `against`, `holds`, `cannot_tell` or `does_not_hold` (`not_there` for an
    /// identity no record and no file has there).
    pub holding: &'static str,
    /// The names it stands on that cannot be told there.
    pub untold: Vec<UntoldPinOut>,
}

/// One document.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ContrastDocOut {
    /// The document, by the key it has after (before, when it has none after).
    pub doc: DocRef,
    /// What it is on each side it is on.
    pub sides: OnSidesOut<SideDocOut>,
    /// Whether its content is the same at both sides: `same`, `differs`, `unreadable`
    /// (not valid at one side or both, so it cannot be compared) or `one_side` (it is
    /// on one side only).
    pub content: &'static str,
}

/// A book on one side.
#[derive(Debug, Serialize, JsonSchema)]
pub struct BookSideOut {
    /// Its valid documents.
    pub valid: usize,
    /// Its files that are no valid document.
    pub invalid: usize,
    /// Its documents by the word of their standing; a standing none has is left out.
    pub standings: BTreeMap<&'static str, usize>,
    /// How many of its documents hold as far as can be told and stand on names that
    /// cannot be told (`cannot_tell`).
    pub cannot_tell: usize,
}

/// A book, on the sides that declare it.
#[derive(Debug, Serialize, JsonSchema)]
pub struct BookContrastOut {
    /// The book.
    pub book: String,
    /// What it is on each side that declares it.
    pub sides: OnSidesOut<BookSideOut>,
}

/// A target a covering link expects that nobody reaches.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GapOut {
    /// A document.
    Doc {
        /// The document.
        doc: DocRef,
    },
    /// A name of the space of the link.
    Artifact {
        /// The name.
        name: String,
    },
    /// A part of a listing, taken whole.
    Part {
        /// The space of the part.
        space: String,
        /// The part, as the adapter names it.
        name: String,
    },
}

/// What a covering link expects: `targets` is `docs` (the documents of a book) or
/// `names` (the names a selection takes in a space, with how complete their listing
/// is).
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "targets", rename_all = "snake_case")]
pub enum ListingOut {
    /// The documents of a book.
    Docs,
    /// The names a selection takes in a space.
    Names {
        /// Whether every name the selection takes is listed: `all`, `partial`,
        /// `cannot_list` or `not_asked`.
        completeness: &'static str,
        /// Why the listing is not the whole, for `partial` and `cannot_list`; null
        /// otherwise.
        why: Option<String>,
        /// Whether everything the selection takes is assessed.
        assessed_whole: bool,
    },
}

/// A covering link on one side.
#[derive(Debug, Serialize, JsonSchema)]
pub struct LinkSideOut {
    /// How strongly it expects its targets: `error` or `warn`.
    pub strength: &'static str,
    /// What it expects.
    #[serde(flatten)]
    pub listing: ListingOut,
    /// Its gaps there.
    pub gaps: Vec<GapOut>,
}

/// The gaps of a link at one side and not at the other, or why they are not compared:
/// `compared` is `yes`, `one_side` or `not_listed_whole`.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "compared", rename_all = "snake_case")]
pub enum OnlyGapsOut {
    /// Both sides declare it and their gaps are all there are.
    #[serde(rename = "yes")]
    Compared {
        /// Gaps before and not after.
        before: Vec<GapOut>,
        /// Gaps after and not before.
        after: Vec<GapOut>,
    },
    /// One side alone declares it: nothing to compare with.
    OneSide,
    /// A link to artifacts both sides declare, and a side did not list every name its
    /// selection takes: that side proves no gap of a name, so nothing is compared.
    NotListedWhole,
}

/// A covering link, on the sides that declare it.
#[derive(Debug, Serialize, JsonSchema)]
pub struct LinkContrastOut {
    /// The book that declares it.
    pub book: String,
    /// The link.
    pub link: String,
    /// What it is on each side that declares it.
    pub sides: OnSidesOut<LinkSideOut>,
    /// The gaps at one side only, or why they are not compared.
    pub only_gaps: OnlyGapsOut,
}

/// Whether a side's declaration of the books can be used.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "declared", rename_all = "snake_case")]
pub enum DeclaredOut {
    /// It is there and sound.
    Sound,
    /// It is there and has problems: nothing of that side is read.
    Unsound {
        /// Each problem.
        problems: Vec<String>,
    },
    /// It is not there (a revision before the books were declared): nothing of that
    /// side is read.
    Missing,
}

/// A record of the ledger before that is not in the ledger after.
#[derive(Debug, Serialize, JsonSchema)]
pub struct LostRecordOut {
    /// The identity of the record.
    pub record: String,
    /// How it is not there: `gone` (no record of its identity is in the ledger after) or
    /// `rewritten` (records of its identity are there and this one is not: its content
    /// was rewritten, or it was one of two that conflict and is gone).
    pub how: &'static str,
    /// The documents it is about, by the key each has after (before, when it has none
    /// after): the subject of a decision, and for a revocation or a reinterpretation
    /// what it withdraws or raises. None for a record about an artifact alone.
    pub docs: Vec<DocRef>,
}

/// Whether the ledger before is kept whole after. All three keys are always there.
#[derive(Debug, Serialize, JsonSchema)]
pub struct LedgerOut {
    /// `whole` (every record before is after), `lost` (some are not) or `cannot_tell` (a
    /// file of the ledger that cannot be read stands in the way).
    pub kept: &'static str,
    /// For `lost`, the records that are not in the ledger after. For `cannot_tell`,
    /// those not found there, which may be in a file that cannot be read. Empty
    /// otherwise.
    pub lost: Vec<LostRecordOut>,
    /// For `cannot_tell`, the files of the ledger that cannot be read and stand in the
    /// way: those after, and those before that are not among them. Empty otherwise.
    pub unreadable: Vec<String>,
}

/// Whether who committed each unit the change wrote may write it, by the map of
/// committers of the base (`.whyshelf/commits.toml`). All four keys are always there.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CommittedOut {
    /// The verdict on the whole: `no_rule` (the base holds no map, so nothing is
    /// asked), `admitted`, `refused` or `cannot_tell`.
    pub verdict: CommittedVerdictOut,
    /// The map of the base: `absent`, `rule` (a sound map), or why the map there
    /// cannot be used: `unusable`, `not_a_file` or `through_link`.
    pub base: BaseOut,
    /// For a base whose map is a rule, each unit the change wrote, by `unit`, with who
    /// committed it. Empty otherwise.
    pub units: Vec<UnitOut>,
    /// For a base whose map cannot be used, each unit the change wrote, which is not
    /// asked about (the verdict on the whole says so). Empty otherwise.
    pub unasked: Vec<UnaskedOut>,
}

/// The verdict on who committed what the change wrote.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CommittedVerdictOut {
    /// The base holds no map: nothing is asked, and it passes.
    NoRule,
    /// Every unit was committed by an identity the map lets write it: it passes.
    Admitted,
    /// A unit was committed by an identity the map does not let write it.
    Refused,
    /// Who wrote a unit cannot be told.
    CannotTell,
}

/// The map of committers of the base.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BaseOut {
    /// The base holds no map.
    Absent,
    /// The base holds a sound map: the rule.
    Rule,
    /// A file there that cannot be read as a map, or a map that is not sound.
    Unusable,
    /// Something that is no file is there.
    NotAFile,
    /// The map, or a directory above it, is a symbolic link.
    ThroughLink,
}

/// The verdict on one unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum UnitVerdictOut {
    /// Every commit that wrote it was by an identity the map lets write it.
    Admitted,
    /// A commit that wrote it was by an identity the map does not let write it.
    Refused,
    /// Who wrote it cannot be told.
    CannotTell,
}

/// Why who wrote what between the ends cannot be told at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NotCommitsOut {
    /// The end after is not committed yet (`--index`).
    NotYetCommitted,
    /// The ends are directories, which keep no history of who wrote what.
    Directories,
    /// The history between the ends is not all there (a shallow clone).
    HistoryCutShort,
    /// The end before is not before the end after.
    EndsNotInLine,
}

/// Where a record was read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RecordPlaceOut {
    /// From the files in `files`.
    Files,
    /// From no path of the project.
    Unplaced,
}

/// What can be told of who wrote a record: where it was read from, or why nothing
/// can be told.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum RecordWritesOut {
    /// Where it was read from.
    Place(RecordPlaceOut),
    /// Why who wrote what between the ends cannot be told.
    NotCommits(NotCommitsOut),
}

/// What can be told of who wrote a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PathWritesOut {
    /// The commits that wrote it are in `commits`.
    Commits,
    /// No commit between the ends wrote what the end after holds there, as when a
    /// merge resolved it.
    NoCommit,
    /// The path, or a directory above it, is a symbolic link at the end after.
    ThroughLink,
    /// The end after holds no file there.
    NotAFile,
}

/// What can be told of who wrote the map: of its path, or why nothing can be told.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum MapWritesOut {
    /// Of its path.
    Path(PathWritesOut),
    /// Why who wrote what between the ends cannot be told.
    NotCommits(NotCommitsOut),
}

/// What the map says of a commit that wrote a record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SaidOut {
    /// Its identity writes the record's actor as itself.
    AsItself,
    /// Its identity may write records of this kind for the record's actor.
    RanFor,
    /// The commit names no author the map can read.
    NoAuthor,
    /// The author's email is in no identity of the map.
    UnknownAuthor,
    /// The record's actor is no name of its identity.
    NotItsName,
    /// The record's `ran_by` is no name of its identity.
    RanByNotItsName,
    /// Its identity may write for no one else.
    NoRanFor,
    /// Its identity may not write for the record's actor.
    ActorNotRunFor,
    /// Its identity may not write records of this kind for others.
    KindNotRunFor,
}

/// What the map says of a commit that changed the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum KeepSaidOut {
    /// Its identity is a keeper.
    Keeper,
    /// The commit names no author the map can read.
    NoAuthor,
    /// The author's email is in no identity of the map.
    UnknownAuthor,
    /// Its identity is no keeper.
    NotAKeeper,
}

/// Why a file of the ledger cannot be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum UnreadWhyOut {
    /// A record of a form newer than this whyshelf reads.
    NewerRecord,
    /// No record: text that is not one, or not text.
    NoRecord,
}

/// A commit that wrote a file of a record.
#[derive(Debug, Serialize, JsonSchema)]
pub struct RecordCommitOut {
    /// The commit (its full object name).
    pub commit: String,
    /// The email of its author, as recorded; null when it names none that can be read.
    pub author: Option<String>,
    /// What the map says of it.
    pub said: SaidOut,
}

/// A commit that changed the map.
#[derive(Debug, Serialize, JsonSchema)]
pub struct MapCommitOut {
    /// The commit (its full object name).
    pub commit: String,
    /// The email of its author, as recorded; null when it names none that can be read.
    pub author: Option<String>,
    /// What the map says of it.
    pub said: KeepSaidOut,
}

/// A file a record was read from, with who wrote it.
#[derive(Debug, Serialize, JsonSchema)]
pub struct RecordFileOut {
    /// The file, relative to the project root.
    pub file: String,
    /// What can be told of who wrote it.
    pub writes: PathWritesOut,
    /// For `commits`, every commit between the ends that touched it. Empty otherwise.
    pub commits: Vec<RecordCommitOut>,
}

/// A unit the change wrote, by `unit`, with who committed it.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "unit", rename_all = "snake_case")]
pub enum UnitOut {
    /// A record the change adds to the ledger, or writes anew.
    Record {
        /// The verdict on it.
        verdict: UnitVerdictOut,
        /// The identity of the record.
        record: String,
        /// Its kind (`approve`, `same`, ...).
        kind: &'static str,
        /// The name it writes as its actor.
        actor: String,
        /// Who ran the command, when not the actor; null otherwise.
        ran_by: Option<String>,
        /// The documents it is about.
        docs: Vec<DocRef>,
        /// What can be told of who wrote it.
        writes: RecordWritesOut,
        /// For `files`, each file it was read from. Empty otherwise.
        files: Vec<RecordFileOut>,
    },
    /// A file of the ledger the change adds or changes that cannot be read: who wrote
    /// it cannot be told against a name.
    Unreadable {
        /// The verdict on it.
        verdict: UnitVerdictOut,
        /// The file, relative to the project root.
        file: String,
        /// Why it cannot be read.
        why: UnreadWhyOut,
    },
    /// The change of the map itself.
    Map {
        /// The verdict on it.
        verdict: UnitVerdictOut,
        /// The map, relative to the project root.
        file: &'static str,
        /// What can be told of who wrote it.
        writes: MapWritesOut,
        /// For `commits`, every commit between the ends that touched it. Empty
        /// otherwise.
        commits: Vec<MapCommitOut>,
    },
}

/// A unit the change wrote while the map of the base cannot be used, by `unit`: told,
/// never asked about.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "unit", rename_all = "snake_case")]
pub enum UnaskedOut {
    /// A record the change adds to the ledger, or writes anew.
    Record {
        /// The identity of the record.
        record: String,
        /// Its kind (`approve`, `same`, ...).
        kind: &'static str,
        /// The name it writes as its actor.
        actor: String,
        /// Who ran the command, when not the actor; null otherwise.
        ran_by: Option<String>,
        /// The documents it is about.
        docs: Vec<DocRef>,
    },
    /// A file of the ledger the change adds or changes that cannot be read.
    Unreadable {
        /// The file, relative to the project root.
        file: String,
        /// Why it cannot be read.
        why: UnreadWhyOut,
    },
    /// The change of the map itself.
    Map {
        /// The map, relative to the project root.
        file: &'static str,
    },
}

/// The answer of `contrast`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ContrastOut {
    /// Whether the gate of contrast passes: the ledger before is kept whole after
    /// (`ledger`), and who committed what the change wrote may write it (`committed`).
    /// The same with or without `--exit-code`; with it, the status of the command is
    /// made from this field.
    pub passes: bool,
    /// How the two sides were read, as asked (`git: <since> -> <until>`, `git:
    /// <since> -> the index`, `files: <before> -> <after>`).
    pub way: String,
    /// Every document either side has, in the order of the identities; without
    /// `--all`, not those the same at both sides.
    pub docs: Vec<ContrastDocOut>,
    /// How many documents are left out of `docs` as the same at both sides: on both,
    /// the same content, file (its key and path too), standing and holding. Zero with
    /// `--all`.
    pub hidden: usize,
    /// Every book either side declares, by name.
    pub books: Vec<BookContrastOut>,
    /// Every covering link either side declares, by book and name.
    pub links: Vec<LinkContrastOut>,
    /// Whether the declaration before can be used.
    pub declared_before: DeclaredOut,
    /// Whether the declaration after can be used.
    pub declared_after: DeclaredOut,
    /// What is wrong around the documents before; null when that side was not read.
    pub health_before: Option<HealthOut>,
    /// What is wrong around the documents after; null when that side was not read.
    pub health_after: Option<HealthOut>,
    /// Whether the ledger before is kept whole after, whatever either declaration says.
    /// The same with or without `--exit-code`.
    pub ledger: LedgerOut,
    /// Whether who committed what the change wrote may write it, by the map of
    /// committers of the base, whatever either declaration says. The same with or
    /// without `--exit-code`.
    pub committed: CommittedOut,
}

impl Passing for ContrastOut {
    type Says = bool;

    /// `passes`, which the mapper copies from the library's one entry
    /// ([`ContrastGate::passes`]).
    ///
    /// [`ContrastGate::passes`]: whyshelf_core::domain::shelf::contrast::ContrastGate::passes
    fn says(&self) -> bool {
        self.passes
    }
}

/// Whether a row is the same at both sides in every way the answer shows, and so
/// hidden without `--all`.
fn unchanged(row: &ContrastRow) -> bool {
    matches!(row.sides(), OnSides::Both { before, after } if before == after)
        && row.content() == Content::Same
}

fn side_doc_out(doc: &SideDoc) -> SideDocOut {
    let untold = match doc.holding() {
        Holding::CannotTell { untold, .. } => untold.iter().map(untold_out).collect(),
        Holding::DoesNotHold { untold, .. } => untold.iter().map(untold_out).collect(),
        Holding::NotThere | Holding::Pending | Holding::Against(_) | Holding::Holds(_) => {
            Vec::new()
        }
    };
    let file = match doc.file() {
        DocFile::Valid { key, origin, .. } => FileOut::Valid {
            key: key.to_string(),
            path: origin.to_string(),
        },
        DocFile::Invalid { .. } => FileOut::Invalid,
        DocFile::Unknown(_) => FileOut::Unknown,
    };
    SideDocOut {
        file,
        standing: standing(doc.standing().kind()),
        holding: holding_word(doc.holding()),
        untold,
    }
}

fn book_side_out(side: &BookSide) -> BookSideOut {
    BookSideOut {
        valid: side.tally().valid,
        invalid: side.tally().invalid,
        standings: side
            .kinds()
            .iter()
            .map(|(kind, count)| (standing(*kind), *count))
            .collect(),
        cannot_tell: side.cannot_tell(),
    }
}

fn gap_out(namer: &Namer<'_>, target: &CoverTarget) -> GapOut {
    match target {
        CoverTarget::Doc(id) => GapOut::Doc {
            doc: namer.doc(*id),
        },
        CoverTarget::Artifact(name) => GapOut::Artifact {
            name: name.to_string(),
        },
        CoverTarget::Part(part) => GapOut::Part {
            space: part.space().to_string(),
            name: part.name().to_string(),
        },
    }
}

fn link_side_out(namer: &Namer<'_>, side: &LinkSide) -> LinkSideOut {
    let listing = match side.listing() {
        CoverListing::Docs => ListingOut::Docs,
        CoverListing::Names {
            completeness,
            assessed,
        } => ListingOut::Names {
            completeness: completeness_word(completeness),
            why: completeness_why(completeness),
            assessed_whole: matches!(assessed, Assessed::Whole { .. }),
        },
    };
    LinkSideOut {
        strength: side.severity().word(),
        listing,
        gaps: side.gaps().iter().map(|gap| gap_out(namer, gap)).collect(),
    }
}

fn link_out(before: &Namer<'_>, after: &Namer<'_>, link: &LinkContrast) -> LinkContrastOut {
    let namer = |is_after: bool| if is_after { after } else { before };
    LinkContrastOut {
        book: link.book().to_string(),
        link: link.link().to_string(),
        sides: OnSidesOut::of(link.sides(), |is_after, side| {
            link_side_out(namer(is_after), side)
        }),
        only_gaps: match link.only_gaps() {
            GapsCompared::Compared(only) => OnlyGapsOut::Compared {
                before: only.before.iter().map(|gap| gap_out(before, gap)).collect(),
                after: only.after.iter().map(|gap| gap_out(after, gap)).collect(),
            },
            GapsCompared::OneSide => OnlyGapsOut::OneSide,
            GapsCompared::NotListedWhole => OnlyGapsOut::NotListedWhole,
        },
    }
}

fn declared_out(undeclared: Option<&Undeclared>) -> DeclaredOut {
    match undeclared {
        None => DeclaredOut::Sound,
        Some(Undeclared::Unsound(problems)) => DeclaredOut::Unsound {
            problems: problems.iter().map(schema_problem).collect(),
        },
        Some(Undeclared::Missing) => DeclaredOut::Missing,
    }
}

fn lost_out(before: &Namer<'_>, after: &Namer<'_>, lost: &LostRecord) -> LostRecordOut {
    LostRecordOut {
        record: lost.id().to_string(),
        how: match lost.how() {
            LostHow::Gone => "gone",
            LostHow::Rewritten => "rewritten",
        },
        docs: lost
            .docs()
            .iter()
            .map(|id| doc_of(before, after, *id))
            .collect(),
    }
}

fn lost_list<'a>(
    before: &Namer<'_>,
    after: &Namer<'_>,
    records: impl Iterator<Item = &'a LostRecord>,
) -> Vec<LostRecordOut> {
    records.map(|lost| lost_out(before, after, lost)).collect()
}

/// Whether the ledger before is kept whole after, in the words of the answer.
fn ledger_out(before: &Namer<'_>, after: &Namer<'_>, kept: &Kept) -> LedgerOut {
    match kept {
        Kept::Whole => LedgerOut {
            kept: "whole",
            lost: Vec::new(),
            unreadable: Vec::new(),
        },
        Kept::Lost(records) => LedgerOut {
            kept: "lost",
            lost: lost_list(before, after, records.iter()),
            unreadable: Vec::new(),
        },
        Kept::CannotTell {
            missing,
            unreadable,
        } => LedgerOut {
            kept: "cannot_tell",
            lost: lost_list(before, after, missing.iter()),
            unreadable: unreadable.iter().map(ToString::to_string).collect(),
        },
    }
}

fn committed_verdict_out(verdict: CommittedVerdict) -> CommittedVerdictOut {
    match verdict {
        CommittedVerdict::NoRule => CommittedVerdictOut::NoRule,
        CommittedVerdict::Admitted => CommittedVerdictOut::Admitted,
        CommittedVerdict::Refused => CommittedVerdictOut::Refused,
        CommittedVerdict::CannotTell => CommittedVerdictOut::CannotTell,
    }
}

fn unit_verdict_out(verdict: UnitVerdict) -> UnitVerdictOut {
    match verdict {
        UnitVerdict::Admitted => UnitVerdictOut::Admitted,
        UnitVerdict::Refused => UnitVerdictOut::Refused,
        UnitVerdict::CannotTell => UnitVerdictOut::CannotTell,
    }
}

fn base_unusable_out(why: &BaseUnusable) -> BaseOut {
    match why {
        BaseUnusable::Unusable(_) => BaseOut::Unusable,
        BaseUnusable::NotAFile(_) => BaseOut::NotAFile,
        BaseUnusable::ThroughLink => BaseOut::ThroughLink,
    }
}

fn not_commits_out(why: &NotCommits) -> NotCommitsOut {
    match why {
        NotCommits::NotYetCommitted => NotCommitsOut::NotYetCommitted,
        NotCommits::Directories => NotCommitsOut::Directories,
        NotCommits::HistoryCutShort => NotCommitsOut::HistoryCutShort,
        NotCommits::EndsNotInLine => NotCommitsOut::EndsNotInLine,
    }
}

fn said_out(permission: &CommitPermission) -> SaidOut {
    match permission {
        CommitPermission::AsItself => SaidOut::AsItself,
        CommitPermission::RanFor => SaidOut::RanFor,
        CommitPermission::Refused(refusal) => match refusal {
            CommitRefusal::NoAuthor => SaidOut::NoAuthor,
            CommitRefusal::UnknownAuthor => SaidOut::UnknownAuthor,
            CommitRefusal::NotItsName { .. } => SaidOut::NotItsName,
            CommitRefusal::RanByNotItsName { .. } => SaidOut::RanByNotItsName,
            CommitRefusal::NoRanFor => SaidOut::NoRanFor,
            CommitRefusal::ActorNotRunFor { .. } => SaidOut::ActorNotRunFor,
            CommitRefusal::KindNotRunFor { .. } => SaidOut::KindNotRunFor,
        },
    }
}

fn keep_said_out(permission: &KeepPermission) -> KeepSaidOut {
    match permission {
        KeepPermission::Keeper => KeepSaidOut::Keeper,
        KeepPermission::Refused(refusal) => match refusal {
            KeepRefusal::NoAuthor => KeepSaidOut::NoAuthor,
            KeepRefusal::UnknownAuthor => KeepSaidOut::UnknownAuthor,
            KeepRefusal::NotAKeeper { .. } => KeepSaidOut::NotAKeeper,
        },
    }
}

fn unread_why_out(file: &UnreadFile) -> UnreadWhyOut {
    match file {
        UnreadFile::NewerRecord(_) => UnreadWhyOut::NewerRecord,
        UnreadFile::NoRecord(_) => UnreadWhyOut::NoRecord,
    }
}

/// The email of a commit's author, as recorded; none when it names none.
fn author_out(author: &CommitAuthor) -> Option<String> {
    match author {
        CommitAuthor::Email(email) => Some(email.as_str().to_owned()),
        CommitAuthor::Unnamed => None,
    }
}

fn docs_out(before: &Namer<'_>, after: &Namer<'_>, docs: &BTreeSet<DocId>) -> Vec<DocRef> {
    docs.iter().map(|id| doc_of(before, after, *id)).collect()
}

fn record_commit_out(by: &CommitBy, permission: &CommitPermission) -> RecordCommitOut {
    RecordCommitOut {
        commit: by.commit.as_str().to_owned(),
        author: author_out(&by.author),
        said: said_out(permission),
    }
}

fn map_commit_out(by: &CommitBy, permission: &KeepPermission) -> MapCommitOut {
    MapCommitOut {
        commit: by.commit.as_str().to_owned(),
        author: author_out(&by.author),
        said: keep_said_out(permission),
    }
}

/// What can be told of who wrote a record, and the files it was read from.
fn record_writes_out(writes: &RecordWrites) -> (RecordWritesOut, Vec<RecordFileOut>) {
    match writes {
        RecordWrites::Files(files) => (
            RecordWritesOut::Place(RecordPlaceOut::Files),
            files
                .iter()
                .map(|file| {
                    let (writes, commits) = match &file.writes {
                        FileWrites::Commits(commits) => (
                            PathWritesOut::Commits,
                            commits
                                .iter()
                                .map(|(by, permission)| record_commit_out(by, permission))
                                .collect(),
                        ),
                        FileWrites::NoCommit => (PathWritesOut::NoCommit, Vec::new()),
                        FileWrites::ThroughLink => (PathWritesOut::ThroughLink, Vec::new()),
                        FileWrites::NotAFile => (PathWritesOut::NotAFile, Vec::new()),
                    };
                    RecordFileOut {
                        file: file.file.to_string(),
                        writes,
                        commits,
                    }
                })
                .collect(),
        ),
        RecordWrites::NotCommits(why) => (
            RecordWritesOut::NotCommits(not_commits_out(why)),
            Vec::new(),
        ),
        RecordWrites::Unplaced => (RecordWritesOut::Place(RecordPlaceOut::Unplaced), Vec::new()),
    }
}

/// What can be told of who wrote the map, and the commits that touched it.
fn map_writes_out(writes: &MapWrites) -> (MapWritesOut, Vec<MapCommitOut>) {
    match writes {
        MapWrites::Commits(commits) => (
            MapWritesOut::Path(PathWritesOut::Commits),
            commits
                .iter()
                .map(|(by, permission)| map_commit_out(by, permission))
                .collect(),
        ),
        MapWrites::NoCommit => (MapWritesOut::Path(PathWritesOut::NoCommit), Vec::new()),
        MapWrites::ThroughLink => (MapWritesOut::Path(PathWritesOut::ThroughLink), Vec::new()),
        MapWrites::NotAFile => (MapWritesOut::Path(PathWritesOut::NotAFile), Vec::new()),
        MapWrites::NotCommits(why) => (MapWritesOut::NotCommits(not_commits_out(why)), Vec::new()),
    }
}

fn unit_out(before: &Namer<'_>, after: &Namer<'_>, unit: &UnitCommitted) -> UnitOut {
    let verdict = unit_verdict_out(unit.verdict());
    match unit {
        UnitCommitted::Record {
            id,
            by,
            kind,
            docs,
            writes,
        } => {
            let (writes, files) = record_writes_out(writes);
            UnitOut::Record {
                verdict,
                record: id.to_string(),
                kind: kind.word(),
                actor: by.actor().as_str().to_owned(),
                ran_by: ran_by(by),
                docs: docs_out(before, after, docs),
                writes,
                files,
            }
        }
        UnitCommitted::Unreadable(file) => UnitOut::Unreadable {
            verdict,
            file: file.path().to_string(),
            why: unread_why_out(file),
        },
        UnitCommitted::Map { writes } => {
            let (writes, commits) = map_writes_out(writes);
            UnitOut::Map {
                verdict,
                file: COMMITS_FILE,
                writes,
                commits,
            }
        }
    }
}

fn unasked_out(before: &Namer<'_>, after: &Namer<'_>, unit: &UnaskedUnit) -> UnaskedOut {
    match unit {
        UnaskedUnit::Record { id, by, kind, docs } => UnaskedOut::Record {
            record: id.to_string(),
            kind: kind.word(),
            actor: by.actor().as_str().to_owned(),
            ran_by: ran_by(by),
            docs: docs_out(before, after, docs),
        },
        UnaskedUnit::Unreadable(file) => UnaskedOut::Unreadable {
            file: file.path().to_string(),
            why: unread_why_out(file),
        },
        UnaskedUnit::Map => UnaskedOut::Map { file: COMMITS_FILE },
    }
}

/// Who committed what the change wrote, in the words of the answer: the library's
/// verdict and reasons, copied.
fn committed_out(before: &Namer<'_>, after: &Namer<'_>, committed: &Committed) -> CommittedOut {
    let verdict = committed_verdict_out(committed.verdict());
    match committed {
        Committed::NoRule => CommittedOut {
            verdict,
            base: BaseOut::Absent,
            units: Vec::new(),
            unasked: Vec::new(),
        },
        Committed::BaseUnusable { why, units } => CommittedOut {
            verdict,
            base: base_unusable_out(why),
            units: Vec::new(),
            unasked: units
                .iter()
                .map(|unit| unasked_out(before, after, unit))
                .collect(),
        },
        Committed::Judged(units) => CommittedOut {
            verdict,
            base: BaseOut::Rule,
            units: units
                .iter()
                .map(|unit| unit_out(before, after, unit))
                .collect(),
            unasked: Vec::new(),
        },
    }
}

/// The answer of `contrast`: every document with `all`, else those not the same at
/// both sides.
pub fn contrast(report: &ContrastReport, all: bool) -> ContrastOut {
    let before = Namer(&report.names_before);
    let after = Namer(&report.names_after);
    let (shown, hidden): (Vec<&ContrastRow>, Vec<&ContrastRow>) =
        report.rows.iter().partition(|row| all || !unchanged(row));
    ContrastOut {
        passes: report.gate.passes(),
        way: report.way.as_str().to_owned(),
        docs: shown
            .into_iter()
            .map(|row| ContrastDocOut {
                doc: doc_of(&before, &after, row.id()),
                sides: OnSidesOut::of(row.sides(), |_, doc| side_doc_out(doc)),
                content: content_word(&row.content()),
            })
            .collect(),
        hidden: hidden.len(),
        books: report
            .books
            .iter()
            .map(|book| BookContrastOut {
                book: book.book().to_string(),
                sides: OnSidesOut::of(book.sides(), |_, side| book_side_out(side)),
            })
            .collect(),
        links: report
            .links
            .iter()
            .map(|link| link_out(&before, &after, link))
            .collect(),
        declared_before: declared_out(report.declared_before.as_ref()),
        declared_after: declared_out(report.declared_after.as_ref()),
        health_before: report
            .health_before
            .as_ref()
            .map(|health| before.health(health)),
        health_after: report
            .health_after
            .as_ref()
            .map(|health| after.health(health)),
        ledger: ledger_out(&before, &after, &report.kept),
        committed: committed_out(&before, &after, &report.committed),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;
    use whyshelf_core::domain::actor::Actor;
    use whyshelf_core::domain::nonempty::NonEmptySet;
    use whyshelf_core::domain::shelf::schema::DecideKind;

    use super::*;

    /// The words a schema of words holds: its `enum`, or the `const` (or `enum`) of each
    /// schema of its `oneOf`.
    fn words_of(schema: &Value) -> BTreeSet<String> {
        if let Some(words) = schema["enum"].as_array() {
            return words
                .iter()
                .filter_map(|word| word.as_str().map(str::to_owned))
                .collect();
        }
        schema["oneOf"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|one| match one["const"].as_str() {
                Some(word) => BTreeSet::from([word.to_owned()]),
                None => words_of(one),
            })
            .collect()
    }

    #[test]
    fn the_schema_of_said_lists_exactly_the_words_every_permission_is_written_as() {
        let schema = schemars::schema_for!(ContrastOut).to_value();
        let said = &schema["$defs"]["RecordCommitOut"]["properties"]["said"];
        let said = match said["$ref"].as_str() {
            Some(reference) => &schema["$defs"][reference.trim_start_matches("#/$defs/")],
            None => said,
        };
        let names = || NonEmptySet::new(Actor::new("ana").unwrap(), []);
        let every = [
            CommitPermission::AsItself,
            CommitPermission::RanFor,
            CommitPermission::Refused(CommitRefusal::NoAuthor),
            CommitPermission::Refused(CommitRefusal::UnknownAuthor),
            CommitPermission::Refused(CommitRefusal::NotItsName { names: names() }),
            CommitPermission::Refused(CommitRefusal::RanByNotItsName { names: names() }),
            CommitPermission::Refused(CommitRefusal::NoRanFor),
            CommitPermission::Refused(CommitRefusal::ActorNotRunFor { names: names() }),
            CommitPermission::Refused(CommitRefusal::KindNotRunFor {
                kinds: NonEmptySet::new(DecideKind::Approve, []),
            }),
        ];
        let written: BTreeSet<String> = every
            .iter()
            .map(|permission| {
                serde_json::to_value(said_out(permission))
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .to_owned()
            })
            .collect();
        assert_eq!(written.len(), every.len(), "each is a word of its own");
        assert_eq!(words_of(said), written, "{said}");
    }
}
