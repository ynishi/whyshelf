//! The commands, as clap types.

use std::path::PathBuf;
use std::str::FromStr;

use clap::builder::{PossibleValue, PossibleValuesParser, TypedValueParser};
use clap::error::ErrorKind;
use clap::{Args, Subcommand};
use whyshelf_core::app::shelf::{
    ApproveChosenRequest, AttributionAsk, ChangeAsk, Choose, EntryInput, FilesAfter, GitAfter,
    JudgeRequest, Judgement, LIST_MARK, NewDocRequest, PendingScope, RUN_ORDER, WithdrawRequest,
    WithdrawSurplusRequest,
};
use whyshelf_core::domain::actor::Actor;
use whyshelf_core::domain::hash::SCHEME;
use whyshelf_core::domain::id::EntityId;
use whyshelf_core::domain::nonempty::{NonBlank, NonEmptySet, NonEmptyVec};
use whyshelf_core::domain::shelf::artifact::ArtifactName;
use whyshelf_core::domain::shelf::build::{NEXT_KEY_SAID, NEXT_KEY_TRIES, doc_file_said};
use whyshelf_core::domain::shelf::change_gate::{
    Named, NamedFrom, WITHIN_KEY, reference_words_said,
};
use whyshelf_core::domain::shelf::doc::{FALSE_WORD, TRUE_WORD};
use whyshelf_core::domain::shelf::ledger::{JudgedAt, JudgementId};
use whyshelf_core::domain::shelf::lookup::{Reference, reference_forms};
use whyshelf_core::domain::shelf::order::UPSTREAM_FIRST;
use whyshelf_core::domain::shelf::schema::{BookName, EntryName};
use whyshelf_infra::shelf::PROJECT_ROOT_SAID;
use whyshelf_infra::shelf::init::Template;
use whyshelf_infra::shelf::state::DEFAULT_UNTIL;
use whyshelf_infra::shelf::system::{NO_OFFSET, TimeError, parse_time, time_forms};

use super::new_lines::STDIN_PATH;
use super::output::GuideTopic;
use crate::args::decided::{Decide, Decided, held_by_parser};
use crate::args::relations::{WithRelations, relations};

/// The environment variable that names who judges.
pub const ACTOR_VAR: &str = "WHYSHELF_ACTOR";

/// The environment variable that names who ran the command, when it is not the one
/// who judges.
pub const RAN_BY_VAR: &str = "WHYSHELF_RAN_BY";

/// The mark between the name and the value of an entry (`new`) and of a condition
/// (`status --where`): the one mark [`split_name_value`] splits by, and the shapes the
/// helps, the refusals and the value names write ([`name_value_shape`],
/// [`name_value_name`]) are made of.
pub const NAME_VALUE_MARK: char = '=';

/// The mark that makes an entry one item of a list, written before
/// [`NAME_VALUE_MARK`] (`<entry>+=<item>`): the one mark `new` reads it by
/// ([`new_request`]), and [`item_shape`] writes.
pub const ITEM_MARK: char = '+';

/// The entry the shorthand `new --title` writes: one of the entries of a book, with
/// nothing of its own.
pub const TITLE_ENTRY: &str = "title";

/// The mark between the book and the link of a link of a book (`<book>.<link>`): the
/// one mark [`BookLink`] is split by, and [`book_link_shape`], [`book_link_name`] and
/// [`book_link_placeholder`] write.
pub const BOOK_LINK_MARK: char = '.';

/// `text` split at its first [`NAME_VALUE_MARK`] into the name before it and the value
/// after it, or none when it holds none: the one place an entry or a condition is
/// split, for `new` and for `status --where`.
pub fn split_name_value(text: &str) -> Option<(&str, &str)> {
    text.split_once(NAME_VALUE_MARK)
}

/// The shape of a name and a value, as a person writes them and the help shows them:
/// `<name>=<value>`, each word between `<` and `>`.
pub fn name_value_shape(name: &str, value: &str) -> String {
    format!("<{name}>{NAME_VALUE_MARK}<{value}>")
}

/// The shape of an item of a list, written one at a time: `<name>+=<item>`.
pub fn item_shape(name: &str, item: &str) -> String {
    format!("<{name}>{ITEM_MARK}{NAME_VALUE_MARK}<{item}>")
}

/// The name of the value of an argument that is a name and a value (`NAME=VALUE`), as
/// the usage shows it: each word in capitals, with no `<` and `>` (clap writes those).
pub fn name_value_name(name: &str, value: &str) -> String {
    format!(
        "{}{NAME_VALUE_MARK}{}",
        name.to_uppercase(),
        value.to_uppercase()
    )
}

/// The shape of a link of a book, as a person writes it and the help shows it:
/// `<book>.<link>`.
pub fn book_link_shape() -> String {
    format!("<book>{BOOK_LINK_MARK}<link>")
}

/// The name of the value of an argument that is a link of a book (`BOOK.LINK`), as the
/// usage shows it: with no `<` and `>` (clap writes those).
pub fn book_link_name() -> String {
    format!("BOOK{BOOK_LINK_MARK}LINK")
}

/// What a person writes in place of the covering link, in the guide: the book that
/// declares it and its name, as `book.link`. It is no word in `<...>`, since the parser
/// of `--from` reads names of lowercase letters, digits, `-` and `_` only, and the test
/// that parses every command of the guide would refuse one.
pub fn book_link_placeholder() -> String {
    format!("book{BOOK_LINK_MARK}link")
}

/// A link of a book as written in `--from`: `<book>.<link>`
/// ([`book_link_shape`]), read once by clap.
///
/// Neither grammar lets a name hold a `.` (a name is `a-z 0-9 - _`, at most 64
/// characters), so the text is split at its one [`BOOK_LINK_MARK`]; a text with none,
/// or more than one, is no link of a book.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookLink {
    /// The book that declares the link.
    pub book: BookName,
    /// The link.
    pub link: EntryName,
}

impl FromStr for BookLink {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let (book, link) = text
            .split_once(BOOK_LINK_MARK)
            .ok_or_else(|| format!("`{text}` is not `{}`", book_link_shape()))?;
        Ok(Self {
            book: BookName::new(book).map_err(|e| format!("the book of `{text}`: {e}"))?,
            link: EntryName::new(link).map_err(|e| format!("the link of `{text}`: {e}"))?,
        })
    }
}

/// A time as typed in an argument (`stats --since`, `judge approve --until`): read once,
/// when the arguments are read, by [`parse_time`], the one place a time is read. The
/// text is kept as it was typed, for an answer that echoes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeArg {
    /// The time as typed.
    text: String,
    /// The instant it names.
    at: JudgedAt,
}

impl FromStr for TimeArg {
    type Err = TimeError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        parse_time(text).map(|at| Self {
            text: text.to_owned(),
            at,
        })
    }
}

impl TimeArg {
    /// The instant the time names.
    pub fn at(&self) -> JudgedAt {
        self.at
    }

    /// The time as typed.
    pub fn text(&self) -> &str {
        &self.text
    }
}

// The helps of the arguments that are not one fixed sentence: each is a function that
// writes what the code that decides it says, so a help cannot differ from what the
// command does. A value or a form is said by the function or the constant that sits
// beside the code that decides it (`reference_forms`, `time_forms`, `NEXT_KEY_SAID`,
// the marks above); the words about the command line are written here.

/// The help of an argument that is one document, as `--help` shows it.
fn document_help() -> String {
    format!("The document: {}.", reference_forms())
}

/// The lead of the help of an argument that is documents, each read as a reference.
fn documents_each() -> String {
    format!("The documents, each {}.", reference_forms())
}

/// The help of the documents `reach` takes, as `--help` shows it.
fn reach_help() -> String {
    format!(
        "{} A reference that names no document, or several, is a request error.",
        documents_each()
    )
}

