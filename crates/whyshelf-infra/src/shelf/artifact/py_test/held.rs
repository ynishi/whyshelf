//! What a test of py-test holds beyond its own text (the page of the module of the
//! space, `py_test`, "What runs with a test"): the context of its own file, the classes
//! its class is built on, the fixtures it asks for (`fixture`), the `conftest.py` files
//! above it, and the modules of the test side the text held imports; read by the walk
//! ([`start`], [`resume`]) that the holding walk of one name (`test_held::hold`) runs to
//! its end.
//!
//! ```text
//!   the test found (its twins too) ──► the classes around it, inner first (its way)
//!     ├─ each class of the way: its order (C3) through its bases ──► fixture::mro
//!     ├─ the scopes of its fixtures: those classes, its module, each conftest.py up to
//!     │  the root, the modules the root's pytest_plugins names
//!     ├─ the fixtures it asks for, resolved in that order ──► fixture::resolve
//!     ├─ each file of the test side among them: its context (no other test, no fixture
//!     │  not asked for); a file not of the test side: the units held of it alone
//!     └─ each module of the test side the text held imports: its context, in turn
//!   a file held that cannot be read, a base or a module that cannot be told, a name
//!   that is no literal, the walk past its bound ──► cannot tell
//! ```
//!
//! A walk starts from where the test is ([`Anchor`]): its `def` in its own file, or a
//! class of its own file that takes it from its bases, or the class an import of its
//! module level, or of the body of a class on its way, binds, whose `def` is the first
//! one Python's order of that class finds; its own text is made of that `def`, and what
//! that `def` imports is read in the file it is in.
//!
//! Each pass starts again from the test with every file read so far, as the lineage of
//! the bases does: it asks only for files not read yet, so the order it asks in depends
//! only on the test's file and the files it reaches. What is held of each file is kept
//! by [`HeldParts`], and printed once, when the walk ends.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use whyshelf_core::domain::location::RelPath;
use whyshelf_core::domain::nonempty::NonEmptyVec;

use super::super::test_held::{HeldParts, KeptRanges, Side as TestSideOf, TestSide, TokenRange};
use super::super::test_listing::{Fetched, Reached, ReadFault, Step, Unsettle, WalkBound};
use super::fixture::{self, Asks, FixtureReach, Mro, Node, Scope};
use super::index::{
    Args, BaseRef, CallKind, ClassAt, Defines, Index, ModuleRef, Span, Taken, TakenFrom, Unit,
    UnitKind,
};
use super::lex::{Tk, lex};
use super::lineage::{self, BaseStep, BaseUntold};
use super::module::{self, Basedir, Dir, Located, ModuleKind, Probe, Unlocated};
use super::text;
use super::{Reading, Told, ToldFrom, Untellable};

/// The name of the files pytest reads the fixtures and hooks of a directory from.
const CONFTEST: &str = "conftest.py";

/// A Python file read and indexed: its source, how many tokens it lexes to, which of
/// them print nothing (the ends of lines, indents and dedents), and its index.
#[derive(Debug)]
pub(super) struct PyFile {
    source: String,
    tokens: usize,
    /// The tokens that print nothing, in order.
    blank: Vec<usize>,
    pub(super) index: Arc<Index>,
}

impl PyFile {
    /// The file at `path`, whose bytes are `bytes`, decoded and lexed as the test's own
    /// file is; or why it is no Python source read here.
    pub(super) fn read(path: &RelPath, bytes: &[u8]) -> Result<Self, Untellable> {
        let Ok(source) = std::str::from_utf8(bytes) else {
            return Err(Untellable::NotUtf8(path.clone()));
        };
        let tokens = lex(source).map_err(|fault| Untellable::of_lex(path, &fault))?;
        let blank = (0..tokens.len())
            .filter(|&i| {
                matches!(
                    tokens.kind(i),
                    Some(Tk::Newline | Tk::Indent | Tk::Dedent) | None
                )
            })
            .collect();
        Ok(Self {
            tokens: tokens.len(),
            blank,
            index: Arc::new(Index::of(&tokens)),
            source: source.to_owned(),
        })
    }

    /// The tokens of a unit's span, held to the tokens of the file.
    fn range(&self, span: Span) -> TokenRange {
        TokenRange {
            start: span.start.min(self.tokens),
            end: span.end.min(self.tokens),
        }
    }

    /// Whether any token of `ranges` prints some text.
    fn prints(&self, ranges: &[TokenRange]) -> bool {
        ranges.iter().any(|range| {
            let blank = self.blank.partition_point(|&i| i < range.end)
                - self.blank.partition_point(|&i| i < range.start);
            range.end.saturating_sub(range.start) > blank
        })
    }

    /// The tokens of `ranges`, printed by the rule of a frame (`text::of_ranges`). The
    /// file lexed when it was read, so it lexes again.
    fn print(&self, ranges: &[TokenRange]) -> String {
        match lex(&self.source) {
            Ok(tokens) => text::of_ranges(&tokens, ranges),
            Err(_) => String::new(),
        }
    }

    /// The own text of the test whose twins are at `spans` in this file, printed by the
    /// one printer of a test (`text::of`). The file lexed when it was read, so it lexes
    /// again.
    fn test_text(&self, spans: &[Span]) -> String {
        match lex(&self.source) {
            Ok(tokens) => text::of(&tokens, spans),
            Err(_) => String::new(),
        }
    }
}

