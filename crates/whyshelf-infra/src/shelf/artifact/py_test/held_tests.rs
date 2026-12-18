//! Tests of what a test of py-test holds: the context of its file, the classes of its
//! way and those they are built on, the fixtures it asks for in pytest's order, the
//! modules of the test side it imports, what cannot be told, and that what one test
//! holds depends on nothing else asked.

use std::collections::BTreeSet;
use std::path::Path;

use whyshelf_core::domain::shelf::artifact::{
    ArtifactName, ArtifactState, Comparison, SpaceAsks, Untold,
};

use std::sync::Arc;

use whyshelf_core::domain::location::RelPath;

use super::super::super::test_held::MAX_HELD_FETCHES;
use super::super::super::test_listing::{Fetched, Reached, ReadFault, Step};
use super::super::index::{Taken, TakenFrom};
use super::super::{PyTestSpace, Reading, Told, ToldFrom, Untellable};
use super::{Anchor, PyFile, resume, start};

fn n(text: &str) -> ArtifactName {
    ArtifactName::new(text).unwrap()
}

async fn write(dir: &Path, at: &str, text: &str) {
    let full = dir.join(at);
    if let Some(parent) = full.parent() {
        // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
        tokio::fs::create_dir_all(parent).await.unwrap();
    }
    // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
    tokio::fs::write(full, text).await.unwrap();
}

/// The text of the test `name` of the tree at `root`, which is there.
async fn text(root: &Path, name: &str) -> String {
    let bytes = PyTestSpace::new(root.to_path_buf())
        .current(&n(name))
        .await
        .unwrap()
        .unwrap_or_else(|| panic!("{name} is there"));
    String::from_utf8(bytes).unwrap()
}

/// What the names `names` of the tree at `root`, asked together, come to.
async fn states(root: &Path, names: &[&str]) -> Vec<ArtifactState> {
    let asks: SpaceAsks = names
        .iter()
        .map(|name| (n(name), BTreeSet::from([Comparison::Bytes])))
        .collect();
    let found = PyTestSpace::new(root.to_path_buf())
        .resolve(&asks)
        .await
        .unwrap();
    names
        .iter()
        .map(|name| found[&n(name)].state(&Comparison::Bytes))
        .collect()
}

/// Why the test `name` of the tree at `root` cannot be told.
async fn why(root: &Path, name: &str) -> String {
    match states(root, &[name]).await.remove(0) {
        ArtifactState::Unknown(Untold::Said(why)) => why.as_str().to_owned(),
        other => panic!("{name}: {other:?}"),
    }
}

#[tokio::test]
async fn the_context_of_its_file_cuts_the_other_tests_and_the_fixtures_not_asked_for() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    let source = |cases: &str, unused: &str, seed: &str| {
        format!(
            "import pytest\n\nSEED = {seed}\n\n\n@pytest.fixture\ndef used():\n    return SEED\n\n\n@pytest.fixture\ndef unused():\n    return {unused}\n\n\ndef test_a(used):\n    assert used\n\n\n@pytest.mark.parametrize(\"x\", {cases})\ndef test_b(x):\n    assert x\n"
        )
    };
    write(r, "cut_test.py", &source("make()", "0", "1")).await;
    let before = text(r, "cut_test.py::test_a").await;
    assert!(before.contains("SEED = 1"), "{before}");
    assert!(before.contains("def used ( ) :"), "{before}");
    assert!(!before.contains("unused"), "{before}");
    assert!(!before.contains("test_b"), "{before}");
    // The decorator of another test, and a fixture it does not ask for.
    write(r, "cut_test.py", &source("other()", "2", "1")).await;
    assert_eq!(text(r, "cut_test.py::test_a").await, before);
    // A statement of its module.
    write(r, "cut_test.py", &source("make()", "0", "2")).await;
    assert_ne!(text(r, "cut_test.py::test_a").await, before);
}

