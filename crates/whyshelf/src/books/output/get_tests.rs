//! The answer of `get` as its schema says it: `settled`, the reinterpretations of a
//! document's approvals that are settled, one shape for each word of `how`, and not in
//! the answer of `get --approved`.

use serde_json::Value;

#[test]
fn the_answer_of_get_has_settled_and_that_of_get_approved_has_not() {
    let schemas = super::schemas().unwrap();
    assert!(
        schemas.outputs["get"]["properties"]
            .get("settled")
            .is_some(),
        "{}",
        schemas.outputs["get"]
    );
    let approved = serde_json::to_string(&schemas.outputs["get --approved"]).unwrap();
    assert!(!approved.contains("\"settled\""), "{approved}");
}

#[test]
fn a_settled_record_is_one_of_three_shapes_by_how() {
    let schemas = super::schemas().unwrap();
    let def = &schemas.outputs["get"]["$defs"]["SettledOut"];
    let shapes = def["oneOf"].as_array().unwrap_or_else(|| panic!("{def}"));
    assert_eq!(shapes.len(), 3, "{def}");
    let mut hows = Vec::new();
    for shape in shapes {
        let how = &shape["properties"]["how"];
        let how = how
            .get("const")
            .or_else(|| how["enum"].get(0))
            .and_then(Value::as_str)
            .unwrap_or_else(|| panic!("{shape}"));
        let properties = &shape["properties"];
        let (has, lacks): (&[&str], &[&str]) = match how {
            "superseded" => (&["record", "by"], &["link", "declaration"]),
            "unused" => (&["record"], &["link", "by"]),
            "entry_ignored" => (
                &["record", "declaration", "link", "artifact", "space"],
                &["by"],
            ),
            other => panic!("{other}"),
        };
        for field in has {
            assert!(
                properties.get(*field).is_some(),
                "{how} has {field}: {shape}"
            );
        }
        for field in lacks {
            assert!(
                properties.get(*field).is_none(),
                "{how} has no {field}: {shape}"
            );
        }
        hows.push(how);
    }
    hows.sort_unstable();
    assert_eq!(hows, ["entry_ignored", "superseded", "unused"]);
}
