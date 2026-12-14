//! How strongly a notice of `check` counts: the table `[check]` of a declaration.
//!
//! `check` lists some things that are not wrong yet and leaves the check clean: a
//! name a link to artifacts writes with nothing there (`absent`) is one, since a
//! name may be of evidence not written yet (DEC-6). Whether evidence may come after
//! the document that names it is the project's to say, so a project may declare
//! that such a notice fails the check:
//!
//! ```toml
//! [check]
//! absent = "error"   # "warn" (the default): listed, and the check stays clean
//! ```
//!
//! A key of `[check]` names a notice by the list of the answer of `check` it is in
//! ([`CheckedNotice`]); its value is a strength, one of the words of
//! [`FaultSeverity`]. A notice the table does not name, and a declaration with no
//! table, keep the default, [`FaultSeverity::Warn`]: the check is what it was. A
//! strength has no time: whether a notice fails the check is the same on every day.
//!
//! [`CheckRules::read`] is the one reader of the table, and [`CheckRules`] what a
//! check reads the strengths from; whether a notice fails the check is decided where
//! the check is told clean, not here.

use super::word::report;
use super::{FaultSeverity, SchemaProblem, WordAt, Words, read_word};

/// A notice of `check` whose strength the table `[check]` may declare, by the key it
/// is written under: the name of its list in the answer of `check`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CheckedNotice {
    /// A name a link to artifacts writes with nothing there: the list `absent`.
    Absent,
}

impl CheckedNotice {
    /// Every notice the table takes, in the order a problem lists their words.
    pub const ALL: [Self; 1] = [Self::Absent];

    /// The key of the notice in `[check]`: `absent`.
    pub fn word(self) -> &'static str {
        match self {
            Self::Absent => "absent",
        }
    }
}

impl Words for CheckedNotice {
    fn all() -> &'static [Self] {
        &CheckedNotice::ALL
    }

    fn word(self) -> &'static str {
        CheckedNotice::word(self)
    }
}

/// The table `[check]` as an adapter read it: each strength as the word written,
/// none when not written. [`CheckRules::read`] reads the words.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CheckDecl {
    /// The strength of a name with nothing there (`absent`), when written.
    pub absent: Option<String>,
}

/// How strongly each notice of `check` the declaration may speak of counts: one
/// strength for each, for the whole project. The default is [`FaultSeverity::Warn`]
/// for each, what `check` did before the table was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CheckRules {
    absent: FaultSeverity,
}

impl Default for CheckRules {
    fn default() -> Self {
        Self {
            absent: FaultSeverity::Warn,
        }
    }
}

impl CheckRules {
    /// The strengths `decl` declares; each word that is no strength is a problem
    /// pushed on `problems` ([`read_word`], said at [`WordAt::Check`]), and its
    /// notice keeps the default.
    pub fn read(decl: &CheckDecl, problems: &mut Vec<SchemaProblem>) -> Self {
        let absent = decl
            .absent
            .as_deref()
            .and_then(|word| {
                report(
                    read_word(
                        word,
                        WordAt::Check {
                            notice: CheckedNotice::Absent,
                        },
                    ),
                    problems,
                )
            })
            .unwrap_or(FaultSeverity::Warn);
        Self { absent }
    }

    /// How strongly a name with nothing there counts: [`FaultSeverity::Error`] fails
    /// the check, [`FaultSeverity::Warn`] lists it and leaves the check clean.
    pub fn absent(&self) -> FaultSeverity {
        self.absent
    }
}