#[tokio::test]
async fn a_class_on_its_way_holds_its_set_up_and_the_classes_it_is_built_on() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(
        r,
        "tests/base_test.py",
        "class BaseCase:\n    def setup_method(self):\n        self.db = 1\n\n    def test_inherited(self):\n        pass\n",
    )
    .await;
    write(
        r,
        "lib/mixins.py",
        "class Mixin:\n    flag = True\n\n    def helper(self):\n        return 1\n\n\nclass Other:\n    pass\n",
    )
    .await;
    write(
        r,
        "tests/test_cls.py",
        "from base_test import BaseCase\nfrom lib.mixins import Mixin\n\n\nclass TestThing(BaseCase, Mixin):\n    limit = 3\n\n    def setup_method(self):\n        self.x = 1\n\n    def test_one(self):\n        assert self.x\n\n    def test_two(self):\n        pass\n\n\nclass TestOff:\n    def test_three(self):\n        pass\n",
    )
    .await;
    let held = text(r, "tests/test_cls.py::TestThing::test_one").await;
    // The class of its way: its header, attributes and set up; not the other test, nor
    // the class off its way.
    assert!(
        held.contains("class TestThing ( BaseCase , Mixin ) :\n\tlimit = 3\n\tdef setup_method ( self ) :\n\t\tself . x = 1\n"),
        "{held}"
    );
    assert!(!held.contains("test_two"), "{held}");
    assert!(!held.contains("TestOff"), "{held}");
    // A base in a module of the test side: its context, less the test in it.
    assert!(held.contains("tests/base_test.py\nclass BaseCase :\n\tdef setup_method ( self ) :\n\t\tself . db = 1\n"), "{held}");
    assert!(!held.contains("test_inherited"), "{held}");
    // A base in a module not of the test side: its class alone.
    assert!(
        held.contains("#@ 13 61 lib/mixins.py\nclass Mixin :\n\tflag = True\n\tdef helper ( self ) :\n\t\treturn 1\n"),
        "{held}"
    );
    assert!(!held.contains("class Other"), "{held}");
}

