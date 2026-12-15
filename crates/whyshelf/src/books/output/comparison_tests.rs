//! Tests of the JSON of a change of comparison, and of the diff of a file whose
//! `lines` hash is the same, from a shelf built by the domain.

use std::collections::{BTreeMap, BTreeSet};

use whyshelf_core::app::shelf::{DiffItem, Names};
use whyshelf_core::domain::actor::{Actor, Attribution};
use whyshelf_core::domain::id::{DocId, EntityId};
use whyshelf_core::domain::location::RelPath;
use whyshelf_core::domain::shelf::artifact::{
    ArtifactAsks, ArtifactReading, ArtifactReadings, KnownSpaces, Listings, Space,
};
use whyshelf_core::domain::shelf::build::{DocReading, RangeReading, RawValue, Shelf};
use whyshelf_core::domain::shelf::freshness::assess;
use whyshelf_core::domain::shelf::ledger::{
    Admit, Decision, JudgedAt, JudgementId, Ledger, ReadPin, frame_approve,
};
use whyshelf_core::domain::shelf::schema::{
    BookSchemaDecl, Cardinality, CompareDecl, FieldEntryDecl, FieldPresence, FieldTypeDecl,
    KeyPatternDecl, LinkEntryDecl, LinkTargetDecl, Propagation, Schema,
};
use whyshelf_core::domain::shelf::snapshot::{Snapshot, SnapshotItem};

use super::*;

/// Every range of `schema` as listed, the first holding all of `readings`: what the
/// tests that hold the readings of files as one list build their shelf from.
pub(super) fn listed(
    schema: &whyshelf_core::domain::shelf::schema::Schema,
    readings: Vec<DocReading>,
) -> Vec<RangeReading> {
    let mut held = Some(readings);
    schema
        .ranges()
        .into_iter()
        .map(|of| RangeReading::listed(of, held.take().unwrap_or_default()))
        .collect()
}

fn eid(n: u8) -> EntityId {
    format!("01900000-0000-7000-8000-0000000000{n:02x}")
        .parse()
        .unwrap()
}

fn rel(text: &str) -> RelPath {
    text.parse().unwrap()
}

/// One book of specs (`SP`), whose `tests` link to artifacts compares as `compare`.
fn schema(compare: Option<CompareDecl>) -> Schema {
    Schema::validate(
        vec![BookSchemaDecl {
            name: "spec".to_owned(),
            dir: "specs".to_owned(),
            scope: Default::default(),
            key: KeyPatternDecl::Prefixed {
                prefix: "SP".to_owned(),
            },
            description: None,
            fields: vec![FieldEntryDecl {
                name: "title".to_owned(),
                ty: FieldTypeDecl::Word("text".to_owned()),
                presence: FieldPresence::Required,
            }],
            links: vec![LinkEntryDecl {
                name: "tests".to_owned(),
                target: LinkTargetDecl::Artifact,
                cardinality: Cardinality::Many,
                propagation: Propagation::Depends,
                space: Some("file".to_owned()),
                compare,
                cover: None,
            }],
        }],
        &KnownSpaces::from(BTreeSet::from([Space::new("file").unwrap()])),
    )
    .unwrap()
}

fn lines_without_slashes() -> Option<CompareDecl> {
    Some(CompareDecl {
        kind: "lines".to_owned(),
        ignore: vec!["//".to_owned()],
    })
}

/// SP-1, tested by `tests/a.rs` holding `bytes`, under `schema`.
fn shelf(schema: &Schema, bytes: &[u8]) -> Shelf {
    let readings = vec![DocReading::Parsed {
        origin: rel("specs/sp-1.md"),
        entries: BTreeMap::from([
            (
                "id".to_owned(),
                RawValue::Text(DocId::new(eid(1)).to_string()),
            ),
            ("key".to_owned(), RawValue::Text("SP-1".to_owned())),
            ("title".to_owned(), RawValue::Text("spec".to_owned())),
            (
                "tests".to_owned(),
                RawValue::List(vec!["tests/a.rs".to_owned()]),
            ),
        ]),
        body: "body\n".to_owned(),
    }];
    let readings = listed(schema, readings);
    let asks: ArtifactAsks = Shelf::artifact_asks(schema, &readings);
    let found: ArtifactReadings = asks
        .iter()
        .map(|(s, n, c)| {
            (
                s.clone(),
                n.clone(),
                ArtifactReading::of_bytes(bytes, c, None),
            )
        })
        .collect();
    Shelf::build(schema, readings, &found)
}

