//! Tests of `doctor` over the in-memory fake: a shelf held at a cost tells every kind
//! of sign its facts show, one that names its tests by function and declares what it
//! changed tells none, a space that reads no selection is asked no more, the records
//! of the kind exempt that stand are counted, and nothing is written.

use std::collections::BTreeSet;
use std::num::NonZeroUsize;

use crate::domain::actor::{Actor, Attribution};
use crate::domain::nonempty::{NonBlank, NonEmptySet, NonEmptyVec};
use crate::domain::shelf::artifact::{ListingPart, NameListing, PartRead, Space, Unseen};
use crate::domain::shelf::build::DocReading;
use crate::domain::shelf::doctor::{Finding, WholeListing};
use crate::domain::shelf::ledger::{Exempt, ExemptOf, JudgedAt, JudgementId, Record, Revocation};
use crate::domain::shelf::lookup::Reference;
use crate::domain::shelf::schema::{
    BookName, BookRuleDecl, CoverDecl, DecideDecl, DecideKind, EntryName, GroupDecl, MemberDecl,
    PartsDecl, RuleDecl, ShelfDecl,
};

use super::fake_tests::{
    FakeShelf, aname, artifact, block_on, decls, docid, eid, file, file_space, fr, other_space,
    reason, sp,
};
use super::{JudgeRequest, Judgement, ShelfApp};

fn approve(reference: &str) -> JudgeRequest {
    JudgeRequest {
        judgement: Judgement::Approve {
            until: None,
            reason: None,
            again: false,
            amendment: None,
        },
        reference: reference.parse::<Reference>().unwrap(),
        by: Default::default(),
    }
}

/// The fake's books with a link `cases` of the spec to the space `other`, beside
/// `tests` to the files; these specs, and `other` listing `t.rs::one` of any file.
fn app_of(specs: Vec<DocReading>) -> ShelfApp<FakeShelf> {
    let mut books = decls();
    let spec = books.iter_mut().find(|b| b.name == "spec").unwrap();
    let mut cases = spec
        .links
        .iter()
        .find(|l| l.name == "tests")
        .unwrap()
        .clone();
    cases.name = "cases".to_owned();
    cases.space = Some("other".to_owned());
    spec.links.push(cases);
    let fake = FakeShelf::new().with_files(specs);
    *fake.decls.lock().unwrap() = books;
    fake.list_names(
        &other_space(),
        NameListing::All(BTreeSet::from([aname("t.rs::one")])),
    );
    ShelfApp::new(fake)
}

/// Approve SP-2 and SP-3 at `at`.
fn approve_both(app: &mut ShelfApp<FakeShelf>, at: i64) {
    app.ports().set_now(at);
    block_on(app.judge_all(NonEmptyVec::new(approve("SP-2"), vec![approve("SP-3")]))).unwrap();
}

/// The kind of a finding, as a word of this test.
fn kind(finding: &Finding) -> &'static str {
    match finding {
        Finding::WholeFiles { .. } => "whole_files",
        Finding::Unlisted { .. } => "unlisted",
        Finding::AgainUndeclared { .. } => "again_undeclared",
        Finding::SharedArtifact { .. } => "shared_artifact",
        Finding::Absent { .. } => "absent",
        Finding::LeftBehind { .. } => "left_behind",
        Finding::DeepChain { .. } => "deep_chain",
        Finding::Wide { .. } => "wide",
        Finding::OldTop { .. } => "old_top",
    }
}

/// Approve `reference` at the time `at`.
fn approve_at(app: &mut ShelfApp<FakeShelf>, reference: &str, at: i64) {
    app.ports().set_now(at);
    block_on(app.judge_all(NonEmptyVec::new(approve(reference), Vec::new()))).unwrap();
}

