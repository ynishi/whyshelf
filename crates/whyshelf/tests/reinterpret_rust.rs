//! The migration of approvals of rust-test from version 1 of its interpretation, and
//! its doc tests, on the binary: a shelf approved under version 1 reads stale where a
//! test reaches two modules of one path, with a cause that points at `judge reinterpret
//! --dry-run`; the dry run lists what it would raise and writes nothing; the run that
//! writes raises each pin whose content did not change, after which `stale`, `status`
//! and `check` are clean and `judge same` has nothing to declare; a test whose content
//! changed since the approval stays stale. A doc test named under a link with a cover
//! is listed by the cover, and is made stale by an edit of its code alone.
//!
//! No binary of version 1 is run. A shelf approved under it is made the way version 1
//! wrote one: this binary approves, and the ledger is written again with each pin of
//! rust-test in the form of version 1 (no `interpretation`) and with the hash version 1
//! made of its content. That hash is the binary's own: a test that reaches two inline
//! modules of one path (twins) holds, under version 1, the one its walk takes first,
//! and where no other module or item waits to be held but the two twins, the walk
//! holds the first in the file (it takes the first that waits, and the second, taking
//! its place, is the same module by its file and path); so the text version 1 made of
//! the test is the text this binary makes of it in a project where the later twin is
//! gone (see [`version_1_hash`]). The fixture is made so: nothing but the twins waits.
//!
//! The tests are small Rust files of the project, read and lexed by the binary: no
//! program but the binary (and Git, for the listing of a cover) is run.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use serde_json::{Value, json as value};

use common::{Project, json, stderr_lines, succeeded};

const RUST_TEST: &str = "rust-test";

/// A book of verifications whose `tests` name tests of rust-test by their text.
const BOOKS: &str = r#"[[book]]
name = "verification"
dir = "verifications"
key = { prefix = "V" }
[[book.field]]
name = "title"
type = "text"
required = true
[[book.link]]
name = "tests"
target = "artifact"
preset = "test"
"#;

/// The manifest of a package `demo` with a library at `src/lib.rs`.
const MANIFEST: &str = "[package]\nname = \"demo\"\nedition = \"2021\"\n";

/// The first of the twins of `fixtures`, which version 1 holds.
const FIRST_TWIN: &str = "#[cfg(all(test, unix))]\nmod fixtures { pub fn seed() -> u8 { 1 } }\n";
/// The later of the twins, which version 1 does not hold.
const LATER_TWIN: &str =
    "#[cfg(all(test, not(unix)))]\nmod fixtures { pub fn seed() -> u8 { 2 } }\n";

/// The tests of the library: `seeds` reaches the twins, `plain` reaches no module.
const TESTS: &str = "#[cfg(test)]\nmod tests {\n    #[test]\n    fn seeds() { assert_eq!(crate::fixtures::seed(), crate::code()); }\n\n    #[test]\n    fn plain() { assert_eq!(crate::code(), 1); }\n}\n";

const SEEDS: &str = "src/lib.rs::tests::seeds";
const PLAIN: &str = "src/lib.rs::tests::plain";

/// The library: its code, the twins (the later one when `later`), and its tests.
fn library(later: bool) -> String {
    let later = match later {
        true => LATER_TWIN,
        false => "",
    };
    format!("pub fn code() -> u8 {{ 1 }}\n{FIRST_TWIN}{later}{TESTS}")
}

/// The identity of the verification `V-<n>`.
fn id(n: u32) -> String {
    format!("01a1c4f0-0000-7000-8000-00000000000{n}")
}

/// The verification `V-<n>` with these entries (lines of its front matter).
fn verification(n: u32, entries: &str) -> String {
    format!(
        "---\nid: \"{}\"\nkey: \"V-{n}\"\ntitle: \"Verification {n}\"\n{entries}---\nThe body.\n",
        id(n)
    )
}

/// A project of verifications and no other book, declared by `books`, its docs written
/// as `docs` says (`(n, entries)`) and its files as `files` says (`(path, text)`).
fn project(name: &str, books: &str, docs: &[(u32, String)], files: &[(&str, String)]) -> Project {
    let project = Project::with(name, books, "");
    fs::remove_dir_all(project.0.join("notes")).unwrap();
    fs::create_dir_all(project.0.join("verifications")).unwrap();
    for (n, entries) in docs {
        fs::write(
            project.0.join(format!("verifications/V-{n}.md")),
            verification(*n, entries),
        )
        .unwrap();
    }
    for (path, text) in files {
        let full = project.0.join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, text).unwrap();
    }
    project
}

