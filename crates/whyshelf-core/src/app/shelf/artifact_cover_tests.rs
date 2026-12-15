//! Tests of a cover over artifacts in the use cases, over the in-memory fake: what
//! `check` lists and when it is not clean, the one listing two links with one
//! selection share, `cover`, a record of the kind exempt that leaves every gap as it
//! was, and that the one way a declaration becomes a schema leaves no selection
//! unasked, for `load` and for `init`.

use std::collections::BTreeSet;

use crate::domain::actor::{Actor, Attribution};
use crate::domain::nonempty::{NonEmptySet, NonEmptyVec};
use crate::domain::shelf::artifact::{
    ArtifactKey, ArtifactName, Completeness, ListingPart, NameListing, PartRead, Selection, Space,
    Unseen,
};
use crate::domain::shelf::coverage::{
    Assessed, CoverAssessment, CoverProblem, CoverTarget, LinkCover, LinkProblem, NameCover,
    PartCover,
};
use crate::domain::shelf::ledger::{Exempt, ExemptOf, JudgedAt, JudgementId, Record};
use crate::domain::shelf::schema::{
    BookName, BookSchemaDecl, Cardinality, CoverDecl, CoverSeverity, EntryName, LinkEntryDecl,
    LinkTargetDecl, PartSeverity, PartsDecl, Propagation, Schema, SchemaProblem, ShelfDecl,
};

use super::fake_tests::{
    FakeShelf, aname, artifact, block_on, decls, eid, file, file_space, other_space, reason,
    sp_tested,
};
use super::load::declared_schema;
use super::ports::ArtifactSource;
use super::{
    ArtifactCoverLists, BooksCheck, CoverLinkAsk, CoverReport, DeclarationCheck, ErrorClass,
    ShelfApp, ShelfError, UncoveredOf,
};

fn table(strength: Option<&str>) -> CoverDecl {
    CoverDecl::Table {
        strength: strength.map(str::to_owned),
        include: vec!["src/**".to_owned()],
        exclude: Vec::new(),
        parts: None,
        where_: Vec::new(),
    }
}

/// The fake's books with a link `cases` of the spec, to the space `other`, covering
/// `src/**` with `strength`, taking each part whole through `tests` (to the files)
/// when `whole`; beside them `seen`, another link of the spec to the files that
/// depends on them. `SP-3` writes `links`, and `other` lists `listing`.
fn app_parts(
    strength: Option<&str>,
    whole: bool,
    links: &[(&str, &[&str])],
    listing: NameListing,
) -> ShelfApp<FakeShelf> {
    app_parts_at(strength, None, whole, links, listing)
}

/// [`app_parts`], with `parts_strength` written as the strength of its `parts`.
fn app_parts_at(
    strength: Option<&str>,
    parts_strength: Option<&str>,
    whole: bool,
    links: &[(&str, &[&str])],
    listing: NameListing,
) -> ShelfApp<FakeShelf> {
    let mut covering = decls();
    let tests = link_of(&mut covering, "tests").clone();
    let mut cases = tests.clone();
    cases.name = "cases".to_owned();
    cases.space = Some("other".to_owned());
    cases.cover = Some(CoverDecl::Table {
        strength: strength.map(str::to_owned),
        include: vec!["src/**".to_owned()],
        exclude: Vec::new(),
        parts: whole.then(|| PartsDecl {
            whole: "tests".to_owned(),
            strength: parts_strength.map(str::to_owned),
        }),
        where_: Vec::new(),
    });
    let mut seen = tests;
    seen.name = "seen".to_owned();
    let spec = covering.iter_mut().find(|b| b.name == "spec").unwrap();
    spec.links.extend([cases, seen]);
    let fake = FakeShelf::new().with_files(vec![file("specs/sp-3.md", 3, "SP-3", "t", links)]);
    *fake.decls.lock().unwrap() = covering;
    fake.list_names(&other_space(), listing);
    ShelfApp::new(fake)
}

