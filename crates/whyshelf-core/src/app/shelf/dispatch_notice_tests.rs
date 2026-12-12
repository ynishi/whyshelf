//! Tests of what the dispatch tells beside its readings, over the fake registry of the
//! dispatch's tests: the readings of spaces merge their notices in the order of the
//! spaces, and a space with no adapter tells nothing.

use crate::app::shelf::ports::ArtifactSource;
use crate::app::shelf::state::Side;
use crate::domain::shelf::artifact::{ArtifactAsks, Comparison, VouchedSpaces};

use super::super::fake_tests::block_on;
use super::tests::{answering, dispatch, name, refusal, refusing, space};

#[test]
fn readings_of_spaces_merge_their_notices_in_space_order() {
    let spaces = dispatch(vec![
        answering("file", &[]),
        refusing("rust-test", "the second store"),
        refusing("z-test", "the third store"),
    ]);
    let none = VouchedSpaces::none();
    let mut asks = ArtifactAsks::new();
    asks.ask(space("file"), name("a.rs"), Comparison::Bytes);
    asks.ask(space("rust-test"), name("t"), Comparison::Bytes);
    asks.ask(space("z-test"), name("t"), Comparison::Bytes);
    let found = block_on(spaces.resolve(Side::After, &asks, &none)).unwrap();
    assert_eq!(found.notice, refusal("the second store"));
    // The readings are as they would be with nothing told.
    assert!(
        found
            .answer
            .get(&space("rust-test"), &name("t"))
            .unwrap()
            .is_present()
    );
    // Only the first space asked: nothing told.
    let mut asks = ArtifactAsks::new();
    asks.ask(space("file"), name("a.rs"), Comparison::Bytes);
    assert!(
        block_on(spaces.resolve(Side::After, &asks, &none))
            .unwrap()
            .notice
            .is_quiet()
    );
}

#[test]
fn a_space_with_no_adapter_tells_nothing() {
    let spaces = dispatch(vec![answering("file", &[])]);
    let mut asks = ArtifactAsks::new();
    asks.ask(space("other"), name("a.rs"), Comparison::Bytes);
    assert!(
        block_on(spaces.resolve(Side::After, &asks, &VouchedSpaces::none()))
            .unwrap()
            .notice
            .is_quiet()
    );
}
