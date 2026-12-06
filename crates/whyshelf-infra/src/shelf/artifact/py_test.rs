//! The adapter of the space `py-test`: the tests of a project's Python source, by the
//! file they are in, the classes around them and their function, read from the source
//! without running any program.
//!
//! | what | what it does | with |
//! |---|---|---|
//! | [`PyTestSpace::resolve`] | reads each file named, by the rules of the space `file`, lexes it once with the lexer of this module, indexes its levels once, and finds each test named in the index; the text of a test is what is compared | [`file`](mod@file) |
//! | [`PyTestSpace::current`] | the text of a named test now | the same |
//! | [`presets`] | the preset `py-test`: the space, `compare = "bytes"`, `means = "depends"` | values |
//! | the listing | the tests of the `.py` files a selection takes, through the one listing of the spaces of tests | `test_listing` |
//!
//! ```text
//!   name ──<file>.py::<Class>::…::<function>?── no ──► not a name (why)
//!     │ yes
//!   the file, by the rules of the space `file`
//!     ├─ no file there ──► absent
//!     ├─ a link out of the root, too large, cannot be read, not UTF-8 ──► cannot tell
//!     └─ lexed once (this module's lexer, no recursion), nesting held to MAX_DEPTH
//!          ├─ does not lex, or nests too deep ──► cannot tell
//!          └─ indexed once: the module body, and the body of each class read as a test
//!             class, with the blocks of their compound statements
//!               ├─ found: the decorators, the `def` and the suite ──► there (its text)
//!               ├─ not found, and something on the way may make it ──► cannot tell
//!               └─ not found ──► absent
//! ```
//!
//! Resolving runs no program: it reads the file and lexes it. No test runner
//! (`pytest --collect-only`) is asked, since running one runs the project's code, its
//! `conftest.py` and its configuration.
//!
//! # The names of the space
//!
//! A name is `<file>::<segment>(::<segment>)*`:
//!
//! - `<file>` is everything before the first `::`: a path of the space `file`
//!   (relative to the root, `/` between parts, no empty, `.` or `..` part), ending in
//!   `.py`. A file whose path holds `::` cannot be named.
//! - Each segment is a Python identifier as written, read by the one lenient helper of
//!   the lexer (an ASCII letter or `_`, or any character beyond ASCII that is not
//!   white space, then the same and digits). A hard keyword is no segment; the soft
//!   keywords (`match`, `case`, `type`, `_`) are identifiers.
//! - The last segment is the function, and the segments before it are the classes it
//!   is in, outermost first: `tests/test_cart.py::TestCart::test_adds`.
//! - There is **no parameter id**: a segment with `[` is no name. The ids come from
//!   values at collection time and every case has the same source text, so the name of
//!   the function holds every case.
//!
//! A name is pytest's node id without its parameter part, when pytest's root
//! directory is the root of the project.
//!
//! # Positions
//!
//! A name holds no position in a file: it names a function whole.
//!
//! # Equal names
//!
//! Segments are compared code point by code point, as written. Python reads
//! identifiers through NFKC, so two spellings of one identifier that only NFKC makes
//! equal do not meet here. The path of the file is compared as the space `file`
//! compares one, case included. No name is rewritten into another.
//!
//! # One thing for a name
//!
//! Every `def` of the name on the levels searched (twins under two `if`s, say, or one
//! after another) is one test, their texts joined in the order of the file, one empty
//! line between.
//!
//! # Prefixes of the names
//!
//! `judge moved --prefix` moves every name under a prefix at once, and this adapter
//! says which names are under it and what each becomes
//! ([`NamePrefixes`]). A prefix is of one of two forms, and a text is of one only:
//!
//! - the parts of the path of a file, when the text has no `::` (`tests/test_cart.py`
//!   is the parts `tests` and `test_cart.py`; one `/` at its end is dropped): a name
//!   is under it when the parts of its file's path start with the prefix's;
//! - a file and the first segments of a path in it, `<file>.py::<segment>(::<segment>)*`:
//!   a name is under it when it is in that file and the segments of its path in it
//!   start with the prefix's.
//!
//! The same name under `to` is built of the parts as they were written: the parts of
//! `to`, then the rest of the name's. A `to` of the other form than `from`, one that
//! cannot be read, or a name built that is none (a file that is no `.py`, a name too
//! long) makes each name under `from` unbuildable, with why. A `from` of neither form
//! is no prefix of the space's names. The adapter looks for no text in a name.
//!
//! # Reading the file
//!
//! The file is read as the space `file` reads one ([`file`](mod@file)): its path is
//! compared as written, ASCII case included; a symbolic link on it is followed only
//! inside the root; and a file larger than [`MAX_FILE_BYTES`] is not read. It is
//! UTF-8, a mark of byte order at its start skipped; a coding cookie is not read.
//!
//! It is lexed once, in one loop with no recursion, into a flat list of tokens; no
//! expression is parsed, so no nesting can exhaust the stack. The lexer reads the line
//! ends `\n`, `\r\n` and `\r`, comments, continuation by backslash and by bracket,
//! `NEWLINE`, `INDENT` and `DEDENT` (a tab to the next multiple of eight; tabs and
//! spaces that disagree are a fault), strings with the prefixes `r u b br rb f fr rf t
//! tr rt`, single or triple quoted, f-strings and t-strings under PEP 701 (nested
//! quotes, nested f-strings, conversions, format specs with fields, `{{` and `}}`,
//! comments and line ends inside a field), numbers, identifiers, and operators by
//! longest match. Brackets, indents and fields of f-strings nest at most
//! [`MAX_DEPTH`] deep. Anything else is a fault, and the file cannot be told.
//!
//! # Finding the test
//!
//! It is pytest's **default** discovery, read statically, at interpretation 1:
//!
//! | pytest's default | py-test | why |
//! |---|---|---|
//! | `python_files = test_*.py *_test.py` | **not applied**: any `.py` file named or selected is read | the selection chooses the files, and applying the default would make a project with another configuration look to have no tests |
//! | `python_functions = test` (a prefix) | a `def` or `async def` whose name starts with [`TEST_PREFIX`] on a level | the default |
//! | `python_classes = Test` (a prefix) | a `class` whose name starts with [`CLASS_PREFIX`] on a level; its body is a level; classes nest | the default |
//! | a class with `__init__` or `__new__` is skipped | its own `def __init__` or `def __new__`, with no trusted `TestCase` base, makes it no test class: a name through it is absent | the default |
//! | `@staticmethod` and `@classmethod` methods are collected | a `test*` method stays a test under them | the default |
//! | `unittest.TestCase` subclasses are collected whatever their name | a class with a base of [`TRUSTED_BASES`] (`unittest.TestCase`, `unittest.IsolatedAsyncioTestCase`, or `TestCase` and `IsolatedAsyncioTestCase` bound by `from unittest import …`, on the module level) is a test class | a spelling alone is not trusted |
//! | `__test__ = False` | on a level, it makes nothing a test there; `True` changes nothing; any other value may make or unmake tests | it can be told when literal |
//!
//! A *level* is the module body or the body of a test class, together with the
//! blocks of its compound statements (`if`, `try`, `with`, `for`, `while`, `match`). The
//! body of a `def`, a `lambda` or a class that is not a test class is never part of a
//! level. A function decorated `@pytest.fixture` or `@fixture` is no test. Decorators
//! on a test are part of its text and change nothing else.
//!
//! The pytest configuration (`python_files`, `python_functions`, `python_classes`,
//! `testpaths`, `norecursedirs`, `confcutdir`, `rootdir`) is not read, in any of its
//! files: which one pytest picks depends on its command line and environment, so
//! "content only, of its sources" could not be kept. Reading it later is a decision of
//! its own, not a free change.
//!
//! # What may make a test
//!
//! When a test is not found, the answer is "cannot tell" rather than "absent" if a
//! level on the way holds (each looked at only on the levels where the test, or the
//! class sought, would be):
//!
//! - `from x import *`;
//! - a name that starts with `test` (where a function is sought) or `Test` (where a
//!   class is) bound otherwise than by `def` or `class`: an import, an assignment, a
//!   `for` target, `with … as`, `except … as`, a walrus;
//! - **a statement that calls or stores through a chain** (`f(…)`, `a.b[c](d)`,
//!   `a.b[c] = …`, `a.b += …`, `del a.b[c]`), unless the chain is harmless. A chain
//!   is harmless only when its first name is one of [`HARMLESS`] (`pytest`, `print`,
//!   `logging`, `warnings`, `sys`, `os`, `unittest`) **and** no link of it is one of
//!   [`HARMFUL_LINKS`] (`modules`, `__dict__`, `setattr`, `__setattr__`, `vars`,
//!   `globals`, `locals`, `exec`, `eval`), whether written as an attribute, a name
//!   called, or a subscript. So `sys.path.insert(0, d)` and `pytest.importorskip("x")`
//!   are harmless, and `sys.modules[__name__].__dict__["test_x"] = f`,
//!   `setattr(sys.modules[__name__], "test_y", f)`, `globals()["test_z"] = f` and
//!   `vars()[n] = f` may make tests;
//! - for a test class on the way: a base that is not trusted, a decorator on the class,
//!   a `metaclass=` keyword, a `__test__` that is no literal, or a chain store in its
//!   body. A base of `object` adds nothing, and is no such base; the bases of a generic
//!   class are read after its parameters (`class TestBox[T](Base):`).
//!
//! A class that is not a test class by name, with a base that is not trusted and
//! `test*` methods, may be one: a name through it is there when found and cannot be
//! told when not, and a listing makes its file a part, with the methods found listed
//! in the part.
//!
//! The reason names the first statement that may make the test with its line and
//! column, and how many more there are. Calls inside an expression (`x = f()`), inside
//! a function body, or in a decorator do not count: a helper that makes tests is seen
//! where it is called on a level, not where it is defined.
//!
//! # Listing the names of a selection
//!
//! A selection of this space is one of the space `file` (patterns over paths); the
//! `.py` files it takes are listed through the one listing of the spaces of tests
//! (`test_listing`), which reads each file within the bounds of a listing and makes
//! the parts and the reasons; this adapter says only what a text holds and its own
//! words for a file it cannot read.
//!
//! | case | the listing |
//! |---|---|
//! | every file taken lexes, and nothing may make a test | all the names |
//! | a file does not lex, is not UTF-8, is too large, nests too deep, cannot be read, or is gone since it was listed | the file is a part that is unread, with why |
//! | a file where something may make a test | the file is a part, with the names found in it and why |
//! | a test with a parameter | no effect: one name for each function |
//! | past the bounds of one listing (files, bytes in all, names) | some of the names, with why |
//! | a selection that is no pattern, or a state that cannot list | no listing |
//!
//! # What is compared
//!
//! The text of a test is its own text (interpretation 1): from the first decorator, or
//! the `def`, to the end of its suite. Each logical line is on a line of its own, its
//! tokens joined by one space after as many tabs as its block is deep below the `def`.
//! Comments, blank lines and the breaks of continued lines are gone, and literals are
//! kept exactly as written. The docstring (the first statement of the body, when it is
//! one string literal or plain string literals one after another) is left out. Twins
//! come in the order of the file, one empty line between.
//!
//! The text is what [`ArtifactReading::of_bytes`] hashes, so every comparison works
//! over it: `bytes` (the preset `py-test`) is every token; `lines` tells the same under
//! another hash; `presence` is only that the test is there. There is no address: the
//! text is made, not stored, so nothing is read back. The file is read up to
//! [`MAX_FILE_BYTES`] and lexed to [`MAX_DEPTH`].
//!
//! # The answers
//!
//! | answer | when |
//! |---|---|
//! | there | the test is found, with its text |
//! | absent | no file is there; or it is indexed, and has no class or test of the segments on the way, and nothing on the way may make one |
//! | cannot tell | a symbolic link on the path leaves the root or is broken; the file cannot be read, is too large, is not UTF-8, does not lex, or nests too deep; or the test is not found, and something on the way may make it |
//! | not a name | the text is not of the grammar above |
//!
//! # Where it reads
//!
//! The files under the root of the project, by the rules of the space `file` (through
//! a symbolic link only while it stays inside the root). It declares no build
//! directory, and runs no program.
//!
//! # What it stands on
//!
//! The file of tests a name names, read by the rules of the space `file`: a source,
//! read as it is. It reads nothing derived from it, so there is nothing to hold
//! against it.
//!
//! # Where a name lives
//!
//! A test lives, whole ([`Placement::Only`]), in the files the file its name writes
//! before `::` is read from, as the space `file` places that path: the path as written
//! when no link is on it, there or not; with links inside the root on its way, each
//! link entry and the name they lead to. A link that leaves the root or is broken, a
//! kind of file that cannot be told, and a text that is not of the grammar place it
//! nowhere ([`Placement::Unplaced`]), with the reason `resolve` gives.
//!
//! # Known limits
//!
//! - The text is the test alone. An edit of a fixture (`conftest.py`), a helper, an
//!   import, `setup_method`, or the class around a method leaves an approval of it
//!   fresh. Holding more is a decision of its own, for the spaces of tests together.
//! - Docstrings are left out of the text: an edit of one makes nothing stale.
//! - Parameter ids are not names; a parametrized test is named by its function.
//! - The configuration of pytest is not read (above): a project that collects other
//!   files, prefixes or classes has tests this space reads as it reads any other.
//! - Inheritance is not followed: a test a class takes from a base that is not
//!   trusted cannot be told, and a listing makes the file a part.
//! - Tests a helper makes are not followed into the helper: a test not found where a
//!   helper is called on the way cannot be told.
//! - The file is lexed, not parsed: one that lexes but is no valid program is read as
//!   far as its statements can be told. A character CPython refuses in an identifier
//!   lexes here.
//! - The file is read whether or not pytest collects it.
//! - Moves are not suggested: the adapter names [`CannotSuggest`].
//!
//! [`ArtifactReading::of_bytes`]: whyshelf_core::domain::shelf::artifact::ArtifactReading::of_bytes
//! [`NamePrefixes`]: whyshelf_core::app::shelf::NamePrefixes
//! [`CannotSuggest`]: whyshelf_core::app::shelf::CannotSuggest
//! [`Placement::Only`]: whyshelf_core::domain::shelf::placement::Placement::Only
//! [`Placement::Unplaced`]: whyshelf_core::domain::shelf::placement::Placement::Unplaced

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use whyshelf_core::app::shelf::{
    Answers, CannotSuggest, NameList, NamePlaces, NamePrefixes, NoReadBack, Side, SpaceAdapter,
};
use whyshelf_core::domain::error::ValueError;
use whyshelf_core::domain::location::RelPath;
use whyshelf_core::domain::nonempty::NonBlank;
use whyshelf_core::domain::shelf::artifact::{
    ArtifactName, ArtifactReading, Comparison, InterpretationVersion, NameListing, NotASelection,
    PrefixMove, Selection, SpaceAsks, SpacePrefixes, SpaceReadings, SpaceRenamed,
};
use whyshelf_core::domain::shelf::placement::Placement;
use whyshelf_core::domain::shelf::schema::{BuiltinPresets, PresetName, PresetValues, Propagation};
use whyshelf_core::domain::shelf::store::Noticed;

