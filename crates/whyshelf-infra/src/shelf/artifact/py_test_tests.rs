//! Tests of the adapter of the space `py-test`: the contract of an adapter, its preset
//! and what it extracts, and what a name comes to over files.

use std::path::Path;

use sha2::{Digest, Sha256};
use whyshelf_core::domain::nonempty::{NonEmptySet, NonEmptyVec};
use whyshelf_core::domain::shelf::artifact::{
    ArtifactState, ListingPart, NamePrefix, PartRead, Untold,
};

use super::super::Adapter;
use super::super::conformance;
use super::super::file::ScanLimits;
use super::super::test_held::MAX_HELD_FETCHES;
use super::known_tests::{BaseVerdict, Inherits, Switched};
use super::*;

fn n(text: &str) -> ArtifactName {
    ArtifactName::new(text).unwrap()
}

/// The bound of bytes of the files of the conformance test.
const MAX_TEST_FILE: u64 = 512;

/// The tests of the conformance test: one, one in a class, and twins.
const TESTS: &str = "import pytest\n\n\ndef test_one():\n    assert 1 == 1\n\n\nclass TestGroup:\n    def test_inner(self):\n        pass\n\n\ndef test_twin():\n    pass\n\n\ndef test_twin():\n    pass\n";

fn select(include: &[&str]) -> Selection {
    Selection::new(include.iter().map(|s| (*s).to_owned()).collect(), vec![]).unwrap()
}

/// The hook of the conformance test: the tests above, a file that cannot be read, one
/// past the bound, one that nests one past the depth, and a link out of the root.
struct Tests;

impl conformance::Hook for Tests {
    fn space(&self) -> &'static str {
        PY_TEST_SPACE
    }

    fn source(&self) -> &'static str {
        include_str!("py_test.rs")
    }

    fn bounds(&self) -> Vec<&'static str> {
        vec!["a file"]
    }

    fn unread(&self) -> conformance::Unread {
        conformance::Unread::CannotTell
    }

    fn walks_nesting(&self) -> bool {
        true
    }

    fn lists(&self) -> bool {
        true
    }

    fn places(&self) -> bool {
        true
    }

    fn adapter_at(&self, dir: &Path) -> Adapter {
        Adapter::PyTest(PyTestSpace::new(dir.to_path_buf()).with_max_file(MAX_TEST_FILE))
    }

    /// It reads the files of tests themselves.
    async fn basis(&self, _: &Path) -> conformance::Basis {
        conformance::Basis::Sources
    }

    async fn tree(&self, dir: &Path) -> conformance::Tree {
        let root = dir.join("root");
        write(&root, "src/test_a.py", TESTS).await;
        write(&root, "src/locked.py", "def test_t():\n    pass\n").await;
        let pad = "#".repeat(usize::try_from(MAX_TEST_FILE).unwrap());
        write(
            &root,
            "src/big.py",
            &format!("def test_t():\n    pass\n{pad}\n"),
        )
        .await;
        let deep = format!(
            "def test_t():\n    x = {}{}\n",
            "(".repeat(MAX_DEPTH + 1),
            ")".repeat(MAX_DEPTH + 1)
        );
        write(&root, "src/deep.py", &deep).await;
        write(
            &root,
            "src/made.py",
            "from helpers import *\n\n\ndef test_t():\n    pass\n",
        )
        .await;

        let mut tree = conformance::Tree::of(self.adapter_at(&root));
        tree.present = vec![
            n("src/test_a.py::test_one"),
            n("src/test_a.py::TestGroup::test_inner"),
        ];
        tree.absent = vec![n("src/test_a.py::test_missing"), n("src/none.py::test_t")];
        tree.not_names = vec![
            n("src/test_a.py"),
            n("src/a.txt::t"),
            n("src/test_a.py::test_x[1]"),
        ];
        // A test lives in the file it names, there or not.
        let only =
            |file: &str| Placement::Only(NonEmptySet::new(file.parse::<RelPath>().unwrap(), []));
        tree.placed = vec![
            (
                n("src/test_a.py::TestGroup::test_inner"),
                only("src/test_a.py"),
            ),
            (n("src/test_a.py::test_missing"), only("src/test_a.py")),
            (n("src/none.py::test_t"), only("src/none.py")),
        ];
        tree.over_bytes = vec![conformance::OverBytes::Name {
            bound: "a file",
            name: n("src/big.py::test_t"),
        }];
        tree.too_deep = Some(n("src/deep.py::test_t"));
        tree.two_things = Some(n("src/test_a.py::test_twin"));
        tree.prefix = Some((
            PrefixMove::new(
                NamePrefix::new("src/test_a.py::TestGroup").unwrap(),
                NamePrefix::new("src/test_a.py::TestSuite").unwrap(),
            )
            .unwrap(),
            n("src/test_a.py::TestGroup::test_inner"),
            n("src/test_a.py::TestSuite::test_inner"),
        ));
        // The walk of what one test holds has a bound of its own: a chain of helper
        // modules of the test side one past it, which a test reaches from its first, and
        // two tests that reach its last three, one named before that test and one after
        // it.
        let chain = MAX_HELD_FETCHES + 1;
        for i in 0..chain {
            let next = if i + 1 < chain {
                format!("from . import f{}\n", i + 1)
            } else {
                String::new()
            };
            write(
                &root,
                &format!("src/testing/f{i}.py"),
                &format!("{next}VALUE = {i}\n"),
            )
            .await;
        }
        let loads =
            |first: usize| format!("from ..testing import f{first}\n\n\ndef test_t():\n    pass\n");
        write(&root, "src/held/test_a.py", &loads(chain - 3)).await;
        write(&root, "src/held/test_b.py", &loads(0)).await;
        write(&root, "src/held/test_c.py", &loads(chain - 3)).await;
        tree.held = Some(conformance::HeldCase {
            past: n("src/held/test_b.py::test_t"),
            beside: vec![
                n("src/held/test_a.py::test_t"),
                n("src/held/test_c.py::test_t"),
            ],
        });
        // The files are listed through Git: with none here, no listing is made.
        if conformance::git_runs().await {
            conformance::isolated_git(&root, &["init", "-q"]).await;
            tree.listing = Some(conformance::ListCase {
                // The three tests of the file: one, the one in its class, and the twins
                // as one.
                selection: select(&["src/test_a.py"]),
                bad: select(&["/a.py"]),
                bounded: Adapter::PyTest(
                    PyTestSpace::new(root.clone())
                        .with_max_file(MAX_TEST_FILE)
                        .with_limits(ScanLimits {
                            names: 1,
                            ..ScanLimits::default()
                        }),
                ),
                // A star import may make a test: the file is a part, the file whole in
                // the space `file`.
                parts: Some(conformance::PartsCase {
                    selection: select(&["src/made.py"]),
                    of: Adapter::File(file::FileSpace::new(root.clone())),
                }),
            });
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            write(dir, "outside/x.py", "def test_t():\n    pass\n").await;
            // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
            tokio::fs::symlink(dir.join("outside"), root.join("out"))
                .await
                .unwrap();
            tree.outside = Some(n("out/x.py::test_t"));
            // A test read through a link inside the root lives in the link and in the
            // file it leads to.
            // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
            tokio::fs::symlink("test_a.py", root.join("src/link.py"))
                .await
                .unwrap();
            tree.present.push(n("src/link.py::test_one"));
            let both = NonEmptySet::new(
                "src/test_a.py".parse::<RelPath>().unwrap(),
                ["src/link.py".parse::<RelPath>().unwrap()],
            );
            tree.placed
                .push((n("src/link.py::test_one"), Placement::Only(both)));
            tree.linked = Some(n("src/link.py::test_one"));
            let locked = root.join("src/locked.py");
            // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
            tokio::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000))
                .await
                .unwrap();
            // Run as a user every file opens to (root), it is no name to test.
            // arch-lint: allow(readers-read-through-the-state) reason="a test asks whether its tree locks a file"
            if tokio::fs::File::open(&locked).await.is_err() {
                tree.unreadable = Some(n("src/locked.py::test_t"));
            }
        }
        tree
    }
}

#[tokio::test]
async fn the_adapter_keeps_the_contract_of_an_adapter() {
    conformance::check(&Tests).await;
}

fn asks(names: &[&str]) -> SpaceAsks {
    names
        .iter()
        .map(|t| (n(t), BTreeSet::from([Comparison::Bytes])))
        .collect()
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

async fn text(root: &Path, name: &str) -> Option<String> {
    PyTestSpace::new(root.to_path_buf())
        .current(&n(name))
        .await
        .unwrap()
        .map(|b| String::from_utf8(b).unwrap())
}

async fn reading(root: &Path, name: &str) -> ArtifactReading {
    let found = PyTestSpace::new(root.to_path_buf())
        .resolve(&asks(&[name]))
        .await
        .unwrap();
    found[&n(name)].clone()
}

async fn unknown_why(root: &Path, name: &str) -> String {
    match reading(root, name).await.state(&Comparison::Bytes) {
        ArtifactState::Unknown(Untold::Said(why)) => why.as_str().to_owned(),
        other => panic!("{name}: {other:?}"),
    }
}

#[test]
fn the_adapter_offers_the_preset_py_test_for_its_space() {
    assert_eq!(
        presets(),
        BuiltinPresets::from([(
            PresetName::new(PY_TEST_PRESET).unwrap(),
            PresetValues {
                space: Some("py-test".to_owned()),
                compare: Some("bytes".to_owned()),
                ignore: None,
                means: Some(Propagation::Depends),
            }
        )])
    );
    assert_eq!(MAX_FILE_BYTES, ScanLimits::default().file_bytes);
    assert_eq!(std::mem::size_of::<lex::Token>(), 12);
}

/// The built-in presets of the space as released, `(name, space, compare, ignore,
/// means)`: a row is never changed, and a preset of a new name adds one. Written a
/// second time on purpose, and apart from [`presets`], which is the one definition:
/// a change of the preset after release fails here (DEC-53).
type PresetRow = (
    &'static str,
    &'static str,
    &'static str,
    Option<&'static [&'static str]>,
    Propagation,
);
const PRESETS: &[PresetRow] = &[("py-test", "py-test", "bytes", None, Propagation::Depends)];

#[test]
fn the_built_in_presets_of_py_test_keep_their_values() {
    let fixed: BuiltinPresets = PRESETS
        .iter()
        .map(|(name, space, compare, ignore, means)| {
            let values = PresetValues {
                space: Some((*space).to_owned()),
                compare: Some((*compare).to_owned()),
                ignore: ignore.map(|i| i.iter().map(|p| (*p).to_owned()).collect()),
                means: Some(*means),
            };
            (PresetName::new(name).unwrap(), values)
        })
        .collect();
    assert_eq!(fixed.len(), PRESETS.len(), "a name of two rows");
    assert_eq!(
        presets(),
        fixed,
        "a built-in preset's values are fixed once released: add a preset of a new name instead"
    );
}

/// The SHA-256 of `bytes` in hex, of no kind and no version: what a golden row holds.
fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

const SOURCE: &str = r#"import pytest


@pytest.fixture
def test_fixture():
    return 1


@pytest.mark.parametrize("x", [1, 2])
def test_adds(x):
    """Adds one."""
    # A comment inside.
    assert x + 1 > x


async def test_waits():
    await go(f"{x!r:>{w}}")


class TestCart:
    def test_empty(self):
        assert not self.items

    @staticmethod
    def test_static():
        pass

    class TestInner:
        def test_deep(self):
            if flag:
                pass
            else:
                return [
                    1,
                ]


def test_twin():
    return 1


if flag:
    def test_twin():
        return 2
"#;

/// What a golden row expects a fixture to be extracted as: the SHA-256 of the text, or
/// the text itself, which the test hashes and compares, so that a change is shown as
/// text.
enum Expected {
    Sha(&'static str),
    Text(&'static str),
}

/// The context of `tests/test_cart.py` ([`SOURCE`]) for a test of its module level:
/// every other test, the class of tests off its way and the fixture it does not ask
/// for cut.
const CART_TOP: &str = "#@ 18 24 tests/test_cart.py\nimport pytest\nif flag :\n";

/// The context of `tests/test_cart.py` for a test of the class `TestCart` and of the
/// class in it.
const CART_INNER: &str = "#@ 18 60 tests/test_cart.py\nimport pytest\nclass TestCart :\n\tclass TestInner :\nif flag :\n";

/// What the space extracted of each fixture, by the version of [`INTERPRETATION`] it
/// was fixed at, `(version, fixture, expected)`. Append only: a row of a past version
/// is kept, and a change adds the rows of a new version; the rows a release shipped are
/// held to their record (`holds_its_shipped_rows`), and the rows of version 1 are checked
/// against version 1 as the space keeps it ([`EARLIER`], what `resolve_earlier` reads), on
/// every run. Before a release shipped this
/// space, the rows of version 1 were changed in place when the text of a test came to
/// hold what runs with it; the rows whose text did not change are as they were. Written
/// a second time on purpose, and apart from what the space extracts, so that a change
/// of the text of a test fails here.
const EXTRACTED: &[(u32, &str, Expected)] = &[
    (
        1,
        "tests/test_cart.py::test_adds",
        Expected::Text(concat!(
            "#@ 18 90 tests/test_cart.py\n",
            "@ pytest . mark . parametrize ( \"x\" , [ 1 , 2 ] )\n",
            "def test_adds ( x ) :\n",
            "\tassert x + 1 > x\n",
            "#@ 18 24 tests/test_cart.py\nimport pytest\nif flag :\n",
        )),
    ),
    (
        1,
        "tests/test_cart.py::test_waits",
        Expected::Text(concat!(
            "#@ 18 55 tests/test_cart.py\n",
            "async def test_waits ( ) :\n",
            "\tawait go ( f\"{x!r:>{w}}\" )\n",
            "#@ 18 24 tests/test_cart.py\nimport pytest\nif flag :\n",
        )),
    ),
    (
        1,
        "tests/test_cart.py::TestCart::test_empty",
        Expected::Text(concat!(
            "#@ 18 51 tests/test_cart.py\n",
            "def test_empty ( self ) :\n",
            "\tassert not self . items\n",
            "#@ 18 41 tests/test_cart.py\nimport pytest\nclass TestCart :\nif flag :\n",
        )),
    ),
    (
        1,
        "tests/test_cart.py::TestCart::test_static",
        Expected::Text(concat!(
            "#@ 18 43 tests/test_cart.py\n",
            "@ staticmethod\n",
            "def test_static ( ) :\n",
            "\tpass\n",
            "#@ 18 41 tests/test_cart.py\nimport pytest\nclass TestCart :\nif flag :\n",
        )),
    ),
    (
        1,
        "tests/test_cart.py::TestCart::TestInner::test_deep",
        Expected::Text(concat!(
            "#@ 18 68 tests/test_cart.py\n",
            "def test_deep ( self ) :\n",
            "\tif flag :\n",
            "\t\tpass\n",
            "\telse :\n",
            "\t\treturn [ 1 , ]\n",
            "#@ 18 60 tests/test_cart.py\n",
            "import pytest\n",
            "class TestCart :\n",
            "\tclass TestInner :\n",
            "if flag :\n",
        )),
    ),
    (
        1,
        "tests/test_cart.py::test_twin",
        Expected::Text(concat!(
            "#@ 18 61 tests/test_cart.py\n",
            "def test_twin ( ) :\n",
            "\treturn 1\n",
            "\n",
            "def test_twin ( ) :\n",
            "\treturn 2\n",
            "#@ 18 24 tests/test_cart.py\nimport pytest\nif flag :\n",
        )),
    ),
    (
        1,
        "src/test_a.py::test_one",
        Expected::Text(concat!(
            "#@ 13 34 src/test_a.py\n",
            "def test_one ( ) :\n",
            "\tassert 1 == 1\n",
            "#@ 13 14 src/test_a.py\n",
            "import pytest\n",
        )),
    ),
    (
        1,
        "src/test_a.py::TestGroup::test_inner",
        Expected::Text(concat!(
            "#@ 13 32 src/test_a.py\n",
            "def test_inner ( self ) :\n",
            "\tpass\n",
            "#@ 13 32 src/test_a.py\n",
            "import pytest\n",
            "class TestGroup :\n",
        )),
    ),
    (
        1,
        "src/test_a.py::test_twin",
        Expected::Text(concat!(
            "#@ 13 53 src/test_a.py\n",
            "def test_twin ( ) :\n",
            "\tpass\n",
            "\n",
            "def test_twin ( ) :\n",
            "\tpass\n",
            "#@ 13 14 src/test_a.py\n",
            "import pytest\n",
        )),
    ),
    (
        1,
        "lines.py::test_t",
        Expected::Sha("f4330ede6f239b9d25a2923a27963242694281a827c08f924ead6d996dbbb5c8"),
    ),
    (
        1,
        "tests/test_app.py::RunAppTest::test_one",
        Expected::Text(concat!(
            "#@ 17 34 tests/test_app.py\n",
            "def test_one ( ) :\n",
            "\tassert 1 == 1\n",
            "#@ 17 59 tests/test_app.py\n",
            "from support import AppCase\n",
            "class RunAppTest ( AppCase ) :\n",
            "#@ 16 95 tests/support.py\n",
            "import unittest\n",
            "class AppCase ( unittest . TestCase ) :\n",
            "\tdef setUp ( self ) :\n",
            "\t\tself . app = 1\n",
        )),
    ),
    // A test of a class that asks for fixtures: one that overrides a fixture of the
    // `conftest.py` above (both held), one of another name (`name=`), and one bound by
    // an import from a module not of the test side (its `def` alone); a fixture that
    // runs for every test; a fixture no test asks for, cut; a module of the test side
    // it imports (by the word `testing` of its name); a module tried and a package, not
    // held. The frames of other files in the order of their paths.
    (
        1,
        "shop/cart/test_cart.py::TestCart::test_adds",
        Expected::Text(concat!(
            "#@ 22 77 shop/cart/test_cart.py\n",
            "def test_adds ( self , db , user , money ) :\n",
            "\tassert total ( self . n ) == 1\n",
            "#@ 22 172 shop/cart/test_cart.py\n",
            "from shop . models import money\n",
            "from shop . testing_utils import total\n",
            "from shop import models\n",
            "import requests\n",
            "class TestCart :\n",
            "\tdef setup_method ( self ) :\n",
            "\t\tself . n = 1\n",
            "#@ 21 138 shop/cart/conftest.py\n",
            "import pytest\n",
            "@ pytest . fixture\n",
            "def db ( db ) :\n",
            "\treturn db + \"shop\"\n",
            "@ pytest . fixture ( name = \"user\" )\n",
            "def make_user ( ) :\n",
            "\treturn \"u\"\n",
            "#@ 16 122 shop/conftest.py\n",
            "import pytest\n",
            "@ pytest . fixture\n",
            "def db ( ) :\n",
            "\treturn \"root\"\n",
            "@ pytest . fixture ( autouse = True )\n",
            "def clean ( ) :\n",
            "\tyield\n",
            "#@ 14 45 shop/models.py\n",
            "@ pytest . fixture\n",
            "def money ( ) :\n",
            "\treturn 1\n",
            "#@ 21 28 shop/testing_utils.py\n",
            "def total ( n ) :\n",
            "\treturn n\n",
        )),
    ),
    // The same file, a test that asks for no fixture: the fixtures of the
    // `conftest.py` files cut, but the one that runs for every test.
    (
        1,
        "shop/cart/test_cart.py::TestCart::test_other",
        Expected::Text(concat!(
            "#@ 22 32 shop/cart/test_cart.py\n",
            "def test_other ( self ) :\n",
            "\tpass\n",
            "#@ 22 172 shop/cart/test_cart.py\n",
            "from shop . models import money\n",
            "from shop . testing_utils import total\n",
            "from shop import models\n",
            "import requests\n",
            "class TestCart :\n",
            "\tdef setup_method ( self ) :\n",
            "\t\tself . n = 1\n",
            "#@ 21 14 shop/cart/conftest.py\n",
            "import pytest\n",
            "#@ 16 75 shop/conftest.py\n",
            "import pytest\n",
            "@ pytest . fixture ( autouse = True )\n",
            "def clean ( ) :\n",
            "\tyield\n",
            "#@ 21 28 shop/testing_utils.py\n",
            "def total ( n ) :\n",
            "\treturn n\n",
        )),
    ),
    // No context of its own file (every token is its test's): its own text, then the
    // `conftest.py` above it alone.
    (
        1,
        "shop/test_solo.py::test_solo",
        Expected::Text(concat!(
            "#@ 17 34 shop/test_solo.py\n",
            "def test_solo ( db ) :\n",
            "\tassert db\n",
            "#@ 16 122 shop/conftest.py\n",
            "import pytest\n",
            "@ pytest . fixture\n",
            "def db ( ) :\n",
            "\treturn \"root\"\n",
            "@ pytest . fixture ( autouse = True )\n",
            "def clean ( ) :\n",
            "\tyield\n",
        )),
    ),
    // A test a class of another name takes from the test case of the project it is
    // built on (#289): its own text the `def` of that test case, framed under its own
    // file; the class it is built on held, its test cut. Not shipped.
    (
        1,
        "tests/test_orders.py::SqliteOrders::test_total",
        Expected::Text(concat!(
            "#@ 20 45 tests/test_orders.py\n",
            "def test_total ( self ) :\n",
            "\tassert 1 + 1 == 2\n",
            "#@ 20 91 tests/test_orders.py\n",
            "from order_cases import OrderCases\n",
            "class SqliteOrders ( OrderCases ) :\n",
            "\tbackend = \"sqlite\"\n",
            "#@ 20 59 tests/order_cases.py\n",
            "import unittest\n",
            "class OrderCases ( unittest . TestCase ) :\n",
        )),
    ),
    // A test the test case imported in the body of a test class takes (#464): its own
    // text the `def` of that test case, framed under its own file; the class around the
    // import its way, held as context; the file of the test case held, its test cut.
    // Not shipped.
    (
        1,
        "tests/test_order_suite.py::TestOrders::OrderCases::test_total",
        Expected::Text(concat!(
            "#@ 25 45 tests/test_order_suite.py\n",
            "def test_total ( self ) :\n",
            "\tassert 1 + 1 == 2\n",
            "#@ 25 55 tests/test_order_suite.py\n",
            "class TestOrders :\n",
            "\tfrom order_cases import OrderCases\n",
            "#@ 20 59 tests/order_cases.py\n",
            "import unittest\n",
            "class OrderCases ( unittest . TestCase ) :\n",
        )),
    ),
    // Version 2: the text of each fixture above as it was.
    (
        2,
        "lines.py::test_t",
        Expected::Sha("f4330ede6f239b9d25a2923a27963242694281a827c08f924ead6d996dbbb5c8"),
    ),
    (
        2,
        "shop/cart/test_cart.py::TestCart::test_adds",
        Expected::Sha("940f9dfab88d57ec69a710664a5c25df23ead8067e1aa25eab652313c661388a"),
    ),
    (
        2,
        "shop/cart/test_cart.py::TestCart::test_other",
        Expected::Sha("9a4c01b35437511945bb33f29ab8d5410627416d57b5373581d02580d8c72f96"),
    ),
    (
        2,
        "shop/test_solo.py::test_solo",
        Expected::Sha("e3a66695ebd50e5e64eff044b99a9cdcc86a648984e0989df9f82494ef31e2c3"),
    ),
    (
        2,
        "src/test_a.py::TestGroup::test_inner",
        Expected::Sha("cb310bc27d7602ef0ee3437cfddaf7ebe05464be573b1c3e0ba342a45dcd006a"),
    ),
    (
        2,
        "src/test_a.py::test_one",
        Expected::Sha("44a4e800d46b2b34012dd64b6c90ffc6c26744e2ab3b946bc3ca04d2d20f4173"),
    ),
    (
        2,
        "src/test_a.py::test_twin",
        Expected::Sha("00bf69d0d53975e664ea06a2946a62d67fbbf8e8a7d2b429ee5dd7d366eb586e"),
    ),
    (
        2,
        "tests/test_app.py::RunAppTest::test_one",
        Expected::Sha("c4f5eb0c95ff3f132bf14cb769a2e4c3dcd14c340c62634c5e06ba06da5caa16"),
    ),
    (
        2,
        "tests/test_cart.py::TestCart::TestInner::test_deep",
        Expected::Sha("0a49296dde4d88f8f749eebc0b8f873de1812986c7c660af7b66a2ae1c13a06d"),
    ),
    (
        2,
        "tests/test_cart.py::TestCart::test_empty",
        Expected::Sha("8bbff3a7c27532278f8e468687c40fd5e7e4995f13d4866a2978c5611403bf8f"),
    ),
    (
        2,
        "tests/test_cart.py::TestCart::test_static",
        Expected::Sha("81c42f8b655aa5719e50e22b0716a68bc744346268e07a5f84c1a9ef42e459f1"),
    ),
    (
        2,
        "tests/test_cart.py::test_adds",
        Expected::Sha("b267d63717a3fda655352ed0fa1573ada598b0e4bd16bfeef778da4e4b0b3707"),
    ),
    (
        2,
        "tests/test_cart.py::test_twin",
        Expected::Sha("d96dd9e39d8d57cf23cf6d15bea058c41272456c2ff184744be6645c29827f16"),
    ),
    (
        2,
        "tests/test_cart.py::test_waits",
        Expected::Sha("5342411e044f4d3727a32be15d806fcf513865d2a46b69c26ad9bfbd925d1a13"),
    ),
    (
        2,
        "tests/test_orders.py::SqliteOrders::test_total",
        Expected::Sha("2b4bfdef2726b7b330db2d2887c1b5a46643c4b70045d2217c408442ff4536a1"),
    ),
    (
        2,
        "tests/test_order_suite.py::TestOrders::OrderCases::test_total",
        Expected::Sha("0f109ce3d3b480af061fd332aa87dcaf6dccd23b7903cf1bb73169ddec25ff8f"),
    ),
    // Twin classes of one name: the text of the last alone, the one its module holds
    // (#474).
    (
        2,
        "tests/test_shape.py::TestShape::test_area",
        Expected::Text(concat!(
            "#@ 19 35 tests/test_shape.py\n",
            "def test_area ( self ) :\n",
            "\treturn 2\n",
            "#@ 19 18 tests/test_shape.py\n",
            "class TestShape :\n",
        )),
    ),
    // A fixture the body of the class imports (#477): its `def`, in the file it is in.
    (
        2,
        "tests/test_db.py::TestDb::test_reads",
        Expected::Text(concat!(
            "#@ 16 42 tests/test_db.py\n",
            "def test_reads ( self , db ) :\n",
            "\tassert db\n",
            "#@ 16 43 tests/test_db.py\n",
            "class TestDb :\n",
            "\tfrom db_fixtures import db\n",
            "#@ 20 56 tests/db_fixtures.py\n",
            "import pytest\n",
            "@ pytest . fixture\n",
            "def db ( ) :\n",
            "\treturn 1\n",
        )),
    ),
];

/// Twin classes of one name on the module level.
const TWINS: &str = "class TestShape:\n    def test_area(self):\n        return 1\n\n\nclass TestShape:\n    def test_area(self):\n        return 2\n";

/// A test class whose body imports the fixture its test asks for, from a module of the
/// test side with another.
const CLASS_FIXTURE: &str = "class TestDb:\n    from db_fixtures import db\n\n    def test_reads(self, db):\n        assert db\n";

const DB_FIXTURES: &str = "import pytest\n\n\n@pytest.fixture\ndef db():\n    return 1\n\n\n@pytest.fixture\ndef unused():\n    return 2\n";

/// A test case of the project that defines a test, which a class of another name with
/// no test of its own takes (#289).
const ORDER_CASES: &str = "import unittest\n\n\nclass OrderCases(unittest.TestCase):\n    def test_total(self):\n        assert 1 + 1 == 2\n";

/// The `conftest.py` of `shop`: a fixture, one no test asks for, and one that runs for
/// every test.
const SHOP_OUTER: &str = "import pytest\n\n\n@pytest.fixture\ndef db():\n    return \"root\"\n\n\n@pytest.fixture\ndef unused():\n    return 0\n\n\n@pytest.fixture(autouse=True)\ndef clean():\n    yield\n";

/// The `conftest.py` of `shop/cart`: a fixture that overrides the one above, and one
/// asked for by another name than its `def`'s.
const SHOP_INNER: &str = "import pytest\n\n\n@pytest.fixture\ndef db(db):\n    return db + \"shop\"\n\n\n@pytest.fixture(name=\"user\")\ndef make_user():\n    return \"u\"\n";

/// A module of the code tried, not of the test side, with a fixture.
const SHOP_MODELS: &str = "import pytest\n\n\n@pytest.fixture\ndef money():\n    return 1\n\n\ndef price():\n    return 2\n";

/// The tests of `shop/cart`.
const SHOP_CART: &str = "from shop.models import money\nfrom shop.testing_utils import total\nfrom shop import models\nimport requests\n\n\nclass TestCart:\n    def setup_method(self):\n        self.n = 1\n\n    def test_adds(self, db, user, money):\n        assert total(self.n) == 1\n\n    def test_other(self):\n        pass\n";

/// What each fixture is extracted as under the version `current` of the interpretation,
/// against the rows of [`EXTRACTED`] of it: every mismatch (a row of text shown as text), a
/// row of it for each fixture, and a fixture for each row of it. A fixture of which nothing
/// is extracted is no fixture of what is extracted.
fn golden_wrongs(current: u32, extracted: &[(&str, Option<Vec<u8>>)]) -> Vec<String> {
    let mut wrong = Vec::new();
    for (version, fixture, _) in EXTRACTED {
        if *version > INTERPRETATION.get() {
            wrong.push(format!(
                "a row of {fixture:?} of version {version}, past {current}"
            ));
        } else if *version == current && !extracted.iter().any(|(f, _)| f == fixture) {
            wrong.push(format!(
                "a row of version {current} of {fixture:?}, no fixture"
            ));
        }
    }
    for (fixture, bytes) in extracted {
        let Some(bytes) = bytes else {
            wrong.push(format!("{fixture:?}: nothing is extracted of it"));
            continue;
        };
        let now = String::from_utf8_lossy(bytes);
        let row = EXTRACTED
            .iter()
            .find(|(v, f, _)| *v == current && f == fixture);
        match row {
            Some((_, _, Expected::Sha(sha))) if *sha == sha256_hex(bytes) => {}
            Some((_, _, Expected::Sha(sha))) => wrong.push(format!(
                "{fixture:?} was {sha}, now {} of the text {now:?}",
                sha256_hex(bytes)
            )),
            Some((_, _, Expected::Text(text))) => {
                if sha256_hex(text.as_bytes()) != sha256_hex(bytes) {
                    wrong.push(format!("{fixture:?}:\n  was {text:?}\n  now {now:?}"));
                }
            }
            None => wrong.push(format!(
                "{fixture:?} has no row, now: ({current}, {fixture:?}, Expected::Text({now:?})),"
            )),
        }
    }
    wrong
}

/// The fixtures walk the module page: a test's decorators, `def` and suite, comments,
/// blank lines and the docstring left out, one logical line each with its tabs; a
/// test in a class and in a class in a class; a static method; an `async def`; a
/// fixture that is no test; an f-string; twins joined in the order of the file; a test
/// of a class built on a base of the project, which holds that base and its `setUp`;
/// and what runs with a test: the context of its file and of its class, the fixtures it
/// asks for through two `conftest.py` files and an import, one that runs for every
/// test, a module of the test side it imports, and a test whose own file holds nothing
/// else; a test a class of another name takes from the test case of the project it is
/// built on, its own text the `def` of that test case; and a test the test case imported
/// in the body of a test class takes. Each fixture is the name asked.
#[tokio::test]
async fn what_the_py_test_space_extracts_is_fixed_for_its_interpretation() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "tests/test_cart.py", SOURCE).await;
    write(r, "src/test_a.py", TESTS).await;
    write(
        r,
        "lines.py",
        "def test_t():\n    x = (1 +\n         2)\n    y = 3 \\\n        + 4\n    z = 1; w = 2\n",
    )
    .await;
    write(r, "tests/support.py", APP_CASE).await;
    write(
        r,
        "tests/test_app.py",
        "from support import AppCase\n\n\nclass RunAppTest(AppCase):\n    def test_one():\n        assert 1 == 1\n",
    )
    .await;
    write(r, "shop/conftest.py", SHOP_OUTER).await;
    write(r, "shop/cart/conftest.py", SHOP_INNER).await;
    write(r, "shop/models.py", SHOP_MODELS).await;
    write(r, "shop/testing_utils.py", "def total(n):\n    return n\n").await;
    write(r, "shop/cart/test_cart.py", SHOP_CART).await;
    write(
        r,
        "shop/test_solo.py",
        "def test_solo(db):\n    assert db\n",
    )
    .await;
    write(r, "tests/order_cases.py", ORDER_CASES).await;
    write(
        r,
        "tests/test_orders.py",
        "from order_cases import OrderCases\n\n\nclass SqliteOrders(OrderCases):\n    backend = \"sqlite\"\n",
    )
    .await;
    write(
        r,
        "tests/test_order_suite.py",
        "class TestOrders:\n    from order_cases import OrderCases\n",
    )
    .await;
    let names = [
        "tests/test_cart.py::test_adds",
        "tests/test_cart.py::test_waits",
        "tests/test_cart.py::TestCart::test_empty",
        "tests/test_cart.py::TestCart::test_static",
        "tests/test_cart.py::TestCart::TestInner::test_deep",
        "tests/test_cart.py::test_twin",
        "src/test_a.py::test_one",
        "src/test_a.py::TestGroup::test_inner",
        "src/test_a.py::test_twin",
        "lines.py::test_t",
        "tests/test_app.py::RunAppTest::test_one",
        "shop/cart/test_cart.py::TestCart::test_adds",
        "shop/cart/test_cart.py::TestCart::test_other",
        "shop/test_solo.py::test_solo",
        "tests/test_orders.py::SqliteOrders::test_total",
        "tests/test_order_suite.py::TestOrders::OrderCases::test_total",
    ];
    // What version 2 reads otherwise than version 1, which has no row of these.
    write(r, "tests/test_shape.py", TWINS).await;
    write(r, "tests/test_db.py", CLASS_FIXTURE).await;
    write(r, "tests/db_fixtures.py", DB_FIXTURES).await;
    let raised = [
        "tests/test_shape.py::TestShape::test_area",
        "tests/test_db.py::TestDb::test_reads",
    ];
    let space = PyTestSpace::new(r.to_path_buf());
    let mut now = Vec::new();
    for name in names.into_iter().chain(raised) {
        now.push((name, space.current(&n(name)).await.unwrap()));
    }
    let mut earlier = Vec::new();
    for name in names {
        let text = space
            .current_at(Side::After, &n(name), Reading::V1)
            .await
            .unwrap();
        earlier.push((name, text));
    }
    let mut wrong = golden_wrongs(INTERPRETATION.get(), &now);
    wrong.extend(golden_wrongs(EARLIER.get(), &earlier));
    assert!(
        wrong.is_empty(),
        "what the py-test space extracts changed: raise INTERPRETATION and add rows for the new version (keep the old rows)\n{}",
        wrong.join("\n")
    );
}

