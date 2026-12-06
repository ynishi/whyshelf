//! The migration of approvals of js-test from version 1 of its interpretation, on the
//! binary: a shelf approved under version 1 reads stale with a cause that points at
//! `judge reinterpret --dry-run`; the dry run lists what it would raise and writes
//! nothing; the run that writes raises each pin whose content did not change, with the
//! pair of records, after which `stale`, `status` and `check` are clean for it and
//! `judge same` has nothing to declare; a test whose content changed since the approval
//! stays stale with why; a pin fresh under version 1 by a declaration of the same
//! meaning is raised through it; a run that stopped with one of the pair, and two
//! branches that each raised the same pin, are settled as `get <doc>` tells.
//!
//! No binary of version 1 is run. A shelf approved under it is made the way version 1
//! wrote one: this binary approves, and the ledger is written again with each pin of
//! js-test in the form of version 1 (no `interpretation`) and with the hash version 1
//! made of its content. That hash is the binary's own: version 1's text of a test is the
//! text of its call alone, and a test whose file holds nothing but its call holds
//! nothing more under version 2, so the binary's hash of the call alone in a file of its
//! own is the hash version 1 made of it wherever it was (see [`version_1_hashes`]).
//!
//! The tests are small TypeScript files of the project, read and lexed by the binary:
//! no program but the binary is run.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value, json as value};

use common::{Project, json, stderr_lines, succeeded};

const JS_TEST: &str = "js-test";

/// A book of verifications whose `tests` name tests of js-test by their text and whose
/// `present` name them by their presence only.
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
preset = "js-test"
[[book.link]]
name = "present"
target = "artifact"
space = "js-test"
means = "depends"
compare = "presence"
"#;

/// The file of the tests of a cart: a `describe` whose hook fills the cart from the
/// helper module beside it.
const CART: &str = "tests/cart.test.ts";
/// The helper module the tests of the cart load: of the test side (in `tests/`).
const HELPERS: &str = "tests/helpers.ts";
/// A file that holds one test and nothing else.
const SOLO: &str = "tests/solo.test.ts";

/// The call of the test that adds an item, which reads the cart the hook fills.
const ADDS: &str = "it(\"adds an item\", () => {\n    expect(count(cart)).toBe(2);\n  });";
/// The call of the test that keeps the order.
const KEEPS: &str =
    "it(\"keeps the order\", () => {\n    expect(order([2, 1])).toEqual([1, 2]);\n  });";
/// The call of the test alone in its file.
const ALONE: &str = "it(\"stands alone\", () => {\n  expect(1).toBe(1);\n});";

const ADDS_NAME: &str = "tests/cart.test.ts::Cart::adds an item";
const KEEPS_NAME: &str = "tests/cart.test.ts::Cart::keeps the order";
const ALONE_NAME: &str = "tests/solo.test.ts::stands alone";

/// The text of the file of the tests of the cart.
fn cart() -> String {
    format!(
        "import {{ describe, it, expect, beforeEach }} from \"vitest\";\nimport {{ basket }} from \"./helpers\";\n\ndescribe(\"Cart\", () => {{\n  let cart = [];\n  beforeEach(() => {{\n    cart = basket();\n  }});\n\n  {ADDS}\n\n  {KEEPS}\n}});\n"
    )
}

const HELPER: &str = "export function basket() {\n  return [1, 2];\n}\n";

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

