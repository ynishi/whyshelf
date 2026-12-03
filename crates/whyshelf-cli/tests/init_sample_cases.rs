//! The links to tests of the sample, on the binary: in a project `init --template
//! sample` made, with its declaration as written, a verification made by `new`
//! names one test function in `cases` and a file in `tests`; an edit of another
//! test, or a comment and a blank line in the file, leaves it fresh; an edit of its
//! test, then of the file's text, makes it stale, naming each.

mod common;

use std::fs;

use common::{Project, json};

/// A file of tests of a project of the sample, and a fixture beside it.
const NOTES: &str = "tests/notes.rs";
const FIXTURE: &str = "tests/fixture.txt";

/// Two tests, the text of [`NOTES`].
const NOTES_TESTS: &str = "#[test]
fn saves_whole() {
    assert_eq!(save(\"a\"), \"a\");
}

#[test]
fn keeps_old_text() {
    assert_eq!(keep(\"b\"), \"b\");
}
";

fn stderr(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Where `V-2` stands, and its causes as text.
fn standing_of_v2(project: &Project) -> (serde_json::Value, String) {
    let row = &json(&project.run(&["get", "V-2"]))["row"];
    (row["standing"].clone(), row["causes"].to_string())
}

/// `path` of the project with `from` replaced by `to`.
fn edit(project: &Project, path: &str, from: &str, to: &str) {
    let path = project.0.join(path);
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains(from), "{from}");
    fs::write(path, text.replacen(from, to, 1)).unwrap();
}

#[test]
fn init_sample_names_a_test_by_function_and_an_edit_of_another_test_leaves_it_fresh() {
    let project = Project::empty("init-sample-cases");
    let output = project.run(&["init", "--template", "sample"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    fs::create_dir_all(project.0.join("tests")).unwrap();
    fs::write(project.0.join(NOTES), NOTES_TESTS).unwrap();
    fs::write(project.0.join(FIXTURE), "a note\n").unwrap();

    // The declaration as `init` wrote it takes a test by name and a file whole.
    let new = project.run(&[
        "new",
        "verification",
        "--title",
        "A save keeps the file whole",
        "method=test",
        "checks+=DEC-1",
        "cases+=tests/notes.rs::saves_whole",
        "tests+=tests/fixture.txt",
    ]);
    assert_eq!(new.status.code(), Some(0), "{}", stderr(&new));
    assert_eq!(json(&new)["doc"]["key"], "verification:V-2");
    let check = project.run(&["check"]);
    assert_eq!(check.status.code(), Some(0), "{}", stderr(&check));
    let check = json(&check);
    assert_eq!(check["clean"], true, "{check}");
    assert_eq!(check["absent"], serde_json::json!([]));
    assert_eq!(check["unknown"], serde_json::json!([]));
    let approve = project.run(&["judge", "approve", "--pending", "--reason", "it holds"]);
    assert_eq!(approve.status.code(), Some(0), "{}", stderr(&approve));
    assert_eq!(standing_of_v2(&project).0, "fresh");

    // Another test of the file, and a comment and a blank line in the fixture.
    edit(&project, NOTES, "keep(\"b\")", "keep(\"c\")");
    edit(&project, FIXTURE, "a note", "// why\n\na note");
    let (standing, causes) = standing_of_v2(&project);
    assert_eq!(standing, "fresh", "{causes}");

    // Its own test.
    edit(&project, NOTES, "save(\"a\")", "save(\"d\")");
    let (standing, causes) = standing_of_v2(&project);
    assert_eq!(standing, "stale", "{causes}");
    assert!(causes.contains("artifact_changed"), "{causes}");
    assert!(causes.contains("tests/notes.rs::saves_whole"), "{causes}");
    assert!(!causes.contains(FIXTURE), "{causes}");

    // Then the text of the fixture.
    edit(&project, FIXTURE, "a note", "another note");
    let (standing, causes) = standing_of_v2(&project);
    assert_eq!(standing, "stale", "{causes}");
    assert!(causes.contains("tests/notes.rs::saves_whole"), "{causes}");
    assert!(causes.contains(FIXTURE), "{causes}");
}
