//! What each command writes, held whole by snapshots (DEC-170): the help of the root,
//! and for every command its help, its refusal of an option it does not know and an
//! answer on a small project; and the errors of requests. A snapshot is the exit
//! status, the standard output and the standard error of one run, so a change of a
//! field, an order, a help line or a message shows as the diff of a file. An output that
//! does not end with a line end says so on a line of its own, and the snapshot ends with
//! `--- end`, so that the end of the standard error is held too (insta trims the end of
//! a snapshot).
//!
//! The commands are read from the help (`common::help_groups`), never listed here: the
//! commands of the root help, and the commands under the heading `Commands` of each
//! one's own help. The runs of the reading commands are `common::RUNS`, through
//! `common::reads`. What the writing commands and the commands that need a revision are
//! run with, and the requests that fail, are the tables of this file, each row a
//! command and the arguments it is run with.
//!
//! Three projects are made: the small one (a vocabulary, a book of notes, N-1 on the
//! file `src.txt`, N-2 on N-1) for the reads, the requests and the writes; the same
//! made a Git repository with one commit, for the commands that read two revisions; an
//! empty directory, for `init`. Each run is made as `tester`, with Git kept apart and
//! its messages in one language (`LC_ALL=C`).
//!
//! What is not the same from one run to the next is replaced, by one `Redactor` for
//! each snapshot, so that the numbers of a snapshot do not depend on another. What the
//! test itself wrote (the identifiers and dates of the texts of the project, and the
//! arguments of the run) is kept, and so are the examples of a time the binary gives in
//! its help and its errors (`time_forms`). In this order:
//!
//! 1. the project's root and its Git home, each as given and as the system spells it
//!    (`[root]`, `[git-home]`): they are in a temporary directory;
//! 2. a `sha256:` hash (`[sha256-N]`): the hash of a text that holds a value of the
//!    run is not the same either;
//! 3. an identifier that the test did not write (`[id-N]`): the records and the
//!    documents a run makes;
//! 4. a Git commit id (`[commit-N]`): the commit holds the ledger, whose records hold
//!    identifiers and times of the run;
//! 5. a time (`[time]`) and a date (`[date]`) the test did not write, and every epoch
//!    time in milliseconds (`[millis]`, a number of 13 digits);
//! 6. a span of time: every value of a field `…_ms`, and a span of an hour or more as a
//!    drawing writes it (`[span]`), which runs from a time the test wrote (that of an
//!    identifier) to the time of the run; and the padding of the heads of a table of such spans
//!    (`median`, `p90`, `max`), two spaces each, for it follows the width of the spans
//!    drawn under them (`798h 5m`, `798h 39m`, `1000h 0m`);
//! 7. the version of the package (`[version]`), so that a release does not change a
//!    snapshot;
//! 8. the text of an error of the system, with its number (`[os-error]`): the system
//!    words it, and another system words the same error otherwise.
//!
//! `N` is the order of the first appearance of the value in the snapshot. The answer of
//! `schema` is the JSON Schemas of every file and answer, which `file_shapes.rs` and the
//! unit tests of the answers check: each is shown as `[schema]`, and what stays is which
//! files, inputs and outputs it declares.
//!
//! One `Shot` is one snapshot, and `Shot::name` the one place its name is made. Two
//! tests keep the set whole: every command of the help has an answer held and every
//! row of the tables names a command of the help, and no file of `tests/snapshots` is
//! left that no test takes. How a snapshot is accepted:
//! CONTRIBUTING.md, "Snapshots of the answers".

mod common;

use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::fs;
use std::iter::once;
use std::path::Path;
use std::process::{Command, Output};
use std::sync::LazyLock;

use regex::{Captures, Regex};
use serde_json::Value;

use common::{Project, apart_from_git, declare_tester, git_home, help_groups, reads, succeeded};
use whyshelf::infra::shelf::system::time_forms;

/// The declaration of the project: a vocabulary, and a book of notes that stand on
/// one another and on files.
const BOOKS: &str = r#"[[vocabulary]]
name = "topics"
words = ["answer", "change"]