/// A listing of `other` in parts, each part a file: `a.rs` with a test found in it,
/// `b.rs` that could not be read, and `c.rs` read with no test in it.
fn in_parts(space_of_parts: &Space) -> NameListing {
    let part = |path: &str, read: PartRead| {
        ListingPart::new(artifact(space_of_parts, path), reason("a macro"), read)
    };
    NameListing::Parted {
        found: BTreeSet::from([aname("src/z.rs::t")]),
        parts: NonEmptyVec::new(
            part("a.rs", found(&["a.rs::t"])),
            vec![part("b.rs", PartRead::Unread), part("c.rs", found(&[]))],
        ),
    }
}

/// A part read, with `names` found in it and something that may make names it does
/// not see.
fn found(names: &[&str]) -> PartRead {
    PartRead::Found {
        names: names.iter().map(|name| aname(name)).collect(),
        unseen: NonEmptySet::new(Unseen::Names, []),
    }
}

/// The covering link `cases` of a check.
fn cases(check: &BooksCheck) -> &LinkCover {
    parts(check)
        .1
        .links()
        .iter()
        .find(|l| l.link().as_str() == "cases")
        .expect("the link covers")
}

/// The names of a link and how each stands, when it is assessed whole.
fn names_of(link: &LinkCover) -> &[(ArtifactName, NameCover)] {
    match link.assessed() {
        Assessed::Whole { names, .. } => names,
        Assessed::NotWhole | Assessed::Unsound(_) => &[],
    }
}

/// How each part of a link stands, by the name of the part, when it is assessed whole.
fn parts_of(link: &LinkCover) -> Vec<(&str, PartCover)> {
    match link.assessed() {
        Assessed::Whole { parts, .. } => parts
            .iter()
            .map(|(p, s)| (p.key().name().as_str(), *s))
            .collect(),
        Assessed::NotWhole | Assessed::Unsound(_) => Vec::new(),
    }
}

#[test]
fn a_part_is_reached_only_through_the_link_of_parts_and_any_other_is_a_gap() {
    // `tests` names `a.rs`; `seen` names `b.rs`, which is no link of parts; the name
    // listed, `src/z.rs::t`, nobody names; `c.rs` was read with no test found in it.
    let app = app_parts(
        None,
        true,
        &[("tests", &["a.rs"]), ("seen", &["b.rs"])],
        in_parts(&file_space()),
    );
    let checked = check(&app);
    let link = cases(&checked);
    assert!(link.is_whole(), "{link:?}");
    assert!(matches!(link.completeness(), Completeness::Partial(_)));
    assert_eq!(link.parts_whole().map(EntryName::as_str), Some("tests"));
    // A part read with no name found in it is a gap too: what keeps it from being
    // listed whole may make one, so whether it holds one cannot be told.
    assert_eq!(
        parts_of(link),
        [
            ("a.rs", PartCover::Reached),
            ("b.rs", PartCover::Gap),
            ("c.rs", PartCover::Gap),
        ]
    );
    assert_eq!(names_of(link), [(aname("src/z.rs::t"), NameCover::Gap)]);
    // Each part that is a gap is a gap of the covering link, told as a part through
    // the link of parts, and fails the check.
    let (lists, cover) = parts(&checked);
    assert!(
        cover
            .gap_of(
                &CoverTarget::Part(artifact(&file_space(), "c.rs")),
                &BookName::new("spec").unwrap(),
                &EntryName::new("cases").unwrap(),
            )
            .is_some()
    );
    // A name and each part, with the strength of the link.
    let uncovered: Vec<(String, &str, Option<&str>, CoverSeverity)> = lists
        .uncovered
        .iter()
        .map(|u| {
            let (of, whole) = match &u.of {
                UncoveredOf::Name { .. } => ("name", None),
                UncoveredOf::Part { whole, .. } => ("part", Some(whole.as_str())),
            };
            (format!("{}", u.artifact()), of, whole, u.severity())
        })
        .collect();
    assert_eq!(
        uncovered,
        [
            (
                "`src/z.rs::t` in `other`".to_owned(),
                "name",
                None,
                CoverSeverity::Error
            ),
            (
                "`b.rs` in `file`".to_owned(),
                "part",
                Some("tests"),
                CoverSeverity::Error
            ),
            (
                "`c.rs` in `file`".to_owned(),
                "part",
                Some("tests"),
                CoverSeverity::Error
            ),
        ]
    );
    // A part carries what was read of it, and the strength its cover gives a part.
    assert!(lists.uncovered.iter().any(|u| matches!(
        &u.of,
        UncoveredOf::Part { part, severity: PartSeverity::AsCover(CoverSeverity::Error), .. }
            if part.read() == &PartRead::Unread
    )));
    assert!(!checked.is_clean());

    // `tests` names every part, and a document the name listed: each reached.
    let app = app_parts(
        None,
        true,
        &[
            ("tests", &["a.rs", "b.rs", "c.rs"]),
            ("cases", &["src/z.rs::t"]),
        ],
        in_parts(&file_space()),
    );
    let checked = check(&app);
    assert_eq!(
        parts_of(cases(&checked))
            .into_iter()
            .map(|(_, s)| s)
            .collect::<Vec<_>>(),
        [PartCover::Reached, PartCover::Reached, PartCover::Reached]
    );
    assert!(parts(&checked).0.uncovered.is_empty());
    assert!(checked.is_clean(), "{checked:?}");
}

