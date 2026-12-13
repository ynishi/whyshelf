//! The manual's list of the command line's own refusals and failures, written from
//! their declaration in `own_error.rs` (its `CASES`), for the test of the lists of the
//! docs (`args/command_lists.rs`), which holds the manual to it.

use super::output::ClassOut;
use super::own_error::CASES;

/// The list between the markers `whyshelf:own-errors` of the manual, as lines of a doc
/// comment: each case by its name, with the word its answer carries under `error` and
/// when it happens, in the order of the declaration.
pub(crate) fn manual_list() -> String {
    let lines: Vec<String> = CASES
        .iter()
        .map(|(name, class, when)| {
            let Ok(serde_json::Value::String(word)) = serde_json::to_value(ClassOut::from(*class))
            else {
                panic!("a class is written as a text")
            };
            format!("//! - `{name}` (`{word}`): {when}")
        })
        .collect();
    format!("\n{}\n", lines.join("\n"))
}