/// The shelf of the migration: `V-1` tests the test that reaches the twins, `V-2` the
/// test that reaches no module.
fn shelf(name: &str) -> Project {
    project(
        name,
        BOOKS,
        &[
            (1, format!("tests: [\"{SEEDS}\"]\n")),
            (2, format!("tests: [\"{PLAIN}\"]\n")),
        ],
        &[
            ("Cargo.toml", MANIFEST.to_owned()),
            ("src/lib.rs", library(true)),
        ],
    )
}

/// What the approvals of the verifications are, as this binary wrote them.
struct Approved {
    /// The identity of each approval, by the number of its verification.
    approvals: BTreeMap<u32, String>,
    /// The hash each test the link `tests` names was pinned with, by its name: the
    /// hash this whyshelf (version 2) makes of it.
    now: BTreeMap<String, String>,
}

/// Approves the verifications `ns` of `project` with this binary.
fn approve(project: &Project, ns: &[u32]) -> Approved {
    let keys: Vec<String> = ns.iter().map(|n| format!("V-{n}")).collect();
    let mut args = vec!["judge", "approve"];
    args.extend(keys.iter().map(String::as_str));
    let output = project.run(&args);
    succeeded(&output);
    let answer = json(&output);
    let mut approvals = BTreeMap::new();
    let mut now = BTreeMap::new();
    for judged in answer["judged"].as_array().expect("the approvals") {
        let record = &judged["record"];
        let n = ns
            .iter()
            .copied()
            .find(|n| judged["doc"]["id"] == id(*n).as_str())
            .expect("one of the verifications");
        approvals.insert(n, record["id"].as_str().unwrap().to_owned());
        for pin in record["artifacts"].as_array().expect("its pins") {
            now.insert(
                pin["name"].as_str().unwrap().to_owned(),
                pin["hash"].as_str().unwrap().to_owned(),
            );
        }
    }
    assert_eq!(approvals.len(), ns.len(), "{answer}");
    Approved { approvals, now }
}

/// The hash version 1 of rust-test's interpretation makes of the test that reaches the
/// twins, as this binary makes it: approved in another project whose library has the
/// first twin alone. Under version 1 the test holds the first twin (nothing else waits
/// to be held, so the walk takes it first); without the later twin it holds the same
/// under version 2, so its text is version 1's.
fn version_1_hash(name: &str) -> String {
    let alone = project(
        name,
        BOOKS,
        &[(1, format!("tests: [\"{SEEDS}\"]\n"))],
        &[
            ("Cargo.toml", MANIFEST.to_owned()),
            ("src/lib.rs", library(false)),
        ],
    );
    let approved = approve(&alone, &[1]);
    approved.now[SEEDS].clone()
}

/// The ledger of the project: each file of a record, with its bytes.
fn ledger(project: &Project) -> BTreeMap<PathBuf, Vec<u8>> {
    match fs::read_dir(project.0.join(".whyshelf/ledger")) {
        Ok(dir) => dir
            .map(|entry| {
                let path = entry.unwrap().path();
                let bytes = fs::read(&path).unwrap();
                (path, bytes)
            })
            .collect(),
        Err(_) => BTreeMap::new(),
    }
}

/// The ledger of the project written again as a whyshelf of version 1 of rust-test's
/// interpretation wrote it: each pin of rust-test with no `interpretation` (the first
/// versions are written as no key), and each hash `earlier` maps (the hash this
/// whyshelf makes of a content, to the hash version 1 made of it) as version 1 made it.
fn as_written_under_version_1(project: &Project, earlier: &BTreeMap<String, String>) {
    for path in ledger(project).into_keys() {
        let mut record: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        if record["kind"] != "decision" {
            continue;
        }
        let Some(pins) = record.get_mut("artifacts").and_then(Value::as_array_mut) else {
            continue;
        };
        for pin in pins.iter_mut() {
            if pin["space"] != RUST_TEST {
                continue;
            }
            pin.as_object_mut().unwrap().remove("interpretation");
            if let Some(then) = pin["hash"].as_str().and_then(|h| earlier.get(h)) {
                pin["hash"] = Value::String(then.clone());
            }
        }
        fs::write(&path, serde_json::to_string_pretty(&record).unwrap() + "\n").unwrap();
    }
}

