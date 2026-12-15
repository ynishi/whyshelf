//! The JSON form of every answer: one serde type per command, the same
//! type `schema` describes, so the schema and the output cannot drift apart.
//!
//! A report of the use cases holds domain values; this module writes them as data
//! an agent can read without knowing Rust: a document is `{id, key}`, a state is a
//! word, a cause has a `kind` word, the document it names, and a sentence.

use schemars::JsonSchema;
use serde::Serialize;
use serde_json::Value;
use whyshelf_core::app::shelf::{FrontMatterShapes, GateReport, Names};
use whyshelf_core::domain::location::RelPath;
use whyshelf_core::domain::shelf::ledger::record_shape;
use whyshelf_infra::shelf::books::declaration_schema;
use whyshelf_infra::shelf::{BOOKS_FILE, record_file_title};

use super::answers::FlagWithoutLong;

/// The answer of `stats`. The measures and the order of every list are defined on
/// the page of `whyshelf_core::domain::shelf::stats`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct StatsOut {
    /// The `--since` as it was given; null without it.
    pub since: Option<String>,
    /// The approvals, revoked ones included, per document and per book.
    pub approvals: ApprovalsOut,
    /// Per book, the milliseconds from a document's identity to its first approval
    /// that is not revoked.
    pub pending: Vec<BookPendingOut>,
    /// The runs of `judge`: the decisions that share their time and their actor.
    pub runs: RunsOut,
    /// The documents and artifacts whose pinned hash differed under an approval made
    /// again from the approval before it, the most counted first.
    pub origins: Vec<OriginCountOut>,
    /// What is wrong around the documents.
    pub health: HealthOut,
    /// The same measures as text for a person (`jq -r .drawing`), made from this
    /// answer alone, so the same answer is the same text: it reads no clock and no
    /// time zone.
    ///
    /// Five headed sections, one after another, a blank line between two: the
    /// approvals per book, the documents approved again most often, the pending time
    /// per book, the runs of `judge` with the largest of them, and the origins under
    /// approvals made again.
    ///
    /// ```text
    /// Approvals per book
    ///   book      approvals  again  revoked  documents
    ///   decision          4      1        0          3
    ///
    /// Approved again most often
    ///   again  approvals  document
    ///       1          2  decision:DEC-1
    ///
    /// Pending per book, from a document's identity to its first approval
    ///   book      count  median    p90    max
    ///   decision      3     13m  2h 5m  2h 5m
    ///
    /// Runs of judge
    ///   count  median  p90  max
    ///       2       1    2    2
    ///   largest
    ///     size  actor  at
    ///        2  ann    2026-11-10T03:12:45Z
    ///
    /// Origins under approvals made again
    ///   count  origin
    ///       1  decision:DEC-2
    /// ```
    ///
    /// Lists: the documents approved again are those of `approvals.docs` approved again at
    /// least once, the most first. Of them, of the largest runs and of the origins,
    /// only the first few are drawn. A list drawn short says so in its heading, with
    /// `(<drawn> of <all>)` after it (for the largest runs, `<all>` is every run); a
    /// heading writes no count otherwise.
    ///
    /// Values: a duration is hours and minutes, the seconds left out (`2h 13m`,
    /// `13m`), and `< 1m` under a minute either way; a minute or more is after `-`
    /// when the identity carries a later time than the approval. A time is RFC 3339 in
    /// UTC, to the second; a time RFC 3339 cannot write (before the year 0, or past
    /// the last instant that can be written, late in the year 9999) is
    /// `unix ms <millis>`, never a text that looks like a time and is none. A value
    /// the answer does not have is `-`. A document is its key, or its identity when it
    /// is no valid document now; the documents of no book are under `(no book)`. An
    /// artifact is its name, after `<space>:` when its space is not `file`. A section
    /// with nothing to count says so in a line of its own.
    ///
    /// Columns: widths are display widths (Unicode's East Asian width: a CJK
    /// character takes two columns), so a column of names in any script stays
    /// aligned. Numbers are aligned to the right of their column, words to the left. A
    /// column of words that is not the last is cut to a bound, and the last column is
    /// cut to fit the line. A cut ends in `…` and falls between two characters, which
    /// may split a character made of several (an emoji with a modifier, a letter with
    /// a combining accent).
    pub drawing: String,
}