[[book]]
name = "note"
dir = "notes"
key = { prefix = "N" }
[[book.field]]
name = "title"
type = "text"
required = true
[[book.field]]
name = "about"
type = { tags = "topics" }
[[book.link]]
name = "on"
target = "note"
means = "depends"
[[book.link]]
name = "files"
target = "artifact"
space = "file"
means = "depends"
"#;

/// The note N-1, on the file `src.txt`.
const NOTE_1: &str = "---\nid: \"01a1c4f0-0000-7000-8000-000000000001\"\nkey: \"N-1\"\ntitle: \"Note 1\"\nabout: [answer]\nfiles: [src.txt]\n---\nThe body.\n";

/// The note N-1, on the file `moved.txt`, where `src.txt` went.
const NOTE_1_MOVED: &str = "---\nid: \"01a1c4f0-0000-7000-8000-000000000001\"\nkey: \"N-1\"\ntitle: \"Note 1\"\nabout: [answer]\nfiles: [moved.txt]\n---\nThe body.\n";

/// The note N-2, on N-1.
const NOTE_2: &str = "---\nid: \"01a1c4f0-0000-7000-8000-000000000002\"\nkey: \"N-2\"\ntitle: \"Note 2\"\non: [N-1]\n---\nThe body.\n";

/// The file `src.txt` as it is first written.
const SRC: &str = "one\n";

/// The file `src.txt` once it is edited.
const SRC_EDITED: &str = "two\n";

/// An identifier that no record has, as a request names one.
const NO_RECORD: &str = "01a1c4f0-0000-7000-8000-000000000099";

/// What the texts of the project hold that the test wrote, and so what a snapshot keeps.
const WRITTEN: &[&str] = &[BOOKS, NOTE_1, NOTE_1_MOVED, NOTE_2, SRC, SRC_EDITED];

/// An argument of a row that stands for the identifier of the record the answer of the
/// run before made, put in when the command is run.
const LAST_RECORD: &str = "LAST_RECORD";

/// A command with the arguments it is run with.
struct Row {
    /// The words of the command, as the help names it.
    command: &'static [&'static str],
    /// The arguments it is run with.
    args: &'static [&'static str],
}

/// A step of the writing commands, in order, on one project.
enum Step {
    /// The file (relative to the project) is written with this text.
    Write(&'static str, &'static str),
    /// The file is renamed.
    Rename(&'static str, &'static str),
    /// The command is run, and its answer held.
    Run(Row),
}

/// The commands that read two revisions, run on the repository.
const REVISIONS: &[Row] = &[
    Row {
        command: &["impact"],
        args: &["--since", "HEAD"],
    },
    Row {
        command: &["contrast"],
        args: &["--since", "HEAD"],
    },
    Row {
        command: &["gate"],
        args: &["--since", "HEAD"],
    },
];

/// The same commands asked for a revision that is not one.
const REVISION_REQUESTS: &[Row] = &[
    Row {
        command: &["impact"],
        args: &["--since", "no-such-revision"],
    },
    Row {
        command: &["contrast"],
        args: &["--since", "no-such-revision"],
    },
    Row {
        command: &["gate"],
        args: &["--since", "no-such-revision"],
    },
];

/// `init`, run on an empty directory.
const INIT: &[Row] = &[Row {
    command: &["init"],
    args: &[],
}];