#[test]
fn holds_its_shipped_rows() {
    use whyshelf_test_support::shipped::{self, OwnerName};
    let rows: Vec<shipped::Row> = EXTRACTED
        .iter()
        .map(|(version, fixture, expected)| {
            let hex = match expected {
                Expected::Sha(sha) => (*sha).to_owned(),
                Expected::Text(text) => sha256_hex(text.as_bytes()),
            };
            shipped::Row::of_hex(*version, fixture, &hex).expect("a row")
        })
        .collect();
    shipped::hold_shipped(OwnerName::new(PY_TEST_SPACE).expect("a name"), &rows);
}

/// What a shelf built before a test held what runs with it sees now, one case for each
/// kind of answer: only a test found changes, and only by what it holds.
#[tokio::test]
async fn an_answer_changes_only_where_what_a_test_holds_changes_it() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "plain.py", "def test_a():\n    pass\n").await;
    write(
        r,
        "held.py",
        "import helpers\n\n\ndef test_a():\n    pass\n",
    )
    .await;
    write(r, "made.py", "def test_a():\n    pass\n\n\nregister()\n").await;
    // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
    tokio::fs::write(r.join("bytes.py"), [0x64u8, 0xff, 0x0a])
        .await
        .unwrap();
    write(r, "tests/test_unbound.py", &run_on("", "Missing")).await;
    write(r, "tests/support.py", APP_CASE).await;
    write(r, "tests/test_app.py", RUN_APP).await;
    write(r, "tests/helpers_test.py", "x = 1\n").await;
    write(
        r,
        "tests/test_places.py",
        "from helpers_test import x\n\n\ndef test_a():\n    pass\n",
    )
    .await;
    let space = PyTestSpace::new(r.to_path_buf());
    // Not a name, absent (no file, or not found), and cannot tell (the file of tests,
    // or something on the way that may make the test): as before.
    assert!(reading(r, "plain.py").await.not_a_name_why().is_some());
    assert_eq!(
        state_of(&space, "none.py::test_a").await,
        ArtifactState::Absent
    );
    assert_eq!(
        state_of(&space, "plain.py::test_b").await,
        ArtifactState::Absent
    );
    assert!(
        why_of(&space, "bytes.py::test_a")
            .await
            .contains("is not UTF-8")
    );
    assert!(
        why_of(&space, "made.py::test_b")
            .await
            .contains("may make one")
    );
    // Not found through a class whose bases the walk of the file reads past its bound:
    // as before.
    let few = PyTestSpace::new(r.to_path_buf()).with_base_bounds(WalkBounds {
        fetches: 1,
        bytes: MAX_BASE_BYTES,
    });
    assert!(
        why_of(&few, "tests/test_app.py::RunAppTest::test_missing")
            .await
            .contains("would ask for more than 1 other files")
    );
    // There, and holding nothing more: the same text, the same hash.
    assert_eq!(
        text(r, "plain.py::test_a").await.unwrap(),
        "def test_a ( ) :\n\tpass\n"
    );
    // There, and holding more: another text, which `current` gives.
    assert_eq!(
        text(r, "held.py::test_a").await.unwrap(),
        "#@ 7 23 held.py\ndef test_a ( ) :\n\tpass\n#@ 7 15 held.py\nimport helpers\n"
    );
    // Found in a class whose base cannot be told: whether pytest collects it cannot be
    // told (#290), before what it holds is read.
    assert!(
        why_of(&space, "tests/test_unbound.py::Run::test_runs")
            .await
            .contains("may not be collected, as a base is bound to nothing")
    );
    // Where it lives: its own file and each file whose tokens it holds.
    let name = n("tests/test_places.py::test_a");
    let placed = space
        .places(Side::After, &BTreeSet::from([name.clone()]))
        .await
        .unwrap();
    assert_eq!(
        placed[&name],
        Placement::Only(NonEmptySet::new(
            "tests/helpers_test.py".parse::<RelPath>().unwrap(),
            ["tests/test_places.py".parse::<RelPath>().unwrap()],
        ))
    );
    // The listing: as before.
    if conformance::git_runs().await {
        conformance::isolated_git(r, &["init", "-q"]).await;
        let listing = space
            .list(Side::After, &select(&["held.py"]), &Vouched::none())
            .await
            .unwrap()
            .answer;
        assert_eq!(
            listing,
            NameListing::All(BTreeSet::from([n("held.py::test_a")]))
        );
    }
}

#[tokio::test]
async fn a_test_found_is_there_with_the_hash_of_its_text() {
    let root = tempfile::tempdir().unwrap();
    let r = root.path();
    write(r, "tests/test_cart.py", SOURCE).await;
    let present = [
        "tests/test_cart.py::test_adds",
        "tests/test_cart.py::test_waits",
        "tests/test_cart.py::TestCart::test_empty",
        "tests/test_cart.py::TestCart::TestInner::test_deep",
    ];
    let found = PyTestSpace::new(r.to_path_buf())
        .resolve(&asks(&present))
        .await
        .unwrap();
    for name in present {
        let text = text(r, name).await.unwrap_or_else(|| panic!("{name}"));
        assert_eq!(
            found[&n(name)],
            ArtifactReading::of_bytes(text.as_bytes(), &BTreeSet::from([Comparison::Bytes]), None),
            "{name}"
        );
    }
    // Its own text, then the context of its file: the other tests, the class off its
    // way and the fixture it does not ask for cut.
    assert_eq!(
        text(r, "tests/test_cart.py::test_adds").await.unwrap(),
        format!(
            "#@ 18 90 tests/test_cart.py\n{}{CART_TOP}",
            "@ pytest . mark . parametrize ( \"x\" , [ 1 , 2 ] )\ndef test_adds ( x ) :\n\tassert x + 1 > x\n"
        )
    );
    assert_eq!(
        text(r, "tests/test_cart.py::TestCart::TestInner::test_deep")
            .await
            .unwrap(),
        format!(
            "#@ 18 68 tests/test_cart.py\n{}{CART_INNER}",
            "def test_deep ( self ) :\n\tif flag :\n\t\tpass\n\telse :\n\t\treturn [ 1 , ]\n"
        )
    );
    // The fixture is no test; a name that is not there is absent.
    for absent in [
        "tests/test_cart.py::test_fixture",
        "tests/test_cart.py::TestCart::test_missing",
        "tests/test_cart.py::TestMissing::test_empty",
        "tests/none.py::test_adds",
    ] {
        assert_eq!(text(r, absent).await, None, "{absent}");
        assert_eq!(
            reading(r, absent).await.state(&Comparison::Bytes),
            ArtifactState::Absent,
            "{absent}"
        );
    }
}

#[tokio::test]
async fn an_edit_of_another_test_keeps_a_text_and_an_edit_of_its_own_changes_it() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(
        r,
        "t.py",
        "def test_a():\n    return 1\n\n\ndef test_b():\n    return 2\n",
    )
    .await;
    let a = text(r, "t.py::test_a").await.unwrap();
    let b = text(r, "t.py::test_b").await.unwrap();
    // The file holds nothing but its tests: a text is the test's own.
    assert_eq!(a, "def test_a ( ) :\n\treturn 1\n");
    write(
        r,
        "t.py",
        "# new\n\ndef test_a():\n    return 1  # same\n\n\ndef test_b():\n    return 3\n",
    )
    .await;
    assert_eq!(text(r, "t.py::test_a").await.unwrap(), a);
    assert_ne!(text(r, "t.py::test_b").await.unwrap(), b);
    // An import of the module runs with every test of it: their texts hold it.
    write(
        r,
        "t.py",
        "import x\n\ndef test_a():\n    return 1\n\n\ndef test_b():\n    return 3\n",
    )
    .await;
    assert_eq!(
        text(r, "t.py::test_a").await.unwrap(),
        "#@ 4 27 t.py\ndef test_a ( ) :\n\treturn 1\n#@ 4 9 t.py\nimport x\n"
    );
}

#[tokio::test]
async fn a_test_not_found_where_something_may_make_it_cannot_be_told_and_says_what() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(
        r,
        "made.py",
        "def test_a():\n    pass\n\n\nsetattr(sys.modules[__name__], \"test_b\", f)\nregister()\n",
    )
    .await;
    assert!(text(r, "made.py::test_a").await.is_some());
    let why = unknown_why(r, "made.py::test_b").await;
    assert_eq!(
        why,
        "made.py has no such test as written, but `setattr ( sys . modules [ __name__ ] , \"test_b\" , f )` at 5:1 may make one (and 1 more), and the file is read, not run"
    );
    write(r, "plain.py", "def test_a():\n    pass\n").await;
    assert_eq!(
        reading(r, "plain.py::test_b")
            .await
            .state(&Comparison::Bytes),
        ArtifactState::Absent
    );
}

#[tokio::test]
async fn a_file_that_cannot_be_read_as_python_cannot_be_told() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "lex.py", "def test_a():\n    x = (\n").await;
    write(r, "indent.py", "def test_a():\n        x = 1\n    y = 2\n").await;
    let nest = "(".repeat(MAX_DEPTH + 1);
    write(r, "deep.py", &format!("x = {nest}\n")).await;
    tokio::fs::write(r.join("bytes.py"), [0x64u8, 0xff, 0xfe, 0x0a])
        .await
        .unwrap();
    let why = unknown_why(r, "lex.py::test_a").await;
    assert!(
        why.starts_with("lex.py does not lex as Python at ") && why.contains("`(` is not closed"),
        "{why}"
    );
    let why = unknown_why(r, "indent.py::test_a").await;
    assert!(why.contains("does not lex as Python at 3:5"), "{why}");
    assert_eq!(
        unknown_why(r, "deep.py::test_a").await,
        "deep.py nests deeper than 128, and is not read further"
    );
    assert_eq!(
        unknown_why(r, "bytes.py::test_a").await,
        "bytes.py is not UTF-8, so it is no Python source read here"
    );
    // The file is lexed whatever the test asked for is, and a test asked of it in a
    // file that does not lex is the same.
    assert!(text(r, "lex.py::test_a").await.is_none());
}

#[tokio::test]
async fn a_hostile_file_is_answered_without_a_crash() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    let long_line = format!("x = [{}]\n", "1, ".repeat(100_000));
    let many_tokens = "f();".repeat(100_000);
    let deep_blocks: String = (0..MAX_DEPTH + 5)
        .map(|i| format!("{}if x:\n", " ".repeat(i)))
        .collect();
    for (name, body) in [
        ("long.py", long_line),
        ("tokens.py", many_tokens),
        ("blocks.py", deep_blocks),
        ("quotes.py", "'''".repeat(1000)),
        ("braces.py", "f'{'".repeat(1000)),
    ] {
        write(r, name, &body).await;
        let found = reading(r, &format!("{name}::test_a")).await;
        let state = found.state(&Comparison::Bytes);
        assert!(
            matches!(state, ArtifactState::Unknown(_) | ArtifactState::Absent),
            "{name}: {state:?}"
        );
    }
}

#[tokio::test]
async fn many_names_of_one_file_are_found_in_one_index() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    let body: String = (0..2000)
        .map(|i| format!("def test_{i}():\n    assert {i}\n\n"))
        .collect();
    write(r, "many.py", &body).await;
    let names: Vec<String> = (0..2000).map(|i| format!("many.py::test_{i}")).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let found = PyTestSpace::new(r.to_path_buf())
        .resolve(&asks(&refs))
        .await
        .unwrap();
    assert_eq!(found.len(), 2000);
    assert!(found.values().all(ArtifactReading::is_present));
}

#[tokio::test]
async fn a_file_through_a_link_out_of_the_root_cannot_be_told() {
    #[cfg(unix)]
    {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("root");
        write(dir.path(), "outside/x.py", "def test_t():\n    pass\n").await;
        write(&root, "t.py", "def test_t():\n    pass\n").await;
        // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
        tokio::fs::symlink(dir.path().join("outside"), root.join("out"))
            .await
            .unwrap();
        let why = unknown_why(&root, "out/x.py::test_t").await;
        assert!(
            why.contains("leads outside the root of the project"),
            "{why}"
        );
        assert!(text(&root, "t.py::test_t").await.is_some());
    }
}

#[tokio::test]
async fn a_text_out_of_the_grammar_is_not_a_name() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    for text in [
        "t.py",
        "t.txt::test_a",
        "t.py::test_a[1]",
        "t.py::1a",
        "t.py::A::class",
        "t.py::",
        "../t.py::test_a",
    ] {
        let state = reading(r, text).await;
        assert!(state.not_a_name_why().is_some(), "{text}: {state:?}");
    }
    let why = reading(r, "t.py::test_a[1]")
        .await
        .not_a_name_why()
        .unwrap()
        .as_str()
        .to_owned();
    assert!(why.contains("parameter id"), "{why}");
    assert!(why.contains("name the function"), "{why}");
}

#[tokio::test]
async fn a_name_with_a_parameter_id_is_placed_nowhere_and_a_test_where_its_file_is() {
    let dir = tempfile::tempdir().unwrap();
    let space = PyTestSpace::new(dir.path().to_path_buf());
    let names: BTreeSet<ArtifactName> = [n("t.py::test_a"), n("t.py::test_a[1]")].into();
    let placed = space.places(Side::After, &names).await.unwrap();
    assert!(matches!(placed[&n("t.py::test_a")], Placement::Only(_)));
    assert!(matches!(
        placed[&n("t.py::test_a[1]")],
        Placement::Unplaced(_)
    ));
}

/// A base of the project that reaches a test case and adds nothing: its own method is
/// no test.
const APP_CASE: &str = "import unittest\n\n\nclass AppCase(unittest.TestCase):\n    def setUp(self):\n        self.app = 1\n";

/// A test file whose class `RunAppTest` is built on [`APP_CASE`], imported from
/// `support`.
const RUN_APP: &str = "from support import AppCase\n\n\nclass RunAppTest(AppCase):\n    def test_runs(self):\n        assert self.app\n";

/// What `name` comes to, read by `space`.
async fn state_of(space: &PyTestSpace, name: &str) -> ArtifactState {
    space.resolve(&asks(&[name])).await.unwrap()[&n(name)].state(&Comparison::Bytes)
}

/// Why `name` cannot be told, read by `space`.
async fn why_of(space: &PyTestSpace, name: &str) -> String {
    match state_of(space, name).await {
        ArtifactState::Unknown(Untold::Said(why)) => why.as_str().to_owned(),
        other => panic!("{name}: {other:?}"),
    }
}

/// A test file whose class `Run` is built on `base`, after the lines `head`.
fn run_on(head: &str, base: &str) -> String {
    format!("{head}\n\n\nclass Run({base}):\n    def test_runs(self):\n        pass\n")
}

#[tokio::test]
async fn a_class_built_on_a_test_case_of_the_project_is_a_test_class() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    // The issue's own case: a base of the project, imported by its module name.
    write(r, "tests/support.py", APP_CASE).await;
    write(r, "tests/test_app.py", RUN_APP).await;
    // Two steps.
    write(
        r,
        "tests/middle.py",
        "from support import AppCase\n\n\nclass Middle(AppCase):\n    pass\n",
    )
    .await;
    write(
        r,
        "tests/test_chain.py",
        &run_on("from middle import Middle", "Middle"),
    )
    .await;
    // Handed on by the `__init__.py` of a package.
    write(r, "pkg/__init__.py", "from .cases import PkgCase\n").await;
    write(
        r,
        "pkg/cases.py",
        "from unittest import TestCase\n\n\nclass PkgCase(TestCase):\n    pass\n",
    )
    .await;
    write(
        r,
        "tests/test_pkg.py",
        &run_on("from pkg import PkgCase", "PkgCase"),
    )
    .await;
    // A test case of `asyncio`.
    write(
        r,
        "tests/async_support.py",
        "import unittest\n\n\nclass AsyncCase(unittest.IsolatedAsyncioTestCase):\n    pass\n",
    )
    .await;
    write(
        r,
        "tests/test_async.py",
        &run_on("from async_support import AsyncCase", "AsyncCase"),
    )
    .await;
    // The same module.
    write(
        r,
        "tests/test_local.py",
        &run_on(
            "import unittest\n\n\nclass LocalCase(unittest.TestCase):\n    pass",
            "LocalCase",
        ),
    )
    .await;
    let space = PyTestSpace::new(r.to_path_buf());
    for (file, class, test) in [
        ("tests/test_app.py", "RunAppTest", "test_runs"),
        ("tests/test_chain.py", "Run", "test_runs"),
        ("tests/test_pkg.py", "Run", "test_runs"),
        ("tests/test_async.py", "Run", "test_runs"),
        ("tests/test_local.py", "Run", "test_runs"),
    ] {
        let there = format!("{file}::{class}::{test}");
        assert!(
            matches!(state_of(&space, &there).await, ArtifactState::Present(_)),
            "{there}"
        );
        for absent in [
            format!("{file}::{class}::test_missing"),
            format!("{file}::test_missing"),
        ] {
            assert_eq!(
                state_of(&space, &absent).await,
                ArtifactState::Absent,
                "{absent}"
            );
        }
    }
}

#[tokio::test]
async fn a_base_that_cannot_be_told_leaves_a_test_not_found_unknown_with_why() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "tests/support.py", APP_CASE).await;
    write(r, "tests/no_lex.py", "class Base(\n").await;
    // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
    tokio::fs::write(r.join("tests/no_utf.py"), [0x63u8, 0xff, 0x0a])
        .await
        .unwrap();
    write(
        r,
        "tests/cyc_a.py",
        "from cyc_b import B\n\n\nclass A(B):\n    pass\n",
    )
    .await;
    write(
        r,
        "tests/cyc_b.py",
        "from cyc_a import A\n\n\nclass B(A):\n    pass\n",
    )
    .await;
    write(r, "tests/cyc_self.py", "class Loop(Loop):\n    pass\n").await;
    write(r, "tests/star_mod.py", "from helpers import *\n").await;
    write(r, "tests/amb.py", "class Base:\n    pass\n").await;
    write(r, "tests/amb/__init__.py", "class Base:\n    pass\n").await;
    write(r, "tests/dup.py", "class Base:\n    pass\n").await;
    write(r, "dup.py", "class Base:\n    pass\n").await;
    // A chain one class deeper than the bases are followed, and one as deep.
    let chain = |deep: usize| {
        let mut src = String::from("import unittest\n\n\nclass B0(unittest.TestCase):\n    pass\n");
        for i in 1..deep {
            src.push_str(&format!("\n\nclass B{i}(B{}):\n    pass\n", i - 1));
        }
        src.push_str(&run_on("", &format!("B{}", deep - 1)));
        src
    };
    write(r, "tests/test_deep.py", &chain(MAX_BASE_HOPS + 1)).await;
    write(r, "tests/test_as_deep.py", &chain(MAX_BASE_HOPS)).await;
    let space = PyTestSpace::new(r.to_path_buf());
    assert_eq!(
        state_of(&space, "tests/test_as_deep.py::Run::test_missing").await,
        ArtifactState::Absent
    );
    for (case, head, base, said) in [
        // The name imported does not start with `Test`: an import of a name that starts
        // with `Test` is a statement that may make a test, which would be said first.
        (
            "not_in_project",
            "from framework.testing import AppCase",
            "AppCase",
            "tests/test_not_in_project.py has no such test as written, but `class Run ( AppCase )` at 4:1 may make one, as a base is imported from a module that is no file of the project, and the file is read, not run",
        ),
        (
            "no_utf",
            "from no_utf import Base",
            "Base",
            "tests/no_utf.py is not UTF-8, so it is no Python source read here",
        ),
        (
            "no_lex",
            "from no_lex import Base",
            "Base",
            "tests/no_lex.py does not lex as Python",
        ),
        (
            "unbound",
            "",
            "Missing",
            "a base is bound to nothing on the module level",
        ),
        (
            "not_a_class",
            "Base = make()",
            "Base",
            "a base is bound to no class, to a value not read, or to one of several things",
        ),
        (
            "cycle",
            "from cyc_a import A",
            "A",
            "the bases come back to a class or a name already on the way",
        ),
        (
            "cycle_one",
            "from cyc_self import Loop",
            "Loop",
            "the bases come back to a class or a name already on the way",
        ),
        (
            "past_root",
            "from ...up import Base",
            "Base",
            "a base is imported from above the root of the project",
        ),
        (
            "ambiguous",
            "from amb import Base",
            "Base",
            "a base is imported from a module that more than one file of the project may be",
        ),
        (
            "ambiguous_roots",
            "from dup import Base",
            "Base",
            "a base is imported from a module that more than one file of the project may be",
        ),
        // The module the base is imported from binds nothing of that name, and imports
        // `*`.
        (
            "starred",
            "from star_mod import Base",
            "Base",
            "`class Run ( Base )` at 4:1 may make one, as a base may be bound by `from … import *`, and the file is read, not run",
        ),
    ] {
        let file = format!("tests/test_{case}.py");
        write(r, &file, &run_on(head, base)).await;
        let why = why_of(&space, &format!("{file}::Run::test_missing")).await;
        assert!(why.contains(said), "{case}: {why}");
        // The test found is there when the base is outside the project; a base of the
        // project not read to its end leaves untold whether pytest collects its class
        // (#290).
        let found = format!("{file}::Run::test_runs");
        if case == "not_in_project" {
            assert!(
                matches!(state_of(&space, &found).await, ArtifactState::Present(_)),
                "{case}"
            );
        } else {
            let why = why_of(&space, &found).await;
            assert!(
                why.contains(&format!(
                    "{file} has the test as written, but `class Run ( {base} )` at 4:1 may not be collected, as "
                )),
                "{case}: {why}"
            );
        }
    }
    let why = why_of(&space, "tests/test_deep.py::Run::test_missing").await;
    assert!(
        why.contains(&format!(
            "the bases go more than {MAX_BASE_HOPS} steps deep"
        )),
        "{why}"
    );
    // A base bound in the body of the class around it.
    write(
        r,
        "tests/test_shadowed.py",
        "from support import AppCase\n\n\nclass TestOuter:\n    AppCase = None\n\n    class TestIn(AppCase):\n        def test_x(self):\n            pass\n\n    def test_o(self):\n        pass\n",
    )
    .await;
    assert_eq!(
        why_of(
            &space,
            "tests/test_shadowed.py::TestOuter::TestIn::test_missing"
        )
        .await,
        "tests/test_shadowed.py has no such test as written, but `class TestIn ( AppCase )` at 7:5 may make one, as a base is bound in the body of the class `TestOuter` around it, which is not followed, and the file is read, not run"
    );

    // A module larger than a file may be.
    write(
        r,
        "tests/big.py",
        &format!("class Base:\n    pass\n# {}\n", "x".repeat(300)),
    )
    .await;
    write(
        r,
        "tests/test_big.py",
        &run_on("from big import Base", "Base"),
    )
    .await;
    let small = PyTestSpace::new(r.to_path_buf()).with_max_file(200);
    let why = why_of(&small, "tests/test_big.py::Run::test_missing").await;
    assert!(
        why.contains("tests/big.py is larger than 200 bytes"),
        "{why}"
    );

    // Past the bounds of the walk: the files it asks for (the basedir is one), and the
    // bytes of them it uses.
    write(r, "tests/test_bounds.py", RUN_APP).await;
    let name = "tests/test_bounds.py::RunAppTest::test_missing";
    let few = PyTestSpace::new(r.to_path_buf()).with_base_bounds(WalkBounds {
        fetches: 1,
        bytes: MAX_BASE_BYTES,
    });
    let why = why_of(&few, name).await;
    assert!(
        why.contains("the walk of the file would ask for more than 1 other files"),
        "{why}"
    );
    let short = PyTestSpace::new(r.to_path_buf()).with_base_bounds(WalkBounds {
        fetches: MAX_BASE_FETCHES,
        bytes: 10,
    });
    let why = why_of(&short, name).await;
    assert!(
        why.contains("the walk of the file would read more than 10 bytes of other files"),
        "{why}"
    );
    // Within them, the same file is a test class.
    assert_eq!(state_of(&space, name).await, ArtifactState::Absent);

    // A module through a link out of the root.
    #[cfg(unix)]
    {
        let apart = tempfile::tempdir().unwrap();
        let root = apart.path().join("root");
        write(apart.path(), "outside/base.py", "class Base:\n    pass\n").await;
        write(
            &root,
            "tests/test_out.py",
            &run_on("from out.base import Base", "Base"),
        )
        .await;
        // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
        tokio::fs::symlink(apart.path().join("outside"), root.join("tests/out"))
            .await
            .unwrap();
        let why = why_of(
            &PyTestSpace::new(root.clone()),
            "tests/test_out.py::Run::test_missing",
        )
        .await;
        assert!(
            why.contains("leads outside the root of the project"),
            "{why}"
        );
    }
}