/// What a path the walk asked for came to.
#[derive(Debug, Clone)]
pub(super) enum Got {
    /// A Python file, read and indexed.
    Py(Arc<PyFile>),
    /// A file there that is no Python source read here, and why.
    NotPy(Untellable),
    NoFile,
    Unread(ReadFault),
    PastBound(WalkBound),
}

impl Got {
    /// What it came to, as the judgement of a module needs it.
    fn probe(&self) -> Probe {
        match self {
            Self::Py(_) | Self::NotPy(_) => Probe::There,
            Self::NoFile => Probe::NoFile,
            Self::Unread(fault) => Probe::Unread(fault.clone()),
            Self::PastBound(bound) => Probe::PastBound(*bound),
        }
    }
}

/// Why a step of a pass stops: it needs files read first, or what the test holds
/// cannot be told.
#[derive(Debug)]
pub(super) enum Halt {
    Reads,
    Untold(Untellable),
}

/// What a step of a pass comes to.
pub(super) type Flow<T> = Result<T, Halt>;

/// The files of one pass, as read so far, and the paths it needs read: the one place a
/// pass reads a file, or a module of the project.
pub(super) struct Seen<'w> {
    own: &'w RelPath,
    own_file: &'w Arc<PyFile>,
    files: &'w HashMap<RelPath, Got>,
    needs: RefCell<Vec<RelPath>>,
    reading: Reading,
}

impl Seen<'_> {
    /// The test's own file.
    pub(super) fn own(&self) -> &RelPath {
        self.own
    }

    /// The version of the interpretation what the test holds is read under.
    pub(super) fn reading(&self) -> Reading {
        self.reading
    }

    /// What the path came to, none when it is not read yet.
    fn got(&self, path: &RelPath) -> Option<Got> {
        if path == self.own {
            return Some(Got::Py(Arc::clone(self.own_file)));
        }
        self.files.get(path).cloned()
    }

    /// A path the pass needs read.
    pub(super) fn need(&self, path: &RelPath) {
        let mut needs = self.needs.borrow_mut();
        if !needs.contains(path) {
            needs.push(path.clone());
        }
    }

    /// What the path came to, as the judgement of a module needs it; none when it is
    /// not read yet.
    pub(super) fn probe(&self, path: &RelPath) -> Option<Probe> {
        self.got(path).map(|got| got.probe())
    }

    /// The index of a file read, or why it is no module a base is read in; none when
    /// it is not read yet.
    pub(super) fn index(&self, path: &RelPath) -> Option<Result<Arc<Index>, BaseUntold>> {
        Some(match self.got(path)? {
            Got::Py(file) => Ok(Arc::clone(&file.index)),
            Got::NotPy(why) => Err(BaseUntold::Unread {
                path: path.clone(),
                why,
            }),
            Got::NoFile => Err(BaseUntold::NotInProject),
            Got::Unread(fault) => Err(BaseUntold::Unread {
                path: path.clone(),
                why: Untellable::of_fault(path, &fault),
            }),
            Got::PastBound(bound) => Err(BaseUntold::PastBound(bound)),
        })
    }

    /// The Python file at `path`: none when no file is there; a halt when it is not
    /// read yet, cannot be read, or is no Python source read here.
    pub(super) fn python(&self, path: &RelPath) -> Flow<Option<Arc<PyFile>>> {
        match self.got(path) {
            None => {
                self.need(path);
                Err(Halt::Reads)
            }
            Some(Got::Py(file)) => Ok(Some(file)),
            Some(Got::NoFile) => Ok(None),
            Some(Got::NotPy(why)) => Err(held(path, why.to_string())),
            Some(Got::Unread(fault)) => Err(held(path, unread_why(&fault))),
            Some(Got::PastBound(_)) => Err(Halt::Untold(Untellable::HeldPastBound {
                path: path.clone(),
            })),
        }
    }

    /// The Python file at `path`, which a module or a class was found in.
    pub(super) fn there(&self, path: &RelPath) -> Flow<Arc<PyFile>> {
        match self.python(path)? {
            Some(file) => Ok(file),
            None => Err(held(path, "no file is there now".to_owned())),
        }
    }

    /// The basedir of the test file: where an absolute module is looked for first.
    fn basedir(&self) -> Flow<Dir> {
        match module::basedir(self.own, |path| self.probe(path)) {
            Basedir::Found(dir) => Ok(dir),
            Basedir::Ask(path) => {
                self.need(&path);
                Err(Halt::Reads)
            }
            Basedir::Untold(why) => Err(unlocated(self.own, why)),
        }
    }

    /// The files the module `module`, imported by the file at `from`, may be: an
    /// absolute one under the basedir of the test file and the root, a relative one
    /// from `from`.
    fn candidates(&self, from: &RelPath, module: &ModuleRef) -> Flow<Vec<RelPath>> {
        let basedir = if module.dots > 0 {
            Dir::default()
        } else {
            self.basedir()?
        };
        module::candidates(from, &basedir, module).map_err(|why| unlocated(from, why))
    }

    /// The file a module whose candidates are `paths`, imported by the file at `from`,
    /// is, once each is read (`module::located`): none when it is no file of the
    /// project (outside, never held); a halt when it is more than one, above the root,
    /// or cannot be read.
    fn file_of(&self, from: &RelPath, paths: Vec<RelPath>) -> Flow<Option<RelPath>> {
        let mut probes = Vec::with_capacity(paths.len());
        let mut missing = false;
        for path in paths {
            match self.probe(&path) {
                Some(probe) => probes.push((path, probe)),
                None => {
                    self.need(&path);
                    missing = true;
                }
            }
        }
        if missing {
            return Err(Halt::Reads);
        }
        match module::located(&probes) {
            Located::File(path) => Ok(Some(path)),
            Located::Untold(Unlocated::NotInProject) => Ok(None),
            Located::Untold(why) => Err(unlocated(from, why)),
        }
    }

    /// The file of the project the module `module`, imported by the file at `from`, is
    /// ([`Seen::file_of`]).
    pub(super) fn module(&self, from: &RelPath, module: &ModuleRef) -> Flow<Option<RelPath>> {
        let paths = self.candidates(from, module)?;
        self.file_of(from, paths)
    }

    /// The same, for a module `pytest_plugins` of the root `conftest.py` at `from`
    /// names: absolute, under the root.
    fn plugin(&self, from: &RelPath, module: &ModuleRef) -> Flow<Option<RelPath>> {
        let paths = module::candidates(from, &Dir::default(), module)
            .map_err(|why| unlocated(from, why))?;
        self.file_of(from, paths)
    }

    /// The file of the test side the module `module`, imported by the file at `from`,
    /// is: none when none of the paths it may be that are of the test side is there,
    /// whatever else is (a module not of the test side is never held, so its paths are
    /// not read); else the module, as [`Seen::module`] finds it.
    pub(super) fn test_module(&self, from: &RelPath, module: &ModuleRef) -> Flow<Option<RelPath>> {
        let paths = self.candidates(from, module)?;
        let mut there = false;
        let mut missing = false;
        for path in paths.iter().filter(|path| self.test_side(path)) {
            match self.probe(path) {
                Some(Probe::NoFile) => {}
                Some(_) => there = true,
                None => {
                    self.need(path);
                    missing = true;
                }
            }
        }
        if missing {
            return Err(Halt::Reads);
        }
        if !there {
            return Ok(None);
        }
        Ok(self
            .file_of(from, paths)?
            .filter(|path| self.test_side(path)))
    }

    /// Whether the file at `path` is of the test side, for this test: the one rule
    /// (`TestSide::of`).
    pub(super) fn test_side(&self, path: &RelPath) -> bool {
        matches!(TestSide::of(path, self.own), TestSideOf::Test(_))
    }
}

