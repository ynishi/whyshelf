//! Tests of the schema.

use super::*;
use crate::domain::shelf::fixtures_tests::{decls, eid, path, spaces};

#[test]
fn when_unresolved_is_error_for_every_meaning() {
    for means in Propagation::ALL {
        assert_eq!(means.when_unresolved(), FaultSeverity::Error, "{means:?}");
    }
}

/// The declaration checked against the spaces of the fixtures (`file`, `other`).
#[allow(clippy::result_large_err)]
fn validate(decls: Vec<BookSchemaDecl>) -> Result<Schema, NonEmptyVec<SchemaProblem>> {
    Schema::validate(decls, &spaces())
}

fn problems_of(decls: Vec<BookSchemaDecl>) -> Vec<SchemaProblem> {
    validate(decls).unwrap_err().into_vec()
}

fn book(name: &str, dir: &str, prefix: &str) -> BookSchemaDecl {
    BookSchemaDecl {
        name: name.to_owned(),
        dir: dir.to_owned(),
        scope: Default::default(),
        key: KeyPatternDecl::Prefixed {
            prefix: prefix.to_owned(),
        },
        description: None,
        fields: Vec::new(),
        links: Vec::new(),
    }
}

fn text_field(name: &str) -> FieldEntryDecl {
    FieldEntryDecl {
        name: name.to_owned(),
        ty: FieldTypeDecl::Word("text".to_owned()),
        presence: FieldPresence::Optional,
    }
}

fn link_to(name: &str, target: &str, propagation: Propagation) -> LinkEntryDecl {
    LinkEntryDecl {
        name: name.to_owned(),
        target: LinkTargetDecl::Book(target.to_owned()),
        cardinality: Cardinality::Many,
        propagation,
        space: None,
        compare: None,
        cover: None,
    }
}

#[test]
fn a_sound_declaration_makes_a_schema() {
    let schema = validate(decls()).unwrap();
    assert_eq!(schema.books().len(), 3);
    let finding = schema.book("finding").unwrap();
    assert_eq!(finding.name().as_str(), "finding");
    assert_eq!(finding.dir().to_string(), "findings");
    assert_eq!(finding.fields().len(), 6);
    assert_eq!(finding.links().len(), 3);
}

#[test]
fn an_empty_declaration_is_a_schema_with_no_book() {
    assert!(validate(Vec::new()).unwrap().books().is_empty());
}

#[test]
fn names_follow_their_grammar() {
    assert!(BookName::new("finding-2_x").is_ok());
    assert_eq!(BookName::new(""), Err(NameProblem::Empty));
    assert_eq!(
        BookName::new("Finding"),
        Err(NameProblem::BadChar { ch: 'F' })
    );
    assert_eq!(
        BookName::new(&"a".repeat(65)),
        Err(NameProblem::TooLong { len: 65, max: 64 })
    );
    assert!(BookName::new(&"a".repeat(64)).is_ok());
}

#[test]
fn id_and_key_are_reserved_for_fields_and_links_only() {
    assert_eq!(
        EntryName::new("id"),
        Err(NameProblem::Reserved {
            name: "id".to_owned()
        })
    );
    assert!(EntryName::new("key").is_err());
    // A book may be called `key`: it is not an entry of a front matter.
    assert!(BookName::new("key").is_ok());
    assert!(FieldWord::new("id").is_ok());
}

