//! The answer of `stale`: the approvals that do not hold, where their degradations
//! start with the commands that can settle each and the approvals the frame refuses,
//! and the lines it writes on stderr.

use schemars::JsonSchema;
use serde::Serialize;
use whyshelf_core::app::shelf::{StaleReport, Unknown};
use whyshelf_core::domain::shelf::freshness::Origin;
use whyshelf_core::domain::shelf::graph::CycleSource;
use whyshelf_core::domain::shelf::untold::untold_causes;

use super::step::{StepOut, next_of};
use super::topic::GuideTopic;
use super::untold::{STALE_UNTOLD, untold_sentence};
use super::words::{approve_phrase, approve_word, untold_out};
use super::{
    ArtifactNamed, DocNamed, DocRef, HealthOut, Namer, NextRoot, RootOut, RowOut, UnknownOut,
};
use crate::books::respond::Passing;

/// One approval that does not hold.
#[derive(Debug, Serialize, JsonSchema)]
pub struct StaleEntryOut {
    /// The document.
    pub row: RowOut,
    /// Where it starts to fail.
    pub roots: Vec<RootOut>,
}

/// Where an origin starts, as the answers write it: the one place an [`Origin`] is
/// written as a [`StartOut`], for `stale` and for the run of `judge approve --stale`.
pub(super) fn start_out(namer: &Namer<'_>, origin: &Origin) -> StartOut {
    match origin {
        Origin::Doc(id) => StartOut::Doc(DocNamed {
            doc: namer.doc(*id),
        }),
        Origin::Artifact(artifact) => StartOut::Artifact(ArtifactNamed::of(artifact)),
        Origin::Declaration => StartOut::Declaration,
        Origin::Cycle(cycle) => StartOut::Cycle {
            among: match cycle.source {
                CycleSource::Links => "links",
                CycleSource::Frames => "frames",
            },
            smallest: namer.doc(cycle.min),
        },
    }
}

/// The answer of `stale`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct StaleOut {
    /// Whether a gate can say the approvals hold: false when one does not hold, or when
    /// one pins a name that cannot be told about now. The same with or without
    /// `--exit-code`; with it, the status of the command is made from this field.
    pub passes: bool,
    /// The approvals that do not hold, strongest first.
    pub stale: Vec<StaleEntryOut>,
    /// Where they start: each document, artifact, cycle or the declaration an event
    /// starts at, with the approvals of `stale` it degrades; the one that degrades
    /// the most first.
    pub origins: Vec<OriginOut>,
    /// The names approved documents pin through a `depends` link that their
    /// adapter cannot tell about now: their freshness is unchanged, and whether their
    /// approvals hold cannot be said. Each keeps `passes` false.
    pub unknown: Vec<UnknownOut>,
    /// What is wrong around the documents.
    pub health: HealthOut,
    /// The command that opens the topic `after-change` of the guide, which says what
    /// each command of `next` does and what it costs later: as typed and carrying the
    /// run's `--root`, as the `next` of an origin says of its commands.
    pub guide: Vec<String>,
}

impl Passing for StaleOut {
    type Says = bool;

    /// `passes`.
    fn says(&self) -> bool {
        self.passes
    }
}

/// Where the degradations of approvals start, with what they degrade and what can
/// settle them.
#[derive(Debug, Serialize, JsonSchema)]
pub struct OriginOut {
    /// Where it starts.
    pub start: StartOut,
    /// The approvals it degrades, each also an entry of `stale`, by identity.
    pub degraded: Vec<DocRef>,
    /// The commands that can settle it, in the order a person would try them: read
    /// what changed, then declare, then approve; empty for an origin nothing can be
    /// typed for. whyshelf does not guess what an edit means, so none of them is said
    /// for you. What settles what is in the manual, under "What settles an origin". An
    /// approval the frame refuses is not here: it is in `withheld`. They are the
    /// commands of `steps`, in the same order.
    ///
    /// Each is as it is typed and carries the `--root` the run had, written as one
    /// word a POSIX shell reads as it is; none is given when that root is no UTF-8
    /// text. Each is for a person to run (whyshelf runs
    /// none) and to complete: what a person writes (a reason, a time, a new name) is a
    /// word in `<...>`.
    pub next: Vec<String>,
    /// The same commands, each with what carrying it out does (`effect`); empty
    /// whenever `next` is.
    pub steps: Vec<StepOut>,
    /// The approvals that would settle it and are not offered in `next`, because the
    /// frame refuses them now, each with why; in the order of the list `next` has.
    /// Empty when the frame refuses none, and whatever the `--root`.
    pub withheld: Vec<WithheldOut>,
}

/// An approval that would settle the origin and is not offered in `next`, because the
/// frame refuses it now. It is told, not offered: no command is written for it.
#[derive(Debug, Serialize, JsonSchema)]
pub struct WithheldOut {
    /// The document the approval would be of.
    pub doc: DocRef,
    /// Which approval: `pending` (of a pending upstream), `as_another` (by a name that
    /// has not approved it) or `until` (again, with a new expiry).
    pub approve: &'static str,
    /// Why the frame refuses it: the sentence `judge approve --stale` gives for a
    /// document it leaves out as refused.
    pub detail: String,
}

