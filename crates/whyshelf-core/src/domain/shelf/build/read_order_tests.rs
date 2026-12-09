//! Tests of what the build tells of a front matter and in which order: what the `id:` a
//! file shows comes to, where a file lands and with which problems when its `id:` or
//! `key:` is no good, the order of the problems of the other entries, what a field and a
//! link need when they are left out or written with nothing in them, and which entries a
//! file is written without.
//!
//! These are characterization tests: they pin what the build does with a front matter,
//! whatever way it is written. They are not the source of the names of the problems or of
//! the order: that is the code of the build.

use super::*;
use crate::domain::shelf::fixtures_tests::{
    decls, docid, entries, list, path, schema, spaces, text,
};
use crate::domain::shelf::schema::{FieldPresence, ScalarType};

fn entry(name: &str) -> EntryName {
    EntryName::new(name).unwrap()
}

fn book(name: &str) -> BookName {
    BookName::new(name).unwrap()
}

/// The entries a finding that is valid is written with.
fn sound() -> BTreeMap<String, RawValue> {
    entries(&[
        ("id", text(&docid(1).to_string())),
        ("key", text("FR-1")),
        ("title", text("t")),
    ])
}

/// `base` with the entries `items` put in it, or taken out of it for a value that is none.
fn with(
    base: &BTreeMap<String, RawValue>,
    items: &[(&str, Option<RawValue>)],
) -> BTreeMap<String, RawValue> {
    let mut all = base.clone();
    for (name, value) in items {
        match value {
            Some(value) => {
                all.insert((*name).to_owned(), value.clone());
            }
            None => {
                all.remove(*name);
            }
        }
    }
    all
}

fn parsed(file: &str, written: &BTreeMap<String, RawValue>) -> DocReading {
    DocReading::Parsed {
        origin: path(file),
        entries: written.clone(),
        body: "body\n".to_owned(),
    }
}

fn shelf_of(schema: &Schema, file: &str, written: &BTreeMap<String, RawValue>) -> Shelf {
    Shelf::build_listed(
        schema,
        vec![parsed(file, written)],
        &ArtifactReadings::new(),
    )
}

/// What is wrong with the one file `written` is, in the order the build tells it, or
/// nothing when the file is valid.
fn problems_of(
    schema: &Schema,
    file: &str,
    written: &BTreeMap<String, RawValue>,
) -> Vec<DocProblem> {
    let files = shelf_of(schema, file, written).invalid_files();
    match files.as_slice() {
        [] => Vec::new(),
        [only] => only.problems().clone().into_vec(),
        more => panic!("one file, and {} invalid ones", more.len()),
    }
}

// ---- the identity a file shows ----------------------------------------------------------------

/// The text of an identity written in capitals. The identity has letters in it
/// (`…abc`), so its capitals are another text than the one it is written as: `docid(1)`
/// is all digits and reads the same in capitals.
fn upper_id() -> RawValue {
    let id = docid(0xabc).to_string();
    let upper = id.to_uppercase();
    assert_ne!(upper, id);
    text(&upper)
}

#[test]
fn the_identity_an_entry_shows_is_read_only_from_a_text_that_is_one() {
    let id = docid(1);
    let rows: Vec<(Option<RawValue>, IdSeen)> = vec![
        (None, IdSeen::Absent),
        (Some(RawValue::Null), IdSeen::Unreadable),
        (Some(text("")), IdSeen::Unreadable),
        (Some(text("  \n")), IdSeen::Unreadable),
        (Some(list(&[])), IdSeen::Unreadable),
        (Some(RawValue::Integer(1)), IdSeen::Unreadable),
        (Some(RawValue::Bool(true)), IdSeen::Unreadable),
        (Some(list(&["a"])), IdSeen::Unreadable),
        (Some(text("not an id")), IdSeen::Unreadable),
        (Some(upper_id()), IdSeen::Unreadable),
        (Some(text(&format!(" {id}"))), IdSeen::Unreadable),
        (Some(text(&format!("{id} "))), IdSeen::Unreadable),
        (Some(text(&id.to_string())), IdSeen::Read(id)),
    ];
    for (entry, expected) in rows {
        assert_eq!(IdSeen::of_entry(entry.as_ref()), expected, "{entry:?}");
    }
}

/// Where a file that is no valid document is kept.
fn landing(shelf: &Shelf) -> &'static str {
    match (shelf.anonymous().len(), shelf.unreadable().len()) {
        (1, 0) => "anonymous",
        (0, 1) => "unreadable",
        (0, 0) => "read",
        other => panic!("not one file: {other:?}"),
    }
}

