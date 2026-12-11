//! What an answer says of why an approval does not hold and of what is worth knowing
//! beside it: one [`CauseOut`] for each cause and one [`NoticeOut`] for each notice,
//! each the one translation of its domain value, and the sentences of exemptions and
//! of names with nothing there, or that cannot be told now, or that were moved.

use schemars::JsonSchema;
use serde::Serialize;
use whyshelf_core::domain::id::DocId;
use whyshelf_core::domain::nonempty::TwoOrMore;
use whyshelf_core::domain::shelf::artifact::{
    ArtifactKey, Comparison, InterpretationVersion, Space,
};
use whyshelf_core::domain::shelf::build::{Detail, FailureTag};
use whyshelf_core::domain::shelf::doc::DocLabel;
use whyshelf_core::domain::shelf::drift::{ArtifactReinterpretation, VersionChange, WayOut};
use whyshelf_core::domain::shelf::exemption::{CoverMiss, Unneeded};
use whyshelf_core::domain::shelf::freshness::{
    Cause, LinkFaultCount, Notice, Refused, RowTeller, Severity, Unapproved, UpstreamStatus,
};
use whyshelf_core::domain::shelf::ledger::{FramePin, JudgementId, NotStanding, ReadPin};
use whyshelf_core::domain::shelf::schema::{
    BookName, CoverSeverity, EntryName, FaultSeverity, Propagation,
};
use whyshelf_core::domain::words::{Join, Mark, listed};

use super::step::StepOut;
use super::words::{UntoldOut, severity};
use super::{DocRef, Namer, standing};

/// How strongly a gap or a fault counts: `warn` or `error`. The words are the serde
/// renames of the variants, in one vocabulary for the strength of a cover
/// ([`CoverSeverity`]) and of a fault ([`FaultSeverity`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SeverityOut {
    /// The check stays clean.
    Warn,
    /// The check is not clean.
    Error,
}

impl From<CoverSeverity> for SeverityOut {
    fn from(severity: CoverSeverity) -> Self {
        match severity {
            CoverSeverity::Warn => Self::Warn,
            CoverSeverity::Error => Self::Error,
        }
    }
}

impl From<FaultSeverity> for SeverityOut {
    fn from(severity: FaultSeverity) -> Self {
        match severity {
            FaultSeverity::Warn => Self::Warn,
            FaultSeverity::Error => Self::Error,
        }
    }
}

/// The decision against a document that set its link fault aside.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AsideOut {
    /// It was denied.
    Denied,
    /// It was deprecated.
    Deprecated,
    /// It was retired.
    Retired,
}

impl From<NotStanding> for AsideOut {
    fn from(status: NotStanding) -> Self {
        match status {
            NotStanding::Denied => Self::Denied,
            NotStanding::Deprecated => Self::Deprecated,
            NotStanding::Retired => Self::Retired,
        }
    }
}

/// Whether a link fault counts for the gate, with what goes with it: `"counts":
/// "fails"` with `severity`, or `"counts": "aside"` with `aside`. The field of the
/// other variant is absent, not null.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "counts", rename_all = "snake_case")]
pub enum CountOut {
    /// It counts, at this strength.
    Fails {
        /// `warn` or `error`.
        severity: SeverityOut,
    },
    /// It is set aside, because a decision went against the document.
    Aside {
        /// `denied`, `deprecated` or `retired`.
        aside: AsideOut,
    },
}

impl From<&LinkFaultCount> for CountOut {
    fn from(count: &LinkFaultCount) -> Self {
        match count {
            LinkFaultCount::Fails(severity) => Self::Fails {
                severity: (*severity).into(),
            },
            LinkFaultCount::Aside(status) => Self::Aside {
                aside: (*status).into(),
            },
        }
    }
}

/// Where the row of a document says a link fault: by a notice, or by its cause.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RowTellerOut {
    /// By `row.notices`.
    Notice,
    /// By the cause of the approval (`links_changed`, or the edge cause).
    Cause,
}

impl From<RowTeller> for RowTellerOut {
    fn from(teller: RowTeller) -> Self {
        match teller {
            RowTeller::Notice => Self::Notice,
            RowTeller::Cause => Self::Cause,
        }
    }
}

/// What a notice says of strength, as one value so that no key is written twice and
/// the field of a variant cannot be set on the other: the `severity` a cover notice has
/// (null when it has none, as every other kind), or the one [`CountOut`] of a link that
/// cannot be followed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum NoticeCount {
    /// A notice of a cover, or of no strength: `{"severity": ...}`, null when none.
    Cover {
        /// `warn` or `error` for `not_covered` and `exempt`; null otherwise.
        severity: Option<SeverityOut>,
    },
    /// A link that cannot be followed: `{"counts": "fails", "severity"}` or
    /// `{"counts": "aside", "aside"}`.
    Link(CountOut),
}

