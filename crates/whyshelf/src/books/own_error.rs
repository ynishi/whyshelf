//! The command line's own refusals and failures: each way it refuses a request or
//! fails a run outside the library's errors
//! ([`ShelfError`](whyshelf_core::app::shelf::ShelfError)), with when it happens and
//! its class, declared once, in the one call of `own_errors!` below. The manual lists
//! them, written from here by a test.
//!
//! ```text
//!   own_errors! { Variant(payload) => Class, "when"; ... }
//!        |
//!        +--> OwnError::Variant, its doc "when"
//!        +--> OwnError::class   (the one match, a class for each variant)
//!        +--> CASES (tests)     --> the list of the manual
//! ```
//!
//! What an [`OpenError`] is (an end of a change that cannot be opened as asked, or one
//! the run could not open) is told in `ends::split`, the one place, with no catch-all.

use std::error::Error;
use std::fmt;

use whyshelf_core::app::shelf::{DispatchError, ErrorClass};
use whyshelf_core::domain::error::ValueError;
use whyshelf_core::domain::location::GlobProblem;
use whyshelf_core::domain::shelf::artifact::{ArtifactNameProblem, PrefixMoveProblem};
use whyshelf_core::domain::shelf::freshness::StandingKind;
use whyshelf_core::domain::shelf::ledger::ReaderCount;
use whyshelf_core::domain::shelf::schema::NameProblem;
use whyshelf_infra::shelf::OpenError;
use whyshelf_infra::shelf::init::TemplateError;

use super::answers::FlagWithoutLong;
use super::args::{NAME_VALUE_MARK, name_value_shape};
use super::new_lines::{FromRefused, LinesRefused, Unreadable};
use super::output::{self, GuideError};

