//! The manual's table of the exit statuses, written from the places they are made
//! ([`exit_of`](super::exit_of), [`Verdict::exit`], [`answered`] and
//! [`Unwritten::EXIT`]) and from the word of each class ([`ClassOut`]), for the test of
//! the lists of the docs (`args/command_lists.rs`), which holds the manual to it.
//!
//! Each of [`Exit`], [`ErrorClass`] and [`Verdict`] is listed through a match on every
//! variant, so a variant added does not build until the table says where it goes.

use whyshelf_core::app::shelf::ErrorClass;

use super::Exit;
use super::output::ClassOut;
use super::respond::{Unwritten, Verdict, answered};

/// The table between the markers `whyshelf:exit-statuses` of the manual, as lines of a
/// doc comment: one row for each status, with the answers that end with it and the
/// classes of the errors that end with it.
pub(crate) fn manual_table() -> String {
    // Each answer that is no error, with the status it ends with.
    let mut answers: Vec<(Exit, String)> = vec![(
        answered(Ok(())),
        "an answer that cannot fail what it was asked, written".to_owned(),
    )];
    answers.extend(
        every(verdict_after)
            .into_iter()
            .map(|verdict| (verdict.exit(), said_of(verdict))),
    );
    answers.push((
        Unwritten::EXIT,
        "an answer that is no error and cannot be written to standard output".to_owned(),
    ));
    let rows: Vec<String> = every(exit_after)
        .into_iter()
        .map(|exit| {
            let ending: Vec<&str> = answers
                .iter()
                .filter(|(its, _)| *its as u8 == exit as u8)
                .map(|(_, said)| said.as_str())
                .collect();
            let classes: Vec<String> = every(class_after)
                .into_iter()
                .filter(|class| super::exit_of(*class) as u8 == exit as u8)
                .map(|class| format!("`{}`", word(class)))
                .collect();
            format!(
                "//! | {} | {} | {} |",
                exit as u8,
                or_none(&ending.join("; ")),
                or_none(&classes.join(", ")),
            )
        })
        .collect();
    format!(
        "\n//! | status | the answers that end with it | the errors that end with it, by their class |\n//! |---|---|---|\n{}\n",
        rows.join("\n")
    )
}

/// What the table says of an answer of this verdict.
fn said_of(verdict: Verdict) -> String {
    match verdict {
        Verdict::Passes => "an answer that passes what it was asked".to_owned(),
        Verdict::Fails => "an answer that does not pass what it was asked".to_owned(),
        Verdict::Unanswered(class) => format!(
            "an answer of `gate` in which a part could not answer, with an error of the class `{}`",
            word(class)
        ),
    }
}

/// The word an answer carries under `error` for a class.
fn word(class: ErrorClass) -> String {
    let Ok(serde_json::Value::String(word)) = serde_json::to_value(ClassOut::from(class)) else {
        panic!("a class is written as a text")
    };
    word
}

/// `none` for an empty cell.
fn or_none(cell: &str) -> &str {
    if cell.is_empty() { "none" } else { cell }
}

/// Every value, in order, from the first (`after(None)`) to the last.
fn every<T: Copy>(after: fn(Option<T>) -> Option<T>) -> Vec<T> {
    std::iter::successors(after(None), |value| after(Some(*value))).collect()
}

/// The status after `exit`, in the order of their numbers.
fn exit_after(exit: Option<Exit>) -> Option<Exit> {
    match exit {
        None => Some(Exit::Ok),
        Some(Exit::Ok) => Some(Exit::Stopped),
        Some(Exit::Stopped) => Some(Exit::Request),
        Some(Exit::Request) => Some(Exit::Failed),
        Some(Exit::Failed) => None,
    }
}

/// The class after `class`, in the order of their declaration.
fn class_after(class: Option<ErrorClass>) -> Option<ErrorClass> {
    match class {
        None => Some(ErrorClass::Request),
        Some(ErrorClass::Request) => Some(ErrorClass::Refused),
        Some(ErrorClass::Refused) => Some(ErrorClass::Failed),
        Some(ErrorClass::Failed) => None,
    }
}

/// The verdict after `verdict`, in the order of their declaration, one that could not
/// answer for each class.
fn verdict_after(verdict: Option<Verdict>) -> Option<Verdict> {
    match verdict {
        None => Some(Verdict::Passes),
        Some(Verdict::Passes) => Some(Verdict::Fails),
        Some(Verdict::Fails) => class_after(None).map(Verdict::Unanswered),
        Some(Verdict::Unanswered(class)) => class_after(Some(class)).map(Verdict::Unanswered),
    }
}
