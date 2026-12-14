//! The schema of the declaration, held against what the reader takes: the words of a
//! field are the words of the type the domain reads, a time is a text of a format of
//! each form a time may be typed in, and no name of a type of this module is in it.

use serde_json::{Value, json};
use whyshelf_core::domain::shelf::artifact::ComparisonKind;
use whyshelf_core::domain::shelf::schema::{
    ArtifactPropagation, Cardinality, CheckedNotice, CoverSeverity, FaultSeverity, KeyWord,
    Propagation, ScalarType, UnmetDecl, WithoutFrontMatter, Words,
};

use super::super::system::TimeError;
use super::*;

fn schema() -> Value {
    declaration_schema()
}

/// The words of a type, as its `all` and `word` give them.
fn words<T: Words>() -> Vec<String> {
    T::all()
        .iter()
        .map(|value| value.word().to_owned())
        .collect()
}

/// The `enum` the schema holds at the pointer.
fn enum_at(schema: &Value, pointer: &str) -> Vec<String> {
    schema
        .pointer(pointer)
        .and_then(Value::as_array)
        .unwrap_or_else(|| panic!("no list at {pointer}: {schema}"))
        .iter()
        .map(|word| word.as_str().expect("a word").to_owned())
        .collect()
}

#[test]
fn the_schema_is_of_draft_2020_12_and_names_no_type_of_this_module() {
    let schema = schema();
    assert_eq!(
        schema["$schema"],
        "https://json-schema.org/draft/2020-12/schema"
    );
    let defs: Vec<&String> = schema["$defs"].as_object().unwrap().keys().collect();
    assert!(!defs.iter().any(|name| name.ends_with("Dto")), "{defs:?}");
    let expected = [
        "Book",
        "Check",
        "Cover",
        "CoverParts",
        "CoverSelection",
        "Defaults",
        "Field",
        "FieldEnum",
        "FieldTags",
        "FieldType",
        "Group",
        "Key",
        "KeyPrefix",
        "Link",
        "Member",
        "MemberSpan",
        "Preset",
        "Rule",
        "SpaceSays",
        "Unmet",
        "Vocabulary",
    ];
    let mut listed: Vec<&str> = defs.iter().map(|name| name.as_str()).collect();
    listed.sort_unstable();
    assert_eq!(listed, expected);
}

#[test]
fn the_declaration_holds_the_keys_the_reader_takes_and_no_other() {
    let schema = schema();
    let mut keys: Vec<&String> = schema["properties"].as_object().unwrap().keys().collect();
    keys.sort();
    assert_eq!(
        keys,
        [
            "book",
            "check",
            "decide",
            "defaults",
            "group",
            "preset",
            "space",
            "vocabulary"
        ]
    );
    assert_eq!(schema["additionalProperties"], false);
    assert_eq!(
        schema["properties"]["book"]["items"]["$ref"],
        "#/$defs/Book"
    );
}

#[test]
fn every_table_of_the_declaration_refuses_a_key_it_does_not_name() {
    let schema = schema();
    for (name, def) in schema["$defs"].as_object().unwrap() {
        // A table is closed; an alternative of tables (`Key`, `Member`...) is not one.
        if def.get("properties").is_some() {
            assert_eq!(def["additionalProperties"], false, "{name}");
        }
    }
}

#[test]
fn the_words_of_a_field_are_the_words_of_the_type_the_domain_reads() {
    let schema = schema();
    let cases = [
        (
            "/$defs/Book/properties/without_front_matter/enum",
            words::<WithoutFrontMatter>(),
        ),
        ("/$defs/Key/anyOf/1/enum", words::<KeyWord>()),
        ("/$defs/FieldType/anyOf/0/enum", words::<ScalarType>()),
        ("/$defs/Link/properties/count/enum", words::<Cardinality>()),
        ("/$defs/Link/properties/means/enum", words::<Propagation>()),
        (
            "/$defs/Link/properties/compare/enum",
            words::<ComparisonKind>(),
        ),
        (
            "/$defs/Preset/properties/compare/enum",
            words::<ComparisonKind>(),
        ),
        (
            "/$defs/Preset/properties/means/enum",
            words::<ArtifactPropagation>(),
        ),
        ("/$defs/Cover/anyOf/1/enum", words::<CoverSeverity>()),
        (
            "/$defs/CoverSelection/properties/strength/enum",
            words::<CoverSeverity>(),
        ),
        (
            "/$defs/Check/properties/absent/enum",
            words::<FaultSeverity>(),
        ),
        (
            "/$defs/Unmet/properties/strength/enum",
            words::<FaultSeverity>(),
        ),
    ];
    for (pointer, expected) in cases {
        assert_eq!(enum_at(&schema, pointer), expected, "{pointer}");
    }
}

