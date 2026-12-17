//! The promises of the space `py-test` and its preset `py-test`, on the binary: a
//! verification whose `tests` name Python tests by their file, classes and function is
//! approved on the text of their definitions; an edit of another test in the same
//! file leaves it fresh, an edit of its own test makes it stale (`artifact_changed`),
//! and a test removed or renamed breaks it, as does a test whose class pytest no longer
//! collects (its base holds `__test__ = False`), a notice through a link that only
//! informs; a test in a file that does not lex cannot
//! be told, and no approval stands on it; a text with a parameter id is no name. A
//! cover of `cases` over the `.py` files lists the tests no verification names, a test a
//! class takes from a test case of the project among them, and a test of a test case of
//! the project the test file imports, under the name it binds, whose approval stands on
//! the `def` in that test case.
//!
//! The tests are small Python files of the project, read and lexed by the binary: no
//! program but the binary (and Git, for the cover) is run.

mod common;

use std::fs;

use common::{BOOKS as NOTE_BOOKS, NOTE, Project, json};

const BOOKS: &str = r#"[[book]]
name = "verification"
dir = "verifications"
key = { prefix = "V" }
[[book.field]]
name = "title"
type = "text"
required = true
[[book.link]]
name = "tests"
target = "artifact"
preset = "py-test"
"#;

const SOURCE: &str = r#"import pytest


class TestCart:
    """The cart."""

    def test_adds_an_item(self):
        """Adds one."""
        # The items of a cart.
        assert count([1, 2]) == 2

    def test_keeps_the_order(self):
        assert order([2, 1]) == [1, 2]


def test_top_level():
    assert True
"#;

const NAME: &str = "tests/test_cart.py::TestCart::test_adds_an_item";

/// A project whose verification `V-1` names these tests.
fn project(name: &str, tests: &[&str]) -> Project {
    project_of(name, BOOKS, tests)
}

/// A project of the books `books` whose verification `V-1` names these tests.
fn project_of(name: &str, books: &str, tests: &[&str]) -> Project {
    let tests: Vec<String> = tests.iter().map(|t| format!("\"{t}\"")).collect();
    let doc = format!(
        "---\nid: \"01a1c4f0-0000-7000-8000-000000000001\"\nkey: \"V-1\"\ntitle: \"Items are added\"\ntests: [{}]\n---\nThe body.\n",
        tests.join(", ")
    );
    let project = Project::with(name, books, "");
    fs::remove_dir_all(project.0.join("notes")).unwrap();
    fs::create_dir_all(project.0.join("verifications")).unwrap();
    fs::write(project.0.join("verifications/V-1.md"), doc).unwrap();
    fs::create_dir_all(project.0.join("tests")).unwrap();
    fs::write(project.0.join("tests/test_cart.py"), SOURCE).unwrap();
    project
}

fn standing(project: &Project) -> (serde_json::Value, String) {
    let row = &json(&project.run(&["get", "V-1"]))["row"];
    (row["standing"].clone(), row["causes"].to_string())
}

fn edit(project: &Project, from: &str, to: &str) {
    let path = project.0.join("tests/test_cart.py");
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains(from), "{from}");
    fs::write(path, text.replace(from, to)).unwrap();
}

#[test]
fn a_verification_stands_on_the_text_of_the_python_tests_it_names() {
    let project = project("py-tests", &[NAME]);
    let map = json(&project.run(&["map"]));
    assert_eq!(map["links"][0]["preset"], "py-test");
    let check = json(&project.run(&["check"]));
    assert_eq!(check["clean"], true, "{check}");
    assert_eq!(check["absent"], serde_json::json!([]));
    assert_eq!(check["unknown"], serde_json::json!([]));

    assert_eq!(
        project.run(&["judge", "approve", "V-1"]).status.code(),
        Some(0)
    );
    assert_eq!(standing(&project).0, "fresh");

    // Another test of the file, the docstrings, the comments and the spacing of this
    // one.
    edit(&project, "== [1, 2]", "== [1, 2, 3]");
    edit(
        &project,
        "\"\"\"Adds one.\"\"\"",
        "\"\"\"Adds one, said otherwise.\"\"\"",
    );
    edit(
        &project,
        "# The items of a cart.",
        "# The items,\n        # said otherwise.",
    );
    edit(&project, "count([1, 2]) == 2", "count( [1, 2] )   ==   2");
    assert_eq!(standing(&project).0, "fresh");

    // Its own body.
    edit(&project, "==   2", "==   3");
    let (standing_now, causes) = standing(&project);
    assert_eq!(standing_now, "stale", "{causes}");
    assert!(causes.contains("artifact_changed"), "{causes}");
    assert!(causes.contains("test_adds_an_item"), "{causes}");

    // Approved again, then renamed.
    assert_eq!(
        project.run(&["judge", "approve", "V-1"]).status.code(),
        Some(0)
    );
    assert_eq!(standing(&project).0, "fresh");
    edit(
        &project,
        "def test_adds_an_item",
        "def test_adds_every_item",
    );
    let (standing_now, causes) = standing(&project);
    assert_eq!(standing_now, "broken", "{causes}");
    assert!(causes.contains("artifact_gone"), "{causes}");
}

