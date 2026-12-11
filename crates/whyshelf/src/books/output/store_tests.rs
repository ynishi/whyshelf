//! Tests of the line a reading command writes on stderr for what its run told of the
//! store of content by address: one line with the store's words, or none.

use whyshelf_core::domain::nonempty::NonBlank;
use whyshelf_core::domain::shelf::store::{StoreNotice, StoreRefusal, StoreWithheld};

use super::*;

#[test]
fn store_warnings_is_one_line_with_the_store_s_words() {
    let said = "fatal: detected dubious ownership in repository at '/work'";
    let notice = StoreNotice::Refused(StoreRefusal::new(NonBlank::new(said).unwrap()));
    let lines = store_warnings(&notice);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].starts_with("warning: git cannot read the repository, or an object in it"),
        "{}",
        lines[0]
    );
    assert!(
        lines[0].contains("the answer is otherwise whole"),
        "{}",
        lines[0]
    );
    assert!(lines[0].ends_with(said), "{}", lines[0]);
    assert!(!lines[0].contains('\n'), "{}", lines[0]);
}

#[test]
fn store_warnings_says_why_an_address_is_held_back() {
    let why = "the content at this address is 2048 bytes, more than the 1024 a reading reads back";
    let notice = StoreNotice::Withheld(StoreWithheld::new(NonBlank::new(why).unwrap()));
    assert_eq!(
        store_warnings(&notice),
        [format!(
            "warning: content is held back, and the answer is otherwise whole: {why}"
        )]
    );
}

#[test]
fn store_warnings_says_nothing_when_quiet() {
    assert!(store_warnings(&StoreNotice::Quiet).is_empty());
}
