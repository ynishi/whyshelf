//! The shape of a file, written as a JSON Schema.
//!
//! The domain says what a file may hold as a [`Shape`]; this module writes it in the
//! one format the answers use. Every arm of the shape has one way to be written, and
//! the match over a shape names them all, so a form added to a shape does not build
//! until it is written here.
//!
//! The keywords used are the ones draft 07 and draft 2020-12 share: `$schema`,
//! `title`, `description`, `readOnly`, `type`, `properties`, `required`,
//! `additionalProperties`, `enum`, `const`, `anyOf`, `oneOf`, `allOf`, `not`, `items`,
//! `minItems`, `maxItems`, `uniqueItems`, `minimum`, `maximum` and `pattern`. A
//! pattern writes a character as `\uXXXX`, which both JSON Schema and the regular
//! expressions of an editor read.
//!
//! The alternatives of a shape ([`Shape::OneOf`]) are `oneOf`: the domain makes them
//! so that no value is of two of them (a record's forms differ in their `kind`, and an
//! entry that may say nothing has a branch of nothing that its other branch does not
//! take), so a value is of exactly one. What says nothing ([`Shape::Nothing`]) is
//! `anyOf` of three that never meet: `null`, a blank text and an empty list.

use serde_json::{Map, Value, json};
use whyshelf_core::domain::hash::{HEX_DIGITS, HEX_LEN, SCHEME};
use whyshelf_core::domain::id::{ID_GROUPS, ID_SEPARATOR, ID_VERSION};
use whyshelf_core::domain::nonempty::{CONTROL, LINE_BREAKS, WHITE_SPACE};
use whyshelf_core::domain::shape::{Entry, FileShape, Presence, Shape, Table, TextForm, Writer};

/// The draft of JSON Schema every schema of a file is written in.
pub(super) const DIALECT: &str = "https://json-schema.org/draft/2020-12/schema";

/// What a file that whyshelf writes says about itself in its schema.
const WRITTEN_BY_WHYSHELF: &str = "Written by whyshelf and read back by it; a person does not edit \
     this file. A file with a key, a word, a version or a hash scheme this whyshelf does not \
     know was written by a newer one.";

/// The schema of a whole file, titled `title`, with `$schema` set to [`DIALECT`].
pub(super) fn file_schema(file: &FileShape, title: &str) -> Value {
    let mut schema = match shape_schema(&file.shape) {
        Value::Object(map) => map,
        other => Map::from_iter([("allOf".to_owned(), Value::Array(vec![other]))]),
    };
    schema.insert("$schema".to_owned(), Value::from(DIALECT));
    schema.insert("title".to_owned(), Value::from(title));
    match file.writer {
        Writer::Project => {}
        Writer::Whyshelf => {
            schema.insert("readOnly".to_owned(), Value::Bool(true));
            schema
                .entry("description")
                .or_insert_with(|| Value::from(WRITTEN_BY_WHYSHELF));
        }
    }
    Value::Object(schema)
}

/// The schema of a declaration `schema` already made, with its `title` and `$schema`
/// as the other files have them.
pub(super) fn titled(mut schema: Value, title: &str) -> Value {
    if let Value::Object(map) = &mut schema {
        map.insert("$schema".to_owned(), Value::from(DIALECT));
        map.insert("title".to_owned(), Value::from(title));
    }
    schema
}

/// The schema of a shape: one arm for each.
fn shape_schema(shape: &Shape) -> Value {
    match shape {
        Shape::Text(form) => text_schema(*form),
        Shape::Words(words) => json!({ "type": "string", "enum": words }),
        Shape::Integer { at_least, at_most } => {
            let mut schema = Map::new();
            schema.insert("type".to_owned(), Value::from("integer"));
            if let Some(least) = at_least {
                schema.insert("minimum".to_owned(), Value::from(*least));
            }
            if let Some(most) = at_most {
                schema.insert("maximum".to_owned(), Value::from(*most));
            }
            Value::Object(schema)
        }
        Shape::IntegerIs(number) => json!({ "type": "integer", "const": number }),
        Shape::Bool => json!({ "type": "boolean" }),
        Shape::Null => json!({ "type": "null" }),
        Shape::Nothing => json!({
            "anyOf": [
                { "type": "null" },
                { "type": "string", "pattern": format!("^[{}]*$", class(&WHITE_SPACE)) },
                { "type": "array", "maxItems": 0 },
            ]
        }),
        Shape::List {
            item,
            at_least,
            at_most,
            distinct,
        } => {
            let mut schema = Map::new();
            schema.insert("type".to_owned(), Value::from("array"));
            schema.insert("items".to_owned(), shape_schema(item));
            if *at_least > 0 {
                schema.insert("minItems".to_owned(), Value::from(*at_least));
            }
            if let Some(most) = at_most {
                schema.insert("maxItems".to_owned(), Value::from(*most));
            }
            if *distinct {
                schema.insert("uniqueItems".to_owned(), Value::Bool(true));
            }
            Value::Object(schema)
        }
        Shape::Table(table) => table_schema(table),
        Shape::OneOf(shapes) => json!({ "oneOf": all_of(shapes) }),
        Shape::Not(shape) => json!({ "not": shape_schema(shape) }),
        Shape::AllOf(shapes) => json!({ "allOf": all_of(shapes) }),
    }
}