#[test]
fn a_cover_with_no_parts_reads_a_listing_in_parts_as_not_the_whole() {
    let failing = check(&app_parts(
        None,
        false,
        &[("tests", &["a.rs", "b.rs"])],
        in_parts(&file_space()),
    ));
    let link = cases(&failing);
    assert!(!link.is_whole());
    assert_eq!(link.assessed(), &Assessed::NotWhole);
    assert!(parts(&failing).0.uncovered.is_empty());
    assert!(!failing.is_clean());
    // A `warn` one is told, and leaves the check clean, as for any listing not whole.
    assert!(
        check(&app_parts(
            Some("warn"),
            false,
            &[("tests", &["a.rs", "b.rs"])],
            in_parts(&file_space())
        ))
        .is_clean()
    );
}

#[test]
fn a_part_lowered_to_warn_is_listed_at_warn_and_leaves_the_check_clean() {
    // An `error` cover whose `parts` say `warn`: `tests` names `a.rs` and a document
    // the name listed; nobody names `b.rs` (unread) nor `c.rs` (read, none found).
    let app = app_parts_at(
        None,
        Some("warn"),
        true,
        &[("tests", &["a.rs"]), ("cases", &["src/z.rs::t"])],
        in_parts(&file_space()),
    );
    let checked = check(&app);
    let link = cases(&checked);
    assert_eq!(link.severity(), CoverSeverity::Error);
    assert_eq!(link.part_severity(), PartSeverity::Lowered);
    // Each part nobody reaches is a gap at `warn`, and is told at the same strength.
    let (lists, cover) = parts(&checked);
    let (book, cases_link) = (
        BookName::new("spec").unwrap(),
        EntryName::new("cases").unwrap(),
    );
    for path in ["b.rs", "c.rs"] {
        let target = CoverTarget::Part(artifact(&file_space(), path));
        let gap = cover.gap_of(&target, &book, &cases_link).expect("a gap");
        assert_eq!(gap.severity(), CoverSeverity::Warn, "{path}");
    }
    let told: Vec<(String, CoverSeverity)> = lists
        .uncovered
        .iter()
        .map(|u| (u.artifact().name().to_string(), u.severity()))
        .collect();
    assert_eq!(
        told,
        [
            ("b.rs".to_owned(), CoverSeverity::Warn),
            ("c.rs".to_owned(), CoverSeverity::Warn)
        ]
    );
    assert!(lists.uncovered.iter().all(|u| matches!(
        u.of,
        UncoveredOf::Part {
            severity: PartSeverity::Lowered,
            ..
        }
    )));
    assert!(checked.is_clean(), "{checked:?}");

    // A name nobody reaches keeps the strength of the link, and fails the check.
    let checked = check(&app_parts_at(
        None,
        Some("warn"),
        true,
        &[("tests", &["a.rs"])],
        in_parts(&file_space()),
    ));
    let (lists, _) = parts(&checked);
    assert!(lists.uncovered.iter().any(|u| matches!(
        u.of,
        UncoveredOf::Name {
            severity: CoverSeverity::Error,
            ..
        }
    )));
    assert!(!checked.is_clean());
}

