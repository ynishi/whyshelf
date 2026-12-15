//! Tests of `cover` on a link: no expectation unless declared, each accepted value
//! read to its strength, a word it does not know refused, a strength alone refused on
//! a link to artifacts, and the table of a selection that a link to artifacts takes:
//! what is asked of the adapters, and what is refused of what they answer.

use super::*;
use crate::domain::shelf::artifact::SelectionCheck;
use crate::domain::shelf::doc::{FieldValue, Item, ValueMiss, ValueWant, WantMiss, WordMiss};
use crate::domain::shelf::fixtures_tests::{decls, file_space, spaces};

fn link_decl<'d>(decls: &'d mut [BookSchemaDecl], book: &str, link: &str) -> &'d mut LinkEntryDecl {
    decls
        .iter_mut()
        .find(|b| b.name == book)
        .and_then(|b| b.links.iter_mut().find(|l| l.name == link))
        .expect("the fixtures declare it")
}

fn cover_of(schema: &Schema, book: &str, link: &str) -> Option<CoverSeverity> {
    schema
        .book(book)
        .expect("the book")
        .links()
        .iter()
        .find(|(name, _)| name.as_str() == link)
        .map(|(_, kind)| kind.cover.as_ref().map(BookCover::severity))
        .expect("the link")
}

fn word(text: &str) -> Option<CoverDecl> {
    Some(CoverDecl::Word(text.to_owned()))
}

#[test]
fn cover_is_none_unless_declared() {
    let schema = Schema::validate(decls(), &spaces()).unwrap();
    for (book, link) in [
        ("finding", "base"),
        ("finding", "related"),
        ("finding", "supersedes"),
        ("spec", "grounds"),
        ("design", "specs"),
    ] {
        assert_eq!(cover_of(&schema, book, link), None, "{book}.{link}");
    }
}

#[test]
fn each_accepted_cover_is_read_to_its_strength() {
    for (decl, strength) in [
        (Some(CoverDecl::Truth(true)), Some(CoverSeverity::Error)),
        (word("error"), Some(CoverSeverity::Error)),
        (word("warn"), Some(CoverSeverity::Warn)),
        (Some(CoverDecl::Truth(false)), None),
        (None, None),
    ] {
        let mut decls = decls();
        link_decl(&mut decls, "spec", "grounds").cover = decl.clone();
        let schema = Schema::validate(decls, &spaces()).unwrap();
        assert_eq!(cover_of(&schema, "spec", "grounds"), strength, "{decl:?}");
        assert_eq!(cover_of(&schema, "finding", "base"), None);
    }
}

#[test]
fn a_cover_word_that_is_no_strength_is_refused_and_named() {
    for text in ["fatal", "Warn", "true", ""] {
        let mut decls = decls();
        link_decl(&mut decls, "spec", "grounds").cover = word(text);
        let problems = Schema::validate(decls, &spaces()).unwrap_err().into_vec();
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            matches!(
                &problems[0],
                SchemaProblem::BadCover { book, link, value }
                    if book == "spec" && link.as_str() == "grounds" && value == text
            ),
            "{problems:?}"
        );
        assert!(
            problems[0].to_string().contains(&format!("\"{text}\"")),
            "{}",
            problems[0]
        );
    }
}

#[test]
fn an_unknown_cover_word_on_a_link_to_artifacts_is_refused_and_named() {
    let mut decls = decls();
    link_decl(&mut decls, "spec", "tests").cover = word("sometimes");
    let problems = Schema::validate(decls, &spaces()).unwrap_err().into_vec();
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(
        matches!(
            &problems[0],
            SchemaProblem::BadCover { book, link, value }
                if book == "spec" && link.as_str() == "tests" && value == "sometimes"
        ),
        "{problems:?}"
    );
    assert!(
        problems[0].to_string().contains("\"sometimes\""),
        "{}",
        problems[0]
    );
}

#[test]
fn a_strength_alone_on_a_link_to_artifacts_is_refused_for_it_needs_a_selection() {
    for decl in [Some(CoverDecl::Truth(true)), word("error"), word("warn")] {
        let mut decls = decls();
        link_decl(&mut decls, "spec", "tests").cover = decl.clone();
        let problems = Schema::validate(decls, &spaces()).unwrap_err().into_vec();
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            matches!(
                &problems[0],
                SchemaProblem::CoverNeedsSelection { book, link }
                    if book == "spec" && link.as_str() == "tests"
            ),
            "{decl:?}: {problems:?}"
        );
    }
    // No expectation is no `cover` at all.
    let mut decls = decls();
    link_decl(&mut decls, "spec", "tests").cover = Some(CoverDecl::Truth(false));
    assert!(Schema::validate(decls, &spaces()).is_ok());
}

