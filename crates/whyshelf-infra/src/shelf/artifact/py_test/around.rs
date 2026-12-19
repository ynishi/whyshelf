//! Whether a file pytest loads beside a test file may set the `__test__` of its classes:
//! the one judgement of it, read where a class is switched off (`collect::within`). Pure:
//! it asks for the files it needs, which the walk of the lineage reads.
//!
//! ```text
//!   the conftest.py files above the test file, the nearest first
//!     ─► the modules of the project pytest_plugins of the root one names in literals
//!       ─► the modules of the test side these and the test file import, and so on
//!   each layer read whole ─► a statement that may set it (Index::switches) ─► May(Sets)
//!   every layer read, none ─► a file that cannot be told ─► May(why); else Quiet
//! ```
//!
//! - The statements of the test file itself are not counted (`Index::sets` reads them): its
//!   imports alone are followed.
//! - A module of `pytest_plugins` is looked for under the root, whatever side it is of; a
//!   module imported, at its paths of the test side alone (`TestSide::of`), and where two
//!   files may be it, both are read. A `from a import b` names `a`, and `a.b` unless `a`
//!   is found as a plain module. A module a call loads (`import_module`) is not followed.
//! - Where an absolute `a` is found nowhere it was looked for, `a.b` is not looked for
//!   there: `a` is a library, and each name taken of one would spend the bound. A directory
//!   with no `__init__.py` reads the same, so `a.b` is looked for all the same where `a`
//!   starts with the name of a directory the test file is in, at any depth (those of the
//!   `conftest.py` files above it are among them): `from tests import helper`.
//! - An absolute module is looked for under the basedir of the test file and the root, as
//!   the bases of a class are, and here under the basedir of each `conftest.py` read above
//!   it too: pytest's default import mode puts that one on the path as well.
//! - The layer is read whole before the next, and the walk stops at the first layer with
//!   such a statement: the answer, and the statement it names, depend only on what the
//!   files hold.

use std::collections::HashSet;
use std::sync::Arc;

use whyshelf_core::domain::location::RelPath;

use super::super::test_held::{Side, TestSide};
use super::super::test_listing::WalkBound;
use super::Untellable;
use super::index::{Args, Index, IndexRead, Maker, ModuleRef};
use super::lineage::BaseUntold;
use super::module::{self, Basedir, CONFTEST, Dir, ModuleKind, Probe, Unlocated};

/// Whether a file loaded beside a test file may set the `__test__` of its classes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Around {
    /// Each was read, and none may.
    Quiet,
    /// One may, or it is not told, and why.
    May(AroundWhy),
}

impl Default for Around {
    /// Not read yet: never taken for a file that sets nothing.
    fn default() -> Self {
        Self::May(AroundWhy::NotRead)
    }
}

/// Why a file loaded beside a test file may set the `__test__` of its classes.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(super) enum AroundWhy {
    /// They are not read yet.
    #[error("the files loaded beside its file, which may set it otherwise, are not read")]
    NotRead,
    /// This statement of this file may.
    #[error(
        "`{}` at {}:{} of {file}, which is loaded beside its file, may set it otherwise",
        .by.text, .by.line, .by.column
    )]
    Sets { file: RelPath, by: Maker },
    /// One cannot be read as Python.
    #[error("{path}, which is loaded beside its file, may set it otherwise: {why}")]
    Unread { path: RelPath, why: Untellable },
    /// `pytest_plugins` of the root `conftest.py` names a module by no literal.
    #[error(
        "a plugin may set it otherwise, as `pytest_plugins` at {}:{} of {path} names a module by what is no literal",
        .place.0, .place.1
    )]
    Dynamic { path: RelPath, place: (u32, u32) },
    /// A relative import of one goes above the root.
    #[error(
        "a module {path} imports from above the root of the project, which is not read, may set it otherwise"
    )]
    PastRoot { path: RelPath },
    /// The walk is past one of its bounds.
    #[error("a file loaded beside its file, which may set it otherwise, is not read: {0}")]
    PastBound(WalkBound),
    /// The walk was given up.
    #[error("the reading of the files loaded beside its file did not settle")]
    Unsettled,
}

/// What the files loaded beside the test file at `test` come to, or those to read first.
/// `probe` tells what each path read came to, none for one not read yet (the test file is
/// there); `index` gives the index of a file there, or why it is no module read here.
pub(super) fn walk(
    test: &RelPath,
    probe: &dyn Fn(&RelPath) -> Option<Probe>,
    index: &dyn Fn(&RelPath) -> IndexRead,
) -> Result<Around, Vec<RelPath>> {
    let mut walk = Walk {
        test,
        probe,
        index,
        on_path: vec![test.clone()],
        taken: HashSet::from([test.clone()]),
        untold: None,
    };
    match walk.run() {
        Ok(()) => Ok(walk.untold.map_or(Around::Quiet, Around::May)),
        Err(Halt::Sets(why)) => Ok(Around::May(*why)),
        Err(Halt::Reads(paths)) => Err(paths),
    }
}

