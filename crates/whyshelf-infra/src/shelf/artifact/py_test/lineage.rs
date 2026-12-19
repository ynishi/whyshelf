//! The lineage of the classes of one test file: what is known of each class worth reading
//! ([`Index::traced`]), through the modules of the project its bases are imported from.
//! Pure and synchronous: it runs on the blocking thread, and it asks for the files it
//! needs ([`Step::Reads`]), which the one listing's reader reads within the bounds of the
//! walk; the reading and those bounds are not its own.
//!
//! ```text
//!   start(index of the test file) ─► the classes traced, each with its bases
//!     └─ a base ─► target: where its name leads, by the bindings held where it is read
//!          ├─ a module: the files it may be (module::candidates) ─► located ─► its index
//!          ├─ a name in it: what the module level may hold (Index::name_ref)
//!          └─ a class: its own bases, the same way, at most MAX_BASE_HOPS steps deep
//!     └─ what its bases are known to be, and what it holds itself ─► class::facts
//!   a pass that needs a file not read asks for every such file; with none, the facts
//! ```
//!
//! Each pass starts again from the classes traced, with every file read so far; it
//! asks only for files not read yet, so a walk that keeps asking asks for new files,
//! and its order of asking depends only on the test file and the files it reaches.
//!
//! Where a name leads is told in one place ([`target`]), for a base, a name an import
//! binds, a decorator and the classes a test holds (`held`): through the modules of the
//! project, the aliases and the calls on the way, to each thing it may be. A base is known
//! to be a class, as the statement that names it ran, so what is certainly none is dropped
//! on the way ([`Want::Class`]). A base that may be one of several things cannot be told.
//!
//! What is known of a class is made by `class::facts` alone, and which collector takes it
//! by `collect::collector`; here each question is only answered: which files, which
//! classes, in which order.
//!
//! The questions are walked in stages, in one walk: a stage only in a pass where the
//! stages before it need no file, so each asks for what it asks without those after it.
//! The first six share one count of paths, the seventh has its own ([`MAX_BESIDE_FETCHES`]),
//! and all share one count of bytes.
//!
//! | stage | what is asked | told by |
//! |---|---|---|
//! | 1 | the classes whose bases may change what they are | [`Index::traced`] |
//! | 2 | the classes of another name with no test of their own | [`Index::unnamed`] |
//! | 3 | the names the imports of the module level bind | [`Index::imports_traced`] |
//! | 4 | those the imports of the bodies of classes bind | [`Index::class_imports_traced`] |
//! | 5 | what the answers so far ask: a class or an import in the body of a class they enter, an import in the body of a base of a class of the plain collector | [`Index::asks`] |
//! | 6 | where the decorator of a test function leads | [`Index::asks`] |
//! | 7 | whether a file loaded beside the test file may set the `__test__` of a class or an import read as switched off | [`Index::asks`], `around::walk` |
//!
//! The fifth stage is walked again until nothing more is asked: the classes of the test
//! file and the imports of the bodies of the classes read are finite. A question still
//! open when a walk is given up is answered as not settled, and cannot be told.
//!
//! Each base of the test file that names a module and a name in it, followed for a
//! class of the first stage, is also kept alone ([`Lineages::of_base`]), by what it refers
//! to; and so is each name an import read binds. It is what an import is read by, as the
//! class pytest collects under the name it binds.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use whyshelf_core::domain::location::RelPath;
use whyshelf_core::domain::nonempty::NonEmptyVec;

use super::super::test_listing::{Fetched, Reached, ReadFault, Step, Unsettle, WalkBound};
use super::around::{self, Around, AroundWhy};
use super::class::{self, Base, ClassFacts, DefAt, Facts, Member, NestedAt, Unread};
use super::collect::Answers;
use super::index::{
    Asks, BaseRef, ClassAt, Decorator, Given, Index, IndexRead, ModuleRef, Point, Want, blend,
};
use super::lex::lex;
use super::module::{self, Basedir, Dir, Located, Probe, Unlocated};
use super::{MAX_BASE_HOPS, MAX_BESIDE_FETCHES, Reading, Untellable};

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
    #[error("a base is bound to no class, to a value not read, or to one of several things")]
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
    /// that is no file of the project.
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

/// A name of a module, by what it refers to: the module, and the name in it (its first
/// part, then the attributes after it).
type BaseKey = (ModuleRef, Vec<String>);

/// What a name of a module is known to be, read alone.
#[derive(Debug, Clone)]
pub(super) struct Alone {
    pub(super) facts: Arc<ClassFacts>,
    /// Whether no binding on the way that is certainly no class was dropped: else the
    /// name may hold no class.
    pub(super) sure: bool,
}

impl Alone {
    /// One not settled.
    fn unsettled() -> Self {
        Self {
            facts: unsettled(),
            sure: true,
        }
    }
}

