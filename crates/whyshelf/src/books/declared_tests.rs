//! Tests of the answers the commands declare where they are defined: each row is read
//! with the command clap makes from its variant, every flag of an answer is an argument
//! with a long, and every key is one of its own and names a command of the definition.

use std::collections::BTreeSet;

use clap::{Command, Subcommand};

use super::answers::{ERROR_KEY, FlagAnswer, Own};
use super::args::{
    AfterChangeCommand, GROUPS, JudgeCommand, ReadCommand, RepairCommand, StartCommand, Verb,
    declared,
};
use crate::args::found;

/// The function that adds the commands of an enum to a command (clap's).
type Add = fn(Command) -> Command;

/// The names of the commands `add` adds, in the order it adds them.
fn names(add: fn(Command) -> Command) -> Vec<String> {
    add(Command::new(""))
        .get_subcommands()
        .map(|command| command.get_name().to_owned())
        .collect()
}

/// The name clap's derive gives the command of a variant of this ident when none is
/// written: the ident in kebab case (the derive's default `rename_all`). Written in
/// this test alone: clap is the one that names a command.
fn kebab(ident: &str) -> String {
    let mut name = String::new();
    for (place, letter) in ident.chars().enumerate() {
        if letter.is_uppercase() {
            if place > 0 {
                name.push('-');
            }
            name.extend(letter.to_lowercase());
        } else {
            name.push(letter);
        }
    }
    name
}

/// Every flag answer of the declarations, with the path of its command: of each command
/// of each group, and of each verb of a command with verbs, each command read with the
/// row at its place.
fn flags() -> Vec<(Vec<String>, &'static FlagAnswer)> {
    let mut all = Vec::new();
    for row in GROUPS {
        for (command, answer) in (row.add)(Command::new(""))
            .get_subcommands()
            .zip(row.answers)
        {
            let path = vec![command.get_name().to_owned()];
            if let Own::Verbs { add, verbs, .. } = answer.own {
                for (verb, answer) in add(Command::new("")).get_subcommands().zip(verbs) {
                    let mut here = path.clone();
                    here.push(verb.get_name().to_owned());
                    all.extend(answer.flag.iter().map(|flag| (here.clone(), flag)));
                }
            }
            all.extend(answer.flag.iter().map(|flag| (path.clone(), flag)));
        }
    }
    all
}

/// The words of a path, as `found` reads them.
fn words(path: &[String]) -> Vec<&str> {
    path.iter().map(String::as_str).collect()
}

#[test]
fn every_row_is_paired_with_the_command_of_its_variant() {
    // Each enum the declarations are made from: its idents and the function that adds
    // its commands (clap's).
    let enums: [(&[&str], Add); 6] = [
        (StartCommand::VARIANTS, StartCommand::augment_subcommands),
        (ReadCommand::VARIANTS, ReadCommand::augment_subcommands),
        (
            AfterChangeCommand::VARIANTS,
            AfterChangeCommand::augment_subcommands,
        ),
        (JudgeCommand::VARIANTS, JudgeCommand::augment_subcommands),
        (RepairCommand::VARIANTS, RepairCommand::augment_subcommands),
        (Verb::VARIANTS, Verb::augment_subcommands),
    ];
    // The command at each place is the one clap makes from the variant at that place,
    // and there are as many commands as variants.
    for (variants, add) in enums {
        let named: Vec<String> = variants.iter().map(|ident| kebab(ident)).collect();
        assert_eq!(names(add), named, "{variants:?}");
    }
    // Each group's rows are as many as its commands, and its enum is one of those above.
    for row in GROUPS {
        let added = names(row.add);
        assert_eq!(added.len(), row.answers.len(), "{}", row.heading);
        assert!(
            enums.iter().any(|(_, add)| names(*add) == added),
            "the enum of the group {} is not read by this test",
            row.heading
        );
    }
}

#[test]
fn every_flag_of_an_answer_is_an_argument_with_a_long() {
    let mut ids = 0;
    for (path, flag) in flags() {
        for &id in flag.ids {
            ids += 1;
            assert!(
                found(&words(&path), Some(id)).is_some(),
                "{path:?}: `{id}` is no argument with a long"
            );
        }
    }
    assert!(ids > 0, "no flag of an answer was read");
    // So every answer is listed, the answers of the flags among them.
    if let Err(error) = declared() {
        panic!("{error}");
    }
}

#[test]
fn the_keys_of_the_answers_are_one_each_and_each_names_a_command() {
    let declared = declared().unwrap_or_else(|error| panic!("{error}"));
    let keys: BTreeSet<&str> = declared
        .outputs
        .iter()
        .map(|answer| answer.key.as_str())
        .collect();
    assert_eq!(keys.len(), declared.outputs.len(), "a key is there twice");
    assert!(keys.contains(ERROR_KEY));
    for answer in &declared.outputs {
        for by in &answer.given_by {
            assert!(
                found(&words(by), None).is_some(),
                "{}: {by:?} is no command",
                answer.key
            );
        }
        if answer.key == ERROR_KEY {
            continue;
        }
        let command = answer
            .key
            .split(" --")
            .next()
            .unwrap_or_default()
            .split(' ')
            .collect::<Vec<_>>();
        assert!(
            found(&command, None).is_some(),
            "{} names no command",
            answer.key
        );
        assert!(
            !answer.given_by.is_empty(),
            "{} is given by no command",
            answer.key
        );
    }
    for (key, _) in &declared.inputs {
        assert!(keys.contains(key.as_str()), "{key} is read, but no answer");
    }
}

// The command declared `schemas` answers what its marker declares, `SchemasOut`, which
// only the schemas are; the dispatch of `schema` prints a `SchemasOut` through its
// marker, so it builds only while that command is the one declared so.
#[test]
fn one_command_answers_the_schemas_and_gives_no_keyed_answer() {
    let mut schemas = Vec::new();
    for row in GROUPS {
        for (name, answer) in names(row.add).into_iter().zip(row.answers) {
            if matches!(answer.own, Own::Schemas) {
                schemas.push(name);
            }
        }
    }
    assert_eq!(schemas.len(), 1, "commands declared `schemas`: {schemas:?}");
    let declared = declared().unwrap_or_else(|error| panic!("{error}"));
    for answer in &declared.outputs {
        assert!(
            !answer.given_by.contains(&schemas),
            "{} is an answer of {schemas:?}, which answers the schemas",
            answer.key
        );
    }
}
