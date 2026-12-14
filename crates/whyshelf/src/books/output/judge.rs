//! The answers of `judge` and its subcommands: the records written, each as it is in
//! the ledger, the approvals left out with why, and the lines written on stderr.

use schemars::JsonSchema;
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;
use whyshelf_core::app::shelf::{
    ChosenApproved, Declared, DeclaredAbout, Judged, JudgedAll, LeftOut, LeftOutWhy, MovedPrefix,
    Names, ReinterpretAnswer, ReinterpretMode, ReinterpretedOne, RunSummary,
};
use whyshelf_core::domain::shelf::ledger::{
    Declared as DeclaredRaise, KeptPin, KeptStale, Moved, PinRaise, PinReinterpretation, Record,
    SpaceRaise,
};
use whyshelf_core::domain::shelf::order::{Hold, Rule};
use whyshelf_core::domain::shelf::schema::FaultSeverity;
use whyshelf_core::domain::shelf::unmet::UnmetTold;
use whyshelf_infra::shelf::ledger::to_json;

use super::cause::absent_detail;
use super::stale::{StartOut, start_out};
use super::unmet::{UnmetOut, miss_lines, pair_line, told_out, unmet_sentence};
use super::words::{hold_word, left_out_word};
use super::{CauseOut, DocRef, Namer, NextRoot};

/// The answer of `judge`: every record written, and every approval left out, each in
/// the order the documents were named.
#[derive(Debug, Serialize, JsonSchema)]
pub struct JudgedAllOut {
    /// The judgements.
    pub judged: Vec<JudgedOut>,
    /// The approvals not made, each `repeats`: one made now would be by one who
    /// already approved the content that stands, and lapse when that reading and the
    /// approval that stands lapse (`--again` makes it anyway). Another actor's approval of that content is a
    /// second reading, and is made. Empty for every verb but `approve`.
    pub left_out: Vec<LeftOutOut>,
}

/// The answer of `judge approve --stale` and `--pending`: every approval made, upstream
/// first, and those left out.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ChosenApprovedOut {
    /// The judgements, upstream first, each as `judge` answers it with the rule that
    /// took its document; empty when nothing could be approved.
    pub judged: Vec<ChosenJudgedOut>,
    /// The documents taken and not approved, by identity, each with the rule that
    /// took it.
    pub left_out: Vec<ChosenLeftOutOut>,
    /// The run counted, always present: the approvals by rule, where the lapses they
    /// made again started, and the documents left out by reason. The counts are of
    /// `judged` and `left_out`, made once by the use case: `approved.pending`,
    /// `approved.expired` and `approved.stale` add up to the number of `judged`, and
    /// the counts of `summary.left_out` to the number of `left_out`.
    pub summary: RunSummaryOut,
}

/// The counts of a run of `judge approve --stale` or `--pending`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct RunSummaryOut {
    /// The approvals made, by how the document was taken.
    pub approved: ApprovedCountsOut,
    /// Where the lapses the run approved again started, as the project stood before
    /// the run (the `start` of an entry of `origins` of `stale`), with the number of
    /// approvals the run made again under it; the one with the most first. An origin
    /// the run approved nothing again under is not listed. One approval under two
    /// origins is counted under both, so these need not add up to the number of
    /// `judged`.
    pub origins: Vec<RunOriginOut>,
    /// The documents left out, by the `reason` word of `left_out`. A reason that did
    /// not occur has no key, and reads as 0.
    pub left_out: BTreeMap<&'static str, usize>,
}

/// The approvals of a run, by how the document was taken.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ApprovedCountsOut {
    /// Approved with no decision standing about it before (`rule` `pending`).
    pub pending: usize,
    /// Approved again, the approval having expired (`rule` `stale`).
    pub expired: usize,
    /// Approved again, the approval having gone stale (`rule` `stale`).
    pub stale: usize,
}

/// One origin of the lapses, with the approvals the run made again under it.
#[derive(Debug, Serialize, JsonSchema)]
pub struct RunOriginOut {
    /// Where the lapses started.
    pub start: StartOut,
    /// The approvals of the run that were degraded under this origin before it; at
    /// least 1.
    pub approved: usize,
}

/// The rule that took a document into a run of `judge approve --stale` or
/// `--pending`.
#[derive(Debug, Clone, Copy, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RuleOut {
    /// Its approval was expired, stale or broken.
    Stale,
    /// No decision stood about it.
    Pending,
}

