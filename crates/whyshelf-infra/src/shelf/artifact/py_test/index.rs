//! The index of the tests of one Python file: pytest's default discovery, read from
//! the tokens, once for the file, and the one place that tells what is a test, what
//! is a class, what is a level, and what may make a test.
//!
//! A *level* is the module body or the body of a class, together with the blocks of
//! its compound statements (`if`, `try`, `with`, `for`, `while`, `match`). The body of
//! a `def` is never part of a level, nor is the body of a class that is not read as a
//! test class; the body of a unittest test case is a level for its functions only, and
//! the classes on it are never entered.
//!
//! No expression is parsed and nothing recurses: the file is walked once, line by
//! line, with a stack of open blocks that the lexer bounds.
//!
//! What a name is told in three steps, each with one owner:
//!
//! ```text
//!   the bindings a level may hold (bound) ─► Index::held: a class, an import, one of several
//!     ─► what is known of the class (class::facts, through the lineage or the file alone)
//!     ─► which collector takes it, and what it collects (collect)
//!     ─► Index::find, Index::tests
//! ```
//!
//! Each level keeps a table of the names bound on it, private to the module `bound` and
//! read through [`Index::bindings`] as one value, whose methods are the readings of them.
//! What a name refers to ([`Index::name_ref`]) is read from it at a point of the module
//! level's code: where the header of the outermost class around runs, for a base, and
//! when the code ends, for a name pytest collects or another module imports. A base of
//! `unittest` trusted by the rule of the module page is trusted whatever else binds its
//! name; a base whose name the body of the class just around it binds is not followed.
//!
//! What a level collects under a name ([`Index::held`]) is the one class or import it
//! holds when its code ends. One that may be held beside another binding, and an import
//! in a block of its level, is never entered: where one of them would give a test, it is a
//! statement that may make one, else it is nothing. An import is read as the class pytest
//! collects under the name it binds, `class local(module.name): pass`, with the import
//! statement as its header.
//!
//! What is known of a class with a base that is not trusted is told by the lineage
//! ([`Lineages`]); of any other, by its file alone. Before the lineage is walked, such a
//! class is read as it is without its bases ([`Without`]), its header a statement that may
//! make a test. Whether a class is a test class for the texts other tests hold
//! ([`Index::is_test_class`]) is told by that alone, and reads no base, no binding after
//! the class and no `__test__ = True`: else an edit of it would make them stale.
//!
//! Which questions the lineage is asked is told here too: the classes and the imports the
//! file alone tells ([`Index::traced`], [`Index::unnamed`], [`Index::imports_traced`],
//! [`Index::class_imports_traced`]), and those the answers open ([`Index::asks`]).
//!
//! The scan keeps these records of bindings apart from the table, and their readers
//! read them outside the entry:
//!
//! - each `from module import name [as local]` of a level, as `(local, module, name)`
//!   in the order of the file ([`Index::imported`]): read here for the order of the file
//!   across names, which the table does not keep (each name is then read through the
//!   entry); and by `fixture`, which follows every such import to the fixtures it may
//!   offer, whichever binding the level holds;
//! - the module of each `from … import *` of a level ([`Index::stars`]): read by
//!   `fixture`, for the same lookup; the table keeps only that there is one;
//! - what the bindings of a level's own `__test__` give, as they keep the value of a
//!   literal and `del __test__`, which the table does not;
//! - the imports of `unittest` on the module level: read by the trusted check of
//!   `name_ref`, which asks nothing of which binding the level holds.
//!
//! For what a test holds (`held`), each level also keeps its units ([`Unit`]: each `def`
//! and `class` on it, whole, with what its decorators say), its `pytestmark` statements
//! and its `from … import *`; and the file keeps, wherever they are, its `import`
//! statements ([`ImportAt`]), the calls whose literal arguments name fixtures or modules
//! ([`Called`]), and its `pytest_plugins` ([`Plugins`]). For a file loaded beside a test
//! file (`around`), it keeps the first statement that may set the `__test__` of a class of
//! another file ([`Index::switches`]).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use whyshelf_core::domain::location::RelPath;

use super::around::AroundWhy;
use super::class::{
    self, Base as BuiltOn, ClassFacts, Ctor, DefAt, Facts, Member, NestedAt, Own, OwnFacts, Sets,
    TestValue,
};
use super::collect::{self, Answers, Collector, Items, RunTest, Why};
use super::lex::{Tk, Tokens};
use super::lineage::{BaseUntold, Lineages};
use super::module::ModuleKind;
use super::name::{Ident, KEYWORDS, Wanted};
use super::{
    CLASS_PREFIX, HARMFUL_LINKS, HARMLESS, MAKER_TEXT, MAX_BASE_HOPS, RUN_TEST, Reading, SHOWN,
    TEST_PREFIX, is_trusted_bare, trusted_of,
};

mod bound;
mod given;

pub(super) use bound::{Place, Point};
pub(super) use given::{Given, Returned};

use bound::{Bound, BoundAs, BoundNames, Value};

/// A span of tokens of a file: from the first decorator (or the `def`) of a test to
/// the end of its suite. `end` is not part of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Span {
    pub(super) start: usize,
    pub(super) end: usize,
}

/// A statement that may make a test the index cannot see: where it starts (line and
/// column from 1, the column in characters) and its tokens as written, cut to
/// [`MAKER_TEXT`] characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Maker {
    pub(super) line: u32,
    pub(super) column: u32,
    pub(super) text: String,
}

/// The statements that may make a test: the first [`SHOWN`], and how many more; the
/// first header of a class kept a maker for what is known of it, with why; and the first
/// import, or header of a class, kept one as it binds its name only in a block of its
/// level, or beside another binding of it ([`Index::held`]), with whether it is a class.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Makers {
    pub(super) first: Vec<Maker>,
    pub(super) more: usize,
    base: Option<BaseWhy>,
    bound: Option<BoundWhy>,
}

/// The header of a class kept a maker for what is known of it, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
struct BaseWhy {
    header: Maker,
    why: Why,
}

/// An import, or the header of a class, kept a maker as it binds its name only in a block
/// of its level, or beside another binding of it; and whether it is a class.
#[derive(Debug, Clone, PartialEq, Eq)]
struct BoundWhy {
    maker: Maker,
    class: bool,
}

impl Makers {
    fn add(&mut self, maker: Maker) {
        if self.first.len() < SHOWN {
            self.first.push(maker);
        } else {
            self.more = self.more.saturating_add(1);
        }
    }

    /// The same as [`Makers::add`], cloning `maker` only when it is shown.
    fn add_ref(&mut self, maker: &Maker) {
        if self.first.len() < SHOWN {
            self.first.push(maker.clone());
        } else {
            self.more = self.more.saturating_add(1);
        }
    }

    /// `n` more, none of them shown: each comes after the first [`SHOWN`].
    fn count(&mut self, n: usize) {
        self.more = self.more.saturating_add(n);
    }

    /// The header of a class, kept a maker for `why`.
    fn add_base(&mut self, header: Maker, why: Why) {
        if self.base.is_none() {
            self.base = Some(BaseWhy {
                header: header.clone(),
                why,
            });
        }
        self.add(header);
    }

    /// The header `header` of a class, or the import read as one, where `why` keeps it a
    /// statement that may make a test. One kept only as its bases are not read yet says no
    /// why.
    fn keep_for(&mut self, header: &Maker, why: Option<&Why>) {
        match why {
            None => {}
            Some(Why::NotRead) => self.add_ref(header),
            Some(why) => self.add_base(header.clone(), why.clone()),
        }
    }

    /// Why the import `import`, counted already by the name it binds, may make a test, where
    /// a file loaded beside the test file may set its switch: said when it is the first
    /// maker. Any other why of such an import is not said.
    fn explain_around(&mut self, import: &Maker, why: Option<&Why>) {
        if let Some(why @ Why::Around(_)) = why
            && self.first.first() == Some(import)
            && self.first_base().is_none()
        {
            self.base = Some(BaseWhy {
                header: import.clone(),
                why: why.clone(),
            });
        }
    }

    /// What binds the [`RUN_TEST`] unittest runs in the class of the header `header`: the
    /// first binding of its own level (`own`), or its header, with why.
    fn keep_run(&mut self, header: &Maker, own: Option<&Maker>, run: Option<&RunTest>) {
        match (run, own) {
            (None, _) => {}
            (Some(RunTest::Own), Some(own)) => self.add_ref(own),
            (Some(RunTest::Own), None) => self.add_ref(header),
            (Some(RunTest::Bases(why)), _) => self.add_base(header.clone(), why.clone()),
        }
    }

    /// An import kept a maker as it binds its name only in a block of its level, or
    /// beside another import of it.
    fn add_bound(&mut self, import: Maker) {
        self.add_bound_as(import, false);
    }

    /// The header of a class kept a maker as it binds its name beside another binding of
    /// it, either of which its level may hold when its code ends.
    fn add_bound_class(&mut self, header: Maker) {
        self.add_bound_as(header, true);
    }

    fn add_bound_as(&mut self, maker: Maker, class: bool) {
        if self.bound.is_none() {
            self.bound = Some(BoundWhy {
                maker: maker.clone(),
                class,
            });
        }
        self.add(maker);
    }

    fn absorb(&mut self, other: &Makers) {
        for maker in &other.first {
            self.add(maker.clone());
        }
        self.more = self.more.saturating_add(other.more);
        if self.base.is_none() {
            self.base = other.base.clone();
        }
        if self.bound.is_none() {
            self.bound = other.bound.clone();
        }
    }

    /// Whether the first maker is an import, or the header of a class, kept one as it
    /// binds its name only in a block of its level, or beside another binding of it.
    pub(super) fn first_bound(&self) -> bool {
        self.first_bound_why().is_some()
    }

    /// Whether the first maker is kept one as [`Makers::first_bound`] says, and is the
    /// header of a class.
    pub(super) fn first_bound_class(&self) -> bool {
        self.first_bound_why().is_some_and(|bound| bound.class)
    }

    fn first_bound_why(&self) -> Option<&BoundWhy> {
        match (&self.bound, self.first.first()) {
            (Some(bound), Some(first)) if bound.maker == *first => Some(bound),
            _ => None,
        }
    }

    /// Why the first maker is one, when it is the header of a class kept for what is known
    /// of it.
    pub(super) fn first_base(&self) -> Option<&Why> {
        match (&self.base, self.first.first()) {
            (Some(base), Some(first)) if base.header == *first => Some(&base.why),
            _ => None,
        }
    }

    /// Whether there is none.
    pub(super) fn is_empty(&self) -> bool {
        self.first.is_empty()
    }

    /// The first one, with its place: "`f(x)` at 3:1".
    pub(super) fn first_said(&self) -> String {
        match self.first.first() {
            Some(first) => format!("`{}` at {}:{}", first.text, first.line, first.column),
            None => String::new(),
        }
    }

    /// How many there are besides the first.
    pub(super) fn others(&self) -> usize {
        self.first.len().saturating_sub(1).saturating_add(self.more)
    }

    /// " (and N more)" when there are others, else nothing: how a why of the adapter
    /// counts what else may make a test.
    pub(super) fn and_more(&self) -> String {
        match self.others() {
            0 => String::new(),
            more => format!(" (and {more} more)"),
        }
    }
}

/// What a name comes to in the index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Found {
    /// The test is there: its spans, in the order of the file (twins).
    Text(Vec<Span>),
    /// Nothing of that name, and nothing on the way may make it.
    Absent,
    /// Nothing of that name, and these on the way may make it.
    CannotTell(Makers),
    /// No `def` of that name on its level, and the class it is sought in takes a test
    /// function of that name from its bases: which `def` it is, is told by what the test
    /// holds (`held`), in Python's order of the class.
    Taken(Taken),
}

/// A test function a class takes from its bases: where the class is, and the name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Taken {
    pub(super) from: TakenFrom,
    pub(super) function: String,
}

/// Classes whose bases are read, in the order of the file, each with its bases that are
/// neither trusted nor `object`.
pub(super) type Traced = Vec<(ClassAt, Vec<BaseRef>)>;

/// What takes a test function from its bases.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum TakenFrom {
    /// A class of the test file, where its header is in the index.
    Class(ClassAt),
    /// A name a level of the test file entered for its classes binds by the one `from
    /// module import name [as local]` it holds when its code ends, read as `class
    /// local(module.name): pass`: the class whose body that level is (none for the
    /// module level), and the module and the name it imports ([`Index::held`]).
    Import {
        within: Option<ClassAt>,
        module: ModuleRef,
        name: String,
    },
}

/// What a level binds a name to, as the lookup of a test function taken from a base
/// reads it ([`Index::defines`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Defines {
    /// Nothing.
    Nothing,
    /// Test functions alone: their spans, in the order of the file (twins).
    Tests(Vec<Span>),
    /// Something else, beside a test function or not.
    Otherwise,
}

/// The tests an index lists: the segments of each (the classes, then the function),
/// and what may make more.
#[derive(Debug)]
pub(super) struct Listed {
    pub(super) names: Vec<Vec<String>>,
    pub(super) makers: Makers,
}

/// Whether a chain of a statement makes no test.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Harmless {
    /// It makes none.
    Yes,
    /// It may, and this is the statement.
    MayMake(Maker),
}

/// A link of a chain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Link {
    /// `.name`.
    Attribute(String),
    /// `[…]`, with the string it holds when it holds one alone.
    Subscript(Subscript),
    /// `(…)`.
    Call,
}

/// What a subscript holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Subscript {
    /// One string literal alone, its text between the quotes.
    Literal(String),
    /// Anything else.
    Other,
}

/// What a statement calls or stores through: its first name, then each link, and the
/// statement itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Chain {
    pub(super) statement: Maker,
    pub(super) head: String,
    pub(super) links: Vec<Link>,
}

/// The one judgement of whether a chain makes no test: harmless only when its first
/// name is one of [`HARMLESS`] and no link of it is one of [`HARMFUL_LINKS`], whether
/// written as an attribute, a name called, or a subscript.
pub(super) fn chain_is_harmless(chain: &Chain) -> Harmless {
    let harmful = |name: &str| HARMFUL_LINKS.contains(&name);
    let link_harms = chain.links.iter().any(|link| match link {
        Link::Attribute(name) => harmful(name),
        Link::Subscript(Subscript::Literal(text)) => harmful(text),
        Link::Subscript(Subscript::Other) | Link::Call => false,
    });
    if HARMLESS.contains(&chain.head.as_str()) && !harmful(&chain.head) && !link_harms {
        Harmless::Yes
    } else {
        Harmless::MayMake(chain.statement.clone())
    }
}

/// Where the header of a class is in its index: the level it is on, and its place
/// among the things of that level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) struct ClassAt {
    on: usize,
    slot: usize,
}

/// A module an import names, as written: the dots before it (none for an absolute
/// import), and its names.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct ModuleRef {
    pub(super) dots: usize,
    pub(super) names: Vec<String>,
}

impl ModuleRef {
    /// The same module with `more` after its names: `a.b` and `c` is `a.b.c`.
    fn joined(&self, more: &[String]) -> Self {
        let mut names = self.names.clone();
        names.extend(more.iter().cloned());
        Self {
            dots: self.dots,
            names,
        }
    }

    /// Whether it is `pytest` or `unittest`, or a module of one: what its decorators do is
    /// known, so no file is looked for to read them.
    pub(super) fn is_test_library(&self) -> bool {
        self.dots == 0
            && self
                .names
                .first()
                .is_some_and(|first| first == "pytest" || first == "unittest")
    }
}

/// What a name is read as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Want {
    /// A class: the name is a base, or what an import of a class binds. What is certainly
    /// no class is dropped.
    Class,
    /// Any value: the name is a decorator, or what a call calls.
    Value,
}

/// What a base of a class, or another name read where it is written, refers to in its own
/// file: the one judgement of it, read by the row of a class and followed by the lineage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum BaseRef {
    /// A base trusted to make a class a test case, by the rule of the module page: the
    /// one of `TRUSTED_BASES` it is (`unittest.TestCase`, say).
    Trusted(&'static str),
    /// `object`: it adds nothing.
    Inert,
    /// A class of the same file.
    Here(ClassAt),
    /// The name `name` (its first part, then the attributes after it) in the module
    /// `module`.
    There {
        module: ModuleRef,
        name: Vec<String>,
    },
    /// A `def` of the level `on`, by its place among the units of that level; only for a
    /// name read as a value.
    Def { on: usize, unit: usize },
    /// Another name of the same module level, read at `at`.
    Alias { names: Vec<String>, at: Point },
    /// What a call of the name `head`, read at `at`, gives; `why` is why it is no name
    /// followed.
    Called {
        head: Vec<String>,
        at: Point,
        why: BaseUntold,
    },
    /// Any of these, each a binding the level may hold; `sure` when no binding that is
    /// certainly no such thing was dropped beside them.
    OneOf { of: Vec<BaseRef>, sure: bool },
    /// It cannot be traced, and why.
    Untraceable(BaseUntold),
}

impl BaseRef {
    /// Whether the base is neither trusted nor `object`, as written: one that may make a
    /// test.
    pub(super) fn is_untrusted(&self) -> bool {
        !matches!(self, Self::Trusted(_) | Self::Inert)
    }
}

/// What several decorators, each leaving one of `each`, leave of a function together: what
/// is not told comes first, then what is no callable.
pub(super) fn blend(each: &[Member]) -> Member {
    if each.contains(&Member::MayNotRun) {
        Member::MayNotRun
    } else if each.contains(&Member::NotCallable) {
        Member::NotCallable
    } else {
        Member::Test
    }
}

/// A decorator of a `def`, as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Decorator {
    /// `pytest.mark.<name>`, with `(…)` or not.
    Mark,
    /// `@pytest.fixture` or `@fixture`, with `(…)` or not.
    Fixture,
    /// A name, or names joined by dots, called once when `called`; and its line.
    Named {
        names: Vec<String>,
        called: bool,
        at: Maker,
    },
    /// Any other expression: its line.
    Unnamed(Maker),
}

impl Decorator {
    /// Its line, when it is no mark and no fixture.
    fn statement(&self) -> Option<&Maker> {
        match self {
            Self::Named { at, .. } | Self::Unnamed(at) => Some(at),
            Self::Mark | Self::Fixture => None,
        }
    }
}

/// A `def` or a `class` on a level, whole: from its first decorator (or its `def`,
/// `async` or `class`) to the end of its suite. `span.end` is not part of it, and is
/// `usize::MAX` for a suite the file ends in before its block is closed.
#[derive(Debug, Clone)]
pub(super) struct Unit {
    pub(super) span: Span,
    /// One past the colon that ends its header: its decorators and its header are
    /// before it.
    pub(super) head_end: usize,
    pub(super) kind: UnitKind,
}

/// What a unit is.
#[derive(Debug, Clone)]
pub(super) enum UnitKind {
    /// A `def`: its name, the names of its parameters as written (none for `*args`,
    /// `**kwargs` and the markers `*` and `/`), whether it is named and written as a test,
    /// what its decorator says of a fixture, when it is one, its decorators in the order
    /// written, what it takes when it is a constructor, and, for one of the module level,
    /// what it gives back where it is used as a decorator.
    Def {
        name: String,
        params: Vec<String>,
        test: bool,
        fixture: Option<FixtureMark>,
        decorators: Vec<Decorator>,
        constructor: Option<Ctor>,
        returned: Option<Returned>,
    },
    /// A `class`: where its header is, and the level of its body.
    Class { at: ClassAt, body: usize },
}

/// What the decorator `@pytest.fixture` or `@fixture` of a `def` says, with `(…)` or
/// not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct FixtureMark {
    pub(super) name: FixtureName,
    pub(super) autouse: Autouse,
}

