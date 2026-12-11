//! The answer of `check` ([`BooksCheckOut`]): the books counted, what is wrong around
//! the documents, and the gaps, names and exemptions it lists; and the lines it writes
//! on stderr beside it ([`check_warnings`], [`check_notes`]). What the version control
//! leaves out ([`IgnoredOut`]) is written here for `init` too.

use schemars::JsonSchema;
use serde::Serialize;
use whyshelf_core::app::shelf::{
    Awaiting, BooksCheck, CheckFault, CommitsCheck, DeclarationCheck, HealthFault, Names,
};
use whyshelf_core::domain::shelf::build::DocProblem;
use whyshelf_core::domain::shelf::commits::{
    BaseUnusable, CommitsUnusable, LEDGER_THROUGH_LINK, MAP_THROUGH_LINK,
};
use whyshelf_core::domain::shelf::coverage::{CoverTarget, LinkProblem};
use whyshelf_core::domain::shelf::doc::{KeyCollision, UnresolvedWhy};
use whyshelf_core::domain::shelf::freshness::{LinkFaultCount, ToldFault};
use whyshelf_core::domain::shelf::ledger::{
    Candidates, ReinterpretationWarning, SameMeaningEdge, ShortSameMeaning,
};
use whyshelf_core::domain::shelf::schema::{CoverSeverity, FaultSeverity};
use whyshelf_core::domain::shelf::sharing::{
    Asked, LinkLeads, Reached, Reason, SharedPart, SharingCheck, Unasked, Unshared,
};
use whyshelf_core::domain::shelf::untold::untold_causes;
use whyshelf_core::domain::words::{Join, Mark, listed};

use super::cause::{
    CountOut, RowTellerOut, SeverityOut, absent_detail, moved_detail, unneeded_word,
};
use super::contrast::COMMITS_FILE;
use super::cover::{
    CoverLinkOut, ExemptArtifactOut, RepeatedArtifactOut, UncoveredArtifactOut,
    UnneededArtifactOut, artifact_lists, cover_link, exemption_lines, not_whole_sentence,
    problems_of, selects_nothing_sentence, warn_lines,
};
use super::next::next_and_steps;
use super::step::StepOut;
use super::untold::{CHECK_UNTOLD, untold_line};
use super::words::{plural, ran_by, schema_problem, untold_out};
use super::{
    AbsentOut, DocRef, ExemptOut, HealthOut, MovedNameOut, Namer, NextRoot, RepeatedOut,
    UnknownOut, UnneededOut, standing,
};

/// One book, counted.
#[derive(Debug, Serialize, JsonSchema)]
pub struct BookOut {
    /// The name.
    pub name: String,
    /// The directory.
    pub dir: String,
    /// Valid documents.
    pub valid: usize,
    /// Files under it that are no valid document.
    pub invalid: usize,
    /// How many files in its range it skipped, which are no document of it
    /// (`without_front_matter = "skip"`); the length of `skipped_files`.
    pub skipped: usize,
    /// The files it skipped, each with why, in the order they were read. A file out
    /// of the range (`include`, `exclude`) is not listed: it is not read.
    pub skipped_files: Vec<SkippedOut>,
}

/// A file a book skipped.
#[derive(Debug, Serialize, JsonSchema)]
pub struct SkippedOut {
    /// The file, relative to the project root.
    pub path: String,
    /// Why: `no_front_matter`.
    pub why: &'static str,
}

/// The answer of `check`.
///
/// Beside it, on stderr, `check` writes one line per entry of `uncovered` of
/// strength `warn` ([`check_warnings`]), since such a gap leaves the check clean
/// and a run that shows the answer only when it fails would show it nowhere.
#[derive(Debug, Serialize, JsonSchema)]
pub struct BooksCheckOut {
    /// Whether nothing is wrong.
    pub clean: bool,
    /// Each thing that keeps `clean` false, one entry each, by `kind`, with a sentence
    /// (`detail`): empty exactly when `clean` is true. Which entries count is the
    /// library's (`BooksCheck::faults`); each is also in the list of its kind.
    pub faults: Vec<CheckFaultOut>,
    /// The problems of the declaration; when there are any, nothing else of the
    /// declaration was read.
    pub schema_problems: Vec<String>,
    /// What is wrong with the map of committers (`.whyshelf/commits.toml`), read
    /// first and apart from the declaration, so told whether the declaration is sound
    /// or not; each makes `clean` false. Empty when the project has no map.
    pub commits_problems: Vec<CommitsProblemOut>,
    /// The books, in the order the declaration writes them.
    pub books: Vec<BookOut>,
    /// What is wrong around the documents.
    pub health: Option<HealthOut>,
    /// Whether the version control leaves out of a clone the declaration, the ledger
    /// or the map of committers, which a clone needs to check as this tree does: an
    /// entry of `faults` makes `clean` false. Null when the declaration is refused (nothing else was
    /// read).
    pub ignored: Option<IgnoredOut>,
    /// Every link of a valid document, of any meaning, that cannot be followed, each
    /// with where its row says it (`told_by`) and whether it counts (`counts`:
    /// `fails` at `severity`, or `aside` for a document decided against, as `aside`
    /// says): as the assessment made them, in its order. An entry that `fails` at
    /// `error` makes `clean` false ([`BooksCheck::is_clean`]'s rule).
    pub unresolved: Vec<LinkFaultOut>,
    /// The documents a covering link is expected to reach and does not, each with
    /// the strength of the link; which strength makes `clean` false is
    /// [`BooksCheck::is_clean`]'s rule.
    pub uncovered: Vec<UncoveredOut>,
    /// The names of pending and approved documents with nothing there (for the
    /// space `file`, paths that name no file); they leave `clean` as it is, since a
    /// name may be of evidence not written yet.
    pub absent: Vec<AbsentOut>,
    /// The names of pending and approved documents their adapter cannot tell about
    /// now; they leave `clean` as it is, and no approval can be made on one.
    pub unknown: Vec<UnknownOut>,
    /// The names links still write that an approval pinned and people declared
    /// moved since (`judge moved`): the approval is stale, and the link is to write
    /// `moved_to`. They leave `clean` as it is.
    pub moved: Vec<MovedNameOut>,
    /// The exemptions that stand and take the place of a gap (`judge exempt`), each
    /// with who, when and why: an exempt document is not in `uncovered` for that
    /// link, and leaves `clean` as it is whatever the strength.
    pub exempt: Vec<ExemptOut>,
    /// The exemptions that stand and are no longer needed, each with why (the
    /// notice `exemption_unneeded`); they leave `clean` as it is.
    pub exemption_unneeded: Vec<UnneededOut>,
    /// The documents two or more exemptions that stand exempt from one link (the
    /// notice `exemption_repeated`), as merged branches can leave them; they leave
    /// `clean` as it is.
    pub exemption_repeated: Vec<RepeatedOut>,
    /// The approvals whose content fewer different names read than their rule of
    /// who may decide asks for, at any freshness (`standing` is `awaiting` when it is
    /// fresh): another name is to approve the same content. They leave `clean` as it
    /// is. Left out when there is none, as there never is where no rule asks for more
    /// than one name.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub awaiting: Vec<AwaitingEntryOut>,
    /// The edits declared to keep the meaning by fewer different names than they
    /// need, that a pin that stale reads now meets: they join nothing until
    /// more names declare them. They leave `clean` as it is. Left out when there is
    /// none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub same_meaning_short: Vec<SameMeaningShortOut>,
    /// The names of artifacts a covering link to artifacts is expected to reach and
    /// nobody does, each with the strength of the link (the artifact counterpart of
    /// `uncovered`); which strength makes `clean` false is [`BooksCheck::is_clean`]'s
    /// rule.
    pub artifact_uncovered: Vec<UncoveredArtifactOut>,
    /// The exemptions of artifacts that stand and take the place of a gap
    /// (`judge exempt --artifact`), each with who, when and why: an exempt name is
    /// not in `artifact_uncovered` for that link, and leaves `clean` as it is
    /// whatever the strength.
    pub artifact_exempt: Vec<ExemptArtifactOut>,
    /// The exemptions of artifacts that stand and are no longer needed, each with
    /// why (`reached`, `not_declared`, `no_cover`, `other_space`, `not_listed`); they
    /// leave `clean` as it is. A name that `judge moved` moved is `not_listed` under
    /// the exemption of its old name.
    pub artifact_exemption_unneeded: Vec<UnneededArtifactOut>,
    /// The artifacts two or more exemptions that stand exempt from one link; they
    /// leave `clean` as it is.
    pub artifact_exemption_repeated: Vec<RepeatedArtifactOut>,
    /// Each covering link to artifacts: its selection, and whether the listing of the
    /// names it takes is the whole (`completeness`: `all`, `partial`, `cannot_list`).
    /// A link of strength `error` whose listing is not the whole, or whose selection
    /// takes no name, makes `clean` false: a gap cannot be ruled out, or the cover
    /// expects nothing.
    pub artifact_cover: Vec<CoverLinkOut>,
    /// The keys that two or more files write, one entry for each key, with every
    /// file and the identity of each that could be read. Each of the files is
    /// invalid (`health.invalid` says so with a problem that names the others), so
    /// the entries leave `clean` as it is. Which file is to take another key is not
    /// said: it is for a person to decide. Left out when there is none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub collisions: Vec<CollisionOut>,
}