/// One row of a file's `id:` and `key:` (none when left out), the problems the build
/// tells of it, and where the file lands.
type IdKeyRow = (
    Option<RawValue>,
    Option<RawValue>,
    Vec<DocProblem>,
    &'static str,
);

#[test]
fn a_file_with_no_good_id_or_key_is_told_its_id_before_its_key_and_is_put_where_its_id_says() {
    let invalid_id = DocProblem::IdInvalid(ValueError::IdNotCanonical);
    let upper = upper_id();
    let rows: Vec<IdKeyRow> = vec![
        (
            None,
            Some(text("FR-1")),
            vec![DocProblem::IdMissing],
            "anonymous",
        ),
        (
            None,
            None,
            vec![DocProblem::IdMissing, DocProblem::KeyMissing],
            "anonymous",
        ),
        (
            None,
            Some(RawValue::Null),
            vec![DocProblem::IdMissing, DocProblem::KeyEmpty],
            "anonymous",
        ),
        (
            Some(RawValue::Null),
            Some(text("FR-1")),
            vec![DocProblem::IdEmpty],
            "unreadable",
        ),
        (
            Some(text("")),
            Some(RawValue::Null),
            vec![DocProblem::IdEmpty, DocProblem::KeyEmpty],
            "unreadable",
        ),
        (
            Some(RawValue::Integer(1)),
            Some(RawValue::Integer(2)),
            vec![DocProblem::IdNotText, DocProblem::KeyNotText],
            "unreadable",
        ),
        (
            Some(list(&["a"])),
            None,
            vec![DocProblem::IdNotText, DocProblem::KeyMissing],
            "unreadable",
        ),
        (
            Some(upper.clone()),
            Some(text("FR-1")),
            vec![invalid_id.clone()],
            "unreadable",
        ),
        (
            Some(upper),
            Some(text(" ")),
            vec![invalid_id, DocProblem::KeyEmpty],
            "unreadable",
        ),
        (
            Some(text(&docid(1).to_string())),
            None,
            vec![DocProblem::KeyMissing],
            "read",
        ),
        (
            Some(text(&docid(1).to_string())),
            Some(RawValue::Null),
            vec![DocProblem::KeyEmpty],
            "read",
        ),
        (
            Some(text(&docid(1).to_string())),
            Some(text("")),
            vec![DocProblem::KeyEmpty],
            "read",
        ),
        (
            Some(text(&docid(1).to_string())),
            Some(RawValue::Integer(1)),
            vec![DocProblem::KeyNotText],
            "read",
        ),
        (
            Some(text(&docid(1).to_string())),
            Some(list(&["FR-1"])),
            vec![DocProblem::KeyNotText],
            "read",
        ),
    ];
    for (id, key, expected, lands) in rows {
        let written = with(&sound(), &[("id", id.clone()), ("key", key.clone())]);
        let shelf = shelf_of(&schema(), "findings/fr-1.md", &written);
        let files = shelf.invalid_files();
        assert_eq!(files.len(), 1, "{id:?} {key:?}");
        assert_eq!(
            files[0].problems().clone().into_vec(),
            expected,
            "{id:?} {key:?}"
        );
        assert_eq!(landing(&shelf), lands, "{id:?} {key:?}");
        let known = (lands == "read").then(|| docid(1));
        assert_eq!(files[0].id(), known, "{id:?} {key:?}");
    }
}

#[test]
fn a_text_that_is_no_identifier_or_no_key_of_the_book_is_told_so() {
    let written = with(
        &sound(),
        &[("id", Some(text("x"))), ("key", Some(text("x")))],
    );
    let problems = problems_of(&schema(), "findings/fr-1.md", &written);
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(
        matches!(
            &problems[0],
            DocProblem::IdInvalid(ValueError::IdNotUuid(_))
        ),
        "{problems:?}"
    );
    assert!(
        matches!(&problems[1], DocProblem::KeyInvalid(_)),
        "{problems:?}"
    );
    // The key of another book's grammar is no key of this one.
    let written = with(&sound(), &[("key", Some(text("SP-1")))]);
    let problems = problems_of(&schema(), "findings/fr-1.md", &written);
    assert!(
        matches!(problems.as_slice(), [DocProblem::KeyInvalid(_)]),
        "{problems:?}"
    );
}

