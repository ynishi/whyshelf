//! The fixtures a test of py-test asks for and where pytest finds each ([`resolve`]),
//! and the order of a class and the classes it is built on ([`mro`]): the one
//! judgement of each, for what a test holds (`held`). Pure and synchronous: the files
//! are read by the walk ([`Seen`]), which a step asks for when one is not read yet.
//!
//! A fixture is a `def` decorated `@pytest.fixture` or `@fixture` (with `(…)` or not),
//! asked for by the literal of its `name=`, or else by the name that binds it: its own,
//! or that of an import that binds it. A name is looked for in the scopes of the test,
//! nearest first: each class around it, inner first, with the classes it is built on in
//! its order (C3); its module; each `conftest.py` from its directory up to the root; the
//! modules of `pytest_plugins` of the root `conftest.py`. In a class, a fixture is a
//! `def` of its body, or a name its body imports (`from m import x`, `from m import x as
//! y`); in a module, a `def` of its module level, a name its module level imports, or a
//! fixture of a module it imports `*` of (`__all__` is not read). The first scope that has
//! the name gives its fixtures; one that asks for its own name (an override) takes the next
//! scope's too. The interpretation before this one ([`Reading::V1`]) reads no import of
//! the body of a class.
//!
//! A fixture runs, and is held, when the test asks for its name (a parameter of the
//! test or of a fixture held, a literal of `usefixtures` on the test, on a class of its
//! way or one it is built on, or in the `pytestmark` of those or of its module, a
//! literal of `getfixturevalue` in the test or a fixture held), when it is `autouse`
//! (or its `autouse=` is no literal), or when its `name=` is no literal. A name that is
//! no literal where one is read asks for every fixture of the scopes. A name found in
//! no scope (a fixture of pytest or of a package) holds nothing.

use std::collections::{BTreeSet, HashMap, HashSet};

use whyshelf_core::domain::location::RelPath;

use super::super::test_held::TokenRange;
use super::held::{Flow, Halt, Seen, base_untold};
use super::index::{Args, Autouse, CallKind, ClassAt, FixtureMark, FixtureName, Index, UnitKind};
use super::lineage::{self, BaseStep, BaseUntold};
use super::module;
use super::{MAX_BASE_HOPS, Reading, Untellable};

/// A class a class is built on, as its order holds it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum Node {
    /// A class of the project: its file, and where it is in its index.
    Class { file: RelPath, at: ClassAt },
    /// A class outside the project, by its names (a trusted base of `unittest`, or a
    /// name of a module that is no file of the project): no fixture of it is held.
    Outside(Vec<String>),
}

/// The order of a class and the classes it is built on, the class first: the one
/// judgement of it.
#[derive(Debug)]
pub(super) enum Mro {
    /// The classes in Python's order (C3).
    Order(Vec<Node>),
    /// The files it needs read first.
    Reads,
    /// It cannot be told: a base cannot be told, or no order can be made.
    Untold(Untellable),
}

/// The order of the class at `at` of the file at `file`, through its bases followed
/// as the lineage follows one (`lineage::base_step`), at most [`MAX_BASE_HOPS`]
/// classes deep.
pub(super) fn mro(seen: &Seen<'_>, file: &RelPath, at: ClassAt) -> Mro {
    let top = Node::Class {
        file: file.clone(),
        at,
    };
    let bases = match graph(seen, &top) {
        Ok(bases) => bases,
        Err(Halt::Reads) => return Mro::Reads,
        Err(Halt::Untold(why)) => return Mro::Untold(why),
    };
    match c3(&top, &bases) {
        Ok(order) => Mro::Order(order),
        Err(Node::Class { file, at }) => {
            let class = match seen.there(&file) {
                Ok(py) => py.index.class_name(at).to_owned(),
                Err(_) => String::new(),
            };
            Mro::Untold(Untellable::Mro { path: file, class })
        }
        // A class outside the project is its own order: never the one that fails.
        Err(Node::Outside(names)) => Mro::Untold(Untellable::Mro {
            path: file.clone(),
            class: names.join("."),
        }),
    }
}

