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
            switch: Switched::AsToday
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
            switch: Switched::AsToday
        }
    );

    // A sibling of the project that cannot be told comes before the test case: what it
    // adds and what its `__test__` is are not read, and the class is not entered.
    let (index, lineages, _) = walked(
        "tests/test_foo.py",
        "from support import AppCase\n\n\nclass TestFoo(AppCase, Missing):\n    def test_own(self):\n        pass\n",
        &[("tests/support.py", APP)],
    );
    assert_eq!(
        verdict_of(&index, &lineages, 0),
        BaseVerdict::Unread(BaseUntold::Unbound)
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
    assert!(index.tests(&lineages).makers.is_empty());

    // A `test*` name of a sibling or of an ancestor may add a test, which comes first.
    for support in [
        format!("{RUN_BASE}\n\nclass Shared:\n    def test_shared(self):\n        pass\n"),
        "import unittest\n\n\nclass Root(unittest.TestCase):\n    def test_root(self):\n        pass\n\n\nclass RunBase(Root):\n    def runTest(self):\n        pass\n\n\nclass Shared:\n    pass\n".to_owned(),
    ] {
        let (index, lineages, _) = walked(
            "tests/test_run.py",
            "from support import RunBase, Shared\n\n\nclass TestRun(RunBase, Shared):\n    pass\n",
            &[("tests/support.py", support.as_str())],
        );
        assert_eq!(
            verdict_of(&index, &lineages, 0),
            BaseVerdict::TestCase {
                inherits: Inherits::MayAdd,
                switch: Switched::AsToday
            },
            "{support}"
        );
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
    assert_eq!(lineages.of_base(&module, &app_case), Some(&adds_nothing));
    // An imported name no class is built on is not read.
    assert_eq!(lineages.of_base(&module, &helper), None);
    // The import line of it asks for no file more.
    let without = format!("from support import AppCase as TestBase\n{class}");
    let (_, _, asked_without) = walked("tests/test_app.py", &without, &files);
    assert_eq!(asked, asked_without);

    // The same base written another way is the same base.
    let dotted = "import support\n\n\nclass RunAppTest(support.AppCase):\n    def test_a(self):\n        pass\n";
    let (_, lineages, _) = walked("tests/test_app.py", dotted, &files);
    assert_eq!(lineages.of_base(&module, &app_case), Some(&adds_nothing));

    // A walk given up while it asks keeps no base.
    let Step::Reads { pending, .. } = start(indexed(&with), &p("tests/test_app.py")) else {
        panic!("the walk asks for the basedir");
    };
    assert_eq!(pending.unsettled().of_base(&module, &app_case), None);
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
        BaseVerdict::Unread(BaseUntold::TooDeep { max: MAX_BASE_HOPS })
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
        BaseVerdict::Unread(BaseUntold::PastBound(past))
    );
    assert_eq!(
        verdict_of(&index, &lineages, 1),
        BaseVerdict::Unread(BaseUntold::Unbound)
    );

    // Given up while it asks: the class that waits cannot be told, for that, and the
    // class that needs no file keeps its verdict.
    let Step::Reads { pending, .. } = start(Arc::clone(&index), &path) else {
        panic!("the walk asks for the basedir");
    };
    let lineages = pending.unsettled();
    assert_eq!(
        verdict_of(&index, &lineages, 0),
        BaseVerdict::Unread(BaseUntold::Unsettled)
    );
    assert_eq!(
        verdict_of(&index, &lineages, 1),
        BaseVerdict::Unread(BaseUntold::Unbound)
    );
}

const F: Outcomes = Outcomes::F;
const T: Outcomes = Outcomes::T;
const O: Outcomes = Outcomes::OPAQUE;
const D: Outcomes = Outcomes::DEFAULT;

fn binds(outcomes: Outcomes) -> Inherited {
    Inherited::Binds(outcomes)
}

fn through(outcomes: Outcomes) -> Inherited {
    Inherited::Through(outcomes)
}

fn unbound() -> Inherited {
    Inherited::Unread(BaseUntold::Unbound)
}

