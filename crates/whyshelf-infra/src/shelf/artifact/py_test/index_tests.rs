//! Tests of the index of the tests of a Python file: what is a test, a class and a
//! level, and what may make a test.

use super::super::lex::lex;
use super::super::lineage::SwitchUntold;
use super::super::name::Ident;
use super::super::text;
use super::*;

/// The index of `src`.
fn index(src: &str) -> Index {
    Index::of(&lex(src).unwrap())
}

/// What the segments (the classes, then the function) come to in `src`, with no base
/// read.
fn find(src: &str, segments: &[&str]) -> Found {
    let (function, classes) = segments.split_last().unwrap();
    index(src).find(
        &Wanted {
            classes: classes.iter().map(|c| Ident::new(c).unwrap()).collect(),
            function: Ident::new(function).unwrap(),
        },
        &Lineages::default(),
    )
}

/// The tests `src` lists, with no base read.
fn listed(src: &str) -> Listed {
    index(src).tests(&Lineages::default())
}

/// The text of a test that is there.
fn text_of(src: &str, segments: &[&str]) -> String {
    match find(src, segments) {
        Found::Text(spans) => text::of(&lex(src).unwrap(), &spans),
        other => panic!("{segments:?}: {other:?}"),
    }
}

fn is_there(src: &str, segments: &[&str]) -> bool {
    matches!(find(src, segments), Found::Text(_))
}

fn makers_of(src: &str, segments: &[&str]) -> Makers {
    match find(src, segments) {
        Found::CannotTell(makers) => makers,
        other => panic!("{segments:?}: {other:?}"),
    }
}

fn maker(line: u32, column: u32, text: &str) -> Maker {
    Maker {
        line,
        column,
        text: text.to_owned(),
    }
}

#[test]
fn a_function_that_starts_with_test_on_a_level_is_a_test() {
    let src = "def helper():\n    pass\n\ndef test_a():\n    assert 1\n\nasync def test_b():\n    pass\n\ndef testing():\n    pass\n\ndef Test_c():\n    pass\n";
    assert!(is_there(src, &["test_a"]));
    assert!(is_there(src, &["test_b"]));
    assert!(is_there(src, &["testing"]));
    assert_eq!(find(src, &["helper"]), Found::Absent);
    assert_eq!(find(src, &["Test_c"]), Found::Absent);
    assert_eq!(find(src, &["missing"]), Found::Absent);
}

#[test]
fn a_class_that_starts_with_test_is_a_level_and_classes_nest() {
    let src = "class TestA:\n    def test_x(self):\n        pass\n\n    def helper(self):\n        pass\n\n    class TestInner:\n        def test_y(self):\n            pass\n\nclass Helper:\n    def test_z(self):\n        pass\n";
    assert!(is_there(src, &["TestA", "test_x"]));
    assert!(is_there(src, &["TestA", "TestInner", "test_y"]));
    assert_eq!(find(src, &["TestA", "helper"]), Found::Absent);
    assert_eq!(find(src, &["TestA", "test_y"]), Found::Absent);
    // A class that is not a test class by name and has no base holds no test.
    assert_eq!(find(src, &["Helper", "test_z"]), Found::Absent);
    assert_eq!(find(src, &["Missing", "test_z"]), Found::Absent);
}

#[test]
fn the_blocks_of_a_level_are_read_and_a_function_body_is_not() {
    let src = "import sys\n\nif sys.platform == 'linux':\n    def test_linux():\n        pass\nelse:\n    def test_other():\n        pass\n\ntry:\n    def test_try():\n        pass\nexcept ImportError:\n    def test_except():\n        pass\nfinally:\n    def test_finally():\n        pass\n\nwith open('f') as f:\n    def test_with():\n        pass\n\nfor i in range(3):\n    def test_for():\n        pass\n\nwhile False:\n    def test_while():\n        pass\n\nmatch x:\n    case 1:\n        def test_case():\n            pass\n\ndef outer():\n    def test_inner():\n        pass\n\nclass Plain:\n    def test_in_plain(self):\n        pass\n\nlambda: None\n";
    for name in [
        "test_linux",
        "test_other",
        "test_try",
        "test_except",
        "test_finally",
        "test_with",
        "test_for",
        "test_while",
        "test_case",
    ] {
        assert!(is_there(src, &[name]), "{name}");
    }
    assert_eq!(find(src, &["test_inner"]), Found::Absent);
    assert_eq!(find(src, &["Plain", "test_in_plain"]), Found::Absent);
}

#[test]
fn an_inline_body_and_a_one_line_header_are_read() {
    let src = "if True: pass\ndef test_a(): return 1\nclass TestB: x = 1\nclass TestC:\n    def test_c(self): pass\n";
    assert_eq!(text_of(src, &["test_a"]), "def test_a ( ) : return 1\n");
    assert_eq!(find(src, &["TestB", "test_b"]), Found::Absent);
    assert_eq!(
        text_of(src, &["TestC", "test_c"]),
        "def test_c ( self ) : pass\n"
    );
}

#[test]
fn a_fixture_is_no_test_and_other_decorators_stay_part_of_the_test() {
    let src = "import pytest\n\n@pytest.fixture\ndef test_data():\n    return 1\n\n@fixture(scope='module')\ndef test_more():\n    return 2\n\n@pytest.mark.parametrize('x', [1, 2])\n@pytest.mark.slow\ndef test_param(x):\n    assert x\n\nclass TestK:\n    @staticmethod\n    def test_s():\n        pass\n\n    @classmethod\n    def test_c(cls):\n        pass\n";
    assert_eq!(find(src, &["test_data"]), Found::Absent);
    assert_eq!(find(src, &["test_more"]), Found::Absent);
    assert_eq!(
        text_of(src, &["test_param"]),
        "@ pytest . mark . parametrize ( 'x' , [ 1 , 2 ] )\n@ pytest . mark . slow\ndef test_param ( x ) :\n\tassert x\n"
    );
    assert!(is_there(src, &["TestK", "test_s"]));
    assert!(is_there(src, &["TestK", "test_c"]));
}

#[test]
fn a_class_with_a_constructor_is_no_test_class_unless_a_trusted_base_makes_it_one() {
    let src = "import unittest\n\nclass TestPlain:\n    def __init__(self):\n        pass\n    def test_a(self):\n        pass\n\nclass TestNew:\n    def __new__(cls):\n        pass\n    def test_a(self):\n        pass\n\nclass TestCaseWith(unittest.TestCase):\n    def __init__(self, *a):\n        pass\n    def test_a(self):\n        pass\n";
    assert_eq!(find(src, &["TestPlain", "test_a"]), Found::Absent);
    assert_eq!(find(src, &["TestNew", "test_a"]), Found::Absent);
    assert!(is_there(src, &["TestCaseWith", "test_a"]));
}

#[test]
fn a_spelling_alone_is_not_trusted_as_a_test_case_the_import_must_bind_it() {
    let trusted = [
        "import unittest\nclass Cart(unittest.TestCase):\n    def test_a(self): pass\n",
        "import unittest as u\nclass Cart(u.TestCase):\n    def test_a(self): pass\n",
        "import unittest.mock\nclass Cart(unittest.IsolatedAsyncioTestCase):\n    def test_a(self): pass\n",
        "from unittest import TestCase\nclass Cart(TestCase):\n    def test_a(self): pass\n",
        "from unittest import TestCase as T\nclass Cart(T):\n    def test_a(self): pass\n",
        "from unittest import (IsolatedAsyncioTestCase)\nclass Cart(IsolatedAsyncioTestCase):\n    def test_a(self): pass\n",
        "import unittest\nif True:\n    class Cart(unittest.TestCase):\n        def test_a(self): pass\n",
    ];
    for src in trusted {
        assert!(is_there(src, &["Cart", "test_a"]), "{src}");
        // A trusted base brings no maker: what is not there is absent.
        assert_eq!(find(src, &["Cart", "test_b"]), Found::Absent, "{src}");
    }
    let untrusted = [
        "class Cart(unittest.TestCase):\n    def test_a(self): pass\n",
        "from other import TestCase\nclass Cart(TestCase):\n    def test_a(self): pass\n",
        "import unittest\nclass Cart(unittest.Other):\n    def test_a(self): pass\n",
        "from unittest import TestCase\nclass Cart(Other):\n    def test_a(self): pass\n",
    ];
    for src in untrusted {
        // Not a test class by name or by base: its methods may be collected (MayBe), and
        // a method not found cannot be told.
        assert!(is_there(src, &["Cart", "test_a"]), "{src}");
        assert!(
            matches!(find(src, &["Cart", "test_b"]), Found::CannotTell(_)),
            "{src}"
        );
    }
}

#[test]
fn a_class_with_an_untrusted_base_and_no_test_method_is_none() {
    let src = "class Cart(Base):\n    def helper(self): pass\n\nclass Plain:\n    def test_a(self): pass\n";
    assert_eq!(find(src, &["Cart", "test_a"]), Found::Absent);
    assert_eq!(find(src, &["Plain", "test_a"]), Found::Absent);
}

#[test]
fn test_false_makes_nothing_a_test_on_its_level_and_true_changes_nothing() {
    let off =
        "__test__ = False\n\ndef test_a():\n    pass\n\nclass TestK:\n    def test_b(self): pass\n";
    assert_eq!(find(off, &["test_a"]), Found::Absent);
    assert_eq!(find(off, &["TestK", "test_b"]), Found::Absent);
    let class_off = "def test_a():\n    pass\n\nclass TestK:\n    __test__ = False\n    def test_b(self): pass\n";
    assert!(is_there(class_off, &["test_a"]));
    assert_eq!(find(class_off, &["TestK", "test_b"]), Found::Absent);
    let on = "__test__ = True\n\ndef test_a():\n    pass\n";
    assert!(is_there(on, &["test_a"]));
    // Any other value may make tests or unmake them.
    let other = "__test__ = flag()\n\ndef test_a():\n    pass\n";
    assert!(is_there(other, &["test_a"]));
    let found = makers_of(other, &["test_b"]);
    assert_eq!(found.first, [maker(1, 1, "__test__ = flag ( )")]);
}

#[test]
fn twin_defs_of_a_name_are_one_test_their_texts_joined_in_the_order_of_the_file() {
    let src =
        "if A:\n    def test_a():\n        return 1\nelse:\n    def test_a():\n        return 2\n";
    assert_eq!(
        text_of(src, &["test_a"]),
        "def test_a ( ) :\n\treturn 1\n\ndef test_a ( ) :\n\treturn 2\n"
    );
}

/// A file whose last statement is the one that may make a test.
fn made_by(line: &str) -> Makers {
    makers_of(
        &format!("def test_a():\n    pass\n\n{line}\n"),
        &["test_missing"],
    )
}

#[test]
fn what_makes_a_test_is_a_maker_with_its_place_and_its_tokens_as_written() {
    // A star import.
    assert_eq!(
        made_by("from helpers import *").first,
        [maker(4, 1, "from helpers import *")]
    );
    // A name that starts like a test, bound otherwise than by `def` or `class`.
    assert_eq!(
        made_by("from helpers import test_shared").first,
        [maker(4, 1, "from helpers import test_shared")]
    );
    // The four chains of the design: each may make a test.
    assert_eq!(
        made_by("sys.modules[__name__].__dict__[\"test_x\"] = f").first,
        [maker(
            4,
            1,
            "sys . modules [ __name__ ] . __dict__ [ \"test_x\" ] = f"
        )]
    );
    assert_eq!(
        made_by("setattr(sys.modules[__name__], \"test_y\", f)").first,
        [maker(
            4,
            1,
            "setattr ( sys . modules [ __name__ ] , \"test_y\" , f )"
        )]
    );
    assert_eq!(
        made_by("globals()[\"test_z\"] = f").first,
        [maker(4, 1, "globals ( ) [ \"test_z\" ] = f")]
    );
    assert_eq!(
        made_by("vars()[n] = f").first,
        [maker(4, 1, "vars ( ) [ n ] = f")]
    );
}

#[test]
fn a_chain_is_harmless_only_when_its_first_name_is_and_none_of_its_links_is_harmful() {
    // The two harmless calls of the design, by name: the file is told, nothing may
    // make a test.
    for harmless in ["sys.path.insert(0, d)", "pytest.importorskip(\"x\")"] {
        let src = format!("{harmless}\n\ndef test_a():\n    pass\n");
        assert_eq!(find(&src, &["test_missing"]), Found::Absent, "{harmless}");
        assert!(listed(&src).makers.is_empty(), "{harmless}");
    }
    let chain = |head: &str, links: Vec<Link>| Chain {
        statement: maker(1, 1, "x"),
        head: head.to_owned(),
        links,
    };
    let attribute = |name: &str| Link::Attribute(name.to_owned());
    for head in HARMLESS {
        assert_eq!(
            chain_is_harmless(&chain(head, vec![attribute("a"), Link::Call])),
            Harmless::Yes,
            "{head}"
        );
    }
    assert_eq!(
        chain_is_harmless(&chain("other", vec![Link::Call])),
        Harmless::MayMake(maker(1, 1, "x"))
    );
    for link in HARMFUL_LINKS {
        for links in [
            vec![attribute(link)],
            vec![attribute("a"), attribute(link), Link::Call],
            vec![Link::Subscript(Subscript::Literal((*link).to_owned()))],
        ] {
            assert_eq!(
                chain_is_harmless(&chain("sys", links.clone())),
                Harmless::MayMake(maker(1, 1, "x")),
                "{link}: {links:?}"
            );
        }
        assert_eq!(
            chain_is_harmless(&chain(link, vec![Link::Call])),
            Harmless::MayMake(maker(1, 1, "x")),
            "{link}"
        );
    }
    assert_eq!(
        chain_is_harmless(&chain(
            "os",
            vec![
                attribute("environ"),
                Link::Subscript(Subscript::Literal("HOME".to_owned()))
            ]
        )),
        Harmless::Yes
    );
}

#[test]
fn a_statement_that_calls_or_stores_through_a_chain_is_looked_at_and_others_are_not() {
    // Each of these may make a test.
    for src in [
        "make_tests()",
        "a.b[c](d)",
        "a.b[c] = 1",
        "a.b += 1",
        "del a.b[c]",
        "a, b.c = 1, 2",
        "x = y = z.w = 1",
        "[register(t) for t in ts]",
        "(yield_tests())",
        "if x: register()",
    ] {
        let src = format!("def test_a():\n    pass\n\n{src}\n");
        assert!(
            matches!(find(&src, &["test_missing"]), Found::CannotTell(_)),
            "{src}"
        );
    }
    // None of these does: a call inside an expression or a body, and plain bindings.
    for src in [
        "x = make()",
        "x, y = 1, 2",
        "x: int = 3",
        "x: int",
        "pass",
        "\"a docstring\"",
        "def helper():\n    make_tests()",
        "class Helper:\n    make_tests()",
        "lambda: make_tests()",
        "for i in range(3):\n    pass",
        "import os, sys",
        "from os import path",
        "assert helper()",
        "global x",
        "print(\"x\")",
        "logging.getLogger().setLevel(1)",
        "warnings.simplefilter(\"ignore\")",
        "os.environ[\"X\"] = \"1\"",
        "sys.path = []",
    ] {
        let src = format!("def test_a():\n    pass\n\n{src}\n");
        assert_eq!(find(&src, &["test_missing"]), Found::Absent, "{src}");
    }
}

