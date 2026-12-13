//! What the domain never makes itself: the time, new identities, and who acts.
//!
//! | adapter | port | from |
//! |---|---|---|
//! | [`SystemClock`] | [`Clock`] | the system time, in unix milliseconds |
//! | [`UuidV7Ids`] | [`IdSource`] | a UUID v7 (sorts by creation, the surrogate key of a record and the identity of a new document) |
//! | [`ProjectActor`] | [`ActorSource`] | the name declared in [`ACTOR_VAR`], else Git's `user.name` of the project (asked only when no actor was given on the command line); and who runs the command, the name declared in [`RAN_BY_VAR`], else no one (both read by [`DeclaredNames`]) |
//!
//! Who acts, and who ran the command, is never read from a file that is committed: a
//! committed file would let anyone write a judgement in another person's name.

use std::ffi::OsString;
use std::path::PathBuf;

use uuid::Uuid;

use super::git::{Git, GitError};
use whyshelf_core::app::shelf::{ActorSource, Clock, IdSource};
use whyshelf_core::domain::actor::Actor;
use whyshelf_core::domain::error::ValueError;
use whyshelf_core::domain::id::{DocId, EntityId};
use whyshelf_core::domain::shelf::ledger::{JudgedAt, JudgementId};

/// The system clock.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

/// The clock cannot fail; the type says so.
#[derive(Debug, thiserror::Error)]
#[error("the clock failed")]
pub enum ClockError {}

impl Clock for SystemClock {
    type Error = ClockError;

    async fn now(&self) -> Result<JudgedAt, ClockError> {
        Ok(JudgedAt::new(jiff::Timestamp::now().as_millisecond()))
    }
}

/// A time a person typed, in one of two forms, and nothing else:
///
/// - an RFC 3339 time with an offset or `Z` (`2026-12-31T00:00:00Z`,
///   `2026-12-31T00:00:00+09:00`, which gives another zone than UTC); a bracketed
///   zone after the offset (`…+09:00[Asia/Tokyo]`) is read and the offset decides;
/// - a date written exactly `YYYY-MM-DD` (`2026-12-31`), the start of that day in
///   UTC.
///
/// A time with no offset (`2026-12-31T23:59:00`, `…[Asia/Tokyo]` alone) is refused:
/// which instant it means depends on a zone it does not say, and reading it as its
/// date alone would drop the time unseen. So is a date in another form
/// (`20261231`).
///
/// The forms are tried in one order (`TimeForm::ALL`): the first that reads the text
/// wins; when none does, the error is the one of the last form that claims it.
pub fn parse_time(text: &str) -> Result<JudgedAt, TimeError> {
    TimeForm::ALL
        .into_iter()
        .map(TimeForm::rule)
        .filter(|rule| (rule.claims)(text))
        .map(|rule| (rule.read)(text))
        .reduce(|best, next| if best.is_ok() { best } else { next })
        // The first form claims every text, so there is always one.
        .unwrap_or_else(|| read_timestamp(text))
        .map(|at| JudgedAt::new(at.as_millisecond()))
}

/// What a time may be typed as, in words: each form with its examples, in the order
/// [`parse_time`] tries them, the way a person is told when a time is refused and when
/// a command asks for one.
///
/// What holds it: each form is said with examples the reader of a time reads, and a
/// time that is neither is refused as neither form
/// (`the_examples_of_a_form_are_read_by_the_reader_of_a_time`).
pub fn time_forms() -> String {
    TimeForm::ALL
        .iter()
        .map(|form| form.said())
        .collect::<Vec<_>>()
        .join(", or ")
}

/// What a refused time is told as, in words: it is neither of the forms, each said as
/// [`time_forms`] says it (`neither <form> nor <form>`).
fn neither_form() -> String {
    format!(
        "neither {}",
        TimeForm::ALL
            .iter()
            .map(|form| form.said())
            .collect::<Vec<_>>()
            .join(" nor ")
    )
}

/// What is said of a time with no offset, beside [`time_forms`]: it is refused, for
/// which instant it means depends on a zone it does not say.
///
/// What holds it: a time with no offset is refused
/// (`a_time_with_no_offset_and_a_date_in_another_form_are_refused`).
pub const NO_OFFSET: &str = "A time with no offset is refused.";

