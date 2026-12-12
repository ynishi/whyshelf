//! The schemas of the files a project writes, on the binary: `schema` gives the shape of
//! the declaration, of a record of the ledger and (with `--front-matter`) of the front
//! matter of each book; each is held against what the reader takes, on a table of
//! files that are right and files that are not; and the files of `schemas/` at the root
//! of the repository are what the binary gives.
//!
//! `schemas/` is generated: the test that compares it rewrites it only when the variable
//! `whyshelf_test_support::bless::BLESS` names asks.

mod common;
mod validate;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::{BOOKS, Project, json as answer_of};
use serde_json::{Value, json};
use validate::{accepts, compile};
use whyshelf_test_support::bless::{Place, Target, compare_or_bless};
use whyshelf_test_support::{read, workspace, write};

/// The record of the ledger of this repository that `schemas/examples/record.json` copies.
const EXAMPLE_RECORD: &str = "01a1c3ab-b4ed-73a3-b256-57a0410ebfa4.json";

/// The `files` of the answer of `schema` with these arguments.
fn files_of(project: &Project, args: &[&str]) -> Value {
    let output = project.run(args);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    answer_of(&output)["files"].clone()
}

/// A JSON document as the generated files hold it: indented, ending with a line break.
fn pretty(value: &Value) -> String {
    let mut text = serde_json::to_string_pretty(value).expect("a value is JSON");
    text.push('\n');
    text
}

#[test]
fn schema_gives_the_shape_of_the_files_a_project_writes() {
    let project = Project::new("files");
    let files = files_of(&project, &["schema"]);
    assert_eq!(
        files["declaration"]["$schema"],
        "https://json-schema.org/draft/2020-12/schema"
    );
    assert_eq!(files["declaration"]["title"], ".whyshelf/books.toml");
    assert_eq!(files["record"]["title"], ".whyshelf/ledger/<id>.json");
    assert_eq!(files["record"]["readOnly"], true);
    assert_eq!(files["front_matter"], Value::Null);
}

#[test]
fn with_front_matter_each_book_has_the_shape_of_its_documents() {
    let project = Project::new("files-front-matter");
    let files = files_of(&project, &["schema", "--front-matter"]);
    let note = &files["front_matter"]["note"];
    assert_eq!(note["type"], "object");
    assert_eq!(note["additionalProperties"], false);
    assert_eq!(note["required"], json!(["id", "key", "title"]));
    assert!(note["title"].as_str().unwrap().contains("note"), "{note}");
    // The schema of the declaration and the record do not change with the project.
    assert_eq!(
        files["declaration"],
        files_of(&project, &["schema"])["declaration"]
    );
}

#[test]
fn front_matter_of_a_project_with_no_declaration_is_an_error() {
    let project = Project::empty("files-no-declaration");
    let output = project.run(&["schema", "--front-matter"]);
    // No declaration where the command reads one: the run failed (exit 3).
    assert_eq!(output.status.code(), Some(3));
    assert_eq!(answer_of(&output)["error"], "failed");
    // Without the flag nothing of the project is read.
    assert_eq!(project.run(&["schema"]).status.code(), Some(0));
}

