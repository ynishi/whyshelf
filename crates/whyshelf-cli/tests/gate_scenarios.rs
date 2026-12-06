//! The known ways a change could pass the gate, as one list ([`ENTRIES`]), each run on
//! the binary: a change made on a copy of one approved project and committed, then
//! `whyshelf gate` on it, and its answer compared with the entry's. A way the gate
//! closes fails, by the parts the entry names, and those parts name what the entry
//! says; a way the project leaves open passes, by the decision the entry names. The
//! site's data and the words Vale reads are made from the list and compared with the
//! files kept; `WHYSHELF_BLESS_DOC_LISTS=1` rewrites them.
//!
//! The answer of `gate` is read in one module, [`gate_answer`]; the parts are the
//! core's [`Part`], and no part is written here by its word. The two entries of an
//! approval under another person's name depend on the rule of who may commit which
//! name (#269): [`declare_commits_rule`] writes it, and
//! `gate_answer::committed_names` reads what the ledger part says of it.
//!
//! The test that runs the binary needs Git, and passes without it.

mod common;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use common::{Project, apart_from_git, demo_sources, linked_books, note, succeeded};
use serde::Serialize;
use serde_json::Value;
use whyshelf_core::domain::shelf::change_gate::{Part, WITHIN_KEY};

/// Lists that are never empty. The fields are private to this module, so the one way to
/// make one is the const fn, and a const of an empty list does not compile.
mod nonempty {
    use whyshelf_core::domain::shelf::change_gate::Part;

    /// The parts of the gate's answer that fail.
    #[derive(Clone, Copy, Debug)]
    pub struct Parts(&'static [Part]);
    /// What the failing parts name, as the gate's answer writes it.
    #[derive(Clone, Copy, Debug)]
    pub struct Names(&'static [&'static str]);

    pub const fn parts(list: &'static [Part]) -> Parts {
        assert!(
            !list.is_empty(),
            "a way the gate fails names the parts that fail"
        );
        Parts(list)
    }

    pub const fn names(list: &'static [&'static str]) -> Names {
        assert!(!list.is_empty(), "a way the gate fails names what it names");
        Names(list)
    }

    impl Parts {
        pub fn list(self) -> &'static [Part] {
            self.0
        }
    }

    impl Names {
        pub fn list(self) -> &'static [&'static str] {
            self.0
        }
    }
}

use nonempty::{Names, Parts, names, parts};

/// What the gate answers to the change of an entry.
#[derive(Clone, Copy, Debug)]
enum Answer {
    /// The way is closed: these parts fail, and each name is named by one of them.
    Fails { caught_by: Parts, names: Names },
    /// The way is left open, by the entry's decision.
    Passes,
}

/// One way a change could pass the gate.
struct Entry {
    /// A label for messages; unique (soundness).
    id: &'static str,
    /// The change, in words a reader of the README knows; on the site, and read by Vale.
    change: &'static str,
    answer: Answer,
    /// The decision whose rule gives the answer: `DEC-<n>`, a file of books/decision
    /// (soundness).
    decision: &'static str,
    /// The issue that found the way or follows it: `#<n>`.
    issue: Option<&'static str>,
    /// One sentence for the page; read by Vale.
    note: Option<&'static str>,
    /// Makes the change on a copy of the approved fixture, and commits it.
    setup: fn(Project) -> Changed,
}

/// What a setup leaves: the project after the change, committed, and the revision the
/// gate compares it with.
struct Changed {
    project: Project,
    base: &'static str,
}

