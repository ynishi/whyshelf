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
//! command. The groups are walked in one place, `grouped`, which the help and the
//! lists of commands of the docs both read. The arguments are read through that one
//! command ([`parse`]), and every error, of the parser or of turning its matches
//! into a [`Cli`], is formatted by it, as clap's own parse formats its errors, so a
//! wrong argument is told as before.
//!
//! The relations among the arguments are stated once, beside the fields they relate
//! (see `relations`), and every reader of the definition meets them.

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::LazyLock;

use clap::{ArgMatches, Command, CommandFactory, FromArgMatches, Parser};

use whyshelf_core::domain::location::RelPath;

use crate::books::args::GROUPS;

#[cfg(test)]
mod command_lists;
pub(crate) mod decided;
#[cfg(test)]
mod doc_texts;
pub(crate) mod relations;

/// whyshelf: documents a project declares, linked to one another and to the files they stand on.
#[derive(Debug, Parser)]
// No `help` command: only `--help` and `--version` answer in text, and every other
// argument is a command or a wrong request answered in JSON.
#[command(name = "whyshelf", version, disable_help_subcommand = true)]
pub struct Cli {
    /// The project root; its help, as `--help` shows it, is `root_help`.
    #[arg(long, global = true, value_name = "DIR", help = root_help())]
    pub root: Option<PathBuf>,
    /// What to do.
    #[command(subcommand)]
    pub command: crate::books::BooksCommand,
}

/// The directory a run opens when no `--root` is given.
const CURRENT_DIRECTORY: &str = ".";

/// What is said of [`CURRENT_DIRECTORY`], in the help of `--root`.
///
/// What holds it: with no `--root`, the root asked is the current directory, whose
/// path is [`CURRENT_DIRECTORY`] (`the_root_is_the_current_directory_unless_given`).
const CURRENT_DIRECTORY_SAID: &str = "the current directory";

/// The help of `--root`, as `--help` shows it: what the root is, and what a run opens
/// when none is given ([`RootAsk::CurrentDirectory`]).
fn root_help() -> String {
    format!("The project root (default: {CURRENT_DIRECTORY_SAID}).")
}

/// What `--root` asked: the one place a root that was not given is told from one that
/// was. Whoever reads the root matches this, and none turns it back into an optional
/// path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RootAsk {
    /// No `--root` was given: the project is in the current directory.
    CurrentDirectory,
    /// `--root` was given, with this directory, as typed.
    Given(PathBuf),
}

impl From<Option<PathBuf>> for RootAsk {
    fn from(typed: Option<PathBuf>) -> Self {
        typed.map_or(Self::CurrentDirectory, Self::Given)
    }
}

impl RootAsk {
    /// The directory a run opens: the one place the current directory is written.
    pub fn path(&self) -> PathBuf {
        match self {
            Self::CurrentDirectory => PathBuf::from(CURRENT_DIRECTORY),
            Self::Given(dir) => dir.clone(),
        }
    }
}

/// The command line as it is parsed: the definition clap derives, with each conflict
/// said in the help of the arguments it relates, and the help in the groups of
/// [`GROUPS`].
pub fn command() -> Command {
    let definition = relations::with_conflicts(Cli::command());
    let template = grouped_help(&definition);
    definition.help_template(template)
}

/// The definition of the command line, built once: what [`found`] reads.
static DEFINITION: LazyLock<Command> = LazyLock::new(Cli::command);

/// The words of a command or of one of its arguments, from the command line's own
/// definition, when it has what is asked: the names of the subcommands along `path`
/// joined by a space (the program's name for no path), or, with `argument`, the long
/// name of the argument with that id (the name of its field) of the command at `path`,
/// as `--name`. The commands an answer gives and the keys of the answers that flags ask
/// for are written with it.
pub(crate) fn found(path: &[&str], argument: Option<&str>) -> Option<String> {
    let mut command = &*DEFINITION;
    let mut names = Vec::new();
    for step in path {
        command = command.find_subcommand(step)?;
        names.push(command.get_name());
    }
    match argument {
        None if path.is_empty() => Some(command.get_name().to_owned()),
        None => Some(names.join(" ")),
        Some(id) => command
            .get_arguments()
            .find(|argument| argument.get_id().as_str() == id)
            .and_then(|argument| argument.get_long())
            .map(|long| format!("--{long}")),
    }
}

