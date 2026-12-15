//! Tests of what the arguments of a command ask, as the named value the parse gives
//! ([`Decided`]): which approval, which withdrawal, which `new`, the ends of a change and
//! where `gate` reads its documents from; that a reason and a name are read as the
//! arguments are; and that every verb has one help for who acts. Every test goes through
//! the command line's own parse, so what is tested is what a person's command is read as.

use std::path::PathBuf;

use clap::Parser;
use clap::error::ErrorKind;
use whyshelf_core::app::shelf::{
    ApproveChosenRequest, Choose, EntryInput, FilesAfter, GitAfter, PendingScope, WithdrawRequest,
};
use whyshelf_core::domain::shelf::change_gate::NamedFrom;
use whyshelf_core::domain::shelf::ledger::JudgementId;
use whyshelf_core::domain::shelf::lookup::Reference;
use whyshelf_infra::shelf::system::parse_time;

use super::*;
use crate::args::{self, Cli};

/// The command line `whyshelf <args>`, read as the program reads it.
fn read(args: &[&str]) -> Result<BooksCommand, clap::Error> {
    Cli::try_parse_from([&["whyshelf"][..], args].concat()).map(|cli| cli.command)
}

/// The verb of `whyshelf judge <args>`.
fn judge(args: &[&str]) -> Result<Verb, clap::Error> {
    match read(&[&["judge"][..], args].concat())? {
        BooksCommand::Judge(JudgeCommand::Judge(verb)) => Ok(verb),
        other => panic!("a judge command: {other:?}"),
    }
}

fn approve(args: &[&str]) -> Result<ApproveAsk, clap::Error> {
    match judge(&[&["approve"][..], args].concat())? {
        Verb::Approve(Decided(ask)) => Ok(ask),
        other => panic!("approve: {other:?}"),
    }
}

fn withdraw(args: &[&str]) -> Result<WithdrawRequest, clap::Error> {
    match judge(&[&["withdraw"][..], args].concat())? {
        Verb::Withdraw(Decided(ask)) => Ok(ask),
        other => panic!("withdraw: {other:?}"),
    }
}

fn new(args: &[&str]) -> Result<NewAsk, clap::Error> {
    match read(&[&["new"][..], args].concat())? {
        BooksCommand::Start(StartCommand::New(Decided(ask))) => Ok(ask),
        other => panic!("new: {other:?}"),
    }
}

fn gate(args: &[&str]) -> Result<GateAsk, clap::Error> {
    match read(&[&["gate"][..], args].concat())? {
        BooksCommand::AfterChange(AfterChangeCommand::Gate(Decided(ask))) => Ok(ask),
        other => panic!("gate: {other:?}"),
    }
}

fn reference(text: &str) -> Reference {
    text.parse().unwrap()
}

/// The chosen run an approval asks.
fn chosen(args: &[&str]) -> ApproveChosenRequest {
    match approve(args).unwrap() {
        ApproveAsk::Chosen(request) => request,
        other => panic!("{args:?}: {other:?}"),
    }
}

