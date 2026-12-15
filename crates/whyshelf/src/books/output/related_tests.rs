//! Tests of the cut of the answer of `related` and of its command `next`: the first ten
//! candidates and the first ten words of each are shown, with how many there are;
//! `--all` shows every one; the command of a cut answer, of a document or of the file
//! of a draft, asks the same again with `--all`; and none is given for a draft of the
//! standard input, nor for a root that is no text. The report is made by the domain,
//! from a shelf built here.

use std::collections::{BTreeMap, BTreeSet};

use clap::Parser;
use whyshelf_core::app::shelf::{Health, Names, RelatedReport, RelatedRow, Row};
use whyshelf_core::domain::actor::{Actor, Attribution};
use whyshelf_core::domain::id::{DocId, EntityId};
use whyshelf_core::domain::location::RelPath;
use whyshelf_core::domain::nonempty::NonBlank;
use whyshelf_core::domain::shelf::artifact::{
    ArtifactName, ArtifactReadings, KnownSpaces, Listings,
};
use whyshelf_core::domain::shelf::build::{DocReading, RangeReading, RawValue, Shelf};
use whyshelf_core::domain::shelf::freshness::assess;
use whyshelf_core::domain::shelf::ledger::{
    Admit, Decision, JudgedAt, JudgementId, Ledger, Record, frame_approve,
};
use whyshelf_core::domain::shelf::lookup::Reference;
use whyshelf_core::domain::shelf::related::{RelatedQuery, rank};
use whyshelf_core::domain::shelf::schema::{
    BookSchemaDecl, FieldEntryDecl, FieldPresence, FieldTypeDecl, KeyPatternDecl, Schema,
};
use whyshelf_core::domain::shelf::store::StoreNotice;

use super::related::{QueryOut, SHOWN, WORDS_SHOWN};
use super::*;
use crate::args::Cli;
use crate::args::decided::Decided;
use crate::books::BooksCommand;
use crate::books::args::{ReadCommand, RelatedAsk};
use crate::books::new_lines::TextSource;

/// The twelve words N-1 and N-2 hold, more than are shown of a candidate.
const TWELVE: &str = "aa ab ac ad ae af ag ah ai aj ak al";

fn docid(n: u8) -> DocId {
    DocId::new(
        format!("01900000-0000-7000-8000-0000000000{n:02x}")
            .parse::<EntityId>()
            .unwrap(),
    )
}

/// The note `N-<n>` of this title and no body.
fn note(n: u8, title: &str) -> DocReading {
    let entries = BTreeMap::from([
        ("id".to_owned(), RawValue::Text(docid(n).to_string())),
        ("key".to_owned(), RawValue::Text(format!("N-{n}"))),
        ("title".to_owned(), RawValue::Text(title.to_owned())),
    ]);
    DocReading::Parsed {
        origin: format!("notes/n-{n}.md").parse::<RelPath>().unwrap(),
        entries,
        body: String::new(),
    }
}

/// One book of notes, and fourteen of them: N-1 and N-2 hold the twelve words, N-3 to
/// N-13 hold `aa`, and N-14 holds `zz`, so that `aa` is not every note's and twelve
/// notes share something with N-1.
fn shelf() -> Shelf {
    let book = BookSchemaDecl {
        name: "note".to_owned(),
        dir: "notes".to_owned(),
        scope: Default::default(),
        key: KeyPatternDecl::Prefixed {
            prefix: "N".to_owned(),
        },
        description: None,
        fields: vec![FieldEntryDecl {
            name: "title".to_owned(),
            ty: FieldTypeDecl::Word("text".to_owned()),
            presence: FieldPresence::Required,
        }],
        links: Vec::new(),
    };
    let schema = Schema::validate(vec![book], &KnownSpaces::from(BTreeSet::new())).unwrap();
    let mut readings = vec![note(1, TWELVE), note(2, TWELVE)];
    readings.extend((3..=13).map(|n| note(n, "aa")));
    readings.push(note(14, "zz"));
    let mut held = Some(readings);
    let ranges = schema
        .ranges()
        .into_iter()
        .map(|of| RangeReading::listed(of, held.take().unwrap_or_default()))
        .collect();
    Shelf::build(&schema, ranges, &ArtifactReadings::new())
}

