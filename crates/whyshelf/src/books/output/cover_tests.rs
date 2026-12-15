//! Tests of the JSON of coverage: the `uncovered` list of `check`, and the
//! `not_covered` notice, each with the strength of the link.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use serde_json::{Value, json};
use whyshelf_core::app::shelf::{
    ArtifactCoverLists, BooksCheck, CoverReport, DeclarationCheck, Health, Names, Uncovered,
    UncoveredArtifact, UncoveredOf,
};
use whyshelf_core::domain::id::{DocId, EntityId};
use whyshelf_core::domain::nonempty::{NonBlank, NonEmptySet, NonEmptyVec};
use whyshelf_core::domain::shelf::artifact::{
    ArtifactKey, ArtifactName, ArtifactReadings, KnownSpaces, ListingPart, Listings, NameListing,
    PartRead, Selection, SelectionCheck, SelectionChecks, Space, Unseen,
};
use whyshelf_core::domain::shelf::build::{DirFound, DocReading, RangeReading, RawValue, Shelf};
use whyshelf_core::domain::shelf::coverage::{CoverAssessment, assess as assess_cover};
use whyshelf_core::domain::shelf::freshness::{
    DirFaultTold, LinkFault, LinkFaultCount, Notice, RowTeller, ToldFault,
};
use whyshelf_core::domain::shelf::ledger::{Admit, JudgementId, Ledger, LedgerProblem};
use whyshelf_core::domain::shelf::schema::{
    BookName, BookSchemaDecl, Cardinality, CoverDecl, CoverSeverity, EntryName, FaultSeverity,
    KeyPatternDecl, LinkEntryDecl, LinkTargetDecl, PartSeverity, PartsDecl, Propagation, Schema,
    ShelfDecl,
};
use whyshelf_core::domain::shelf::sharing::{
    Asked, IgnoreRule, LeftOut, PathFound, PathReading, Reached, SharingCheck, SharingReading,
};

use super::*;

fn docid(n: u8) -> DocId {
    DocId::new(
        format!("01900000-0000-7000-8000-0000000000{n:02x}")
            .parse::<EntityId>()
            .unwrap(),
    )
}

fn book(text: &str) -> BookName {
    BookName::new(text).unwrap()
}

fn link(text: &str) -> EntryName {
    EntryName::new(text).unwrap()
}

#[test]
fn the_check_schema_has_the_uncovered_documents() {
    let check = serde_json::to_string(&schemas().unwrap().outputs["check"]).unwrap();
    for field in ["uncovered", "doc", "book", "link", "severity"] {
        assert!(check.contains(&format!("\"{field}\"")), "{field}");
    }
}

#[test]
fn a_not_covered_notice_serializes_with_its_kind_link_and_severity() {
    let names = Names::default();
    for (severity, word) in [
        (CoverSeverity::Warn, "warn"),
        (CoverSeverity::Error, "error"),
    ] {
        let notice = Notice::NotCovered {
            book: book("spec"),
            link: link("grounds"),
            severity,
        };
        let out = serde_json::to_value(Namer(&names).notice(&notice)).unwrap();
        assert_eq!(out["kind"], "not_covered");
        assert_eq!(out["severity"], word);
        assert_eq!(out["link"], "grounds");
        assert_eq!(out["target"], Value::Null);
        assert_eq!(out["artifact"], Value::Null);
        assert_eq!(out["declared"], json!([]));
        let detail = out["detail"].as_str().unwrap();
        assert!(
            detail.contains("spec") && detail.contains("grounds"),
            "{detail}"
        );
    }
}

#[test]
fn a_notice_of_another_kind_has_no_severity() {
    let names = Names::default();
    let notice = Notice::ArtifactAbsent {
        link: link("tests"),
        artifact: ArtifactKey::new(
            Space::new("file").unwrap(),
            ArtifactName::new("later.rs").unwrap(),
        ),
    };
    let out = serde_json::to_value(Namer(&names).notice(&notice)).unwrap();
    assert_eq!(out["kind"], "artifact_absent");
    assert_eq!(out["severity"], Value::Null);
}

#[test]
fn only_a_warn_gap_is_a_warning_line() {
    assert_eq!(
        check_warnings(&check_with(CoverSeverity::Warn)),
        [format!(
            "warning: {} is reached by no spec.grounds (cover = \"warn\")",
            docid(2)
        )]
    );
    assert!(check_warnings(&check_with(CoverSeverity::Error)).is_empty());
}

