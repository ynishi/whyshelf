//! In-memory ports for the tests of the use cases of the shelf.
//!
//! One struct, [`FakeShelf`], implements every port and every bundle, so a test holds
//! the world in one place: the declarations, the readings of the files, the records
//! of the ledger, the files that are no document, the contents that were "committed"
//! and the revision. It counts what was written, so a test of a read can say that
//! nothing was.

use std::future::Future;
use std::pin::pin;
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::{Context, Poll, Wake, Waker};

use uuid::Uuid;

use crate::domain::actor::Actor;
use crate::domain::id::{DocId, EntityId};
use crate::domain::location::RelPath;
use crate::domain::shelf::build::{
    DirAbsent, DirFound, DocReading, DropNames, FormEntries, NamedRange, RangeReading, RawValue,
    Shelf,
};
use crate::domain::shelf::change_gate::Declarations;
use crate::domain::shelf::ledger::{AdmittedRecord, JudgedAt, JudgementId, Record};
use crate::domain::shelf::schema::{
    BookSchemaDecl, BuiltinPresets, Cardinality, FieldEntryDecl, FieldPresence, FieldTypeDecl,
    KeyPatternDecl, LinkEntryDecl, LinkTargetDecl, PresetName, PresetValues, Propagation, Schema,
    ShelfDecl,
};

use super::adapter::{CannotList, VouchesNothing};
use super::ports::{
    ActorSource, ArtifactSource, BookSchemaSource, ChangeDeclarations, ChangeWriters, Clock,
    CommitsRead, CommitsReading, ContentOf, ContentStore, Creation, DeclarationText,
    DeclarationWrite, DocRemove, DocReplace, DocSource, DocWrite, EarlierSource, FileRead,
    FileSync, FileWrite, IdSource, LedgerAppend, LedgerContents, LedgerRead, Linked, MoveSource,
    Removal, Rendered, Replaceable, Replacement, RevisionSource, SharingSource, ShelfChange,
    ShelfCommits, ShelfRead, ShelfSharing, ShelfWrite, UnreadableRecord,
};
use super::state::{ReadWay, Side};
use crate::domain::nonempty::{NonBlank, NonEmptySet, NonEmptyVec};
use crate::domain::shelf::artifact::{
    ArtifactAsks, ArtifactHash, ArtifactKey, ArtifactName, ArtifactReading, ArtifactReadings,
    Comparison, ContentAddress, EarlierAnswer, EarlierAsks, EarlierReadings, InterpretationVersion,
    KeptInterpretations, KnownSpaces, NameListing, PrefixAnswers, PrefixAsks, PrefixMove, Renamed,
    Revision, Selection, SelectionCheck, Space, SpacePrefixes, VouchCheck, Vouched, VouchedSpaces,
};
use crate::domain::shelf::committed::{
    ChangeCommits, NotCommits, PathWriters, RecordFiles, WriterAsk, WriterAsks,
};
use crate::domain::shelf::ledger::{GoneName, SpaceSuggestions};
use crate::domain::shelf::placement::Placement;
use crate::domain::shelf::sharing::{SharedPart, SharingReading};
use crate::domain::shelf::store::{Noticed, StoreAnswer, StoreNotice};
use std::collections::{BTreeMap, BTreeSet};

/// Drive a future to completion on the current thread. The fakes never wait.
pub(super) fn block_on<F: Future>(future: F) -> F::Output {
    struct Noop;
    impl Wake for Noop {
        fn wake(self: Arc<Self>) {}
    }
    let waker = Waker::from(Arc::new(Noop));
    let mut cx = Context::from_waker(&waker);
    let mut future = pin!(future);
    loop {
        if let Poll::Ready(value) = future.as_mut().poll(&mut cx) {
            return value;
        }
    }
}

