//! Tests of the cut of the answer of `doctor`: the first findings of each kind are
//! shown (a tie of the kinds that are ranked is shown whole), the totals are told, and
//! `--all` shows every one; and of the line of text of each kind.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroUsize;

use whyshelf_core::app::shelf::{DoctorReport, Health, Names};
use whyshelf_core::domain::id::{DocId, EntityId};
use whyshelf_core::domain::nonempty::NonBlank;
use whyshelf_core::domain::shelf::artifact::{ArtifactKey, ArtifactName, Space};
use whyshelf_core::domain::shelf::doc::DocKey;
use whyshelf_core::domain::shelf::doctor::{Finding, Findings, WholeListing};
use whyshelf_core::domain::shelf::schema::{BookName, EntryName, KeyPattern};
use whyshelf_core::domain::shelf::stats::Origin;

use super::doctor::FindingOut;
use super::*;

fn file(name: &str) -> ArtifactKey {
    ArtifactKey::new(
        Space::new("file").unwrap(),
        ArtifactName::new(name).unwrap(),
    )
}

/// The `n`th finding of `again_undeclared`: the more n, the less it costs.
fn again(n: usize) -> Finding {
    Finding::AgainUndeclared {
        origin: Origin::Artifact(file(&format!("f{n:02}.rs"))),
        count: 100 - n,
    }
}

fn absent() -> Finding {
    Finding::Absent {
        name: file("gone.rs"),
        documents: BTreeSet::new(),
    }
}

fn report(findings: Vec<Finding>) -> DoctorReport {
    DoctorReport {
        findings: Findings {
            findings,
            not_asked_spaces: Vec::new(),
        },
        names: Names::default(),
        health: Health::default(),
        exemption_records: 0,
        notice: whyshelf_core::domain::shelf::store::StoreNotice::Quiet,
    }
}

/// The artifacts the findings of `again_undeclared` of an answer name, in order.
fn told(out: &DoctorOut) -> Vec<String> {
    out.findings
        .iter()
        .filter_map(|finding| match finding {
            FindingOut::AgainUndeclared { origin, .. } => match origin {
                ChangedOut::Artifact(named) => Some(named.name.clone()),
                ChangedOut::Doc(_) => None,
            },
            _ => None,
        })
        .collect()
}

#[test]
fn twenty_one_findings_of_a_kind_show_twenty_with_a_total_of_twenty_one() {
    let mut findings: Vec<Finding> = (0..21).map(again).collect();
    findings.push(absent());
    let out = doctor(&report(findings), NextRoot::Given("books"), false);

    // The first twenty of the kind, in the order they came; the other kind is not cut.
    let shown = told(&out);
    assert_eq!(shown.len(), 20);
    assert_eq!(shown[0], "f00.rs");
    assert_eq!(shown[19], "f19.rs");
    assert_eq!(out.findings.len(), 21);
    assert!(matches!(
        out.findings.last(),
        Some(FindingOut::Absent { .. })
    ));

    let counts = serde_json::to_value(&out.counts).unwrap();
    assert_eq!(
        counts["again_undeclared"],
        serde_json::json!({"total": 21, "shown": 20})
    );
    assert_eq!(
        counts["absent"],
        serde_json::json!({"total": 1, "shown": 1})
    );
    assert_eq!(
        counts["whole_files"],
        serde_json::json!({"total": 0, "shown": 0})
    );

    // The command that shows every one, with the root the run had, and the text
    // says how many were cut.
    assert_eq!(out.next, ["whyshelf --root=books doctor --all"]);
    assert!(
        out.drawing
            .contains("cut: 1 of 21 again_undeclared not shown"),
        "{}",
        out.drawing
    );
    assert!(out.drawing.contains("doctor --all"), "{}", out.drawing);
    assert!(!out.drawing.contains("absent not shown"), "{}", out.drawing);
}

#[test]
fn all_shows_every_finding_and_cuts_none() {
    let findings: Vec<Finding> = (0..21).map(again).collect();
    let out = doctor(&report(findings), NextRoot::Current, true);

    assert_eq!(told(&out).len(), 21);
    let counts = serde_json::to_value(&out.counts).unwrap();
    assert_eq!(
        counts["again_undeclared"],
        serde_json::json!({"total": 21, "shown": 21})
    );
    assert!(out.next.is_empty());
    assert!(!out.drawing.contains("cut:"), "{}", out.drawing);
}

#[test]
fn a_kind_of_exactly_twenty_is_not_cut_and_a_root_that_is_no_text_gives_no_command() {
    let twenty: Vec<Finding> = (0..20).map(again).collect();
    let out = doctor(&report(twenty), NextRoot::Current, false);
    assert_eq!(told(&out).len(), 20);
    assert!(out.next.is_empty());
    assert!(!out.drawing.contains("cut:"), "{}", out.drawing);

    // Cut, with no root to write the command with: it is told in words.
    let out = doctor(
        &report((0..21).map(again).collect()),
        NextRoot::NotText,
        false,
    );
    assert_eq!(told(&out).len(), 20);
    assert!(out.next.is_empty());
    assert!(
        out.drawing.contains("`--all` shows every one"),
        "{}",
        out.drawing
    );
}

