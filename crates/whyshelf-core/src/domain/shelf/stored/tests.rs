//! Tests of the one comparison a rule reads of two ends ([`StoredAt::same`]), and of
//! how it differs from the equality of values (`==`).

use crate::domain::hash::{ContentHash, HashKind};

use super::*;

fn named(name: &str) -> StoredAt {
    StoredAt::Content(StoredContent::Named(StoredName::from_validated(
        name.to_owned(),
    )))
}

fn hashed(bytes: &[u8]) -> StoredAt {
    StoredAt::Content(StoredContent::Hashed(ContentHash::of_bytes(
        HashKind::ShelfFileBytes,
        bytes,
    )))
}

#[test]
fn the_same_name_is_the_same_and_another_is_not() {
    assert!(StoredAt::same(&named("a1"), &named("a1")));
    assert!(!StoredAt::same(&named("a1"), &named("b2")));
}

#[test]
fn the_same_digest_is_the_same_and_another_is_not() {
    assert!(StoredAt::same(&hashed(b"keepers"), &hashed(b"keepers")));
    assert!(!StoredAt::same(&hashed(b"keepers"), &hashed(b"keepers\n")));
}

#[test]
fn a_link_at_either_end_is_never_the_same() {
    assert!(!StoredAt::same(&StoredAt::ThroughLink, &named("a1")));
    assert!(!StoredAt::same(&named("a1"), &StoredAt::ThroughLink));
    assert!(!StoredAt::same(&StoredAt::ThroughLink, &hashed(b"x")));
    assert!(!StoredAt::same(
        &StoredAt::ThroughLink,
        &StoredAt::ThroughLink
    ));
}

#[test]
fn a_name_and_a_digest_are_not_the_same() {
    assert!(!StoredAt::same(&named("a1"), &hashed(b"a1")));
    assert!(!StoredAt::same(&hashed(b"a1"), &named("a1")));
}

/// The two equalities differ, and each has its one use: two links are equal values
/// (`==`, for reports and tests) and are not the same content (`StoredAt::same`, for a
/// rule). A rule reads `same`, and is never to be rewritten to read `==`.
#[test]
fn a_rule_reads_same_and_not_the_equality_of_values_two_links_are_equal_and_not_the_same() {
    assert_eq!(StoredAt::ThroughLink, StoredAt::ThroughLink);
    assert!(!StoredAt::same(
        &StoredAt::ThroughLink,
        &StoredAt::ThroughLink
    ));
    // For content the two agree.
    assert_eq!(named("a1"), named("a1"));
    assert!(StoredAt::same(&named("a1"), &named("a1")));
}
