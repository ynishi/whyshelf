//! Tests of the walk of the files pytest loads beside a test file: which files it reads, in
//! which order, and what they come to, driven here by hand over files held in memory.

use super::super::super::test_listing::ReadFault;
use super::super::lex::lex;
use super::*;

/// The test file of every walk here, unless it says another.
const TEST: &str = "tests/unit/test_a.py";

/// A statement that may set the `__test__` of a class of another file.
const ON: &str = "TestOrders.__test__ = True\n";

fn p(text: &str) -> RelPath {
    text.parse().unwrap()
}

/// What the file at `path` comes to: as `given` says, or there where `files` has it.
fn probe_of(files: &[(&str, &str)], given: &[(&str, Probe)], path: &RelPath) -> Probe {
    if let Some((_, probe)) = given.iter().find(|(at, _)| *at == path.as_str()) {
        return probe.clone();
    }
    if files.iter().any(|(at, _)| *at == path.as_str()) {
        Probe::There
    } else {
        Probe::NoFile
    }
}

/// The index of the file of `files` at `path`, or why it does not lex.
fn index_of(files: &[(&str, &str)], path: &RelPath) -> Result<Arc<Index>, BaseUntold> {
    let Some((_, text)) = files.iter().find(|(at, _)| *at == path.as_str()) else {
        panic!("{path} is indexed, and no file is there");
    };
    match lex(text) {
        Ok(tokens) => Ok(Arc::new(Index::of(&tokens))),
        Err(fault) => Err(BaseUntold::Unread {
            path: path.clone(),
            why: Untellable::of_lex(path, &fault),
        }),
    }
}

/// The walk of the test file [`TEST`], which is among `files`, to its end: what the files
/// beside it come to, and the paths it asked, round by round. Each path of `given` comes to
/// what it says.
fn walked(files: &[(&str, &str)], given: &[(&str, Probe)]) -> (Around, Vec<Vec<RelPath>>) {
    let test = p(TEST);
    let mut read: HashSet<RelPath> = HashSet::from([test.clone()]);
    let mut asked: Vec<Vec<RelPath>> = Vec::new();
    loop {
        let got = walk(
            &test,
            &|path: &RelPath| read.contains(path).then(|| probe_of(files, given, path)),
            &|path: &RelPath| read.contains(path).then(|| index_of(files, path)),
        );
        match got {
            Ok(around) => return (around, asked),
            Err(needs) => {
                assert!(asked.len() < 32, "the walk does not end: {asked:?}");
                assert!(!needs.is_empty(), "the walk stops and asks nothing");
                for path in &needs {
                    assert!(!read.contains(path), "{path} asked twice: {asked:?}");
                }
                read.extend(needs.iter().cloned());
                asked.push(needs);
            }
        }
    }
}

/// The file whose statement may set the switch, when one may.
fn set_by(around: &Around) -> Option<&str> {
    match around {
        Around::May(AroundWhy::Sets { file, .. }) => Some(file.as_str()),
        _ => None,
    }
}

fn was_asked(asked: &[Vec<RelPath>], path: &str) -> bool {
    asked.iter().flatten().any(|at| at.as_str() == path)
}

#[test]
fn files_not_read_yet_are_never_taken_for_ones_that_set_nothing() {
    assert_eq!(Around::default(), Around::May(AroundWhy::NotRead));
}

