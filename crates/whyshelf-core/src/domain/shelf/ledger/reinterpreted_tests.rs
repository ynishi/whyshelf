//! Tests of the declarations of reinterpretations: the one rule of the version a pin is
//! read as made under ([`ApprovalView::effective_interpretation`]), what `check` is
//! told of one that raises nothing, their canonical form, what a hash made under an
//! older version comes to, and which form of a record that cannot be read is newer and
//! which broken.

use std::collections::{BTreeMap, BTreeSet};

use crate::domain::canon::Canon;
use crate::domain::error::ValueError;
use crate::domain::shelf::artifact::{
    ArtifactHash, ArtifactInterpretation, ArtifactReading, EarlierAnswer, EarlierReadings,
    InterpretationVersion, KeptInterpretations, SpaceReadings,
};
use crate::domain::shelf::drift::{
    ArtifactReinterpretation, Interpretations, VersionChange, WayOut,
};
use crate::domain::shelf::fixtures_tests::{
    approve, by, docid, file_artifact, file_space, fr, fr_titled, jid, ledger, shelf,
    shelf_answered, shelf_with, sp_testing, standing,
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

/// A record of the hashes of the declaration `declaration` of the approval `approval`,
/// with one entry, for `tests/a.rs` under `tests`.
fn hashes(id: u128, declaration: u128, approval: u128, at: i64, hash: RaisedHash) -> Record {
    Record::ReinterpretedHashes(ReinterpretedHashes {
        id: jid(id),
        declaration: jid(declaration),
        approval: jid(approval),
        pins: NonEmptyVec::new(
            RaisedEntry {
                link: link("tests"),
                artifact: file_artifact("tests/a.rs"),
                form: NameForm::Spaced,
                hash,
            },
            Vec::new(),
        ),
        by: by(),
        at: JudgedAt::new(at),
        reason: reason(),
    })
}

/// What `judge reinterpret` raises on `s`, reading no earlier version.
fn raise_of(l: &Ledger, s: &Shelf) -> Vec<Reinterpretable> {
    l.reinterpretation(s, &ArtifactReadings::new(), &EarlierReadings::new())
        .raise
}

/// The records a raise writes.
fn records_of(declared: Declared) -> Vec<Record> {
    match declared {
        Declared::Alone(declaration) => vec![Record::Reinterpreted(declaration)],
        Declared::WithHashes(declaration, hashes) => vec![
            Record::ReinterpretedHashes(hashes),
            Record::Reinterpreted(declaration),
        ],
    }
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
    // The step of the artifact's space applies with its record of hashes.
    records.push(hashes(3001, 2001, 1002, 30, RaisedHash::Pinned));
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
    let raisable = raise_of(&l, &same);
    assert_eq!(raisable.len(), 2, "{raisable:?}");
    let of_two = raisable.iter().find(|r| r.subject() == docid(2)).unwrap();
    assert_eq!(of_two.approval(), jid(1002));
    assert!(
        of_two
            .pins()
            .iter()
            .all(|raise| matches!(raise, PinRaise::Doc(_)))
    );
    assert_eq!(
        of_two
            .pins()
            .iter()
            .map(|raise| raise.pin().clone())
            .collect::<Vec<_>>(),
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
    for (n, r) in (3000..).zip(raise_of(&l, &same)) {
        let declared = r
            .declare((jid(n), jid(n + 500)), by(), JudgedAt::new(50))
            .unwrap();
        // No artifact's space is raised: the declaration alone.
        assert!(matches!(declared, Declared::Alone(_)), "{declared:?}");
        records.extend(records_of(declared));
    }
    let raised = ledger(records);
    assert!(raise_of(&raised, &same).is_empty());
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
    let later = Interpretations::new(
        [(file_space(), v(2))].into_iter().collect(),
        KeptInterpretations::new(),
    );
    let same = at_approval().interpreted_by(later.clone());
    let of_two: Vec<_> = raise_of(&l, &same)
        .into_iter()
        .filter(|r| r.subject() == docid(2))
        .collect();
    assert_eq!(of_two.len(), 1);
    assert!(of_two[0].pins().iter().any(|p| *p
        == PinRaise::ArtifactSpace {
            pin: artifact(
                NameForm::Spaced,
                ArtifactInterpretation::FIRST,
                artifact_v(2, 1)
            ),
            raise: SpaceRaise::Same,
        }));

    let edited = shelf_with(
        vec![fr(1, &[]), sp_testing(2, &["FR-1"], &["tests/a.rs"])],
        &[("tests/a.rs", Some(ArtifactHash::of_content(b"b")))],
    )
    .interpreted_by(later);
    let assessment = assess_unasked(&edited, &l, JudgedAt::new(100));
    // The space keeps no earlier version: the way out is to approve it again.
    assert!(
        causes_of(&assessment.standing_of(docid(2)))
            .iter()
            .any(|c| matches!(
                c,
                Cause::ArtifactReinterpreted {
                    way_out: WayOut::ApproveAgain,
                    ..
                }
            ))
    );
    // One that keeps the version the pin was made under is checked by
    // `judge reinterpret`.
    let mut kept = KeptInterpretations::new();
    kept.insert(file_space(), NonEmptySet::new(v(1), []));
    let keeping = shelf_with(
        vec![fr(1, &[]), sp_testing(2, &["FR-1"], &["tests/a.rs"])],
        &[("tests/a.rs", Some(ArtifactHash::of_content(b"b")))],
    )
    .interpreted_by(Interpretations::new(
        [(file_space(), v(2))].into_iter().collect(),
        kept,
    ));
    let assessment = assess_unasked(&keeping, &l, JudgedAt::new(100));
    assert!(
        causes_of(&assessment.standing_of(docid(2)))
            .iter()
            .any(|c| matches!(
                c,
                Cause::ArtifactReinterpreted {
                    way_out: WayOut::Reinterpret,
                    ..
                }
            ))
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

/// The step of the space of `tests/a.rs` from version 1 to 2.
fn space_step() -> PinReinterpretation {
    artifact(NameForm::Spaced, artifact_v(1, 1), artifact_v(2, 1))
}

fn of(text: &str) -> ArtifactHash {
    ArtifactHash::of_content(text.as_bytes())
}

/// What SP-2's pin of `tests/a.rs` is read as having seen in `l`.
fn seen_of(l: &Ledger) -> PinnedArtifact {
    let view = standing(l, docid(2)).view();
    let pin = view.artifacts().iter().next().expect("a pin of tests/a.rs");
    view.effective_artifact(pin).seen().clone()
}

/// The space `file` at version 2, keeping version 1.
fn keeping_v1() -> Interpretations {
    let mut kept = KeptInterpretations::new();
    kept.insert(file_space(), NonEmptySet::new(v(1), []));
    Interpretations::new([(file_space(), v(2))].into_iter().collect(), kept)
}

/// What the space `file` read of `tests/a.rs` under version 1: `content`, or nothing.
fn read_v1(content: Option<&[u8]>) -> EarlierReadings {
    earlier_v1(match content {
        Some(bytes) => ArtifactReading::of_bytes(bytes, &BTreeSet::from([Comparison::Bytes]), None),
        None => ArtifactReading::absent(),
    })
}

/// What the space `file` read of `tests/a.rs` under version 1: `reading`.
fn earlier_v1(reading: ArtifactReading) -> EarlierReadings {
    let mut readings = EarlierReadings::new();
    readings.insert(
        file_space(),
        v(1),
        EarlierAnswer::Read(SpaceReadings::from([(
            file_artifact("tests/a.rs").name().clone(),
            reading,
        )])),
    );
    readings
}

#[test]
fn a_step_of_an_artifacts_space_applies_only_when_its_pair_is_whole() {
    let mut records = approvals(&at_approval());
    records.push(declared(2001, 1002, 30, vec![space_step()]));
    let l = ledger(records.clone());
    // The declaration alone: the step does not apply, check warns, and it is no problem.
    assert_eq!(versions_of(&l).2, ArtifactInterpretation::FIRST);
    assert!(not_reinterpreted(&l).is_empty(), "{:?}", l.problems());
    assert_eq!(
        l.reinterpretation_warnings(),
        [ReinterpretationWarning::Incomplete {
            approval: jid(1002),
            declaration: jid(2001),
            link: link("tests"),
            artifact: file_artifact("tests/a.rs"),
        }]
    );
    assert!(matches!(
        l.raised_step(jid(1002), &space_step()),
        Some(RaisedStep::NotApplied { .. })
    ));
    // A step of a document's version needs no pair.
    assert_eq!(l.raised_step(jid(1002), &own(1, 2)), None);

    records.push(hashes(3001, 2001, 1002, 30, RaisedHash::Pinned));
    let l = ledger(records);
    assert_eq!(versions_of(&l).2, artifact_v(2, 1));
    assert!(l.reinterpretation_warnings().is_empty());
    assert!(matches!(
        l.raised_step(jid(1002), &space_step()),
        Some(RaisedStep::Applied { by, hash: RaisedHash::Pinned, settled })
            if *by == jid(2001) && settled.is_empty()
    ));
    assert!(l.settled_of(docid(2)).is_empty());
    // `pinned`: the hash and address are the pin's own.
    assert_eq!(
        seen_of(&l),
        PinnedArtifact::Present {
            hash: of("a"),
            address: None
        }
    );
}

#[test]
fn of_two_whole_declarations_of_a_step_the_later_applies_and_the_earlier_is_settled() {
    let address = ContentAddress::from_validated("blob-two".to_owned()).unwrap();
    let mut records = approvals(&at_approval());
    records.push(declared(2001, 1002, 30, vec![space_step()]));
    records.push(hashes(
        3001,
        2001,
        1002,
        30,
        RaisedHash::Now {
            hash: of("one"),
            address: None,
        },
    ));
    records.push(declared(2002, 1002, 40, vec![space_step()]));
    records.push(hashes(
        3002,
        2002,
        1002,
        40,
        RaisedHash::Now {
            hash: of("two"),
            address: Some(address.clone()),
        },
    ));
    // Whatever order the files are read in.
    for order in [records.clone(), records.iter().rev().cloned().collect()] {
        let l = ledger(order);
        assert_eq!(
            seen_of(&l),
            PinnedArtifact::Present {
                hash: of("two"),
                address: Some(address.clone())
            }
        );
        assert_eq!(
            l.settled_of(docid(2)),
            vec![SettledReinterpretation::Superseded {
                declaration: jid(2001),
                by: jid(2002),
            }]
        );
        assert!(l.reinterpretation_warnings().is_empty());
        assert!(not_reinterpreted(&l).is_empty(), "{:?}", l.problems());
    }

    // The later one withdrawn, the earlier applies again, and the later's record of
    // hashes is unused.
    let mut withdrawn = records.clone();
    withdrawn.push(Record::Revocation(Revocation::new(
        jid(2003),
        NonEmptySet::new(jid(2002), []),
        by(),
        JudgedAt::new(50),
        reason(),
    )));
    let l = ledger(withdrawn);
    assert_eq!(
        seen_of(&l),
        PinnedArtifact::Present {
            hash: of("one"),
            address: None
        }
    );
    assert_eq!(
        l.settled_of(docid(2)),
        vec![SettledReinterpretation::Unused { record: jid(3002) }]
    );

    // A declaration not whole before a whole one: the whole one applies, the other is
    // settled, and nothing is warned of.
    let mut records = approvals(&at_approval());
    records.push(declared(2001, 1002, 30, vec![space_step()]));
    records.push(declared(2002, 1002, 40, vec![space_step()]));
    records.push(hashes(3002, 2002, 1002, 40, RaisedHash::Pinned));
    let l = ledger(records);
    assert_eq!(versions_of(&l).2, artifact_v(2, 1));
    assert!(l.reinterpretation_warnings().is_empty());
    assert_eq!(
        l.settled_of(docid(2)),
        vec![SettledReinterpretation::Superseded {
            declaration: jid(2001),
            by: jid(2002),
        }]
    );
}

#[test]
fn a_record_of_hashes_with_no_declaration_is_unused_and_an_entry_of_no_raised_pin_is_ignored() {
    let mut records = approvals(&at_approval());
    // No declaration 2999.
    records.push(hashes(3001, 2999, 1002, 30, RaisedHash::Pinned));
    // A declaration that raises no artifact's space, and an entry of its record that
    // names the artifact.
    records.push(declared(2001, 1002, 40, vec![own(1, 2)]));
    records.push(hashes(3002, 2001, 1002, 40, RaisedHash::Pinned));
    let l = ledger(records);
    assert_eq!(
        l.settled_of(docid(2)),
        vec![
            SettledReinterpretation::Unused { record: jid(3001) },
            SettledReinterpretation::EntryIgnored {
                record: jid(3002),
                declaration: jid(2001),
                link: link("tests"),
                artifact: file_artifact("tests/a.rs"),
            },
        ]
    );
    // Neither is a warning or a problem, and nothing of them is told of another document.
    assert!(l.reinterpretation_warnings().is_empty());
    assert!(not_reinterpreted(&l).is_empty(), "{:?}", l.problems());
    assert!(l.settled_of(docid(1)).is_empty());
}

#[test]
fn a_pin_whose_hash_differs_under_a_kept_version_is_raised_when_its_content_did_not_change() {
    let l = ledger(approvals(&at_approval()));
    let now = shelf_with(
        vec![fr(1, &[]), sp_testing(2, &["FR-1"], &["tests/a.rs"])],
        &[("tests/a.rs", Some(of("b")))],
    )
    .interpreted_by(keeping_v1());
    // The one pin is asked, under the version it was made under.
    let asked: Vec<_> = l
        .earlier_asks(&now)
        .iter()
        .map(|(space, version, names)| {
            (
                space.clone(),
                version,
                names.keys().cloned().collect::<Vec<_>>(),
            )
        })
        .collect();
    assert_eq!(
        asked,
        vec![(
            file_space(),
            v(1),
            vec![file_artifact("tests/a.rs").name().clone()]
        )]
    );
    assert_eq!(
        l.reinterpret_candidates(&now),
        Candidates {
            same: 0,
            to_check: 1
        }
    );

    // The same hash under the earlier version: raised, with the hash under this one.
    let reinterpretation = l.reinterpretation(&now, &ArtifactReadings::new(), &read_v1(Some(b"a")));
    assert!(reinterpretation.kept.is_empty(), "{reinterpretation:?}");
    let of_two = reinterpretation
        .raise
        .iter()
        .find(|one| one.subject() == docid(2))
        .unwrap()
        .clone();
    let raise = of_two
        .pins()
        .iter()
        .find_map(|one| match one {
            PinRaise::ArtifactSpace { raise, .. } => Some(raise.clone()),
            PinRaise::Doc(_) | PinRaise::ArtifactComparison(_) => None,
        })
        .unwrap();
    assert_eq!(
        raise,
        SpaceRaise::SameUnderEarlier {
            version: v(1),
            hash: of("b"),
            address: None,
        }
    );
    assert_eq!(
        raise.entry(),
        RaisedHash::Now {
            hash: of("b"),
            address: None
        }
    );

    // Declared: the declaration in the form it always had, with its record of hashes.
    let Declared::WithHashes(declaration, hashes_record) = of_two
        .declare((jid(2001), jid(3001)), by(), JudgedAt::new(50))
        .unwrap()
    else {
        panic!("a declaration with its record of hashes");
    };
    assert_eq!(hashes_record.declaration(), jid(2001));
    assert_eq!(hashes_record.approval(), jid(1002));
    assert_eq!(hashes_record.pins().len(), 1);
    assert_eq!(hashes_record.reason(), declaration.reason());
    assert!(
        declaration
            .reason()
            .as_str()
            .starts_with("whyshelf read each content under the version")
    );
    let canon = Record::Reinterpreted(declaration.clone()).to_canon();
    assert_eq!(
        map_of(&canon)
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        [
            "actor", "approval", "at", "id", "kind", "pins", "reason", "v"
        ]
    );
    assert_eq!(
        Record::from_canon(&canon),
        Ok(Record::Reinterpreted(declaration.clone()))
    );

    // Raised, the pin is fresh: read as made under 2, with the hash under 2.
    let mut records = approvals(&at_approval());
    records.push(Record::ReinterpretedHashes(hashes_record));
    records.push(Record::Reinterpreted(declaration));
    let raised = ledger(records);
    assert!(
        assess_unasked(&now, &raised, JudgedAt::new(100))
            .standing_of(docid(2))
            .is_fresh_met()
    );

    // What else the earlier version reads leaves the pin stale, with why.
    for (earlier, why) in [
        (
            read_v1(Some(b"c")),
            KeptStale::EarlierDiffers { version: v(1) },
        ),
        (read_v1(None), KeptStale::EarlierAbsent { version: v(1) }),
        (EarlierReadings::new(), KeptStale::NotKept { version: v(1) }),
    ] {
        let reinterpretation = l.reinterpretation(&now, &ArtifactReadings::new(), &earlier);
        assert_eq!(
            reinterpretation
                .kept
                .iter()
                .map(|kept| kept.why.clone())
                .collect::<Vec<_>>(),
            vec![why]
        );
        assert!(
            reinterpretation
                .raise
                .iter()
                .all(|one| one.subject() != docid(2))
        );
    }
}

#[test]
fn a_record_of_hashes_reads_back_as_written_and_what_no_whyshelf_wrote_is_told_apart() {
    let pinned = hashes(3001, 2001, 1002, 30, RaisedHash::Pinned);
    let now = hashes(
        3002,
        2001,
        1002,
        30,
        RaisedHash::Now {
            hash: of("b"),
            address: Some(ContentAddress::from_validated("blob-b".to_owned()).unwrap()),
        },
    );
    for record in [&pinned, &now] {
        assert_eq!(Record::from_canon(&record.to_canon()).as_ref(), Ok(record));
    }
    let newer = |canon: &Canon| Record::from_canon(canon).unwrap_err().is_newer();
    let canon = now.to_canon();
    // A word of `as` or a key this whyshelf does not know: a newer whyshelf wrote it.
    assert!(newer(&with_in_first(
        &canon,
        "pins",
        "as",
        Canon::str("later")
    )));
    assert!(newer(&with_in_first(
        &canon,
        "pins",
        "mood",
        Canon::str("calm")
    )));
    assert!(newer(&with(&canon, "mood", Canon::str("calm"))));
    // `pinned` with a hash, `now` with none, and no entry: no whyshelf wrote it.
    assert!(!newer(&with_in_first(
        &pinned.to_canon(),
        "pins",
        "hash",
        Canon::str(of("b").to_string())
    )));
    let mut items = list_of(map_of(&canon).get("pins").unwrap()).to_vec();
    items[0] = without(&items[0], "hash");
    assert!(!newer(&with(&canon, "pins", Canon::List(items))));
    assert!(!newer(&with(&canon, "pins", Canon::List(Vec::new()))));
}

/// SP-2 tested by `tests/a.rs` at `a` (or nothing) and `tests/b.rs` at `b`.
fn at_approval_of_two(a: Option<&str>) -> Shelf {
    shelf_with(
        vec![
            fr(1, &[]),
            sp_testing(2, &["FR-1"], &["tests/a.rs", "tests/b.rs"]),
        ],
        &[("tests/a.rs", a.map(of)), ("tests/b.rs", Some(of("b")))],
    )
}

#[test]
fn a_step_not_whole_of_an_approval_that_no_longer_stands_is_warned_of_by_no_one() {
    let mut records = approvals(&at_approval());
    records.push(declared(2001, 1002, 30, vec![space_step()]));
    assert_eq!(ledger(records.clone()).reinterpretation_warnings().len(), 1);
    // The content changed too; SP-2 is approved again, and the step of the approval
    // before it has no way out: it is not warned of.
    let changed = shelf_with(
        vec![fr(1, &[]), sp_testing(2, &["FR-1"], &["tests/a.rs"])],
        &[("tests/a.rs", Some(of("changed")))],
    );
    records.push(approve(
        &changed,
        &ledger(records.clone()),
        2,
        1003,
        40,
        None,
    ));
    let l = ledger(records);
    assert_eq!(standing(&l, docid(2)).view().judgement(), jid(1003));
    assert!(l.reinterpretation_warnings().is_empty());
}

#[test]
fn a_declaration_not_whole_after_the_one_that_applies_is_settled_by_it_and_warns_of_nothing() {
    let mut records = approvals(&at_approval());
    records.push(declared(2001, 1002, 30, vec![space_step()]));
    records.push(hashes(3001, 2001, 1002, 30, RaisedHash::Pinned));
    records.push(declared(2002, 1002, 40, vec![space_step()]));
    let l = ledger(records);
    assert!(matches!(
        l.raised_step(jid(1002), &space_step()),
        Some(RaisedStep::Applied { by, .. }) if *by == jid(2001)
    ));
    assert_eq!(
        l.settled_of(docid(2)),
        vec![SettledReinterpretation::Superseded {
            declaration: jid(2002),
            by: jid(2001),
        }]
    );
    assert!(l.reinterpretation_warnings().is_empty());
    assert_eq!(versions_of(&l).2, artifact_v(2, 1));
}

#[test]
fn a_hash_raised_to_with_no_address_keeps_none_of_the_address_pinned_beside_it() {
    let reading = ArtifactReading::of_bytes(
        b"a",
        &BTreeSet::from([Comparison::Bytes]),
        Some(ContentAddress::from_validated("blob-a".to_owned()).unwrap()),
    );
    let addressed = shelf_answered(
        vec![fr(1, &[]), sp_testing(2, &["FR-1"], &["tests/a.rs"])],
        &[("tests/a.rs", reading.clone())],
    );
    // SP-2 approved with the address its artifact was read with, as an approval takes
    // it (`ApproveFrame::addressed`).
    let first = approve(&addressed, &ledger(vec![]), 1, 1001, 10, None);
    let frame = frame_approve(&addressed, &ledger(vec![first.clone()]), docid(2))
        .unwrap()
        .addressed(
            &BTreeMap::new(),
            &ArtifactReadings::from_iter([(
                file_space(),
                file_artifact("tests/a.rs").name().clone(),
                reading,
            )]),
            None,
        );
    let second = Record::Decision(
        Decision::approve(jid(1002), frame, None, None, by(), JudgedAt::new(20), None).unwrap(),
    );
    let mut records = vec![first, second];
    let approved = ledger(records.clone());
    assert_eq!(
        seen_of(&approved),
        PinnedArtifact::Present {
            hash: of("a"),
            address: Some(ContentAddress::from_validated("blob-a".to_owned()).unwrap()),
        }
    );
    records.push(declared(2001, 1002, 30, vec![space_step()]));
    records.push(hashes(
        3001,
        2001,
        1002,
        30,
        RaisedHash::Now {
            hash: of("b"),
            address: None,
        },
    ));
    let l = ledger(records);
    assert_eq!(
        seen_of(&l),
        PinnedArtifact::Present {
            hash: of("b"),
            address: None
        }
    );
}

#[test]
fn a_now_on_a_pin_of_absence_is_ignored_and_leaves_the_step_not_whole() {
    let absent = shelf_with(
        vec![fr(1, &[]), sp_testing(2, &["FR-1"], &["tests/a.rs"])],
        &[("tests/a.rs", None)],
    );
    let mut records = approvals(&absent);
    records.push(declared(2001, 1002, 30, vec![space_step()]));
    records.push(hashes(
        3001,
        2001,
        1002,
        30,
        RaisedHash::Now {
            hash: of("b"),
            address: None,
        },
    ));
    let l = ledger(records);
    assert_eq!(
        l.settled_of(docid(2)),
        vec![SettledReinterpretation::EntryIgnored {
            record: jid(3001),
            declaration: jid(2001),
            link: link("tests"),
            artifact: file_artifact("tests/a.rs"),
        }]
    );
    assert!(matches!(
        l.raised_step(jid(1002), &space_step()),
        Some(RaisedStep::NotApplied { .. })
    ));
    assert_eq!(
        l.reinterpretation_warnings(),
        [ReinterpretationWarning::Incomplete {
            approval: jid(1002),
            declaration: jid(2001),
            link: link("tests"),
            artifact: file_artifact("tests/a.rs"),
        }]
    );
    assert_eq!(seen_of(&l), PinnedArtifact::Absent);
}

#[test]
fn the_other_answers_under_the_earlier_version_and_now_leave_the_pin_stale_with_why() {
    let l = ledger(approvals(&at_approval()));
    let differs = shelf_with(
        vec![fr(1, &[]), sp_testing(2, &["FR-1"], &["tests/a.rs"])],
        &[("tests/a.rs", Some(of("b")))],
    )
    .interpreted_by(keeping_v1());
    // Cannot be told under the earlier version.
    let why = NonBlank::new("cannot read it").unwrap();
    let reinterpretation = l.reinterpretation(
        &differs,
        &ArtifactReadings::new(),
        &earlier_v1(ArtifactReading::cannot_tell(why.clone())),
    );
    assert_eq!(
        reinterpretation
            .kept
            .iter()
            .map(|kept| kept.why.clone())
            .collect::<Vec<_>>(),
        vec![KeptStale::EarlierUntold {
            version: v(1),
            why: Untold::Said(why.clone()),
        }]
    );

    // Cannot be told now, made under an older version.
    let untold = shelf_answered(
        vec![fr(1, &[]), sp_testing(2, &["FR-1"], &["tests/a.rs"])],
        &[("tests/a.rs", ArtifactReading::cannot_tell(why.clone()))],
    )
    .interpreted_by(keeping_v1());
    assert!(l.earlier_asks(&untold).is_empty());
    let reinterpretation =
        l.reinterpretation(&untold, &ArtifactReadings::new(), &EarlierReadings::new());
    assert_eq!(
        reinterpretation
            .kept
            .iter()
            .map(|kept| kept.why.clone())
            .collect::<Vec<_>>(),
        vec![KeptStale::UntoldNow {
            why: Untold::Said(why)
        }]
    );

    // Another hash under the earlier version, joined to the pinned one by a declaration
    // of the same meaning: raised, with the declaration.
    let mut records = approvals(&at_approval());
    records.push(Record::SameMeaning(
        SameMeaning::new(
            jid(4001),
            SameMeaningOf::Artifact {
                artifact: file_artifact("tests/a.rs"),
                from: NonEmptySet::new(of("a"), []),
                to: of("c"),
            },
            by(),
            JudgedAt::new(25),
            reason(),
        )
        .unwrap(),
    ));
    let joined = ledger(records);
    let reinterpretation =
        joined.reinterpretation(&differs, &ArtifactReadings::new(), &read_v1(Some(b"c")));
    assert!(reinterpretation.kept.is_empty(), "{reinterpretation:?}");
    let raised: Vec<SpaceRaise> = reinterpretation
        .raise
        .iter()
        .flat_map(|one| one.pins().iter())
        .filter_map(|one| match one {
            PinRaise::ArtifactSpace { raise, .. } => Some(raise.clone()),
            PinRaise::Doc(_) | PinRaise::ArtifactComparison(_) => None,
        })
        .collect();
    assert_eq!(
        raised,
        vec![SpaceRaise::KeptMeaningUnderEarlier {
            version: v(1),
            declared: NonEmptyVec::new(jid(4001), Vec::new()),
            hash: of("b"),
            address: None,
        }]
    );
}

#[test]
fn one_approval_raises_its_document_pins_and_its_artifact_pins_in_one_declaration() {
    // The documents' interpretation and the space's both go up; `tests/a.rs` differs
    // under the new version of the space and `tests/b.rs` does not.
    let l = ledger(approvals(&at_approval_of_two(Some("a"))));
    let now = shelf_with(
        vec![
            fr(1, &[]),
            sp_testing(2, &["FR-1"], &["tests/a.rs", "tests/b.rs"]),
        ],
        &[
            ("tests/a.rs", Some(of("a2"))),
            ("tests/b.rs", Some(of("b"))),
        ],
    )
    .interpreted_by(keeping_v1().with_doc(v(2)));
    // Only the pin whose hash differs is read under the earlier version; no document is.
    let asked: Vec<_> = l
        .earlier_asks(&now)
        .iter()
        .flat_map(|(_, _, names)| names.keys().cloned().collect::<Vec<_>>())
        .collect();
    assert_eq!(asked, vec![file_artifact("tests/a.rs").name().clone()]);

    let reinterpretation = l.reinterpretation(&now, &ArtifactReadings::new(), &read_v1(Some(b"a")));
    assert!(reinterpretation.kept.is_empty(), "{reinterpretation:?}");
    let of_two = reinterpretation
        .raise
        .iter()
        .find(|one| one.subject() == docid(2))
        .unwrap()
        .clone();
    let kinds: Vec<&str> = of_two
        .pins()
        .iter()
        .map(|one| match one {
            PinRaise::Doc(PinReinterpretation::Own { .. }) => "own",
            PinRaise::Doc(_) => "upstream",
            PinRaise::ArtifactComparison(_) => "comparison",
            PinRaise::ArtifactSpace {
                raise: SpaceRaise::Same,
                ..
            } => "space, the same",
            PinRaise::ArtifactSpace {
                raise: SpaceRaise::SameUnderEarlier { .. },
                ..
            } => "space, the same under the earlier",
            PinRaise::ArtifactSpace {
                raise: SpaceRaise::KeptMeaningUnderEarlier { .. },
                ..
            } => "space, kept in its meaning",
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "own",
            "upstream",
            "space, the same under the earlier",
            "space, the same"
        ]
    );
    let Declared::WithHashes(declaration, hashes_record) = of_two
        .declare((jid(2001), jid(3001)), by(), JudgedAt::new(50))
        .unwrap()
    else {
        panic!("a declaration with its record of hashes");
    };
    assert_eq!(declaration.pins().len(), 4);
    // An entry for each pin whose space is raised, and none for a document's.
    let entries: Vec<(String, RaisedHash)> = hashes_record
        .pins()
        .iter()
        .map(|entry| (entry.artifact().name().to_string(), entry.hash().clone()))
        .collect();
    assert_eq!(
        entries,
        vec![
            (
                "tests/a.rs".to_owned(),
                RaisedHash::Now {
                    hash: of("a2"),
                    address: None
                }
            ),
            ("tests/b.rs".to_owned(), RaisedHash::Pinned),
        ]
    );
}

#[test]
fn only_a_hash_that_differs_under_a_kept_version_of_its_space_alone_is_asked() {
    let l = ledger(approvals(&at_approval()));
    let docs = || vec![fr(1, &[]), sp_testing(2, &["FR-1"], &["tests/a.rs"])];
    let at = |hash: &str| shelf_with(docs(), &[("tests/a.rs", Some(of(hash)))]);
    let unkept = Interpretations::new(
        [(file_space(), v(2))].into_iter().collect(),
        KeptInterpretations::new(),
    );
    // The hash the same under the newer version, a version the space does not keep, a
    // pin of the version of this build, and the documents (raised under a newer
    // version of theirs): nothing is asked.
    for (shelf, what) in [
        (at("a").interpreted_by(keeping_v1()), "the same hash"),
        (at("b").interpreted_by(unkept), "a version not kept"),
        (at("b"), "the version of this build"),
        (
            at("a").interpreted_by(Interpretations::default().with_doc(v(2))),
            "documents of an older version",
        ),
    ] {
        assert!(l.earlier_asks(&shelf).is_empty(), "{what}");
    }
}

#[test]
fn a_hash_of_a_version_its_space_keeps_is_reinterpreted_and_any_other_is_approved_again() {
    let space = file_space();
    let change = VersionChange {
        pinned: v(1),
        now: v(2),
    };
    let kept = keeping_v1();
    let unkept = Interpretations::new(
        [(file_space(), v(2))].into_iter().collect(),
        KeptInterpretations::new(),
    );
    assert_eq!(
        WayOut::of(&space, &ArtifactReinterpretation::Space(change), &kept),
        WayOut::Reinterpret
    );
    for (changed, interpretations) in [
        (ArtifactReinterpretation::Space(change), &unkept),
        (ArtifactReinterpretation::Comparison(change), &kept),
        (
            ArtifactReinterpretation::Both {
                space: change,
                comparison: change,
            },
            &kept,
        ),
    ] {
        assert_eq!(
            WayOut::of(&space, &changed, interpretations),
            WayOut::ApproveAgain,
            "{changed:?}"
        );
    }
}