/// The name a fixture is asked for by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum FixtureName {
    /// No `name=`: the name its `def` binds, or the import that binds it elsewhere.
    Bound,
    /// The literal of its `name=`.
    Literal(String),
    /// A `name=` that is no string literal.
    NotLiteral,
}

/// Whether a fixture runs for every test in its reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Autouse {
    /// No `autouse=`, or `autouse=False`.
    No,
    /// `autouse=True`.
    Yes,
    /// An `autouse=` that is no literal.
    NotLiteral,
}

/// A call whose literal arguments the holding of a test reads, wherever it is in the
/// file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Called {
    /// The token of the name called.
    pub(super) at: usize,
    /// The line and the column of that token, from 1.
    pub(super) place: (u32, u32),
    pub(super) what: CallKind,
    pub(super) args: Args,
}

/// What a call read for its arguments is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CallKind {
    /// `….usefixtures(…)`: every argument.
    UseFixtures,
    /// `….getfixturevalue(…)`: its first argument.
    GetFixtureValue,
    /// `import_module(…)` or `__import__(…)`: its first argument.
    ImportModule,
}

/// The arguments a call is read for, or the value `pytest_plugins` is given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Args {
    /// Each a string literal: its text between the quotes.
    Literal(Vec<String>),
    /// One of them is no string literal, or there is none where one is read.
    NotLiteral,
}

/// An `import` or a `from … import` statement, wherever it is in the file: one for each
/// module an `import` names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ImportAt {
    /// The first token of the statement.
    pub(super) at: usize,
    /// The module it imports.
    pub(super) module: ModuleRef,
    /// The names `from … import` takes of it; none for `import` and for `*`.
    pub(super) names: Vec<String>,
}

/// `pytest_plugins = …` on the module level: where, and the modules it names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Plugins {
    /// The line and the column of the statement, from 1.
    pub(super) place: (u32, u32),
    pub(super) modules: Args,
}

/// What a class is without its bases read: the row of the table of the module page of
/// `py_test`, read from its header and its level alone. The one reading of it: which
/// collector takes a class (`collect::collector`), whether it is a test class for the
/// texts other tests hold ([`Index::is_test_class`]), and which classes have bases worth
/// reading ([`Index::traced`]) all start from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Without {
    /// `__test__ = False` is in its body (row S): nothing else changes it.
    Off,
    /// A base of it is trusted as written (rows O and D).
    Trusted,
    /// Its name starts with [`CLASS_PREFIX`], no base is trusted, and it has no `def` of a
    /// constructor (row N1).
    Named,
    /// The same, with a `def __init__` or a `def __new__` on its level (rows C and C0).
    Constructed,
    /// Its name does not say, a base of it is not trusted, and it has `test*` methods
    /// (row M).
    MayBe,
    /// Its name does not say, it has no `test*` method, no base of it is trusted, and a
    /// base of it is neither trusted nor `object` (row X).
    Unnamed,
    /// Its name does not say, and it has no base but `object`, or none.
    NoName,
}

/// What the header of a class and its level say that its row is told by.
#[derive(Debug, Clone, Copy, Default)]
struct Said {
    /// Its level holds `__test__ = False`.
    off: bool,
    /// Its level holds a `def __init__` or a `def __new__`.
    constructed: bool,
    /// A base of it is trusted as written.
    trusted: bool,
    /// A base of it is neither trusted nor `object`, as written.
    untrusted: bool,
    /// Its level has a function whose name starts with [`TEST_PREFIX`].
    test_names: bool,
}

impl Without {
    /// The row of a class named `name`, of which its file says `said`.
    fn of(name: &str, said: Said) -> Self {
        if said.off {
            Self::Off
        } else if said.trusted {
            Self::Trusted
        } else if name.starts_with(CLASS_PREFIX) {
            if said.constructed {
                Self::Constructed
            } else {
                Self::Named
            }
        } else if said.untrusted && said.test_names {
            Self::MayBe
        } else if said.untrusted {
            Self::Unnamed
        } else {
            Self::NoName
        }
    }

    /// The row of the class an import that binds `local` is read as: one base that is not
    /// trusted, and nothing of its own.
    pub(super) fn of_import(local: &str) -> Self {
        Self::of(
            local,
            Said {
                untrusted: true,
                ..Said::default()
            },
        )
    }

    /// Whether what its bases are may change what it is, in the first stage of the walk;
    /// row X is read in the second.
    fn reads_bases(self) -> bool {
        match self {
            Self::Trusted | Self::Named | Self::Constructed | Self::MayBe => true,
            Self::Off | Self::Unnamed | Self::NoName => false,
        }
    }

    /// Whether a class nested in it may be entered, as far as its file alone tells, so that
    /// [`Index::traced`] goes into its body.
    fn descends(self) -> bool {
        match self {
            Self::Named | Self::MayBe => true,
            Self::Off | Self::Trusted | Self::Constructed | Self::Unnamed | Self::NoName => false,
        }
    }

    /// Whether a class of it is a test class for the texts other tests hold.
    fn is_cut(self) -> bool {
        match self {
            Self::Trusted | Self::Named | Self::MayBe => true,
            Self::Off | Self::Constructed | Self::Unnamed | Self::NoName => false,
        }
    }
}

/// A class as it is collected.
#[derive(Debug)]
struct Collected {
    by: Collector,
    items: Items,
    /// What is known of it; none before its bases are read.
    facts: Option<Arc<ClassFacts>>,
}

/// What a level collects under a name ([`Index::held`]).
#[derive(Debug)]
enum Held<'s> {
    /// These classes, each a class by its slot: one, or, as the interpretation before this
    /// one reads a name no import of which may be held, every class of the name.
    Classes(Vec<usize>),
    /// The one import it holds: the module, the name it imports, its statement, and what is
    /// collected in the class it is read as.
    Import {
        module: &'s ModuleRef,
        name: &'s str,
        statement: &'s Maker,
        items: Box<Items>,
    },
    /// Any of several bindings, or an import in a block: none is entered. The first class
    /// or import that would give a test under the name, when one would; and, when none
    /// would, the first that may take a test of a class of a library ([`Items::library`]).
    Bound {
        gives: Option<Gives<'s>>,
        library: Option<&'s Bound>,
    },
    /// No class, and no import of one.
    Nothing,
}

/// A binding that would give a test under its name, or may ([`Held::Bound`]).
#[derive(Debug)]
struct Gives<'s> {
    one: &'s Bound,
    /// Why, where it is switched off and a file loaded beside the test file may set it
    /// ([`Why::Around`]); none for any other, which is said as a binding beside another.
    around: Option<Box<Why>>,
}

/// A level entered, on the way of a name sought.
#[derive(Debug)]
struct Entered {
    level: usize,
    /// The class whose body it is; none for the module level.
    class: Option<ClassAt>,
    /// What is known of that class, where it is a unittest test case.
    case: Option<Arc<ClassFacts>>,
}

/// What a name sought as a function is on a level.
#[derive(Debug)]
enum OnLevel {
    /// A test: each `def`.
    Tests(Vec<Span>),
    /// It cannot be told, by this statement.
    Untold(Maker),
    /// No test of the name.
    Nothing,
}

/// What the answers of a lineage ask next ([`Index::asks`]).
#[derive(Debug, Default)]
pub(super) struct Asks {
    pub(super) classes: Vec<ClassAt>,
    pub(super) imports: Vec<(ModuleRef, String)>,
    pub(super) nested: Vec<NestedAt>,
    pub(super) defs: Vec<DefAt>,
    /// What the files loaded beside the test file come to: asked by a class switched off.
    pub(super) around: bool,
}

impl Asks {
    /// Whether nothing is asked.
    pub(super) fn is_empty(&self) -> bool {
        !self.around && self.is_around_only()
    }

    /// Whether nothing is asked but what the files loaded beside the test file come to.
    pub(super) fn is_around_only(&self) -> bool {
        self.is_defs_only() && self.defs.is_empty()
    }

    /// Whether nothing is asked but where decorators lead, and what is asked after them.
    pub(super) fn is_defs_only(&self) -> bool {
        self.classes.is_empty() && self.imports.is_empty() && self.nested.is_empty()
    }

    fn class(&mut self, at: ClassAt) {
        if !self.classes.contains(&at) {
            self.classes.push(at);
        }
    }

    fn import(&mut self, module: &ModuleRef, name: &str) {
        if !self
            .imports
            .iter()
            .any(|(of, known)| of == module && known == name)
        {
            self.imports.push((module.clone(), name.to_owned()));
        }
    }

    /// What the files loaded beside the test file come to, where a class read as `by` waits
    /// for it.
    fn beside(&mut self, by: &Collector) {
        self.around |= matches!(by, Collector::Untold(Why::Around(AroundWhy::NotRead)));
    }

    /// Each `def` of `facts` whose decorators are followed and not told yet, and each
    /// import in a body of its bases not read yet.
    fn open(&mut self, by: &Collector, facts: &ClassFacts, lineages: &Lineages) {
        let ClassFacts::Read(facts) = facts else {
            return;
        };
        match by {
            Collector::Case => {
                for member in facts.tests.values().flat_map(|found| &found.values) {
                    self.member(member, lineages);
                }
            }
            Collector::Plain => {
                for at in &facts.nested {
                    if !lineages.has_nested(at) && !self.nested.contains(at) {
                        self.nested.push(at.clone());
                    }
                }
            }
            Collector::MayBe | Collector::None(_) | Collector::Untold(_) => {}
        }
    }

    fn member(&mut self, member: &Member, lineages: &Lineages) {
        if let Member::Under(at) = member
            && !lineages.has_def(at)
            && !self.defs.contains(at)
        {
            self.defs.push(at.clone());
        }
    }
}

/// One thing a level holds by name.
#[derive(Debug, Clone)]
pub(super) enum Entry {
    /// A function that starts like a test and is no fixture: where it is, and its place
    /// among the units of its level.
    Test { span: Span, unit: usize },
    /// A function that starts like a test and is none (a fixture).
    NotTest,
    /// A class: what its header says, and the level of its body.
    Class { class: Class, level: usize },
}

/// What the header of a class says. A base of `object` adds nothing to a class, which
/// has it already, so `class TestCart(object):` reads as `class TestCart:`
/// ([`BaseRef::Inert`]).
#[derive(Debug, Clone)]
pub(super) struct Class {
    name: String,
    bases: Vec<Base>,
    /// The statement of the header.
    header: Maker,
    /// Where it is.
    place: Place,
    /// The first decorator of the class, when it has any.
    decorated: Option<Maker>,
    /// Whether every decorator of the class is `pytest.mark.<name>`, with `(…)` or not
    /// (true with none): pytest's mark stores only `pytestmark` and gives the class back
    /// unchanged, so it sets no `__test__`.
    marks_only: bool,
    /// Whether a `metaclass=` is among its keywords.
    metaclass: Metaclass,
}

impl Class {
    /// Adds what keeps the header of the class, collected as `read`, a statement that may
    /// make a test: nothing for one no collector takes; else a decorator, a `metaclass=`,
    /// whatever its bases are, and what is known of it.
    fn keep(&self, read: &Collected, makers: &mut Makers) {
        if matches!(read.by, Collector::None(_)) {
            return;
        }
        if let Some(decorated) = &self.decorated {
            makers.add_ref(decorated);
        }
        if self.metaclass == Metaclass::Named {
            makers.add_ref(&self.header);
        } else {
            makers.keep_for(&self.header, read.items.header.as_ref());
        }
    }
}

/// Whether a class names a metaclass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Metaclass {
    Default,
    Named,
}

/// A base of a class, as written.
#[derive(Debug, Clone)]
enum Base {
    /// A name, or names joined by dots.
    Dotted(String),
    /// One call of such a name, and nothing else: the name.
    Call(String),
    /// Any other expression (a subscript, a star, a call of something else).
    Other,
}

/// What a level is, as `__test__` says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Switch {
    On,
    Off,
}

/// What a statement may make: a test function, a test class, or either.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sought {
    Any,
    Function,
    Class,
}

/// What a binding of `name` otherwise than by `def` or `class` may make: a test function
/// for a name that starts with [`TEST_PREFIX`], a test class for one that starts with
/// [`CLASS_PREFIX`], else nothing. The one rule of it: the scan keeps such a binding as
/// a statement that may make a test on its level, and an import read as a class adds no
/// statement of its own where its binding is one already ([`Index::is_counted`]).
fn binding_may_make(name: &str) -> Option<Sought> {
    if name.starts_with(TEST_PREFIX) {
        Some(Sought::Function)
    } else if name.starts_with(CLASS_PREFIX) {
        Some(Sought::Class)
    } else {
        None
    }
}

#[derive(Debug)]
struct Slot {
    name: String,
    entry: Entry,
}

/// A statement of a level that may make a test.
#[derive(Debug, Clone)]
enum LevelMaker {
    /// It may, whatever the bases of the file came to.
    Statement(Maker),
    /// An import at `place` on the module level that binds `local`, a name that starts
    /// with `Test`, to a name of a module: it may, unless it goes
    /// ([`Index::import_goes`]). Only on the module level: on another level, such an import
    /// stays a statement that may make a test whatever it binds (the scan's `bound`).
    Import {
        local: String,
        place: Place,
        maker: Maker,
    },
}

/// The statements of a level that may make a test, of one kind, in the order of the
/// file: each of them up to the [`SHOWN`]th that always may, any of which may be shown
/// whatever import goes; after it, only how many such statements there are, and the
/// name each import binds, as an import counts only when it stays.
#[derive(Debug, Default)]
struct LevelMakers {
    /// The statements up to the [`SHOWN`]th that always may, with each import among them.
    first: Vec<LevelMaker>,
    /// How many of `first` always may.
    always: usize,
    /// How many after those always may.
    more: usize,
    /// The name each import after those binds, and where it is.
    more_imports: Vec<(String, Place)>,
}

impl LevelMakers {
    fn add(&mut self, maker: Maker) {
        if self.always < SHOWN {
            self.first.push(LevelMaker::Statement(maker));
            self.always += 1;
        } else {
            self.more = self.more.saturating_add(1);
        }
    }

    fn add_import(&mut self, local: String, place: Place, maker: Maker) {
        if self.always < SHOWN {
            self.first.push(LevelMaker::Import {
                local,
                place,
                maker,
            });
        } else {
            self.more_imports.push((local, place));
        }
    }

    fn is_empty(&self) -> bool {
        self.first.is_empty() && self.more == 0 && self.more_imports.is_empty()
    }
}

/// The module body or a class body, with its blocks.
#[derive(Debug)]
struct Level {
    slots: Vec<Slot>,
    by_name: HashMap<String, Vec<usize>>,
    /// What may make a test, by what is sought: any, a function, a class.
    makers: [LevelMakers; 3],
    switch: Switch,
    /// How many `def __init__` and `def __new__` it holds.
    constructors: usize,
    /// How many functions it holds whose name starts like a test.
    test_defs: usize,
    /// Every binding of each name bound on it, in the order of the file, and the first
    /// `from … import *` on it: written by the scan, read only through
    /// [`Index::bindings`].
    bound: BoundNames,
    /// The name of the class whose body it is; none for the module body.
    owner: Option<String>,
    /// Where the header of the outermost class around it is; none for the module body.
    outer: Option<Place>,
    /// Each `def` and `class` on it, in the order of the file.
    units: Vec<Unit>,
    /// The tokens of each `pytestmark = …` on it.
    marks: Vec<(usize, usize)>,
    /// The module of each `from … import *` on it.
    stars: Vec<ModuleRef>,
    /// Each binding by `from module import name [as local]` on it, as `(local, module,
    /// name)`, in the order of the file.
    imported: Vec<(String, ModuleRef, String)>,
    /// What its bindings of `__test__` may give, together.
    test_bound: BTreeSet<TestValue>,
    /// Whether one binding of `__test__` is a statement of the body itself, outside
    /// every compound block.
    test_direct: bool,
    /// Whether it holds `del __test__`.
    test_deleted: bool,
    /// Whether one `del __test__` is a statement of the body itself.
    test_deleted_direct: bool,
    /// Whether it holds a statement that may make a test other than an import, or a
    /// call whose chain is not harmless, wherever in a statement on it.
    sets: bool,
}

impl Level {
    fn new(owner: Option<String>, outer: Option<Place>) -> Self {
        Self {
            slots: Vec::new(),
            by_name: HashMap::new(),
            makers: [
                LevelMakers::default(),
                LevelMakers::default(),
                LevelMakers::default(),
            ],
            switch: Switch::On,
            constructors: 0,
            test_defs: 0,
            bound: BoundNames::default(),
            owner,
            outer,
            units: Vec::new(),
            marks: Vec::new(),
            stars: Vec::new(),
            imported: Vec::new(),
            test_bound: BTreeSet::new(),
            test_direct: false,
            test_deleted: false,
            test_deleted_direct: false,
            sets: false,
        }
    }

    /// A binding of `__test__` on it that gives `value`; `direct` when it is a statement
    /// of the body itself.
    fn bind_test(&mut self, value: TestValue, direct: bool) {
        self.test_bound.insert(value);
        self.test_direct |= direct;
    }

    /// How it binds its own `__test__`, the attribute pytest reads before it collects a
    /// class: bindings that disagree give each of their values. `del __test__` with no
    /// binding before it raises `NameError` in the body, so the class is never made and
    /// pytest collects nothing: read as a `False`, certain when the `del` is a statement of
    /// the body itself and nothing binds it. Beside a binding, whose order is not read, it
    /// may raise or leave the key missing.
    fn own_switch(&self) -> Own<TestValue> {
        let bound = self.test_bound.clone();
        match (self.test_deleted, bound.is_empty()) {
            (false, true) => Own::Unbound,
            (false, false) if self.test_direct => Own::Certain(bound),
            (false, false) => Own::Maybe(bound),
            (true, true) if self.test_deleted_direct => {
                Own::Certain(BTreeSet::from([TestValue::False]))
            }
            (true, _) => Own::Maybe(bound.into_iter().chain([TestValue::False]).collect()),
        }
    }

    fn push(&mut self, name: &str, entry: Entry) {
        self.by_name
            .entry(name.to_owned())
            .or_default()
            .push(self.slots.len());
        self.slots.push(Slot {
            name: name.to_owned(),
            entry,
        });
    }
}

impl Level {
    /// The things of the name, each with its slot.
    fn named_at(&self, name: &str) -> impl Iterator<Item = (usize, &Entry)> {
        self.by_name
            .get(name)
            .into_iter()
            .flatten()
            .map(|&at| (at, &self.slots[at].entry))
    }

    fn makers_of(&mut self, sought: Sought) -> &mut LevelMakers {
        &mut self.makers[match sought {
            Sought::Any => 0,
            Sought::Function => 1,
            Sought::Class => 2,
        }]
    }

    /// The statements that may make what is sought, here: those that may make anything,
    /// then those of its kind (of both kinds when anything is sought).
    fn sought(&self, sought: Sought) -> impl Iterator<Item = &LevelMakers> {
        let kinds: &[usize] = match sought {
            Sought::Any => &[0, 1, 2],
            Sought::Function => &[0, 1],
            Sought::Class => &[0, 2],
        };
        kinds.iter().map(|&kind| &self.makers[kind])
    }
}

/// The index of one file.
#[derive(Debug)]
pub(super) struct Index {
    levels: Vec<Level>,
    /// The local names of the module `unittest` bound by `import` on the module level.
    unittest: BTreeSet<String>,
    /// The local names bound to a name of `unittest` by `from unittest import`.
    from_unittest: BTreeMap<String, String>,
    /// Each `import` statement of the file, wherever it is, in the order of the file.
    imports: Vec<ImportAt>,
    /// Each call read for its arguments, wherever it is, in the order of the file.
    calls: Vec<Called>,
    /// Each `pytest_plugins = …` on the module level.
    plugins: Vec<Plugins>,
    /// Whether a level of the file holds a statement that may make a test other than
    /// an import, or a call whose chain is not harmless: what may store into any class
    /// of the file, under its name or another, or install a hook on it.
    sets: bool,
    /// The first statement of the file that may set the `__test__` of a class of another
    /// file, or install what may.
    switches: Option<Maker>,
}

