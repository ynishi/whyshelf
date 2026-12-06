//! The gate on a change, as a use case: each part answered by the use case of its
//! own command, held in one report, and read by the domain's rules
//! ([`change_gate`](crate::domain::shelf::change_gate)).
//!
//! Two entries, told apart by whether the caller names a base:
//!
//! - [`gate_tree`](ShelfApp::gate_tree): no base. The three parts of the work tree
//!   (`check`, `form`, `approvals`) are answered; the ledger and the documents named
//!   are not asked, and no declaration is read.
//! - [`gate_change`](ShelfApp::gate_change): a base, and the ends the caller named
//!   ([`ChangeAsk`]). The same three parts of the work tree, then, on the change, the
//!   ledger (always asked under a base) and the documents named (asked when something
//!   is named).
//!
//! Whether there is a base, and what depends on it, is one sum in the report (no base,
//! or a base with its ends, its ledger and its part `within`), so a part that reads the
//! change is there exactly when the change is. Under a base, what the change is meant
//! for and the part `within` are written together, by one function, so each tie
//! between them is one arm: the declarations could not be read and `within` is that
//! error; they cannot be read as references and `within` is a fault of the change;
//! nothing is named and `within` is not asked; something is named and `within` is
//! asked about it. The fields of the report are private: it is read through
//! [`GateReport::named`], [`GateReport::change`] and the accessor of each part, named
//! by the part's word.
//!
//! Each part's verdict is read from the owner of its own command's answer
//! ([`GateReport::verdict`]), and the verdicts are folded by the domain ([`fold`]).

use crate::domain::shelf::build::DropAsk;
use crate::domain::shelf::change_gate::{
    Declarations, DeclaredRef, FlagRefs, Named, NamedAnswer, NamedFault, Outcome, Part,
    PartVerdict, SkipWhy, WITHIN_KEY, fold, within_refs,
};
use crate::domain::shelf::within::Within;

use super::ShelfApp;
use super::error::{ErrorClass, ShelfError};
use super::fmt::FmtReport;
use super::ports::{ChangeDeclarations, ShelfChange, ShelfCommits, ShelfPort, ShelfSharing, port};
use super::report::{BooksCheck, ContrastReport, ImpactReport, StaleReport};
use super::state::{ChangeAsk, ReadWay};

/// The ends of a change the caller named, and how the run read them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateChange {
    /// How the ends were read, as the port of the change names it.
    pub way: ReadWay,
    /// The ends, as the caller named them.
    pub ask: ChangeAsk,
}

/// Why a part has no answer of its owner: a fault of the change, or a run that could
/// not answer.
#[derive(Debug)]
pub enum PartError {
    /// The change is at fault: what it wrote of the documents it is meant for.
    OfChange(ChangeFault),
    /// The part could not answer: the error of its use case.
    Run(ShelfError),
}

/// A fault of the change itself.
// `NamesNothing` holds the error of the use case inline (the enum is as large as
// that), and a gate makes one: boxing it would add an allocation and a deref and save
// nothing.
#[allow(clippy::large_enum_variant)]
#[derive(Debug)]
pub enum ChangeFault {
    /// A word the commits declare is no reference: what it is, and the commit, are in
    /// [`GateReport::named`] ([`NamedAnswer::Fault`]), the one place the fault is held.
    Unreadable,
    /// A reference the commits declare names no document.
    NamesNothing {
        /// The reference, and the commits that declare it.
        declared: DeclaredRef,
        /// What the use case said of it.
        error: ShelfError,
    },
}

/// How the gate exits: what [`GateReport::outcome`] comes to, and nothing else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateExit {
    /// Every part passes or was not asked.
    Passes,
    /// A part fails, or the change is at fault.
    Fails,
    /// A part could not answer, of this class (the heaviest).
    Run(ErrorClass),
}

