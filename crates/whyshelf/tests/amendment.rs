//! An amendment, on the binary and a small project of files: `judge amend` declares a
//! change of an approved requirement and lists the decisions below it; each is judged on
//! its own with `--amendment`, and `amendments` shows how; a decision with no judgement
//! within it stays stale with the commands that can judge it; a document the amendment
//! does not reach, an amendment that is none and a run the rules choose are refused, and
//! a refused judgement writes nothing; a project with no amendment answers none.

mod common;

use std::collections::BTreeSet;

use serde_json::{Value, json as value};

use common::{Project, arguments_refused, doc, json, succeeded};

/// Requirements, and decisions that stand on them (`on`).
const BOOKS: &str = r#"[[book]]
name = "requirement"
dir = "reqs"
key = { prefix = "REQ" }
[[book.field]]
name = "title"
type = "text"
required = true

[[book]]
name = "decision"
dir = "decs"
key = { prefix = "DEC" }
[[book.field]]
name = "title"
type = "text"
required = true
[[book.link]]
name = "on"
target = "requirement"
means = "depends"
"#;

/// An id no record has.
const NO_RECORD: &str = "01a1c4f0-0000-7000-8000-000000000099";

/// The requirement REQ-1 with this body.
fn requirement(body: &str) -> String {
    doc("REQ", 1, 1, "Requirement 1", "", body)
}

/// The decision DEC-`n`, on REQ-1 when `on` is true.
fn decision(n: u32, on: bool) -> String {
    let entries = if on { "on: [REQ-1]\n" } else { "" };
    doc("DEC", 2, n, &format!("Decision {n}"), entries, "The body.")
}

/// A project with REQ-1, and DEC-1 and DEC-2 on it, all approved.
fn approved_project(name: &str) -> Project {
    let project = Project::empty(name);
    project.write(".whyshelf/books.toml", BOOKS);
    project.write("reqs/REQ-1.md", requirement("The body."));
    project.write("decs/DEC-1.md", decision(1, true));
    project.write("decs/DEC-2.md", decision(2, true));
    succeeded(&project.run(&["judge", "approve", "REQ-1", "DEC-1", "DEC-2"]));
    project
}

/// The member of `amendment` whose document has `key`.
fn member<'a>(amendment: &'a Value, key: &str) -> &'a Value {
    amendment["members"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["row"]["doc"]["key"] == key)
        .unwrap_or_else(|| panic!("no member {key}: {amendment}"))
}

/// The one amendment `amendments <id>` answers.
fn amendment_now(project: &Project, id: &str) -> Value {
    let output = project.run(&["amendments", id]);
    succeeded(&output);
    let answer = json(&output);
    assert_eq!(answer["amendments"].as_array().map(Vec::len), Some(1));
    answer["amendments"][0].clone()
}

