//! A field of tags, on the binary and a project the tests write: `check` fails on a
//! word outside the vocabulary and on a required field with none, `status --where`
//! selects the documents that hold a word, `vocabulary` lists each word with how many
//! documents hold it, and `map` lists the vocabularies with their words and no count.
//!
//! The last test is of a project that declares no vocabulary and no field of tags: it
//! is answered by `check`, `status` and `map` with at least what it was answered before
//! tags, a file of those answers kept beside the project (`tags/no_tags.json`).

mod common;

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use common::{Project, apart_from_git, declare_tester, json};
use serde_json::{Value, json as value};

/// The vocabulary, in an order that is not the order of its words, and the book `note`
/// (an enum field, a list field and a field of tags of the vocabulary).
const NOTES: &str = r#"[[vocabulary]]
name = "topics"
words = ["release", "gate", "ledger"]

[[book]]
name = "note"
dir = "notes"
key = { prefix = "N" }
[[book.field]]
name = "title"
type = "text"
required = true
[[book.field]]
name = "level"
type = { enum = ["low", "high"] }
[[book.field]]
name = "refs"
type = "list"
[[book.field]]
name = "about"
type = { tags = "topics" }

[[book]]
name = "memo"
dir = "memos"
key = { prefix = "M" }
[[book.field]]
name = "title"
type = "text"
required = true
[[book.field]]
name = "about"
type = { tags = "topics" }
"#;

/// The field of tags of `memo` written as one the document may leave out.
const OPTIONAL: &str = "";

/// The same, as one it must hold.
const REQUIRED: &str = "required = true\n";

/// The declaration, with `about` of `memo` written with `required`.
fn declaration(required: &str) -> String {
    format!("{NOTES}{required}")
}

/// A project of these notes (`N-<n>` with the extra lines of its front matter) and
/// these memos (`M-<n>`), under this declaration.
fn project(name: &str, declaration: &str, notes: &[(u32, &str)], memos: &[(u32, &str)]) -> Project {
    let project = Project::empty(name);
    let dir = &project.0;
    fs::create_dir_all(dir.join(".whyshelf")).unwrap();
    fs::create_dir_all(dir.join("notes")).unwrap();
    fs::create_dir_all(dir.join("memos")).unwrap();
    fs::write(dir.join(".whyshelf/books.toml"), declaration).unwrap();
    for (n, extra) in notes {
        fs::write(
            dir.join(format!("notes/N-{n}.md")),
            document("N", *n, 10, extra),
        )
        .unwrap();
    }
    for (n, extra) in memos {
        fs::write(
            dir.join(format!("memos/M-{n}.md")),
            document("M", *n, 50, extra),
        )
        .unwrap();
    }
    project
}

/// A document of the key `<prefix>-<n>`, whose identity is `first + n` in the last
/// digits.
fn document(prefix: &str, n: u32, first: u32, extra: &str) -> String {
    format!(
        "---\nid: \"01a1c4f0-0000-7000-8000-0000000003{:02}\"\nkey: \"{prefix}-{n}\"\ntitle: \"{prefix}-{n}\"\n{extra}---\nBody.\n",
        first + n
    )
}