/// The index of a file read, or why it is no module read here; none for a file not read.
pub(super) type IndexRead = Option<Result<Arc<Index>, BaseUntold>>;

impl Index {
    /// Reads the tokens of a file into its index, once.
    pub(super) fn of(tokens: &Tokens<'_>) -> Self {
        Scan::new(tokens).run()
    }

    /// How many levels the file has: the module level is `0`.
    pub(super) fn levels(&self) -> usize {
        self.levels.len()
    }

    /// The units of `level`, in the order of the file.
    pub(super) fn units(&self, level: usize) -> &[Unit] {
        self.levels
            .get(level)
            .map_or(&[][..], |here| here.units.as_slice())
    }

    /// The tokens of each `pytestmark = …` on `level`.
    pub(super) fn marks(&self, level: usize) -> &[(usize, usize)] {
        self.levels
            .get(level)
            .map_or(&[][..], |here| here.marks.as_slice())
    }

    /// The module of each `from … import *` on `level`.
    pub(super) fn stars(&self, level: usize) -> &[ModuleRef] {
        self.levels
            .get(level)
            .map_or(&[][..], |here| here.stars.as_slice())
    }

    /// Each `import` statement of the file.
    pub(super) fn imports(&self) -> &[ImportAt] {
        &self.imports
    }

    /// Each call of the file read for its arguments.
    pub(super) fn calls(&self) -> &[Called] {
        &self.calls
    }

    /// Each `pytest_plugins = …` on the module level.
    pub(super) fn plugins(&self) -> &[Plugins] {
        &self.plugins
    }

    /// Each binding of `level` by `from module import name [as local]`, as `(local,
    /// module, name)`, in the order of the file.
    pub(super) fn imported(&self, level: usize) -> &[(String, ModuleRef, String)] {
        self.levels
            .get(level)
            .map_or(&[][..], |here| here.imported.as_slice())
    }

    /// The class at `at`: what its header says, and the level of its body.
    fn class_at(&self, at: ClassAt) -> Option<(&Class, usize)> {
        match &self.levels.get(at.on)?.slots.get(at.slot)?.entry {
            Entry::Class { class, level } => Some((class, *level)),
            Entry::Test { .. } | Entry::NotTest => None,
        }
    }

    /// The name of the class at `at`, as written.
    pub(super) fn class_name(&self, at: ClassAt) -> &str {
        self.levels
            .get(at.on)
            .and_then(|level| level.slots.get(at.slot))
            .map_or("", |slot| slot.name.as_str())
    }

    /// The unit of the class at `at`.
    pub(super) fn class_unit(&self, at: ClassAt) -> Option<&Unit> {
        self.units(at.on)
            .iter()
            .find(|unit| matches!(unit.kind, UnitKind::Class { at: here, .. } if here == at))
    }

    /// The class of the module level whose one binding binds `name`, for the tests.
    #[cfg(test)]
    pub(super) fn class_named(&self, name: &str) -> Option<ClassAt> {
        match self.bindings(0, name).each() {
            [one] => one.what.class().map(|slot| ClassAt { on: 0, slot }),
            _ => None,
        }
    }

    /// Whether the class at `at` is a test class for the texts other tests hold, which cut
    /// it: told by what it is without its bases alone. A class a later binding of its name
    /// overwrites is one still, though pytest collects nothing of it, and one `__test__ =
    /// True` makes one is none: read otherwise, an edit of a class no test runs, or of the
    /// bases of one, would change the texts of the other tests of its file.
    pub(super) fn is_test_class(&self, at: ClassAt) -> bool {
        self.class_at(at)
            .is_some_and(|(class, body)| self.without(at, class, body).is_cut())
    }

    /// What the level `level` binds `name` to, for the lookup of a test function a class
    /// takes from its bases: nothing, test functions alone (each `def` binds it, and
    /// nothing else does, nor may make a function there), or something else. The one
    /// owner of whether a level binds a name otherwise than by a test function: the
    /// lookup of a name taken ([`Index::find`]) reads it on the level of the class that
    /// takes it, and the holding walk on each class of Python's order. What a class built
    /// on it is told ([`OwnFacts`]) answers another question, whether it may add a test not
    /// told by name, for any name; it holds the same facts (a function named like a test
    /// that is none, a class, a statement that may make a test), so that every body this
    /// calls otherwise makes it say that it may add one (held together by a test).
    pub(super) fn defines(&self, level: usize, name: &str) -> Defines {
        let Some(here) = self.levels.get(level) else {
            return Defines::Nothing;
        };
        let mut spans = Vec::new();
        let mut other = false;
        for (_, entry) in here.named_at(name) {
            match entry {
                Entry::Test { span, .. } => spans.push(*span),
                Entry::NotTest | Entry::Class { .. } => other = true,
            }
        }
        let bindings = self.bindings(level, name).count();
        let makes = here
            .sought(Sought::Function)
            .any(|makers| !makers.is_empty());
        if spans.is_empty() && !other && bindings == 0 && !makes {
            return Defines::Nothing;
        }
        if other || makes || bindings != spans.len() {
            return Defines::Otherwise;
        }
        spans.sort_by_key(|s| s.start);
        Defines::Tests(spans)
    }

    /// Where the name `names` (a name, then the attributes after it), read as `want` on the
    /// module level of a file of `kind` at the point `at`, leads in this file. As a class,
    /// a base of [`TRUSTED_BASES`](super::TRUSTED_BASES) is trusted when the module or the
    /// name is bound by an import of the module level, whatever else binds it, as the
    /// module page says, and `object` adds nothing. Else the name is what the module level
    /// may hold at the point ([`Bindings::at`](bound::Bindings::at)): one binding, or any of
    /// several. Where none comes before the point, the one binding of the file is
    /// followed, as it was before the point was read, and several are not. In a package, a
    /// name bound by nothing with attributes after it is a module of the package.
    pub(super) fn name_ref(
        &self,
        names: &[String],
        kind: ModuleKind,
        at: Point,
        want: Want,
    ) -> BaseRef {
        let Some((head, rest)) = names.split_first() else {
            return BaseRef::Untraceable(BaseUntold::Dynamic);
        };
        if want == Want::Class {
            let trusted = match names {
                [module, name] if self.unittest.contains(module) => trusted_of(name),
                [name] => self
                    .from_unittest
                    .get(name)
                    .and_then(|name| trusted_of(name)),
                _ => None,
            };
            if let Some(trusted) = trusted {
                return BaseRef::Trusted(trusted);
            }
            if rest.is_empty() && head == "object" {
                return BaseRef::Inert;
            }
        }
        let bindings = self.bindings(0, head);
        let reaching = bindings.at(at);
        let held: Vec<&Bound> = match (reaching.held(), bindings.each()) {
            ([], []) if bindings.is_starred() => {
                return BaseRef::Untraceable(BaseUntold::Starred);
            }
            ([], []) if kind == ModuleKind::Package && !rest.is_empty() => {
                return BaseRef::There {
                    module: ModuleRef {
                        dots: 1,
                        names: vec![head.clone()],
                    },
                    name: rest.to_vec(),
                };
            }
            ([], []) => return BaseRef::Untraceable(BaseUntold::Unbound),
            ([], [one]) => vec![one],
            ([], _) => return BaseRef::Untraceable(BaseUntold::NotAClass),
            (held, _) => held.to_vec(),
        };
        let mut sure = true;
        let mut of: Vec<BaseRef> = Vec::with_capacity(held.len());
        for one in held {
            match one.what.led_to(0, one.place, rest, want) {
                Some(led) => {
                    let led = self.known_call(led, kind, want);
                    if !of.contains(&led) {
                        of.push(led);
                    }
                }
                None => sure = false,
            }
        }
        match of.len() {
            // A value that is none: nothing is called or made by it.
            0 => BaseRef::Untraceable(match want {
                Want::Class => BaseUntold::NotAClass,
                Want::Value => BaseUntold::Unbound,
            }),
            1 if sure => of.remove(0),
            _ => BaseRef::OneOf { of, sure },
        }
    }

    /// A call read as a class whose head nothing binds, a builtin's: why it is no name
    /// followed, with nothing to follow.
    fn known_call(&self, led: BaseRef, kind: ModuleKind, want: Want) -> BaseRef {
        match led {
            BaseRef::Called { head, why, .. }
                if want == Want::Class && !self.may_bind(&head, kind) =>
            {
                BaseRef::Untraceable(why)
            }
            led => led,
        }
    }

    /// Whether something of a file of `kind` may bind the head of `names`: a binding of the
    /// module level, a `from … import *`, or, in a package, a module of it.
    fn may_bind(&self, names: &[String], kind: ModuleKind) -> bool {
        let Some(first) = names.first() else {
            return false;
        };
        let bindings = self.bindings(0, first);
        bindings.is_bound()
            || bindings.is_starred()
            || (kind == ModuleKind::Package && names.len() > 1)
    }

    /// What the base `base` of the class `class` at `at` refers to, in a file of `kind`: a
    /// name trusted or `object` is so whatever else binds it; the head of a name bound in
    /// the body of the class just around a nested class shadows the module level (Python
    /// looks at that body, and no other around it); otherwise the name as the module level
    /// holds it where the header of the outermost class around runs.
    fn base_ref(&self, at: ClassAt, class: &Class, base: &Base, kind: ModuleKind) -> BaseRef {
        let outer = self.levels.get(at.on).and_then(|level| level.outer);
        let point = Point::Before(outer.unwrap_or(class.place));
        let names = match base {
            Base::Dotted(written) => parts(written),
            Base::Call(written) => {
                let called = BaseRef::Called {
                    head: parts(written),
                    at: point,
                    why: BaseUntold::Dynamic,
                };
                return self.known_call(called, kind, Want::Class);
            }
            Base::Other => return BaseRef::Untraceable(BaseUntold::Dynamic),
        };
        let named = self.name_ref(&names, kind, point, Want::Class);
        let shadowed = named.is_untrusted()
            && at.on != 0
            && names
                .first()
                .is_some_and(|head| self.bindings(at.on, head).is_bound());
        if shadowed {
            BaseRef::Untraceable(BaseUntold::Shadowed {
                enclosing: self
                    .levels
                    .get(at.on)
                    .and_then(|around| around.owner.clone())
                    .unwrap_or_default(),
            })
        } else {
            named
        }
    }

    /// What each base of the class at `at`, in a file of `kind`, refers to; none when no
    /// class is there.
    pub(super) fn bases(&self, at: ClassAt, kind: ModuleKind) -> Option<Vec<BaseRef>> {
        let (class, _) = self.class_at(at)?;
        Some(self.refs(at, class, kind))
    }

    fn refs(&self, at: ClassAt, class: &Class, kind: ModuleKind) -> Vec<BaseRef> {
        class
            .bases
            .iter()
            .map(|base| self.base_ref(at, class, base, kind))
            .collect()
    }

    /// Whether a level of the file holds a statement that may make a test other than an
    /// import, or a call whose chain is not harmless: what may set any class the file
    /// binds, its own or one it hands on.
    pub(super) fn sets(&self) -> bool {
        self.sets
    }

    /// The first statement of the file, wherever it is, that may set the `__test__` of a
    /// class of another file, or install what may: told by its tokens alone, whichever
    /// class it names ([`Scan::switches`]).
    pub(super) fn switches(&self) -> Option<&Maker> {
        self.switches.as_ref()
    }

    /// What the `def` of the module level at the place `unit` among its units gives back
    /// as a decorator.
    pub(super) fn returned(&self, unit: usize) -> Option<Returned> {
        match &self.units(0).get(unit)?.kind {
            UnitKind::Def { returned, .. } => *returned,
            UnitKind::Class { .. } => None,
        }
    }

    /// The decorators of the `def` at the place `unit` of `level`, in the order written,
    /// each with where it is read.
    pub(super) fn decorators(
        &self,
        level: usize,
        unit: usize,
    ) -> impl Iterator<Item = (&Decorator, Place)> {
        self.units(level)
            .get(unit)
            .into_iter()
            .flat_map(|unit| match &unit.kind {
                UnitKind::Def { decorators, .. } => decorators
                    .iter()
                    .map(|one| (one, Place(unit.span.start)))
                    .collect::<Vec<_>>(),
                UnitKind::Class { .. } => Vec::new(),
            })
    }

    /// What `decorator`, read at `place` on `level`, leaves of a function, as far as this
    /// file alone tells: none when it is told by where its name leads.
    pub(super) fn judged(
        &self,
        level: usize,
        decorator: &Decorator,
        place: Place,
    ) -> Option<Member> {
        let names = match decorator {
            Decorator::Mark | Decorator::Fixture => return Some(Member::Test),
            Decorator::Unnamed(_) => return Some(Member::MayNotRun),
            Decorator::Named { names, .. } => names,
        };
        let head = names.first()?;
        if level != 0 && self.bindings(level, head).is_bound() {
            return Some(Member::MayNotRun);
        }
        let bindings = self.bindings(0, head);
        if !bindings.is_bound() {
            let builtin = match names.as_slice() {
                [name] => name.as_str(),
                _ => "",
            };
            return Some(match builtin {
                "property" => Member::NotCallable,
                "staticmethod" | "classmethod" => Member::Test,
                // Another builtin, unless `from … import *` may bind it.
                _ if bindings.is_starred() => Member::MayNotRun,
                _ => Member::Test,
            });
        }
        self.is_of_a_test_library(names, Point::Before(place), MAX_BASE_HOPS)
            .then_some(Member::Test)
    }

    /// Whether `names`, read at `at`, is a name of `pytest` or `unittest`, or what a call of
    /// one made, through the aliases of this file: told with no file read.
    fn is_of_a_test_library(&self, names: &[String], at: Point, left: usize) -> bool {
        let Some(left) = left.checked_sub(1) else {
            return false;
        };
        match self.name_ref(names, ModuleKind::Module, at, Want::Value) {
            BaseRef::There { module, .. } => module.is_test_library(),
            BaseRef::Alias { names, at } => self.is_of_a_test_library(&names, at, left),
            BaseRef::Called { head, at, .. } => self.is_of_a_test_library(&head, at, left),
            BaseRef::Trusted(_)
            | BaseRef::Inert
            | BaseRef::Here(_)
            | BaseRef::Def { .. }
            | BaseRef::OneOf { .. }
            | BaseRef::Untraceable(_) => false,
        }
    }

    /// What the `def` at the place `unit` of `level` is, its name that of a test: told by
    /// its decorators, or by where they lead. `file` is the file it is in, none for the
    /// test file walked.
    fn member(&self, file: Option<&RelPath>, level: usize, unit: usize) -> Member {
        let mut told = Vec::new();
        let mut follows = false;
        for (decorator, place) in self.decorators(level, unit) {
            match self.judged(level, decorator, place) {
                Some(member) => told.push(member),
                None => follows = true,
            }
        }
        match blend(&told) {
            Member::MayNotRun => Member::MayNotRun,
            _ if follows => Member::Under(DefAt {
                file: file.cloned(),
                level,
                unit,
            }),
            member => member,
        }
    }

    /// Whether one of the tests at `spans` is decorated by what is told only by where it
    /// leads.
    pub(super) fn follows_a_decorator(&self, spans: &[Span]) -> bool {
        self.levels.iter().enumerate().any(|(level, here)| {
            here.slots.iter().any(|slot| match &slot.entry {
                Entry::Test { span, unit } => {
                    spans.contains(span)
                        && matches!(self.member(None, level, *unit), Member::Under(_))
                }
                Entry::NotTest | Entry::Class { .. } => false,
            })
        })
    }

    /// What the class `class` at `at`, whose body is the level `body`, is without its
    /// bases read.
    fn without(&self, at: ClassAt, class: &Class, body: usize) -> Without {
        let refs = self.refs(at, class, ModuleKind::Module);
        self.row(class, body, &refs)
    }

    /// The same, its bases referring to `refs`.
    fn row(&self, class: &Class, body: usize, refs: &[BaseRef]) -> Without {
        let level = &self.levels[body];
        Without::of(
            &class.name,
            Said {
                off: level.switch == Switch::Off,
                constructed: level.constructors > 0,
                trusted: refs.iter().any(|one| matches!(one, BaseRef::Trusted(_))),
                untrusted: refs.iter().any(BaseRef::is_untrusted),
                test_names: level.test_defs > 0,
            },
        )
    }

    /// What the class at `at`, in a file of `kind`, holds itself: none when no class is
    /// there. `file` is the file, none for the test file walked.
    pub(super) fn own_facts(
        &self,
        at: ClassAt,
        kind: ModuleKind,
        file: Option<&RelPath>,
    ) -> Option<OwnFacts> {
        let (class, body) = self.class_at(at)?;
        let level = self.levels.get(body)?;
        let bases = self.refs(at, class, kind);
        let metaclass = class.metaclass == Metaclass::Named;
        let makes = level.makers.iter().any(|makers| !makers.is_empty());
        let mut members: BTreeMap<String, BTreeSet<Member>> = BTreeMap::new();
        let mut holds = false;
        for slot in &level.slots {
            let member = match &slot.entry {
                Entry::Test { unit, .. } => self.member(file, body, *unit),
                Entry::NotTest => Member::Fixture,
                Entry::Class { .. } => Member::Class,
            };
            holds |= !matches!(slot.entry, Entry::Test { .. });
            if slot.name.starts_with(TEST_PREFIX) {
                members.entry(slot.name.clone()).or_default().insert(member);
            }
        }
        let tests = members
            .into_iter()
            .map(|(name, members)| {
                // A fixture of the name leaves what is past it in sight: which of them is
                // found is not told by the names alone, as before.
                let certain = !members.contains(&Member::Fixture)
                    && self.bindings(body, &name).each().iter().any(|one| {
                        one.direct && (one.what.def().is_some() || one.what.class().is_some())
                    });
                let own = if certain {
                    Own::Certain(members)
                } else {
                    Own::Maybe(members)
                };
                (name, own)
            })
            .collect();
        let mut nested = Vec::new();
        self.level_imports(body, |local, module, name| {
            let one = (local.to_owned(), module.clone(), name.to_owned());
            if !nested.contains(&one) {
                nested.push(one);
            }
        });
        Some(OwnFacts {
            row: self.row(class, body, &bases),
            bases,
            switch: level.own_switch(),
            sets: Sets {
                may_set: !class.marks_only || metaclass || makes || self.sets,
                hooks: metaclass || self.bindings(body, INIT_SUBCLASS).is_bound(),
            },
            init: self.constructor(body, "__init__"),
            new: self.constructor(body, "__new__"),
            run_test: {
                let reaching = self.bindings(body, RUN_TEST).at(Point::End);
                if reaching.held().is_empty() {
                    Own::Unbound
                } else if reaching.is_certain() {
                    Own::Certain(BTreeSet::from([()]))
                } else {
                    Own::Maybe(BTreeSet::from([()]))
                }
            },
            tests,
            nested,
            adds: holds || makes || class.decorated.is_some() || metaclass,
        })
    }