#[test]
fn bad_names_are_reported_where_they_were_written() {
    let mut d = vec![book("Bad Book", "a", "AA")];
    d.push(BookSchemaDecl {
        fields: vec![text_field("Title"), text_field("id")],
        links: vec![
            link_to("Up", "ok", Propagation::Informs),
            link_to("down", "No Such", Propagation::Informs),
            link_to("key", "ok", Propagation::Informs),
        ],
        ..book("ok", "b", "BB")
    });
    d.push(BookSchemaDecl {
        fields: vec![FieldEntryDecl {
            name: "level".to_owned(),
            ty: FieldTypeDecl::Enum(vec!["Low".to_owned(), "high".to_owned()]),
            presence: FieldPresence::Optional,
        }],
        ..book("third", "c", "CC")
    });
    let problems = problems_of(d);
    let place = |p: &SchemaProblem| match p {
        SchemaProblem::BadName { place, .. } => Some(place.clone()),
        _ => None,
    };
    let places: Vec<NamePlace> = problems.iter().filter_map(place).collect();
    assert!(places.contains(&NamePlace::Book));
    assert!(
        places
            .iter()
            .filter(|p| matches!(p, NamePlace::Field { .. }))
            .count()
            == 2
    );
    assert!(
        places
            .iter()
            .filter(|p| matches!(p, NamePlace::Link { .. }))
            .count()
            == 2
    );
    assert!(
        places
            .iter()
            .any(|p| matches!(p, NamePlace::LinkTarget { .. }))
    );
    assert!(
        places
            .iter()
            .any(|p| matches!(p, NamePlace::EnumWord { .. }))
    );
    assert!(problems.iter().any(|p| matches!(
        p,
        SchemaProblem::BadName {
            why: NameProblem::Reserved { .. },
            ..
        }
    )));
}

#[test]
fn a_directory_must_be_a_relative_path() {
    for dir in ["/abs", "a//b", "a/../b", "", "a/"] {
        let problems = problems_of(vec![book("one", dir, "AA")]);
        assert!(
            matches!(problems.as_slice(), [SchemaProblem::BadDir { .. }]),
            "{dir}: {problems:?}"
        );
    }
}

#[test]
fn a_key_prefix_must_follow_its_grammar() {
    let too_long = "A".repeat(17);
    for prefix in ["fr", "1A", "", "A-B", too_long.as_str()] {
        let problems = problems_of(vec![book("one", "a", prefix)]);
        assert!(
            matches!(problems.as_slice(), [SchemaProblem::BadKeyPrefix { .. }]),
            "{prefix}: {problems:?}"
        );
    }
    assert!(validate(vec![book("one", "a", &"A".repeat(16))]).is_ok());
}

#[test]
fn an_enum_must_list_a_word() {
    let mut d = book("one", "a", "AA");
    d.fields.push(FieldEntryDecl {
        name: "level".to_owned(),
        ty: FieldTypeDecl::Enum(Vec::new()),
        presence: FieldPresence::Required,
    });
    let problems = problems_of(vec![d]);
    assert!(matches!(
        problems.as_slice(),
        [SchemaProblem::EmptyEnum { .. }]
    ));
}

#[test]
fn a_book_declared_twice_is_reported_once() {
    let problems = problems_of(vec![
        book("one", "a", "AA"),
        book("one", "b", "BB"),
        book("one", "c", "CC"),
    ]);
    let twice: Vec<_> = problems
        .iter()
        .filter(|p| matches!(p, SchemaProblem::DuplicateBook { .. }))
        .collect();
    assert_eq!(twice.len(), 1);
}

#[test]
fn a_field_or_a_link_written_twice_is_reported() {
    let mut d = book("one", "a", "AA");
    d.fields = vec![text_field("title"), text_field("title")];
    d.links = vec![
        link_to("up", "one", Propagation::Informs),
        link_to("up", "one", Propagation::Informs),
    ];
    let problems = problems_of(vec![d]);
    assert!(
        problems
            .iter()
            .any(|p| matches!(p, SchemaProblem::DuplicateField { .. }))
    );
    assert!(
        problems
            .iter()
            .any(|p| matches!(p, SchemaProblem::DuplicateLink { .. }))
    );
}

#[test]
fn a_name_cannot_be_a_field_and_a_link() {
    let mut d = book("one", "a", "AA");
    d.fields = vec![text_field("up")];
    d.links = vec![link_to("up", "one", Propagation::Informs)];
    let problems = problems_of(vec![d]);
    assert!(matches!(
        problems.as_slice(),
        [SchemaProblem::NameCollision { .. }]
    ));
}

#[test]
fn a_link_into_an_undeclared_book_is_reported() {
    let mut d = book("one", "a", "AA");
    d.links = vec![link_to("up", "nowhere", Propagation::Depends)];
    let problems = problems_of(vec![d]);
    assert!(matches!(
        problems.as_slice(),
        [SchemaProblem::UnknownLinkTarget { target, .. }] if target.as_str() == "nowhere"
    ));
}

