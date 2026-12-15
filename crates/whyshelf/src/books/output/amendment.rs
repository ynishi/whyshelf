//! The answers of `judge amend` ([`AmendedOut`]) and `amendments` ([`AmendmentsOut`]):
//! each amendment as [`AmendmentOut`], with the documents it reaches now, each with its
//! row, how it was judged within the amendment and, while it was not, the commands that
//! can judge it; and the lines both write on stderr ([`amended_warnings`],
//! [`amendments_warnings`]).
//!
//! What an amendment comes to is the domain's
//! ([`Amended`](whyshelf_core::domain::shelf::amendment::Amended)); this module only
//! words it.

use schemars::JsonSchema;
use serde::Serialize;
use whyshelf_core::app::shelf::{AmendReport, AmendedRows, AmendmentsReport, Row};
use whyshelf_core::domain::shelf::amendment::{Judged, Member, Progress, Role, Since, Verdict};
use whyshelf_core::domain::shelf::ledger::JudgementId;

use super::next::after_member;
use super::reach::{UntoldOut, untold_said};
use super::words::ran_by;
use super::{DocRef, HealthOut, Namer, NextRoot, RowOut};

/// One amendment: the declaration, as its record keeps it, and what it comes to now.
#[derive(Debug, Serialize, JsonSchema)]
pub struct AmendmentOut {
    /// The record's id: what `--amendment` of `judge approve`, `judge deprecate` and
    /// `judge retire` takes, and `amendments` and `judge withdraw` take.
    pub amendment: String,
    /// The documents it names, the changed ones, as declared.
    pub docs: Vec<DocRef>,
    /// Who declared it.
    pub actor: String,
    /// Who ran the command, when not the actor; null when the actor ran it.
    pub ran_by: Option<String>,
    /// When (unix milliseconds).
    pub at: i64,
    /// Why, as it was given.
    pub reason: String,
    /// The members, upstream first: the documents it reaches now (those named, and
    /// every document whose `Depends` links reach one of them, transitively), and the
    /// documents a decision within it is about that it reaches no more.
    pub members: Vec<MemberOut>,
    /// Whether every member it reaches is judged within it.
    pub progress: ProgressOut,
    /// What may depend on the named and could not be read, counted; left out when
    /// nothing may. When it is there, `progress` is `untold`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub untold: Option<UntoldOut>,
}

/// Whether every member an amendment reaches is judged within it.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ProgressOut {
    /// Every member reached is judged within it.
    All,
    /// This many members reached are judged within it by no decision that stands.
    Open {
        /// How many; at least one.
        count: usize,
    },
    /// Some files cannot be read, so there may be members unseen (`untold` of the
    /// amendment says how many files); this many of those reached are open.
    Untold {
        /// How many members reached are open.
        open: usize,
    },
}

impl From<Progress> for ProgressOut {
    fn from(progress: Progress) -> Self {
        match progress {
            Progress::All => Self::All,
            Progress::Open { count } => Self::Open { count },
            Progress::Untold { open } => Self::Untold { open },
        }
    }
}

/// How a document is a member of an amendment.
#[derive(Debug, Clone, Copy, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RoleOut {
    /// The amendment names it.
    Named,
    /// It depends on a named one, through `Depends` links, directly or not.
    Below,
    /// A decision within the amendment is about it, and the amendment reaches it no
    /// more.
    Left,
}

impl From<Role> for RoleOut {
    fn from(role: Role) -> Self {
        match role {
            Role::Named => Self::Named,
            Role::Below => Self::Below,
            Role::Left => Self::Left,
        }
    }
}

/// What a decision within an amendment decided.
#[derive(Debug, Clone, Copy, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum VerdictOut {
    /// Approved.
    Approved,
    /// Deprecated: to be replaced.
    Deprecated,
    /// Retired: no longer kept.
    Retired,
}

impl From<Verdict> for VerdictOut {
    fn from(verdict: Verdict) -> Self {
        match verdict {
            Verdict::Approved(_) => Self::Approved,
            Verdict::Deprecated => Self::Deprecated,
            Verdict::Retired => Self::Retired,
        }
    }
}

/// What the text of a document approved within an amendment came to since the decision
/// that stood about it just before the amendment.
#[derive(Debug, Clone, Copy, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SinceOut {
    /// The same text was approved.
    Same,
    /// Another text was approved: the document was edited.
    Edited,
    /// The two cannot be compared.
    NotCompared,
    /// No decision stood about it before the amendment.
    NoneBefore,
}

impl From<Since> for SinceOut {
    fn from(since: Since) -> Self {
        match since {
            Since::Same => Self::Same,
            Since::Edited => Self::Edited,
            Since::NotCompared => Self::NotCompared,
            Since::NoneBefore => Self::NoneBefore,
        }
    }
}

