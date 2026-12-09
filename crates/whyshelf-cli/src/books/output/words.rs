//! The words more than one answer writes the same way: a plural, a problem of the
//! declaration, a text as a word of a shell, what an artifact is now, the word of
//! a standing, how strongly an approval does not hold, whether one holds at an end of a
//! change and what the change made of it, whether the content of a document is the same
//! at two revisions, how a change reaches a document and how one
//! is inside the reach, why an upstream holds an approval back, which approval by name
//! an origin is told of, what carrying out a settlement does, why
//! a link cannot be followed to what it names, how many names read an approval, and
//! who ran the command that made a record.

use schemars::JsonSchema;
use serde::Serialize;
use whyshelf_core::app::shelf::LeftOutKind;
use whyshelf_core::domain::actor::{Actor, Attribution};
use whyshelf_core::domain::shelf::artifact::{ArtifactState, NotOfSourcesWhy, Untold};
use whyshelf_core::domain::shelf::contrast::Content;
use whyshelf_core::domain::shelf::doc::Unfollowed;
use whyshelf_core::domain::shelf::freshness::{
    FreshnessLevel, Holding, HoldsAs, Severity, StandingKind,
};
use whyshelf_core::domain::shelf::impact::{Made, Sides};
use whyshelf_core::domain::shelf::ledger::ReaderCount;
use whyshelf_core::domain::shelf::order::Hold;
use whyshelf_core::domain::shelf::schema::SchemaProblem;
use whyshelf_core::domain::shelf::settle::{Approval, EffectExpiry, EffectScope, EffectWrites};
use whyshelf_core::domain::shelf::within::{InsideBy, Witness};

/// Who ran the command that made a record, as every answer that shows the record's
/// actor shows it beside it: null when the actor ran it. The one place it is written.
pub(super) fn ran_by(by: &Attribution) -> Option<String> {
    by.ran_by().map(|name: &Actor| name.as_str().to_owned())
}

/// `s` unless the number is one.
pub(super) fn plural(count: usize) -> &'static str {
    if count == 1 { "" } else { "s" }
}

/// What could not be read, counted, as the warnings of `reach` and `units` say it: the
/// documents whose links cannot be read, the files left in a merge conflict that may
/// hold a document of the answer, and the files whose identity cannot be read, a count
/// of none left unsaid. The one place the three phrases are written; each warning
/// writes what they may do.
pub(super) fn unread(invalid: usize, sided: usize, unreadable: usize) -> String {
    let mut parts = Vec::new();
    if invalid > 0 {
        parts.push(format!(
            "{invalid} document{} whose links cannot be read",
            plural(invalid)
        ));
    }
    if sided > 0 {
        parts.push(format!(
            "{sided} file{} left in a merge conflict",
            plural(sided)
        ));
    }
    if unreadable > 0 {
        parts.push(format!(
            "{unreadable} file{} whose identity cannot be read",
            plural(unreadable)
        ));
    }
    parts.join(" and ")
}

/// A problem of the declaration as every answer gives it: its text, then the text
/// of each reason under it (`Error::source`), joined by `: `, so a problem that
/// keeps its reason as a source (a comparison that is none, a directory that is no
/// relative path) says why. The one place a problem of the declaration is written.
pub(super) fn schema_problem(problem: &SchemaProblem) -> String {
    let mut text = problem.to_string();
    let mut source = std::error::Error::source(problem);
    while let Some(cause) = source {
        text.push_str(": ");
        text.push_str(&cause.to_string());
        source = cause.source();
    }
    text
}

/// A text as one word of a POSIX shell: as it is when it holds nothing the shell
/// reads, otherwise in single quotes (a `'` in it as `'\''`).
pub(super) fn shell_word(text: &str) -> String {
    let plain = !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-+,:@%=".contains(c));
    if plain {
        text.to_owned()
    } else {
        format!("'{}'", text.replace('\'', r"'\''"))
    }
}

/// Why a name cannot be told now, by its kind (`kind`): what the adapter said
/// (`told`), no answer (`no_answer`), not asked for the comparison (`not_asked`), no
/// name of the space (`not_a_name`), or what it read is not of its sources
/// (`not_of_sources`), which alone says what was read, the reason and what to do.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum UntoldOut {
    /// The adapter said it cannot tell (`why` says why).
    Told,
    /// The adapter gave no answer for the name.
    NoAnswer,
    /// The adapter was not asked for the link's comparison.
    NotAsked,
    /// The text is no name of the space.
    NotAName,
    /// What the adapter read is derived from the sources of its answers and is not of
    /// them as they are.
    NotOfSources {
        /// What it read, as the adapter says it (the built docs at a directory).
        read: String,
        /// How it is not of the sources.
        #[serde(flatten)]
        reason: ReasonOut,
        /// What a person may do, as the adapter says it.
        hint: String,
    },
}