#[test]
fn a_name_that_starts_like_a_test_bound_otherwise_is_a_maker_for_what_it_may_be() {
    for (src, function) in [
        ("import test_helpers\n", true),
        ("from a import b as test_c\n", true),
        ("test_cases = []\n", true),
        ("test_a, test_b = 1, 2\n", true),
        ("[test_a, test_b] = 1, 2\n", true),
        ("test_cases += [1]\n", true),
        ("for test_i in range(3):\n    pass\n", true),
        ("with open('f') as test_f:\n    pass\n", true),
        ("try:\n    pass\nexcept E as test_e:\n    pass\n", true),
        ("if (test_w := 1):\n    pass\n", true),
        ("test_ann: int = 1\n", true),
        ("TestAlias = Base\n", false),
        ("from a import TestOther\n", false),
    ] {
        let found = find(src, &["test_missing"]);
        let class = find(src, &["TestMissing", "test_x"]);
        if function {
            assert!(matches!(found, Found::CannotTell(_)), "{src}: {found:?}");
            assert_eq!(class, Found::Absent, "{src}");
        } else {
            assert_eq!(found, Found::Absent, "{src}");
            assert!(matches!(class, Found::CannotTell(_)), "{src}: {class:?}");
        }
    }
    // Other names bind nothing a test is made of; neither does a store through a chain
    // of a name or an index inside a subscript.
    for src in [
        "contest = 1\n",
        "x[test_i] = 1\n",
        "f(test_i)\n",
        "for i in test_list:\n    pass\n",
        "x = test_y\n",
    ] {
        let found = find(src, &["test_missing"]);
        if src.starts_with("x[") || src.starts_with("f(") {
            // A chain store and a call: made by the chain rule, not by the bound name.
            assert!(matches!(found, Found::CannotTell(_)), "{src}");
        } else {
            assert_eq!(found, Found::Absent, "{src}");
        }
    }
}

#[test]
fn the_makers_show_the_first_few_and_count_the_others() {
    let calls: String = (1..=8).map(|i| format!("setup_{i}()\n")).collect();
    let src = format!("def test_a():\n    pass\n\n{calls}");
    let makers = makers_of(&src, &["test_missing"]);
    assert_eq!(makers.first.len(), SHOWN);
    assert_eq!(makers.more, 3);
    assert_eq!(makers.others(), 7);
    assert_eq!(makers.first_said(), "`setup_1 ( )` at 4:1");
    assert_eq!(makers.and_more(), " (and 7 more)");
    assert_eq!(makers.first[4], maker(8, 1, "setup_5 ( )"));
    // A text of a statement is cut to the bound with an ellipsis.
    let long = format!("call({})\n", "a, ".repeat(60));
    let cut = made_by(long.trim_end());
    let text = &cut.first[0].text;
    assert_eq!(text.chars().count(), MAKER_TEXT + 1, "{text:?}");
    assert!(text.ends_with('…'));
}

#[test]
fn a_maker_of_a_level_is_looked_at_only_where_the_test_would_be() {
    let src = "make_module_tests()\n\nclass TestA:\n    def test_a(self): pass\n\nclass TestB:\n    register()\n    def test_b(self): pass\n";
    // The module level is on the way to every test.
    assert!(matches!(
        find(src, &["TestA", "test_missing"]),
        Found::CannotTell(_)
    ));
    // `TestB`'s own call is on the way to its tests only.
    let a = makers_of(src, &["TestA", "test_missing"]);
    assert_eq!(a.first, [maker(1, 1, "make_module_tests ( )")]);
    let b = makers_of(src, &["TestB", "test_missing"]);
    assert_eq!(
        b.first,
        [
            maker(1, 1, "make_module_tests ( )"),
            maker(7, 5, "register ( )")
        ]
    );
    // A test found is there whatever may make others.
    assert!(is_there(src, &["TestB", "test_b"]));
}

#[test]
fn a_test_class_on_the_way_with_an_untrusted_base_a_decorator_or_a_metaclass_may_make_tests() {
    for (class, plain) in [
        (
            "class TestA(Base):\n    def test_a(self): pass\n",
            "class TestA ( Base )",
        ),
        (
            "@decorate\nclass TestA:\n    def test_a(self): pass\n",
            "@ decorate",
        ),
        (
            "class TestA(metaclass=Meta):\n    def test_a(self): pass\n",
            "class TestA ( metaclass = Meta )",
        ),
    ] {
        assert!(is_there(class, &["TestA", "test_a"]), "{class}");
        let makers = makers_of(class, &["TestA", "test_missing"]);
        assert_eq!(makers.first.len(), 1, "{class}");
        assert_eq!(makers.first[0].text, plain, "{class}");
    }
    // Plain classes and a keyword that is no metaclass add none.
    for class in [
        "class TestA:\n    def test_a(self): pass\n",
        "class TestA(total=False):\n    def test_a(self): pass\n",
    ] {
        assert_eq!(
            find(class, &["TestA", "test_missing"]),
            Found::Absent,
            "{class}"
        );
    }
    // A chain store in its body is on the way to its tests.
    let store = "class TestA:\n    helper.attr = 1\n    def test_a(self): pass\n";
    assert!(matches!(
        find(store, &["TestA", "test_missing"]),
        Found::CannotTell(_)
    ));
}

#[test]
fn the_listing_has_every_test_of_every_level_that_is_read_and_everything_that_may_make_more() {
    let src = "def test_a(): pass\n\nclass TestK:\n    def test_b(self): pass\n    class TestN:\n        def test_c(self): pass\n\nclass Helper:\n    def test_h(self): pass\n\nclass Maybe(Base):\n    def test_m(self): pass\n\n@pytest.fixture\ndef test_fix(): pass\n\ndef test_a(): pass\n";
    let all = listed(src);
    let mut names: Vec<Vec<&str>> = all
        .names
        .iter()
        .map(|name| name.iter().map(String::as_str).collect())
        .collect();
    names.sort();
    assert_eq!(
        names,
        vec![
            vec!["Maybe", "test_m"],
            vec!["TestK", "TestN", "test_c"],
            vec!["TestK", "test_b"],
            vec!["test_a"],
            vec!["test_a"],
        ]
    );
    // The class with a base that is not trusted may be one, and its header says so.
    assert_eq!(all.makers.first, [maker(11, 1, "class Maybe ( Base )")]);
    let none = listed("def test_a(): pass\n");
    assert!(none.makers.is_empty());
    let off = listed("__test__ = False\ndef test_a(): pass\n");
    assert!(off.names.is_empty());
}

#[test]
fn a_file_with_nothing_in_it_is_indexed() {
    for src in [
        "",
        "\n",
        "# only a comment\n",
        "\"\"\"doc\"\"\"\n",
        "pass\n",
    ] {
        let found = listed(src);
        assert!(found.names.is_empty(), "{src:?}");
        assert!(found.makers.is_empty(), "{src:?}");
    }
}

#[test]
fn a_base_of_object_adds_nothing_to_a_class() {
    let src = "class TestA(object):\n    def test_x(self):\n        pass\n\nclass Plain(object):\n    def test_y(self):\n        pass\n";
    assert!(is_there(src, &["TestA", "test_x"]));
    assert_eq!(find(src, &["TestA", "test_missing"]), Found::Absent);
    assert_eq!(find(src, &["Plain", "test_y"]), Found::Absent);
    let found = listed(src);
    assert_eq!(found.names, vec![vec!["TestA", "test_x"]]);
    assert!(found.makers.is_empty());
}

#[test]
fn the_bases_of_a_generic_class_are_read_after_its_parameters() {
    let src = "import unittest\n\nclass Box[T](unittest.TestCase):\n    def test_x(self):\n        pass\n\nclass TestBag[T](Base):\n    def test_y(self):\n        pass\n";
    assert!(is_there(src, &["Box", "test_x"]));
    assert_eq!(
        makers_of(src, &["TestBag", "test_missing"]).first,
        [maker(7, 1, "class TestBag [ T ] ( Base )")]
    );
}

#[test]
fn a_starred_target_and_a_store_through_a_chain_in_a_target_may_make_a_test() {
    for src in [
        "*test_a, b = fs\n",
        "[globals()['test_a']] = [f]\n",
        "(mod.test_a, b) = f, 1\n",
        "for mod.test_a in fs:\n    pass\n",
        "with cm() as mod.test_a:\n    pass\n",
        "with (cm() as mod.test_a):\n    pass\n",
    ] {
        assert!(
            matches!(find(src, &["test_a"]), Found::CannotTell(_)),
            "{src:?}"
        );
    }
    // A harmless chain, and a name bound plainly, stay as they were.
    for src in [
        "for x in fs:\n    pass\n",
        "with open('f') as f:\n    pass\n",
        "(sys.argv, b) = [], 1\n",
    ] {
        assert_eq!(find(src, &["test_a"]), Found::Absent, "{src:?}");
    }
}

/// The module `names` with `dots` before it.
fn module(dots: usize, names: &[&str]) -> ModuleRef {
    ModuleRef {
        dots,
        names: names.iter().map(|n| (*n).to_owned()).collect(),
    }
}

/// The first base worth reading of each class traced in `src`, in the order of the
/// file.
fn first_bases(src: &str) -> Vec<BaseRef> {
    index(src)
        .traced()
        .into_iter()
        .map(|(_, bases)| bases.into_iter().next().unwrap())
        .collect()
}

#[test]
fn the_trust_of_a_base_bound_to_unittest_is_unchanged() {
    for src in [
        "import unittest\nclass Cart(unittest.TestCase):\n    def test_a(self): pass\n",
        "import unittest as u\nclass Cart(u.TestCase):\n    def test_a(self): pass\n",
        "import unittest.mock\nclass Cart(unittest.IsolatedAsyncioTestCase):\n    def test_a(self): pass\n",
        "from unittest import TestCase\nclass Cart(TestCase):\n    def test_a(self): pass\n",
        "from unittest import TestCase as T\nclass Cart(T):\n    def test_a(self): pass\n",
        // Bound twice: the trust of a name of `unittest` does not ask how often.
        "try:\n    from unittest import TestCase\nexcept ImportError:\n    from unittest import TestCase\nclass Cart(TestCase):\n    def test_a(self): pass\n",
        "import unittest\nimport unittest\nclass Cart(unittest.TestCase):\n    def test_a(self): pass\n",
    ] {
        assert!(is_there(src, &["Cart", "test_a"]), "{src}");
        assert_eq!(find(src, &["Cart", "test_b"]), Found::Absent, "{src}");
        // A base trusted directly is not read.
        assert!(index(src).traced().is_empty(), "{src}");
    }
}

#[test]
fn a_base_refers_to_its_binding_on_the_module_level() {
    let src = "from a.b import C\nfrom a.b import E as D\nimport x.y\nimport x.y as m\nfrom p import q\nfrom .rel import R\nfrom ..up import U\n\nclass Local:\n    pass\n\nclass TestC(C):\n    def test_a(self): pass\n\nclass TestD(D):\n    def test_a(self): pass\n\nclass TestXY(x.y.K):\n    def test_a(self): pass\n\nclass TestM(m.K):\n    def test_a(self): pass\n\nclass TestQ(q.K):\n    def test_a(self): pass\n\nclass TestR(R):\n    def test_a(self): pass\n\nclass TestU(U):\n    def test_a(self): pass\n\nclass TestLocal(Local):\n    def test_a(self): pass\n";
    let there = |module: ModuleRef, name: &[&str]| BaseRef::There {
        module,
        name: name.iter().map(|n| (*n).to_owned()).collect(),
    };
    let indexed = index(src);
    let Binding::Class(local) = indexed.binding(0, "Local") else {
        panic!("Local is bound by its class");
    };
    assert_eq!(
        first_bases(src),
        vec![
            there(module(0, &["a", "b"]), &["C"]),
            there(module(0, &["a", "b"]), &["E"]),
            there(module(0, &["x", "y"]), &["K"]),
            there(module(0, &["x", "y"]), &["K"]),
            there(module(0, &["p"]), &["q", "K"]),
            there(module(1, &["rel"]), &["R"]),
            there(module(2, &["up"]), &["U"]),
            BaseRef::Here(local),
        ]
    );
    assert_eq!(
        indexed.binding(0, "D"),
        Binding::Imported {
            module: module(0, &["a", "b"]),
            name: "E".to_owned()
        }
    );
    assert_eq!(indexed.binding(0, "x"), Binding::Module(module(0, &["x"])));
    assert_eq!(
        indexed.binding(0, "m"),
        Binding::Module(module(0, &["x", "y"]))
    );
    assert_eq!(indexed.binding(0, "Nothing"), Binding::Unbound);
}

#[test]
fn a_base_that_cannot_be_traced_says_why() {
    for (src, why) in [
        (
            "class TestA(Missing):\n    def test_a(self): pass\n",
            BaseUntold::Unbound,
        ),
        (
            "Base = make()\nclass TestA(Base):\n    def test_a(self): pass\n",
            BaseUntold::NotAClass,
        ),
        (
            "from a import Base\nfrom b import Base\nclass TestA(Base):\n    def test_a(self): pass\n",
            BaseUntold::NotAClass,
        ),
        (
            "def Base():\n    pass\nclass TestA(Base):\n    def test_a(self): pass\n",
            BaseUntold::NotAClass,
        ),
        (
            "from a import Base\ndel Base\nclass TestA(Base):\n    def test_a(self): pass\n",
            BaseUntold::NotAClass,
        ),
        (
            "import m\nclass TestA(m):\n    def test_a(self): pass\n",
            BaseUntold::NotAClass,
        ),
        (
            "from helpers import *\nclass TestA(Base):\n    def test_a(self): pass\n",
            BaseUntold::Starred,
        ),
        (
            "class TestA(make()):\n    def test_a(self): pass\n",
            BaseUntold::Dynamic,
        ),
        (
            "class TestA(*bases):\n    def test_a(self): pass\n",
            BaseUntold::Dynamic,
        ),
        (
            "class Local:\n    pass\nclass TestA(Local.Inner):\n    def test_a(self): pass\n",
            BaseUntold::Dynamic,
        ),
    ] {
        assert_eq!(first_bases(src), vec![BaseRef::Untraceable(why)], "{src}");
    }
    // A name looked up in a module that binds nothing of it and imports `*`.
    assert_eq!(
        index("from helpers import *\n").name_ref(&["Base".to_owned()], ModuleKind::Module),
        BaseRef::Untraceable(BaseUntold::Starred)
    );
}