#[tokio::test]
async fn the_fixtures_it_asks_for_are_found_in_the_order_pytest_finds_them() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(
        r,
        "conftest.py",
        "import pytest\n\n\n@pytest.fixture\ndef base():\n    return 'root base'\n\n\n@pytest.fixture\ndef plain():\n    return 'root plain'\n",
    )
    .await;
    write(
        r,
        "app/conftest.py",
        "import pytest\n\n\n@pytest.fixture\ndef plain():\n    return 'app plain'\n\n\n@pytest.fixture(autouse=AUTO)\ndef maybe():\n    pass\n\n\n@pytest.fixture\ndef by_value():\n    return 'value'\n\n\n@pytest.fixture\ndef by_mark():\n    return 'mark'\n\n\n@pytest.fixture\ndef by_module():\n    return 'module'\n\n\n@pytest.fixture\ndef never():\n    return 'never'\n",
    )
    .await;
    write(
        r,
        "app/test_order.py",
        "import pytest\n\npytestmark = pytest.mark.usefixtures(\"by_module\")\n\n\nclass Base:\n    @pytest.fixture\n    def base(self):\n        return 'class base'\n\n\n@pytest.mark.usefixtures(\"by_mark\")\nclass TestOrder(Base):\n    def test_a(self, base, plain, request):\n        request.getfixturevalue(\"by_value\")\n\n    def test_b(self):\n        pass\n",
    )
    .await;
    let a = text(r, "app/test_order.py::TestOrder::test_a").await;
    // The nearest of each name: the class it is built on, then the nearest
    // `conftest.py`.
    assert!(a.contains("'class base'"), "{a}");
    assert!(!a.contains("'root base'"), "{a}");
    assert!(a.contains("'app plain'"), "{a}");
    assert!(!a.contains("'root plain'"), "{a}");
    // `getfixturevalue`, `usefixtures` on its class and in `pytestmark`, and one whose
    // `autouse=` is no literal.
    for held in ["'value'", "'mark'", "'module'", "def maybe ( ) :"] {
        assert!(a.contains(held), "{held}: {a}");
    }
    assert!(!a.contains("'never'"), "{a}");
    let b = text(r, "app/test_order.py::TestOrder::test_b").await;
    for held in ["'mark'", "'module'", "def maybe ( ) :"] {
        assert!(b.contains(held), "{held}: {b}");
    }
    for cut in ["'value'", "'app plain'", "'class base'"] {
        assert!(!b.contains(cut), "{cut}: {b}");
    }

    // An override: the fixture of the nearer `conftest.py` (by its `name=`) asks for its
    // own name, so the one above is held too; without, it is not.
    for (case, inner, outer_held) in [
        ("ovr", "def inner_db(db):\n    return db + ' inner'\n", true),
        ("plain", "def inner_db():\n    return 'inner'\n", false),
    ] {
        write(
            r,
            &format!("{case}/conftest.py"),
            "import pytest\n\n\n@pytest.fixture\ndef db():\n    return 'outer'\n",
        )
        .await;
        write(
            r,
            &format!("{case}/inner/conftest.py"),
            &format!("import pytest\n\n\n@pytest.fixture(name=\"db\")\n{inner}"),
        )
        .await;
        write(
            r,
            &format!("{case}/inner/test_db.py"),
            "def test_db(db):\n    assert db\n",
        )
        .await;
        let held = text(r, &format!("{case}/inner/test_db.py::test_db")).await;
        assert!(held.contains("inner_db"), "{case}: {held}");
        assert_eq!(held.contains("'outer'"), outer_held, "{case}: {held}");
    }

    // A name that is no literal asks for every fixture of its scopes.
    write(
        r,
        "every/conftest.py",
        "import pytest\n\n\n@pytest.fixture\ndef one():\n    return 1\n\n\n@pytest.fixture\ndef two():\n    return 2\n",
    )
    .await;
    write(
        r,
        "every/test_every.py",
        "import pytest\n\nNAMES = [\"one\"]\n\n\n@pytest.mark.usefixtures(*NAMES)\ndef test_every():\n    pass\n",
    )
    .await;
    let every = text(r, "every/test_every.py::test_every").await;
    assert!(
        every.contains("return 1") && every.contains("return 2"),
        "{every}"
    );
}

#[tokio::test]
async fn a_fixture_bound_by_an_import_is_held_by_its_def_and_a_star_holds_every_fixture() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(
        r,
        "lib/pool.py",
        "import pytest\n\n\n@pytest.fixture\ndef pool():\n    return 'pool'\n\n\nSIZE = 3\n",
    )
    .await;
    write(
        r,
        "imp/fixtures/common.py",
        "import pytest\n\n__all__ = [\"shown\"]\n\n\n@pytest.fixture\ndef shown():\n    return 'shown'\n\n\n@pytest.fixture\ndef hidden():\n    return 'hidden'\n",
    )
    .await;
    write(
        r,
        "imp/test_imp.py",
        "from lib.pool import pool\nfrom fixtures.common import *\nimport requests\n\n\ndef test_imp(pool, hidden):\n    pass\n",
    )
    .await;
    let held = text(r, "imp/test_imp.py::test_imp").await;
    // From a module not of the test side: its `def` alone.
    assert!(
        held.contains("lib/pool.py\n@ pytest . fixture\ndef pool ( ) :\n\treturn 'pool'\n"),
        "{held}"
    );
    assert!(!held.contains("SIZE"), "{held}");
    // From a module of the test side by `*`: the fixture asked for, though not in
    // `__all__`, and the module's context; the one not asked for cut.
    assert!(held.contains("'hidden'"), "{held}");
    assert!(held.contains("__all__"), "{held}");
    assert!(!held.contains("'shown'"), "{held}");

    // A module that more than one file of the project may be cannot be told.
    write(r, "dup.py", "THING = 1\n").await;
    write(r, "dup/__init__.py", "THING = 2\n").await;
    write(
        r,
        "amb/test_amb.py",
        "from dup import thing\n\n\ndef test_amb(thing):\n    pass\n",
    )
    .await;
    let why = why(r, "amb/test_amb.py::test_amb").await;
    assert!(why.contains("more than one file of the project"), "{why}");
}

