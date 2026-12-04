//! Tests of the grammar of the names of the space `py-test`.

use super::*;

fn n(text: &str) -> ArtifactName {
    ArtifactName::new(text).unwrap()
}

fn segments(name: &TestName) -> Vec<&str> {
    name.segments.iter().map(|s| s.text.as_str()).collect()
}

#[test]
fn a_name_is_a_file_then_the_classes_and_the_function_as_written() {
    let name = TestName::parse("tests/test_cart.py::TestCart::Inner::test_adds").unwrap();
    assert_eq!(name.file.as_str(), "tests/test_cart.py");
    assert_eq!(segments(&name), ["TestCart", "Inner", "test_adds"]);
    let wanted = name.wanted().unwrap();
    assert_eq!(
        wanted.classes.iter().map(Ident::as_str).collect::<Vec<_>>(),
        ["TestCart", "Inner"]
    );
    assert_eq!(wanted.function.as_str(), "test_adds");
    let top = TestName::parse("t.py::test_x").unwrap().wanted().unwrap();
    assert!(top.classes.is_empty());
}

#[test]
fn a_text_out_of_the_grammar_is_no_name_with_why() {
    for (text, why) in [
        ("t.py", "no `::`"),
        ("t.txt::test_x", "does not end in `.py`"),
        ("../t.py::test_x", "no path under the root"),
        ("/t.py::test_x", "no path under the root"),
        ("t.py::", "is empty"),
        ("t.py::A::::test_x", "is empty"),
        ("t.py::1test", "no Python identifier"),
        ("t.py::test-x", "no Python identifier"),
        ("t.py::test x", "no Python identifier"),
        ("t.py::class", "no Python identifier"),
        ("t.py::None", "no Python identifier"),
        ("t.py::A.b", "no Python identifier"),
    ] {
        let why_not = TestName::parse(text).unwrap_err();
        assert!(why_not.to_string().contains(why), "{text}: {why_not}");
        assert!(why_not.reason().starts_with("no test name"), "{text}");
    }
}

#[test]
fn a_parameter_id_is_no_name_and_the_reason_says_to_name_the_function() {
    for text in [
        "t.py::test_x[1]",
        "t.py::test_x[a-b]",
        "t.py::TestA::test_x[]",
        "t.py::Test[1]::test_x",
    ] {
        let why = TestName::parse(text).unwrap_err();
        assert!(matches!(why, NotAName::ParameterId(_)), "{text}: {why:?}");
        assert!(
            why.reason().contains(
                "names one case that pytest makes as it runs; name the function, which holds every case"
            ),
            "{text}: {}",
            why.reason()
        );
    }
}

#[test]
fn the_soft_keywords_and_non_ascii_words_are_identifiers_the_hard_ones_are_not() {
    for ok in [
        "match", "case", "type", "_", "__init__", "é", "名前", "test_é",
    ] {
        assert!(Ident::new(ok).is_ok(), "{ok}");
        assert!(TestName::parse(&format!("t.py::{ok}")).is_ok(), "{ok}");
    }
    for keyword in KEYWORDS {
        assert!(Ident::new(keyword).is_err(), "{keyword}");
    }
    assert_eq!(KEYWORDS.len(), 35);
}

#[test]
fn a_name_is_built_of_the_source_and_read_back_to_the_same_segments() {
    let file: RelPath = "a/t.py".parse().unwrap();
    let segments = |s: &[&str]| s.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    assert_eq!(
        TestName::of(&file, &segments(&["TestA", "test_b"])).unwrap(),
        n("a/t.py::TestA::test_b")
    );
    // A segment the grammar refuses is no name: it does not read back.
    assert!(TestName::of(&file, &segments(&["a b"])).is_err());
    assert!(TestName::of(&file, &segments(&["TestA", "test_b[1]"])).is_err());
    // A file whose path holds `::` cannot be named.
    let odd: RelPath = "a::b/t.py".parse().unwrap();
    assert!(TestName::of(&odd, &segments(&["test_x"])).is_err());
}

#[test]
fn a_prefix_is_the_parts_of_a_path_or_a_file_and_its_first_segments() {
    assert!(matches!(Prefix::parse("tests/").unwrap(), Prefix::Path(_)));
    assert!(matches!(
        Prefix::parse("tests/t.py").unwrap(),
        Prefix::Path(_)
    ));
    assert!(matches!(
        Prefix::parse("tests/t.py::TestA").unwrap(),
        Prefix::InFile { .. }
    ));
    assert!(Prefix::parse("tests/t.py::A[1]").is_err());
    assert!(Prefix::parse("tests/t.txt::A").is_err());
}

#[test]
fn a_move_of_a_prefix_builds_the_new_names_of_the_grammar() {
    use whyshelf_core::domain::shelf::artifact::{NamePrefix, Renamed};
    let moving = |from: &str, to: &str| {
        PrefixMove::new(NamePrefix::new(from).unwrap(), NamePrefix::new(to).unwrap()).unwrap()
    };
    let names: BTreeSet<ArtifactName> = [
        "tests/a.py::TestA::test_x",
        "tests/a.py::test_y",
        "tests/b.py::test_z",
        "other/c.py::test_w",
        "tests/a.txt::x",
    ]
    .iter()
    .map(|t| n(t))
    .collect();
    let (prefixes, answers) =
        renamed(&names, &moving("tests/a.py::TestA", "tests/a.py::TestB")).unwrap();
    assert_eq!(prefixes, SpacePrefixes::Answered);
    assert_eq!(
        answers[&n("tests/a.py::TestA::test_x")],
        Renamed::Under(n("tests/a.py::TestB::test_x"))
    );
    assert_eq!(answers[&n("tests/a.py::test_y")], Renamed::Outside);
    let (_, answers) = renamed(&names, &moving("tests", "spec")).unwrap();
    assert_eq!(
        answers[&n("tests/a.py::TestA::test_x")],
        Renamed::Under(n("spec/a.py::TestA::test_x"))
    );
    assert_eq!(answers[&n("other/c.py::test_w")], Renamed::Outside);
    // A name built that is no name of the space is unbuildable: not a `.py`.
    let (_, answers) = renamed(&names, &moving("tests/b.py", "tests/b.txt")).unwrap();
    assert!(matches!(
        answers[&n("tests/b.py::test_z")],
        Renamed::Unbuildable(_)
    ));
    // A `to` of the other form, and a `from` that is no prefix.
    let (_, answers) = renamed(&names, &moving("tests/a.py::TestA", "tests")).unwrap();
    assert!(matches!(
        answers[&n("tests/a.py::TestA::test_x")],
        Renamed::Unbuildable(_)
    ));
    let (prefixes, _) = renamed(&names, &moving("tests/a.py::A[1]", "tests/a.py::B")).unwrap();
    assert!(matches!(prefixes, SpacePrefixes::NotUnder(_)));
}
