//! How strongly a notice of `check` counts, and which notices it is asked to compute:
//! the table `[check]` of a declaration.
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
//! unmet = { candidates = 5, field = "unrelated", strength = "error" }
//! ```
//!
//! A key of `[check]` names a notice by the list of the answer of `check` it is in
//! ([`CheckedNotice`]). The value of `absent` is a strength, one of the words of
//! [`FaultSeverity`]. A notice the table does not name, and a declaration with no
//! table, keep the default, [`FaultSeverity::Warn`]: the check is what it was. A
//! strength has no time: whether a notice fails the check is the same on every day.
//!
//! `unmet` asks for a list that is not computed unless it is declared, so its value
//! is a table ([`UnmetDecl`]) and not a strength alone: how many related approved
//! documents of a pending document are looked at (`candidates`), the field of a book
//! in which a document says it read one and found it unrelated (`field`), and a
//! strength (`strength`, `warn` when not written). A project that does not write
//! `unmet` has nothing computed, and the check is what it was.
//!
//! [`CheckRules::read`] is the one reader of the table, [`UnmetRule::check_books`] the
//! one place the field it names is held against the books, and [`CheckRules`] what a
//! check reads the strengths from; whether a notice fails the check is decided where
//! the check is told clean, not here.

use std::num::NonZeroUsize;

use super::word::report;
use super::{
    BookName, BookSchema, Declared, EntryName, FaultSeverity, FieldPresence, FieldType, NamePlace,
    ScalarType, SchemaProblem, WordAt, Words, read_word,
};

/// A notice of `check` whose strength the table `[check]` may declare, by the key it
/// is written under: the name of its list in the answer of `check`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CheckedNotice {
    /// A name a link to artifacts writes with nothing there: the list `absent`.
    Absent,
    /// A related approved document a pending document has not met: the list `unmet`.
    Unmet,
}

impl CheckedNotice {
    /// Every notice the table takes, in the order a problem lists their words.
    pub const ALL: [Self; 2] = [Self::Absent, Self::Unmet];

    /// The key of the notice in `[check]`: `absent` or `unmet`.
    pub fn word(self) -> &'static str {
        match self {
            Self::Absent => "absent",
            Self::Unmet => "unmet",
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

/// The value of `unmet` in `[check]` as an adapter read it: each value as written.
/// [`CheckRules::read`] reads them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnmetDecl {
    /// How many related approved documents of a pending document are looked at, as
    /// written.
    pub candidates: i64,
    /// The name of the field a document says what it read and found unrelated in, as
    /// written.
    pub field: String,
    /// The strength, when written.
    pub strength: Option<String>,
}

/// The table `[check]` as an adapter read it: each value as written, none when not
/// written. [`CheckRules::read`] reads them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CheckDecl {
    /// The strength of a name with nothing there (`absent`), when written.
    pub absent: Option<String>,
    /// The related approved documents a pending document has not met (`unmet`), when
    /// written.
    pub unmet: Option<UnmetDecl>,
}

/// The list of the related approved documents a pending document has not met, as the
/// declaration asks for it: how many of them are looked at, the field that says a
/// document was read and found unrelated, and how strongly the list counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnmetRule {
    candidates: NonZeroUsize,
    field: EntryName,
    strength: FaultSeverity,
}

impl UnmetRule {
    /// How many related approved documents of a pending document are looked at: the
    /// first of them in the order of `related`.
    pub fn candidates(&self) -> NonZeroUsize {
        self.candidates
    }

    /// The field in which a document names the approved documents it read and found
    /// unrelated. A book that declares it has its pending documents looked at, and
    /// the words of the field are no words of the document for `related`.
    pub fn field(&self) -> &EntryName {
        &self.field
    }

    /// How strongly the list counts: [`FaultSeverity::Error`] fails the check,
    /// [`FaultSeverity::Warn`] lists it and leaves the check clean.
    pub fn strength(&self) -> FaultSeverity {
        self.strength
    }