fn table(strength: Option<&str>, include: &[&str], exclude: &[&str]) -> Option<CoverDecl> {
    Some(CoverDecl::Table {
        strength: strength.map(str::to_owned),
        include: include.iter().map(|t| (*t).to_owned()).collect(),
        exclude: exclude.iter().map(|t| (*t).to_owned()).collect(),
        parts: None,
        where_: Vec::new(),
    })
}

fn selection(include: &[&str], exclude: &[&str]) -> Selection {
    Selection::new(
        include.iter().map(|t| (*t).to_owned()).collect(),
        exclude.iter().map(|t| (*t).to_owned()).collect(),
    )
    .unwrap()
}

/// What the adapter of `file` answers for a selection it reads.
fn read_by_file(include: &[&str], exclude: &[&str]) -> SelectionChecks {
    SelectionChecks::from([(
        (file_space(), selection(include, exclude)),
        SelectionCheck::Ok,
    )])
}

fn declared_with(
    decls: Vec<BookSchemaDecl>,
    checks: &SelectionChecks,
) -> Result<Schema, Vec<SchemaProblem>> {
    Schema::declared(
        ShelfDecl::of_books(decls),
        &BuiltinPresets::new(),
        &spaces(),
        checks,
        &Default::default(),
    )
    .map_err(NonEmptyVec::into_vec)
}

#[test]
fn a_table_on_a_link_to_artifacts_that_its_space_reads_is_the_cover_of_that_selection() {
    for (strength, severity) in [
        (None, CoverSeverity::Error),
        (Some("error"), CoverSeverity::Error),
        (Some("warn"), CoverSeverity::Warn),
    ] {
        let mut decls = decls();
        link_decl(&mut decls, "spec", "tests").cover =
            table(strength, &["src/**/*.rs"], &["src/gen/**"]);
        let schema =
            declared_with(decls, &read_by_file(&["src/**/*.rs"], &["src/gen/**"])).unwrap();
        let kind = schema
            .book("spec")
            .unwrap()
            .artifact_links()
            .get("tests")
            .unwrap();
        let cover = kind.cover.as_ref().expect("a cover");
        assert_eq!(cover.severity(), severity, "{strength:?}");
        assert_eq!(
            cover.selection(),
            &selection(&["src/**/*.rs"], &["src/gen/**"])
        );
        assert_eq!(
            schema.cover_selections(),
            BTreeSet::from([(file_space(), selection(&["src/**/*.rs"], &["src/gen/**"]))])
        );
    }
}

#[test]
fn a_selection_that_its_space_does_not_read_or_cannot_list_or_nobody_asked_about_is_refused() {
    let why = NonBlank::new("not a glob").unwrap();
    for (checks, expect) in [
        (
            SelectionChecks::from([(
                (file_space(), selection(&["a"], &[])),
                SelectionCheck::NotASelection(why.clone()),
            )]),
            "not_a_selection",
        ),
        (
            SelectionChecks::from([(
                (file_space(), selection(&["a"], &[])),
                SelectionCheck::CannotList(why.clone()),
            )]),
            "cannot_list",
        ),
        // No answer for the selection: read as a space that cannot list.
        (SelectionChecks::new(), "not asked"),
    ] {
        let mut decls = decls();
        link_decl(&mut decls, "spec", "tests").cover = table(None, &["a"], &[]);
        let problems = declared_with(decls, &checks).unwrap_err();
        assert_eq!(problems.len(), 1, "{expect}: {problems:?}");
        let text = problems[0].to_string();
        match expect {
            "not_a_selection" => assert!(
                matches!(&problems[0], SchemaProblem::NotASelection { why: w, .. } if *w == why),
                "{problems:?}"
            ),
            "cannot_list" => assert!(
                matches!(&problems[0], SchemaProblem::SpaceCannotList { why: w, .. } if *w == why),
                "{problems:?}"
            ),
            _ => assert!(
                matches!(&problems[0], SchemaProblem::SpaceCannotList { why: w, .. } if w.as_str() == "not asked"),
                "{problems:?}"
            ),
        }
        assert!(
            text.contains("`spec`") && text.contains("`tests`"),
            "{text}"
        );
    }
}

