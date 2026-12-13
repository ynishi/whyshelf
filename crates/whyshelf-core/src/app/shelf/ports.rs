//! What the use cases of the shelf need from the outside world.
//!
//! Each port is a trait declared here, by its consumer, and implemented by the
//! `whyshelf-infra` crate (and by an in-memory fake in the tests). They keep to
//! these rules: a method that does I/O returns
//! `impl Future<Output = Result<_, Self::Error>> + Send`, so this crate names no
//! runtime; a method that does none is a plain function, and returns a `Result` only
//! when it can fail ([`ArtifactSource::spaces`] and [`ArtifactSource::presets`]
//! answer from what the adapter is; [`BookSchemaSource::declarations_in`] parses a
//! text in memory; [`DeclarationWrite::file`] names a file it was made with), so a
//! caller is not made to wait on what does not wait; there is no `dyn`; every port
//! has a typed `type Error`, which reaches the caller as [`ShelfError::Port`] with
//! the cause kept; and what crosses the boundary is a value of the domain or of this
//! layer, never a file, a JSON text or a TOML table, with one exception: a text or
//! bytes in an adapter's own format that the core carries from one port to another
//! and never reads ([`DeclarationText`], the `read` of a [`FileRead`] and the `text` of
//! a [`Rendered`]).
//!
//! | port | gives the use cases |
//! |---|---|
//! | [`BookSchemaSource`] | the declaration of the project, as an adapter read it: the books, the presets and the defaults; and the declaration a text of its format holds, read by the same reader |
//! | [`DocSource`] | one [`RangeReading`] per book (the range it was asked, and the [`DocReading`] of every Markdown file under its directory, or that the directory is not there or is no directory), the bytes and the [`ContentAddress`] of a document's file now, each file with its bytes and the line of a comment in it ([`FileRead`]), the text of the one form documents are written in from entries ([`Rendered`]), and whether a file may be replaced ([`Replaceable`]) |
//! | [`LedgerRead`] | the records of the ledger, and the files of it that could not be read as one |
//! | [`LedgerAppend`] | one record added as a file of its own, never in place of another, with the file's path; and the directory the records are in |
//! | [`Clock`] | now, as a [`JudgedAt`] |
//! | [`IdSource`] | the identity of a new record, and of a new document |
//! | [`DocWrite`] | a new document's file, from its entries and body, never in place of a file that is there; and what is in the way of one at a path |
//! | [`DeclarationWrite`] | the file of the declaration, from a text in its format, never in place of a file that is there; and what is in the way of it |
//! | [`FileWrite`] | a new file of the project that is neither a document nor the declaration (one a template starts a project with, such as a table its documents name), from its bytes, never in place of a file that is there; and what is in the way of one at a path |
//! | [`FileSync`] | the files [`DocWrite`], [`DeclarationWrite`], [`FileWrite`], [`LedgerAppend`] and [`DocReplace`] wrote, put on disk together, once for a run, so that they survive a power loss; and the removal of a file ([`DocRemove`]), put on disk the same way |
//! | [`DocReplace`] | a document's file that is there, replaced whole by its text in the form, after a comparison with what was read (an edit saved just after it is overwritten); and, to undo that, the bytes it had put back as they were |
//! | [`DocRemove`] | a document's file that is there, removed after a comparison with what was read |
//! | [`ActorSource`] | who is acting |
//! | [`ArtifactSource`] | the spaces it offers and the spaces kept for later, and the presets of links to artifacts each adapter offers for its own; for each name a document links to in one: there (hashes, an address?), absent, cannot tell (why), or not a name (why); for a move of a prefix, which names are under it and what each is under the new one, by the space's own grammar of names; whether a space reads a selection, and the names a selection takes there now (all, some, or that the space cannot list); whether a space reads the words of the macros the project vouches for in it; the bytes of an artifact now; and where each artifact asked lives in the files of the project (a [`Placement`]) |
//! | [`ContentStore`] | content read back by its [`ContentAddress`], by the adapter of the document or the space it is of, or "not readable" |
//! | [`RevisionSource`] | the point of the project's history now, if there is one |
//! | [`MoveSource`] | for the names of a space with nothing behind them now, the names each may have moved to, each with how it was found, or that the space cannot suggest |
//! | [`EarlierSource`] | the earlier versions of its interpretation each space keeps, and, for names of a space under one of them, what that version reads of them now, or that it is not kept |
//! | [`SharingSource`] | for each part of the project a clone must have, what was asked of the version control and whether it leaves each out, and why; or that nothing was asked (no repository, no version control) |
//! | [`ChangeDeclarations`] | the declarations the commits of a change make: the values of a trailer, commit by commit, read for the gate on a change; or that the run reads no history |
//! | [`CommitsRead`] | what is at the path of the map of who commits under which name at a side (nothing, a link, no file, or a file with what it reads as and its content's identity), and whether the directory of the ledger is a link |
//! | [`ChangeWriters`] | for each path asked, who wrote what the side after holds there between the two sides, and every commit that touched it; or why who wrote what cannot be told |
//!
//! A method that reads the state of the project takes the [`Side`] of a change it
//! reads ([`BookSchemaSource::declarations`], the readings of [`DocSource`],
//! [`LedgerRead::read`], and [`ArtifactSource::resolve`], [`current`](ArtifactSource::current),
//! [`list`](ArtifactSource::list) and [`places`](ArtifactSource::places)); one that
//! reads by an address, searches, writes,
//! or reads nothing does not. [`ShelfRead::way`] names how the run reads.
//!
//! The ports are bundled in two traits, so that a use case that only reads is generic
//! over a type that has nothing to write with, and three more beside them: one for the
//! port only `check` and `init` ask, one for the port only the gate on a change asks,
//! and one for the two ports of who commits under which name, which `contrast` and
//! `check` ask:
//!
//! ```text
//!   ShelfRead   BookSchemaSource  DocSource  LedgerRead  Clock  ArtifactSource  ContentStore
//!        ^      MoveSource  EarlierSource
//!        |      what `status`, `get`, `trace`, `stale`, `get --approved`,
//!        |      `diff`, `moves` and `fmt --check` are generic over
//!        +---- ShelfSharing  + SharingSource
//!        |                    what `check` is generic over (and `init`, with ShelfWrite)
//!        +---- ShelfChange   + ChangeDeclarations
//!        |                    what `gate_change` reads the change with
//!        +---- ShelfCommits  + CommitsRead  ChangeWriters
//!        |                    what `contrast` is generic over (and `check`, with ShelfSharing)
//!   ShelfWrite  + LedgerAppend  IdSource  ActorSource  RevisionSource  DocWrite  DocReplace
//!               DocRemove  DeclarationWrite  FileWrite  FileSync
//!               what `judge`, `new_doc`, `init`, `fmt` and `rekey` are generic over
//! ```

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;
use std::future::Future;

use thiserror::Error;

