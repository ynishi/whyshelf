//! The one listing of the spaces of the names inside a file (`rust-test`, `py-test`,
//! the sections of a Markdown file): the files a selection takes, read within the
//! bounds, each walked for the tests or sections it holds, and the names, the parts and
//! the causes that come of them.
//!
//! This module owns every judgement of a listing that is not about a language:
//!
//! - the files taken ([`Lister::taken`]) and the endings of their path
//!   ([`Endings`](super::part::Endings));
//! - the bound of files, the bound of bytes in all and the bound of names;
//! - the reader of a listing ([`Sources`]): each file of the side read within the
//!   bounds ([`file::read_within`]), each module a walk asks for read once and kept,
//!   telling a file past the bytes the listing may still read from one too large for
//!   any file, and the one count of bytes in all, each file counted once;
//! - the asking of an adapter for other files ([`settle`]), each walk held to its own
//!   bounds ([`WalkBudget`]), a stage of it with a count of paths of its own to that one
//!   ([`Unsettle::own_fetches`]);
//! - a file gone since it was listed, outside the root, or unreadable;
//! - the UTF-8 decode, and the blocking thread ([`on_blocking`](super::on_blocking),
//!   the module's one rule for inputs over 1 MiB);
//! - the parts and the causes ([`file::listing`]).
//!
//! An adapter gives only what a text holds, as pure, synchronous functions of a text
//! and of the files it asks for, run on the blocking thread by the module's rule
//! ([`TestsOfText`]): the tests of a text, or the paths it needs read before it can
//! tell ([`Step`]), the same again once given what was read ([`Reached`]), what a walk
//! given up comes to ([`Unsettle`]), and its own words for a file that could not be
//! read. This module writes no why about a file; the one why it writes is the
//! listing's own, that it stops after the bytes it may read.
//!
//! The reader keeps what a module a walk asked for is (its bytes, no file, or why it
//! cannot be read), never what the bounds of a walk made of it, and no file taken
//! beyond its walk, so a walk's answer depends only on its
//! file and the files it reaches. The asking ends by itself: on a round that names no
//! path not yet given, or on any round after the bound of paths of a walk, every path
//! asked is given as past the bound and the adapter resumed once; if it still asks, its
//! own answer for a walk given up is taken.
//!
//! ```text
//!   list_tests(selection, endings, adapter)
//!     └─ the files taken ── for each ──► walk (private)
//!                                          ├─ PastBytes ────────────► the listing stops
//!                                          ├─ Unread(why) ──────────► a part, Unread
//!                                          ├─ Reads(paths) ─► Sources ─► resume ─► …
//!                                          └─ Read(FileTests)
//!                                               ├─ Whole(tests) ───► the names
//!                                               └─ MayHoldMore ────► the names, and a part
//! ```

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;
use std::num::NonZeroUsize;
use std::sync::Arc;

use whyshelf_core::app::shelf::Side;
use whyshelf_core::domain::error::ValueError;
use whyshelf_core::domain::location::RelPath;
use whyshelf_core::domain::nonempty::{NonBlank, NonEmptySet, NonEmptyVec, TextLiteral};
use whyshelf_core::domain::shelf::artifact::{
    ArtifactName, ListingPart, NameListing, PartRead, Selection, Unseen,
};
use whyshelf_core::domain::shelf::store::Noticed;

use super::super::state::{ProjectTree, StateError};
use super::file::{self, Bounded, Cause, FileSelection, Item, Lister, Take, Taken, Unit};
use super::part::Endings;

/// The words of a why that came out blank, which no adapter is to write.
const NO_WHY: TextLiteral = TextLiteral::new("the file cannot be walked");

/// The domain's reason of a text an adapter wrote: a blank one (a bug) is told in a
/// word of the listing's, never as an error of a pure function.
pub(super) fn said(why: String) -> NonBlank {
    NonBlank::new(why).unwrap_or_else(|_| NonBlank::from(NO_WHY))
}