/// The ledger that approves every note of `shelf` at time 10, by the frame the domain
/// makes (no note links another), with judgement ids from the notes' numbers.
fn approved(shelf: &Shelf) -> Ledger {
    let mut records = Vec::new();
    for (n, id) in shelf.docs().keys().enumerate() {
        let judgement = JudgementId::new(
            format!("01900000-0000-7000-8000-0000000001{:02x}", n + 1)
                .parse::<EntityId>()
                .unwrap(),
        );
        let frame = frame_approve(
            shelf,
            &Ledger::build(records.clone(), &Admit::unruled()),
            *id,
        )
        .unwrap();
        let by = Attribution::one(Actor::new("tester").unwrap());
        records.push(Record::Decision(
            Decision::approve(judgement, frame, None, None, by, JudgedAt::new(10), None).unwrap(),
        ));
    }
    Ledger::build(records, &Admit::unruled())
}

/// The report of `query` on `shelf`, every note approved: the standings and the rows
/// are those the domain gives of a real ledger.
fn report(shelf: &Shelf, query: RelatedQuery) -> RelatedReport {
    let decided = approved(shelf);
    let assessment = assess(shelf, &decided, JudgedAt::new(100), &Listings::NotAsked);
    let related = rank(shelf, assessment.standings(), &query)
        .into_vec()
        .into_iter()
        .map(|related| RelatedRow {
            row: Row {
                id: related.id(),
                presence: shelf.state_of(related.id()).presence(),
                declared: decided.status_of(related.id()),
                decision: decided.standing_decision(related.id()).cloned(),
                standing: assessment.standing_of(related.id()),
                notices: Vec::new(),
            },
            related,
        })
        .collect();
    RelatedReport {
        query,
        related,
        names: Names::default(),
        health: Health::default(),
        notice: StoreNotice::Quiet,
        places: None,
    }
}

/// The ask of the document N-1, by its identity.
fn doc_ask(all: bool) -> RelatedAsk {
    doc_ask_in(&[], all)
}

/// The ask of the document N-1, by its identity, in the places given.
fn doc_ask_in(places: &[&str], all: bool) -> RelatedAsk {
    RelatedAsk::Doc {
        reference: docid(1).to_string().parse::<Reference>().unwrap(),
        places: places.iter().map(|place| (*place).to_owned()).collect(),
        all,
    }
}

/// The words of a command line, as a POSIX shell splits the commands written here:
/// at white space, and as one word what is between single quotes.
fn words_of(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut quoted = false;
    for c in line.chars() {
        match c {
            '\'' => {
                quoted = !quoted;
                word.get_or_insert_with(String::new);
            }
            c if c.is_whitespace() && !quoted => words.extend(word.take()),
            c => word.get_or_insert_with(String::new).push(c),
        }
    }
    assert!(!quoted, "a quote is left open in {line}");
    words.extend(word);
    words
}

/// What a command written here asks, as the command line reads it.
fn asked_by(line: &str) -> RelatedAsk {
    let cli = Cli::try_parse_from(words_of(line)).unwrap_or_else(|error| panic!("{line}: {error}"));
    match cli.command {
        BooksCommand::Read(ReadCommand::Related(Decided(ask))) => ask,
        other => panic!("{line}: not related: {other:?}"),
    }
}

#[test]
fn ten_candidates_and_ten_words_are_shown_with_how_many_there_are() {
    let shelf = shelf();
    let report = report(&shelf, RelatedQuery::of_doc(&shelf, docid(1)).unwrap());
    let out = related(&report, &doc_ask(false), NextRoot::Current);
    assert_eq!(out.related.len(), SHOWN);
    assert_eq!((out.counts.total, out.counts.shown), (12, SHOWN));
    // N-2 holds all twelve words of N-1, and comes first.
    let first = &out.related[0];
    assert_eq!(first.doc.id, docid(2).to_string());
    assert_eq!(first.standing, "fresh");
    assert_eq!(first.words.shared.len(), WORDS_SHOWN);
    assert_eq!(first.words.count, 12);
    // `aa` is held by thirteen notes, every other word by two: it is the last.
    assert!(!first.words.shared.contains(&"aa".to_owned()));
    assert!(matches!(out.query, QueryOut::Doc(_)));
    assert_eq!(out.next.len(), 1);
}

#[test]
fn all_shows_every_candidate_and_every_word_and_gives_no_command() {
    let shelf = shelf();
    let report = report(&shelf, RelatedQuery::of_doc(&shelf, docid(1)).unwrap());
    let out = related(&report, &doc_ask(true), NextRoot::Current);
    assert_eq!(out.related.len(), 12);
    assert_eq!((out.counts.total, out.counts.shown), (12, 12));
    assert_eq!(out.related[0].words.shared.len(), 12);
    assert!(out.next.is_empty(), "{:?}", out.next);
}