#[test]
fn approve_asks_named_documents_or_a_run_the_rules_choose() {
    let ApproveAsk::Named(requests) = approve(&["N-1", "N-2", "--again"]).unwrap() else {
        panic!("documents named");
    };
    assert_eq!(requests.len(), 2);
    for (request, named) in requests.iter().zip(["N-1", "N-2"]) {
        assert_eq!(request.reference, reference(named));
        assert!(matches!(
            request.judgement,
            Judgement::Approve {
                again: true,
                reason: None,
                until: None,
                amendment: None
            }
        ));
    }

    // `--until` is read as a time as the arguments are.
    let at = "2030-01-01T00:00:00Z";
    let ApproveAsk::Named(requests) = approve(&["N-1", "--until", at]).unwrap() else {
        panic!("documents named");
    };
    assert!(matches!(
        &requests.first().judgement,
        Judgement::Approve { until: Some(until), .. } if *until == parse_time(at).unwrap()
    ));
    let error = approve(&["N-1", "--until", "soon"]).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::ValueValidation);
    assert!(error.to_string().contains("soon"), "{error}");

    // A run the rules choose.
    assert_eq!(chosen(&["--stale", "--reason", "x"]).choose, Choose::Stale);
    assert_eq!(
        chosen(&["--pending", "--reason", "x"]).choose,
        Choose::Pending(PendingScope::All)
    );
    let scope = || PendingScope::UpstreamOf(NonEmptyVec::new(reference("N-1"), vec![]));
    assert_eq!(
        chosen(&["--pending", "N-1", "--reason", "x"]).choose,
        Choose::Pending(scope())
    );
    assert_eq!(
        chosen(&["--stale", "--pending", "N-1", "--reason", "x"]).choose,
        Choose::StaleAndPending(scope())
    );
    assert_eq!(chosen(&["--stale", "--reason", "x"]).reason.as_str(), "x");

    // `--stale` takes no document without `--pending`: the one refusal of the decision.
    let error = approve(&["--stale", "N-1", "--reason", "x"]).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::ArgumentConflict);
    assert!(
        error
            .to_string()
            .contains("--stale takes no document without --pending; name documents with --pending"),
        "{error}"
    );
    // Its help says the same rule.
    let definition = args::command();
    let verb = definition
        .find_subcommand("judge")
        .and_then(|judge| judge.find_subcommand("approve"))
        .unwrap();
    let stale = verb
        .get_arguments()
        .find(|arg| arg.get_id().as_str() == "stale")
        .unwrap();
    assert!(
        stale
            .get_help()
            .unwrap()
            .to_string()
            .contains("It takes no document without --pending."),
        "{stale:?}"
    );

    // What the parser holds is not decided again: no document and no run, or a run with
    // no reason, never reaches `decide`.
    assert_eq!(
        approve(&[]).unwrap_err().kind(),
        ErrorKind::MissingRequiredArgument
    );
    assert_eq!(
        approve(&["--stale"]).unwrap_err().kind(),
        ErrorKind::MissingRequiredArgument
    );
    assert_eq!(
        approve(&["--pending"]).unwrap_err().kind(),
        ErrorKind::MissingRequiredArgument
    );
}

#[test]
fn a_judgement_within_an_amendment_names_its_record_and_a_chosen_run_cannot() {
    let id = "0190a000-0000-7000-8000-000000000001";
    let amendment = Some(JudgementId::new(id.parse().unwrap()));
    let ApproveAsk::Named(requests) = approve(&["--amendment", id, "N-1"]).unwrap() else {
        panic!("documents named");
    };
    assert!(matches!(
        requests.first().judgement,
        Judgement::Approve { amendment: a, .. } if a == amendment
    ));
    match judge(&["deprecate", "--amendment", id, "N-1"]).unwrap() {
        Verb::Deprecate { amendment: a, .. } => assert_eq!(a, amendment),
        other => panic!("deprecate: {other:?}"),
    }
    match judge(&["retire", "--amendment", id, "N-1"]).unwrap() {
        Verb::Retire { amendment: a, .. } => assert_eq!(a, amendment),
        other => panic!("retire: {other:?}"),
    }
    // A run the rules choose judges nothing within an amendment: the parser refuses it.
    for run in [&["--stale"][..], &["--pending"][..]] {
        let error =
            approve(&[run, &["--amendment", id, "--reason", "x"][..]].concat()).unwrap_err();
        assert_eq!(
            error.kind(),
            ErrorKind::ArgumentConflict,
            "{run:?}: {error}"
        );
    }
    // An id that is no record's is refused as the arguments are read.
    let error = approve(&["--amendment", "nope", "N-1"]).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::ValueValidation);
    assert!(
        error.to_string().contains("is not the id of a record"),
        "{error}"
    );
    // `deny` and `revoke` take none.
    for verb in ["deny", "revoke"] {
        let error = judge(&[verb, "--amendment", id, "N-1", "--reason", "x"]).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::UnknownArgument, "{verb}: {error}");
    }
}

