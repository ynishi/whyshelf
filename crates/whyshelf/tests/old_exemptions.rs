//! The exemptions an earlier release wrote, on the binary (#377): a ledger that holds
//! a record of the kind `exempt`, admitted by a declaration that still names
//! `exempt` among who may decide, checks as if the record were not there; `doctor`
//! counts the records of that kind that stand and not one a revocation withdrew; and
//! `judge exempt`, `judge withdraw --surplus` and a `judge withdraw` with no record id
//! are no commands: the command line refuses each, with exit 2 and the error JSON of a
//! request, and nothing is written.
//!
//! The records are written by hand in the form 0.5.0 wrote them, as the ledger keeps
//! them. The projects are no Git repository and have no `.whyshelf/commits.toml`.

mod common;

use std::fs;

use common::{Project, arguments_refused, json, stderr_lines};

/// Two books: findings, which declare no link, and requirements, whose link
/// `grounds` expects every finding at `warn`. Only `maintainers` (`ana`) may decide,
/// and the requirements name `exempt` among who may decide, as a declaration of an
/// earlier release did.
const BOOKS: &str = r#"[[group]]
name = "maintainers"
members = ["ana"]

[decide]
default = ["maintainers"]

[[book]]
name = "finding"
dir = "findings"
key = { prefix = "F" }
[[book.field]]
name = "title"
type = "text"
required = true

[[book]]
name = "requirement"
dir = "reqs"
key = { prefix = "REQ" }
[[book.field]]
name = "title"
type = "text"
required = true
[[book.link]]
name = "grounds"
target = "finding"
means = "informs"
cover = "warn"
[book.decide]
exempt = ["maintainers"]
"#;

/// The identity of the one finding, which no requirement grounds.
const FINDING_ID: &str = "01a1c4f0-0000-7000-8000-000000000001";

const FINDING: &str = "---\nid: \"01a1c4f0-0000-7000-8000-000000000001\"\nkey: \"F-1\"\ntitle: \"A finding\"\n---\nThe body.\n";

/// The identity of the exemption that stands.
const STANDS: &str = "01a1c4f0-0000-7000-8000-0000000000e1";

/// The identity of the exemption a revocation withdrew, and of that revocation.
const WITHDRAWN: &str = "01a1c4f0-0000-7000-8000-0000000000e2";
const REVOCATION: &str = "01a1c4f0-0000-7000-8000-0000000000e3";

/// A project of these books and F-1, its ledger empty.
fn project(name: &str) -> Project {
    let project = Project::empty(name);
    for dir in [".whyshelf/ledger", "findings", "reqs"] {
        fs::create_dir_all(project.0.join(dir)).unwrap();
    }
    fs::write(project.0.join(".whyshelf/books.toml"), BOOKS).unwrap();
    fs::write(project.0.join("findings/F-1.md"), FINDING).unwrap();
    project
}

/// A record written into the ledger by hand, as its file.
fn write_record(project: &Project, id: &str, record: &serde_json::Value) {
    fs::write(
        project.0.join(format!(".whyshelf/ledger/{id}.json")),
        serde_json::to_string_pretty(record).unwrap() + "\n",
    )
    .unwrap();
}

/// An exemption of F-1 from `requirement.grounds` by `ana`, as 0.5.0 wrote one: its
/// subject is the identity of the document, as a text.
fn exemption(id: &str, at: i64) -> serde_json::Value {
    serde_json::json!({
        "actor": "ana",
        "at": at,
        "book": "requirement",
        "id": id,
        "kind": "exempt",
        "link": "grounds",
        "reason": "kept on purpose: it grounds nothing yet",
        "subject": FINDING_ID,
        "v": 1
    })
}

#[test]
fn check_answers_a_ledger_and_a_declaration_of_an_earlier_release_as_if_their_exemptions_were_not_there()
 {
    let with = project("old-exemptions-with");
    write_record(&with, STANDS, &exemption(STANDS, 1_795_000_000_000));
    let without = project("old-exemptions-without");

    let checked = with.run(&["check"]);
    let answer = json(&checked);
    // The exemption hides nothing: the finding is a gap at warn, and the record is
    // admitted, so the ledger has no problem and the declaration none either.
    assert_eq!(checked.status.code(), Some(0), "{answer}");
    assert_eq!(
        answer["uncovered"][0]["doc"]["key"], "finding:F-1",
        "{answer}"
    );
    assert_eq!(answer["uncovered"][0]["severity"], "warn", "{answer}");
    assert_eq!(answer["schema_problems"], serde_json::json!([]), "{answer}");
    assert_eq!(
        answer["health"]["ledger_problems"],
        serde_json::json!([]),
        "{answer}"
    );

    // The answer is the one of the same project with no record at all, whole.
    let bare = without.run(&["check"]);
    assert_eq!(bare.status.code(), checked.status.code());
    assert_eq!(answer, json(&bare));
    assert_eq!(
        String::from_utf8_lossy(&checked.stderr),
        String::from_utf8_lossy(&bare.stderr)
    );
}

