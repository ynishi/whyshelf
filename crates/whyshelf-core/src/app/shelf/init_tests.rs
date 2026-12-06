//! Tests of `init`, over the in-memory fake.

use crate::domain::shelf::schema::{BookName, LinkTargetDecl, ShelfDecl};

use super::fake_tests::{FakeShelf, block_on, decls, file, path};
use super::{
    DeclarationText, EntryInput, ErrorClass, InitFile, InitRequest, NewDocRequest, Obstacle,
    ShelfApp, ShelfError, ShelfPort,
};

/// The text the fake reads as the two books of [`decls`].
const TEXT: &str = "the two books";

fn doc(book: &str, key: &str, entries: &[(&str, &str)]) -> NewDocRequest {
    NewDocRequest {
        row: 1,
        book: BookName::new(book).unwrap(),
        key: Some(key.to_owned()),
        name: None,
        entries: entries
            .iter()
            .map(|(k, v)| ((*k).to_owned(), EntryInput::Text((*v).to_owned())))
            .collect(),
        items: Vec::new(),
        body: "Body.\n".to_owned(),
    }
}

/// A finding and a spec grounded in it, the second linking to the first.
fn request(text: &str) -> InitRequest {
    InitRequest {
        declaration: DeclarationText::new(text),
        files: Vec::new(),
        docs: vec![
            doc("finding", "FR-1", &[("title", "a finding")]),
            doc("spec", "SP-1", &[("title", "a spec"), ("grounds", "FR-1")]),
        ],
    }
}

/// An empty project whose declaration text reads as the two books.
fn fake() -> FakeShelf {
    let fake = FakeShelf::new();
    fake.read_text_as(TEXT, ShelfDecl::of_books(decls()));
    fake
}

/// Nothing was written: no declaration (or the one that was there) and no document.
fn assert_nothing_written(app: &ShelfApp<FakeShelf>, declaration: Option<&str>) {
    assert_eq!(app.ports().declaration_file().as_deref(), declaration);
    assert_eq!(app.ports().created_count(), 0);
}

#[test]
fn init_writes_the_declaration_and_then_each_document_linked_to_the_one_before() {
    let mut app = ShelfApp::new(fake());
    let done = block_on(app.init(request(TEXT))).unwrap();
    assert_eq!(done.declaration, path(".whyshelf/books.toml"));
    assert_eq!(app.ports().declaration_file().as_deref(), Some(TEXT));
    assert_eq!(app.ports().created_count(), 2);
    let keys: Vec<String> = done.docs.iter().map(|d| d.key.to_string()).collect();
    assert_eq!(keys, ["finding:FR-1", "spec:SP-1"]);
    let files: Vec<String> = done.docs.iter().map(|d| d.file.to_string()).collect();
    assert_eq!(files, ["findings/FR-1.md", "specs/SP-1.md"]);
    // The spec's link to the finding made before it resolves.
    assert!(done.docs.iter().all(|d| d.unresolved.is_empty()));
    assert_ne!(done.docs[0].id, done.docs[1].id);

    // The project reads as the declaration says, and both documents are valid.
    let check = block_on(app.books_check()).unwrap();
    assert!(check.is_clean(), "{check:?}");
}

#[test]
fn init_with_no_document_writes_the_declaration_alone() {
    let mut app = ShelfApp::new(fake());
    let done = block_on(app.init(InitRequest {
        declaration: DeclarationText::new(TEXT),
        files: Vec::new(),
        docs: Vec::new(),
    }))
    .unwrap();
    assert!(done.docs.is_empty());
    // No document, so each book's directory is made by a keep file.
    assert_eq!(
        done.files,
        [path("findings/.gitkeep"), path("specs/.gitkeep")]
    );
    assert_eq!(app.ports().declaration_file().as_deref(), Some(TEXT));
    assert_eq!(app.ports().created_count(), 0);
}

