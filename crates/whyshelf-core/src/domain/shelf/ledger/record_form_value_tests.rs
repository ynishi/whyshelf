//! Tests of which texts and numbers a record takes for its keys, and the problem each
//! one it does not take is told with: comparisons, versions of an interpretation,
//! identifiers, hashes, opaque values, names of a person, reasons, lists that are empty
//! and the rules a record has to keep.
//!
//! These are characterization tests: they pin what reading a record does, whatever way
//! the reader is written. They are not the source of the names of the keys or of the
//! sentences: that is the code of `canon.rs`.

use crate::domain::canon::Canon;
use crate::domain::error::ValueError;
use crate::domain::shelf::artifact::{ComparisonProblem, OpaqueProblem};
use crate::domain::shelf::schema::NameProblem;

use super::record_form_cases_tests::{
    AT, OTHER, SUBJECT, artifact_pin, bad_comparison, bad_value, broken, flag, frame_pin, get,
    hash, int, list, map, newer, problem_of, remove, s, set, valid, wrong,
};
use super::record_form_order_tests::assert_written_back_as_it_is;
use super::{DecisionProblem, Record, RecordForm, RecordProblem};

/// The record `canon` is read, with no problem.
fn assert_read(canon: &Canon, what: &str) {
    assert_eq!(Record::from_canon(canon).err(), None, "{what}");
}

fn texts(items: &[&str]) -> Canon {
    Canon::list(items.iter().copied().map(s))
}

fn bad_opaque(key: &str, source: OpaqueProblem) -> RecordProblem {
    RecordProblem::BadOpaque {
        key: key.to_owned(),
        source,
    }
}

fn bad_version(key: &str) -> RecordProblem {
    RecordProblem::BadInterpretation {
        key: key.to_owned(),
    }
}

/// The largest version a text of a record can hold, and the first number above it.
const LARGEST_VERSION: i64 = 4_294_967_295;
const ABOVE_VERSION: i64 = 4_294_967_296;

// ---- the comparison of a pin of an artifact -------------------------------------------------

const COMPARE: [&str; 3] = ["artifacts", "0", "compare"];

fn compare(kind: &str, ignore: &[&str]) -> Canon {
    map([("kind", s(kind)), ("ignore", texts(ignore))])
}

fn with_compare(value: Canon) -> Canon {
    set(&valid("approve"), &COMPARE, value)
}

#[test]
fn a_comparison_other_than_bytes_is_read_and_written_back_as_it_is() {
    let rows: [(&str, Vec<&str>); 6] = [
        ("lines", vec![]),
        ("lines", vec!["//"]),
        ("lines", vec!["#", "//"]),
        ("lines", vec!["\u{e9}"]),
        ("lines", vec!["\u{200b}"]),
        ("presence", vec![]),
    ];
    for (kind, ignore) in rows {
        let canon = with_compare(compare(kind, &ignore));
        assert_written_back_as_it_is(&canon, &format!("{kind} {ignore:?}"));
    }
}

#[test]
fn a_pin_that_writes_no_comparison_is_by_bytes() {
    // `bytes` is the one comparison a record never writes, so none is read as it.
    let canon = remove(&valid("approve"), &["artifacts", "0", "compare"]);
    assert_written_back_as_it_is(&canon, "a pin with no comparison");
    assert_eq!(
        problem_of(&with_compare(compare("bytes", &[]))),
        broken(wrong("compare", "a comparison other than bytes"))
    );
}