    /// Holds the field the rule names against the books, once they are read and sound:
    /// a book that declares it as anything but an optional `list` is a problem
    /// ([`SchemaProblem::UnmetFieldType`]), and so is no book declaring it
    /// ([`SchemaProblem::UnmetFieldUndeclared`]). The one place it is held.
    pub(super) fn check_books(
        &self,
        books: &Declared<BookName, BookSchema>,
        problems: &mut Vec<SchemaProblem>,
    ) {
        let mut declared = false;
        for book in books.values() {
            let Some(field) = book.fields().get(&self.field) else {
                continue;
            };
            declared = true;
            let is_list = matches!(field.ty, FieldType::Scalar(ScalarType::TextList));
            if !is_list || field.presence != FieldPresence::Optional {
                problems.push(SchemaProblem::UnmetFieldType {
                    book: book.name().clone(),
                    field: self.field.clone(),
                });
            }
        }
        if !declared {
            problems.push(SchemaProblem::UnmetFieldUndeclared {
                field: self.field.clone(),
            });
        }
    }
}

/// How strongly each notice of `check` the declaration may speak of counts: one
/// strength for each, for the whole project. The default is [`FaultSeverity::Warn`]
/// for each, what `check` did before the table was read. The list of the documents not
/// met is computed only when the declaration asks for it ([`unmet`](Self::unmet)).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckRules {
    absent: FaultSeverity,
    unmet: Option<UnmetRule>,
}

impl Default for CheckRules {
    fn default() -> Self {
        Self {
            absent: FaultSeverity::Warn,
            unmet: None,
        }
    }
}

impl CheckRules {
    /// The rules `decl` declares; each word that is no strength, a number of
    /// candidates below 1 and a name that breaks the grammar of names is a problem
    /// pushed on `problems` ([`read_word`], said at [`WordAt::Check`]). A notice whose
    /// strength is no word of one keeps the default, [`FaultSeverity::Warn`], `unmet`
    /// included; `unmet` with fewer than one candidate or a name that breaks the
    /// grammar is not asked for.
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
        let unmet = decl
            .unmet
            .as_ref()
            .and_then(|unmet| Self::read_unmet(unmet, problems));
        Self { absent, unmet }
    }

    fn read_unmet(decl: &UnmetDecl, problems: &mut Vec<SchemaProblem>) -> Option<UnmetRule> {
        let candidates = usize::try_from(decl.candidates)
            .ok()
            .and_then(NonZeroUsize::new);
        if candidates.is_none() {
            problems.push(SchemaProblem::UnmetCandidates {
                written: decl.candidates,
            });
        }
        let field = match EntryName::new(&decl.field) {
            Ok(field) => Some(field),
            Err(why) => {
                problems.push(SchemaProblem::BadName {
                    place: NamePlace::CheckUnmet,
                    text: decl.field.clone(),
                    why,
                });
                None
            }
        };
        let strength = decl
            .strength
            .as_deref()
            .and_then(|word| {
                report(
                    read_word(
                        word,
                        WordAt::Check {
                            notice: CheckedNotice::Unmet,
                        },
                    ),
                    problems,
                )
            })
            .unwrap_or(FaultSeverity::Warn);
        Some(UnmetRule {
            candidates: candidates?,
            field: field?,
            strength,
        })
    }

    /// How strongly a name with nothing there counts: [`FaultSeverity::Error`] fails
    /// the check, [`FaultSeverity::Warn`] lists it and leaves the check clean.
    pub fn absent(&self) -> FaultSeverity {
        self.absent
    }

    /// The list of the related approved documents a pending document has not met, as
    /// the declaration asks for it; none when `[check]` does not write `unmet`, and
    /// then nothing of it is computed.
    pub fn unmet(&self) -> Option<&UnmetRule> {
        self.unmet.as_ref()
    }
}
