//! The binary on a small project of files: `stale --exit-code` exits 1 when an
//! approval does not hold, and 0 when every one does; `stale` alone exits 0.
//!
//! The project is made under the system's temporary directory with the standard
//! library only, and removed when the test ends.

mod common;

use std::fs;

use common::{NOTE, Project};

/// The exit status of `whyshelf --root <dir> <args>`.
fn exit_of(project: &Project, args: &[&str]) -> i32 {
    project.run(args).status.code().expect("an exit status")
}

#[test]
fn stale_exit_code_follows_whether_an_approval_holds() {
    let dir = Project::new("stale-stale_exit_code_follows_whether_an_approval_holds");
    assert_eq!(exit_of(&dir, &["judge", "approve", "N-1"]), 0);
    assert_eq!(exit_of(&dir, &["stale", "--exit-code"]), 0, "fresh");

    fs::write(
        dir.0.join("notes/N-1.md"),
        NOTE.replace("The body.", "Another body."),
    )
    .unwrap();
    assert_eq!(exit_of(&dir, &["stale", "--exit-code"]), 1, "stale");
    assert_eq!(exit_of(&dir, &["stale"]), 0, "without the flag");
}
