//! Tests of freshness for the artifacts an approval pinned (rules A3 and A4).

use std::collections::BTreeMap;

use crate::domain::nonempty::NonBlank;
use crate::domain::shelf::artifact::{
    ArtifactHash, ArtifactReading, ArtifactReadings, ContentAddress, Revision,
};
use crate::domain::shelf::fixtures_tests::{
    by, docid, file_artifact, fr, jid, ledger, shelf_answered, shelf_with, sp_testing,
};
use crate::domain::shelf::ledger::{Decision, FrameRefusal, JudgedAt, Record, frame_approve};

use super::assess_unasked as assess;
use super::*;

fn h(text: &str) -> ArtifactHash {
    ArtifactHash::of_content(text.as_bytes())
}

/// The shelf of FR-1 and SP-2, which depends on FR-1 and is tested by `tests`, with
/// these artifacts.
fn spec_shelf(tests: &[&str], artifacts: &[(&str, Option<ArtifactHash>)]) -> Shelf {
    shelf_with(vec![fr(1, &[]), sp_testing(2, &["FR-1"], tests)], artifacts)
}

/// The ledger that approves FR-1, then SP-2, on `at_approval`, with addresses on
/// every file when `addressed`.
fn approved_on(at_approval: &Shelf, addressed: bool) -> Ledger {
    let mut records = Vec::new();
    for subject in [1u128, 2] {
        let so_far = ledger(records.clone());
        let mut frame = frame_approve(at_approval, &so_far, docid(subject)).unwrap();
        if addressed {
            let addresses: BTreeMap<_, _> = frame
                .files()
                .into_iter()
                .map(|f| {
                    let a = ContentAddress::from_validated(format!("blob:{f}")).unwrap();
                    (f, a)
                })
                .collect();
            let revision = Revision::from_validated("r1".to_owned()).unwrap();
            frame = frame.addressed(&addresses, &ArtifactReadings::new(), Some(revision));
        }
        records.push(Record::Decision(
            Decision::approve(
                jid(1000 + subject),
                frame,
                None,
                None,
                by(),
                JudgedAt::new(10),
                None,
            )
            .unwrap(),
        ));
    }
    ledger(records)
}

fn causes_of(assessment: &Assessment, n: u128) -> Vec<Cause> {
    match assessment.standing_of(docid(n)) {
        fresh if fresh.is_fresh_met() => Vec::new(),
        Standing::Approved {
            freshness: Freshness::Degraded(d),
            ..
        } => d.causes().iter().cloned().collect(),
        other => panic!("not an approval: {other:?}"),
    }
}

#[test]
fn an_artifact_that_is_unchanged_keeps_the_approval_fresh() {
    let s = spec_shelf(&["tests/a.rs"], &[("tests/a.rs", Some(h("a")))]);
    let l = approved_on(&s, false);
    assert!(causes_of(&assess(&s, &l, JudgedAt::new(100)), 2).is_empty());
}

#[test]
fn a_changed_artifact_makes_the_approval_stale_and_is_its_root() {
    let then = spec_shelf(&["tests/a.rs"], &[("tests/a.rs", Some(h("a")))]);
    let l = approved_on(&then, false);
    let now = spec_shelf(&["tests/a.rs"], &[("tests/a.rs", Some(h("b")))]);
    let assessment = assess(&now, &l, JudgedAt::new(100));
    let causes = causes_of(&assessment, 2);
    assert!(
        matches!(causes.as_slice(), [Cause::ArtifactChanged { pin, now }]
            if pin.pin().artifact() == &file_artifact("tests/a.rs") && *now == h("b")),
        "{causes:?}"
    );
    assert_eq!(causes[0].severity(), Severity::Stale);
    assert!(
        assessment
            .roots_of(docid(2))
            .iter()
            .any(|r| matches!(r.cause, Cause::ArtifactChanged { .. }))
    );
}

#[test]
fn an_artifact_that_went_breaks_the_approval() {
    let then = spec_shelf(&["tests/a.rs"], &[("tests/a.rs", Some(h("a")))]);
    let l = approved_on(&then, false);
    let now = spec_shelf(&["tests/a.rs"], &[]);
    let causes = causes_of(&assess(&now, &l, JudgedAt::new(100)), 2);
    assert!(
        matches!(causes.as_slice(), [Cause::ArtifactGone { .. }]),
        "{causes:?}"
    );
    assert_eq!(causes[0].severity(), Severity::Broken);
}