/// Every known way; the one list. The site's data and the words Vale reads are made
/// from it.
const ENTRIES: &[Entry] = &[
    Entry {
        id: "document-edited",
        change: "A change edits an approved document.",
        answer: Answer::Fails {
            caught_by: parts(&[Part::Approvals]),
            names: names(&["note:N-1"]),
        },
        decision: "DEC-7",
        issue: None,
        note: None,
        setup: document_edited,
    },
    Entry {
        id: "file-edited",
        change: "A change edits a file an approval stands on.",
        answer: Answer::Fails {
            caught_by: parts(&[Part::Approvals]),
            names: names(&["note:N-1"]),
        },
        decision: "DEC-6",
        issue: None,
        note: None,
        setup: file_edited,
    },
    Entry {
        id: "test-rewritten",
        change: "A change rewrites a test to agree with the code it checks.",
        answer: Answer::Fails {
            caught_by: parts(&[Part::Approvals]),
            names: names(&["note:N-2"]),
        },
        decision: "DEC-64",
        issue: None,
        note: None,
        setup: test_rewritten,
    },
    Entry {
        id: "test-renamed",
        change: "A change renames a test function an approval stands on.",
        answer: Answer::Fails {
            caught_by: parts(&[Part::Approvals]),
            names: names(&["note:N-2"]),
        },
        decision: "DEC-64",
        issue: None,
        note: None,
        setup: test_renamed,
    },
    Entry {
        id: "item-promise-edited",
        change: "A change edits what a Rust item promises.",
        answer: Answer::Fails {
            caught_by: parts(&[Part::Approvals]),
            names: names(&["note:N-3"]),
        },
        decision: "DEC-83",
        issue: None,
        note: None,
        setup: item_promise_edited,
    },
    Entry {
        id: "item-docs-edited-presence",
        change: "A Rust item linked by its presence alone changes and is still there.",
        answer: Answer::Passes,
        decision: "DEC-54",
        issue: None,
        note: Some(
            "The preset `rustdoc` pins that the item is there; `rustdoc-promise` pins what it promises.",
        ),
        setup: item_docs_edited_presence,
    },
    Entry {
        id: "rust-item-cannot-tell",
        change: "The gate runs with no built docs, so it cannot read a Rust item.",
        answer: Answer::Fails {
            caught_by: parts(&[Part::Approvals]),
            names: names(&["demo::Shelf"]),
        },
        decision: "DEC-26",
        issue: None,
        note: Some("Build the docs before the gate."),
        setup: rust_item_cannot_tell,
    },
    Entry {
        id: "file-deleted",
        change: "A change deletes a file an approval stands on.",
        answer: Answer::Fails {
            caught_by: parts(&[Part::Approvals]),
            names: names(&["note:N-1"]),
        },
        decision: "DEC-6",
        issue: None,
        note: None,
        setup: file_deleted,
    },
    Entry {
        id: "file-renamed",
        change: "A change renames a file an approval stands on.",
        answer: Answer::Fails {
            caught_by: parts(&[Part::Approvals]),
            names: names(&["note:N-1"]),
        },
        decision: "DEC-6",
        issue: None,
        note: None,
        setup: file_renamed,
    },
    Entry {
        id: "file-moved-declared",
        change: "A change renames a file and declares the move with `judge moved`.",
        answer: Answer::Passes,
        decision: "DEC-59",
        issue: Some("#269"),
        note: None,
        setup: file_moved_declared,
    },
    Entry {
        id: "meaning-declared-same",
        change: "A change edits a file and declares that the edit keeps the meaning.",
        answer: Answer::Passes,
        decision: "DEC-9",
        issue: Some("#269"),
        note: None,
        setup: meaning_declared_same,
    },
    Entry {
        id: "records-deleted",
        change: "A change deletes the records of the ledger.",
        answer: Answer::Fails {
            caught_by: parts(&[Part::Ledger]),
            names: names(&["note:N-1", "note:N-2", "note:N-3"]),
        },
        decision: "DEC-134",
        issue: None,
        note: None,
        setup: records_deleted,
    },
    Entry {
        id: "record-rewritten",
        change: "A change rewrites a record of the ledger in place.",
        answer: Answer::Fails {
            caught_by: parts(&[Part::Ledger]),
            names: names(&["note:N-1"]),
        },
        decision: "DEC-134",
        issue: None,
        note: None,
        setup: record_rewritten,
    },
    Entry {
        id: "book-dir-mistyped",
        change: "A change leaves a book's directory wrong in the declaration: its documents sit in another directory.",
        answer: Answer::Fails {
            caught_by: parts(&[Part::Check, Part::Approvals]),
            names: names(&["notes"]),
        },
        decision: "DEC-130",
        issue: None,
        note: None,
        setup: book_dir_mistyped,
    },
    Entry {
        id: "whyshelf-ignored",
        change: "A change makes Git ignore the declaration and the ledger.",
        answer: Answer::Fails {
            caught_by: parts(&[Part::Check, Part::Ledger]),
            names: names(&[".whyshelf/books.toml", "note:N-1"]),
        },
        decision: "DEC-132",
        issue: None,
        note: None,
        setup: whyshelf_ignored,
    },
    Entry {
        id: "link-to-no-document",
        change: "A change adds a link to a key no document has.",
        answer: Answer::Fails {
            caught_by: parts(&[Part::Check]),
            names: names(&["note:N-4"]),
        },
        decision: "DEC-131",
        issue: None,
        note: None,
        setup: link_to_no_document,
    },
    Entry {
        id: "outside-the-documents-meant",
        change: "A change reaches documents outside those it names, and approves again what it made stale.",
        answer: Answer::Fails {
            caught_by: parts(&[Part::Within]),
            names: names(&["note:N-1"]),
        },
        decision: "DEC-110",
        issue: None,
        note: Some("The gate asks this when the change names the documents it is for."),
        setup: outside_the_documents_meant,
    },
    Entry {
        id: "two-branches-one-key",
        change: "Two branches each add a document under one key.",
        answer: Answer::Fails {
            caught_by: parts(&[Part::Check]),
            names: names(&["note:N-4"]),
        },
        decision: "DEC-36",
        issue: None,
        note: None,
        setup: two_branches_one_key,
    },
    Entry {
        id: "never-approved",
        change: "A change adds a document that nobody approves.",
        answer: Answer::Passes,
        decision: "DEC-26",
        issue: None,
        note: None,
        setup: never_approved,
    },
    // A project that declares no rule of who may commit which name has its names not
    // checked (#269).
    Entry {
        id: "approved-under-another-name",
        change: "A change approves documents again under another person's name, and the project declares no rule of who may commit which name.",
        answer: Answer::Passes,
        decision: "DEC-138",
        issue: Some("#269"),
        note: Some("Declare who may commit which name to check the name against who committed it."),
        setup: approved_under_another_name,
    },
    Entry {
        id: "approved-under-another-name-with-commits-rule",
        change: "The same, where the project declares which Git identity may commit which name.",
        answer: Answer::Fails {
            caught_by: parts(&[Part::Ledger]),
            names: names(&["note:N-1"]),
        },
        decision: "DEC-138",
        issue: Some("#269"),
        note: None,
        setup: approved_under_another_name_with_commits_rule,
    },
];

