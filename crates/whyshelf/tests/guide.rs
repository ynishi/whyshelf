//! The guide and the help, on the binary: `guide` answers a topic as text in its
//! JSON, with the commands it gives, the help lists the commands in their groups, and
//! a value a parser of the command line refuses is the error JSON of a request.

mod common;

use std::fs;
use std::process::{Command, Output};

use common::{Project, apart_from_git, json};

#[test]
fn the_guide_answers_each_topic_as_text_in_its_json() {
    let project = Project::new("guide");
    let output = project.run(&["guide"]);
    assert_eq!(output.status.code(), Some(0));
    let answer = json(&output);
    assert_eq!(answer["version"], 1);
    assert_eq!(answer["topic"], "start");
    let topics: Vec<String> = answer["topics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_owned())
        .collect();
    assert!(topics.contains(&"after-change".to_owned()), "{topics:?}");
    for topic in &topics {
        let output = project.run(&["guide", topic]);
        assert_eq!(output.status.code(), Some(0), "{topic}");
        let answer = json(&output);
        assert_eq!(answer["topic"], topic.as_str());
        assert!(!answer["text"].as_str().unwrap().is_empty(), "{topic}");
        // Each command carries the `--root` the run had.
        for command in answer["commands"].as_array().unwrap() {
            let command = command.as_str().unwrap();
            assert!(command.starts_with("whyshelf --root="), "{command}");
        }
    }
    // A topic that is none is a wrong argument.
    let output = project.run(&["guide", "nosuch"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(json(&output)["error"], "request");
}

/// The binary run in the project with no `--root`, so the commands of the guide
/// carry none and read as they are typed there.
fn without_root(project: &Project, args: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_whyshelf"));
    apart_from_git(&mut command, &project.0)
        .current_dir(&project.0)
        .args(args)
        .output()
        .expect("the binary runs")
}

#[test]
fn the_topic_commits_says_what_the_map_protects_and_names_no_word_of_a_reason() {
    let project = Project::new("guide-commits");
    let output = without_root(&project, &["guide", "commits"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let answer = json(&output);
    assert_eq!(answer["topic"], "commits");
    let text = answer["text"].as_str().unwrap();
    for phrase in [
        "the review of a code owner",
        ".whyshelf/commits.toml is committed, and version control does not leave it",
        "no symbolic links",
        "The gate on a pull request is",
        "whyshelf gate --since '<rev>'",
        "the verdict on who committed is in its ledger part",
        "whyshelf schema lists the words",
        "A keeper first lands a change that adds the",
        "Rebase the pull request onto the main branch",
        "lands by squashing",
        "fetch-depth: 0",
    ] {
        assert!(text.contains(phrase), "{phrase}: {text}");
    }
    // The words of the reasons are the answer's, listed by `schema`; the guide says
    // what happened in sentences.
    for word in [
        "unknown_author",
        "not_a_keeper",
        "no_commit",
        "history_cut_short",
    ] {
        assert!(!text.contains(word), "{word}: {text}");
    }
    // The start lists the topic.
    let start = json(&without_root(&project, &["guide"]));
    assert!(
        start["text"].as_str().unwrap().contains("guide commits"),
        "{start}"
    );
    // The command `gate` is no topic.
    let gate = project.run(&["guide", "gate"]);
    assert_eq!(gate.status.code(), Some(2));
    assert_eq!(json(&gate)["error"], "request");
}

#[test]
fn the_help_lists_the_commands_in_their_groups_on_one_screen() {
    let project = Project::new("help");
    let output = project.run(&["--help"]);
    assert_eq!(output.status.code(), Some(0));
    let help = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<&str> = help.lines().collect();
    assert!(lines.len() <= 50, "{help}");
    assert!(
        lines.iter().all(|line| line.chars().count() <= 100),
        "{help}"
    );
    for heading in ["Start:", "Read:", "After a change:", "Judge:", "Repair:"] {
        assert!(lines.contains(&heading), "{heading}: {help}");
    }
    assert!(help.contains("whyshelf guide | jq -r .text"), "{help}");
}

#[test]
fn a_value_its_parser_refuses_is_the_error_json_of_a_request_with_its_text_on_stderr() {
    let project = Project::new("values");
    // Refused by the parser of the argument: a link of a book with no `.`, and a
    // template that is none.
    for args in [
        &[
            "judge", "exempt", "N-1", "--from", "nobook", "--reason", "x",
        ][..],
        &["cover", "--link", "nobook"],
        &["init", "--template", "nosuch"],
    ] {
        let output = project.run(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        let answer = json(&output);
        assert_eq!(answer["error"], "request", "{args:?}");
        assert_eq!(answer["version"], 1, "{args:?}");
        let message = answer["messages"][0].as_str().unwrap();
        assert!(!message.is_empty(), "{args:?}");
        // The text the command formatted: the refused value, and the hint to the
        // help that only a formatted error carries (a refused value has no usage).
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("invalid value"), "{args:?}: {stderr}");
        assert!(stderr.contains("try '--help'"), "{args:?}: {stderr}");
    }
    // Read by the command, not by the parser: the same answer, from the command.
    let output = project.run(&["stats", "--since", "not-a-time"]);
    assert_eq!(output.status.code(), Some(2));
    let answer = json(&output);
    assert_eq!(answer["error"], "request");
    assert!(
        answer["messages"][0]
            .as_str()
            .unwrap()
            .contains("--since `not-a-time`"),
        "{answer}"
    );
}

#[test]
fn stale_gives_each_command_with_what_it_does_and_the_guide() {
    let project = Project::new("steps");
    assert_eq!(
        project.run(&["judge", "approve", "N-1"]).status.code(),
        Some(0)
    );
    fs::write(
        project.0.join("notes/N-1.md"),
        common::NOTE.replace("The body.", "Another body."),
    )
    .unwrap();
    let answer = json(&project.run(&["stale"]));
    let origin = &answer["origins"][0];
    let next: Vec<&str> = origin["next"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_str().unwrap())
        .collect();
    let steps: Vec<&str> = origin["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["command"].as_str().unwrap())
        .collect();
    assert!(!next.is_empty(), "{answer}");
    assert_eq!(next, steps);
    // The last is `--stale`, which acts on every stale approval and drops an expiry.
    let last = origin["steps"].as_array().unwrap().last().unwrap();
    assert_eq!(last["effect"]["scope"], "every_stale", "{answer}");
    assert_eq!(last["effect"]["expiry"], "dropped", "{answer}");
    let guide = answer["guide"].as_array().unwrap();
    assert_eq!(guide.len(), 1);
    assert!(
        guide[0].as_str().unwrap().ends_with(" guide after-change"),
        "{answer}"
    );
}