#[test]
fn the_command_of_a_cut_answer_asks_the_same_again_with_all() {
    let shelf = shelf();

    let of_doc = report(&shelf, RelatedQuery::of_doc(&shelf, docid(1)).unwrap());
    let out = related(&of_doc, &doc_ask(false), NextRoot::Given("my books"));
    let [command] = out.next.as_slice() else {
        panic!("one command: {:?}", out.next);
    };
    assert!(
        command.starts_with("whyshelf --root='my books' related "),
        "{command}"
    );
    assert_eq!(asked_by(command), doc_ask(true));

    // A draft of a file: its path, its words and its names, each after `=`, so that one
    // that starts with `-` is read as the value it is.
    let names = vec![ArtifactName::new("-odd.rs").unwrap()];
    let of_draft = report(
        &shelf,
        RelatedQuery::draft(&shelf, TWELVE, &[], &names).unwrap(),
    );
    let ask = |all| RelatedAsk::Draft {
        source: TextSource::File("drafts/a draft.md".to_owned()),
        tags: vec![NonBlank::new("-gate").unwrap()],
        artifacts: names.clone(),
        places: Vec::new(),
        all,
    };
    let out = related(&of_draft, &ask(false), NextRoot::Current);
    let [command] = out.next.as_slice() else {
        panic!("one command: {:?}", out.next);
    };
    assert_eq!(asked_by(command), ask(true));
}

#[test]
fn the_command_of_a_cut_answer_carries_every_place_asked() {
    let shelf = shelf();
    // Patterns a shell reads (`*`) or that start with `-` are one word each, after `=`,
    // in the order given, after the query and before `--all`.
    let places = ["src/**", "-odd/a b.rs", "src/a.rs"];

    let of_doc = report(&shelf, RelatedQuery::of_doc(&shelf, docid(1)).unwrap());
    let out = related(&of_doc, &doc_ask_in(&places, false), NextRoot::Current);
    let [command] = out.next.as_slice() else {
        panic!("one command: {:?}", out.next);
    };
    assert!(
        command.ends_with(" --place='src/**' --place='-odd/a b.rs' --place=src/a.rs --all"),
        "{command}"
    );
    assert_eq!(asked_by(command), doc_ask_in(&places, true));

    let names = vec![ArtifactName::new("src/b.rs").unwrap()];
    let of_draft = report(
        &shelf,
        RelatedQuery::draft(&shelf, TWELVE, &[], &names).unwrap(),
    );
    let ask = |all| RelatedAsk::Draft {
        source: TextSource::File("drafts/a.md".to_owned()),
        tags: Vec::new(),
        artifacts: names.clone(),
        places: places.iter().map(|place| (*place).to_owned()).collect(),
        all,
    };
    let out = related(&of_draft, &ask(false), NextRoot::Current);
    let [command] = out.next.as_slice() else {
        panic!("one command: {:?}", out.next);
    };
    assert_eq!(asked_by(command), ask(true));
}

#[test]
fn the_places_of_an_answer_are_there_only_when_a_place_was_asked() {
    let shelf = shelf();
    let report = report(&shelf, RelatedQuery::of_doc(&shelf, docid(1)).unwrap());
    let out = related(&report, &doc_ask(false), NextRoot::Current);
    assert!(out.places.is_none());
    // No key at all, so that an answer with no place is what it was.
    let json = serde_json::to_value(&out).unwrap();
    assert!(json.get("places").is_none(), "{json}");
}

#[test]
fn no_command_is_given_for_a_draft_of_the_standard_input_nor_with_a_root_that_is_no_text() {
    let shelf = shelf();
    let of_draft = report(
        &shelf,
        RelatedQuery::draft(&shelf, TWELVE, &[], &[]).unwrap(),
    );
    let stdin = RelatedAsk::Draft {
        source: TextSource::Stdin,
        tags: Vec::new(),
        artifacts: Vec::new(),
        places: Vec::new(),
        all: false,
    };
    let out = related(&of_draft, &stdin, NextRoot::Current);
    // The answer is cut, and no command can read the input again.
    assert!(out.counts.shown < out.counts.total);
    assert!(out.next.is_empty(), "{:?}", out.next);

    let of_doc = report(&shelf, RelatedQuery::of_doc(&shelf, docid(1)).unwrap());
    let out = related(&of_doc, &doc_ask(false), NextRoot::NotText);
    assert!(out.counts.shown < out.counts.total);
    assert!(out.next.is_empty(), "{:?}", out.next);
}
