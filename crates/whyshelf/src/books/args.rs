//! The commands, as clap types, each with the answers it gives (`commands!`).

use std::path::PathBuf;
use std::str::FromStr;

use clap::builder::{PossibleValue, PossibleValuesParser, TypedValueParser};
use clap::error::ErrorKind;
use clap::{Args, Subcommand};
// `schemars::Schema` is written by its whole path, so that it is not read as the marker
// `Schema` that `commands!` makes for the command of that name.
use schemars::{JsonSchema, schema_for};
use serde::{Serialize, Serializer};
use whyshelf_core::app::shelf::{
    AmendRequest, ApproveChosenRequest, AttributionAsk, ChangeAsk, Choose, EntryInput, FilesAfter,
    GitAfter, JudgeRequest, Judgement, LIST_MARK, NewDocRequest, PendingScope, RUN_ORDER,
    SameMeaningAbout, SameMeaningRun, SameSubjects, WithdrawRequest,
};
use whyshelf_core::domain::actor::Actor;
use whyshelf_core::domain::hash::{ContentHash, SCHEME};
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
use whyshelf_infra::shelf::system::{
    ACTOR_VAR, NO_OFFSET, RAN_BY_VAR, TimeError, parse_time, time_forms,
};

use super::answers::{
    CommandAnswers, DeclaredAnswer, DeclaredAnswers, ERROR_KEY, FlagAnswer, FlagWithoutLong, Own,
    VerbAnswers, VerbOwn,
};
use super::new_lines::{NewLineIn, STDIN_PATH, TextSource};
use super::output::gate::GateOut;
use super::output::{
    AmendedOut, AmendmentsOut, ApprovedOut, BooksCheckOut, ChosenApprovedOut, ContrastOut,
    CoverOut, CreatedOut, DeclaredAllOut, DiffOut, DoctorOut, ErrorOut, FmtOut, GetOut, GuideOut,
    GuideTopic, ImpactOut, InitOut, JudgedAllOut, MapOut, MovedAllOut, MovedPrefixOut, MovesOut,
    NewManyOut, ReachOut, ReinterpretedAllOut, RekeyOut, RelatedOut, SchemasOut, StaleOut,
    StatsOut, StatusOut, TraceOut, UnitsOut, UnlinkedOut, VocabularyOut, WithdrawnOut,
};
use crate::args::decided::{Decide, Decided, held_by_parser};
use crate::args::relations::{WithRelations, relations};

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
/// one mark [`BookLink`] is split by, and [`book_link_shape`] and [`book_link_name`]
/// write.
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

/// A link of a book as written in `--link`: `<book>.<link>`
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
/// they are judged as for the other verbs, and a run of `--stale` or `--pending` takes
/// its documents in one order ([`UPSTREAM_FIRST`]): the one place that order is said.
fn approve_documents_help() -> String {
    format!(
        "{} Without --stale and --pending, they are judged in the order written, \
         {RUN_ORDER}; write an upstream before what stands on it. A run of --stale or \
         --pending takes its documents {UPSTREAM_FIRST}.",
        documents_each()
    )
}

/// The help of the documents `judge amend` takes, as `--help` shows it.
fn amend_documents_help() -> String {
    format!(
        "The approved documents the change is of, each {}. A reference that names no \
         document, or several, is a request error.",
        reference_forms()
    )
}

