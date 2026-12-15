//! The answer of `guide`: one topic of the guide, the commands in the order of the
//! work, as text a person reads (`text`, which `jq -r .text` prints) inside the
//! JSON every command answers with, and the commands it gives (`commands`).
//!
//! The text of each topic is a file of the command line (`books/guide/<topic>.txt`),
//! read at build time. It writes no command: where one goes it holds a mark,
//! `{{<mark>}}`, of a [`GuideCommand`] (the closed sets of topics and commands are
//! in `topic`), and [`guide`] puts there the command the builder of its verb makes
//! ([`next::guide_command`]),
//! the one that makes the commands `stale` gives, with a word in `<...>` for what a
//! person names. A mark that is no command fails the answer, and a test renders
//! every topic. Two kinds of mark are no command, and are put in as they are:
//!
//! - a text ([`TEXTS`]): the links of a verification to tests as the templates of
//!   `init` declare them ([`VERIFICATION_TESTS`]), the key of the trailer the gate
//!   reads the documents a change is meant for from ([`WITHIN_KEY`], as
//!   `{{within-key}}`), and the examples of the topic `adopt` (the declaration and the
//!   lines), which a test also reads;
//! - `{{topics}}`, the list of the topics, each with the command that opens it and
//!   what it is, made from [`GuideTopic`] in its order.
//!
//! The topics, their order and what each is are those of [`GuideTopic`]; `guide
//! --help` and the `topics` of an answer list them.

use clap::ValueEnum;
use schemars::JsonSchema;
use serde::Serialize;
use whyshelf_core::domain::shelf::change_gate::WITHIN_KEY;
use whyshelf_infra::shelf::init::VERIFICATION_TESTS;

use super::NextRoot;
use super::next;
use super::topic::{GuideCommand, GuideTopic};

/// The text of `topic`, with its marks.
fn source(topic: GuideTopic) -> &'static str {
    match topic {
        GuideTopic::Start => include_str!("../guide/start.txt"),
        GuideTopic::Adopt => include_str!("../guide/adopt.txt"),
        GuideTopic::Write => include_str!("../guide/write.txt"),
        GuideTopic::BeforeChange => include_str!("../guide/before-change.txt"),
        GuideTopic::AfterChange => include_str!("../guide/after-change.txt"),
        GuideTopic::Wide => include_str!("../guide/wide.txt"),
        GuideTopic::Tests => include_str!("../guide/tests.txt"),
        GuideTopic::Commits => include_str!("../guide/commits.txt"),
        GuideTopic::Project => include_str!("../guide/project.txt"),
    }
}

/// The mark a text writes `command` as, between `{{` and `}}`: the one place the
/// marks are written. The match is exhaustive, so a new command has a mark.
fn mark(command: GuideCommand) -> String {
    let fixed = match command {
        GuideCommand::InitSample => "init-sample",
        GuideCommand::Check => "check",
        GuideCommand::Map => "map",
        GuideCommand::Status => "status",
        GuideCommand::Trace => "trace",
        GuideCommand::Get => "get",
        GuideCommand::NewTitle => "new",
        GuideCommand::NewFrom => "new-from",
        GuideCommand::Approve => "approve",
        GuideCommand::ApprovePending => "approve-pending",
        GuideCommand::Reach => "reach",
        GuideCommand::ImpactWithin => "impact-within",
        GuideCommand::Stale => "stale",
        GuideCommand::StaleExitCode => "stale-exit-code",
        GuideCommand::Diff => "diff",
        GuideCommand::Same => "same",
        GuideCommand::SameArtifact => "same-artifact",
        GuideCommand::Moves => "moves",
        GuideCommand::Moved => "moved",
        GuideCommand::ApproveUntil => "approve-until",
        GuideCommand::ApproveStale => "approve-stale",
        GuideCommand::Units => "units",
        GuideCommand::Stats => "stats",
        GuideCommand::Cover => "cover",
        GuideCommand::Amend => "amend",
        GuideCommand::ApproveWithin => "approve-within",
        GuideCommand::Amendments => "amendments",
        GuideCommand::Gate => "gate",
        GuideCommand::Guide(topic) => return format!("guide-{}", topic.name()),
    };
    fixed.to_owned()
}

