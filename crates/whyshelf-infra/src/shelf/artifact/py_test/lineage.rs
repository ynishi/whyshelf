//! The lineage of the bases of the classes of one test file: what the bases of each
//! class worth reading ([`Index::traced`]) reach, through the modules of the project
//! they are imported from. Pure and synchronous: it runs on the blocking thread, and it
//! asks for the files it needs ([`Step::Reads`]), which the one listing's reader reads
//! within the bounds of the walk; the reading and those bounds are not its own.
//!
//! ```text
//!   start(index of the test file) ─► the classes traced, each with its bases
//!     └─ a base: Here(class) | There(module, name) | Untraceable(why)
//!          ├─ a module: the files it may be (module::candidates) ─► located ─► its index
//!          ├─ a name in it: what the module level binds it to (Index::name_ref)
//!          └─ a class: its own bases, the same way, at most MAX_BASE_HOPS steps deep
//!   a pass that needs a file not read asks for every such file; with none, the verdicts
//! ```
//!
//! Each pass starts again from the classes traced, with every file read so far; it
//! asks only for files not read yet, so a walk that keeps asking asks for new files,
//! and its order of asking depends only on the test file and the files it reaches.
//!
//! The verdict of a class ([`BaseVerdict`]) is made of the bases followed alone (a base
//! trusted directly is trusted by the rule of the module page of `py_test`): a base of
//! the project not read to its end, or a name the reading does not follow, makes it
//! unread, with why ([`BaseUntold`]), whether such a base on the way is of the project,
//! and whether a base on the way reached a test case, both folded over every base; else
//! a test case when one of them reaches a trusted base of `unittest`; else outside when
//! a base is imported from a module that is no file of the project; else plain. What
//! the bases add ([`Inherits`]) is told of every class read on the way: they may add
//! what is not told by name, they add these `test*` functions by name, they add nothing,
//! or they add no `test*` name and one of them binds `runTest`, which unittest runs in a
//! test case in which it finds none.
//!
//! The classes traced are walked in two stages ([`Index::traced`], then
//! [`Index::unnamed`]), the names the imports of the module level of the test file bind
//! in a third ([`Index::imports_traced`]), and those the imports of the bodies of its
//! classes bind in a fourth ([`Index::class_imports_traced`]), in one walk: a stage
//! only in a pass where the stages before it need no file, so each asks for what it
//! asks without those after it.
//!
//! So is what Python's lookup of `__test__` may find for the class ([`Switched`]), the
//! attribute pytest reads before it collects a class: the class's own `__dict__` first
//! ([`OwnSwitch`], told by the index), then its bases in the order C3 keeps of them, a
//! hook of a class it is built on (`__init_subclass__`, a metaclass) able to set it
//! anywhere. Each class read carries the values the lookup may find through it
//! ([`Outcomes`]), in three rules, each in one function: what the lookup finds past a
//! class ([`combine_switch`]), its own binding over that ([`resolve`]), and the answer
//! the values make ([`decided`]).
//!
//! ```text
//!   the bases, in order ─► combine_switch ─► past ─┐
//!   the class's own binding, may set, hooks ───────┴► resolve ─► … the class built on it
//!   the class traced ─► resolve ─► decided ─► as today | off | cannot be told
//! ```
//!
//! Each base of the test file that names a module and a name in it, followed for a
//! class of the first stage, is also kept alone ([`Lineages::of_base`]), by what it
//! refers to: the verdict a class would have with it as its one base; and so is each
//! name an import of a level entered for its classes binds, but one a later `class` or
//! `import` of a module of the name overwrites, walked in the third stage for the
//! module level (`Index::imports_traced`) and in the fourth for the bodies of classes
//! (`Index::class_imports_traced`), where no stage before it read it. It is what the
//! index reads an import by, as the class pytest collects under the name it binds.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use whyshelf_core::domain::location::RelPath;
use whyshelf_core::domain::nonempty::{NonEmptySet, NonEmptyVec};

use super::super::test_listing::{Fetched, Reached, ReadFault, Step, Unsettle, WalkBound};
use super::index::{BaseRef, ClassAt, Index, ModuleRef, OwnBinding, OwnSwitch};
use super::lex::lex;
use super::module::{self, Basedir, Dir, Located, Probe, Unlocated};
use super::{MAX_BASE_HOPS, Untellable};

/// Why the bases of a class cannot be told.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(super) enum BaseUntold {
    #[error("a base is imported from a module that is no file of the project")]
    NotInProject,
    #[error("a base is imported from a module that more than one file of the project may be")]
    Ambiguous,
    #[error("a base is imported from above the root of the project")]
    PastRoot,
    #[error("{why}")]
    Unread { path: RelPath, why: Untellable },
    #[error("a base is bound to nothing on the module level")]
    Unbound,
    #[error("a base is bound otherwise than once by `class` or an import")]
    NotAClass,
    #[error("a base may be bound by `from … import *`")]
    Starred,
    #[error(
        "a base is bound in the body of the class `{enclosing}` around it, which is not followed"
    )]
    Shadowed { enclosing: String },
    #[error("a base is no name the reading follows (a call, a subscript, an attribute of a class)")]
    Dynamic,
    #[error("the bases go more than {max} steps deep")]
    TooDeep { max: usize },
    #[error("the bases come back to a class or a name already on the way")]
    Cycle,
    #[error("{0}")]
    PastBound(WalkBound),
    #[error("the reading of the bases did not settle")]
    Unsettled,
}