#[test]
fn a_file_under_no_book_shows_the_identity_it_has_and_is_told_so() {
    let shelf = shelf_of(&schema(), "elsewhere/fr-1.md", &sound());
    let files = shelf.invalid_files();
    assert_eq!(files.len(), 1);
    assert_eq!(
        files[0].problems().clone().into_vec(),
        [DocProblem::OutsideBooks]
    );
    assert_eq!(files[0].id(), Some(docid(1)));
    let without = with(&sound(), &[("id", None)]);
    let shelf = shelf_of(&schema(), "elsewhere/fr-1.md", &without);
    assert_eq!(landing(&shelf), "anonymous");
    let empty = with(&sound(), &[("id", Some(text("")))]);
    assert_eq!(
        landing(&shelf_of(&schema(), "elsewhere/fr-1.md", &empty)),
        "unreadable"
    );
}

// ---- the order of the problems of the entries ----------------------------------------------

#[test]
fn the_entries_are_told_in_the_order_their_names_sort_in_and_what_is_left_out_comes_last() {
    let written = with(
        &sound(),
        &[
            ("title", None),
            ("zeta", Some(RawValue::Null)),
            ("bogus", Some(text("x"))),
            ("count", Some(text("x"))),
            ("flag", Some(text("x"))),
            ("base", Some(text("FR-2"))),
            ("related", Some(list(&["", "FR-2"]))),
        ],
    );
    let finding = book("finding");
    let entries_told = vec![
        DocProblem::LinkNotList {
            link: entry("base"),
            found: RawKind::Text,
        },
        DocProblem::UnknownEntry {
            name: "bogus".to_owned(),
            book: finding.clone(),
        },
        DocProblem::FieldMismatch {
            field: entry("count"),
            expected: FieldType::Scalar(ScalarType::Integer),
            found: RawKind::Text,
        },
        DocProblem::FieldMismatch {
            field: entry("flag"),
            expected: FieldType::Scalar(ScalarType::Bool),
            found: RawKind::Text,
        },
        DocProblem::ItemBlank {
            entry: entry("related"),
            at: 1,
        },
        DocProblem::UnknownEntry {
            name: "zeta".to_owned(),
            book: finding,
        },
        DocProblem::FieldMissing {
            field: entry("title"),
        },
    ];
    assert_eq!(
        problems_of(&schema(), "findings/fr-1.md", &written),
        entries_told
    );
    // The identity and the key are told before all of them.
    let nameless = with(&written, &[("id", None), ("key", None)]);
    let mut expected = vec![DocProblem::IdMissing, DocProblem::KeyMissing];
    expected.extend(entries_told);
    assert_eq!(
        problems_of(&schema(), "findings/fr-1.md", &nameless),
        expected
    );
}

/// The schema of the fixtures with the fields `title`, `note`, `count` and `tags` required
/// and the links of the books counting: `base`, `grounds` and `code` exactly one, `related`
/// and `tests` one or more. The links of the book `spec` are declared in the reverse order.
fn schema_that_needs() -> Schema {
    const NEEDED: [&str; 4] = ["title", "note", "count", "tags"];
    let mut decls = decls();
    for decl in &mut decls {
        for field in &mut decl.fields {
            field.presence = if NEEDED.contains(&field.name.as_str()) {
                FieldPresence::Required
            } else {
                FieldPresence::Optional
            };
        }
        for link in &mut decl.links {
            link.cardinality = match link.name.as_str() {
                "base" | "grounds" | "code" => Cardinality::One,
                "related" | "tests" => Cardinality::AtLeastOne,
                _ => Cardinality::Many,
            };
        }
        if decl.name == "spec" {
            decl.links.reverse();
        }
    }
    Schema::validate(decls, &spaces()).unwrap()
}

fn link_count(link: &str, cardinality: Cardinality, found: usize) -> DocProblem {
    DocProblem::LinkCount {
        link: entry(link),
        cardinality,
        found,
    }
}

fn missing_field(field: &str) -> DocProblem {
    DocProblem::FieldMissing {
        field: entry(field),
    }
}