use super::super::state::ProjectTree;
use super::super::state::StateError;
use super::super::state::files::FileStates;
use super::file::{self, Bounded, FileSelection, Lister};
use super::test_listing::{FileTests, ListedTest, ReadFault, TestsOfText, list_tests, said};

mod index;
mod lex;
mod name;
mod text;

use index::{Found, Index, Makers};
use lex::lex;
use name::{TestName, Wanted};

/// The name of the space this adapter resolves names in.
pub const PY_TEST_SPACE: &str = "py-test";

/// The name of the built-in preset of links to Python tests.
pub const PY_TEST_PRESET: &str = "py-test";

/// The version of what this adapter extracts from the content of a name.
const INTERPRETATION: InterpretationVersion = InterpretationVersion::FIRST;

/// The most bytes of a file read: the largest file the space `file` reads when it
/// searches for moves.
pub const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;

/// The deepest brackets, indents and fields of f-strings the lexer reads; a file that
/// nests deeper cannot be told.
pub const MAX_DEPTH: usize = 128;

/// How many statements that may make a test a reason names, with their places.
pub const SHOWN: usize = 5;

/// The most characters of a statement a reason shows.
pub const MAKER_TEXT: usize = 80;

/// What the name of a test function starts with (pytest's default `python_functions`).
pub const TEST_PREFIX: &str = "test";