#[tokio::test]
async fn a_module_of_the_test_side_taken_from_a_package_not_of_it_is_held() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "shop/__init__.py", "NAME = 'shop'\n").await;
    write(r, "shop/testing_utils.py", "def total(n):\n    return n\n").await;
    write(
        r,
        "tests/test_shop.py",
        "from shop import testing_utils\n\n\ndef test_s():\n    pass\n",
    )
    .await;
    let name = "tests/test_shop.py::test_s";
    let before = text(r, name).await;
    // The module, by its name of the test side; the package, not of it, is not held.
    assert!(
        before.contains("#@ 21 28 shop/testing_utils.py\ndef total ( n ) :\n\treturn n\n"),
        "{before}"
    );
    assert!(!before.contains("NAME"), "{before}");
    write(
        r,
        "shop/testing_utils.py",
        "def total(n):\n    return n + 1\n",
    )
    .await;
    assert_ne!(text(r, name).await, before);
}

#[tokio::test]
async fn the_plugins_of_the_root_conftest_are_held_when_named_by_literals() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "conftest.py", "pytest_plugins = [\"plug.extra\"]\n").await;
    write(
        r,
        "plug/extra.py",
        "import pytest\n\n\n@pytest.fixture\ndef from_plugin():\n    return 'plugin'\n",
    )
    .await;
    write(
        r,
        "tests/test_plug.py",
        "def test_plug(from_plugin):\n    pass\n",
    )
    .await;
    let held = text(r, "tests/test_plug.py::test_plug").await;
    assert!(held.contains("'plugin'"), "{held}");
    assert!(held.contains("pytest_plugins"), "{held}");

    let apart = tempfile::tempdir().unwrap();
    let r = apart.path();
    write(r, "conftest.py", "pytest_plugins = [NAME]\n").await;
    write(r, "tests/test_plug.py", "def test_plug():\n    pass\n").await;
    let why = why(r, "tests/test_plug.py::test_plug").await;
    assert!(why.contains("not a literal"), "{why}");
}

#[tokio::test]
async fn what_cannot_be_held_makes_a_test_found_one_that_cannot_be_told() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    // A file it holds that is not UTF-8.
    // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
    tokio::fs::create_dir_all(r.join("bad")).await.unwrap();
    // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
    tokio::fs::write(r.join("bad/conftest.py"), [0x64u8, 0xff, 0x0a])
        .await
        .unwrap();
    write(r, "bad/test_bad.py", "def test_bad():\n    pass\n").await;
    let held = why(r, "bad/test_bad.py::test_bad").await;
    assert!(
        held.contains("bad/conftest.py, which the test holds, cannot be told"),
        "{held}"
    );
    // A module loaded by a name that is no literal.
    write(
        r,
        "dyn/test_dyn.py",
        "import importlib\n\nmod = importlib.import_module(NAME)\n\n\ndef test_dyn():\n    pass\n",
    )
    .await;
    let dynamic = why(r, "dyn/test_dyn.py::test_dyn").await;
    assert!(dynamic.contains("not a literal (at line 3"), "{dynamic}");
    // Classes Python cannot order.
    write(
        r,
        "mro/test_mro.py",
        "class A:\n    pass\n\n\nclass B(A):\n    pass\n\n\nclass TestM(A, B):\n    def test_m(self):\n        pass\n",
    )
    .await;
    let mro = why(r, "mro/test_mro.py::TestM::test_m").await;
    assert!(mro.contains("`TestM`") && mro.contains("no order"), "{mro}");
    // Two trusted bases of `unittest` in an order Python makes are no such case.
    write(
        r,
        "mro/test_async.py",
        "import unittest\n\n\nclass Mixin(unittest.TestCase):\n    pass\n\n\nclass TestA(unittest.IsolatedAsyncioTestCase, Mixin):\n    def test_a(self):\n        pass\n",
    )
    .await;
    assert!(matches!(
        states(r, &["mro/test_async.py::TestA::test_a"]).await[0],
        ArtifactState::Present(_)
    ));
    // A chain of modules of the test side past the bound of the walk of one test.
    let chain = MAX_HELD_FETCHES + 1;
    for i in 0..chain {
        let next = if i + 1 < chain {
            format!("from . import f{}\n", i + 1)
        } else {
            String::new()
        };
        write(
            r,
            &format!("far/testing/f{i}.py"),
            &format!("{next}V = {i}\n"),
        )
        .await;
    }
    write(
        r,
        "far/held/test_far.py",
        "from ..testing import f0\n\n\ndef test_far():\n    pass\n",
    )
    .await;
    let past = why(r, "far/held/test_far.py::test_far").await;
    assert!(past.contains("goes past"), "{past}");
}