/// The only error the fakes produce, on request.
#[derive(Debug, thiserror::Error)]
#[error("fake failure: {0}")]
pub(super) struct FakeError(pub(super) &'static str);

/// A UUID v7 from a small number.
pub(super) fn eid(n: u128) -> EntityId {
    let bits = (n & 0x0fff_ffff_ffff_ffff) | (0x7u128 << 76) | (0b10u128 << 62);
    EntityId::new(Uuid::from_u128(bits)).expect("a v7 identifier")
}

/// The identity of a document from a small number.
pub(super) fn docid(n: u128) -> DocId {
    DocId::new(eid(n))
}

pub(super) fn path(text: &str) -> RelPath {
    text.parse().expect("a relative path")
}

fn field(name: &str, ty: FieldTypeDecl, presence: FieldPresence) -> FieldEntryDecl {
    FieldEntryDecl {
        name: name.to_owned(),
        ty,
        presence,
    }
}

pub(super) fn link(name: &str, target: &str, propagation: Propagation) -> LinkEntryDecl {
    LinkEntryDecl {
        name: name.to_owned(),
        target: LinkTargetDecl::Book(target.to_owned()),
        cardinality: Cardinality::Many,
        propagation,
        space: None,
        compare: None,
        cover: None,
    }
}

/// Two books: findings (`FR-<n>`, `base` depends on findings) and specs (`SP-<n>`,
/// `grounds` depends on findings, `related` informs of findings, `supersedes`
/// replaces specs).
pub(super) fn decls() -> Vec<BookSchemaDecl> {
    vec![
        BookSchemaDecl {
            name: "finding".to_owned(),
            dir: "findings".to_owned(),
            scope: Default::default(),
            key: KeyPatternDecl::Prefixed {
                prefix: "FR".to_owned(),
            },
            description: None,
            fields: vec![field(
                "title",
                FieldTypeDecl::Word("text".to_owned()),
                FieldPresence::Required,
            )],
            links: vec![link("base", "finding", Propagation::Depends)],
        },
        BookSchemaDecl {
            name: "spec".to_owned(),
            dir: "specs".to_owned(),
            scope: Default::default(),
            key: KeyPatternDecl::Prefixed {
                prefix: "SP".to_owned(),
            },
            description: None,
            fields: vec![field(
                "title",
                FieldTypeDecl::Word("text".to_owned()),
                FieldPresence::Required,
            )],
            links: vec![
                link("grounds", "finding", Propagation::Depends),
                link("related", "finding", Propagation::Informs),
                link("supersedes", "spec", Propagation::Replaces),
                LinkEntryDecl {
                    name: "tests".to_owned(),
                    target: LinkTargetDecl::Artifact,
                    cardinality: Cardinality::Many,
                    propagation: Propagation::Depends,
                    space: Some("file".to_owned()),
                    compare: None,
                    cover: None,
                },
            ],
        },
    ]
}

/// A parsed file with an identity, a key, a title and these links.
pub(super) fn file(
    origin: &str,
    n: u128,
    key: &str,
    title: &str,
    links: &[(&str, &[&str])],
) -> DocReading {
    let mut entries = std::collections::BTreeMap::new();
    entries.insert("id".to_owned(), RawValue::Text(docid(n).to_string()));
    entries.insert("key".to_owned(), RawValue::Text(key.to_owned()));
    entries.insert("title".to_owned(), RawValue::Text(title.to_owned()));
    for (name, keys) in links {
        entries.insert(
            (*name).to_owned(),
            RawValue::List(keys.iter().map(|k| (*k).to_owned()).collect()),
        );
    }
    DocReading::Parsed {
        origin: path(origin),
        entries,
        body: format!("{title}\n"),
    }
}

/// A finding `FR-<n>` with identity `n`.
pub(super) fn fr(n: u128, title: &str, base: &[&str]) -> DocReading {
    file(
        &format!("findings/fr-{n}.md"),
        n,
        &format!("FR-{n}"),
        title,
        &[("base", base)],
    )
}

/// A spec `SP-<n>` with identity `n`, grounded in these findings.
pub(super) fn sp(n: u128, title: &str, grounds: &[&str]) -> DocReading {
    file(
        &format!("specs/sp-{n}.md"),
        n,
        &format!("SP-{n}"),
        title,
        &[("grounds", grounds)],
    )
}

/// A spec `SP-<n>` with identity `n`, grounded in these findings and tested by these
/// files.
pub(super) fn sp_tested(n: u128, title: &str, grounds: &[&str], tests: &[&str]) -> DocReading {
    file(
        &format!("specs/sp-{n}.md"),
        n,
        &format!("SP-{n}"),
        title,
        &[("grounds", grounds), ("tests", tests)],
    )
}

/// The world the ports show.
#[derive(Debug)]
pub(super) struct FakeShelf {
    pub(super) decls: Mutex<Vec<BookSchemaDecl>>,
    /// The declaration as written, presets and defaults with it, in the place of
    /// `decls` when there is one. The artifact source offers one preset, `file`:
    /// space `file`, compare `bytes`, means `depends`.
    pub(super) written: Mutex<Option<ShelfDecl>>,
    pub(super) readings: Mutex<Vec<DocReading>>,
    pub(super) records: Mutex<Vec<Record>>,
    pub(super) unreadable: Mutex<Vec<UnreadableRecord>>,
    pub(super) now: Mutex<i64>,
    /// How far the clock moves after each reading of it (0: it stands still).
    pub(super) clock_step: Mutex<i64>,
    pub(super) next_id: Mutex<u128>,
    pub(super) actor: Option<Actor>,
    /// Who the port names as running the command: no one, unless a test says.
    pub(super) ran_by: Mutex<Option<Actor>>,
    /// How many times the port was asked, for the actor and for who ran the command.
    pub(super) asks: Mutex<(usize, usize)>,
    pub(super) appends: Mutex<usize>,
    pub(super) failing: Option<&'static str>,
    /// The bytes of the files that are no document (and of a document's file, when a
    /// test wants its address), by path: the working tree.
    pub(super) files: Mutex<BTreeMap<RelPath, Vec<u8>>>,
    /// The contents that can be read back by address: what was "committed".
    pub(super) committed: Mutex<BTreeMap<ContentAddress, Vec<u8>>>,
    /// The revision now.
    pub(super) revision: Mutex<Option<Revision>>,
    /// Why asking for the revision fails, when it does (none: it does not): a
    /// repository the version control cannot read.
    pub(super) revision_failing: Mutex<Option<&'static str>>,
    /// How many times the revision was asked.
    pub(super) revision_asks: Mutex<usize>,
    /// What the version control says it leaves out, or why it cannot be asked: by
    /// default asked, with nothing left out.
    pub(super) sharing: Mutex<Result<SharingReading, &'static str>>,
    /// How many times what the version control leaves out was asked.
    pub(super) sharing_asks: Mutex<usize>,
    /// Whether the fake can name addresses (false is a project outside version
    /// control).
    pub(super) versioned: bool,
    /// How many times the artifacts were read.
    pub(super) artifact_reads: Mutex<usize>,
    /// How many times where artifacts live was asked.
    pub(super) places_asked: Mutex<usize>,
    /// What each read of the artifacts asked for, in order.
    pub(super) asked: Mutex<Vec<ArtifactAsks>>,
    /// How many document files were created.
    pub(super) created: Mutex<usize>,
    /// How many times the documents were read (a load reads them once).
    pub(super) doc_reads: Mutex<usize>,
    /// The spaces the artifact source offers: `file` and `other`.
    pub(super) spaces: Mutex<BTreeSet<Space>>,
    /// The bytes of artifacts of spaces other than `file`.
    pub(super) elsewhere: Mutex<BTreeMap<ArtifactKey, Vec<u8>>>,
    /// The artifacts the source cannot tell about now, with why.
    pub(super) untellable: Mutex<BTreeMap<ArtifactKey, NonBlank>>,
    /// The texts the source says are no name of their space, with why (beside the
    /// texts of `file` that are no path).
    pub(super) not_names: Mutex<BTreeMap<ArtifactKey, NonBlank>>,
    /// Contents one adapter keeps at an address, whatever another keeps there: read
    /// back before `committed`.
    pub(super) kept_by: Mutex<BTreeMap<(ContentOf, ContentAddress), Vec<u8>>>,
    /// The line of a comment in the front matter of a file, by path.
    pub(super) comments: Mutex<BTreeMap<RelPath, u32>>,
    /// Whether a file may be replaced, by path: it may when not named.
    pub(super) replaceable: Mutex<BTreeMap<RelPath, Replaceable>>,
    /// The files whose text in the form the fake reads as something else than the
    /// entries it was made from.
    pub(super) reads_otherwise: Mutex<BTreeSet<RelPath>>,
    /// The directories of books the listing finds no directory at, by path, and why:
    /// every other directory is there, with the readings the range takes.
    pub(super) absent_dirs: Mutex<BTreeMap<RelPath, DirAbsent>>,
    /// What each text the fake rendered reads as, by text: what a replaced file reads
    /// as from then on.
    pub(super) rendered: Mutex<BTreeMap<Vec<u8>, DocReading>>,
    /// How many document files were replaced.
    pub(super) replaced: Mutex<usize>,
    /// The files someone edits after the reading and before the replacement.
    pub(super) edited_before_replace: Mutex<BTreeSet<RelPath>>,
    /// What the source of suggested moves answers, by space; a space with none
    /// suggests nothing for any name.
    pub(super) move_answers: Mutex<BTreeMap<Space, SpaceSuggestions>>,
    /// What each asking for suggestions asked: the space and its gone names, in order.
    pub(super) suggest_asked: Mutex<Vec<(Space, Vec<ArtifactName>)>>,
    /// The texts the fake reads as a declaration, with what each declares; any other
    /// text is no declaration.
    pub(super) declaration_texts: Mutex<BTreeMap<String, ShelfDecl>>,
    /// The text of the file of the declaration, when one is there.
    pub(super) declaration_file: Mutex<Option<String>>,
    /// How many documents' files are created before the next one fails (none:
    /// none fails).
    pub(super) creates_before_failing: Mutex<Option<usize>>,
    /// How many records are appended before the next one fails (none: none fails).
    pub(super) appends_before_failing: Mutex<Option<usize>>,
    /// The paths where a file comes to be after any look at them and before the
    /// document's file is created.
    pub(super) appear_before_create: Mutex<BTreeSet<RelPath>>,
    /// The files of each call to put files on disk, in order.
    pub(super) persisted: Mutex<Vec<Vec<RelPath>>>,
    /// Why putting files on disk fails, when it does (none: it does not).
    pub(super) persist_failing: Mutex<Option<&'static str>>,
    /// The text of each document's file the fake created, by path: what a file made is
    /// compared with when it is removed again.
    pub(super) made: Mutex<BTreeMap<RelPath, Vec<u8>>>,
    /// What each file the fake wrote over was before, by path and the text written:
    /// what it is put back to.
    pub(super) before_replace: Mutex<BTreeMap<(RelPath, Vec<u8>), DocReading>>,
    /// The files of each call to put removals on disk, in order.
    pub(super) persisted_gone: Mutex<Vec<Vec<RelPath>>>,
    /// Why putting removals on disk fails, when it does (none: it does not).
    pub(super) persist_gone_failing: Mutex<Option<&'static str>>,
    /// Why the next removal of a file fails, when one does (none: it does not); only the
    /// next, so that the removal that undoes a write is not made to fail with it.
    pub(super) remove_failing: Mutex<Option<&'static str>>,
    /// Why putting a file back fails, when it does (none: it does not).
    pub(super) restore_failing: Mutex<Option<&'static str>>,
    /// The files someone removes after the reading and before the removal.
    pub(super) gone_before_remove: Mutex<BTreeSet<RelPath>>,
    /// Where a prefix ends in a name of each space that takes prefixes; a space with
    /// none set takes none.
    pub(super) boundaries: Mutex<BTreeMap<Space, Vec<&'static str>>>,
    /// The listing each space gives for any selection it is asked; a space with none
    /// lists nothing.
    pub(super) listings: Mutex<BTreeMap<Space, NameListing>>,
    /// The (space, selection)s the fake was asked to list, in order.
    pub(super) listed: Mutex<Vec<(Space, Selection)>>,
    /// The world at the side before a change, when a test sets one: what every port
    /// that reads a side reads at [`Side::Before`]. Every other field is the side
    /// after. With none, the fake reads no state before, and says so.
    pub(super) before: Mutex<Option<FakeBefore>>,
    /// The version of the interpretation each space says, where a test sets one;
    /// every other space it offers says the first.
    pub(super) interpretations: Mutex<BTreeMap<Space, InterpretationVersion>>,
    /// What the n-th reading of the artifacts (from 1) tells of the store beside its
    /// readings, where a test sets it; every other reading tells nothing.
    pub(super) resolve_told: Mutex<BTreeMap<usize, StoreNotice>>,
    /// What the store answers for the addresses of the documents' files in the place
    /// of the addresses, where a test sets it (never `Found`); none: the addresses.
    pub(super) doc_addresses_told: Mutex<Option<StoreAnswer<BTreeMap<RelPath, ContentAddress>>>>,
    /// What the listing of each space tells beside it, where a test sets it.
    pub(super) list_told: Mutex<BTreeMap<Space, StoreNotice>>,
    /// What the suggestions of each space tell beside them, where a test sets it.
    pub(super) suggest_told: Mutex<BTreeMap<Space, StoreNotice>>,
    /// What the store answers for any content read back by address, where a test sets
    /// it; none: what was committed.
    pub(super) read_back_told: Mutex<Option<StoreAnswer<Vec<u8>>>>,
    /// The spaces whose reading takes the version of their interpretation into what it
    /// hashes (the bytes after a line `v<version>`), so a raise of the version changes
    /// the hash; every other space hashes the bytes alone, whatever its version.
    pub(super) read_by_version: Mutex<BTreeSet<Space>>,
    /// The earlier versions each space keeps, where a test sets them.
    pub(super) kept: Mutex<BTreeMap<Space, BTreeSet<InterpretationVersion>>>,
    /// How many times the readings under earlier versions were asked.
    pub(super) earlier_asked: Mutex<usize>,
    /// Why a reading under an earlier version fails, when it does (none: it does not).
    pub(super) earlier_failing: Mutex<Option<&'static str>>,
    /// What the commits of the change declare, or why they cannot be read: by default
    /// no history.
    pub(super) declarations: Mutex<Result<Declarations, &'static str>>,
    /// The parts each ask of the version control asked, in order.
    pub(super) sharing_parts: Mutex<Vec<Vec<SharedPart>>>,
    /// The files of the ledger before that are no record, when a test sets them (the
    /// side before has none otherwise).
    pub(super) unreadable_before: Mutex<Vec<UnreadableRecord>>,
    /// The map of who commits under which name, and who wrote what.
    pub(super) commits_port: FakeCommits,
}

/// What the ports of who commits under which name answer, and what they were asked.
#[derive(Debug)]
pub(super) struct FakeCommits {
    /// What is at the path of the map at the side after: nothing, by default.
    pub(super) after: Mutex<CommitsReading>,
    /// What is at the path of the map at the side before: nothing, by default.
    pub(super) before: Mutex<CommitsReading>,
    /// Whether the directory of the ledger is a link at the side after: not, by default.
    pub(super) ledger_linked: Mutex<Linked>,
    /// What the port of the writers answers for every ask, or that it cannot tell at
    /// all: no commit wrote anything, by default.
    pub(super) writers: Mutex<Result<PathWriters, NotCommits>>,
    /// The asks the port of the writers was given, one entry per call.
    pub(super) asked: Mutex<Vec<Vec<WriterAsk>>>,
    /// What was read, in order: `commits.read`, `commits.ledger_linked`, and the
    /// declaration (`schema`), so a test can say which came first.
    pub(super) calls: Mutex<Vec<&'static str>>,
}

impl Default for FakeCommits {
    fn default() -> Self {
        Self {
            after: Mutex::new(CommitsReading::Absent),
            before: Mutex::new(CommitsReading::Absent),
            ledger_linked: Mutex::new(Linked::Direct),
            writers: Mutex::new(Ok(PathWriters::NoCommit)),
            asked: Mutex::new(Vec::new()),
            calls: Mutex::new(Vec::new()),
        }
    }
}

/// The world a [`FakeShelf`] shows at the side before a change.
#[derive(Debug, Clone, Default)]
pub(super) struct FakeBefore {
    /// The declaration; none: the two books of [`decls`].
    pub(super) decl: Option<ShelfDecl>,
    /// The readings of the files.
    pub(super) readings: Vec<DocReading>,
    /// The records of the ledger.
    pub(super) records: Vec<Record>,
    /// The bytes of the files, by path (the artifacts of the space `file` with them).
    pub(super) files: BTreeMap<RelPath, Vec<u8>>,
}

/// The space of the files.
pub(super) fn file_space() -> Space {
    Space::new("file").expect("a space")
}

/// The other space the fake offers.
pub(super) fn other_space() -> Space {
    Space::new("other").expect("a space")
}

/// An artifact of a space.
pub(super) fn artifact(space: &Space, name: &str) -> ArtifactKey {
    ArtifactKey::new(
        space.clone(),
        ArtifactName::new(name).expect("a name of an artifact"),
    )
}

/// A name of an artifact.
pub(super) fn aname(text: &str) -> ArtifactName {
    ArtifactName::new(text).expect("a name of an artifact")
}

/// A reason an adapter gives.
pub(super) fn reason(text: &str) -> NonBlank {
    NonBlank::new(text).expect("a reason")
}

/// The address the fake gives a content: its hash, cut short, so equal contents
/// share one, as in a content-addressed store.
pub(super) fn fake_address(bytes: &[u8]) -> ContentAddress {
    let hex = ArtifactHash::of_content(bytes).hash().hex();
    ContentAddress::from_validated(format!("fake-{}", &hex[..16])).expect("an opaque value")
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().expect("a test does not poison its own lock")
}

impl FakeShelf {
    /// The two books, no document, no record, time 1000, the actor `alice`.
    pub(super) fn new() -> Self {
        Self {
            decls: Mutex::new(decls()),
            written: Mutex::new(None),
            readings: Mutex::new(Vec::new()),
            records: Mutex::new(Vec::new()),
            unreadable: Mutex::new(Vec::new()),
            now: Mutex::new(1000),
            clock_step: Mutex::new(0),
            next_id: Mutex::new(9000),
            actor: Some(Actor::new("alice").expect("a name")),
            ran_by: Mutex::new(None),
            asks: Mutex::new((0, 0)),
            appends: Mutex::new(0),
            failing: None,
            files: Mutex::new(BTreeMap::new()),
            committed: Mutex::new(BTreeMap::new()),
            revision: Mutex::new(None),
            revision_failing: Mutex::new(None),
            revision_asks: Mutex::new(0),
            sharing: Mutex::new(Ok(SharingReading::Read(Vec::new()))),
            sharing_asks: Mutex::new(0),
            versioned: true,
            artifact_reads: Mutex::new(0),
            places_asked: Mutex::new(0),
            asked: Mutex::new(Vec::new()),
            created: Mutex::new(0),
            doc_reads: Mutex::new(0),
            spaces: Mutex::new(BTreeSet::from([file_space(), other_space()])),
            elsewhere: Mutex::new(BTreeMap::new()),
            untellable: Mutex::new(BTreeMap::new()),
            not_names: Mutex::new(BTreeMap::new()),
            kept_by: Mutex::new(BTreeMap::new()),
            comments: Mutex::new(BTreeMap::new()),
            replaceable: Mutex::new(BTreeMap::new()),
            reads_otherwise: Mutex::new(BTreeSet::new()),
            absent_dirs: Mutex::new(BTreeMap::new()),
            rendered: Mutex::new(BTreeMap::new()),
            replaced: Mutex::new(0),
            edited_before_replace: Mutex::new(BTreeSet::new()),
            move_answers: Mutex::new(BTreeMap::new()),
            suggest_asked: Mutex::new(Vec::new()),
            declaration_texts: Mutex::new(BTreeMap::new()),
            declaration_file: Mutex::new(None),
            creates_before_failing: Mutex::new(None),
            appends_before_failing: Mutex::new(None),
            appear_before_create: Mutex::new(BTreeSet::new()),
            persisted: Mutex::new(Vec::new()),
            persist_failing: Mutex::new(None),
            made: Mutex::new(BTreeMap::new()),
            before_replace: Mutex::new(BTreeMap::new()),
            persisted_gone: Mutex::new(Vec::new()),
            persist_gone_failing: Mutex::new(None),
            remove_failing: Mutex::new(None),
            restore_failing: Mutex::new(None),
            gone_before_remove: Mutex::new(BTreeSet::new()),
            boundaries: Mutex::new(BTreeMap::new()),
            listings: Mutex::new(BTreeMap::new()),
            listed: Mutex::new(Vec::new()),
            before: Mutex::new(None),
            interpretations: Mutex::new(BTreeMap::new()),
            resolve_told: Mutex::new(BTreeMap::new()),
            doc_addresses_told: Mutex::new(None),
            list_told: Mutex::new(BTreeMap::new()),
            suggest_told: Mutex::new(BTreeMap::new()),
            read_back_told: Mutex::new(None),
            read_by_version: Mutex::new(BTreeSet::new()),
            kept: Mutex::new(BTreeMap::new()),
            earlier_asked: Mutex::new(0),
            earlier_failing: Mutex::new(None),
            declarations: Mutex::new(Ok(Declarations::NoHistory)),
            sharing_parts: Mutex::new(Vec::new()),
            unreadable_before: Mutex::new(Vec::new()),
            commits_port: FakeCommits::default(),
        }
    }

    /// From now on the map at `side` reads as `reading`.
    pub(super) fn map_at(&self, side: Side, reading: CommitsReading) {
        match side {
            Side::After => *lock(&self.commits_port.after) = reading,
            Side::Before => *lock(&self.commits_port.before) = reading,
        }
    }

    /// From now on the directory of the ledger is (or is not) a link.
    pub(super) fn ledger_linked(&self, linked: Linked) {
        *lock(&self.commits_port.ledger_linked) = linked;
    }

    /// From now on the port of the writers answers `answer` for every ask, or that it
    /// cannot tell.
    pub(super) fn answer_writers(&self, answer: Result<PathWriters, NotCommits>) {
        *lock(&self.commits_port.writers) = answer;
    }

    /// The asks the port of the writers was given, one entry per call.
    pub(super) fn writers_asked(&self) -> Vec<Vec<WriterAsk>> {
        lock(&self.commits_port.asked).clone()
    }

    /// What was read of the map, the ledger's directory and the declaration, in order.
    pub(super) fn commits_calls(&self) -> Vec<&'static str> {
        lock(&self.commits_port.calls).clone()
    }

    /// From now on the commits of the change declare `declarations`.
    pub(super) fn declare(&self, declarations: Declarations) {
        *lock(&self.declarations) = Ok(declarations);
    }

    /// From now on what the commits of the change declare cannot be read, for this
    /// reason.
    pub(super) fn fail_declarations(&self, why: &'static str) {
        *lock(&self.declarations) = Err(why);
    }

    /// From now on the `nth` reading of the artifacts (from 1, counted as
    /// [`FakeShelf::artifact_read_count`] counts) tells `notice` beside its readings.
    pub(super) fn tell_at_resolve(&self, nth: usize, notice: StoreNotice) {
        lock(&self.resolve_told).insert(nth, notice);
    }

    /// From now on the addresses of the documents' files are answered as `answer`.
    pub(super) fn answer_doc_addresses(
        &self,
        answer: StoreAnswer<BTreeMap<RelPath, ContentAddress>>,
    ) {
        *lock(&self.doc_addresses_told) = Some(answer);
    }

    /// From now on the listing of `space` tells `notice` beside it.
    pub(super) fn tell_at_list(&self, space: &Space, notice: StoreNotice) {
        lock(&self.list_told).insert(space.clone(), notice);
    }

    /// From now on the suggestions of `space` tell `notice` beside them.
    pub(super) fn tell_at_suggest(&self, space: &Space, notice: StoreNotice) {
        lock(&self.suggest_told).insert(space.clone(), notice);
    }

    /// From now on every content read back by address is answered as `answer`.
    pub(super) fn answer_read_back(&self, answer: StoreAnswer<Vec<u8>>) {
        *lock(&self.read_back_told) = Some(answer);
    }

    /// From now on the space reads every selection and lists `listing` for it.
    pub(super) fn list_names(&self, space: &Space, listing: NameListing) {
        lock(&self.listings).insert(space.clone(), listing);
    }

    /// The (space, selection)s listed so far, in order: one for each ask of the
    /// adapter.
    pub(super) fn listed(&self) -> Vec<(Space, Selection)> {
        lock(&self.listed).clone()
    }

    /// From now on the space takes prefixes, ending where one of `edges` follows in
    /// a name (`/` for paths, `::` for modules).
    pub(super) fn set_boundaries(&self, space: &Space, edges: &[&'static str]) {
        lock(&self.boundaries).insert(space.clone(), edges.to_vec());
    }

    /// From now on putting files on disk fails, for this reason.
    pub(super) fn fail_persist(&self, why: &'static str) {
        *lock(&self.persist_failing) = Some(why);
    }

    /// The files of each call to put files on disk, in order.
    pub(super) fn persist_calls(&self) -> Vec<Vec<RelPath>> {
        lock(&self.persisted).clone()
    }

    /// From now on putting removals on disk fails, for this reason.
    pub(super) fn fail_persist_gone(&self, why: &'static str) {
        *lock(&self.persist_gone_failing) = Some(why);
    }

    /// The files of each call to put removals on disk, in order.
    pub(super) fn persist_gone_calls(&self) -> Vec<Vec<RelPath>> {
        lock(&self.persisted_gone).clone()
    }

    /// The next removal of a file fails, for this reason.
    pub(super) fn fail_remove(&self, why: &'static str) {
        *lock(&self.remove_failing) = Some(why);
    }

    /// From now on putting a file back fails, for this reason.
    pub(super) fn fail_restore(&self, why: &'static str) {
        *lock(&self.restore_failing) = Some(why);
    }

    /// From now on the fake reads `text` as a declaration of `decl`.
    pub(super) fn read_text_as(&self, text: &str, decl: ShelfDecl) {
        lock(&self.declaration_texts).insert(text.to_owned(), decl);
    }

    /// The text of the file of the declaration, when one is there.
    pub(super) fn declaration_file(&self) -> Option<String> {
        lock(&self.declaration_file).clone()
    }

    /// From now on the source of suggested moves answers `answer` for `space`.
    pub(super) fn answer_moves(&self, space: &Space, answer: SpaceSuggestions) {
        lock(&self.move_answers).insert(space.clone(), answer);
    }

    /// What the source of suggested moves was asked, in order.
    pub(super) fn suggest_asked(&self) -> Vec<(Space, Vec<ArtifactName>)> {
        lock(&self.suggest_asked).clone()
    }

    /// From now on the front matter of the file at `at` holds a comment, first on
    /// this line.
    pub(super) fn set_comment(&self, at: &str, line: u32) {
        lock(&self.comments).insert(path(at), line);
    }

    /// From now on the file at `at` is `replaceable`.
    pub(super) fn set_replaceable(&self, at: &str, replaceable: Replaceable) {
        lock(&self.replaceable).insert(path(at), replaceable);
    }

    /// From now on the listing finds the directory `at` absent, for `why`.
    pub(super) fn set_dir_absent(&self, at: &str, why: DirAbsent) {
        lock(&self.absent_dirs).insert(path(at), why);
    }

    /// From now on the text in the form of the file at `at` reads as something else
    /// than the entries it was made from.
    pub(super) fn set_reads_otherwise(&self, at: &str) {
        lock(&self.reads_otherwise).insert(path(at));
    }

    /// Make the bytes of the file at `at` the text of every entry its reading holds, as
    /// the fake renders entries: what a file was in the form before the form left out
    /// an entry that says nothing.
    pub(super) fn put_with_every_entry(&self, at: &str) {
        let at = path(at);
        let readings = lock(&self.readings);
        let Some(DocReading::Parsed { entries, body, .. }) = readings
            .iter()
            .find(|reading| matches!(reading, DocReading::Parsed { origin, .. } if *origin == at))
        else {
            panic!("no parsed file at {at}");
        };
        lock(&self.files).insert(at, text_of(entries, body));
    }

    /// Make the bytes of the file at `at` the text in the form of its reading now, as
    /// the fake renders it from the entries the form holds: the file is in the form.
    pub(super) fn put_in_form(&self, at: &str) {
        let at = path(at);
        let schema = Schema::validate(
            lock(&self.decls).clone(),
            &KnownSpaces::from(lock(&self.spaces).clone()),
        )
        .expect("the fake's books are declared whole");
        let readings = lock(&self.readings);
        let Some(DocReading::Parsed { entries, body, .. }) = readings
            .iter()
            .find(|reading| matches!(reading, DocReading::Parsed { origin, .. } if *origin == at))
        else {
            panic!("no parsed file at {at}");
        };
        let book = schema
            .book_of(&at)
            .expect("a file of a book")
            .name()
            .clone();
        let form = Shelf::form_entries(&schema, &book, entries, &DropNames::none());
        lock(&self.files).insert(at, fake_text(&form, body));
    }

    pub(super) fn replaced_count(&self) -> usize {
        *lock(&self.replaced)
    }

    /// Put an artifact in a space other than `file`.
    pub(super) fn put_in(&self, space: &Space, name: &str, bytes: &[u8]) {
        lock(&self.elsewhere).insert(artifact(space, name), bytes.to_vec());
    }

    /// From now on the source cannot tell about this artifact, for this reason.
    pub(super) fn cannot_tell(&self, space: &Space, name: &str, why: &str) {
        lock(&self.untellable).insert(artifact(space, name), reason(why));
    }

    /// From now on the source can tell about this artifact again.
    pub(super) fn can_tell(&self, space: &Space, name: &str) {
        lock(&self.untellable).remove(&artifact(space, name));
    }

    /// The source says this text is no name of its space, for this reason.
    pub(super) fn not_a_name(&self, space: &Space, name: &str, why: &str) {
        lock(&self.not_names).insert(artifact(space, name), reason(why));
    }

    pub(super) fn created_count(&self) -> usize {
        *lock(&self.created)
    }

    /// How many times the documents were read.
    pub(super) fn doc_read_count(&self) -> usize {
        *lock(&self.doc_reads)
    }

    /// Write a file that is no document (or the bytes of a document's file).
    pub(super) fn put_file(&self, at: &str, bytes: &[u8]) {
        lock(&self.files).insert(path(at), bytes.to_vec());
    }

    /// Delete such a file.
    pub(super) fn remove_file(&self, at: &str) {
        lock(&self.files).remove(&path(at));
    }

    /// Keep every file as it is now, so its content can be read back by address, and
    /// move the revision on.
    pub(super) fn commit(&self, revision: &str) {
        let files = lock(&self.files).clone();
        let mut committed = lock(&self.committed);
        for bytes in files.values() {
            committed.insert(fake_address(bytes), bytes.clone());
        }
        *lock(&self.revision) =
            Some(Revision::from_validated(revision.to_owned()).expect("an opaque value"));
    }

    pub(super) fn artifact_read_count(&self) -> usize {
        *lock(&self.artifact_reads)
    }

    /// From now on asking for the revision fails, for this reason.
    pub(super) fn fail_revision(&self, why: &'static str) {
        *lock(&self.revision_failing) = Some(why);
    }

    /// How many times the revision was asked.
    pub(super) fn revision_ask_count(&self) -> usize {
        *lock(&self.revision_asks)
    }

    /// From now on the version control answers `reading`.
    pub(super) fn share(&self, reading: SharingReading) {
        *lock(&self.sharing) = Ok(reading);
    }

    /// From now on the version control cannot be asked, for this reason.
    pub(super) fn fail_sharing(&self, why: &'static str) {
        *lock(&self.sharing) = Err(why);
    }

    /// How many times what the version control leaves out was asked.
    pub(super) fn sharing_ask_count(&self) -> usize {
        *lock(&self.sharing_asks)
    }

    /// How many times where artifacts live was asked ([`ArtifactSource::places`]).
    pub(super) fn places_count(&self) -> usize {
        *lock(&self.places_asked)
    }

    /// What the reads of the artifacts asked for, in order.
    pub(super) fn asked(&self) -> Vec<ArtifactAsks> {
        lock(&self.asked).clone()
    }

    /// The files of the project, replacing what was there.
    pub(super) fn with_files(self, files: Vec<DocReading>) -> Self {
        *lock(&self.readings) = files;
        self
    }

    /// Replace the file of one document (an edit), by the identity it carries.
    pub(super) fn edit(&self, replacement: DocReading, n: u128) {
        let mut readings = lock(&self.readings);
        let wanted = docid(n).to_string();
        readings.retain(|r| match r {
            DocReading::Parsed { entries, .. } => {
                entries.get("id") != Some(&RawValue::Text(wanted.clone()))
            }
            DocReading::Unparsed { .. } | DocReading::Unheld { .. } => true,
        });
        readings.push(replacement);
    }

    pub(super) fn set_now(&self, millis: i64) {
        *lock(&self.now) = millis;
    }

    /// From now on the clock moves `millis` after each reading of it.
    pub(super) fn set_clock_step(&self, millis: i64) {
        *lock(&self.clock_step) = millis;
    }

    pub(super) fn record_count(&self) -> usize {
        lock(&self.records).len()
    }

    pub(super) fn append_count(&self) -> usize {
        *lock(&self.appends)
    }

    pub(super) fn records(&self) -> Vec<Record> {
        lock(&self.records).clone()
    }

    fn check(&self) -> Result<(), FakeError> {
        match self.failing {
            Some(why) => Err(FakeError(why)),
            None => Ok(()),
        }
    }

    /// The world before a change, for a reading at `side`: none at [`Side::After`],
    /// and an error at [`Side::Before`] when the test set none.
    fn before_at(&self, side: Side) -> Result<Option<FakeBefore>, FakeError> {
        self.check()?;
        match side {
            Side::After => Ok(None),
            Side::Before => lock(&self.before)
                .clone()
                .map(Some)
                .ok_or(FakeError("this run reads no state before")),
        }
    }
}

impl BookSchemaSource for FakeShelf {
    type Error = FakeError;

    async fn declarations(&self, side: Side) -> Result<Option<ShelfDecl>, FakeError> {
        lock(&self.commits_port.calls).push("schema");
        if let Some(before) = self.before_at(side)? {
            return Ok(Some(
                before.decl.unwrap_or_else(|| ShelfDecl::of_books(decls())),
            ));
        }
        Ok(Some(match lock(&self.written).clone() {
            Some(written) => written,
            None => ShelfDecl::of_books(lock(&self.decls).clone()),
        }))
    }

    fn declarations_in(&self, text: &DeclarationText) -> Result<ShelfDecl, FakeError> {
        self.check()?;
        lock(&self.declaration_texts)
            .get(text.as_str())
            .cloned()
            .ok_or(FakeError("not a declaration"))
    }
}

impl DeclarationWrite for FakeShelf {
    type Error = FakeError;

    fn file(&self) -> RelPath {
        path(".whyshelf/books.toml")
    }

    async fn in_the_way(&self) -> Result<Option<RelPath>, FakeError> {
        self.check()?;
        Ok(lock(&self.declaration_file).is_some().then(|| self.file()))
    }

    /// Keeps the text, and what it declares as the declaration the fake's
    /// [`BookSchemaSource`] gives from then on.
    async fn create(&self, text: &DeclarationText) -> Result<Creation, FakeError> {
        self.check()?;
        let mut file = lock(&self.declaration_file);
        if file.is_some() {
            return Ok(Creation::AlreadyThere);
        }
        *file = Some(text.as_str().to_owned());
        *lock(&self.written) = lock(&self.declaration_texts).get(text.as_str()).cloned();
        Ok(Creation::Created)
    }
}

impl FileWrite for FakeShelf {
    type Error = FakeError;

    /// As for a document's file.
    async fn in_the_way(&self, at: &RelPath) -> Result<Option<RelPath>, FakeError> {
        DocWrite::in_the_way(self, at).await
    }

    /// Keeps the bytes as a file that is no document: an artifact of the space
    /// `file` from then on.
    async fn create(&self, at: &RelPath, bytes: &[u8]) -> Result<Creation, FakeError> {
        self.check()?;
        if lock(&self.appear_before_create).contains(at) {
            return Ok(Creation::AlreadyThere);
        }
        let mut files = lock(&self.files);
        if files.contains_key(at) {
            return Ok(Creation::AlreadyThere);
        }
        files.insert(at.clone(), bytes.to_vec());
        Ok(Creation::Created)
    }
}

/// Whether a real listing of these ranges would read the file of a reading: it is
/// under no book's directory (kept, see `read_docs`), or some range takes it.
fn listed(ranges: &[NamedRange], reading: &DocReading) -> bool {
    let origin = reading.origin();
    let under = |r: &NamedRange| r.range().dir().contains(origin);
    !ranges.iter().any(under) || ranges.iter().any(|r| r.range().takes(origin))
}

impl DocSource for FakeShelf {
    type Error = FakeError;

    /// The readings the test gave, but not the files of a book's directory that its
    /// range does not take: a real listing never reads them. (A file under no book's
    /// directory is kept, for the tests that hold such a file to be invalid.)
    async fn read_docs(
        &self,
        side: Side,
        ranges: &[NamedRange],
    ) -> Result<Vec<RangeReading>, FakeError> {
        let before = self.before_at(side)?;
        *lock(&self.doc_reads) += 1;
        let readings: Vec<DocReading> = match before {
            Some(before) => before.readings,
            None => lock(&self.readings).clone(),
        };
        let readings: Vec<DocReading> = readings
            .into_iter()
            .filter(|reading| listed(ranges, reading))
            .collect();
        let absent = lock(&self.absent_dirs).clone();
        // A file under no book's directory is listed with the first book, as it was
        // read in the flat list.
        let mut outside: Option<Vec<DocReading>> = Some(
            readings
                .iter()
                .filter(|r| !ranges.iter().any(|n| n.range().dir().contains(r.origin())))
                .cloned()
                .collect(),
        );
        Ok(ranges
            .iter()
            .map(|of| {
                let found = match absent.get(of.range().dir().as_rel()) {
                    Some(DirAbsent::Missing) => DirFound::Missing,
                    Some(DirAbsent::NotADirectory) => DirFound::NotADirectory,
                    None => {
                        let mut listed: Vec<DocReading> = readings
                            .iter()
                            .filter(|r| of.range().takes(r.origin()))
                            .cloned()
                            .collect();
                        listed.extend(outside.take().unwrap_or_default());
                        DirFound::Listed(listed)
                    }
                };
                RangeReading {
                    of: of.clone(),
                    found,
                }
            })
            .collect())
    }

    async fn current(&self, side: Side, file: &RelPath) -> Result<Option<Vec<u8>>, FakeError> {
        if let Some(before) = self.before_at(side)? {
            return Ok(before.files.get(file).cloned());
        }
        Ok(lock(&self.files).get(file).cloned())
    }

    /// Only the side after makes addresses, as a run that reads one side does; what a
    /// test set ([`FakeShelf::answer_doc_addresses`]) in their place.
    async fn addresses(
        &self,
        side: Side,
        files: &BTreeSet<RelPath>,
    ) -> Result<StoreAnswer<BTreeMap<RelPath, ContentAddress>>, FakeError> {
        if !self.versioned || self.before_at(side)?.is_some() {
            return Ok(StoreAnswer::NotKept);
        }
        if let Some(answer) = lock(&self.doc_addresses_told).clone() {
            return Ok(answer);
        }
        let there = lock(&self.files);
        Ok(StoreAnswer::Found(
            files
                .iter()
                .filter_map(|f| there.get(f).map(|bytes| (f.clone(), fake_address(bytes))))
                .collect(),
        ))
    }

    /// Each reading, with the bytes of its file in `files` (none: empty) and the line
    /// of the comment [`FakeShelf::set_comment`] gave it, if a parsed file.
    async fn forms(&self, side: Side, ranges: &[NamedRange]) -> Result<Vec<FileRead>, FakeError> {
        let (readings, files) = match self.before_at(side)? {
            Some(before) => (before.readings, before.files),
            None => (lock(&self.readings).clone(), lock(&self.files).clone()),
        };
        let comments = lock(&self.comments);
        Ok(readings
            .iter()
            .filter(|reading| listed(ranges, reading))
            .map(|reading| {
                let (DocReading::Parsed { origin, .. }
                | DocReading::Unparsed { origin, .. }
                | DocReading::Unheld { origin, .. }) = reading;
                let parsed = matches!(reading, DocReading::Parsed { .. });
                FileRead {
                    reading: reading.clone(),
                    read: files.get(origin).cloned().unwrap_or_default(),
                    comment: comments.get(origin).copied().filter(|_| parsed),
                }
            })
            .collect())
    }

    /// A text of the entries and the body that is no YAML ([`fake_text`]), and the
    /// reading the entries and the body are, unless the file was set to read
    /// otherwise: then one entry more.
    fn render(&self, origin: &RelPath, entries: &FormEntries, body: &str) -> Rendered {
        let text = fake_text(entries, body);
        let mut read_entries = entries.as_map().clone();
        if lock(&self.reads_otherwise).contains(origin) {
            read_entries.insert("read-otherwise".to_owned(), RawValue::Null);
        }
        let reads_as = DocReading::Parsed {
            origin: origin.clone(),
            entries: read_entries,
            body: body.to_owned(),
        };
        lock(&self.rendered).insert(text.clone(), reads_as.clone());
        Rendered { text, reads_as }
    }

    async fn replaceable(&self, file: &RelPath) -> Result<Replaceable, FakeError> {
        self.check()?;
        Ok(lock(&self.replaceable)
            .get(file)
            .copied()
            .unwrap_or(Replaceable::Yes))
    }
}

/// The text the fake gives the entries and the body in the form: their debug form,
/// which no one reads.
fn fake_text(entries: &FormEntries, body: &str) -> Vec<u8> {
    text_of(entries.as_map(), body)
}

/// The text the fake gives any entries and body, the entries a form leaves out too.
fn text_of(entries: &BTreeMap<String, RawValue>, body: &str) -> Vec<u8> {
    format!("{entries:?}\n{body}").into_bytes()
}

impl DocReplace for FakeShelf {
    type Error = FakeError;

    /// Keeps `text` as the file's bytes, and what the fake rendered it as as the
    /// file's reading from then on, so a file written that reads otherwise changes.
    async fn replace_read(
        &self,
        at: &RelPath,
        read: &[u8],
        text: &[u8],
    ) -> Result<Replacement, FakeError> {
        self.check()?;
        let mut files = lock(&self.files);
        if lock(&self.edited_before_replace).contains(at) {
            files.entry(at.clone()).or_default().extend(b" edited");
        }
        if files.get(at).map_or(&[][..], Vec::as_slice) != read {
            return Ok(Replacement::Changed);
        }
        let Some(reads_as) = lock(&self.rendered).get(text).cloned() else {
            return Err(FakeError("a text that was never rendered was written"));
        };
        let mut readings = lock(&self.readings);
        for reading in readings.iter_mut() {
            let (DocReading::Parsed { origin, .. }
            | DocReading::Unparsed { origin, .. }
            | DocReading::Unheld { origin, .. }) = &*reading;
            if origin == at {
                lock(&self.before_replace).insert((at.clone(), text.to_vec()), reading.clone());
                *reading = reads_as.clone();
            }
        }
        files.insert(at.clone(), text.to_vec());
        *lock(&self.replaced) += 1;
        Ok(Replacement::Replaced)
    }

    /// Puts the reading the file had before `written` was written back, and `before` as
    /// the file's bytes; a file that is not `written` now is `Changed`.
    async fn restore(
        &self,
        at: &RelPath,
        written: &[u8],
        before: &[u8],
    ) -> Result<Replacement, FakeError> {
        self.check()?;
        if let Some(why) = *lock(&self.restore_failing) {
            return Err(FakeError(why));
        }
        let mut files = lock(&self.files);
        if files.get(at).map_or(&[][..], Vec::as_slice) != written {
            return Ok(Replacement::Changed);
        }
        let Some(was) = lock(&self.before_replace)
            .get(&(at.clone(), written.to_vec()))
            .cloned()
        else {
            return Err(FakeError("a text that was never written was put back"));
        };
        for reading in lock(&self.readings).iter_mut() {
            if reading.origin() == at {
                *reading = was.clone();
            }
        }
        files.insert(at.clone(), before.to_vec());
        Ok(Replacement::Replaced)
    }
}

impl DocRemove for FakeShelf {
    type Error = FakeError;

    /// Removes the file's reading and bytes when they are `read` (a file the fake
    /// created is what it rendered it as); a file that is not is `Changed`, and one
    /// with no reading is `Gone`.
    async fn remove_read(&self, at: &RelPath, read: &[u8]) -> Result<Removal, FakeError> {
        self.check()?;
        if let Some(why) = lock(&self.remove_failing).take() {
            return Err(FakeError(why));
        }
        let mut files = lock(&self.files);
        let mut made = lock(&self.made);
        let mut readings = lock(&self.readings);
        if lock(&self.gone_before_remove).contains(at) {
            files.remove(at);
            made.remove(at);
            readings.retain(|reading| reading.origin() != at);
        }
        // No reading of the file: it is gone.
        if !readings.iter().any(|reading| reading.origin() == at) {
            return Ok(Removal::Gone);
        }
        let now = files.get(at).or_else(|| made.get(at));
        if now.map_or(&[][..], Vec::as_slice) != read {
            return Ok(Removal::Changed);
        }
        readings.retain(|reading| reading.origin() != at);
        files.remove(at);
        made.remove(at);
        Ok(Removal::Removed)
    }
}

impl LedgerRead for FakeShelf {
    type Error = FakeError;

    /// The records of `side`, each read from the file [`LedgerAppend::path_of`] names.
    async fn read(&self, side: Side) -> Result<LedgerContents, FakeError> {
        let (records, unreadable) = match self.before_at(side)? {
            Some(before) => (before.records, lock(&self.unreadable_before).clone()),
            None => (lock(&self.records).clone(), lock(&self.unreadable).clone()),
        };
        let mut files = RecordFiles::new();
        for record in &records {
            files.insert(record.id(), record.hash(), self.path_of(record));
        }
        Ok(LedgerContents {
            records,
            unreadable,
            files,
        })
    }
}

impl LedgerAppend for FakeShelf {
    type Error = FakeError;

    fn path_of(&self, record: &Record) -> RelPath {
        path(&format!(".whyshelf/ledger/{}.json", record.id()))
    }

    fn dir(&self) -> RelPath {
        path(".whyshelf/ledger")
    }

    /// Keeps the record, and gives the path of its file. Fails, writing nothing, when
    /// a test said so ([`FakeShelf::appends_before_failing`]).
    async fn append(&self, record: &AdmittedRecord) -> Result<RelPath, FakeError> {
        let record = record.record();
        self.check()?;
        {
            let mut left = lock(&self.appends_before_failing);
            match *left {
                Some(0) => return Err(FakeError("the disk is full")),
                Some(n) => *left = Some(n - 1),
                None => {}
            }
        }
        *lock(&self.appends) += 1;
        lock(&self.records).push(record.clone());
        Ok(self.path_of(record))
    }
}

impl Clock for FakeShelf {
    type Error = FakeError;

    async fn now(&self) -> Result<JudgedAt, FakeError> {
        let step = *lock(&self.clock_step);
        let mut now = lock(&self.now);
        let read = *now;
        *now += step;
        Ok(JudgedAt::new(read))
    }
}

impl IdSource for FakeShelf {
    type Error = FakeError;

    async fn new_judgement_id(&self) -> Result<JudgementId, FakeError> {
        let mut next = lock(&self.next_id);
        *next += 1;
        Ok(JudgementId::new(eid(*next)))
    }

    async fn new_doc_id(&self) -> Result<DocId, FakeError> {
        let mut next = lock(&self.next_id);
        *next += 1;
        Ok(DocId::new(eid(*next)))
    }
}

impl DocWrite for FakeShelf {
    type Error = FakeError;

    /// A file that is no document at a parent of the path (a parent that is no
    /// directory), else a reading or such a file at the path.
    async fn in_the_way(&self, at: &RelPath) -> Result<Option<RelPath>, FakeError> {
        self.check()?;
        let files = lock(&self.files);
        let segments: Vec<&str> = at.as_str().split('/').collect();
        for end in 1..segments.len() {
            let parent = path(&segments[..end].join("/"));
            if files.contains_key(&parent) {
                return Ok(Some(parent));
            }
        }
        let read = lock(&self.readings).iter().any(|r| match r {
            DocReading::Parsed { origin, .. }
            | DocReading::Unparsed { origin, .. }
            | DocReading::Unheld { origin, .. } => origin == at,
        });
        Ok((read || files.contains_key(at)).then(|| at.clone()))
    }

    /// A file that is no document at the directory or a parent of it.
    async fn dir_in_the_way(&self, dir: &RelPath) -> Result<Option<RelPath>, FakeError> {
        self.check()?;
        let files = lock(&self.files);
        let segments: Vec<&str> = dir.as_str().split('/').collect();
        Ok((1..=segments.len())
            .map(|end| path(&segments[..end].join("/")))
            .find(|at| files.contains_key(at)))
    }

    /// Keeps the file as the reading the fake's [`DocSource`] gives from then on.
    async fn create(
        &self,
        at: &RelPath,
        entries: &FormEntries,
        body: &str,
    ) -> Result<Creation, FakeError> {
        self.check()?;
        {
            let mut left = lock(&self.creates_before_failing);
            match *left {
                Some(0) => return Err(FakeError("the disk is full")),
                Some(n) => *left = Some(n - 1),
                None => {}
            }
        }
        if lock(&self.appear_before_create).contains(at) {
            return Ok(Creation::AlreadyThere);
        }
        let mut readings = lock(&self.readings);
        let there = readings.iter().any(|r| match r {
            DocReading::Parsed { origin, .. }
            | DocReading::Unparsed { origin, .. }
            | DocReading::Unheld { origin, .. } => origin == at,
        });
        if there {
            return Ok(Creation::AlreadyThere);
        }
        readings.push(DocReading::Parsed {
            origin: at.clone(),
            entries: entries.as_map().clone(),
            body: body.to_owned(),
        });
        lock(&self.made).insert(at.clone(), fake_text(entries, body));
        *lock(&self.created) += 1;
        Ok(Creation::Created)
    }
}

impl FileSync for FakeShelf {
    type Error = FakeError;

    /// Counts the call with its files, which must each be one the fake holds (a
    /// document's, another file, the declaration, or the file of a record it
    /// appended): what a run wrote, as the writers made it. Fails when a test said
    /// so, after counting.
    async fn persist(&self, files: &NonEmptyVec<RelPath>) -> Result<(), FakeError> {
        self.check()?;
        lock(&self.persisted).push(files.iter().cloned().collect());
        for at in files.iter() {
            let a_document = lock(&self.readings).iter().any(|r| match r {
                DocReading::Parsed { origin, .. }
                | DocReading::Unparsed { origin, .. }
                | DocReading::Unheld { origin, .. } => origin == at,
            });
            let the_declaration = *at == self.file() && lock(&self.declaration_file).is_some();
            let a_record = lock(&self.records).iter().any(|r| self.path_of(r) == *at);
            if !(a_document || the_declaration || a_record || lock(&self.files).contains_key(at)) {
                return Err(FakeError("put a file on disk that was never written"));
            }
        }
        match *lock(&self.persist_failing) {
            Some(why) => Err(FakeError(why)),
            None => Ok(()),
        }
    }

    /// Counts the call with its files, which must each be gone (no reading, no bytes):
    /// a removal put on disk. Fails when a test said so, after counting.
    async fn persist_gone(&self, files: &NonEmptyVec<RelPath>) -> Result<(), FakeError> {
        self.check()?;
        lock(&self.persisted_gone).push(files.iter().cloned().collect());
        for at in files.iter() {
            let there = lock(&self.readings).iter().any(|r| r.origin() == at)
                || lock(&self.files).contains_key(at);
            if there {
                return Err(FakeError("put the removal of a file that is there on disk"));
            }
        }
        match *lock(&self.persist_gone_failing) {
            Some(why) => Err(FakeError(why)),
            None => Ok(()),
        }
    }
}

/// A request's names of who judges: the actor `name`, and no one who ran the command.
pub(super) fn named(name: &str) -> super::AttributionAsk {
    super::AttributionAsk {
        actor: Some(Actor::new(name).unwrap()),
        ran_by: None,
    }
}

impl ActorSource for FakeShelf {
    type Error = FakeError;

    async fn actor(&self) -> Result<Actor, FakeError> {
        lock(&self.asks).0 += 1;
        self.actor.clone().ok_or(FakeError("no actor"))
    }

    async fn ran_by(&self) -> Result<Option<Actor>, FakeError> {
        lock(&self.asks).1 += 1;
        Ok(lock(&self.ran_by).clone())
    }
}

impl FakeShelf {
    /// From now on the port names `name` as who runs the command.
    pub(super) fn run_by(&self, name: &str) {
        *lock(&self.ran_by) = Some(Actor::new(name).unwrap());
    }

    /// How many times the port was asked for the actor, and for who ran the command.
    pub(super) fn names_asked(&self) -> (usize, usize) {
        *lock(&self.asks)
    }
}

impl FakeShelf {
    /// The bytes of an artifact at a side (`before`, or now when none): in `file`, the
    /// file at the path the name is; in another space, what [`FakeShelf::put_in`] put
    /// there now, and nothing before.
    fn bytes_of(&self, before: Option<&FakeBefore>, artifact: &ArtifactKey) -> Option<Vec<u8>> {
        if artifact.space() == &file_space() {
            let at = artifact.name().as_str().parse::<RelPath>().ok()?;
            match before {
                Some(before) => before.files.get(&at).cloned(),
                None => lock(&self.files).get(&at).cloned(),
            }
        } else if before.is_some() {
            None
        } else {
            lock(&self.elsewhere).get(artifact).cloned()
        }
    }

    /// The answer for one name at a side (`before`, or now when none), as an adapter
    /// of its space gives it under the version of its interpretation now: an address
    /// only now.
    fn answer(
        &self,
        before: Option<&FakeBefore>,
        artifact: &ArtifactKey,
        comparisons: &BTreeSet<Comparison>,
    ) -> ArtifactReading {
        let version = lock(&self.interpretations)
            .get(artifact.space())
            .copied()
            .unwrap_or(InterpretationVersion::FIRST);
        self.answer_under(before, artifact, comparisons, version)
    }

    /// The answer for one name at a side, as [`FakeShelf::answer`], under `version` of
    /// its space's interpretation: a space that reads by version
    /// ([`FakeShelf::read_by_version`]) hashes the bytes after a line of the version.
    fn answer_under(
        &self,
        before: Option<&FakeBefore>,
        artifact: &ArtifactKey,
        comparisons: &BTreeSet<Comparison>,
        version: InterpretationVersion,
    ) -> ArtifactReading {
        if let Some(why) = lock(&self.untellable).get(artifact) {
            return ArtifactReading::cannot_tell(why.clone());
        }
        if artifact.space() == &file_space() && artifact.name().as_str().parse::<RelPath>().is_err()
        {
            return ArtifactReading::not_a_name(reason("no path under the root"));
        }
        if let Some(why) = lock(&self.not_names).get(artifact) {
            return ArtifactReading::not_a_name(why.clone());
        }
        let by_version = lock(&self.read_by_version).contains(artifact.space());
        match self.bytes_of(before, artifact) {
            Some(bytes) => {
                let bytes = if by_version {
                    let mut framed = format!("v{version}\n").into_bytes();
                    framed.extend_from_slice(&bytes);
                    framed
                } else {
                    bytes
                };
                ArtifactReading::of_bytes(
                    &bytes,
                    comparisons,
                    (self.versioned && before.is_none()).then(|| fake_address(&bytes)),
                )
            }
            None => ArtifactReading::absent(),
        }
    }

    /// From now on `space` hashes what it reads with the version of its interpretation,
    /// and keeps the earlier versions `kept`.
    pub(super) fn read_by_version(&self, space: &Space, kept: &[InterpretationVersion]) {
        lock(&self.read_by_version).insert(space.clone());
        lock(&self.kept).insert(space.clone(), kept.iter().copied().collect());
    }

    /// How many times the readings under earlier versions were asked.
    pub(super) fn earlier_asked(&self) -> usize {
        *lock(&self.earlier_asked)
    }
}

impl EarlierSource for FakeShelf {
    type Error = FakeError;

    fn kept(&self) -> KeptInterpretations {
        let mut kept = KeptInterpretations::new();
        for (space, versions) in lock(&self.kept).iter() {
            if let Ok(versions) = NonEmptySet::from_set(versions.clone()) {
                kept.insert(space.clone(), versions);
            }
        }
        kept
    }

    async fn resolve_earlier(
        &self,
        side: Side,
        asks: &EarlierAsks,
        _: &VouchedSpaces,
    ) -> Result<Noticed<EarlierReadings>, FakeError> {
        *lock(&self.earlier_asked) += 1;
        if let Some(why) = *lock(&self.earlier_failing) {
            return Err(FakeError(why));
        }
        let before = self.before_at(side)?;
        let kept = self.kept();
        let mut readings = EarlierReadings::new();
        for (space, version, names) in asks.iter() {
            if !kept.keeps(space, version) {
                readings.insert(space.clone(), version, EarlierAnswer::NotKept);
                continue;
            }
            let read = names
                .iter()
                .map(|(name, comparisons)| {
                    let artifact = ArtifactKey::new(space.clone(), name.clone());
                    let reading =
                        self.answer_under(before.as_ref(), &artifact, comparisons, version);
                    (name.clone(), reading)
                })
                .collect();
            readings.insert(space.clone(), version, EarlierAnswer::Read(read));
        }
        Ok(Noticed::quiet(readings))
    }
}

impl ArtifactSource for FakeShelf {
    type Error = FakeError;

    fn spaces(&self) -> KnownSpaces {
        KnownSpaces::from(lock(&self.spaces).clone())
    }

    fn presets(&self) -> BuiltinPresets {
        BuiltinPresets::from([(
            PresetName::new("file").expect("a name"),
            PresetValues {
                space: Some("file".to_owned()),
                compare: Some("bytes".to_owned()),
                ignore: None,
                means: Some(Propagation::Depends),
            },
        )])
    }

    fn interpretations(&self) -> BTreeMap<Space, InterpretationVersion> {
        let set = lock(&self.interpretations).clone();
        lock(&self.spaces)
            .iter()
            .map(|space| {
                let version = set
                    .get(space)
                    .copied()
                    .unwrap_or(InterpretationVersion::FIRST);
                (space.clone(), version)
            })
            .collect()
    }

    async fn resolve(
        &self,
        side: Side,
        asks: &ArtifactAsks,
        _: &VouchedSpaces,
    ) -> Result<Noticed<ArtifactReadings>, FakeError> {
        let before = self.before_at(side)?;
        let nth = {
            let mut reads = lock(&self.artifact_reads);
            *reads += 1;
            *reads
        };
        lock(&self.asked).push(asks.clone());
        Ok(Noticed {
            answer: asks
                .iter()
                .map(|(space, name, comparisons)| {
                    let artifact = ArtifactKey::new(space.clone(), name.clone());
                    let reading = self.answer(before.as_ref(), &artifact, comparisons);
                    (space.clone(), name.clone(), reading)
                })
                .collect(),
            notice: lock(&self.resolve_told)
                .get(&nth)
                .cloned()
                .unwrap_or_default(),
        })
    }

    /// A name is under a prefix when the prefix is all of it or is followed by one of
    /// the boundaries set for its space ([`FakeShelf::set_boundaries`]); a space with
    /// none set takes no prefix. The fake looks for a text because its names have no
    /// grammar; an adapter never does.
    fn renamed(&self, asks: &PrefixAsks, of: &PrefixMove) -> Result<PrefixAnswers, FakeError> {
        self.check()?;
        let boundaries = lock(&self.boundaries);
        let mut answers = PrefixAnswers::new(of.clone());
        for (space, names) in asks.spaces() {
            let Some(edges) = boundaries.get(space) else {
                answers.answer(space.clone(), SpacePrefixes::NoPrefixes, BTreeMap::new());
                continue;
            };
            let renamed = names
                .iter()
                .map(|name| {
                    let under = name
                        .as_str()
                        .strip_prefix(of.from().as_str())
                        .filter(|rest| {
                            rest.is_empty() || edges.iter().any(|e| rest.starts_with(e))
                        });
                    let answer = match under {
                        None => Renamed::Outside,
                        Some(rest) => match ArtifactName::new(&format!("{}{rest}", of.to())) {
                            Ok(new) => Renamed::Under(new),
                            Err(problem) => Renamed::Unbuildable(reason(&problem.to_string())),
                        },
                    };
                    (name.clone(), answer)
                })
                .collect();
            answers.answer(space.clone(), SpacePrefixes::Answered, renamed);
        }
        Ok(answers)
    }

    async fn current(
        &self,
        side: Side,
        artifact: &ArtifactKey,
        _: &VouchedSpaces,
    ) -> Result<Option<Vec<u8>>, FakeError> {
        let before = self.before_at(side)?;
        Ok(self.bytes_of(before.as_ref(), artifact))
    }

    /// A space the fake was told to list ([`FakeShelf::list_names`]) reads every
    /// selection; the others name [`CannotList`], as the adapters that list nothing do.
    fn select(&self, space: &Space, _: &Selection) -> Result<SelectionCheck, FakeError> {
        self.check()?;
        Ok(match lock(&self.listings).contains_key(space) {
            true => SelectionCheck::Ok,
            false => CannotList::selection(),
        })
    }

    /// No space of the fake reads a word: it answers as the adapters that name
    /// [`VouchesNothing`] do.
    fn vouch(&self, _: &Space, vouched: &Vouched) -> Result<VouchCheck, FakeError> {
        self.check()?;
        Ok(VouchesNothing::answer(vouched))
    }

    /// The listing the fake was told to give for the space, whatever the selection
    /// (each ask is kept: [`FakeShelf::listed`]); [`CannotList`] for any other.
    async fn list(
        &self,
        side: Side,
        space: &Space,
        selection: &Selection,
        _: &VouchedSpaces,
    ) -> Result<Noticed<NameListing>, FakeError> {
        self.before_at(side)?;
        lock(&self.listed).push((space.clone(), selection.clone()));
        Ok(Noticed {
            answer: lock(&self.listings)
                .get(space)
                .cloned()
                .unwrap_or_else(CannotList::listing),
            notice: lock(&self.list_told)
                .get(space)
                .cloned()
                .unwrap_or_default(),
        })
    }

    /// A name of the space `file` lives in the path it writes, when it is one; every
    /// other name, of any space, cannot be placed. Each ask is counted
    /// ([`FakeShelf::places_count`]).
    async fn places(
        &self,
        side: Side,
        artifacts: &BTreeSet<ArtifactKey>,
    ) -> Result<BTreeMap<ArtifactKey, Placement>, FakeError> {
        self.before_at(side)?;
        *lock(&self.places_asked) += 1;
        Ok(artifacts
            .iter()
            .map(|artifact| {
                let path = (artifact.space().as_str() == "file")
                    .then(|| artifact.name().as_str().parse::<RelPath>().ok())
                    .flatten();
                let placement = match path {
                    Some(path) => Placement::Only(NonEmptySet::new(path, [])),
                    None => Placement::Unplaced(reason("the fake places no such name")),
                };
                (artifact.clone(), placement)
            })
            .collect())
    }
}

impl ContentStore for FakeShelf {
    type Error = FakeError;

    /// What was committed, for a document or a space the fake offers; nothing for
    /// any other space; what a test set ([`FakeShelf::answer_read_back`]) in their
    /// place.
    async fn read_back(
        &self,
        of: &ContentOf,
        address: &ContentAddress,
    ) -> Result<StoreAnswer<Vec<u8>>, FakeError> {
        self.check()?;
        if let Some(answer) = lock(&self.read_back_told).clone() {
            return Ok(answer);
        }
        if let Some(content) = lock(&self.kept_by).get(&(of.clone(), address.clone())) {
            return Ok(StoreAnswer::Found(content.clone()));
        }
        if let ContentOf::Artifact(space) = of
            && !lock(&self.spaces).contains(space)
        {
            return Ok(StoreAnswer::NotKept);
        }
        Ok(match lock(&self.committed).get(address).cloned() {
            Some(content) => StoreAnswer::Found(content),
            None => StoreAnswer::NotKept,
        })
    }
}

impl RevisionSource for FakeShelf {
    type Error = FakeError;

    async fn revision(&self) -> Result<Option<Revision>, FakeError> {
        *lock(&self.revision_asks) += 1;
        if let Some(why) = *lock(&self.revision_failing) {
            return Err(FakeError(why));
        }
        Ok(if self.versioned {
            lock(&self.revision).clone()
        } else {
            None
        })
    }
}

impl SharingSource for FakeShelf {
    type Error = FakeError;

    /// What a test said the version control answers, whatever the parts asked; counts
    /// each ask and keeps the parts it asked.
    async fn ignored(&self, parts: &[SharedPart]) -> Result<SharingReading, FakeError> {
        *lock(&self.sharing_asks) += 1;
        lock(&self.sharing_parts).push(parts.to_vec());
        lock(&self.sharing).clone().map_err(FakeError)
    }
}

impl ShelfSharing for FakeShelf {
    type Sharing = Self;

    fn sharing(&self) -> &Self {
        self
    }
}

impl ChangeDeclarations for FakeShelf {
    type Error = FakeError;

    /// What a test said the commits declare, whatever the key, or the failure it set.
    async fn declarations(&self, _key: &str) -> Result<Declarations, FakeError> {
        lock(&self.declarations).clone().map_err(FakeError)
    }
}

impl ShelfChange for FakeShelf {
    type Declarations = Self;

    fn declarations(&self) -> &Self {
        self
    }
}

impl CommitsRead for FakeCommits {
    type Error = FakeError;

    /// What a test set the map at `side` to read as; counts the call.
    async fn read(&self, side: Side) -> Result<CommitsReading, FakeError> {
        lock(&self.calls).push("commits.read");
        Ok(match side {
            Side::After => lock(&self.after).clone(),
            Side::Before => lock(&self.before).clone(),
        })
    }

    /// Whether a test set the directory of the ledger a link; counts the call.
    async fn ledger_linked(&self, _side: Side) -> Result<Linked, FakeError> {
        lock(&self.calls).push("commits.ledger_linked");
        Ok(*lock(&self.ledger_linked))
    }
}

impl ChangeWriters for FakeCommits {
    type Error = FakeError;

    /// What a test set, for every ask; keeps the asks of each call.
    async fn writers(&self, asks: &WriterAsks) -> Result<ChangeCommits, FakeError> {
        lock(&self.asked).push(asks.iter().cloned().collect());
        Ok(match lock(&self.writers).clone() {
            Ok(answer) => ChangeCommits::Read(asks.answered(|_| answer.clone())),
            Err(not) => ChangeCommits::NotCommits(not),
        })
    }
}

impl ShelfCommits for FakeShelf {
    type Commits = FakeCommits;
    type Writers = FakeCommits;

    fn commits(&self) -> &FakeCommits {
        &self.commits_port
    }

    fn writers(&self) -> &FakeCommits {
        &self.commits_port
    }
}

impl MoveSource for FakeShelf {
    type Error = FakeError;

    async fn suggest(
        &self,
        space: &Space,
        gone: &[GoneName],
    ) -> Result<Noticed<SpaceSuggestions>, FakeError> {
        self.check()?;
        lock(&self.suggest_asked).push((
            space.clone(),
            gone.iter().map(|g| g.name().clone()).collect(),
        ));
        Ok(Noticed {
            answer: lock(&self.move_answers)
                .get(space)
                .cloned()
                .unwrap_or_else(|| SpaceSuggestions::Suggested(BTreeMap::new())),
            notice: lock(&self.suggest_told)
                .get(space)
                .cloned()
                .unwrap_or_default(),
        })
    }
}

impl ShelfRead for FakeShelf {
    type Schemas = Self;
    type Docs = Self;
    type Ledger = Self;
    type Clock = Self;
    type Artifacts = Self;
    type Store = Self;
    type Moves = Self;
    type Earlier = Self;

    fn moves(&self) -> &Self {
        self
    }

    fn earlier(&self) -> &Self {
        self
    }

    fn artifacts(&self) -> &Self {
        self
    }
    fn store(&self) -> &Self {
        self
    }

    fn schemas(&self) -> &Self {
        self
    }
    fn docs(&self) -> &Self {
        self
    }
    fn ledger(&self) -> &Self {
        self
    }
    fn clock(&self) -> &Self {
        self
    }

    fn way(&self) -> ReadWay {
        ReadWay::new(reason("fake: one world after, and one before when set"))
    }
}

impl ShelfWrite for FakeShelf {
    type Append = Self;
    type Ids = Self;
    type Actor = Self;
    type Revisions = Self;
    type DocWriter = Self;
    type DocReplacer = Self;
    type DocRemover = Self;
    type DeclarationWriter = Self;
    type FileWriter = Self;
    type FileSyncer = Self;

    fn declaration_writer(&self) -> &Self {
        self
    }

    fn file_syncer(&self) -> &Self {
        self
    }

    fn file_writer(&self) -> &Self {
        self
    }

    fn revisions(&self) -> &Self {
        self
    }

    fn doc_replacer(&self) -> &Self {
        self
    }

    fn doc_remover(&self) -> &Self {
        self
    }

    fn doc_writer(&self) -> &Self {
        self
    }

    fn append(&self) -> &Self {
        self
    }
    fn ids(&self) -> &Self {
        self
    }
    fn actor_source(&self) -> &Self {
        self
    }
}