/// What a pending walk answers when it is given up: pure, run on the blocking thread.
pub(super) trait Unsettle: Send + 'static {
    /// What the walk answers.
    type Answer: Send + 'static;

    /// The answer of the walk given up, with what it has read.
    fn unsettled(self) -> Self::Answer;

    /// The most paths the stage whose paths the walk now asks for may ask, where that
    /// stage has a count of its own; none where it spends the count of the walk.
    fn own_fetches(&self) -> Option<usize> {
        None
    }
}

/// One step of a walk: its answer, or the paths it needs read before it can tell,
/// with what it holds until they are.
pub(super) enum Step<P: Unsettle> {
    /// The answer.
    Done(P::Answer),
    /// The paths to read, and the walk pending.
    Reads {
        paths: NonEmptyVec<RelPath>,
        pending: P,
    },
}

/// What each path asked for came to, in the order asked.
pub(super) struct Reached(pub(super) Vec<(RelPath, Fetched)>);

/// What one path asked for by a walk came to.
#[derive(Debug, Clone)]
pub(super) enum Fetched {
    /// Its bytes.
    Bytes(Arc<[u8]>),
    /// No file is there.
    NoFile,
    /// It cannot be read, and why.
    Unread(ReadFault),
    /// It is not read: the walk is past one of its bounds.
    PastBound(WalkBound),
}

/// A bound of one walk that a path asked for is past.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WalkBound {
    /// More than `max` paths would be asked.
    Fetches { max: usize },
    /// More than `max` bytes of other files would be used.
    Bytes { max: u64 },
}

impl fmt::Display for WalkBound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Fetches { max } => write!(
                f,
                "the walk of the file would ask for more than {max} other files"
            ),
            Self::Bytes { max } => write!(
                f,
                "the walk of the file would read more than {max} bytes of other files"
            ),
        }
    }
}

/// The bounds of one walk of a file, as an adapter gives them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct WalkBounds {
    /// The most paths a walk asks for.
    pub(super) fetches: usize,
    /// The most bytes of other files a walk uses.
    pub(super) bytes: u64,
}

impl WalkBounds {
    /// No other file: the bounds of an adapter that asks for none.
    pub(super) const NONE: Self = Self {
        fetches: 0,
        bytes: 0,
    };
}

/// One count of paths of a walk, and of the rounds that asked for them.
struct Count {
    max: usize,
    left: usize,
    rounds: usize,
}

impl Count {
    fn of(max: usize) -> Self {
        Self {
            max,
            left: max,
            rounds: 0,
        }
    }

    /// The bound a path past this count is past.
    fn bound(&self) -> WalkBound {
        WalkBound::Fetches { max: self.max }
    }
}

/// What is left of the bounds of one walk of a file: the paths it has asked for, each
/// counted once, and the bytes of other files it has used, a file read for another
/// walk counted again. A stage with a count of its own ([`Unsettle::own_fetches`])
/// spends that one for its paths, and the one count of bytes.
pub(super) struct WalkBudget {
    bounds: WalkBounds,
    walk: Count,
    /// The count of the stage that has its own, once it asked.
    own: Option<Count>,
    /// Whether the round now asked is of that stage.
    on_own: bool,
    bytes_left: u64,
    asked: HashSet<RelPath>,
}

impl WalkBudget {
    /// The budget of a new walk, held to `bounds`.
    pub(super) fn new(bounds: WalkBounds) -> Self {
        Self {
            bounds,
            walk: Count::of(bounds.fetches),
            own: None,
            on_own: false,
            bytes_left: bounds.bytes,
            asked: HashSet::new(),
        }
    }

    /// Counts a round: of the stage with a count of its own of `own` paths, or of the
    /// walk where there is none.
    fn enter(&mut self, own: Option<usize>) {
        self.on_own = own.is_some();
        if let Some(max) = own {
            self.own.get_or_insert_with(|| Count::of(max));
        }
        let count = self.count();
        count.rounds = count.rounds.saturating_add(1);
    }

    /// The count the round now asked spends.
    fn count(&mut self) -> &mut Count {
        match &mut self.own {
            Some(own) if self.on_own => own,
            _ => &mut self.walk,
        }
    }