impl NoticeCount {
    /// The strength of a notice of a cover, or none.
    pub fn cover(severity: Option<SeverityOut>) -> Self {
        Self::Cover { severity }
    }
}

impl From<&LinkFaultCount> for NoticeCount {
    fn from(count: &LinkFaultCount) -> Self {
        Self::Link(count.into())
    }
}

/// A cause of an approval that does not hold.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CauseOut {
    /// What kind of cause (`self_changed`, `upstream_changed`, `upstream_declared`,
    /// `via`, `expired`, ...).
    pub kind: &'static str,
    /// How strong: `expired`, `stale` or `broken`.
    pub severity: &'static str,
    /// The upstream document the cause names, if it names one.
    pub upstream: Option<DocRef>,
    /// The link it was reached through, if any.
    pub link: Option<String>,
    /// The name of the artifact the cause names, if it names one
    /// (`artifact_changed`, `artifact_gone`, `artifact_arrived`,
    /// `artifact_comparison_changed`): for the space `file`, its path.
    pub artifact: Option<String>,
    /// The space of that artifact, beside `artifact`.
    pub space: Option<String>,
    /// The name `artifact` is read as now, when people declared it moved since it
    /// was pinned (`judge moved`); none when it is read as written. For
    /// `artifact_moved`, `artifact` is the name the link writes and `read_as` the
    /// name it is to write.
    pub read_as: Option<String>,
    /// A sentence for a person.
    pub detail: String,
}

/// Something worth knowing that changes no freshness.
#[derive(Debug, Serialize, JsonSchema)]
pub struct NoticeOut {
    /// What kind (`informs_not_fresh`, `informs_unresolved`, `depends_unresolved`,
    /// `replaces_unresolved`, `upstream_expired`,
    /// `self_same_meaning`, `upstream_same_meaning`, `artifact_same_meaning`,
    /// `not_covered`, `exempt`, `exemption_unneeded`, `exemption_repeated`,
    /// `artifact_absent`, `artifact_unknown`).
    pub kind: &'static str,
    /// For `not_covered` and `exempt`: `severity`, how strongly the link expects to
    /// reach the document (`warn` or `error`); null for any other kind but a link that
    /// cannot be followed (`informs_unresolved`, `depends_unresolved`,
    /// `replaces_unresolved`). For such a link: `counts` `fails` with a `severity`, or
    /// `counts` `aside` with an `aside`, as `check.unresolved` has them; the field of
    /// the other is absent, and no key is written twice.
    #[serde(flatten)]
    pub count: NoticeCount,
    /// The link; empty for a notice about the document itself.
    pub link: String,
    /// The document it names, if it names one.
    pub target: Option<DocRef>,
    /// The name of the artifact it names, if it names one: for the space `file`, a
    /// path under the root.
    pub artifact: Option<String>,
    /// The space of that artifact, beside `artifact`.
    pub space: Option<String>,
    /// For `artifact_same_meaning`, the name the pin of `artifact` is read as now,
    /// when people declared it moved since (`judge moved`); none otherwise.
    pub read_as: Option<String>,
    /// For an edit declared to keep the meaning, the declarations (record ids) that
    /// join the hash pinned to the hash now, in order; for `exempt` and
    /// `exemption_unneeded`, the exemption (`judge withdraw` takes it); for
    /// `exemption_repeated`, every exemption of the document from the link; empty
    /// otherwise.
    pub declared: Vec<String>,
    /// For `not_covered`, `exempt`, `exemption_unneeded` and `exemption_repeated`,
    /// the book that declares
    /// `link`; null for any other kind.
    pub book: Option<String>,
    /// For `exemption_unneeded`, why the exemption is not needed: `reached` (the
    /// link reaches the document now), `not_declared` (no such link into a book is
    /// declared now), `no_cover` (the link is declared with no cover), `other_book`
    /// (it points into another book than the document's), `not_valid` (the document
    /// is not valid now) or `decided_against` (a decision went against it: it is
    /// denied, deprecated or retired; `unlinked` lists such documents apart); null
    /// for any other kind. (An exemption of an artifact is told by `check` and
    /// `cover` with the words `reached`, `not_declared`, `no_cover`, `other_space`
    /// and `not_listed`, as their own lists give them.)
    pub why: Option<&'static str>,
    /// A sentence for a person.
    pub detail: String,
}

/// An exemption that stands and takes the place of a gap.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ExemptOut {
    /// The document.
    pub doc: DocRef,
    /// The book that declares the link.
    pub book: String,
    /// The link whose cover the document is exempt from.
    pub link: String,
    /// How strongly the link expects to reach the documents of its book: `warn` or
    /// `error`.
    pub severity: SeverityOut,
    /// The exemption's record id (`judge withdraw` takes it).
    pub exemption: String,
    /// Who declared it.
    pub actor: String,
    /// Who ran the command, when not the actor; null when the actor ran it.
    pub ran_by: Option<String>,
    /// When (unix milliseconds).
    pub at: i64,
    /// Why.
    pub reason: String,
}

