//! Tests of the signs `doctor` tells, on small shelves of the fixtures' books with a
//! link `cases` of the spec to the space `other` (the space that lists names in a
//! file, as `rust-test` does), and on ledgers of approvals made again.

use std::collections::BTreeSet;

use crate::domain::actor::Attribution;
use crate::domain::nonempty::{NonBlank, NonEmptySet, NonEmptyVec};
use crate::domain::shelf::artifact::{
    ArtifactHash, ArtifactKey, ArtifactReading, ArtifactReadings, ListingPart, NameListing,
    PartRead, Selection, SelectionCheck, SelectionChecks, Space, Unseen,
};
use crate::domain::shelf::build::DocReading;
use crate::domain::shelf::fixtures_tests::{
    actor, by, decls, docid, file_artifact, file_space, jid, list, name, reading, shelf_reading,
    spaces, text,
};
use crate::domain::shelf::ledger::{
    Admit, Decision, JudgedAt, Ledger, Moved, MovedOf, PinnedNames, Record, SameMeaning,
    SameMeaningOf, frame_approve,
};
use crate::domain::shelf::schema::{
    BookSchemaDecl, BuiltinPresets, CoverDecl, EntryName, LinkEntryDecl, PartsDecl, Schema,
    ShelfDecl,
};

use super::*;

fn other() -> Space {
    Space::new("other").unwrap()
}

fn why(text: &str) -> NonBlank {
    NonBlank::new(text).unwrap()
}

/// A part read with `names` found in it, beside something that may make names it
/// does not see.
fn found(names: &[&str]) -> PartRead {
    PartRead::Found {
        names: names.iter().map(|n| name(n)).collect(),
        unseen: NonEmptySet::new(Unseen::Names, []),
    }
}

/// The fixtures' books with a link `cases` of the spec to the space `other` that
/// depends on what it names; with a cover of `src/**` taking each part whole through
/// `tests` when `parts`.
fn decls_with_cases(parts: bool) -> Vec<BookSchemaDecl> {
    let mut decls = decls();
    let spec = decls.iter_mut().find(|b| b.name == "spec").unwrap();
    let tests = spec.links.iter().find(|l| l.name == "tests").unwrap();
    let cases = LinkEntryDecl {
        name: "cases".to_owned(),
        space: Some("other".to_owned()),
        cover: parts.then(|| CoverDecl::Table {
            strength: Some("warn".to_owned()),
            include: vec!["src/**".to_owned()],
            exclude: Vec::new(),
            parts: Some(PartsDecl {
                whole: "tests".to_owned(),
                strength: None,
            }),
            where_: Vec::new(),
        }),
        ..tests.clone()
    };
    spec.links.push(cases);
    decls
}

/// The schema of [`decls_with_cases`].
fn schema_with_cases(parts: bool) -> Schema {
    let src = Selection::new(vec!["src/**".to_owned()], Vec::new()).unwrap();
    let checks = SelectionChecks::from([((other(), src), SelectionCheck::Ok)]);
    Schema::declared(
        ShelfDecl::of_books(decls_with_cases(parts)),
        &BuiltinPresets::new(),
        &spaces(),
        &checks,
        &Default::default(),
    )
    .unwrap()
}

/// A spec `SP-<n>` with identity `n`, naming `tests` (files) and `cases` (names of
/// `other`).
fn spec(n: u128, tests: &[&str], cases: &[&str]) -> DocReading {
    let mut extra = vec![("title", text("spec"))];
    if !tests.is_empty() {
        extra.push(("tests", list(tests)));
    }
    if !cases.is_empty() {
        extra.push(("cases", list(cases)));
    }
    reading(&format!("specs/sp-{n}.md"), n, &format!("SP-{n}"), &extra)
}

/// A shelf of `schema` with these specs, `t.rs` holding `bytes`.
fn shelf_of(schema: &Schema, specs: Vec<DocReading>, bytes: &[u8]) -> Shelf {
    shelf_reading(schema, specs, &[("t.rs", bytes)])
}

