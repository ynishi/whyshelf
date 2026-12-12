//! The answer of `judge reinterpret` as its schema says it: the fields it always had,
//! the ones added beside them, and each sum of it (a pin raised, what an artifact's
//! hash comes to, a pin left stale) one shape for each word of its tag, with the
//! fields of that word only.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

/// The shapes of the sum `name` of `schema`, each by the word of its tag `tag`, with the
/// fields it has beside the tag.
fn shapes(schema: &Value, name: &str, tag: &str) -> BTreeMap<String, BTreeSet<String>> {
    let def = &schema["$defs"][name];
    let one_of = def["oneOf"]
        .as_array()
        .unwrap_or_else(|| panic!("{name}: {def}"));
    one_of
        .iter()
        .map(|shape| {
            let tagged = &shape["properties"][tag];
            let word = tagged
                .get("const")
                .or_else(|| tagged["enum"].get(0))
                .and_then(Value::as_str)
                .unwrap_or_else(|| panic!("{name}: {shape}"))
                .to_owned();
            let fields = shape["properties"]
                .as_object()
                .unwrap_or_else(|| panic!("{name}: {shape}"))
                .keys()
                .filter(|key| key.as_str() != tag)
                .cloned()
                .collect();
            (word, fields)
        })
        .collect()
}

fn set(fields: &[&str]) -> BTreeSet<String> {
    fields.iter().map(|field| (*field).to_owned()).collect()
}

fn reinterpret() -> Value {
    super::schemas().unwrap().outputs["judge reinterpret"].clone()
}

#[test]
fn the_answer_of_judge_reinterpret_keeps_its_fields_and_adds_the_new_ones() {
    let text = serde_json::to_string(&reinterpret()).unwrap();
    for field in [
        // Added.
        "mode",
        "kept_stale",
        "raised",
        "hashes_record",
        // As they were.
        "reinterpreted",
        "doc",
        "approval",
        "pins",
        "record",
    ] {
        assert!(text.contains(&format!("\"{field}\"")), "{field}");
    }
    for word in ["written", "dry_run"] {
        assert!(text.contains(&format!("\"{word}\"")), "{word}");
    }
}

#[test]
fn a_raised_pin_is_one_of_three_shapes_by_kind() {
    let shapes = shapes(&reinterpret(), "RaisedOut", "kind");
    assert_eq!(
        shapes,
        BTreeMap::from([
            ("own".to_owned(), set(&["why"])),
            ("upstream".to_owned(), set(&["link", "target", "why"])),
            (
                "artifact".to_owned(),
                set(&["link", "artifact", "space", "raise"])
            ),
        ])
    );
}

#[test]
fn what_an_artifact_hash_comes_to_is_one_of_three_shapes_by_why() {
    let shapes = shapes(&reinterpret(), "ArtifactRaiseOut", "why");
    assert_eq!(
        shapes,
        BTreeMap::from([
            ("same".to_owned(), set(&[])),
            ("same_under_earlier".to_owned(), set(&["version", "hash"])),
            (
                "kept_meaning_under_earlier".to_owned(),
                set(&["version", "hash", "declared"])
            ),
        ])
    );
}

#[test]
fn a_pin_left_stale_is_one_of_six_shapes_by_why_and_two_say_a_reason() {
    let shapes = shapes(&reinterpret(), "KeptStaleOut", "why");
    let common = ["approval", "doc", "link", "artifact", "space", "from"];
    let with_reason: Vec<&str> = common.iter().copied().chain(["reason"]).collect();
    let mut expected = BTreeMap::new();
    for word in [
        "earlier_differs",
        "earlier_absent",
        "not_kept",
        "comparison_changed",
    ] {
        expected.insert(word.to_owned(), set(&common));
    }
    for word in ["earlier_untold", "untold_now"] {
        expected.insert(word.to_owned(), set(&with_reason));
    }
    assert_eq!(shapes, expected);
}