use crate::domain::actor::Actor;
use crate::domain::id::DocId;
use crate::domain::location::RelPath;
use crate::domain::nonempty::NonEmptyVec;
use crate::domain::shelf::artifact::{
    ArtifactAsks, ArtifactKey, ArtifactReadings, ContentAddress, EarlierAsks, EarlierReadings,
    InterpretationVersion, KeptInterpretations, KnownSpaces, NameListing, PrefixAnswers,
    PrefixAsks, PrefixMove, Revision, Selection, SelectionCheck, Space, VouchCheck, Vouched,
    VouchedSpaces,
};
#[cfg(doc)]
use crate::domain::shelf::build::Shelf;
use crate::domain::shelf::build::{DocReading, FormEntries, NamedRange, RangeReading};
use crate::domain::shelf::change_gate::Declarations;
use crate::domain::shelf::commits::{
    CommitRule, CommitsDecl, CommitsFile, CommitsUnread, CommitsUnusable, NotAFile,
};
use crate::domain::shelf::committed::{ChangeCommits, RecordFiles, UnreadAt, WriterAsks};
use crate::domain::shelf::kept::UnreadFile;
#[cfg(doc)]
use crate::domain::shelf::ledger::GoneNames;
use crate::domain::shelf::ledger::{
    AdmittedRecord, GoneName, JudgedAt, JudgementId, Record, RecordForm, RecordProblem,
    SpaceSuggestions,
};
use crate::domain::shelf::placement::Placement;
#[cfg(doc)]
use crate::domain::shelf::schema::BookRange;
use crate::domain::shelf::schema::{BuiltinPresets, ShelfDecl};
#[cfg(doc)]
use crate::domain::shelf::sharing::Asked;
use crate::domain::shelf::sharing::{SharedPart, SharingReading};
use crate::domain::shelf::store::{Noticed, StoreAnswer};
use crate::domain::shelf::stored::{StoredAt, StoredContent};

use super::error::ShelfError;
use super::state::{ReadWay, Side};

/// Which port failed, for [`ShelfError::Port`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ShelfPort {
    /// [`BookSchemaSource`].
    Schema,
    /// [`DocSource`].
    Docs,
    /// [`LedgerRead`].
    LedgerRead,
    /// [`LedgerAppend`].
    LedgerAppend,
    /// [`Clock`].
    Clock,
    /// [`IdSource`].
    Ids,
    /// [`ActorSource`].
    Actor,
    /// [`ArtifactSource`].
    Artifacts,
    /// [`ContentStore`].
    Store,
    /// [`RevisionSource`].
    Revision,
    /// [`DocWrite`].
    DocWrite,
    /// [`DocReplace`].
    DocReplace,
    /// [`DocRemove`].
    DocRemove,
    /// [`MoveSource`].
    Moves,
    /// [`DeclarationWrite`].
    DeclarationWrite,
    /// [`FileWrite`].
    FileWrite,
    /// [`FileSync`].
    FileSync,
    /// [`SharingSource`].
    Sharing,
    /// [`EarlierSource`].
    Earlier,
    /// [`ChangeDeclarations`].
    Declarations,
    /// [`CommitsRead`].
    Commits,
    /// [`ChangeWriters`].
    ChangeWriters,
}

impl fmt::Display for ShelfPort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Schema => "book schema",
            Self::Docs => "document",
            Self::LedgerRead => "ledger read",
            Self::LedgerAppend => "ledger append",
            Self::Clock => "clock",
            Self::Ids => "id",
            Self::Actor => "actor",
            Self::Artifacts => "artifact",
            Self::Store => "content store",
            Self::Revision => "revision",
            Self::DocWrite => "document write",
            Self::DocReplace => "document replace",
            Self::DocRemove => "document remove",
            Self::Moves => "move suggestions",
            Self::DeclarationWrite => "declaration write",
            Self::FileWrite => "file write",
            Self::FileSync => "file sync",
            Self::Sharing => "version control",
            Self::Earlier => "earlier interpretation",
            Self::Declarations => "change declarations",
            Self::Commits => "map of committers",
            Self::ChangeWriters => "commit writers",
        })
    }
}

/// The declarations of the books of a project.
///
/// Its error is for something at the place the declaration is read from that cannot be
/// read, never told as none, and for a text that is not of the adapter's format. What
/// it answers instead is in the doc of each method.
pub trait BookSchemaSource: Send + Sync {
    /// The adapter's error.
    type Error: Error + Send + Sync + 'static;

    /// Every book, preset and default as the project declares them at `side`: text
    /// and lists, nothing checked (that is
    /// [`Schema::declared`](crate::domain::shelf::schema::Schema::declared)'s work);
    /// none when nothing is where the declaration is read at `side`, told apart from a
    /// declaration that cannot be read. No declaration is not an empty
    /// one: a command of one side stops on it, as it is far more likely a wrong place
    /// than a shelf with no book, and an answer about two sides tells it as the
    /// answer of that side (a revision before the books were declared).
    fn declarations(
        &self,
        side: Side,
    ) -> impl Future<Output = Result<Option<ShelfDecl>, Self::Error>> + Send;

    /// The declaration `text` holds, read by the reader
    /// [`declarations`](Self::declarations) reads the project's file with, and
    /// nothing checked: what `init` holds a declaration against before it writes
    /// it.
    fn declarations_in(&self, text: &DeclarationText) -> Result<ShelfDecl, Self::Error>;
}

/// The text of a declaration of books, in the format of the adapter that reads and
/// writes the project's declaration.
///
/// The use cases carry it and never read it: what it declares is
/// [`BookSchemaSource::declarations_in`]'s answer, and it is written as it is, by
/// [`DeclarationWrite::create`], so that what is written in it beside the
/// declaration (comments) stays for a person to read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclarationText(String);

impl DeclarationText {
    /// A text, as written.
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// The text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The documents of a project, read.
///
/// Its error is for what stops the reading itself: a side or a disk that cannot be
/// read, and a file that cannot be read. [`read_docs`](Self::read_docs) and
/// [`forms`](Self::forms) fail too when the directory of a range, a directory walked
/// below it, or a file the range takes cannot be told, and when a file the range takes
/// has a name that is no path of the project; a file whose front matter cannot be read
/// is not an error. [`current`](Self::current) and [`addresses`](Self::addresses) fail
/// too when the file cannot be told, and `addresses` when the store cannot be asked or
/// gives an answer that cannot be read. [`replaceable`](Self::replaceable) fails too
/// when no file is there. What each method answers in place of failing is in its own
/// doc.
pub trait DocSource: Send + Sync {
    /// The adapter's error.
    type Error: Error + Send + Sync + 'static;

    /// One [`RangeReading`] for each of these ranges, in their order, each giving back
    /// the range it was asked ([`RangeReading::of`]) and what was found at its
    /// directory ([`DirFound`](crate::domain::shelf::build::DirFound)): the readings of
    /// every Markdown file the range takes ([`BookRange::takes`]: under the directory,
    /// matching its `include` and none of its `exclude`; a file the range does not take
    /// is not read at all), or that the directory is not there, or that what is there
    /// is no directory. A directory that is there and holds no file is listed with no
    /// reading, which is not a directory that is not there.
    ///
    /// A file whose front matter cannot be read is a
    /// [`DocReading::Unparsed`] (or, when it is a mapping that holds values of kinds
    /// a front matter does not hold, a [`DocReading::Unheld`]): the shelf makes it an
    /// invalid document that says why (or leaves it out, when its book skips a file
    /// with no front matter). Every file is read at `side`.
    fn read_docs(
        &self,
        side: Side,
        ranges: &[NamedRange],
    ) -> impl Future<Output = Result<Vec<RangeReading>, Self::Error>> + Send;

