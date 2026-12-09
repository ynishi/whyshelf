//! The shape of the front matter of a book: what a file may write for each entry,
//! told from the rules of the readers. The shapes are written out here, entry by entry,
//! so that a change of what a reader takes is a change of this test.

use std::borrow::Cow;

use super::*;
use crate::domain::shape::{Entry as ShapeEntry, Presence, Shape, Table, TextForm};
use crate::domain::shelf::fixtures_tests::schema;

fn book_of<'a>(schema: &'a Schema, name: &str) -> &'a BookSchema {
    schema.book(&BookName::new(name).unwrap()).unwrap()
}

/// The entries of the table the shape of a book is.
fn table_of(shape: Shape) -> Table {
    let Shape::Table(table) = shape else {
        panic!("the front matter of a book is a table: {shape:?}");
    };
    table
}

fn entry<'a>(table: &'a Table, name: &str) -> &'a ShapeEntry {
    table
        .entries
        .iter()
        .find(|entry| entry.name == name)
        .unwrap_or_else(|| panic!("no entry {name}"))
}

fn non_blank() -> Shape {
    Shape::Text(TextForm::NonBlank)
}

/// What a file may write where it may also write nothing.
fn or_nothing(shape: Shape) -> Shape {
    Shape::OneOf(vec![shape, Shape::Nothing])
}

fn list(at_least: usize, at_most: Option<usize>) -> Shape {
    Shape::List {
        item: Box::new(non_blank()),
        at_least,
        at_most,
        distinct: false,
    }
}

#[test]
fn the_front_matter_of_a_book_holds_its_identity_its_key_and_its_declared_entries_in_order() {
    let schema = schema();
    let table = table_of(front_matter_shape(book_of(&schema, "spec")));
    let names: Vec<&str> = table.entries.iter().map(|e| e.name.as_ref()).collect();
    assert_eq!(names, ["id", "key", "title", "grounds", "tests", "code"]);
    assert!(table.about.contains("`spec`"), "{}", table.about);
}

#[test]
fn the_identity_and_the_key_are_always_written() {
    let schema = schema();
    let table = table_of(front_matter_shape(book_of(&schema, "finding")));
    let id = entry(&table, "id");
    assert_eq!(id.presence, Presence::Required);
    assert_eq!(id.shape, Shape::Text(TextForm::Id));
    let key = entry(&table, "key");
    assert_eq!(key.presence, Presence::Required);
    assert_eq!(key.shape, non_blank());
}

#[test]
fn each_type_of_field_has_the_shape_its_reader_takes() {
    let schema = schema();
    let table = table_of(front_matter_shape(book_of(&schema, "finding")));
    let title = entry(&table, "title");
    assert_eq!(title.presence, Presence::Required);
    assert_eq!(title.shape, non_blank());
    let optional = [
        ("note", non_blank()),
        (
            "count",
            Shape::Integer {
                at_least: None,
                at_most: None,
            },
        ),
        ("flag", Shape::Bool),
        ("tags", list(1, None)),
        // The words of an enum are a set to the reader, so the shape lists them in the
        // set's order, not in the order the declaration wrote them (`low`, `high`).
        (
            "level",
            Shape::Words(vec![Cow::Borrowed("high"), Cow::Borrowed("low")]),
        ),
    ];
    for (name, shape) in optional {
        let found = entry(&table, name);
        assert_eq!(found.presence, Presence::Optional, "{name}");
        assert_eq!(found.shape, or_nothing(shape), "{name}");
    }
}

#[test]
fn a_link_is_a_list_of_keys_as_long_as_its_count_admits() {
    let schema = schema();
    let table = table_of(front_matter_shape(book_of(&schema, "spec")));
    for name in ["grounds", "tests", "code"] {
        let link = entry(&table, name);
        assert_eq!(link.presence, Presence::Optional, "{name}");
        // A list that is written holds an item; no item at all is the branch of nothing.
        assert_eq!(link.shape, or_nothing(list(1, None)), "{name}");
        assert!(!link.about.is_empty(), "{name}");
    }
    assert!(entry(&table, "grounds").about.contains("`finding`"));
    assert!(entry(&table, "tests").about.contains("`file`"));
}

#[test]
fn a_link_of_each_count_is_a_list_within_its_bounds_and_nothing_only_where_none_is_admitted() {
    // Each count: the list the reader counts (one item at the fewest, as `Written::of`
    // reads an empty list as nothing), and whether nothing is a branch of its own.
    let cases = [
        (Cardinality::One, list(1, Some(1)), false),
        (Cardinality::Optional, list(1, Some(1)), true),
        (Cardinality::Many, list(1, None), true),
        (Cardinality::AtLeastOne, list(1, None), false),
    ];
    assert_eq!(cases.len(), Cardinality::ALL.len());
    for (cardinality, list, nothing) in cases {
        let expected = if nothing { or_nothing(list) } else { list };
        assert_eq!(rule::link_shape(cardinality), expected, "{cardinality:?}");
        // The branch of nothing is there exactly when the reader takes no item.
        assert_eq!(nothing, cardinality.admits(0), "{cardinality:?}");
    }
}

#[test]
fn no_value_of_a_front_matter_is_taken_by_two_branches_of_an_entry() {
    // Nothing is `null`, a blank text or an empty list: the other branch of an entry
    // that may say nothing takes none of them, so a value is of exactly one branch.
    let schema = schema();
    for book in schema.books().values() {
        let table = table_of(front_matter_shape(book));
        for entry in &table.entries {
            let Shape::OneOf(branches) = &entry.shape else {
                continue;
            };
            assert_eq!(branches.len(), 2, "{}", entry.name);
            assert_eq!(branches[1], Shape::Nothing, "{}", entry.name);
            match &branches[0] {
                Shape::List { at_least, .. } => assert!(*at_least >= 1, "{}", entry.name),
                Shape::Text(form) => assert_ne!(*form, TextForm::Any, "{}", entry.name),
                Shape::Words(words) => {
                    assert!(words.iter().all(|w| !w.trim().is_empty()), "{}", entry.name);
                }
                Shape::Integer { .. } | Shape::Bool => {}
                other => panic!("{}: a branch that may meet nothing: {other:?}", entry.name),
            }
        }
    }
}

#[test]
fn an_entry_may_be_left_out_exactly_when_the_reader_says_it_may() {
    let schema = schema();
    for book in schema.books().values() {
        let table = table_of(front_matter_shape(book));
        for (name, declared, _) in BookRules::of(book).entries.iter() {
            let found = entry(&table, name.as_str());
            let expected = match omission(*declared) {
                Omission::May => Presence::Optional,
                Omission::MustNot => Presence::Required,
            };
            assert_eq!(found.presence, expected, "{} {name}", book.name());
        }
    }
}

#[test]
fn a_front_matter_holds_no_entry_that_is_not_declared() {
    let schema = schema();
    for book in schema.books().values() {
        let table = table_of(front_matter_shape(book));
        // Two entries more than the declared ones: the identity and the key.
        assert_eq!(
            table.entries.len(),
            BookRules::of(book).entries.len() + 2,
            "{}",
            book.name()
        );
    }
}