/// A group of the commands: its heading, and its commands in the order of the group.
struct Group<'a> {
    /// The heading the help shows the group under.
    heading: &'static str,
    /// The commands of the group, as the definition holds them.
    commands: Vec<&'a Command>,
}

/// The groups of [`GROUPS`] in order, each with the commands of `definition` that its
/// entry adds, in the order it adds them: the one walk of the groups. A name the
/// definition lacks is left out, and `the_groups_hold_every_command_once` fails on it.
fn grouped(definition: &Command) -> Vec<Group<'_>> {
    GROUPS
        .iter()
        .map(|row| {
            let names: Vec<String> = (row.add)(Command::new(""))
                .get_subcommands()
                .map(|command| command.get_name().to_owned())
                .collect();
            Group {
                heading: row.heading,
                commands: names
                    .iter()
                    .filter_map(|name| definition.find_subcommand(name))
                    .collect(),
            }
        })
        .collect()
}

/// The template of the help: the about and the usage, then each group of
/// [`GROUPS`] under its heading, each command with the first paragraph of its doc,
/// then the options, then the section `What you want to do:` ([`wants_lines`]), and
/// where the guide is.
///
/// The names and the lines are those of [`grouped`]: each line is the about of the
/// command. A `{` in a template starts a tag, so none is written into it from a doc.
fn grouped_help(definition: &Command) -> String {
    let groups = grouped(definition);
    let width = groups
        .iter()
        .flat_map(|group| &group.commands)
        .map(|command| command.get_name().len())
        .max()
        .unwrap_or(0);
    let mut text = String::from("{about}\n\n{usage-heading} {usage}\n");
    for group in &groups {
        text.push_str(&format!("\n{}:\n", group.heading));
        for command in &group.commands {
            let name = command.get_name();
            let about = command
                .get_about()
                .map(ToString::to_string)
                .unwrap_or_default()
                .replace(['{', '}'], "");
            text.push_str(&format!("  {name:<width$}  {about}\n"));
        }
    }
    text.push_str("\nOptions:\n");
    text.push_str(&options_lines(definition));
    text.push_str("\n\nWhat you want to do:\n");
    text.push_str(&wants_lines());
    text.push_str("\nThe guide, in the order of the work: whyshelf guide | jq -r .text\n");
    text
}

/// The lines of the section `What you want to do:` of the help: each a want and the way
/// whyshelf does it, or that it leaves it to a filter or a script of the project's own,
/// or that it cannot yet (with the issue that tracks it). Written by a person, as the
/// link between a want and its way is a matter of meaning; the words of the ways are
/// read where they are defined, not written again (DEC-162): the names of the commands
/// and of their flags, and the names of the values of `--from` and `--actor`, from the
/// definition of the command line ([`said`], [`said_value`]), the name of the
/// environment variable from its constant, and the path of the declaration from its
/// constant. The words of the declaration and the values that only show the shape
/// (`F=V`, `F`) are written here. Each way that is a command starts with the program's name. A `{` that
/// is no tag of the template is written as it is.
fn wants_lines() -> String {
    let actor_var = whyshelf_infra::shelf::system::ACTOR_VAR;
    let declaration = RelPath::from(whyshelf_infra::shelf::BOOKS_FILE);
    let declaration = declaration.as_str();
    let [
        program,
        new,
        from,
        approve,
        actor,
        status,
        where_,
        with,
        without,
    ] = WANTED.map(|(path, argument)| said(path, argument));
    let [from_value, actor_value] =
        WANTED_VALUES.map(|(path, argument)| said_value(path, argument));
    [
        format!(
            "Keep the keys you already have (FR-12) -> key = {{ prefix = \"FR\" }} in {declaration}"
        ),
        format!("Bring many records in at once -> {program} {new} {from} {from_value}, a file of JSON lines"),
        format!(
            "Approve where there is no Git -> {program} {approve} {actor} {actor_value} or {actor_var}"
        ),
        format!(
            "List items by a field's value -> {program} {status} {where_} F=V, {with} F, {without} F"
        ),
        format!(
            "A field required when closed -> {program} {status} {where_} status=closed {without} F (#499)"
        ),
        format!(
            "Check the keys written in a text -> a script of your own over {program} {status} (#498)"
        ),
        "Enum words in another language -> not yet (#497)".to_owned(),
    ]
    .iter()
    .map(|line| format!("  {line}\n"))
    .collect()
}

