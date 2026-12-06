//! The answer of `contrast` ([`ContrastOut`]): how the two sides were read, every
//! document on the side or sides it is on (those the same at both counted in
//! `hidden` unless `--all`), every book and every covering link on the sides that
//! declare it, why a side's declaration cannot be used, and whether the ledger before
//! is kept whole after (`ledger`, whose three keys are always there).

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::Serialize;
use whyshelf_core::app::shelf::ContrastReport;
use whyshelf_core::domain::shelf::contrast::{
    BookSide, Content, ContrastRow, CoverListing, DocFile, GapsCompared, LinkContrast, LinkSide,
    SideDoc,
};
use whyshelf_core::domain::shelf::coverage::{Assessed, CoverTarget};
use whyshelf_core::domain::shelf::freshness::Holding;
use whyshelf_core::domain::shelf::kept::{Kept, LostHow, LostRecord};
use whyshelf_core::domain::shelf::schema::Undeclared;
use whyshelf_core::domain::shelf::sides::OnSides;

use super::cover::{completeness_why, completeness_word};
use super::impact::{UntoldPinOut, doc_of, untold_out};
use super::words::{content_word, holding_word, schema_problem, standing};
use super::{DocRef, HealthOut, Namer};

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

/// A target a covering link expects that nobody reaches and nothing exempts.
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

/// The answer of `contrast`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ContrastOut {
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

/// The answer of `contrast`: every document with `all`, else those not the same at
/// both sides.
pub fn contrast(report: &ContrastReport, all: bool) -> ContrastOut {
    let before = Namer(&report.names_before);
    let after = Namer(&report.names_after);
    let (shown, hidden): (Vec<&ContrastRow>, Vec<&ContrastRow>) =
        report.rows.iter().partition(|row| all || !unchanged(row));
    ContrastOut {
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
    }
}
