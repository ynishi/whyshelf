//! The answer of `gate` ([`GateOut`]): the gate on a change as the library's report
//! gives it ([`GateReport`]), each part in the answer of its own command, the ends
//! compared, the documents the change names, the command that runs it again, and the
//! whole in words (`text`).
//!
//! Nothing here decides. Whether a part passes, whether the gate does and how it exits
//! are the library's ([`GateReport::verdict`], [`GateReport::outcome`],
//! [`GateReport::exit`]), copied into the answer. The parts are the
//! library's one list of them ([`for_each_part!`](whyshelf_core::for_each_part)):
//! [`PartsOut`] and its mapper are made from that list, so a part is a field named by
//! its word, and the answer of a part is what its own command answers.

use std::path::Path;

use schemars::JsonSchema;
use serde::Serialize;
use whyshelf_core::app::shelf::{
    BooksCheck, ChangeAsk, ChangeFault, ContrastReport, ErrorClass, FilesAfter, FmtReport,
    GateChange, GateExit, GateReport, GitAfter, PartError, PartView, ShelfError, StaleReport,
};
use whyshelf_core::domain::shelf::change_gate::{
    Named, NamedAnswer, NamedFault, Outcome, Part, PartVerdict, SkipWhy, WITHIN_KEY,
};
use whyshelf_infra::shelf::state::DEFAULT_UNTIL;

use super::next::{GateAfter, GateEnds, GateUntil, gate_words, invocation};
use super::{
    BooksCheckOut, ClassOut, ContrastOut, ErrorOut, FmtOut, ImpactOut, NextRoot, StaleOut,
    books_check, check_notes, check_warnings, contrast, error, fmt, fmt_warnings, impact_within,
    messages_of, stale, stale_warnings, store_warnings,
};
use crate::books::respond::Passing;

/// The answer of `gate`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct GateOut {
    /// Whether the gate passes, does not pass, or could not answer (with the class of
    /// the gravest error of a part that could not answer). The status of the command
    /// follows what this field says.
    pub outcome: OutcomeOut,
    /// Whether `outcome` is `passes`.
    pub passes: bool,
    /// The ends compared; null when no base was given.
    pub change: Option<ChangeOut>,
    /// The documents the change names, and how; or why they cannot be read.
    pub named: NamedOut,
    /// The answer of every part, by its word.
    pub parts: PartsOut,
    /// The command that runs the gate again, or why it cannot be written.
    pub again: AgainOut,
    /// The whole answer in words, in Markdown, for a person (`jq -r .text`): made
    /// from the other fields and the lines the library's rules give for them, so the
    /// same answer is the same text.
    pub text: String,
    /// How the gate exits, which `outcome` writes as words; not printed. The status of
    /// the command is made from it.
    #[serde(skip)]
    pub(super) exit: GateExit,
}

impl Passing for GateOut {
    type Says = GateExit;

    /// `exit`, as the report gives it.
    fn says(&self) -> GateExit {
        self.exit
    }
}

/// Whether the gate passes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum OutcomeOut {
    /// Every part passes, or was not asked.
    Passes,
    /// A part does not pass, and every part answered.
    Fails,
    /// A part could not answer.
    Unanswered {
        /// The class of the gravest error of the parts that could not answer.
        class: ClassOut,
    },
}

/// The ends of the change compared, by `by`, with how they were read (`way`).
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "by", rename_all = "snake_case")]
pub enum ChangeOut {
    /// Through Git.
    Git {
        /// The revision before the change, as given.
        since: String,
        /// The end after the change.
        until: UntilOut,
        /// How the two ends were read, written as the `way` of the answer of `impact`.
        way: String,
    },
    /// Through two directories.
    Files {
        /// The directory before the change.
        before: BeforeOut,
        /// The directory after the change.
        after: AfterOut,
        /// How the two ends were read, written as the `way` of the answer of `impact`.
        way: String,
    },
}

/// The end after a change read through Git, by `is`.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum UntilOut {
    /// A revision: the one given, or, when none was given, the one `gate --help` says
    /// `--until` defaults to.
    Commit {
        /// The revision.
        rev: String,
    },
    /// The index: what is staged.
    Index,
}

/// The directory before a change, by `is`.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum BeforeOut {
    /// A directory whose name is UTF-8 text.
    Text {
        /// The directory, as given.
        path: String,
    },
    /// A directory given, whose name is no UTF-8 text: it is read all the same, and
    /// cannot be written here.
    NotUtf8,
}

