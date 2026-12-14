//! Tests of `[check]`: a table that says nothing keeps the default `warn`, each word
//! of a strength is read, and a word that is none is a problem of the declaration that
//! says where it was written and keeps the default; `unmet` is read as a table of a
//! number of candidates, a name and a strength, and is held against the books.

use super::*;
use crate::domain::shelf::fixtures_tests::{decls, spaces};

fn read(word: Option<&str>) -> (CheckRules, Vec<SchemaProblem>) {
    let mut problems = Vec::new();
    let rules = CheckRules::read(
        &CheckDecl {
            absent: word.map(str::to_owned),
            ..CheckDecl::default()
        },
        &mut problems,
    );
    (rules, problems)
}

fn unmet(candidates: i64, field: &str, strength: Option<&str>) -> UnmetDecl {
    UnmetDecl {
        candidates,
        field: field.to_owned(),
        strength: strength.map(str::to_owned),
    }
}

fn read_unmet(decl: UnmetDecl) -> (CheckRules, Vec<SchemaProblem>) {
    let mut problems = Vec::new();
    let rules = CheckRules::read(
        &CheckDecl {
            unmet: Some(decl),
            ..CheckDecl::default()
        },
        &mut problems,
    );
    (rules, problems)
}

#[test]
fn a_table_that_says_nothing_keeps_the_default_warn() {
    assert_eq!(read(None), (CheckRules::default(), Vec::new()));
    assert_eq!(CheckRules::default().absent(), FaultSeverity::Warn);
}

#[test]
fn each_word_of_a_strength_is_read() {
    assert_eq!(read(Some("warn")).0.absent(), FaultSeverity::Warn);
    assert_eq!(read(Some("error")).0.absent(), FaultSeverity::Error);
    assert!(read(Some("error")).1.is_empty());
}

#[test]
fn a_word_that_is_no_strength_is_a_problem_and_keeps_the_default() {
    let (rules, problems) = read(Some("fatal"));
    assert_eq!(rules.absent(), FaultSeverity::Warn);
    assert_eq!(
        problems,
        [SchemaProblem::UnknownWord {
            at: WordAt::Check {
                notice: CheckedNotice::Absent
            },
            word: "fatal".to_owned(),
            of: WordOf::Strength,
        }]
    );
    assert_eq!(
        problems[0].to_string(),
        "`[check]`: the strength of `absent` is \"fatal\", and it takes one of \"warn\", \"error\""
    );
}

#[test]
fn the_notices_are_listed_by_their_words() {
    assert_eq!(
        CheckedNotice::ALL.map(CheckedNotice::word),
        ["absent", "unmet"]
    );
}

#[test]
fn unmet_is_not_asked_for_when_it_is_not_written() {
    assert_eq!(read(None).0.unmet(), None);
    assert_eq!(CheckRules::default().unmet(), None);
}

#[test]
fn unmet_is_read_as_written_with_the_strength_warn_when_none_is() {
    let (rules, problems) = read_unmet(unmet(5, "unrelated", None));
    assert!(problems.is_empty(), "{problems:?}");
    let rule = rules.unmet().expect("`unmet` is written");
    assert_eq!(rule.candidates().get(), 5);
    assert_eq!(rule.field().as_str(), "unrelated");
    assert_eq!(rule.strength(), FaultSeverity::Warn);
    // `absent` is read apart from it.
    assert_eq!(rules.absent(), FaultSeverity::Warn);
}

#[test]
fn each_word_of_the_strength_of_unmet_is_read() {
    for (word, strength) in [
        ("warn", FaultSeverity::Warn),
        ("error", FaultSeverity::Error),
    ] {
        let (rules, problems) = read_unmet(unmet(1, "unrelated", Some(word)));
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(rules.unmet().unwrap().strength(), strength, "{word}");
    }
}

#[test]
fn a_word_that_is_no_strength_of_unmet_is_a_problem_and_unmet_keeps_the_default() {
    let (rules, problems) = read_unmet(unmet(2, "unrelated", Some("fatal")));
    assert_eq!(rules.unmet().unwrap().strength(), FaultSeverity::Warn);
    assert_eq!(
        problems,
        [SchemaProblem::UnknownWord {
            at: WordAt::Check {
                notice: CheckedNotice::Unmet
            },
            word: "fatal".to_owned(),
            of: WordOf::Strength,
        }]
    );
    assert_eq!(
        problems[0].to_string(),
        "`[check]`: the strength of `unmet` is \"fatal\", and it takes one of \"warn\", \"error\""
    );
}

#[test]
fn fewer_than_one_candidate_is_a_problem_and_unmet_is_not_asked_for() {
    for written in [0, -1, i64::MIN] {
        let (rules, problems) = read_unmet(unmet(written, "unrelated", None));
        assert_eq!(rules.unmet(), None, "{written}");
        assert_eq!(problems, [SchemaProblem::UnmetCandidates { written }]);
    }
    assert_eq!(
        SchemaProblem::UnmetCandidates { written: 0 }.to_string(),
        "`[check]`: `unmet` looks at 0 candidates, and it takes a whole number of 1 or more"
    );
}

#[test]
fn a_name_that_breaks_the_grammar_of_names_is_a_problem_and_unmet_is_not_asked_for() {
    for field in ["", "Unrelated", "has space", "id", "key"] {
        let (rules, problems) = read_unmet(unmet(3, field, None));
        assert_eq!(rules.unmet(), None, "{field:?}");
        assert!(
            matches!(
                problems.as_slice(),
                [SchemaProblem::BadName {
                    place: NamePlace::CheckUnmet,
                    text,
                    ..
                }] if text == field
            ),
            "{field:?}: {problems:?}"
        );
    }
}

