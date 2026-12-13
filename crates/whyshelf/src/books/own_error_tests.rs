//! Tests of the command line's own refusals and failures: what each answers (the
//! messages and the problems of its answer, its text on stderr), and that the help and
//! the version are none. The class of each is its declaration's and is not written
//! here: the manual's list, written from the declaration, shows it.

use std::io;
use std::path::PathBuf;

use whyshelf_core::app::shelf::DispatchError;
use whyshelf_core::domain::error::ValueError;
use whyshelf_core::domain::shelf::artifact::{
    ArtifactNameProblem, NamePrefix, PrefixMoveProblem, Space,
};
use whyshelf_core::domain::shelf::schema::NameProblem;
use whyshelf_infra::shelf::OpenError;
use whyshelf_infra::shelf::git::GitError;
use whyshelf_infra::shelf::init::TemplateError;

use super::answers::FlagWithoutLong;
use super::new_lines::{self, LinesRefused};
use super::output::{self, ClassOut, GuideError};
use super::own_error::{MovedSide, OwnError, Unparsed};

/// What `error` answers: the messages and the problems of its answer, and its text on
/// stderr. The answer carries the error's own class, and its word.
fn answered(error: &OwnError) -> (Vec<String>, Vec<String>, String) {
    let answer = output::own_error(error);
    assert_eq!(answer.class, error.class(), "{error:?}");
    assert_eq!(answer.error, ClassOut::from(error.class()), "{error:?}");
    assert!(answer.candidates.is_empty(), "{error:?}");
    assert!(answer.refused.is_empty(), "{error:?}");
    (answer.messages, answer.problems, error.told())
}

/// That `error` answers `messages` and no problem, and writes `told` on stderr.
fn told_as(error: &OwnError, messages: &[&str], told: &str) {
    let (answered_messages, problems, answered_told) = answered(error);
    assert_eq!(answered_messages, messages, "{error:?}");
    assert!(problems.is_empty(), "{error:?}: {problems:?}");
    assert_eq!(answered_told, told, "{error:?}");
}

fn space() -> Space {
    Space::new("file").unwrap()
}

#[test]
fn no_argument_at_all_is_told_that_a_command_is_needed() {
    let Err(error) = crate::args::parse(["whyshelf"]) else {
        panic!("no argument parsed as a command");
    };
    let text = error.render().to_string();
    let refused = OwnError::Arguments(Unparsed::of(error).expect("a refusal"));
    let (messages, problems, told) = answered(&refused);
    assert_eq!(messages, ["a command is needed (see --help)"]);
    assert!(problems.is_empty(), "{problems:?}");
    // On stderr, clap's whole text, as clap renders it.
    assert_eq!(told, text);
}

#[test]
fn the_help_and_the_version_are_no_refusal() {
    for asked in ["--help", "--version"] {
        let Err(error) = crate::args::parse(["whyshelf", asked]) else {
            panic!("{asked} parsed as a command");
        };
        assert!(Unparsed::of(error).is_err(), "{asked}");
    }
}

#[test]
fn a_reach_with_no_reference_is_told_as_the_domain_says() {
    told_as(
        &OwnError::NoReference(ValueError::EmptyList),
        &["the list is empty"],
        "error: the list is empty\n",
    );
}

#[test]
fn each_refusal_of_the_arguments_is_one_sentence() {
    told_as(
        &OwnError::WhereShape {
            given: "issues".to_owned(),
        },
        &["--where `issues`: expected `<field>=<value>`"],
        "error: --where `issues`: expected `<field>=<value>`\n",
    );
    // The condition is told as it was given: the field, the mark and the value.
    told_as(
        &OwnError::WhereField {
            field: "Two Words".to_owned(),
            value: "a=b".to_owned(),
            problem: NameProblem::BadChar { ch: 'T' },
        },
        &[
            "--where `Two Words=a=b`: the field `Two Words`: a name holds lowercase letters, \
             digits, `-` and `_`, found `T`",
        ],
        "error: --where `Two Words=a=b`: the field `Two Words`: a name holds lowercase \
         letters, digits, `-` and `_`, found `T`\n",
    );
    told_as(
        &OwnError::NoLine {
            path: "lines.jsonl".to_owned(),
        },
        &["--from lines.jsonl: no line to write"],
        "error: --from lines.jsonl: no line to write\n",
    );
    told_as(
        &OwnError::FromOfMany,
        &["--from names the earlier hash of one document or file"],
        "error: --from names the earlier hash of one document or file\n",
    );
    told_as(
        &OwnError::MovedPrefix {
            side: MovedSide::Old,
            given: String::new(),
            problem: ArtifactNameProblem::Empty,
        },
        &["OLD ``: a name is not empty"],
        "error: OLD ``: a name is not empty\n",
    );
    told_as(
        &OwnError::MovedName {
            side: MovedSide::New,
            given: String::new(),
            problem: ArtifactNameProblem::Empty,
        },
        &["NEW ``: a name is not empty"],
        "error: NEW ``: a name is not empty\n",
    );
    told_as(
        &OwnError::PrefixMove(PrefixMoveProblem::Same {
            prefix: NamePrefix::new("src/").unwrap(),
        }),
        &["`src/` is moved to itself"],
        "error: `src/` is moved to itself\n",
    );
}