fn docid(n: u8) -> DocId {
    DocId::new(
        format!("01900000-0000-7000-8000-0000000000{n:02x}")
            .parse::<EntityId>()
            .unwrap(),
    )
}

/// The `n`th finding of each kind, in the order of the answer; the more n, the less it
/// costs.
fn of_each_kind(n: usize) -> [Finding; 5] {
    let name = format!("f{n:02}.rs");
    [
        Finding::WholeFiles {
            doc: docid(1),
            link: EntryName::new("tests").unwrap(),
            file: file(&name),
            space: Space::new("other").unwrap(),
            listing: WholeListing::All,
            again: 100 - n,
        },
        Finding::Unlisted {
            file: file(&name),
            space: Space::new("other").unwrap(),
            why: NonBlank::new("too big").unwrap(),
        },
        again(n),
        Finding::SharedArtifact {
            artifact: file(&name),
            documents: BTreeSet::from([docid(1), docid(2)]),
            again: 100 - n,
        },
        Finding::Absent {
            name: file(&name),
            documents: BTreeSet::from([docid(1)]),
        },
    ]
}

fn rank(n: usize) -> NonZeroUsize {
    NonZeroUsize::new(n).unwrap()
}

/// One finding of each kind of the shape of the links, in the order of the answer, each
/// at the rank `at`.
fn of_each_shaped_kind(at: usize) -> [Finding; 4] {
    [
        Finding::LeftBehind {
            doc: docid(1),
            after: 7,
            below: 9,
            rank: rank(at),
        },
        Finding::DeepChain {
            top: docid(1),
            depth: 3,
            bottom: docid(2),
            rank: rank(at),
        },
        Finding::Wide {
            doc: docid(3),
            dependants: 5,
            below: 9,
            rank: rank(at),
        },
        Finding::OldTop {
            doc: docid(3),
            within: 2,
            depth: 3,
            below: 9,
            rank: rank(at),
        },
    ]
}

/// A report whose documents 1, 2 and 3 are `note:alpha`, `note:beta` and `note:gamma`.
fn named_report(findings: Vec<Finding>) -> DoctorReport {
    let key = |text: &str| DocKey {
        book: BookName::new("note").unwrap(),
        form: KeyPattern::Slug.parse(text).unwrap(),
    };
    let keys: BTreeMap<DocId, DocKey> = BTreeMap::from([
        (docid(1), key("alpha")),
        (docid(2), key("beta")),
        (docid(3), key("gamma")),
    ]);
    DoctorReport {
        names: Names::keyed(keys),
        ..report(findings)
    }
}

#[test]
fn the_drawing_of_each_kind_of_the_links_says_what_it_found_and_its_commands_name_the_document() {
    let findings: Vec<Finding> = of_each_shaped_kind(1).into();
    let out = doctor(&named_report(findings), NextRoot::Current, false);
    let lines: Vec<&str> = out.drawing.lines().collect();
    assert_eq!(
        lines,
        [
            "left behind: note:alpha is stood on by 7 documents approved after it, of 9 below it",
            "deep chain: note:alpha heads a chain of 3 links, down to note:beta",
            "wide: note:gamma is named by 5 documents directly, 9 below it",
            "read first: note:gamma is among the first 2 of the deepest (3 links), the widest (9 below) and the oldest approved",
        ]
    );
    // The commands name the document by its key.
    for finding in &out.findings {
        let next = match finding {
            FindingOut::LeftBehind { next, .. }
            | FindingOut::DeepChain { next, .. }
            | FindingOut::Wide { next, .. }
            | FindingOut::OldTop { next, .. } => next,
            other => panic!("not of the links: {other:?}"),
        };
        assert!(!next.is_empty(), "{finding:?}");
        assert!(
            next.iter().all(|command| command.contains("alpha")
                || command.contains("beta")
                || command.contains("gamma")),
            "{next:?}"
        );
    }
    // One of each is a document, a link, a document directly and a place: singular.
    let one = Finding::Wide {
        doc: docid(3),
        dependants: 1,
        below: 1,
        rank: rank(1),
    };
    let out = doctor(&named_report(vec![one]), NextRoot::Current, false);
    assert_eq!(
        out.drawing,
        "wide: note:gamma is named by 1 document directly, 1 below it\n"
    );
    // A document first in all three orders is said to be first.
    let first = Finding::OldTop {
        doc: docid(3),
        within: 1,
        depth: 1,
        below: 1,
        rank: rank(1),
    };
    let out = doctor(&named_report(vec![first]), NextRoot::Current, false);
    assert_eq!(
        out.drawing,
        "read first: note:gamma is first of the deepest (1 link), the widest (1 below) and the oldest approved\n"
    );
}