/// The assessment of coverage of a shelf of one spec, SP-2, which `spec.grounds` (a
/// link into its own book, of this strength) expects to be reached and no document
/// reaches: the gap `check_with` lists.
fn assessed(severity: CoverSeverity) -> CoverAssessment {
    let schema = Schema::validate(
        vec![BookSchemaDecl {
            name: "spec".to_owned(),
            dir: "specs".to_owned(),
            scope: Default::default(),
            key: KeyPatternDecl::Prefixed {
                prefix: "SP".to_owned(),
            },
            description: None,
            fields: Vec::new(),
            links: vec![LinkEntryDecl {
                name: "grounds".to_owned(),
                target: LinkTargetDecl::Book("spec".to_owned()),
                cardinality: Cardinality::Many,
                propagation: Propagation::Depends,
                space: None,
                compare: None,
                cover: Some(CoverDecl::Word(severity.word().to_owned())),
            }],
        }],
        &KnownSpaces::default(),
    )
    .unwrap();
    let readings = vec![DocReading::Parsed {
        origin: "specs/sp-2.md".parse().unwrap(),
        entries: BTreeMap::from([
            ("id".to_owned(), RawValue::Text(docid(2).to_string())),
            ("key".to_owned(), RawValue::Text("SP-2".to_owned())),
        ]),
        body: "body\n".to_owned(),
    }];
    let shelf = Shelf::build(
        &schema,
        super::comparison_tests::listed(&schema, readings),
        &ArtifactReadings::new(),
    );
    let cover = assess_cover(
        &shelf,
        &Ledger::build(Vec::new(), &Admit::unruled()),
        &Listings::NotAsked,
    );
    assert_eq!(cover.gaps().count(), 1, "the shelf has the gap it tells");
    cover
}

fn check_with(severity: CoverSeverity) -> BooksCheck {
    BooksCheck {
        commits: Vec::new(),
        declaration: DeclarationCheck::Checked {
            books: Vec::new(),
            health: Health::default(),
            notice: whyshelf_core::domain::shelf::store::StoreNotice::Quiet,
            unresolved: Vec::new(),
            uncovered: vec![Uncovered {
                doc: docid(2),
                key: None,
                book: book("spec"),
                link: link("grounds"),
                severity,
            }],
            absent: Vec::new(),
            rules: Default::default(),
            unmet: None,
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
            cover: assessed(severity),
            artifacts: Default::default(),
            names: Default::default(),
            sharing: SharingCheck::Asked(Vec::new()),
        },
    }
}

fn listed(severity: &str) -> Value {
    json!([{
        "doc": { "id": docid(2).to_string(), "key": null },
        "book": "spec",
        "link": "grounds",
        "severity": severity,
        "detail": format!(
            "no document of `spec` that counts reaches {} through `grounds`: link it from one, or deprecate or retire it if it is no longer wanted",
            docid(2)
        ),
    }])
}

#[test]
fn an_uncovered_document_is_listed_and_the_check_is_not_clean() {
    let out = serde_json::to_value(books_check(
        &check_with(CoverSeverity::Error),
        NextRoot::Current,
    ))
    .unwrap();
    assert_eq!(out["clean"], false);
    assert_eq!(out["uncovered"], listed("error"));
}

#[test]
fn a_warn_gap_is_listed_and_the_check_is_clean() {
    let out = serde_json::to_value(books_check(
        &check_with(CoverSeverity::Warn),
        NextRoot::Current,
    ))
    .unwrap();
    assert_eq!(out["clean"], true);
    assert_eq!(out["uncovered"], listed("warn"));
}

#[test]
fn an_error_gap_is_a_fault_with_its_sentence_and_a_warn_gap_none() {
    let out = serde_json::to_value(books_check(
        &check_with(CoverSeverity::Error),
        NextRoot::Current,
    ))
    .unwrap();
    assert_eq!(
        out["faults"],
        json!([{
            "kind": "uncovered",
            "doc": { "id": docid(2).to_string(), "key": null },
            "link": "spec.grounds",
            "detail": format!("{} is reached by no spec.grounds (cover = \"error\")", docid(2)),
        }])
    );
    // The sentence is the warning line of a `warn` gap, of the other strength.
    let warned = check_warnings(&check_with(CoverSeverity::Warn));
    assert_eq!(
        warned,
        [format!(
            "warning: {}",
            out["faults"][0]["detail"]
                .as_str()
                .unwrap()
                .replace("\"error\"", "\"warn\"")
        )]
    );
    let out = serde_json::to_value(books_check(
        &check_with(CoverSeverity::Warn),
        NextRoot::Current,
    ))
    .unwrap();
    assert_eq!(out["faults"], json!([]));
}

#[test]
fn a_declaration_that_cannot_be_used_is_a_fault_of_kind_schema() {
    use whyshelf_core::domain::nonempty::NonEmptyVec;
    use whyshelf_core::domain::shelf::schema::SchemaProblem;
    let problems = NonEmptyVec::from_vec(vec![SchemaProblem::ReservedBookName]).unwrap();
    let out = serde_json::to_value(books_check(
        &BooksCheck {
            commits: Vec::new(),
            declaration: DeclarationCheck::SchemaInvalid(problems),
        },
        NextRoot::Current,
    ))
    .unwrap();
    let faults = out["faults"].as_array().unwrap();
    assert_eq!(faults.len(), 1, "{out}");
    assert_eq!(faults[0]["kind"], "schema");
    let detail = faults[0]["detail"].as_str().unwrap();
    assert!(
        detail.starts_with("the declaration of the books: ")
            && detail.ends_with(out["schema_problems"][0].as_str().unwrap()),
        "{detail}"
    );
}

