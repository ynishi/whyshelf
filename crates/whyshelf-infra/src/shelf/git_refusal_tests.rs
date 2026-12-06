//! Tests of the one line of Git's stderr a [`GitRefusal`] carries, over bytes Git
//! wrote, as measured with git 2.50.1: the words of a failed call, and the words of
//! an object.

use super::GitRefusal;

/// What Git writes where it does not trust the owner of the repository: its
/// reason, a hint, an empty line and the command of the hint.
const DUBIOUS: &str = "fatal: detected dubious ownership in repository at '/work/project'\nTo add an exception for this directory, call:\n\n\tgit config --global --add safe.directory /work/project\n";

const DUBIOUS_LINE: &str = "fatal: detected dubious ownership in repository at '/work/project'";

fn words(refusal: GitRefusal) -> String {
    refusal.into_store().said().as_str().to_owned()
}

#[test]
fn of_carries_the_fatal_line_not_the_hint_after_it() {
    let said = words(GitRefusal::of(DUBIOUS.as_bytes(), "failed"));
    assert_eq!(said, DUBIOUS_LINE);
    assert!(!said.contains("safe.directory"), "{said}");
}

#[test]
fn of_carries_the_fatal_line_past_a_warning_before_it() {
    let stderr = format!(
        "warning: unable to access '/srv/settings/git/config': Permission denied\n{DUBIOUS}"
    );
    assert_eq!(
        words(GitRefusal::of(stderr.as_bytes(), "failed")),
        DUBIOUS_LINE
    );
}

#[test]
fn of_carries_the_last_fatal_line_of_two() {
    let stderr = b"fatal: the first\nfatal: the second\n";
    assert_eq!(words(GitRefusal::of(stderr, "failed")), "fatal: the second");
}

#[test]
fn of_without_a_fatal_line_carries_the_last_non_empty_line() {
    let stderr = b"error: x\nerror: y\n\n";
    assert_eq!(words(GitRefusal::of(stderr, "failed")), "error: y");
}

#[test]
fn of_with_an_empty_stderr_carries_the_words_of_the_call() {
    assert_eq!(
        words(GitRefusal::of(
            b"",
            "rev-parse --is-inside-work-tree failed"
        )),
        "rev-parse --is-inside-work-tree failed"
    );
    assert_eq!(
        words(GitRefusal::of(b"  \n", "cat-file --batch failed")),
        "cat-file --batch failed"
    );
}

const OID: &str = "0123456789abcdef0123456789abcdef01234567";

#[test]
fn naming_carries_the_line_that_names_the_oid() {
    // A damaged loose object: the first line names no object, the second does.
    let damaged = format!(
        "error: inflate: data stream error (incorrect header check)\nerror: unable to unpack {OID} header\n"
    );
    assert_eq!(
        GitRefusal::naming(damaged.as_bytes(), OID).map(words),
        Some(format!("error: unable to unpack {OID} header"))
    );
    // A loose object Git may not open.
    let closed = format!("error: unable to open loose object {OID}: Permission denied\n");
    assert_eq!(
        GitRefusal::naming(closed.as_bytes(), OID).map(words),
        Some(format!(
            "error: unable to open loose object {OID}: Permission denied"
        ))
    );
}

#[test]
fn naming_is_none_for_a_warning_that_names_no_object() {
    let warning = b"warning: unable to access '/srv/settings/git/config': Permission denied\n";
    assert_eq!(GitRefusal::naming(warning, OID), None);
    assert_eq!(GitRefusal::naming(b"", OID), None);
    let other = format!("error: unable to unpack {} header\n", "f".repeat(40));
    assert_eq!(GitRefusal::naming(other.as_bytes(), OID), None);
}
