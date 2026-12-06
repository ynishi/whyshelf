//! The identity of a file's content at one end of a change, as that end keeps it:
//! [`StoredContent`], [`StoredAt`], and the one comparison a rule reads of two ends,
//! [`StoredAt::same`].
//!
//! An end that keeps named versions of its files names the content it keeps
//! ([`StoredContent::Named`]); an end that is a plain directory names nothing, and the
//! content is told by the digest of all of it ([`StoredContent::Hashed`]). Whether a
//! file changed between two ends is told by these values, never by the content as a
//! reading sees it: an end may turn what it keeps into what a reading sees, and a
//! change of how it does so is no change of the file. The two ends of one run are read
//! the same way, so a name is never compared with a digest (were they, they would not
//! be the same, which is the closed side).
//!
//! The domain reads no file: the values are made by the adapter that read the ends.

use crate::domain::hash::ContentHash;

/// The name an end that keeps named versions of its files gives a file's content.
/// Opaque: made by an adapter only, compared whole.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StoredName(String);

impl StoredName {
    /// The name as the adapter that read it gives it; the adapter holds it to its own
    /// form, and nothing here reads it.
    pub fn from_validated(name: String) -> Self {
        Self(name)
    }

    /// The name, as given.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The identity of a file's content at one end, as that end keeps it. Never saved.
///
/// `==` is the equality of the values, which reports and tests compare. Whether a file
/// changed between two ends is not `==`: it is [`StoredAt::same`], which a rule reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoredContent {
    /// An end that keeps named versions of its files names the content it keeps (the
    /// name, before the end turns the content into what a reading sees).
    Named(StoredName),
    /// An end that is a plain directory names nothing: the digest of the file's whole
    /// content ([`HashKind::ShelfFileBytes`](crate::domain::hash::HashKind::ShelfFileBytes)).
    Hashed(ContentHash),
}

/// A file at one end, for comparing two ends.
///
/// Two equalities, with different answers, each with its one use:
/// - `==` (derived) is the equality of values: two `ThroughLink`s are equal. Reports
///   (`UnreadableRecord`, `Health`, `BooksCheck`, `ContrastReport` derive `PartialEq,
///   Eq`) and tests compare with it. No rule reads it.
/// - [`StoredAt::same`] is whether the content did not change: two `ThroughLink`s are
///   not the same, since what is behind a link is not told. Every rule reads this and
///   only this.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoredAt {
    /// The file's content, as the end keeps it.
    Content(StoredContent),
    /// The file was read through a link (at its name, or at a directory above it):
    /// what is behind the link is not told.
    ThroughLink,
}

impl StoredAt {
    /// The one comparison a rule reads: the same when both are content and equal; a
    /// link at either end is never the same.
    pub fn same(before: &StoredAt, after: &StoredAt) -> bool {
        match (before, after) {
            (Self::Content(was), Self::Content(is)) => was == is,
            (Self::ThroughLink, _) | (_, Self::ThroughLink) => false,
        }
    }
}

#[cfg(test)]
mod tests;