/// The schemas of the shapes, in order.
fn all_of(shapes: &[Shape]) -> Vec<Value> {
    shapes.iter().map(shape_schema).collect()
}

/// The schema of a map: its entries by name, the ones it needs, and no other.
fn table_schema(table: &Table) -> Value {
    let mut properties = Map::new();
    let mut required = Vec::new();
    for Entry {
        name,
        presence,
        shape,
        about,
    } in &table.entries
    {
        let mut schema = shape_schema(shape);
        if !about.is_empty()
            && let Value::Object(map) = &mut schema
        {
            map.insert("description".to_owned(), Value::from(about.as_str()));
        }
        properties.insert(name.to_string(), schema);
        match presence {
            Presence::Required => required.push(Value::from(name.as_ref())),
            Presence::Optional => {}
        }
    }
    let mut schema = Map::new();
    schema.insert("type".to_owned(), Value::from("object"));
    if !table.about.is_empty() {
        schema.insert("description".to_owned(), Value::from(table.about.as_str()));
    }
    schema.insert("properties".to_owned(), Value::Object(properties));
    if !required.is_empty() {
        schema.insert("required".to_owned(), Value::Array(required));
    }
    schema.insert("additionalProperties".to_owned(), Value::Bool(false));
    Value::Object(schema)
}

/// The schema of a text of a form: one arm for each.
fn text_schema(form: TextForm) -> Value {
    match form {
        TextForm::Any => json!({ "type": "string" }),
        TextForm::NonBlank => json!({ "type": "string", "pattern": non_blank() }),
        TextForm::OneLine => json!({
            "type": "string",
            "allOf": [
                { "pattern": non_blank() },
                { "pattern": format!("^[^{}]*$", class(&LINE_BREAKS)) },
            ]
        }),
        TextForm::Opaque => json!({
            "type": "string",
            "pattern": format!("^[^{}{}]+$", class(&WHITE_SPACE), control()),
        }),
        TextForm::Id => json!({ "type": "string", "pattern": id() }),
        TextForm::Hash => json!({ "type": "string", "pattern": hash() }),
    }
}

/// A pattern for a text with a character that is not white space.
fn non_blank() -> String {
    format!("[^{}]", class(&WHITE_SPACE))
}

/// The characters, each as `\uXXXX`, to go in the brackets of a character class.
fn class(chars: &[char]) -> String {
    chars.iter().map(|c| escaped(*c)).collect()
}

/// The control characters, as the ranges of a character class.
fn control() -> String {
    CONTROL
        .iter()
        .map(|range| format!("{}-{}", escaped(*range.start()), escaped(*range.end())))
        .collect()
}

/// A character as `\uXXXX`.
fn escaped(c: char) -> String {
    format!("\\u{:04x}", u32::from(c))
}

/// A pattern for a content hash: the scheme and the hexadecimal digits of its length.
fn hash() -> String {
    format!("^{}[{}]{{{HEX_LEN}}}$", literal(SCHEME), hex_digits())
}

/// A pattern for an identifier: groups of hexadecimal digits of the lengths of
/// `ID_GROUPS`, the third starting with the digit of its version.
fn id() -> String {
    let digits = hex_digits();
    let version = u32::try_from(ID_VERSION)
        .ok()
        .and_then(|version| char::from_digit(version, 16))
        .map(String::from)
        .unwrap_or_default();
    let groups: Vec<String> = ID_GROUPS
        .iter()
        .enumerate()
        .map(|(at, len)| {
            if at == 2 {
                format!("{version}[{digits}]{{{}}}", len - version.len().min(*len))
            } else {
                format!("[{digits}]{{{len}}}")
            }
        })
        .collect();
    format!("^{}$", groups.join(&literal(&ID_SEPARATOR.to_string())))
}

/// The hexadecimal digits a written hash and identifier use.
fn hex_digits() -> String {
    HEX_DIGITS.iter().map(|digit| char::from(*digit)).collect()
}

/// A text as a pattern that matches it and nothing else.
fn literal(text: &str) -> String {
    text.chars()
        .map(|c| {
            if "\\.+*?()|[]{}^$".contains(c) {
                format!("\\{c}")
            } else {
                c.to_string()
            }
        })
        .collect()
}