#[test]
fn a_comparison_that_is_none_is_told_as_the_comparison_tells_it() {
    let unknown = |found: &str| {
        newer(bad_comparison(ComparisonProblem::UnknownKind {
            found: found.to_owned(),
        }))
    };
    let bad_prefix = |found: &str| {
        broken(bad_comparison(ComparisonProblem::BadPrefix {
            found: found.to_owned(),
        }))
    };
    let with_bytes = broken(bad_comparison(ComparisonProblem::IgnoreWithBytes));
    let with_presence = broken(bad_comparison(ComparisonProblem::IgnoreWithPresence));
    let no_kind = broken(bad_comparison(ComparisonProblem::NoKind));
    let rows: Vec<(&str, Vec<&str>, RecordForm)> = vec![
        ("bytes", vec!["#"], with_bytes.clone()),
        ("bytes", vec![""], with_bytes),
        ("presence", vec!["#"], with_presence.clone()),
        ("presence", vec!["a b"], with_presence),
        ("", vec![], no_kind.clone()),
        ("", vec!["#"], no_kind),
        ("Lines", vec![], unknown("Lines")),
        ("words", vec!["#"], unknown("words")),
        ("lines", vec![""], bad_prefix("")),
        ("lines", vec!["a b"], bad_prefix("a b")),
        ("lines", vec!["a", "b c"], bad_prefix("b c")),
        ("lines", vec!["\t"], bad_prefix("\t")),
        ("lines", vec!["\u{a0}"], bad_prefix("\u{a0}")),
        ("lines", vec!["\u{85}"], bad_prefix("\u{85}")),
        ("lines", vec!["\u{2028}"], bad_prefix("\u{2028}")),
        ("lines", vec!["\u{7f}"], bad_prefix("\u{7f}")),
        ("lines", vec!["a\0"], bad_prefix("a\0")),
    ];
    for (kind, ignore, expected) in rows {
        assert_eq!(
            problem_of(&with_compare(compare(kind, &ignore))),
            expected,
            "{kind:?} {ignore:?}"
        );
    }
}

#[test]
fn the_prefixes_of_a_comparison_are_told_not_sorted_before_the_comparison_is_looked_at() {
    let not_sorted = broken(wrong("ignore", "a sorted list of texts, each once"));
    for (kind, ignore) in [
        ("lines", vec!["b", "a"]),
        ("lines", vec!["a", "a"]),
        ("lines", vec!["a", "b", "a"]),
        ("lines", vec!["//", "#"]),
        ("words", vec!["b", "a"]),
        ("", vec!["b", "a"]),
        ("bytes", vec!["b", "a"]),
        ("lines", vec!["", ""]),
    ] {
        assert_eq!(
            problem_of(&with_compare(compare(kind, &ignore))),
            not_sorted,
            "{kind:?} {ignore:?}"
        );
    }
    // A prefix that is no text is told before the order is looked at.
    let ignore = Canon::list([s("b"), flag(), s("a")]);
    let canon = with_compare(map([("kind", s("lines")), ("ignore", ignore)]));
    assert_eq!(
        problem_of(&canon),
        broken(wrong("ignore", "a list of texts"))
    );
    let canon = with_compare(map([("kind", s("lines")), ("ignore", flag())]));
    assert_eq!(problem_of(&canon), broken(wrong("ignore", "a list")));
    // `ignore` is read before `kind`.
    let canon = with_compare(map([("kind", flag()), ("ignore", texts(&["a"]))]));
    assert_eq!(problem_of(&canon), broken(wrong("kind", "a text")));
    let canon = with_compare(map([("kind", flag()), ("ignore", flag())]));
    assert_eq!(problem_of(&canon), broken(wrong("ignore", "a list")));
    for not_a_map in [flag(), int(1), s("lines"), Canon::Null, texts(&["lines"])] {
        assert_eq!(
            problem_of(&with_compare(not_a_map.clone())),
            broken(wrong("compare", "a map")),
            "{not_a_map:?}"
        );
    }
}

// ---- the versions of an interpretation ------------------------------------------------------

const PIN_VERSIONS: [&str; 3] = ["artifacts", "0", "interpretation"];

fn versions(space: i64, comparison: i64) -> Canon {
    map([("space", int(space)), ("comparison", int(comparison))])
}

fn with_versions(value: Canon) -> Canon {
    set(&valid("approve"), &PIN_VERSIONS, value)
}

