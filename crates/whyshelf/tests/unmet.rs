//! The related approved documents a pending document has not met (#324), on the binary
//! and a small project of files: with `[check] unmet`, `check` lists for each pending
//! document the approved documents among its first `candidates` related ones that it
//! neither links to nor names in its field of documents read and found unrelated, each
//! with the ways it can still be met; at `error` that fails `check` and the gate, at
//! `warn` it is a line on stderr; a project that declares nothing gets the answer it
//! always got. The approval of a pending document asks the same (#425): at `warn` it is
//! made and tells the list, at `error` a named approval is refused and a run of
//! `--pending` leaves the document out and holds back what stands on it; naming,
//! linking to or replacing the approved document approves it all the same. A denied
//! document never approved is asked at its approval as a pending one is, and `check`
//! does not list it; one approved before and then denied is not asked (#430).

mod common;

use std::fs;

use common::{BOOKS, Project, doc, json, stderr_lines};
use serde_json::{Value, json};

/// The three links of a note to a note, one for each meaning, the field of documents read
/// and found unrelated, and `check` as written.
fn books(check: &str) -> String {
    format!(
        "{BOOKS}[[book.field]]\nname = \"unrelated\"\ntype = \"list\"\n\
         [[book.link]]\nname = \"related\"\ntarget = \"note\"\nmeans = \"informs\"\n\
         [[book.link]]\nname = \"base\"\ntarget = \"note\"\nmeans = \"depends\"\n\
         [[book.link]]\nname = \"supersedes\"\ntarget = \"note\"\nmeans = \"replaces\"\n{check}"
    )
}

/// `[check] unmet` looking at three documents, at this strength (`warn` when none).
fn unmet(strength: Option<&str>) -> String {
    let strength = strength.map_or_else(String::new, |s| format!(", strength = \"{s}\""));
    format!("[check]\nunmet = {{ candidates = 3, field = \"unrelated\"{strength} }}\n")
}

/// N-1, pending, with these entries; N-2 about the same and N-3 about something else.
fn write_documents(project: &Project, entries: &str) {
    project.write(
        "notes/N-1.md",
        doc("N", 0, 1, "Draft", entries, "alpha beta gamma"),
    );
    project.write(
        "notes/N-2.md",
        doc("N", 0, 2, "Settled", "", "alpha beta gamma"),
    );
    project.write("notes/N-3.md", doc("N", 0, 3, "Other", "", "zeta eta"));
}

/// The project whose `[check]` is `check`, nothing approved.
fn declared(name: &str, check: &str) -> Project {
    let project = Project::empty(name);
    project.write(".whyshelf/books.toml", books(check));
    write_documents(&project, "");
    project
}

/// The project whose `[check]` is `check`, N-2 approved.
fn project(name: &str, check: &str) -> Project {
    let project = declared(name, check);
    let approved = project.run(&["judge", "approve", "N-2"]);
    assert_eq!(approved.status.code(), Some(0), "{}", json(&approved));
    project
}

/// The lines of stderr that tell a document not met.
fn not_met_lines(output: &std::process::Output) -> Vec<String> {
    stderr_lines(output)
        .into_iter()
        .filter(|line| line.contains("has not met"))
        .collect()
}

/// The lines of stderr that tell an item that names no document.
fn names_nothing_lines(output: &std::process::Output) -> Vec<String> {
    stderr_lines(output)
        .into_iter()
        .filter(|line| line.contains("which names no document"))
        .collect()
}

