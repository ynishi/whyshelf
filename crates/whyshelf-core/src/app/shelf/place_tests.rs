//! Tests of a place over the in-memory fake: `status` lists the documents that stand
//! on an artifact living in a file or an area, combined by AND with the other kinds;
//! `related` leaves out the candidates that do not, and changes no order; the
//! adapters are asked once, or not at all; and each document is told with the
//! artifacts that put it there.
//!
//! Whether a document is in a place, and how a name that cannot be placed is told, are
//! tested in the domain, beside the rule, in `domain/shelf/place.rs`.

use std::collections::BTreeSet;

use crate::domain::id::DocId;
use crate::domain::location::PathGlob;
use crate::domain::nonempty::{NonEmptySet, NonEmptyVec};
use crate::domain::shelf::build::DocReading;
use crate::domain::shelf::filter::StatusFilterAsk;
use crate::domain::shelf::freshness::StandingKind;
use crate::domain::shelf::place::Place;
use crate::domain::shelf::placement::Placement;
use crate::domain::shelf::schema::BookName;

use super::fake_tests::{
    FakeShelf, artifact, block_on, docid, file_space, fr, path, sp, sp_tested,
};
use super::{JudgeRequest, Judgement, RelatedReport, RelatedRequest, ShelfApp, StatusReport};

/// FR-1, a finding that stands on no artifact, and these specs, each a candidate of
/// the draft [`numbers`] by the word of its number, with the files their `tests` link
/// names; FR-1, SP-2 and SP-7 share the word `gate`, which no other has:
///
/// | document | tests |
/// |---|---|
/// | SP-2 | `src/a.rs` |
/// | SP-3 | `src/b.rs`, `docs/x.md` |
/// | SP-4 | `lib/c.rs` |
/// | SP-5 | |
/// | SP-6 | `gen/out.rs` |
/// | SP-7 | `src/a.rs`, `gen/out.rs` |
///
/// The fake places every one of them; a name that cannot be placed is tested beside
/// the rule, in `domain/shelf/place.rs`, and on the binary.
fn files() -> Vec<DocReading> {
    vec![
        fr(1, "gate one", &[]),
        sp_tested(2, "gate two", &[], &["src/a.rs"]),
        sp_tested(3, "three", &[], &["src/b.rs", "docs/x.md"]),
        sp_tested(4, "four", &[], &["lib/c.rs"]),
        sp(5, "five", &[]),
        sp_tested(6, "six", &[], &["gen/out.rs"]),
        sp_tested(7, "gate seven", &[], &["src/a.rs", "gen/out.rs"]),
    ]
}

fn approve(reference: &str) -> JudgeRequest {
    JudgeRequest {
        judgement: Judgement::Approve {
            until: None,
            reason: None,
            again: false,
            amendment: None,
        },
        reference: reference.parse().unwrap(),
        by: Default::default(),
    }
}

/// Every document pending.
fn pending() -> ShelfApp<FakeShelf> {
    ShelfApp::new(FakeShelf::new().with_files(files()))
}

/// Every document approved, so each is a candidate of `related`.
fn approved() -> ShelfApp<FakeShelf> {
    let mut app = pending();
    let rest = (2..=7).map(|n| approve(&format!("SP-{n}"))).collect();
    block_on(app.judge_all(NonEmptyVec::new(approve("FR-1"), rest))).unwrap();
    app
}

fn glob(text: &str) -> PathGlob {
    PathGlob::new(text).expect("a pattern")
}

fn place(patterns: &[&str]) -> Place {
    let globs = patterns.iter().map(|p| glob(p)).collect();
    Place::new(NonEmptyVec::from_vec(globs).expect("some patterns"))
}

fn asking(patterns: &[&str]) -> StatusFilterAsk {
    StatusFilterAsk {
        places: patterns.iter().map(|p| glob(p)).collect(),
        ..StatusFilterAsk::default()
    }
}

fn status(app: &ShelfApp<FakeShelf>, ask: &StatusFilterAsk) -> StatusReport {
    block_on(app.status_filtered(ask)).unwrap()
}

fn set(ns: &[u128]) -> BTreeSet<DocId> {
    ns.iter().map(|n| docid(*n)).collect()
}

fn ids(report: &StatusReport) -> BTreeSet<DocId> {
    report.rows.iter().map(|row| row.id).collect()
}