#[test]
fn books_cannot_share_a_key_prefix() {
    let problems = problems_of(vec![
        book("one", "a", "SP"),
        book("two", "b", "SP"),
        book("three", "c", "SP"),
        book("four", "d", "OK"),
    ]);
    match problems.as_slice() {
        [problem @ SchemaProblem::PrefixClash { prefix, books }] => {
            assert_eq!(prefix.as_str(), "SP");
            assert_eq!(books.len(), 3);
            // The books are named in words, by name, not as debug output.
            assert_eq!(
                problem.to_string(),
                "the books `one`, `three` and `two` use the key prefix `SP`"
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn slug_books_do_not_clash_on_a_prefix() {
    let mut a = book("one", "a", "AA");
    a.key = KeyPatternDecl::slug();
    let mut b = book("two", "b", "BB");
    b.key = KeyPatternDecl::slug();
    assert!(validate(vec![a, b]).is_ok());
}

#[test]
fn directories_cannot_be_the_same_or_nested() {
    for (a, b) in [("docs", "docs"), ("docs", "docs/sub"), ("docs/sub", "docs")] {
        let problems = problems_of(vec![book("one", a, "AA"), book("two", b, "BB")]);
        assert!(
            matches!(problems.as_slice(), [SchemaProblem::DirOverlap { .. }]),
            "{a} {b}: {problems:?}"
        );
    }
    // A shared name prefix is not nesting.
    assert!(validate(vec![book("one", "docs", "AA"), book("two", "docs-2", "BB")]).is_ok());
}

#[test]
fn a_replaces_link_must_stay_in_its_book() {
    let mut a = book("one", "a", "AA");
    a.links = vec![link_to("next", "two", Propagation::Replaces)];
    let problems = problems_of(vec![a, book("two", "b", "BB")]);
    assert!(matches!(
        problems.as_slice(),
        [SchemaProblem::ReplacesForeign { target, .. }] if target.as_str() == "two"
    ));

    let mut own = book("one", "a", "AA");
    own.links = vec![link_to("next", "one", Propagation::Replaces)];
    assert!(validate(vec![own]).is_ok());
}

fn artifact_link(name: &str, propagation: Propagation) -> LinkEntryDecl {
    LinkEntryDecl {
        name: name.to_owned(),
        target: LinkTargetDecl::Artifact,
        cardinality: Cardinality::Many,
        propagation,
        space: Some("file".to_owned()),
        compare: None,
        cover: None,
    }
}

#[test]
fn a_link_to_artifacts_names_a_space_the_adapters_offer() {
    let with_space = |space: Option<&str>| {
        let mut a = book("one", "a", "AA");
        let mut link = artifact_link("tests", Propagation::Depends);
        link.space = space.map(str::to_owned);
        a.links = vec![link];
        vec![a]
    };
    let schema = validate(with_space(Some("other"))).unwrap();
    assert_eq!(
        schema
            .book("one")
            .unwrap()
            .artifact_links()
            .get("tests")
            .unwrap()
            .space
            .as_str(),
        "other"
    );

    // No space: there is no space a link has when it names none.
    assert_eq!(
        problems_of(with_space(None)),
        [SchemaProblem::NoSpace {
            book: "one".to_owned(),
            link: EntryName::new("tests").unwrap(),
        }]
    );
    // A space no adapter offers.
    let problems = problems_of(with_space(Some("rust-item")));
    assert!(
        matches!(problems.as_slice(), [SchemaProblem::UnknownSpace { space, offered, .. }]
            if space.as_str() == "rust-item" && offered == "`file`, `other`"),
        "{problems:?}"
    );
    assert!(problems[0].to_string().contains("no adapter offers"));
    // Offered by none at all.
    let problems = Schema::validate(with_space(Some("file")), &KnownSpaces::default())
        .unwrap_err()
        .into_vec();
    assert!(matches!(
        problems.as_slice(),
        [SchemaProblem::UnknownSpace { offered, .. }] if offered == "none"
    ));
    // A space kept for later is refused by a word of its own, with what it is kept
    // for, and one neither offered nor kept stays an unknown one.
    let kept = KnownSpaces::new(
        BTreeSet::from([Space::new("file").unwrap()]),
        BTreeMap::from([(
            Space::new("later").unwrap(),
            NonBlank::new("a later form").unwrap(),
        )]),
    )
    .unwrap();
    let problems = Schema::validate(with_space(Some("later")), &kept)
        .unwrap_err()
        .into_vec();
    assert!(
        matches!(problems.as_slice(), [SchemaProblem::ReservedSpace { space, held_for, .. }]
            if space.as_str() == "later" && held_for.as_str() == "a later form"),
        "{problems:?}"
    );
    assert_eq!(
        problems[0].to_string(),
        "book `one`: the link `tests` names the space `later`, kept for a later form, which this whyshelf does not read yet"
    );
    let problems = Schema::validate(with_space(Some("other")), &kept)
        .unwrap_err()
        .into_vec();
    assert!(
        matches!(problems.as_slice(), [SchemaProblem::UnknownSpace { offered, .. }]
            if offered == "`file`"),
        "{problems:?}"
    );
    assert!(Schema::validate(with_space(Some("file")), &kept).is_ok());
    // A text that is no space.
    assert!(matches!(
        problems_of(with_space(Some("File"))).as_slice(),
        [SchemaProblem::BadSpace { why, .. }] if why.found == "File"
    ));
    // A link into a book takes none.
    let mut b = book("one", "a", "AA");
    let mut up = link_to("up", "one", Propagation::Depends);
    up.space = Some("file".to_owned());
    b.links = vec![up];
    assert_eq!(
        problems_of(vec![b]),
        [SchemaProblem::SpaceOnBookLink {
            book: "one".to_owned(),
            link: EntryName::new("up").unwrap(),
        }]
    );
}

#[test]
fn a_link_to_artifacts_depends_or_informs_and_is_kept_apart_from_links_into_books() {
    let mut a = book("one", "a", "AA");
    a.links = vec![
        artifact_link("tests", Propagation::Depends),
        artifact_link("code", Propagation::Informs),
        link_to("up", "one", Propagation::Depends),
    ];
    let schema = validate(vec![a]).unwrap();
    let one = schema.book("one").unwrap();
    assert_eq!(one.links().len(), 1);
    assert_eq!(one.artifact_links().len(), 2);
    assert_eq!(
        one.artifact_links().get("tests").unwrap().propagation,
        ArtifactPropagation::Depends
    );
    assert_eq!(
        one.artifact_links().get("code").unwrap().propagation,
        ArtifactPropagation::Informs
    );
}

#[test]
fn a_link_to_artifacts_that_replaces_is_refused() {
    let mut a = book("one", "a", "AA");
    a.links = vec![artifact_link("old", Propagation::Replaces)];
    let problems = problems_of(vec![a]);
    assert!(matches!(
        problems.as_slice(),
        [SchemaProblem::ArtifactReplaces { link, .. }] if link.as_str() == "old"
    ));
}

#[test]
fn a_name_is_one_link_whether_it_points_at_a_book_or_at_artifacts() {
    let mut a = book("one", "a", "AA");
    a.links = vec![
        link_to("up", "one", Propagation::Depends),
        artifact_link("up", Propagation::Depends),
    ];
    assert!(matches!(
        problems_of(vec![a]).as_slice(),
        [SchemaProblem::DuplicateLink { .. }]
    ));
}

#[test]
fn no_book_is_named_with_the_word_for_artifacts() {
    assert!(matches!(
        problems_of(vec![book(ARTIFACT_TARGET, "a", "AA")]).as_slice(),
        [SchemaProblem::ReservedBookName]
    ));
}

#[test]
fn every_problem_is_returned_at_once() {
    let mut a = book("one", "/abs", "aa");
    a.fields = vec![text_field("id"), text_field("title"), text_field("title")];
    a.links = vec![link_to("title", "nowhere", Propagation::Replaces)];
    let b = book("one", "x", "BB");
    let problems = problems_of(vec![a, b]);
    // BadDir, BadKeyPrefix, reserved, DuplicateField, NameCollision, DuplicateBook,
    // UnknownLinkTarget, ReplacesForeign.
    assert!(problems.len() >= 8, "{problems:?}");
    let has = |f: fn(&SchemaProblem) -> bool| problems.iter().any(f);
    assert!(has(|p| matches!(p, SchemaProblem::BadDir { .. })));
    assert!(has(|p| matches!(p, SchemaProblem::BadKeyPrefix { .. })));
    assert!(has(|p| matches!(p, SchemaProblem::DuplicateField { .. })));
    assert!(has(|p| matches!(p, SchemaProblem::NameCollision { .. })));
    assert!(has(|p| matches!(p, SchemaProblem::DuplicateBook { .. })));
    assert!(has(|p| matches!(
        p,
        SchemaProblem::UnknownLinkTarget { .. }
    )));
    assert!(has(|p| matches!(p, SchemaProblem::ReplacesForeign { .. })));
}

#[test]
fn membership_is_the_book_whose_directory_a_file_is_under() {
    let schema = validate(decls()).unwrap();
    let of = |p: &str| schema.membership(&path(p));
    let book = |name: &str| Membership::In(schema.book(name).unwrap());
    assert_eq!(of("findings/fr-1.md"), book("finding"));
    assert_eq!(of("findings/deep/er/fr-1.md"), book("finding"));
    assert_eq!(of("designs/x.md"), book("design"));
    assert_eq!(of("readme.md"), Membership::Outside);
    assert_eq!(of("findings"), Membership::Outside);
    assert_eq!(of("findings-old/fr-1.md"), Membership::Outside);
    assert_eq!(of("docs/findings/fr-1.md"), Membership::Outside);
}

#[test]
fn a_prefixed_key_has_one_spelling() {
    let pattern = KeyPattern::Prefixed(KeyPrefix::new("FR").unwrap());
    assert_eq!(pattern.parse("FR-12").unwrap().to_string(), "FR-12");
    assert_eq!(pattern.parse("FR-012"), Err(KeyProblem::NumberLeadingZero));
    assert_eq!(pattern.parse("FR-0"), Err(KeyProblem::NumberLeadingZero));
    assert_eq!(
        pattern.parse("FR-1234567890123456789").unwrap().to_string(),
        "FR-1234567890123456789"
    );
    assert_eq!(
        pattern.parse("FR-12345678901234567890"),
        Err(KeyProblem::NumberTooLong { len: 20, max: 19 })
    );
}

#[test]
fn a_prefixed_key_may_end_in_a_name() {
    let pattern = KeyPattern::Prefixed(KeyPrefix::new("FR").unwrap());
    let form = pattern.parse("FR-LATENCY-BUDGET_2").unwrap();
    assert_eq!(form.to_string(), "FR-LATENCY-BUDGET_2");
    assert!(matches!(
        form,
        KeyForm::Prefixed {
            tail: KeyTail::Name(_),
            ..
        }
    ));
}

#[test]
fn a_prefixed_key_is_refused_when_it_is_malformed() {
    let pattern = KeyPattern::Prefixed(KeyPrefix::new("FR").unwrap());
    assert_eq!(pattern.parse(""), Err(KeyProblem::Empty));
    assert_eq!(pattern.parse("FR12"), Err(KeyProblem::NoSeparator));
    assert!(matches!(
        pattern.parse("fr-1"),
        Err(KeyProblem::BadPrefix { .. })
    ));
    assert!(matches!(
        pattern.parse("SP-1"),
        Err(KeyProblem::WrongPrefix { .. })
    ));
    for tail in ["", "1A", "a", "-1", "A b"] {
        assert!(
            matches!(
                pattern.parse(&format!("FR-{tail}")),
                Err(KeyProblem::BadTail { .. })
            ),
            "{tail}"
        );
    }
    assert!(matches!(
        pattern.parse(&format!("FR-A{}", "B".repeat(64))),
        Err(KeyProblem::BadTail { .. })
    ));
}

#[test]
fn a_prefixed_key_is_never_taken_for_a_short_id() {
    // `CAFE-1234` is hexadecimal around its hyphen, but the hyphen keeps it out of
    // the form of a short id, so a lookup never reads it as one.
    assert!(!ShortId::looks_like("CAFE-1234"));
    assert!(!ShortId::looks_like("DEAD-BEEF"));
    let pattern = KeyPattern::Prefixed(KeyPrefix::new("CAFE").unwrap());
    assert!(pattern.parse("CAFE-1234").is_ok());
}

#[test]
fn a_slug_follows_the_rules_of_an_alias_and_one_more() {
    let slug = KeyPattern::Slug;
    assert!(slug.parse("cache/timeout").is_ok());
    assert!(slug.parse("a.b-c_d/e").is_ok());
    // As an alias, these are fine.
    assert!(slug.parse("cafe-babe").is_ok());
    assert!(slug.parse("v20240101").is_ok());
    assert_eq!(slug.parse(""), Err(KeyProblem::Empty));
    assert_eq!(slug.parse("a//b"), Err(KeyProblem::SlugEmptySegment));
    assert_eq!(slug.parse("/a"), Err(KeyProblem::SlugEmptySegment));
    assert_eq!(slug.parse("a/"), Err(KeyProblem::SlugEmptySegment));
    assert_eq!(slug.parse("a b"), Err(KeyProblem::SlugBadChar { ch: ' ' }));
    assert_eq!(slug.parse("Abc"), Err(KeyProblem::SlugBadChar { ch: 'A' }));
    assert_eq!(slug.parse("a:b"), Err(KeyProblem::SlugBadChar { ch: ':' }));
    assert_eq!(
        slug.parse(&"a".repeat(129)),
        Err(KeyProblem::SlugTooLong { len: 129, max: 128 })
    );
    assert!(slug.parse(&"a".repeat(128)).is_ok());
}

#[test]
fn a_slug_is_never_a_short_id() {
    let slug = KeyPattern::Slug;
    for text in ["deadbeef", "DEADBEEF", "0123456789abcdef0123456789abcdef"] {
        assert_eq!(
            slug.parse(text),
            Err(KeyProblem::SlugLooksLikeShortId),
            "{text}"
        );
    }
}

#[test]
fn a_slug_is_never_a_uuid() {
    let slug = KeyPattern::Slug;
    let uuid = eid(42).to_string();
    assert_eq!(slug.parse(&uuid), Err(KeyProblem::SlugLooksLikeUuid));
    // Any UUID-shaped text, whatever its version.
    assert_eq!(
        slug.parse("12345678-1234-4234-8234-123456789abc"),
        Err(KeyProblem::SlugLooksLikeUuid)
    );
    // One group short of a UUID is an alias-like slug.
    assert!(slug.parse("12345678-1234-4234-8234").is_ok());
}

#[test]
fn a_cardinality_admits_its_counts() {
    assert!(Cardinality::One.admits(1));
    assert!(!Cardinality::One.admits(0));
    assert!(!Cardinality::One.admits(2));
    assert!(Cardinality::Optional.admits(0));
    assert!(Cardinality::Optional.admits(1));
    assert!(!Cardinality::Optional.admits(2));
    assert!(Cardinality::Many.admits(0));
    assert!(Cardinality::Many.admits(9));
    assert!(!Cardinality::AtLeastOne.admits(0));
    assert!(Cardinality::AtLeastOne.admits(3));
}

#[test]
fn a_book_dir_knows_what_is_under_it() {
    let docs = BookDir::new("docs").unwrap();
    let sub = BookDir::new("docs/sub").unwrap();
    assert!(docs.contains(&path("docs/a.md")));
    assert!(!docs.contains(&path("docs")));
    assert!(!docs.contains(&path("docsx/a.md")));
    assert!(docs.overlaps(&sub));
    assert!(sub.overlaps(&docs));
    assert!(docs.overlaps(&docs));
    assert!(!docs.overlaps(&BookDir::new("other").unwrap()));
}

#[test]
fn a_description_is_kept_as_written() {
    let decls = vec![BookSchemaDecl {
        description: Some("what was seen, and how it is known".to_owned()),
        ..book("a", "a", "A")
    }];
    let schema = validate(decls).unwrap();
    assert_eq!(
        schema.book("a").unwrap().description().map(|d| d.as_str()),
        Some("what was seen, and how it is known")
    );
    // A character that shows nothing beside a visible one is kept, as written.
    assert!(BookDescription::new("a\u{200B}b").is_ok());
    assert!(BookDescription::new("  indented, with spaces  ").is_ok());
    let none = validate(vec![book("a", "a", "A")]).unwrap();
    assert_eq!(none.book("a").unwrap().description(), None);
}

#[test]
fn a_blank_or_two_line_description_is_refused() {
    for (text, why) in [
        ("", DescriptionProblem::Blank),
        ("  \t ", DescriptionProblem::Blank),
        ("one line\nand another", DescriptionProblem::MoreThanOneLine),
        ("one line\r\n", DescriptionProblem::MoreThanOneLine),
        ("one\u{2028}two", DescriptionProblem::MoreThanOneLine),
        ("one\u{2029}two", DescriptionProblem::MoreThanOneLine),
        ("one\u{85}two", DescriptionProblem::MoreThanOneLine),
        ("\u{200B}", DescriptionProblem::Blank),
        (
            " \u{200C}\u{200D}\u{2060}\u{FEFF} ",
            DescriptionProblem::Blank,
        ),
        ("\u{B}\u{C}", DescriptionProblem::Blank),
        ("a\tb", DescriptionProblem::ControlCharacter { ch: '\t' }),
        (
            "abc \u{202E}fed",
            DescriptionProblem::ControlCharacter { ch: '\u{202E}' },
        ),
        (
            "a\u{2067}b",
            DescriptionProblem::ControlCharacter { ch: '\u{2067}' },
        ),
        (
            "a\u{B}b",
            DescriptionProblem::ControlCharacter { ch: '\u{B}' },
        ),
        (
            "a\u{C}b",
            DescriptionProblem::ControlCharacter { ch: '\u{C}' },
        ),
        (
            "red \u{1B}[31m",
            DescriptionProblem::ControlCharacter { ch: '\u{1B}' },
        ),
        (
            "a\u{0}b",
            DescriptionProblem::ControlCharacter { ch: '\u{0}' },
        ),
        (
            "a\u{9B}b",
            DescriptionProblem::ControlCharacter { ch: '\u{9B}' },
        ),
    ] {
        let decls = vec![BookSchemaDecl {
            description: Some(text.to_owned()),
            ..book("a", "a", "A")
        }];
        assert_eq!(
            problems_of(decls),
            [SchemaProblem::BadDescription {
                book: "a".to_owned(),
                why,
            }],
            "{text:?}"
        );
    }
}

#[test]
fn the_order_of_the_declaration_is_kept() {
    let decls = vec![
        BookSchemaDecl {
            fields: vec![text_field("zeta"), text_field("alpha")],
            links: vec![
                link_to("up", "b", Propagation::Informs),
                LinkEntryDecl {
                    target: LinkTargetDecl::Artifact,
                    space: Some("file".to_owned()),
                    ..link_to("code", "b", Propagation::Informs)
                },
                link_to("also", "b", Propagation::Informs),
            ],
            ..book("z", "z", "Z")
        },
        book("b", "b", "B"),
    ];
    let schema = validate(decls).unwrap();
    let books: Vec<&str> = schema.books().keys().map(BookName::as_str).collect();
    assert_eq!(books, ["z", "b"]);
    assert!(schema.book("b").is_some() && schema.book("a").is_none());
    let z = schema.book("z").unwrap();
    let fields: Vec<&str> = z.fields().keys().map(EntryName::as_str).collect();
    assert_eq!(fields, ["zeta", "alpha"]);
    let links: Vec<(&str, bool)> = z
        .all_links()
        .iter()
        .map(|(n, l)| (n.as_str(), matches!(l, DeclaredLink::Artifact(_))))
        .collect();
    assert_eq!(links, [("up", false), ("code", true), ("also", false)]);
    // The links into books and to artifacts are views of that one list.
    let into_books: Vec<&str> = z.links().keys().map(EntryName::as_str).collect();
    assert_eq!(into_books, ["up", "also"]);
    assert!(z.artifact_links().contains_key("code") && !z.links().contains_key("code"));
    assert_eq!(z.artifact_links().len(), 1);
}

/// What kind of entry each entry of a book is, told from its own lists: the fields, then
/// the links in the order of the declaration.
fn declared_kinds(book: &BookSchema) -> Vec<(&str, &'static str)> {
    let fields = book.fields().keys().map(|name| (name.as_str(), "field"));
    let links = book.all_links().iter().map(|(name, link)| match link {
        DeclaredLink::Book(_) => (name.as_str(), "link"),
        DeclaredLink::Artifact(_) => (name.as_str(), "artifacts"),
    });
    fields.chain(links).collect()
}

fn kind_of(entry: DeclaredEntry<'_>) -> &'static str {
    match entry {
        DeclaredEntry::Field(_) => "field",
        DeclaredEntry::Link(_) => "link",
        DeclaredEntry::Artifacts(_) => "artifacts",
    }
}

#[test]
fn a_book_lists_each_entry_it_declares_once_fields_then_links_and_finds_each_by_its_name() {
    let schema = validate(decls()).unwrap();
    for book in schema.books().values() {
        let listed: Vec<(&str, &str)> = book
            .entries()
            .map(|(name, entry)| (name.as_str(), kind_of(entry)))
            .collect();
        assert_eq!(listed, declared_kinds(book), "{}", book.name());
        for (name, entry) in book.entries() {
            assert_eq!(book.entry(name.as_str()), Some((name, entry)), "{name}");
        }
        for undeclared in ["", "id", "key", "nowhere", "TITLE"] {
            assert_eq!(book.entry(undeclared), None, "{undeclared:?}");
        }
    }
    // The fixtures have the three kinds of entry, so none is left unchecked.
    let kinds: BTreeSet<&str> = schema
        .books()
        .values()
        .flat_map(|book| book.entries().map(|(_, entry)| kind_of(entry)))
        .collect();
    assert_eq!(kinds, BTreeSet::from(["field", "link", "artifacts"]));
}

#[test]
fn an_entry_found_by_name_is_the_declaration_it_names() {
    let schema = validate(decls()).unwrap();
    let spec = schema.book("spec").unwrap();
    let Some((name, DeclaredEntry::Field(decl))) = spec.entry("title") else {
        panic!("a field");
    };
    assert_eq!(
        (name.as_str(), decl),
        ("title", spec.fields().get("title").unwrap())
    );
    let Some((_, DeclaredEntry::Link(kind))) = spec.entry("grounds") else {
        panic!("a link into a book");
    };
    assert_eq!(Some(kind), spec.links().get("grounds"));
    let Some((_, DeclaredEntry::Artifacts(kind))) = spec.entry("tests") else {
        panic!("a link to artifacts");
    };
    assert_eq!(Some(kind), spec.artifact_links().get("tests"));
}

#[test]
fn the_book_a_file_is_under_is_the_first_whose_directory_takes_it_whatever_is_kept_with_it() {
    let schema = validate(decls()).unwrap();
    for file in [
        "findings/fr-1.md",
        "specs/deep/sp-1.md",
        "designs/x.md",
        "readme.md",
        "findings",
    ] {
        let kept = first_taking(
            schema.books().values().map(|book| (book, book.name())),
            &path(file),
        );
        let under = schema.book_of(&path(file)).map(BookSchema::name);
        assert_eq!(kept, under, "{file}");
    }
}

#[test]
fn the_fields_of_tags_of_a_book_are_those_that_read_a_word_of_a_vocabulary() {
    let schema = crate::domain::shelf::tags_fixtures_tests::tagged_schema();
    let of = |book: &str| -> Vec<(String, String)> {
        schema
            .book(book)
            .unwrap()
            .tag_fields()
            .into_iter()
            .map(|(field, vocabulary)| (field.to_string(), vocabulary.name().to_string()))
            .collect()
    };
    // The findings' text, list, enum and other fields hold no tag; `about` does.
    assert_eq!(of("finding"), [("about".to_owned(), "topics".to_owned())]);
    assert_eq!(of("spec"), [("about".to_owned(), "topics".to_owned())]);
    assert!(of("design").is_empty());
}