/// What the name of a test class starts with (pytest's default `python_classes`).
pub const CLASS_PREFIX: &str = "Test";

/// The bases that make a class a test case whatever its name, written with the
/// module: `unittest` bound by `import unittest` (or an alias of it). Bare, the same
/// two names bound by `from unittest import …` are trusted too.
pub const TRUSTED_BASES: &[&str] = &["unittest.TestCase", "unittest.IsolatedAsyncioTestCase"];

/// Whether `name` is the bare name (the part after the module) of one of
/// [`TRUSTED_BASES`].
fn is_trusted_bare(name: &str) -> bool {
    TRUSTED_BASES
        .iter()
        .any(|b| b.rsplit_once('.').is_some_and(|(_, n)| n == name))
}

/// The first names of a chain that make no test, when no link of it is one of
/// [`HARMFUL_LINKS`].
pub const HARMLESS: &[&str] = &[
    "pytest", "print", "logging", "warnings", "sys", "os", "unittest",
];

/// The names that make a chain harmful wherever they are in it: as an attribute, as a
/// name called, or as a subscript.
pub const HARMFUL_LINKS: &[&str] = &[
    "modules",
    "__dict__",
    "setattr",
    "__setattr__",
    "vars",
    "globals",
    "locals",
    "exec",
    "eval",
];