#[test]
fn init_makes_every_book_directory_and_a_keep_file_where_no_document_goes() {
    // A finding only: the spec book gets the keep file, the finding book has a
    // document in its directory and gets none.
    let mut app = ShelfApp::new(fake());
    let done = block_on(app.init(InitRequest {
        declaration: DeclarationText::new(TEXT),
        files: Vec::new(),
        docs: vec![doc("finding", "FR-1", &[("title", "a finding")])],
    }))
    .unwrap();
    assert_eq!(done.files, [path("specs/.gitkeep")]);
    assert_eq!(done.docs.len(), 1);
    // The keep file is empty, and is never read as a document: the books check clean.
    let check = block_on(app.books_check()).unwrap();
    assert!(check.is_clean(), "{check:?}");
}

#[test]
fn a_keep_file_is_never_written_over_a_file_that_is_there() {
    // A `.gitkeep` already there keeps the directory: it is kept as it is, `init`
    // succeeds and plans no keep file there.
    let fake = fake();
    fake.put_file("specs/.gitkeep", b"mine");
    let mut app = ShelfApp::new(fake);
    let done = block_on(app.init(InitRequest {
        declaration: DeclarationText::new(TEXT),
        files: Vec::new(),
        docs: vec![doc("finding", "FR-1", &[("title", "a finding")])],
    }))
    .unwrap();
    assert!(done.files.is_empty(), "{:?}", done.files);
    assert_eq!(done.docs.len(), 1);
}

#[test]
fn init_on_directories_that_already_have_a_keep_file_succeeds() {
    let fake = fake();
    fake.put_file("findings/.gitkeep", b"");
    fake.put_file("specs/.gitkeep", b"");
    let mut app = ShelfApp::new(fake);
    let done = block_on(app.init(InitRequest {
        declaration: DeclarationText::new(TEXT),
        files: Vec::new(),
        docs: Vec::new(),
    }))
    .unwrap();
    assert!(done.files.is_empty(), "{:?}", done.files);
    assert_eq!(app.ports().declaration_file().as_deref(), Some(TEXT));
}

#[test]
fn something_else_in_the_way_of_a_keep_file_is_still_refused() {
    // A file where the book's directory should be is in the way of `specs/.gitkeep`.
    let fake = fake();
    fake.put_file("specs", b"a file");
    let mut app = ShelfApp::new(fake);
    let error = block_on(app.init(InitRequest {
        declaration: DeclarationText::new(TEXT),
        files: Vec::new(),
        docs: vec![doc("finding", "FR-1", &[("title", "a finding")])],
    }))
    .unwrap_err();
    assert!(matches!(error, ShelfError::InTheWay { .. }), "{error:?}");
}

/// [`request`], with a table beside the documents.
fn with_table() -> InitRequest {
    InitRequest {
        files: vec![InitFile {
            path: path("data/table.csv"),
            bytes: b"a,b\n1,2\n".to_vec(),
        }],
        ..request(TEXT)
    }
}

#[test]
fn init_writes_the_other_files_as_they_are_after_the_declaration() {
    let mut app = ShelfApp::new(fake());
    let done = block_on(app.init(with_table())).unwrap();
    assert_eq!(done.files, [path("data/table.csv")]);
    assert_eq!(
        app.ports()
            .files
            .lock()
            .unwrap()
            .get(&path("data/table.csv")),
        Some(&b"a,b\n1,2\n".to_vec())
    );
    assert_eq!(app.ports().created_count(), 2);
}