/// The shelf of [`shelf`], its verifications approved under version 1 of rust-test's
/// interpretation.
fn approved_under_version_1(name: &str) -> (Project, Approved) {
    let project = shelf(name);
    let approved = approve(&project, &[1, 2]);
    let then = version_1_hash(&format!("{name}-alone"));
    // The test that reaches the twins reads otherwise under each version.
    assert_ne!(approved.now[SEEDS], then);
    let earlier = BTreeMap::from([(approved.now[SEEDS].clone(), then)]);
    as_written_under_version_1(&project, &earlier);
    (project, approved)
}

/// The row of `V-<n>` in `get`.
fn row(project: &Project, n: u32) -> Value {
    json(&project.run(&["get", &format!("V-{n}")]))["row"].clone()
}

/// The one cause of `V-<n>` not holding.
fn only_cause(project: &Project, n: u32) -> Value {
    let row = row(project, n);
    let causes = row["causes"].as_array().expect("its causes");
    assert_eq!(causes.len(), 1, "V-{n}: {row}");
    causes[0].clone()
}

/// The declaration of `V-<n>` in an answer of `judge reinterpret`.
fn raise_of(answer: &Value, n: u32) -> Value {
    answer["reinterpreted"]
        .as_array()
        .expect("the declarations")
        .iter()
        .find(|one| one["doc"]["id"] == id(n).as_str())
        .unwrap_or_else(|| panic!("V-{n} is raised: {answer}"))
        .clone()
}

/// The verifications `stale` lists, by their identities.
fn stale_ids(project: &Project) -> BTreeSet<String> {
    let stale = json(&project.run(&["stale"]));
    stale["stale"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["row"]["doc"]["id"].as_str().unwrap().to_owned())
        .collect()
}

fn edit(project: &Project, path: &str, from: &str, to: &str) {
    let path = project.0.join(path);
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains(from), "{from}");
    fs::write(path, text.replacen(from, to, 1)).unwrap();
}

fn reinterpret(project: &Project) -> Value {
    let output = project.run(&["judge", "reinterpret"]);
    succeeded(&output);
    json(&output)
}