    /// The bytes of the file of a document (relative to the project root) as they
    /// are at `side`, or none when no file is there: what `diff` sets beside the
    /// content that was approved.
    fn current(
        &self,
        side: Side,
        file: &RelPath,
    ) -> impl Future<Output = Result<Option<Vec<u8>>, Self::Error>> + Send;

    /// Where the content of each of these files of documents, as it is at `side`, can
    /// be read back later ([`ContentStore::read_back`] of [`ContentOf::Doc`]), for those
    /// it can say: [`StoreAnswer::Found`]. Outside version control it cannot, nor at a
    /// side the state makes no address of ([`StoreAnswer::NotKept`]); an address held
    /// back is [`StoreAnswer::Withheld`], and a store that is there and cannot be read
    /// is [`StoreAnswer::Refused`], with its words.
    fn addresses(
        &self,
        side: Side,
        files: &BTreeSet<RelPath>,
    ) -> impl Future<Output = Result<StoreAnswer<BTreeMap<RelPath, ContentAddress>>, Self::Error>> + Send;

    /// For every Markdown file the ranges take, as
    /// [`read_docs`](Self::read_docs) finds them at `side`: its reading, its bytes, and
    /// the line of the first comment in its front matter. Reading creates nothing, and
    /// no judgement of the form is made: which entries the form holds is the use
    /// case's ([`Shelf::form_entries`]), and whether to write is `fmt`'s.
    fn forms(
        &self,
        side: Side,
        ranges: &[NamedRange],
    ) -> impl Future<Output = Result<Vec<FileRead>, Self::Error>> + Send;

    /// The text of a document in the one form its adapter writes (the form
    /// [`DocWrite::create`] writes, byte for byte: a use case that creates a file takes
    /// this text before it does, so that it can tell the file it made from another when
    /// it removes it again, [`DocRemove::remove_read`]) from these entries and this body,
    /// and what that text reads as when it is read as the file `origin`. Nothing is read
    /// or written: the form is of the adapter's format only, and the entries are given
    /// as they are.
    fn render(&self, origin: &RelPath, entries: &FormEntries, body: &str) -> Rendered;

    /// Whether the file at `file` (relative to the project root) may be replaced by a
    /// file written in its place: [`Replaceable::Yes`], or why it may not. Asked only
    /// of a file that is not in the form and holds no comment, before `fmt` holds its
    /// text against the entries of the form.
    fn replaceable(
        &self,
        file: &RelPath,
    ) -> impl Future<Output = Result<Replaceable, Self::Error>> + Send;
}

/// A document's file as an adapter read it for `fmt` ([`DocSource::forms`]).
///
/// The bytes are the adapter's text, carried by the use case and never read by it:
/// [`DocReplace::replace_read`] is given them back, so that it replaces only the file
/// as it was read, and with the text that was checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRead {
    /// The file's reading now, as [`DocSource::read_docs`] gives it.
    pub reading: DocReading,
    /// The file's bytes now.
    pub read: Vec<u8>,
    /// The line of the file (counted from 1) the first comment of its front matter is
    /// on, when it holds one: a place the form has none for. None for a file whose
    /// front matter cannot be read.
    pub comment: Option<u32>,
}

/// The text of a document in the form, and what it reads as ([`DocSource::render`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rendered {
    /// The text in the form.
    pub text: Vec<u8>,
    /// The reading of that text, read as the adapter reads a file: what `fmt` holds
    /// against the entries the text was made from.
    pub reads_as: DocReading,
}

/// Whether a file may be replaced by one written in its place
/// ([`DocSource::replaceable`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Replaceable {
    /// It may.
    Yes,
    /// The user cannot write it.
    ReadOnly,
    /// It has more than one link (a hard link), which a file written in its place
    /// would not keep.
    Linked,
}

/// Why a file of the ledger is not a record.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum UnreadableWhy {
    /// The bytes are not UTF-8 text.
    #[error("the file is not UTF-8 text")]
    NotText,
    /// The text is not JSON.
    #[error("the file is not a record in JSON: {detail}")]
    NotJson {
        /// What the parser said (its own wording, for a person to read).
        detail: String,
    },
    /// The JSON holds a number that is not a whole number of 64 bits, which the
    /// canonical form has no place for.
    #[error("the file holds the number {number}, which is not a whole number of 64 bits")]
    NotWhole {
        /// The number as written.
        number: String,
    },
    /// The form is well made and is a record of a form newer than this whyshelf
    /// ([`RecordForm::Newer`]): a newer whyshelf wrote it. Nothing is written while one
    /// is in the ledger (`Loaded::take` of the load refuses it).
    #[error("the file is a record of a newer form than this whyshelf reads")]
    NewerForm(#[source] RecordProblem),
    /// The form is well made and is not a record ([`RecordForm::Broken`]).
    #[error("the file is not a record")]
    NotARecord(#[source] RecordProblem),
}

impl From<RecordForm> for UnreadableWhy {
    /// What [`Record::from_canon`] told, carried as it is.
    fn from(form: RecordForm) -> Self {
        match form {
            RecordForm::Newer(problem) => Self::NewerForm(problem),
            RecordForm::Broken(problem) => Self::NotARecord(problem),
        }
    }
}

/// A file of the ledger that could not be read as a record.
///
/// Reading it must not be silent: a decision that cannot be read is a decision the
/// answers do not know about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnreadableRecord {
    /// The file, relative to the project root.
    pub file: RelPath,
    /// Why.
    pub why: UnreadableWhy,
    /// The identity of its content at the side it was read at, or that it was read
    /// through a link: what tells a file of the ledger that cannot be read from one at
    /// the same path at another side ([`StoredAt::same`]).
    pub stored: StoredAt,
}

impl UnreadableRecord {
    /// The file as the rule of who committed it reads it: what it may hold, and its
    /// content's identity.
    pub fn unread_at(&self) -> UnreadAt {
        UnreadAt {
            file: self.unread_file(),
            stored: self.stored.clone(),
        }
    }

    /// The file as the domain's question of a ledger kept whole reads it
    /// ([`kept`](crate::domain::shelf::kept)): a record of a newer form is a record
    /// there, unread; every other reason is a file that is no record.
    pub fn unread_file(&self) -> UnreadFile {
        match self.why {
            UnreadableWhy::NewerForm(_) => UnreadFile::NewerRecord(self.file.clone()),
            UnreadableWhy::NotText
            | UnreadableWhy::NotJson { .. }
            | UnreadableWhy::NotWhole { .. }
            | UnreadableWhy::NotARecord(_) => UnreadFile::NoRecord(self.file.clone()),
        }
    }
}

/// The ledger as the adapter read it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LedgerContents {
    /// The records.
    pub records: Vec<Record>,
    /// The files that are none.
    pub unreadable: Vec<UnreadableRecord>,
    /// The files each record was read from, by its identity and hash; a record read
    /// from no path of the project is in none.
    pub files: RecordFiles,
}

/// Reading the ledger.
///
/// Its error is for what stops the reading: the directory or a file of it that cannot
/// be read or told, and a file that is no record and cannot be named by a path of the
/// project, which is never dropped. What it answers instead is in the doc of
/// [`read`](Self::read) and of [`LedgerContents`].
pub trait LedgerRead: Send + Sync {
    /// The adapter's error.
    type Error: Error + Send + Sync + 'static;