/// The help of the documents the verbs that judge take, as `--help` shows it: the order
/// they are judged in is the domain's ([`RUN_ORDER`]).
fn documents_help() -> String {
    format!(
        "{} They are judged in the order written, {RUN_ORDER}; write an upstream before \
         what stands on it.",
        documents_each()
    )
}

/// The help of the documents `judge approve` takes, as `--help` shows it: named alone,
/// they are judged as for the other verbs; `--stale` alone takes none, and in a run
/// `--pending` makes (alone or with `--stale`) they are taken in the order of that run
/// ([`UPSTREAM_FIRST`]).
fn approve_documents_help() -> String {
    format!(
        "{} Without --stale and --pending, they are judged in the order written, \
         {RUN_ORDER}; write an upstream before what stands on it. With --pending (alone \
         or with --stale), the run takes them {UPSTREAM_FIRST}.",
        documents_each()
    )
}

/// The help of the document `rekey` gives a new key, as `--help` shows it.
fn rekey_reference_help() -> String {
    format!(
        "The document that takes the new key: {}; a key that two files write names two \
         documents, so give its identifier.",
        reference_forms()
    )
}

/// The help of `--within` of `impact`, as `--help` shows it.
fn impact_within_help() -> String {
    format!(
        "The documents the change is meant for, each {}, each read at the end before the \
         change, or at the end after when it names nothing before (a document the change \
         adds). A key only the ledger knows before the change names the identity it had \
         then; to name a document that took that key since, give its identifier. Their \
         reach is the documents named and those that depend on them, transitively, on the \
         shelf before the change. A reference that names no document, or several, is a \
         request error.",
        reference_forms()
    )
}

/// The help of `--within` of `gate`, as `--help` shows it: the key of the trailer and
/// how a value is split are the domain's ([`WITHIN_KEY`], [`reference_words_said`]).
fn gate_within_help() -> String {
    format!(
        "The documents the change is meant for, as for `impact --within`; without it, the \
         values of the `{WITHIN_KEY}` trailers of the commits of the change are read \
         (`--since` only). References are {}, as the value of a trailer is.",
        reference_words_said()
    )
}

/// The help of an argument that is a time, as `--help` shows it: what it is for, then
/// the forms a time is written in and what is refused ([`time_forms`], [`NO_OFFSET`]).
fn time_help(lead: &str) -> String {
    format!("{lead}: {}. {NO_OFFSET}", time_forms())
}

/// The help of `stats --since`, as `--help` shows it.
fn since_help() -> String {
    time_help("Only the records at or after this time")
}

/// The help of `judge approve --until`, as `--help` shows it.
fn approve_until_help() -> String {
    time_help("When the approval lapses")
}

/// The help of `--until` of the flags of a change, as `--help` shows it: the end after
/// a change that was not named is the adapter's ([`DEFAULT_UNTIL`]).
fn until_help() -> String {
    format!("The commit after the change (default `{DEFAULT_UNTIL}`).")
}

/// The help of `--after` of the flags of a change, as `--help` shows it: the directory
/// after a change that was not named is the adapter's ([`PROJECT_ROOT_SAID`]).
fn after_help() -> String {
    format!("The directory of the project after the change (default {PROJECT_ROOT_SAID}).")
}

/// The help of `new --key`, as `--help` shows it. The next number, the file of a key
/// and the number of keys passed over are the domain's ([`NEXT_KEY_SAID`],
/// [`doc_file_said`], [`NEXT_KEY_TRIES`]), said here and not decided here, so the help
/// cannot differ from what `new` does.
fn key_help() -> String {
    format!(
        "The key (default: {NEXT_KEY_SAID}; a book of slugs needs one). \
         Without --key, a key whose file is already there is passed over for the next \
         number, up to {NEXT_KEY_TRIES} keys. The file is `{}`.",
        doc_file_said()
    )
}

/// The help of `rekey --key`, as `--help` shows it.
fn rekey_key_help() -> String {
    format!(
        "The new key (default: {NEXT_KEY_SAID}); it must be free. The file is `{}`.",
        doc_file_said()
    )
}

/// The help of `new --title`, as `--help` shows it.
fn title_help() -> String {
    format!(
        "A shorthand for the entry `{TITLE_ENTRY}{NAME_VALUE_MARK}<text>`, for a book that \
         declares a `{TITLE_ENTRY}` field; a book declares whether a title is required."
    )
}

/// The help of the entries of `new`, as `--help` shows it: the marks are the ones the
/// request is read by ([`new_request`], [`LIST_MARK`]) and the truth values the ones a
/// field reads ([`TRUE_WORD`], [`FALSE_WORD`]).
fn entries_help() -> String {
    format!(
        "More entries, `{}`. A list or tags field or a link takes `a{LIST_MARK}b`, or one \
         item at a time with `{}`, the `{LIST_MARK}` kept; a truth value `{TRUE_WORD}` or \
         `{FALSE_WORD}`; a whole number its digits. Links are keys.",
        name_value_shape("entry", "value"),
        item_shape("entry", "item")
    )
}

/// The help of `new --from`, as `--help` shows it: the shape of a line is the schema's,
/// and no key of it is written here.
fn from_lines_help() -> String {
    format!(
        "Write the documents of this file, one JSON object per line (`{STDIN_PATH}` is the \
         standard input); the shape of a line is `inputs.\"new --from\"` of `schema`. An \
         item of a link may be `{{\"as\": \"<name>\"}}`, the document of the line of that \
         name. Every line is judged before any file is written, and any line refused \
         writes nothing; the shelf is read once."
    )
}

/// The help of `status --where`, as `--help` shows it.
fn where_help() -> String {
    format!(
        "Only the documents of a book that declares the field, with the value given: equal \
         to it, or for a list or tags field holding it as an item; the text after the first \
         `{NAME_VALUE_MARK}` is the value. Repeat it for each condition a document must \
         hold. A field no book declares, a value no book reads as the field's type, and a \
         value left empty (`--where field{NAME_VALUE_MARK}`) are request errors."
    )
}

/// The help of a link of a book (`cover --link`, `judge exempt --from`), as `--help`
/// shows it: `what` is what the link is for.
fn book_link_help(what: &str) -> String {
    format!(
        "{what}, as `{}`: the book that declares it, and its name.",
        book_link_shape()
    )
}

/// The help of `cover --link`, as `--help` shows it.
fn cover_link_help() -> String {
    format!(
        "{} One that is no link to artifacts with a `cover` is a request error.",
        book_link_help("Only this link")
    )
}

/// The help of `judge exempt --from`, as `--help` shows it.
fn exempt_from_help() -> String {
    book_link_help("The covering link")
}

/// The help of `judge same --from`, as `--help` shows it.
fn same_from_help() -> String {
    format!(
        "The earlier hash the edit was read from (`{SCHEME}...`), for one document or \
         file, when approvals pinned several that do not mean the same."
    )
}

/// The help of `init --template`, as `--help` shows it: the templates and what each is
/// are listed beside it as the values it takes, and the default is the library's.
fn template_help() -> String {
    format!(
        "The template to write (default: `{}`).",
        Template::default().name()
    )
}

/// The help of the topic of `guide`, as `--help` shows it.
fn topic_help() -> String {
    format!("The topic (default: `{}`).", GuideTopic::default().name())
}

/// The name of a template of `init`, read by clap from the one closed set the
/// templates are ([`Template::ALL`]), so `--help` lists each with what it is, and a
/// name that is none is refused as every bad value is, with the names there are.
#[derive(Debug, Clone, Copy)]
pub struct TemplateName;

impl TemplateName {
    /// Each template as clap shows it: its name, and what it is.
    fn possible() -> impl Iterator<Item = PossibleValue> {
        Template::ALL
            .into_iter()
            .map(|t| PossibleValue::new(t.name()).help(t.about()))
    }
}

impl TypedValueParser for TemplateName {
    type Value = Template;

