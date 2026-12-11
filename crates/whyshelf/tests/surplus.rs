//! `judge withdraw --surplus`, on the binary: `check` gives each exemption it says is
//! not needed, and each repeated one, the commands that withdraw it by its id and
//! the command that withdraws the whole surplus; one run of that command withdraws
//! what `check` said, and the next `check` says neither; a second run finds nothing
//! and writes nothing. The ids of the records and the flag are never taken together.

mod common;

use std::fs;

use common::{BOOKS, NOTE, Project, json};

fn stderr(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn ok(output: &std::process::Output) -> serde_json::Value {
    assert_eq!(output.status.code(), Some(0), "{}", stderr(output));
    json(output)
}

fn notes_books() -> String {
    format!(
        "{BOOKS}[[book.link]]\nname = \"see\"\ntarget = \"note\"\nmeans = \"informs\"\ncover = true\n"
    )
}

/// The notes project with N-1 exempt from `note.see`, and the exemption's id.
fn exempt_project(name: &str) -> (Project, String) {
    let project = Project::with(name, &notes_books(), NOTE);
    let exempted = ok(&project.run(&[
        "judge",
        "exempt",
        "N-1",
        "--from",
        "note.see",
        "--reason",
        "kept on purpose: it is seen by nothing yet",
    ]));
    let id = exempted["exempt"][0]["record"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    (project, id)
}

#[test]
fn check_gives_the_commands_that_withdraw_what_is_not_needed_and_surplus_does_it_in_one_run() {
    let (project, id) = exempt_project("surplus");
    // A merged branch brings a second exemption of N-1 from `note.see`: the same
    // record under another id.
    let ledger = project.0.join(".whyshelf/ledger");
    let text = fs::read_to_string(ledger.join(format!("{id}.json"))).unwrap();
    let last = id.chars().last().unwrap();
    let other = format!(
        "{}{}",
        &id[..id.len() - 1],
        if last == '0' { '1' } else { '0' }
    );
    fs::write(
        ledger.join(format!("{other}.json")),
        text.replace(&id, &other),
    )
    .unwrap();
    let (first, second) = if id < other {
        (id.clone(), other.clone())
    } else {
        (other.clone(), id.clone())
    };
    // N-1 and N-2 see each other: N-1 is reached, and both exemptions are not needed.
    fs::write(
        project.0.join("notes/N-1.md"),
        NOTE.replace("title: \"A note\"\n", "title: \"A note\"\nsee: [\"N-2\"]\n"),
    )
    .unwrap();
    fs::write(
        project.0.join("notes/N-2.md"),
        "---\nid: \"01a1c4f0-0000-7000-8000-000000000002\"\nkey: \"N-2\"\ntitle: \"Another\"\nsee: [\"N-1\"]\n---\nThe body.\n",
    )
    .unwrap();

    let whyshelf = format!("whyshelf --root={}", project.0.display());
    let withdraw_surplus =
        format!("{whyshelf} judge withdraw --surplus --reason '<why they are withdrawn>'");
    let check = ok(&project.run(&["check"]));
    let unneeded = check["exemption_unneeded"].as_array().unwrap();
    let listed: Vec<&str> = unneeded
        .iter()
        .map(|one| one["exemption"].as_str().unwrap())
        .collect();
    assert_eq!(listed, [first.as_str(), second.as_str()]);
    for one in unneeded {
        let exemption = one["exemption"].as_str().unwrap();
        let commands = serde_json::json!([
            format!("{whyshelf} judge withdraw {exemption} --reason '<why it is withdrawn>'"),
            withdraw_surplus,
        ]);
        assert_eq!(one["next"], commands);
        let from_steps: Vec<&serde_json::Value> = one["steps"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| &s["command"])
            .collect();
        assert_eq!(serde_json::json!(from_steps), commands);
        assert_eq!(
            one["steps"][0]["effect"],
            serde_json::json!({
                "scope": "named_records", "writes": "withdrawal", "expiry": "untouched"
            })
        );
        assert_eq!(
            one["steps"][1]["effect"],
            serde_json::json!({
                "scope": "every_surplus_exemption", "writes": "withdrawal", "expiry": "untouched"
            })
        );
    }
    let repeated = &check["exemption_repeated"][0];
    assert_eq!(repeated["exemptions"], serde_json::json!([first, second]));
    assert_eq!(
        repeated["next"],
        serde_json::json!([
            format!("{whyshelf} judge withdraw {first} {second} --reason '<why it is withdrawn>'"),
            withdraw_surplus,
        ])
    );

    // One run withdraws them all, each told with why, and the ids are those `check` said.
    let run = project.run(&[
        "judge",
        "withdraw",
        "--surplus",
        "--reason",
        "nothing of them is to be looked at again",
    ]);
    let done = ok(&run);
    assert_eq!(done["outcome"], "withdrawn");
    let withdrawn = done["withdrawn"].as_array().unwrap();
    let told: Vec<&str> = withdrawn
        .iter()
        .map(|one| one["exemption"].as_str().unwrap())
        .collect();
    assert_eq!(told, listed);
    assert_eq!(withdrawn[0]["why"], "exemption_unneeded");
    assert_eq!(withdrawn[0]["reason"], "reached");
    assert_eq!(withdrawn[0]["subject"]["kind"], "doc");
    assert_eq!(withdrawn[0]["subject"]["doc"]["key"], "note:N-1");
    assert_eq!(withdrawn[0]["book"], "note");
    assert_eq!(withdrawn[0]["link"], "see");
    assert_eq!(withdrawn[1]["why"], "exemption_repeated");
    assert_eq!(withdrawn[1]["kept"], first.as_str());
    assert_eq!(stderr(&run).lines().count(), 2, "{}", stderr(&run));

    // The next `check` says neither.
    let check = ok(&project.run(&["check"]));
    assert_eq!(check["exemption_unneeded"], serde_json::json!([]));
    assert_eq!(check["exemption_repeated"], serde_json::json!([]));
    assert_eq!(check["exempt"], serde_json::json!([]));

    // Run again: nothing is surplus, which is no failure, and nothing is written.
    let before = project.files();
    let again = ok(&project.run(&[
        "judge",
        "withdraw",
        "--surplus",
        "--reason",
        "nothing of them is to be looked at again",
    ]));
    assert_eq!(again["outcome"], "nothing");
    assert_eq!(project.files(), before);
}

#[test]
fn withdraw_takes_the_ids_or_surplus_and_never_both() {
    let (project, id) = exempt_project("surplus-args");
    let id = id.as_str();
    let before = project.files();
    for args in [
        &["judge", "withdraw", id, "--surplus", "--reason", "both"][..],
        &["judge", "withdraw", "--reason", "neither"][..],
        &["judge", "withdraw", "--surplus"][..],
    ] {
        let out = project.run(args);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {}", stderr(&out));
        assert_eq!(project.files(), before);
    }
}
