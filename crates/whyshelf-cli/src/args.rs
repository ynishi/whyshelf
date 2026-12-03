//! The command line: the one description of the commands (help, the list of
//! commands and the checks of the arguments come from here).
//!
//! The commands are verbs at the top level, as one kind of thing (the documents of
//! the declared books) is all the tool works on; a group of commands is added only
//! when a second kind of thing needs one.
//!
//! The help lists the commands by the groups of [`GROUPS`], in the order of the work, one line each:
//! the first paragraph of the command's doc. clap gives a command one heading for
//! all its subcommands, so the list is a template ([`command`]) made from the groups,
//! with each name and line read from what clap derived; nothing here names a
//! command. The arguments are read through that one command ([`parse`]), and every
//! error, of the parser or of turning its matches into a [`Cli`], is formatted by
//! it, as clap's own parse formats its errors, so a wrong argument is told as
//! before.

use std::ffi::OsString;
use std::path::PathBuf;

use clap::{ArgMatches, Command, CommandFactory, FromArgMatches, Parser};

use crate::books::args::GROUPS;

/// whyshelf: documents a project declares, linked to one another and to the files they stand on.
#[derive(Debug, Parser)]
// No `help` command: only `--help` and `--version` answer in text, and every other
// argument is a command or a wrong request answered in JSON.
#[command(name = "whyshelf", version, disable_help_subcommand = true)]
pub struct Cli {
    /// The project root (default: the current directory).
    #[arg(long, global = true, value_name = "DIR")]
    pub root: Option<PathBuf>,
    /// What to do.
    #[command(subcommand)]
    pub command: crate::books::BooksCommand,
}

/// The command line as it is parsed: the definition clap derives, with the help in
/// the groups of [`GROUPS`].
pub fn command() -> Command {
    let definition = Cli::command();
    let template = grouped_help(&definition);
    definition.help_template(template)
}

/// The template of the help: the about and the usage, then each group of
/// [`GROUPS`] under its heading, each command with the first paragraph of its doc,
/// then the options, and where the guide is.
///
/// The names are those the function of each group adds (clap's, from the variants),
/// and each line is the about of the command of that name in `definition`. A `{`
/// in a template starts a tag, so none is written into it from a doc.
fn grouped_help(definition: &Command) -> String {
    let groups: Vec<(&str, Vec<String>)> = GROUPS
        .iter()
        .map(|(heading, add)| {
            let names = add(Command::new(""))
                .get_subcommands()
                .map(|command| command.get_name().to_owned())
                .collect();
            (*heading, names)
        })
        .collect();
    let width = groups
        .iter()
        .flat_map(|(_, names)| names)
        .map(String::len)
        .max()
        .unwrap_or(0);
    let mut text = String::from("{about}\n\n{usage-heading} {usage}\n");
    for (heading, names) in &groups {
        text.push_str(&format!("\n{heading}:\n"));
        for name in names {
            let about = definition
                .find_subcommand(name)
                .and_then(Command::get_about)
                .map(ToString::to_string)
                .unwrap_or_default()
                .replace(['{', '}'], "");
            text.push_str(&format!("  {name:<width$}  {about}\n"));
        }
    }
    text.push_str("\nOptions:\n{options}\n\nThe guide, in the order of the work: whyshelf guide | jq -r .text\n");
    text
}

/// The arguments read into a [`Cli`] through [`command`]: an error of the parser,
/// and one of turning its matches into a [`Cli`], each formatted by that command.
pub fn parse<I, T>(args: I) -> Result<Cli, clap::Error>
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let mut command = command();
    let matches = command
        .try_get_matches_from_mut(args)
        .map_err(|error| error.format(&mut command))?;
    read(&mut command, &matches)
}