#[test]
fn a_file_of_the_ledger_that_is_no_record_is_a_fault_with_its_file() {
    use whyshelf_core::app::shelf::ports::{UnreadableRecord, UnreadableWhy};
    use whyshelf_core::domain::shelf::stored::StoredAt;
    let DeclarationCheck::Checked {
        books,
        notice,
        unresolved,
        uncovered,
        absent,
        unknown,
        moved,
        awaiting,
        same_meaning_short,
        reinterpretable,
        reinterpretation_warnings,
        collisions,
        cover,
        artifacts,
        names,
        sharing,
        ..
    } = check_with(CoverSeverity::Warn).declaration
    else {
        unreachable!("a checked shelf")
    };
    let check = BooksCheck {
        commits: Vec::new(),
        declaration: DeclarationCheck::Checked {
            books,
            health: Health {
                unreadable_records: vec![UnreadableRecord {
                    file: ".whyshelf/ledger/x.json".parse().unwrap(),
                    why: UnreadableWhy::NotText,
                    stored: StoredAt::ThroughLink,
                }],
                ..Health::default()
            },
            notice,
            unresolved,
            uncovered,
            absent,
            rules: Default::default(),
            unmet: None,
            unknown,
            moved,
            awaiting,
            same_meaning_short,
            reinterpretable,
            reinterpretation_warnings,
            collisions,
            cover,
            artifacts,
            names,
            sharing,
        },
    };
    let out = serde_json::to_value(books_check(&check, NextRoot::Current)).unwrap();
    assert_eq!(out["clean"], false);
    assert_eq!(
        out["faults"],
        json!([{
            "kind": "unreadable_record",
            "file": ".whyshelf/ledger/x.json",
            "detail": ".whyshelf/ledger/x.json of the ledger is no record: the file is not UTF-8 text",
        }])
    );
}

/// A checked shelf with these faults and nothing else wrong: no book, no gap listed
/// beside the cover, no name that cannot be told.
fn checked(
    health: Health,
    unresolved: Vec<ToldFault>,
    sharing: SharingCheck,
    cover: CoverAssessment,
) -> BooksCheck {
    BooksCheck {
        commits: Vec::new(),
        declaration: DeclarationCheck::Checked {
            books: Vec::new(),
            health,
            notice: whyshelf_core::domain::shelf::store::StoreNotice::Quiet,
            unresolved,
            uncovered: Vec::new(),
            absent: Vec::new(),
            rules: Default::default(),
            unmet: None,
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
            cover,
            artifacts: Default::default(),
            names: Default::default(),
            sharing,
        },
    }
}

/// A check whose only fault is in `health`.
fn unhealthy(health: Health) -> BooksCheck {
    checked(
        health,
        Vec::new(),
        SharingCheck::Asked(Vec::new()),
        CoverAssessment::default(),
    )
}

/// The answer of `check` for `check`, as JSON.
fn answered(check: &BooksCheck) -> Value {
    serde_json::to_value(books_check(check, NextRoot::Current)).unwrap()
}

/// The books `spec` (SP, in `specs`), whose `grounds` links to specs, and `note` (NT,
/// in `notes`).
fn two_books() -> Schema {
    let book = |name: &str, dir: &str, prefix: &str, links: Vec<LinkEntryDecl>| BookSchemaDecl {
        name: name.to_owned(),
        dir: dir.to_owned(),
        scope: Default::default(),
        key: KeyPatternDecl::Prefixed {
            prefix: prefix.to_owned(),
        },
        description: None,
        fields: Vec::new(),
        links,
    };
    let grounds = LinkEntryDecl {
        name: "grounds".to_owned(),
        target: LinkTargetDecl::Book("spec".to_owned()),
        cardinality: Cardinality::Many,
        propagation: Propagation::Depends,
        space: None,
        compare: None,
        cover: None,
    };
    Schema::validate(
        vec![
            book("spec", "specs", "SP", vec![grounds]),
            book("note", "notes", "NT", Vec::new()),
        ],
        &KnownSpaces::default(),
    )
    .unwrap()
}

/// The spec SP-`n`, grounded on the specs `grounds` name.
fn spec(n: u8, grounds: &[&str]) -> DocReading {
    let mut entries = BTreeMap::from([
        ("id".to_owned(), RawValue::Text(docid(n).to_string())),
        ("key".to_owned(), RawValue::Text(format!("SP-{n}"))),
    ]);
    if !grounds.is_empty() {
        entries.insert(
            "grounds".to_owned(),
            RawValue::List(grounds.iter().map(|g| (*g).to_owned()).collect()),
        );
    }
    DocReading::Parsed {
        origin: format!("specs/sp-{n}.md").parse().unwrap(),
        entries,
        body: "body\n".to_owned(),
    }
}

/// The shelf of [`two_books`] whose `specs` hold `readings` and whose `notes` directory
/// was found as `notes`.
fn built(readings: Vec<DocReading>, notes: DirFound) -> Shelf {
    let schema = two_books();
    let mut held = Some(readings);
    let ranges: Vec<RangeReading> = schema
        .ranges()
        .into_iter()
        .map(|of| {
            if of.book() == &book("note") {
                RangeReading {
                    of,
                    found: notes.clone(),
                }
            } else {
                RangeReading::listed(of, held.take().unwrap_or_default())
            }
        })
        .collect();
    Shelf::build(&schema, ranges, &ArtifactReadings::new())
}

