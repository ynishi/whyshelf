//! The store that keeps content by address (the project's version control, as the
//! adapters read it): what it answers, and what a run tells when it holds an address
//! back or cannot be read. An address is a hint for reading content back (rule A4):
//! neither changes a hash or a verdict, so what is told is a notice of the run, apart
//! from the faults of what was read (`Health`).
//!
//! ```text
//!   an adapter's ask ──► StoreAnswer<T>   Found, NotKept, Withheld (why), Refused (words)
//!                         └─ notice() ──► StoreNotice
//!   a reading        ──► Noticed<T>      the answer, and the StoreNotice beside it
//!   two notices      ──► StoreNotice::merge ──► the one a run tells
//! ```
//!
//! Which notice a run tells is [`StoreNotice::merge`], the one place that says it: every
//! answer that tells something is folded into one by it, and the command writes that one
//! or nothing. A reading that drops a notice says so by taking [`Noticed::answer`]
//! alone; an answer that is never taken does not build quietly (`#[must_use]`).

use crate::domain::nonempty::NonBlank;

/// What the store said when it was there and could not be read, in its own words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreRefusal(NonBlank);

impl StoreRefusal {
    /// The refusal, in the store's words.
    pub fn new(said: NonBlank) -> Self {
        Self(said)
    }

    /// What the store said.
    pub fn said(&self) -> &NonBlank {
        &self.0
    }
}

/// Why the adapter handed over less than the store could give, though the store could
/// be read: to name an address it would run a program the project's settings name,
/// which a reading never does; or the content at an address is larger than the most
/// a reading reads back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreWithheld(NonBlank);

impl StoreWithheld {
    /// The reason it was held back.
    pub fn new(why: NonBlank) -> Self {
        Self(why)
    }

    /// Why it was held back.
    pub fn why(&self) -> &NonBlank {
        &self.0
    }
}

/// What the store answered of one ask: `T`; nothing it keeps here (outside version
/// control, none to run, a side that makes no address, nothing at that address);
/// held back, with why; or that it is there and cannot be read.
#[must_use]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreAnswer<T> {
    /// What the store gave.
    Found(T),
    /// The store keeps nothing here.
    NotKept,
    /// The store could be read, and the adapter held its answer back.
    Withheld(StoreWithheld),
    /// The store is there and cannot be read.
    Refused(StoreRefusal),
}

impl<T> StoreAnswer<T> {
    /// What this answer tells the run: `Withheld` and `Refused` only.
    pub fn notice(&self) -> StoreNotice {
        match self {
            StoreAnswer::Found(_) | StoreAnswer::NotKept => StoreNotice::Quiet,
            StoreAnswer::Withheld(why) => StoreNotice::Withheld(why.clone()),
            StoreAnswer::Refused(refusal) => StoreNotice::Refused(refusal.clone()),
        }
    }

    /// The same answer, with what was found made into another value.
    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> StoreAnswer<U> {
        match self {
            StoreAnswer::Found(found) => StoreAnswer::Found(f(found)),
            StoreAnswer::NotKept => StoreAnswer::NotKept,
            StoreAnswer::Withheld(why) => StoreAnswer::Withheld(why),
            StoreAnswer::Refused(refusal) => StoreAnswer::Refused(refusal),
        }
    }
}

/// What a run tells beside its answer. Never a fault: what was read is whole without
/// it; an approval, which carries addresses, stops at a refusal instead
/// (`ShelfError::StoreRefused`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum StoreNotice {
    /// Nothing to tell.
    #[default]
    Quiet,
    /// The store could be read, and something was held back, with why.
    Withheld(StoreWithheld),
    /// The store is there and cannot be read, in its words.
    Refused(StoreRefusal),
}

impl StoreNotice {
    /// The one rule of which notice a run tells: the stronger (a store that cannot be
    /// read, then an address held back, then nothing), and of two as strong, the first
    /// read.
    ///
    /// One run tells one notice, so a second reason as strong as the first is not told:
    /// what it held back stays in the answer itself (an address left out of a reading,
    /// content read back as `address_not_readable`).
    pub fn merge(self, later: StoreNotice) -> StoreNotice {
        if later.strength() > self.strength() {
            later
        } else {
            self
        }
    }

    /// Whether there is nothing to tell.
    pub fn is_quiet(&self) -> bool {
        matches!(self, StoreNotice::Quiet)
    }

    /// How strong the notice is, for [`merge`](Self::merge) alone.
    fn strength(&self) -> u8 {
        match self {
            StoreNotice::Quiet => 0,
            StoreNotice::Withheld(_) => 1,
            StoreNotice::Refused(_) => 2,
        }
    }
}

/// Folds with `merge`, in the order given.
impl FromIterator<StoreNotice> for StoreNotice {
    fn from_iter<I: IntoIterator<Item = StoreNotice>>(notices: I) -> Self {
        notices
            .into_iter()
            .fold(StoreNotice::Quiet, StoreNotice::merge)
    }
}

/// An answer with what it tells beside it: the place the reason travels in, next to
/// what was read. Take both, or say that the notice is dropped by reading `.answer`.
#[must_use]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Noticed<T> {
    /// What was read.
    pub answer: T,
    /// What the run tells beside it.
    pub notice: StoreNotice,
}

impl<T> Noticed<T> {
    /// An answer that tells nothing.
    pub fn quiet(answer: T) -> Self {
        Self {
            answer,
            notice: StoreNotice::Quiet,
        }
    }

    /// The same notice, with the answer made into another value.
    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Noticed<U> {
        Noticed {
            answer: f(self.answer),
            notice: self.notice,
        }
    }

    /// This answer with `other`'s notice merged after its own.
    pub fn merged_with(self, other: StoreNotice) -> Self {
        Self {
            answer: self.answer,
            notice: self.notice.merge(other),
        }
    }
}

#[cfg(test)]
mod tests;
