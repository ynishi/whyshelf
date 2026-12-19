//! Tests of the lineage of the bases of the classes of a test file: the verdicts, what
//! may add a test, and the asking, driven here by hand over files held in memory.

use std::collections::HashSet;

use whyshelf_core::domain::nonempty::NonEmptySet;

use super::super::index::{Found, UnitKind};
use super::super::known_tests::{BaseVerdict, Inherits, SwitchUntold, Switched};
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
    walked_past(path, src, files, &[])
}

/// The same, each path of `past` given as past the bound of the walk.
fn walked_past(
    path: &str,
    src: &str,
    files: &[(&str, &str)],
    past: &[&str],
) -> (Arc<Index>, Lineages, Vec<Vec<RelPath>>) {
    let index = indexed(src);
    let mut asked: Vec<Vec<RelPath>> = Vec::new();
    let mut step = start(Arc::clone(&index), &p(path), Reading::V2);
    loop {
        match step {
            Step::Done(lineages) => return (index, lineages, asked),
            Step::Reads { paths, pending } => {
                assert!(asked.len() < 64, "the walk does not end: {asked:?}");
                let paths = paths.into_vec();
                let read: Vec<(RelPath, Fetched)> = paths
                    .iter()
                    .map(|at| {
                        let got = if past.contains(&at.as_str()) {
                            Fetched::PastBound(WalkBound::Fetches { max: 1 })
                        } else {
                            fetched(files, at)
                        };
                        (at.clone(), got)
                    })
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
    BaseVerdict::of(lineages.of(at).unwrap())
}

/// The verdict of the class of row X `nth` in the index (the second stage).
fn unnamed_of(index: &Index, lineages: &Lineages, nth: usize) -> BaseVerdict {
    let (at, _) = index.unnamed().into_iter().nth(nth).unwrap();
    BaseVerdict::of(lineages.of(at).unwrap())
}

/// What the name `name` of the module `module` came to alone.
fn alone(lineages: &Lineages, module: &ModuleRef, name: &[String]) -> Option<BaseVerdict> {
    lineages
        .of_base(module, name)
        .map(|alone| BaseVerdict::of_base(&alone.facts))
}

fn wanted(class: &str, function: &str) -> Wanted {
    Wanted {
        classes: vec![Ident::new(class).unwrap()],
        function: Ident::new(function).unwrap(),
    }
}

/// Bases not read to their end for `why`; `project` whether one of them is of the
/// project, `case` whether one reached a test case.
fn unread(why: BaseUntold, project: bool, case: bool) -> BaseVerdict {
    BaseVerdict::Unread { why, project, case }
}

/// A test case whose bases add the test functions `names` by name.
fn case_adds(names: &[&str]) -> BaseVerdict {
    BaseVerdict::TestCase {
        inherits: Inherits::Tests(
            NonEmptySet::from_set(names.iter().map(|n| (*n).to_owned()).collect()).unwrap(),
        ),
        switch: Switched::AsToday,
    }
}

/// A base of the project that reaches a test case and adds nothing.
const APP: &str = "import unittest\n\n\nclass AppCase(unittest.TestCase):\n    pass\n";

const FOO: &str = "from support import AppCase, SharedMixin\n\n\nclass TestFoo(AppCase, SharedMixin):\n    def test_own(self):\n        pass\n";

#[test]
fn inherits_is_decided_from_every_base_read() {
    // A plain sibling with a test of its own: the class, a test case, takes it by name
    // (#289).
    let support =
        format!("{APP}\n\nclass SharedMixin:\n    def test_shared(self):\n        pass\n");
    let (index, lineages, _) = walked(
        "tests/test_foo.py",
        FOO,
        &[("tests/support.py", support.as_str())],
    );
    assert_eq!(
        verdict_of(&index, &lineages, 0),
        case_adds(&["test_shared"])
    );
    assert!(matches!(
        index.find(&wanted("TestFoo", "test_shared"), &lineages),
        Found::Taken(_)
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
    assert_eq!(verdict_of(&index, &lineages, 0), case_adds(&["test_root"]));

    // A function named like a test that is none (a fixture) may add one not told by
    // name.
    let support = format!(
        "{APP}\n\nclass SharedMixin:\n    @pytest.fixture\n    def test_data(self):\n        pass\n"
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
            switch: Switched::AsToday
        }
    );

    // A sibling of the project that cannot be told comes before the test case: what it
    // adds and what its `__test__` is are not read, and the class is not entered. The
    // fold keeps that a base reached a test case.
    let (index, lineages, _) = walked(
        "tests/test_foo.py",
        "from support import AppCase\n\n\nclass TestFoo(AppCase, Missing):\n    def test_own(self):\n        pass\n",
        &[("tests/support.py", APP)],
    );
    assert_eq!(
        verdict_of(&index, &lineages, 0),
        unread(BaseUntold::Unbound, false, true)
    );
    assert!(matches!(
        index.find(&wanted("TestFoo", "test_own"), &lineages),
        Found::CannotTell(_)
    ));
    // A sibling outside the project may add one, and the test case still comes first.
    let (index, lineages, _) = walked(
        "tests/test_foo.py",
        "from support import AppCase\nfrom framework import Mixin\n\n\nclass TestFoo(AppCase, Mixin):\n    def test_own(self):\n        pass\n",
        &[("tests/support.py", APP)],
    );
    assert_eq!(
        verdict_of(&index, &lineages, 0),
        BaseVerdict::TestCase {
            inherits: Inherits::MayAdd,
            switch: Switched::AsToday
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
            switch: Switched::AsToday
        }
    );
    assert_eq!(
        index.find(&wanted("TestFoo", "test_shared"), &lineages),
        Found::Absent
    );
}

/// A base of the project that reaches a test case and binds `runTest`, and no `test*`
/// name.
const RUN_BASE: &str = "import unittest\n\n\nclass RunBase(unittest.TestCase):\n    def runTest(self):\n        pass\n";

const TEST_RUN: &str = "from support import RunBase\n\n\nclass TestRun(RunBase):\n    pass\n";

#[test]
fn a_base_that_binds_run_test_and_adds_no_test_name_says_so_apart() {
    let (index, lineages, _) = walked(
        "tests/test_run.py",
        TEST_RUN,
        &[("tests/support.py", RUN_BASE)],
    );
    assert_eq!(
        verdict_of(&index, &lineages, 0),
        BaseVerdict::TestCase {
            inherits: Inherits::RunTest,
            switch: Switched::AsToday
        }
    );
    // unittest runs it in the class, which has no `test*` name: not absent.
    assert!(matches!(
        index.find(&wanted("TestRun", "runTest"), &lineages),
        Found::CannotTell(_)
    ));
    assert_eq!(
        index.find(&wanted("TestRun", "test_missing"), &lineages),
        Found::Absent
    );
    let listed = index.tests(&lineages);
    assert!(listed.names.is_empty());
    assert!(!listed.makers.is_empty());

    // With a `test*` name of its own, the class does not run it.
    let (index, lineages, _) = walked(
        "tests/test_run.py",
        "from support import RunBase\n\n\nclass TestRun(RunBase):\n    def test_a(self):\n        pass\n",
        &[("tests/support.py", RUN_BASE)],
    );
    for name in ["runTest", "test_missing"] {
        assert_eq!(
            index.find(&wanted("TestRun", name), &lineages),
            Found::Absent,
            "{name}"
        );
    }
    // The listing is a part only for the import: pytest collects `RunBase` under the
    // name it is imported as, and unittest runs its `runTest` there (#449).
    let makers = index.tests(&lineages).makers;
    assert!(
        makers
            .first_said()
            .starts_with("`from support import RunBase`"),
        "{makers:?}"
    );
    assert_eq!(makers.others(), 0, "{makers:?}");

    // A `test*` name of a sibling or of an ancestor is added by name, which comes first:
    // unittest runs no `runTest` beside it (B11).
    for (support, name) in [
        (
            format!("{RUN_BASE}\n\nclass Shared:\n    def test_shared(self):\n        pass\n"),
            "test_shared",
        ),
        (
            "import unittest\n\n\nclass Root(unittest.TestCase):\n    def test_root(self):\n        pass\n\n\nclass RunBase(Root):\n    def runTest(self):\n        pass\n\n\nclass Shared:\n    pass\n".to_owned(),
            "test_root",
        ),
    ] {
        let (index, lineages, _) = walked(
            "tests/test_run.py",
            "from support import RunBase, Shared\n\n\nclass TestRun(RunBase, Shared):\n    pass\n",
            &[("tests/support.py", support.as_str())],
        );
        assert_eq!(
            verdict_of(&index, &lineages, 0),
            case_adds(&[name]),
            "{support}"
        );
        assert_eq!(
            index.find(&wanted("TestRun", "runTest"), &lineages),
            Found::Absent,
            "{support}"
        );
        assert!(matches!(
            index.find(&wanted("TestRun", name), &lineages),
            Found::Taken(_)
        ));
    }

    // A plain mixin that binds it, beside a test case: the class takes it.
    let (index, lineages, _) = walked(
        "tests/test_run.py",
        "from support import AppCase, RunMixin\n\n\nclass TestRun(AppCase, RunMixin):\n    pass\n",
        &[(
            "tests/support.py",
            format!("{APP}\n\nclass RunMixin:\n    runTest = check\n").as_str(),
        )],
    );
    assert_eq!(
        verdict_of(&index, &lineages, 0),
        BaseVerdict::TestCase {
            inherits: Inherits::RunTest,
            switch: Switched::AsToday
        }
    );

    // Switched off through its base: pytest collects no class built on it, so nothing
    // runs it, and every name through the class is absent (#290).
    let (index, lineages, _) = walked(
        "tests/test_run.py",
        TEST_RUN,
        &[(
            "tests/support.py",
            "import unittest\n\n\nclass RunBase(unittest.TestCase):\n    __test__ = False\n\n    def runTest(self):\n        pass\n",
        )],
    );
    let off = BaseVerdict::TestCase {
        inherits: Inherits::RunTest,
        switch: Switched::Off,
    };
    assert_eq!(verdict_of(&index, &lineages, 0), off);
    for name in ["runTest", "test_missing"] {
        assert_eq!(
            index.find(&wanted("TestRun", name), &lineages),
            Found::Absent,
            "{name}"
        );
    }
    let listed = index.tests(&lineages);
    assert!(listed.names.is_empty());
    assert!(listed.makers.is_empty());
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
                switch: Switched::AsToday
            },
            "{nth}"
        );
    }
}

#[test]
fn the_reach_of_each_base_read_is_kept_by_its_binding() {
    let support = format!("{APP}\n\nclass Helper:\n    pass\n");
    let files = [("tests/support.py", support.as_str())];
    let module = ModuleRef {
        dots: 0,
        names: vec!["support".to_owned()],
    };
    let app_case = ["AppCase".to_owned()];
    let helper = ["Helper".to_owned()];
    let adds_nothing = BaseVerdict::TestCase {
        inherits: Inherits::Nothing,
        switch: Switched::AsToday,
    };
    let class = "\n\nclass RunAppTest(TestBase):\n    def test_a(self):\n        pass\n";
    let with = format!(
        "from support import AppCase as TestBase\nfrom support import Helper as TestHelper\n{class}"
    );
    let (_, lineages, asked) = walked("tests/test_app.py", &with, &files);
    // The base read at once is kept, by what it refers to.
    assert_eq!(
        alone(&lineages, &module, &app_case),
        Some(adds_nothing.clone())
    );
    // An imported name no class is built on is read too, in the third stage (#449).
    assert_eq!(
        alone(&lineages, &module, &helper),
        Some(BaseVerdict::Plain {
            inherits: Inherits::Nothing,
            switch: Switched::AsToday,
        })
    );
    // Of a module read already, it asks for no file more.
    let without = format!("from support import AppCase as TestBase\n{class}");
    let (_, _, asked_without) = walked("tests/test_app.py", &without, &files);
    assert_eq!(asked, asked_without);

    // The same base written another way is the same base.
    let dotted = "import support\n\n\nclass RunAppTest(support.AppCase):\n    def test_a(self):\n        pass\n";
    let (_, lineages, _) = walked("tests/test_app.py", dotted, &files);
    assert_eq!(
        alone(&lineages, &module, &app_case),
        Some(adds_nothing.clone())
    );

    // A walk given up while it asks keeps no base of a class; a name an import binds
    // did not settle.
    let Step::Reads { pending, .. } = start(indexed(&with), &p("tests/test_app.py"), Reading::V2)
    else {
        panic!("the walk asks for the basedir");
    };
    assert_eq!(
        alone(&pending.unsettled(), &module, &app_case),
        Some(unread(BaseUntold::Unsettled, true, false))
    );
    let classes_only = "import support\n\n\nclass RunAppTest(support.AppCase):\n    def test_a(self):\n        pass\n";
    let Step::Reads { pending, .. } =
        start(indexed(classes_only), &p("tests/test_app.py"), Reading::V2)
    else {
        panic!("the walk asks for the basedir");
    };
    assert_eq!(alone(&pending.unsettled(), &module, &app_case), None);
}

#[test]
fn the_names_imports_bind_are_walked_after_the_classes() {
    let support = format!("{APP}\n\nclass Helper:\n    pass\n");
    let other = "import unittest\n\n\nclass Cases(unittest.TestCase):\n    def test_total(self):\n        pass\n";
    let files = [
        ("tests/support.py", support.as_str()),
        ("tests/other.py", other),
    ];
    let classes = "from support import AppCase\n\n\nclass RunAppTest(AppCase):\n    def test_a(self):\n        pass\n";
    let with = format!("from other import Cases\n{classes}");
    let (index, lineages, asked) = walked("tests/test_app.py", &with, &files);
    let (index_without, lineages_without, asked_without) =
        walked("tests/test_app.py", classes, &files);
    // The class: the same verdict, and the same paths in the same order first.
    assert_eq!(
        verdict_of(&index, &lineages, 0),
        verdict_of(&index_without, &lineages_without, 0)
    );
    assert!(
        asked.starts_with(&asked_without),
        "{asked:?} after {asked_without:?}"
    );
    // The module only the import names is asked after them.
    assert!(asked.len() > asked_without.len(), "{asked:?}");
    assert!(
        asked[asked_without.len()..]
            .iter()
            .flatten()
            .any(|path| path.as_str() == "tests/other.py"),
        "{asked:?}"
    );
    let cases = ModuleRef {
        dots: 0,
        names: vec!["other".to_owned()],
    };
    assert_eq!(
        alone(&lineages, &cases, &["Cases".to_owned()]),
        Some(case_adds(&["test_total"]))
    );
    assert!(matches!(
        index.find(&wanted("Cases", "test_total"), &lineages),
        Found::Taken(_)
    ));
    // A module of no file of the project: read as outside, nothing listed or kept.
    let typing = format!("from typing import Any\n{classes}");
    let (index, lineages, _) = walked("tests/test_app.py", &typing, &files);
    let listed = index.tests(&lineages);
    assert!(listed.makers.is_empty(), "{:?}", listed.makers);
    assert_eq!(
        listed.names,
        [vec!["RunAppTest".to_owned(), "test_a".to_owned()]]
    );
    // An import past the bound of the walk: not read to its end, so a name through it
    // cannot be told; the class keeps its verdict.
    let (index, lineages, _) = walked_past("tests/test_app.py", &with, &files, &["tests/other.py"]);
    assert_eq!(
        verdict_of(&index, &lineages, 0),
        verdict_of(&index_without, &lineages_without, 0)
    );
    assert!(matches!(
        index.find(&wanted("Cases", "test_total"), &lineages),
        Found::CannotTell(_)
    ));
    assert!(!index.tests(&lineages).makers.is_empty());
}

#[test]
fn the_names_the_imports_of_class_bodies_bind_are_walked_after_the_module_level() {
    let other = "import unittest\n\n\nclass Cases(unittest.TestCase):\n    def test_total(self):\n        pass\n";
    let inner = "import unittest\n\n\nclass Inner(unittest.TestCase):\n    def test_inner(self):\n        pass\n";
    let files = [("tests/other.py", other), ("tests/inner.py", inner)];
    let module =
        "from other import Cases\n\n\nclass TestHolder:\n    def test_a(self):\n        pass\n";
    // The body imports a name the module level reads already, and one of its own.
    let with = "from other import Cases\n\n\nclass TestHolder:\n    from other import Cases\n    from inner import Inner\n\n    def test_a(self):\n        pass\n";
    let (index, lineages, asked) = walked("tests/test_app.py", with, &files);
    let (_, lineages_without, asked_without) = walked("tests/test_app.py", module, &files);
    // The module level asks for the same paths in the same rounds first, and comes to
    // the same verdict; the module only the body names is asked after.
    assert!(
        asked.starts_with(&asked_without),
        "{asked:?} after {asked_without:?}"
    );
    assert!(
        asked[asked_without.len()..]
            .iter()
            .flatten()
            .any(|path| path.as_str() == "tests/inner.py"),
        "{asked:?}"
    );
    assert!(
        !asked[..asked_without.len()]
            .iter()
            .flatten()
            .any(|path| path.as_str() == "tests/inner.py"),
        "{asked:?}"
    );
    let cases = ModuleRef {
        dots: 0,
        names: vec!["other".to_owned()],
    };
    let inner_module = ModuleRef {
        dots: 0,
        names: vec!["inner".to_owned()],
    };
    let cases_name = ["Cases".to_owned()];
    let inner_name = ["Inner".to_owned()];
    assert_eq!(
        alone(&lineages, &cases, &cases_name),
        alone(&lineages_without, &cases, &cases_name)
    );
    assert_eq!(
        alone(&lineages, &inner_module, &inner_name),
        Some(case_adds(&["test_inner"]))
    );
    let holder = |function: &str| Wanted {
        classes: vec![
            Ident::new("TestHolder").unwrap(),
            Ident::new("Inner").unwrap(),
        ],
        function: Ident::new(function).unwrap(),
    };
    assert!(matches!(
        index.find(&holder("test_inner"), &lineages),
        Found::Taken(_)
    ));

    // A walk given up while the fourth stage still needs a file: a name it settled
    // keeps its verdict, and each it did not is not settled, so a name through its
    // import cannot be told, never absent.
    let index = indexed(with);
    let mut step = start(Arc::clone(&index), &p("tests/test_app.py"), Reading::V2);
    let pending = loop {
        let Step::Reads { paths, pending } = step else {
            panic!("the walk ends before it asks for tests/inner.py");
        };
        if paths.iter().any(|path| path.as_str() == "tests/inner.py") {
            break pending;
        }
        let read = paths
            .iter()
            .map(|at| (at.clone(), fetched(&files, at)))
            .collect();
        step = pending.resume(Reached(read));
    };
    let lineages = pending.unsettled();
    assert_eq!(
        alone(&lineages, &cases, &cases_name),
        Some(case_adds(&["test_total"]))
    );
    assert_eq!(
        alone(&lineages, &inner_module, &inner_name),
        Some(unread(BaseUntold::Unsettled, true, false))
    );
    assert!(matches!(
        index.find(&holder("test_inner"), &lineages),
        Found::CannotTell(_)
    ));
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
        unread(BaseUntold::TooDeep { max: MAX_BASE_HOPS }, true, false)
    );
    assert_eq!(
        verdict_of(&index, &lineages, 1),
        BaseVerdict::TestCase {
            inherits: Inherits::Nothing,
            switch: Switched::AsToday
        }
    );
}