/// The class of the test named built on a base that holds `__test__ = False`, with
/// nothing that may set it again: pytest does not collect it.
fn switch_off(project: &Project) {
    edit(
        project,
        "class TestCart:",
        "class CartBase:\n    __test__ = False\n\n\nclass TestCart(CartBase):",
    );
}

#[test]
fn a_test_of_a_class_pytest_does_not_collect_breaks_the_verification_that_names_it() {
    let project = project("py-tests-switched-off", &[NAME]);
    assert_eq!(
        project.run(&["judge", "approve", "V-1"]).status.code(),
        Some(0)
    );
    assert_eq!(
        project.run(&["stale", "--exit-code"]).status.code(),
        Some(0)
    );
    switch_off(&project);
    let (standing_now, causes) = standing(&project);
    assert_eq!(standing_now, "broken", "{causes}");
    assert!(causes.contains("artifact_gone"), "{causes}");
    assert!(causes.contains("test_adds_an_item"), "{causes}");
    assert_ne!(
        project.run(&["stale", "--exit-code"]).status.code(),
        Some(0)
    );

    // Through a link that only informs: a notice, and nothing stale.
    let informs = format!(
        "{}\n[[preset]]\nname = \"py-informs\"\nspace = \"py-test\"\nmeans = \"informs\"\n",
        BOOKS.replace("preset = \"py-test\"", "preset = \"py-informs\"")
    );
    let project = project_of("py-tests-switched-off-informs", &informs, &[NAME]);
    assert_eq!(
        project.run(&["judge", "approve", "V-1"]).status.code(),
        Some(0)
    );
    switch_off(&project);
    assert_eq!(
        project.run(&["stale", "--exit-code"]).status.code(),
        Some(0)
    );
    let got = json(&project.run(&["get", "V-1"]));
    let notices = got["row"]["notices"].to_string();
    assert!(notices.contains("artifact_absent"), "{got}");
    assert!(notices.contains(NAME), "{got}");
}

#[test]
fn a_test_in_a_file_that_does_not_lex_is_unknown_and_no_approval_stands_on_it() {
    let project = project("py-tests-unlexed", &["tests/test_broken.py::test_holds"]);
    fs::write(
        project.0.join("tests/test_broken.py"),
        "def test_holds():\n    assert (1 +\n",
    )
    .unwrap();
    let output = project.run(&["check"]);
    assert_eq!(output.status.code(), Some(0));
    let check = json(&output);
    assert_eq!(check["clean"], true, "{check}");
    let unknown = &check["unknown"];
    assert_eq!(
        unknown[0]["name"], "tests/test_broken.py::test_holds",
        "{check}"
    );
    assert_eq!(unknown[0]["space"], "py-test");
    assert!(
        unknown[0]["why"]
            .as_str()
            .unwrap()
            .contains("does not lex as Python"),
        "{check}"
    );

    let refused = project.run(&["judge", "approve", "V-1"]);
    assert_ne!(refused.status.code(), Some(0));
    assert_eq!(standing(&project).0, "pending");
}

#[test]
fn a_text_out_of_the_grammar_or_with_a_parameter_id_makes_the_verification_invalid() {
    let whole_file = project("py-tests-no-name", &["tests/test_cart.py"]);
    let check = json(&whole_file.run(&["check"]));
    assert_eq!(check["clean"], false, "{check}");
    assert!(check.to_string().contains("no test name"), "{check}");

    let with_id = project(
        "py-tests-parameter",
        &["tests/test_cart.py::test_top_level[1]"],
    );
    let check = json(&with_id.run(&["check"]));
    assert_eq!(check["clean"], false, "{check}");
    assert!(check.to_string().contains("parameter id"), "{check}");
    assert!(check.to_string().contains("name the function"), "{check}");
}

