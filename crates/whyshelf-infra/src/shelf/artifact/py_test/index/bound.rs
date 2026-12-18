//! The bindings of the names of each level, and the kind of each binding: the owner of
//! which bindings a level may hold under a name at a point of its code, and of what kind
//! each is.
//!
//! A level keeps every binding of each name bound on it, in the order of the file, and
//! the first `from … import *` on it ([`BoundNames`]). The scan writes them; nothing
//! outside this module reads that table. Every reader in the index reads the bindings
//! of a name through the one entry, [`Index::bindings`], which gives them as one value
//! ([`Bindings`]), and each reading of them is a method of that value. Which of them the
//! level may hold is read at a point ([`Bindings::at`]): where the header of a class
//! runs, for a name read as its base; where the statement that binds an alias runs, for
//! the name it is bound to; and when the code of the level ends, for a name pytest
//! collects and a name another module imports. What kind a binding is ([`BoundAs`]) is
//! read only through its questions; code outside this module cannot match a kind.

use std::collections::HashMap;

use super::super::lineage::BaseUntold;
use super::{BaseRef, ClassAt, Index, Maker, ModuleRef, Want};

/// Where a statement or a header is in its file: its first token.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(in super::super) struct Place(pub(super) usize);

/// The point of a level's code a name is read at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(in super::super) enum Point {
    /// When the code of the level ends.
    End,
    /// Before the statement at this place runs.
    Before(Place),
}

/// One binding of a name on a level: what binds it, the statement, where that is, and
/// whether it is a statement of the level itself, outside every compound block.
#[derive(Debug, Clone)]
pub(super) struct Bound {
    pub(super) what: BoundAs,
    pub(super) at: Maker,
    pub(super) place: Place,
    pub(super) direct: bool,
}

/// What binds a name: `class`, `from module import name`, `import`, `def`, or a value of
/// one of the kinds read ([`Value`]).
///
/// The kind is private to this module. The scan makes one with a constructor
/// ([`BoundAs::of_class`], [`BoundAs::of_import`], [`BoundAs::of_module`],
/// [`BoundAs::of_def`], [`BoundAs::of_value`]); every reader asks it only the questions
/// below. Each of them but [`is_import`] is one `match` over every kind with no wildcard;
/// [`is_import`] is built from two of them ([`imported`] or [`module`]). So a new kind is
/// a compile error at each `match`, here, and its answer there is its answer for every
/// reader.
///
/// | kind | [`imported`] | [`class`] | [`module`] | [`def`] | [`led_to`], read as a class | [`led_to`], read as a value |
/// |---|---|---|---|---|---|---|
/// | `class` | none | its slot | none | none | the class | the class |
/// | `from m import n` | `(m, n)` | none | none | none | `n` of `m` | `n` of `m` |
/// | `import m` | none | none | `m` | none | a name of `m`; with no attribute, no class | a name of `m`; with none, not read |
/// | `def` | none | none | none | its unit | no class | the `def` |
/// | a name | none | none | none | none | that name, where it is bound | the same |
/// | a call of a name | none | none | none | none | the call | the call |
/// | a literal, `del` | none | none | none | none | no class | no value |
/// | anything else | none | none | none | none | not read | not read |
///
/// [`imported`]: BoundAs::imported
/// [`class`]: BoundAs::class
/// [`module`]: BoundAs::module
/// [`def`]: BoundAs::def
/// [`is_import`]: BoundAs::is_import
/// [`led_to`]: BoundAs::led_to
#[derive(Debug, Clone)]
pub(super) struct BoundAs(Kind);

/// What an assignment or another statement binds a name to, as far as it is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Value {
    /// A name, or names joined by dots: an alias.
    Alias(Vec<String>),
    /// One call of such a name, and nothing else: `head(…)`.
    Call(Vec<String>),
    /// No class: a literal, or nothing any more (`del`).
    NoClass,
    /// Any other expression or form of binding.
    Unread,
}

/// The kinds of [`BoundAs`], read only here.
#[derive(Debug, Clone)]
enum Kind {
    /// `class`: the slot of the class on the level.
    Class(usize),
    /// `from module import name`.
    Imported { module: ModuleRef, name: String },
    /// `import`: the module the name stands for.
    Module(ModuleRef),
    /// `def`: its place among the units of the level.
    Def(usize),
    /// A value.
    Value(Value),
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

    /// A binding by `def`, the unit `unit` of its level.
    pub(super) fn of_def(unit: usize) -> Self {
        Self(Kind::Def(unit))
    }

    /// A binding to `value`.
    pub(super) fn of_value(value: Value) -> Self {
        Self(Kind::Value(value))
    }

    /// Whether it is a binding by `from module import name`: the module and the name.
    pub(super) fn imported(&self) -> Option<(&ModuleRef, &str)> {
        match &self.0 {
            Kind::Imported { module, name } => Some((module, name.as_str())),
            Kind::Class(_) | Kind::Module(_) | Kind::Def(_) | Kind::Value(_) => None,
        }
    }