/// A finding of `wide` for the document `n` at the rank `at`.
fn wide_at(n: u8, at: usize) -> Finding {
    Finding::Wide {
        doc: docid(n),
        dependants: 1,
        below: 1,
        rank: rank(at),
    }
}

#[test]
fn a_tie_that_reaches_the_cut_is_shown_whole_and_the_ranks_after_it_are_cut() {
    // 18 findings of their own places, then 5 that share the 19th, then one after them.
    let mut findings: Vec<Finding> = (1..=18).map(|n| wide_at(n, usize::from(n))).collect();
    findings.extend((19..=23).map(|n| wide_at(n, 19)));
    findings.push(wide_at(24, 24));
    let out = doctor(&report(findings), NextRoot::Given("books"), false);

    assert_eq!(out.findings.len(), 23);
    let counts = serde_json::to_value(&out.counts).unwrap();
    assert_eq!(
        counts["wide"],
        serde_json::json!({"total": 24, "shown": 23})
    );
    assert_eq!(out.next, ["whyshelf --root=books doctor --all"]);
    assert!(
        out.drawing.contains(
            "cut: 1 of 24 wide not shown (the first in its order are above, a tie shown whole); `whyshelf --root=books doctor --all` shows every one"
        ),
        "{}",
        out.drawing
    );
    // A tie that starts at the cut itself is shown whole too, and nothing after it.
    let mut findings: Vec<Finding> = (1..=19).map(|n| wide_at(n, usize::from(n))).collect();
    findings.extend((20..=30).map(|n| wide_at(n, 20)));
    findings.push(wide_at(31, 31));
    let out = doctor(&report(findings), NextRoot::Current, false);
    assert_eq!(out.findings.len(), 30);
    // Every finding with `all`.
    let all = doctor(
        &report(vec![wide_at(1, 1), wide_at(2, 25)]),
        NextRoot::Current,
        true,
    );
    assert_eq!(all.findings.len(), 2);
    assert!(!all.drawing.contains("cut:"), "{}", all.drawing);
}

#[test]
fn the_word_of_each_kind_is_the_kind_its_finding_is_written_with() {
    let mut findings: Vec<Finding> = of_each_kind(0).into();
    findings.extend(of_each_shaped_kind(1));
    let out = serde_json::to_value(doctor(&report(findings), NextRoot::Current, true)).unwrap();

    // The `kind` tag each finding is written with, in the order of the answer.
    let tags: Vec<&str> = out["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["kind"].as_str().unwrap())
        .collect();
    assert_eq!(
        tags,
        [
            "whole_files",
            "unlisted",
            "again_undeclared",
            "shared_artifact",
            "absent",
            "left_behind",
            "deep_chain",
            "wide",
            "old_top"
        ]
    );
    // `counts` has a field of exactly each of those words, and counts each finding in
    // the field of its own.
    let counts = out["counts"].as_object().unwrap();
    let fields: BTreeSet<&str> = counts.keys().map(String::as_str).collect();
    assert_eq!(fields, tags.iter().copied().collect::<BTreeSet<_>>());
    for tag in tags {
        assert_eq!(
            counts[tag],
            serde_json::json!({"total": 1, "shown": 1}),
            "{tag}"
        );
    }
}

#[test]
fn the_text_says_what_was_cut_of_each_kind_by_the_word_of_its_tag() {
    let findings: Vec<Finding> = (0..21).flat_map(of_each_kind).collect();
    let out = doctor(&report(findings), NextRoot::Current, false);
    let json = serde_json::to_value(&out).unwrap();
    let tags: BTreeSet<&str> = json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["kind"].as_str().unwrap())
        .collect();
    assert_eq!(tags.len(), 5);
    for tag in tags {
        assert_eq!(
            json["counts"][tag],
            serde_json::json!({"total": 21, "shown": 20}),
            "{tag}"
        );
        assert!(
            out.drawing
                .contains(&format!("cut: 1 of 21 {tag} not shown")),
            "{tag}: {}",
            out.drawing
        );
    }
}

#[test]
fn a_file_named_whole_that_never_changed_under_an_approval_made_again_is_told_without_the_cost() {
    let whole = |again| Finding::WholeFiles {
        doc: docid(1),
        link: EntryName::new("tests").unwrap(),
        file: file("t.rs"),
        space: Space::new("other").unwrap(),
        listing: WholeListing::All,
        again,
    };
    let text = |again| doctor(&report(vec![whole(again)]), NextRoot::Current, true).drawing;
    let never = text(0);
    assert!(never.contains("names t.rs whole"), "{never}");
    assert!(!never.contains("changed under"), "{never}");
    assert!(!never.contains("approval"), "{never}");
    assert!(
        text(1).contains("; it changed under 1 approval made again"),
        "{}",
        text(1)
    );
    assert!(
        text(2).contains("; it changed under 2 approvals made again"),
        "{}",
        text(2)
    );
}