/// What `other` listed of each file.
fn listed(answers: Vec<(&str, FileListing)>) -> FileListings {
    let mut listings = FileListings::new();
    for (file, listing) in answers {
        listings.insert(file_artifact(file), other(), listing);
    }
    listings
}

fn all(names: &[&str]) -> FileListing {
    FileListing::Listed(NameListing::All(names.iter().map(|n| name(n)).collect()))
}

/// [`super::findings`] when no cover takes any part whole: the tests that are not about
/// the parts of a cover read the findings with this.
fn findings(shelf: &Shelf, ledger: &Ledger, absent: &GoneNames, listed: &FileListings) -> Findings {
    super::findings(shelf, ledger, absent, listed, &PartsTaken::new())
}

fn no_ledger() -> Ledger {
    Ledger::build(Vec::new(), &Admit::unruled())
}

fn unruled(records: Vec<Record>) -> Ledger {
    Ledger::build(records, &Admit::unruled())
}

/// An approval of `subject` the frame of `shelf` allows, by the fixtures' actor.
fn approval(shelf: &Shelf, subject: u128, judgement: u128, at: i64) -> Record {
    let frame = frame_approve(shelf, &no_ledger(), docid(subject)).unwrap();
    Record::Decision(
        Decision::approve(
            jid(judgement),
            frame,
            None,
            None,
            Attribution::one(actor()),
            JudgedAt::new(at),
            None,
        )
        .unwrap(),
    )
}

fn whole(doc: u128, file: &str, listing: WholeListing, again: usize) -> Finding {
    Finding::WholeFiles {
        doc: docid(doc),
        link: EntryName::new("tests").unwrap(),
        file: file_artifact(file),
        space: other(),
        listing,
        again,
    }
}

#[test]
fn a_file_named_whole_whose_names_another_space_lists_and_none_named_is_told() {
    let schema = schema_with_cases(false);
    let shelf = shelf_of(&schema, vec![spec(1, &["t.rs"], &[])], b"one");
    let found = findings(
        &shelf,
        &no_ledger(),
        &GoneNames::default(),
        &listed(vec![("t.rs", all(&["t.rs::one"]))]),
    );
    assert_eq!(found.findings, [whole(1, "t.rs", WholeListing::All, 0)]);
    assert!(found.not_asked_spaces.is_empty());

    // A listing cut at a bound, or in parts the file is not one of, lists at least
    // those names.
    let cut = FileListing::Listed(NameListing::Some {
        found: BTreeSet::from([name("t.rs::one")]),
        why: why("a bound"),
    });
    let found = findings(
        &shelf,
        &no_ledger(),
        &GoneNames::default(),
        &listed(vec![("t.rs", cut)]),
    );
    assert_eq!(
        found.findings,
        [whole(
            1,
            "t.rs",
            WholeListing::AtLeast {
                why: why("a bound")
            },
            0
        )]
    );
    let in_parts = FileListing::Listed(NameListing::Parted {
        found: BTreeSet::from([name("t.rs::one")]),
        parts: NonEmptyVec::new(
            ListingPart::new(file_artifact("u.rs"), why("a macro"), PartRead::Unread),
            Vec::new(),
        ),
    });
    let found = findings(
        &shelf,
        &no_ledger(),
        &GoneNames::default(),
        &listed(vec![("t.rs", in_parts)]),
    );
    assert_eq!(
        found.findings,
        [whole(
            1,
            "t.rs",
            WholeListing::AtLeast {
                why: why("a macro")
            },
            0
        )]
    );
}

#[test]
fn a_file_one_of_whose_names_is_named_or_in_which_nothing_is_listed_is_not_told() {
    let schema = schema_with_cases(false);
    let shelf = shelf_of(&schema, vec![spec(1, &["t.rs"], &["t.rs::one"])], b"one");
    let found = findings(
        &shelf,
        &no_ledger(),
        &GoneNames::default(),
        &listed(vec![("t.rs", all(&["t.rs::one", "t.rs::two"]))]),
    );
    assert_eq!(found.findings, []);

    let shelf = shelf_of(&schema, vec![spec(1, &["t.rs"], &[])], b"one");
    let found = findings(
        &shelf,
        &no_ledger(),
        &GoneNames::default(),
        &listed(vec![("t.rs", all(&[]))]),
    );
    assert_eq!(found.findings, []);
}

