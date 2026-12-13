//! The README's table of commands and the manual's command block, rendered from the
//! definition of the command line (`args::command()`), and held to the docs by a test:
//! adding a command to the definition adds its row and its entry by blessing alone.
//!
//! What each command shows is the definition's, and nothing here states a command:
//!
//! | what | read from |
//! |---|---|
//! | the commands and their groups, in order | `args::grouped` |
//! | what a command does, in short (README row) | `get_about()`, the first paragraph of its doc |
//! | what a command does, whole (manual entry) | `get_long_about()`, else `get_about()` |
//! | how a command is typed | clap's `render_usage()` of the built command |
//! | an argument, with its relations | its name, and its long help when set, else its help; its possible values |
//!
//! A command that has verbs (`judge`) is listed by its verbs, each as a command of its
//! own. The two texts are generated between the markers `whyshelf:commands`, through
//! `whyshelf_test_support::bless::compare_or_bless`: this binary holds the one call on
//! `README.md`, on the manual that is its own and on `CONTRIBUTING.md`, whose two
//! examples are made from the marks of the command line (`doc_texts`); the lists of
//! the presets, the table of templates and the trailer are the call of `whyshelf`'s
//! `doc_lists`, in another test binary.
//!
//! The same call holds the manual's list of the command line's own refusals and
//! failures, between the markers `whyshelf:own-errors`: each case by its name, with
//! the word of its class and when it happens, written from their one declaration
//! (`books/own_error.rs`, by `books/own_error_list.rs`); and the manual's table of the
//! exit statuses, between the markers `whyshelf:exit-statuses`, written from the places
//! the statuses are made (by `books/exit_list.rs`).

use clap::{Arg, Command};
use whyshelf_test_support::bless::{Place, Target, compare_or_bless};
use whyshelf_test_support::help::added_by_clap;
use whyshelf_test_support::workspace;

use super::doc_texts;
use crate::args::{Group, grouped};

/// The columns the manual's block is wrapped at, not counting the `//! ` before each
/// line.
const WIDTH: usize = 88;

/// A command as the lists show it.
struct Entry {
    /// What is typed after the program's name to reach it: `judge approve`.
    name: String,
    /// Each form of its usage, as clap prints it, with no `Usage: ` before it.
    usage: Vec<String>,
    /// What it does, in short: the first paragraph of its doc.
    summary: String,
    /// What it does, whole: its long text, else its summary.
    text: String,
    /// Its arguments, in the order the definition gives them.
    args: Vec<ArgLine>,
}

/// An argument as the manual shows it.
struct ArgLine {
    /// How it is typed: `--since <SINCE>`, `<REFERENCES>...`.
    name: String,
    /// Its long help when it has one, else its help, each clause of a relation included.
    help: String,
    /// What it may take, each value with what it is: a hidden value is not here.
    values: Vec<(String, String)>,
}

/// The entries of `command`, which is reached by `prefix`: itself, or, when it has
/// verbs, each verb, as an entry of its own. A command clap adds (`help`) and a hidden
/// one are no verb.
fn entries(command: &Command, prefix: &str) -> Vec<Entry> {
    let name = if prefix.is_empty() {
        command.get_name().to_owned()
    } else {
        format!("{prefix} {}", command.get_name())
    };
    let verbs: Vec<&Command> = command
        .get_subcommands()
        .filter(|verb| !verb.is_hide_set() && !added_by_clap(verb.get_name()))
        .collect();
    if !verbs.is_empty() {
        return verbs
            .into_iter()
            .flat_map(|verb| entries(verb, &name))
            .collect();
    }
    vec![entry(command, name, false)]
}

/// The entry of a command called `name`; `on_root` when it is the program itself, which
/// shows the arguments every command takes.
fn entry(command: &Command, name: String, on_root: bool) -> Entry {
    let summary = command
        .get_about()
        .map(ToString::to_string)
        .unwrap_or_default();
    let text = command
        .get_long_about()
        .map(ToString::to_string)
        .unwrap_or_else(|| summary.clone());
    Entry {
        name,
        usage: usage_forms(command),
        summary,
        text,
        args: args_of(command, on_root),
    }
}