/// The help of `--amendment` of the verbs that may judge within an amendment, as
/// `--help` shows it: the one wording for each.
fn amendment_help() -> String {
    "Judge the document within this amendment (`judge amend`), which must reach it.".to_owned()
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

/// The help of a link of a book (`cover --link`), as `--help` shows it: `what` is what
/// the link is for.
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

/// What `judge same --from` is the earlier hash of, said once: the help of `--from` and
/// its refusal read it.
const FROM_ONE: &str = "one document or file";

/// The help of `judge same --from`, as `--help` shows it.
fn same_from_help() -> String {
    format!(
        "The earlier hash the edit was read from (`{SCHEME}...`), for {FROM_ONE}, when \
         approvals pinned several that do not mean the same."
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

/// The seal of `Answers`: a trait no module outside this one and its children can
/// name, so only the markers `commands!` makes here implement `Answers`.
mod seal {
    /// Implemented by the markers `commands!` makes, and by nothing else.
    pub trait Sealed {}
}

/// The types one command answers with: the answer it gives, and the answer a flag of
/// it asks for instead. Sealed: only the markers `commands!` makes beside each
/// variant implement it.
pub(crate) trait Answers: seal::Sealed {
    /// The answer the command gives.
    type Own: Serialize;
    /// The answer a flag of it asks for instead ([`NoFlag`] when no flag does).
    type Flag: Serialize;
}

/// The answer the verbs of a command declared `parent` give, under the key of their
/// command: the type `commands!` names after `parent`, on the enum of the verbs.
pub(crate) trait Parented {
    /// The answer.
    type Parent: Serialize;
}

/// The flag answer of a command that has none: no value can be made.
pub(crate) enum NoFlag {}

impl Serialize for NoFlag {
    fn serialize<S: Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
        match *self {}
    }
}

/// The JSON Schema of an answer, with no version: what a declaration holds.
fn schema_of<T: JsonSchema>() -> schemars::Schema {
    schema_for!(T)
}

/// A group of the commands: its heading, the function that adds its commands (clap's),
/// and their answers, made in the repetition that makes its enum's variants.
pub(crate) struct GroupRow {
    /// The heading the help shows the group under.
    pub(crate) heading: &'static str,
    /// The function that adds the commands of the group to a command (clap's, derived
    /// from the enum of the group).
    pub(crate) add: fn(clap::Command) -> clap::Command,
    /// The answers of the commands of the group, in the order the function adds them.
    pub(crate) answers: &'static [CommandAnswers],
}

/// Every answer the commands declare, under its key, with the paths of the commands
/// that give it, and the answer every command gives when it fails; and what a command
/// that reads input reads, under the key of the answer of the flag that asks for it.
///
/// The rows of a group are made in the repetition that makes the variants of its enum,
/// and clap adds a command for each variant in the order of the variants, so each row
/// is read with the command at its place among those its group adds: the path of a
/// command is the names clap gives, and none is written here.
/// `every_row_is_paired_with_the_command_of_its_variant` holds the pairing.
///
/// The key of the answer a flag asks for is the flag's long as the definition holds it;
/// a flag the definition holds with no long is the error, and no answer is listed.
pub(crate) fn declared() -> Result<DeclaredAnswers, FlagWithoutLong> {
    let mut declared = DeclaredAnswers {
        outputs: Vec::new(),
        inputs: Vec::new(),
    };
    for group in GROUPS {
        declare_group(group.add, group.answers, &mut declared)?;
    }
    declared.outputs.push(DeclaredAnswer {
        key: ERROR_KEY.to_owned(),
        schema: schema_of::<ErrorOut>(),
        given_by: Vec::new(),
    });
    Ok(declared)
}

/// The answers of the commands `add` adds (the commands of a group, each at the top
/// level), each read with the row of `answers` at its place, put in `into`.
fn declare_group(
    add: fn(clap::Command) -> clap::Command,
    answers: &[CommandAnswers],
    into: &mut DeclaredAnswers,
) -> Result<(), FlagWithoutLong> {
    for (command, answer) in add(clap::Command::new("")).get_subcommands().zip(answers) {
        let path = vec![command.get_name().to_owned()];
        match answer.own {
            Own::Keyed(schema) => into.outputs.push(DeclaredAnswer {
                key: path.join(" "),
                schema: schema(),
                given_by: vec![path.clone()],
            }),
            Own::Verbs {
                parent: schema,
                add,
                verbs,
            } => {
                let mut parent = DeclaredAnswer {
                    key: path.join(" "),
                    schema: schema(),
                    given_by: vec![path.clone()],
                };
                declare_verbs(&path, add, verbs, &mut parent, into)?;
                into.outputs.push(parent);
            }
            Own::Schemas => {}
        }
        if let Some(flag) = &answer.flag {
            declare_flag(&path, flag, into)?;
        }
    }
    Ok(())
}

/// The answers of the verbs `add` adds under the command at `path`, each read with the
/// row of `verbs` at its place, put in `into`; a verb that answers as its command does
/// is put among those that give `parent`, the answer of that command.
fn declare_verbs(
    path: &[String],
    add: fn(clap::Command) -> clap::Command,
    verbs: &[VerbAnswers],
    parent: &mut DeclaredAnswer,
    into: &mut DeclaredAnswers,
) -> Result<(), FlagWithoutLong> {
    for (verb, answer) in add(clap::Command::new("")).get_subcommands().zip(verbs) {
        let mut here = path.to_vec();
        here.push(verb.get_name().to_owned());
        match answer.own {
            VerbOwn::Keyed(schema) => into.outputs.push(DeclaredAnswer {
                key: here.join(" "),
                schema: schema(),
                given_by: vec![here.clone()],
            }),
            VerbOwn::Parent => parent.given_by.push(here.clone()),
        }
        if let Some(flag) = &answer.flag {
            declare_flag(&here, flag, into)?;
        }
    }
    Ok(())
}

/// The answer `flag` asks for of the command at `path`, under the key of each of its
/// flags, and what the command then reads, put in `into`.
fn declare_flag(
    path: &[String],
    flag: &FlagAnswer,
    into: &mut DeclaredAnswers,
) -> Result<(), FlagWithoutLong> {
    for &id in flag.ids {
        let key = flag_key(path, id)?;
        if let Some(input) = flag.input {
            into.inputs.push((key.clone(), input()));
        }
        into.outputs.push(DeclaredAnswer {
            key,
            schema: (flag.schema)(),
            given_by: vec![path.to_vec()],
        });
    }
    Ok(())
}

/// The key of the answer the flag `id` of the command at `path` asks for: the path,
/// then the flag's long as the definition holds it; the error when it holds none.
fn flag_key(path: &[String], id: &'static str) -> Result<String, FlagWithoutLong> {
    let words: Vec<&str> = path.iter().map(String::as_str).collect();
    let command = words.join(" ");
    match crate::args::found(&words, Some(id)) {
        Some(long) => Ok(format!("{command} {long}")),
        None => Err(FlagWithoutLong { command, id }),
    }
}

/// Declares the enum of a group of commands (or of the verbs of a command) and the
/// answers of each, from one list: each variant, with its attributes, its doc and its
/// fields as written, then `=>` and its answer, one of
///
/// - `own(T)`: it answers `T`, under its own path;
/// - `parent`: it answers as its command does, under its command's key (only in an
///   enum declared `, parent T`, whose verbs answer `T` so);
/// - `verbs(V)`: it has the verbs of the enum `V`, and answers as `V`'s `parent` (only
///   in an enum declared with no `parent`, and `V` one declared with one);
/// - `schemas`: it answers the schemas (`SchemasOut`, the type its marker declares),
///   under no key; only in an enum declared with no `parent`, and on one command alone
///   (`one_command_answers_the_schemas_and_gives_no_keyed_answer`), `schema`;
///
/// and, after `own(T)` or `parent`, `flag(a | b => U)`, the answer `U` the flags of
/// those ids ask for instead, each under its own key, with `, input I` when the command
/// then reads `I`. A variant with no answer, a flag after `verbs` or `schemas`, and a
/// form in an enum that does not take it do not build: the rows of an enum declared
/// `, parent T` are verbs' (`VerbOwn`), those of any other a group's commands' (`Own`).
///
/// From the one repetition of the variants it makes the clap enum (each variant as
/// written), a module `in` names with a marker for each variant, named as the variant
/// and the one implementor of [`Answers`] for it, the rows `ANSWERS` in the order of the
/// variants, and, for the tests, the idents of the variants (`VARIANTS`). It writes no
/// name of a command: clap names each from its variant.
macro_rules! commands {
    (@go $parent:tt
        $(#[$meta:meta])*
        pub enum $E:ident in $m:ident {
            $(
                $(#[$vm:meta])*
                $V:ident $( { $($fields:tt)* } )? $( ( $($tuple:tt)* ) )?
                    => $answer:ident $( ( $($arg:tt)* ) )?
                       $( flag ( $($f:ident)|+ => $U:ty $(, input $I:ty)? ) )? ,
            )+
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Subcommand)]
        pub enum $E {
            $(
                $(#[$vm])*
                $V $( { $($fields)* } )? $( ( $($tuple)* ) )?,
            )+
        }

        /// The markers of the commands of the enum: one for each variant, named as the
        /// variant, each with the types of its answers.
        // A marker is only named as a type, and a verb that answers as its command
        // does is printed through its command's marker, so its own may be named by
        // nothing.
        #[allow(dead_code)]
        pub(crate) mod $m {
            use super::*;
            $(
                /// The command of the variant of this name.
                pub(crate) struct $V;
                impl super::seal::Sealed for $V {}
                impl super::Answers for $V {
                    type Own = commands!(@own_ty $parent $answer $( ( $($arg)* ) )?);
                    type Flag = commands!(@flag_ty $( $U )?);
                }
            )+
        }

        impl $E {
            /// The answers of the commands of the enum, one for each variant, in the
            /// order of the variants.
            pub(crate) const ANSWERS: &'static [CommandAnswers<commands!(@kind $parent)>] = &[
                $(
                    CommandAnswers {
                        own: commands!(@own $parent $answer $( ( $($arg)* ) )?),
                        flag: commands!(@flag $answer [ $( [ $($f)+ ] $U $(, $I)? )? ]),
                    },
                )+
            ];

            /// The idents of the variants, in their order: for the test of the pairing
            /// of the rows with the commands only.
            #[cfg(test)]
            pub(crate) const VARIANTS: &'static [&'static str] = &[ $( stringify!($V), )+ ];
        }

        commands!(@parent $parent $E);
    };

    // The answer of a variant, as the type its marker declares.
    (@own_ty $parent:tt own ($T:ty)) => { $T };
    (@own_ty [$P:ty] parent) => { $P };
    (@own_ty $parent:tt verbs ($V:ty)) => { <$V as super::Parented>::Parent };
    (@own_ty [] schemas) => { super::SchemasOut };

    // The answer of the flags of a variant, as the type its marker declares.
    (@flag_ty) => { super::NoFlag };
    (@flag_ty $U:ty) => { $U };

    // What the rows of an enum hold as the answer of each variant: `Own` for the
    // commands of a group, `VerbOwn` for verbs, the only ones that may answer as their
    // command does.
    (@kind []) => { Own };
    (@kind [$P:ty]) => { VerbOwn };

    // The answer of a variant, as its row holds it: `parent` only among verbs, and
    // `verbs` and `schemas` only among the commands of a group.
    (@own [] own ($T:ty)) => { Own::Keyed(schema_of::<$T>) };
    (@own [$P:ty] own ($T:ty)) => { VerbOwn::Keyed(schema_of::<$T>) };
    (@own [$P:ty] parent) => { VerbOwn::Parent };
    (@own [] verbs ($V:ty)) => {
        Own::Verbs {
            parent: <$V>::PARENT,
            add: <$V as Subcommand>::augment_subcommands,
            verbs: <$V>::ANSWERS,
        }
    };
    (@own [] schemas) => { Own::Schemas };

    // The answer of the flags of a variant, as its row holds it: none, or, after
    // `own` or `parent` only, the flags'.
    (@flag $answer:ident []) => { None };
    (@flag own [ $($flag:tt)+ ]) => { Some(commands!(@flag_answer $($flag)+)) };
    (@flag parent [ $($flag:tt)+ ]) => { Some(commands!(@flag_answer $($flag)+)) };
    (@flag_answer [ $($f:ident)+ ] $U:ty, $I:ty) => {
        FlagAnswer {
            ids: &[ $( stringify!($f) ),+ ],
            schema: schema_of::<$U>,
            input: Some(schema_of::<$I>),
        }
    };
    (@flag_answer [ $($f:ident)+ ] $U:ty) => {
        FlagAnswer {
            ids: &[ $( stringify!($f) ),+ ],
            schema: schema_of::<$U>,
            input: None,
        }
    };

    // The answer the verbs declared `parent` give, on an enum declared with one.
    (@parent [] $E:ident) => {};
    (@parent [$P:ty] $E:ident) => {
        impl $E {
            /// The answer the verbs declared `parent` give, under their command's key.
            pub(crate) const PARENT: fn() -> schemars::Schema = schema_of::<$P>;
        }

        impl Parented for $E {
            type Parent = $P;
        }
    };

    (
        $(#[$meta:meta])*
        pub enum $E:ident in $m:ident $(, parent $P:ty)? { $($body:tt)* }
    ) => {
        commands! { @go [$($P)?] $(#[$meta])* pub enum $E in $m { $($body)* } }
    };
}

/// Declares the enum of the commands, one variant for each group of them, and
/// [`GROUPS`], the groups in the order the help shows them, from one list: each
/// variant with the enum of its group's commands and its heading. A group is added by
/// one line here, which makes the variant and its row of [`GROUPS`] together; the
/// enum of a group that is not written does not build, and neither does one written
/// without `commands!` (its row reads the answers that macro makes), nor a dispatch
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
        /// its heading, the function that adds its commands to a command (clap's,
        /// derived from the enum of the group), and their answers.
        pub(crate) const GROUPS: &[GroupRow] = &[
            $(
                GroupRow {
                    heading: $heading,
                    add: <$group as Subcommand>::augment_subcommands,
                    answers: <$group>::ANSWERS,
                },
            )+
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

// Each enum of commands below is written through `commands!`, its body indented as an
// item's: rustfmt leaves the inside of a macro's braces as written.
commands! {
/// The commands that start a project, write documents into it and check them.
pub enum StartCommand in start {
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
    } => own(InitOut),
    /// Create one new document, or every document of a file of JSON lines.
    ///
    /// Create one new document, valid for its book, at the file of its key (see
    /// `--key`; never in place of a file that is there), or with `--from` every
    /// document of a file of JSON lines, all or none.
    New(Decided<NewArgs>) => own(CreatedOut) flag(from => NewManyOut, input NewLineIn),
    /// Check the declaration, the documents and the ledger.
    ///
    /// Check the declaration, the documents and the ledger: whether Git leaves out the
    /// declaration or the ledger, the books whose directory is not there, the links that
    /// cannot be followed, what no covering link reaches, and the names with nothing
    /// there and those that cannot be told now, the last two told and not wrong (a name
    /// with nothing there is wrong where the declaration says `[check] absent = "error"`).
    Check => own(BooksCheckOut),
    /// What the declaration says: every book, every link and every vocabulary.
    ///
    /// What the declaration says: every book and every link, in the order the
    /// declaration writes them, with a drawing of them, and every vocabulary with its
    /// words (no count of use: that is `vocabulary`); it reads nothing
    /// else.
    Map => own(MapOut),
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
    } => schemas,
}
}

commands! {
/// The commands that read the documents and what was decided about them, and the
/// guide.
pub enum ReadCommand in read {
    /// The documents, what was decided about each and whether it holds.
    ///
    /// The documents, what was decided about each and whether it still holds; every
    /// document unless filtered. A document must pass every kind of filter given; what
    /// repeating a filter means is said by the help of each. The health is of the
    /// whole project, not of the documents listed.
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
        /// Only the documents that stand on an artifact (a Depends link to an artifact,
        /// or a pin of their approval) that lives, whole or in part, in a file the
        /// pattern takes. A file is its path; an area is written as `src/**` (a pattern
        /// is matched whole, so `src` alone takes only a file of that exact path). A
        /// pattern that is none is a request error. Repeat it for any of several; it
        /// is one more condition beside the others.
        #[arg(long = "place", value_name = "PATTERN")]
        places: Vec<String>,
    } => own(StatusOut),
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
    } => own(GetOut) flag(approved => ApprovedOut),
    /// What a document links to and what links to it, transitively.
    Trace {
        /// The document; its help, as `--help` shows it, is `document_help`.
        #[arg(help = document_help())]
        reference: Reference,
    } => own(TraceOut),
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
    } => own(ReachOut),
    /// The amendments declared, with what each reaches and how each was judged
    ///
    /// The amendments declared with `judge amend` that stand, in the order of the
    /// ledger, or only those named: each with the documents it names, the documents it
    /// reaches now (those named and every document whose `Depends` links reach one of
    /// them, transitively), each with its row, how it was judged within the amendment
    /// and, while it was not, the commands that can judge it; and whether every one
    /// was. It writes nothing.
    Amendments {
        /// Only the amendments of these records, by the id `judge amend` answers; every
        /// amendment that stands when none is named. An id that is no amendment that
        /// stands is a request error.
        #[arg(value_name = "RECORD_ID", value_parser = record_id_value)]
        records: Vec<JudgementId>,
    } => own(AmendmentsOut),
    /// What the covering links to artifacts expect, and how each stands.
    ///
    /// What the covering links to artifacts expect, and how each stands: for each
    /// link that declares a `cover`, the selection of names it takes, whether every
    /// name it takes is listed, and which names are reached by a document or are a
    /// gap. A gap, a listing that is not the whole and a selection that takes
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
    } => own(CoverOut),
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
    } => own(UnlinkedOut),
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
    } => own(StatsOut),
    /// The signs of what the shelf costs to keep.
    ///
    /// The signs of what the shelf costs to keep, each a fact of the ledger, the
    /// declaration, a listing or the links among the documents, with the commands to
    /// look further: a file named whole where another space lists names in it, a file
    /// no listing could be made of, a document or an artifact changed under approvals
    /// made again with no declaration naming it, an artifact several documents stand
    /// on, and a pinned name with nothing behind it now. Besides, from the links and
    /// the order of the approvals alone (no threshold, and no clock), where to look
    /// first: a base left behind (documents below it approved after it), the deepest
    /// chains, the documents with the most dependants, and the old tops of deep, wide
    /// parts of the shelf. A shelf where one valid document names another valid
    /// document always has some of them. Each kind is told in its own order: the
    /// costliest first for the signs of cost, and for those of the links, the first in
    /// the order of each, entries equal in it sharing a rank. Only the first of each
    /// kind are shown, with how many there are and how many are shown, a tie at the cut
    /// shown whole with no upper bound, and the command with `--all` when any is cut.
    /// It never says what an edit meant, and writes nothing.
    Doctor {
        /// Show every finding of every kind, not only the first of each.
        #[arg(long)]
        all: bool,
    } => own(DoctorOut),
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
    } => own(VocabularyOut),
    /// The approved documents a document or a draft is about, ranked.
    ///
    /// The approved documents a document or a draft is about, ranked by the tags, the
    /// words and the artifacts each shares with it, each with what it shares: of a
    /// document of any standing, or of a draft that is no document yet (its text, the
    /// words of its tags and the names of the artifacts it is about). A document is a
    /// candidate when an approval stands about it, at any freshness. The order only
    /// ranks: no number is given, and nothing is decided. Only the first are shown,
    /// with how many there are, and the command with `--all` when any is cut. It
    /// writes nothing.
    Related(Decided<RelatedArgs>) => own(RelatedOut),
    /// The guide: how the commands are used, in the order of the work.
    ///
    /// One topic of the guide, as text, with the commands it gives, each made from this
    /// command line and carrying the `--root` the run had. It reads nothing of the
    /// project and writes nothing.
    Guide {
        /// The topic; its help, as `--help` shows it, is `topic_help`.
        #[arg(value_enum, help = topic_help())]
        topic: Option<GuideTopic>,
    } => own(GuideOut),
}
}