#[tokio::test]
async fn a_test_a_class_takes_from_a_test_case_of_its_bases_is_there() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(
        r,
        "tests/support.py",
        "import unittest\n\n\nclass WithTests(unittest.TestCase):\n    def test_inherited(self):\n        pass\n",
    )
    .await;
    write(
        r,
        "tests/test_app.py",
        &run_on("from support import WithTests", "WithTests"),
    )
    .await;
    let space = PyTestSpace::new(r.to_path_buf());
    for name in [
        "tests/test_app.py::Run::test_runs",
        "tests/test_app.py::Run::test_inherited",
    ] {
        assert!(
            matches!(state_of(&space, name).await, ArtifactState::Present(_)),
            "{name}"
        );
    }
    assert_eq!(
        state_of(&space, "tests/test_app.py::Run::test_missing").await,
        ArtifactState::Absent
    );
}

/// What a name of the file `src` comes to with no base read: there with its text,
/// absent, or not told.
enum Before {
    There(String),
    Absent,
    Unknown,
}

fn before(src: &str, name: &str) -> Before {
    before_as(src, name, Reading::V2)
}

/// What the test `name` holds under version 1 of the interpretation.
async fn earlier_text(space: &PyTestSpace, name: &str) -> String {
    let bytes = space
        .current_at(Side::After, &n(name), Reading::V1)
        .await
        .unwrap();
    String::from_utf8(bytes.unwrap()).unwrap()
}

/// [`before`], under the interpretation `reading`.
fn before_as(src: &str, name: &str, reading: Reading) -> Before {
    let tokens = lex(src).unwrap();
    let wanted = TestName::parse(name).unwrap().wanted().unwrap();
    match Index::of(&tokens).find_as(&wanted, &Lineages::default(), reading) {
        Found::Text(spans) => Before::There(text::of(&tokens, &spans)),
        Found::Absent => Before::Absent,
        // Never with no base read.
        Found::CannotTell(_) | Found::Taken(_) => Before::Unknown,
    }
}

/// The own text of the test `name` of the file `src`, found only with the bases of its
/// outermost class read, to a test case that adds nothing: made of the spans found
/// with them.
fn found_late(src: &str, name: &str) -> String {
    let tokens = lex(src).unwrap();
    let index = Index::of(&tokens);
    let wanted = TestName::parse(name).unwrap().wanted().unwrap();
    let Some(at) = index.class_named(wanted.classes[0].as_str()) else {
        panic!("{name}: its class is bound by `class`");
    };
    let lineages = BaseVerdict::TestCase {
        inherits: Inherits::Nothing,
        switch: Switched::AsToday,
    }
    .under(&index, at);
    assert!(
        matches!(before(src, name), Before::Absent | Before::Unknown),
        "{name} is not found without the bases read"
    );
    match index.find(&wanted, &lineages) {
        Found::Text(spans) => text::of(&tokens, &spans),
        other => panic!("{name}: {other:?}"),
    }
}

/// The verdicts a base `Base` may come to, `(verdict, the line that binds it, the
/// module it is imported from)`: a test case that adds nothing, a plain class that adds
/// nothing, a test case and a plain class that add a test by name (`test_more`), a plain
/// class that holds a nested test class, one switched off; and two that cannot be told,
/// a module of no file and a name bound by nothing.
const VERDICTS: &[(&str, &str, Option<&str>)] = &[
    (
        "tc_ok",
        "from tc_ok import Base",
        Some("import unittest\n\n\nclass Base(unittest.TestCase):\n    pass\n"),
    ),
    (
        "plain_ok",
        "from plain_ok import Base",
        Some("class Base:\n    pass\n"),
    ),
    (
        "tc_adds",
        "from tc_adds import Base",
        Some(
            "import unittest\n\n\nclass Base(unittest.TestCase):\n    def test_more(self):\n        pass\n",
        ),
    ),
    (
        "plain_adds",
        "from plain_adds import Base",
        Some("class Base:\n    def test_more(self):\n        pass\n"),
    ),
    (
        "plain_nested",
        "from plain_nested import Base",
        Some("class Base:\n    class TestInner:\n        def test_x(self):\n            pass\n"),
    ),
    (
        "off",
        "from off import Base",
        Some("import unittest\n\n\nclass Base(unittest.TestCase):\n    __test__ = False\n"),
    ),
    ("missing", "from missing import Base", None),
    ("unbound", "", None),
];

/// What a name not found comes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unfound {
    Absent,
    Unknown,
}

/// A row of the table of the module page, each class built on `Base`: what its file
/// comes to under a verdict that changes nothing (for every row but C, as without its
/// bases read; for row C, under a base that leaves it not entered, or that may add),
/// and the verdicts that change it.
struct Row {
    row: &'static str,
    class: &'static str,
    body: &'static str,
    /// Whether its `test_a` is found without the bases read.
    there: bool,
    /// What its `test_missing` (and `TestIn::test_missing`, but under the verdicts of
    /// `case_by`) comes to under a verdict that changes nothing: for row C, cannot tell,
    /// as under a base not read to its end or bound to nothing (and, for `test_missing`,
    /// a test case that may add).
    missing: Unfound,
    /// Whether a listing lists the file whole under a verdict that changes nothing: for
    /// row C, a part, as under those same bases.
    whole: bool,
    /// The verdicts that make `test_missing` absent and the file whole.
    promoted_by: &'static [&'static str],
    /// The verdicts that take the class out (#290): its `test_a` absent too.
    off_by: &'static [&'static str],
    /// The verdicts under which its `test_a`, found, cannot be told: a base bound to
    /// nothing (`unbound`), which leaves untold whether pytest collects the class, and
    /// a class whose bases Python cannot order (any other), for what it holds. Under
    /// every other verdict it is there.
    untold: &'static [&'static str],
    /// The verdicts under which its `test_a`, not found without the bases read, is
    /// found with them (row C): the class is entered for its own functions only, so its
    /// `TestIn::test_missing` is absent.
    late_by: &'static [&'static str],
    /// The verdicts that leave the class out, as it is without its bases (row C on
    /// bases that reach no test case): every name through it absent, its file whole.
    out_by: &'static [&'static str],
    /// The verdicts under which the class is a unittest test case (a trusted base of its
    /// own, or bases that reach one), entered for its own functions and those it takes
    /// only (#455): its `TestIn::test_missing` absent unless the import on the way may
    /// make `TestIn`, and a listing lists no name of `TestIn`.
    case_by: &'static [&'static str],
}

/// Switched off (S), no such base (O), a trusted base too (D), a test name (N1), a test
/// name and a constructor (C), another name and a test (M), another name and no test
/// (X).
const ROWS: &[Row] = &[
    Row {
        row: "s",
        class: "TestS",
        body: "class TestS(Base):\n    __test__ = False\n\n    def test_a(self):\n        pass\n",
        there: false,
        missing: Unfound::Absent,
        whole: true,
        promoted_by: &[],
        off_by: &[],
        untold: &[],
        late_by: &[],
        out_by: &[],
        case_by: &[],
    },
    Row {
        row: "o",
        class: "TestO",
        body: "class TestO(object):\n    def test_a(self):\n        pass\n",
        there: true,
        missing: Unfound::Absent,
        whole: true,
        promoted_by: &[],
        off_by: &[],
        untold: &[],
        late_by: &[],
        out_by: &[],
        case_by: &[],
    },
    // A test case of `unittest` first, then a base that is one: Python cannot order
    // them either. Switched off through `Base`, it is no test class (and, with no
    // order, it is never made). A unittest test case by its trusted base, it enters no
    // nested class under any verdict but those that take it out or leave it untold
    // (#455).
    Row {
        row: "d",
        class: "DCase",
        body: "class DCase(unittest.TestCase, Base):\n    def test_a(self):\n        pass\n\n    class TestIn:\n        def test_x(self):\n            pass\n",
        there: true,
        missing: Unfound::Unknown,
        whole: false,
        promoted_by: &["tc_ok", "plain_ok", "tc_adds", "plain_adds"],
        off_by: &["off"],
        untold: &["tc_ok", "tc_adds", "unbound"],
        late_by: &[],
        out_by: &[],
        case_by: &[
            "tc_ok",
            "plain_ok",
            "tc_adds",
            "plain_adds",
            "plain_nested",
            "missing",
        ],
    },
    Row {
        row: "n1",
        class: "TestN",
        body: "class TestN(Base):\n    def test_a(self):\n        pass\n\n    class TestIn:\n        def test_x(self):\n            pass\n",
        there: true,
        missing: Unfound::Unknown,
        whole: false,
        promoted_by: &["tc_ok", "plain_ok", "tc_adds"],
        off_by: &["off"],
        untold: &["unbound"],
        late_by: &[],
        out_by: &[],
        case_by: &["tc_ok", "tc_adds"],
    },
    // Not found without its bases; with them, entered for its own functions only where
    // they reach a test case, left out where they reach none, and not entered where they
    // cannot be told.
    Row {
        row: "c",
        class: "TestC",
        body: "class TestC(Base):\n    def __init__(self, *args, **kwargs):\n        super().__init__(*args, **kwargs)\n\n    def test_a(self):\n        pass\n\n    class TestIn:\n        def test_x(self):\n            pass\n",
        there: false,
        missing: Unfound::Unknown,
        whole: false,
        promoted_by: &["tc_ok", "tc_adds"],
        off_by: &["off"],
        untold: &[],
        late_by: &["tc_ok", "tc_adds"],
        out_by: &["plain_ok", "plain_adds", "plain_nested"],
        case_by: &["tc_ok", "tc_adds"],
    },
    Row {
        row: "m",
        class: "Maybe",
        body: "class Maybe(Base):\n    def test_a(self):\n        pass\n\n    class TestIn:\n        def test_x(self):\n            pass\n",
        there: true,
        missing: Unfound::Unknown,
        whole: false,
        promoted_by: &["tc_ok", "tc_adds"],
        off_by: &["off"],
        untold: &["unbound"],
        late_by: &[],
        out_by: &[],
        case_by: &["tc_ok", "tc_adds"],
    },
    // Row X (#289): read in the second stage; a test case through its bases only where
    // they reach one, entered for its own functions and those it takes, never a nested
    // class. Under these verdicts every name through it but those it takes is absent.
    Row {
        row: "x",
        class: "NoDefs",
        body: "class NoDefs(Base):\n    class TestIn:\n        def test_x(self):\n            pass\n",
        there: false,
        missing: Unfound::Absent,
        whole: true,
        promoted_by: &[],
        off_by: &[],
        untold: &[],
        late_by: &[],
        out_by: &[],
        case_by: &["tc_ok", "tc_adds"],
    },
];

#[tokio::test]
async fn no_row_of_the_table_changes_an_answer_that_can_be_pinned() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    for (verdict, _, module) in VERDICTS {
        if let Some(text) = module {
            write(r, &format!("tests/{verdict}.py"), text).await;
        }
    }
    let lists = conformance::git_runs().await;
    if lists {
        conformance::isolated_git(r, &["init", "-q"]).await;
    }
    let space = PyTestSpace::new(r.to_path_buf());
    let bytes = BTreeSet::from([Comparison::Bytes]);
    // Each row is written twice: built on `Base`, and on `Base` imported under a name
    // that starts with `Test` (#280).
    for (row, verdict, head, aliased) in ROWS.iter().flat_map(|row| {
        VERDICTS.iter().flat_map(move |(verdict, head, _)| {
            [false, true].map(|aliased| (row, *verdict, *head, aliased))
        })
    }) {
        // `unbound` has no import line: built on `TestBase`, it is the same file as
        // built on `Base`, bound to nothing.
        if aliased && head.is_empty() {
            continue;
        }
        let (file, src) = if aliased {
            (
                format!("tests/test_{}_{verdict}_as.py", row.row),
                format!(
                    "import unittest\n{head} as TestBase\n\n\n{}",
                    row.body.replace("Base)", "TestBase)")
                ),
            )
        } else {
            (
                format!("tests/test_{}_{verdict}.py", row.row),
                format!("import unittest\n{head}\n\n\n{}", row.body),
            )
        };
        write(r, &file, &src).await;
        let promoted = row.promoted_by.contains(&verdict);
        let off = row.off_by.contains(&verdict);
        let late = row.late_by.contains(&verdict);
        let out = row.out_by.contains(&verdict);
        let case_nested = row.case_by.contains(&verdict);
        // The import is read as the class pytest collects under `TestBase`, whether or
        // not a class read is built on it (#449): it goes only where `TestBase` adds
        // nothing, or adds a test by name to a test case (then its name), and runs no
        // `runTest`, or is switched off.
        let kept = aliased && !["tc_ok", "plain_ok", "tc_adds", "off"].contains(&verdict);
        // Row X on a class of a library, which may define a test asked by its name: not
        // told, though the file is whole and no class nested in it is entered.
        let library = (row.row, verdict) == ("x", "missing");
        let class = row.class;
        let case = format!(
            "{} × {verdict}{}",
            row.row,
            if aliased { " as TestBase" } else { "" }
        );

        // Found: there, its first frame the text it has without its bases read, then
        // what it holds; or, as the table says, it cannot be told for what it holds
        // (a base bound to nothing, or bases Python cannot order).
        let found = format!("{file}::{class}::test_a");
        let after = space.resolve(&asks(&[found.as_str()])).await.unwrap()[&n(&found)].clone();
        if row.there && off {
            // Taken out by its bases (#290): absent, though found without them.
            assert_eq!(
                after.state(&Comparison::Bytes),
                ArtifactState::Absent,
                "{case}"
            );
        } else if row.there {
            let Before::There(text) = before(&src, &found) else {
                panic!("{case}: test_a is found without the bases read");
            };
            let now = space.current(&n(&found)).await.unwrap();
            if row.untold.contains(&verdict) {
                assert_eq!(now, None, "{case}");
                let ArtifactState::Unknown(Untold::Said(why)) = after.state(&Comparison::Bytes)
                else {
                    panic!("{case}: {after:?}");
                };
                // A base bound to nothing leaves untold whether pytest collects the class
                // (#290).
                let said = if verdict == "unbound" {
                    assert!(
                        why.as_str().starts_with(&format!(
                            "{file} has the test as written, but `class {class} ("
                        )),
                        "{case}: {why}"
                    );
                    "may not be collected, as a base is bound to nothing on the module level"
                        .to_owned()
                } else {
                    format!(
                        "the classes the class `{class}` of {file} is built on have no order Python can make"
                    )
                };
                assert!(why.as_str().contains(&said), "{case}: {why}");
            } else {
                let Some(now) = now else {
                    panic!("{case}: test_a is there: {after:?}");
                };
                let now = String::from_utf8(now).unwrap();
                let own = format!("#@ {} {} {file}\n{text}", file.len(), text.len());
                assert!(now.starts_with(&own), "{case}: {now:?}");
                assert_eq!(
                    after,
                    ArtifactReading::of_bytes(now.as_bytes(), &bytes, None),
                    "{case}"
                );
            }
        } else if late {
            // Found only with its bases read (row C): there, its first frame the text
            // made of the spans found with them, then what it holds.
            let text = found_late(&src, &found);
            let Some(now) = space.current(&n(&found)).await.unwrap() else {
                panic!("{case}: test_a is there: {after:?}");
            };
            let now = String::from_utf8(now).unwrap();
            let own = format!("#@ {} {} {file}\n{text}", file.len(), text.len());
            assert!(now.starts_with(&own), "{case}: {now:?}");
            assert_eq!(
                after,
                ArtifactReading::of_bytes(now.as_bytes(), &bytes, None),
                "{case}"
            );
        } else if kept || library || (row.missing == Unfound::Unknown && !off && !out) {
            // The import on the way may make the class, a class of a library may define the
            // test, or the class is not entered.
            assert!(
                matches!(after.state(&Comparison::Bytes), ArtifactState::Unknown(_)),
                "{case}: {after:?}"
            );
        } else {
            assert_eq!(
                after.state(&Comparison::Bytes),
                ArtifactState::Absent,
                "{case}"
            );
        }

        // Not found: as the table says, and cannot be told where the import stays.
        let expected = if kept {
            Unfound::Unknown
        } else if promoted || off || out {
            Unfound::Absent
        } else {
            row.missing
        };
        for segments in ["test_missing", "TestIn::test_missing"] {
            let name = format!("{file}::{class}::{segments}");
            let state = state_of(&space, &name).await;
            // A unittest test case, entered for its own functions only, enters no nested
            // class (row C found late, and row d by its trusted base, among them), and
            // nothing of it may make one: absent, unless the import on the way may.
            let expected = if case_nested && !kept && segments.starts_with("TestIn") {
                Unfound::Absent
            } else if library && !segments.starts_with("TestIn") {
                Unfound::Unknown
            } else {
                expected
            };
            match expected {
                Unfound::Absent => assert_eq!(state, ArtifactState::Absent, "{case}: {name}"),
                Unfound::Unknown => {
                    let ArtifactState::Unknown(Untold::Said(why)) = &state else {
                        panic!("{case}: {name}: {state:?}");
                    };
                    // A test is never found only once the bases are read.
                    assert!(
                        !why.as_str().contains("only once the bases"),
                        "{case}: {why}"
                    );
                }
            }
        }

        // Taken from its bases (#289): a test case whose bases add `test_more` by name
        // takes it, there with a text and listed; under an import that stays too. Row d
        // on a test case cannot be told for what it holds (no order of its classes).
        let taken = matches!(
            (row.row, verdict),
            ("n1" | "c" | "m" | "x", "tc_adds") | ("d", "plain_adds")
        );
        let more = format!("{file}::{class}::test_more");
        if taken {
            assert!(
                matches!(state_of(&space, &more).await, ArtifactState::Present(_)),
                "{case}: {more}"
            );
        }
        // Under the name the import binds, the test case takes it too (#449).
        let imported = format!("{file}::TestBase::test_more");
        if aliased && verdict == "tc_adds" {
            assert!(
                matches!(state_of(&space, &imported).await, ArtifactState::Present(_)),
                "{case}: {imported}"
            );
        }
        // Row d on a test case that adds `test_more`: taken in the index, but its classes
        // have no order Python can make, so its text cannot be told; a listing, which
        // reads no text, lists it (Known limits).
        let unordered = (row.row, verdict) == ("d", "tc_adds");
        if unordered {
            let ArtifactState::Unknown(Untold::Said(why)) = state_of(&space, &more).await else {
                panic!("{case}: {more} cannot be told");
            };
            assert!(
                why.as_str().contains("no order Python can make"),
                "{case}: {why}"
            );
        }

        // The listing: whole as the table says, never whole to a part; a part where
        // the import stays.
        if lists {
            let listing = space
                .list(Side::After, &select(&[file.as_str()]), &Vouched::none())
                .await
                .unwrap()
                .answer;
            if !kept && (row.whole || promoted || off || out) {
                assert!(
                    matches!(listing, NameListing::All(_)),
                    "{case}: {listing:?}"
                );
                // A class taken out, or left out, lists none of its names.
                if let (true, NameListing::All(names)) = (off || out, &listing) {
                    assert!(
                        !names.iter().any(|name| name.as_str().contains(class)),
                        "{case}: {listing:?}"
                    );
                }
                // A class entered for its own functions only lists them, and no name
                // of a class nested in it.
                if let (true, NameListing::All(names)) = (late, &listing) {
                    assert!(names.contains(&n(&found)), "{case}: {listing:?}");
                }
                if let (true, NameListing::All(names)) = (case_nested, &listing) {
                    assert!(
                        !names.iter().any(|name| name.as_str().contains("TestIn")),
                        "{case}: {listing:?}"
                    );
                }
                if let (true, NameListing::All(names)) = (taken || unordered, &listing) {
                    assert!(names.contains(&n(&more)), "{case}: {listing:?}");
                }
                if let (true, NameListing::All(names)) = (aliased && verdict == "tc_adds", &listing)
                {
                    assert!(names.contains(&n(&imported)), "{case}: {listing:?}");
                }
            } else {
                assert!(
                    matches!(listing, NameListing::Parted { .. }),
                    "{case}: {listing:?}"
                );
            }
        }
    }
}

#[tokio::test]
async fn a_plain_base_with_a_nested_test_class_keeps_the_header_a_maker() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(
        r,
        "tests/nested.py",
        "class PlainBase:\n    class TestInner:\n        def test_x(self):\n            pass\n",
    )
    .await;
    write(
        r,
        "tests/test_foo.py",
        "from nested import PlainBase\n\n\nclass TestFoo(PlainBase):\n    def test_own(self):\n        pass\n",
    )
    .await;
    let space = PyTestSpace::new(r.to_path_buf());
    // pytest collects the test class nested in a base: it cannot be told here.
    for name in [
        "tests/test_foo.py::TestFoo::TestInner::test_x",
        "tests/test_foo.py::TestFoo::test_missing",
    ] {
        let why = why_of(&space, name).await;
        assert!(
            why.contains("may make one, as a base it is built on may add a test"),
            "{name}: {why}"
        );
    }
}

#[tokio::test]
async fn a_directly_trusted_class_with_a_constructor_and_a_mixin_stays_a_test_class() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "tests/mixins.py", "class Mixin:\n    pass\n").await;
    write(
        r,
        "tests/test_foo.py",
        "import unittest\n\nfrom mixins import Mixin\n\n\nclass FooTest(unittest.TestCase, Mixin):\n    def __init__(self, *a):\n        pass\n\n    def test_a(self):\n        pass\n",
    )
    .await;
    let space = PyTestSpace::new(r.to_path_buf());
    assert!(matches!(
        state_of(&space, "tests/test_foo.py::FooTest::test_a").await,
        ArtifactState::Present(_)
    ));
    assert_eq!(
        state_of(&space, "tests/test_foo.py::FooTest::test_missing").await,
        ArtifactState::Absent
    );
}

/// pytest's collector of a unittest case yields only the names unittest's loader gives,
/// never a class nested in the test case (#455).
#[tokio::test]
async fn a_directly_trusted_class_with_a_mixin_enters_no_nested_class() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "tests/mixins.py", "class Mixin:\n    pass\n").await;
    write(
        r,
        "tests/test_foo.py",
        "import unittest\n\nfrom mixins import Mixin\n\n\nclass Foo(unittest.TestCase, Mixin):\n    class TestIn:\n        def test_x(self):\n            pass\n",
    )
    .await;
    let space = PyTestSpace::new(r.to_path_buf());
    assert_eq!(
        state_of(&space, "tests/test_foo.py::Foo::TestIn::test_x").await,
        ArtifactState::Absent
    );
}

/// Test cases of the project: one that adds nothing, one that adds `test_more` by name,
/// and one that may add (a class in its body).
const NESTED_CASES: &str = "import unittest\n\n\nclass Nothing(unittest.TestCase):\n    pass\n\n\nclass Adds(unittest.TestCase):\n    def test_more(self):\n        pass\n\n\nclass MayAdd(unittest.TestCase):\n    class TestHeld:\n        def test_y(self):\n            pass\n";

/// The body of each outer class of [`a_class_nested_in_a_test_case_is_never_entered`]:
/// a test of its own, a test class nested in it with a class nested two deep, and a
/// nested class that is itself a test case, with a class nested in it.
const NESTED_BODY: &str = "    def test_own(self):\n        pass\n\n    class TestIn:\n        def test_x(self):\n            pass\n\n        class TestDeep:\n            def test_y(self):\n                pass\n\n    class TestCaseIn(unittest.TestCase):\n        def test_z(self):\n            pass\n\n        class TestUnder:\n            def test_w(self):\n                pass\n";

/// pytest's collector of a unittest case yields only the names unittest's loader
/// gives: no class nested in a unittest test case is collected, whether the case is one
/// by a trusted base of its own or by bases that reach one, whatever they add (#455).
/// A class nested in a class of the plain collector is, as is one nested in a class on a
/// base outside the project: whether the class of the library is a test case is not read
/// (a known limit).
#[tokio::test]
async fn a_class_nested_in_a_test_case_is_never_entered() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "tests/cases.py", NESTED_CASES).await;
    write(r, "tests/plain.py", "class Plain:\n    pass\n").await;
    let lists = conformance::git_runs().await;
    if lists {
        conformance::isolated_git(r, &["init", "-q"]).await;
    }
    let space = PyTestSpace::new(r.to_path_buf());
    // The file, its imports, the header of its outer class, whether the classes nested
    // in it are entered, and whether its file is listed whole.
    for (file, head, header, enters, whole) in [
        // A trusted base of its own: the example of the issue, and the other trusted
        // bases.
        (
            "direct",
            "",
            "class Direct(unittest.TestCase):",
            false,
            true,
        ),
        (
            "async",
            "",
            "class OnAsync(unittest.IsolatedAsyncioTestCase):",
            false,
            true,
        ),
        (
            "from_import",
            "from unittest import TestCase\n",
            "class FromImport(TestCase):",
            false,
            true,
        ),
        // A name for a test on bases of the project that reach a test case and add
        // nothing, add by name, or may add (its header kept: a part).
        (
            "nothing",
            "import cases\n",
            "class TestNothing(cases.Nothing):",
            false,
            true,
        ),
        (
            "adds",
            "import cases\n",
            "class TestAdds(cases.Adds):",
            false,
            true,
        ),
        (
            "may_add",
            "import cases\n",
            "class TestMayAdd(cases.MayAdd):",
            false,
            false,
        ),
        // Another name with `test*` methods on such bases.
        (
            "methods",
            "import cases\n",
            "class Methods(cases.Nothing):",
            false,
            true,
        ),
        // A name for a test on a plain base of the project: the plain collector.
        (
            "plain",
            "import plain\n",
            "class TestPlain(plain.Plain):",
            true,
            true,
        ),
        // A name for a test on a base outside the project: entered, its header kept.
        (
            "outside",
            "from elsewhere import Base\n",
            "class TestOutside(Base):",
            true,
            false,
        ),
    ] {
        let path = format!("tests/test_nested_{file}.py");
        let src = format!("import unittest\n{head}\n\n{header}\n{NESTED_BODY}");
        write(r, &path, &src).await;
        let class = header
            .trim_start_matches("class ")
            .split('(')
            .next()
            .unwrap();
        // Its own test keeps its text.
        let own = format!("{path}::{class}::test_own");
        let Before::There(text) = before(&src, &own) else {
            panic!("{own} is found without the bases read");
        };
        let Some(now) = space.current(&n(&own)).await.unwrap() else {
            panic!("{own} is there");
        };
        let now = String::from_utf8(now).unwrap();
        assert!(
            now.starts_with(&format!("#@ {} {} {path}\n{text}", path.len(), text.len())),
            "{own}: {now:?}"
        );
        let nested = [
            format!("{path}::{class}::TestIn::test_x"),
            format!("{path}::{class}::TestIn::TestDeep::test_y"),
            format!("{path}::{class}::TestCaseIn::test_z"),
        ];
        let expected = if enters { "there" } else { "absent" };
        for name in &nested {
            assert_eq!(word_of(&space, name).await, expected, "{name}");
        }
        // A class nested in the nested test case is never entered, whatever the class
        // around that test case is: absent, but where that class, entered, keeps its
        // header for its bases (a base outside the project), which may make it.
        let under = format!("{path}::{class}::TestCaseIn::TestUnder::test_w");
        let expected = if enters && !whole {
            "cannot tell"
        } else {
            "absent"
        };
        assert_eq!(word_of(&space, &under).await, expected, "{under}");
        if lists {
            // The names listed, whole or in the part, which lists what it found.
            let listing = space
                .list(Side::After, &select(&[path.as_str()]), &Vouched::none())
                .await
                .unwrap()
                .answer;
            let (all, names): (bool, BTreeSet<String>) = match &listing {
                NameListing::All(names) => {
                    (true, names.iter().map(|n| n.as_str().to_owned()).collect())
                }
                NameListing::Parted { found, parts } => (
                    false,
                    found
                        .iter()
                        .chain(parts.iter().flat_map(|part| match part.read() {
                            PartRead::Found { names, .. } => names.iter().collect::<Vec<_>>(),
                            PartRead::Unread => Vec::new(),
                        }))
                        .map(|n| n.as_str().to_owned())
                        .collect(),
                ),
                other => panic!("{path}: {other:?}"),
            };
            assert_eq!(all, whole, "{path}");
            assert!(names.contains(&own), "{path}: {names:?}");
            for name in &nested {
                assert_eq!(names.contains(name), enters, "{name}: {names:?}");
            }
            assert!(!names.contains(&under), "{under}: {names:?}");
        }
    }
}