    fn parse_ref(
        &self,
        cmd: &clap::Command,
        arg: Option<&clap::Arg>,
        value: &std::ffi::OsStr,
    ) -> Result<Self::Value, clap::Error> {
        let name = PossibleValuesParser::new(Self::possible()).parse_ref(cmd, arg, value)?;
        // The parser above takes only the names of `Template::ALL`.
        Template::named(&name)
            .ok_or_else(|| clap::Error::new(ErrorKind::InvalidValue).with_cmd(cmd))
    }

    fn possible_values(&self) -> Option<Box<dyn Iterator<Item = PossibleValue> + '_>> {
        Some(Box::new(Self::possible()))
    }
}

/// Declares the enum of the commands, one variant for each group of them, and
/// [`GROUPS`], the groups in the order the help shows them, from one list: each
/// variant with the enum of its group's commands and its heading. A group is added by
/// one line here, which makes the variant and its row of [`GROUPS`] together; the
/// enum of a group that is not written does not build, and neither does a dispatch
/// that does not handle the variant.
///
/// It writes nothing else: the names of the commands and what each is are clap's,
/// derived from the enums of the groups, and the help reads them from there. The
/// attributes of the enum and of each variant are passed through as written.
macro_rules! command_groups {
    (
        $(#[$meta:meta])*
        pub enum $name:ident {
            $(
                $(#[$variant_meta:meta])*
                $variant:ident($group:ty) => $heading:literal,
            )+
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Subcommand)]
        pub enum $name {
            $(
                $(#[$variant_meta])*
                #[command(flatten)]
                $variant($group),
            )+
        }

        /// The groups of the commands, in the order the help shows them: each with
        /// its heading, and the function that adds its commands to a command (clap's,
        /// derived from the enum of the group).
        pub const GROUPS: &[(&str, fn(clap::Command) -> clap::Command)] = &[
            $(($heading, <$group as Subcommand>::augment_subcommands),)+
        ];
    };
}

command_groups! {
    /// The commands on the documents whose kinds the project declares in
    /// `.whyshelf/books.toml`, by the group the help shows each in. Each group is
    /// flattened: its commands are verbs at the top level, named from the variants
    /// of its enum as before.
    pub enum BooksCommand {
        /// Start a project, write documents and check them.
        Start(StartCommand) => "Start",
        /// Read the documents and what was decided about them.
        Read(ReadCommand) => "Read",
        /// After a change: what it makes stale, and what settles it.
        AfterChange(AfterChangeCommand) => "After a change",
        /// Record a judgement or a declaration.
        Judge(JudgeCommand) => "Judge",
        /// Put files back in the form, or give a document a new key.
        Repair(RepairCommand) => "Repair",
    }
}

/// The commands that start a project, write documents into it and check them.
#[derive(Debug, Subcommand)]
pub enum StartCommand {
    /// Start a project: the declaration and the documents of a template.
    ///
    /// Write `.whyshelf/books.toml` and the documents of a template beside it, with
    /// the files they name, where no declaration is; it writes nothing when one of
    /// the files it would write is there already, and writes no approval.
    Init {
        /// The template to write; its help, as `--help` shows it, is `template_help`.
        #[arg(long, value_name = "NAME", value_parser = TemplateName, help = template_help())]
        template: Option<Template>,
        /// A shorthand for `--template sample`.
        #[arg(long, conflicts_with = "template")]
        sample: bool,
    },
    /// Create one new document, or every document of a file of JSON lines.
    ///
    /// Create one new document, valid for its book, at the file of its key (see
    /// `--key`; never in place of a file that is there), or with `--from` every
    /// document of a file of JSON lines, all or none.
    New(Decided<NewArgs>),
    /// Check the declaration, the documents and the ledger.
    ///
    /// Check the declaration, the documents and the ledger: whether Git leaves out the
    /// declaration or the ledger, the books whose directory is not there, the links that
    /// cannot be followed, what no covering link reaches, and the names with nothing
    /// there and those that cannot be told now, the last two told and not wrong.
    Check,
    /// What the declaration says: every book, every link and every vocabulary.
    ///
    /// What the declaration says: every book and every link, in the order the
    /// declaration writes them, with a drawing of them, and every vocabulary with its
    /// words (no count of use: that is `vocabulary`); it reads nothing
    /// else.
    Map,
    /// The JSON Schema of the answer of every command, and of the files whyshelf reads.
    ///
    /// The JSON Schema of the answer of every command, and of what the declaration, a
    /// document's front matter and a record of the ledger may hold. It reads no
    /// document and no record.
    Schema {
        /// Also the schema of the front matter of the documents of each book, made
        /// from the declaration of this project.
        #[arg(long)]
        front_matter: bool,
    },
}

/// The commands that read the documents and what was decided about them, and the
/// guide.
#[derive(Debug, Subcommand)]
pub enum ReadCommand {
    /// The documents, what was decided about each and whether it holds.
    ///
    /// The documents, what was decided about each and whether it still holds; every
    /// document unless filtered. A document must pass every kind of filter given, and
    /// any one of the values of a kind repeated. The health is of the whole project,
    /// not of the documents listed.
    Status {
        /// Only the documents of this book; repeat it for any of several books. A book
        /// that is not declared is a request error.
        #[arg(long = "book", value_name = "NAME")]
        books: Vec<String>,
        /// Only the documents at this standing, in the word an answer gives (a word
        /// that is none is a request error, told with the words there are); repeat it
        /// for any of several.
        #[arg(long = "standing", value_name = "WORD")]
        standings: Vec<String>,
        /// Only the approved documents read by this many names now, in the word an
        /// answer gives (a word that is none is a request error, told with the words
        /// there are); repeat it for any of several.
        #[arg(long = "readers", value_name = "WORD")]
        readers: Vec<String>,
        /// Only the documents of a book that declares the field, with the value given;
        /// its help, as `--help` shows it, is `where_help`.
        #[arg(
            long = "where",
            value_name = name_value_name("field", "value"),
            help = where_help()
        )]
        wheres: Vec<String>,
        /// Only the documents of a book that declares the field, which hold no
        /// value for it: they do not write it, or write it with nothing in it. Repeat
        /// it for each field a document must hold none of; it is one more condition
        /// beside the others, as `--where` is. A field no book declares, one that
        /// is also asked with `--where`, and one that every book that declares it
        /// requires are request errors.
        #[arg(long = "without", value_name = "FIELD")]
        withouts: Vec<String>,
        /// Only the documents of a book that declares the field, which hold a value
        /// for it, whichever value: they write it with something in it. Repeat it for
        /// each field a document must hold; it is one more condition beside the
        /// others, as `--where` is, and may be given with `--where` on the same field.
        /// A field no book declares, and one that is also asked with `--without`, are
        /// request errors. It is for finding the documents that hold a field before
        /// the declaration of it is taken out.
        #[arg(long = "with", value_name = "FIELD")]
        withs: Vec<String>,
    },
    /// One document in full, with where its approval stops holding.
    Get {
        /// The document; its help, as `--help` shows it, is `document_help`.
        #[arg(help = document_help())]
        reference: Reference,
        /// Show what the approval that stands saw instead: the document, the
        /// upstreams and the artifacts, each with its content as it was approved, or
        /// why that cannot be read back.
        #[arg(long)]
        approved: bool,
    },
    /// What a document links to and what links to it, transitively.
    Trace {
        /// The document; its help, as `--help` shows it, is `document_help`.
        #[arg(help = document_help())]
        reference: Reference,
    },
    /// What depends on the documents named, and what they stand on.
    ///
    /// What depends on the documents named and what all of them stand on: every
    /// document whose `Depends` links reach one named, transitively, the artifacts each
    /// stands on (its links now and the pins of its approval) with where each lives, and
    /// the files of the project all of it is in; what may depend on them and could not
    /// be read is counted, with a warning on stderr.
    Reach {
        /// The documents; their help, as `--help` shows it, is `reach_help`.
        #[arg(required = true, value_name = "REFERENCE", help = reach_help())]
        references: Vec<Reference>,
    },
    /// What the covering links to artifacts expect, and how each stands.
    ///
    /// What the covering links to artifacts expect, and how each stands: for each
    /// link that declares a `cover`, the selection of names it takes, whether every
    /// name it takes is listed, and which names are reached by a document, exempt or
    /// a gap. A gap, a listing that is not the whole and a selection that takes
    /// nothing are told, not failed (`check` fails them).
    Cover {
        /// Only this link; its help, as `--help` shows it, is `cover_link_help`.
        #[arg(
            long,
            value_name = book_link_name(),
            value_parser = BookLink::from_str,
            help = cover_link_help()
        )]
        link: Option<BookLink>,
    },
    /// The documents linked neither way.
    ///
    /// The documents linked neither way (look there first), those no link reaches and
    /// those that hold none, those decided against apart.
    Unlinked {
        /// Only the documents of this book.
        #[arg(long)]
        book: Option<String>,
        /// Of the two one-way lists, only the documents no link reaches.
        #[arg(long, conflicts_with = "no_outgoing")]
        no_incoming: bool,
        /// Of the two one-way lists, only the documents that hold no link.
        #[arg(long)]
        no_outgoing: bool,
    },
    /// How the work went, from the ledger and the documents.
    ///
    /// How the work went, from the ledger and the documents: approvals made again,
    /// the time documents stayed pending, the runs of `judge` (one that writes no
    /// decision, as `revoke`, `same` and `withdraw`, is no run here), and the
    /// documents and artifacts that changed under approvals made again; it writes
    /// nothing.
    Stats {
        /// Only the records at or after this time; its help, as `--help` shows it, is
        /// `since_help`.
        #[arg(long, help = since_help())]
        since: Option<TimeArg>,
    },
    /// The signs of what the shelf costs to keep.
    ///
    /// The signs of what the shelf costs to keep, each a fact of the ledger, the
    /// declaration or a listing, with the commands to look further: a file named
    /// whole where another space lists names in it, a file no listing could be made
    /// of, a document or an artifact changed under approvals made again with no
    /// declaration naming it, an artifact several documents stand on, and a pinned
    /// name with nothing behind it now. Each kind is told the costliest first, and
    /// only the first of each kind are shown, with how many there are and how many
    /// are shown, and the command with `--all` when any is cut. It never says what an
    /// edit meant, and writes nothing.
    Doctor {
        /// Show every finding of every kind, not only the costliest of each.
        #[arg(long)]
        all: bool,
    },
    /// The words of each vocabulary and how many documents hold each.
    ///
    /// Each vocabulary of the declaration, in the order the declaration writes them (or
    /// only those named), with each of its words and how many valid documents hold it,
    /// by book and field; a word no document holds is listed with none. A document of
    /// any standing counts, once for each word it holds; one that is not valid does not.
    /// It writes nothing.
    Vocabulary {
        /// Only this vocabulary; repeat it for several. Without one, every vocabulary.
        /// A name that is no vocabulary of the declaration is a request error.
        #[arg(value_name = "NAME")]
        names: Vec<String>,
    },
    /// The guide: how the commands are used, in the order of the work.
    ///
    /// One topic of the guide, as text, with the commands it gives, each made from this
    /// command line and carrying the `--root` the run had. It reads nothing of the
    /// project and writes nothing.
    Guide {
        /// The topic; its help, as `--help` shows it, is `topic_help`.
        #[arg(value_enum, help = topic_help())]
        topic: Option<GuideTopic>,
    },
}