commands! {
/// The commands for after a change: what it makes stale, and what can settle it.
pub enum AfterChangeCommand in after_change {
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
    Impact(Decided<WithRelations<ImpactArgs>>) => own(ImpactOut),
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
    } => own(ContrastOut),
    /// The gate on a change: every part of it, in one answer.
    ///
    /// The gate on a change, in one answer: `check`, `fmt --check` and `stale` on the
    /// work tree, and, with a base (`--since` or `--before`, the flags of `impact`),
    /// whether the ledger before is kept whole after and who committed what the change
    /// wrote may write it (`contrast`) and, when the change names the documents it is
    /// meant for, whether it stays inside them (`impact --within`). Each part answers
    /// as its own command does; an end that cannot be opened is answered as `contrast`
    /// answers it. It writes nothing.
    Gate(Decided<WithRelations<GateArgs>>) => own(GateOut),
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
    } => own(StaleOut),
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
    } => own(UnitsOut),
    /// Each item of an approval, as approved and as it is now.
    ///
    /// Each item of the approval that stands about a document, as it was approved and
    /// as it is now, with a line diff where both are text.
    Diff {
        /// The document; its help, as `--help` shows it, is `document_help`.
        #[arg(help = document_help())]
        reference: Reference,
    } => own(DiffOut),
    /// The pinned names with nothing behind them now, and where they may be.
    ///
    /// The names approvals pinned something at that have nothing behind them now
    /// (read through the moves declared), each with the documents that pin it and
    /// where its space's adapter suggests it moved (for files: the same content, then
    /// Git's renames since the approval); it declares nothing and writes nothing.
    Moves => own(MovesOut),
}
}

