//! The reading commands, on the binary and a small project of files: they create and
//! change no file, before an approval and after one. They are the commands the help
//! lists, each run as the table of the runs says, and the table holds only commands of
//! the help, once each, with a command run in every group.

mod common;

use common::{Project, RUNS, arguments_refused, help_groups, reads, runs_of, stderr_lines};

#[test]
fn reading_commands_create_and_change_no_file() {
    let project = Project::new("reads");
    let runs = reads(&project);
    // Before any approval: no ledger directory exists, and none may be made.
    let before = project.files();
    for run in &runs {
        let args: Vec<&str> = run.iter().map(String::as_str).collect();
        let output = project.run(&args);
        assert!(
            !arguments_refused(&output),
            "{args:?}: {:?}",
            stderr_lines(&output)
        );
    }
    assert_eq!(project.files(), before, "before an approval");
    assert!(!project.0.join(".whyshelf/ledger").exists());

    assert_eq!(
        project.run(&["judge", "approve", "N-1"]).status.code(),
        Some(0)
    );
    let before = project.files();
    for run in &runs {
        let args: Vec<&str> = run.iter().map(String::as_str).collect();
        let output = project.run(&args);
        assert!(
            !arguments_refused(&output),
            "{args:?}: {:?}",
            stderr_lines(&output)
        );
    }
    assert_eq!(project.files(), before, "after an approval");
}

#[test]
fn the_table_of_the_runs_names_commands_of_the_help_once_and_runs_every_group() {
    let project = Project::new("runs");
    let groups = help_groups(&project, &["--help"]);
    assert!(!groups.is_empty(), "the help lists no group");
    let listed: Vec<&str> = groups
        .iter()
        .flat_map(|group| &group.commands)
        .map(String::as_str)
        .collect();
    for row in RUNS {
        assert!(
            listed.contains(&row.command),
            "{} is no command of the help: {listed:?}",
            row.command
        );
        let rows = RUNS
            .iter()
            .filter(|other| other.command == row.command)
            .count();
        assert_eq!(rows, 1, "{} has {rows} rows", row.command);
    }
    for group in &groups {
        let how: Vec<String> = group
            .commands
            .iter()
            .map(|command| {
                let run = RUNS
                    .iter()
                    .find(|row| row.command == command.as_str())
                    .map(|row| &row.run);
                format!("{command}: {run:?}")
            })
            .collect();
        assert!(
            group
                .commands
                .iter()
                .any(|command| !runs_of(command).is_empty()),
            "the group {} runs no command: {how:?}",
            group.heading
        );
    }
}