/// The commands for after a change: what it makes stale, and what can settle it.
#[derive(Debug, Subcommand)]
pub enum AfterChangeCommand {
    /// Whether a change makes approvals not hold.
    ///
    /// Whether a change makes approvals not hold: the project before and after it,
    /// read the same one way and each judged at one time, and for every document
    /// whether its approval held, holds, and whether the change adds a cause that
    /// makes it not hold, by the rule `stale` uses, with where it starts, or what
    /// cannot be told. The way is the flags': through Git (`--since`) or through two
    /// directories (`--before`); an end that cannot be opened as asked is a request
    /// error. With `--within`, it also answers for every document whether the change
    /// reaches it and, if so, whether it is inside the reach of the documents named as
    /// the project stood before the change. It writes nothing.
    Impact(WithRelations<ImpactArgs>),
    /// Two revisions of the project side by side.
    ///
    /// Two revisions of the project side by side: each read by its own declaration and
    /// ledger, the same one way and each judged at one time, every document on the
    /// side or sides it is on, with its file, standing and holding there and whether
    /// its content is the same; each book and each covering link with what each side
    /// declares and holds (the gaps at one side only told). A side with no
    /// declaration, or one that cannot be used, is that side's answer. It compares the
    /// two ends as given: for what a branch changed since it left another, give
    /// `--since $(git merge-base A B) --until B`. It also says whether the ledger
    /// before is kept whole after, and whether who committed what the change wrote may
    /// write it, by the side before's `.whyshelf/commits.toml`. The ledger only grows:
    /// a decision is taken back by a record that withdraws it, so every record of the
    /// side before is expected in the side after, and one that is gone or rewritten is
    /// told with the documents it is about. It writes nothing.
    Contrast {
        /// How the two sides are read.
        #[command(flatten)]
        way: Decided<ChangeWay>,
        /// List every document, the same at both sides too; by default those that are
        /// the same at both sides are only counted.
        #[arg(long)]
        all: bool,
        /// Exit 1 when the gate of contrast does not pass (the ledger before kept whole
        /// after, and who committed what the change wrote), otherwise 0. What differs
        /// in the documents does not change the exit.
        #[arg(long)]
        exit_code: bool,
    },
    /// The gate on a change: every part of it, in one answer.
    ///
    /// The gate on a change, in one answer: `check`, `fmt --check` and `stale` on the
    /// work tree, and, with a base (`--since` or `--before`, the flags of `impact`),
    /// whether the ledger before is kept whole after and who committed what the change
    /// wrote may write it (`contrast`) and, when the change names the documents it is
    /// meant for, whether it stays inside them (`impact --within`). Each part answers
    /// as its own command does; an end that cannot be opened is answered as `contrast`
    /// answers it. It writes nothing.
    Gate(Decided<WithRelations<GateArgs>>),
    /// The approvals that no longer hold, with where each starts to fail.
    ///
    /// The approvals that no longer hold, strongest first, with where each starts to
    /// fail, and for each origin the commands that can settle it with what each does;
    /// `guide` opens the topic `after-change`.
    Stale {
        /// Exit 1 when any approval does not hold (as `git diff --exit-code`), or
        /// stands on a name that cannot be told now, so a script or CI can fail on
        /// it; without it the exit is 0.
        #[arg(long)]
        exit_code: bool,
    },
    /// The approvals that no longer hold, in units of work that share nothing.
    ///
    /// The approvals that no longer hold, divided into units of work that share
    /// nothing: no unit stands on an artifact that lives in a file another stands on,
    /// on a document of another, or on an upstream outside them that holds another
    /// back; each unit with its documents in the order `judge approve --stale` takes
    /// them, the files its artifacts live in, and the upstreams it waits on. It writes
    /// nothing.
    Units {
        /// Divide the pending documents too.
        #[arg(long)]
        pending: bool,
    },
    /// Each item of an approval, as approved and as it is now.
    ///
    /// Each item of the approval that stands about a document, as it was approved and
    /// as it is now, with a line diff where both are text.
    Diff {
        /// The document; its help, as `--help` shows it, is `document_help`.
        #[arg(help = document_help())]
        reference: Reference,
    },
    /// The pinned names with nothing behind them now, and where they may be.
    ///
    /// The names approvals pinned something at that have nothing behind them now
    /// (read through the moves declared), each with the documents that pin it and
    /// where its space's adapter suggests it moved (for files: the same content, then
    /// Git's renames since the approval); it declares nothing and writes nothing.
    Moves,
}

/// The command that records judgements and declarations.
#[derive(Debug, Subcommand)]
pub enum JudgeCommand {
    /// Record a judgement or a declaration about a document.
    ///
    /// Record a judgement about a document.
    #[command(subcommand)]
    Judge(Verb),
}

