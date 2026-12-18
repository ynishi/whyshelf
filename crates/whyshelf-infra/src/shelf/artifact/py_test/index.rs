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
//! Each level keeps a table of the names bound on it (read through [`Index::bindings`],
//! the table of readers below): by `class`, by an import, or otherwise (`def`, an
//! assignment, a target, a walrus, `del`), and whether it holds `from … import *`. What
//! a base of a class refers to
//! ([`Index::name_ref`], and the private `base_ref`) is read from that table: trusted
//! by the rule of the module page, `object`, a class of the same file, a name of
//! another module, or why it cannot be traced. Which classes have bases worth reading
//! is [`Index::traced`]; what their bases came to ([`Lineages`]) is given back to the
//! role of a class and to what its header may make (the table of the module page of
//! `py_test`): a class whose `__test__` certainly comes to `False` through them is no
//! test class, one for which that cannot be told (or a base of the project was not
//! read to its end) is not entered and its header may make a test; otherwise a class
//! read as a test class stays one, one that may be a test class is one whenever its
//! bases reach a test case, and the maker of a header goes only when its bases add
//! nothing, or add test functions by name to a class that is a unittest test case,
//! which takes them ([`Found::Taken`]). Which collector of pytest collects a test class
//! is told too: a class with a trusted base of its own, or whose bases reach a test case
//! ([`TestWhy::CaseThroughBases`]), is a unittest test case, entered for the functions
//! of its own level and those it takes only, never a class nested in it
//! ([`ClassRole::enters_classes`]); only a class whose name starts with `Test` and whose
//! bases do not reach a test case, or one that may be a test class, enters them. So a
//! verdict also turns a class nested in such a case from there to absent. Row C, a class
//! whose name starts with `Test` and that has a constructor and no trusted base, and row
//! X, a class of another name with no `test*` function of its own and no trusted base,
//! are no test class without their bases ([`Index::is_test_class`] reads none), and a
//! unittest test case with them when they reach a test case. The bases of row X are
//! read in a second stage of the walk ([`Index::unnamed`]). What a class is without its
//! bases is read once (`Without`), and what they make of it in one place (`through`),
//! for every row. What a class's own `__dict__` says of
//! `__test__` is read once, in the scan, beside the stop of a level
//! ([`Index::own_switch`]). In the same place,
//! with the same verdict and what the class's own level binds, it is told whether
//! unittest runs [`RUN_TEST`] in a test case in which no `test*` name is found: then a
//! name `runTest` through the class may be a test, and a listing makes its file a part.
//! An import on a level entered for its classes (the module level, or the body of a
//! class entered for the classes nested in it, [`ClassRole::enters_classes`]; never
//! the body of a unittest test case) that binds a name once, by `from module import
//! name [as local]`, is read as the class pytest collects under the name it binds,
//! `class local(module.name): pass`, in the same place as a class
//! ([`Index::import_class`]), by what that name of that module came to, read as a base
//! ([`Lineages::of_base`]): in the third stage of the walk for an import of the module
//! level ([`Index::imports_traced`]), in the fourth for one in a class body
//! ([`Index::class_imports_traced`]). It lists and finds the test functions such a
//! class takes, keeps the import a statement that may make a test where the class's
//! header would be one, and, for a name that starts with `Test` on the module level,
//! which is such a statement without its base read, lets it go where that header
//! would; in a class body such a name stays a statement that may make a test. An import
//! in a block of its level (`if TYPE_CHECKING:`), or a name bound by more than one
//! import or by an import and otherwise (`except ImportError:` and an assignment), may
//! bind the name to any of them or to none when pytest imports the file: it is never
//! entered, and is a statement that may make a test, with that reason
//! ([`Makers::first_bound`]), where one of its classes would give a test, else nothing.
//! A name bound by such an import and also by `class` or by an import of a module is
//! read by which of its bindings may be the one its level holds when its code ends
//! ([`Bindings::at_end`](bound::Bindings::at_end)): where no import is among them, the
//! imports are nothing and its classes are read as any; where the one held is a lone
//! import of the level itself, beside no other binding but classes and modules, it is
//! read as that import, and no class of the name is entered; otherwise no class of the
//! name is entered, and the name is a statement that may make a test where one of its
//! imports (each of them, also one a later binding overwrites: a cautious reading), or
//! a class of it that may be held, would give a test under it.
//!
//! Which bindings a level holds under a name, and of what kind each is, are owned by
//! the module `bound`. Its table of bindings is private to it: every reader reads the
//! bindings of a name through the one entry, [`Index::bindings`], as one value
//! ([`Bindings`](bound::Bindings)), whose methods are the readings of them; and it reads
//! the kind of a binding only through the questions of [`BoundAs`], whose doc holds the
//! grid of kinds by questions. The readers (a new reading or a new kind changes the
//! cells of their rows):
//!
//! | reader | reading of the bindings | questions of a kind | what it answers | reached from |
//! |---|---|---|---|---|
//! | [`Index::binding`] | `by_count` | `for_base` (in `by_count`) | [`Binding`] | `name_ref`; tests |
//! | [`Index::name_ref`] | `by_count` (through `binding`) | none of its own | [`BaseRef`] | `base_ref`; the lineage |
//! | [`Index::defines`] | `count` | none | [`Defines`] | `find`; `held` |
//! | `Index::base_ref`, its shadow check | `is_bound` | none | [`BaseRef`] | `refs`, `base_body` |
//! | [`Index::base_body`], its `run_test` | `is_bound` | none | [`BaseBody`] | the lineage; `fixture` |
//! | `Index::own_switch_of`, its `hooks` | `is_bound` | none | [`OwnSwitch`] | [`Index::own_switch`] (the lineage), `base_body` |
//! | `Index::own_of`, its `run_test` | `first` | none | `Own` | `stages`, `through_of` |
//! | `Index::import_read` | `is_bound`, `each`, `count`, `at_end` | `imported`, `class`, `module` | `ImportRead` | `level_imports`, `class_read`, `import_class` |
//! | `Index::level_imports` | through `import_read` | `imported` | the imports read as classes | [`Index::imports_traced`], [`Index::class_imports_traced`] (the lineage) |
//! | [`Index::import_class`] | through `import_read` | `imported`, `class` | `ImportClass` | `import_makers`, `import_goes`, `find` |
//! | `Index::import_makers` | through `import_class` | `class` | a role and `ClassMakers` | `find`, `list_imports` |
//! | the scan's `bound` (a writer) | none | `is_import`, `imported` | the makers of a level, and `sets` | the scan |
//!
//! Where `import_read`, `import_class` and `import_makers` fall to their last branch
//! (`else`), what lands there is a binding that answers none of the questions they ask:
//! the answers of the questions decide it, not the readers. A new kind that answers
//! none of them lands there too, so each such branch must be read again for it.
//!
//! The scan keeps these records of bindings apart from the table, and their readers
//! read them outside the entry:
//!
//! - each `from module import name [as local]` of a level, as `(local, module, name)`
//!   in the order of the file ([`Index::imported`]): read by `level_imports` and
//!   `list_imports` for the order of the file across names, which the table does not
//!   keep (each name they take is then read through `import_read`); and by `fixture`
//!   on the module level, which follows every such import to the fixtures it may offer,
//!   whichever binding the level holds;
//! - the module of each `from … import *` of a level ([`Index::stars`]): read by
//!   `fixture`, for the same lookup; the table keeps only the first star, as a
//!   statement;
//! - what the bindings of a level's own `__test__` give (`test_bound`, `test_direct`,
//!   `test_deleted`, `test_deleted_direct`): read by `own_switch_of`, as they keep what
//!   a literal value gives and `del __test__`, which the table does not (`__test__ =
//!   value` and `del __test__` are not recorded in it);
//! - the imports of `unittest` on the module level (`unittest`, `from_unittest`): read
//!   by the trusted check of `name_ref`, since a base trusted by the rule of the module
//!   page is trusted whatever else binds its name, so it asks nothing of which binding
//!   the level holds.
//!
//! For what a test holds (`held`), each level also keeps its units ([`Unit`]: each `def`
//! and `class` on it, whole, with what its decorators say of a fixture), its
//! `pytestmark` statements and its `from … import *`; and the file keeps, wherever they
//! are, its `import` statements ([`ImportAt`]), the calls whose literal arguments name
//! fixtures or modules ([`Called`]), and its `pytest_plugins` ([`Plugins`]).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use whyshelf_core::domain::nonempty::NonEmptySet;

use super::lex::{Tk, Tokens};
use super::lineage::{BaseUntold, BaseVerdict, Inherits, Lineages, Outcomes, Switched};
use super::module::ModuleKind;
use super::name::{Ident, KEYWORDS, Wanted};
use super::{
    CLASS_PREFIX, HARMFUL_LINKS, HARMLESS, MAKER_TEXT, RUN_TEST, SHOWN, TEST_PREFIX,
    is_trusted_bare, trusted_of,
};

mod bound;

use bound::{Bound, BoundAs, BoundNames, Reaching};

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
/// first header of a class kept a maker for what its bases came to, with that verdict;
/// and the first import, or header of a class beside an import of its name, kept one as
/// it binds its name only in a block of its level, or beside another binding of it
/// ([`Index::import_class`]), with whether it is a class.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Makers {
    pub(super) first: Vec<Maker>,
    pub(super) more: usize,
    base: Option<BaseWhy>,
    bound: Option<BoundWhy>,
}

/// The header of a class kept a maker for what its bases came to, and the verdict.
#[derive(Debug, Clone, PartialEq, Eq)]
struct BaseWhy {
    header: Maker,
    verdict: BaseVerdict,
}