#[test]
fn an_artifact_absent_then_and_now_changes_nothing() {
    let then = spec_shelf(&["tests/a.rs"], &[]);
    let l = approved_on(&then, false);
    assert!(causes_of(&assess(&then, &l, JudgedAt::new(100)), 2).is_empty());
}

#[test]
fn an_artifact_that_arrived_makes_the_approval_stale() {
    let then = spec_shelf(&["tests/a.rs"], &[]);
    let l = approved_on(&then, false);
    let now = spec_shelf(&["tests/a.rs"], &[("tests/a.rs", Some(h("a")))]);
    let causes = causes_of(&assess(&now, &l, JudgedAt::new(100)), 2);
    assert!(
        matches!(causes.as_slice(), [Cause::ArtifactArrived { now, .. }] if *now == h("a")),
        "{causes:?}"
    );
    assert_eq!(causes[0].severity(), Severity::Stale);
}

#[test]
fn a_path_written_or_dropped_since_is_a_change_of_the_links_to_artifacts() {
    let then = spec_shelf(&["tests/a.rs"], &[("tests/a.rs", Some(h("a")))]);
    let l = approved_on(&then, false);
    let now = spec_shelf(
        &["tests/b.rs"],
        &[("tests/a.rs", Some(h("a"))), ("tests/b.rs", Some(h("b")))],
    );
    let causes = causes_of(&assess(&now, &l, JudgedAt::new(100)), 2);
    match causes.as_slice() {
        [
            Cause::ArtifactLinksChanged {
                link,
                added,
                removed,
            },
        ] => {
            assert_eq!(link.as_str(), "tests");
            assert_eq!(added, &vec![file_artifact("tests/b.rs")]);
            assert_eq!(removed, &vec![file_artifact("tests/a.rs")]);
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(causes[0].severity(), Severity::Stale);
}

#[test]
fn a_link_moved_to_another_space_names_each_artifact_in_its_own_space() {
    use crate::domain::shelf::artifact::{ArtifactKey, Space};
    use crate::domain::shelf::fixtures_tests::{decls, name, spaces};
    use crate::domain::shelf::schema::Schema;

    let then = spec_shelf(&["tests/a.rs"], &[("tests/a.rs", Some(h("a")))]);
    let l = approved_on(&then, false);
    // The declaration now puts `tests` in the space `other`, with the same name.
    let mut moved = decls();
    for link in &mut moved[1].links {
        if link.name == "tests" {
            link.space = Some("other".to_owned());
        }
    }
    let schema = Schema::validate(moved, &spaces()).unwrap();
    let other = Space::new("other").unwrap();
    let readings = vec![fr(1, &[]), sp_testing(2, &["FR-1"], &["tests/a.rs"])];
    let found: ArtifactReadings = [(
        other.clone(),
        name("tests/a.rs"),
        ArtifactReading::of_bytes(b"a", &Default::default(), None),
    )]
    .into_iter()
    .collect();
    let now = Shelf::build_listed(&schema, readings, &found);
    let causes = causes_of(&assess(&now, &l, JudgedAt::new(100)), 2);
    match causes.as_slice() {
        [Cause::ArtifactLinksChanged { added, removed, .. }] => {
            assert_eq!(added, &vec![ArtifactKey::new(other, name("tests/a.rs"))]);
            assert_eq!(removed, &vec![file_artifact("tests/a.rs")]);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_informs_link_to_an_artifact_changes_no_freshness() {
    let with_code = |hash: &str| {
        let mut spec = sp_testing(2, &["FR-1"], &[]);
        if let crate::domain::shelf::build::DocReading::Parsed { entries, .. } = &mut spec {
            entries.insert(
                "code".to_owned(),
                crate::domain::shelf::build::RawValue::List(vec!["src/a.rs".to_owned()]),
            );
        }
        shelf_with(vec![fr(1, &[]), spec], &[("src/a.rs", Some(h(hash)))])
    };
    let then = with_code("a");
    let l = approved_on(&then, false);
    assert!(causes_of(&assess(&with_code("b"), &l, JudgedAt::new(100)), 2).is_empty());
}

#[test]
fn addresses_and_revisions_never_change_a_freshness() {
    let then = spec_shelf(&["tests/a.rs"], &[("tests/a.rs", Some(h("a")))]);
    let now = spec_shelf(&["tests/a.rs"], &[("tests/a.rs", Some(h("b")))]);
    for when in [&then, &now] {
        let plain = assess(when, &approved_on(&then, false), JudgedAt::new(100));
        let addressed = assess(when, &approved_on(&then, true), JudgedAt::new(100));
        for n in [1, 2] {
            assert_eq!(
                plain.standing_of(docid(n)).kind(),
                addressed.standing_of(docid(n)).kind()
            );
        }
    }
}

/// The shelf of FR-1 and SP-2 whose `tests/a.rs` its adapter cannot tell about now.
fn untold() -> Shelf {
    shelf_answered(
        vec![fr(1, &[]), sp_testing(2, &["FR-1"], &["tests/a.rs"])],
        &[(
            "tests/a.rs",
            ArtifactReading::cannot_tell(NonBlank::new("offline").unwrap()),
        )],
    )
}

#[test]
fn a_pinned_artifact_that_cannot_be_told_now_is_a_notice_and_keeps_the_approval_fresh() {
    for then in [
        spec_shelf(&["tests/a.rs"], &[("tests/a.rs", Some(h("a")))]),
        spec_shelf(&["tests/a.rs"], &[]),
    ] {
        let l = approved_on(&then, false);
        let assessment = assess(&untold(), &l, JudgedAt::new(100));
        assert!(causes_of(&assessment, 2).is_empty());
        assert!(
            assessment.notices_of(docid(2)).iter().any(|n| matches!(
                n,
                Notice::ArtifactUnknown { link, artifact, why }
                    if link.as_str() == "tests" && *artifact == file_artifact("tests/a.rs")
                        && why.as_str() == "offline"
            )),
            "{:?}",
            assessment.notices_of(docid(2))
        );
    }
}

#[test]
fn an_approval_on_an_artifact_that_cannot_be_told_now_is_refused() {
    let s = untold();
    let so_far = approved_on(&spec_shelf(&[], &[]), false);
    let refusal = frame_approve(&s, &so_far, docid(2)).unwrap_err();
    assert!(
        matches!(&refusal, FrameRefusal::ArtifactUnknown { link, artifact, why }
            if link.as_str() == "tests" && *artifact == file_artifact("tests/a.rs")
                && why.as_str() == "offline"),
        "{refusal:?}"
    );
    // A pending document with such a name has the notice too.
    let assessment = assess(&s, &ledger(vec![]), JudgedAt::new(100));
    assert!(
        assessment
            .notices_of(docid(2))
            .iter()
            .any(|n| matches!(n, Notice::ArtifactUnknown { .. }))
    );
}

#[test]
fn a_downstream_of_a_document_whose_artifact_changed_is_stale_through_it() {
    // FR-1 <- SP-2 (tested by tests/a.rs) <- the design `cache`.
    use crate::domain::shelf::fixtures_tests::{approved, reading, text};
    let design = |artifacts: &[(&str, Option<ArtifactHash>)]| {
        shelf_with(
            vec![
                fr(1, &[]),
                sp_testing(2, &["FR-1"], &["tests/a.rs"]),
                reading(
                    "designs/d.md",
                    3,
                    "cache",
                    &[
                        ("title", text("d")),
                        (
                            "specs",
                            crate::domain::shelf::build::RawValue::List(vec!["SP-2".to_owned()]),
                        ),
                    ],
                ),
            ],
            artifacts,
        )
    };
    let then = design(&[("tests/a.rs", Some(h("a")))]);
    let records = approved(&then, &[1, 2, 3]);
    let now = design(&[("tests/a.rs", Some(h("b")))]);
    let causes = causes_of(&assess(&now, &records, JudgedAt::new(100)), 3);
    assert!(
        causes.iter().any(
            |c| matches!(c, Cause::Via { pin, carried: Carried::Stale } if pin.target() == docid(2))
        ),
        "{causes:?}"
    );
}