/// What `findings` tells of t.rs, named whole by SP-1 alone, when `other` listed it as
/// `listing`.
fn told_of(listing: NameListing) -> Vec<Finding> {
    let shelf = shelf_of(
        &schema_with_cases(false),
        vec![spec(1, &["t.rs"], &[])],
        b"one",
    );
    findings(
        &shelf,
        &no_ledger(),
        &GoneNames::default(),
        &listed(vec![("t.rs", FileListing::Listed(listing))]),
    )
    .findings
}

fn unlisted(why_text: &str) -> Finding {
    Finding::Unlisted {
        file: file_artifact("t.rs"),
        space: other(),
        why: why(why_text),
    }
}

#[test]
fn a_listing_less_than_the_whole_that_found_no_name_is_unlisted_never_a_file_with_no_name() {
    // Cut at a bound before any name: others may be there.
    assert_eq!(
        told_of(NameListing::Some {
            found: BTreeSet::new(),
            why: why("stopped at 10 names"),
        }),
        [unlisted(
            "the listing was cut and found no name: stopped at 10 names"
        )]
    );
    // In parts, and the part read has no name in it: the adapter does not see all.
    let part = |read| NameListing::Parted {
        found: BTreeSet::new(),
        parts: NonEmptyVec::new(
            ListingPart::new(file_artifact("t.rs"), why("a macro"), read),
            Vec::new(),
        ),
    };
    assert_eq!(
        told_of(part(found(&[]))),
        [unlisted(
            "the listing is in parts and found no name: a macro"
        )]
    );
    // The part that is the file could not be read at all, whatever else was found.
    let found_elsewhere = NameListing::Parted {
        found: BTreeSet::from([name("t.rs::one")]),
        parts: NonEmptyVec::new(
            ListingPart::new(file_artifact("t.rs"), why("a macro"), PartRead::Unread),
            Vec::new(),
        ),
    };
    assert_eq!(
        told_of(found_elsewhere),
        [unlisted("the file could not be read: a macro")]
    );
    assert_eq!(
        told_of(part(PartRead::Unread)),
        [unlisted("the file could not be read: a macro")]
    );
    // Only the whole listing with no name is a file with no name in it.
    assert_eq!(told_of(NameListing::All(BTreeSet::new())), []);
}

#[test]
fn a_space_told_not_asked_keeps_nothing_it_listed_before() {
    let shelf = shelf_of(
        &schema_with_cases(false),
        vec![spec(1, &["t.rs", "u.rs"], &[])],
        b"one",
    );
    let mut listings = listed(vec![("t.rs", all(&["t.rs::one"]))]);
    // The space turns out to read no selection of the second file; what it said of the
    // first, and what it might still say, is dropped.
    listings.not_asked(other());
    listings.insert(file_artifact("u.rs"), other(), all(&["u.rs::one"]));
    let found = findings(&shelf, &no_ledger(), &GoneNames::default(), &listings);
    assert_eq!(found.findings, []);
    assert_eq!(found.not_asked_spaces, [other()]);
}