#[test]
fn a_pending_document_that_has_not_met_a_related_approved_one_is_listed_with_the_ways_out() {
    let project = project("unmet-listed", &unmet(None));
    let out = project.run(&["check"]);
    assert_eq!(out.status.code(), Some(0), "{}", json(&out));
    let answer = json(&out);
    let entries = answer["unmet"].as_array().expect("`unmet` is declared");
    // N-3 is pending and has nothing related; N-2 is approved.
    assert_eq!(entries.len(), 1, "{answer}");
    let entry = &entries[0];
    assert_eq!(entry["doc"]["key"], "note:N-1");
    assert_eq!(entry["names_nothing"], json!([]));
    let command = entry["command"].as_str().expect("a command");
    assert!(
        command.contains("related") && command.contains("N-1") && command.contains("--all"),
        "{command}"
    );
    let met = entry["unmet"].as_array().unwrap();
    assert_eq!(met.len(), 1);
    // The candidate is the one `related` gives.
    assert_eq!(met[0]["doc"]["key"], "note:N-2");
    assert_eq!(met[0]["standing"], "fresh");
    assert_eq!(met[0]["words"]["shared"], json!(["alpha", "beta", "gamma"]));
    assert_eq!(
        met[0]["detail"],
        "note:N-1 has not met note:N-2: link to it from note:N-1 under `related` (informs), or under `base` (depends), or under `supersedes` and then deprecate note:N-2 with note:N-1 as its successor; or edit note:N-2, approve it again and then link to it from note:N-1 or name it under `unrelated` in note:N-1; or name it under `unrelated` in note:N-1; or deprecate note:N-2"
    );
    // At `warn` (the default) it fails nothing, and a line says it.
    assert_eq!(answer["clean"], true);
    assert_eq!(answer["faults"], json!([]));
    assert_eq!(
        not_met_lines(&out),
        [
            "warning: note:N-1 has not met 1 related approved document: note:N-2 (see `unmet` in the answer)"
        ]
    );
    // What `related` says of N-2 is the same.
    let related = json(&project.run(&["related", "N-1", "--all"]));
    assert_eq!(related["related"][0]["doc"]["key"], "note:N-2");
}

#[test]
fn declared_at_error_it_fails_check_and_the_gate() {
    let project = project("unmet-error", &unmet(Some("error")));
    let out = project.run(&["check"]);
    assert_eq!(out.status.code(), Some(1), "{}", json(&out));
    let answer = json(&out);
    assert_eq!(answer["clean"], false);
    let faults = answer["faults"].as_array().unwrap();
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert_eq!(faults[0]["kind"], "unmet");
    assert_eq!(faults[0]["doc"]["key"], "note:N-1");
    assert_eq!(
        faults[0]["detail"],
        "note:N-1 has not met 1 related approved document: note:N-2 (see `unmet` in the answer)"
    );
    // The entry is the one the project gets at `warn`, with the ways out.
    assert_eq!(answer["unmet"][0]["unmet"][0]["doc"]["key"], "note:N-2");
    // It fails, and the answer is shown: no line on stderr says it.
    assert_eq!(not_met_lines(&out), Vec::<String>::new());

    let gate = json(&project.run(&["gate"]));
    assert_eq!(gate["parts"]["check"]["verdict"], "fails", "{gate}");
    assert_eq!(
        gate["parts"]["check"]["answer"]["faults"][0]["kind"], "unmet",
        "{gate}"
    );
}

#[test]
fn at_warn_and_with_nothing_declared_it_fails_nothing() {
    for (name, check) in [
        ("unmet-warn", unmet(Some("warn"))),
        ("unmet-none", String::new()),
    ] {
        let project = project(name, &check);
        let out = project.run(&["check"]);
        assert_eq!(out.status.code(), Some(0), "{name}: {}", json(&out));
        let answer = json(&out);
        assert_eq!(answer["clean"], true, "{name}");
        assert_eq!(answer["faults"], json!([]), "{name}");
        let gate = json(&project.run(&["gate"]));
        assert_eq!(
            gate["parts"]["check"]["verdict"], "passes",
            "{name}: {gate}"
        );
        if check.is_empty() {
            // Nothing is computed: no key, no line.
            assert!(answer.get("unmet").is_none(), "{answer}");
            assert_eq!(not_met_lines(&out), Vec::<String>::new());
        } else {
            assert_eq!(not_met_lines(&out).len(), 1, "{name}");
        }
    }
}