/// The approvals, per document and per book.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ApprovalsOut {
    /// Each document with an approval, the most approved again first, then by key.
    pub docs: Vec<DocApprovalsOut>,
    /// Each book in the order of the declaration, then (`book` null) the documents
    /// that are no valid document now.
    pub books: Vec<BookApprovalsOut>,
}

/// The approvals of one document.
#[derive(Debug, Serialize, JsonSchema)]
pub struct DocApprovalsOut {
    /// The document.
    pub doc: DocRef,
    /// Its approvals, revoked or not.
    pub approvals: usize,
    /// Those after an earlier approval of it that is not revoked.
    pub again: usize,
    /// Those revoked.
    pub revoked: usize,
}

/// The approvals of the documents of one book.
#[derive(Debug, Serialize, JsonSchema)]
pub struct BookApprovalsOut {
    /// The book; null for the documents that are no valid document now.
    pub book: Option<String>,
    /// Its documents with an approval.
    pub docs: usize,
    /// Their approvals, revoked or not.
    pub approvals: usize,
    /// Those after an earlier approval of the same document that is not revoked.
    pub again: usize,
    /// Those revoked.
    pub revoked: usize,
}

/// The pending times of one book.
#[derive(Debug, Serialize, JsonSchema)]
pub struct BookPendingOut {
    /// The book; null for the documents that are no valid document now.
    pub book: Option<String>,
    /// How many documents were approved.
    pub count: usize,
    /// The median, nearest-rank, in milliseconds; null when none.
    pub median_ms: Option<i64>,
    /// The 90th percentile, nearest-rank, in milliseconds; null when none.
    pub p90_ms: Option<i64>,
    /// The longest, in milliseconds; null when none.
    pub max_ms: Option<i64>,
}

/// The runs of `judge`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct RunsOut {
    /// How many runs.
    pub count: usize,
    /// The median number of decisions of a run, nearest-rank; null when none.
    pub median: Option<i64>,
    /// The 90th percentile of the same, nearest-rank; null when none.
    pub p90: Option<i64>,
    /// The most decisions of a run; null when none.
    pub max: Option<i64>,
    /// The largest runs, the largest first, then the earliest.
    pub largest: Vec<RunOut>,
}

/// One run.
#[derive(Debug, Serialize, JsonSchema)]
pub struct RunOut {
    /// When (unix milliseconds).
    pub at: i64,
    /// Who.
    pub actor: String,
    /// How many decisions.
    pub size: usize,
}

/// A document or an artifact that changed under approvals made again.
#[derive(Debug, Serialize, JsonSchema)]
pub struct OriginCountOut {
    /// What it is.
    pub origin: ChangedOut,
    /// Under how many approvals made again.
    pub count: usize,
}

/// What an origin over time is: a document or an artifact, written as `stale`'s
/// origins write them.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChangedOut {
    /// A document (its key is null when no valid document has it now).
    Doc(DocNamed),
    /// An artifact.
    Artifact(ArtifactNamed),
}

/// The JSON Schema of every answer, and of what a command reads.
#[derive(Debug, Serialize)]
pub struct SchemasOut {
    /// The version of the answers these schemas describe.
    pub version: u32,
    /// By command.
    pub outputs: serde_json::Map<String, Value>,
    /// What a command reads, by command: the shape of one line of the file of
    /// `new --from`.
    pub inputs: serde_json::Map<String, Value>,
    /// The files a project holds that whyshelf reads: what each may hold.
    pub files: FilesOut,
}