/// The built-in presets this adapter offers: `py-test`
/// (`space` [`PY_TEST_SPACE`], `compare = "bytes"`, `means = "depends"`): an edit of a
/// test makes the approvals that name it stale, one of another test in the file does
/// not, and a test that goes away breaks them. The one definition of the preset.
pub fn presets() -> BuiltinPresets {
    let values = PresetValues {
        space: Some(PY_TEST_SPACE.to_owned()),
        compare: Some("bytes".to_owned()),
        ignore: None,
        means: Some(Propagation::Depends),
    };
    match PresetName::new(PY_TEST_PRESET) {
        Ok(name) => BuiltinPresets::from([(name, values)]),
        // Not a name: no preset. The test of this module holds it to be one.
        Err(_) => BuiltinPresets::new(),
    }
}

/// Why the tests could not be resolved.
#[derive(Debug, thiserror::Error)]
pub enum PyTestError {
    /// The domain refused a reason this adapter gave (a bug if it ever happens: the
    /// reason is never blank).
    #[error("the domain refused a reason of the adapter")]
    Reason(#[from] ValueError),
    /// The state of the project could not be read at the side asked.
    #[error(transparent)]
    State(#[from] StateError),
}

/// The space [`PY_TEST_SPACE`]: it answers a move of a prefix, cannot suggest where a
/// test moved, keeps nothing by address, lists the tests of the files a selection
/// takes, and says where a test lives (the file it names).
impl SpaceAdapter for PyTestSpace {
    type Error = PyTestError;
    type Prefixes = Answers;
    type Suggest = CannotSuggest;
    type ReadBack = NoReadBack;
    type List = Answers;
    type Places = Answers;

    fn space(&self) -> &str {
        PY_TEST_SPACE
    }

    fn presets(&self) -> BuiltinPresets {
        presets()
    }

    fn interpretation(&self) -> InterpretationVersion {
        INTERPRETATION
    }

    /// Its readings make no address, so they tell nothing of the store.
    async fn resolve(
        &self,
        side: Side,
        asks: &SpaceAsks,
    ) -> Result<Noticed<SpaceReadings>, PyTestError> {
        self.resolve_at(side, asks).await.map(Noticed::quiet)
    }

    async fn current(
        &self,
        side: Side,
        name: &ArtifactName,
    ) -> Result<Option<Vec<u8>>, PyTestError> {
        self.current_at(side, name).await
    }
}

impl NamePrefixes for PyTestSpace {
    fn renamed(
        &self,
        names: &BTreeSet<ArtifactName>,
        of: &PrefixMove,
    ) -> Result<(SpacePrefixes, SpaceRenamed), PyTestError> {
        name::renamed(names, of).map_err(PyTestError::Reason)
    }
}

impl NameList for PyTestSpace {
    /// A selection is one of the space `file`: patterns over the paths of files.
    fn select(&self, selection: &Selection) -> Result<(), NotASelection> {
        FileSelection::read(selection).map(|_| ())
    }

    /// The tests of the `.py` files the selection takes at `side`: the module page,
    /// "Listing the names of a selection". Where Git cannot read the repository to
    /// list the files, its refusal is told beside the listing.
    async fn list(
        &self,
        side: Side,
        selection: &Selection,
    ) -> Result<Noticed<NameListing>, PyTestError> {
        self.state.reads(side)?;
        list_tests(&self.lister, &self.state, side, selection, ".py", &PyTexts).await
    }
}

impl NamePlaces for PyTestSpace {
    /// A test lives in the files of the file its name writes before `::`, whole: the
    /// module page, "Where a name lives".
    async fn places(
        &self,
        side: Side,
        names: &BTreeSet<ArtifactName>,
    ) -> Result<BTreeMap<ArtifactName, Placement>, PyTestError> {
        self.state.reads(side)?;
        let mut placed = BTreeMap::new();
        for name in names {
            let placement = match TestName::parse(name.as_str()) {
                Ok(test) => file::placed_only(&self.state, side, &test.file).await?,
                Err(why) => Placement::Unplaced(NonBlank::new(why.reason())?),
            };
            placed.insert(name.clone(), placement);
        }
        Ok(placed)
    }
}

/// Why a test cannot be told.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
enum Untellable {
    #[error(
        "a symbolic link on the path of {0} leads outside the root of the project, or is broken: nothing is read through it"
    )]
    Outside(RelPath),
    #[error("{path} is larger than {max} bytes, and is not read")]
    TooLarge { path: RelPath, max: u64 },
    #[error("{path} cannot be read: {why}")]
    Unreadable { path: RelPath, why: String },
    #[error("{0} is not UTF-8, so it is no Python source read here")]
    NotUtf8(RelPath),
    /// The file does not lex, or nests deeper than it is read: the lexer's own words.
    #[error("{0}")]
    NotLexed(String),
    #[error(
        "{path} has no such test as written, but {by} may make one{more}, and the file is read, not run"
    )]
    MayBeMade {
        path: RelPath,
        by: String,
        more: String,
    },
    #[error("the reading of {path} stopped: {why}")]
    Stopped { path: RelPath, why: String },
}