/// The commands that write, in the order that makes each answer what it is.
const WRITES: &[Step] = &[
    Step::Run(Row {
        command: &["judge", "approve"],
        args: &["N-1"],
    }),
    Step::Run(Row {
        command: &["judge", "amend"],
        args: &["N-1", "--reason", "a word changes"],
    }),
    Step::Write("src.txt", SRC_EDITED),
    Step::Run(Row {
        command: &["judge", "same"],
        args: &["--artifact", "src.txt", "--reason", "a word changed"],
    }),
    Step::Rename("src.txt", "moved.txt"),
    Step::Write("notes/N-1.md", NOTE_1_MOVED),
    Step::Run(Row {
        command: &["judge", "moved"],
        args: &["src.txt", "moved.txt", "--reason", "renamed"],
    }),
    Step::Run(Row {
        command: &["judge", "deny"],
        args: &["N-2"],
    }),
    Step::Run(Row {
        command: &["judge", "revoke"],
        args: &["N-2", "--reason", "asked again"],
    }),
    Step::Run(Row {
        command: &["judge", "deprecate"],
        args: &["N-2"],
    }),
    Step::Run(Row {
        command: &["judge", "retire"],
        args: &["N-2"],
    }),
    Step::Run(Row {
        command: &["judge", "withdraw"],
        args: &["--reason", "made by mistake", LAST_RECORD],
    }),
    Step::Run(Row {
        command: &["rekey"],
        args: &["N-2", "--key", "N-7"],
    }),
    Step::Run(Row {
        command: &["fmt"],
        args: &[],
    }),
    Step::Run(Row {
        command: &["new"],
        args: &["note", "--title", "A new note"],
    }),
];

/// The requests that fail for what they ask, beyond the options a command refuses. The
/// standard input of a run is closed, so `--draft -` is a draft of no word.
const REQUESTS: &[Row] = &[
    Row {
        command: &["get"],
        args: &["N-9"],
    },
    Row {
        command: &["trace"],
        args: &["N-9"],
    },
    Row {
        command: &["reach"],
        args: &["N-9"],
    },
    Row {
        command: &["diff"],
        args: &["N-9"],
    },
    Row {
        command: &["rekey"],
        args: &["N-9"],
    },
    Row {
        command: &["stats"],
        args: &["--since", "never"],
    },
    Row {
        command: &["vocabulary"],
        args: &["nope"],
    },
    Row {
        command: &["guide"],
        args: &["nope"],
    },
    Row {
        command: &["new"],
        args: &["nobook"],
    },
    Row {
        command: &["related"],
        args: &[],
    },
    Row {
        command: &["related"],
        args: &["N-9"],
    },
    Row {
        command: &["related"],
        args: &["N-1", "--tag", "answer"],
    },
    Row {
        command: &["related"],
        args: &["--draft", "-", "--tag", "nope"],
    },
    Row {
        command: &["related"],
        args: &["--draft", "no-such-draft.md"],
    },
    Row {
        command: &["judge", "approve"],
        args: &["N-9"],
    },
    Row {
        command: &["judge", "withdraw"],
        args: &["--reason", "x", NO_RECORD],
    },
    Row {
        command: &["judge", "approve"],
        args: &["--amendment", NO_RECORD, "N-1"],
    },
    Row {
        command: &["judge", "amend"],
        args: &["N-2", "--reason", "x"],
    },
    Row {
        command: &["amendments"],
        args: &[NO_RECORD],
    },
    Row {
        command: &[],
        args: &[],
    },
    Row {
        command: &[],
        args: &["bogus"],
    },
];

/// What a snapshot holds the run of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// The help of a command, or of the root.
    Help,
    /// An option the command does not know.
    Refused,
    /// An answer to a request that is met.
    Answer,
    /// The error of a request that is not met.
    Request,
}

impl Kind {
    /// The word that starts the name of a snapshot of this kind.
    fn word(self) -> &'static str {
        match self {
            Kind::Help => "help",
            Kind::Refused => "refused",
            Kind::Answer => "answer",
            Kind::Request => "request",
        }
    }
}

/// One snapshot: a run of the binary, as its kind, its command and its arguments.
#[derive(Clone, Debug)]
struct Shot {
    /// What the run is of.
    kind: Kind,
    /// The words of the command, none for the root.
    command: Vec<String>,
    /// The arguments after the command, as the table that made the shot writes them.
    args: Vec<String>,
}

impl Shot {
    /// The name of the snapshot, the one place it is made: the word of the kind, the
    /// command and the arguments, lowercased, each run of other characters than
    /// letters and digits one `_`, none at the ends.
    fn name(&self) -> String {
        let words = once(self.kind.word())
            .chain(self.command.iter().map(String::as_str))
            .chain(self.args.iter().map(String::as_str))
            .collect::<Vec<_>>()
            .join(" ");
        NOT_NAME
            .replace_all(&words.to_ascii_lowercase(), "_")
            .trim_matches('_')
            .to_owned()
    }

