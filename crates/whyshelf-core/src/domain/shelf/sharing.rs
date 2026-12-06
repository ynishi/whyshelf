//! Whether the version control leaves out a part of the project a clone must have.
//!
//! The gate (`check`) reads the declaration and the ledger of the tree it runs in. A
//! clone has only what the version control keeps, so a gate that reads a part the
//! version control leaves out reads what a clone does not have: approvals that stand
//! here and are not there. Which parts a clone must have is [`SharedPart::GATE`], the
//! one place that says it.
//!
//! ```text
//!   SharedPart::GATE --(the adapter of the version control)--> SharingReading
//!                       each part asked as paths (Asked),         (Unasked, or what
//!                       each path kept or left out (PathFound)     was found per ask)
//!   SharingReading ---- SharingCheck::of -----------------------> SharingCheck
//!                                                                  (Unshared: one part
//!                                                                   left out for one
//!                                                                   reason)
//! ```
//!
//! The adapter says what it asked ([`Asked`]) and what it found ([`PathFound`]),
//! including how a rule reached an ask ([`Reached`]): this module never reads a path
//! to tell what kind of thing it is or whether a link was on its way. Which paths a
//! part is, and how they are asked, is the adapter's; how what it found is grouped,
//! counted and told is [`SharingCheck::of`]'s and the [`Display`](fmt::Display) of
//! [`Unshared`]'s.
//!
//! No version control to ask, or a project outside one, is [`Unasked`] and clean: a
//! project need not be under version control. A version control that is there and
//! cannot be asked is no value of this module: it is the port's error, a run that
//! failed, never a pass.

use std::fmt;
use std::num::NonZeroU32;

use crate::domain::location::RelPath;
use crate::domain::nonempty::{NonBlank, NonEmptyVec};

/// A part of a project that a clone must have for its gate to read what this tree
/// reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SharedPart {
    /// The declaration of the books.
    Declaration,
    /// The ledger: the records of what was decided.
    Ledger,
    /// The map of who commits under which name (`.whyshelf/commits.toml`), when the
    /// tree holds one: a clone without it has a gate that asks nothing of who wrote a
    /// record.
    Commits,
}

impl SharedPart {
    /// Every part the gate reads, in the order they are told: the one place that says
    /// what is to be committed so that a clone checks as this tree does.
    pub const GATE: [SharedPart; 3] = [
        SharedPart::Declaration,
        SharedPart::Ledger,
        SharedPart::Commits,
    ];
}

/// A rule of the version control that leaves a path out, as it names it: the file the
/// rule is in (from the repository's top, or as configured for a file outside it), its
/// line (from 1) and its pattern as written.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IgnoreRule {
    file: NonBlank,
    line: NonZeroU32,
    pattern: NonBlank,
}

impl IgnoreRule {
    /// The rule in `file` at `line`, written `pattern`.
    pub fn new(file: NonBlank, line: NonZeroU32, pattern: NonBlank) -> Self {
        Self {
            file,
            line,
            pattern,
        }
    }

    /// The file the rule is in, as the version control names it.
    pub fn file(&self) -> &NonBlank {
        &self.file
    }

    /// Its line in the file, from 1.
    pub fn line(&self) -> NonZeroU32 {
        self.line
    }

    /// The pattern, as written.
    pub fn pattern(&self) -> &NonBlank {
        &self.pattern
    }
}

/// What was asked about: a path of a part, of one kind.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Asked {
    /// The file of the declaration.
    Declaration(RelPath),
    /// The directory of the ledger, as the place the records `judge` writes go:
    /// whether a record written there now would be left out.
    NewRecords(RelPath),
    /// A record that is there: one no commit tracks, or one that is a link, which a
    /// clone may not follow though it is tracked.
    Record(RelPath),
    /// The file of the map of who commits under which name.
    Commits(RelPath),
}

impl Asked {
    /// The part it is a path of.
    pub fn part(&self) -> SharedPart {
        match self {
            Self::Declaration(_) => SharedPart::Declaration,
            Self::NewRecords(_) | Self::Record(_) => SharedPart::Ledger,
            Self::Commits(_) => SharedPart::Commits,
        }
    }

    /// The path, as the adapter asked it.
    pub fn path(&self) -> &RelPath {
        match self {
            Self::Declaration(path)
            | Self::NewRecords(path)
            | Self::Record(path)
            | Self::Commits(path) => path,
        }
    }
}

/// Where a link that leaves the tree leads (a link that stays inside the tree is
/// followed, and is no reason): out of the project's tree, or nowhere a reader can
/// follow (broken, a loop, a part that is no directory, too long a chain). A clone has
/// neither, so the two are not told apart further.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LinkLeads {
    /// Out of the project's tree.
    Outside,
    /// Nowhere a reader can follow.
    Nowhere,
}