/// The directory after a change, by `is`.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum AfterOut {
    /// A directory whose name is UTF-8 text.
    Text {
        /// The directory, as given.
        path: String,
    },
    /// A directory given, whose name is no UTF-8 text: it is read all the same, and
    /// cannot be written here.
    NotUtf8,
    /// No directory was given: the project root is read.
    ProjectRoot,
}

impl From<BeforeOut> for AfterOut {
    fn from(end: BeforeOut) -> Self {
        match end {
            BeforeOut::Text { path } => Self::Text { path },
            BeforeOut::NotUtf8 => Self::NotUtf8,
        }
    }
}

impl AfterOut {
    /// The directory after a change, as asked: [`FilesAfter::ProjectRoot`] when none
    /// was given.
    pub(super) fn of(after: &FilesAfter) -> Self {
        match after {
            FilesAfter::ProjectRoot => Self::ProjectRoot,
            FilesAfter::Dir(dir) => dir_end(dir).into(),
        }
    }
}

/// The name of a directory of a change as UTF-8 text, when it is: the one place whether
/// it is is asked, for the answer ([`dir_end`]) and for the command that runs `gate`
/// again ([`gate_command`]).
fn dir_text(dir: &Path) -> Option<&str> {
    dir.to_str()
}

/// A directory of a change as the answer writes it.
pub(super) fn dir_end(dir: &Path) -> BeforeOut {
    match dir_text(dir) {
        Some(path) => BeforeOut::Text {
            path: path.to_owned(),
        },
        None => BeforeOut::NotUtf8,
    }
}

/// The documents a change names, by `by`.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "by", rename_all = "snake_case")]
pub enum NamedOut {
    /// None is named: the part `within` is not asked.
    None,
    /// Named by `--within`, the trailers not read.
    Flag {
        /// The references, in the order given.
        refs: Vec<String>,
    },
    /// Named by the trailers of the commits of the change.
    Declared {
        /// The key of the trailer, the one `gate --help` names for `--within`.
        key: &'static str,
        /// Each reference, once, with the commits that write it.
        refs: Vec<DeclaredRefOut>,
    },
    /// A trailer writes a word that is no reference.
    Unreadable {
        /// The key of the trailer, the one `gate --help` names for `--within`.
        key: &'static str,
        /// The commit that writes it (its full object name).
        commit: String,
        /// The word.
        word: String,
    },
    /// The trailers could not be read (the error is the part `within`'s).
    Unread {
        /// The key of the trailer, the one `gate --help` names for `--within`.
        key: &'static str,
    },
}

/// A reference a trailer writes, with the commits that write it.
#[derive(Debug, Serialize, JsonSchema)]
pub struct DeclaredRefOut {
    /// The reference.
    #[serde(rename = "ref")]
    pub reference: String,
    /// The commits that write it (each its full object name), in the order read.
    pub commits: Vec<String>,
}

/// The answer of one part, by `verdict`.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "verdict", rename_all = "snake_case")]
pub enum PartOut<A> {
    /// It passes.
    Passes {
        /// What its own command answers.
        answer: A,
    },
    /// It does not pass.
    Fails {
        /// What its own command answers.
        answer: A,
    },
    /// It was not asked.
    Skipped {
        /// Why: `no_base` (no base was given) or `none_named` (no document is named).
        why: SkipOut,
    },
    /// What the change wrote of itself cannot be used: it does not pass.
    FaultOfChange {
        /// What it is.
        fault: ChangeFaultOut,
    },
    /// It could not answer.
    Unanswered {
        /// The class of the error.
        class: ClassOut,
        /// The error, as the command answers it.
        error: ErrorOut,
    },
}

/// Why a part was not asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SkipOut {
    /// No base was given.
    NoBase,
    /// No document is named.
    NoneNamed,
}

impl From<SkipWhy> for SkipOut {
    fn from(why: SkipWhy) -> Self {
        match why {
            SkipWhy::NoBase => Self::NoBase,
            SkipWhy::NoneNamed => Self::NoneNamed,
        }
    }
}

/// What the change wrote of itself that cannot be used, by `kind`.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChangeFaultOut {
    /// A trailer writes a word that is no reference (which, is in `named`).
    Unreadable,
    /// A reference a trailer writes names no document.
    NamesNothing {
        /// The reference.
        #[serde(rename = "ref")]
        reference: String,
        /// The commits that write it (each its full object name).
        commits: Vec<String>,
        /// The error of asking for it.
        error: ErrorOut,
    },
}

