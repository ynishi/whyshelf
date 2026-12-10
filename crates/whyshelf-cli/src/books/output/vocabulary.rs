//! The answer of `vocabulary` ([`VocabularyOut`]): each vocabulary of the declaration
//! asked for, in the order the declaration writes them, with each of its words and how
//! many valid documents hold it.

use schemars::JsonSchema;
use serde::Serialize;
use whyshelf_core::app::shelf::VocabularyReport;
use whyshelf_core::domain::shelf::vocabulary_use::{FieldUse, VocabularyUse, WordUse};

use super::{HealthOut, Namer};

/// The answer of `vocabulary`: how the vocabularies are used.
#[derive(Debug, Serialize, JsonSchema)]
pub struct VocabularyOut {
    /// The vocabularies asked for (every one without a name), in the order of the
    /// declaration; none when the declaration has none.
    pub vocabularies: Vec<VocabularyUseOut>,
    /// What is wrong around the documents of the whole project: a file that is no valid
    /// document holds no word and is told here, not counted above.
    pub health: HealthOut,
}

/// One vocabulary and the use of each of its words.
#[derive(Debug, Serialize, JsonSchema)]
pub struct VocabularyUseOut {
    /// The name.
    pub name: String,
    /// Each word, sorted, whether a document holds it or not.
    pub words: Vec<WordUseOut>,
}

/// One word of a vocabulary and how many documents hold it.
#[derive(Debug, Serialize, JsonSchema)]
pub struct WordUseOut {
    /// The word.
    pub word: String,
    /// How many valid documents hold it, of any standing, each counted once however
    /// many of its fields hold it; 0 when none does.
    pub documents: usize,
    /// The fields that hold it, in the order of the books and of the fields; a field
    /// that holds it in no document is not listed.
    pub fields: Vec<FieldUseOut>,
}

/// The use of one word in one field of one book.
#[derive(Debug, Serialize, JsonSchema)]
pub struct FieldUseOut {
    /// The book.
    pub book: String,
    /// The field.
    pub field: String,
    /// How many valid documents of the book hold the word in the field.
    pub documents: usize,
}

/// The answer of `vocabulary`.
pub fn vocabulary(report: &VocabularyReport) -> VocabularyOut {
    VocabularyOut {
        vocabularies: report.vocabularies.iter().map(vocabulary_use).collect(),
        health: Namer(&report.names).health(&report.health),
    }
}

fn vocabulary_use(used: &VocabularyUse) -> VocabularyUseOut {
    VocabularyUseOut {
        name: used.vocabulary.to_string(),
        words: used.words.iter().map(word_use).collect(),
    }
}

fn word_use(used: &WordUse) -> WordUseOut {
    WordUseOut {
        word: used.word.to_string(),
        documents: used.documents,
        fields: used.fields.iter().map(field_use).collect(),
    }
}

fn field_use(used: &FieldUse) -> FieldUseOut {
    FieldUseOut {
        book: used.book.to_string(),
        field: used.field.to_string(),
        documents: used.documents,
    }
}