/// A class whose name starts with `test` in lower case, nested in a unittest test case,
/// is collected by pytest as a method (unittest's loader keeps every callable attribute
/// whose name starts with `test`), so it is never entered and cannot be told (#472). It is
/// such a name, so unittest runs no `runTest` beside it.
#[tokio::test]
async fn a_lower_case_test_class_nested_in_a_test_case_cannot_be_told() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    let case = "tests/test_lower.py";
    write(
        r,
        case,
        "import unittest\n\n\nclass Case(unittest.TestCase):\n    def test_own(self):\n        pass\n\n    class test_x:\n        pass\n",
    )
    .await;
    let run = "tests/test_lower_run.py";
    write(
        r,
        run,
        "import unittest\n\n\nclass Run(unittest.TestCase):\n    def runTest(self):\n        pass\n\n    class test_x:\n        pass\n",
    )
    .await;
    let lists = conformance::git_runs().await;
    if lists {
        conformance::isolated_git(r, &["init", "-q"]).await;
    }
    let space = PyTestSpace::new(r.to_path_buf());
    for name in [
        format!("{case}::Case::test_x"),
        format!("{case}::Case::test_x::test_y"),
        format!("{run}::Run::test_x"),
    ] {
        assert_eq!(word_of(&space, &name).await, "cannot tell", "{name}");
    }
    assert_eq!(
        word_of(&space, &format!("{case}::Case::test_own")).await,
        "there"
    );
    assert_eq!(
        word_of(&space, &format!("{run}::Run::runTest")).await,
        "absent"
    );
    if lists {
        assert!(!listing_of(&space, case).await.0);
        assert!(!listing_of(&space, run).await.0);
    }
}

#[test]
fn a_class_whose_answer_no_verdict_changes_reads_no_base() {
    let path: RelPath = "tests/test_a.py".parse().unwrap();
    // The base is reached through an import of its module, which binds no name read
    // as a class (#449).
    for src in [
        // C0: a test name and a constructor, no base but `object`.
        "import support\n\n\nclass TestC(object):\n    def __init__(self, *args, **kwargs):\n        super().__init__(*args, **kwargs)\n\n    def test_a(self):\n        pass\n",
        // X with no base but `object`: another name and no test.
        "import support\n\n\nclass NoDefs(object):\n    pass\n",
        // A class in a class that is no test class.
        "import support\n\n\nclass Plain:\n    class Inner(support.Base):\n        def test_a(self):\n            pass\n",
        // A class on a level switched off: an import of it is not read either.
        "from support import Base\n\n__test__ = False\n\n\nclass TestOff(Base):\n    def test_a(self):\n        pass\n",
    ] {
        let index = Arc::new(Index::of(&lex(src).unwrap()));
        // It asks for no file: none is read, and no byte of a listing is counted.
        assert!(
            matches!(lineage::start(index, &path, Reading::V2), Step::Done(_)),
            "{src}"
        );
    }
    // S: switched off. It reads no base either: it asks for the files loaded beside its
    // own alone, one of which may set its `__test__`.
    let src = "import support\n\n\nclass TestS(support.Base):\n    __test__ = False\n\n    def test_a(self):\n        pass\n";
    let index = Arc::new(Index::of(&lex(src).unwrap()));
    let Step::Reads { paths, .. } = lineage::start(index, &path, Reading::V2) else {
        panic!("a class switched off asks for the conftest.py files");
    };
    let asked: Vec<&str> = paths.iter().map(RelPath::as_str).collect();
    assert_eq!(asked, ["tests/conftest.py", "conftest.py"]);
}

#[test]
fn the_module_a_from_import_names_is_read_though_no_class_reads_its_bases() {
    let path: RelPath = "tests/test_a.py".parse().unwrap();
    // The classes of the sibling test above, the base bound by `from support import
    // Base`: no class reads it, and the name the import binds is read as a class
    // (#449), so the walk asks for files (the basedir of the test file first).
    for src in [
        "from support import Base\n\n\nclass TestS(Base):\n    __test__ = False\n\n    def test_a(self):\n        pass\n",
        "from support import Base\n\n\nclass NoDefs(object):\n    pass\n",
        "from support import Base\n\n\nclass Plain:\n    class Inner(Base):\n        def test_a(self):\n            pass\n",
    ] {
        let index = Arc::new(Index::of(&lex(src).unwrap()));
        assert!(
            matches!(
                lineage::start(index, &path, Reading::V2),
                Step::Reads { .. }
            ),
            "{src}"
        );
    }
}

#[tokio::test]
async fn a_test_case_through_its_bases_enters_no_nested_class() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "tests/support.py", APP_CASE).await;
    write(
        r,
        "tests/test_outer.py",
        "from support import AppCase\n\n\nclass Outer(AppCase):\n    class TestInner:\n        def test_x(self):\n            pass\n",
    )
    .await;
    let space = PyTestSpace::new(r.to_path_buf());
    assert_eq!(
        state_of(&space, "tests/test_outer.py::Outer::TestInner::test_x").await,
        ArtifactState::Absent
    );
}

/// The file of the issue (#288): a class whose name starts with `Test`, with an
/// `__init__`, built on a test case of the project, and a test class nested in it.
const CTOR: &str = "from support import AppCase\n\n\nclass TestCtor(AppCase):\n    def __init__(self, *args, **kwargs):\n        super().__init__(*args, **kwargs)\n\n    def test_a(self):\n        pass\n\n    class TestIn:\n        def test_x(self):\n            pass\n";

#[tokio::test]
async fn a_constructor_through_a_chain_to_a_test_case_is_a_test_class() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "tests/support.py", APP_CASE).await;
    write(r, "tests/test_ctor.py", CTOR).await;
    let space = PyTestSpace::new(r.to_path_buf());
    let found = "tests/test_ctor.py::TestCtor::test_a";
    assert!(matches!(
        state_of(&space, found).await,
        ArtifactState::Present(_)
    ));
    // Its text: first its own, made of the spans found with the bases read, then what
    // it holds: the context of its file, and the class it is built on.
    let own = found_late(CTOR, found);
    let now = String::from_utf8(space.current(&n(found)).await.unwrap().unwrap()).unwrap();
    let file = "tests/test_ctor.py";
    assert!(
        now.starts_with(&format!("#@ {} {} {file}\n{own}", file.len(), own.len())),
        "{now}"
    );
    assert_eq!(now.matches(" tests/test_ctor.py\n").count(), 2, "{now}");
    assert!(now.contains(" tests/support.py\n"), "{now}");
    assert!(now.contains("class AppCase"), "{now}");
    // Entered for its own functions only: the class nested in it is never entered.
    for absent in [
        "tests/test_ctor.py::TestCtor::test_missing",
        "tests/test_ctor.py::TestCtor::TestIn::test_x",
        "tests/test_ctor.py::TestCtor::TestIn::test_missing",
    ] {
        assert_eq!(
            state_of(&space, absent).await,
            ArtifactState::Absent,
            "{absent}"
        );
    }
    if conformance::git_runs().await {
        conformance::isolated_git(r, &["init", "-q"]).await;
        let listing = space
            .list(Side::After, &select(&[file]), &Vouched::none())
            .await
            .unwrap()
            .answer;
        assert_eq!(listing, NameListing::All(BTreeSet::from([n(found)])));
    }

    // The issue's own example, a trusted base of its own: there, as before.
    write(
        r,
        "tests/test_direct.py",
        "from unittest import TestCase\n\n\nclass TestOrders(TestCase):\n    def __init__(self, *args, **kwargs):\n        super().__init__(*args, **kwargs)\n\n    def test_a(self):\n        pass\n",
    )
    .await;
    assert!(matches!(
        state_of(&space, "tests/test_direct.py::TestOrders::test_a").await,
        ArtifactState::Present(_)
    ));
}

#[tokio::test]
async fn twins_of_a_class_in_two_branches_cannot_be_told_and_keep_their_text_under_version_1() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "tests/support.py", APP_CASE).await;
    let twin = |init: bool, n: u8| {
        let ctor = if init {
            "        def __init__(self, *args, **kwargs):\n            super().__init__(*args, **kwargs)\n\n"
        } else {
            ""
        };
        format!(
            "    class TestCtor(AppCase):\n{ctor}        def test_a(self):\n            assert {n}\n"
        )
    };
    // One twin with a constructor, one without: the text is the one found without the
    // bases read, the twin without, as before.
    let one = format!(
        "from support import AppCase\n\nif flag:\n{}else:\n{}",
        twin(true, 1),
        twin(false, 2)
    );
    // Both with one: their texts joined in the order of the file, from the spans found
    // with the bases read.
    let both = format!(
        "from support import AppCase\n\nif flag:\n{}else:\n{}",
        twin(true, 1),
        twin(true, 2)
    );
    write(r, "tests/test_one.py", &one).await;
    write(r, "tests/test_both.py", &both).await;
    let space = PyTestSpace::new(r.to_path_buf());

    // The module holds one of the two, by running the file: neither is entered (#474).
    for file in ["tests/test_one.py", "tests/test_both.py"] {
        let why = why_of(&space, &format!("{file}::TestCtor::test_a")).await;
        assert!(
            why.contains("`class TestCtor ( AppCase )` at 4:5 may make one, as the name it binds is bound by it only where its block runs, or beside another binding of it"),
            "{why}"
        );
    }

    // Under version 1 each was entered, and the text of the test is as it was.
    let name = "tests/test_one.py::TestCtor::test_a";
    let Before::There(text) = before_as(&one, name, Reading::V1) else {
        panic!("{name} is found without the bases read");
    };
    assert!(
        !text.contains("assert 1") && text.contains("assert 2"),
        "{text}"
    );
    let now = earlier_text(&space, name).await;
    let file = "tests/test_one.py";
    assert!(
        now.starts_with(&format!("#@ {} {} {file}\n{text}", file.len(), text.len())),
        "{now}"
    );

    let name = "tests/test_both.py::TestCtor::test_a";
    assert!(matches!(
        before_as(&both, name, Reading::V1),
        Before::Absent
    ));
    let now = earlier_text(&space, name).await;
    let own = now
        .split_once('\n')
        .map(|(_, rest)| rest)
        .unwrap_or_default();
    let first = own.find("assert 1").unwrap();
    let second = own.find("assert 2").unwrap();
    assert!(first < second, "{now}");
    assert!(now.starts_with("#@ 18 "), "{now}");
}

#[tokio::test]
async fn another_test_beside_a_class_with_a_constructor_keeps_it_whole_and_its_text() {
    let (head, class) = CTOR.split_once("\n\n\n").unwrap();
    let src = format!("{head}\n\n\ndef test_other():\n    pass\n\n\n{class}");
    let mut texts = Vec::new();
    // The class with a constructor built on a test case, then on a plain class, each of a
    // module that is not of the test side, so that the other test holds none of it: the
    // text of the other test is the same.
    for support in [APP_CASE, "class AppCase:\n    pass\n"] {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        write(r, "support.py", support).await;
        write(r, "tests/test_ctor.py", &src).await;
        let space = PyTestSpace::new(r.to_path_buf());
        let text = space
            .current(&n("tests/test_ctor.py::test_other"))
            .await
            .unwrap()
            .unwrap();
        texts.push(String::from_utf8(text).unwrap());
        // The class is entered on the test case, and left out on the plain class.
        let entered = matches!(
            state_of(&space, "tests/test_ctor.py::TestCtor::test_a").await,
            ArtifactState::Present(_)
        );
        assert_eq!(entered, support == APP_CASE, "{support}");
    }
    assert_eq!(texts[0], texts[1]);
    // The class is kept whole in its context, as without its bases.
    assert!(texts[0].contains("def test_a"), "{}", texts[0]);
}

#[tokio::test]
async fn a_test_helper_with_a_constructor_on_a_library_class_is_not_entered() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    let helper = "from requests import Session\n\n\nclass TestClient(Session):\n    def __init__(self, *args, **kwargs):\n        super().__init__(*args, **kwargs)\n\n    def test_get(self):\n        pass\n";
    write(r, "tests/test_client.py", helper).await;
    // The remedy: `__test__ = False` in its body.
    write(
        r,
        "tests/test_off.py",
        &helper.replace(
            "class TestClient(Session):\n",
            "class TestClient(Session):\n    __test__ = False\n\n",
        ),
    )
    .await;
    let space = PyTestSpace::new(r.to_path_buf());
    for name in [
        "tests/test_client.py::TestClient::test_get",
        "tests/test_client.py::TestClient::test_missing",
    ] {
        let why = why_of(&space, name).await;
        assert!(
            why.contains("a base is imported from a module that is no file of the project"),
            "{name}: {why}"
        );
    }
    for name in [
        "tests/test_off.py::TestClient::test_get",
        "tests/test_off.py::TestClient::test_missing",
    ] {
        assert_eq!(
            state_of(&space, name).await,
            ArtifactState::Absent,
            "{name}"
        );
    }
    if conformance::git_runs().await {
        conformance::isolated_git(r, &["init", "-q"]).await;
        let part = space
            .list(
                Side::After,
                &select(&["tests/test_client.py"]),
                &Vouched::none(),
            )
            .await
            .unwrap()
            .answer;
        assert!(matches!(part, NameListing::Parted { .. }), "{part:?}");
        let whole = space
            .list(
                Side::After,
                &select(&["tests/test_off.py"]),
                &Vouched::none(),
            )
            .await
            .unwrap()
            .answer;
        assert_eq!(whole, NameListing::All(BTreeSet::new()));
    }
}

#[tokio::test]
async fn an_ask_and_a_listing_answer_the_same_for_a_class_with_a_constructor() {
    if !conformance::git_runs().await {
        return;
    }
    let other = "from support import AppCase\n\n\nclass RunOther(AppCase):\n    def test_b(self):\n        pass\n";
    for (ctor_at, other_at) in [
        ("tests/test_1.py", "tests/test_2.py"),
        ("tests/test_2.py", "tests/test_1.py"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        write(r, "tests/support.py", APP_CASE).await;
        write(r, ctor_at, CTOR).await;
        write(r, other_at, other).await;
        conformance::isolated_git(r, &["init", "-q"]).await;
        let space = PyTestSpace::new(r.to_path_buf());
        let found = format!("{ctor_at}::TestCtor::test_a");
        let nested = format!("{ctor_at}::TestCtor::TestIn::test_x");
        let beside = format!("{other_at}::RunOther::test_b");
        for asked in [
            vec![found.as_str()],
            vec![nested.as_str(), found.as_str()],
            vec![beside.as_str(), found.as_str(), nested.as_str()],
        ] {
            let told = space.resolve(&asks(&asked)).await.unwrap();
            assert!(
                matches!(
                    told[&n(&found)].state(&Comparison::Bytes),
                    ArtifactState::Present(_)
                ),
                "{asked:?}"
            );
            if asked.contains(&nested.as_str()) {
                assert_eq!(
                    told[&n(&nested)].state(&Comparison::Bytes),
                    ArtifactState::Absent,
                    "{asked:?}"
                );
            }
        }
        for selected in [
            vec![ctor_at],
            vec![other_at, ctor_at],
            vec!["tests/test_*.py"],
        ] {
            let listing = space
                .list(Side::After, &select(&selected), &Vouched::none())
                .await
                .unwrap()
                .answer;
            let NameListing::All(names) = &listing else {
                panic!("{selected:?}: {listing:?}");
            };
            assert!(names.contains(&n(&found)), "{selected:?}: {listing:?}");
            assert!(!names.contains(&n(&nested)), "{selected:?}: {listing:?}");
        }
    }
}

#[tokio::test]
async fn a_plain_chain_keeps_a_maybe_class_there() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "tests/plain.py", "class Plain:\n    pass\n").await;
    write(
        r,
        "tests/test_plain.py",
        &run_on("from plain import Plain", "Plain"),
    )
    .await;
    let space = PyTestSpace::new(r.to_path_buf());
    assert!(matches!(
        state_of(&space, "tests/test_plain.py::Run::test_runs").await,
        ArtifactState::Present(_)
    ));
    let why = why_of(&space, "tests/test_plain.py::Run::test_missing").await;
    assert!(
        why.contains("its bases reach no test case of `unittest`"),
        "{why}"
    );
}

#[tokio::test]
async fn a_base_switched_off_takes_the_class_out() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(
        r,
        "tests/off.py",
        "import unittest\n\n\nclass Base(unittest.TestCase):\n    __test__ = False\n",
    )
    .await;
    write(
        r,
        "tests/test_off.py",
        &run_on("from off import Base", "Base"),
    )
    .await;
    let space = PyTestSpace::new(r.to_path_buf());
    // pytest collects no class built on it that sets `__test__` no other way (#290).
    for name in [
        "tests/test_off.py::Run::test_runs",
        "tests/test_off.py::Run::test_missing",
    ] {
        assert_eq!(
            state_of(&space, name).await,
            ArtifactState::Absent,
            "{name}"
        );
    }
}

/// The file of the issue (#290): a base of the same file that holds `__test__ = False`.
const ORDERS: &str = "class TestBase:\n    __test__ = False\n\n    def test_shared(self):\n        pass\n\n\nclass TestOrders(TestBase):\n    def test_total(self):\n        pass\n";

#[tokio::test]
async fn a_class_whose_base_holds_test_false_is_no_test_class() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "tests/test_orders.py", ORDERS).await;
    let space = PyTestSpace::new(r.to_path_buf());
    // An ask whose names are all found, one through a class whose bases are read,
    // reads them, alone or beside a name not found.
    for name in [
        "tests/test_orders.py::TestOrders::test_total",
        "tests/test_orders.py::TestOrders::test_shared",
        "tests/test_orders.py::TestOrders::test_missing",
        "tests/test_orders.py::TestBase::test_shared",
    ] {
        assert_eq!(
            state_of(&space, name).await,
            ArtifactState::Absent,
            "{name}"
        );
    }
    let both = [
        "tests/test_orders.py::TestOrders::test_total",
        "tests/test_orders.py::TestOrders::test_missing",
    ];
    let told = space.resolve(&asks(&both)).await.unwrap();
    for name in both {
        assert_eq!(
            told[&n(name)].state(&Comparison::Bytes),
            ArtifactState::Absent,
            "{name}"
        );
    }
    // The remedy: bind `__test__ = True` in the class, with nothing that may set it.
    write(
        r,
        "tests/test_again.py",
        &ORDERS.replace(
            "class TestOrders(TestBase):\n",
            "class TestOrders(TestBase):\n    __test__ = True\n\n",
        ),
    )
    .await;
    assert!(matches!(
        state_of(&space, "tests/test_again.py::TestOrders::test_total").await,
        ArtifactState::Present(_)
    ));
    // A base switched off imported under a name that starts with `Test`: pytest collects
    // nothing under that name, so the import goes, and the class built on it is out.
    write(
        r,
        "tests/base_off.py",
        "class Base:\n    __test__ = False\n",
    )
    .await;
    write(
        r,
        "tests/test_imported.py",
        "from base_off import Base as TestBase\n\n\nclass TestUses(TestBase):\n    def test_a(self):\n        pass\n",
    )
    .await;
    for name in [
        "tests/test_imported.py::TestUses::test_a",
        "tests/test_imported.py::TestUses::test_missing",
        "tests/test_imported.py::TestBase::test_missing",
    ] {
        assert_eq!(
            state_of(&space, name).await,
            ArtifactState::Absent,
            "{name}"
        );
    }
    if conformance::git_runs().await {
        conformance::isolated_git(r, &["init", "-q"]).await;
        for file in ["tests/test_orders.py", "tests/test_imported.py"] {
            let listing = space
                .list(Side::After, &select(&[file]), &Vouched::none())
                .await
                .unwrap()
                .answer;
            assert_eq!(listing, NameListing::All(BTreeSet::new()), "{file}");
        }
    }
}

#[tokio::test]
async fn an_ask_whose_names_are_found_reads_no_base_unless_one_goes_through_a_class_read() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "tests/support.py", APP_CASE).await;
    write(r, "tests/test_app.py", RUN_APP).await;
    write(
        r,
        "tests/test_free.py",
        "from support import AppCase\n\n\ndef test_free():\n    pass\n\n\nclass RunAppTest(AppCase):\n    def test_runs(self):\n        pass\n",
    )
    .await;
    // A walk with no file to read: past its bound at once.
    let none = PyTestSpace::new(r.to_path_buf()).with_base_bounds(WalkBounds {
        fetches: 0,
        bytes: 0,
    });
    // Found, none through a class read: no base is read, and the test is there.
    assert!(matches!(
        state_of(&none, "tests/test_free.py::test_free").await,
        ArtifactState::Present(_)
    ));
    // Found through a class read: its bases are read, here past the bound, so whether
    // pytest collects it cannot be told.
    let why = why_of(&none, "tests/test_app.py::RunAppTest::test_runs").await;
    assert!(why.contains("may not be collected"), "{why}");
    // Within the bound, there.
    let space = PyTestSpace::new(r.to_path_buf());
    assert!(matches!(
        state_of(&space, "tests/test_app.py::RunAppTest::test_runs").await,
        ArtifactState::Present(_)
    ));
}

/// What a class of the tables of `__test__` (#290) comes to: there as without the
/// switch (`T`), absent with its file whole (`A`), or not entered, its names cannot be
/// told and its file a part (`U`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lookup {
    T,
    A,
    U,
}

/// The class `TestC::test_total` of `file`, whose text is `src`, read by `space` as
/// `expected`; a listing of it read too when `lists`. No name turns from absent or not
/// told without the bases read to there with them.
async fn looks_up(
    space: &PyTestSpace,
    file: &str,
    src: &str,
    expected: Lookup,
    lists: bool,
    case: &str,
) {
    let found = format!("{file}::TestC::test_total");
    let missing = format!("{file}::TestC::test_missing");
    assert!(
        matches!(before(src, &found), Before::There(_)),
        "{case}: found without the bases read"
    );
    for name in [&found, &missing] {
        let state = state_of(space, name).await;
        if !matches!(before(src, name), Before::There(_)) {
            assert!(
                !matches!(state, ArtifactState::Present(_)),
                "{case}: {name}"
            );
        }
        match expected {
            Lookup::T if name == &found => {
                assert!(
                    matches!(state, ArtifactState::Present(_)),
                    "{case}: {state:?}"
                );
            }
            Lookup::T => {}
            Lookup::A => assert_eq!(state, ArtifactState::Absent, "{case}: {name}"),
            Lookup::U => {
                let ArtifactState::Unknown(Untold::Said(why)) = &state else {
                    panic!("{case}: {name}: {state:?}");
                };
                assert!(
                    !why.as_str().contains("only once the bases"),
                    "{case}: {why}"
                );
            }
        }
    }
    if !lists {
        return;
    }
    let listing = space
        .list(Side::After, &select(&[file]), &Vouched::none())
        .await
        .unwrap()
        .answer;
    let listed = n(&found);
    let in_parts = |parts: &NonEmptyVec<ListingPart>| {
        parts.iter().any(|part| match part.read() {
            PartRead::Found { names, .. } => names.contains(&listed),
            PartRead::Unread => false,
        })
    };
    match (expected, &listing) {
        (Lookup::T, NameListing::All(names)) => assert!(names.contains(&listed), "{case}"),
        (Lookup::T, NameListing::Parted { parts, .. }) => {
            assert!(in_parts(parts), "{case}: {listing:?}");
        }
        (Lookup::A, NameListing::All(names)) => assert!(!names.contains(&listed), "{case}"),
        (Lookup::U, NameListing::Parted { found, parts }) => {
            assert!(
                !in_parts(parts) && !found.contains(&listed),
                "{case}: {listing:?}"
            );
        }
        _ => panic!("{case}: {listing:?}"),
    }
}

/// The classes `B` a class `TestC` is built on in the table of one base of #290, each in
/// a module of its own (none for a base outside the project): `(column, its module)`.
const SWITCH_BASES: &[(&str, Option<&str>)] = &[
    ("nothing", Some("class B:\n    pass\n")),
    ("false", Some("class B:\n    __test__ = False\n")),
    (
        "false_mark",
        Some("import pytest\n\n\n@pytest.mark.slow\nclass B:\n    __test__ = False\n"),
    ),
    (
        "false_decorated",
        Some("from deco import register\n\n\n@register\nclass B:\n    __test__ = False\n"),
    ),
    (
        "false_if",
        Some(
            "import sys\n\n\nclass B:\n    if sys.version_info > (3,):\n        __test__ = False\n",
        ),
    ),
    (
        "false_hook",
        Some(
            "class B:\n    __test__ = False\n\n    def __init_subclass__(cls, **kw):\n        pass\n",
        ),
    ),
    (
        "false_meta_up",
        Some("class Root(metaclass=Meta):\n    pass\n\n\nclass B(Root):\n    __test__ = False\n"),
    ),
    (
        "false_six_up",
        Some(
            "import six\n\n\n@six.add_metaclass(Meta)\nclass Root:\n    pass\n\n\nclass B(Root):\n    __test__ = False\n",
        ),
    ),
    (
        "false_store_up",
        Some(
            "class Root:\n    pass\n\n\nRoot.__init_subclass__ = classmethod(hook)\n\n\nclass B(Root):\n    __test__ = False\n",
        ),
    ),
    (
        "false_maker",
        Some("class B:\n    __test__ = False\n\n\nenable(B)\n"),
    ),
    (
        "false_alias",
        Some("class B:\n    __test__ = False\n\n\nAlias = B\nx = enable(Alias)\n"),
    ),
    (
        "true_over_false",
        Some("class Root:\n    __test__ = False\n\n\nclass B(Root):\n    __test__ = True\n"),
    ),
    (
        "flag_over_false",
        Some(
            "FLAG = False\n\n\nclass Root:\n    __test__ = False\n\n\nclass B(Root):\n    __test__ = FLAG\n",
        ),
    ),
    // Not read to its end, with no `False` read.
    ("unread", Some("class B(Gone):\n    pass\n")),
    (
        "false_library",
        Some("from django.test import TestCase\n\n\nclass B(TestCase):\n    __test__ = False\n"),
    ),
    ("outside", None),
];

/// The class `TestC` of the table of one base of #290, built on `B`: `(row, the lines
/// before it, its decorators, the keywords of its header, its body before its test,
/// what it comes to under each column of [`SWITCH_BASES`], in their order)`.
type SwitchRow = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    [Lookup; 16],
);

const SWITCH_ROWS: &[SwitchRow] = {
    use Lookup::{A, T, U};
    // Each row: binds nothing, then the columns with a `False` read; a `True` over a
    // `False`, a value not read over one; not read; on a library base; outside.
    const OFF: [Lookup; 16] = [T, A, A, U, U, U, U, U, U, U, U, T, U, U, U, T];
    const SETS: [Lookup; 16] = [T, U, U, U, U, U, U, U, U, U, U, T, U, U, U, T];
    &[
        ("nothing", "", "", "", "", OFF),
        (
            "mark",
            "import pytest\n",
            "@pytest.mark.slow\n",
            "",
            "",
            OFF,
        ),
        // Its own `__init_subclass__` does not run for it.
        (
            "hook",
            "",
            "",
            "",
            "    def __init_subclass__(cls, **kw):\n        pass\n\n",
            OFF,
        ),
        // `del __test__` with no binding before it: the class is never made (a
        // `NameError`), so pytest collects nothing: read as a `False` of its own, it is
        // absent whatever its base gives, but where a hook or anything that may set it
        // is on the way, or a base is not read to its end.
        (
            "del",
            "",
            "",
            "",
            "    del __test__\n\n",
            [A, A, A, U, A, U, U, U, U, U, U, A, U, U, U, U],
        ),
        (
            "decorated",
            "from deco import register\n",
            "@register\n",
            "",
            "",
            SETS,
        ),
        ("metaclass", "", "", ", metaclass=Meta", "", SETS),
        ("body_maker", "", "", "", "    setup(1)\n\n", SETS),
        ("file_maker", "enable()\n", "", "", "", SETS),
        (
            "true",
            "",
            "",
            "",
            "    __test__ = True\n\n",
            [T, T, T, U, T, U, U, U, U, U, U, T, U, U, U, T],
        ),
        (
            "if_true",
            "import sys\n",
            "",
            "",
            "    if sys.version_info > (3,):\n        __test__ = True\n\n",
            SETS,
        ),
        (
            "flag",
            "FLAG = True\n",
            "",
            "",
            "    __test__ = FLAG\n\n",
            SETS,
        ),
    ]
};