    /// Whether the walk has not asked for `path` yet.
    fn is_new(&self, path: &RelPath) -> bool {
        !self.asked.contains(path)
    }
}

/// What a file is, as read: the only values the reader keeps of a file.
#[derive(Debug, Clone)]
enum FileRead {
    Bytes(Arc<[u8]>),
    NoFile,
    Unread(ReadFault),
}

/// What the bytes read are held to: a listing's bytes in all, or nothing (an ask).
enum Budget {
    Listing(Total),
    Unbounded,
}

/// The one count of the bytes in all of a listing.
struct Total {
    max: u64,
    read: u64,
}

/// How many bytes a listing may still read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BytesLeft {
    /// At most these.
    AtMost(u64),
    /// As many as the bound of a file allows: an ask.
    Unbounded,
}

/// What a file the selection takes (or a name asks about) came to as read.
pub(super) enum TakenFile {
    /// Its bytes.
    Bytes(Arc<[u8]>),
    /// No file is there.
    NoFile,
    /// It cannot be read, and why.
    Unread(ReadFault),
    /// It is larger than the bytes the listing may still read.
    PastBytes,
}

/// A file would take the listing past the bytes it may read in all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PastListingBytes;

/// The reader of the files of one listing, or of one ask, at one side: each file read
/// within the bound of a file, each module a walk fetches read once and kept, and, for
/// a listing, the one count of the bytes in all, a file counted the first time it is
/// read.
pub(super) struct Sources<'a> {
    state: &'a ProjectTree,
    side: Side,
    max_file: u64,
    /// What each module fetched is: the only files whose bytes are kept.
    memo: HashMap<RelPath, FileRead>,
    /// The files whose bytes are counted already.
    counted: HashSet<RelPath>,
    budget: Budget,
}

impl<'a> Sources<'a> {
    /// The reader of a listing that reads at most `total_bytes` in all.
    pub(super) fn for_listing(
        state: &'a ProjectTree,
        side: Side,
        max_file: u64,
        total_bytes: u64,
    ) -> Self {
        Self {
            state,
            side,
            max_file,
            memo: HashMap::new(),
            counted: HashSet::new(),
            budget: Budget::Listing(Total {
                max: total_bytes,
                read: 0,
            }),
        }
    }

    /// The reader of an ask, which holds no bound of bytes in all.
    pub(super) fn for_ask(state: &'a ProjectTree, side: Side, max_file: u64) -> Self {
        Self {
            state,
            side,
            max_file,
            memo: HashMap::new(),
            counted: HashSet::new(),
            budget: Budget::Unbounded,
        }
    }

    /// How many bytes may still be read.
    pub(super) fn bytes_left(&self) -> BytesLeft {
        match &self.budget {
            Budget::Listing(total) => BytesLeft::AtMost(total.max.saturating_sub(total.read)),
            Budget::Unbounded => BytesLeft::Unbounded,
        }
    }

    /// How many bytes a listing has read; none for an ask.
    pub(super) fn bytes_read(&self) -> u64 {
        match &self.budget {
            Budget::Listing(total) => total.read,
            Budget::Unbounded => 0,
        }
    }

    /// The one place bytes read are counted.
    fn count(&mut self, read: u64) {
        match &mut self.budget {
            Budget::Listing(total) => total.read = total.read.saturating_add(read),
            Budget::Unbounded => {}
        }
    }