#[test]
fn the_lineage_settles_with_past_bound_when_given_it() {
    let src = "from support import AppCase\n\n\nclass TestOne(AppCase):\n    def test_a(self):\n        pass\n\n\nclass TestTwo(Missing):\n    def test_b(self):\n        pass\n";
    let index = indexed(src);
    let path = p("tests/test_a.py");
    let Step::Reads { paths, pending } = start(Arc::clone(&index), &path, Reading::V2) else {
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
        unread(BaseUntold::PastBound(past), true, false)
    );
    assert_eq!(
        verdict_of(&index, &lineages, 1),
        unread(BaseUntold::Unbound, false, false)
    );

    // Given up while it asks: the class that waits cannot be told, for that, and the
    // class that needs no file keeps its verdict.
    let Step::Reads { pending, .. } = start(Arc::clone(&index), &path, Reading::V2) else {
        panic!("the walk asks for the basedir");
    };
    let lineages = pending.unsettled();
    assert_eq!(
        verdict_of(&index, &lineages, 0),
        unread(BaseUntold::Unsettled, true, false)
    );
    assert_eq!(
        verdict_of(&index, &lineages, 1),
        unread(BaseUntold::Unbound, false, false)
    );
}

/// The module of the order tables of #289: a test case that adds `test_taken`, a mixin
/// built on a name not followed, a class built on a module that does not lex, and a
/// class one step up built on the mixin and a module past the bound, in both orders.
const ORDER: &str = "import unittest\n\nfrom broken import Broken\nfrom far import Far\n\n\nclass OrderCases(unittest.TestCase):\n    def test_taken(self):\n        pass\n\n\nclass Mixin(dict):\n    pass\n\n\nclass Helper(Broken):\n    pass\n\n\nclass MidOne(Mixin, Far):\n    pass\n\n\nclass MidTwo(Far, Mixin):\n    pass\n";