#[tokio::test]
async fn test_false_through_one_base_is_read_as_the_table_says() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    for (column, module) in SWITCH_BASES {
        if let Some(text) = module {
            write(r, &format!("tests/sb_{column}.py"), text).await;
        }
    }
    let lists = conformance::git_runs().await;
    if lists {
        conformance::isolated_git(r, &["init", "-q"]).await;
    }
    let space = PyTestSpace::new(r.to_path_buf());
    for (row, head, decorators, keywords, body, expected) in SWITCH_ROWS {
        for ((column, module), expected) in SWITCH_BASES.iter().zip(expected) {
            let import = match module {
                Some(_) => format!("from sb_{column} import B"),
                None => "from framework_x import B".to_owned(),
            };
            let file = format!("tests/test_sw_{row}_{column}.py");
            let src = format!(
                "{head}{import}\n\n\n{decorators}class TestC(B{keywords}):\n{body}    def test_total(self):\n        pass\n"
            );
            write(r, &file, &src).await;
            looks_up(
                &space,
                &file,
                &src,
                *expected,
                lists,
                &format!("{row} × {column}"),
            )
            .await;
        }
    }
}

/// The classes of the table of two bases of #290, in one module: those a class is built
/// on first (`…1`) and second (`…2`), apart so that no class is a base twice.
const TWO_BASES: &str = "class N1:\n    pass\n\n\nclass F1:\n    __test__ = False\n\n\nclass T1:\n    __test__ = True\n\n\nclass Deep:\n    __test__ = True\n\n\nclass TD1(Deep):\n    pass\n\n\nclass N2:\n    pass\n\n\nclass F2:\n    __test__ = False\n\n\nclass T2:\n    __test__ = True\n";

#[tokio::test]
async fn test_false_through_two_bases_is_read_as_the_table_says() {
    use Lookup::{A, T, U};
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "tests/two.py", TWO_BASES).await;
    let lists = conformance::git_runs().await;
    if lists {
        conformance::isolated_git(r, &["init", "-q"]).await;
    }
    let space = PyTestSpace::new(r.to_path_buf());
    // The second base: binds nothing, a certain `False`, a certain `True`, outside the
    // project, and one not read to its end (bound to nothing).
    let seconds = ["N2", "F2", "T2", "Out2", "Gone"];
    // The first, with what the class comes to under each second. A certain `True`
    // first beside a base not read cannot be told, though no `False` is read: the
    // base not read comes before the first base's rule.
    let rows: [(&str, [Lookup; 5]); 6] = [
        ("N1", [T, A, T, T, U]),
        ("F1", [A, A, A, U, U]),
        ("T1", [T, T, T, T, U]),
        // `True` only deeper in the first base: C3 decides, which is not read here.
        ("TD1", [T, U, T, T, U]),
        // A trusted base binds nothing (were the second a test case too, Python could
        // not order them, and the class would never be made).
        ("unittest.TestCase", [T, A, T, T, U]),
        ("Out1", [T, U, T, T, U]),
    ];
    for (first, expected) in rows {
        for (second, expected) in seconds.iter().zip(expected) {
            let file = format!(
                "tests/test_two_{}_{second}.py",
                first.replace("unittest.", "")
            );
            let src = format!(
                "import unittest\nfrom two import N1, F1, T1, TD1, N2, F2, T2\nfrom framework_x import Out1, Out2\n\n\nclass TestC({first}, {second}):\n    def test_total(self):\n        pass\n"
            );
            write(r, &file, &src).await;
            looks_up(
                &space,
                &file,
                &src,
                expected,
                lists,
                &format!("{first} × {second}"),
            )
            .await;
        }
    }
}

/// A base of the project that reaches a test case and binds `runTest`, and no `test*`
/// name.
const RUN_BASE: &str = "import unittest\n\n\nclass RunBase(unittest.TestCase):\n    def runTest(self):\n        assert 1 + 1 == 2\n";

#[tokio::test]
async fn run_test_of_a_test_case_with_no_test_name_is_never_absent() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    // The issue's two cases: the class binds it, or takes it from a base of the
    // project.
    write(
        r,
        "tests/test_own.py",
        "from unittest import TestCase\n\n\nclass TestRun(TestCase):\n    def runTest(self):\n        assert 1 + 1 == 2\n",
    )
    .await;
    write(r, "tests/support.py", RUN_BASE).await;
    write(
        r,
        "tests/test_base.py",
        "from support import RunBase\n\n\nclass TestRun(RunBase):\n    pass\n",
    )
    .await;
    // A plain mixin binds it, beside a test case of `unittest`.
    write(
        r,
        "tests/mixins.py",
        "class RunMixin:\n    def runTest(self):\n        pass\n",
    )
    .await;
    write(
        r,
        "tests/test_mixin.py",
        "import unittest\n\nfrom mixins import RunMixin\n\n\nclass TestRun(unittest.TestCase, RunMixin):\n    pass\n",
    )
    .await;
    let lists = conformance::git_runs().await;
    if lists {
        conformance::isolated_git(r, &["init", "-q"]).await;
    }
    let space = PyTestSpace::new(r.to_path_buf());
    for (file, said) in [
        (
            "tests/test_own.py",
            "`def runTest ( self )` at 5:5 may make one",
        ),
        (
            "tests/test_base.py",
            "`class TestRun ( RunBase )` at 4:1 may make one, as a base it is built on binds `runTest`, which unittest runs in a test case in which it finds no `test*` name",
        ),
        (
            "tests/test_mixin.py",
            "`class TestRun ( unittest . TestCase , RunMixin )` at 6:1 may make one, as its bases reach no test case of `unittest`, and one of them binds `runTest`",
        ),
    ] {
        let name = format!("{file}::TestRun::runTest");
        let why = why_of(&space, &name).await;
        assert!(why.contains(said), "{name}: {why}");
        // pytest collects nothing else there.
        let other = format!("{file}::TestRun::test_missing");
        assert_eq!(
            state_of(&space, &other).await,
            ArtifactState::Absent,
            "{other}"
        );
        if lists {
            let listing = space
                .list(Side::After, &select(&[file]), &Vouched::none())
                .await
                .unwrap()
                .answer;
            assert!(
                matches!(listing, NameListing::Parted { .. }),
                "{file}: {listing:?}"
            );
        }
    }
}

#[tokio::test]
async fn a_class_with_a_test_name_built_on_a_run_test_base_is_answered_as_before() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "tests/support.py", RUN_BASE).await;
    let src = "from support import RunBase\n\n\nclass TestWith(RunBase):\n    def test_a(self):\n        pass\n";
    write(r, "tests/test_with.py", src).await;
    // A plain class that binds it, and a test case with a `test*` name of its own.
    write(
        r,
        "tests/test_plain.py",
        "class TestPlain:\n    def runTest(self):\n        pass\n\n    def test_a(self):\n        pass\n",
    )
    .await;
    write(
        r,
        "tests/test_named.py",
        "import unittest\n\n\nclass TestNamed(unittest.TestCase):\n    def runTest(self):\n        pass\n\n    def test_a(self):\n        pass\n",
    )
    .await;
    let lists = conformance::git_runs().await;
    if lists {
        conformance::isolated_git(r, &["init", "-q"]).await;
    }
    let space = PyTestSpace::new(r.to_path_buf());
    // Its test keeps the text it has without the bases read, then what it holds: the
    // base, `runTest` with it.
    let found = "tests/test_with.py::TestWith::test_a";
    let Before::There(text) = before(src, found) else {
        panic!("{found} is found without the bases read");
    };
    let now = String::from_utf8(space.current(&n(found)).await.unwrap().unwrap()).unwrap();
    let file = "tests/test_with.py";
    assert!(
        now.starts_with(&format!("#@ {} {} {file}\n{text}", file.len(), text.len())),
        "{now:?}"
    );
    assert!(now.contains("tests/support.py"), "{now:?}");
    assert!(now.contains("def runTest"), "{now:?}");
    for (file, class) in [
        ("tests/test_with.py", "TestWith"),
        ("tests/test_plain.py", "TestPlain"),
        ("tests/test_named.py", "TestNamed"),
    ] {
        for function in ["runTest", "test_missing"] {
            let name = format!("{file}::{class}::{function}");
            assert_eq!(
                state_of(&space, &name).await,
                ArtifactState::Absent,
                "{name}"
            );
        }
        if lists {
            let listing = space
                .list(Side::After, &select(&[file]), &Vouched::none())
                .await
                .unwrap()
                .answer;
            let own = n(&format!("{file}::{class}::test_a"));
            if class == "TestWith" {
                // pytest collects `RunBase` under the name it is imported as, and
                // unittest runs its `runTest` there, which cannot be told (#449): the
                // file is a part, with the test of the class.
                let NameListing::Parted { parts, .. } = &listing else {
                    panic!("{file}: {listing:?}");
                };
                assert!(
                    parts.iter().any(|part| matches!(
                        part.read(),
                        PartRead::Found { names, .. } if names.contains(&own)
                    )),
                    "{file}: {listing:?}"
                );
                assert!(matches!(
                    state_of(&space, &format!("{file}::RunBase::runTest")).await,
                    ArtifactState::Unknown(_)
                ));
            } else {
                assert_eq!(listing, NameListing::All(BTreeSet::from([own])), "{file}");
            }
        }
    }
}

/// A class built on [`APP_CASE`], written `support.AppCase`, after `head`.
fn app_on(head: &str) -> String {
    format!(
        "import support\n{head}\n\n\nclass RunAppTest(support.AppCase):\n    def test_runs(self):\n        pass\n"
    )
}

#[tokio::test]
async fn bindings_of_a_test_name_other_than_one_import_of_a_base_read_keep_their_maker() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "tests/support.py", APP_CASE).await;
    let cases = [
        ("module", app_on("import support as TestMod"), "RunAppTest::test_missing", "`import support as TestMod` at 2:1"),
        ("assigned", app_on("TestX = make()"), "RunAppTest::test_missing", "`TestX = make ( )` at 2:1"),
        (
            "twice",
            app_on("from support import AppCase as TestBase\nfrom other import TestBase"),
            "RunAppTest::test_missing",
            "`from other import TestBase` at 3:1",
        ),
        ("starred", app_on("from support import *"), "RunAppTest::test_missing", "`from support import *` at 2:1"),
        // In the body of a class of pytest's plain collector, which collects the classes
        // nested in it.
        (
            "in_class",
            "import support\n\n\nclass TestHolder:\n    from support import AppCase as TestBase\n\n    def test_runs(self):\n        pass\n".to_owned(),
            "TestHolder::TestBase::test_missing",
            "`from support import AppCase as TestBase` at 5:5",
        ),
        // Used as no base: no base is read for it.
        ("unused", app_on("from support import TestHelper"), "RunAppTest::test_missing", "`from support import TestHelper` at 2:1"),
    ];
    for (file, src, _, _) in &cases {
        write(r, &format!("tests/test_{file}.py"), src).await;
    }
    // In the body of a unittest test case, whose collector in pytest collects no class
    // nested in it: a name through it is absent, and the file whole (#455).
    write(
        r,
        "tests/test_in_case.py",
        "import support\n\n\nclass RunAppTest(support.AppCase):\n    from support import AppCase as TestBase\n\n    def test_runs(self):\n        pass\n",
    )
    .await;
    // The same base imported once under a `Test` name, though no class is built on
    // that name: it is matched by its module and its name, and goes.
    write(
        r,
        "tests/test_goes.py",
        &app_on("from support import AppCase as TestBase"),
    )
    .await;
    let lists = conformance::git_runs().await;
    if lists {
        conformance::isolated_git(r, &["init", "-q"]).await;
    }
    let space = PyTestSpace::new(r.to_path_buf());
    for (file, _, sought, said) in &cases {
        let file = format!("tests/test_{file}.py");
        let name = format!("{file}::{sought}");
        let why = why_of(&space, &name).await;
        assert!(why.contains(said), "{name}: {why}");
        if lists {
            let listing = space
                .list(Side::After, &select(&[file.as_str()]), &Vouched::none())
                .await
                .unwrap()
                .answer;
            assert!(
                matches!(listing, NameListing::Parted { .. }),
                "{file}: {listing:?}"
            );
        }
    }
    let in_case = "tests/test_in_case.py";
    assert_eq!(
        state_of(
            &space,
            &format!("{in_case}::RunAppTest::TestBase::test_missing")
        )
        .await,
        ArtifactState::Absent
    );
    if lists {
        assert_eq!(
            listing_of(&space, in_case).await,
            (
                true,
                BTreeSet::from([format!("{in_case}::RunAppTest::test_runs")])
            )
        );
    }
    let file = "tests/test_goes.py";
    assert_eq!(
        state_of(&space, &format!("{file}::RunAppTest::test_missing")).await,
        ArtifactState::Absent
    );
    if lists {
        let listing = space
            .list(Side::After, &select(&[file]), &Vouched::none())
            .await
            .unwrap()
            .answer;
        assert_eq!(
            listing,
            NameListing::All(BTreeSet::from([n(&format!(
                "{file}::RunAppTest::test_runs"
            ))]))
        );
    }
}

#[tokio::test]
async fn an_imported_test_case_that_defines_run_test_is_not_absent() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "tests/support.py", RUN_BASE).await;
    // Imported under a name that starts with `Test`, and read as a base: pytest collects
    // it there as a test case, and unittest runs its `runTest`.
    write(
        r,
        "tests/test_named.py",
        "from support import RunBase as TestBase\n\n\nclass TestRun(TestBase):\n    def test_a(self):\n        pass\n",
    )
    .await;
    write(
        r,
        "tests/test_bare.py",
        "from support import RunBase as TestBase\n\n\nclass TestRun(TestBase):\n    pass\n",
    )
    .await;
    let lists = conformance::git_runs().await;
    if lists {
        conformance::isolated_git(r, &["init", "-q"]).await;
    }
    let space = PyTestSpace::new(r.to_path_buf());
    for (file, classes) in [
        ("tests/test_named.py", &["TestBase"][..]),
        ("tests/test_bare.py", &["TestBase", "TestRun"][..]),
    ] {
        for class in classes {
            let name = format!("{file}::{class}::runTest");
            assert!(
                matches!(state_of(&space, &name).await, ArtifactState::Unknown(_)),
                "{name}"
            );
        }
        if lists {
            let listing = space
                .list(Side::After, &select(&[file]), &Vouched::none())
                .await
                .unwrap()
                .answer;
            assert!(
                matches!(listing, NameListing::Parted { .. }),
                "{file}: {listing:?}"
            );
        }
    }
}

#[tokio::test]
async fn the_side_asked_is_the_side_read() {
    use super::super::super::state::GitAfter;
    use super::super::super::state::git::GitStates;
    if !conformance::git_runs().await {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(root, "tests/support.py", APP_CASE).await;
    write(root, "tests/test_app.py", RUN_APP).await;
    conformance::isolated_git(root, &["init", "-q"]).await;
    conformance::isolated_git(root, &["add", "-A"]).await;
    conformance::isolated_git(root, &["commit", "-q", "-m", "one"]).await;
    write(root, "tests/support.py", "class AppCase:\n    pass\n").await;
    conformance::isolated_git(root, &["add", "-A"]).await;
    conformance::isolated_git(root, &["commit", "-q", "-m", "two"]).await;
    // The work tree as the first commit: no side asked reads it.
    write(root, "tests/support.py", APP_CASE).await;
    let Ok(states) = GitStates::open(
        root.to_path_buf(),
        "HEAD~1",
        &GitAfter::Commit("HEAD".to_owned()),
    )
    .await
    else {
        // A Git too old to read a commit as a checkout writes it.
        return;
    };
    let space = PyTestSpace::on(ProjectTree::git(states));
    let name = "tests/test_app.py::RunAppTest::test_missing";
    let before = space
        .resolve_at(Side::Before, &asks(&[name]), Reading::V2)
        .await
        .unwrap();
    assert_eq!(
        before[&n(name)].state(&Comparison::Bytes),
        ArtifactState::Absent
    );
    let after = space
        .resolve_at(Side::After, &asks(&[name]), Reading::V2)
        .await
        .unwrap();
    assert!(
        matches!(
            after[&n(name)].state(&Comparison::Bytes),
            ArtifactState::Unknown(_)
        ),
        "{after:?}"
    );
}

#[tokio::test]
async fn an_ask_and_a_listing_answer_the_same_for_a_class_whatever_else_is_selected() {
    if !conformance::git_runs().await {
        return;
    }
    let support = format!("{APP_CASE}# {}\n", "s".repeat(200));
    let other = format!("class Other:\n    pass\n# {}\n", "o".repeat(300));
    // The first file reads `other.py`, then `support.py`, and its walk passes its bytes
    // there; the second reads `support.py` alone, within them.
    let bytes = u64::try_from(support.len() + other.len() - 1).unwrap();
    let first = "from other import Other\nfrom support import AppCase\n\n\nclass TestFirst(Other):\n    def test_a(self):\n        pass\n\n\nclass RunFirst(AppCase):\n    def test_a(self):\n        pass\n";
    let second = "from support import AppCase\n\n\nclass RunSecond(AppCase):\n    def test_a(self):\n        pass\n";
    // Either file listed and asked first.
    for (first_at, second_at) in [
        ("tests/test_1.py", "tests/test_2.py"),
        ("tests/test_2.py", "tests/test_1.py"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        write(r, "tests/support.py", &support).await;
        write(r, "tests/other.py", &other).await;
        write(r, first_at, first).await;
        write(r, second_at, second).await;
        conformance::isolated_git(r, &["init", "-q"]).await;
        let space = PyTestSpace::new(r.to_path_buf()).with_base_bounds(WalkBounds {
            fetches: MAX_BASE_FETCHES,
            bytes,
        });
        let past = format!("{first_at}::RunFirst::test_missing");
        let plain = format!("{first_at}::TestFirst::test_missing");
        let within = format!("{second_at}::RunSecond::test_missing");
        for asked in [
            vec![within.as_str()],
            vec![past.as_str()],
            vec![plain.as_str()],
            vec![past.as_str(), plain.as_str(), within.as_str()],
        ] {
            let found = space.resolve(&asks(&asked)).await.unwrap();
            for name in &asked {
                let state = found[&n(name)].state(&Comparison::Bytes);
                if *name == past {
                    assert!(
                        matches!(state, ArtifactState::Unknown(_)),
                        "{name}: {state:?}"
                    );
                } else {
                    assert_eq!(state, ArtifactState::Absent, "{name}");
                }
            }
        }
        // A name found through the class past the bound the classes of its file meet
        // together cannot be told (#290); one through the class within it is there.
        let found_past = format!("{first_at}::RunFirst::test_a");
        let found_within = format!("{first_at}::TestFirst::test_a");
        let found = space
            .resolve(&asks(&[found_past.as_str(), found_within.as_str()]))
            .await
            .unwrap();
        let state = found[&n(&found_past)].state(&Comparison::Bytes);
        assert!(
            matches!(state, ArtifactState::Unknown(_)),
            "{found_past}: {state:?}"
        );
        let state = found[&n(&found_within)].state(&Comparison::Bytes);
        assert!(
            matches!(state, ArtifactState::Present(_)),
            "{found_within}: {state:?}"
        );
        // Listed together: the file whose class is past the bound is a part, the other
        // whole.
        let listing = space
            .list(Side::After, &select(&["tests/test_*.py"]), &Vouched::none())
            .await
            .unwrap()
            .answer;
        let NameListing::Parted { found, parts } = &listing else {
            panic!("{listing:?}");
        };
        assert_eq!(
            found,
            &BTreeSet::from([n(&format!("{second_at}::RunSecond::test_a"))])
        );
        assert_eq!(parts.len(), 1);
        let part = parts.first();
        assert_eq!(
            part.key(),
            &file::name_of(&first_at.parse::<RelPath>().unwrap()).unwrap()
        );
        assert!(
            part.why().as_str().contains("would read more than"),
            "{}",
            part.why()
        );
    }
    // Just within and just past the bound of paths: the second file asks for five (the
    // `__init__.py` of its directory, and the four files its module may be).
    for (fetches, within) in [(5, true), (4, false)] {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        write(r, "tests/support.py", &support).await;
        write(r, "tests/test_2.py", second).await;
        conformance::isolated_git(r, &["init", "-q"]).await;
        let space = PyTestSpace::new(r.to_path_buf()).with_base_bounds(WalkBounds {
            fetches,
            bytes: MAX_BASE_BYTES,
        });
        let name = "tests/test_2.py::RunSecond::test_missing";
        let state = state_of(&space, name).await;
        let listing = space
            .list(Side::After, &select(&["tests/test_2.py"]), &Vouched::none())
            .await
            .unwrap()
            .answer;
        if within {
            assert_eq!(state, ArtifactState::Absent, "{fetches}");
            assert_eq!(
                listing,
                NameListing::All(BTreeSet::from([n("tests/test_2.py::RunSecond::test_a")])),
                "{fetches}"
            );
        } else {
            assert!(
                matches!(state, ArtifactState::Unknown(_)),
                "{fetches}: {state:?}"
            );
            assert!(
                matches!(listing, NameListing::Parted { .. }),
                "{fetches}: {listing:?}"
            );
        }
    }
}

#[test]
fn when_unsettled_an_unrelated_name_stays_absent() {
    let path: RelPath = "tests/test_app.py".parse().unwrap();
    let src = format!("{RUN_APP}\n\ndef test_top():\n    pass\n");
    let names = [
        "tests/test_app.py::RunAppTest::test_runs",
        "tests/test_app.py::RunAppTest::test_missing",
        "tests/test_app.py::test_missing",
        "tests/test_app.py::test_top",
    ];
    let wanted: Vec<Wanted> = names
        .iter()
        .map(|name| TestName::parse(name).unwrap().wanted().unwrap())
        .collect();
    let Step::Reads { pending, .. } = look_up_start(&path, src.as_bytes(), wanted, Reading::V2)
    else {
        panic!("the walk asks for the files of the bases");
    };
    let told = pending.unsettled();
    // Found through the class whose bases did not settle: whether pytest collects it
    // cannot be told, for that (#290).
    assert!(
        matches!(&told[0], Looked::Told(Told::CannotTell(why @ Untellable::MayNotBeCollected { .. })) if why.to_string().contains("the reading of the bases did not settle")),
        "{told:?}"
    );
    // Not found through it: cannot be told, for that.
    assert!(
        matches!(&told[1], Looked::Told(Told::CannotTell(why)) if why.to_string().contains("the reading of the bases did not settle")),
        "{told:?}"
    );
    // Not through it: absent, as before; and found, there with its text.
    assert_eq!(told[2], Looked::Told(Told::Absent));
    let Before::There(text) = before(&src, names[3]) else {
        panic!("{} is found", names[3]);
    };
    assert_eq!(told[3], Looked::Text(text));
}

/// What `name` comes to read by `space`, in a word.
async fn word_of(space: &PyTestSpace, name: &str) -> &'static str {
    match state_of(space, name).await {
        ArtifactState::Present(_) => "there",
        ArtifactState::Absent => "absent",
        ArtifactState::Unknown(_) => "cannot tell",
    }
}

/// The listing of the file `file` by `space`: whether it is whole, and, when it is, its
/// names.
async fn listing_of(space: &PyTestSpace, file: &str) -> (bool, BTreeSet<String>) {
    let listing = space
        .list(Side::After, &select(&[file]), &Vouched::none())
        .await
        .unwrap()
        .answer;
    match listing {
        NameListing::All(names) => (
            true,
            names.iter().map(|name| name.as_str().to_owned()).collect(),
        ),
        NameListing::Parted { .. } => (false, BTreeSet::new()),
        other => panic!("{file}: {other:?}"),
    }
}

/// A test case of the project that adds `test_taken` (#289).
const ADDS: &str = "import unittest\n\n\nclass Base(unittest.TestCase):\n    def test_taken(self):\n        assert 1 + 1 == 2\n";

/// A row of the table of row X (#289): the module its base is imported from (none for
/// no module), the line that imports it, the bases of `X` as written, its own body, and
/// what `X::test_taken`, `X::test_missing`, `X::runTest` and `X::TestIn::test_x` come to,
/// and whether its file is listed whole.
type RowX<'a> = (
    &'static str,
    Option<&'a str>,
    &'static str,
    &'static str,
    &'static str,
    [&'static str; 4],
    bool,
);

const TC: &str = "import unittest\n\n\nclass Base(unittest.TestCase):\n";

#[tokio::test]
async fn a_class_of_another_name_with_no_test_is_read_through_its_bases() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    let nothing = format!("{TC}    pass\n");
    let run_only = format!("{TC}    def runTest(self):\n        pass\n");
    let may_add = format!("{TC}    class Inner:\n        pass\n");
    let off = format!("{TC}    __test__ = False\n\n    def test_taken(self):\n        pass\n");
    let untold = format!("{TC}    __test__ = False\n\n\nsetup(Base)\n");
    let (absent, there, unknown) = ("absent", "there", "cannot tell");
    let own_run = "    def runTest(self):\n        pass\n\n";
    let rows: [RowX<'_>; 15] = [
        (
            "a1",
            Some(&nothing),
            "from a1 import Base",
            "Base",
            "",
            [absent; 4],
            true,
        ),
        (
            "a2",
            Some(ADDS),
            "from a2 import Base",
            "Base",
            "",
            [there, absent, absent, absent],
            true,
        ),
        (
            "a3",
            Some(&run_only),
            "from a3 import Base",
            "Base",
            "",
            [absent, absent, unknown, absent],
            false,
        ),
        (
            "a4",
            Some(&nothing),
            "from a4 import Base",
            "Base",
            own_run,
            [absent, absent, unknown, absent],
            false,
        ),
        (
            "a5",
            Some(&may_add),
            "from a5 import Base",
            "Base",
            "",
            [unknown, unknown, unknown, absent],
            false,
        ),
        (
            "a6",
            Some(&off),
            "from a6 import Base",
            "Base",
            "",
            [absent; 4],
            true,
        ),
        (
            "a7",
            Some(&untold),
            "from a7 import Base",
            "Base",
            "",
            [unknown; 4],
            false,
        ),
        (
            "a8",
            Some("class Base:\n    def test_taken(self):\n        pass\n"),
            "from a8 import Base",
            "Base",
            "",
            [absent; 4],
            true,
        ),
        (
            "a9",
            None,
            "from django.test import TestCase as Base",
            "Base",
            "",
            // The class of the library may define a test: the file is whole all the same.
            [unknown, unknown, unknown, absent],
            true,
        ),
        (
            "a10",
            Some("class Base(\n"),
            "from a10 import Base",
            "Base",
            "",
            [unknown; 4],
            false,
        ),
        (
            "a11",
            Some(ADDS),
            "from a11 import Base",
            "Base, Missing",
            "",
            [unknown; 4],
            false,
        ),
        (
            "a12",
            None,
            "import unittest",
            "Exception",
            "",
            [absent; 4],
            true,
        ),
        (
            "a12d",
            None,
            "import unittest",
            "make_base()",
            "",
            [absent; 4],
            true,
        ),
        (
            "a13",
            None,
            "import unittest",
            "object",
            "",
            [absent; 4],
            true,
        ),
        ("a13n", None, "import unittest", "", "", [absent; 4], true),
    ];
    for (row, module, ..) in &rows {
        if let Some(text) = module {
            write(r, &format!("tests/{row}.py"), text).await;
        }
    }
    let lists = conformance::git_runs().await;
    if lists {
        conformance::isolated_git(r, &["init", "-q"]).await;
    }
    let space = PyTestSpace::new(r.to_path_buf());
    for (row, _, head, bases, body, expected, whole) in rows {
        let file = format!("tests/test_{row}.py");
        let header = if bases.is_empty() {
            "class X:".to_owned()
        } else {
            format!("class X({bases}):")
        };
        write(
            r,
            &file,
            &format!(
                "{head}\n\n\n{header}\n    backend = \"sqlite\"\n\n{body}    class TestIn:\n        def test_x(self):\n            pass\n"
            ),
        )
        .await;
        let names = [
            "X::test_taken",
            "X::test_missing",
            "X::runTest",
            "X::TestIn::test_x",
        ];
        for (segments, expected) in names.iter().zip(expected) {
            let name = format!("{file}::{segments}");
            assert_eq!(word_of(&space, &name).await, expected, "{row}: {name}");
        }
        if lists {
            let (listed_whole, listed) = listing_of(&space, &file).await;
            assert_eq!(listed_whole, whole, "{row}");
            // A listing whole lists a test taken exactly where it is there.
            if whole {
                let taken = format!("{file}::X::test_taken");
                assert_eq!(
                    listed.contains(&taken),
                    expected[0] == there,
                    "{row}: {listed:?}"
                );
            }
        }
    }
}