/// A class whose reading did not settle.
fn unsettled() -> Arc<ClassFacts> {
    Arc::new(ClassFacts::Unread(Unread::of(BaseUntold::Unsettled)))
}

/// What is known of the classes of one test file, and of what they ask: each class read,
/// by where it is in the index of the file; each name of a module read alone; each import
/// in the body of a base; and what the decorators of each `def` asked leave of it. One not
/// asked has no answer.
#[derive(Debug, Clone, Default)]
pub(super) struct Lineages {
    classes: HashMap<ClassAt, Arc<ClassFacts>>,
    bases: HashMap<BaseKey, Alone>,
    nested: HashMap<(RelPath, ModuleRef, String), Alone>,
    defs: HashMap<DefAt, Member>,
    /// What the files loaded beside the test file come to: not read, until a class switched
    /// off asks it.
    around: Around,
    /// Whether a walk made it: then a question with no answer is one the walk could not
    /// answer, and before it, one not asked yet.
    walked: bool,
}

impl Lineages {
    /// What is known of the class at `at`, when it was read.
    pub(super) fn of(&self, at: ClassAt) -> Option<&Arc<ClassFacts>> {
        self.classes.get(&at)
    }

    /// What the name `name` of the module `module`, imported by the test file, is known
    /// to be: none when nothing read it.
    pub(super) fn of_base(&self, module: &ModuleRef, name: &[String]) -> Option<&Alone> {
        self.bases.get(&(module.clone(), name.to_vec()))
    }

    /// Whether what the decorators of the `def` at `at` leave of it was told.
    pub(super) fn has_def(&self, at: &DefAt) -> bool {
        self.defs.contains_key(at)
    }

    /// Whether what the import `at` binds was read.
    pub(super) fn has_nested(&self, at: &NestedAt) -> bool {
        self.nested.contains_key(&nested_key(at))
    }

    /// Nothing read but the files loaded beside the test file, which come to `around`.
    #[cfg(test)]
    pub(super) fn beside(around: Around) -> Self {
        Self {
            around,
            ..Self::default()
        }
    }

    /// No class read, and the name `name` of the module `module` known to be `facts`; no
    /// file loaded beside the test file sets a switch.
    #[cfg(test)]
    pub(super) fn of_one_base(module: ModuleRef, name: &str, facts: ClassFacts) -> Self {
        Self {
            bases: HashMap::from([(
                (module, vec![name.to_owned()]),
                Alone {
                    facts: Arc::new(facts),
                    sure: true,
                },
            )]),
            ..Self::beside(Around::Quiet)
        }
    }

    /// No name read alone, and the class at `at` known to be `facts`; no file loaded beside
    /// the test file sets a switch.
    #[cfg(test)]
    pub(super) fn of_one_class(at: ClassAt, facts: ClassFacts) -> Self {
        Self {
            classes: HashMap::from([(at, Arc::new(facts))]),
            ..Self::beside(Around::Quiet)
        }
    }
}

/// What an import in the body of a base is kept by: the same module and name written in
/// the same file are one.
fn nested_key(at: &NestedAt) -> (RelPath, ModuleRef, String) {
    (at.file.clone(), at.module.clone(), at.name.clone())
}

impl Answers for Lineages {
    /// With no walk made, a `def` whose decorator is followed counts as a test: it is
    /// found, and then read ([`Index::follows_a_decorator`]).
    fn member(&self, member: &Member) -> Member {
        match member {
            Member::Under(at) => match self.defs.get(at) {
                Some(told) => told.clone(),
                None if self.walked => Member::MayNotRun,
                None => Member::Test,
            },
            Member::Test
            | Member::MayNotRun
            | Member::NotCallable
            | Member::Class
            | Member::Fixture => member.clone(),
        }
    }

    fn nested(&self, at: &NestedAt) -> Option<&ClassFacts> {
        self.nested.get(&nested_key(at)).map(|alone| &*alone.facts)
    }