#[test]
fn doctor_counts_the_exemption_records_that_stand_and_not_one_withdrawn() {
    let project = project("old-exemptions-doctor");
    let counted = |project: &Project| {
        let output = project.run(&["doctor"]);
        let answer = json(&output);
        assert_eq!(output.status.code(), Some(0), "{answer}");
        answer
    };

    // None: the count is 0 and the drawing says nothing of them.
    let answer = counted(&project);
    assert_eq!(answer["exemption_records"], 0, "{answer}");
    assert!(
        !answer["drawing"]
            .as_str()
            .unwrap()
            .contains("of the kind exempt"),
        "{answer}"
    );

    // One that stands and one a revocation withdrew: one is counted.
    write_record(&project, STANDS, &exemption(STANDS, 1_795_000_000_000));
    write_record(
        &project,
        WITHDRAWN,
        &exemption(WITHDRAWN, 1_795_000_000_001),
    );
    write_record(
        &project,
        REVOCATION,
        &serde_json::json!({
            "actor": "ana",
            "at": 1_795_000_000_002_i64,
            "id": REVOCATION,
            "kind": "revocation",
            "reason": "no longer needed",
            "targets": [WITHDRAWN],
            "v": 1
        }),
    );
    let answer = counted(&project);
    assert_eq!(answer["exemption_records"], 1, "{answer}");
    assert_eq!(
        answer["health"]["ledger_problems"],
        serde_json::json!([]),
        "{answer}"
    );
    assert!(
        answer["drawing"]
            .as_str()
            .unwrap()
            .contains("1 record of the kind exempt stands in the ledger; it has no effect"),
        "{answer}"
    );
}

/// The identity of an exemption written by a name the rules do not admit.
const NOT_ADMITTED: &str = "01a1c4f0-0000-7000-8000-0000000000e4";

#[test]
fn an_exemption_the_rules_do_not_admit_fails_check_until_an_admitted_name_withdraws_it_by_its_id() {
    let project = project("old-exemptions-not-admitted");
    // Written by `bo`, who is no member of `maintainers`, the only group the
    // requirements let write an exemption.
    let mut record = exemption(NOT_ADMITTED, 1_795_000_000_000);
    record["actor"] = "bo".into();
    write_record(&project, NOT_ADMITTED, &record);

    let checked = project.run(&["check"]);
    let answer = json(&checked);
    assert_eq!(checked.status.code(), Some(1), "{answer}");
    let problems = answer["health"]["ledger_problems"].to_string();
    assert!(
        problems.contains(NOT_ADMITTED) && problems.contains("`bo` may not exempt"),
        "{answer}"
    );
    // Set aside by the rules, it does not stand, so doctor does not count it.
    let doctor = json(&project.run(&["doctor"]));
    assert_eq!(doctor["exemption_records"], 0, "{doctor}");

    let withdrawn = project.run(&[
        "judge",
        "withdraw",
        NOT_ADMITTED,
        "--reason",
        "written under a name the rule does not admit",
        "--actor",
        "ana",
    ]);
    assert_eq!(withdrawn.status.code(), Some(0), "{}", json(&withdrawn));

    let checked = project.run(&["check"]);
    let answer = json(&checked);
    assert_eq!(checked.status.code(), Some(0), "{answer}");
    assert_eq!(
        answer["health"]["ledger_problems"],
        serde_json::json!([]),
        "{answer}"
    );
    let doctor = json(&project.run(&["doctor"]));
    assert_eq!(doctor["exemption_records"], 0, "{doctor}");
}

#[test]
fn judge_exempt_and_withdraw_surplus_are_no_commands_and_write_nothing() {
    let project = project("old-exemptions-gone");
    write_record(&project, STANDS, &exemption(STANDS, 1_795_000_000_000));
    let before = project.files();
    for args in [
        &[
            "judge",
            "exempt",
            "F-1",
            "--from",
            "requirement.grounds",
            "--reason",
            "x",
            "--actor",
            "ana",
        ][..],
        &[
            "judge",
            "withdraw",
            "--surplus",
            "--reason",
            "x",
            "--actor",
            "ana",
        ][..],
        // judge withdraw takes record ids only.
        &["judge", "withdraw", "--reason", "x", "--actor", "ana"][..],
    ] {
        let output = project.run(args);
        let answer = json(&output);
        assert_eq!(output.status.code(), Some(2), "{args:?}: {answer}");
        assert_eq!(answer["error"], "request", "{args:?}: {answer}");
        // Refused by the command line itself, not by a command that ran.
        assert!(
            arguments_refused(&output),
            "{args:?}: {:?}",
            stderr_lines(&output)
        );
        assert_eq!(project.files(), before, "{args:?}: nothing is written");
    }
}