#[test]
fn what_a_book_needs_and_a_file_leaves_out_is_told_fields_then_book_links_then_artifact_links() {
    let bare = entries(&[("id", text(&docid(1).to_string())), ("key", text("FR-1"))]);
    assert_eq!(
        problems_of(&schema_that_needs(), "findings/fr-1.md", &bare),
        vec![
            missing_field("title"),
            missing_field("note"),
            missing_field("count"),
            missing_field("tags"),
            link_count("base", Cardinality::One, 0),
            link_count("related", Cardinality::AtLeastOne, 0),
        ]
    );
    let spec = entries(&[("id", text(&docid(2).to_string())), ("key", text("SP-1"))]);
    // The links to artifacts are told in the order they are declared in, after the one
    // link into a book, whatever the order of them all.
    assert_eq!(
        problems_of(&schema_that_needs(), "specs/sp-1.md", &spec),
        vec![
            missing_field("title"),
            link_count("grounds", Cardinality::One, 0),
            link_count("code", Cardinality::One, 0),
            link_count("tests", Cardinality::AtLeastOne, 0),
        ]
    );
}

#[test]
fn an_entry_written_with_nothing_in_it_is_told_with_the_entries_and_a_missing_one_after_them() {
    let written = entries(&[
        ("id", text(&docid(1).to_string())),
        ("key", text("FR-1")),
        ("tags", RawValue::Null),
        ("base", list(&[])),
    ]);
    assert_eq!(
        problems_of(&schema_that_needs(), "findings/fr-1.md", &written),
        vec![
            link_count("base", Cardinality::One, 0),
            DocProblem::FieldEmpty {
                field: entry("tags")
            },
            missing_field("title"),
            missing_field("note"),
            missing_field("count"),
            // `base` is written, so it is told once, with the entries.
            link_count("related", Cardinality::AtLeastOne, 0),
        ]
    );
}

// ---- a field that is left out or says nothing ---------------------------------------------------

/// Every way an entry says nothing.
fn nothings() -> Vec<(&'static str, RawValue)> {
    vec![
        ("null", RawValue::Null),
        ("empty text", text("")),
        ("blank text", text(" \n\t")),
        ("empty list", list(&[])),
    ]
}

#[test]
fn a_required_field_is_missing_or_empty_and_an_optional_one_is_neither() {
    let schema = schema();
    let title = |value: Option<RawValue>| {
        problems_of(
            &schema,
            "findings/fr-1.md",
            &with(&sound(), &[("title", value)]),
        )
    };
    assert_eq!(title(None), vec![missing_field("title")]);
    for (what, nothing) in nothings() {
        assert_eq!(
            title(Some(nothing)),
            vec![DocProblem::FieldEmpty {
                field: entry("title")
            }],
            "{what}"
        );
    }
    // Whatever the type the book declares, an optional field that says nothing is no
    // problem, and a field that is left out is no problem.
    for field in ["note", "count", "flag", "tags", "level"] {
        let none = with(&sound(), &[(field, None)]);
        assert_eq!(
            problems_of(&schema, "findings/fr-1.md", &none),
            vec![],
            "{field}"
        );
        for (what, nothing) in nothings() {
            let written = with(&sound(), &[(field, Some(nothing))]);
            assert_eq!(
                problems_of(&schema, "findings/fr-1.md", &written),
                vec![],
                "{field} {what}"
            );
        }
    }
    // An item of a list that says nothing is no field that says nothing.
    let blank_item = with(&sound(), &[("tags", Some(list(&[""])))]);
    assert_eq!(
        problems_of(&schema, "findings/fr-1.md", &blank_item),
        vec![DocProblem::ItemBlank {
            entry: entry("tags"),
            at: 1
        }]
    );
}

// ---- a link that is left out or says nothing, by its count -----------------------------------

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

/// Which counts of the items of a link each count admits: 0, 1, 2 and 3.
const ADMITTED: [(Cardinality, [bool; 4]); 4] = [
    (Cardinality::One, [false, true, false, false]),
    (Cardinality::Optional, [true, true, false, false]),
    (Cardinality::Many, [true, true, true, true]),
    (Cardinality::AtLeastOne, [false, true, true, true]),
];

#[test]
fn a_link_that_is_left_out_or_says_nothing_is_counted_as_none_and_told_when_none_is_refused() {
    // A link into a book, of a finding, and a link to artifacts, of a spec.
    let spec = entries(&[
        ("id", text(&docid(2).to_string())),
        ("key", text("SP-1")),
        ("title", text("t")),
    ]);
    let links = [
        ("base", "findings/fr-1.md", sound()),
        ("tests", "specs/sp-1.md", spec),
    ];
    for (link, file, sound) in links {
        for (cardinality, admitted) in ADMITTED {
            let schema = schema_with_link(link, cardinality);
            let expected = if admitted[0] {
                vec![]
            } else {
                vec![link_count(link, cardinality, 0)]
            };
            let none = with(&sound, &[(link, None)]);
            assert_eq!(
                problems_of(&schema, file, &none),
                expected,
                "{link} {cardinality:?} left out"
            );
            for (what, nothing) in nothings() {
                let written = with(&sound, &[(link, Some(nothing))]);
                assert_eq!(
                    problems_of(&schema, file, &written),
                    expected,
                    "{link} {cardinality:?} {what}"
                );
            }
        }
    }
}