#[test]
fn the_versions_of_a_pin_of_an_artifact_are_each_1_and_above_and_not_all_the_first() {
    for (space, comparison) in [
        (2, 1),
        (1, 2),
        (2, 2),
        (3, 7),
        (LARGEST_VERSION, 1),
        (1, LARGEST_VERSION),
    ] {
        let canon = with_versions(versions(space, comparison));
        assert_written_back_as_it_is(&canon, &format!("{space} {comparison}"));
    }
    // The first of both is what a record writes as no key.
    assert_eq!(
        problem_of(&with_versions(versions(1, 1))),
        broken(wrong(
            "interpretation",
            "versions not all the first (the first is written as no key)"
        ))
    );
    let rows = [
        (0, 1, "space"),
        (1, 0, "comparison"),
        (0, 0, "space"),
        (-1, 1, "space"),
        (1, -1, "comparison"),
        (ABOVE_VERSION, 1, "space"),
        (1, ABOVE_VERSION, "comparison"),
        (i64::MAX, 1, "space"),
        (1, i64::MIN, "comparison"),
        (ABOVE_VERSION, 0, "space"),
    ];
    for (space, comparison, key) in rows {
        assert_eq!(
            problem_of(&with_versions(versions(space, comparison))),
            broken(bad_version(key)),
            "{space} {comparison}"
        );
    }
}

#[test]
fn a_version_that_is_no_number_or_a_map_that_is_not_one_is_told_by_its_type() {
    let space = map([("space", flag()), ("comparison", int(0))]);
    assert_eq!(
        problem_of(&with_versions(space)),
        broken(wrong("space", "a whole number"))
    );
    let comparison = map([("space", int(2)), ("comparison", s("1"))]);
    assert_eq!(
        problem_of(&with_versions(comparison)),
        broken(wrong("comparison", "a whole number"))
    );
    for other in [flag(), int(2), s("2"), Canon::Null, texts(&["2"])] {
        assert_eq!(
            problem_of(&with_versions(other.clone())),
            broken(wrong("interpretation", "a map of a space and a comparison")),
            "{other:?}"
        );
    }
}

#[test]
fn the_version_of_the_interpretation_of_an_approval_is_2_and_above_and_is_a_whole_number() {
    for version in [2, 3, 7, LARGEST_VERSION] {
        let canon = set(&valid("approve"), &["interpretation"], int(version));
        assert_written_back_as_it_is(&canon, &format!("{version}"));
    }
    // The first is written as no key, so a record that writes it was not made here.
    assert_eq!(
        problem_of(&set(&valid("approve"), &["interpretation"], int(1))),
        broken(wrong(
            "interpretation",
            "a version after the first (the first is written as no key)"
        ))
    );
    for version in [0, -1, ABOVE_VERSION, i64::MAX, i64::MIN] {
        assert_eq!(
            problem_of(&set(&valid("approve"), &["interpretation"], int(version))),
            broken(bad_version("interpretation")),
            "{version}"
        );
    }
    for other in [flag(), s("2"), Canon::Null, texts(&["2"]), versions(2, 1)] {
        assert_eq!(
            problem_of(&set(&valid("approve"), &["interpretation"], other.clone())),
            broken(wrong("interpretation", "a whole number")),
            "{other:?}"
        );
    }
}

#[test]
fn the_versions_a_declaration_of_a_reinterpretation_raises_from_and_to_are_1_and_above() {
    let reinterpreted = valid("reinterpreted");
    for bad in [0, -1, ABOVE_VERSION, i64::MAX, i64::MIN] {
        for (pin, key) in [("0", "from"), ("0", "to"), ("1", "from"), ("1", "to")] {
            assert_eq!(
                problem_of(&set(&reinterpreted, &["pins", pin, key], int(bad))),
                broken(bad_version(key)),
                "pin {pin} {key} {bad}"
            );
        }
        for (key, inner) in [
            ("from", "space"),
            ("from", "comparison"),
            ("to", "space"),
            ("to", "comparison"),
        ] {
            assert_eq!(
                problem_of(&set(&reinterpreted, &["pins", "2", key, inner], int(bad))),
                broken(bad_version(inner)),
                "pin 2 {key} {inner} {bad}"
            );
        }
    }
    // `from` is read before `to`.
    let both = set(
        &set(&reinterpreted, &["pins", "0", "to"], int(0)),
        &["pins", "0", "from"],
        int(0),
    );
    assert_eq!(problem_of(&both), broken(bad_version("from")));
}