#[test]
fn a_part_in_another_space_than_the_link_of_parts_is_a_problem_whatever_the_strength() {
    for strength in [None, Some("warn")] {
        let checked = check(&app_parts(
            strength,
            true,
            &[("tests", &["a.rs", "b.rs", "c.rs"])],
            in_parts(&other_space()),
        ));
        let link = cases(&checked);
        let Assessed::Unsound(problems) = link.assessed() else {
            panic!("a part of another space is a problem: {link:?}");
        };
        assert_eq!(problems.len(), 3, "{link:?}");
        assert!(matches!(
            problems.first(),
            CoverProblem::PartOfAnotherSpace { part, whole, space }
                if part == &artifact(&other_space(), "a.rs")
                    && whole.as_str() == "tests"
                    && space == &file_space()
        ));
        // Nothing of the link is assessed: it is not whole, and tells no gap.
        assert!(!link.is_whole());
        assert!(parts(&checked).0.uncovered.is_empty());
        assert!(!checked.is_clean(), "{strength:?}");
    }
}

fn selection() -> Selection {
    Selection::new(vec!["src/**".to_owned()], Vec::new()).unwrap()
}

/// Every name of the listing, `a.rs` and `b.rs`.
fn all() -> NameListing {
    NameListing::All(BTreeSet::from([aname("a.rs"), aname("b.rs")]))
}

/// The fake's books with the spec's `tests` (to the space `file`) covering as `cover`
/// says, a document that links `a.rs`, and these listings for the space.
fn app_listing(cover: CoverDecl, listing: NameListing) -> ShelfApp<FakeShelf> {
    let mut covering = decls();
    link_of(&mut covering, "tests").cover = Some(cover);
    let fake = FakeShelf::new().with_files(vec![sp_tested(3, "cache", &[], &["a.rs"])]);
    *fake.decls.lock().unwrap() = covering;
    fake.list_names(&file_space(), listing);
    ShelfApp::new(fake)
}

fn link_of<'d>(decls: &'d mut [BookSchemaDecl], name: &str) -> &'d mut LinkEntryDecl {
    decls
        .iter_mut()
        .find(|b| b.name == "spec")
        .and_then(|b| b.links.iter_mut().find(|l| l.name == name))
        .expect("the fake declares it")
}

fn check(app: &ShelfApp<FakeShelf>) -> BooksCheck {
    block_on(app.books_check()).unwrap()
}

fn parts(check: &BooksCheck) -> (&ArtifactCoverLists, &CoverAssessment) {
    match &check.declaration {
        DeclarationCheck::Checked {
            artifacts, cover, ..
        } => (artifacts, cover),
        DeclarationCheck::SchemaInvalid(problems) => {
            panic!("the declaration is sound: {problems:?}")
        }
    }
}

#[test]
fn a_name_the_listing_has_and_no_document_reaches_is_a_gap_and_an_error_one_fails_the_check() {
    let app = app_listing(table(None), all());
    let checked = check(&app);
    let (lists, cover) = parts(&checked);
    assert!(!checked.is_clean());
    assert_eq!(lists.uncovered.len(), 1, "{lists:?}");
    assert_eq!(lists.uncovered[0].artifact().name(), &aname("b.rs"));
    assert_eq!(lists.uncovered[0].severity(), CoverSeverity::Error);
    assert_eq!(cover.links().len(), 1);
    assert_eq!(cover.links()[0].completeness(), &Completeness::All);
    assert_eq!(
        names_of(&cover.links()[0]),
        [
            (aname("a.rs"), NameCover::Reached),
            (aname("b.rs"), NameCover::Gap)
        ]
    );

    let warned = check(&app_listing(table(Some("warn")), all()));
    assert!(warned.is_clean(), "{warned:?}");
    assert_eq!(
        parts(&warned).0.uncovered[0].severity(),
        CoverSeverity::Warn
    );
}

#[test]
fn a_cover_that_is_all_reached_is_clean() {
    let app = app_listing(
        table(None),
        NameListing::All(BTreeSet::from([aname("a.rs")])),
    );
    let checked = check(&app);
    assert!(checked.is_clean(), "{checked:?}");
}

