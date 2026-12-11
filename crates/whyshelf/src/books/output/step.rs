//! A step: one command that can settle an origin of `stale` or a notice of `check`
//! and `cover`, with what carrying it out does. Made in one place, by `next`
//! ([`steps`](super::next::steps)), and carried by the answer of each.

use schemars::JsonSchema;
use serde::Serialize;

/// One command that can settle an origin or a notice, with what carrying it out does.
#[derive(Debug, Serialize, JsonSchema)]
pub struct StepOut {
    /// The command, as it is typed: an item of `next`.
    pub command: String,
    /// What it does.
    pub effect: EffectOut,
}

/// The commands of `steps`, in their order: the `next` of an answer, which is the
/// commands of its `steps` and no others.
pub(super) fn next_of(steps: &[StepOut]) -> Vec<String> {
    steps.iter().map(|step| step.command.clone()).collect()
}

/// What carrying out a command of `next` does, in three words; the rule is the
/// table "What carrying one out does" on the page of the library's
/// `domain::shelf::settle`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct EffectOut {
    /// What it acts on: `one_doc`, `one_artifact`, `every_stale` (every approval of
    /// the shelf that is stale or expired, not only those of this origin),
    /// `every_missing_name` (every name of the shelf pinned with nothing behind it),
    /// `named_records` (the records named in the command) or
    /// `every_surplus_exemption` (every exemption of the shelf that needs no decision
    /// to withdraw, not only those of this notice).
    pub scope: &'static str,
    /// What it writes: `nothing`, `same_meaning` (a declaration of one edit, no
    /// approval), `moved` (a declaration of a move, no approval), `approvals`,
    /// `withdrawal` (one revocation of records) or `exemption`.
    pub writes: &'static str,
    /// What becomes of an expiry: `untouched`, `given` (a new one) or `dropped` (the
    /// approval made has none unless `--until` is given).
    pub expiry: &'static str,
}