fn candidates(report: &RelatedReport) -> Vec<DocId> {
    report.related.iter().map(|row| row.row.id).collect()
}

/// A draft that shares the word of its number with every document of [`files`].
fn numbers() -> RelatedRequest {
    RelatedRequest::Draft {
        text: "one two three four five six seven".to_owned(),
        tags: Vec::new(),
        artifacts: Vec::new(),
    }
}

#[test]
fn a_file_lists_the_documents_that_stand_on_it_and_the_artifact_that_put_them_there() {
    let app = pending();
    let ask = asking(&["src/a.rs"]);
    let report = status(&app, &ask);
    assert_eq!(ids(&report), set(&[2, 7]));
    assert_eq!(report.filters, ask);
    let places = report.places.expect("a place was asked");
    assert_eq!(
        places.docs().keys().copied().collect::<BTreeSet<_>>(),
        set(&[2, 7])
    );
    // SP-7 stands on two artifacts, and only the one in the file put it there.
    let on_a = artifact(&file_space(), "src/a.rs");
    let put = &places.docs()[&docid(7)];
    assert_eq!(put.keys().collect::<Vec<_>>(), [&on_a]);
    assert_eq!(
        put[&on_a].placement(),
        &Placement::Only(NonEmptySet::new(path("src/a.rs"), []))
    );
    assert_eq!(
        put[&on_a].files().as_set(),
        &BTreeSet::from([path("src/a.rs")])
    );
    // Where the artifacts live is asked once, for those of every document passed.
    assert_eq!(app.ports().places_count(), 1);
}

#[test]
fn a_name_without_a_wildcard_is_a_file_and_not_the_directory_it_is_in() {
    let app = pending();
    let report = status(&app, &asking(&["src"]));
    assert!(report.rows.is_empty());
    let places = report.places.expect("a place was asked");
    assert!(places.docs().is_empty());
}

#[test]
fn an_area_lists_the_documents_that_stand_on_a_file_under_it() {
    let app = pending();
    let report = status(&app, &asking(&["src/**"]));
    assert_eq!(ids(&report), set(&[2, 3, 7]));
    // SP-3 stands on `docs/x.md` too, which is not in the area and is not told as
    // what put it there.
    let places = report.places.expect("a place was asked");
    let put = &places.docs()[&docid(3)];
    assert_eq!(
        put.keys().collect::<Vec<_>>(),
        [&artifact(&file_space(), "src/b.rs")]
    );
}

#[test]
fn a_document_passes_when_a_file_in_any_of_the_patterns_holds_an_artifact_it_stands_on() {
    let app = pending();
    let report = status(&app, &asking(&["src/a.rs", "lib/**"]));
    assert_eq!(ids(&report), set(&[2, 4, 7]));
    assert_eq!(app.ports().places_count(), 1);
}

#[test]
fn the_place_is_combined_by_and_with_the_other_kinds() {
    let mut app = pending();
    block_on(app.judge(approve("SP-2"))).unwrap();
    let in_src = asking(&["src/**"]);
    assert_eq!(ids(&status(&app, &in_src)), set(&[2, 3, 7]));

    let pending_in_src = StatusFilterAsk {
        standings: [StandingKind::Pending].into(),
        ..in_src.clone()
    };
    let report = status(&app, &pending_in_src);
    assert_eq!(ids(&report), set(&[3, 7]));
    // What the place selected is among the documents the other kinds admit.
    let places = report.places.expect("a place was asked");
    assert!(!places.admits(docid(2)));

    let findings_in_src = StatusFilterAsk {
        books: BTreeSet::from([BookName::new("finding").unwrap()]),
        ..in_src
    };
    assert!(status(&app, &findings_in_src).rows.is_empty());
}

#[test]
fn nothing_is_asked_of_the_adapters_when_none_of_the_documents_stands_on_an_artifact() {
    let app = pending();
    let findings = StatusFilterAsk {
        books: BTreeSet::from([BookName::new("finding").unwrap()]),
        ..asking(&["src/**"])
    };
    let report = status(&app, &findings);
    assert!(report.rows.is_empty());
    let places = report.places.expect("a place was asked");
    assert!(places.docs().is_empty() && places.unplaced().is_empty());
    assert_eq!(app.ports().places_count(), 0);
}

