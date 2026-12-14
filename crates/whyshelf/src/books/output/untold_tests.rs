//! Tests of the lines `check` and `stale` write on stderr for names that cannot be
//! told now: one line per cause, and for a cause of one (document, name) pair the
//! line they wrote before names were gathered.

use whyshelf_core::app::shelf::{Absent, BooksCheck, DeclarationCheck, Health, Names, StaleReport};
use whyshelf_core::domain::id::{DocId, EntityId};
use whyshelf_core::domain::nonempty::NonBlank;
use whyshelf_core::domain::shelf::artifact::{ArtifactKey, ArtifactName, Space, Untold};
use whyshelf_core::domain::shelf::doc::DocKey;
use whyshelf_core::domain::shelf::schema::EntryName;
use whyshelf_core::domain::shelf::sharing::SharingCheck;

use super::*;

fn docid(n: u8) -> DocId {
    DocId::new(
        format!("01900000-0000-7000-8000-0000000000{n:02x}")
            .parse::<EntityId>()
            .unwrap(),
    )
}

fn key(text: &str) -> Option<DocKey> {
    Some(DocKey {
        book: BookName::new("note").unwrap(),
        form: KeyPattern::Slug.parse(text).unwrap(),
    })
}

fn not_built(krate: &str) -> Untold {
    Untold::Said(NonBlank::new(format!("the docs of the crate `{krate}` are not built")).unwrap())
}

fn artifact(space: &str, name: &str) -> ArtifactKey {
    ArtifactKey::new(Space::new(space).unwrap(), ArtifactName::new(name).unwrap())
}

/// The name `name` of `rust-item`, written by the document `doc` (keyed `note:one`
/// for 1 and `note:two` for 2, no key for the others) under the link `link`.
fn unknown(doc: u8, link: &str, name: &str, why: &Untold) -> Unknown {
    Unknown {
        doc: docid(doc),
        key: match doc {
            1 => key("one"),
            2 => key("two"),
            _ => None,
        },
        link: EntryName::new(link).unwrap(),
        artifact: artifact("rust-item", name),
        why: why.clone(),
    }
}

