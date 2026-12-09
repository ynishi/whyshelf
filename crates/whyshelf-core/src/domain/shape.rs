//! The shape of a file whyshelf reads: what a front matter or a record of the ledger
//! may hold, as a value.
//!
//! A [`Shape`] is made by the readers' own rules ([`front_matter_shape`], [`record_shape`]),
//! so what a shape refuses the readers refuse too: a shape may say less than they do,
//! never more. The
//! domain says what a file holds; an adapter writes that in a format of its own (the
//! command line writes JSON Schema), so nothing here knows a format.
//!
//! What a shape cannot say, because it is a rule of a name's grammar or an invariant of
//! several values at once, stays with the readers: a file that fits its shape may still
//! be refused.
//!
//! [`front_matter_shape`]: crate::domain::shelf::build::front_matter_shape
//! [`record_shape`]: crate::domain::shelf::ledger::record_shape

use std::borrow::Cow;

/// What a value of a file may be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shape {
    /// A text of this form.
    Text(TextForm),
    /// A text that is one of these words.
    Words(Vec<Cow<'static, str>>),
    /// A whole number, within the bounds that are given.
    Integer {
        /// The least the number may be.
        at_least: Option<i64>,
        /// The most the number may be.
        at_most: Option<i64>,
    },
    /// Exactly this whole number.
    IntegerIs(i64),
    /// A truth value.
    Bool,
    /// No value: `null`.
    Null,
    /// A value that says nothing: no value, a text of white space only, or a list with no
    /// item. A file that writes it for an entry reads as one that does not write it.
    Nothing,
    /// A list.
    List {
        /// The shape of each item.
        item: Box<Shape>,
        /// The fewest items.
        at_least: usize,
        /// The most items; none for any number.
        at_most: Option<usize>,
        /// Whether no item is there twice.
        distinct: bool,
    },
    /// A map of named entries, closed: no other name is held.
    Table(Table),
    /// Exactly one of these shapes: they are made so that no value is of two of them.
    OneOf(Vec<Shape>),
    /// Anything but this shape.
    Not(Box<Shape>),
    /// Every one of these shapes at once.
    AllOf(Vec<Shape>),
}

/// The form of a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextForm {
    /// Any text: what holds it is told by the reader.
    Any,
    /// A text with a character that is not white space.
    NonBlank,
    /// A text with a character that is not white space, and no line break.
    OneLine,
    /// An opaque value: not empty, with no white space and no control character.
    Opaque,
    /// An identifier, as it is written.
    Id,
    /// A content hash, as it is written.
    Hash,
}

/// A map of named entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    /// What the map is, and what makes it the one among its alternatives, in a sentence.
    pub about: String,
    /// The entries, in the order the reader looks for them.
    pub entries: Vec<Entry>,
}

/// One entry of a [`Table`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The name the entry is written under.
    pub name: Cow<'static, str>,
    /// Whether the entry may be left out.
    pub presence: Presence,
    /// What its value may be.
    pub shape: Shape,
    /// What the entry holds, in a sentence; empty when the table says it.
    pub about: String,
}

/// Whether a map may leave an entry out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    /// Every map has the entry.
    Required,
    /// A map may leave the entry out.
    Optional,
}

/// Who writes a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Writer {
    /// The project's people write it, and whyshelf reads it.
    Project,
    /// whyshelf writes it, and reads it back: a person does not edit it.
    Whyshelf,
}

/// The shape of a whole file, with who writes it. Where the file is, and what it is
/// called, is not part of the shape: the adapter that finds files says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileShape {
    /// Who writes the file.
    pub writer: Writer,
    /// What the file holds.
    pub shape: Shape,
}
