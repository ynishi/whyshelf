//! The shapes in which each command declares its answers, where it is defined: a
//! leaf that reads nothing of the crate. `books::args` writes the declarations,
//! seals the trait that ties a command to its types and walks the declarations;
//! `books::respond` prints through that trait; `books::output` makes the answer of
//! `schema` from what the walk gives.

use std::fmt;

use clap::Command;
use schemars::Schema;

/// The answers of one command (a variant of the enum of a group, or of the verbs of a
/// command): `commands!` makes one for each variant, in the repetition that makes the
/// variant. `O` is what the command answers: [`Own`] for a command of a group,
/// [`VerbOwn`] for a verb.
pub(crate) struct CommandAnswers<O = Own> {
    /// The answer it gives.
    pub(crate) own: O,
    /// The answer flags of it ask for instead, if any.
    pub(crate) flag: Option<FlagAnswer>,
}

/// The answers of one verb of a command.
pub(crate) type VerbAnswers = CommandAnswers<VerbOwn>;

/// The answer a command of a group gives, as its declaration says.
pub(crate) enum Own {
    /// Its own type, under its own path.
    Keyed(fn() -> Schema),
    /// A command with verbs: the answer its `Parent` verbs give under its path, the
    /// function that adds its verbs (clap's), and its verbs' answers.
    Verbs {
        /// The answer its `Parent` verbs give, under its path.
        parent: fn() -> Schema,
        /// The function that adds its verbs to a command (clap's, derived from the
        /// enum of its verbs).
        add: fn(Command) -> Command,
        /// The answers of its verbs, in the order the function adds them.
        verbs: &'static [VerbAnswers],
    },
    /// `schema`: its answer is the schemas themselves, with no key of its own (the one
    /// command the declarations say so of).
    Schemas,
}

/// The answer a verb of a command gives, as its declaration says: only a verb, which
/// has a command, can answer as its command does.
pub(crate) enum VerbOwn {
    /// Its own type, under its own path.
    Keyed(fn() -> Schema),
    /// It answers as its command does, under its command's key.
    Parent,
}

/// The answer flags of a command ask for: their ids (clap's), one key each under the
/// flag's long, one type for all, and what the command then reads.
pub(crate) struct FlagAnswer {
    /// The ids of the flags (clap's: the names of their fields).
    pub(crate) ids: &'static [&'static str],
    /// The answer any of them asks for.
    pub(crate) schema: fn() -> Schema,
    /// What the command reads when one of them is given, if it reads anything.
    pub(crate) input: Option<fn() -> Schema>,
}

/// One declared answer: its key, its schema, and the paths of the commands that give it.
pub(crate) struct DeclaredAnswer {
    /// The key `schema` puts it under.
    pub(crate) key: String,
    /// Its schema, with no version.
    pub(crate) schema: Schema,
    /// The path of each command that gives it (the names of its commands, one after
    /// another); none for the answer every command gives when it fails.
    pub(crate) given_by: Vec<Vec<String>>,
}

/// Every declared answer, and what a command that reads input reads.
pub(crate) struct DeclaredAnswers {
    /// The answers, each under its own key.
    pub(crate) outputs: Vec<DeclaredAnswer>,
    /// What a command reads, under the key of the answer of the flag that asks for it.
    pub(crate) inputs: Vec<(String, Schema)>,
}

/// The key of the answer every command gives when it fails.
pub(crate) const ERROR_KEY: &str = "error";

/// A flag a declaration names that the definition does not hold as an argument with a
/// long under its command, so the answer the flag asks for has no key.
#[derive(Debug)]
pub struct FlagWithoutLong {
    /// The path of the command, its names joined by a space.
    pub(crate) command: String,
    /// The id of the flag, as the declaration names it.
    pub(crate) id: &'static str,
}

impl fmt::Display for FlagWithoutLong {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "the answers cannot be listed: `{}` declares an answer for the flag `{}`, which \
             the command line holds as no argument with a long",
            self.command, self.id
        )
    }
}

impl std::error::Error for FlagWithoutLong {}
