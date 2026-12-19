//! What Python's lookup of an attribute finds through a class: the one rule of it, for
//! every attribute pytest and unittest read before they collect a class (`__test__`,
//! `__init__`, `__new__`, `runTest` and the names that start with `test`). Pure: it reads
//! no file. What a class holds itself ([`OwnFacts`]) is told by the index, from its header
//! and its body alone; which classes its bases are is told by the lineage.
//!
//! ```text
//!   the bases, in order ─► past ─► what is found past the class ─┐
//!   what the class binds itself (Own) ───────────────────────────┴► over ─► Lookup
//!   a base not read to its end ─► ClassFacts::Unread: there is no Lookup at all
//! ```
//!
//! The rule is two functions. [`past`]: where the first base certainly binds the name,
//! with nothing that may change it, it decides, as it follows the class in every order
//! Python can make (C3); else any base may give what it gives, and the name may be bound
//! by none only where each base may give none. [`over`]: a certain binding of the class
//! itself decides, one that may be missing adds what is past it, and none leaves what is
//! past it. The order of the classes (C3) is not made here: it is `fixture::mro`'s alone.
//!
//! `__test__` has one rule more, as something other than a binding may set it
//! ([`facts`]): a decorator, a hook of a base, a metaclass, a statement of the file.

use std::collections::{BTreeMap, BTreeSet};

use whyshelf_core::domain::location::RelPath;

use super::index::{BaseRef, ModuleRef, Without};
use super::lineage::BaseUntold;

/// What the lookup of one attribute may find.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Lookup<V> {
    /// Each value it may find.
    pub(super) values: BTreeSet<V>,
    /// Whether it may find none.
    pub(super) none: bool,
    /// Whether the class itself certainly binds it, with nothing that may change it.
    pub(super) binds: bool,
}

impl<V: Ord> Lookup<V> {
    /// It finds nothing.
    pub(super) fn nothing() -> Self {
        Self {
            values: BTreeSet::new(),
            none: true,
            binds: false,
        }
    }

    /// The class itself certainly binds it, to `value`.
    fn bound_to(value: V) -> Self {
        Self {
            values: BTreeSet::from([value]),
            none: false,
            binds: true,
        }
    }

    /// Whether it may find `value`.
    pub(super) fn may_find(&self, value: &V) -> bool {
        self.values.contains(value)
    }

    /// Whether it certainly finds `value`, and nothing else.
    pub(super) fn only(&self, value: &V) -> bool {
        !self.none && self.values.len() == 1 && self.values.contains(value)
    }

    /// Whether it may find something.
    pub(super) fn may_be_found(&self) -> bool {
        !self.values.is_empty()
    }

    /// Whether it certainly finds something.
    pub(super) fn is_found(&self) -> bool {
        self.may_be_found() && !self.none
    }

    /// Whether it finds something, for what either of two names finds together.
    fn presence(&self, other: &Self) -> Lookup<()> {
        let found = self.may_be_found() || other.may_be_found();
        Lookup {
            values: found.then_some(()).into_iter().collect(),
            none: self.none && other.none,
            binds: self.binds || other.binds,
        }
    }
}

/// How the body of a class binds one attribute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Own<V> {
    /// Nothing binds it.
    Unbound,
    /// It is certainly bound, to one of these.
    Certain(BTreeSet<V>),
    /// It may be bound, to one of these.
    Maybe(BTreeSet<V>),
}

impl<V> Own<V> {
    /// The values it may be bound to.
    pub(super) fn values(&self) -> impl Iterator<Item = &V> {
        match self {
            Self::Unbound => None,
            Self::Certain(values) | Self::Maybe(values) => Some(values),
        }
        .into_iter()
        .flatten()
    }

    /// Whether something binds it, for what either of two names gives together.
    fn presence(&self, other: &Self) -> Own<()> {
        match (self, other) {
            (Self::Unbound, Self::Unbound) => Own::Unbound,
            (Self::Certain(_), _) | (_, Self::Certain(_)) => Own::Certain(BTreeSet::from([()])),
            (Self::Maybe(_) | Self::Unbound, Self::Maybe(_) | Self::Unbound) => {
                Own::Maybe(BTreeSet::from([()]))
            }
        }
    }
}

impl<V: Ord> Own<V> {
    /// The same binding, `value` left out: nothing binds it where that is all it gives.
    pub(super) fn without(self, value: &V) -> Self {
        let left = |mut values: BTreeSet<V>| {
            values.remove(value);
            (!values.is_empty()).then_some(values)
        };
        match self {
            Self::Unbound => Self::Unbound,
            Self::Certain(values) => left(values).map_or(Self::Unbound, Self::Certain),
            Self::Maybe(values) => left(values).map_or(Self::Unbound, Self::Maybe),
        }
    }
}

