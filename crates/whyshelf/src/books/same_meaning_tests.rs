//! Tests of the arguments of `judge same`: what clap takes, and what `judge_run`
//! makes of them.

use clap::Parser;

use crate::args::Cli;

use super::*;

const HASH: &str = "sha256:0000000000000000000000000000000000000000000000000000000000000001";

fn verb(args: &[&str]) -> Result<Verb, clap::Error> {
    let cli = Cli::try_parse_from([&["whyshelf", "judge", "same"], args].concat())?;
    match cli.command {
        BooksCommand::Judge(JudgeCommand::Judge(verb)) => Ok(verb),
        other => panic!("a judge command: {other:?}"),
    }
}

fn requests(args: &[&str]) -> Result<SameMeaningRun, OwnError> {
    match judge_run(verb(args).expect("the arguments parse"))? {
        JudgeRun::Same(run) => Ok(run),
        _ => panic!("a declaration"),
    }
}

#[test]
fn a_file_alone_is_enough_to_name() {
    let run = requests(&["--artifact", "tests/a.rs", "--reason", "formatting"]).unwrap();
    let whyshelf_core::app::shelf::SameSubjects::Each(about) = &run.subjects else {
        panic!("no --from: {run:?}");
    };
    assert_eq!(about.len(), 1);
    assert!(matches!(
        about.first(),
        whyshelf_core::app::shelf::SameMeaningAbout::Artifact(p) if p.as_str() == "tests/a.rs"
    ));
}

#[test]
fn nothing_named_or_no_reason_is_refused_by_the_parser() {
    assert!(verb(&["--reason", "typo"]).is_err());
    assert!(verb(&["FR-1"]).is_err());
}

#[test]
fn from_names_the_earlier_hash_of_one_target_only() {
    let one = requests(&["FR-1", "--from", HASH, "--reason", "typo"]).unwrap();
    let whyshelf_core::app::shelf::SameSubjects::From { from, .. } = &one.subjects else {
        panic!("one with --from: {one:?}");
    };
    assert_eq!(from.to_string(), HASH);

    for args in [
        &["FR-1", "FR-2", "--from", HASH, "--reason", "typo"][..],
        &[
            "FR-1",
            "--artifact",
            "tests/a.rs",
            "--from",
            HASH,
            "--reason",
            "typo",
        ][..],
    ] {
        // `--from` with more than one subject: the one refusal of the decision.
        let err = verb(args).unwrap_err();
        assert_eq!(
            err.kind(),
            clap::error::ErrorKind::ArgumentConflict,
            "{args:?}"
        );
        assert!(
            err.to_string()
                .contains("--from names the earlier hash of one document or file"),
            "{args:?}: {err}"
        );
    }
    // Its help says the same rule.
    let definition = crate::args::command();
    let from = definition
        .find_subcommand("judge")
        .and_then(|judge| judge.find_subcommand("same"))
        .and_then(|same| {
            same.get_arguments()
                .find(|arg| arg.get_id().as_str() == "from")
        })
        .unwrap();
    assert!(
        from.get_help()
            .unwrap()
            .to_string()
            .contains("for one document or file, when"),
        "{from:?}"
    );

    // A hash with no scheme is refused by the parser of `--from`, as the domain says it.
    let err = verb(&["FR-1", "--from", "v1", "--reason", "typo"]).unwrap_err();
    assert_eq!(err.kind(), clap::error::ErrorKind::ValueValidation);
    let text = err.to_string();
    assert!(text.contains("--from"), "{text}");
    assert!(
        text.contains(&whyshelf_core::domain::error::ValueError::HashPrefix.to_string()),
        "{text}"
    );
}