    /// Every record of the ledger at `side`. A ledger that is not there reads as
    /// empty, and reading it creates nothing.
    fn read(&self, side: Side) -> impl Future<Output = Result<LedgerContents, Self::Error>> + Send;
}

/// Adding to the ledger.
///
/// Its error is for a record that could not be added, whatever stopped it, a place
/// found taken too. What is left after an error is in the doc of
/// [`append`](Self::append).
pub trait LedgerAppend: Send + Sync {
    /// The adapter's error.
    type Error: Error + Send + Sync + 'static;

    /// The file `record` is written at (relative to the project root): what
    /// [`append`](Self::append) gives for it, told before it is called, so that a
    /// write that fails can name the file it was at.
    fn path_of(&self, record: &Record) -> RelPath;

    /// The directory the records are written in, relative to the project root: what a
    /// project commits for a clone to read the decisions this tree reads.
    fn dir(&self) -> RelPath;

    /// Add a record, as a file of its own, and give the file's path (relative to
    /// the project root, from the same root as the paths [`DocWrite`],
    /// [`DeclarationWrite`] and [`FileWrite`] write at).
    ///
    /// Create-only: a record is never put in the place of one that is already
    /// there. The file is written whole, and is not put on disk: that is
    /// [`FileSync::persist`], at the end of the run. A write that fails after the file
    /// was made removes that file (and no other), so a failure leaves no part of a
    /// record behind. Only a run of writes
    /// calls this, so that every file it made is put on disk, and only with a record
    /// the rules of who may decide admit ([`AdmittedRecord`]).
    fn append(
        &self,
        record: &AdmittedRecord,
    ) -> impl Future<Output = Result<RelPath, Self::Error>> + Send;
}

/// The time. The domain never reads a clock.
///
/// Its error is for a time it cannot tell.
pub trait Clock: Send + Sync {
    /// The adapter's error.
    type Error: Error + Send + Sync + 'static;

    /// Now, in unix milliseconds.
    fn now(&self) -> impl Future<Output = Result<JudgedAt, Self::Error>> + Send;
}

/// New identities of records and of documents. The domain never makes one.
///
/// Its error is for an identity it cannot make.
pub trait IdSource: Send + Sync {
    /// The adapter's error.
    type Error: Error + Send + Sync + 'static;

    /// The identity of a new record: a UUID v7.
    fn new_judgement_id(&self) -> impl Future<Output = Result<JudgementId, Self::Error>> + Send;

    /// The identity of a new document: a UUID v7, which the document keeps for good.
    fn new_doc_id(&self) -> impl Future<Output = Result<DocId, Self::Error>> + Send;
}

/// What [`DocWrite::create`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Creation {
    /// The file was written.
    Created,
    /// A file is already at the path; nothing was written.
    AlreadyThere,
}

/// Writing a new document's file.
///
/// Its error is for what stops the looking or the writing; something already at the
/// path does not. What is left after an error is in the doc of [`create`](Self::create).
pub trait DocWrite: Send + Sync {
    /// The adapter's error.
    type Error: Error + Send + Sync + 'static;

    /// What is in the way of a new file at `path` (relative to the project root)
    /// now, if anything, by its path: a parent inside the root that is there and is
    /// no directory (a file, a link to nothing, a link to what is no directory),
    /// else anything at the path itself (a file of any content, a directory, a
    /// link, even one that leads nowhere). A parent that is a link to a directory
    /// is none: [`create`](Self::create) makes the file through it. What `create`
    /// would find in its way, asked before it is called.
    fn in_the_way(
        &self,
        path: &RelPath,
    ) -> impl Future<Output = Result<Option<RelPath>, Self::Error>> + Send;

    /// What is in the way of a directory at `dir` (a book's, relative to the project
    /// root) now, if anything, by its path: `dir` itself or a parent inside the root
    /// that is there and is no directory, by the rule [`in_the_way`](Self::in_the_way)
    /// gives a parent. A directory there, or a link to one, is none: documents are
    /// read from it and made in it.
    fn dir_in_the_way(
        &self,
        dir: &RelPath,
    ) -> impl Future<Output = Result<Option<RelPath>, Self::Error>> + Send;

    /// Write the file at `path` (relative to the project root) with this front matter
    /// and body. The entries are values; their text (YAML) is the adapter's, and must
    /// read back through [`DocSource`] into the same entries. They are
    /// [`FormEntries`], so that what is written is what [`Shelf::form_entries`]
    /// decided, as `fmt` writes it.
    ///
    /// Create-only: a file already at the path is never replaced, and is
    /// [`Creation::AlreadyThere`]. Missing directories are made. Writing
    /// over a file is another port, [`DocReplace`], which `fmt` and `rekey` call. The
    /// file is written whole, and is not put on disk: that is [`FileSync::persist`], at
    /// the end of the run. A write that fails after the file was made removes that
    /// file (and no other), so a failure leaves no part of a document behind. Only a
    /// run of writes calls this, so that every file it made is put on disk. The bytes
    /// written are the text [`DocSource::render`] gives for the same entries and body.
    fn create(
        &self,
        path: &RelPath,
        entries: &FormEntries,
        body: &str,
    ) -> impl Future<Output = Result<Creation, Self::Error>> + Send;
}

/// Writing the file of a project's declaration, the file [`BookSchemaSource`] reads.
///
/// Its error starts where [`DocWrite`]'s does.
pub trait DeclarationWrite: Send + Sync {
    /// The adapter's error.
    type Error: Error + Send + Sync + 'static;

    /// The file, relative to the project root.
    fn file(&self) -> RelPath;

    /// What is in the way of the file now, if anything, by the rule of
    /// [`DocWrite::in_the_way`]: a parent that is no directory, or anything at the
    /// file itself.
    fn in_the_way(&self) -> impl Future<Output = Result<Option<RelPath>, Self::Error>> + Send;

    /// Write the file with `text`, as it is. Missing directories are made.
    ///
    /// Create-only, as [`DocWrite::create`]: something already at the file is never
    /// replaced, and is [`Creation::AlreadyThere`]. A write that fails
    /// after the file was made removes that file, as `DocWrite::create` does. The
    /// file is written whole, and is put on disk by [`FileSync::persist`] at the end
    /// of the run.
    fn create(
        &self,
        text: &DeclarationText,
    ) -> impl Future<Output = Result<Creation, Self::Error>> + Send;
}

/// Writing a new file of the project that is neither a document nor the
/// declaration: a file a template starts a project with beside its documents (a
/// table a document links to, say), written as it is.
///
/// Its error starts where [`DocWrite`]'s does.
pub trait FileWrite: Send + Sync {
    /// The adapter's error.
    type Error: Error + Send + Sync + 'static;

    /// What is in the way of a new file at `path` (relative to the project root)
    /// now, if anything, by the rule of [`DocWrite::in_the_way`]: a parent that is
    /// no directory, or anything at the path itself.
    fn in_the_way(
        &self,
        path: &RelPath,
    ) -> impl Future<Output = Result<Option<RelPath>, Self::Error>> + Send;

