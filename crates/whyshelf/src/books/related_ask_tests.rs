//! Tests of what the arguments of `related` ask, as the named value the parse gives
//! ([`RelatedAsk`]): a document or a draft, each one request, and the group and the
//! conflicts the parser holds. Every test goes through the command line's own parse.

use clap::Parser;
use clap::error::ErrorKind;
use whyshelf_core::domain::shelf::lookup::Reference;

use super::new_lines::TextSource;
use super::*;
use crate::args::Cli;

/// The value of `whyshelf related <args>`, as the program reads it.
fn related(args: &[&str]) -> Result<RelatedAsk, clap::Error> {
    let cli = Cli::try_parse_from([&["whyshelf", "related"][..], args].concat())?;
    match cli.command {
        BooksCommand::Read(ReadCommand::Related(Decided(ask))) => Ok(ask),
        other => panic!("related: {other:?}"),
    }
}

fn reference(text: &str) -> Reference {
    text.parse().unwrap()
}

#[test]
fn a_document_or_a_draft_is_one_request_each() {
    assert_eq!(
        related(&["N-1"]).unwrap(),
        RelatedAsk::Doc {
            reference: reference("N-1"),
            places: Vec::new(),
            all: false
        }
    );
    assert_eq!(
        related(&["note:N-1", "--all"]).unwrap(),
        RelatedAsk::Doc {
            reference: reference("note:N-1"),
            places: Vec::new(),
            all: true
        }
    );
    assert_eq!(
        related(&[
            "--draft",
            "drafts/a.md",
            "--tag",
            "gate",
            "--tag",
            "ledger",
            "--artifact",
            "src/a.rs",
            "--all",
        ])
        .unwrap(),
        RelatedAsk::Draft {
            source: TextSource::File("drafts/a.md".to_owned()),
            tags: vec![
                NonBlank::new("gate").unwrap(),
                NonBlank::new("ledger").unwrap()
            ],
            artifacts: vec![ArtifactName::new("src/a.rs").unwrap()],
            places: Vec::new(),
            all: true,
        }
    );
    // The mark of the standard input is told apart by the parse; it is read by the
    // dispatch.
    assert_eq!(
        related(&["--draft", "-"]).unwrap(),
        RelatedAsk::Draft {
            source: TextSource::Stdin,
            tags: Vec::new(),
            artifacts: Vec::new(),
            places: Vec::new(),
            all: false,
        }
    );
}

#[test]
fn a_place_goes_with_a_document_and_with_a_draft_as_given() {
    let places = ["src/a.rs".to_owned(), "docs/**".to_owned()];
    let ask = related(&["N-1", "--place", "src/a.rs", "--place", "docs/**"]).unwrap();
    assert_eq!(
        ask,
        RelatedAsk::Doc {
            reference: reference("N-1"),
            places: places.to_vec(),
            all: false,
        }
    );
    assert_eq!(ask.places(), places);

    let ask = related(&[
        "--draft",
        "drafts/a.md",
        "--tag",
        "gate",
        "--place",
        "src/a.rs",
        "--place",
        "docs/**",
    ])
    .unwrap();
    assert_eq!(ask.places(), places);
    assert!(matches!(ask, RelatedAsk::Draft { .. }));

    // None given: none asked.
    assert!(related(&["N-1"]).unwrap().places().is_empty());
}

#[test]
fn a_place_alone_is_no_query() {
    // The group `query` still wants a document or a draft.
    assert_eq!(
        related(&["--place", "src/a.rs"]).unwrap_err().kind(),
        ErrorKind::MissingRequiredArgument
    );
}

#[test]
fn the_places_are_read_into_one_place_or_refused_in_the_words_of_status() {
    // No place given: no condition at all, not an empty one.
    assert!(related_place(&[]).unwrap().is_none());

    let place = related_place(&["src/a.rs".to_owned(), "docs/**".to_owned()])
        .unwrap()
        .unwrap();
    let patterns: Vec<&str> = place.patterns().iter().map(PathGlob::as_str).collect();
    assert_eq!(patterns, vec!["src/a.rs", "docs/**"]);

    // A pattern that is none is the refusal `status` makes of it, in the same words.
    for given in ["a/../b", "/abs"] {
        let error = related_place(&["src/a.rs".to_owned(), given.to_owned()])
            .unwrap_err()
            .to_string();
        let status = status_ask(&[], &[], &[], &[], &[], &[], &[given.to_owned()])
            .unwrap_err()
            .to_string();
        assert!(
            error.starts_with(&format!("--place `{given}`: ")),
            "{error}"
        );
        assert_eq!(error, status);
    }
}

#[test]
fn neither_or_both_of_a_document_and_a_draft_is_refused_by_the_parser() {
    // The group `query`.
    assert_eq!(
        related(&[]).unwrap_err().kind(),
        ErrorKind::MissingRequiredArgument
    );
    assert_eq!(
        related(&["N-1", "--draft", "drafts/a.md"])
            .unwrap_err()
            .kind(),
        ErrorKind::ArgumentConflict
    );
}

#[test]
fn a_tag_or_an_artifact_goes_with_a_draft_only() {
    // `tags` and `artifacts` each conflict with the document.
    for args in [
        &["N-1", "--tag", "gate"][..],
        &["N-1", "--artifact", "src/a.rs"],
    ] {
        assert_eq!(
            related(args).unwrap_err().kind(),
            ErrorKind::ArgumentConflict,
            "{args:?}"
        );
    }
    // With neither a document nor a draft, the group `query` refuses.
    for args in [&["--tag", "gate"][..], &["--artifact", "src/a.rs"]] {
        assert_eq!(
            related(args).unwrap_err().kind(),
            ErrorKind::MissingRequiredArgument,
            "{args:?}"
        );
    }
}