#[test]
fn amend_asks_the_documents_named_with_a_reason_and_amendments_reads_ids() {
    let Verb::Amend(Decided(request)) = judge(&["amend", "N-1", "N-2", "--reason", "r"]).unwrap()
    else {
        panic!("amend");
    };
    assert_eq!(
        request.refs.iter().cloned().collect::<Vec<_>>(),
        vec![reference("N-1"), reference("N-2")]
    );
    assert_eq!(request.reason.as_str(), "r");
    assert_eq!(
        judge(&["amend", "N-1"]).unwrap_err().kind(),
        ErrorKind::MissingRequiredArgument
    );
    assert_eq!(
        judge(&["amend", "--reason", "r"]).unwrap_err().kind(),
        ErrorKind::MissingRequiredArgument
    );

    let id = "0190a000-0000-7000-8000-000000000001";
    match read(&["amendments", id]).unwrap() {
        BooksCommand::Read(ReadCommand::Amendments { records }) => {
            assert_eq!(records, vec![JudgementId::new(id.parse().unwrap())]);
        }
        other => panic!("amendments: {other:?}"),
    }
    match read(&["amendments"]).unwrap() {
        BooksCommand::Read(ReadCommand::Amendments { records }) => assert!(records.is_empty()),
        other => panic!("amendments: {other:?}"),
    }
    assert_eq!(
        read(&["amendments", "nope"]).unwrap_err().kind(),
        ErrorKind::ValueValidation
    );
}

#[test]
fn withdraw_asks_records_as_a_set() {
    let first = "0190a000-0000-7000-8000-000000000001";
    let second = "0190a000-0000-7000-8000-000000000002";
    let WithdrawRequest {
        records, reason, ..
    } = withdraw(&[first, second, first, "--reason", "x"]).unwrap();
    // Each record is held once.
    assert_eq!(records.len(), 2);
    assert_eq!(reason.as_str(), "x");

    let error = withdraw(&["not-an-id", "--reason", "x"]).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::ValueValidation);
    assert!(
        error.to_string().contains("is not the id of a record"),
        "{error}"
    );

    // At least one record is required, and `--surplus` is no argument.
    assert_eq!(
        withdraw(&["--reason", "x"]).unwrap_err().kind(),
        ErrorKind::MissingRequiredArgument
    );
    assert_eq!(
        withdraw(&[first, "--surplus", "--reason", "x"])
            .unwrap_err()
            .kind(),
        ErrorKind::UnknownArgument
    );
}

#[test]
fn new_asks_a_file_of_lines_or_one_document() {
    let NewAsk::Lines { path } = new(&["--from", "-"]).unwrap() else {
        panic!("lines");
    };
    assert_eq!(path, "-");

    let NewAsk::One(request) = new(&["note", "--title", "t", "a=b"]).unwrap() else {
        panic!("one document");
    };
    assert_eq!(request.book.as_str(), "note");
    assert_eq!(
        request.entries,
        vec![
            ("title".to_owned(), EntryInput::Text("t".to_owned())),
            ("a".to_owned(), EntryInput::Text("b".to_owned())),
        ]
    );

    // What `new_request` refuses is refused as the arguments are read.
    let error = new(&["note", "+=x"]).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::ValueValidation);
    assert!(
        error.to_string().contains("names no entry before `+=`"),
        "{error}"
    );
    // The guide's placeholder, unfilled, is no book.
    let error = new(&["<book>", "--title", "t"]).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::ValueValidation);
    assert!(error.to_string().contains("book `<book>`: "), "{error}");
}