/// The commands that put files back in the one form, or give a document a new key.
#[derive(Debug, Subcommand)]
pub enum RepairCommand {
    /// Write every document's file in the one form `new` writes.
    ///
    /// Write every document's file in the one form `new` writes, when that changes no
    /// reading of it; a file it cannot write so is left as it is, and listed with why.
    /// With `--drop NAME` it also takes out of each file the entry of that name, when
    /// the book of the file declares no field, link or link to artifacts of that name,
    /// and says which names it took out of which file.
    Fmt {
        /// Write nothing: list the files not in the form, those it would write and
        /// those it would leave alone apart, and exit 1 when there is any of either;
        /// with `--drop`, the names it would take out of each file too.
        #[arg(long)]
        check: bool,
        /// Take the entry of this name out of every file whose book does not declare
        /// it (a field, a link or a link to artifacts taken out of the declaration of
        /// the books); an entry of that name in a book that declares it stays. A name
        /// that is `id` or `key`, or that every book declares, or that is empty is a
        /// request error, and nothing is written. Repeat it for each name.
        #[arg(long = "drop", value_name = "NAME")]
        drops: Vec<String>,
    },
    /// Give one document a new key, and rewrite the links that mean it.
    ///
    /// Give one document a new key, and rewrite the links that mean it: for two
    /// documents of one key after a merge, the one to renumber. The identity stays.
    /// Each document that writes the old key in a link is decided by the approval that
    /// stands about it (what it pinned) or by `--follow`, `--stay` or `--both`; one
    /// that is neither is refused with every such document listed, and nothing is
    /// written. The files are written all or none, and the ledger is not written.
    Rekey {
        /// The document that takes the new key; its help, as `--help` shows it, is
        /// `rekey_reference_help`.
        #[arg(help = rekey_reference_help())]
        reference: Reference,
        /// The new key; its help, as `--help` shows it, is `rekey_key_help`.
        #[arg(long, value_name = "KEY", help = rekey_key_help())]
        key: Option<String>,
        /// A document whose link to the old key means the document that takes the new
        /// key: it is rewritten to the new key. Repeat it for each.
        #[arg(long = "follow", value_name = "REF")]
        follow: Vec<Reference>,
        /// A document whose link to the old key means the other document that writes
        /// it: it is left as it is. Repeat it for each.
        #[arg(long = "stay", value_name = "REF")]
        stay: Vec<Reference>,
        /// A document whose link to the old key means both: it keeps the old key and
        /// gains the new one. Repeat it for each.
        #[arg(long = "both", value_name = "REF")]
        both: Vec<Reference>,
        /// Plan and check as before a write, and write nothing.
        #[arg(long)]
        dry_run: bool,
    },
}

/// How the two ends of a change are read, for every command that reads two: through
/// Git or through two directories.
///
/// The flags are written once, in [`ChangeFlags`]; whether one of them is required is
/// the group of the command that holds them (here `way`, required; for `gate`,
/// `gate_way`, not required).
#[derive(Debug, Args)]
#[group(skip)]
// The group `way` is the parser's: one of the two flags is needed. `ChangeWay::decide`
// relies on it.
#[command(group(clap::ArgGroup::new("way").required(true).args(["since", "before"])))]
pub struct ChangeWay {
    /// The flags.
    #[command(flatten)]
    pub flags: WithRelations<ChangeFlags>,
}

/// The flags that name the two ends of a change, with no group: through Git
/// (`--since`) or through two directories (`--before`).
#[derive(Debug, Args)]
#[group(skip)]
pub struct ChangeFlags {
    /// The commit before the change: a revision Git reads. Each end read through Git is
    /// converted by its own `.gitattributes`, and no filter driver is run. Only the
    /// repository's attributes convert a file, not those of your own settings.
    #[arg(long, conflicts_with_all = ["before", "after"])]
    pub since: Option<String>,
    /// The commit after the change; its help, as `--help` shows it, is `until_help`.
    #[arg(long, conflicts_with_all = ["index", "before"], help = until_help())]
    pub until: Option<String>,
    /// The index after the change: what is staged. A path added with `git add -N` reads
    /// there as an empty file.
    #[arg(long, conflicts_with = "before")]
    pub index: bool,
    /// The directory of the project before the change (whyshelf makes none:
    /// `git worktree add --detach <dir> <rev>` makes one).
    #[arg(long)]
    pub before: Option<PathBuf>,
    /// The directory of the project after the change; its help, as `--help` shows it,
    /// is `after_help`.
    #[arg(long, help = after_help())]
    pub after: Option<PathBuf>,
}

/// The arguments of `impact`.
#[derive(Debug, Args)]
#[group(skip)]
pub struct ImpactArgs {
    /// How the two ends are read.
    #[command(flatten)]
    pub way: Decided<ChangeWay>,
    /// The documents the change is meant for; their help, as `--help` shows it, is
    /// `impact_within_help`.
    #[arg(long, num_args = 1.., value_name = "REFERENCE", help = impact_within_help())]
    pub within: Vec<Reference>,
    /// Exit 1 when the gate on the documents named does not pass, otherwise 0. The
    /// verdicts and when the gate passes are on the page of the library's
    /// `domain::shelf::within`.
    #[arg(long)]
    pub exit_code: bool,
}

/// The arguments of `gate`.
#[derive(Debug, Args)]
#[group(skip)]
// The group is on the struct, so `apply` finds it: a variant's attributes are added
// after its arguments.
#[command(group(clap::ArgGroup::new("gate_way").args(["since", "before"])))]
pub struct GateArgs {
    /// How the two ends are read, when there is a base.
    #[command(flatten)]
    pub flags: WithRelations<ChangeFlags>,
    /// The documents the change is meant for; their help, as `--help` shows it, is
    /// `gate_within_help`.
    #[arg(long, num_args = 1.., value_name = "REFERENCE", help = gate_within_help())]
    pub within: Vec<String>,
}

impl ChangeFlags {
    /// The ends the flags name: the one place they are made from the flags, and the one
    /// place an end left out is told from one given. Through Git, the end after is
    /// `--index`, else `--until` as given, else [`GitAfter::Default`]; through two
    /// directories, `--before`, and `--after` as given, else [`FilesAfter::ProjectRoot`].
    /// What each default is, is the adapter's. None when no flag names a change.
    pub fn ask(&self) -> Option<ChangeAsk> {
        match (&self.since, &self.before) {
            (Some(since), _) => Some(ChangeAsk::Git {
                since: since.clone(),
                until: match (self.index, &self.until) {
                    (true, _) => GitAfter::Index,
                    (false, Some(rev)) => GitAfter::Commit(rev.clone()),
                    (false, None) => GitAfter::Default,
                },
            }),
            (None, Some(before)) => Some(ChangeAsk::Files {
                before: before.clone(),
                after: match &self.after {
                    Some(dir) => FilesAfter::Dir(dir.clone()),
                    None => FilesAfter::ProjectRoot,
                },
            }),
            (None, None) => None,
        }
    }
}

/// The help of `--actor`, as `--help` shows it: the one wording for every verb. The
/// variable it names is [`ACTOR_VAR`], said here and not written again.
fn actor_help() -> String {
    format!(
        "Who answers for what the command records (default: `{ACTOR_VAR}`, else Git's \
         `user.name`)."
    )
}

/// The help of `--ran-by`, as `--help` shows it: the one wording for every verb. The
/// variable it names is [`RAN_BY_VAR`].
fn ran_by_help() -> String {
    format!(
        "Who ran the command, when not the one who answers for it (default: \
         `{RAN_BY_VAR}`, else no one)."
    )
}