#[test]
fn a_listing_that_is_not_the_whole_fails_an_error_cover_and_not_a_warn_one() {
    let why = reason("cut at 1");
    for listing in [
        NameListing::Some {
            found: BTreeSet::from([aname("a.rs")]),
            why: why.clone(),
        },
        NameListing::CannotList(why.clone()),
    ] {
        let failing = check(&app_listing(table(None), listing.clone()));
        assert!(!failing.is_clean(), "{listing:?}");
        let (lists, cover) = parts(&failing);
        // No gap is told of a listing that proves none, and the link says why.
        assert!(lists.uncovered.is_empty(), "{lists:?}");
        assert!(!cover.links()[0].completeness().is_all());
        assert_eq!(cover.links()[0].assessed(), &Assessed::NotWhole);

        let warned = check(&app_listing(table(Some("warn")), listing.clone()));
        assert!(warned.is_clean(), "{listing:?}");
    }
}

#[test]
fn a_selection_that_takes_nothing_fails_an_error_cover_and_is_told_by_a_warn_one() {
    let empty = NameListing::All(BTreeSet::new());
    let failing = check(&app_listing(table(None), empty.clone()));
    assert!(!failing.is_clean());
    assert_eq!(parts(&failing).1.nothing_selected().count(), 1);

    let warned = check(&app_listing(table(Some("warn")), empty));
    assert!(warned.is_clean());
    assert_eq!(parts(&warned).1.nothing_selected().count(), 1);
}

#[test]
fn the_problem_of_a_link_is_unsound_first_then_not_whole_then_a_selection_of_nothing() {
    // A part in another space than the link of parts: unsound, though not whole too.
    let unsound = check(&app_parts(
        None,
        true,
        &[("tests", &["a.rs", "b.rs", "c.rs"])],
        in_parts(&other_space()),
    ));
    assert_eq!(cases(&unsound).problem(), Some(LinkProblem::Unsound));
    let not_whole = check(&app_parts(
        None,
        false,
        &[("tests", &["a.rs", "b.rs"])],
        in_parts(&file_space()),
    ));
    assert_eq!(cases(&not_whole).problem(), Some(LinkProblem::NotWhole));
    // Whole, and the selection takes nothing; whole, and it takes names.
    let nothing = check(&app_listing(table(None), NameListing::All(BTreeSet::new())));
    assert_eq!(
        parts(&nothing).1.links()[0].problem(),
        Some(LinkProblem::SelectsNothing)
    );
    let taking = check(&app_listing(table(None), all()));
    assert_eq!(parts(&taking).1.links()[0].problem(), None);
}

#[test]
fn two_links_with_one_selection_share_one_listing_and_both_show_the_same_completeness() {
    let mut covering = decls();
    // Another link to the same space with the same selection, of another strength.
    let mut twin = link_of(&mut covering, "tests").clone();
    twin.name = "more".to_owned();
    link_of(&mut covering, "tests").cover = Some(table(None));
    twin.cover = Some(table(Some("warn")));
    covering
        .iter_mut()
        .find(|b| b.name == "spec")
        .unwrap()
        .links
        .push(twin);
    let fake = FakeShelf::new().with_files(vec![sp_tested(3, "cache", &[], &["a.rs"])]);
    *fake.decls.lock().unwrap() = covering;
    fake.list_names(
        &file_space(),
        NameListing::Some {
            found: BTreeSet::from([aname("a.rs")]),
            why: reason("cut at 1"),
        },
    );
    let app = ShelfApp::new(fake);
    let checked = check(&app);
    let (_, cover) = parts(&checked);
    assert_eq!(cover.links().len(), 2);
    assert_eq!(
        cover.links()[0].completeness(),
        cover.links()[1].completeness()
    );
    assert!(matches!(
        cover.links()[0].completeness(),
        Completeness::Partial(_)
    ));
    // One ask of the adapter, whatever the number of links that declare it.
    assert_eq!(app.ports().listed(), [(file_space(), selection())]);
    // The two links differ only in strength: the `error` one fails the check.
    assert!(!checked.is_clean());
}