/// The ledger that approves SP-1 on `shelf`.
fn approved(shelf: &Shelf) -> Ledger {
    let id = DocId::new(eid(1));
    let frame = frame_approve(shelf, &Ledger::build(Vec::new(), &Admit::unruled()), id).unwrap();
    Ledger::build(
        vec![Record::Decision(
            Decision::approve(
                JudgementId::new(eid(10)),
                frame,
                None,
                None,
                Attribution::one(Actor::new("tester").unwrap()),
                JudgedAt::new(10),
                None,
            )
            .unwrap(),
        )],
        &Admit::unruled(),
    )
}

const THEN: &[u8] = b"assert!(fast);\n";

#[test]
fn a_change_of_comparison_is_written_with_the_file_the_link_and_both_comparisons() {
    let ledger = approved(&shelf(&schema(None), THEN));
    let now = shelf(&schema(lines_without_slashes()), THEN);
    let assessment = assess(&now, &ledger, JudgedAt::new(100), &Listings::NotAsked);
    let Standing::Approved {
        freshness: Freshness::Degraded(d),
        ..
    } = assessment.standing_of(DocId::new(eid(1)))
    else {
        panic!("the comparison changed");
    };
    let names = Names::default();
    let out = Namer(&names).cause(d.causes().first());
    assert_eq!(out.kind, "artifact_comparison_changed");
    assert_eq!(out.severity, "stale");
    assert_eq!(out.artifact.as_deref(), Some("tests/a.rs"));
    assert_eq!(out.link.as_deref(), Some("tests"));
    assert!(out.detail.contains("lines (ignoring //)"), "{}", out.detail);
    assert!(out.detail.contains("bytes"), "{}", out.detail);
    let json = serde_json::to_value(&out).unwrap();
    assert_eq!(json["kind"], "artifact_comparison_changed");
    assert_eq!(json["artifact"], "tests/a.rs");
    assert_eq!(json["space"], "file");
}

/// The item of the artifact of `snapshot`, with the pin it is.
fn artifact_of(snapshot: &Snapshot) -> (&SnapshotItem, &ReadPin) {
    snapshot
        .items()
        .iter()
        .find_map(|item| match item.kind() {
            ItemKind::Artifact(read) => Some((item, read)),
            ItemKind::Doc(_) => None,
        })
        .unwrap()
}

/// The diff item of `tests/a.rs` for an approval of `then` and the file `now`, both
/// compared by the lines without `//`.
fn diff_of(then: &[u8], now: &[u8]) -> DiffItemOut {
    let lines = schema(lines_without_slashes());
    let shelf = shelf(&lines, then);
    let ledger = approved(&shelf);
    let snapshot = Snapshot::of(&ledger, DocId::new(eid(1))).unwrap();
    let (item, read) = artifact_of(&snapshot);
    let mut readings = ArtifactReadings::new();
    readings.insert(
        read.read_as().space().clone(),
        read.read_as().name().clone(),
        ArtifactReading::of_bytes(
            now,
            &BTreeSet::from([read.pin().comparison().clone()]),
            None,
        ),
    );
    let diff = DiffItem {
        compared: item.compared(&shelf, &readings),
        approved: Retrieval::Read(then.to_vec()),
        current: Some(now.to_vec()),
    };
    let names = Names::default();
    diff_item(&Namer(&names), &diff)
}

