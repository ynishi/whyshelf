//! The words of a declaration for a count, a type and a meaning: what each reads
//! back to, what the one reader ([`read_word`]) refuses, and how a refusal is told.

use super::*;
use crate::domain::shelf::fixtures_tests::spaces;

fn word_of<T: Words>(values: &[T]) -> Vec<&'static str> {
    values.iter().map(|value| value.word()).collect()
}

#[test]
fn every_value_of_a_type_reads_back_from_its_word_and_no_other_text_does() {
    for scalar in ScalarType::ALL {
        assert_eq!(ScalarType::from_word(scalar.word()), Some(scalar));
    }
    for count in Cardinality::ALL {
        assert_eq!(Cardinality::from_word(count.word()), Some(count));
    }
    for means in Propagation::ALL {
        assert_eq!(Propagation::from_word(means.word()), Some(means));
    }
    for unknown in ["", "several", "One", " one", "one ", "AT-LEAST-ONE", "enum"] {
        assert_eq!(Cardinality::from_word(unknown), None, "{unknown:?}");
        assert_eq!(ScalarType::from_word(unknown), None, "{unknown:?}");
        assert_eq!(Propagation::from_word(unknown), None, "{unknown:?}");
    }
}

#[test]
fn the_words_of_the_entries_of_a_book_read_back_by_the_same_search() {
    for value in WithoutFrontMatter::ALL {
        assert_eq!(read_book_word(value.word(), "b"), Ok(value));
    }
    for value in KeyWord::ALL {
        assert_eq!(read_book_word(value.word(), "b"), Ok(value));
    }
    assert_eq!(word_of(&WithoutFrontMatter::ALL), ["invalid", "skip"]);
    assert_eq!(word_of(&KeyWord::ALL), ["slug"]);
}

#[test]
fn a_word_an_entry_of_a_book_does_not_take_is_refused_naming_the_book_and_the_entry() {
    for unknown in ["", "maybe", "Skip", " skip", "slug "] {
        assert_eq!(
            read_book_word::<WithoutFrontMatter>(unknown, "spec"),
            Err(SchemaProblem::UnknownBookWord {
                book: "spec".to_owned(),
                entry: BookEntry::WithoutFrontMatter,
                word: unknown.to_owned(),
            }),
            "{unknown:?}"
        );
    }
    assert_eq!(
        read_book_word::<KeyWord>("uuid", "spec"),
        Err(SchemaProblem::UnknownBookWord {
            book: "spec".to_owned(),
            entry: BookEntry::Key,
            word: "uuid".to_owned(),
        })
    );
}

#[test]
fn a_refused_word_of_an_entry_of_a_book_says_what_the_entry_takes() {
    assert_eq!(
        read_book_word::<WithoutFrontMatter>("maybe", "spec")
            .expect_err("a refusal")
            .to_string(),
        "book `spec`: `without_front_matter` is \"maybe\", and it takes \"invalid\" or \"skip\""
    );
    assert_eq!(
        read_book_word::<KeyWord>("uuid", "spec")
            .expect_err("a refusal")
            .to_string(),
        "book `spec`: `key` is \"uuid\", and it takes \"slug\" or a table { prefix = \"...\" }"
    );
}

#[test]
fn an_entry_names_itself_and_what_it_takes_from_the_words_of_its_type() {
    assert_eq!(BookEntry::WithoutFrontMatter.name(), "without_front_matter");
    assert_eq!(BookEntry::Key.name(), "key");
    assert_eq!(BookEntry::Key.to_string(), "key");
    assert_eq!(
        BookEntry::WithoutFrontMatter.accepted(),
        "\"invalid\" or \"skip\""
    );
    assert_eq!(
        BookEntry::Key.accepted(),
        "\"slug\" or a table { prefix = \"...\" }"
    );
    assert_eq!(WithoutFrontMatter::ENTRY, BookEntry::WithoutFrontMatter);
    assert_eq!(KeyWord::ENTRY, BookEntry::Key);
}