/// The JSON Schema of the files whyshelf reads, in the draft named by each `$schema`.
#[derive(Debug, Serialize)]
pub struct FilesOut {
    /// The declaration of the books, `.whyshelf/books.toml`: as a person writes it in
    /// TOML, shown here as JSON.
    pub declaration: Value,
    /// A record of the ledger, `.whyshelf/ledger/<id>.json`: written by `judge`, never by
    /// a person.
    pub record: Value,
    /// The front matter of a document, by book, made from the declaration; null unless
    /// `--front-matter` is given.
    pub front_matter: Option<std::collections::BTreeMap<String, Value>>,
}

/// The JSON Schema of every answer, by command, and of the files whyshelf reads, with
/// no schema of a front matter (`files.front_matter` is null). The answers and what a
/// command reads are those the commands declare where they are defined
/// (`books::args::declared`), each answer with the version every printed answer has;
/// none when a declaration names a flag the command line holds with no long.
pub fn schemas() -> Result<SchemasOut, FlagWithoutLong> {
    let declared = super::args::declared()?;
    let outputs = declared
        .outputs
        .into_iter()
        .map(|answer| (answer.key, versioned_schema(answer.schema.to_value())))
        .collect();
    let inputs = declared
        .inputs
        .into_iter()
        .map(|(key, schema)| (key, schema.to_value()))
        .collect();
    Ok(SchemasOut {
        version: FORMAT_VERSION,
        outputs,
        inputs,
        files: FilesOut {
            declaration: shape::titled(declaration_schema(), RelPath::from(BOOKS_FILE).as_str()),
            record: shape::file_schema(&record_shape(), &record_file_title()),
            front_matter: None,
        },
    })
}

/// What [`schemas`] answers, and under `files.front_matter` the schema of the front
/// matter of each book of `shapes` (`schema --front-matter`).
pub fn schemas_with_front_matter(
    shapes: &FrontMatterShapes,
) -> Result<SchemasOut, FlagWithoutLong> {
    let mut answer = schemas()?;
    answer.files.front_matter = Some(front_matter_schemas(shapes));
    Ok(answer)
}

/// The schema of the front matter of each book, by the name of the book: titled as
/// the files of the book are found.
fn front_matter_schemas(shapes: &FrontMatterShapes) -> std::collections::BTreeMap<String, Value> {
    shapes
        .books
        .iter()
        .map(|book| {
            let title = format!("{} front matter, under {}", book.book, book.dir);
            (
                book.book.to_string(),
                shape::file_schema(&book.file, &title),
            )
        })
        .collect()
}

/// The version of the JSON every command prints, as the `version` field of each
/// answer.
///
/// Why: a reader (often an agent) can tell which shape it has. Changes within a
/// version only add: a new field, a new word in a field that holds words. Anything
/// else is a new version.
///
/// Version 2 (0.6.0) removed what told exemptions: of `check`, the keys `exempt`,
/// `exemption_unneeded`, `exemption_repeated`, `artifact_exempt`,
/// `artifact_exemption_unneeded` and `artifact_exemption_repeated`, and the `next` and
/// `steps` of each entry of `uncovered` and `artifact_uncovered` (which tell a `detail`
/// instead); of `cover`, the count `exempt` of a link, the keys `exempt`,
/// `exemption_unneeded` and `exemption_repeated`, the `exemption` of a name and of a
/// part, the word `exempt` of `stands`, and the `next` and `steps` of each entry of
/// `uncovered` (which tells a `detail` instead); of a notice of a document, the words
/// `exempt`, `exemption_unneeded` and `exemption_repeated` and the field `why`; of the
/// effect of a step, the scopes `named_records` and `every_surplus_exemption` and the
/// writes `withdrawal` and `exemption`; of `schema`, the answers of `judge exempt` and
/// `judge withdraw --surplus`; of `guide`, the verb `exempt` of a command. Version 2 also
/// changed `map`: each field has the form of its type, told apart by `type` (an enum
/// carries `words`, a field of tags `vocabulary`, any other type neither), so the `words`
/// of a field that is no enum is gone.
pub const FORMAT_VERSION: u32 = 2;

/// An answer with its `version` field, the one place every printed answer passes.
pub fn versioned(answer: Value) -> Value {
    match answer {
        Value::Object(mut fields) => {
            fields.insert("version".to_owned(), Value::from(FORMAT_VERSION));
            Value::Object(fields)
        }
        other => other,
    }
}