#[test]
fn a_statement_is_found_in_each_file_loaded_beside_the_test_file() {
    let plugins = "pytest_plugins = [\"plugins.db\"]\n";
    // (the files, the test file first; the one whose statement is found)
    let rows: [(&[(&str, &str)], &str); 14] = [
        // The conftest.py files above it.
        (
            &[(TEST, ""), ("tests/unit/conftest.py", ON)],
            "tests/unit/conftest.py",
        ),
        (&[(TEST, ""), ("conftest.py", ON)], "conftest.py"),
        // A plugin the root one names, of no test side: a module, a package.
        (
            &[(TEST, ""), ("conftest.py", plugins), ("plugins/db.py", ON)],
            "plugins/db.py",
        ),
        (
            &[
                (TEST, ""),
                ("conftest.py", plugins),
                ("plugins/db/__init__.py", ON),
            ],
            "plugins/db/__init__.py",
        ),
        // A helper the test file imports: by its name, from its package, relative.
        (
            &[
                (TEST, "from helpers import enable\n"),
                ("tests/unit/helpers.py", ON),
            ],
            "tests/unit/helpers.py",
        ),
        (
            &[
                (TEST, "from tests.unit import helpers\n"),
                ("tests/unit/helpers.py", ON),
            ],
            "tests/unit/helpers.py",
        ),
        (
            &[
                (TEST, "from .helpers import enable\n"),
                ("tests/unit/helpers.py", ON),
            ],
            "tests/unit/helpers.py",
        ),
        // The import of a function counts as any other.
        (
            &[
                (TEST, "def test_a():\n    import helpers\n"),
                ("tests/unit/helpers.py", ON),
            ],
            "tests/unit/helpers.py",
        ),
        // The helper of a helper, of a conftest.py and of a plugin.
        (
            &[
                (TEST, "import helpers\n"),
                ("tests/unit/helpers.py", "import more\n"),
                ("tests/unit/more.py", ON),
            ],
            "tests/unit/more.py",
        ),
        (
            &[
                (TEST, ""),
                ("conftest.py", "from tests import support\n"),
                ("tests/support.py", ON),
            ],
            "tests/support.py",
        ),
        (
            &[
                (TEST, ""),
                ("conftest.py", plugins),
                ("plugins/db.py", "import tests.support\n"),
                ("tests/support.py", ON),
            ],
            "tests/support.py",
        ),
        // A module beside a conftest.py above the test file, whose basedir is on the path:
        // imported by that conftest.py, and by the test file.
        (
            &[
                (TEST, ""),
                ("tests/conftest.py", "import support\n"),
                ("tests/support.py", ON),
            ],
            "tests/support.py",
        ),
        (
            &[
                (TEST, "from support import enable\n"),
                ("tests/conftest.py", ""),
                ("tests/support.py", ON),
            ],
            "tests/support.py",
        ),
        // Two files may be the module: both are read.
        (
            &[
                (TEST, "import helpers\n"),
                ("tests/unit/helpers.py", "x = 1\n"),
                ("tests/unit/helpers/__init__.py", ON),
            ],
            "tests/unit/helpers/__init__.py",
        ),
    ];
    for (files, file) in rows {
        let (around, _) = walked(files, &[]);
        assert_eq!(set_by(&around), Some(file), "{files:?}: {around:?}");
    }
    // It is said by its file and its place.
    let (around, _) = walked(
        &[
            (TEST, ""),
            ("conftest.py", "x = 1\nTestA.__test__ = True\n"),
        ],
        &[],
    );
    let Around::May(AroundWhy::Sets { file, by }) = &around else {
        panic!("{around:?}");
    };
    assert_eq!((file.as_str(), by.line, by.column), ("conftest.py", 2, 1));
}

#[test]
fn a_statement_of_any_other_file_is_not_looked_for() {
    let rows: [&[(&str, &str)]; 11] = [
        &[(TEST, "")],
        // The test file itself.
        &[(TEST, ON)],
        // A module the test file imports that is of no test side.
        &[(TEST, "import support\n"), ("support.py", ON)],
        // Another test file, and the `__init__.py` of its package.
        &[(TEST, ""), ("tests/unit/test_b.py", ON)],
        &[(TEST, ""), ("tests/unit/__init__.py", ON)],
        // The plugins of a conftest.py that is not the root one.
        &[
            (TEST, ""),
            ("tests/conftest.py", "pytest_plugins = [\"plugins.db\"]\n"),
            ("plugins/db.py", ON),
        ],
        // A module a call loads.
        &[
            (
                TEST,
                "import importlib\n\nmod = importlib.import_module(\"helpers\")\n",
            ),
            ("tests/unit/helpers.py", ON),
        ],
        // A module beside a conftest.py that sets nothing.
        &[
            (TEST, ""),
            ("tests/conftest.py", "import support\n"),
            ("tests/support.py", "x = 1\n"),
        ],
        // A directory above the test file that no conftest.py puts on the path: it has none,
        // or it is a package, and the basedir of its conftest.py is the root.
        &[(TEST, "import support\n"), ("tests/support.py", ON)],
        &[
            (TEST, ""),
            ("tests/__init__.py", ""),
            ("tests/conftest.py", "import support\n"),
            ("tests/support.py", ON),
        ],
        // Files that import each other, and the test file, end.
        &[
            (TEST, "import helpers\n"),
            ("tests/unit/helpers.py", "import more\nimport test_a\n"),
            ("tests/unit/more.py", "import helpers\n"),
        ],
    ];
    for files in rows {
        let (around, _) = walked(files, &[]);
        assert_eq!(around, Around::Quiet, "{files:?}");
    }
}

#[test]
fn only_the_paths_of_the_test_side_are_asked_for() {
    let (around, asked) = walked(
        &[
            (
                TEST,
                "import numpy.testing\nimport support\nfrom helpers import enable\n",
            ),
            ("tests/unit/helpers.py", "x = 1\n"),
        ],
        &[],
    );
    assert_eq!(around, Around::Quiet);
    // The conftest.py files first, the nearest first.
    assert_eq!(
        asked[0],
        [
            p("tests/unit/conftest.py"),
            p("tests/conftest.py"),
            p("conftest.py")
        ]
    );
    for path in [
        // What tells the basedir, and the paths of the test side by a word or a directory.
        "tests/unit/__init__.py",
        "numpy/testing.py",
        "tests/unit/support.py",
        "tests/unit/helpers.py",
    ] {
        assert!(was_asked(&asked, path), "{path}: {asked:?}");
    }
    for path in [
        // Of no test side.
        "support.py",
        "helpers.py",
        // A name taken of a plain module is no module.
        "tests/unit/helpers/enable.py",
    ] {
        assert!(!was_asked(&asked, path), "{path}: {asked:?}");
    }
}