/// The answer of a part that was asked: the report of its own owner, or why it
/// could not answer.
// `Error` holds the error of the use case inline (the enum is at least as large as
// that), and a gate makes one per part: boxing it would add an allocation and a deref
// and save nothing.
#[allow(clippy::large_enum_variant)]
#[derive(Debug)]
enum Asked<R> {
    /// The part answered: its owner's report, read for passes or fails by
    /// [`GateReport::verdict`].
    Answered(R),
    /// The part could not answer, or the change is at fault.
    Error(PartError),
}

/// The part `within` under a base: not asked, for no document is named, or asked.
// `Asked` holds the answer of `impact` inline (the enum is as large as that), and a
// gate makes one: boxing it would add an allocation and a deref and save nothing.
#[allow(clippy::large_enum_variant)]
#[derive(Debug)]
enum WithinAsked {
    /// No document is named (`SkipWhy::NoneNamed`).
    NoneNamed,
    /// The documents named were asked about.
    Asked(Asked<ImpactReport>),
}

/// What there is when the change has a base: its ends, and the two parts that
/// read them.
#[derive(Debug)]
struct ChangeParts {
    /// The ends the caller named, and how they were read.
    change: GateChange,
    /// The part `ledger`: always asked under a base.
    ledger: Asked<ContrastReport>,
    /// The part `within`: written only by `named_within`, with the named answer.
    within: WithinAsked,
}

/// Whether the gate had a base, and what depends on it: one sum, so a part
/// that reads the change is there exactly when the change is.
// `Base` holds the parts of the change inline (the enum is as large as them), and a
// gate makes one: boxing them would add an allocation and a deref and save nothing.
#[allow(clippy::large_enum_variant)]
#[derive(Debug)]
enum OverChange {
    /// No base: the ledger and the documents named are not asked
    /// (`SkipWhy::NoBase`).
    NoBase,
    /// A base, the ends, and the parts that read them.
    Base(ChangeParts),
}

/// The three parts of the work tree, the same for both entries; each field is named
/// by the part's word.
#[derive(Debug)]
struct TreeParts {
    check: Asked<BooksCheck>,
    form: Asked<FmtReport>,
    approvals: Asked<StaleReport>,
}

/// The answer of one part as a reader sees it, borrowed from a [`GateReport`].
#[derive(Debug, Clone, Copy)]
pub enum PartView<'a, R> {
    /// The part answered with its owner's report.
    Answered(&'a R),
    /// The part was not asked, and why.
    Skipped(SkipWhy),
    /// The part could not answer, or the change is at fault.
    Error(&'a PartError),
}

/// The gate on a change: the three parts of the work tree, what the change
/// named, and what depends on the base.
#[derive(Debug)]
pub struct GateReport {
    /// What the change is meant for, as the gate read it: written with
    /// `within` by `named_within` under a base.
    named: NamedAnswer,
    /// The base, and the parts that read the change.
    over_change: OverChange,
    check: Asked<BooksCheck>,
    form: Asked<FmtReport>,
    approvals: Asked<StaleReport>,
}

impl<R> Asked<R> {
    /// The answer as a reader sees it.
    fn view(&self) -> PartView<'_, R> {
        match self {
            Self::Answered(report) => PartView::Answered(report),
            Self::Error(error) => PartView::Error(error),
        }
    }
}