    /// Whether it is a binding by `class`: the slot of the class on its level.
    pub(super) fn class(&self) -> Option<usize> {
        match &self.0 {
            Kind::Class(slot) => Some(*slot),
            Kind::Imported { .. } | Kind::Module(_) | Kind::Def(_) | Kind::Value(_) => None,
        }
    }

    /// Whether it is a binding by `import`: the module the name stands for.
    pub(super) fn module(&self) -> Option<&ModuleRef> {
        match &self.0 {
            Kind::Module(module) => Some(module),
            Kind::Class(_) | Kind::Imported { .. } | Kind::Def(_) | Kind::Value(_) => None,
        }
    }

    /// Whether it is a binding by `def`: its place among the units of its level.
    pub(super) fn def(&self) -> Option<usize> {
        match &self.0 {
            Kind::Def(unit) => Some(*unit),
            Kind::Class(_) | Kind::Imported { .. } | Kind::Module(_) | Kind::Value(_) => None,
        }
    }

    /// Whether it is a binding by an import of either form: [`BoundAs::imported`] or
    /// [`BoundAs::module`].
    pub(super) fn is_import(&self) -> bool {
        self.imported().is_some() || self.module().is_some()
    }

    /// Where the name it binds at `place` on the level `on`, with the attributes `rest`
    /// after it, leads, read as `want`: none when it is certainly no such thing, so that
    /// a reader that knows the name to be one drops it.
    pub(super) fn led_to(
        &self,
        on: usize,
        place: Place,
        rest: &[String],
        want: Want,
    ) -> Option<BaseRef> {
        let not_read = || Some(BaseRef::Untraceable(BaseUntold::NotAClass));
        match &self.0 {
            Kind::Class(slot) if rest.is_empty() => {
                Some(BaseRef::Here(ClassAt { on, slot: *slot }))
            }
            // An attribute of a class: not followed.
            Kind::Class(_) => Some(BaseRef::Untraceable(BaseUntold::Dynamic)),
            Kind::Imported { module, name } => Some(BaseRef::There {
                module: module.clone(),
                name: std::iter::once(name.clone())
                    .chain(rest.iter().cloned())
                    .collect(),
            }),
            Kind::Module(module) => match rest.split_last() {
                Some((last, between)) => Some(BaseRef::There {
                    module: module.joined(between),
                    name: vec![last.clone()],
                }),
                None => match want {
                    Want::Class => None,
                    Want::Value => not_read(),
                },
            },
            Kind::Def(unit) => match want {
                Want::Class => None,
                Want::Value if rest.is_empty() => Some(BaseRef::Def { on, unit: *unit }),
                Want::Value => not_read(),
            },
            Kind::Value(Value::Alias(names)) => Some(BaseRef::Alias {
                names: names.iter().chain(rest).cloned().collect(),
                at: Point::Before(place),
            }),
            Kind::Value(Value::Call(head)) if rest.is_empty() => Some(BaseRef::Called {
                head: head.clone(),
                at: Point::Before(place),
                why: BaseUntold::NotAClass,
            }),
            Kind::Value(Value::NoClass) => None,
            Kind::Value(Value::Call(_) | Value::Unread) => not_read(),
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

    /// The bindings of `name` on this level.
    fn of(&self, name: &str) -> Bindings<'_> {
        Bindings {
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
            Some(here) => here.bound.of(name),
            None => Bindings {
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
    /// Every binding of the name on the level, in the order of the file.
    all: &'s [Bound],
    /// The first `from … import *` on it.
    starred: Option<&'s Maker>,
}

impl<'s> Bindings<'s> {
    /// Which bindings may be the one the level holds at `point`: a level's namespace
    /// holds, per name, what the last binding statement that ran stored. Its statements
    /// of the level itself, outside every compound block, all run, in the order of the
    /// file; one in a block may run or not. So, of the bindings before the point, the
    /// last one of the level itself and every one after it may be held; where none is of
    /// the level itself, any of them or none.
    pub(super) fn at(self, point: Point) -> Reaching<'s> {
        let before = match point {
            Point::End => self.all,
            Point::Before(place) => &self.all[..self.all.partition_point(|one| one.place < place)],
        };
        match before.iter().rposition(|one| one.direct) {
            Some(last) => match &before[last..] {
                [one] => Reaching::One(one),
                held => Reaching::Several(held.iter().collect()),
            },
            None => Reaching::Several(before.iter().collect()),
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

    /// Whether the level holds a `from … import *`, which may bind the name.
    pub(super) fn is_starred(self) -> bool {
        self.starred.is_some()
    }
}

/// Which bindings of a name on a level may be the one the level holds at a point of its
/// code ([`Bindings::at`]).
#[derive(Debug)]
pub(super) enum Reaching<'s> {
    /// The last binding of the level itself, with none after it: it is held.
    One(&'s Bound),
    /// That one, if any, and every binding after it, in the order of the file: any of
    /// them may be held, or, where none is of the level itself, none (no binding
    /// before the point: none to hold).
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

    /// Whether the level certainly holds one of them: the first is a statement of the
    /// level itself.
    pub(super) fn is_certain(&self) -> bool {
        self.held().first().is_some_and(|one| one.direct)
    }
}