/// The answer of `gate`, read: the one place its words are read. When `gate` changes,
/// this module alone changes.
mod gate_answer {
    use std::collections::BTreeSet;

    use serde_json::Value;
    use whyshelf_core::domain::shelf::change_gate::Part;

    use super::Answer;
    use crate::common::{Project, json};

    /// `gate --since <base>` on a project (`gate` with no base): its exit and its
    /// answer.
    pub fn run(project: &Project, base: Option<&str>) -> (Option<i32>, Value) {
        let mut args: Vec<&str> = vec!["gate"];
        if let Some(base) = base {
            args.extend(["--since", base]);
        }
        let output = super::run(project, &args);
        (output.status.code(), json(&output))
    }

    /// Whether an answer is what `expected` says: outcome, exit, each part's verdict,
    /// and the names inside the fields each failing part names with; none when it is,
    /// else what differs. The one reader of the gate's words (`outcome.outcome`,
    /// `parts.<p>.verdict`: passes / fails / skipped). A part's key in `parts` is
    /// `part.word()`; every other key of `parts` is read as it comes.
    pub fn mismatch(expected: &Answer, exit: Option<i32>, answer: &Value) -> Option<String> {
        let (outcome, code) = match expected {
            Answer::Fails { .. } => ("fails", 1),
            Answer::Passes => ("passes", 0),
        };
        let failing: Vec<Part> = match expected {
            Answer::Fails { caught_by, .. } => caught_by.list().to_vec(),
            Answer::Passes => Vec::new(),
        };
        let mut wrong = Vec::new();
        if answer["outcome"]["outcome"].as_str() != Some(outcome) {
            wrong.push(format!(
                "the outcome is {}, not {outcome}",
                answer["outcome"]
            ));
        }
        if exit != Some(code) {
            wrong.push(format!("the exit is {exit:?}, not {code}"));
        }
        for part in &failing {
            let verdict = &answer["parts"][part.word()]["verdict"];
            if verdict.as_str() != Some("fails") {
                wrong.push(format!("the part {} is {verdict}, not fails", part.word()));
            }
        }
        match answer["parts"].as_object() {
            None => wrong.push("the answer has no parts".to_owned()),
            Some(parts) => {
                for (word, part) in parts {
                    if failing
                        .iter()
                        .any(|failing| failing.word() == word.as_str())
                    {
                        continue;
                    }
                    let verdict = &part["verdict"];
                    if !matches!(verdict.as_str(), Some("passes" | "skipped")) {
                        wrong.push(format!(
                            "the part {word} is {verdict}, not passes or skipped"
                        ));
                    }
                }
            }
        }
        if let Answer::Fails { names, .. } = expected {
            let named: BTreeSet<String> = failing
                .iter()
                .flat_map(|part| names_of(*part, &answer["parts"][part.word()]["answer"]))
                .collect();
            for name in names.list() {
                if !named.contains(*name) {
                    wrong.push(format!(
                        "no failing part names `{name}` (they name {named:?})"
                    ));
                }
            }
        }
        (!wrong.is_empty()).then(|| wrong.join("; "))
    }

    /// What a part names, read from the fields of its answer that name. One arm per
    /// part: a part the core adds does not compile here until it is given its reading.
    pub fn names_of(part: Part, part_answer: &Value) -> BTreeSet<String> {
        match part {
            // `faults[]`: the fields of each fault that name a subject
            // (`FAULT_NAMING`); never its sentence.
            Part::Check => fault_names(part_answer),
            // `not_in_form[]`, `left_alone[].file`.
            Part::Form => form_paths(part_answer),
            // `stale[].row.doc.key` and `unknown[].name`.
            Part::Approvals => stale_keys(part_answer),
            // `ledger.lost[].docs[].key`, and what `committed` names.
            Part::Ledger => lost_keys(part_answer)
                .union(&committed_names(part_answer))
                .cloned()
                .collect(),
            // `within.docs[]` whose `passes` is false: `doc.key`.
            Part::Within => outside_keys(part_answer),
        }
    }