impl GateReport {
    /// The part `check`: what `check` answered.
    pub fn check(&self) -> PartView<'_, BooksCheck> {
        self.check.view()
    }

    /// The part `form`: what `fmt --check` answered.
    pub fn form(&self) -> PartView<'_, FmtReport> {
        self.form.view()
    }

    /// The part `approvals`: what `stale` answered.
    pub fn approvals(&self) -> PartView<'_, StaleReport> {
        self.approvals.view()
    }

    /// The part `ledger`: skipped for no base, or what it answered.
    pub fn ledger(&self) -> PartView<'_, ContrastReport> {
        match &self.over_change {
            OverChange::NoBase => PartView::Skipped(SkipWhy::NoBase),
            OverChange::Base(parts) => parts.ledger.view(),
        }
    }

    /// The part `within`: skipped for no base or for no document named, or what it
    /// answered.
    pub fn within(&self) -> PartView<'_, ImpactReport> {
        match &self.over_change {
            OverChange::NoBase => PartView::Skipped(SkipWhy::NoBase),
            OverChange::Base(parts) => match &parts.within {
                WithinAsked::NoneNamed => PartView::Skipped(SkipWhy::NoneNamed),
                WithinAsked::Asked(asked) => asked.view(),
            },
        }
    }

    /// The ends the caller named, when there is a base.
    pub fn change(&self) -> Option<&GateChange> {
        match &self.over_change {
            OverChange::NoBase => None,
            OverChange::Base(parts) => Some(&parts.change),
        }
    }

    /// What the change is meant for, as the gate read it.
    pub fn named(&self) -> &NamedAnswer {
        &self.named
    }

    /// The verdict of `part`, read from the owner of its own command's answer: the
    /// check is clean ([`BooksCheck::is_clean`]), every file is in the form
    /// ([`FmtReport::all_in_form`]), the gate of `stale` passes
    /// ([`Gate::passes`](super::Gate::passes)), the gate of `contrast` passes (the
    /// ledger is kept whole and what the change wrote was committed by those the base's
    /// map lets write it,
    /// [`ContrastGate::passes`](crate::domain::shelf::contrast::ContrastGate::passes)), and the change
    /// stays inside the documents named ([`Within::passes`]). A part not asked is
    /// skipped, a part that could not answer is unanswered with its class, and a fault
    /// of the change is that.
    pub fn verdict(&self, part: Part) -> PartVerdict<ErrorClass> {
        match part {
            Part::Check => verdict_of(self.check(), BooksCheck::is_clean),
            Part::Form => verdict_of(self.form(), FmtReport::all_in_form),
            Part::Approvals => verdict_of(self.approvals(), |report| report.gate().passes()),
            Part::Ledger => verdict_of(self.ledger(), |report| report.gate.passes()),
            Part::Within => verdict_of(self.within(), |report| {
                report.within.as_ref().is_some_and(Within::passes)
            }),
        }
    }

    /// Whether the gate passes, fails or could not answer: the verdict of every part,
    /// in the order of [`Part::ALL`], folded by the domain.
    pub fn outcome(&self) -> Outcome<ErrorClass> {
        fold(Part::ALL.iter().map(|part| self.verdict(*part)))
    }

    /// How the gate exits: [`outcome`](Self::outcome), and nothing else.
    pub fn exit(&self) -> GateExit {
        match self.outcome() {
            Outcome::Passes => GateExit::Passes,
            Outcome::Fails => GateExit::Fails,
            Outcome::Unanswered(class) => GateExit::Run(class),
        }
    }
}

/// The verdict of one part's view: passes or fails as its owner says, skipped,
/// unanswered with the class of its error, or a fault of the change.
fn verdict_of<R>(
    view: PartView<'_, R>,
    passes: impl FnOnce(&R) -> bool,
) -> PartVerdict<ErrorClass> {
    match view {
        PartView::Answered(report) => {
            if passes(report) {
                PartVerdict::Passes
            } else {
                PartVerdict::Fails
            }
        }
        PartView::Skipped(why) => PartVerdict::Skipped(why),
        PartView::Error(PartError::Run(error)) => PartVerdict::Unanswered(error.class()),
        PartView::Error(PartError::OfChange(_)) => PartVerdict::FaultOfChange,
    }
}

impl<P: ShelfSharing + ShelfCommits> ShelfApp<P> {
    /// The gate with no base: the three parts of the work tree; the ledger and
    /// the documents named are not asked (no base). The declarations are not read.
    pub async fn gate_tree(&self, flag: Option<FlagRefs>) -> GateReport {
        let tree = self.tree_parts().await;
        let named = match flag {
            Some(flag) => NamedAnswer::Named(flag_named(flag)),
            None => match Named::of_declarations(Declarations::NoHistory) {
                Ok(named) => NamedAnswer::Named(named),
                Err(fault) => NamedAnswer::Fault(fault),
            },
        };
        assemble(tree, named, OverChange::NoBase)
    }