/// Who acts and who ran the command, for every verb that records: one set of arguments
/// with one help, read as names when the arguments are read.
///
/// The names stay as the command line gave them; a name left out is the actor port's
/// (see [`AttributionAsk`]).
#[derive(Debug, Args)]
#[group(skip)]
pub struct AttributionArgs {
    /// Who answers for what the command records; its help, as `--help` shows it, is
    /// `actor_help`.
    #[arg(long, help = actor_help())]
    actor: Option<Actor>,
    /// Who ran the command, when not the one who answers for it; its help, as `--help`
    /// shows it, is `ran_by_help`.
    #[arg(long = "ran-by", value_name = "NAME", help = ran_by_help())]
    ran_by: Option<Actor>,
}

impl From<AttributionArgs> for AttributionAsk {
    /// The one place the names of the command line become the request's.
    fn from(by: AttributionArgs) -> Self {
        Self {
            actor: by.actor,
            ran_by: by.ran_by,
        }
    }
}

/// The documents a verb judges.
#[derive(Debug, Args)]
#[group(skip)]
pub struct Documents {
    /// The documents, in order; their help, as `--help` shows it, is `documents_help`.
    #[arg(required = true, num_args = 1.., help = documents_help())]
    pub references: Vec<Reference>,
}

/// The arguments of `judge same`.
#[derive(Debug, Args)]
#[group(skip)]
pub struct SameArgs {
    /// The documents edited, in order.
    #[arg(num_args = 0..)]
    pub references: Vec<Reference>,
    /// An artifact, by its name as a link writes it (for the space `file`, its
    /// path under the root), in the one space the documents link it in; may be
    /// repeated.
    #[arg(long = "artifact", value_name = "NAME")]
    pub artifacts: Vec<ArtifactName>,
    /// The earlier hash the edit was read from; its help, as `--help` shows it, is
    /// `same_from_help`.
    #[arg(long, value_name = "HASH", help = same_from_help())]
    pub from: Option<String>,
    /// Why the meaning is kept.
    #[arg(long)]
    pub reason: NonBlank,
    /// Who declares it, and who ran the command.
    #[command(flatten)]
    pub by: AttributionArgs,
}

/// How `judge approve` is asked: the documents named, each approved as it is, or a run
/// the rules choose.
#[derive(Debug)]
pub enum ApproveAsk {
    /// The documents named, one approval request each.
    Named(Vec<JudgeRequest>),
    /// Every document the rules `--stale` and `--pending` choose, in one run.
    Chosen(ApproveChosenRequest),
}

/// The arguments of `judge approve`.
#[derive(Debug, Args)]
#[group(skip)]
pub struct ApproveArgs {
    /// The documents; their help, as `--help` shows it, is `approve_documents_help`.
    #[arg(num_args = 1.., help = approve_documents_help())]
    references: Vec<Reference>,
    /// Approve again what is expired or stale; its help, as `--help` shows it, is
    /// `stale_help`.
    #[arg(long, help = stale_help())]
    stale: bool,
    /// Approve the pending documents; its help, as `--help` shows it, is
    /// `pending_help`.
    #[arg(long, help = pending_help())]
    pending: bool,
    /// Approve even a document whose approval would only repeat the actor's own
    /// (same pins, same expiry, by one who approved that content), for a person
    /// who read it again; without it, such a document is left out, with a
    /// warning on stderr. Another actor's approval of the same content is
    /// written without it.
    #[arg(long, conflicts_with_all = ["stale", "pending"])]
    again: bool,
    /// Why.
    #[arg(long)]
    reason: Option<NonBlank>,
    /// Who judges, and who ran the command.
    #[command(flatten)]
    by: AttributionArgs,
    /// When the approval lapses; its help, as `--help` shows it, is
    /// `approve_until_help`.
    #[arg(long, help = approve_until_help())]
    until: Option<TimeArg>,
}

/// What `--stale` without `--pending` does not take, said once: the help of `--stale`
/// and its refusal read it.
const STALE_ALONE: &str = "takes no document without --pending";

/// The help of `--stale`, as `--help` shows it: the order is the domain's
/// ([`UPSTREAM_FIRST`]).
fn stale_help() -> String {
    format!(
        "Approve again, in one run and {UPSTREAM_FIRST}, every approval that is expired or \
         stale and would hold once approved; the rest are left out, each with a warning on \
         stderr. It {STALE_ALONE}."
    )
}

/// The help of `--pending`, as `--help` shows it: the order is the domain's
/// ([`UPSTREAM_FIRST`]).
fn pending_help() -> String {
    format!(
        "Approve, in one run and {UPSTREAM_FIRST}, every pending document (never approved, \
         or every approval withdrawn) that would hold once approved, or only the documents \
         named, each pending, and the pending documents they stand on through `depends` \
         links; the rest are left out, each with a warning on stderr (may be given with \
         --stale, as one run)."
    )
}

/// The arguments of `judge withdraw`.
#[derive(Debug, Args)]
#[group(skip)]
// The group `withdrawn` is the parser's: exactly one of the records and `--surplus`.
// `WithdrawArgs::decide` relies on it.
#[command(group(clap::ArgGroup::new("withdrawn").required(true).args(["records", "surplus"])))]
pub struct WithdrawArgs {
    /// The ids of the records, as answers and notices show them.
    #[arg(num_args = 1.., value_name = "RECORD_ID")]
    records: Vec<String>,
    /// Withdraw, in one run and with one revocation, the exemptions that need no
    /// decision to withdraw: unneeded exemptions (the link reaches the document or name now, is no
    /// covering link of it any more, or the document was decided against), and
    /// all but one of each repeated; one that is unneeded because the document
    /// is not valid now, the listing does not take the name now, or names are
    /// found in the part is left for you to look at and to withdraw by its id.
    #[arg(long)]
    surplus: bool,
    /// Why.
    #[arg(long)]
    reason: NonBlank,
    /// Who withdraws them, and who ran the command.
    #[command(flatten)]
    by: AttributionArgs,
}

/// How `judge withdraw` is asked: records named, or every exemption that is surplus.
#[derive(Debug)]
pub enum WithdrawAsk {
    /// The records named, at least one.
    Records(WithdrawRequest),
    /// Every exemption that is surplus.
    Surplus(WithdrawSurplusRequest),
}

/// The arguments of `new`.
#[derive(Debug, Args)]
#[group(skip)]
// The group `source` is the parser's: exactly one of the book and `--from`.
// `NewArgs::decide` relies on it.
#[command(group(clap::ArgGroup::new("source").required(true).args(["book", "from"])))]
pub struct NewArgs {
    /// The book.
    book: Option<String>,
    /// A shorthand for an entry of the title; its help, as `--help` shows it, is
    /// `title_help`.
    #[arg(long, help = title_help())]
    title: Option<String>,
    /// The key; its help, as `--help` shows it, is `key_help`.
    #[arg(long, help = key_help())]
    key: Option<String>,
    /// More entries; their help, as `--help` shows it, is `entries_help`.
    #[arg(help = entries_help())]
    entries: Vec<String>,
    /// The body.
    #[arg(long)]
    body: Option<String>,
    /// The file of the documents to write; its help, as `--help` shows it, is
    /// `from_lines_help`.
    #[arg(
        long,
        value_name = "PATH",
        conflicts_with_all = ["title", "key", "entries", "body"],
        help = from_lines_help()
    )]
    from: Option<String>,
}

/// How `new` is asked: the documents of a file, or one document.
#[derive(Debug)]
pub enum NewAsk {
    /// The documents of the file at `path` ([`STDIN_PATH`] is the standard input). The
    /// file is read by [`new_lines`](super::new_lines), an async read the parse does
    /// not do.
    Lines {
        /// The path, as typed.
        path: String,
    },
    /// One document.
    One(NewDocRequest),
}

/// How `gate` is asked: the gate on the work tree, or on a change. The ends of a change
/// are the flags' ([`ChangeFlags::ask`], as for `impact` and `contrast`); `gate` adds
/// where the documents the change is meant for are read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GateAsk {
    /// No base: the gate on the work tree.
    Tree,
    /// A base: the gate on the change between `ends`, with the documents it names read
    /// from `named`.
    Change {
        /// The ends the flags name.
        ends: ChangeAsk,
        /// Where the documents it names are read from.
        named: NamedFrom,
    },
}