/// The commands and the flags [`wants_lines`] reads, as the arguments of [`found`], in
/// the order it names them: the program, `new`, `new --from`, `judge approve`,
/// `judge approve --actor`, `status`, and the flags `--where`, `--with` and `--without`
/// of `status`.
const WANTED: [(&[&str], Option<&str>); 9] = [
    (&[], None),
    (&["new"], None),
    (&["new"], Some("from")),
    (&["judge", "approve"], None),
    (&["judge", "approve"], Some("actor")),
    (&["status"], None),
    (&["status"], Some("wheres")),
    (&["status"], Some("withs")),
    (&["status"], Some("withouts")),
];

/// The words of a command or of one of its arguments, as [`found`] reads them from the
/// definition. A name the definition lacks stops the program, as no name is written here
/// to stand in for it; `the_names_of_the_wants_are_found` fails first.
fn said(path: &[&str], argument: Option<&str>) -> String {
    found(path, argument)
        .unwrap_or_else(|| panic!("the definition of the command line lacks {path:?} {argument:?}"))
}

/// The arguments whose values [`wants_lines`] names, as the arguments of
/// [`value_named`], in the order it names them: the value of `--from` of `new` and the
/// value of `--actor` of `judge approve`.
const WANTED_VALUES: [(&[&str], &str); 2] = [(&["new"], "from"), (&["judge", "approve"], "actor")];

/// The name of the value of the argument with the id `argument` (the name of its field)
/// of the command at `path`, as clap shows it in a usage (`<NAME>`), when the definition
/// of the command line has that argument and it names its value.
fn value_named(path: &[&str], argument: &str) -> Option<String> {
    let mut command = &*DEFINITION;
    for step in path {
        command = command.find_subcommand(step)?;
    }
    let name = command
        .get_arguments()
        .find(|arg| arg.get_id().as_str() == argument)?
        .get_value_names()?
        .first()?;
    Some(format!("<{name}>"))
}

/// The name of the value of an argument, as [`value_named`] reads it from the
/// definition. A value the definition does not name stops the program, as [`said`] does
/// for a name; `the_names_of_the_wants_are_found` fails first.
fn said_value(path: &[&str], argument: &str) -> String {
    value_named(path, argument).unwrap_or_else(|| {
        panic!("the definition of the command line names no value of {path:?} {argument:?}")
    })
}

