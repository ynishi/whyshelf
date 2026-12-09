//! The shapes of the domain written as JSON Schema: each arm of a shape, the patterns a
//! text of a form is held to, and a whole file with its title and who writes it.

use std::borrow::Cow;

use serde_json::{Value, json};
use whyshelf_core::domain::hash::ContentHash;
use whyshelf_core::domain::id::EntityId;
use whyshelf_core::domain::shape::{Entry, FileShape, Presence, Shape, Table, TextForm, Writer};
use whyshelf_core::domain::shelf::artifact::ContentAddress;
use whyshelf_core::domain::shelf::ledger::record_shape;

use super::shape::{DIALECT, file_schema, titled};

fn schema_of(shape: Shape) -> Value {
    let file = FileShape {
        writer: Writer::Project,
        shape,
    };
    file_schema(&file, "t")
}

/// A hexadecimal digit, as the patterns write the class.
const HEX: &str = "[0123456789abcdef]";

#[test]
fn a_file_has_its_draft_and_its_title() {
    let schema = schema_of(Shape::Bool);
    assert_eq!(schema["$schema"], DIALECT);
    assert_eq!(schema["title"], "t");
    assert_eq!(schema["type"], "boolean");
    assert!(schema.get("readOnly").is_none());
}

#[test]
fn the_draft_is_the_one_the_declaration_is_made_in() {
    assert_eq!(
        whyshelf_infra::shelf::books::declaration_schema()["$schema"],
        DIALECT
    );
}

#[test]
fn a_declaration_is_given_its_title_and_its_draft() {
    let schema = titled(json!({ "type": "object" }), ".whyshelf/books.toml");
    assert_eq!(schema["title"], ".whyshelf/books.toml");
    assert_eq!(schema["$schema"], DIALECT);
}

#[test]
fn a_file_whyshelf_writes_is_read_only_and_says_so() {
    let file = FileShape {
        writer: Writer::Whyshelf,
        shape: Shape::Bool,
    };
    let schema = file_schema(&file, "t");
    assert_eq!(schema["readOnly"], true);
    assert!(
        schema["description"]
            .as_str()
            .unwrap()
            .contains("a person does not edit"),
        "{schema}"
    );
}

#[test]
fn a_description_the_shape_has_is_kept_for_a_file_whyshelf_writes() {
    let table = Table {
        about: "A map.".to_owned(),
        entries: vec![],
    };
    let file = FileShape {
        writer: Writer::Whyshelf,
        shape: Shape::Table(table),
    };
    assert_eq!(file_schema(&file, "t")["description"], "A map.");
}

#[test]
fn the_simple_shapes_are_written_as_their_types() {
    let cases = [
        (Shape::Bool, json!({ "type": "boolean" })),
        (Shape::Null, json!({ "type": "null" })),
        (
            Shape::IntegerIs(1),
            json!({ "type": "integer", "const": 1 }),
        ),
        (
            Shape::Integer {
                at_least: Some(1),
                at_most: Some(9),
            },
            json!({ "type": "integer", "minimum": 1, "maximum": 9 }),
        ),
        (
            Shape::Integer {
                at_least: None,
                at_most: None,
            },
            json!({ "type": "integer" }),
        ),
        (
            Shape::Words(vec![Cow::Borrowed("low"), Cow::Borrowed("high")]),
            json!({ "type": "string", "enum": ["low", "high"] }),
        ),
        (Shape::Text(TextForm::Any), json!({ "type": "string" })),
    ];
    for (shape, expected) in cases {
        let mut schema = schema_of(shape);
        let map = schema.as_object_mut().unwrap();
        map.remove("$schema");
        map.remove("title");
        assert_eq!(schema, expected);
    }
}

