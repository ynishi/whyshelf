//! Tests of `[space.<space>] vouch`: a space with no word has none; the words a space's adapter reads are the
//! schema's, the one place they come from; a word the adapter refuses, words for a
//! space that reads none, for a text no adapter offers and for a space kept for later
//! are each a problem of the declaration; an empty list is as none written.

use super::*;
use crate::domain::shelf::artifact::NotAVouch;
use crate::domain::shelf::fixtures_tests::{decls, file_space};
use crate::domain::shelf::map::ShelfMap;

/// The words `words`, as a declaration writes them.
fn vouching(words: &[&str]) -> Vouched {
    Vouched::new(words.iter().map(|word| (*word).to_owned()).collect())
}

/// `file` and `other` offered, `later` kept for later.
fn spaces() -> KnownSpaces {
    KnownSpaces::new(
        BTreeSet::from([file_space(), Space::new("other").unwrap()]),
        BTreeMap::from([(
            Space::new("later").unwrap(),
            NonBlank::new("a space to come").unwrap(),
        )]),
    )
    .unwrap()
}

fn declared_with(
    spaces_said: &[(&str, Vouched)],
    checks: &VouchChecks,
) -> Result<Schema, Vec<SchemaProblem>> {
    let decl = ShelfDecl {
        spaces: spaces_said
            .iter()
            .map(|(space, words)| ((*space).to_owned(), words.clone()))
            .collect(),
        ..ShelfDecl::of_books(decls())
    };
    Schema::declared(
        decl,
        &BuiltinPresets::new(),
        &spaces(),
        &Default::default(),
        checks,
    )
    .map_err(NonEmptyVec::into_vec)
}

#[test]
fn a_space_the_declaration_says_nothing_of_has_no_word() {
    let space = |text: &str| Space::new(text).unwrap();
    let words = vouching(&["call tags"]);
    let vouched = VouchedSpaces::new(BTreeMap::from([(space("rust-test"), words.clone())]));
    assert_eq!(vouched.of(&space("rust-test")), &words);
    assert!(vouched.of(&space("py-test")).is_empty());
    assert!(VouchedSpaces::none().of(&space("rust-test")).is_empty());
    // A space written with an empty list is as one not written: the declaration's
    // words leave it out.
    let decl = ShelfDecl {
        spaces: BTreeMap::from([
            ("rust-test".to_owned(), words.clone()),
            ("file".to_owned(), Vouched::none()),
        ]),
        ..ShelfDecl::of_books(decls())
    };
    assert_eq!(
        decl.vouched_said()
            .map(|(space, _)| space.as_str())
            .collect::<Vec<_>>(),
        ["rust-test"]
    );
}

#[test]
fn the_words_a_space_reads_are_the_schemas_and_the_maps() {
    let words = vouching(&["call tags"]);
    let checks = VouchChecks::from([(file_space(), VouchCheck::Ok)]);
    let schema = declared_with(
        &[("file", words.clone()), ("other", Vouched::none())],
        &checks,
    )
    .unwrap();
    assert_eq!(schema.vouched().of(&file_space()), &words);
    // A space written with no word is as one not written: no check is asked of it.
    assert!(
        schema
            .vouched()
            .of(&Space::new("other").unwrap())
            .is_empty()
    );
    assert_eq!(&ShelfMap::of(&schema).vouched, schema.vouched());
    // None written: none.
    let none = declared_with(&[], &VouchChecks::new()).unwrap();
    assert_eq!(none.vouched(), &VouchedSpaces::none());
}

#[test]
fn a_word_the_adapter_refuses_is_a_problem_with_its_place_and_text() {
    let why = NonBlank::new("`make tags` is no word").unwrap();
    let checks = VouchChecks::from([(
        file_space(),
        VouchCheck::NotAVouch(NotAVouch::new(1, why.clone())),
    )]);
    let problems =
        declared_with(&[("file", vouching(&["call tags", "make tags"]))], &checks).unwrap_err();
    assert_eq!(
        problems,
        [SchemaProblem::NotAVouch {
            space: file_space(),
            at: 1,
            word: "make tags".to_owned(),
            why,
        }]
    );
}

#[test]
fn words_for_a_space_that_reads_none_unknown_or_kept_for_later_are_refused() {
    // The adapter reads none, and the check that has no answer reads as one that
    // reads none.
    for checks in [
        VouchChecks::from([(file_space(), VouchCheck::VouchesNothing)]),
        VouchChecks::new(),
    ] {
        let problems = declared_with(&[("file", vouching(&["call tags"]))], &checks).unwrap_err();
        assert_eq!(
            problems,
            [SchemaProblem::SpaceVouchesNothing {
                space: file_space()
            }]
        );
    }
    let problems = declared_with(
        &[
            ("nowhere", vouching(&["call tags"])),
            ("Not A Space", vouching(&["call tags"])),
            ("later", vouching(&["call tags"])),
        ],
        &VouchChecks::new(),
    )
    .unwrap_err();
    assert!(
        problems.iter().any(|problem| matches!(
            problem,
            SchemaProblem::VouchUnknownSpace { space, .. } if space == "nowhere"
        )),
        "{problems:?}"
    );
    assert!(
        problems.iter().any(|problem| matches!(
            problem,
            SchemaProblem::VouchUnknownSpace { space, .. } if space == "Not A Space"
        )),
        "{problems:?}"
    );
    assert!(
        problems.iter().any(|problem| matches!(
            problem,
            SchemaProblem::VouchReservedSpace { space, .. } if space.as_str() == "later"
        )),
        "{problems:?}"
    );
    // An empty list is as none written, whatever the space.
    assert!(
        declared_with(
            &[("nowhere", Vouched::none()), ("later", Vouched::none())],
            &VouchChecks::new(),
        )
        .is_ok()
    );
}
