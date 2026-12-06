//! Tests of the lineage of the bases of the classes of a test file: the verdicts, what
//! may add a test, and the asking, driven here by hand over files held in memory.

use std::collections::HashSet;

use super::super::index::Found;
use super::super::name::{Ident, Wanted};
use super::*;

fn p(text: &str) -> RelPath {
    text.parse().unwrap()
}

/// The index of `src`, as a walk holds it.
fn indexed(src: &str) -> Arc<Index> {
    Arc::new(Index::of(&lex(src).unwrap()))
}

/// What the path `path` comes to among `files`: its bytes, or no file.
fn fetched(files: &[(&str, &str)], path: &RelPath) -> Fetched {
    match files.iter().find(|(at, _)| *at == path.as_str()) {
        Some((_, text)) => Fetched::Bytes(Arc::from(text.as_bytes())),
        None => Fetched::NoFile,
    }
}

/// The walk of the test file at `path` whose text is `src`, each path asked for given
/// from `files`, to its end: the index, the verdicts, and the paths asked, round by
/// round.
fn walked(
    path: &str,
    src: &str,
    files: &[(&str, &str)],
) -> (Arc<Index>, Lineages, Vec<Vec<RelPath>>) {
    let index = indexed(src);
    let mut asked: Vec<Vec<RelPath>> = Vec::new();
    let mut step = start(Arc::clone(&index), &p(path));
    loop {
        match step {
            Step::Done(lineages) => return (index, lineages, asked),
            Step::Reads { paths, pending } => {
                assert!(asked.len() < 64, "the walk does not end: {asked:?}");
                let paths = paths.into_vec();
                let read: Vec<(RelPath, Fetched)> = paths
                    .iter()
                    .map(|at| (at.clone(), fetched(files, at)))
                    .collect();
                asked.push(paths);
                step = pending.resume(Reached(read));
            }
        }
    }
}

/// The verdict of the class traced `nth` in the index.
fn verdict_of(index: &Index, lineages: &Lineages, nth: usize) -> BaseVerdict {
    let (at, _) = index.traced().into_iter().nth(nth).unwrap();
    lineages.of(at).cloned().unwrap()
}

fn wanted(class: &str, function: &str) -> Wanted {
    Wanted {
        classes: vec![Ident::new(class).unwrap()],
        function: Ident::new(function).unwrap(),
    }
}

/// A base of the project that reaches a test case and adds nothing.
const APP: &str = "import unittest\n\n\nclass AppCase(unittest.TestCase):\n    pass\n";

const FOO: &str = "from support import AppCase, SharedMixin\n\n\nclass TestFoo(AppCase, SharedMixin):\n    def test_own(self):\n        pass\n";

#[test]
fn inherits_is_decided_from_every_base_read() {
    // A plain sibling with a test of its own: the class may take it.
    let support =
        format!("{APP}\n\nclass SharedMixin:\n    def test_shared(self):\n        pass\n");
    let (index, lineages, _) = walked(
        "tests/test_foo.py",
        FOO,
        &[("tests/support.py", support.as_str())],
    );
    assert_eq!(
        verdict_of(&index, &lineages, 0),
        BaseVerdict::TestCase {
            inherits: Inherits::MayAdd,
            switched_off: false
        }
    );
    assert!(matches!(
        index.find(&wanted("TestFoo", "test_shared"), &lineages),
        Found::CannotTell(_)
    ));
    assert!(matches!(
        index.find(&wanted("TestFoo", "test_own"), &lineages),
        Found::Text(_)
    ));

    // The sibling takes it from an ancestor of its own.
    let support = format!(
        "{APP}\n\nclass Root:\n    def test_root(self):\n        pass\n\n\nclass SharedMixin(Root):\n    pass\n"
    );
    let (index, lineages, _) = walked(
        "tests/test_foo.py",
        FOO,
        &[("tests/support.py", support.as_str())],
    );
    assert_eq!(
        verdict_of(&index, &lineages, 0),
        BaseVerdict::TestCase {
            inherits: Inherits::MayAdd,
            switched_off: false
        }
    );

    // A sibling that cannot be told may add one.
    let (index, lineages, _) = walked(
        "tests/test_foo.py",
        "from support import AppCase\n\n\nclass TestFoo(AppCase, Missing):\n    def test_own(self):\n        pass\n",
        &[("tests/support.py", APP)],
    );
    assert_eq!(
        verdict_of(&index, &lineages, 0),
        BaseVerdict::TestCase {
            inherits: Inherits::MayAdd,
            switched_off: false
        }
    );

    // A plain sibling with no test of its own adds nothing: a test not found is
    // absent.
    let support = format!("{APP}\n\nclass SharedMixin:\n    def helper(self):\n        pass\n");
    let (index, lineages, _) = walked(
        "tests/test_foo.py",
        FOO,
        &[("tests/support.py", support.as_str())],
    );
    assert_eq!(
        verdict_of(&index, &lineages, 0),
        BaseVerdict::TestCase {
            inherits: Inherits::Nothing,
            switched_off: false
        }
    );
    assert_eq!(
        index.find(&wanted("TestFoo", "test_shared"), &lineages),
        Found::Absent
    );
}

