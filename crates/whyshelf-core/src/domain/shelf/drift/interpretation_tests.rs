//! The versions of the interpretation: what [`super::interpretation_of`] says of two
//! versions, where the versions come in the order of the questions of
//! [`super::edit_of`] and [`super::ArtifactDrift::of`], and the golden tables that
//! keep each owner's rule fixed under its version (a rule that changes with no new
//! version fails here).

use std::convert::Infallible;

use super::super::artifact::{
    ArtifactHash, ArtifactInterpretation, ArtifactSeen, Comparison, InterpretationVersion, Untold,
};
use super::super::build::{DocReading, RawValue};
use super::super::doc::{DOC_INTERPRETATION, DocHash};
use super::super::fixtures_tests::{docid, entries, lines, path, text};
use super::super::tags_fixtures_tests::tagged_shelf;
use super::{
    ArtifactChange, ArtifactDrift, ArtifactReinterpretation, Edit, InterpretationCheck,
    Interpretations, VersionChange, Versions, doc_drift, edit_of, interpretation_of,
};

fn v(n: u32) -> InterpretationVersion {
    InterpretationVersion::new(n).expect("a version is not 0")
}

fn artifact(space: u32, comparison: u32) -> ArtifactInterpretation {
    ArtifactInterpretation {
        space: v(space),
        comparison: v(comparison),
    }
}

fn change(pinned: u32, now: u32) -> VersionChange {
    VersionChange {
        pinned: v(pinned),
        now: v(now),
    }
}

fn hash(text: &str) -> ArtifactHash {
    ArtifactHash::of_content(text.as_bytes())
}

/// A join that must not be asked.
fn never<H>(_: &H, _: &H) -> Option<&'static str> {
    panic!("a declaration was asked")
}

fn declared<H>(_: &H, _: &H) -> Option<&'static str> {
    Some("declared")
}

#[test]
fn zero_is_no_version_and_the_first_is_one() {
    assert_eq!(InterpretationVersion::new(0), None);
    assert_eq!(InterpretationVersion::FIRST.get(), 1);
    assert!(ArtifactInterpretation::FIRST.is_first());
    assert!(!artifact(1, 2).is_first());
}

#[test]
fn a_document_version_is_current_older_or_newer() {
    assert_eq!(interpretation_of(v(1), v(1)), InterpretationCheck::Current);
    assert_eq!(
        interpretation_of(v(1), v(2)),
        InterpretationCheck::Older(change(1, 2))
    );
    assert_eq!(
        interpretation_of(v(3), v(2)),
        InterpretationCheck::Newer(change(3, 2))
    );
}

#[test]
fn an_artifact_compares_its_space_and_its_comparison_and_newer_wins() {
    let rows = [
        (artifact(1, 1), artifact(1, 1), InterpretationCheck::Current),
        (
            artifact(1, 1),
            artifact(2, 1),
            InterpretationCheck::Older(ArtifactReinterpretation::Space(change(1, 2))),
        ),
        (
            artifact(1, 1),
            artifact(1, 2),
            InterpretationCheck::Older(ArtifactReinterpretation::Comparison(change(1, 2))),
        ),
        (
            artifact(1, 1),
            artifact(2, 3),
            InterpretationCheck::Older(ArtifactReinterpretation::Both {
                space: change(1, 2),
                comparison: change(1, 3),
            }),
        ),
        (
            artifact(2, 2),
            artifact(1, 1),
            InterpretationCheck::Newer(ArtifactReinterpretation::Both {
                space: change(2, 1),
                comparison: change(2, 1),
            }),
        ),
        // One newer and one older: newer, with only the newer one.
        (
            artifact(2, 1),
            artifact(1, 2),
            InterpretationCheck::Newer(ArtifactReinterpretation::Space(change(2, 1))),
        ),
        (
            artifact(1, 3),
            artifact(2, 2),
            InterpretationCheck::Newer(ArtifactReinterpretation::Comparison(change(3, 2))),
        ),
    ];
    for (pinned, now, expected) in rows {
        assert_eq!(
            interpretation_of(pinned, now),
            expected,
            "{pinned:?} {now:?}"
        );
    }
}

