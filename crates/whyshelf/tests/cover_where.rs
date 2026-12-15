//! A covering link into a book that selects the documents it expects (#249), on the
//! binary and a small project of files: `cover = { strength = "error", where = {
//! needs = "integration" } }` expects only the documents of the target book whose
//! `needs` is `integration`, so a document that does not select is no gap; `get` says
//! for each document how it stands with each covering link into its book, and `map`
//! says the conditions of the `where`; a `where` that names a field the target book
//! does not declare, a value that is not one of the field, a `where` on a link to
//! artifacts or a value that is not text is refused.

mod common;

use common::{Project, doc, json, stderr_lines};

/// The declaration: `requirement` (field `needs`, optional) and `verification`,
/// whose link `checks` covers the requirements that `cover` says, and `extra` after
/// them.
fn books(cover: &str, extra: &str) -> String {
    format!(
        "[[book]]\nname = \"requirement\"\ndir = \"reqs\"\nkey = {{ prefix = \"R\" }}\n\
         [[book.field]]\nname = \"title\"\ntype = \"text\"\nrequired = true\n\
         [[book.field]]\nname = \"needs\"\ntype = {{ enum = [\"unit\", \"integration\", \"none\"] }}\n\
         [[book]]\nname = \"verification\"\ndir = \"vers\"\nkey = {{ prefix = \"V\" }}\n\
         [[book.field]]\nname = \"title\"\ntype = \"text\"\nrequired = true\n\
         [[book.link]]\nname = \"checks\"\ntarget = \"requirement\"\nmeans = \"depends\"\n\
         cover = {cover}\n{extra}"
    )
}

/// The cover the feature is about.
const WHERE: &str = r#"{ strength = "error", where = { needs = "integration" } }"#;

/// The requirement `R-<n>`, with this `needs` when there is one.
fn requirement(n: u32, needs: Option<&str>) -> String {
    let entries = needs.map_or_else(String::new, |needs| format!("needs: \"{needs}\"\n"));
    doc(
        "R",
        1,
        n,
        &format!("Requirement {n}"),
        &entries,
        "The body.",
    )
}

/// The project of the requirements R-1 (needs `integration`), R-2 (needs `unit`) and
/// R-3 (no `needs`), with this declaration, and the verification V-9, which checks
/// none of them (the directory of a book is expected to be there).
fn project(name: &str, books: &str) -> Project {
    let project = Project::empty(name);
    project.write(".whyshelf/books.toml", books);
    project.write("reqs/R-1.md", requirement(1, Some("integration")));
    project.write("reqs/R-2.md", requirement(2, Some("unit")));
    project.write("reqs/R-3.md", requirement(3, None));
    project.write(
        "vers/V-9.md",
        doc("V", 2, 9, "Verification 9", "", "The body."),
    );
    project
}

/// The verification `V-1`, which checks R-1.
fn write_verification(project: &Project) {
    project.write(
        "vers/V-1.md",
        doc(
            "V",
            2,
            1,
            "Verification 1",
            "checks: [\"R-1\"]\n",
            "The body.",
        ),
    );
}