#[test]
fn a_part_taken_whole_through_the_link_that_names_it_is_not_told() {
    let part_of_t = || {
        FileListing::Listed(NameListing::Parted {
            found: BTreeSet::new(),
            parts: NonEmptyVec::new(
                ListingPart::new(file_artifact("t.rs"), why("a macro"), found(&["t.rs::one"])),
                Vec::new(),
            ),
        })
    };
    let at_least = || {
        [whole(
            1,
            "t.rs",
            WholeListing::AtLeast {
                why: why("a macro"),
            },
            0,
        )]
    };
    let tell = |schema: &Schema, taken: &PartsTaken| {
        let shelf = shelf_of(schema, vec![spec(1, &["t.rs"], &[])], b"one");
        super::findings(
            &shelf,
            &no_ledger(),
            &GoneNames::default(),
            &listed(vec![("t.rs", part_of_t())]),
            taken,
        )
        .findings
    };
    let taking = |whole_link: &str, file: &str| {
        let mut taken = PartsTaken::new();
        taken.insert(
            BookName::new("spec").unwrap(),
            other(),
            EntryName::new(whole_link).unwrap(),
            file_artifact(file),
        );
        taken
    };

    // The cover of `cases` takes each part whole through `tests`, which names t.rs, and
    // its own listing has t.rs among its parts (it is in its selection).
    assert_eq!(tell(&schema_with_cases(true), &taking("tests", "t.rs")), []);

    // A cover is declared, but its selection does not take t.rs: t.rs is no part of its
    // listing, so nothing takes it whole, and it is told.
    assert_eq!(
        tell(&schema_with_cases(true), &PartsTaken::new()),
        at_least()
    );
    assert_eq!(
        tell(&schema_with_cases(true), &taking("tests", "u.rs")),
        at_least()
    );

    // A part taken whole through another link than the one that names t.rs, or by a
    // cover of another book, does not take this document's t.rs whole.
    assert_eq!(
        tell(&schema_with_cases(true), &taking("others", "t.rs")),
        at_least()
    );
    let mut other_book = PartsTaken::new();
    other_book.insert(
        BookName::new("design").unwrap(),
        other(),
        EntryName::new("tests").unwrap(),
        file_artifact("t.rs"),
    );
    assert_eq!(tell(&schema_with_cases(true), &other_book), at_least());

    // With no cover at all, the names read in the part are names listed, at least.
    assert_eq!(
        tell(&schema_with_cases(false), &PartsTaken::new()),
        at_least()
    );
}

#[test]
fn a_part_no_name_can_be_told_of_is_unlisted_unless_a_cover_takes_it_whole() {
    let part = |read| {
        FileListing::Listed(NameListing::Parted {
            found: BTreeSet::new(),
            parts: NonEmptyVec::new(
                ListingPart::new(file_artifact("t.rs"), why("a macro"), read),
                Vec::new(),
            ),
        })
    };
    let tell = |listing: FileListing, taken: &PartsTaken| {
        let shelf = shelf_of(
            &schema_with_cases(true),
            vec![spec(1, &["t.rs"], &[])],
            b"one",
        );
        super::findings(
            &shelf,
            &no_ledger(),
            &GoneNames::default(),
            &listed(vec![("t.rs", listing)]),
            taken,
        )
        .findings
    };
    let mut taken = PartsTaken::new();
    taken.insert(
        BookName::new("spec").unwrap(),
        other(),
        EntryName::new("tests").unwrap(),
        file_artifact("t.rs"),
    );

    // No cover reads t.rs: told. One does, whether or not the part could be read: the
    // cover reads it by the name of the file, and it is not told.
    for read in [found(&[]), PartRead::Unread] {
        assert_eq!(
            tell(part(read.clone()), &PartsTaken::new()).len(),
            1,
            "{read:?}"
        );
        assert_eq!(tell(part(read.clone()), &taken), [], "{read:?}");
    }

    // A cover that takes some other file whole is nothing to t.rs, and what is not a
    // part (a listing cut short with no name) is told whatever a cover takes.
    let mut elsewhere = PartsTaken::new();
    elsewhere.insert(
        BookName::new("spec").unwrap(),
        other(),
        EntryName::new("tests").unwrap(),
        file_artifact("u.rs"),
    );
    assert_eq!(tell(part(found(&[])), &elsewhere).len(), 1);
    let cut = FileListing::Listed(NameListing::Some {
        found: BTreeSet::new(),
        why: why("stopped"),
    });
    assert_eq!(tell(cut, &taken).len(), 1);
}