#[test]
fn documents_approved_over_three_runs_tell_the_signs_of_the_links_the_same_on_any_day() {
    // FR-2 stands on FR-1, and SP-3 on FR-2; each approved in a run of its own.
    let mut app = app_of(vec![
        fr(1, "one", &[]),
        fr(2, "two", &["FR-1"]),
        sp(3, "three", &["FR-2"]),
    ]);
    approve_at(&mut app, "FR-1", 10);
    approve_at(&mut app, "FR-2", 20);
    approve_at(&mut app, "SP-3", 30);
    let checked = block_on(app.books_check()).unwrap();
    assert!(checked.is_clean(), "{checked:?}");
    let appends = app.ports().append_count();

    app.ports().set_now(40);
    let report = block_on(app.doctor()).unwrap();

    let found = &report.findings.findings;
    let kinds: BTreeSet<&str> = found.iter().map(kind).collect();
    assert_eq!(
        kinds,
        BTreeSet::from(["left_behind", "deep_chain", "wide", "old_top"])
    );
    let rank = |n| NonZeroUsize::new(n).unwrap();
    let expected = [
        // FR-1 was approved before both of the documents below it; FR-2 before SP-3.
        Finding::LeftBehind {
            doc: docid(1),
            after: 2,
            below: 2,
            rank: rank(1),
        },
        Finding::LeftBehind {
            doc: docid(2),
            after: 1,
            below: 1,
            rank: rank(2),
        },
        Finding::DeepChain {
            top: docid(1),
            depth: 2,
            bottom: docid(3),
            rank: rank(1),
        },
        Finding::Wide {
            doc: docid(1),
            dependants: 1,
            below: 2,
            rank: rank(1),
        },
        Finding::Wide {
            doc: docid(2),
            dependants: 1,
            below: 1,
            rank: rank(2),
        },
        Finding::OldTop {
            doc: docid(1),
            within: 1,
            depth: 2,
            below: 2,
            rank: rank(1),
        },
        Finding::OldTop {
            doc: docid(2),
            within: 2,
            depth: 1,
            below: 1,
            rank: rank(2),
        },
    ];
    assert_eq!(*found, expected);

    // Another day tells the same, and neither doctor nor the day changes the check.
    app.ports().set_now(9_000_000_000_000);
    let later = block_on(app.doctor()).unwrap();
    assert_eq!(later.findings, report.findings);
    assert_eq!(block_on(app.books_check()).unwrap(), checked);
    assert_eq!(app.ports().append_count(), appends);
}

#[test]
fn a_shelf_held_at_a_cost_tells_each_sign_and_writes_nothing() {
    // Two verifications name t.rs whole, SP-2 names gone.rs too; t.rs is edited twice,
    // each time both are approved again, and gone.rs goes.
    let mut app = app_of(vec![
        file(
            "specs/sp-2.md",
            2,
            "SP-2",
            "two",
            &[("tests", &["t.rs", "gone.rs"])],
        ),
        file("specs/sp-3.md", 3, "SP-3", "three", &[("tests", &["t.rs"])]),
    ]);
    app.ports().put_file("t.rs", b"one");
    app.ports().put_file("gone.rs", b"g");
    approve_both(&mut app, 10);
    app.ports().put_file("t.rs", b"two");
    approve_both(&mut app, 20);
    app.ports().put_file("t.rs", b"three");
    approve_both(&mut app, 30);
    app.ports().remove_file("gone.rs");
    let appends = app.ports().append_count();

    let report = block_on(app.doctor()).unwrap();

    let kinds: BTreeSet<&str> = report.findings.findings.iter().map(kind).collect();
    assert_eq!(
        kinds,
        BTreeSet::from([
            "whole_files",
            "again_undeclared",
            "shared_artifact",
            "absent"
        ])
    );
    let t_rs = artifact(&file_space(), "t.rs");
    for doc in [2, 3] {
        assert!(
            report.findings.findings.contains(&Finding::WholeFiles {
                doc: docid(doc),
                link: EntryName::new("tests").unwrap(),
                file: t_rs.clone(),
                space: other_space(),
                listing: WholeListing::All,
                again: 4,
            }),
            "{:?}",
            report.findings
        );
    }
    assert!(report.findings.findings.contains(&Finding::SharedArtifact {
        artifact: t_rs.clone(),
        documents: BTreeSet::from([docid(2), docid(3)]),
        again: 4,
    }));
    assert!(report.findings.findings.contains(&Finding::Absent {
        name: artifact(&file_space(), "gone.rs"),
        documents: BTreeSet::from([docid(2)]),
    }));
    // Each file named whole was put to `other`, by the selection of it alone.
    let asked: Vec<(Space, Vec<String>)> = app
        .ports()
        .listed()
        .into_iter()
        .map(|(space, selection)| (space, selection.include().to_vec()))
        .collect();
    assert_eq!(
        asked,
        [
            (other_space(), vec!["gone.rs".to_owned()]),
            (other_space(), vec!["t.rs".to_owned()]),
        ]
    );
    assert_eq!(app.ports().append_count(), appends);
}

