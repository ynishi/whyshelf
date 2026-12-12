//! The macros a project vouches for in a space: words of the declaration that the
//! adapter of the space reads, and that reach it as an input of every ask that reads a
//! name (the ask `SpaceVouch` of the contract in the application, and the readings,
//! listings and earlier readings it is given them for).
//!
//! The domain carries the words and never reads them: what a word is stays the
//! grammar of the space, as a [`Selection`](super::Selection) does. A word is the
//! project's word, not a fact any program checked: a space that reads such words takes
//! what the project vouches for as told.
//!
//! | value | what it is | who makes it |
//! |---|---|---|
//! | [`Vouched`] | the words of one space, as written, in their order | the declaration (`[space.<space>] vouch = [..]`), through the schema |
//! | [`VouchedSpaces`] | the words of each space; a space with none has the empty [`Vouched`] | [`Schema::vouched`](super::super::schema::Schema::vouched), the one place they come from |
//! | [`NotAVouch`] | why a word is none of the space's grammar: its place in the list and why | the adapter, with no I/O |
//! | [`VouchCheck`] | what a space's adapter says of the words: read, one is not a word (why), or the space reads none | the adapter, with no I/O |
//!
//! ```text
//!   declaration ──Schema::declared (each space's VouchCheck)──► Schema::vouched ──► VouchedSpaces
//!                                                                                      │ of(space)
//!   resolve / current / list / resolve_earlier ◄──── &Vouched of the space asked ◄─────┘
//! ```

use std::collections::BTreeMap;

use thiserror::Error;

use crate::domain::nonempty::NonBlank;

use super::Space;

/// The words a project vouches for in one space, as the declaration writes them, in
/// their order.
///
/// Opaque: the domain keeps the texts as written (an empty text too) and never reads
/// them. Whether a text is a word, and what it vouches for, is the grammar of the
/// space, read by its adapter ([`VouchCheck`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Vouched(Vec<String>);

/// The words of a space with none.
static NONE: Vouched = Vouched(Vec::new());

impl Vouched {
    /// The words `words`, as written, in their order.
    pub fn new(words: Vec<String>) -> Self {
        Self(words)
    }

    /// No word: what a space the declaration vouches nothing for is asked with.
    pub fn none() -> Self {
        Self(Vec::new())
    }

    /// The words, as written, in their order.
    pub fn words(&self) -> &[String] {
        &self.0
    }

    /// Whether there is no word.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// The words a project vouches for, by space: what every ask that reads a name is
/// given, each space's own.
///
/// A space the declaration says nothing of has no word ([`of`](Self::of) answers the
/// empty [`Vouched`]). In the application the words come from one place,
/// [`Schema::vouched`](super::super::schema::Schema::vouched); [`none`](Self::none) is
/// for a reading with no declaration of words, and for tests.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VouchedSpaces(BTreeMap<Space, Vouched>);

impl VouchedSpaces {
    /// No word in any space.
    pub fn none() -> Self {
        Self(BTreeMap::new())
    }

    /// The words of each space in `spaces`, as given. The schema gives none of a space
    /// written with an empty list (`ShelfDecl::vouched_said` decides that).
    pub fn new(spaces: BTreeMap<Space, Vouched>) -> Self {
        Self(spaces)
    }

    /// The words of `space`: none when the declaration vouches nothing for it.
    pub fn of(&self, space: &Space) -> &Vouched {
        self.0.get(space).unwrap_or(&NONE)
    }

    /// Each space with words, and its words, in the order of the spaces.
    pub fn iter(&self) -> impl Iterator<Item = (&Space, &Vouched)> {
        self.0.iter()
    }
}

/// A word of a [`Vouched`] that is none of the grammar of the space: its place in the
/// list, counted from 0, and why.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("the word at {at}: {why}")]
pub struct NotAVouch {
    at: usize,
    why: NonBlank,
}

impl NotAVouch {
    /// The word at `at` is not one of the space, for this reason.
    pub fn new(at: usize, why: NonBlank) -> Self {
        Self { at, why }
    }

    /// The place of the word in the list, counted from 0.
    pub fn at(&self) -> usize {
        self.at
    }

    /// Why.
    pub fn why(&self) -> &NonBlank {
        &self.why
    }
}

/// What a space's adapter says of the words a project vouches for in it, with no
/// I/O: whether it reads them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VouchCheck {
    /// The adapter reads every word (or there is none).
    Ok,
    /// A word is none of the space's grammar.
    NotAVouch(NotAVouch),
    /// The space reads no word, and some were written.
    VouchesNothing,
}

impl From<Result<(), NotAVouch>> for VouchCheck {
    fn from(read: Result<(), NotAVouch>) -> Self {
        match read {
            Ok(()) => Self::Ok,
            Err(not) => Self::NotAVouch(not),
        }
    }
}

/// What the adapters said of the words of each space the declaration vouches for:
/// the answers [`Schema::declared`](super::super::schema::Schema::declared) reads the
/// words against. A space whose words have no answer is read as
/// [`VouchCheck::VouchesNothing`], so that they are refused.
pub type VouchChecks = BTreeMap<Space, VouchCheck>;