    /// Write the file at `path` (relative to the project root) with `bytes`, as they
    /// are. Missing directories are made.
    ///
    /// Create-only, as [`DocWrite::create`]: something already at the path is never
    /// replaced, and is [`Creation::AlreadyThere`]. A write that fails
    /// after the file was made removes that file, as `DocWrite::create` does. The
    /// file is written whole, and is put on disk by [`FileSync::persist`] at the end
    /// of the run.
    fn create(
        &self,
        path: &RelPath,
        bytes: &[u8],
    ) -> impl Future<Output = Result<Creation, Self::Error>> + Send;
}

/// Putting the files a run wrote on disk, together, so that they survive a power
/// loss: the one place where that is done, and how (which calls the platform has,
/// what is done for each file and directory, what a drive that cannot flush its
/// cache is left at) is the adapter's.
///
/// Its error is for files or removals that could not all be put on disk, whatever
/// stopped it. What is left on disk after an error is in the doc of each method.
pub trait FileSync: Send + Sync {
    /// The adapter's error.
    type Error: Error + Send + Sync + 'static;

    /// Put `files` on disk: each a path from the same project root as the paths
    /// [`DocWrite`], [`DeclarationWrite`] and [`FileWrite`] write at, of a file one
    /// of them made whole, a file [`DocReplace`] wrote over, or the file of a ledger
    /// record ([`LedgerAppend::append`] gives its path from the same root). When this
    /// is `Ok`, every one of them is on disk; when it
    /// is an error, some may be and some not, and none is removed (each is whole
    /// as it was written).
    fn persist(
        &self,
        files: &NonEmptyVec<RelPath>,
    ) -> impl Future<Output = Result<(), Self::Error>> + Send;

    /// Put the removal of `files` on disk: each a path from the same root as the paths
    /// of [`persist`](Self::persist), of a file [`DocRemove`] removed, so that it stays
    /// removed after a power loss (the directory it was in is put on disk; nothing is
    /// opened at the path, which is not there). When this is `Ok`, every removal is on
    /// disk; when it is an error, some may be and some not, and no file is made again.
    fn persist_gone(
        &self,
        files: &NonEmptyVec<RelPath>,
    ) -> impl Future<Output = Result<(), Self::Error>> + Send;
}

/// What [`DocReplace::replace_read`] and [`DocReplace::restore`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Replacement {
    /// The file was replaced.
    Replaced,
    /// The file is no longer what was read (changed, or gone); nothing was written.
    Changed,
}

/// Writing over a document's file that is there: the one write that replaces a
/// file, kept apart from [`DocWrite::create`], which never does (so `new` cannot
/// overwrite).
///
/// Its error is for what stops the comparison or the writing; a file that changed or
/// is gone does not. What each method answers in place of failing is in its own doc.
pub trait DocReplace: Send + Sync {
    /// The adapter's error.
    type Error: Error + Send + Sync + 'static;

    /// Replace the file at `path` (relative to the project root), which a reading
    /// just read as `read`, by `text`, the text [`DocSource::render`] gave for it in
    /// the form: what `fmt` and `rekey` write.
    ///
    /// The file is compared with `read` just before it is replaced: one that changed
    /// or is gone by then is [`Replacement::Changed`], and is left as it is. The
    /// comparison and the replacement are two steps, so an edit saved in the short
    /// time between them is overwritten, and a file removed in it is
    /// written again. The file is replaced whole: it holds `read` or `text`, never a
    /// part of either, so a run that fails part way leaves each file it wrote a
    /// sound file of its own.
    fn replace_read(
        &self,
        path: &RelPath,
        read: &[u8],
        text: &[u8],
    ) -> impl Future<Output = Result<Replacement, Self::Error>> + Send;

    /// Put the file at `path` back as it was: replace `written`, the text
    /// [`replace_read`](Self::replace_read) wrote there, by `before`, the bytes it
    /// replaced, whether they are in the form or not (the form is `replace_read`'s
    /// promise about `text`; this writes the bytes of a file as a person left them, so
    /// that the undo of a write leaves the file as it was).
    ///
    /// Compared and written as `replace_read` does it: a file that is not `written`
    /// now (changed, or gone) is [`Replacement::Changed`], left as it is, and the
    /// file is replaced whole. Only the undo of a run of writes calls this
    /// (`RunWrites::edit`, which `rekey` uses); the file is put on
    /// disk by [`FileSync::persist`] like any other.
    fn restore(
        &self,
        path: &RelPath,
        written: &[u8],
        before: &[u8],
    ) -> impl Future<Output = Result<Replacement, Self::Error>> + Send;
}

/// What [`DocRemove::remove_read`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Removal {
    /// The file was removed.
    Removed,
    /// The file is there and is no longer what was read; nothing was removed.
    Changed,
    /// There is no file at the path (it was removed by someone else); nothing was
    /// removed, and what a removal is for holds.
    Gone,
}

/// Removing a document's file that is there: the one write that removes a file, kept
/// apart from the others so that a run of writes that does not remove cannot.
///
/// Its error is for what stops the comparison or the removal; a file that changed or
/// is gone does not. What is left after an error is in the doc of
/// [`remove_read`](Self::remove_read).
pub trait DocRemove: Send + Sync {
    /// The adapter's error.
    type Error: Error + Send + Sync + 'static;

    /// Remove the file at `path` (relative to the project root), which holds `read`:
    /// the bytes a reading read, or the text [`DocSource::render`] gave for a file
    /// [`DocWrite::create`] made (the one this removes again).
    ///
    /// The file is compared with `read` just before it is removed: one that changed by
    /// then is [`Removal::Changed`], and one that is gone [`Removal::Gone`], and a file
    /// is left as it is. The
    /// comparison and the removal are two steps, so an edit saved in the short time
    /// between them is lost with the file. A removal is the file gone or the file
    /// there, never a part of one: when this is an error, the file is still there. The
    /// removal is not put on disk: that is [`FileSync::persist_gone`]. Only a run of
    /// writes calls this (`RunWrites::edit`, which `rekey` uses).
    fn remove_read(
        &self,
        path: &RelPath,
        read: &[u8],
    ) -> impl Future<Output = Result<Removal, Self::Error>> + Send;
}

/// Who is acting.
///
/// [`actor`](Self::actor) fails when no one can be named, when what names one cannot
/// be asked, and when the rule of a name refuses the name. [`ran_by`](Self::ran_by)
/// fails only when that rule refuses the name declared.
pub trait ActorSource: Send + Sync {
    /// The adapter's error.
    type Error: Error + Send + Sync + 'static;

    /// The name of the person (or tool) that judges, as it is declared.
    fn actor(&self) -> impl Future<Output = Result<Actor, Self::Error>> + Send;

    /// The name of who runs the command, as it is declared; none when no one is: the
    /// actor's name is not a stand-in for it.
    fn ran_by(&self) -> impl Future<Output = Result<Option<Actor>, Self::Error>> + Send;
}

