//! The answers of the command line, on the binary and a small project of files:
//! every answer is JSON with its version, a wrong argument included; and `check`
//! exits 1 when it finds something wrong.

mod common;

use std::fs;
use std::process::Command;

use common::{Project, arguments_refused, json, reads, stderr_lines};

#[test]
fn every_answer_is_json_with_its_version() {
    let project = Project::new("json");
    assert_eq!(
        project.run(&["judge", "approve", "N-1"]).status.code(),
        Some(0)
    );
    for run in reads(&project) {
        let args: Vec<&str> = run.iter().map(String::as_str).collect();
        let output = project.run(&args);
        assert!(
            !arguments_refused(&output),
            "{args:?}: {:?}",
            stderr_lines(&output)
        );
        assert_eq!(json(&output)["version"], 2, "{args:?}");
    }
}

#[test]
fn a_wrong_argument_is_the_error_json_of_a_request() {
    let project = Project::new("args");
    for args in [&["bogus"][..], &["get"], &["stale", "--nope"], &[]] {
        let output = project.run(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        let answer = json(&output);
        assert_eq!(answer["error"], "request", "{args:?}");
        assert_eq!(answer["version"], 2, "{args:?}");
        assert!(
            !answer["messages"][0].as_str().unwrap().is_empty(),
            "{args:?}"
        );
        assert!(
            !output.stderr.is_empty(),
            "the text goes to stderr: {args:?}"
        );
    }
    for args in [&["--help"][..], &["-h"], &["--version"], &["-V"]] {
        let output = project.run(args);
        assert_eq!(output.status.code(), Some(0), "{args:?}");
        assert!(!output.stdout.is_empty(), "text on stdout: {args:?}");
        assert!(output.stderr.is_empty(), "nothing on stderr: {args:?}");
        assert!(serde_json::from_slice::<serde_json::Value>(&output.stdout).is_err());
    }
    // There is no `help` command: it is a command that does not exist.
    let output = project.run(&["help"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(json(&output)["error"], "request");
    // A value missing for `--root` names it, and no hint is left in the message.
    let output = Command::new(env!("CARGO_BIN_EXE_whyshelf"))
        .arg("--root")
        .output()
        .unwrap();
    let message = json(&output)["messages"][0].as_str().unwrap().to_owned();
    assert!(message.contains("--root"), "{message}");
    assert!(!message.contains("For more information"), "{message}");
}

#[test]
fn no_argument_at_all_is_the_error_json_of_a_request() {
    let project = Project::new("bare");
    let output = Command::new(env!("CARGO_BIN_EXE_whyshelf"))
        .current_dir(&project.0)
        .output()
        .expect("the binary runs");
    assert_eq!(output.status.code(), Some(2));
    let answer = json(&output);
    assert_eq!(answer["error"], "request");
    assert_eq!(answer["messages"][0], "a command is needed (see --help)");
    assert!(!output.stderr.is_empty(), "the help goes to stderr");
}

#[test]
fn check_exits_1_when_it_finds_something_wrong() {
    let project = Project::new("check");
    assert_eq!(project.run(&["check"]).status.code(), Some(0));
    fs::write(
        project.0.join("notes/N-2.md"),
        "---\nkey: \"N-2\"\n---\nno id\n",
    )
    .unwrap();
    let output = project.run(&["check"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(json(&output)["clean"], false);
}

/// The one record of the ledger, its file and its JSON.
fn only_record(project: &Project) -> (std::path::PathBuf, serde_json::Value) {
    let files: Vec<_> = fs::read_dir(project.0.join(".whyshelf/ledger"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(files.len(), 1, "{files:?}");
    let file = files[0].clone();
    let record = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    (file, record)
}

fn record_count(project: &Project) -> usize {
    fs::read_dir(project.0.join(".whyshelf/ledger"))
        .map(|dir| dir.count())
        .unwrap_or(0)
}

/// The project with N-1 approved, and its record written again with `key` set to
/// `value`, as a newer whyshelf could write it.
fn approved_then_rewritten(name: &str, key: &str, value: serde_json::Value) -> Project {
    let project = Project::new(name);
    assert_eq!(
        project.run(&["judge", "approve", "N-1"]).status.code(),
        Some(0)
    );
    let (file, mut record) = only_record(&project);
    record[key] = value;
    fs::write(&file, serde_json::to_vec(&record).unwrap()).unwrap();
    project
}

#[test]
fn a_pin_of_a_newer_interpretation_is_refused_by_check_stale_and_judge_with_exit_2() {
    let project = approved_then_rewritten("newer-interpretation", "interpretation", 99.into());
    for args in [
        &["check"][..],
        &["stale"],
        &["judge", "approve", "N-1", "--again"],
    ] {
        let output = project.run(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        let answer = json(&output);
        assert_eq!(answer["error"], "request", "{args:?}");
        let message = answer["messages"][0].as_str().unwrap();
        assert!(message.contains("install a newer whyshelf"), "{message}");
        assert!(message.contains("99"), "{message}");
    }
    assert_eq!(record_count(&project), 1, "nothing written");
}

#[test]
fn a_record_of_a_newer_form_stops_judge_with_exit_2_and_stale_still_answers() {
    let project = approved_then_rewritten("newer-form", "mood", "calm".into());
    let stale = project.run(&["stale"]);
    assert_eq!(stale.status.code(), Some(0));
    let check = json(&project.run(&["check"]));
    let why = check["health"]["unreadable_records"][0]["why"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(why.contains("newer form"), "{why}");

    let output = project.run(&["judge", "approve", "N-1"]);
    assert_eq!(output.status.code(), Some(2));
    let answer = json(&output);
    assert_eq!(answer["error"], "request");
    let message = answer["messages"][0].as_str().unwrap();
    assert!(message.contains("install a newer whyshelf"), "{message}");
    assert_eq!(answer["problems"].as_array().unwrap().len(), 1);
    assert_eq!(record_count(&project), 1, "nothing written");
}

#[test]
fn an_approval_of_the_first_interpretation_writes_no_interpretation_key() {
    let project = Project::new("first-interpretation");
    assert_eq!(
        project.run(&["judge", "approve", "N-1"]).status.code(),
        Some(0)
    );
    let (_, record) = only_record(&project);
    assert!(record.get("interpretation").is_none(), "{record}");
    for list in ["frame", "artifacts"] {
        for pin in record[list].as_array().into_iter().flatten() {
            assert!(pin.get("interpretation").is_none(), "{pin}");
        }
    }
}

#[test]
fn judge_reinterpret_with_nothing_to_raise_writes_nothing() {
    let project = Project::new("reinterpret-nothing");
    assert_eq!(
        project.run(&["judge", "approve", "N-1"]).status.code(),
        Some(0)
    );
    for args in [
        &["judge", "reinterpret"][..],
        &["judge", "reinterpret", "N-1"],
    ] {
        let output = project.run(args);
        assert_eq!(output.status.code(), Some(0), "{args:?}");
        assert_eq!(
            json(&output)["reinterpreted"],
            serde_json::json!([]),
            "{args:?}"
        );
    }
    assert_eq!(record_count(&project), 1, "nothing written");
}

#[test]
fn check_exits_3_when_its_answer_cannot_be_written() {
    let run = |project: &Project, stdout: std::process::Stdio| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_whyshelf"));
        common::apart_from_git(&mut command, &project.0)
            .arg("--root")
            .arg(&project.0)
            .arg("check")
            .env("WHYSHELF_ACTOR", "tester")
            .env_remove("WHYSHELF_RAN_BY")
            .stdout(stdout)
            .output()
            .expect("the binary runs")
    };
    let clean = Project::new("check-unwritten-clean");
    let wrong = Project::new("check-unwritten-wrong");
    fs::write(
        wrong.0.join("notes/N-2.md"),
        "---\nkey: \"N-2\"\n---\nno id\n",
    )
    .unwrap();
    // The same runs with an answer that can be written: without them, a run that
    // stopped before `check` ran would end in the same exit 3 and the same line.
    let output = run(&clean, std::process::Stdio::piped());
    assert_eq!(output.status.code(), Some(0));
    let output = run(&wrong, std::process::Stdio::piped());
    assert_eq!(output.status.code(), Some(1));
    for project in [&clean, &wrong] {
        // A pipe whose reader is gone: every write to it fails.
        let (reader, writer) = std::io::pipe().unwrap();
        drop(reader);
        let output = run(project, std::process::Stdio::from(writer));
        let lines = stderr_lines(&output);
        assert_eq!(output.status.code(), Some(3), "{lines:?}");
        assert!(
            lines
                .iter()
                .any(|line| line.starts_with("error: cannot write the answer:")),
            "{lines:?}"
        );
    }
}
