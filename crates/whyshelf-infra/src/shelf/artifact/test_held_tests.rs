//! Tests of what a test holds beyond its own text: the one rule of the test side, the
//! one join of the tokens kept, the frames of the text and their order, and the bound
//! of the holding walk of one name.

use whyshelf_core::app::shelf::Side as At;
use whyshelf_core::domain::nonempty::NonEmptyVec;

use super::super::super::state::ProjectTree;
use super::super::super::state::files::FileStates;
use super::super::test_listing::Fetched;
use super::*;

fn p(text: &str) -> RelPath {
    text.parse().unwrap()
}

fn r(start: usize, end: usize) -> TokenRange {
    TokenRange { start, end }
}

fn rs(ranges: &[(usize, usize)]) -> Vec<TokenRange> {
    ranges.iter().map(|&(start, end)| r(start, end)).collect()
}

fn cut(ranges: &[(usize, usize)]) -> BTreeSet<TokenRange> {
    rs(ranges).into_iter().collect()
}

/// What a fake adapter prints for the ranges of a file: each range as `start..end`.
fn shown(ranges: &[TokenRange]) -> String {
    ranges
        .iter()
        .map(|range| format!("{}..{}", range.start, range.end))
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn the_test_side_is_one_rule_of_names_and_directories() {
    let own = p("web/cart.test.ts");
    let word = |w: &str| Side::Test(TestSideWhy::NameWord(w.to_owned()));
    let dir = |d: &str| Side::Test(TestSideWhy::Dir(d.to_owned()));
    let rows: [(&str, Side); 24] = [
        // 1. The name `conftest.py`, first of the rules.
        ("conftest.py", Side::Test(TestSideWhy::Conftest)),
        ("pkg/conftest.py", Side::Test(TestSideWhy::Conftest)),
        ("tests/conftest.py", Side::Test(TestSideWhy::Conftest)),
        // 2. A word of the stem, in any case, the stem being the name without its last
        // extension.
        ("test_cart.py", word("test")),
        ("cart_test.py", word("test")),
        ("web/cart.test.ts", word("test")),
        ("cart.spec.js", word("spec")),
        ("test-utils.ts", word("test")),
        ("testUtils.js", word("test")),
        ("setupTests.ts", word("Tests")),
        ("TESTING.md", word("TESTING")),
        ("tests/test_a.py", word("test")),
        ("latest.ts", Side::Tested),
        ("contest.py", Side::Tested),
        ("cart.spec", Side::Tested),
        ("attest_cart.py", Side::Tested),
        // 3. A directory, as written.
        ("tests/helpers.py", dir("tests")),
        ("src/__mocks__/api.ts", dir("__mocks__")),
        ("web/__tests__/util.js", dir("__tests__")),
        ("a/fixtures/data.json", dir("fixtures")),
        ("Tests/helpers.py", Side::Tested),
        ("src/testdata/helpers.go", Side::Tested),
        // 4. The test's own file.
        ("web/cart.ts", Side::Tested),
        ("src/cart.py", Side::Tested),
    ];
    for (path, expected) in rows {
        assert_eq!(TestSide::of(&p(path), &own), expected, "{path}");
    }
    let own = p("web/cart.ts");
    assert_eq!(
        TestSide::of(&own, &own),
        Side::Test(TestSideWhy::OwnFile),
        "the own file"
    );
    assert_eq!(TestSide::of(&p("web/other.ts"), &own), Side::Tested);
}

#[test]
fn a_context_keeps_each_token_no_cut_holds_and_a_unit_keeps_its_own_tokens() {
    // One file of 100 tokens: the context cuts a test class out of the path and a test
    // in it, nested; the units are that class's header and its body but the test.
    let context = KeptRanges::context(100, &cut(&[(10, 60), (20, 30)]));
    assert_eq!(context.ranges(), rs(&[(0, 10), (60, 100)]).as_slice());
    let units = KeptRanges::units(rs(&[(10, 20), (30, 40)]));
    assert_eq!(units.ranges(), rs(&[(10, 20), (30, 40)]).as_slice());
    let both = context.clone().union(units.clone());
    assert_eq!(
        both.ranges(),
        rs(&[(0, 20), (30, 40), (60, 100)]).as_slice()
    );
    assert_eq!(
        units.union(context),
        both,
        "the union is the same either way"
    );
    // Two contexts: a token either keeps is kept.
    let one = KeptRanges::context(10, &cut(&[(2, 6)]));
    let other = KeptRanges::context(10, &cut(&[(4, 8)]));
    assert_eq!(
        one.clone().union(other.clone()).ranges(),
        rs(&[(0, 4), (6, 10)]).as_slice()
    );
    assert_eq!(one.clone().union(other.clone()), other.union(one));
}

/// One row of a table of ranges kept: what is kept, the ranges it is to be, and what the
/// row shows.
type KeptRow = (KeptRanges, &'static [(usize, usize)], &'static str);

#[test]
fn the_ranges_kept_are_apart_and_in_order_at_every_border() {
    let rows: [KeptRow; 13] = [
        (
            KeptRanges::units(rs(&[(0, 5), (5, 10)])),
            &[(0, 10)],
            "touching ranges are one",
        ),
        (
            KeptRanges::units(rs(&[(0, 5), (6, 10)])),
            &[(0, 5), (6, 10)],
            "apart ranges stay two",
        ),
        (
            KeptRanges::units(rs(&[(5, 9), (0, 2)])),
            &[(0, 2), (5, 9)],
            "in the order of positions",
        ),
        (
            KeptRanges::units(rs(&[(2, 8), (3, 4)])),
            &[(2, 8)],
            "a nested unit",
        ),
        (
            KeptRanges::units(rs(&[(3, 3)])),
            &[],
            "an empty range keeps nothing",
        ),
        (KeptRanges::units(Vec::new()), &[], "no unit"),
        (
            KeptRanges::context(10, &cut(&[])),
            &[(0, 10)],
            "no cut: the whole file",
        ),
        (KeptRanges::context(10, &cut(&[(0, 10)])), &[], "all cut"),
        (KeptRanges::context(0, &cut(&[])), &[], "no token"),
        (
            KeptRanges::context(10, &cut(&[(8, 20)])),
            &[(0, 8)],
            "a cut past the end",
        ),
        (
            KeptRanges::context(10, &cut(&[(12, 15)])),
            &[(0, 10)],
            "a cut after the end",
        ),
        (
            KeptRanges::context(10, &cut(&[(2, 5), (4, 7)])),
            &[(0, 2), (7, 10)],
            "overlapping cuts",
        ),
        (
            KeptRanges::context(10, &cut(&[(2, 5), (5, 7)])),
            &[(0, 2), (7, 10)],
            "touching cuts",
        ),
    ];
    for (kept, expected, row) in rows {
        assert_eq!(kept.ranges(), rs(expected).as_slice(), "{row}");
        assert_eq!(kept.is_empty(), expected.is_empty(), "{row}");
    }
}

#[test]
fn the_frames_are_of_three_forms_in_one_order_and_a_file_that_keeps_no_token_has_none() {
    let own = p("web/cart.test.ts");
    let mut parts = HeldParts::new(own.clone());
    parts.keep_units(&p("web/helpers.test.ts"), rs(&[(1, 3)]));
    parts.keep_missing(&p("web/gone.test.ts"));
    parts.keep_context(&p("web/empty.test.ts"), 3, &cut(&[(0, 3)]));
    parts.keep_bytes(&p("web/data.json"), [0xab; 32]);
    parts.keep_context(&own, 10, &cut(&[(2, 5), (7, 10)]));
    let mut calls = Vec::new();
    let text = parts.print("test ( 'adds' )", |path, ranges| {
        calls.push((path.clone(), ranges.to_vec()));
        shown(ranges)
    });
    let expected = format!(
        "#@ 16 15 web/cart.test.ts\ntest ( 'adds' )\
         #@ 16 9 web/cart.test.ts\n0..2 5..7\
         #= 13 web/data.json {}\n\
         #! 16 web/gone.test.ts\n\
         #@ 19 4 web/helpers.test.ts\n1..3",
        "ab".repeat(32)
    );
    assert_eq!(text, expected);
    // `render` is given only the files that keep tokens, each with its ranges apart and
    // in the order of their positions.
    assert_eq!(
        calls,
        vec![
            (own, rs(&[(0, 2), (5, 7)])),
            (p("web/helpers.test.ts"), rs(&[(1, 3)])),
        ]
    );
}

#[test]
fn nothing_kept_is_the_own_text_alone_and_an_empty_own_context_has_no_frame() {
    let own = p("web/cart.test.ts");
    let parts = HeldParts::new(own.clone());
    assert!(parts.is_empty());
    assert_eq!(
        parts.print("test ( 'adds' )", |_, _| panic!("no file")),
        "test ( 'adds' )"
    );
    // A context with every token cut keeps nothing: the own text alone, as before.
    let mut parts = HeldParts::new(own.clone());
    parts.keep_context(&own, 4, &cut(&[(0, 4)]));
    parts.keep_units(&p("web/helpers.test.ts"), Vec::new());
    assert!(parts.is_empty());
    assert_eq!(
        parts.print("test ( 'adds' )", |_, _| panic!("no file")),
        "test ( 'adds' )"
    );
    // The own context is empty and another file keeps tokens: the own text, then that
    // file, with no frame of the own context between them.
    let mut parts = HeldParts::new(own.clone());
    parts.keep_context(&own, 4, &cut(&[(0, 4)]));
    parts.keep_units(&p("web/helpers.test.ts"), rs(&[(0, 2)]));
    assert!(!parts.is_empty());
    assert_eq!(
        parts.print("test ( 'adds' )", |_, ranges| shown(ranges)),
        "#@ 16 15 web/cart.test.ts\ntest ( 'adds' )#@ 19 4 web/helpers.test.ts\n0..2"
    );
}

/// One keep of a file, as a walk makes it.
enum Keep {
    Units(&'static str, Vec<TokenRange>),
    Context(&'static str, usize, BTreeSet<TokenRange>),
    Bytes(&'static str, [u8; 32]),
    Missing(&'static str),
}

fn apply(parts: &mut HeldParts, keep: &Keep) {
    match keep {
        Keep::Units(path, ranges) => parts.keep_units(&p(path), ranges.iter().copied()),
        Keep::Context(path, tokens, cut) => parts.keep_context(&p(path), *tokens, cut),
        Keep::Bytes(path, sha256) => parts.keep_bytes(&p(path), *sha256),
        Keep::Missing(path) => parts.keep_missing(&p(path)),
    }
}

/// Every order of `0..n`.
fn orders(n: usize) -> Vec<Vec<usize>> {
    if n == 0 {
        return vec![Vec::new()];
    }
    let mut all = Vec::new();
    for shorter in orders(n - 1) {
        for at in 0..=shorter.len() {
            let mut order = shorter.clone();
            order.insert(at, n - 1);
            all.push(order);
        }
    }
    all
}

#[test]
fn the_text_is_the_same_whatever_order_the_keeps_came_in() {
    let own = "web/cart.test.ts";
    let keeps = [
        Keep::Context(own, 100, cut(&[(10, 60), (20, 30)])),
        Keep::Units(own, rs(&[(10, 20), (30, 40)])),
        Keep::Context("web/helpers.test.ts", 8, cut(&[(2, 4)])),
        Keep::Units("web/helpers.test.ts", rs(&[(3, 5)])),
        Keep::Bytes("web/data.json", [7; 32]),
        Keep::Missing("web/gone.test.ts"),
    ];
    let text_of = |order: &[usize]| {
        let mut parts = HeldParts::new(p(own));
        for &at in order {
            apply(&mut parts, &keeps[at]);
        }
        parts.print("test ( 'adds' )", |_, ranges| shown(ranges))
    };
    let in_order: Vec<usize> = (0..keeps.len()).collect();
    let first = text_of(in_order.as_slice());
    assert_eq!(
        first,
        format!(
            "#@ 16 15 web/cart.test.ts\ntest ( 'adds' )\
             #@ 16 20 web/cart.test.ts\n0..20 30..40 60..100\
             #= 13 web/data.json {}\n\
             #! 16 web/gone.test.ts\n\
             #@ 19 9 web/helpers.test.ts\n0..2 3..8",
            "07".repeat(32)
        )
    );
    for order in orders(keeps.len()) {
        assert_eq!(text_of(order.as_slice()), first, "{order:?}");
    }
}

#[test]
fn a_file_kept_by_its_bytes_or_its_absence_stays_as_it_was_kept_first() {
    let own = p("web/cart.test.ts");
    let printed = |keeps: &[Keep]| {
        let mut parts = HeldParts::new(own.clone());
        for keep in keeps {
            apply(&mut parts, keep);
        }
        parts.print("own", |_, ranges| shown(ranges))
    };
    let at = "web/data.json";
    let bytes = format!(
        "#@ 16 3 web/cart.test.ts\nown#= 13 web/data.json {}\n",
        "01".repeat(32)
    );
    let missing = "#@ 16 3 web/cart.test.ts\nown#! 13 web/data.json\n";
    let tokens = "#@ 16 3 web/cart.test.ts\nown#@ 13 4 web/data.json\n0..2";
    let rows: [(Vec<Keep>, &str, &str); 4] = [
        (
            vec![Keep::Bytes(at, [1; 32]), Keep::Missing(at)],
            bytes.as_str(),
            "bytes, then absence",
        ),
        (
            vec![Keep::Missing(at), Keep::Bytes(at, [1; 32])],
            missing,
            "absence, then bytes",
        ),
        (
            vec![Keep::Units(at, rs(&[(0, 2)])), Keep::Bytes(at, [1; 32])],
            tokens,
            "tokens, then bytes",
        ),
        (
            vec![Keep::Bytes(at, [1; 32]), Keep::Bytes(at, [2; 32])],
            bytes.as_str(),
            "bytes, then other bytes",
        ),
    ];
    for (keeps, expected, row) in rows {
        assert_eq!(printed(keeps.as_slice()), expected, "{row}");
    }
}

#[test]
fn the_bounds_of_a_holding_walk_are_those_of_one_name() {
    assert_eq!(
        HELD_BOUNDS,
        WalkBounds {
            fetches: 128,
            bytes: 16 * 1024 * 1024,
        }
    );
}

/// A walk that asks for `count` new paths in one round, and answers whether any was
/// past its bound.
struct Asks;

#[derive(Debug, PartialEq, Eq)]
enum Reading {
    Read(usize),
    Past,
    Unsettled,
}

impl Unsettle for Asks {
    type Answer = Reading;

    fn unsettled(self) -> Self::Answer {
        Reading::Unsettled
    }
}

fn asking(count: usize) -> Step<Asks> {
    let mut paths = (0..count).map(|i| p(&format!("f{i}.t")));
    let first = paths.next().unwrap();
    Step::Reads {
        paths: NonEmptyVec::new(first, paths.collect()),
        pending: Asks,
    }
}

fn answered(_: Asks, read: Reached) -> Step<Asks> {
    let past = read
        .0
        .iter()
        .any(|(_, fetched)| matches!(fetched, Fetched::PastBound(_)));
    Step::Done(if past {
        Reading::Past
    } else {
        Reading::Read(read.0.len())
    })
}

async fn held(sources: &mut Sources<'_>, count: usize) -> Reading {
    match hold(sources, asking(count), answered).await {
        Settled::Done(reading) => reading,
        Settled::PastListingBytes => panic!("an ask holds no bound of bytes in all"),
        Settled::Stopped(why) => panic!("the blocking thread stopped: {why}"),
    }
}

#[tokio::test]
async fn each_name_holds_with_a_budget_of_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let tree = ProjectTree::files(FileStates::new(dir.path().to_path_buf()));
    let mut sources = Sources::for_ask(&tree, At::After, 1024);
    // One name reaches the most paths a walk may ask for; the next one asked in the
    // same reader reaches them again, the files read before counted again for it.
    assert_eq!(
        held(&mut sources, MAX_HELD_FETCHES).await,
        Reading::Read(128)
    );
    assert_eq!(
        held(&mut sources, MAX_HELD_FETCHES).await,
        Reading::Read(128)
    );
    // One more path is past the bound of the walk of that name alone.
    assert_eq!(
        held(&mut sources, MAX_HELD_FETCHES + 1).await,
        Reading::Past
    );
    assert_eq!(held(&mut sources, 1).await, Reading::Read(1));
}