/// The bases of each class of the project `top` is built on, in the order written: the
/// files read so far, and those it needs.
fn graph(seen: &Seen<'_>, top: &Node) -> Flow<HashMap<Node, Vec<Node>>> {
    let mut bases: HashMap<Node, Vec<Node>> = HashMap::new();
    let mut stack = vec![(top.clone(), 0usize)];
    let mut pending = false;
    while let Some((node, depth)) = stack.pop() {
        let Node::Class { file, at } = &node else {
            continue;
        };
        if bases.contains_key(&node) {
            continue;
        }
        if depth > MAX_BASE_HOPS {
            return Err(base_untold(
                file,
                BaseUntold::TooDeep { max: MAX_BASE_HOPS },
            ));
        }
        let py = match seen.there(file) {
            Ok(py) => py,
            Err(Halt::Reads) => {
                pending = true;
                continue;
            }
            Err(untold) => return Err(untold),
        };
        let Some(written) = py.index.bases(*at, module::kind(file)) else {
            return Err(base_untold(file, BaseUntold::NotAClass));
        };
        let mut own = Vec::with_capacity(written.len());
        for base in &written {
            let step = lineage::base_step(
                seen.own(),
                file,
                base,
                &|path: &RelPath| seen.probe(path),
                &|path: &RelPath| seen.index(path),
            );
            match step {
                BaseStep::Reads(paths) => {
                    for path in &paths {
                        seen.need(path);
                    }
                    pending = true;
                }
                BaseStep::Class { file, at } => {
                    let next = Node::Class { file, at };
                    own.push(next.clone());
                    stack.push((next, depth + 1));
                }
                BaseStep::Trusted(name) => {
                    let node = trusted(name);
                    bases
                        .entry(node.clone())
                        .or_insert_with(|| trusted_bases(name));
                    own.push(node);
                }
                // `object` ends every order: it adds nothing.
                BaseStep::Inert => {}
                BaseStep::Outside(names) => own.push(Node::Outside(names)),
                BaseStep::Untold(why) => return Err(base_untold(file, why)),
            }
        }
        bases.insert(node.clone(), own);
    }
    if pending { Err(Halt::Reads) } else { Ok(bases) }
}

/// The node of the trusted base of `unittest` named `name` (`unittest.TestCase`).
pub(super) fn trusted(name: &str) -> Node {
    Node::Outside(name.split('.').map(str::to_owned).collect())
}

/// The bases of the trusted base named `name`, as `unittest` builds them, so that an
/// order of classes built on two of them is Python's: `IsolatedAsyncioTestCase` is
/// built on `TestCase`, which is built on none of them.
pub(super) fn trusted_bases(name: &str) -> Vec<Node> {
    match name {
        "unittest.IsolatedAsyncioTestCase" => vec![trusted("unittest.TestCase")],
        _ => Vec::new(),
    }
}

/// The order (C3) of `top`, whose classes' bases are `bases`; or the class whose order
/// cannot be made (no head fits, or its bases come back to it).
pub(super) fn c3(top: &Node, bases: &HashMap<Node, Vec<Node>>) -> Result<Vec<Node>, Node> {
    let mut memo: HashMap<Node, Vec<Node>> = HashMap::new();
    let mut on_way: HashSet<Node> = HashSet::new();
    linearize(top, bases, &mut memo, &mut on_way)
}