/// The command that runs the gate again, by `is`.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum AgainOut {
    /// The command, as it is typed.
    Command {
        /// The command, written from the flags the run was given.
        command: String,
    },
    /// No command can be written, and why.
    CannotWrite(UnwritableOut),
}

/// Why the command that runs the gate again cannot be written, by `why`.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum UnwritableOut {
    /// The run's `--root` is no UTF-8 text.
    Root,
    /// A directory of the change is no UTF-8 text.
    Directory {
        /// Which: `before` or `after`.
        end: EndOut,
    },
}

/// An end of a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EndOut {
    /// The end before.
    Before,
    /// The end after.
    After,
}

/// The answer type of each part, and the mapper of its single command that makes it:
/// what the command line maps a part of the list to. A part the core adds to
/// `for_each_part!` does not build here until it has its two arms.
macro_rules! answer_of {
    (type Check) => {
        BooksCheckOut
    };
    (type Form) => {
        FmtOut
    };
    (type Approvals) => {
        StaleOut
    };
    (type Ledger) => {
        ContrastOut
    };
    (type Within) => {
        ImpactOut
    };
    (out Check, $root:ident) => {
        |r: &BooksCheck| books_check(r, $root)
    };
    (out Form, $root:ident) => {
        |r: &FmtReport| fmt(r, true)
    };
    (out Approvals, $root:ident) => {
        |r: &StaleReport| stale(r, $root)
    };
    (out Ledger, $root:ident) => {
        |r: &ContrastReport| contrast(r, false)
    };
    // A mapper that takes the report alone is named as it is (a closure around it would
    // only forward).
    (out Within, $root:ident) => {
        impact_within
    };
}

/// Declares [`PartsOut`] and [`parts`] from the list of the parts in the core: the
/// field of a part is the word of the list, so the key of its answer is the word, and
/// its type is the answer of its single command.
macro_rules! parts_out {
    ($(($variant:ident, $word:ident)),* $(,)?) => {
        /// The answer of every part of the gate, one field each, named by the part's
        /// word ([`Part::word`]), holding what the part's own command answers, or why
        /// the part has no answer. A part's own command is the one the manual names for
        /// the part, run with the same `--root` and base.
        #[derive(Debug, Serialize, JsonSchema)]
        pub struct PartsOut {
            $(
                #[doc = concat!("The part `", stringify!($word), "`.")]
                pub $word: PartOut<answer_of!(type $variant)>,
            )*
        }

        /// The parts of `report`, each by the mapper of its single command, with the
        /// verdict the report gives it: the answer of a part is read with the
        /// accessor named by its word.
        fn parts(report: &GateReport, root: NextRoot<'_>) -> PartsOut {
            PartsOut {
                $(
                    $word: part_out(
                        report.verdict(Part::$variant),
                        report.$word(),
                        answer_of!(out $variant, root),
                    ),
                )*
            }
        }

        /// Every part not asked, for no base: an answer made from the list alone, for
        /// the test that its keys are the words of the parts.
        #[cfg(test)]
        pub(super) fn parts_not_asked() -> PartsOut {
            PartsOut {
                $(
                    $word: PartOut::Skipped {
                        why: SkipOut::NoBase,
                    },
                )*
            }
        }
    };
}

whyshelf_core::for_each_part!(parts_out);

/// The answer of one part: what its own command answers (`out`), with the verdict
/// the report gives it, or why it has none. Whether it passes is read from `verdict`
/// alone.
pub(super) fn part_out<R, A>(
    verdict: PartVerdict<ErrorClass>,
    answer: PartView<'_, R>,
    out: impl FnOnce(&R) -> A,
) -> PartOut<A> {
    match answer {
        PartView::Answered(report) => {
            if matches!(verdict, PartVerdict::Passes) {
                PartOut::Passes {
                    answer: out(report),
                }
            } else {
                PartOut::Fails {
                    answer: out(report),
                }
            }
        }
        PartView::Skipped(why) => PartOut::Skipped { why: why.into() },
        PartView::Error(PartError::OfChange(fault)) => PartOut::FaultOfChange {
            fault: change_fault_out(fault),
        },
        PartView::Error(PartError::Run(failure)) => PartOut::Unanswered {
            class: failure.class().into(),
            error: error_out(failure),
        },
    }
}