    fn around(&self) -> &Around {
        &self.around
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

/// A walk of the classes of one test file, pending: the test file and its index, the
/// version of the interpretation it is read under, the classes traced by stage, the names
/// its imports bind, and every file read so far. The stages after these are told by the
/// answers (the table of the module).
#[derive(Debug)]
pub(super) struct Lineage {
    path: RelPath,
    index: Arc<Index>,
    reading: Reading,
    stages: [Stage; 2],
    imports: Vec<(ModuleRef, String)>,
    class_imports: Vec<(ModuleRef, String)>,
    files: HashMap<RelPath, Got>,
    /// Whether the files it waits for are those of the seventh stage.
    beside: bool,
}

/// The walk of the classes of the test file at `path`, indexed as `index`, and of what
/// they ask, read as `reading`: what is known of them, or the files it needs read first. A
/// file that asks nothing needs none.
pub(super) fn start(index: Arc<Index>, path: &RelPath, reading: Reading) -> Step<Lineage> {
    let stages = [index.traced(), index.unnamed()];
    let imports = index.imports_traced();
    let class_imports = index.class_imports_traced();
    Lineage {
        path: path.clone(),
        index,
        reading,
        stages,
        imports,
        class_imports,
        files: HashMap::new(),
        beside: false,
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

    /// One pass: the files it needs, or what is known.
    fn step(mut self) -> Step<Lineage> {
        let passed = Pass::new(&self).run();
        self.beside = passed.beside;
        match NonEmptyVec::from_vec(passed.needs) {
            Ok(paths) => Step::Reads {
                paths,
                pending: self,
            },
            Err(_) => Step::Done(passed.told),
        }
    }

    /// What the path came to, as the judgement of a module needs it; none when it is not
    /// read yet.
    fn probe(&self, path: &RelPath) -> Option<Probe> {
        if *path == self.path {
            return Some(Probe::There);
        }
        self.files.get(path).map(Got::probe)
    }

    /// The index of the file at `path`: the test file's, or a module's read; or why it is
    /// no module read here.
    fn indexed(&self, path: &RelPath) -> IndexRead {
        if *path == self.path {
            return Some(Ok(Arc::clone(&self.index)));
        }
        Some(match self.files.get(path)? {
            Got::Indexed(index) => Ok(Arc::clone(index)),
            Got::NotIndexed(why) => Err(BaseUntold::Unread {
                path: path.clone(),
                why: why.clone(),
            }),
            // Located as a file there: never taken.
            Got::NoFile | Got::Unread(_) | Got::PastBound(_) => Err(BaseUntold::Unsettled),
        })
    }
}

impl Unsettle for Lineage {
    type Answer = Lineages;

    /// Each question of a pass that needs a file not read is answered as not settled, the
    /// questions such answers open among them: none of them reads as a class with no
    /// base, or a name that is nothing. The others keep their answers, and a base of a
    /// class whose walk needs a file not read is not kept alone.
    fn unsettled(self) -> Lineages {
        let mut told = Pass::new(&self).run().told;
        for (at, _) in self.stages.iter().flatten() {
            told.classes.entry(*at).or_insert_with(unsettled);
        }
        for (module, name) in self.imports.iter().chain(&self.class_imports) {
            told.bases
                .entry((module.clone(), vec![name.clone()]))
                .or_insert_with(Alone::unsettled);
        }
        loop {
            let asks = self.index.asks(&told, self.reading);
            if asks.is_empty() {
                return told;
            }
            for at in asks.classes {
                told.classes.insert(at, unsettled());
            }
            for (module, name) in asks.imports {
                told.bases.insert((module, vec![name]), Alone::unsettled());
            }
            for at in &asks.nested {
                told.nested.insert(nested_key(at), Alone::unsettled());
            }
            for at in asks.defs {
                told.defs.insert(at, Member::MayNotRun);
            }
            if asks.around {
                told.around = Around::May(AroundWhy::Unsettled);
            }
        }
    }

    /// The seventh stage has a count of its own, so that what the stages before it asked
    /// for never leaves a file beside the test file unread.
    fn own_fetches(&self) -> Option<usize> {
        self.beside.then_some(MAX_BESIDE_FETCHES)
    }
}

/// What a name leads to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Target {
    /// A class of the project: its file, and where it is in its index.
    Class { file: RelPath, at: ClassAt },
    /// A trusted base of `unittest`, by its name (`unittest.TestCase`).
    Trusted(&'static str),
    /// `object`.
    Object,
    /// A `def` of the module level of a file of the project, by its place among the units
    /// of that level.
    Def { file: RelPath, unit: usize },
    /// A name of a module that is no file of the project: the module's names, then the
    /// name.
    Outside(Vec<String>),
    /// What a call of a name of such a module, or of a builtin, made; only for a name read
    /// as a value.
    MadeOutside,
    /// It cannot be told, and why.
    Unread(Unread),
}

impl Target {
    /// Whether it is a thing of a module that is no file of the project, or of a builtin,
    /// or what a call of one made. A name read as a value that nothing binds is a
    /// builtin's.
    fn is_outside(&self) -> bool {
        match self {
            Self::Trusted(_) | Self::Object | Self::Outside(_) | Self::MadeOutside => true,
            Self::Class { .. } | Self::Def { .. } => false,
            Self::Unread(unread) => {
                matches!(unread.why, BaseUntold::Unbound | BaseUntold::NotInProject)
            }
        }
    }

    /// Whether it is `functools.cached_property`, which makes no callable.
    fn is_cached_property(&self) -> bool {
        matches!(self, Self::Outside(names) if names.as_slice() == ["functools", "cached_property"])
    }
}

/// One thing a name may lead to, with how it is reached.
#[derive(Debug, Clone)]
pub(super) struct Ending {
    pub(super) to: Target,
    /// Whether a module on the way may set it: one that hands the name on, or holds it,
    /// and runs statements of its own at import.
    pub(super) sets: bool,
    /// The steps it took, from the class traced.
    hops: usize,
}

/// Each thing a name may lead to, once each, in the order of the bindings; never none.
#[derive(Debug, Clone)]
pub(super) struct Led {
    pub(super) to: Vec<Ending>,
    /// Whether no binding on the way that is certainly no such thing was dropped.
    pub(super) sure: bool,
}

impl Led {
    fn one(to: Target, hops: usize) -> Self {
        Self {
            to: vec![Ending {
                to,
                sets: false,
                hops,
            }],
            sure: true,
        }
    }

    fn untold(why: BaseUntold, hops: usize) -> Self {
        Self::one(Target::Unread(Unread::of(why)), hops)
    }

    /// The things of either, each once: the same thing reached twice is one.
    fn join(&mut self, other: Self) {
        self.sure &= other.sure;
        for ending in other.to {
            match self.to.iter_mut().find(|one| one.to == ending.to) {
                Some(same) => {
                    same.sets |= ending.sets;
                    same.hops = same.hops.min(ending.hops);
                }
                None => self.to.push(ending),
            }
        }
    }
}

/// Where `base`, written in the file at `file`, leads, read as `want`, for the test file at
/// `test` (whose basedir an absolute module is looked for under), `hops` steps from where
/// the walk starts; or the files it needs read first. The one place that follows a name:
/// by the bindings the module level of each file may hold where the name is read
/// ([`Index::name_ref`]), through aliases, calls and the files a module may be
/// (`module::located`), at most [`MAX_BASE_HOPS`] steps. `probe` tells what each path read
/// came to, none for one not read yet (the test file is there); `index` gives the index of
/// a file there, or why it is no module read here.
pub(super) fn target(
    test: &RelPath,
    file: &RelPath,
    base: &BaseRef,
    want: Want,
    hops: usize,
    probe: &dyn Fn(&RelPath) -> Option<Probe>,
    index: &dyn Fn(&RelPath) -> IndexRead,
) -> Result<Led, Vec<RelPath>> {
    let mut follow = Follow {
        test,
        probe,
        index,
        needs: Vec::new(),
        on_way: HashSet::new(),
        known: HashMap::new(),
    };
    match follow.base(file, base, want, hops) {
        Some(led) => Ok(led),
        None => Err(follow.needs),
    }
}

/// A name read on the module level of a file: the file, the name, the point it is read
/// at, and what it is read as.
type Named = (RelPath, Vec<String>, Point, Want);

/// The following of one name ([`target`]). A step gives none when it needs a file not
/// read yet, kept in `needs`.
struct Follow<'f> {
    test: &'f RelPath,
    probe: &'f dyn Fn(&RelPath) -> Option<Probe>,
    index: &'f dyn Fn(&RelPath) -> IndexRead,
    needs: Vec<RelPath>,
    /// The names on the way of the one followed.
    on_way: HashSet<Named>,
    /// Where each name read leads, by the steps it was met at: so each is followed once
    /// for a depth, however many bindings lead to it.
    known: HashMap<(Named, usize), Led>,
}

impl Follow<'_> {
    /// Where `base`, written in the file at `file`, leads.
    fn base(&mut self, file: &RelPath, base: &BaseRef, want: Want, hops: usize) -> Option<Led> {
        Some(match base {
            BaseRef::Trusted(name) => Led::one(Target::Trusted(name), hops),
            BaseRef::Inert => Led::one(Target::Object, hops),
            BaseRef::Here(at) => Led::one(
                Target::Class {
                    file: file.clone(),
                    at: *at,
                },
                hops,
            ),
            BaseRef::Def { unit, .. } => Led::one(
                Target::Def {
                    file: file.clone(),
                    unit: *unit,
                },
                hops,
            ),
            BaseRef::Untraceable(why) => Led::untold(why.clone(), hops),
            BaseRef::There { module, name } => {
                return self.there(file, module, name, want, hops + 1);
            }
            BaseRef::Alias { names, at } => {
                return self.named(file, names, *at, want, hops + 1);
            }
            BaseRef::Called { head, at, why } => {
                return self.called(file, head, *at, why, want, hops + 1);
            }
            BaseRef::OneOf { of, sure } => {
                let mut led = Led {
                    to: Vec::new(),
                    sure: *sure,
                };
                let mut pending = false;
                for one in of {
                    match self.base(file, one, want, hops) {
                        Some(one) => led.join(one),
                        None => pending = true,
                    }
                }
                if pending {
                    return None;
                }
                led
            }
        })
    }

    /// What one call of `head`, written at `at` in the file at `file`, is. As a class: it
    /// is made by a thing of the project (what another call made counts as one), or, as a
    /// call of a thing outside it or of a builtin, read as before, for `why`. As a value:
    /// made outside the project where all `head` may be is of a library or a builtin, but
    /// one that makes a property, which is no callable; else a value not read.
    fn called(
        &mut self,
        file: &RelPath,
        head: &[String],
        at: Point,
        why: &BaseUntold,
        want: Want,
        hops: usize,
    ) -> Option<Led> {
        let led = self.named(file, head, at, Want::Value, hops)?;
        Some(match want {
            Want::Class => {
                let made = led
                    .to
                    .iter()
                    .any(|ending| ending.to == Target::MadeOutside || !ending.to.is_outside());
                Led::one(
                    Target::Unread(Unread {
                        made,
                        ..Unread::of(why.clone())
                    }),
                    hops,
                )
            }
            Want::Value => {
                let outside = head != ["property"]
                    && led
                        .to
                        .iter()
                        .all(|ending| ending.to.is_outside() && !ending.to.is_cached_property());
                if outside {
                    Led::one(Target::MadeOutside, hops)
                } else {
                    Led::untold(why.clone(), hops)
                }
            }
        })
    }

    /// Where the name `name` of the module `module`, imported by the file at `from`,
    /// leads.
    fn there(
        &mut self,
        from: &RelPath,
        module: &ModuleRef,
        name: &[String],
        want: Want,
        hops: usize,
    ) -> Option<Led> {
        let written = || -> Vec<String> { module.names.iter().chain(name).cloned().collect() };
        if want == Want::Value && module.is_test_library() {
            return Some(Led::one(Target::Outside(written()), hops));
        }
        if hops > MAX_BASE_HOPS {
            return Some(Led::untold(
                BaseUntold::TooDeep { max: MAX_BASE_HOPS },
                hops,
            ));
        }
        let basedir = if module.dots == 0 {
            match module::basedir(self.test, self.probe) {
                Basedir::Found(dir) => dir,
                Basedir::Ask(path) => {
                    self.need(path);
                    return None;
                }
                Basedir::Untold(why) => return Some(Led::untold(unlocated(why), hops)),
            }
        } else {
            Dir::default()
        };
        let paths = match module::candidates(from, &basedir, module) {
            Ok(paths) => paths,
            Err(why) => return Some(Led::untold(unlocated(why), hops)),
        };
        let mut probes = Vec::with_capacity(paths.len());
        let mut missing = false;
        for path in paths {
            match (self.probe)(&path) {
                Some(seen) => probes.push((path, seen)),
                None => {
                    self.need(path);
                    missing = true;
                }
            }
        }
        if missing {
            return None;
        }
        let found = match module::located(&probes) {
            Located::File(path) => path,
            Located::Untold(Unlocated::NotInProject) => {
                return Some(Led::one(Target::Outside(written()), hops));
            }
            Located::Untold(why) => return Some(Led::untold(unlocated(why), hops)),
        };
        let sets = match (self.index)(&found) {
            Some(Ok(index)) => index.sets(),
            Some(Err(why)) => return Some(Led::untold(why, hops)),
            None => {
                self.need(found);
                return None;
            }
        };
        let mut led = self.named(&found, name, Point::End, want, hops)?;
        for ending in &mut led.to {
            ending.sets |= sets;
        }
        Some(led)
    }

    /// Where the name `names`, read at `at` on the module level of the file at `file`,
    /// leads.
    fn named(
        &mut self,
        file: &RelPath,
        names: &[String],
        at: Point,
        want: Want,
        hops: usize,
    ) -> Option<Led> {
        if hops > MAX_BASE_HOPS {
            return Some(Led::untold(
                BaseUntold::TooDeep { max: MAX_BASE_HOPS },
                hops,
            ));
        }
        let named: Named = (file.clone(), names.to_vec(), at, want);
        let met = (named, hops);
        if let Some(led) = self.known.get(&met) {
            return Some(led.clone());
        }
        if self.on_way.contains(&met.0) {
            return Some(Led::untold(BaseUntold::Cycle, hops));
        }
        let index = match (self.index)(file) {
            Some(Ok(index)) => index,
            Some(Err(why)) => return Some(Led::untold(why, hops)),
            None => {
                self.need(file.clone());
                return None;
            }
        };
        let base = index.name_ref(names, module::kind(file), at, want);
        self.on_way.insert(met.0.clone());
        let led = self.base(file, &base, want, hops);
        self.on_way.remove(&met.0);
        let led = led?;
        self.known.insert(met, led.clone());
        Some(led)
    }

    /// A file not read yet that the name needs.
    fn need(&mut self, path: RelPath) {
        if !self.needs.contains(&path) {
            self.needs.push(path);
        }
    }
}

/// Where a base of a class on the way of a test leads, for the holding walk of py-test
/// (`held`), which holds the classes a class is built on: [`target`], told of one thing.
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

/// Where the base `base`, written in the file at `file`, leads, for the test file at
/// `test`: as [`target`] follows it, where it is one thing; one that may be several cannot
/// be told.
pub(super) fn base_step(
    test: &RelPath,
    file: &RelPath,
    base: &BaseRef,
    probe: &dyn Fn(&RelPath) -> Option<Probe>,
    index: &dyn Fn(&RelPath) -> IndexRead,
) -> BaseStep {
    let led = match target(test, file, base, Want::Class, 0, probe, index) {
        Ok(led) => led,
        Err(needs) => return BaseStep::Reads(needs),
    };
    let mut endings = led.to.into_iter();
    let (Some(ending), None) = (endings.next(), endings.next()) else {
        return BaseStep::Untold(BaseUntold::NotAClass);
    };
    match ending.to {
        Target::Class { file, at } => BaseStep::Class { file, at },
        Target::Trusted(name) => BaseStep::Trusted(name),
        Target::Object => BaseStep::Inert,
        Target::Outside(names) => BaseStep::Outside(names),
        // Neither is read as a class.
        Target::Def { .. } | Target::MadeOutside => BaseStep::Untold(BaseUntold::NotAClass),
        Target::Unread(unread) => BaseStep::Untold(unread.why),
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

/// What one pass came to: the files not read yet it needs, and what it told; a question
/// that needs such a file has no answer.
struct Passed {
    needs: Vec<RelPath>,
    /// Whether the files needed are those of the seventh stage.
    beside: bool,
    told: Lineages,
}

/// A class or a base read: what is known of it, and whether the bound of steps was met on
/// the way (what then depends on how deep it was met, so it is kept for that depth alone).
#[derive(Clone)]
struct Walked {
    facts: Arc<ClassFacts>,
    deep: bool,
}

impl Walked {
    /// A base not read to its end, for `why`.
    fn untold(why: BaseUntold) -> Self {
        Self {
            deep: matches!(why, BaseUntold::TooDeep { .. }),
            facts: Arc::new(ClassFacts::Unread(Unread::of(why))),
        }
    }
}

/// One pass over what is asked, with the files read so far.
struct Pass<'l> {
    lineage: &'l Lineage,
    /// The files not read yet that the pass needs, in the order it met them.
    needs: Vec<RelPath>,
    /// Whether those are of the seventh stage: it is walked only where no other needs one.
    beside: bool,
    /// Each class read as a base, by its file and its place.
    known: HashMap<(RelPath, ClassAt), Walked>,
    /// Each class read as a base that met the bound of steps, by its file, its place and
    /// the steps it was met at.
    known_deep: HashMap<(RelPath, ClassAt, usize), Walked>,
    /// The classes on the way of the base followed.
    on_way: HashSet<(RelPath, ClassAt)>,
    told: Lineages,
}

impl<'l> Pass<'l> {
    fn new(lineage: &'l Lineage) -> Self {
        Self {
            lineage,
            needs: Vec::new(),
            beside: false,
            known: HashMap::new(),
            known_deep: HashMap::new(),
            on_way: HashSet::new(),
            told: Lineages {
                walked: true,
                ..Lineages::default()
            },
        }
    }

    /// The files needed, and each answer that needs none of them. The stages are walked in
    /// their order, and a stage only when the stages before it need no file in this pass.
    /// They share what is read and known, so a stage walked later never changes what an
    /// earlier one came to.
    fn run(mut self) -> Passed {
        let lineage = self.lineage;
        for (nth, stage) in lineage.stages.iter().enumerate() {
            if !self.needs.is_empty() {
                break;
            }
            for (at, _) in stage {
                self.tested(*at, nth == 0);
            }
        }
        for names in [&lineage.imports, &lineage.class_imports] {
            if !self.needs.is_empty() {
                break;
            }
            for (module, name) in names {
                self.import(module, name);
            }
        }
        // What the answers ask, until they ask nothing more: each round that needs no file
        // answers every question of it.
        while self.needs.is_empty() {
            let asks = lineage.index.asks(&self.told, lineage.reading);
            if asks.is_empty() {
                break;
            }
            self.answer(&asks);
        }
        Passed {
            needs: self.needs,
            beside: self.beside,
            told: self.told,
        }
    }

    /// Answers each question of `asks`: the decorators only where nothing is asked before
    /// them, and the files loaded beside the test file only where nothing else is.
    fn answer(&mut self, asks: &Asks) {
        if asks.is_around_only() {
            let lineage = self.lineage;
            match around::walk(
                &lineage.path,
                &|path: &RelPath| lineage.probe(path),
                &|path: &RelPath| lineage.indexed(path),
            ) {
                Ok(around) => self.told.around = around,
                Err(needs) => {
                    self.beside = true;
                    self.need(needs);
                }
            }
            return;
        }
        for at in &asks.classes {
            self.tested(*at, false);
        }
        for (module, name) in &asks.imports {
            self.import(module, name);
        }
        for at in &asks.nested {
            let base = BaseRef::There {
                module: at.module.clone(),
                name: vec![at.name.clone()],
            };
            if let Some((walked, sure)) = self.base(&at.file, &base, 0) {
                self.told.nested.insert(
                    nested_key(at),
                    Alone {
                        facts: walked.facts,
                        sure,
                    },
                );
            }
        }
        if asks.is_defs_only() {
            for at in &asks.defs {
                if let Some(told) = self.decorated(at) {
                    self.told.defs.insert(at.clone(), told);
                }
            }
        }
    }

    /// Reads the class at `at` of the test file; `keeps` when each of its bases that names
    /// a module and a name in it is kept alone too.
    fn tested(&mut self, at: ClassAt, keeps: bool) {
        let lineage = self.lineage;
        let Some(own) = lineage
            .index
            .own_facts(at, module::ModuleKind::Module, None)
        else {
            self.told.classes.insert(at, unsettled());
            return;
        };
        let mut read: Vec<(Walked, bool)> = Vec::with_capacity(own.bases.len());
        let mut pending = false;
        for base in &own.bases {
            let Some((walked, sure)) = self.base(&lineage.path, base, 0) else {
                pending = true;
                continue;
            };
            if keeps && let BaseRef::There { module, name } = base {
                self.told
                    .bases
                    .entry((module.clone(), name.clone()))
                    .or_insert_with(|| Alone {
                        facts: Arc::clone(&walked.facts),
                        sure,
                    });
            }
            read.push((walked, !base.is_untrusted()));
        }
        if pending {
            return;
        }
        let bases: Vec<Base<'_>> = read
            .iter()
            .map(|(walked, apart)| Base {
                facts: &walked.facts,
                apart: *apart,
            })
            .collect();
        self.told
            .classes
            .insert(at, Arc::new(class::facts(&own, &bases)));
    }

    /// Reads the name `name` of the module `module`, imported by the test file, alone,
    /// unless it is read already.
    fn import(&mut self, module: &ModuleRef, name: &str) {
        let key = (module.clone(), vec![name.to_owned()]);
        if self.told.bases.contains_key(&key) {
            return;
        }
        let base = BaseRef::There {
            module: module.clone(),
            name: key.1.clone(),
        };
        let lineage = self.lineage;
        if let Some((walked, sure)) = self.base(&lineage.path, &base, 0) {
            self.told.bases.insert(
                key,
                Alone {
                    facts: walked.facts,
                    sure,
                },
            );
        }
    }

    /// Where `base`, written in the file at `file` and read as `want`, leads; none when it
    /// needs a file not read.
    fn led(&mut self, file: &RelPath, base: &BaseRef, want: Want, hops: usize) -> Option<Led> {
        let lineage = self.lineage;
        match target(
            &lineage.path,
            file,
            base,
            want,
            hops,
            &|path: &RelPath| lineage.probe(path),
            &|path: &RelPath| lineage.indexed(path),
        ) {
            Ok(led) => Some(led),
            Err(needs) => {
                self.need(needs);
                None
            }
        }
    }

    /// Files not read yet that the pass needs, each kept once.
    fn need(&mut self, paths: Vec<RelPath>) {
        for path in paths {
            if !self.needs.contains(&path) {
                self.needs.push(path);
            }
        }
    }

    /// What is known of the base `base` of a class of the file at `file`, `hops` steps
    /// from the class traced, and whether it is certainly a class; none when it needs a
    /// file not read.
    fn base(&mut self, file: &RelPath, base: &BaseRef, hops: usize) -> Option<(Walked, bool)> {
        let led = self.led(file, base, Want::Class, hops)?;
        let mut read: Vec<Walked> = Vec::with_capacity(led.to.len());
        let mut pending = false;
        for ending in led.to {
            let mut walked = match ending.to {
                Target::Class { file, at } => match self.class(&file, at, ending.hops + 1) {
                    Some(walked) => walked,
                    None => {
                        pending = true;
                        continue;
                    }
                },
                Target::Trusted(_) => Walked {
                    facts: Arc::new(ClassFacts::Read(Facts::trusted())),
                    deep: false,
                },
                Target::Object => Walked {
                    facts: Arc::new(ClassFacts::Read(Facts::object())),
                    deep: false,
                },
                Target::Outside(_) => Walked {
                    facts: Arc::new(ClassFacts::Read(Facts::outside())),
                    deep: false,
                },
                // Neither is read as a class.
                Target::Def { .. } | Target::MadeOutside => Walked::untold(BaseUntold::NotAClass),
                Target::Unread(unread) => Walked {
                    deep: matches!(unread.why, BaseUntold::TooDeep { .. }),
                    facts: Arc::new(ClassFacts::Unread(unread)),
                },
            };
            if ending.sets {
                walked.facts = Arc::new((*walked.facts).clone().set_on_the_way());
            }
            read.push(walked);
        }
        if pending {
            return None;
        }
        let walked = match read.as_slice() {
            [one] => one.clone(),
            several => Walked {
                deep: several.iter().any(|one| one.deep),
                facts: Arc::new(ClassFacts::one_of(
                    &several.iter().map(|one| &*one.facts).collect::<Vec<_>>(),
                )),
            },
        };
        Some((walked, led.sure))
    }

    /// What is known of the class at `at` of the file at `file`, read as a base, `hops`
    /// steps from the class traced: its own bases, and what it holds itself.
    fn class(&mut self, file: &RelPath, at: ClassAt, hops: usize) -> Option<Walked> {
        if hops > MAX_BASE_HOPS {
            return Some(Walked::untold(BaseUntold::TooDeep { max: MAX_BASE_HOPS }));
        }
        let node = (file.clone(), at);
        let deep_node = (file.clone(), at, hops);
        if let Some(walked) = self
            .known
            .get(&node)
            .or_else(|| self.known_deep.get(&deep_node))
        {
            return Some(walked.clone());
        }
        if self.on_way.contains(&node) {
            return Some(Walked::untold(BaseUntold::Cycle));
        }
        // A class of a file read and indexed: one that is not is no file of the project
        // read to its end, never one outside it.
        let lineage = self.lineage;
        let index = match lineage.indexed(file) {
            Some(Ok(index)) => index,
            Some(Err(why)) => return Some(Walked::untold(why)),
            None => return Some(Walked::untold(BaseUntold::Unsettled)),
        };
        let of = (*file != lineage.path).then_some(file);
        let Some(own) = index.own_facts(at, module::kind(file), of) else {
            return Some(Walked::untold(BaseUntold::NotAClass));
        };
        self.on_way.insert(node.clone());
        let mut read = Vec::with_capacity(own.bases.len());
        let mut pending = false;
        for base in &own.bases {
            match self.base(file, base, hops) {
                Some((walked, _)) => read.push(walked),
                None => pending = true,
            }
        }
        self.on_way.remove(&node);
        if pending {
            return None;
        }
        let bases: Vec<Base<'_>> = read
            .iter()
            .map(|walked| Base {
                facts: &walked.facts,
                apart: false,
            })
            .collect();
        let walked = Walked {
            facts: Arc::new(class::facts(&own, &bases).handed_on(&own, file)),
            deep: read.iter().any(|walked| walked.deep),
        };
        // What met the bound of steps depends on how deep the class was met: it is kept
        // for that depth alone, and a class that meets it nearer reads it again.
        if walked.deep {
            self.known_deep.insert(deep_node, walked.clone());
        } else {
            self.known.insert(node, walked.clone());
        }
        Some(walked)
    }

    /// What the decorators of the `def` at `at` leave of it; none when one needs a file
    /// not read.
    fn decorated(&mut self, at: &DefAt) -> Option<Member> {
        let lineage = self.lineage;
        let file = at.file.as_ref().unwrap_or(&lineage.path);
        let Some(Ok(index)) = lineage.indexed(file) else {
            return Some(Member::MayNotRun);
        };
        let mut told = Vec::new();
        let mut pending = false;
        for (decorator, place) in index.decorators(at.level, at.unit) {
            if let Some(member) = index.judged(at.level, decorator, place) {
                told.push(member);
                continue;
            }
            let Decorator::Named { names, called, .. } = decorator else {
                told.push(Member::MayNotRun);
                continue;
            };
            let base = index.name_ref(names, module::kind(file), Point::Before(place), Want::Value);
            let Some(led) = self.led(file, &base, Want::Value, 0) else {
                pending = true;
                continue;
            };
            let each: Vec<Member> = led
                .to
                .iter()
                .map(|ending| self.left_by(&ending.to, *called))
                .collect();
            told.push(Member::one_of(&each));
        }
        if pending { None } else { Some(blend(&told)) }
    }

    /// What the decorator `to`, written with `(…)` when `called`, leaves of a function.
    fn left_by(&self, to: &Target, called: bool) -> Member {
        match to {
            to if to.is_cached_property() => Member::NotCallable,
            // What a library does is not read: as before.
            Target::Outside(_) | Target::MadeOutside | Target::Trusted(_) | Target::Object => {
                Member::Test
            }
            Target::Def { file, unit } => {
                let given = match self.lineage.indexed(file) {
                    Some(Ok(index)) => index.returned(*unit).map(|returned| {
                        if called {
                            returned.called
                        } else {
                            returned.bare
                        }
                    }),
                    Some(Err(_)) | None => None,
                };
                match given {
                    Some(Given::Function) => Member::Test,
                    Some(Given::Unsettled) | None => Member::MayNotRun,
                }
            }
            Target::Class { .. } => Member::MayNotRun,
            Target::Unread(unread) => match unread.why {
                BaseUntold::Unbound | BaseUntold::NotInProject => Member::Test,
                _ => Member::MayNotRun,
            },
        }
    }
}

#[cfg(test)]
#[path = "lineage_tests.rs"]
mod tests;