/// The order of `node`, the orders of the classes on the way to it made first.
fn linearize(
    node: &Node,
    bases: &HashMap<Node, Vec<Node>>,
    memo: &mut HashMap<Node, Vec<Node>>,
    on_way: &mut HashSet<Node>,
) -> Result<Vec<Node>, Node> {
    if let Some(done) = memo.get(node) {
        return Ok(done.clone());
    }
    // A class outside the project has the bases `bases` gives it (a trusted base of
    // `unittest`), else none.
    let own = bases.get(node).cloned().unwrap_or_default();
    if !on_way.insert(node.clone()) {
        return Err(node.clone());
    }
    let mut seqs: Vec<Vec<Node>> = Vec::with_capacity(own.len() + 1);
    for base in &own {
        seqs.push(linearize(base, bases, memo, on_way)?);
    }
    seqs.push(own);
    on_way.remove(node);
    let mut order = vec![node.clone()];
    loop {
        seqs.retain(|seq| !seq.is_empty());
        if seqs.is_empty() {
            break;
        }
        let head = seqs
            .iter()
            .map(|seq| &seq[0])
            .find(|head| !seqs.iter().any(|seq| seq[1..].contains(head)))
            .cloned();
        let Some(head) = head else {
            return Err(node.clone());
        };
        for seq in &mut seqs {
            if seq.first() == Some(&head) {
                seq.remove(0);
            }
        }
        order.push(head);
    }
    memo.insert(node.clone(), order.clone());
    Ok(order)
}

/// A fixture's `def`: its file, its level, and its place among the units of that level.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) struct FixtureAt {
    pub(super) file: RelPath,
    pub(super) level: usize,
    pub(super) unit: usize,
}

/// A scope fixtures are looked for in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Scope {
    /// The body of a class: its file, and its level.
    Class { file: RelPath, body: usize },
    /// The module level of a file.
    Module(RelPath),
}

/// The names a test asks for, by literals, and whether a name that is no literal asks
/// for any.
#[derive(Debug, Clone, Default)]
pub(super) struct Asks {
    names: BTreeSet<String>,
    any: bool,
}

impl Asks {
    /// The parameters of a test or a fixture, but `self` and `cls`.
    pub(super) fn params(&mut self, params: &[String]) {
        for param in params {
            if param != "self" && param != "cls" {
                self.names.insert(param.clone());
            }
        }
    }

    /// The names of each `usefixtures(…)` and `getfixturevalue(…)` of `index` in
    /// `range`.
    pub(super) fn calls(&mut self, index: &Index, range: TokenRange) {
        for call in index.calls() {
            if call.at < range.start || call.at >= range.end {
                continue;
            }
            match (call.what, &call.args) {
                (CallKind::UseFixtures | CallKind::GetFixtureValue, Args::Literal(names)) => {
                    self.names.extend(names.iter().cloned());
                }
                (CallKind::UseFixtures | CallKind::GetFixtureValue, Args::NotLiteral) => {
                    self.any = true;
                }
                (CallKind::ImportModule, _) => {}
            }
        }
    }
}

/// What the fixtures a test asks for come to: the one judgement of how a name resolves.
#[derive(Debug)]
pub(super) enum FixtureReach {
    /// Each fixture held: those asked for, the fixtures they ask for, and those that
    /// run for every test.
    Held(BTreeSet<FixtureAt>),
    /// The files it needs read first.
    Reads,
    /// A module that is to be looked in cannot be told.
    Untold(Untellable),
}

/// What a scope offers of one fixture: where it is, the name it is asked for by (none
/// for a `name=` that is no literal, held whenever its scope is), and whether it runs
/// for every test.
#[derive(Debug, Clone)]
struct Offer {
    at: FixtureAt,
    name: Option<String>,
    autouse: bool,
}

/// The fixtures the test whose scopes are `scopes` (nearest first) holds, for `asks`.
pub(super) fn resolve(seen: &Seen<'_>, scopes: &[Scope], asks: Asks) -> FixtureReach {
    match reach(seen, scopes, asks) {
        Ok(held) => FixtureReach::Held(held),
        Err(Halt::Reads) => FixtureReach::Reads,
        Err(Halt::Untold(why)) => FixtureReach::Untold(why),
    }
}