/// A project of verifications and no other book, its docs written as `docs` says
/// (`(n, entries)`) and its files as `files` says (`(path, text)`).
fn project(name: &str, docs: &[(u32, String)], files: &[(&str, String)]) -> Project {
    let project = Project::with(name, BOOKS, "");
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

/// The shelf of the migration: `V-1` tests the test that adds an item (it holds the
/// hook of its `describe` and the helper module), `V-2` the test alone in its file (it
/// holds nothing more), `V-3` the presence of the test that keeps the order, and `V-4`
/// its text.
fn shelf(name: &str) -> Project {
    project(
        name,
        &[
            (1, format!("tests: [\"{ADDS_NAME}\"]\n")),
            (2, format!("tests: [\"{ALONE_NAME}\"]\n")),
            (3, format!("present: [\"{KEEPS_NAME}\"]\n")),
            (4, format!("tests: [\"{KEEPS_NAME}\"]\n")),
        ],
        &[
            (CART, cart()),
            (HELPERS, HELPER.to_owned()),
            (SOLO, format!("{ALONE}\n")),
        ],
    )
}

/// What the approvals of the four verifications are, as this binary wrote them.
struct Approved {
    /// The identity of each approval, by the number of its verification.
    approvals: BTreeMap<u32, String>,
    /// The hash each test the link `tests` names was pinned with, by its name: the
    /// hash this whyshelf (version 2) makes of it.
    now: BTreeMap<String, String>,
}

/// Approves the four verifications of [`shelf`] with this binary.
fn approve_all(project: &Project) -> Approved {
    let output = project.run(&["judge", "approve", "V-1", "V-2", "V-3", "V-4"]);
    succeeded(&output);
    let answer = json(&output);
    let mut approvals = BTreeMap::new();
    let mut now = BTreeMap::new();
    for judged in answer["judged"].as_array().expect("the approvals") {
        let record = &judged["record"];
        let n = (1..=4)
            .find(|n| judged["doc"]["id"] == id(*n).as_str())
            .expect("one of the four verifications");
        approvals.insert(n, record["id"].as_str().unwrap().to_owned());
        for pin in record["artifacts"].as_array().expect("its pins") {
            if pin["link"] == "tests" {
                now.insert(
                    pin["name"].as_str().unwrap().to_owned(),
                    pin["hash"].as_str().unwrap().to_owned(),
                );
            }
        }
    }
    assert_eq!(approvals.len(), 4, "{answer}");
    Approved { approvals, now }
}

/// The hash version 1 of js-test's interpretation makes of each test's call in
/// `calls` (`(title, call)`), as this binary makes it: each call alone in a file of its
/// own in another project, approved there. Under version 1 the text of a test is the
/// text of its call alone; a test whose file holds nothing but its call holds nothing
/// more under version 2 either, so its text there is the text of its call, the same
/// bytes as version 1's of the same call in any file.
fn version_1_hashes(name: &str, calls: &[(&str, &str)]) -> Vec<String> {
    let names: Vec<String> = calls
        .iter()
        .enumerate()
        .map(|(k, (title, _))| format!("tests/alone{k}.test.ts::{title}"))
        .collect();
    let files: Vec<(String, String)> = calls
        .iter()
        .enumerate()
        .map(|(k, (_, call))| (format!("tests/alone{k}.test.ts"), format!("{call}\n")))
        .collect();
    let files: Vec<(&str, String)> = files
        .iter()
        .map(|(path, text)| (path.as_str(), text.clone()))
        .collect();
    let listed: Vec<String> = names.iter().map(|name| format!("\"{name}\"")).collect();
    let alone = project(
        name,
        &[(1, format!("tests: [{}]\n", listed.join(", ")))],
        &files,
    );
    let output = alone.run(&["judge", "approve", "V-1"]);
    succeeded(&output);
    let answer = json(&output);
    let pins = answer["judged"][0]["record"]["artifacts"]
        .as_array()
        .expect("the pins of the approval")
        .clone();
    names
        .iter()
        .map(|name| {
            let pin = pins
                .iter()
                .find(|pin| pin["name"] == name.as_str())
                .unwrap_or_else(|| panic!("a pin of {name}: {answer}"));
            // Nothing beyond the call is held: the text is version 1's.
            assert_eq!(pin["state"], "present", "{pin}");
            pin["hash"].as_str().unwrap().to_owned()
        })
        .collect()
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

/// The file of the record `id`.
fn record_file(project: &Project, id: &str) -> PathBuf {
    project.0.join(format!(".whyshelf/ledger/{id}.json"))
}

/// The ledger of the project written again as a whyshelf of version 1 of js-test's
/// interpretation wrote it: each pin of js-test with no `interpretation` (the first
/// versions are written as no key), and each hash `earlier` maps (the hash this whyshelf
/// makes of a content, to the hash version 1 made of it) as version 1 made it, in the
/// pins of approvals and in declarations of the same meaning.
fn as_written_under_version_1(project: &Project, earlier: &BTreeMap<String, String>) {
    fn swap(hash: &mut Value, earlier: &BTreeMap<String, String>) {
        if let Some(then) = hash.as_str().and_then(|h| earlier.get(h)) {
            *hash = Value::String(then.clone());
        }
    }
    for path in ledger(project).into_keys() {
        let mut record: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        if record["kind"] == "decision" {
            let Some(pins) = record.get_mut("artifacts").and_then(Value::as_array_mut) else {
                continue;
            };
            for pin in pins.iter_mut() {
                if pin["space"] != JS_TEST {
                    continue;
                }
                pin.as_object_mut().unwrap().remove("interpretation");
                swap(&mut pin["hash"], earlier);
            }
        } else if record["kind"] == "same_meaning" {
            if let Some(from) = record["from"].as_array_mut() {
                for hash in from.iter_mut() {
                    swap(hash, earlier);
                }
            }
            swap(&mut record["to"], earlier);
        } else {
            continue;
        }
        fs::write(&path, serde_json::to_string_pretty(&record).unwrap() + "\n").unwrap();
    }
}

/// The shelf of [`shelf`], its four verifications approved under version 1 of
/// js-test's interpretation.
fn approved_under_version_1(name: &str) -> (Project, Approved) {
    let project = shelf(name);
    let approved = approve_all(&project);
    let then = version_1_hashes(
        &format!("{name}-alone"),
        &[("adds an item", ADDS), ("keeps the order", KEEPS)],
    );
    let earlier = BTreeMap::from([
        (approved.now[ADDS_NAME].clone(), then[0].clone()),
        (approved.now[KEEPS_NAME].clone(), then[1].clone()),
    ]);
    // The test that holds the hook and the helper reads otherwise under each version.
    assert_ne!(approved.now[ADDS_NAME], then[0]);
    as_written_under_version_1(&project, &earlier);
    (project, approved)
}

/// The row of `V-<n>` in `get`.
fn row(project: &Project, n: u32) -> Value {
    json(&project.run(&["get", &format!("V-{n}")]))["row"].clone()
}

fn standing(project: &Project, n: u32) -> String {
    row(project, n)["standing"].as_str().unwrap().to_owned()
}

/// The one cause of `V-<n>` not holding.
fn only_cause(project: &Project, n: u32) -> Value {
    let row = row(project, n);
    let causes = row["causes"].as_array().expect("its causes");
    assert_eq!(causes.len(), 1, "V-{n}: {row}");
    causes[0].clone()
}

/// The declaration (and its record of hashes) of `V-<n>` in an answer of
/// `judge reinterpret`.
fn raise_of(answer: &Value, n: u32) -> Value {
    answer["reinterpreted"]
        .as_array()
        .expect("the declarations")
        .iter()
        .find(|one| one["doc"]["id"] == id(n).as_str())
        .unwrap_or_else(|| panic!("V-{n} is raised: {answer}"))
        .clone()
}

/// The text of the id of a record in an answer.
fn id_of(record: &Value) -> String {
    record["id"].as_str().expect("an id").to_owned()
}

/// The hash a raise of an artifact pin comes to.
fn raised_hash(one: &Value) -> String {
    one["raised"][0]["raise"]["hash"]
        .as_str()
        .expect("a hash under this version")
        .to_owned()
}

fn edit(project: &Project, path: &str, from: &str, to: &str) {
    let path = project.0.join(path);
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains(from), "{from}");
    fs::write(path, text.replace(from, to)).unwrap();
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

/// A pause past one millisecond: a record written next is later in the order of the
/// records (its time, then its id) than every record written before.
fn later() {
    std::thread::sleep(Duration::from_millis(5));
}

#[test]
fn a_shelf_approved_under_version_1_is_raised_after_a_dry_run_that_writes_nothing() {
    let (project, approved) = approved_under_version_1("reinterpret-raise");

    // The tests that hold more under version 2 read stale, with the way out.
    let stale = json(&project.run(&["stale"]));
    let stale_ids: BTreeSet<String> = stale["stale"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["row"]["doc"]["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(stale_ids, BTreeSet::from([id(1), id(4)]), "{stale}");
    for (n, name) in [(1, ADDS_NAME), (4, KEEPS_NAME)] {
        let cause = only_cause(&project, n);
        assert_eq!(cause["kind"], "artifact_reinterpreted", "{cause}");
        assert_eq!(cause["artifact"], name, "{cause}");
        assert_eq!(cause["space"], JS_TEST, "{cause}");
        let detail = cause["detail"].as_str().unwrap();
        assert!(detail.contains("whyshelf keeps version 1"), "{detail}");
        assert!(
            detail.contains("`whyshelf judge reinterpret --dry-run`"),
            "{detail}"
        );
    }
    // `check` counts the pins in two.
    let warnings = check_warnings(&project);
    assert!(
        warnings.contains(&"warning: 2 pins hold under a newer interpretation and `judge reinterpret` raises them; 2 more are checked by `judge reinterpret` under the version kept".to_owned()),
        "{warnings:?}"
    );

    // The dry run lists what it would raise, with the records, and writes nothing.
    let before = ledger(&project);
    let output = project.run(&["judge", "reinterpret", "--dry-run"]);
    succeeded(&output);
    let dry = json(&output);
    assert_eq!(ledger(&project), before, "a dry run writes nothing");
    assert_eq!(dry["mode"], "dry_run", "{dry}");
    assert_eq!(dry["kept_stale"], value!([]), "{dry}");
    assert_eq!(dry["reinterpreted"].as_array().unwrap().len(), 4, "{dry}");
    for (n, name) in [(1, ADDS_NAME), (4, KEEPS_NAME)] {
        let one = raise_of(&dry, n);
        assert_eq!(one["approval"], approved.approvals[&n].as_str(), "{one}");
        assert_eq!(
            one["raised"],
            value!([{
                "kind": "artifact",
                "link": "tests",
                "artifact": name,
                "space": JS_TEST,
                "raise": {
                    "why": "same_under_earlier",
                    "version": 1,
                    "hash": approved.now[name],
                },
            }]),
            "{one}"
        );
        let record = &one["record"];
        assert_eq!(record["kind"], "reinterpreted", "{record}");
        assert_eq!(record["pins"][0]["from"]["space"], 1, "{record}");
        assert_eq!(record["pins"][0]["to"]["space"], 2, "{record}");
        let hashes = &one["hashes_record"];
        assert_eq!(hashes["kind"], "reinterpreted_hashes", "{hashes}");
        assert_eq!(hashes["declaration"], record["id"], "{hashes}");
        assert_eq!(hashes["approval"], record["approval"], "{hashes}");
        assert_eq!(hashes["pins"][0]["as"], "now", "{hashes}");
        assert_eq!(
            hashes["pins"][0]["hash"],
            approved.now[name].as_str(),
            "{hashes}"
        );
    }
    for (n, link, name) in [(2, "tests", ALONE_NAME), (3, "present", KEEPS_NAME)] {
        let one = raise_of(&dry, n);
        assert_eq!(
            one["raised"],
            value!([{
                "kind": "artifact",
                "link": link,
                "artifact": name,
                "space": JS_TEST,
                "raise": { "why": "same" },
            }]),
            "{one}"
        );
        let entry = &one["hashes_record"]["pins"][0];
        assert_eq!(entry["as"], "pinned", "{one}");
        assert!(entry.get("hash").is_none(), "{one}");
    }

    // The run that writes raises the same pins, with the pair of records each.
    let written = reinterpret(&project);
    assert_eq!(written["mode"], "written", "{written}");
    assert_eq!(written["kept_stale"], value!([]), "{written}");
    for n in 1..=4 {
        assert_eq!(
            raise_of(&written, n)["raised"],
            raise_of(&dry, n)["raised"],
            "V-{n}"
        );
        let one = raise_of(&written, n);
        for record in [&one["record"], &one["hashes_record"]] {
            assert!(
                record_file(&project, &id_of(record)).exists(),
                "V-{n}: {record}"
            );
        }
    }
    assert_eq!(ledger(&project).len(), before.len() + 8);

    // Clean for them: stale, status, check, diff; nothing to declare the same.
    let stale = project.run(&["stale", "--exit-code"]);
    assert_eq!(
        stale.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&stale.stdout)
    );
    assert_eq!(json(&stale)["stale"], value!([]));
    let status = json(&project.run(&["status"]));
    let docs = status["docs"].as_array().unwrap();
    assert_eq!(docs.len(), 4, "{status}");
    for doc in docs {
        assert_eq!(doc["standing"], "fresh", "{doc}");
    }
    let warnings = check_warnings(&project);
    assert!(
        !warnings
            .iter()
            .any(|line| line.contains("judge reinterpret")),
        "{warnings:?}"
    );
    let diff = json(&project.run(&["diff", "V-1"]));
    let item = diff["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["item"]["role"] == "artifact")
        .unwrap_or_else(|| panic!("an artifact: {diff}"))
        .clone();
    assert_eq!(item["changed"], false, "{diff}");
    let before = ledger(&project);
    let same = project.run(&[
        "judge",
        "same",
        "--artifact",
        ADDS_NAME,
        "--reason",
        "the same check",
    ]);
    assert_ne!(same.status.code(), Some(0));
    let messages = json(&same)["messages"].to_string();
    assert!(messages.contains("nothing to declare"), "{messages}");
    assert_eq!(ledger(&project), before, "nothing is written");

    // Nothing more to raise: nothing is written.
    let again = reinterpret(&project);
    assert_eq!(again["reinterpreted"], value!([]), "{again}");
    assert_eq!(again["kept_stale"], value!([]), "{again}");
    assert_eq!(ledger(&project), before, "nothing is written");
}

#[test]
fn a_test_edited_since_the_approval_stays_stale_and_one_whose_helper_alone_changed_is_raised() {
    let (project, approved) = approved_under_version_1("reinterpret-kept");
    // Its own text, which version 1 read.
    edit(&project, CART, "toEqual([1, 2])", "toEqual([1, 2, 3])");
    // The helper, which version 1 did not read.
    edit(&project, HELPERS, "return [1, 2];", "return [2, 1];");

    let answer = reinterpret(&project);
    assert_eq!(
        answer["kept_stale"],
        value!([{
            "why": "earlier_differs",
            "approval": approved.approvals[&4],
            "doc": answer["kept_stale"][0]["doc"],
            "link": "tests",
            "artifact": KEEPS_NAME,
            "space": JS_TEST,
            "from": { "space": 1, "comparison": 1 },
        }]),
        "{answer}"
    );
    assert_eq!(answer["kept_stale"][0]["doc"]["id"], id(4).as_str());
    assert!(
        !answer["reinterpreted"]
            .as_array()
            .unwrap()
            .iter()
            .any(|one| one["doc"]["id"] == id(4).as_str()),
        "{answer}"
    );
    // The helper changed is taken in, unseen: the hash under this version is of it.
    let adds = raise_of(&answer, 1);
    assert_eq!(adds["raised"][0]["raise"]["why"], "same_under_earlier");
    let raised = raised_hash(&adds);
    assert_ne!(raised, approved.now[ADDS_NAME]);

    assert_eq!(standing(&project, 1), "fresh");
    let cause = only_cause(&project, 4);
    assert_eq!(cause["kind"], "artifact_reinterpreted", "{cause}");
    assert_eq!(cause["artifact"], KEEPS_NAME, "{cause}");

    // The helper changed again: the test that loads it is stale, from the hash raised.
    edit(&project, HELPERS, "return [2, 1];", "return [3];");
    let cause = only_cause(&project, 1);
    assert_eq!(cause["kind"], "artifact_changed", "{cause}");
    assert_eq!(cause["artifact"], ADDS_NAME, "{cause}");
    let detail = cause["detail"].as_str().unwrap();
    assert!(detail.contains(&format!("({raised} -> ")), "{detail}");
    // A test that does not load it, and a pin of presence, hold.
    assert_eq!(standing(&project, 2), "fresh");
    assert_eq!(standing(&project, 3), "fresh");
}

#[test]
fn once_raised_an_edit_of_the_test_is_a_change_of_the_artifact() {
    let (project, _) = approved_under_version_1("reinterpret-then-edit");
    reinterpret(&project);
    assert_eq!(standing(&project, 1), "fresh");

    edit(&project, CART, "toBe(2)", "toBe(3)");
    let cause = only_cause(&project, 1);
    assert_eq!(cause["kind"], "artifact_changed", "{cause}");
    assert_eq!(cause["artifact"], ADDS_NAME, "{cause}");
}

#[test]
fn a_pin_fresh_under_version_1_by_a_declaration_of_the_same_meaning_is_raised_through_it() {
    let project = shelf("reinterpret-same-meaning");
    let approved = approve_all(&project);
    // Edited, and declared to keep the meaning: fresh again.
    edit(&project, CART, "toBe(2)", "toBe(1 + 1)");
    assert_eq!(only_cause(&project, 1)["kind"], "artifact_changed");
    let output = project.run(&[
        "judge",
        "same",
        "--artifact",
        ADDS_NAME,
        "--reason",
        "the same count, written otherwise",
    ]);
    succeeded(&output);
    let declared = json(&output)["declared"][0]["record"].clone();
    assert_eq!(
        declared["from"],
        value!([approved.now[ADDS_NAME]]),
        "{declared}"
    );
    let edited_now = declared["to"].as_str().unwrap().to_owned();
    assert_eq!(standing(&project, 1), "fresh");

    // The same shelf as version 1 wrote it: the approval and the declaration of the
    // same meaning with version 1's hashes.
    let edited = ADDS.replace("toBe(2)", "toBe(1 + 1)");
    let then = version_1_hashes(
        "reinterpret-same-meaning-alone",
        &[
            ("adds an item", ADDS),
            ("adds an item", edited.as_str()),
            ("keeps the order", KEEPS),
        ],
    );
    as_written_under_version_1(
        &project,
        &BTreeMap::from([
            (approved.now[ADDS_NAME].clone(), then[0].clone()),
            (edited_now.clone(), then[1].clone()),
            (approved.now[KEEPS_NAME].clone(), then[2].clone()),
        ]),
    );
    assert_eq!(only_cause(&project, 1)["kind"], "artifact_reinterpreted");

    let answer = reinterpret(&project);
    assert_eq!(
        raise_of(&answer, 1)["raised"],
        value!([{
            "kind": "artifact",
            "link": "tests",
            "artifact": ADDS_NAME,
            "space": JS_TEST,
            "raise": {
                "why": "kept_meaning_under_earlier",
                "version": 1,
                "hash": edited_now,
                "declared": [declared["id"]],
            },
        }]),
        "{answer}"
    );
    assert_eq!(standing(&project, 1), "fresh");
}

#[test]
fn a_declaration_whose_record_of_hashes_is_lost_is_warned_by_check_until_a_new_pair_settles_it() {
    let (project, approved) = approved_under_version_1("reinterpret-declaration-alone");
    let first = raise_of(&reinterpret(&project), 1);
    let declaration = id_of(&first["record"]);
    fs::remove_file(record_file(&project, &id_of(&first["hashes_record"]))).unwrap();

    // The step does not apply: the pin reads as of version 1, and check warns (and
    // passes).
    let incomplete = format!(
        "in the approval {} is not whole: run `judge reinterpret`",
        approved.approvals[&1]
    );
    let warnings = check_warnings(&project);
    assert!(
        warnings
            .iter()
            .any(|line| line.starts_with("warning: the raise of ")
                && line.contains(ADDS_NAME)
                && line.contains(&incomplete)),
        "{warnings:?}"
    );
    assert_eq!(only_cause(&project, 1)["kind"], "artifact_reinterpreted");

    // A new pair applies; the lone declaration is settled.
    later();
    let answer = reinterpret(&project);
    assert_eq!(
        answer["reinterpreted"].as_array().unwrap().len(),
        1,
        "{answer}"
    );
    let second = raise_of(&answer, 1);
    assert_eq!(standing(&project, 1), "fresh");
    let warnings = check_warnings(&project);
    assert!(
        !warnings.iter().any(|line| line.contains("is not whole")),
        "{warnings:?}"
    );
    let got = json(&project.run(&["get", "V-1"]));
    assert_eq!(
        got["settled"],
        value!([{
            "how": "superseded",
            "record": declaration,
            "by": id_of(&second["record"]),
        }]),
        "{got}"
    );
    let approved_view = json(&project.run(&["get", "V-1", "--approved"]));
    assert!(approved_view.get("settled").is_none(), "{approved_view}");
}

#[test]
fn a_record_of_hashes_whose_declaration_is_lost_is_unused_until_a_new_pair_applies() {
    let (project, _) = approved_under_version_1("reinterpret-hashes-alone");
    let first = raise_of(&reinterpret(&project), 1);
    let hashes = id_of(&first["hashes_record"]);
    fs::remove_file(record_file(&project, &id_of(&first["record"]))).unwrap();

    // Nothing applies: the pin reads as of version 1; get tells the record unused, and
    // check has nothing to warn of.
    assert_eq!(only_cause(&project, 1)["kind"], "artifact_reinterpreted");
    let got = json(&project.run(&["get", "V-1"]));
    assert_eq!(
        got["settled"],
        value!([{ "how": "unused", "record": hashes }]),
        "{got}"
    );
    let warnings = check_warnings(&project);
    assert!(
        !warnings.iter().any(|line| line.contains("is not whole")),
        "{warnings:?}"
    );

    later();
    let answer = reinterpret(&project);
    assert_eq!(
        answer["reinterpreted"].as_array().unwrap().len(),
        1,
        "{answer}"
    );
    assert_eq!(standing(&project, 1), "fresh");
}

#[test]
fn two_branches_that_raised_one_pin_are_merged_and_the_later_raise_applies() {
    let (project, _) = approved_under_version_1("reinterpret-merged");
    let base = ledger(&project);

    // One branch changes the helper and raises.
    edit(&project, HELPERS, "return [1, 2];", "return [1, 2, 3];");
    let first = raise_of(&reinterpret(&project), 1);
    let first_records: BTreeMap<PathBuf, Vec<u8>> = ledger(&project)
        .into_iter()
        .filter(|(path, _)| !base.contains_key(path))
        .collect();
    assert!(!first_records.is_empty());
    for path in first_records.keys() {
        fs::remove_file(path).unwrap();
    }

    // The other, from the same base, changes it otherwise and raises, later.
    later();
    edit(&project, HELPERS, "return [1, 2, 3];", "return [3, 2, 1];");
    let second = raise_of(&reinterpret(&project), 1);

    // Merged: the records of both branches, and the helper as the first one left it.
    for (path, bytes) in &first_records {
        fs::write(path, bytes).unwrap();
    }
    edit(&project, HELPERS, "return [3, 2, 1];", "return [1, 2, 3];");

    let (first_hash, second_hash) = (raised_hash(&first), raised_hash(&second));
    assert_ne!(first_hash, second_hash);
    let cause = only_cause(&project, 1);
    assert_eq!(cause["kind"], "artifact_changed", "{cause}");
    let detail = cause["detail"].as_str().unwrap();
    assert!(
        detail.contains(&format!("({second_hash} -> {first_hash})")),
        "{detail}"
    );
    let got = json(&project.run(&["get", "V-1"]));
    assert_eq!(
        got["settled"],
        value!([{
            "how": "superseded",
            "record": id_of(&first["record"]),
            "by": id_of(&second["record"]),
        }]),
        "{got}"
    );
    let approved_view = json(&project.run(&["get", "V-1", "--approved"]));
    assert!(approved_view.get("settled").is_none(), "{approved_view}");
}