#[test]
fn a_key_is_written_as_a_word_and_a_pattern_has_the_word_it_was_read_from() {
    let slug = KeyPatternDecl::slug();
    assert_eq!(slug, KeyPatternDecl::Word(KeyWord::Slug.word().to_owned()));
    let mut problems = Vec::new();
    let read = read_key_pattern("b", &slug, &mut problems);
    assert_eq!(read, Some(KeyPattern::Slug));
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(KeyPattern::Slug.word(), Some("slug"));
    let prefixed = read_key_pattern(
        "b",
        &KeyPatternDecl::Prefixed {
            prefix: "N".to_owned(),
        },
        &mut problems,
    )
    .expect("a prefixed key");
    assert_eq!(prefixed.word(), None);
}

#[test]
fn a_word_of_a_key_that_is_none_is_a_problem_and_leaves_the_pattern_out() {
    let mut problems = Vec::new();
    let read = read_key_pattern("b", &KeyPatternDecl::Word("uuid".to_owned()), &mut problems);
    assert_eq!(read, None);
    assert_eq!(
        problems,
        [SchemaProblem::UnknownBookWord {
            book: "b".to_owned(),
            entry: BookEntry::Key,
            word: "uuid".to_owned(),
        }]
    );
}

#[test]
fn the_words_are_those_a_declaration_writes_and_each_is_one_value() {
    assert_eq!(
        word_of(&ScalarType::ALL),
        ["text", "line", "integer", "bool", "list"]
    );
    assert_eq!(
        word_of(&Cardinality::ALL),
        ["one", "optional", "many", "at-least-one"]
    );
    assert_eq!(
        word_of(&Propagation::ALL),
        ["depends", "informs", "replaces"]
    );
}

#[test]
fn the_word_of_a_field_type_is_that_of_its_scalar_or_enum() {
    for scalar in ScalarType::ALL {
        assert_eq!(FieldType::Scalar(scalar).word(), scalar.word());
    }
    let set = std::iter::once(FieldWord::new("low").unwrap()).collect();
    let ty = FieldType::Enum(NonEmptySet::from_set(set).unwrap());
    assert_eq!(ty.word(), "enum");
}

#[test]
fn the_word_of_a_field_type_is_the_word_of_its_kind() {
    let words = NonEmptySet::new(FieldWord::new("low").unwrap(), []);
    let vocabulary = Vocabulary::new(VocabularyName::new("topics").unwrap(), words.clone());
    let types = ScalarType::ALL
        .map(FieldType::Scalar)
        .into_iter()
        .chain([FieldType::Enum(words), FieldType::Tags(vocabulary)]);
    let said: Vec<&str> = types
        .map(|ty| {
            assert_eq!(ty.word(), ty.kind().word(), "{ty:?}");
            ty.word()
        })
        .collect();
    assert_eq!(
        said,
        ["text", "line", "integer", "bool", "list", "enum", "tags"]
    );
}

#[test]
fn a_count_says_in_words_how_many_it_admits() {
    let said: Vec<(&str, &str)> = Cardinality::ALL
        .into_iter()
        .map(|count| (count.word(), count.admits_in_words()))
        .collect();
    assert_eq!(
        said,
        [
            ("one", "exactly one"),
            ("optional", "none or one"),
            ("many", "any number"),
            ("at-least-one", "one or more"),
        ]
    );
}

#[test]
fn a_count_that_is_not_written_is_many() {
    assert_eq!(Cardinality::WHEN_UNWRITTEN, Cardinality::Many);
    let link = WrittenLinkDecl {
        name: "up".to_owned(),
        target: LinkTargetDecl::Book("b".to_owned()),
        count: None,
        means: Some("depends".to_owned()),
        preset: None,
        space: None,
        compare: None,
        ignore: None,
        cover: None,
    };
    let book = WrittenBookDecl {
        name: "b".to_owned(),
        dir: "b".to_owned(),
        scope: Default::default(),
        key: KeyPatternDecl::slug(),
        description: None,
        fields: Vec::new(),
        links: vec![link],
    };
    let decl = ShelfDecl {
        books: vec![book],
        ..ShelfDecl::default()
    };
    let expanded = expand(decl, &BuiltinPresets::new(), &spaces()).unwrap();
    assert_eq!(expanded.books()[0].links[0].cardinality, Cardinality::Many);
}

