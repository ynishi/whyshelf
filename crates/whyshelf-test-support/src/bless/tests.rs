//! The comparison of a generated text with its file, on files in a directory of the
//! test's own, with an explicit `Act`: no test sets the environment, and none catches a
//! panic.

use std::path::{Path, PathBuf};

use super::{Act, Failure, Held, Outcome, Place, Target, compare_or_bless_with, diff, held};

/// A directory of this test's own, named by the test and the process id, the way
/// `crates/whyshelf-core/tests/architecture.rs` names its directory.
fn scratch(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("{test}-{}", std::process::id()));
    // arch-lint: allow(no-sync-io) reason="a test makes and removes a directory of its own under the temp dir, with no async runtime"
    if let Err(error) = std::fs::create_dir_all(&dir) {
        crate::fail(format!("{}: {error}", dir.display()));
    }
    dir
}

/// Removes the directory of a test.
fn remove(dir: &Path) {
    // arch-lint: allow(no-sync-io) reason="a test makes and removes a directory of its own under the temp dir, with no async runtime"
    if let Err(error) = std::fs::remove_dir_all(dir) {
        crate::fail(format!("{}: {error}", dir.display()));
    }
}

/// The outcome of a call that comes to one.
fn outcome(result: Result<Outcome, Failure>) -> Outcome {
    match result {
        Ok(outcome) => outcome,
        Err(failure) => crate::fail(format!("expected an outcome, got the failure:\n{failure}")),
    }
}

/// The failure of a call that fails.
fn failure(result: Result<Outcome, Failure>) -> Failure {
    match result {
        Err(failure) => failure,
        Ok(outcome) => crate::fail(format!(
            "expected a failure, got an outcome that wrote {:?}",
            outcome.written
        )),
    }
}

/// A target between the markers `<!-- a -->` and `<!-- /a -->`.
fn block(path: &Path, rendered: &str) -> Target {
    Target {
        path: path.to_path_buf(),
        place: Place::Between {
            open: "<!-- a -->",
            close: "<!-- /a -->",
        },
        rendered: rendered.to_owned(),
    }
}

/// A target of the whole file.
fn whole(path: &Path, rendered: &str) -> Target {
    Target {
        path: path.to_path_buf(),
        place: Place::Whole,
        rendered: rendered.to_owned(),
    }
}

#[test]
fn a_block_between_markers_is_compared_and_a_missing_marker_named() {
    let dir = scratch("a_block_between_markers_is_compared_and_a_missing_marker_named");
    let file = dir.join("doc.md");
    crate::write(&file, "head\n<!-- a -->\none\ntwo\n<!-- /a -->\ntail\n");

    // An equal block compares, and writes nothing.
    let equal = outcome(compare_or_bless_with(
        &[block(&file, "\none\ntwo\n")],
        Act::Compare,
    ));
    assert!(equal.written.is_empty());

    // A differing block fails as one block, headed and marked as the rule says.
    let differing = failure(compare_or_bless_with(
        &[block(&file, "\none\nthree\n")],
        Act::Compare,
    ));
    let said = differing.to_string();
    match differing {
        Failure::Differ(blocks) => {
            assert_eq!(blocks.len(), 1);
            assert_eq!(blocks[0].path, file);
            assert_eq!(blocks[0].diff, " \n one\n-two\n+three");
        }
        _ => crate::fail(format!("expected a difference, got: {said}")),
    }
    let name = file.display();
    assert_eq!(
        said,
        format!("--- {name}: held\n+++ {name}: generated\n \n one\n-two\n+three")
    );

    // A marker that is not there is named, under either act.
    let no_open = dir.join("no-open.md");
    crate::write(&no_open, "nothing marks the place\n");
    let no_close = dir.join("no-close.md");
    crate::write(
        &no_close,
        "<!-- /a -->\nbefore the open marker\n<!-- a -->\n",
    );
    for act in [Act::Compare, Act::Write] {
        let missing_open = failure(compare_or_bless_with(&[block(&no_open, "x")], act));
        assert!(
            matches!(
                missing_open,
                Failure::NoMarker { ref path, marker } if *path == no_open && marker == "<!-- a -->"
            ),
            "{missing_open}"
        );
    }
    for act in [Act::Compare, Act::Write] {
        let missing_close = failure(compare_or_bless_with(&[block(&no_close, "x")], act));
        assert!(
            matches!(
                missing_close,
                Failure::NoMarker { ref path, marker } if *path == no_close && marker == "<!-- /a -->"
            ),
            "{missing_close}"
        );
    }

    // A file that is not there is empty for a whole file, and named for markers.
    let absent = dir.join("absent.md");
    let whole_of_nothing = failure(compare_or_bless_with(
        &[whole(&absent, "x\n")],
        Act::Compare,
    ));
    match whole_of_nothing {
        Failure::Differ(blocks) => {
            assert_eq!(blocks.len(), 1);
            assert_eq!(blocks[0].path, absent);
            assert_eq!(blocks[0].diff, "+x");
        }
        _ => crate::fail(format!("expected a difference: {whole_of_nothing}")),
    }
    let between_in_nothing = failure(compare_or_bless_with(&[block(&absent, "x")], Act::Compare));
    assert!(
        matches!(between_in_nothing, Failure::Missing(ref path) if *path == absent),
        "{between_in_nothing}"
    );
    remove(&dir);
}