#[test]
fn every_problem_of_unmet_is_told_at_once() {
    let (rules, problems) = read_unmet(unmet(0, "No", Some("fatal")));
    assert_eq!(rules.unmet(), None);
    assert_eq!(problems.len(), 3, "{problems:?}");
    assert!(matches!(
        problems[0],
        SchemaProblem::UnmetCandidates { written: 0 }
    ));
    assert!(matches!(problems[1], SchemaProblem::BadName { .. }));
    assert!(matches!(problems[2], SchemaProblem::UnknownWord { .. }));
}

/// The declaration of the books of the fixtures, whose findings have the field `tags`
/// (a `list`, optional) and a required `title`, with `[check] unmet` naming `field`;
/// and what `Schema::declared` makes of it.
fn declared(field: &str) -> Result<Schema, Vec<SchemaProblem>> {
    let decl = ShelfDecl {
        check: CheckDecl {
            unmet: Some(unmet(3, field, None)),
            ..CheckDecl::default()
        },
        ..ShelfDecl::of_books(decls())
    };
    Schema::declared(
        decl,
        &BuiltinPresets::new(),
        &spaces(),
        &Default::default(),
        &Default::default(),
    )
    .map_err(NonEmptyVec::into_vec)
}

#[test]
fn a_field_a_book_declares_as_an_optional_list_is_sound() {
    let schema = declared("tags").expect("a sound declaration");
    let rule = schema.check_rules().unmet().expect("`unmet` is written");
    assert_eq!(rule.field().as_str(), "tags");
}

#[test]
fn a_field_no_book_declares_is_a_problem() {
    let problems = declared("nothing").unwrap_err();
    assert_eq!(
        problems,
        [SchemaProblem::UnmetFieldUndeclared {
            field: EntryName::new("nothing").unwrap()
        }]
    );
    assert_eq!(
        problems[0].to_string(),
        "`[check]`: `unmet` names the field `nothing`, which no book declares"
    );
}

#[test]
fn a_field_that_is_required_or_of_another_type_in_a_book_that_declares_it_is_a_problem() {
    // Every book declares `title` as a required text, so each is a problem; only the
    // findings declare `count` (an optional integer) and `level`.
    for (field, books) in [
        ("title", &["finding", "spec", "design"][..]),
        ("count", &["finding"][..]),
        ("level", &["finding"][..]),
    ] {
        let problems = declared(field).unwrap_err();
        let expected: Vec<SchemaProblem> = books
            .iter()
            .map(|book| SchemaProblem::UnmetFieldType {
                book: BookName::new(book).unwrap(),
                field: EntryName::new(field).unwrap(),
            })
            .collect();
        assert_eq!(problems, expected, "{field}");
    }
    assert_eq!(
        declared("title").unwrap_err()[0].to_string(),
        "`[check]`: `unmet` names the field `title`, which book `finding` declares as something other than an optional `list`"
    );
}

#[test]
fn a_required_list_is_a_problem() {
    let mut books = decls();
    books[0].fields.retain(|field| field.name != "tags");
    books[0].fields.push(FieldEntryDecl {
        name: "tags".to_owned(),
        ty: FieldTypeDecl::Word("list".to_owned()),
        presence: FieldPresence::Required,
    });
    let decl = ShelfDecl {
        check: CheckDecl {
            unmet: Some(unmet(3, "tags", None)),
            ..CheckDecl::default()
        },
        ..ShelfDecl::of_books(books)
    };
    let problems = Schema::declared(
        decl,
        &BuiltinPresets::new(),
        &spaces(),
        &Default::default(),
        &Default::default(),
    )
    .unwrap_err()
    .into_vec();
    assert_eq!(
        problems,
        [SchemaProblem::UnmetFieldType {
            book: BookName::new("finding").unwrap(),
            field: EntryName::new("tags").unwrap(),
        }]
    );
}

#[test]
fn every_book_that_declares_the_field_is_held_to_it() {
    // The specs declare `tags` too, as a required text: the findings are sound and the
    // specs are not.
    let mut books = decls();
    books[1].fields.push(FieldEntryDecl {
        name: "tags".to_owned(),
        ty: FieldTypeDecl::Word("text".to_owned()),
        presence: FieldPresence::Required,
    });
    let decl = ShelfDecl {
        check: CheckDecl {
            unmet: Some(unmet(3, "tags", None)),
            ..CheckDecl::default()
        },
        ..ShelfDecl::of_books(books)
    };
    let problems = Schema::declared(
        decl,
        &BuiltinPresets::new(),
        &spaces(),
        &Default::default(),
        &Default::default(),
    )
    .unwrap_err()
    .into_vec();
    assert_eq!(
        problems,
        [SchemaProblem::UnmetFieldType {
            book: BookName::new("spec").unwrap(),
            field: EntryName::new("tags").unwrap(),
        }]
    );
}

#[test]
fn the_field_is_held_against_the_books_only_when_they_are_sound() {
    // A book that breaks the grammar of names is told, and the field is not held to
    // the books that were not read.
    let mut books = decls();
    books[0].name = "Bad Name".to_owned();
    let decl = ShelfDecl {
        check: CheckDecl {
            unmet: Some(unmet(3, "tags", None)),
            ..CheckDecl::default()
        },
        ..ShelfDecl::of_books(books)
    };
    let problems = Schema::declared(
        decl,
        &BuiltinPresets::new(),
        &spaces(),
        &Default::default(),
        &Default::default(),
    )
    .unwrap_err()
    .into_vec();
    assert!(
        !problems.iter().any(|problem| matches!(
            problem,
            SchemaProblem::UnmetFieldUndeclared { .. } | SchemaProblem::UnmetFieldType { .. }
        )),
        "{problems:?}"
    );
}