/// The declaration of [`OwnError`]: each variant with its payload, its class and when
/// it happens. It makes the enum, each variant's doc from its sentence, the class of
/// each variant ([`OwnError::class`]), and, for the tests, the list of the cases the
/// manual shows.
macro_rules! own_errors {
    (
        $(#[$enum_attr:meta])*
        pub enum OwnError {
            $(
                $(#[$attr:meta])*
                $variant:ident $( ( $($tuple:tt)* ) )? $( { $($fields:tt)* } )?
                    => $class:ident, $when:literal;
            )*
        }
    ) => {
        $(#[$enum_attr])*
        #[derive(Debug)]
        pub enum OwnError {
            $(
                #[doc = $when]
                $(#[$attr])*
                $variant $( ( $($tuple)* ) )? $( { $($fields)* } )?,
            )*
        }

        impl OwnError {
            /// The class of this case, as its declaration gives it: the one place.
            pub fn class(&self) -> ErrorClass {
                match self {
                    $( Self::$variant { .. } => ErrorClass::$class, )*
                }
            }
        }

        /// Each case by its name, with its class and when it happens, in the order of
        /// the declaration: what the manual's list is written from.
        #[cfg(test)]
        pub(crate) const CASES: &[(&str, ErrorClass, &str)] =
            &[ $( (stringify!($variant), ErrorClass::$class, $when), )* ];
    };
}

own_errors! {
    /// A refusal of a request or a failure of a run that is the command line's own,
    /// outside the library's errors: one variant for each, each with when it happens
    /// and its class, given once, by its declaration ([`OwnError::class`]). Its text,
    /// its messages and its problems are made here; the dispatch only answers it.
    pub enum OwnError {
        Arguments(Unparsed) => Request,
            "The arguments are no command: an unknown command or argument, a missing \
             value, a value the parser of its argument refuses, no argument at all, a \
             command that has verbs given none of them, or arguments the command refuses \
             once they are read, together or one by one, such as `judge approve --stale` \
             with documents, or a word of `judge withdraw` that is no id of a record. \
             `--help` and `--version` are not this: they answer in text.";
        NoReference(ValueError) => Request,
            "`reach` was given no reference. The parser asks for one or more first, so \
             a run of the command line does not meet this.";
        Book { given: String, problem: NameProblem } => Request,
            "A `--book` of `status` or `unlinked` is no name of a book.";
        Standing { given: String } => Request,
            "A `--standing` of `status` is none of the words of a standing; the message \
             lists them.";
        Readers { given: String } => Request,
            "A `--readers` of `status` is none of the words of a count of readers; the \
             message lists them.";
        WhereShape { given: String } => Request,
            "A `--where` of `status` holds no `=` between a field and a value.";
        WhereField { field: String, value: String, problem: NameProblem } => Request,
            "The field of a `--where` of `status`, what is before its first `=`, is no \
             name of a field.";
        Without { given: String, problem: NameProblem } => Request,
            "A `--without` of `status` is no name of a field.";
        With { given: String, problem: NameProblem } => Request,
            "A `--with` of `status` is no name of a field.";
        Place { given: String, problem: GlobProblem } => Request,
            "A `--place` of `status` or `related` is no pattern of paths.";
        DropName { given: String } => Request,
            "A `--drop` of `fmt` is empty, or white space only.";
        NoLine { path: String } => Request,
            "The file of `new --from` has no line to write: it is empty, or its lines \
             are blank. Nothing is written.";
        Lines(LinesRefused) => Request,
            "A line of the file of `new --from` is no JSON object of the shape of \
             `schema`'s `inputs.\"new --from\"`: each such line is in `problems`, with \
             its number, and nothing is written.";
        MovedPrefix { side: MovedSide, given: String, problem: ArtifactNameProblem } => Request,
            "With `--prefix`, the old or the new prefix of `judge moved` is no prefix \
             of a name.";
        PrefixMove(PrefixMoveProblem) => Request,
            "With `--prefix`, the two prefixes of `judge moved` make no move: they are \
             one.";
        MovedName { side: MovedSide, given: String, problem: ArtifactNameProblem } => Request,
            "The old or the new name of `judge moved` is no name of an artifact.";
        EndUnopened(ends::Unopened) => Request,
            "An end of the change `gate`, `contrast` or `impact` reads cannot be opened \
             as the arguments ask: what they name is not there as asked, or cannot be \
             read the way they ask it, or the Git that runs cannot read it the way they \
             ask. The message says which.";
        Dispatch(DispatchError) => Failed,
            "The adapters of the spaces cannot be dispatched to (two of them name one \
             space, for one): a whyshelf built wrong.";
        Template(TemplateError) => Failed,
            "A template `init` ships is no request for its documents: a whyshelf built \
             wrong. Nothing is written.";
        Unlisted(FlagWithoutLong) => Failed,
            "The answers of the commands cannot be listed, for `schema`: a whyshelf \
             built wrong.";
        Guide(GuideError) => Failed,
            "A text of `guide` cannot be made: the guide reads nothing of the project, \
             so this is a whyshelf built wrong.";
        FromUnreadable(Unreadable) => Failed,
            "The file of `new --from` cannot be read: it is not there, may not be read \
             or is not UTF-8, or the standard input failed. Nothing is written.";
        DraftUnreadable(Unreadable) => Failed,
            "The file of `related --draft` cannot be read: it is not there, may not be \
             read or is not UTF-8, or the standard input failed.";
        EndUnrun(ends::Unrun) => Failed,
            "An end of the change `gate`, `contrast` or `impact` reads cannot be opened \
             for a cause of the run, not of the arguments: no Git can be run, Git \
             failed or could not be asked, or a directory could not be looked at.";
    }
}

impl OwnError {
    /// The messages its answer carries: what is wrong, then each of its causes,
    /// outermost first (one sentence for a refusal of the arguments); for the lines of
    /// `new --from`, the messages of the refusal.
    pub fn messages(&self) -> Vec<String> {
        match self {
            Self::Lines(refused) => refused.messages.clone(),
            _ => output::messages_of(self),
        }
    }

    /// The problems its answer carries: each line of `new --from` that is none; empty
    /// for every other case.
    pub fn problems(&self) -> Vec<String> {
        match self {
            Self::Lines(refused) => refused.problems.clone(),
            _ => Vec::new(),
        }
    }

    /// Its whole text on stderr: clap's own text for arguments that are no command;
    /// for the lines of `new --from`, the messages on one line, then each problem on a
    /// line of its own; else the messages on one line.
    pub fn told(&self) -> String {
        match self {
            Self::Arguments(refused) => refused.text(),
            Self::Lines(refused) => {
                let mut told = format!("error: {}\n", refused.messages.join("; "));
                for problem in &refused.problems {
                    told.push_str(&format!("  {problem}\n"));
                }
                told
            }
            _ => format!("error: {}\n", self.messages().join(": ")),
        }
    }
}

impl fmt::Display for OwnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Arguments(refused) => f.write_str(&refused.sentence()),
            Self::NoReference(error) => fmt::Display::fmt(error, f),
            Self::Book { given, problem } => write!(f, "--book `{given}`: {problem}"),
            Self::Standing { given } => write!(
                f,
                "--standing `{given}`: not a standing, one of {}",
                StandingKind::ALL.map(output::standing).join(", ")
            ),
            Self::Readers { given } => write!(
                f,
                "--readers `{given}`: not a count of readers, one of {}",
                ReaderCount::ALL.map(output::readers).join(", ")
            ),
            Self::WhereShape { given } => write!(
                f,
                "--where `{given}`: expected `{}`",
                name_value_shape("field", "value")
            ),
            Self::WhereField {
                field,
                value,
                problem,
            } => write!(
                f,
                "--where `{field}{NAME_VALUE_MARK}{value}`: the field `{field}`: {problem}"
            ),
            Self::Without { given, problem } => {
                write!(f, "--without `{given}`: not a field: {problem}")
            }
            Self::With { given, problem } => write!(f, "--with `{given}`: not a field: {problem}"),
            Self::Place { given, problem } => write!(f, "--place `{given}`: {problem}"),
            Self::DropName { given } => write!(
                f,
                "--drop `{given}`: expected the name of an entry, not an empty one"
            ),
            Self::NoLine { path } => write!(f, "--from {path}: no line to write"),
            Self::Lines(refused) => f.write_str(&refused.messages.join("; ")),
            Self::MovedPrefix {
                side,
                given,
                problem,
            }
            | Self::MovedName {
                side,
                given,
                problem,
            } => write!(f, "{side} `{given}`: {problem}"),
            Self::PrefixMove(problem) => fmt::Display::fmt(problem, f),
            Self::EndUnopened(end) => fmt::Display::fmt(end.open(), f),
            Self::Dispatch(error) => fmt::Display::fmt(error, f),
            Self::Template(error) => fmt::Display::fmt(error, f),
            Self::Unlisted(error) => fmt::Display::fmt(error, f),
            Self::Guide(error) => fmt::Display::fmt(error, f),
            Self::FromUnreadable(error) | Self::DraftUnreadable(error) => {
                fmt::Display::fmt(error, f)
            }
            Self::EndUnrun(end) => fmt::Display::fmt(end.open(), f),
        }
    }
}

/// `Dispatch`, `Template`, `Unlisted`, `Guide`, `FromUnreadable`, `DraftUnreadable` and
/// `EndUnrun` carry the causes of the error they wrap, so their messages are that error's
/// chain; every other case is its own text alone, with no cause.
impl Error for OwnError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Dispatch(error) => error.source(),
            Self::Template(error) => error.source(),
            Self::Unlisted(error) => error.source(),
            Self::Guide(error) => error.source(),
            Self::FromUnreadable(error) | Self::DraftUnreadable(error) => error.source(),
            // The causes of the error opened, not that error again: the Git of an end
            // is told by its own text, so it is not in the chain twice.
            Self::EndUnrun(end) => end.open().source(),
            Self::Arguments(_)
            | Self::NoReference(_)
            | Self::Book { .. }
            | Self::Standing { .. }
            | Self::Readers { .. }
            | Self::WhereShape { .. }
            | Self::WhereField { .. }
            | Self::Without { .. }
            | Self::With { .. }
            | Self::Place { .. }
            | Self::DropName { .. }
            | Self::NoLine { .. }
            | Self::Lines(_)
            | Self::MovedPrefix { .. }
            | Self::PrefixMove(_)
            | Self::MovedName { .. }
            | Self::EndUnopened(_) => None,
        }
    }
}