/// Cannot tell what the test holds, for why the file at `path` cannot be read.
fn held(path: &RelPath, why: String) -> Halt {
    Halt::Untold(Untellable::Held {
        path: path.clone(),
        why,
    })
}

/// Why a module imported by the file at `from` is no one file of the project.
fn unlocated(from: &RelPath, why: Unlocated) -> Halt {
    match why {
        Unlocated::NotInProject => held(
            from,
            "it imports a module that is no file of the project".to_owned(),
        ),
        Unlocated::Ambiguous => held(
            from,
            "it imports a module that more than one file of the project may be".to_owned(),
        ),
        Unlocated::PastRoot => held(
            from,
            "it imports a module from above the root of the project".to_owned(),
        ),
        Unlocated::Unread { path, fault } => held(&path, unread_why(&fault)),
        Unlocated::PastBound(_) => Halt::Untold(Untellable::HeldPastBound { path: from.clone() }),
    }
}

/// Why a base of a class in the file at `path` cannot be told, as what a test holds.
pub(super) fn base_untold(path: &RelPath, why: BaseUntold) -> Halt {
    match why {
        BaseUntold::PastBound(_) => Halt::Untold(Untellable::HeldPastBound { path: path.clone() }),
        BaseUntold::Unread { path, why } => held(&path, why.to_string()),
        other => held(path, other.to_string()),
    }
}

/// The words of why a file held cannot be read.
fn unread_why(fault: &ReadFault) -> String {
    match fault {
        ReadFault::TooLarge { max } => format!("it is larger than {max} bytes, and is not read"),
        ReadFault::Gone => "it was there, and is not now".to_owned(),
        ReadFault::Outside => {
            "a symbolic link on its path leads outside the root of the project, or is broken"
                .to_owned()
        }
        ReadFault::Unreadable(why) => why.clone(),
        ReadFault::NotUtf8 => "it is not UTF-8".to_owned(),
        ReadFault::Stopped(why) => format!("its reading stopped: {why}"),
    }
}

/// A line and a column, as a reason says them.
fn place((line, column): (u32, u32)) -> String {
    format!("line {line}, column {column}")
}

/// Where a test is, as its walk starts from it.
#[derive(Debug, Clone)]
pub(super) enum Anchor {
    /// Its `def` in its own file: each twin, and its own text (the twins joined).
    Spans { spans: Vec<Span>, text: String },
    /// A test function a class of its own file takes from its bases, or that the class
    /// an import of its module level, or of the body of a class, binds takes: its `def`
    /// is the first in Python's order of that class (`fixture::mro`) whose level defines
    /// the name, and its own text is made of it. For an import, the class is the one the
    /// import binds, and the classes of its own file on its way are those around the
    /// import (none for one of the module level).
    Taken(Taken),
}