#[test]
fn two_writes_at_one_path_or_one_under_another_are_refused_before_anything_is_written() {
    let at = |text: &str| InitFile {
        path: path(text),
        bytes: b"x".to_vec(),
    };
    for (files, later, earlier) in [
        // Two files at one path.
        (
            vec![at("data/t.csv"), at("data/t.csv")],
            "data/t.csv",
            "data/t.csv",
        ),
        // A file at a document's path.
        (vec![at("specs/SP-1.md")], "specs/SP-1.md", "specs/SP-1.md"),
        // A file under another.
        (vec![at("data"), at("data/t.csv")], "data/t.csv", "data"),
        // A file under the declaration's path.
        (
            vec![at(".whyshelf/books.toml/x")],
            ".whyshelf/books.toml/x",
            ".whyshelf/books.toml",
        ),
        // A document under a file.
        (vec![at("findings")], "findings/FR-1.md", "findings"),
    ] {
        let mut app = ShelfApp::new(fake());
        let error = block_on(app.init(InitRequest {
            files,
            ..request(TEXT)
        }))
        .unwrap_err();
        let ShelfError::Overlapping { path: got, with } = &error else {
            panic!("{error:?}");
        };
        assert_eq!((got.as_str(), with.as_str()), (later, earlier));
        assert_eq!(error.class(), ErrorClass::Request);
        assert_nothing_written(&app, None);
        assert!(app.ports().files.lock().unwrap().is_empty());
    }
    // A name that only starts as another does is no overlap.
    let mut app = ShelfApp::new(fake());
    block_on(app.init(InitRequest {
        files: vec![at("data"), at("data2/t.csv")],
        ..request(TEXT)
    }))
    .unwrap();
}

#[test]
fn another_file_in_the_way_is_named_after_the_declaration_and_nothing_is_written() {
    let fake = fake();
    *fake.declaration_file.lock().unwrap() = Some("old".to_owned());
    fake.put_file("data/table.csv", b"the user's");
    fake.put_file("specs/SP-1.md", b"old");
    let mut app = ShelfApp::new(fake);
    let error = block_on(app.init(with_table())).unwrap_err();
    assert_eq!(
        obstacles(&error),
        [
            Obstacle::There(path(".whyshelf/books.toml")),
            Obstacle::There(path("data/table.csv")),
            Obstacle::There(path("specs/SP-1.md"))
        ]
    );
    assert_eq!(
        app.ports()
            .files
            .lock()
            .unwrap()
            .get(&path("data/table.csv")),
        Some(&b"the user's".to_vec())
    );
    assert_nothing_written(&app, Some("old"));
}

#[test]
fn another_file_that_appears_before_its_write_stops_the_run_before_the_documents() {
    let fake = fake();
    // It is not there when looked for, and is when written.
    fake.appear_before_create
        .lock()
        .unwrap()
        .insert(path("data/table.csv"));
    let mut app = ShelfApp::new(fake);
    let error = block_on(app.init(with_table())).unwrap_err();
    let ShelfError::PartWay {
        written,
        failed,
        cause,
        not_durable,
        undo_failed: false,
    } = &error
    else {
        panic!("{error:?}");
    };
    assert_eq!(written.clone().into_vec(), [path(".whyshelf/books.toml")]);
    assert_eq!(*failed, path("data/table.csv"));
    assert!(matches!(**cause, ShelfError::FileTaken { .. }));
    assert!(not_durable.is_none());
    assert_eq!(app.ports().created_count(), 0);
    // What was written is on disk before the run says it stopped.
    assert_eq!(
        app.ports().persist_calls(),
        [vec![path(".whyshelf/books.toml")]]
    );
}

/// What is in the way, from a refusal of `init`.
fn obstacles(error: &ShelfError) -> Vec<Obstacle> {
    let ShelfError::InTheWay { obstacles } = error else {
        panic!("{error:?}");
    };
    assert_eq!(error.class(), ErrorClass::Request);
    obstacles.clone().into_vec()
}

#[test]
fn a_declaration_in_the_way_refuses_and_writes_nothing() {
    let fake = fake();
    *fake.declaration_file.lock().unwrap() = Some("what was there".to_owned());
    let mut app = ShelfApp::new(fake);
    let error = block_on(app.init(request(TEXT))).unwrap_err();
    assert_eq!(
        obstacles(&error),
        [Obstacle::There(path(".whyshelf/books.toml"))]
    );
    assert_eq!(
        error.to_string(),
        ".whyshelf/books.toml is already there; nothing was written"
    );
    assert_nothing_written(&app, Some("what was there"));
}

#[test]
fn a_document_path_in_the_way_refuses_and_writes_nothing() {
    let fake = fake();
    fake.put_file("specs/SP-1.md", b"a file of the user's");
    let mut app = ShelfApp::new(fake);
    let error = block_on(app.init(request(TEXT))).unwrap_err();
    assert_eq!(obstacles(&error), [Obstacle::There(path("specs/SP-1.md"))]);
    assert_nothing_written(&app, None);
}