/// One approval of `judge approve --stale` or `--pending`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ChosenJudgedOut {
    /// The judgement, as `judge` answers it.
    #[serde(flatten)]
    pub judged: JudgedOut,
    /// The rule that took the document.
    pub rule: RuleOut,
}

/// One document `judge approve --stale` or `--pending` took and did not approve.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ChosenLeftOutOut {
    /// The document and why, as `judge` answers it.
    #[serde(flatten)]
    pub left: LeftOutOut,
    /// The rule that took the document.
    pub rule: RuleOut,
}

/// An approval that `judge approve`, `judge approve --stale` or `--pending` did not
/// make.
#[derive(Debug, Serialize, JsonSchema)]
pub struct LeftOutOut {
    /// The document.
    pub doc: DocRef,
    /// Why: of `--stale`, `broken` (its approval is broken now); of `--stale` and
    /// `--pending`, `refused` (the model refuses its approval now) or `stands_on` (a
    /// `depends` link names a document that is broken, pending or stale and not in
    /// the run, or left out); of every one, `repeats` (one made now would be by one
    /// who already approved the content that stands, and lapse when that reading
    /// and the approval that stands lapse; of `--stale`, one stale only through an upstream's upstream the run
    /// approved again on a new hash); of `--stale`, `second_reading` (one made now
    /// would be of the content that stands by an actor who has not approved it, which
    /// a run that chose the document by a rule does not make: name the document); of
    /// `--stale` and `--pending`, `not_admitted` (who may decide does not admit the
    /// actor to approve in the document's book: the run approves the others, and
    /// what stands on it is held back as `left_out`); of `--pending`, `unmet` (the
    /// pending document has not met a related approved document, and `[check] unmet`
    /// counts that at `error`: the run approves the others, and what stands on it is
    /// held back as `left_out`).
    pub reason: &'static str,
    /// A sentence for a person.
    pub detail: String,
    /// For `stands_on`, the document that holds it back.
    pub upstream: Option<DocRef>,
    /// For `stands_on`, the link that names it.
    pub link: Option<String>,
    /// For `stands_on`, why that document holds it back: `broken`, `pending` (and
    /// not in the run), `stale` (and not in the run), `awaiting` (its approval awaits
    /// the approvals of other names, at any freshness) or `left_out` (refused, broken
    /// or `not_admitted` in the run; one that `repeats`, or is a `second_reading`,
    /// stands, and holds nothing back).
    pub upstream_is: Option<&'static str>,
    /// For `repeats` and `second_reading`, the approval that stands (its record's
    /// id).
    pub approval: Option<String>,
    /// For `broken`, the kinds of its causes, each once, in the order of `causes`;
    /// empty otherwise.
    pub kinds: Vec<&'static str>,
    /// For `broken`, why its approval does not hold; empty otherwise.
    pub causes: Vec<CauseOut>,
    /// For `unmet`, the list of the document, as `check` gives it under `unmet`: the
    /// related approved documents it has not met, each with the ways to meet it.
    /// Absent for any other reason.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unmet: Option<UnmetOut>,
}

/// The answer of `judge same`: every declaration written, in the order the
/// documents and files were named.
#[derive(Debug, Serialize, JsonSchema)]
pub struct DeclaredAllOut {
    /// The declarations.
    pub declared: Vec<DeclaredOut>,
}

/// One declaration that an edit keeps the meaning.
#[derive(Debug, Serialize, JsonSchema)]
pub struct DeclaredOut {
    /// The document it is about, if it is about one.
    pub doc: Option<DocRef>,
    /// The name of the artifact it is about, if it is about one: for the space
    /// `file`, a path under the root.
    pub artifact: Option<String>,
    /// The space of that artifact, beside `artifact`.
    pub space: Option<String>,
    /// The record written, as it is in the ledger (its `from` lists the earlier
    /// hashes, its `to` the hash now).
    pub record: Value,
}

/// The answer of `judge moved`: every declaration of a move written.
#[derive(Debug, Serialize, JsonSchema)]
pub struct MovedAllOut {
    /// The declarations.
    pub moved: Vec<MovedOut>,
}

/// The answer of `judge moved --prefix`: every declaration of a move written, one for
/// each name under the prefix.
#[derive(Debug, Serialize, JsonSchema)]
pub struct MovedPrefixOut {
    /// The declarations, as `judge moved` answers them, in the order of the spaces
    /// and then of the names.
    pub moved: Vec<MovedOut>,
    /// The spaces names are pinned in whose adapter takes no prefix: names of them may
    /// be under the prefix, and none was moved.
    pub not_asked: Vec<String>,
}