impl BaseUntold {
    /// Whether the base not read to its end is a class of the project that may be
    /// anything (a module not read as Python, two files, above the root, a star import,
    /// a cycle, too deep, past the bound, not settled), rather than a name the reading
    /// does not follow (bound by nothing, bound otherwise, shadowed, no name) or a module
    /// that is no file of the project. Read only where a base is turned into a reach.
    pub(super) fn of_the_project(&self) -> bool {
        match self {
            Self::NotInProject
            | Self::Unbound
            | Self::NotAClass
            | Self::Shadowed { .. }
            | Self::Dynamic => false,
            Self::Ambiguous
            | Self::PastRoot
            | Self::Unread { .. }
            | Self::Starred
            | Self::TooDeep { .. }
            | Self::Cycle
            | Self::PastBound(_)
            | Self::Unsettled => true,
        }
    }
}

/// Whether the classes read on the way may add a test to a class built on them, and
/// which.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Inherits {
    /// None of them may, and none of them binds [`RUN_TEST`](super::RUN_TEST).
    Nothing,
    /// None of them may, and one of them binds [`RUN_TEST`](super::RUN_TEST): unittest runs it in a test
    /// case in which it finds no `test*` name, so whether it adds a test depends on the
    /// class built on them (`through`, in the index).
    RunTest,
    /// They add these test functions, by name, and nothing else may add one: a test
    /// case built on them takes each of them (unittest's loader reads inherited names),
    /// and never runs a [`RUN_TEST`](super::RUN_TEST) they bind.
    Tests(NonEmptySet<String>),
    /// One of them may add what is not told by name: a class in its body, a statement
    /// that may make a test, a function named like a test that is none, a decorator, a
    /// `metaclass=`, or a `__test__` that is no literal; or a base of it cannot be told.
    MayAdd,
}

/// What the bases of a class came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum BaseVerdict {
    /// One of them reaches a trusted base of `unittest`, and every base of the project
    /// was read to its end.
    TestCase {
        inherits: Inherits,
        switch: Switched,
    },
    /// Every one of them ends without, all read to their end.
    Plain {
        inherits: Inherits,
        switch: Switched,
    },
    /// None reaches a test case, and a base is imported from a module that is no file
    /// of the project, which is not followed.
    Outside {
        inherits: Inherits,
        switch: Switched,
    },
    /// A base was not read to its end: what it reaches, what it adds and what its
    /// `__test__` is cannot be told. `why` is the first reason in the order of the bases
    /// (the words); `project` whether some base not read to its end on the way is of the
    /// project ([`BaseUntold::of_the_project`]); `case` whether some base on the way
    /// reached a test case. Both are folded over every base, so they do not depend on
    /// the order of the bases.
    Unread {
        why: BaseUntold,
        project: bool,
        case: bool,
    },
}

/// The values Python's lookup of `__test__` may find: a literal `False` or `True`, any
/// other value or form of binding (`Opaque`), and none at all (`Default`, where pytest
/// reads `True`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Outcomes(u8);

impl Outcomes {
    /// None of them.
    pub(super) const NONE: Self = Self(0);
    /// A literal `False`.
    pub(super) const F: Self = Self(1);
    /// A literal `True`.
    pub(super) const T: Self = Self(1 << 1);
    /// Any other value, or a binding whose value is not read.
    pub(super) const OPAQUE: Self = Self(1 << 2);
    /// No class binds it.
    pub(super) const DEFAULT: Self = Self(1 << 3);

    /// Those of either.
    pub(super) fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Whether `one` is among them.
    pub(super) fn has(self, one: Self) -> bool {
        one.0 != 0 && self.0 & one.0 == one.0
    }

    /// Those not in `other`.
    fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }
}

/// What the lookup of `__test__` may find through a class read as a base.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Inherited {
    /// The class certainly holds it in its own `__dict__`, and nothing may change it
    /// there: the first base of a class decides with it ([`combine_switch`]).
    Binds(Outcomes),
    /// It may find any of these.
    Through(Outcomes),
    /// A base of the project on the way was not read to its end, and why.
    Unread(BaseUntold),
}

/// What the lookup of `__test__` makes of a class traced: the one value a verdict
/// carries to the index ([`decided`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Switched {
    /// No literal `False` may decide it: read as without the switch.
    AsToday,
    /// It certainly finds a literal `False`: pytest does not collect the class.
    Off,
    /// A literal `False` may decide it, and something else may too.
    Untold(SwitchUntold),
}

/// Why the lookup of `__test__` of a class cannot be told, though a literal `False` is
/// read on the way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SwitchUntold {
    /// Something on the way may set it to a value not read: a binding that is no
    /// literal, a decorator, a hook, a metaclass, a call or a store in the file, or a
    /// base outside the project.
    MaySet,
    /// It may find a `True`, or no binding, in an order the rules do not settle.
    Mixed,
}