/// The `def` of a test, as a pass finds it: the file it is in, read, each twin, and its
/// own text.
struct Def {
    file: RelPath,
    py: Arc<PyFile>,
    spans: Vec<Span>,
    text: String,
}

/// The walk of what one test holds, pending: the test, and every file read so far.
pub(super) struct Walk {
    /// The test's own file.
    own: RelPath,
    /// Its own file, read and indexed.
    own_file: Arc<PyFile>,
    /// Where the test is.
    anchor: Anchor,
    /// What each path asked for came to.
    files: HashMap<RelPath, Got>,
    /// The version of the interpretation it is read under.
    reading: Reading,
}

impl Unsettle for Walk {
    type Answer = ToldFrom;

    /// A walk given up past its bound cannot tell what the test holds.
    fn unsettled(self) -> ToldFrom {
        ToldFrom::of(
            &self.own,
            Told::CannotTell(Untellable::HeldPastBound {
                path: self.own.clone(),
            }),
        )
    }
}

/// The first step of the walk of the test at `anchor` of the file at `own`, read as
/// `file`, under the interpretation `reading`.
pub(super) fn start(
    own: &RelPath,
    file: &Arc<PyFile>,
    anchor: Anchor,
    reading: Reading,
) -> Step<Walk> {
    Walk {
        own: own.clone(),
        own_file: Arc::clone(file),
        anchor,
        files: HashMap::new(),
        reading,
    }
    .step()
}

/// The same walk, once given what the paths it asked for came to: each file read is
/// lexed and indexed once for the walk.
pub(super) fn resume(mut walk: Walk, read: Reached) -> Step<Walk> {
    for (path, fetched) in read.0 {
        let got = match fetched {
            Fetched::Bytes(bytes) => match PyFile::read(&path, &bytes) {
                Ok(file) => Got::Py(Arc::new(file)),
                Err(why) => Got::NotPy(why),
            },
            Fetched::NoFile => Got::NoFile,
            Fetched::Unread(fault) => Got::Unread(fault),
            Fetched::PastBound(bound) => Got::PastBound(bound),
        };
        walk.files.insert(path, got);
    }
    walk.step()
}

impl Walk {
    /// One pass: what the test holds, printed; or the files it needs read first; or why
    /// it cannot be told.
    fn step(self) -> Step<Walk> {
        let seen = Seen {
            own: &self.own,
            own_file: &self.own_file,
            files: &self.files,
            needs: RefCell::new(Vec::new()),
            reading: self.reading,
        };
        let held = Pass {
            seen: &seen,
            anchor: &self.anchor,
        }
        .run();
        let needs = seen.needs.into_inner();
        match held {
            Ok((holds, own_text)) => Step::Done(holds.print(&self.own, &own_text)),
            Err(Halt::Untold(why)) => Step::Done(ToldFrom::of(&self.own, Told::CannotTell(why))),
            Err(Halt::Reads) => match NonEmptyVec::from_vec(needs) {
                Ok(paths) => Step::Reads {
                    paths,
                    pending: self,
                },
                // A pass that needs a file names it: never taken.
                Err(_) => Step::Done(self.unsettled()),
            },
        }
    }
}

/// How a file is held.
#[derive(Debug, Clone)]
enum Kept {
    /// As context (a file of the test side): every token but those `cut`, the units of
    /// other tests and of the fixtures the test does not ask for.
    Context(BTreeSet<TokenRange>),
    /// By the units held of it alone (a file not of the test side).
    Units(Vec<TokenRange>),
}

impl Kept {
    /// The tokens it keeps of a file of `tokens` tokens: apart, in order.
    fn ranges(&self, tokens: usize) -> Vec<TokenRange> {
        match self {
            Self::Context(cut) => KeptRanges::context(tokens, cut).ranges().to_vec(),
            Self::Units(units) => KeptRanges::units(units.iter().copied()).ranges().to_vec(),
        }
    }
}

/// What a test holds of each file once a pass ends.
struct Holds {
    files: BTreeMap<RelPath, (Arc<PyFile>, Kept)>,
}

impl Holds {
    /// The text: the test's own text alone when nothing that prints is held beyond it,
    /// else the frames; and the files it was read from (its own, and each whose tokens
    /// are printed).
    fn print(self, own: &RelPath, own_text: &str) -> ToldFrom {
        let mut parts = HeldParts::new(own.clone());
        let mut lexed: BTreeMap<RelPath, Arc<PyFile>> = BTreeMap::new();
        for (path, (file, kept)) in self.files {
            // A file of which no token that prints is held has no frame.
            if !file.prints(&kept.ranges(file.tokens)) {
                continue;
            }
            match kept {
                Kept::Context(cut) => parts.keep_context(&path, file.tokens, &cut),
                Kept::Units(units) => parts.keep_units(&path, units),
            }
            lexed.insert(path, file);
        }
        let mut files = BTreeSet::from([own.clone()]);
        let text = parts.print(own_text, |path, ranges| {
            files.insert(path.clone());
            match lexed.get(path) {
                Some(file) => file.print(ranges),
                // Each file whose tokens are kept is read first.
                None => String::new(),
            }
        });
        ToldFrom {
            told: Told::Text(text),
            files,
        }
    }
}

/// One pass over the test, with the files read so far.
struct Pass<'p, 'w> {
    seen: &'p Seen<'w>,
    anchor: &'p Anchor,
}

