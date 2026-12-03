//! What is on which side of two revisions, and what each side holds: one closed sum
//! ([`OnSides`]), so that "on one side only" and "on both" are told by the value and
//! never by two options that could both be empty.
//!
//! | # | rule |
//! |---|---|
//! | S1 | a value is on the side before, on the side after, or on both, each with what that side holds; on neither is no value ([`OnSides::of`] gives none) |
//! | S2 | which sides hold it ([`On`]) is read from the value ([`OnSides::on`]), never kept beside it |

/// Which sides hold a value, read from an [`OnSides`] ([`OnSides::on`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum On {
    /// The side before only.
    Before,
    /// The side after only.
    After,
    /// Both sides.
    Both,
}

/// A value on the side before, on the side after, or on both, with what each holds
/// (S1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OnSides<T> {
    /// On the side before only.
    Before(T),
    /// On the side after only.
    After(T),
    /// On both sides.
    Both {
        /// What the side before holds.
        before: T,
        /// What the side after holds.
        after: T,
    },
}

impl<T> OnSides<T> {
    /// What each side holds, or none when neither holds anything (S1).
    pub fn of(before: Option<T>, after: Option<T>) -> Option<Self> {
        match (before, after) {
            (Some(before), Some(after)) => Some(Self::Both { before, after }),
            (Some(before), None) => Some(Self::Before(before)),
            (None, Some(after)) => Some(Self::After(after)),
            (None, None) => None,
        }
    }

    /// Which sides hold it (S2).
    pub fn on(&self) -> On {
        match self {
            Self::Before(_) => On::Before,
            Self::After(_) => On::After,
            Self::Both { .. } => On::Both,
        }
    }

    /// What the side before holds, when it holds it.
    pub fn before(&self) -> Option<&T> {
        match self {
            Self::Before(before) | Self::Both { before, .. } => Some(before),
            Self::After(_) => None,
        }
    }

    /// What the side after holds, when it holds it.
    pub fn after(&self) -> Option<&T> {
        match self {
            Self::After(after) | Self::Both { after, .. } => Some(after),
            Self::Before(_) => None,
        }
    }

    /// The same sides, each holding what `f` makes of what it held.
    pub fn map<U>(self, mut f: impl FnMut(T) -> U) -> OnSides<U> {
        match self {
            Self::Before(before) => OnSides::Before(f(before)),
            Self::After(after) => OnSides::After(f(after)),
            Self::Both { before, after } => OnSides::Both {
                before: f(before),
                after: f(after),
            },
        }
    }

    /// The same sides, each holding a reference to what it holds.
    pub fn as_ref(&self) -> OnSides<&T> {
        match self {
            Self::Before(before) => OnSides::Before(before),
            Self::After(after) => OnSides::After(after),
            Self::Both { before, after } => OnSides::Both { before, after },
        }
    }
}
