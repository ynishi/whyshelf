//! The declaration of the books: `.whyshelf/books.toml`.
//!
//! ```toml
//! [[book]]
//! name = "finding"
//! dir = "docs/findings"
//! key = { prefix = "F" }          # keys F-1, F-2, F-name; or key = "slug"
//! include = ["**/*.md"]            # optional: globs relative to dir; default every .md
//! exclude = ["archive/**"]         # optional: globs relative to dir; default none
//! without_front_matter = "skip"    # optional: "invalid" (default) or "skip"
//! description = "what was seen"    # optional: one line, not blank; `whyshelf map` shows it
//!
//! [[book.field]]
//! name = "severity"
//! type = { enum = ["low", "high"] } # or "text", "line", "integer", "bool", "list"
//! required = true                  # default false; a blank text or an empty list counts as none
//!
//! [[book.field]]
//! name = "about"
//! type = { tags = "topics" }       # a set of words of the vocabulary `topics`, below
//!
//! [[vocabulary]]                   # optional: words declared once, for every book
//! name = "topics"
//! words = ["gate", "ledger"]       # each once, in the grammar of the words of an enum
//!
//! [[book]]
//! name = "spec"
//! dir = "docs/specs"
//! key = { prefix = "S" }
//!
//! [[book.link]]
//! name = "grounds"
//! target = "finding"
//! count = "at-least-one"           # "one", "optional", "many" (default), "at-least-one"
//! means = "depends"                # "depends", "informs", "replaces"
//! cover = "warn"                   # "error" (or true), "warn", false (default)
//!
//! [[book.link]]
//! name = "tests"
//! target = "artifact"              # things outside the documents, by name in a space
//! space = "file"                   # the space: one an adapter offers
//! means = "depends"                # "depends" or "informs" (an artifact replaces nothing)
//! compare = "lines"                # "bytes" (default), "lines" or "presence"
//! ignore = ["//"]                  # for "lines": the lines it leaves out
//! cover = { strength = "error", include = ["src/**/*.rs"], exclude = ["src/gen/**"] }
//!                                  # optional: every name of the space the selection takes
//!                                  # is expected to be reached by a document (a space that
//!                                  # lists its names: `file`); `strength` "error" (default)
//!                                  # or "warn"; `exclude` optional; `parts = { whole =
//!                                  # "<link>" }` optional: each part the listing cannot
//!                                  # list whole is expected to be reached whole through
//!                                  # that link of the book (one that depends and reads
//!                                  # the content); `parts = { whole = "<link>",
//!                                  # strength = "warn" }` lists a part no document
//!                                  # reaches as a warning under an "error" cover
//!                                  # (`strength` of `parts`: "warn", or "error" under
//!                                  # an "error" cover; the cover's when not written)
//!
//! [[book.link]]
//! name = "code"
//! target = "artifact"
//! preset = "rust"                  # the values of a preset; each value written here wins
//!
//! [[preset]]                       # a preset of the project
//! name = "rust"
//! from = "file"                    # optional: a built-in preset or another of the project
//! compare = "lines"                # any of space, compare, ignore and means
//! ignore = ["//"]
//!
//! [defaults]
//! artifact = "file"                # the preset of a link to artifacts that names
//!                                  # neither a preset nor a space; none when not written
//!
//! [[group]]                        # optional: names of actors, for who may decide
//! name = "maintainers"
//! members = ["ana", { name = "bo", until = "2026-12-01" }]   # also `from`
//!
//! [decide]                         # who may decide about the records of no book
//! default = ["maintainers"]
//! approvals = 2                    # optional: at least the most a book asks for
//!
//! [space.rust-test]                # optional: what the project says to a space's adapter
//! vouch = ["call tags"]            # the macros it vouches for, words of the space's
//!                                  # grammar; refused where the space reads none
//!
//! [check]                          # optional: how strongly a notice of `check` counts
//! absent = "error"                 # a name with nothing there fails the check;
//!                                  # "warn" (default): listed, and the check stays clean
//! unmet = { candidates = 5, field = "unrelated", strength = "error" }
//!                                  # optional: the related approved documents a pending
//!                                  # document has not met; a `list` field `unrelated`
//!                                  # of a book holds the ones it read and found unrelated
//! ```
//!
//! and, in a `[[book]]`, who may decide about its documents:
//!
//! ```toml
//! [book.decide]
//! approve = ["maintainers"]        # any of approve, deny, deprecate, retire, revoke,
//!                                  # same, moved (and exempt, read for the records
//!                                  # a release before 0.6.0 wrote)
//! default = ["maintainers"]        # the kinds not named
//! since = "2026-12-01"             # optional: the records made from then on
//! approvals = 2                    # optional: different names to approve the same content
//! ```
//!
//! `approvals` is read as a whole number as written; one that is no number is a
//! failure to read the TOML, and the domain says whether it is in its range.
//!
//! What a group and a rule mean, and that the rule is about the names written, with
//! no authentication, is on the page of
//! [`Authority`](whyshelf_core::domain::shelf::schema::Authority)'s module. A time
//! (`since`, `from`, `until`) is read as a time typed on the command line is
//! ([`parse_time`]), and one that is neither form is a
//! failure to read the TOML, as a key a rule does not know is.
//!
//! The word `artifact` as a target is read here into
//! [`LinkTargetDecl::Artifact`]; the domain refuses a book of that name, so the word
//! never names both. `space` is read as written onto the link, and the domain says
//! whether it is one the adapters offer. `means` may be left out of a link when the
//! preset it names, or the default, gives it.
//!
//! The words of `type`, `count` and `means` are kept as written, and the domain
//! reads them: those of `type` are the words of
//! [`ScalarType`] (an enum and a set of tags are
//! written as a table, as above), those of `count` the words of
//! [`Cardinality`] (a link that
//! writes none has
//! [`WHEN_UNWRITTEN`](whyshelf_core::domain::shelf::schema::Cardinality::WHEN_UNWRITTEN)),
//! and those of `means` the words of
//! [`Propagation`], on a link and
//! on a preset alike; so are the strengths of `[check]`, the words of
//! [`FaultSeverity`]. A word that is none of them is a problem of the declaration
//! ([`SchemaProblem::UnknownWord`](whyshelf_core::domain::shelf::schema::SchemaProblem::UnknownWord)),
//! not of the TOML.
//!
//! The words of the entries of a book are kept as written too: a `key` written as a
//! text and a `without_front_matter`. The domain reads them, and a word that is none
//! of them is a problem of the declaration
//! ([`SchemaProblem::UnknownBookWord`](whyshelf_core::domain::shelf::schema::SchemaProblem::UnknownBookWord)).
//! A `key` that is neither a text nor a table (`key = 3`), and a table that holds an
//! entry other than `prefix`, are failures to read the TOML.
//!
//! The built-in presets are the
//! adapters' (`file`, on the page of [`artifact`](super::artifact)); how a preset of
//! the project of the same name stands to one is stated on
//! [`expand`](whyshelf_core::domain::shelf::schema::expand).
//!
//! The types this module reads the text with are also the source of the JSON Schema
//! of the declaration ([`declaration_schema`]): a key a type names is a key the schema
//! names, the doc of a field is its description, and a word of a field is listed from
//! the words of the type the domain reads it as
//! ([`Words`]). A time is a text of a
//! format of each form [`parse_time`] reads. The schema takes no `null`, as TOML has none.
//!
//! This module reads the text and its shape; whether the books make sense (names,
//! directories that overlap, links to a book that is not declared, presets that are
//! not there) is
//! [`Schema::declared`](whyshelf_core::domain::shelf::schema::Schema::declared)'s
//! work, which [`expand`](whyshelf_core::domain::shelf::schema::expand)s the presets
//! first. Fields, links, presets and vocabularies stay lists, and so do the words of
//! an enum and of a vocabulary, so a name written twice reaches the domain twice and
//! is reported there, and so does a word of a vocabulary; a word of an enum written
//! twice is kept once there, as every release read it. The schema of the declaration
//! says `uniqueItems` of the words of a vocabulary only, since an enum that lists a
//! word twice is read.

mod read;
#[cfg(test)]
mod shape_tests;
mod write;

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use super::state::files::FileStates;
use super::state::{ProjectTree, StateError};
use super::system::{TimeForm, parse_time};
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Deserialize;
use std::borrow::Cow;
use whyshelf_core::domain::location::RelPath;
use whyshelf_core::domain::shelf::artifact::{ComparisonKind, Vouched};
use whyshelf_core::domain::shelf::schema::{
    ARTIFACT_TARGET, ArtifactPropagation, BookRuleDecl, BookSchemaDecl, Cardinality, CheckDecl,
    CoverDecl, CoverSeverity, DecideDecl, DecideKind, DefaultsDecl, FaultSeverity, FieldEntryDecl,
    FieldPresence, FieldTypeDecl, GroupDecl, KeyPatternDecl, KeyWord, LinkTargetDecl, MemberDecl,
    PartsDecl, PresetDecl, Propagation, RuleDecl, RuleTime, ScalarType, ScopeDecl, ShelfDecl,
    UnmetDecl, VocabularyDecl, WhereDecl, WithoutFrontMatter, Words, WrittenBookDecl,
    WrittenLinkDecl, WrittenPresetValues,
};