#[test]
fn a_check_that_declares_no_cover_over_artifacts_asks_no_listing() {
    let fake = FakeShelf::new().with_files(vec![sp_tested(3, "cache", &[], &["a.rs"])]);
    fake.list_names(&file_space(), all());
    let app = ShelfApp::new(fake);
    assert!(check(&app).is_clean());
    assert!(app.ports().listed().is_empty());
}

#[test]
fn cover_tells_each_link_with_its_names_and_how_each_stands() {
    let app = app_listing(table(None), all());
    let before = block_on(app.cover(None)).unwrap();
    let CoverReport::Covered { links, lists, .. } = before else {
        panic!("the declaration is sound");
    };
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].book().as_str(), "spec");
    assert_eq!(links[0].link().as_str(), "tests");
    assert_eq!(links[0].selection(), &selection());
    assert_eq!(
        names_of(&links[0]),
        [
            (aname("a.rs"), NameCover::Reached),
            (aname("b.rs"), NameCover::Gap)
        ]
    );
    assert_eq!(lists.uncovered.len(), 1);
    assert_eq!(lists.uncovered[0].artifact().name(), &aname("b.rs"));

    // The link asked for by name is answered the same.
    let asked = block_on(app.cover(Some(CoverLinkAsk {
        book: BookName::new("spec").unwrap(),
        link: EntryName::new("tests").unwrap(),
    })))
    .unwrap();
    let CoverReport::Covered {
        links: asked_links,
        lists: asked_lists,
        ..
    } = asked
    else {
        panic!("the declaration is sound");
    };
    assert_eq!(asked_links, links);
    assert_eq!(asked_lists, lists);
    assert!(!check(&app).is_clean());
}

/// A record of the kind exempt, as a release before 0.6.0 wrote it, of `subject`
/// from the spec's link `link`.
fn exemption_of(n: u128, subject: ArtifactKey, link: &str) -> Record {
    Record::Exempt(Exempt::new(
        JudgementId::new(eid(n)),
        ExemptOf::of_artifact(
            subject,
            BookName::new("spec").unwrap(),
            EntryName::new(link).unwrap(),
        ),
        Attribution::one(Actor::new("alice").unwrap()),
        JudgedAt::new(50),
        reason("kept on purpose"),
    ))
}

#[test]
fn an_exemption_record_of_a_name_or_a_part_leaves_its_gap() {
    // A name: `b.rs`, which no document reaches through `tests`.
    let app = app_listing(table(None), all());
    let without = check(&app);
    app.ports().records.lock().unwrap().push(exemption_of(
        2001,
        artifact(&file_space(), "b.rs"),
        "tests",
    ));
    let with = check(&app);
    assert_eq!(with, without);
    let (lists, cover) = parts(&with);
    assert_eq!(
        names_of(&cover.links()[0]),
        [
            (aname("a.rs"), NameCover::Reached),
            (aname("b.rs"), NameCover::Gap)
        ]
    );
    assert_eq!(lists.uncovered.len(), 1);
    assert!(!with.is_clean());

    // A part: `b.rs` and `c.rs`, which no document reaches through the link of parts.
    let app = app_parts(
        None,
        true,
        &[("tests", &["a.rs"]), ("cases", &["src/z.rs::t"])],
        in_parts(&file_space()),
    );
    let without = check(&app);
    app.ports().records.lock().unwrap().extend([
        exemption_of(2002, artifact(&file_space(), "b.rs"), "cases"),
        exemption_of(2003, artifact(&file_space(), "c.rs"), "cases"),
    ]);
    let with = check(&app);
    assert_eq!(with, without);
    assert_eq!(
        parts_of(cases(&with)),
        [
            ("a.rs", PartCover::Reached),
            ("b.rs", PartCover::Gap),
            ("c.rs", PartCover::Gap),
        ]
    );
    let told: Vec<&str> = parts(&with)
        .0
        .uncovered
        .iter()
        .map(|u| u.artifact().name().as_str())
        .collect();
    assert_eq!(told, ["b.rs", "c.rs"]);
    assert!(!with.is_clean());

    // `cover` reads them as nothing too.
    let CoverReport::Covered { lists, .. } = block_on(app.cover(None)).unwrap() else {
        panic!("the declaration is sound");
    };
    assert_eq!(lists.uncovered.len(), 2);
    // Nothing was written.
    assert_eq!(app.ports().append_count(), 0);
}