#[test]
fn the_targets_of_a_file_are_written_once_and_only_when_asked() {
    let dir = scratch("the_targets_of_a_file_are_written_once_and_only_when_asked");
    let doc = dir.join("doc.md");
    let before =
        "top\n<!-- a -->\nold a\n<!-- /a -->\nmid\n<!-- b -->\nold b\n<!-- /b -->\nbottom\n";
    crate::write(&doc, before);
    let json = dir.join("new/deeper/out.json");
    let targets = [
        block(&doc, "\nnew a\n"),
        Target {
            path: doc.clone(),
            place: Place::Between {
                open: "<!-- b -->",
                close: "<!-- /b -->",
            },
            rendered: "\nnew b\n".to_owned(),
        },
        whole(&json, "{}\n"),
    ];

    // Compared, nothing changes: one block per differing target, and no file is made.
    let differing = failure(compare_or_bless_with(&targets, Act::Compare));
    match differing {
        Failure::Differ(blocks) => assert_eq!(blocks.len(), 3),
        _ => crate::fail(format!("expected differences: {differing}")),
    }
    assert_eq!(crate::read(&doc), before);
    assert!(matches!(held(&json), Ok(Held::Missing)));

    // Written, each file once, with the text outside the markers kept.
    let written = outcome(compare_or_bless_with(&targets, Act::Write));
    assert_eq!(written.written, [doc.clone(), json.clone()]);
    assert_eq!(
        crate::read(&doc),
        "top\n<!-- a -->\nnew a\n<!-- /a -->\nmid\n<!-- b -->\nnew b\n<!-- /b -->\nbottom\n"
    );
    assert_eq!(crate::read(&json), "{}\n");

    // Equal files are not written again, asked or not.
    for act in [Act::Write, Act::Compare] {
        let again = outcome(compare_or_bless_with(&targets, act));
        assert!(again.written.is_empty());
    }

    // A whole-file target beside another target of its file is refused.
    let misplaced = failure(compare_or_bless_with(
        &[whole(&doc, "x"), block(&doc, "y")],
        Act::Compare,
    ));
    assert!(
        matches!(misplaced, Failure::WholeNotAlone(ref path) if *path == doc),
        "{misplaced}"
    );
    remove(&dir);
}

#[test]
fn a_file_that_cannot_be_read_is_a_failure_naming_its_path() {
    let dir = scratch("a_file_that_cannot_be_read_is_a_failure_naming_its_path");
    // A directory is no file: reading it is an error that is not "not found".
    let unreadable = failure(compare_or_bless_with(&[whole(&dir, "x\n")], Act::Compare));
    assert!(
        matches!(unreadable, Failure::Unreadable { ref path, .. } if *path == dir),
        "{unreadable}"
    );
    assert!(
        unreadable
            .to_string()
            .starts_with(&dir.display().to_string())
    );
    remove(&dir);
}

#[test]
fn the_line_diff_marks_what_each_side_alone_has() {
    assert_eq!(diff("a\nb", "a\nb"), " a\n b");
    assert_eq!(
        diff("a\nb\nc\nheld-tail", "a\nx\nc\ngenerated-1\ngenerated-2"),
        " a\n-b\n+x\n c\n-held-tail\n+generated-1\n+generated-2"
    );
    // The lines after the last shared one, on either side.
    assert_eq!(diff("a\nb\nc", "a"), " a\n-b\n-c");
    assert_eq!(diff("a", "a\nb\nc"), " a\n+b\n+c");
    assert_eq!(diff("", "x"), "+x");
    assert_eq!(diff("x", ""), "-x");
}