/// One thing that keeps `check` from being clean, by `kind`. Each has a sentence for a
/// person (`detail`); a field beside it is of the kinds that have it only.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CheckFaultOut {
    /// A problem of the declaration of the books (nothing else was read).
    Schema {
        /// A sentence for a person.
        detail: String,
    },
    /// A problem of the map of committers: an entry of `commits_problems`.
    Commits {
        /// The file, relative to the project root: the map, or the ledger's directory.
        file: String,
        /// The sentences of that entry, joined by `; `.
        detail: String,
    },
    /// A part the version control leaves out of a clone: an entry of `ignored.faults`,
    /// with its fields as it has them there (`why`, `part`, `asked`, `rule` or `link`,
    /// and its sentence, `detail`).
    LeftOut {
        /// The entry of `ignored.faults`.
        #[serde(flatten)]
        fault: IgnoredFaultOut,
    },
    /// A book whose directory is not there: an entry of `health.book_dirs`.
    BookDir {
        /// The book.
        book: String,
        /// The directory, as declared.
        dir: String,
        /// The sentence of that entry.
        detail: String,
    },
    /// A file that is no valid document: an entry of `health.invalid`.
    Invalid {
        /// The file, relative to the project root.
        file: String,
        /// What is wrong, as the entry of `health.invalid` has it.
        problems: Vec<String>,
        /// The keys of documents the problems name (`book:KEY`): of each problem that
        /// says another file writes the file's key too, in the order of the problems.
        keys: Vec<String>,
        /// A sentence for a person, with each problem.
        detail: String,
    },
    /// A cycle: an entry of `health.cycles`.
    Cycle {
        /// The documents of the cycle.
        docs: Vec<DocRef>,
        /// A sentence for a person.
        detail: String,
    },
    /// Records of the ledger that contradict one another: an entry of
    /// `health.ledger_problems`.
    LedgerProblem {
        /// A sentence for a person.
        detail: String,
    },
    /// A file of the ledger that is no record: an entry of `health.unreadable_records`.
    UnreadableRecord {
        /// The file, relative to the project root.
        file: String,
        /// A sentence for a person.
        detail: String,
    },
    /// A link that cannot be followed and fails at `error`: an entry of `unresolved`.
    UnresolvedLink {
        /// The document that holds the link.
        doc: DocRef,
        /// The link.
        link: String,
        /// A sentence for a person.
        detail: String,
    },
    /// A document a covering link of strength `error` does not reach: an entry of
    /// `uncovered`.
    Uncovered {
        /// The document.
        doc: DocRef,
        /// The covering link, as `<book>.<link>`.
        link: String,
        /// A sentence for a person.
        detail: String,
    },
    /// A name, or a part, a covering link to artifacts of strength `error` does not
    /// reach: an entry of `artifact_uncovered`.
    ArtifactUncovered {
        /// The name (for a part, its name).
        name: String,
        /// The covering link, as `<book>.<link>`.
        link: String,
        /// A sentence for a person.
        detail: String,
    },
    /// A covering link to artifacts that cannot be assessed as it declares, whatever
    /// its strength.
    CoverUnsound {
        /// The covering link, as `<book>.<link>`.
        link: String,
        /// A sentence for a person, with each problem.
        detail: String,
    },
    /// A covering link to artifacts of strength `error` whose listing is not the whole.
    CoverNotWhole {
        /// The covering link, as `<book>.<link>`.
        link: String,
        /// A sentence for a person.
        detail: String,
    },
    /// A covering link to artifacts of strength `error` whose selection takes no name.
    CoverSelectsNothing {
        /// The covering link, as `<book>.<link>`.
        link: String,
        /// A sentence for a person.
        detail: String,
    },
}

