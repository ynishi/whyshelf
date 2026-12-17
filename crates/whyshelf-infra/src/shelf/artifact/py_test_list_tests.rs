//! Tests of the listing of the tests of the `.py` files a selection takes, over Git:
//! through the one listing of the spaces of tests, with this adapter's words.

use std::path::Path;

use whyshelf_core::domain::shelf::artifact::{ArtifactState, PartRead};

use super::super::conformance;
use super::super::file::ScanLimits;
use super::*;

fn n(text: &str) -> ArtifactName {
    ArtifactName::new(text).unwrap()
}

fn names(texts: &[&str]) -> BTreeSet<ArtifactName> {
    texts.iter().map(|t| n(t)).collect()
}

/// A part read with the names `texts` found in it: of the kind of names it does not
/// see, the one kind of a part of `py-test`.
fn found_in(texts: &[&str]) -> PartRead {
    PartRead::Found {
        names: names(texts),
        unseen: NonEmptySet::new(Unseen::Names, []),
    }
}

fn select(include: &[&str]) -> Selection {
    Selection::new(include.iter().map(|s| (*s).to_owned()).collect(), vec![]).unwrap()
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

/// `files` under a new root, in a repository of Git (untracked, so listed as files not
/// ignored); none when Git cannot be run here.
async fn in_git(files: &[(&str, &str)]) -> Option<tempfile::TempDir> {
    if !conformance::git_runs().await {
        return None;
    }
    let dir = tempfile::tempdir().unwrap();
    for (at, text) in files {
        write(dir.path(), at, text).await;
    }
    conformance::isolated_git(dir.path(), &["init", "-q"]).await;
    Some(dir)
}

async fn listing_of(space: &PyTestSpace, include: &[&str]) -> NameListing {
    space
        .list(Side::After, &select(include), &Vouched::none())
        .await
        .unwrap()
        .answer
}

/// The one part of the listing of `file` alone: the file whole in the space `file`, with
/// what was read of it and why, beside no name listed whole.
fn one_part(listing: &NameListing, file: &str) -> (PartRead, String) {
    let NameListing::Parted { found, parts } = listing else {
        panic!("{file}: a part: {listing:?}");
    };
    assert!(found.is_empty(), "{file}: listed whole: {found:?}");
    assert_eq!(parts.len(), 1, "{file}: {parts:?}");
    let part = parts.first();
    assert_eq!(
        part.key(),
        &file::name_of(&file.parse::<RelPath>().unwrap()).unwrap(),
        "{file}: the part is the file whole, in the space file"
    );
    (part.read().clone(), part.why().as_str().to_owned())
}

/// Tests at the top, in classes two deep, twins, a fixture, a class that is no test
/// class, and a parametrized test.
const LISTED: &str = r#"import pytest


def test_top():
    pass


def helper():
    pass


@pytest.fixture
def test_fixture():
    return 1


@pytest.mark.parametrize("x", [1, 2, 3])
def test_param(x):
    pass


class TestGroup:
    def test_method(self):
        pass

    class TestNested:
        async def test_deep(self):
            pass


class Helper:
    def test_not_collected(self):
        pass


if flag:
    def test_twin():
        pass
else:
    def test_twin():
        pass
"#;

#[tokio::test]
async fn a_listing_names_every_test_of_the_py_files_taken_as_the_source_writes_it() {
    let Some(dir) = in_git(&[
        ("tests/test_a.py", LISTED),
        ("tests/notes.txt", "def test_not_python(): pass\n"),
        ("other/test_x.py", "def test_not_taken(): pass\n"),
    ])
    .await
    else {
        return;
    };
    let space = PyTestSpace::new(dir.path().to_path_buf());
    let listed = [
        "tests/test_a.py::test_top",
        "tests/test_a.py::test_param",
        "tests/test_a.py::TestGroup::test_method",
        "tests/test_a.py::TestGroup::TestNested::test_deep",
        "tests/test_a.py::test_twin",
    ];
    let listing = listing_of(&space, &["tests/**"]).await;
    assert_eq!(listing, NameListing::All(names(&listed)));
    // Each is a name of the grammar, which `resolve` answers as there.
    let found = space.resolve(&asks(&listed)).await.unwrap();
    for name in listed {
        assert!(TestName::parse(name).is_ok(), "{name}");
        assert!(
            matches!(
                found[&n(name)].state(&Comparison::Bytes),
                ArtifactState::Present(_)
            ),
            "{name}: {:?}",
            found[&n(name)]
        );
    }
    // The same content, the same names; a file with no test adds none.
    write(
        dir.path(),
        "tests/empty.py",
        "def not_a_test():\n    pass\n",
    )
    .await;
    assert_eq!(
        listing_of(&space, &["tests/**"]).await,
        NameListing::All(names(&listed))
    );
}

fn asks(names: &[&str]) -> SpaceAsks {
    names
        .iter()
        .map(|t| (n(t), BTreeSet::from([Comparison::Bytes])))
        .collect()
}

#[tokio::test]
async fn a_listing_is_not_all_where_something_may_make_a_test() {
    let Some(dir) = in_git(&[
        ("star.py", "from helpers import *\n\ndef test_a():\n    pass\n"),
        ("call.py", "def test_a():\n    pass\n\nregister(test_a)\nregister(test_b)\n"),
        ("store.py", "def test_a():\n    pass\n\nglobals()[\"test_b\"] = test_a\n"),
        ("bound.py", "from helpers import test_shared\n\ndef test_a():\n    pass\n"),
        (
            "base.py",
            "class TestA(Base):\n    def test_a(self):\n        pass\n",
        ),
        (
            "maybe.py",
            "class Cart(Base):\n    def test_a(self):\n        pass\n",
        ),
        (
            "meta.py",
            "class TestA(metaclass=Meta):\n    def test_a(self):\n        pass\n",
        ),
        (
            "deco.py",
            "@decorate\nclass TestA:\n    def test_a(self):\n        pass\n",
        ),
        (
            "harmless.py",
            "import sys\nsys.path.insert(0, '.')\npytest.importorskip('x')\n\ndef test_a():\n    pass\n",
        ),
    ])
    .await
    else {
        return;
    };
    let space = PyTestSpace::new(dir.path().to_path_buf());
    for (file, found, why) in [
        (
            "star.py",
            vec!["star.py::test_a"],
            "`from helpers import *` at 1:1 may make a test, and the file is read, not run",
        ),
        (
            "call.py",
            vec!["call.py::test_a"],
            "`register ( test_a )` at 4:1 may make a test (and 1 more), and the file is read, not run",
        ),
        (
            "store.py",
            vec!["store.py::test_a"],
            "`globals ( ) [ \"test_b\" ] = test_a` at 4:1 may make a test, and the file is read, not run",
        ),
        (
            "bound.py",
            vec!["bound.py::test_a"],
            "`from helpers import test_shared` at 1:1 may make a test, and the file is read, not run",
        ),
        // A base of the project not read to its end leaves untold whether pytest
        // collects the class: it is not entered, and lists none of its names (#290).
        (
            "base.py",
            vec![],
            "`class TestA ( Base )` at 1:1 may make a test, as a base is bound to nothing on the module level, and the file is read, not run",
        ),
        (
            "maybe.py",
            vec![],
            "`class Cart ( Base )` at 1:1 may make a test, as a base is bound to nothing on the module level, and the file is read, not run",
        ),
        (
            "meta.py",
            vec!["meta.py::TestA::test_a"],
            "`class TestA ( metaclass = Meta )` at 1:1 may make a test, and the file is read, not run",
        ),
        (
            "deco.py",
            vec!["deco.py::TestA::test_a"],
            "`@ decorate` at 1:1 may make a test, and the file is read, not run",
        ),
    ] {
        let listing = listing_of(&space, &[file]).await;
        let (read, said) = one_part(&listing, file);
        assert_eq!(said, why, "{file}");
        // Whatever the maker, the part is of the kind of names it does not see.
        assert_eq!(read, found_in(&found), "{file}");
    }
    // A harmless call is no maker: the file is listed whole.
    assert_eq!(
        listing_of(&space, &["harmless.py"]).await,
        NameListing::All(names(&["harmless.py::test_a"]))
    );
    // Beside whole files, a part carries its own why.
    let both = listing_of(&space, &["harmless.py", "star.py"]).await;
    let NameListing::Parted { found, parts } = &both else {
        panic!("{both:?}");
    };
    assert_eq!(found, &names(&["harmless.py::test_a"]));
    assert_eq!(parts.len(), 1);
}

#[tokio::test]
async fn a_file_that_cannot_be_read_keeps_a_listing_from_being_all() {
    let deep = format!("x = {}\n", "(".repeat(MAX_DEPTH + 1));
    let Some(dir) = in_git(&[
        ("good.py", "def test_a():\n    pass\n"),
        ("lex.py", "def test_a():\n    x = (\n"),
        ("deep.py", &deep),
    ])
    .await
    else {
        return;
    };
    tokio::fs::write(dir.path().join("bytes.py"), [0x64u8, 0xff, 0x0a])
        .await
        .unwrap();
    // Files that git does not list as untracked are listed after an `add`.
    conformance::isolated_git(dir.path(), &["add", "-A"]).await;
    let space = PyTestSpace::new(dir.path().to_path_buf());
    for (file, why) in [
        (
            "lex.py",
            "lex.py does not lex as Python at 3:1: `(` is not closed",
        ),
        (
            "deep.py",
            "deep.py nests deeper than 128, and is not read further",
        ),
        (
            "bytes.py",
            "bytes.py is not UTF-8, so it is no Python source read here",
        ),
    ] {
        let listing = listing_of(&space, &[file]).await;
        let (read, said) = one_part(&listing, file);
        assert_eq!(read, PartRead::Unread, "{file}");
        assert_eq!(said, why, "{file}");
    }
    // The file that is read is listed beside the parts that are not.
    let listing = listing_of(&space, &["*.py"]).await;
    let NameListing::Parted { found, parts } = &listing else {
        panic!("{listing:?}");
    };
    assert_eq!(found, &names(&["good.py::test_a"]));
    assert_eq!(parts.len(), 3);
}

#[tokio::test]
async fn a_file_past_the_bound_of_a_file_is_a_part_and_one_past_the_bytes_left_stops_the_listing() {
    let Some(dir) = in_git(&[
        ("a.py", "def test_a():\n    pass\n"),
        (
            "big.py",
            &format!("def test_b():\n    pass\n# {}\n", "x".repeat(200)),
        ),
        ("c.py", "def test_c():\n    pass\n"),
    ])
    .await
    else {
        return;
    };
    // Past the bound of a file: the files taken leave it out, and a listing that left a
    // file out is some of the names.
    let small = PyTestSpace::new(dir.path().to_path_buf()).with_max_file(100);
    let listing = listing_of(&small, &["big.py"]).await;
    let NameListing::Some { found, why } = &listing else {
        panic!("{listing:?}");
    };
    assert!(found.is_empty());
    assert!(
        why.as_str()
            .starts_with("1 file(s) the selection takes that a reading cannot tell"),
        "{why}"
    );
    let listing = listing_of(&small, &["*.py"]).await;
    let NameListing::Some { found, .. } = &listing else {
        panic!("{listing:?}");
    };
    assert_eq!(found, &names(&["a.py::test_a", "c.py::test_c"]));
    // Past the bytes the listing may read in all: it stops, and says some.
    let limited = PyTestSpace::new(dir.path().to_path_buf()).with_limits(ScanLimits {
        total_bytes: 60,
        ..ScanLimits::default()
    });
    let listing = listing_of(&limited, &["*.py"]).await;
    let NameListing::Some { found, why } = &listing else {
        panic!("{listing:?}");
    };
    assert!(found.contains(&n("a.py::test_a")), "{found:?}");
    assert!(!found.contains(&n("c.py::test_c")), "{found:?}");
    assert!(
        why.as_str()
            .starts_with("the listing stops after reading 1 file(s) of 23 bytes in all"),
        "{why}"
    );
    // Past the files it may read.
    let few = PyTestSpace::new(dir.path().to_path_buf()).with_limits(ScanLimits {
        files: 1,
        ..ScanLimits::default()
    });
    let listing = listing_of(&few, &["*.py"]).await;
    assert!(matches!(listing, NameListing::Some { .. }), "{listing:?}");
}

#[test]
fn a_file_that_could_not_be_read_is_told_in_the_words_of_this_adapter() {
    let path: RelPath = "t/a.py".parse().unwrap();
    for (fault, why) in [
        (
            ReadFault::TooLarge { max: 100 },
            "t/a.py is larger than 100 bytes, and is not read",
        ),
        (
            ReadFault::Gone,
            "t/a.py cannot be read: no file is there now",
        ),
        (
            ReadFault::Outside,
            "a symbolic link on the path of t/a.py leads outside the root of the project, or is broken: nothing is read through it",
        ),
        (
            ReadFault::Unreadable("denied".to_owned()),
            "t/a.py cannot be read: denied",
        ),
        (
            ReadFault::NotUtf8,
            "t/a.py is not UTF-8, so it is no Python source read here",
        ),
        (
            ReadFault::Stopped("gone".to_owned()),
            "the reading of t/a.py stopped: gone",
        ),
    ] {
        assert_eq!(
            PyTexts { bases: BASES }.unread_why(&path, &fault).as_str(),
            why
        );
    }
}

#[tokio::test]
async fn a_listing_past_its_bound_of_names_is_some() {
    let Some(dir) = in_git(&[(
        "t.py",
        "def test_a():\n    pass\n\ndef test_b():\n    pass\n\ndef test_c():\n    pass\n",
    )])
    .await
    else {
        return;
    };
    let one = PyTestSpace::new(dir.path().to_path_buf()).with_limits(ScanLimits {
        names: 2,
        ..ScanLimits::default()
    });
    let listing = listing_of(&one, &["t.py"]).await;
    let NameListing::Some { found, why } = &listing else {
        panic!("{listing:?}");
    };
    assert_eq!(found.len(), 2);
    assert!(why.as_str().contains("more than 2 names"), "{why}");
}

#[tokio::test]
async fn a_listing_that_cannot_be_made_is_no_error_and_a_side_not_read_is_one() {
    let dir = tempfile::tempdir().unwrap();
    let space = PyTestSpace::new(dir.path().to_path_buf());
    let bad = select(&["/a.py"]);
    assert!(matches!(
        space
            .list(Side::After, &bad, &Vouched::none())
            .await
            .unwrap()
            .answer,
        NameListing::CannotList(_)
    ));
    assert!(space.select(&bad).is_err());
    assert!(space.select(&select(&["*.py"])).is_ok());
    assert!(
        space
            .list(Side::Before, &select(&["*.py"]), &Vouched::none())
            .await
            .is_err()
    );
}

#[tokio::test]
async fn a_test_listed_lives_where_the_file_it_is_listed_of_is_placed() {
    let Some(dir) = in_git(&[("t.py", "def test_a():\n    pass\n")]).await else {
        return;
    };
    let space = PyTestSpace::new(dir.path().to_path_buf());
    let NameListing::All(listed) = listing_of(&space, &["t.py"]).await else {
        panic!("a whole listing");
    };
    let placed = space.places(Side::After, &listed).await.unwrap();
    assert_eq!(placed.len(), 1);
    assert!(placed.values().all(|p| matches!(p, Placement::Only(_))));
}

/// A base of the project that reaches a test case and adds nothing.
const APP: &str = "import unittest\n\n\nclass AppCase(unittest.TestCase):\n    pass\n";

/// A class built on [`APP`], imported from `support`.
const RUN_APP: &str = "from support import AppCase\n\n\nclass RunAppTest(AppCase):\n    def test_runs(self):\n        pass\n";

#[tokio::test]
async fn a_listing_stops_before_a_file_whose_bases_pass_the_bytes_left() {
    let a = "def test_a():\n    pass\n";
    let support = format!("{APP}# {}\n", "x".repeat(400));
    let Some(dir) = in_git(&[
        ("a.py", a),
        ("b.py", RUN_APP),
        ("support.py", support.as_str()),
    ])
    .await
    else {
        return;
    };
    let read = u64::try_from(a.len() + RUN_APP.len()).unwrap();
    // The two files fit, and the module the bases of the second are read from does
    // not.
    let space = PyTestSpace::new(dir.path().to_path_buf()).with_limits(ScanLimits {
        total_bytes: read + 10,
        ..ScanLimits::default()
    });
    let listing = listing_of(&space, &["*.py"]).await;
    let NameListing::Some { found, why } = &listing else {
        panic!("{listing:?}");
    };
    assert_eq!(found, &names(&["a.py::test_a"]));
    assert!(
        why.as_str().starts_with(&format!(
            "the listing stops after reading 1 file(s) of {read} bytes in all"
        )),
        "{why}"
    );
}

#[tokio::test]
async fn a_part_becomes_whole_when_its_only_maker_was_a_base_that_reaches_test_case() {
    let Some(dir) = in_git(&[
        ("tests/support.py", APP),
        ("tests/mixins.py", "class Mixin:\n    pass\n"),
        ("tests/test_app.py", RUN_APP),
        (
            "tests/test_d.py",
            "import unittest\n\nfrom mixins import Mixin\n\n\nclass DTest(unittest.TestCase, Mixin):\n    def test_a(self):\n        pass\n",
        ),
        (
            "tests/test_unread.py",
            "import unittest\n\nfrom bad import Mixin\n\n\nclass DTest(unittest.TestCase, Mixin):\n    def test_a(self):\n        pass\n",
        ),
    ])
    .await
    else {
        return;
    };
    tokio::fs::write(dir.path().join("tests/bad.py"), [0x64u8, 0xff, 0x0a])
        .await
        .unwrap();
    let space = PyTestSpace::new(dir.path().to_path_buf());
    // The one maker of each was a base: the bases add nothing, and the file is whole.
    assert_eq!(
        listing_of(&space, &["tests/test_app.py"]).await,
        NameListing::All(names(&["tests/test_app.py::RunAppTest::test_runs"]))
    );
    assert_eq!(
        listing_of(&space, &["tests/test_d.py"]).await,
        NameListing::All(names(&["tests/test_d.py::DTest::test_a"]))
    );
    // A file whole without its bases stays whole.
    assert_eq!(
        listing_of(&space, &["tests/support.py"]).await,
        NameListing::All(BTreeSet::new())
    );
    // A base that cannot be read leaves the file a part, with why; the class it is a
    // base of is not entered, so the part lists none of its names (#290).
    let listing = listing_of(&space, &["tests/test_unread.py"]).await;
    let (read, why) = one_part(&listing, "tests/test_unread.py");
    assert_eq!(read, found_in(&[]));
    assert!(
        why.contains("tests/bad.py is not UTF-8, so it is no Python source read here"),
        "{why}"
    );
}

#[test]
fn a_walk_that_does_not_settle_is_a_part_with_py_tests_why() {
    let path: RelPath = "tests/test_app.py".parse().unwrap();
    let Step::Reads { pending, .. } = (PyTexts { bases: BASES }).tests_of(&path, RUN_APP) else {
        panic!("the walk asks for the files of its bases");
    };
    let Ok(FileTests::MayHoldMore { found, why }) = pending.unsettled() else {
        panic!("a walk given up is a part");
    };
    assert_eq!(
        why.said.as_str(),
        // The import of the base, read as a class (#449), did not settle either.
        "`class RunAppTest ( AppCase )` at 4:1 may make a test, as the reading of the bases did not settle (and 1 more), and the file is read, not run"
    );
    assert_eq!(why.unseen, NonEmptySet::new(Unseen::Names, []));
    // The class whose walk was given up is not entered: its names are not listed (#290).
    assert!(
        found.is_empty(),
        "no name of the class is listed in the part"
    );
}
