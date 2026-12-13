//! What a command's arguments ask, decided once from what the parser read, into a named
//! value with one variant per kind of request, beside the relations the decision relies
//! on.
//!
//! Two things say what a command may be asked, each in one place:
//!
//! | what | held by | said in |
//! |---|---|---|
//! | which arguments may be given together, or must be (the relations of [`relations`](super::relations), the groups) | the parser | the rows of `relations!` and the groups, beside the fields |
//! | which kind of request the arguments that were given make | [`Decide::decide`] | the named value it returns: one variant per kind |
//!
//! The dispatch and the tests that read the parse see the named value
//! ([`Decided`]) and never the raw fields, so a kind of request is told by one match, and
//! no reader asks again which arguments were given. An arm the parser never reaches (an
//! argument that a relation or a group has already refused) is not decided again: it
//! returns [`held_by_parser`], which names the relation the parser holds, and the test
//! of the relations proves that relation. A refusal the parser cannot make (one that
//! depends on the values given) is a real one, made by `decide` as a clap error.
//!
//! ```text
//!   argv ──► clap (relations, groups) ──► T (the raw fields) ──► T::decide ──► T::Ask
//!                 refuses what it holds                              │
//!                                                       refuses what depends on the values
//! ```
//!
//! The tests of the decisions are in `books/ask_tests.rs`, and in the files of one
//! command each (`books/*_ask_tests.rs`).

use std::fmt;

use clap::error::ErrorKind;
use clap::{ArgMatches, Args, Command, FromArgMatches, Id};

use super::relations::{Related, WithRelations};

/// What a command's arguments ask, decided once from what the parser read: the one
/// entry that turns an `Args` type into its named value.
pub(crate) trait Decide: Args + FromArgMatches {
    /// The named value: one variant per kind of request.
    type Ask;

    /// The value, or a refusal the parser cannot make. An arm the parser never
    /// reaches returns [`held_by_parser`], naming the relation it relies on.
    fn decide(self) -> Result<Self::Ask, clap::Error>;
}

/// An `Args` type read and decided: adding it to a command adds `T`'s arguments, and
/// reading it gives `T::Ask`, so no reader of the parse sees `T`'s raw fields.
///
/// A decided value has no raw fields to update one by one, so updating it reads the
/// whole value again; a reader does not expect a partial update.
pub(crate) struct Decided<T: Decide>(pub T::Ask);

impl<T: Decide> fmt::Debug for Decided<T>
where
    T::Ask: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Decided").field(&self.0).finish()
    }
}

impl<T: Decide> Args for Decided<T> {
    fn group_id() -> Option<Id> {
        T::group_id()
    }

    fn augment_args(command: Command) -> Command {
        T::augment_args(command)
    }

    fn augment_args_for_update(command: Command) -> Command {
        T::augment_args_for_update(command)
    }
}

impl<T: Decide> FromArgMatches for Decided<T> {
    fn from_arg_matches(matches: &ArgMatches) -> Result<Self, clap::Error> {
        T::from_arg_matches(matches)?.decide().map(Self)
    }

    fn from_arg_matches_mut(matches: &mut ArgMatches) -> Result<Self, clap::Error> {
        T::from_arg_matches_mut(matches)?.decide().map(Self)
    }

    fn update_from_arg_matches(&mut self, matches: &ArgMatches) -> Result<(), clap::Error> {
        *self = Self::from_arg_matches(matches)?;
        Ok(())
    }

    fn update_from_arg_matches_mut(&mut self, matches: &mut ArgMatches) -> Result<(), clap::Error> {
        *self = Self::from_arg_matches_mut(matches)?;
        Ok(())
    }
}

/// A type with relations decides as the type itself does: the relations are the
/// parser's, the decision is the type's.
impl<T: Decide + Related> Decide for WithRelations<T> {
    type Ask = T::Ask;

    fn decide(self) -> Result<Self::Ask, clap::Error> {
        self.0.decide()
    }
}

/// The refusal of an arm the parser never reaches: `relation` (a group id, or a row
/// `arg => needs other`, written as the `relations!` row is) refuses those arguments
/// first, which the test of the relations proves. An error and no panic, so a change
/// of the parser that lets the arm through is answered as a wrong request.
pub(crate) fn held_by_parser(relation: &'static str) -> clap::Error {
    clap::Error::raw(
        ErrorKind::ValueValidation,
        format!("the arguments are not a request: the parser holds `{relation}`"),
    )
}