#[test]
fn a_same_hash_carries_its_versions_and_asks_no_declaration() {
    let a = hash("a");
    let older = Versions {
        pinned: v(1),
        now: Some(v(2)),
    };
    let same: Edit<ArtifactHash, &str, InterpretationVersion> = edit_of(a, a, older, never);
    assert_eq!(
        same,
        Edit::Same {
            then: a,
            interpretation: InterpretationCheck::Older(change(1, 2)),
        }
    );
}

#[test]
fn a_hash_that_differs_under_an_older_version_is_reinterpreted_whatever_is_declared() {
    let (a, b) = (hash("a"), hash("b"));
    let older = Versions {
        pinned: v(1),
        now: Some(v(2)),
    };
    let edit = edit_of(a, b, older, never);
    assert_eq!(
        edit,
        Edit::Reinterpreted {
            then: a,
            now: b,
            changed: change(1, 2),
        }
    );
    assert_eq!((edit.then(), edit.now()), (a, b));
    // Under the version it was made under, the declarations are asked.
    let current = Versions {
        pinned: v(2),
        now: Some(v(2)),
    };
    assert_eq!(
        edit_of(a, b, current, declared),
        Edit::KeptMeaning {
            then: a,
            now: b,
            declared: "declared",
        }
    );
    // With no version of this build to compare, nothing is older: an edit.
    let untold = Versions {
        pinned: v(1),
        now: None,
    };
    let edited: Edit<ArtifactHash, Infallible, InterpretationVersion> =
        edit_of(a, b, untold, |_, _| None);
    assert_eq!(edited, Edit::Edited { then: a, now: b });
}

#[test]
fn a_document_or_an_upstream_pinned_under_an_older_version_is_reinterpreted() {
    let then = doc_hash("then");
    let now = doc_hash("now");
    let older = Versions {
        pinned: v(1),
        now: Some(v(2)),
    };
    let drift: Result<_, ()> = doc_drift(then, Ok(now), older, never);
    assert_eq!(
        drift,
        Ok(Edit::Reinterpreted {
            then,
            now,
            changed: change(1, 2),
        })
    );
    // A document that is not valid is not valid, whatever the versions.
    let gone: Result<Edit<DocHash, &str, InterpretationVersion>, &str> =
        doc_drift(then, Err("gone"), older, never);
    assert_eq!(gone, Err("gone"));
}

/// A row of what an artifact comes to: what was pinned, what is there now, the
/// comparison its link declares now, and what it comes to.
type Row<'u> = (
    ArtifactSeen,
    Result<ArtifactSeen, &'u Untold>,
    &'u Comparison,
    ArtifactDrift<&'static str>,
);

#[test]
fn an_artifact_asks_untold_then_gone_or_arrived_then_remade_then_the_versions() {
    let (a, b) = (hash("a"), hash("b"));
    let untold = Untold::NoAnswer;
    let present = ArtifactSeen::Present(a);
    let bytes = Comparison::Bytes;
    let older = Versions {
        pinned: artifact(1, 1),
        now: Some(artifact(2, 1)),
    };
    let rows: [Row<'_>; 5] = [
        (
            present,
            Err(&untold),
            &bytes,
            ArtifactDrift::Change(ArtifactChange::Untold(Untold::NoAnswer)),
        ),
        (
            present,
            Ok(ArtifactSeen::Absent),
            &bytes,
            ArtifactDrift::Change(ArtifactChange::Gone { then: a }),
        ),
        (
            ArtifactSeen::Absent,
            Ok(ArtifactSeen::Present(b)),
            &bytes,
            ArtifactDrift::Change(ArtifactChange::Arrived { now: b }),
        ),
        (
            present,
            Ok(ArtifactSeen::Present(b)),
            &Comparison::Presence,
            ArtifactDrift::Remade {
                now: Comparison::Presence,
            },
        ),
        (
            present,
            Ok(ArtifactSeen::Present(b)),
            &bytes,
            ArtifactDrift::Change(ArtifactChange::Content(Edit::Reinterpreted {
                then: a,
                now: b,
                changed: ArtifactReinterpretation::Space(change(1, 2)),
            })),
        ),
    ];
    for (seen, now, declared_now, expected) in rows {
        assert_eq!(
            ArtifactDrift::of(seen, &bytes, now, declared_now, older, declared),
            expected,
            "{seen:?} {now:?} {declared_now:?}"
        );
    }
}

