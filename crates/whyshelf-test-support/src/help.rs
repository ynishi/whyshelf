//! The commands a help lists, read back from its text: the one reader of the help
//! the command line prints, for the tests that run the binary and for the test that
//! holds it to the definition it was made from.

/// The line that starts the usage, which is no group.
const USAGE: &str = "Usage:";

/// The line that starts the options, which ends the groups.
const OPTIONS: &str = "Options:";

/// What a line that names a command starts with: two spaces, and then no space.
const COMMAND_INDENT: &str = "  ";

/// The command clap adds to a command with subcommands.
const CLAP_HELP: &str = "help";

/// A group of a help: its heading, and the names of its commands in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelpGroup {
    /// The heading, without its `:`.
    pub heading: String,
    /// The names of its commands, in the order the help lists them.
    pub commands: Vec<String>,
}

/// The groups of `text`: a line `Heading:` with no space before it starts a group,
/// `Usage:` and `Options:` excepted; a line of exactly two spaces then a character
/// that is no space names a command by its first word (a wrapped line, indented
/// deeper, names none); `Options:` ends them.
pub fn groups(text: &str) -> Vec<HelpGroup> {
    let mut groups: Vec<HelpGroup> = Vec::new();
    for line in text.lines() {
        if line == OPTIONS {
            break;
        }
        if let Some(heading) = line.strip_suffix(':')
            && !line.starts_with(char::is_whitespace)
            && line != USAGE
        {
            groups.push(HelpGroup {
                heading: heading.to_owned(),
                commands: Vec::new(),
            });
            continue;
        }
        if let Some(rest) = line.strip_prefix(COMMAND_INDENT)
            && !rest.starts_with(char::is_whitespace)
            && let Some(group) = groups.last_mut()
            && let Some(name) = rest.split_whitespace().next()
        {
            group.commands.push(name.to_owned());
        }
    }
    groups
}

/// Whether `name` is the command clap adds to a command with subcommands (`help`),
/// which is clap's and no command of the definition.
pub fn added_by_clap(name: &str) -> bool {
    name == CLAP_HELP
}

#[cfg(test)]
mod tests {
    use super::{HelpGroup, groups};

    #[test]
    fn a_command_line_is_two_spaces_then_a_word() {
        let text = "The toy: what it does.\n\
                    \n\
                    Usage: toy [OPTIONS] <COMMAND>\n\
                    \x20      toy other\n\
                    Usage:\n\
                    \x20 toy  No command: no group is open\n\
                    \n\
                    First:\n\
                    \x20 one    The first command\n\
                    \x20        of two lines\n\
                    \x20 two    The second\n\
                    \n\
                    A second group:\n\
                    \x20 three  The third\n\
                    \n\
                    Options:\n\
                    \x20 four   No command\n\
                    After:\n\
                    \x20 five   No command either\n";
        assert_eq!(
            groups(text),
            [
                HelpGroup {
                    heading: "First".to_owned(),
                    commands: vec!["one".to_owned(), "two".to_owned()],
                },
                HelpGroup {
                    heading: "A second group".to_owned(),
                    commands: vec!["three".to_owned()],
                },
            ]
        );
    }
}
