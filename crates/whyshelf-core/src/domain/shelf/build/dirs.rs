//! A book's directory as an adapter found it, and what the shelf tells of it.
//!
//! The port is handed each range with the book it is of ([`NamedRange`]) and gives it
//! back with what it found at the directory ([`RangeReading`]): the files listed, a
//! directory that is not there, or a path that is no directory ([`DirFound`]).
//! [`Shelf::build`](super::Shelf::build) makes a [`DirFault`] of each directory that
//! is not there, and is the only place one is made; it asks no adapter again, so the
//! shelf and the answers cannot disagree about whether a directory is there.

use std::fmt;

#[cfg(test)]
use crate::domain::shelf::schema::Schema;
use crate::domain::shelf::schema::{BookDir, BookName, BookRange};

use super::DocReading;

/// The directory and range of a book, with the book: what a listing of the documents
/// is given, and gives back.
///
/// Made by `Schema::ranges` only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedRange {
    pub(in crate::domain::shelf) book: BookName,
    pub(in crate::domain::shelf) range: BookRange,
}

impl NamedRange {
    /// The book.
    pub fn book(&self) -> &BookName {
        &self.book
    }

    /// Its directory with its range.
    pub fn range(&self) -> &BookRange {
        &self.range
    }
}

/// What an adapter found at the directory of one range.
///
/// It says what the tree holds and nothing of why or what it comes to: no path and no
/// error kind (the range it was asked names the directory).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DirFound {
    /// The directory is there: one reading for every Markdown file the range takes
    /// (none for an empty directory).
    Listed(Vec<DocReading>),
    /// Nothing is at the directory.
    Missing,
    /// A file, or anything else that is no directory, is at the directory.
    NotADirectory,
}

impl From<DirAbsent> for DirFound {
    fn from(why: DirAbsent) -> Self {
        match why {
            DirAbsent::Missing => Self::Missing,
            DirAbsent::NotADirectory => Self::NotADirectory,
        }
    }
}

/// What an adapter found for one range ([`NamedRange`]): the range it was asked,
/// given back, and what it found at its directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangeReading {
    /// The range that was asked, as it was given.
    pub of: NamedRange,
    /// What was found at its directory.
    pub found: DirFound,
}

impl RangeReading {
    /// A directory that is there and holds these files.
    pub fn listed(of: NamedRange, readings: Vec<DocReading>) -> Self {
        Self {
            of,
            found: DirFound::Listed(readings),
        }
    }

    /// Every range of `schema` as listed, the first holding all of `readings` and the
    /// others none: for a caller that holds the readings of files as one list, and
    /// whose ranges are all there. The shelf reads which book a file is of from its
    /// path, so which range lists it does not matter to the build. A schema with no
    /// book has no range to hold them, and they are left out.
    #[cfg(test)]
    pub(crate) fn listing(schema: &Schema, readings: Vec<DocReading>) -> Vec<Self> {
        let mut held = Some(readings);
        schema
            .ranges()
            .into_iter()
            .map(|of| Self::listed(of, held.take().unwrap_or_default()))
            .collect()
    }

    /// The readings of the files the directory lists, none for a directory that is
    /// not there: what a reader that asks which files are there and nothing of the
    /// directory reads ([`Shelf::artifact_asks`](super::Shelf::artifact_asks)).
    pub fn readings(&self) -> &[DocReading] {
        match &self.found {
            DirFound::Listed(readings) => readings,
            DirFound::Missing | DirFound::NotADirectory => &[],
        }
    }
}

/// Why the directory of a book is not there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DirAbsent {
    /// Nothing is at it.
    Missing,
    /// What is at it is no directory.
    NotADirectory,
}

/// The directory a book declares is not there: the book, the directory as declared,
/// and why. Made by [`Shelf::build`](super::Shelf::build) only, from what the adapter
/// found at the directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirFault {
    book: BookName,
    dir: BookDir,
    why: DirAbsent,
}

impl DirFault {
    pub(super) fn new(of: &NamedRange, why: DirAbsent) -> Self {
        Self {
            book: of.book.clone(),
            dir: of.range.dir().clone(),
            why,
        }
    }

    /// The book.
    pub fn book(&self) -> &BookName {
        &self.book
    }

    /// The directory, as declared.
    pub fn dir(&self) -> &BookDir {
        &self.dir
    }

    /// Why it is not there.
    pub fn why(&self) -> DirAbsent {
        self.why
    }
}

/// The one sentence of a directory that is not there, with how to mend it. Git keeps no
/// empty directory, so a directory that is there on one machine and has no file is not
/// there in a clone: the mend names a file in it.
impl fmt::Display for DirFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.why {
            DirAbsent::Missing => write!(
                f,
                "the directory {} of the book {} is not there: make it, with a file in it since Git keeps no empty directory, or correct `dir`",
                self.dir.as_rel(),
                self.book
            ),
            DirAbsent::NotADirectory => write!(
                f,
                "the path {} of the book {} is no directory: remove it and make the directory, with a file in it since Git keeps no empty directory, or correct `dir`",
                self.dir.as_rel(),
                self.book
            ),
        }
    }
}

/// Whether the directory of a book is there, as the shelf reads it ([`Shelf::dir_of`]).
///
/// [`Shelf::dir_of`]: super::Shelf::dir_of
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookDirState<'a> {
    /// It is there, or was not asked about.
    There,
    /// It is not, and this says why.
    Absent(&'a DirFault),
}