fn check_of(unknown: Vec<Unknown>) -> BooksCheck {
    BooksCheck {
        commits: Vec::new(),
        declaration: DeclarationCheck::Checked {
            books: Vec::new(),
            health: Health::default(),
            notice: whyshelf_core::domain::shelf::store::StoreNotice::Quiet,
            unresolved: Vec::new(),
            uncovered: Vec::new(),
            absent: Vec::new(),
            rules: Default::default(),
            unmet: None,
            unknown,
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

fn stale_of(unknown: Vec<Unknown>) -> StaleReport {
    StaleReport {
        entries: Vec::new(),
        origins: Vec::new(),
        unknown,
        held: whyshelf_core::app::shelf::Gate::CannotTell,
        names: Names::default(),
        health: Health::default(),
        notice: whyshelf_core::domain::shelf::store::StoreNotice::Quiet,
    }
}

#[test]
fn one_pair_is_the_line_it_always_was() {
    let why = not_built("other");
    let items = vec![unknown(1, "items", "other::Item", &why)];
    assert_eq!(
        check_warnings(&check_of(items.clone())),
        [
            "warning: note:one names other::Item in rust-item, which cannot be told: the docs of the crate `other` are not built"
        ]
    );
    assert_eq!(
        stale_warnings(&stale_of(items)),
        [
            "warning: note:one pins other::Item in rust-item, which cannot be told now, so whether its approval holds cannot be said: the docs of the crate `other` are not built"
        ]
    );
    // A document with no key is named by its identity.
    let keyless = vec![unknown(3, "items", "other::Item", &Untold::NoAnswer)];
    assert_eq!(
        check_warnings(&check_of(keyless)),
        [format!(
            "warning: {} names other::Item in rust-item, which cannot be told: the adapter gave no answer for it",
            docid(3)
        )]
    );
}

#[test]
fn two_names_of_one_document_are_one_line() {
    let why = not_built("other");
    let items = vec![
        unknown(1, "items", "other::A", &why),
        unknown(1, "items", "other::B", &why),
    ];
    assert_eq!(
        check_warnings(&check_of(items.clone())),
        [
            "warning: note:one names 2 names in rust-item, which cannot be told, each for this reason: the docs of the crate `other` are not built; names: other::A, other::B"
        ]
    );
    assert_eq!(
        stale_warnings(&stale_of(items)),
        [
            "warning: note:one pins 2 names in rust-item, which cannot be told now, so whether its approval holds cannot be said, each for this reason: the docs of the crate `other` are not built; names: other::A, other::B"
        ]
    );
    // A document with no key is named by its identity.
    let keyless = vec![
        unknown(3, "items", "other::A", &Untold::NoAnswer),
        unknown(3, "items", "other::B", &Untold::NoAnswer),
    ];
    assert!(
        check_warnings(&check_of(keyless))[0]
            .starts_with(&format!("warning: {} names 2 names in", docid(3)))
    );
}

#[test]
fn two_documents_are_named_by_their_keys() {
    let why = not_built("other");
    let items = vec![
        unknown(1, "items", "other::A", &why),
        unknown(2, "items", "other::B", &why),
    ];
    assert_eq!(
        check_warnings(&check_of(items.clone())),
        [
            "warning: 2 names in rust-item, named by 2 documents (note:one, note:two), cannot be told, each for this reason: the docs of the crate `other` are not built; names: other::A, other::B"
        ]
    );
    assert_eq!(
        stale_warnings(&stale_of(items)),
        [
            "warning: 2 names in rust-item, pinned by the approvals of 2 documents (note:one, note:two), cannot be told now, so whether those approvals hold cannot be said, each for this reason: the docs of the crate `other` are not built; names: other::A, other::B"
        ]
    );
}

#[test]
fn four_documents_show_three_keys_and_say_how_many_more() {
    let why = not_built("other");
    let items: Vec<Unknown> = (1..=4)
        .map(|n| unknown(n, "items", &format!("other::{n}"), &why))
        .collect();
    let line = check_warnings(&check_of(items));
    assert_eq!(
        line,
        [format!(
            "warning: 4 names in rust-item, named by 4 documents (note:one, note:two, {}, and 1 more), cannot be told, each for this reason: the docs of the crate `other` are not built; names: other::1, other::2, other::3, and 1 more",
            docid(3)
        )]
    );
}

#[test]
fn four_names_show_three_and_say_how_many_more() {
    let why = not_built("other");
    let items: Vec<Unknown> = ["A", "B", "C", "D"]
        .iter()
        .map(|n| unknown(1, "items", &format!("other::{n}"), &why))
        .collect();
    assert_eq!(
        check_warnings(&check_of(items)),
        [
            "warning: note:one names 4 names in rust-item, which cannot be told, each for this reason: the docs of the crate `other` are not built; names: other::A, other::B, other::C, and 1 more"
        ]
    );
    // Three names are all shown, with no "more".
    let three: Vec<Unknown> = ["A", "B", "C"]
        .iter()
        .map(|n| unknown(1, "items", &format!("other::{n}"), &why))
        .collect();
    let line = &check_warnings(&check_of(three))[0];
    assert!(
        line.ends_with("names: other::A, other::B, other::C"),
        "{line}"
    );
}

#[test]
fn one_name_in_two_documents_is_one_name_and_two_documents() {
    let why = not_built("other");
    let items = vec![
        unknown(1, "items", "other::A", &why),
        unknown(2, "items", "other::A", &why),
    ];
    assert_eq!(
        check_warnings(&check_of(items)),
        [
            "warning: 1 name in rust-item, named by 2 documents (note:one, note:two), cannot be told, each for this reason: the docs of the crate `other` are not built; names: other::A"
        ]
    );
}

#[test]
fn no_answer_reads_in_the_plural_form_too() {
    let items = vec![
        unknown(1, "items", "other::A", &Untold::NoAnswer),
        unknown(1, "items", "other::B", &Untold::NoAnswer),
    ];
    assert_eq!(
        check_warnings(&check_of(items)),
        [
            "warning: note:one names 2 names in rust-item, which cannot be told, each for this reason: the adapter gave no answer for it; names: other::A, other::B"
        ]
    );
}

#[test]
fn one_document_writing_one_name_by_two_links_is_the_singular_line() {
    let why = not_built("other");
    let items = vec![
        unknown(1, "items", "other::A", &why),
        unknown(1, "also", "other::A", &why),
    ];
    assert_eq!(
        check_warnings(&check_of(items)),
        [
            "warning: note:one names other::A in rust-item, which cannot be told: the docs of the crate `other` are not built"
        ]
    );
}

#[test]
fn each_cause_is_a_line_in_the_order_it_first_appears() {
    let (other, third) = (not_built("other"), not_built("third"));
    let items = vec![
        unknown(1, "items", "other::A", &other),
        unknown(1, "items", "third::A", &third),
        unknown(1, "items", "other::B", &other),
    ];
    let lines = check_warnings(&check_of(items));
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        lines[0].starts_with("warning: note:one names 2 names in rust-item"),
        "{lines:?}"
    );
    assert!(
        lines[1].starts_with("warning: note:one names third::A"),
        "{lines:?}"
    );
}

#[test]
fn the_lines_of_causes_stand_between_the_gaps_and_the_names_with_nothing_behind_them() {
    let why = not_built("other");
    let mut check = check_of(vec![
        unknown(1, "items", "other::A", &why),
        unknown(1, "items", "other::B", &why),
    ]);
    if let DeclarationCheck::Checked { absent, .. } = &mut check.declaration {
        absent.push(Absent {
            doc: docid(1),
            key: key("one"),
            link: EntryName::new("items").unwrap(),
            artifact: artifact("rust-item", "demo::Missing"),
            next: Vec::new(),
        });
    }
    let lines = check_warnings(&check);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        lines[0].starts_with("warning: note:one names 2 names in rust-item"),
        "{lines:?}"
    );
    assert!(
        lines[1].ends_with("which has nothing behind it"),
        "{lines:?}"
    );
}

#[test]
fn a_name_with_nothing_there_that_counts_at_error_is_a_fault_with_the_sentence_and_no_line() {
    use whyshelf_core::domain::shelf::schema::{CheckDecl, CheckRules};
    let mut check = check_of(Vec::new());
    let mut problems = Vec::new();
    let error = CheckRules::read(
        &CheckDecl {
            absent: Some("error".to_owned()),
            ..CheckDecl::default()
        },
        &mut problems,
    );
    assert!(problems.is_empty(), "{problems:?}");
    if let DeclarationCheck::Checked { absent, rules, .. } = &mut check.declaration {
        absent.push(Absent {
            doc: docid(1),
            key: key("one"),
            link: EntryName::new("items").unwrap(),
            artifact: artifact("rust-item", "demo::Missing"),
            next: Vec::new(),
        });
        *rules = error;
    }
    assert!(!check.is_clean());
    assert_eq!(check_warnings(&check), Vec::<String>::new());
    let out = serde_json::to_value(books_check(&check, NextRoot::Current)).unwrap();
    assert_eq!(out["clean"], false);
    assert_eq!(
        out["faults"],
        serde_json::json!([{
            "kind": "absent",
            "doc": { "id": docid(1).to_string(), "key": "note:one" },
            "link": "items",
            "name": "demo::Missing",
            "space": "rust-item",
            "detail": "note:one names demo::Missing in rust-item, which has nothing behind it",
        }])
    );
    // The entry of `absent` is as it is where the name counts at `warn`.
    assert_eq!(out["absent"][0]["name"], "demo::Missing");
    assert!(out["absent"][0].get("severity").is_none(), "{out}");
}

#[test]
fn each_unknown_name_of_stale_writes_its_kind_and_only_not_of_sources_its_parts() {
    use whyshelf_core::domain::location::RelPath;
    use whyshelf_core::domain::shelf::artifact::{NotOfSources, NotOfSourcesWhy};
    let said = |text: &str| NonBlank::new(text).unwrap();
    let file: RelPath = "src/lib.rs".parse().unwrap();
    let kinds = [
        (not_built("other"), "told"),
        (Untold::NoAnswer, "no_answer"),
        (Untold::NotAsked, "not_asked"),
        (Untold::NotAName(said("no Rust path")), "not_a_name"),
        (
            Untold::NotOfSources(NotOfSources::new(
                said("the built docs at target/doc"),
                NotOfSourcesWhy::Differs { file },
                said("build the docs again"),
            )),
            "not_of_sources",
        ),
    ];
    let items: Vec<Unknown> = kinds
        .iter()
        .enumerate()
        .map(|(at, (why, _))| unknown(1, "items", &format!("demo::N{at}"), why))
        .collect();
    let answer = serde_json::to_value(stale(&stale_of(items), NextRoot::Current)).unwrap();
    let unknown = answer["unknown"].as_array().unwrap();
    assert_eq!(unknown.len(), kinds.len(), "{answer}");
    for (one, (why, kind)) in unknown.iter().zip(&kinds) {
        assert_eq!(one["kind"], *kind, "{one}");
        assert_eq!(one["why"], why.to_string(), "{one}");
        let parts = ["read", "reason", "file", "what", "hint"];
        if *kind == "not_of_sources" {
            assert_eq!(one["read"], "the built docs at target/doc", "{one}");
            assert_eq!(one["reason"], "differs", "{one}");
            assert_eq!(one["file"], "src/lib.rs", "{one}");
            assert_eq!(one["hint"], "build the docs again", "{one}");
            assert!(one.get("what").is_none(), "{one}");
        } else {
            for part in parts {
                assert!(one.get(part).is_none(), "{kind} has no {part}: {one}");
            }
        }
    }
}

#[test]
fn stale_writes_a_cause_once_with_its_own_words() {
    let why = not_built("other");
    let items = vec![
        unknown(1, "items", "other::A", &why),
        unknown(2, "items", "other::B", &why),
        unknown(2, "items", "other::C", &why),
        unknown(2, "items", "other::D", &why),
        unknown(1, "items", "demo::E", &Untold::NotAsked),
    ];
    assert_eq!(
        stale_warnings(&stale_of(items)),
        [
            "warning: 4 names in rust-item, pinned by the approvals of 2 documents (note:one, note:two), cannot be told now, so whether those approvals hold cannot be said, each for this reason: the docs of the crate `other` are not built; names: other::A, other::B, other::C, and 1 more",
            "warning: note:one pins demo::E in rust-item, which cannot be told now, so whether its approval holds cannot be said: the adapter was not asked for this comparison",
        ]
    );
    assert!(stale_warnings(&stale_of(Vec::new())).is_empty());
}

#[test]
fn check_warns_of_the_pins_to_raise_in_two_numbers_and_of_each_raise_not_whole() {
    use whyshelf_core::domain::shelf::ledger::{Candidates, JudgementId, ReinterpretationWarning};
    let approval = JudgementId::new(
        "01900000-0000-7000-8000-000000000a01"
            .parse::<EntityId>()
            .unwrap(),
    );
    let declaration = JudgementId::new(
        "01900000-0000-7000-8000-000000000a02"
            .parse::<EntityId>()
            .unwrap(),
    );
    let mut check = check_of(Vec::new());
    if let DeclarationCheck::Checked {
        reinterpretable,
        reinterpretation_warnings,
        ..
    } = &mut check.declaration
    {
        *reinterpretable = Candidates {
            same: 2,
            to_check: 1,
        };
        reinterpretation_warnings.push(ReinterpretationWarning::Incomplete {
            approval,
            declaration,
            link: EntryName::new("cases").unwrap(),
            artifact: artifact("js-test", "web/cart.test.ts::adds"),
        });
    }
    let lines = check_warnings(&check);
    assert!(
        lines.contains(&"warning: 2 pins hold under a newer interpretation and `judge reinterpret` raises them; 1 more are checked by `judge reinterpret` under the version kept".to_owned()),
        "{lines:?}"
    );
    let incomplete = lines
        .iter()
        .find(|line| line.contains("is not whole"))
        .unwrap_or_else(|| panic!("{lines:?}"));
    assert!(incomplete.contains(&approval.to_string()), "{incomplete}");
    assert!(
        incomplete.contains("web/cart.test.ts::adds"),
        "{incomplete}"
    );
    assert!(
        incomplete.ends_with("run `judge reinterpret`"),
        "{incomplete}"
    );
    // Nothing to raise and nothing short: no line.
    assert!(check_warnings(&check_of(Vec::new())).is_empty());
    // The answer of `check` is as it was: neither is a field of it.
    let schema = serde_json::to_string(&super::schemas().unwrap().outputs["check"]).unwrap();
    for field in ["reinterpretable", "reinterpretation_warnings", "candidates"] {
        assert!(!schema.contains(&format!("\"{field}\"")), "{field}");
    }
}