commands! {
/// The command that records judgements and declarations.
pub enum JudgeCommand in judge {
    /// Record a judgement or a declaration about a document.
    ///
    /// Record a judgement about a document.
    #[command(subcommand)]
    Judge(Verb) => verbs(Verb),
}
}

commands! {
/// The commands that put files back in the one form, or give a document a new key.
pub enum RepairCommand in repair {
    /// Write every document's file in the one form `new` writes.
    ///
    /// Write every document's file in the one form `new` writes, when that changes no
    /// reading of it; a file it cannot write so is left as it is, and listed with why.
    /// With `--drop` it also takes entries out of the files, and says which names it
    /// took out of which file: the help of `--drop` says which entries.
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
    } => own(FmtOut),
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
    } => own(RekeyOut),
}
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

/// How `impact` is asked: the impact of the change alone, or with the gate on the
/// documents named. Only the gate can be asked for an exit that says whether it
/// passes, so `--exit-code` is held by the variant that has the gate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImpactAsk {
    /// No document named: the impact of the change alone.
    Alone {
        /// The ends the flags name.
        ends: ChangeAsk,
    },
    /// The impact of the change, and the gate on the documents `references` name.
    Within {
        /// The ends the flags name.
        ends: ChangeAsk,
        /// The documents the change is meant for.
        references: NonEmptyVec<Reference>,
        /// Whether the exit says whether the gate passes (`--exit-code`).
        exit_code: bool,
    },
}