impl Untellable {
    /// Why the file at `path` does not lex.
    fn of_lex(path: &RelPath, fault: &lex::LexFault) -> Self {
        Self::NotLexed(fault.said(path))
    }

    /// Why a test of the file at `path` is not found, and may be made by `makers`.
    fn of_makers(path: &RelPath, makers: &Makers) -> Self {
        Self::MayBeMade {
            path: path.clone(),
            by: makers.first_said(),
            more: makers.and_more(),
        }
    }
}

/// What a name comes to in a file.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Told {
    Text(String),
    Absent,
    CannotTell(Untellable),
}

/// A name asked about, the comparisons asked of it, and what it wants.
type Asked<'a> = (&'a ArtifactName, &'a BTreeSet<Comparison>, Wanted);

/// The tests of the Python source of a project.
#[derive(Debug, Clone)]
pub struct PyTestSpace {
    /// The tree of the project the files are read from.
    state: ProjectTree,
    /// The files a selection takes, the bounds of a listing, and the most bytes of a
    /// file read ([`MAX_FILE_BYTES`]): one value for each, for the listing and the
    /// reading alike.
    lister: Lister,
}

impl PyTestSpace {
    /// The tests in the files under `root`, read at one side (the root as it is).
    pub fn new(root: PathBuf) -> Self {
        Self::on(ProjectTree::files(FileStates::new(root)))
    }

