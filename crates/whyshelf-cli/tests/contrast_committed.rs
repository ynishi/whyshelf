//! `contrast` on the binary: who committed what a change wrote, against the map of
//! committers of its base (`.whyshelf/commits.toml`), in `committed`; and what `check`
//! says of the map. The base of most tests is a project of one note whose map ana
//! committed: ana is the keeper and writes as `ana`; the agent writes as `coder`, and
//! for `ana` the kind `same` only. Each commit names its author's email itself.

mod common;

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use common::{BOOKS, NOTE, Project, apart_from_git, json};
use serde_json::{Value, json};

const ANA: &str = "ana@example.org";
const AGENT: &str = "agent@example.org";
const BO: &str = "bo@example.org";

const MAP_FILE: &str = ".whyshelf/commits.toml";

/// The map of the tests.
const MAP: &str = r#"keepers = ["ana"]

[[identity]]
id = "ana"
emails = ["ana@example.org"]
names = ["ana"]

[[identity]]
id = "agent"
emails = ["agent@example.org"]
names = ["coder"]
ran_for = { names = ["ana"], kinds = ["same"] }
"#;

/// A declaration that reads as TOML of the form and is no sound declaration (a word of
/// a key it does not have): a problem of the declaration, told as an answer. A text
/// that is no TOML at all is a failure to read it (exit 3), not this.
const UNSOUND_BOOKS: &str = "[[book]]\nname = \"note\"\ndir = \"notes\"\nkey = \"uuid\"\n";

/// The identity of bo, for a map that knows bo.
const BO_IDENTITY: &str = r#"
[[identity]]
id = "bo"
emails = ["bo@example.org"]
names = ["bo"]
"#;

/// The note of the project, as answers name it.
fn the_note() -> Value {
    json!([{ "id": "01a1c4f0-0000-7000-8000-000000000001", "key": "note:N-1" }])
}

fn git_installed() -> bool {
    Command::new("git")
        .arg("--version")
        .output()
        .is_ok_and(|out| out.status.success())
}