/// The arguments of `related`.
#[derive(Debug, Args)]
#[group(skip)]
// The group `query` is the parser's: exactly one of the document and `--draft`. A tag
// and an artifact are a draft's, so each conflicts with the document (a row `needs
// draft` cannot hold: clap drops a requirement of an argument that conflicts with one
// given, and the two members of the group conflict). `RelatedArgs::decide` relies on
// both.
#[command(group(clap::ArgGroup::new("query").required(true).args(["reference", "draft"])))]
pub struct RelatedArgs {
    /// The document; its help, as `--help` shows it, is `document_help`.
    #[arg(help = document_help())]
    reference: Option<Reference>,
    /// The file of a draft; its help, as `--help` shows it, is `draft_help`.
    #[arg(long, value_name = "PATH", help = draft_help())]
    draft: Option<String>,
    /// A word of a tag of the draft, read in every vocabulary that has it (a word no
    /// vocabulary has is a request error); may be repeated.
    #[arg(long = "tag", value_name = "WORD", conflicts_with = "reference")]
    tags: Vec<NonBlank>,
    /// An artifact the draft is about, by its name as a link writes it (in the space of
    /// files, its path under the root), taken in every space a document writes it in;
    /// may be repeated.
    #[arg(long = "artifact", value_name = "NAME", conflicts_with = "reference")]
    artifacts: Vec<ArtifactName>,
    /// Leave out the candidates that stand on no artifact living, whole or in part,
    /// in a file the pattern takes (a file is its path, an area is written as `src/**`, as
    /// for `status --place`); the order of the others is the order without it. Repeat
    /// it for any of several. A pattern that is none is a request error.
    #[arg(long = "place", value_name = "PATTERN")]
    places: Vec<String>,
    /// Show every candidate, and every word each shares, not only the first.
    #[arg(long)]
    all: bool,
}

