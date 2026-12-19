//! Which of pytest's collectors takes a class, and what it collects in it: the one table
//! of each, over what is known of the class ([`ClassFacts`]). Pure: it reads no file, and
//! an answer the lineage has not is asked of [`Answers`].
//!
//! ```text
//!   what it is without its bases (Without) ─┐
//!   what is known of it (ClassFacts) ───────┴► collector ─► none | case | plain | may be | untold
//!   the collector, the facts ─► items ─► the tests taken, what may make more, runTest
//!   a class switched off, the files around its own (Around) ─► within ─► none | untold
//! ```
//!
//! Two answers depend on code that is not read here. A class none takes by its name that
//! reaches a class of a library may take a test of it: told where a name is asked alone
//! ([`Items::library`]). A class switched off may be switched on by a file loaded beside
//! its own: told in one place ([`within`]), after the table.
//!
//! pytest's collector of a unittest case takes any subclass of `unittest.TestCase`,
//! makes an instance of it with the name of a method, and collects the names unittest's
//! loader gives: every attribute that starts with `test` and is callable, or `runTest`
//! where there is none; never a class nested in it. Its plain collector takes a class
//! whose name starts with `Test`, or whose `__test__` is `True`, unless it has a
//! constructor, and collects the functions and the classes the dicts of the class and of
//! its bases hold.

use std::collections::BTreeSet;

use super::around::{Around, AroundWhy};
use super::class::{
    self, Base, ClassFacts, Ctor, Facts, Member, NestedAt, OwnFacts, TestValue, To,
};
use super::index::Without;
use super::lineage::BaseUntold;
use super::{RUN_TEST, TEST_PREFIX};

/// Which collector of pytest takes a class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Collector {
    /// None, and why.
    None(NotTestWhy),
    /// The collector of a unittest case: the functions of its level and those it takes
    /// from its bases, never a class nested in it.
    Case,
    /// The plain collector, which enters the classes nested in it.
    Plain,
    /// Its name does not say, its bases are not trusted, and it has `test*` methods: it is
    /// read as the plain collector reads a class, and its header may make a test.
    MayBe,
    /// Whether one takes it cannot be told, and why: it is not entered, and its header may
    /// make a test.
    Untold(Why),
}

impl Collector {
    /// Whether a class read so is entered for the functions of its level.
    pub(super) fn enters(&self) -> bool {
        match self {
            Self::Case | Self::Plain | Self::MayBe => true,
            Self::None(_) | Self::Untold(_) => false,
        }
    }

    /// Whether a class read so is entered for the classes of its level too: the one
    /// owner of that rule.
    pub(super) fn enters_classes(&self) -> bool {
        match self {
            Self::Plain | Self::MayBe => true,
            Self::Case | Self::None(_) | Self::Untold(_) => false,
        }
    }
}

/// Why no collector takes a class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NotTestWhy {
    /// `__test__ = False` is in its body.
    SwitchedOff,
    /// `__test__` is known to come to `False`.
    SwitchedOffByBases,
    /// It has a constructor, its own or one of a base, and is no unittest test case: the
    /// plain collector skips it.
    Constructor,
    /// It is a unittest test case whose constructor does not take the name of a method:
    /// pytest fails to make an instance of it, and collects nothing.
    ConstructorRefuses,
    /// Nothing makes a collector take it.
    Name,
}

/// Why the header of a class may make a test, or why whether it is collected cannot be
/// told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Why {
    /// Its bases are not read yet, and one is not trusted.
    NotRead,
    /// A base of it was not read to its end.
    Unread(BaseUntold),
    /// A literal `False` of `__test__` is on the way, and something may set it otherwise.
    MaySet,
    /// A literal `False` and a `True`, or no binding, in an order not read.
    Mixed,
    /// `__test__` may be true, on a class nothing else makes a test class.
    MayCollect,
    /// Its constructor may not take the name of a method.
    MayRefuse,
    /// It may have a constructor.
    MayConstruct,
    /// A base is of a module that is no file of the project.
    Outside,
    /// A base may add a test.
    MayAdd,
    /// The body of a base imports a class that gives a test, or may.
    Imports,
    /// What a decorator leaves of a test of a base cannot be told.
    Decorated,
    /// A base binds `runTest`, and the class is a unittest test case through its bases.
    RunTest,
    /// The same, for a class that is one by a trusted base of its own alone.
    PlainRunTest,
    /// Its bases reach no test case.
    NoCase,
    /// A class of a library, which is not read, may define the test asked.
    Library,
    /// A file loaded beside the test file may set `__test__`, or that is not told.
    Around(AroundWhy),
}