#[test]
fn front_matter_of_a_declaration_that_is_not_sound_is_an_error_of_the_request() {
    // A word of a count that is none: the declaration reads, and is not sound.
    let project = Project::with(
        "files-unsound",
        "[[book]]\nname = \"note\"\ndir = \"notes\"\nkey = { prefix = \"N\" }\n\n\
         [[book.link]]\nname = \"see\"\ntarget = \"note\"\ncount = \"at-least-on\"\nmeans = \"informs\"\n",
        common::NOTE,
    );
    let output = project.run(&["schema", "--front-matter"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(answer_of(&output)["error"], "request");
}

/// An entry of a front matter: its name, its value as YAML, its value as JSON.
type Entry = (&'static str, &'static str, Value);

const ID: &str = "01a1c4f0-0000-7000-8000-000000000001";

/// The entries of a document that is right in the book `item` of [`RICH`].
fn base() -> Vec<Entry> {
    vec![
        ("id", "\"01a1c4f0-0000-7000-8000-000000000001\"", json!(ID)),
        ("key", "\"N-1\"", json!("N-1")),
        ("title", "\"A title\"", json!("A title")),
        ("see", "[\"O-1\"]", json!(["O-1"])),
    ]
}

/// The entries with `name` written as `yaml` (JSON `value`), put in place of its own.
fn with(
    mut entries: Vec<Entry>,
    name: &'static str,
    yaml: &'static str,
    value: Value,
) -> Vec<Entry> {
    entries.retain(|entry| entry.0 != name);
    entries.push((name, yaml, value));
    entries
}

fn without(mut entries: Vec<Entry>, name: &str) -> Vec<Entry> {
    entries.retain(|entry| entry.0 != name);
    entries
}

/// A front matter as a file writes it.
fn front_matter(entries: &[Entry]) -> String {
    let lines: String = entries
        .iter()
        .map(|(name, yaml, _)| format!("{name}: {yaml}\n"))
        .collect();
    format!("---\n{lines}---\nThe body.\n")
}

/// The front matter as the value the schema is asked about.
fn instance(entries: &[Entry]) -> Value {
    Value::Object(
        entries
            .iter()
            .map(|(name, _, value)| ((*name).to_owned(), value.clone()))
            .collect(),
    )
}

/// A book of every kind of entry, and a book it links to.
const RICH: &str = r#"[[book]]
name = "other"
dir = "others"
key = { prefix = "O" }

[[book]]
name = "item"
dir = "items"
key = { prefix = "N" }

[[book.field]]
name = "title"
type = "line"
required = true

[[book.field]]
name = "count"
type = "integer"

[[book.field]]
name = "flag"
type = "bool"

[[book.field]]
name = "tags"
type = "list"

[[book.field]]
name = "level"
type = { enum = ["low", "high"] }

[[book.link]]
name = "see"
target = "other"
count = "at-least-one"
means = "informs"

[[book.link]]
name = "peers"
target = "other"
means = "informs"
"#;

/// A project of [`RICH`] with the document `others/O-1.md` the links name, and no
/// document of the book `item` yet.
fn rich_project(name: &str) -> Project {
    let project = Project::empty(name);
    let dir = &project.0;
    // arch-lint: allow(no-sync-io) reason="a test with no async runtime makes a project of files"
    fs::create_dir_all(dir.join(".whyshelf")).unwrap();
    // arch-lint: allow(no-sync-io) reason="a test with no async runtime makes a project of files"
    fs::create_dir_all(dir.join("others")).unwrap();
    // arch-lint: allow(no-sync-io) reason="a test with no async runtime makes a project of files"
    fs::create_dir_all(dir.join("items")).unwrap();
    write(&dir.join(".whyshelf/books.toml"), RICH);
    let other = [
        ("id", "\"01a1c4f0-0000-7000-8000-0000000000a1\"", json!("x")),
        ("key", "\"O-1\"", json!("x")),
    ];
    write(&dir.join("others/O-1.md"), &front_matter(&other));
    project
}

/// Whether the reader takes the document: `check` finds nothing wrong.
fn reader_takes(project: &Project, text: &str) -> bool {
    write(&project.0.join("items/N-1.md"), text);
    project.run(&["check"]).status.code() == Some(0)
}

/// The cases of the front matter: what a file writes, and whether it is right.
fn front_matter_cases() -> Vec<(&'static str, Vec<Entry>, bool)> {
    vec![
        ("a document that is right", base(), true),
        (
            "every kind of entry",
            with(
                with(
                    with(
                        with(
                            with(base(), "count", "3", json!(3)),
                            "flag",
                            "false",
                            json!(false),
                        ),
                        "tags",
                        "[\"a\", \"b\"]",
                        json!(["a", "b"]),
                    ),
                    "level",
                    "\"low\"",
                    json!("low"),
                ),
                "peers",
                "[\"O-1\"]",
                json!(["O-1"]),
            ),
            true,
        ),
        ("no title", without(base(), "title"), false),
        (
            "a title that is blank",
            with(base(), "title", "\"  \"", json!("  ")),
            false,
        ),
        (
            "a title that is null",
            with(base(), "title", "null", Value::Null),
            false,
        ),
        (
            "a title that is a list",
            with(base(), "title", "[\"a\"]", json!(["a"])),
            false,
        ),
        (
            "a title of two lines",
            with(base(), "title", "\"a\\nb\"", json!("a\nb")),
            false,
        ),
        (
            "an entry that is not declared",
            with(base(), "extra", "\"x\"", json!("x")),
            false,
        ),
        (
            "an identity of the version four",
            with(
                base(),
                "id",
                "\"01a1c4f0-0000-4000-8000-000000000001\"",
                json!("01a1c4f0-0000-4000-8000-000000000001"),
            ),
            false,
        ),
        (
            "an identity in capitals",
            with(
                base(),
                "id",
                "\"01A1C4F0-0000-7000-8000-000000000001\"",
                json!("01A1C4F0-0000-7000-8000-000000000001"),
            ),
            false,
        ),
        (
            "a key that is blank",
            with(base(), "key", "\" \"", json!(" ")),
            false,
        ),
        ("no link that is needed", without(base(), "see"), false),
        (
            "a link that is an empty list",
            with(base(), "see", "[]", json!([])),
            false,
        ),
        (
            "a link that is no list",
            with(base(), "see", "\"O-1\"", json!("O-1")),
            false,
        ),
        (
            "a link that may be left out, written empty",
            with(base(), "peers", "[]", json!([])),
            true,
        ),
        (
            "a link that may be left out, written null",
            with(base(), "peers", "null", Value::Null),
            true,
        ),
        (
            "a count that is a truth value",
            with(base(), "count", "true", json!(true)),
            false,
        ),
        (
            "a flag that is a text",
            with(base(), "flag", "\"yes\"", json!("yes")),
            false,
        ),
        (
            "a word that is none of the level",
            with(base(), "level", "\"mid\"", json!("mid")),
            false,
        ),
        (
            "a list that is empty",
            with(base(), "tags", "[]", json!([])),
            true,
        ),
    ]
}

#[test]
fn the_front_matter_schema_takes_what_the_reader_takes_and_no_more_than_it_says() {
    let project = rich_project("files-cases");
    let files = files_of(&project, &["schema", "--front-matter"]);
    let schema = compile(&files["front_matter"]["item"]);
    for (name, entries, right) in front_matter_cases() {
        let reader = reader_takes(&project, &front_matter(&entries));
        let shape = schema.accepts(&instance(&entries));
        assert_eq!(reader, right, "the reader: {name}");
        assert_eq!(shape, right, "the schema: {name}");
    }
}

#[test]
fn what_a_shape_cannot_say_is_left_to_the_reader() {
    // A key of another book's prefix is a text that says something, as far as a shape
    // can tell; the grammar of the keys of a book is the reader's.
    let project = rich_project("files-grammar");
    let files = files_of(&project, &["schema", "--front-matter"]);
    let entries = with(base(), "key", "\"X-1\"", json!("X-1"));
    assert!(accepts(&files["front_matter"]["item"], &instance(&entries)));
    assert!(!reader_takes(&project, &front_matter(&entries)));
}

/// Whether `check` takes the declaration, in a project with the directories of
/// [`RICH`] and no document.
fn declaration_is_read(name: &str, text: &str) -> bool {
    let project = Project::empty(name);
    for dir in [".whyshelf", "others", "items"] {
        // arch-lint: allow(no-sync-io) reason="a test with no async runtime makes a project of files"
        fs::create_dir_all(project.0.join(dir)).unwrap();
    }
    write(&project.0.join(".whyshelf/books.toml"), text);
    project.run(&["check"]).status.code() == Some(0)
}

/// A book `other` and a book `item` with these lines after its key.
fn two_books(item: &str) -> String {
    format!(
        "[[book]]\nname = \"other\"\ndir = \"others\"\nkey = {{ prefix = \"O\" }}\n\n\
         [[book]]\nname = \"item\"\ndir = \"items\"\nkey = {{ prefix = \"N\" }}\n{item}"
    )
}

const SEE: &str = "[[book.link]]\nname = \"see\"\ntarget = \"other\"\nmeans = \"informs\"\n";
const RULES: &str = "\n[[group]]\nname = \"m\"\nmembers = [\"ana\", { name = \"bo\", until = \"2026-12-01\" }]\n\n[decide]\ndefault = [\"m\"]\napprovals = 2\n";

/// What the reader and the schema answer of a declaration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Answer {
    /// Both take it (`true`) or both refuse it (`false`).
    Both(bool),
    /// The reader takes it and the schema refuses it. The one such case is a time with
    /// a zone name after its offset, which the format `date-time` does not take.
    ReaderWider,
}

impl Answer {
    /// What the reader answers.
    fn reader(self) -> bool {
        match self {
            Self::Both(right) => right,
            Self::ReaderWider => true,
        }
    }

    /// What the schema answers.
    fn schema(self) -> bool {
        match self {
            Self::Both(right) => right,
            Self::ReaderWider => false,
        }
    }
}

/// Every case of the declaration, with what the reader and the schema answer of it.
fn declaration_cases() -> Vec<(&'static str, String, Answer)> {
    let mut cases: Vec<(&'static str, String, Answer)> = declaration_shape_cases()
        .into_iter()
        .map(|(name, text, right)| (name, text, Answer::Both(right)))
        .collect();
    let since = |time: &str| two_books("") + RULES + "since = " + time + "\n";
    cases.extend([
        (
            "a time with an offset",
            since("\"2026-01-01T09:00:00+09:00\""),
            Answer::Both(true),
        ),
        ("a date", since("\"2026-01-01\""), Answer::Both(true)),
        (
            "a date that is no day",
            since("\"2026-02-30\""),
            Answer::Both(false),
        ),
        ("a TOML date", since("2026-01-01"), Answer::Both(true)),
        (
            "a TOML date-time with an offset",
            since("2026-01-01T00:00:00Z"),
            Answer::Both(true),
        ),
        (
            "a TOML date-time with no offset",
            since("2026-01-01T00:00:00"),
            Answer::Both(false),
        ),
        (
            "a time with a zone name after its offset",
            since("\"2026-01-01T09:00:00+09:00[Asia/Tokyo]\""),
            Answer::ReaderWider,
        ),
    ]);
    cases
}

/// The cases of the declaration both the reader and the schema take, or both refuse.
fn declaration_shape_cases() -> Vec<(&'static str, String, bool)> {
    let artifact = |means: &str| {
        format!(
            "[[book.link]]\nname = \"code\"\ntarget = \"artifact\"\nspace = \"file\"\nmeans = \"{means}\"\n"
        )
    };
    // A link `tests` that takes parts whole, and a `warn` cover on `code` whose `parts`
    // take them through it, with `more` after its `whole`.
    let parted = |more: &str| {
        format!(
            "[[book.link]]\nname = \"tests\"\ntarget = \"artifact\"\nspace = \"file\"\nmeans = \"depends\"\ncompare = \"lines\"\n\n\
             [[book.link]]\nname = \"code\"\ntarget = \"artifact\"\nspace = \"file\"\nmeans = \"depends\"\n\
             cover = {{ strength = \"warn\", include = [\"src/**\"], parts = {{ whole = \"tests\"{more} }} }}\n"
        )
    };
    vec![
        ("two books", two_books(""), true),
        (
            "every kind of entry",
            two_books(&format!(
                "[[book.field]]\nname = \"title\"\ntype = \"line\"\nrequired = true\n\n\
                 [[book.field]]\nname = \"level\"\ntype = {{ enum = [\"low\", \"high\"] }}\n\n{SEE}"
            )),
            true,
        ),
        (
            "a link that counts and means",
            two_books(
                "[[book.link]]\nname = \"see\"\ntarget = \"other\"\ncount = \"one\"\nmeans = \"depends\"\n",
            ),
            true,
        ),
        (
            "a key that is a slug",
            two_books("").replace("{ prefix = \"O\" }", "\"slug\""),
            true,
        ),
        (
            "a key that is no grammar",
            two_books("").replace("{ prefix = \"O\" }", "\"words\""),
            false,
        ),
        (
            "a key that is a number",
            two_books("").replace("{ prefix = \"O\" }", "3"),
            false,
        ),
        (
            "a key a book does not name",
            two_books("colour = \"red\"\n"),
            false,
        ),
        (
            "a count that is none of them",
            two_books(
                "[[book.link]]\nname = \"see\"\ntarget = \"other\"\ncount = \"few\"\nmeans = \"informs\"\n",
            ),
            false,
        ),
        (
            "a book with no directory",
            "[[book]]\nname = \"other\"\nkey = { prefix = \"O\" }\n".to_owned(),
            false,
        ),
        (
            "a link to artifacts that depends",
            two_books(&artifact("depends")),
            true,
        ),
        (
            "a link to artifacts that informs",
            two_books(&artifact("informs")),
            true,
        ),
        (
            "a link to artifacts that replaces",
            two_books(&artifact("replaces")),
            false,
        ),
        (
            "a preset a link takes",
            two_books("[[book.link]]\nname = \"code\"\ntarget = \"artifact\"\npreset = \"p\"\n")
                + "\n[[preset]]\nname = \"p\"\nspace = \"file\"\ncompare = \"lines\"\nignore = [\"//\"]\nmeans = \"depends\"\n",
            true,
        ),
        (
            "a preset that informs",
            two_books("") + "\n[[preset]]\nname = \"p\"\nspace = \"file\"\nmeans = \"informs\"\n",
            true,
        ),
        (
            "a preset that replaces",
            two_books("") + "\n[[preset]]\nname = \"p\"\nspace = \"file\"\nmeans = \"replaces\"\n",
            false,
        ),
        ("who may decide", two_books("") + RULES, true),
        (
            "a time that is a time",
            two_books("") + RULES + "since = \"2026-01-01T00:00:00Z\"\n",
            true,
        ),
        (
            "a time that is none",
            two_books("") + RULES + "since = \"tomorrow\"\n",
            false,
        ),
        (
            "a time with no offset",
            two_books("") + RULES + "since = \"2026-01-01T00:00:00\"\n",
            false,
        ),
        (
            "a kind of judgement there is none of",
            two_books("") + RULES + "bogus = [\"m\"]\n",
            false,
        ),
        (
            "the macros a space is vouched",
            two_books("") + "\n[space.rust-test]\nvouch = [\"call tags\"]\n",
            true,
        ),
        (
            "a key a space's table does not know",
            two_books("") + "\n[space.rust-test]\nmacros = [\"call tags\"]\n",
            false,
        ),
        // A `warn` cover takes `parts` of `warn` alone. (An `error` cover is not read
        // whole here: the project is no Git repository, so its listing is not the
        // whole and `check` fails whatever its `parts` say.)
        (
            "parts with no strength under a warn cover",
            two_books(&parted("")),
            true,
        ),
        (
            "parts at warn under a warn cover",
            two_books(&parted(", strength = \"warn\"")),
            true,
        ),
        (
            "parts at error under a warn cover",
            two_books(&parted(", strength = \"error\"")),
            false,
        ),
        (
            "parts of a strength that is none",
            two_books(&parted(", strength = \"sometimes\"")),
            false,
        ),
    ]
}

#[test]
fn the_declaration_schema_takes_what_the_reader_takes() {
    let project = Project::new("files-declaration");
    let files = files_of(&project, &["schema"]);
    let schema = compile(&files["declaration"]);
    for (name, text, answer) in declaration_cases() {
        let written =
            declaration_value(&text).unwrap_or_else(|e| panic!("{name}: the case is no TOML: {e}"));
        assert_eq!(
            schema.accepts(&written),
            answer.schema(),
            "the schema: {name}"
        );
        assert_eq!(
            declaration_is_read("files-decl-case", &text),
            answer.reader(),
            "the reader: {name}"
        );
    }
}

/// A declaration as the value its schema is asked about. A TOML date or date-time is
/// given as its text, as the reader reads it.
fn declaration_value(text: &str) -> Result<Value, toml::de::Error> {
    let table: toml::Table = toml::from_str(text)?;
    Ok(json_of_toml(toml::Value::Table(table)))
}

fn json_of_toml(value: toml::Value) -> Value {
    match value {
        toml::Value::String(text) => Value::String(text),
        toml::Value::Integer(number) => json!(number),
        toml::Value::Float(number) => json!(number),
        toml::Value::Boolean(truth) => Value::Bool(truth),
        toml::Value::Datetime(at) => Value::String(at.to_string()),
        toml::Value::Array(items) => Value::Array(items.into_iter().map(json_of_toml).collect()),
        toml::Value::Table(table) => Value::Object(
            table
                .into_iter()
                .map(|(key, value)| (key, json_of_toml(value)))
                .collect(),
        ),
    }
}

/// A declaration that is right, the same with one word mistyped, and where in it the
/// mistyped word is, as a JSON Pointer.
fn mistyped_cases() -> Vec<(&'static str, String, String, &'static str)> {
    // The lines of the book `item`, and the same with `from` written `to`.
    let item = |lines: &str, from: &str, to: &str| {
        assert!(lines.contains(from), "{from}");
        (two_books(lines), two_books(&lines.replacen(from, to, 1)))
    };
    let artifact = |more: &str| {
        format!(
            "[[book.link]]\nname = \"code\"\ntarget = \"artifact\"\nspace = \"file\"\nmeans = \"depends\"\n{more}"
        )
    };
    let count = "[[book.link]]\nname = \"see\"\ntarget = \"other\"\ncount = \"at-least-one\"\nmeans = \"informs\"\n";
    let field = "[[book.field]]\nname = \"size\"\ntype = \"integer\"\nrequired = true\n";
    let cases = [
        (
            "a count",
            item(count, "at-least-one", "at-least-on"),
            "/book/1/link/0/count",
        ),
        (
            "a type of a field",
            item(field, "\"integer\"", "\"integr\""),
            "/book/1/field/0/type",
        ),
        (
            "a meaning",
            item(SEE, "\"informs\"", "\"inform\""),
            "/book/1/link/0/means",
        ),
        (
            "a meaning of a link to artifacts",
            item(&artifact(""), "\"depends\"", "\"depend\""),
            "/book/1/link/0/means",
        ),
        (
            "a strength of a cover",
            item(
                &artifact("cover = { strength = \"warn\", include = [\"src/**\"] }\n"),
                "\"warn\"",
                "\"wran\"",
            ),
            "/book/1/link/0/cover/strength",
        ),
        (
            "a comparison",
            item(&artifact("compare = \"lines\"\n"), "\"lines\"", "\"line\""),
            "/book/1/link/0/compare",
        ),
        (
            "what a file with no front matter is",
            item("without_front_matter = \"skip\"\n", "\"skip\"", "\"skp\""),
            "/book/1/without_front_matter",
        ),
        (
            "a key of a field",
            item(field, "required", "requird"),
            "/book/1/field/0/requird",
        ),
        (
            "a word of the keys",
            (
                two_books("").replacen("{ prefix = \"O\" }", "\"slug\"", 1),
                two_books("").replacen("{ prefix = \"O\" }", "\"slugg\"", 1),
            ),
            "/book/0/key",
        ),
    ];
    cases
        .into_iter()
        .map(|(name, (right, wrong), place)| (name, right, wrong, place))
        .collect()
}

#[test]
fn a_mistyped_word_of_a_declaration_fails_at_the_word() {
    let project = Project::new("files-mistyped");
    let schema = compile(&files_of(&project, &["schema"])["declaration"]);
    for (name, right, wrong, place) in mistyped_cases() {
        let value = |text: &str| {
            declaration_value(text).unwrap_or_else(|e| panic!("{name}: the case is no TOML: {e}"))
        };
        assert_eq!(
            schema.places(&value(&right)),
            Vec::<String>::new(),
            "{name}"
        );
        assert_eq!(schema.places(&value(&wrong)), [place], "{name}");
        assert!(
            declaration_is_read("files-mistyped-right", &right),
            "{name}"
        );
        assert!(
            !declaration_is_read("files-mistyped-wrong", &wrong),
            "{name}"
        );
    }
}

/// What of a project the schemas of `files` were held to: its declaration, the front
/// matter of each document of each book it declares, and (when asked) each record of
/// its ledger; with each that was refused, and where.
#[derive(Debug, Default)]
struct Held {
    documents: usize,
    records: usize,
    refused: Vec<String>,
}

impl Held {
    fn hold(&mut self, schema: &validate::Compiled, path: &Path, value: &Value) {
        let places = schema.places(value);
        if !places.is_empty() {
            self.refused
                .push(format!("{}: {}", path.display(), places.join(", ")));
        }
    }
}

/// Every `.md` file under `dir`, at any depth, in the order of their paths.
fn documents_under(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    // arch-lint: allow(no-sync-io) reason="a test with no async runtime reads the documents of a project"
    for entry in fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let path = entry.expect("an entry of a directory").path();
        // arch-lint: allow(no-sync-io) reason="a test with no async runtime reads the documents of a project"
        if path.is_dir() {
            found.extend(documents_under(&path));
        } else if path.extension().is_some_and(|ext| ext == "md") {
            found.push(path);
        }
    }
    found.sort();
    found
}

/// The declaration, the documents and (with `records`) the records of the project at
/// `root`, held to the schemas of `files` (the answer of `schema --front-matter` there).
/// The files are read as they are, and nothing is run.
fn held_to(root: &Path, files: &Value, records: bool) -> Held {
    let mut held = Held::default();
    let path = root.join(".whyshelf/books.toml");
    let declaration = declaration_value(&read(&path)).expect("the declaration is TOML");
    held.hold(&compile(&files["declaration"]), &path, &declaration);
    let books = declaration["book"]
        .as_array()
        .expect("the declaration has books");
    for book in books {
        let name = book["name"].as_str().expect("a book has a name");
        let dir = book["dir"].as_str().expect("a book has a directory");
        let schema = compile(&files["front_matter"][name]);
        for path in documents_under(&root.join(dir)) {
            held.hold(&schema, &path, &front_matter_of(&read(&path)));
            held.documents += 1;
        }
    }
    if records {
        let schema = compile(&files["record"]);
        let dir = root.join(".whyshelf/ledger");
        // arch-lint: allow(no-sync-io) reason="a test with no async runtime reads the ledger of a project"
        for entry in fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
            let path = entry.expect("an entry of the ledger").path();
            if path.extension().is_some_and(|ext| ext == "json") {
                let record: Value = serde_json::from_str(&read(&path)).expect("a record is JSON");
                held.hold(&schema, &path, &record);
                held.records += 1;
            }
        }
    }
    held
}