/// An exemption that stands and is no longer needed.
#[derive(Debug, Serialize, JsonSchema)]
pub struct UnneededOut {
    /// The document.
    pub doc: DocRef,
    /// The book that declares the link.
    pub book: String,
    /// The link the exemption names.
    pub link: String,
    /// The exemption's record id (`judge withdraw` takes it).
    pub exemption: String,
    /// Who declared it.
    pub actor: String,
    /// Who ran the command, when not the actor; null when the actor ran it.
    pub ran_by: Option<String>,
    /// When (unix milliseconds).
    pub at: i64,
    /// Why it was declared.
    pub reason: String,
    /// Why it is not needed now, as the notice `exemption_unneeded` gives it.
    pub why: &'static str,
    /// A sentence for a person.
    pub detail: String,
    /// The commands that can settle it, as they are typed, in the order a person
    /// would try them: withdraw it by its id, and, when it needs no decision to
    /// withdraw, every exemption that needs none (`--surplus`). Each is for a person
    /// to run (whyshelf runs none) and to complete: the reason is a word in `<...>`.
    /// Each carries the `--root` the run had; empty when that root is no UTF-8 text.
    /// They are the commands of `steps`, in the same order.
    pub next: Vec<String>,
    /// The same commands, each with what carrying it out does (`effect`); empty
    /// whenever `next` is.
    pub steps: Vec<StepOut>,
}

/// Two or more exemptions that stand of one document from one link.
#[derive(Debug, Serialize, JsonSchema)]
pub struct RepeatedOut {
    /// The document.
    pub doc: DocRef,
    /// The book that declares the link.
    pub book: String,
    /// The link the exemptions name.
    pub link: String,
    /// The exemptions' record ids, in the order of identity: withdraw all but one.
    pub exemptions: Vec<String>,
    /// A sentence for a person.
    pub detail: String,
    /// The commands that can settle it, as they are typed: withdraw all but the one
    /// that stays (the first of `exemptions`, unless every one is to be withdrawn), or
    /// every exemption that needs no decision to withdraw (`--surplus`). Each carries
    /// the `--root` the run had; empty when that root is no UTF-8 text. They are the
    /// commands of `steps`, in the same order.
    pub next: Vec<String>,
    /// The same commands, each with what carrying it out does (`effect`); empty
    /// whenever `next` is.
    pub steps: Vec<StepOut>,
}

/// A name a link writes that an approval pinned, declared moved since.
#[derive(Debug, Serialize, JsonSchema)]
pub struct MovedNameOut {
    /// The document.
    pub doc: DocRef,
    /// The link.
    pub link: String,
    /// The name as written, the one pinned.
    pub name: String,
    /// The space of the name.
    pub space: String,
    /// The name the pin is read as now, which the link is to write.
    pub moved_to: String,
    /// The declarations of the moves (record ids), in order.
    pub declared: Vec<String>,
    /// A sentence for a person.
    pub detail: String,
}

/// A name a link to artifacts writes with nothing there.
#[derive(Debug, Serialize, JsonSchema)]
pub struct AbsentOut {
    /// The document.
    pub doc: DocRef,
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
    /// The commands that can settle it, as they are typed: when an approval that
    /// stands pinned something at the name, look for where it went (`moves`) and
    /// declare it moved (`judge moved`); empty for a name only a document writes
    /// (mend the document), and when the root is no UTF-8 text. They are the commands
    /// of `steps`, in the same order.
    pub next: Vec<String>,
    /// The same commands, each with what carrying it out does (`effect`); empty
    /// whenever `next` is.
    pub steps: Vec<StepOut>,
}

/// A name a link to artifacts writes that its adapter cannot tell about now.
#[derive(Debug, Serialize, JsonSchema)]
pub struct UnknownOut {
    /// The document.
    pub doc: DocRef,
    /// The link.
    pub link: String,
    /// The name as written.
    pub name: String,
    /// The space of the name.
    pub space: String,
    /// Why, as the adapter says.
    pub why: String,
    /// The kind of why (`kind`), and what a kind says beside it.
    #[serde(flatten)]
    pub cause: UntoldOut,
}