#[test]
fn the_fold_of_bases_not_read_does_not_depend_on_their_order() {
    let files = [
        ("tests/support.py", ORDER),
        ("tests/broken.py", "class Broken(\n"),
    ];
    // The names the bases write, each imported: an import is read as a class too (#449),
    // so one of a name no base writes would make the file a part of its own.
    let head = |written: &str| {
        let names: Vec<&str> = ["OrderCases", "Mixin", "Helper", "MidOne", "MidTwo"]
            .into_iter()
            .filter(|name| written.contains(name))
            .collect();
        let mut head = String::new();
        if !names.is_empty() {
            head.push_str(&format!("from support import {}\n", names.join(", ")));
        }
        if written.contains("Far") {
            head.push_str("from far import Far\n");
        }
        head
    };
    // (the bases, both orders; whether a base not read is of the project, whether one
    // reached a test case)
    for (bases, project, case) in [
        (["Mixin, Far", "Far, Mixin"], true, false),
        (
            ["OrderCases, make_mixin()", "make_mixin(), OrderCases"],
            false,
            true,
        ),
        (["Mixin, Exception", "Exception, Mixin"], false, false),
        (["OrderCases, Missing", "Missing, OrderCases"], false, true),
        (["Helper, Mixin", "Mixin, Helper"], true, false),
        (["MidOne", "MidTwo"], true, false),
    ] {
        let mut answers = Vec::new();
        for written in bases {
            let src = format!("{}\n\nclass X({written}):\n    pass\n", head(written));
            let (index, lineages, _) = walked_past(
                "tests/test_x.py",
                &src,
                &files,
                &[
                    "tests/far.py",
                    "tests/far/__init__.py",
                    "far.py",
                    "far/__init__.py",
                ],
            );
            let BaseVerdict::Unread {
                project: folded_project,
                case: folded_case,
                ..
            } = unnamed_of(&index, &lineages, 0)
            else {
                panic!("{written}: the bases are not read to their end");
            };
            assert_eq!((folded_project, folded_case), (project, case), "{written}");
            let found = index.find(&wanted("X", "test_taken"), &lineages);
            let part = !index.tests(&lineages).makers.is_empty();
            answers.push((matches!(found, Found::Absent), part));
        }
        // The same answer in both orders: absent and whole only where neither holds.
        assert_eq!(answers[0], answers[1], "{bases:?}");
        assert_eq!(
            answers[0],
            (!project && !case, project || case),
            "{bases:?}"
        );
    }
}