impl CheckFaultOut {
    /// Its sentence for a person, whatever its kind.
    pub(super) fn detail(&self) -> &str {
        match self {
            Self::LeftOut { fault } => fault.detail(),
            Self::Schema { detail }
            | Self::Commits { detail, .. }
            | Self::BookDir { detail, .. }
            | Self::Invalid { detail, .. }
            | Self::Cycle { detail, .. }
            | Self::LedgerProblem { detail }
            | Self::UnreadableRecord { detail, .. }
            | Self::UnresolvedLink { detail, .. }
            | Self::Uncovered { detail, .. }
            | Self::ArtifactUncovered { detail, .. }
            | Self::CoverUnsound { detail, .. }
            | Self::CoverNotWhole { detail, .. }
            | Self::CoverSelectsNothing { detail, .. } => detail,
        }
    }
}

/// The sentence of a link that cannot be followed, with the document that holds it: the
/// one place it is written, for the line of `check` on stderr and the `detail` of its
/// fault.
fn unresolved_sentence(names: &Names, told: &ToldFault) -> String {
    let doc = names
        .key_of(told.doc)
        .map_or_else(|| told.doc.to_string(), ToString::to_string);
    format!(
        "{doc} holds the link `{}`: {}",
        told.fault.link, told.fault.unresolved
    )
}

impl Namer<'_> {
    /// A document as a sentence names it: its key, else its identity.
    fn label_of(&self, id: whyshelf_core::domain::id::DocId) -> String {
        self.0
            .key_of(id)
            .map_or_else(|| id.to_string(), ToString::to_string)
    }

    /// The entry of one fault of `check` ([`BooksCheck::faults`]): which fault it is is
    /// the library's; here it is written.
    fn check_fault(&self, fault: &CheckFault<'_>) -> CheckFaultOut {
        match fault {
            CheckFault::Schema(problem) => CheckFaultOut::Schema {
                detail: format!("the declaration of the books: {}", schema_problem(problem)),
            },
            CheckFault::Commits(problem) => {
                let out = commits_problem(problem);
                CheckFaultOut::Commits {
                    file: out.file.to_owned(),
                    detail: out.details.join("; "),
                }
            }
            CheckFault::LeftOut(unshared) => CheckFaultOut::LeftOut {
                fault: IgnoredFaultOut::from(*unshared),
            },
            CheckFault::Health(HealthFault::BookDir(told)) => CheckFaultOut::BookDir {
                book: told.fault.book().to_string(),
                dir: told.fault.dir().as_rel().to_string(),
                detail: told.fault.to_string(),
            },
            CheckFault::Health(HealthFault::Invalid(doc)) => CheckFaultOut::Invalid {
                file: doc.origin().to_string(),
                problems: doc.problems().iter().map(ToString::to_string).collect(),
                keys: doc
                    .problems()
                    .iter()
                    .filter_map(|problem| match problem {
                        DocProblem::DuplicateKey { key, .. } => Some(key.to_string()),
                        _ => None,
                    })
                    .collect(),
                detail: format!(
                    "{} is no valid document: {}",
                    doc.origin(),
                    doc.problems()
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join("; ")
                ),
            },
            CheckFault::Health(HealthFault::Cycle(cycle)) => {
                let ids = cycle.ids();
                CheckFaultOut::Cycle {
                    detail: format!(
                        "the documents {} make a cycle",
                        ids.iter()
                            .map(|id| self.label_of(*id))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                    docs: ids.into_iter().map(|id| self.doc(id)).collect(),
                }
            }
            CheckFault::Health(HealthFault::LedgerProblem(problem)) => {
                CheckFaultOut::LedgerProblem {
                    detail: problem.to_string(),
                }
            }
            CheckFault::Health(HealthFault::UnreadableRecord(record)) => {
                CheckFaultOut::UnreadableRecord {
                    file: record.file.to_string(),
                    detail: format!("{} of the ledger is no record: {}", record.file, record.why),
                }
            }
            CheckFault::Unresolved(told) => CheckFaultOut::UnresolvedLink {
                doc: self.doc(told.doc),
                link: told.fault.link.to_string(),
                detail: unresolved_sentence(self.0, told),
            },
            CheckFault::Gap(gap) => {
                let link = format!("{}.{}", gap.book(), gap.link());
                let strength = gap.severity().word();
                match gap.target() {
                    CoverTarget::Doc(id) => CheckFaultOut::Uncovered {
                        doc: self.doc(*id),
                        detail: format!(
                            "{} is reached by no {link} (cover = \"{strength}\")",
                            self.label_of(*id)
                        ),
                        link,
                    },
                    CoverTarget::Artifact(name) => CheckFaultOut::ArtifactUncovered {
                        name: name.to_string(),
                        detail: format!(
                            "`{name}` is reached by no {link} (cover = \"{strength}\")"
                        ),
                        link,
                    },
                    CoverTarget::Part(part) => CheckFaultOut::ArtifactUncovered {
                        name: part.name().to_string(),
                        detail: format!(
                            "`{}` is reached by no {link} (cover = \"{strength}\")",
                            part.name()
                        ),
                        link,
                    },
                }
            }
            CheckFault::Link { link, problem } => {
                let name = format!("{}.{}", link.book(), link.link());
                match problem {
                    LinkProblem::Unsound => CheckFaultOut::CoverUnsound {
                        detail: format!(
                            "{name} cannot be assessed: {}",
                            problems_of(link).join("; ")
                        ),
                        link: name,
                    },
                    LinkProblem::NotWhole => CheckFaultOut::CoverNotWhole {
                        detail: not_whole_sentence(link),
                        link: name,
                    },
                    LinkProblem::SelectsNothing => CheckFaultOut::CoverSelectsNothing {
                        detail: selects_nothing_sentence(link),
                        link: name,
                    },
                }
            }
        }
    }
}

/// The ledger's directory, relative to the project root: the file `check` names for
/// a ledger read through a symbolic link while the map of committers is there.
const LEDGER_DIR: &str = ".whyshelf/ledger";