/// An import, or the header of a class beside an import of its name, kept a maker as it
/// binds its name only in a block of its level, or beside another binding of it; and
/// whether it is a class.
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

    /// The header of a class, kept a maker for what its bases came to (`verdict`).
    fn add_base(&mut self, header: Maker, verdict: BaseVerdict) {
        if self.base.is_none() {
            self.base = Some(BaseWhy {
                header: header.clone(),
                verdict,
            });
        }
        self.add(header);
    }

    /// An import kept a maker as it binds its name only in a block of its level, or
    /// beside another import of it.
    fn add_bound(&mut self, import: Maker) {
        self.add_bound_as(import, false);
    }

    /// The header of a class kept a maker as it binds its name beside an import of it,
    /// either of which its level may hold when its code ends.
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

    /// Whether the first maker is an import, or the header of a class beside an import
    /// of its name, kept one as it binds its name only in a block of its level, or
    /// beside another binding of it.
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

    /// What the bases of a class came to, when the first maker is the header of that
    /// class, kept a maker for it.
    pub(super) fn first_base(&self) -> Option<&BaseVerdict> {
        match (&self.base, self.first.first()) {
            (Some(base), Some(first)) if base.header == *first => Some(&base.verdict),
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
    /// A name a level of the test file entered for its classes binds by one `from
    /// module import name [as local]` that it holds when its code ends (beside no other
    /// binding, or after classes and imports of modules of the name), read as `class
    /// local(module.name): pass`: the class whose body that level is (none for the
    /// module level), and the module and the name it imports ([`Index::import_class`]).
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

/// Whether a class is read as a test class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ClassRole {
    /// It is collected, and why.
    Test(TestWhy),
    /// It is not collected, and why.
    NotTest(NotTestWhy),
    /// Its name does not say, its base is not trusted, and it has `test*` methods:
    /// they may be collected.
    MayBe(MayBeWhy),
    /// It would be a test class, or one that may be, but whether pytest collects it
    /// cannot be told: what `__test__` comes to through its bases cannot be told, or a
    /// base of the project was not read to its end. It is not entered: a name through
    /// it cannot be told, and its header is a statement that may make a test.
    Untold,
}

impl ClassRole {
    /// Whether a class read so, when it is entered, is entered for the classes of its
    /// level too: only a class read as collected by pytest's plain collector
    /// ([`TestWhy::Named`]) and one that may be a test class. A unittest test case
    /// ([`TestWhy::Trusted`], [`TestWhy::CaseThroughBases`]) is entered for its own
    /// functions and those it takes only: pytest's collector of a unittest case yields
    /// the names unittest's loader gives, never a class nested in it. The one owner of
    /// whether a role enters the classes of its level: the lookup and the listing read
    /// it here, and the classes whose bases are read ([`Index::traced`]) through
    /// `Without::descends`, which is derived from it.
    pub(super) fn enters_classes(&self) -> bool {
        matches!(self, Self::Test(TestWhy::Named) | Self::MayBe(_))
    }
}

/// Why a class is collected, which tells by which collector of pytest: a unittest test
/// case ([`TestWhy::Trusted`], [`TestWhy::CaseThroughBases`]), or a class of the plain
/// collector ([`TestWhy::Named`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TestWhy {
    /// A base of its own is trusted: a unittest test case, whatever its bases come to.
    Trusted,
    /// Its name starts with [`CLASS_PREFIX`], it has no constructor, no base of its own is
    /// trusted, and its bases do not reach a test case (they reach none, are not read,
    /// or are outside the project): read as collected by the plain collector, the one
    /// reason that enters the classes nested in it.
    Named,
    /// No base of its own is trusted, and its bases, `__test__` through them read as
    /// today, reach a test case (rows N1, M, C and X): a unittest test case, whatever
    /// its name, and whether it has a constructor or `test*` functions of its own
    /// (what a constructor takes is not read). It is entered for the functions of its
    /// own level and those it takes only, never a class nested in it.
    CaseThroughBases,
}

/// Why a class is not collected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NotTestWhy {
    /// `__test__ = False` is in its body.
    SwitchedOff,
    /// `__test__` is known to come to `False` through its bases.
    SwitchedOffByBases,
    /// Its name starts with [`CLASS_PREFIX`] and it has an `__init__` or `__new__`, and
    /// pytest's plain collector does not collect such a class; unless a trusted base, or
    /// bases that reach a test case ([`TestWhy::CaseThroughBases`]), make it a unittest
    /// test case, which enters no class nested in it.
    Constructor,
    /// Its name does not start with `Test`, and no base makes it a test case.
    Name,
}

/// Why a class may be collected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MayBeWhy {
    /// Its name does not start with `Test`, and its base is not trusted.
    UntrustedBase,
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
}

/// What a name is bound to on a level: the one judgement of it, read only by what a
/// base refers to ([`Index::name_ref`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Binding {
    /// Once, by `class`: the class.
    Class(ClassAt),
    /// Once, by `from module import name`.
    Imported { module: ModuleRef, name: String },
    /// Once, by `import`: the module it names.
    Module(ModuleRef),
    /// More than once: the second binding.
    Rebound(Maker),
    /// Once, otherwise than by `class` or an import (`def`, an assignment, a target, a
    /// walrus, `del`).
    Other(Maker),
    /// Not at all.
    Unbound,
    /// Not at all, and `from … import *` may bind it.
    Starred(Maker),
}

/// What a base of a class refers to: the one judgement of it, read by the role of a
/// class and by the lineage of its bases.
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
    /// It cannot be traced, and why.
    Untraceable(BaseUntold),
}

impl BaseRef {
    /// Whether the base is neither trusted nor `object`: one that may make a test.
    fn is_untrusted(&self) -> bool {
        !matches!(self, Self::Trusted(_) | Self::Inert)
    }
}

/// What a class read as a base holds that the lineage of its bases is made of. Whether
/// its body binds one name otherwise than by a test function is [`Index::defines`]'s;
/// the flags here tell, for any name, whether the base may add a test not told by name,
/// and cover every body that reads as binding a name otherwise there.
#[derive(Debug, Clone)]
pub(super) struct BaseBody {
    /// What each of its own bases refers to.
    pub(super) bases: Vec<BaseRef>,
    /// The names of the test functions of its body.
    pub(super) tests: BTreeSet<String>,
    /// Whether its body has a function that starts like a test and is none (a fixture).
    pub(super) not_tests: bool,
    /// Whether its body holds a class: pytest collects a test class nested in any
    /// class of the bases of a class.
    pub(super) holds_class: bool,
    /// Whether its body holds a statement that may make a test (a non-literal
    /// `__test__` among them).
    pub(super) makes: bool,
    /// Whether it is decorated.
    pub(super) decorated: bool,
    /// Whether it names a metaclass.
    pub(super) metaclass: bool,
    /// Whether its body binds [`RUN_TEST`], by a `def` or otherwise.
    pub(super) run_test: bool,
    /// What its own `__dict__` says of `__test__` ([`Index::own_switch`]).
    pub(super) own: OwnSwitch,
}

/// What a class's own `__dict__` says of `__test__`, the attribute pytest reads before
/// it collects a class, read from its header, its body and the statements of its file:
/// the one reading of it beside the stop of a level ([`Index::own_switch`]). A level
/// stops at any literal `False` on it; this tells where the binding is and what may
/// change it, for the lookup through the bases (`lineage::resolve`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct OwnSwitch {
    /// How its body binds `__test__`.
    pub(super) binding: OwnBinding,
    /// Whether something other than those bindings may change its own `__dict__`,
    /// during or after its body: a decorator that is not `pytest.mark.<name>` (with
    /// `(…)` or not), a `metaclass=`, a statement of its body that may make a test, or,
    /// anywhere on a level of its file (its own body included), a statement that may
    /// make a test other than an import, or a call whose chain is not harmless.
    pub(super) may_set: bool,
    /// Whether it binds `__init_subclass__` in any form or names a `metaclass=`: a hook
    /// that runs for every class built on it.
    pub(super) hooks: bool,
}

/// How the body of a class binds `__test__`: a literal `False` or `True`, or any other
/// value or form of binding (a tuple target, `+=`, `def`, `for`, an import, a walrus),
/// whose outcome is not read; bindings that disagree give their union.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum OwnBinding {
    /// Nothing binds it.
    #[default]
    Unbound,
    /// A binding is a statement of the body itself, outside every compound block, and
    /// no `del __test__` is in it: the key is certainly there. Or nothing binds it and
    /// a `del __test__` is a statement of the body itself: it raises `NameError`, the
    /// class is never made, and that is read as a literal `False`.
    Certain(Outcomes),
    /// Every binding is in a compound block, or a `del __test__` is in the body: the
    /// key may be missing; beside a `del`, the class may never be made (a `False`).
    Maybe(Outcomes),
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
    /// `**kwargs` and the markers `*` and `/`), whether it is a test, and what its
    /// decorator says of a fixture, when it is one.
    Def {
        name: String,
        params: Vec<String>,
        test: bool,
        fixture: Option<FixtureMark>,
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
/// `py_test`, read from its header and its level alone. The one reading of it: the
/// role of a class ([`Index::role`]), what its header may make, and which classes have
/// bases worth reading ([`Index::traced`]) all start from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Without {
    /// `__test__ = False` is in its body (row S): no verdict changes it.
    Off,
    /// A test class: a trusted base makes it one (rows O and D), a unittest test case
    /// that enters no nested class; or its name and no constructor (row N1), which enters
    /// them unless its bases reach a test case.
    TestClass(TestWhy),
    /// Its name starts with [`CLASS_PREFIX`], it has an `__init__` or a `__new__` on its
    /// level, and no base of it is trusted (rows C and C0): no test class, unless its
    /// bases reach a test case, which pytest's collector of a unittest case does not skip
    /// for its constructor (what the constructor takes is not read).
    Constructed,
    /// Its name does not say, a base of it is not trusted, and it has `test*` methods
    /// (row M): it may be a test class, and is a unittest test case when its bases reach
    /// one.
    MayBe,
    /// Its name does not say, it has no `test*` method, no base of it is trusted, and a
    /// base of it is neither trusted nor `object` (row X): no test class, unless its
    /// bases reach a test case, which pytest's collector of a unittest case collects
    /// whatever its name ([`TestWhy::CaseThroughBases`]). Its bases are read after the
    /// classes of the other rows ([`Index::unnamed`]).
    Unnamed,
    /// Its name does not say, and nothing else makes it a test class: row X with no
    /// base but `object`, or none.
    NoName,
}

impl Without {
    /// The row of a class named `name`, whose level holds `__test__ = False` when `off`
    /// and an `__init__` or a `__new__` when `constructed`, and whose header and level
    /// say `own`. The one rule of the rows: a class of the file ([`Index::without`]) and
    /// an import read as a class with that one base and nothing of its own
    /// ([`Index::import_class`]) are read by it.
    fn of(name: &str, off: bool, constructed: bool, own: &Own) -> Self {
        if off {
            Self::Off
        } else if own.trusted {
            Self::TestClass(TestWhy::Trusted)
        } else if name.starts_with(CLASS_PREFIX) {
            if constructed {
                Self::Constructed
            } else {
                Self::TestClass(TestWhy::Named)
            }
        } else if own.untrusted && own.test_names {
            Self::MayBe
        } else if own.untrusted {
            Self::Unnamed
        } else {
            Self::NoName
        }
    }

