//! Where `related` makes the features of the documents, read from the source: a document
//! is read for its features in one place, and the command makes them once for a run.
//!
//! - `Features::of_doc` is called once in the code of the workspace, in `Corpus::of`
//!   (`domain/shelf/related.rs`), so the query of a document and every member of a
//!   ranking take their features from a `Corpus`, and what of a document is counted is
//!   decided there alone.
//! - `ShelfApp::related` (`app/shelf/read.rs`) makes one `Corpus` and takes both the query
//!   of a document and the ranking from it: it calls neither `RelatedQuery::of_doc` nor the
//!   free `rank`, which each make a `Corpus` of their own.
//!
//! The code is read with its comments and the contents of its literals taken out
//! (`common::source::code`) and its whitespace removed, so a change of layout does not
//! fail these tests. What this does not see: a call through an alias or a macro. A
//! review reads those.

mod common;
use common::source::{code, sources};
use whyshelf_test_support::{package, read};

/// The code of `file` under the source of whyshelf-core, its whitespace removed.
fn squashed(file: &str) -> String {
    squash(&code(&read(
        &package("whyshelf-core").join("src").join(file),
    )))
}

/// `code` with every whitespace character removed.
fn squash(code: &str) -> String {
    code.chars().filter(|c| !c.is_whitespace()).collect()
}

/// The text of `code` from `start` to the first of `ends` after it; the test fails when
/// `start` is not there once.
fn body<'a>(code: &'a str, start: &str, ends: &[&str]) -> &'a str {
    assert_eq!(
        code.matches(start).count(),
        1,
        "`{start}` is not written once"
    );
    let at = code.find(start).unwrap_or_default();
    let rest = &code[at + start.len()..];
    let end = ends
        .iter()
        .filter_map(|end| rest.find(end))
        .min()
        .unwrap_or(rest.len());
    &rest[..end]
}

#[test]
fn a_document_is_read_for_its_features_in_corpus_of_alone() {
    const CALL: &str = "Features::of_doc(";
    let calls: Vec<(String, usize)> = ["whyshelf-core", "whyshelf"]
        .iter()
        .flat_map(|name| sources(&package(name).join("src")))
        .map(|file| {
            let count = squash(&code(&read(&file))).matches(CALL).count();
            (file.display().to_string(), count)
        })
        .filter(|(_, count)| *count > 0)
        .collect();
    assert_eq!(calls.len(), 1, "files that call `{CALL}`: {calls:?}");
    assert!(
        calls[0].0.ends_with("domain/shelf/related.rs") && calls[0].1 == 1,
        "`{CALL}` is called where it may not be: {calls:?}"
    );

    let related = squashed("domain/shelf/related.rs");
    let of = body(
        &related,
        "pub(crate)fnof(shelf:&'sShelf)->Self{",
        &["pub(crate)fn"],
    );
    assert_eq!(of.matches(CALL).count(), 1, "`Corpus::of` is: {of}");
}

#[test]
fn the_command_makes_one_corpus_and_takes_the_query_and_the_ranking_from_it() {
    let read = squashed("app/shelf/read.rs");
    let related = body(
        &read,
        "pubasyncfnrelated(&self,ask:&RelatedRequest)",
        &["pubasyncfn", "pubfn"],
    );
    assert_eq!(
        related.matches("Corpus::of(").count(),
        1,
        "`related` makes one `Corpus`: {related}"
    );
    assert!(
        related.contains("letcorpus=Corpus::of(&loaded.shelf);"),
        "`related` makes its `Corpus` of the shelf it loaded: {related}"
    );
    assert_eq!(
        related.matches("corpus.query(").count(),
        1,
        "`related` takes the query of a document from its `Corpus`: {related}"
    );
    assert_eq!(
        related.matches("corpus.rank(").count(),
        1,
        "`related` ranks with its `Corpus`: {related}"
    );
    assert!(
        !related.contains("RelatedQuery::of_doc("),
        "`related` makes no query of a document but through its `Corpus`: {related}"
    );
    let bare_rank = related
        .match_indices("rank(")
        .filter(|(at, _)| !related[..*at].ends_with('.'))
        .count();
    assert_eq!(bare_rank, 0, "`related` calls the free `rank`: {related}");
}