#[test]
fn the_classes_of_row_x_are_walked_after_the_classes_read_before() {
    // A chain of the project near the bound of steps, which a class of row X, written
    // first, meets at another depth than the class read before it.
    let mut support = String::from("import unittest\n\n\nclass B0(unittest.TestCase):\n    pass\n");
    for i in 1..=MAX_BASE_HOPS {
        support.push_str(&format!("\n\nclass B{i}(B{}):\n    pass\n", i - 1));
    }
    let deep = format!(
        "from support import B1, B{MAX_BASE_HOPS}\n\n\nclass TestDeep(B{MAX_BASE_HOPS}):\n    def test_a(self):\n        pass\n"
    );
    let with = format!(
        "from support import B1, B{MAX_BASE_HOPS}\nfrom other import Other\n\n\nclass Near(B1):\n    pass\n\n\nclass Far(Other):\n    pass\n\n\nclass TestDeep(B{MAX_BASE_HOPS}):\n    def test_a(self):\n        pass\n"
    );
    let files = [
        ("tests/support.py", support.as_str()),
        (
            "tests/other.py",
            "import unittest\n\n\nclass Other(unittest.TestCase):\n    pass\n",
        ),
    ];
    let (index, lineages, asked) = walked("tests/test_deep.py", &with, &files);
    let (index_without, lineages_without, asked_without) =
        walked("tests/test_deep.py", &deep, &files);
    // The class read before: the same verdict, the same paths in the same order first.
    assert_eq!(
        verdict_of(&index, &lineages, 0),
        verdict_of(&index_without, &lineages_without, 0)
    );
    assert!(
        asked.starts_with(&asked_without),
        "{asked:?} after {asked_without:?}"
    );
    // The classes of row X: a test case through their bases, the module only they need
    // asked after.
    for nth in 0..2 {
        assert_eq!(
            unnamed_of(&index, &lineages, nth),
            BaseVerdict::TestCase {
                inherits: Inherits::Nothing,
                switch: Switched::AsToday
            },
            "{nth}"
        );
    }
    assert!(asked.len() > asked_without.len(), "{asked:?}");
}