/// One problem of the map of committers, by `kind`, with the file it is of and its
/// sentences.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CommitsProblemOut {
    /// What it is: `unusable` (the map cannot be read, or is not sound), `not_a_file`
    /// (something that is no file is at its path), `through_link` (it, or a directory
    /// above it, is a symbolic link) or `ledger_through_link` (the ledger's directory,
    /// or one above it, is a symbolic link while the map is there).
    pub kind: CommitsProblemKindOut,
    /// The file, relative to the project root: the map, or for `ledger_through_link`
    /// the ledger's directory.
    pub file: &'static str,
    /// Its sentences for a person: one for each problem of a map that is not sound,
    /// else one.
    pub details: Vec<String>,
}

/// What a problem of the map of committers is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CommitsProblemKindOut {
    /// The map cannot be read, or is not sound.
    Unusable,
    /// Something that is no file is at its path.
    NotAFile,
    /// The map, or a directory above it, is a symbolic link.
    ThroughLink,
    /// The ledger's directory, or one above it, is a symbolic link while the map is
    /// there.
    LedgerThroughLink,
}

/// The entry of one problem of the map: the one translation of the library's
/// [`CommitsCheck`], for `commits_problems` and for its fault.
fn commits_problem(check: &CommitsCheck) -> CommitsProblemOut {
    let (kind, file, details) = match check {
        CommitsCheck::Unusable(BaseUnusable::Unusable(CommitsUnusable::Problems(problems))) => (
            CommitsProblemKindOut::Unusable,
            COMMITS_FILE,
            problems.iter().map(ToString::to_string).collect(),
        ),
        CommitsCheck::Unusable(BaseUnusable::Unusable(CommitsUnusable::NotRead(unread))) => (
            CommitsProblemKindOut::Unusable,
            COMMITS_FILE,
            vec![unread.to_string()],
        ),
        CommitsCheck::Unusable(BaseUnusable::NotAFile(not)) => (
            CommitsProblemKindOut::NotAFile,
            COMMITS_FILE,
            vec![not.to_string()],
        ),
        CommitsCheck::Unusable(BaseUnusable::ThroughLink) => (
            CommitsProblemKindOut::ThroughLink,
            COMMITS_FILE,
            vec![MAP_THROUGH_LINK.to_owned()],
        ),
        CommitsCheck::LedgerThroughLink => (
            CommitsProblemKindOut::LedgerThroughLink,
            LEDGER_DIR,
            vec![LEDGER_THROUGH_LINK.to_owned()],
        ),
    };
    CommitsProblemOut {
        kind,
        file,
        details,
    }
}

/// The entries of the faults of `check`, one for each, in the library's order.
fn check_faults(check: &BooksCheck, names: &Names) -> Vec<CheckFaultOut> {
    let namer = Namer(names);
    check
        .faults()
        .iter()
        .map(|fault| namer.check_fault(fault))
        .collect()
}

/// What the version control was asked of the declaration, the ledger and the map of
/// committers, and what it
/// leaves out of a clone.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IgnoredOut {
    /// `asked`; or why nothing was asked, which is clean: `not_a_repository` (the
    /// project is in no Git repository) or `no_git` (no `git` can be run here).
    pub state: IgnoredStateOut,
    /// Each reason a part is left out, the declaration's first: one entry for one
    /// rule or one link, with every path it leaves out. Empty when nothing is left out
    /// or nothing was asked.
    pub faults: Vec<IgnoredFaultOut>,
}

/// Whether the version control was asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum IgnoredStateOut {
    /// It was asked.
    Asked,
    /// The project is in no Git repository.
    NotARepository,
    /// No `git` can be run here.
    NoGit,
}

/// One reason a part of the project is not in a clone, by `why`: a rule of Git
/// (`ignored`, with `rule`), or a symbolic link on the way that leaves the project or
/// leads nowhere (`beyond_link`, with `link`).
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum IgnoredFaultOut {
    /// A rule of Git leaves the paths out.
    Ignored {
        /// The part: `declaration`, `ledger` or `commits`.
        part: PartOut,
        /// The paths asked that the rule leaves out, in the order asked.
        asked: Vec<AskedOut>,
        /// The rule.
        rule: RuleOut,
        /// A sentence for a person: what is left out, by what, and the mend.
        detail: String,
    },
    /// A symbolic link on the way leaves the project's tree, or leads nowhere a clone
    /// can follow: Git keeps the link and not what it points to.
    BeyondLink {
        /// The part: `declaration`, `ledger` or `commits`.
        part: PartOut,
        /// The paths asked that are behind the link, in the order asked.
        asked: Vec<AskedOut>,
        /// The link.
        link: BeyondLinkOut,
        /// A sentence for a person: what is left out, by what, and the mend.
        detail: String,
    },
}

impl IgnoredFaultOut {
    /// Its sentence for a person, whatever its reason.
    fn detail(&self) -> &str {
        match self {
            Self::Ignored { detail, .. } | Self::BeyondLink { detail, .. } => detail,
        }
    }
}

/// A part a clone must have.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PartOut {
    /// The declaration of the books.
    Declaration,
    /// The ledger.
    Ledger,
    /// The map of committers (`.whyshelf/commits.toml`), when the tree holds one.
    Commits,
}

/// A path asked of the version control.
#[derive(Debug, Serialize, JsonSchema)]
pub struct AskedOut {
    /// What it is: `declaration` (its file), `new_records` (the ledger's directory,
    /// as the place a record `judge` writes goes), `record` (a record there that is
    /// not committed) or `commits` (the file of the map of committers).
    pub kind: AskedKindOut,
    /// The path, relative to the project root.
    pub path: String,
    /// Where the rule met it, when that is another path: past a symbolic link inside
    /// the project, where the link led or the link itself. Absent when the rule met
    /// the path itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
}

/// What a path asked is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AskedKindOut {
    /// The file of the declaration.
    Declaration,
    /// The ledger's directory, as the place the records `judge` writes go.
    NewRecords,
    /// A record of the ledger that is not committed.
    Record,
    /// The file of the map of committers.
    Commits,
}

/// A rule of Git that leaves paths out.
#[derive(Debug, Serialize, JsonSchema)]
pub struct RuleOut {
    /// The file of the rule, as Git names it: an ignore file of the work tree from
    /// the top of the repository (not from the project root), `.git/info/exclude`, or
    /// the excludes file the settings name, as they name it (often an absolute path
    /// of the home directory: the answer is of the run where it was made).
    pub file: String,
    /// Its line, from 1.
    pub line: u32,
    /// The pattern, as written.
    pub pattern: String,
}