    /// Whether what its bases come to may change what it is, in the first stage of the
    /// walk: rows D, N1, C and M (a class of them with no base that is neither trusted
    /// nor `object` has none read). Row X ([`Without::Unnamed`]) is read in the second.
    fn reads_bases(self) -> bool {
        self != Self::Unnamed && self.as_test_case().is_some()
    }

    /// Whether it is entered with no verdict read, and why it is a test class when its
    /// bases reach a test case with `__test__` through them read as today: a trusted base
    /// of its own keeps it [`TestWhy::Trusted`], and any other row is then
    /// [`TestWhy::CaseThroughBases`]. Or why no verdict makes it one. The one mapping of
    /// a row to what [`through`] starts from.
    fn read(self) -> Result<(Entered, TestWhy), NotTestWhy> {
        match self {
            Self::Off => Err(NotTestWhy::SwitchedOff),
            Self::NoName => Err(NotTestWhy::Name),
            Self::TestClass(TestWhy::Trusted) => {
                Ok((Entered::Yes(TestWhy::Trusted), TestWhy::Trusted))
            }
            Self::TestClass(why @ (TestWhy::Named | TestWhy::CaseThroughBases)) => {
                Ok((Entered::Yes(why), TestWhy::CaseThroughBases))
            }
            Self::Constructed => Ok((
                Entered::No(NotTestWhy::Constructor),
                TestWhy::CaseThroughBases,
            )),
            Self::Unnamed => Ok((Entered::No(NotTestWhy::Name), TestWhy::CaseThroughBases)),
            Self::MayBe => Ok((Entered::MayBe, TestWhy::CaseThroughBases)),
        }
    }

    /// Why it is a test class when its bases reach a test case: none for a class no
    /// verdict makes one.
    fn as_test_case(self) -> Option<TestWhy> {
        self.read().ok().map(|(_, why)| why)
    }

    /// Whether a class nested in it may be entered, so that [`Index::traced`] goes into
    /// its body: only when the role it has with no verdict read enters the classes of its
    /// level ([`ClassRole::enters_classes`], the one owner of that rule). A verdict only
    /// ever turns a role that enters them into a test case, which does not, never the
    /// other way; so no class nested in a class with a trusted base, or in one of row C
    /// or X, is traced.
    fn descends(self) -> bool {
        self.read()
            .is_ok_and(|(entered, _)| entered.role().enters_classes())
    }
}

/// What the verdict of the bases of a class makes of it, for every row of the table of
/// the module page of `py_test`: whether it is entered, what keeps its header a maker,
/// and what runs [`RUN_TEST`] in it.
#[derive(Debug, PartialEq, Eq)]
struct Through<'l> {
    entered: Entered,
    header: Header<'l>,
    /// Where the [`RUN_TEST`] unittest runs in it comes from: a test case of `unittest`
    /// in which no `test*` name is found, its own or through its bases, that binds it or
    /// takes it from them, so that a name [`RUN_TEST`] through it may be a test.
    run_test: Option<RunTestFrom<'l>>,
    /// The test functions it takes from its bases, by name: only for a class that is a
    /// unittest test case (a trusted base of its own, or bases that reach one), whose
    /// bases add those and nothing that is not told by name, its `__test__` through them
    /// read as today. unittest's loader reads the names a class inherits.
    taken: Option<&'l NonEmptySet<String>>,
}

impl Through<'_> {
    /// Not a test class, for `why`: its header makes nothing.
    fn out(why: NotTestWhy) -> Self {
        Self {
            entered: Entered::No(why),
            header: Header::None,
            run_test: None,
            taken: None,
        }
    }
}

/// One binding of a name by `from module import name [as local]` on a level: the
/// module, the name it imports, and the binding.
type ImportBinding<'s> = (&'s ModuleRef, &'s str, &'s Bound);

/// What the bindings of a name of a level by `from module import name [as local]`
/// come to before any base is read ([`Index::import_read`]).
#[derive(Debug)]
enum ImportRead<'s> {
    /// One import, a statement of the level itself, that the level holds when its code
    /// ends: the one binding of the name, or one after classes and imports of modules of
    /// it, beside no other import and no other binding: its module, the name it imports,
    /// and the binding.
    Direct(ImportBinding<'s>),
    /// The level may hold any of several bindings of the name, or none: each import of
    /// the name, and each class of it the level may hold, in the order of the file.
    /// Every import is kept, also one that a later binding of the level itself
    /// overwrites (a from-import, then a class, then a from-import in a block): a
    /// cautious reading, which may keep a statement that may make a test pytest never
    /// sees.
    Bound(Vec<&'s Bound>),
    /// A class, an import of a module or another binding of the level itself comes
    /// after every import of the name: the imports are nothing.
    Overwritten,
}

/// What an import of a level is, read as the class pytest collects under the name it
/// binds ([`Index::import_class`]).
#[derive(Debug)]
enum ImportClass<'l, 's> {
    /// The import the level holds under the name when its code ends, as
    /// [`ImportRead::Direct`] says: the module and the name it imports, the class, and
    /// the statement, its header.
    Direct {
        module: &'s ModuleRef,
        name: &'s str,
        through: Through<'l>,
        statement: &'s Maker,
    },
    /// Bound only in a block of the level, by more than one import, by an import and
    /// otherwise, or by an import and a class or an import of a module either of which
    /// the level may hold: the first import, or class the level may hold, that would
    /// give a test under the name, none when none would.
    Bound { gives: Option<&'s Bound> },
    /// Every import of the name is overwritten ([`ImportRead::Overwritten`]).
    Overwritten,
}

/// Whether a class is entered, given what its bases came to: mapped one to one to a
/// [`ClassRole`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Entered {
    No(NotTestWhy),
    /// Whether pytest collects it cannot be told: it is not entered, and its header may
    /// make a test.
    Untold,
    Yes(TestWhy),
    MayBe,
}

impl Entered {
    fn role(self) -> ClassRole {
        match self {
            Self::No(why) => ClassRole::NotTest(why),
            Self::Untold => ClassRole::Untold,
            Self::Yes(why) => ClassRole::Test(why),
            Self::MayBe => ClassRole::MayBe(MayBeWhy::UntrustedBase),
        }
    }
}

/// What keeps the header of a class a statement that may make a test, besides a
/// decorator and a `metaclass=` (which [`Index::class_makers`] reads).
#[derive(Debug, PartialEq, Eq)]
enum Header<'l> {
    /// Nothing: no base of it is untrusted, or its bases add nothing or take it out.
    None,
    /// A base not trusted, its bases not read.
    Kept,
    /// What its bases came to: they may add a test, or whether it is collected cannot be
    /// told.
    Bases(&'l BaseVerdict),
}

/// Where the [`RUN_TEST`] a class runs comes from.
#[derive(Debug, PartialEq, Eq)]
enum RunTestFrom<'l> {
    /// Its own level binds it: the first binding.
    Own(Maker),
    /// A class its bases read binds it: what they came to.
    Bases(&'l BaseVerdict),
}

/// What a class on the way may make: by its header, whatever is sought through it; and
/// [`RUN_TEST`], which unittest runs in it, only where that name is sought. Beside them,
/// the test functions it takes from its bases ([`Through`]).
#[derive(Debug, Default)]
struct ClassMakers {
    header: Makers,
    run_test: Makers,
    taken: Option<NonEmptySet<String>>,
}

/// What the header and the level of a class say that [`through`] needs besides the
/// verdict of its bases.
#[derive(Debug, Clone, Default)]
struct Own {
    /// A base of it is trusted directly.
    trusted: bool,
    /// A base of it is neither trusted nor `object`.
    untrusted: bool,
    /// Its level has a function whose name starts with [`TEST_PREFIX`].
    test_names: bool,
    /// The first binding of [`RUN_TEST`] on its level.
    run_test: Option<Maker>,
}

impl Own {
    /// Whether, with bases that add no `test*` name and whose switch is read as today, unittest
    /// runs [`RUN_TEST`] in the class: none of its own, and it binds the name or its
    /// bases do (`inherits`).
    fn runs_run_test<'l>(
        &self,
        verdict: &'l BaseVerdict,
        inherits: &Inherits,
    ) -> Option<RunTestFrom<'l>> {
        if self.test_names {
            return None;
        }
        match (&self.run_test, inherits) {
            (Some(own), _) => Some(RunTestFrom::Own(own.clone())),
            (None, Inherits::RunTest) => Some(RunTestFrom::Bases(verdict)),
            (None, Inherits::Nothing | Inherits::Tests(_) | Inherits::MayAdd) => None,
        }
    }
}