/// A schema of an answer, with the `version` field `versioned` adds, in `properties`
/// and in `required`. An answer of one flattened enum alone has neither at its top
/// level (its fields are in each branch), so both are made when they are not there.
fn versioned_schema(mut schema: Value) -> Value {
    if let Value::Object(fields) = &mut schema {
        if let Value::Object(properties) = fields
            .entry("properties")
            .or_insert_with(|| serde_json::json!({}))
        {
            properties.insert(
                "version".to_owned(),
                serde_json::json!({ "type": "integer", "const": FORMAT_VERSION }),
            );
        }
        if let Value::Array(required) = fields
            .entry("required")
            .or_insert_with(|| serde_json::json!([]))
        {
            required.push(Value::from("version"));
        }
    }
    schema
}

/// The answer of `gate`: the answer its mapper makes ([`gate::answer`]), with the text
/// written into it from that answer and the report ([`gate_text::text`]). The two meet
/// here, so the text reads the answer's types and the mapper does not use the text.
/// `root` is the `--root` the run had.
pub fn gate(report: &GateReport, root: NextRoot<'_>) -> gate::GateOut {
    let mut out = gate::answer(report, root);
    out.text = gate_text::text(&out, &gate_text::facts(report));
    out
}

/// Writes identities as `{id, key}` with the keys of one report.
struct Namer<'a>(&'a Names);

/// The root `init` or `stale` ran with, as the `next` commands are to carry it.
#[derive(Debug, Clone, Copy)]
pub enum NextRoot<'a> {
    /// No `--root`: the commands carry none.
    Current,
    /// `--root` as typed: each command carries `--root=<it>`, one shell word.
    Given(&'a str),
    /// A `--root` that is no UTF-8 text: no command can be written with it, so
    /// none is given (the command line says so on stderr).
    NotText,
}

mod amendment;
mod cause;
mod check;
mod contrast;
mod cover;
mod diagram;
mod doc;
mod doctor;
mod error;
mod fmt;
pub mod gate;
mod gate_text;
mod get;
mod guide;
mod impact;
mod init;
mod judge;
mod map;
mod moves;
mod named;
mod new;
mod next;
mod place;
mod reach;
mod rekey;
mod related;
mod shape;
mod snapshot;
mod stale;
mod stats;
mod status;
mod step;
mod summary;
mod topic;
mod trace;
mod units;
mod unlinked;
mod unmet;
mod untold;
mod vocabulary;
mod words;

pub use amendment::{
    AmendedOut, AmendmentsOut, amended, amended_warnings, amendments, amendments_warnings,
};
pub use cause::{AbsentOut, CauseOut, MovedNameOut, NoticeOut, UnknownOut};
pub use check::{BooksCheckOut, books_check, check_notes, check_warnings};
pub use contrast::{ContrastOut, contrast};
pub use cover::{CoverOut, cover};
pub use doc::{HealthOut, LinkOut, LinkTargetOut, RootOut, RowOut, store_warnings};
pub use doctor::{DoctorOut, doctor};
pub use error::{ClassOut, ErrorOut, error, messages_of, own_error};
pub use fmt::{FmtOut, fmt, fmt_warnings};
pub use get::{GetOut, get};
pub(in crate::books) use guide::GuideError;
pub use guide::{GuideOut, guide};
pub use impact::{ImpactOut, WithinAnswer, impact, impact_within};
pub use init::{InitOut, init_warnings, initialized};
pub use judge::{
    ChosenApprovedOut, DeclaredAllOut, JudgedAllOut, MovedAllOut, MovedPrefixOut,
    ReinterpretedAllOut, WithdrawnOut, chosen_approved, chosen_approved_warnings, judged,
    judged_warnings, moved, moved_prefix, reinterpreted, same_meaning, withdrawn,
};
pub use map::{MapOut, map};
pub use moves::{MovesOut, moves};
pub use named::{ArtifactNamed, DocNamed, DocRef};
pub use new::{CreatedOut, NewManyOut, created, new_many};
pub use reach::{ReachOut, reach, reach_warnings};
pub use rekey::{RekeyOut, rekey};
pub use related::{RelatedOut, related};
pub use snapshot::{ApprovedOut, DiffOut, approved, diff};
pub use stale::{StaleOut, stale, stale_warnings};
pub use stats::stats;
pub use status::{StatusOut, status};
pub use topic::GuideTopic;
pub use trace::{TraceOut, trace};
pub use units::{UnitsOut, units, units_warnings};
pub use unlinked::{UnlinkedOut, unlinked};
pub use vocabulary::{VocabularyOut, vocabulary};
use words::shell_word;
pub use words::{readers, standing};