/// How a rule reached one ask: at the path asked, or at another path (past a link
/// inside the tree: where it led, or the link entry itself). Made by the adapter,
/// which knows what it asked the version control.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Reached {
    /// At the path asked.
    Itself,
    /// At this path.
    At(RelPath),
}

/// Why a path is not in a clone.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LeftOut {
    /// A rule of the version control leaves it out, reached as `reached` says.
    Ignored {
        /// The rule.
        rule: IgnoreRule,
        /// Where the rule reached it.
        reached: Reached,
    },
    /// A link on its way leaves the tree (or leads nowhere): the version control keeps
    /// the link, not what is behind it.
    BeyondLink {
        /// The link, as the tree names it.
        link: RelPath,
        /// Where it leads.
        leads: LinkLeads,
    },
}

/// What the version control says of one path asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathFound {
    /// A clone has it (or will, once it is committed).
    Kept,
    /// A clone does not have it, and why.
    LeftOut(LeftOut),
}

/// One ask and what was found for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathReading {
    /// What was asked.
    pub asked: Asked,
    /// What was found.
    pub found: PathFound,
}

/// Why nothing was asked. (A version control that is there and could not be asked is
/// no value: it is the port's error, a run that failed.)
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Unasked {
    /// The project is in no repository of the version control.
    NotARepository,
    /// No version control can be run here.
    NoVersionControl,
}

/// What the port answers: why nothing was asked, or what was found for each ask, in
/// the order asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SharingReading {
    /// Nothing was asked.
    Unasked(Unasked),
    /// What was found for each ask.
    Read(Vec<PathReading>),
}

/// The one reason an [`Unshared`] is of: what groups the paths.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Reason {
    /// A rule of the version control.
    Rule(IgnoreRule),
    /// A link that leaves the tree, or leads nowhere.
    Link {
        /// The link, as the tree names it.
        link: RelPath,
        /// Where it leads.
        leads: LinkLeads,
    },
}

/// One part left out for one reason, with everything asked of it that this leaves out,
/// in the order asked, each with how the reason reached it. Made by
/// [`SharingCheck::of`] only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unshared {
    reason: Reason,
    asked: NonEmptyVec<(Asked, Reached)>,
}

impl Unshared {
    /// The part: the one every ask of it is of (one part per `Unshared`, as
    /// [`SharingCheck::of`] groups them).
    pub fn part(&self) -> SharedPart {
        self.asked.first().0.part()
    }

    /// The reason.
    pub fn reason(&self) -> &Reason {
        &self.reason
    }

    /// Every ask the reason leaves out, in the order asked, each with how the reason
    /// reached it.
    pub fn asked(&self) -> &NonEmptyVec<(Asked, Reached)> {
        &self.asked
    }

    /// How many records that are there it leaves out ([`Asked::Record`]).
    pub fn records(&self) -> usize {
        self.asked
            .iter()
            .filter(|(asked, _)| matches!(asked, Asked::Record(_)))
            .count()
    }

    /// Whether it leaves out a record written now ([`Asked::NewRecords`]).
    pub fn new_records(&self) -> bool {
        self.asked
            .iter()
            .any(|(asked, _)| matches!(asked, Asked::NewRecords(_)))
    }

    /// The ask the sentence names first, with how the reason reached it: the
    /// declaration, the directory of the ledger, or else the first record.
    fn headline(&self) -> &(Asked, Reached) {
        self.asked
            .iter()
            .find(|(asked, _)| !matches!(asked, Asked::Record(_)))
            .unwrap_or_else(|| self.asked.first())
    }
}

/// The judgement of what the version control leaves out: made by
/// [`SharingCheck::of`] only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SharingCheck {
    /// Nothing was asked, and why: clean.
    Unasked(Unasked),
    /// What was asked, grouped by part and reason: clean when nothing is left out.
    Asked(Vec<Unshared>),
}