#[test]
fn the_names_of_a_module_found_nowhere_are_not_looked_for() {
    let (around, asked) = walked(
        &[(
            TEST,
            "from typing import Any, Dict\nfrom myapp import testing\nfrom .missing import name\n",
        )],
        &[],
    );
    assert_eq!(around, Around::Quiet);
    for path in [
        "tests/unit/typing.py",
        "tests/unit/typing/__init__.py",
        // Its package is of no test side, so it was not looked for.
        "myapp/testing.py",
        // A relative import is of the package of the file.
        "tests/unit/missing/name.py",
    ] {
        assert!(was_asked(&asked, path), "{path}: {asked:?}");
    }
    for path in [
        "tests/unit/typing/Any.py",
        "tests/unit/typing/Dict/__init__.py",
        "tests/unit/myapp/testing.py",
    ] {
        assert!(!was_asked(&asked, path), "{path}: {asked:?}");
    }
    // A package with no `__init__.py`: found by the name of a directory the test file is
    // in, and missed under another name.
    for (src, path, set) in [
        ("from tests import helper\n", "tests/helper.py", true),
        (
            "from lib import helper\n",
            "tests/unit/lib/helper.py",
            false,
        ),
    ] {
        let (around, asked) = walked(&[(TEST, src), (path, ON)], &[]);
        assert_eq!(set_by(&around), set.then_some(path), "{src}");
        assert_eq!(was_asked(&asked, path), set, "{src}");
    }
}

#[test]
fn a_layer_is_read_whole_and_the_first_with_such_a_statement_ends_the_walk() {
    let broken = "def f(\n";
    // Two of one layer: the nearest.
    let (around, _) = walked(
        &[
            (TEST, ""),
            ("conftest.py", ON),
            ("tests/unit/conftest.py", ON),
        ],
        &[],
    );
    assert_eq!(set_by(&around), Some("tests/unit/conftest.py"));
    // Two layers: the first, and the other is never asked for.
    let (around, asked) = walked(
        &[
            (TEST, "import helpers\n"),
            ("conftest.py", ON),
            ("tests/unit/helpers.py", ON),
        ],
        &[],
    );
    assert_eq!(set_by(&around), Some("conftest.py"));
    assert!(!was_asked(&asked, "tests/unit/helpers.py"), "{asked:?}");
    // A file that cannot be read, in the same layer or one before: the statement.
    for files in [
        &[
            (TEST, ""),
            ("tests/unit/conftest.py", broken),
            ("conftest.py", ON),
        ][..],
        &[
            (TEST, "import helpers\n"),
            ("conftest.py", broken),
            ("tests/unit/helpers.py", ON),
        ],
    ] {
        let (around, _) = walked(files, &[]);
        assert!(set_by(&around).is_some(), "{files:?}: {around:?}");
    }
    // Two that cannot be read: the first reason.
    let (around, _) = walked(
        &[
            (TEST, ""),
            ("tests/unit/conftest.py", broken),
            ("conftest.py", broken),
        ],
        &[],
    );
    assert!(
        matches!(
            &around,
            Around::May(AroundWhy::Unread { path, .. })
                if path.as_str() == "tests/unit/conftest.py"
        ),
        "{around:?}"
    );
}

#[test]
fn a_file_that_cannot_be_told_is_never_quiet() {
    let past = WalkBound::Fetches { max: 1 };
    // Not read as Python.
    let (around, _) = walked(&[(TEST, ""), ("conftest.py", "def f(\n")], &[]);
    assert!(
        matches!(&around, Around::May(AroundWhy::Unread { path, .. }) if path.as_str() == "conftest.py"),
        "{around:?}"
    );
    // Not read at all.
    let (around, _) = walked(
        &[(TEST, "")],
        &[("conftest.py", Probe::Unread(ReadFault::Outside))],
    );
    assert!(
        matches!(&around, Around::May(AroundWhy::Unread { path, .. }) if path.as_str() == "conftest.py"),
        "{around:?}"
    );
    // Past a bound of the walk: a conftest.py, and what tells the basedir.
    for (src, path) in [
        ("", "tests/conftest.py"),
        ("import helpers\n", "tests/unit/__init__.py"),
    ] {
        let (around, _) = walked(&[(TEST, src)], &[(path, Probe::PastBound(past))]);
        assert_eq!(around, Around::May(AroundWhy::PastBound(past)), "{path}");
    }
    // Plugins named by what is no literal.
    let (around, _) = walked(
        &[
            (TEST, ""),
            ("conftest.py", "x = 1\npytest_plugins = NAMES\n"),
        ],
        &[],
    );
    assert!(
        matches!(
            &around,
            Around::May(AroundWhy::Dynamic { path, place: (2, _) })
                if path.as_str() == "conftest.py"
        ),
        "{around:?}"
    );
    // An import from above the root.
    let (around, _) = walked(
        &[(TEST, ""), ("conftest.py", "from ..above import x\n")],
        &[],
    );
    assert_eq!(
        around,
        Around::May(AroundWhy::PastRoot {
            path: p("conftest.py")
        })
    );
}