/// One declaration that an artifact moved.
#[derive(Debug, Serialize, JsonSchema)]
pub struct MovedOut {
    /// The space both names are of.
    pub space: String,
    /// The old name: for the space `file`, a path under the root.
    pub from: String,
    /// The new name.
    pub to: String,
    /// The record written, as it is in the ledger (its `id` is what `judge withdraw`
    /// takes).
    pub record: Value,
}

/// The answer of `judge withdraw`: the revocation written.
#[derive(Debug, Serialize, JsonSchema)]
pub struct WithdrawnOut {
    /// The record written, as it is in the ledger (its `targets` are the records
    /// withdrawn).
    pub record: Value,
}

/// The answer of `judge reinterpret`: one declaration for each approval whose pins it
/// raised; empty when there was nothing to raise (nothing was written). With `mode`
/// `dry_run`, nothing is written: the records shown are those this run would have
/// written, and their ids and time are not the ones a later run that writes will use.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ReinterpretedAllOut {
    /// Whether the records were written (`written`) or only made (`dry_run`).
    pub mode: ReinterpretModeOut,
    /// The declarations, by the identity of the approved documents.
    pub reinterpreted: Vec<ReinterpretedOut>,
    /// The pins of an older version not raised, each with why: they stay stale.
    pub kept_stale: Vec<KeptStaleOut>,
}

/// Whether `judge reinterpret` wrote its records.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReinterpretModeOut {
    /// They were written.
    Written,
    /// They were made and not written (`--dry-run`).
    DryRun,
}

/// One declaration that the hashes of an approval's pins hold under this whyshelf's
/// interpretation.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ReinterpretedOut {
    /// The approved document.
    pub doc: DocRef,
    /// The approval whose pins it raises (the `id` of its record).
    pub approval: String,
    /// How many pins it raises.
    pub pins: usize,
    /// The record written, as it is in the ledger (its `pins` say each pin with the
    /// version it was read as made under, `from`, and this whyshelf's, `to`).
    pub record: Value,
    /// The record of the hashes written with it, written first, when it raises the
    /// space of an artifact pin: as it is in the ledger.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hashes_record: Option<Value>,
    /// Each pin it raises, with what its hash comes to.
    pub raised: Vec<RaisedOut>,
}

/// One pin a declaration raises, by its kind.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RaisedOut {
    /// The approved document's own hash: the same under this version.
    Own {
        /// Why it is raised.
        why: SameOut,
    },
    /// An upstream, by its link: the same under this version.
    Upstream {
        /// The link.
        link: String,
        /// The upstream.
        target: DocRef,
        /// Why it is raised.
        why: SameOut,
    },
    /// An artifact, by its link: what its hash comes to (`raise`).
    Artifact {
        /// The link.
        link: String,
        /// The name of the artifact.
        artifact: String,
        /// Its space.
        space: String,
        /// What its hash comes to.
        raise: ArtifactRaiseOut,
    },
}

/// The one word of a pin whose hash is the same under this version.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SameOut {
    /// The hash is the same.
    Same,
}

/// What an artifact pin's hash comes to when it is raised, by `why`.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum ArtifactRaiseOut {
    /// The same hash under this version (the comparison's version only, or the space's
    /// with the hash unchanged).
    Same,
    /// The hash under the earlier version is the one pinned; `hash` is the one under this.
    SameUnderEarlier {
        /// The earlier version, the one the pin was made under.
        version: u32,
        /// The hash under this version.
        hash: String,
    },
    /// The hash under the earlier version is joined to the pinned one by `declared`.
    KeptMeaningUnderEarlier {
        /// The earlier version, the one the pin was made under.
        version: u32,
        /// The hash under this version.
        hash: String,
        /// The declarations of the same meaning that join the two.
        declared: Vec<String>,
    },
}

