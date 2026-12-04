//! Tests of the notices of a document: what is worth knowing and changes no
//! freshness.

use crate::domain::shelf::build::DocReading;
use crate::domain::shelf::fixtures_tests::{
    approve, approved, deny, deprecate, docid, fr, fr_titled, ledger, list, reading, retire, shelf,
    shelf_missing_dir, text,
};
use crate::domain::shelf::ledger::JudgedAt;

use super::assess_unasked as assess;
use super::*;

/// A finding `FR-<n>` with identity `n` that informs of these findings (its
/// `related` link).
fn informing(n: u128, related: &[&str]) -> DocReading {
    reading(
        &format!("findings/fr-{n}.md"),
        n,
        &format!("FR-{n}"),
        &[("title", text("title")), ("related", list(related))],
    )
}

fn informs_not_fresh(notices: &[Notice]) -> Vec<(DocId, StandingKind)> {
    notices
        .iter()
        .filter_map(|n| match n {
            Notice::InformsNotFresh {
                link,
                target,
                standing,
            } => {
                assert_eq!(link.as_str(), "related");
                Some((*target, *standing))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn an_informs_link_to_a_pending_document_is_a_notice_carrying_its_standing() {
    let shelf = shelf(vec![fr(1, &[]), informing(2, &["FR-1"])]);
    let ledger = approved(&shelf, &[2]);
    let assessment = assess(&shelf, &ledger, JudgedAt::new(100));
    assert_eq!(
        informs_not_fresh(assessment.notices_of(docid(2))),
        vec![(docid(1), StandingKind::Pending)]
    );
    // The notice changes no freshness.
    assert!(assessment.standing_of(docid(2)).is_fresh_met());
}

#[test]
fn an_informs_link_to_a_denied_document_carries_denied() {
    let shelf = shelf(vec![fr(1, &[]), informing(2, &["FR-1"])]);
    let ledger = ledger(vec![deny(&shelf, 1, 1001, 10)]);
    let assessment = assess(&shelf, &ledger, JudgedAt::new(100));
    assert_eq!(
        informs_not_fresh(assessment.notices_of(docid(2))),
        vec![(docid(1), StandingKind::Denied)]
    );
}

#[test]
fn an_informs_link_to_a_degraded_approval_carries_its_level() {
    let at_approval = shelf(vec![fr(1, &[]), informing(2, &["FR-1"])]);
    let ledger = approved(&at_approval, &[1, 2]);
    let now = shelf(vec![fr_titled(1, "edited", &[]), informing(2, &["FR-1"])]);
    let assessment = assess(&now, &ledger, JudgedAt::new(100));
    assert_eq!(
        informs_not_fresh(assessment.notices_of(docid(2))),
        vec![(docid(1), StandingKind::Approved(FreshnessLevel::Stale))]
    );
    // An `Informs` link carries no staleness.
    assert!(assessment.standing_of(docid(2)).is_fresh_met());
}

#[test]
fn an_informs_link_to_a_fresh_approval_is_no_notice() {
    let shelf = shelf(vec![fr(1, &[]), informing(2, &["FR-1"])]);
    let ledger = approved(&shelf, &[1, 2]);
    let assessment = assess(&shelf, &ledger, JudgedAt::new(100));
    assert!(assessment.notices_of(docid(2)).is_empty());
}

#[test]
fn an_informs_link_that_cannot_be_followed_is_a_notice() {
    let shelf = shelf(vec![informing(2, &["FR-9"])]);
    let ledger = approved(&shelf, &[2]);
    let assessment = assess(&shelf, &ledger, JudgedAt::new(100));
    let notices = assessment.notices_of(docid(2));
    assert_eq!(notices.len(), 1, "{notices:?}");
    assert!(
        matches!(
            &notices[0],
            Notice::LinkUnresolved(fault)
                if fault.link.as_str() == "related"
                    && fault.unresolved.written() == "FR-9"
                    && fault.means == Propagation::Informs
        ),
        "{notices:?}"
    );
    assert!(assessment.standing_of(docid(2)).is_fresh_met());
}

#[test]
fn an_upstream_whose_approval_only_expired_is_a_notice_and_no_via() {
    let shelf = shelf(vec![fr(1, &[]), fr(2, &["FR-1"])]);
    let first = approve(&shelf, &ledger(vec![]), 1, 1001, 10, Some(50));
    let second = approve(&shelf, &ledger(vec![first.clone()]), 2, 1002, 10, None);
    let ledger = ledger(vec![first, second]);
    let assessment = assess(&shelf, &ledger, JudgedAt::new(60));

    let Standing::Approved {
        freshness: Freshness::Degraded(d),
        ..
    } = assessment.standing_of(docid(1))
    else {
        panic!("the upstream lapsed");
    };
    assert_eq!(d.level(), Severity::Expired);

    // The downstream stays fresh: no `Via` is made of an expiry.
    assert!(assessment.standing_of(docid(2)).is_fresh_met());
    assert!(assessment.roots_of(docid(2)).is_empty());
    let notices = assessment.notices_of(docid(2));
    assert_eq!(notices.len(), 1, "{notices:?}");
    assert!(
        matches!(
            &notices[0],
            Notice::UpstreamExpired { pin, since }
                if pin.target() == docid(1) && *since == JudgedAt::new(50)
        ),
        "{notices:?}"
    );
}

#[test]
fn notices_are_given_whatever_the_documents_own_standing_is() {
    // FR-2 is pending, FR-3 is denied: each still has its notices.
    let shelf = shelf(vec![
        fr(1, &[]),
        informing(2, &["FR-1", "FR-9"]),
        informing(3, &["FR-1"]),
    ]);
    let ledger = ledger(vec![deny(&shelf, 3, 1003, 10)]);
    let assessment = assess(&shelf, &ledger, JudgedAt::new(100));

    assert_eq!(assessment.standing_of(docid(2)), Standing::Pending);
    let notices = assessment.notices_of(docid(2));
    assert_eq!(
        informs_not_fresh(notices),
        vec![(docid(1), StandingKind::Pending)]
    );
    assert!(
        notices
            .iter()
            .any(|n| matches!(n, Notice::LinkUnresolved(fault)
                if fault.unresolved.written() == "FR-9")),
        "{notices:?}"
    );

    assert_eq!(
        assessment.standing_of(docid(3)),
        Standing::Against(Against::Denied)
    );
    assert_eq!(
        informs_not_fresh(assessment.notices_of(docid(3))),
        vec![(docid(1), StandingKind::Pending)]
    );
}

// ---- a link that cannot be followed: one fault, made once (DEC-131) ------------------

/// A finding `FR-<n>` with identity `n` whose link `link` writes these keys.
fn linking(n: u128, link: &str, keys: &[&str]) -> DocReading {
    reading(
        &format!("findings/fr-{n}.md"),
        n,
        &format!("FR-{n}"),
        &[("title", text("title")), (link, list(keys))],
    )
}

/// The link faults of one document, as `assess` made them.
fn faults_of(assessment: &Assessment, n: u128) -> Vec<&ToldFault> {
    assessment
        .link_faults()
        .iter()
        .filter(|told| told.doc == docid(n))
        .collect()
}

#[test]
fn a_pending_document_with_a_depends_link_to_no_document_has_one_link_fault_told_by_a_notice_that_fails_at_error()
 {
    let shelf = shelf(vec![linking(2, "base", &["FR-9"])]);
    let assessment = assess(&shelf, &ledger(vec![]), JudgedAt::new(100));
    let faults = faults_of(&assessment, 2);
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert_eq!(faults[0].row, RowTeller::Notice);
    assert_eq!(faults[0].fault.means, Propagation::Depends);
    assert_eq!(
        faults[0].fault.count,
        LinkFaultCount::Fails(FaultSeverity::Error)
    );
    let notices = assessment.notices_of(docid(2));
    assert!(
        matches!(notices, [Notice::LinkUnresolved(fault)] if *fault == faults[0].fault),
        "{notices:?}"
    );
}

#[test]
fn an_approved_document_s_depends_link_to_no_document_is_told_by_links_changed_alone_and_is_still_a_link_fault()
 {
    let at_approval = shelf(vec![fr(2, &[])]);
    let ledger = approved(&at_approval, &[2]);
    let now = shelf(vec![linking(2, "base", &["FR-9"])]);
    let assessment = assess(&now, &ledger, JudgedAt::new(100));
    // No notice: the row says it once, by the cause.
    assert!(
        !assessment
            .notices_of(docid(2))
            .iter()
            .any(|n| matches!(n, Notice::LinkUnresolved(_))),
        "{:?}",
        assessment.notices_of(docid(2))
    );
    let faults = faults_of(&assessment, 2);
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert_eq!(faults[0].row, RowTeller::Cause);
    assert_eq!(
        faults[0].fault.count,
        LinkFaultCount::Fails(FaultSeverity::Error)
    );
    let Standing::Approved {
        freshness: Freshness::Degraded(degradation),
        ..
    } = assessment.standing_of(docid(2))
    else {
        panic!("the approval does not hold");
    };
    // The sentence of the fault is the cause's.
    assert!(
        degradation.causes().iter().any(|cause| matches!(cause,
            Cause::LinksChanged { unresolved, .. }
                if unresolved.iter().any(|u| u.to_string() == faults[0].fault.unresolved.to_string()))),
        "{degradation:?}"
    );
}

/// Every unresolved `Depends` link of an approved document is told by a cause: by
/// `Cause::LinksChanged`, or by the edge cause `already_said` yields to. This is the
/// invariant `RowTeller::Cause` stands on, held for every reason a link cannot be
/// followed and for each case of the frame. It reads the degradation `assess` made.
#[test]
fn every_unresolved_depends_link_of_an_approved_document_is_told_by_a_cause() {
    // What FR-1 comes to now, for each reason (the link of FR-2 writes `FR-1`).
    let now_of = |why: &str| -> Shelf {
        let title = [("title", text("t"))];
        let fr2 = linking(2, "base", &["FR-1"]);
        match why {
            "missing" => shelf(vec![fr2]),
            "no_book_dir" => shelf_missing_dir("finding", vec![fr2]),
            "ambiguous" => shelf(vec![
                reading("findings/fr-1.md", 1, "FR-1", &title),
                reading("findings/fr-1b.md", 3, "FR-1", &title),
                fr2,
            ]),
            "no_identity" => shelf(vec![
                DocReading::Parsed {
                    origin: "findings/fr-1.md".parse().unwrap(),
                    entries: crate::domain::shelf::fixtures_tests::entries(&[
                        ("key", text("FR-1")),
                        ("title", text("t")),
                    ]),
                    body: "body\n".to_owned(),
                },
                fr2,
            ]),
            "target_invalid" => shelf(vec![reading("findings/fr-1.md", 1, "FR-1", &[]), fr2]),
            other => panic!("{other}"),
        }
    };
    // The frames: no pin of the link at all, the link pinned and its key now gone, an
    // approval that only expired.
    let frames: [(&str, Vec<DocReading>, &[u128]); 2] = [
        ("no pin", vec![fr(2, &[])], &[2]),
        (
            "pinned",
            vec![fr(1, &[]), linking(2, "base", &["FR-1"])],
            &[1, 2],
        ),
    ];
    for why in [
        "missing",
        "no_book_dir",
        "ambiguous",
        "no_identity",
        "target_invalid",
    ] {
        for (frame, at_approval, approve_ids) in &frames {
            let ledger = approved(&shelf(at_approval.clone()), approve_ids);
            let now = now_of(why);
            let assessment = assess(&now, &ledger, JudgedAt::new(100));
            for told in faults_of(&assessment, 2) {
                if told.row != RowTeller::Cause {
                    continue;
                }
                let Standing::Approved {
                    freshness: Freshness::Degraded(degradation),
                    ..
                } = assessment.standing_of(docid(2))
                else {
                    panic!("{why}/{frame}: an unresolved depends link leaves the approval fresh");
                };
                let key = told.fault.unresolved.key();
                let told_by_cause = degradation.causes().iter().any(|cause| match cause {
                    Cause::LinksChanged { unresolved, .. } => {
                        unresolved.contains(&told.fault.unresolved)
                    }
                    Cause::UpstreamNotValid { pin, .. } => key == Some(pin.key()),
                    _ => false,
                });
                assert!(
                    told_by_cause,
                    "{why}/{frame}: {:?} is told by no cause: {degradation:?}",
                    told.fault
                );
            }
        }
    }
    // The malformed key has no key of its own to match: a `LinksChanged` says it.
    let ledger = approved(&shelf(vec![fr(2, &[])]), &[2]);
    let now = shelf(vec![linking(2, "base", &["not a key"])]);
    let assessment = assess(&now, &ledger, JudgedAt::new(100));
    let faults = faults_of(&assessment, 2);
    assert_eq!(faults.len(), 1);
    assert_eq!(faults[0].row, RowTeller::Cause);
    let Standing::Approved {
        freshness: Freshness::Degraded(degradation),
        ..
    } = assessment.standing_of(docid(2))
    else {
        panic!("the approval does not hold");
    };
    assert!(degradation.causes().iter().any(|cause| matches!(cause,
        Cause::LinksChanged { unresolved, .. } if unresolved.contains(&faults[0].fault.unresolved))));
}

#[test]
fn the_row_teller_follows_the_standing_and_the_meaning_alone() {
    // FR-1 approved, FR-2 pending, FR-3 denied, FR-4 approved: each links `FR-9`
    // through each meaning.
    let all = |n: u128| {
        reading(
            &format!("findings/fr-{n}.md"),
            n,
            &format!("FR-{n}"),
            &[
                ("title", text("t")),
                ("base", list(&["FR-9"])),
                ("related", list(&["FR-9"])),
                ("supersedes", list(&["FR-9"])),
            ],
        )
    };
    let at_approval = shelf(vec![fr(1, &[]), fr(2, &[]), fr(3, &[])]);
    let ledger = ledger(vec![
        approve(&at_approval, &ledger(vec![]), 1, 1001, 10, None),
        deny(&at_approval, 3, 1003, 10),
    ]);
    let now = shelf(vec![all(1), all(2), all(3)]);
    let assessment = assess(&now, &ledger, JudgedAt::new(100));
    let tellers = |n: u128| -> Vec<(Propagation, RowTeller)> {
        faults_of(&assessment, n)
            .iter()
            .map(|told| (told.fault.means, told.row))
            .collect()
    };
    use Propagation::{Depends, Informs, Replaces};
    // Approved and depends: the cause; its informs and replaces links: notices.
    assert_eq!(
        tellers(1),
        [
            (Depends, RowTeller::Cause),
            (Informs, RowTeller::Notice),
            (Replaces, RowTeller::Notice)
        ]
    );
    // Pending and decided against: notices, whatever the meaning.
    for n in [2, 3] {
        assert_eq!(
            tellers(n),
            [
                (Depends, RowTeller::Notice),
                (Informs, RowTeller::Notice),
                (Replaces, RowTeller::Notice)
            ],
            "FR-{n}"
        );
    }
}

#[test]
fn when_unresolved_is_asked_only_through_the_link_fault() {
    // The strength a notice carries is the one in `link_faults`: one fault, one count.
    let shelf = shelf(vec![
        linking(2, "base", &["FR-9"]),
        linking(3, "related", &["FR-9"]),
        linking(4, "supersedes", &["FR-9"]),
    ]);
    let assessment = assess(&shelf, &ledger(vec![]), JudgedAt::new(100));
    assert_eq!(assessment.link_faults().len(), 3);
    for told in assessment.link_faults() {
        assert_eq!(
            told.fault.count,
            LinkFaultCount::Fails(told.fault.means.when_unresolved())
        );
        let notices = assessment.notices_of(told.doc);
        assert!(
            matches!(notices, [Notice::LinkUnresolved(fault)] if *fault == told.fault),
            "{notices:?}"
        );
    }
}

#[test]
fn informs_and_replaces_each_have_their_notice() {
    let shelf = shelf(vec![
        linking(2, "related", &["FR-9"]),
        linking(3, "supersedes", &["FR-9"]),
    ]);
    let assessment = assess(&shelf, &ledger(vec![]), JudgedAt::new(100));
    for (n, means) in [(2, Propagation::Informs), (3, Propagation::Replaces)] {
        let notices = assessment.notices_of(docid(n));
        assert!(
            matches!(notices, [Notice::LinkUnresolved(fault)]
                if fault.means == means
                    && fault.count == LinkFaultCount::Fails(FaultSeverity::Error)),
            "FR-{n}: {notices:?}"
        );
    }
}

#[test]
fn a_document_decided_against_has_its_link_fault_set_aside_with_how() {
    let shelf = shelf(vec![
        linking(1, "base", &["FR-9"]),
        linking(2, "base", &["FR-9"]),
        linking(3, "base", &["FR-9"]),
    ]);
    let ledger = ledger(vec![
        retire(&shelf, 1, 1001, 10),
        deny(&shelf, 2, 1002, 10),
        deprecate(&shelf, 3, 1003, 10),
    ]);
    let assessment = assess(&shelf, &ledger, JudgedAt::new(100));
    for (n, how) in [
        (1, NotStanding::Retired),
        (2, NotStanding::Denied),
        (3, NotStanding::Deprecated),
    ] {
        let faults = faults_of(&assessment, n);
        assert_eq!(faults.len(), 1, "FR-{n}");
        assert_eq!(faults[0].fault.count, LinkFaultCount::Aside(how), "FR-{n}");
    }
}

#[test]
fn a_dir_fault_names_the_documents_whose_link_faults_are_no_book_dir_the_gaps_of_its_covering_links_and_the_gone_approvals_tied_to_it()
 {
    // The pending spec SP-1 stands on FR-1 in the book `finding`, whose directory is not
    // there. FR-3 and FR-4 were approved, FR-3 pinning FR-4: both are gone, and only
    // FR-4 is tied to the book, by the pin of FR-3 (a pin keeps the key it pinned).
    let at_approval = shelf(vec![fr(4, &[]), fr(3, &["FR-4"])]);
    let ledger = approved(&at_approval, &[4, 3]);
    let spec = reading(
        "specs/sp-1.md",
        1,
        "SP-1",
        &[("title", text("t")), ("grounds", list(&["FR-1"]))],
    );
    let now = shelf_missing_dir("finding", vec![spec]);
    let assessment = assess(&now, &ledger, JudgedAt::new(100));
    let [told] = assessment.dir_faults() else {
        panic!("{:?}", assessment.dir_faults());
    };
    assert_eq!(told.fault.book().as_str(), "finding");
    assert_eq!(told.unfollowed, BTreeSet::from([docid(1)]));
    assert!(told.gaps.is_empty());
    assert_eq!(told.gone, BTreeSet::from([docid(4)]), "{told:?}");
    // The unfollowed link is a link fault for that reason.
    let faults = faults_of(&assessment, 1);
    assert!(faults[0].fault.unresolved.lacks_dir_of(told.fault.book()));
}