/// The lines of `check` on stderr, the check passed.
fn check_warnings(project: &Project) -> Vec<String> {
    let output = project.run(&["check"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    stderr_lines(&output)
}

#[test]
fn a_shelf_of_rust_test_approved_under_version_1_is_raised_after_a_dry_run_that_writes_nothing() {
    let (project, approved) = approved_under_version_1("reinterpret-rust-raise");

    // The test that reaches the twins reads stale, with the way out; the other holds.
    assert_eq!(stale_ids(&project), BTreeSet::from([id(1)]));
    let cause = only_cause(&project, 1);
    assert_eq!(cause["kind"], "artifact_reinterpreted", "{cause}");
    assert_eq!(cause["artifact"], SEEDS, "{cause}");
    assert_eq!(cause["space"], RUST_TEST, "{cause}");
    let detail = cause["detail"].as_str().unwrap();
    assert!(
        detail.contains("`whyshelf judge reinterpret --dry-run`"),
        "{detail}"
    );
    // `check` counts the pins in two: the one whose hash holds under version 2, and the
    // one checked under version 1.
    let warnings = check_warnings(&project);
    assert!(
        warnings.contains(&"warning: 1 pins hold under a newer interpretation and `judge reinterpret` raises them; 1 more are checked by `judge reinterpret` under the version kept".to_owned()),
        "{warnings:?}"
    );

    // The dry run lists what it would raise, and writes nothing.
    let before = ledger(&project);
    let output = project.run(&["judge", "reinterpret", "--dry-run"]);
    succeeded(&output);
    let dry = json(&output);
    assert_eq!(ledger(&project), before, "a dry run writes nothing");
    assert_eq!(dry["mode"], "dry_run", "{dry}");
    assert_eq!(dry["kept_stale"], value!([]), "{dry}");
    assert_eq!(dry["reinterpreted"].as_array().unwrap().len(), 2, "{dry}");
    let seeds = raise_of(&dry, 1);
    assert_eq!(
        seeds["approval"],
        approved.approvals[&1].as_str(),
        "{seeds}"
    );
    assert_eq!(
        seeds["raised"],
        value!([{
            "kind": "artifact",
            "link": "tests",
            "artifact": SEEDS,
            "space": RUST_TEST,
            "raise": {
                "why": "same_under_earlier",
                "version": 1,
                "hash": approved.now[SEEDS],
            },
        }]),
        "{seeds}"
    );
    let record = &seeds["record"];
    assert_eq!(record["kind"], "reinterpreted", "{record}");
    assert_eq!(record["pins"][0]["from"]["space"], 1, "{record}");
    assert_eq!(record["pins"][0]["to"]["space"], 2, "{record}");
    let hashes = &seeds["hashes_record"];
    assert_eq!(hashes["kind"], "reinterpreted_hashes", "{hashes}");
    assert_eq!(hashes["declaration"], record["id"], "{hashes}");
    assert_eq!(hashes["approval"], record["approval"], "{hashes}");
    assert_eq!(hashes["pins"][0]["as"], "now", "{hashes}");
    assert_eq!(
        hashes["pins"][0]["hash"],
        approved.now[SEEDS].as_str(),
        "{hashes}"
    );
    let plain = raise_of(&dry, 2);
    assert_eq!(plain["hashes_record"]["pins"][0]["as"], "pinned", "{plain}");
    assert!(
        plain["hashes_record"]["pins"][0].get("hash").is_none(),
        "{plain}"
    );
    assert_eq!(
        raise_of(&dry, 2)["raised"],
        value!([{
            "kind": "artifact",
            "link": "tests",
            "artifact": PLAIN,
            "space": RUST_TEST,
            "raise": { "why": "same" },
        }])
    );

    // The run that writes raises the same pins.
    let written = reinterpret(&project);
    assert_eq!(written["mode"], "written", "{written}");
    assert_eq!(written["kept_stale"], value!([]), "{written}");
    for n in 1..=2 {
        assert_eq!(
            raise_of(&written, n)["raised"],
            raise_of(&dry, n)["raised"],
            "V-{n}"
        );
    }

    // Clean: stale, status, check; nothing to declare the same.
    let stale = project.run(&["stale", "--exit-code"]);
    assert_eq!(
        stale.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&stale.stdout)
    );
    let status = json(&project.run(&["status"]));
    for doc in status["docs"].as_array().unwrap() {
        assert_eq!(doc["standing"], "fresh", "{doc}");
    }
    let warnings = check_warnings(&project);
    assert!(
        !warnings
            .iter()
            .any(|line| line.contains("judge reinterpret")),
        "{warnings:?}"
    );
    let before = ledger(&project);
    let same = project.run(&[
        "judge",
        "same",
        "--artifact",
        SEEDS,
        "--reason",
        "the same check",
    ]);
    assert_ne!(same.status.code(), Some(0));
    let messages = json(&same)["messages"].to_string();
    assert!(messages.contains("nothing to declare"), "{messages}");
    assert_eq!(ledger(&project), before, "nothing is written");
}

#[test]
fn a_test_whose_first_twin_changed_since_the_approval_stays_stale() {
    let (project, approved) = approved_under_version_1("reinterpret-rust-kept");
    // The twin version 1 held, edited after the approval.
    edit(
        &project,
        "src/lib.rs",
        "mod fixtures { pub fn seed() -> u8 { 1 } }",
        "mod fixtures { pub fn seed() -> u8 { 3 } }",
    );
    let answer = reinterpret(&project);
    assert_eq!(
        answer["kept_stale"],
        value!([{
            "why": "earlier_differs",
            "approval": approved.approvals[&1],
            "doc": answer["kept_stale"][0]["doc"],
            "link": "tests",
            "artifact": SEEDS,
            "space": RUST_TEST,
            "from": { "space": 1, "comparison": 1 },
        }]),
        "{answer}"
    );
    assert_eq!(answer["kept_stale"][0]["doc"]["id"], id(1).as_str());
    assert!(
        !answer["reinterpreted"]
            .as_array()
            .unwrap()
            .iter()
            .any(|one| one["doc"]["id"] == id(1).as_str()),
        "{answer}"
    );
    assert!(stale_ids(&project).contains(&id(1)));
    let cause = only_cause(&project, 1);
    assert_eq!(cause["artifact"], SEEDS, "{cause}");
}

/// A home inside the project, holding the empty file that stands for the global Git
/// settings (Git runs with the person's own settings shut out, as in `moves.rs`).
fn git(project: &Project, args: &[&str]) {
    let home = project.0.join(".home");
    fs::create_dir_all(&home).unwrap();
    let global = home.join("gitconfig");
    if fs::metadata(&global).is_err() {
        fs::write(&global, "").unwrap();
    }
    let mut command = Command::new("git");
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            command.env_remove(&name);
        }
    }
    let status = command
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("GIT_CONFIG_GLOBAL", &global)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .arg("-C")
        .arg(&project.0)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .status()
        .expect("git runs");
    assert!(status.success(), "git {args:?}");
}

