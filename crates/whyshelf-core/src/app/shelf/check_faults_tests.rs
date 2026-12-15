//! Tests of the faults of a check ([`BooksCheck::faults`]) and of a health
//! ([`Health::faults`]), over the in-memory fake: each kind of fault is listed and
//! makes the check not clean, each list of the health counts and is carried by the
//! check as it is, a cover of strength `warn` that leaves a gap, lists not whole or
//! selects nothing is no fault, an unsound link is one whatever its strength, a name
//! with nothing there is one only where the declaration says it counts at `error`, and
//! a check with nothing wrong has none.

use std::collections::BTreeSet;
use std::num::NonZeroU32;

use crate::domain::actor::{Actor, Attribution};
use crate::domain::nonempty::{NonBlank, NonEmptySet, NonEmptyVec};
use crate::domain::shelf::artifact::{ListingPart, NameListing, PartRead};
use crate::domain::shelf::build::{DirAbsent, DocReading, RawProblem, ReadId};
use crate::domain::shelf::coverage::LinkProblem;
use crate::domain::shelf::ledger::{JudgedAt, JudgementId, Record, Revocation};
use crate::domain::shelf::schema::{
    CheckDecl, CheckedNotice, CoverDecl, FaultSeverity, FieldEntryDecl, FieldPresence,
    FieldTypeDecl, PartsDecl, SchemaProblem, ShelfDecl, UnmetDecl, WordAt, WordOf,
};
use crate::domain::shelf::sharing::{
    Asked, IgnoreRule, LeftOut, PathFound, PathReading, Reached, SharingReading,
};
use crate::domain::shelf::unmet::UnmetCheck;

use super::fake_tests::{
    FakeShelf, aname, artifact, block_on, decls, eid, file, file_space, fr, other_space, path,
    reason, sp, sp_tested,
};
use super::ports::CommitsReading;
use super::state::Side;
use super::{
    Absent, BooksCheck, CheckFault, CommitsCheck, DeclarationCheck, Health, HealthFault,
    JudgeRequest, Judgement, ShelfApp, UnreadableRecord, UnreadableWhy,
};
use crate::domain::shelf::commits::{BaseUnusable, CommitsUnread, CommitsUnusable};
use crate::domain::shelf::stored::{StoredAt, StoredContent, StoredName};

fn check(fake: FakeShelf) -> BooksCheck {
    block_on(ShelfApp::new(fake).books_check()).unwrap()
}

fn health(check: &BooksCheck) -> &Health {
    match &check.declaration {
        DeclarationCheck::Checked { health, .. } => health,
        DeclarationCheck::SchemaInvalid(problems) => {
            panic!("the declaration is sound: {problems:?}")
        }
    }
}