impl Namer<'_> {
    /// How an upstream a pin stands on is named in a sentence: by the key it has now,
    /// with the key it was pinned under beside it when that is another (P2).
    fn pin_said(&self, pin: &FramePin) -> String {
        self.0.pin_name(pin).to_string()
    }

    fn pin(&self, pin: &FramePin) -> DocRef {
        DocRef {
            id: pin.target().to_string(),
            key: Some(self.0.pin_name(pin).key().to_string()),
        }
    }

    pub(super) fn cause(&self, cause: &Cause) -> CauseOut {
        let severity = severity(cause.severity());
        let out = |kind, upstream: Option<&FramePin>, detail: String| CauseOut {
            kind,
            severity,
            upstream: upstream.map(|p| self.pin(p)),
            link: upstream.map(|p| p.link().to_string()),
            artifact: None,
            space: None,
            read_as: None,
            detail,
        };
        // What was pinned, and beside it the name it is read as after a move.
        let artifact = |kind, read: &ReadPin, detail: String| CauseOut {
            kind,
            severity,
            upstream: None,
            link: Some(read.pin().link().to_string()),
            artifact: Some(read.pin().name().to_string()),
            space: Some(read.pin().space().to_string()),
            read_as: read.moved_away().map(|a| a.name().to_string()),
            detail: match read.moved_away() {
                Some(_) => format!(
                    "{detail} (pinned as {}, declared moved since)",
                    read.pin().artifact()
                ),
                None => detail,
            },
        };
        match cause {
            Cause::SelfChanged { approved, now } => out(
                "self_changed",
                None,
                format!("the document changed since it was approved ({approved} -> {now})"),
            ),
            Cause::SelfNotValid(failure) => out(
                match failure.tag() {
                    FailureTag::Invalid => "self_invalid",
                    FailureTag::Gone => "self_gone",
                    FailureTag::Unknown => "self_unknown",
                },
                None,
                failure.said_of(&"the document", Detail::Full),
            ),
            Cause::UpstreamNotValid { pin, failure } => out(
                match failure.tag() {
                    FailureTag::Invalid => "upstream_invalid",
                    FailureTag::Gone => "upstream_gone",
                    FailureTag::Unknown => "upstream_unknown",
                },
                Some(pin),
                failure.said_of(&self.0.pin_name(pin), Detail::Short),
            ),
            Cause::UpstreamChanged { pin, now } => out(
                "upstream_changed",
                Some(pin),
                format!(
                    "{} changed since the approval pinned it ({} -> {now})",
                    self.pin_said(pin),
                    pin.hash()
                ),
            ),
            Cause::UpstreamDeclared { pin, status } => out(
                "upstream_declared",
                Some(pin),
                format!("{} is {}", self.pin_said(pin), upstream_status(status)),
            ),
            Cause::Via { pin, carried } => out(
                "via",
                Some(pin),
                format!(
                    "{} does not hold ({})",
                    self.pin_said(pin),
                    super::words::severity(Severity::from(*carried))
                ),
            ),
            Cause::LinksChanged {
                link,
                added,
                removed,
                unresolved,
            } => CauseOut {
                kind: "links_changed",
                severity,
                upstream: None,
                link: Some(link.to_string()),
                artifact: None,
                space: None,
                read_as: None,
                detail: format!(
                    "the link `{link}` changed since the approval: {} added, {} removed, {} unresolved",
                    added.len(),
                    removed.len(),
                    unresolved.len()
                ),
            },
            Cause::ArtifactChanged { pin, now } => artifact(
                "artifact_changed",
                pin,
                format!(
                    "{} changed since the approval pinned it ({} -> {now})",
                    pin.read_as(),
                    pinned_hash(pin)
                ),
            ),
            Cause::ArtifactComparisonChanged { pin, now } => artifact(
                "artifact_comparison_changed",
                pin,
                format!(
                    "the link `{}` compares {} as {} now, and it was pinned as {}: the hashes are not compared",
                    pin.pin().link(),
                    pin.read_as(),
                    comparison(now),
                    comparison(pin.pin().comparison())
                ),
            ),
            Cause::SelfReinterpreted { pinned, now } => out(
                "self_reinterpreted",
                None,
                reinterpreted("the document", *pinned, *now),
            ),
            Cause::UpstreamReinterpreted {
                upstream,
                pinned,
                now,
            } => out(
                "upstream_reinterpreted",
                Some(upstream),
                format!(
                    "{}: {}",
                    self.pin_said(upstream),
                    reinterpreted("the document", *pinned, *now)
                ),
            ),
            Cause::ArtifactReinterpreted {
                pin,
                changed,
                way_out,
            } => artifact(
                "artifact_reinterpreted",
                pin,
                format!(
                    "{}: {}",
                    pin.read_as(),
                    artifact_reinterpreted(
                        pin.pin().space(),
                        pin.pin().comparison(),
                        changed,
                        *way_out
                    )
                ),
            ),
            // The name the link writes is the cause's `artifact`; the name it is to
            // write, the one the pin is read as, is `read_as`.
            Cause::ArtifactMoved { link, written, pin } => CauseOut {
                kind: "artifact_moved",
                severity,
                upstream: None,
                link: Some(link.to_string()),
                artifact: Some(written.name().to_string()),
                space: Some(written.space().to_string()),
                read_as: Some(pin.read_as().name().to_string()),
                detail: moved_detail(link, written, pin.read_as()),
            },
            Cause::ArtifactGone { pin } => artifact(
                "artifact_gone",
                pin,
                format!(
                    "{} was there when it was pinned and has nothing behind it now",
                    pin.read_as()
                ),
            ),
            Cause::ArtifactArrived { pin, now } => artifact(
                "artifact_arrived",
                pin,
                format!(
                    "{} was not there when it was pinned and is now ({now}): look again",
                    pin.read_as()
                ),
            ),
            Cause::ArtifactLinksChanged {
                link,
                added,
                removed,
            } => CauseOut {
                kind: "links_changed",
                severity,
                upstream: None,
                link: Some(link.to_string()),
                artifact: None,
                // The space of the names, when they all agree; none when the link
                // moved to another space since (the detail names each name's space).
                space: {
                    let mut spaces = added.iter().chain(removed).map(|a| a.space());
                    let first = spaces.next();
                    match first {
                        Some(first) if spaces.all(|s| s == first) => Some(first.to_string()),
                        Some(_) | None => None,
                    }
                },
                read_as: None,
                detail: format!(
                    "the link `{link}` to artifacts changed since the approval: {} added ({}), {} removed ({})",
                    added.len(),
                    listed(added.iter(), Mark::Plain, Join::Semicolon),
                    removed.len(),
                    listed(removed.iter(), Mark::Plain, Join::Semicolon)
                ),
            },
            Cause::InCycle { cycle } => out(
                "in_cycle",
                None,
                format!(
                    "the document is in a cycle of {} (see health.cycles)",
                    cycle.source
                ),
            ),
            Cause::Expired { since } => out(
                "expired",
                None,
                format!("the approval lapsed at {} (unix ms)", since.millis()),
            ),
        }
    }

    pub(super) fn notice(&self, notice: &Notice) -> NoticeOut {
        match notice {
            Notice::InformsNotFresh {
                link,
                target,
                standing: kind,
            } => NoticeOut {
                kind: "informs_not_fresh",
                count: NoticeCount::cover(None),
                link: link.to_string(),
                target: Some(self.doc(*target)),
                artifact: None,
                space: None,
                read_as: None,
                declared: Vec::new(),
                book: None,
                why: None,
                detail: format!("a document it informs of is {}", standing(*kind)),
            },
            Notice::LinkUnresolved(fault) => NoticeOut {
                kind: match fault.means {
                    Propagation::Depends => "depends_unresolved",
                    Propagation::Informs => "informs_unresolved",
                    Propagation::Replaces => "replaces_unresolved",
                },
                count: NoticeCount::from(&fault.count),
                link: fault.link.to_string(),
                target: None,
                artifact: None,
                space: None,
                read_as: None,
                declared: Vec::new(),
                book: None,
                why: None,
                detail: fault.unresolved.to_string(),
            },
            Notice::UpstreamExpired { pin, since } => NoticeOut {
                kind: "upstream_expired",
                count: NoticeCount::cover(None),
                link: pin.link().to_string(),
                target: Some(self.pin(pin)),
                artifact: None,
                space: None,
                read_as: None,
                declared: Vec::new(),
                book: None,
                why: None,
                detail: format!(
                    "the approval of {} lapsed at {} (unix ms)",
                    self.pin_said(pin),
                    since.millis()
                ),
            },
            Notice::SelfSameMeaning {
                approved,
                now,
                declared,
            } => NoticeOut {
                kind: "self_same_meaning",
                count: NoticeCount::cover(None),
                link: String::new(),
                target: None,
                artifact: None,
                space: None,
                read_as: None,
                declared: declared.iter().map(ToString::to_string).collect(),
                book: None,
                why: None,
                detail: format!(
                    "the document was edited since its approval ({approved} -> {now}), and the edit was declared to keep the meaning"
                ),
            },
            Notice::UpstreamSameMeaning { pin, now, declared } => NoticeOut {
                kind: "upstream_same_meaning",
                count: NoticeCount::cover(None),
                link: pin.link().to_string(),
                target: Some(self.pin(pin)),
                artifact: None,
                space: None,
                read_as: None,
                declared: declared.iter().map(ToString::to_string).collect(),
                book: None,
                why: None,
                detail: format!(
                    "{} was edited since it was pinned ({} -> {now}), and the edit was declared to keep the meaning",
                    self.pin_said(pin),
                    pin.hash()
                ),
            },
            Notice::ArtifactSameMeaning { pin, now, declared } => NoticeOut {
                kind: "artifact_same_meaning",
                count: NoticeCount::cover(None),
                link: pin.pin().link().to_string(),
                target: None,
                artifact: Some(pin.pin().name().to_string()),
                space: Some(pin.pin().space().to_string()),
                read_as: pin.moved_away().map(|a| a.name().to_string()),
                declared: declared.iter().map(ToString::to_string).collect(),
                book: None,
                why: None,
                detail: format!(
                    "{} changed since it was pinned (now {now}), and the change was declared to keep the meaning",
                    pin.read_as()
                ),
            },
            Notice::ArtifactAbsent { link, artifact } => NoticeOut {
                kind: "artifact_absent",
                count: NoticeCount::cover(None),
                link: link.to_string(),
                target: None,
                artifact: Some(artifact.name().to_string()),
                space: Some(artifact.space().to_string()),
                read_as: None,
                declared: Vec::new(),
                book: None,
                why: None,
                detail: absent_detail(artifact),
            },
            Notice::ArtifactUnknown {
                link,
                artifact,
                why,
            } => NoticeOut {
                kind: "artifact_unknown",
                count: NoticeCount::cover(None),
                link: link.to_string(),
                target: None,
                artifact: Some(artifact.name().to_string()),
                space: Some(artifact.space().to_string()),
                read_as: None,
                declared: Vec::new(),
                book: None,
                why: None,
                detail: unknown_detail(artifact, &why.as_str()),
            },
            Notice::NotCovered {
                book,
                link,
                severity,
            } => NoticeOut {
                kind: "not_covered",
                count: NoticeCount::cover(Some((*severity).into())),
                link: link.to_string(),
                target: None,
                artifact: None,
                space: None,
                read_as: None,
                declared: Vec::new(),
                book: Some(book.to_string()),
                why: None,
                detail: format!(
                    "no document of `{book}` reaches this one through `{link}`, which is declared to cover its book"
                ),
            },
            Notice::Exempt {
                book,
                link,
                severity,
                exemption,
            } => NoticeOut {
                kind: "exempt",
                count: NoticeCount::cover(Some((*severity).into())),
                link: link.to_string(),
                target: None,
                artifact: None,
                space: None,
                read_as: None,
                declared: vec![exemption.to_string()],
                book: Some(book.to_string()),
                why: None,
                detail: format!(
                    "no document of `{book}` reaches this one through `{link}`, and {exemption} declares it is not expected to"
                ),
            },
            Notice::ExemptionUnneeded {
                book,
                link,
                exemption,
                why,
            } => NoticeOut {
                kind: "exemption_unneeded",
                count: NoticeCount::cover(None),
                link: link.to_string(),
                target: None,
                artifact: None,
                space: None,
                read_as: None,
                declared: vec![exemption.to_string()],
                book: Some(book.to_string()),
                why: Some(unneeded_word(why)),
                detail: self.unneeded(None, book, link, *exemption, why),
            },
            Notice::ExemptionRepeated {
                book,
                link,
                exemptions,
            } => NoticeOut {
                kind: "exemption_repeated",
                count: NoticeCount::cover(None),
                link: link.to_string(),
                target: None,
                artifact: None,
                space: None,
                read_as: None,
                declared: exemptions.iter().map(ToString::to_string).collect(),
                book: Some(book.to_string()),
                why: None,
                detail: self.repeated(None, book, link, exemptions),
            },
        }
    }

    pub(super) fn label(&self, id: DocId) -> String {
        DocLabel::new(id, self.0.key_of(id).cloned()).to_string()
    }
}

