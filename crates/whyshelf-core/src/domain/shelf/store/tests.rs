//! Tests of the answers of the store of content by address and of the one rule of
//! which notice a run tells: values made by hand.

use crate::domain::nonempty::NonBlank;

use super::*;

fn refused(said: &str) -> StoreNotice {
    StoreNotice::Refused(StoreRefusal::new(NonBlank::new(said).unwrap()))
}

fn withheld(why: &str) -> StoreNotice {
    StoreNotice::Withheld(StoreWithheld::new(NonBlank::new(why).unwrap()))
}

#[test]
fn the_first_refusal_stands_and_a_later_one_adds_nothing() {
    assert_eq!(refused("a").merge(refused("b")), refused("a"));
}

#[test]
fn a_refusal_is_stronger_than_an_address_held_back_whichever_comes_first() {
    assert_eq!(withheld("a").merge(refused("b")), refused("b"));
    assert_eq!(refused("b").merge(withheld("a")), refused("b"));
}

#[test]
fn the_first_of_two_held_back_stands() {
    assert_eq!(withheld("a").merge(withheld("b")), withheld("a"));
}

#[test]
fn quiet_merges_into_what_follows() {
    assert_eq!(StoreNotice::Quiet.merge(withheld("a")), withheld("a"));
    assert_eq!(StoreNotice::Quiet.merge(refused("b")), refused("b"));
    assert_eq!(refused("b").merge(StoreNotice::Quiet), refused("b"));
    assert!(StoreNotice::Quiet.merge(StoreNotice::Quiet).is_quiet());
}

#[test]
fn a_fold_of_notices_is_their_merge_in_order() {
    let notices = vec![
        StoreNotice::Quiet,
        withheld("a"),
        refused("b"),
        refused("c"),
    ];
    let folded: StoreNotice = notices.clone().into_iter().collect();
    let merged = notices
        .into_iter()
        .fold(StoreNotice::Quiet, StoreNotice::merge);
    assert_eq!(folded, merged);
    assert_eq!(folded, refused("b"));
    let none: StoreNotice = Vec::new().into_iter().collect();
    assert!(none.is_quiet());
}

/// A filter driver that cannot be shut out and content past the bound of a reading are
/// both held back; one run tells the first it read. The other stays in the answer
/// itself: a reading with no address, content read back as `address_not_readable`.
#[test]
fn two_reasons_held_back_in_one_run_tell_the_first() {
    let driver = withheld("a filter driver cannot be shut out");
    let bound = withheld("the content is larger than a reading reads back");
    assert_eq!(driver.clone().merge(bound.clone()), driver);
    assert_eq!(bound.clone().merge(driver), bound);
}

#[test]
fn only_a_refused_or_held_back_answer_tells_the_run() {
    let refusal = StoreRefusal::new(NonBlank::new("cannot read").unwrap());
    let why = StoreWithheld::new(NonBlank::new("held back").unwrap());
    assert!(StoreAnswer::Found(1).notice().is_quiet());
    assert!(StoreAnswer::<u8>::NotKept.notice().is_quiet());
    assert_eq!(
        StoreAnswer::<u8>::Withheld(why.clone()).notice(),
        StoreNotice::Withheld(why)
    );
    assert_eq!(
        StoreAnswer::<u8>::Refused(refusal.clone()).notice(),
        StoreNotice::Refused(refusal)
    );
}

#[test]
fn a_quiet_answer_carries_its_content_and_merged_with_merges_after_its_own() {
    let quiet = Noticed::quiet(3);
    assert_eq!(quiet.answer, 3);
    assert!(quiet.notice.is_quiet());
    let mapped = quiet.map(|n| n * 2);
    assert_eq!(mapped.answer, 6);
    let held = mapped.merged_with(withheld("a"));
    assert_eq!(held.notice, withheld("a"));
    let refused_after = held.clone().merged_with(refused("b"));
    assert_eq!(refused_after.notice, refused("b"));
    assert_eq!(refused_after.answer, 6);
    let still_first = held.merged_with(withheld("c"));
    assert_eq!(still_first.notice, withheld("a"));
    assert_eq!(StoreAnswer::Found(2).map(|n| n + 1), StoreAnswer::Found(3));
}