    /// The gate on the change `change` reads between the ends `ask` names.
    pub async fn gate_change<C: ShelfChange + ShelfCommits>(
        &self,
        change: &ShelfApp<C>,
        ask: ChangeAsk,
        flag: Option<FlagRefs>,
    ) -> GateReport {
        let tree = self.tree_parts().await;
        let gate_change = GateChange {
            way: change.ports.way(),
            ask,
        };
        let (named, within) = named_within(change, flag).await;
        let ledger = change
            .contrast()
            .await
            .map_or_else(|error| Asked::Error(PartError::Run(error)), Asked::Answered);
        assemble(
            tree,
            named,
            OverChange::Base(ChangeParts {
                change: gate_change,
                ledger,
                within,
            }),
        )
    }

    /// The three parts of the work tree, the same for both entries.
    async fn tree_parts(&self) -> TreeParts {
        TreeParts {
            check: self
                .books_check()
                .await
                .map_or_else(|error| Asked::Error(PartError::Run(error)), Asked::Answered),
            form: self
                .fmt_check(&DropAsk::default())
                .await
                .map_or_else(|error| Asked::Error(PartError::Run(error)), Asked::Answered),
            approvals: self
                .stale()
                .await
                .map_or_else(|error| Asked::Error(PartError::Run(error)), Asked::Answered),
        }
    }
}

/// The references the caller gave, as what is named: the one place a
/// [`FlagRefs`] becomes [`Named::Flag`].
fn flag_named(flag: FlagRefs) -> Named {
    Named::Flag(flag.into_refs())
}

/// What the change named, and the part `within` that follows from it: under a
/// base, the only writer of both, so each tie between them is one arm.
async fn named_within<C: ShelfChange>(
    change: &ShelfApp<C>,
    flag: Option<FlagRefs>,
) -> (NamedAnswer, WithinAsked) {
    // The flag first; the declarations are read only when there is none.
    let read: Result<Result<Named, NamedFault>, ShelfError> = match flag {
        Some(flag) => Ok(Ok(flag_named(flag))),
        None => change
            .ports
            .declarations()
            .declarations(WITHIN_KEY)
            .await
            .map(Named::of_declarations)
            .map_err(port(ShelfPort::Declarations)),
    };
    match read {
        // Unread ⇔ within could not answer: the port's error is within's.
        Err(error) => (
            NamedAnswer::Unread,
            WithinAsked::Asked(Asked::Error(PartError::Run(error))),
        ),
        // A fault of what is named ⇔ within is that fault of the change.
        Ok(Err(fault)) => (
            NamedAnswer::Fault(fault),
            WithinAsked::Asked(Asked::Error(PartError::OfChange(ChangeFault::Unreadable))),
        ),
        Ok(Ok(named)) => match within_refs(&named) {
            // Nothing named ⇔ within is not asked.
            None => (NamedAnswer::Named(named), WithinAsked::NoneNamed),
            // Documents named ⇔ within is asked about them.
            Some(refs) => {
                let answer = match change.impact_within(&refs).await {
                    Ok(report) => Asked::Answered(report),
                    Err(error) => Asked::Error(within_error(&named, error)),
                };
                (NamedAnswer::Named(named), WithinAsked::Asked(answer))
            }
        },
    }
}

/// The error of `within` as a part's: a reference the commits declare that names no
/// document is a fault of the change, with the commits that declare it; every other
/// error (a reference the caller gave among them) is the run's.
fn within_error(named: &Named, error: ShelfError) -> PartError {
    let declared = error
        .reference()
        .and_then(|reference| named.declared(reference))
        .cloned();
    match declared {
        Some(declared) => PartError::OfChange(ChangeFault::NamesNothing { declared, error }),
        None => PartError::Run(error),
    }
}

/// The report from its parts: the one place a `GateReport` is put together.
fn assemble(tree: TreeParts, named: NamedAnswer, over_change: OverChange) -> GateReport {
    GateReport {
        named,
        over_change,
        check: tree.check,
        form: tree.form,
        approvals: tree.approvals,
    }
}