/// A pin not raised, by `why`.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum KeptStaleOut {
    /// Under the version it was made under, the content now makes another hash: it
    /// changed since the approval.
    EarlierDiffers {
        /// The approval.
        approval: String,
        /// The approved document.
        doc: DocRef,
        /// The link.
        link: String,
        /// The name of the artifact.
        artifact: String,
        /// Its space.
        space: String,
        /// The versions the pin is read as made under.
        from: VersionsOut,
    },
    /// Under the version it was made under, nothing is there now.
    EarlierAbsent {
        /// The approval.
        approval: String,
        /// The approved document.
        doc: DocRef,
        /// The link.
        link: String,
        /// The name of the artifact.
        artifact: String,
        /// Its space.
        space: String,
        /// The versions the pin is read as made under.
        from: VersionsOut,
    },
    /// Under the version it was made under, what is there cannot be told now.
    EarlierUntold {
        /// The approval.
        approval: String,
        /// The approved document.
        doc: DocRef,
        /// The link.
        link: String,
        /// The name of the artifact.
        artifact: String,
        /// Its space.
        space: String,
        /// The versions the pin is read as made under.
        from: VersionsOut,
        /// Why it cannot be told.
        reason: String,
    },
    /// Its space keeps no such version.
    NotKept {
        /// The approval.
        approval: String,
        /// The approved document.
        doc: DocRef,
        /// The link.
        link: String,
        /// The name of the artifact.
        artifact: String,
        /// Its space.
        space: String,
        /// The versions the pin is read as made under.
        from: VersionsOut,
    },
    /// The version of its comparison changed.
    ComparisonChanged {
        /// The approval.
        approval: String,
        /// The approved document.
        doc: DocRef,
        /// The link.
        link: String,
        /// The name of the artifact.
        artifact: String,
        /// Its space.
        space: String,
        /// The versions the pin is read as made under.
        from: VersionsOut,
    },
    /// What is there cannot be told now.
    UntoldNow {
        /// The approval.
        approval: String,
        /// The approved document.
        doc: DocRef,
        /// The link.
        link: String,
        /// The name of the artifact.
        artifact: String,
        /// Its space.
        space: String,
        /// The versions the pin is read as made under.
        from: VersionsOut,
        /// Why it cannot be told.
        reason: String,
    },
}

/// The versions a pin was read as made under: its space's and its comparison's.
#[derive(Debug, Serialize, JsonSchema)]
pub struct VersionsOut {
    /// The version of its space's interpretation.
    pub space: u32,
    /// The version of its comparison's.
    pub comparison: u32,
}

/// One judgement written.
#[derive(Debug, Serialize, JsonSchema)]
pub struct JudgedOut {
    /// The document judged.
    pub doc: DocRef,
    /// The record written, as it is in the ledger.
    pub record: Value,
    /// For a deprecation, what replaces the document.
    pub successors: Vec<DocRef>,
    /// For an approval, the names of the document's links to artifacts with nothing
    /// there; a `depends` link pinned each as absent.
    pub absent: Vec<AbsentNameOut>,
    /// For an approval of a pending document in a project whose `[check]` declares
    /// `unmet`, when the document has something to say: the list, as `check` gives it
    /// under `unmet`, told and not held against the approval (at `error` an approval of
    /// a document with a related approved document not met is not made). Absent
    /// otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unmet: Option<UnmetOut>,
}

/// A name of a link to artifacts with nothing there.
#[derive(Debug, Serialize, JsonSchema)]
pub struct AbsentNameOut {
    /// The link.
    pub link: String,
    /// The name as written (kept from when every name was a path; the same as
    /// `name`).
    pub path: String,
    /// The name as written.
    pub name: String,
    /// The space of the name.
    pub space: String,
    /// A sentence for a person.
    pub detail: String,
}

/// The answer of `judge`. `root` is the run's `--root`, for the command each list told
/// gives.
pub fn judged(all: &JudgedAll, root: NextRoot<'_>) -> JudgedAllOut {
    let names = Names::default();
    let namer = Namer(&names);
    JudgedAllOut {
        judged: all
            .judged
            .iter()
            .map(|judged| namer.judged(judged, root))
            .collect(),
        left_out: all
            .left_out
            .iter()
            .map(|left| namer.left_out(left, root))
            .collect(),
    }
}

/// The lines `judge` writes on stderr: one per approval it left out, in the order of
/// `left_out`, each of a repeat with the flag that makes it anyway; then, for each
/// approval that told the documents its document has not met, its lines.
pub fn judged_warnings(all: &JudgedAll) -> Vec<String> {
    let names = Names::default();
    let namer = Namer(&names);
    let left = all.left_out.iter().map(|left| {
        let line = left_out_warning(&namer, left, true);
        match left.why {
            LeftOutWhy::Repeats { .. } => format!("{line}; pass --again to approve it anyway"),
            _ => line,
        }
    });
    let told = all
        .judged
        .iter()
        .filter_map(|judged| judged.unmet.as_ref())
        .flat_map(told_lines);
    left.chain(told).collect()
}