#[test]
fn the_diff_of_a_file_whose_lines_are_the_same_is_empty() {
    let same = diff_of(THEN, b"// why\n    assert!(fast);   \n\n");
    assert!(!same.changed);
    assert_eq!(same.diff.as_deref(), Some(""));

    let other = diff_of(THEN, b"assert!(slow);\n");
    assert!(other.changed);
    assert_eq!(other.now, Some("present"));
    assert_eq!(other.file.as_deref(), Some("tests/a.rs"));
    let text = other.diff.unwrap();
    assert!(text.contains("-assert!(fast);"), "{text}");
    assert!(text.contains("+assert!(slow);"), "{text}");
}

#[test]
fn an_artifact_that_cannot_be_told_is_unknown_and_not_absent_in_diff_and_trace() {
    let shelf = shelf(&schema(None), THEN);
    let ledger = approved(&shelf);
    let snapshot = Snapshot::of(&ledger, DocId::new(eid(1))).unwrap();
    let (item, _) = artifact_of(&snapshot);
    // No answer for the name: it cannot be told, which is not read as absent.
    let diff = DiffItem {
        compared: item.compared(&shelf, &ArtifactReadings::new()),
        approved: Retrieval::Read(THEN.to_vec()),
        current: None,
    };
    let names = Names::default();
    let out = diff_item(&Namer(&names), &diff);
    assert!(out.changed);
    assert_eq!(out.now, Some("unknown"));
    assert_eq!(out.current_hash, None);
    assert_eq!(out.file, None);
    let json = serde_json::to_value(&out).unwrap();
    assert_eq!(json["now"], "unknown");
    assert_eq!(json["item"]["name"], "tests/a.rs");
    assert_eq!(json["item"]["path"], "tests/a.rs");

    // The target of a trace says the same.
    let s = Shelf::build(
        &schema(None),
        listed(
            &schema(None),
            vec![DocReading::Parsed {
                origin: rel("specs/sp-1.md"),
                entries: BTreeMap::from([
                    (
                        "id".to_owned(),
                        RawValue::Text(DocId::new(eid(1)).to_string()),
                    ),
                    ("key".to_owned(), RawValue::Text("SP-1".to_owned())),
                    ("title".to_owned(), RawValue::Text("spec".to_owned())),
                    (
                        "tests".to_owned(),
                        RawValue::List(vec!["tests/a.rs".to_owned()]),
                    ),
                ]),
                body: "body\n".to_owned(),
            }],
        ),
        &ArtifactReadings::new(),
    );
    let artifact = &s.doc(DocId::new(eid(1))).unwrap().artifact_links()["tests"].artifacts()[0];
    let target = serde_json::to_value(artifact_target(artifact)).unwrap();
    assert_eq!(target["now"], "unknown");
    assert_eq!(target["hash"], Value::Null);
    assert_eq!(target["name"], "tests/a.rs");
}

#[test]
fn a_change_of_the_links_to_artifacts_gives_the_space_only_when_every_name_agrees() {
    use whyshelf_core::domain::shelf::artifact::{ArtifactKey, ArtifactName};
    use whyshelf_core::domain::shelf::schema::EntryName;
    let key = |space: &str, name: &str| {
        ArtifactKey::new(Space::new(space).unwrap(), ArtifactName::new(name).unwrap())
    };
    let names = Names::default();
    let namer = Namer(&names);
    let cause = |added: Vec<ArtifactKey>, removed: Vec<ArtifactKey>| {
        namer.cause(&Cause::ArtifactLinksChanged {
            link: EntryName::new("tests").unwrap(),
            added,
            removed,
        })
    };

    let same = cause(vec![key("file", "b.rs")], vec![key("file", "a.rs")]);
    assert_eq!(same.space.as_deref(), Some("file"));

    // The link moved from `file` to `other`: each name in its own space, no one space.
    let moved = cause(vec![key("other", "a.rs")], vec![key("file", "a.rs")]);
    assert_eq!(moved.kind, "links_changed");
    assert_eq!(moved.space, None);
    assert!(
        moved.detail.contains("`a.rs` in `other`") && moved.detail.contains("`a.rs` in `file`"),
        "{}",
        moved.detail
    );
}
