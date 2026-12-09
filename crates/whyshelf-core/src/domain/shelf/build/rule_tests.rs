//! Tests of the rules of the entries: whether a file may leave an entry out, what the rule
//! of a field or a link tells when it is left out or says nothing, which book a file is
//! under, and what the rules of a book hold.
//!
//! These are characterization tests: they pin the judgement of `omission` against the
//! tables written out here, and that every rule asks it. They are not the source of it:
//! that is the code of the build.

use super::rule::{entry_rule, link_rule};
use super::*;
use crate::domain::shelf::fixtures_tests::{decls, file_space, path, schema, spaces};

fn book_of<'a>(schema: &'a Schema, name: &str) -> &'a BookSchema {
    schema.book(&BookName::new(name).unwrap()).unwrap()
}

/// The fixtures with the link `name` counting `cardinality`.
fn schema_with_link(name: &str, cardinality: Cardinality) -> Schema {
    let mut decls = decls();
    for decl in &mut decls {
        for link in &mut decl.links {
            if link.name == name {
                link.cardinality = cardinality;
            }
        }
    }
    Schema::validate(decls, &spaces()).unwrap()
}

/// Whether each count admits none of the items of a link.
const ADMITS_NONE: [(Cardinality, bool); 4] = [
    (Cardinality::One, false),
    (Cardinality::Optional, true),
    (Cardinality::Many, true),
    (Cardinality::AtLeastOne, false),
];

/// A link into a book and a link to artifacts, with the book that declares each.
const LINKS: [(&str, &str); 2] = [("base", "finding"), ("tests", "spec")];

fn omission_of(schema: &Schema, book: &str, name: &str) -> Option<Omission> {
    book_of(schema, book)
        .entry(name)
        .map(|(_, entry)| omission(entry))
}

#[test]
fn a_field_may_be_left_out_exactly_when_it_is_optional() {
    let schema = schema();
    assert_eq!(
        omission_of(&schema, "finding", "title"),
        Some(Omission::MustNot)
    );
    for name in ["note", "count", "flag", "tags", "level"] {
        assert_eq!(
            omission_of(&schema, "finding", name),
            Some(Omission::May),
            "{name}"
        );
    }
    assert_eq!(omission_of(&schema, "finding", "nothing"), None);
}

#[test]
fn a_link_may_be_left_out_exactly_when_its_count_admits_none() {
    for (link, book) in LINKS {
        for (cardinality, admits_none) in ADMITS_NONE {
            let schema = schema_with_link(link, cardinality);
            let expected = if admits_none {
                Omission::May
            } else {
                Omission::MustNot
            };
            assert_eq!(
                omission_of(&schema, book, link),
                Some(expected),
                "{link} {cardinality:?}"
            );
        }
    }
}

#[test]
fn the_rule_of_a_link_that_is_left_out_or_says_nothing_counts_none_as_the_omission_says() {
    for (link, book) in LINKS {
        for (cardinality, admits_none) in ADMITS_NONE {
            let schema = schema_with_link(link, cardinality);
            let (name, entry) = book_of(&schema, book).entry(link).unwrap();
            let rule = link_rule(name, cardinality);
            for written in [Written::Absent, Written::Nothing] {
                let mut problems = Vec::new();
                let read = (rule.read)(written.clone(), &mut problems);
                let what = format!("{link} {cardinality:?} {written:?}");
                assert_eq!(read.map(|items| items.whole), Some(admits_none), "{what}");
                let expected = if admits_none {
                    vec![]
                } else {
                    vec![DocProblem::LinkCount {
                        link: name.clone(),
                        cardinality,
                        found: 0,
                    }]
                };
                assert_eq!(problems, expected, "{what}");
                assert_eq!(
                    omission(entry) == Omission::May,
                    problems.is_empty(),
                    "{what}"
                );
            }
        }
    }
}