/// The verbs of a judgement.
#[derive(Debug, Subcommand)]
pub enum Verb {
    /// The document is sound as it is now.
    Approve(Decided<WithRelations<ApproveArgs>>),
    /// The document is refused as it is now.
    Deny {
        /// The documents.
        #[command(flatten)]
        documents: Documents,
        /// Why.
        #[arg(long)]
        reason: Option<NonBlank>,
        /// Who judges, and who ran the command.
        #[command(flatten)]
        by: AttributionArgs,
    },
    /// The document is to be replaced.
    Deprecate {
        /// The documents.
        #[command(flatten)]
        documents: Documents,
        /// A document that replaces it (checked against its `replaces` links).
        #[arg(long)]
        successor: Option<Reference>,
        /// Why.
        #[arg(long)]
        reason: Option<NonBlank>,
        /// Who judges, and who ran the command.
        #[command(flatten)]
        by: AttributionArgs,
    },
    /// The document is no longer kept.
    Retire {
        /// The documents.
        #[command(flatten)]
        documents: Documents,
        /// Why.
        #[arg(long)]
        reason: Option<NonBlank>,
        /// Who judges, and who ran the command.
        #[command(flatten)]
        by: AttributionArgs,
    },
    /// Withdraw the decision that stands about the document.
    Revoke {
        /// The documents.
        #[command(flatten)]
        documents: Documents,
        /// Why.
        #[arg(long)]
        reason: NonBlank,
        /// Who judges, and who ran the command.
        #[command(flatten)]
        by: AttributionArgs,
    },
    /// Declare that an edit keeps the meaning of what it changed.
    ///
    /// Declare that an edit keeps the meaning: the approvals that pinned the hash
    /// before it stay fresh, with a notice.
    Same(WithRelations<SameArgs>),
    /// Declare that an artifact moved from one name to another.
    ///
    /// Declare that an artifact moved from one name to another, one
    /// move per run: an approval's pin of something at the old name, made at or
    /// before the declaration, is read as a pin of the new one, with the hash it
    /// pinned (a pin of the old name as absent is read as written). The old
    /// name has nothing behind it now and the new one has something, as the space's
    /// adapter says.
    Moved {
        /// Move every name under a prefix: OLD and NEW are prefixes (a directory, a
        /// module, a file and a path in it), and each space's adapter says which of the
        /// names pinned are under OLD and what each is under NEW. Every name an approval
        /// pins under OLD (in any space) is declared moved to the same name under NEW,
        /// one declaration for each, in one run: all or none.
        #[arg(long)]
        prefix: bool,
        /// The old name (for the space `file`, its path under the root): the name a
        /// pin of something there, of an approval that stands, is read as now, in the
        /// one space it is in. With `--prefix`, the prefix the names are under now.
        #[arg(value_name = "OLD")]
        from: String,
        /// The new name, in the same space. With `--prefix`, the prefix they are
        /// moved under.
        #[arg(value_name = "NEW")]
        to: String,
        /// Why it is the same thing.
        #[arg(long)]
        reason: NonBlank,
        /// Who declares it, and who ran the command.
        #[command(flatten)]
        by: AttributionArgs,
    },
    /// Declare that documents or artifacts need not be reached by one covering link.
    ///
    /// Declare that each document, or each artifact with `--artifact`, is not expected
    /// to be reached by one covering link: `check` does not list it as uncovered for
    /// that link, and does not fail it under `cover = true`. The link is declared with
    /// a cover and points into the document's book (or to artifacts, for an artifact),
    /// does not reach the subject now, and a document is not decided against; an
    /// artifact is one the link's selection takes now.
    #[command(group(clap::ArgGroup::new("subjects").required(true).args(["references", "artifacts"])))]
    Exempt {
        /// The documents; their help, as `--help` shows it, is `documents_each`.
        #[arg(num_args = 0.., help = documents_each())]
        references: Vec<Reference>,
        /// An artifact, by its name as a link writes it (for the space `file`, its
        /// path under the root), in the space of the link; may be repeated.
        #[arg(long = "artifact", value_name = "NAME")]
        artifacts: Vec<ArtifactName>,
        /// The covering link; its help, as `--help` shows it, is `exempt_from_help`.
        #[arg(
            long,
            required = true,
            value_name = book_link_name(),
            value_parser = BookLink::from_str,
            help = exempt_from_help()
        )]
        from: BookLink,
        /// Why the document is meant to stay unreached.
        #[arg(long)]
        reason: NonBlank,
        /// Who declares it, and who ran the command.
        #[command(flatten)]
        by: AttributionArgs,
    },
    /// Withdraw decisions or declarations by their record, or the surplus exemptions.
    Withdraw(Decided<WithdrawArgs>),
    /// Raise the pins that read the same under this whyshelf's interpretation.
    ///
    /// Raise the pins whose hash is the same under this whyshelf's interpretation and
    /// was made under an older version of it, and those whose content, read under the
    /// version of its space they were made under (a space that keeps it), is unchanged:
    /// one declaration for each approval, with the record of the hashes when a space is
    /// raised; the approval is not written again (who approved, why, the expiry and the
    /// readers stay). With nothing to raise, nothing is written. `check` says how many
    /// pins there are.
    Reinterpret {
        /// The documents whose approvals' pins to raise; every approval that stands
        /// when none is named.
        #[arg(num_args = 0..)]
        references: Vec<Reference>,
        /// Who declares it, and who ran the command.
        #[command(flatten)]
        by: AttributionArgs,
        /// Make the records and write none: the answer shows the records a run that
        /// writes would write (their ids and time are this run's), and the pins left
        /// stale with why. Who acts is asked as for a run that writes.
        #[arg(long = "dry-run")]
        dry_run: bool,
    },
}

// The relations clap enforces and does not give back, each stated once, beside the
// fields it relates (see `crate::args::relations`).
relations! {
    ImpactArgs { exit_code => needs within }
    // `GateArgs::decide` relies on this row: `--within` is never given with no base.
    GateArgs { within => needs group gate_way }
    ChangeFlags { until => needs since, index => needs since, after => needs before }
    SameArgs { references => needed_unless [artifacts] }
    // `ApproveArgs::decide` relies on these rows: a plain approve names a document, and
    // a run the rules choose (`--stale`, `--pending`) comes with a reason.
    ApproveArgs {
        references => needed_unless [stale, pending],
        stale => needs reason,
        pending => needs reason
    }
}

// What each command asks.
//
// The named values of the commands whose arguments say more than one kind of request,
// each made once by `Decide::decide` beside the fields and the relations it reads. A
// kind of request that a relation or a group above already refuses is not decided
// again: its arm names the relation (`held_by_parser`), and the test of the relations
// proves it.

/// The pending documents a `--pending` run takes: those named with what they stand on,
/// else every one.
fn scope_of(documents: Option<NonEmptyVec<Reference>>) -> PendingScope {
    documents.map_or(PendingScope::All, PendingScope::UpstreamOf)
}

impl Decide for ApproveArgs {
    type Ask = ApproveAsk;