/// The artifacts of a project, things outside the documents, by their names in the
/// spaces the adapters offer: what is there now.
///
/// The domain knows a space only by its name; what the names of a space are, and
/// what each comes to, is this port's answer. Every space goes through the same
/// methods, values and rules. The adapter reads the bytes and what a
/// [`ContentAddress`] is; what of the bytes a hash covers is the domain's
/// [`Comparison`], which the adapter applies to them and does not choose.
///
/// The methods that read ([`resolve`](Self::resolve), [`current`](Self::current),
/// [`list`](Self::list), [`places`](Self::places)) fail for what stops the whole ask (a
/// store that cannot be asked at all, one call of it past its bound of time), and then
/// nothing of that ask is answered. [`renamed`](Self::renamed) fails when an adapter
/// could not make its answer (a reason it could not write), which fails the whole ask
/// and is never told as a space that takes no prefix. What an adapter of one space
/// fails for is [`SpaceAdapter`](super::SpaceAdapter)'s to say. Each method's doc says
/// what it answers in place of failing.
///
/// [`Comparison`]: crate::domain::shelf::artifact::Comparison
pub trait ArtifactSource: Send + Sync {
    /// The adapter's error.
    type Error: Error + Send + Sync + 'static;

    /// The spaces it can resolve names in, and the spaces kept for later that it
    /// cannot ([`KnownSpaces`]): what
    /// [`Schema::validate`](crate::domain::shelf::schema::Schema::validate) holds the
    /// declaration's spaces against.
    fn spaces(&self) -> KnownSpaces;

    /// The presets of links to artifacts it offers, each by the adapter of a space
    /// for its own, as values: what
    /// [`expand`](crate::domain::shelf::schema::expand) takes as the built-in ones.
    /// The domain knows no preset of its own.
    fn presets(&self) -> BuiltinPresets;

    /// The version of the interpretation of each space it offers, each as the adapter
    /// of the space says its own ([`SpaceAdapter::interpretation`](super::SpaceAdapter::interpretation)):
    /// what a pin of an artifact of the space is compared against.
    fn interpretations(&self) -> BTreeMap<Space, InterpretationVersion>;

    /// For each name asked, in its space, one answer of the four of an
    /// [`ArtifactReading`](crate::domain::shelf::artifact::ArtifactReading): there
    /// (its hash under each comparison asked, made with
    /// [`ArtifactReading::of_bytes`](crate::domain::shelf::artifact::ArtifactReading::of_bytes)
    /// from the bytes read, and where its content can be read back, when the adapter
    /// can say), absent, cannot tell now (with why), or not a name of the space (with
    /// why). Every name asked about has an answer; a name of a space it does not
    /// offer cannot be told. A name whose thing is there and cannot be read, or is
    /// past a bound of what the adapter reads for it, cannot be told (or, where its
    /// adapter says so on its page, is there under presence only and cannot be told
    /// under any other comparison), and every other name is still answered. What a
    /// space's names are is each adapter's own rule, on its page. Every name is read
    /// at `side`, with the words the project vouches for in its space (`vouched`,
    /// [`Schema::vouched`](crate::domain::shelf::schema::Schema::vouched)).
    ///
    /// Beside the readings, what the reading tells of the store of content by address
    /// ([`Noticed`]): the notices of the spaces, merged in the order of the spaces by
    /// [`StoreNotice::merge`](crate::domain::shelf::store::StoreNotice::merge).
    fn resolve(
        &self,
        side: Side,
        asks: &ArtifactAsks,
        vouched: &VouchedSpaces,
    ) -> impl Future<Output = Result<Noticed<ArtifactReadings>, Self::Error>> + Send;

    /// What each space's adapter says of a move of a prefix (`of`): for each space in
    /// `asks`, whether `from` is a prefix of its names ([`SpacePrefixes`]) and, for
    /// each name asked, whether it is under `from` and what the same name is under
    /// `to` ([`Renamed`]); a space no adapter takes prefixes for is
    /// [`SpacePrefixes::NoPrefixes`](crate::domain::shelf::artifact::SpacePrefixes::NoPrefixes).
    ///
    /// The domain knows no boundary of a name: only the adapter of a space reads
    /// its own grammar (a path's parts, a Rust path's segments, a test's titles), so
    /// it decides where a prefix ends in a name, and it builds the new name, which is
    /// a name of its space. An adapter does it on the values it read the names and
    /// the prefixes into, never by looking for a text in a name. It does no I/O
    /// (it reads nothing of what is there; that is [`resolve`](Self::resolve)'s, asked
    /// once for the names it builds), so it is a plain function like
    /// [`presets`](Self::presets).
    ///
    /// [`SpacePrefixes`]: crate::domain::shelf::artifact::SpacePrefixes
    /// [`Renamed`]: crate::domain::shelf::artifact::Renamed
    fn renamed(&self, asks: &PrefixAsks, of: &PrefixMove) -> Result<PrefixAnswers, Self::Error>;

    /// The bytes of the artifact as they are at `side`, read with the words the project
    /// vouches for in its space, or none when nothing is there or they cannot be read:
    /// what `diff` sets beside the content that was approved.
    fn current(
        &self,
        side: Side,
        artifact: &ArtifactKey,
        vouched: &VouchedSpaces,
    ) -> impl Future<Output = Result<Option<Vec<u8>>, Self::Error>> + Send;

    /// Whether the adapter of `space` reads `selection` ([`SelectionCheck`]): yes, no
    /// (a text of it is none of the space's grammar, with why), or the space lists no
    /// names (with why; also a space no adapter names). It does no I/O, so it is a
    /// plain function like [`presets`](Self::presets).
    ///
    /// The domain keeps the texts of a [`Selection`] and never reads them: only the
    /// grammar of the space does.
    fn select(&self, space: &Space, selection: &Selection) -> Result<SelectionCheck, Self::Error>;

    /// Whether the adapter of `space` reads the words the project vouches for in it
    /// ([`VouchCheck`]): yes, no (a word is none of the space's grammar, with which and
    /// why), or the space reads no word (also a space no adapter names; none written
    /// is yes). It does no I/O, so it is a plain function like
    /// [`presets`](Self::presets).
    ///
    /// The domain keeps the words of a [`Vouched`] and never reads them: only the
    /// grammar of the space does.
    fn vouch(&self, space: &Space, vouched: &Vouched) -> Result<VouchCheck, Self::Error>;

    /// The names of `space` that `selection` takes and that are there now
    /// ([`NameListing`]): all of them, some of them (the listing was cut at a bound,
    /// with why: never counted as all of them), or that none can be listed (the space
    /// lists nothing, no adapter names it, or nothing here to list from, with why).
    /// Every name of a listing is one [`resolve`](Self::resolve) answers as there at the
    /// same `side`, asked with the same words `vouched`. A store that lists the files
    /// and is there and cannot be read is told beside the listing ([`Noticed`]).
    fn list(
        &self,
        side: Side,
        space: &Space,
        selection: &Selection,
        vouched: &VouchedSpaces,
    ) -> impl Future<Output = Result<Noticed<NameListing>, Self::Error>> + Send;

    /// For each artifact asked, where it lives in the files of the project at `side`,
    /// as the adapter of its space says ([`Placement`]): these files only, these files
    /// in part, or that it cannot say (with why; also a name of a space no adapter
    /// names, or one whose adapter places no name). Every artifact asked has an
    /// answer. Where a name lives is each adapter's own rule, on its page; it is never
    /// pinned.
    fn places(
        &self,
        side: Side,
        artifacts: &BTreeSet<ArtifactKey>,
    ) -> impl Future<Output = Result<BTreeMap<ArtifactKey, Placement>, Self::Error>> + Send;
}