/// The lines of a list told with an approval: its sentence for the documents not met,
/// then one for each item of the field that names no document. A list told never fails
/// (one that fails is held back, not told), so `Warn` is asked: the line is always said.
fn told_lines(told: &UnmetTold) -> Vec<String> {
    let names = Names::keyed(told.keys.clone());
    let namer = Namer(&names);
    pair_line(&namer, &told.entry, FaultSeverity::Warn)
        .into_iter()
        .chain(miss_lines(&namer, told.field.as_str(), &told.entry))
        .collect()
}

/// The lines of the items of the field that name no document, of a list a left-out
/// approval carries: its sentence for the documents not met is the line of the
/// approval left out.
fn miss_lines_of(told: &UnmetTold) -> Vec<String> {
    let names = Names::keyed(told.keys.clone());
    miss_lines(&Namer(&names), told.field.as_str(), &told.entry)
}

/// The rule that took a document into a run of approvals, as the answer writes it.
fn rule_out(rule: Rule) -> RuleOut {
    match rule {
        Rule::Stale => RuleOut::Stale,
        Rule::Pending => RuleOut::Pending,
    }
}

/// The answer of `judge approve --stale` and `--pending`. `root` is the run's `--root`,
/// for the command each list told gives.
pub fn chosen_approved(done: &ChosenApproved, root: NextRoot<'_>) -> ChosenApprovedOut {
    let namer = Namer(&done.names);
    ChosenApprovedOut {
        judged: done
            .judged
            .iter()
            .map(|one| ChosenJudgedOut {
                judged: namer.judged(&one.judged, root),
                rule: rule_out(one.rule()),
            })
            .collect(),
        left_out: done
            .left_out
            .iter()
            .map(|one| ChosenLeftOutOut {
                left: namer.left_out(&one.left, root),
                rule: rule_out(one.rule),
            })
            .collect(),
        summary: run_summary_out(&namer, &done.summary),
    }
}

/// The counts the use case made, written as the answer writes them; nothing is counted
/// here.
fn run_summary_out(namer: &Namer<'_>, summary: &RunSummary) -> RunSummaryOut {
    RunSummaryOut {
        approved: ApprovedCountsOut {
            pending: summary.approved.pending,
            expired: summary.approved.expired,
            stale: summary.approved.stale,
        },
        origins: summary
            .origins
            .iter()
            .map(|one| RunOriginOut {
                start: start_out(namer, &one.origin),
                approved: one.approved,
            })
            .collect(),
        left_out: summary
            .left_out
            .iter()
            .map(|(kind, count)| (left_out_word(*kind), *count))
            .collect(),
    }
}

/// The line on stderr for an approval left out: `approved again` of one that had an
/// approval (`again`), `approved` of a pending one.
fn left_out_warning(namer: &Namer<'_>, left: &LeftOut, again: bool) -> String {
    let doc = left
        .key
        .as_ref()
        .map_or_else(|| left.doc.to_string(), ToString::to_string);
    let approved = if again { "approved again" } else { "approved" };
    match &left.why {
        LeftOutWhy::Broken(_) => format!(
            "warning: {doc} is broken and was not {approved} ({})",
            left_out_kinds(namer, left).join(", ")
        ),
        LeftOutWhy::Refused(_)
        | LeftOutWhy::StandsOn { .. }
        | LeftOutWhy::Repeats { .. }
        | LeftOutWhy::SecondReading { .. }
        | LeftOutWhy::NotAdmitted(_)
        | LeftOutWhy::Unmet(_) => {
            format!(
                "warning: {doc} was not {approved}: {}",
                left_out_detail(namer, left)
            )
        }
    }
}

/// The lines `judge approve --stale` and `--pending` write on stderr: one per
/// document left out, in the order of `left_out` (one left out as `unmet` followed by
/// the lines of the items of its field that name no document), then one per name with
/// nothing there that an approval made pinned as absent, in the order of `judged`, and
/// then, for each approval that told the documents its document has not met, its lines.
pub fn chosen_approved_warnings(done: &ChosenApproved) -> Vec<String> {
    let namer = Namer(&done.names);
    let left = done.left_out.iter().flat_map(|one| {
        let line = left_out_warning(&namer, &one.left, one.rule == Rule::Stale);
        let misses = match &one.left.why {
            LeftOutWhy::Unmet(told) => miss_lines_of(told),
            _ => Vec::new(),
        };
        std::iter::once(line).chain(misses)
    });
    let told = done
        .judged
        .iter()
        .filter_map(|one| one.judged.unmet.as_ref())
        .flat_map(told_lines);
    let absent = done
        .judged
        .iter()
        .map(|one| &one.judged)
        .flat_map(|judged| {
            let doc = judged
                .key
                .as_ref()
                .map_or_else(|| judged.subject.to_string(), ToString::to_string);
            judged.absent.iter().map(move |(_, artifact)| {
                format!(
                    "warning: {doc} pins {} in {}, which has nothing behind it",
                    artifact.name(),
                    artifact.space()
                )
            })
        });
    left.chain(absent).chain(told).collect()
}