    /// The arguments the binary is run with.
    fn argv(&self) -> Vec<String> {
        let tail = match self.kind {
            Kind::Help => owned(&["--help"]),
            Kind::Refused => owned(&["--no-such-option"]),
            Kind::Answer | Kind::Request => self.args.clone(),
        };
        self.command.iter().cloned().chain(tail).collect()
    }
}

impl Row {
    /// The row as a snapshot of this kind.
    fn shot(&self, kind: Kind) -> Shot {
        Shot {
            kind,
            command: owned(self.command),
            args: owned(self.args),
        }
    }
}

/// The words as owned strings.
fn owned(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_owned()).collect()
}

/// What is not a letter or a digit, in a name.
static NOT_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^a-z0-9]+").unwrap());

/// A hash the binary writes.
static SHA256: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"sha256:[0-9a-f]{64}").unwrap());

/// An identifier of a record or a document.
static UUID: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\b").unwrap()
});

/// A Git object id.
static COMMIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b[0-9a-f]{40}\b").unwrap());

/// An RFC 3339 time.
static TIME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d+)?(?:Z|[+-]\d{2}:\d{2})").unwrap()
});

/// A date.
static DATE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b\d{4}-\d{2}-\d{2}\b").unwrap());

/// An epoch time in milliseconds.
static MILLIS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b\d{13}\b").unwrap());

/// A span of time in milliseconds, as the field of an answer holds it.
static SPAN_FIELD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"("\w+_ms": )-?\d+"#).unwrap());

/// A span of time of an hour or more, as a drawing writes it.
static SPAN_DRAWN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"-?\b\d+h \d+m\b").unwrap());

/// The heads of a table of spans, with the padding before each, which follows the width
/// of the spans drawn under them.
static SPAN_HEADS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r" +median +p90 +max").unwrap());

/// The version of the package, as a whole word.
static VERSION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"\b{}\b",
        regex::escape(env!("CARGO_PKG_VERSION"))
    ))
    .unwrap()
});

/// The text of an error of the system as Rust writes it: the words, then `(os error N)`.
/// The words start after a quote, a colon and its space, or a line start, so the text
/// before them stays.
static OS_ERROR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"[^"\n:\s][^"\n:]*\(os error -?\d+\)"#).unwrap());

/// What is not the same from one run to the next, replaced in one snapshot: the one
/// place that judges what varies and how it is shown.
struct Redactor {
    /// The paths of the run, longest first, each with its mark.
    paths: Vec<(String, &'static str)>,
    /// The identifiers, times and dates the test wrote, which stay.
    written: BTreeSet<String>,
    /// The hashes seen, in the order they first appeared.
    hashes: Vec<String>,
    /// The identifiers seen that the test did not write, in that order.
    ids: Vec<String>,
    /// The Git commit ids seen, in that order.
    commits: Vec<String>,
}

impl Redactor {
    /// A redactor for a snapshot of runs on `project`, keeping the identifiers, times
    /// and dates of the texts in `written`.
    fn new(project: &Project, written: &[&str]) -> Self {
        let mut paths: Vec<(String, &'static str)> = Vec::new();
        let home = git_home(&project.0);
        for (path, mark) in [(&home, "[git-home]"), (&project.0, "[root]")] {
            for form in [fs::canonicalize(path).ok(), Some(path.clone())]
                .into_iter()
                .flatten()
            {
                let form = form.display().to_string();
                if !paths.iter().any(|(known, _)| *known == form) {
                    paths.push((form, mark));
                }
            }
        }
        paths.sort_by_key(|(path, _)| Reverse(path.len()));
        let mut kept = BTreeSet::new();
        for text in written {
            for regex in [&*UUID, &*TIME, &*DATE] {
                kept.extend(regex.find_iter(text).map(|found| found.as_str().to_owned()));
            }
        }
        Self {
            paths,
            written: kept,
            hashes: Vec::new(),
            ids: Vec::new(),
            commits: Vec::new(),
        }
    }

    /// `text` with what varies replaced, in the order the module docs give.
    fn redact(&mut self, text: &str) -> String {
        let mut text = text.to_owned();
        for (path, mark) in &self.paths {
            text = text.replace(path.as_str(), mark);
        }
        text = SHA256
            .replace_all(&text, |caps: &Captures<'_>| {
                format!("[sha256-{}]", number(&mut self.hashes, &caps[0]))
            })
            .into_owned();
        text = UUID
            .replace_all(&text, |caps: &Captures<'_>| {
                if self.written.contains(&caps[0]) {
                    caps[0].to_owned()
                } else {
                    format!("[id-{}]", number(&mut self.ids, &caps[0]))
                }
            })
            .into_owned();
        text = COMMIT
            .replace_all(&text, |caps: &Captures<'_>| {
                format!("[commit-{}]", number(&mut self.commits, &caps[0]))
            })
            .into_owned();
        text = replace_unless_written(&TIME, &text, &self.written, "[time]");
        text = replace_unless_written(&DATE, &text, &self.written, "[date]");
        text = MILLIS.replace_all(&text, "[millis]").into_owned();
        text = SPAN_FIELD.replace_all(&text, "${1}[span]").into_owned();
        text = SPAN_DRAWN.replace_all(&text, "[span]").into_owned();
        text = SPAN_HEADS
            .replace_all(&text, "  median  p90  max")
            .into_owned();
        text = VERSION.replace_all(&text, "[version]").into_owned();
        OS_ERROR.replace_all(&text, "[os-error]").into_owned()
    }
}