#[test]
fn declaring_unmet_changes_nothing_of_the_answer_of_check_but_the_key_unmet() {
    let plain = project("unmet-field-only", "");
    let with = project("unmet-declared", &unmet(None));
    let plain = json(&plain.run(&["check"]));
    let with = json(&with.run(&["check"]));
    assert!(plain.get("unmet").is_none(), "{plain}");
    let mut kept = with.clone();
    kept.as_object_mut().unwrap().remove("unmet");
    assert_eq!(kept, plain);
}

#[test]
fn a_link_of_any_meaning_or_a_name_in_the_field_meets_the_document() {
    let project = project("unmet-met", &unmet(Some("error")));
    for entries in [
        "related: [\"N-2\"]\n",
        "base: [\"N-2\"]\n",
        "supersedes: [\"N-2\"]\n",
        "unrelated: [\"N-2\"]\n",
        "unrelated: [\"note:N-2\"]\n",
        "unrelated: [\"01a1c4f0-0000-7000-8000-000000000002\"]\n",
    ] {
        write_documents(&project, entries);
        let out = project.run(&["check"]);
        assert_eq!(out.status.code(), Some(0), "{entries}: {}", json(&out));
        let answer = json(&out);
        assert_eq!(answer["unmet"], json!([]), "{entries}");
        assert_eq!(answer["faults"], json!([]), "{entries}");
    }
    // N-2 writing a link to N-1 meets nothing.
    project.write(
        "notes/N-1.md",
        doc("N", 0, 1, "Draft", "", "alpha beta gamma"),
    );
    project.write(
        "notes/N-2.md",
        doc(
            "N",
            0,
            2,
            "Settled",
            "related: [\"N-1\"]\n",
            "alpha beta gamma",
        ),
    );
    let answer = json(&project.run(&["check"]));
    // N-2 was edited after its approval, so it is stale, which is still an approval.
    assert_eq!(answer["unmet"][0]["unmet"][0]["doc"]["key"], "note:N-2");
}

#[test]
fn an_item_that_names_no_document_is_told_with_its_reason_and_fails_nothing() {
    let project = project("unmet-names-nothing", &unmet(Some("error")));
    write_documents(&project, "unrelated: [\"N-2\", \"N-99\", \"N-1\"]\n");
    let out = project.run(&["check"]);
    assert_eq!(out.status.code(), Some(0), "{}", json(&out));
    let answer = json(&out);
    assert_eq!(answer["clean"], true);
    let entry = &answer["unmet"][0];
    assert_eq!(entry["unmet"], json!([]));
    let misses = entry["names_nothing"].as_array().unwrap();
    assert_eq!(misses.len(), 2, "{misses:?}");
    assert_eq!(misses[0]["written"], "N-99");
    assert_eq!(misses[0]["why"], "no_document");
    assert_eq!(misses[1]["written"], "N-1");
    assert_eq!(misses[1]["why"], "itself");
    assert_eq!(
        names_nothing_lines(&out),
        [
            "warning: note:N-1 names `N-99` under `unrelated`, which names no document: no document has it",
            "warning: note:N-1 names `N-1` under `unrelated`, which names no document: it is the document itself",
        ]
    );
}

/// How many files the ledger holds.
fn records(project: &Project) -> usize {
    fs::read_dir(project.0.join(".whyshelf/ledger"))
        .map(|dir| dir.count())
        .unwrap_or(0)
}

/// The keys of the documents of `judged` in an answer of an approval.
fn judged_keys(answer: &Value) -> Vec<String> {
    answer["judged"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["doc"]["key"].as_str().unwrap().to_owned())
        .collect()
}

/// The entry of `left_out` of this document.
fn left_out_of<'a>(answer: &'a Value, key: &str) -> &'a Value {
    answer["left_out"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["doc"]["key"] == key)
        .unwrap_or_else(|| panic!("{key} is not left out: {answer}"))
}