impl Pass<'_, '_> {
    /// What the test holds of each file, and its own text; or why the pass stops.
    fn run(&self) -> Flow<(Holds, String)> {
        let seen = self.seen;
        let own = seen.own().clone();
        let own_file = seen.there(&own)?;
        // The classes of its own file around the test, and the classes whose order is
        // read: those, or, for a test an import takes, the class it imports and then
        // the classes around the import.
        let (way, tops) = match self.anchor {
            Anchor::Spans { spans, .. } => {
                let way = way_of(&own_file.index, spans);
                let tops: Vec<(RelPath, ClassAt)> =
                    way.iter().map(|at| (own.clone(), *at)).collect();
                (way, tops)
            }
            Anchor::Taken(Taken {
                from: TakenFrom::Class(at),
                ..
            }) => {
                let way = way_of_class(&own_file.index, *at);
                let tops: Vec<(RelPath, ClassAt)> =
                    way.iter().map(|at| (own.clone(), *at)).collect();
                (way, tops)
            }
            // The class imported first, whose order the `def` is read from; then the
            // classes around the import, as the classes on the way of any test.
            Anchor::Taken(Taken {
                from:
                    TakenFrom::Import {
                        within,
                        module,
                        name,
                    },
                ..
            }) => {
                let way = within.map_or_else(Vec::new, |at| way_of_class(&own_file.index, at));
                let mut tops = vec![self.imported(&own, module, name)?];
                tops.extend(way.iter().map(|at| (own.clone(), *at)));
                (way, tops)
            }
        };
        // The order of each class of the way, the one around the test first.
        let mut orders: Vec<Vec<Node>> = Vec::with_capacity(tops.len());
        let mut pending = false;
        for (file, at) in &tops {
            match fixture::mro(seen, file, *at) {
                Mro::Order(order) => orders.push(order),
                Mro::Reads => pending = true,
                Mro::Untold(why) => return Err(Halt::Untold(why)),
            }
        }
        // Its module, then each `conftest.py` from its directory up to the root.
        let mut modules = vec![own.clone()];
        for path in conftests(&own) {
            if path == own {
                continue;
            }
            match seen.python(&path) {
                Ok(Some(_)) => modules.push(path),
                Ok(None) => {}
                Err(Halt::Reads) => pending = true,
                Err(untold) => return Err(untold),
            }
        }
        if pending {
            return Err(Halt::Reads);
        }
        let def = self.def(&own, &own_file, &orders)?;
        let plugins = self.plugins(&modules)?;
        // The scopes, nearest first: the classes, each in its order, then the modules.
        let mut classes: BTreeSet<(RelPath, ClassAt)> = BTreeSet::new();
        let mut scopes = Vec::new();
        for node in orders.iter().flatten() {
            let Node::Class { file, at } = node else {
                continue;
            };
            if !classes.insert((file.clone(), *at)) {
                continue;
            }
            let py = seen.there(file)?;
            if let Some(Unit {
                kind: UnitKind::Class { body, .. },
                ..
            }) = py.index.class_unit(*at)
            {
                scopes.push(Scope::Class {
                    file: file.clone(),
                    body: *body,
                });
            }
        }
        scopes.extend(modules.iter().chain(&plugins).cloned().map(Scope::Module));
        let asks = self.asks(&def, &own_file, &classes)?;
        let fixtures = match fixture::resolve(seen, &scopes, asks) {
            FixtureReach::Held(fixtures) => fixtures,
            FixtureReach::Reads => return Err(Halt::Reads),
            FixtureReach::Untold(why) => return Err(Halt::Untold(why)),
        };
        // The classes whose bodies are on the way of each file, and the fixtures held
        // of each: what is cut of a file depends on them alone.
        let mut ways: BTreeMap<RelPath, BTreeSet<ClassAt>> = BTreeMap::new();
        ways.entry(own.clone())
            .or_default()
            .extend(way.iter().copied());
        for (file, at) in &classes {
            ways.entry(file.clone()).or_default().insert(*at);
        }
        let mut asked: BTreeMap<RelPath, BTreeSet<(usize, usize)>> = BTreeMap::new();
        for fixture in &fixtures {
            asked
                .entry(fixture.file.clone())
                .or_default()
                .insert((fixture.level, fixture.unit));
        }
        let cut = |file: &PyFile, path: &RelPath| cut_of(file, ways.get(path), asked.get(path), 0);
        // Each file of the test side among them as context; of another, the units held.
        let mut holds: BTreeMap<RelPath, (Arc<PyFile>, Kept)> = BTreeMap::new();
        let context = std::iter::once(&own)
            .chain(
                modules
                    .iter()
                    .chain(&plugins)
                    .filter(|path| seen.test_side(path)),
            )
            .chain(
                classes
                    .iter()
                    .map(|(file, _)| file)
                    .filter(|path| seen.test_side(path)),
            )
            .chain(
                fixtures
                    .iter()
                    .map(|f| &f.file)
                    .filter(|path| seen.test_side(path)),
            );
        for path in context {
            if !holds.contains_key(path) {
                let py = seen.there(path)?;
                let kept = Kept::Context(cut(&py, path));
                holds.insert(path.clone(), (py, kept));
            }
        }
        let mut units: BTreeMap<RelPath, Vec<TokenRange>> = BTreeMap::new();
        for fixture in fixtures.iter().filter(|f| !seen.test_side(&f.file)) {
            let py = seen.there(&fixture.file)?;
            if let Some(unit) = py.index.units(fixture.level).get(fixture.unit) {
                units
                    .entry(fixture.file.clone())
                    .or_default()
                    .push(py.range(unit.span));
            }
        }
        for (file, at) in classes.iter().filter(|(file, _)| !seen.test_side(file)) {
            let py = seen.there(file)?;
            let ranges = class_ranges(&py, *at, ways.get(file), asked.get(file));
            units.entry(file.clone()).or_default().extend(ranges);
        }
        for (path, ranges) in units {
            let py = seen.there(&path)?;
            holds.insert(path, (py, Kept::Units(ranges)));
        }
        // What the text held imports, of the test side, in turn.
        let mut walk: Vec<RelPath> = holds.keys().cloned().collect();
        let mut pending = false;
        while let Some(path) = walk.pop() {
            let Some((py, kept)) = holds.get(&path) else {
                continue;
            };
            let mut ranges = kept.ranges(py.tokens);
            // The test's own `def`, in the file it is in, is read for its imports too.
            if path == def.file {
                ranges = KeptRanges::units(
                    ranges
                        .into_iter()
                        .chain(def.spans.iter().map(|span| def.py.range(*span))),
                )
                .ranges()
                .to_vec();
            }
            let py = Arc::clone(py);
            for module in self.imports(&path, &py.index, &ranges)? {
                let found = match module {
                    Ok(found) => found,
                    Err(Halt::Reads) => {
                        pending = true;
                        continue;
                    }
                    Err(untold) => return Err(untold),
                };
                if holds.contains_key(&found) {
                    continue;
                }
                match seen.there(&found) {
                    Ok(file) => {
                        let kept = Kept::Context(cut(&file, &found));
                        holds.insert(found.clone(), (file, kept));
                        walk.push(found);
                    }
                    Err(Halt::Reads) => pending = true,
                    Err(untold) => return Err(untold),
                }
            }
        }
        if pending {
            return Err(Halt::Reads);
        }
        Ok((Holds { files: holds }, def.text))
    }