#[test]
fn a_shelf_that_names_its_tests_by_function_tells_nothing() {
    let mut app = app_of(vec![
        file(
            "specs/sp-2.md",
            2,
            "SP-2",
            "two",
            &[("cases", &["t.rs::one"])],
        ),
        file("specs/sp-3.md", 3, "SP-3", "three", &[]),
    ]);
    app.ports().put_in(&other_space(), "t.rs::one", b"fn one");
    approve_both(&mut app, 10);
    app.ports()
        .put_in(&other_space(), "t.rs::one", b"fn one, edited");
    approve_both(&mut app, 20);

    let report = block_on(app.doctor()).unwrap();

    assert_eq!(report.findings.findings, []);
    assert!(report.findings.not_asked_spaces.is_empty());
    // No link to the files names a file, so no space is asked to list.
    assert!(app.ports().listed().is_empty());
}

/// [`app_of`] with the cover of `cases` over `src/**`, taking each part whole through
/// `tests` when `whole`, and `other` listing t.rs as a part of any ask, with a test
/// found in it.
fn app_covered(specs: Vec<DocReading>, whole: bool) -> ShelfApp<FakeShelf> {
    let app = app_of(specs);
    {
        let mut books = app.ports().decls.lock().unwrap();
        let spec = books.iter_mut().find(|b| b.name == "spec").unwrap();
        let cases = spec.links.iter_mut().find(|l| l.name == "cases").unwrap();
        cases.cover = Some(CoverDecl::Table {
            strength: Some("warn".to_owned()),
            include: vec!["src/**".to_owned()],
            exclude: Vec::new(),
            parts: whole.then(|| PartsDecl {
                whole: "tests".to_owned(),
                strength: None,
            }),
            where_: Vec::new(),
        });
    }
    app.ports().list_names(
        &other_space(),
        NameListing::Parted {
            found: BTreeSet::new(),
            parts: NonEmptyVec::new(
                ListingPart::new(
                    artifact(&file_space(), "t.rs"),
                    reason("a macro"),
                    PartRead::Found {
                        names: BTreeSet::from([aname("t.rs::one")]),
                        unseen: NonEmptySet::new(Unseen::Names, []),
                    },
                ),
                Vec::new(),
            ),
        },
    );
    app
}

#[test]
fn a_part_the_cover_lists_and_takes_whole_through_the_link_that_names_it_is_not_told() {
    let spec = || file("specs/sp-2.md", 2, "SP-2", "two", &[("tests", &["t.rs"])]);
    // The cover lists t.rs as a part and takes each part whole through `tests`, which
    // names t.rs: nothing is told of it.
    let app = app_covered(vec![spec()], true);
    app.ports().put_file("t.rs", b"one");
    let report = block_on(app.doctor()).unwrap();
    assert_eq!(report.findings.findings, []);

    // The same listing under a cover that takes no part whole: the names read in the
    // part are names listed, at least, and SP-2 names none of them.
    let app = app_covered(vec![spec()], false);
    app.ports().put_file("t.rs", b"one");
    let report = block_on(app.doctor()).unwrap();
    assert!(
        matches!(
            report.findings.findings.as_slice(),
            [Finding::WholeFiles {
                listing: WholeListing::AtLeast { .. },
                ..
            }]
        ),
        "{:?}",
        report.findings.findings
    );
}