/// The health of `check` has exactly one fault that `is`, and is not clean; the check
/// carries that fault as its own, and is not clean either.
fn one_health_fault(check: &BooksCheck, is: impl Fn(&HealthFault<'_>) -> bool) {
    let health = health(check);
    let faults: Vec<HealthFault<'_>> = health.faults().into_iter().filter(is).collect();
    assert_eq!(faults.len(), 1, "{:?}", health.faults());
    assert!(!health.is_clean());
    assert!(
        check.faults().contains(&CheckFault::Health(faults[0])),
        "{:?}",
        check.faults()
    );
    assert!(!check.is_clean());
}

/// The fake's books with the link `tests` of the spec covering `src/**` with
/// `strength`, a document that names `a.rs`, and `listing` for the space `file`.
fn covering(strength: Option<&str>, listing: NameListing) -> BooksCheck {
    let mut books = decls();
    let tests = books
        .iter_mut()
        .find(|book| book.name == "spec")
        .and_then(|book| book.links.iter_mut().find(|link| link.name == "tests"))
        .expect("the fake declares it");
    tests.cover = Some(CoverDecl::Table {
        strength: strength.map(str::to_owned),
        include: vec!["src/**".to_owned()],
        exclude: Vec::new(),
        parts: None,
        where_: Vec::new(),
    });
    let fake = FakeShelf::new().with_files(vec![sp_tested(3, "cache", &[], &["a.rs"])]);
    *fake.decls.lock().unwrap() = books;
    fake.list_names(&file_space(), listing);
    check(fake)
}

/// The fake's books with a link `cases` of the spec to the space `other`, covering
/// with `strength` and taking each part whole through `tests` (to the files), whose
/// listing holds a part in `other`: no document can reach it, so the link is unsound.
fn unsound(strength: Option<&str>) -> BooksCheck {
    let mut books = decls();
    let spec = books
        .iter_mut()
        .find(|book| book.name == "spec")
        .expect("the fake declares it");
    let mut cases = spec
        .links
        .iter()
        .find(|link| link.name == "tests")
        .expect("the fake declares it")
        .clone();
    cases.name = "cases".to_owned();
    cases.space = Some("other".to_owned());
    cases.cover = Some(CoverDecl::Table {
        strength: strength.map(str::to_owned),
        include: vec!["src/**".to_owned()],
        exclude: Vec::new(),
        parts: Some(PartsDecl {
            whole: "tests".to_owned(),
            strength: None,
        }),
        where_: Vec::new(),
    });
    spec.links.push(cases);
    let fake = FakeShelf::new().with_files(vec![file(
        "specs/sp-3.md",
        3,
        "SP-3",
        "t",
        &[("tests", &["a.rs"])],
    )]);
    *fake.decls.lock().unwrap() = books;
    let part = ListingPart::new(
        artifact(&other_space(), "a.rs"),
        reason("a macro"),
        PartRead::Unread,
    );
    fake.list_names(
        &other_space(),
        NameListing::Parted {
            found: BTreeSet::new(),
            parts: NonEmptyVec::new(part, Vec::new()),
        },
    );
    check(fake)
}

#[test]
fn a_check_with_nothing_wrong_has_no_fault_and_is_clean() {
    let checked =
        check(FakeShelf::new().with_files(vec![fr(1, "slow", &[]), sp(2, "cache", &["FR-1"])]));
    assert!(checked.faults().is_empty(), "{:?}", checked.faults());
    assert!(health(&checked).faults().is_empty());
    assert!(health(&checked).is_clean());
    assert!(checked.is_clean());
}

#[test]
fn each_problem_of_a_declaration_that_is_not_sound_is_a_fault() {
    let fake = FakeShelf::new().with_files(vec![fr(1, "slow", &[])]);
    let mut twice = decls();
    twice.push(decls().remove(0));
    *fake.decls.lock().unwrap() = twice;
    let checked = check(fake);
    let DeclarationCheck::SchemaInvalid(problems) = &checked.declaration else {
        panic!("the declaration is not sound");
    };
    let faults = checked.faults();
    assert_eq!(faults.len(), problems.len());
    assert!(faults.iter().all(|f| matches!(f, CheckFault::Schema(_))));
    assert!(!checked.is_clean());
}

#[test]
fn a_part_the_version_control_leaves_out_is_a_fault() {
    let fake = FakeShelf::new().with_files(vec![fr(1, "slow", &[])]);
    let rule = IgnoreRule::new(
        NonBlank::new(".gitignore").unwrap(),
        NonZeroU32::new(1).unwrap(),
        NonBlank::new(".whyshelf/ledger/").unwrap(),
    );
    fake.share(SharingReading::Read(vec![PathReading {
        asked: Asked::NewRecords(path(".whyshelf/ledger")),
        found: PathFound::LeftOut(LeftOut::Ignored {
            rule,
            reached: Reached::Itself,
        }),
    }]));
    let checked = check(fake);
    let DeclarationCheck::Checked { sharing, .. } = &checked.declaration else {
        panic!("the declaration is sound");
    };
    let [one] = sharing.unshared() else {
        panic!("{sharing:?}");
    };
    assert_eq!(checked.faults(), [CheckFault::LeftOut(one)]);
    assert!(!checked.is_clean());
}

#[test]
fn a_book_with_no_directory_is_a_fault_of_the_health() {
    let fake = FakeShelf::new().with_files(vec![sp(2, "cache", &[])]);
    fake.set_dir_absent("findings", DirAbsent::Missing);
    one_health_fault(&check(fake), |f| matches!(f, HealthFault::BookDir(_)));
}

#[test]
fn a_file_that_is_no_valid_document_is_a_fault_of_the_health() {
    let fake = FakeShelf::new().with_files(vec![
        fr(1, "slow", &[]),
        DocReading::Unparsed {
            origin: path("findings/broken.md"),
            id: ReadId::Unreadable,
            why: RawProblem::Unclosed,
        },
    ]);
    one_health_fault(&check(fake), |f| matches!(f, HealthFault::Invalid(_)));
}

#[test]
fn a_cycle_of_links_is_a_fault_of_the_health() {
    let fake =
        FakeShelf::new().with_files(vec![fr(1, "slow", &["FR-2"]), fr(2, "fast", &["FR-1"])]);
    one_health_fault(&check(fake), |f| matches!(f, HealthFault::Cycle(_)));
}

#[test]
fn records_that_contradict_one_another_are_a_fault_of_the_health() {
    let fake = FakeShelf::new().with_files(vec![fr(1, "slow", &[])]);
    // A revocation of a record the ledger does not have.
    fake.records
        .lock()
        .unwrap()
        .push(Record::Revocation(Revocation::new(
            JudgementId::new(eid(70)),
            NonEmptySet::new(JudgementId::new(eid(71)), []),
            Attribution::one(Actor::new("alice").unwrap()),
            JudgedAt::new(60),
            NonBlank::new("not needed").unwrap(),
        )));
    one_health_fault(&check(fake), |f| matches!(f, HealthFault::LedgerProblem(_)));
}

#[test]
fn a_file_of_the_ledger_that_is_no_record_is_a_fault_of_the_health() {
    let fake = FakeShelf::new().with_files(vec![fr(1, "slow", &[])]);
    fake.unreadable.lock().unwrap().push(UnreadableRecord {
        file: path(".whyshelf/ledger/broken.json"),
        why: UnreadableWhy::NotText,
        stored: StoredAt::ThroughLink,
    });
    one_health_fault(&check(fake), |f| {
        matches!(f, HealthFault::UnreadableRecord(_))
    });
}

#[test]
fn a_link_that_cannot_be_followed_at_strength_error_is_a_fault() {
    let checked = check(FakeShelf::new().with_files(vec![fr(1, "slow", &["FR-9"])]));
    let faults = checked.faults();
    let [CheckFault::Unresolved(told)] = faults.as_slice() else {
        panic!("{faults:?}");
    };
    assert_eq!(told.fault.unresolved.written(), "FR-9");
    assert!(!checked.is_clean());
}

#[test]
fn a_gap_of_an_error_cover_is_a_fault_and_one_of_a_warn_cover_is_not() {
    let all = || NameListing::All(BTreeSet::from([aname("a.rs"), aname("b.rs")]));
    let failing = covering(None, all());
    let faults = failing.faults();
    let [CheckFault::Gap(gap)] = faults.as_slice() else {
        panic!("{faults:?}");
    };
    assert_eq!(gap.link().as_str(), "tests");
    assert!(!failing.is_clean());

    let warned = covering(Some("warn"), all());
    assert!(warned.faults().is_empty(), "{:?}", warned.faults());
    assert!(warned.is_clean());
}

#[test]
fn a_listing_not_whole_and_a_selection_of_nothing_are_faults_of_an_error_cover_only() {
    for (listing, problem) in [
        (
            NameListing::CannotList(reason("no work tree")),
            LinkProblem::NotWhole,
        ),
        (
            NameListing::All(BTreeSet::new()),
            LinkProblem::SelectsNothing,
        ),
    ] {
        let failing = covering(None, listing.clone());
        let faults = failing.faults();
        assert!(
            matches!(
                faults.as_slice(),
                [CheckFault::Link { link, problem: told }]
                    if *told == problem && link.link().as_str() == "tests"
            ),
            "{faults:?}"
        );
        assert!(!failing.is_clean());

        let warned = covering(Some("warn"), listing);
        assert!(warned.faults().is_empty(), "{problem:?}");
        assert!(warned.is_clean());
    }
}

/// A map of who commits under which name that is not text, at the side after.
fn unreadable_map(fake: &FakeShelf) {
    fake.map_at(
        Side::After,
        CommitsReading::Read {
            decl: Err(CommitsUnread::NotText),
            stored: StoredContent::Named(StoredName::from_validated("m1".to_owned())),
        },
    );
}

fn unusable_not_text() -> CommitsCheck {
    CommitsCheck::Unusable(BaseUnusable::Unusable(CommitsUnusable::NotRead(
        CommitsUnread::NotText,
    )))
}

#[test]
fn a_problem_of_the_map_of_committers_is_a_fault() {
    let fake = FakeShelf::new().with_files(vec![fr(1, "slow", &[])]);
    unreadable_map(&fake);
    let checked = check(fake);
    assert_eq!(checked.commits, [unusable_not_text()]);
    assert_eq!(checked.faults(), [CheckFault::Commits(&checked.commits[0])]);
    assert!(!checked.is_clean());
}

#[test]
fn a_problem_of_the_map_and_a_declaration_that_is_not_sound_are_both_faults_the_map_first() {
    let fake = FakeShelf::new().with_files(vec![fr(1, "slow", &[])]);
    let mut twice = decls();
    twice.push(decls().remove(0));
    *fake.decls.lock().unwrap() = twice;
    unreadable_map(&fake);
    let checked = check(fake);
    let DeclarationCheck::SchemaInvalid(problems) = &checked.declaration else {
        panic!("the declaration is not sound");
    };
    let faults = checked.faults();
    assert_eq!(faults.len(), 1 + problems.len());
    assert_eq!(faults[0], CheckFault::Commits(&checked.commits[0]));
    assert!(
        faults[1..]
            .iter()
            .all(|f| matches!(f, CheckFault::Schema(_)))
    );
    assert!(!checked.is_clean());
}

#[test]
fn an_unsound_link_is_a_fault_whatever_its_strength() {
    for strength in [None, Some("warn")] {
        let checked = unsound(strength);
        let faults = checked.faults();
        assert!(
            faults.iter().any(|f| matches!(
                f,
                CheckFault::Link {
                    problem: LinkProblem::Unsound,
                    ..
                }
            )),
            "{strength:?}: {faults:?}"
        );
        assert!(!checked.is_clean(), "{strength:?}");
    }
}

/// `check` of a requirement and a spec that serves it and names `missing.rs` under
/// `tests`, with nothing there, the table `[check]` saying `absent` as written, and,
/// when `denied`, the spec denied first.
fn with_absent(absent: Option<&str>, denied: bool) -> BooksCheck {
    let fake = FakeShelf::new().with_files(vec![
        fr(1, "slow", &[]),
        sp_tested(2, "cache", &["FR-1"], &["missing.rs"]),
    ]);
    *fake.written.lock().unwrap() = Some(ShelfDecl {
        check: CheckDecl {
            absent: absent.map(str::to_owned),
            ..CheckDecl::default()
        },
        ..ShelfDecl::of_books(decls())
    });
    let mut app = ShelfApp::new(fake);
    if denied {
        block_on(app.judge(JudgeRequest {
            judgement: Judgement::Deny { reason: None },
            reference: "SP-2".parse().unwrap(),
            by: Default::default(),
        }))
        .unwrap();
    }
    block_on(app.books_check()).unwrap()
}

/// The names with nothing there `check` lists.
fn absent_of(check: &BooksCheck) -> &[Absent] {
    match &check.declaration {
        DeclarationCheck::Checked { absent, .. } => absent,
        DeclarationCheck::SchemaInvalid(problems) => {
            panic!("the declaration is sound: {problems:?}")
        }
    }
}

#[test]
fn a_name_with_nothing_there_is_no_fault_unless_the_declaration_says_it_counts_at_error() {
    for said in [None, Some("warn")] {
        let checked = with_absent(said, false);
        assert_eq!(absent_of(&checked).len(), 1, "{said:?}");
        assert!(
            checked.faults().is_empty(),
            "{said:?}: {:?}",
            checked.faults()
        );
        assert!(checked.is_clean(), "{said:?}");
    }
    let checked = with_absent(Some("error"), false);
    let absent = absent_of(&checked);
    assert_eq!(absent.len(), 1);
    assert_eq!(absent[0].artifact.name().as_str(), "missing.rs");
    assert_eq!(checked.faults(), [CheckFault::Absent(&absent[0])]);
    assert!(!checked.is_clean());
}

#[test]
fn a_name_of_a_document_decided_against_fails_nothing_whatever_the_declaration_says() {
    let checked = with_absent(Some("error"), true);
    assert!(absent_of(&checked).is_empty());
    assert!(
        !checked
            .faults()
            .iter()
            .any(|f| matches!(f, CheckFault::Absent(_))),
        "{:?}",
        checked.faults()
    );
}

#[test]
fn a_strength_of_check_that_is_no_word_of_one_makes_the_declaration_unsound() {
    let checked = with_absent(Some("fatal"), false);
    let DeclarationCheck::SchemaInvalid(problems) = &checked.declaration else {
        panic!("the declaration is not sound");
    };
    assert_eq!(
        problems.iter().collect::<Vec<_>>(),
        [&SchemaProblem::UnknownWord {
            at: WordAt::Check {
                notice: CheckedNotice::Absent
            },
            word: "fatal".to_owned(),
            of: WordOf::Strength,
        }]
    );
    assert!(!checked.is_clean());
}

/// `check` of findings that declare the field `unrelated` (a list), `[check] unmet`
/// asking for three candidates at `strength` (when `Some`); FR-2 is approved, FR-3 is
/// about something else, and FR-1 and each of `also` (identities from 4) are pending,
/// all about what FR-2 is about, each naming `unrelated` in its field.
fn with_unmet(strength: Option<&str>, unrelated: &[&str], also: usize) -> BooksCheck {
    let mut books = decls();
    books[0].fields.push(FieldEntryDecl {
        name: "unrelated".to_owned(),
        ty: FieldTypeDecl::Word("list".to_owned()),
        presence: FieldPresence::Optional,
    });
    let pending = |n: u128| {
        file(
            &format!("findings/fr-{n}.md"),
            n,
            &format!("FR-{n}"),
            "alpha beta gamma",
            &[("unrelated", unrelated)],
        )
    };
    let mut files = vec![
        pending(1),
        fr(2, "alpha beta gamma", &[]),
        fr(3, "zeta", &[]),
    ];
    files.extend((4..4 + also as u128).map(pending));
    let fake = FakeShelf::new().with_files(files);
    *fake.written.lock().unwrap() = Some(ShelfDecl {
        check: CheckDecl {
            unmet: Some(UnmetDecl {
                candidates: 3,
                field: "unrelated".to_owned(),
                strength: strength.map(str::to_owned),
            }),
            ..CheckDecl::default()
        },
        ..ShelfDecl::of_books(books)
    });
    let mut app = ShelfApp::new(fake);
    block_on(app.judge(JudgeRequest {
        judgement: Judgement::Approve {
            until: None,
            reason: None,
            again: false,
            amendment: None,
        },
        reference: "FR-2".parse().unwrap(),
        by: Default::default(),
    }))
    .unwrap();
    block_on(app.books_check()).unwrap()
}

/// What `check` lists of the documents not met.
fn unmet_of(check: &BooksCheck) -> &UnmetCheck {
    match &check.declaration {
        DeclarationCheck::Checked { unmet, .. } => unmet.as_ref().expect("`unmet` is declared"),
        DeclarationCheck::SchemaInvalid(problems) => {
            panic!("the declaration is sound: {problems:?}")
        }
    }
}

#[test]
fn a_document_not_met_is_no_fault_unless_the_declaration_says_it_counts_at_error() {
    for said in [None, Some("warn")] {
        let checked = with_unmet(said, &[], 0);
        let unmet = unmet_of(&checked);
        assert_eq!(unmet.strength, FaultSeverity::Warn, "{said:?}");
        assert_eq!(unmet.entries.len(), 1, "{said:?}");
        assert_eq!(unmet.entries[0].unmet.len(), 1, "{said:?}");
        assert!(
            checked.faults().is_empty(),
            "{said:?}: {:?}",
            checked.faults()
        );
        assert!(checked.is_clean(), "{said:?}");
    }
}

#[test]
fn at_error_each_pending_document_with_a_document_not_met_is_one_fault() {
    let checked = with_unmet(Some("error"), &[], 1);
    let unmet = unmet_of(&checked);
    assert_eq!(unmet.strength, FaultSeverity::Error);
    assert_eq!(unmet.entries.len(), 2);
    assert_eq!(
        checked.faults(),
        [
            CheckFault::Unmet(&unmet.entries[0]),
            CheckFault::Unmet(&unmet.entries[1])
        ]
    );
    assert!(!checked.is_clean());
}

#[test]
fn a_document_met_is_no_fault_at_error() {
    let checked = with_unmet(Some("error"), &["FR-2"], 0);
    assert!(unmet_of(&checked).entries.is_empty());
    assert!(checked.faults().is_empty());
    assert!(checked.is_clean());
}

#[test]
fn names_that_name_no_document_are_told_and_fail_nothing_at_error() {
    let checked = with_unmet(Some("error"), &["FR-2", "FR-99"], 0);
    let unmet = unmet_of(&checked);
    assert_eq!(unmet.entries.len(), 1);
    assert!(unmet.entries[0].unmet.is_empty());
    assert_eq!(unmet.entries[0].names_nothing.len(), 1);
    assert!(checked.faults().is_empty(), "{:?}", checked.faults());
    assert!(checked.is_clean());
}

#[test]
fn nothing_is_listed_when_the_declaration_does_not_write_unmet() {
    let checked = with_absent(None, false);
    assert!(matches!(
        &checked.declaration,
        DeclarationCheck::Checked { unmet: None, .. }
    ));
}