#[test]
fn at_warn_approving_a_pending_document_tells_the_list_and_approves_it() {
    let project = project("unmet-approve-warn", &unmet(Some("warn")));
    let out = project.run(&["judge", "approve", "N-1"]);
    assert_eq!(out.status.code(), Some(0), "{}", json(&out));
    let answer = json(&out);
    assert_eq!(judged_keys(&answer), ["note:N-1"]);
    let told = &answer["judged"][0]["unmet"];
    assert_eq!(told["doc"]["key"], "note:N-1");
    assert_eq!(told["unmet"].as_array().unwrap().len(), 1, "{answer}");
    assert_eq!(told["unmet"][0]["doc"]["key"], "note:N-2");
    assert_eq!(
        not_met_lines(&out),
        [
            "warning: note:N-1 has not met 1 related approved document: note:N-2 (see `unmet` in the answer)"
        ]
    );
    // It is approved, so `check` no longer asks about it.
    let check = json(&project.run(&["check"]));
    assert_eq!(check["unmet"], json!([]), "{check}");
}

#[test]
fn at_error_approving_a_pending_document_that_has_not_met_one_is_refused_and_writes_nothing() {
    let project = project("unmet-approve-error", &unmet(Some("error")));
    let before = records(&project);
    let out = project.run(&["judge", "approve", "N-1"]);
    assert_eq!(out.status.code(), Some(1), "{}", json(&out));
    let answer = json(&out);
    assert_eq!(answer["error"], "refused");
    assert_eq!(answer["unmet"]["doc"]["key"], "note:N-1");
    assert_eq!(answer["unmet"]["unmet"][0]["doc"]["key"], "note:N-2");
    let problems = answer["problems"].as_array().unwrap();
    assert_eq!(problems.len(), 1, "{answer}");
    assert_eq!(problems[0], answer["unmet"]["unmet"][0]["detail"]);
    assert_eq!(records(&project), before);
    // The document is still pending: `check` still asks about it.
    let check = json(&project.run(&["check"]));
    assert_eq!(check["unmet"][0]["doc"]["key"], "note:N-1", "{check}");
}

#[test]
fn at_error_a_pending_document_that_names_links_to_or_replaces_the_approved_one_is_approved() {
    for (n, entries) in [
        "unrelated: [\"N-2\"]\n",
        "related: [\"N-2\"]\n",
        "supersedes: [\"N-2\"]\n",
    ]
    .into_iter()
    .enumerate()
    {
        let project = project(&format!("unmet-approve-met-{n}"), &unmet(Some("error")));
        write_documents(&project, entries);
        let out = project.run(&["judge", "approve", "N-1"]);
        assert_eq!(out.status.code(), Some(0), "{entries}: {}", json(&out));
        let answer = json(&out);
        assert_eq!(judged_keys(&answer), ["note:N-1"], "{entries}");
        // Nothing is not met: nothing is told.
        assert!(
            answer["judged"][0].get("unmet").is_none(),
            "{entries}: {answer}"
        );
        assert_eq!(not_met_lines(&out), Vec::<String>::new(), "{entries}");
    }
}

#[test]
fn with_nothing_declared_approving_a_pending_document_tells_nothing() {
    let project = project("unmet-approve-undeclared", "");
    let out = project.run(&["judge", "approve", "N-1"]);
    assert_eq!(out.status.code(), Some(0), "{}", json(&out));
    let answer = json(&out);
    assert_eq!(judged_keys(&answer), ["note:N-1"]);
    assert!(answer["judged"][0].get("unmet").is_none(), "{answer}");
    assert_eq!(not_met_lines(&out), Vec::<String>::new());
}