/// How what an adapter read is not of its sources (`reason`): a file that differs
/// from its copy (`differs`, with `file`), a copy of a file that is not there
/// (`gone`, with `file`), no copy of the sources (`no_trace`), or what could not be
/// read to hold it against them (`unread`, with `what`).
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum ReasonOut {
    /// A file of the sources differs from the copy of it.
    Differs {
        /// The file, as a path of the project.
        file: String,
    },
    /// A copy of a file the sources do not have.
    Gone {
        /// The file, where the sources would have it.
        file: String,
    },
    /// No copy of the sources, or none that can be laid beside a file of them.
    NoTrace,
    /// What could not be read, or was past a bound.
    Unread {
        /// Why, as the adapter says it.
        what: String,
    },
}

/// The kind of why a name cannot be told, as `unknown` of `check` and `stale` writes
/// it: the one place an [`Untold`] is made into the words of an answer. The match is
/// exhaustive, so a new kind does not build until it has its words.
pub(super) fn untold_out(why: &Untold) -> UntoldOut {
    match why {
        Untold::Said(_) => UntoldOut::Told,
        Untold::NoAnswer => UntoldOut::NoAnswer,
        Untold::NotAsked => UntoldOut::NotAsked,
        Untold::NotAName(_) => UntoldOut::NotAName,
        Untold::NotOfSources(not) => UntoldOut::NotOfSources {
            read: not.read().to_owned(),
            reason: match not.why() {
                NotOfSourcesWhy::Differs { file } => ReasonOut::Differs {
                    file: file.to_string(),
                },
                NotOfSourcesWhy::Gone { file } => ReasonOut::Gone {
                    file: file.to_string(),
                },
                NotOfSourcesWhy::NoTrace => ReasonOut::NoTrace,
                NotOfSourcesWhy::Unread(what) => ReasonOut::Unread {
                    what: what.to_string(),
                },
            },
            hint: not.hint().to_owned(),
        },
    }
}

/// The word for what an artifact is now: `present`, `absent` or `unknown`.
pub(super) fn state_word(state: &ArtifactState) -> &'static str {
    match state {
        ArtifactState::Present(_) => "present",
        ArtifactState::Absent => "absent",
        ArtifactState::Unknown(_) => "unknown",
    }
}

/// The word of a standing: the one place the words are written. The match is
/// exhaustive, so a new kind does not build until it has a word. `status --standing`
/// reads a word back over [`StandingKind::ALL`], so what is printed is what can be
/// asked.
pub fn standing(kind: StandingKind) -> &'static str {
    match kind {
        StandingKind::Pending => "pending",
        StandingKind::Denied => "denied",
        StandingKind::Deprecated => "deprecated",
        StandingKind::Retired => "retired",
        StandingKind::Approved(FreshnessLevel::Fresh) => "fresh",
        StandingKind::Approved(FreshnessLevel::Awaiting) => "awaiting",
        StandingKind::Approved(FreshnessLevel::Expired) => "expired",
        StandingKind::Approved(FreshnessLevel::Stale) => "stale",
        StandingKind::Approved(FreshnessLevel::Broken) => "broken",
    }
}

/// The word of whether an approval holds at one end of a change: the one place the
/// words are written. The match is exhaustive, so a new holding does not build until
/// it has a word.
pub(super) fn holding_word(holding: &Holding) -> &'static str {
    match holding {
        Holding::NotThere => "not_there",
        Holding::Pending => "pending",
        Holding::Against(_) => "against",
        Holding::Holds(_) => "holds",
        Holding::CannotTell { .. } => "cannot_tell",
        Holding::DoesNotHold { .. } => "does_not_hold",
    }
}

/// The level beside a holding: how one that holds holds, the decision against one,
/// how strongly one does not hold, in the words of a standing and a severity.
pub(super) fn holding_level(holding: &Holding) -> Option<&'static str> {
    let holds = |holds_as: &HoldsAs| {
        standing(StandingKind::Approved(match holds_as {
            HoldsAs::Fresh => FreshnessLevel::Fresh,
            HoldsAs::Awaiting => FreshnessLevel::Awaiting,
        }))
    };
    match holding {
        Holding::NotThere | Holding::Pending => None,
        Holding::Against(status) => Some(standing(StandingKind::from(*status))),
        Holding::Holds(holds_as) | Holding::CannotTell { holds_as, .. } => Some(holds(holds_as)),
        Holding::DoesNotHold { level, .. } => Some(severity(*level)),
    }
}

/// The word of whether the content of a document is the same at both sides of
/// `contrast`: the one place the words are written.
pub(super) fn content_word(content: &Content) -> &'static str {
    match content {
        Content::Same => "same",
        Content::Differs => "differs",
        Content::Unreadable(_) => "unreadable",
        Content::OnlyOneSide => "one_side",
    }
}

/// The word of what a change made of an approval: the one place the words are
/// written.
pub(super) fn made_word(made: &Made) -> &'static str {
    match made {
        Made::Yes(_) => "yes",
        Made::No => "no",
        Made::CannotTell(_) => "cannot_tell",
    }
}

/// The word of which end of a change could not tell, for `impact` read either way
/// ([`Backward::side`](whyshelf_core::domain::shelf::within::Backward::side) turns the
/// change read backwards into the change's own words first).
pub(super) fn sides_word(sides: Sides) -> &'static str {
    match sides {
        Sides::Before => "before",
        Sides::After => "after",
        Sides::Both => "both",
    }
}