/// What the lookup finds past a class, given what it finds through each of its bases, in
/// their order.
pub(super) fn past<V: Ord + Clone>(bases: &[&Lookup<V>]) -> Lookup<V> {
    if let Some(first) = bases.first()
        && first.binds
    {
        return Lookup {
            binds: false,
            ..(*first).clone()
        };
    }
    Lookup {
        values: bases
            .iter()
            .flat_map(|base| base.values.iter().cloned())
            .collect(),
        none: bases.iter().all(|base| base.none),
        binds: false,
    }
}

/// What the lookup finds through a class that binds the attribute as `own`, past which
/// it finds `past`.
pub(super) fn over<V: Ord + Clone>(own: &Own<V>, past: Lookup<V>) -> Lookup<V> {
    match own {
        Own::Unbound => Lookup {
            binds: false,
            ..past
        },
        Own::Certain(values) => Lookup {
            values: values.clone(),
            none: false,
            binds: true,
        },
        Own::Maybe(values) => Lookup {
            values: past.values.union(values).cloned().collect(),
            none: past.none,
            binds: false,
        },
    }
}

/// A value the lookup of `__test__` may find.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum TestValue {
    /// A literal `False`.
    False,
    /// A literal `True`.
    True,
    /// A binding of `__test__` whose value is not read.
    Unread,
    /// No binding: something else may set it to a value not read.
    MaySet,
}

/// What a constructor does with the name of a method, which pytest's collector of a
/// unittest case makes an instance with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Ctor {
    /// It takes one argument by its place, and needs no other.
    TakesName,
    /// It does not.
    RefusesName,
    /// It is decorated, or bound otherwise than by `def`.
    Unread,
}

/// What a name that starts with `test` is in the body of a class, or on the module
/// level.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Member {
    /// A `def` pytest runs.
    Test,
    /// A `def` whose decorator may leave something pytest does not run.
    MayNotRun,
    /// A `def` a decorator makes no callable.
    NotCallable,
    /// A class.
    Class,
    /// A fixture.
    Fixture,
    /// A `def` whose decorator is told by reading where it leads: the answer is kept by
    /// where the `def` is.
    Under(DefAt),
}

impl Member {
    /// What a name that may be any of `each` is: one of them, or a test or none.
    pub(super) fn one_of(each: &[Self]) -> Self {
        match each {
            [one, rest @ ..] if rest.iter().all(|other| other == one) => one.clone(),
            _ => Self::MayNotRun,
        }
    }
}

/// Where a `def` is: its file (none for the test file walked), its level, and its place
/// among the units of that level.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) struct DefAt {
    pub(super) file: Option<RelPath>,
    pub(super) level: usize,
    pub(super) unit: usize,
}

/// What may change the `__test__` of a class, or of a class built on it, otherwise than by
/// a binding in its body.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Sets {
    /// Whether something may change its own `__dict__`, during or after its body: a
    /// decorator that is not `pytest.mark.<name>` (with `(…)` or not), a `metaclass=`, a
    /// statement of its body that may make a test, or, anywhere on a level of its file
    /// (its own body included), a statement that may make a test other than an import, or
    /// a call whose chain is not harmless.
    pub(super) may_set: bool,
    /// Whether it binds `__init_subclass__` in any form or names a `metaclass=`: a hook
    /// that runs for every class built on it.
    pub(super) hooks: bool,
}

/// An import by `from module import name [as local]` in the body of a class, with the
/// file it is in.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct NestedAt {
    pub(super) file: RelPath,
    pub(super) local: String,
    pub(super) module: ModuleRef,
    pub(super) name: String,
}

/// What the header and the body of a class say, with no file read.
#[derive(Debug, Clone)]
pub(super) struct OwnFacts {
    /// What it is without its bases.
    pub(super) row: Without,
    /// What each of its bases refers to, in their order.
    pub(super) bases: Vec<BaseRef>,
    pub(super) switch: Own<TestValue>,
    pub(super) sets: Sets,
    pub(super) init: Own<Ctor>,
    pub(super) new: Own<Ctor>,
    pub(super) run_test: Own<()>,
    /// Each name that starts with `test` a `def` or a `class` of its body binds.
    pub(super) tests: BTreeMap<String, Own<Member>>,
    /// The imports its body may hold when its code ends, as `(local, module, name)`.
    pub(super) nested: Vec<(String, ModuleRef, String)>,
    /// Whether it may add a test that is not told by name to a class built on it: a class
    /// in its body, a statement that may make a test, a function named like a test that
    /// is none (a fixture), a decorator, a `metaclass=`.
    pub(super) adds: bool,
}

