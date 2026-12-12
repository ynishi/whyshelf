//! The answer when a command gives none: the error, its causes and its list of
//! problems, and the answers for a request the command line itself refuses.

use schemars::JsonSchema;
use serde::Serialize;
use whyshelf_core::app::shelf::{ErrorClass, ShelfError};
use whyshelf_core::domain::shelf::build::NewDocProblem;
use whyshelf_core::domain::shelf::ledger::PrefixRefusal;

use super::rekey::rekey_problems;
use super::words::schema_problem;

/// The class of an error: `request`, `refused` or `failed`; the manual says the exit
/// status of each. The one place the core's [`ErrorClass`] is written as the words of
/// an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ClassOut {
    /// The request is wrong.
    Request,
    /// A rule of the model refused it.
    Refused,
    /// The run failed.
    Failed,
}

impl From<ErrorClass> for ClassOut {
    fn from(class: ErrorClass) -> Self {
        match class {
            ErrorClass::Request => Self::Request,
            ErrorClass::Refused => Self::Refused,
            ErrorClass::Failed => Self::Failed,
        }
    }
}

/// The answer when a command gives none.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ErrorOut {
    /// `request`, `refused` or `failed`; the manual says the exit status of each.
    pub error: ClassOut,
    /// The error and its causes, outermost first.
    pub messages: Vec<String>,
    /// The documents a reference could be, when it names more than one.
    pub candidates: Vec<String>,
    /// Each problem, one per item, when the error has a list of them: the problems
    /// of a declaration that cannot be used, or of a new document that would be
    /// invalid; for `new --from`, each row refused (`row <n>: ...`, the line of the
    /// file) or each line that cannot be read; for `init`, each thing in the way, or
    /// the files written before a failure part way and the one that was not; for
    /// `rekey`, each document that is not decided or whose word is against its
    /// approval, each place that could not be read, or each difference of the files
    /// that would be written from the plan; for a ledger a newer whyshelf wrote to,
    /// each interpretation newer than this whyshelf knows, or each record of a newer
    /// form. Empty for an error with no list, whose `messages` say all.
    pub problems: Vec<String>,
    /// For `judge moved --prefix`, each name under the prefix that cannot be moved,
    /// with why (every one is listed, and none is moved); empty for any other error.
    pub refused: Vec<RefusedNameOut>,
    /// The class of the error, which `error` writes as a word; not printed. The
    /// status of a command that answers this error is made from it; the status of
    /// `gate` comes from its report, not from the errors of its parts.
    #[serde(skip)]
    pub(in crate::books) class: ErrorClass,
}

/// A name under the prefix of `judge moved --prefix` that cannot be moved.
#[derive(Debug, Serialize, JsonSchema)]
pub struct RefusedNameOut {
    /// The old name.
    pub name: String,
    /// The space the refusal is about, when it is of one (none when it is of the name
    /// as such: pins read as it in two spaces, or no move).
    pub space: Option<String>,
    /// Why, in words.
    pub why: String,
}

/// The messages of an error: its own text, then the text of each of its causes,
/// outermost first. The one place the chain is read, for every error an answer
/// carries.
pub fn messages_of(error: &dyn std::error::Error) -> Vec<String> {
    let mut chain = vec![error.to_string()];
    let mut source = error.source();
    while let Some(cause) = source {
        chain.push(cause.to_string());
        source = cause.source();
    }
    chain
}

/// An error answered with the class `class`: the word of `error` and the class
/// carried are made from it, so the two cannot differ.
fn answered(
    class: ErrorClass,
    messages: Vec<String>,
    candidates: Vec<String>,
    problems: Vec<String>,
    refused: Vec<RefusedNameOut>,
) -> ErrorOut {
    ErrorOut {
        error: class.into(),
        messages,
        candidates,
        problems,
        refused,
        class,
    }
}

/// The answer of a command that gave none.
pub fn error(error: &ShelfError, messages: Vec<String>) -> ErrorOut {
    answered(
        error.class(),
        messages,
        match error {
            ShelfError::Ambiguous { candidates, .. } => {
                candidates.iter().map(ToString::to_string).collect()
            }
            _ => Vec::new(),
        },
        match error {
            ShelfError::Schema(problems) => problems.iter().map(schema_problem).collect(),
            ShelfError::Filter(problems) => problems.iter().map(ToString::to_string).collect(),
            ShelfError::Drop(problems) => problems.iter().map(ToString::to_string).collect(),
            ShelfError::NewDoc(NewDocProblem::Invalid(problems)) => {
                problems.iter().map(ToString::to_string).collect()
            }
            ShelfError::Plan(problems) => problems.iter().map(ToString::to_string).collect(),
            ShelfError::Rows(faults) => faults.iter().map(ToString::to_string).collect(),
            ShelfError::InTheWay { obstacles } => {
                obstacles.iter().map(ToString::to_string).collect()
            }
            ShelfError::Rekey(problem) => rekey_problems(problem),
            ShelfError::PlanDiffers(differs) => differs
                .differences
                .iter()
                .map(ToString::to_string)
                .collect(),
            ShelfError::PartWay {
                written,
                failed,
                cause,
                not_durable,
                ..
            } => written
                .iter()
                .map(|path| format!("{path} was written"))
                .chain(std::iter::once(format!(
                    "{failed} was not written: {cause}"
                )))
                .chain(not_durable.iter().map(|problem| {
                    format!(
                        "putting what was written on disk failed too: {}",
                        problem.reason()
                    )
                }))
                .collect(),
            ShelfError::NotDurable { files, cause } => files
                .iter()
                .map(|path| format!("{path} was written whole, and could not be put on disk"))
                .chain(std::iter::once(format!(
                    "putting what was written on disk failed: {}",
                    cause.reason()
                )))
                .collect(),
            ShelfError::NewerInterpretation(newer) => {
                newer.iter().map(ToString::to_string).collect()
            }
            ShelfError::NewerRecords(records) => records
                .iter()
                .map(|record| format!("{}: {}", record.file, record.why))
                .collect(),
            _ => Vec::new(),
        },
        match error {
            ShelfError::MovedPrefixRefused(PrefixRefusal::Names(names)) => names
                .iter()
                .map(|named| RefusedNameOut {
                    name: named.name.to_string(),
                    space: named.space().map(ToString::to_string),
                    why: named.why.to_string(),
                })
                .collect(),
            _ => Vec::new(),
        },
    )
}

/// The answer when the file of `new --from` gives no run: what is wrong, and each
/// line that cannot be read, with its number.
pub fn lines_refused(messages: Vec<String>, problems: Vec<String>) -> ErrorOut {
    answered(
        ErrorClass::Request,
        messages,
        Vec::new(),
        problems,
        Vec::new(),
    )
}

/// The answer to arguments that are no request.
pub fn usage(message: String) -> ErrorOut {
    answered(
        ErrorClass::Request,
        vec![message],
        Vec::new(),
        Vec::new(),
        Vec::new(),
    )
}

/// The answer when the program cannot make its own request (a template it ships is
/// not one): a run that failed.
pub fn failure(messages: Vec<String>) -> ErrorOut {
    answered(
        ErrorClass::Failed,
        messages,
        Vec::new(),
        Vec::new(),
        Vec::new(),
    )
}