#[test]
fn this_builds_versions_are_the_documents_and_each_spaces_with_the_comparisons() {
    let space = super::super::fixtures_tests::file_space();
    let versions = Interpretations::new(
        [(space.clone(), v(3))].into_iter().collect(),
        super::super::artifact::KeptInterpretations::new(),
    );
    assert_eq!(versions.doc(), DOC_INTERPRETATION);
    assert_eq!(versions.space(&space), Some(v(3)));
    assert_eq!(
        versions.artifact(&space, &lines(&["#"])),
        Some(ArtifactInterpretation {
            space: v(3),
            comparison: lines(&[]).interpretation(),
        })
    );
    assert_eq!(Interpretations::default().space(&space), None);
    assert_eq!(
        Interpretations::default().artifact(&space, &Comparison::Bytes),
        None
    );
}

// The golden tables. Each row is (version, fixture, hash): the hash the rule of that
// version makes of the fixture. The rows are only ever added to: when a rule changes,
// its owner's version goes up and the rows of the new version are added beside the
// old ones, which stay.

/// A document of the book `finding` with these entries (besides `id`, `key` and a
/// title) and this body.
fn finding(extra: &[(&str, RawValue)], body: &str) -> DocReading {
    let mut all = entries(extra);
    all.insert("id".to_owned(), text(&docid(1).to_string()));
    all.insert("key".to_owned(), text("FR-1"));
    all.entry("title".to_owned())
        .or_insert_with(|| text("title"));
    DocReading::Parsed {
        origin: path("findings/fr-1.md"),
        entries: all,
        body: body.to_owned(),
    }
}

/// The hash of a document of the book `finding`, which also declares the field `about`
/// of tags (an optional field, so a document that does not write it is as it was).
fn hash_of(reading: DocReading) -> DocHash {
    *tagged_shelf(vec![reading])
        .doc(docid(1))
        .expect("the fixture is a valid document")
        .hash()
}

fn doc_hash(title: &str) -> DocHash {
    hash_of(finding(&[("title", text(title))], "body\n"))
}

/// The fixtures of a document's rule: each type of value of the front matter, and the
/// normalization of the body.
fn doc_fixtures() -> Vec<(&'static str, DocReading)> {
    vec![
        ("plain", finding(&[], "body\n")),
        ("text", finding(&[("note", text(" a\nb "))], "body\n")),
        (
            "integer",
            finding(&[("count", RawValue::Integer(-12))], "body\n"),
        ),
        ("bool", finding(&[("flag", RawValue::Bool(true))], "body\n")),
        (
            "list",
            finding(
                &[("tags", RawValue::List(vec!["b".to_owned(), "a".to_owned()]))],
                "body\n",
            ),
        ),
        ("enum", finding(&[("level", text("high"))], "body\n")),
        // The words in an order that is not the order of the words: the hash is of the
        // words sorted.
        (
            "tags",
            finding(
                &[(
                    "about",
                    RawValue::List(vec!["ledger".to_owned(), "gate".to_owned()]),
                )],
                "body\n",
            ),
        ),
        (
            "links",
            finding(
                &[("base", RawValue::List(vec!["FR-1".to_owned()]))],
                "body\n",
            ),
        ),
        ("null", finding(&[("note", RawValue::Null)], "body\n")),
        ("normalized", finding(&[], "a  \t\r\nb\rc\n\n\n")),
        ("empty_body", finding(&[], "")),
    ]
}