impl SharingCheck {
    /// The judgement of `reading`: every path left out made a reason ([`Reason`]),
    /// with how it was reached as the adapter said it, and grouped by part and reason,
    /// one [`Unshared`] for each, the parts in the order of [`SharedPart::GATE`], the
    /// reasons and the asks of each in the order they were read. A path kept is no
    /// fault.
    pub fn of(reading: SharingReading) -> Self {
        let readings = match reading {
            SharingReading::Unasked(why) => return Self::Unasked(why),
            SharingReading::Read(readings) => readings,
        };
        let mut unshared: Vec<Unshared> = Vec::new();
        for part in SharedPart::GATE {
            let first_of_part = unshared.len();
            for PathReading { asked, found } in &readings {
                if asked.part() != part {
                    continue;
                }
                let PathFound::LeftOut(left) = found else {
                    continue;
                };
                let (reason, reached) = match left {
                    LeftOut::Ignored { rule, reached } => {
                        (Reason::Rule(rule.clone()), reached.clone())
                    }
                    LeftOut::BeyondLink { link, leads } => (
                        Reason::Link {
                            link: link.clone(),
                            leads: *leads,
                        },
                        Reached::Itself,
                    ),
                };
                let one = (asked.clone(), reached);
                match unshared[first_of_part..]
                    .iter_mut()
                    .find(|u| u.reason == reason)
                {
                    Some(group) => group.asked.push(one),
                    None => unshared.push(Unshared {
                        reason,
                        asked: NonEmptyVec::new(one, Vec::new()),
                    }),
                }
            }
        }
        Self::Asked(unshared)
    }

    /// Whether a clone has every part the gate reads: nothing was asked, or nothing
    /// asked is left out.
    pub fn is_clean(&self) -> bool {
        self.unshared().is_empty()
    }

    /// The parts left out, each for one reason (none when nothing was asked).
    pub fn unshared(&self) -> &[Unshared] {
        match self {
            Self::Unasked(_) => &[],
            Self::Asked(unshared) => unshared,
        }
    }
}

/// The one sentence of a part left out, with how to mend it, read from the part, the
/// reason, how it was reached, how many records are left out and whether a record
/// written now would be. It never asks to force a path past a rule: the mend is the
/// rule, or the link.
impl fmt::Display for Unshared {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (head, reached) = self.headline();
        let records = self.records();
        // What is left out, named as the sentence's subject.
        match (self.part(), head) {
            (SharedPart::Declaration, _) => write!(f, "the declaration {}", head.path())?,
            (SharedPart::Ledger, Asked::Record(_)) if records == 1 => {
                write!(f, "the record {} of the ledger", head.path())?;
            }
            (SharedPart::Ledger, Asked::Record(_)) => write!(
                f,
                "{records} records of the ledger, the first {},",
                head.path()
            )?,
            (SharedPart::Ledger, _) => write!(f, "the ledger {}", head.path())?,
            (SharedPart::Commits, _) => write!(f, "the map of committers {}", head.path())?,
        }
        if let Reached::At(at) = reached {
            write!(f, " (through a link, at {at})")?;
        }
        let many = matches!(head, Asked::Record(_)) && records > 1;
        match &self.reason {
            Reason::Rule(rule) => {
                write!(
                    f,
                    " {} left out of version control by the rule `{}` ({} line {})",
                    if many { "are" } else { "is" },
                    rule.pattern(),
                    rule.file(),
                    rule.line()
                )?;
                match (self.part(), self.new_records()) {
                    (SharedPart::Declaration, _) => f.write_str(
                        ", so a clone has no declaration: change the rule so that it leaves the file in, and commit the file",
                    ),
                    (SharedPart::Ledger, true) => {
                        f.write_str(": a record judge writes there is not committed")?;
                        match records {
                            0 => {}
                            1 => f.write_str(", and 1 record there is left out already")?,
                            n => write!(f, ", and {n} records there are left out already")?,
                        }
                        f.write_str(
                            ", so a clone has none of the decisions this tree reads; change the rule so that it leaves the ledger in, and commit its records",
                        )
                    }
                    (SharedPart::Ledger, false) => f.write_str(
                        ", so a clone does not have the decisions this tree reads there; change the rule so that it leaves the ledger in, and commit its records",
                    ),
                    (SharedPart::Commits, _) => f.write_str(
                        ", so a clone has no rule of who commits under which name and its gate asks nothing of who wrote a record: change the rule so that it leaves the file in, and commit the file",
                    ),
                }
            }
            Reason::Link { link, leads } => {
                write!(
                    f,
                    " {} behind the symbolic link {link}, which leads ",
                    if many { "are" } else { "is" }
                )?;
                f.write_str(match leads {
                    LinkLeads::Outside => "out of the project",
                    LinkLeads::Nowhere => {
                        "nowhere a clone can follow (broken, a loop or too long a chain, or a part that is no directory)"
                    }
                })?;
                f.write_str(
                    ": version control keeps the link and not what it points to, so a clone does not have it; put the directory in place of the link, or point the link inside the project and commit what it points to",
                )
            }
        }
    }
}

#[cfg(test)]
mod tests;
