//! The one place a JSON Schema is run against a value: the tests that hold a file to the
//! schema of its shape call these and nothing of the validator's own.

// Each test file that includes this module uses only some of it.
#![allow(dead_code)]

use jsonschema::ValidationError;
use jsonschema::error::ValidationErrorKind;
use serde_json::Value;

/// A schema, compiled for draft 2020-12 with the formats checked.
pub(crate) struct Compiled(jsonschema::Validator);

/// Compile `schema`: draft 2020-12, where `format` is checked and not only noted.
pub(crate) fn compile(schema: &Value) -> Compiled {
    let validator = jsonschema::draft202012::options()
        .should_validate_formats(true)
        .build(schema)
        .unwrap_or_else(|error| panic!("the schema does not compile: {error}"));
    Compiled(validator)
}

impl Compiled {
    /// Whether the schema takes the instance.
    pub(crate) fn accepts(&self, instance: &Value) -> bool {
        self.0.is_valid(instance)
    }

    /// Where the schema refuses the instance, each place a JSON Pointer into it, in
    /// order and once each; none when it is taken.
    ///
    /// The place of a key a table does not name is that key under the table. Where
    /// none of several shapes takes a value, the places are those of the shapes that
    /// went deepest into it before they refused: a table of a mistyped word is refused
    /// at the word, not where the alternatives began.
    pub(crate) fn places(&self, instance: &Value) -> Vec<String> {
        let mut places = Vec::new();
        for error in self.0.iter_errors(instance) {
            for place in places_of(&error) {
                if !places.contains(&place) {
                    places.push(place);
                }
            }
        }
        places
    }
}

/// The places one error refuses at (see [`Compiled::places`]).
fn places_of(error: &ValidationError<'_>) -> Vec<String> {
    let at = error.instance_path().as_str();
    match error.kind() {
        ValidationErrorKind::AdditionalProperties { unexpected } => unexpected
            .iter()
            .map(|key| format!("{at}/{}", key.replace('~', "~0").replace('/', "~1")))
            .collect(),
        ValidationErrorKind::AnyOf { context } | ValidationErrorKind::OneOfNotValid { context }
            if !context.is_empty() =>
        {
            let inner: Vec<String> = context.iter().flatten().flat_map(places_of).collect();
            let deepest = inner
                .iter()
                .map(|place| depth(place.as_str()))
                .max()
                .unwrap_or(0);
            if deepest <= depth(at) {
                return vec![at.to_owned()];
            }
            let mut places: Vec<String> = Vec::new();
            for place in inner {
                if depth(&place) == deepest && !places.contains(&place) {
                    places.push(place);
                }
            }
            places
        }
        _ => vec![at.to_owned()],
    }
}

/// How many steps a JSON Pointer takes into a value.
fn depth(pointer: &str) -> usize {
    pointer.matches('/').count()
}

/// Whether `schema` takes `instance`.
pub(crate) fn accepts(schema: &Value, instance: &Value) -> bool {
    compile(schema).accepts(instance)
}