/// What a mark of a text stands for.
enum Mark {
    /// A command.
    Command(GuideCommand),
    /// A text of a file, put in as it is.
    Text(&'static str),
    /// The list of the topics, each with its command and what it is.
    Topics,
}

/// The marks that are a text put in as it is, each with its name: the one table of
/// them, which [`Mark::read`] reads.
const TEXTS: [(&str, &str); 4] = [
    ("verification-tests", VERIFICATION_TESTS),
    ("within-key", WITHIN_KEY),
    ("adopt-books", include_str!("../guide/adopt-books.toml")),
    ("adopt-lines", include_str!("../guide/adopt-lines.jsonl")),
];

/// The mark of [`Mark::Topics`].
const TOPICS_MARK: &str = "topics";

impl Mark {
    /// The mark `text` is, or none.
    fn read(text: &str) -> Option<Self> {
        if text == TOPICS_MARK {
            return Some(Self::Topics);
        }
        if let Some((_, put)) = TEXTS.iter().find(|(name, _)| *name == text) {
            return Some(Self::Text(put));
        }
        GuideCommand::all()
            .into_iter()
            .find(|command| mark(*command) == text)
            .map(Self::Command)
    }
}

/// A text of the guide that cannot be made: a text this whyshelf ships, so a test
/// renders every topic and none is met in a run.
#[derive(Debug)]
pub enum GuideError {
    /// A `{{` with no `}}` after it.
    Unclosed {
        /// The topic.
        topic: String,
    },
    /// A mark that is none of the guide's marks (a command, a text or the topics).
    UnknownMark {
        /// The topic.
        topic: String,
        /// The mark.
        mark: String,
    },
}

impl std::fmt::Display for GuideError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unclosed { topic } => {
                write!(
                    f,
                    "the guide's topic {topic} opens a mark it does not close"
                )
            }
            Self::UnknownMark { topic, mark } => write!(
                f,
                "the guide's topic {topic} has the mark {mark}, which the guide does not know"
            ),
        }
    }
}

impl std::error::Error for GuideError {}

/// A topic of the guide, by its name and what it is.
#[derive(Debug, Serialize, JsonSchema)]
pub struct TopicOut {
    /// Its name, as `guide <topic>` takes it.
    pub name: String,
    /// What it is.
    pub about: String,
}

/// The answer of `guide`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct GuideOut {
    /// The topic given.
    pub topic: String,
    /// Every topic, in the order of the work.
    pub topics: Vec<TopicOut>,
    /// The text, for a person to read (`jq -r .text`).
    pub text: String,
    /// The commands the text gives, as they are typed, each once, in the order they
    /// first come: each made from this command line, with the `--root` the run had,
    /// and a word in `<...>` for what a person names (`<doc>`, `<file>`). When that
    /// root is no UTF-8 text they carry no `--root` (they are not left out, as the
    /// commands of other answers are), and a line on stderr says so.
    pub commands: Vec<String>,
}

/// The command `command` as the builder of its verb writes it, which is also one of
/// the `commands` of the answer (each once, in the order they first come).
fn give(command: &GuideCommand, program: &str, commands: &mut Vec<String>) -> String {
    let line = next::guide_command(command, program);
    if !commands.contains(&line) {
        commands.push(line.clone());
    }
    line
}