#[test]
fn a_step_asks_only_for_paths_it_has_not_been_given() {
    let src = "from support import AppCase\nfrom .helpers import Helper\n\n\nclass TestOne(AppCase):\n    def test_a(self):\n        pass\n\n\nclass TestTwo(Helper):\n    def test_b(self):\n        pass\n";
    let helpers = "from support import AppCase\n\n\nclass Helper(AppCase):\n    pass\n";
    let (index, lineages, asked) = walked(
        "tests/test_a.py",
        src,
        &[("tests/support.py", APP), ("tests/helpers.py", helpers)],
    );
    // The basedir of the test file and the relative module first; then the module the
    // two bases share, once.
    assert_eq!(
        asked,
        vec![
            vec![
                p("tests/__init__.py"),
                p("tests/helpers.py"),
                p("tests/helpers/__init__.py"),
            ],
            vec![
                p("tests/support.py"),
                p("tests/support/__init__.py"),
                p("support.py"),
                p("support/__init__.py"),
            ],
        ]
    );
    let mut seen = HashSet::new();
    for path in asked.iter().flatten() {
        assert!(seen.insert(path.clone()), "{path} asked twice");
    }
    for nth in 0..2 {
        assert_eq!(
            verdict_of(&index, &lineages, nth),
            BaseVerdict::TestCase {
                inherits: Inherits::Nothing,
                switched_off: false
            },
            "{nth}"
        );
    }
}

#[test]
fn a_class_met_past_the_bound_of_steps_is_read_again_when_met_nearer() {
    // `Deep` meets `B1` one step short of the bound, and `B0` past it; `Shallow`, after
    // it in the file, meets `B1` at once.
    let mut src = String::from("import unittest\n\n\nclass B0(unittest.TestCase):\n    pass\n");
    for i in 1..=MAX_BASE_HOPS {
        src.push_str(&format!("\n\nclass B{i}(B{}):\n    pass\n", i - 1));
    }
    src.push_str(&format!(
        "\n\nclass Deep(B{MAX_BASE_HOPS}):\n    def test_a(self):\n        pass\n\n\nclass Shallow(B1):\n    def test_b(self):\n        pass\n"
    ));
    let (index, lineages, asked) = walked("tests/test_deep.py", &src, &[]);
    assert!(asked.is_empty(), "{asked:?}");
    assert_eq!(
        verdict_of(&index, &lineages, 0),
        BaseVerdict::Untold(BaseUntold::TooDeep { max: MAX_BASE_HOPS })
    );
    assert_eq!(
        verdict_of(&index, &lineages, 1),
        BaseVerdict::TestCase {
            inherits: Inherits::Nothing,
            switched_off: false
        }
    );
}

#[test]
fn the_lineage_settles_with_past_bound_when_given_it() {
    let src = "from support import AppCase\n\n\nclass TestOne(AppCase):\n    def test_a(self):\n        pass\n\n\nclass TestTwo(Missing):\n    def test_b(self):\n        pass\n";
    let index = indexed(src);
    let path = p("tests/test_a.py");
    let Step::Reads { paths, pending } = start(Arc::clone(&index), &path) else {
        panic!("the walk asks for the basedir");
    };
    let past = WalkBound::Fetches { max: 1 };
    let read = paths
        .iter()
        .map(|at| (at.clone(), Fetched::PastBound(past)))
        .collect();
    let Step::Done(lineages) = pending.resume(Reached(read)) else {
        panic!("a walk given every path past its bound settles");
    };
    assert_eq!(
        verdict_of(&index, &lineages, 0),
        BaseVerdict::Untold(BaseUntold::PastBound(past))
    );
    assert_eq!(
        verdict_of(&index, &lineages, 1),
        BaseVerdict::Untold(BaseUntold::Unbound)
    );

    // Given up while it asks: the class that waits cannot be told, for that, and the
    // class that needs no file keeps its verdict.
    let Step::Reads { pending, .. } = start(Arc::clone(&index), &path) else {
        panic!("the walk asks for the basedir");
    };
    let lineages = pending.unsettled();
    assert_eq!(
        verdict_of(&index, &lineages, 0),
        BaseVerdict::Untold(BaseUntold::Unsettled)
    );
    assert_eq!(
        verdict_of(&index, &lineages, 1),
        BaseVerdict::Untold(BaseUntold::Unbound)
    );
}