/// Git run in the project `dir` as the author `email`, kept apart from the person's
/// settings as the binary is ([`apart_from_git`]).
fn git_as(dir: &Path, email: &str, args: &[&str]) -> Output {
    let user = format!("user.email={email}");
    let mut command = Command::new("git");
    let out = apart_from_git(&mut command, dir)
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=someone", "-c", user.as_str()])
        .args(["-c", "init.defaultBranch=main", "-c", "core.autocrlf=false"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git {args:?}: {out:?}");
    out
}

/// Everything in the project, as one commit by `email`.
fn commit_as(project: &Project, email: &str, message: &str) {
    git_as(&project.0, email, &["add", "-A"]);
    git_as(&project.0, email, &["commit", "-q", "-m", message]);
}

/// The object name of a revision.
fn rev(project: &Project, name: &str) -> String {
    let out = git_as(&project.0, ANA, &["rev-parse", name]);
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

fn write(project: &Project, path: &str, text: &str) {
    let path = project.0.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A repository of the project of one note whose first commit, by ana, holds the map.
fn mapped(name: &str) -> Project {
    let project = Project::new(name);
    git_as(&project.0, ANA, &["init", "-q"]);
    write(&project, MAP_FILE, MAP);
    commit_as(&project, ANA, "the books and the map");
    project
}

/// `judge` of the note with these words, as written (not committed): the record's id.
fn judge(project: &Project, args: &[&str]) -> String {
    let mut all = vec!["judge"];
    all.extend_from_slice(args);
    let output = project.run(&all);
    assert_eq!(output.status.code(), Some(0), "{}", json(&output));
    let answer = json(&output);
    let record = if answer["judged"].is_array() {
        &answer["judged"][0]["record"]
    } else {
        &answer["declared"][0]["record"]
    };
    record["id"].as_str().unwrap_or_default().to_owned()
}

/// `judge approve N-1` as `actor`, with `more`, committed by `email`: the record's id.
fn approved_by(project: &Project, email: &str, actor: &str, more: &[&str]) -> String {
    let mut args = vec!["approve", "N-1", "--actor", actor];
    args.extend_from_slice(more);
    let id = judge(project, &args);
    commit_as(project, email, "a record");
    id
}

/// `contrast` with these flags: its exit, and its answer.
fn contrast(project: &Project, flags: &[&str]) -> (Option<i32>, Value) {
    let mut args = vec!["contrast"];
    args.extend_from_slice(flags);
    let output = project.run(&args);
    (output.status.code(), json(&output))
}

/// The one unit of `committed`.
fn only_unit(answer: &Value) -> &Value {
    let units = answer["committed"]["units"].as_array().unwrap();
    assert_eq!(units.len(), 1, "{answer}");
    &units[0]
}

/// What the map says of the one commit of the one file of the one unit.
fn said(answer: &Value) -> &Value {
    let unit = only_unit(answer);
    if unit["unit"] == "map" {
        &unit["commits"][0]["said"]
    } else {
        &unit["files"][0]["commits"][0]["said"]
    }
}

#[test]
fn an_agent_that_commits_a_persons_approval_is_refused_and_named() {
    if !git_installed() {
        return;
    }
    let project = mapped("committed-agent");
    let id = approved_by(&project, AGENT, "ana", &[]);
    let head = rev(&project, "HEAD");
    let (code, answer) = contrast(&project, &["--since", "HEAD~1", "--exit-code"]);
    assert_eq!(code, Some(1), "{answer}");
    let committed = &answer["committed"];
    assert_eq!(committed["verdict"], "refused", "{answer}");
    assert_eq!(committed["base"], "rule", "{answer}");
    assert_eq!(committed["unasked"], json!([]), "{answer}");
    assert_eq!(answer["ledger"]["kept"], "whole", "{answer}");
    let unit = only_unit(&answer);
    assert_eq!(unit["unit"], "record", "{answer}");
    assert_eq!(unit["verdict"], "refused", "{answer}");
    assert_eq!(unit["record"], id.as_str(), "{answer}");
    assert_eq!(unit["kind"], "approve", "{answer}");
    assert_eq!(unit["actor"], "ana", "{answer}");
    assert_eq!(unit["ran_by"], Value::Null, "{answer}");
    assert_eq!(unit["docs"], the_note(), "{answer}");
    assert_eq!(unit["writes"], "files", "{answer}");
    assert_eq!(
        unit["files"],
        json!([{
            "file": format!(".whyshelf/ledger/{id}.json"),
            "writes": "commits",
            "commits": [{ "commit": head, "author": AGENT, "said": "not_its_name" }],
        }]),
        "{answer}"
    );
    // Without the flag the answer is the same, and the exit 0.
    let (plain, same) = contrast(&project, &["--since", "HEAD~1"]);
    assert_eq!(plain, Some(0), "{same}");
    assert_eq!(same, answer);
}

#[test]
fn the_gate_says_who_committed_what_when_the_ledger_is_kept_whole() {
    if !git_installed() {
        return;
    }
    let project = mapped("committed-gate");
    approved_by(&project, AGENT, "ana", &[]);
    let output = project.run(&["gate", "--since", "HEAD~1"]);
    let answer = json(&output);
    assert_eq!(output.status.code(), Some(1), "{answer}");
    assert_eq!(answer["parts"]["ledger"]["verdict"], "fails", "{answer}");
    let text = answer["text"].as_str().unwrap_or_default();
    assert!(text.contains("1 unit refused"), "{text}");
    assert!(text.contains("not_its_name"), "{text}");
    assert!(!text.contains("0 records gone"), "{text}");
}

#[test]
fn a_persons_own_approval_is_admitted() {
    if !git_installed() {
        return;
    }
    let project = mapped("committed-ana");
    approved_by(&project, ANA, "ana", &[]);
    let (code, answer) = contrast(&project, &["--since", "HEAD~1", "--exit-code"]);
    assert_eq!(code, Some(0), "{answer}");
    assert_eq!(answer["committed"]["verdict"], "admitted", "{answer}");
    assert_eq!(said(&answer), "as_itself", "{answer}");
}

#[test]
fn a_base_with_no_map_asks_nothing_even_of_the_change_that_adds_the_map() {
    if !git_installed() {
        return;
    }
    let project = Project::new("committed-no-map");
    git_as(&project.0, ANA, &["init", "-q"]);
    commit_as(&project, ANA, "the books");
    write(&project, MAP_FILE, MAP);
    approved_by(&project, AGENT, "ana", &[]);
    let (code, answer) = contrast(&project, &["--since", "HEAD~1", "--exit-code"]);
    assert_eq!(code, Some(0), "{answer}");
    assert_eq!(
        answer["committed"],
        json!({ "verdict": "no_rule", "base": "absent", "units": [], "unasked": [] }),
        "{answer}"
    );
}

#[test]
fn only_a_keeper_may_change_the_map() {
    if !git_installed() {
        return;
    }
    let project = mapped("committed-keeper");
    write(
        &project,
        MAP_FILE,
        &MAP.replace(r#"names = ["coder"]"#, r#"names = ["coder", "ana"]"#),
    );
    commit_as(&project, AGENT, "the agent writes as ana");
    let (code, answer) = contrast(&project, &["--since", "HEAD~1", "--exit-code"]);
    assert_eq!(code, Some(1), "{answer}");
    let unit = only_unit(&answer);
    assert_eq!(unit["unit"], "map", "{answer}");
    assert_eq!(unit["file"], MAP_FILE, "{answer}");
    assert_eq!(unit["writes"], "commits", "{answer}");
    assert_eq!(said(&answer), "not_a_keeper", "{answer}");
    // The keeper puts it back.
    write(&project, MAP_FILE, MAP);
    commit_as(&project, ANA, "as it was");
    let (code, answer) = contrast(&project, &["--since", "HEAD~1", "--exit-code"]);
    assert_eq!(code, Some(0), "{answer}");
    assert_eq!(said(&answer), "keeper", "{answer}");
}

#[test]
fn the_merge_of_a_pull_request_is_judged_by_the_commits_of_each_side() {
    if !git_installed() {
        return;
    }
    let project = mapped("committed-merge");
    git_as(&project.0, ANA, &["checkout", "-q", "-b", "pr"]);
    write(
        &project,
        MAP_FILE,
        &format!("{MAP}# changed by the pull request\n"),
    );
    commit_as(&project, ANA, "the map, on the pull request");
    git_as(&project.0, ANA, &["checkout", "-q", "main"]);
    write(
        &project,
        ".whyshelf/books.toml",
        &format!("{BOOKS}# changed on main\n"),
    );
    commit_as(&project, BO, "the books, on main");
    let main = rev(&project, "HEAD");
    git_as(
        &project.0,
        ANA,
        &["merge", "-q", "--no-ff", "--no-edit", "pr"],
    );
    let merge = rev(&project, "HEAD");
    let (code, answer) = contrast(
        &project,
        &["--since", &main, "--until", &merge, "--exit-code"],
    );
    assert_eq!(code, Some(0), "{answer}");
    assert_eq!(answer["committed"]["verdict"], "admitted", "{answer}");
    assert_eq!(said(&answer), "keeper", "{answer}");
}

#[test]
fn a_map_both_sides_changed_was_written_by_no_commit_until_the_pull_request_is_rebased() {
    if !git_installed() {
        return;
    }
    let project = mapped("committed-both");
    git_as(&project.0, ANA, &["checkout", "-q", "-b", "pr"]);
    write(
        &project,
        MAP_FILE,
        &format!("{MAP}# changed by the pull request\n"),
    );
    commit_as(&project, ANA, "the map, on the pull request");
    git_as(&project.0, ANA, &["checkout", "-q", "main"]);
    write(&project, MAP_FILE, &format!("# changed on main\n{MAP}"));
    commit_as(&project, ANA, "the map, on main");
    let main = rev(&project, "HEAD");
    // The merge is made on a detached head, so that the main branch stays at its commit.
    git_as(&project.0, ANA, &["checkout", "-q", "--detach", "main"]);
    git_as(
        &project.0,
        ANA,
        &["merge", "-q", "--no-ff", "--no-edit", "pr"],
    );
    let merge = rev(&project, "HEAD");
    let (code, answer) = contrast(
        &project,
        &["--since", &main, "--until", &merge, "--exit-code"],
    );
    assert_eq!(code, Some(1), "{answer}");
    assert_eq!(answer["committed"]["verdict"], "cannot_tell", "{answer}");
    let unit = only_unit(&answer);
    assert_eq!(unit["unit"], "map", "{answer}");
    assert_eq!(unit["writes"], "no_commit", "{answer}");
    // Rebased onto the main branch, the commit of the pull request wrote it.
    git_as(&project.0, ANA, &["checkout", "-q", "pr"]);
    git_as(&project.0, ANA, &["rebase", "-q", "main"]);
    let (code, answer) = contrast(&project, &["--since", &main, "--exit-code"]);
    assert_eq!(code, Some(0), "{answer}");
    assert_eq!(said(&answer), "keeper", "{answer}");
}

#[test]
fn an_agent_may_write_for_a_person_only_the_kinds_the_map_lets_it() {
    if !git_installed() {
        return;
    }
    let project = mapped("committed-ran-for");
    approved_by(&project, ANA, "ana", &[]);
    write(
        &project,
        "notes/N-1.md",
        &NOTE.replace("The body.", "The body, again."),
    );
    judge(
        &project,
        &[
            "same", "N-1", "--reason", "a word", "--actor", "ana", "--ran-by", "coder",
        ],
    );
    commit_as(&project, AGENT, "the same meaning, for ana");
    let (code, answer) = contrast(&project, &["--since", "HEAD~1", "--exit-code"]);
    assert_eq!(code, Some(0), "{answer}");
    let unit = only_unit(&answer);
    assert_eq!(unit["kind"], "same", "{answer}");
    assert_eq!(unit["ran_by"], "coder", "{answer}");
    assert_eq!(said(&answer), "ran_for", "{answer}");
    // An approval is no kind the map lets the agent write for ana.
    approved_by(&project, AGENT, "ana", &["--again", "--ran-by", "coder"]);
    let (code, answer) = contrast(&project, &["--since", "HEAD~1", "--exit-code"]);
    assert_eq!(code, Some(1), "{answer}");
    assert_eq!(said(&answer), "kind_not_run_for", "{answer}");
}

#[test]
fn another_ran_by_and_an_author_with_no_email_are_refused() {
    if !git_installed() {
        return;
    }
    let project = mapped("committed-no-author");
    approved_by(&project, AGENT, "ana", &["--ran-by", "someone"]);
    let (code, answer) = contrast(&project, &["--since", "HEAD~1", "--exit-code"]);
    assert_eq!(code, Some(1), "{answer}");
    assert_eq!(said(&answer), "ran_by_not_its_name", "{answer}");
    judge(&project, &["approve", "N-1", "--actor", "ana", "--again"]);
    git_as(&project.0, ANA, &["add", "-A"]);
    git_as(
        &project.0,
        ANA,
        &["commit", "-q", "--author=x <>", "-m", "no email"],
    );
    let (code, answer) = contrast(&project, &["--since", "HEAD~1", "--exit-code"]);
    assert_eq!(code, Some(1), "{answer}");
    assert_eq!(said(&answer), "no_author", "{answer}");
    assert_eq!(
        only_unit(&answer)["files"][0]["commits"][0]["author"],
        Value::Null,
        "{answer}"
    );
}

#[test]
fn a_mailmap_does_not_change_who_committed() {
    if !git_installed() {
        return;
    }
    let project = mapped("committed-mailmap");
    write(
        &project,
        ".mailmap",
        "Ana <ana@example.org> <agent@example.org>\n",
    );
    commit_as(&project, ANA, "a mailmap");
    approved_by(&project, AGENT, "ana", &[]);
    let (code, answer) = contrast(&project, &["--since", "HEAD~1", "--exit-code"]);
    assert_eq!(code, Some(1), "{answer}");
    assert_eq!(said(&answer), "not_its_name", "{answer}");
    assert_eq!(
        only_unit(&answer)["files"][0]["commits"][0]["author"],
        AGENT,
        "{answer}"
    );
}

#[test]
fn a_file_of_the_ledger_that_cannot_be_read_cannot_be_told() {
    if !git_installed() {
        return;
    }
    let project = mapped("committed-unreadable");
    write(&project, ".whyshelf/ledger/x.json", "not a record\n");
    commit_as(&project, ANA, "a file that is no record");
    let (code, answer) = contrast(&project, &["--since", "HEAD~1", "--exit-code"]);
    assert_eq!(code, Some(1), "{answer}");
    assert_eq!(answer["committed"]["verdict"], "cannot_tell", "{answer}");
    assert_eq!(
        *only_unit(&answer),
        json!({
            "unit": "unreadable",
            "verdict": "cannot_tell",
            "file": ".whyshelf/ledger/x.json",
            "why": "no_record",
        }),
        "{answer}"
    );
}

#[test]
fn a_base_whose_map_cannot_be_read_says_so_and_holds_a_change_of_the_map() {
    if !git_installed() {
        return;
    }
    let project = mapped("committed-unusable");
    write(&project, MAP_FILE, "this is no map [\n");
    commit_as(&project, ANA, "a map that cannot be read");
    // A change that writes nothing the rule asks about passes, and says the base.
    write(
        &project,
        "README",
        "a change of nothing the rule asks about\n",
    );
    commit_as(&project, ANA, "a readme");
    let (code, answer) = contrast(&project, &["--since", "HEAD~1", "--exit-code"]);
    assert_eq!(code, Some(0), "{answer}");
    assert_eq!(
        answer["committed"],
        json!({ "verdict": "admitted", "base": "unusable", "units": [], "unasked": [] }),
        "{answer}"
    );
    // A change that removes the map cannot be told.
    fs::remove_file(project.0.join(MAP_FILE)).unwrap();
    commit_as(&project, ANA, "remove the map");
    let (code, answer) = contrast(&project, &["--since", "HEAD~1", "--exit-code"]);
    assert_eq!(code, Some(1), "{answer}");
    assert_eq!(
        answer["committed"],
        json!({
            "verdict": "cannot_tell",
            "base": "unusable",
            "units": [],
            "unasked": [{ "unit": "map", "file": MAP_FILE }],
        }),
        "{answer}"
    );
}

#[test]
fn a_declaration_that_cannot_be_used_leaves_the_rule_of_the_map_as_it_is() {
    if !git_installed() {
        return;
    }
    let project = mapped("committed-books-broken");
    write(&project, ".whyshelf/books.toml", UNSOUND_BOOKS);
    commit_as(&project, ANA, "a declaration that cannot be used");
    write(&project, ".whyshelf/books.toml", BOOKS);
    judge(&project, &["approve", "N-1", "--actor", "ana"]);
    write(&project, ".whyshelf/books.toml", UNSOUND_BOOKS);
    commit_as(&project, ANA, "a record");
    let (code, answer) = contrast(&project, &["--since", "HEAD~1", "--exit-code"]);
    assert_eq!(answer["declared_after"]["declared"], "unsound", "{answer}");
    assert_eq!(answer["committed"]["verdict"], "admitted", "{answer}");
    assert_eq!(said(&answer), "as_itself", "{answer}");
    assert_eq!(code, Some(0), "{answer}");
}

#[test]
fn a_record_in_the_index_is_not_committed_yet() {
    if !git_installed() {
        return;
    }
    let project = mapped("committed-index");
    judge(&project, &["approve", "N-1", "--actor", "ana"]);
    git_as(&project.0, ANA, &["add", "-A"]);
    let (code, answer) = contrast(&project, &["--since", "HEAD", "--index", "--exit-code"]);
    assert_eq!(code, Some(1), "{answer}");
    assert_eq!(answer["committed"]["verdict"], "cannot_tell", "{answer}");
    assert_eq!(
        only_unit(&answer)["writes"],
        "not_yet_committed",
        "{answer}"
    );
    assert_eq!(only_unit(&answer)["files"], json!([]), "{answer}");
    // An index that adds nothing passes.
    git_as(&project.0, ANA, &["commit", "-q", "-m", "the record"]);
    let (code, answer) = contrast(&project, &["--since", "HEAD", "--index", "--exit-code"]);
    assert_eq!(code, Some(0), "{answer}");
    assert_eq!(answer["committed"]["units"], json!([]), "{answer}");
}

#[test]
fn a_record_deleted_by_its_keeper_is_admitted_and_still_lost() {
    if !git_installed() {
        return;
    }
    let project = mapped("committed-deleted");
    let id = approved_by(&project, ANA, "ana", &[]);
    fs::remove_file(project.0.join(format!(".whyshelf/ledger/{id}.json"))).unwrap();
    commit_as(&project, ANA, "delete a record");
    let (code, answer) = contrast(&project, &["--since", "HEAD~1", "--exit-code"]);
    assert_eq!(code, Some(1), "{answer}");
    assert_eq!(answer["ledger"]["kept"], "lost", "{answer}");
    assert_eq!(answer["committed"]["verdict"], "admitted", "{answer}");
}

#[cfg(unix)]
#[test]
fn a_record_read_through_a_link_cannot_be_told() {
    if !git_installed() {
        return;
    }
    let project = mapped("committed-record-link");
    let id = judge(&project, &["approve", "N-1", "--actor", "ana"]);
    let file = format!(".whyshelf/ledger/{id}.json");
    fs::create_dir_all(project.0.join("records")).unwrap();
    fs::rename(
        project.0.join(&file),
        project.0.join(format!("records/{id}.json")),
    )
    .unwrap();
    std::os::unix::fs::symlink(format!("../../records/{id}.json"), project.0.join(&file)).unwrap();
    commit_as(&project, ANA, "a record through a link");
    let (code, answer) = contrast(&project, &["--since", "HEAD~1", "--exit-code"]);
    assert_eq!(code, Some(1), "{answer}");
    assert_eq!(answer["committed"]["verdict"], "cannot_tell", "{answer}");
    assert_eq!(
        only_unit(&answer)["files"][0]["writes"],
        "through_link",
        "{answer}"
    );
}

#[cfg(unix)]
#[test]
fn a_map_read_through_a_link_cannot_be_told() {
    if !git_installed() {
        return;
    }
    let project = mapped("committed-map-link");
    fs::create_dir_all(project.0.join("maps")).unwrap();
    fs::rename(
        project.0.join(MAP_FILE),
        project.0.join("maps/commits.toml"),
    )
    .unwrap();
    std::os::unix::fs::symlink("../maps/commits.toml", project.0.join(MAP_FILE)).unwrap();
    commit_as(&project, ANA, "the map through a link");
    let (code, answer) = contrast(&project, &["--since", "HEAD~1", "--exit-code"]);
    assert_eq!(code, Some(1), "{answer}");
    let unit = only_unit(&answer);
    assert_eq!(unit["unit"], "map", "{answer}");
    assert_eq!(unit["writes"], "through_link", "{answer}");
}

#[cfg(unix)]
#[test]
fn check_says_once_that_the_map_is_read_through_a_link() {
    let project = Project::empty("committed-check-link");
    let elsewhere = Project::empty("committed-check-link-elsewhere");
    fs::create_dir_all(elsewhere.0.join("shelf")).unwrap();
    fs::write(elsewhere.0.join("shelf/books.toml"), BOOKS).unwrap();
    std::os::unix::fs::symlink(elsewhere.0.join("shelf"), project.0.join(".whyshelf")).unwrap();
    write(&project, "notes/N-1.md", NOTE);
    // With no map, as before.
    let output = project.run(&["check"]);
    assert_eq!(output.status.code(), Some(0), "{}", json(&output));
    assert_eq!(json(&output)["commits_problems"], json!([]));
    // With the map, one problem: the link, which the ledger goes through too.
    fs::write(elsewhere.0.join("shelf/commits.toml"), MAP).unwrap();
    let output = project.run(&["check"]);
    let answer = json(&output);
    assert_eq!(output.status.code(), Some(1), "{answer}");
    let problems = answer["commits_problems"].as_array().unwrap();
    assert_eq!(problems.len(), 1, "{answer}");
    assert_eq!(problems[0]["kind"], "through_link", "{answer}");
    assert_eq!(problems[0]["file"], MAP_FILE, "{answer}");
}

#[test]
fn check_names_each_problem_of_a_map_that_is_not_sound() {
    let project = Project::new("committed-check-unsound");
    write(
        &project,
        MAP_FILE,
        &MAP.replace(r#"keepers = ["ana"]"#, r#"keepers = ["nobody"]"#),
    );
    let output = project.run(&["check"]);
    let answer = json(&output);
    assert_eq!(output.status.code(), Some(1), "{answer}");
    assert_eq!(answer["clean"], false, "{answer}");
    let sentence = "the keeper \"nobody\" is the id of no identity";
    assert_eq!(
        answer["commits_problems"],
        json!([{ "kind": "unusable", "file": MAP_FILE, "details": [sentence] }]),
        "{answer}"
    );
    assert_eq!(
        answer["faults"],
        json!([{ "kind": "commits", "file": MAP_FILE, "detail": sentence }]),
        "{answer}"
    );
}

#[test]
fn check_says_both_a_declaration_and_a_map_that_cannot_be_used() {
    let project = Project::new("committed-check-both");
    write(&project, ".whyshelf/books.toml", UNSOUND_BOOKS);
    write(&project, MAP_FILE, &format!("{MAP}unknown = 1\n"));
    let output = project.run(&["check"]);
    let answer = json(&output);
    assert_eq!(output.status.code(), Some(1), "{answer}");
    assert!(
        !answer["schema_problems"].as_array().unwrap().is_empty(),
        "{answer}"
    );
    let problems = answer["commits_problems"].as_array().unwrap();
    assert_eq!(problems.len(), 1, "{answer}");
    assert_eq!(problems[0]["kind"], "unusable", "{answer}");
}

#[test]
fn a_new_person_is_admitted_once_a_keeper_landed_their_identity_first() {
    if !git_installed() {
        return;
    }
    let project = mapped("committed-new-person");
    let base = rev(&project, "HEAD");
    git_as(&project.0, BO, &["checkout", "-q", "-b", "bo"]);
    approved_by(&project, BO, "bo", &[]);
    let (code, answer) = contrast(&project, &["--since", &base, "--exit-code"]);
    assert_eq!(code, Some(1), "{answer}");
    assert_eq!(said(&answer), "unknown_author", "{answer}");
    // A keeper lands bo's identity on main; bo's change runs again on top of it.
    git_as(&project.0, ANA, &["checkout", "-q", "main"]);
    write(&project, MAP_FILE, &format!("{MAP}{BO_IDENTITY}"));
    commit_as(&project, ANA, "bo");
    let landed = rev(&project, "HEAD");
    git_as(&project.0, BO, &["checkout", "-q", "bo"]);
    git_as(&project.0, BO, &["rebase", "-q", "main"]);
    let (code, answer) = contrast(&project, &["--since", &landed, "--exit-code"]);
    assert_eq!(code, Some(0), "{answer}");
    assert_eq!(said(&answer), "as_itself", "{answer}");
}

#[test]
fn a_new_identity_and_its_first_record_in_one_change_do_not_pass() {
    if !git_installed() {
        return;
    }
    let project = mapped("committed-new-person-at-once");
    write(&project, MAP_FILE, &format!("{MAP}{BO_IDENTITY}"));
    approved_by(&project, BO, "bo", &[]);
    let (code, answer) = contrast(&project, &["--since", "HEAD~1", "--exit-code"]);
    assert_eq!(code, Some(1), "{answer}");
    assert_eq!(answer["committed"]["verdict"], "refused", "{answer}");
    let units = answer["committed"]["units"].as_array().unwrap();
    assert_eq!(units.len(), 2, "{answer}");
    for unit in units {
        let said = if unit["unit"] == "map" {
            &unit["commits"][0]["said"]
        } else {
            &unit["files"][0]["commits"][0]["said"]
        };
        // The base's map knows no email of bo, for the record and for the map.
        assert_eq!(*said, "unknown_author", "{answer}");
    }
}

#[test]
fn check_fails_while_version_control_leaves_the_map_out() {
    if !git_installed() {
        return;
    }
    let project = mapped("committed-ignored");
    git_as(&project.0, ANA, &["rm", "-q", "--cached", MAP_FILE]);
    write(&project, ".gitignore", "*.toml\n");
    let output = project.run(&["check"]);
    let answer = json(&output);
    assert_eq!(output.status.code(), Some(1), "{answer}");
    let faults = answer["ignored"]["faults"].as_array().unwrap();
    let left_out: Vec<&Value> = faults.iter().filter(|f| f["part"] == "commits").collect();
    assert_eq!(left_out.len(), 1, "{answer}");
    assert_eq!(left_out[0]["why"], "ignored", "{answer}");
    assert_eq!(left_out[0]["asked"][0]["kind"], "commits", "{answer}");
    assert_eq!(left_out[0]["asked"][0]["path"], MAP_FILE, "{answer}");
    // The rule mended and the map kept again, it passes. Adding it back undoes the
    // `rm --cached`, so there is nothing new to commit: Git says so and stops.
    fs::remove_file(project.0.join(".gitignore")).unwrap();
    git_as(&project.0, ANA, &["add", "-A"]);
    let output = project.run(&["check"]);
    assert_eq!(output.status.code(), Some(0), "{}", json(&output));
}

#[test]
fn a_change_of_the_gitattributes_changes_no_map() {
    if !git_installed() {
        return;
    }
    let project = mapped("committed-attributes");
    write(&project, ".gitattributes", "* text eol=crlf\n");
    commit_as(&project, AGENT, "line ends");
    let (code, answer) = contrast(&project, &["--since", "HEAD~1", "--exit-code"]);
    assert_eq!(code, Some(0), "{answer}");
    assert_eq!(answer["committed"]["verdict"], "admitted", "{answer}");
    assert_eq!(answer["committed"]["units"], json!([]), "{answer}");
}