#[test]
fn the_items_of_a_link_are_counted_as_they_are_written_and_a_blank_one_is_counted() {
    let keys = ["FR-2", "FR-3", "FR-4"];
    for (cardinality, admitted) in ADMITTED {
        let schema = schema_with_link("base", cardinality);
        for count in 1..=3 {
            let written = with(&sound(), &[("base", Some(list(&keys[..count])))]);
            let expected = if admitted[count] {
                vec![]
            } else {
                vec![link_count("base", cardinality, count)]
            };
            assert_eq!(
                problems_of(&schema, "findings/fr-1.md", &written),
                expected,
                "{cardinality:?} {count}"
            );
        }
        // A blank item is told, and counts as one of the items written.
        let blank = |at| DocProblem::ItemBlank {
            entry: entry("base"),
            at,
        };
        let one = with(&sound(), &[("base", Some(list(&[""])))]);
        let mut expected = vec![blank(1)];
        if !admitted[1] {
            expected.push(link_count("base", cardinality, 1));
        }
        assert_eq!(
            problems_of(&schema, "findings/fr-1.md", &one),
            expected,
            "{cardinality:?} one blank"
        );
        let two = with(&sound(), &[("base", Some(list(&["", "FR-2"])))]);
        let mut expected = vec![blank(1)];
        if !admitted[2] {
            expected.push(link_count("base", cardinality, 2));
        }
        assert_eq!(
            problems_of(&schema, "findings/fr-1.md", &two),
            expected,
            "{cardinality:?} two, one blank"
        );
        // An entry that is no list is told so, and is not counted.
        for (written, found) in [
            (text("FR-2"), RawKind::Text),
            (RawValue::Integer(1), RawKind::Integer),
            (RawValue::Bool(true), RawKind::Bool),
        ] {
            let not_a_list = with(&sound(), &[("base", Some(written))]);
            assert_eq!(
                problems_of(&schema, "findings/fr-1.md", &not_a_list),
                vec![DocProblem::LinkNotList {
                    link: entry("base"),
                    found
                }],
                "{cardinality:?} {found:?}"
            );
        }
    }
}

// ---- the entries a file is written without -----------------------------------------------------

#[test]
fn an_entry_that_says_nothing_is_left_out_of_the_form_exactly_when_the_book_does_not_need_it() {
    let finding = book("finding");
    for (cardinality, admitted) in ADMITTED {
        let schema = schema_with_link("base", cardinality);
        for (what, nothing) in nothings() {
            let written = with(&sound(), &[("base", Some(nothing))]);
            let form = Shelf::form_entries(&schema, &finding, &written, &DropNames::none());
            // A link that says nothing is left out when the count admits none.
            assert_eq!(
                form.as_map().contains_key("base"),
                !admitted[0],
                "{cardinality:?} {what}"
            );
            // And the shelf built of what is left is the shelf built of what was written.
            assert_eq!(
                shelf_of(&schema, "findings/fr-1.md", &written),
                shelf_of(&schema, "findings/fr-1.md", form.as_map()),
                "{cardinality:?} {what}"
            );
        }
    }
    // A field that says nothing is left out when it is optional, and kept when it is
    // required; the `id` and the `key` that say nothing are kept.
    let schema = schema();
    for (what, nothing) in nothings() {
        for (name, kept) in [
            ("note", false),
            ("count", false),
            ("flag", false),
            ("tags", false),
            ("level", false),
            ("title", true),
            ("id", true),
            ("key", true),
        ] {
            let written = with(&sound(), &[(name, Some(nothing.clone()))]);
            let form = Shelf::form_entries(&schema, &finding, &written, &DropNames::none());
            assert_eq!(form.as_map().contains_key(name), kept, "{name} {what}");
        }
        // An entry the book does not declare is kept, whatever it says.
        let written = with(&sound(), &[("undeclared", Some(nothing))]);
        let form = Shelf::form_entries(&schema, &finding, &written, &DropNames::none());
        assert!(form.as_map().contains_key("undeclared"), "{what}");
    }
}
