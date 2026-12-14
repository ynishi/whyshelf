//! The file `new --from` reads: JSON lines, one object per line, each the request of
//! one new document of a run.
//!
//! ```text
//!   {"book": "note", "as": "a", "entries": {"title": "First"}, "body": "Text."}
//!   {"book": "note", "key": "N-9", "entries": {"title": "Second", "base": [{"as": "a"}, "N-1"]}}
//! ```
//!
//! A line is a [`NewLineIn`]: the `book`, the `key` (the book's next number when left
//! out), the `as` name the other lines of the file link to it by (never written to its
//! file), its `entries` and its `body`. An entry is a text, a truth value, a whole
//! number, `null` (no value), or a list of items; an item of a link to documents is a key, or
//! `{"as": "<name>"}`, the document of the line of that name. The use case reads each
//! value by the type its book declares ([`whyshelf_core::app::shelf::EntryInput`]),
//! and the domain judges every line before anything is written.
//!
//! A line that is not an object of this shape is a problem of its own with the number
//! of the line in the file (blank lines are skipped and counted); every such line is
//! told in one answer, and nothing is written. The number is the one the use case
//! gives every problem of the row.
//!
//! An entry written twice in one object is kept twice, so the use case says it is
//! given twice (as it does for `new` with the entry twice on the command line); the
//! reader of the line drops nothing.
//!
//! The file of a draft of `related --draft` is read here too, by the same reading of a
//! file or of the standard input (`read_text`), whole, as text.

use std::borrow::Cow;
use std::fmt;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Deserialize;
use serde::de::{Deserializer, MapAccess, Visitor};
use tokio::io::AsyncReadExt;
use whyshelf_core::app::shelf::{EntryInput, ItemInput, NewDocRequest};
use whyshelf_core::domain::nonempty::NonEmptyVec;
use whyshelf_core::domain::shelf::schema::BookName;

/// One line of the file `new --from` reads: a new document of the run.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NewLineIn {
    /// The book of the document.
    pub book: String,
    /// The key. Left out, it is the next number of the book (a book of slugs needs
    /// one), passed over for the keys the file asks for and the files that are there.
    pub key: Option<String>,
    /// The name the other lines of the file link to this document by. It is never
    /// written to the file of the document.
    #[serde(rename = "as")]
    pub name: Option<String>,
    /// The entries of the front matter, by name (`id` and `key` are whyshelf's). Left
    /// out, there are none.
    #[serde(default)]
    pub entries: EntriesIn,
    /// The body.
    pub body: Option<String>,
}

/// The entries of a line: an object, kept as the list of its pairs so that a name
/// written twice is not dropped.
#[derive(Debug, Default)]
pub struct EntriesIn(pub Vec<(String, EntryIn)>);

impl<'de> Deserialize<'de> for EntriesIn {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Pairs;
        impl<'de> Visitor<'de> for Pairs {
            type Value = EntriesIn;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an object of entries")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<EntriesIn, A::Error> {
                let mut pairs = Vec::new();
                while let Some(pair) = map.next_entry::<String, EntryIn>()? {
                    pairs.push(pair);
                }
                Ok(EntriesIn(pairs))
            }
        }
        deserializer.deserialize_map(Pairs)
    }
}

impl JsonSchema for EntriesIn {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("EntriesIn")
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "The entries of the front matter, by name.",
            "type": "object",
            "additionalProperties": generator.subschema_for::<EntryIn>()
        })
    }
}

/// The value of one entry of a line.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum EntryIn {
    /// No value (`null`): an entry left with nothing, as `key:` is in a document. It
    /// has no meaning of its own here; an entry that says nothing is not written.
    Null,
    /// A text; for a list field or a link, `a,b` is a list.
    Text(String),
    /// A truth value.
    Bool(bool),
    /// A whole number.
    Integer(i64),
    /// A list: the items of a list field or a link.
    List(Vec<ItemIn>),
}

/// One item of a list.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum ItemIn {
    /// A text: a key in a link to documents.
    Key(String),
    /// The document of the line of this name (`as`), in a link to documents only.
    Named(NamedIn),
}

/// `{"as": "<name>"}`: the document of the line of that name.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NamedIn {
    /// The name.
    #[serde(rename = "as")]
    pub name: String,
}

/// Why the file of `--from` gives no run, though it was read: one or more messages for
/// the human, and one problem for each line that is none, with the number of its line.
/// The command line answers it as
/// [`OwnError::Lines`](super::own_error::OwnError::Lines).
#[derive(Debug)]
pub struct LinesRefused {
    /// What is wrong, as a person reads it.
    pub messages: Vec<String>,
    /// One for each line that cannot be read, `row <n>: <why>`.
    pub problems: Vec<String>,
}

/// The file of `new --from` or of `related --draft` could not be read at all (it is not
/// there, may not be read, is not UTF-8, or the standard input failed). The command
/// line answers it as
/// [`OwnError::FromUnreadable`](super::own_error::OwnError::FromUnreadable) or
/// [`OwnError::DraftUnreadable`](super::own_error::OwnError::DraftUnreadable).
#[derive(Debug)]
pub struct Unreadable {
    /// What was being read, as the person gave it: `--from <path>`, `--draft <path>`.
    from: String,
    /// What was wrong.
    source: std::io::Error,
}

impl fmt::Display for Unreadable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: cannot read it", self.from)
    }
}

