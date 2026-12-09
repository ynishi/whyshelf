//! Tests of the surplus of a group of exemptions: which of them are withdrawn with no
//! decision of a person, and which one stays.

use crate::domain::nonempty::NonEmptySet;
use crate::domain::shelf::build::FailureTag;
use crate::domain::shelf::fixtures_tests::{docid, jid, name};
use crate::domain::shelf::ledger::NotStanding;

use super::*;

fn of() -> ExemptOf {
    ExemptOf::new(
        docid(1),
        BookName::new("spec").unwrap(),
        EntryName::new("grounds").unwrap(),
    )
}

/// The group of the exemptions `ids`, in the order given, each read as `reading`; the
/// group is repeated when there are two or more, as `assess` makes it.
fn group(ids: &[u128], reading: &ExemptionReading) -> ExemptionGroup {
    let reads = ids
        .iter()
        .map(|n| ReadExemption {
            id: jid(*n),
            reading: reading.clone(),
        })
        .collect();
    let repeated = match ids {
        [first, second, rest @ ..] => Some(TwoOrMore::new(
            jid(*first),
            jid(*second),
            rest.iter().map(|n| jid(*n)).collect(),
        )),
        _ => None,
    };
    ExemptionGroup {
        of: of(),
        reads,
        repeated,
    }
}

fn unneeded(why: Unneeded) -> ExemptionReading {
    ExemptionReading::Unneeded(why)
}

fn reached() -> Unneeded {
    Unneeded::Reached {
        by: NonEmptyVec::new(docid(2), Vec::new()),
    }
}

fn needed() -> ExemptionReading {
    ExemptionReading::Needed(CoverSeverity::Error)
}

fn cannot_tell() -> ExemptionReading {
    ExemptionReading::CannotTell(Completeness::NotAsked)
}

/// The reasons an exemption is not needed that leave nothing to look at again, each
/// once, with every kind of a cover that is missed.
fn withdrawn_reasons() -> Vec<Unneeded> {
    vec![
        reached(),
        Unneeded::Cover(CoverMiss::NotDeclared),
        Unneeded::Cover(CoverMiss::NotDeclaredToArtifacts),
        Unneeded::Cover(CoverMiss::NoCover),
        Unneeded::Cover(CoverMiss::OtherBook {
            target: BookName::new("spec").unwrap(),
            doc_book: BookName::new("finding").unwrap(),
        }),
        Unneeded::Cover(CoverMiss::OtherSpace {
            link_space: Space::new("file").unwrap(),
            artifact_space: Space::new("other").unwrap(),
        }),
        Unneeded::DecidedAgainst(NotStanding::Denied),
    ]
}

/// The reasons that are left to a person.
fn held_reasons() -> Vec<Unneeded> {
    vec![
        Unneeded::NotValid(FailureTag::Gone),
        Unneeded::Cover(CoverMiss::NotListed),
        Unneeded::NamesFound {
            names: NonEmptySet::new(name("tests/a.rs"), []),
        },
    ]
}

#[test]
fn an_exemption_that_is_needed_or_cannot_be_told_is_no_surplus() {
    for reading in [needed(), cannot_tell()] {
        assert_eq!(group(&[2001], &reading).surplus(), Vec::new());
    }
}

#[test]
fn the_only_exemption_not_needed_is_surplus_for_the_reasons_that_leave_nothing_to_look_at() {
    for why in withdrawn_reasons() {
        assert_eq!(
            group(&[2001], &unneeded(why.clone())).surplus(),
            vec![Surplus::Unneeded {
                id: jid(2001),
                why: why.clone()
            }],
            "{why:?}"
        );
    }
}

#[test]
fn the_only_exemption_not_needed_is_no_surplus_when_a_person_is_to_look_at_it() {
    for why in held_reasons() {
        assert_eq!(
            group(&[2001], &unneeded(why.clone())).surplus(),
            Vec::new(),
            "{why:?}"
        );
    }
}

#[test]
fn of_two_or_more_every_one_but_the_first_in_identity_is_surplus_whatever_they_read_as() {
    for reading in [needed(), cannot_tell(), unneeded(reached())]
        .into_iter()
        .chain(held_reasons().into_iter().map(unneeded))
    {
        let repeats: Vec<Surplus> = [2002, 2003]
            .into_iter()
            .map(|n| Surplus::Repeats {
                id: jid(n),
                kept: jid(2001),
            })
            .collect();
        let got = group(&[2001, 2002, 2003], &reading).surplus();
        // The kept one is surplus too only when it reads as unneeded for a reason that
        // leaves nothing to look at again.
        let kept_too = matches!(&reading, ExemptionReading::Unneeded(why) if withdrawn_reasons().contains(why));
        let expected: Vec<Surplus> = match (&reading, kept_too) {
            (ExemptionReading::Unneeded(why), true) => [Surplus::Unneeded {
                id: jid(2001),
                why: why.clone(),
            }]
            .into_iter()
            .chain(repeats)
            .collect(),
            _ => repeats,
        };
        assert_eq!(got, expected, "{reading:?}");
    }
}

#[test]
fn a_repeated_group_always_has_a_surplus() {
    for reading in [needed(), cannot_tell()]
        .into_iter()
        .chain(withdrawn_reasons().into_iter().map(unneeded))
        .chain(held_reasons().into_iter().map(unneeded))
    {
        let repeated = group(&[2001, 2002], &reading);
        assert!(repeated.repeated().is_some());
        assert!(!repeated.surplus().is_empty(), "{reading:?}");
    }
}

#[test]
fn the_one_that_stays_is_the_one_that_exempts() {
    let repeated = group(&[2001, 2002, 2003], &needed());
    assert_eq!(repeated.exempting(), Some(jid(2001)));
    let ids: Vec<JudgementId> = repeated.surplus().iter().map(Surplus::id).collect();
    assert_eq!(ids, [jid(2002), jid(2003)]);
    assert!(
        repeated
            .surplus()
            .iter()
            .all(|surplus| matches!(surplus, Surplus::Repeats { kept, .. } if Some(*kept) == repeated.exempting()))
    );
    // One that is not needed exempts nothing, and is still the one that stays.
    let gone = group(
        &[2001, 2002],
        &unneeded(Unneeded::NotValid(FailureTag::Gone)),
    );
    assert_eq!(gone.exempting(), None);
    assert_eq!(
        gone.surplus(),
        [Surplus::Repeats {
            id: jid(2002),
            kept: jid(2001)
        }]
    );
}

#[test]
fn a_group_with_no_exemption_has_no_surplus() {
    let empty = ExemptionGroup {
        of: of(),
        reads: Vec::new(),
        repeated: None,
    };
    assert_eq!(empty.surplus(), Vec::new());
    assert_eq!(empty.exempting(), None);
}

#[test]
fn a_surplus_is_told_by_the_exemption_it_is_of() {
    assert_eq!(
        Surplus::Repeats {
            id: jid(2002),
            kept: jid(2001)
        }
        .id(),
        jid(2002)
    );
    assert_eq!(
        Surplus::Unneeded {
            id: jid(2003),
            why: reached()
        }
        .id(),
        jid(2003)
    );
}