/// The two sides of `judge moved`, as its refusals name them: the old name or prefix
/// and the new one, by the words of the arguments (`OLD`, `NEW`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MovedSide {
    /// The old name or prefix.
    Old,
    /// The new one.
    New,
}

impl fmt::Display for MovedSide {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Old => "OLD",
            Self::New => "NEW",
        })
    }
}

/// Arguments clap refused: never the help or the version it was asked for.
#[derive(Debug)]
pub struct Unparsed(clap::Error);

impl Unparsed {
    /// The refusal in `error`, or `error` back when it is the help or the version,
    /// which are answered as the text they are: the one place the two are told apart.
    pub fn of(error: clap::Error) -> Result<Self, clap::Error> {
        use clap::error::ErrorKind;
        match error.kind() {
            ErrorKind::DisplayHelp | ErrorKind::DisplayVersion => Err(error),
            _ => Ok(Self(error)),
        }
    }

    /// clap's whole text of the refusal, the usage and the tip with it.
    fn text(&self) -> String {
        self.0.render().to_string()
    }

    /// The sentence of the refusal: what comes before the usage and the tip, on one
    /// line; for no command at all, that one is needed.
    fn sentence(&self) -> String {
        use clap::error::ErrorKind;
        let text = self.text();
        let message = text
            .lines()
            .take_while(|line| !line.starts_with("Usage:"))
            .map(str::trim)
            .filter(|line| {
                !line.is_empty()
                    && !line.starts_with("tip:")
                    && !line.starts_with("For more information")
            })
            .collect::<Vec<_>>()
            .join(" ");
        let message = message.trim_start_matches("error: ").to_owned();
        if message.is_empty()
            || self.0.kind() == ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
        {
            "a command is needed (see --help)".to_owned()
        } else {
            message
        }
    }
}