#[test]
fn the_sample_project_fits_the_shapes_schema_answers() {
    let sample = Project::empty("files-sample");
    let init = sample.run(&["init", "--template", "sample"]);
    assert_eq!(init.status.code(), Some(0), "{}", answer_of(&init));
    // Its documents approved, so that its ledger holds records as `judge` writes them.
    let approve = sample.run(&["judge", "approve", "F-1", "REQ-1", "DEC-1", "V-1"]);
    assert_eq!(
        approve.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&approve.stderr)
    );
    let files = files_of(&sample, &["schema", "--front-matter"]);
    let held = held_to(&sample.0, &files, true);
    assert!(held.refused.is_empty(), "{:#?}", held.refused);
    assert_eq!(held.documents, 4, "{held:?}");
    assert!(held.records >= 4, "{held:?}");
}

#[test]
fn this_repository_s_declaration_and_documents_fit_the_shapes_schema_answers() {
    let output = Command::new(env!("CARGO_BIN_EXE_whyshelf"))
        .arg("--root")
        .arg(workspace())
        .args(["schema", "--front-matter"])
        .output()
        .expect("the binary runs");
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let files = answer_of(&output)["files"].clone();
    // The records of this ledger are held to their schema in the two tests below.
    let held = held_to(&workspace(), &files, false);
    assert!(held.refused.is_empty(), "{:#?}", held.refused);
    assert!(held.documents > 0, "{held:?}");
}