/// The place of `value` among `seen`, from 1, that it is added to when it is new.
fn number(seen: &mut Vec<String>, value: &str) -> usize {
    match seen.iter().position(|old| old == value) {
        Some(at) => at + 1,
        None => {
            seen.push(value.to_owned());
            seen.len()
        }
    }
}

/// `text` with each match of `regex` that is not among `written` replaced by `mark`.
fn replace_unless_written(
    regex: &Regex,
    text: &str,
    written: &BTreeSet<String>,
    mark: &str,
) -> String {
    regex
        .replace_all(text, |caps: &Captures<'_>| {
            if written.contains(&caps[0]) {
                caps[0].to_owned()
            } else {
                mark.to_owned()
            }
        })
        .into_owned()
}

/// Every command of the help, in order, each followed by its own commands: the commands
/// of the root help, and for each the commands under the heading `Commands` of its help.
fn commands(project: &Project) -> Vec<Vec<String>> {
    let mut commands = Vec::new();
    for group in help_groups(project, &["--help"]) {
        for command in group.commands {
            let own: Vec<String> = help_groups(project, &[command.as_str(), "--help"])
                .into_iter()
                .filter(|group| group.heading == "Commands")
                .flat_map(|group| group.commands)
                .collect();
            commands.push(vec![command.clone()]);
            commands.extend(own.into_iter().map(|sub| vec![command.clone(), sub]));
        }
    }
    commands
}

/// The help of the root and of every command.
fn help_shots(commands: &[Vec<String>]) -> Vec<Shot> {
    once(Vec::new())
        .chain(commands.iter().cloned())
        .map(|command| Shot {
            kind: Kind::Help,
            command,
            args: Vec::new(),
        })
        .collect()
}

/// The refusal of an option no command knows, for every command.
fn refused_shots(commands: &[Vec<String>]) -> Vec<Shot> {
    commands
        .iter()
        .map(|command| Shot {
            kind: Kind::Refused,
            command: command.clone(),
            args: Vec::new(),
        })
        .collect()
}