#[test]
fn the_three_readings_of_a_body_that_binds_a_test_name_agree() {
    use super::super::index::Defines;
    // (the body, what `Index::defines` says of `test_more` there, what the lineage makes
    // of it as a base, what the lookup of `test_more` makes of it as the level of a class
    // whose base adds `test_more`)
    let bodies = [
        ("    pass\n", "nothing", "nothing", "taken"),
        (
            "    def helper(self):\n        pass\n",
            "nothing",
            "nothing",
            "taken",
        ),
        (
            "    def test_more(self):\n        pass\n",
            "tests",
            "tests",
            "text",
        ),
        (
            "    test_more = None\n",
            "otherwise",
            "may add",
            "cannot tell",
        ),
        // Its own def is found first, whatever else binds it.
        (
            "    def test_more(self):\n        pass\n\n    test_more = None\n",
            "otherwise",
            "may add",
            "text",
        ),
        (
            "    @pytest.fixture\n    def test_more(self):\n        pass\n",
            "otherwise",
            "may add",
            "cannot tell",
        ),
        (
            "    class test_more:\n        pass\n",
            "otherwise",
            "may add",
            "cannot tell",
        ),
        (
            "    vars()[\"test_x\"] = check\n",
            "otherwise",
            "may add",
            "cannot tell",
        ),
    ];
    for (body, defines, lineage, lookup) in bodies {
        let support = format!(
            "import unittest\n\n\nclass Case(unittest.TestCase):\n    def test_more(self):\n        pass\n\n\nclass Base(unittest.TestCase):\n{body}"
        );
        let base = indexed(&support);
        let Some(at) = base.class_named("Base") else {
            panic!("Base is bound by its class");
        };
        let Some(UnitKind::Class { body: level, .. }) = base.class_unit(at).map(|u| u.kind.clone())
        else {
            panic!("Base has a body");
        };
        let said = match base.defines(level, "test_more") {
            Defines::Nothing => "nothing",
            Defines::Tests(_) => "tests",
            Defines::Otherwise => "otherwise",
        };
        assert_eq!(said, defines, "{body}");
        let files = [("tests/support.py", support.as_str())];
        let (index, lineages, _) = walked(
            "tests/test_c.py",
            "from support import Base\n\n\nclass TestC(Base):\n    pass\n",
            &files,
        );
        let said = match verdict_of(&index, &lineages, 0) {
            BaseVerdict::TestCase {
                inherits: Inherits::Nothing,
                ..
            } => "nothing",
            BaseVerdict::TestCase {
                inherits: Inherits::Tests(_),
                ..
            } => "tests",
            BaseVerdict::TestCase {
                inherits: Inherits::MayAdd,
                ..
            } => "may add",
            other => panic!("{body}: {other:?}"),
        };
        assert_eq!(said, lineage, "{body}");
        let (index, lineages, _) = walked(
            "tests/test_c.py",
            &format!("from support import Case\n\n\nclass TestC(Case):\n{body}"),
            &files,
        );
        let said = match index.find(&wanted("TestC", "test_more"), &lineages) {
            Found::Taken(_) => "taken",
            Found::Text(_) => "text",
            Found::CannotTell(_) => "cannot tell",
            Found::Absent => "absent",
        };
        assert_eq!(said, lookup, "{body}");
    }
}