#[tokio::test]
async fn a_test_taken_from_the_bases_is_told_alike_in_either_order_of_two_bases() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(
        r,
        "tests/support.py",
        "import unittest\n\nfrom broken import Broken\n\n\nclass OrderCases(unittest.TestCase):\n    def test_taken(self):\n        pass\n\n\nclass Mixin(dict):\n    pass\n\n\nclass Helper(Broken):\n    pass\n",
    )
    .await;
    write(r, "tests/broken.py", "class Broken(\n").await;
    // Each pair, in both orders: the class not entered, or no test class, alike.
    for (row, (a, b, expected)) in [
        ("OrderCases", "make_mixin()", "cannot tell"),
        ("Mixin", "Exception", "absent"),
        ("OrderCases", "Missing", "cannot tell"),
        ("Helper", "Mixin", "cannot tell"),
    ]
    .into_iter()
    .enumerate()
    {
        for (nth, (first, second)) in [(a, b), (b, a)].into_iter().enumerate() {
            let file = format!("tests/test_order_{row}_{nth}.py");
            write(
                r,
                &file,
                &format!(
                    "from support import OrderCases, Mixin, Helper\n\n\nclass X({first}, {second}):\n    pass\n\n\nclass TestN({first}, {second}):\n    def test_own(self):\n        pass\n"
                ),
            )
            .await;
            let space = PyTestSpace::new(r.to_path_buf());
            let case = format!("{first}, {second}");
            assert_eq!(
                word_of(&space, &format!("{file}::X::test_taken")).await,
                expected,
                "{case}"
            );
            // A class read today on the same pair: not entered in either order.
            assert_eq!(
                word_of(&space, &format!("{file}::TestN::test_own")).await,
                "cannot tell",
                "{case}"
            );
        }
    }
}

/// The module of the table of the tests a class takes (#289): a test case that adds
/// `test_more`, a plain mixin that adds it, one that also binds `runTest`, and one that
/// may add more (a nested class).
const TAKES: &str = "import unittest\n\n\nclass Case(unittest.TestCase):\n    def test_more(self):\n        assert 1 + 1 == 2\n\n\nclass Mixin:\n    def test_more(self):\n        assert 2 == 2\n\n\nclass RunAdds(unittest.TestCase):\n    def runTest(self):\n        pass\n\n    def test_more(self):\n        pass\n\n\nclass Nested(unittest.TestCase):\n    def test_more(self):\n        pass\n\n    class Inner:\n        pass\n";

#[tokio::test]
async fn a_test_case_takes_the_tests_its_bases_add_by_name() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "tests/b.py", TAKES).await;
    let lists = conformance::git_runs().await;
    if lists {
        conformance::isolated_git(r, &["init", "-q"]).await;
    }
    let space = PyTestSpace::new(r.to_path_buf());
    let (there, absent, unknown) = ("there", "absent", "cannot tell");
    // (row, the file, its class, test_more, test_missing, listed whole)
    let rows: [(&str, &str, &str, &str, &str, bool); 12] = [
        (
            "b1",
            "import unittest\nfrom b import Mixin\n\n\nclass TestC(unittest.TestCase, Mixin):\n    pass\n",
            "TestC",
            there,
            absent,
            true,
        ),
        (
            "b2",
            "from b import Case\n\n\nclass TestC(Case):\n    pass\n",
            "TestC",
            there,
            absent,
            true,
        ),
        (
            "b3",
            "from b import Case\n\n\nclass Run(Case):\n    def test_own(self):\n        pass\n",
            "Run",
            there,
            absent,
            true,
        ),
        (
            "b4",
            "from b import Case\n\n\nclass TestC(Case):\n    def __init__(self, *args):\n        super().__init__(*args)\n",
            "TestC",
            there,
            absent,
            true,
        ),
        (
            "b5",
            "from b import Case\n\n\nclass Orders(Case):\n    backend = 1\n",
            "Orders",
            there,
            absent,
            true,
        ),
        (
            "b6",
            "from b import Mixin\n\n\nclass TestC(Mixin):\n    pass\n",
            "TestC",
            unknown,
            unknown,
            false,
        ),
        (
            "b7",
            "from b import Case\n\n\nclass TestC(Case):\n    def test_more(self):\n        return 7\n",
            "TestC",
            there,
            absent,
            true,
        ),
        (
            "b8",
            "from b import Case\n\n\nclass TestC(Case):\n    test_more = None\n",
            "TestC",
            unknown,
            unknown,
            false,
        ),
        (
            "b9",
            "from b import Case\n\n\nclass TestC(Case):\n    vars()[\"test_x\"] = check\n",
            "TestC",
            unknown,
            unknown,
            false,
        ),
        (
            "b10",
            "from b import Nested\n\n\nclass TestC(Nested):\n    pass\n",
            "TestC",
            unknown,
            unknown,
            false,
        ),
        (
            "b11",
            "from b import RunAdds\n\n\nclass TestC(RunAdds):\n    pass\n",
            "TestC",
            there,
            absent,
            true,
        ),
        (
            "b12",
            "import sys\n\nfrom b import Case\n\nif sys.version_info > (3,):\n    class TestC(Case):\n        pass\nelse:\n    class TestC:\n        pass\n",
            "TestC",
            unknown,
            unknown,
            false,
        ),
    ];
    for (row, src, class, more, missing, whole) in rows {
        let file = format!("tests/test_{row}.py");
        write(r, &file, src).await;
        let more_name = format!("{file}::{class}::test_more");
        assert_eq!(word_of(&space, &more_name).await, more, "{row}");
        assert_eq!(
            word_of(&space, &format!("{file}::{class}::test_missing")).await,
            missing,
            "{row}"
        );
        if lists {
            let (listed_whole, listed) = listing_of(&space, &file).await;
            assert_eq!(listed_whole, whole, "{row}");
            if whole {
                assert!(listed.contains(&more_name), "{row}: {listed:?}");
            }
        }
    }
    // B3: its own test keeps the text it has without the bases read.
    let b3 = "tests/test_b3.py::Run::test_own";
    let Before::There(own) = before(
        "from b import Case\n\n\nclass Run(Case):\n    def test_own(self):\n        pass\n",
        b3,
    ) else {
        panic!("{b3} is found without the bases");
    };
    let now = String::from_utf8(space.current(&n(b3)).await.unwrap().unwrap()).unwrap();
    assert!(now.contains(&own), "{now}");
    // B7: its own def, not the base's.
    let b7 = String::from_utf8(
        space
            .current(&n("tests/test_b7.py::TestC::test_more"))
            .await
            .unwrap()
            .unwrap(),
    )
    .unwrap();
    assert!(b7.contains("return 7"), "{b7}");
    // B11: unittest runs no `runTest` where a `test*` name is found.
    assert_eq!(
        word_of(&space, "tests/test_b11.py::TestC::runTest").await,
        absent
    );
    // B12 where the other twin defines it: the module may hold either (#474); under version
    // 1, there with the text of that twin's def alone, the one taken not in it.
    write(
        r,
        "tests/test_b12d.py",
        "import sys\n\nfrom b import Case\n\nif sys.version_info > (3,):\n    class TestC(Case):\n        pass\nelse:\n    class TestC:\n        def test_more(self):\n            return 12\n",
    )
    .await;
    let b12d = "tests/test_b12d.py::TestC::test_more";
    assert_eq!(word_of(&space, b12d).await, unknown);
    let b12d = earlier_text(&space, b12d).await;
    assert!(b12d.contains("return 12"), "{b12d}");
    assert!(!b12d.contains("1 + 1 == 2"), "{b12d}");
}

#[tokio::test]
async fn the_text_of_a_test_taken_is_the_def_python_finds_first() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "tests/b.py", TAKES).await;
    // C1: the one def, framed under the test's own file, the base's file held.
    write(
        r,
        "tests/test_c1.py",
        "from b import Case\n\n\nclass SqliteOrders(Case):\n    backend = \"sqlite\"\n",
    )
    .await;
    let own = "def test_more ( self ) :\n\tassert 1 + 1 == 2\n";
    let c1 = text(r, "tests/test_c1.py::SqliteOrders::test_more")
        .await
        .unwrap();
    let file = "tests/test_c1.py";
    assert!(
        c1.starts_with(&format!("#@ {} {} {file}\n{own}", file.len(), own.len())),
        "{c1}"
    );
    assert!(c1.contains("#@ 10 "), "the frame of tests/b.py: {c1}");
    // C2: the first of two bases that define it.
    write(
        r,
        "tests/c2.py",
        "class A:\n    def test_more(self):\n        return \"a\"\n\n\nclass B:\n    def test_more(self):\n        return \"b\"\n",
    )
    .await;
    write(
        r,
        "tests/test_c2.py",
        "import unittest\nfrom c2 import A, B\n\n\nclass TestC(unittest.TestCase, A, B):\n    pass\n",
    )
    .await;
    let c2 = text(r, "tests/test_c2.py::TestC::test_more").await.unwrap();
    assert!(
        c2.contains("def test_more ( self ) :\n\treturn \"a\"\n#@"),
        "{c2}"
    );
    // C3: a base that overrides the def of its own base.
    write(
        r,
        "tests/c3.py",
        "import unittest\n\n\nclass Root(unittest.TestCase):\n    def test_more(self):\n        return \"root\"\n\n\nclass Mid(Root):\n    def test_more(self):\n        return \"mid\"\n",
    )
    .await;
    write(
        r,
        "tests/test_c3.py",
        "from c3 import Mid\n\n\nclass TestC(Mid):\n    pass\n",
    )
    .await;
    let c3 = text(r, "tests/test_c3.py::TestC::test_more").await.unwrap();
    assert!(
        c3.contains("def test_more ( self ) :\n\treturn \"mid\"\n#@"),
        "{c3}"
    );
    // C4: twins of it in the class that defines it, joined in the order of its file.
    write(
        r,
        "tests/c4.py",
        "import unittest\n\n\nclass Base(unittest.TestCase):\n    if FLAG:\n        def test_more(self):\n            return 1\n    else:\n        def test_more(self):\n            return 2\n",
    )
    .await;
    write(
        r,
        "tests/test_c4.py",
        "from c4 import Base\n\n\nclass TestC(Base):\n    pass\n",
    )
    .await;
    let c4 = text(r, "tests/test_c4.py::TestC::test_more").await.unwrap();
    assert!(
        c4.contains(
            "def test_more ( self ) :\n\treturn 1\n\ndef test_more ( self ) :\n\treturn 2\n#@"
        ),
        "{c4}"
    );
    // C5: bases Python cannot order.
    write(
        r,
        "tests/c5.py",
        "import unittest\n\n\nclass A(unittest.TestCase):\n    def test_more(self):\n        pass\n\n\nclass B(A):\n    pass\n",
    )
    .await;
    write(
        r,
        "tests/test_c5.py",
        "from c5 import A, B\n\n\nclass TestC(A, B):\n    pass\n",
    )
    .await;
    let c5 = unknown_why(r, "tests/test_c5.py::TestC::test_more").await;
    assert!(c5.contains("no order Python can make"), "{c5}");
    // An edit of the def in the base changes the text; one of another test does not.
    let before = text(r, "tests/test_c3.py::TestC::test_more").await.unwrap();
    write(
        r,
        "tests/c3.py",
        "import unittest\n\n\nclass Root(unittest.TestCase):\n    def test_more(self):\n        return \"root\"\n\n\nclass Mid(Root):\n    def test_more(self):\n        return \"mid!\"\n",
    )
    .await;
    let after = text(r, "tests/test_c3.py::TestC::test_more").await.unwrap();
    assert_ne!(before, after);
}

#[tokio::test]
async fn an_import_of_a_test_name_whose_base_adds_tests_names_them() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "tests/b.py", TAKES).await;
    let file = "tests/test_uses.py";
    write(
        r,
        file,
        "from b import Case as TestBase\n\n\nclass TestUses(TestBase):\n    pass\n",
    )
    .await;
    let lists = conformance::git_runs().await;
    if lists {
        conformance::isolated_git(r, &["init", "-q"]).await;
    }
    let space = PyTestSpace::new(r.to_path_buf());
    assert_eq!(
        word_of(&space, "tests/test_uses.py::TestUses::test_more").await,
        "there"
    );
    // pytest collects `TestBase::test_more` too, under the name the import binds (#449).
    assert_eq!(
        word_of(&space, "tests/test_uses.py::TestBase::test_more").await,
        "there"
    );
    assert_eq!(
        word_of(&space, "tests/test_uses.py::TestBase::test_missing").await,
        "absent"
    );
    if lists {
        assert_eq!(
            listing_of(&space, file).await,
            (
                true,
                BTreeSet::from([
                    format!("{file}::TestBase::test_more"),
                    format!("{file}::TestUses::test_more"),
                ])
            )
        );
    }
}

#[tokio::test]
async fn a_class_of_row_x_changes_nothing_of_the_other_tests_of_its_file() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "tests/support.py", APP_CASE).await;
    write(r, "tests/b.py", TAKES).await;
    let other = "def test_alone():\n    pass\n";
    let with = format!("from b import Case\n\n\nclass Orders(Case):\n    pass\n\n\n{other}");
    write(r, "tests/test_with.py", &with).await;
    // Another test keeps the class whole in what it holds, as without its bases.
    let alone = text(r, "tests/test_with.py::test_alone").await.unwrap();
    assert!(alone.contains("class Orders ( Case ) :"), "{alone}");
    // An ask whose names are found through no class read reads no file.
    let none = PyTestSpace::new(r.to_path_buf()).with_base_bounds(WalkBounds {
        fetches: 0,
        bytes: 0,
    });
    assert!(matches!(
        state_of(&none, "tests/test_with.py::test_alone").await,
        ArtifactState::Present(_)
    ));
    // The classes read today come to what they came to without a class of row X beside
    // them, within and past the bounds of the walk: the class of row X is read after
    // them.
    let today = format!("{RUN_APP}\n\n{other}");
    let beside =
        format!("from b import Case\n{RUN_APP}\n\nclass Orders(Case):\n    pass\n\n\n{other}");
    write(r, "tests/test_today.py", &today).await;
    write(r, "tests/test_beside.py", &beside).await;
    for fetches in 0..12 {
        let bounded = PyTestSpace::new(r.to_path_buf()).with_base_bounds(WalkBounds {
            fetches,
            bytes: MAX_BASE_BYTES,
        });
        for name in ["RunAppTest::test_runs", "RunAppTest::test_missing"] {
            assert_eq!(
                word_of(&bounded, &format!("tests/test_today.py::{name}")).await,
                word_of(&bounded, &format!("tests/test_beside.py::{name}")).await,
                "{fetches}: {name}"
            );
        }
    }
}

/// A row of the table of an import read as a class (#449): the module `Base` is imported
/// from (none for none of the project), the line that imports it, with `{local}` for the
/// name it binds; what `L::test_total`, `L::test_missing`, `L::runTest` and
/// `L::Inner::x` come to under another name, and whether its file is listed whole; the
/// same under a name that starts with `Test`.
type RowE = (
    &'static str,
    Option<String>,
    &'static str,
    [&'static str; 4],
    bool,
    [&'static str; 4],
    bool,
);

#[tokio::test]
async fn a_test_case_imported_is_read_under_the_name_it_is_imported_as() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    let total = "    def test_total(self):\n        pass\n";
    let adds = format!("{TC}{total}");
    let nothing = format!("{TC}    pass\n");
    let run_only = format!("{TC}    def runTest(self):\n        pass\n");
    let may_add = format!("{TC}{total}\n    class Inner:\n        pass\n");
    let off = format!("{TC}    __test__ = False\n\n{total}");
    let untold = format!("{TC}    __test__ = False\n\n{total}\n\nsetup(Base)\n");
    let (there, absent, unknown) = ("there", "absent", "cannot tell");
    let from = "from {row} import Base as {local}";
    let rows: [RowE; 12] = [
        // E1 to E6: a test case that adds `test_total`, adds nothing, binds `runTest`
        // alone, may add, is switched off, whose switch cannot be told.
        (
            "e1",
            Some(adds),
            from,
            [there, absent, absent, absent],
            true,
            [there, absent, absent, absent],
            true,
        ),
        (
            "e2",
            Some(nothing),
            from,
            [absent; 4],
            true,
            [absent; 4],
            true,
        ),
        (
            "e3",
            Some(run_only),
            from,
            [absent, absent, unknown, absent],
            false,
            [unknown; 4],
            false,
        ),
        (
            "e4",
            Some(may_add),
            from,
            [unknown; 4],
            false,
            [unknown; 4],
            false,
        ),
        ("e5", Some(off), from, [absent; 4], true, [absent; 4], true),
        (
            "e6",
            Some(untold),
            from,
            [unknown; 4],
            false,
            [unknown; 4],
            false,
        ),
        // E7: a plain class that adds `test_total`.
        (
            "e7",
            Some(format!("class Base:\n{total}")),
            from,
            [absent; 4],
            true,
            [unknown; 4],
            false,
        ),
        // E8: a class of a module that is no file of the project, which may define a test:
        // a name asked through it cannot be told, and the file is whole all the same.
        (
            "e8",
            None,
            "from django.test import TestCase as {local}",
            [unknown, unknown, unknown, absent],
            true,
            [unknown; 4],
            false,
        ),
        // E9: a module that does not lex; one that may bind the name by a star import.
        (
            "e9",
            Some("class Base(\n".to_owned()),
            from,
            [unknown; 4],
            false,
            [unknown; 4],
            false,
        ),
        (
            "e9s",
            Some("from elsewhere import *\n".to_owned()),
            from,
            [unknown; 4],
            false,
            [unknown; 4],
            false,
        ),
        // E10: a function, and a name its module does not bind.
        (
            "e10",
            Some("def Base():\n    pass\n".to_owned()),
            from,
            [absent; 4],
            true,
            [unknown; 4],
            false,
        ),
        (
            "e10u",
            Some("x = 1\n".to_owned()),
            from,
            [absent; 4],
            true,
            [unknown; 4],
            false,
        ),
    ];
    for (row, module, ..) in &rows {
        if let Some(text) = module {
            write(r, &format!("tests/{row}.py"), text).await;
        }
    }
    let lists = conformance::git_runs().await;
    if lists {
        conformance::isolated_git(r, &["init", "-q"]).await;
    }
    let space = PyTestSpace::new(r.to_path_buf());
    for (row, _, line, other, other_whole, named, named_whole) in rows {
        for (local, words, whole) in [
            ("Orders", other, other_whole),
            ("TestOrders", named, named_whole),
        ] {
            let file = format!("tests/test_{row}_{local}.py");
            let head = line.replace("{row}", row).replace("{local}", local);
            write(
                r,
                &file,
                &format!("{head}\n\n\ndef test_alone():\n    pass\n"),
            )
            .await;
            let names = ["test_total", "test_missing", "runTest", "Inner::x"];
            for (segments, expected) in names.iter().zip(words) {
                let name = format!("{file}::{local}::{segments}");
                assert_eq!(word_of(&space, &name).await, expected, "{row}: {name}");
            }
            if lists {
                let (listed_whole, listed) = listing_of(&space, &file).await;
                assert_eq!(listed_whole, whole, "{row}: {local}");
                if whole {
                    let mut expected = BTreeSet::from([format!("{file}::test_alone")]);
                    if words[0] == there {
                        expected.insert(format!("{file}::{local}::test_total"));
                    }
                    assert_eq!(listed, expected, "{row}: {local}");
                }
            }
        }
    }
}

#[tokio::test]
async fn an_import_of_a_test_case_is_read_in_each_form_pytest_collects() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(
        r,
        "tests/support.py",
        &format!("{ORDER_CASES}\n\nclass Helper:\n    pass\n"),
    )
    .await;
    write(
        r,
        "tests/helpers/__init__.py",
        "from .cases import OrderCases\n",
    )
    .await;
    write(r, "tests/helpers/cases.py", ORDER_CASES).await;
    write(r, "pkg/__init__.py", "").await;
    write(r, "pkg/support.py", ORDER_CASES).await;
    let (there, absent, unknown) = ("there", "absent", "cannot tell");
    // (the file, its text, the name asked in it, what it comes to)
    let cases = [
        (
            "tests/test_bare.py",
            "from support import OrderCases\n",
            "OrderCases::test_total",
            there,
        ),
        (
            "tests/test_as.py",
            "from support import OrderCases as Orders\n",
            "Orders::test_total",
            there,
        ),
        (
            "pkg/test_rel.py",
            "from .support import OrderCases\n",
            "OrderCases::test_total",
            there,
        ),
        (
            "tests/test_handed.py",
            "from helpers import OrderCases\n",
            "OrderCases::test_total",
            there,
        ),
        // In a block of the module level, or bound by two imports: pytest may bind the
        // name to the test case or not, so a name through it cannot be told; a helper
        // that gives no test there is nothing, as a direct import of it is.
        (
            "tests/test_if.py",
            "import sys\n\nif sys.version_info > (3,):\n    from support import OrderCases\n",
            "OrderCases::test_total",
            unknown,
        ),
        (
            "tests/test_checking.py",
            "from typing import TYPE_CHECKING\n\nif TYPE_CHECKING:\n    from support import OrderCases\n",
            "OrderCases::test_total",
            unknown,
        ),
        (
            "tests/test_twice.py",
            "try:\n    from support import OrderCases\nexcept ImportError:\n    from other import OrderCases\n",
            "OrderCases::test_total",
            unknown,
        ),
        (
            "tests/test_helper.py",
            "from typing import TYPE_CHECKING\n\nif TYPE_CHECKING:\n    from support import Helper\n",
            "Helper::test_total",
            absent,
        ),
        // As before: no class through a module, nor through a class that is no test
        // class (entered for nothing, whatever its body binds); a star import may make
        // it.
        (
            "tests/test_module.py",
            "import support\n",
            "support::OrderCases::test_total",
            absent,
        ),
        (
            "tests/test_in_class.py",
            "class Holder:\n    from support import OrderCases\n",
            "Holder::OrderCases::test_total",
            absent,
        ),
        // In the body of a test class, which pytest's plain collector reads as a
        // module's: read as on the module level (#464).
        (
            "tests/test_in_test_class.py",
            "class TestHolder:\n    from support import OrderCases\n",
            "TestHolder::OrderCases::test_total",
            there,
        ),
        (
            "tests/test_star.py",
            "from support import *\n",
            "OrderCases::test_total",
            unknown,
        ),
    ];
    for (file, src, _, _) in &cases {
        write(r, file, src).await;
    }
    // The import and a class built on it: both list the test.
    let both = "tests/test_both.py";
    write(
        r,
        both,
        "from support import OrderCases\n\n\nclass SqliteOrders(OrderCases):\n    backend = \"sqlite\"\n",
    )
    .await;
    let lists = conformance::git_runs().await;
    if lists {
        conformance::isolated_git(r, &["init", "-q"]).await;
    }
    let space = PyTestSpace::new(r.to_path_buf());
    for (file, _, sought, expected) in cases {
        let name = format!("{file}::{sought}");
        assert_eq!(word_of(&space, &name).await, expected, "{name}");
    }
    // The reason of an import read only where its block runs.
    let why = why_of(&space, "tests/test_checking.py::OrderCases::test_total").await;
    assert!(
        why.contains("`from support import OrderCases` at 4:5 may make one, as the name it binds is bound by it only where its block runs"),
        "{why}"
    );
    if lists {
        assert!(!listing_of(&space, "tests/test_checking.py").await.0);
        assert_eq!(
            listing_of(&space, "tests/test_helper.py").await,
            (true, BTreeSet::new())
        );
        assert_eq!(
            listing_of(&space, "tests/test_in_test_class.py").await,
            (
                true,
                BTreeSet::from([
                    "tests/test_in_test_class.py::TestHolder::OrderCases::test_total".to_owned()
                ])
            )
        );
    }
    for class in ["OrderCases", "SqliteOrders"] {
        assert_eq!(
            word_of(&space, &format!("{both}::{class}::test_total")).await,
            there,
            "{class}"
        );
    }
    if lists {
        assert_eq!(
            listing_of(&space, both).await,
            (
                true,
                BTreeSet::from([
                    format!("{both}::OrderCases::test_total"),
                    format!("{both}::SqliteOrders::test_total"),
                ])
            )
        );
    }
}

#[tokio::test]
async fn a_name_bound_by_an_import_and_by_a_class_or_a_module_is_read_by_the_binding_held() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(
        r,
        "tests/support.py",
        &format!("{ORDER_CASES}\n\nclass Helper:\n    pass\n"),
    )
    .await;
    let local = "import unittest\n\n\nclass OrderCases(unittest.TestCase):\n    def test_total(self):\n        return 0\n\n    def test_local(self):\n        pass\n";
    let (there, absent, unknown) = ("there", "absent", "cannot tell");
    // (the file, its text, what `OrderCases::test_total` and `OrderCases::test_local`
    // come to, and whether it is listed whole, with its names)
    let cases = [
        // The class first, the import last: pytest collects the test case imported.
        (
            "tests/test_class_first.py",
            format!("{local}\n\nfrom support import OrderCases\n"),
            [there, absent],
            Some(vec!["OrderCases::test_total"]),
        ),
        (
            "tests/test_module_first.py",
            "import support as OrderCases\nfrom support import OrderCases\n".to_owned(),
            [there, absent],
            Some(vec!["OrderCases::test_total"]),
        ),
        // The import first: the class, or the module, overwrites it.
        (
            "tests/test_import_first.py",
            format!("from support import OrderCases\n{local}"),
            [there, there],
            Some(vec!["OrderCases::test_local", "OrderCases::test_total"]),
        ),
        (
            "tests/test_module_last.py",
            "from support import OrderCases\nimport support as OrderCases\n".to_owned(),
            [absent, absent],
            Some(vec![]),
        ),
        // A fallback class: pytest collects one of the two, by running the file; the test
        // the class defines, there before, cannot be told.
        (
            "tests/test_fallback.py",
            "import unittest\n\ntry:\n    from support import OrderCases\nexcept ImportError:\n    class OrderCases(unittest.TestCase):\n        def test_local(self):\n            pass\n".to_owned(),
            [unknown, unknown],
            None,
        ),
    ];
    for (file, src, ..) in &cases {
        write(r, file, src).await;
    }
    write(
        r,
        "tests/test_fallback_case.py",
        "import unittest\n\ntry:\n    from support import Helper as Cases\nexcept ImportError:\n    class Cases(unittest.TestCase):\n        def test_local(self):\n            pass\n",
    )
    .await;
    let lists = conformance::git_runs().await;
    if lists {
        conformance::isolated_git(r, &["init", "-q"]).await;
    }
    let space = PyTestSpace::new(r.to_path_buf());
    for (file, _, words, listed) in cases {
        for (function, expected) in ["test_total", "test_local"].into_iter().zip(words) {
            let name = format!("{file}::OrderCases::{function}");
            assert_eq!(word_of(&space, &name).await, expected, "{name}");
        }
        if lists {
            let expected = match listed {
                Some(names) => (
                    true,
                    names
                        .into_iter()
                        .map(|name| format!("{file}::{name}"))
                        .collect(),
                ),
                None => (false, BTreeSet::new()),
            };
            assert_eq!(listing_of(&space, file).await, expected, "{file}");
        }
    }
    // The test the import takes has the text of the test case imported, not that of the
    // class it overwrites; the class overwriting the import has its own.
    let taken = text(r, "tests/test_class_first.py::OrderCases::test_total")
        .await
        .unwrap();
    assert!(taken.contains("assert 1 + 1 == 2"), "{taken}");
    let own = text(r, "tests/test_import_first.py::OrderCases::test_total")
        .await
        .unwrap();
    assert!(own.contains("return 0"), "{own}");
    // The reason of a fallback class that gives a test where the import gives none.
    let why = why_of(&space, "tests/test_fallback_case.py::Cases::test_local").await;
    assert!(
        why.contains("`class Cases ( unittest . TestCase )` at 6:5 may make one, as the name it binds is bound by it only where its block runs, or beside another binding of it"),
        "{why}"
    );
}

