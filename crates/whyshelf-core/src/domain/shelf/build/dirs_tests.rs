//! Tests of a book's directory as the build reads it (DEC-130), and of the links that
//! cannot be followed for that reason (DEC-131).

use super::*;
use crate::domain::shelf::fixtures_tests::{
    fr, list, reading, schema, shelf_found_at, shelf_missing_dir, text,
};
use crate::domain::shelf::schema::Propagation;

fn finding() -> BookName {
    BookName::new("finding").unwrap()
}

/// A spec `SP-1` grounded in the finding `FR-1`.
fn grounded_in_fr1() -> DocReading {
    reading(
        "specs/sp-1.md",
        1,
        "SP-1",
        &[("title", text("t")), ("grounds", list(&["FR-1"]))],
    )
}

#[test]
fn a_range_whose_directory_is_missing_is_a_dir_fault_of_the_book_it_was_read_for() {
    let shelf = shelf_missing_dir("finding", vec![]);
    let [fault] = shelf.dir_faults() else {
        panic!("{:?}", shelf.dir_faults());
    };
    // The book is the one the range was given with, not looked up by its directory.
    assert_eq!(fault.book(), &finding());
    assert_eq!(fault.dir().as_rel().as_str(), "findings");
    assert_eq!(fault.why(), DirAbsent::Missing);
    assert_eq!(shelf.dir_of(&finding()), BookDirState::Absent(fault));
    assert_eq!(
        shelf.dir_of(&BookName::new("spec").unwrap()),
        BookDirState::There
    );
}

#[test]
fn a_range_whose_directory_is_a_file_is_a_dir_fault_of_its_own_kind() {
    let shelf = shelf_found_at("spec", DirFound::NotADirectory, vec![]);
    let [fault] = shelf.dir_faults() else {
        panic!("{:?}", shelf.dir_faults());
    };
    assert_eq!(fault.why(), DirAbsent::NotADirectory);
    assert_eq!(fault.book().as_str(), "spec");
}

#[test]
fn an_empty_directory_is_no_fault() {
    let shelf = shelf_found_at("finding", DirFound::Listed(Vec::new()), vec![]);
    assert!(shelf.dir_faults().is_empty());
    assert_eq!(shelf.dir_of(&finding()), BookDirState::There);
}

#[test]
fn a_link_into_a_book_with_no_directory_cannot_be_followed_for_that_reason() {
    let missing = shelf_missing_dir("finding", vec![grounded_in_fr1()]);
    let doc = missing
        .doc(crate::domain::shelf::fixtures_tests::docid(1))
        .unwrap();
    let unresolved = doc.unresolved_links();
    assert_eq!(unresolved.len(), 1);
    let at = unresolved[0];
    assert!(
        matches!(at.unresolved.why(), UnresolvedWhy::NoBookDir(dir) if dir.as_rel().as_str() == "findings")
    );
    assert!(at.unresolved.lacks_dir_of(&finding()));
    // A directory that is there and has no such key is `Missing`, as before.
    let there = shelf_found_at("finding", DirFound::Listed(vec![]), vec![grounded_in_fr1()]);
    let doc = there
        .doc(crate::domain::shelf::fixtures_tests::docid(1))
        .unwrap();
    let unresolved = doc.unresolved_links();
    assert_eq!(unresolved.len(), 1);
    let at = unresolved[0];
    assert_eq!(at.unresolved.why(), &UnresolvedWhy::Missing);
    assert!(!at.unresolved.lacks_dir_of(&finding()));
}

#[test]
fn the_sentence_of_a_missing_directory_says_both_mends() {
    let shelf = shelf_missing_dir("finding", vec![]);
    let said = shelf.dir_faults()[0].to_string();
    assert_eq!(
        said,
        "the directory findings of the book finding is not there: make it, with a file in it since Git keeps no empty directory, or correct `dir`"
    );
    // A clone has no empty directory, so the mend names a file in it.
    assert!(said.contains("with a file in it since Git keeps no empty directory"));
    assert!(said.contains("correct `dir`"));
    let file = shelf_found_at("finding", DirFound::NotADirectory, vec![]);
    assert!(file.dir_faults()[0].to_string().contains("is no directory"));
}

#[test]
fn the_display_of_no_book_dir_is_the_sentence_of_a_link_that_cannot_be_followed() {
    let missing = shelf_missing_dir("finding", vec![grounded_in_fr1()]);
    let doc = missing
        .doc(crate::domain::shelf::fixtures_tests::docid(1))
        .unwrap();
    assert_eq!(
        doc.unresolved_links()[0].unresolved.to_string(),
        "`FR-1` cannot be followed: the directory findings of the book finding is not there"
    );
}

#[test]
fn unresolved_links_lists_each_link_with_its_meaning_in_order_written() {
    let doc = reading(
        "findings/fr-2.md",
        2,
        "FR-2",
        &[
            ("title", text("t")),
            ("base", list(&["FR-8", "FR-9"])),
            ("related", list(&["FR-7"])),
            ("supersedes", list(&["FR-6"])),
        ],
    );
    let shelf = crate::domain::shelf::fixtures_tests::shelf(vec![fr(1, &[]), doc]);
    let doc = shelf
        .doc(crate::domain::shelf::fixtures_tests::docid(2))
        .unwrap();
    let listed: Vec<(&str, Propagation, &str)> = doc
        .unresolved_links()
        .iter()
        .map(|at| (at.link.as_str(), at.means, at.unresolved.written()))
        .collect();
    // By the name of the link, then in the order written.
    assert_eq!(
        listed,
        [
            ("base", Propagation::Depends, "FR-8"),
            ("base", Propagation::Depends, "FR-9"),
            ("related", Propagation::Informs, "FR-7"),
            ("supersedes", Propagation::Replaces, "FR-6"),
        ]
    );
}

#[test]
fn reread_gives_the_ranges_as_the_shelf_was_read() {
    let shelf = shelf_missing_dir("finding", vec![]);
    let ranges = shelf.reread(vec![]);
    assert_eq!(ranges.len(), schema().ranges().len());
    let rebuilt = Shelf::build(shelf.schema(), ranges, &ArtifactReadings::new());
    assert_eq!(rebuilt.dir_faults(), shelf.dir_faults());
}