/// Why the walk stops.
enum Halt {
    /// It needs these files read first.
    Reads(Vec<RelPath>),
    /// A file of the layer read may set the switch.
    Sets(Box<AroundWhy>),
}

/// A file read, with its index.
type Read = (RelPath, Arc<Index>);

struct Walk<'w> {
    test: &'w RelPath,
    probe: &'w dyn Fn(&RelPath) -> Option<Probe>,
    index: &'w dyn Fn(&RelPath) -> IndexRead,
    /// The files whose basedir pytest puts on the path: the test file, then each
    /// `conftest.py` read above it, the nearest first.
    on_path: Vec<RelPath>,
    /// The test file, and each path taken into a layer.
    taken: HashSet<RelPath>,
    /// The first reason a file cannot be told.
    untold: Option<AroundWhy>,
}

impl Walk<'_> {
    /// Each layer, in its order, until a pass over the files of one names no file more.
    fn run(&mut self) -> Result<(), Halt> {
        let mut last = self.own()?;
        let conftests = self.layer(module::conftests(self.test))?;
        self.on_path
            .extend(conftests.iter().map(|(path, _)| path.clone()));
        last.extend(conftests);
        let plugins = self.plugins(&last);
        let plugins = self.layer(plugins)?;
        last.extend(plugins);
        while !last.is_empty() {
            let paths = self.imported(&last)?;
            last = self.layer(paths)?;
        }
        Ok(())
    }

    /// Keeps `why`, unless a reason came before it.
    fn untell(&mut self, why: AroundWhy) {
        self.untold.get_or_insert(why);
    }

    /// The test file, whose imports are followed.
    fn own(&mut self) -> Result<Vec<Read>, Halt> {
        match (self.index)(self.test) {
            Some(Ok(index)) => Ok(vec![(self.test.clone(), index)]),
            Some(Err(why)) => {
                self.untell(unread(self.test, why));
                Ok(Vec::new())
            }
            None => Err(Halt::Reads(vec![self.test.clone()])),
        }
    }

    /// The files at `paths` not taken before, each read: the one that may set the switch
    /// stops the walk, once every one of them is read.
    fn layer(&mut self, paths: Vec<RelPath>) -> Result<Vec<Read>, Halt> {
        let mut needs = Vec::new();
        let mut files: Vec<Read> = Vec::new();
        let mut sets: Option<AroundWhy> = None;
        for path in paths {
            if !self.taken.insert(path.clone()) {
                continue;
            }
            match (self.probe)(&path) {
                None => needs.push(path),
                Some(Probe::NoFile) => {}
                Some(Probe::Unread(fault)) => self.untell(AroundWhy::Unread {
                    why: Untellable::of_fault(&path, &fault),
                    path,
                }),
                Some(Probe::PastBound(bound)) => self.untell(AroundWhy::PastBound(bound)),
                Some(Probe::There) => match (self.index)(&path) {
                    None => needs.push(path),
                    Some(Err(why)) => self.untell(unread(&path, why)),
                    Some(Ok(index)) => {
                        if sets.is_none()
                            && let Some(by) = index.switches()
                        {
                            sets = Some(AroundWhy::Sets {
                                file: path.clone(),
                                by: by.clone(),
                            });
                        }
                        files.push((path, index));
                    }
                },
            }
        }
        if !needs.is_empty() {
            return Err(Halt::Reads(needs));
        }
        match sets {
            Some(why) => Err(Halt::Sets(Box::new(why))),
            None => Ok(files),
        }
    }

    /// The files the modules `pytest_plugins` of the root `conftest.py` names may be, where
    /// that file is among `files`.
    fn plugins(&mut self, files: &[Read]) -> Vec<RelPath> {
        let Some((root, index)) = files.iter().find(|(path, _)| path.as_str() == CONFTEST) else {
            return Vec::new();
        };
        let mut paths = Vec::new();
        for plugins in index.plugins() {
            let names = match &plugins.modules {
                Args::NotLiteral => {
                    self.untell(AroundWhy::Dynamic {
                        path: root.clone(),
                        place: plugins.place,
                    });
                    continue;
                }
                Args::Literal(names) => names,
            };
            for name in names {
                match module::candidates(root, &Dir::default(), &module::module_of(name)) {
                    Ok(found) => paths.extend(found),
                    Err(why) => self.untell(unlocated(root, why)),
                }
            }
        }
        paths
    }

    /// The paths of the test side the modules each of `files` imports may be, in the order
    /// of the files and of their imports.
    fn imported(&mut self, files: &[Read]) -> Result<Vec<RelPath>, Halt> {
        let mut paths = Vec::new();
        let mut needs = Vec::new();
        for (file, index) in files {
            for import in index.imports() {
                let found = self.candidates(file, &import.module)?;
                // A name taken may be a module of the package: looked at unless the module
                // is found as a plain module, or is not told yet.
                let mut names = true;
                let mut package = false;
                for path in &found {
                    match (self.probe)(path) {
                        None => {
                            needs.push(path.clone());
                            names = false;
                        }
                        Some(Probe::PastBound(_)) => names = false,
                        Some(Probe::NoFile) => {}
                        Some(Probe::There | Probe::Unread(_)) => {
                            match module::kind(path) {
                                ModuleKind::Package => package = true,
                                ModuleKind::Module => names = false,
                            };
                        }
                    }
                }
                paths.extend(found);
                if !names && !package {
                    continue;
                }
                // Found nowhere it was looked for: no package to look for its names in.
                let nowhere =
                    !package && import.module.dots == 0 && !self.starts_around(&import.module);
                for name in &import.names {
                    let mut module = import.module.clone();
                    module.names.push(name.clone());
                    let found = self.candidates(file, &module)?;
                    paths.extend(
                        found
                            .into_iter()
                            .filter(|path| !nowhere || !self.package_looked_for(path)),
                    );
                }
            }
        }
        if needs.is_empty() {
            Ok(paths)
        } else {
            Err(Halt::Reads(needs))
        }
    }

    /// Whether the first name of `module` is that of a directory the test file is in, at any
    /// depth: it may be a package with no `__init__.py`.
    fn starts_around(&self, module: &ModuleRef) -> bool {
        let Some((dirs, _)) = self.test.as_str().rsplit_once('/') else {
            return false;
        };
        module
            .names
            .first()
            .is_some_and(|first| dirs.split('/').any(|dir| dir == first))
    }

    /// Whether the package the module at `path` is in was looked for: only where its
    /// `__init__.py` is of the test side (`myapp/testing.py` is, `myapp/__init__.py` is
    /// not).
    fn package_looked_for(&self, path: &RelPath) -> bool {
        module::package_of(path)
            .is_some_and(|init| matches!(TestSide::of(&init, self.test), Side::Test(_)))
    }

    /// The paths of the test side the module `module`, imported by the file at `from`, may
    /// be.
    fn candidates(&mut self, from: &RelPath, module: &ModuleRef) -> Result<Vec<RelPath>, Halt> {
        let basedirs = if module.dots > 0 {
            vec![Dir::default()]
        } else {
            self.basedirs(from)?
        };
        let mut paths: Vec<RelPath> = Vec::new();
        for basedir in &basedirs {
            match module::candidates(from, basedir, module) {
                Ok(found) => {
                    for path in found {
                        if matches!(TestSide::of(&path, self.test), Side::Test(_))
                            && !paths.contains(&path)
                        {
                            paths.push(path);
                        }
                    }
                }
                Err(why) => self.untell(unlocated(from, why)),
            }
        }
        Ok(paths)
    }

    /// The basedirs an absolute module imported by the file at `from` is looked for under,
    /// each once: one that cannot be told is left out, and said.
    fn basedirs(&mut self, from: &RelPath) -> Result<Vec<Dir>, Halt> {
        let mut dirs: Vec<Dir> = Vec::new();
        for file in &self.on_path {
            match module::basedir(file, self.probe) {
                Basedir::Found(dir) if dirs.contains(&dir) => {}
                Basedir::Found(dir) => dirs.push(dir),
                Basedir::Ask(path) => return Err(Halt::Reads(vec![path])),
                Basedir::Untold(why) => {
                    self.untold.get_or_insert(unlocated(from, why));
                }
            }
        }
        Ok(dirs)
    }
}

/// Why the file at `path`, which is there, cannot be read as Python.
fn unread(path: &RelPath, why: BaseUntold) -> AroundWhy {
    match why {
        BaseUntold::Unread { path, why } => AroundWhy::Unread { path, why },
        BaseUntold::PastBound(bound) => AroundWhy::PastBound(bound),
        // No other reason is one of a file: said as a file that cannot be read.
        other => AroundWhy::Unread {
            path: path.clone(),
            why: Untellable::Unreadable {
                path: path.clone(),
                why: other.to_string(),
            },
        },
    }
}

/// Why the files a module imported by the file at `from` may be cannot be told.
fn unlocated(from: &RelPath, why: Unlocated) -> AroundWhy {
    match why {
        Unlocated::PastRoot => AroundWhy::PastRoot { path: from.clone() },
        Unlocated::Unread { path, fault } => AroundWhy::Unread {
            why: Untellable::of_fault(&path, &fault),
            path,
        },
        Unlocated::PastBound(bound) => AroundWhy::PastBound(bound),
        // Told of a module located, and none is located here: never taken.
        Unlocated::NotInProject | Unlocated::Ambiguous => AroundWhy::Unsettled,
    }
}

#[cfg(test)]
#[path = "around_tests.rs"]
mod tests;