/// A symbolic link a part is behind.
#[derive(Debug, Serialize, JsonSchema)]
pub struct BeyondLinkOut {
    /// The link, relative to the project root.
    pub path: String,
    /// Where it leads: `outside` (out of the project) or `nowhere` (broken, a loop
    /// or too long a chain, or a part that is no directory).
    pub leads: LinkLeadsOut,
}

/// Where a link leads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LinkLeadsOut {
    /// Out of the project.
    Outside,
    /// Nowhere a clone can follow.
    Nowhere,
}

/// The answer of what the version control leaves out: of `check`, and of `init`.
pub fn ignored_out(sharing: &SharingCheck) -> IgnoredOut {
    let state = match sharing {
        SharingCheck::Asked(_) => IgnoredStateOut::Asked,
        SharingCheck::Unasked(Unasked::NotARepository) => IgnoredStateOut::NotARepository,
        SharingCheck::Unasked(Unasked::NoVersionControl) => IgnoredStateOut::NoGit,
    };
    IgnoredOut {
        state,
        faults: sharing
            .unshared()
            .iter()
            .map(IgnoredFaultOut::from)
            .collect(),
    }
}

/// The one translation of a part left out into its entry.
impl From<&Unshared> for IgnoredFaultOut {
    fn from(unshared: &Unshared) -> Self {
        let part = match unshared.part() {
            SharedPart::Declaration => PartOut::Declaration,
            SharedPart::Ledger => PartOut::Ledger,
            SharedPart::Commits => PartOut::Commits,
        };
        let asked = unshared
            .asked()
            .iter()
            .map(|(asked, reached)| AskedOut {
                kind: match asked {
                    Asked::Declaration(_) => AskedKindOut::Declaration,
                    Asked::NewRecords(_) => AskedKindOut::NewRecords,
                    Asked::Record(_) => AskedKindOut::Record,
                    Asked::Commits(_) => AskedKindOut::Commits,
                },
                path: asked.path().to_string(),
                at: match reached {
                    Reached::Itself => None,
                    Reached::At(path) => Some(path.to_string()),
                },
            })
            .collect();
        let detail = unshared.to_string();
        match unshared.reason() {
            Reason::Rule(rule) => Self::Ignored {
                part,
                asked,
                rule: RuleOut {
                    file: rule.file().as_str().to_owned(),
                    line: rule.line().get(),
                    pattern: rule.pattern().as_str().to_owned(),
                },
                detail,
            },
            Reason::Link { link, leads } => Self::BeyondLink {
                part,
                asked,
                link: BeyondLinkOut {
                    path: link.to_string(),
                    leads: match leads {
                        LinkLeads::Outside => LinkLeadsOut::Outside,
                        LinkLeads::Nowhere => LinkLeadsOut::Nowhere,
                    },
                },
                detail,
            },
        }
    }
}

/// Why a link cannot be followed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum UnresolvedWhyOut {
    /// The text is not a key in the grammar of the book.
    Malformed,
    /// No document of the book has the key.
    Missing,
    /// Two or more files of the book write the key.
    Ambiguous,
    /// The file that writes the key carries no identity that can be read.
    NoIdentity,
    /// The document with the key is invalid.
    TargetInvalid,
    /// The directory of the book is not there, so no file could write the key.
    NoBookDir,
}

impl From<&UnresolvedWhy> for UnresolvedWhyOut {
    fn from(why: &UnresolvedWhy) -> Self {
        match why {
            UnresolvedWhy::Malformed(_) => Self::Malformed,
            UnresolvedWhy::Missing => Self::Missing,
            UnresolvedWhy::NoBookDir(_) => Self::NoBookDir,
            UnresolvedWhy::Ambiguous(_) => Self::Ambiguous,
            UnresolvedWhy::NoIdentity(_) => Self::NoIdentity,
            UnresolvedWhy::TargetInvalid(_) => Self::TargetInvalid,
        }
    }
}

/// A link of a document that cannot be followed.
///
/// `counts` is `fails` with a `severity`, or `aside` with an `aside` (the decision
/// against the document): the field of the other is absent, not null.
#[derive(Debug, Serialize, JsonSchema)]
pub struct LinkFaultOut {
    /// The document that holds the link.
    pub doc: DocRef,
    /// The link.
    pub link: String,
    /// What the link means for freshness: `depends`, `informs` or `replaces`.
    pub means: &'static str,
    /// The key as the document wrote it.
    pub written: String,
    /// The book the link points into.
    pub book: String,
    /// The key it reads as there; null when it is no key.
    pub key: Option<String>,
    /// Why it cannot be followed.
    pub why: UnresolvedWhyOut,
    /// Whether it counts, with its strength or the decision that set it aside.
    #[serde(flatten)]
    pub count: CountOut,
    /// Where the row of the document says it: by a `notice`, or by its `cause`.
    pub told_by: RowTellerOut,
    /// A sentence for a person: the one sentence of a link that cannot be followed.
    pub detail: String,
}

/// A key that two or more files write.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CollisionOut {
    /// The key (`book:KEY`).
    pub key: String,
    /// The files that write it, in the order of their paths.
    pub files: Vec<CollisionFileOut>,
    /// A sentence for a person.
    pub detail: String,
}

/// A file that writes a key another file writes too.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CollisionFileOut {
    /// The file, relative to the project root.
    pub path: String,
    /// The identity (UUID v7) the file carries; null when it could not be read.
    pub id: Option<String>,
}

/// The sentence of a key that two or more files write: the key, and every file with
/// the identity it carries, or that it carries none that can be read.
fn collision_detail(collision: &KeyCollision) -> String {
    let files = collision.writers().iter().map(|writer| match writer.id() {
        Some(id) => format!("{} (id {id})", writer.file()),
        None => format!("{} (no identity that can be read)", writer.file()),
    });
    format!(
        "the key `{}` is written by {} files: {}",
        collision.key(),
        collision.writers().len(),
        listed(files, Mark::Plain, Join::Semicolon)
    )
}

/// An approval whose content awaits the approvals of other names.
#[derive(Debug, Serialize, JsonSchema)]
pub struct AwaitingEntryOut {
    /// The document.
    pub doc: DocRef,
    /// Where it stands: `awaiting` when it is fresh, else the level of its
    /// freshness (`expired`, `stale`, `broken`).
    pub standing: &'static str,
    /// The names whose reading counts now, each once.
    pub readers: Vec<String>,
    /// How many different names the rule asks for.
    pub need: usize,
    /// A sentence for a person.
    pub detail: String,
}