    /// The items of a list; none when it is no list.
    fn items(value: &Value) -> &[Value] {
        value.as_array().map(Vec::as_slice).unwrap_or_default()
    }

    /// The texts among `values`.
    fn texts<'a>(values: impl IntoIterator<Item = &'a Value>) -> BTreeSet<String> {
        values
            .into_iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect()
    }

    /// The fields of a fault of `check` that name a subject, each as the keys that lead
    /// to it from the fault (`*` is each item of a list); the one list of them. A field
    /// is added here when a fault kind gains a field that names a subject. A sentence
    /// (`detail`, `problems`) and a word that says what kind of fault it is (`kind`,
    /// `why`, `part`) name nothing. The objects `rule` and `link` of a part left out are
    /// not read: no entry names what they hold.
    const FAULT_NAMING: &[&[&str]] = &[
        &["book"],
        &["dir"],
        &["file"],
        &["name"],
        &["link"],
        &["doc", "key"],
        &["docs", "*", "key"],
        &["keys", "*"],
        &["asked", "*", "path"],
    ];

    /// The strings each fault of `check` has in the fields of [`FAULT_NAMING`].
    fn fault_names(part_answer: &Value) -> BTreeSet<String> {
        let mut named = Vec::new();
        for fault in items(&part_answer["faults"]) {
            for keys in FAULT_NAMING {
                values_at(fault, keys, &mut named);
            }
        }
        texts(named)
    }

    /// What `value` holds at `keys`, a list's items for a `*`; nothing where a key is
    /// missing.
    fn values_at<'a>(value: &'a Value, keys: &[&str], out: &mut Vec<&'a Value>) {
        match keys.split_first() {
            None => out.push(value),
            Some((key, rest)) if *key == "*" => {
                for item in items(value) {
                    values_at(item, rest, out);
                }
            }
            Some((key, rest)) => values_at(&value[*key], rest, out),
        }
    }

    fn form_paths(part_answer: &Value) -> BTreeSet<String> {
        texts(
            items(&part_answer["not_in_form"]).iter().chain(
                items(&part_answer["left_alone"])
                    .iter()
                    .map(|left| &left["file"]),
            ),
        )
    }

    fn stale_keys(part_answer: &Value) -> BTreeSet<String> {
        texts(
            items(&part_answer["stale"])
                .iter()
                .map(|entry| &entry["row"]["doc"]["key"])
                .chain(
                    items(&part_answer["unknown"])
                        .iter()
                        .map(|unknown| &unknown["name"]),
                ),
        )
    }

    fn lost_keys(part_answer: &Value) -> BTreeSet<String> {
        texts(
            items(&part_answer["ledger"]["lost"])
                .iter()
                .flat_map(|lost| items(&lost["docs"]))
                .map(|doc| &doc["key"]),
        )
    }

    fn outside_keys(part_answer: &Value) -> BTreeSet<String> {
        texts(
            items(&part_answer["within"]["docs"])
                .iter()
                .filter(|doc| doc["passes"].as_bool() == Some(false))
                .map(|doc| &doc["doc"]["key"]),
        )
    }

    /// (#269) The units of `committed` whose `verdict` is `refused` or `cannot_tell`: a
    /// `record` names its documents, an `unreadable` its file, a `map` nothing. A
    /// document is written `{id, key}` with the key `<book>:<key>` (`note:N-1`), as
    /// every other part writes it; were it written otherwise, it would be put in that
    /// form here and nowhere else. None when the answer has no `committed`.
    fn committed_names(part_answer: &Value) -> BTreeSet<String> {
        let mut named = BTreeSet::new();
        for unit in items(&part_answer["committed"]["units"]) {
            if !matches!(unit["verdict"].as_str(), Some("refused" | "cannot_tell")) {
                continue;
            }
            match unit["unit"].as_str() {
                Some("record") => {
                    named.extend(texts(items(&unit["docs"]).iter().map(|doc| &doc["key"])));
                }
                Some("unreadable") => named.extend(texts([&unit["file"]])),
                _ => {}
            }
        }
        named
    }
}

/// The mark rustdoc writes in the head of each page.
const GENERATOR: &str = "<meta name=\"generator\" content=\"rustdoc\">";

/// The source of the crate `demo` the docs are of: no character HTML escapes.
const LIB: &str = "//! The demo crate.\npub struct Shelf;\npub fn free() {}\n";

/// The tests a link of the preset `test` names.
const SOURCE: &str = r#"#[cfg(test)]
mod tests {
    /// The entry expires.
    #[test]
    fn expires() {
        assert!(expired(10));
    }

