//! Tests of the text of a test: what it holds, and what an edit changes.

use super::super::index::{Found, Index};
use super::super::lex::lex;
use super::super::lineage::Lineages;
use super::super::name::{Ident, Wanted};
use super::*;

/// The text of the test `segments` (the classes, then the function) of `src`.
fn text_of(src: &str, segments: &[&str]) -> String {
    let tokens = lex(src).unwrap();
    let (function, classes) = segments.split_last().unwrap();
    let found = Index::of(&tokens).find(
        &Wanted {
            classes: classes.iter().map(|c| Ident::new(c).unwrap()).collect(),
            function: Ident::new(function).unwrap(),
        },
        &Lineages::default(),
    );
    match found {
        Found::Text(spans) => of(&tokens, &spans),
        other => panic!("{segments:?}: {other:?}"),
    }
}

#[test]
fn the_text_is_the_decorators_the_def_and_the_suite_one_logical_line_each() {
    let src = "import pytest\n\n\n@pytest.mark.parametrize(\n    \"x\",\n    [1, 2],  # data\n)\ndef test_a(x):\n    y = x + \\\n        1\n\n    if y:\n        return [\n            y,\n        ]\n    for i in range(3): pass\n    z = 1; w = 2\n\n\ndef test_next():\n    pass\n";
    assert_eq!(
        text_of(src, &["test_a"]),
        "@ pytest . mark . parametrize ( \"x\" , [ 1 , 2 ] , )\ndef test_a ( x ) :\n\ty = x + 1\n\tif y :\n\t\treturn [ y , ]\n\tfor i in range ( 3 ) : pass\n\tz = 1 ; w = 2\n"
    );
}

#[test]
fn the_depth_is_counted_from_the_def_not_from_the_file() {
    let src = "class TestA:\n    class TestB:\n        def test_c(self):\n            if x:\n                pass\n            return 1\n";
    assert_eq!(
        text_of(src, &["TestA", "TestB", "test_c"]),
        "def test_c ( self ) :\n\tif x :\n\t\tpass\n\treturn 1\n"
    );
}

#[test]
fn the_docstring_is_left_out_and_a_string_later_in_the_body_is_not() {
    let plain = "def test_a():\n    \"\"\"One line.\n\n    More.\n    \"\"\"\n    assert 1\n";
    assert_eq!(
        text_of(plain, &["test_a"]),
        "def test_a ( ) :\n\tassert 1\n"
    );
    let joined = "def test_a():\n    'a' \"b\" r'c'\n    assert 1\n";
    assert_eq!(
        text_of(joined, &["test_a"]),
        "def test_a ( ) :\n\tassert 1\n"
    );
    // Only the first statement, and only plain strings.
    let later = "def test_a():\n    x = 1\n    'not a docstring'\n";
    assert_eq!(
        text_of(later, &["test_a"]),
        "def test_a ( ) :\n\tx = 1\n\t'not a docstring'\n"
    );
    let formatted = "def test_a():\n    f'{x}'\n    b'bytes'\n";
    assert_eq!(
        text_of(formatted, &["test_a"]),
        "def test_a ( ) :\n\tf'{x}'\n\tb'bytes'\n"
    );
    let nested = "def test_a():\n    def inner():\n        'doc of inner'\n    assert 1\n";
    assert_eq!(
        text_of(nested, &["test_a"]),
        "def test_a ( ) :\n\tdef inner ( ) :\n\t\t'doc of inner'\n\tassert 1\n"
    );
    let only = "def test_a():\n    'only a docstring'\n";
    assert_eq!(text_of(only, &["test_a"]), "def test_a ( ) :\n");
}