#[test]
fn a_list_has_its_bounds_and_whether_its_items_differ() {
    let list = |at_least, at_most, distinct| Shape::List {
        item: Box::new(Shape::Bool),
        at_least,
        at_most,
        distinct,
    };
    let schema = schema_of(list(1, Some(3), true));
    assert_eq!(schema["type"], "array");
    assert_eq!(schema["items"], json!({ "type": "boolean" }));
    assert_eq!(schema["minItems"], 1);
    assert_eq!(schema["maxItems"], 3);
    assert_eq!(schema["uniqueItems"], true);
    let open = schema_of(list(0, None, false));
    for keyword in ["minItems", "maxItems", "uniqueItems"] {
        assert!(open.get(keyword).is_none(), "{keyword}");
    }
}

#[test]
fn a_table_is_closed_and_needs_the_entries_that_are_required() {
    let entry = |name: &'static str, presence, about: &str| Entry {
        name: Cow::Borrowed(name),
        presence,
        shape: Shape::Bool,
        about: about.to_owned(),
    };
    let schema = schema_of(Shape::Table(Table {
        about: "A map.".to_owned(),
        entries: vec![
            entry("a", Presence::Required, "The a."),
            entry("b", Presence::Optional, ""),
        ],
    }));
    assert_eq!(schema["type"], "object");
    assert_eq!(schema["description"], "A map.");
    assert_eq!(schema["required"], json!(["a"]));
    assert_eq!(schema["additionalProperties"], false);
    assert_eq!(
        schema["properties"]["a"],
        json!({ "type": "boolean", "description": "The a." })
    );
    assert_eq!(schema["properties"]["b"], json!({ "type": "boolean" }));
}

#[test]
fn a_table_with_no_required_entry_has_no_list_of_them() {
    let schema = schema_of(Shape::Table(Table {
        about: String::new(),
        entries: vec![],
    }));
    assert!(schema.get("required").is_none());
    assert!(schema.get("description").is_none());
}

#[test]
fn alternatives_and_their_negation_are_written_with_the_keywords_of_both_drafts() {
    let one_of = schema_of(Shape::OneOf(vec![Shape::Bool, Shape::Null]));
    assert_eq!(
        one_of["oneOf"],
        json!([{ "type": "boolean" }, { "type": "null" }])
    );
    assert!(one_of.get("anyOf").is_none(), "{one_of}");
    let all_of = schema_of(Shape::AllOf(vec![Shape::Bool, Shape::Null]));
    assert_eq!(
        all_of["allOf"],
        json!([{ "type": "boolean" }, { "type": "null" }])
    );
    let not = schema_of(Shape::Not(Box::new(Shape::Bool)));
    assert_eq!(not["not"], json!({ "type": "boolean" }));
}

#[test]
fn a_value_that_says_nothing_is_null_a_blank_text_or_an_empty_list() {
    let schema = schema_of(Shape::Nothing);
    let any = schema["anyOf"].as_array().unwrap();
    assert_eq!(any.len(), 3);
    assert_eq!(any[0], json!({ "type": "null" }));
    assert_eq!(any[2], json!({ "type": "array", "maxItems": 0 }));
    let pattern = any[1]["pattern"].as_str().unwrap();
    assert!(pattern.starts_with("^[\\u0009\\u000a"), "{pattern}");
    assert!(pattern.ends_with("\\u3000]*$"), "{pattern}");
}

#[test]
fn a_text_that_says_something_has_a_character_that_is_not_white_space() {
    let schema = schema_of(Shape::Text(TextForm::NonBlank));
    let pattern = schema["pattern"].as_str().unwrap();
    assert!(pattern.starts_with("[^\\u0009"), "{pattern}");
    assert!(pattern.ends_with("\\u3000]"), "{pattern}");
}

#[test]
fn a_line_is_a_text_that_says_something_with_no_line_break() {
    let schema = schema_of(Shape::Text(TextForm::OneLine));
    assert_eq!(schema["type"], "string");
    let parts = schema["allOf"].as_array().unwrap();
    assert_eq!(parts.len(), 2);
    assert!(parts[0]["pattern"].as_str().unwrap().starts_with("[^"));
    assert_eq!(parts[1]["pattern"], "^[^\\u000a\\u000d]*$");
}