/// Why the declaration of the books could not be read.
#[derive(Debug, thiserror::Error)]
pub enum BooksError {
    /// The file could not be read.
    #[error("cannot read {}", .path.display())]
    Io {
        /// The file.
        path: PathBuf,
        /// The operating system's error.
        #[source]
        source: io::Error,
    },
    /// What is at the file cannot be told by the state of the project (a kind of file
    /// that is neither a file, a directory nor a link), and is not read.
    #[error("cannot tell what {} is: {why}", .path.display())]
    Untold {
        /// The file.
        path: PathBuf,
        /// Why, as the state said it.
        why: String,
    },
    /// The text is not TOML of the shape above. The parser's message says where.
    #[error("{} is not a declaration of books", .path.display())]
    Shape {
        /// The file (for a text not read from it, the file it would be written to).
        path: PathBuf,
        /// What the parser said.
        #[source]
        source: toml::de::Error,
    },
    /// A step of writing the file failed: what it was, with the path and what
    /// became of the file it made.
    #[error("cannot {step}")]
    Write {
        /// The step, with its path.
        step: String,
        /// The operating system's error.
        #[source]
        source: io::Error,
    },
    /// The state of the project could not be read at the side asked.
    #[error(transparent)]
    State(#[from] StateError),
}

/// The declaration of the books, read from a TOML file ([`BookSchemaSource`], in
/// `books/read.rs`), and written once, where none is, when a project is started
/// ([`DeclarationWrite`], in `books/write.rs`).
///
/// [`BookSchemaSource`]: whyshelf_core::app::shelf::BookSchemaSource
/// [`DeclarationWrite`]: whyshelf_core::app::shelf::DeclarationWrite
#[derive(Debug, Clone)]
pub struct BooksToml {
    root: PathBuf,
    file: RelPath,
    path: PathBuf,
    /// The tree of the project the file is read from.
    state: ProjectTree,
}

impl BooksToml {
    /// The declaration in the file `file` of the project at `root`, read at one side
    /// (the root as it is).
    pub fn new(root: &Path, file: RelPath) -> Self {
        let tree = ProjectTree::files(FileStates::new(root.to_path_buf()));
        Self::on(tree, root.to_path_buf(), file)
    }

    /// The declaration in the file `file` of the project `state` reads; it is written
    /// under `root`.
    pub fn on(state: ProjectTree, root: PathBuf, file: RelPath) -> Self {
        Self {
            path: root.join(file.as_str()),
            root,
            file,
            state,
        }
    }

    /// The file.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// The declaration a TOML text holds: its books, vocabularies, presets, defaults and
/// who may decide, as written.
pub fn parse(text: &str) -> Result<ShelfDecl, toml::de::Error> {
    let file: FileDto = toml::from_str(text)?;
    let mut rules = Vec::new();
    let mut books = Vec::with_capacity(file.book.len());
    for mut book in file.book {
        if let Some(rule) = book.decide.take() {
            rules.push(BookRuleDecl {
                book: book.name.clone(),
                rule: rule.into_decl(),
            });
        }
        books.push(book.into_decl());
    }
    Ok(ShelfDecl {
        books,
        vocabularies: file
            .vocabulary
            .into_iter()
            .map(VocabularyDto::into_decl)
            .collect(),
        presets: file.preset.into_iter().map(PresetDto::into_decl).collect(),
        defaults: DefaultsDecl {
            artifact: file.defaults.and_then(|d| d.artifact),
        },
        decide: DecideDecl {
            groups: file.group.into_iter().map(GroupDto::into_decl).collect(),
            shelf: file.decide.map(RuleDto::into_decl),
            books: rules,
        },
        spaces: file
            .space
            .into_iter()
            .map(|(space, says)| (space, Vouched::new(says.vouch)))
            .collect(),
        check: file
            .check
            .map_or_else(CheckDecl::default, CheckDto::into_decl),
    })
}

/// The shape of `.whyshelf/books.toml`: the books of a project, the vocabularies a
/// field of tags names, the presets it defines, its defaults, the groups of actors,
/// who may decide, what it says to the adapters of spaces, and how strongly a notice
/// of `check` counts.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "Declaration")]
struct FileDto {
    /// A `[[book]]`: a set of documents of one kind, in one directory.
    #[serde(default)]
    book: Vec<BookDto>,
    /// A `[[vocabulary]]`: the words a field of tags may hold, declared once for every
    /// book, under a name the field names.
    #[serde(default)]
    vocabulary: Vec<VocabularyDto>,
    /// A `[[preset]]`: the values of a link to artifacts, under a name.
    #[serde(default)]
    preset: Vec<PresetDto>,
    /// The `[defaults]` of the project.
    defaults: Option<DefaultsDto>,
    /// A `[[group]]`: a name for actors, used to say who may decide.
    #[serde(default)]
    group: Vec<GroupDto>,
    /// The `[decide]` rule of the records of no book.
    decide: Option<RuleDto>,
    /// A `[space.<space>]`: what the project says to the adapter of a space, by the
    /// name of the space.
    #[serde(default)]
    space: BTreeMap<String, SpaceDto>,
    /// The `[check]` of the project: how strongly a notice of `check` counts.
    check: Option<CheckDto>,
}

/// How strongly a notice of `check` counts, by the name of its list in the answer of
/// `check`. A notice not written, like a declaration with no table, is `"warn"`: listed,
/// and the check stays clean. Any other key is refused.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "Check")]
// Each key is the word of a notice the domain takes (`CheckedNotice`); a test of the
// schema holds the two the same.
struct CheckDto {
    /// How strongly a name a link to artifacts writes with nothing there counts:
    /// `"error"` fails the check, `"warn"` lists it and leaves the check clean.
    #[serde(default)]
    #[schemars(schema_with = "words::<FaultSeverity>")]
    absent: Option<String>,
    /// The list of the related approved documents a pending document has not met, which
    /// is computed only when this is written: a table of how many documents are looked
    /// at, the field of a book that says a document was read and found unrelated, and a
    /// strength.
    #[serde(default)]
    unmet: Option<UnmetDto>,
}

impl CheckDto {
    fn into_decl(self) -> CheckDecl {
        CheckDecl {
            absent: self.absent,
            unmet: self.unmet.map(UnmetDto::into_decl),
        }
    }
}

/// The related approved documents a pending document has not met: which documents are
/// looked at, where a document says it read one and found it unrelated, and how
/// strongly the list counts. Any other key is refused.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "Unmet")]
struct UnmetDto {
    /// How many of the related approved documents of a pending document are looked at,
    /// the most related first: a whole number of 1 or more.
    #[schemars(schema_with = "whole_number")]
    candidates: i64,
    /// The name of the field, a `list` that is not required in each book that declares
    /// it, in which a document names the approved documents it read and found
    /// unrelated (a key, `<book>:<key>` or a whole identifier; a short one is not
    /// read). Only a pending document of a book that declares it is looked at.
    field: String,
    /// How strongly the list counts: `"error"` fails the check, `"warn"` (the default)
    /// lists it and leaves the check clean.
    #[serde(default)]
    #[schemars(schema_with = "words::<FaultSeverity>")]
    strength: Option<String>,
}

impl UnmetDto {
    fn into_decl(self) -> UnmetDecl {
        UnmetDecl {
            candidates: self.candidates,
            field: self.field,
            strength: self.strength,
        }
    }
}

/// What the project says to the adapter of one space. Any other key is refused.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "SpaceSays")]
struct SpaceDto {
    /// The macros the project vouches for in the space, each a word of the grammar of
    /// the space (for `rust-test`: `call <path>`, `attribute <path>`, `derive <path>`
    /// or `derive <path>(<helper>, …)`); the adapter reads them, and the declaration is
    /// refused when one is none of them or the space reads none. An empty list is as
    /// none written.
    #[serde(default)]
    vouch: Vec<String>,
}

/// The schema of the declaration `.whyshelf/books.toml`, as JSON, in the draft of
/// JSON Schema 2020-12. It is made from the types this module reads the file with,
/// so a key the reader takes is a key the schema names.
pub fn declaration_schema() -> serde_json::Value {
    let settings = schemars::generate::SchemaSettings::draft2020_12();
    let schema = settings.into_generator().into_root_schema_for::<FileDto>();
    let mut schema = serde_json::Value::from(schema);
    without_null(&mut schema);
    schema
}

/// Takes `null` out of every place the schema allows it. A key of an optional entry
/// may be left out, but TOML has no `null` to write, and the reader takes none.
fn without_null(value: &mut serde_json::Value) {
    use serde_json::Value;
    match value {
        Value::Object(map) => {
            if let Some(Value::Array(types)) = map.get_mut("type") {
                types.retain(|kind| kind.as_str() != Some("null"));
                if types.len() == 1 {
                    let only = types.remove(0);
                    map.insert("type".to_owned(), only);
                }
            }
            if let Some(Value::Array(any)) = map.get_mut("anyOf") {
                any.retain(|schema| schema.get("type").and_then(Value::as_str) != Some("null"));
                if any.len() == 1 {
                    let only = any.remove(0);
                    map.remove("anyOf");
                    if let Value::Object(only) = only {
                        map.extend(only);
                    }
                }
            }
            // A field that may be left out says `#[serde(default)]`, and schemars writes
            // the default of an `Option`: `null`. (A key of the declaration named
            // `default`, under `properties`, is a schema and not `null`.)
            if map.get("default").is_some_and(Value::is_null) {
                map.remove("default");
            }
            for inner in map.values_mut() {
                without_null(inner);
            }
        }
        Value::Array(items) => items.iter_mut().for_each(without_null),
        _ => {}
    }
}

/// The schema of a text that is one of the words of a type (`T::all`), whatever the
/// type of the field that holds it.
///
/// A field of `Option` given its schema this way is required in the schema unless it
/// also says `#[serde(default)]` (schemars no longer sees the `Option`), so every such
/// field that may be left out says it; for an `Option` it changes nothing of the
/// reading, as a key left out is `None` either way.
fn words<T: Words>(_: &mut SchemaGenerator) -> Schema {
    let words: Vec<&str> = T::all().iter().map(|value| value.word()).collect();
    json_schema!({ "type": "string", "enum": words })
}

/// The schema of a whole number, with no format.
fn whole_number(_: &mut SchemaGenerator) -> Schema {
    json_schema!({ "type": "integer" })
}

/// A group of actors: a name and its members, each a name or a table with the times
/// it is in the group.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "Group")]
struct GroupDto {
    /// The name of the group, as a rule names it.
    name: String,
    /// Who is in the group: a name, or a table of a name and the times it is in.
    members: Vec<MemberDto>,
}

impl GroupDto {
    fn into_decl(self) -> GroupDecl {
        GroupDecl {
            name: self.name,
            members: self
                .members
                .into_iter()
                .map(|member| match member {
                    MemberDto::Name(name) => MemberDecl {
                        name,
                        from: None,
                        until: None,
                    },
                    MemberDto::Spanned(SpannedDto { name, from, until }) => MemberDecl {
                        name,
                        from: from.map(WrittenTime::into_inner),
                        until: until.map(WrittenTime::into_inner),
                    },
                })
                .collect(),
        }
    }
}

/// A member of a group: a name, or a table of a name and the times it is in.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(
    untagged,
    expecting = "a member is a name, or a table { name, from, until } whose times are written in the forms the schema of the files says (`whyshelf schema`)"
)]
#[schemars(rename = "Member")]
enum MemberDto {
    Name(String),
    Spanned(SpannedDto),
}