/// What the lookup of `__test__` finds past a class, given what each of its bases
/// reaches with whether a hook is on its way, in the order of the bases; and whether a
/// hook is on the way of any of them. A base not read to its end comes first: its
/// hooks are unknown even where the first base decides. Else a first base that binds
/// it decides, as it follows the class in every order Python can make (C3). Else the
/// union of what each may find, with no binding only when each may give none.
pub(super) fn combine_switch(reaches: &[(Inherited, bool)]) -> (Inherited, bool) {
    let hooks = reaches.iter().any(|(_, hooks)| *hooks);
    if let Some(why) = reaches.iter().find_map(|(switch, _)| match switch {
        Inherited::Unread(why) => Some(why.clone()),
        Inherited::Binds(_) | Inherited::Through(_) => None,
    }) {
        return (Inherited::Unread(why), hooks);
    }
    if let Some((Inherited::Binds(first), _)) = reaches.first() {
        return (Inherited::Through(*first), hooks);
    }
    let mut found = Outcomes::NONE;
    let mut default = true;
    for (switch, _) in reaches {
        if let Inherited::Binds(outcomes) | Inherited::Through(outcomes) = switch {
            found = found.union(outcomes.without(Outcomes::DEFAULT));
            default &= outcomes.has(Outcomes::DEFAULT);
        }
    }
    if default {
        found = found.union(Outcomes::DEFAULT);
    }
    (Inherited::Through(found), hooks)
}

/// What the lookup of `__test__` may find through a class whose own `__dict__` says
/// `own`, past which it finds `past`, with a hook on the way of its bases when
/// `hooks_in`; and whether a hook is on the way of a class built on it. The one place
/// that tells own over inherited:
///
/// - past a base not read to its end, it cannot be told;
/// - a certain binding of its own decides, one that may be missing adds what is past
///   it, and none leaves what is past it;
/// - a binding that is no literal, something that may set it (`may_set`) or a hook of
///   a base may copy the value past it, so a `False` past it stays possible beside a
///   value not read;
/// - it binds only when its binding is certain and nothing may change it;
/// - a hook of its own (`__init_subclass__`, which does not run for the class itself,
///   or a `metaclass=`), anything that may set it, and a hook of its bases reach every
///   class built on it.
pub(super) fn resolve(own: &OwnSwitch, past: Inherited, hooks_in: bool) -> (Inherited, bool) {
    let hooks_out = hooks_in || own.hooks || own.may_set;
    let past = match past {
        Inherited::Unread(why) => return (Inherited::Unread(why), true),
        Inherited::Binds(outcomes) | Inherited::Through(outcomes) => outcomes,
    };
    let (mut found, own_outcomes, certain) = match own.binding {
        OwnBinding::Certain(outcomes) => (outcomes, outcomes, true),
        OwnBinding::Maybe(outcomes) => (outcomes.union(past), outcomes, false),
        OwnBinding::Unbound => (past, Outcomes::NONE, false),
    };
    if own_outcomes.has(Outcomes::OPAQUE) || own.may_set || hooks_in {
        found = found.union(Outcomes::OPAQUE);
        if past.has(Outcomes::F) {
            found = found.union(Outcomes::F);
        }
    }
    let switch = if certain && !own.may_set && !hooks_in {
        Inherited::Binds(found)
    } else {
        Inherited::Through(found)
    };
    (switch, hooks_out)
}

/// The answer the values the lookup of `__test__` may find make: the one place they
/// become one. With no literal `False` among them, as today (a value not read alone is
/// read as today); with a literal `False` alone, off; else cannot be told.
pub(super) fn decided(found: Outcomes) -> Switched {
    if !found.has(Outcomes::F) {
        Switched::AsToday
    } else if found == Outcomes::F {
        Switched::Off
    } else if found.has(Outcomes::OPAQUE) {
        Switched::Untold(SwitchUntold::MaySet)
    } else {
        Switched::Untold(SwitchUntold::Mixed)
    }
}

/// A base as the test file writes it, by what it refers to: the module, and the name in
/// it (its first part, then the attributes after it).
type BaseKey = (ModuleRef, Vec<String>);

/// What the bases of each class traced came to, by where the class is in the index of
/// its file; and what each base of the test file read for the classes of the first
/// stage, and each name an import of its module level or of the body of a class binds,
/// came to alone. A class not traced has none, nor has any other base.
#[derive(Debug, Default)]
pub(super) struct Lineages {
    classes: HashMap<ClassAt, BaseVerdict>,
    bases: HashMap<BaseKey, BaseVerdict>,
}

impl Lineages {
    /// What the bases of the class at `at` came to, when it was traced.
    pub(super) fn of(&self, at: ClassAt) -> Option<&BaseVerdict> {
        self.classes.get(&at)
    }

    /// What the name `name` of the module `module` came to, read as a base of a class
    /// of the first stage in the test file or as the name an import binds, as the one
    /// base of a class with nothing of its own: none when neither reads it there, or
    /// when the walk of a base of a class did not end (an import's that did not is
    /// unsettled).
    pub(super) fn of_base(&self, module: &ModuleRef, name: &[String]) -> Option<&BaseVerdict> {
        self.bases.get(&(module.clone(), name.to_vec()))
    }

    /// No class traced, and the name `name` of the module `module` read as a base to
    /// `verdict`.
    #[cfg(test)]
    pub(super) fn of_one_base(module: ModuleRef, name: &str, verdict: BaseVerdict) -> Self {
        Self {
            classes: HashMap::new(),
            bases: HashMap::from([((module, vec![name.to_owned()]), verdict)]),
        }
    }

    /// No base read alone, and the bases of the class at `at` came to `verdict`.
    #[cfg(test)]
    pub(super) fn of_one_class(at: ClassAt, verdict: BaseVerdict) -> Self {
        Self {
            classes: HashMap::from([(at, verdict)]),
            bases: HashMap::new(),
        }
    }
}