#[test]
fn a_link_put_back_into_words_expands_to_the_same_link() {
    for cardinality in Cardinality::ALL {
        for propagation in Propagation::ALL {
            let link = LinkEntryDecl {
                name: "up".to_owned(),
                target: LinkTargetDecl::Book("b".to_owned()),
                cardinality,
                propagation,
                space: None,
                compare: None,
                cover: None,
            };
            let written = WrittenLinkDecl::from(link.clone());
            assert_eq!(written.count.as_deref(), Some(cardinality.word()));
            assert_eq!(written.means.as_deref(), Some(propagation.word()));
            let book = WrittenBookDecl {
                name: "b".to_owned(),
                dir: "b".to_owned(),
                scope: Default::default(),
                key: KeyPatternDecl::slug(),
                description: None,
                fields: Vec::new(),
                links: vec![written],
            };
            let decl = ShelfDecl {
                books: vec![book],
                ..ShelfDecl::default()
            };
            let expanded = expand(decl, &BuiltinPresets::new(), &spaces()).unwrap();
            assert_eq!(expanded.books()[0].links, [link]);
        }
    }
}

#[test]
fn read_word_reads_a_word_or_says_where_it_was_refused() {
    let at = || WordAt::Field {
        book: "note".to_owned(),
        field: "n".to_owned(),
    };
    assert_eq!(
        read_word::<ScalarType>("integer", at()),
        Ok(ScalarType::Integer)
    );
    assert_eq!(
        read_word::<ScalarType>("number", at()),
        Err(SchemaProblem::UnknownWord {
            at: at(),
            word: "number".to_owned(),
            of: WordOf::Type,
        })
    );
    assert_eq!(
        read_word::<Cardinality>("none", at()),
        Err(SchemaProblem::UnknownWord {
            at: at(),
            word: "none".to_owned(),
            of: WordOf::Count,
        })
    );
    assert_eq!(
        read_word::<Propagation>("leans", at()),
        Err(SchemaProblem::UnknownWord {
            at: at(),
            word: "leans".to_owned(),
            of: WordOf::Means,
        })
    );
}

/// A book `note` with a field `n` of the type `ty` and a link `grounds` into itself
/// with this count and meaning, as written.
fn note(ty: &str, count: Option<&str>, means: &str) -> WrittenBookDecl {
    WrittenBookDecl {
        name: "note".to_owned(),
        dir: "notes".to_owned(),
        scope: Default::default(),
        key: KeyPatternDecl::slug(),
        description: None,
        fields: vec![FieldEntryDecl {
            name: "n".to_owned(),
            ty: FieldTypeDecl::Word(ty.to_owned()),
            presence: FieldPresence::Optional,
        }],
        links: vec![WrittenLinkDecl {
            name: "grounds".to_owned(),
            target: LinkTargetDecl::Book("note".to_owned()),
            count: count.map(str::to_owned),
            means: Some(means.to_owned()),
            preset: None,
            space: None,
            compare: None,
            ignore: None,
            cover: None,
        }],
    }
}