#[test]
fn the_validate_that_asks_nothing_refuses_a_cover_of_artifacts_as_a_space_that_cannot_list() {
    let mut decls = decls();
    link_decl(&mut decls, "spec", "tests").cover = table(None, &["a"], &[]);
    let problems = Schema::validate(decls, &spaces()).unwrap_err().into_vec();
    assert!(
        matches!(&problems[..], [SchemaProblem::SpaceCannotList { why, .. }] if why.as_str() == "not asked"),
        "{problems:?}"
    );
}

#[test]
fn a_selection_that_cannot_be_made_or_a_table_on_a_book_link_or_a_bad_strength_is_refused() {
    let mut decls_ = decls();
    link_decl(&mut decls_, "spec", "tests").cover = table(None, &[], &[]);
    let problems = Schema::validate(decls_, &spaces()).unwrap_err().into_vec();
    assert!(
        matches!(
            &problems[..],
            [SchemaProblem::BadSelection {
                why: SelectionProblem::NoInclude,
                ..
            }]
        ),
        "{problems:?}"
    );

    let mut decls_ = decls();
    link_decl(&mut decls_, "spec", "tests").cover = table(None, &["a", ""], &[]);
    let problems = Schema::validate(decls_, &spaces()).unwrap_err().into_vec();
    assert!(
        matches!(
            &problems[..],
            [SchemaProblem::BadSelection {
                why: SelectionProblem::EmptyText { .. },
                ..
            }]
        ),
        "{problems:?}"
    );

    let mut decls_ = decls();
    link_decl(&mut decls_, "spec", "grounds").cover = table(None, &["a"], &[]);
    let problems = Schema::validate(decls_, &spaces()).unwrap_err().into_vec();
    assert!(
        matches!(&problems[..], [SchemaProblem::SelectionOnBookLink { book, link }]
            if book == "spec" && link.as_str() == "grounds"),
        "{problems:?}"
    );

    let mut decls_ = decls();
    link_decl(&mut decls_, "spec", "tests").cover = table(Some("sometimes"), &["a"], &[]);
    let problems = Schema::validate(decls_, &spaces()).unwrap_err().into_vec();
    assert!(
        matches!(&problems[..], [SchemaProblem::BadCover { value, .. }] if value == "sometimes"),
        "{problems:?}"
    );
}

#[test]
fn the_selections_asked_are_those_validate_reads_and_two_links_that_share_one_ask_once() {
    let mut decls_ = decls();
    link_decl(&mut decls_, "spec", "tests").cover = table(None, &["src/**/*.rs"], &[]);
    // Another link, to artifacts too, declaring the same selection in the same space.
    let book = decls_.iter_mut().find(|b| b.name == "design").unwrap();
    let mut twin = decls()
        .iter()
        .find(|b| b.name == "spec")
        .unwrap()
        .links
        .iter()
        .find(|l| l.name == "tests")
        .unwrap()
        .clone();
    twin.name = "evidence".to_owned();
    twin.cover = table(Some("warn"), &["src/**/*.rs"], &[]);
    book.links.push(twin);
    let decl = ShelfDecl::of_books(decls_.clone());
    let asks = Schema::selection_asks(&decl, &spaces(), &BuiltinPresets::new());
    assert_eq!(
        asks,
        BTreeSet::from([(file_space(), selection(&["src/**/*.rs"], &[]))])
    );
    // What validate would read of the same declaration is what is asked: answered, no
    // problem is left.
    let checks: SelectionChecks = asks
        .into_iter()
        .map(|key| (key, SelectionCheck::Ok))
        .collect();
    let schema = declared_with(decls_, &checks).unwrap();
    assert_eq!(schema.cover_selections().len(), 1);
}

/// The fixtures with a link `cases` of `spec`, to the files, whose cover over `a`
/// takes each part whole through `whole`; `tests` compares lines, and beside it
/// `informed` informs, and `present` compares presence, both to the files.
fn parts_through(whole: &str) -> Vec<BookSchemaDecl> {
    parts_through_at(whole, None, None)
}