/// What a file asked for came to, as the lineage keeps it.
#[derive(Debug, Clone)]
enum Got {
    /// Read, and indexed.
    Indexed(Arc<Index>),
    /// There, and not a module read here (not UTF-8, does not lex), and why.
    NotIndexed(Untellable),
    NoFile,
    Unread(ReadFault),
    PastBound(WalkBound),
}

impl Got {
    /// What it came to, as the judgement of a module needs it.
    fn probe(&self) -> Probe {
        match self {
            Self::Indexed(_) | Self::NotIndexed(_) => Probe::There,
            Self::NoFile => Probe::NoFile,
            Self::Unread(fault) => Probe::Unread(fault.clone()),
            Self::PastBound(bound) => Probe::PastBound(*bound),
        }
    }

    /// The file at `path` whose bytes are `bytes`, decoded, lexed and indexed.
    fn read(path: &RelPath, bytes: &[u8]) -> Self {
        let Ok(source) = std::str::from_utf8(bytes) else {
            return Self::NotIndexed(Untellable::NotUtf8(path.clone()));
        };
        match lex(source) {
            Ok(tokens) => Self::Indexed(Arc::new(Index::of(&tokens))),
            Err(fault) => Self::NotIndexed(Untellable::of_lex(path, &fault)),
        }
    }
}

/// The classes of one stage of the walk, each with the bases it is followed through.
type Stage = Vec<(ClassAt, Vec<BaseRef>)>;

/// A walk of the bases of the classes of one test file, pending: the test file and its
/// index, the classes traced by stage, the names its imports bind, and every file read
/// so far. Stage 1 is the classes of [`Index::traced`], stage 2 those of
/// [`Index::unnamed`], stage 3 the names of [`Index::imports_traced`] (the module
/// level's), stage 4 those of [`Index::class_imports_traced`] (the bodies of classes): a
/// stage is walked in a pass only when the stages before it need no file in that pass,
/// so the files stage 1 asks for, their order and the rounds they take are as without
/// the stages after it, and so on for each stage.
#[derive(Debug)]
pub(super) struct Lineage {
    path: RelPath,
    index: Arc<Index>,
    stages: [Stage; 2],
    imports: Vec<BaseKey>,
    class_imports: Vec<BaseKey>,
    files: HashMap<RelPath, Got>,
}

/// The walk of the bases of the classes of the test file at `path`, indexed as
/// `index`, and of the names its imports bind, those of the module level, then those
/// of the bodies of its classes: their verdicts, or the files it needs read first. A
/// file with no class traced and no such import needs none.
pub(super) fn start(index: Arc<Index>, path: &RelPath) -> Step<Lineage> {
    let stages = [index.traced(), index.unnamed()];
    let keys = |names: Vec<(ModuleRef, String)>| -> Vec<BaseKey> {
        names
            .into_iter()
            .map(|(module, name)| (module, vec![name]))
            .collect()
    };
    let imports = keys(index.imports_traced());
    let class_imports = keys(index.class_imports_traced());
    Lineage {
        path: path.clone(),
        index,
        stages,
        imports,
        class_imports,
        files: HashMap::new(),
    }
    .step()
}

impl Lineage {
    /// The same walk, given what the files it asked for came to.
    pub(super) fn resume(mut self, read: Reached) -> Step<Lineage> {
        for (path, fetched) in read.0 {
            let got = match fetched {
                Fetched::Bytes(bytes) => Got::read(&path, &bytes),
                Fetched::NoFile => Got::NoFile,
                Fetched::Unread(fault) => Got::Unread(fault),
                Fetched::PastBound(bound) => Got::PastBound(bound),
            };
            self.files.insert(path, got);
        }
        self.step()
    }

    /// One pass: the files it needs, or the verdicts.
    fn step(self) -> Step<Lineage> {
        let passed = Pass::new(&self).run();
        match NonEmptyVec::from_vec(passed.needs) {
            Ok(paths) => Step::Reads {
                paths,
                pending: self,
            },
            Err(_) => Step::Done(Lineages {
                classes: passed
                    .verdicts
                    .into_iter()
                    .filter_map(|(at, verdict)| verdict.map(|verdict| (at, verdict)))
                    .collect(),
                bases: passed.bases,
            }),
        }
    }
}

impl Unsettle for Lineage {
    type Answer = Lineages;

    /// Every class traced whose verdict needs a file not read cannot be told: its
    /// reading did not settle. So does every name an import binds whose walk needs one,
    /// of the module level or of the body of a class, and every such name of a stage
    /// the pass did not reach: none of them reads as a name with no base. The others
    /// keep their verdicts, and a base of a class whose walk needs a file not read has
    /// none.
    fn unsettled(self) -> Lineages {
        let mut passed = Pass::new(&self).run();
        for key in self.imports.iter().chain(&self.class_imports) {
            passed
                .bases
                .entry(key.clone())
                .or_insert(BaseVerdict::Unread {
                    why: BaseUntold::Unsettled,
                    project: true,
                    case: false,
                });
        }
        Lineages {
            classes: passed
                .verdicts
                .into_iter()
                .map(|(at, verdict)| {
                    (
                        at,
                        verdict.unwrap_or(BaseVerdict::Unread {
                            why: BaseUntold::Unsettled,
                            project: true,
                            case: false,
                        }),
                    )
                })
                .collect(),
            bases: passed.bases,
        }
    }
}