/// The kinds of the causes of a broken approval left out, each once, in the order
/// found; none for one left out for another reason.
fn left_out_kinds(namer: &Namer<'_>, left: &LeftOut) -> Vec<&'static str> {
    let LeftOutWhy::Broken(degradation) = &left.why else {
        return Vec::new();
    };
    let mut kinds: Vec<&'static str> = Vec::new();
    for cause in degradation.causes().iter() {
        let kind = namer.cause(cause).kind;
        if !kinds.contains(&kind) {
            kinds.push(kind);
        }
    }
    kinds
}

/// The sentence for an approval left out.
fn left_out_detail(namer: &Namer<'_>, left: &LeftOut) -> String {
    match &left.why {
        LeftOutWhy::Broken(_) => format!(
            "its approval is broken ({})",
            left_out_kinds(namer, left).join(", ")
        ),
        LeftOutWhy::Refused(refusal) => refusal.to_string(),
        LeftOutWhy::Repeats { approval } => format!(
            "an approval now would pin what its approval {approval} pins, by one who already approved that content, and lapse when that reading and the approval that stands lapse: it would only repeat it"
        ),
        LeftOutWhy::SecondReading { approval } => format!(
            "an approval now would pin what its approval {approval} pins, by one who has not approved it: a second reading is made by naming the document, with `judge approve`"
        ),
        LeftOutWhy::NotAdmitted(not) => not.why(),
        LeftOutWhy::Unmet(told) => {
            let names = Names::keyed(told.keys.clone());
            format!(
                "{}; `[check] unmet` counts that at error",
                unmet_sentence(&Namer(&names), &told.entry)
            )
        }
        LeftOutWhy::StandsOn { held, key } => {
            let upstream = key
                .as_ref()
                .map_or_else(|| held.upstream.to_string(), ToString::to_string);
            let link = &held.link;
            match held.hold {
                Hold::Broken => format!("the link `{link}` names {upstream}, which is broken"),
                Hold::Pending => format!(
                    "the link `{link}` names {upstream}, which is pending: approve it first with `judge approve`"
                ),
                Hold::Stale => format!(
                    "the link `{link}` names {upstream}, which is stale: approve it again first, with `--stale`"
                ),
                Hold::Awaiting => format!(
                    "the link `{link}` names {upstream}, whose approval awaits the approvals of other names its rule asks for: another name is to approve it first, with `judge approve`"
                ),
                Hold::LeftOut => {
                    format!("the link `{link}` names {upstream}, which was left out of this run")
                }
            }
        }
    }
}

impl Namer<'_> {
    fn left_out(&self, left: &LeftOut, root: NextRoot<'_>) -> LeftOutOut {
        let (upstream, link, upstream_is) = match &left.why {
            LeftOutWhy::StandsOn { held, .. } => (
                Some(self.doc(held.upstream)),
                Some(held.link.to_string()),
                Some(hold_word(held.hold)),
            ),
            LeftOutWhy::Broken(_)
            | LeftOutWhy::Refused(_)
            | LeftOutWhy::Repeats { .. }
            | LeftOutWhy::SecondReading { .. }
            | LeftOutWhy::NotAdmitted(_)
            | LeftOutWhy::Unmet(_) => (None, None, None),
        };
        LeftOutOut {
            doc: DocRef {
                id: left.doc.to_string(),
                key: left.key.as_ref().map(ToString::to_string),
            },
            reason: left_out_word(left.why.kind()),
            detail: left_out_detail(self, left),
            upstream,
            link,
            upstream_is,
            approval: match &left.why {
                LeftOutWhy::Repeats { approval } | LeftOutWhy::SecondReading { approval } => {
                    Some(approval.to_string())
                }
                LeftOutWhy::Broken(_)
                | LeftOutWhy::Refused(_)
                | LeftOutWhy::StandsOn { .. }
                | LeftOutWhy::NotAdmitted(_)
                | LeftOutWhy::Unmet(_) => None,
            },
            kinds: left_out_kinds(self, left),
            causes: match &left.why {
                LeftOutWhy::Broken(degradation) => {
                    degradation.causes().iter().map(|c| self.cause(c)).collect()
                }
                LeftOutWhy::Refused(_)
                | LeftOutWhy::StandsOn { .. }
                | LeftOutWhy::Repeats { .. }
                | LeftOutWhy::SecondReading { .. }
                | LeftOutWhy::NotAdmitted(_)
                | LeftOutWhy::Unmet(_) => Vec::new(),
            },
            unmet: match &left.why {
                LeftOutWhy::Unmet(told) => Some(told_out(told, root)),
                _ => None,
            },
        }
    }

    fn judged(&self, judged: &Judged, root: NextRoot<'_>) -> JudgedOut {
        JudgedOut {
            doc: DocRef {
                id: judged.subject.to_string(),
                key: judged.key.as_ref().map(ToString::to_string),
            },
            record: to_json(&judged.record.to_canon()),
            successors: judged
                .successors
                .as_ref()
                .map(|s| self.successors(s))
                .unwrap_or_default(),
            absent: judged
                .absent
                .iter()
                .map(|(link, artifact)| AbsentNameOut {
                    link: link.to_string(),
                    path: artifact.name().to_string(),
                    name: artifact.name().to_string(),
                    space: artifact.space().to_string(),
                    detail: absent_detail(artifact),
                })
                .collect(),
            unmet: judged.unmet.as_ref().map(|told| told_out(told, root)),
        }
    }
}