#[test]
fn a_parent_that_is_no_directory_is_in_the_way_and_named() {
    let fake = fake();
    fake.put_file("findings", b"a file where a book's directory goes");
    let mut app = ShelfApp::new(fake);
    let error = block_on(app.init(request(TEXT))).unwrap_err();
    assert_eq!(obstacles(&error), [Obstacle::There(path("findings"))]);
    assert_nothing_written(&app, None);
}

#[test]
fn a_book_directory_that_is_no_directory_is_in_the_way_though_no_document_goes_there() {
    let fake = fake();
    fake.put_file("specs", b"a file where a book's directory goes");
    let mut app = ShelfApp::new(fake);
    // Only the finding is made; the spec's directory is still read.
    let error = block_on(app.init(InitRequest {
        declaration: DeclarationText::new(TEXT),
        files: Vec::new(),
        docs: vec![doc("finding", "FR-1", &[("title", "a finding")])],
    }))
    .unwrap_err();
    assert_eq!(obstacles(&error), [Obstacle::There(path("specs"))]);
    assert_nothing_written(&app, None);
    // With no document at all, too.
    let error = block_on(app.init(InitRequest {
        declaration: DeclarationText::new(TEXT),
        files: Vec::new(),
        docs: Vec::new(),
    }))
    .unwrap_err();
    assert_eq!(obstacles(&error), [Obstacle::There(path("specs"))]);
    assert_nothing_written(&app, None);
}

#[test]
fn everything_in_the_way_is_named_the_declaration_first() {
    let fake = fake();
    *fake.declaration_file.lock().unwrap() = Some("old".to_owned());
    fake.put_file("findings/FR-1.md", b"old");
    fake.put_file("specs/SP-1.md", b"old");
    let mut app = ShelfApp::new(fake);
    let error = block_on(app.init(request(TEXT))).unwrap_err();
    assert_eq!(
        obstacles(&error),
        [
            Obstacle::There(path(".whyshelf/books.toml")),
            Obstacle::There(path("findings/FR-1.md")),
            Obstacle::There(path("specs/SP-1.md"))
        ]
    );
    assert_eq!(
        error.to_string(),
        ".whyshelf/books.toml, findings/FR-1.md and specs/SP-1.md are already there; nothing was written"
    );
}

#[test]
fn every_file_elsewhere_in_a_book_that_writes_a_key_is_named_and_nothing_is_written() {
    let fake = fake().with_files(vec![
        file("findings/old.md", 1, "FR-1", "old", &[]),
        file("findings/older.md", 2, "FR-1", "older", &[]),
        file("specs/old.md", 3, "SP-1", "old", &[]),
    ]);
    let mut app = ShelfApp::new(fake);
    let error = block_on(app.init(request(TEXT))).unwrap_err();
    let found: Vec<(String, String)> = obstacles(&error)
        .iter()
        .map(|o| match o {
            Obstacle::KeyTaken { key, file } => (key.to_string(), file.to_string()),
            Obstacle::There(path) => panic!("{path} is no key"),
        })
        .collect();
    let pair = |k: &str, f: &str| (k.to_owned(), f.to_owned());
    assert_eq!(
        found,
        [
            pair("finding:FR-1", "findings/old.md"),
            pair("finding:FR-1", "findings/older.md"),
            pair("spec:SP-1", "specs/old.md")
        ]
    );
    assert_eq!(
        error.to_string(),
        "findings/old.md already writes the key finding:FR-1; findings/older.md already writes the key finding:FR-1; specs/old.md already writes the key spec:SP-1; nothing was written"
    );
    assert_nothing_written(&app, None);
}

