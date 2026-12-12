//! Tests of the words of a pin whose space's interpretation changed. The words of an
//! upstream that does not stand as a settled approval are tested beside
//! `upstream_status`, in `cause.rs`.

use whyshelf_core::domain::shelf::artifact::{Comparison, InterpretationVersion, Space};
use whyshelf_core::domain::shelf::drift::WayOut;
use whyshelf_core::domain::shelf::drift::{ArtifactReinterpretation, VersionChange};

use super::cause::artifact_reinterpreted;

#[test]
fn a_pin_of_a_version_its_space_keeps_points_at_judge_reinterpret_and_another_is_approved_again() {
    let v = |n| InterpretationVersion::new(n).unwrap();
    let space = Space::new("js-test").unwrap();
    let change = VersionChange {
        pinned: v(1),
        now: v(2),
    };
    let kept = artifact_reinterpreted(
        &space,
        &Comparison::Bytes,
        &ArtifactReinterpretation::Space(change),
        WayOut::Reinterpret,
    );
    assert_eq!(
        kept,
        "whyshelf's interpretation of space `js-test` changed from version 1 to 2, so the hash differs; whyshelf keeps version 1, and `judge reinterpret` checks the content under it: run `whyshelf judge reinterpret --dry-run` to see which pins it raises; a pin whose content changed since the approval stays stale: read it (`diff`) and approve it again"
    );
    for (changed, way_out) in [
        (
            ArtifactReinterpretation::Space(change),
            WayOut::ApproveAgain,
        ),
        (
            ArtifactReinterpretation::Comparison(change),
            WayOut::ApproveAgain,
        ),
        (
            ArtifactReinterpretation::Both {
                space: change,
                comparison: change,
            },
            WayOut::ApproveAgain,
        ),
    ] {
        let said = artifact_reinterpreted(&space, &Comparison::Bytes, &changed, way_out);
        assert!(
            said.contains("whether the content changed too cannot be told"),
            "{said}"
        );
        assert!(!said.contains("judge reinterpret"), "{said}");
    }
}