    /// How the body `body` binds the constructor `name`, by the bindings it may hold when
    /// its code ends.
    fn constructor(&self, body: usize, name: &str) -> Own<Ctor> {
        let reaching = self.bindings(body, name).at(Point::End);
        let values: BTreeSet<Ctor> = reaching
            .held()
            .iter()
            .map(|one| {
                let unit = one.what.def().and_then(|unit| self.units(body).get(unit));
                match unit.map(|unit| &unit.kind) {
                    Some(UnitKind::Def {
                        constructor: Some(ctor),
                        ..
                    }) => *ctor,
                    Some(UnitKind::Def { .. } | UnitKind::Class { .. }) | None => Ctor::Unread,
                }
            })
            .collect();
        if values.is_empty() {
            Own::Unbound
        } else if reaching.is_certain() {
            Own::Certain(values)
        } else {
            Own::Maybe(values)
        }
    }

    /// What is known of the class at `at`: by the lineage, or, for one with no base but
    /// trusted ones and `object`, by its file alone; none when a base of it was not read.
    fn facts_of(&self, at: ClassAt, lineages: &Lineages) -> Option<Arc<ClassFacts>> {
        if let Some(facts) = lineages.of(at) {
            return Some(Arc::clone(facts));
        }
        let mut own = self.own_facts(at, ModuleKind::Module, None)?;
        // A `False` here is that of a `del __test__`: a literal one is the row of its own.
        // It is read only in a class whose bases are read (the module page, "Known
        // limits").
        own.switch = own.switch.without(&TestValue::False);
        let mut bases = Vec::with_capacity(own.bases.len());
        for base in &own.bases {
            bases.push(match base {
                BaseRef::Trusted(_) => ClassFacts::Read(Facts::trusted()),
                BaseRef::Inert => ClassFacts::Read(Facts::object()),
                BaseRef::Here(_)
                | BaseRef::There { .. }
                | BaseRef::Def { .. }
                | BaseRef::Alias { .. }
                | BaseRef::Called { .. }
                | BaseRef::OneOf { .. }
                | BaseRef::Untraceable(_) => return None,
            });
        }
        let bases: Vec<BuiltOn<'_>> = bases
            .iter()
            .map(|facts| BuiltOn { facts, apart: true })
            .collect();
        Some(Arc::new(class::facts(&own, &bases)))
    }

    /// How the class `class` at `at`, whose body is the level `body`, is collected.
    fn collected(&self, at: ClassAt, class: &Class, body: usize, lineages: &Lineages) -> Collected {
        let row = self.without(at, class, body);
        let Some(facts) = self.facts_of(at, lineages) else {
            let (by, items) = collect::within(collect::not_read(row), lineages.around());
            return Collected {
                by,
                items,
                facts: None,
            };
        };
        let by = collect::collector(row, &facts);
        let runs = self.bindings(body, RUN_TEST).is_bound();
        let items = collect::items(&by, &facts, runs, lineages);
        let (by, items) = collect::within((by, items), lineages.around());
        Collected {
            by,
            items,
            facts: Some(facts),
        }
    }

    /// Whether a binding is one pytest may collect a class under: a `class`, or an import
    /// by `from module import name`, but one of `__future__` or of a trusted base of
    /// `unittest`, which holds no test.
    fn may_collect(one: &Bound) -> bool {
        match one.what.imported() {
            Some((module, name)) => {
                let of = |names: &[&str]| module.dots == 0 && module.names == names;
                let holds_no_test =
                    of(&["__future__"]) || (of(&["unittest"]) && is_trusted_bare(name));
                !holds_no_test
            }
            None => one.what.class().is_some(),
        }
    }

    /// The bindings of `name` the level `level` may hold when its code ends, that pytest
    /// may collect a class under, in the order of the file.
    fn may_hold(&self, level: usize, name: &str) -> Vec<&Bound> {
        self.bindings(level, name)
            .at(Point::End)
            .held()
            .iter()
            .copied()
            .filter(|one| Self::may_collect(one))
            .collect()
    }

    /// What the level `level` collects under `name`: the one class or import it holds when
    /// its code ends (pytest collects by what its namespace holds then). One beside
    /// another binding that may be held, and an import in a block of the level, or one
    /// that may bind no class, may be held or not: none of them is entered.
    ///
    /// The interpretation before this one ([`Reading::V1`]) reads every class of a name no
    /// import of which may be held.
    fn held(&self, level: usize, name: &str, lineages: &Lineages, reading: Reading) -> Held<'_> {
        let held = self.may_hold(level, name);
        let several = self.bindings(level, name).at(Point::End).held().len() > 1;
        if reading == Reading::V1 && held.iter().all(|one| one.what.imported().is_none()) {
            return Held::Classes(
                self.bindings(level, name)
                    .each()
                    .iter()
                    .filter_map(|one| one.what.class())
                    .collect(),
            );
        }
        if let [one] = held.as_slice()
            && !several
        {
            if let Some(slot) = one.what.class() {
                return Held::Classes(vec![slot]);
            }
            if let Some((module, imported)) = one.what.imported() {
                let alone = lineages.of_base(module, &[imported.to_owned()]);
                if one.direct && alone.is_none_or(|alone| alone.sure) {
                    let (_, items) =
                        collect::import(name, alone.map(|alone| &*alone.facts), lineages);
                    return Held::Import {
                        module,
                        name: imported,
                        statement: &one.at,
                        items: Box::new(items),
                    };
                }
            }
        }
        if held.is_empty() {
            return Held::Nothing;
        }
        let read = |one: &Bound| self.bound_as(level, name, one, lineages);
        let gives = held.iter().copied().find_map(|one| {
            let (by, items) = read(one)?;
            let may = match one.what.class() {
                Some(_) => !matches!(by, Collector::None(_)),
                None => items.gives(),
            };
            let around = items
                .header
                .filter(|why| matches!(why, Why::Around(_)))
                .map(Box::new);
            may.then_some(Gives { one, around })
        });
        let library = match gives {
            Some(_) => None,
            None => held
                .into_iter()
                .find(|one| read(one).is_some_and(|(_, items)| items.library)),
        };
        Held::Bound { gives, library }
    }

    /// How the class the binding `one` of `name` on `level` binds, or the import it is read
    /// as a class by, is collected; none for a binding of neither. It would give a test under
    /// the name, or may, where the class is collected, or the import takes a test, runs
    /// [`RUN_TEST`] or keeps its header ([`Index::held`]).
    fn bound_as(
        &self,
        level: usize,
        name: &str,
        one: &Bound,
        lineages: &Lineages,
    ) -> Option<(Collector, Items)> {
        if let Some(slot) = one.what.class() {
            let at = ClassAt { on: level, slot };
            let (class, body) = self.class_at(at)?;
            let read = self.collected(at, class, body, lineages);
            return Some((read.by, read.items));
        }
        let (module, imported) = one.what.imported()?;
        let alone = lineages.of_base(module, &[imported.to_owned()]);
        Some(collect::import(
            name,
            alone.map(|alone| &*alone.facts),
            lineages,
        ))
    }

    /// Whether the test `wanted`, sought with no base read, goes through a class with a
    /// base that is not trusted: only then may what its bases are change what a test found
    /// comes to.
    pub(super) fn through_traced(&self, wanted: &Wanted, reading: Reading) -> bool {
        let none = Lineages::default();
        let mut levels = vec![0usize];
        for class in &wanted.classes {
            let mut next = Vec::new();
            for &on in &levels {
                if self.levels[on].switch == Switch::Off {
                    continue;
                }
                let Held::Classes(slots) = self.held(on, class.as_str(), &none, reading) else {
                    continue;
                };
                for slot in slots {
                    let at = ClassAt { on, slot };
                    let Some((found, body)) = self.class_at(at) else {
                        continue;
                    };
                    if !self.collected(at, found, body, &none).by.enters() {
                        continue;
                    }
                    if self
                        .refs(at, found, ModuleKind::Module)
                        .iter()
                        .any(BaseRef::is_untrusted)
                    {
                        return true;
                    }
                    next.push(body);
                }
            }
            levels = next;
        }
        false
    }

    /// The classes whose bases are worth reading, each with its bases that are neither
    /// trusted nor `object`, in the order of the file: a class on a level that is read,
    /// whose bases may change what it is ([`Without::reads_bases`]), with such a base.
    /// They are the rows D, N1, C and M of the table of the module page of `py_test`. Only
    /// the body of a class whose nested classes may be entered is read for more
    /// ([`Without::descends`]): not the body of a class with a trusted base of its own, nor
    /// of a class of row C. Row X ([`Index::unnamed`]) is apart: its bases are read after
    /// these, in the second stage of the same walk.
    pub(super) fn traced(&self) -> Traced {
        self.stages().0
    }

    /// The classes of row X whose bases are read, each with its bases that are neither
    /// trusted nor `object`, in the order of the file: a class on a level that is read,
    /// whose name does not say, with no `test*` function of its own and no trusted base
    /// ([`Without::Unnamed`]). pytest's collector of a unittest case collects such a class
    /// when its bases reach a test case.
    pub(super) fn unnamed(&self) -> Traced {
        self.stages().1
    }

    /// The names the imports of the module level bind that are read as classes, each
    /// once, in the order of the file: the module and the name of each import by `from
    /// module import name [as local]` the module may hold when its code ends. Their bases
    /// are read in the third stage of the same walk, after the classes of
    /// [`Index::traced`] and [`Index::unnamed`].
    pub(super) fn imports_traced(&self) -> Vec<(ModuleRef, String)> {
        let mut asks = Asks::default();
        // A module level switched off makes nothing a test there, so no name is sought
        // through an import of it.
        if self
            .levels
            .first()
            .is_some_and(|level| level.switch == Switch::On)
        {
            self.level_imports(0, |_, module, name| asks.import(module, name));
        }
        asks.imports
    }

    /// The names the imports of the bodies of classes bind that are read as classes,
    /// each once, in the order of the file, but those [`Index::imports_traced`] gives:
    /// the module and the name of each such import on a level the walk of the classes
    /// goes into ([`Index::traced`]). What is known of such a class may make it one that
    /// enters no nested class, so some are read for nothing. Their bases are read in the
    /// fourth stage of the same walk, after the names of the module level.
    pub(super) fn class_imports_traced(&self) -> Vec<(ModuleRef, String)> {
        let module = self.imports_traced();
        let mut asks = Asks::default();
        let (.., walked) = self.stages();
        for level in walked.into_iter().filter(|&level| level != 0) {
            self.level_imports(level, |_, module, name| asks.import(module, name));
        }
        asks.imports.retain(|one| !module.contains(one));
        asks.imports
    }

    /// Gives `each` the local name, the module and the name of each import of `level` read
    /// as a class that the level may hold when its code ends, in the order of the file.
    fn level_imports<'s>(
        &'s self,
        level: usize,
        mut each: impl FnMut(&str, &'s ModuleRef, &'s str),
    ) {
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for (local, ..) in self.imported(level) {
            if !seen.insert(local.as_str()) {
                continue;
            }
            for (module, name) in self
                .may_hold(level, local)
                .into_iter()
                .filter_map(|one| one.what.imported())
            {
                each(local, module, name);
            }
        }
    }

    /// The classes of [`Index::traced`], then those of [`Index::unnamed`], and the
    /// levels the walk read (the module level and the body of each class that
    /// `Without::descends`, but one switched off), whose imports
    /// [`Index::class_imports_traced`] reads.
    fn stages(&self) -> (Traced, Traced, Vec<usize>) {
        let mut traced = Vec::new();
        let mut unnamed = Vec::new();
        let mut walked = Vec::new();
        let mut stack = vec![0usize];
        while let Some(at) = stack.pop() {
            let level = &self.levels[at];
            if level.switch == Switch::Off {
                continue;
            }
            walked.push(at);
            for (slot, thing) in level.slots.iter().enumerate() {
                let Entry::Class { class, level: body } = &thing.entry else {
                    continue;
                };
                let here = ClassAt { on: at, slot };
                let refs = self.refs(here, class, ModuleKind::Module);
                let without = self.row(class, *body, &refs);
                let into = if without.reads_bases() {
                    &mut traced
                } else if without == Without::Unnamed {
                    &mut unnamed
                } else {
                    continue;
                };
                if without.descends() {
                    stack.push(*body);
                }
                let untrusted: Vec<BaseRef> =
                    refs.into_iter().filter(BaseRef::is_untrusted).collect();
                if !untrusted.is_empty() {
                    into.push((here, untrusted));
                }
            }
        }
        traced.sort_by_key(|(at, _)| *at);
        unnamed.sort_by_key(|(at, _)| *at);
        walked.sort_unstable();
        (traced, unnamed, walked)
    }

    /// What the answers `lineages` so far ask, on each level they enter, read as
    /// `reading`: a class with a base that is not trusted and an import not read, the
    /// imports in the bodies of the bases of a class of the plain collector, the `def`s
    /// whose decorators are followed, those of the levels entered and those a unittest test
    /// case takes, and, for a class or an import switched off, the files loaded beside the
    /// test file. Nothing once each has an answer.
    pub(super) fn asks(&self, lineages: &Lineages, reading: Reading) -> Asks {
        let mut asks = Asks::default();
        // Each level entered, and whether its classes are.
        let mut stack = vec![(0usize, true)];
        while let Some((on, classes)) = stack.pop() {
            let level = &self.levels[on];
            if level.switch == Switch::Off {
                continue;
            }
            for (slot, thing) in level.slots.iter().enumerate() {
                match &thing.entry {
                    Entry::Test { unit, .. } => {
                        asks.member(&self.member(None, on, *unit), lineages);
                    }
                    Entry::NotTest => {}
                    Entry::Class { .. } if !classes => {}
                    Entry::Class { class, level: body } => {
                        let here = ClassAt { on, slot };
                        let held = reading == Reading::V1
                            || self
                                .may_hold(on, &thing.name)
                                .iter()
                                .any(|one| one.what.class() == Some(slot));
                        if !held {
                            continue;
                        }
                        if self.levels[*body].switch == Switch::Off {
                            // Its bases change nothing of it: only the files around may.
                            asks.beside(&self.collected(here, class, *body, lineages).by);
                            continue;
                        }
                        let Some(facts) = self.facts_of(here, lineages) else {
                            asks.class(here);
                            continue;
                        };
                        let by = self.collected(here, class, *body, lineages).by;
                        asks.beside(&by);
                        asks.open(&by, &facts, lineages);
                        if by.enters() {
                            stack.push((*body, by.enters_classes()));
                        }
                    }
                }
            }
            if !classes {
                continue;
            }
            self.level_imports(on, |local, module, name| {
                match lineages.of_base(module, &[name.to_owned()]) {
                    None => asks.import(module, name),
                    Some(alone) => {
                        let (by, _) = collect::import(local, Some(&*alone.facts), lineages);
                        let facts = collect::import_facts(Without::of_import(local), &alone.facts);
                        asks.beside(&by);
                        asks.open(&by, &facts, lineages);
                    }
                }
            });
        }
        asks
    }

    /// What the test `wanted` comes to under the current interpretation, given what is
    /// known of the classes ([`Index::find_as`]).
    pub(super) fn find(&self, wanted: &Wanted, lineages: &Lineages) -> Found {
        self.find_as(wanted, lineages, Reading::V2)
    }

    /// What the test `wanted` comes to, read as `reading`, given what is known of the
    /// classes: found, absent, or not told because something on the way may make it. Each
    /// case is looked at only on the levels on the way.
    ///
    /// Each segment is what a level collects under that name ([`Index::held`]). A class the
    /// plain collector takes, and one that may be one, is entered for what is sought in it;
    /// a unittest test case for its functions only: a name through a class nested in it is
    /// absent, but where that class starts with [`TEST_PREFIX`], which unittest's loader
    /// takes for a method.
    ///
    /// A function not found on the level of the class it is sought in is taken from the
    /// bases of that class when they give it by name (`collect::items`), that level defines
    /// nothing of the name ([`Index::defines`]), and the class is the one class on the way;
    /// where it is taken but one of those fails, it cannot be told, by the header of the
    /// class. An import read as a class has no level: a function it takes is found taken
    /// from it, with the class whose body the level of the import is.
    ///
    /// A name that starts with [`TEST_PREFIX`], or [`RUN_TEST`], sought in a class or an
    /// import none takes by its name, that reaches a class of a library
    /// ([`Items::library`]), cannot be told, by its header or its statement. Only here: a
    /// listing asks no name, and counts none.
    pub(super) fn find_as(&self, wanted: &Wanted, lineages: &Lineages, reading: Reading) -> Found {
        let mut levels = vec![Entered {
            level: 0,
            class: None,
            case: None,
        }];
        let mut makers = Makers::default();
        let last = wanted.classes.len().checked_sub(1);
        let function = wanted.function.as_str();
        // Whether a class of a library may define the function as a test.
        let of_library = function.starts_with(TEST_PREFIX) || function == RUN_TEST;
        // The classes the function is sought in that take it from their bases.
        let mut taken: Vec<(ClassAt, Maker)> = Vec::new();
        // Each import read as a class that takes it, with its statement.
        let mut imported: Vec<(TakenFrom, Maker)> = Vec::new();
        for (nth, class) in wanted.classes.iter().enumerate() {
            let is_last = Some(nth) == last;
            let mut next = Vec::new();
            for here in &levels {
                self.collect(here.level, Sought::Class, lineages, &mut makers);
                if self.levels[here.level].switch == Switch::Off {
                    continue;
                }
                match self.held(here.level, class.as_str(), lineages, reading) {
                    Held::Nothing => {}
                    Held::Bound { gives, library } => {
                        Self::add_bound(class.as_str(), gives.as_ref(), Sought::Class, &mut makers);
                        if is_last
                            && of_library
                            && let Some(one) = library
                        {
                            makers.keep_for(&one.at, Some(&Why::Library));
                        }
                    }
                    Held::Import {
                        module,
                        name,
                        statement,
                        items,
                    } => {
                        let counted = Self::is_counted(class.as_str(), Sought::Class);
                        if counted {
                            makers.explain_around(statement, items.header.as_ref());
                        } else {
                            makers.keep_for(statement, items.header.as_ref());
                        }
                        if is_last && !counted && function == RUN_TEST {
                            makers.keep_run(statement, None, items.run_test.as_ref());
                        }
                        if is_last && !counted && items.untold.contains(function) {
                            makers.keep_for(statement, Some(&Why::Decorated));
                        }
                        if is_last && of_library && items.library {
                            makers.keep_for(statement, Some(&Why::Library));
                        }
                        if is_last && items.taken.contains(function) {
                            imported.push((
                                TakenFrom::Import {
                                    within: here.class,
                                    module: module.clone(),
                                    name: name.to_owned(),
                                },
                                statement.clone(),
                            ));
                        }
                    }
                    Held::Classes(slots) => {
                        for slot in slots {
                            let at = ClassAt {
                                on: here.level,
                                slot,
                            };
                            let Some((found, body)) = self.class_at(at) else {
                                continue;
                            };
                            let read = self.collected(at, found, body, lineages);
                            if read.by == Collector::Case && !is_last {
                                // Entered for its functions only, and a class is sought in
                                // it: unittest's loader takes one named like a test.
                                if let Some(inner) = wanted.classes.get(nth + 1)
                                    && let Some(header) =
                                        self.test_class(found, body, inner.as_str(), &read)
                                {
                                    makers.add_ref(header);
                                }
                                continue;
                            }
                            found.keep(&read, &mut makers);
                            if !read.by.enters() {
                                if is_last && of_library && read.items.library {
                                    makers.keep_for(&found.header, Some(&Why::Library));
                                }
                                continue;
                            }
                            if is_last {
                                if function == RUN_TEST {
                                    makers.keep_run(
                                        &found.header,
                                        self.bindings(body, RUN_TEST).first().map(|one| &one.at),
                                        read.items.run_test.as_ref(),
                                    );
                                }
                                if read.items.untold.contains(function) {
                                    makers.keep_for(&found.header, Some(&Why::Decorated));
                                }
                                if read.items.taken.contains(function) {
                                    taken.push((at, found.header.clone()));
                                }
                            }
                            next.push(Entered {
                                level: body,
                                class: Some(at),
                                case: read.facts.filter(|_| read.by == Collector::Case),
                            });
                        }
                    }
                }
            }
            levels = next;
            // Taken from an import only where it is the one thing of the segment on the
            // way: beside a class of the name, or another import that takes it, which test
            // it is cannot be told.
            if levels.is_empty()
                && let [(from, _)] = imported.as_slice()
            {
                return Found::Taken(Taken {
                    from: from.clone(),
                    function: function.to_owned(),
                });
            }
            for (_, statement) in &imported {
                makers.add_ref(statement);
            }
            if levels.is_empty() {
                return Self::unfound(makers);
            }
        }
        let mut spans = Vec::new();
        let mut untold = false;
        for here in &levels {
            self.collect(here.level, Sought::Function, lineages, &mut makers);
            if self.levels[here.level].switch == Switch::Off {
                continue;
            }
            match self.on_level(here.level, function, here.case.as_deref(), lineages) {
                OnLevel::Tests(found) => spans.extend(found),
                OnLevel::Untold(statement) => {
                    untold = true;
                    makers.add(statement);
                }
                OnLevel::Nothing => {}
            }
        }
        spans.sort_by_key(|s| s.start);
        if untold {
            return Self::unfound(makers);
        }
        if !spans.is_empty() {
            return Found::Text(spans);
        }
        // Taken where the one level it is sought on defines nothing of the name, by the
        // one reading of that ([`Index::defines`]).
        let defines_nothing =
            |here: &Entered| self.defines(here.level, function) == Defines::Nothing;
        match taken.as_slice() {
            [(class, _)]
                if levels.len() == 1
                    && imported.is_empty()
                    && levels.iter().all(defines_nothing) =>
            {
                return Found::Taken(Taken {
                    from: TakenFrom::Class(*class),
                    function: function.to_owned(),
                });
            }
            // A twin, or what its level holds, leaves which test it is untold.
            _ => {
                for (_, header) in &taken {
                    makers.add_ref(header);
                }
            }
        }
        Self::unfound(makers)
    }

    /// The statement that may make a class `name` nested in the unittest test case `class`,
    /// collected as `read`, a test: where the name starts with [`TEST_PREFIX`] and its body
    /// (`body`) or a base of it binds it by `class`, as unittest's loader takes it for a
    /// method.
    fn test_class<'s>(
        &'s self,
        class: &'s Class,
        body: usize,
        name: &str,
        read: &Collected,
    ) -> Option<&'s Maker> {
        let Some(ClassFacts::Read(facts)) = read.facts.as_deref() else {
            return None;
        };
        if !facts
            .tests
            .get(name)
            .is_some_and(|found| found.may_find(&Member::Class))
        {
            return None;
        }
        Some(self.nested_class(body, name).unwrap_or(&class.header))
    }

    /// The header of the first class `name` on `level`.
    fn nested_class(&self, level: usize, name: &str) -> Option<&Maker> {
        self.levels[level]
            .named_at(name)
            .find_map(|(_, entry)| match entry {
                Entry::Class { class, .. } => Some(&class.header),
                Entry::Test { .. } | Entry::NotTest => None,
            })
    }

    /// What `name`, sought as a function, is on `level`: the body of the unittest test case
    /// of which `case` is known, where it is one, whose bases then count too. The same on
    /// every level pytest collects functions on: a `def` is a test where its decorators
    /// leave it one, no test where they leave no callable, and untold else, or where one
    /// `def` of the name is a test and another is none. In a unittest test case, a class of
    /// the name is taken for a method, and cannot be told.
    fn on_level(
        &self,
        level: usize,
        name: &str,
        case: Option<&ClassFacts>,
        lineages: &Lineages,
    ) -> OnLevel {
        let mut spans = Vec::new();
        let mut members: BTreeSet<Member> = BTreeSet::new();
        let mut decorated: Option<Maker> = None;
        for (_, entry) in self.levels[level].named_at(name) {
            match entry {
                Entry::Test { span, unit } => {
                    let member = lineages.member(&self.member(None, level, *unit));
                    if member != Member::Test && decorated.is_none() {
                        decorated = self
                            .decorators(level, *unit)
                            .find_map(|(one, _)| one.statement().cloned());
                    }
                    members.insert(member);
                    spans.push(*span);
                }
                Entry::NotTest => {}
                Entry::Class { class, .. } => {
                    if case.is_some() && name.starts_with(TEST_PREFIX) {
                        return OnLevel::Untold(class.header.clone());
                    }
                }
            }
        }
        if spans.is_empty() {
            return OnLevel::Nothing;
        }
        if let Some(ClassFacts::Read(facts)) = case
            && let Some(found) = facts.tests.get(name)
        {
            members.extend(found.values.iter().map(|one| lineages.member(one)));
        }
        match decorated {
            Some(statement) if collect::is_untold(&members) => OnLevel::Untold(statement),
            _ if members.contains(&Member::Test) => OnLevel::Tests(spans),
            _ => OnLevel::Nothing,
        }
    }

    /// Whether a binding of `name` counts already as a statement that may make what is
    /// sought, by its name alone ([`binding_may_make`]): an import of such a name then adds
    /// no statement of its own.
    fn is_counted(name: &str, sought: Sought) -> bool {
        binding_may_make(name).is_some_and(|kind| sought == Sought::Any || sought == kind)
    }

    /// Adds the binding of `name` that may give a test beside another, when one may.
    fn add_bound(name: &str, gives: Option<&Gives<'_>>, sought: Sought, makers: &mut Makers) {
        let Some(Gives { one, around }) = gives else {
            return;
        };
        let class = one.what.class().is_some();
        let counted = !class && Self::is_counted(name, sought);
        match around.as_deref() {
            why @ Some(_) if counted => makers.explain_around(&one.at, why),
            why @ Some(_) => makers.keep_for(&one.at, why),
            None if class => makers.add_bound_class(one.at.clone()),
            None if counted => {}
            None => makers.add_bound(one.at.clone()),
        }
    }

    /// What may make what is sought on the level `at`, given what is known of the classes:
    /// each statement of it that may, in the order of the file, but an import of a name
    /// that starts with `Test` that goes ([`Index::import_goes`]).
    fn collect(&self, at: usize, sought: Sought, lineages: &Lineages, into: &mut Makers) {
        for makers in self.levels[at].sought(sought) {
            for made in &makers.first {
                match made {
                    LevelMaker::Statement(maker) => into.add_ref(maker),
                    LevelMaker::Import {
                        local,
                        place,
                        maker,
                    } => {
                        if !self.import_goes(local, *place, lineages) {
                            into.add_ref(maker);
                        }
                    }
                }
            }
            // [`SHOWN`] statements came before these, so none of them is shown.
            let stay = makers
                .more_imports
                .iter()
                .filter(|(local, place)| !self.import_goes(local, *place, lineages))
                .count();
            into.count(makers.more.saturating_add(stay));
        }
    }

    /// Whether the import at `place` that binds `local`, a name that starts with `Test`, on
    /// the module level is no statement that may make a test: the module does not hold it
    /// when its code ends; or the class it is read as keeps no header and runs no
    /// [`RUN_TEST`] (the functions it takes are its names); or, where it may be held beside
    /// another binding, none of them would give a test. The module level alone: on another
    /// level such an import stays whatever it binds.
    fn import_goes(&self, local: &str, place: Place, lineages: &Lineages) -> bool {
        if !self.may_hold(0, local).iter().any(|one| one.place == place) {
            return true;
        }
        match self.held(0, local, lineages, Reading::V2) {
            Held::Import { items, .. } => {
                items.header.is_none() && items.run_test.is_none() && items.untold.is_empty()
            }
            Held::Bound { gives, .. } => gives.is_none(),
            Held::Classes(_) | Held::Nothing => true,
        }
    }

    /// What the lookup of the function `function` in the class whose segments are
    /// `classes` comes to ([`Index::find`]): the one rule, so that a listing lists a taken
    /// name exactly where the lookup of it in the index finds it taken, and is a part
    /// where it cannot tell. Whether the text of a name taken can be told (the order of
    /// the classes of its class, the files they are in) is the holding walk's, which a
    /// listing does not run, as for a test of a class's own level. None for a segment that
    /// is no identifier: no name can be asked of it, and the listing lists it as any name
    /// it cannot write.
    fn taken_as(&self, classes: &[String], function: &str, lineages: &Lineages) -> Option<Found> {
        let classes: Vec<Ident> = classes
            .iter()
            .map(|c| Ident::new(c))
            .collect::<Result<_, _>>()
            .ok()?;
        let function = Ident::new(function).ok()?;
        Some(self.find(&Wanted { classes, function }, lineages))
    }

    fn unfound(makers: Makers) -> Found {
        if makers.is_empty() {
            Found::Absent
        } else {
            Found::CannotTell(makers)
        }
    }

    /// Every test of every level that is read, and everything that may make more, given
    /// what is known of the classes, read as [`Index::find`] reads a name: what a level
    /// collects under each name, the functions a class takes from its bases where their
    /// lookup finds them taken, and, where one of them cannot be told, the file a part.
    pub(super) fn tests(&self, lineages: &Lineages) -> Listed {
        let mut out = Listing::default();
        let mut stack = vec![LevelListed {
            level: 0,
            path: Vec::new(),
            classes: true,
            case: None,
        }];
        while let Some(LevelListed {
            level: at,
            path,
            classes,
            case,
        }) = stack.pop()
        {
            let sought = if classes {
                Sought::Any
            } else {
                Sought::Function
            };
            self.collect(at, sought, lineages, &mut out.makers);
            let level = &self.levels[at];
            if level.switch == Switch::Off {
                continue;
            }
            // The names told once, whatever how many things of the level have them.
            let mut seen: BTreeSet<&str> = BTreeSet::new();
            // The tests that cannot be told, told once: apart from `seen`, as a fixture or a
            // class of the name may come before the test.
            let mut untold: BTreeSet<&str> = BTreeSet::new();
            for slot in &level.slots {
                let first = seen.insert(slot.name.as_str());
                match &slot.entry {
                    Entry::Test { .. } => {
                        match self.on_level(at, &slot.name, case.as_deref(), lineages) {
                            OnLevel::Tests(_) => out.name(&path, &slot.name),
                            OnLevel::Untold(statement) => {
                                if untold.insert(slot.name.as_str()) {
                                    out.makers.add(statement);
                                }
                            }
                            OnLevel::Nothing => {}
                        }
                    }
                    Entry::NotTest => {}
                    Entry::Class { class, .. } if !classes => {
                        // unittest's loader takes a class named like a test for a method.
                        if case.is_some() && first && slot.name.starts_with(TEST_PREFIX) {
                            out.makers.add_ref(&class.header);
                        }
                    }
                    Entry::Class { .. } if !first => {}
                    Entry::Class { .. } => {
                        match self.held(at, &slot.name, lineages, Reading::V2) {
                            Held::Classes(slots) => {
                                for slot in slots {
                                    let here = ClassAt { on: at, slot };
                                    if let Some(next) =
                                        self.list_class(here, &path, lineages, &mut out)
                                    {
                                        stack.push(next);
                                    }
                                }
                            }
                            // The imports say what the name lists, below.
                            Held::Import { .. } | Held::Nothing => {}
                            Held::Bound { gives, .. } => {
                                let import = self
                                    .imported(at)
                                    .iter()
                                    .any(|(local, ..)| *local == slot.name);
                                if !import {
                                    Self::add_bound(
                                        &slot.name,
                                        gives.as_ref(),
                                        sought,
                                        &mut out.makers,
                                    );
                                }
                            }
                        }
                    }
                }
            }
            if classes {
                self.list_imports(at, &path, lineages, &mut out);
            }
        }
        if out.makers.is_empty() {
            out.makers.absorb(&out.untaken);
        }
        Listed {
            names: out.names,
            makers: out.makers,
        }
    }

    /// Lists what the class at `at`, under the segments `path`, takes from its bases, and
    /// what may make more through it; and gives its level, when it is entered.
    fn list_class(
        &self,
        at: ClassAt,
        path: &[String],
        lineages: &Lineages,
        out: &mut Listing,
    ) -> Option<LevelListed> {
        let (class, body) = self.class_at(at)?;
        let read = self.collected(at, class, body, lineages);
        class.keep(&read, &mut out.makers);
        if !read.by.enters() {
            return None;
        }
        out.makers.keep_run(
            &class.header,
            self.bindings(body, RUN_TEST).first().map(|one| &one.at),
            read.items.run_test.as_ref(),
        );
        if !read.items.untold.is_empty() {
            out.makers.keep_for(&class.header, Some(&Why::Decorated));
        }
        let mut inner = path.to_vec();
        inner.push(class.name.clone());
        self.list_taken(&inner, &read.items, lineages, out);
        Some(LevelListed {
            level: body,
            path: inner,
            classes: read.by.enters_classes(),
            case: read.facts.filter(|_| read.by == Collector::Case),
        })
    }

    /// Lists each test function `items` takes under the segments `path`, where its lookup
    /// finds it taken, else what leaves it untold.
    fn list_taken(&self, path: &[String], items: &Items, lineages: &Lineages, out: &mut Listing) {
        for function in &items.taken {
            match self.taken_as(path, function, lineages) {
                Some(Found::Taken(_)) | None => out.name(path, function),
                Some(Found::CannotTell(made)) => out.untaken.absorb(&made),
                Some(Found::Text(_) | Found::Absent) => {}
            }
        }
    }

    /// What the imports of the level `level` read as classes list, each name once in the
    /// order of the file, under the segments `path` of the classes around (none for the
    /// module level). Called for each level entered for its classes.
    fn list_imports(&self, level: usize, path: &[String], lineages: &Lineages, out: &mut Listing) {
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for (local, ..) in self.imported(level) {
            if !seen.insert(local.as_str()) {
                continue;
            }
            match self.held(level, local, lineages, Reading::V2) {
                Held::Import {
                    statement, items, ..
                } => {
                    if Self::is_counted(local, Sought::Any) {
                        out.makers.explain_around(statement, items.header.as_ref());
                    } else {
                        out.makers.keep_for(statement, items.header.as_ref());
                        out.makers
                            .keep_run(statement, None, items.run_test.as_ref());
                        if !items.untold.is_empty() {
                            out.makers.keep_for(statement, Some(&Why::Decorated));
                        }
                    }
                    let mut inner = path.to_vec();
                    inner.push(local.clone());
                    self.list_taken(&inner, &items, lineages, out);
                }
                Held::Bound { gives, .. } => {
                    Self::add_bound(local, gives.as_ref(), Sought::Any, &mut out.makers);
                }
                // A class the level holds is listed with the things of the level.
                Held::Classes(_) | Held::Nothing => {}
            }
        }
    }
}