/// An edit declared to keep the meaning by fewer different names than its
/// declarations need.
#[derive(Debug, Serialize, JsonSchema)]
pub struct SameMeaningShortOut {
    /// The document the edit is of; null for an artifact.
    pub doc: Option<DocRef>,
    /// The name of the artifact the edit is of; null for a document.
    pub artifact: Option<String>,
    /// The space of that artifact, beside `artifact`.
    pub space: Option<String>,
    /// The two hashes the declarations say mean the same, the smaller first.
    pub hashes: Vec<String>,
    /// The declarations (record ids), in the order of identity.
    pub declared: Vec<String>,
    /// The names that declared it, each once.
    pub names: Vec<String>,
    /// How many different names it needs.
    pub need: usize,
    /// A sentence for a person.
    pub detail: String,
}

/// A document a covering link is expected to reach and does not.
#[derive(Debug, Serialize, JsonSchema)]
pub struct UncoveredOut {
    /// The document.
    pub doc: DocRef,
    /// The book whose link is expected to reach it.
    pub book: String,
    /// The link.
    pub link: String,
    /// How strongly the link expects to reach it: `warn` or `error`.
    pub severity: SeverityOut,
    /// The commands that can settle it, as they are typed: exempt the document from
    /// the link, of either strength (the exemption is for a gap, and `check` takes it
    /// for one). Each is for a person to run (whyshelf runs none) and to complete: the
    /// reason is a word in `<...>`. Each carries the `--root` the run had; empty when
    /// that root is no UTF-8 text. They are the commands of `steps`, in the same
    /// order.
    pub next: Vec<String>,
    /// The same commands, each with what carrying it out does (`effect`); empty
    /// whenever `next` is.
    pub steps: Vec<StepOut>,
}

/// The lines `check` writes on stderr: first the run's notice of the store of content
/// by address ([`super::store_warnings`]), then one per document a covering link of
/// strength `warn` does not reach, in the order of `uncovered`, then one per link that
/// cannot be followed and counts at `warn` (none while every meaning is `error`), in the
/// order of `unresolved`, then one per cause
/// of names that cannot be told now, in the order the causes first appear in
/// `unknown` (the names of one cause are one line, as [`untold_causes`] gathers
/// them, naming the document or documents that write them; the answer on stdout
/// keeps every name), then one per name with nothing
/// there, in the order of `absent`, then one per name a link still writes
/// that was declared moved since an approval pinned it, in the order of `moved`,
/// then one per exemption no longer needed, in the order of `exemption_unneeded`,
/// then one per document exempt from one link more than once, in the order of
/// `exemption_repeated`; and, for the covering links to artifacts, one per name a
/// link of strength `warn` does not reach, one per such link whose listing is not the
/// whole or whose selection takes no name, then one per exemption of an artifact no
/// longer needed (with the `judge withdraw` that withdraws it) and one per artifact
/// exempt from one link more than once; then one line that counts, in two numbers, the
/// pins `judge reinterpret` raises as they are and those it checks under the version
/// of their space they were made under, when there are any; last, one line for each
/// raise whose declarations are none of them whole, naming the approval and the
/// artifact (`judge reinterpret` makes it whole). A gap of strength `error` has none: it
/// fails the check, and the answer is shown. None of them changes the exit.
pub fn check_warnings(check: &BooksCheck) -> Vec<String> {
    let DeclarationCheck::Checked {
        unresolved,
        uncovered,
        unknown,
        absent,
        moved,
        unneeded,
        repeated,
        names,
        cover,
        artifacts,
        reinterpretable,
        reinterpretation_warnings,
        notice,
        ..
    } = &check.declaration
    else {
        return Vec::new();
    };
    let gaps = uncovered
        .iter()
        .filter(|u| u.severity == CoverSeverity::Warn)
        .map(|u| {
            let doc = u
                .key
                .as_ref()
                .map_or_else(|| u.doc.to_string(), ToString::to_string);
            format!(
                "warning: {doc} is reached by no {}.{} (cover = \"warn\")",
                u.book, u.link
            )
        });
    // A link that cannot be followed and counts at `warn` leaves the check clean, so
    // it is said here, as such a cover gap is. None while every meaning is `error`.
    let faults = unresolved
        .iter()
        .filter(|told| told.fault.count == LinkFaultCount::Fails(FaultSeverity::Warn))
        .map(|told| format!("warning: {}", unresolved_sentence(names, told)));
    let untold = untold_causes(unknown)
        .into_iter()
        .map(|cause| untold_line(&cause, &CHECK_UNTOLD));
    let nothing = absent.iter().map(|a| {
        let doc = a
            .key
            .as_ref()
            .map_or_else(|| a.doc.to_string(), ToString::to_string);
        format!(
            "warning: {doc} names {} in {}, which has nothing behind it",
            a.artifact.name(),
            a.artifact.space()
        )
    });
    let moved_away = moved.iter().map(|m| {
        let doc = m
            .key
            .as_ref()
            .map_or_else(|| m.doc.to_string(), ToString::to_string);
        format!(
            "warning: {doc} names {} in {} under `{}`, which was declared moved to {}: write the new name",
            m.artifact.name(),
            m.artifact.space(),
            m.link,
            m.moved_to.name()
        )
    });
    let namer = Namer(names);
    let not_needed = unneeded.iter().map(|u| {
        let of = u.record.of();
        format!(
            "warning: {}; withdraw it with `judge withdraw {}`",
            namer.unneeded(Some(u.doc), of.book(), of.link(), u.record.id(), &u.why),
            u.record.id()
        )
    });
    let twice = repeated.iter().map(|r| {
        format!(
            "warning: {}, with `judge withdraw <id>`",
            namer.repeated(Some(r.doc), &r.book, &r.link, &r.exemptions)
        )
    });
    let artifact_gaps = warn_lines(artifacts, cover.links());
    let artifact_exemptions = exemption_lines(artifacts, &namer);
    let Candidates { same, to_check } = *reinterpretable;
    let reinterpret = (same + to_check > 0).then(|| {
        format!(
            "warning: {same} pins hold under a newer interpretation and `judge reinterpret` raises them; {to_check} more are checked by `judge reinterpret` under the version kept"
        )
    });
    let incomplete = reinterpretation_warnings.iter().map(|warning| match warning {
        ReinterpretationWarning::Incomplete {
            approval, artifact, ..
        } => format!(
            "warning: the raise of {artifact} in the approval {approval} is not whole: run `judge reinterpret`"
        ),
    });
    super::store_warnings(notice)
        .into_iter()
        .chain(gaps)
        .chain(faults)
        .chain(untold)
        .chain(nothing)
        .chain(moved_away)
        .chain(not_needed)
        .chain(twice)
        .chain(artifact_gaps)
        .chain(artifact_exemptions)
        .chain(reinterpret)
        .chain(incomplete)
        .collect()
}