#[test]
fn revoke_takes_a_reason_and_the_other_decisions_may_have_none() {
    let error = judge(&["revoke", "N-1"]).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::MissingRequiredArgument);
    for args in [
        &["revoke", "N-1", "--reason", "x"][..],
        &["deny", "N-1"],
        &["deprecate", "N-1", "--successor", "N-2"],
        &["retire", "N-1"],
    ] {
        let verb = judge(args).unwrap_or_else(|error| panic!("{args:?}: {error}"));
        let JudgeRun::Decide(requests) = judge_run(verb).unwrap() else {
            panic!("{args:?}: a decision");
        };
        assert_eq!(requests.len(), 1, "{args:?}");
    }
    let verb = judge(&["revoke", "N-1", "--reason", "x"]).unwrap();
    let JudgeRun::Decide(requests) = judge_run(verb).unwrap() else {
        panic!("a decision");
    };
    assert!(matches!(
        &requests.first().judgement,
        Judgement::Revoke { reason } if reason.as_str() == "x"
    ));

    // The documents are one set of arguments: one help on the four verbs.
    let definition = args::command();
    let judge_command = definition.find_subcommand("judge").unwrap();
    let helps: Vec<String> = ["deny", "deprecate", "retire", "revoke"]
        .into_iter()
        .map(|verb| {
            judge_command
                .find_subcommand(verb)
                .and_then(|verb| {
                    verb.get_arguments()
                        .find(|arg| arg.get_id().as_str() == "references")
                })
                .and_then(|arg| arg.get_help())
                .unwrap_or_else(|| panic!("{verb}: no help for the documents"))
                .to_string()
        })
        .collect();
    assert!(helps.windows(2).all(|pair| pair[0] == pair[1]), "{helps:?}");
}

#[test]
fn the_ends_of_a_change_are_one_value_and_gate_names_its_documents_once() {
    let git = |since: &str, until: GitAfter| ChangeAsk::Git {
        since: since.to_owned(),
        until,
    };
    let trailers = |ends| GateAsk::Change {
        ends,
        named: NamedFrom::Trailers,
    };
    assert_eq!(gate(&[]).unwrap(), GateAsk::Tree);
    assert_eq!(
        gate(&["--since", "x"]).unwrap(),
        trailers(git("x", GitAfter::Default))
    );
    assert_eq!(
        gate(&["--since", "x", "--until", "v2"]).unwrap(),
        trailers(git("x", GitAfter::Commit("v2".to_owned())))
    );
    assert_eq!(
        gate(&["--since", "x", "--index"]).unwrap(),
        trailers(git("x", GitAfter::Index))
    );
    // A directory is carried as the path it is.
    assert_eq!(
        gate(&["--before", "../old dir"]).unwrap(),
        trailers(ChangeAsk::Files {
            before: PathBuf::from("../old dir"),
            after: FilesAfter::ProjectRoot,
        })
    );
    assert_eq!(
        gate(&["--before", "a", "--after", "b"]).unwrap(),
        trailers(ChangeAsk::Files {
            before: PathBuf::from("a"),
            after: FilesAfter::Dir(PathBuf::from("b")),
        })
    );

    // `--within` wins over the trailers: the references it names are the caller's.
    let GateAsk::Change {
        named: NamedFrom::Flag(refs),
        ..
    } = gate(&["--since", "x", "--within", "DEC-3, REQ-4"]).unwrap()
    else {
        panic!("references named");
    };
    assert_eq!(
        refs.refs().clone().into_vec(),
        [reference("DEC-3"), reference("REQ-4")]
    );
    // A value that holds no reference is refused as the arguments are read.
    let error = gate(&["--since", "x", "--within", ","]).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::ValueValidation);
    assert!(
        error.to_string().contains("were given no reference"),
        "{error}"
    );

    // `impact` and `contrast` get the same value from the same decision.
    let BooksCommand::AfterChange(AfterChangeCommand::Impact(Decided(ImpactAsk::Alone { ends }))) =
        read(&["impact", "--since", "x"]).unwrap()
    else {
        panic!("impact");
    };
    assert_eq!(ends, git("x", GitAfter::Default));
    // With documents named it is the other shape, which holds them and whether the
    // exit follows the gate.
    for (flags, follows) in [(&[][..], false), (&["--exit-code"][..], true)] {
        let line = [&["impact", "--since", "x", "--within", "DEC-3"][..], flags].concat();
        let BooksCommand::AfterChange(AfterChangeCommand::Impact(Decided(ImpactAsk::Within {
            ends,
            references,
            exit_code,
        }))) = read(&line).unwrap()
        else {
            panic!("impact within: {line:?}");
        };
        assert_eq!(ends, git("x", GitAfter::Default), "{line:?}");
        assert_eq!(references.into_vec(), [reference("DEC-3")], "{line:?}");
        assert_eq!(exit_code, follows, "{line:?}");
    }
    let BooksCommand::AfterChange(AfterChangeCommand::Contrast {
        way: Decided(ends), ..
    }) = read(&["contrast", "--before", "old"]).unwrap()
    else {
        panic!("contrast");
    };
    assert_eq!(
        ends,
        ChangeAsk::Files {
            before: PathBuf::from("old"),
            after: FilesAfter::ProjectRoot,
        }
    );
}