/// A level entered for a listing.
#[derive(Debug)]
struct LevelListed {
    level: usize,
    /// The segments of the classes around it; none for the module level.
    path: Vec<String>,
    /// Whether its classes are entered.
    classes: bool,
    /// What is known of the class whose body it is, where it is a unittest test case.
    case: Option<Arc<ClassFacts>>,
}

/// A listing in the making.
#[derive(Debug, Default)]
struct Listing {
    names: Vec<Vec<String>>,
    makers: Makers,
    /// What leaves a name taken from the bases untold, counted only where nothing else
    /// makes the file a part (it is often a statement counted there already).
    untaken: Makers,
}

impl Listing {
    /// The test `function` under the segments `path`.
    fn name(&mut self, path: &[String], function: &str) {
        let mut name = path.to_vec();
        name.push(function.to_owned());
        self.names.push(name);
    }
}

/// What a block opened by a header is, once its first line comes.
#[derive(Debug)]
struct Block {
    /// The level its statements are on, none when they are on no level (the body of a
    /// function, or of a class that is on none).
    level: Option<usize>,
    /// The test whose suite this is, to give its end.
    of_test: Option<(usize, usize)>,
    /// The unit whose suite this is (its level, and its place among the units of that
    /// level), to give its end.
    unit: Option<(usize, usize)>,
    /// Whether its statements are statements of the level itself, outside every
    /// compound block: the module body and a class body, not a block of an `if`,
    /// `try`, `for` and the like, nor a block on no level.
    direct: bool,
}

impl Block {
    /// The block of a suite on no level.
    fn on_none() -> Self {
        Self {
            level: None,
            of_test: None,
            unit: None,
            direct: false,
        }
    }
}

/// What the decorators before a `def` or a `class` are.
#[derive(Debug, Clone)]
struct Decorators {
    first: usize,
    fixture: Fixture,
    /// What the first decorator that makes a fixture says of it.
    mark: Option<FixtureMark>,
    /// Whether each of them is `pytest.mark.<name>`, with `(…)` or not.
    marks_only: bool,
    /// Each of them, in the order written.
    each: Vec<Decorator>,
}

/// Whether a decorator makes its function a fixture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fixture {
    No,
    Yes,
}

const ASSIGNMENTS: &[&str] = &[
    "+=", "-=", "*=", "/=", "//=", "%=", "**=", ">>=", "<<=", "&=", "|=", "^=", "@=",
];

/// The compound statements whose blocks are part of a level.
const COMPOUND: &[&str] = &[
    "if", "elif", "else", "try", "except", "finally", "for", "while", "with",
];

/// The attribute pytest reads before it collects a class or a module.
const TEST_SWITCH: &str = "__test__";

/// The hook Python calls, through the order of the bases, for every class built on the
/// class that binds it.
const INIT_SUBCLASS: &str = "__init_subclass__";

/// The hook of pytest that chooses the collector of a class.
const MAKE_ITEM: &str = "pytest_pycollect_makeitem";

/// The scan of one file: its tokens, and the index it builds.
struct Scan<'a, 'b> {
    t: &'a Tokens<'b>,
    index: Index,
    /// Whether the statement read is a statement of its level itself ([`Block::direct`]).
    direct: bool,
    /// Where the statement read is.
    place: Place,
}

impl<'a, 'b> Scan<'a, 'b> {
    fn new(t: &'a Tokens<'b>) -> Self {
        Self {
            t,
            index: Index {
                levels: vec![Level::new(None, None)],
                unittest: BTreeSet::new(),
                from_unittest: BTreeMap::new(),
                imports: Vec::new(),
                calls: Vec::new(),
                plugins: Vec::new(),
                sets: false,
                switches: None,
            },
            direct: true,
            place: Place(0),
        }
    }

    fn run(mut self) -> Index {
        let n = self.t.len();
        let mut blocks: Vec<Block> = vec![Block {
            level: Some(0),
            of_test: None,
            unit: None,
            direct: true,
        }];
        let mut pending: Option<Block> = None;
        let mut decorators: Option<Decorators> = None;
        let mut i = 0;
        while i < n {
            match self.t.kind(i) {
                Some(Tk::Indent) => {
                    blocks.push(pending.take().unwrap_or_else(Block::on_none));
                    i += 1;
                }
                Some(Tk::Dedent) => {
                    if blocks.len() > 1
                        && let Some(block) = blocks.pop()
                    {
                        if let Some((level, slot)) = block.of_test
                            && let Some(Slot {
                                entry: Entry::Test { span, .. },
                                ..
                            }) = self.index.levels[level].slots.get_mut(slot)
                        {
                            span.end = i;
                        }
                        if let Some((level, unit)) = block.unit
                            && let Some(unit) = self.index.levels[level].units.get_mut(unit)
                        {
                            unit.span.end = i;
                        }
                    }
                    i += 1;
                }
                Some(Tk::Newline) => i += 1,
                _ => {
                    let end = self.line_end(i);
                    let level = blocks.last().and_then(|b| b.level);
                    self.direct = blocks.last().is_some_and(|b| b.direct);
                    pending = self.line(i, end, level, &mut decorators);
                    i = end + 1;
                }
            }
        }
        self.read_decorators();
        self.index.calls = self.calls();
        self.index.sets = self.index.levels.iter().any(|level| level.sets);
        self.index.switches = self.switches();
        self.index
    }