/// The hashes of a document's rule, by version. Append only.
const DOC_GOLDEN: &[(u32, &str, &str)] = &[
    (
        1,
        "plain",
        "sha256:6c6f075672a60a0429d5192c0d014bdc539eb86266c67d60ce1a8fdf3cfbb34d",
    ),
    (
        1,
        "text",
        "sha256:13b56ff6fab5f23e318fb302777c283ae45e37eceb437667bce175770f202e62",
    ),
    (
        1,
        "integer",
        "sha256:ac5ffece57cb85eb2c8307206aeabe1e6b57a3fac1803bd3888d74ccde66dcb7",
    ),
    (
        1,
        "bool",
        "sha256:69904836dc981c47d55fa1bffe4ec7d2c9c29104f8e57edd8d17300e0997dcd3",
    ),
    (
        1,
        "list",
        "sha256:f7bb8ee3d45cbbd7582a5edbaca58c6f26ebb641936f7c27c890acfb586fa486",
    ),
    (
        1,
        "enum",
        "sha256:270584393778b62a1735063a2d42013601e1e167798f9d1dc9bd74b6ba1ef391",
    ),
    // Under this rule the link and the value that is none come to the hash of
    // `plain`.
    (
        1,
        "links",
        "sha256:6c6f075672a60a0429d5192c0d014bdc539eb86266c67d60ce1a8fdf3cfbb34d",
    ),
    (
        1,
        "null",
        "sha256:6c6f075672a60a0429d5192c0d014bdc539eb86266c67d60ce1a8fdf3cfbb34d",
    ),
    (
        1,
        "normalized",
        "sha256:769f0e76fba5cb279447928d511c75fd7ae82f9021ffdb75ae00130a9c6f01c1",
    ),
    (
        1,
        "empty_body",
        "sha256:2c43009e283e29f2cb0ba278609a052d48e279787ccaf14dd3297ef665551333",
    ),
    (
        1,
        "tags",
        "sha256:682f2d3784c1410976ab7f133c42cb75697126c40c2217602655dd996d031148",
    ),
];

/// The input every comparison is golden for: lines with white space to collapse,
/// blank lines, lines a prefix leaves out, a byte that is not UTF-8 and a `\`.
const COMPARED: &[u8] = b"fn a() {}\r\n  // note\n\n# head\tline  \n\\x\xe9\n";

/// The comparisons of the golden: each kind, and `lines` with and without prefixes.
fn comparison_fixtures() -> Vec<(&'static str, Comparison)> {
    vec![
        ("bytes", Comparison::Bytes),
        ("lines", lines(&[])),
        ("lines_ignore", lines(&["//", "#"])),
        ("presence", Comparison::Presence),
    ]
}

/// The hashes of each comparison's rule of [`COMPARED`], by version. Append only.
const COMPARISON_GOLDEN: &[(u32, &str, &str)] = &[
    (
        1,
        "bytes",
        "sha256:2c13ef3ad78099a0b99653a583e5d57dbdbda5dd5ce6353772bb3d4d010bd839",
    ),
    (
        1,
        "lines",
        "sha256:493f6b19b2536bc11e5b3e9b1ec9328621d49f0b5d91e674e61825b1623b0d50",
    ),
    (
        1,
        "lines_ignore",
        "sha256:a6537402fa8b1f17da0e1e213a2671372cf5b011f1926a9ef982d9444c09e872",
    ),
    (
        1,
        "presence",
        "sha256:e86fb6c6adb04d99ee15cc74f1959a203404f46b768a35dce19456d469a7bdc4",
    ),
];