    /// The `def` of the test: for one found in its own file, its spans and its text; for
    /// one a class takes from its bases, the first class of Python's order of that class
    /// (`orders`, the one of the class first; for an import, the class it binds, itself
    /// among them, the classes around the import after it) whose level binds the name:
    /// its test
    /// functions of the name (twins joined), or cannot be told where it binds the name
    /// otherwise, or where no class of the order binds it.
    fn def(&self, own: &RelPath, own_file: &Arc<PyFile>, orders: &[Vec<Node>]) -> Flow<Def> {
        let taken = match self.anchor {
            Anchor::Spans { spans, text } => {
                return Ok(Def {
                    file: own.clone(),
                    py: Arc::clone(own_file),
                    spans: spans.clone(),
                    text: text.clone(),
                });
            }
            Anchor::Taken(taken) => taken,
        };
        let function = taken.function.as_str();
        // A class of the test file first: its level binds no `def` of the name, as it was
        // found there by none. The class an import binds is its one base, read first;
        // the classes around the import are not in that order.
        let skip = match taken.from {
            TakenFrom::Class(_) => 1,
            TakenFrom::Import { .. } => 0,
        };
        for node in orders.first().into_iter().flatten().skip(skip) {
            let Node::Class { file, at } = node else {
                continue;
            };
            let py = self.seen.there(file)?;
            // A class of the order whose unit is not there cannot be read for the name: as
            // a base whose class is not there (`fixture::mro` refuses one already, so this
            // is a guard).
            let Some(UnitKind::Class { body, .. }) = py.index.class_unit(*at).map(|u| &u.kind)
            else {
                return Err(base_untold(file, BaseUntold::NotAClass));
            };
            match py.index.defines(*body, function) {
                Defines::Nothing => {}
                Defines::Tests(spans) => {
                    let text = py.test_text(&spans);
                    return Ok(Def {
                        file: file.clone(),
                        py,
                        spans,
                        text,
                    });
                }
                Defines::Otherwise => {
                    return Err(held(
                        file,
                        format!(
                            "the class `{}` binds `{function}` otherwise than by a test function",
                            py.index.class_name(*at)
                        ),
                    ));
                }
            }
        }
        Err(held(
            own,
            format!("no class it is built on binds `{function}`"),
        ))
    }

    /// The class of the project the name `name` of the module `module`, imported by the
    /// test's own file at `own`, is: followed as a base is (`lineage::base_step`), the
    /// one step of the reading of the bases that the lineage and the orders share. Any
    /// other end cannot be told (the lookup takes no test from such a name).
    fn imported(&self, own: &RelPath, module: &ModuleRef, name: &str) -> Flow<(RelPath, ClassAt)> {
        let seen = self.seen;
        let base = BaseRef::There {
            module: module.clone(),
            name: vec![name.to_owned()],
        };
        match lineage::base_step(
            own,
            own,
            &base,
            &|path: &RelPath| seen.probe(path),
            &|path: &RelPath| seen.index(path),
        ) {
            BaseStep::Class { file, at } => Ok((file, at)),
            BaseStep::Reads(paths) => {
                for path in &paths {
                    seen.need(path);
                }
                Err(Halt::Reads)
            }
            BaseStep::Untold(why) => Err(base_untold(own, why)),
            BaseStep::Trusted(_) | BaseStep::Inert | BaseStep::Outside(_) => Err(held(
                own,
                format!("the name `{name}` it imports is no class of the project"),
            )),
        }
    }