#[test]
fn a_module_that_hands_a_base_on_may_set_it() {
    let test = "from support import B\n\n\nclass TestC(B):\n    def test_a(self):\n        pass\n";
    let base = ("tests/support/base.py", "class B:\n    __test__ = False\n");
    for (init, switch) in [
        // It only hands the name on: off.
        ("from .base import B\n", Switched::Off),
        // Its own statements run at import, and may set the class it hands on.
        (
            "from .base import B\n\nB.__test__ = True\n",
            Switched::Untold(SwitchUntold::MaySet),
        ),
        (
            "from .base import B\n\nenable(B)\n",
            Switched::Untold(SwitchUntold::MaySet),
        ),
    ] {
        let (index, lineages, _) = walked(
            "tests/test_c.py",
            test,
            &[("tests/support/__init__.py", init), base],
        );
        let BaseVerdict::Plain { switch: found, .. } = verdict_of(&index, &lineages, 0) else {
            panic!("{init}");
        };
        assert_eq!(found, switch, "{init}");
    }
}

#[test]
fn a_switch_is_carried_up_the_lineage_with_its_hooks() {
    let test = "from support import B\n\n\nclass TestC(B):\n    def test_a(self):\n        pass\n";
    for (support, switch) in [
        // B binds `False`: off.
        ("class B:\n    __test__ = False\n", Switched::Off),
        // Two steps: Mid binds it, Root above it binds nothing.
        (
            "class Root:\n    pass\n\n\nclass B(Root):\n    __test__ = False\n",
            Switched::Off,
        ),
        // A metaclass further up runs for B and every class built on it.
        (
            "class Root(metaclass=Meta):\n    pass\n\n\nclass B(Root):\n    __test__ = False\n",
            Switched::Untold(SwitchUntold::MaySet),
        ),
        // A `True` of B over a `False` of its base.
        (
            "class Root:\n    __test__ = False\n\n\nclass B(Root):\n    __test__ = True\n",
            Switched::AsToday,
        ),
    ] {
        let (index, lineages, _) =
            walked("tests/test_c.py", test, &[("tests/support.py", support)]);
        let BaseVerdict::Plain { switch: found, .. } = verdict_of(&index, &lineages, 0) else {
            panic!("{support}");
        };
        assert_eq!(found, switch, "{support}");
    }
}

/// What the bases of the class `X` (row X) of the test file `src` came to.
fn bases_of_x(src: &str, files: &[(&str, &str)]) -> Arc<ClassFacts> {
    let (index, lineages, _) = walked("tests/test_x.py", src, files);
    let at = index.class_named("X").unwrap();
    Arc::clone(lineages.of(at).unwrap())
}

const CASES: &str = "import unittest\n\n\nclass OrderCases(unittest.TestCase):\n    def test_total(self):\n        pass\n\n\nclass Plain:\n    pass\n\n\ndef make_cases():\n    return OrderCases\n";