/// That `table` has rows of every version from 1 to `now` (a row taken out fails), and
/// that the rows of `now` are what `made` makes of each fixture.
fn golden(
    owner: &str,
    table: &[(u32, &str, &str)],
    now_of: impl Fn(&str) -> InterpretationVersion,
    made: &[(&str, String)],
) {
    let mut wrong = Vec::new();
    for (fixture, hash) in made {
        let now = now_of(fixture).get();
        for version in 1..now {
            if !table.iter().any(|(v, f, _)| *v == version && f == fixture) {
                wrong.push(format!(
                    "no row of {fixture} for version {version}: the rows of every version are kept"
                ));
            }
        }
        let row = table
            .iter()
            .find(|(v, f, _)| *v == now && f == fixture)
            .map(|(_, _, hash)| *hash);
        if row != Some(hash.as_str()) {
            wrong.push(format!(
                "{fixture} under version {now} was {row:?}, now: ({now}, {fixture:?}, {hash:?}),"
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "{owner}: the interpretation changed: raise its version and add the rows of the new one, keeping the old\n{}",
        wrong.join("\n")
    );
}

#[test]
fn a_documents_rule_makes_the_hashes_of_its_version() {
    let made: Vec<(&str, String)> = doc_fixtures()
        .into_iter()
        .map(|(name, reading)| (name, hash_of(reading).to_string()))
        .collect();
    golden(DOC_OWNER, DOC_GOLDEN, |_| DOC_INTERPRETATION, &made);
}

#[test]
fn each_comparisons_rule_makes_the_hashes_of_its_version() {
    let fixtures = comparison_fixtures();
    let made: Vec<(&str, String)> = fixtures
        .iter()
        .map(|(name, comparison)| (*name, comparison.fingerprint(COMPARED).to_string()))
        .collect();
    let version_of = |fixture: &str| {
        fixtures
            .iter()
            .find(|(name, _)| *name == fixture)
            .map(|(_, comparison)| comparison.interpretation())
            .expect("a fixture of the table")
    };
    golden(COMPARISON_OWNER, COMPARISON_GOLDEN, version_of, &made);
}

/// The owner of [`DOC_GOLDEN`]: the name of its failures and of its record of what a
/// release shipped.
const DOC_OWNER: &str = "document";

/// The owner of [`COMPARISON_GOLDEN`], as [`DOC_OWNER`].
const COMPARISON_OWNER: &str = "comparison";

/// The rows of a golden table as the record of what a release shipped holds them: the
/// hash without its prefix.
fn shipped_rows(table: &[(u32, &str, &str)]) -> Vec<whyshelf_test_support::shipped::Row> {
    use whyshelf_test_support::shipped::Row;
    table
        .iter()
        .map(|&(version, fixture, hash)| {
            let hex = hash.strip_prefix("sha256:").expect("a hash of SHA-256");
            Row::of_hex(version, fixture, hex).expect("a row")
        })
        .collect()
}

#[test]
fn the_document_holds_its_shipped_rows() {
    use whyshelf_test_support::shipped::{OwnerName, hold_shipped};
    hold_shipped(
        OwnerName::new(DOC_OWNER).expect("a name"),
        &shipped_rows(DOC_GOLDEN),
    );
}

#[test]
fn each_comparison_holds_its_shipped_rows() {
    use whyshelf_test_support::shipped::{OwnerName, hold_shipped};
    hold_shipped(
        OwnerName::new(COMPARISON_OWNER).expect("a name"),
        &shipped_rows(COMPARISON_GOLDEN),
    );
}

#[test]
fn a_link_that_names_no_comparison_compares_bytes() {
    // The default is fixed once given, as a preset's values are: a link that writes no
    // `compare` reads as it always has.
    assert_eq!(Comparison::default(), Comparison::Bytes);
}