/// The matches `command` made read into a [`Cli`]; an error, which clap makes with
/// no command to format it by, is formatted by `command`.
fn read(command: &mut Command, matches: &ArgMatches) -> Result<Cli, clap::Error> {
    Cli::from_arg_matches(matches).map_err(|error| error.format(command))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    /// The names of the commands, each with how many times it is there.
    fn counted<'a>(names: impl Iterator<Item = &'a str>) -> BTreeMap<String, usize> {
        let mut counts = BTreeMap::new();
        for name in names {
            *counts.entry(name.to_owned()).or_insert(0) += 1;
        }
        counts
    }

    #[test]
    fn the_groups_hold_every_command_once() {
        let grouped: Vec<Command> = GROUPS
            .iter()
            .map(|(_, add)| add(Command::new("")))
            .collect();
        let in_groups = counted(
            grouped
                .iter()
                .flat_map(|group| group.get_subcommands())
                .map(Command::get_name),
        );
        let definition = Cli::command();
        let defined = counted(definition.get_subcommands().map(Command::get_name));
        assert_eq!(in_groups, defined);
        assert!(in_groups.values().all(|count| *count == 1), "{in_groups:?}");
    }

    #[test]
    fn the_help_is_one_screen_of_short_lines_in_the_groups() {
        for help in [command().render_help(), command().render_long_help()] {
            let help = help.to_string();
            let lines: Vec<&str> = help.lines().collect();
            assert!(lines.len() <= 50, "{} lines:\n{help}", lines.len());
            for line in &lines {
                assert!(line.chars().count() <= 100, "{line}");
            }
            for (heading, _) in GROUPS {
                assert!(lines.contains(&format!("{heading}:").as_str()), "{help}");
            }
            for name in ["init", "status", "guide", "stale", "judge", "rekey"] {
                assert!(
                    lines.iter().any(|line| line.trim_start().starts_with(name)),
                    "{name}:\n{help}"
                );
            }
            assert!(help.contains("whyshelf guide | jq -r .text"), "{help}");
        }
    }

    #[test]
    fn help_and_version_are_the_only_text_and_the_rest_errors_of_the_parser() {
        use clap::error::ErrorKind;
        let kind = |args: &[&str]| {
            parse([&["whyshelf"][..], args].concat())
                .map(|_| ())
                .unwrap_err()
                .kind()
        };
        assert_eq!(kind(&["--help"]), ErrorKind::DisplayHelp);
        assert_eq!(kind(&["--version"]), ErrorKind::DisplayVersion);
        assert_eq!(
            kind(&[]),
            ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
        );
        assert_eq!(kind(&["bogus"]), ErrorKind::InvalidSubcommand);
        // A value its parser refuses: a link of a book with no `.`, a template that
        // is none.
        assert_eq!(
            kind(&[
                "judge", "exempt", "V-1", "--from", "nobook", "--reason", "x"
            ]),
            ErrorKind::ValueValidation
        );
        assert_eq!(
            kind(&["cover", "--link", "nobook"]),
            ErrorKind::ValueValidation
        );
        assert_eq!(
            kind(&["init", "--template", "nosuch"]),
            ErrorKind::InvalidValue
        );
        // `--since` of `stats` is read by the command, not by the parser.
        assert!(parse(["whyshelf", "stats", "--since", "not-a-time"]).is_ok());
    }

    #[test]
    fn an_error_of_reading_the_matches_is_formatted_by_the_command() {
        // Matches with no command, as the parser of a command that needs none makes
        // them: reading them into a `Cli` is refused, with an error clap made with no
        // command to format it by.
        let matches = command()
            .subcommand_required(false)
            .arg_required_else_help(false)
            .try_get_matches_from(["whyshelf"])
            .unwrap();
        let unformatted = Cli::from_arg_matches(&matches).unwrap_err();
        assert!(!unformatted.render().to_string().contains("Usage:"));
        let error = read(&mut command(), &matches).unwrap_err();
        let text = error.render().to_string();
        assert!(text.contains("Usage:"), "{text}");
        assert!(text.contains("whyshelf"), "{text}");
    }

    #[test]
    fn the_commands_parse_as_before_through_the_groups() {
        for args in [
            &["whyshelf", "stale", "--exit-code"][..],
            &[
                "whyshelf",
                "--root=books",
                "judge",
                "approve",
                "--stale",
                "--reason",
                "r",
            ],
            &["whyshelf", "new", "note", "--title", "t"],
            &["whyshelf", "guide", "tests"],
            &["whyshelf", "guide"],
            &["whyshelf", "fmt", "--check"],
            &["whyshelf", "impact", "--since", "HEAD~1"],
        ] {
            parse(args.iter().copied()).unwrap_or_else(|error| panic!("{args:?}: {error}"));
        }
    }
}