#[test]
fn a_space_that_reads_no_selection_is_named_and_asked_about_no_file() {
    let app = app_of(vec![file(
        "specs/sp-2.md",
        2,
        "SP-2",
        "two",
        &[("tests", &["t.rs", "u.rs"])],
    )]);
    app.ports().put_file("t.rs", b"one");
    app.ports().put_file("u.rs", b"one");
    // `other` lists nothing now: the fake reads no selection of it.
    app.ports().listings.lock().unwrap().clear();

    let report = block_on(app.doctor()).unwrap();

    assert_eq!(report.findings.not_asked_spaces, [other_space()]);
    assert_eq!(report.findings.findings, []);
    assert!(app.ports().listed().is_empty());
}

/// The exemption `n` of FR-1 from `spec.grounds`, written by `name` for `why`.
fn exemption(n: u128, name: &str, why: &str) -> Record {
    Record::Exempt(Exempt::new(
        JudgementId::new(eid(n)),
        ExemptOf::new(
            docid(1),
            BookName::new("spec").unwrap(),
            EntryName::new("grounds").unwrap(),
        ),
        Attribution::one(Actor::new(name).unwrap()),
        JudgedAt::new(50),
        NonBlank::new(why).unwrap(),
    ))
}

#[test]
fn doctor_counts_the_exemption_records_that_stand() {
    // `maintainers` (ana) may decide everything; the book of the link, `spec`, names
    // them for exempt too, so eve may write no record of it.
    let fake = FakeShelf::new().with_files(vec![fr(1, "slow", &[]), sp(2, "cache", &["FR-1"])]);
    let maintainers = || vec!["maintainers".to_owned()];
    let books = fake.decls.lock().unwrap().clone();
    *fake.written.lock().unwrap() = Some(ShelfDecl {
        decide: DecideDecl {
            groups: vec![GroupDecl {
                name: "maintainers".to_owned(),
                members: vec![MemberDecl {
                    name: "ana".to_owned(),
                    from: None,
                    until: None,
                }],
            }],
            shelf: Some(RuleDecl {
                default: Some(maintainers()),
                ..RuleDecl::default()
            }),
            books: vec![BookRuleDecl {
                book: "spec".to_owned(),
                rule: RuleDecl {
                    kinds: vec![(DecideKind::Exempt, maintainers())],
                    default: Some(maintainers()),
                    ..RuleDecl::default()
                },
            }],
        },
        ..ShelfDecl::of_books(books)
    });
    fake.records.lock().unwrap().extend([
        // Two that stand.
        exemption(2001, "ana", "kept on purpose"),
        exemption(2002, "ana", "kept on purpose"),
        // One withdrawn by ana.
        exemption(2003, "ana", "kept on purpose"),
        Record::Revocation(Revocation::new(
            JudgementId::new(eid(3001)),
            NonEmptySet::new(JudgementId::new(eid(2003)), []),
            Attribution::one(Actor::new("ana").unwrap()),
            JudgedAt::new(60),
            NonBlank::new("it is grounded after all").unwrap(),
        )),
        // One the rules do not admit.
        exemption(2004, "eve", "kept on purpose"),
        // Two of one identity that differ: a conflict.
        exemption(2005, "ana", "kept on purpose"),
        exemption(2005, "ana", "kept for another reason"),
    ]);
    let app = ShelfApp::new(fake);

    let report = block_on(app.doctor()).unwrap();

    assert_eq!(report.exemption_records, 2);
    assert_eq!(app.ports().append_count(), 0, "nothing is written");
}