/// The runs that read, as `common::reads` gives them, each as its command (the longest
/// of its first words that is a command) and the rest.
fn read_shots(project: &Project, commands: &[Vec<String>]) -> Vec<Shot> {
    reads(project)
        .into_iter()
        .map(|run| {
            let at = (1..=run.len())
                .rev()
                .find(|&at| commands.iter().any(|command| command[..] == run[..at]))
                .unwrap_or_else(|| panic!("{run:?} starts with no command of the help"));
            Shot {
                kind: Kind::Answer,
                command: run[..at].to_vec(),
                args: run[at..].to_vec(),
            }
        })
        .collect()
}

/// The answers of the commands that read two revisions.
fn revision_shots() -> Vec<Shot> {
    REVISIONS.iter().map(|row| row.shot(Kind::Answer)).collect()
}

/// The errors of the same commands asked for a revision that is not one.
fn revision_request_shots() -> Vec<Shot> {
    REVISION_REQUESTS
        .iter()
        .map(|row| row.shot(Kind::Request))
        .collect()
}

/// The answer of `init`.
fn init_shots() -> Vec<Shot> {
    INIT.iter().map(|row| row.shot(Kind::Answer)).collect()
}

/// The answers of the writing commands, in the order the steps run them.
fn write_shots() -> Vec<Shot> {
    WRITES
        .iter()
        .filter_map(|step| match step {
            Step::Run(row) => Some(row.shot(Kind::Answer)),
            Step::Write(..) | Step::Rename(..) => None,
        })
        .collect()
}

/// The errors of the requests that fail for what they ask.
fn request_shots() -> Vec<Shot> {
    REQUESTS.iter().map(|row| row.shot(Kind::Request)).collect()
}

/// Every snapshot the tests of this file take: the one place that says which must exist.
fn all_shots(project: &Project) -> Vec<Shot> {
    let commands = commands(project);
    [
        help_shots(&commands),
        refused_shots(&commands),
        read_shots(project, &commands),
        revision_shots(),
        revision_request_shots(),
        init_shots(),
        write_shots(),
        request_shots(),
    ]
    .concat()
}

/// The small project: its declaration, N-1 on `src.txt`, N-2 on N-1.
fn fixture(name: &str) -> Project {
    let project = Project::with(name, BOOKS, NOTE_1);
    project.write("notes/N-2.md", NOTE_2);
    project.write("src.txt", SRC);
    project
}

/// N-1 approved.
fn approve(project: &Project) {
    succeeded(&project.run(&["judge", "approve", "N-1"]));
}

/// `src.txt` edited, so that the approval of N-1 is stale.
fn edit(project: &Project) {
    project.write("src.txt", SRC_EDITED);
}

/// The small project made a Git repository with one commit.
fn commit_all(project: &Project) {
    let git = |args: &[&str]| {
        let status = apart_from_git(&mut Command::new("git"), &project.0)
            .arg("-C")
            .arg(&project.0)
            .args(args)
            .status()
            .expect("git runs");
        assert!(status.success(), "git {args:?}");
    };
    git(&["-c", "init.defaultBranch=main", "init", "-q"]);
    git(&["add", "-A"]);
    git(&[
        "-c",
        "user.name=tester",
        "-c",
        "user.email=tester@example.invalid",
        "commit",
        "-q",
        "-m",
        "one",
    ]);
}

/// `text` ending with a line end: as it is when it is empty or ends with one, and
/// otherwise with a line that says it had none, so that the two are told apart.
fn ended(text: &str) -> String {
    if text.is_empty() || text.ends_with('\n') {
        text.to_owned()
    } else {
        format!("{text}\n[no line end at the end]\n")
    }
}

/// What the run wrote on its standard output: for `schema`, with each JSON Schema
/// shown as `[schema]`.
fn stdout_of(shot: &Shot, output: &Output) -> String {
    let raw = String::from_utf8_lossy(&output.stdout).into_owned();
    if shot.command != ["schema"] {
        return raw;
    }
    let Ok(mut answer) = serde_json::from_str::<Value>(&raw) else {
        return raw;
    };
    for key in ["files", "inputs", "outputs"] {
        if let Some(Value::Object(schemas)) = answer.get_mut(key) {
            for schema in schemas.values_mut() {
                *schema = Value::String("[schema]".to_owned());
            }
        }
    }
    serde_json::to_string_pretty(&answer).unwrap() + "\n"
}