#[test]
fn a_base_is_followed_by_the_binding_held_and_through_aliases() {
    let alias = "from cases import OrderCases\n\nCases = OrderCases\n";
    let fallback =
        "try:\n    from cases import OrderCases\nexcept ImportError:\n    OrderCases = None\n";
    let again = "from cases import Plain as OrderCases\nfrom cases import OrderCases\n";
    let either = "if FLAG:\n    from cases import OrderCases\nelse:\n    from cases import Plain as OrderCases\n";
    let files = [
        ("tests/cases.py", CASES),
        ("tests/alias.py", alias),
        ("tests/fallback.py", fallback),
        ("tests/again.py", again),
        ("tests/either.py", either),
    ];
    let adds = || case_adds(&["test_total"]);
    for (head, base) in [
        ("from alias import Cases", "Cases"),
        ("import alias", "alias.Cases"),
        ("from cases import OrderCases\nA = OrderCases\nB = A", "B"),
        ("import cases\nB = cases.OrderCases", "B"),
        ("from fallback import OrderCases", "OrderCases"),
        ("from again import OrderCases", "OrderCases"),
        (
            "OrderCases = None\nfrom cases import OrderCases",
            "OrderCases",
        ),
    ] {
        let facts = bases_of_x(&format!("{head}\n\n\nclass X({base}):\n    pass\n"), &files);
        assert_eq!(BaseVerdict::of(&facts), adds(), "{head}");
    }
    // Either of two, one of which reaches a test case.
    let facts = bases_of_x(
        "from either import OrderCases\n\n\nclass X(OrderCases):\n    pass\n",
        &files,
    );
    assert_eq!(
        BaseVerdict::of(&facts),
        unread(BaseUntold::NotAClass, false, true)
    );
    // An alias that comes back to itself.
    let facts = bases_of_x(
        "from loop import A\n\n\nclass X(A):\n    pass\n",
        &[
            ("tests/loop.py", "from pool import A\n"),
            ("tests/pool.py", "from loop import A\n"),
        ],
    );
    assert_eq!(
        BaseVerdict::of(&facts),
        unread(BaseUntold::Cycle, true, false)
    );
    // A trusted base under an alias makes a test case.
    let facts = bases_of_x(
        "import unittest\n\nCase = unittest.TestCase\n\n\nclass X(Case):\n    pass\n",
        &[],
    );
    assert!(matches!(
        BaseVerdict::of(&facts),
        BaseVerdict::TestCase { .. }
    ));
}

#[test]
fn a_base_made_by_a_call_is_told_by_what_is_called() {
    let files = [("tests/cases.py", CASES)];
    for (head, base, made) in [
        ("from cases import make_cases", "make_cases()", true),
        ("import cases", "cases.make_cases()", true),
        ("from cases import OrderCases", "OrderCases()", true),
        ("from cases import make_cases\nB = make_cases()", "B", true),
        (
            "from cases import make_cases\nf = make_cases()",
            "f()",
            true,
        ),
        ("def make():\n    pass", "make()", true),
        (
            "from collections import namedtuple",
            "namedtuple('A', 'x')",
            false,
        ),
        ("", "make()", false),
        ("make = None", "make()", false),
    ] {
        let facts = bases_of_x(&format!("{head}\n\n\nclass X({base}):\n    pass\n"), &files);
        let ClassFacts::Unread(unread) = &*facts else {
            panic!("{head}: {facts:?}");
        };
        assert_eq!(unread.made, made, "{head}: {base}");
        assert!(!unread.project && !unread.case, "{head}: {base}");
    }
}

#[test]
fn many_bindings_of_a_chain_of_names_are_each_followed_once() {
    // Each of sixteen names may be any of eight aliases of the next.
    let mut src = String::new();
    for i in (0..MAX_BASE_HOPS).rev() {
        for _ in 0..8 {
            src.push_str(&format!("if FLAG:\n    A{i} = A{}\n", i + 1));
        }
    }
    let facts = bases_of_x(&format!("{src}\n\nclass X(A0):\n    pass\n"), &[]);
    assert!(matches!(&*facts, ClassFacts::Unread(_)), "{facts:?}");
}

#[test]
fn what_the_answers_open_is_asked_after_every_stage_before() {
    let base = "class Base:\n    from cases import OrderCases\n";
    let files = [
        ("tests/cases.py", CASES),
        ("tests/base.py", base),
        ("tests/deco.py", "def keep(f):\n    return f\n"),
    ];
    let before = "from base import Base\n\n\nclass TestDerived(Base):\n    def test_a(self):\n        pass\n";
    let with = "from base import Base\n\n\nclass TestDerived(Base):\n    def test_a(self):\n        pass\n\n\nfrom deco import keep\n\n\n@keep\ndef test_kept():\n    pass\n";
    let plain = "class Base:\n    pass\n";
    let (_, _, asked_plain) = walked("tests/test_d.py", before, &[("tests/base.py", plain)]);
    let (index, lineages, asked) = walked("tests/test_d.py", before, &files);
    // The import in the body of the base is asked after what the class asked.
    assert!(asked.starts_with(&asked_plain), "{asked:?}");
    assert!(
        asked[asked_plain.len()..]
            .iter()
            .flatten()
            .any(|path| path.as_str() == "tests/cases.py"),
        "{asked:?}"
    );
    let makers = index.tests(&lineages).makers;
    assert!(
        makers.first_said().contains("class TestDerived"),
        "{makers:?}"
    );
    // The file of a decorator read already by an import is asked once.
    let (index, lineages, asked) = walked("tests/test_d.py", with, &files);
    let mut seen = HashSet::new();
    assert!(asked.iter().flatten().all(|path| seen.insert(path.clone())));
    assert!(matches!(
        index.find(
            &Wanted {
                classes: Vec::new(),
                function: Ident::new("test_kept").unwrap(),
            },
            &lineages
        ),
        Found::Text(_)
    ));
}

/// Where the path `path` is among those asked, in the order they were asked.
fn asked_at(asked: &[Vec<RelPath>], path: &str) -> Option<usize> {
    asked.iter().flatten().position(|at| at.as_str() == path)
}