#[test]
fn a_part_the_version_control_leaves_out_is_a_fault_of_kind_left_out() {
    let rule = IgnoreRule::new(
        NonBlank::new(".gitignore").unwrap(),
        NonZeroU32::new(1).unwrap(),
        NonBlank::new(".whyshelf/").unwrap(),
    );
    let sharing = SharingCheck::of(SharingReading::Read(vec![PathReading {
        asked: Asked::Declaration(".whyshelf/books.toml".parse().unwrap()),
        found: PathFound::LeftOut(LeftOut::Ignored {
            rule,
            reached: Reached::Itself,
        }),
    }]));
    let SharingCheck::Asked(left_out) = &sharing else {
        panic!("a part is left out: {sharing:?}")
    };
    let sentence = left_out[0].to_string();
    let check = checked(
        Health::default(),
        Vec::new(),
        sharing.clone(),
        CoverAssessment::default(),
    );
    let out = answered(&check);
    assert_eq!(
        out["faults"],
        json!([{
            "kind": "left_out",
            "why": "ignored",
            "part": "declaration",
            "asked": [{ "kind": "declaration", "path": ".whyshelf/books.toml" }],
            "rule": { "file": ".gitignore", "line": 1, "pattern": ".whyshelf/" },
            "detail": sentence
        }])
    );
    // The fault is the same entry of `ignored.faults`, with its kind.
    let mut entry = out["ignored"]["faults"][0].clone();
    entry["kind"] = json!("left_out");
    assert_eq!(out["faults"][0], entry);
}

#[test]
fn a_book_whose_directory_is_not_there_is_a_fault_with_its_book_and_directory() {
    let shelf = built(Vec::new(), DirFound::Missing);
    let told = DirFaultTold {
        fault: shelf.dir_faults()[0].clone(),
        unfollowed: BTreeSet::new(),
        gaps: Vec::new(),
        gone: BTreeSet::new(),
    };
    let sentence = told.fault.to_string();
    assert!(
        sentence.starts_with("the directory notes of the book note is not there"),
        "{sentence}"
    );
    let out = answered(&unhealthy(Health {
        dirs: vec![told],
        ..Health::default()
    }));
    assert_eq!(
        out["faults"],
        json!([{ "kind": "book_dir", "book": "note", "dir": "notes", "detail": sentence }])
    );
    // The directory is the one of the same entry of `health.book_dirs`.
    assert_eq!(
        out["faults"][0]["dir"],
        out["health"]["book_dirs"][0]["dir"]
    );
}

#[test]
fn a_file_that_is_no_valid_document_is_a_fault_with_its_file_and_each_problem() {
    // No `id:` entry: the file is no document.
    let anonymous = DocReading::Parsed {
        origin: "specs/sp-7.md".parse().unwrap(),
        entries: BTreeMap::from([("key".to_owned(), RawValue::Text("SP-7".to_owned()))]),
        body: "body\n".to_owned(),
    };
    let shelf = built(vec![anonymous], DirFound::Listed(Vec::new()));
    let invalid = shelf.invalid_files();
    assert_eq!(invalid.len(), 1, "{invalid:?}");
    let problems: Vec<String> = invalid[0]
        .problems()
        .iter()
        .map(ToString::to_string)
        .collect();
    let out = answered(&unhealthy(Health {
        invalid,
        ..Health::default()
    }));
    let faults = out["faults"].as_array().unwrap();
    assert_eq!(faults.len(), 1, "{out}");
    assert_eq!(faults[0]["kind"], "invalid");
    assert_eq!(faults[0]["file"], "specs/sp-7.md");
    // Each problem is a field, as in the entry of `health.invalid`; none names a key.
    assert_eq!(faults[0]["problems"], json!(problems));
    assert_eq!(
        faults[0]["problems"],
        out["health"]["invalid"][0]["problems"]
    );
    assert_eq!(faults[0]["keys"], json!([]));
    // The problems follow the file, joined by `; `.
    assert_eq!(
        faults[0]["detail"],
        json!(format!(
            "specs/sp-7.md is no valid document: {}",
            problems.join("; ")
        ))
    );
}

#[test]
fn a_file_that_writes_a_key_another_file_writes_is_a_fault_with_the_key() {
    // SP-1 and another file that writes the key SP-1: both are invalid.
    let mut again = spec(2, &[]);
    if let DocReading::Parsed {
        origin, entries, ..
    } = &mut again
    {
        *origin = "specs/sp-1-again.md".parse().unwrap();
        entries.insert("key".to_owned(), RawValue::Text("SP-1".to_owned()));
    }
    let shelf = built(vec![spec(1, &[]), again], DirFound::Listed(Vec::new()));
    let invalid = shelf.invalid_files();
    assert_eq!(invalid.len(), 2, "{invalid:?}");
    let out = answered(&unhealthy(Health {
        invalid,
        ..Health::default()
    }));
    let faults = out["faults"].as_array().unwrap();
    assert_eq!(faults.len(), 2, "{out}");
    for fault in faults {
        assert_eq!(fault["kind"], "invalid");
        assert_eq!(fault["keys"], json!(["spec:SP-1"]), "{fault}");
    }
}