#[tokio::test]
async fn the_text_of_a_test_an_import_takes_is_the_def_of_the_class_imported() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    let support = "import unittest\n\n\nclass OrderCases(unittest.TestCase):\n    def test_other(self):\n        return 0\n\n    def test_total(self):\n        assert 1 + 1 == 2\n";
    write(r, "tests/support.py", support).await;
    let file = "tests/test_orders.py";
    write(r, file, "from support import OrderCases\n").await;
    let name = "tests/test_orders.py::OrderCases::test_total";
    // The def of the class imported, framed under the test's own file; the module of
    // the class held.
    let own = "def test_total ( self ) :\n\tassert 1 + 1 == 2\n";
    let told = text(r, name).await.unwrap();
    assert!(
        told.starts_with(&format!("#@ {} {} {file}\n{own}", file.len(), own.len())),
        "{told}"
    );
    assert!(
        told.contains("#@ 16 "),
        "the frame of tests/support.py: {told}"
    );
    // An edit of another test of the class keeps it; one of its def changes it.
    write(
        r,
        "tests/support.py",
        &support.replace("return 0", "return 1"),
    )
    .await;
    assert_eq!(text(r, name).await.unwrap(), told);
    write(
        r,
        "tests/support.py",
        &support.replace("1 + 1 == 2", "2 + 2 == 4"),
    )
    .await;
    assert_ne!(text(r, name).await.unwrap(), told);
    // A class that overrides the def of its base: its own, the class imported first.
    write(
        r,
        "tests/mid.py",
        "import unittest\n\n\nclass Root(unittest.TestCase):\n    def test_total(self):\n        return \"root\"\n\n\nclass Mid(Root):\n    def test_total(self):\n        return \"mid\"\n",
    )
    .await;
    write(r, "tests/test_mid.py", "from mid import Mid\n").await;
    let mid = text(r, "tests/test_mid.py::Mid::test_total").await.unwrap();
    assert!(
        mid.contains("def test_total ( self ) :\n\treturn \"mid\"\n#@"),
        "{mid}"
    );
    // Taken from its base by the class imported: the def of that base.
    write(
        r,
        "tests/leaf.py",
        "from mid import Root\n\n\nclass Leaf(Root):\n    pass\n",
    )
    .await;
    write(r, "tests/test_leaf.py", "from leaf import Leaf\n").await;
    let leaf = text(r, "tests/test_leaf.py::Leaf::test_total")
        .await
        .unwrap();
    assert!(
        leaf.contains("def test_total ( self ) :\n\treturn \"root\"\n#@"),
        "{leaf}"
    );
}

#[tokio::test]
async fn an_import_is_read_alike_in_either_order_of_the_bases_of_what_it_binds() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    let pairs = [
        ("OrderCases", "make_mixin()", "cannot tell"),
        ("Mixin", "Exception", "absent"),
        ("OrderCases", "Missing", "cannot tell"),
        ("Helper", "Mixin", "cannot tell"),
    ];
    let mut support = String::from(
        "import unittest\n\nfrom broken import Broken\n\n\nclass OrderCases(unittest.TestCase):\n    def test_taken(self):\n        pass\n\n\nclass Mixin(dict):\n    pass\n\n\nclass Helper(Broken):\n    pass\n",
    );
    for (row, (a, b, _)) in pairs.iter().enumerate() {
        for (nth, (first, second)) in [(a, b), (b, a)].into_iter().enumerate() {
            support.push_str(&format!(
                "\n\nclass N{row}x{nth}({first}, {second}):\n    pass\n"
            ));
        }
    }
    write(r, "tests/support.py", &support).await;
    write(r, "tests/broken.py", "class Broken(\n").await;
    let space = PyTestSpace::new(r.to_path_buf());
    for (row, (a, b, expected)) in pairs.into_iter().enumerate() {
        for nth in 0..2 {
            let class = format!("N{row}x{nth}");
            let file = format!("tests/test_{class}.py");
            write(r, &file, &format!("from support import {class}\n")).await;
            assert_eq!(
                word_of(&space, &format!("{file}::{class}::test_taken")).await,
                expected,
                "{a}, {b}: {nth}"
            );
        }
    }
}

#[tokio::test]
async fn the_imports_are_read_after_the_classes_within_the_same_bounds() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "tests/support.py", APP_CASE).await;
    write(r, "tests/b.py", TAKES).await;
    let other = "def test_alone():\n    pass\n";
    let today = format!("{RUN_APP}\n\n{other}");
    let beside = format!("from b import Case\n{RUN_APP}\n\n{other}");
    write(r, "tests/test_today.py", &today).await;
    write(r, "tests/test_beside.py", &beside).await;
    let lists = conformance::git_runs().await;
    if lists {
        conformance::isolated_git(r, &["init", "-q"]).await;
    }
    let taken = "tests/test_beside.py::Case::test_more";
    // Within and past the bounds of the walk: the class comes to what it comes to without
    // the import; the name through the import is never absent, and cannot be told where
    // the bounds leave it unread.
    let mut cut = false;
    for fetches in 0..12 {
        let bounded = PyTestSpace::new(r.to_path_buf()).with_base_bounds(WalkBounds {
            fetches,
            bytes: MAX_BASE_BYTES,
        });
        for name in [
            "RunAppTest::test_runs",
            "RunAppTest::test_missing",
            "test_alone",
        ] {
            assert_eq!(
                word_of(&bounded, &format!("tests/test_today.py::{name}")).await,
                word_of(&bounded, &format!("tests/test_beside.py::{name}")).await,
                "{fetches}: {name}"
            );
        }
        let through = word_of(&bounded, taken).await;
        assert_ne!(through, "absent", "{fetches}");
        let settled = word_of(&bounded, "tests/test_beside.py::RunAppTest::test_missing").await;
        if settled == "absent" && through == "cannot tell" {
            cut = true;
            if lists {
                assert!(
                    !listing_of(&bounded, "tests/test_beside.py").await.0,
                    "{fetches}"
                );
            }
        }
    }
    assert!(cut, "no bound leaves the class read and the import not");
    let space = PyTestSpace::new(r.to_path_buf());
    assert_eq!(word_of(&space, taken).await, "there");
    if lists {
        assert_eq!(
            listing_of(&space, "tests/test_beside.py").await,
            (
                true,
                BTreeSet::from([
                    taken.to_owned(),
                    "tests/test_beside.py::RunAppTest::test_runs".to_owned(),
                    "tests/test_beside.py::test_alone".to_owned(),
                ])
            )
        );
    }
}

/// A test class whose body imports a test case (#464), with what runs with a test of
/// it: its setup, a fixture its tests ask for, one that runs for every test, one no
/// test asks for, and another test; and a test class beside it with a fixture of the
/// same name.
const ORDERS_AROUND: &str = "import pytest\n\n\nclass TestOrders:\n    from support import OrderCases\n\n    backend = \"sqlite\"\n\n    def setup_method(self):\n        self.n = 1\n\n    @pytest.fixture\n    def db(self):\n        return \"around\"\n\n    @pytest.fixture(autouse=True)\n    def clean(self):\n        yield\n\n    @pytest.fixture\n    def unused(self):\n        return 0\n\n    def test_other(self):\n        pass\n\n\nclass TestElse:\n    @pytest.fixture\n    def db(self):\n        return \"else\"\n\n    def test_else(self):\n        pass\n";

#[tokio::test]
async fn a_test_case_imported_in_a_test_class_is_there_with_the_class_around_on_its_way() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    let support = "import unittest\n\n\nclass OrderCases(unittest.TestCase):\n    def test_total(self, db):\n        assert db\n";
    write(r, "tests/support.py", support).await;
    write(r, "tests/test_orders.py", ORDERS_AROUND).await;
    let name = "tests/test_orders.py::TestOrders::OrderCases::test_total";
    let told = text(r, name).await.unwrap();
    // Its own text the `def` of the test case imported, framed under its own file.
    let own = "def test_total ( self , db ) :\n\tassert db\n";
    assert!(
        told.starts_with(&format!("#@ 20 {} tests/test_orders.py\n{own}", own.len())),
        "{told}"
    );
    // The class around the import is its way: its header, the import, its attributes,
    // `setup_method`, the fixture its test asks for and the one that runs for every
    // test; not the fixture no test asks for, another test, nor the class off its way.
    assert!(
        told.contains("class TestOrders :\n\tfrom support import OrderCases\n\tbackend = \"sqlite\"\n\tdef setup_method ( self ) :\n\t\tself . n = 1\n\t@ pytest . fixture\n\tdef db ( self ) :\n\t\treturn \"around\"\n\t@ pytest . fixture ( autouse = True )\n\tdef clean ( self ) :\n\t\tyield\n"),
        "{told}"
    );
    for cut in ["unused", "test_other", "TestElse", "\"else\""] {
        assert!(!told.contains(cut), "{cut}: {told}");
    }
    // The file of the test case held.
    assert!(
        told.contains("#@ 16 "),
        "the frame of tests/support.py: {told}"
    );
    // Another test of the class around keeps its text across an edit of the `def` the
    // import takes; that `def`'s test changes.
    let other = "tests/test_orders.py::TestOrders::test_other";
    let other_told = text(r, other).await.unwrap();
    assert!(
        other_told
            .starts_with("#@ 20 32 tests/test_orders.py\ndef test_other ( self ) :\n\tpass\n"),
        "{other_told}"
    );
    write(
        r,
        "tests/support.py",
        &support.replace("assert db", "assert not db"),
    )
    .await;
    assert_eq!(text(r, other).await.unwrap(), other_told);
    assert_ne!(text(r, name).await.unwrap(), told);
}

#[tokio::test]
async fn the_imports_of_class_bodies_are_read_after_the_module_level_within_the_same_bounds() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    // A module-level import two steps away: a package hands the test case on.
    write(
        r,
        "tests/helpers/__init__.py",
        "from .cases import OrderCases\n",
    )
    .await;
    write(r, "tests/helpers/cases.py", ORDER_CASES).await;
    write(
        r,
        "tests/support.py",
        "import unittest\n\n\nclass Other(unittest.TestCase):\n    def test_more(self):\n        pass\n",
    )
    .await;
    let module = "from helpers import OrderCases\n\n\ndef test_alone():\n    pass\n";
    let bodies = "class TestFirst:\n    from support import Other\n\n\nclass TestSecond:\n    from extra import More\n\n\n";
    write(r, "tests/test_today.py", module).await;
    write(r, "tests/test_beside.py", &format!("{bodies}{module}")).await;
    let lists = conformance::git_runs().await;
    if lists {
        conformance::isolated_git(r, &["init", "-q"]).await;
    }
    let through = "tests/test_beside.py::TestFirst::Other::test_more";
    // Within and past each bound of files of the walk: the names of the module level
    // come to what they come to without the imports of the class bodies; a name through
    // one of those is never absent, and cannot be told where the bounds leave it unread.
    let mut cut = false;
    for fetches in 0..24 {
        let bounded = PyTestSpace::new(r.to_path_buf()).with_base_bounds(WalkBounds {
            fetches,
            bytes: MAX_BASE_BYTES,
        });
        for name in [
            "OrderCases::test_total",
            "OrderCases::test_missing",
            "test_alone",
        ] {
            assert_eq!(
                word_of(&bounded, &format!("tests/test_today.py::{name}")).await,
                word_of(&bounded, &format!("tests/test_beside.py::{name}")).await,
                "{fetches}: {name}"
            );
        }
        let word = word_of(&bounded, through).await;
        assert_ne!(word, "absent", "{fetches}");
        let module_read =
            word_of(&bounded, "tests/test_beside.py::OrderCases::test_total").await == "there";
        if module_read && word == "cannot tell" {
            cut = true;
            if lists {
                assert!(
                    !listing_of(&bounded, "tests/test_beside.py").await.0,
                    "{fetches}"
                );
            }
        }
    }
    assert!(
        cut,
        "no bound leaves the module level read and a class body not"
    );
    let space = PyTestSpace::new(r.to_path_buf());
    assert_eq!(word_of(&space, through).await, "there");
    if lists {
        assert_eq!(
            listing_of(&space, "tests/test_beside.py").await,
            (
                true,
                BTreeSet::from([
                    through.to_owned(),
                    "tests/test_beside.py::OrderCases::test_total".to_owned(),
                    "tests/test_beside.py::test_alone".to_owned(),
                ])
            )
        );
    }
}

#[test]
fn a_walk_given_up_before_a_class_body_settles_leaves_its_imports_untold() {
    let path: RelPath = "tests/test_orders.py".parse().unwrap();
    // Nothing but the import of the class body needs a file: the first pass asks in
    // the fourth stage.
    let src = "class TestHolder:\n    from support import OrderCases\n\n    def test_own(self):\n        pass\n";
    let names = [
        "tests/test_orders.py::TestHolder::OrderCases::test_total",
        "tests/test_orders.py::TestHolder::test_missing",
    ];
    let wanted: Vec<Wanted> = names
        .iter()
        .map(|name| TestName::parse(name).unwrap().wanted().unwrap())
        .collect();
    let Step::Reads { pending, .. } = look_up_start(&path, src.as_bytes(), wanted, Reading::V2)
    else {
        panic!("the walk asks for the files of the import");
    };
    let told = pending.unsettled();
    // Through the import not settled: cannot be told, never absent.
    assert!(
        matches!(&told[0], Looked::Told(Told::CannotTell(_))),
        "{told:?}"
    );
    // Not through it: absent, as before.
    assert_eq!(told[1], Looked::Told(Told::Absent));
}

#[tokio::test]
async fn a_listing_counts_the_bytes_the_imports_of_class_bodies_read() {
    if !conformance::git_runs().await {
        return;
    }
    let support = format!("{ORDER_CASES}# {}\n", "s".repeat(2000));
    let first = "def test_a():\n    pass\n";
    let with = "class TestHolder:\n    from support import OrderCases\n\n    def test_b(self):\n        pass\n";
    let without = "class TestHolder:\n    def test_b(self):\n        pass\n";
    let last = "def test_c():\n    pass\n";
    // The bytes of the three files of tests, and some to spare: not those of the module.
    let bytes = u64::try_from(first.len() + with.len() + last.len() + 64).unwrap();
    for (middle, stops) in [(without, false), (with, true)] {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        write(r, "tests/support.py", &support).await;
        write(r, "tests/test_a.py", first).await;
        write(r, "tests/test_b.py", middle).await;
        write(r, "tests/test_c.py", last).await;
        conformance::isolated_git(r, &["init", "-q"]).await;
        let space = PyTestSpace::new(r.to_path_buf()).with_limits(ScanLimits {
            total_bytes: bytes,
            ..ScanLimits::default()
        });
        let listing = space
            .list(Side::After, &select(&["tests/test_*.py"]), &Vouched::none())
            .await
            .unwrap()
            .answer;
        if !stops {
            assert_eq!(
                listing,
                NameListing::All(BTreeSet::from([
                    n("tests/test_a.py::test_a"),
                    n("tests/test_b.py::TestHolder::test_b"),
                    n("tests/test_c.py::test_c"),
                ]))
            );
            continue;
        }
        // The listing stops at the file whose class body imports: the file before it
        // listed, that file and the one after it, which imports nothing, not.
        let NameListing::Some { found, why } = &listing else {
            panic!("{listing:?}");
        };
        assert_eq!(found, &BTreeSet::from([n("tests/test_a.py::test_a")]));
        assert!(
            why.as_str()
                .contains("the listing stops after reading 1 file(s)"),
            "{why}"
        );
    }
}

/// A row of the tables of what pytest collects: the file of tests, its text, the names
/// asked in it with what each comes to, and, when it is listed whole, the names listed.
type Collects<'a> = (
    &'a str,
    &'a str,
    &'a [(&'a str, &'a str)],
    Option<&'a [&'a str]>,
);

/// Each row of `rows`, over the files `files`, by an ask and by a listing.
async fn collects(files: &[(&str, &str)], rows: &[Collects<'_>]) {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    for (at, text) in files {
        write(r, at, text).await;
    }
    for (file, src, ..) in rows {
        write(r, &format!("tests/{file}.py"), src).await;
    }
    let lists = conformance::git_runs().await;
    if lists {
        conformance::isolated_git(r, &["init", "-q"]).await;
    }
    let space = PyTestSpace::new(r.to_path_buf());
    for (file, _, names, listed) in rows {
        let path = format!("tests/{file}.py");
        for (name, word) in *names {
            let name = format!("{path}::{name}");
            assert_eq!(word_of(&space, &name).await, *word, "{name}");
        }
        if lists {
            let expected = match listed {
                Some(names) => (
                    true,
                    names.iter().map(|name| format!("{path}::{name}")).collect(),
                ),
                None => (false, BTreeSet::new()),
            };
            assert_eq!(listing_of(&space, &path).await, expected, "{path}");
        }
    }
}

const THERE: &str = "there";
const ABSENT: &str = "absent";
const UNKNOWN: &str = "cannot tell";

/// The modules of the tables below: a test case that adds `test_total`, a plain class, a
/// function that makes a class, and what hands them on.
const MODEL_FILES: &[(&str, &str)] = &[
    (
        "tests/cases.py",
        "import unittest\n\n\nclass OrderCases(unittest.TestCase):\n    def test_total(self):\n        pass\n\n\nclass Plain:\n    pass\n\n\ndef make_cases():\n    return OrderCases\n",
    ),
    (
        "tests/handed.py",
        "from cases import OrderCases\n\nCases = OrderCases\n",
    ),
    (
        "tests/holder.py",
        "class Holder:\n    from cases import OrderCases\n\n\nclass Quiet:\n    from cases import Plain\n",
    ),
    (
        "tests/ctors.py",
        "import unittest\n\n\nclass WithInit:\n    def __init__(self, a, b):\n        pass\n\n\nclass MaybeInit:\n    if FLAG:\n        def __init__(self, a, b):\n            pass\n\n\nclass Case(unittest.TestCase):\n    pass\n",
    ),
    (
        "tests/deco.py",
        "from functools import wraps\n\nimport pytest\n\n\ndef keep(f):\n    return f\n\n\ndef wrapped(f):\n    @wraps(f)\n    def inner(*args, **kwargs):\n        return f(*args, **kwargs)\n\n    return inner\n\n\ndef timeout(sec):\n    limit = float(sec)\n\n    def outer(f):\n        return f\n\n    return outer\n\n\ndef quiet(f):\n    switch_off(f)\n    return f\n\n\ndef off(f):\n    f.__test__ = False\n    return f\n\n\nclass Register:\n    pass\n\n\ndef needs(cond):\n    return pytest.mark.skipif(cond)\n\n\nslow = pytest.mark.slow\n",
    ),
];

/// A base is the binding its header finds, and an alias is followed (#480).
#[tokio::test]
async fn a_class_on_an_alias_or_a_name_bound_again_is_read_by_the_binding_its_header_finds() {
    let total: &[(&str, &str)] = &[("X::test_total", THERE), ("X::test_missing", ABSENT)];
    let unknown: &[(&str, &str)] = &[("X::test_total", UNKNOWN)];
    let absent: &[(&str, &str)] = &[("X::test_total", ABSENT)];
    collects(
        MODEL_FILES,
        &[
            (
                "test_alias",
                "import cases\n\nCases = cases.OrderCases\n\n\nclass X(Cases):\n    pass\n",
                total,
                Some(&["X::test_total"]),
            ),
            (
                "test_handed",
                "import handed\n\n\nclass X(handed.Cases):\n    pass\n",
                total,
                Some(&["X::test_total"]),
            ),
            (
                "test_two_steps",
                "import cases\n\nA = cases.OrderCases\nB = A\n\n\nclass Mid(B):\n    __test__ = False\n\n\nclass X(Mid):\n    __test__ = True\n\n\nclass Y(Mid):\n    pass\n",
                &[
                    ("X::test_total", THERE),
                    ("Mid::test_total", ABSENT),
                    ("Y::test_total", ABSENT),
                ],
                Some(&["X::test_total"]),
            ),
            (
                "test_again",
                "import cases\n\nCases = None\nCases = cases.OrderCases\n\n\nclass X(Cases):\n    pass\n\n\nCases = None\n",
                total,
                Some(&["X::test_total"]),
            ),
            (
                "test_fallback",
                "import cases\n\ntry:\n    Cases = cases.OrderCases\nexcept AttributeError:\n    Cases = None\n\n\nclass X(Cases):\n    pass\n",
                total,
                Some(&["X::test_total"]),
            ),
            (
                "test_either",
                "import cases\n\nif FLAG:\n    Cases = cases.OrderCases\nelse:\n    Cases = cases.Plain\n\n\nclass X(Cases):\n    pass\n",
                unknown,
                None,
            ),
            (
                "test_made",
                "import cases\n\n\nclass X(cases.make_cases()):\n    pass\n",
                unknown,
                None,
            ),
            (
                "test_made_outside",
                "from collections import namedtuple\n\n\nclass X(namedtuple('A', 'x')):\n    pass\n\n\nclass Checks(namedtuple('B', 'y')):\n    def test_a(self):\n        pass\n",
                &[("X::test_total", ABSENT), ("Checks::test_a", UNKNOWN)],
                None,
            ),
            // A name a call made, and an alias, where a level collects them: as before.
            (
                "test_client",
                "from cases import make_cases\n\nclient = make_cases()\n\n\ndef test_a():\n    pass\n",
                &[("client::test_total", ABSENT)],
                Some(&["test_a"]),
            ),
            (
                "test_collected_alias",
                "import cases\n\nX = cases.OrderCases\n",
                absent,
                Some(&[]),
            ),
            // Trusted, whatever else binds it; the import of a `Test` name from a library
            // stays a statement that may make a test, as before.
            (
                "test_unittest2",
                "try:\n    from unittest2 import TestCase\nexcept ImportError:\n    from unittest import TestCase\n\n\nclass X(TestCase):\n    def test_total(self):\n        pass\n",
                &[("X::test_total", THERE), ("X::test_missing", UNKNOWN)],
                None,
            ),
        ],
    )
    .await;
}

/// A file that imports an object of the project a call made is whole.
#[tokio::test]
async fn a_file_that_imports_what_a_call_made_stays_whole() {
    collects(
        &[
            (
                "tests/clients.py",
                "from makers import make_client\n\nclient = make_client()\n",
            ),
            ("tests/makers.py", "def make_client():\n    return 1\n"),
        ],
        &[(
            "test_client",
            "from clients import client\n\n\ndef test_a():\n    pass\n",
            &[("client::test_total", ABSENT), ("test_a", THERE)],
            Some(&["test_a"]),
        )],
    )
    .await;
}

/// The class a level holds when its code ends is the one collected (#474).
#[tokio::test]
async fn a_class_overwritten_is_not_collected_and_one_in_a_branch_cannot_be_told() {
    let class = "class TestOrders:\n    def test_total(self):\n        pass\n";
    let orders = "import unittest\n\n\nclass Orders(unittest.TestCase):\n    def test_total(self):\n        pass\n";
    let by_def = format!("{class}\n\ndef TestOrders():\n    pass\n");
    let by_none = format!("{class}\n\nTestOrders = None\n");
    let other_none = format!("{orders}\n\nOrders = None\n");
    let by_class =
        format!("{class}\n\nclass TestOrders:\n    def test_other(self):\n        pass\n");
    let by_del = format!("{orders}\n\ndel Orders\n");
    collects(
        MODEL_FILES,
        &[
            (
                "test_def",
                &by_def,
                &[("TestOrders::test_total", ABSENT)],
                Some(&[]),
            ),
            // The assignment of a `Test` name may itself make a test.
            (
                "test_none",
                &by_none,
                &[("TestOrders::test_total", UNKNOWN)],
                None,
            ),
            (
                "test_other_none",
                &other_none,
                &[("Orders::test_total", ABSENT)],
                Some(&[]),
            ),
            (
                "test_class",
                &by_class,
                &[
                    ("TestOrders::test_total", ABSENT),
                    ("TestOrders::test_other", THERE),
                ],
                Some(&["TestOrders::test_other"]),
            ),
            (
                "test_del",
                &by_del,
                &[("Orders::test_total", ABSENT)],
                Some(&[]),
            ),
            (
                "test_branches",
                "if FLAG:\n    class TestOrders:\n        def test_total(self):\n            pass\nelse:\n    class TestOrders:\n        def test_total(self):\n            pass\n",
                &[("TestOrders::test_total", UNKNOWN)],
                None,
            ),
            // One class in a block, alone under its name: entered, as before.
            (
                "test_block",
                "if FLAG:\n    class TestOrders:\n        def test_total(self):\n            pass\n",
                &[("TestOrders::test_total", THERE)],
                Some(&["TestOrders::test_total"]),
            ),
            // Branches of which none gives a test are nothing.
            (
                "test_quiet",
                "if FLAG:\n    class Helper:\n        pass\nelse:\n    class Helper:\n        pass\n\n\ndef test_a():\n    pass\n",
                &[("Helper::test_x", ABSENT)],
                Some(&["test_a"]),
            ),
        ],
    )
    .await;
}

/// `__test__ = True` makes any class one of the plain collector (#460).
#[tokio::test]
async fn a_class_switched_on_is_collected_whatever_its_name() {
    let on = "class Checks:\n    __test__ = True\n\n    def test_a(self):\n        pass\n\n    class TestIn:\n        def test_x(self):\n            pass\n";
    let file_sets = format!("{on}\n\nsetup()\n");
    collects(
        MODEL_FILES,
        &[
            (
                "test_on",
                on,
                &[
                    ("Checks::test_a", THERE),
                    ("Checks::TestIn::test_x", THERE),
                    ("Checks::test_missing", ABSENT),
                ],
                Some(&["Checks::test_a", "Checks::TestIn::test_x"]),
            ),
            (
                "test_flag",
                "class Checks:\n    __test__ = FLAG\n\n    def test_a(self):\n        pass\n",
                &[("Checks::test_a", UNKNOWN)],
                None,
            ),
            (
                "test_block",
                "class Checks:\n    if FLAG:\n        __test__ = True\n\n    def test_a(self):\n        pass\n",
                &[("Checks::test_a", UNKNOWN)],
                None,
            ),
            // Something of the file may set it.
            (
                "test_sets",
                &file_sets,
                &[("Checks::test_a", UNKNOWN)],
                None,
            ),
            // A constructor leaves it out, as it does a class named like a test.
            (
                "test_init",
                "class Checks:\n    __test__ = True\n\n    def __init__(self):\n        pass\n\n    def test_a(self):\n        pass\n",
                &[("Checks::test_a", ABSENT)],
                Some(&[]),
            ),
            (
                "test_init_value",
                "class Checks:\n    __test__ = True\n    __init__ = make\n\n    def test_a(self):\n        pass\n",
                &[("Checks::test_a", ABSENT)],
                Some(&[]),
            ),
            // From a base; and its import of a test case, in its body, read after it.
            (
                "test_base",
                "class Base:\n    __test__ = True\n\n\nclass Checks(Base):\n    from cases import OrderCases\n\n    def test_a(self):\n        pass\n",
                &[
                    ("Checks::test_a", THERE),
                    ("Checks::OrderCases::test_total", THERE),
                ],
                Some(&["Checks::test_a", "Checks::OrderCases::test_total"]),
            ),
            // A test its plain base gives is not named.
            (
                "test_gives",
                "class Base:\n    __test__ = True\n\n    def test_a(self):\n        pass\n\n\nclass Checks(Base):\n    pass\n",
                &[("Base::test_a", THERE), ("Checks::test_a", UNKNOWN)],
                None,
            ),
            // A call of the file alone makes no helper one that may be.
            (
                "test_helper",
                "class Helper:\n    pass\n\n\nx = setup()\n\n\ndef test_a():\n    pass\n",
                &[("Helper::test_a", ABSENT)],
                Some(&["test_a"]),
            ),
        ],
    )
    .await;
}

/// A class that may be switched on and whose base is not followed is not told through an
/// import of it either (#460).
#[tokio::test]
async fn an_import_of_a_class_switched_on_with_a_base_not_followed_cannot_be_told() {
    collects(
        &[(
            "tests/helpers.py",
            "class Checks(Missing):\n    __test__ = True\n\n    def test_a(self):\n        pass\n\n\nclass Quiet(Missing):\n    def test_a(self):\n        pass\n",
        )],
        &[
            (
                "test_on",
                "from helpers import Checks\n\n\ndef test_b():\n    pass\n",
                &[("Checks::test_a", UNKNOWN), ("test_b", THERE)],
                None,
            ),
            // Nothing could collect it: no test class, as before.
            (
                "test_quiet",
                "from helpers import Quiet\n\n\ndef test_b():\n    pass\n",
                &[("Quiet::test_a", ABSENT), ("test_b", THERE)],
                Some(&["test_b"]),
            ),
        ],
    )
    .await;
}

/// A class built on one named like a test finds the constructor its body binds, however it
/// binds it (#461).
#[tokio::test]
async fn the_constructor_of_a_base_named_like_a_test_counts_as_its_body_binds_it() {
    let on = |body: &str| {
        format!(
            "class TestBase:\n{body}\n\nclass TestX(TestBase):\n    def test_a(self):\n        pass\n"
        )
    };
    let in_block = on("    if FLAG:\n        def __init__(self, a):\n            pass\n");
    let assigned = on("    __init__ = make\n");
    collects(
        &[],
        &[
            (
                "test_in_block",
                &in_block,
                &[("TestX::test_a", UNKNOWN)],
                None,
            ),
            (
                "test_assigned",
                &assigned,
                &[("TestX::test_a", ABSENT)],
                Some(&[]),
            ),
        ],
    )
    .await;
}