#[test]
fn a_base_bound_in_the_enclosing_class_body_is_shadowed() {
    let shadowed = vec![BaseRef::Untraceable(BaseUntold::Shadowed {
        enclosing: "TestOuter".to_owned(),
    })];
    for src in [
        "from support import Base\nclass TestOuter:\n    Base = Other\n    class TestIn(Base):\n        def test_x(self): pass\n",
        "from support import Base\nclass TestOuter:\n    if flag:\n        Base = Other\n    class TestIn(Base):\n        def test_x(self): pass\n",
        "from support import Base\nclass TestOuter:\n    def Base(self): pass\n    class TestIn(Base):\n        def test_x(self): pass\n",
    ] {
        assert_eq!(first_bases(src), shadowed, "{src}");
    }
    // Only the body just around a class is looked at, as Python looks at no other.
    let two_out = "from support import Base\nclass TestOuter:\n    Base = Other\n    class TestMiddle:\n        class TestIn(Base):\n            def test_x(self): pass\n";
    assert_eq!(
        first_bases(two_out),
        vec![BaseRef::There {
            module: module(0, &["support"]),
            name: vec!["Base".to_owned()],
        }]
    );
}

#[test]
fn a_test_case_with_no_test_name_that_binds_run_test_may_run_it() {
    let src = "from unittest import TestCase\n\n\nclass TestRun(TestCase):\n    def runTest(self):\n        assert 1 + 1 == 2\n";
    let binding = maker(5, 5, "def runTest ( self )");
    assert_eq!(
        makers_of(src, &["TestRun", "runTest"]).first,
        std::slice::from_ref(&binding)
    );
    // pytest collects nothing else there.
    assert_eq!(find(src, &["TestRun", "test_missing"]), Found::Absent);
    assert_eq!(find(src, &["TestRun", "helper"]), Found::Absent);
    // The listing names nothing, and says what may make a test.
    let all = listed(src);
    assert!(all.names.is_empty());
    assert_eq!(all.makers.first, [binding]);
    // Bound otherwise than by `def`, it is bound all the same.
    let assigned = "import unittest\n\n\nclass Run(unittest.TestCase):\n    runTest = check\n";
    let made = makers_of(assigned, &["Run", "runTest"]);
    assert_eq!((made.first[0].line, made.first[0].column), (5, 5));
    // In a nested test case, sought through the classes around it.
    let nested = "import unittest\n\n\nclass TestOuter:\n    def test_a(self):\n        pass\n\n    class Inner(unittest.TestCase):\n        def runTest(self):\n            pass\n";
    assert!(matches!(
        find(nested, &["TestOuter", "Inner", "runTest"]),
        Found::CannotTell(_)
    ));
    assert_eq!(find(nested, &["TestOuter", "runTest"]), Found::Absent);
}

#[test]
fn run_test_stays_absent_where_unittest_does_not_run_it() {
    for src in [
        // A plain class: pytest never collects `runTest` there.
        "class TestRun:\n    def runTest(self):\n        pass\n\n    def test_a(self):\n        pass\n",
        "class TestRun:\n    def runTest(self):\n        pass\n",
        // A test case with a `test*` function of its own.
        "import unittest\n\n\nclass TestRun(unittest.TestCase):\n    def runTest(self):\n        pass\n\n    def test_a(self):\n        pass\n",
        // Switched off.
        "import unittest\n\n\nclass TestRun(unittest.TestCase):\n    __test__ = False\n\n    def runTest(self):\n        pass\n",
        // A test case that binds no `runTest`.
        "import unittest\n\n\nclass TestRun(unittest.TestCase):\n    def helper(self):\n        pass\n",
    ] {
        assert_eq!(find(src, &["TestRun", "runTest"]), Found::Absent, "{src}");
        assert!(listed(src).makers.is_empty(), "{src}");
    }
    // On the module level.
    assert_eq!(
        find("def runTest():\n    pass\n", &["runTest"]),
        Found::Absent
    );
}

/// What a class's own header and level say, for [`through`]: `runTest` bound by
/// `def runTest(self):` at 5:5 when `run_test`.
fn own(trusted: bool, untrusted: bool, test_names: bool, run_test: bool) -> Own {
    Own {
        trusted,
        untrusted,
        test_names,
        run_test: run_test.then(|| maker(5, 5, "def runTest ( self )")),
    }
}

fn test_case(inherits: Inherits, switch: Switched) -> BaseVerdict {
    BaseVerdict::TestCase { inherits, switch }
}

fn plain(inherits: Inherits, switch: Switched) -> BaseVerdict {
    BaseVerdict::Plain { inherits, switch }
}

/// Bases not read to their end for `why`, no base on the way having reached a test
/// case, a base of the project among them as `why` says.
fn unread(why: BaseUntold) -> BaseVerdict {
    BaseVerdict::Unread {
        project: why.of_the_project(),
        why,
        case: false,
    }
}

/// The test functions `names`, added by name.
fn tests_of(names: &[&str]) -> Inherits {
    Inherits::Tests(NonEmptySet::from_set(names.iter().map(|n| (*n).to_owned()).collect()).unwrap())
}

const AS_TODAY: Switched = Switched::AsToday;
const OFF: Switched = Switched::Off;
const MAY_SET: Switched = Switched::Untold(SwitchUntold::MaySet);
const MIXED: Switched = Switched::Untold(SwitchUntold::Mixed);

const TRUSTED: Without = Without::TestClass(TestWhy::Trusted);
const NAMED: Without = Without::TestClass(TestWhy::Named);
const CASE: TestWhy = TestWhy::CaseThroughBases;

/// What [`through`] tells: entered as `entered`, its header kept as `header`, its
/// `runTest` run from `run_test`.
fn told<'l>(
    entered: Entered,
    header: Header<'l>,
    run_test: Option<RunTestFrom<'l>>,
) -> Through<'l> {
    Through {
        entered,
        header,
        run_test,
        taken: None,
    }
}

/// A class entered as `entered` that takes `taken` from its bases, nothing kept, no
/// `runTest` run.
fn takes<'l>(entered: Entered, taken: &'l BaseVerdict) -> Through<'l> {
    let (BaseVerdict::TestCase {
        inherits: Inherits::Tests(names),
        ..
    }
    | BaseVerdict::Plain {
        inherits: Inherits::Tests(names),
        ..
    }) = taken
    else {
        panic!("{taken:?} adds no test by name");
    };
    Through {
        entered,
        header: Header::None,
        run_test: None,
        taken: Some(names),
    }
}

/// A class read as a test class (or one that may be) whose bases leave it so, nothing
/// kept, nothing run.
fn settled<'l>(entered: Entered) -> Through<'l> {
    told(entered, Header::None, None)
}

#[test]
fn through_runs_run_test_only_in_a_test_case_with_no_test_name() {
    let binding = || RunTestFrom::Own(maker(5, 5, "def runTest ( self )"));
    let trusted = Entered::Yes(TestWhy::Trusted);
    let named = Entered::Yes(TestWhy::Named);
    // No base read: a trusted base of its own makes it a test case.
    assert_eq!(
        through(None, TRUSTED, &own(true, false, false, true)),
        told(trusted, Header::None, Some(binding()))
    );
    for (without, no_run, header, what) in [
        (
            TRUSTED,
            own(true, false, true, true),
            Header::None,
            "a test name of its own",
        ),
        (
            NAMED,
            own(false, false, false, true),
            Header::None,
            "no trusted base: a plain class",
        ),
        (
            TRUSTED,
            own(true, true, false, true),
            Header::Kept,
            "a base not read keeps the header",
        ),
        (
            TRUSTED,
            own(true, false, false, false),
            Header::None,
            "no runTest bound",
        ),
    ] {
        // No base read: what it is without them.
        let entered = if without == TRUSTED { trusted } else { named };
        assert_eq!(
            through(None, without, &no_run),
            told(entered, header, None),
            "{what}"
        );
    }

    // Bases that reach a test case: a unittest test case.
    let case = Entered::Yes(CASE);
    let takes = test_case(Inherits::RunTest, AS_TODAY);
    assert_eq!(
        through(Some(&takes), NAMED, &own(false, true, false, false)),
        told(case, Header::None, Some(RunTestFrom::Bases(&takes)))
    );
    // Its own binding is the one Python finds first.
    assert_eq!(
        through(Some(&takes), NAMED, &own(false, true, false, true)),
        told(case, Header::None, Some(binding()))
    );
    assert_eq!(
        through(Some(&takes), NAMED, &own(false, true, true, false)),
        settled(case)
    );
    assert_eq!(
        through(Some(&takes), Without::MayBe, &own(false, true, true, false)),
        settled(case)
    );
    let adds_nothing = test_case(Inherits::Nothing, AS_TODAY);
    assert_eq!(
        through(Some(&adds_nothing), NAMED, &own(false, true, false, true)),
        told(case, Header::None, Some(binding()))
    );
    assert_eq!(
        through(Some(&adds_nothing), NAMED, &own(false, true, false, false)),
        settled(case)
    );

    // Bases that reach none: only a trusted base of its own makes it a test case.
    let plain_takes = plain(Inherits::RunTest, AS_TODAY);
    assert_eq!(
        through(Some(&plain_takes), NAMED, &own(false, true, false, false)),
        settled(named)
    );
    assert_eq!(
        through(Some(&plain_takes), TRUSTED, &own(true, true, false, false)),
        told(
            trusted,
            Header::None,
            Some(RunTestFrom::Bases(&plain_takes))
        )
    );
    let plain_nothing = plain(Inherits::Nothing, AS_TODAY);
    assert_eq!(
        through(Some(&plain_nothing), NAMED, &own(false, true, false, true)),
        settled(named)
    );
    assert_eq!(
        through(Some(&plain_nothing), TRUSTED, &own(true, true, false, true)),
        told(trusted, Header::None, Some(binding()))
    );

    // A name bound by an import, read to a test case of the project that binds
    // `runTest` (#280): nothing of its own, and the bases' `runTest` keeps it from
    // settling.
    assert_eq!(
        through(Some(&takes), NAMED, &Own::default()),
        told(case, Header::None, Some(RunTestFrom::Bases(&takes)))
    );
}

#[test]
fn the_header_is_kept_only_for_a_base_that_is_not_trusted() {
    // A test class whose bases are all trusted keeps no header, whatever the verdict
    // given: a name not found through it stays absent.
    let adds = test_case(Inherits::MayAdd, AS_TODAY);
    let untold = test_case(Inherits::Nothing, MAY_SET);
    for (verdict, entered) in [
        (None, Entered::Yes(TestWhy::Trusted)),
        (Some(&adds), Entered::Yes(TestWhy::Trusted)),
        (Some(&untold), Entered::Untold),
    ] {
        let through = through(verdict, TRUSTED, &own(true, false, true, false));
        assert_eq!(through.header, Header::None, "{verdict:?}");
        assert_eq!(through.entered, entered, "{verdict:?}");
        assert_eq!(through.run_test, None, "{verdict:?}");
    }
    // A base not trusted keeps it.
    assert_eq!(
        through(Some(&adds), TRUSTED, &own(true, true, true, false)).header,
        Header::Bases(&adds)
    );
    assert_eq!(
        through(None, NAMED, &own(false, true, true, false)).header,
        Header::Kept
    );
}

/// Every verdict a base may come to, for the tables of [`through`].
fn every_verdict() -> Vec<BaseVerdict> {
    let mut all = Vec::new();
    for inherits in [
        Inherits::Nothing,
        Inherits::RunTest,
        tests_of(&["test_more"]),
        Inherits::MayAdd,
    ] {
        for switch in [AS_TODAY, OFF, MAY_SET, MIXED] {
            all.push(test_case(inherits.clone(), switch));
            all.push(plain(inherits.clone(), switch));
            all.push(BaseVerdict::Outside {
                inherits: inherits.clone(),
                switch,
            });
        }
    }
    all.push(unread(BaseUntold::Unbound));
    all.push(unread(BaseUntold::Unsettled));
    all.push(BaseVerdict::Unread {
        why: BaseUntold::Unbound,
        project: false,
        case: true,
    });
    all
}

#[test]
fn a_class_with_a_constructor_is_entered_for_its_functions_only_when_its_bases_reach_a_test_case() {
    let binding = || RunTestFrom::Own(maker(5, 5, "def runTest ( self )"));
    let case = Entered::Yes(CASE);
    let constructor = Through::out(NotTestWhy::Constructor);
    // Bases not read: no test class, nothing kept.
    for says in [
        own(false, true, true, false),
        own(false, true, false, true),
        own(false, false, true, false),
    ] {
        assert_eq!(
            through(None, Without::Constructed, &says),
            constructor,
            "{says:?}"
        );
    }
    for verdict in every_verdict() {
        for says in [
            own(false, true, true, false),
            own(false, true, false, false),
            own(false, true, false, true),
        ] {
            let got = through(Some(&verdict), Without::Constructed, &says);
            let not_told = told(Entered::Untold, Header::Bases(&verdict), None);
            let expected = match &verdict {
                BaseVerdict::Unread { .. } => not_told,
                BaseVerdict::TestCase {
                    switch: Switched::Off,
                    ..
                }
                | BaseVerdict::Plain {
                    switch: Switched::Off,
                    ..
                }
                | BaseVerdict::Outside {
                    switch: Switched::Off,
                    ..
                } => Through::out(NotTestWhy::SwitchedOffByBases),
                BaseVerdict::TestCase {
                    switch: Switched::Untold(_),
                    ..
                }
                | BaseVerdict::Plain {
                    switch: Switched::Untold(_),
                    ..
                }
                | BaseVerdict::Outside { .. } => not_told,
                BaseVerdict::Plain { .. } => Through::out(NotTestWhy::Constructor),
                BaseVerdict::TestCase {
                    inherits: Inherits::MayAdd,
                    ..
                } => told(case, Header::Bases(&verdict), None),
                // Test functions taken by name: unittest runs no `runTest`.
                BaseVerdict::TestCase {
                    inherits: Inherits::Tests(_),
                    ..
                } => takes(case, &verdict),
                // No test name of its own: unittest runs its `runTest`, its own first.
                BaseVerdict::TestCase { .. } if !says.test_names && says.run_test.is_some() => {
                    told(case, Header::None, Some(binding()))
                }
                BaseVerdict::TestCase {
                    inherits: Inherits::RunTest,
                    ..
                } if !says.test_names => {
                    told(case, Header::None, Some(RunTestFrom::Bases(&verdict)))
                }
                BaseVerdict::TestCase { .. } => settled(case),
            };
            assert_eq!(got, expected, "{verdict:?} {says:?}");
        }
    }
}