#[test]
fn a_whyshelf_built_wrong_is_told_with_its_causes() {
    told_as(
        &OwnError::Dispatch(DispatchError::SpaceTwice(space())),
        &["two adapters name the space `file`"],
        "error: two adapters name the space `file`\n",
    );
    told_as(
        &OwnError::Template(TemplateError::Book {
            template: "notes/N-1.md",
            source: NameProblem::Empty,
        }),
        &[
            "the template notes/N-1.md names a book with a name that is refused",
            "a name is empty",
        ],
        "error: the template notes/N-1.md names a book with a name that is refused: a name \
         is empty\n",
    );
    told_as(
        &OwnError::Unlisted(FlagWithoutLong {
            command: "judge moved".to_owned(),
            id: "prefix",
        }),
        &[
            "the answers cannot be listed: `judge moved` declares an answer for the flag \
             `prefix`, which the command line holds as no argument with a long",
        ],
        "error: the answers cannot be listed: `judge moved` declares an answer for the flag \
         `prefix`, which the command line holds as no argument with a long\n",
    );
    told_as(
        &OwnError::Guide(GuideError::Unclosed {
            topic: "start".to_owned(),
        }),
        &["the guide's topic start opens a mark it does not close"],
        "error: the guide's topic start opens a mark it does not close\n",
    );
}

#[tokio::test]
async fn a_file_of_new_from_that_cannot_be_read_is_told_with_why() {
    let Err(refused) = new_lines::requests_from("no-such-dir/lines.jsonl").await else {
        panic!("a file that is not there was read");
    };
    let error = OwnError::from(refused);
    let (messages, problems, told) = answered(&error);
    // What could not be read, then why, as the operating system says it.
    assert_eq!(messages.len(), 2, "{messages:?}");
    assert_eq!(
        messages[0],
        "--from no-such-dir/lines.jsonl: cannot read it"
    );
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(told, format!("error: {}\n", messages.join(": ")));
}

#[test]
fn the_lines_of_new_from_that_are_none_are_told_under_its_messages() {
    let error = OwnError::Lines(LinesRefused {
        messages: vec!["first".to_owned(), "second".to_owned()],
        problems: vec!["row 1: no".to_owned(), "row 3: nor this".to_owned()],
    });
    let (messages, problems, told) = answered(&error);
    assert_eq!(messages, ["first", "second"]);
    assert_eq!(problems, ["row 1: no", "row 3: nor this"]);
    assert_eq!(
        told,
        "error: first; second\n  row 1: no\n  row 3: nor this\n"
    );
}

#[test]
fn each_end_that_cannot_be_opened_is_told_as_its_error_is() {
    told_as(
        &OwnError::from(OpenError::Dispatch(DispatchError::SpaceTwice(space()))),
        &["two adapters name the space `file`"],
        "error: two adapters name the space `file`\n",
    );
    told_as(
        &OwnError::from(OpenError::NoGit),
        &["no git can be run here"],
        "error: no git can be run here\n",
    );
    told_as(
        &OwnError::from(OpenError::Unreadable {
            path: PathBuf::from("before"),
            source: io::Error::other("denied"),
        }),
        &["cannot look at before", "denied"],
        "error: cannot look at before: denied\n",
    );
    // Git is told by its own text, once, then its causes.
    told_as(
        &OwnError::from(OpenError::Git(GitError::HashObject {
            stderr: "fatal: bad".to_owned(),
        })),
        &["git hash-object failed: fatal: bad"],
        "error: git hash-object failed: fatal: bad\n",
    );
    told_as(
        &OwnError::from(OpenError::Git(GitError::Run {
            command: "log".to_owned(),
            source: io::Error::other("broken pipe"),
        })),
        &["cannot run git log", "broken pipe"],
        "error: cannot run git log: broken pipe\n",
    );
    told_as(
        &OwnError::from(OpenError::NotARepository {
            root: PathBuf::from("/nowhere"),
        }),
        &["/nowhere is not in a Git repository"],
        "error: /nowhere is not in a Git repository\n",
    );
    told_as(
        &OwnError::from(OpenError::NotACommit {
            rev: "nosuch".to_owned(),
        }),
        &["`nosuch` names no commit of the repository"],
        "error: `nosuch` names no commit of the repository\n",
    );
    told_as(
        &OwnError::from(OpenError::UnknownOption {
            option: "--filters".to_owned(),
        }),
        &["the git that runs does not know `--filters`, which reading a commit needs"],
        "error: the git that runs does not know `--filters`, which reading a commit needs\n",
    );
    told_as(
        &OwnError::from(OpenError::IndexAttributes),
        &[
            "the index changes .gitattributes, so the index cannot be read as a checkout; ask \
             with --before/--after",
        ],
        "error: the index changes .gitattributes, so the index cannot be read as a \
         checkout; ask with --before/--after\n",
    );
    told_as(
        &OwnError::from(OpenError::NoDirectory {
            path: PathBuf::from("after"),
        }),
        &["after is no directory"],
        "error: after is no directory\n",
    );
}