/// What the verdict of the bases of a class (`verdict`, none when they were not read)
/// makes of it, given what it is without them (`without`) and what its own header and
/// level say (`own`). The one place that tells, for every row of the table of the module
/// page of `py_test`, whether pytest collects it, whether the maker of its header goes
/// and whether unittest runs its [`RUN_TEST`], and which test functions it takes from
/// its bases. For row X the arms that leave it out come first ([`Without::Unnamed`]).
/// The switch is read next: off takes the class out, and one that cannot be told (or a
/// base not read to its end) leaves whether it is collected untold; only a switch read
/// as today goes on to the rest. The header stays a maker only for a base that is not
/// trusted.
fn through<'l>(verdict: Option<&'l BaseVerdict>, without: Without, own: &Own) -> Through<'l> {
    let (today, case) = match without.read() {
        Ok(read) => read,
        Err(why) => return Through::out(why),
    };
    // What a base not trusted keeps of the header, for what the bases came to.
    let kept = |verdict: &'l BaseVerdict| {
        if own.untrusted {
            Header::Bases(verdict)
        } else {
            Header::None
        }
    };
    let untold = |verdict: &'l BaseVerdict| Through {
        entered: Entered::Untold,
        header: kept(verdict),
        run_test: None,
        taken: None,
    };
    // Row X: no test class but where its bases reach a test case. These arms come before
    // the switch is read: bases that reach none, or a base outside the project, leave it
    // out whatever they add or what `__test__` comes to through them; bases not read to
    // their end leave it out only where no such base is of the project and none reached
    // a test case.
    if without == Without::Unnamed {
        match verdict {
            None
            | Some(
                BaseVerdict::Unread {
                    project: false,
                    case: false,
                    ..
                }
                | BaseVerdict::Plain { .. }
                | BaseVerdict::Outside { .. },
            ) => return Through::out(NotTestWhy::Name),
            Some(unread @ BaseVerdict::Unread { .. }) => return untold(unread),
            Some(BaseVerdict::TestCase { .. }) => {}
        }
    }
    let Some(verdict) = verdict else {
        // Bases not read: one not trusted keeps the header a maker, which covers any
        // name through the class; with none, a test case runs its own `runTest`. A class
        // of row C stays out.
        if let Entered::No(why) = today {
            return Through::out(why);
        }
        let runs = own.trusted && !own.untrusted && !own.test_names;
        return Through {
            entered: today,
            header: if own.untrusted {
                Header::Kept
            } else {
                Header::None
            },
            run_test: own.run_test.clone().filter(|_| runs).map(RunTestFrom::Own),
            taken: None,
        };
    };
    let switch = match verdict {
        BaseVerdict::Unread { .. } => return untold(verdict),
        BaseVerdict::TestCase { switch, .. }
        | BaseVerdict::Plain { switch, .. }
        | BaseVerdict::Outside { switch, .. } => *switch,
    };
    match switch {
        Switched::Off => return Through::out(NotTestWhy::SwitchedOffByBases),
        Switched::Untold(_) => return untold(verdict),
        Switched::AsToday => {}
    }
    match (verdict, without) {
        // Bases that reach a test case and add nothing: it is one; a class that may be
        // one and runs `runTest` stays one that may be, as without them.
        (
            BaseVerdict::TestCase {
                inherits: inherits @ (Inherits::Nothing | Inherits::RunTest),
                ..
            },
            _,
        ) => {
            let runs = own.runs_run_test(verdict, inherits);
            let entered = match today {
                Entered::MayBe if runs.is_some() => Entered::MayBe,
                Entered::No(_) | Entered::Untold | Entered::Yes(_) | Entered::MayBe => {
                    Entered::Yes(case)
                }
            };
            Through {
                entered,
                header: Header::None,
                run_test: runs,
                taken: None,
            }
        }
        // Bases that reach a test case and add test functions by name, and nothing else:
        // it is one, and takes them; with a `test*` name, unittest runs no `runTest`.
        (
            BaseVerdict::TestCase {
                inherits: Inherits::Tests(tests),
                ..
            },
            _,
        ) => Through {
            entered: Entered::Yes(case),
            header: Header::None,
            run_test: None,
            taken: Some(tests),
        },
        // Bases that reach no test case leave a class with a constructor out.
        (BaseVerdict::Plain { .. }, Without::Constructed) => Through::out(NotTestWhy::Constructor),
        // Bases that reach no test case and add test functions by name: a class with a
        // trusted base of its own is a unittest test case, and takes them. One that is a
        // test class by its name alone is collected by pytest's plain collector, which is
        // not read: its header stays a maker (below).
        (
            BaseVerdict::Plain {
                inherits: Inherits::Tests(tests),
                ..
            },
            Without::TestClass(_),
        ) if own.trusted => Through {
            entered: today,
            header: Header::None,
            run_test: None,
            taken: Some(tests),
        },
        // Bases that reach no test case and add nothing: the class is a test case only by
        // a trusted base of its own.
        (
            BaseVerdict::Plain {
                inherits: inherits @ (Inherits::Nothing | Inherits::RunTest),
                ..
            },
            Without::TestClass(_),
        ) => Through {
            entered: today,
            header: Header::None,
            run_test: own.runs_run_test(verdict, inherits).filter(|_| own.trusted),
            taken: None,
        },
        // A base outside the project leaves a class with a constructor not entered:
        // whether its bases reach a test case is not read.
        (BaseVerdict::Outside { .. }, Without::Constructed) => untold(verdict),
        // Bases that reach a test case and may add a test: it is a unittest test case,
        // whatever it is without them, its header kept.
        (BaseVerdict::TestCase { .. }, _) => Through {
            entered: Entered::Yes(case),
            header: kept(verdict),
            run_test: None,
            taken: None,
        },
        // Bases that reach no test case and may add a test, or a base outside the
        // project: what it is without them, its header kept.
        (
            BaseVerdict::Plain { .. } | BaseVerdict::Outside { .. } | BaseVerdict::Unread { .. },
            _,
        ) => Through {
            entered: match today {
                Entered::No(_) => Entered::Yes(case),
                Entered::Untold | Entered::Yes(_) | Entered::MayBe => today,
            },
            header: kept(verdict),
            run_test: None,
            taken: None,
        },
    }
}

/// One thing a level holds by name.
#[derive(Debug, Clone)]
pub(super) enum Entry {
    /// A test function: where it is.
    Test(Span),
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
    /// The first decorator of the class, when it has any.
    decorated: Option<Maker>,
    /// Whether every decorator of the class is `pytest.mark.<name>`, with `(…)` or not
    /// (true with none): pytest's mark stores only `pytestmark` and gives the class back
    /// unchanged, so it sets no `__test__`.
    marks_only: bool,
    /// Whether a `metaclass=` is among its keywords.
    metaclass: Metaclass,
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
    /// Any other expression (a call, a subscript, a star).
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
/// a statement that may make a test on its level, and an import read as a class
/// ([`Index::import_class`]) adds no statement of its own where its binding is one
/// already.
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
    /// An import on the module level that binds `local`, a name that starts with
    /// `Test`, to a name of a module: it may, unless that name was read as a base and
    /// the class read under `local` keeps no header ([`Index::import_class`]). Only on
    /// the module level: on another level, such an import stays a statement that may
    /// make a test whatever its base came to (the scan's `bound`).
    Import { local: String, maker: Maker },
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
    /// The name each import after those binds.
    more_imports: Vec<String>,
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