/// A way a time may be typed: the one list of them, in the order [`parse_time`] tries
/// them. The `format` each gives is the one a JSON Schema of a file names for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TimeForm {
    /// An RFC 3339 time with an offset or `Z`.
    DateTime,
    /// A date written exactly `YYYY-MM-DD`.
    Date,
}

/// What a [`TimeForm`] is: which texts it claims, how it reads one, and the format a
/// JSON Schema names for it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TimeRule {
    /// Whether the form claims the text.
    pub(crate) claims: fn(&str) -> bool,
    /// How the form reads a text it claims.
    pub(crate) read: fn(&str) -> Result<jiff::Timestamp, TimeError>,
    /// The `format` of a JSON Schema for the form.
    pub(crate) format: &'static str,
}

impl TimeForm {
    /// Every form, in the order [`parse_time`] tries them.
    pub(crate) const ALL: [Self; 2] = [Self::DateTime, Self::Date];

    /// Texts written in the form, as examples of it: each is read by [`parse_time`]
    /// (`the_examples_of_a_form_are_read_by_the_reader_of_a_time`).
    pub(crate) const fn examples(self) -> &'static [&'static str] {
        match self {
            Self::DateTime => &["2026-12-31T00:00:00+09:00", "2026-12-31T00:00:00Z"],
            Self::Date => &["2026-12-31"],
        }
    }

    /// The form in words, with its examples: one arm per form.
    pub(crate) fn said(self) -> String {
        let examples = self
            .examples()
            .iter()
            .map(|example| format!("`{example}`"))
            .collect::<Vec<_>>()
            .join(", ");
        match self {
            Self::DateTime => format!("an RFC 3339 time with an offset or `Z` ({examples})"),
            Self::Date => {
                format!("a date `YYYY-MM-DD` ({examples}), the start of that day in UTC")
            }
        }
    }

    /// The rule of the form: one arm per form.
    pub(crate) fn rule(self) -> TimeRule {
        match self {
            Self::DateTime => TimeRule {
                claims: |_| true,
                read: read_timestamp,
                format: "date-time",
            },
            Self::Date => TimeRule {
                claims: is_plain_date,
                read: read_date,
                format: "date",
            },
        }
    }
}

fn read_timestamp(text: &str) -> Result<jiff::Timestamp, TimeError> {
    text.parse::<jiff::Timestamp>()
        .map_err(TimeError::Unreadable)
}

fn read_date(text: &str) -> Result<jiff::Timestamp, TimeError> {
    text.parse::<jiff::civil::Date>()
        .and_then(|date| date.to_zoned(jiff::tz::TimeZone::UTC))
        .map(|zoned| zoned.timestamp())
        .map_err(TimeError::NoDay)
}

/// Whether a text is written `YYYY-MM-DD`, digits and dashes, whatever the digits.
fn is_plain_date(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 10
        && bytes.iter().enumerate().all(|(i, b)| match i {
            4 | 7 => *b == b'-',
            _ => b.is_ascii_digit(),
        })
}

