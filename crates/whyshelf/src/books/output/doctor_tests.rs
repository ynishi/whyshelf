//! Tests of the cut of the answer of `doctor`: the first findings of each kind are
//! shown, the totals are told, and `--all` shows every one.

use std::collections::BTreeSet;

use whyshelf_core::app::shelf::{DoctorReport, Health, Names};
use whyshelf_core::domain::id::{DocId, EntityId};
use whyshelf_core::domain::nonempty::NonBlank;
use whyshelf_core::domain::shelf::artifact::{ArtifactKey, ArtifactName, Space};
use whyshelf_core::domain::shelf::doctor::{Finding, Findings, WholeListing};
use whyshelf_core::domain::shelf::schema::EntryName;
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

#[test]
fn the_word_of_each_kind_is_the_kind_its_finding_is_written_with() {
    let findings: Vec<Finding> = of_each_kind(0).into();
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
            "absent"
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