    fn add_import(&mut self, local: String, maker: Maker) {
        if self.always < SHOWN {
            self.first.push(LevelMaker::Import { local, maker });
        } else {
            self.more_imports.push(local);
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
    /// Each `def` and `class` on it, in the order of the file.
    units: Vec<Unit>,
    /// The tokens of each `pytestmark = …` on it.
    marks: Vec<(usize, usize)>,
    /// The module of each `from … import *` on it.
    stars: Vec<ModuleRef>,
    /// Each binding by `from module import name [as local]` on it, as `(local, module,
    /// name)`, in the order of the file.
    imported: Vec<(String, ModuleRef, String)>,
    /// What its bindings of `__test__` may give, together ([`OwnBinding`]).
    test_bound: Outcomes,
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
    fn new(owner: Option<String>) -> Self {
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
            units: Vec::new(),
            marks: Vec::new(),
            stars: Vec::new(),
            imported: Vec::new(),
            test_bound: Outcomes::NONE,
            test_direct: false,
            test_deleted: false,
            test_deleted_direct: false,
            sets: false,
        }
    }

    /// A binding of `__test__` on it that gives `outcome`; `direct` when it is a
    /// statement of the body itself.
    fn bind_test(&mut self, outcome: Outcomes, direct: bool) {
        self.test_bound = self.test_bound.union(outcome);
        self.test_direct |= direct;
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
    fn named(&self, name: &str) -> impl Iterator<Item = &Entry> {
        self.by_name
            .get(name)
            .into_iter()
            .flatten()
            .map(|&at| &self.slots[at].entry)
    }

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
}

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

    /// Whether the class at `at` is read as a test class, or as one that may be, with no
    /// base read: the classes whose tests are another test's.
    pub(super) fn is_test_class(&self, at: ClassAt) -> bool {
        let Some(Entry::Class { class, level }) = self
            .levels
            .get(at.on)
            .and_then(|here| here.slots.get(at.slot))
            .map(|slot| &slot.entry)
        else {
            return false;
        };
        !matches!(
            self.role(at, class, *level, &Lineages::default()),
            ClassRole::NotTest(_)
        )
    }

    /// What the level `level` binds `name` to, for the lookup of a test function a class
    /// takes from its bases: nothing, test functions alone (each `def` binds it, and
    /// nothing else does, nor may make a function there), or something else. The one
    /// owner of whether a level binds a name otherwise than by a test function: the
    /// lookup of a name taken ([`Index::find`]) reads it on the level of the class that
    /// takes it, and the holding walk on each class of Python's order. What the lineage
    /// reads of a base's body ([`BaseBody`]) answers another question, whether the base
    /// may add a test not told by name, for any name; it holds the same facts (a
    /// function named like a test that is none, a class, a statement that may make a
    /// test), so that every body this calls otherwise makes the lineage say "may add"
    /// (held together by a test).
    pub(super) fn defines(&self, level: usize, name: &str) -> Defines {
        let Some(here) = self.levels.get(level) else {
            return Defines::Nothing;
        };
        let mut spans = Vec::new();
        let mut other = false;
        for entry in here.named(name) {
            match entry {
                Entry::Test(span) => spans.push(*span),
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

    /// What `name` is bound to on `level`: once by `class` or an import, more than
    /// once, otherwise, not at all, or not at all beside `from … import *`
    /// ([`Bindings::by_count`](bound::Bindings::by_count)).
    pub(super) fn binding(&self, level: usize, name: &str) -> Binding {
        self.bindings(level, name).by_count()
    }

    /// What the name `names` (a name, then the attributes after it), written on the
    /// module level of a file of `kind`, refers to as a base. A base of
    /// [`TRUSTED_BASES`](super::TRUSTED_BASES) is trusted only when the module or the
    /// name is bound by an import of the module level, as the module page says; a name
    /// is followed only when it is bound once, by `class` or an import; in a package, a
    /// name bound by nothing with attributes after it is a module of the package.
    pub(super) fn name_ref(&self, names: &[String], kind: ModuleKind) -> BaseRef {
        let Some((head, rest)) = names.split_first() else {
            return BaseRef::Untraceable(BaseUntold::Dynamic);
        };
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
        match self.binding(0, head) {
            Binding::Class(at) if rest.is_empty() => BaseRef::Here(at),
            // An attribute of a class: not followed.
            Binding::Class(_) => BaseRef::Untraceable(BaseUntold::Dynamic),
            Binding::Imported { module, name } => BaseRef::There {
                module,
                name: std::iter::once(name).chain(rest.iter().cloned()).collect(),
            },
            Binding::Module(module) => match rest.split_last() {
                Some((last, between)) => BaseRef::There {
                    module: module.joined(between),
                    name: vec![last.clone()],
                },
                None => BaseRef::Untraceable(BaseUntold::NotAClass),
            },
            Binding::Unbound if kind == ModuleKind::Package && !rest.is_empty() => BaseRef::There {
                module: ModuleRef {
                    dots: 1,
                    names: vec![head.clone()],
                },
                name: rest.to_vec(),
            },
            Binding::Rebound(_) | Binding::Other(_) => BaseRef::Untraceable(BaseUntold::NotAClass),
            Binding::Starred(_) => BaseRef::Untraceable(BaseUntold::Starred),
            Binding::Unbound => BaseRef::Untraceable(BaseUntold::Unbound),
        }
    }

    /// What the base `base` of the class at `class` refers to, in a file of `kind`: a
    /// base that is no name cannot be traced; a name trusted or `object` is so whatever
    /// else binds it; the head of a name bound in the body of the class just around a
    /// nested class shadows the module level (Python looks at that body, and no other
    /// around it); otherwise the name as the module level binds it.
    fn base_ref(&self, class: ClassAt, base: &Base, kind: ModuleKind) -> BaseRef {
        let Base::Dotted(written) = base else {
            return BaseRef::Untraceable(BaseUntold::Dynamic);
        };
        let names: Vec<String> = written.split('.').map(str::to_owned).collect();
        let named = self.name_ref(&names, kind);
        match named {
            BaseRef::Trusted(_) | BaseRef::Inert => named,
            BaseRef::Here(_) | BaseRef::There { .. } | BaseRef::Untraceable(_) => {
                let around = &self.levels[class.on];
                let shadowed = class.on != 0
                    && names
                        .first()
                        .is_some_and(|head| self.bindings(class.on, head).is_bound());
                if shadowed {
                    BaseRef::Untraceable(BaseUntold::Shadowed {
                        enclosing: around.owner.clone().unwrap_or_default(),
                    })
                } else {
                    named
                }
            }
        }
    }

    /// What each base of the class at `at` of this file refers to.
    fn refs(&self, at: ClassAt, class: &Class) -> Vec<BaseRef> {
        class
            .bases
            .iter()
            .map(|base| self.base_ref(at, base, ModuleKind::Module))
            .collect()
    }

    /// What the class at `at`, read as a base by a file of `kind`, holds: none when no
    /// class is there.
    pub(super) fn base_body(&self, at: ClassAt, kind: ModuleKind) -> Option<BaseBody> {
        let Entry::Class { class, level } = &self.levels.get(at.on)?.slots.get(at.slot)?.entry
        else {
            return None;
        };
        let body = self.levels.get(*level)?;
        Some(BaseBody {
            bases: class
                .bases
                .iter()
                .map(|base| self.base_ref(at, base, kind))
                .collect(),
            tests: body
                .slots
                .iter()
                .filter(|slot| matches!(slot.entry, Entry::Test(_)))
                .map(|slot| slot.name.clone())
                .collect(),
            not_tests: body
                .slots
                .iter()
                .any(|slot| matches!(slot.entry, Entry::NotTest)),
            holds_class: body
                .slots
                .iter()
                .any(|slot| matches!(slot.entry, Entry::Class { .. })),
            makes: body.makers.iter().any(|makers| !makers.is_empty()),
            decorated: class.decorated.is_some(),
            metaclass: class.metaclass == Metaclass::Named,
            run_test: self.bindings(*level, RUN_TEST).is_bound(),
            own: self.own_switch_of(class, *level),
        })
    }

    /// Whether a level of the file holds a statement that may make a test other than an
    /// import, or a call whose chain is not harmless: what may set any class the file
    /// binds, its own or one it hands on.
    pub(super) fn sets(&self) -> bool {
        self.sets
    }

    /// What the own `__dict__` of the class at `at` says of `__test__`: the one entry
    /// of that reading; nothing bound and nothing that may set it where no class is
    /// there.
    pub(super) fn own_switch(&self, at: ClassAt) -> OwnSwitch {
        match self
            .levels
            .get(at.on)
            .and_then(|here| here.slots.get(at.slot))
            .map(|slot| &slot.entry)
        {
            Some(Entry::Class { class, level }) => self.own_switch_of(class, *level),
            Some(Entry::Test(_) | Entry::NotTest) | None => OwnSwitch::default(),
        }
    }

    /// [`Index::own_switch`] of the class `class`, whose body is the level `body`.
    fn own_switch_of(&self, class: &Class, body: usize) -> OwnSwitch {
        let Some(level) = self.levels.get(body) else {
            return OwnSwitch::default();
        };
        // `del __test__` with no binding before it raises `NameError` in the body, so
        // the class is never made and pytest collects nothing: read as a `False`, certain
        // when the `del` is a statement of the body itself and nothing binds it. Beside
        // a binding, whose order is not read, it may raise or leave the key missing.
        let binding = match (level.test_deleted, level.test_bound == Outcomes::NONE) {
            (false, true) => OwnBinding::Unbound,
            (false, false) if level.test_direct => OwnBinding::Certain(level.test_bound),
            (false, false) => OwnBinding::Maybe(level.test_bound),
            (true, true) if level.test_deleted_direct => OwnBinding::Certain(Outcomes::F),
            (true, _) => OwnBinding::Maybe(level.test_bound.union(Outcomes::F)),
        };
        let metaclass = class.metaclass == Metaclass::Named;
        OwnSwitch {
            binding,
            may_set: !class.marks_only
                || metaclass
                || level.makers.iter().any(|makers| !makers.is_empty())
                || self.sets,
            hooks: metaclass || self.bindings(body, INIT_SUBCLASS).is_bound(),
        }
    }

    /// Whether the test `wanted`, sought with no base read, goes through a class whose
    /// bases are read ([`Index::traced`]): only then may what they come to change what
    /// a test found comes to.
    pub(super) fn through_traced(&self, wanted: &Wanted) -> bool {
        let traced: BTreeSet<ClassAt> = self.traced().into_iter().map(|(at, _)| at).collect();
        if traced.is_empty() {
            return false;
        }
        let none = Lineages::default();
        let mut levels = vec![0usize];
        for class in &wanted.classes {
            let mut next = Vec::new();
            for &at in &levels {
                if self.levels[at].switch == Switch::Off {
                    continue;
                }
                for (slot, entry) in self.levels[at].named_at(class.as_str()) {
                    let Entry::Class {
                        class: found,
                        level,
                    } = entry
                    else {
                        continue;
                    };
                    let here = ClassAt { on: at, slot };
                    match self.role(here, found, *level, &none) {
                        ClassRole::Test(_) | ClassRole::MayBe(_) => {
                            if traced.contains(&here) {
                                return true;
                            }
                            next.push(*level);
                        }
                        ClassRole::NotTest(_) | ClassRole::Untold => {}
                    }
                }
            }
            levels = next;
        }
        false
    }

    /// The classes whose bases are worth reading, each with its bases that are neither
    /// trusted nor `object`, in the order of the file: a class on a level that is read,
    /// whose bases may change what it is ([`Without::reads_bases`]), with such a base.
    /// They are the rows D, N1, C and M of the table of the module page of `py_test`:
    /// for any other class no verdict changes what it is. Only the body of a class whose
    /// nested classes may be entered is read for more ([`Without::descends`]): not the
    /// body of a class with a trusted base of its own, nor of a class of row C. Row X
    /// ([`Index::unnamed`]) is apart: its bases are read after these, in the second stage
    /// of the same walk.
    pub(super) fn traced(&self) -> Vec<(ClassAt, Vec<BaseRef>)> {
        self.stages().0
    }

    /// The classes of row X whose bases are read, each with its bases that are neither
    /// trusted nor `object`, in the order of the file: a class on a level that is read,
    /// whose name does not say, with no `test*` function of its own and no trusted base
    /// ([`Without::Unnamed`]). pytest's collector of a unittest case collects such a class
    /// when its bases reach a test case. No class nested in one, nor in a class with a
    /// trusted base of its own, is gathered: a unittest test case is entered for its own
    /// functions and those it takes alone.
    pub(super) fn unnamed(&self) -> Vec<(ClassAt, Vec<BaseRef>)> {
        self.stages().1
    }

    /// The names the imports of the module level bind that are read as classes, each
    /// once, in the order of the file: the module and the name of each import by `from
    /// module import name [as local]` that is not overwritten, whatever that name is
    /// ([`Index::import_class`]). pytest collects under the name an import binds what it
    /// collects in the class of that one base and nothing of its own, so their bases are
    /// read, in the third stage of the same walk, after the classes of [`Index::traced`]
    /// and [`Index::unnamed`]. The imports of the bodies of classes are read after these
    /// ([`Index::class_imports_traced`]).
    pub(super) fn imports_traced(&self) -> Vec<(ModuleRef, String)> {
        let mut out: Vec<(ModuleRef, String)> = Vec::new();
        // A module level switched off makes nothing a test there, so no name is sought
        // through an import of it.
        if self
            .levels
            .first()
            .is_none_or(|level| level.switch == Switch::Off)
        {
            return out;
        }
        self.level_imports(0, &[], &mut out);
        out
    }

    /// The names the imports of the bodies of classes bind that are read as classes,
    /// each once, in the order of the file, but those [`Index::imports_traced`] gives:
    /// the module and the name of each such import on a level the walk of the classes
    /// goes into ([`Index::traced`], the body of a class whose nested classes may be
    /// entered, `Without::descends`). A verdict only ever turns such a class into one
    /// that enters no nested class, so these are every name such an import may be read
    /// by once the bases are read, and some more. Their bases are read in the fourth
    /// stage of the same walk, after the names of the module level.
    pub(super) fn class_imports_traced(&self) -> Vec<(ModuleRef, String)> {
        let module = self.imports_traced();
        let mut out: Vec<(ModuleRef, String)> = Vec::new();
        let (.., walked) = self.stages();
        for level in walked.into_iter().filter(|&level| level != 0) {
            self.level_imports(level, &module, &mut out);
        }
        out
    }

    /// Adds to `out` the module and the name of each import of `level` read as a class,
    /// in the order of the file, but those already in `out` or in `but`.
    fn level_imports(
        &self,
        level: usize,
        but: &[(ModuleRef, String)],
        out: &mut Vec<(ModuleRef, String)>,
    ) {
        for (local, ..) in self.imported(level) {
            let imports: Vec<(&ModuleRef, &str)> = match self.import_read(level, local) {
                Some(ImportRead::Direct((module, name, _))) => vec![(module, name)],
                // Each import among the bindings; a class is not walked here.
                Some(ImportRead::Bound(bindings)) => bindings
                    .into_iter()
                    .filter_map(|one| one.what.imported())
                    .collect(),
                Some(ImportRead::Overwritten) | None => Vec::new(),
            };
            for (module, name) in imports {
                let key = (module.clone(), name.to_owned());
                if !out.contains(&key) && !but.contains(&key) {
                    out.push(key);
                }
            }
        }
    }

    /// What the bindings of `local` on the level `level` by an import `from module
    /// import name [as local]` come to, before any base is read. None where no binding
    /// of it is such an import, or where one is of a module `__future__` or a trusted
    /// base of `unittest` (which holds no test). The rule is the same on every level: a
    /// class body runs in a namespace of its own, which holds, per name, what the last
    /// binding statement that ran stored, as the module's does. Which levels are read
    /// for it is the caller's: those entered for their classes.
    ///
    /// A name bound by such imports and otherwise only by a `def`, an assignment such as
    /// `local = None` under `except ImportError:`, a target or `del`: [`ImportRead::Direct`]
    /// where one import is its one binding and a statement of the level itself, else
    /// [`ImportRead::Bound`] with each import (pytest may bind the name to any of them or
    /// to none).
    ///
    /// A name bound by such an import and also by `class` or by an import of a module is
    /// read by which of its bindings the level may hold when its code ends
    /// ([`Bindings::at_end`](bound::Bindings::at_end)): [`ImportRead::Overwritten`] where
    /// no import is among them; [`ImportRead::Direct`] where the one held is an import of
    /// the level itself and the name has no other import and no binding but classes and
    /// modules besides; else [`ImportRead::Bound`] with each import of the name and each
    /// class of it that may be held. Each import is kept there, also one that cannot be
    /// held (a later binding of the level itself overwrites it): a cautious reading,
    /// which may leave a name cannot tell where pytest collects nothing of that import.
    fn import_read(&self, level: usize, local: &str) -> Option<ImportRead<'_>> {
        let bindings = self.bindings(level, local);
        if !bindings.is_bound() {
            return None;
        }
        let mut imports: Vec<ImportBinding<'_>> = Vec::new();
        let mut otherwise = false;
        let mut mixed = false;
        for one in bindings.each() {
            if let Some((module, name)) = one.what.imported() {
                let stdlib = |names: &[&str]| module.dots == 0 && module.names == names;
                if stdlib(&["__future__"]) || (stdlib(&["unittest"]) && is_trusted_bare(name)) {
                    return None;
                }
                imports.push((module, name, one));
            } else if one.what.class().is_some() || one.what.module().is_some() {
                mixed = true;
            } else {
                otherwise = true;
            }
        }
        let is_import = |one: &&Bound| one.what.imported().is_some();
        if !mixed {
            return match imports.as_slice() {
                [] => None,
                &[import] if bindings.count() == 1 && import.2.direct => {
                    Some(ImportRead::Direct(import))
                }
                _ => Some(ImportRead::Bound(
                    bindings.each().iter().filter(is_import).collect(),
                )),
            };
        }
        let &[first, ..] = imports.as_slice() else {
            return None;
        };
        // The end reading is of the same value as `each` below: `may_be_held` tells a
        // binding held by its address, which holds only as both borrow the same slice.
        let reaching = bindings.at_end();
        let held = reaching.held();
        if !held.iter().any(is_import) {
            return Some(ImportRead::Overwritten);
        }
        // The one binding held is an import, so it is the name's one import.
        if let Reaching::One(_) = reaching
            && imports.len() == 1
            && !otherwise
        {
            return Some(ImportRead::Direct(first));
        }
        let may_be_held = |one: &&Bound| {
            one.what.class().is_some() && held.iter().any(|h| std::ptr::eq(*h, *one))
        };
        Some(ImportRead::Bound(
            bindings
                .each()
                .iter()
                .filter(|one| is_import(one) || may_be_held(one))
                .collect(),
        ))
    }

    /// Whether the class at `at` is read as a class: every class but one whose name an
    /// import of its level read as a class binds, which the level holds or may hold
    /// under the name when its code ends ([`ImportRead::Direct`] and
    /// [`ImportRead::Bound`]): such a class is never entered, and the import says what
    /// the name is ([`Index::import_class`]). On a level that is not entered for its
    /// classes no class is sought, so it is read there for none.
    fn class_read(&self, at: ClassAt) -> bool {
        let Some(slot) = self
            .levels
            .get(at.on)
            .and_then(|level| level.slots.get(at.slot))
        else {
            return true;
        };
        !matches!(
            self.import_read(at.on, &slot.name),
            Some(ImportRead::Direct(_) | ImportRead::Bound(_))
        )
    }

    /// Whether the class at `slot` of the level `on` would give a test under its name:
    /// it is read as a test class, as one that may be, or it is not entered and its
    /// header may make a test.
    fn class_gives(&self, on: usize, slot: usize, lineages: &Lineages) -> bool {
        let Some(Entry::Class { class, level }) = self
            .levels
            .get(on)
            .and_then(|here| here.slots.get(slot))
            .map(|slot| &slot.entry)
        else {
            return false;
        };
        !matches!(
            self.role(ClassAt { on, slot }, class, *level, lineages),
            ClassRole::NotTest(_)
        )
    }

    /// What the import that binds `local` on the level `level` is, read as the class
    /// pytest collects under the name: `class local(module.name): pass`, read by
    /// [`through`] with what that name of that module came to as a base
    /// ([`Lineages::of_base`]), as any class is: its row from its name alone (a name that
    /// starts with `Test`, or another with no `test*` function of its own: row X), one
    /// base that is not trusted, nothing of its own. The one owner of the reading of an
    /// import as a class, by what its bindings come to ([`Index::import_read`]), on every
    /// level entered for its classes. Where the level holds the import under the name
    /// when its code ends, that class, with the import statement as its header. Where it
    /// is in a block of the level (`if TYPE_CHECKING:`, `try`), or the name is bound by
    /// more than one import, or by an import and otherwise, or by an import and a class
    /// or a module either of which the level may hold, pytest may bind the name to any of
    /// them or to none: the first import whose class would give a test under the name (it
    /// takes test functions, runs [`RUN_TEST`], or keeps its header), or class the level
    /// may hold that would ([`Index::class_gives`]), else none. Where every import of the
    /// name is overwritten, nothing of the imports. None for any other binding.
    fn import_class<'s, 'l>(
        &'s self,
        level: usize,
        local: &str,
        lineages: &'l Lineages,
    ) -> Option<ImportClass<'l, 's>> {
        let own = Own {
            untrusted: true,
            ..Own::default()
        };
        let read = |module: &ModuleRef, name: &str| {
            through(
                lineages.of_base(module, &[name.to_owned()]),
                Without::of(local, false, false, &own),
                &own,
            )
        };
        match self.import_read(level, local)? {
            ImportRead::Direct((module, name, one)) => Some(ImportClass::Direct {
                module,
                name,
                through: read(module, name),
                statement: &one.at,
            }),
            ImportRead::Bound(bindings) => {
                let gives = bindings.into_iter().find(|one| {
                    if let Some((module, name)) = one.what.imported() {
                        let class = read(module, name);
                        class.taken.is_some()
                            || class.run_test.is_some()
                            || class.header != Header::None
                    } else if let Some(slot) = one.what.class() {
                        self.class_gives(level, slot, lineages)
                    } else {
                        false
                    }
                });
                Some(ImportClass::Bound { gives })
            }
            ImportRead::Overwritten => Some(ImportClass::Overwritten),
        }
    }

    /// What the import that binds `local` on the level `level`, read as a class, may
    /// make and takes ([`Index::import_class`]), as [`Index::class_makers`] tells it of
    /// a class, with its role: its header is the import statement. One read only where
    /// its block runs, or beside another binding of the name that the level may hold,
    /// is never entered: where it, or a class of the name the level may hold, would
    /// give a test under the name, it is not entered and that statement may make one,
    /// with that reason; else it is nothing. Where what is sought on the level
    /// (`sought`) counts the binding as a statement that may make a test already (a
    /// name that starts with `test` or `Test`, [`binding_may_make`]), it adds no
    /// statement of an import here: it is that statement, which, for a `Test` name on
    /// the module level, goes or stays by the same reading ([`Index::import_goes`]), and
    /// on another level stays; a class is no such statement, and its header is added.
    /// None where no import is read as a class, or where every import of the name is
    /// overwritten.
    fn import_makers(
        &self,
        level: usize,
        local: &str,
        sought: Sought,
        lineages: &Lineages,
    ) -> Option<(ClassRole, ClassMakers)> {
        let mut makers = ClassMakers::default();
        let counted =
            binding_may_make(local).is_some_and(|kind| sought == Sought::Any || sought == kind);
        let (through, statement) = match self.import_class(level, local, lineages)? {
            ImportClass::Direct {
                through, statement, ..
            } => (through, statement),
            ImportClass::Bound { gives: Some(one) } => {
                if one.what.class().is_some() {
                    makers.header.add_bound_class(one.at.clone());
                } else if !counted {
                    makers.header.add_bound(one.at.clone());
                }
                return Some((ClassRole::Untold, makers));
            }
            ImportClass::Bound { gives: None } => {
                return Some((ClassRole::NotTest(NotTestWhy::Name), makers));
            }
            ImportClass::Overwritten => return None,
        };
        if !counted {
            match through.header {
                Header::None => {}
                Header::Kept => makers.header.add(statement.clone()),
                Header::Bases(verdict) => {
                    makers.header.add_base(statement.clone(), verdict.clone())
                }
            }
            match through.run_test {
                // An import has no level of its own that binds it.
                Some(RunTestFrom::Own(_)) | None => {}
                Some(RunTestFrom::Bases(verdict)) => {
                    makers.run_test.add_base(statement.clone(), verdict.clone());
                }
            }
        }
        makers.taken = through.taken.cloned();
        Some((through.entered.role(), makers))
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
                let refs = self.refs(here, class);
                let without = self.without(class, *body, &self.own_of(&refs, *body));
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

    /// What the class `class`, whose body is the level `body` and whose header and level
    /// say `own`, is without its bases read: the row of the table of the module page of
    /// `py_test`.
    fn without(&self, class: &Class, body: usize, own: &Own) -> Without {
        let level = &self.levels[body];
        Without::of(
            &class.name,
            level.switch == Switch::Off,
            level.constructors > 0,
            own,
        )
    }

    /// What the bases of the class at `at`, whose body is the level `body`, make of it:
    /// what it is without them ([`Index::without`]), read by [`through`] with what they
    /// came to.
    fn through_of<'l>(
        &self,
        at: ClassAt,
        class: &Class,
        body: usize,
        lineages: &'l Lineages,
    ) -> Through<'l> {
        let own = self.own_of(&self.refs(at, class), body);
        through(lineages.of(at), self.without(class, body, &own), &own)
    }

    /// How the class at `at`, whose body is the level `body`, is read, given what its
    /// bases came to (the table of the module page of `py_test`): what [`through`] tells
    /// of it, which takes it out when `__test__` comes to `False` through them, leaves it
    /// untold when that cannot be told, and otherwise only promotes, or, for a class of
    /// row C, enters it for its own functions when they reach a test case.
    fn role(&self, at: ClassAt, class: &Class, body: usize, lineages: &Lineages) -> ClassRole {
        self.through_of(at, class, body, lineages).entered.role()
    }

    /// What the header of a class whose bases refer to `refs`, and its level `body`, say
    /// that [`through`] needs.
    fn own_of(&self, refs: &[BaseRef], body: usize) -> Own {
        let level = &self.levels[body];
        Own {
            trusted: refs.iter().any(|r| matches!(r, BaseRef::Trusted(_))),
            untrusted: refs.iter().any(BaseRef::is_untrusted),
            test_names: level.test_defs > 0,
            run_test: self
                .bindings(body, RUN_TEST)
                .first()
                .map(|first| first.at.clone()),
        }
    }

    /// What the class at `at`, whose body is the level `body`, may make, given what its
    /// bases came to: by its header, a decorator, a `metaclass=`, and what [`through`]
    /// keeps of it (a base that is not trusted, unless its bases add nothing or take it
    /// out, with what they came to when they may add or whether it is collected cannot
    /// be told); and, apart, the [`RUN_TEST`] unittest runs in it.
    fn class_makers(
        &self,
        at: ClassAt,
        class: &Class,
        body: usize,
        lineages: &Lineages,
    ) -> ClassMakers {
        let mut makers = ClassMakers::default();
        if let Some(decorated) = &class.decorated {
            makers.header.add(decorated.clone());
        }
        let through = self.through_of(at, class, body, lineages);
        // A `metaclass=` keeps the header whatever the bases came to.
        if class.metaclass == Metaclass::Named {
            makers.header.add(class.header.clone());
        } else {
            match through.header {
                Header::None => {}
                Header::Kept => makers.header.add(class.header.clone()),
                Header::Bases(verdict) => {
                    makers
                        .header
                        .add_base(class.header.clone(), verdict.clone());
                }
            }
        }
        match through.run_test {
            Some(RunTestFrom::Own(binding)) => makers.run_test.add(binding),
            Some(RunTestFrom::Bases(verdict)) => {
                makers
                    .run_test
                    .add_base(class.header.clone(), verdict.clone());
            }
            None => {}
        }
        makers.taken = through.taken.cloned();
        makers
    }

    /// What the test `wanted` comes to, given what the bases of the classes came to:
    /// found, absent, or not told because something on the way may make it. Each case
    /// is looked at only on the levels on the way.
    ///
    /// A function not found on the level of the class it is sought in is taken from the
    /// bases of that class when they add it by name ([`Through`]), that level defines
    /// nothing of the name ([`Index::defines`]: nothing binds it, nothing may make a
    /// function there), and the class is the one class of its name on the way (no twin);
    /// where it is taken but one of those fails, it cannot be told, by the header of the
    /// class. A `def` of the name on a level sought, a twin's among them, is found first.
    ///
    /// A name a level looked in for a class binds by one `from module import name [as
    /// local]` that it holds when its code ends (the module level, or the body of a class
    /// entered for its classes) is sought as a class with no level of its own
    /// ([`Index::import_class`]): a function it takes is found taken from it, with the
    /// class whose body that level is, and its header is the import statement; a class
    /// of the name before it on that level is not entered. One bound only in a block of
    /// its level, by more than one import, by an import and otherwise, or by an import
    /// and a class or a module either of which the level may hold, is never entered, nor
    /// is a class of its name there: a name through it cannot be told where one of its
    /// imports, or a class of it the level may hold, would give a test under it, and is
    /// absent otherwise. An import overwritten by a later class or import of a module is
    /// nothing, and the classes of its name are read as any. Where an import takes the
    /// function and a class of the same segment is still on the way (a twin of the class
    /// around nests a class of the name), or more than one import of the segment takes it
    /// (each twin imports it), it is not taken: each such import statement may make it,
    /// and a `def` of the name found on the way is found first.
    pub(super) fn find(&self, wanted: &Wanted, lineages: &Lineages) -> Found {
        // Each level looked in, with the class whose body it is (none for the module).
        let mut levels: Vec<(usize, Option<ClassAt>)> = vec![(0, None)];
        let mut makers = Makers::default();
        let last = wanted.classes.len().checked_sub(1);
        let run_test = wanted.function.as_str() == RUN_TEST;
        // The classes the function is sought in that take it from their bases.
        let mut taken: Vec<(ClassAt, Maker)> = Vec::new();
        // Each import read as a class that takes it, when the function is sought in one,
        // with its statement.
        let mut imported: Vec<(TakenFrom, Maker)> = Vec::new();
        for (nth, class) in wanted.classes.iter().enumerate() {
            let mut next = Vec::new();
            for &(at, within) in &levels {
                self.collect(at, Sought::Class, lineages, &mut makers);
                if self.levels[at].switch == Switch::Off {
                    continue;
                }
                for (slot, entry) in self.levels[at].named_at(class.as_str()) {
                    if let Entry::Class {
                        class: found,
                        level,
                    } = entry
                    {
                        let here = ClassAt { on: at, slot };
                        // A class beside an import its level holds or may hold under the
                        // name: the import below says what the name is.
                        if !self.class_read(here) {
                            continue;
                        }
                        let role = self.role(here, found, *level, lineages);
                        match role {
                            // Entered for its own functions only, and a class is sought
                            // in it: none is there, and nothing of it may make one.
                            ClassRole::Test(_) | ClassRole::MayBe(_)
                                if Some(nth) != last && !role.enters_classes() => {}
                            ClassRole::Test(_) | ClassRole::MayBe(_) => {
                                let made = self.class_makers(here, found, *level, lineages);
                                makers.absorb(&made.header);
                                // What unittest runs in the class the function is sought in.
                                if run_test && Some(nth) == last {
                                    makers.absorb(&made.run_test);
                                }
                                if Some(nth) == last
                                    && made.taken.is_some_and(|names| {
                                        names.contains(&wanted.function.to_string())
                                    })
                                {
                                    taken.push((here, found.header.clone()));
                                }
                                next.push((*level, Some(here)));
                            }
                            // Not entered: what may make the test is its header.
                            ClassRole::Untold => {
                                let made = self.class_makers(here, found, *level, lineages);
                                makers.absorb(&made.header);
                            }
                            ClassRole::NotTest(_) => {}
                        }
                    }
                }
                // An import of the level read as a class: it has no level, so nothing is
                // sought in it but the functions it takes; a class of its name beside it
                // was not entered above (`class_read`). Every level looked in for a class
                // is entered for its classes.
                if let Some((role, made)) =
                    self.import_makers(at, class.as_str(), Sought::Class, lineages)
                {
                    match role {
                        ClassRole::Test(_) | ClassRole::MayBe(_) => {
                            makers.absorb(&made.header);
                            if Some(nth) == last {
                                if run_test {
                                    makers.absorb(&made.run_test);
                                }
                                if made.taken.is_some_and(|names| {
                                    names.contains(&wanted.function.to_string())
                                }) {
                                    // Taken only from an import read as the class
                                    // it binds.
                                    if let Some(ImportClass::Direct {
                                        module,
                                        name,
                                        statement,
                                        ..
                                    }) = self.import_class(at, class.as_str(), lineages)
                                    {
                                        imported.push((
                                            TakenFrom::Import {
                                                within,
                                                module: module.clone(),
                                                name: name.to_owned(),
                                            },
                                            statement.clone(),
                                        ));
                                    }
                                }
                            }
                        }
                        ClassRole::Untold => makers.absorb(&made.header),
                        ClassRole::NotTest(_) => {}
                    }
                }
            }
            levels = next;
            // Taken from an import only where it is the one thing of the segment on the
            // way: beside a class of the name, or another import that takes it (twins of
            // the class around), which test it is cannot be told.
            if levels.is_empty()
                && let [(from, _)] = imported.as_slice()
            {
                return Found::Taken(Taken {
                    from: from.clone(),
                    function: wanted.function.to_string(),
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
        for &(at, _) in &levels {
            self.collect(at, Sought::Function, lineages, &mut makers);
            if self.levels[at].switch == Switch::Off {
                continue;
            }
            for entry in self.levels[at].named(wanted.function.as_str()) {
                if let Entry::Test(span) = entry {
                    spans.push(*span);
                }
            }
        }
        spans.sort_by_key(|s| s.start);
        if !spans.is_empty() {
            return Found::Text(spans);
        }
        // Taken where the one level it is sought on defines nothing of the name, by the
        // one reading of that ([`Index::defines`]).
        let defines_nothing = |(at, _): &(usize, Option<ClassAt>)| {
            self.defines(*at, wanted.function.as_str()) == Defines::Nothing
        };
        match taken.as_slice() {
            // An import of a twin of the class around that takes it too leaves it untold
            // (its statement is among the makers already).
            [(class, _)]
                if levels.len() == 1
                    && imported.is_empty()
                    && levels.iter().all(defines_nothing) =>
            {
                return Found::Taken(Taken {
                    from: TakenFrom::Class(*class),
                    function: wanted.function.to_string(),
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

    /// What may make what is sought on the level `at`, given what the bases of the file
    /// came to: each statement of it that may, in the order of the file, but an import
    /// of a name that starts with `Test` that goes ([`Index::import_goes`]).
    fn collect(&self, at: usize, sought: Sought, lineages: &Lineages, into: &mut Makers) {
        for makers in self.levels[at].sought(sought) {
            for made in &makers.first {
                match made {
                    LevelMaker::Statement(maker) => into.add_ref(maker),
                    LevelMaker::Import { local, maker } => {
                        if !self.import_goes(local, lineages) {
                            into.add_ref(maker);
                        }
                    }
                }
            }
            // [`SHOWN`] statements came before these, so none of them is shown.
            let stay = makers
                .more_imports
                .iter()
                .filter(|local| !self.import_goes(local, lineages))
                .count();
            into.count(makers.more.saturating_add(stay));
        }
    }

    /// Whether the import that binds `local`, a name that starts with `Test`, on the
    /// module level is no statement that may make a test: read as the class pytest
    /// collects under the name ([`Index::import_class`]), that class keeps no header
    /// and runs no [`RUN_TEST`]: it adds nothing, it takes test functions by name (they
    /// are its names, [`Index::find`] and [`Index::tests`]), or its `__test__` certainly
    /// comes to `False`. One in a block of the module level, or beside another binding
    /// of the name that the module may hold, goes only where no class of its bindings,
    /// nor a class of the name the module may hold, would give a test under the name.
    /// One overwritten by a later class, import of a module or other binding of the
    /// module level itself goes: pytest never sees it. A switch that cannot be told,
    /// bases that may add, and any other binding keep it. The module level alone: the
    /// scan keeps such an import a [`LevelMaker::Import`] there only, and on another
    /// level a statement that may make a test, which stays whatever it binds.
    fn import_goes(&self, local: &str, lineages: &Lineages) -> bool {
        match self.import_class(0, local, lineages) {
            Some(ImportClass::Direct { through, .. }) => {
                through.header == Header::None && through.run_test.is_none()
            }
            Some(ImportClass::Bound { gives }) => gives.is_none(),
            Some(ImportClass::Overwritten) => true,
            None => false,
        }
    }

    /// What the lookup of the function `function` in the class whose segments are
    /// `classes` comes to ([`Index::find`]): the one rule, so that a listing lists a taken
    /// name exactly where the lookup of it in the index finds it taken, and is a part
    /// where it cannot tell. Whether the text of a name taken can be told (the order of
    /// the classes of its class, the files they are in) is the holding walk's, which a
    /// listing does not run, as for a test of a class's own level. None for a segment that is no identifier: no name can be asked of it, and the
    /// listing lists it as any name it cannot write.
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

    /// Every test of every level that is read, and everything that may make more,
    /// given what the bases of the classes came to. A class entered for its own
    /// functions only ([`ClassRole::enters_classes`]) lists them, and only what may make
    /// a function on its level counts. A class lists the test functions it takes from its
    /// bases where their lookup finds them taken ([`Index::find`]); where it cannot tell,
    /// the file is a part. So does an import read as a class ([`Index::import_class`])
    /// on a level entered for its classes, the module level or the body of a class,
    /// under the name it binds, in place of a class of that name the level holds or may
    /// hold beside it.
    pub(super) fn tests(&self, lineages: &Lineages) -> Listed {
        let mut names = Vec::new();
        let mut makers = Makers::default();
        // What leaves a name taken from the bases untold, counted only where nothing
        // else makes the file a part (it is often a statement counted there already).
        let mut untaken = Makers::default();
        // A level, the segments of its classes, and whether its classes are entered.
        let mut stack: Vec<(usize, Vec<String>, bool)> = vec![(0, Vec::new(), true)];
        while let Some((at, path, classes)) = stack.pop() {
            let sought = if classes {
                Sought::Any
            } else {
                Sought::Function
            };
            self.collect(at, sought, lineages, &mut makers);
            let level = &self.levels[at];
            if level.switch == Switch::Off {
                continue;
            }
            for (place, slot) in level.slots.iter().enumerate() {
                match &slot.entry {
                    Entry::Test(_) => {
                        let mut name = path.clone();
                        name.push(slot.name.clone());
                        names.push(name);
                    }
                    Entry::NotTest => {}
                    Entry::Class { .. } if !classes => {}
                    Entry::Class { class, level } => {
                        let here = ClassAt {
                            on: at,
                            slot: place,
                        };
                        // Beside an import its level holds or may hold under the name:
                        // the import says what it lists (`list_imports`).
                        if !self.class_read(here) {
                            continue;
                        }
                        let role = self.role(here, class, *level, lineages);
                        match role {
                            ClassRole::Test(_) | ClassRole::MayBe(_) => {
                                let made = self.class_makers(here, class, *level, lineages);
                                makers.absorb(&made.header);
                                makers.absorb(&made.run_test);
                                let mut inner = path.clone();
                                inner.push(slot.name.clone());
                                // What it takes from its bases, where the lookup of the
                                // name takes it; where it cannot tell which (a twin, what
                                // its level holds), the file is a part.
                                for function in made.taken.iter().flat_map(NonEmptySet::iter) {
                                    match self.taken_as(&inner, function, lineages) {
                                        Some(Found::Taken(_)) | None => {
                                            let mut name = inner.clone();
                                            name.push(function.clone());
                                            names.push(name);
                                        }
                                        Some(Found::CannotTell(made)) => untaken.absorb(&made),
                                        Some(Found::Text(_) | Found::Absent) => {}
                                    }
                                }
                                stack.push((*level, inner, role.enters_classes()));
                            }
                            // Not entered: none of its names is listed, and its header
                            // makes the file a part.
                            ClassRole::Untold => {
                                let made = self.class_makers(here, class, *level, lineages);
                                makers.absorb(&made.header);
                            }
                            ClassRole::NotTest(_) => {}
                        }
                    }
                }
            }
            if classes {
                self.list_imports(at, &path, lineages, &mut names, &mut makers, &mut untaken);
            }
        }
        if makers.is_empty() {
            makers.absorb(&untaken);
        }
        Listed { names, makers }
    }

    /// What the imports of the level `level` read as classes ([`Index::import_class`])
    /// list, each name once in the order of the file, under the segments `path` of the
    /// classes around (none for the module level): the test functions one entered
    /// takes, where their lookup finds them taken, else what leaves them untold; and
    /// what may make more, its header and the [`RUN_TEST`] it runs. Called for each
    /// level entered for its classes.
    fn list_imports(
        &self,
        level: usize,
        path: &[String],
        lineages: &Lineages,
        names: &mut Vec<Vec<String>>,
        makers: &mut Makers,
        untaken: &mut Makers,
    ) {
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for (local, ..) in self.imported(level) {
            if !seen.insert(local.as_str()) {
                continue;
            }
            let Some((role, made)) = self.import_makers(level, local, Sought::Any, lineages) else {
                continue;
            };
            match role {
                ClassRole::Test(_) | ClassRole::MayBe(_) => {
                    makers.absorb(&made.header);
                    makers.absorb(&made.run_test);
                    let mut inner = path.to_vec();
                    inner.push(local.clone());
                    for function in made.taken.iter().flat_map(NonEmptySet::iter) {
                        match self.taken_as(&inner, function, lineages) {
                            Some(Found::Taken(_)) | None => {
                                let mut name = inner.clone();
                                name.push(function.clone());
                                names.push(name);
                            }
                            Some(Found::CannotTell(made)) => untaken.absorb(&made),
                            Some(Found::Text(_) | Found::Absent) => {}
                        }
                    }
                }
                ClassRole::Untold => makers.absorb(&made.header),
                ClassRole::NotTest(_) => {}
            }
        }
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

/// The scan of one file: its tokens, and the index it builds.
struct Scan<'a, 'b> {
    t: &'a Tokens<'b>,
    index: Index,
    /// Whether the statement read is a statement of its level itself ([`Block::direct`]).
    direct: bool,
}

impl<'a, 'b> Scan<'a, 'b> {
    fn new(t: &'a Tokens<'b>) -> Self {
        Self {
            t,
            index: Index {
                levels: vec![Level::new(None)],
                unittest: BTreeSet::new(),
                from_unittest: BTreeMap::new(),
                imports: Vec::new(),
                calls: Vec::new(),
                plugins: Vec::new(),
                sets: false,
            },
            direct: true,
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
                                entry: Entry::Test(span),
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
        self.index.calls = self.calls();
        self.index.sets = self.index.levels.iter().any(|level| level.sets);
        self.index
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
        if self.t.is_op(s, "@") {
            let fixture = self.decorator_is_fixture(s + 1, e);
            let mark = match fixture {
                Fixture::Yes => Some(self.fixture_mark(s + 1, e)),
                Fixture::No => None,
            };
            let pytest_mark = self.decorator_is_pytest_mark(s + 1, e);
            match decorators {
                Some(d) => {
                    if fixture == Fixture::Yes {
                        d.fixture = Fixture::Yes;
                    }
                    if d.mark.is_none() {
                        d.mark = mark;
                    }
                    d.marks_only &= pytest_mark;
                }
                None => {
                    *decorators = Some(Decorators {
                        first: s,
                        fixture,
                        mark,
                        marks_only: pytest_mark,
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
            self.index.levels[level].bound.record(
                &name,
                Bound {
                    what: BoundAs::other(),
                    at: statement,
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
        let mark = decorated.and_then(|d| d.mark);
        let body = &mut self.index.levels[level];
        if name == "__init__" || name == "__new__" {
            body.constructors += 1;
        }
        let mut block = Block::on_none();
        let mut test = false;
        if name.starts_with(TEST_PREFIX) {
            body.test_defs += 1;
            if fixture {
                body.push(&name, Entry::NotTest);
            } else {
                body.push(&name, Entry::Test(Span { start, end }));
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
        self.index.levels.push(Level::new(Some(name.clone())));
        let slot = self.index.levels[parent].slots.len();
        if !name.is_empty() {
            self.index.levels[parent].bound.record(
                &name,
                Bound {
                    what: BoundAs::of_class(slot),
                    at: header.clone(),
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

    fn base(&self, a: usize, b: usize) -> Base {
        let mut written = String::new();
        let mut expect_name = true;
        for i in a..b {
            if expect_name && self.t.kind(i) == Some(Tk::Name) {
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

    /// A name bound by the statement on `s..e` otherwise than by `class` or an import.
    fn bind(&mut self, level: usize, name_at: usize, s: usize, e: usize) {
        self.bound(level, name_at, BoundAs::other(), s, e);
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
            // once its base is read (`Index::import_class`).
            if what.imported().is_some() && sought == Sought::Class && level == 0 {
                makers.add_import(name.to_owned(), maker);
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
        let direct = self.direct;
        self.index.levels[level]
            .bound
            .record(&name, Bound { what, at, direct });
        self.bound_test(level, &name);
    }

    /// `__test__` bound on `level` otherwise than by `__test__ = <literal>`: by a `def`,
    /// a `class`, an import, a target, a walrus. What it gives is not read.
    fn bound_test(&mut self, level: usize, name: &str) {
        if name == TEST_SWITCH {
            let direct = self.direct;
            self.index.levels[level].bind_test(Outcomes::OPAQUE, direct);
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
                self.record(level, a, BoundAs::other(), s, e);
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
                        self.bind(level, x, s, e);
                    }
                } else {
                    self.judge(level, &chain);
                }
            }
        }
    }

    /// `__test__ = value`: `False` makes nothing of the level a test, `True` changes
    /// nothing, any other value may make tests or unmake them. Each is also a binding of
    /// the level's own `__test__` ([`Index::own_switch`]): the two readings of one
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
                here.bind_test(Outcomes::F, direct);
            }
            Some("True") => self.index.levels[level].bind_test(Outcomes::T, direct),
            _ => {
                let maker = self.maker(s, e);
                let here = &mut self.index.levels[level];
                here.bind_test(Outcomes::OPAQUE, direct);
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