    /// The tests in the files of the project `state` reads.
    pub fn on(state: ProjectTree) -> Self {
        Self {
            lister: Lister::on(state.clone(), MAX_FILE_BYTES),
            state,
        }
    }

    /// The same, listing within `limits`.
    #[cfg(test)]
    fn with_limits(mut self, limits: super::file::ScanLimits) -> Self {
        self.lister = self.lister.with_limits(limits);
        self
    }

    /// The same, a file being read up to `max_file` bytes.
    #[cfg(test)]
    fn with_max_file(mut self, max_file: u64) -> Self {
        self.lister = self.lister.with_max_file(max_file);
        self
    }

    /// For each name, as the project is ([`Side::After`]): not a name, the hash of the
    /// test's text under each comparison asked, absent, or cannot tell (with why).
    /// Every name asked about has an answer; each file is read, lexed and indexed once.
    pub async fn resolve(&self, asks: &SpaceAsks) -> Result<SpaceReadings, PyTestError> {
        self.resolve_at(Side::After, asks).await
    }

    /// The text of a test as the project is ([`Side::After`], what is compared), or
    /// none when the name is none, or the test is not there or cannot be told.
    pub async fn current(&self, name: &ArtifactName) -> Result<Option<Vec<u8>>, PyTestError> {
        self.current_at(Side::After, name).await
    }