#[test]
fn a_cycle_is_a_fault_with_its_documents_in_the_order_of_the_cycle() {
    let shelf = built(
        vec![spec(1, &["SP-2"]), spec(2, &["SP-1"])],
        DirFound::Listed(Vec::new()),
    );
    assert_eq!(shelf.cycles().len(), 1, "{:?}", shelf.cycles());
    let out = answered(&unhealthy(Health {
        cycles: shelf.cycles().to_vec(),
        ..Health::default()
    }));
    assert_eq!(
        out["faults"],
        json!([{
            "kind": "cycle",
            "docs": [
                { "id": docid(1).to_string(), "key": null },
                { "id": docid(2).to_string(), "key": null },
            ],
            // No key is known to these names, so the sentence names each by identity.
            "detail": format!("the documents {}, {} make a cycle", docid(1), docid(2)),
        }])
    );
}

#[test]
fn records_of_the_ledger_that_contradict_are_a_fault_with_the_sentence_of_the_problem() {
    let id = |n: u8| {
        JudgementId::new(
            format!("01900000-0000-7000-8000-0000000001{n:02x}")
                .parse::<EntityId>()
                .unwrap(),
        )
    };
    let out = answered(&unhealthy(Health {
        ledger_problems: vec![LedgerProblem::RevokesUnknown {
            revocation: id(1),
            target: id(2),
        }],
        ..Health::default()
    }));
    assert_eq!(
        out["faults"],
        json!([{
            "kind": "ledger_problem",
            "detail": format!("{} revokes {}, which is not in the ledger", id(1), id(2)),
        }])
    );
}

#[test]
fn a_link_that_cannot_be_followed_is_a_fault_with_its_document_and_link() {
    let shelf = built(vec![spec(3, &["SP-99"])], DirFound::Listed(Vec::new()));
    let at = shelf
        .doc(docid(3))
        .unwrap()
        .unresolved_links()
        .into_iter()
        .next()
        .expect("SP-3 writes a key no document has");
    let told = |severity| ToldFault {
        doc: docid(3),
        fault: LinkFault {
            link: at.link.clone(),
            means: at.means,
            unresolved: at.unresolved.clone(),
            count: LinkFaultCount::Fails(severity),
        },
        row: RowTeller::Notice,
    };
    let with = |severity| {
        checked(
            Health::default(),
            vec![told(severity)],
            SharingCheck::Asked(Vec::new()),
            CoverAssessment::default(),
        )
    };
    let out = answered(&with(FaultSeverity::Error));
    assert_eq!(
        out["faults"],
        json!([{
            "kind": "unresolved_link",
            "doc": { "id": docid(3).to_string(), "key": null },
            "link": "grounds",
            "detail": format!(
                "{} holds the link `grounds`: `SP-99` cannot be followed: no document has this key",
                docid(3)
            ),
        }])
    );
    // The sentence is the warning line of the same link at strength `warn`, without its
    // `warning: `; at `error` there is no line.
    assert!(check_warnings(&with(FaultSeverity::Error)).is_empty());
    assert_eq!(
        check_warnings(&with(FaultSeverity::Warn)),
        [format!(
            "warning: {}",
            out["faults"][0]["detail"].as_str().unwrap()
        )]
    );
}

fn file_space() -> Space {
    Space::new("file").unwrap()
}

/// The selection the covering link of [`artifact_assessed`] declares.
fn tests_selection() -> Selection {
    Selection::new(vec!["tests/**".to_owned()], Vec::new()).unwrap()
}