/// A member with the times it is in the group.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "MemberSpan")]
struct SpannedDto {
    /// The name of the member.
    name: String,
    /// From when the member is in the group: an RFC 3339 time or a date.
    #[serde(default)]
    from: Option<WrittenTime>,
    /// Until when the member is in the group: an RFC 3339 time or a date.
    #[serde(default)]
    until: Option<WrittenTime>,
}

/// A rule of who may decide: the groups of each kind of judgement it names, of the
/// kinds it does not, and from when it reads records. A key that names no kind is
/// refused here.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "Rule")]
struct RuleDto {
    /// The groups that may approve.
    approve: Option<Vec<String>>,
    /// The groups that may deny.
    deny: Option<Vec<String>>,
    /// The groups that may deprecate.
    deprecate: Option<Vec<String>>,
    /// The groups that may retire.
    retire: Option<Vec<String>>,
    /// The groups that may revoke.
    revoke: Option<Vec<String>>,
    /// The groups that may say two documents mean the same.
    same: Option<Vec<String>>,
    /// The groups that could write an exemption, a record a release before 0.6.0
    /// wrote: read for the records of the ledger, which have no effect.
    exempt: Option<Vec<String>>,
    /// The groups that may say a document moved.
    moved: Option<Vec<String>>,
    /// The groups that may declare an amendment of approved documents.
    amend: Option<Vec<String>>,
    /// The groups for the kinds that are not named.
    default: Option<Vec<String>>,
    /// The records made from this time on are the ones the rule reads.
    #[serde(default)]
    since: Option<WrittenTime>,
    /// How many different names must approve the same content.
    #[serde(default)]
    #[schemars(schema_with = "whole_number")]
    approvals: Option<i64>,
}

impl RuleDto {
    fn into_decl(self) -> RuleDecl {
        let kinds = [
            (DecideKind::Approve, self.approve),
            (DecideKind::Deny, self.deny),
            (DecideKind::Deprecate, self.deprecate),
            (DecideKind::Retire, self.retire),
            (DecideKind::Revoke, self.revoke),
            (DecideKind::Same, self.same),
            (DecideKind::Exempt, self.exempt),
            (DecideKind::Moved, self.moved),
            (DecideKind::Amend, self.amend),
        ];
        RuleDecl {
            kinds: kinds
                .into_iter()
                .filter_map(|(kind, groups)| groups.map(|groups| (kind, groups)))
                .collect(),
            default: self.default,
            since: self.since.map(WrittenTime::into_inner),
            approvals: self.approvals,
        }
    }
}

/// A time of a rule as written: a string, or a TOML date or date-time, which is
/// read as its text.
#[derive(Deserialize)]
#[serde(untagged)]
enum TimeDto {
    Text(String),
    Toml(toml::value::Datetime),
}

/// A time of a rule, read as a time typed on the command line is
/// ([`parse_time`]), whether quoted or a TOML date (`since = 2026-12-01`); one that
/// is neither form (a date-time with no offset, say) is a failure to read the TOML.
/// Its schema is a text of any of the formats of [`TimeForm::ALL`].
#[derive(Debug)]
struct WrittenTime(RuleTime);

impl WrittenTime {
    fn into_inner(self) -> RuleTime {
        self.0
    }
}

impl<'de> Deserialize<'de> for WrittenTime {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let text = match TimeDto::deserialize(deserializer)? {
            TimeDto::Text(text) => text,
            TimeDto::Toml(at) => at.to_string(),
        };
        parse_time(&text)
            .map(|at| Self(RuleTime::from_millis(at.millis())))
            .map_err(serde::de::Error::custom)
    }
}

impl JsonSchema for WrittenTime {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "WrittenTime".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        let forms: Vec<serde_json::Value> = TimeForm::ALL
            .iter()
            .map(|form| serde_json::json!({ "format": form.rule().format }))
            .collect();
        json_schema!({ "type": "string", "anyOf": forms })
    }
}

/// The defaults of the project.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "Defaults")]
struct DefaultsDto {
    /// The preset of a link to artifacts that names neither a preset nor a space.
    artifact: Option<String>,
}

/// A preset of the project: a name, the preset it comes from, and the values of a
/// link to artifacts it gives. Any other key is refused here, as on a link.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "Preset")]
struct PresetDto {
    /// The name of the preset, which a link or `defaults` names.
    name: String,
    /// A built-in preset, or another preset of the project, this one starts from.
    from: Option<String>,
    /// The space the names of a link to artifacts are in.
    space: Option<String>,
    /// How a link to artifacts compares what it names.
    #[serde(default)]
    #[schemars(schema_with = "words::<ComparisonKind>")]
    compare: Option<String>,
    /// For `compare = "lines"`: the prefixes of the lines it leaves out.
    ignore: Option<Vec<String>>,
    /// What a link to artifacts means for the documents that have it: an artifact
    /// replaces nothing.
    #[serde(default)]
    #[schemars(schema_with = "words::<ArtifactPropagation>")]
    means: Option<String>,
}

impl PresetDto {
    fn into_decl(self) -> PresetDecl {
        PresetDecl {
            name: self.name,
            from: self.from,
            values: WrittenPresetValues {
                space: self.space,
                compare: self.compare,
                ignore: self.ignore,
                means: self.means,
            },
        }
    }
}

/// A set of documents of one kind, in one directory, with the keys of its documents
/// and the entries of their front matter.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "Book")]
struct BookDto {
    /// The name of the book, which a link of another book names.
    name: String,
    /// The directory of the documents, relative to the project root.
    dir: String,
    /// Glob patterns relative to `dir`: the files that are documents. Not written:
    /// every `.md` file.
    include: Option<Vec<String>>,
    /// Glob patterns relative to `dir`: files that are not documents.
    exclude: Option<Vec<String>>,
    /// What a file in range with no front matter is: `invalid` (default) or `skip`.
    #[serde(default)]
    #[schemars(schema_with = "words::<WithoutFrontMatter>")]
    without_front_matter: Option<String>,
    /// The keys of the documents: `slug`, or a table with a `prefix`.
    key: KeyDto,
    /// What the book is for, one line.
    description: Option<String>,
    /// A `[[book.field]]`: an entry of the front matter that holds a value.
    #[serde(default)]
    field: Vec<FieldDto>,
    /// A `[[book.link]]`: an entry of the front matter that points to documents of a
    /// book or to artifacts.
    #[serde(default)]
    link: Vec<LinkDto>,
    /// Who may decide about the documents of the book.
    decide: Option<RuleDto>,
}