    /// The modules of the test side the tokens `ranges` of the file at `path` (indexed
    /// as `index`) import, each found or not yet: an `import`, a `from … import` (and,
    /// unless the module is a plain module of the test side, each name it takes as a
    /// module of it), and an
    /// `import_module` or `__import__` of a literal; one of no literal cannot be told.
    fn imports(
        &self,
        path: &RelPath,
        index: &Index,
        ranges: &[TokenRange],
    ) -> Flow<Vec<Flow<RelPath>>> {
        let seen = self.seen;
        let within = |at: usize| {
            ranges
                .iter()
                .any(|range| range.start <= at && at < range.end)
        };
        let mut out = Vec::new();
        let take = |found: Flow<Option<RelPath>>, out: &mut Vec<Flow<RelPath>>| match found {
            Ok(Some(file)) => out.push(Ok(file)),
            Ok(None) => {}
            Err(halt) => out.push(Err(halt)),
        };
        for call in index.calls() {
            if call.what != CallKind::ImportModule || !within(call.at) {
                continue;
            }
            match &call.args {
                Args::NotLiteral => {
                    return Err(Halt::Untold(Untellable::Dynamic {
                        path: path.clone(),
                        at: place(call.place),
                    }));
                }
                Args::Literal(names) => {
                    for name in names {
                        let module = module_of(name);
                        take(seen.test_module(path, &module), &mut out);
                    }
                }
            }
        }
        for import in index.imports() {
            if !within(import.at) {
                continue;
            }
            // A name taken may be a module of the package: looked at unless the module is
            // found as a module of the test side that is no package (or is not read
            // yet). A module not found may be a package not of the test side, or one
            // with no `__init__.py`: its names are looked at, at their paths of the test
            // side alone.
            let found = seen.test_module(path, &import.module);
            let names = match &found {
                Ok(Some(file)) => module::kind(file) == ModuleKind::Package,
                Ok(None) => true,
                Err(_) => false,
            };
            take(found, &mut out);
            if names {
                for name in &import.names {
                    let mut module = import.module.clone();
                    module.names.push(name.clone());
                    take(seen.test_module(path, &module), &mut out);
                }
            }
        }
        Ok(out)
    }

    /// The modules of the project `pytest_plugins` of the root `conftest.py` names, when
    /// it is among `modules`: a name that is no literal cannot be told.
    fn plugins(&self, modules: &[RelPath]) -> Flow<Vec<RelPath>> {
        let seen = self.seen;
        let Some(root) = modules.iter().find(|path| path.as_str() == CONFTEST) else {
            return Ok(Vec::new());
        };
        let py = seen.there(root)?;
        let mut out: Vec<RelPath> = Vec::new();
        let mut pending = false;
        for plugins in py.index.plugins() {
            let names = match &plugins.modules {
                Args::NotLiteral => {
                    return Err(Halt::Untold(Untellable::Dynamic {
                        path: root.clone(),
                        at: place(plugins.place),
                    }));
                }
                Args::Literal(names) => names,
            };
            for name in names {
                let found = seen
                    .plugin(root, &module_of(name))
                    .and_then(|found| match found {
                        Some(path) => seen.python(&path).map(|file| file.map(|_| path)),
                        None => Ok(None),
                    });
                match found {
                    Ok(Some(path)) => {
                        if !out.contains(&path) && !modules.contains(&path) {
                            out.push(path);
                        }
                    }
                    Ok(None) => {}
                    Err(Halt::Reads) => pending = true,
                    Err(untold) => return Err(untold),
                }
            }
        }
        if pending { Err(Halt::Reads) } else { Ok(out) }
    }

    /// What the test asks for: the parameters of each twin, and the literals of
    /// `usefixtures` and `getfixturevalue` in it; those of `usefixtures` on each class
    /// of its way and the classes they are built on, and in their `pytestmark`; and in
    /// the `pytestmark` of its module.
    fn asks(
        &self,
        def: &Def,
        own_file: &PyFile,
        classes: &BTreeSet<(RelPath, ClassAt)>,
    ) -> Flow<Asks> {
        let mut asks = Asks::default();
        for span in &def.spans {
            let index = &def.py.index;
            if let Some(UnitKind::Def { params, .. }) = test_unit(index, *span).map(|u| &u.kind) {
                asks.params(params);
            }
            asks.calls(index, def.py.range(*span));
        }
        let index = &own_file.index;
        for (file, at) in classes {
            let py = self.seen.there(file)?;
            let Some(unit) = py.index.class_unit(*at) else {
                continue;
            };
            asks.calls(
                &py.index,
                TokenRange {
                    start: unit.span.start,
                    end: unit.head_end,
                },
            );
            if let UnitKind::Class { body, .. } = unit.kind {
                for &(start, end) in py.index.marks(body) {
                    asks.calls(&py.index, TokenRange { start, end });
                }
            }
        }
        for &(start, end) in index.marks(0) {
            asks.calls(index, TokenRange { start, end });
        }
        Ok(asks)
    }
}

