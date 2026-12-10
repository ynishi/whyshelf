//! A field of tags in a document: a word outside the vocabulary, a word written twice,
//! a required field with no word, the hash of the words, and the same distinction for
//! the words of an enum.

use super::*;
use crate::domain::shelf::fixtures_tests::{docid, reading, text};
use crate::domain::shelf::tags_fixtures_tests::{fr_about, sp_about, tagged_shelf};

fn problems_of(shelf: &Shelf, n: u128) -> Vec<DocProblem> {
    match shelf.state_of(docid(n)) {
        DocState::Invalid(docs) => docs
            .iter()
            .flat_map(|d| d.problems().iter().cloned())
            .collect(),
        other => panic!("not invalid: {other:?}"),
    }
}

fn hash_of(shelf: &Shelf, n: u128) -> DocHash {
    *shelf.doc(docid(n)).unwrap().hash()
}

fn about() -> EntryName {
    EntryName::new("about").unwrap()
}

fn topics() -> VocabularyName {
    VocabularyName::new("topics").unwrap()
}

#[test]
fn a_word_outside_the_vocabulary_is_a_problem() {
    let s = tagged_shelf(vec![
        fr_about(1, &["gate", "medium"]),
        fr_about(2, &["Gate"]),
        fr_about(3, &["medium", "Gate", "ledger"]),
        fr_about(4, &["gate", "ledger"]),
    ]);
    assert_eq!(
        problems_of(&s, 1),
        [DocProblem::TagNotInVocabulary {
            field: about(),
            vocabulary: topics(),
            found: "medium".to_owned(),
            why: WordMiss::Outside,
        }]
    );
    // A text that is no word at all says why, apart from a word the vocabulary lacks.
    let [only]: [DocProblem; 1] = problems_of(&s, 2).try_into().unwrap();
    let DocProblem::TagNotInVocabulary { found, why, .. } = &only else {
        panic!("a word outside the vocabulary: {only:?}");
    };
    assert_eq!(found, "Gate");
    assert!(matches!(why, WordMiss::NotAWord(_)), "{why:?}");
    assert!(
        only.to_string()
            .starts_with("`Gate` is not a word of the vocabulary `topics` of the field `about`: "),
        "{only}"
    );
    assert_eq!(
        problems_of(&s, 1)[0].to_string(),
        "`medium` is not a word of the vocabulary `topics` of the field `about`"
    );
    // One run tells each of them, and the words of the vocabulary are no problem.
    assert_eq!(problems_of(&s, 3).len(), 2);
    assert!(s.doc(docid(4)).is_some());
}

#[test]
fn a_tag_written_twice_is_a_problem() {
    let s = tagged_shelf(vec![
        fr_about(1, &["gate", "ledger", "gate", "gate"]),
        fr_about(2, &["gate", "ledger", "gate", "ledger"]),
    ]);
    // Told once for a word, however many times it is written.
    assert_eq!(
        problems_of(&s, 1),
        [DocProblem::TagRepeated {
            field: about(),
            word: FieldWord::new("gate").unwrap(),
        }]
    );
    assert_eq!(problems_of(&s, 2).len(), 2);
    assert_eq!(
        problems_of(&s, 1)[0].to_string(),
        "the field `about` has the word `gate` more than once"
    );
}

#[test]
fn a_required_tag_field_with_no_word_is_a_problem() {
    let s = tagged_shelf(vec![
        reading("specs/sp-1.md", 1, "SP-1", &[("title", text("t"))]),
        sp_about(2, &[]),
        sp_about(3, &["gate"]),
    ]);
    assert_eq!(
        problems_of(&s, 1),
        [DocProblem::FieldMissing { field: about() }]
    );
    assert_eq!(
        problems_of(&s, 2),
        [DocProblem::FieldEmpty { field: about() }]
    );
    assert!(s.doc(docid(3)).is_some());
    // Where the field is optional, a document may leave it out.
    let optional = tagged_shelf(vec![reading(
        "findings/fr-1.md",
        1,
        "FR-1",
        &[("title", text("t"))],
    )]);
    assert!(optional.doc(docid(1)).is_some());
}

#[test]
fn the_hash_of_tags_does_not_follow_their_order() {
    let s = tagged_shelf(vec![
        fr_about(1, &["gate", "ledger"]),
        fr_about(2, &["ledger", "gate"]),
        fr_about(3, &["gate"]),
    ]);
    assert_eq!(hash_of(&s, 1), hash_of(&s, 2));
    assert_ne!(hash_of(&s, 1), hash_of(&s, 3));
}

#[test]
fn an_enum_word_that_is_no_word_says_why() {
    let finding = |n: u128, level: &str| {
        reading(
            &format!("findings/fr-{n}.md"),
            n,
            &format!("FR-{n}"),
            &[("title", text("t")), ("level", text(level))],
        )
    };
    let s = tagged_shelf(vec![finding(1, "medium"), finding(2, "Low")]);
    let outside = problems_of(&s, 1);
    assert_eq!(
        outside,
        [DocProblem::FieldNotInEnum {
            field: EntryName::new("level").unwrap(),
            found: "medium".to_owned(),
            why: WordMiss::Outside,
        }]
    );
    // A word the enum lacks is said as it was before.
    assert_eq!(
        outside[0].to_string(),
        "`medium` is not a word of the field `level`"
    );
    let [no_word]: [DocProblem; 1] = problems_of(&s, 2).try_into().unwrap();
    assert!(
        matches!(
            &no_word,
            DocProblem::FieldNotInEnum {
                why: WordMiss::NotAWord(_),
                ..
            }
        ),
        "{no_word:?}"
    );
    assert!(
        no_word
            .to_string()
            .starts_with("`Low` is not a word of the field `level`: "),
        "{no_word}"
    );
}