/// The keys of the documents of a book.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(untagged)]
#[schemars(rename = "Key")]
enum KeyDto {
    /// Keys made of a prefix and a number, or a name after the prefix.
    Prefixed(PrefixDto),
    /// The grammar of the keys, as a word.
    Word(#[schemars(schema_with = "words::<KeyWord>")] String),
}

/// The prefix of the keys of a book.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "KeyPrefix")]
struct PrefixDto {
    /// The prefix, such as `F` for the keys `F-1` and `F-name`.
    prefix: String,
}

/// An entry of the front matter that holds a value.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "Field")]
struct FieldDto {
    /// The name of the entry.
    name: String,
    /// The kind of the value: a word, or a table `{ enum = [...] }` or
    /// `{ tags = "<vocabulary>" }`.
    #[serde(rename = "type")]
    ty: TypeDto,
    /// Whether the entry must be written; a blank text or an empty list counts as
    /// none. Default `false`.
    #[serde(default)]
    required: bool,
}

/// The kind of the value of a field: a word, or a table of the words it may hold.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(untagged)]
#[schemars(rename = "FieldType")]
enum TypeDto {
    /// A kind of value.
    Word(#[schemars(schema_with = "words::<ScalarType>")] String),
    /// One of the words listed.
    Enum(EnumDto),
    /// A set of words of a vocabulary.
    Tags(TagsDto),
}

/// The words an entry may hold.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "FieldEnum")]
struct EnumDto {
    /// The words.
    #[serde(rename = "enum")]
    words: Vec<String>,
}

/// The vocabulary an entry takes its words from.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "FieldTags")]
struct TagsDto {
    /// The name of a `[[vocabulary]]`.
    tags: String,
}

/// A set of words, declared once under a name, that a field of tags may hold.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "Vocabulary")]
struct VocabularyDto {
    /// The name a field names it by.
    name: String,
    /// The words, each once.
    #[schemars(extend("uniqueItems" = true))]
    words: Vec<String>,
}

impl VocabularyDto {
    fn into_decl(self) -> VocabularyDecl {
        VocabularyDecl {
            name: self.name,
            words: self.words,
        }
    }
}

/// An entry of the front matter that points to documents of a book or to artifacts.
///
/// A link to artifacts (`target = "artifact"`) means `depends` or `informs`; a link to
/// a book may mean `replaces` too.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "Link", transform = artifact_link_means)]
struct LinkDto {
    /// The name of the entry.
    name: String,
    /// The book the link points into, or `artifact` for things outside the documents.
    target: String,
    /// How many items the link holds: `one`, `optional`, `many` (default) or
    /// `at-least-one`.
    #[serde(default)]
    #[schemars(schema_with = "words::<Cardinality>")]
    count: Option<String>,
    /// What the link means for the document that has it. May be left out when the
    /// preset or the default gives it.
    #[serde(default)]
    #[schemars(schema_with = "words::<Propagation>")]
    means: Option<String>,
    /// For a link to artifacts: the preset whose values it takes.
    preset: Option<String>,
    /// For a link to artifacts: the space its names are in.
    space: Option<String>,
    /// For a link to artifacts: how it compares what it names.
    #[serde(default)]
    #[schemars(schema_with = "words::<ComparisonKind>")]
    compare: Option<String>,
    /// For `compare = "lines"`: the prefixes of the lines left out.
    ignore: Option<Vec<String>>,
    /// For a link into a book: how strongly the documents of the target book are
    /// expected to be reached by it, a truth value or a word, or a table of a strength
    /// and a `where` that selects the documents expected; for a link to artifacts, a
    /// table of a strength and a selection of names.
    cover: Option<CoverDto>,
}

/// A link to artifacts means `depends` or `informs`: when the link names the target
/// `artifact`, the word of `means` is one of those two.
fn artifact_link_means(schema: &mut Schema) {
    let means: Vec<&str> = ArtifactPropagation::all()
        .iter()
        .map(|value| value.word())
        .collect();
    schema.insert(
        "if".to_owned(),
        serde_json::json!({
            "properties": { "target": { "const": ARTIFACT_TARGET } },
            "required": ["target"],
        }),
    );
    schema.insert(
        "then".to_owned(),
        serde_json::json!({ "properties": { "means": { "enum": means } } }),
    );
}

/// How strongly the link expects what it covers to be reached, and, as a table,
/// which of it.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(
    untagged,
    expecting = "`cover` takes true, false, \"error\" or \"warn\"; for a link into a book also a table of `strength` and `where` (whose values are text, as `\"true\"` or `\"3\"`); for a link to artifacts a table of `strength`, `include`, `exclude` and `parts`"
)]
#[schemars(rename = "Cover")]
enum CoverDto {
    /// `true` is `error`; `false` is no cover.
    Truth(bool),
    /// The strength: `error` or `warn`.
    Word(#[schemars(schema_with = "words::<CoverSeverity>")] String),
    /// A strength and a selection: of the documents of the target book for a link into
    /// a book, of the names of a space for a link to artifacts.
    Table(#[schemars(with = "CoverFieldsDto")] CoverTableDto),
}

/// The `cover` of a link as a table: a strength (`error` when it is left out) and a
/// selection, as written; the domain checks them. Only a table is one: a derived
/// reader would take an array as the fields in order, which is no table.
#[derive(Debug)]
struct CoverTableDto {
    strength: Option<String>,
    include: Vec<String>,
    exclude: Vec<String>,
    parts: Option<PartsDto>,
    where_: BTreeMap<String, String>,
}

/// The selection of what a covering link expects: `where` for a link into a book,
/// `include`, `exclude` and `parts` for a link to artifacts.
///
/// Under a `warn` cover, the `parts` take only the strength `warn`: a part is never
/// held more strongly than its cover.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "CoverSelection", transform = parts_under_a_warn_cover)]
struct CoverFieldsDto {
    /// `error` (default) or `warn`.
    #[serde(default)]
    #[schemars(schema_with = "words::<CoverSeverity>")]
    strength: Option<String>,
    /// For a link to artifacts only: glob patterns, the names of the space the
    /// selection takes.
    #[serde(default)]
    include: Vec<String>,
    /// For a link to artifacts only: glob patterns, names left out of the selection.
    #[serde(default)]
    exclude: Vec<String>,
    /// For a link to artifacts only: each part the listing cannot list whole is
    /// expected to be reached whole.
    parts: Option<PartsDto>,
    /// For a link into a book only: the documents of the target book it expects, those
    /// whose fields hold these values. Each key is a field of the target book and its
    /// value is text, read in the type of the field (`"true"` for a bool field, `"3"`
    /// for an integer one).
    #[serde(default, rename = "where")]
    where_: BTreeMap<String, String>,
}

/// A `warn` cover takes `parts` of the strength `warn` alone: when `strength` is
/// `warn`, the word of `parts.strength` is `warn`.
fn parts_under_a_warn_cover(schema: &mut Schema) {
    let warn = CoverSeverity::Warn.word();
    schema.insert(
        "if".to_owned(),
        serde_json::json!({
            "properties": { "strength": { "const": warn } },
            "required": ["strength"],
        }),
    );
    schema.insert(
        "then".to_owned(),
        serde_json::json!({
            "properties": { "parts": { "properties": { "strength": { "enum": [warn] } } } }
        }),
    );
}

/// `parts` of the `cover` of a link to artifacts: the link each part a listing could
/// not list whole is taken whole through, and the strength of a part no document
/// reaches.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "CoverParts")]
struct PartsDto {
    /// The name of the link of the book that reads the whole content and depends.
    whole: String,
    /// `warn`, or `error` under an `error` cover: the strength of a part no document
    /// reaches. Not written, the strength of the cover.
    #[serde(default)]
    #[schemars(schema_with = "words::<CoverSeverity>")]
    strength: Option<String>,
}

impl<'de> Deserialize<'de> for CoverTableDto {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct OfAMap;

        impl<'de> serde::de::Visitor<'de> for OfAMap {
            type Value = CoverFieldsDto;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a table")
            }

            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                map: A,
            ) -> Result<CoverFieldsDto, A::Error> {
                CoverFieldsDto::deserialize(serde::de::value::MapAccessDeserializer::new(map))
            }
        }

        let CoverFieldsDto {
            strength,
            include,
            exclude,
            parts,
            where_,
        } = deserializer.deserialize_map(OfAMap)?;
        Ok(Self {
            strength,
            include,
            exclude,
            parts,
            where_,
        })
    }
}

