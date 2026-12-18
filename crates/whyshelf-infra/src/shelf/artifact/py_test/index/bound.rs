//! The bindings of the names of each level, and the kind of each binding: the owner of
//! which bindings a level holds under a name, and of what kind each is.
//!
//! A level keeps every binding of each name bound on it, in the order of the file, and
//! the first `from … import *` on it ([`BoundNames`]). The scan writes them; nothing
//! outside this module reads that table. Every reader in the index reads the bindings
//! of a name through the one entry, [`Index::bindings`], which gives them as one value
//! ([`Bindings`]), and each reading of them is a method of that value. What kind a
//! binding is ([`BoundAs`]) is read only through its questions; code outside this
//! module cannot match a kind. The readers are listed in the module doc of the index.

use std::collections::HashMap;

use super::{Binding, ClassAt, Index, Maker, ModuleRef};

/// One binding of a name on a level: what binds it, the statement, and whether it is a
/// statement of the level itself, outside every compound block.
#[derive(Debug, Clone)]
pub(super) struct Bound {
    pub(super) what: BoundAs,
    pub(super) at: Maker,
    pub(super) direct: bool,
}

/// What binds a name: by `class`, by `from module import name`, by `import`, or
/// otherwise (`def`, an assignment, a target, a walrus, `del`).
///
/// The kind is private to this module. The scan makes one with a constructor
/// ([`BoundAs::of_class`], [`BoundAs::of_import`], [`BoundAs::of_module`],
/// [`BoundAs::other`]); every reader asks it only the questions below. Each of them
/// but [`is_import`] is one `match` over every kind with no wildcard; [`is_import`] is
/// built from two of them ([`imported`] or [`module`]). So a new kind is a compile error
/// at each `match`, here, and its answer there is its answer for every reader.
///
/// | kind | [`imported`] | [`class`] | [`module`] | [`is_import`] | [`for_base`] |
/// |---|---|---|---|---|---|
/// | `class` | none | its slot | none | no | [`Binding::Class`] |
/// | `from m import n` | `(m, n)` | none | none | yes | [`Binding::Imported`] |
/// | `import m` | none | none | `m` | yes | [`Binding::Module`] |
/// | otherwise | none | none | none | no | [`Binding::Other`] |
///
/// The questions ([`imported`], [`class`], [`module`]) and the reading of a binding
/// alone as a base ([`for_base`]) each tell, apart, whether a binding is a class, an
/// import or a module: they must agree. The test
/// `each_kind_of_a_binding_answers_each_question` pins them together, row by row.
///
/// [`imported`]: BoundAs::imported
/// [`class`]: BoundAs::class
/// [`module`]: BoundAs::module
/// [`is_import`]: BoundAs::is_import
/// [`for_base`]: BoundAs::for_base
#[derive(Debug, Clone)]
pub(super) struct BoundAs(Kind);

/// The kinds of [`BoundAs`], read only here.
#[derive(Debug, Clone)]
enum Kind {
    /// `class`: the slot of the class on the level.
    Class(usize),
    /// `from module import name`.
    Imported { module: ModuleRef, name: String },
    /// `import`: the module the name stands for.
    Module(ModuleRef),
    /// Anything else.
    Other,
}

impl BoundAs {
    /// A binding by `class`, the class at `slot` of its level.
    pub(super) fn of_class(slot: usize) -> Self {
        Self(Kind::Class(slot))
    }

    /// A binding by `from module import name [as local]`.
    pub(super) fn of_import(module: ModuleRef, name: String) -> Self {
        Self(Kind::Imported { module, name })
    }

    /// A binding by `import`, of the module the name stands for.
    pub(super) fn of_module(module: ModuleRef) -> Self {
        Self(Kind::Module(module))
    }

    /// A binding otherwise than by `class` or an import.
    pub(super) fn other() -> Self {
        Self(Kind::Other)
    }

    /// Whether it is a binding by `from module import name`: the module and the name.
    pub(super) fn imported(&self) -> Option<(&ModuleRef, &str)> {
        match &self.0 {
            Kind::Imported { module, name } => Some((module, name.as_str())),
            Kind::Class(_) | Kind::Module(_) | Kind::Other => None,
        }
    }

    /// Whether it is a binding by `class`: the slot of the class on its level.
    pub(super) fn class(&self) -> Option<usize> {
        match &self.0 {
            Kind::Class(slot) => Some(*slot),
            Kind::Imported { .. } | Kind::Module(_) | Kind::Other => None,
        }
    }

    /// Whether it is a binding by `import`: the module the name stands for.
    pub(super) fn module(&self) -> Option<&ModuleRef> {
        match &self.0 {
            Kind::Module(module) => Some(module),
            Kind::Class(_) | Kind::Imported { .. } | Kind::Other => None,
        }
    }

    /// Whether it is a binding by an import of either form: [`BoundAs::imported`] or
    /// [`BoundAs::module`].
    pub(super) fn is_import(&self) -> bool {
        self.imported().is_some() || self.module().is_some()
    }