/// How `related` is asked: a document, or a draft. The text of a draft is read by the
/// dispatch (`new_lines::read_text`), an async read the parse does not do, so the value
/// holds where it is read from, told apart once here ([`TextSource::typed`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelatedAsk {
    /// A document, of any standing.
    Doc {
        /// The reference.
        reference: Reference,
        /// The patterns of the places, as given (`--place`), in order; the dispatch
        /// reads each, as it reads a `--book`.
        places: Vec<String>,
        /// Whether every candidate and every word is shown (`--all`).
        all: bool,
    },
    /// A draft.
    Draft {
        /// Where its text is read from: the standard input or a file.
        source: TextSource,
        /// The words of its tags, as given.
        tags: Vec<NonBlank>,
        /// The names of the artifacts it is about, as given.
        artifacts: Vec<ArtifactName>,
        /// The patterns of the places, as given (`--place`), in order.
        places: Vec<String>,
        /// Whether every candidate and every word is shown (`--all`).
        all: bool,
    },
}

impl RelatedAsk {
    /// Whether every candidate and every word is shown (`--all`).
    pub fn all(&self) -> bool {
        match self {
            Self::Doc { all, .. } | Self::Draft { all, .. } => *all,
        }
    }

    /// The patterns of the places, as given (`--place`), in order; none when no place
    /// is asked.
    pub fn places(&self) -> &[String] {
        match self {
            Self::Doc { places, .. } | Self::Draft { places, .. } => places,
        }
    }
}

/// The help of `related --draft`, as `--help` shows it. The mark of the standard input
/// is [`STDIN_PATH`], said here and not written again.
fn draft_help() -> String {
    format!(
        "A draft that is no document yet: the text of this file, whole, a front matter in \
         it read as text too (`{STDIN_PATH}` is the standard input), its path from the \
         directory the command runs in."
    )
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
    // Required by the parser: `Documents::decide` relies on it.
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
    pub from: Option<ContentHash>,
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
    Named(NonEmptyVec<JudgeRequest>),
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
    /// written without it, and so is one within an amendment (--amendment) that the
    /// approval that stands is not made within: neither is a repeat.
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
    /// The amendment the documents are judged within; its help, as `--help` shows it,
    /// is `amendment_help`.
    #[arg(
        long,
        value_name = "RECORD_ID",
        value_parser = record_id_value,
        conflicts_with_all = ["stale", "pending"],
        help = amendment_help()
    )]
    amendment: Option<JudgementId>,
}

/// The arguments of `judge amend`.
#[derive(Debug, Args)]
#[group(skip)]
pub struct AmendArgs {
    /// The documents changed; their help, as `--help` shows it, is
    /// `amend_documents_help`.
    // Required by the parser: `AmendArgs::decide` relies on it.
    #[arg(
        required = true,
        num_args = 1..,
        value_name = "REFERENCE",
        help = amend_documents_help()
    )]
    references: Vec<Reference>,
    /// Why they change.
    #[arg(long)]
    reason: NonBlank,
    /// Who declares it, and who ran the command.
    #[command(flatten)]
    by: AttributionArgs,
}

/// What `--stale` without `--pending` does not take, said once: the help of `--stale`
/// and its refusal read it.
const STALE_ALONE: &str = "takes no document without --pending";