/// The assessment of coverage of a shelf of one spec, SP-1, whose link `tests` to
/// artifacts of the space `file` covers `tests/**` at `strength`, and, with `parts`,
/// takes each part whole through its link `files` (also of `file`); the adapter
/// answered `listing`. SP-1 writes no name, so nobody reaches one.
fn artifact_assessed(strength: &str, parts: bool, listing: NameListing) -> CoverAssessment {
    let link = |name: &str, cover: Option<CoverDecl>| LinkEntryDecl {
        name: name.to_owned(),
        target: LinkTargetDecl::Artifact,
        cardinality: Cardinality::Many,
        propagation: Propagation::Depends,
        space: Some("file".to_owned()),
        compare: None,
        cover,
    };
    let mut links = vec![link(
        "tests",
        Some(CoverDecl::Table {
            strength: Some(strength.to_owned()),
            include: vec!["tests/**".to_owned()],
            exclude: Vec::new(),
            parts: parts.then(|| PartsDecl {
                whole: "files".to_owned(),
                strength: None,
            }),
            where_: Vec::new(),
        }),
    )];
    if parts {
        links.push(link("files", None));
    }
    let decl = BookSchemaDecl {
        name: "spec".to_owned(),
        dir: "specs".to_owned(),
        scope: Default::default(),
        key: KeyPatternDecl::Prefixed {
            prefix: "SP".to_owned(),
        },
        description: None,
        fields: Vec::new(),
        links,
    };
    let spaces = KnownSpaces::from(BTreeSet::from([file_space(), Space::new("other").unwrap()]));
    let checks = SelectionChecks::from([((file_space(), tests_selection()), SelectionCheck::Ok)]);
    let schema = Schema::declared(
        ShelfDecl::of_books(vec![decl]),
        &Default::default(),
        &spaces,
        &checks,
        &Default::default(),
    )
    .unwrap();
    let readings = vec![DocReading::Parsed {
        origin: "specs/sp-1.md".parse().unwrap(),
        entries: BTreeMap::from([
            ("id".to_owned(), RawValue::Text(docid(1).to_string())),
            ("key".to_owned(), RawValue::Text("SP-1".to_owned())),
        ]),
        body: "body\n".to_owned(),
    }];
    let shelf = Shelf::build(
        &schema,
        super::comparison_tests::listed(&schema, readings),
        &ArtifactReadings::new(),
    );
    let listings = Listings::Asked(BTreeMap::from([(
        (file_space(), tests_selection()),
        listing,
    )]));
    assess_cover(
        &shelf,
        &Ledger::build(Vec::new(), &Admit::unruled()),
        &listings,
    )
}

fn artifact(text: &str) -> ArtifactName {
    ArtifactName::new(text).unwrap()
}

/// A listing the adapter cut short at a bound.
fn cut_short() -> NameListing {
    NameListing::Some {
        found: BTreeSet::from([artifact("tests/a.rs")]),
        why: NonBlank::new("cut at a bound").unwrap(),
    }
}

fn covered(cover: CoverAssessment) -> BooksCheck {
    checked(
        Health::default(),
        Vec::new(),
        SharingCheck::Asked(Vec::new()),
        cover,
    )
}

#[test]
fn a_name_a_covering_link_to_artifacts_expects_and_nobody_reaches_is_a_fault() {
    let listing = NameListing::All(BTreeSet::from([artifact("tests/a.rs")]));
    let cover = artifact_assessed("error", false, listing);
    let out = answered(&covered(cover));
    assert_eq!(
        out["faults"],
        json!([{
            "kind": "artifact_uncovered",
            "name": "tests/a.rs",
            "link": "spec.tests",
            "detail": "`tests/a.rs` is reached by no spec.tests (cover = \"error\")",
        }])
    );
}

#[test]
fn a_listing_that_is_not_the_whole_is_a_fault_of_a_cover_of_strength_error_only() {
    let out = answered(&covered(artifact_assessed("error", false, cut_short())));
    assert_eq!(
        out["faults"],
        json!([{
            "kind": "cover_not_whole",
            "link": "spec.tests",
            "detail": "spec.tests cannot say which names it leaves unreached (the names listed are not all there are: cut at a bound)",
        }])
    );
    let warned = answered(&covered(artifact_assessed("warn", false, cut_short())));
    assert_eq!(warned["faults"], json!([]));
}

#[test]
fn a_cover_the_adapter_answered_against_its_declaration_is_a_fault_whatever_its_strength() {
    // The listing gives a part of another space than the link its cover takes parts
    // whole through (`files`, of `file`), which no document can reach there.
    let part = ArtifactKey::new(Space::new("other").unwrap(), artifact("tests/big.rs"));
    let listing = NameListing::Parted {
        found: BTreeSet::new(),
        parts: NonEmptyVec::new(
            ListingPart::new(part, NonBlank::new("too big").unwrap(), PartRead::Unread),
            Vec::new(),
        ),
    };
    let out = answered(&covered(artifact_assessed("warn", true, listing)));
    let faults = out["faults"].as_array().unwrap();
    assert_eq!(faults.len(), 1, "{out}");
    assert_eq!(faults[0]["kind"], "cover_unsound");
    assert_eq!(faults[0]["link"], "spec.tests");
    let detail = faults[0]["detail"].as_str().unwrap();
    assert!(
        detail.starts_with("spec.tests cannot be assessed: the part ")
            && detail.ends_with(
                "is not in `file`, the space of `files`, through which the cover takes each part whole"
            ),
        "{detail}"
    );
}

#[test]
fn a_link_that_is_not_whole_is_a_warning_line_at_strength_warn_and_none_at_error() {
    let warn = artifact_assessed("warn", false, cut_short());
    let lines = super::cover::warn_lines(&ArtifactCoverLists::default(), warn.links());
    assert_eq!(
        lines,
        [
            "warning: spec.tests cannot say which names it leaves unreached (the names listed are not all there are: cut at a bound)"
        ]
    );
    // At `error` it fails the check instead, and the answer is shown.
    let error = artifact_assessed("error", false, cut_short());
    assert!(super::cover::warn_lines(&ArtifactCoverLists::default(), error.links()).is_empty());
    // The line is the sentence of the fault, as `check` writes both.
    let out = answered(&covered(error));
    assert_eq!(
        lines[0],
        format!("warning: {}", out["faults"][0]["detail"].as_str().unwrap())
    );
}