#[test]
fn a_write_that_fails_part_way_says_what_was_written_and_what_was_not() {
    let fake = fake();
    // The declaration and FR-1 are written; the third write, SP-1, fails.
    *fake.creates_before_failing.lock().unwrap() = Some(1);
    let mut app = ShelfApp::new(fake);
    let error = block_on(app.init(request(TEXT))).unwrap_err();
    let ShelfError::PartWay {
        written,
        failed,
        cause,
        not_durable,
        undo_failed: false,
    } = &error
    else {
        panic!("{error:?}");
    };
    assert!(not_durable.is_none());
    assert_eq!(
        written.clone().into_vec(),
        [path(".whyshelf/books.toml"), path("findings/FR-1.md")]
    );
    assert_eq!(*failed, path("specs/SP-1.md"));
    assert!(matches!(
        **cause,
        ShelfError::Port {
            port: ShelfPort::DocWrite,
            ..
        }
    ));
    assert_eq!(error.class(), ErrorClass::Failed);
    assert_eq!(
        error.to_string(),
        ".whyshelf/books.toml and findings/FR-1.md were written, then specs/SP-1.md was not"
    );
    assert_eq!(app.ports().declaration_file().as_deref(), Some(TEXT));
    assert_eq!(app.ports().created_count(), 1);
    assert_eq!(
        app.ports().persist_calls(),
        [vec![path(".whyshelf/books.toml"), path("findings/FR-1.md")]]
    );
}

#[test]
fn a_file_that_appears_before_its_write_is_a_request_error_part_way() {
    let fake = fake();
    fake.appear_before_create
        .lock()
        .unwrap()
        .insert(path("findings/FR-1.md"));
    let mut app = ShelfApp::new(fake);
    let error = block_on(app.init(request(TEXT))).unwrap_err();
    let ShelfError::PartWay { written, cause, .. } = &error else {
        panic!("{error:?}");
    };
    assert_eq!(written.clone().into_vec(), [path(".whyshelf/books.toml")]);
    assert!(matches!(**cause, ShelfError::FileTaken { .. }));
    assert_eq!(
        app.ports().persist_calls(),
        [vec![path(".whyshelf/books.toml")]]
    );
    assert_eq!(error.class(), ErrorClass::Request);
    assert_eq!(
        error.to_string(),
        ".whyshelf/books.toml was written, then findings/FR-1.md was not"
    );
}

#[test]
fn a_text_that_is_no_declaration_is_refused_before_anything_is_written() {
    let mut app = ShelfApp::new(fake());
    let error = block_on(app.init(request("no declaration"))).unwrap_err();
    assert!(
        matches!(
            error,
            ShelfError::Port {
                port: ShelfPort::Schema,
                ..
            }
        ),
        "{error:?}"
    );
    assert_eq!(error.class(), ErrorClass::Failed);
    assert_nothing_written(&app, None);
}

#[test]
fn a_declaration_that_is_not_sound_is_refused_before_anything_is_written() {
    let fake = fake();
    let mut unsound = decls();
    unsound[1].links[0].target = LinkTargetDecl::Book("nowhere".to_owned());
    fake.read_text_as("unsound", ShelfDecl::of_books(unsound));
    let mut app = ShelfApp::new(fake);
    let error = block_on(app.init(request("unsound"))).unwrap_err();
    assert!(matches!(error, ShelfError::Schema(_)), "{error:?}");
    assert_eq!(error.class(), ErrorClass::Request);
    assert_nothing_written(&app, None);
}

#[test]
fn a_document_its_book_refuses_is_refused_before_anything_is_written() {
    let mut app = ShelfApp::new(fake());
    let mut req = request(TEXT);
    // A spec with no title, which its book requires.
    req.docs[1].entries.retain(|(name, _)| name != "title");
    let error = block_on(app.init(req)).unwrap_err();
    assert!(matches!(error, ShelfError::NewDoc(_)), "{error:?}");
    assert_nothing_written(&app, None);
}