/// The answer of `guide` for `topic`. `root` is the `--root` the run had, which each
/// command carries; one that is no UTF-8 text is left out of them, since the guide
/// is the same for every project.
pub fn guide(topic: GuideTopic, root: NextRoot<'_>) -> Result<GuideOut, GuideError> {
    let program = next::invocation(root).unwrap_or_else(next::program);
    let mut text = String::new();
    let mut commands: Vec<String> = Vec::new();
    let mut rest = source(topic);
    while let Some(start) = rest.find("{{") {
        text.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let end = after.find("}}").ok_or_else(|| GuideError::Unclosed {
            topic: topic.name(),
        })?;
        let mark = &after[..end];
        match Mark::read(mark) {
            Some(Mark::Command(command)) => {
                text.push_str(&give(&command, &program, &mut commands));
            }
            Some(Mark::Text(put)) => text.push_str(put),
            Some(Mark::Topics) => {
                let list: Vec<String> = GuideTopic::value_variants()
                    .iter()
                    .map(|topic| {
                        let line = give(&GuideCommand::Guide(*topic), &program, &mut commands);
                        format!("  {line}\n      {}", topic.about())
                    })
                    .collect();
                text.push_str(&list.join("\n"));
            }
            None => {
                return Err(GuideError::UnknownMark {
                    topic: topic.name(),
                    mark: mark.to_owned(),
                });
            }
        }
        rest = &after[end + 2..];
    }
    text.push_str(rest);
    Ok(GuideOut {
        topic: topic.name(),
        topics: GuideTopic::value_variants()
            .iter()
            .map(|t| TopicOut {
                name: t.name(),
                about: t.about(),
            })
            .collect(),
        text,
        commands,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_topic_renders_and_each_mark_is_a_command() {
        for topic in GuideTopic::value_variants() {
            let answer = guide(*topic, NextRoot::Current)
                .unwrap_or_else(|error| panic!("{topic:?}: {error}"));
            assert!(!answer.text.contains("{{"), "{topic:?}");
            assert!(!answer.text.contains("}}"), "{topic:?}");
            assert!(!answer.commands.is_empty(), "{topic:?}");
            assert_eq!(answer.topic, topic.name());
            assert_eq!(answer.topics.len(), GuideTopic::value_variants().len());
            for line in &answer.commands {
                assert!(answer.text.contains(line.as_str()), "{line}");
            }
        }
        // The start lists every topic: its command, then what it is, as the enum says.
        let start = guide(GuideTopic::Start, NextRoot::Current).unwrap();
        for topic in GuideTopic::value_variants() {
            let command = format!("whyshelf guide {}", topic.name());
            let item = format!("  {command}\n      {}", topic.about());
            assert!(start.text.contains(&item), "{item}: {}", start.text);
            assert!(start.commands.contains(&command), "{command}");
        }
    }

    #[test]
    fn each_command_of_the_guide_carries_the_root() {
        // That each parses is tested where they are built, in `next`.
        for topic in GuideTopic::value_variants() {
            let answer = guide(*topic, NextRoot::Given("books")).unwrap();
            for line in &answer.commands {
                assert!(line.starts_with("whyshelf --root=books "), "{line}");
            }
        }
        // A root that is no text is left out.
        let answer = guide(GuideTopic::Start, NextRoot::NotText).unwrap();
        assert!(
            answer.commands.iter().all(|line| !line.contains("--root")),
            "{:?}",
            answer.commands
        );
    }

    #[test]
    fn the_topic_tests_holds_the_links_the_templates_declare() {
        let answer = guide(GuideTopic::Tests, NextRoot::Current).unwrap();
        assert!(answer.text.contains(VERIFICATION_TESTS));
        // It gives the command that lists what a cover does not reach.
        assert!(
            answer.commands.contains(&"whyshelf check".to_owned()),
            "{:?}",
            answer.commands
        );
    }

    #[test]
    fn a_mark_is_read_as_its_command_and_nothing_else_is() {
        for command in GuideCommand::all() {
            assert!(
                matches!(Mark::read(&mark(command)), Some(Mark::Command(c)) if c == command),
                "{command:?}"
            );
        }
        // Each text of a file is read as itself, and no command has its name.
        let commands: Vec<String> = GuideCommand::all().into_iter().map(mark).collect();
        for (name, put) in TEXTS {
            assert!(
                matches!(Mark::read(name), Some(Mark::Text(read)) if read == put),
                "{name}"
            );
            assert!(!put.is_empty(), "{name}");
            assert!(!commands.contains(&name.to_owned()), "{name}");
        }
        let names: std::collections::BTreeSet<&str> = TEXTS.iter().map(|(name, _)| *name).collect();
        assert_eq!(names.len(), TEXTS.len());
        // The list of the topics is read as itself too, and is no command's mark.
        assert!(matches!(Mark::read(TOPICS_MARK), Some(Mark::Topics)));
        assert!(!commands.contains(&TOPICS_MARK.to_owned()));
        assert!(!names.contains(TOPICS_MARK));
        assert!(Mark::read("no-such-command").is_none());
    }

    #[test]
    fn the_guide_for_contributors_writes_the_key_of_the_trailer_the_gate_reads() {
        let answer = guide(GuideTopic::Project, NextRoot::Current).unwrap();
        assert!(
            answer
                .text
                .contains(&format!("`{WITHIN_KEY}: <doc>, <doc>`")),
            "{}",
            answer.text
        );
        assert!(matches!(Mark::read("within-key"), Some(Mark::Text(put)) if put == WITHIN_KEY));
    }

    #[test]
    fn every_command_is_listed_once_with_a_mark_of_its_own() {
        let all = GuideCommand::all();
        let marks: std::collections::BTreeSet<String> =
            all.iter().map(|command| mark(*command)).collect();
        assert_eq!(marks.len(), all.len(), "{all:?}");
        for topic in GuideTopic::value_variants() {
            assert!(all.contains(&GuideCommand::Guide(*topic)), "{topic:?}");
        }
    }
}
