//! Tests of the answer of `check` for the related approved documents a pending document
//! has not met: the sentence of the ways to meet one, the lines on stderr, the fault at
//! strength `error` and no line for it, the entry that names nothing, and the key left
//! out where `[check]` writes no `unmet`. The report of the documents is made by the
//! domain, from a shelf built here.

use std::collections::{BTreeMap, BTreeSet};

use whyshelf_core::app::shelf::{BooksCheck, CheckFault, DeclarationCheck, Health, Names};
use whyshelf_core::domain::actor::{Actor, Attribution};
use whyshelf_core::domain::id::{DocId, EntityId};
use whyshelf_core::domain::location::RelPath;
use whyshelf_core::domain::nonempty::NonBlank;
use whyshelf_core::domain::shelf::artifact::{ArtifactReadings, KnownSpaces, Listings};
use whyshelf_core::domain::shelf::build::{DocReading, RangeReading, RawValue, Shelf};
use whyshelf_core::domain::shelf::freshness::{FreshnessLevel, StandingKind, assess};
use whyshelf_core::domain::shelf::ledger::{
    Admit, Decision, JudgedAt, JudgementId, Ledger, Record, frame_approve,
};
use whyshelf_core::domain::shelf::related::{Related, RelatedQuery, rank};
use whyshelf_core::domain::shelf::schema::{
    BookSchemaDecl, CheckDecl, CheckRules, EntryName, FaultSeverity, FieldEntryDecl, FieldPresence,
    FieldTypeDecl, KeyPatternDecl, Propagation, Schema, UnmetDecl,
};
use whyshelf_core::domain::shelf::sharing::SharingCheck;
use whyshelf_core::domain::shelf::unmet::{
    NameMiss, NamedMiss, UnmetCheck, UnmetEntry, UnmetOf, UnmetPair, Way,
};

use super::unmet::unmet_detail;
use super::*;

fn docid(n: u8) -> DocId {
    DocId::new(
        format!("01900000-0000-7000-8000-0000000000{n:02x}")
            .parse::<EntityId>()
            .unwrap(),
    )
}

fn name(text: &str) -> EntryName {
    EntryName::new(text).unwrap()
}

/// The note `N-<n>` of this title and no body.
fn note(n: u8, title: &str) -> DocReading {
    let entries = BTreeMap::from([
        ("id".to_owned(), RawValue::Text(docid(n).to_string())),
        ("key".to_owned(), RawValue::Text(format!("N-{n}"))),
        ("title".to_owned(), RawValue::Text(title.to_owned())),
    ]);
    DocReading::Parsed {
        origin: format!("notes/n-{n}.md").parse::<RelPath>().unwrap(),
        entries,
        body: String::new(),
    }
}

/// Three notes: N-1 and N-2 are about the same, N-3 is not.
fn shelf() -> Shelf {
    let book = BookSchemaDecl {
        name: "note".to_owned(),
        dir: "notes".to_owned(),
        scope: Default::default(),
        key: KeyPatternDecl::Prefixed {
            prefix: "N".to_owned(),
        },
        description: None,
        fields: vec![FieldEntryDecl {
            name: "title".to_owned(),
            ty: FieldTypeDecl::Word("text".to_owned()),
            presence: FieldPresence::Required,
        }],
        links: Vec::new(),
    };
    let schema = Schema::validate(vec![book], &KnownSpaces::from(BTreeSet::new())).unwrap();
    let readings = vec![
        note(1, "alpha beta gamma"),
        note(2, "alpha beta gamma"),
        note(3, "zeta"),
    ];
    let mut held = Some(readings);
    let ranges = schema
        .ranges()
        .into_iter()
        .map(|of| RangeReading::listed(of, held.take().unwrap_or_default()))
        .collect();
    Shelf::build(&schema, ranges, &ArtifactReadings::new())
}

/// N-2 as a candidate of N-1, N-2 and N-3 being approved: what the domain ranks.
fn candidate() -> (Related, StandingKind) {
    let shelf = shelf();
    let mut records = Vec::new();
    for (n, subject) in [(1u8, 2u8), (2, 3)] {
        let frame = frame_approve(
            &shelf,
            &Ledger::build(records.clone(), &Admit::unruled()),
            docid(subject),
        )
        .unwrap();
        let by = Attribution::one(Actor::new("tester").unwrap());
        let judgement = JudgementId::new(
            format!("01900000-0000-7000-8000-0000000001{n:02x}")
                .parse::<EntityId>()
                .unwrap(),
        );
        records.push(Record::Decision(
            Decision::approve(judgement, frame, None, by, JudgedAt::new(10), None).unwrap(),
        ));
    }
    let decided = Ledger::build(records, &Admit::unruled());
    let assessment = assess(&shelf, &decided, JudgedAt::new(100), &Listings::NotAsked);
    let query = RelatedQuery::of_doc(&shelf, docid(1)).unwrap();
    let related = rank(&shelf, assessment.standings(), &query)
        .into_vec()
        .into_iter()
        .next()
        .expect("N-2 is related to N-1");
    assert_eq!(related.id(), docid(2));
    let standing = assessment.standing_of(docid(2)).kind();
    assert_eq!(standing, StandingKind::Approved(FreshnessLevel::Fresh));
    (related, standing)
}