/// A book of verifications whose `cases` name tests of rust-test (the preset `test`),
/// covering the `.rs` files under `src`, each part whole through `tests`.
const COVERING: &str = r#"[[book]]
name = "verification"
dir = "verifications"
key = { prefix = "V" }
[[book.field]]
name = "title"
type = "text"
required = true
[[book.link]]
name = "tests"
target = "artifact"
space = "file"
means = "depends"
compare = "lines"
[[book.link]]
name = "cases"
target = "artifact"
preset = "test"
cover = { include = ["src/**/*.rs"], parts = { whole = "tests" } }
"#;

/// A library with an item whose docs hold two doc tests: one that does not build,
/// then one that builds.
const DOCUMENTED: &str = "/// An item.\n///\n/// ```compile_fail\n/// let x: u8 = \"no\";\n/// ```\n///\n/// ```\n/// let y: u8 = 1;\n/// ```\npub struct Item;\n";

#[test]
fn a_doc_test_named_under_cases_is_listed_by_the_cover_and_made_stale_by_an_edit_of_its_code_alone()
{
    let first = "src/lib.rs::Item#1";
    let second = "src/lib.rs::Item#2";
    let project = project(
        "rust-doc-tests",
        COVERING,
        &[(1, format!("cases: [\"{first}\"]\n"))],
        &[
            ("Cargo.toml", MANIFEST.to_owned()),
            ("src/lib.rs", DOCUMENTED.to_owned()),
        ],
    );
    git(&project, &["init", "-q"]);
    // The cover lists both, and asks for the one no document names.
    let output = project.run(&["check"]);
    assert_eq!(
        output.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let answer = json(&output);
    let exempt_second = format!(
        "whyshelf --root={} judge exempt --artifact 'src/lib.rs::Item#2' --from verification.cases --reason '<why it stays unreached>'",
        project.0.display()
    );
    assert_eq!(
        answer["artifact_uncovered"],
        value!([{
            "book": "verification", "link": "cases", "name": second, "space": RUST_TEST,
            "severity": "error", "of": "name", "whole": null, "part_kinds": null,
            "next": [exempt_second],
            "steps": [{
                "command": exempt_second,
                "effect": { "scope": "one_artifact", "writes": "exemption", "expiry": "untouched" },
            }],
        }]),
        "{answer}"
    );
    fs::write(
        project.0.join("verifications/V-2.md"),
        verification(2, &format!("cases: [\"{second}\"]\n")),
    )
    .unwrap();
    let answer = json(&project.run(&["check"]));
    assert_eq!(answer["artifact_uncovered"], value!([]), "{answer}");
    let link = &answer["artifact_cover"][0];
    assert_eq!(link["completeness"], "all", "{link}");
    assert_eq!(link["selected"], 2, "{link}");

    approve(&project, &[1, 2]);
    assert!(stale_ids(&project).is_empty());
    // The prose around them: nothing is stale.
    edit(&project, "src/lib.rs", "/// An item.", "/// The item.");
    assert!(stale_ids(&project).is_empty());
    // The code of the first: the verification that names it alone.
    edit(&project, "src/lib.rs", "\"no\"", "\"nope\"");
    assert_eq!(stale_ids(&project), BTreeSet::from([id(1)]));
    let cause = only_cause(&project, 1);
    assert_eq!(cause["kind"], "artifact_changed", "{cause}");
    assert_eq!(cause["artifact"], first, "{cause}");
}