#[test]
fn a_link_to_artifacts_means_depends_or_informs() {
    let schema = schema();
    let link = &schema["$defs"]["Link"];
    assert_eq!(link["if"]["properties"]["target"]["const"], ARTIFACT_TARGET);
    assert_eq!(link["if"]["required"], json!(["target"]));
    assert_eq!(
        enum_at(&schema, "/$defs/Link/then/properties/means/enum"),
        words::<ArtifactPropagation>()
    );
}

#[test]
fn a_time_is_a_text_of_a_format_of_each_form_it_may_be_typed_in() {
    let schema = schema();
    let formats: Vec<&str> = TimeForm::ALL
        .iter()
        .map(|form| form.rule().format)
        .collect();
    assert_eq!(formats, ["date-time", "date"]);
    for pointer in [
        "/$defs/Rule/properties/since",
        "/$defs/MemberSpan/properties/from",
        "/$defs/MemberSpan/properties/until",
    ] {
        let time = schema.pointer(pointer).unwrap();
        assert_eq!(time["type"], "string", "{pointer}");
        let listed: Vec<&str> = time["anyOf"]
            .as_array()
            .unwrap()
            .iter()
            .map(|form| form["format"].as_str().unwrap())
            .collect();
        assert_eq!(listed, formats, "{pointer}");
    }
}

#[test]
fn a_time_typed_in_either_form_is_read_and_another_is_refused() {
    let at = |text: &str| parse_time(text).map(|at| at.millis());
    let read = |text: &str| at(text).unwrap_or_else(|e| panic!("{text:?}: {e}"));
    assert_eq!(read("2026-12-31T00:00:00Z"), read("2026-12-31"));
    assert_eq!(
        read("2026-12-31T09:00:00+09:00"),
        read("2026-12-31T00:00:00Z"),
        "an offset decides"
    );
    assert!(matches!(at("2026-02-30"), Err(TimeError::NoDay(_))));
    for unreadable in ["2026-12-31T23:59:00", "20261231", "", "tomorrow"] {
        assert!(
            matches!(at(unreadable), Err(TimeError::Unreadable(_))),
            "{unreadable:?}"
        );
    }
}

#[test]
fn the_order_of_the_forms_of_a_time_is_the_order_they_are_tried() {
    assert_eq!(TimeForm::ALL, [TimeForm::DateTime, TimeForm::Date]);
}

#[test]
fn the_strength_of_a_notice_of_check_is_read_as_written_and_another_key_is_refused() {
    let read = parse("[check]\nabsent = \"error\"\n").expect("a declaration");
    assert_eq!(read.check.absent.as_deref(), Some("error"));
    // A word that is no strength reaches the domain as written: it is its problem.
    let read = parse("[check]\nabsent = \"fatal\"\n").expect("a declaration");
    assert_eq!(read.check.absent.as_deref(), Some("fatal"));
    assert_eq!(
        parse("[check]\n").expect("a declaration").check.absent,
        None
    );
    assert_eq!(parse("").expect("a declaration").check.absent, None);
    assert!(parse("[check]\nunknown = \"error\"\n").is_err());
}

#[test]
fn unmet_in_check_is_read_as_written_and_a_word_alone_or_another_key_is_refused() {
    let read =
        parse("[check]\nunmet = { candidates = 5, field = \"unrelated\", strength = \"error\" }\n")
            .expect("a declaration");
    assert_eq!(
        read.check.unmet,
        Some(UnmetDecl {
            candidates: 5,
            field: "unrelated".to_owned(),
            strength: Some("error".to_owned()),
        })
    );
    // A number below 1 and a name that is none reach the domain as written.
    let read =
        parse("[check]\nunmet = { candidates = 0, field = \"No Name\" }\n").expect("a declaration");
    assert_eq!(
        read.check.unmet,
        Some(UnmetDecl {
            candidates: 0,
            field: "No Name".to_owned(),
            strength: None,
        })
    );
    assert_eq!(parse("[check]\n").expect("a declaration").check.unmet, None);
    // A word alone is no table, and neither is a table that lacks a key or has another.
    assert!(parse("[check]\nunmet = \"error\"\n").is_err());
    assert!(parse("[check]\nunmet = { field = \"unrelated\" }\n").is_err());
    assert!(parse("[check]\nunmet = { candidates = 5 }\n").is_err());
    assert!(parse("[check]\nunmet = { candidates = 5, field = \"x\", more = 1 }\n").is_err());
}

