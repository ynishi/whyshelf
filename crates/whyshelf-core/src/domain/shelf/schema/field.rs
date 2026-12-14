//! The fields a book declares: the type of a value ([`ScalarType`], [`FieldType`]),
//! whether a document must carry it ([`FieldPresence`]), and the field itself
//! ([`FieldDecl`]).

use crate::domain::nonempty::NonEmptySet;

use super::word::find_word;
use super::{DeclWord, FieldWord, Vocabulary, WordOf, Words};

/// The type of a field that is one word in a declaration: what
/// [`FieldType::Scalar`] holds.
///
/// There is no floating point type: a measurement is an integer or a text, as in a
/// canonical form.
///
/// The words of a declaration for a type, a count ([`Cardinality`](super::Cardinality)) and a meaning
/// ([`Propagation`](super::Propagation)) are decided in `schema/field.rs` and `schema/link.rs` and only there: each of the three lists its
/// values (`ALL`), says the word of each (`word`) and reads a word back
/// (`from_word`, which searches `ALL` by `word`). The two words of a type that
/// is no scalar, `enum` and `tags`, are said by [`FieldKind::word`] in the same
/// file. What reads a word out of a declaration is [`read_word`](super::read_word);
/// what an answer or a problem says of a type, a count or a meaning calls `word`
/// and builds no word of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScalarType {
    /// Free text, of any number of lines.
    Text,
    /// A text of one line: no line break, and not blank.
    Line,
    /// A whole number.
    Integer,
    /// A truth value.
    Bool,
    /// A list of texts.
    TextList,
}

impl ScalarType {
    /// Every scalar type, in the order a problem lists their words.
    pub const ALL: [Self; 5] = [
        Self::Text,
        Self::Line,
        Self::Integer,
        Self::Bool,
        Self::TextList,
    ];

    /// The word of the type in a declaration and in the answers: `text`, `line`,
    /// `integer`, `bool` or `list`.
    pub fn word(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Line => "line",
            Self::Integer => "integer",
            Self::Bool => "bool",
            Self::TextList => "list",
        }
    }

    /// The type a word names, or none.
    pub fn from_word(word: &str) -> Option<Self> {
        find_word(word)
    }
}

/// The type of a field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldType {
    /// A type that is one word in a declaration.
    Scalar(ScalarType),
    /// One of the words listed.
    Enum(NonEmptySet<FieldWord>),
    /// A set of words of a vocabulary the shelf declares ([`Vocabulary`]): written
    /// as a list of its words, each once.
    Tags(Vocabulary),
}

/// The kind of a [`FieldType`], without what the type holds (its words or its
/// vocabulary).
///
/// Why: the word of a type that is no scalar (`enum`, `tags`) can be asked of a
/// kind without a value of that type in hand, as a schema of an answer needs. It
/// has `word` alone: a declaration writes `{ enum = [...] }` or `{ tags = "..." }`,
/// never the word alone, so nothing reads a kind back from a word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    /// A type that is one word in a declaration.
    Scalar(ScalarType),
    /// One of the words listed.
    Enum,
    /// A set of words of a vocabulary.
    Tags,
}

impl FieldKind {
    /// The word of the kind in a declaration and in the answers: that of its
    /// [`ScalarType`], `enum` or `tags`.
    pub fn word(self) -> &'static str {
        match self {
            Self::Scalar(scalar) => scalar.word(),
            Self::Enum => "enum",
            Self::Tags => "tags",
        }
    }
}

impl FieldType {
    /// Its kind, without what it holds.
    pub fn kind(&self) -> FieldKind {
        match self {
            Self::Scalar(scalar) => FieldKind::Scalar(*scalar),
            Self::Enum(_) => FieldKind::Enum,
            Self::Tags(_) => FieldKind::Tags,
        }
    }

    /// The word of the type in an answer: that of its [`ScalarType`], `enum` or
    /// `tags`; the word of its [`kind`](FieldType::kind).
    pub fn word(&self) -> &'static str {
        self.kind().word()
    }

    /// How a text is read in this type: as the whole value of the field, or as one
    /// item of it.
    ///
    /// The one place a type says it. A text is the value of an integer, a bool, an
    /// enum and a text; it is an item of a list and of a tag field. What reads a
    /// text ([`FieldValue::read_value`](crate::domain::shelf::doc::FieldValue::read_value),
    /// [`FieldValue::read_item`](crate::domain::shelf::doc::FieldValue::read_item)) takes the
    /// half of the answer it reads, so a caller never holds a case that cannot
    /// come, and none of them decides by itself whether a type is a list.
    pub fn reading(&self) -> Reading<'_> {
        match self {
            Self::Scalar(ScalarType::Text) => Reading::Whole(WholeType::Text),
            Self::Scalar(ScalarType::Line) => Reading::Whole(WholeType::Line),
            Self::Scalar(ScalarType::Integer) => Reading::Whole(WholeType::Integer),
            Self::Scalar(ScalarType::Bool) => Reading::Whole(WholeType::Bool),
            Self::Scalar(ScalarType::TextList) => Reading::Items(ItemType::Text),
            Self::Enum(words) => Reading::Whole(WholeType::Enum(words)),
            Self::Tags(vocabulary) => Reading::Items(ItemType::Tag(vocabulary)),
        }
    }
}

/// How a text is read in a [`FieldType`] ([`FieldType::reading`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reading<'a> {
    /// The text is the whole value of the field.
    Whole(WholeType<'a>),
    /// The text is one item of the value of the field, which is a list of them.
    Items(ItemType<'a>),
}

/// A type whose value one text is: what [`Reading::Whole`] holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WholeType<'a> {
    /// Free text.
    Text,
    /// A text of one line.
    Line,
    /// A whole number.
    Integer,
    /// A truth value.
    Bool,
    /// One of the words.
    Enum(&'a NonEmptySet<FieldWord>),
}

/// A type whose value is a list, of which one text is an item: what [`Reading::Items`]
/// holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemType<'a> {
    /// An item of a list of texts: any text that says something.
    Text,
    /// An item of a set of tags: a word of the vocabulary.
    Tag(&'a Vocabulary),
}

/// Whether a document must carry a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldPresence {
    /// A document without the field, or whose value says nothing, is invalid. A
    /// value says nothing when it is no value (`key:`, `null`), a text that is empty
    /// or white space only (of any type), or a list with no item; an enum, integer
    /// or bool written says something. The required text of a valid document is
    /// therefore never blank.
    Required,
    /// The field may be left out, and a value that says nothing (as told at
    /// [`FieldPresence::Required`]) is read as the field left out.
    Optional,
}

/// A field a book declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldDecl {
    /// The type of the value.
    pub ty: FieldType,
    /// Whether the field must be there.
    pub presence: FieldPresence,
}

impl Words for ScalarType {
    fn all() -> &'static [Self] {
        &ScalarType::ALL
    }

    fn word(self) -> &'static str {
        ScalarType::word(self)
    }
}

impl DeclWord for ScalarType {
    const OF: WordOf = WordOf::Type;
}