#[cfg(test)]
use doc::artifact_target;
#[cfg(test)]
use map::KeyGrammarOut;
#[cfg(test)]
use snapshot::{DiffItemOut, diff_item, retrieval};
#[cfg(test)]
use whyshelf_core::app::shelf::{MapReport, Unknown};
#[cfg(test)]
use whyshelf_core::domain::shelf::freshness::{Cause, Freshness, Standing};
#[cfg(test)]
use whyshelf_core::domain::shelf::ledger::Record;
#[cfg(test)]
use whyshelf_core::domain::shelf::schema::{BookName, KeyPattern};
#[cfg(test)]
use whyshelf_core::domain::shelf::snapshot::{ItemKind, Retrieval};

#[cfg(test)]
mod cause_tests;
#[cfg(test)]
mod comparison_tests;
#[cfg(test)]
mod cover_tests;
#[cfg(test)]
mod doctor_tests;
#[cfg(test)]
mod gate_out_tests;
#[cfg(test)]
mod gate_tests;
#[cfg(test)]
mod gate_text_tests;
#[cfg(test)]
mod get_tests;
#[cfg(test)]
mod judge_tests;
#[cfg(test)]
mod map_tests;
#[cfg(test)]
mod related_tests;
#[cfg(test)]
mod same_meaning_tests;
#[cfg(test)]
mod shape_tests;
#[cfg(test)]
mod stale_tests;
#[cfg(test)]
mod stats_tests;
#[cfg(test)]
mod store_tests;
#[cfg(test)]
mod unmet_tests;
#[cfg(test)]
mod untold_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_schema_covers_every_answer_with_its_version() {
        let schemas = schemas().unwrap();
        assert_eq!(schemas.version, FORMAT_VERSION);
        let outputs = schemas.outputs;
        for (command, schema) in &outputs {
            let schema = serde_json::to_string(schema).unwrap();
            assert!(schema.contains("\"version\""), "{command} has no version");
        }
        let new = serde_json::to_string(&outputs["new"]).unwrap();
        for field in ["doc", "file", "unresolved_links", "written", "why"] {
            assert!(new.contains(&format!("\"{field}\"")), "{field}");
        }
        // The rule of a run is one of two words, in `judged` and in `left_out`.
        let chosen = serde_json::to_string(&outputs["judge approve --pending"]).unwrap();
        for word in ["\"const\":\"stale\"", "\"const\":\"pending\"", "\"rule\""] {
            assert!(chosen.contains(word), "{word}");
        }
        // The run is counted in a field of its own, beside the lists.
        for field in ["summary", "approved", "expired", "origins"] {
            assert!(chosen.contains(&format!("\"{field}\"")), "{field}");
        }
        let init = serde_json::to_string(&outputs["init"]).unwrap();
        for field in ["declaration", "documents", "key", "path", "next"] {
            assert!(init.contains(&format!("\"{field}\"")), "{field}");
        }
        let fmt = serde_json::to_string(&outputs["fmt"]).unwrap();
        for field in [
            "rewritten",
            "in_form",
            "not_in_form",
            "left_alone",
            "reason",
        ] {
            assert!(fmt.contains(&format!("\"{field}\"")), "{field}");
        }
        let judge = serde_json::to_string(&outputs["judge"]).unwrap();
        for field in ["judged", "left_out", "reason", "approval"] {
            assert!(judge.contains(&format!("\"{field}\"")), "{field}");
        }
        let error = serde_json::to_string(&outputs["error"]).unwrap();
        assert!(error.contains("\"problems\""));
        let diff = serde_json::to_string(&outputs["diff"]).unwrap();
        for field in ["approved_hash", "current_hash", "retrieval", "diff"] {
            assert!(diff.contains(field), "{field}");
        }
        let stats = serde_json::to_string(&outputs["stats"]).unwrap();
        for field in [
            "since",
            "approvals",
            "again",
            "revoked",
            "pending",
            "median_ms",
            "p90_ms",
            "runs",
            "largest",
            "origins",
            "health",
            "drawing",
        ] {
            assert!(stats.contains(&format!("\"{field}\"")), "{field}");
        }
        // What a walk could not follow is two counts, and the rest of a reach its lists.
        let reach = serde_json::to_string(&outputs["reach"]).unwrap();
        for field in [
            "docs",
            "named",
            "artifacts",
            "place",
            "files",
            "unplaced",
            "gone",
            "untold",
            "invalid",
            "unreadable",
            "health",
        ] {
            assert!(reach.contains(&format!("\"{field}\"")), "{field}");
        }
        // A cause names the artifact it is about, beside the fields it had.
        let stale = serde_json::to_string(&outputs["stale"]).unwrap();
        for field in ["kind", "severity", "upstream", "link", "detail", "artifact"] {
            assert!(stale.contains(&format!("\"{field}\"")), "{field}");
        }
        // The division is an answer of its own, and the list of `stale` is as it was.
        let units = serde_json::to_string(&outputs["units"]).unwrap();
        assert!(units.contains("\"version\""));
        for field in [
            "units",
            "documents",
            "standing",
            "files",
            "artifacts",
            "place",
            "waits_on",
            "waits",
            "hold",
            "status",
            "unplaced",
            "why",
            "untold",
            "invalid",
            "unreadable",
            "health",
        ] {
            assert!(units.contains(&format!("\"{field}\"")), "{field}");
        }
        for field in ["units", "waits_on"] {
            assert!(!stale.contains(&format!("\"{field}\"")), "{field}");
        }
        // Each origin's commands with what each does, and the topic of the guide.
        for field in ["steps", "effect", "scope", "writes", "expiry", "guide"] {
            assert!(stale.contains(&format!("\"{field}\"")), "{field}");
        }
        let guide = serde_json::to_string(&outputs["guide"]).unwrap();
        for field in ["topic", "topics", "text", "commands"] {
            assert!(guide.contains(&format!("\"{field}\"")), "{field}");
        }
    }

    #[test]
    fn every_answer_has_its_version_required_whatever_its_shape() {
        let outputs = schemas().unwrap().outputs;
        for (command, schema) in &outputs {
            let required = schema["required"].as_array();
            assert!(
                required.is_some_and(|fields| fields.iter().any(|field| field == "version")),
                "{command}: `version` is not required"
            );
            assert_eq!(
                schema["properties"]["version"]["const"], FORMAT_VERSION,
                "{command}"
            );
        }
    }

    #[test]
    fn a_root_is_one_shell_word_in_the_next_commands() {
        assert_eq!(shell_word("../my-project"), "../my-project");
        assert_eq!(shell_word("/tmp/a b"), "'/tmp/a b'");
        assert_eq!(shell_word("it's"), r"'it'\''s'");
        assert_eq!(shell_word(""), "''");
    }

    #[test]
    fn a_retrieval_shows_text_only_when_it_was_read_as_utf8() {
        let read = retrieval(&Retrieval::Read(b"text\n".to_vec()));
        assert_eq!(
            (read.state, read.text.as_deref(), read.bytes),
            ("read", Some("text\n"), Some(5))
        );
        let binary = retrieval(&Retrieval::Read(vec![0xff, 0xfe]));
        assert_eq!((binary.text, binary.bytes), (None, Some(2)));
        let none = retrieval(&Retrieval::NoAddress);
        assert_eq!((none.state, none.bytes), ("no_address", None));
    }
}