/// The same, as a step.
fn reach(seen: &Seen<'_>, scopes: &[Scope], asks: Asks) -> Flow<BTreeSet<FixtureAt>> {
    let mut offers: Vec<Vec<Offer>> = Vec::with_capacity(scopes.len());
    let mut pending = false;
    for scope in scopes {
        match offered(seen, scope) {
            Ok(offer) => offers.push(offer),
            Err(Halt::Reads) => {
                pending = true;
                offers.push(Vec::new());
            }
            Err(untold) => return Err(untold),
        }
    }
    if pending {
        return Err(Halt::Reads);
    }
    let mut held: BTreeSet<FixtureAt> = BTreeSet::new();
    let mut fresh: Vec<FixtureAt> = offers
        .iter()
        .flatten()
        .filter(|offer| offer.autouse || offer.name.is_none())
        .map(|offer| offer.at.clone())
        .collect();
    let Asks { names, mut any } = asks;
    let mut queue: Vec<String> = names.into_iter().collect();
    let mut asked: BTreeSet<String> = BTreeSet::new();
    let mut every = false;
    loop {
        while let Some(at) = fresh.pop() {
            if !held.insert(at.clone()) {
                continue;
            }
            let py = seen.there(&at.file)?;
            let Some(unit) = py.index.units(at.level).get(at.unit) else {
                continue;
            };
            if let UnitKind::Def { params, .. } = &unit.kind {
                let mut more = Asks::default();
                more.params(params);
                more.calls(
                    &py.index,
                    TokenRange {
                        start: unit.span.start,
                        end: unit.span.end,
                    },
                );
                queue.extend(more.names);
                any |= more.any;
            }
        }
        if any && !every {
            every = true;
            queue.extend(
                offers
                    .iter()
                    .flatten()
                    .filter_map(|offer| offer.name.clone()),
            );
        }
        let Some(name) = queue.pop() else {
            break;
        };
        if !asked.insert(name.clone()) {
            continue;
        }
        for (scope, offer) in scopes.iter().zip(&offers) {
            let found = named(seen, scope, offer, &name)?;
            if found.is_empty() {
                continue;
            }
            let mut overrides = false;
            for at in &found {
                overrides |= asks_itself(seen, at, &name)?;
            }
            fresh.extend(found);
            if !overrides {
                break;
            }
        }
    }
    Ok(held)
}

/// Whether the fixture at `at` asks for its own name `name`: it overrides the next one.
fn asks_itself(seen: &Seen<'_>, at: &FixtureAt, name: &str) -> Flow<bool> {
    let py = seen.there(&at.file)?;
    Ok(matches!(
        py.index.units(at.level).get(at.unit).map(|unit| &unit.kind),
        Some(UnitKind::Def { params, .. }) if params.iter().any(|param| param == name)
    ))
}

/// The name a fixture of `mark`, bound as `bound`, is asked for by; none for a `name=`
/// that is no literal.
fn mark_name(mark: &FixtureMark, bound: &str) -> Option<String> {
    match &mark.name {
        FixtureName::Bound => Some(bound.to_owned()),
        FixtureName::Literal(name) => Some(name.clone()),
        FixtureName::NotLiteral => None,
    }
}

/// Every fixture `scope` offers.
fn offered(seen: &Seen<'_>, scope: &Scope) -> Flow<Vec<Offer>> {
    match scope {
        Scope::Class { file, body } => {
            let py = seen.there(file)?;
            let mut out = defs(
                &py.index,
                file,
                *body,
                |_: &str| true,
                |name: &str| name.to_owned(),
            );
            match seen.reading() {
                Reading::V1 => {}
                Reading::V2 => out.extend(imported_offers(seen, file, *body)?),
            }
            Ok(out)
        }
        Scope::Module(file) => module_offers(seen, file, &mut BTreeSet::new()),
    }
}

/// The fixtures of the `def`s of `level` of the file at `file` (indexed as `index`)
/// whose name `takes`, each asked for by the name `bound` gives it.
fn defs(
    index: &Index,
    file: &RelPath,
    level: usize,
    takes: impl Fn(&str) -> bool,
    bound: impl Fn(&str) -> String,
) -> Vec<Offer> {
    index
        .units(level)
        .iter()
        .enumerate()
        .filter_map(|(unit, found)| match &found.kind {
            UnitKind::Def {
                name,
                fixture: Some(mark),
                ..
            } if takes(name.as_str()) => Some(Offer {
                at: FixtureAt {
                    file: file.clone(),
                    level,
                    unit,
                },
                name: mark_name(mark, &bound(name.as_str())),
                autouse: mark.autouse != Autouse::No,
            }),
            UnitKind::Def { .. } | UnitKind::Class { .. } => None,
        })
        .collect()
}

