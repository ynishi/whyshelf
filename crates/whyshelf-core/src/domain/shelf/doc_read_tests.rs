//! The reading of a text as the value of a type or as an item of it
//! ([`FieldValue::read_value`], [`FieldValue::read_item`]), and whether a value holds
//! an item ([`FieldValue::holds`]).

use std::collections::BTreeSet;

use crate::domain::nonempty::{NonBlank, NonEmptySet, NonEmptyVec};

use super::doc::{FieldValue, Item, ItemMiss, ValueMiss, WordMiss};
use super::schema::{FieldWord, ItemType, Reading, Vocabulary, WholeType};
use super::tags_fixtures_tests::tagged_schema;

fn said(text: &str) -> NonBlank {
    NonBlank::new(text).unwrap()
}

fn word(text: &str) -> FieldWord {
    FieldWord::new(text).unwrap()
}

fn colours() -> NonEmptySet<FieldWord> {
    NonEmptySet::from_set(BTreeSet::from([word("low"), word("high")])).unwrap()
}

/// The vocabulary `topics` of the fixtures, as the field `about` of the findings names it.
fn topics() -> Vocabulary {
    let schema = tagged_schema();
    match schema
        .book("finding")
        .unwrap()
        .fields()
        .get("about")
        .unwrap()
        .ty
        .reading()
    {
        Reading::Items(ItemType::Tag(vocabulary)) => vocabulary.clone(),
        other => panic!("`about` is a field of tags: {other:?}"),
    }
}

#[test]
fn a_text_that_is_no_word_is_told_apart_from_one_outside_the_set() {
    let words = colours();
    let in_enum = |text: &str| FieldValue::read_value(WholeType::Enum(&words), &said(text));
    assert_eq!(in_enum("low"), Ok(FieldValue::Enum(word("low"))));
    assert_eq!(
        in_enum("medium"),
        Err(ValueMiss::NotInEnum(WordMiss::Outside))
    );
    for no_word in ["Low", "two words", "low!"] {
        assert!(
            matches!(
                in_enum(no_word),
                Err(ValueMiss::NotInEnum(WordMiss::NotAWord(_)))
            ),
            "{no_word:?}"
        );
    }

    let vocabulary = topics();
    let in_vocabulary = |text: &str| FieldValue::read_item(ItemType::Tag(&vocabulary), &said(text));
    assert_eq!(in_vocabulary("gate"), Ok(Item::Word(word("gate"))));
    let outside = in_vocabulary("medium").unwrap_err();
    let ItemMiss::NotInVocabulary(outside) = outside;
    assert_eq!(outside.vocabulary.as_str(), "topics");
    assert_eq!(outside.found, "medium");
    assert_eq!(outside.why, WordMiss::Outside);
    for no_word in ["Gate", "two words", "gate!"] {
        let ItemMiss::NotInVocabulary(miss) = in_vocabulary(no_word).unwrap_err();
        assert_eq!(miss.found, no_word);
        assert!(matches!(miss.why, WordMiss::NotAWord(_)), "{no_word:?}");
    }
}

#[test]
fn a_list_and_a_tag_field_hold_an_item_by_one_rule() {
    let vocabulary = topics();
    let listed = FieldValue::TextList(NonEmptyVec::new(said("gate"), vec![said("ledger")]));
    let tagged = FieldValue::Tags(
        NonEmptySet::from_set(BTreeSet::from([word("gate"), word("ledger")])).unwrap(),
    );
    // Each holds the items it lists, whichever type read the text of the item.
    for (value, item) in [
        (&listed, ItemType::Text),
        (&tagged, ItemType::Tag(&vocabulary)),
    ] {
        for text in ["gate", "ledger"] {
            let read = FieldValue::read_item(item, &said(text)).unwrap();
            assert!(value.holds(&read), "{value:?} holds {read:?}");
        }
    }
    let read = |text: &str, ty: ItemType<'_>| FieldValue::read_item(ty, &said(text)).unwrap();
    assert!(!listed.holds(&read("release", ItemType::Text)));
    assert!(!tagged.holds(&read("release", ItemType::Tag(&vocabulary))));
    // A value holds no item of the other kind, though the texts are the same.
    assert!(!listed.holds(&read("gate", ItemType::Tag(&vocabulary))));
    assert!(!tagged.holds(&read("gate", ItemType::Text)));
}