/// The lines `check` writes on stderr beside its answer, one per book that skipped
/// files, in the order of the books: `note: book spec skipped 3 files with no front
/// matter`; then one per approval that awaits the approvals of other names, in the
/// order of `awaiting`, and one per edit declared to keep the meaning by too few
/// names, in the order of `same_meaning_short`, each `note: <detail>`; last, when no
/// `git` can be run, one line that says the version control was not asked (outside a
/// repository nothing is said). None of them is a failure, and the lines change no
/// exit; they are there so that a run that shows the answer only when it fails still
/// says what was left out or waits.
pub fn check_notes(check: &BooksCheck) -> Vec<String> {
    let DeclarationCheck::Checked {
        books,
        awaiting,
        same_meaning_short,
        names,
        sharing,
        ..
    } = &check.declaration
    else {
        return Vec::new();
    };
    let namer = Namer(names);
    let skipped = books
        .iter()
        .filter(|book| !book.skipped.is_empty())
        .map(|book| {
            let count = book.skipped.len();
            format!(
                "note: book {} skipped {count} file{} with no front matter",
                book.name,
                plural(count)
            )
        });
    let waits = awaiting
        .iter()
        .map(|a| format!("note: {}", namer.awaiting_detail(a)));
    let short = same_meaning_short
        .iter()
        .map(|s| format!("note: {}", namer.same_meaning_short_detail(s)));
    let no_git = matches!(sharing, SharingCheck::Unasked(Unasked::NoVersionControl));
    let unasked = no_git.then(|| NO_GIT_NOTE.to_owned());
    skipped.chain(waits).chain(short).chain(unasked).collect()
}

/// The note of a run where no `git` can be run.
const NO_GIT_NOTE: &str = "note: no git can be run here, so whether version control leaves out the declaration and the ledger was not asked";

impl Namer<'_> {
    /// The sentence of an approval that awaits other names.
    fn awaiting_detail(&self, awaiting: &Awaiting) -> String {
        format!(
            "{} is approved by {}, and its rule asks for {} different names: another name is to approve the same content",
            self.label(awaiting.doc),
            listed(awaiting.readers.iter(), Mark::Backtick, Join::And),
            awaiting.need
        )
    }

    /// The sentence of an edit declared to keep the meaning by too few names.
    fn same_meaning_short_detail(&self, short: &ShortSameMeaning) -> String {
        let (of, a, b) = match &short.of {
            SameMeaningEdge::Doc { id, a, b } => (self.label(*id), a.to_string(), b.to_string()),
            SameMeaningEdge::Artifact { artifact, a, b } => {
                (artifact.to_string(), a.to_string(), b.to_string())
            }
        };
        format!(
            "the edit of {of} between {a} and {b} is declared to keep the meaning by {}, and its rule asks for {} different names: it joins nothing until another name declares it",
            listed(short.names.iter(), Mark::Backtick, Join::And),
            short.need
        )
    }

    fn awaiting(&self, awaiting: &Awaiting) -> AwaitingEntryOut {
        AwaitingEntryOut {
            doc: self.doc(awaiting.doc),
            standing: standing(awaiting.standing),
            readers: awaiting
                .readers
                .iter()
                .map(|a| a.as_str().to_owned())
                .collect(),
            need: awaiting.need.count(),
            detail: self.awaiting_detail(awaiting),
        }
    }

    fn same_meaning_short(&self, short: &ShortSameMeaning) -> SameMeaningShortOut {
        let (doc, artifact, space, hashes) = match &short.of {
            SameMeaningEdge::Doc { id, a, b } => (
                Some(self.doc(*id)),
                None,
                None,
                vec![a.to_string(), b.to_string()],
            ),
            SameMeaningEdge::Artifact { artifact, a, b } => (
                None,
                Some(artifact.name().to_string()),
                Some(artifact.space().to_string()),
                vec![a.to_string(), b.to_string()],
            ),
        };
        SameMeaningShortOut {
            doc,
            artifact,
            space,
            hashes,
            declared: short.declared.iter().map(ToString::to_string).collect(),
            names: short.names.iter().map(|a| a.as_str().to_owned()).collect(),
            need: short.need.count(),
            detail: self.same_meaning_short_detail(short),
        }
    }
}