/// The keys of the documents `check` lists under `uncovered`, each with its link.
fn uncovered(answer: &serde_json::Value) -> Vec<(String, String)> {
    answer["uncovered"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            (
                entry["doc"]["key"].as_str().unwrap().to_owned(),
                entry["link"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

#[test]
fn only_the_documents_the_where_selects_are_expected() {
    let project = project("cover-where-gap", &books(WHERE, ""));
    let out = project.run(&["check"]);
    assert_eq!(out.status.code(), Some(1), "{}", json(&out));
    let answer = json(&out);
    assert_eq!(answer["clean"], false);
    // R-2 needs `unit` and R-3 writes no `needs`: neither is selected, so neither is
    // a gap, and nothing else is wrong.
    assert_eq!(
        uncovered(&answer),
        [("requirement:R-1".to_owned(), "checks".to_owned())],
        "{answer}"
    );
    assert_eq!(answer["faults"].as_array().unwrap().len(), 1, "{answer}");
}

#[test]
fn a_warn_cover_with_a_where_leaves_check_clean_and_warns_of_the_selected_gap_only() {
    let project = project(
        "cover-where-warn",
        &books(
            r#"{ strength = "warn", where = { needs = "integration" } }"#,
            "",
        ),
    );
    let out = project.run(&["check"]);
    assert_eq!(out.status.code(), Some(0), "{}", json(&out));
    let answer = json(&out);
    assert_eq!(answer["clean"], true, "{answer}");
    assert_eq!(answer["faults"], serde_json::json!([]), "{answer}");
    assert_eq!(
        uncovered(&answer),
        [("requirement:R-1".to_owned(), "checks".to_owned())],
        "{answer}"
    );
    assert_eq!(answer["uncovered"][0]["severity"], "warn", "{answer}");
    let warnings: Vec<String> = stderr_lines(&out)
        .into_iter()
        .filter(|line| line.contains("is reached by no"))
        .collect();
    assert_eq!(
        warnings,
        ["warning: requirement:R-1 is reached by no verification.checks (cover = \"warn\")"],
        "{warnings:?}"
    );
}

#[test]
fn a_document_that_reaches_the_selected_one_leaves_check_clean() {
    let project = project("cover-where-reached", &books(WHERE, ""));
    write_verification(&project);
    let out = project.run(&["check"]);
    assert_eq!(out.status.code(), Some(0), "{}", json(&out));
    let answer = json(&out);
    assert_eq!(answer["clean"], true, "{answer}");
    assert_eq!(answer["uncovered"], serde_json::json!([]), "{answer}");
}

#[test]
fn get_says_how_a_document_stands_with_each_covering_link_into_its_book() {
    let project = project("cover-where-get", &books(WHERE, ""));
    let gap = json(&project.run(&["get", "R-1"]));
    assert_eq!(
        gap["covering"],
        serde_json::json!([{
            "book": "verification",
            "link": "checks",
            "severity": "error",
            "stands": "gap",
            "reached_by": [],
        }]),
        "{gap}"
    );

    write_verification(&project);
    let reached = json(&project.run(&["get", "R-1"]));
    let covering = &reached["covering"][0];
    assert_eq!(covering["stands"], "reached", "{reached}");
    assert_eq!(covering["book"], "verification");
    assert_eq!(covering["link"], "checks");
    assert_eq!(covering["severity"], "error");
    assert_eq!(
        covering["reached_by"].as_array().unwrap().len(),
        1,
        "{reached}"
    );
    assert_eq!(covering["reached_by"][0]["key"], "verification:V-1");

    // The document the `where` does not select, whether its field holds another value
    // or is not written, is no gap of the link; and nobody is named as reaching it.
    for key in ["R-2", "R-3"] {
        let answer = json(&project.run(&["get", key]));
        let covering = &answer["covering"][0];
        assert_eq!(covering["stands"], "not_selected", "{key}: {answer}");
        assert_eq!(covering["reached_by"], serde_json::json!([]), "{key}");
    }

    // A document of a book no covering link points into has none.
    let verification = json(&project.run(&["get", "V-1"]));
    assert_eq!(
        verification["covering"],
        serde_json::json!([]),
        "{verification}"
    );
}

#[test]
fn map_says_the_conditions_of_a_where_and_null_for_a_link_with_none() {
    let covers_all = "[[book.link]]\nname = \"covers_all\"\ntarget = \"requirement\"\nmeans = \"depends\"\ncover = \"warn\"\n";
    let project = project("cover-where-map", &books(WHERE, covers_all));
    let out = project.run(&["map"]);
    assert_eq!(out.status.code(), Some(0), "{}", json(&out));
    let answer = json(&out);
    let link = |name: &str| {
        answer["links"]
            .as_array()
            .unwrap()
            .iter()
            .find(|link| link["from"] == "verification" && link["name"] == name)
            .unwrap_or_else(|| panic!("no link {name}: {answer}"))
            .clone()
    };
    assert_eq!(
        link("checks")["where"],
        serde_json::json!([{ "field": "needs", "value": "integration" }])
    );
    assert_eq!(link("checks")["cover"], true);
    assert_eq!(link("checks")["cover_severity"], "error");
    assert!(link("covers_all")["where"].is_null());
    assert_eq!(link("covers_all")["cover_severity"], "warn");
    let diagram = answer["diagram"].as_str().unwrap();
    assert!(
        diagram.contains("cover where needs=integration"),
        "{diagram}"
    );
    assert!(diagram.contains("cover(warn)"), "{diagram}");
}

#[test]
fn a_where_that_cannot_be_read_against_the_target_book_is_a_problem_of_the_declaration() {
    let files = "[[book.link]]\nname = \"files\"\ntarget = \"artifact\"\nspace = \"file\"\nmeans = \"depends\"\n";
    for (name, books, named) in [
        (
            "cover-where-nofield",
            books(r#"{ where = { kind = "x" } }"#, ""),
            "kind",
        ),
        (
            "cover-where-noword",
            books(r#"{ where = { needs = "sometimes" } }"#, ""),
            "needs",
        ),
        (
            "cover-where-artifact",
            books(
                "true",
                &format!("{files}cover = {{ include = ['a'], where = {{ needs = 'unit' }} }}\n"),
            ),
            "where",
        ),
    ] {
        let project = project(name, &books);
        let out = project.run(&["check"]);
        assert_eq!(out.status.code(), Some(1), "{name}: {}", json(&out));
        let answer = json(&out);
        assert_eq!(answer["clean"], false, "{name}");
        let problems = answer["schema_problems"].to_string();
        assert!(
            answer["schema_problems"]
                .as_array()
                .is_some_and(|p| !p.is_empty()),
            "{name}: {answer}"
        );
        assert!(problems.contains(named), "{name}: {problems}");
    }
}

#[test]
fn a_where_value_that_is_not_text_is_refused() {
    let project = project(
        "cover-where-integer",
        &books(r#"{ where = { needs = 3 } }"#, ""),
    );
    let out = project.run(&["check"]);
    assert_ne!(out.status.code(), Some(0));
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(said.contains("`cover` takes"), "{said}");
}

#[test]
fn a_cover_with_no_where_expects_every_document_as_before() {
    let project = project("cover-where-none", &books("true", ""));
    let out = project.run(&["check"]);
    assert_eq!(out.status.code(), Some(1), "{}", json(&out));
    let answer = json(&out);
    assert_eq!(
        uncovered(&answer),
        [
            ("requirement:R-1".to_owned(), "checks".to_owned()),
            ("requirement:R-2".to_owned(), "checks".to_owned()),
            ("requirement:R-3".to_owned(), "checks".to_owned()),
        ],
        "{answer}"
    );
    let get = json(&project.run(&["get", "R-2"]));
    assert_eq!(get["covering"][0]["stands"], "gap", "{get}");
    let map = json(&project.run(&["map"]));
    assert!(map["links"][0]["where"].is_null(), "{map}");
}