    /// The file at `path` as read from the side: within the bound of a file, and, the
    /// first time, within the bytes left and counted; a file counted before is read
    /// again within the bound of a file alone, and not counted again.
    async fn read_file(&mut self, path: &RelPath) -> Result<FileRead, PastListingBytes> {
        let max = self.max_file;
        let first = !self.counted.contains(path);
        let within = match (first, self.bytes_left()) {
            (true, BytesLeft::AtMost(left)) => max.min(left),
            (false, _) | (true, BytesLeft::Unbounded) => max,
        };
        Ok(
            match file::read_within(self.state, self.side, path, within).await {
                Ok(Bounded::Bytes(bytes)) => {
                    if first {
                        self.count(u64::try_from(bytes.len()).unwrap_or(u64::MAX));
                        self.counted.insert(path.clone());
                    }
                    FileRead::Bytes(Arc::from(bytes))
                }
                // Past what the listing may still read, and within what a file may be.
                Ok(Bounded::TooLarge) if within < max => return Err(PastListingBytes),
                Ok(Bounded::TooLarge) => FileRead::Unread(ReadFault::TooLarge { max }),
                Ok(Bounded::NoFile) => FileRead::NoFile,
                Ok(Bounded::Outside) => FileRead::Unread(ReadFault::Outside),
                Ok(Bounded::Untold(why)) => {
                    FileRead::Unread(ReadFault::Unreadable(why.as_str().to_owned()))
                }
                Err(e) => FileRead::Unread(ReadFault::Unreadable(e.to_string())),
            },
        )
    }

    /// A file the selection takes, or a name asks about, as read: its size is looked
    /// at before it is opened, so no file is read past the bytes left. Its bytes are
    /// not kept: a module a walk fetched is taken from the memo, any other file is
    /// read and dropped once walked.
    pub(super) async fn taken(&mut self, path: &RelPath) -> TakenFile {
        let read = match self.memo.get(path) {
            Some(known) => Ok(known.clone()),
            None => self.read_file(path).await,
        };
        match read {
            Ok(FileRead::Bytes(bytes)) => TakenFile::Bytes(bytes),
            Ok(FileRead::NoFile) => TakenFile::NoFile,
            Ok(FileRead::Unread(fault)) => TakenFile::Unread(fault),
            Err(PastListingBytes) => TakenFile::PastBytes,
        }
    }

    /// A path a walk asks for, held to the walk's bounds: past them it is not read,
    /// and that is told for this walk alone, never kept.
    async fn fetch(
        &mut self,
        path: &RelPath,
        budget: &mut WalkBudget,
    ) -> Result<Fetched, PastListingBytes> {
        if budget.is_new(path) {
            let count = budget.count();
            if count.left == 0 {
                return Ok(Fetched::PastBound(count.bound()));
            }
            count.left -= 1;
            budget.asked.insert(path.clone());
        }
        let read = match self.memo.get(path) {
            Some(known) => known.clone(),
            None => {
                let read = self.read_file(path).await?;
                self.memo.insert(path.clone(), read.clone());
                read
            }
        };
        Ok(match read {
            FileRead::Bytes(bytes) => {
                let len = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
                if len > budget.bytes_left {
                    Fetched::PastBound(WalkBound::Bytes {
                        max: budget.bounds.bytes,
                    })
                } else {
                    budget.bytes_left -= len;
                    Fetched::Bytes(bytes)
                }
            }
            FileRead::NoFile => Fetched::NoFile,
            FileRead::Unread(fault) => Fetched::Unread(fault),
        })
    }
}

/// What the asking of a walk came to: the adapter's answer, the listing past its bytes
/// in all, or the blocking thread stopped, and why.
pub(super) enum Settled<A> {
    Done(A),
    PastListingBytes,
    Stopped(String),
}

