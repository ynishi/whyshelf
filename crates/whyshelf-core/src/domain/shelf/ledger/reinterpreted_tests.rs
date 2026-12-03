//! Tests of the declarations of reinterpretations: the one rule of the version a pin is
//! read as made under ([`ApprovalView::effective_interpretation`]), what `check` is
//! told of one that raises nothing, their canonical form, what a hash made under an
//! older version comes to, and which form of a record that cannot be read is newer and
//! which broken.

use std::collections::BTreeMap;

use crate::domain::canon::Canon;
use crate::domain::error::ValueError;
use crate::domain::shelf::artifact::{ArtifactHash, ArtifactInterpretation, InterpretationVersion};
use crate::domain::shelf::drift::Interpretations;
use crate::domain::shelf::fixtures_tests::{
    approve, by, docid, file_artifact, file_space, fr, fr_titled, jid, ledger, shelf, shelf_with,
    sp_testing, standing,
};
use crate::domain::shelf::freshness::{Cause, Freshness, Standing, assess_unasked};

use super::*;

fn v(n: u32) -> InterpretationVersion {
    InterpretationVersion::new(n).expect("a version is not 0")
}

fn artifact_v(space: u32, comparison: u32) -> ArtifactInterpretation {
    ArtifactInterpretation {
        space: v(space),
        comparison: v(comparison),
    }
}

fn link(name: &str) -> EntryName {
    EntryName::new(name).unwrap()
}

fn reason() -> NonBlank {
    NonBlank::new("the hashes hold").unwrap()
}

/// FR-1, and SP-2 on it, tested by tests/a.rs, which is there.
fn at_approval() -> Shelf {
    shelf_with(
        vec![fr(1, &[]), sp_testing(2, &["FR-1"], &["tests/a.rs"])],
        &[("tests/a.rs", Some(ArtifactHash::of_content(b"a")))],
    )
}

/// The approvals of FR-1 (1001) and SP-2 (1002).
fn approvals(s: &Shelf) -> Vec<Record> {
    let first = approve(s, &ledger(vec![]), 1, 1001, 10, None);
    let second = approve(s, &ledger(vec![first.clone()]), 2, 1002, 20, None);
    vec![first, second]
}

fn declared(id: u128, approval: u128, at: i64, pins: Vec<PinReinterpretation>) -> Record {
    Record::Reinterpreted(
        Reinterpreted::new(
            jid(id),
            jid(approval),
            NonEmptyVec::from_vec(pins).unwrap(),
            by(),
            JudgedAt::new(at),
            reason(),
        )
        .unwrap(),
    )
}

fn own(from: u32, to: u32) -> PinReinterpretation {
    PinReinterpretation::Own {
        from: v(from),
        to: v(to),
    }
}

fn upstream(from: u32, to: u32) -> PinReinterpretation {
    PinReinterpretation::Upstream {
        link: link("grounds"),
        target: docid(1),
        from: v(from),
        to: v(to),
    }
}

fn artifact(
    form: NameForm,
    from: ArtifactInterpretation,
    to: ArtifactInterpretation,
) -> PinReinterpretation {
    PinReinterpretation::Artifact {
        link: link("tests"),
        artifact: file_artifact("tests/a.rs"),
        form,
        from,
        to,
    }
}

/// The versions of every pin of SP-2's approval: its own, its upstream's, its
/// artifact's.
fn versions_of(
    l: &Ledger,
) -> (
    InterpretationVersion,
    InterpretationVersion,
    ArtifactInterpretation,
) {
    let view = standing(l, docid(2)).view();
    let frame = view.frame().iter().next().expect("a pin of FR-1");
    let pin = view.artifacts().iter().next().expect("a pin of tests/a.rs");
    (
        view.effective_interpretation(OwnPin),
        view.effective_interpretation(frame),
        view.effective_interpretation(pin),
    )
}

fn not_reinterpreted(l: &Ledger) -> Vec<JudgementId> {
    l.problems()
        .iter()
        .filter_map(|p| match p {
            LedgerProblem::NotReinterpreted { record, .. } => Some(*record),
            _ => None,
        })
        .collect()
}