/// What a class or a name was visited as, on the way of one base.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Visit {
    Class(RelPath, ClassAt),
    Name(RelPath, Vec<String>),
}

/// Where one base leads: what it reaches, whether the classes read on the way may add a
/// test that is not told by name, the test functions they add by name, whether one of
/// them binds `runTest`, what the lookup of `__test__` may find through it and whether
/// a hook is on its way, whether a base not read to its end on the way is of the
/// project, and whether the bound of steps was met on the way (what then depends on how
/// deep the class was met, so it is not kept for the class). A base not read to its end
/// is told by its switch alone ([`Inherited::Unread`]), whatever it reaches.
#[derive(Debug, Clone)]
struct Reach {
    to: To,
    adds: bool,
    tests: BTreeSet<String>,
    run_test: bool,
    switch: Inherited,
    hooks: bool,
    unread_project: bool,
    deep: bool,
}

/// What one base reaches, when it is read to its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum To {
    TestCase,
    Plain,
    /// A module that is no file of the project.
    Outside,
}

/// What following a base came to in a pass: where it leads, or that it needs a file
/// not read yet.
enum Walked {
    Pending,
    Reached(Reach),
}

/// A base trusted or `object`, which reaches `to`: it binds no `__test__` and installs
/// no hook that sets it (the module page of `py_test`, "The bases of a class").
fn reached(to: To) -> Walked {
    Walked::Reached(Reach {
        to,
        adds: false,
        tests: BTreeSet::new(),
        run_test: false,
        switch: Inherited::Through(Outcomes::DEFAULT),
        hooks: false,
        unread_project: false,
        deep: false,
    })
}

/// A base that cannot be followed, for `why`: it may add a test. One imported from a
/// module that is no file of the project binds nothing read, and may carry a hook; any
/// other is a base not read to its end, of the project or a name not followed
/// ([`BaseUntold::of_the_project`]).
fn untold(why: BaseUntold) -> Walked {
    let unread_project = why.of_the_project();
    let (to, switch) = match why {
        BaseUntold::NotInProject => (To::Outside, Inherited::Through(Outcomes::DEFAULT)),
        why => (To::Plain, Inherited::Unread(why)),
    };
    Walked::Reached(Reach {
        to,
        adds: true,
        tests: BTreeSet::new(),
        run_test: false,
        switch,
        hooks: true,
        unread_project,
        deep: false,
    })
}

/// A base past the bound of steps.
fn too_deep() -> Walked {
    Walked::Reached(Reach {
        to: To::Plain,
        adds: true,
        tests: BTreeSet::new(),
        run_test: false,
        switch: Inherited::Unread(BaseUntold::TooDeep { max: MAX_BASE_HOPS }),
        hooks: true,
        unread_project: true,
        deep: true,
    })
}

/// Where the bases of one class lead together, in their order: a test case when one of
/// them reaches one, else outside when one is outside the project, else plain; what
/// lookup finds past the class by [`combine_switch`]. A base that binds `runTest`
/// gives it to the class whatever that base reaches: Python finds it along the order of
/// the bases. The one place reaches are folded: the test functions added are the union
/// of each base's, and a base not read to its end of the project on the way of any base
/// is kept, whatever the order of the bases.
fn combine(reaches: Vec<Reach>) -> Reach {
    let mut test_case = false;
    let mut outside = false;
    let mut adds = false;
    let mut tests = BTreeSet::new();
    let mut run_test = false;
    let mut unread_project = false;
    let mut deep = false;
    let mut switches = Vec::with_capacity(reaches.len());
    for reach in reaches {
        adds |= reach.adds;
        tests.extend(reach.tests);
        run_test |= reach.run_test;
        unread_project |= reach.unread_project;
        deep |= reach.deep;
        test_case |= reach.to == To::TestCase;
        outside |= reach.to == To::Outside;
        switches.push((reach.switch, reach.hooks));
    }
    let to = if test_case {
        To::TestCase
    } else if outside {
        To::Outside
    } else {
        To::Plain
    };
    let (switch, hooks) = combine_switch(&switches);
    Reach {
        to,
        adds,
        tests,
        run_test,
        switch,
        hooks,
        unread_project,
        deep,
    }
}

/// The verdict of a class whose own `__dict__` says `own` and whose bases lead to
/// `reach`: unread when a base was not read to its end, with what the fold of every
/// base says (whether one such base is of the project, whether one reached a test
/// case); else a test it may add that is not told by name comes before the tests it
/// adds by name, which come before a `runTest` it binds, which unittest runs only where
/// it finds no `test*` name; and its switch is what [`resolve`] and [`decided`] make of
/// it.
fn verdict(reach: Reach, own: &OwnSwitch) -> BaseVerdict {
    let found = match resolve(own, reach.switch, reach.hooks).0 {
        Inherited::Unread(why) => {
            return BaseVerdict::Unread {
                why,
                project: reach.unread_project,
                case: reach.to == To::TestCase,
            };
        }
        Inherited::Binds(found) | Inherited::Through(found) => found,
    };
    let switch = decided(found);
    let inherits = if reach.adds {
        Inherits::MayAdd
    } else if let Ok(tests) = NonEmptySet::from_set(reach.tests) {
        Inherits::Tests(tests)
    } else if reach.run_test {
        Inherits::RunTest
    } else {
        Inherits::Nothing
    };
    match reach.to {
        To::TestCase => BaseVerdict::TestCase { inherits, switch },
        To::Plain => BaseVerdict::Plain { inherits, switch },
        To::Outside => BaseVerdict::Outside { inherits, switch },
    }
}