/// Every fixture the module level of the file at `file` offers: its own `def`s, those
/// of each module it imports `*` of, and each name it imports by name from a module of
/// the test side. A name imported from a module not of the test side is offered only
/// when asked for by name ([`named`]).
fn module_offers(
    seen: &Seen<'_>,
    file: &RelPath,
    visited: &mut BTreeSet<RelPath>,
) -> Flow<Vec<Offer>> {
    if !visited.insert(file.clone()) {
        return Ok(Vec::new());
    }
    let py = seen.there(file)?;
    let mut out = defs(
        &py.index,
        file,
        0,
        |_: &str| true,
        |name: &str| name.to_owned(),
    );
    for star in py.index.stars(0) {
        if let Some(target) = seen.module(file, star)? {
            out.extend(module_offers(seen, &target, visited)?);
        }
    }
    out.extend(imported_offers(seen, file, 0)?);
    Ok(out)
}

/// The fixtures the level `level` of the file at `file` imports by name from a module of
/// the test side: the one rule for the module level and the body of a class.
fn imported_offers(seen: &Seen<'_>, file: &RelPath, level: usize) -> Flow<Vec<Offer>> {
    let py = seen.there(file)?;
    let mut out = Vec::new();
    for (local, module, name) in py.index.imported(level) {
        if let Some(target) = seen.test_module(file, module)? {
            out.extend(python_name(
                seen,
                &target,
                name,
                local,
                &mut BTreeSet::new(),
            )?);
        }
    }
    Ok(out)
}

/// The fixtures the name `name` of the module level of the file at `file` is, bound as
/// `local` where it is imported: a `def` of that name, a name it imports, or a name of a
/// module it imports `*` of.
fn python_name(
    seen: &Seen<'_>,
    file: &RelPath,
    name: &str,
    local: &str,
    visited: &mut BTreeSet<(RelPath, String)>,
) -> Flow<Vec<Offer>> {
    if !visited.insert((file.clone(), name.to_owned())) {
        return Ok(Vec::new());
    }
    let py = seen.there(file)?;
    let mut out = defs(
        &py.index,
        file,
        0,
        |def_name: &str| def_name == name,
        |_: &str| local.to_owned(),
    );
    for (bound, module, imported) in py.index.imported(0) {
        if bound.as_str() == name
            && let Some(target) = seen.module(file, module)?
        {
            out.extend(python_name(seen, &target, imported, local, visited)?);
        }
    }
    for star in py.index.stars(0) {
        if let Some(target) = seen.module(file, star)? {
            out.extend(python_name(seen, &target, name, local, visited)?);
        }
    }
    Ok(out)
}

/// The fixtures `scope`, which offers `offers`, has of the name `name`: also a name it
/// imports by that name from any module of the project.
fn named(seen: &Seen<'_>, scope: &Scope, offers: &[Offer], name: &str) -> Flow<Vec<FixtureAt>> {
    let mut found: Vec<FixtureAt> = offers
        .iter()
        .filter(|offer| offer.name.as_deref() == Some(name))
        .map(|offer| offer.at.clone())
        .collect();
    let (file, level) = match (scope, seen.reading()) {
        (Scope::Module(file), _) => (file, 0),
        (Scope::Class { file, body }, Reading::V2) => (file, *body),
        (Scope::Class { .. }, Reading::V1) => return Ok(found),
    };
    let py = seen.there(file)?;
    let mut visited = BTreeSet::new();
    for (local, module, imported) in py.index.imported(level) {
        if local.as_str() != name {
            continue;
        }
        if let Some(target) = seen.module(file, module)? {
            for offer in python_name(seen, &target, imported, local, &mut visited)? {
                if offer.name.as_deref().is_none_or(|of| of == name) && !found.contains(&offer.at) {
                    found.push(offer.at);
                }
            }
        }
    }
    Ok(found)
}

#[cfg(test)]
#[path = "fixture_tests.rs"]
mod tests;