/// The help of `--stale`, as `--help` shows it: the order of the run is said once, in
/// the help of the documents ([`approve_documents_help`]).
fn stale_help() -> String {
    format!(
        "Approve again, in one run, every approval that is expired or stale and would hold \
         once approved; the rest are left out, each with a warning on stderr. It \
         {STALE_ALONE}."
    )
}

/// The help of `--pending`, as `--help` shows it: the order of the run is said once, in
/// the help of the documents ([`approve_documents_help`]).
fn pending_help() -> String {
    "Approve, in one run, every pending document (never approved, or every approval \
     withdrawn) that would hold once approved, or only the documents named, each pending, \
     and the pending documents they stand on through `depends` links; the rest are left \
     out, each with a warning on stderr (may be given with --stale, as one run)."
        .to_owned()
}

/// The arguments of `judge withdraw`.
#[derive(Debug, Args)]
#[group(skip)]
pub struct WithdrawArgs {
    /// The ids of the records, as answers and notices show them.
    // Required by the parser: `WithdrawArgs::decide` relies on it.
    #[arg(required = true, num_args = 1.., value_name = "RECORD_ID")]
    records: Vec<String>,
    /// Why.
    #[arg(long)]
    reason: NonBlank,
    /// Who withdraws them, and who ran the command.
    #[command(flatten)]
    by: AttributionArgs,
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

commands! {
/// The verbs of a judgement.
pub enum Verb in verb, parent JudgedAllOut {
    /// The document is sound as it is now.
    Approve(Decided<WithRelations<ApproveArgs>>)
        => parent flag(stale | pending => ChosenApprovedOut),
    /// The document is refused as it is now.
    Deny {
        /// The documents.
        #[command(flatten)]
        documents: Decided<Documents>,
        /// Why.
        #[arg(long)]
        reason: Option<NonBlank>,
        /// Who judges, and who ran the command.
        #[command(flatten)]
        by: AttributionArgs,
    } => parent,
    /// The document is to be replaced.
    Deprecate {
        /// The documents.
        #[command(flatten)]
        documents: Decided<Documents>,
        /// A document that replaces it (checked against its `replaces` links).
        #[arg(long)]
        successor: Option<Reference>,
        /// Why.
        #[arg(long)]
        reason: Option<NonBlank>,
        /// Who judges, and who ran the command.
        #[command(flatten)]
        by: AttributionArgs,
        /// The amendment the documents are judged within; its help, as `--help`
        /// shows it, is `amendment_help`.
        #[arg(
            long,
            value_name = "RECORD_ID",
            value_parser = record_id_value,
            help = amendment_help()
        )]
        amendment: Option<JudgementId>,
    } => parent,
    /// The document is no longer kept.
    Retire {
        /// The documents.
        #[command(flatten)]
        documents: Decided<Documents>,
        /// Why.
        #[arg(long)]
        reason: Option<NonBlank>,
        /// Who judges, and who ran the command.
        #[command(flatten)]
        by: AttributionArgs,
        /// The amendment the documents are judged within; its help, as `--help`
        /// shows it, is `amendment_help`.
        #[arg(
            long,
            value_name = "RECORD_ID",
            value_parser = record_id_value,
            help = amendment_help()
        )]
        amendment: Option<JudgementId>,
    } => parent,
    /// Withdraw the decision that stands about the document.
    Revoke {
        /// The documents.
        #[command(flatten)]
        documents: Decided<Documents>,
        /// Why.
        #[arg(long)]
        reason: NonBlank,
        /// Who judges, and who ran the command.
        #[command(flatten)]
        by: AttributionArgs,
    } => parent,
    /// Declare a change to approved documents as one unit, and list the documents it
    /// reaches.
    ///
    /// Declare that a change of the approved documents named is meant, as one unit
    /// with its reason, and list the documents it reaches: those named and every
    /// document whose `Depends` links reach one of them, transitively, each with its
    /// row and the commands that can judge it within the amendment. It writes one
    /// record and no approval, so no approval holds or fails by it. Each document it
    /// reaches is then judged on its own, by `judge approve`, `judge deprecate` or
    /// `judge retire` with `--amendment` and the id it answers; `amendments` shows how
    /// each was judged.
    Amend(Decided<AmendArgs>) => own(AmendedOut),
    /// Declare that an edit keeps the meaning of what it changed.
    ///
    /// Declare that an edit keeps the meaning: the approvals that pinned the hash
    /// before it stay fresh, with a notice.
    Same(Decided<WithRelations<SameArgs>>) => own(DeclaredAllOut),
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
    } => own(MovedAllOut) flag(prefix => MovedPrefixOut),
    /// Withdraw decisions or declarations by their record.
    Withdraw(Decided<WithdrawArgs>) => own(WithdrawnOut),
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
    } => own(ReinterpretedAllOut),
}
}