/// Where a base of a class on the way of a test leads, for the holding walk of py-test
/// (`held`), which holds the classes a class is built on: the step of the reading of the
/// bases that it shares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum BaseStep {
    /// The files it needs read first.
    Reads(Vec<RelPath>),
    /// A class of the project: its file, and where it is in its index.
    Class { file: RelPath, at: ClassAt },
    /// A trusted base of `unittest`, by its name (`unittest.TestCase`): outside the
    /// project.
    Trusted(&'static str),
    /// `object`.
    Inert,
    /// A name of a module that is no file of the project: the module's names, then the
    /// name.
    Outside(Vec<String>),
    /// It cannot be told, and why.
    Untold(BaseUntold),
}

/// The index of a file read, or why it is no module read here; none for a file not read.
pub(super) type IndexRead = Option<Result<Arc<Index>, BaseUntold>>;

/// Where the base `base`, written in the file at `file`, leads, for the test file at
/// `test` (whose basedir an absolute module is looked for under): followed through
/// the modules of the project by the names their module levels bind
/// ([`Index::name_ref`]) and the files a module may be (`module::located`), as the
/// lineage follows one, at most [`MAX_BASE_HOPS`] steps. `probe` tells what each path
/// read came to, none for one not read yet (the test file is there); `index` gives the
/// index of a file there, or why it is no module read here.
pub(super) fn base_step(
    test: &RelPath,
    file: &RelPath,
    base: &BaseRef,
    probe: &dyn Fn(&RelPath) -> Option<Probe>,
    index: &dyn Fn(&RelPath) -> IndexRead,
) -> BaseStep {
    let mut file = file.clone();
    let mut base = base.clone();
    let mut hops = 0usize;
    let mut on_way: HashSet<(RelPath, Vec<String>)> = HashSet::new();
    loop {
        let (module, name) = match base {
            BaseRef::Trusted(name) => return BaseStep::Trusted(name),
            BaseRef::Inert => return BaseStep::Inert,
            BaseRef::Here(at) => return BaseStep::Class { file, at },
            BaseRef::Untraceable(why) => return BaseStep::Untold(why),
            BaseRef::There { module, name } => (module, name),
        };
        hops += 1;
        if hops > MAX_BASE_HOPS {
            return BaseStep::Untold(BaseUntold::TooDeep { max: MAX_BASE_HOPS });
        }
        let basedir = if module.dots == 0 {
            match module::basedir(test, probe) {
                Basedir::Found(dir) => dir,
                Basedir::Ask(path) => return BaseStep::Reads(vec![path]),
                Basedir::Untold(why) => return BaseStep::Untold(unlocated(why)),
            }
        } else {
            Dir::default()
        };
        let paths = match module::candidates(&file, &basedir, &module) {
            Ok(paths) => paths,
            Err(why) => return BaseStep::Untold(unlocated(why)),
        };
        let mut probes = Vec::with_capacity(paths.len());
        let mut needs = Vec::new();
        for path in paths {
            match probe(&path) {
                Some(seen) => probes.push((path, seen)),
                None => needs.push(path),
            }
        }
        if !needs.is_empty() {
            return BaseStep::Reads(needs);
        }
        let found = match module::located(&probes) {
            Located::File(path) => path,
            Located::Untold(Unlocated::NotInProject) => {
                let mut written = module.names;
                written.extend(name);
                return BaseStep::Outside(written);
            }
            Located::Untold(why) => return BaseStep::Untold(unlocated(why)),
        };
        if !on_way.insert((found.clone(), name.clone())) {
            return BaseStep::Untold(BaseUntold::Cycle);
        }
        let indexed = match index(&found) {
            Some(Ok(indexed)) => indexed,
            Some(Err(why)) => return BaseStep::Untold(why),
            None => return BaseStep::Reads(vec![found]),
        };
        base = indexed.name_ref(&name, module::kind(&found));
        file = found;
    }
}

/// Why a module is no one file of the project, as a base says it.
pub(super) fn unlocated(why: Unlocated) -> BaseUntold {
    match why {
        Unlocated::NotInProject => BaseUntold::NotInProject,
        Unlocated::Ambiguous => BaseUntold::Ambiguous,
        Unlocated::PastRoot => BaseUntold::PastRoot,
        Unlocated::Unread { path, fault } => BaseUntold::Unread {
            why: Untellable::of_fault(&path, &fault),
            path,
        },
        Unlocated::PastBound(bound) => BaseUntold::PastBound(bound),
    }
}

/// Where a module is, in a pass.
enum Locating {
    Pending,
    File(RelPath),
    Untold(BaseUntold),
}

/// What one pass came to: the files not read yet it needs, the verdict of each class
/// traced (none for one that needs such a file), and the verdict of each base of the
/// test file read for them, alone.
struct Passed {
    needs: Vec<RelPath>,
    verdicts: Vec<(ClassAt, Option<BaseVerdict>)>,
    bases: HashMap<BaseKey, BaseVerdict>,
}

