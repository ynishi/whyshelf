//! Builders for the tests of tags: the vocabulary `topics`, and the books of
//! [`fixtures_tests`](super::fixtures_tests) with a field of tags of it.
//!
//! ```text
//!   topics    gate  ledger  release
//!   finding   about   tags of topics, optional
//!   spec      about   tags of topics, required
//! ```

use super::build::{DocReading, Shelf};
use super::fixtures_tests::{decls, list, reading, shelf_of, spaces, text};
use super::schema::{
    BookSchemaDecl, BuiltinPresets, FieldEntryDecl, FieldPresence, FieldTypeDecl, Schema,
    ShelfDecl, VocabularyDecl,
};

/// The vocabulary `topics`.
pub(super) fn topics() -> VocabularyDecl {
    VocabularyDecl {
        name: "topics".to_owned(),
        words: ["gate", "ledger", "release"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
    }
}

/// A field `about` of tags of `topics`.
pub(super) fn about(presence: FieldPresence) -> FieldEntryDecl {
    FieldEntryDecl {
        name: "about".to_owned(),
        ty: FieldTypeDecl::Tags("topics".to_owned()),
        presence,
    }
}

/// The three books of the fixtures, the findings with an optional `about` and the
/// specs with a required one.
pub(super) fn tagged_decls() -> Vec<BookSchemaDecl> {
    let mut books = decls();
    books[0].fields.push(about(FieldPresence::Optional));
    books[1].fields.push(about(FieldPresence::Required));
    books
}

/// The declaration of [`tagged_decls`] with the vocabulary `topics`.
pub(super) fn tagged_decl() -> ShelfDecl {
    ShelfDecl {
        vocabularies: vec![topics()],
        ..ShelfDecl::of_books(tagged_decls())
    }
}

/// The schema of [`tagged_decl`].
pub(super) fn tagged_schema() -> Schema {
    Schema::declared(
        tagged_decl(),
        &BuiltinPresets::new(),
        &spaces(),
        &Default::default(),
        &Default::default(),
    )
    .unwrap()
}

/// A shelf of [`tagged_schema`] with these documents.
pub(super) fn tagged_shelf(readings: Vec<DocReading>) -> Shelf {
    shelf_of(&tagged_schema(), readings)
}

/// A finding `FR-<n>` with identity `n` and these words in `about`.
pub(super) fn fr_about(n: u128, words: &[&str]) -> DocReading {
    reading(
        &format!("findings/fr-{n}.md"),
        n,
        &format!("FR-{n}"),
        &[("title", text("t")), ("about", list(words))],
    )
}

/// A spec `SP-<n>` with identity `n` and these words in `about`.
pub(super) fn sp_about(n: u128, words: &[&str]) -> DocReading {
    reading(
        &format!("specs/sp-{n}.md"),
        n,
        &format!("SP-{n}"),
        &[("title", text("t")), ("about", list(words))],
    )
}