impl OwnFacts {
    /// A class of the row `row` with nothing of its own.
    pub(super) fn bare(row: Without) -> Self {
        Self {
            row,
            bases: Vec::new(),
            switch: Own::Unbound,
            sets: Sets::default(),
            init: Own::Unbound,
            new: Own::Unbound,
            run_test: Own::Unbound,
            tests: BTreeMap::new(),
            nested: Vec::new(),
            adds: false,
        }
    }

    /// Whether the class itself binds a constructor pytest's plain collector sees, where the
    /// class is the one collected. A `def` of one is told by the row: a class of row C has
    /// one, and a class whose name starts with `Test` outside it has none, whatever else
    /// binds the name (the module page, "Known limits"). For a class of another name, any
    /// binding counts. A class built on it does not read this: it finds what binds
    /// `__init__` and `__new__` ([`Facts::init`], [`Facts::new`]).
    fn constructs(&self) -> Own<()> {
        match self.row {
            Without::Constructed => Own::Certain(BTreeSet::from([()])),
            Without::Named => Own::Unbound,
            Without::Off
            | Without::Trusted
            | Without::MayBe
            | Without::Unnamed
            | Without::NoName => self.init.presence(&self.new),
        }
    }
}

/// What a class reaches through its bases, each read to its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum To {
    /// A trusted base of `unittest`.
    TestCase,
    /// Nothing but classes of the project.
    Plain,
    /// No test case, and a module that is no file of the project.
    Outside,
}

/// What is known of a class: everything below, or nothing but why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ClassFacts {
    Read(Facts),
    Unread(Unread),
}

/// What is known of a class whose bases were each read to their end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Facts {
    pub(super) reaches: To,
    /// The same, its bases that are trusted as written left out.
    pub(super) others: To,
    pub(super) switch: Lookup<TestValue>,
    /// Whether a hook that may set `__test__` runs for the classes built on it.
    pub(super) hooks: bool,
    pub(super) init: Lookup<Ctor>,
    pub(super) new: Lookup<Ctor>,
    /// Whether pytest's plain collector sees a constructor, where this class is the one it
    /// collects: its own as its row tells it, over what its bases bind. A class built on it
    /// reads `init` and `new` instead.
    pub(super) ctor: Lookup<()>,
    pub(super) run_test: Lookup<()>,
    pub(super) tests: BTreeMap<String, Lookup<Member>>,
    /// The names of `tests` its own body binds.
    pub(super) own_tests: BTreeSet<String>,
    /// The names of `tests` a base may give, but one it only gives as no callable.
    pub(super) inherited: BTreeSet<String>,
    /// The imports in the bodies of the classes it is built on.
    pub(super) nested: Vec<NestedAt>,
    /// Whether one of those classes may add a test that is not told by name.
    pub(super) adds: bool,
}

/// What is left of a class with a base of the project not read to its end, or a name not
/// followed: nothing else can be told of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Unread {
    /// The first reason, in the order of the bases.
    pub(super) why: BaseUntold,
    /// Whether some base not read to its end is of the project
    /// ([`BaseUntold::of_the_project`]).
    pub(super) project: bool,
    /// Whether some base reached a test case.
    pub(super) case: bool,
    /// Whether some base is made by a call of a thing of the project.
    pub(super) made: bool,
    /// Whether its `__test__` may be true, by a binding of its own or, where none of its own
    /// is certain, by one of a base.
    pub(super) collects: bool,
    /// Whether some base reached a class outside the project.
    pub(super) library: bool,
    /// Whether the lookup of `__test__` may find a literal `False`: by its own body, or
    /// past a base that was read, unless a certain `True` of its own is found first.
    pub(super) off: bool,
}

/// Whether a `__test__` that may be any of `values` may be true.
fn may_collect<'v>(mut values: impl Iterator<Item = &'v TestValue>) -> bool {
    values.any(|value| matches!(value, TestValue::True | TestValue::Unread))
}

impl Unread {
    /// A base not read to its end, for `why`.
    pub(super) fn of(why: BaseUntold) -> Self {
        Self {
            project: why.of_the_project(),
            why,
            case: false,
            made: false,
            collects: false,
            library: false,
            off: false,
        }
    }
}

impl Facts {
    /// A class that binds nothing read and reaches `to`.
    fn empty(to: To) -> Self {
        Self {
            reaches: to,
            others: to,
            switch: Lookup::nothing(),
            hooks: false,
            init: Lookup::nothing(),
            new: Lookup::nothing(),
            ctor: Lookup::nothing(),
            run_test: Lookup::nothing(),
            tests: BTreeMap::new(),
            own_tests: BTreeSet::new(),
            inherited: BTreeSet::new(),
            nested: Vec::new(),
            adds: false,
        }
    }