    fn decide(self) -> Result<ApproveAsk, clap::Error> {
        let Self {
            references,
            stale,
            pending,
            again,
            reason,
            by,
            until,
        } = self;
        let until = until.as_ref().map(TimeArg::at);
        let by = AttributionAsk::from(by);
        let documents = NonEmptyVec::from_vec(references).ok();
        let choose = match (stale, pending, documents) {
            // The row `references => needed_unless [stale, pending]`.
            (false, false, None) => {
                return Err(held_by_parser(
                    "references => needed_unless [stale, pending]",
                ));
            }
            (false, false, Some(documents)) => {
                let approvals = documents
                    .into_vec()
                    .into_iter()
                    .map(|reference| JudgeRequest {
                        judgement: Judgement::Approve {
                            until,
                            reason: reason.clone(),
                            again,
                        },
                        reference,
                        by: by.clone(),
                    })
                    .collect();
                return Ok(ApproveAsk::Named(approvals));
            }
            // A real refusal: no relation of clap holds "takes no document unless
            // another argument is given".
            (true, false, Some(_)) => {
                return Err(clap::Error::raw(
                    ErrorKind::ArgumentConflict,
                    format!("--stale {STALE_ALONE}; name documents with --pending"),
                ));
            }
            (true, false, None) => Choose::Stale,
            (false, true, documents) => Choose::Pending(scope_of(documents)),
            (true, true, documents) => Choose::StaleAndPending(scope_of(documents)),
        };
        // The rows `stale => needs reason` and `pending => needs reason`.
        let Some(reason) = reason else {
            return Err(held_by_parser(
                "stale => needs reason, pending => needs reason",
            ));
        };
        Ok(ApproveAsk::Chosen(ApproveChosenRequest {
            choose,
            reason,
            by,
            until,
        }))
    }
}

/// The id of a record, as the answers and notices show it.
fn record_id(text: &str) -> Result<JudgementId, clap::Error> {
    text.parse::<EntityId>()
        .map(JudgementId::new)
        .map_err(|error| {
            clap::Error::raw(
                ErrorKind::ValueValidation,
                format!("`{text}` is not the id of a record: {error}"),
            )
        })
}

impl Decide for WithdrawArgs {
    type Ask = WithdrawAsk;

    fn decide(self) -> Result<WithdrawAsk, clap::Error> {
        let Self {
            records,
            surplus,
            reason,
            by,
        } = self;
        let by = AttributionAsk::from(by);
        match (surplus, NonEmptyVec::from_vec(records)) {
            (true, Err(_)) => Ok(WithdrawAsk::Surplus(WithdrawSurplusRequest { reason, by })),
            (false, Ok(records)) => {
                let mut ids = NonEmptySet::new(record_id(records.first())?, []);
                for record in records.iter().skip(1) {
                    ids.insert(record_id(record)?);
                }
                Ok(WithdrawAsk::Records(WithdrawRequest {
                    records: ids,
                    reason,
                    by,
                }))
            }
            // The group `withdrawn`: exactly one of the records and `--surplus`.
            (true, Ok(_)) | (false, Err(_)) => Err(held_by_parser("group withdrawn")),
        }
    }
}

impl Decide for NewArgs {
    type Ask = NewAsk;

    fn decide(self) -> Result<NewAsk, clap::Error> {
        let Self {
            book,
            title,
            key,
            entries,
            body,
            from,
        } = self;
        match (from, book) {
            (Some(path), None) => Ok(NewAsk::Lines { path }),
            (None, Some(book)) => new_request(&book, title, key, entries, body)
                .map(NewAsk::One)
                .map_err(|message| clap::Error::raw(ErrorKind::ValueValidation, message)),
            // The group `source`: exactly one of the book and `--from`.
            (Some(_), Some(_)) | (None, None) => Err(held_by_parser("group source")),
        }
    }
}

impl Decide for ChangeWay {
    type Ask = ChangeAsk;

    fn decide(self) -> Result<ChangeAsk, clap::Error> {
        // The group `way`: one of `--since` and `--before`.
        self.flags
            .0
            .ask()
            .ok_or_else(|| held_by_parser("group way"))
    }
}

impl Decide for GateArgs {
    type Ask = GateAsk;

    fn decide(self) -> Result<GateAsk, clap::Error> {
        let Self { flags, within } = self;
        match (flags.0.ask(), NonEmptyVec::from_vec(within)) {
            (None, Err(_)) => Ok(GateAsk::Tree),
            (Some(ends), Err(_)) => Ok(GateAsk::Change {
                ends,
                named: NamedFrom::Trailers,
            }),
            (Some(ends), Ok(within)) => Named::of_flag(&within)
                .map(|refs| GateAsk::Change {
                    ends,
                    named: NamedFrom::Flag(refs),
                })
                .map_err(|fault| clap::Error::raw(ErrorKind::ValueValidation, fault)),
            // The row `within => needs group gate_way`.
            (None, Ok(_)) => Err(held_by_parser("within => needs group gate_way")),
        }
    }
}

/// The request of a `new` command, or why the arguments are not one. Every value
/// stays a text here: which becomes a list, a number or a truth value is decided by
/// the book's declaration, in the use case.
pub fn new_request(
    book: &str,
    title: Option<String>,
    key: Option<String>,
    entries: Vec<String>,
    body: Option<String>,
) -> Result<NewDocRequest, String> {
    let book = BookName::new(book).map_err(|e| format!("book `{book}`: {e}"))?;
    // The title is an entry like any other: the book's declaration says whether it
    // is there and whether it must be.
    let mut pairs: Vec<(String, EntryInput)> = title
        .into_iter()
        .map(|title| (TITLE_ENTRY.to_owned(), EntryInput::Text(title)))
        .collect();
    // `name+=text` is one item of a list, exactly as written; `name=text` an entry.
    let mut items = Vec::new();
    for entry in entries {
        let (name, value) = split_name_value(&entry).ok_or_else(|| {
            format!(
                "`{entry}` is not `{}` or `{}`",
                name_value_shape("entry", "value"),
                item_shape("entry", "item")
            )
        })?;
        match name.strip_suffix(ITEM_MARK) {
            Some("") => {
                return Err(format!(
                    "`{entry}` names no entry before `{ITEM_MARK}{NAME_VALUE_MARK}`"
                ));
            }
            Some(name) => items.push((name.to_owned(), value.to_owned())),
            None => pairs.push((name.to_owned(), EntryInput::Text(value.to_owned()))),
        }
    }
    Ok(NewDocRequest {
        row: 1,
        book,
        key,
        name: None,
        entries: pairs,
        items,
        body: body.unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_book_link_is_split_at_its_one_dot_with_names_of_the_most_characters() {
        // A name is at most 64 characters of `a-z 0-9 - _`; neither holds a `.`.
        let book = "b".repeat(64);
        let link = "l_-9".repeat(16);
        let parsed: BookLink = format!("{book}.{link}").parse().unwrap();
        assert_eq!(parsed.book.as_str(), book);
        assert_eq!(parsed.link.as_str(), link);

        for refused in [
            format!("{}.{link}", "b".repeat(65)),
            format!("{book}.{}", "l".repeat(65)),
            "note".to_owned(),
            "note.see.more".to_owned(),
            ".see".to_owned(),
            "note.".to_owned(),
            "note.key".to_owned(),
            "No.see".to_owned(),
        ] {
            assert!(refused.parse::<BookLink>().is_err(), "{refused}");
        }
    }

    /// The command line read from `args`, after the program's name.
    fn parsed(args: &[&str]) -> Result<crate::args::Cli, clap::Error> {
        use clap::Parser;
        crate::args::Cli::try_parse_from([&["whyshelf"][..], args].concat())
    }

    #[test]
    fn gate_reads_with_no_base_or_one_and_within_needs_a_base() {
        for args in [
            &["gate"][..],
            &["gate", "--since", "HEAD~1"],
            &["gate", "--before", "old"],
            &["gate", "--since", "HEAD~1", "--within", "DEC-3", "REQ-4"],
            &["gate", "--before", "old", "--within", "DEC-3, REQ-4"],
        ] {
            parsed(args).unwrap_or_else(|error| panic!("{args:?}: {error}"));
        }
        assert!(parsed(&["gate", "--within", "DEC-3"]).is_err());
        assert!(parsed(&["gate", "--since", "a", "--before", "b"]).is_err());
    }

    #[test]
    fn the_commands_that_read_a_change_still_need_one_of_its_flags() {
        assert!(parsed(&["impact"]).is_err());
        assert!(parsed(&["contrast"]).is_err());
        parsed(&["impact", "--since", "HEAD~1"]).unwrap();
        parsed(&["contrast", "--before", "old"]).unwrap();
    }
}
