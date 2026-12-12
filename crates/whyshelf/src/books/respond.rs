//! The one way an answer is printed: through the sealed declaration of the command
//! that gives it, so the dispatch prints only a type its command declares.

use std::io::Write;

use serde::Serialize;

use super::Exit;
use super::args::Answers;
use super::output::{self, ErrorOut};

/// Print the answer `A` gives.
pub(super) fn own<A: Answers>(answer: &A::Own) -> Exit {
    print(answer)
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
