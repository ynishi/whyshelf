//! The words of the gate's answers (DEC-130, DEC-131, DEC-132): the strengths of a
//! cover and of a fault in one vocabulary from serde renames, `counts` as one tagged
//! sum whose other variant's field is absent, the entries of `check.unresolved` and
//! `health.book_dirs`, and what the version control leaves out (`ignored`), one of two
//! shapes by `why`.

use serde_json::{Value, json};
use whyshelf_core::domain::shelf::build::DirAbsent;
use whyshelf_core::domain::shelf::freshness::{LinkFaultCount, RowTeller};
use whyshelf_core::domain::shelf::ledger::NotStanding;
use whyshelf_core::domain::shelf::schema::{CoverSeverity, FaultSeverity};

use super::cause::{AsideOut, CountOut, RowTellerOut, SeverityOut};
use super::check::{
    AskedKindOut, AskedOut, BeyondLinkOut, IgnoredFaultOut, LinkLeadsOut, PartOut, RuleOut,
    UnresolvedWhyOut,
};
use super::doc::DirWhyOut;

fn word<T: serde::Serialize>(value: T) -> Value {
    serde_json::to_value(value).unwrap()
}

#[test]
fn the_strengths_of_a_cover_and_of_a_fault_are_one_vocabulary_from_serde_renames() {
    assert_eq!(word(SeverityOut::from(CoverSeverity::Warn)), "warn");
    assert_eq!(word(SeverityOut::from(CoverSeverity::Error)), "error");
    assert_eq!(word(SeverityOut::from(FaultSeverity::Warn)), "warn");
    assert_eq!(word(SeverityOut::from(FaultSeverity::Error)), "error");
}

#[test]
fn counts_is_one_tagged_sum_and_the_field_of_the_other_variant_is_absent() {
    let fails = word(CountOut::from(&LinkFaultCount::Fails(FaultSeverity::Error)));
    assert_eq!(fails, json!({"counts": "fails", "severity": "error"}));
    for (status, aside) in [
        (NotStanding::Denied, "denied"),
        (NotStanding::Deprecated, "deprecated"),
        (NotStanding::Retired, "retired"),
    ] {
        let set_aside = word(CountOut::from(&LinkFaultCount::Aside(status)));
        assert_eq!(set_aside, json!({"counts": "aside", "aside": aside}));
        assert!(set_aside.get("severity").is_none(), "absent, not null");
    }
    assert!(fails.get("aside").is_none(), "absent, not null");
    assert_eq!(word(AsideOut::from(NotStanding::Retired)), "retired");
}

#[test]
fn a_notice_carries_a_cover_severity_or_the_count_of_a_link_and_never_both() {
    use super::cause::NoticeCount;
    // Another kind of notice: its `severity` as before, null when none.
    assert_eq!(word(NoticeCount::cover(None)), json!({"severity": null}));
    assert_eq!(
        word(NoticeCount::cover(Some(SeverityOut::Warn))),
        json!({"severity": "warn"})
    );
    // A link that cannot be followed: the one count, with the field of the other absent.
    assert_eq!(
        word(NoticeCount::from(&LinkFaultCount::Fails(
            FaultSeverity::Error
        ))),
        json!({"counts": "fails", "severity": "error"})
    );
    assert_eq!(
        word(NoticeCount::from(&LinkFaultCount::Aside(
            NotStanding::Denied
        ))),
        json!({"counts": "aside", "aside": "denied"})
    );
}

#[test]
fn the_words_of_where_a_row_says_a_fault_and_why_it_cannot_be_followed() {
    assert_eq!(word(RowTellerOut::from(RowTeller::Notice)), "notice");
    assert_eq!(word(RowTellerOut::from(RowTeller::Cause)), "cause");
    for (why, text) in [
        (UnresolvedWhyOut::Malformed, "malformed"),
        (UnresolvedWhyOut::Missing, "missing"),
        (UnresolvedWhyOut::Ambiguous, "ambiguous"),
        (UnresolvedWhyOut::NoIdentity, "no_identity"),
        (UnresolvedWhyOut::TargetInvalid, "target_invalid"),
        (UnresolvedWhyOut::NoBookDir, "no_book_dir"),
    ] {
        assert_eq!(word(why), text);
    }
    assert_eq!(word(DirWhyOut::from(DirAbsent::Missing)), "missing");
    assert_eq!(
        word(DirWhyOut::from(DirAbsent::NotADirectory)),
        "not_a_directory"
    );
}