/// The decision within an amendment that stands about a member.
#[derive(Debug, Serialize, JsonSchema)]
pub struct JudgementOut {
    /// The decision's record id.
    pub record: String,
    /// What it decided.
    pub verdict: VerdictOut,
    /// For an approval, what its text came to since before the amendment; null for
    /// any other verdict.
    pub since: Option<SinceOut>,
}

impl From<(JudgementId, Verdict)> for JudgementOut {
    fn from((decision, verdict): (JudgementId, Verdict)) -> Self {
        Self {
            record: decision.to_string(),
            verdict: verdict.into(),
            since: match verdict {
                Verdict::Approved(since) => Some(since.into()),
                Verdict::Deprecated | Verdict::Retired => None,
            },
        }
    }
}

/// One member of an amendment.
#[derive(Debug, Serialize, JsonSchema)]
pub struct MemberOut {
    /// How it is a member.
    pub role: RoleOut,
    /// The document, as every answer shows it.
    pub row: RowOut,
    /// The decision within the amendment that stands about it; null when none does
    /// (it may be approved again without the amendment, and fresh).
    pub judgement: Option<JudgementOut>,
    /// For a member the amendment reaches with no judgement within it, the commands
    /// that read it and judge it within the amendment, in no order: which is meant is
    /// the reader's to say. Empty otherwise, and when the run's `--root` is no text.
    pub next: Vec<String>,
}

/// The answer of `judge amend`: the amendment written, with what it comes to.
#[derive(Debug, Serialize, JsonSchema)]
pub struct AmendedOut {
    /// The amendment.
    pub amendment: AmendmentOut,
    /// What is wrong around the documents.
    pub health: HealthOut,
}

/// The answer of `amendments`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct AmendmentsOut {
    /// The amendments that stand, in the order of the ledger, or those named, in the
    /// order named.
    pub amendments: Vec<AmendmentOut>,
    /// What is wrong around the documents.
    pub health: HealthOut,
}

impl Namer<'_> {
    fn amendment(&self, done: &AmendedRows, root: NextRoot<'_>) -> AmendmentOut {
        let amended = &done.amended;
        let record = amended.amendment();
        AmendmentOut {
            amendment: record.id().to_string(),
            docs: record.docs().iter().map(|id| self.doc(*id)).collect(),
            actor: record.actor().as_str().to_owned(),
            ran_by: ran_by(record.attribution()),
            at: record.at().millis(),
            reason: record.reason().as_str().to_owned(),
            members: amended
                .members()
                .iter()
                .zip(&done.rows)
                .map(|(member, row)| self.member(record.id(), member, row, root))
                .collect(),
            progress: amended.progress().into(),
            untold: amended.untold().copied().map(UntoldOut::from),
        }
    }

    fn member(
        &self,
        amendment: JudgementId,
        member: &Member,
        row: &Row,
        root: NextRoot<'_>,
    ) -> MemberOut {
        let next = match (member.role, member.judged) {
            (Role::Named | Role::Below, Judged::Open) => {
                after_member(amendment, member.id, self.0, root)
            }
            (Role::Left, _) | (_, Judged::Within { .. }) => Vec::new(),
        };
        MemberOut {
            role: member.role.into(),
            row: self.row(row),
            judgement: match member.judged {
                Judged::Open => None,
                Judged::Within { decision, verdict } => Some((decision, verdict).into()),
            },
            next,
        }
    }
}

/// The answer of `judge amend`. `root` is the run's `--root`, for the commands of
/// `next`.
pub fn amended(report: &AmendReport, root: NextRoot<'_>) -> AmendedOut {
    let namer = Namer(&report.names);
    AmendedOut {
        amendment: namer.amendment(&report.amendment, root),
        health: namer.health(&report.health),
    }
}

/// The answer of `amendments`. `root` is the run's `--root`, for the commands of
/// `next`.
pub fn amendments(report: &AmendmentsReport, root: NextRoot<'_>) -> AmendmentsOut {
    let namer = Namer(&report.names);
    AmendmentsOut {
        amendments: report
            .amendments
            .iter()
            .map(|done| namer.amendment(done, root))
            .collect(),
        health: namer.health(&report.health),
    }
}

/// The warning of an amendment whose walk could not follow everything, naming it.
fn untold_warning(done: &AmendedRows) -> Option<String> {
    done.amended.untold().map(|untold| {
        format!(
            "warning: amendment {}: {}",
            done.amended.amendment().id(),
            untold_said(*untold)
        )
    })
}

/// The lines `judge amend` writes on stderr: one when the walk down from the documents
/// named could not follow everything.
pub fn amended_warnings(report: &AmendReport) -> Vec<String> {
    untold_warning(&report.amendment).into_iter().collect()
}

/// The lines `amendments` writes on stderr: first the run's notice of the store of
/// content by address ([`super::store_warnings`]), then one for each amendment whose
/// walk could not follow everything, in the order of the answer.
pub fn amendments_warnings(report: &AmendmentsReport) -> Vec<String> {
    super::store_warnings(&report.notice)
        .into_iter()
        .chain(report.amendments.iter().filter_map(untold_warning))
        .collect()
}