#[test]
fn what_lookup_finds_past_a_class_is_its_first_base_that_binds_or_the_union() {
    // Rule 1: the first base binds, whatever comes after it; its hooks still run.
    assert_eq!(
        combine_switch(&[(binds(F), false), (binds(T), false)]),
        (through(F), false)
    );
    assert_eq!(
        combine_switch(&[(binds(F), false), (through(D), true)]),
        (through(F), true)
    );
    // The union: a binder in any base, no binding only when each may give none.
    assert_eq!(
        combine_switch(&[(through(D), false), (binds(F), false)]),
        (through(F), false)
    );
    assert_eq!(
        combine_switch(&[(through(D), false), (through(D.union(F)), false)]),
        (through(D.union(F)), false)
    );
    assert_eq!(
        combine_switch(&[(through(T), false), (through(D), false)]),
        (through(T), false)
    );
    assert_eq!(
        combine_switch(&[(through(T), false), (binds(F), false)]),
        (through(T.union(F)), false)
    );
    // No base: no binding.
    assert_eq!(combine_switch(&[]), (through(D), false));
    // A base not read to its end comes before rule 1 (#290: a certain `True` first and
    // a base not read cannot be told, though no `False` is read).
    assert_eq!(
        combine_switch(&[(binds(T), false), (unbound(), true)]),
        (unbound(), true)
    );
}

#[test]
fn own_over_inherited_is_resolved_in_one_place() {
    let own = |binding, may_set, hooks| OwnSwitch {
        binding,
        may_set,
        hooks,
    };
    // A certain binding of its own decides, and binds.
    assert_eq!(
        resolve(
            &own(OwnBinding::Certain(T), false, false),
            through(F),
            false
        ),
        (binds(T), false)
    );
    // One that may be missing adds what is past it.
    assert_eq!(
        resolve(&own(OwnBinding::Maybe(T), false, false), through(F), false),
        (through(T.union(F)), false)
    );
    // `del __test__` alone: what is past it.
    assert_eq!(
        resolve(
            &own(OwnBinding::Maybe(Outcomes::NONE), false, false),
            through(F),
            false
        ),
        (through(F), false)
    );
    // None: what is past it.
    assert_eq!(
        resolve(&OwnSwitch::default(), through(F), false),
        (through(F), false)
    );
    // A binding not read may copy the `False` past it.
    assert_eq!(
        resolve(
            &own(OwnBinding::Certain(O), false, false),
            through(F),
            false
        ),
        (binds(O.union(F)), false)
    );
    assert_eq!(
        resolve(
            &own(OwnBinding::Certain(O), false, false),
            through(D),
            false
        ),
        (binds(O), false)
    );
    // A hook of a base may set it over a `True` of its own, to the `False` past it.
    assert_eq!(
        resolve(&own(OwnBinding::Certain(T), false, false), through(F), true),
        (through(T.union(O).union(F)), true)
    );
    // Anything that may set it: no binding, and passed on as a hook.
    assert_eq!(
        resolve(&own(OwnBinding::Certain(F), true, false), through(D), false),
        (through(F.union(O)), true)
    );
    // Its own hook does not run for itself, and reaches the classes built on it.
    assert_eq!(
        resolve(&own(OwnBinding::Certain(F), false, true), through(D), false),
        (binds(F), true)
    );
    // Past a base not read to its end, nothing is told.
    assert_eq!(
        resolve(&own(OwnBinding::Certain(T), false, false), unbound(), false),
        (unbound(), true)
    );
}

#[test]
fn the_outcomes_make_one_answer_in_one_place() {
    assert_eq!(decided(D), Switched::AsToday);
    assert_eq!(decided(T), Switched::AsToday);
    assert_eq!(decided(O), Switched::AsToday);
    assert_eq!(decided(T.union(O).union(D)), Switched::AsToday);
    assert_eq!(decided(F), Switched::Off);
    assert_eq!(decided(F.union(O)), Switched::Untold(SwitchUntold::MaySet));
    assert_eq!(
        decided(F.union(T).union(O)),
        Switched::Untold(SwitchUntold::MaySet)
    );
    assert_eq!(decided(F.union(T)), Switched::Untold(SwitchUntold::Mixed));
    assert_eq!(decided(F.union(D)), Switched::Untold(SwitchUntold::Mixed));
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