/// The id of the first object under a key `record` in `answer`.
fn record_id(answer: &Value) -> Option<String> {
    match answer {
        Value::Object(map) => map
            .get("record")
            .and_then(|record| record.get("id"))
            .and_then(Value::as_str)
            .map(str::to_owned)
            .or_else(|| map.values().find_map(record_id)),
        Value::Array(items) => items.iter().find_map(record_id),
        _ => None,
    }
}

/// Run the shot on the project and hold what it wrote; `record` is the id that
/// `LAST_RECORD` stands for. `written` are the texts the test wrote, with the
/// arguments of the shot: what a snapshot keeps from the ones the run made.
fn hold_run(project: &Project, shot: &Shot, record: Option<&str>, written: &[&str]) -> Output {
    let argv: Vec<String> = shot
        .argv()
        .into_iter()
        .map(|arg| {
            if arg == LAST_RECORD {
                record.expect("the answer before names a record").to_owned()
            } else {
                arg
            }
        })
        .collect();
    let output = declare_tester(&mut project.command())
        .env("LC_ALL", "C")
        .env_remove("LANG")
        .env_remove("LANGUAGE")
        .args(&argv)
        .output()
        .expect("the binary runs");

    let line = once("whyshelf")
        .chain(argv.iter().map(String::as_str))
        .map(|word| {
            if word.contains(' ') {
                format!("\"{word}\"")
            } else {
                word.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    let exit = output
        .status
        .code()
        .map_or_else(|| "none".to_owned(), |code| code.to_string());
    let text = format!(
        "$ {line}\nexit: {exit}\n--- stdout\n{}--- stderr\n{}--- end\n",
        ended(&stdout_of(shot, &output)),
        ended(&String::from_utf8_lossy(&output.stderr)),
    );
    let forms = time_forms();
    let mut kept: Vec<&str> = written.to_vec();
    kept.push(&forms);
    kept.extend(shot.args.iter().map(String::as_str));
    let text = Redactor::new(project, &kept).redact(&text);
    insta::with_settings!({ omit_expression => true }, {
        insta::assert_snapshot!(shot.name(), text);
    });
    output
}

/// Hold every shot on the project, the texts of the fixture written.
fn hold_all(project: &Project, shots: &[Shot]) {
    for shot in shots {
        hold_run(project, shot, None, WRITTEN);
    }
}

#[test]
fn the_answers_of_the_reading_commands_are_held() {
    let project = fixture("shots-reads");
    approve(&project);
    edit(&project);
    hold_all(&project, &read_shots(&project, &commands(&project)));
}

#[test]
fn the_answers_over_two_revisions_are_held() {
    let project = fixture("shots-revisions");
    approve(&project);
    commit_all(&project);
    edit(&project);
    hold_all(&project, &revision_shots());
    hold_all(&project, &revision_request_shots());
}

#[test]
fn the_answers_of_the_writing_commands_are_held() {
    let empty = Project::empty("shots-init");
    hold_all(&empty, &init_shots());

    let project = fixture("shots-writes");
    let mut record: Option<String> = None;
    for step in WRITES {
        match step {
            Step::Write(path, text) => {
                project.write(path, text);
            }
            Step::Rename(from, to) => {
                fs::rename(project.0.join(from), project.0.join(to)).unwrap();
            }
            Step::Run(row) => {
                let output = hold_run(
                    &project,
                    &row.shot(Kind::Answer),
                    record.as_deref(),
                    WRITTEN,
                );
                record = serde_json::from_slice::<Value>(&output.stdout)
                    .ok()
                    .and_then(|answer| record_id(&answer));
            }
        }
    }
}

#[test]
fn the_errors_of_requests_are_held() {
    let project = fixture("shots-requests");
    approve(&project);
    edit(&project);
    hold_all(&project, &request_shots());
}

#[test]
fn the_help_of_the_root_and_of_every_command_is_held() {
    let project = fixture("shots-help");
    hold_all(&project, &help_shots(&commands(&project)));
}

#[test]
fn an_unknown_option_of_every_command_is_refused_as_held() {
    let project = fixture("shots-refused");
    hold_all(&project, &refused_shots(&commands(&project)));
}

#[test]
fn every_command_of_the_help_has_an_answer_held() {
    let project = Project::empty("shots-covered");
    let held = all_shots(&project);
    let commands = commands(&project);
    for command in &commands {
        assert!(
            held.iter()
                .any(|shot| shot.kind == Kind::Answer && shot.command.starts_with(command)),
            "no answer is held of {command:?}"
        );
    }
    // A row of the tables of this file names a command of the help, or the root.
    for shot in &held {
        assert!(
            shot.command.is_empty() || commands.contains(&shot.command),
            "{:?} of the snapshot {} is no command of the help",
            shot.command,
            shot.name()
        );
    }
}

#[test]
fn no_snapshot_is_kept_that_no_test_takes() {
    let project = Project::empty("shots-strays");
    let names: Vec<String> = all_shots(&project).iter().map(Shot::name).collect();
    let mut seen = BTreeSet::new();
    for name in &names {
        assert!(seen.insert(name), "two snapshots are named {name}");
    }
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots");
    // No directory is no snapshot; a directory is what can be listed (the workspace's
    // arch-lint refuses `is_dir`).
    let Ok(entries) = fs::read_dir(&dir) else {
        return;
    };
    for entry in entries {
        let file = entry.unwrap().file_name().to_string_lossy().into_owned();
        let Some(name) = file
            .strip_prefix("answer_snapshots__")
            .and_then(|rest| rest.strip_suffix(".snap"))
        else {
            continue;
        };
        assert!(
            names.iter().any(|known| known == name),
            "{file} is taken by no test"
        );
    }
}

#[test]
fn the_redactor_keeps_what_the_test_wrote_and_replaces_the_rest() {
    let project = Project::empty("shots-redactor");
    // The home of Git is made with the first command built on the project.
    drop(project.command());
    let root = project.0.display().to_string();
    let home = git_home(&project.0).display().to_string();
    let canonical_root = fs::canonicalize(&project.0).unwrap().display().to_string();
    let canonical_home = fs::canonicalize(git_home(&project.0))
        .unwrap()
        .display()
        .to_string();
    let hash_a = "a".repeat(64);
    let hash_b = "b".repeat(64);
    let commit = "c".repeat(40);
    let version = env!("CARGO_PKG_VERSION");
    let text = format!(
        "{root} {home} {canonical_root} {canonical_home}\n\
         01a1c4f0-0000-7000-8000-000000000001 0190aaaa-bbbb-7ccc-8ddd-eeeeeeeeeeee \
         0190aaaa-bbbb-7ccc-8ddd-eeeeeeeeeeee\n\
         2020-01-02 2021-03-04 2021-03-04T05:06:07Z\n\
         sha256:{hash_a} sha256:{hash_b} sha256:{hash_a}\n\
         {commit}\n\
         1700000000000 version {version}\n\
         \"median_ms\": 2875143967 798h 39m < 1m 2m\n\
         count   median      p90      max\n\
         \"No such file or directory (os error 2)\"\n\
         error: --draft a.md: cannot read it: The system cannot find the file specified. (os error 2)\n"
    );
    let mut redactor = Redactor::new(&project, &[NOTE_1, "a day, 2020-01-02"]);
    assert_eq!(
        redactor.redact(&text),
        "[root] [git-home] [root] [git-home]\n\
         01a1c4f0-0000-7000-8000-000000000001 [id-1] [id-1]\n\
         2020-01-02 [date] [time]\n\
         [sha256-1] [sha256-2] [sha256-1]\n\
         [commit-1]\n\
         [millis] version [version]\n\
         \"median_ms\": [span] [span] < 1m 2m\n\
         count  median  p90  max\n\
         \"[os-error]\"\n\
         error: --draft a.md: cannot read it: [os-error]\n"
    );
}