#[test]
fn the_keys_of_check_are_the_words_of_the_notices_the_domain_takes() {
    let schema = schema();
    let mut keys: Vec<String> = schema["$defs"]["Check"]["properties"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    keys.sort();
    let mut notices = words::<CheckedNotice>();
    notices.sort();
    assert_eq!(keys, notices);
}

#[test]
fn a_number_of_approvals_is_a_whole_number_with_no_format() {
    let schema = schema();
    let approvals = &schema["$defs"]["Rule"]["properties"]["approvals"];
    assert_eq!(approvals["type"], "integer");
    assert!(approvals.get("format").is_none(), "{approvals}");
}

#[test]
fn the_number_of_candidates_of_unmet_is_a_whole_number_with_no_format() {
    let schema = schema();
    let candidates = &schema["$defs"]["Unmet"]["properties"]["candidates"];
    assert_eq!(candidates["type"], "integer");
    assert!(candidates.get("format").is_none(), "{candidates}");
    let required = schema["$defs"]["Unmet"]["required"].as_array().unwrap();
    assert!(required.contains(&json!("candidates")), "{required:?}");
    assert!(required.contains(&json!("field")), "{required:?}");
    assert!(!required.contains(&json!("strength")), "{required:?}");
}

/// Every `type` and every alternative the schema holds, as the text of a type.
fn kinds(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (name, inner) in map {
                match (name.as_str(), inner) {
                    // A key named `type` is a field of the declaration, not a keyword.
                    ("type", Value::String(kind)) => out.push(kind.clone()),
                    ("type", Value::Array(many)) => {
                        out.extend(many.iter().filter_map(Value::as_str).map(str::to_owned));
                    }
                    _ => {}
                }
                kinds(inner, out);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| kinds(item, out)),
        _ => {}
    }
}

/// Whether a `null` is anywhere in the value.
fn holds_null(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Object(map) => map.values().any(holds_null),
        Value::Array(items) => items.iter().any(holds_null),
        _ => false,
    }
}

#[test]
fn the_schema_takes_no_null_for_toml_has_none_and_the_reader_takes_none() {
    let schema = schema();
    let mut found = Vec::new();
    kinds(&schema, &mut found);
    assert!(!found.is_empty());
    assert!(!found.iter().any(|kind| kind == "null"), "{found:?}");
    // Nor a `null` as a value: no `null` among the words of a field, and no default of
    // `null` for an entry that may be left out.
    assert!(!holds_null(&schema), "{schema}");
    // An entry that may be left out is not one that is `null`.
    assert_eq!(
        schema["$defs"]["Book"]["properties"]["include"]["items"]["type"],
        "string"
    );
    assert_eq!(
        schema["$defs"]["Book"]["properties"]["description"]["type"],
        "string"
    );
    assert!(
        !schema["$defs"]["Book"]["required"]
            .as_array()
            .unwrap()
            .iter()
            .any(|name| name == "description")
    );
}

#[test]
fn what_the_reader_needs_the_schema_requires() {
    let schema = schema();
    let required = |def: &str| -> Vec<String> {
        let mut names: Vec<String> = schema["$defs"][def]["required"]
            .as_array()
            .unwrap_or_else(|| panic!("{def} requires nothing"))
            .iter()
            .map(|name| name.as_str().unwrap().to_owned())
            .collect();
        names.sort();
        names
    };
    assert_eq!(required("Book"), ["dir", "key", "name"]);
    assert_eq!(required("Field"), ["name", "type"]);
    assert_eq!(required("Link"), ["name", "target"]);
    assert_eq!(required("Preset"), ["name"]);
    assert_eq!(required("Group"), ["members", "name"]);
}