#[test]
fn at_error_a_run_of_pending_leaves_the_document_out_and_holds_back_what_stands_on_it() {
    let project = project("unmet-pending-error", &unmet(Some("error")));
    // N-4 stands on N-1 and is about something else.
    project.write(
        "notes/N-4.md",
        doc("N", 0, 4, "Fourth", "base: [\"N-1\"]\n", "theta iota"),
    );
    let out = project.run(&["judge", "approve", "--pending", "--reason", "r"]);
    assert_eq!(out.status.code(), Some(0), "{}", json(&out));
    let answer = json(&out);
    // N-3 has nothing not met and is approved; N-1 and N-4 are not.
    assert_eq!(judged_keys(&answer), ["note:N-3"], "{answer}");
    let unmet = left_out_of(&answer, "note:N-1");
    assert_eq!(unmet["reason"], "unmet");
    assert_eq!(unmet["rule"], "pending");
    assert_eq!(unmet["unmet"]["doc"]["key"], "note:N-1");
    assert_eq!(unmet["unmet"]["unmet"][0]["doc"]["key"], "note:N-2");
    let held = left_out_of(&answer, "note:N-4");
    assert_eq!(held["reason"], "stands_on");
    assert_eq!(held["upstream"]["key"], "note:N-1");
    assert_eq!(held["upstream_is"], "left_out");
    assert_eq!(
        answer["summary"]["left_out"],
        json!({ "stands_on": 1, "unmet": 1 })
    );
    assert!(
        stderr_lines(&out)
            .iter()
            .any(|line| line.starts_with("warning: note:N-1 was not approved: ")),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn in_a_run_of_pending_the_second_of_two_related_documents_sees_the_first_as_one_not_met() {
    // At `warn` both are approved and the later one tells the first.
    let project = declared("unmet-pending-pair-warn", &unmet(Some("warn")));
    let out = project.run(&["judge", "approve", "--pending", "--reason", "r"]);
    assert_eq!(out.status.code(), Some(0), "{}", json(&out));
    let answer = json(&out);
    assert_eq!(answer["left_out"], json!([]), "{answer}");
    let judged = answer["judged"].as_array().unwrap();
    assert_eq!(judged.len(), 3, "{answer}");
    let told: Vec<&Value> = judged
        .iter()
        .filter(|entry| entry.get("unmet").is_some())
        .collect();
    assert_eq!(told.len(), 1, "{answer}");
    let first = judged_keys(&answer)
        .into_iter()
        .find(|key| *key != told[0]["doc"]["key"] && key != "note:N-3")
        .expect("the one approved first");
    assert_eq!(told[0]["unmet"]["unmet"][0]["doc"]["key"], first.as_str());
    assert_eq!(not_met_lines(&out).len(), 1);

    // At `error` the later one is left out.
    let project = declared("unmet-pending-pair-error", &unmet(Some("error")));
    let out = project.run(&["judge", "approve", "--pending", "--reason", "r"]);
    assert_eq!(out.status.code(), Some(0), "{}", json(&out));
    let answer = json(&out);
    let keys = judged_keys(&answer);
    assert_eq!(keys.len(), 2, "{answer}");
    assert!(keys.contains(&"note:N-3".to_owned()), "{answer}");
    let left = answer["left_out"].as_array().unwrap();
    assert_eq!(left.len(), 1, "{answer}");
    assert_eq!(left[0]["reason"], "unmet");
    let first = keys.iter().find(|key| *key != "note:N-3").unwrap();
    assert_eq!(left[0]["unmet"]["unmet"][0]["doc"]["key"], first.as_str());
}

#[test]
fn in_a_named_run_the_second_of_two_related_documents_sees_the_first_as_one_not_met() {
    // At `warn` both are approved, in the order named, and N-1 tells N-2.
    let project = declared("unmet-named-pair-warn", &unmet(Some("warn")));
    let out = project.run(&["judge", "approve", "N-2", "N-1", "--reason", "r"]);
    assert_eq!(out.status.code(), Some(0), "{}", json(&out));
    let answer = json(&out);
    assert_eq!(judged_keys(&answer), ["note:N-2", "note:N-1"], "{answer}");
    assert!(answer["judged"][0].get("unmet").is_none(), "{answer}");
    assert_eq!(
        answer["judged"][1]["unmet"]["unmet"][0]["doc"]["key"], "note:N-2",
        "{answer}"
    );
    assert_eq!(not_met_lines(&out).len(), 1);

    // At `error` the run is refused at N-1 and writes nothing, N-2 included.
    let project = declared("unmet-named-pair-error", &unmet(Some("error")));
    let before = records(&project);
    let out = project.run(&["judge", "approve", "N-2", "N-1", "--reason", "r"]);
    assert_eq!(out.status.code(), Some(1), "{}", json(&out));
    let answer = json(&out);
    assert_eq!(answer["error"], "refused");
    assert_eq!(answer["unmet"]["doc"]["key"], "note:N-1");
    assert_eq!(answer["unmet"]["unmet"][0]["doc"]["key"], "note:N-2");
    assert_eq!(records(&project), before);
}

#[test]
fn at_error_a_denied_document_never_approved_is_refused_until_it_meets_the_approved_one() {
    let project = project("unmet-denied-error", &unmet(Some("error")));
    let denied = project.run(&["judge", "deny", "N-1", "--reason", "not yet"]);
    assert_eq!(denied.status.code(), Some(0), "{}", json(&denied));
    // `check` looks only at pending documents: it lists nothing for N-1 and passes.
    let check = project.run(&["check"]);
    assert_eq!(check.status.code(), Some(0), "{}", json(&check));
    assert_eq!(json(&check)["unmet"], json!([]));

    let before = records(&project);
    let out = project.run(&["judge", "approve", "N-1"]);
    assert_eq!(out.status.code(), Some(1), "{}", json(&out));
    let answer = json(&out);
    assert_eq!(answer["error"], "refused");
    assert_eq!(answer["unmet"]["doc"]["key"], "note:N-1");
    assert_eq!(answer["unmet"]["unmet"][0]["doc"]["key"], "note:N-2");
    let problems = answer["problems"].as_array().unwrap();
    assert_eq!(problems.len(), 1, "{answer}");
    assert_eq!(problems[0], answer["unmet"]["unmet"][0]["detail"]);
    assert_eq!(records(&project), before);

    // Once N-1 names N-2 in the field, it is approved.
    write_documents(&project, "unrelated: [\"N-2\"]\n");
    let out = project.run(&["judge", "approve", "N-1"]);
    assert_eq!(out.status.code(), Some(0), "{}", json(&out));
    let answer = json(&out);
    assert_eq!(judged_keys(&answer), ["note:N-1"]);
    assert!(answer["judged"][0].get("unmet").is_none(), "{answer}");
}

#[test]
fn approving_a_document_approved_before_and_then_denied_asks_nothing() {
    // N-1 is approved and denied while nothing is declared; then the list counts at
    // `error`.
    let project = project("unmet-approved-denied", "");
    for args in [
        &["judge", "approve", "N-1"][..],
        &["judge", "deny", "N-1", "--reason", "on second thought"][..],
    ] {
        let out = project.run(args);
        assert_eq!(out.status.code(), Some(0), "{args:?}: {}", json(&out));
    }
    project.write(".whyshelf/books.toml", books(&unmet(Some("error"))));
    let out = project.run(&["judge", "approve", "N-1"]);
    assert_eq!(out.status.code(), Some(0), "{}", json(&out));
    let answer = json(&out);
    assert_eq!(judged_keys(&answer), ["note:N-1"]);
    assert!(answer["judged"][0].get("unmet").is_none(), "{answer}");
    assert_eq!(not_met_lines(&out), Vec::<String>::new());
}

#[test]
fn a_declaration_that_is_not_sound_is_a_problem_of_the_declaration() {
    let sound = |check: &str| json(&declared("unmet-unsound", check).run(&["check"]));
    let problems = |answer: &Value| answer["schema_problems"].clone();
    assert_eq!(
        problems(&sound(
            "[check]\nunmet = { candidates = 0, field = \"unrelated\" }\n"
        )),
        json!([
            "`[check]`: `unmet` looks at 0 candidates, and it takes a whole number of 1 or more"
        ])
    );
    assert_eq!(
        problems(&sound(
            "[check]\nunmet = { candidates = 3, field = \"nothing\" }\n"
        )),
        json!(["`[check]`: `unmet` names the field `nothing`, which no book declares"])
    );
    assert_eq!(
        problems(&sound(
            "[check]\nunmet = { candidates = 3, field = \"title\" }\n"
        )),
        json!([
            "`[check]`: `unmet` names the field `title`, which book `note` declares as something other than an optional `list`"
        ])
    );
}