#[test]
fn the_docstring_of_a_def_on_one_line_is_left_out_too() {
    assert_eq!(
        text_of("def test_a(): \"doc\"; assert f()\n", &["test_a"]),
        "def test_a ( ) : assert f ( )\n"
    );
    assert_eq!(
        text_of(
            "def test_a(x: dict[str, int] = {1: 2}) -> None: 'a' 'b'\n",
            &["test_a"]
        ),
        "def test_a ( x : dict [ str , int ] = { 1 : 2 } ) -> None :\n"
    );
    // A string that is only part of the first statement is no docstring.
    assert_eq!(
        text_of("def test_a(): 'a' + x\n", &["test_a"]),
        "def test_a ( ) : 'a' + x\n"
    );
}

#[test]
fn an_edit_of_white_space_comments_or_another_test_keeps_the_text_and_any_other_edit_changes_it() {
    let base = "def test_a():\n    x = 1\n    return x\n\ndef test_b():\n    pass\n";
    let spaced = "# lead\ndef  test_a( ):   # why\n\n    x   =   1\n\n    # more\n    return   x\n\n\ndef test_b():\n    pass  # changed\n    pass\n";
    assert_eq!(text_of(base, &["test_a"]), text_of(spaced, &["test_a"]));
    for edited in [
        "def test_a():\n    x = 2\n    return x\n",
        "def test_a():\n    x = 1\n    return x + 0\n",
        "@mark\ndef test_a():\n    x = 1\n    return x\n",
        "def test_a():\n    x = 1\n    if 1:\n        return x\n",
        "def test_a():\n    x = 1\n    return \"x\"\n",
        "async def test_a():\n    x = 1\n    return x\n",
    ] {
        assert_ne!(
            text_of(base, &["test_a"]),
            text_of(edited, &["test_a"]),
            "{edited}"
        );
    }
    // A string is kept exactly as written, line ends inside it included.
    let triple = "def test_a():\n    x = '''a\n  b'''\n";
    assert_eq!(
        text_of(triple, &["test_a"]),
        "def test_a ( ) :\n\tx = '''a\n  b'''\n"
    );
}

#[test]
fn a_line_ending_and_a_tab_do_not_change_the_text() {
    let lf = "def test_a():\n    x = 1\n    return x\n";
    let crlf = "def test_a():\r\n    x = 1\r\n    return x\r\n";
    let tabs = "def test_a():\n\tx = 1\n\treturn x\n";
    let cr = "def test_a():\r    x = 1\r    return x\r";
    for other in [crlf, tabs, cr] {
        assert_eq!(
            text_of(lf, &["test_a"]),
            text_of(other, &["test_a"]),
            "{other:?}"
        );
    }
}

#[test]
fn what_is_held_of_a_file_is_printed_at_its_depth_in_the_whole_file() {
    use super::super::super::test_held::KeptRanges;
    use super::super::index::UnitKind;
    use std::collections::BTreeSet;

    let src = "class TestA:\n    def test_x(self):\n        if x:\n            pass\n\n    y = 1\n\n\nz = 2\n";
    let tokens = lex(src).unwrap();
    let index = Index::of(&tokens);
    let UnitKind::Class { body, .. } = index.units(0)[0].kind else {
        panic!("the class is the first unit");
    };
    let method = index.units(body)[0].span;
    let cut = BTreeSet::from([TokenRange {
        start: method.start,
        end: method.end,
    }]);
    let kept = KeptRanges::context(tokens.len(), &cut);
    // The method is cut: the statement of the class after it keeps its depth in the
    // file, whatever the indents and dedents of what was cut.
    assert_eq!(
        of_ranges(&tokens, kept.ranges()),
        "class TestA :\n\ty = 1\nz = 2\n"
    );
    // Two ranges apart on one line are two tokens of it, never one.
    let line = lex("a b c\n").unwrap();
    let apart = [
        TokenRange { start: 0, end: 1 },
        TokenRange { start: 2, end: 3 },
    ];
    assert_eq!(of_ranges(&line, &apart), "a c\n");
    // Nothing kept prints nothing.
    assert_eq!(of_ranges(&line, &[]), "");
}