/// The answer of the binary run with these arguments on this repository, as JSON.
fn run(args: &[&str]) -> serde_json::Value {
    let output = Command::new(env!("CARGO_BIN_EXE_whyshelf"))
        .arg("--root")
        .arg(workspace())
        .args(args)
        .output()
        .expect("the binary runs");
    serde_json::from_slice(&output.stdout).expect("the answer is JSON")
}

/// Every record of the repository's ledger is taken by the schema of a record: the
/// shape holds what every version so far wrote.
#[test]
fn every_record_of_the_repository_s_ledger_is_taken_by_the_schema_of_a_record() {
    let schema = run(&["schema"])["files"]["record"].clone();
    let record = validate::compile(&schema);
    let dir = workspace().join(".whyshelf/ledger");
    // arch-lint: allow(no-sync-io) reason="a test with no async runtime reads the ledger of the repository"
    let names: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("the ledger is a directory")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    assert!(!names.is_empty());
    let mut refused = Vec::new();
    for path in &names {
        let text = read(path);
        let value: serde_json::Value = serde_json::from_str(&text).expect("a record is JSON");
        if !record.accepts(&value) {
            refused.push(path.display().to_string());
        }
    }
    assert!(refused.is_empty(), "not taken: {refused:?}");
}

/// What the reader refuses the schema refuses too, on a record of the repository: a key
/// no form has, a version that is not the one written, a hash that is no hash.
#[test]
fn a_record_changed_so_that_the_reader_refuses_it_is_refused_by_the_schema() {
    let schema = run(&["schema"])["files"]["record"].clone();
    let record = validate::compile(&schema);
    let path = workspace()
        .join(".whyshelf/ledger")
        .join("01a1c3ab-b4ed-73a3-b256-57a0410ebfa4.json");
    let text = read(&path);
    let original: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(record.accepts(&original));
    let changes: [(&str, &str, serde_json::Value); 6] = [
        ("a key no form has", "extra", serde_json::json!(1)),
        ("a version not written", "v", serde_json::json!(2)),
        (
            "a hash that is no hash",
            "seen",
            serde_json::json!("sha1:abc"),
        ),
        ("a verb that is none", "verb", serde_json::json!("praise")),
        (
            "an identity that is no identity",
            "id",
            serde_json::json!("abc"),
        ),
        ("a time that is a text", "at", serde_json::json!("now")),
    ];
    for (name, key, value) in changes {
        let mut changed = original.clone();
        changed[key] = value;
        assert!(!record.accepts(&changed), "{name}");
    }
    let mut left_out = original.clone();
    left_out.as_object_mut().unwrap().remove("seen");
    assert!(!record.accepts(&left_out), "a record with no `seen`");
}

