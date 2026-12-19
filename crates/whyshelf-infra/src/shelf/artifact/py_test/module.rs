//! The files of the project a module an import names may be: the one judgement of a
//! module name to a file, pure (the files are read by the caller, as the one listing's
//! reader reads them).
//!
//! - An absolute module `a.b` is looked for under two roots: the *basedir* of the test
//!   file walked (the first directory upward from the file's own that holds no
//!   `__init__.py`, where pytest's default import mode puts it on the path) and the
//!   root of the project; under each, as `a/b.py` and as `a/b/__init__.py`.
//! - A relative module (`.b`, `..b`) is looked for from the package of the file that
//!   imports it (the directory it is in), one directory up for each dot after the
//!   first, as `b.py` and `b/__init__.py` there; `from . import x` is the package's own
//!   `__init__.py`. A module above the root is past it.
//! - Of the files looked for, none there is a module not in the project, one is the
//!   module, and two or more are ambiguous; one that cannot be read, or that the walk
//!   is past its bounds for, leaves the module unread.
//!
//! The configuration of pytest (`pythonpath`, `importmode`, `rootdir`) is not read:
//! the module page of `py_test` says why.

use whyshelf_core::domain::location::RelPath;

use super::super::test_listing::{ReadFault, WalkBound};
use super::index::ModuleRef;

/// The file a package is read from.
pub(super) const PACKAGE: &str = "__init__.py";

/// The name of the files pytest reads the fixtures and hooks of a directory from.
pub(super) const CONFTEST: &str = "conftest.py";

/// A directory of the project: its parts under the root, none for the root.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Dir(Vec<String>);

impl Dir {
    /// The directory the file at `path` is in.
    pub(super) fn of(path: &RelPath) -> Self {
        let mut parts: Vec<String> = path.as_str().split('/').map(str::to_owned).collect();
        parts.pop();
        Self(parts)
    }

    /// The file `name` under the directories `more` of this one, when it is a path.
    fn file(&self, more: &[String], name: &str) -> Option<RelPath> {
        let parts: Vec<&str> = self
            .0
            .iter()
            .chain(more)
            .map(String::as_str)
            .chain([name])
            .collect();
        parts.join("/").parse().ok()
    }
}

/// What a module is read from: a module file, or the `__init__.py` of a package, in
/// which a name bound by nothing may be a module of the package.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ModuleKind {
    Module,
    Package,
}

/// What kind of module the file at `path` is.
pub(super) fn kind(path: &RelPath) -> ModuleKind {
    match path.as_str().rsplit('/').next() {
        Some(PACKAGE) => ModuleKind::Package,
        _ => ModuleKind::Module,
    }
}

/// The `__init__.py` of the package the module read from the file at `path` is in.
pub(super) fn package_of(path: &RelPath) -> Option<RelPath> {
    let mut dir = Dir::of(path);
    if kind(path) == ModuleKind::Package {
        dir.0.pop();
    }
    dir.file(&[], PACKAGE)
}

/// What a file looked for came to, as the judgement of a module needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Probe {
    /// A file is there.
    There,
    /// No file is there.
    NoFile,
    /// It cannot be read, and why.
    Unread(ReadFault),
    /// The walk is past one of its bounds.
    PastBound(WalkBound),
}

/// Where a module is: its file, or why it is no one file of the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Located {
    /// The one file of the project it is.
    File(RelPath),
    /// Why it is none.
    Untold(Unlocated),
}

/// Why a module is no one file of the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Unlocated {
    /// No file looked for is there.
    NotInProject,
    /// More than one file looked for is there.
    Ambiguous,
    /// A relative import goes above the root of the project.
    PastRoot,
    /// A file looked for cannot be read, and why.
    Unread { path: RelPath, fault: ReadFault },
    /// The walk is past one of its bounds.
    PastBound(WalkBound),
}