#[tokio::test]
async fn what_a_test_holds_depends_neither_on_the_order_nor_on_what_else_is_asked() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(
        r,
        "tests/base_test.py",
        "import pytest\n\n\nclass BaseCase:\n    @pytest.fixture\n    def shared(self):\n        return 1\n",
    )
    .await;
    // The module of the base is reached twice: as the module a base is in, and as one
    // the `conftest.py` imports.
    write(
        r,
        "tests/conftest.py",
        "import base_test\n\n\ndef pytest_configure(config):\n    pass\n",
    )
    .await;
    write(
        r,
        "tests/test_one.py",
        "from base_test import BaseCase\n\n\nclass TestOne(BaseCase):\n    def test_a(self, shared):\n        pass\n\n    def test_b(self):\n        pass\n",
    )
    .await;
    let names = [
        "tests/test_one.py::TestOne::test_a",
        "tests/test_one.py::TestOne::test_b",
    ];
    let alone_a = states(r, &names[..1]).await;
    let alone_b = states(r, &names[1..]).await;
    let together = states(r, &names).await;
    assert_eq!(together[0], alone_a[0]);
    assert_eq!(together[1], alone_b[0]);
    assert!(matches!(together[0], ArtifactState::Present(_)));
    let a = text(r, names[0]).await;
    assert_eq!(a.matches("tests/base_test.py\n").count(), 1, "{a}");
    assert!(a.contains("def shared ( self ) :"), "{a}");
    let b = text(r, names[1]).await;
    assert!(!b.contains("def shared"), "{b}");
}

#[tokio::test]
async fn an_edit_makes_stale_only_the_tests_that_hold_what_it_edits() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    let conftest = |a: &str| {
        format!(
            "import pytest\n\n\n@pytest.fixture\ndef a():\n    return {a}\n\n\n@pytest.fixture\ndef b():\n    return 2\n"
        )
    };
    write(r, "dep/conftest.py", &conftest("1")).await;
    write(
        r,
        "dep/test_x.py",
        "def test_uses_a(a):\n    pass\n\n\ndef test_uses_b(b):\n    pass\n",
    )
    .await;
    write(r, "dep/testing_help.py", "def h():\n    return 1\n").await;
    write(
        r,
        "dep/test_y.py",
        "from testing_help import h\n\n\ndef test_y():\n    pass\n",
    )
    .await;
    let names = [
        "dep/test_x.py::test_uses_a",
        "dep/test_x.py::test_uses_b",
        "dep/test_y.py::test_y",
    ];
    let mut before = Vec::new();
    for name in names {
        before.push(text(r, name).await);
    }
    // A fixture of the `conftest.py`: the test that asks for it alone.
    write(r, "dep/conftest.py", &conftest("10")).await;
    assert_ne!(text(r, names[0]).await, before[0]);
    assert_eq!(text(r, names[1]).await, before[1]);
    assert_eq!(text(r, names[2]).await, before[2]);
    // A module of the test side: the test whose file imports it alone.
    write(r, "dep/conftest.py", &conftest("1")).await;
    write(r, "dep/testing_help.py", "def h():\n    return 2\n").await;
    assert_eq!(text(r, names[0]).await, before[0]);
    assert_eq!(text(r, names[1]).await, before[1]);
    assert_ne!(text(r, names[2]).await, before[2]);
}