#[test]
fn the_declaration_of_the_tests_is_taken() {
    let project = Project::new("files-declaration-books");
    let files = files_of(&project, &["schema"]);
    let written: Value = toml::from_str(BOOKS).unwrap();
    assert!(accepts(&files["declaration"], &written));
    let written: Value = toml::from_str(RICH).unwrap();
    assert!(accepts(&files["declaration"], &written));
}

/// The front matter of a text of a document, as the value its YAML is.
fn front_matter_of(text: &str) -> Value {
    let inner = text
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---\n"))
        .map(|(front, _)| front)
        .expect("a document has a front matter");
    serde_norway::from_str(inner).expect("the front matter is YAML")
}

#[test]
fn the_examples_are_taken_by_the_reader_and_by_the_schemas() {
    let examples = workspace().join("schemas/examples");
    let books = read(&examples.join("books.toml"));
    let requirement = read(&examples.join("REQ-1.md"));

    let project = Project::empty("files-examples");
    for dir in [".whyshelf", "docs/findings", "docs/requirements", "src"] {
        // arch-lint: allow(no-sync-io) reason="a test with no async runtime makes a project of files"
        fs::create_dir_all(project.0.join(dir)).unwrap();
    }
    write(&project.0.join(".whyshelf/books.toml"), &books);
    write(&project.0.join("docs/requirements/REQ-1.md"), &requirement);
    write(&project.0.join("src/lib.rs"), "// the code\n");
    write(
        &project.0.join("docs/findings/F-1.md"),
        "---\nid: \"01a1c3ab-0000-7000-8000-000000000002\"\nkey: \"F-1\"\ntitle: \"A finding\"\n---\nWhat was seen.\n",
    );
    let check = project.run(&["check"]);
    assert_eq!(check.status.code(), Some(0), "{}", answer_of(&check));

    let files = files_of(&project, &["schema", "--front-matter"]);
    let declaration: Value = toml::from_str(&books).unwrap();
    assert!(accepts(&files["declaration"], &declaration));
    assert!(accepts(
        &files["front_matter"]["requirement"],
        &front_matter_of(&requirement)
    ));
}