// ---- identifiers ----------------------------------------------------------------------------

/// Where a record holds an identifier: the form, the place and the key a problem names.
fn id_places() -> [(&'static str, &'static [&'static str], &'static str); 17] {
    [
        ("approve", &["id"], "id"),
        ("approve", &["subject"], "subject"),
        ("approve", &["frame", "0", "target"], "target"),
        ("approve", &["amendment"], "amendment"),
        ("deprecate", &["amendment"], "amendment"),
        ("retire", &["amendment"], "amendment"),
        ("amendment", &["id"], "id"),
        ("amendment", &["docs", "0"], "docs"),
        ("revocation", &["id"], "id"),
        ("revocation", &["targets", "0"], "targets"),
        ("same_meaning_doc", &["subject", "id"], "id"),
        ("moved", &["id"], "id"),
        ("exempt_doc", &["subject"], "subject"),
        ("reinterpreted", &["approval"], "approval"),
        ("reinterpreted", &["pins", "1", "target"], "target"),
        ("reinterpreted_hashes", &["declaration"], "declaration"),
        ("reinterpreted_hashes", &["approval"], "approval"),
    ]
}

/// The text of an identifier with the digit of its version replaced.
fn id_of_version(id: &str, digit: char) -> String {
    let mut text = id.to_owned();
    text.replace_range(14..15, &digit.to_string());
    text
}

#[test]
fn an_identifier_is_read_in_the_one_form_it_is_written_wherever_a_record_holds_one() {
    for (form, path, key) in id_places() {
        let base = valid(form);
        let Canon::Str(id) = get(&base, path).clone() else {
            panic!("{form} {path:?} holds no text");
        };
        let simple = id.replace('-', "");
        let respelled = [
            simple.clone(),
            simple.to_uppercase(),
            id.to_uppercase(),
            format!("{{{id}}}"),
            format!("urn:uuid:{id}"),
            id_of_version(&id, '4').to_uppercase(),
        ];
        for text in respelled {
            assert_eq!(
                problem_of(&set(&base, path, s(&text))),
                broken(bad_value(key, ValueError::IdNotCanonical)),
                "{form} {path:?} {text}"
            );
        }
        for (digit, version) in [('0', 0), ('1', 1), ('4', 4), ('6', 6), ('8', 8), ('f', 15)] {
            assert_eq!(
                problem_of(&set(&base, path, s(&id_of_version(&id, digit)))),
                broken(bad_value(key, ValueError::IdNotV7 { version })),
                "{form} {path:?} {digit}"
            );
        }
        for text in [
            String::new(),
            "x".to_owned(),
            id[..35].to_owned(),
            format!("{id}0"),
            format!(" {id}"),
            id.replace('-', "_"),
        ] {
            match problem_of(&set(&base, path, s(&text))) {
                RecordForm::Broken(RecordProblem::BadValue {
                    key: found,
                    source: ValueError::IdNotUuid(_),
                }) => assert_eq!(found, key, "{form} {path:?} {text:?}"),
                other => panic!("{form} {path:?} {text:?}: {other:?}"),
            }
        }
        // Whatever the variant says, an identifier of version 7 is taken.
        for variant in ['0', '3', 'b', 'c', 'f'] {
            let mut text = id.clone();
            text.replace_range(19..20, &variant.to_string());
            assert_read(
                &set(&base, path, s(&text)),
                &format!("{form} {path:?} {text}"),
            );
        }
    }
}

// ---- hashes ---------------------------------------------------------------------------------

/// Where a record holds the hash of a document or of an artifact: the form, the place
/// and the key a problem names.
fn hash_places() -> [(&'static str, &'static [&'static str], &'static str); 10] {
    [
        ("approve", &["seen"], "seen"),
        ("approve", &["frame", "0", "hash"], "hash"),
        ("approve", &["artifacts", "0", "hash"], "hash"),
        ("deny", &["seen"], "seen"),
        ("retire", &["seen", "hash"], "hash"),
        ("same_meaning_doc", &["from", "0"], "from"),
        ("same_meaning_doc", &["to"], "to"),
        ("same_meaning_artifact", &["from", "0"], "from"),
        ("same_meaning_artifact", &["to"], "to"),
        ("reinterpreted_hashes", &["pins", "1", "hash"], "hash"),
    ]
}

#[test]
fn a_hash_is_read_in_the_one_form_it_is_written_wherever_a_record_holds_one() {
    // A digest with a letter in it, so that its capitals are another text.
    let digest = hash(10)[7..].to_owned();
    for (form, path, key) in hash_places() {
        let base = valid(form);
        assert_read(&set(&base, path, s(&hash(9))), &format!("{form} {path:?}"));
        // Not of the scheme this reader knows: a hash of a newer form, whatever the length.
        for text in [
            String::new(),
            "sha256".to_owned(),
            digest.clone(),
            format!("SHA256:{digest}"),
            format!("sha256-{digest}"),
            format!(" sha256:{digest}"),
            format!("blake3:{digest}"),
            "blake3:00".to_owned(),
        ] {
            assert_eq!(
                problem_of(&set(&base, path, s(&text))),
                newer(bad_value(key, ValueError::HashPrefix)),
                "{form} {path:?} {text:?}"
            );
        }
        // Of the scheme, and not 64 bytes long: told by the length, whatever the characters.
        for len in [0, 1, 63, 65, 128] {
            let text = format!("sha256:{}", "Z".repeat(len));
            assert_eq!(
                problem_of(&set(&base, path, s(&text))),
                broken(bad_value(key, ValueError::HashLength { len })),
                "{form} {path:?} {len}"
            );
        }
        // Of the scheme, 64 bytes long, and not lowercase hex.
        let wide = format!("sha256:{}", "\u{e9}".repeat(32));
        for text in [
            format!("sha256:{}", digest.to_uppercase()),
            format!("sha256:{}g", &digest[..63]),
            format!("sha256:{} ", &digest[..63]),
            wide,
        ] {
            assert_eq!(
                problem_of(&set(&base, path, s(&text))),
                broken(bad_value(key, ValueError::HashNotLowerHex)),
                "{form} {path:?} {text:?}"
            );
        }
    }
}

// ---- opaque values --------------------------------------------------------------------------

/// Where a record holds a content address or a revision: the form, the place and the key a
/// problem names.
fn opaque_places() -> [(&'static str, &'static [&'static str], &'static str); 5] {
    [
        ("approve", &["seen_address"], "seen_address"),
        ("approve", &["revision"], "revision"),
        ("approve", &["frame", "0", "address"], "address"),
        ("approve", &["artifacts", "0", "address"], "address"),
        ("reinterpreted_hashes", &["pins", "1", "address"], "address"),
    ]
}

#[test]
fn an_opaque_value_is_a_text_with_no_white_space_and_no_control_character() {
    let taken = [
        "a",
        "\u{e9}",
        "\u{200b}",
        "\u{feff}",
        "\u{2060}",
        "sha256:ab",
        "a/b.c-d_e",
        "a:b@c",
    ];
    let refused = [
        " ", "a b", "a\tb", "a\nb", "\u{a0}", "\u{85}", "\u{2028}", "\u{3000}", "\u{7f}", "\u{80}",
        "\u{9f}", "a\0",
    ];
    for (form, path, key) in opaque_places() {
        let base = valid(form);
        for text in taken {
            assert_written_back_as_it_is(&set(&base, path, s(text)), &format!("{form} {text:?}"));
        }
        for text in refused {
            assert_eq!(
                problem_of(&set(&base, path, s(text))),
                broken(bad_opaque(key, OpaqueProblem::BadChar)),
                "{form} {key} {text:?}"
            );
        }
        assert_eq!(
            problem_of(&set(&base, path, s(""))),
            broken(bad_opaque(key, OpaqueProblem::Empty)),
            "{form} {key}"
        );
        for other in [flag(), int(1), Canon::Null, texts(&["a"])] {
            assert_eq!(
                problem_of(&set(&base, path, other.clone())),
                broken(wrong(key, "a text")),
                "{form} {key} {other:?}"
            );
        }
        // The key may be left out.
        assert_read(&remove(&base, path), &format!("{form} {key} left out"));
    }
}

// ---- who answers for a record, and why -------------------------------------------------------

#[test]
fn a_name_of_a_person_is_one_short_line_and_is_kept_trimmed() {
    let long = "a".repeat(129);
    let long_wide = "\u{e9}".repeat(129);
    for key in ["actor", "ran_by"] {
        // The name this key holds in the example, so that a name set here is told apart.
        let other = if key == "actor" { "Alice" } else { "bot" };
        let base = valid("approve");
        for text in ["", " ", "\t\n", "\u{a0}", "\u{85}", "\u{3000}"] {
            assert_eq!(
                problem_of(&set(&base, &[key], s(text))),
                broken(bad_value(key, ValueError::ActorEmpty)),
                "{key} {text:?}"
            );
        }
        for text in [
            "a\nb",
            "a\u{7}",
            "a\u{85}b",
            "a\tb",
            long.as_str(),
            long_wide.as_str(),
        ] {
            assert_eq!(
                problem_of(&set(&base, &[key], s(text))),
                broken(bad_value(key, ValueError::ActorBadShape)),
                "{key} {:?}",
                text.len()
            );
        }
        for text in [
            "a".repeat(128),
            "\u{e9}".repeat(128),
            "\u{200b}".to_owned(),
            "a b".to_owned(),
        ] {
            assert_read(&set(&base, &[key], s(&text)), &format!("{key} {text:?}"));
        }
        // A name is trimmed when it is read, so it is not written as it was.
        let padded = set(&base, &[key], s(&format!("  {other}2 \u{a0}")));
        let record = Record::from_canon(&padded).expect("a padded name is read");
        assert_eq!(
            get(&record.to_canon(), &[key]),
            &s(&format!("{other}2")),
            "{key}"
        );
    }
}

#[test]
fn who_ran_the_command_is_not_the_one_who_answers() {
    let base = valid("approve");
    let same = broken(RecordProblem::RanByIsActor {
        name: "Alice".to_owned(),
    });
    assert_eq!(problem_of(&set(&base, &["ran_by"], s("Alice"))), same);
    assert_eq!(problem_of(&set(&base, &["ran_by"], s("  Alice "))), same);
    assert_eq!(
        problem_of(&set(&base, &["actor"], s("bot"))),
        broken(RecordProblem::RanByIsActor {
            name: "bot".to_owned()
        })
    );
    // It is told after the identifier and the names are read, and before the time and the
    // reason.
    let same_name = set(&base, &["ran_by"], s("Alice"));
    assert_eq!(problem_of(&set(&same_name, &["at"], flag())), same);
    assert_eq!(problem_of(&set(&same_name, &["reason"], flag())), same);
    assert_eq!(
        problem_of(&set(&same_name, &["id"], flag())),
        broken(wrong("id", "a text"))
    );
    assert_eq!(
        problem_of(&set(&set(&same_name, &["actor"], s("")), &["id"], s(OTHER))),
        broken(bad_value("actor", ValueError::ActorEmpty))
    );
    // `ran_by` may be left out.
    assert_read(&remove(&base, &["ran_by"]), "no ran_by");
}

#[test]
fn the_reason_of_a_decision_may_be_null_and_the_reason_of_another_record_may_not() {
    let blank = ["", " ", "\n", "\t \n", "\u{a0}", "\u{2028}", "\u{3000}"];
    let taken = ["a", " a ", "a\nb", "\u{200b}", "\u{feff}", "\0"];
    let approve = valid("approve");
    assert_written_back_as_it_is(&set(&approve, &["reason"], Canon::Null), "no reason");
    assert_eq!(
        problem_of(&set(&approve, &["reason"], flag())),
        broken(wrong("reason", "a text or null"))
    );
    for form in [
        "approve",
        "revocation",
        "moved",
        "same_meaning_doc",
        "exempt_doc",
        "amendment",
    ] {
        let base = valid(form);
        for text in blank {
            assert_eq!(
                problem_of(&set(&base, &["reason"], s(text))),
                broken(bad_value("reason", ValueError::BlankText)),
                "{form} {text:?}"
            );
        }
        for text in taken {
            assert_written_back_as_it_is(
                &set(&base, &["reason"], s(text)),
                &format!("{form} {text:?}"),
            );
        }
    }
    for form in [
        "revocation",
        "moved",
        "same_meaning_doc",
        "exempt_doc",
        "amendment",
    ] {
        assert_eq!(
            problem_of(&set(&valid(form), &["reason"], Canon::Null)),
            broken(wrong("reason", "a text")),
            "{form}"
        );
    }
}

// ---- lists that are empty, and lists that repeat ----------------------------------------------

#[test]
fn a_list_that_must_have_an_item_is_told_so_when_it_is_empty() {
    assert_eq!(
        problem_of(&set(&valid("revocation"), &["targets"], list([]))),
        broken(RecordProblem::EmptyTargets)
    );
    assert_eq!(
        problem_of(&set(&valid("amendment"), &["docs"], list([]))),
        broken(RecordProblem::EmptyDocs)
    );
    // The documents of an amendment are not read as a set: one named twice is refused.
    assert_eq!(
        problem_of(&set(
            &valid("amendment"),
            &["docs"],
            list([s(SUBJECT), s(SUBJECT)])
        )),
        broken(RecordProblem::DocsRepeated)
    );
    for form in ["same_meaning_doc", "same_meaning_artifact"] {
        assert_eq!(
            problem_of(&set(&valid(form), &["from"], list([]))),
            broken(RecordProblem::EmptyFrom),
            "{form}"
        );
    }
    assert_eq!(
        problem_of(&set(&valid("reinterpreted"), &["pins"], list([]))),
        broken(wrong("pins", "a list of one pin or more"))
    );
    assert_eq!(
        problem_of(&set(&valid("reinterpreted_hashes"), &["pins"], list([]))),
        broken(wrong("pins", "a list of one entry or more"))
    );
    // A frame and the artifacts of an approval may be empty: it stands on nothing.
    assert_read(&set(&valid("approve"), &["frame"], list([])), "no frame");
    // An approval with no artifact is written with no key for them.
    let none = set(&valid("approve"), &["artifacts"], list([]));
    let record = Record::from_canon(&none).expect("an approval with no artifact is read");
    assert_eq!(record.to_canon(), remove(&valid("approve"), &["artifacts"]));
}

#[test]
fn a_list_that_is_a_set_is_read_once_and_in_order_and_written_so() {
    let written = |canon: &Canon, key: &str| {
        let record = Record::from_canon(canon).expect("a record is read");
        get(&record.to_canon(), &[key]).clone()
    };
    let targets = set(
        &valid("revocation"),
        &["targets"],
        Canon::list([s(OTHER), s(SUBJECT), s(OTHER)]),
    );
    assert_eq!(
        written(&targets, "targets"),
        Canon::list([s(SUBJECT), s(OTHER)])
    );
    let from = set(
        &valid("same_meaning_doc"),
        &["from"],
        Canon::list([s(&hash(4)), s(&hash(3)), s(&hash(4))]),
    );
    assert_eq!(
        written(&from, "from"),
        Canon::list([s(&hash(3)), s(&hash(4))])
    );
    let artifact = set(
        &valid("same_meaning_artifact"),
        &["from"],
        Canon::list([s(&hash(4)), s(&hash(3)), s(&hash(4))]),
    );
    assert_eq!(
        written(&artifact, "from"),
        Canon::list([s(&hash(3)), s(&hash(4))])
    );
    // A pin written twice is one pin.
    let twice = set(
        &valid("approve"),
        &["artifacts"],
        Canon::list([artifact_pin(), artifact_pin()]),
    );
    assert_eq!(written(&twice, "artifacts"), list([artifact_pin()]));
}

// ---- the rules a record has to keep -----------------------------------------------------------

/// The rule of a decision a record breaks, by its name.
fn rule_broken(canon: &Canon) -> &'static str {
    match problem_of(canon) {
        RecordForm::Broken(RecordProblem::Invariant(rule)) => match rule {
            DecisionProblem::ArtifactPinsTwice { .. } => "artifact pins twice",
            DecisionProblem::ExpiresNotAfter { .. } => "expires not after",
            DecisionProblem::FrameNamesSubject => "frame names subject",
            DecisionProblem::FramePinsTwice { .. } => "frame pins twice",
        },
        other => panic!("not a rule of a decision: {other:?}"),
    }
}

fn pins_twice(pin: &Canon) -> Canon {
    list([pin.clone(), set(pin, &["hash"], s(&hash(9)))])
}

#[test]
fn a_record_that_breaks_a_rule_of_a_decision_is_told_which_in_the_order_they_are_looked_for() {
    let approve = valid("approve");
    let artifacts_twice = set(&approve, &["artifacts"], pins_twice(&artifact_pin()));
    assert_eq!(rule_broken(&artifacts_twice), "artifact pins twice");
    let lapsed = set(&approve, &["expires"], int(0));
    assert_eq!(rule_broken(&lapsed), "expires not after");
    let names_subject = set(&approve, &["frame", "0", "target"], s(SUBJECT));
    assert_eq!(rule_broken(&names_subject), "frame names subject");
    let frame_twice = set(&approve, &["frame"], pins_twice(&frame_pin()));
    assert_eq!(rule_broken(&frame_twice), "frame pins twice");
    // An approval that lapses at the moment it is made lapsed already.
    let at_once = set(&approve, &["expires"], int(AT));
    assert_eq!(rule_broken(&at_once), "expires not after");
    // Each is told before the next.
    let all = set(
        &set(
            &set(&approve, &["artifacts"], pins_twice(&artifact_pin())),
            &["expires"],
            int(0),
        ),
        &["frame"],
        pins_twice(&set(&frame_pin(), &["target"], s(SUBJECT))),
    );
    assert_eq!(rule_broken(&all), "artifact pins twice");
    let without_artifacts = set(&all, &["artifacts"], list([artifact_pin()]));
    assert_eq!(rule_broken(&without_artifacts), "expires not after");
    let not_lapsed = set(&without_artifacts, &["expires"], Canon::Null);
    assert_eq!(rule_broken(&not_lapsed), "frame names subject");
    let without_subject = set(&not_lapsed, &["frame"], pins_twice(&frame_pin()));
    assert_eq!(rule_broken(&without_subject), "frame pins twice");
    // A value that is no value is told before a rule is looked at: the book is read
    // last of them, and still before the rules.
    assert_eq!(
        problem_of(&set(&lapsed, &["book"], s("Finding"))),
        broken(RecordProblem::BadName(NameProblem::BadChar { ch: 'F' }))
    );
    assert_eq!(
        problem_of(&set(&lapsed, &["seen_address"], s(""))),
        broken(bad_opaque("seen_address", OpaqueProblem::Empty))
    );
}

#[test]
fn a_declaration_that_breaks_its_own_rule_is_told_by_the_kind_of_the_declaration() {
    let moved = set(&valid("moved"), &["to"], s("src/old.rs"));
    assert!(matches!(
        problem_of(&moved),
        RecordForm::Broken(RecordProblem::Moved(_))
    ));
    let doc = set(&valid("same_meaning_doc"), &["from"], list([s(&hash(2))]));
    assert!(matches!(
        problem_of(&doc),
        RecordForm::Broken(RecordProblem::SameMeaning(_))
    ));
    let artifact = set(
        &valid("same_meaning_artifact"),
        &["from"],
        list([s(&hash(2))]),
    );
    assert!(matches!(
        problem_of(&artifact),
        RecordForm::Broken(RecordProblem::SameMeaning(_))
    ));
}