    /// What a name bound once, by this binding at the statement `at` on the level `on`,
    /// is for a base ([`Bindings::by_count`]).
    pub(super) fn for_base(&self, on: usize, at: &Maker) -> Binding {
        match &self.0 {
            Kind::Class(slot) => Binding::Class(ClassAt { on, slot: *slot }),
            Kind::Imported { module, name } => Binding::Imported {
                module: module.clone(),
                name: name.clone(),
            },
            Kind::Module(module) => Binding::Module(module.clone()),
            Kind::Other => Binding::Other(at.clone()),
        }
    }
}

/// Every binding of each name bound on a level, in the order of the file, and the first
/// `from … import *` on it. Written by the scan; read only through [`Index::bindings`].
#[derive(Debug, Default)]
pub(super) struct BoundNames {
    /// Every binding of each name, in the order of the file. A name is a key exactly
    /// when it has a binding: [`BoundNames::record`] pushes, and nothing removes.
    by_name: HashMap<String, Vec<Bound>>,
    /// The first `from … import *` on the level.
    starred: Option<Maker>,
}

impl BoundNames {
    /// Keeps a binding of `name`.
    pub(super) fn record(&mut self, name: &str, bound: Bound) {
        self.by_name.entry(name.to_owned()).or_default().push(bound);
    }

    /// Keeps `star`, a `from … import *`, unless one came before it.
    pub(super) fn star(&mut self, star: &Maker) {
        self.starred.get_or_insert_with(|| star.clone());
    }

    /// The bindings of `name` on this level, the level `on`.
    fn of(&self, on: usize, name: &str) -> Bindings<'_> {
        Bindings {
            on,
            all: self
                .by_name
                .get(name)
                .map(Vec::as_slice)
                .unwrap_or_default(),
            starred: self.starred.as_ref(),
        }
    }
}

impl Index {
    /// The bindings of `name` on the level `level`, with that level's `from … import *`:
    /// the one entry of which bindings a level holds under a name. A level the index
    /// does not have binds nothing and imports no `*`.
    pub(super) fn bindings(&self, level: usize, name: &str) -> Bindings<'_> {
        match self.levels.get(level) {
            Some(here) => here.bound.of(level, name),
            None => Bindings {
                on: level,
                all: &[],
                starred: None,
            },
        }
    }
}

/// The bindings of one name on one level, in the order of the file, with that level's
/// first `from … import *`: the one value every reader of a name's bindings reads
/// ([`Index::bindings`]). Each reading of them is a method.
#[derive(Debug, Clone, Copy)]
pub(super) struct Bindings<'s> {
    /// The level.
    on: usize,
    /// Every binding of the name on it, in the order of the file.
    all: &'s [Bound],
    /// The first `from … import *` on it.
    starred: Option<&'s Maker>,
}

impl<'s> Bindings<'s> {
    /// What the name is for a base, by how often it is bound: once by `class` or an
    /// import, more than once (the second binding), otherwise, not at all, or not at all
    /// beside `from … import *`.
    pub(super) fn by_count(self) -> Binding {
        match self.all {
            [] => match self.starred {
                Some(star) => Binding::Starred(star.clone()),
                None => Binding::Unbound,
            },
            [one] => one.what.for_base(self.on, &one.at),
            [_, again, ..] => Binding::Rebound(again.at.clone()),
        }
    }

    /// Which bindings may be the one the level holds when its code ends: a level's
    /// namespace holds, per name, what the last binding statement that ran stored. Its
    /// statements of the level itself, outside every compound block, all run, in the
    /// order of the file; one in a block may run or not. So the last binding of the level
    /// itself and every binding after it may be held; where none is of the level itself,
    /// any binding or none.
    ///
    /// Each binding it gives is one of [`Bindings::each`] of the same value, the same
    /// element of the same slice, so that a reader may tell by its address whether a
    /// binding it walks may be held ([`Index::import_read`]).
    pub(super) fn at_end(self) -> Reaching<'s> {
        match self.all.iter().rposition(|one| one.direct) {
            Some(last) => match &self.all[last..] {
                [one] => Reaching::One(one),
                held => Reaching::Several(held.iter().collect()),
            },
            None => Reaching::Several(self.all.iter().collect()),
        }
    }

    /// How many times the name is bound.
    pub(super) fn count(self) -> usize {
        self.all.len()
    }

    /// Whether the name is bound at all.
    pub(super) fn is_bound(self) -> bool {
        !self.all.is_empty()
    }

    /// The first binding of the name.
    pub(super) fn first(self) -> Option<&'s Bound> {
        self.all.first()
    }

    /// Every binding of the name, in the order of the file.
    pub(super) fn each(self) -> &'s [Bound] {
        self.all
    }
}

/// Which bindings of a name on a level may be the one the level holds when its code
/// ends ([`Bindings::at_end`]).
#[derive(Debug)]
pub(super) enum Reaching<'s> {
    /// The last binding of the level itself, with none after it: it is held.
    One(&'s Bound),
    /// That one, if any, and every binding after it, in the order of the file: any of
    /// them may be held, or, where none is of the level itself, none (no binding on
    /// the level: none to hold).
    Several(Vec<&'s Bound>),
}

impl<'s> Reaching<'s> {
    /// The bindings that may be held, in the order of the file.
    pub(super) fn held(&self) -> &[&'s Bound] {
        match self {
            Self::One(one) => std::slice::from_ref(one),
            Self::Several(held) => held,
        }
    }
}
