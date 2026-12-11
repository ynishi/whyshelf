//! The manifest of this package keeps the shape that lets one package be the library
//! and the command: the bin is built only with the feature `cli`, is not documented
//! apart from the library, and every dependency only the command needs is optional
//! and named by a feature with `dep:`, so that cargo makes no public feature of it.

use std::collections::BTreeSet;
use std::path::Path;

use toml::{Table, Value};
use whyshelf_test_support::read;

fn manifest() -> Table {
    read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"))
        .parse()
        .expect("the manifest is TOML")
}

fn table<'a>(of: &'a Table, key: &str) -> &'a Table {
    of.get(key)
        .and_then(Value::as_table)
        .unwrap_or_else(|| panic!("the manifest has no table {key}"))
}

fn strings(value: &Value) -> Vec<&str> {
    value
        .as_array()
        .expect("a list")
        .iter()
        .map(|item| item.as_str().expect("a string"))
        .collect()
}

fn feature<'a>(manifest: &'a Table, name: &str) -> Vec<&'a str> {
    strings(
        table(manifest, "features")
            .get(name)
            .unwrap_or_else(|| panic!("no feature {name}")),
    )
}

#[test]
fn the_command_is_built_only_with_the_feature_cli_and_is_not_documented_apart() {
    let manifest = manifest();
    let bins = manifest
        .get("bin")
        .and_then(Value::as_array)
        .expect("the manifest has [[bin]]");
    let bin = bins
        .iter()
        .filter_map(Value::as_table)
        .find(|bin| bin.get("name").and_then(Value::as_str) == Some("whyshelf"))
        .expect("a [[bin]] named whyshelf");
    assert_eq!(
        strings(bin.get("required-features").expect("required-features")),
        ["cli"]
    );
    assert_eq!(bin.get("doc").and_then(Value::as_bool), Some(false));
}

#[test]
fn the_command_and_the_adapters_are_on_by_default() {
    let manifest = manifest();
    let default = feature(&manifest, "default");
    assert!(default.contains(&"infra"), "{default:?}");
    assert!(default.contains(&"cli"), "{default:?}");
}

#[test]
fn every_optional_dependency_is_named_by_cli_or_infra_so_that_none_is_a_public_feature() {
    let manifest = manifest();
    let named: BTreeSet<&str> = ["cli", "infra"]
        .into_iter()
        .flat_map(|name| feature(&manifest, name))
        .collect();
    let optional: Vec<&String> = table(&manifest, "dependencies")
        .iter()
        .filter(|(_, spec)| {
            spec.as_table()
                .and_then(|spec| spec.get("optional"))
                .and_then(Value::as_bool)
                == Some(true)
        })
        .map(|(name, _)| name)
        .collect();
    assert!(!optional.is_empty());
    for name in optional {
        assert!(
            named.contains(format!("dep:{name}").as_str()),
            "{name} is optional and no feature of cli or infra names it as dep:{name}, so cargo would make a public feature of it"
        );
    }
}

#[test]
fn the_public_features_are_default_infra_and_cli() {
    let manifest = manifest();
    let features: BTreeSet<&str> = table(&manifest, "features")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(features, BTreeSet::from(["cli", "default", "infra"]));
}