/// An error as a command answers it. The root is only read by the error of an approval
/// that is refused for the documents it has not met ([`ShelfError::Unmet`]), which no
/// part of the gate asks for, so none is carried here.
fn error_out(failure: &ShelfError) -> ErrorOut {
    error(failure, messages_of(failure), NextRoot::Current)
}

/// What the change wrote of itself that cannot be used.
fn change_fault_out(fault: &ChangeFault) -> ChangeFaultOut {
    match fault {
        ChangeFault::Unreadable => ChangeFaultOut::Unreadable,
        ChangeFault::NamesNothing {
            declared,
            error: failure,
        } => ChangeFaultOut::NamesNothing {
            reference: declared.reference.to_string(),
            commits: declared
                .commits
                .iter()
                .map(|commit| commit.as_str().to_owned())
                .collect(),
            error: error_out(failure),
        },
    }
}

/// The outcome in the words of the answer.
fn outcome_out(outcome: Outcome<ErrorClass>) -> OutcomeOut {
    match outcome {
        Outcome::Passes => OutcomeOut::Passes,
        Outcome::Fails => OutcomeOut::Fails,
        Outcome::Unanswered(class) => OutcomeOut::Unanswered {
            class: class.into(),
        },
    }
}

/// The ends compared, with how they were read.
fn change_out(change: &GateChange) -> ChangeOut {
    let way = change.way.as_str().to_owned();
    match &change.ask {
        ChangeAsk::Git { since, until } => ChangeOut::Git {
            since: since.clone(),
            until: match until {
                GitAfter::Commit(rev) => UntilOut::Commit { rev: rev.clone() },
                GitAfter::Default => UntilOut::Commit {
                    rev: DEFAULT_UNTIL.to_owned(),
                },
                GitAfter::Index => UntilOut::Index,
            },
            way,
        },
        ChangeAsk::Files { before, after } => ChangeOut::Files {
            before: dir_end(before),
            after: AfterOut::of(after),
            way,
        },
    }
}

/// What the change names, as the gate read it.
pub(super) fn named_out(named: &NamedAnswer) -> NamedOut {
    match named {
        NamedAnswer::Named(Named::None) => NamedOut::None,
        NamedAnswer::Named(Named::Flag(refs)) => NamedOut::Flag {
            refs: refs.iter().map(ToString::to_string).collect(),
        },
        NamedAnswer::Named(Named::Declared(declared)) => NamedOut::Declared {
            key: WITHIN_KEY,
            refs: declared
                .iter()
                .map(|named| DeclaredRefOut {
                    reference: named.reference.to_string(),
                    commits: named
                        .commits
                        .iter()
                        .map(|commit| commit.as_str().to_owned())
                        .collect(),
                })
                .collect(),
        },
        NamedAnswer::Fault(NamedFault::NotAReference { commit, word }) => NamedOut::Unreadable {
            key: WITHIN_KEY,
            commit: commit.as_str().to_owned(),
            word: word.clone(),
        },
        NamedAnswer::Unread => NamedOut::Unread { key: WITHIN_KEY },
    }
}

/// The references the caller gave with `--within`, one word each, to give again; none
/// when the documents were named otherwise (run again, the trailers are read again).
fn flag_refs(named: &NamedAnswer) -> Vec<String> {
    match named {
        NamedAnswer::Named(Named::Flag(refs)) => refs.iter().map(ToString::to_string).collect(),
        _ => Vec::new(),
    }
}

/// Why the command that runs `gate` again cannot be written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum GateUnwritable {
    /// The run's `--root` is no UTF-8 text.
    Root,
    /// A directory of the change is no UTF-8 text.
    Directory(DirEnd),
}

/// An end of a change that is a directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DirEnd {
    /// The directory before.
    Before,
    /// The directory after.
    After,
}

/// The command that runs `gate` again on the ends `change` asked (none for no base),
/// with the references `within` gave, carrying the `--root` the run had; or why it
/// cannot be written: the root first, then the directory before, then the one after.
/// An end is written only when it was given: an end left out ([`GitAfter::Default`],
/// [`FilesAfter::ProjectRoot`]) is left out again, and one given is written, whatever
/// it is. Its words are written where every command's are ([`gate_words`]).
pub(super) fn gate_command(
    change: Option<&ChangeAsk>,
    within: &[String],
    root: NextRoot<'_>,
) -> Result<String, GateUnwritable> {
    let program = invocation(root).ok_or(GateUnwritable::Root)?;
    let ends = match change {
        None => GateEnds::None,
        Some(ChangeAsk::Git { since, until }) => GateEnds::Git {
            since: since.as_str(),
            until: match until {
                GitAfter::Default => GateUntil::Default,
                GitAfter::Commit(rev) => GateUntil::Commit(rev.as_str()),
                GitAfter::Index => GateUntil::Index,
            },
        },
        Some(ChangeAsk::Files { before, after }) => GateEnds::Files {
            before: dir_text(before).ok_or(GateUnwritable::Directory(DirEnd::Before))?,
            after: match after {
                FilesAfter::ProjectRoot => GateAfter::ProjectRoot,
                FilesAfter::Dir(dir) => {
                    GateAfter::Dir(dir_text(dir).ok_or(GateUnwritable::Directory(DirEnd::After))?)
                }
            },
        },
    };
    let within: Vec<&str> = within.iter().map(String::as_str).collect();
    Ok(gate_words(&program, &ends, &within))
}