impl Why {
    /// Its words, after "as".
    pub(super) fn said(&self) -> String {
        match self {
            Self::NotRead => "its bases are not read".to_owned(),
            Self::Unread(why) => why.to_string(),
            Self::MaySet => "a class it is built on holds `__test__ = False`, and something on the way may set it otherwise (a value or a binding not read, a decorator, a hook, a metaclass, a call or a store in its file, or a base outside the project)".to_owned(),
            Self::Mixed => "a class it is built on holds `__test__ = False`, and another may give `True` or no binding, in an order of the bases not read here".to_owned(),
            Self::MayCollect => "its `__test__` may be true, by which pytest collects a class whatever its name".to_owned(),
            Self::MayRefuse => "its constructor, or one of its bases, may not take the name of a method, with which pytest makes an instance of a unittest test case".to_owned(),
            Self::MayConstruct => "it may have a constructor, its own or one of its bases, and pytest skips such a class".to_owned(),
            Self::Outside => BaseUntold::NotInProject.to_string(),
            Self::MayAdd => "a base it is built on may add a test".to_owned(),
            Self::Imports => "the body of a base it is built on imports a class that may give a test".to_owned(),
            Self::Decorated => "a test of a base it is built on is decorated by what is not read to leave it a test".to_owned(),
            Self::RunTest => format!(
                "a base it is built on binds `{RUN_TEST}`, which unittest runs in a test case in which it finds no `{TEST_PREFIX}*` name"
            ),
            Self::PlainRunTest => format!(
                "its bases reach no test case of `unittest`, and one of them binds `{RUN_TEST}`, which unittest runs in a test case in which it finds no `{TEST_PREFIX}*` name"
            ),
            Self::NoCase => "its bases reach no test case of `unittest`".to_owned(),
            Self::Library => "it is, or is built on, a class of a module that is no file of the project, which is not read and may define the test".to_owned(),
            Self::Around(why) => format!("its `__test__` reads as `False`, and {why}"),
        }
    }
}

/// Which collector takes a class that is `row` without its bases, and of which `facts`
/// are known: the first line that holds, from the top.
pub(super) fn collector(row: Without, facts: &ClassFacts) -> Collector {
    if row == Without::Off {
        return Collector::None(NotTestWhy::SwitchedOff);
    }
    let facts = match facts {
        ClassFacts::Unread(unread) => {
            let other_name = matches!(row, Without::Unnamed | Without::NoName);
            let may = unread.project || unread.case || unread.made || unread.collects;
            return if other_name && !may {
                Collector::None(NotTestWhy::Name)
            } else {
                Collector::Untold(Why::Unread(unread.why.clone()))
            };
        }
        ClassFacts::Read(facts) => facts,
    };
    let switch = &facts.switch;
    if switch.only(&TestValue::False) {
        return Collector::None(NotTestWhy::SwitchedOffByBases);
    }
    let may_be_off = switch.may_find(&TestValue::False);
    let untold_switch = || {
        let set = switch.may_find(&TestValue::MaySet) || switch.may_find(&TestValue::Unread);
        Collector::Untold(if set { Why::MaySet } else { Why::Mixed })
    };
    if facts.reaches == To::TestCase {
        if may_be_off {
            return untold_switch();
        }
        let ctors = [&facts.init, &facts.new];
        if ctors.iter().any(|ctor| ctor.only(&Ctor::RefusesName)) {
            return Collector::None(NotTestWhy::ConstructorRefuses);
        }
        if ctors
            .iter()
            .any(|ctor| ctor.may_find(&Ctor::RefusesName) || ctor.may_find(&Ctor::Unread))
        {
            return Collector::Untold(Why::MayRefuse);
        }
        return Collector::Case;
    }
    let by_name = matches!(row, Without::Named | Without::Constructed);
    if by_name || switch.only(&TestValue::True) {
        if may_be_off {
            return untold_switch();
        }
        if facts.ctor.is_found() {
            return match facts.reaches {
                To::Outside => Collector::Untold(Why::Outside),
                To::Plain | To::TestCase => Collector::None(NotTestWhy::Constructor),
            };
        }
        if facts.ctor.may_be_found() {
            return Collector::Untold(Why::MayConstruct);
        }
        return Collector::Plain;
    }
    if switch.may_find(&TestValue::True) || switch.may_find(&TestValue::Unread) {
        return if facts.reaches == To::Plain && facts.ctor.is_found() {
            Collector::None(NotTestWhy::Constructor)
        } else {
            Collector::Untold(Why::MayCollect)
        };
    }
    if row == Without::MayBe {
        return if may_be_off {
            untold_switch()
        } else {
            Collector::MayBe
        };
    }
    Collector::None(NotTestWhy::Name)
}

/// What was read for a question the facts of a class leave open.
pub(super) trait Answers {
    /// What `member` is: itself, but for a `def` whose decorator is followed
    /// ([`Member::Under`]), which is what its decorators were read to leave of it.
    fn member(&self, member: &Member) -> Member;