/// The asking and answering of one walk, from its `first` step: each round the paths
/// asked are read by `sources` within `budget`, and the walk resumed on the blocking
/// thread by the module's rule. It ends by itself: on a round that names no path not
/// yet given, or on any round after the walk's bound of paths (or after the bound of a
/// stage with a count of its own, its rounds counted apart), every path asked is
/// given as past the bound and the walk resumed once; if it still asks, the answer is
/// that of the walk given up ([`Unsettle::unsettled`]).
pub(super) async fn settle<P: Unsettle>(
    sources: &mut Sources<'_>,
    budget: &mut WalkBudget,
    first: Step<P>,
    resume: impl Fn(P, Reached) -> Step<P> + Clone + Send + 'static,
) -> Settled<P::Answer> {
    let mut step = first;
    loop {
        let (paths, pending) = match step {
            Step::Done(answer) => return Settled::Done(answer),
            Step::Reads { paths, pending } => (paths, pending),
        };
        budget.enter(pending.own_fetches());
        let new = paths.iter().any(|path| budget.is_new(path));
        let count = budget.count();
        let last = !new || count.rounds > count.max;
        let past = count.bound();
        let mut reached = Vec::with_capacity(paths.len());
        let mut len = 0usize;
        for path in paths.into_vec() {
            let fetched = if last {
                Fetched::PastBound(past)
            } else {
                match sources.fetch(&path, budget).await {
                    Ok(fetched) => fetched,
                    Err(PastListingBytes) => return Settled::PastListingBytes,
                }
            };
            if let Fetched::Bytes(bytes) = &fetched {
                len = len.saturating_add(bytes.len());
            }
            reached.push((path, fetched));
        }
        let again = resume.clone();
        step = match super::on_blocking(len, move || again(pending, Reached(reached))).await {
            Ok(step) => step,
            Err(why) => return Settled::Stopped(why),
        };
        if last {
            return match step {
                Step::Done(answer) => Settled::Done(answer),
                Step::Reads { pending, .. } => {
                    match super::on_blocking(len, move || pending.unsettled()).await {
                        Ok(answer) => Settled::Done(answer),
                        Err(why) => Settled::Stopped(why),
                    }
                }
            };
        }
    }
}

/// The tests one adapter of tests finds in the text of a file, and how it says why a
/// file is not listed whole. Pure: no I/O, no async, no state; each function runs on
/// the blocking thread by the module's rule.
pub(super) trait TestsOfText: Clone + Send + Sync + 'static {
    /// What a walk that asked for other files holds until they are read.
    type Pending: Unsettle<Answer = Result<FileTests, NonBlank>>;

    /// The tests of the file `path` whose text is `text`, or the adapter's whole why
    /// when the text cannot be walked (it does not lex, nests too deep); or the paths
    /// it needs read before it can tell.
    fn tests_of(&self, path: &RelPath, text: &str) -> Step<Self::Pending>;

    /// The same, once given what the paths asked for came to.
    fn resume(&self, pending: Self::Pending, read: Reached) -> Step<Self::Pending>;

    /// The adapter's words for a file that could not be read, so that its listing says
    /// what it says today.
    fn unread_why(&self, path: &RelPath, fault: &ReadFault) -> NonBlank;

    /// The bounds of one walk of a file.
    fn walk_bounds(&self) -> WalkBounds;

    /// What the adapter finds in a file: what a count of names that cannot be written
    /// is of in the reason of a listing.
    fn item(&self) -> Item;
}

/// No walk pending: what an adapter that needs no other file holds, which is nothing
/// (`rust-test`).
pub(super) enum Never {}

impl Unsettle for Never {
    type Answer = Result<FileTests, NonBlank>;

    fn unsettled(self) -> Self::Answer {
        match self {}
    }
}

/// The tests found in one text.
pub(super) enum FileTests {
    /// Every test of the file.
    Whole(Vec<ListedTest>),
    /// The tests found, and the adapter's whole why the file may hold more.
    MayHoldMore {
        found: Vec<ListedTest>,
        why: PartWhy,
    },
}

/// Why a file read may hold more tests than were found, as an adapter says it: the
/// sentence of the part ([`ListingPart::why`]), and every kind of what keeps the
/// others from being seen ([`Unseen`]). Each adapter makes it in one function, which
/// tells the kinds by the collection each reason was gathered in.
pub(super) struct PartWhy {
    /// Every kind of what keeps the file from being listed whole.
    pub(super) unseen: NonEmptySet<Unseen>,
    /// The sentence.
    pub(super) said: NonBlank,
}

/// One test found, as the listing counts it.
pub(super) enum ListedTest {
    /// A name of the space.
    Named(ArtifactName),
    /// A test whose name cannot be written as a name of the space: counted, not
    /// listed.
    Unwritable,
}