/// The answer of `check`. `root` is the `--root` the run had, which each command of a
/// notice's `next` carries.
pub fn books_check(check: &BooksCheck, root: NextRoot<'_>) -> BooksCheckOut {
    let commits_problems = check.commits.iter().map(commits_problem).collect();
    match &check.declaration {
        DeclarationCheck::SchemaInvalid(problems) => BooksCheckOut {
            clean: check.is_clean(),
            // Nothing of the declaration was read, so no document is named.
            faults: check_faults(check, &Names::default()),
            schema_problems: problems.iter().map(schema_problem).collect(),
            commits_problems,
            books: Vec::new(),
            health: None,
            ignored: None,
            unresolved: Vec::new(),
            uncovered: Vec::new(),
            absent: Vec::new(),
            unknown: Vec::new(),
            moved: Vec::new(),
            exempt: Vec::new(),
            exemption_unneeded: Vec::new(),
            exemption_repeated: Vec::new(),
            awaiting: Vec::new(),
            same_meaning_short: Vec::new(),
            collisions: Vec::new(),
            artifact_uncovered: Vec::new(),
            artifact_exempt: Vec::new(),
            artifact_exemption_unneeded: Vec::new(),
            artifact_exemption_repeated: Vec::new(),
            artifact_cover: Vec::new(),
        },
        DeclarationCheck::Checked {
            books,
            health,
            unresolved,
            uncovered,
            absent,
            unknown,
            moved,
            exempt,
            unneeded,
            repeated,
            awaiting,
            same_meaning_short,
            collisions,
            cover,
            artifacts,
            names,
            sharing,
            // Said on stderr only (`check_warnings`); the answer does not list them.
            reinterpretable: _,
            reinterpretation_warnings: _,
            // Said on stderr only (`check_warnings`, through `store_warnings`).
            notice: _,
        } => {
            let namer = Namer(names);
            let of_artifacts = artifact_lists(artifacts, &namer, root);
            BooksCheckOut {
                clean: check.is_clean(),
                faults: check_faults(check, names),
                schema_problems: Vec::new(),
                commits_problems,
                books: books
                    .iter()
                    .map(|b| BookOut {
                        name: b.name.to_string(),
                        dir: b.dir.as_rel().to_string(),
                        valid: b.tally.valid,
                        invalid: b.tally.invalid,
                        skipped: b.skipped.len(),
                        skipped_files: b
                            .skipped
                            .iter()
                            .map(|file| SkippedOut {
                                path: file.origin().to_string(),
                                why: file.why().word(),
                            })
                            .collect(),
                    })
                    .collect(),
                health: Some(namer.health(health)),
                ignored: Some(ignored_out(sharing)),
                unresolved: unresolved
                    .iter()
                    .map(|told| LinkFaultOut {
                        doc: namer.doc(told.doc),
                        link: told.fault.link.to_string(),
                        means: told.fault.means.word(),
                        written: told.fault.unresolved.written().to_owned(),
                        book: told.fault.unresolved.book().to_string(),
                        key: told.fault.unresolved.key().map(ToString::to_string),
                        why: told.fault.unresolved.why().into(),
                        count: (&told.fault.count).into(),
                        told_by: told.row.into(),
                        detail: told.fault.unresolved.to_string(),
                    })
                    .collect(),
                uncovered: uncovered
                    .iter()
                    .map(|u| {
                        let (next, steps) = next_and_steps(&u.next, names, root);
                        UncoveredOut {
                            doc: DocRef {
                                id: u.doc.to_string(),
                                key: u.key.as_ref().map(ToString::to_string),
                            },
                            book: u.book.to_string(),
                            link: u.link.to_string(),
                            severity: u.severity.into(),
                            next,
                            steps,
                        }
                    })
                    .collect(),
                absent: absent
                    .iter()
                    .map(|a| {
                        let (next, steps) = next_and_steps(&a.next, names, root);
                        AbsentOut {
                            doc: DocRef {
                                id: a.doc.to_string(),
                                key: a.key.as_ref().map(ToString::to_string),
                            },
                            link: a.link.to_string(),
                            path: a.artifact.name().to_string(),
                            name: a.artifact.name().to_string(),
                            space: a.artifact.space().to_string(),
                            detail: absent_detail(&a.artifact),
                            next,
                            steps,
                        }
                    })
                    .collect(),
                unknown: unknown
                    .iter()
                    .map(|u| UnknownOut {
                        doc: DocRef {
                            id: u.doc.to_string(),
                            key: u.key.as_ref().map(ToString::to_string),
                        },
                        link: u.link.to_string(),
                        name: u.artifact.name().to_string(),
                        space: u.artifact.space().to_string(),
                        why: u.why.to_string(),
                        cause: untold_out(&u.why),
                    })
                    .collect(),
                moved: moved
                    .iter()
                    .map(|m| MovedNameOut {
                        doc: DocRef {
                            id: m.doc.to_string(),
                            key: m.key.as_ref().map(ToString::to_string),
                        },
                        link: m.link.to_string(),
                        name: m.artifact.name().to_string(),
                        space: m.artifact.space().to_string(),
                        moved_to: m.moved_to.name().to_string(),
                        declared: m.declared.iter().map(ToString::to_string).collect(),
                        detail: moved_detail(&m.link, &m.artifact, &m.moved_to),
                    })
                    .collect(),
                exempt: exempt
                    .iter()
                    .map(|e| ExemptOut {
                        doc: DocRef {
                            id: e.doc.to_string(),
                            key: e.key.as_ref().map(ToString::to_string),
                        },
                        book: e.record.of().book().to_string(),
                        link: e.record.of().link().to_string(),
                        severity: e.severity.into(),
                        exemption: e.record.id().to_string(),
                        actor: e.record.actor().as_str().to_owned(),
                        ran_by: ran_by(e.record.attribution()),
                        at: e.record.at().millis(),
                        reason: e.record.reason().as_str().to_owned(),
                    })
                    .collect(),
                exemption_unneeded: unneeded
                    .iter()
                    .map(|u| {
                        let of = u.record.of();
                        let (next, steps) = next_and_steps(&u.next, names, root);
                        UnneededOut {
                            doc: DocRef {
                                id: u.doc.to_string(),
                                key: u.key.as_ref().map(ToString::to_string),
                            },
                            book: of.book().to_string(),
                            link: of.link().to_string(),
                            exemption: u.record.id().to_string(),
                            actor: u.record.actor().as_str().to_owned(),
                            ran_by: ran_by(u.record.attribution()),
                            at: u.record.at().millis(),
                            reason: u.record.reason().as_str().to_owned(),
                            why: unneeded_word(&u.why),
                            detail: namer.unneeded(
                                Some(u.doc),
                                of.book(),
                                of.link(),
                                u.record.id(),
                                &u.why,
                            ),
                            next,
                            steps,
                        }
                    })
                    .collect(),
                exemption_repeated: repeated
                    .iter()
                    .map(|r| {
                        let (next, steps) = next_and_steps(&r.next, names, root);
                        RepeatedOut {
                            doc: DocRef {
                                id: r.doc.to_string(),
                                key: r.key.as_ref().map(ToString::to_string),
                            },
                            book: r.book.to_string(),
                            link: r.link.to_string(),
                            exemptions: r.exemptions.iter().map(ToString::to_string).collect(),
                            detail: namer.repeated(Some(r.doc), &r.book, &r.link, &r.exemptions),
                            next,
                            steps,
                        }
                    })
                    .collect(),
                awaiting: awaiting.iter().map(|a| namer.awaiting(a)).collect(),
                same_meaning_short: same_meaning_short
                    .iter()
                    .map(|s| namer.same_meaning_short(s))
                    .collect(),
                collisions: collisions
                    .iter()
                    .map(|collision| CollisionOut {
                        key: collision.key().to_string(),
                        files: collision
                            .writers()
                            .iter()
                            .map(|writer| CollisionFileOut {
                                path: writer.file().to_string(),
                                id: writer.id().map(|id| id.to_string()),
                            })
                            .collect(),
                        detail: collision_detail(collision),
                    })
                    .collect(),
                artifact_uncovered: of_artifacts.uncovered,
                artifact_exempt: of_artifacts.exempt,
                artifact_exemption_unneeded: of_artifacts.unneeded,
                artifact_exemption_repeated: of_artifacts.repeated,
                artifact_cover: cover.links().iter().map(cover_link).collect(),
            }
        }
    }
}