/// A note book whose link `cases` names Python tests (the preset `py-test`) and covers
/// those of the `.py` files under `tests`.
const COVERING: &str = "[[book.link]]\nname = \"cases\"\ntarget = \"artifact\"\npreset = \"py-test\"\ncover = { include = [\"tests/**/*.py\"] }\n";

#[test]
fn a_cover_of_cases_lists_each_python_test_no_verification_names() {
    let note = NOTE.replace(
        "title: \"A note\"\n",
        "title: \"A note\"\ncases: [\"tests/test_cart.py::TestCart::test_adds_an_item\"]\n",
    );
    let project = Project::with("py-tests-cover", &format!("{NOTE_BOOKS}{COVERING}"), &note);
    fs::create_dir_all(project.0.join("tests")).unwrap();
    fs::write(project.0.join("tests/test_cart.py"), SOURCE).unwrap();
    project.repository(None);

    let output = project.run(&["check"]);
    assert_eq!(output.status.code(), Some(1));
    let answer = json(&output);
    assert_eq!(answer["clean"], false);
    let gaps: Vec<String> = answer["artifact_uncovered"]
        .as_array()
        .unwrap()
        .iter()
        .map(|gap| gap["name"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        gaps,
        [
            "tests/test_cart.py::TestCart::test_keeps_the_order",
            "tests/test_cart.py::test_top_level"
        ]
    );
    assert_eq!(answer["artifact_uncovered"][0]["space"], "py-test");
    let link = &answer["artifact_cover"][0];
    assert_eq!(link["completeness"], "all");
    assert_eq!(link["selected"], 3);

    // Named by a document, the gaps close.
    let note = NOTE.replace(
        "title: \"A note\"\n",
        "title: \"A note\"\ncases: [\"tests/test_cart.py::TestCart::test_adds_an_item\", \"tests/test_cart.py::TestCart::test_keeps_the_order\", \"tests/test_cart.py::test_top_level\"]\n",
    );
    fs::write(project.0.join("notes/N-1.md"), note).unwrap();
    let output = project.run(&["check"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(json(&output)["artifact_cover"][0]["gaps"], 0);
}

/// A base of the project that `unittest` makes a test case: its own method is no test.
const SUPPORT: &str = "import unittest\n\n\nclass AppCase(unittest.TestCase):\n    def setUp(self):\n        self.app = 1\n";

/// A note whose `cases` name the one test of `tests/test_app.py`.
fn naming_the_test_of_the_app() -> String {
    NOTE.replace(
        "title: \"A note\"\n",
        "title: \"A note\"\ncases: [\"tests/test_app.py::RunAppTest::test_runs\"]\n",
    )
}

#[test]
fn a_cover_of_cases_reaches_a_class_built_on_a_helper_base_of_the_project() {
    let project = Project::with(
        "py-tests-helper-base",
        &format!("{NOTE_BOOKS}{COVERING}"),
        &naming_the_test_of_the_app(),
    );
    fs::create_dir_all(project.0.join("tests")).unwrap();
    fs::write(project.0.join("tests/support.py"), SUPPORT).unwrap();
    fs::write(
        project.0.join("tests/test_app.py"),
        "from support import AppCase\n\n\nclass RunAppTest(AppCase):\n    def test_runs(self):\n        assert self.app\n",
    )
    .unwrap();
    project.repository(None);

    // The class is a test class through its base: the file is listed whole, and its
    // one test is named.
    let output = project.run(&["check"]);
    let answer = json(&output);
    assert_eq!(output.status.code(), Some(0), "{answer}");
    assert_eq!(answer["clean"], true, "{answer}");
    assert_eq!(
        answer["artifact_uncovered"],
        serde_json::json!([]),
        "{answer}"
    );
    assert_eq!(answer["unknown"], serde_json::json!([]), "{answer}");
    let link = &answer["artifact_cover"][0];
    assert_eq!(link["completeness"], "all", "{link}");
    assert_eq!(link["gaps"], 0, "{link}");
}

#[test]
fn a_cover_of_cases_reaches_a_class_built_on_a_base_imported_under_a_test_name() {
    let project = Project::with(
        "py-tests-test-named-base",
        &format!("{NOTE_BOOKS}{COVERING}"),
        &naming_the_test_of_the_app(),
    );
    fs::create_dir_all(project.0.join("tests")).unwrap();
    fs::write(
        project.0.join("tests/support.py"),
        "from unittest import TestCase\n\n\nclass TestBase(TestCase):\n    def run_app(self, *argv):\n        return 0\n",
    )
    .unwrap();
    fs::write(
        project.0.join("tests/test_app.py"),
        "from support import TestBase\n\n\nclass RunAppTest(TestBase):\n    def test_runs(self):\n        assert self.run_app() == 0\n",
    )
    .unwrap();
    project.repository(None);

    // The import binds a name that starts with `Test`, but the base it binds was read
    // and adds nothing: the file is listed whole, and its one test is named.
    let output = project.run(&["check"]);
    let answer = json(&output);
    assert_eq!(output.status.code(), Some(0), "{answer}");
    assert_eq!(answer["clean"], true, "{answer}");
    assert_eq!(
        answer["artifact_uncovered"],
        serde_json::json!([]),
        "{answer}"
    );
    assert_eq!(answer["unknown"], serde_json::json!([]), "{answer}");
    let link = &answer["artifact_cover"][0];
    assert_eq!(link["completeness"], "all", "{link}");
    assert_eq!(link["gaps"], 0, "{link}");
}

/// A test case of the project that defines a test.
const ORDER_CASES: &str = "import unittest\n\n\nclass OrderCases(unittest.TestCase):\n    def test_total(self):\n        assert 1 + 1 == 2\n";

/// A class of another name with no test of its own, built on [`ORDER_CASES`]: pytest's
/// collector of a unittest case collects the test it takes.
const SQLITE_ORDERS: &str = "from order_cases import OrderCases\n\n\nclass SqliteOrders(OrderCases):\n    backend = \"sqlite\"\n";

const TAKEN: &str = "tests/test_orders.py::SqliteOrders::test_total";

/// The same test, under the name the import of the test file binds: pytest collects it
/// there too.
const IMPORTED: &str = "tests/test_orders.py::OrderCases::test_total";

/// A note whose `cases` name `cases`.
fn naming(cases: &[&str]) -> String {
    let cases: Vec<String> = cases.iter().map(|c| format!("\"{c}\"")).collect();
    NOTE.replace(
        "title: \"A note\"\n",
        &format!("title: \"A note\"\ncases: [{}]\n", cases.join(", ")),
    )
}

/// The names `answer` says no verification names.
fn uncovered(answer: &serde_json::Value) -> Vec<String> {
    answer["artifact_uncovered"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|gap| gap["name"].as_str().map(str::to_owned))
        .collect()
}

#[test]
fn a_cover_of_cases_lists_a_test_a_class_takes_from_its_bases() {
    let own = "tests/order_cases.py::OrderCases::test_total";
    let project = Project::with(
        "py-tests-taken-cover",
        &format!("{NOTE_BOOKS}{COVERING}"),
        &naming(&[own]),
    );
    fs::create_dir_all(project.0.join("tests")).unwrap();
    fs::write(project.0.join("tests/order_cases.py"), ORDER_CASES).unwrap();
    fs::write(project.0.join("tests/test_orders.py"), SQLITE_ORDERS).unwrap();
    project.repository(None);

    // The file is listed whole, with the test the class takes and the same test under
    // the name the import binds: gaps until named.
    let output = project.run(&["check"]);
    let answer = json(&output);
    assert_eq!(output.status.code(), Some(1), "{answer}");
    let mut gaps = uncovered(&answer);
    gaps.sort();
    assert_eq!(gaps, [IMPORTED, TAKEN], "{answer}");
    let link = &answer["artifact_cover"][0];
    assert_eq!(link["completeness"], "all", "{link}");

    fs::write(
        project.0.join("notes/N-1.md"),
        naming(&[own, IMPORTED, TAKEN]),
    )
    .unwrap();
    let output = project.run(&["check"]);
    let answer = json(&output);
    assert_eq!(output.status.code(), Some(0), "{answer}");
    assert_eq!(answer["clean"], true, "{answer}");
    assert_eq!(answer["unknown"], serde_json::json!([]), "{answer}");
    assert_eq!(answer["artifact_cover"][0]["gaps"], 0, "{answer}");
}

#[test]
fn a_verification_of_a_test_taken_goes_stale_when_the_def_in_the_base_changes() {
    let project = project("py-tests-taken", &[TAKEN]);
    fs::write(project.0.join("tests/order_cases.py"), ORDER_CASES).unwrap();
    fs::write(project.0.join("tests/test_orders.py"), SQLITE_ORDERS).unwrap();
    let check = json(&project.run(&["check"]));
    assert_eq!(check["clean"], true, "{check}");
    assert_eq!(check["unknown"], serde_json::json!([]), "{check}");
    assert_eq!(
        project.run(&["judge", "approve", "V-1"]).status.code(),
        Some(0)
    );
    assert_eq!(standing(&project).0, "fresh");

    // The def in the base: its own text.
    fs::write(
        project.0.join("tests/order_cases.py"),
        ORDER_CASES.replace("1 + 1 == 2", "2 + 2 == 4"),
    )
    .unwrap();
    let (standing_now, causes) = standing(&project);
    assert_eq!(standing_now, "stale", "{causes}");
    assert!(causes.contains("artifact_changed"), "{causes}");
}

#[test]
fn a_cover_of_cases_lists_a_test_case_imported_under_the_name_it_is_imported_as() {
    let own = "tests/order_cases.py::OrderCases::test_total";
    let project = Project::with(
        "py-tests-imported-cover",
        &format!("{NOTE_BOOKS}{COVERING}"),
        &naming(&[own]),
    );
    fs::create_dir_all(project.0.join("tests")).unwrap();
    fs::write(project.0.join("tests/order_cases.py"), ORDER_CASES).unwrap();
    fs::write(
        project.0.join("tests/test_orders.py"),
        "from order_cases import OrderCases\n",
    )
    .unwrap();
    project.repository(None);

    // The import of the test file binds a test case of the project: the file is listed
    // whole, with its test under that name, a gap until named.
    let output = project.run(&["check"]);
    let answer = json(&output);
    assert_eq!(output.status.code(), Some(1), "{answer}");
    assert_eq!(uncovered(&answer), [IMPORTED], "{answer}");
    assert_eq!(
        answer["artifact_cover"][0]["completeness"], "all",
        "{answer}"
    );

    fs::write(project.0.join("notes/N-1.md"), naming(&[own, IMPORTED])).unwrap();
    let output = project.run(&["check"]);
    let answer = json(&output);
    assert_eq!(output.status.code(), Some(0), "{answer}");
    assert_eq!(answer["clean"], true, "{answer}");
    assert_eq!(answer["unknown"], serde_json::json!([]), "{answer}");
}

#[test]
fn a_verification_of_a_test_an_import_takes_goes_stale_when_its_def_changes() {
    let project = project("py-tests-imported", &[IMPORTED]);
    fs::write(project.0.join("tests/order_cases.py"), ORDER_CASES).unwrap();
    fs::write(
        project.0.join("tests/test_orders.py"),
        "from order_cases import OrderCases\n",
    )
    .unwrap();
    let check = json(&project.run(&["check"]));
    assert_eq!(check["clean"], true, "{check}");
    assert_eq!(check["unknown"], serde_json::json!([]), "{check}");
    assert_eq!(
        project.run(&["judge", "approve", "V-1"]).status.code(),
        Some(0)
    );
    assert_eq!(standing(&project).0, "fresh");

    fs::write(
        project.0.join("tests/order_cases.py"),
        ORDER_CASES.replace("1 + 1 == 2", "2 + 2 == 4"),
    )
    .unwrap();
    let (standing_now, causes) = standing(&project);
    assert_eq!(standing_now, "stale", "{causes}");
    assert!(causes.contains("artifact_changed"), "{causes}");
}

#[test]
fn a_class_on_a_base_outside_the_project_stays_a_part_with_why() {
    let project = Project::with(
        "py-tests-outside-base",
        &format!("{NOTE_BOOKS}{COVERING}"),
        &naming_the_test_of_the_app(),
    );
    fs::create_dir_all(project.0.join("tests")).unwrap();
    fs::write(
        project.0.join("tests/test_app.py"),
        "from framework.testing import AppCase\n\n\nclass RunAppTest(AppCase):\n    def test_runs(self):\n        pass\n",
    )
    .unwrap();
    project.repository(None);

    // Its base is no file of the project: the file stays a part, and says why. The cover
    // names no link to list a part whole, so the part makes the listing partial, with
    // no gap counted.
    let output = project.run(&["check"]);
    let answer = json(&output);
    assert_eq!(output.status.code(), Some(1), "{answer}");
    assert_eq!(answer["clean"], false, "{answer}");
    assert_eq!(
        answer["artifact_uncovered"],
        serde_json::json!([]),
        "{answer}"
    );
    let link = &answer["artifact_cover"][0];
    assert_eq!(link["completeness"], "partial", "{link}");
    assert_eq!(link["gaps"], serde_json::Value::Null, "{link}");
    assert_eq!(
        link["why"],
        "parts of it are not listed whole: `tests/test_app.py` in `file` (`class RunAppTest ( AppCase )` at 4:1 may make a test, as a base is imported from a module that is no file of the project, and the file is read, not run)",
        "{link}"
    );
}