// The relations clap enforces and does not give back, each stated once, beside the
// fields it relates (see `crate::args::relations`).
relations! {
    // `ImpactArgs::decide` relies on this row: `--exit-code` is never given with no
    // document named.
    ImpactArgs { exit_code => needs within }
    // `GateArgs::decide` relies on this row: `--within` is never given with no base.
    GateArgs { within => needs group gate_way }
    ChangeFlags { until => needs since, index => needs since, after => needs before }
    // `SameArgs::decide` relies on this row: a declaration names a document or a file.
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
            amendment,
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
                let approvals = documents.map(|reference| JudgeRequest {
                    judgement: Judgement::Approve {
                        until,
                        reason: reason.clone(),
                        again,
                        amendment,
                    },
                    reference: reference.clone(),
                    by: by.clone(),
                });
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
        // `amendment` conflicts with `stale` and `pending`: a run the rules choose
        // judges nothing within an amendment.
        if amendment.is_some() {
            return Err(held_by_parser(
                "amendment conflicts_with_all [stale, pending]",
            ));
        }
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

impl Decide for Documents {
    type Ask = NonEmptyVec<Reference>;

    fn decide(self) -> Result<NonEmptyVec<Reference>, clap::Error> {
        // The references are required by the parser.
        NonEmptyVec::from_vec(self.references).map_err(|_| held_by_parser("required references"))
    }
}

impl Decide for SameArgs {
    type Ask = SameMeaningRun;

    fn decide(self) -> Result<SameMeaningRun, clap::Error> {
        let Self {
            references,
            artifacts,
            from,
            reason,
            by,
        } = self;
        let about: Vec<SameMeaningAbout> = references
            .into_iter()
            .map(SameMeaningAbout::Doc)
            .chain(artifacts.into_iter().map(SameMeaningAbout::Artifact))
            .collect();
        // The row `references => needed_unless [artifacts]`.
        let Ok(about) = NonEmptyVec::from_vec(about) else {
            return Err(held_by_parser("references => needed_unless [artifacts]"));
        };
        let subjects = match from {
            None => SameSubjects::Each(about),
            Some(from) if about.len() == 1 => SameSubjects::From {
                about: about.first().clone(),
                from,
            },
            // A real refusal: no relation of clap counts the documents and the files
            // together.
            Some(_) => {
                return Err(clap::Error::raw(
                    ErrorKind::ArgumentConflict,
                    format!("--from names the earlier hash of {FROM_ONE}"),
                ));
            }
        };
        Ok(SameMeaningRun {
            subjects,
            reason,
            by: AttributionAsk::from(by),
        })
    }
}

/// The id of a record, as the answers and notices show it.
fn record_id(text: &str) -> Result<JudgementId, clap::Error> {
    record_id_value(text).map_err(|message| clap::Error::raw(ErrorKind::ValueValidation, message))
}

/// The id of a record, as the answers and notices show it, read by clap as the value of
/// an argument (`--amendment`, the records of `amendments`): the one place the words of
/// its refusal are written.
fn record_id_value(text: &str) -> Result<JudgementId, String> {
    text.parse::<EntityId>()
        .map(JudgementId::new)
        .map_err(|error| format!("`{text}` is not the id of a record: {error}"))
}

impl Decide for AmendArgs {
    type Ask = AmendRequest;

    fn decide(self) -> Result<AmendRequest, clap::Error> {
        let Self {
            references,
            reason,
            by,
        } = self;
        // The references are required by the parser.
        let refs =
            NonEmptyVec::from_vec(references).map_err(|_| held_by_parser("required references"))?;
        Ok(AmendRequest {
            refs,
            reason,
            by: AttributionAsk::from(by),
        })
    }
}

impl Decide for WithdrawArgs {
    type Ask = WithdrawRequest;

    fn decide(self) -> Result<WithdrawRequest, clap::Error> {
        let Self {
            records,
            reason,
            by,
        } = self;
        // The records are required by the parser.
        let records =
            NonEmptyVec::from_vec(records).map_err(|_| held_by_parser("required records"))?;
        let mut ids = NonEmptySet::new(record_id(records.first())?, []);
        for record in records.iter().skip(1) {
            ids.insert(record_id(record)?);
        }
        Ok(WithdrawRequest {
            records: ids,
            reason,
            by: AttributionAsk::from(by),
        })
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

impl Decide for ImpactArgs {
    type Ask = ImpactAsk;

    fn decide(self) -> Result<ImpactAsk, clap::Error> {
        let Self {
            way: Decided(ends),
            within,
            exit_code,
        } = self;
        match (NonEmptyVec::from_vec(within), exit_code) {
            (Err(_), false) => Ok(ImpactAsk::Alone { ends }),
            (Ok(references), exit_code) => Ok(ImpactAsk::Within {
                ends,
                references,
                exit_code,
            }),
            // The row `exit_code => needs within`.
            (Err(_), true) => Err(held_by_parser("exit_code => needs within")),
        }
    }
}

impl Decide for RelatedArgs {
    type Ask = RelatedAsk;

    fn decide(self) -> Result<RelatedAsk, clap::Error> {
        let Self {
            reference,
            draft,
            tags,
            artifacts,
            places,
            all,
        } = self;
        match (reference, draft) {
            (Some(reference), None) if tags.is_empty() && artifacts.is_empty() => {
                Ok(RelatedAsk::Doc {
                    reference,
                    places,
                    all,
                })
            }
            // `tags` and `artifacts` each conflict with `reference`.
            (Some(_), None) => Err(held_by_parser(
                "tags conflicts_with reference, artifacts conflicts_with reference",
            )),
            (None, Some(path)) => Ok(RelatedAsk::Draft {
                source: TextSource::typed(&path),
                tags,
                artifacts,
                places,
                all,
            }),
            // The group `query`: exactly one of the document and `--draft`.
            (Some(_), Some(_)) | (None, None) => Err(held_by_parser("group query")),
        }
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