/// Why a file taken could not be read, as the shared reading tells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ReadFault {
    /// The file is larger than `max` bytes, the most a file may be.
    TooLarge { max: u64 },
    /// The listing saw the file, and no file is there now.
    Gone,
    /// A symbolic link on the path leads outside the root, or is broken.
    Outside,
    /// The file is there and cannot be read, and why.
    Unreadable(String),
    /// The file is not UTF-8.
    NotUtf8,
    /// The blocking thread stopped, and why.
    Stopped(String),
}

/// What reading and walking one file came to: private to this module.
enum FileWalk {
    /// The tests the text holds.
    Read(FileTests),
    /// The file is not listed whole, in the adapter's words.
    Unread(NonBlank),
    /// The file, or a file its walk asked for, is larger than the bytes the listing
    /// may still read.
    PastBytes,
}

/// The walker of the files of one listing: the one place a file is walked.
struct Reading<'a, T> {
    tests: &'a T,
}

impl<T: TestsOfText> Reading<'_, T> {
    /// What the file at `path` comes to, read by `sources`, and the files its walk
    /// asks for with it.
    async fn walk(&self, sources: &mut Sources<'_>, path: &RelPath) -> FileWalk {
        let fault = |fault: ReadFault| FileWalk::Unread(self.tests.unread_why(path, &fault));
        let bytes = match sources.taken(path).await {
            TakenFile::Bytes(bytes) => bytes,
            // The listing saw it there: what is not there now cannot be passed over.
            TakenFile::NoFile => return fault(ReadFault::Gone),
            TakenFile::Unread(why) => return fault(why),
            TakenFile::PastBytes => return FileWalk::PastBytes,
        };
        let (at, tests) = (path.clone(), self.tests.clone());
        let len = bytes.len();
        let first = super::on_blocking(len, move || match std::str::from_utf8(&bytes) {
            Ok(text) => Ok(tests.tests_of(&at, text)),
            Err(_) => Err(ReadFault::NotUtf8),
        })
        .await;
        let step = match first {
            Ok(Ok(step)) => step,
            Ok(Err(not)) => return fault(not),
            Err(why) => return fault(ReadFault::Stopped(why)),
        };
        let answer = match step {
            Step::Done(answer) => answer,
            reads @ Step::Reads { .. } => {
                let mut budget = WalkBudget::new(self.tests.walk_bounds());
                let tests = self.tests.clone();
                let resume = move |pending: T::Pending, read: Reached| tests.resume(pending, read);
                match settle(sources, &mut budget, reads, resume).await {
                    Settled::Done(answer) => answer,
                    Settled::PastListingBytes => return FileWalk::PastBytes,
                    Settled::Stopped(why) => return fault(ReadFault::Stopped(why)),
                }
            }
        };
        match answer {
            Ok(tests) => FileWalk::Read(tests),
            Err(why) => FileWalk::Unread(why),
        }
    }
}

/// The files a listing could not list whole: the one place a part of a listing is
/// made. Each is a part, the file whole in the space `file` ([`file::name_of`]), in
/// the order of the files. A file whose path is no name of the space `file` cannot be
/// a part, and is counted.
#[derive(Default)]
struct Unlisted {
    parts: Vec<ListingPart>,
    unnamed: usize,
}

impl Unlisted {
    /// The file at `path` is a part, for `why`, with `read` of it.
    fn add(&mut self, path: &RelPath, why: NonBlank, read: PartRead) {
        match file::name_of(path) {
            Some(key) => self.parts.push(ListingPart::new(key, why, read)),
            None => self.unnamed = self.unnamed.saturating_add(1),
        }
    }
}