#[test]
fn an_end_left_out_is_the_default_and_one_written_is_kept() {
    let ends = |args: &[&str]| match read(&[&["impact"][..], args].concat()).unwrap() {
        BooksCommand::AfterChange(AfterChangeCommand::Impact(Decided(
            ImpactAsk::Alone { ends: asked } | ImpactAsk::Within { ends: asked, .. },
        ))) => asked,
        other => panic!("impact: {other:?}"),
    };
    let since = |until: GitAfter| ChangeAsk::Git {
        since: "x".to_owned(),
        until,
    };
    // An end left out is the default, and no revision is written in its place.
    assert_eq!(ends(&["--since", "x"]), since(GitAfter::Default));
    // An end written is kept as it was written, whatever it is: `HEAD` too is no
    // longer the same as none.
    assert_eq!(
        ends(&["--since", "x", "--until", "HEAD"]),
        since(GitAfter::Commit("HEAD".to_owned()))
    );
    assert_ne!(
        ends(&["--since", "x", "--until", "HEAD"]),
        ends(&["--since", "x"])
    );
    // `--index` is the index, whether or not `--until` is there to be read.
    assert_eq!(ends(&["--since", "x", "--index"]), since(GitAfter::Index));
    // The directory after, as the end after of Git is: left out, or written as it was.
    let files = |after: FilesAfter| ChangeAsk::Files {
        before: PathBuf::from("old"),
        after,
    };
    assert_eq!(ends(&["--before", "old"]), files(FilesAfter::ProjectRoot));
    assert_eq!(
        ends(&["--before", "old", "--after", "."]),
        files(FilesAfter::Dir(PathBuf::from(".")))
    );
}

#[test]
fn the_next_root_reads_the_root_asked() {
    use crate::args::RootAsk;
    use output::NextRoot;

    // No root asked: the commands of a `next` carry none.
    assert!(matches!(
        next_root(&RootAsk::CurrentDirectory),
        NextRoot::Current
    ));
    // A root asked is carried as typed, whatever it is: the current directory written
    // out is a root given.
    for typed in ["my dir", "."] {
        let asked = RootAsk::Given(PathBuf::from(typed));
        assert!(
            matches!(next_root(&asked), NextRoot::Given(text) if text == typed),
            "{typed}"
        );
    }
    // A root that is no UTF-8 text cannot be written in a command.
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let asked = RootAsk::Given(PathBuf::from(std::ffi::OsStr::from_bytes(b"dir\xff")));
        assert!(matches!(next_root(&asked), NextRoot::NotText));
    }
}