/// [`parts_through`], with the cover's strength `strength` and the strength of its
/// `parts` `parts_strength`, each as written.
fn parts_through_at(
    whole: &str,
    strength: Option<&str>,
    parts_strength: Option<&str>,
) -> Vec<BookSchemaDecl> {
    let mut decls_ = decls();
    let tests = link_decl(&mut decls_, "spec", "tests");
    tests.propagation = Propagation::Depends;
    tests.compare = Some(CompareDecl {
        kind: "lines".to_owned(),
        ignore: vec![],
    });
    let tests = tests.clone();
    let mut cases = tests.clone();
    cases.name = "cases".to_owned();
    cases.cover = Some(CoverDecl::Table {
        strength: strength.map(str::to_owned),
        include: vec!["a".to_owned()],
        exclude: vec![],
        parts: Some(PartsDecl {
            whole: whole.to_owned(),
            strength: parts_strength.map(str::to_owned),
        }),
        where_: Vec::new(),
    });
    let mut informed = tests.clone();
    informed.name = "informed".to_owned();
    informed.propagation = Propagation::Informs;
    let mut present = tests;
    present.name = "present".to_owned();
    present.compare = Some(CompareDecl {
        kind: "presence".to_owned(),
        ignore: vec![],
    });
    let spec = decls_.iter_mut().find(|b| b.name == "spec").unwrap();
    spec.links.extend([cases, informed, present]);
    decls_
}

#[test]
fn parts_are_taken_whole_only_through_a_link_of_the_same_book_that_depends_and_reads_content() {
    // A link of the book, to artifacts, that depends and compares its content.
    let schema = declared_with(parts_through("tests"), &read_by_file(&["a"], &[])).unwrap();
    let cover = schema
        .book("spec")
        .unwrap()
        .artifact_links()
        .get("cases")
        .unwrap();
    let cover = cover.cover.as_ref().expect("a cover");
    assert_eq!(cover.parts_whole().map(EntryName::as_str), Some("tests"));
    // A cover with no `parts` takes none whole.
    let mut plain = decls();
    link_decl(&mut plain, "spec", "tests").cover = table(None, &["a"], &[]);
    let schema = declared_with(plain, &read_by_file(&["a"], &[])).unwrap();
    let tests = schema
        .book("spec")
        .unwrap()
        .artifact_links()
        .get("tests")
        .unwrap();
    assert_eq!(tests.cover.as_ref().unwrap().parts_whole(), None);

    // Any other link, or none, is refused, and named with why: a link that informs or
    // compares presence never stands for a part, nor does a link into a book, nor a
    // link of another book (`design.specs`), which the book does not declare.
    for (whole, why) in [
        ("informed", PartsProblem::NotDepends),
        ("present", PartsProblem::Presence),
        ("grounds", PartsProblem::IntoABook),
        ("specs", PartsProblem::NoSuchLink),
        ("nothing", PartsProblem::NoSuchLink),
    ] {
        let problems = declared_with(parts_through(whole), &read_by_file(&["a"], &[])).unwrap_err();
        assert!(
            matches!(
                &problems[..],
                [SchemaProblem::BadParts { book, link, whole: named, why: w }]
                    if book == "spec" && link.as_str() == "cases" && named == whole && *w == why
            ),
            "{whole}: {problems:?}"
        );
        let text = problems[0].to_string();
        assert!(
            text.contains("`cases`") && text.contains(&format!("`{whole}`")),
            "{text}"
        );
    }
}