    /// The first statement of the file, the bodies of functions among them, that may set
    /// the `__test__` of a class of another file, or install what may:
    ///
    /// - a store into an attribute `__test__` or `__init_subclass__` (an assignment in any
    ///   form, a target of `for` or `with`, a `del`), but one target alone given the literal
    ///   `False`, which switches off;
    /// - a string that names one ([`Scan::names_switch`]);
    /// - a `def` of [`MAKE_ITEM`], wherever it is, or a binding of it on the module level.
    ///
    /// A binding of either name in a body, or on the module level, is of that class or of
    /// the module itself, and is none.
    fn switches(&self) -> Option<Maker> {
        let n = self.t.len();
        let mut i = 0;
        let mut written: Option<(usize, Maker)> = None;
        while i < n && written.is_none() {
            match self.t.kind(i) {
                Some(Tk::Newline | Tk::Indent | Tk::Dedent) | None => i += 1,
                Some(_) => {
                    let end = self.line_end(i);
                    written = self
                        .line_parts(i, end)
                        .into_iter()
                        .find(|&(a, b)| self.may_switch(a, b))
                        .map(|(a, b)| (a, self.maker(a, b)));
                    i = end + 1;
                }
            }
        }
        let hook = self
            .index
            .bindings(0, MAKE_ITEM)
            .first()
            .map(|one| (one.place.0, one.at.clone()));
        match (written, hook) {
            (Some(written), Some(hook)) if hook.0 < written.0 => Some(hook),
            (written, hook) => written.or(hook),
        }
        .map(|(_, maker)| maker)
    }

    /// The statements of the line `s..e`: the header of a compound statement, of a `def` or
    /// of a `class` up to its colon, and each statement after it.
    fn line_parts(&self, s: usize, e: usize) -> Vec<(usize, usize)> {
        let at = self.keyword_at(s, e);
        let heads = self.t.kind(at) == Some(Tk::Name)
            && match self.t.text(at) {
                "def" | "class" => true,
                "match" | "case" => self.is_soft_compound(at, e),
                word => COMPOUND.contains(&word),
            };
        match heads.then(|| self.block_colon(at, e)).flatten() {
            Some(colon) => {
                let mut parts = vec![(s, colon)];
                parts.extend(self.statements(colon + 1, e));
                parts
            }
            None => self.statements(s, e),
        }
    }

    /// The first word of the statement on `s..e`, past an `async`.
    fn keyword_at(&self, s: usize, e: usize) -> usize {
        if self.t.is_name(s, "async") && s + 1 < e {
            s + 1
        } else {
            s
        }
    }

    /// Whether the statement, or the header, on `s..e` may set the `__test__` of a class of
    /// another file ([`Scan::switches`]).
    fn may_switch(&self, s: usize, e: usize) -> bool {
        let at = self.keyword_at(s, e);
        if self.t.is_name(at, "def") && self.t.is_name(at + 1, MAKE_ITEM) {
            return true;
        }
        if self.stores_switch(at, e) {
            return true;
        }
        // The brackets open at each token, counted once from the start of the statement.
        let mut open: Vec<usize> = Vec::new();
        for i in s..e {
            match self.t.kind(i) {
                Some(Tk::Op) => match self.t.text(i) {
                    "(" | "[" | "{" => open.push(i),
                    ")" | "]" | "}" => {
                        open.pop();
                    }
                    _ => {}
                },
                Some(Tk::Str | Tk::Template)
                    if self.names_switch(i, open.last().copied(), s, e) =>
                {
                    return true;
                }
                _ => {}
            }
        }
        false
    }

    /// Whether the statement on `s..e` stores into an attribute `__test__` or
    /// `__init_subclass__`, but for one target alone given the literal `False`.
    fn stores_switch(&self, s: usize, e: usize) -> bool {
        match self.t.text(s) {
            "del" => return !self.switch_targets(s + 1, e).is_empty(),
            "for" => {
                let end = self.top(s + 1, e).find(|&i| self.t.is_name(i, "in"));
                return !self.switch_targets(s + 1, end.unwrap_or(e)).is_empty();
            }
            "with" => {
                return (s..e).filter(|&i| self.t.is_name(i, "as")).any(|i| {
                    let end = if self.t.is_op(i + 1, "(") {
                        self.close_of(i + 1, e).map_or(e, |close| close + 1)
                    } else {
                        (i + 1..e)
                            .find(|&j| self.t.is_op(j, ",") || self.t.is_name(j, "as"))
                            .unwrap_or(e)
                    };
                    !self.switch_targets(i + 1, end).is_empty()
                });
            }
            _ => {}
        }
        // The `=` of a default of a `lambda` is none of the statement.
        let tops: Vec<usize> = self
            .top(s, e)
            .take_while(|&i| !self.t.is_name(i, "lambda"))
            .collect();
        let equals: Vec<usize> = tops
            .iter()
            .copied()
            .filter(|&i| self.t.is_op(i, "="))
            .collect();
        let Some(&last) = equals.last() else {
            return tops
                .iter()
                .copied()
                .find(|&i| self.t.kind(i) == Some(Tk::Op) && ASSIGNMENTS.contains(&self.t.text(i)))
                .is_some_and(|op| !self.switch_targets(s, op).is_empty());
        };
        let targets = self.switch_targets(s, last);
        let alone = equals.len() == 1
            && !self.t.is_op(s, "*")
            && !tops.iter().any(|&i| i < last && self.t.is_op(i, ","));
        let off = alone && e == last + 2 && self.t.is_name(last + 1, "False");
        targets
            .iter()
            .any(|&i| !off || self.t.is_name(i, INIT_SUBCLASS))
    }

    /// The attributes `__test__` and `__init_subclass__` that end a target of `a..b`: not
    /// one looked through, nor one read inside a call or a subscript.
    fn switch_targets(&self, a: usize, b: usize) -> Vec<usize> {
        let mut found = Vec::new();
        let mut trailer = 0usize;
        let mut stack: Vec<bool> = Vec::new();
        for i in a..b {
            match self.t.kind(i) {
                Some(Tk::Op) => match self.t.text(i) {
                    "(" | "[" | "{" => {
                        let after_value = i > a
                            && (self.t.kind(i - 1) == Some(Tk::Name)
                                || self.t.is_op(i - 1, ")")
                                || self.t.is_op(i - 1, "]"));
                        stack.push(after_value);
                        trailer += usize::from(after_value);
                    }
                    ")" | "]" | "}" => trailer -= usize::from(stack.pop() == Some(true)),
                    _ => {}
                },
                Some(Tk::Name) => {
                    let goes_on = [".", "[", "("].iter().any(|op| self.t.is_op(i + 1, op));
                    if trailer == 0
                        && i > a
                        && self.t.is_op(i - 1, ".")
                        && !goes_on
                        && [TEST_SWITCH, INIT_SUBCLASS].contains(&self.t.text(i))
                    {
                        found.push(i);
                    }
                }
                _ => {}
            }
        }
        found
    }

    /// Whether the string at `i` of the statement `s..e`, in the innermost bracket `open`,
    /// names an attribute `__test__` or `__init_subclass__` something may set: the name
    /// alone, or after a `.`. None as an argument of `getattr` or `hasattr`, which read it,
    /// nor, for `__test__`, of a call whose last name is `setattr` that gives it the literal
    /// `False`.
    fn names_switch(&self, i: usize, open: Option<usize>, s: usize, e: usize) -> bool {
        let text = strip_quotes(self.t.text(i));
        let named = text.rsplit('.').next().unwrap_or_default();
        if named != TEST_SWITCH && named != INIT_SUBCLASS {
            return false;
        }
        let Some(open) = open else {
            return true;
        };
        if open == s || !self.t.is_op(open, "(") || self.t.kind(open - 1) != Some(Tk::Name) {
            return true;
        }
        match self.t.text(open - 1) {
            "getattr" | "hasattr" => open >= s + 2 && self.t.is_op(open - 2, "."),
            "setattr" => named != TEST_SWITCH || !self.gives_false(open, i, e),
            _ => true,
        }
    }

    /// Whether the call of a `setattr` whose `(` is at `open`, before `e`, gives the
    /// attribute the string at `name` names the literal `False`: by its place, the one after
    /// the string where it is the first argument or the second, or by `value=`. One that
    /// cannot be told gives another.
    fn gives_false(&self, open: usize, name: usize, e: usize) -> bool {
        let Some(close) = self.close_of(open, e) else {
            return false;
        };
        let mut placed: Vec<(usize, usize)> = Vec::new();
        let mut by_name: Option<(usize, usize)> = None;
        for (a, b) in self.elements(open + 1, close) {
            if self.t.is_op(a, "*") || self.t.is_op(a, "**") {
                return false;
            }
            if self.t.kind(a) == Some(Tk::Name) && self.t.is_op(a + 1, "=") {
                if self.t.text(a) == "value" {
                    by_name = Some((a + 2, b));
                }
            } else {
                placed.push((a, b));
            }
        }
        let value = match placed.iter().position(|&one| one == (name, name + 1)) {
            Some(at @ (0 | 1)) => placed.get(at + 1).copied().or(by_name),
            Some(_) | None => None,
        };
        value.is_some_and(|(a, b)| b == a + 1 && self.t.is_name(a, "False"))
    }

    /// What each `def` of the module level gives back as a decorator, read once the file is
    /// scanned, as its suite and the imports of the file are known then.
    fn read_decorators(&mut self) {
        let wraps = |parts: &[&str]| -> bool {
            let names: Vec<String> = parts.iter().map(|part| (*part).to_owned()).collect();
            matches!(
                self.index
                    .name_ref(&names, ModuleKind::Module, Point::End, Want::Value),
                BaseRef::There { module, name }
                    if module.dots == 0 && module.names == ["functools"] && name == ["wraps"]
            )
        };
        let told: Vec<Option<Returned>> = self
            .index
            .units(0)
            .iter()
            .map(|unit| match &unit.kind {
                UnitKind::Def { decorators, .. } => Some(given::returned(
                    self.t,
                    unit.span,
                    unit.head_end,
                    decorators.is_empty(),
                    &wraps,
                )),
                UnitKind::Class { .. } => None,
            })
            .collect();
        if let Some(level) = self.index.levels.first_mut() {
            for (unit, told) in level.units.iter_mut().zip(told) {
                if let UnitKind::Def { returned, .. } = &mut unit.kind {
                    *returned = told;
                }
            }
        }
    }

    /// The index of the `Newline` that ends the line from `from`, or the end.
    fn line_end(&self, from: usize) -> usize {
        let mut i = from;
        while i < self.t.len() && self.t.kind(i) != Some(Tk::Newline) {
            i += 1;
        }
        i
    }

    /// The statement or header on the tokens `s..e` of a line on `level`, and the
    /// block its colon opens.
    fn line(
        &mut self,
        s: usize,
        e: usize,
        level: Option<usize>,
        decorators: &mut Option<Decorators>,
    ) -> Option<Block> {
        self.place = Place(s);
        if self.t.is_op(s, "@") {
            let fixture = self.decorator_is_fixture(s + 1, e);
            let mark = match fixture {
                Fixture::Yes => Some(self.fixture_mark(s + 1, e)),
                Fixture::No => None,
            };
            let pytest_mark = self.decorator_is_pytest_mark(s + 1, e);
            let written = if pytest_mark {
                Decorator::Mark
            } else if fixture == Fixture::Yes {
                Decorator::Fixture
            } else {
                self.decorator(s, e)
            };
            match decorators {
                Some(d) => {
                    if fixture == Fixture::Yes {
                        d.fixture = Fixture::Yes;
                    }
                    if d.mark.is_none() {
                        d.mark = mark;
                    }
                    d.marks_only &= pytest_mark;
                    d.each.push(written);
                }
                None => {
                    *decorators = Some(Decorators {
                        first: s,
                        fixture,
                        mark,
                        marks_only: pytest_mark,
                        each: vec![written],
                    });
                }
            }
            return None;
        }
        let decorated = decorators.take();
        let mut at = s;
        if self.t.is_name(at, "async") && at + 1 < e {
            at += 1;
        }
        let keyword = if self.t.kind(at) == Some(Tk::Name) {
            self.t.text(at)
        } else {
            ""
        };
        match keyword {
            "def" => self.def(s, at, e, level, decorated),
            "class" => self.class(s, at, e, level, decorated),
            _ if COMPOUND.contains(&keyword) => self.compound(at, e, level),
            "match" | "case" if self.is_soft_compound(at, e) => self.compound(at, e, level),
            _ => {
                let statements = self.statements(s, e);
                // An import is kept wherever it is: in the body of a `def` too.
                for &(a, b) in &statements {
                    self.import_fact(a, b);
                }
                if let Some(level) = level {
                    for (a, b) in statements {
                        self.simple(level, a, b);
                    }
                }
                None
            }
        }
    }

    /// The decorator on the line `s..e`, its `@` first, that is no mark and no fixture.
    fn decorator(&self, s: usize, e: usize) -> Decorator {
        let at = self.maker(s, e);
        let (names, called) = match self.value(s + 1, e) {
            Value::Alias(names) => (names, false),
            Value::Call(names) => (names, true),
            Value::NoClass | Value::Unread => return Decorator::Unnamed(at),
        };
        Decorator::Named { names, called, at }
    }

    /// The expression on `a..b`, as far as it is read.
    fn value(&self, a: usize, b: usize) -> Value {
        if a >= b {
            return Value::Unread;
        }
        let literal = |i: usize| {
            matches!(
                self.t.kind(i),
                Some(Tk::Number | Tk::Str | Tk::Bytes | Tk::Template)
            )
        };
        let constant = b == a + 1
            && ["None", "True", "False"]
                .iter()
                .any(|word| self.t.is_name(a, word));
        let display =
            (self.t.is_op(a, "[") || self.t.is_op(a, "{")) && self.close_of(a, b) == Some(b - 1);
        if constant || display || (a..b).all(literal) {
            return Value::NoClass;
        }
        match self.base(a, b) {
            Base::Dotted(written) => Value::Alias(parts(&written)),
            Base::Call(written) => Value::Call(parts(&written)),
            Base::Other => Value::Unread,
        }
    }

    /// What a constructor whose name is at `name`, its header ending at `colon`, takes
    /// besides the instance or the class: the name of a method by its place, and nothing
    /// else it needs, or not.
    fn constructor(&self, name: usize, colon: usize) -> Ctor {
        let mut open = name + 1;
        if self.t.is_op(open, "[") {
            open = self.close_of(open, colon).map_or(colon, |c| c + 1);
        }
        let Some(close) = self.close_of(open, colon) else {
            return Ctor::Unread;
        };
        // Whether each parameter taken by its place has a default, and what comes after
        // `*` or `*args`, which is taken by its name.
        let mut placed: Vec<bool> = Vec::new();
        let mut rest = false;
        let mut by_name = false;
        let mut needs_name = false;
        for (a, b) in self.elements(open + 1, close) {
            if self.t.is_op(a, "/") || self.t.is_op(a, "**") {
                continue;
            }
            if self.t.is_op(a, "*") {
                by_name = true;
                rest |= b > a + 1;
                continue;
            }
            let default = self.top(a, b).any(|i| self.t.is_op(i, "="));
            if by_name {
                needs_name |= !default;
            } else {
                placed.push(default);
            }
        }
        if placed.is_empty() && !rest {
            return Ctor::RefusesName;
        }
        let after: &[bool] = placed.get(1..).unwrap_or_default();
        let needed = after.iter().filter(|default| !**default).count();
        if needed <= 1 && (rest || !after.is_empty()) && !needs_name {
            Ctor::TakesName
        } else {
            Ctor::RefusesName
        }
    }

    /// What the decorator on `s..e` (after its `@`), which makes a fixture, says of it:
    /// its `name=` and its `autouse=`, read from the keywords of its call when it is
    /// called.
    fn fixture_mark(&self, s: usize, e: usize) -> FixtureMark {
        let mut mark = FixtureMark {
            name: FixtureName::Bound,
            autouse: Autouse::No,
        };
        let Some(open) = (s..e).find(|&i| self.t.is_op(i, "(")) else {
            return mark;
        };
        let Some(close) = self.close_of(open, e) else {
            return mark;
        };
        for (a, b) in self.elements(open + 1, close) {
            if !(self.t.kind(a) == Some(Tk::Name) && self.t.is_op(a + 1, "=")) {
                continue;
            }
            let value = (a + 2, b);
            let one = |kind: Tk| value.1 == value.0 + 1 && self.t.kind(value.0) == Some(kind);
            match self.t.text(a) {
                "name" => {
                    mark.name = if one(Tk::Str) {
                        FixtureName::Literal(strip_quotes(self.t.text(value.0)))
                    } else {
                        FixtureName::NotLiteral
                    };
                }
                "autouse" => {
                    mark.autouse = match (one(Tk::Name), self.t.text(value.0)) {
                        (true, "True") => Autouse::Yes,
                        (true, "False") => Autouse::No,
                        _ => Autouse::NotLiteral,
                    };
                }
                _ => {}
            }
        }
        mark
    }