/// Where the artifacts that are gone may have moved to, as each space's adapter can
/// see: what `moves` asks, and nothing else does.
///
/// A port of its own, beside [`ArtifactSource`] and not a method of it: that port
/// answers what is at a name now, in four ways, for every reading of the project,
/// and a space answers it whether or not it has any way to suggest; this one
/// searches (the content of what is there, the space's history since an approval, the
/// form of a name) and may say it has no way to. The domain decides which names are
/// asked about ([`PinnedNames`](crate::domain::shelf::ledger::PinnedNames)) and orders
/// what comes back ([`GoneNames::suggest`]); the adapter only looks. A candidate may
/// carry the moves of a prefix that lead to it
/// ([`MoveCandidate::under`](crate::domain::shelf::ledger::MoveCandidate::under)): the
/// adapter names them, and which moves are tried, and whether each stands, are not its
/// to say (they are `moves`', by the same steps `judge moved --prefix` takes).
///
/// Its error is for what stops the looking itself; what could not be looked at does
/// not.
pub trait MoveSource: Send + Sync {
    /// The adapter's error.
    type Error: Error + Send + Sync + 'static;

    /// For each of `gone`, names of `space` with nothing behind them now, the names
    /// it may have moved to, found by what each approval pinned of it (the hash
    /// under its comparison, the address, the revision the approval was made at),
    /// each with how it was found and whether something is there now; or that the
    /// space cannot suggest. What could not be looked at (a history the adapter
    /// cannot read) is a note of the name. A store of content by address that is there
    /// and cannot be read is told beside the suggestions ([`Noticed`]).
    fn suggest(
        &self,
        space: &Space,
        gone: &[GoneName],
    ) -> impl Future<Output = Result<Noticed<SpaceSuggestions>, Self::Error>> + Send;
}

/// The earlier versions of the interpretation each space keeps, and a reading under
/// one: what `judge reinterpret` asks, and nothing else.
///
/// A port of its own, as [`MoveSource`] is: a reading of the shelf compares a pin with
/// this build's interpretation alone ([`ArtifactSource`]), and only the one use case
/// that raises pins sets a pin's hash beside what the version it was made under makes
/// of the content now. Which names are read under which version is the domain's
/// ([`Ledger::earlier_asks`](crate::domain::shelf::ledger::Ledger::earlier_asks)); the
/// adapter only reads.
///
/// Its error starts where the error of the methods of [`ArtifactSource`] that read
/// starts.
pub trait EarlierSource: Send + Sync {
    /// The adapter's error.
    type Error: Error + Send + Sync + 'static;

    /// The versions each space keeps, as its adapter says, with no I/O.
    fn kept(&self) -> KeptInterpretations;

    /// The readings under the earlier versions asked, each with the words the project
    /// vouches for in its space; a (space, version) not kept is `NotKept` with no
    /// adapter asked.
    fn resolve_earlier(
        &self,
        side: Side,
        asks: &EarlierAsks,
        vouched: &VouchedSpaces,
    ) -> impl Future<Output = Result<Noticed<EarlierReadings>, Self::Error>> + Send;
}

/// Whose content an address is of: a document's file, or an artifact of a space. The
/// address is read back by the adapter that named it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ContentOf {
    /// A document's file: the adapter of the documents reads it back.
    Doc,
    /// An artifact of this space: the adapter of the space reads it back.
    Artifact(Space),
}

/// Content read back by its address, as it was when the address was taken, by the
/// adapter that took it.
///
/// Its error is for a store that cannot be asked at all.
pub trait ContentStore: Send + Sync {
    /// The adapter's error.
    type Error: Error + Send + Sync + 'static;

    /// The content at `address`, an address of `of` ([`StoreAnswer::Found`]), or why
    /// nothing is handed over: [`StoreAnswer::NotKept`] when it was never kept, is kept
    /// no longer, or the adapter of `of` cannot read back (a space with no such adapter
    /// is one); [`StoreAnswer::Withheld`] when the adapter holds it back (past the most
    /// it reads back); [`StoreAnswer::Refused`] when the store is there and cannot read
    /// it.
    fn read_back(
        &self,
        of: &ContentOf,
        address: &ContentAddress,
    ) -> impl Future<Output = Result<StoreAnswer<Vec<u8>>, Self::Error>> + Send;
}

/// The point of the project's history the work is at, as a hint for a record.
///
/// Its error is for a history that is there and cannot be read: never told as none.
pub trait RevisionSource: Send + Sync {
    /// The adapter's error.
    type Error: Error + Send + Sync + 'static;

    /// The revision now, or none when the project has no history the adapter can
    /// name (outside version control, or before it has any history).
    fn revision(&self) -> impl Future<Output = Result<Option<Revision>, Self::Error>> + Send;
}

/// Whether the version control leaves out a part a clone must have.
///
/// Its error is for what stops the asking itself: a version control that is there and
/// cannot be asked (never told as [`SharingReading::Unasked`]), a tree of the project
/// that cannot be looked at, and a name of a record that cannot be made in the
/// directory of the ledger.
pub trait SharingSource: Send + Sync {
    /// The adapter's error.
    type Error: Error + Send + Sync + 'static;

    /// For each part, what was asked of it ([`Asked`]) and whether it is left out and
    /// why, in the order asked: [`SharingReading::Unasked`] outside a repository or
    /// with no version control to ask.
    fn ignored(
        &self,
        parts: &[SharedPart],
    ) -> impl Future<Output = Result<SharingReading, Self::Error>> + Send;
}

/// The ports of a shelf, with the one that says what the version control leaves out:
/// what [`books_check`](super::ShelfApp::books_check) and
/// [`init`](super::ShelfApp::init) need beside the readers. A type that implements
/// [`ShelfRead`] alone serves every other reading.
pub trait ShelfSharing: ShelfRead {
    /// What the version control leaves out.
    type Sharing: SharingSource;

    /// The source of what the version control leaves out.
    fn sharing(&self) -> &Self::Sharing;
}

/// What the commits of a change declare: the values of a trailer, commit by commit.
///
/// Its error is for a history that is there and cannot be read (nothing that reads it
/// can be started, say).
pub trait ChangeDeclarations: Send + Sync {
    /// The adapter's error.
    type Error: Error + Send + Sync + 'static;

    /// The values of the trailer `key` in each commit of the change the run reads,
    /// as written; [`Declarations::NoHistory`] when the run reads no history (two
    /// directories, or the work tree alone). What the values name is
    /// [`Named::of_declarations`](crate::domain::shelf::change_gate::Named::of_declarations)'s
    /// answer.
    fn declarations(
        &self,
        key: &str,
    ) -> impl Future<Output = Result<Declarations, Self::Error>> + Send;
}

/// The ports of the side after a change, with the one that reads what its commits
/// declare: what [`gate_change`](super::ShelfApp::gate_change) reads the change with.
pub trait ShelfChange: ShelfRead {
    /// What the commits of the change declare.
    type Declarations: ChangeDeclarations;

    /// The source of the declarations.
    fn declarations(&self) -> &Self::Declarations;
}

/// Reading the map file at one side (`.whyshelf/commits.toml`), through the state, links
/// told.
///
/// Its error, in either method, is for what stops the reading: a side that cannot be
/// read, or the path it asks of that side (the map, the directory of the ledger) that
/// cannot be read.
pub trait CommitsRead: Send + Sync {
    /// The adapter's error.
    type Error: Error + Send + Sync + 'static;