/// One pass over the classes traced, with the files read so far.
struct Pass<'l> {
    lineage: &'l Lineage,
    /// The files not read yet that the pass needs, in the order it met them.
    needs: Vec<RelPath>,
    /// Where each class read leads, by its file and its place.
    known: HashMap<(RelPath, ClassAt), Reach>,
    /// Where each class read leads that met the bound of steps, by its file, its place
    /// and the steps it was met at.
    known_deep: HashMap<(RelPath, ClassAt, usize), Reach>,
    /// The classes and names on the way of the base followed.
    on_way: HashSet<Visit>,
    /// The basedir of the test file, once told.
    basedir: Option<Result<Dir, BaseUntold>>,
}

impl<'l> Pass<'l> {
    fn new(lineage: &'l Lineage) -> Self {
        Self {
            lineage,
            needs: Vec::new(),
            known: HashMap::new(),
            known_deep: HashMap::new(),
            on_way: HashSet::new(),
            basedir: None,
        }
    }

    /// The files needed, the verdict of each class traced (none for one that needs a
    /// file not read), and, kept by what it refers to, the verdict of each base of the
    /// test file those classes are built on that reached its end, and of each name an
    /// import binds, as the one base of a class with nothing of its own.
    ///
    /// A class traced is followed through the bases that are neither trusted nor
    /// `object` ([`Index::traced`], [`Index::unnamed`]): those bind no `__test__` and
    /// install no hook, so what lookup finds past the class is the same without them.
    ///
    /// The stages are walked in their order, and a stage only when the stages before it
    /// need no file in this pass: a class of a stage not walked has no verdict. They
    /// share what is read and known, so a stage walked later never changes what an
    /// earlier one came to. The bases of stage 1 are kept alone; then, in the third
    /// stage, each name an import of the module level of the test file binds
    /// ([`Index::imports_traced`]) not kept already, the same way, as the one base of a
    /// class with nothing of its own; then, in the fourth, each name an import of the
    /// body of a class binds ([`Index::class_imports_traced`]) not kept already.
    fn run(mut self) -> Passed {
        let lineage = self.lineage;
        let mut verdicts = Vec::new();
        let mut kept: HashMap<BaseKey, BaseVerdict> = HashMap::new();
        for (nth, stage) in lineage.stages.iter().enumerate() {
            if !self.needs.is_empty() {
                verdicts.extend(stage.iter().map(|(at, _)| (*at, None)));
                continue;
            }
            for (at, bases) in stage {
                let mut reaches = Vec::with_capacity(bases.len());
                let mut pending = false;
                for base in bases {
                    match self.base(&lineage.path, base, 0) {
                        Walked::Pending => pending = true,
                        Walked::Reached(reach) => {
                            if nth == 0
                                && let BaseRef::There { module, name } = base
                            {
                                kept.entry((module.clone(), name.clone()))
                                    .or_insert_with(|| {
                                        verdict(combine(vec![reach.clone()]), &OwnSwitch::default())
                                    });
                            }
                            reaches.push(reach);
                        }
                    }
                }
                let told = if pending {
                    None
                } else {
                    Some(verdict(combine(reaches), &lineage.index.own_switch(*at)))
                };
                verdicts.push((*at, told));
            }
        }
        // Stage 3, then stage 4, each only where the stages before it need no file.
        for names in [&lineage.imports, &lineage.class_imports] {
            if !self.needs.is_empty() {
                break;
            }
            for (module, name) in names {
                let key = (module.clone(), name.clone());
                if kept.contains_key(&key) {
                    continue;
                }
                let base = BaseRef::There {
                    module: module.clone(),
                    name: name.clone(),
                };
                if let Walked::Reached(reach) = self.base(&lineage.path, &base, 0) {
                    kept.insert(key, verdict(combine(vec![reach]), &OwnSwitch::default()));
                }
            }
        }
        Passed {
            needs: self.needs,
            verdicts,
            bases: kept,
        }
    }

    /// Where the base `base` of a class of the file at `file` leads, `hops` steps from
    /// the class traced.
    fn base(&mut self, file: &RelPath, base: &BaseRef, hops: usize) -> Walked {
        match base {
            BaseRef::Trusted(_) => reached(To::TestCase),
            BaseRef::Inert => reached(To::Plain),
            BaseRef::Here(at) => self.class(file, *at, hops + 1),
            BaseRef::There { module, name } => self.find(file, module, name, hops + 1),
            BaseRef::Untraceable(why) => untold(why.clone()),
        }
    }

    /// Where the class at `at` of the file at `file`, read as a base, leads: its own
    /// bases, and what it holds itself.
    fn class(&mut self, file: &RelPath, at: ClassAt, hops: usize) -> Walked {
        if hops > MAX_BASE_HOPS {
            return too_deep();
        }
        let node = (file.clone(), at);
        let deep_node = (file.clone(), at, hops);
        if let Some(reach) = self
            .known
            .get(&node)
            .or_else(|| self.known_deep.get(&deep_node))
        {
            return Walked::Reached(reach.clone());
        }
        let visit = Visit::Class(file.clone(), at);
        if self.on_way.contains(&visit) {
            return untold(BaseUntold::Cycle);
        }
        // A class of a file read and indexed: one that is not is no file of the project
        // read to its end, never one outside it.
        let Some(index) = self.index_of(file) else {
            return untold(BaseUntold::Unsettled);
        };
        let Some(body) = index.base_body(at, module::kind(file)) else {
            return untold(BaseUntold::NotAClass);
        };
        self.on_way.insert(visit.clone());
        let mut reaches = Vec::with_capacity(body.bases.len());
        let mut pending = false;
        for base in &body.bases {
            match self.base(file, base, hops) {
                Walked::Pending => pending = true,
                Walked::Reached(reach) => reaches.push(reach),
            }
        }
        self.on_way.remove(&visit);
        if pending {
            return Walked::Pending;
        }
        let mut reach = combine(reaches);
        reach.adds |=
            body.not_tests || body.holds_class || body.makes || body.decorated || body.metaclass;
        reach.tests.extend(body.tests);
        reach.run_test |= body.run_test;
        (reach.switch, reach.hooks) = resolve(&body.own, reach.switch, reach.hooks);
        // What met the bound of steps depends on how deep the class was met: it is kept
        // for that depth alone, and a class that meets it nearer reads it again.
        if reach.deep {
            self.known_deep.insert(deep_node, reach.clone());
        } else {
            self.known.insert(node, reach.clone());
        }
        Walked::Reached(reach)
    }