    /// A trusted base of `unittest`: its constructor takes the name of a method; it binds
    /// no `__test__`, and installs no hook that sets it.
    pub(super) fn trusted() -> Self {
        Self {
            init: Lookup::bound_to(Ctor::TakesName),
            ctor: Lookup::bound_to(()),
            ..Self::empty(To::TestCase)
        }
    }

    /// `object`.
    pub(super) fn object() -> Self {
        Self::empty(To::Plain)
    }

    /// A class of a module that is no file of the project: it binds nothing read, may add
    /// a test, and may carry a hook.
    pub(super) fn outside() -> Self {
        Self {
            hooks: true,
            adds: true,
            ..Self::empty(To::Outside)
        }
    }
}

impl ClassFacts {
    /// What a class built on it sees, where `own` is what it holds itself and `file` the
    /// file it is in: it may add a test by its own body too, and the imports of its own
    /// body count. One not read to its end keeps what is told of it, a `__test__` that may be
    /// true among it: an import of the class may then not be read as no test class.
    pub(super) fn handed_on(self, own: &OwnFacts, file: &RelPath) -> Self {
        match self {
            unread @ Self::Unread(_) => unread,
            Self::Read(mut facts) => {
                facts.adds |= own.adds;
                facts
                    .nested
                    .extend(own.nested.iter().map(|(local, module, name)| NestedAt {
                        file: file.clone(),
                        local: local.clone(),
                        module: module.clone(),
                        name: name.clone(),
                    }));
                Self::Read(facts)
            }
        }
    }

    /// The same class, handed on by a module whose own statements may set it.
    pub(super) fn set_on_the_way(self) -> Self {
        match self {
            unread @ Self::Unread(_) => unread,
            Self::Read(mut facts) => {
                facts.switch.values.insert(TestValue::MaySet);
                facts.switch.binds = false;
                facts.hooks = true;
                Self::Read(facts)
            }
        }
    }

    /// One of several classes a base may be, which cannot be told: what is told of them
    /// all.
    pub(super) fn one_of(facts: &[&Self]) -> Self {
        let mut out = Unread::of(BaseUntold::NotAClass);
        for one in facts {
            match one {
                Self::Read(read) => {
                    out.case |= read.reaches == To::TestCase;
                    out.collects |= may_collect(read.switch.values.iter());
                    out.library |= read.reaches == To::Outside;
                    out.off |= read.switch.may_find(&TestValue::False);
                }
                Self::Unread(unread) => {
                    out.project |= unread.project;
                    out.case |= unread.case;
                    out.made |= unread.made;
                    out.collects |= unread.collects;
                    out.library |= unread.library;
                    out.off |= unread.off;
                }
            }
        }
        Self::Unread(out)
    }
}

/// A base of a class: what is known of it, and whether it is one the lookup of
/// `__test__` of a class of the test file is read past without: a trusted base, or
/// `object`, as written there. Such a base binds no `__test__`.
#[derive(Debug, Clone, Copy)]
pub(super) struct Base<'b> {
    pub(super) facts: &'b ClassFacts,
    pub(super) apart: bool,
}

