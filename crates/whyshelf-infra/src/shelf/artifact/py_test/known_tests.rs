//! What a base comes to, in the few words the tests of the index and of the lineage say it
//! in: whether it reaches a test case, what it adds, and what its `__test__` comes to. It
//! holds no test, and is for the tests alone: the code under test reads `ClassFacts`.

use std::collections::{BTreeMap, BTreeSet};

use whyshelf_core::domain::nonempty::NonEmptySet;

use super::class::{self, Base, ClassFacts, Facts, Lookup, Member, TestValue, To, Unread};
use super::collect;
use super::index::{ClassAt, Index, Without};
use super::lineage::{BaseUntold, Lineages};
use super::module::ModuleKind;

/// What the classes a class is built on add to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Inherits {
    Nothing,
    /// No `test*` name, and one of them binds `runTest`.
    RunTest,
    /// These test functions by name, and nothing else.
    Tests(NonEmptySet<String>),
    /// What is not told by name.
    MayAdd,
}

/// What the lookup of `__test__` finds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Switched {
    /// No literal `False`.
    AsToday,
    /// A literal `False`, certainly.
    Off,
    Untold(SwitchUntold),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SwitchUntold {
    /// A literal `False`, and something may set it otherwise.
    MaySet,
    /// A literal `False`, and a `True` or no binding.
    Mixed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum BaseVerdict {
    TestCase {
        inherits: Inherits,
        switch: Switched,
    },
    Plain {
        inherits: Inherits,
        switch: Switched,
    },
    Outside {
        inherits: Inherits,
        switch: Switched,
    },
    Unread {
        why: BaseUntold,
        project: bool,
        case: bool,
    },
}

/// A lookup that certainly finds `value`, bound by the class itself.
fn certainly<V: Ord>(value: V) -> Lookup<V> {
    Lookup {
        values: BTreeSet::from([value]),
        none: false,
        binds: true,
    }
}

impl BaseVerdict {
    /// The facts of a base that comes to it.
    pub(super) fn facts(&self) -> ClassFacts {
        let (start, inherits, switch) = match self {
            Self::Unread { why, project, case } => {
                return ClassFacts::Unread(Unread {
                    project: *project,
                    case: *case,
                    ..Unread::of(why.clone())
                });
            }
            Self::TestCase { inherits, switch } => (Facts::trusted(), inherits, switch),
            Self::Plain { inherits, switch } => (Facts::object(), inherits, switch),
            Self::Outside { inherits, switch } => (Facts::outside(), inherits, switch),
        };
        let mut tests = BTreeMap::new();
        if let Inherits::Tests(names) = inherits {
            for name in names.iter() {
                tests.insert(name.clone(), certainly(Member::Test));
            }
        }
        ClassFacts::Read(Facts {
            switch: match switch {
                Switched::AsToday => Lookup::nothing(),
                Switched::Off => certainly(TestValue::False),
                Switched::Untold(SwitchUntold::MaySet) => Lookup {
                    values: BTreeSet::from([TestValue::False, TestValue::MaySet]),
                    none: false,
                    binds: false,
                },
                Switched::Untold(SwitchUntold::Mixed) => Lookup {
                    values: BTreeSet::from([TestValue::False]),
                    none: true,
                    binds: false,
                },
            },
            run_test: match inherits {
                Inherits::RunTest => certainly(()),
                Inherits::Nothing | Inherits::Tests(_) | Inherits::MayAdd => Lookup::nothing(),
            },
            adds: start.adds || *inherits == Inherits::MayAdd,
            own_tests: tests.keys().cloned().collect(),
            tests,
            ..start
        })
    }

    /// What the bases of the class of which `facts` are known came to, with its own
    /// `__test__` over theirs.
    pub(super) fn of(facts: &ClassFacts) -> Self {
        let facts = match facts {
            ClassFacts::Unread(unread) => {
                return Self::Unread {
                    why: unread.why.clone(),
                    project: unread.project,
                    case: unread.case,
                };
            }
            ClassFacts::Read(facts) => facts,
        };
        let inherits = if facts.adds {
            Inherits::MayAdd
        } else if let Ok(names) = NonEmptySet::from_set(facts.inherited.clone()) {
            Inherits::Tests(names)
        } else if facts.run_test.may_be_found() {
            Inherits::RunTest
        } else {
            Inherits::Nothing
        };
        let may = |value| facts.switch.may_find(&value);
        let switch = if !may(TestValue::False) {
            Switched::AsToday
        } else if facts.switch.only(&TestValue::False) {
            Switched::Off
        } else if may(TestValue::MaySet) || may(TestValue::Unread) {
            Switched::Untold(SwitchUntold::MaySet)
        } else {
            Switched::Untold(SwitchUntold::Mixed)
        };
        match facts.others {
            To::TestCase => Self::TestCase { inherits, switch },
            To::Plain => Self::Plain { inherits, switch },
            To::Outside => Self::Outside { inherits, switch },
        }
    }

    /// What the class of which `facts` are known comes to as a base: what a class built on it
    /// alone, with nothing of its own, takes from it, its own test functions among them.
    pub(super) fn of_base(facts: &ClassFacts) -> Self {
        Self::of(&collect::import_facts(Without::Unnamed, facts))
    }

    /// The class at `at` of the test file indexed as `index`, its one base come to this.
    pub(super) fn under(&self, index: &Index, at: ClassAt) -> Lineages {
        let own = index
            .own_facts(at, ModuleKind::Module, None)
            .expect("a class is there");
        let base = self.facts();
        Lineages::of_one_class(
            at,
            class::facts(
                &own,
                &[Base {
                    facts: &base,
                    apart: false,
                }],
            ),
        )
    }
}