#[test]
fn a_listing_that_cannot_be_made_is_unlisted_and_a_space_that_reads_no_selection_is_not_asked() {
    let schema = schema_with_cases(false);
    let shelf = shelf_of(&schema, vec![spec(1, &["t.rs"], &[])], b"one");
    let mut listings = listed(vec![
        (
            "t.rs",
            FileListing::Listed(NameListing::CannotList(why("no tree here"))),
        ),
        ("u.rs", FileListing::NotASelection(why("no pattern"))),
    ]);
    listings.not_asked(Space::new("quiet").unwrap());
    let found = findings(&shelf, &no_ledger(), &GoneNames::default(), &listings);
    assert_eq!(
        found.findings,
        [Finding::Unlisted {
            file: file_artifact("t.rs"),
            space: other(),
            why: why("no tree here"),
        }]
    );
    assert_eq!(found.not_asked_spaces, [Space::new("quiet").unwrap()]);
}

#[test]
fn the_files_asked_are_those_a_depends_link_to_the_files_names_put_to_every_other_space() {
    let schema = schema_with_cases(false);
    let shelf = shelf_of(
        &schema,
        vec![spec(1, &["t.rs"], &["x"]), spec(2, &["t.rs", "u.rs"], &[])],
        b"one",
    );
    let asks = ListingAsks::of(&shelf, spaces().offered());
    let files: Vec<(&ArtifactKey, &Selection)> = asks.files().collect();
    assert_eq!(
        files.iter().map(|(f, _)| (*f).clone()).collect::<Vec<_>>(),
        [file_artifact("t.rs"), file_artifact("u.rs")]
    );
    assert_eq!(files[0].1.include(), ["t.rs"]);
    assert_eq!(asks.spaces(), [other()]);
}

/// The shelf of SP-2 testing t.rs whole (and SP-3 too, when `shared`), with t.rs
/// holding `bytes`.
fn tested(bytes: &[u8], shared: bool) -> Shelf {
    let mut specs = vec![spec(2, &["t.rs"], &[])];
    if shared {
        specs.push(spec(3, &["t.rs"], &[]));
    }
    shelf_of(&schema_with_cases(false), specs, bytes)
}

/// SP-2 approved three times, t.rs edited between each: two approvals made again,
/// each with t.rs as its origin.
fn made_again(shared: bool) -> (Vec<Record>, Shelf) {
    let records = vec![
        approval(&tested(b"one", shared), 2, 101, 10),
        approval(&tested(b"two", shared), 2, 102, 20),
        approval(&tested(b"three", shared), 2, 103, 30),
    ];
    (records, tested(b"three", shared))
}

fn same_about(judgement: u128, file: &str, at: i64) -> Record {
    Record::SameMeaning(
        SameMeaning::new(
            jid(judgement),
            SameMeaningOf::Artifact {
                artifact: file_artifact(file),
                from: NonEmptySet::from_set(BTreeSet::from([ArtifactHash::of_content(b"one")]))
                    .unwrap(),
                to: ArtifactHash::of_content(b"two"),
            },
            by(),
            JudgedAt::new(at),
            why("the same"),
        )
        .unwrap(),
    )
}

#[test]
fn an_origin_made_again_with_no_declaration_is_told_and_one_declaration_quiets_it() {
    let (records, shelf) = made_again(false);
    let ledger = unruled(records.clone());
    let found = findings(&shelf, &ledger, &GoneNames::default(), &FileListings::new());
    assert_eq!(
        found.findings,
        [Finding::AgainUndeclared {
            origin: Origin::Artifact(file_artifact("t.rs")),
            count: AGAIN_AT_LEAST,
        }]
    );
    // The count of a file named whole is told on its finding as well.
    let found = findings(
        &shelf,
        &ledger,
        &GoneNames::default(),
        &listed(vec![("t.rs", all(&["t.rs::one"]))]),
    );
    assert_eq!(found.findings[0], whole(2, "t.rs", WholeListing::All, 2));

    let mut declared = records;
    declared.push(same_about(201, "t.rs", 15));
    let found = findings(
        &shelf,
        &unruled(declared),
        &GoneNames::default(),
        &FileListings::new(),
    );
    assert_eq!(found.findings, []);
}