/// The word of why an exemption is not needed, as `exemption_unneeded` gives it.
pub(super) fn unneeded_word(why: &Unneeded) -> &'static str {
    match why {
        Unneeded::Reached { .. } => "reached",
        Unneeded::Cover(CoverMiss::NotDeclared | CoverMiss::NotDeclaredToArtifacts) => {
            "not_declared"
        }
        Unneeded::Cover(CoverMiss::NoCover) => "no_cover",
        Unneeded::Cover(CoverMiss::OtherBook { .. }) => "other_book",
        Unneeded::Cover(CoverMiss::OtherSpace { .. }) => "other_space",
        Unneeded::Cover(CoverMiss::NotListed) => "not_listed",
        Unneeded::NotValid(_) => "not_valid",
        Unneeded::DecidedAgainst(_) => "decided_against",
        Unneeded::NamesFound { .. } => "names_found",
    }
}

impl Namer<'_> {
    /// The sentence of an exemption that is not needed: the one place it is
    /// written, for the notice, `check`'s list and its warning. The document is
    /// named by its key (its identity when it has none); a notice, which a row of the
    /// document carries, names it `it` (`doc` none). The documents the link reaches
    /// it from are named by their keys.
    pub(super) fn unneeded(
        &self,
        doc: Option<DocId>,
        book: &BookName,
        link: &EntryName,
        exemption: JudgementId,
        why: &Unneeded,
    ) -> String {
        let doc = doc.map_or_else(|| "it".to_owned(), |id| self.label(id));
        self.unneeded_of(&doc, book, link, exemption, why)
    }

    /// The sentence of an exemption that is not needed, of the subject `subject` as
    /// the sentence names it (a document by its key, an artifact by its name in its
    /// space).
    pub(super) fn unneeded_of(
        &self,
        subject: &str,
        book: &BookName,
        link: &EntryName,
        exemption: JudgementId,
        why: &Unneeded,
    ) -> String {
        let because = match why {
            Unneeded::Reached { by } => format!(
                "`{book}.{link}` reaches it now, from {}",
                listed(
                    by.iter().map(|id| self.label(*id)),
                    Mark::Plain,
                    Join::Comma
                )
            ),
            Unneeded::Cover(CoverMiss::NotDeclared) => {
                format!("no link `{book}.{link}` into a book is declared now")
            }
            Unneeded::Cover(CoverMiss::NoCover) => {
                format!("`{book}.{link}` is declared with no cover now")
            }
            Unneeded::Cover(CoverMiss::OtherBook { target, doc_book }) => format!(
                "`{book}.{link}` points into `{target}` now, and the document is of `{doc_book}`"
            ),
            Unneeded::Cover(CoverMiss::NotDeclaredToArtifacts) => {
                format!("no link `{book}.{link}` to artifacts is declared now")
            }
            Unneeded::Cover(CoverMiss::OtherSpace {
                link_space,
                artifact_space,
            }) => format!(
                "`{book}.{link}` covers the names of `{link_space}` now, and the artifact is in `{artifact_space}`"
            ),
            Unneeded::Cover(CoverMiss::NotListed) => {
                format!("the selection of `{book}.{link}` does not list it now")
            }
            Unneeded::NotValid(tag) => tag.said_of(&"the document"),
            Unneeded::DecidedAgainst(_) => {
                "the document is decided against, and no covering link expects to reach it"
                    .to_owned()
            }
            Unneeded::NamesFound { names } => format!(
                "names are found in the part now ({}): the exemption no longer keeps it out of the gaps of `{book}.{link}`, so name the file whole under the link of parts",
                listed(names.iter(), Mark::Backtick, Join::Comma)
            ),
        };
        format!("{exemption} exempts {subject} from `{book}.{link}` and is not needed: {because}")
    }

    /// The sentence of two or more exemptions of one document from one link.
    pub(super) fn repeated(
        &self,
        doc: Option<DocId>,
        book: &BookName,
        link: &EntryName,
        exemptions: &TwoOrMore<JudgementId>,
    ) -> String {
        let doc = doc.map_or_else(|| "it".to_owned(), |id| self.label(id));
        Self::repeated_of(&doc, book, link, exemptions)
    }

    /// The sentence of two or more exemptions of one subject from one link, as the
    /// sentence names it.
    pub(super) fn repeated_of(
        subject: &str,
        book: &BookName,
        link: &EntryName,
        exemptions: &TwoOrMore<JudgementId>,
    ) -> String {
        format!(
            "{} exemptions exempt {subject} from `{book}.{link}` ({}): one is enough, withdraw the others",
            exemptions.len(),
            listed(exemptions.iter(), Mark::Plain, Join::Comma)
        )
    }
}