/// Each form of the usage clap prints for a built command: its `Usage: ` and the
/// indent of the forms after the first taken off.
fn usage_forms(command: &Command) -> Vec<String> {
    let usage = command.clone().render_usage().to_string();
    let usage = usage.strip_prefix("Usage: ").unwrap_or(&usage);
    usage
        .lines()
        .map(str::trim)
        .filter(|form| !form.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The arguments of a built command, positionals first in their order, then the others
/// in the order the definition gives them.
fn args_of(command: &Command, on_root: bool) -> Vec<ArgLine> {
    let mut args: Vec<&Arg> = command.get_arguments().collect();
    args.sort_by_key(|arg| {
        (
            arg.get_index().is_none(),
            arg.get_index(),
            arg.get_display_order(),
        )
    });
    args.into_iter()
        .filter_map(|arg| arg_line(arg, on_root))
        .collect()
}

/// An argument as the manual shows it; none for a hidden one, for the help and version
/// clap adds, and, off the root, for a global one (the root shows it).
fn arg_line(arg: &Arg, on_root: bool) -> Option<ArgLine> {
    let id = arg.get_id().as_str();
    if arg.is_hide_set() || id == "help" || id == "version" || (arg.is_global_set() && !on_root) {
        return None;
    }
    let help = arg
        .get_long_help()
        .or_else(|| arg.get_help())
        .map(ToString::to_string)
        .unwrap_or_default();
    let takes_values = arg.get_num_args().is_some_and(|range| range.takes_values());
    let values = if takes_values {
        arg.get_possible_values()
            .iter()
            .filter(|value| !value.is_hide_set())
            .map(|value| {
                (
                    value.get_name().to_owned(),
                    value
                        .get_help()
                        .map(ToString::to_string)
                        .unwrap_or_default(),
                )
            })
            .collect()
    } else {
        Vec::new()
    };
    Some(ArgLine {
        name: arg.to_string(),
        help,
        values,
    })
}

/// `text` broken into lines of at most `width` columns, each indented by `indent`
/// spaces. Words are kept whole (a longer one is a line of its own), and the white
/// space between them is one space.
fn wrap(text: &str, indent: usize, width: usize) -> Vec<String> {
    let pad = " ".repeat(indent);
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && indent + line.chars().count() + 1 + word.chars().count() > width {
            lines.push(format!("{pad}{line}"));
            line.clear();
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        lines.push(format!("{pad}{line}"));
    }
    lines
}

/// A cell of a table of the README: the text with its `|` kept from ending the cell.
fn cell(text: &str) -> String {
    text.replace('|', "\\|")
}

/// The README's tables, between its markers: one table for each group, headed by the
/// group, with a row for each command, a command with verbs by its verbs.
fn readme(groups: &[Group<'_>]) -> String {
    let tables: Vec<String> = groups
        .iter()
        .map(|group| {
            let mut lines = vec![format!("| `{}` | |", group.heading), "|---|---|".to_owned()];
            for command in &group.commands {
                for entry in entries(command, "") {
                    lines.push(format!("| `{}` | {} |", entry.name, cell(&entry.summary)));
                }
            }
            lines.join("\n")
        })
        .collect();
    format!("\n{}\n", tables.join("\n\n"))
}

/// The lines of an entry, its usage at `base` columns and the rest under it: its text,
/// then each argument with its help and its values.
fn lines_of(entry: &Entry, base: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for form in &entry.usage {
        let mut wrapped = wrap(form, base + 4, WIDTH);
        if let Some(first) = wrapped.first_mut() {
            *first = format!("{}{}", " ".repeat(base), first.trim_start());
        }
        lines.extend(wrapped);
    }
    for paragraph in entry.text.split("\n\n") {
        let wrapped = wrap(paragraph, base + 4, WIDTH);
        if !wrapped.is_empty() {
            lines.push(String::new());
            lines.extend(wrapped);
        }
    }
    if !entry.args.is_empty() {
        lines.push(String::new());
    }
    for arg in &entry.args {
        lines.extend(wrap(&arg.name, base + 4, WIDTH));
        lines.extend(wrap(&arg.help, base + 8, WIDTH));
        for (value, help) in &arg.values {
            let text = if help.is_empty() {
                format!("- {value}")
            } else {
                format!("- {value}: {help}")
            };
            lines.extend(wrap(&text, base + 8, WIDTH));
        }
    }
    lines
}

/// The manual's block, between its markers, as lines of a doc comment: the program,
/// then each group under its heading with its commands, a command with verbs by its
/// verbs. A fenced block of text.
fn manual(root: &Command, groups: &[Group<'_>]) -> String {
    let mut lines = lines_of(&entry(root, root.get_name().to_owned(), true), 0);
    for group in groups {
        lines.push(String::new());
        lines.push(format!("{}:", group.heading));
        for command in &group.commands {
            for entry in entries(command, "") {
                lines.push(String::new());
                lines.extend(lines_of(&entry, 2));
            }
        }
    }
    let body: Vec<String> = lines
        .iter()
        .map(|line| {
            if line.is_empty() {
                "//!".to_owned()
            } else {
                format!("//! {line}")
            }
        })
        .collect();
    format!("\n//! ```text\n{}\n//! ```\n", body.join("\n"))
}

/// The texts of the docs, each as a target between its markers: the two lists of
/// commands, rendered from the definition as `args::command()` builds it, the manual's
/// list of the command line's own refusals and failures, rendered from their
/// declaration, the manual's table of the exit statuses, rendered from the places they
/// are made, and the two examples of the guide for contributors, rendered from the
/// marks the command line reads ([`doc_texts`]).
fn targets() -> [Target; 5] {
    let mut root = crate::args::command();
    root.build();
    let groups = grouped(&root);
    let workspace = workspace();
    [
        Target {
            path: workspace.join("README.md"),
            place: Place::Between {
                open: "<!-- whyshelf:commands -->",
                close: "<!-- /whyshelf:commands -->",
            },
            rendered: readme(&groups),
        },
        Target {
            path: workspace.join("crates/whyshelf/src/lib.rs"),
            place: Place::Between {
                open: "//! <!-- whyshelf:commands -->",
                close: "//! <!-- /whyshelf:commands -->",
            },
            rendered: manual(&root, &groups),
        },
        Target {
            path: workspace.join("crates/whyshelf/src/lib.rs"),
            place: Place::Between {
                open: "//! <!-- whyshelf:own-errors -->",
                close: "//! <!-- /whyshelf:own-errors -->",
            },
            rendered: crate::books::own_error_list::manual_list(),
        },
        Target {
            path: workspace.join("crates/whyshelf/src/lib.rs"),
            place: Place::Between {
                open: "//! <!-- whyshelf:exit-statuses -->",
                close: "//! <!-- /whyshelf:exit-statuses -->",
            },
            rendered: crate::books::exit_list::manual_table(),
        },
        Target {
            path: workspace.join("CONTRIBUTING.md"),
            place: Place::Between {
                open: "<!-- whyshelf:new-example -->",
                close: "<!-- /whyshelf:new-example -->",
            },
            rendered: doc_texts::new_example(),
        },
    ]
}

#[test]
fn the_lists_of_commands_in_the_docs_are_generated_from_the_definition() {
    compare_or_bless(&targets());
}

/// A toy definition, built with clap's builder API alone: a command with a long text, a
/// command with verbs, a global argument, a hidden one, one with a long help, and one
/// with possible values, one of them hidden.
fn toy() -> Command {
    use clap::ArgAction;
    use clap::builder::{PossibleValue, PossibleValuesParser};

    Command::new("toy")
        .about("The toy")
        .disable_help_subcommand(true)
        .arg(
            Arg::new("root")
                .long("root")
                .value_name("DIR")
                .global(true)
                .help("The root of the toy."),
        )
        .subcommand(
            Command::new("plain")
                .about("Plain summary")
                .long_about("Plain summary\n\nThe whole text of plain, in a second paragraph.")
                .arg(
                    Arg::new("name")
                        .long("name")
                        .value_name("NAME")
                        .required(true)
                        .help("The short help.")
                        .long_help("The long help, which wins."),
                )
                .arg(
                    Arg::new("kind")
                        .long("kind")
                        .value_name("KIND")
                        .help("The kind.")
                        .value_parser(PossibleValuesParser::new([
                            PossibleValue::new("a").help("the a"),
                            PossibleValue::new("b").hide(true),
                        ])),
                )
                .arg(
                    Arg::new("secret")
                        .long("secret")
                        .action(ArgAction::SetTrue)
                        .hide(true)
                        .help("Hidden."),
                )
                .arg(
                    Arg::new("words")
                        .long("words")
                        .action(ArgAction::SetTrue)
                        .help("word ".repeat(60)),
                ),
        )
        .subcommand(
            Command::new("with")
                .about("A command with verbs")
                .subcommand_required(true)
                .subcommand(Command::new("one").about("One | pipe"))
                .subcommand(Command::new("two").about("Two")),
        )
}

#[test]
fn a_command_with_verbs_is_listed_by_its_verbs() {
    let mut root = toy();
    root.build();
    let groups = vec![Group {
        heading: "First",
        commands: root.get_subcommands().collect(),
    }];

    // The README: a row for each verb, the summary only, a `|` kept in its cell.
    let readme = readme(&groups);
    assert_eq!(
        readme,
        "\n| `First` | |\n|---|---|\n| `plain` | Plain summary |\n\
         | `with one` | One \\| pipe |\n| `with two` | Two |\n"
    );

    // The manual: the whole text, the long help in place of the help, the possible
    // values but for a hidden one, and no hidden, global or auto argument.
    let manual = manual(&root, &groups);
    assert!(manual.starts_with("\n//! ```text\n//! toy "), "{manual}");
    assert!(manual.ends_with("\n//! ```\n"), "{manual}");
    assert!(manual.contains("//!   toy with one"), "{manual}");
    assert!(manual.contains("//!   toy with two"), "{manual}");
    assert!(!manual.contains("toy with <COMMAND>"), "{manual}");
    assert!(manual.contains("The whole text of plain, in a second paragraph."));
    assert!(!readme.contains("The whole text of plain"));
    assert!(manual.contains("The long help, which wins."));
    assert!(!manual.contains("The short help."));
    assert!(manual.contains("- a: the a"), "{manual}");
    assert!(!manual.contains("- b"), "{manual}");
    assert!(!manual.contains("--secret"), "{manual}");
    assert!(!manual.contains("--help"), "{manual}");
    assert!(!manual.contains("--version"), "{manual}");
    assert_eq!(manual.matches("--root").count(), 1, "{manual}");

    // A required flag is in the usage clap prints.
    let usage = manual
        .lines()
        .find(|line| line.starts_with("//!   toy plain"))
        .unwrap_or_default();
    assert!(usage.contains("--name <NAME>"), "{manual}");

    // A long help is wrapped at `WIDTH`, and no line is longer.
    assert!(
        manual.lines().filter(|line| line.contains("word")).count() > 1,
        "{manual}"
    );
    for line in manual.lines() {
        let inside = line.strip_prefix("//!").unwrap_or(line);
        assert!(inside.chars().count() <= WIDTH + 1, "{line}");
        assert_eq!(line, line.trim_end(), "{line:?}");
    }
}