/// The walk of what the test `function`, which the class `class` of the file
/// `tests/test_x.py` (whose text is `src`) takes from its bases, holds, each path asked
/// for given by `fetched`, to its end.
fn taken_walk(
    src: &str,
    class: &str,
    function: &str,
    fetched: &dyn Fn(&RelPath) -> Fetched,
) -> ToldFrom {
    let own: RelPath = "tests/test_x.py".parse().unwrap();
    let file = Arc::new(PyFile::read(&own, src.as_bytes()).unwrap());
    let Some(at) = file.index.class_named(class) else {
        panic!("{class} is bound by its class");
    };
    let anchor = Anchor::Taken(Taken {
        from: TakenFrom::Class(at),
        function: function.to_owned(),
    });
    let mut step = start(&own, &file, anchor, Reading::V2);
    for _ in 0..64 {
        match step {
            Step::Done(told) => return told,
            Step::Reads { paths, pending } => {
                let read = paths
                    .into_vec()
                    .into_iter()
                    .map(|path| {
                        let got = fetched(&path);
                        (path, got)
                    })
                    .collect();
                step = resume(pending, Reached(read));
            }
        }
    }
    panic!("the walk does not end");
}

const TAKES_X: &str = "from support import Base\n\n\nclass X(Base):\n    pass\n";

#[test]
fn the_def_of_a_test_taken_that_cannot_be_read_or_is_no_test_cannot_be_told() {
    // C6: the file of the class it is taken from cannot be read when held.
    let unread = taken_walk(TAKES_X, "X", "test_more", &|path| {
        if path.as_str() == "tests/support.py" {
            Fetched::Unread(ReadFault::Unreadable("denied".to_owned()))
        } else {
            Fetched::NoFile
        }
    });
    assert!(
        matches!(&unread.told, Told::CannotTell(Untellable::Held { .. })),
        "{:?}",
        unread.told
    );
    // C7: the first class of Python's order that binds the name binds it otherwise
    // than by a test function (a guard: the reading of the bases never takes it).
    let support = "import unittest\n\n\nclass Base(unittest.TestCase):\n    test_more = None\n";
    let otherwise = taken_walk(TAKES_X, "X", "test_more", &|path| {
        if path.as_str() == "tests/support.py" {
            Fetched::Bytes(Arc::from(support.as_bytes()))
        } else {
            Fetched::NoFile
        }
    });
    let Told::CannotTell(why) = &otherwise.told else {
        panic!("{:?}", otherwise.told);
    };
    assert!(
        why.to_string()
            .contains("the class `Base` binds `test_more` otherwise than by a test function"),
        "{why}"
    );
    // Found: its own text is the def of the class it is taken from.
    let defines = "import unittest\n\n\nclass Base(unittest.TestCase):\n    def test_more(self):\n        pass\n";
    let found = taken_walk(TAKES_X, "X", "test_more", &|path| {
        if path.as_str() == "tests/support.py" {
            Fetched::Bytes(Arc::from(defines.as_bytes()))
        } else {
            Fetched::NoFile
        }
    });
    let Told::Text(text) = &found.told else {
        panic!("{:?}", found.told);
    };
    assert!(
        text.starts_with("#@ 15 31 tests/test_x.py\ndef test_more ( self ) :\n\tpass\n"),
        "{text}"
    );
    assert!(found.files.contains(&"tests/support.py".parse().unwrap()));
}
