//! The texts of the docs outside the build that a person types as they stand, written
//! from the marks of the command line (test only): the examples of the guide for
//! contributors (`CONTRIBUTING.md`). Each is held to its file between a pair of markers
//! by `command_lists`, which blesses it, so a mark changed in `books::args` changes the
//! example, and none is written by hand.

use whyshelf_core::app::shelf::LIST_MARK;

use crate::books::args::{BOOK_LINK_MARK, item_shape, name_value_shape};

/// How a contributor writes a document with `new`: the entries and the items of a list,
/// in the marks the request is read by (`<!-- whyshelf:new-example -->`).
pub(super) fn new_example() -> String {
    format!(
        "`whyshelf new <book> --title <text> {}`; give a list item that holds `{LIST_MARK}` \
         with `{}`.",
        name_value_shape("entry", "value"),
        item_shape("entry", "item")
    )
}

/// How a contributor exempts a file from a covering link, with the link written as the
/// parser of `--from` reads it (`<!-- whyshelf:exempt-example -->`).
pub(super) fn exempt_example() -> String {
    format!(
        "`whyshelf judge exempt --artifact <path> --from verification{BOOK_LINK_MARK}cases \
         --reason …`"
    )
}

#[test]
fn the_examples_are_made_from_the_marks() {
    let new = new_example();
    assert!(new.contains(&name_value_shape("entry", "value")), "{new}");
    assert!(new.contains(&item_shape("entry", "item")), "{new}");
    assert!(new.contains(&format!("holds `{LIST_MARK}`")), "{new}");
    let exempt = exempt_example();
    assert!(
        exempt.contains(&format!("verification{BOOK_LINK_MARK}cases")),
        "{exempt}"
    );
    // The link in the example is one the parser of `--from` reads.
    assert!(
        format!("verification{BOOK_LINK_MARK}cases")
            .parse::<crate::books::args::BookLink>()
            .is_ok()
    );
}