/// The listing of the files `selection` takes at `side` whose path ends in one of
/// `endings`: the files are those the state lists, taken as the space `file` takes them; each is
/// read within the bounds and walked by `tests`; and the listing is all of them only
/// when nothing kept it from being so ([`file::listing`]). A selection that is none,
/// and a state that cannot list, give no listing, and no error; where Git cannot read
/// the repository to list the files, the listing says so with Git's words and the
/// refusal is told beside it ([`file::refused_listing`]).
pub(super) async fn list_tests<T, E>(
    lister: &Lister,
    state: &ProjectTree,
    side: Side,
    selection: &Selection,
    endings: Endings,
    tests: &T,
) -> Result<Noticed<NameListing>, E>
where
    T: TestsOfText,
    E: From<ValueError> + From<StateError>,
{
    let chosen = match FileSelection::read(selection) {
        Ok(chosen) => chosen,
        Err(not) => return Ok(Noticed::quiet(NameListing::CannotList(not.why().clone()))),
    };
    let takes = |path: &RelPath| {
        if endings.matches(path.as_str()) && chosen.takes(path.as_str()) {
            Take::Named(path.clone())
        } else {
            Take::Skip
        }
    };
    // The bound of names is of the tests listed, counted where their names are made
    // (below), not of the files.
    let (files, mut causes) = match lister.taken(side, takes, None).await? {
        Taken::CannotList(why) => return Ok(Noticed::quiet(NameListing::CannotList(why))),
        Taken::Refused(refusal) => return Ok(file::refused_listing(refusal)),
        Taken::All(files) => (files, Vec::new()),
        Taken::Some { found, short } => (
            found,
            short.into_vec().into_iter().map(Cause::from).collect(),
        ),
    };
    let limits = *lister.limits();
    let limit = limits.names;
    let reading = Reading { tests };
    // The one count of the bytes the listing reads, held to the bound of what one
    // listing reads.
    let mut sources = Sources::for_listing(state, side, lister.max_file(), limits.total_bytes);
    let mut found = BTreeSet::new();
    // The names listed, of the files listed whole and of the parts alike: the bound of
    // names is of all of them.
    let mut listed = 0usize;
    let mut unwritten = 0usize;
    let mut unlisted = Unlisted::default();
    'files: for (read_files, path) in files.iter().enumerate() {
        let stop = |read_bytes: u64| {
            Cause::Own(said(format!(
                "the listing stops after reading {read_files} file(s) of {read_bytes} bytes in all, the most one listing reads"
            )))
        };
        if read_files >= limits.files || sources.bytes_left() == BytesLeft::AtMost(0) {
            causes.push(stop(sources.bytes_read()));
            break;
        }
        let walked = reading.walk(&mut sources, path).await;
        let (listed_tests, may_hold_more) = match walked {
            FileWalk::PastBytes => {
                causes.push(stop(sources.bytes_read()));
                break;
            }
            FileWalk::Unread(why) => {
                unlisted.add(path, why, PartRead::Unread);
                continue;
            }
            FileWalk::Read(FileTests::Whole(tests)) => (tests, None),
            FileWalk::Read(FileTests::MayHoldMore { found, why }) => (found, Some(why)),
        };
        let mut here = BTreeSet::new();
        let mut past = false;
        for test in listed_tests {
            let ListedTest::Named(name) = test else {
                unwritten += 1;
                continue;
            };
            if found.contains(&name) || here.contains(&name) {
                continue;
            }
            if listed == limit {
                causes.push(Cause::PastNames { limit });
                past = true;
                break;
            }
            listed += 1;
            here.insert(name);
        }
        match may_hold_more {
            Some(PartWhy { unseen, said }) => unlisted.add(
                path,
                said,
                PartRead::Found {
                    names: here,
                    unseen,
                },
            ),
            None => found.extend(here),
        }
        if past {
            break 'files;
        }
    }
    if let Some(count) = NonZeroUsize::new(unwritten) {
        causes.push(Cause::Unnameable {
            count,
            of: Unit::Items(tests.item()),
        });
    }
    let Unlisted { parts, unnamed } = unlisted;
    if let Some(count) = NonZeroUsize::new(unnamed) {
        causes.push(Cause::Unnameable {
            count,
            of: Unit::Files,
        });
    }
    Ok(Noticed::quiet(file::listing(found, causes, parts)?))
}

#[cfg(test)]
#[path = "test_listing_tests.rs"]
mod tests;