/// What the `health` of an answer says of the invalid file `file`: its problems.
fn problems_of(answer: &Value, file: &str) -> Vec<String> {
    answer["health"]["invalid"]
        .as_array()
        .unwrap_or_else(|| panic!("a list of invalid files: {answer}"))
        .iter()
        .find(|invalid| invalid["file"] == file)
        .unwrap_or_else(|| panic!("{file} is invalid: {answer}"))["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|problem| problem.as_str().unwrap().to_owned())
        .collect()
}

/// The keys of the documents `status` answers, sorted.
fn keys(answer: &Value) -> Vec<String> {
    let mut keys: Vec<String> = answer["docs"]
        .as_array()
        .expect("docs")
        .iter()
        .map(|doc| doc["doc"]["key"].as_str().unwrap().to_owned())
        .collect();
    keys.sort();
    keys
}

#[test]
fn a_word_outside_the_vocabulary_fails_check() {
    let project = project(
        "tags-outside",
        &declaration(OPTIONAL),
        &[
            (1, "about: [gate, medium]\n"),
            (2, "about: [Gate]\n"),
            (3, "about: [gate, ledger]\n"),
        ],
        &[],
    );
    let output = project.run(&["check"]);
    assert_eq!(
        output.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let answer = json(&output);
    assert_eq!(
        problems_of(&answer, "notes/N-1.md"),
        ["`medium` is not a word of the vocabulary `topics` of the field `about`"]
    );
    // A text that is no word says why, as a word the vocabulary lacks does not.
    let no_word = problems_of(&answer, "notes/N-2.md");
    assert_eq!(no_word.len(), 1, "{no_word:?}");
    assert!(
        no_word[0]
            .starts_with("`Gate` is not a word of the vocabulary `topics` of the field `about`: "),
        "{no_word:?}"
    );
    assert_eq!(answer["health"]["invalid"].as_array().unwrap().len(), 2);
}

#[test]
fn status_where_selects_the_documents_with_a_tag() {
    let project = project(
        "tags-status",
        &declaration(OPTIONAL),
        &[
            (1, "about: [gate, ledger]\n"),
            (2, "about: [release]\n"),
            (3, ""),
        ],
        &[(1, "about: [gate]\n")],
    );
    let selected = |word: &str| {
        let output = project.run(&["status", "--where", &format!("about={word}")]);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{word}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        keys(&json(&output))
    };
    assert_eq!(selected("gate"), ["memo:M-1", "note:N-1"]);
    assert_eq!(selected("ledger"), ["note:N-1"]);
    assert_eq!(selected("release"), ["note:N-2"]);
    // A text no book that declares the field reads as one of its words is a request
    // that no document could pass, refused.
    let output = project.run(&["status", "--where", "about=medium"]);
    assert_eq!(
        output.status.code(),
        Some(2),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let refused = json(&output);
    assert!(
        refused["problems"]
            .to_string()
            .contains("`medium` is no value of the field `about` in any book that declares it"),
        "{refused}"
    );
}

#[test]
fn a_book_requiring_tags_fails_check_for_a_document_with_none() {
    let project = project(
        "tags-required",
        &declaration(REQUIRED),
        &[],
        &[(1, ""), (2, "about: []\n"), (3, "about: [gate]\n")],
    );
    let output = project.run(&["check"]);
    assert_eq!(
        output.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let answer = json(&output);
    assert_eq!(
        problems_of(&answer, "memos/M-1.md"),
        ["the required field `about` is missing"]
    );
    assert_eq!(
        problems_of(&answer, "memos/M-2.md"),
        ["the required field `about` is empty or blank"]
    );
    assert_eq!(answer["health"]["invalid"].as_array().unwrap().len(), 2);
}

#[test]
fn vocabulary_lists_each_word_with_its_count() {
    let project = project(
        "tags-vocabulary",
        &declaration(OPTIONAL),
        &[(1, "about: [gate, ledger]\n"), (2, "about: [gate]\n")],
        &[(1, "about: [gate]\n")],
    );
    let output = project.run(&["vocabulary"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    // The words are sorted, an unused word is listed with none, and the fields that hold
    // a word are in the order of the books.
    let expected = value!({
        "version": 2,
        "vocabularies": [{
            "name": "topics",
            "words": [
                {
                    "word": "gate",
                    "documents": 3,
                    "fields": [
                        {"book": "note", "field": "about", "documents": 2},
                        {"book": "memo", "field": "about", "documents": 1},
                    ],
                },
                {
                    "word": "ledger",
                    "documents": 1,
                    "fields": [{"book": "note", "field": "about", "documents": 1}],
                },
                {"word": "release", "documents": 0, "fields": []},
            ],
        }],
    });
    // Its `health`, clean here, is looked at on its own (the next test tells an invalid
    // document in it); the rest of the answer is the counts.
    let counted = |output: &Output| {
        let mut answer = json(output);
        let health = answer
            .as_object_mut()
            .unwrap()
            .remove("health")
            .unwrap_or_else(|| panic!("a health: {answer}"));
        assert_eq!(health["clean"], true, "{health}");
        answer
    };
    assert_eq!(counted(&output), expected);
    // Naming the vocabulary is the same answer here; naming one the declaration has not
    // is a request that is wrong.
    assert_eq!(counted(&project.run(&["vocabulary", "topics"])), expected);
    let output = project.run(&["vocabulary", "subjects"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        json(&output)["messages"]
            .to_string()
            .contains("there is no vocabulary `subjects`"),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    // `map` lists the same vocabulary with its words, and no count.
    let map = json(&project.run(&["map"]));
    assert_eq!(
        map["vocabularies"],
        value!([{"name": "topics", "words": ["gate", "ledger", "release"]}])
    );
    // Each field has the form of its type: the enum its words, sorted, the field of tags
    // its vocabulary, and the others neither.
    assert_eq!(
        map["books"][0]["fields"],
        value!([
            {"name": "title", "required": true, "type": "text"},
            {"name": "level", "required": false, "type": "enum", "words": ["high", "low"]},
            {"name": "refs", "required": false, "type": "list"},
            {"name": "about", "required": false, "type": "tags", "vocabulary": "topics"},
        ])
    );
}

#[test]
fn vocabulary_tells_an_invalid_document_in_its_health_and_does_not_count_it() {
    let project = project(
        "tags-vocabulary-health",
        &declaration(OPTIONAL),
        &[(1, "about: [gate]\n"), (2, "about: [gate, medium]\n")],
        &[],
    );
    let output = project.run(&["vocabulary"]);
    // An invalid document is a fault of the project, not of the request: exit 0, as
    // `status` answers it.
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let answer = json(&output);
    // Not counted: the word `gate` is held by the one valid document only.
    let words = &answer["vocabularies"][0]["words"];
    assert_eq!(words[0]["word"], "gate");
    assert_eq!(words[0]["documents"], 1, "{answer}");
    // And not left out in silence: the file is told in `health`, as `status` tells it.
    assert_eq!(answer["health"]["clean"], false, "{answer}");
    assert_eq!(
        problems_of(&answer, "notes/N-2.md"),
        ["`medium` is not a word of the vocabulary `topics` of the field `about`"]
    );
    assert_eq!(answer["health"]["invalid"].as_array().unwrap().len(), 1);
    let status = json(&project.run(&["status"]));
    assert_eq!(answer["health"], status["health"]);
}

/// Every file under `from`, put under `to`.
fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        // A directory is what can be listed (the workspace's arch-lint refuses
        // `is_dir`, a blocking call, in every file).
        if fs::read_dir(&path).is_ok() {
            copy_tree(&path, &target);
        } else {
            fs::copy(&path, &target).unwrap();
        }
    }
}

/// The binary run with the project as the current directory and `--root .`, as the
/// answers of `no_tags.json` were made.
fn run_here(project: &Project, args: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_whyshelf"));
    declare_tester(apart_from_git(&mut command, &project.0))
        .current_dir(&project.0)
        .args(["--root", "."])
        .args(args)
        .output()
        .expect("the binary runs")
}

/// What of `old` is not in `new`, each with where: every key of an object of `old` is
/// in the one of `new` and holds all that it held, an array has the same length and
/// each element holds all that it held, and a number, a text, a truth value and a null
/// are equal. A key only `new` has is allowed: an answer only grows (a version of the
/// answers does not change by a new key).
///
/// Version 2 of the answers (#377) took out the keys that told exemptions, the `why`
/// of each notice, and raised `version`; those ([`REMOVED_BY_VERSION_2`]: the
/// `version` of each answer, the six keys of `check` that told exemptions, and the
/// `why` of each notice of `status`) are taken out of the kept answers before the
/// comparison. It also gave each field of `map` the form of its type (#339), so the
/// `words` of a field that is no enum are taken out as well
/// ([`to_the_form_of_its_type`]); the words of an enum are still compared. The file
/// stays what the binary before tags wrote.
fn missing_from(old: &Value, new: &Value, at: &str, missing: &mut Vec<String>) {
    match (old, new) {
        (Value::Object(old), Value::Object(new)) => {
            for (key, old) in old {
                match new.get(key) {
                    Some(new) => missing_from(old, new, &format!("{at}.{key}"), missing),
                    None => missing.push(format!("{at}.{key} is gone")),
                }
            }
        }
        (Value::Array(old), Value::Array(new)) if old.len() == new.len() => {
            for (n, (old, new)) in old.iter().zip(new).enumerate() {
                missing_from(old, new, &format!("{at}[{n}]"), missing);
            }
        }
        (Value::Array(old), Value::Array(new)) => missing.push(format!(
            "{at} had {} items, and has {}",
            old.len(),
            new.len()
        )),
        (old, new) if old == new => {}
        (old, new) => missing.push(format!("{at} was {old}, and is {new}")),
    }
}

/// What version 2 of the answers took out of what `tags/no_tags.json` keeps, each
/// under the command it answered, `[*]` for every item of an array: the `version`,
/// which was raised (the new one is a key only the new answer has), the six keys of
/// `check` that told exemptions, and the `why` of each notice of a document.
///
/// Version 2 also took the `words` out of each field of `map` that is no enum (#339).
/// That depends on the `type` of the field, which a path cannot say:
/// [`to_the_form_of_its_type`] does it.
const REMOVED_BY_VERSION_2: [&str; 10] = [
    "check.version",
    "status.version",
    "map.version",
    "check.exempt",
    "check.exemption_unneeded",
    "check.exemption_repeated",
    "check.artifact_exempt",
    "check.artifact_exemption_unneeded",
    "check.artifact_exemption_repeated",
    "status.docs[*].notices[*].why",
];

/// `value` with what `steps` leads to taken out: each step a key of an object, or `*`
/// for every item of an array. A step that leads nowhere takes out nothing.
fn take_out(value: &mut Value, steps: &[String]) {
    match (steps, value) {
        ([last], Value::Object(map)) => {
            map.remove(last);
        }
        ([step, rest @ ..], Value::Array(items)) if step == "*" => {
            for item in items {
                take_out(item, rest);
            }
        }
        ([step, rest @ ..], Value::Object(map)) => {
            if let Some(next) = map.get_mut(step) {
                take_out(next, rest);
            }
        }
        _ => {}
    }
}

/// The kept answers as version 2 gives each field of `map` (#339): the form of its type,
/// so a field that is no enum has no `words`. Only the fields of the books of `map` are
/// read; the `words` of an enum stay, and are compared.
fn to_the_form_of_its_type(kept: &mut Value) {
    let Some(books) = kept.pointer_mut("/map/books").and_then(Value::as_array_mut) else {
        return;
    };
    for book in books {
        let Some(fields) = book.get_mut("fields").and_then(Value::as_array_mut) else {
            continue;
        };
        for field in fields {
            if field.get("type") != Some(&value!("enum"))
                && let Some(field) = field.as_object_mut()
            {
                field.remove("words");
            }
        }
    }
}

/// A project that declares no vocabulary and no field of tags, kept under
/// `tags/no_tags`, is answered by `check`, `status` and `map` with at least what the
/// binary before tags answered, which `tags/no_tags.json` holds. `vocabulary` answers
/// it with no vocabulary, and exits 0.
///
/// The project `tags/no_tags` is what `whyshelf init --template sample` wrote at the
/// same commit, kept as it was: the declaration and the four documents of the
/// template, each with the `id` init gave it.
///
/// The file was made once, with the commit of `origin/main` that is named in its
/// `made_by` (the one before tags): that commit checked out with `git worktree add
/// --detach`, `cargo build -p whyshelf-cli` there, and, with the directory of
/// `tags/no_tags` as the current one, `whyshelf --root . check`, `whyshelf --root .
/// status` and `whyshelf --root . map`, each answer put under `answers`. It is not made
/// again, and not blessed: an answer that grows keeps holding it, and an answer that
/// stops holding it is a change of what the commands answered.
///
/// Version 2 of the answers (#377) took out the keys that told exemptions, the `why`
/// of each notice, and raised `version`; those ([`REMOVED_BY_VERSION_2`]: the
/// `version` of each answer, the six keys of `check` that told exemptions, and the
/// `why` of each notice of `status`) are taken out of the kept answers before the
/// comparison. It also gave each field of `map` the form of its type (#339), so the
/// `words` of a field that is no enum are taken out as well
/// ([`to_the_form_of_its_type`]); the words of an enum are still compared. The file
/// stays what the binary before tags wrote.
#[test]
fn a_project_with_no_tags_field_answers_at_least_what_it_answered_before() {
    let tags = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/tags");
    let before: Value = serde_json::from_str(
        &fs::read_to_string(tags.join("no_tags.json")).expect("the answers kept"),
    )
    .expect("the answers kept are JSON");
    let project = Project::empty("tags-before");
    copy_tree(&tags.join("no_tags"), &project.0);

    let mut kept = before["answers"].clone();
    for path in REMOVED_BY_VERSION_2 {
        let steps: Vec<String> = path
            .replace("[*]", ".*")
            .split('.')
            .map(str::to_owned)
            .collect();
        take_out(&mut kept, &steps);
    }
    to_the_form_of_its_type(&mut kept);
    let mut missing = Vec::new();
    for command in ["check", "status", "map"] {
        let output = run_here(&project, &[command]);
        let now = json(&output);
        missing_from(&kept[command], &now, command, &mut missing);
    }
    assert!(
        missing.is_empty(),
        "an answer holds less than it did before tags: {missing:?}"
    );

    let output = run_here(&project, &["vocabulary"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(json(&output)["vocabularies"], value!([]));
}