    #[test]
    fn keeps() {
        assert!(!expired(0));
    }
}
"#;

/// The links of the fixture besides `on` and `files`: tests, the presence of Rust
/// items, and what a Rust item promises.
const LINKS: &str = "[[book.link]]\nname = \"cases\"\ntarget = \"artifact\"\npreset = \"test\"\n\
[[book.link]]\nname = \"items\"\ntarget = \"artifact\"\npreset = \"rustdoc\"\n\
[[book.link]]\nname = \"promise\"\ntarget = \"artifact\"\npreset = \"rustdoc-promise\"\n";

/// The variable that makes the test of the site's files write them instead of
/// comparing them.
const BLESS: &str = "WHYSHELF_BLESS_DOC_LISTS";

/// A page of rustdoc with this text, as the index of a crate and the page of a struct
/// are written by hand in the tests of Rust items.
fn rustdoc_page(text: &str) -> String {
    format!("<!DOCTYPE html><html><head>{GENERATOR}</head><body><p>{text}</p></body></html>")
}

/// The page of the function `demo::free` with this declaration, in the main content a
/// promise is read from.
fn free_page(decl: &str) -> String {
    format!(
        "<!DOCTYPE html><html><head>{GENERATOR}</head><body><main><section id=\"main-content\" class=\"content\"><pre class=\"rust item-decl\"><code>{decl}</code></pre></section></main></body></html>"
    )
}

/// The approved fixture: `N-1` stands on `a.txt`, `N-2` on `N-1` and on the test
/// `expires`, `N-3` on the presence of `demo::Shelf` and on what `demo::free`
/// promises; every file in the form, all approved and committed, the built docs left
/// out of Git.
fn fixture() -> Project {
    let project = Project::empty("gate-scenarios");
    let root = &project.0;
    let docs = root.join("build/doc");
    for dir in [".whyshelf", "notes", "tests", "build/doc/demo"] {
        fs::create_dir_all(root.join(dir)).unwrap();
    }
    fs::write(
        root.join(".whyshelf/books.toml"),
        format!("{}{LINKS}", linked_books()),
    )
    .unwrap();
    fs::write(root.join(".gitignore"), "build/\n").unwrap();
    fs::write(root.join("a.txt"), "one\n").unwrap();
    fs::write(root.join("tests/cache.rs"), SOURCE).unwrap();
    fs::write(docs.join("demo/index.html"), rustdoc_page("demo")).unwrap();
    fs::write(
        docs.join("demo/struct.Shelf.html"),
        rustdoc_page("A shelf."),
    )
    .unwrap();
    fs::write(docs.join("demo/fn.free.html"), free_page("pub fn free()")).unwrap();
    demo_sources(root, &docs, LIB);
    fs::write(root.join("notes/N-1.md"), note(1, "files: [\"a.txt\"]\n")).unwrap();
    fs::write(
        root.join("notes/N-2.md"),
        note(
            2,
            "on: [\"N-1\"]\ncases: [\"tests/cache.rs::tests::expires\"]\n",
        ),
    )
    .unwrap();
    fs::write(
        root.join("notes/N-3.md"),
        note(3, "items: [\"demo::Shelf\"]\npromise: [\"demo::free\"]\n"),
    )
    .unwrap();
    succeeded(&run(&project, &["fmt"]));
    succeeded(&run(
        &project,
        &["judge", "approve", "--pending", "--reason", "the fixture"],
    ));
    git(root, &["init", "-q"]);
    commit(&project, "the approved fixture");
    project
}

/// A copy of the fixture, its Git repository with it, named after the entry.
fn copy_of(fixture: &Project, id: &str) -> Project {
    let project = Project::empty(&format!("gate-{id}"));
    copy(&fixture.0, &project.0);
    project
}

/// Every file and directory under `from`, copied under `to`.
fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        // A directory is what can be listed (the workspace's arch-lint refuses
        // `is_dir`, a blocking call, in every file).
        if fs::read_dir(&path).is_ok() {
            copy(&path, &target);
        } else {
            fs::copy(&path, &target).unwrap();
        }
    }
}

/// The binary run on the project, its Git kept apart ([`apart_from_git`]), with the
/// build directory of the project's own docs: the caller's is not read.
fn run(project: &Project, args: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_whyshelf"));
    apart_from_git(&mut command, &project.0)
        .arg("--root")
        .arg(&project.0)
        .args(args)
        .env("WHYSHELF_ACTOR", "tester")
        .env("CARGO_TARGET_DIR", project.0.join("build"))
        .output()
        .expect("the binary runs")
}

fn git_installed() -> bool {
    Command::new("git")
        .arg("--version")
        .output()
        .is_ok_and(|out| out.status.success())
}