#[test]
fn a_pin_is_read_as_made_under_its_own_version_with_no_declaration() {
    let l = ledger(approvals(&at_approval()));
    assert_eq!(versions_of(&l), (v(1), v(1), ArtifactInterpretation::FIRST));
    assert!(not_reinterpreted(&l).is_empty());
}

#[test]
fn declarations_raise_their_pins_in_a_chain_in_the_order_of_the_records() {
    let mut records = approvals(&at_approval());
    records.push(declared(
        2001,
        1002,
        30,
        vec![
            own(1, 2),
            upstream(1, 2),
            artifact(NameForm::Spaced, artifact_v(1, 1), artifact_v(2, 1)),
        ],
    ));
    records.push(declared(2002, 1002, 40, vec![own(2, 3)]));
    let l = ledger(records);
    assert_eq!(versions_of(&l), (v(3), v(2), artifact_v(2, 1)));
    assert!(not_reinterpreted(&l).is_empty(), "{:?}", l.problems());
}

#[test]
fn a_declaration_whose_from_is_not_the_version_raises_nothing_and_is_told() {
    let mut records = approvals(&at_approval());
    // 2 to 3 comes first in the order of the records, when the pin is read as 1: it
    // raises nothing, and 1 to 2 after it does.
    records.push(declared(2001, 1002, 25, vec![own(2, 3)]));
    records.push(declared(2002, 1002, 30, vec![own(1, 2)]));
    // An approval that is not there.
    records.push(declared(2003, 9999, 30, vec![own(1, 2)]));
    let l = ledger(records);
    assert_eq!(versions_of(&l).0, v(2));
    assert_eq!(not_reinterpreted(&l), vec![jid(2001), jid(2003)]);
}

#[test]
fn the_same_step_declared_twice_raises_once_and_is_no_problem() {
    let mut records = approvals(&at_approval());
    // Two branches each declared 1 to 2 and were merged; a step 1 to 3 after them is
    // still told, as its `from` is not the version.
    records.push(declared(2001, 1002, 30, vec![own(1, 2)]));
    records.push(declared(2002, 1002, 31, vec![own(1, 2)]));
    records.push(declared(2003, 1002, 32, vec![own(1, 3)]));
    let l = ledger(records);
    assert_eq!(versions_of(&l).0, v(2));
    assert_eq!(not_reinterpreted(&l), vec![jid(2003)]);
}

#[test]
fn a_revoked_declaration_raises_nothing() {
    let mut records = approvals(&at_approval());
    records.push(declared(2001, 1002, 30, vec![own(1, 2)]));
    records.push(Record::Revocation(Revocation::new(
        jid(2002),
        NonEmptySet::new(jid(2001), []),
        by(),
        JudgedAt::new(40),
        reason(),
    )));
    let l = ledger(records);
    assert_eq!(versions_of(&l).0, v(1));
    assert!(not_reinterpreted(&l).is_empty(), "{:?}", l.problems());
}

#[test]
fn a_declaration_raises_each_pin_once_and_to_a_later_version() {
    let make = |pins: Vec<PinReinterpretation>| {
        Reinterpreted::new(
            jid(1),
            jid(2),
            NonEmptyVec::from_vec(pins).unwrap(),
            by(),
            JudgedAt::new(1),
            reason(),
        )
    };
    assert_eq!(make(vec![own(2, 2)]), Err(ReinterpretedProblem::NotRaised));
    assert_eq!(make(vec![own(3, 2)]), Err(ReinterpretedProblem::NotRaised));
    assert_eq!(
        make(vec![artifact(
            NameForm::Spaced,
            artifact_v(1, 2),
            artifact_v(2, 1)
        )]),
        Err(ReinterpretedProblem::NotRaised)
    );
    assert_eq!(
        make(vec![own(1, 2), own(1, 3)]),
        Err(ReinterpretedProblem::PinTwice)
    );
    assert!(make(vec![own(1, 2), upstream(1, 2)]).is_ok());
}