/// What is known of a class that holds `own` itself and is built on `bases`, in their
/// order. A base not read to its end leaves nothing told of the class but why, whatever
/// the others are, and what is kept of it is folded over every base, so it does not
/// depend on their order but for the words.
pub(super) fn facts(own: &OwnFacts, bases: &[Base<'_>]) -> ClassFacts {
    let mut unread: Option<Unread> = None;
    let mut case = false;
    let mut collects = false;
    let mut library = false;
    let mut off = false;
    let mut read: Vec<(&Facts, bool)> = Vec::with_capacity(bases.len());
    for base in bases {
        match base.facts {
            ClassFacts::Read(facts) => {
                case |= !base.apart && facts.reaches == To::TestCase;
                collects |= may_collect(facts.switch.values.iter());
                library |= facts.reaches == To::Outside;
                off |= facts.switch.may_find(&TestValue::False);
                read.push((facts, base.apart));
            }
            ClassFacts::Unread(one) => {
                collects |= one.collects;
                library |= one.library;
                off |= one.off;
                match &mut unread {
                    Some(all) => {
                        all.project |= one.project;
                        all.case |= one.case;
                        all.made |= one.made;
                    }
                    None => unread = Some(one.clone()),
                }
            }
        }
    }
    if let Some(mut unread) = unread {
        unread.case |= case;
        // A certain binding of its own is found before any of a base.
        let past_own = !matches!(own.switch, Own::Certain(_));
        unread.collects = may_collect(own.switch.values()) || (past_own && collects);
        unread.library = library;
        // A certain `True` of its own is found before any `False` past it; a certain value
        // not read may copy one.
        let on = matches!(
            &own.switch,
            Own::Certain(values) if values.iter().all(|value| *value == TestValue::True)
        );
        unread.off = !on && (off || own.switch.values().any(|value| *value == TestValue::False));
        return ClassFacts::Unread(unread);
    }
    let reaches = reach(read.iter().map(|(facts, _)| facts.reaches));
    let others = reach(
        read.iter()
            .filter(|(_, apart)| !apart)
            .map(|(facts, _)| facts.reaches),
    );
    let switches: Vec<&Lookup<TestValue>> = read
        .iter()
        .filter(|(_, apart)| !apart)
        .map(|(facts, _)| &facts.switch)
        .collect();
    let hooks_in = read.iter().any(|(facts, _)| facts.hooks);
    let nothing = Lookup::nothing();
    let mut names: BTreeSet<&String> = own.tests.keys().collect();
    names.extend(read.iter().flat_map(|(facts, _)| facts.tests.keys()));
    let ctors: Vec<Lookup<()>> = read
        .iter()
        .map(|(facts, _)| facts.init.presence(&facts.new))
        .collect();
    let mut tests = BTreeMap::new();
    let mut inherited = BTreeSet::new();
    for name in names {
        let through: Vec<&Lookup<Member>> = read
            .iter()
            .map(|(facts, _)| facts.tests.get(name).unwrap_or(&nothing))
            .collect();
        let past = past(&through);
        if past.values.iter().any(|one| *one != Member::NotCallable) {
            inherited.insert(name.clone());
        }
        let own = own.tests.get(name).unwrap_or(&Own::Unbound);
        tests.insert(name.clone(), over(own, past));
    }
    let mut nested: Vec<NestedAt> = Vec::new();
    for one in read.iter().flat_map(|(facts, _)| &facts.nested) {
        if !nested.contains(one) {
            nested.push(one.clone());
        }
    }
    ClassFacts::Read(Facts {
        reaches,
        others,
        switch: switched(&own.switch, own.sets, past(&switches), hooks_in),
        hooks: hooks_in || own.sets.hooks || own.sets.may_set,
        init: over(
            &own.init,
            past(
                &read
                    .iter()
                    .map(|(facts, _)| &facts.init)
                    .collect::<Vec<_>>(),
            ),
        ),
        new: over(
            &own.new,
            past(&read.iter().map(|(facts, _)| &facts.new).collect::<Vec<_>>()),
        ),
        ctor: over(&own.constructs(), past(&ctors.iter().collect::<Vec<_>>())),
        run_test: over(
            &own.run_test,
            past(
                &read
                    .iter()
                    .map(|(facts, _)| &facts.run_test)
                    .collect::<Vec<_>>(),
            ),
        ),
        tests,
        own_tests: own.tests.keys().cloned().collect(),
        inherited,
        nested,
        adds: read.iter().any(|(facts, _)| facts.adds),
    })
}

/// What a class reaches through bases that reach `each`: a test case when one of them
/// does, else outside the project when one is, else plain.
fn reach(each: impl Iterator<Item = To>) -> To {
    each.fold(To::Plain, |to, one| match (to, one) {
        (To::TestCase, _) | (_, To::TestCase) => To::TestCase,
        (To::Outside, _) | (_, To::Outside) => To::Outside,
        (To::Plain, To::Plain) => To::Plain,
    })
}

/// What the lookup of `__test__` finds through a class that binds it as `own`, past which
/// it finds `past`: [`over`], and then what else may set it. A binding whose value is not
/// read, something that may set the class, and a hook of a base (`hooks_in`) may copy the
/// value past the class, so a `False` past it stays possible; and what something else may
/// set is bound by no certain binding.
fn switched(
    own: &Own<TestValue>,
    sets: Sets,
    past: Lookup<TestValue>,
    hooks_in: bool,
) -> Lookup<TestValue> {
    let set = sets.may_set || hooks_in;
    let copies = set || own.values().any(|value| *value == TestValue::Unread);
    let false_past = past.may_find(&TestValue::False);
    let mut found = over(own, past);
    if set {
        found.values.insert(TestValue::MaySet);
        found.binds = false;
    }
    if copies && false_past {
        found.values.insert(TestValue::False);
    }
    found
}

#[cfg(test)]
#[path = "class_tests.rs"]
mod tests;