#[test]
fn cover_of_a_link_that_covers_no_artifacts_is_a_request_error() {
    let app = app_listing(table(None), all());
    for (book, link) in [
        ("spec", "grounds"),
        ("spec", "nowhere"),
        ("finding", "base"),
    ] {
        let error = block_on(app.cover(Some(CoverLinkAsk {
            book: BookName::new(book).unwrap(),
            link: EntryName::new(link).unwrap(),
        })))
        .unwrap_err();
        assert!(
            matches!(error, ShelfError::NotACoverLink { .. }),
            "{error:?}"
        );
        assert_eq!(error.class(), ErrorClass::Request);
    }
}

#[test]
fn a_selection_that_its_space_does_not_list_is_a_problem_of_the_declaration() {
    // The fake lists nothing for `other`: a cover over it is refused by `declared`.
    let mut covering = decls();
    let link = link_of(&mut covering, "tests");
    link.space = Some("other".to_owned());
    link.cover = Some(table(None));
    let fake = FakeShelf::new();
    *fake.decls.lock().unwrap() = covering;
    let app = ShelfApp::new(fake);
    let DeclarationCheck::SchemaInvalid(problems) = check(&app).declaration else {
        panic!("the space lists nothing");
    };
    assert!(
        problems.iter().any(
            |p| matches!(p, SchemaProblem::SpaceCannotList { space, .. } if *space == other_space())
        ),
        "{problems:?}"
    );
}

/// The declaration of the fake's books, one link to the space `file` that covers and
/// another that covers the same selection, and the second a book's second link by
/// the preset of the fake (`file`), which names the space: both are asked about once.
fn declared_with_covers() -> ShelfDecl {
    let mut covering = decls();
    link_of(&mut covering, "tests").cover = Some(table(None));
    let spec = covering.iter_mut().find(|b| b.name == "spec").unwrap();
    spec.links.push(LinkEntryDecl {
        name: "more".to_owned(),
        target: LinkTargetDecl::Artifact,
        cardinality: Cardinality::Many,
        propagation: Propagation::Informs,
        space: Some("file".to_owned()),
        compare: None,
        cover: Some(table(Some("warn"))),
    });
    ShelfDecl::of_books(covering)
}

#[test]
fn declared_schema_leaves_no_selection_unasked_and_asks_none_the_schema_does_not_read() {
    let fake = FakeShelf::new();
    fake.list_names(&file_space(), all());
    let decl = declared_with_covers();
    let asks = Schema::selection_asks(&decl, &fake.spaces(), &fake.presets());
    let schema = declared_schema(decl, &fake)
        .unwrap()
        .unwrap_or_else(|problems| panic!("a question left unanswered: {problems:?}"));
    // What the schema reads of the covers is exactly what was asked, once each.
    assert_eq!(asks, schema.cover_selections());
    assert_eq!(asks, BTreeSet::from([(file_space(), selection())]));
}

#[test]
fn a_declaration_whose_space_lists_nothing_is_refused_by_declared_schema_for_init_too() {
    let fake = FakeShelf::new();
    let decl = declared_with_covers();
    // The fake lists nothing for `file` here: every selection is answered "cannot
    // list", so the cover is refused and nothing is written.
    let refused = declared_schema(decl.clone(), &fake).unwrap().unwrap_err();
    assert!(
        refused
            .iter()
            .all(|p| matches!(p, SchemaProblem::SpaceCannotList { .. })),
        "{refused:?}"
    );
    fake.read_text_as("the declaration", decl);
    let mut app = ShelfApp::new(fake);
    let error = block_on(app.init(super::InitRequest {
        declaration: super::DeclarationText::new("the declaration"),
        files: Vec::new(),
        docs: Vec::new(),
    }))
    .unwrap_err();
    assert!(matches!(error, ShelfError::Schema(_)), "{error:?}");
    assert_eq!(app.ports().declaration_file(), None);
}