impl BookDto {
    fn into_decl(self) -> WrittenBookDecl {
        BookSchemaDecl {
            name: self.name,
            dir: self.dir,
            scope: ScopeDecl {
                include: self.include,
                exclude: self.exclude,
                without_front_matter: self.without_front_matter,
            },
            key: match self.key {
                KeyDto::Prefixed(PrefixDto { prefix }) => KeyPatternDecl::Prefixed { prefix },
                KeyDto::Word(word) => KeyPatternDecl::Word(word),
            },
            description: self.description,
            fields: self
                .field
                .into_iter()
                .map(|f| FieldEntryDecl {
                    name: f.name,
                    ty: match f.ty {
                        TypeDto::Word(word) => FieldTypeDecl::Word(word),
                        TypeDto::Enum(EnumDto { words }) => FieldTypeDecl::Enum(words),
                        TypeDto::Tags(TagsDto { tags }) => FieldTypeDecl::Tags(tags),
                    },
                    presence: if f.required {
                        FieldPresence::Required
                    } else {
                        FieldPresence::Optional
                    },
                })
                .collect(),
            links: self
                .link
                .into_iter()
                .map(|l| WrittenLinkDecl {
                    name: l.name,
                    target: if l.target == ARTIFACT_TARGET {
                        LinkTargetDecl::Artifact
                    } else {
                        LinkTargetDecl::Book(l.target)
                    },
                    count: l.count,
                    means: l.means,
                    preset: l.preset,
                    space: l.space,
                    compare: l.compare,
                    ignore: l.ignore,
                    cover: l.cover.map(|cover| match cover {
                        CoverDto::Truth(truth) => CoverDecl::Truth(truth),
                        CoverDto::Word(word) => CoverDecl::Word(word),
                        CoverDto::Table(CoverTableDto {
                            strength,
                            include,
                            exclude,
                            parts,
                            where_,
                        }) => CoverDecl::Table {
                            strength,
                            include,
                            exclude,
                            parts: parts
                                .map(|PartsDto { whole, strength }| PartsDecl { whole, strength }),
                            where_: where_
                                .into_iter()
                                .map(|(field, value)| WhereDecl { field, value })
                                .collect(),
                        },
                    }),
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use whyshelf_core::app::shelf::{
        BookSchemaSource, Creation, DeclarationText, DeclarationWrite, Side,
    };
    use whyshelf_core::domain::shelf::artifact::{KnownSpaces, Space};
    use whyshelf_core::domain::shelf::schema::{
        Approvals, Cardinality, Propagation, Schema, SchemaProblem, WordAt, WordOf,
    };

    use super::*;

    const SAMPLE: &str = r#"
[[book]]
name = "finding"
dir = "docs/findings"
key = { prefix = "F" }

[[book.field]]
name = "severity"
type = { enum = ["low", "high"] }
required = true

[[book]]
name = "note"
dir = "docs/notes"
key = "slug"

[[book.link]]
name = "grounds"
target = "finding"
count = "at-least-one"
means = "depends"

[[book.link]]
name = "see"
target = "finding"
means = "informs"
"#;

    #[test]
    fn a_declaration_is_read_into_the_values_of_the_domain() {
        let decls = parse(SAMPLE).unwrap();
        assert_eq!(decls.books.len(), 2);
        assert_eq!(decls.books[0].name, "finding");
        assert_eq!(
            decls.books[0].key,
            KeyPatternDecl::Prefixed {
                prefix: "F".to_owned()
            }
        );
        assert_eq!(
            decls.books[0].fields[0].ty,
            FieldTypeDecl::Enum(vec!["low".to_owned(), "high".to_owned()])
        );
        assert_eq!(decls.books[0].fields[0].presence, FieldPresence::Required);
        assert_eq!(decls.books[1].key, KeyPatternDecl::slug());
        // The words are kept as written; a link that writes no count has none.
        assert_eq!(
            decls.books[1].links[0].count.as_deref(),
            Some("at-least-one")
        );
        assert_eq!(decls.books[1].links[0].means.as_deref(), Some("depends"));
        assert_eq!(decls.books[1].links[1].count, None);
        assert_eq!(decls.books[1].links[1].means.as_deref(), Some("informs"));
        let schema = validate(decls).unwrap();
        let book = schema.book("note").unwrap();
        let cardinalities: Vec<(String, Cardinality)> = book
            .links()
            .iter()
            .map(|(name, kind)| (name.to_string(), kind.cardinality))
            .collect();
        assert_eq!(
            cardinalities,
            [
                ("grounds".to_owned(), Cardinality::AtLeastOne),
                ("see".to_owned(), Cardinality::WHEN_UNWRITTEN),
            ]
        );
        assert_eq!(Cardinality::WHEN_UNWRITTEN, Cardinality::Many);
    }

    #[test]
    fn a_word_the_domain_does_not_know_is_a_problem_of_the_declaration_and_not_of_the_toml() {
        let decls = parse(
            "[[preset]]\nname='p'\nmeans='x'\n\
             [[book]]\nname='note'\ndir='n'\nkey='slug'\n\
             [[book.field]]\nname='n'\ntype='number'\n\
             [[book.link]]\nname='grounds'\ntarget='note'\ncount='several'\nmeans='leans'\n",
        )
        .expect("the TOML is of the shape; its words are the domain's to read");
        let problems = validate(decls).unwrap_err().into_vec();
        let at = |at: WordAt, word: &str, of: WordOf| SchemaProblem::UnknownWord {
            at,
            word: word.to_owned(),
            of,
        };
        let link = || WordAt::Link {
            book: "note".to_owned(),
            link: "grounds".to_owned(),
        };
        assert_eq!(
            problems,
            [
                at(
                    WordAt::Preset {
                        name: "p".to_owned()
                    },
                    "x",
                    WordOf::Means
                ),
                at(link(), "several", WordOf::Count),
                at(link(), "leans", WordOf::Means),
                at(
                    WordAt::Field {
                        book: "note".to_owned(),
                        field: "n".to_owned()
                    },
                    "number",
                    WordOf::Type
                ),
            ]
        );
        assert_eq!(
            problems[1].to_string(),
            "book `note`: the count of the link `grounds` is \"several\", and it takes one of \
             \"one\", \"optional\", \"many\", \"at-least-one\""
        );
    }

    /// The spaces the tests hold declarations against.
    fn spaces() -> BTreeSet<Space> {
        BTreeSet::from([Space::new("file").unwrap()])
    }

    /// The declaration expanded with the presets of the file adapter, then checked.
    #[allow(clippy::result_large_err)]
    fn validate(
        decls: ShelfDecl,
    ) -> Result<Schema, whyshelf_core::domain::nonempty::NonEmptyVec<SchemaProblem>> {
        let builtins = crate::shelf::artifact::file::presets();
        Schema::declared(
            decls,
            &builtins,
            &KnownSpaces::from(spaces()),
            &Default::default(),
            &Default::default(),
        )
    }

    #[test]
    fn the_target_artifact_is_a_link_to_artifacts_and_not_to_a_book() {
        let decls = parse(
            "[[book]]\nname='a'\ndir='a'\nkey='slug'\n\
             [[book.link]]\nname='tests'\ntarget='artifact'\nspace='file'\nmeans='depends'\n",
        )
        .unwrap();
        assert_eq!(decls.books[0].links[0].target, LinkTargetDecl::Artifact);
        assert_eq!(decls.books[0].links[0].space.as_deref(), Some("file"));
        let schema = validate(decls).unwrap();
        let links = schema.book("a").unwrap().artifact_links();
        assert_eq!(links.len(), 1);
        assert_eq!(links.get("tests").unwrap().space.as_str(), "file");
    }

    #[test]
    fn a_link_to_artifacts_without_a_space_is_read_as_none_and_refused() {
        let decls = parse(
            "[[book]]\nname='a'\ndir='a'\nkey='slug'\n\
             [[book.link]]\nname='tests'\ntarget='artifact'\nmeans='depends'\n",
        )
        .unwrap();
        assert_eq!(decls.books[0].links[0].space, None);
        let problems = validate(decls).unwrap_err();
        assert!(matches!(
            problems.first(),
            SchemaProblem::NoSpace { link, .. } if link.as_str() == "tests"
        ));
    }

    #[test]
    fn a_key_the_shape_does_not_know_is_refused() {
        assert!(parse("[[book]]\nname='a'\ndir='a'\nkey='slug'\ncolour='red'\n").is_err());
        // Neither a text nor a table: no shape of a key.
        assert!(parse("[[book]]\nname='a'\ndir='a'\nkey=3\n").is_err());
        assert!(parse("[[book]]\nname='a'\ndir='a'\nkey=[]\n").is_err());
        // A table with a key it does not know.
        assert!(parse("[[book]]\nname='a'\ndir='a'\nkey={prefix='F',colour='red'}\n").is_err());
    }

    #[test]
    fn the_words_vouched_for_in_a_space_are_kept_as_written_for_its_adapter() {
        let decls = parse(
            "[space.rust-test]\nvouch = ['call tags', 'derive my::Make(make)']\n\n[space.file]\n",
        )
        .unwrap();
        assert_eq!(
            decls.spaces,
            BTreeMap::from([
                (
                    "rust-test".to_owned(),
                    Vouched::new(vec![
                        "call tags".to_owned(),
                        "derive my::Make(make)".to_owned()
                    ])
                ),
                ("file".to_owned(), Vouched::none()),
            ])
        );
        // None written: no space.
        assert!(parse("").unwrap().spaces.is_empty());
        // A key a space's table does not know, and words that are no list of texts.
        assert!(parse("[space.rust-test]\nmacros = ['call tags']\n").is_err());
        assert!(parse("[space.rust-test]\nvouch = 'call tags'\n").is_err());
    }

    #[test]
    fn a_word_of_a_key_is_kept_as_written_for_the_domain_to_read() {
        let decls = parse("[[book]]\nname='a'\ndir='a'\nkey='uuid'\n").unwrap();
        assert_eq!(decls.books[0].key, KeyPatternDecl::Word("uuid".to_owned()));
        let problems = validate(decls).unwrap_err();
        assert!(matches!(
            problems.first(),
            SchemaProblem::UnknownBookWord { book, word, .. } if book == "a" && word == "uuid"
        ));
    }

    /// A book `a` whose link `tests` to artifacts has these extra lines.
    fn tests_link(extra: &str) -> String {
        format!(
            "[[book]]\nname='a'\ndir='a'\nkey='slug'\n\
             [[book.link]]\nname='tests'\ntarget='artifact'\nspace='file'\nmeans='depends'\n{extra}"
        )
    }

    #[test]
    fn compare_and_ignore_are_read_onto_a_link_and_none_is_no_compare() {
        let decls = parse(&tests_link("compare='lines'\nignore=['//', '#']\n")).unwrap();
        assert_eq!(decls.books[0].links[0].compare.as_deref(), Some("lines"));
        assert_eq!(
            decls.books[0].links[0].ignore,
            Some(vec!["//".to_owned(), "#".to_owned()])
        );
        let schema = validate(decls).unwrap();
        let kind = schema
            .book("a")
            .unwrap()
            .artifact_links()
            .get("tests")
            .unwrap();
        assert_eq!(kind.comparison.kind_word(), "lines");
        assert_eq!(
            kind.comparison
                .ignored()
                .map(|p| p.as_str())
                .collect::<Vec<_>>(),
            ["#", "//"]
        );

        let plain = parse(&tests_link("")).unwrap();
        assert_eq!(plain.books[0].links[0].compare, None);
        assert_eq!(plain.books[0].links[0].ignore, None);
        let bytes = parse(&tests_link("compare='bytes'\n")).unwrap();
        assert_eq!(bytes.books[0].links[0].compare.as_deref(), Some("bytes"));
        assert_eq!(bytes.books[0].links[0].ignore, None);
    }

    #[test]
    fn ignore_without_compare_is_kept_for_the_domain_to_refuse() {
        let decls = parse(&tests_link("ignore=['//']\n")).unwrap();
        assert_eq!(decls.books[0].links[0].compare, None);
        assert_eq!(decls.books[0].links[0].ignore, Some(vec!["//".to_owned()]));
        assert!(validate(decls).is_err());
    }

    #[test]
    fn presets_and_defaults_are_read_as_written() {
        let decls = parse(
            "[defaults]\nartifact='rust'\n\
             [[preset]]\nname='rust'\nfrom='file'\ncompare='lines'\nignore=['//']\nmeans='informs'\n\
             [[preset]]\nname='bare'\n\
             [[book]]\nname='a'\ndir='a'\nkey='slug'\n\
             [[book.link]]\nname='code'\ntarget='artifact'\npreset='bare'\nspace='file'\n",
        )
        .unwrap();
        assert_eq!(decls.defaults.artifact.as_deref(), Some("rust"));
        assert_eq!(
            decls.presets,
            [
                PresetDecl {
                    name: "rust".to_owned(),
                    from: Some("file".to_owned()),
                    values: WrittenPresetValues {
                        space: None,
                        compare: Some("lines".to_owned()),
                        ignore: Some(vec!["//".to_owned()]),
                        means: Some("informs".to_owned()),
                    },
                },
                PresetDecl {
                    name: "bare".to_owned(),
                    from: None,
                    values: WrittenPresetValues::default(),
                },
            ]
        );
        let link = &decls.books[0].links[0];
        assert_eq!(link.preset.as_deref(), Some("bare"));
        assert_eq!(link.means, None);
        // `bare` gives no meaning, so the link that names it says none.
        let problems = validate(decls).unwrap_err().into_vec();
        assert!(
            matches!(&problems[..], [SchemaProblem::NoMeans { link, .. }] if link == "code"),
            "{problems:?}"
        );
        assert!(parse("").unwrap().defaults.artifact.is_none());
    }

    #[test]
    fn a_default_of_the_file_preset_expands_a_link_to_the_space_file() {
        let decls = parse(
            "[defaults]\nartifact='file'\n\
             [[book]]\nname='a'\ndir='a'\nkey='slug'\n\
             [[book.link]]\nname='tests'\ntarget='artifact'\n",
        )
        .unwrap();
        let schema = validate(decls).unwrap();
        let book = schema.book("a").unwrap();
        let kind = book.artifact_links().get("tests").unwrap();
        assert_eq!(kind.space.as_str(), "file");
        assert_eq!(kind.comparison.kind_word(), "bytes");
        assert_eq!(kind.propagation.propagation(), Propagation::Depends);
        assert!(book.preset_of("tests").is_some_and(|p| p.is_default()));
    }

    #[test]
    fn a_key_a_preset_or_the_defaults_do_not_know_is_refused() {
        assert!(parse("[[preset]]\nname='p'\ncount='one'\n").is_err());
        assert!(parse("[[preset]]\nname='p'\ncover=true\n").is_err());
        assert!(parse("[defaults]\nbook='p'\n").is_err());
    }

    #[test]
    fn a_key_a_link_does_not_know_is_still_refused() {
        assert!(parse(&tests_link("compare='lines'\nskip=['//']\n")).is_err());
        assert!(parse(&tests_link("compare=['lines']\n")).is_err());
    }

    /// A book `a` with a link `up` into itself, with `extra` lines on the link.
    fn book_link(extra: &str) -> String {
        format!(
            "[[book]]\nname='a'\ndir='a'\nkey='slug'\n\
             [[book.link]]\nname='up'\ntarget='a'\nmeans='depends'\n{extra}"
        )
    }

    #[test]
    fn cover_is_read_onto_a_link_as_a_truth_value_or_a_word() {
        for (text, read, strength) in [
            (
                "cover = true\n",
                Some(CoverDecl::Truth(true)),
                Some("error"),
            ),
            ("cover = false\n", Some(CoverDecl::Truth(false)), None),
            (
                "cover = 'error'\n",
                Some(CoverDecl::Word("error".to_owned())),
                Some("error"),
            ),
            (
                "cover = 'warn'\n",
                Some(CoverDecl::Word("warn".to_owned())),
                Some("warn"),
            ),
            ("", None, None),
        ] {
            let decls = parse(&book_link(text)).unwrap();
            assert_eq!(decls.books[0].links[0].cover, read, "{text}");
            let schema = validate(decls).unwrap();
            let book = schema.book("a").unwrap();
            let (_, kind) = book
                .links()
                .iter()
                .find(|(name, _)| name.as_str() == "up")
                .unwrap();
            assert_eq!(
                kind.cover.as_ref().map(|c| c.severity().word()),
                strength,
                "{text}"
            );
        }
    }

    #[test]
    fn a_cover_table_is_read_as_written_onto_a_link_to_artifacts() {
        let decls = parse(&tests_link(
            "cover = { strength = 'warn', include = ['src/**/*.rs'], exclude = ['src/gen/**'] }\n",
        ))
        .unwrap();
        assert_eq!(
            decls.books[0].links[0].cover,
            Some(CoverDecl::Table {
                strength: Some("warn".to_owned()),
                include: vec!["src/**/*.rs".to_owned()],
                exclude: vec!["src/gen/**".to_owned()],
                parts: None,
                where_: Vec::new(),
            })
        );
        // The strength and the exclusions left out are not written, for the domain to
        // read as `error` and none.
        let decls = parse(&tests_link("cover = { include = ['a'] }\n")).unwrap();
        assert_eq!(
            decls.books[0].links[0].cover,
            Some(CoverDecl::Table {
                strength: None,
                include: vec!["a".to_owned()],
                exclude: Vec::new(),
                parts: None,
                where_: Vec::new(),
            })
        );
        // `parts` names the link each part is taken whole through, as written.
        let decls = parse(&tests_link(
            "cover = { include = ['a'], parts = { whole = 'tests' } }\n",
        ))
        .unwrap();
        assert_eq!(
            decls.books[0].links[0].cover,
            Some(CoverDecl::Table {
                strength: None,
                include: vec!["a".to_owned()],
                exclude: Vec::new(),
                parts: Some(PartsDecl {
                    whole: "tests".to_owned(),
                    strength: None,
                }),
                where_: Vec::new(),
            })
        );
        // The strength of `parts` is read as written, for the domain to judge against
        // the cover's.
        for word in ["warn", "error", "sometimes"] {
            let decls = parse(&tests_link(&format!(
                "cover = {{ include = ['a'], parts = {{ whole = 'tests', strength = '{word}' }} }}\n"
            )))
            .unwrap();
            assert_eq!(
                decls.books[0].links[0].cover,
                Some(CoverDecl::Table {
                    strength: None,
                    include: vec!["a".to_owned()],
                    exclude: Vec::new(),
                    parts: Some(PartsDecl {
                        whole: "tests".to_owned(),
                        strength: Some(word.to_owned()),
                    }),
                    where_: Vec::new(),
                }),
                "{word}"
            );
        }
        // A key the table does not have is refused, as in every table of the file,
        // and so is a `parts` with no `whole` or another key.
        assert!(parse(&tests_link("cover = { include = ['a'], sometimes = 1 }\n")).is_err());
        assert!(parse(&tests_link("cover = { include = ['a'], parts = {} }\n")).is_err());
        assert!(
            parse(&tests_link(
                "cover = { include = ['a'], parts = { whole = 'tests', more = 1 } }\n"
            ))
            .is_err()
        );
    }

    #[test]
    fn a_where_is_read_as_text_onto_the_cover_table_of_a_link_into_a_book() {
        let decls = parse(&book_link(
            "cover = { strength = 'warn', where = { needs = 'integration', done = 'true' } }\n",
        ))
        .unwrap();
        assert_eq!(
            decls.books[0].links[0].cover,
            Some(CoverDecl::Table {
                strength: Some("warn".to_owned()),
                include: Vec::new(),
                exclude: Vec::new(),
                parts: None,
                where_: vec![
                    WhereDecl {
                        field: "done".to_owned(),
                        value: "true".to_owned(),
                    },
                    WhereDecl {
                        field: "needs".to_owned(),
                        value: "integration".to_owned(),
                    },
                ],
            })
        );
        // A value that is not text is refused, as is a `where` that is not a table.
        for text in [
            "cover = { where = { size = 3 } }\n",
            "cover = { where = { done = true } }\n",
            "cover = { where = 'needs' }\n",
        ] {
            assert!(parse(&book_link(text)).is_err(), "{text}");
        }
    }

    #[test]
    fn a_cover_that_is_neither_a_truth_value_nor_a_word_nor_a_table_is_refused() {
        for value in ["1", "['yes']"] {
            let error = parse(&book_link(&format!("cover = {value}\n")))
                .expect_err(value)
                .to_string();
            assert!(
                error.contains(r#"true, false, "error" or "warn""#),
                "cover = {value}: {error}"
            );
        }
        // A word is read as written; the domain refuses one it does not know.
        let decls = parse(&book_link("cover = 'true'\n")).unwrap();
        let problems = validate(decls).unwrap_err().into_vec();
        assert!(
            matches!(&problems[..], [SchemaProblem::BadCover { value, .. }] if value == "true"),
            "{problems:?}"
        );
    }

    #[test]
    fn a_description_is_read_as_written_and_none_when_not_written() {
        let decls = parse("[[book]]\nname='a'\ndir='a'\nkey='slug'\ndescription='what was seen'\n")
            .unwrap();
        assert_eq!(decls.books[0].description.as_deref(), Some("what was seen"));
        let schema = validate(decls).unwrap();
        assert_eq!(
            schema.book("a").unwrap().description().map(|d| d.as_str()),
            Some("what was seen")
        );
        assert_eq!(
            parse("[[book]]\nname='a'\ndir='a'\nkey='slug'\n")
                .unwrap()
                .books[0]
                .description,
            None
        );
        let two_lines =
            parse("[[book]]\nname='a'\ndir='a'\nkey='slug'\ndescription=\"\"\"\none\ntwo\"\"\"\n")
                .unwrap();
        assert!(matches!(
            validate(two_lines).unwrap_err().first(),
            SchemaProblem::BadDescription { .. }
        ));
        assert!(parse("[[book]]\nname='a'\ndir='a'\nkey='slug'\ndescription=1\n").is_err());
    }

    #[test]
    fn who_may_decide_is_read_into_the_authority_of_the_schema() {
        let decls = parse(
            "[[group]]\nname='maintainers'\nmembers=['ana', {name='bo', until='2026-12-01'}]\n\
             [decide]\ndefault=['maintainers']\n\
             [[book]]\nname='a'\ndir='a'\nkey='slug'\n\
             [book.decide]\napprove=['maintainers']\nsince='2026-11-11'\n",
        )
        .unwrap();
        assert_eq!(decls.decide.groups[0].members[1].name, "bo");
        assert!(decls.decide.groups[0].members[1].until.is_some());
        assert_eq!(decls.decide.books[0].book, "a");
        assert_eq!(
            decls.decide.books[0].rule.since.map(|t| t.millis()),
            Some(1_794_355_200_000)
        );
        let schema = validate(decls).unwrap();
        let authority = schema.authority();
        assert!(!authority.is_unruled());
        let book = schema.book("a").unwrap().name().clone();
        let rule = authority.rule_of(Some(&book)).unwrap();
        assert!(rule.named(DecideKind::Approve).is_some());
        assert!(authority.rule_of(None).is_some());
        // A project that declares none is unruled.
        let plain = validate(parse("[[book]]\nname='a'\ndir='a'\nkey='slug'\n").unwrap()).unwrap();
        assert!(plain.authority().is_unruled());
    }

    #[test]
    fn a_declaration_that_names_exempt_among_who_may_decide_is_read_as_before() {
        // `exempt` names who could write a record a release before 0.6.0 wrote: in
        // `[decide]` and in a `[book.decide]` alike, it is read into the rule, for the
        // admission of those records.
        let decls = parse(
            "[[group]]\nname='maintainers'\nmembers=['ana']\n\
             [decide]\ndefault=['maintainers']\nexempt=['maintainers']\n\
             [[book]]\nname='a'\ndir='a'\nkey='slug'\n\
             [book.decide]\nexempt=['maintainers']\n",
        )
        .unwrap();
        let named = |rule: &RuleDecl| {
            rule.kinds
                .iter()
                .find(|(kind, _)| *kind == DecideKind::Exempt)
                .map(|(_, groups)| groups.clone())
        };
        assert_eq!(
            decls.decide.shelf.as_ref().and_then(named),
            Some(vec!["maintainers".to_owned()])
        );
        assert_eq!(
            named(&decls.decide.books[0].rule),
            Some(vec!["maintainers".to_owned()])
        );
        let schema = validate(decls).unwrap();
        let authority = schema.authority();
        let book = schema.book("a").unwrap().name().clone();
        assert!(
            authority
                .rule_of(Some(&book))
                .unwrap()
                .named(DecideKind::Exempt)
                .is_some()
        );
        assert!(
            authority
                .rule_of(None)
                .unwrap()
                .named(DecideKind::Exempt)
                .is_some()
        );
    }

    #[test]
    fn a_time_of_a_rule_may_be_a_toml_date_but_not_one_with_no_offset() {
        let rule = |since: &str| {
            parse(&format!(
                "[[group]]\nname='m'\nmembers=['ana']\n[decide]\ndefault=['m']\nsince={since}\n"
            ))
        };
        let quoted = rule("'2026-11-11'").unwrap();
        let date = rule("2026-11-11").unwrap();
        let instant = rule("2026-11-11T00:00:00Z").unwrap();
        let millis = |d: &ShelfDecl| {
            d.decide
                .shelf
                .as_ref()
                .and_then(|r| r.since)
                .map(|t| t.millis())
        };
        assert_eq!(millis(&quoted), Some(1_794_355_200_000));
        assert_eq!(millis(&date), millis(&quoted));
        assert_eq!(millis(&instant), millis(&quoted));
        assert!(rule("2026-11-11T00:00:00").is_err());
    }

    #[test]
    fn a_rule_of_who_may_decide_that_cannot_be_used_is_a_problem_of_the_declaration() {
        let decls = parse(
            "[[group]]\nname='empty'\nmembers=[]\n\
             [[group]]\nname='late'\nmembers=[{name='ana', from='2026-12-01', until='2026-11-01'}]\n\
             [[book]]\nname='a'\ndir='a'\nkey='slug'\n\
             [book.decide]\napprove=['nobody']\ndeny=[]\n",
        )
        .unwrap();
        let problems: Vec<String> = validate(decls)
            .unwrap_err()
            .into_vec()
            .iter()
            .map(ToString::to_string)
            .collect();
        assert_eq!(
            problems,
            [
                "the group `empty` has no member",
                "the group `late`: the `from` of `ana` is not before its `until`",
                "book `a`: `[book.decide]` names the group `nobody`, which is not declared",
                "book `a`: `[book.decide]`: `deny` names no group",
                "a book declares who may decide, and `[decide]` does not: the records of no \
                 book (a move, the same meaning of an artifact) and those whose book cannot be \
                 told would escape every rule",
            ]
        );
        // A time that is neither form, and a kind no rule has, are failures to read the
        // TOML.
        assert!(parse("[decide]\nsince='soon'\n").is_err());
        assert!(parse("[decide]\nread=['a']\n").is_err());
    }

    #[test]
    fn approvals_are_read_and_a_rule_that_cannot_meet_them_is_a_problem_of_the_declaration() {
        let decide = |shelf: &str, book: &str| {
            format!(
                "[[group]]\nname='m'\nmembers=['ana', 'bo']\n\
                 [decide]\ndefault=['m']\n{shelf}\n\
                 [[book]]\nname='a'\ndir='a'\nkey='slug'\n\
                 [[book]]\nname='b'\ndir='b'\nkey='slug'\n\
                 [book.decide]\napprove=['m']\n{book}\n"
            )
        };
        let schema = validate(parse(&decide("approvals=2", "approvals=2")).unwrap()).unwrap();
        let book = schema.book("b").unwrap().name().clone();
        let authority = schema.authority();
        let two = Approvals::new(2).unwrap();
        assert_eq!(authority.rule_of(Some(&book)).unwrap().approvals(), two);
        assert_eq!(authority.rule_of(None).unwrap().approvals(), two);
        // An unruled book, and a rule that writes none, ask for one name.
        let unruled = schema.book("a").unwrap().name().clone();
        assert_eq!(
            authority.approvals(Some(&unruled), RuleTime::from_millis(0)),
            Approvals::ONE
        );
        let plain = validate(parse(&decide("", "")).unwrap()).unwrap();
        let unwritten = plain
            .authority()
            .approvals(Some(&book), RuleTime::from_millis(0));
        assert_eq!(unwritten, Approvals::ONE);

        let problems = |shelf: &str, book: &str| -> Vec<String> {
            validate(parse(&decide(shelf, book)).unwrap())
                .unwrap_err()
                .into_vec()
                .iter()
                .map(ToString::to_string)
                .collect()
        };
        assert_eq!(
            problems("approvals=3", "approvals=3"),
            [
                "book `b`: `[book.decide]` asks for 3 different names to approve, and only 2 may approve under it",
                "`[decide]` asks for 3 different names to approve, and only 2 may approve under it",
            ]
        );
        assert_eq!(
            problems("", "approvals=2"),
            [
                "`[decide]` asks for fewer different names (1) than book `b` (2): a declaration of the same meaning of an artifact keeps that book's approvals, and is ruled by `[decide]`"
            ]
        );
        assert_eq!(
            problems("approvals=11", "approvals=0"),
            [
                "book `b`: `[book.decide]`: `approvals` is 0, and it takes a number from 1 to 10",
                "`[decide]`: `approvals` is 11, and it takes a number from 1 to 10",
            ]
        );
        // A number of no whole number is a failure to read the TOML.
        assert!(parse(&decide("approvals='two'", "")).is_err());

        // `same` naming a group of fewer names than asked: no edit could ever count.
        let solo = "[[group]]\nname='m'\nmembers=['ana', 'bo']\n\
                    [[group]]\nname='s'\nmembers=['ana']\n\
                    [decide]\ndefault=['m']\napprovals=2\nsame=['s']\n";
        let problems: Vec<String> = validate(parse(solo).unwrap())
            .unwrap_err()
            .into_vec()
            .iter()
            .map(ToString::to_string)
            .collect();
        assert_eq!(
            problems,
            [
                "`[decide]` asks for 2 different names to declare a same meaning, and only 1 may declare a same meaning under it"
            ]
        );
        // A group that cannot be read is told once, not counted as too few names.
        let ghost = "[[group]]\nname='s'\nmembers=['ana']\n\
                     [decide]\ndefault=['s', 'ghost']\napprovals=2\n";
        let problems = validate(parse(ghost).unwrap()).unwrap_err().into_vec();
        assert_eq!(problems.len(), 1, "{problems:?}");
    }

    #[test]
    fn decide_that_reads_fewer_records_than_a_ruled_book_is_a_problem_of_the_declaration() {
        let declared = |shelf_since: &str, book_since: &str| {
            parse(&format!(
                "[[group]]\nname='m'\nmembers=['ana', 'bo']\n\
                 [decide]\ndefault=['m']\napprovals=2\n{shelf_since}\n\
                 [[book]]\nname='a'\ndir='a'\nkey='slug'\n\
                 [book.decide]\napprove=['m']\napprovals=2\n{book_since}\n"
            ))
            .unwrap()
        };
        let told = |shelf_since: &str, book_since: &str| -> Vec<String> {
            let problems = validate(declared(shelf_since, book_since)).err();
            problems.map_or_else(Vec::new, |problems| {
                problems.iter().map(ToString::to_string).collect()
            })
        };
        let later = "`[decide]` reads the records made from unix ms 1798761600000, and book `a` reads earlier ones: a declaration of the same meaning of an artifact made before then would be ruled by none, and keep that book's approvals with one name";
        // The book reads every record, `[decide]` only those from 2027.
        assert_eq!(told("since='2027-01-01'", ""), [later]);
        // The book reads from an earlier time than `[decide]`.
        assert_eq!(told("since='2027-01-01'", "since='2026-12-01'"), [later]);
        // As many records, or more: no problem.
        assert!(told("since='2027-01-01'", "since='2027-01-01'").is_empty());
        assert!(told("since='2026-12-01'", "since='2027-01-01'").is_empty());
        assert!(told("", "since='2027-01-01'").is_empty());
        assert!(told("", "").is_empty());

        // A book that asks for one name, as every book of a rule did before
        // `approvals`, puts no bound on `[decide]`'s `since`.
        let one = parse(
            "[[group]]\nname='m'\nmembers=['ana']\n\
             [decide]\ndefault=['m']\nsince='2027-01-01'\n\
             [[book]]\nname='a'\ndir='a'\nkey='slug'\n\
             [book.decide]\napprove=['m']\n",
        )
        .unwrap();
        assert!(validate(one).is_ok());
    }

    #[test]
    fn an_empty_file_declares_no_book() {
        let decls = parse("").unwrap();
        assert!(decls.books.is_empty());
        assert!(decls.presets.is_empty());
    }

    #[test]
    fn the_sample_of_init_reads_and_is_a_sound_declaration() {
        // `init::SAMPLE` is the public sample, the one `whyshelf init --template sample`
        // writes; this module has a small one of its own. What its links to tests
        // are is held by the test of the templates, in one place.
        let decls = parse(crate::shelf::init::SAMPLE).unwrap();
        let names: Vec<&str> = decls.books.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(
            names,
            ["finding", "requirement", "decision", "verification"]
        );
        assert_eq!(decls.defaults.artifact.as_deref(), Some("file"));
        // Its `cases` names tests by the preset `test`, so the space of tests is
        // offered beside that of files.
        let mut builtins = crate::shelf::artifact::file::presets();
        builtins.extend(crate::shelf::artifact::rust_test::presets());
        let mut offered = spaces();
        offered.insert(Space::new(crate::shelf::artifact::rust_test::RUST_TEST_SPACE).unwrap());
        let schema = Schema::declared(
            decls,
            &builtins,
            &KnownSpaces::from(offered),
            &Default::default(),
            &Default::default(),
        )
        .unwrap();
        assert_eq!(schema.books().len(), 4);
    }

    #[tokio::test]
    async fn a_missing_file_is_no_declaration_and_not_an_empty_one() {
        let dir = tempfile::tempdir().unwrap();
        let source = BooksToml::new(dir.path(), "books.toml".parse().unwrap());
        assert!(matches!(source.declarations(Side::After).await, Ok(None)));
    }

    #[tokio::test]
    async fn a_declaration_is_written_as_it_is_once_and_never_over_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let books = BooksToml::new(dir.path(), ".whyshelf/books.toml".parse().unwrap());
        assert_eq!(books.file().as_str(), ".whyshelf/books.toml");
        assert_eq!(books.in_the_way().await.unwrap(), None);
        let text = DeclarationText::new("# a comment\n[[book]]\nname='a'\ndir='a'\nkey='slug'\n");
        assert_eq!(books.create(&text).await.unwrap(), Creation::Created);
        assert_eq!(books.in_the_way().await.unwrap(), Some(books.file()));
        let written = tokio::fs::read_to_string(books.path()).await.unwrap();
        assert_eq!(written, text.as_str());
        assert_eq!(
            books
                .declarations(Side::After)
                .await
                .unwrap()
                .expect("a declaration")
                .books[0]
                .name,
            "a"
        );

        let other = DeclarationText::new("");
        assert_eq!(books.create(&other).await.unwrap(), Creation::AlreadyThere);
        let kept = tokio::fs::read_to_string(books.path()).await.unwrap();
        assert_eq!(kept, text.as_str());
    }

    #[test]
    fn a_text_is_read_by_the_reader_of_the_file() {
        let books = BooksToml::new(Path::new("/p"), "books.toml".parse().unwrap());
        assert!(matches!(
            books.declarations_in(&DeclarationText::new("[[book]]\nname=1\n")),
            Err(BooksError::Shape { .. })
        ));
        let decl = books
            .declarations_in(&DeclarationText::new(crate::shelf::init::MINIMAL))
            .unwrap();
        assert_eq!(decl.books.len(), 1);
    }
}