    /// What is at the path of the map at `side`: nothing, a link on the way, something
    /// that is no file, or a file with what its content reads as and its content's
    /// identity.
    fn read(&self, side: Side) -> impl Future<Output = Result<CommitsReading, Self::Error>> + Send;

    /// Whether the directory of the ledger, or a directory above it, is a link at
    /// `side`.
    fn ledger_linked(&self, side: Side)
    -> impl Future<Output = Result<Linked, Self::Error>> + Send;
}

/// What is at the path of the map at one side, as the adapter read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommitsReading {
    /// Nothing is there.
    Absent,
    /// The path, or a directory above it, is a link.
    ThroughLink,
    /// Something that is no file is there.
    NotAFile(NotAFile),
    /// A file: what its content reads as, and its content's identity (always, whatever
    /// the content is).
    Read {
        /// The map as the adapter read it, or why it was not read as one.
        decl: Result<CommitsDecl, CommitsUnread>,
        /// The identity of its content at the side.
        stored: StoredContent,
    },
}

/// Whether a path, or a directory above it, is a link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Linked {
    /// No link is on its way.
    Direct,
    /// It, or a directory above it, is a link.
    ThroughLink,
}

/// The map file at one side as the domain reads it: the one mapping of a reading, which
/// holds no rule ([`CommitRule::from_decl`] tells a map sound).
pub(super) fn commits_file(reading: CommitsReading) -> CommitsFile {
    match reading {
        CommitsReading::Absent => CommitsFile::Absent,
        CommitsReading::ThroughLink => CommitsFile::ThroughLink,
        CommitsReading::NotAFile(not) => CommitsFile::NotAFile(not),
        CommitsReading::Read {
            decl: Ok(decl),
            stored,
        } => match CommitRule::from_decl(decl) {
            Ok(rule) => CommitsFile::Rule { rule, stored },
            Err(problems) => CommitsFile::Unusable {
                stored,
                why: CommitsUnusable::Problems(problems),
            },
        },
        CommitsReading::Read {
            decl: Err(unread),
            stored,
        } => CommitsFile::Unusable {
            stored,
            why: CommitsUnusable::NotRead(unread),
        },
    }
}

/// Who wrote what the side after holds at each path asked, between the two sides of the
/// change the run reads.
///
/// Its error is for what stops the reading of the change: a history that is there and
/// cannot be read (nothing that reads it can be started, say), or a side after that
/// cannot be read.
pub trait ChangeWriters: Send + Sync {
    /// The adapter's error.
    type Error: Error + Send + Sync + 'static;

    /// For each ask, who wrote what the side after holds there (answered only through
    /// [`WriterAsks::answered`]), or why who wrote what between the sides cannot be
    /// told at all.
    fn writers(
        &self,
        asks: &WriterAsks,
    ) -> impl Future<Output = Result<ChangeCommits, Self::Error>> + Send;
}

/// The ports of a shelf, with the two that read who commits under which name: what
/// [`contrast`](super::ShelfApp::contrast) and
/// [`books_check`](super::ShelfApp::books_check) need beside the readers.
pub trait ShelfCommits: ShelfRead {
    /// The map file.
    type Commits: CommitsRead;
    /// Who wrote what between the sides.
    type Writers: ChangeWriters;

    /// The reader of the map file.
    fn commits(&self) -> &Self::Commits;
    /// The source of who wrote what.
    fn writers(&self) -> &Self::Writers;
}

/// The ports that a use case that only reads is generic over.
///
/// One trait with accessors, so that an adapter's types are bundled once.
pub trait ShelfRead: Send + Sync {
    /// The declarations of the books.
    type Schemas: BookSchemaSource;
    /// The document files.
    type Docs: DocSource;
    /// The ledger, read.
    type Ledger: LedgerRead;
    /// The clock.
    type Clock: Clock;
    /// The artifacts, by space.
    type Artifacts: ArtifactSource;
    /// The content that was approved, read back.
    type Store: ContentStore;
    /// Where the artifacts that are gone may have moved to.
    type Moves: MoveSource;
    /// The earlier versions of the interpretation the spaces keep, read.
    type Earlier: EarlierSource;

    /// The source of the declarations.
    fn schemas(&self) -> &Self::Schemas;
    /// The source of the documents.
    fn docs(&self) -> &Self::Docs;
    /// The ledger, to read.
    fn ledger(&self) -> &Self::Ledger;
    /// The clock.
    fn clock(&self) -> &Self::Clock;
    /// The source of the artifacts.
    fn artifacts(&self) -> &Self::Artifacts;
    /// The store content is read back from.
    fn store(&self) -> &Self::Store;
    /// The source of suggested moves.
    fn moves(&self) -> &Self::Moves;
    /// The source of the readings under earlier versions of the interpretation.
    fn earlier(&self) -> &Self::Earlier;
    /// The way the run reads, as the composition root names it (for a run of the files
    /// of the project, `files: the project root`), which an answer may name. The core
    /// does not read it.
    fn way(&self) -> ReadWay;
}

/// The ports that `judge`, `new_doc`, `init`, `fmt` and `rekey` are generic over:
/// everything a read has, and the things only a write needs.
pub trait ShelfWrite: ShelfRead {
    /// The ledger, to append to.
    type Append: LedgerAppend;
    /// The identities of new records and documents.
    type Ids: IdSource;
    /// The acting person.
    type Actor: ActorSource;
    /// The revision an approval is made at.
    type Revisions: RevisionSource;
    /// The files of new documents.
    type DocWriter: DocWrite;
    /// The files of documents that are there, written over in the form.
    type DocReplacer: DocReplace;
    /// The files of documents that are there, removed.
    type DocRemover: DocRemove;
    /// The file of the declaration, written when a project is started.
    type DeclarationWriter: DeclarationWrite;
    /// The other files a project is started with.
    type FileWriter: FileWrite;
    /// The files a run wrote, put on disk.
    type FileSyncer: FileSync;

    /// The ledger, to write.
    fn append(&self) -> &Self::Append;
    /// The writer of new documents' files.
    fn doc_writer(&self) -> &Self::DocWriter;
    /// The writer over documents' files that are there.
    fn doc_replacer(&self) -> &Self::DocReplacer;
    /// The remover of documents' files that are there.
    fn doc_remover(&self) -> &Self::DocRemover;
    /// The writer of the declaration's file.
    fn declaration_writer(&self) -> &Self::DeclarationWriter;
    /// The writer of the other files a project is started with.
    fn file_writer(&self) -> &Self::FileWriter;
    /// The putting of the files a run wrote on disk.
    fn file_syncer(&self) -> &Self::FileSyncer;
    /// The source of identities.
    fn ids(&self) -> &Self::Ids;
    /// The acting person.
    fn actor_source(&self) -> &Self::Actor;
    /// The source of the revision.
    fn revisions(&self) -> &Self::Revisions;
}

/// Turn a port's failure into the error of a use case, keeping the cause.
pub(super) fn port<E: Error + Send + Sync + 'static>(
    which: ShelfPort,
) -> impl FnOnce(E) -> ShelfError {
    move |source| ShelfError::Port {
        port: which,
        source: Box::new(source),
    }
}