    /// What the name an import in the body of a base binds came to, none when it was not
    /// read.
    fn nested(&self, at: &NestedAt) -> Option<&ClassFacts>;

    /// What the files loaded beside the test file come to.
    fn around(&self) -> &Around;
}

/// Where the `runTest` unittest runs in a class comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum RunTest {
    /// Its own level binds it.
    Own,
    /// A class it is built on binds it, and why that counts.
    Bases(Why),
}

/// What a collector collects in a class, but the functions and the classes of its own
/// level.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Items {
    /// Why its header may make a test.
    pub(super) header: Option<Why>,
    /// The `runTest` unittest runs in it, in which no test name is found.
    pub(super) run_test: Option<RunTest>,
    /// The test functions it takes from its bases.
    pub(super) taken: BTreeSet<String>,
    /// The names its bases give of which it cannot be told whether they are tests.
    pub(super) untold: BTreeSet<String>,
    /// A class of a library it is built on may define a test: read only where a name is
    /// asked, never by a listing or by [`Items::gives`].
    pub(super) library: bool,
    /// The class is none by its name, and a literal `False` of `__test__` is on its way:
    /// read by [`within`] alone.
    pub(super) off: bool,
}

impl Items {
    /// What is kept of a class none takes by its name, of which `facts` are known. Where a
    /// literal `False` is on the way, a class of a library counts for nothing.
    fn unnamed(facts: &ClassFacts) -> Self {
        let (outside, off) = match facts {
            ClassFacts::Read(facts) => (
                facts.reaches == To::Outside,
                facts.switch.may_find(&TestValue::False),
            ),
            ClassFacts::Unread(unread) => (unread.library, unread.off),
        };
        Self {
            library: outside && !off,
            off,
            ..Self::default()
        }
    }

    /// Whether the class gives a test, or may, by anything but its own level. What a class
    /// of a library may define is not counted.
    pub(super) fn gives(&self) -> bool {
        self.header.is_some()
            || self.run_test.is_some()
            || !self.taken.is_empty()
            || !self.untold.is_empty()
    }
}

/// How far the imports of the bodies of the bases of a class are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Nested {
    /// Each by what it binds.
    Read,
    /// For a class such an import binds: any import in a base of it may give a test, so
    /// that two bodies that import each other end.
    Counted,
}

/// What the collector `by` collects in a class of which `facts` are known; `runs` when its
/// own level binds `runTest`.
pub(super) fn items(
    by: &Collector,
    facts: &ClassFacts,
    runs: bool,
    answers: &dyn Answers,
) -> Items {
    items_to(by, facts, runs, answers, Nested::Read)
}

fn items_to(
    by: &Collector,
    facts: &ClassFacts,
    runs: bool,
    answers: &dyn Answers,
    nested: Nested,
) -> Items {
    let mut out = Items::default();
    let facts = match (by, facts) {
        (Collector::None(NotTestWhy::Name), facts) => return Items::unnamed(facts),
        (Collector::None(_), _) => return out,
        (Collector::Untold(why), _) => {
            out.header = Some(why.clone());
            return out;
        }
        // Never taken: a class not read to its end is told by no other collector.
        (Collector::Case | Collector::Plain | Collector::MayBe, ClassFacts::Unread(unread)) => {
            out.header = Some(Why::Unread(unread.why.clone()));
            return out;
        }
        (Collector::Case | Collector::Plain | Collector::MayBe, ClassFacts::Read(facts)) => facts,
    };
    let read = |name: &str| -> BTreeSet<Member> {
        facts
            .tests
            .get(name)
            .into_iter()
            .flat_map(|found| &found.values)
            .map(|member| answers.member(member))
            .collect()
    };
    match by {
        Collector::MayBe => out.header = Some(kept(facts)),
        Collector::Plain => {
            if facts.adds || !facts.inherited.is_empty() {
                out.header = Some(kept(facts));
            } else if facts.nested.iter().any(|at| match nested {
                Nested::Counted => true,
                Nested::Read => answers.nested(at).is_none_or(|base| {
                    let (_, items) = import_to(&at.local, Some(base), answers, Nested::Counted);
                    items.gives()
                }),
            }) {
                out.header = Some(Why::Imports);
            }
        }
        Collector::Case if facts.adds => out.header = Some(kept(facts)),
        Collector::Case => {
            let mut named = false;
            for name in facts.tests.keys() {
                let members = read(name);
                named |= !members.is_empty()
                    && members
                        .iter()
                        .all(|one| matches!(one, Member::Test | Member::Class | Member::Fixture));
                if !facts.inherited.contains(name) {
                    continue;
                }
                let own = facts.own_tests.contains(name);
                let plain = members
                    .iter()
                    .all(|one| matches!(one, Member::Test | Member::Fixture));
                if plain
                    && members.contains(&Member::Test)
                    && (!own || members.contains(&Member::Fixture))
                {
                    out.taken.insert(name.clone());
                } else if !own && is_untold(&members) {
                    out.untold.insert(name.clone());
                }
            }
            if !named && facts.run_test.may_be_found() {
                out.run_test = Some(if runs {
                    RunTest::Own
                } else if facts.others == To::TestCase {
                    RunTest::Bases(Why::RunTest)
                } else {
                    RunTest::Bases(Why::PlainRunTest)
                });
            }
        }
        Collector::None(_) | Collector::Untold(_) => {}
    }
    out
}