    /// [`resolve`](Self::resolve), at `side`.
    async fn resolve_at(&self, side: Side, asks: &SpaceAsks) -> Result<SpaceReadings, PyTestError> {
        self.state.reads(side)?;
        let mut readings = SpaceReadings::new();
        let mut by_file: BTreeMap<RelPath, Vec<Asked<'_>>> = BTreeMap::new();
        for (name, comparisons) in asks {
            let wanted = TestName::parse(name.as_str()).and_then(|t| {
                let wanted = t.wanted()?;
                Ok((t.file, wanted))
            });
            match wanted {
                Ok((file, wanted)) => {
                    by_file
                        .entry(file)
                        .or_default()
                        .push((name, comparisons, wanted))
                }
                Err(why) => {
                    readings.insert(
                        name.clone(),
                        ArtifactReading::not_a_name(NonBlank::new(why.reason())?),
                    );
                }
            }
        }
        for (path, tests) in by_file {
            let wanted: Vec<Wanted> = tests.iter().map(|(_, _, w)| w.clone()).collect();
            let found = self.find_in(side, &path, wanted).await;
            // The texts may be as large as the file: large ones are hashed on a
            // blocking thread.
            let asked: Vec<BTreeSet<Comparison>> =
                tests.iter().map(|(_, c, _)| (*c).clone()).collect();
            let len = found
                .iter()
                .map(|found| match found {
                    Told::Text(text) => text.len(),
                    Told::Absent | Told::CannotTell(_) => 0,
                })
                .sum();
            let told = super::on_blocking(len, move || {
                found
                    .into_iter()
                    .zip(asked)
                    .map(|(found, asked)| {
                        Ok(match found {
                            Told::Text(text) => {
                                ArtifactReading::of_bytes(text.as_bytes(), &asked, None)
                            }
                            Told::Absent => ArtifactReading::absent(),
                            Told::CannotTell(why) => {
                                ArtifactReading::cannot_tell(NonBlank::new(why.to_string())?)
                            }
                        })
                    })
                    .collect::<Result<Vec<_>, PyTestError>>()
            })
            .await;
            let told = match told {
                Ok(told) => told?,
                Err(why) => {
                    let why = Untellable::Stopped {
                        path: path.clone(),
                        why,
                    };
                    vec![ArtifactReading::cannot_tell(NonBlank::new(why.to_string())?); tests.len()]
                }
            };
            for ((name, _, _), reading) in tests.into_iter().zip(told) {
                readings.insert(name.clone(), reading);
            }
        }
        Ok(readings)
    }

    /// [`current`](Self::current), at `side`.
    async fn current_at(
        &self,
        side: Side,
        name: &ArtifactName,
    ) -> Result<Option<Vec<u8>>, PyTestError> {
        self.state.reads(side)?;
        let Ok(test) = TestName::parse(name.as_str()) else {
            return Ok(None);
        };
        let Ok(wanted) = test.wanted() else {
            return Ok(None);
        };
        let found = self.find_in(side, &test.file, vec![wanted]).await;
        Ok(match found.into_iter().next() {
            Some(Told::Text(text)) => Some(text.into_bytes()),
            Some(Told::Absent | Told::CannotTell(_)) | None => None,
        })
    }