/// The answer of `gate`, its `text` left empty: the parent writes the text into it
/// ([`gate`](fn@super::gate)), so this module does not use the one that writes the text,
/// which reads this one's types. `root` is the `--root` the run had, which the command
/// that runs it again and the commands of the part `approvals` carry.
pub(super) fn answer(report: &GateReport, root: NextRoot<'_>) -> GateOut {
    let outcome = outcome_out(report.outcome());
    let change = report.change().map(change_out);
    let asked = report.change().map(|change| &change.ask);
    let again = match gate_command(asked, &flag_refs(report.named()), root) {
        Ok(command) => AgainOut::Command { command },
        Err(GateUnwritable::Root) => AgainOut::CannotWrite(UnwritableOut::Root),
        Err(GateUnwritable::Directory(DirEnd::Before)) => {
            AgainOut::CannotWrite(UnwritableOut::Directory {
                end: EndOut::Before,
            })
        }
        Err(GateUnwritable::Directory(DirEnd::After)) => {
            AgainOut::CannotWrite(UnwritableOut::Directory { end: EndOut::After })
        }
    };
    GateOut {
        passes: outcome == OutcomeOut::Passes,
        outcome,
        change,
        named: named_out(report.named()),
        parts: parts(report, root),
        again,
        text: String::new(),
        exit: report.exit(),
    }
}

/// The lines `gate` writes on stderr beside its answer: first, when the command that
/// runs it again cannot be written for a directory that is no UTF-8 text, the line
/// that says so (one for a root that is no text is the command line's, as for every
/// command that gives commands); then the lines each part that answered writes as its
/// own command does, in the order of the parts, with nothing before them.
pub fn gate_warnings(report: &GateReport, answer: &GateOut) -> Vec<String> {
    let again = match (&answer.again, report.change().map(|change| &change.ask)) {
        (
            AgainOut::CannotWrite(UnwritableOut::Directory { end }),
            Some(ChangeAsk::Files { before, after }),
        ) => {
            let (word, dir) = match end {
                EndOut::Before => ("before", Some(before.as_path())),
                EndOut::After => (
                    "after",
                    match after {
                        FilesAfter::Dir(dir) => Some(dir.as_path()),
                        FilesAfter::ProjectRoot => None,
                    },
                ),
            };
            dir.map(|dir| {
                format!(
                    "warning: the command to run the gate again is not given: the directory {word} the change, {}, is no UTF-8 text, so a command cannot be written with it",
                    dir.display()
                )
            })
        }
        _ => None,
    };
    again
        .into_iter()
        .chain(
            Part::ALL
                .iter()
                .flat_map(|part| part_warnings(report, *part)),
        )
        .collect()
}

/// The lines the command of one part writes on stderr, when the part answered.
fn part_warnings(report: &GateReport, part: Part) -> Vec<String> {
    match part {
        Part::Check => answered(report.check(), |r| {
            check_warnings(r)
                .into_iter()
                .chain(check_notes(r))
                .collect()
        }),
        Part::Form => answered(report.form(), fmt_warnings),
        Part::Approvals => answered(report.approvals(), stale_warnings),
        Part::Ledger => answered(report.ledger(), |r| store_warnings(&r.notice)),
        Part::Within => answered(report.within(), |r| store_warnings(&r.impact.notice)),
    }
}

/// The lines of a part's report, when it answered; none otherwise.
fn answered<R>(view: PartView<'_, R>, lines: impl FnOnce(&R) -> Vec<String>) -> Vec<String> {
    match view {
        PartView::Answered(report) => lines(report),
        PartView::Skipped(_) | PartView::Error(_) => Vec::new(),
    }
}