#[test]
fn the_files_around_are_asked_after_every_stage_and_only_for_a_class_switched_off() {
    let on = ("tests/base.py", "class Base:\n    pass\n");
    let off = ("tests/base.py", "class Base:\n    __test__ = False\n");
    let deco = ("tests/deco.py", "def keep(f):\n    return f\n");
    let src = "import deco\nfrom base import Base\n\n\nclass TestOrders(Base):\n    pass\n\n\n@deco.keep\ndef test_kept():\n    pass\n";
    // No class switched off: none is asked for.
    let (_, _, without) = walked("tests/test_o.py", src, &[on, deco]);
    assert_eq!(asked_at(&without, "tests/conftest.py"), None, "{without:?}");
    assert!(asked_at(&without, "tests/deco.py").is_some(), "{without:?}");
    // One: the same paths in the same rounds first, the decorator's among them.
    let (index, lineages, asked) = walked("tests/test_o.py", src, &[off, deco]);
    assert!(asked.starts_with(&without), "{asked:?} after {without:?}");
    assert!(
        asked_at(&asked, "tests/conftest.py") > asked_at(&asked, "tests/deco.py"),
        "{asked:?}"
    );
    assert_eq!(
        index.find(&wanted("TestOrders", "test_a"), &lineages),
        Found::Absent
    );
    // Switched off by itself, it asks for them, and never for what its base is read from.
    let own = "import base\n\n\nclass TestOrders(base.Base):\n    __test__ = False\n";
    let (_, _, asked) = walked("tests/test_o.py", own, &[on]);
    assert_eq!(
        asked[0],
        [p("tests/conftest.py"), p("conftest.py")],
        "{asked:?}"
    );
}

#[test]
fn only_the_files_around_are_asked_under_a_count_of_their_own() {
    let files = [
        ("tests/base.py", "class Base:\n    __test__ = False\n"),
        ("tests/deco.py", "def keep(f):\n    return f\n"),
        ("tests/conftest.py", "import support\n"),
    ];
    let src = "import deco\nfrom base import Base\n\n\nclass TestOrders(Base):\n    pass\n\n\n@deco.keep\ndef test_kept():\n    pass\n";
    let mut step = start(indexed(src), &p("tests/test_o.py"), Reading::V2);
    let mut beside = false;
    let mut rounds = [0usize; 2];
    while let Step::Reads { paths, pending } = step {
        let paths = paths.into_vec();
        beside |= paths.contains(&p("tests/conftest.py"));
        assert_eq!(
            pending.own_fetches(),
            beside.then_some(MAX_BESIDE_FETCHES),
            "{paths:?}"
        );
        rounds[usize::from(beside)] += 1;
        assert!(rounds.iter().sum::<usize>() < 64, "the walk does not end");
        let read = paths.into_iter().map(|at| {
            let got = fetched(&files, &at);
            (at, got)
        });
        step = pending.resume(Reached(read.collect()));
    }
    // Each of the two asked more than once: the count stays its own in every round.
    assert!(rounds.iter().all(|asked| *asked > 1), "{rounds:?}");
}

#[test]
fn a_class_switched_off_is_never_absent_where_the_files_around_are_not_read() {
    let src = "class TestOrders:\n    __test__ = False\n";
    let path = "tests/test_o.py";
    let sought = wanted("TestOrders", "test_a");
    let untold = |index: &Index, lineages: &Lineages| {
        matches!(index.find(&sought, lineages), Found::CannotTell(_))
            && !index.tests(lineages).makers.is_empty()
    };
    let (index, lineages, _) = walked(path, src, &[]);
    assert_eq!(index.find(&sought, &lineages), Found::Absent);
    // Past a bound of the walk, not read as Python, plugins named by no literal.
    let (index, lineages, _) = walked_past(path, src, &[], &["tests/conftest.py"]);
    assert!(untold(&index, &lineages));
    for conftest in ["def f(\n", "pytest_plugins = NAMES\n"] {
        let (index, lineages, _) = walked(path, src, &[("conftest.py", conftest)]);
        assert!(untold(&index, &lineages), "{conftest}");
    }
    // A walk given up while it asks for them.
    let index = indexed(src);
    let Step::Reads { pending, .. } = start(Arc::clone(&index), &p(path), Reading::V2) else {
        panic!("the walk asks for the conftest.py files");
    };
    assert!(untold(&index, &pending.unsettled()));
}

#[test]
fn a_decorator_past_the_bound_leaves_its_test_untold() {
    let src = "from deco import keep\n\n\n@keep\ndef test_kept():\n    pass\n\n\ndef test_free():\n    pass\n";
    let (index, lineages, _) =
        walked_past("tests/test_d.py", src, &[], &["tests/deco.py", "deco.py"]);
    let find = |name: &str| {
        index.find(
            &Wanted {
                classes: Vec::new(),
                function: Ident::new(name).unwrap(),
            },
            &lineages,
        )
    };
    assert!(matches!(find("test_kept"), Found::CannotTell(_)));
    assert!(matches!(find("test_free"), Found::Text(_)));
    // Given up while it asks: the same.
    let index = indexed(src);
    let Step::Reads { pending, .. } = start(Arc::clone(&index), &p("tests/test_d.py"), Reading::V2)
    else {
        panic!("the walk asks for the files of the decorator");
    };
    let lineages = pending.unsettled();
    let wanted = Wanted {
        classes: Vec::new(),
        function: Ident::new("test_kept").unwrap(),
    };
    assert!(matches!(
        index.find(&wanted, &lineages),
        Found::CannotTell(_)
    ));
}