/// The answer of `judge same`.
pub fn same_meaning(all: &[Declared]) -> DeclaredAllOut {
    DeclaredAllOut {
        declared: all
            .iter()
            .map(|one| {
                let (doc, artifact) = match &one.about {
                    DeclaredAbout::Doc { id, key } => (
                        Some(DocRef {
                            id: id.to_string(),
                            key: key.as_ref().map(ToString::to_string),
                        }),
                        None,
                    ),
                    DeclaredAbout::Artifact { artifact } => (None, Some(artifact)),
                };
                DeclaredOut {
                    doc,
                    artifact: artifact.map(|a| a.name().to_string()),
                    space: artifact.map(|a| a.space().to_string()),
                    record: to_json(&one.record.to_canon()),
                }
            })
            .collect(),
    }
}

/// The answer of `judge moved`.
pub fn moved(all: &[Moved]) -> MovedAllOut {
    MovedAllOut {
        moved: all.iter().map(moved_out).collect(),
    }
}

/// One declaration of a move, as `judge moved` and `judge moved --prefix` answer it.
fn moved_out(one: &Moved) -> MovedOut {
    MovedOut {
        space: one.of().space().to_string(),
        from: one.of().from_name().to_string(),
        to: one.of().to_name().to_string(),
        record: to_json(&Record::Moved(one.clone()).to_canon()),
    }
}

/// The answer of `judge moved --prefix`: the answer of `judge moved`, and the spaces
/// whose adapter takes no prefix.
pub fn moved_prefix(done: &MovedPrefix) -> MovedPrefixOut {
    MovedPrefixOut {
        moved: done.moved.iter().map(moved_out).collect(),
        not_asked: done.not_asked.iter().map(ToString::to_string).collect(),
    }
}

/// The answer of `judge withdraw`.
pub fn withdrawn(record: &Record) -> WithdrawnOut {
    WithdrawnOut {
        record: to_json(&record.to_canon()),
    }
}

/// The answer of `judge reinterpret`: the one place the words of a raise (`why`) and
/// of a pin left stale are made.
pub fn reinterpreted(answer: &ReinterpretAnswer) -> ReinterpretedAllOut {
    let namer = Namer(&answer.names);
    ReinterpretedAllOut {
        mode: match answer.mode {
            ReinterpretMode::Write => ReinterpretModeOut::Written,
            ReinterpretMode::DryRun => ReinterpretModeOut::DryRun,
        },
        reinterpreted: answer
            .raised
            .iter()
            .map(|one| reinterpreted_one(one, &namer))
            .collect(),
        kept_stale: answer
            .kept
            .iter()
            .map(|kept| kept_stale(kept, &namer))
            .collect(),
    }
}