/// The entry of N-1 that has not met N-2 (the ways as given), and names these items
/// that name nothing.
fn entry(ways: Vec<Way>, names_nothing: &[&str]) -> UnmetEntry {
    let (related, standing) = candidate();
    UnmetEntry {
        doc: docid(1),
        unmet: vec![UnmetPair {
            related,
            standing,
            of: UnmetOf { ways },
        }],
        names_nothing: names_nothing
            .iter()
            .map(|written| NameMiss {
                written: NonBlank::new(*written).unwrap(),
                why: NamedMiss::NoDocument,
            })
            .collect(),
    }
}

fn link_ways() -> Vec<Way> {
    vec![
        Way::Link {
            name: name("related"),
            means: Propagation::Informs,
        },
        Way::Replace {
            name: name("replaces"),
        },
    ]
}

/// A `check` of a project whose `[check]` writes `unmet` at this strength (or none),
/// with these entries.
fn check_of(unmet: Option<(FaultSeverity, Vec<UnmetEntry>)>) -> BooksCheck {
    let mut problems = Vec::new();
    let rules = CheckRules::read(
        &CheckDecl {
            unmet: unmet.as_ref().map(|(strength, _)| UnmetDecl {
                candidates: 5,
                field: "unrelated".to_owned(),
                strength: Some(strength.word().to_owned()),
            }),
            ..CheckDecl::default()
        },
        &mut problems,
    );
    assert!(problems.is_empty(), "{problems:?}");
    BooksCheck {
        commits: Vec::new(),
        declaration: DeclarationCheck::Checked {
            books: Vec::new(),
            health: Health::default(),
            notice: whyshelf_core::domain::shelf::store::StoreNotice::Quiet,
            unresolved: Vec::new(),
            uncovered: Vec::new(),
            absent: Vec::new(),
            rules,
            unmet: unmet.map(|(strength, entries)| UnmetCheck { strength, entries }),
            unknown: Vec::new(),
            moved: Vec::new(),
            awaiting: Vec::new(),
            same_meaning_short: Vec::new(),
            reinterpretable: whyshelf_core::domain::shelf::ledger::Candidates {
                same: 0,
                to_check: 0,
            },
            reinterpretation_warnings: Vec::new(),
            collisions: Vec::new(),
            cover: Default::default(),
            artifacts: Default::default(),
            names: Names::default(),
            sharing: SharingCheck::Asked(Vec::new()),
        },
    }
}

#[test]
fn the_ways_to_meet_a_document_are_the_links_then_editing_naming_and_deprecating() {
    let ways = vec![
        Way::Link {
            name: name("related"),
            means: Propagation::Informs,
        },
        Way::Link {
            name: name("base"),
            means: Propagation::Depends,
        },
        Way::Replace {
            name: name("replaces"),
        },
    ];
    assert_eq!(
        unmet_detail("DEC-173", "DEC-87", &UnmetOf { ways }, "unrelated"),
        "DEC-173 has not met DEC-87: link to it from DEC-173 under `related` (informs), or under `base` (depends), or under `replaces` and then deprecate DEC-87 with DEC-173 as its successor; or edit DEC-87, approve it again and then link to it from DEC-173 or name it under `unrelated` in DEC-173; or name it under `unrelated` in DEC-173; or deprecate DEC-87"
    );
}

#[test]
fn a_pending_document_with_no_link_to_write_is_told_no_link() {
    assert_eq!(
        unmet_detail(
            "DEC-173",
            "DEC-87",
            &UnmetOf { ways: Vec::new() },
            "unrelated"
        ),
        "DEC-173 has not met DEC-87: edit DEC-87, approve it again and then name it under `unrelated` in DEC-173; or name it under `unrelated` in DEC-173; or deprecate DEC-87"
    );
}