#[test]
fn a_declaration_reads_back_as_written_with_each_kind_of_pin_and_the_path_form() {
    for pins in [
        vec![own(1, 2)],
        vec![upstream(1, 3)],
        vec![artifact(
            NameForm::Spaced,
            artifact_v(1, 1),
            artifact_v(1, 2),
        )],
        vec![
            own(2, 3),
            artifact(NameForm::Spaced, artifact_v(1, 1), artifact_v(2, 2)),
            upstream(1, 2),
        ],
    ] {
        let record = declared(7, 8, 9, pins);
        let canon = record.to_canon();
        assert_eq!(Record::from_canon(&canon), Ok(record.clone()), "{canon:?}");
        assert_eq!(
            map_of(&canon).get("kind"),
            Some(&Canon::str("reinterpreted"))
        );
    }
    // A pin of a record of the time before spaces is named as that record named it.
    let path_only = Record::Reinterpreted(
        Reinterpreted::new(
            jid(7),
            jid(8),
            NonEmptyVec::from_vec(vec![PinReinterpretation::Artifact {
                link: link("tests"),
                artifact: ArtifactKey::new(
                    crate::domain::shelf::artifact::Space::new(PATH_ONLY_SPACE).unwrap(),
                    crate::domain::shelf::artifact::ArtifactName::new("tests/a.rs").unwrap(),
                ),
                form: NameForm::PathOnly,
                from: artifact_v(1, 1),
                to: artifact_v(2, 1),
            }])
            .unwrap(),
            by(),
            JudgedAt::new(9),
            reason(),
        )
        .unwrap(),
    );
    let canon = path_only.to_canon();
    let pin = &list_of(map_of(&canon).get("pins").unwrap())[0];
    assert!(map_of(pin).contains_key("path"));
    assert!(!map_of(pin).contains_key("space"));
    assert_eq!(Record::from_canon(&canon), Ok(path_only));
}

#[test]
fn a_version_of_the_first_is_written_as_no_key_and_one_after_it_is_written() {
    let s = at_approval();
    let records = approvals(&s);
    let canon = records[1].to_canon();
    assert!(!map_of(&canon).contains_key("interpretation"));
    let frame = list_of(map_of(&canon).get("artifacts").unwrap());
    assert!(
        frame
            .iter()
            .all(|pin| !map_of(pin).contains_key("interpretation"))
    );
    // An explicit first version, a version 0 and a negative one are no records.
    for value in [
        Canon::Int(1),
        Canon::Int(0),
        Canon::Int(-2),
        Canon::str("2"),
    ] {
        let edited = with(&canon, "interpretation", value.clone());
        assert!(
            matches!(Record::from_canon(&edited), Err(RecordForm::Broken(_))),
            "{value:?}"
        );
    }
    // A later version reads back.
    let raised = with(&canon, "interpretation", Canon::Int(2));
    let record = Record::from_canon(&raised).unwrap();
    assert_eq!(record.to_canon(), raised);
}