    /// What each of `wanted` comes to in the file at `path`, in their order.
    async fn find_in(&self, side: Side, path: &RelPath, wanted: Vec<Wanted>) -> Vec<Told> {
        let every = |found: Told| vec![found; wanted.len()];
        let max = self.lister.max_file();
        let bytes = match file::read_within(&self.state, side, path, max).await {
            Ok(Bounded::Bytes(bytes)) => bytes,
            Ok(Bounded::NoFile) => return every(Told::Absent),
            Ok(Bounded::Outside) => {
                return every(Told::CannotTell(Untellable::Outside(path.clone())));
            }
            Ok(Bounded::TooLarge) => {
                return every(Told::CannotTell(Untellable::TooLarge {
                    path: path.clone(),
                    max,
                }));
            }
            Ok(Bounded::Untold(why)) => {
                return every(Told::CannotTell(Untellable::Unreadable {
                    path: path.clone(),
                    why: why.as_str().to_owned(),
                }));
            }
            Err(e) => {
                return every(Told::CannotTell(Untellable::Unreadable {
                    path: path.clone(),
                    why: e.to_string(),
                }));
            }
        };
        let count = wanted.len();
        let at = path.clone();
        // The file may be as large as the bound: it is lexed on a blocking thread
        // when it is over 1 MiB.
        let len = bytes.len();
        match super::on_blocking(len, move || look_up(&at, bytes, &wanted)).await {
            Ok(found) => found,
            Err(why) => vec![
                Told::CannotTell(Untellable::Stopped {
                    path: path.clone(),
                    why,
                });
                count
            ],
        }
    }
}

/// What each of `wanted` comes to in the file at `path` whose bytes are given: the
/// file is decoded, lexed and indexed once.
fn look_up(path: &RelPath, bytes: Vec<u8>, wanted: &[Wanted]) -> Vec<Told> {
    let every = |found: Told| vec![found; wanted.len()];
    let Ok(source) = String::from_utf8(bytes) else {
        return every(Told::CannotTell(Untellable::NotUtf8(path.clone())));
    };
    let tokens = match lex(&source) {
        Ok(tokens) => tokens,
        Err(fault) => return every(Told::CannotTell(Untellable::of_lex(path, &fault))),
    };
    let index = Index::of(&tokens);
    wanted
        .iter()
        .map(|wanted| match index.find(wanted) {
            Found::Text(spans) => Told::Text(text::of(&tokens, &spans)),
            Found::Absent => Told::Absent,
            Found::CannotTell(makers) => Told::CannotTell(Untellable::of_makers(path, &makers)),
        })
        .collect()
}

/// What the one listing of the spaces of tests ([`list_tests`]) asks of this adapter:
/// the tests of a text, and its words for a file it could not read. Pure.
#[derive(Debug, Clone, Copy)]
struct PyTexts;

impl TestsOfText for PyTexts {
    fn tests_of(&self, path: &RelPath, text: &str) -> Result<FileTests, NonBlank> {
        let tokens =
            lex(text).map_err(|fault| said(Untellable::of_lex(path, &fault).to_string()))?;
        let listed = Index::of(&tokens).tests();
        let found = listed
            .names
            .iter()
            .map(|segments| match TestName::of(path, segments) {
                Ok(name) => ListedTest::Named(name),
                Err(_) => ListedTest::Unwritable,
            })
            .collect();
        Ok(if listed.makers.is_empty() {
            FileTests::Whole(found)
        } else {
            FileTests::MayHoldMore {
                found,
                why: said(format!(
                    "{} may make a test{}, and the file is read, not run",
                    listed.makers.first_said(),
                    listed.makers.and_more()
                )),
            }
        })
    }

    fn unread_why(&self, path: &RelPath, fault: &ReadFault) -> NonBlank {
        let path = path.clone();
        let why = match fault {
            ReadFault::TooLarge { max } => Untellable::TooLarge { path, max: *max },
            ReadFault::Gone => Untellable::Unreadable {
                path,
                why: "no file is there now".to_owned(),
            },
            ReadFault::Outside => Untellable::Outside(path),
            ReadFault::Unreadable(why) => Untellable::Unreadable {
                path,
                why: why.clone(),
            },
            ReadFault::NotUtf8 => Untellable::NotUtf8(path),
            ReadFault::Stopped(why) => Untellable::Stopped {
                path,
                why: why.clone(),
            },
        };
        said(why.to_string())
    }
}

#[cfg(test)]
#[path = "py_test_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "py_test_list_tests.rs"]
mod list_tests_of_py;