/// The files the module `module`, imported by the file at `importer`, may be, in the
/// order they are looked for, absolute modules under `basedir` first and then the
/// root; or past the root.
pub(super) fn candidates(
    importer: &RelPath,
    basedir: &Dir,
    module: &ModuleRef,
) -> Result<Vec<RelPath>, Unlocated> {
    let roots = if module.dots > 0 {
        let mut package = Dir::of(importer);
        for _ in 1..module.dots {
            if package.0.pop().is_none() {
                return Err(Unlocated::PastRoot);
            }
        }
        vec![package]
    } else if *basedir == Dir::default() {
        vec![Dir::default()]
    } else {
        vec![basedir.clone(), Dir::default()]
    };
    let mut paths = Vec::new();
    for root in &roots {
        match module.names.split_last() {
            Some((last, parents)) => {
                paths.extend(root.file(parents, &format!("{last}.py")));
                paths.extend(root.file(&module.names, PACKAGE));
            }
            None => paths.extend(root.file(&[], PACKAGE)),
        }
    }
    Ok(paths)
}

/// Where a module is, from what each file it may be came to.
pub(super) fn located(probes: &[(RelPath, Probe)]) -> Located {
    let mut there = Vec::new();
    for (path, probe) in probes {
        match probe {
            Probe::There => there.push(path),
            Probe::NoFile => {}
            Probe::Unread(fault) => {
                return Located::Untold(Unlocated::Unread {
                    path: path.clone(),
                    fault: fault.clone(),
                });
            }
            Probe::PastBound(bound) => return Located::Untold(Unlocated::PastBound(*bound)),
        }
    }
    match there.as_slice() {
        [] => Located::Untold(Unlocated::NotInProject),
        [one] => Located::File((*one).clone()),
        _ => Located::Untold(Unlocated::Ambiguous),
    }
}

/// The basedir of the test file at `test`, as far as `seen` tells what each
/// `__init__.py` looked for came to; or the next one to look for; or why it cannot be
/// told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Basedir {
    /// The directory.
    Found(Dir),
    /// The `__init__.py` to look for next.
    Ask(RelPath),
    /// An `__init__.py` looked for could not be told.
    Untold(Unlocated),
}

/// The first directory upward from the test file's own that holds no `__init__.py`
/// (the root, when every one up to it does), by what `seen` tells of each
/// `__init__.py`.
pub(super) fn basedir(test: &RelPath, seen: impl Fn(&RelPath) -> Option<Probe>) -> Basedir {
    let mut dir = Dir::of(test);
    while !dir.0.is_empty() {
        let Some(init) = dir.file(&[], PACKAGE) else {
            break;
        };
        match seen(&init) {
            None => return Basedir::Ask(init),
            Some(Probe::NoFile) => break,
            Some(Probe::There) => {
                dir.0.pop();
            }
            Some(Probe::Unread(fault)) => {
                return Basedir::Untold(Unlocated::Unread { path: init, fault });
            }
            Some(Probe::PastBound(bound)) => return Basedir::Untold(Unlocated::PastBound(bound)),
        }
    }
    Basedir::Found(dir)
}

/// The module a literal names (of `import_module`, `__import__` or `pytest_plugins`): the
/// dots before it, and its names.
pub(super) fn module_of(name: &str) -> ModuleRef {
    let rest = name.trim_start_matches('.');
    ModuleRef {
        dots: name.len() - rest.len(),
        names: rest
            .split('.')
            .filter(|part| !part.is_empty())
            .map(str::to_owned)
            .collect(),
    }
}

/// The `conftest.py` files pytest reads for a test of the file at `own`: from its
/// directory up to the root, the nearest first.
pub(super) fn conftests(own: &RelPath) -> Vec<RelPath> {
    let mut dirs: Vec<&str> = own.as_str().split('/').collect();
    dirs.pop();
    let mut out = Vec::new();
    loop {
        let path = if dirs.is_empty() {
            CONFTEST.to_owned()
        } else {
            format!("{}/{CONFTEST}", dirs.join("/"))
        };
        if let Ok(path) = path.parse::<RelPath>() {
            out.push(path);
        }
        if dirs.pop().is_none() {
            break;
        }
    }
    out
}

#[cfg(test)]
#[path = "module_tests.rs"]
mod tests;