/// The word of one way a change is shown to reach a document: the one place the words
/// are written.
pub(super) fn witness_word(witness: Witness) -> &'static str {
    match witness {
        Witness::AddsCause => "adds_cause",
        Witness::RemovesCause => "removes_cause",
        Witness::Decided => "decided",
        Witness::OnShelf => "on_shelf",
        Witness::Edited => "edited",
        Witness::Recorded => "recorded",
    }
}

/// The word of how a document is inside the reach before a change.
pub(super) fn inside_word(by: InsideBy) -> &'static str {
    match by {
        InsideBy::Named => "named",
        InsideBy::Reached => "reached",
    }
}

/// The word of how strongly an approval does not hold: the one place the words are
/// written.
pub(super) fn severity(severity: Severity) -> &'static str {
    match severity {
        Severity::Expired => "expired",
        Severity::Stale => "stale",
        Severity::Broken => "broken",
    }
}

/// The word for why an upstream holds an approval back: the one place the words are
/// written, for the approvals a run leaves out and the upstreams a unit waits on.
pub(super) fn hold_word(hold: Hold) -> &'static str {
    match hold {
        Hold::Broken => "broken",
        Hold::Pending => "pending",
        Hold::Stale => "stale",
        Hold::Awaiting => "awaiting",
        Hold::LeftOut => "left_out",
    }
}

/// The word of the kind of a reason a run left a document out, as the answer writes it
/// (`reason` of a document left out, and the keys of `summary.left_out`): the one place
/// the words are written. The match is exhaustive, so a new kind does not build until it
/// has a word.
pub(super) fn left_out_word(kind: LeftOutKind) -> &'static str {
    match kind {
        LeftOutKind::Broken => "broken",
        LeftOutKind::Refused => "refused",
        LeftOutKind::StandsOn => "stands_on",
        LeftOutKind::Repeats => "repeats",
        LeftOutKind::SecondReading => "second_reading",
        LeftOutKind::NotAdmitted => "not_admitted",
    }
}

/// The word of which approval by name `stale` tells of, as a value of an answer: the
/// one place the words are written. The model's [`Approval`] has no serde, and these
/// words are the answer's, so the model's value is turned into them here. The match is
/// exhaustive, so a new kind does not build until it has a word.
pub(super) fn approve_word(approval: &Approval) -> &'static str {
    match approval {
        Approval::Pending(_) => "pending",
        Approval::AsAnother(_) => "as_another",
        Approval::Until(_) => "until",
    }
}

/// The phrase of which approval by name `stale` tells of, as a line a person
/// reads: the one place the phrases are written, beside [`approve_word`], whose kinds
/// they say.
pub(super) fn approve_phrase(approval: &Approval) -> &'static str {
    match approval {
        Approval::Pending(_) => "as pending",
        Approval::AsAnother(_) => "by another name",
        Approval::Until(_) => "with a new expiry",
    }
}

/// The word of what carrying out a settlement acts on, as `steps` of `stale` writes
/// it: the one place the words are written. The match is exhaustive, so a new scope
/// does not build until it has a word.
pub(super) fn scope_word(scope: EffectScope) -> &'static str {
    match scope {
        EffectScope::OneDoc => "one_doc",
        EffectScope::OneArtifact => "one_artifact",
        EffectScope::EveryStale => "every_stale",
        EffectScope::EveryMissingName => "every_missing_name",
        EffectScope::NamedRecords => "named_records",
        EffectScope::EverySurplusExemption => "every_surplus_exemption",
    }
}

/// The word of what carrying out a settlement writes, beside [`scope_word`].
pub(super) fn writes_word(writes: EffectWrites) -> &'static str {
    match writes {
        EffectWrites::Nothing => "nothing",
        EffectWrites::SameMeaning => "same_meaning",
        EffectWrites::Moved => "moved",
        EffectWrites::Approvals => "approvals",
        EffectWrites::Withdrawal => "withdrawal",
        EffectWrites::Exemption => "exemption",
    }
}

/// The word of what carrying out a settlement does to an expiry, beside
/// [`scope_word`].
pub(super) fn expiry_word(expiry: EffectExpiry) -> &'static str {
    match expiry {
        EffectExpiry::Untouched => "untouched",
        EffectExpiry::Given => "given",
        EffectExpiry::Dropped => "dropped",
    }
}

/// The word for why a link cannot be followed to the document it names: the one place
/// the words are written. The match is exhaustive, so a new reason does not build until
/// it has a word.
pub(super) fn unfollowed(why: Unfollowed) -> &'static str {
    match why {
        Unfollowed::TargetInvalid => "invalid",
        Unfollowed::Ambiguous => "ambiguous",
    }
}

/// The word of how many names read an approval: the one place the words are
/// written. The match is exhaustive, so a new count does not build until it has a
/// word. `status --readers` reads a word back over [`ReaderCount::ALL`], so what is
/// printed is what can be asked.
pub fn readers(count: ReaderCount) -> &'static str {
    match count {
        ReaderCount::Nobody => "nobody",
        ReaderCount::One => "one",
        ReaderCount::Several => "several",
    }
}