#[test]
fn the_schema_of_check_has_the_new_fields_and_the_two_variants_of_counts() {
    let schemas = super::schemas().unwrap();
    let check = serde_json::to_string(&schemas.outputs["check"]).unwrap();
    for field in [
        "unresolved",
        "told_by",
        "counts",
        "severity",
        "aside",
        "book_dirs",
    ] {
        assert!(check.contains(&format!("\"{field}\"")), "{field}");
    }
    for word in ["fails", "aside", "no_book_dir", "not_a_directory"] {
        assert!(check.contains(&format!("\"{word}\"")), "{word}");
    }
}

#[test]
fn the_schema_of_check_and_init_has_ignored() {
    let schemas = super::schemas().unwrap();
    for command in ["check", "init"] {
        let schema = &schemas.outputs[command];
        assert!(
            schema["properties"].get("ignored").is_some(),
            "{command}: {schema}"
        );
        let text = serde_json::to_string(schema).unwrap();
        for word in [
            "asked",
            "not_a_repository",
            "no_git",
            "ignored",
            "beyond_link",
            "declaration",
            "new_records",
            "record",
            "outside",
            "nowhere",
        ] {
            assert!(text.contains(&format!("\"{word}\"")), "{command}: {word}");
        }
    }
    let init = &schemas.outputs["init"]["properties"];
    for field in ["commit", "ledger"] {
        assert!(init.get(field).is_some(), "{field}");
    }
}

#[test]
fn a_fault_entry_is_one_of_two_shapes_by_why() {
    let schemas = super::schemas().unwrap();
    let fault = &schemas.outputs["check"]["$defs"]["IgnoredFaultOut"];
    let shapes = fault["oneOf"]
        .as_array()
        .unwrap_or_else(|| panic!("{fault}"));
    assert_eq!(shapes.len(), 2, "{fault}");
    let mut tags = Vec::new();
    for shape in shapes {
        let why = &shape["properties"]["why"];
        let tag = why
            .get("const")
            .or_else(|| why["enum"].get(0))
            .and_then(Value::as_str)
            .unwrap_or_else(|| panic!("{shape}"));
        let required: Vec<&str> = shape["required"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        let (has, lacks) = match tag {
            "ignored" => ("rule", "link"),
            "beyond_link" => ("link", "rule"),
            other => panic!("{other}"),
        };
        assert!(required.contains(&has), "{shape}");
        assert!(shape["properties"].get(lacks).is_none(), "{shape}");
        tags.push(tag);
    }
    tags.sort_unstable();
    assert_eq!(tags, ["beyond_link", "ignored"]);

    let ignored = word(IgnoredFaultOut::Ignored {
        part: PartOut::Declaration,
        asked: vec![AskedOut {
            kind: AskedKindOut::Declaration,
            path: ".whyshelf/books.toml".to_owned(),
            at: None,
        }],
        rule: RuleOut {
            file: ".gitignore".to_owned(),
            line: 1,
            pattern: ".whyshelf/".to_owned(),
        },
        detail: "d".to_owned(),
    });
    assert_eq!(
        ignored,
        json!({
            "why": "ignored",
            "part": "declaration",
            "asked": [{"kind": "declaration", "path": ".whyshelf/books.toml"}],
            "rule": {"file": ".gitignore", "line": 1, "pattern": ".whyshelf/"},
            "detail": "d"
        })
    );
    let beyond = word(IgnoredFaultOut::BeyondLink {
        part: PartOut::Ledger,
        asked: vec![AskedOut {
            kind: AskedKindOut::NewRecords,
            path: ".whyshelf/ledger".to_owned(),
            at: Some("conf/ws/ledger".to_owned()),
        }],
        link: BeyondLinkOut {
            path: ".whyshelf".to_owned(),
            leads: LinkLeadsOut::Outside,
        },
        detail: "d".to_owned(),
    });
    assert_eq!(
        beyond,
        json!({
            "why": "beyond_link",
            "part": "ledger",
            "asked": [{"kind": "new_records", "path": ".whyshelf/ledger", "at": "conf/ws/ledger"}],
            "link": {"path": ".whyshelf", "leads": "outside"},
            "detail": "d"
        })
    );
}