/// The sentence for a name with nothing there.
pub(super) fn absent_detail(artifact: &ArtifactKey) -> String {
    format!(
        "{artifact} has nothing behind it now: the evidence is not written yet, or the name is wrong"
    )
}

/// The sentence for a link that still writes a name its pin was moved away from.
pub(super) fn moved_detail(
    link: &EntryName,
    written: &ArtifactKey,
    read_as: &ArtifactKey,
) -> String {
    format!(
        "the link `{link}` writes {written}, which was declared moved away since the approval pinned it: the pin is read as `{}` now, and the link is to write that name",
        read_as.name()
    )
}

/// The sentence for a name its adapter cannot tell about now.
fn unknown_detail(artifact: &ArtifactKey, why: &str) -> String {
    format!(
        "{artifact} cannot be told about now ({why}): it changes no freshness, and no approval can be made on it"
    )
}

/// The words of a pinned upstream that does not stand as a settled approval: one for
/// each variant of its status (the words are the surface's, the groups the model's).
fn upstream_status(status: &UpstreamStatus) -> &'static str {
    match status {
        UpstreamStatus::Unapproved(Unapproved::Pending) => "pending (no decision stands about it)",
        UpstreamStatus::Unseconded => {
            "unseconded (its approval awaits the approvals of other names its rule asks for)"
        }
        UpstreamStatus::Unapproved(Unapproved::Refused(Refused::Denied)) => "denied",
        UpstreamStatus::Unapproved(Unapproved::Refused(Refused::Retired)) => "retired",
        UpstreamStatus::Unapproved(Unapproved::Refused(Refused::Unreplaced)) => {
            "deprecated with no successor"
        }
        UpstreamStatus::Unapproved(Unapproved::Superseded { .. }) => {
            "deprecated; follow its successor"
        }
    }
}