/// The module a literal of `import_module` or `__import__` names: the dots before it,
/// and its names.
fn module_of(name: &str) -> ModuleRef {
    let rest = name.trim_start_matches('.');
    ModuleRef {
        dots: name.len() - rest.len(),
        names: rest
            .split('.')
            .filter(|part| !part.is_empty())
            .map(str::to_owned)
            .collect(),
    }
}

/// The `conftest.py` files pytest reads for a test of the file at `own`: from its
/// directory up to the root, the nearest first.
fn conftests(own: &RelPath) -> Vec<RelPath> {
    let mut dirs: Vec<&str> = own.as_str().split('/').collect();
    dirs.pop();
    let mut out = Vec::new();
    loop {
        let path = if dirs.is_empty() {
            CONFTEST.to_owned()
        } else {
            format!("{}/{CONFTEST}", dirs.join("/"))
        };
        if let Ok(path) = path.parse::<RelPath>() {
            out.push(path);
        }
        if dirs.pop().is_none() {
            break;
        }
    }
    out
}

/// The unit of the test whose span is `span`.
fn test_unit(index: &Index, span: Span) -> Option<&Unit> {
    (0..index.levels())
        .flat_map(|level| index.units(level))
        .find(|unit| {
            matches!(unit.kind, UnitKind::Def { test: true, .. }) && unit.span.start == span.start
        })
}

/// The way of a test: the classes around each of its twins at `spans`, the one around
/// it first, every one up to the module level, each once.
fn way_of(index: &Index, spans: &[Span]) -> Vec<ClassAt> {
    let mut parent: HashMap<usize, (usize, ClassAt)> = HashMap::new();
    let mut level_of: HashMap<usize, usize> = HashMap::new();
    for level in 0..index.levels() {
        for unit in index.units(level) {
            match &unit.kind {
                UnitKind::Class { at, body } => {
                    parent.insert(*body, (level, *at));
                }
                UnitKind::Def { test: true, .. } => {
                    level_of.insert(unit.span.start, level);
                }
                UnitKind::Def { .. } => {}
            }
        }
    }
    let mut way = Vec::new();
    for span in spans {
        let mut at = level_of.get(&span.start).copied();
        while let Some(level) = at {
            let Some(&(up, class)) = parent.get(&level) else {
                break;
            };
            if !way.contains(&class) {
                way.push(class);
            }
            at = Some(up);
        }
    }
    way
}

/// The way of a test a class takes from its bases: that class, then the classes around
/// it, up to the module level.
fn way_of_class(index: &Index, class: ClassAt) -> Vec<ClassAt> {
    let mut parent: HashMap<usize, (usize, ClassAt)> = HashMap::new();
    let mut level_of: Option<usize> = None;
    for level in 0..index.levels() {
        for unit in index.units(level) {
            if let UnitKind::Class { at, body } = &unit.kind {
                parent.insert(*body, (level, *at));
                if *at == class {
                    level_of = Some(level);
                }
            }
        }
    }
    let mut way = vec![class];
    while let Some(level) = level_of {
        let Some(&(up, around)) = parent.get(&level) else {
            break;
        };
        way.push(around);
        level_of = Some(up);
    }
    way
}

/// What is cut of the file `file` read from `from` (a level) down: each test, each
/// fixture not held (`asked`, by level and place), each class off the way (`way`) that
/// is a test class, whole; a class on the way is read into, and a class off it that is
/// no test class is kept whole.
fn cut_of(
    file: &PyFile,
    way: Option<&BTreeSet<ClassAt>>,
    asked: Option<&BTreeSet<(usize, usize)>>,
    from: usize,
) -> BTreeSet<TokenRange> {
    let index = &file.index;
    let mut cut = BTreeSet::new();
    let mut levels = vec![from];
    while let Some(level) = levels.pop() {
        for (place, unit) in index.units(level).iter().enumerate() {
            let range = file.range(unit.span);
            match &unit.kind {
                UnitKind::Def { test: true, .. } => {
                    cut.insert(range);
                }
                UnitKind::Def {
                    fixture: Some(_), ..
                } if !asked.is_some_and(|asked| asked.contains(&(level, place))) => {
                    cut.insert(range);
                }
                UnitKind::Def { .. } => {}
                UnitKind::Class { at, body } => {
                    if way.is_some_and(|way| way.contains(at)) {
                        levels.push(*body);
                    } else if index.is_test_class(*at) {
                        cut.insert(range);
                    }
                }
            }
        }
    }
    cut
}

/// The tokens of the unit of the class at `at` of `file`, a class a class of the way is
/// built on, read into as one on the way: its header and its body, less what is cut of
/// it ([`cut_of`]).
fn class_ranges(
    file: &PyFile,
    at: ClassAt,
    way: Option<&BTreeSet<ClassAt>>,
    asked: Option<&BTreeSet<(usize, usize)>>,
) -> Vec<TokenRange> {
    let Some(unit) = file.index.class_unit(at) else {
        return Vec::new();
    };
    let UnitKind::Class { body, .. } = unit.kind else {
        return Vec::new();
    };
    let range = file.range(unit.span);
    let mut cut = cut_of(file, way, asked, body);
    cut.insert(TokenRange {
        start: 0,
        end: range.start,
    });
    KeptRanges::context(range.end, &cut).ranges().to_vec()
}

#[cfg(test)]
#[path = "held_tests.rs"]
mod tests;