#[test]
fn a_time_argument_is_read_when_the_arguments_are_read_and_keeps_its_text() {
    let at = "2030-01-01T00:00:00Z";
    let BooksCommand::Read(ReadCommand::Stats { since: Some(since) }) =
        read(&["stats", "--since", at]).unwrap()
    else {
        panic!("stats with a time");
    };
    assert_eq!(since.at(), parse_time(at).unwrap());
    assert_eq!(since.text(), at);
    let BooksCommand::Read(ReadCommand::Stats { since: None }) = read(&["stats"]).unwrap() else {
        panic!("stats with no time");
    };
    // A text that is no time is refused by the parser, as a value is, for both.
    let error = read(&["stats", "--since", "never"]).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::ValueValidation);
    assert!(error.to_string().contains("never"), "{error}");
    let error = approve(&["N-1", "--until", "never"]).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::ValueValidation);
    assert!(error.to_string().contains("never"), "{error}");
}

#[test]
fn a_blank_reason_and_a_name_that_is_none_are_refused_by_the_parser() {
    let definition = args::command();
    let judge_command = definition.find_subcommand("judge").unwrap();
    let argument = |verb: &clap::Command, id: &str| {
        verb.get_arguments()
            .find(|arg| arg.get_id().as_str() == id)
            .cloned()
    };
    // clap reads a value with its parser as the value is met, before it checks what is
    // required, so a refusal of the value is the first error of a line that gives only it.
    // Any other error (a missing argument) means the value itself was read.
    let refused = |verb: &clap::Command, arg: &clap::Arg, value: &str| {
        let long = arg.get_long().expect("a reason and a name are options");
        match verb
            .clone()
            .try_get_matches_from([verb.get_name().to_owned(), format!("--{long}={value}")])
        {
            Err(error) if error.kind() == ErrorKind::ValueValidation => Err(error),
            _ => Ok(()),
        }
    };
    // The verbs and the arguments are read from the definition, none written by hand:
    // every verb with a reason, and every verb with who acts.
    let mut reasons = 0;
    let mut names = 0;
    for verb in judge_command.get_subcommands() {
        if let Some(reason) = argument(verb, "reason") {
            reasons += 1;
            let error = refused(verb, &reason, "  ").unwrap_err();
            assert_eq!(
                error.kind(),
                ErrorKind::ValueValidation,
                "{}",
                verb.get_name()
            );
            refused(verb, &reason, "why").unwrap();
        }
        for id in ["actor", "ran_by"] {
            if let Some(name) = argument(verb, id) {
                names += 1;
                let error = refused(verb, &name, " ").unwrap_err();
                assert_eq!(
                    error.kind(),
                    ErrorKind::ValueValidation,
                    "{} {id}",
                    verb.get_name()
                );
                refused(verb, &name, "someone").unwrap();
            }
        }
    }
    assert!(reasons > 1 && names > 1, "{reasons} reasons, {names} names");

    // And as a command line reads them.
    for args in [
        &["deny", "N-1", "--reason", "  "][..],
        &["deny", "N-1", "--actor", " "],
        &["deny", "N-1", "--ran-by", " "],
        &["revoke", "N-1", "--reason", " "],
    ] {
        let error = judge(args).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::ValueValidation, "{args:?}");
    }
    assert_eq!(
        judge(&["revoke", "N-1"]).unwrap_err().kind(),
        ErrorKind::MissingRequiredArgument
    );
}

#[test]
fn every_verb_has_one_help_for_who_acts() {
    let definition = args::command();
    let judge_command = definition.find_subcommand("judge").unwrap();
    for (id, variable) in [
        ("actor", whyshelf_infra::shelf::system::ACTOR_VAR),
        ("ran_by", whyshelf_infra::shelf::system::RAN_BY_VAR),
    ] {
        let helps: Vec<String> = judge_command
            .get_subcommands()
            .filter_map(|verb| verb.get_arguments().find(|arg| arg.get_id().as_str() == id))
            .map(|arg| arg.get_help().map(ToString::to_string).unwrap_or_default())
            .collect();
        assert!(helps.len() > 1, "{id}: {helps:?}");
        assert!(helps.windows(2).all(|pair| pair[0] == pair[1]), "{helps:?}");
        assert!(helps[0].contains(variable), "{id}: {helps:?}");
    }
}