/// A part of the space `file` at `path`, not listed whole for "a macro", of which
/// `read` was read.
fn file_part(path: &str, read: PartRead) -> ListingPart {
    ListingPart::new(
        ArtifactKey::new(file_space(), artifact(path)),
        NonBlank::new("a macro").unwrap(),
        read,
    )
}

/// A part read with no name found in it, beside the kinds `unseen`.
fn read_beside(unseen: NonEmptySet<Unseen>) -> PartRead {
    PartRead::Found {
        names: BTreeSet::new(),
        unseen,
    }
}

/// An artifact of `spec.tests` nobody reaches, as `of` says it is of the listing.
fn uncovered_of(of: UncoveredOf) -> UncoveredArtifact {
    UncoveredArtifact {
        book: book("spec"),
        link: link("tests"),
        of,
    }
}

#[test]
fn the_kinds_of_a_part_are_said_in_one_set_of_words_in_one_order_and_unread_alone() {
    let kinds = |read: &PartRead| super::cover::part_kinds(read);
    assert_eq!(
        kinds(&read_beside(NonEmptySet::new(Unseen::Names, []))),
        ["unseen_names"]
    );
    assert_eq!(
        kinds(&read_beside(NonEmptySet::new(Unseen::Docs, []))),
        ["unnamed_docs"]
    );
    // Each once, the names before the docs, in whatever order they were given.
    assert_eq!(
        kinds(&read_beside(NonEmptySet::new(
            Unseen::Docs,
            [Unseen::Names, Unseen::Docs]
        ))),
        ["unseen_names", "unnamed_docs"]
    );
    assert_eq!(kinds(&PartRead::Unread), ["unread"]);
}