#[test]
fn a_word_that_is_none_is_a_problem_with_the_book_the_entry_and_the_words_it_takes() {
    let decl = ShelfDecl {
        books: vec![note("number", Some("several"), "leans")],
        ..ShelfDecl::default()
    };
    let found: Vec<String> = Schema::declared(
        decl,
        &BuiltinPresets::new(),
        &spaces(),
        &Default::default(),
        &Default::default(),
    )
    .unwrap_err()
    .into_vec()
    .iter()
    .map(ToString::to_string)
    .collect();
    assert_eq!(
        found,
        [
            "book `note`: the count of the link `grounds` is \"several\", and it takes one of \
             \"one\", \"optional\", \"many\", \"at-least-one\"",
            "book `note`: the meaning of the link `grounds` is \"leans\", and it takes one of \
             \"depends\", \"informs\", \"replaces\"",
            "book `note`: the type of the field `n` is \"number\", and it takes one of \
             \"text\", \"line\", \"integer\", \"bool\", \"list\"",
        ]
    );
}

#[test]
fn a_word_that_is_none_is_told_with_the_other_problems_of_the_declaration() {
    let mut bad_book = note("text", Some("one"), "depends");
    bad_book.name = "Bad Book".to_owned();
    let decl = ShelfDecl {
        books: vec![note("number", Some("several"), "depends"), bad_book],
        ..ShelfDecl::default()
    };
    let found = Schema::declared(
        decl,
        &BuiltinPresets::new(),
        &spaces(),
        &Default::default(),
        &Default::default(),
    )
    .unwrap_err()
    .into_vec();
    let words = found
        .iter()
        .filter(|p| matches!(p, SchemaProblem::UnknownWord { .. }))
        .count();
    assert_eq!(words, 2, "{found:?}");
    assert!(
        found.iter().any(|p| matches!(
            p,
            SchemaProblem::BadName {
                place: NamePlace::Book,
                ..
            }
        )),
        "{found:?}"
    );
}

/// The counts a link may be written with admit, as the table says. It pins what each
/// count admits as it is today; it is not the source of the rule, which is `admits`.
#[test]
fn each_count_admits_the_numbers_of_links_the_table_says() {
    let table: [(Cardinality, [bool; 4]); 4] = [
        // Counts 0, 1, 2 and 3.
        (Cardinality::One, [false, true, false, false]),
        (Cardinality::Optional, [true, true, false, false]),
        (Cardinality::Many, [true, true, true, true]),
        (Cardinality::AtLeastOne, [false, true, true, true]),
    ];
    for (count, admitted) in table {
        for (links, expected) in admitted.into_iter().enumerate() {
            assert_eq!(count.admits(links), expected, "{count:?} admits {links}");
        }
        let many = matches!(count, Cardinality::Many | Cardinality::AtLeastOne);
        assert_eq!(count.admits(usize::MAX), many, "{count:?}");
    }
    // A count left unwritten is any number, which admits a document with no link.
    assert!(Cardinality::WHEN_UNWRITTEN.admits(0));
    // The count of every one is in the table, so none is left out of it.
    assert_eq!(table.len(), Cardinality::ALL.len());
}

/// The strengths of a cover have their words in one table, as a count has: each reads
/// back from its word, and no other text does.
#[test]
fn every_strength_of_a_cover_reads_back_from_its_word_and_no_other_text_does() {
    assert_eq!(word_of(&CoverSeverity::ALL), ["warn", "error"]);
    assert_eq!(word_of(CoverSeverity::all()), ["warn", "error"]);
    for strength in CoverSeverity::ALL {
        assert_eq!(find_word::<CoverSeverity>(strength.word()), Some(strength));
        assert_eq!(
            CoverSeverity::read(&CoverDecl::Word(strength.word().to_owned())),
            Ok(Some(strength))
        );
    }
    for unknown in ["", "warning", "Warn", " warn", "error ", "ERROR", "true"] {
        assert_eq!(find_word::<CoverSeverity>(unknown), None, "{unknown:?}");
        assert_eq!(
            CoverSeverity::read(&CoverDecl::Word(unknown.to_owned())),
            Err(unknown.to_owned())
        );
    }
    // `true` is no word, and is the stronger strength.
    assert_eq!(
        CoverSeverity::read(&CoverDecl::Truth(true)),
        Ok(Some(CoverSeverity::Error))
    );
}