#[test]
fn the_rule_of_a_field_that_is_left_out_or_says_nothing_tells_it_as_the_omission_says() {
    let schema = schema();
    let finding = book_of(&schema, "finding");
    for name in ["title", "note", "count", "flag", "tags", "level"] {
        let (field, entry) = finding.entry(name).unwrap();
        let EntryRule::Field(rule) = entry_rule(field, entry) else {
            panic!("{name} is a field");
        };
        let may = omission(entry) == Omission::May;
        for (written, refused) in [
            (
                Written::Absent,
                DocProblem::FieldMissing {
                    field: field.clone(),
                },
            ),
            (
                Written::Nothing,
                DocProblem::FieldEmpty {
                    field: field.clone(),
                },
            ),
        ] {
            let what = format!("{name} {written:?}");
            let mut problems = Vec::new();
            assert!((rule.read)(written, &mut problems).is_none(), "{what}");
            let expected = if may { vec![] } else { vec![refused] };
            assert_eq!(problems, expected, "{what}");
        }
    }
}

#[test]
fn the_rules_of_id_and_key_tell_what_is_not_written_or_says_nothing_or_is_no_text() {
    let schema = schema();
    let rules = BookRules::of(book_of(&schema, "finding"));
    let one = RawValue::Integer(1);
    assert!(matches!(
        (ID_RULE.read)(Written::Absent),
        Err(IdFault::Missing)
    ));
    assert!(matches!(
        (ID_RULE.read)(Written::Nothing),
        Err(IdFault::Empty)
    ));
    assert!(matches!(
        (ID_RULE.read)(Written::Value(&one)),
        Err(IdFault::NotText)
    ));
    assert_eq!(
        (rules.key.read)(Written::Absent).unwrap_err(),
        DocProblem::KeyMissing
    );
    assert_eq!(
        (rules.key.read)(Written::Nothing).unwrap_err(),
        DocProblem::KeyEmpty
    );
    assert_eq!(
        (rules.key.read)(Written::Value(&one)).unwrap_err(),
        DocProblem::KeyNotText
    );
}

#[test]
fn the_rules_of_a_book_are_its_declared_entries_in_order_each_found_by_its_name() {
    let schema = schema();
    let rules = BookRules::of(book_of(&schema, "spec"));
    let names: Vec<&str> = rules
        .entries
        .iter()
        .map(|(name, _, _)| name.as_str())
        .collect();
    assert_eq!(names, ["title", "grounds", "tests", "code"]);
    for name in names {
        let (found, _, _) = rules.entry(name).unwrap();
        assert_eq!(found.as_str(), name);
    }
    assert!(matches!(
        rules.entry("title"),
        Some((_, _, EntryRule::Field(_)))
    ));
    assert!(matches!(
        rules.entry("grounds"),
        Some((_, _, EntryRule::Link(_)))
    ));
    let Some((_, _, EntryRule::Artifacts(_, kind))) = rules.entry("tests") else {
        panic!("tests is a link to artifacts");
    };
    assert_eq!(kind.space, file_space());
    for unknown in ["nothing", "id", "key", ""] {
        assert!(rules.entry(unknown).is_none(), "{unknown:?}");
    }
}

#[test]
fn the_book_a_file_is_under_is_the_one_the_schema_says() {
    let schema = schema();
    let rules = ShelfRules::of(&schema);
    assert!(std::ptr::eq(rules.schema(), &schema));
    let files = [
        ("findings/fr-1.md", Some("finding")),
        ("specs/sp-1.md", Some("spec")),
        ("designs/a.md", Some("design")),
        ("notes/x.md", None),
    ];
    for (file, book) in files {
        let expected = book.map(|name| BookName::new(name).unwrap());
        let file = path(file);
        let by_rules = match rules.membership(&file) {
            RuleMembership::In(book) => Some(book.book.name().clone()),
            RuleMembership::Outside => None,
        };
        let by_schema = match schema.membership(&file) {
            Membership::In(book) => Some(book.name().clone()),
            Membership::Outside => None,
        };
        assert_eq!(by_rules, expected, "{file:?}");
        assert_eq!(by_schema, expected, "{file:?}");
    }
}
