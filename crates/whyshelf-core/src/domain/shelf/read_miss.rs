//! Why a text is no value, no item and no word of a set of words.
//!
//! These are the answers of the reading of one text in [`doc`](super::doc)
//! ([`FieldValue::read_value`](super::doc::FieldValue::read_value) and
//! [`FieldValue::read_item`](super::doc::FieldValue::read_item)). They are written
//! here, apart from the document, and re-exported by [`doc`](super::doc), which is
//! where they are named from.

use thiserror::Error;

use super::schema::{NameProblem, VocabularyName};

/// Why a text is no word of a set of words.
///
/// An enum and a vocabulary answer alike, so that a text that is no word at all is
/// told from a word the set does not hold.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum WordMiss {
    /// The text breaks the grammar of words, so it could be no word of any set.
    #[error("it is no word: {0}")]
    NotAWord(NameProblem),
    /// The text is a word, and the set does not hold it.
    #[error("it is not one of the words")]
    Outside,
}

impl WordMiss {
    /// What a sentence that says a text is not a word of a set goes on with: nothing
    /// for a word the set does not hold, and `: ` and the reason for a text that is
    /// no word.
    pub fn because(&self) -> String {
        match self {
            Self::NotAWord(problem) => format!(": {problem}"),
            Self::Outside => String::new(),
        }
    }
}

/// Why a text is no value of a type it is read as a whole in
/// ([`FieldValue::read_value`](super::doc::FieldValue::read_value)).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ValueMiss {
    /// The text is no value of the type: not a whole number, not `true` or `false`,
    /// or more than one line for a `line`.
    #[error("it is no value of the type")]
    NotOfType,
    /// The text is no word of the enum.
    #[error("{0}")]
    NotInEnum(WordMiss),
}

/// Why a text is no item of the type it is read as an item in
/// ([`FieldValue::read_item`](super::doc::FieldValue::read_item)). An item of a list
/// of texts is never refused.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ItemMiss {
    /// The text is no word of the vocabulary.
    #[error("{0}")]
    NotInVocabulary(NotInVocabulary),
}

/// Why a text is no value a document's field can be wanted to hold
/// ([`ValueWant::read`](super::doc::ValueWant::read)): the miss of the way the type of
/// the field reads it, as a whole value or as an item.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum WantMiss {
    /// The text is no value of a field read as a whole.
    #[error("{0}")]
    Value(ValueMiss),
    /// The text is no item of a field that is a list or tags.
    #[error("{0}")]
    Item(ItemMiss),
}

/// A text that is no word of a vocabulary: which vocabulary, what was written, and why
/// it is not one of its words.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{found}` is not a word of the vocabulary `{vocabulary}`{}", .why.because())]
pub struct NotInVocabulary {
    /// The vocabulary.
    pub vocabulary: VocabularyName,
    /// The text, as written.
    pub found: String,
    /// Why.
    pub why: WordMiss,
}