#[test]
fn what_a_newer_whyshelf_could_write_is_newer_and_what_none_could_is_broken() {
    let canon = approvals(&at_approval())[1].to_canon();
    let newer = [
        (
            "a version this reader does not know",
            with(&canon, "v", Canon::Int(99)),
        ),
        ("a kind", with(&canon, "kind", Canon::str("someday"))),
        ("a verb", with(&canon, "verb", Canon::str("ponder"))),
        (
            "a key of the record",
            with(&canon, "mood", Canon::str("calm")),
        ),
        (
            "a key known elsewhere, in a map that does not know it",
            with_in_first(&canon, "frame", "actor", Canon::str("tester")),
        ),
        (
            "a prefix of a hash",
            with(&canon, "seen", Canon::str("blake3:00")),
        ),
        (
            "a kind of comparison",
            with_in_first(
                &canon,
                "artifacts",
                "compare",
                Canon::map([("kind", Canon::str("words")), ("ignore", Canon::list([]))]),
            ),
        ),
        ("a kind of key", {
            let pin = &list_of(map_of(&canon).get("frame").unwrap())[0];
            let key = map_of(pin).get("key").unwrap();
            let form = with(
                map_of(key).get("form").unwrap(),
                "kind",
                Canon::str("weird"),
            );
            with_in_first(&canon, "frame", "key", with(key, "form", form))
        }),
    ];
    for (what, edited) in newer {
        let read = Record::from_canon(&edited);
        assert!(
            matches!(&read, Err(form) if form.is_newer()),
            "{what}: {read:?}"
        );
    }
    let broken = [
        (
            "a known key of the wrong type",
            with(&canon, "at", Canon::str("ten")),
        ),
        ("a key missing", without(&canon, "subject")),
        (
            "a hash of the known prefix that is no hash",
            with(&canon, "seen", Canon::str("sha256:zz")),
        ),
        (
            "a version that is none",
            with(&canon, "interpretation", Canon::Int(0)),
        ),
    ];
    for (what, edited) in broken {
        let read = Record::from_canon(&edited);
        assert!(
            matches!(&read, Err(RecordForm::Broken(_))),
            "{what}: {read:?}"
        );
    }
    assert_eq!(
        Record::from_canon(&with(&canon, "mood", Canon::str("calm"))),
        Err(RecordForm::Newer(RecordProblem::UnknownKey {
            key: "mood".to_owned()
        }))
    );
    assert!(matches!(
        Record::from_canon(&with(&canon, "seen", Canon::str("blake3:00"))),
        Err(RecordForm::Newer(RecordProblem::BadValue {
            source: ValueError::HashPrefix,
            ..
        }))
    ));
    // A key it knows where it cannot be: an address of what was absent.
    let absent = shelf_with(
        vec![
            fr(1, &[]),
            sp_testing(2, &["FR-1"], &["tests/a.rs", "tests/b.rs"]),
        ],
        &[("tests/a.rs", Some(ArtifactHash::of_content(b"a")))],
    );
    let canon = approvals(&absent)[1].to_canon();
    let mut pins = list_of(map_of(&canon).get("artifacts").unwrap()).to_vec();
    let at = pins
        .iter()
        .position(|pin| map_of(pin).get("name") == Some(&Canon::str("tests/b.rs")))
        .expect("a pin of tests/b.rs");
    pins[at] = with(&pins[at], "address", Canon::str("blob"));
    let read = Record::from_canon(&with(&canon, "artifacts", Canon::List(pins)));
    assert!(
        matches!(
            &read,
            Err(RecordForm::Broken(RecordProblem::KeyNotAllowed { key, .. })) if key == "address"
        ),
        "{read:?}"
    );
}

#[test]
fn a_hash_made_under_an_older_version_is_reinterpreted_when_it_differs_and_raisable_when_not() {
    let then = shelf(vec![fr(1, &[]), fr(2, &["FR-1"])]);
    let first = approve(&then, &ledger(vec![]), 1, 1001, 10, None);
    let second = approve(&then, &ledger(vec![first.clone()]), 2, 1002, 20, None);
    let l = ledger(vec![first.clone(), second.clone()]);
    let later = || Interpretations::default().with_doc(v(2));

    // Nothing changed but the version: each approval holds, and its pins can be raised.
    let same = shelf(vec![fr(1, &[]), fr(2, &["FR-1"])]).interpreted_by(later());
    let assessment = assess_unasked(&same, &l, JudgedAt::new(100));
    assert!(assessment.standing_of(docid(1)).is_fresh_met());
    assert!(assessment.standing_of(docid(2)).is_fresh_met());
    let raisable = l.reinterpretable(&same);
    assert_eq!(raisable.len(), 2, "{raisable:?}");
    let of_two = raisable.iter().find(|r| r.subject() == docid(2)).unwrap();
    assert_eq!(of_two.approval(), jid(1002));
    assert_eq!(
        of_two.pins().iter().cloned().collect::<Vec<_>>(),
        vec![
            own(1, 2),
            PinReinterpretation::Upstream {
                link: link("base"),
                target: docid(1),
                from: v(1),
                to: v(2),
            }
        ]
    );

    // FR-1 differs: whether it was edited cannot be told.
    let edited = shelf(vec![fr_titled(1, "edited", &[]), fr(2, &["FR-1"])]).interpreted_by(later());
    let assessment = assess_unasked(&edited, &l, JudgedAt::new(100));
    assert!(
        causes_of(&assessment.standing_of(docid(1)))
            .iter()
            .any(|c| matches!(
                c,
                Cause::SelfReinterpreted { pinned, now } if *pinned == v(1) && *now == v(2)
            ))
    );
    assert!(
        causes_of(&assessment.standing_of(docid(2)))
            .iter()
            .any(|c| matches!(
                c,
                Cause::UpstreamReinterpreted { upstream, pinned, now }
                    if upstream.target() == docid(1) && *pinned == v(1) && *now == v(2)
            ))
    );

    // Raised, the same edit is an edit.
    let mut records = vec![first, second];
    for (n, r) in (3000..).zip(l.reinterpretable(&same)) {
        let id = jid(n);
        records.push(Record::Reinterpreted(
            r.declare(id, by(), JudgedAt::new(50)).unwrap(),
        ));
    }
    let raised = ledger(records);
    assert!(raised.reinterpretable(&same).is_empty());
    let assessment = assess_unasked(&edited, &raised, JudgedAt::new(100));
    assert!(
        causes_of(&assessment.standing_of(docid(1)))
            .iter()
            .any(|c| matches!(c, Cause::SelfChanged { .. }))
    );
}