#[test]
fn the_strength_of_parts_is_the_covers_or_warn_under_an_error_cover_and_never_above_the_covers() {
    let as_cover = |severity| Ok(PartSeverity::AsCover(severity));
    for (strength, parts_strength, expected) in [
        // Not written, or the cover's own: a part has the cover's strength.
        (None, None, as_cover(CoverSeverity::Error)),
        (Some("warn"), None, as_cover(CoverSeverity::Warn)),
        (Some("error"), Some("error"), as_cover(CoverSeverity::Error)),
        (Some("warn"), Some("warn"), as_cover(CoverSeverity::Warn)),
        // `warn` under an `error` cover lowers it.
        (None, Some("warn"), Ok(PartSeverity::Lowered)),
        // Above the cover's, or no strength: refused, with the word as written.
        (Some("warn"), Some("error"), Err("error")),
        (None, Some("sometimes"), Err("sometimes")),
    ] {
        let read = declared_with(
            parts_through_at("tests", strength, parts_strength),
            &read_by_file(&["a"], &[]),
        );
        match (read, expected) {
            (Ok(schema), Ok(severity)) => {
                let links = schema.book("spec").unwrap().artifact_links();
                let cover = links.get("cases").unwrap().cover.as_ref().expect("a cover");
                assert_eq!(cover.part_severity(), severity, "{parts_strength:?}");
                assert_eq!(cover.parts_whole().map(EntryName::as_str), Some("tests"));
            }
            (Err(problems), Err(value)) => {
                assert!(
                    matches!(
                        &problems[..],
                        [SchemaProblem::BadPartsStrength { book, link, value: v }]
                            if book == "spec" && link.as_str() == "cases" && v == value
                    ),
                    "{parts_strength:?}: {problems:?}"
                );
                let text = problems[0].to_string();
                assert!(
                    text.contains("`cases`") && text.contains(&format!("\"{value}\"")),
                    "{text}"
                );
            }
            (read, _) => panic!(
                "{strength:?} {parts_strength:?}: read {}, expected {expected:?}",
                if read.is_ok() {
                    "whole"
                } else {
                    "with problems"
                }
            ),
        }
    }
    // A cover with no `parts` gives a part its own strength.
    let mut plain = decls();
    link_decl(&mut plain, "spec", "tests").cover = table(Some("warn"), &["a"], &[]);
    let schema = declared_with(plain, &read_by_file(&["a"], &[])).unwrap();
    let links = schema.book("spec").unwrap().artifact_links();
    let cover = links.get("tests").unwrap().cover.as_ref().unwrap();
    assert_eq!(
        cover.part_severity(),
        PartSeverity::AsCover(CoverSeverity::Warn)
    );
}

/// A table cover of the strength `strength` with these `where` conditions, as written.
fn where_table(strength: Option<&str>, wheres: &[(&str, &str)]) -> Option<CoverDecl> {
    Some(CoverDecl::Table {
        strength: strength.map(str::to_owned),
        include: Vec::new(),
        exclude: Vec::new(),
        parts: None,
        where_: wheres
            .iter()
            .map(|(field, value)| WhereDecl {
                field: (*field).to_owned(),
                value: (*value).to_owned(),
            })
            .collect(),
    })
}

/// The cover of `spec.grounds`, read.
fn grounds_cover(schema: &Schema) -> BookCover {
    schema
        .book("spec")
        .expect("the book")
        .links()
        .get("grounds")
        .expect("the link")
        .cover
        .clone()
        .expect("a cover")
}

#[test]
fn a_where_on_a_link_into_a_book_is_read_to_a_selection_typed_by_the_target() {
    let mut decls_ = decls();
    link_decl(&mut decls_, "spec", "grounds").cover =
        where_table(Some("warn"), &[("level", "high"), ("tags", "x")]);
    let schema = Schema::validate(decls_, &spaces()).unwrap();
    let cover = grounds_cover(&schema);
    assert_eq!(cover.severity(), CoverSeverity::Warn);
    let selection = cover.selection().expect("a selection");
    let conditions: Vec<_> = selection
        .conditions()
        .iter()
        .map(|condition| {
            (
                condition.field().as_str().to_owned(),
                condition.written().as_str().to_owned(),
                condition.want().clone(),
            )
        })
        .collect();
    assert_eq!(
        conditions,
        [
            (
                "level".to_owned(),
                "high".to_owned(),
                ValueWant::Equal(FieldValue::Enum(FieldWord::new("high").unwrap()))
            ),
            (
                "tags".to_owned(),
                "x".to_owned(),
                ValueWant::Item(Item::Text(NonBlank::new("x").unwrap()))
            ),
        ]
    );
}

#[test]
fn a_table_of_a_strength_alone_on_a_link_into_a_book_covers_the_whole_book() {
    for (strength, severity) in [
        (None, CoverSeverity::Error),
        (Some("warn"), CoverSeverity::Warn),
        (Some("error"), CoverSeverity::Error),
    ] {
        let mut decls_ = decls();
        link_decl(&mut decls_, "spec", "grounds").cover = where_table(strength, &[]);
        let schema = Schema::validate(decls_, &spaces()).unwrap();
        let cover = grounds_cover(&schema);
        assert_eq!(cover.severity(), severity, "{strength:?}");
        assert_eq!(cover.selection(), None, "{strength:?}");
    }
}