/// The hash an artifact pin is read as having kept (after a raise of its space, the
/// hash under the version raised to), or `absent`.
fn pinned_hash(read: &ReadPin) -> String {
    read.seen()
        .state()
        .hash()
        .map_or_else(|| "absent".to_owned(), ToString::to_string)
}

/// That whyshelf's interpretation of `of` changed from one version to another, so a
/// hash that differs cannot tell an edit.
fn reinterpreted(of: &str, pinned: InterpretationVersion, now: InterpretationVersion) -> String {
    format!(
        "whyshelf's interpretation of {of} changed from version {pinned} to {now}; whether the content changed too cannot be told"
    )
}

/// What an artifact pin's change of versions says, by its way out: when its space
/// keeps the version the pin was made under ([`WayOut::Reinterpret`]), that
/// `judge reinterpret` checks the content under it, with what to run; else
/// [`reinterpreted`] for each owner of its interpretation that changed.
pub(super) fn artifact_reinterpreted(
    space: &Space,
    compared: &Comparison,
    changed: &ArtifactReinterpretation,
    way_out: WayOut,
) -> String {
    match (way_out, changed) {
        (WayOut::Reinterpret, ArtifactReinterpretation::Space(c)) => format!(
            "whyshelf's interpretation of space `{space}` changed from version {} to {}, so the hash differs; whyshelf keeps version {}, and `judge reinterpret` checks the content under it: run `whyshelf judge reinterpret --dry-run` to see which pins it raises; a pin whose content changed since the approval stays stale: read it (`diff`) and approve it again",
            c.pinned, c.now, c.pinned
        ),
        (
            WayOut::Reinterpret,
            ArtifactReinterpretation::Comparison(_) | ArtifactReinterpretation::Both { .. },
        )
        | (WayOut::ApproveAgain, _) => owners_reinterpreted(space, compared, changed),
    }
}

