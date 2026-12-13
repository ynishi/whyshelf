//! Who judges, on the binary and a small project of files (DEC-34): the actor given
//! with `--actor`, else the variable its help names (`ACTOR_VAR`), else Git's
//! `user.name` of the project (a variable that is no UTF-8 text counts as not set, and
//! is told), and
//! never a name read from a file of the project. It is asked before any judgement of
//! a run is decided, so with no name a run that would write nothing fails too.
//!
//! Git and the binary run with the person's own settings shut out (`apart_from_git`
//! of `common`): no system file, a global file of the test's, a home beside the
//! project, and no `GIT_*` variable of the caller, so the tests answer the same on
//! every machine.

mod common;

use std::fs;
use std::process::{Command, Output};

use common::{ACTOR_VAR, Project, apart_from_git, declare, json};

#[test]
fn the_actor_comes_from_the_variable() {
    let project = Project::new("actor");
    let output = project.run(&["judge", "approve", "N-1"]);
    assert_eq!(output.status.code(), Some(0));
    let answer = json(&output);
    assert_eq!(answer["version"], 2);
    assert_eq!(answer["judged"][0]["record"]["actor"], "tester");
}

/// The binary run on the project with `var` declared as who acts when given, else no
/// one (`declare` of `common`).
fn whyshelf(project: &Project, args: &[&str], var: Option<&str>) -> Output {
    declare(&mut project.command(), var, None)
        .args(args)
        .output()
        .expect("the binary runs")
}

#[test]
fn the_actor_given_on_the_command_line_wins_over_the_variable() {
    let project = Project::new("actor-flag");
    project.repository(Some("gina"));
    let output = whyshelf(
        &project,
        &["judge", "approve", "--actor", "ana", "N-1"],
        Some("tester"),
    );
    assert_eq!(output.status.code(), Some(0));
    let answer = json(&output);
    assert_eq!(answer["version"], 2);
    assert_eq!(answer["judged"][0]["record"]["actor"], "ana");
}

#[test]
fn the_variable_wins_over_gits_user_name() {
    let project = Project::new("actor-var");
    project.repository(Some("gina"));
    let output = whyshelf(&project, &["judge", "approve", "N-1"], Some("tester"));
    assert_eq!(output.status.code(), Some(0));
    let answer = json(&output);
    assert_eq!(answer["version"], 2);
    assert_eq!(answer["judged"][0]["record"]["actor"], "tester");
}

#[test]
fn with_no_variable_gits_user_name_of_the_project_is_used() {
    let project = Project::new("actor-git");
    project.repository(Some("gina"));
    let output = whyshelf(&project, &["judge", "approve", "N-1"], None);
    assert_eq!(output.status.code(), Some(0));
    let answer = json(&output);
    assert_eq!(answer["version"], 2);
    assert_eq!(answer["judged"][0]["record"]["actor"], "gina");
}

#[cfg(unix)]
#[test]
fn a_variable_that_is_no_utf8_text_counts_as_not_set_and_is_told() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let project = Project::new("actor-not-text");
    project.repository(Some("gina"));
    // `command` removes the variable first; set after that, these bytes reach the
    // binary. Keep that order.
    let output = project
        .command()
        .env(ACTOR_VAR, OsStr::from_bytes(b"\xff"))
        .args(["judge", "approve", "N-1"])
        .output()
        .expect("the binary runs");
    assert_eq!(output.status.code(), Some(0), "{}", json(&output));
    let answer = json(&output);
    assert_eq!(answer["judged"][0]["record"]["actor"], "gina");
    let stderr = String::from_utf8_lossy(&output.stderr);
    let told: Vec<&str> = stderr
        .lines()
        .filter(|line| line.contains(ACTOR_VAR))
        .collect();
    assert_eq!(
        told,
        [format!(
            "warning: {ACTOR_VAR} is no UTF-8 text, so it counts as not set when a command asks for the name it gives"
        )],
        "{stderr}"
    );
}

#[test]
fn with_no_actor_the_judgement_is_refused_and_no_file_names_one() {
    let project = Project::new("actor-none");
    // A repository with no `user.name`, so Git stops here and looks no further up.
    project.repository(None);
    // Files a committed project could hold, each naming someone.
    fs::write(project.0.join(".env"), format!("{ACTOR_VAR}=mallory\n")).unwrap();
    fs::write(project.0.join(".whyshelf/actor"), "mallory\n").unwrap();
    // Git itself finds no name here: the key is absent (exit 1), not a failure of
    // git (128), so the refusal below is for no name.
    let lookup = apart_from_git(&mut Command::new("git"), &project.0)
        .arg("-C")
        .arg(&project.0)
        .args(["config", "--get", "user.name"])
        .output()
        .expect("git runs");
    assert_eq!(
        lookup.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&lookup.stderr)
    );
    let before = project.files();
    let output = whyshelf(&project, &["judge", "approve", "N-1"], None);
    let answer = json(&output);
    assert_eq!(output.status.code(), Some(3), "{answer}");
    assert_eq!(answer["version"], 2, "{answer}");
    assert_eq!(answer["error"], "failed", "{answer}");
    assert!(
        answer["messages"].to_string().contains(ACTOR_VAR),
        "{answer}"
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stdout.contains("mallory"), "{stdout}");
    assert!(!stderr.contains("mallory"), "{stderr}");
    assert!(!project.0.join(".whyshelf/ledger").exists());
    assert_eq!(project.files(), before, "nothing is written");
}

#[test]
fn with_no_actor_a_run_that_would_only_repeat_is_refused_too() {
    let project = Project::new("actor-none-repeat");
    project.repository(None);
    let first = whyshelf(&project, &["judge", "approve", "N-1"], Some("tester"));
    assert_eq!(first.status.code(), Some(0));
    let before = project.files();
    // The approval would repeat tester's, but who approves is asked first: what an
    // approval is depends on who makes it.
    let output = whyshelf(&project, &["judge", "approve", "N-1"], None);
    let answer = json(&output);
    assert_eq!(output.status.code(), Some(3), "{answer}");
    assert_eq!(answer["error"], "failed", "{answer}");
    assert!(
        answer["messages"].to_string().contains(ACTOR_VAR),
        "{answer}"
    );
    assert_eq!(project.files(), before, "nothing is written");
}

#[test]
fn with_no_actor_a_verb_the_documents_state_would_refuse_fails_on_the_name_first() {
    let project = Project::new("actor-none-refused");
    project.repository(None);
    let revoke = ["judge", "revoke", "N-1", "--reason", "nothing to revoke"];
    // N-1 is pending: with a name, revoking it is refused (exit 2).
    let named = whyshelf(&project, &revoke, Some("tester"));
    assert_eq!(named.status.code(), Some(2), "{}", json(&named));
    let before = project.files();
    // With none, the run asks who decides before it decides anything.
    let output = whyshelf(&project, &revoke, None);
    let answer = json(&output);
    assert_eq!(output.status.code(), Some(3), "{answer}");
    assert!(
        answer["messages"].to_string().contains(ACTOR_VAR),
        "{answer}"
    );
    assert_eq!(project.files(), before, "nothing is written");
}