#[test]
fn a_part_tells_its_kinds_in_cover_and_check_and_a_name_leaves_them_null() {
    // Every name of `tests/**` is in a part of `file`: `a.rs` read beside a macro,
    // `b.rs` beside a macro and docs the scan cannot name, `c.rs` not read at all.
    let listing = NameListing::Parted {
        found: BTreeSet::new(),
        parts: NonEmptyVec::new(
            file_part(
                "tests/a.rs",
                read_beside(NonEmptySet::new(Unseen::Names, [])),
            ),
            vec![
                file_part(
                    "tests/b.rs",
                    read_beside(NonEmptySet::new(Unseen::Docs, [Unseen::Names])),
                ),
                file_part("tests/c.rs", PartRead::Unread),
            ],
        ),
    };
    let assessed = artifact_assessed("error", true, listing);
    let links = assessed.links().to_vec();
    // A name nobody reaches, a part lowered to `warn` and a part at the cover's
    // strength.
    let lists = ArtifactCoverLists {
        uncovered: vec![
            uncovered_of(UncoveredOf::Name {
                artifact: ArtifactKey::new(file_space(), artifact("tests/z.rs")),
                severity: CoverSeverity::Error,
            }),
            uncovered_of(UncoveredOf::Part {
                part: file_part(
                    "tests/b.rs",
                    read_beside(NonEmptySet::new(Unseen::Docs, [Unseen::Names])),
                ),
                whole: link("files"),
                severity: PartSeverity::Lowered,
            }),
            uncovered_of(UncoveredOf::Part {
                part: file_part("tests/c.rs", PartRead::Unread),
                whole: link("files"),
                severity: PartSeverity::AsCover(CoverSeverity::Error),
            }),
        ],
    };
    let out = serde_json::to_value(super::cover::cover(&CoverReport::Covered {
        links,
        lists: lists.clone(),
        names: Names::default(),
        health: Health::default(),
        notice: whyshelf_core::domain::shelf::store::StoreNotice::Quiet,
    }))
    .unwrap();
    // `cover` tells the kinds of each part of the link, `unread` as `read` says it.
    let parts: Vec<Value> = out["links"][0]["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|part| json!([part["name"], part["read"], part["kinds"]]))
        .collect();
    assert_eq!(
        parts,
        [
            json!(["tests/a.rs", "found", ["unseen_names"]]),
            json!(["tests/b.rs", "found", ["unseen_names", "unnamed_docs"]]),
            json!(["tests/c.rs", "unread", ["unread"]]),
        ]
    );
    // What nobody reaches has one flat shape: a name leaves `whole` and `part_kinds`
    // null; a part has the strength its cover gives a part.
    let shape = |u: &Value| json!([u["of"], u["whole"], u["part_kinds"], u["severity"]]);
    let expected = [
        json!(["name", null, null, "error"]),
        json!(["part", "files", ["unseen_names", "unnamed_docs"], "warn"]),
        json!(["part", "files", ["unread"], "error"]),
    ];
    let told: Vec<Value> = out["uncovered"]
        .as_array()
        .unwrap()
        .iter()
        .map(shape)
        .collect();
    assert_eq!(told, expected);
    // `check` tells the same of each.
    let mut check = covered(assessed);
    if let DeclarationCheck::Checked { artifacts, .. } = &mut check.declaration {
        *artifacts = lists;
    }
    let out = answered(&check);
    let told: Vec<Value> = out["artifact_uncovered"]
        .as_array()
        .unwrap()
        .iter()
        .map(shape)
        .collect();
    assert_eq!(told, expected);
}

#[test]
fn a_gap_at_warn_says_on_stderr_what_makes_it_a_warning() {
    let part = file_part("tests/c.rs", PartRead::Unread);
    let lists = ArtifactCoverLists {
        uncovered: vec![
            uncovered_of(UncoveredOf::Name {
                artifact: ArtifactKey::new(file_space(), artifact("tests/z.rs")),
                severity: CoverSeverity::Warn,
            }),
            uncovered_of(UncoveredOf::Part {
                part: part.clone(),
                whole: link("files"),
                severity: PartSeverity::AsCover(CoverSeverity::Warn),
            }),
            uncovered_of(UncoveredOf::Part {
                part: part.clone(),
                whole: link("files"),
                severity: PartSeverity::Lowered,
            }),
            // At `error` it fails the check instead, and has no line.
            uncovered_of(UncoveredOf::Part {
                part,
                whole: link("files"),
                severity: PartSeverity::AsCover(CoverSeverity::Error),
            }),
        ],
    };
    assert_eq!(
        super::cover::warn_lines(&lists, &[]),
        [
            "warning: `tests/z.rs` in `file` is reached by no spec.tests (cover = \"warn\")",
            "warning: `tests/c.rs` in `file` is reached by no spec.tests (cover = \"warn\"), a part taken whole through spec.files",
            "warning: `tests/c.rs` in `file` is reached by no spec.tests (parts = { strength = \"warn\" }), a part taken whole through spec.files",
        ]
    );
    assert_eq!(
        super::cover::part_strength_said(PartSeverity::Lowered),
        "(parts = { strength = \"warn\" })"
    );
}

#[test]
fn the_detail_of_a_gap_says_what_settles_it_for_each_kind_and_strength() {
    use super::cover::{Gap, uncovered_detail};
    // A document, by its key when it has one, else by its identity.
    let (spec, grounds) = (book("spec"), link("grounds"));
    let doc = |doc: String| {
        uncovered_detail(&Gap::Doc {
            book: &spec,
            link: &grounds,
            doc,
        })
    };
    assert_eq!(
        doc("spec:SP-2".to_owned()),
        "no document of `spec` that counts reaches spec:SP-2 through `grounds`: link it from one, or deprecate or retire it if it is no longer wanted"
    );
    assert_eq!(
        doc(docid(2).to_string()),
        format!(
            "no document of `spec` that counts reaches {} through `grounds`: link it from one, or deprecate or retire it if it is no longer wanted",
            docid(2)
        )
    );
    // A name of the listing.
    let artifact_gap = |of: UncoveredOf| uncovered_detail(&Gap::Artifact(&uncovered_of(of)));
    assert_eq!(
        artifact_gap(UncoveredOf::Name {
            artifact: ArtifactKey::new(file_space(), artifact("tests/z.rs")),
            severity: CoverSeverity::Error,
        }),
        "no document reaches tests/z.rs through `spec.tests`: name it under `tests` from a document of `spec` that counts, or leave it out of the selection of the cover"
    );
    // A part, by what keeps it from being listed whole, at a strength that only warns:
    // no word of lowering.
    let part = |read: PartRead, severity: PartSeverity| {
        artifact_gap(UncoveredOf::Part {
            part: file_part("tests/p.rs", read),
            whole: link("files"),
            severity,
        })
    };
    let warn = PartSeverity::AsCover(CoverSeverity::Warn);
    let tail = "; name it whole under `files` from a document of `spec` that counts, or leave it out of the selection";
    assert_eq!(
        part(read_beside(NonEmptySet::new(Unseen::Names, [])), warn),
        format!("tests/p.rs may hold names whyshelf does not see{tail}")
    );
    assert_eq!(
        part(read_beside(NonEmptySet::new(Unseen::Docs, [])), warn),
        format!("tests/p.rs has docs the listing cannot name{tail}")
    );
    assert_eq!(
        part(
            read_beside(NonEmptySet::new(Unseen::Docs, [Unseen::Names])),
            warn
        ),
        format!(
            "tests/p.rs may hold names whyshelf does not see, and tests/p.rs has docs the listing cannot name{tail}"
        )
    );
    assert_eq!(
        part(PartRead::Unread, warn),
        format!("tests/p.rs could not be read, so whyshelf cannot tell what it holds{tail}")
    );
    // At the strength `error` of its cover, it also hears what lowering the parts
    // does; lowered already, it does not.
    let names = || read_beside(NonEmptySet::new(Unseen::Names, []));
    assert_eq!(
        part(names(), PartSeverity::AsCover(CoverSeverity::Error)),
        format!(
            "tests/p.rs may hold names whyshelf does not see{tail}. Lowering the parts of the cover to warn (`parts = {{ strength = \"warn\" }}`) lets check pass and leaves it listed as a gap"
        )
    );
    assert_eq!(
        part(names(), PartSeverity::Lowered),
        format!("tests/p.rs may hold names whyshelf does not see{tail}")
    );
}