#[test]
fn a_selection_of_names_on_a_link_into_a_book_is_refused() {
    let cases: [(&[&str], &[&str]); 2] = [(&["a"], &[]), (&[], &["a"])];
    for (include, exclude) in cases {
        let mut decls_ = decls();
        link_decl(&mut decls_, "spec", "grounds").cover = table(None, include, exclude);
        let problems = Schema::validate(decls_, &spaces()).unwrap_err().into_vec();
        assert!(
            matches!(&problems[..], [SchemaProblem::SelectionOnBookLink { book, link }]
                if book == "spec" && link.as_str() == "grounds"),
            "{problems:?}"
        );
    }
}

#[test]
fn a_where_on_a_link_to_artifacts_is_refused() {
    let mut decls_ = decls();
    link_decl(&mut decls_, "spec", "tests").cover = Some(CoverDecl::Table {
        strength: None,
        include: vec!["a".to_owned()],
        exclude: Vec::new(),
        parts: None,
        where_: vec![WhereDecl {
            field: "level".to_owned(),
            value: "high".to_owned(),
        }],
    });
    let problems = Schema::validate(decls_, &spaces()).unwrap_err().into_vec();
    assert!(
        matches!(&problems[..], [SchemaProblem::WhereOnArtifactLink { book, link }]
            if book == "spec" && link.as_str() == "tests"),
        "{problems:?}"
    );
}

#[test]
fn a_condition_that_cannot_be_read_against_the_target_is_a_problem_each() {
    let mut decls_ = decls();
    link_decl(&mut decls_, "spec", "grounds").cover = where_table(
        None,
        &[
            ("nowhere", "x"),
            ("level", "medium"),
            ("note", "  "),
            ("count", "many"),
        ],
    );
    let problems = Schema::validate(decls_, &spaces()).unwrap_err().into_vec();
    let found: Vec<_> = problems
        .iter()
        .map(|problem| match problem {
            SchemaProblem::BadWhere {
                book,
                link,
                target,
                field,
                why,
                ..
            } if book == "spec" && link.as_str() == "grounds" && target.as_str() == "finding" => {
                (field.as_str(), why.clone())
            }
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        found,
        [
            ("nowhere", WhereMiss::NoSuchField),
            (
                "level",
                WhereMiss::NotOfField(Box::new(WantMiss::Value(ValueMiss::NotInEnum(
                    WordMiss::Outside
                ))))
            ),
            ("note", WhereMiss::EmptyValue),
            (
                "count",
                WhereMiss::NotOfField(Box::new(WantMiss::Value(ValueMiss::NotOfType)))
            ),
        ]
    );
}

#[test]
fn a_target_book_with_a_problem_of_its_own_gets_no_problem_of_a_where() {
    let mut decls_ = decls();
    link_decl(&mut decls_, "spec", "grounds").cover = where_table(None, &[("nowhere", "x")]);
    decls_
        .iter_mut()
        .find(|b| b.name == "finding")
        .expect("the fixtures declare it")
        .fields
        .push(FieldEntryDecl {
            name: "broken".to_owned(),
            ty: FieldTypeDecl::Word("nonsense".to_owned()),
            presence: FieldPresence::Optional,
        });
    let problems = Schema::validate(decls_, &spaces()).unwrap_err().into_vec();
    assert!(
        !problems
            .iter()
            .any(|problem| matches!(problem, SchemaProblem::BadWhere { .. })),
        "{problems:?}"
    );
    assert!(!problems.is_empty());
}

#[test]
fn a_link_that_has_a_problem_of_its_own_asks_nothing() {
    // A space no adapter offers, a cover that is refused, a link that is no link to
    // artifacts: none is asked, and `declared` tells the problem of each once.
    let mut decls_ = decls();
    link_decl(&mut decls_, "spec", "tests").space = Some("nowhere".to_owned());
    link_decl(&mut decls_, "spec", "tests").cover = table(None, &["a"], &[]);
    link_decl(&mut decls_, "spec", "grounds").cover = table(None, &["b"], &[]);
    let decl = ShelfDecl::of_books(decls_.clone());
    assert!(Schema::selection_asks(&decl, &spaces(), &BuiltinPresets::new()).is_empty());
    let problems = declared_with(decls_, &SelectionChecks::new()).unwrap_err();
    assert_eq!(problems.len(), 2, "{problems:?}");
}
