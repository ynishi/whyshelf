//! The vocabularies a shelf declares: a name and the words a field of tags may hold
//! ([`Vocabulary`]).
//!
//! A vocabulary is declared once for the shelf, and a field names it
//! ([`FieldType::Tags`](super::FieldType::Tags)), as who may decide is declared once as
//! a group and a rule names it. So a word is spelled in one place, and books that
//! share a vocabulary share the words their documents are about.
//!
//! ```text
//!   [[vocabulary]]  name, words        ShelfDecl::vocabularies
//!        │ read_vocabularies (validate.rs)
//!        ▼
//!   Vocabularies { kept, refused }     what a field names is looked up here, once
//!        │ Draft::read ► read_field_type
//!        ▼
//!   FieldType::Tags(Vocabulary)        Schema::vocabularies() keeps the kept ones, in order
//! ```

use std::collections::BTreeSet;

use crate::domain::nonempty::NonEmptySet;

use super::{Declared, FieldWord, VocabularyName};

/// A vocabulary: its name, and the words it holds (at least one, each once).
///
/// It holds no function that reads a text as one of its words: the one place a text is
/// read as a word of a set of words is in `doc.rs`, inside the reading of a field value
/// ([`FieldValue::read_item`](crate::domain::shelf::doc::FieldValue::read_item)). The
/// words are shown so that `map` can list them and the count of their use can go over
/// them; whatever else needs to tell whether a text is one of them asks the reading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Vocabulary {
    name: VocabularyName,
    words: NonEmptySet<FieldWord>,
}

impl Vocabulary {
    /// A vocabulary of these words.
    pub(super) fn new(name: VocabularyName, words: NonEmptySet<FieldWord>) -> Self {
        Self { name, words }
    }

    /// The name of the vocabulary.
    pub fn name(&self) -> &VocabularyName {
        &self.name
    }

    /// The words of the vocabulary, in the order of the words.
    pub fn words(&self) -> &NonEmptySet<FieldWord> {
        &self.words
    }
}

/// The vocabularies of a declaration as they were read: those that are kept, and the
/// names of those that were left out for a problem of their own.
///
/// A field that names a vocabulary left out is left out too, with no problem of its own:
/// the vocabulary's problem is told once, where it was written.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Vocabularies {
    /// The vocabularies with no problem, in the order of the declaration.
    pub(super) kept: Declared<VocabularyName, Vocabulary>,
    /// The names, as written, of those left out for a problem: a name that breaks the
    /// grammar, a name written twice (the second), a word that is refused.
    pub(super) refused: BTreeSet<String>,
}

/// What a name a field writes comes to: [`Vocabularies::find`].
pub(super) enum Found<'a> {
    /// A vocabulary the declaration has.
    Kept(&'a Vocabulary),
    /// A vocabulary the declaration wrote and has a problem with, told already.
    Refused,
    /// No vocabulary of that name is written.
    Unknown,
}

impl Vocabularies {
    /// What the name `written` of a field comes to.
    pub(super) fn find(&self, written: &str) -> Found<'_> {
        if let Some(vocabulary) = self.kept.get(written) {
            Found::Kept(vocabulary)
        } else if self.refused.contains(written) {
            Found::Refused
        } else {
            Found::Unknown
        }
    }
}