#[test]
fn a_class_with_no_constructor_is_read_by_its_bases_as_before() {
    // Row S, and row X with no base but `object`: no verdict changes them, whatever it
    // is.
    for verdict in every_verdict() {
        let says = own(false, true, true, false);
        assert_eq!(
            through(Some(&verdict), Without::Off, &says),
            Through::out(NotTestWhy::SwitchedOff)
        );
        assert_eq!(
            through(Some(&verdict), Without::NoName, &says),
            Through::out(NotTestWhy::Name)
        );
    }
    // Row M: may be one, and a unittest test case whenever its bases reach a test case:
    // it takes the test functions they add by name, and keeps its header where they may
    // add.
    let may_be = Entered::MayBe;
    let case = Entered::Yes(CASE);
    for verdict in every_verdict() {
        let says = own(false, true, true, false);
        let got = through(Some(&verdict), Without::MayBe, &says);
        let expected = match &verdict {
            BaseVerdict::TestCase {
                inherits: Inherits::Tests(_),
                switch: Switched::AsToday,
            } => takes(case, &verdict),
            BaseVerdict::Unread { .. }
            | BaseVerdict::TestCase {
                switch: Switched::Untold(_),
                ..
            }
            | BaseVerdict::Plain {
                switch: Switched::Untold(_),
                ..
            }
            | BaseVerdict::Outside {
                switch: Switched::Untold(_),
                ..
            } => told(Entered::Untold, Header::Bases(&verdict), None),
            BaseVerdict::TestCase {
                switch: Switched::Off,
                ..
            }
            | BaseVerdict::Plain {
                switch: Switched::Off,
                ..
            }
            | BaseVerdict::Outside {
                switch: Switched::Off,
                ..
            } => Through::out(NotTestWhy::SwitchedOffByBases),
            BaseVerdict::TestCase {
                inherits: Inherits::Nothing | Inherits::RunTest,
                ..
            } => settled(case),
            BaseVerdict::TestCase { .. } => told(case, Header::Bases(&verdict), None),
            BaseVerdict::Plain { .. } | BaseVerdict::Outside { .. } => {
                told(may_be, Header::Bases(&verdict), None)
            }
        };
        assert_eq!(got, expected, "{verdict:?}");
    }
    // Row M with no `test*` name of its own and a `runTest`: it stays one that may be.
    let takes = test_case(Inherits::RunTest, AS_TODAY);
    assert_eq!(
        through(
            Some(&takes),
            Without::MayBe,
            &own(false, true, false, false)
        ),
        told(may_be, Header::None, Some(RunTestFrom::Bases(&takes)))
    );
}

#[test]
fn only_a_class_entered_for_its_functions_only_enters_no_class() {
    // A unittest test case, by a trusted base of its own or by bases that reach one,
    // enters no class; a class of the plain collector, or one that may be, does.
    for (role, enters) in [
        (ClassRole::Test(TestWhy::Trusted), false),
        (ClassRole::Test(TestWhy::Named), true),
        (ClassRole::Test(CASE), false),
        (ClassRole::MayBe(MayBeWhy::UntrustedBase), true),
    ] {
        assert_eq!(role.enters_classes(), enters, "{role:?}");
    }
    // What the reading of the bases goes into follows the same rule.
    for (without, reads, descends) in [
        (Without::Off, false, false),
        (TRUSTED, true, false),
        (NAMED, true, true),
        (Without::Constructed, true, false),
        (Without::MayBe, true, true),
        // Row X: read in the second stage, entered for its own functions only.
        (Without::Unnamed, false, false),
        (Without::NoName, false, false),
    ] {
        assert_eq!(without.reads_bases(), reads, "{without:?}");
        assert_eq!(without.descends(), descends, "{without:?}");
    }
}

/// Each arm of [`through`] for row X (`Without::Unnamed`), read before the switch: every
/// verdict, with and without a `runTest` of its own.
#[test]
fn a_class_of_row_x_is_a_test_case_only_where_its_bases_reach_one() {
    let case = Entered::Yes(CASE);
    let name = || Through::out(NotTestWhy::Name);
    assert_eq!(
        through(None, Without::Unnamed, &own(false, true, false, false)),
        name()
    );
    for verdict in every_verdict() {
        for says in [
            own(false, true, false, false),
            own(false, true, false, true),
        ] {
            let got = through(Some(&verdict), Without::Unnamed, &says);
            let expected = match &verdict {
                // Neither a base of the project unread nor a test case reached: out.
                BaseVerdict::Unread {
                    project: false,
                    case: false,
                    ..
                } => name(),
                BaseVerdict::Unread { .. } => told(Entered::Untold, Header::Bases(&verdict), None),
                // Plain or outside, whatever they add or the switch: out (A8, A9).
                BaseVerdict::Plain { .. } | BaseVerdict::Outside { .. } => name(),
                BaseVerdict::TestCase {
                    switch: Switched::Off,
                    ..
                } => Through::out(NotTestWhy::SwitchedOffByBases),
                BaseVerdict::TestCase {
                    switch: Switched::Untold(_),
                    ..
                } => told(Entered::Untold, Header::Bases(&verdict), None),
                BaseVerdict::TestCase {
                    inherits: Inherits::Tests(_),
                    ..
                } => takes(case, &verdict),
                BaseVerdict::TestCase {
                    inherits: Inherits::MayAdd,
                    ..
                } => told(case, Header::Bases(&verdict), None),
                BaseVerdict::TestCase { .. } if says.run_test.is_some() => told(
                    case,
                    Header::None,
                    Some(RunTestFrom::Own(maker(5, 5, "def runTest ( self )"))),
                ),
                BaseVerdict::TestCase {
                    inherits: Inherits::RunTest,
                    ..
                } => told(case, Header::None, Some(RunTestFrom::Bases(&verdict))),
                BaseVerdict::TestCase { .. } => settled(case),
            };
            assert_eq!(got, expected, "{verdict:?} {says:?}");
        }
    }
}

#[test]
fn a_level_defines_a_name_by_tests_alone_or_otherwise() {
    let body_of = |src: &str| {
        let indexed = index(src);
        let Binding::Class(at) = indexed.binding(0, "Base") else {
            panic!("Base is bound by its class: {src}");
        };
        let Some(UnitKind::Class { body, .. }) = indexed.class_unit(at).map(|u| u.kind.clone())
        else {
            panic!("Base has a body: {src}");
        };
        (indexed, body)
    };
    let (indexed, body) = body_of("class Base:\n    def test_more(self):\n        pass\n");
    assert!(
        matches!(indexed.defines(body, "test_more"), Defines::Tests(spans) if spans.len() == 1)
    );
    assert_eq!(indexed.defines(body, "test_other"), Defines::Nothing);
    let (indexed, body) = body_of(
        "class Base:\n    if FLAG:\n        def test_more(self):\n            pass\n    else:\n        def test_more(self):\n            pass\n",
    );
    assert!(
        matches!(indexed.defines(body, "test_more"), Defines::Tests(spans) if spans.len() == 2)
    );
    for src in [
        "class Base:\n    test_more = None\n",
        "class Base:\n    def test_more(self):\n        pass\n\n    test_more = None\n",
        "class Base:\n    @pytest.fixture\n    def test_more(self):\n        pass\n",
    ] {
        let (indexed, body) = body_of(src);
        assert_eq!(
            indexed.defines(body, "test_more"),
            Defines::Otherwise,
            "{src}"
        );
    }
}

/// A class whose bases add test functions by name takes them only where it is a
/// unittest test case: a trusted base of its own, or bases that reach one (rows D, N1,
/// C, M); a class of row N1 on plain bases keeps its header a maker, as before (B6).
#[test]
fn a_class_takes_tests_by_name_only_where_it_is_a_test_case() {
    let case_adds = test_case(tests_of(&["test_more"]), AS_TODAY);
    let plain_adds = plain(tests_of(&["test_more"]), AS_TODAY);
    let trusted = Entered::Yes(TestWhy::Trusted);
    let named = Entered::Yes(TestWhy::Named);
    // D: a trusted base of its own.
    assert_eq!(
        through(Some(&case_adds), TRUSTED, &own(true, true, true, false)),
        takes(trusted, &case_adds)
    );
    assert_eq!(
        through(Some(&plain_adds), TRUSTED, &own(true, true, true, true)),
        takes(trusted, &plain_adds)
    );
    // N1 and C on a test case: a unittest test case.
    assert_eq!(
        through(Some(&case_adds), NAMED, &own(false, true, false, true)),
        takes(Entered::Yes(CASE), &case_adds)
    );
    assert_eq!(
        through(
            Some(&case_adds),
            Without::Constructed,
            &own(false, true, true, false)
        ),
        takes(Entered::Yes(CASE), &case_adds)
    );
    // N1 on a plain base: pytest's plain collector, not read.
    assert_eq!(
        through(Some(&plain_adds), NAMED, &own(false, true, true, false)),
        told(named, Header::Bases(&plain_adds), None)
    );
    // C on a plain base: out.
    assert_eq!(
        through(
            Some(&plain_adds),
            Without::Constructed,
            &own(false, true, true, false)
        ),
        Through::out(NotTestWhy::Constructor)
    );
}

/// What the segments come to in `src`, given `lineages`.
fn find_with(src: &str, segments: &[&str], lineages: &Lineages) -> Found {
    let (function, classes) = segments.split_last().unwrap();
    index(src).find(
        &Wanted {
            classes: classes.iter().map(|c| Ident::new(c).unwrap()).collect(),
            function: Ident::new(function).unwrap(),
        },
        lineages,
    )
}

/// `support.Base`, read as a base to `verdict`.
fn support_base(verdict: BaseVerdict) -> Lineages {
    Lineages::of_one_base(module(0, &["support"]), "Base", verdict)
}

/// A class whose name does not say, built on a base imported under a name that
/// starts with `Test` (#280).
const RUN_APP: &str = "from support import Base as TestBase\n\n\nclass RunAppTest(TestBase):\n    def test_a(self):\n        pass\n";

#[test]
fn an_import_of_a_test_name_goes_only_when_the_base_it_binds_settles() {
    let import = maker(1, 1, "from support import Base as TestBase");
    let header = maker(4, 1, "class RunAppTest ( TestBase )");
    let sought = ["RunAppTest", "test_missing"];
    // With no base read, the reason and the count are those of before.
    let today = makers_of(RUN_APP, &sought);
    assert_eq!(today.first, [import.clone(), header.clone()]);
    assert_eq!(today.others(), 1);
    assert_eq!(
        listed(RUN_APP).makers.first,
        [import.clone(), header.clone()]
    );

    // A test case or a plain class that adds nothing, or one whose `__test__` certainly
    // comes to `False`, under which pytest collects nothing (#290): the import goes.
    for settles in [
        test_case(Inherits::Nothing, AS_TODAY),
        plain(Inherits::Nothing, AS_TODAY),
        plain(Inherits::RunTest, AS_TODAY),
        test_case(Inherits::Nothing, OFF),
        plain(Inherits::Nothing, OFF),
        test_case(Inherits::RunTest, OFF),
        test_case(Inherits::MayAdd, OFF),
        // A test case that adds a test function by name: pytest collects it under the
        // name imported, which names it (#449).
        test_case(tests_of(&["test_more"]), AS_TODAY),
    ] {
        let lineages = support_base(settles.clone());
        let Found::CannotTell(made) = find_with(RUN_APP, &sought, &lineages) else {
            panic!("{settles:?}: the header of the class is not read here");
        };
        assert_eq!(made.first, std::slice::from_ref(&header), "{settles:?}");
        assert_eq!(
            index(RUN_APP).tests(&lineages).makers.first,
            std::slice::from_ref(&header),
            "{settles:?}"
        );
    }
    // A base that may add a test, whose `__test__` cannot be told, that cannot be told,
    // or whose `runTest` unittest runs under the name imported: the import stays.
    for keeps in [
        test_case(Inherits::RunTest, AS_TODAY),
        test_case(Inherits::MayAdd, AS_TODAY),
        plain(Inherits::MayAdd, AS_TODAY),
        test_case(Inherits::Nothing, MAY_SET),
        plain(Inherits::Nothing, MIXED),
        BaseVerdict::Outside {
            inherits: Inherits::MayAdd,
            switch: AS_TODAY,
        },
        BaseVerdict::Outside {
            inherits: Inherits::MayAdd,
            switch: MAY_SET,
        },
        unread(BaseUntold::Unbound),
        // A plain class that adds a test function by name: pytest's plain collector,
        // which is not read, collects it under the name.
        plain(tests_of(&["test_more"]), AS_TODAY),
    ] {
        let lineages = support_base(keeps.clone());
        assert_eq!(
            makers_of_with(RUN_APP, &sought, &lineages).first,
            [import.clone(), header.clone()],
            "{keeps:?}"
        );
    }
    // Matched by the module and the name, not by what else was read.
    let other = Lineages::of_one_base(
        module(0, &["support"]),
        "Other",
        test_case(Inherits::Nothing, AS_TODAY),
    );
    assert_eq!(
        makers_of_with(RUN_APP, &sought, &other).first,
        [import.clone(), header.clone()]
    );
    // Bound twice by imports, both go where neither binding gives a test under the name,
    // and both stay where one does (#449).
    let twice = format!("from support import Base as TestBase\n{RUN_APP}");
    let settled = support_base(test_case(Inherits::Nothing, AS_TODAY));
    // The header of the class alone, a line further down.
    assert_eq!(
        makers_of_with(&twice, &sought, &settled).first,
        [maker(5, 1, "class RunAppTest ( TestBase )")]
    );
    let runs = support_base(test_case(Inherits::RunTest, AS_TODAY));
    assert_eq!(makers_of_with(&twice, &sought, &runs).first.len(), 3);

    // Whether a class is a test class does not change with the import line.
    let bare = "from support import Base\n\n\nclass RunAppTest(Base):\n    def test_a(self):\n        pass\n";
    for src in [RUN_APP, bare] {
        let indexed = index(src);
        let Binding::Class(at) = indexed.binding(0, "RunAppTest") else {
            panic!("RunAppTest is bound by its class");
        };
        assert!(indexed.is_test_class(at), "{src}");
    }
}

fn makers_of_with(src: &str, segments: &[&str], lineages: &Lineages) -> Makers {
    match find_with(src, segments, lineages) {
        Found::CannotTell(makers) => makers,
        other => panic!("{segments:?}: {other:?}"),
    }
}