impl From<OpenError> for OwnError {
    fn from(error: OpenError) -> Self {
        ends::split(error)
    }
}

impl From<FromRefused> for OwnError {
    fn from(refused: FromRefused) -> Self {
        match refused {
            FromRefused::Unreadable(error) => Self::FromUnreadable(error),
            FromRefused::Lines(refused) => Self::Lines(refused),
            FromRefused::NoLine { path } => Self::NoLine { path },
        }
    }
}

/// The ends of a change that cannot be opened, as two cases: one the arguments ask
/// that cannot be opened so, and one the run could not open. Only
/// [`split`](ends::split) makes them, so no error is held as the other case.
mod ends {
    use whyshelf_infra::shelf::OpenError;

    use super::OwnError;

    /// An end of a change that cannot be opened as the person asked it.
    #[derive(Debug)]
    pub struct Unopened(OpenError);

    /// An end the run itself could not open.
    #[derive(Debug)]
    pub struct Unrun(OpenError);

    impl Unopened {
        /// The error opening it met.
        pub(super) fn open(&self) -> &OpenError {
            &self.0
        }
    }

    impl Unrun {
        /// The error opening it met.
        pub(super) fn open(&self) -> &OpenError {
            &self.0
        }
    }

    /// The case of `error`: the one place an [`OpenError`] is told apart, with every
    /// variant named and no catch-all, so a new one is placed before it builds.
    pub(super) fn split(error: OpenError) -> OwnError {
        match error {
            OpenError::Dispatch(error) => OwnError::Dispatch(error),
            // Git that could not be found, started or asked (it failed or ran past its
            // time), and a directory that could not be looked at: OwnError::EndUnrun.
            OpenError::NoGit | OpenError::Unreadable { .. } | OpenError::Git(_) => {
                OwnError::EndUnrun(Unrun(error))
            }
            OpenError::NotARepository { .. }
            | OpenError::NotACommit { .. }
            | OpenError::UnknownOption { .. }
            | OpenError::IndexAttributes
            | OpenError::NoDirectory { .. } => OwnError::EndUnopened(Unopened(error)),
        }
    }
}