fn reinterpreted_one(one: &ReinterpretedOne, namer: &Namer<'_>) -> ReinterpretedOut {
    let (declaration, hashes) = match &one.declared {
        DeclaredRaise::Alone(declaration) => (declaration, None),
        DeclaredRaise::WithHashes(declaration, hashes) => (
            declaration,
            Some(to_json(
                &Record::ReinterpretedHashes(hashes.clone()).to_canon(),
            )),
        ),
    };
    ReinterpretedOut {
        doc: DocRef {
            id: one.subject.to_string(),
            key: one.key.as_ref().map(ToString::to_string),
        },
        approval: declaration.approval().to_string(),
        pins: declaration.pins().len(),
        record: to_json(&Record::Reinterpreted(declaration.clone()).to_canon()),
        hashes_record: hashes,
        raised: one
            .raised
            .iter()
            .map(|raise| raised_out(raise, namer))
            .collect(),
    }
}

/// A pin raised, as the answer says it.
fn raised_out(raise: &PinRaise, namer: &Namer<'_>) -> RaisedOut {
    match raise {
        PinRaise::Doc(pin) | PinRaise::ArtifactComparison(pin) => same_out(pin, namer),
        PinRaise::ArtifactSpace { pin, raise } => match pin {
            PinReinterpretation::Artifact { link, artifact, .. } => RaisedOut::Artifact {
                link: link.to_string(),
                artifact: artifact.name().to_string(),
                space: artifact.space().to_string(),
                raise: match raise {
                    SpaceRaise::Same => ArtifactRaiseOut::Same,
                    SpaceRaise::SameUnderEarlier { version, hash, .. } => {
                        ArtifactRaiseOut::SameUnderEarlier {
                            version: version.get(),
                            hash: hash.to_string(),
                        }
                    }
                    SpaceRaise::KeptMeaningUnderEarlier {
                        version,
                        declared,
                        hash,
                        ..
                    } => ArtifactRaiseOut::KeptMeaningUnderEarlier {
                        version: version.get(),
                        hash: hash.to_string(),
                        declared: declared.iter().map(ToString::to_string).collect(),
                    },
                },
            },
            PinReinterpretation::Own { .. } | PinReinterpretation::Upstream { .. } => {
                same_out(pin, namer)
            }
        },
    }
}

/// A pin whose hash is the same under this version, by its kind.
fn same_out(pin: &PinReinterpretation, namer: &Namer<'_>) -> RaisedOut {
    match pin {
        PinReinterpretation::Own { .. } => RaisedOut::Own { why: SameOut::Same },
        PinReinterpretation::Upstream { link, target, .. } => RaisedOut::Upstream {
            link: link.to_string(),
            target: namer.doc(*target),
            why: SameOut::Same,
        },
        PinReinterpretation::Artifact { link, artifact, .. } => RaisedOut::Artifact {
            link: link.to_string(),
            artifact: artifact.name().to_string(),
            space: artifact.space().to_string(),
            raise: ArtifactRaiseOut::Same,
        },
    }
}

/// A pin left stale, with why.
fn kept_stale(kept: &KeptPin, namer: &Namer<'_>) -> KeptStaleOut {
    let approval = kept.approval.to_string();
    let doc = namer.doc(kept.subject);
    let link = kept.link.to_string();
    let artifact = kept.artifact.name().to_string();
    let space = kept.artifact.space().to_string();
    let from = VersionsOut {
        space: kept.from.space.get(),
        comparison: kept.from.comparison.get(),
    };
    match &kept.why {
        KeptStale::EarlierDiffers { .. } => KeptStaleOut::EarlierDiffers {
            approval,
            doc,
            link,
            artifact,
            space,
            from,
        },
        KeptStale::EarlierAbsent { .. } => KeptStaleOut::EarlierAbsent {
            approval,
            doc,
            link,
            artifact,
            space,
            from,
        },
        KeptStale::EarlierUntold { why, .. } => KeptStaleOut::EarlierUntold {
            approval,
            doc,
            link,
            artifact,
            space,
            from,
            reason: why.to_string(),
        },
        KeptStale::NotKept { .. } => KeptStaleOut::NotKept {
            approval,
            doc,
            link,
            artifact,
            space,
            from,
        },
        KeptStale::ComparisonChanged => KeptStaleOut::ComparisonChanged {
            approval,
            doc,
            link,
            artifact,
            space,
            from,
        },
        KeptStale::UntoldNow { why } => KeptStaleOut::UntoldNow {
            approval,
            doc,
            link,
            artifact,
            space,
            from,
            reason: why.to_string(),
        },
    }
}