#[test]
fn every_document_that_stands_on_an_artifact_is_in_the_whole_project_with_each_artifact() {
    let app = pending();
    let report = status(&app, &asking(&["**"]));
    // FR-1 and SP-5 stand on no artifact; every other document does.
    assert_eq!(ids(&report), set(&[2, 3, 4, 6, 7]));
    let places = report.places.expect("a place was asked");
    assert!(places.unplaced().is_empty());
    let put = &places.docs()[&docid(7)];
    assert_eq!(
        put.keys().collect::<Vec<_>>(),
        [
            &artifact(&file_space(), "gen/out.rs"),
            &artifact(&file_space(), "src/a.rs")
        ]
    );
    assert_eq!(app.ports().places_count(), 1);
}

#[test]
fn with_no_place_no_adapter_is_asked_and_the_answer_holds_none() {
    let app = pending();
    let plain = block_on(app.status()).unwrap();
    assert_eq!(plain.places, None);
    let in_book = StatusFilterAsk {
        books: BTreeSet::from([BookName::new("spec").unwrap()]),
        ..StatusFilterAsk::default()
    };
    let report = status(&app, &in_book);
    assert_eq!(report.places, None);
    assert_eq!(ids(&report), set(&[2, 3, 4, 5, 6, 7]));
    assert_eq!(app.ports().places_count(), 0);
}

#[test]
fn related_with_a_place_is_the_run_without_it_less_the_candidates_left_out_in_the_same_order() {
    let app = approved();
    let without = block_on(app.related(&numbers(), None)).unwrap();
    assert_eq!(without.places, None);
    assert_eq!(app.ports().places_count(), 0);
    let all = candidates(&without);
    assert_eq!(
        all.iter().copied().collect::<BTreeSet<_>>(),
        set(&[1, 2, 3, 4, 5, 6, 7])
    );

    for (patterns, standing_on) in [
        (&["src/**"][..], set(&[2, 3, 7])),
        (&["src/a.rs", "lib/**"][..], set(&[2, 4, 7])),
        (&["nowhere/**"][..], set(&[])),
    ] {
        let with = block_on(app.related(&numbers(), Some(&place(patterns)))).unwrap();
        let expected: Vec<DocId> = all
            .iter()
            .copied()
            .filter(|id| standing_on.contains(id))
            .collect();
        assert_eq!(candidates(&with), expected, "{patterns:?}");
        // The rows are the rows of the run without it, as they were ranked.
        let rows: Vec<_> = without
            .related
            .iter()
            .filter(|row| standing_on.contains(&row.row.id))
            .cloned()
            .collect();
        assert_eq!(with.related, rows, "{patterns:?}");
        let places = with.places.expect("a place was asked");
        assert_eq!(
            places.docs().keys().copied().collect::<BTreeSet<_>>(),
            standing_on
        );
    }
    // One ask of the adapters for each run with a place, whatever the patterns.
    assert_eq!(app.ports().places_count(), 3);
}

#[test]
fn related_places_the_candidates_once_and_tells_the_artifact_that_put_each_in_the_place() {
    let app = approved();
    let report = block_on(app.related(&numbers(), Some(&place(&["src/b.rs"])))).unwrap();
    assert_eq!(candidates(&report), [docid(3)]);
    let places = report.places.expect("a place was asked");
    let put = &places.docs()[&docid(3)];
    assert_eq!(
        put.keys().collect::<Vec<_>>(),
        [&artifact(&file_space(), "src/b.rs")]
    );
    assert!(places.unplaced().is_empty());
    assert_eq!(app.ports().places_count(), 1);
}

#[test]
fn related_of_a_document_with_a_place_leaves_out_the_candidates_that_stand_elsewhere() {
    let app = approved();
    let of_finding = RelatedRequest::Doc("FR-1".parse().unwrap());
    let report = block_on(app.related(&of_finding, Some(&place(&["src/a.rs"])))).unwrap();
    // FR-1 itself is no candidate; the specs on the file are, as ranked.
    assert_eq!(
        candidates(&report).into_iter().collect::<BTreeSet<_>>(),
        set(&[2, 7])
    );
    let without = block_on(app.related(&of_finding, None)).unwrap();
    let kept: Vec<DocId> = candidates(&without)
        .into_iter()
        .filter(|id| set(&[2, 7]).contains(id))
        .collect();
    assert_eq!(candidates(&report), kept);
}