/// A constructor counts as Python finds it (#461, #456).
#[tokio::test]
async fn a_constructor_leaves_a_class_out_by_the_collector_that_takes_it() {
    let own = |params: &str| {
        format!(
            "import unittest\n\n\nclass Orders(unittest.TestCase):\n    def __init__({params}):\n        pass\n\n    def test_a(self):\n        pass\n"
        )
    };
    let (takes, refuses, needs) = (own("self, name"), own("self"), own("self, name, *, x"));
    let on = |bases: &str| {
        format!(
            "import unittest\n\nimport ctors\nfrom framework import LibMixin\n\n\nclass TestX({bases}):\n    def test_a(self):\n        pass\n"
        )
    };
    let [
        plain,
        maybe,
        mixin_first,
        case_first,
        project_first,
        library,
    ] = [
        "ctors.WithInit",
        "ctors.MaybeInit",
        "ctors.WithInit, ctors.Case",
        "unittest.TestCase, ctors.WithInit",
        "ctors.Case, ctors.WithInit",
        "LibMixin, unittest.TestCase",
    ]
    .map(on);
    let test_x: &dyn Fn(&'static str) -> [(&'static str, &'static str); 1] =
        &|word| [("TestX::test_a", word)];
    let (there, absent, unknown) = (test_x(THERE), test_x(ABSENT), test_x(UNKNOWN));
    collects(
        MODEL_FILES,
        &[
            (
                "test_takes",
                &takes,
                &[("Orders::test_a", THERE)],
                Some(&["Orders::test_a"]),
            ),
            (
                "test_refuses",
                &refuses,
                &[("Orders::test_a", ABSENT)],
                Some(&[]),
            ),
            (
                "test_needs",
                &needs,
                &[("Orders::test_a", ABSENT)],
                Some(&[]),
            ),
            (
                "test_decorated",
                "import unittest\n\n\nclass Orders(unittest.TestCase):\n    @deco\n    def __init__(self, name):\n        pass\n\n    def test_a(self):\n        pass\n",
                &[("Orders::test_a", UNKNOWN)],
                None,
            ),
            // A plain class with one from its base is skipped.
            ("test_plain", &plain, &absent, Some(&[])),
            ("test_maybe", &maybe, &unknown, None),
            ("test_mixin_first", &mixin_first, &absent, Some(&[])),
            (
                "test_case_first",
                &case_first,
                &there,
                Some(&["TestX::test_a"]),
            ),
            // The order of the two is not read here.
            ("test_project_first", &project_first, &unknown, None),
            // A base outside the project binds nothing read: its header stays, as before.
            ("test_library", &library, &there, None),
        ],
    )
    .await;
}

/// The decorators of a test, wherever it is and whichever class takes it (#462).
#[tokio::test]
async fn a_decorator_is_read_alike_on_every_level() {
    let cases: &[(&str, &str, &str)] = &[
        // (the line, what is imported, what the test comes to)
        ("@property", "", ABSENT),
        ("@functools.cached_property", "import functools\n", ABSENT),
        ("@keep", "from deco import keep\n", THERE),
        ("@wrapped", "from deco import wrapped\n", THERE),
        ("@timeout(3)", "from deco import timeout\n", THERE),
        ("@slow", "from deco import slow\n", THERE),
        ("@quiet", "from deco import quiet\n", UNKNOWN),
        ("@off", "from deco import off\n", UNKNOWN),
        ("@Register()", "from deco import Register\n", UNKNOWN),
        ("@keep()", "from deco import keep\n", UNKNOWN),
        ("@given(1)", "from hypothesis import given\n", THERE),
        ("@patch('a.b')", "from unittest.mock import patch\n", THERE),
        ("@needs(FLAG)", "from deco import needs\n", THERE),
        // What one call made: by a library or a builtin, as before; by the project, or a
        // property, not told.
        (
            "@needs_net",
            "import unittest\n\nneeds_net = unittest.skipIf(FLAG, 'net')\n",
            THERE,
        ),
        (
            "@seeded",
            "from framework import seed\n\nseeded = seed(1)\n",
            THERE,
        ),
        ("@still", "still = staticmethod(len)\n", THERE),
        (
            "@slowly",
            "from deco import timeout\n\nslowly = timeout(3)\n",
            UNKNOWN,
        ),
        ("@held", "held = property(len)\n", UNKNOWN),
    ];
    let mut files: Vec<(String, String)> = Vec::new();
    let mut rows: Vec<(String, String, String, &str)> = Vec::new();
    for (nth, (line, import, word)) in cases.iter().enumerate() {
        let def = |indent: &str| {
            format!("{indent}{line}\n{indent}def test_d(self=None):\n{indent}    pass\n")
        };
        let module = format!("{import}\n\n{}", def(""));
        rows.push((format!("test_m{nth}"), module, "test_d".to_owned(), *word));
        for (kind, class, header) in [
            ("plain", "TestK", "class TestK:"),
            ("case", "TestK", "class TestK(unittest.TestCase):"),
            // A base outside the project leaves another name one that may be.
            ("maybe", "Maybe", "class Maybe(LibBase):"),
        ] {
            rows.push((
                format!("test_{kind}{nth}"),
                format!(
                    "import unittest\nfrom framework import LibBase\n{import}\n\n{header}\n{}",
                    def("    ")
                ),
                format!("{class}::test_d"),
                // Not found in a class whose header may make one: cannot tell.
                if kind == "maybe" && *word == ABSENT {
                    UNKNOWN
                } else {
                    *word
                },
            ));
        }
        // Taken from a test case of another file, where its decorator is read.
        files.push((
            format!("tests/base{nth}.py"),
            format!(
                "import unittest\n{import}\n\nclass Base(unittest.TestCase):\n{}",
                def("    ")
            ),
        ));
        rows.push((
            format!("test_t{nth}"),
            format!("import base{nth}\n\n\nclass TestT(base{nth}.Base):\n    pass\n"),
            "TestT::test_d".to_owned(),
            *word,
        ));
    }
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    for (at, text) in MODEL_FILES {
        write(r, at, text).await;
    }
    for (at, text) in &files {
        write(r, at, text).await;
    }
    for (file, src, ..) in &rows {
        write(r, &format!("tests/{file}.py"), src).await;
    }
    let lists = conformance::git_runs().await;
    if lists {
        conformance::isolated_git(r, &["init", "-q"]).await;
    }
    let space = PyTestSpace::new(r.to_path_buf());
    for (file, src, name, word) in &rows {
        let path = format!("tests/{file}.py");
        let asked = format!("{path}::{name}");
        assert_eq!(word_of(&space, &asked).await, *word, "{asked}:\n{src}");
        // Listed whole with it, whole without it, or a part; the header of a class on a
        // base outside the project makes a part of its own.
        if lists && !name.starts_with("Maybe") {
            let (whole, listed) = listing_of(&space, &path).await;
            assert_eq!(whole, *word != UNKNOWN, "{asked}:\n{src}");
            assert_eq!(listed.contains(&asked), *word == THERE, "{asked}:\n{src}");
        }
    }
    // The reason is the decorator.
    let quiet = cases
        .iter()
        .position(|(line, ..)| *line == "@quiet")
        .unwrap();
    let why = why_of(&space, &format!("tests/test_m{quiet}.py::test_d")).await;
    assert!(
        why.contains("has the test as written, but `@ quiet` at ")
            && why.contains("may change whether pytest collects it"),
        "{why}"
    );
    // No test name is left where the one `def` is no callable: unittest runs `runTest`.
    write(
        r,
        "tests/test_run.py",
        "import unittest\n\n\nclass TestRun(unittest.TestCase):\n    def runTest(self):\n        pass\n\n    @property\n    def test_x(self):\n        pass\n",
    )
    .await;
    assert_eq!(
        word_of(&space, "tests/test_run.py::TestRun::runTest").await,
        UNKNOWN
    );
}

/// A test that cannot be told makes its file a part, also where a fixture of its name comes
/// first: an ask and a listing answer alike (#462).
#[tokio::test]
async fn a_test_not_told_beside_a_fixture_of_its_name_makes_its_file_a_part() {
    let fixture = "    @pytest.fixture\n    def test_x():\n        pass\n";
    let quiet = "    @quiet\n    def test_x():\n        pass\n";
    let file = |first: &str, then: &str| {
        format!("import pytest\nfrom deco import quiet\n\nif FLAG:\n{first}else:\n{then}")
    };
    let (fixture_first, test_first) = (file(fixture, quiet), file(quiet, fixture));
    collects(
        MODEL_FILES,
        &[
            (
                "test_fixture_first",
                &fixture_first,
                &[("test_x", UNKNOWN)],
                None,
            ),
            ("test_test_first", &test_first, &[("test_x", UNKNOWN)], None),
        ],
    )
    .await;
}

/// An import in the body of a plain base is collected through the class (#476).
#[tokio::test]
async fn an_import_in_the_body_of_a_base_keeps_the_header_of_the_class() {
    let nested: &[(&str, &str)] = &[
        ("TestDerived::OrderCases::test_total", UNKNOWN),
        ("TestDerived::test_a", THERE),
    ];
    collects(
        MODEL_FILES,
        &[
            (
                "test_derived",
                "import holder\n\n\nclass TestDerived(holder.Holder):\n    def test_a(self):\n        pass\n",
                nested,
                None,
            ),
            // One that gives no test, and a unittest test case, which collects none.
            (
                "test_quiet",
                "import holder\n\n\nclass TestDerived(holder.Quiet):\n    def test_a(self):\n        pass\n",
                &[("TestDerived::Plain::test_total", ABSENT)],
                Some(&["TestDerived::test_a"]),
            ),
            (
                "test_case",
                "import unittest\n\nimport holder\n\n\nclass TestDerived(unittest.TestCase, holder.Holder):\n    def test_a(self):\n        pass\n",
                &[("TestDerived::OrderCases::test_total", ABSENT)],
                Some(&["TestDerived::test_a"]),
            ),
        ],
    )
    .await;
    // The reason is the header of the class.
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    for (at, text) in MODEL_FILES {
        write(r, at, text).await;
    }
    write(
        r,
        "tests/test_derived.py",
        "import holder\n\n\nclass TestDerived(holder.Holder):\n    pass\n",
    )
    .await;
    let why = why_of(
        &PyTestSpace::new(r.to_path_buf()),
        "tests/test_derived.py::TestDerived::OrderCases::test_total",
    )
    .await;
    assert!(
        why.contains("`class TestDerived ( holder . Holder )` at 4:1 may make one, as the body of a base it is built on imports a class"),
        "{why}"
    );
}

/// What version 1 gave is read as it gave it (`judge reinterpret`), and version 2 as
/// [`EXTRACTED`] fixes it.
#[tokio::test]
async fn version_1_is_kept_for_the_texts_version_2_changes() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "tests/test_shape.py", TWINS).await;
    write(r, "tests/test_db.py", CLASS_FIXTURE).await;
    write(r, "tests/db_fixtures.py", DB_FIXTURES).await;
    write(r, "tests/test_one.py", "def test_a():\n    pass\n").await;
    let space = PyTestSpace::new(r.to_path_buf());
    let shape = "tests/test_shape.py::TestShape::test_area";
    let joined = earlier_text(&space, shape).await;
    assert!(
        joined.contains(
            "def test_area ( self ) :\n\treturn 1\n\ndef test_area ( self ) :\n\treturn 2\n"
        ),
        "{joined}"
    );
    let reads = "tests/test_db.py::TestDb::test_reads";
    let without = earlier_text(&space, reads).await;
    assert!(
        without.contains("from db_fixtures import db") && !without.contains("def db"),
        "{without}"
    );
    // What `resolve_earlier` answers is the hash of those texts; a version not kept cannot
    // be told.
    assert_eq!(space.earlier(), NonEmptySet::new(EARLIER, []));
    let alone = "tests/test_one.py::test_a";
    let names = [shape, reads, alone];
    let bytes = BTreeSet::from([Comparison::Bytes]);
    let earlier = SpaceEarlier::resolve_earlier(
        &space,
        EARLIER,
        Side::After,
        &asks(&names),
        &Vouched::none(),
    )
    .await
    .unwrap()
    .answer;
    for name in names {
        let text = earlier_text(&space, name).await;
        assert_eq!(
            earlier[&n(name)],
            ArtifactReading::of_bytes(text.as_bytes(), &bytes, None),
            "{name}"
        );
    }
    let now = space.resolve(&asks(&names)).await.unwrap();
    assert_ne!(now[&n(shape)], earlier[&n(shape)]);
    assert_ne!(now[&n(reads)], earlier[&n(reads)]);
    assert_eq!(now[&n(alone)], earlier[&n(alone)]);
    let other = SpaceEarlier::resolve_earlier(
        &space,
        INTERPRETATION,
        Side::After,
        &asks(&[alone]),
        &Vouched::none(),
    )
    .await
    .unwrap()
    .answer;
    assert!(matches!(
        other[&n(alone)].state(&Comparison::Bytes),
        ArtifactState::Unknown(_)
    ));
}

/// The class of a library in the example of the issue (#459), imported; no file of the
/// project is its module.
const CONTRACT: &str = "from shared_cases import OrderContract\n";

/// A test a class of a library may define cannot be told where its name is asked, and is
/// not counted by a listing (#459).
#[tokio::test]
async fn a_test_a_class_of_a_library_may_define_is_not_told_and_leaves_its_file_whole() {
    let built = |head: &str, bases: &str| {
        format!("{CONTRACT}{head}\n\nclass SqliteOrders({bases}):\n    backend = \"sqlite\"\n")
    };
    let one = built("", "OrderContract");
    let generic = built(
        "from typing import Generic\n",
        "OrderContract, Generic[int]",
    );
    let generic_first = built(
        "from typing import Generic\n",
        "Generic[int], OrderContract",
    );
    let step = built("from mid import Mid\n", "Mid");
    let off = built("from mid import Off\n", "Off");
    let off_beside = built(
        "from typing import Generic\nfrom mid import OffAlone\n",
        "OrderContract, OffAlone, Generic[int]",
    );
    let fallback = format!(
        "try:\n    {CONTRACT}except ImportError:\n    OrderContract = None\n\n\nclass SqliteOrders(OrderContract):\n    pass\n"
    );
    let either = format!(
        "try:\n    {CONTRACT}except ImportError:\n    from mid import Plain as OrderContract\n\n\nclass SqliteOrders(OrderContract):\n    pass\n"
    );
    let class: &[(&str, &str)] = &[
        ("SqliteOrders::test_total", UNKNOWN),
        ("SqliteOrders::runTest", UNKNOWN),
        ("SqliteOrders::helper", ABSENT),
        ("SqliteOrders::TestIn::test_x", ABSENT),
    ];
    let both: &[(&str, &str)] = &[
        ("SqliteOrders::test_total", UNKNOWN),
        ("OrderContract::test_total", UNKNOWN),
    ];
    let absent: &[(&str, &str)] = &[("SqliteOrders::test_total", ABSENT)];
    let whole: Option<&[&str]> = Some(&[]);
    collects(
        &[(
            "tests/mid.py",
            "from shared_cases import OrderContract\n\n\nclass Mid(OrderContract):\n    pass\n\n\nclass Off(OrderContract):\n    __test__ = False\n\n\nclass OffAlone:\n    __test__ = False\n\n\nclass Plain:\n    pass\n",
        )],
        &[
            ("test_one", &one, class, whole),
            ("test_generic", &generic, class, whole),
            ("test_generic_first", &generic_first, class, whole),
            ("test_step", &step, class, whole),
            // A literal `False` on the way: as before.
            ("test_off", &off, absent, whole),
            ("test_off_beside", &off_beside, absent, whole),
            ("test_fallback", &fallback, both, whole),
            ("test_either", &either, both, whole),
            (
                "test_import",
                CONTRACT,
                &[
                    ("OrderContract::test_total", UNKNOWN),
                    ("OrderContract::helper", ABSENT),
                ],
                whole,
            ),
            (
                "test_fake",
                "from httpx import Client\n\n\nclass Fake(Client):\n    def send(self):\n        return 1\n\n\ndef test_a():\n    pass\n",
                &[("Fake::send", ABSENT), ("Fake::test_x", UNKNOWN)],
                Some(&["test_a"]),
            ),
            // What a call of a thing of a library made, and a builtin.
            (
                "test_point",
                "from collections import namedtuple\n\n\nclass Point(namedtuple(\"P\", \"x\")):\n    pass\n\n\nclass E(Exception):\n    pass\n",
                &[("Point::test_x", ABSENT), ("E::test_x", ABSENT)],
                whole,
            ),
            // A `Test` name on a library base is entered, as before.
            (
                "test_api",
                "from framework import LibMixin\n\n\nclass TestApi(LibMixin):\n    def test_own(self):\n        pass\n\n    class TestGet:\n        def test_get(self):\n            pass\n",
                &[
                    ("TestApi::test_own", THERE),
                    ("TestApi::TestGet::test_get", THERE),
                ],
                None,
            ),
        ],
    )
    .await;
}

/// Beside another thing that may make the test, the reason is of that one, as before.
#[tokio::test]
async fn a_class_of_a_library_says_why_only_where_nothing_else_may_make_the_test() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "tests/support.py", ORDER_CASES).await;
    write(r, "tests/test_one.py", CONTRACT).await;
    write(
        r,
        "tests/test_either.py",
        "try:\n    from shared_cases import OrderCases\nexcept ImportError:\n    from support import OrderCases\n",
    )
    .await;
    let space = PyTestSpace::new(r.to_path_buf());
    let library = "is not read and may define the test";
    let why = why_of(&space, "tests/test_one.py::OrderContract::test_total").await;
    assert!(why.contains(library), "{why}");
    let why = why_of(&space, "tests/test_either.py::OrderCases::test_total").await;
    assert!(
        why.contains("`from support import OrderCases`") && !why.contains(library),
        "{why}"
    );
}

/// A class switched off, by itself or by its bases, and an import of one, are absent only
/// where no file loaded beside their own may set `__test__` (#453).
#[tokio::test]
async fn a_class_switched_off_is_told_by_the_files_loaded_beside_its_own() {
    let sets = "def pytest_configure(config):\n    setattr(TestOrders, \"__test__\", True)\n";
    let base = [
        (
            "tests/base.py",
            "class BaseTests:\n    __test__ = False\n\n    def test_total(self):\n        pass\n",
        ),
        // Switched off, and something may set it: for a class of another name, as before.
        (
            "tests/conf.py",
            "class BaseTests:\n    __test__ = False\n\n\nconfigure()\n",
        ),
    ];
    // (the files beside, whether one of them may set the switch)
    let around: [(&[(&str, &str)], bool); 9] = [
        (&[], false),
        (
            &[("tests/conftest.py", "TestClient.__test__ = False\n")],
            false,
        ),
        (
            &[(
                "tests/conftest.py",
                "def pytest_collection_modifyitems(items):\n    pass\n",
            )],
            false,
        ),
        // Of no test side, and imported by none of them.
        (&[("support.py", sets)], false),
        (&[("tests/conftest.py", sets)], true),
        (&[("conftest.py", sets)], true),
        (
            &[
                ("conftest.py", "pytest_plugins = [\"plugins.switch\"]\n"),
                ("plugins/switch.py", sets),
            ],
            true,
        ),
        (&[("conftest.py", "pytest_plugins = PLUGINS\n")], true),
        // Not read as Python.
        (&[("tests/conftest.py", "def f(\n")], true),
    ];
    for (beside, may) in around {
        let files: Vec<(&str, &str)> = base.iter().chain(beside).copied().collect();
        let word = if may { UNKNOWN } else { ABSENT };
        let listed: Option<&[&str]> = if may { None } else { Some(&[]) };
        let (named, other) = (
            [("TestOrders::test_total", word)],
            [("Orders::test_total", word)],
        );
        collects(
            &files,
            &[
                (
                    "test_named",
                    "from base import BaseTests\n\n\nclass TestOrders(BaseTests):\n    pass\n",
                    &named,
                    listed,
                ),
                (
                    "test_other",
                    "import base\n\n\nclass Orders(base.BaseTests):\n    pass\n",
                    &other,
                    listed,
                ),
                (
                    "test_beside",
                    "import conf\n\n\nclass Orders(conf.BaseTests):\n    pass\n",
                    &other,
                    listed,
                ),
                (
                    "test_generic",
                    "from typing import Generic\n\nimport base\n\n\nclass Orders(base.BaseTests, Generic[int]):\n    pass\n",
                    &other,
                    listed,
                ),
                (
                    "test_own",
                    "class TestOrders:\n    __test__ = False\n\n    def test_total(self):\n        pass\n",
                    &named,
                    listed,
                ),
                (
                    "test_import",
                    "from base import BaseTests as TestOrders\n",
                    &named,
                    listed,
                ),
                (
                    "test_import_other",
                    "from base import BaseTests as Orders\n",
                    &other,
                    listed,
                ),
                (
                    "test_import_beside",
                    "from conf import BaseTests as Orders\n",
                    &other,
                    listed,
                ),
                // The module level switched off is as it was.
                (
                    "test_module",
                    "import base\n\n__test__ = False\n\n\nclass TestOrders(base.BaseTests):\n    pass\n",
                    &[("TestOrders::test_total", ABSENT)],
                    Some(&[]),
                ),
            ],
        )
        .await;
    }
}

/// A helper the test file imports may set the switch; the test file itself is read as
/// before (#453).
#[tokio::test]
async fn a_helper_of_the_test_side_may_set_a_switch_and_the_test_file_itself_is_as_it_was() {
    let off = "class TestX:\n    __test__ = False\n\n    def test_total(self):\n        pass\n";
    let by_helper = format!("import helper_on\n\n\n{off}");
    // In the body of a function, where no statement of the file may make a test.
    let by_itself = format!("{off}\n\ndef switch_on():\n    TestX.__test__ = True\n");
    collects(
        &[(
            "tests/helper_on.py",
            "def enable(cls):\n    cls.__test__ = True\n",
        )],
        &[
            (
                "test_helper",
                &by_helper,
                &[("TestX::test_total", UNKNOWN)],
                None,
            ),
            (
                "test_itself",
                &by_itself,
                &[("TestX::test_total", ABSENT)],
                Some(&[]),
            ),
        ],
    )
    .await;
}

/// The answers code not read changes are the same under either version of the
/// interpretation, and a reason names the file that may set the switch.
#[tokio::test]
async fn both_versions_answer_alike_where_code_not_read_may_change_the_answer() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(
        r,
        "switched/conftest.py",
        "setattr(TestOrders, \"__test__\", True)\n",
    )
    .await;
    let off = "class TestOrders:\n    __test__ = False\n";
    write(r, "switched/test_off.py", off).await;
    write(r, "quiet/test_off.py", off).await;
    write(
        r,
        "quiet/test_one.py",
        &format!(
            "{CONTRACT}\n\nclass SqliteOrders(OrderContract):\n    pass\n\n\ndef test_there():\n    pass\n"
        ),
    )
    .await;
    let space = PyTestSpace::new(r.to_path_buf());
    let words = [
        ("switched/test_off.py::TestOrders::test_a", UNKNOWN),
        ("quiet/test_off.py::TestOrders::test_a", ABSENT),
        ("quiet/test_one.py::SqliteOrders::test_total", UNKNOWN),
        ("quiet/test_one.py::OrderContract::test_total", UNKNOWN),
        ("quiet/test_one.py::SqliteOrders::helper", ABSENT),
        ("quiet/test_one.py::test_there", THERE),
    ];
    let names = words.map(|(name, _)| name);
    let earlier = SpaceEarlier::resolve_earlier(
        &space,
        EARLIER,
        Side::After,
        &asks(&names),
        &Vouched::none(),
    )
    .await
    .unwrap()
    .answer;
    for (name, word) in words {
        assert_eq!(word_of(&space, name).await, word, "{name}");
        let before = match earlier[&n(name)].state(&Comparison::Bytes) {
            ArtifactState::Present(_) => THERE,
            ArtifactState::Absent => ABSENT,
            ArtifactState::Unknown(_) => UNKNOWN,
        };
        assert_eq!(before, word, "{name} under the version before");
    }
    let there = "quiet/test_one.py::test_there";
    let now = space.resolve(&asks(&[there])).await.unwrap();
    assert_eq!(now[&n(there)], earlier[&n(there)]);
    let why = why_of(&space, "switched/test_off.py::TestOrders::test_a").await;
    assert!(
        why.contains("of switched/conftest.py, which is loaded beside its file"),
        "{why}"
    );
}

/// With no `__init__.py`, a `conftest.py` above the test file imports the module beside it
/// by its bare name (#453).
#[tokio::test]
async fn a_module_beside_a_conftest_above_the_test_file_may_set_a_switch() {
    let sets = "def enable(cls):\n    cls.__test__ = True\n";
    for (support, word) in [(sets, UNKNOWN), ("x = 1\n", ABSENT)] {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        write(
            r,
            "tests/unit/test_orders.py",
            "class TestOrders:\n    __test__ = False\n",
        )
        .await;
        write(r, "tests/conftest.py", "import support\n").await;
        write(r, "tests/support.py", support).await;
        let space = PyTestSpace::new(r.to_path_buf());
        let name = "tests/unit/test_orders.py::TestOrders::test_total";
        assert_eq!(word_of(&space, name).await, word, "{support}");
    }
}

/// A file of tests with many imports of libraries keeps a class switched off absent, and
/// is listed whole: the files loaded beside it have a count of paths of their own, and no
/// name a library gives is looked for as a module (#453).
#[tokio::test]
async fn many_imports_of_libraries_leave_a_class_switched_off_absent() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    let imports = |range: std::ops::Range<usize>, line: fn(usize) -> String| -> String {
        range.map(line).collect()
    };
    // Four paths each for the stages before, near their bound of 128.
    let taken = imports(0..30, |i| format!("from lib{i} import a{i}, b{i}, c{i}\n"));
    let off = "\n\nclass TestClient:\n    __test__ = False\n";
    write(r, "tests/unit/test_x.py", &format!("{taken}{off}")).await;
    let lists = conformance::git_runs().await;
    if lists {
        conformance::isolated_git(r, &["init", "-q"]).await;
    }
    // Modules the stages before ask for none of, each at more than one path: past the
    // count of the files beside.
    let many = imports(0..MAX_BESIDE_FETCHES, |i| format!("import far{i}\n"));
    let rows = [
        ("x = 1\n", ABSENT),
        ("setattr(TestClient, \"__test__\", True)\n", UNKNOWN),
        (many.as_str(), UNKNOWN),
    ];
    let space = PyTestSpace::new(r.to_path_buf());
    let name = "tests/unit/test_x.py::TestClient::test_a";
    for (conftest, word) in rows {
        write(r, "tests/conftest.py", conftest).await;
        assert_eq!(word_of(&space, name).await, word, "{conftest}");
        if lists {
            assert_eq!(
                listing_of(&space, "tests/unit/test_x.py").await,
                (word == ABSENT, BTreeSet::new()),
                "{conftest}"
            );
        }
    }
    let why = why_of(&space, name).await;
    assert!(why.contains("more than 128 other files"), "{why}");
}

/// A class or an import switched off that is bound beside another binding, or by a name
/// that counts already, is said by the file that may set it, as one bound alone is.
#[tokio::test]
async fn the_reason_names_the_file_that_may_set_a_switch_however_the_class_is_bound() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(
        r,
        "tests/base.py",
        "class BaseTests:\n    __test__ = False\n\n    def test_total(self):\n        pass\n",
    )
    .await;
    write(
        r,
        "tests/conftest.py",
        "setattr(BaseTests, \"__test__\", True)\n",
    )
    .await;
    // (the file, its text, the class asked, what the reason says first)
    let rows = [
        (
            "test_try",
            "try:\n    from base import BaseTests\nexcept ImportError:\n    BaseTests = None\n",
            "BaseTests",
            "from base import BaseTests",
        ),
        (
            "test_branch",
            "from base import BaseTests\n\nif FLAG:\n    class Orders(BaseTests):\n        pass\nelse:\n    Orders = None\n",
            "Orders",
            "class Orders",
        ),
        (
            "test_named",
            "from base import BaseTests as TestOrders\n",
            "TestOrders",
            "from base import BaseTests as TestOrders",
        ),
        (
            "test_named_try",
            "try:\n    from base import BaseTests as TestOrders\nexcept ImportError:\n    from other import BaseTests as TestOrders\n",
            "TestOrders",
            "from base import BaseTests as TestOrders",
        ),
    ];
    for (file, text, ..) in rows {
        write(r, &format!("tests/{file}.py"), text).await;
    }
    let space = PyTestSpace::new(r.to_path_buf());
    for (file, _, class, said) in rows {
        let why = why_of(&space, &format!("tests/{file}.py::{class}::test_total")).await;
        assert!(
            why.contains(said)
                && why.contains("setattr")
                && why.contains("of tests/conftest.py, which is loaded beside its file"),
            "{file}: {why}"
        );
    }
}