    /// The elements of `s..e` split at each `,` outside a bracket; none empty.
    fn elements(&self, s: usize, e: usize) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        let mut from = s;
        for i in self.top(s, e) {
            if self.t.is_op(i, ",") {
                out.push((from, i));
                from = i + 1;
            }
        }
        out.push((from, e));
        out.retain(|(a, b)| a < b);
        out
    }

    /// The names of the parameters of the `def` whose name is at `name`, its header
    /// ending at `colon`: each that starts with a name (not `*args`, `**kwargs`, `*` or
    /// `/`), as written.
    fn params(&self, name: usize, colon: usize) -> Vec<String> {
        let mut open = name + 1;
        // The type parameters of a generic function (`def f[T](x):`) come first.
        if self.t.is_op(open, "[") {
            open = self.close_of(open, colon).map_or(colon, |c| c + 1);
        }
        if !self.t.is_op(open, "(") {
            return Vec::new();
        }
        let Some(close) = self.close_of(open, colon) else {
            return Vec::new();
        };
        self.elements(open + 1, close)
            .into_iter()
            .filter(|&(a, _)| {
                self.t.kind(a) == Some(Tk::Name) && !KEYWORDS.contains(&self.t.text(a))
            })
            .map(|(a, _)| self.t.text(a).to_owned())
            .collect()
    }

    /// An `import` or `from … import` statement on `a..b`, kept for the file, wherever
    /// it is.
    fn import_fact(&mut self, a: usize, b: usize) {
        if self.t.is_name(a, "import") {
            for (x, y) in self.elements(a + 1, b) {
                let end = if y >= x + 2 && self.t.is_name(y - 2, "as") {
                    y - 2
                } else {
                    y
                };
                let names: Vec<String> = (x..end)
                    .filter(|&i| self.t.kind(i) == Some(Tk::Name))
                    .map(|i| self.t.text(i).to_owned())
                    .collect();
                if !names.is_empty() {
                    self.index.imports.push(ImportAt {
                        at: a,
                        module: ModuleRef { dots: 0, names },
                        names: Vec::new(),
                    });
                }
            }
        } else if self.t.is_name(a, "from") {
            let Some(import) = (a + 1..b).find(|&i| self.t.is_name(i, "import")) else {
                return;
            };
            let module = self.module_ref(a + 1, import);
            let names = if self.t.is_op(import + 1, "*") {
                Vec::new()
            } else {
                // A name taken is the first name after `import`, `(` or `,`.
                (import + 1..b)
                    .filter(|&i| {
                        self.t.kind(i) == Some(Tk::Name)
                            && (self.t.is_name(i - 1, "import")
                                || self.t.is_op(i - 1, "(")
                                || self.t.is_op(i - 1, ","))
                    })
                    .map(|i| self.t.text(i).to_owned())
                    .collect()
            };
            self.index.imports.push(ImportAt {
                at: a,
                module,
                names,
            });
        }
    }

    /// The value on `a..b` as string literals: one, or a list or tuple of them.
    fn literals(&self, a: usize, b: usize) -> Args {
        let bracketed = b > a + 1
            && (self.t.is_op(a, "[") || self.t.is_op(a, "("))
            && self.close_of(a, b) == Some(b - 1);
        let (from, to) = if bracketed { (a + 1, b - 1) } else { (a, b) };
        let mut names = Vec::new();
        let mut expect = true;
        for i in from..to {
            if expect && self.t.kind(i) == Some(Tk::Str) {
                names.push(strip_quotes(self.t.text(i)));
                expect = false;
            } else if !expect && self.t.is_op(i, ",") {
                expect = true;
            } else {
                return Args::NotLiteral;
            }
        }
        if names.is_empty() && !bracketed {
            return Args::NotLiteral;
        }
        Args::Literal(names)
    }

    /// Every call of the file read for its arguments: `….usefixtures(…)`,
    /// `….getfixturevalue(…)`, `import_module(…)` and `__import__(…)`, wherever they
    /// are; a `def` of such a name is no call.
    fn calls(&self) -> Vec<Called> {
        let n = self.t.len();
        let mut out = Vec::new();
        for i in 0..n {
            if self.t.kind(i) != Some(Tk::Name)
                || !self.t.is_op(i + 1, "(")
                || (i > 0 && self.t.is_name(i - 1, "def"))
            {
                continue;
            }
            let what = match self.t.text(i) {
                "usefixtures" => CallKind::UseFixtures,
                "getfixturevalue" => CallKind::GetFixtureValue,
                "import_module" | "__import__" => CallKind::ImportModule,
                _ => continue,
            };
            let close = self.close_of(i + 1, n).unwrap_or(n);
            let elements = self.elements(i + 2, close);
            let taken = match what {
                CallKind::UseFixtures => &elements[..],
                CallKind::GetFixtureValue | CallKind::ImportModule => {
                    &elements[..elements.len().min(1)]
                }
            };
            let mut names = Vec::new();
            let mut literal = what == CallKind::UseFixtures || !taken.is_empty();
            for &(a, b) in taken {
                if b == a + 1 && self.t.kind(a) == Some(Tk::Str) {
                    names.push(strip_quotes(self.t.text(a)));
                } else {
                    literal = false;
                }
            }
            out.push(Called {
                at: i,
                place: self.t.place(i),
                what,
                args: if literal {
                    Args::Literal(names)
                } else {
                    Args::NotLiteral
                },
            });
        }
        out
    }

    /// Whether `match` or `case` at `at` heads a compound statement: its line ends in
    /// the colon, and it is not a name used in an expression.
    fn is_soft_compound(&self, at: usize, e: usize) -> bool {
        e > at + 1
            && self.t.is_op(e - 1, ":")
            && !["=", ".", ",", ":", ")", "]"]
                .iter()
                .any(|op| self.t.is_op(at + 1, op))
            && !ASSIGNMENTS.iter().any(|op| self.t.is_op(at + 1, op))
    }

    fn decorator_is_fixture(&self, s: usize, e: usize) -> Fixture {
        let mut dotted = String::new();
        let mut i = s;
        while i < e {
            match self.t.kind(i) {
                Some(Tk::Name) => dotted.push_str(self.t.text(i)),
                Some(Tk::Op) if self.t.is_op(i, ".") => dotted.push('.'),
                _ => break,
            }
            i += 1;
        }
        if dotted == "fixture" || dotted == "pytest.fixture" {
            Fixture::Yes
        } else {
            Fixture::No
        }
    }

    /// Whether the decorator on `s..e` (after its `@`) is `pytest.mark.<name>` or
    /// `pytest.mark.<name>(…)`, trusted by its spelling as [`HARMLESS`] trusts
    /// `pytest`: pytest's mark stores only `pytestmark` on a class and gives it back.
    fn decorator_is_pytest_mark(&self, s: usize, e: usize) -> bool {
        let spelled = self.t.is_name(s, "pytest")
            && self.t.is_op(s + 1, ".")
            && self.t.is_name(s + 2, "mark")
            && self.t.is_op(s + 3, ".")
            && self.t.kind(s + 4) == Some(Tk::Name)
            && !KEYWORDS.contains(&self.t.text(s + 4));
        spelled
            && (e == s + 5 || (self.t.is_op(s + 5, "(") && self.close_of(s + 5, e) == Some(e - 1)))
    }

    /// Whether the tokens `s..e` of a statement hold a call whose chain is not
    /// harmless ([`chain_is_harmless`]), wherever it is among them: a `(` after a name
    /// that is no keyword, a `)` or a `]`, its chain read from its first name. A call
    /// whose chain starts with no name (a literal, a bracket) is not harmless.
    fn harmful_call(&self, s: usize, e: usize) -> bool {
        (s + 1..e).any(|i| {
            if !self.t.is_op(i, "(") {
                return false;
            }
            let callee = match self.t.kind(i - 1) {
                Some(Tk::Name) => !KEYWORDS.contains(&self.t.text(i - 1)),
                Some(Tk::Op) => self.t.is_op(i - 1, ")") || self.t.is_op(i - 1, "]"),
                _ => false,
            };
            if !callee {
                return false;
            }
            let chain = self
                .chain_head(i - 1, s)
                .and_then(|head| self.chain(head, e, s, e));
            match chain {
                Some(chain) => matches!(chain_is_harmless(&chain), Harmless::MayMake(_)),
                None => true,
            }
        })
    }

    /// The first name of the chain whose last token before a call is at `last`, back
    /// to `s`: back over each `.name`, `[…]` and `(…)`; none when it starts with no
    /// name.
    fn chain_head(&self, last: usize, s: usize) -> Option<usize> {
        let mut i = last;
        loop {
            match self.t.kind(i) {
                Some(Tk::Name) => {
                    if i >= s + 2 && self.t.is_op(i - 1, ".") {
                        i -= 2;
                        continue;
                    }
                    return (!KEYWORDS.contains(&self.t.text(i))).then_some(i);
                }
                Some(Tk::Op) if self.t.is_op(i, ")") || self.t.is_op(i, "]") => {
                    let open = self.open_of(i, s)?;
                    if open <= s {
                        return None;
                    }
                    let before = open - 1;
                    let goes_on = self.t.kind(before) == Some(Tk::Name)
                        || self.t.is_op(before, ")")
                        || self.t.is_op(before, "]");
                    if !goes_on {
                        return None;
                    }
                    i = before;
                }
                _ => return None,
            }
        }
    }

    /// The bracket that opens the one at `close`, from `s`.
    fn open_of(&self, close: usize, s: usize) -> Option<usize> {
        let mut depth = 0usize;
        for i in (s..=close).rev() {
            if self.t.kind(i) == Some(Tk::Op) {
                match self.t.text(i) {
                    ")" | "]" | "}" => depth += 1,
                    "(" | "[" | "{" => {
                        depth = depth.saturating_sub(1);
                        if depth == 0 {
                            return Some(i);
                        }
                    }
                    _ => {}
                }
            }
        }
        None
    }

    /// A call whose chain is not harmless in the tokens `s..e` on `level` may set what
    /// a class of the file holds.
    fn calls_on(&mut self, level: usize, s: usize, e: usize) {
        if s < e && self.harmful_call(s, e) {
            self.index.levels[level].sets = true;
        }
    }

    /// The colon of the header on `s..e` that opens its block: the first one outside
    /// every bracket, not one that a `lambda` takes.
    fn block_colon(&self, s: usize, e: usize) -> Option<usize> {
        let mut lambdas = 0usize;
        for i in self.top(s, e) {
            if self.t.is_name(i, "lambda") {
                lambdas += 1;
            } else if self.t.is_op(i, ":") {
                if lambdas == 0 {
                    return Some(i);
                }
                lambdas -= 1;
            }
        }
        None
    }

    /// The indices of the tokens of `s..e` outside every bracket (a bracket itself
    /// counts at the depth outside it).
    fn top(&self, s: usize, e: usize) -> impl Iterator<Item = usize> + '_ {
        let mut depth = 0usize;
        (s..e).filter(move |&i| {
            if self.t.kind(i) == Some(Tk::Op) {
                match self.t.text(i) {
                    "(" | "[" | "{" => {
                        depth += 1;
                        return depth == 1;
                    }
                    ")" | "]" | "}" => {
                        depth = depth.saturating_sub(1);
                        return depth == 0;
                    }
                    _ => {}
                }
            }
            depth == 0
        })
    }

    /// The statements of a line: its tokens split at each `;` outside a bracket.
    fn statements(&self, s: usize, e: usize) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        let mut from = s;
        for i in self.top(s, e) {
            if self.t.is_op(i, ";") {
                out.push((from, i));
                from = i + 1;
            }
        }
        out.push((from, e));
        out.retain(|(a, b)| a < b);
        out
    }

    /// The statement on `s..e` as a maker: its place and its tokens as written.
    fn maker(&self, s: usize, e: usize) -> Maker {
        let (line, column) = self.t.place(s);
        let mut text = String::new();
        let mut shown = 0usize;
        let mut cut = false;
        'tokens: for i in s..e {
            if matches!(
                self.t.kind(i),
                Some(Tk::Newline | Tk::Indent | Tk::Dedent) | None
            ) {
                continue;
            }
            // One space between two tokens, counted as a character like the rest.
            let separator = if text.is_empty() { None } else { Some(' ') };
            for c in separator.into_iter().chain(self.t.text(i).chars()) {
                if shown >= MAKER_TEXT {
                    cut = true;
                    break 'tokens;
                }
                text.push(if c == '\n' || c == '\r' { ' ' } else { c });
                shown += 1;
            }
        }
        if cut {
            text.push('…');
        }
        Maker { line, column, text }
    }

    fn def(
        &mut self,
        s: usize,
        at: usize,
        e: usize,
        level: Option<usize>,
        decorated: Option<Decorators>,
    ) -> Option<Block> {
        let Some(level) = level else {
            return self.opaque(at, e);
        };
        let name = if self.t.kind(at + 1) == Some(Tk::Name) {
            self.t.text(at + 1).to_owned()
        } else {
            String::new()
        };
        let colon = self.block_colon(at + 1, e);
        let inline = colon.is_some_and(|c| c + 1 < e);
        if !name.is_empty() {
            let statement = self.maker(s, colon.unwrap_or(e));
            let unit = self.index.levels[level].units.len();
            self.index.levels[level].bound.record(
                &name,
                Bound {
                    what: BoundAs::of_def(unit),
                    at: statement,
                    place: self.place,
                    direct: self.direct,
                },
            );
            self.bound_test(level, &name);
        }
        // Its defaults and annotations are evaluated where it is defined: after its
        // name and its type parameters.
        let mut open = at + 2;
        if self.t.is_op(open, "[") {
            open = self
                .close_of(open, colon.unwrap_or(e))
                .map_or(colon.unwrap_or(e), |c| c + 1);
        }
        self.calls_on(level, open + 1, colon.unwrap_or(e));
        let params = self.params(at + 1, colon.unwrap_or(e));
        let start = decorated.as_ref().map_or(s, |d| d.first);
        let end = if inline { e + 1 } else { usize::MAX };
        let fixture = decorated
            .as_ref()
            .is_some_and(|d| d.fixture == Fixture::Yes);
        let (mark, decorators) = decorated.map_or_else(Default::default, |d| (d.mark, d.each));
        let constructor = (name == "__init__" || name == "__new__").then(|| {
            if decorators.is_empty() {
                self.constructor(at + 1, colon.unwrap_or(e))
            } else {
                Ctor::Unread
            }
        });
        let body = &mut self.index.levels[level];
        if constructor.is_some() {
            body.constructors += 1;
        }
        let mut block = Block::on_none();
        let mut test = false;
        if name.starts_with(TEST_PREFIX) {
            body.test_defs += 1;
            if fixture {
                body.push(&name, Entry::NotTest);
            } else {
                let unit = body.units.len();
                body.push(
                    &name,
                    Entry::Test {
                        span: Span { start, end },
                        unit,
                    },
                );
                block.of_test = Some((level, body.slots.len() - 1));
                test = true;
            }
        }
        body.units.push(Unit {
            span: Span { start, end },
            head_end: colon.map_or(e, |c| c + 1),
            kind: UnitKind::Def {
                name,
                params,
                test,
                fixture: mark,
                decorators,
                constructor,
                returned: None,
            },
        });
        block.unit = Some((level, body.units.len() - 1));
        if inline { None } else { Some(block) }
    }

    /// The block of a header on no level: its statements are on none.
    fn opaque(&self, at: usize, e: usize) -> Option<Block> {
        let colon = self.block_colon(at, e)?;
        if colon + 1 < e {
            None
        } else {
            Some(Block::on_none())
        }
    }

    fn class(
        &mut self,
        s: usize,
        at: usize,
        e: usize,
        level: Option<usize>,
        decorated: Option<Decorators>,
    ) -> Option<Block> {
        let Some(parent) = level else {
            return self.opaque(at, e);
        };
        let name = if self.t.kind(at + 1) == Some(Tk::Name) {
            self.t.text(at + 1).to_owned()
        } else {
            String::new()
        };
        let colon = self.block_colon(at + 1, e).unwrap_or(e);
        let mut bases = Vec::new();
        let mut metaclass = Metaclass::Default;
        // The parameters of a generic class (`class TestBox[T](Base):`) come before its
        // bases.
        let open = if self.t.is_op(at + 2, "[") {
            self.close_of(at + 2, colon).map_or(colon, |c| c + 1)
        } else {
            at + 2
        };
        if self.t.is_op(open, "(")
            && let Some(close) = self.close_of(open, colon)
        {
            let mut from = open + 1;
            let mut elements: Vec<(usize, usize)> = Vec::new();
            for i in self.top(open + 1, close) {
                if self.t.is_op(i, ",") {
                    elements.push((from, i));
                    from = i + 1;
                }
            }
            elements.push((from, close));
            for (a, b) in elements {
                if a >= b {
                    continue;
                }
                if self.t.kind(a) == Some(Tk::Name) && self.t.is_op(a + 1, "=") {
                    if self.t.text(a) == "metaclass" {
                        metaclass = Metaclass::Named;
                    }
                    continue;
                }
                bases.push(self.base(a, b));
            }
            // Its bases and keywords are evaluated where it is defined.
            self.calls_on(parent, open + 1, close);
        }
        let header = self.maker(s, colon);
        let start = decorated.as_ref().map_or(s, |d| d.first);
        let marks_only = decorated.as_ref().is_none_or(|d| d.marks_only);
        let decorated_maker = decorated.map(|d| {
            let end = self.line_end(d.first);
            self.maker(d.first, end)
        });
        let new_level = self.index.levels.len();
        let outer = self.index.levels[parent].outer.unwrap_or(self.place);
        self.index
            .levels
            .push(Level::new(Some(name.clone()), Some(outer)));
        let slot = self.index.levels[parent].slots.len();
        if !name.is_empty() {
            self.index.levels[parent].bound.record(
                &name,
                Bound {
                    what: BoundAs::of_class(slot),
                    at: header.clone(),
                    place: self.place,
                    direct: self.direct,
                },
            );
            self.bound_test(parent, &name);
        }
        self.index.levels[parent].push(
            &name,
            Entry::Class {
                class: Class {
                    name: name.clone(),
                    bases,
                    header,
                    place: self.place,
                    decorated: decorated_maker,
                    marks_only,
                    metaclass,
                },
                level: new_level,
            },
        );
        let inline = colon + 1 < e;
        let units = &mut self.index.levels[parent].units;
        units.push(Unit {
            span: Span {
                start,
                end: if inline { e + 1 } else { usize::MAX },
            },
            head_end: colon + 1,
            kind: UnitKind::Class {
                at: ClassAt { on: parent, slot },
                body: new_level,
            },
        });
        let unit = (parent, units.len() - 1);
        if inline {
            // `class C: __test__ = False` binds it in the body itself.
            self.direct = true;
            for (a, b) in self.statements(colon + 1, e) {
                self.simple(new_level, a, b);
            }
            None
        } else {
            Some(Block {
                level: Some(new_level),
                of_test: None,
                unit: Some(unit),
                direct: true,
            })
        }
    }

    /// The expression on `a..b` as a base: a name, one call of a name, or another.
    fn base(&self, a: usize, b: usize) -> Base {
        let mut written = String::new();
        let mut expect_name = true;
        for i in a..b {
            if !expect_name && self.t.is_op(i, "(") && self.close_of(i, b) == Some(b - 1) {
                return Base::Call(written);
            }
            if expect_name
                && self.t.kind(i) == Some(Tk::Name)
                && !KEYWORDS.contains(&self.t.text(i))
            {
                written.push_str(self.t.text(i));
                expect_name = false;
            } else if !expect_name && self.t.is_op(i, ".") {
                written.push('.');
                expect_name = true;
            } else {
                return Base::Other;
            }
        }
        if expect_name {
            Base::Other
        } else {
            Base::Dotted(written)
        }
    }

    /// The bracket that closes the one at `open`, before `limit`.
    fn close_of(&self, open: usize, limit: usize) -> Option<usize> {
        let mut depth = 0usize;
        for i in open..limit {
            if self.t.kind(i) == Some(Tk::Op) {
                match self.t.text(i) {
                    "(" | "[" | "{" => depth += 1,
                    ")" | "]" | "}" => {
                        depth = depth.saturating_sub(1);
                        if depth == 0 {
                            return Some(i);
                        }
                    }
                    _ => {}
                }
            }
        }
        None
    }

    /// A compound statement whose block is part of the level it is on.
    fn compound(&mut self, at: usize, e: usize, level: Option<usize>) -> Option<Block> {
        let Some(level) = level else {
            return self.opaque(at, e);
        };
        // What the header binds, and its block, may run once, more than once or not at
        // all.
        self.direct = false;
        let colon = self.block_colon(at, e).unwrap_or(e);
        self.calls_on(level, at, colon.min(e));
        // What the header binds.
        match self.t.text(at) {
            "for" => {
                let end = self
                    .top(at + 1, colon)
                    .find(|&i| self.t.is_name(i, "in"))
                    .unwrap_or(colon);
                for i in self.bare_names(at + 1, end) {
                    self.bind(level, i, at, colon);
                }
                self.stores(level, at + 1, end, at, colon);
            }
            "with" | "except" => {
                for i in at..colon {
                    if self.t.is_name(i, "as") {
                        if self.t.is_op(i + 1, "(") {
                            let end = self.close_of(i + 1, colon).map_or(colon, |c| c + 1);
                            for n in self.bare_names(i + 1, end.min(colon)) {
                                self.bind(level, n, at, colon);
                            }
                            self.stores(level, i + 1, end.min(colon), at, colon);
                        } else if let Some(chain) = self.chain(i + 1, colon, at, colon)
                            && !chain.links.is_empty()
                        {
                            // `with cm() as module.test_x:` stores through a chain.
                            self.judge(level, &chain);
                        } else {
                            for n in self.bare_names(i + 1, (i + 2).min(colon)) {
                                self.bind(level, n, at, colon);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        self.walruses(level, at, colon.min(e));
        if colon + 1 < e {
            for (a, b) in self.statements(colon + 1, e) {
                self.simple(level, a, b);
            }
            None
        } else {
            Some(Block {
                level: Some(level),
                of_test: None,
                unit: None,
                direct: false,
            })
        }
    }

    /// Binds the names before each `:=` of `s..e`.
    fn walruses(&mut self, level: usize, s: usize, e: usize) {
        for i in s..e {
            if self.t.is_op(i, ":=") && i > s && self.t.kind(i - 1) == Some(Tk::Name) {
                self.bind(level, i - 1, s, e);
            }
        }
    }

    /// A name bound by the statement on `s..e` to a value not read: a target of `for`,
    /// `with` or `except`, one of several targets, a walrus.
    fn bind(&mut self, level: usize, name_at: usize, s: usize, e: usize) {
        self.bound(level, name_at, BoundAs::of_value(Value::Unread), s, e);
    }

    /// A name bound by the statement on `s..e`, as `what`: kept in the table of the
    /// level, and one that starts like a test or a test class may make one.
    fn bound(&mut self, level: usize, name_at: usize, what: BoundAs, s: usize, e: usize) {
        let name = self.t.text(name_at);
        if let Some(sought) = binding_may_make(name) {
            let maker = self.maker(s, e);
            let imports = what.is_import();
            let here = &mut self.index.levels[level];
            // A binding of such a name that is no import may store a class of the file
            // under another name (`TestAlias = Base`).
            here.sets |= !imports;
            let makers = here.makers_of(sought);
            // On the module level, an import of a name that starts with `Test` may go
            // (`Index::import_goes`).
            if what.imported().is_some() && sought == Sought::Class && level == 0 {
                makers.add_import(name.to_owned(), self.place, maker);
            } else {
                makers.add(maker);
            }
        }
        self.record(level, name_at, what, s, e);
    }

    /// A name bound by the statement on `s..e`, as `what`, kept in the table of the
    /// level, and nothing else.
    fn record(&mut self, level: usize, name_at: usize, what: BoundAs, s: usize, e: usize) {
        let name = self.t.text(name_at).to_owned();
        let at = self.maker(s, e);
        self.index.levels[level].bound.record(
            &name,
            Bound {
                what,
                at,
                place: self.place,
                direct: self.direct,
            },
        );
        self.bound_test(level, &name);
    }

    /// `__test__` bound on `level` otherwise than by `__test__ = <literal>`: by a `def`,
    /// a `class`, an import, a target, a walrus. What it gives is not read.
    fn bound_test(&mut self, level: usize, name: &str) {
        if name == TEST_SWITCH {
            let direct = self.direct;
            self.index.levels[level].bind_test(TestValue::Unread, direct);
        }
    }

    /// The names of `s..e` that are bound there, not looked through: not after a `.`,
    /// not before a `.`, `(` or `[`, and not inside a call or a subscript.
    fn bare_names(&self, s: usize, e: usize) -> Vec<usize> {
        let mut found = Vec::new();
        let mut trailer = 0usize;
        let mut stack: Vec<bool> = Vec::new();
        for i in s..e.min(self.t.len()) {
            match self.t.kind(i) {
                Some(Tk::Op) => match self.t.text(i) {
                    "(" | "[" | "{" => {
                        let after_value = i > s
                            && (self.t.kind(i - 1) == Some(Tk::Name)
                                || self.t.is_op(i - 1, ")")
                                || self.t.is_op(i - 1, "]"))
                            && !self.t.is_name(i - 1, "in");
                        stack.push(after_value);
                        if after_value {
                            trailer += 1;
                        }
                    }
                    ")" | "]" | "}" => {
                        let was_trailer = stack.pop() == Some(true);
                        trailer -= usize::from(was_trailer);
                    }
                    _ => {}
                },
                Some(Tk::Name) => {
                    let after_dot = i > s && self.t.is_op(i - 1, ".");
                    let looks_on = self.t.is_op(i + 1, ".")
                        || self.t.is_op(i + 1, "(")
                        || self.t.is_op(i + 1, "[");
                    let word = self.t.text(i);
                    if trailer == 0 && !after_dot && !looks_on && !KEYWORDS.contains(&word) {
                        found.push(i);
                    }
                }
                _ => {}
            }
        }
        found
    }

    /// The stores through a chain among the targets `a..b` of the statement `s..e`
    /// (`for module.test_x in …`, `[globals()["test_y"]] = …`): each chain that
    /// starts at a name not looked through, and goes on with `.`, `[` or `(`, is
    /// judged.
    fn stores(&mut self, level: usize, a: usize, b: usize, s: usize, e: usize) {
        let mut heads = Vec::new();
        let mut trailer = 0usize;
        let mut stack: Vec<bool> = Vec::new();
        for i in a..b.min(self.t.len()) {
            match self.t.kind(i) {
                Some(Tk::Op) => match self.t.text(i) {
                    "(" | "[" | "{" => {
                        let after_value = i > a
                            && (self.t.kind(i - 1) == Some(Tk::Name)
                                || self.t.is_op(i - 1, ")")
                                || self.t.is_op(i - 1, "]"));
                        stack.push(after_value);
                        trailer += usize::from(after_value);
                    }
                    ")" | "]" | "}" => {
                        trailer -= usize::from(stack.pop() == Some(true));
                    }
                    _ => {}
                },
                Some(Tk::Name) => {
                    let after_dot = i > a && self.t.is_op(i - 1, ".");
                    let goes_on = self.t.is_op(i + 1, ".")
                        || self.t.is_op(i + 1, "[")
                        || self.t.is_op(i + 1, "(");
                    if trailer == 0 && !after_dot && goes_on {
                        heads.push(i);
                    }
                }
                _ => {}
            }
        }
        for head in heads {
            if let Some(chain) = self.chain(head, b, s, e)
                && !chain.links.is_empty()
            {
                self.judge(level, &chain);
            }
        }
    }

    /// A simple statement on `s..e` on `level`.
    fn simple(&mut self, level: usize, s: usize, e: usize) {
        self.place = Place(s);
        self.calls_on(level, s, e);
        match self.t.kind(s) {
            Some(Tk::Name) => {}
            Some(Tk::Op)
                if self.t.is_op(s, "(") || self.t.is_op(s, "[") || self.t.is_op(s, "{") =>
            {
                let assigns = self.top(s, e).any(|i| {
                    self.t.is_op(i, "=")
                        || (self.t.kind(i) == Some(Tk::Op) && ASSIGNMENTS.contains(&self.t.text(i)))
                });
                if assigns {
                    self.assignment_or_call(level, s, e);
                } else {
                    self.bracketed(level, s, e);
                }
                self.walruses(level, s, e);
                return;
            }
            // A starred target: `*test_a, b = values`.
            Some(Tk::Op) if self.t.is_op(s, "*") => {
                self.assignment_or_call(level, s, e);
                self.walruses(level, s, e);
                return;
            }
            _ => return,
        }
        match self.t.text(s) {
            "import" => self.import(level, s, e),
            "from" => self.import_from(level, s, e),
            "del" => self.deleted(level, s, e),
            "global" | "nonlocal" | "pass" | "break" | "continue" | "return" | "raise"
            | "assert" | "yield" | "await" | "lambda" | "not" | "None" | "True" | "False" => {
                self.walruses(level, s, e);
            }
            _ => {
                self.assignment_or_call(level, s, e);
                self.walruses(level, s, e);
            }
        }
    }

    /// A statement that starts with a bracket: it may call, and so make a test.
    fn bracketed(&mut self, level: usize, s: usize, e: usize) {
        let calls = (s + 1..e).any(|i| {
            self.t.is_op(i, "(")
                && (self.t.kind(i - 1) == Some(Tk::Name)
                    || self.t.is_op(i - 1, ")")
                    || self.t.is_op(i - 1, "]"))
        });
        if calls {
            let maker = self.maker(s, e);
            let here = &mut self.index.levels[level];
            here.sets = true;
            here.makers_of(Sought::Any).add(maker);
        }
    }

    fn import(&mut self, level: usize, s: usize, e: usize) {
        let mut from = s + 1;
        let mut elements: Vec<(usize, usize)> = Vec::new();
        for i in self.top(s + 1, e) {
            if self.t.is_op(i, ",") {
                elements.push((from, i));
                from = i + 1;
            }
        }
        elements.push((from, e));
        for (a, b) in elements {
            if a >= b {
                continue;
            }
            let alias = if b >= a + 2 && self.t.is_name(b - 2, "as") && b > 0 {
                Some(b - 1)
            } else {
                None
            };
            let bound = alias.unwrap_or(a);
            // `import unittest` and `import unittest.mock` bind `unittest`; an alias
            // binds the module it names.
            let module = self.dotted(a, alias.map_or(b, |x| x - 1));
            let binds_unittest = match alias {
                Some(_) => module == "unittest",
                None => module.split('.').next() == Some("unittest"),
            };
            if level == 0 && binds_unittest {
                self.index.unittest.insert(self.t.text(bound).to_owned());
            }
            // `import a.b` binds `a` to the module `a`; `import a.b as m` binds `m` to
            // the module `a.b`.
            let names: Vec<String> = module.split('.').map(str::to_owned).collect();
            let names = match alias {
                Some(_) => names,
                None => names.into_iter().take(1).collect(),
            };
            self.bound(
                level,
                bound,
                BoundAs::of_module(ModuleRef { dots: 0, names }),
                s,
                e,
            );
        }
    }

    /// The names of `a..b` written as `name.name`, joined with dots.
    fn dotted(&self, a: usize, b: usize) -> String {
        (a..b).map(|i| self.t.text(i)).collect()
    }

    /// The module `a..b` of a `from … import` names: the dots before it, and its
    /// names.
    fn module_ref(&self, a: usize, b: usize) -> ModuleRef {
        let mut dots = 0usize;
        let mut names = Vec::new();
        for i in a..b {
            match self.t.kind(i) {
                Some(Tk::Op) if names.is_empty() && self.t.text(i) == "." => dots += 1,
                Some(Tk::Op) if names.is_empty() && self.t.text(i) == "..." => dots += 3,
                Some(Tk::Name) => names.push(self.t.text(i).to_owned()),
                _ => {}
            }
        }
        ModuleRef { dots, names }
    }

    fn import_from(&mut self, level: usize, s: usize, e: usize) {
        let Some(import) = (s + 1..e).find(|&i| self.t.is_name(i, "import")) else {
            return;
        };
        if self.t.is_op(import + 1, "*") {
            let maker = self.maker(s, e);
            let module = self.module_ref(s + 1, import);
            let here = &mut self.index.levels[level];
            here.bound.star(&maker);
            here.makers_of(Sought::Any).add(maker);
            here.stars.push(module);
            return;
        }
        let module = self.module_ref(s + 1, import);
        let from_unittest = level == 0 && self.dotted(s + 1, import) == "unittest";
        let (mut a, mut b) = (import + 1, e);
        if self.t.is_op(a, "(") {
            a += 1;
            if b > a && self.t.is_op(b - 1, ")") {
                b -= 1;
            }
        }
        let mut from = a;
        let mut elements: Vec<(usize, usize)> = Vec::new();
        for i in a..b {
            if self.t.is_op(i, ",") {
                elements.push((from, i));
                from = i + 1;
            }
        }
        elements.push((from, b));
        for (x, y) in elements {
            if x >= y {
                continue;
            }
            let (name, bound) = if y >= x + 3 && self.t.is_name(y - 2, "as") {
                (x, y - 1)
            } else {
                (x, x)
            };
            let what = BoundAs::of_import(module.clone(), self.t.text(name).to_owned());
            self.index.levels[level].imported.push((
                self.t.text(bound).to_owned(),
                module.clone(),
                self.t.text(name).to_owned(),
            ));
            if from_unittest {
                self.index
                    .from_unittest
                    .insert(self.t.text(bound).to_owned(), self.t.text(name).to_owned());
                // The test case classes themselves hold no test: importing one is not
                // a name that may make one, whatever it starts with.
                if is_trusted_bare(self.t.text(name)) {
                    self.record(level, bound, what, s, e);
                    continue;
                }
            }
            self.bound(level, bound, what, s, e);
        }
    }

    /// `del a.b[c]`: a store through a chain; `del name`: a binding of the name.
    fn deleted(&mut self, level: usize, s: usize, e: usize) {
        let mut from = s + 1;
        let mut elements: Vec<(usize, usize)> = Vec::new();
        for i in self.top(s + 1, e) {
            if self.t.is_op(i, ",") {
                elements.push((from, i));
                from = i + 1;
            }
        }
        elements.push((from, e));
        for (a, b) in elements {
            // `del __test__`: the key may be gone, and nothing is bound.
            if b == a + 1 && self.t.is_name(a, TEST_SWITCH) {
                let direct = self.direct;
                let here = &mut self.index.levels[level];
                here.test_deleted = true;
                here.test_deleted_direct |= direct;
                continue;
            }
            if b == a + 1 && self.t.kind(a) == Some(Tk::Name) && !KEYWORDS.contains(&self.t.text(a))
            {
                self.record(level, a, BoundAs::of_value(Value::NoClass), s, e);
                continue;
            }
            if let Some(chain) = self.chain(a, b, s, e)
                && !chain.links.is_empty()
            {
                self.judge(level, &chain);
            }
        }
    }

    /// A statement that assigns, or calls.
    fn assignment_or_call(&mut self, level: usize, s: usize, e: usize) {
        let tops: Vec<usize> = self.top(s, e).collect();
        let equals: Vec<usize> = tops
            .iter()
            .copied()
            .filter(|&i| self.t.is_op(i, "="))
            .collect();
        let augmented = tops
            .iter()
            .copied()
            .find(|&i| self.t.kind(i) == Some(Tk::Op) && ASSIGNMENTS.contains(&self.t.text(i)));
        if let Some(&last) = equals.last() {
            let mut from = s;
            let mut targets = Vec::new();
            for &eq in &equals {
                targets.push((from, eq));
                from = eq + 1;
            }
            for (a, b) in targets {
                self.target(level, a, b, s, e, Some((last + 1, e)));
            }
        } else if let Some(op) = augmented {
            self.target(level, s, op, s, e, None);
        } else if self.t.kind(s) == Some(Tk::Name) && self.t.is_op(s + 1, ":") {
            // An annotation with no value binds nothing.
        } else if let Some(chain) = self.chain(s, e, s, e)
            && chain.links.contains(&Link::Call)
        {
            self.judge(level, &chain);
        }
    }

    /// The targets `a..b` of an assignment, of the statement `s..e` whose value is
    /// `value`.
    fn target(
        &mut self,
        level: usize,
        a: usize,
        b: usize,
        s: usize,
        e: usize,
        value: Option<(usize, usize)>,
    ) {
        let mut from = a;
        let mut elements: Vec<(usize, usize)> = Vec::new();
        for i in self.top(a, b) {
            if self.t.is_op(i, ",") {
                elements.push((from, i));
                from = i + 1;
            }
        }
        elements.push((from, b));
        let one = elements.len() == 1 && !self.t.is_op(a, "*");
        for (x, mut y) in elements {
            if x >= y {
                continue;
            }
            let mut x = x;
            if self.t.is_op(x, "*") {
                x += 1;
            }
            // An annotated target binds its name: `name: type = value`.
            if self.t.kind(x) == Some(Tk::Name) && self.t.is_op(x + 1, ":") {
                y = x + 1;
            }
            if x >= y {
                continue;
            }
            if self.t.is_op(x, "(") || self.t.is_op(x, "[") {
                for n in self.bare_names(x, y) {
                    self.bind(level, n, s, e);
                }
                self.stores(level, x, y, s, e);
            } else if let Some(chain) = self.chain(x, y, s, e) {
                if chain.links.is_empty() {
                    if chain.head == "__test__" {
                        self.switch(level, value, s, e);
                    } else {
                        // What a test holds reads the marks of a level and the plugins
                        // of a module from their statements.
                        if chain.head == "pytestmark" {
                            self.index.levels[level].marks.push((s, e));
                        }
                        if chain.head == "pytest_plugins" && level == 0 {
                            let modules = match value {
                                Some((a, b)) => self.literals(a, b),
                                None => Args::NotLiteral,
                            };
                            let place = self.t.place(s);
                            self.index.plugins.push(Plugins { place, modules });
                        }
                        // One target alone is bound to the value itself.
                        let bound = match value {
                            Some((from, to)) if one => self.value(from, to),
                            Some(_) | None => Value::Unread,
                        };
                        self.bound(level, x, BoundAs::of_value(bound), s, e);
                    }
                } else {
                    self.judge(level, &chain);
                }
            }
        }
    }

    /// `__test__ = value`: `False` makes nothing of the level a test; any other value but
    /// `True` may make tests or unmake them. `True` changes nothing on the module level; in
    /// the body of a class, it may make the class a test class whatever its name
    /// (`collect::collector`). Each is also a binding of the level's own `__test__`
    /// ([`Level::own_switch`]), by which a class is told: the two readings of one
    /// statement, made here together.
    fn switch(&mut self, level: usize, value: Option<(usize, usize)>, s: usize, e: usize) {
        let literal = match value {
            Some((a, b)) if b == a + 1 && self.t.kind(a) == Some(Tk::Name) => {
                Some(self.t.text(a).to_owned())
            }
            _ => None,
        };
        let direct = self.direct;
        match literal.as_deref() {
            Some("False") => {
                let here = &mut self.index.levels[level];
                here.switch = Switch::Off;
                here.bind_test(TestValue::False, direct);
            }
            Some("True") => self.index.levels[level].bind_test(TestValue::True, direct),
            _ => {
                let maker = self.maker(s, e);
                let here = &mut self.index.levels[level];
                here.bind_test(TestValue::Unread, direct);
                here.makers_of(Sought::Any).add(maker);
            }
        }
    }

    /// Judges a chain a statement calls or stores through.
    fn judge(&mut self, level: usize, chain: &Chain) {
        if let Harmless::MayMake(maker) = chain_is_harmless(chain) {
            let here = &mut self.index.levels[level];
            here.sets = true;
            here.makers_of(Sought::Any).add(maker);
        }
    }

    /// The chain a statement of `s..e` starts with on `a..b`: its first name, then
    /// each `.name`, `[…]` and `(…)`; none when it starts with no name.
    fn chain(&self, a: usize, b: usize, s: usize, e: usize) -> Option<Chain> {
        if self.t.kind(a) != Some(Tk::Name) || KEYWORDS.contains(&self.t.text(a)) {
            return None;
        }
        let head = self.t.text(a).to_owned();
        let mut links = Vec::new();
        let mut i = a + 1;
        while i < b {
            if self.t.is_op(i, ".") && self.t.kind(i + 1) == Some(Tk::Name) {
                links.push(Link::Attribute(self.t.text(i + 1).to_owned()));
                i += 2;
            } else if self.t.is_op(i, "[") {
                let close = self.close_of(i, b)?;
                let literal = close == i + 2 && self.t.kind(i + 1) == Some(Tk::Str);
                links.push(Link::Subscript(if literal {
                    Subscript::Literal(strip_quotes(self.t.text(i + 1)))
                } else {
                    Subscript::Other
                }));
                i = close + 1;
            } else if self.t.is_op(i, "(") {
                let close = self.close_of(i, b)?;
                links.push(Link::Call);
                i = close + 1;
            } else {
                break;
            }
        }
        Some(Chain {
            statement: self.maker(s, e),
            head,
            links,
        })
    }
}

/// The names of `written`, joined by dots.
fn parts(written: &str) -> Vec<String> {
    written.split('.').map(str::to_owned).collect()
}

/// The text of a string literal between its quotes (any prefix dropped).
fn strip_quotes(literal: &str) -> String {
    let body = literal.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    for quote in ["\"\"\"", "'''", "\"", "'"] {
        if let Some(inner) = body
            .strip_prefix(quote)
            .and_then(|rest| rest.strip_suffix(quote))
        {
            return inner.to_owned();
        }
    }
    body.to_owned()
}

#[cfg(test)]
#[path = "index_tests.rs"]
mod tests;
