//! How each vocabulary is used: for every word of every vocabulary the declaration
//! has, how many valid documents hold it, and in which book and field.
//!
//! ```text
//!   Shelf ──► schema().vocabularies()    each vocabulary, in the order declared
//!        │         └─► the words          in the order of the words
//!        │
//!        └──► docs()                     every valid document, whatever its standing
//!                  └─► FieldValue::holds   whether a field holds the word
//!
//!   VocabularyUse::of(&Shelf) ──► VocabularyUse { vocabulary, words: [WordUse] }
//!                                   WordUse   { word, documents, fields: [FieldUse] }
//!                                   FieldUse  { book, field, documents }
//! ```
//!
//! The one function that counts it, and a pure one of the shelf: it reads the
//! declaration and the documents the shelf holds, and nothing else. A document is
//! counted once for a word, however many of its fields hold the word; each field that
//! holds it counts it once. A document is counted whatever its standing (approved,
//! pending, stale, deprecated or retired): which standings to count is a later choice
//! this does not make. A document that is not valid is not counted: its fields are not
//! read, so it holds no word. A word no document holds is listed, with none.

use super::build::Shelf;
use super::doc::{Doc, Item};
use super::schema::{
    BookName, EntryName, FieldWord, ItemType, Reading, Vocabulary, VocabularyName,
};

/// The use of one vocabulary: each of its words, with how many documents hold it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VocabularyUse {
    /// The name of the vocabulary.
    pub vocabulary: VocabularyName,
    /// Each word of the vocabulary, in the order of the words.
    pub words: Vec<WordUse>,
}

/// The use of one word of a vocabulary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordUse {
    /// The word.
    pub word: FieldWord,
    /// How many valid documents hold it, in any field that names the vocabulary.
    pub documents: usize,
    /// The fields that hold it, each with how many documents hold it there, in the
    /// order of the books and of the fields. A field that holds it in no document is
    /// not listed.
    pub fields: Vec<FieldUse>,
}

/// The use of one word in one field of one book.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldUse {
    /// The book of the field.
    pub book: BookName,
    /// The field.
    pub field: EntryName,
    /// How many valid documents of the book hold the word in the field.
    pub documents: usize,
}

/// Which vocabularies a person asked `vocabulary` to list, as given: the names, as
/// typed. None: every vocabulary.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VocabularyAsk {
    /// The names asked for; a vocabulary that is one of them is listed.
    pub names: Vec<String>,
}

impl VocabularyAsk {
    /// The use of the vocabularies asked, in the order the declaration writes them (not
    /// the order they were asked in), or the first name asked that no vocabulary of
    /// the declaration has: a request that names none is refused, never answered with
    /// nothing.
    pub fn select(&self, shelf: &Shelf) -> Result<Vec<VocabularyUse>, String> {
        let schema = shelf.schema();
        if let Some(unknown) = self
            .names
            .iter()
            .find(|name| !schema.vocabularies().contains_key(name.as_str()))
        {
            return Err(unknown.clone());
        }
        let all = VocabularyUse::of(shelf);
        if self.names.is_empty() {
            return Ok(all);
        }
        Ok(all
            .into_iter()
            .filter(|used| {
                self.names
                    .iter()
                    .any(|name| name == used.vocabulary.as_str())
            })
            .collect())
    }
}

/// A field that names a vocabulary: the book that declares it, and its name.
struct TagField<'a> {
    book: &'a BookName,
    field: &'a EntryName,
}

impl TagField<'_> {
    /// Whether the document holds `item` in this field.
    fn held_by(&self, doc: &Doc, item: &Item) -> bool {
        doc.key().book == *self.book
            && doc
                .fields()
                .get(self.field)
                .is_some_and(|value| value.holds(item))
    }
}

impl VocabularyUse {
    /// The use of every vocabulary of the shelf's declaration, in the order the
    /// declaration writes them.
    pub fn of(shelf: &Shelf) -> Vec<VocabularyUse> {
        shelf
            .schema()
            .vocabularies()
            .values()
            .map(|vocabulary| Self {
                vocabulary: vocabulary.name().clone(),
                words: Self::words_of(shelf, vocabulary),
            })
            .collect()
    }

    /// The fields of the books that name `vocabulary`, books in the order of the
    /// declaration and fields within a book as declared.
    fn fields_naming<'s>(shelf: &'s Shelf, vocabulary: &Vocabulary) -> Vec<TagField<'s>> {
        let mut named = Vec::new();
        for book in shelf.schema().books().values() {
            for (field, decl) in book.fields() {
                if let Reading::Items(ItemType::Tag(tags)) = decl.ty.reading()
                    && tags.name() == vocabulary.name()
                {
                    named.push(TagField {
                        book: book.name(),
                        field,
                    });
                }
            }
        }
        named
    }

    fn words_of(shelf: &Shelf, vocabulary: &Vocabulary) -> Vec<WordUse> {
        let fields = Self::fields_naming(shelf, vocabulary);
        vocabulary
            .words()
            .iter()
            .map(|word| {
                let item = Item::Word(word.clone());
                let documents = shelf
                    .docs()
                    .values()
                    .filter(|doc| fields.iter().any(|field| field.held_by(doc, &item)))
                    .count();
                let by_field = fields
                    .iter()
                    .map(|field| FieldUse {
                        book: field.book.clone(),
                        field: field.field.clone(),
                        documents: shelf
                            .docs()
                            .values()
                            .filter(|doc| field.held_by(doc, &item))
                            .count(),
                    })
                    .filter(|used| used.documents > 0)
                    .collect();
                WordUse {
                    word: word.clone(),
                    documents,
                    fields: by_field,
                }
            })
            .collect()
    }
}