impl std::error::Error for Unreadable {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.source)
    }
}

/// Why the file of `--from` gives no run: it could not be read, it was read and is no
/// run, or it was read and has no line to write. The command line answers each as its
/// case of
/// [`OwnError`](super::own_error::OwnError).
#[derive(Debug)]
pub enum FromRefused {
    /// The file could not be read.
    Unreadable(Unreadable),
    /// The file was read and is no run.
    Lines(LinesRefused),
    /// The file was read and has no line to write: it is empty, or its lines are blank.
    NoLine {
        /// The path, as typed.
        path: String,
    },
}

/// The path that stands for the standard input, in `new --from` and `related --draft`:
/// the one place the mark is written, for the reader of a file here and the helps of
/// both.
pub(crate) const STDIN_PATH: &str = "-";

/// Where a text a command names is read from: the standard input, or a file by its path
/// as typed. [`TextSource::typed`] is the one place a path as typed is told apart from
/// [`STDIN_PATH`]; what follows matches on the variant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextSource {
    /// The standard input, which can be read once.
    Stdin,
    /// The file at this path, as typed (from the directory the command runs in).
    File(String),
}

impl TextSource {
    /// The source a path as typed names: [`STDIN_PATH`] is the standard input, any other
    /// path a file.
    pub fn typed(path: &str) -> Self {
        if path == STDIN_PATH {
            Self::Stdin
        } else {
            Self::File(path.to_owned())
        }
    }

    /// The path as it is typed: [`STDIN_PATH`] for the standard input.
    pub fn as_typed(&self) -> &str {
        match self {
            Self::Stdin => STDIN_PATH,
            Self::File(path) => path,
        }
    }
}

impl std::fmt::Display for TextSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_typed())
    }
}

/// The whole text of `source`, or why it cannot be read, told as `said` (what was being
/// read, as the person gave it): the one reading of a text a command names, for
/// `new --from` and `related --draft`.
pub(crate) async fn read_text(source: &TextSource, said: String) -> Result<String, Unreadable> {
    let unreadable = |source: std::io::Error| Unreadable { from: said, source };
    match source {
        TextSource::Stdin => {
            let mut text = String::new();
            tokio::io::stdin()
                .read_to_string(&mut text)
                .await
                .map_err(unreadable)?;
            Ok(text)
        }
        TextSource::File(path) => tokio::fs::read_to_string(path).await.map_err(unreadable),
    }
}

/// The requests of the file `path` ([`STDIN_PATH`] is the standard input), one per line
/// that is not blank, or why the file gives none.
pub async fn requests_from(path: &str) -> Result<NonEmptyVec<NewDocRequest>, FromRefused> {
    let text = read_text(&TextSource::typed(path), format!("--from {path}"))
        .await
        .map_err(FromRefused::Unreadable)?;
    let requests = requests_of(&text).map_err(|problems| {
        FromRefused::Lines(LinesRefused {
            messages: vec![format!(
                "--from {path}: {} line{} cannot be read; nothing was written",
                problems.len(),
                if problems.len() == 1 { "" } else { "s" }
            )],
            problems,
        })
    })?;
    NonEmptyVec::from_vec(requests).map_err(|_| FromRefused::NoLine {
        path: path.to_owned(),
    })
}

/// The requests of the lines of `text`: a request for each line that is not blank,
/// numbered by the line (blank lines counted from 1), or every line that cannot be
/// read, with why.
pub fn requests_of(text: &str) -> Result<Vec<NewDocRequest>, Vec<String>> {
    let mut requests = Vec::new();
    let mut problems = Vec::new();
    for (at, line) in text.lines().enumerate() {
        let row = at + 1;
        if line.trim().is_empty() {
            continue;
        }
        let read = serde_json::from_str::<NewLineIn>(line)
            .map_err(|error| error.to_string())
            .and_then(|line| request_of(row, line));
        match read {
            Ok(request) => requests.push(request),
            Err(why) => problems.push(format!("row {row}: {why}")),
        }
    }
    if problems.is_empty() {
        Ok(requests)
    } else {
        Err(problems)
    }
}

/// The request of one line, numbered `row`.
fn request_of(row: usize, line: NewLineIn) -> Result<NewDocRequest, String> {
    let book = BookName::new(&line.book).map_err(|e| format!("book `{}`: {e}", line.book))?;
    Ok(NewDocRequest {
        row,
        book,
        key: line.key,
        name: line.name,
        entries: line
            .entries
            .0
            .into_iter()
            .map(|(name, entry)| (name, input_of(entry)))
            .collect(),
        items: Vec::new(),
        body: line.body.unwrap_or_default(),
    })
}

/// The value of an entry as the use case takes it.
fn input_of(entry: EntryIn) -> EntryInput {
    match entry {
        EntryIn::Null => EntryInput::Null,
        EntryIn::Text(text) => EntryInput::Text(text),
        EntryIn::Bool(b) => EntryInput::Bool(b),
        EntryIn::Integer(n) => EntryInput::Integer(n),
        EntryIn::List(items) => EntryInput::Items(
            items
                .into_iter()
                .map(|item| match item {
                    ItemIn::Key(key) => ItemInput::Text(key),
                    ItemIn::Named(NamedIn { name }) => ItemInput::Named(name),
                })
                .collect(),
        ),
    }
}