/// The options of the top-level command, one line each, as clap writes them in the
/// short help: two spaces, the short and the long name (four spaces for no short), the
/// names of the values, padded to the longest, two spaces, and the help. Written here,
/// not by the tag `{options}`, because clap's long help puts each help on a line of its
/// own with a blank line between, and the top-level command has no long help of its
/// own, so `--help` shows the short help and both read the same.
///
/// The arguments are those of `definition` built, `--help` and `--version` with them,
/// each name and help read from what clap holds; nothing here names an option. The
/// lines go into a help template, where `{` starts a tag, so a brace of a help is left
/// out, as it is from the about of each command.
fn options_lines(definition: &Command) -> String {
    let mut built = definition.clone();
    built.build();
    let specs: Vec<(String, String)> = built
        .get_arguments()
        .filter(|arg| !arg.is_hide_set() && !arg.is_positional())
        .map(|arg| {
            let mut spec = match arg.get_short() {
                Some(short) => format!("-{short}, "),
                None => "    ".to_owned(),
            };
            if let Some(long) = arg.get_long() {
                spec.push_str(&format!("--{long}"));
            }
            if arg.get_action().takes_values() {
                for name in arg.get_value_names().unwrap_or_default() {
                    spec.push_str(&format!(" <{name}>"));
                }
            }
            let help = arg
                .get_help()
                .map(ToString::to_string)
                .unwrap_or_default()
                .replace(['{', '}'], "");
            (spec, help)
        })
        .collect();
    let width = specs
        .iter()
        .map(|(spec, _)| spec.chars().count())
        .max()
        .unwrap_or(0);
    specs
        .iter()
        .map(|(spec, help)| format!("  {spec:<width$}  {help}"))
        .collect::<Vec<_>>()
        .join("\n")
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
/// no command to format it by, is formatted by the command the matches reached (a
/// refusal of what a command's arguments ask shows that command's usage, as clap's
/// own refusals do), or by `command` when they reached none.
fn read(command: &mut Command, matches: &ArgMatches) -> Result<Cli, clap::Error> {
    Cli::from_arg_matches(matches).map_err(|error| error.format(&mut reached(command, matches)))
}

/// The deepest command of `command` that `matches` name, as the parse that made them
/// built it (so its usage names the whole path), or `command` itself. A copy: it only
/// formats an error.
fn reached(command: &Command, matches: &ArgMatches) -> Command {
    let mut reached = command;
    let mut at = matches;
    while let Some((name, sub)) = at.subcommand() {
        match reached.find_subcommand(name) {
            Some(next) => {
                reached = next;
                at = sub;
            }
            None => break,
        }
    }
    reached.clone()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use whyshelf_test_support::help::{self, HelpGroup};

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
        let definition = Cli::command();
        let groups = grouped(&definition);
        // Each group holds the commands its entry of `GROUPS` adds, in its order.
        assert_eq!(groups.len(), GROUPS.len());
        for (group, row) in groups.iter().zip(GROUPS) {
            let heading = row.heading;
            assert_eq!(group.heading, heading);
            let added: Vec<String> = (row.add)(Command::new(""))
                .get_subcommands()
                .map(|command| command.get_name().to_owned())
                .collect();
            let held: Vec<&str> = group
                .commands
                .iter()
                .map(|command| command.get_name())
                .collect();
            assert_eq!(held, added, "{heading}");
        }
        // And every command of the definition is in exactly one group.
        let in_groups = counted(
            groups
                .iter()
                .flat_map(|group| &group.commands)
                .map(|command| command.get_name()),
        );
        let defined = counted(definition.get_subcommands().map(Command::get_name));
        assert_eq!(in_groups, defined);
        assert!(in_groups.values().all(|count| *count == 1), "{in_groups:?}");
    }

    #[test]
    fn the_help_is_short_lines_in_the_groups() {
        for help in [command().render_help(), command().render_long_help()] {
            let help = help.to_string();
            let lines: Vec<&str> = help.lines().collect();
            for line in &lines {
                assert!(line.chars().count() <= 100, "{line}");
            }
            let definition = command();
            for group in grouped(&definition) {
                assert!(
                    lines.contains(&format!("{}:", group.heading).as_str()),
                    "{help}"
                );
                for named in &group.commands {
                    let name = named.get_name();
                    assert!(
                        lines.iter().any(|line| line.trim_start().starts_with(name)),
                        "{name}:\n{help}"
                    );
                }
            }
            assert!(help.contains("whyshelf guide | jq -r .text"), "{help}");
        }
    }

    #[test]
    fn the_names_of_the_wants_are_found() {
        for (path, argument) in WANTED {
            assert!(
                found(path, argument).is_some(),
                "the definition lacks {path:?} {argument:?}"
            );
        }
        for (path, argument) in WANTED_VALUES {
            assert!(
                value_named(path, argument).is_some(),
                "the definition names no value of {path:?} {argument:?}"
            );
        }
    }

    /// The options are written by `options_lines`, not clap's `{options}`, because the
    /// top-level command has no long help of its own, so `--help` shows the short help
    /// and both read the same; this holds the copy to the lines clap itself renders in
    /// the short form.
    #[test]
    fn the_options_of_the_help_are_the_lines_clap_renders_in_the_short_help() {
        let definition = relations::with_conflicts(Cli::command());
        let ours = options_lines(&definition);
        let clap = definition
            .clone()
            .help_template("{options}")
            .render_help()
            .to_string();
        let ours: Vec<&str> = ours.lines().collect();
        let clap: Vec<&str> = clap.lines().collect();
        assert_eq!(ours, clap);
        assert!(!ours.is_empty());
    }

    /// Each group as a heading and the names of its commands.
    fn named(groups: &[HelpGroup]) -> Vec<(String, Vec<String>)> {
        groups
            .iter()
            .map(|group| (group.heading.clone(), group.commands.clone()))
            .collect()
    }

    #[test]
    fn the_help_reads_back_as_the_groups_it_was_made_from() {
        let definition = command();
        let made: Vec<(String, Vec<String>)> = grouped(&definition)
            .iter()
            .map(|group| {
                let names = group
                    .commands
                    .iter()
                    .map(|command| command.get_name().to_owned())
                    .collect();
                (group.heading.to_owned(), names)
            })
            .collect();
        for help in [command().render_help(), command().render_long_help()] {
            let help = help.to_string();
            assert_eq!(named(&help::groups(&help)), made, "{help}");
        }
    }

    #[test]
    fn the_help_of_judge_reads_back_as_its_verbs_and_clap_adds_only_what_the_reader_leaves_out() {
        // The definition before clap builds it holds no command of clap's.
        let definition = Cli::command();
        let mut built = command();
        built.build();
        let with_verbs: Vec<&Command> = built
            .get_subcommands()
            .filter(|command| command.has_subcommands())
            .collect();
        assert!(!with_verbs.is_empty());
        for command in with_verbs {
            let name = command.get_name();
            let declared: Vec<String> = definition
                .find_subcommand(name)
                .unwrap_or_else(|| panic!("{name} is not in the definition"))
                .get_subcommands()
                .map(|verb| verb.get_name().to_owned())
                .collect();
            for verb in command.get_subcommands().map(Command::get_name) {
                if !declared.iter().any(|held| held.as_str() == verb) {
                    assert!(
                        help::added_by_clap(verb),
                        "{name} {verb}: only the build has it, and it is not clap's"
                    );
                }
            }
            let help = command.clone().render_help().to_string();
            let read: Vec<String> = help::groups(&help)
                .into_iter()
                .flat_map(|group| group.commands)
                .filter(|verb| !help::added_by_clap(verb))
                .collect();
            assert_eq!(read, declared, "{help}");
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
            kind(&["cover", "--link", "nobook"]),
            ErrorKind::ValueValidation
        );
        assert_eq!(
            kind(&["init", "--template", "nosuch"]),
            ErrorKind::InvalidValue
        );
        // A time the parser reads: `--since` of `stats` and `--until` of `judge approve`.
        assert_eq!(
            kind(&["stats", "--since", "not-a-time"]),
            ErrorKind::ValueValidation
        );
        assert_eq!(
            kind(&["judge", "approve", "F-1", "--until", "not-a-time"]),
            ErrorKind::ValueValidation
        );
        assert_eq!(
            kind(&["stats", "--since", "2026-11-11T00:00:00"]),
            ErrorKind::ValueValidation
        );
        assert!(parse(["whyshelf", "stats", "--since", "2026-11-11"]).is_ok());
    }

    #[test]
    fn the_root_is_the_current_directory_unless_given() {
        let asked = |args: &[&str]| {
            RootAsk::from(
                parse([&["whyshelf"][..], args].concat())
                    .unwrap_or_else(|error| panic!("{args:?}: {error}"))
                    .root,
            )
        };
        assert_eq!(asked(&["stale"]), RootAsk::CurrentDirectory);
        assert_eq!(
            asked(&["--root=books", "stale"]),
            RootAsk::Given(PathBuf::from("books"))
        );
        // A root that is written as the current directory is a root given.
        assert_eq!(
            asked(&["--root", ".", "stale"]),
            RootAsk::Given(PathBuf::from("."))
        );
        assert_eq!(RootAsk::CurrentDirectory.path(), PathBuf::from("."));
        assert_eq!(
            RootAsk::Given(PathBuf::from("books")).path(),
            PathBuf::from("books")
        );
        // The help says what a run opens when none is given.
        let definition = command();
        let root = definition
            .get_arguments()
            .find(|arg| arg.get_id().as_str() == "root")
            .expect("the argument --root");
        let help = root.get_help().expect("a help of --root").to_string();
        assert!(help.contains(CURRENT_DIRECTORY_SAID), "{help}");
        assert!(root.get_long_help().is_none());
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
        // A refusal of what a command's arguments ask shows that command's usage.
        let error = parse([
            "whyshelf", "judge", "approve", "--stale", "N-1", "--reason", "x",
        ])
        .map(|_| ())
        .unwrap_err();
        let text = error.render().to_string();
        assert!(text.contains("Usage: whyshelf judge approve "), "{text}");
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