/// The files of the ledger, by name.
fn ledger_files(project: &Project) -> BTreeSet<String> {
    let ledger = project.0.join(".whyshelf/ledger");
    project
        .files()
        .into_keys()
        .filter(|path| path.parent() == Some(ledger.as_path()))
        .filter_map(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .collect()
}

#[test]
fn an_amendment_lists_what_it_reaches_and_each_is_judged_within_it_on_its_own() {
    let project = approved_project("amendment");

    let output = project.run(&["judge", "amend", "REQ-1", "--reason", "r"]);
    succeeded(&output);
    let answer = json(&output);
    assert_eq!(answer["version"], 2);
    let declared = &answer["amendment"];
    let id = declared["amendment"].as_str().unwrap().to_owned();
    assert_eq!(declared["reason"], "r");
    assert_eq!(declared["docs"][0]["key"], "requirement:REQ-1");
    let roles: Vec<(String, String)> = declared["members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            (
                m["row"]["doc"]["key"].as_str().unwrap().to_owned(),
                m["role"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        roles[0],
        ("requirement:REQ-1".to_owned(), "named".to_owned())
    );
    assert_eq!(
        roles[1..].iter().cloned().collect::<BTreeSet<_>>(),
        BTreeSet::from([
            ("decision:DEC-1".to_owned(), "below".to_owned()),
            ("decision:DEC-2".to_owned(), "below".to_owned()),
        ])
    );
    assert_eq!(
        declared["progress"],
        value!({ "state": "open", "count": 3 })
    );
    for key in ["requirement:REQ-1", "decision:DEC-1", "decision:DEC-2"] {
        let one = member(declared, key);
        assert_eq!(one["judgement"], Value::Null);
        assert_eq!(one["next"].as_array().map(Vec::len), Some(4), "{one}");
    }
    assert!(declared.get("untold").is_none());

    // The requirement is edited and approved within the amendment; DEC-1 is read and
    // approved within it as it is.
    project.write("reqs/REQ-1.md", requirement("An edited body."));
    succeeded(&project.run(&[
        "judge",
        "approve",
        "--amendment",
        &id,
        "REQ-1",
        "--reason",
        "edited",
    ]));
    succeeded(&project.run(&[
        "judge",
        "approve",
        "--amendment",
        &id,
        "DEC-1",
        "--reason",
        "holds",
    ]));

    let now = amendment_now(&project, &id);
    let req = member(&now, "requirement:REQ-1");
    assert_eq!(req["judgement"]["verdict"], "approved");
    assert_eq!(req["judgement"]["since"], "edited");
    let dec1 = member(&now, "decision:DEC-1");
    assert_eq!(dec1["judgement"]["verdict"], "approved");
    assert_eq!(dec1["judgement"]["since"], "same");
    assert_eq!(dec1["row"]["standing"], "fresh");
    assert_eq!(dec1["next"], value!([]));
    let dec2 = member(&now, "decision:DEC-2");
    assert_eq!(dec2["judgement"], Value::Null);
    assert_eq!(dec2["row"]["standing"], "stale");
    let next = dec2["next"].as_array().unwrap();
    assert_eq!(next.len(), 4);
    assert!(
        next.iter()
            .any(|c| c.as_str().unwrap().contains(&format!("--amendment {id}"))),
        "{next:?}"
    );
    assert_eq!(now["progress"], value!({ "state": "open", "count": 1 }));

    // DEC-2 is deprecated within it: every member is judged.
    succeeded(&project.run(&[
        "judge",
        "deprecate",
        "--amendment",
        &id,
        "DEC-2",
        "--reason",
        "replaced",
    ]));
    let now = amendment_now(&project, &id);
    let dec2 = member(&now, "decision:DEC-2");
    assert_eq!(dec2["judgement"]["verdict"], "deprecated");
    assert_eq!(dec2["judgement"]["since"], Value::Null);
    assert_eq!(now["progress"], value!({ "state": "all" }));

    // The decision that stands about DEC-1 names the amendment.
    let got = project.run(&["get", "DEC-1"]);
    succeeded(&got);
    assert_eq!(json(&got)["row"]["decision"]["amendment"], id.as_str());

    // Every amendment that stands, with no id named.
    let all = project.run(&["amendments"]);
    succeeded(&all);
    assert_eq!(json(&all)["amendments"][0]["amendment"], id.as_str());
}

#[test]
fn a_judgement_within_an_amendment_that_cannot_be_made_is_refused_and_writes_nothing() {
    let project = approved_project("amendment-refused");
    project.write("decs/DEC-3.md", decision(3, false));
    let output = project.run(&["judge", "amend", "REQ-1", "--reason", "r"]);
    succeeded(&output);
    let id = json(&output)["amendment"]["amendment"]
        .as_str()
        .unwrap()
        .to_owned();
    let before = ledger_files(&project);

    // DEC-3 stands on nothing the amendment names: it is outside it.
    let outside = project.run(&["judge", "approve", "--amendment", &id, "DEC-3"]);
    assert_eq!(outside.status.code(), Some(1), "{outside:?}");
    assert_eq!(ledger_files(&project), before);

    // An id that is no amendment is a request error.
    let unknown = project.run(&["judge", "approve", "--amendment", NO_RECORD, "DEC-1"]);
    assert_eq!(unknown.status.code(), Some(2), "{unknown:?}");
    assert_eq!(ledger_files(&project), before);

    // A run the rules choose judges nothing within an amendment.
    let chosen = project.run(&[
        "judge",
        "approve",
        "--stale",
        "--amendment",
        &id,
        "--reason",
        "x",
    ]);
    assert!(arguments_refused(&chosen), "{chosen:?}");
    assert_eq!(ledger_files(&project), before);
}

#[test]
fn a_fresh_member_approved_by_its_own_reader_within_the_amendment_is_judged_within() {
    let project = approved_project("amendment-fresh");
    let output = project.run(&["judge", "amend", "REQ-1", "--reason", "r"]);
    succeeded(&output);
    let id = json(&output)["amendment"]["amendment"]
        .as_str()
        .unwrap()
        .to_owned();
    let before = ledger_files(&project).len();

    // DEC-1 holds as it is and was approved by the same name: within the amendment the
    // approval is written, not left out as a repeat.
    let approved = project.run(&[
        "judge",
        "approve",
        "--amendment",
        &id,
        "DEC-1",
        "--reason",
        "holds",
    ]);
    succeeded(&approved);
    assert_eq!(json(&approved)["left_out"], value!([]), "{approved:?}");
    assert_eq!(ledger_files(&project).len(), before + 1);
    let now = amendment_now(&project, &id);
    let dec1 = member(&now, "decision:DEC-1");
    assert_eq!(dec1["judgement"]["verdict"], "approved");
    assert_eq!(dec1["judgement"]["since"], "same");

    // Asked again within the same amendment, it adds nothing and is left out.
    let again = project.run(&[
        "judge",
        "approve",
        "--amendment",
        &id,
        "DEC-1",
        "--reason",
        "holds",
    ]);
    succeeded(&again);
    assert_eq!(
        json(&again)["left_out"][0]["reason"],
        "repeats",
        "{again:?}"
    );
    assert_eq!(ledger_files(&project).len(), before + 1);
}

#[test]
fn a_project_with_no_amendment_answers_none_and_no_decision_names_one() {
    let project = approved_project("amendment-none");
    let output = project.run(&["amendments"]);
    succeeded(&output);
    assert_eq!(json(&output)["amendments"], value!([]));
    let got = project.run(&["get", "DEC-1"]);
    succeeded(&got);
    let decision = &json(&got)["row"]["decision"];
    assert!(decision.is_object(), "{decision}");
    assert!(decision.get("amendment").is_none(), "{decision}");
}