/// Whether a name bound to one of `members` may be a test, or none: what a decorator
/// leaves is not read, or one binding is a test and another is no callable.
pub(super) fn is_untold(members: &BTreeSet<Member>) -> bool {
    members.contains(&Member::MayNotRun)
        || (members.contains(&Member::Test) && members.contains(&Member::NotCallable))
}

/// Why the bases of a class keep its header a statement that may make a test.
fn kept(facts: &Facts) -> Why {
    if facts.others == To::Outside {
        Why::Outside
    } else if facts.adds || !facts.inherited.is_empty() {
        Why::MayAdd
    } else if facts.run_test.may_be_found() && facts.others == To::Plain {
        Why::PlainRunTest
    } else if facts.run_test.may_be_found() {
        Why::RunTest
    } else {
        Why::NoCase
    }
}

/// How an import that binds `local` to a class of which `base` is known is read (none when
/// it was not read): as the class pytest collects under the name, `class local(base):
/// pass`, with nothing of its own.
pub(super) fn import(
    local: &str,
    base: Option<&ClassFacts>,
    answers: &dyn Answers,
) -> (Collector, Items) {
    within(
        import_to(local, base, answers, Nested::Read),
        answers.around(),
    )
}

/// What a class read as `read` comes to among the files around it: a class switched off
/// cannot be told where one of them may set it; any other is as it is.
pub(super) fn within(read: (Collector, Items), around: &Around) -> (Collector, Items) {
    let Around::May(why) = around else {
        return read;
    };
    let off = match &read.0 {
        Collector::None(NotTestWhy::SwitchedOff | NotTestWhy::SwitchedOffByBases) => true,
        Collector::None(NotTestWhy::Name) => read.1.off,
        Collector::None(NotTestWhy::Constructor | NotTestWhy::ConstructorRefuses)
        | Collector::Case
        | Collector::Plain
        | Collector::MayBe
        | Collector::Untold(_) => false,
    };
    if !off {
        return read;
    }
    let why = Why::Around(why.clone());
    (
        Collector::Untold(why.clone()),
        Items {
            header: Some(why),
            ..Items::default()
        },
    )
}

fn import_to(
    local: &str,
    base: Option<&ClassFacts>,
    answers: &dyn Answers,
    nested: Nested,
) -> (Collector, Items) {
    let row = Without::of_import(local);
    let Some(base) = base else {
        return not_read(row);
    };
    let facts = match import_facts(row, base) {
        // A name bound to what a call made is read as a name not followed: every file of
        // tests that imports an object of the project would else be a part.
        ClassFacts::Unread(mut unread) => {
            unread.made = false;
            ClassFacts::Unread(unread)
        }
        read @ ClassFacts::Read(_) => read,
    };
    let by = collector(row, &facts);
    let items = items_to(&by, &facts, false, answers, nested);
    (by, items)
}

/// What is known of the class an import of a name of the row `row` is read as, built on
/// `base` alone.
pub(super) fn import_facts(row: Without, base: &ClassFacts) -> ClassFacts {
    class::facts(
        &OwnFacts::bare(row),
        &[Base {
            facts: base,
            apart: false,
        }],
    )
}

/// How a class of the row `row`, with a base that is not trusted, is read before its bases
/// are: as it is without them, its header a statement that may make a test.
pub(super) fn not_read(row: Without) -> (Collector, Items) {
    let by = match row {
        Without::Off => Collector::None(NotTestWhy::SwitchedOff),
        Without::Trusted => Collector::Case,
        Without::Named => Collector::Plain,
        Without::MayBe => Collector::MayBe,
        Without::Constructed => Collector::None(NotTestWhy::Constructor),
        Without::Unnamed | Without::NoName => Collector::None(NotTestWhy::Name),
    };
    let items = Items {
        header: by.enters().then_some(Why::NotRead),
        ..Items::default()
    };
    (by, items)
}

#[cfg(test)]
#[path = "collect_tests.rs"]
mod tests;