#[test]
fn a_kept_import_keeps_its_place_among_the_makers() {
    let src = "f()\nfrom support import Base as TestBase\nfrom support import Other as TestOther\ng()\n\n\nclass RunAppTest(TestBase):\n    def test_a(self):\n        pass\n";
    let sought = ["RunAppTest", "test_missing"];
    let call_f = maker(1, 1, "f ( )");
    let base = maker(2, 1, "from support import Base as TestBase");
    let other = maker(3, 1, "from support import Other as TestOther");
    let call_g = maker(4, 1, "g ( )");
    let header = maker(7, 1, "class RunAppTest ( TestBase )");
    assert_eq!(
        makers_of(src, &sought).first,
        [
            call_f.clone(),
            call_g.clone(),
            base,
            other.clone(),
            header.clone()
        ]
    );
    let settled = support_base(test_case(Inherits::Nothing, AS_TODAY));
    let made = makers_of_with(src, &sought, &settled);
    assert_eq!(made.first, [call_f, call_g, other, header]);
    assert_eq!(made.and_more(), " (and 3 more)");
}

/// What `L::test_total`, `L::test_missing`, `L::runTest` and `L::Inner::x` come to in
/// `src`, whose module level imports `support.Base` as `L`, given `lineages`; whether the
/// file is listed whole; and the names it lists.
fn read_as_class(
    src: &str,
    local: &str,
    lineages: &Lineages,
) -> ([&'static str; 4], bool, Vec<Vec<String>>) {
    let words = [
        vec![local, "test_total"],
        vec![local, "test_missing"],
        vec![local, "runTest"],
        vec![local, "Inner", "x"],
    ]
    .map(|segments| kind_of(&find_with(src, &segments, lineages)));
    let listed = index(src).tests(lineages);
    (words, listed.makers.is_empty(), listed.names)
}

#[test]
fn an_import_of_the_module_level_is_read_as_the_class_of_its_one_base() {
    let adds = || test_case(tests_of(&["test_total"]), AS_TODAY);
    let (taken, absent, unknown) = ("taken", "absent", "cannot tell");
    // (what `support.Base` came to, none when not read; the answers under another name
    // and whether its file is whole; the same under a name that starts with `Test`)
    type RowE = (
        Option<BaseVerdict>,
        [&'static str; 4],
        bool,
        [&'static str; 4],
        bool,
    );
    let rows: Vec<RowE> = vec![
        // E1: a test case that adds `test_total`.
        (
            Some(adds()),
            [taken, absent, absent, absent],
            true,
            [taken, absent, absent, absent],
            true,
        ),
        // E2: a test case that adds nothing.
        (
            Some(test_case(Inherits::Nothing, AS_TODAY)),
            [absent; 4],
            true,
            [absent; 4],
            true,
        ),
        // E3: a test case that binds `runTest` alone.
        (
            Some(test_case(Inherits::RunTest, AS_TODAY)),
            [absent, absent, unknown, absent],
            false,
            [unknown; 4],
            false,
        ),
        // E4: a test case that may add.
        (
            Some(test_case(Inherits::MayAdd, AS_TODAY)),
            [unknown; 4],
            false,
            [unknown; 4],
            false,
        ),
        // E5: `__test__` certainly `False`.
        (
            Some(test_case(tests_of(&["test_total"]), OFF)),
            [absent; 4],
            true,
            [absent; 4],
            true,
        ),
        // E6: `__test__` cannot be told.
        (
            Some(test_case(tests_of(&["test_total"]), MAY_SET)),
            [unknown; 4],
            false,
            [unknown; 4],
            false,
        ),
        // E7: a plain class, that adds nothing or adds `test_total` (#280: a `Test` name
        // stays where pytest's plain collector, not read, collects it).
        (
            Some(plain(Inherits::Nothing, AS_TODAY)),
            [absent; 4],
            true,
            [absent; 4],
            true,
        ),
        (
            Some(plain(tests_of(&["test_total"]), AS_TODAY)),
            [absent; 4],
            true,
            [unknown; 4],
            false,
        ),
        // E8: a class of a module that is no file of the project.
        (
            Some(BaseVerdict::Outside {
                inherits: Inherits::MayAdd,
                switch: AS_TODAY,
            }),
            [absent; 4],
            true,
            [unknown; 4],
            false,
        ),
        // E9: a base of the project not read to its end; a base that reached a test case
        // beside a name not followed.
        (
            Some(unread(BaseUntold::Starred)),
            [unknown; 4],
            false,
            [unknown; 4],
            false,
        ),
        (
            Some(BaseVerdict::Unread {
                why: BaseUntold::Unbound,
                project: false,
                case: true,
            }),
            [unknown; 4],
            false,
            [unknown; 4],
            false,
        ),
        // E10: a name not followed, and nothing on the way reached a test case.
        (
            Some(unread(BaseUntold::NotAClass)),
            [absent; 4],
            true,
            [unknown; 4],
            false,
        ),
        // Not read: as before.
        (None, [absent; 4], true, [unknown; 4], false),
    ];
    for (verdict, other_words, other_whole, test_words, test_whole) in rows {
        let lineages = verdict.clone().map_or_else(Lineages::default, support_base);
        for (local, words, whole) in [
            ("Orders", other_words, other_whole),
            ("TestOrders", test_words, test_whole),
        ] {
            let src =
                format!("from support import Base as {local}\n\n\ndef test_alone():\n    pass\n");
            let (got, got_whole, names) = read_as_class(&src, local, &lineages);
            assert_eq!(got, words, "{verdict:?}: {local}");
            assert_eq!(got_whole, whole, "{verdict:?}: {local}");
            // A listing whole lists the test taken exactly where it is taken.
            if whole {
                let mut expected = vec![vec!["test_alone".to_owned()]];
                if words[0] == taken {
                    expected.push(vec![local.to_owned(), "test_total".to_owned()]);
                }
                assert_eq!(names, expected, "{verdict:?}: {local}");
            }
        }
    }
    // Taken from the import: the module and the name it imports.
    assert_eq!(
        find_with(
            "from support import Base as Orders\n",
            &["Orders", "test_total"],
            &support_base(adds()),
        ),
        Found::Taken(Taken {
            from: TakenFrom::Import {
                within: None,
                module: module(0, &["support"]),
                name: "Base".to_owned(),
            },
            function: "test_total".to_owned(),
        })
    );
}

#[test]
fn which_imports_are_read_as_classes_and_where() {
    let src = "from __future__ import annotations\nfrom unittest import TestCase\nfrom unittest import mock\nfrom support import Base\nfrom support import Base as Again\nfrom other import One\nfrom other import One\nfrom .rel import Two\nimport plain\nfrom star import *\nif FLAG:\n    from cond import Three\n\n\nclass Holder:\n    from inner import Four\n";
    assert_eq!(
        index(src).imports_traced(),
        [
            (module(0, &["unittest"]), "mock".to_owned()),
            (module(0, &["support"]), "Base".to_owned()),
            (module(0, &["other"]), "One".to_owned()),
            (module(1, &["rel"]), "Two".to_owned()),
            (module(0, &["cond"]), "Three".to_owned()),
        ]
    );
    // The third stage reads the module level alone; `Holder`, no test class, is
    // entered for nothing, so its body is read in no stage.
    assert!(index(src).class_imports_traced().is_empty());
    // The bodies of the classes entered for their classes, at any depth, in the
    // fourth stage: each name once, none the module level reads; not the body of a
    // class that is no test class, nor of a unittest test case.
    let bodies = "import unittest\nfrom support import Base\n\n\nclass TestHolder:\n    from support import Base\n    from inner import Four\n    from inner import Four as Again\n\n    class TestInner:\n        from deep import Five\n\n\nclass Plain:\n    from plain import Six\n\n\nclass TestCaseHolder(unittest.TestCase):\n    from case import Seven\n";
    assert_eq!(
        index(bodies).imports_traced(),
        [(module(0, &["support"]), "Base".to_owned())]
    );
    assert_eq!(
        index(bodies).class_imports_traced(),
        [
            (module(0, &["inner"]), "Four".to_owned()),
            (module(0, &["deep"]), "Five".to_owned()),
        ]
    );
    let adds = support_base(test_case(tests_of(&["test_total"]), AS_TODAY));
    let word = |src: &str, segments: &[&str]| kind_of(&find_with(src, segments, &adds));
    // In the body of a class that is no test class, or under a module level switched
    // off: not read. `Holder` is entered for nothing, whatever its body binds.
    assert_eq!(
        word(
            "class Holder:\n    from support import Base\n",
            &["Holder", "Base", "test_total"]
        ),
        "absent"
    );
    // In the body of a class entered for its classes: read as on the module level, a
    // test taken from it with the class whose body binds it, and listed.
    let holder = "class TestHolder:\n    from support import Base\n";
    let Binding::Class(at) = index(holder).binding(0, "TestHolder") else {
        panic!("TestHolder is bound by its class");
    };
    assert_eq!(
        find_with(holder, &["TestHolder", "Base", "test_total"], &adds),
        Found::Taken(Taken {
            from: TakenFrom::Import {
                within: Some(at),
                module: module(0, &["support"]),
                name: "Base".to_owned(),
            },
            function: "test_total".to_owned(),
        })
    );
    assert_eq!(
        word(holder, &["TestHolder", "Base", "test_missing"]),
        "absent"
    );
    let listed = index(holder).tests(&adds);
    assert_eq!(
        listed.names,
        [vec![
            "TestHolder".to_owned(),
            "Base".to_owned(),
            "test_total".to_owned()
        ]]
    );
    assert!(listed.makers.is_empty(), "{:?}", listed.makers);
    assert_eq!(
        word(
            "__test__ = False\nfrom support import Base\n",
            &["Base", "test_total"]
        ),
        "absent"
    );
    // A star import stays what may make a test.
    assert_eq!(
        word("from support import *\n", &["Base", "test_total"]),
        "cannot tell"
    );
    // A name that starts like a test function: taken, and its binding counted once
    // among what may make a test, as the statement it is.
    let named = "from support import Base as test_cases\n";
    assert_eq!(word(named, &["test_cases", "test_total"]), "taken");
    let listed = index(named).tests(&adds);
    assert_eq!(
        listed.names,
        [vec!["test_cases".to_owned(), "test_total".to_owned()]]
    );
    assert_eq!(
        listed.makers.first,
        [maker(1, 1, "from support import Base as test_cases")]
    );
    assert_eq!(listed.makers.others(), 0);
    // Under such a name, bases that may add keep the import for a class sought in it.
    let may_add = support_base(test_case(Inherits::MayAdd, AS_TODAY));
    assert_eq!(
        kind_of(&find_with(named, &["test_cases", "test_total"], &may_add)),
        "cannot tell"
    );
}

/// What `segments` come to in `src` given that `support.Base` came to `verdict`, and
/// whether `src` is listed whole, with the names it lists.
fn in_body(
    src: &str,
    segments: &[&str],
    verdict: BaseVerdict,
) -> (&'static str, bool, Vec<Vec<String>>) {
    let lineages = support_base(verdict);
    let listed = index(src).tests(&lineages);
    (
        kind_of(&find_with(src, segments, &lineages)),
        listed.makers.is_empty(),
        listed.names,
    )
}

fn names(names: &[&[&str]]) -> Vec<Vec<String>> {
    names
        .iter()
        .map(|name| name.iter().map(|s| (*s).to_owned()).collect())
        .collect()
}

#[test]
fn an_import_in_the_body_of_a_class_entered_for_its_classes_is_read_as_on_the_module_level() {
    let adds = || test_case(tests_of(&["test_total"]), AS_TODAY);
    let sought = ["TestHolder", "Base", "test_total"];
    let holder = "class TestHolder:\n    from support import Base\n";
    // A class it binds that keeps its header (bases that may add, a switch that cannot
    // be told, a module not read to its end): cannot tell, by the import, the file a
    // part.
    for verdict in [
        test_case(Inherits::MayAdd, AS_TODAY),
        test_case(tests_of(&["test_total"]), MAY_SET),
        unread(BaseUntold::Starred),
    ] {
        let (word, whole, _) = in_body(holder, &sought, verdict.clone());
        assert_eq!((word, whole), ("cannot tell", false), "{verdict:?}");
        let makers = match find_with(holder, &sought, &support_base(verdict.clone())) {
            Found::CannotTell(makers) => makers,
            other => panic!("{verdict:?}: {other:?}"),
        };
        assert_eq!(
            makers.first,
            [maker(2, 5, "from support import Base")],
            "{verdict:?}"
        );
    }
    // One that runs `runTest`: that name cannot be told, another is absent.
    let runs = test_case(Inherits::RunTest, AS_TODAY);
    assert_eq!(
        in_body(holder, &["TestHolder", "Base", "runTest"], runs.clone()).0,
        "cannot tell"
    );
    assert_eq!(in_body(holder, &sought, runs).0, "absent");
    // In a block of the class body, or beside another import of the name: never
    // entered, cannot tell where one would give a test, by the reason of such an
    // import.
    for src in [
        "class TestHolder:\n    if FLAG:\n        from support import Base\n",
        "class TestHolder:\n    from support import Base\n    from other import Base\n",
    ] {
        assert_eq!(
            in_body(src, &sought, adds()),
            ("cannot tell", false, vec![])
        );
        let lineages = support_base(adds());
        let Found::CannotTell(makers) = find_with(src, &sought, &lineages) else {
            panic!("{src}");
        };
        assert!(makers.first_bound(), "{src}: {makers:?}");
        // Where none would, nothing.
        assert_eq!(
            in_body(src, &sought, plain(Inherits::Nothing, AS_TODAY)),
            ("absent", true, vec![])
        );
    }
    // Under a name that starts with `Test` the import stays a statement that may make
    // a test, as the scan keeps it off the module level: a test it takes is there,
    // listed in a part; a name not found through it cannot be told.
    let named = "class TestHolder:\n    from support import Base as TestBase\n";
    let (word, whole, listed) = in_body(named, &["TestHolder", "TestBase", "test_total"], adds());
    assert_eq!((word, whole), ("taken", false));
    assert_eq!(listed, names(&[&["TestHolder", "TestBase", "test_total"]]));
    assert_eq!(
        in_body(named, &["TestHolder", "TestBase", "test_missing"], adds()).0,
        "cannot tell"
    );
    // `from unittest import TestCase` in a class body: not read as a class, a
    // statement that may make a test by its name.
    let case = "class TestHolder:\n    from unittest import TestCase\n";
    assert!(index(case).class_imports_traced().is_empty());
    assert_eq!(
        in_body(case, &["TestHolder", "TestCase", "test_x"], adds()),
        ("cannot tell", false, vec![])
    );
    // The body of a unittest test case is read for nothing nested (#455).
    let in_case = "import unittest\n\n\nclass Cases(unittest.TestCase):\n    from support import Base as Orders\n\n    def test_own(self):\n        pass\n";
    assert_eq!(
        in_body(in_case, &["Cases", "Orders", "test_total"], adds()),
        ("absent", true, names(&[&["Cases", "test_own"]]))
    );
}

#[test]
fn a_class_nested_beside_an_import_of_its_name_is_read_by_the_binding_its_level_holds() {
    let adds = || test_case(tests_of(&["test_total"]), AS_TODAY);
    let nothing = || plain(Inherits::Nothing, AS_TODAY);
    let case = |name: &str| {
        format!(
            "    class {name}(unittest.TestCase):\n        def test_own(self):\n            pass\n"
        )
    };
    let other = "\n    def test_other(self):\n        pass\n";
    for local in ["Orders", "TestOrders"] {
        let own = ["TestHolder", local, "test_own"];
        let total = ["TestHolder", local, "test_total"];
        let test_other = names(&[&["TestHolder", "test_other"]]);
        // A name not found through the name: absent under another name; under a `Test`
        // name, cannot tell by the import, which stays a statement off the module
        // level, and the file a part.
        let not_found = if local == "Orders" {
            "absent"
        } else {
            "cannot tell"
        };
        // The class, then the import: the import is held, the class not entered.
        let after = format!(
            "import unittest\n\n\nclass TestHolder:\n{}    from support import Base as {local}\n{other}",
            case(local)
        );
        let (word, whole, listed) = in_body(&after, &total, adds());
        assert_eq!((word, whole), ("taken", local == "Orders"), "{local}");
        let mut expected = test_other.clone();
        expected.push(vec![
            "TestHolder".to_owned(),
            local.to_owned(),
            "test_total".to_owned(),
        ]);
        assert_eq!(listed, expected, "{local}");
        assert_eq!(in_body(&after, &own, adds()).0, not_found, "{local}");
        // Where the import gives nothing: absent under another name, cannot tell under
        // a `Test` name, by its statement.
        let (word, whole, listed) = in_body(&after, &own, nothing());
        if local == "Orders" {
            assert_eq!((word, whole, listed), ("absent", true, test_other.clone()));
        } else {
            assert_eq!((word, whole), ("cannot tell", false), "{local}");
        }
        // Another test of the file keeps its text.
        assert!(matches!(
            find_with(&after, &["TestHolder", "test_other"], &support_base(adds())),
            Found::Text(_)
        ));
        // The class beside the import in a block: neither entered, cannot tell where the
        // import would give a test.
        let block = format!(
            "import unittest\n\n\nclass TestHolder:\n{}    if FLAG:\n        from support import Base as {local}\n{other}",
            case(local)
        );
        let (word, whole, _) = in_body(&block, &own, adds());
        assert_eq!((word, whole), ("cannot tell", false), "{local}");
        // The import, then the class: the class is read as before.
        let before = format!(
            "import unittest\n\n\nclass TestHolder:\n    from support import Base as {local}\n{}{other}",
            case(local)
        );
        let (word, _, listed) = in_body(&before, &own, adds());
        assert_eq!(word, "there", "{local}");
        assert_eq!(in_body(&before, &total, adds()).0, not_found, "{local}");
        let mut expected = test_other.clone();
        expected.push(vec![
            "TestHolder".to_owned(),
            local.to_owned(),
            "test_own".to_owned(),
        ]);
        expected.sort();
        let mut listed = listed;
        listed.sort();
        assert_eq!(listed, expected, "{local}");
    }
}

#[test]
fn twins_of_the_class_around_an_import_leave_a_test_it_takes_untold() {
    let lineages = support_base(test_case(tests_of(&["test_total", "test_more"]), AS_TODAY));
    let import = maker(2, 5, "from support import Base as Orders");
    // One twin imports the name, the other nests a class of it: a `def` found in the
    // nested class is there; one only the import takes cannot be told, by the import.
    let mixed = "import unittest\n\n\nclass TestA:\n    from support import Base as Orders\n\n\nclass TestA:\n    class Orders(unittest.TestCase):\n        def test_total(self):\n            pass\n";
    assert!(matches!(
        find_with(mixed, &["TestA", "Orders", "test_total"], &lineages),
        Found::Text(_)
    ));
    let Found::CannotTell(makers) = find_with(mixed, &["TestA", "Orders", "test_more"], &lineages)
    else {
        panic!("the import of a twin takes it");
    };
    assert_eq!(
        makers.first,
        [maker(5, 5, "from support import Base as Orders")]
    );
    // Each twin imports it: cannot tell, by both.
    let both = "class TestA:\n    from support import Base as Orders\n\n\nclass TestA:\n    from support import Base as Orders\n";
    let Found::CannotTell(makers) = find_with(both, &["TestA", "Orders", "test_total"], &lineages)
    else {
        panic!("each twin takes it");
    };
    assert_eq!(
        makers.first,
        [import, maker(6, 5, "from support import Base as Orders")]
    );
    assert!(!index(both).tests(&lineages).makers.is_empty());
}

#[test]
fn an_import_in_a_block_or_beside_another_is_never_entered() {
    // (the lines that bind `Base`, under another name and under a `Test` name)
    let forms = [
        "if TYPE_CHECKING:\n    from support import Base as {L}\n",
        "try:\n    from support import Base as {L}\nexcept ImportError:\n    from other import Base as {L}\n",
        "from support import Base as {L}\nfrom support import Base as {L}\n",
        // Bound by an import and otherwise.
        "try:\n    from support import Base as {L}\nexcept ImportError:\n    {L} = None\n",
        "if FLAG:\n    from support import Base as {L}\nelse:\n    {L} = None\n",
    ];
    // (what `support.Base` came to; whether a class it binds would give a test under the
    // name: it takes a test function, runs `runTest`, or keeps its header)
    let verdicts = [
        (test_case(tests_of(&["test_total"]), AS_TODAY), true),
        (test_case(Inherits::RunTest, AS_TODAY), true),
        (test_case(Inherits::MayAdd, AS_TODAY), true),
        (unread(BaseUntold::Starred), true),
        (test_case(Inherits::Nothing, AS_TODAY), false),
        (test_case(tests_of(&["test_total"]), OFF), false),
        (plain(Inherits::Nothing, AS_TODAY), false),
        (unread(BaseUntold::NotAClass), false),
    ];
    for form in forms {
        for (verdict, gives) in &verdicts {
            let lineages = support_base(verdict.clone());
            for local in ["Orders", "TestOrders"] {
                let src = format!(
                    "{}\n\ndef test_alone():\n    pass\n",
                    form.replace("{L}", local)
                );
                let case = format!("{verdict:?}: {src}");
                // Under a `Test` name, bases not read to their end keep the header, as for
                // a direct import of it (#280), and so does the name of a module not read
                // (`other`, the second binding under `try`); an assignment of such a
                // name is a statement that may make a test whatever the import gives.
                let assigned = form.contains("= None");
                let gives = *gives
                    || local == "TestOrders"
                        && (matches!(verdict, BaseVerdict::Unread { .. })
                            || form.starts_with("try")
                            || assigned);
                for segments in [[local, "test_total"], [local, "runTest"]] {
                    let found = find_with(&src, &segments, &lineages);
                    if gives {
                        let Found::CannotTell(made) = &found else {
                            panic!("{case}: {segments:?}: {found:?}");
                        };
                        // The import, with a reason of its own under another name; under
                        // a `Test` name the statement first among those of the level.
                        assert_eq!(made.first_bound(), local == "Orders", "{case}");
                        assert!(
                            made.first_said().contains("import Base as")
                                || local == "TestOrders"
                                    && assigned
                                    && made.first_said().contains("TestOrders = None"),
                            "{case}"
                        );
                    } else {
                        assert_eq!(found, Found::Absent, "{case}: {segments:?}");
                    }
                }
                // Never a name listed under it; the file a part only where it gives.
                let listed = index(&src).tests(&lineages);
                assert_eq!(listed.names, [vec!["test_alone".to_owned()]], "{case}");
                assert_eq!(listed.makers.is_empty(), !gives, "{case}");
            }
        }
    }
    // A function sought on the module level is answered as before.
    let lineages = support_base(test_case(tests_of(&["test_total"]), AS_TODAY));
    assert_eq!(
        find_with(
            "if TYPE_CHECKING:\n    from support import Base\n",
            &["test_missing"],
            &lineages
        ),
        Found::Absent
    );
}

/// A test case of the file under the name `{L}`, defining `test_local`.
const LOCAL_CASE: &str = "class {L}(unittest.TestCase):\n    def test_local(self):\n        pass\n";

#[test]
fn a_name_bound_by_an_import_and_by_a_class_or_a_module_is_read_by_the_binding_held() {
    let adds = support_base(test_case(tests_of(&["test_total"]), AS_TODAY));
    let class = LOCAL_CASE;
    let class_in_block =
        "    class {L}(unittest.TestCase):\n        def test_local(self):\n            pass\n";
    let import = "from support import Base as {L}\n";
    let of_module = "import support as {L}\n";
    let (there, absent, unknown, taken) = ("there", "absent", "cannot tell", "taken");
    // (the lines after `import unittest`; what `L::test_total` and `L::test_local` come
    // to, under another name, then under a `Test` name; the names listed under `L`, and
    // whether the file is listed whole, under each)
    type Row<'a> = (String, [[&'a str; 2]; 2], [(Vec<&'a str>, bool); 2]);
    let rows: Vec<Row<'_>> = vec![
        // The import, then the class, both of the module level itself: the class is held;
        // the import is nothing, and under a `Test` name no statement that may make a test.
        (
            format!("{import}\n\n{class}"),
            [[absent, there], [absent, there]],
            [(vec!["test_local"], true), (vec!["test_local"], true)],
        ),
        // The class, then the import: the import is held, read as a direct import alone.
        (
            format!("{class}\n\n{import}"),
            [[taken, absent], [taken, absent]],
            [(vec!["test_total"], true), (vec!["test_total"], true)],
        ),
        // The import, then an import of a module: the module is held, and collects
        // nothing; under a `Test` name the import of the module is itself a statement
        // that may make a test, so a name through it cannot be told.
        (
            format!("{import}{of_module}"),
            [[absent, absent], [unknown, unknown]],
            [(vec![], true), (vec![], false)],
        ),
        // An import of a module, then the import: the import is held.
        (
            format!("{of_module}{import}"),
            [[taken, absent], [taken, unknown]],
            [(vec!["test_total"], true), (vec!["test_total"], false)],
        ),
        // A fallback in a block: either may be held; neither is entered.
        (
            format!("try:\n    {import}except ImportError:\n{class_in_block}"),
            [[unknown, unknown], [unknown, unknown]],
            [(vec![], false), (vec![], false)],
        ),
        (
            format!("if FLAG:\n    {import}else:\n    {of_module}"),
            [[unknown, unknown], [unknown, unknown]],
            [(vec![], false), (vec![], false)],
        ),
        // A direct import, then a class in a block: either may be held.
        (
            format!("{import}if FLAG:\n{class_in_block}"),
            [[unknown, unknown], [unknown, unknown]],
            [(vec![], false), (vec![], false)],
        ),
        // A class in a block, then a direct import: the import is held.
        (
            format!("if FLAG:\n{class_in_block}{import}"),
            [[taken, absent], [taken, absent]],
            [(vec!["test_total"], true), (vec!["test_total"], true)],
        ),
        // A class, an assignment, then the import: the import is held, but beside a
        // binding of another kind it is read cautiously, as #449 reads such a name; under
        // a `Test` name the assignment is itself a statement that may make a test.
        (
            format!("{class}\n\n{{L}} = None\n{import}"),
            [[unknown, unknown], [unknown, unknown]],
            [(vec![], false), (vec![], false)],
        ),
        // A class, then two imports: the second is held, beside another import.
        (
            format!("{class}\n\n{import}{import}"),
            [[unknown, unknown], [unknown, unknown]],
            [(vec![], false), (vec![], false)],
        ),
        // An import, a class, then an import in a block: either the class or the second
        // import may be held; the first import, which cannot be, is still counted
        // (cautious).
        (
            format!("{import}\n\n{class}\nif FLAG:\n    {import}"),
            [[unknown, unknown], [unknown, unknown]],
            [(vec![], false), (vec![], false)],
        ),
        // A class, the import, then an assignment, a `def` or a `del` of the name: the
        // import is overwritten, and the class read as any (#474 for the class itself).
        // Under a `Test` name the assignment is a statement that may make a test.
        (
            format!("{class}\n\n{import}{{L}} = None\n"),
            [[absent, there], [unknown, there]],
            [(vec!["test_local"], true), (vec!["test_local"], false)],
        ),
        (
            format!("{class}\n\n{import}\n\ndef {{L}}():\n    pass\n"),
            [[absent, there], [absent, there]],
            [(vec!["test_local"], true), (vec!["test_local"], true)],
        ),
        (
            format!("{class}\n\n{import}del {{L}}\n"),
            [[absent, there], [absent, there]],
            [(vec!["test_local"], true), (vec!["test_local"], true)],
        ),
        // Twin classes after the import: held, joined as twins are.
        (
            format!("{import}\n\n{class}\n\n{class}"),
            [[absent, there], [absent, there]],
            [
                (vec!["test_local", "test_local"], true),
                (vec!["test_local", "test_local"], true),
            ],
        ),
    ];
    for (lines, words, listed) in &rows {
        for (nth, local) in ["Orders", "TestOrders"].into_iter().enumerate() {
            let src = format!("import unittest\n{}", lines.replace("{L}", local));
            for (function, expected) in ["test_total", "test_local"].into_iter().zip(words[nth]) {
                let found = find_with(&src, &[local, function], &adds);
                assert_eq!(kind_of(&found), expected, "{src}: {function}");
            }
            let list = index(&src).tests(&adds);
            let (names, whole) = &listed[nth];
            let names: Vec<Vec<String>> = names
                .iter()
                .map(|function| vec![local.to_owned(), (*function).to_owned()])
                .collect();
            assert_eq!(list.names, names, "{src}");
            assert_eq!(list.makers.is_empty(), *whole, "{src}");
        }
    }

    // Twins joined: both spans.
    let twins = format!("import unittest\n{import}\n\n{class}\n\n{class}").replace("{L}", "Orders");
    let Found::Text(spans) = find_with(&twins, &["Orders", "test_local"], &adds) else {
        panic!("twins");
    };
    assert_eq!(spans.len(), 2);

    // The import overwritten is not read as a class; the one held is.
    let first = format!("{import}\n\n{class}").replace("{L}", "Orders");
    assert!(index(&first).imports_traced().is_empty());
    let last = format!("{class}\n\n{import}").replace("{L}", "Orders");
    assert_eq!(
        index(&last).imports_traced(),
        [(module(0, &["support"]), "Base".to_owned())]
    );

    // A fallback that gives nothing beside an import that gives nothing: absent.
    let settled = support_base(test_case(Inherits::Nothing, AS_TODAY));
    let nothing = "try:\n    from support import Base as Orders\nexcept ImportError:\n    class Orders:\n        pass\n";
    for function in ["test_total", "test_local"] {
        assert_eq!(
            find_with(nothing, &["Orders", function], &settled),
            Found::Absent
        );
    }
    assert!(index(nothing).tests(&settled).makers.is_empty());

    // A class in a block that may be held gives a test where the import gives none: its
    // header is the statement that may make it, with the reason of a binding beside an
    // import.
    let held =
        format!("import unittest\n{import}if FLAG:\n{class_in_block}").replace("{L}", "Orders");
    let made = makers_of_with(&held, &["Orders", "test_local"], &settled);
    assert!(made.first_bound_class(), "{made:?}");
    assert_eq!(
        made.first,
        [maker(4, 5, "class Orders ( unittest . TestCase )")]
    );
    // An import that gives one comes first, in the order of the file.
    let made = makers_of_with(&held, &["Orders", "test_local"], &adds);
    assert!(made.first_bound() && !made.first_bound_class(), "{made:?}");

    // An import of `__future__` or of a trusted base of `unittest` is not read so: the
    // class of the name is read as today.
    for src in [
        "from __future__ import annotations\nimport unittest\n\n\nclass annotations(unittest.TestCase):\n    def test_x(self):\n        pass\n",
        "from unittest import TestCase\n\n\nclass TestCase:\n    def test_x(self):\n        pass\n",
    ] {
        let name = if src.contains("class TestCase") {
            "TestCase"
        } else {
            "annotations"
        };
        assert_eq!(
            kind_of(&find_with(src, &[name, "test_x"], &adds)),
            there,
            "{src}"
        );
    }
}

#[test]
fn an_import_after_the_makers_shown_is_counted_only_while_it_stays() {
    let mut src = String::from("from support import Base as TestBase\n");
    for name in ["TestA", "TestB", "TestC", "TestD", "TestE"] {
        src.push_str(&format!("{name} = 1\n"));
    }
    src.push_str("from support import Base as TestAgain\nTestF = 1\n\n\nclass RunAppTest(TestBase):\n    def test_a(self):\n        pass\n");
    assert_eq!(SHOWN, 5);
    let sought = ["RunAppTest", "test_missing"];
    let assigned = |line: u32, name: &str| maker(line, 1, &format!("{name} = 1"));
    // With no base read: the first import shown, the second counted.
    let today = makers_of(&src, &sought);
    assert_eq!(
        today.first,
        [
            maker(1, 1, "from support import Base as TestBase"),
            assigned(2, "TestA"),
            assigned(3, "TestB"),
            assigned(4, "TestC"),
            assigned(5, "TestD"),
        ]
    );
    // `TestE`, the second import, `TestF` and the header of the class.
    assert_eq!(today.others(), 4 + 4);
    // Both imports go: the statement after them is shown in their place.
    let settled = support_base(test_case(Inherits::Nothing, AS_TODAY));
    let made = makers_of_with(&src, &sought, &settled);
    assert_eq!(
        made.first,
        [
            assigned(2, "TestA"),
            assigned(3, "TestB"),
            assigned(4, "TestC"),
            assigned(5, "TestD"),
            assigned(6, "TestE"),
        ]
    );
    // `TestF` and the header of the class.
    assert_eq!(made.others(), 4 + 2);
}

#[test]
fn a_base_switched_off_that_may_add_or_that_cannot_be_told_never_runs_run_test() {
    // Switched off through the bases: the class is taken out (#290).
    for verdict in [
        test_case(Inherits::RunTest, OFF),
        plain(Inherits::RunTest, OFF),
        BaseVerdict::Outside {
            inherits: Inherits::RunTest,
            switch: OFF,
        },
    ] {
        for says in [
            own(true, true, false, true),
            own(true, true, false, false),
            own(false, true, false, false),
        ] {
            let without = if says.trusted { TRUSTED } else { NAMED };
            for without in [without, Without::MayBe, Without::Constructed] {
                assert_eq!(
                    through(Some(&verdict), without, &says),
                    Through::out(NotTestWhy::SwitchedOffByBases),
                    "{verdict:?} {says:?} {without:?}"
                );
            }
        }
    }
    // A switch that cannot be told, or a base of the project not read to its end: whether
    // the class is collected is not told.
    for verdict in [
        test_case(Inherits::RunTest, MAY_SET),
        plain(Inherits::Nothing, MIXED),
        BaseVerdict::Outside {
            inherits: Inherits::MayAdd,
            switch: MAY_SET,
        },
        unread(BaseUntold::Unbound),
    ] {
        for says in [own(true, true, false, true), own(false, true, false, false)] {
            let without = if says.trusted { TRUSTED } else { NAMED };
            assert_eq!(
                through(Some(&verdict), without, &says),
                told(Entered::Untold, Header::Bases(&verdict), None),
                "{verdict:?} {says:?}"
            );
        }
    }
    // Bases that reach a test case and may add a test: a unittest test case, its header
    // kept; a base outside the project: what it is without them, its header kept.
    for (verdict, reaches) in [
        (test_case(Inherits::MayAdd, AS_TODAY), true),
        (
            BaseVerdict::Outside {
                inherits: Inherits::RunTest,
                switch: AS_TODAY,
            },
            false,
        ),
    ] {
        for says in [
            own(true, true, false, true),
            own(true, true, false, false),
            own(false, true, false, false),
        ] {
            let without = if says.trusted { TRUSTED } else { NAMED };
            let why = match (says.trusted, reaches) {
                (true, _) => TestWhy::Trusted,
                (false, true) => CASE,
                (false, false) => TestWhy::Named,
            };
            assert_eq!(
                through(Some(&verdict), without, &says),
                told(Entered::Yes(why), Header::Bases(&verdict), None),
                "{verdict:?} {says:?}"
            );
        }
    }
}

/// A class of row C, its name for a test, a constructor and no trusted base, built on
/// `Base` of `support`, with a test of its own and a test class nested in it.
const ROW_C: &str = "from support import Base\n\n\nclass TestC(Base):\n    def __init__(self, *args, **kwargs):\n        super().__init__(*args, **kwargs)\n\n    def test_a(self):\n        pass\n\n    class TestIn:\n        def test_x(self):\n            pass\n";

/// `src`'s class `TestC` on the module level, its bases read to `verdict`.
fn row_c(src: &str, verdict: BaseVerdict) -> Lineages {
    let Binding::Class(at) = index(src).binding(0, "TestC") else {
        panic!("TestC is bound by its class: {src}");
    };
    Lineages::of_one_class(at, verdict)
}

/// What the segments come to: there, absent, or cannot be told.
fn kind_of(found: &Found) -> &'static str {
    match found {
        Found::Text(_) => "there",
        Found::Absent => "absent",
        Found::CannotTell(_) => "cannot tell",
        Found::Taken(_) => "taken",
    }
}

/// A row of what a class of row C comes to: the verdict of its bases (none when not
/// read), what its test, a test not found and a test nested in a class in it come to,
/// whether its test is listed, and whether its file is listed whole.
type RowC = (
    Option<BaseVerdict>,
    &'static str,
    &'static str,
    &'static str,
    bool,
    bool,
);

#[test]
fn a_class_of_row_c_is_found_and_listed_by_what_its_bases_came_to() {
    let outside = BaseVerdict::Outside {
        inherits: Inherits::Nothing,
        switch: AS_TODAY,
    };
    // (verdict, test_a, test_missing, TestIn::test_x and TestIn::test_missing, listed,
    // whole); none for the bases not read.
    let rows: [RowC; 8] = [
        (None, "absent", "absent", "absent", false, true),
        (
            Some(unread(BaseUntold::Unsettled)),
            "cannot tell",
            "cannot tell",
            "cannot tell",
            false,
            false,
        ),
        (
            Some(test_case(Inherits::Nothing, OFF)),
            "absent",
            "absent",
            "absent",
            false,
            true,
        ),
        (
            Some(test_case(Inherits::Nothing, MAY_SET)),
            "cannot tell",
            "cannot tell",
            "cannot tell",
            false,
            false,
        ),
        (
            Some(outside),
            "cannot tell",
            "cannot tell",
            "cannot tell",
            false,
            false,
        ),
        (
            Some(plain(Inherits::Nothing, AS_TODAY)),
            "absent",
            "absent",
            "absent",
            false,
            true,
        ),
        (
            Some(test_case(Inherits::Nothing, AS_TODAY)),
            "there",
            "absent",
            "absent",
            true,
            true,
        ),
        (
            Some(test_case(Inherits::MayAdd, AS_TODAY)),
            "there",
            "cannot tell",
            "absent",
            true,
            false,
        ),
    ];
    for (verdict, test_a, missing, nested, lists, whole) in rows {
        let lineages = match &verdict {
            Some(verdict) => row_c(ROW_C, verdict.clone()),
            None => Lineages::default(),
        };
        let case = format!("{verdict:?}");
        for (segments, expected) in [
            (&["TestC", "test_a"][..], test_a),
            (&["TestC", "test_missing"][..], missing),
            (&["TestC", "TestIn", "test_x"][..], nested),
            (&["TestC", "TestIn", "test_missing"][..], nested),
        ] {
            assert_eq!(
                kind_of(&find_with(ROW_C, segments, &lineages)),
                expected,
                "{case}: {segments:?}"
            );
        }
        let listed = index(ROW_C).tests(&lineages);
        let own: Vec<Vec<String>> = if lists {
            vec![vec!["TestC".to_owned(), "test_a".to_owned()]]
        } else {
            Vec::new()
        };
        assert_eq!(listed.names, own, "{case}");
        assert_eq!(listed.makers.is_empty(), whole, "{case}");
    }
}

#[test]
fn a_class_of_row_c_runs_run_test_by_its_own_binding_or_by_the_header() {
    let own_run = "from support import Base\n\n\nclass TestC(Base):\n    def __init__(self, *args, **kwargs):\n        super().__init__(*args, **kwargs)\n\n    def runTest(self):\n        pass\n";
    let tc = test_case(Inherits::Nothing, AS_TODAY);
    let made = makers_of_with(own_run, &["TestC", "runTest"], &row_c(own_run, tc.clone()));
    assert_eq!(made.first, [maker(8, 5, "def runTest ( self )")]);
    assert_eq!(
        kind_of(&find_with(
            own_run,
            &["TestC", "test_x"],
            &row_c(own_run, tc.clone())
        )),
        "absent"
    );
    assert!(!index(own_run).tests(&row_c(own_run, tc)).makers.is_empty());

    // Taken from its bases: the header, with what they came to.
    let bare = "from support import Base\n\n\nclass TestC(Base):\n    def __init__(self, *args, **kwargs):\n        super().__init__(*args, **kwargs)\n";
    let takes = test_case(Inherits::RunTest, AS_TODAY);
    let made = makers_of_with(bare, &["TestC", "runTest"], &row_c(bare, takes.clone()));
    assert_eq!(made.first, [maker(4, 1, "class TestC ( Base )")]);
    assert_eq!(made.first_base(), Some(&takes));
    // A test of its own: unittest runs no `runTest`.
    let lineages = row_c(ROW_C, takes);
    assert_eq!(
        kind_of(&find_with(ROW_C, &["TestC", "runTest"], &lineages)),
        "absent"
    );
}

#[test]
fn a_name_through_a_class_nested_in_a_class_of_row_c_keeps_the_makers_before_it() {
    // A star import on the module level may bind `TestC` again: what is nested in it
    // cannot be told, as what is beside it.
    let starred = format!("from helpers import *\n{ROW_C}");
    let lineages = row_c(&starred, test_case(Inherits::Nothing, AS_TODAY));
    for segments in [
        &["TestC", "TestIn", "test_x"][..],
        &["TestC", "test_missing"],
    ] {
        assert_eq!(
            kind_of(&find_with(&starred, segments, &lineages)),
            "cannot tell",
            "{segments:?}"
        );
    }
    assert_eq!(
        kind_of(&find_with(&starred, &["TestC", "test_a"], &lineages)),
        "there"
    );
}

#[test]
fn the_bases_of_a_class_of_row_c_are_read_and_its_body_is_not() {
    // A nested class built on another base not trusted is not traced.
    let src = "from support import Base\nfrom other import Other\n\n\nclass TestC(Base):\n    def __init__(self, *args, **kwargs):\n        super().__init__(*args, **kwargs)\n\n    class TestIn(Other):\n        def test_x(self):\n            pass\n";
    let indexed = index(src);
    let Binding::Class(at) = indexed.binding(0, "TestC") else {
        panic!("TestC is bound by its class");
    };
    let traced = indexed.traced();
    assert_eq!(traced.len(), 1, "{traced:?}");
    assert_eq!(traced[0].0, at);
    // Without its bases it is no test class: other tests keep it whole.
    assert!(!indexed.is_test_class(at));
    // Row C0: no base but `object`, none read.
    for c0 in [
        "class TestC(object):\n    def __init__(self, *args, **kwargs):\n        super().__init__(*args, **kwargs)\n\n    def test_a(self):\n        pass\n",
        "class TestC:\n    def __new__(cls):\n        pass\n\n    def test_a(self):\n        pass\n",
    ] {
        assert!(index(c0).traced().is_empty(), "{c0}");
    }
}

/// What the own `__dict__` of the class `C` on the module level of `src` says of
/// `__test__`.
fn own_of(src: &str) -> OwnSwitch {
    let indexed = index(src);
    let Binding::Class(at) = indexed.binding(0, "C") else {
        panic!("C is bound by its class: {src}");
    };
    indexed.own_switch(at)
}

const F: Outcomes = Outcomes::F;
const T: Outcomes = Outcomes::T;
const OPAQUE: Outcomes = Outcomes::OPAQUE;

#[test]
fn the_own_switch_reads_each_form_of_binding() {
    for (body, binding) in [
        ("    pass\n", OwnBinding::Unbound),
        ("    __test__ = False\n", OwnBinding::Certain(F)),
        ("    __test__ = True\n", OwnBinding::Certain(T)),
        ("    __test__: bool = False\n", OwnBinding::Certain(F)),
        ("    __test__ = flag\n", OwnBinding::Certain(OPAQUE)),
        ("    __test__ = 0\n", OwnBinding::Certain(OPAQUE)),
        ("    __test__ += 1\n", OwnBinding::Certain(OPAQUE)),
        ("    __test__, x = False, 1\n", OwnBinding::Certain(OPAQUE)),
        (
            "    (__test__, x) = (False, 1)\n",
            OwnBinding::Certain(OPAQUE),
        ),
        (
            "    def __test__(self):\n        pass\n",
            OwnBinding::Certain(OPAQUE),
        ),
        (
            "    import flags as __test__\n",
            OwnBinding::Certain(OPAQUE),
        ),
        (
            "    from flags import __test__\n",
            OwnBinding::Certain(OPAQUE),
        ),
        ("    x = (__test__ := False)\n", OwnBinding::Certain(OPAQUE)),
        (
            "    for __test__ in (True, False):\n        pass\n",
            OwnBinding::Maybe(OPAQUE),
        ),
        (
            "    with ctx as __test__:\n        pass\n",
            OwnBinding::Maybe(OPAQUE),
        ),
        // Bindings that disagree give their union.
        (
            "    __test__ = False\n    __test__ = True\n",
            OwnBinding::Certain(F.union(T)),
        ),
        // `del __test__` beside a binding may leave the key missing, or raise before it
        // (the class never made: a `False`).
        (
            "    __test__ = False\n    del __test__\n",
            OwnBinding::Maybe(F),
        ),
        (
            "    __test__ = True\n    del __test__\n",
            OwnBinding::Maybe(T.union(F)),
        ),
        // With nothing bound, it raises `NameError`: the class is never made.
        ("    del __test__\n", OwnBinding::Certain(F)),
        ("    if x:\n        del __test__\n", OwnBinding::Maybe(F)),
    ] {
        let src = format!("class C:\n{body}");
        assert_eq!(own_of(&src).binding, binding, "{src}");
    }
}

#[test]
fn a_binding_is_certain_only_where_it_is_a_statement_of_the_body_itself() {
    for (src, binding) in [
        // The block of a class body, and its inline branch.
        ("class C:\n    __test__ = False\n", OwnBinding::Certain(F)),
        ("class C: __test__ = False\n", OwnBinding::Certain(F)),
        // The block of a compound statement, and its inline branch.
        (
            "class C:\n    if x:\n        __test__ = False\n",
            OwnBinding::Maybe(F),
        ),
        (
            "class C:\n    if x: __test__ = False\n",
            OwnBinding::Maybe(F),
        ),
        (
            "class C:\n    try:\n        __test__ = False\n    except E:\n        pass\n",
            OwnBinding::Maybe(F),
        ),
        // Back on the body after a compound block: the main path takes the flag from
        // the block it is in.
        (
            "class C:\n    if x:\n        pass\n    __test__ = False\n",
            OwnBinding::Certain(F),
        ),
        // The body of a `def`, a compound block in it (on no level), and an indent no
        // header opens: no level, so no binding of the class.
        (
            "class C:\n    def f(self):\n        __test__ = False\n",
            OwnBinding::Unbound,
        ),
        (
            "class C:\n    def f(self):\n        if x:\n            __test__ = False\n",
            OwnBinding::Unbound,
        ),
        (
            "class C:\n    x = 1\n        __test__ = False\n",
            OwnBinding::Unbound,
        ),
    ] {
        assert_eq!(own_of(src).binding, binding, "{src}");
    }
    // The module body is a level of its own: direct on it, not in its blocks.
    let direct = index("__test__ = False\n");
    assert!(direct.levels[0].test_direct);
    assert_eq!(direct.levels[0].test_bound, F);
    let nested = index("if x:\n    __test__ = False\n");
    assert!(!nested.levels[0].test_direct);
    assert_eq!(nested.levels[0].test_bound, F);
}

#[test]
fn the_stop_of_a_level_and_the_own_switch_agree_on_one_direct_false() {
    // `Scan::switch` makes both readings of one statement: the stop of the class's level
    // and its own binding.
    for (src, own) in [
        // They must agree: one direct, unconditional `__test__ = False`.
        ("class C:\n    __test__ = False\n", OwnBinding::Certain(F)),
        ("class C: __test__ = False\n", OwnBinding::Certain(F)),
        // They may differ: a conditional `False` stops the level, and may be missing.
        (
            "class C:\n    if x:\n        __test__ = False\n",
            OwnBinding::Maybe(F),
        ),
        // A `False` beside a `True` stops the level, and the binding is their union.
        (
            "class C:\n    __test__ = True\n    if x:\n        __test__ = False\n",
            OwnBinding::Certain(T.union(F)),
        ),
    ] {
        let indexed = index(src);
        let Binding::Class(at) = indexed.binding(0, "C") else {
            panic!("{src}");
        };
        let Entry::Class { level, .. } = &indexed.levels[at.on].slots[at.slot].entry else {
            panic!("{src}");
        };
        assert_eq!(indexed.levels[*level].switch, Switch::Off, "{src}");
        assert_eq!(indexed.own_switch(at).binding, own, "{src}");
    }
    // `True` stops nothing, and binds `True`.
    let on = index("class C:\n    __test__ = True\n");
    let Binding::Class(at) = on.binding(0, "C") else {
        panic!("C");
    };
    let Entry::Class { level, .. } = &on.levels[at.on].slots[at.slot].entry else {
        panic!("C");
    };
    assert_eq!(on.levels[*level].switch, Switch::On);
    assert_eq!(on.own_switch(at).binding, OwnBinding::Certain(T));
}

#[test]
fn what_may_set_a_class_and_its_hooks_are_read_from_it_and_its_file() {
    for (src, may_set, hooks) in [
        ("class C:\n    pass\n", false, false),
        // A pytest mark sets no `__test__`; every decorator is read.
        (
            "import pytest\n\n\n@pytest.mark.slow\nclass C:\n    pass\n",
            false,
            false,
        ),
        (
            "import pytest\n\n\n@pytest.mark.parametrize('x', [1])\nclass C:\n    pass\n",
            false,
            false,
        ),
        (
            "import pytest\n\n\n@pytest.mark.slow\n@register\nclass C:\n    pass\n",
            true,
            false,
        ),
        (
            "import pytest\n\n\n@register\n@pytest.mark.slow\nclass C:\n    pass\n",
            true,
            false,
        ),
        (
            "import pytest\n\n\n@pytest.fixture\nclass C:\n    pass\n",
            true,
            false,
        ),
        // A metaclass runs for the class and for each class built on it.
        ("class C(metaclass=M):\n    pass\n", true, true),
        // Its own `__init_subclass__`, in any form, runs for the classes built on it.
        (
            "class C:\n    def __init_subclass__(cls):\n        pass\n",
            false,
            true,
        ),
        (
            "class C:\n    from hooks import __init_subclass__\n",
            false,
            true,
        ),
        (
            "class C:\n    __init_subclass__ = classmethod(f)\n",
            true,
            true,
        ),
        // A statement of its body that may make a test, a value that is no literal, and
        // a call in its body whose chain is not harmless (a descriptor's `__set_name__`).
        ("class C:\n    setup(1)\n", true, false),
        ("class C:\n    __test__ = flag\n", true, false),
        ("class C:\n    x = Field()\n", true, false),
        (
            "class C:\n    def f(self, x=make()):\n        pass\n",
            true,
            false,
        ),
        // A harmless call, a value with no call, the body of a `def`, and a decorator
        // of a `def`, which gets the function.
        ("class C:\n    x = print('a')\n", false, false),
        ("class C:\n    x = [1, 2]\n", false, false),
        ("class C:\n    def f(self):\n        make()\n", false, false),
        (
            "class C:\n    @deco(1)\n    def f(self):\n        pass\n",
            false,
            false,
        ),
        // In its file: a store through its name or an alias, a call that passes it
        // under its name or another, a binding of a `Test` name, a call in a header.
        ("class C:\n    pass\n\n\nC.__test__ = True\n", true, false),
        (
            "class C:\n    pass\n\n\nB = C\nB.__test__ = True\n",
            true,
            false,
        ),
        ("class C:\n    pass\n\n\nx = enable(C)\n", true, false),
        (
            "class C:\n    pass\n\n\nAlias = C\nx = enable(Alias)\n",
            true,
            false,
        ),
        ("class C:\n    pass\n\n\nTestAlias = C\n", true, false),
        (
            "class C:\n    pass\n\n\nclass D(make()):\n    pass\n",
            true,
            false,
        ),
        (
            "class C:\n    pass\n\n\nif check():\n    pass\n",
            true,
            false,
        ),
        ("class C:\n    pass\n\n\nx = ', '.join(y)\n", true, false),
        // An import, a star import and a harmless call are not counted.
        (
            "import os\nfrom m import TestX\nfrom n import *\n\n\nclass C:\n    pass\n\n\nlogging.getLogger('x')\n",
            false,
            false,
        ),
    ] {
        let own = own_of(src);
        assert_eq!((own.may_set, own.hooks), (may_set, hooks), "{src}");
    }
}

#[test]
fn a_class_taken_out_by_its_bases_is_absent_and_one_left_untold_is_not_entered() {
    let src = "from support import Base\n\n\nclass TestC(Base):\n    def test_a(self):\n        pass\n\n    class TestIn:\n        def test_x(self):\n            pass\n";
    let indexed = index(src);
    let Binding::Class(at) = indexed.binding(0, "TestC") else {
        panic!("TestC");
    };
    let lineages_of = |verdict: BaseVerdict| Lineages::of_one_class(at, verdict);
    let header = maker(4, 1, "class TestC ( Base )");
    let off = lineages_of(plain(Inherits::Nothing, OFF));
    for segments in [
        ["TestC", "test_a"].as_slice(),
        &["TestC", "test_missing"],
        &["TestC", "TestIn", "test_x"],
    ] {
        assert_eq!(
            find_with(src, segments, &off),
            Found::Absent,
            "{segments:?}"
        );
    }
    let listed = indexed.tests(&off);
    assert!(listed.names.is_empty());
    assert!(listed.makers.is_empty());

    for verdict in [
        plain(Inherits::Nothing, MAY_SET),
        test_case(Inherits::Nothing, MIXED),
        unread(BaseUntold::Unbound),
    ] {
        let untold = lineages_of(verdict.clone());
        for segments in [
            ["TestC", "test_a"].as_slice(),
            &["TestC", "test_missing"],
            &["TestC", "TestIn", "test_x"],
        ] {
            let made = makers_of_with(src, segments, &untold);
            assert_eq!(made.first, std::slice::from_ref(&header), "{segments:?}");
            assert_eq!(made.first_base(), Some(&verdict), "{segments:?}");
        }
        let listed = indexed.tests(&untold);
        assert!(listed.names.is_empty(), "{verdict:?}");
        assert_eq!(listed.makers.first, std::slice::from_ref(&header));
    }
}

#[test]
fn each_kind_of_a_binding_answers_each_question() {
    let m = module(0, &["m"]);
    let at = maker(1, 1, "x = 1");
    // kind, imported, class, module, is_import, for_base (on the level 2).
    for (what, imported, class, of_module, is_import, for_base) in [
        (
            BoundAs::of_class(3),
            None,
            Some(3),
            None,
            false,
            Binding::Class(ClassAt { on: 2, slot: 3 }),
        ),
        (
            BoundAs::of_import(m.clone(), "n".to_owned()),
            Some((&m, "n")),
            None,
            None,
            true,
            Binding::Imported {
                module: m.clone(),
                name: "n".to_owned(),
            },
        ),
        (
            BoundAs::of_module(m.clone()),
            None,
            None,
            Some(&m),
            true,
            Binding::Module(m.clone()),
        ),
        (
            BoundAs::other(),
            None,
            None,
            None,
            false,
            Binding::Other(at.clone()),
        ),
    ] {
        assert_eq!(what.imported(), imported, "{what:?}");
        assert_eq!(what.class(), class, "{what:?}");
        assert_eq!(what.module(), of_module, "{what:?}");
        assert_eq!(what.is_import(), is_import, "{what:?}");
        assert_eq!(what.for_base(2, &at), for_base, "{what:?}");
    }
}

#[test]
fn the_readings_of_a_names_bindings() {
    let lines = |held: &[&Bound]| held.iter().map(|one| one.at.line).collect::<Vec<_>>();

    // By how often it is bound: not at all, beside `*`, once of each kind, twice.
    assert_eq!(
        index("x = 1\n").bindings(0, "y").by_count(),
        Binding::Unbound
    );
    assert!(matches!(
        index("from m import *\n").bindings(0, "y").by_count(),
        Binding::Starred(star) if star.line == 1
    ));
    // The class after another on the module level: the level and its slot.
    assert_eq!(
        index("class B:\n    pass\nclass C:\n    pass\n")
            .bindings(0, "C")
            .by_count(),
        Binding::Class(ClassAt { on: 0, slot: 1 })
    );
    assert_eq!(
        index("from m import n as x\n").bindings(0, "x").by_count(),
        Binding::Imported {
            module: module(0, &["m"]),
            name: "n".to_owned()
        }
    );
    assert_eq!(
        index("import m.k\n").bindings(0, "m").by_count(),
        Binding::Module(module(0, &["m"]))
    );
    assert!(matches!(
        index("x = 1\n").bindings(0, "x").by_count(),
        Binding::Other(one) if one.line == 1
    ));
    assert!(matches!(
        index("x = 1\nx = 2\n").bindings(0, "x").by_count(),
        Binding::Rebound(again) if again.line == 2
    ));

    // When the level's code ends: the last binding of the level itself, alone; that one
    // and every one after it in a block; every one, where all are in blocks.
    let indexed = index("x = 1\nx = 2\n");
    let Reaching::One(held) = indexed.bindings(0, "x").at_end() else {
        panic!("the last binding of the level itself is held");
    };
    assert_eq!(held.at.line, 2);
    let indexed = index("x = 1\nx = 2\nif f:\n    x = 3\n");
    let Reaching::Several(held) = indexed.bindings(0, "x").at_end() else {
        panic!("a binding in a block may follow");
    };
    assert_eq!(lines(&held), [2, 4]);
    let indexed = index("if f:\n    x = 1\nelse:\n    x = 2\n");
    let Reaching::Several(held) = indexed.bindings(0, "x").at_end() else {
        panic!("every binding is in a block");
    };
    assert_eq!(lines(&held), [2, 4]);

    // How often, the first, and whether at all: `del x` binds it too.
    let indexed = index("del x\n");
    let deleted = indexed.bindings(0, "x");
    assert_eq!(deleted.count(), 1);
    assert!(deleted.is_bound());
    assert_eq!(deleted.first().map(|one| one.at.line), Some(1));
    assert_eq!(deleted.each().len(), 1);
    let indexed = index("x = 1\nif f:\n    x = 2\n");
    let twice = indexed.bindings(0, "x");
    assert_eq!(twice.count(), 2);
    assert_eq!(twice.first().map(|one| one.at.line), Some(1));
    assert!(!indexed.bindings(0, "y").is_bound());

    // A level the index does not have: no binding, and no `*` of another level.
    let indexed = index("from m import *\nx = 1\n");
    let none = indexed.bindings(7, "x");
    assert_eq!(none.count(), 0);
    assert!(!none.is_bound());
    assert!(none.first().is_none());
    assert_eq!(none.by_count(), Binding::Unbound);
    assert!(none.at_end().held().is_empty());
}

#[test]
fn an_import_of_a_module_named_like_a_test_sets_no_class() {
    // `import TestMod` stores no class of the file under its name: the side of an import
    // of a module, as `from m import TestX` in
    // `what_may_set_a_class_and_its_hooks_are_read_from_it_and_its_file` is the other.
    assert!(!own_of("import TestMod\n\n\nclass C:\n    pass\n").may_set);
}
