//! The words of an enum and of a vocabulary: one reading of a list of words for both,
//! the vocabularies a declaration keeps, and the way each type of a field reads a text.

use super::*;
use crate::domain::shelf::fixtures_tests::{decls, spaces};
use crate::domain::shelf::tags_fixtures_tests::{tagged_decls, tagged_schema, topics};

/// The declaration of a project checked against the spaces of the fixtures.
#[allow(clippy::result_large_err)]
fn declared(decl: ShelfDecl) -> Result<Schema, NonEmptyVec<SchemaProblem>> {
    Schema::declared(
        decl,
        &BuiltinPresets::new(),
        &spaces(),
        &Default::default(),
        &Default::default(),
    )
}

fn problems_of(decl: ShelfDecl) -> Vec<SchemaProblem> {
    declared(decl).unwrap_err().into_vec()
}

fn vocabulary(name: &str, words: &[&str]) -> VocabularyDecl {
    VocabularyDecl {
        name: name.to_owned(),
        words: words.iter().map(|word| (*word).to_owned()).collect(),
    }
}

fn word(text: &str) -> FieldWord {
    FieldWord::new(text).unwrap()
}

fn in_vocabulary(name: &str) -> WordsAt {
    WordsAt::Vocabulary {
        name: name.to_owned(),
    }
}

/// A field `about` of tags of the vocabulary `named`, in the first book of the fixtures.
fn books_with_tags_of(named: &str) -> Vec<BookSchemaDecl> {
    let mut books = decls();
    books[0].fields.push(FieldEntryDecl {
        name: "about".to_owned(),
        ty: FieldTypeDecl::Tags(named.to_owned()),
        presence: FieldPresence::Optional,
    });
    books
}

#[test]
fn a_word_written_twice_in_a_vocabulary_is_refused() {
    let decl = ShelfDecl {
        vocabularies: vec![vocabulary("topics", &["gate", "ledger", "gate", "gate"])],
        ..ShelfDecl::of_books(decls())
    };
    assert_eq!(
        problems_of(decl),
        [SchemaProblem::RepeatedWord {
            at: in_vocabulary("topics"),
            word: word("gate"),
        }]
    );
}

/// An enum that lists a word twice was read by every release, with the word kept once,
/// so a project that wrote one is still read after an upgrade (REQ-46); only the words
/// of a vocabulary, a form no release wrote, are refused for a repeat.
#[test]
fn a_word_written_twice_in_an_enum_is_kept_once() {
    let mut books = decls();
    books[0].fields.push(FieldEntryDecl {
        name: "mood".to_owned(),
        ty: FieldTypeDecl::Enum(vec!["low".to_owned(), "high".to_owned(), "low".to_owned()]),
        presence: FieldPresence::Optional,
    });
    let schema = Schema::validate(books, &spaces()).expect("a declaration that was read is read");
    let mood = schema
        .book("finding")
        .unwrap()
        .fields()
        .get("mood")
        .unwrap();
    match mood.ty.reading() {
        Reading::Whole(WholeType::Enum(words)) => {
            assert!(words.iter().map(FieldWord::as_str).eq(["high", "low"]));
        }
        other => panic!("an enum is read as a value: {other:?}"),
    }
}

#[test]
fn a_vocabulary_with_no_word_is_refused() {
    let decl = ShelfDecl {
        vocabularies: vec![vocabulary("topics", &[])],
        ..ShelfDecl::of_books(decls())
    };
    assert_eq!(
        problems_of(decl),
        [SchemaProblem::EmptyVocabulary {
            name: "topics".to_owned(),
        }]
    );
}

#[test]
fn a_field_naming_no_vocabulary_is_refused() {
    let decl = ShelfDecl {
        vocabularies: vec![topics()],
        ..ShelfDecl::of_books(books_with_tags_of("subjects"))
    };
    assert_eq!(
        problems_of(decl),
        [SchemaProblem::UnknownVocabulary {
            book: "finding".to_owned(),
            field: "about".to_owned(),
            name: "subjects".to_owned(),
        }]
    );
}

#[test]
fn a_field_naming_a_refused_vocabulary_is_not_told_again() {
    let decl = ShelfDecl {
        vocabularies: vec![vocabulary("topics", &["gate", "gate"])],
        ..ShelfDecl::of_books(books_with_tags_of("topics"))
    };
    // The vocabulary is told once, by its own problem: the field that names it says
    // nothing more.
    assert_eq!(
        problems_of(decl),
        [SchemaProblem::RepeatedWord {
            at: in_vocabulary("topics"),
            word: word("gate"),
        }]
    );
}

#[test]
fn two_vocabularies_of_one_name_are_refused() {
    let decl = ShelfDecl {
        vocabularies: vec![topics(), vocabulary("topics", &["other"])],
        ..ShelfDecl::of_books(decls())
    };
    assert_eq!(
        problems_of(decl),
        [SchemaProblem::DuplicateVocabulary {
            name: VocabularyName::new("topics").unwrap(),
        }]
    );
}

#[test]
fn validate_of_books_alone_knows_no_vocabulary() {
    let problems = Schema::validate(tagged_decls(), &spaces())
        .unwrap_err()
        .into_vec();
    let unknown = |book: &str| SchemaProblem::UnknownVocabulary {
        book: book.to_owned(),
        field: "about".to_owned(),
        name: "topics".to_owned(),
    };
    assert_eq!(problems, [unknown("finding"), unknown("spec")]);
}

#[test]
fn each_type_is_read_as_a_value_or_as_items() {
    for scalar in ScalarType::ALL {
        let expected = match scalar {
            ScalarType::Text => Reading::Whole(WholeType::Text),
            ScalarType::Line => Reading::Whole(WholeType::Line),
            ScalarType::Integer => Reading::Whole(WholeType::Integer),
            ScalarType::Bool => Reading::Whole(WholeType::Bool),
            ScalarType::TextList => Reading::Items(ItemType::Text),
        };
        assert_eq!(FieldType::Scalar(scalar).reading(), expected, "{scalar:?}");
    }
    let schema = tagged_schema();
    let finding = schema.book("finding").unwrap();
    let level = finding.fields().get("level").unwrap();
    match level.ty.reading() {
        Reading::Whole(WholeType::Enum(words)) => {
            assert!(words.iter().map(FieldWord::as_str).eq(["high", "low"]));
        }
        other => panic!("an enum is read as a value: {other:?}"),
    }
    let about = finding.fields().get("about").unwrap();
    match about.ty.reading() {
        Reading::Items(ItemType::Tag(vocabulary)) => {
            assert_eq!(vocabulary.name().as_str(), "topics");
            assert!(
                vocabulary
                    .words()
                    .iter()
                    .map(FieldWord::as_str)
                    .eq(["gate", "ledger", "release"])
            );
        }
        other => panic!("tags are read as items: {other:?}"),
    }
}