/// The thing an origin is.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StartOut {
    /// A document (its key is null when no valid document has it now).
    Doc(DocNamed),
    /// An artifact.
    Artifact(ArtifactNamed),
    /// The declaration of the books: a link to artifacts declares another comparison.
    Declaration,
    /// A cycle (see `health.cycles`).
    Cycle {
        /// `links` or `frames`.
        among: &'static str,
        /// Its smallest member, by identity.
        smallest: DocRef,
    },
}

/// The lines `stale` writes on stderr: first the run's notice of the store of content
/// by address ([`super::store_warnings`]), then one per book whose directory is not there
/// (`health.book_dirs`, the sentence of the fault), then one per cause that stands behind names an
/// approval stands on that cannot be told now, in the order the causes first
/// appear in `unknown`, each naming the approving document or documents. The rule
/// that gathers is [`untold_causes`]; the answer on stdout keeps every name. Then one
/// per approval the frame refuses (`withheld`), in the order of the origins and, in
/// each, of its `withheld`, as `judge approve --stale` says a document it leaves out
/// as refused, with the kind of approval said.
pub fn stale_warnings(report: &StaleReport) -> Vec<String> {
    let namer = Namer(&report.names);
    let withheld = report.origins.iter().flat_map(|origin| &origin.withheld);
    // A directory of a book that is not there is said first: the entries that follow
    // (`gone` approvals of its documents) are its consequences.
    super::store_warnings(&report.notice)
        .into_iter()
        .chain(
            report
                .health
                .dirs
                .iter()
                .map(|told| format!("warning: {}", told.fault)),
        )
        .chain(
            stale_untold_sentences(&report.unknown)
                .into_iter()
                .map(|sentence| format!("warning: {sentence}")),
        )
        .chain(withheld.map(|withheld| {
            let doc = namer.doc(withheld.approval.doc());
            format!(
                "warning: {} is not offered an approval {}: {}",
                doc.key.unwrap_or(doc.id),
                approve_phrase(&withheld.approval),
                withheld.why
            )
        }))
        .collect()
}

/// The sentences for the names `unknown` holds, one per cause in the order the causes
/// first appear, as `stale` words them, without the `warning: ` of a line on stderr.
/// The one loop over [`untold_causes`] that `stale` writes on stderr (after
/// `warning: `) and `gate` shows in its summary, so the two say the same.
pub(super) fn stale_untold_sentences(unknown: &[Unknown]) -> Vec<String> {
    untold_causes(unknown)
        .into_iter()
        .map(|cause| untold_sentence(&cause, &STALE_UNTOLD))
        .collect()
}

/// The sentence of the cause each origin of `report` starts with, in the order of
/// `origins`: that of the first root, in the order of `entries`, which the core places
/// under the origin ([`Cause::located`]), worded as `stale` words a cause; none for an
/// origin no root is under.
///
/// [`Cause::located`]: whyshelf_core::domain::shelf::freshness::Cause::located
pub(super) fn origin_details(report: &StaleReport) -> Vec<Option<String>> {
    let namer = Namer(&report.names);
    report
        .origins
        .iter()
        .map(|settled| {
            report
                .entries
                .iter()
                .flat_map(|entry| &entry.roots)
                .find(|root| {
                    root.path
                        .last()
                        .and_then(|holder| root.cause.located(*holder))
                        .is_some_and(|(origin, _)| origin == settled.group.origin)
                })
                .map(|root| namer.cause(&root.cause).detail)
        })
        .collect()
}

/// The answer of `stale`. `root` is the `--root` the run had, which each command of
/// an origin's `next` carries.
pub fn stale(report: &StaleReport, root: NextRoot<'_>) -> StaleOut {
    let namer = Namer(&report.names);
    StaleOut {
        passes: report.gate().passes(),
        stale: report
            .entries
            .iter()
            .map(|e| StaleEntryOut {
                row: namer.row(&e.row),
                roots: e.roots.iter().map(|r| namer.root(r)).collect(),
            })
            .collect(),
        origins: report
            .origins
            .iter()
            .map(|settled| {
                let steps = super::next::steps(&settled.next, &report.names, root);
                (settled, steps)
            })
            .map(|(settled, steps)| OriginOut {
                next: next_of(&steps),
                steps,
                withheld: settled
                    .withheld
                    .iter()
                    .map(|withheld| WithheldOut {
                        doc: namer.doc(withheld.approval.doc()),
                        approve: approve_word(&withheld.approval),
                        detail: withheld.why.to_string(),
                    })
                    .collect(),
                start: start_out(&namer, &settled.group.origin),
                degraded: settled
                    .group
                    .degraded
                    .iter()
                    .map(|id| namer.doc(*id))
                    .collect(),
            })
            .collect(),
        unknown: report
            .unknown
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
        health: namer.health(&report.health),
        guide: super::next::guide_of(GuideTopic::AfterChange, root),
    }
}