/// Why a typed time was refused.
#[derive(Debug, thiserror::Error)]
pub enum TimeError {
    /// Neither form: no RFC 3339 time with an offset, and not written `YYYY-MM-DD`.
    #[error("{}: {}", neither_form(), .0)]
    Unreadable(#[source] jiff::Error),
    /// Written `YYYY-MM-DD`, but no day of the calendar (`2026-02-30`).
    #[error("not a day of the calendar: {0}")]
    NoDay(#[source] jiff::Error),
}

/// New UUID v7 identities.
#[derive(Debug, Clone, Copy, Default)]
pub struct UuidV7Ids;

/// The domain refused a freshly made identifier (a bug if it ever happens).
#[derive(Debug, thiserror::Error)]
#[error("the domain refused a freshly made UUID v7")]
pub struct IdError(#[source] ValueError);

impl IdSource for UuidV7Ids {
    type Error = IdError;

    async fn new_judgement_id(&self) -> Result<JudgementId, IdError> {
        EntityId::new(Uuid::now_v7())
            .map(JudgementId::new)
            .map_err(IdError)
    }

    async fn new_doc_id(&self) -> Result<DocId, IdError> {
        EntityId::new(Uuid::now_v7())
            .map(DocId::new)
            .map_err(IdError)
    }
}

/// The environment variable that declares who acts ([`ProjectActor`]'s actor): the
/// one spelling of its name. [`DeclaredNames`] is the one place it is read.
pub const ACTOR_VAR: &str = "WHYSHELF_ACTOR";

/// The environment variable that declares who ran the command, when it is not the
/// one who acts ([`ProjectActor`]'s `ran_by`): the one spelling of its name.
/// [`DeclaredNames`] is the one place it is read.
pub const RAN_BY_VAR: &str = "WHYSHELF_RAN_BY";

/// What the environment of the process declares to a variable of the actor port.
#[derive(Debug, Clone)]
enum Declaration {
    /// The variable is not set.
    NotSet,
    /// The variable is set to bytes that are no UTF-8 text.
    NotText,
    /// The variable is set to this text, blank or not.
    Text(String),
}

impl Declaration {
    /// `value` as read from the environment: none is not set, bytes that are no UTF-8
    /// text are told apart from text. Whether a text is blank is not decided here.
    fn of(value: Option<OsString>) -> Self {
        let Some(value) = value else {
            return Self::NotSet;
        };
        value.into_string().map_or(Self::NotText, Self::Text)
    }
}

/// The names the environment declares to the actor port: who acts ([`ACTOR_VAR`])
/// and who ran the command ([`RAN_BY_VAR`]). The one place the two variables are
/// read.
#[derive(Debug, Clone)]
pub struct DeclaredNames {
    actor: Declaration,
    ran_by: Declaration,
}

impl DeclaredNames {
    /// The two variables, each read once from the environment of the process.
    pub fn from_environment() -> Self {
        Self {
            actor: Declaration::of(std::env::var_os(ACTOR_VAR)),
            ran_by: Declaration::of(std::env::var_os(RAN_BY_VAR)),
        }
    }

    /// The text each declares, who acts then who ran the command, and the names
    /// ([`ACTOR_VAR`], [`RAN_BY_VAR`]) of the variables set to bytes that are no UTF-8
    /// text: what the caller tells, since each of those declares none. One call gives
    /// both, so the names to tell cannot be left behind.
    pub fn into_parts(self) -> (Option<String>, Option<String>, Vec<&'static str>) {
        let mut not_text = Vec::new();
        let mut declared = |declaration: Declaration, var: &'static str| match declaration {
            Declaration::Text(text) => Some(text),
            Declaration::NotSet => None,
            // Counts as not set (DEC-34 for the actor, DEC-91 for who ran the
            // command), and is told by its name.
            Declaration::NotText => {
                not_text.push(var);
                None
            }
        };
        let actor = declared(self.actor, ACTOR_VAR);
        let ran_by = declared(self.ran_by, RAN_BY_VAR);
        (actor, ran_by, not_text)
    }
}

/// Why no one could be named as the actor.
#[derive(Debug, thiserror::Error)]
pub enum ActorError {
    /// Neither [`ACTOR_VAR`] nor Git's `user.name` names anyone.
    #[error("no one to judge as: set {var} or git config user.name", var = ACTOR_VAR)]
    NoName,
    /// Git could not be run, or took too long.
    #[error("cannot ask git for user.name")]
    Git(#[from] GitError),
    /// The name is refused by its rule.
    #[error("`{name}` is not a name of an actor")]
    Refused {
        /// The name.
        name: String,
        /// Why.
        #[source]
        source: ValueError,
    },
    /// The name [`RAN_BY_VAR`] gives of who ran the command is refused by the rule of
    /// a name.
    #[error("{var} `{name}` is not a name of who ran the command", var = RAN_BY_VAR)]
    RanByRefused {
        /// The name.
        name: String,
        /// Why.
        #[source]
        source: ValueError,
    },
}

/// Who acts in a project, and who runs the command, when the command line names no
/// one.
///
/// A name given on the command line (`--actor`, `--ran-by`) wins before this adapter
/// is asked: the application takes it and never calls the port for that name.
///
/// Who runs the command is only what the caller declares (in [`RAN_BY_VAR`]): Git's
/// `user.name` names the person whose checkout it is, and a program that runs the
/// command works under that person's Git, so it is no name of who ran it.
#[derive(Debug, Clone)]
pub struct ProjectActor {
    root: PathBuf,
    declared: Declared,
    declared_ran_by: Declared,
}

/// A name declared to the port, read once by the rule of a name ([`Actor::new`]).
#[derive(Debug, Clone)]
enum Declared {
    /// No name: none was declared, or the one declared is blank.
    None,
    /// The name.
    Name(Actor),
    /// A text the rule of a name refuses; the refusal is given when the name is asked.
    Refused {
        /// The text, trimmed.
        name: String,
        /// Why.
        source: ValueError,
    },
}

impl Declared {
    /// `declared` read by the rule of a name: blank is no name, as none declared is.
    fn of(declared: Option<String>) -> Self {
        let Some(text) = declared else {
            return Self::None;
        };
        match Actor::new(&text) {
            Ok(actor) => Self::Name(actor),
            Err(ValueError::ActorEmpty) => Self::None,
            Err(source) => Self::Refused {
                name: text.trim().to_owned(),
                source,
            },
        }
    }
}

impl ProjectActor {
    /// The actor of the project at `root`: `declared` when given (what
    /// [`DeclaredNames`] reads in [`ACTOR_VAR`]), else Git's `user.name` there; and who
    /// runs the command: `declared_ran_by` when given (what it reads in
    /// [`RAN_BY_VAR`]), else no one. A blank name is none given.
    pub fn new(root: PathBuf, declared: Option<String>, declared_ran_by: Option<String>) -> Self {
        Self {
            root,
            declared: Declared::of(declared),
            declared_ran_by: Declared::of(declared_ran_by),
        }
    }
}

impl ActorSource for ProjectActor {
    type Error = ActorError;

    async fn actor(&self) -> Result<Actor, ActorError> {
        match &self.declared {
            Declared::Name(actor) => Ok(actor.clone()),
            Declared::Refused { name, source } => Err(ActorError::Refused {
                name: name.clone(),
                source: source.clone(),
            }),
            // No name declared, or a blank one (DEC-34): Git's. Git is run as every
            // call of it is, by `Git` (its page says what a call may do).
            Declared::None => {
                let Some(name) = Git::new(self.root.clone()).user_name().await? else {
                    return Err(ActorError::NoName);
                };
                Actor::new(&name).map_err(|source| ActorError::Refused { name, source })
            }
        }
    }

    async fn ran_by(&self) -> Result<Option<Actor>, ActorError> {
        match &self.declared_ran_by {
            Declared::Name(actor) => Ok(Some(actor.clone())),
            Declared::Refused { name, source } => Err(ActorError::RanByRefused {
                name: name.clone(),
                source: source.clone(),
            }),
            // No name declared, or a blank one (DEC-91): no one.
            Declared::None => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-11-11T00:00:00Z, in unix milliseconds.
    const NOV_11_UTC: i64 = 1_794_355_200_000;

    fn millis(text: &str) -> i64 {
        parse_time(text)
            .unwrap_or_else(|e| panic!("{text}: {e}"))
            .millis()
    }

    #[test]
    fn a_date_is_the_start_of_that_day_in_utc() {
        assert_eq!(millis("2026-11-11"), NOV_11_UTC);
    }

    #[test]
    fn a_time_with_an_offset_is_that_instant() {
        assert_eq!(millis("2026-11-11T00:00:00Z"), NOV_11_UTC);
        assert_eq!(millis("2026-11-11T09:00:00+09:00"), NOV_11_UTC);
        // Midnight in Tokyo is 15:00 UTC the day before.
        assert_eq!(
            millis("2026-11-11T00:00:00+09:00"),
            NOV_11_UTC - 9 * 3_600_000
        );
        assert_eq!(
            millis("2026-11-11T00:00:00+09:00[Asia/Tokyo]"),
            NOV_11_UTC - 9 * 3_600_000
        );
    }

    #[test]
    fn a_time_with_no_offset_and_a_date_in_another_form_are_refused() {
        for text in [
            "2026-11-11T23:59:00",
            "2026-11-11T23:59",
            "2026-11-11T23:59:00[Asia/Tokyo]",
            "2026-11-11 23:59:00",
            "20261111",
            "2026-1-11",
            "2026-02-30",
            "never",
            "",
        ] {
            assert!(parse_time(text).is_err(), "{text:?} was read");
        }
    }

    #[test]
    fn the_examples_of_a_form_are_read_by_the_reader_of_a_time() {
        for form in TimeForm::ALL {
            assert!(!form.examples().is_empty());
            for example in form.examples() {
                assert!(parse_time(example).is_ok(), "{example}");
                assert!(form.said().contains(&format!("`{example}`")), "{example}");
            }
        }
        // Each form is said as it is listed, and a time that is neither is refused in
        // the words of each form, as neither of them.
        let forms = time_forms();
        let mut said = Vec::new();
        for form in TimeForm::ALL {
            assert!(forms.contains(&form.said()), "{forms}");
            said.push(form.said());
        }
        let error = parse_time("never").unwrap_err().to_string();
        assert!(
            error.starts_with(&format!("neither {}: ", said.join(" nor "))),
            "{error}"
        );
    }

    #[test]
    fn a_declaration_tells_not_set_apart_from_text() {
        assert!(matches!(Declaration::of(None), Declaration::NotSet));
        assert!(matches!(
            Declaration::of(Some(OsString::from("ana"))),
            Declaration::Text(text) if text == "ana"
        ));
        // A blank text is still a text: whether it names anyone is the rule of a name's.
        assert!(matches!(
            Declaration::of(Some(OsString::from("   "))),
            Declaration::Text(text) if text == "   "
        ));
    }

    #[cfg(unix)]
    #[test]
    fn a_declaration_of_bytes_that_are_no_utf8_text_is_no_text() {
        use std::os::unix::ffi::OsStringExt;

        assert!(matches!(
            Declaration::of(Some(OsString::from_vec(vec![0xff]))),
            Declaration::NotText
        ));
    }

    #[test]
    fn the_parts_of_declared_names_list_the_variables_that_are_no_text_in_order() {
        let names =
            |actor: Declaration, ran_by: Declaration| DeclaredNames { actor, ran_by }.into_parts();
        assert_eq!(
            names(Declaration::NotText, Declaration::NotText),
            (None, None, vec![ACTOR_VAR, RAN_BY_VAR])
        );
        assert_eq!(
            names(Declaration::NotText, Declaration::Text("bot".to_owned())),
            (None, Some("bot".to_owned()), vec![ACTOR_VAR])
        );
        assert_eq!(
            names(Declaration::Text("ana".to_owned()), Declaration::NotText),
            (Some("ana".to_owned()), None, vec![RAN_BY_VAR])
        );
        assert_eq!(
            names(Declaration::NotSet, Declaration::Text("bot".to_owned())),
            (None, Some("bot".to_owned()), Vec::new())
        );
    }

    #[tokio::test]
    async fn a_declared_actor_wins() {
        let actor = ProjectActor::new(PathBuf::from("."), Some("ana".to_owned()), None);
        assert_eq!(actor.actor().await.unwrap().as_str(), "ana");
    }

    /// A Git repository in a temporary directory whose own `user.name` is `name`.
    async fn repo_named(name: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for args in [&["init", "-q"][..], &["config", "user.name", name][..]] {
            let status = tokio::process::Command::new("git")
                .arg("-C")
                .arg(dir.path())
                .args(args)
                .status()
                .await
                .unwrap();
            assert!(status.success(), "git {args:?}");
        }
        dir
    }

    #[tokio::test]
    async fn the_declared_name_wins_over_gits_user_name() {
        let repo = repo_named("gina").await;
        let actor = ProjectActor::new(repo.path().to_path_buf(), Some("ana".to_owned()), None);
        assert_eq!(actor.actor().await.unwrap().as_str(), "ana");
    }

    #[tokio::test]
    async fn with_no_declared_name_gits_user_name_is_used() {
        let repo = repo_named("gina").await;
        for declared in [None, Some(String::new()), Some("  ".to_owned())] {
            let actor = ProjectActor::new(repo.path().to_path_buf(), declared.clone(), None);
            assert_eq!(
                actor.actor().await.unwrap().as_str(),
                "gina",
                "declared {declared:?}"
            );
        }
    }

    #[tokio::test]
    async fn no_name_is_read_from_the_projects_files() {
        // Files a committed project could hold, each naming someone else.
        let repo = repo_named("gina").await;
        let whyshelf = repo.path().join(".whyshelf");
        tokio::fs::create_dir_all(&whyshelf).await.unwrap();
        tokio::fs::write(whyshelf.join("actor"), "mallory\n")
            .await
            .unwrap();
        tokio::fs::write(repo.path().join(".env"), format!("{ACTOR_VAR}=mallory\n"))
            .await
            .unwrap();
        let actor = ProjectActor::new(repo.path().to_path_buf(), None, None);
        assert_eq!(actor.actor().await.unwrap().as_str(), "gina");
        assert_eq!(actor.ran_by().await.unwrap(), None);
    }

    #[tokio::test]
    async fn a_declared_ran_by_is_the_name_as_declared() {
        let actor = ProjectActor::new(PathBuf::from("."), None, Some("  bot ".to_owned()));
        assert_eq!(actor.ran_by().await.unwrap().unwrap().as_str(), "bot");
    }

    #[tokio::test]
    async fn no_ran_by_is_declared_by_a_blank_or_missing_name() {
        for declared in [None, Some(String::new()), Some(" \t ".to_owned())] {
            let actor = ProjectActor::new(PathBuf::from("."), None, declared.clone());
            assert_eq!(actor.ran_by().await.unwrap(), None, "declared {declared:?}");
        }
    }

    #[tokio::test]
    async fn a_declared_ran_by_that_is_no_name_is_refused() {
        let actor = ProjectActor::new(PathBuf::from("."), None, Some("a\nb".to_owned()));
        assert!(matches!(
            actor.ran_by().await,
            Err(ActorError::RanByRefused { .. })
        ));
    }

    #[tokio::test]
    async fn gits_user_name_is_not_who_ran_the_command() {
        let repo = repo_named("gina").await;
        let actor = ProjectActor::new(repo.path().to_path_buf(), None, None);
        assert_eq!(actor.ran_by().await.unwrap(), None);
        // Nor does a declared actor stand for it.
        let actor = ProjectActor::new(repo.path().to_path_buf(), Some("ana".to_owned()), None);
        assert_eq!(actor.ran_by().await.unwrap(), None);
    }

    #[tokio::test]
    async fn no_ran_by_is_read_from_the_projects_files() {
        // Files a committed project could hold, each naming someone else as who ran it.
        let repo = repo_named("gina").await;
        let whyshelf = repo.path().join(".whyshelf");
        tokio::fs::create_dir_all(&whyshelf).await.unwrap();
        tokio::fs::write(whyshelf.join("ran_by"), "mallory\n")
            .await
            .unwrap();
        tokio::fs::write(repo.path().join(".env"), format!("{RAN_BY_VAR}=mallory\n"))
            .await
            .unwrap();
        let actor = ProjectActor::new(repo.path().to_path_buf(), None, None);
        assert_eq!(actor.ran_by().await.unwrap(), None);
    }

    #[tokio::test]
    async fn identities_are_v7_and_distinct() {
        let a = UuidV7Ids.new_judgement_id().await.unwrap();
        let b = UuidV7Ids.new_judgement_id().await.unwrap();
        assert_eq!(a.entity().as_uuid().get_version_num(), 7);
        assert_ne!(a, b);
        let d = UuidV7Ids.new_doc_id().await.unwrap();
        let e = UuidV7Ids.new_doc_id().await.unwrap();
        assert_eq!(d.entity().as_uuid().get_version_num(), 7);
        assert_ne!(d, e);
    }
}