#[test]
fn a_declaration_names_an_artifact_by_the_name_it_is_read_as_now() {
    let tester = Attribution::one(actor());
    let moved = |judgement: u128, from: &str, to: &str, at: i64| {
        Record::Moved(Moved::new(
            jid(judgement),
            MovedOf::new(file_space(), name(from), name(to)).unwrap(),
            tester.clone(),
            JudgedAt::new(at),
            why("renamed"),
        ))
    };
    // A declaration about t.rs at 15, t.rs moved to u.rs at 25, and another about
    // t.rs at 40, after the move: the first and the move name u.rs now, the last
    // names t.rs.
    let ledger = unruled(vec![
        same_about(201, "t.rs", 15),
        moved(202, "t.rs", "u.rs", 25),
        same_about(203, "t.rs", 40),
    ]);
    assert_eq!(
        ledger.declarations_naming_artifact(&file_artifact("u.rs")),
        [jid(201), jid(202)]
    );
    assert_eq!(
        ledger.declarations_naming_artifact(&file_artifact("t.rs")),
        [jid(203)]
    );
    assert_eq!(ledger.declarations_naming_doc(docid(2)), []);
}

#[test]
fn an_artifact_several_documents_stand_on_that_changed_under_approvals_made_again_is_told() {
    let (records, shelf) = made_again(true);
    let mut declared = records;
    declared.push(same_about(201, "t.rs", 15));
    let found = findings(
        &shelf,
        &unruled(declared),
        &GoneNames::default(),
        &FileListings::new(),
    );
    assert_eq!(
        found.findings,
        [Finding::SharedArtifact {
            artifact: file_artifact("t.rs"),
            documents: BTreeSet::from([docid(2), docid(3)]),
            again: 2,
        }]
    );
}

#[test]
fn a_pinned_name_with_nothing_behind_it_now_is_told_with_the_documents_that_pin_it() {
    let shelf = tested(b"one", false);
    let ledger = unruled(vec![approval(&shelf, 2, 101, 10)]);
    let readings: ArtifactReadings = [(file_space(), name("t.rs"), ArtifactReading::absent())]
        .into_iter()
        .collect();
    let gone = PinnedNames::of(&ledger).gone(&readings);
    let found = findings(&shelf, &ledger, &gone, &FileListings::new());
    assert_eq!(
        found.findings,
        [Finding::Absent {
            name: file_artifact("t.rs"),
            documents: BTreeSet::from([docid(2)]),
        }]
    );
}

/// SP-2 naming a.rs, b.rs, c.rs and d.rs whole, SP-3 naming b.rs, c.rs and d.rs, and
/// SP-4 naming c.rs; the files hold what step `step` of the edits made them: a.rs,
/// b.rs and d.rs change at every step, c.rs at the first two only.
fn stepped(step: usize) -> Shelf {
    let changing = |file: &str| format!("{file}{step}").into_bytes();
    let c = format!("c{}", step.min(2)).into_bytes();
    let (a, b, d) = (changing("a"), changing("b"), changing("d"));
    shelf_reading(
        &schema_with_cases(false),
        vec![
            spec(2, &["a.rs", "b.rs", "c.rs", "d.rs"], &[]),
            spec(3, &["b.rs", "c.rs", "d.rs"], &[]),
            spec(4, &["c.rs"], &[]),
        ],
        &[
            ("a.rs", a.as_slice()),
            ("b.rs", b.as_slice()),
            ("c.rs", c.as_slice()),
            ("d.rs", d.as_slice()),
        ],
    )
}