#[test]
fn an_opaque_value_has_no_white_space_and_no_control_character() {
    let schema = schema_of(Shape::Text(TextForm::Opaque));
    let pattern = schema["pattern"].as_str().unwrap();
    assert!(pattern.starts_with("^[^\\u0009"), "{pattern}");
    assert!(
        pattern.ends_with("\\u3000\\u0000-\\u001f\\u007f-\\u009f]+$"),
        "{pattern}"
    );
}

#[test]
fn a_hash_is_the_scheme_and_sixty_four_hexadecimal_digits() {
    let schema = schema_of(Shape::Text(TextForm::Hash));
    assert_eq!(schema["pattern"], format!("^sha256:{HEX}{{64}}$"));
}

#[test]
fn an_identity_is_hyphenated_lowercase_hexadecimal_of_the_version_seven() {
    let schema = schema_of(Shape::Text(TextForm::Id));
    assert_eq!(
        schema["pattern"],
        format!("^{HEX}{{8}}-{HEX}{{4}}-7{HEX}{{3}}-{HEX}{{4}}-{HEX}{{12}}$")
    );
}

/// Whether the schema of a text of `form` takes `text`, as a validator reads it.
fn takes(form: TextForm, text: &str) -> bool {
    jsonschema::draft202012::is_valid(&schema_of(Shape::Text(form)), &json!(text))
}

#[test]
fn the_pattern_of_an_identity_takes_what_the_reader_reads() {
    for text in [
        "01a1c4f0-0000-7000-8000-000000000001",
        "01a1c4f0-0000-4000-8000-000000000001",
        "01A1C4F0-0000-7000-8000-000000000001",
        "01a1c4f0000070008000000000000001",
        "{01a1c4f0-0000-7000-8000-000000000001}",
        "urn:uuid:01a1c4f0-0000-7000-8000-000000000001",
        " 01a1c4f0-0000-7000-8000-000000000001",
        "",
    ] {
        let reader = text.parse::<EntityId>().is_ok();
        assert_eq!(takes(TextForm::Id, text), reader, "{text:?}");
    }
}

#[test]
fn the_pattern_of_an_opaque_value_takes_what_the_reader_reads() {
    for text in [
        "abc",
        "sha256:0f",
        "",
        " ",
        "a b",
        "a\tb",
        "a\nb",
        "a\u{0}b",
        "a\u{7f}b",
        "a\u{85}b",
        "a\u{a0}b",
        "a\u{3000}b",
        "a\u{200b}b",
    ] {
        let reader = ContentAddress::from_validated(text.to_owned()).is_ok();
        assert_eq!(takes(TextForm::Opaque, text), reader, "{text:?}");
    }
}

#[test]
fn the_pattern_of_a_hash_takes_what_the_reader_reads() {
    let digits = "0123456789abcdef".repeat(4);
    for text in [
        format!("sha256:{digits}"),
        format!("sha256:{}", digits.to_uppercase()),
        format!("sha1:{digits}"),
        format!("sha256:{}", &digits[1..]),
        format!("sha256:{digits}0"),
        String::new(),
    ] {
        let reader = text.parse::<ContentHash>().is_ok();
        assert_eq!(takes(TextForm::Hash, &text), reader, "{text:?}");
    }
}

#[test]
fn a_record_is_one_of_its_forms_and_is_read_only() {
    let schema = file_schema(&record_shape(), ".whyshelf/ledger/<id>.json");
    assert_eq!(schema["readOnly"], true);
    assert_eq!(schema["title"], ".whyshelf/ledger/<id>.json");
    let forms = schema["oneOf"].as_array().unwrap();
    assert!(forms.len() > 1);
    for form in forms {
        assert_eq!(form["type"], "object");
        assert_eq!(form["additionalProperties"], false);
        assert!(form["required"].as_array().unwrap().contains(&json!("v")));
    }
}
