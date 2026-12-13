//! The one way an answer is printed: through the sealed declaration of the command
//! that gives it, so the dispatch prints only a type its command declares; and the one
//! place the status of an answer that can fail what it was asked is made, from what the
//! answer says of it ([`Passing`], [`gated`]).

use std::borrow::Borrow;
use std::io::Write;

use serde::Serialize;
use whyshelf_core::app::shelf::{ErrorClass, GateExit};

use super::Exit;
use super::args::Answers;
use super::output::{self, ErrorOut};

/// Whether an answer passes what it was asked, as the answer says it ([`Passing`]):
/// what the status of a command whose answer can fail is made from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Verdict {
    /// It passes.
    Passes,
    /// It does not pass.
    Fails,
    /// A part of `gate` could not answer, of this class: made from a [`GateExit`] alone.
    Unanswered(ErrorClass),
}

impl Verdict {
    /// The status of the verdict: the one place it is given (a class through
    /// [`exit_of`](super::exit_of)).
    pub(super) fn exit(self) -> Exit {
        match self {
            Self::Passes => Exit::Ok,
            Self::Fails => Exit::Stopped,
            Self::Unanswered(class) => super::exit_of(class),
        }
    }
}

impl From<bool> for Verdict {
    /// `true` passes, `false` does not.
    fn from(passes: bool) -> Self {
        if passes { Self::Passes } else { Self::Fails }
    }
}

impl From<GateExit> for Verdict {
    /// How `gate` exits, as a verdict: the one mapping.
    fn from(exit: GateExit) -> Self {
        match exit {
            GateExit::Passes => Self::Passes,
            GateExit::Fails => Self::Fails,
            GateExit::Run(class) => Self::Unanswered(class),
        }
    }
}

/// What an answer may say of whether it passes ([`Passing::Says`]): a boolean, or how
/// `gate` exits, and nothing else, so that only `gate` says a part could not answer
/// ([`Verdict::Unanswered`]). It is implemented here for those two and nowhere else in
/// `books`.
pub(super) trait Said: Into<Verdict> {}

impl Said for bool {}

impl Said for GateExit {}

/// An answer that can fail what it was asked, and says whether it does in one of its
/// fields ([`says`](Passing::says)): a boolean, or for `gate` how it exits.
pub(super) trait Passing {
    /// What the answer says: a boolean, or for `gate` a [`GateExit`] ([`Said`]).
    type Says: Said;

    /// What the one field of the answer that tells it says.
    fn says(&self) -> Self::Says;
}

/// Print the answer `A` gives.
pub(super) fn own<A: Answers>(answer: &A::Own) -> Exit {
    print(answer)
}

/// Print the answer `A` gives, and give the status of what it says ([`Passing`]), or
/// the status of an answer that cannot be written. What is printed is the answer as
/// `A` declares it ([`Borrow`]): the answer itself, or one that holds it beside what
/// it says (for `impact --within`, its gate).
#[must_use]
pub(super) fn gated<A: Answers>(answer: &(impl Passing + Borrow<A::Own>)) -> Exit {
    match print::<A::Own>(answer.borrow()) {
        Exit::Ok => {
            let verdict: Verdict = answer.says().into();
            verdict.exit()
        }
        failed => failed,
    }
}

/// Print the answer a flag of `A` asks for.
pub(super) fn flagged<A: Answers>(answer: &A::Flag) -> Exit {
    print(answer)
}

/// Print the answer every command gives when it fails (under `ERROR_KEY`), and give
/// the status of its class, whether or not it could be written.
#[must_use]
pub(super) fn error(answer: &ErrorOut) -> Exit {
    print(answer);
    super::exit_of(answer.class)
}

/// Print an answer as one JSON document on stdout.
fn print<T: Serialize>(value: &T) -> Exit {
    let mut out = std::io::stdout().lock();
    let written = serde_json::to_value(value)
        .map(output::versioned)
        .and_then(|answer| serde_json::to_writer_pretty(&mut out, &answer))
        .map_err(std::io::Error::from)
        .and_then(|()| writeln!(out));
    match written {
        Ok(()) => Exit::Ok,
        Err(error) => {
            eprintln!("error: cannot write the answer: {error}");
            Exit::Failed
        }
    }
}