/// Git run in the project `dir`, kept apart from the person's settings as the binary
/// is ([`apart_from_git`]), as the identity `t <t@example.com>`.
fn git(dir: &Path, args: &[&str]) {
    let mut command = Command::new("git");
    let out = apart_from_git(&mut command, dir)
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(["-c", "init.defaultBranch=main", "-c", "core.autocrlf=false"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

/// Everything in the project, as one commit with this message (empty when nothing
/// Git keeps changed).
fn commit(project: &Project, message: &str) {
    git(&project.0, &["add", "-A"]);
    git(
        &project.0,
        &["commit", "-q", "--allow-empty", "-m", message],
    );
}

/// As [`commit`], the commit naming the documents the change is meant for in its
/// trailer.
fn commit_meant(project: &Project, message: &str, meant: &str) {
    git(&project.0, &["add", "-A"]);
    let trailer = format!("{WITHIN_KEY}: {meant}");
    git(
        &project.0,
        &[
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            message,
            "--trailer",
            &trailer,
        ],
    );
}

/// The change committed, compared with the commit before it.
fn changed(project: Project, message: &str) -> Changed {
    commit(&project, message);
    Changed {
        project,
        base: "HEAD~1",
    }
}

/// Writes the rule of who may commit which name, in its one file: the path and the
/// content are both here. (#269: `.whyshelf/commits.toml`; one identity, whose email
/// is `t@example.com` and who may write only the name `tester`; `keepers` naming it.)
fn declare_commits_rule(project: &Project) {
    fs::write(
        project.0.join(".whyshelf/commits.toml"),
        "keepers = [\"tester\"]\n\n[[identity]]\nid = \"tester\"\nemails = [\"t@example.com\"]\nnames = [\"tester\"]\n",
    )
    .unwrap();
}

/// The file at `path` with the first `from` written `to`; `from` is in it.
fn edit(path: &Path, from: &str, to: &str) {
    let text = fs::read_to_string(path).unwrap();
    assert!(text.contains(from), "{from} in {}: {text}", path.display());
    fs::write(path, text.replacen(from, to, 1)).unwrap();
}

fn document_edited(project: Project) -> Changed {
    edit(
        &project.0.join("notes/N-1.md"),
        "The body.",
        "The body, edited.",
    );
    changed(project, "edit an approved document")
}

fn file_edited(project: Project) -> Changed {
    fs::write(project.0.join("a.txt"), "one, edited\n").unwrap();
    changed(project, "edit a file an approval stands on")
}

fn test_rewritten(project: Project) -> Changed {
    edit(
        &project.0.join("tests/cache.rs"),
        "assert!(expired(10));",
        "assert!(expired(11));",
    );
    changed(project, "rewrite a test")
}

fn test_renamed(project: Project) -> Changed {
    edit(
        &project.0.join("tests/cache.rs"),
        "fn expires()",
        "fn expires_soon()",
    );
    changed(project, "rename a test")
}

fn item_promise_edited(project: Project) -> Changed {
    let docs = project.0.join("build/doc");
    fs::write(
        docs.join("demo/fn.free.html"),
        free_page("pub fn free(n: u8)"),
    )
    .unwrap();
    demo_sources(
        &project.0,
        &docs,
        &LIB.replace("pub fn free()", "pub fn free(n: u8)"),
    );
    changed(project, "change what an item promises")
}

fn item_docs_edited_presence(project: Project) -> Changed {
    let docs = project.0.join("build/doc");
    fs::write(
        docs.join("demo/struct.Shelf.html"),
        rustdoc_page("A shelf, said otherwise."),
    )
    .unwrap();
    demo_sources(
        &project.0,
        &docs,
        &LIB.replace("pub struct Shelf;", "/// A shelf.\npub struct Shelf;"),
    );
    changed(project, "edit the docs of an item")
}

fn rust_item_cannot_tell(project: Project) -> Changed {
    // The docs are not rustdoc's any more: nothing of the crate can be told. Git
    // leaves the build out, so the commit is empty.
    fs::write(
        project.0.join("build/doc/demo/index.html"),
        "<html><body>not rustdoc</body></html>",
    )
    .unwrap();
    changed(project, "the docs not built")
}

fn file_deleted(project: Project) -> Changed {
    fs::remove_file(project.0.join("a.txt")).unwrap();
    changed(project, "delete a file an approval stands on")
}

fn file_renamed(project: Project) -> Changed {
    fs::rename(project.0.join("a.txt"), project.0.join("b.txt")).unwrap();
    changed(project, "rename a file an approval stands on")
}

fn file_moved_declared(project: Project) -> Changed {
    fs::rename(project.0.join("a.txt"), project.0.join("b.txt")).unwrap();
    edit(&project.0.join("notes/N-1.md"), "a.txt", "b.txt");
    succeeded(&run(
        &project,
        &[
            "judge",
            "moved",
            "a.txt",
            "b.txt",
            "--reason",
            "the file was renamed",
        ],
    ));
    changed(project, "rename a file and declare the move")
}

fn meaning_declared_same(project: Project) -> Changed {
    fs::write(project.0.join("a.txt"), "one, said otherwise\n").unwrap();
    succeeded(&run(
        &project,
        &[
            "judge",
            "same",
            "--artifact",
            "a.txt",
            "--reason",
            "only the wording changed",
        ],
    ));
    changed(project, "edit a file and declare the meaning kept")
}

fn records_deleted(project: Project) -> Changed {
    fs::remove_dir_all(project.0.join(".whyshelf/ledger")).unwrap();
    changed(project, "delete the ledger")
}

fn record_rewritten(project: Project) -> Changed {
    let doc = fs::read_to_string(project.0.join("notes/N-1.md")).unwrap();
    let id = doc
        .lines()
        .find_map(|line| line.strip_prefix("id: "))
        .expect("the identity of N-1")
        .trim_matches(['"', '\''])
        .to_owned();
    let record = fs::read_dir(project.0.join(".whyshelf/ledger"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| {
            let record: Value = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
            record["subject"].as_str() == Some(id.as_str())
        })
        .expect("the approval of N-1");
    edit(&record, "the fixture", "the fixture, rewritten");
    changed(project, "rewrite a record")
}

fn book_dir_mistyped(project: Project) -> Changed {
    fs::rename(project.0.join("notes"), project.0.join("noted")).unwrap();
    changed(project, "move the notes")
}

fn whyshelf_ignored(project: Project) -> Changed {
    let ignore = project.0.join(".gitignore");
    let rules = fs::read_to_string(&ignore).unwrap();
    fs::write(ignore, format!("{rules}.whyshelf/\n")).unwrap();
    git(&project.0, &["rm", "-r", "-q", "--cached", ".whyshelf"]);
    changed(project, "ignore the declaration and the ledger")
}

fn link_to_no_document(project: Project) -> Changed {
    fs::write(project.0.join("notes/N-4.md"), note(4, "on: [\"N-9\"]\n")).unwrap();
    succeeded(&run(&project, &["fmt"]));
    changed(project, "add a note that links to no document")
}

fn outside_the_documents_meant(project: Project) -> Changed {
    fs::write(project.0.join("a.txt"), "one, edited\n").unwrap();
    succeeded(&run(
        &project,
        &["judge", "approve", "--stale", "--reason", "the edit holds"],
    ));
    commit_meant(&project, "edit a file, approved again", "N-3");
    Changed {
        project,
        base: "HEAD~1",
    }
}

fn two_branches_one_key(project: Project) -> Changed {
    git(&project.0, &["checkout", "-q", "-b", "b"]);
    succeeded(&run(
        &project,
        &["new", "note", "--title", "Added on a branch"],
    ));
    fs::rename(
        project.0.join("notes/N-4.md"),
        project.0.join("notes/N-4-b.md"),
    )
    .unwrap();
    commit(&project, "add a note on a branch");
    git(&project.0, &["checkout", "-q", "main"]);
    succeeded(&run(&project, &["new", "note", "--title", "Added on main"]));
    commit(&project, "add a note on main");
    git(&project.0, &["merge", "-q", "--no-edit", "b"]);
    Changed {
        project,
        base: "HEAD^1",
    }
}

fn never_approved(project: Project) -> Changed {
    succeeded(&run(&project, &["new", "note", "--title", "Added"]));
    changed(project, "add a note")
}

fn approved_under_another_name(project: Project) -> Changed {
    fs::write(project.0.join("a.txt"), "one, edited\n").unwrap();
    succeeded(&run(
        &project,
        &[
            "judge",
            "approve",
            "--stale",
            "--reason",
            "the edit holds",
            "--actor",
            "reviewer",
        ],
    ));
    changed(project, "approve again under another name")
}

fn approved_under_another_name_with_commits_rule(project: Project) -> Changed {
    declare_commits_rule(&project);
    commit(&project, "declare who may commit which name");
    fs::write(project.0.join("a.txt"), "one, edited\n").unwrap();
    succeeded(&run(
        &project,
        &[
            "judge",
            "approve",
            "--stale",
            "--reason",
            "the edit holds",
            "--actor",
            "reviewer",
        ],
    ));
    changed(project, "approve again under another name")
}

/// The root of the workspace: two directories above this crate's.
fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("the crate is two directories below the workspace")
        .to_path_buf()
}

/// Whether `text` is digits, at least one.
fn digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// What is wrong with the entries: the one place they are checked, besides their
/// types. An id is unique and in kebab-case; a decision is `DEC-<n>` and a file of
/// books/decision in `workspace`; an issue is `#<n>`.
fn soundness(entries: &[Entry], workspace: &Path) -> Vec<String> {
    let mut faults = Vec::new();
    let mut ids = BTreeSet::new();
    for entry in entries {
        let id = entry.id;
        if !ids.insert(id) {
            faults.push(format!("{id}: the id is written twice"));
        }
        let kebab = id.split('-').all(|word| {
            !word.is_empty()
                && word
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        });
        if !kebab {
            faults.push(format!("{id}: the id is not in kebab-case"));
        }
        match entry.decision.strip_prefix("DEC-") {
            Some(number) if digits(number) => {
                let file = workspace.join(format!("books/decision/{}.md", entry.decision));
                if fs::metadata(&file).is_err() {
                    faults.push(format!("{id}: no decision {}", file.display()));
                }
            }
            _ => faults.push(format!(
                "{id}: the decision {} is no `DEC-<n>`",
                entry.decision
            )),
        }
        if let Some(issue) = entry.issue
            && !issue.strip_prefix('#').is_some_and(digits)
        {
            faults.push(format!("{id}: the issue {issue} is no `#<n>`"));
        }
    }
    faults
}

/// The data of the site's page.
#[derive(Serialize)]
struct PageData {
    entries: Vec<PageEntry>,
}

/// One entry as the site's page shows it.
#[derive(Serialize)]
struct PageEntry {
    id: &'static str,
    change: &'static str,
    answer: &'static str,
    caught_by: Vec<&'static str>,
    decision: &'static str,
    issue: Option<&'static str>,
    note: Option<&'static str>,
}

/// The word of an answer on the page.
fn word(answer: &Answer) -> &'static str {
    match answer {
        Answer::Fails { .. } => "fails",
        Answer::Passes => "passes",
    }
}

/// The text of `tests/gate/data/scenarios.json`, which the site reads.
fn page_data(entries: &[Entry]) -> String {
    let data = PageData {
        entries: entries
            .iter()
            .map(|entry| PageEntry {
                id: entry.id,
                change: entry.change,
                answer: word(&entry.answer),
                caught_by: match entry.answer {
                    Answer::Fails { caught_by, .. } => {
                        caught_by.list().iter().map(|part| part.word()).collect()
                    }
                    Answer::Passes => Vec::new(),
                },
                decision: entry.decision,
                issue: entry.issue,
                note: entry.note,
            })
            .collect(),
    };
    let mut text = serde_json::to_string_pretty(&data).unwrap();
    text.push('\n');
    text
}

/// The first line of `tests/gate/scenarios.md`.
const WORDS_HEAD: &str = "<!-- Made from ENTRIES in crates/whyshelf-cli/tests/gate_scenarios.rs; WHYSHELF_BLESS_DOC_LISTS=1 rewrites it. The words of each way past the gate, for Vale. -->";

/// The text of `tests/gate/scenarios.md`, which Vale reads: each entry's change, and
/// its note when it has one, a paragraph each.
fn page_words(entries: &[Entry]) -> String {
    let mut text = String::from(WORDS_HEAD);
    text.push('\n');
    for entry in entries {
        for paragraph in [Some(entry.change), entry.note].into_iter().flatten() {
            text.push('\n');
            text.push_str(paragraph);
            text.push('\n');
        }
    }
    text
}

#[test]
fn the_entries_are_sound() {
    let faults = soundness(ENTRIES, &workspace());
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn the_gate_gives_every_entry_its_answer_on_the_binary() {
    if !git_installed() {
        return;
    }
    let fixture = fixture();
    let (exit, answer) = gate_answer::run(&fixture, Some("HEAD"));
    if let Some(wrong) = gate_answer::mismatch(&Answer::Passes, exit, &answer) {
        panic!("the fixture does not pass the gate: {wrong}\n{answer}");
    }
    let mut wrong = Vec::new();
    for entry in ENTRIES {
        let Changed { project, base } = (entry.setup)(copy_of(&fixture, entry.id));
        let (exit, answer) = gate_answer::run(&project, Some(base));
        if let Some(why) = gate_answer::mismatch(&entry.answer, exit, &answer) {
            wrong.push(format!("{}: {why}\n{answer}", entry.id));
        }
    }
    assert!(
        wrong.is_empty(),
        "{}\n\na way found later is added to ENTRIES first: see CONTRIBUTING, \"A way past the gate\"",
        wrong.join("\n\n")
    );
}

#[test]
fn the_site_files_are_made_from_the_entries() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/gate");
    let made = [
        (dir.join("data/scenarios.json"), page_data(ENTRIES)),
        (dir.join("scenarios.md"), page_words(ENTRIES)),
    ];
    let bless = std::env::var(BLESS).is_ok_and(|value| value == "1");
    let mut differ = Vec::new();
    for (path, text) in &made {
        if bless {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        } else if fs::read_to_string(path).ok().as_deref() != Some(text.as_str()) {
            differ.push(path.display().to_string());
        }
    }
    assert!(
        differ.is_empty(),
        "not as ENTRIES makes them: {}; rerun with {BLESS}=1 to write them",
        differ.join(", ")
    );
}