#[test]
fn the_example_record_is_a_record_of_this_repository_s_ledger() {
    let from = workspace().join(".whyshelf/ledger").join(EXAMPLE_RECORD);
    let example = workspace().join("schemas/examples/record.json");
    let wanted = read(&from);
    compare_or_bless(&[Target {
        path: example,
        place: Place::Whole,
        rendered: wanted.clone(),
    }]);
    let record: Value = serde_json::from_str(&wanted).unwrap();
    let project = Project::new("files-example-record");
    let files = files_of(&project, &["schema"]);
    assert!(accepts(&files["record"], &record));
}

#[test]
fn the_files_of_the_schemas_directory_are_what_the_binary_gives() {
    let project = Project::new("files-generated");
    let files = files_of(&project, &["schema"]);
    let sample = Project::empty("files-generated-sample");
    let init = sample.run(&["init", "--template", "sample"]);
    assert_eq!(init.status.code(), Some(0));
    let sample_files = files_of(&sample, &["schema", "--front-matter"]);
    let dir = workspace().join("schemas");
    let generated = [
        ("declaration.json", pretty(&files["declaration"])),
        ("record.json", pretty(&files["record"])),
        (
            "sample/front-matter.json",
            pretty(&sample_files["front_matter"]),
        ),
    ];
    let targets: Vec<Target> = generated
        .into_iter()
        .map(|(name, rendered)| Target {
            path: dir.join(name),
            place: Place::Whole,
            rendered,
        })
        .collect();
    compare_or_bless(&targets);
}