    /// Where the name `name` of the module `module`, imported by the file at `from`,
    /// leads.
    fn find(&mut self, from: &RelPath, module: &ModuleRef, name: &[String], hops: usize) -> Walked {
        if hops > MAX_BASE_HOPS {
            return too_deep();
        }
        match self.locate(from, module) {
            Locating::Pending => Walked::Pending,
            Locating::Untold(why) => untold(why),
            Locating::File(path) => self.look_up(&path, name, hops),
        }
    }

    /// Where the name `name`, on the module level of the file at `file`, leads.
    fn look_up(&mut self, file: &RelPath, name: &[String], hops: usize) -> Walked {
        let visit = Visit::Name(file.clone(), name.to_vec());
        if self.on_way.contains(&visit) {
            return untold(BaseUntold::Cycle);
        }
        // Located as a file read and indexed: one that is not is no file of the project
        // read to its end, never one outside it.
        let Some(index) = self.index_of(file) else {
            return untold(BaseUntold::Unsettled);
        };
        let named = index.name_ref(name, module::kind(file));
        self.on_way.insert(visit.clone());
        let walked = self.base(file, &named, hops);
        self.on_way.remove(&visit);
        // A module that hands the name on runs its own statements at import: what may
        // set a class there (`Base.__test__ = True` in an `__init__.py`) may set the
        // class it hands on.
        match walked {
            Walked::Reached(mut reach) if index.sets() => {
                let sets = OwnSwitch {
                    may_set: true,
                    ..OwnSwitch::default()
                };
                (reach.switch, reach.hooks) = resolve(&sets, reach.switch, reach.hooks);
                Walked::Reached(reach)
            }
            walked @ (Walked::Pending | Walked::Reached(_)) => walked,
        }
    }

    /// The file the module `module`, imported by the file at `from`, is read from.
    fn locate(&mut self, from: &RelPath, module: &ModuleRef) -> Locating {
        let lineage = self.lineage;
        let basedir = if module.dots == 0 {
            match self.basedir() {
                None => return Locating::Pending,
                Some(Err(why)) => return Locating::Untold(why),
                Some(Ok(dir)) => dir,
            }
        } else {
            Dir::default()
        };
        let paths = match module::candidates(from, &basedir, module) {
            Ok(paths) => paths,
            Err(why) => return Locating::Untold(unlocated(why)),
        };
        let mut probes = Vec::with_capacity(paths.len());
        let mut missing = false;
        for path in paths {
            if path == lineage.path {
                probes.push((path, Probe::There));
            } else if let Some(got) = lineage.files.get(&path) {
                probes.push((path, got.probe()));
            } else {
                self.need(path);
                missing = true;
            }
        }
        if missing {
            return Locating::Pending;
        }
        match module::located(&probes) {
            Located::File(path) => match lineage.files.get(&path) {
                Some(Got::NotIndexed(why)) => Locating::Untold(BaseUntold::Unread {
                    why: why.clone(),
                    path,
                }),
                _ => Locating::File(path),
            },
            Located::Untold(why) => Locating::Untold(unlocated(why)),
        }
    }

    /// The basedir of the test file, once the `__init__.py` files it needs are read.
    fn basedir(&mut self) -> Option<Result<Dir, BaseUntold>> {
        if let Some(known) = &self.basedir {
            return Some(known.clone());
        }
        let lineage = self.lineage;
        let seen = |path: &RelPath| lineage.files.get(path).map(Got::probe);
        let told = match module::basedir(&lineage.path, seen) {
            Basedir::Found(dir) => Ok(dir),
            Basedir::Untold(why) => Err(unlocated(why)),
            Basedir::Ask(path) => {
                self.need(path);
                return None;
            }
        };
        self.basedir = Some(told.clone());
        Some(told)
    }

    /// The index of the file at `file`: the test file's, or a module's read.
    fn index_of(&self, file: &RelPath) -> Option<Arc<Index>> {
        if *file == self.lineage.path {
            return Some(Arc::clone(&self.lineage.index));
        }
        match self.lineage.files.get(file)? {
            Got::Indexed(index) => Some(Arc::clone(index)),
            Got::NotIndexed(_) | Got::NoFile | Got::Unread(_) | Got::PastBound(_) => None,
        }
    }

    /// A file not read yet that the pass needs.
    fn need(&mut self, path: RelPath) {
        if !self.needs.contains(&path) {
            self.needs.push(path);
        }
    }
}

#[cfg(test)]
#[path = "lineage_tests.rs"]
mod tests;
