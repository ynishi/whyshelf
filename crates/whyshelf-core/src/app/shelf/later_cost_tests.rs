//! Tests of what a settlement costs later, over the in-memory fake, as the guide of
//! the command line says it (its topic `after-change`): an approval made again after
//! an edit is counted by `stats` as made again, with the edited document as its
//! origin; a declaration of the same meaning writes no approval, so it makes none
//! again, and it declares one edit only, so the next edit is stale again.

use crate::domain::nonempty::{NonBlank, NonEmptyVec};
use crate::domain::shelf::freshness::{Freshness, Standing};
use crate::domain::shelf::lookup::Reference;
use crate::domain::shelf::stats::Origin;

use super::fake_tests::{FakeShelf, block_on, docid, fr, reason, sp};
use super::{
    ApproveStaleRequest, JudgeRequest, Judgement, SameMeaningAbout, SameMeaningRun, SameSubjects,
    ShelfApp,
};

fn r(text: &str) -> Reference {
    text.parse().unwrap()
}

fn approve(reference: &str) -> JudgeRequest {
    JudgeRequest {
        judgement: Judgement::Approve {
            until: None,
            reason: None,
            again: false,
            amendment: None,
        },
        reference: r(reference),
        by: Default::default(),
    }
}

/// FR-1 and SP-2 on it, both approved, on a clock that moves between readings.
fn approved() -> ShelfApp<FakeShelf> {
    let fake = FakeShelf::new().with_files(vec![fr(1, "slow", &[]), sp(2, "cache", &["FR-1"])]);
    fake.set_clock_step(7);
    let mut app = ShelfApp::new(fake);
    block_on(app.judge_all(NonEmptyVec::new(approve("FR-1"), vec![approve("SP-2")]))).unwrap();
    app
}

fn is_stale(app: &ShelfApp<FakeShelf>, reference: &str) -> bool {
    matches!(
        block_on(app.get(&r(reference))).unwrap().row.standing,
        Standing::Approved {
            freshness: Freshness::Degraded(_),
            ..
        }
    )
}

/// How many approvals of the document `n` `stats` counts as made again.
fn again(app: &ShelfApp<FakeShelf>, n: u128) -> usize {
    block_on(app.stats(None))
        .unwrap()
        .stats
        .approvals
        .docs
        .iter()
        .find(|d| d.doc == docid(n))
        .map_or(0, |d| d.again)
}

#[test]
fn approving_again_after_an_edit_counts_one_made_again_with_the_edit_as_its_origin() {
    let mut app = approved();
    assert_eq!(again(&app, 2), 0);
    app.ports().edit(fr(1, "slower", &[]), 1);
    assert!(is_stale(&app, "SP-2"));

    block_on(app.approve_stale(ApproveStaleRequest {
        reason: reason("read again"),
        by: Default::default(),
        until: None,
    }))
    .unwrap();
    assert!(!is_stale(&app, "SP-2"));
    assert_eq!(again(&app, 2), 1);
    let origins = block_on(app.stats(None)).unwrap().stats.origins;
    assert!(
        origins
            .iter()
            .any(|o| matches!(o.origin, Origin::Doc { doc, .. } if doc == docid(1))),
        "{origins:?}"
    );
}

#[test]
fn a_declaration_of_the_same_meaning_makes_no_approval_again_and_the_next_edit_is_stale_again() {
    let mut app = approved();
    app.ports().edit(fr(1, "slower", &[]), 1);
    block_on(app.same_meaning(SameMeaningRun {
        subjects: SameSubjects::Each(NonEmptyVec::new(
            SameMeaningAbout::Doc(r("FR-1")),
            Vec::new(),
        )),
        reason: NonBlank::new("a typo fixed").unwrap(),
        by: Default::default(),
    }))
    .unwrap();
    assert!(!is_stale(&app, "SP-2"));
    assert_eq!((again(&app, 1), again(&app, 2)), (0, 0));

    // The declaration was of that one edit.
    app.ports().edit(fr(1, "slowest", &[]), 1);
    assert!(is_stale(&app, "SP-2"));
    assert_eq!((again(&app, 1), again(&app, 2)), (0, 0));
}