#[test]
fn a_document_not_met_is_listed_as_a_candidate_of_related_with_its_sentence_and_command() {
    let check = check_of(Some((FaultSeverity::Warn, vec![entry(link_ways(), &[])])));
    let out = serde_json::to_value(books_check(&check, NextRoot::Current)).unwrap();
    let unmet = &out["unmet"];
    assert_eq!(unmet.as_array().unwrap().len(), 1);
    let first = &unmet[0];
    assert_eq!(first["doc"]["id"], docid(1).to_string());
    assert_eq!(
        first["command"],
        format!("whyshelf related {} --all", docid(1))
    );
    assert_eq!(first["names_nothing"], serde_json::json!([]));
    let candidate = &first["unmet"][0];
    // The candidate is the one of `related`, with the sentence beside it.
    assert_eq!(candidate["doc"]["id"], docid(2).to_string());
    assert_eq!(candidate["standing"], "fresh");
    assert_eq!(
        candidate["words"]["shared"],
        serde_json::json!(["alpha", "beta", "gamma"])
    );
    assert_eq!(candidate["words"]["count"], 3);
    assert!(candidate["tags"].as_array().unwrap().is_empty());
    assert!(candidate["artifacts"].as_array().unwrap().is_empty());
    let detail = candidate["detail"].as_str().unwrap();
    assert!(
        detail.starts_with(&format!(
            "{} has not met {}: link to it from {} under `related` (informs), or under `replaces`",
            docid(1),
            docid(2),
            docid(1)
        )),
        "{detail}"
    );
    assert!(detail.contains("under `unrelated` in"), "{detail}");
    // At `warn` it fails nothing.
    assert_eq!(out["clean"], true);
    assert_eq!(out["faults"], serde_json::json!([]));
}

#[test]
fn the_command_is_none_when_the_root_is_no_text() {
    let check = check_of(Some((FaultSeverity::Warn, vec![entry(Vec::new(), &[])])));
    let out = serde_json::to_value(books_check(&check, NextRoot::NotText)).unwrap();
    assert!(out["unmet"][0]["command"].is_null());
}

#[test]
fn no_key_unmet_is_there_where_check_writes_none() {
    let check = check_of(None);
    let out = serde_json::to_value(books_check(&check, NextRoot::Current)).unwrap();
    assert!(out.get("unmet").is_none(), "{out}");
    assert!(
        check_warnings(&check).is_empty(),
        "{:?}",
        check_warnings(&check)
    );
}

#[test]
fn a_document_not_met_at_warn_is_one_line_on_stderr_and_no_fault() {
    let check = check_of(Some((FaultSeverity::Warn, vec![entry(link_ways(), &[])])));
    assert!(check.is_clean());
    assert_eq!(
        check_warnings(&check),
        [format!(
            "warning: {} has not met 1 related approved document: {} (see `unmet` in the answer)",
            docid(1),
            docid(2)
        )]
    );
}

#[test]
fn a_document_not_met_at_error_is_a_fault_with_the_sentence_and_no_line() {
    let check = check_of(Some((FaultSeverity::Error, vec![entry(link_ways(), &[])])));
    assert!(!check.is_clean());
    assert!(matches!(check.faults()[..], [CheckFault::Unmet(_)]));
    assert_eq!(check_warnings(&check), Vec::<String>::new());
    let out = serde_json::to_value(books_check(&check, NextRoot::Current)).unwrap();
    assert_eq!(out["clean"], false);
    assert_eq!(
        out["faults"],
        serde_json::json!([{
            "kind": "unmet",
            "doc": { "id": docid(1).to_string(), "key": null },
            "detail": format!(
                "{} has not met 1 related approved document: {} (see `unmet` in the answer)",
                docid(1),
                docid(2)
            ),
        }])
    );
    // The entry of `unmet` is as it is where it counts at `warn`.
    assert_eq!(out["unmet"][0]["unmet"].as_array().unwrap().len(), 1);
}

#[test]
fn a_name_that_names_no_document_is_a_line_whatever_the_strength_and_never_a_fault() {
    for strength in [FaultSeverity::Warn, FaultSeverity::Error] {
        let mut entry = entry(Vec::new(), &["DEC-999"]);
        entry.unmet.clear();
        let check = check_of(Some((strength, vec![entry])));
        assert!(check.is_clean(), "{strength:?}");
        assert_eq!(
            check_warnings(&check),
            [format!(
                "warning: {} names `DEC-999` under `unrelated`, which names no document: no document has it",
                docid(1)
            )],
            "{strength:?}"
        );
        let out = serde_json::to_value(books_check(&check, NextRoot::Current)).unwrap();
        let miss = &out["unmet"][0]["names_nothing"][0];
        assert_eq!(miss["written"], "DEC-999");
        assert_eq!(miss["why"], "no_document");
        assert!(miss["detail"].as_str().unwrap().contains("DEC-999"));
    }
}

#[test]
fn an_entry_with_a_document_not_met_and_a_name_that_names_nothing_tells_both() {
    let check = check_of(Some((
        FaultSeverity::Error,
        vec![entry(Vec::new(), &["DEC-999"])],
    )));
    // The document not met is the fault and has no line; the name has its line.
    assert!(!check.is_clean());
    let lines = check_warnings(&check);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("names `DEC-999`"), "{lines:?}");
}