#[test]
fn each_kind_is_told_the_costliest_first_and_a_tie_by_its_key() {
    // SP-2 approved at four steps: a.rs, b.rs and d.rs changed under three approvals
    // made again (a tie, told by name), c.rs under two.
    let ledger = unruled(
        (0..4)
            .map(|step| {
                approval(
                    &stepped(step),
                    2,
                    101 + step as u128,
                    10 * (step as i64 + 1),
                )
            })
            .collect(),
    );
    let shelf = stepped(3);
    let files = ["a.rs", "b.rs", "c.rs", "d.rs"];
    let listings = listed(
        files
            .iter()
            .map(|file| {
                let listed_name = format!("{file}::x");
                (*file, all(&[listed_name.as_str()]))
            })
            .collect(),
    );
    // d.rs and a.rs are gone, put in the opposite order to the one they are told in.
    let readings: ArtifactReadings = ["d.rs", "a.rs"]
        .into_iter()
        .map(|gone| (file_space(), name(gone), ArtifactReading::absent()))
        .collect();
    let gone = PinnedNames::of(&ledger).gone(&readings);

    let found = findings(&shelf, &ledger, &gone, &listings);

    let kind_of = |finding: &Finding| match finding {
        Finding::WholeFiles { .. } => "whole",
        Finding::Unlisted { .. } => "unlisted",
        Finding::AgainUndeclared { .. } => "again",
        Finding::SharedArtifact { .. } => "shared",
        Finding::Absent { .. } => "absent",
        Finding::LeftBehind { .. } => "left_behind",
        Finding::DeepChain { .. } => "deep_chain",
        Finding::Wide { .. } => "wide",
        Finding::OldTop { .. } => "old_top",
    };
    let of_kind = |kind: &str| -> Vec<&Finding> {
        found
            .findings
            .iter()
            .filter(|finding| kind_of(finding) == kind)
            .collect()
    };
    // One kind after another, in the order of the page.
    let kinds: Vec<&str> = found.findings.iter().map(kind_of).collect();
    let mut by_page = kinds.clone();
    by_page.sort_by_key(|kind| {
        [
            "whole",
            "unlisted",
            "again",
            "shared",
            "absent",
            "left_behind",
            "deep_chain",
            "wide",
            "old_top",
        ]
        .iter()
        .position(|k| k == kind)
    });
    assert_eq!(kinds, by_page);

    // The most again first; the files of a tie by name, then the documents.
    let whole: Vec<(String, DocId, usize)> = of_kind("whole")
        .into_iter()
        .map(|finding| match finding {
            Finding::WholeFiles {
                file, doc, again, ..
            } => (file.name().to_string(), *doc, *again),
            _ => unreachable!(),
        })
        .collect();
    let expected: Vec<(String, DocId, usize)> = [
        ("a.rs", 2, 3),
        ("b.rs", 2, 3),
        ("b.rs", 3, 3),
        ("d.rs", 2, 3),
        ("d.rs", 3, 3),
        ("c.rs", 2, 2),
        ("c.rs", 3, 2),
        ("c.rs", 4, 2),
    ]
    .iter()
    .map(|(file, doc, again)| ((*file).to_owned(), docid(*doc), *again))
    .collect();
    assert_eq!(whole, expected);

    let again: Vec<(Origin, usize)> = of_kind("again")
        .into_iter()
        .map(|finding| match finding {
            Finding::AgainUndeclared { origin, count } => (origin.clone(), *count),
            _ => unreachable!(),
        })
        .collect();
    assert_eq!(
        again,
        [
            (Origin::Artifact(file_artifact("a.rs")), 3),
            (Origin::Artifact(file_artifact("b.rs")), 3),
            (Origin::Artifact(file_artifact("d.rs")), 3),
            (Origin::Artifact(file_artifact("c.rs")), 2),
        ]
    );

    // The most documents standing on it first, though b.rs and d.rs changed more
    // than c.rs; then the most again, then by name.
    let shared: Vec<(String, usize, usize)> = of_kind("shared")
        .into_iter()
        .map(|finding| match finding {
            Finding::SharedArtifact {
                artifact,
                documents,
                again,
            } => (artifact.name().to_string(), documents.len(), *again),
            _ => unreachable!(),
        })
        .collect();
    assert_eq!(
        shared,
        [
            ("c.rs".to_owned(), 3, 2),
            ("b.rs".to_owned(), 2, 3),
            ("d.rs".to_owned(), 2, 3),
        ]
    );

    let absent: Vec<String> = of_kind("absent")
        .into_iter()
        .map(|finding| match finding {
            Finding::Absent { name, .. } => name.name().to_string(),
            _ => unreachable!(),
        })
        .collect();
    assert_eq!(absent, ["a.rs", "d.rs"]);
}