#[test]
fn an_artifact_made_under_an_older_version_of_its_space_is_raisable_and_reinterpreted() {
    let s = at_approval();
    let l = ledger(approvals(&s));
    let later = Interpretations::new([(file_space(), v(2))].into_iter().collect());
    let same = at_approval().interpreted_by(later.clone());
    let of_two: Vec<_> = l
        .reinterpretable(&same)
        .into_iter()
        .filter(|r| r.subject() == docid(2))
        .collect();
    assert_eq!(of_two.len(), 1);
    assert!(of_two[0].pins().iter().any(|p| *p
        == artifact(
            NameForm::Spaced,
            ArtifactInterpretation::FIRST,
            artifact_v(2, 1)
        )));

    let edited = shelf_with(
        vec![fr(1, &[]), sp_testing(2, &["FR-1"], &["tests/a.rs"])],
        &[("tests/a.rs", Some(ArtifactHash::of_content(b"b")))],
    )
    .interpreted_by(later);
    let assessment = assess_unasked(&edited, &l, JudgedAt::new(100));
    assert!(
        causes_of(&assessment.standing_of(docid(2)))
            .iter()
            .any(|c| matches!(c, Cause::ArtifactReinterpreted { .. }))
    );
}

fn causes_of(standing: &Standing) -> Vec<Cause> {
    match standing {
        Standing::Approved {
            freshness: Freshness::Degraded(d),
            ..
        } => d.causes().iter().cloned().collect(),
        other => panic!("a degraded approval, got {other:?}"),
    }
}

fn map_of(canon: &Canon) -> &BTreeMap<String, Canon> {
    match canon {
        Canon::Map(map) => map,
        other => panic!("not a map: {other:?}"),
    }
}

fn list_of(canon: &Canon) -> &[Canon] {
    match canon {
        Canon::List(list) => list,
        other => panic!("not a list: {other:?}"),
    }
}

/// `canon` with `key` set to `value`.
fn with(canon: &Canon, key: &str, value: Canon) -> Canon {
    let mut map = map_of(canon).clone();
    map.insert(key.to_owned(), value);
    Canon::Map(map)
}

/// `canon` with no `key`.
fn without(canon: &Canon, key: &str) -> Canon {
    let mut map = map_of(canon).clone();
    map.remove(key);
    Canon::Map(map)
}

/// `canon` with `key` set to `value` in the first map of its list `list`.
fn with_in_first(canon: &Canon, list: &str, key: &str, value: Canon) -> Canon {
    let mut items = list_of(map_of(canon).get(list).unwrap()).to_vec();
    items[0] = with(&items[0], key, value);
    with(canon, list, Canon::List(items))
}