/// [`reinterpreted`] for each owner of an artifact pin's interpretation that changed.
fn owners_reinterpreted(of: &Space, by: &Comparison, changed: &ArtifactReinterpretation) -> String {
    let space = |c: &VersionChange| reinterpreted(&format!("space {of}"), c.pinned, c.now);
    let compared = |c: &VersionChange| {
        reinterpreted(&format!("comparison {}", comparison(by)), c.pinned, c.now)
    };
    match changed {
        ArtifactReinterpretation::Space(c) => space(c),
        ArtifactReinterpretation::Comparison(c) => compared(c),
        ArtifactReinterpretation::Both {
            space: s,
            comparison: c,
        } => {
            format!("{}; {}", space(s), compared(c))
        }
    }
}

/// A comparison as a person reads it: `bytes`, or `lines` with the prefixes it
/// leaves out.
fn comparison(comparison: &Comparison) -> String {
    let ignored: Vec<&str> = comparison.ignored().map(|p| p.as_str()).collect();
    if ignored.is_empty() {
        comparison.kind_word().to_owned()
    } else {
        format!(
            "{} (ignoring {})",
            comparison.kind_word(),
            ignored.join(" ")
        )
    }
}

#[cfg(test)]
mod tests {
    use whyshelf_core::domain::id::EntityId;
    use whyshelf_core::domain::nonempty::NonEmptyVec;

    use super::*;

    /// Each way an upstream does not stand as a settled approval has words of its own,
    /// as the model tells the groups apart: no two alike.
    #[test]
    fn each_way_an_upstream_does_not_stand_as_a_settled_approval_has_its_own_words() {
        let id: EntityId = "01900000-0000-7000-8000-000000000001".parse().unwrap();
        let successors = NonEmptyVec::new(DocId::new(id), vec![]);
        let refused = |r| UpstreamStatus::Unapproved(Unapproved::Refused(r));
        let words = [
            (
                UpstreamStatus::Unapproved(Unapproved::Pending),
                "pending (no decision stands about it)",
            ),
            (
                UpstreamStatus::Unseconded,
                "unseconded (its approval awaits the approvals of other names its rule asks for)",
            ),
            (
                UpstreamStatus::Unapproved(Unapproved::Superseded { successors }),
                "deprecated; follow its successor",
            ),
            (refused(Refused::Unreplaced), "deprecated with no successor"),
            (refused(Refused::Denied), "denied"),
            (refused(Refused::Retired), "retired"),
        ];
        for (status, word) in &words {
            assert_eq!(upstream_status(status), *word, "{status:?}");
        }
        let mut told: Vec<&str> = words.iter().map(|(_, word)| *word).collect();
        told.sort_unstable();
        told.dedup();
        assert_eq!(told.len(), words.len());
    }
}