#[test]
fn a_link_to_a_document_made_after_it_is_resolved() {
    // The spec comes first and grounds on the finding that comes after it: judged on
    // the documents before it alone, the link was unresolved; judged as one run it is
    // resolved, and the finding is stood on by the spec, so only the spec is a head.
    let mut req = request(TEXT);
    req.docs.reverse();
    for (at, doc) in req.docs.iter_mut().enumerate() {
        doc.row = at + 1;
    }
    let mut app = ShelfApp::new(fake());
    let done = block_on(app.init(req)).unwrap();
    let keys: Vec<String> = done.docs.iter().map(|d| d.key.to_string()).collect();
    assert_eq!(keys, ["spec:SP-1", "finding:FR-1"]);
    assert!(
        done.docs.iter().all(|d| d.unresolved.is_empty()),
        "{:?}",
        done.docs
    );
    let heads: Vec<String> = done.heads.iter().map(ToString::to_string).collect();
    assert_eq!(heads, ["spec:SP-1"]);
    let check = block_on(app.books_check()).unwrap();
    assert!(check.is_clean(), "{check:?}");
}

#[test]
fn the_documents_made_are_heads_when_no_other_stands_on_them() {
    let mut app = ShelfApp::new(fake());
    let done = block_on(app.init(request(TEXT))).unwrap();
    // The spec grounds on the finding: the spec is the one head.
    let heads: Vec<String> = done.heads.iter().map(ToString::to_string).collect();
    assert_eq!(heads, ["spec:SP-1"]);
}

#[test]
fn several_documents_refused_are_told_together_with_their_rows() {
    let mut app = ShelfApp::new(fake());
    let mut req = request(TEXT);
    req.docs[0].entries.retain(|(name, _)| name != "title");
    req.docs[1].entries.retain(|(name, _)| name != "title");
    req.docs[0].row = 1;
    req.docs[1].row = 2;
    let error = block_on(app.init(req)).unwrap_err();
    let ShelfError::Plan(problems) = &error else {
        panic!("{error:?}");
    };
    let rows: Vec<String> = problems
        .iter()
        .map(|p| p.to_string()[..5].to_owned())
        .collect();
    assert_eq!(rows, ["row 1", "row 2"]);
    assert_nothing_written(&app, None);
}

// ---- what to commit, and what the version control leaves out --------------------------

#[test]
fn init_answers_every_file_it_wrote_and_the_ledger_dir_from_ledger_append() {
    // A finding only, and a table: the declaration, the table, the keep file of the
    // spec book and the finding, in the order written.
    let mut app = ShelfApp::new(fake());
    let done = block_on(app.init(InitRequest {
        declaration: DeclarationText::new(TEXT),
        files: vec![InitFile {
            path: path("data/table.csv"),
            bytes: b"a,b\n".to_vec(),
        }],
        docs: vec![doc("finding", "FR-1", &[("title", "a finding")])],
    }))
    .unwrap();
    assert_eq!(
        done.commit,
        [
            path(".whyshelf/books.toml"),
            path("data/table.csv"),
            path("specs/.gitkeep"),
            path("findings/FR-1.md"),
        ]
    );
    assert_eq!(done.ledger, path(".whyshelf/ledger"));
}

#[test]
fn init_carries_what_version_control_leaves_out() {
    use crate::domain::nonempty::NonBlank;
    use crate::domain::shelf::sharing::{
        Asked, IgnoreRule, LeftOut, PathFound, PathReading, Reached, SharingCheck, SharingReading,
    };
    let fake = fake();
    let reading = SharingReading::Read(vec![PathReading {
        asked: Asked::Declaration(path(".whyshelf/books.toml")),
        found: PathFound::LeftOut(LeftOut::Ignored {
            rule: IgnoreRule::new(
                NonBlank::new(".gitignore").unwrap(),
                std::num::NonZeroU32::new(1).unwrap(),
                NonBlank::new(".whyshelf/").unwrap(),
            ),
            reached: Reached::Itself,
        }),
    }]);
    fake.share(reading.clone());
    let mut app = ShelfApp::new(fake);
    let done = block_on(app.init(request(TEXT))).unwrap();
    // Written all the same: the rule is the person's to change.
    assert_eq!(app.ports().declaration_file().as_deref(), Some(TEXT));
    assert_eq!(app.ports().created_count(), 2);
    assert_eq!(done.sharing, SharingCheck::of(reading));
    assert!(!done.sharing.is_clean());
    assert_eq!(app.ports().sharing_ask_count(), 1);
}
