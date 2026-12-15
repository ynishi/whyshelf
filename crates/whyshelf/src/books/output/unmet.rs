//! The related approved documents a pending document has not met, in the answer of
//! `check` ([`UnmetOut`], the key `unmet`, there when `[check]` declares `unmet`), in
//! the answer of an approval that told it or refused it, and on stderr.
//!
//! Which documents they are, and whether a document is met, are the model's
//! (`whyshelf_core::domain::shelf::unmet`); this module writes them: each as a candidate
//! of `related` ([`related_doc`], the one place a candidate is written) with a sentence
//! that says the ways it can still be met ([`unmet_detail`], the one place those
//! sentences are written), and the command that shows every candidate of the pending
//! document.
//!
//! "The pending document" here names the document whose list is made, as in the model:
//! a pending one for `check`, one never approved (a denied one included) at its
//! approval.

use schemars::JsonSchema;
use serde::Serialize;
use whyshelf_core::app::shelf::Names;
use whyshelf_core::domain::shelf::schema::{EntryName, FaultSeverity};
use whyshelf_core::domain::shelf::unmet::{
    NameMiss, NamedMiss, UnmetCheck, UnmetEntry, UnmetOf, UnmetTold, Way,
};

use super::next::{RelatedAgain, RelatedAgainAsk, after_related_cut};
use super::related::{RelatedDocOut, related_doc};
use super::words::plural;
use super::{DocRef, Namer, NextRoot};

/// A pending document that has not met some related approved documents, or whose field
/// of documents read and found unrelated names something that is no document.
#[derive(Debug, Serialize, JsonSchema)]
pub struct UnmetOut {
    /// The pending document.
    pub doc: DocRef,
    /// The command that shows every approved document related to it and every word each
    /// shares, as typed and carrying the run's `--root`; none when the root is no text.
    pub command: Option<String>,
    /// The approved documents among its first `candidates` (as `[check] unmet` says) that
    /// it has not met, in the order of `related`: each as a candidate of `related` is
    /// given, with a sentence (`detail`) that says what it may write to meet it. A
    /// document is met when the pending document links to it, whatever the link means,
    /// or names it in its field of documents read and found unrelated; a link from the
    /// approved document to the pending one meets nothing.
    pub unmet: Vec<UnmetDocOut>,
    /// The items of its field of documents read and found unrelated that name no
    /// document, in the order written, each with why. They fail nothing at any strength.
    pub names_nothing: Vec<NameMissOut>,
}

/// An approved document a pending document has not met: a candidate as `related` gives
/// it, and what the pending document may write to meet it.
#[derive(Debug, Serialize, JsonSchema)]
pub struct UnmetDocOut {
    /// The candidate, as an entry of `related` has it.
    #[serde(flatten)]
    pub candidate: RelatedDocOut,
    /// A sentence for a person: what has not been met, and what meets it. No command
    /// writes it.
    pub detail: String,
}

/// An item of the field of documents read and found unrelated that names no document.
#[derive(Debug, Serialize, JsonSchema)]
pub struct NameMissOut {
    /// The item, as written.
    pub written: String,
    /// Why it names no document: `no_document`, `ambiguous`, `no_file`, `unreadable`,
    /// `itself` or `not_a_reference`.
    pub why: &'static str,
    /// A sentence for a person.
    pub detail: String,
}

/// The entries of `check` for the pending documents with something to say: each with the
/// command that asks `related` again for all of its candidates (`root` is the `--root`
/// the run had). `field` is the one `[check] unmet` names.
pub(super) fn unmet_out(
    check: &UnmetCheck,
    field: &EntryName,
    names: &Names,
    root: NextRoot<'_>,
) -> Vec<UnmetOut> {
    let namer = Namer(names);
    check
        .entries
        .iter()
        .map(|entry| unmet_entry_out(entry, field, &namer, root))
        .collect()
}

/// The list of one pending document, as the answer writes it: the one writer of an
/// entry, for `check`, for an approval that told it and for the error that refused it.
fn unmet_entry_out(
    entry: &UnmetEntry,
    field: &EntryName,
    namer: &Namer<'_>,
    root: NextRoot<'_>,
) -> UnmetOut {
    let p = namer.label(entry.doc);
    UnmetOut {
        doc: namer.doc(entry.doc),
        command: after_related_cut(
            RelatedAgainAsk {
                what: RelatedAgain::Doc {
                    id: entry.doc,
                    key: namer.0.key_of(entry.doc),
                },
                places: &[],
            },
            root,
        )
        .into_iter()
        .next(),
        unmet: entry
            .unmet
            .iter()
            .map(|pair| UnmetDocOut {
                candidate: related_doc(&pair.related, pair.standing, namer, false).0,
                detail: unmet_detail(
                    &p,
                    &namer.label(pair.related.id()),
                    &pair.of,
                    field.as_str(),
                ),
            })
            .collect(),
        names_nothing: entry
            .names_nothing
            .iter()
            .map(|miss| name_miss(&p, field.as_str(), miss))
            .collect(),
    }
}

/// The list of a document never approved that is approved, as the answer writes it: named by
/// the keys the list carries.
pub(super) fn told_out(told: &UnmetTold, root: NextRoot<'_>) -> UnmetOut {
    let names = Names::keyed(told.keys.clone());
    unmet_entry_out(&told.entry, &told.field, &Namer(&names), root)
}

/// The line on stderr of a pending document with documents not met that does not fail at
/// `strength`: `warning:` and its sentence. None when it has none not met, or when it
/// fails: the sentence is then the fault's, or the refusal's.
pub(super) fn pair_line(
    namer: &Namer<'_>,
    entry: &UnmetEntry,
    strength: FaultSeverity,
) -> Option<String> {
    (!entry.unmet.is_empty() && !entry.fails(strength))
        .then(|| format!("warning: {}", unmet_sentence(namer, entry)))
}

/// The lines on stderr of the items of a field that name no document, in the order
/// written, whatever the strength: `warning:` and the sentence of each. `field` is the
/// name `[check] unmet` gives the field.
pub(super) fn miss_lines(namer: &Namer<'_>, field: &str, entry: &UnmetEntry) -> Vec<String> {
    let p = namer.label(entry.doc);
    entry
        .names_nothing
        .iter()
        .map(|miss| format!("warning: {}", miss_sentence(&p, field, miss)))
        .collect()
}

/// The sentence of a pair, with the ways it can be met: the one place it is written.
/// `p` is the pending document, `a` the approved document, `field` the name `[check]
/// unmet` gives the field of documents read and found unrelated.
///
/// The ways come from the model (`UnmetOf`, informs first, then depends, then
/// replaces): a link of the pending document to the approved one, which `check` takes
/// as met whatever it means; then to edit the approved document, approve it again and
/// link or name it; then to name it in the field; then to deprecate it. A pending
/// document whose book has no link to the approved one's has no link to write: the
/// field is then its one way, said once with the edit as what may come first, and
/// then to deprecate it.
pub(super) fn unmet_detail(p: &str, a: &str, of: &UnmetOf, field: &str) -> String {
    let links: Vec<String> = of
        .ways
        .iter()
        .map(|way| match way {
            Way::Link { name, means } => format!("under `{name}` ({})", means.word()),
            Way::Replace { name } => {
                format!("under `{name}` and then deprecate {a} with {p} as its successor")
            }
        })
        .collect();
    let mut ways = Vec::new();
    if links.is_empty() {
        // Naming it in the field is then the one way to meet it, edited or not: said
        // once, with the edit as what may come first.
        ways.push(format!(
            "name it under `{field}` in {p}, editing {a} and approving it again first where it needs it"
        ));
    } else {
        ways.push(format!("link to it from {p} {}", links.join(", or ")));
        ways.push(format!(
            "edit {a}, approve it again and then link to it from {p} or name it under `{field}` in {p}"
        ));
        ways.push(format!("name it under `{field}` in {p}"));
    }
    ways.push(format!("deprecate {a}"));
    format!("{p} has not met {a}: {}", ways.join("; or "))
}

/// The sentence of a pending document with documents not met, for the line of `check` on
/// stderr (where it counts at `warn`) and the `detail` of its fault (where it counts at
/// `error`): the one place it is written.
pub(super) fn unmet_sentence(namer: &Namer<'_>, entry: &UnmetEntry) -> String {
    let count = entry.unmet.len();
    let listed: Vec<String> = entry
        .unmet
        .iter()
        .map(|pair| namer.label(pair.related.id()))
        .collect();
    format!(
        "{} has not met {count} related approved document{}: {} (see `unmet` in the answer)",
        namer.label(entry.doc),
        plural(count),
        listed.join(", ")
    )
}

/// The sentence of an item that names no document, with the document that writes it:
/// the one place it is written, for the line of `check` on stderr and the `detail` of
/// its entry.
fn miss_sentence(p: &str, field: &str, miss: &NameMiss) -> String {
    let reason = match miss.why {
        NamedMiss::NoDocument => "no document has it",
        NamedMiss::Ambiguous => "more than one document has it",
        NamedMiss::NoFile => "the ledger knows it and no file holds it",
        NamedMiss::Unreadable => "a file writes it and its identity cannot be read",
        NamedMiss::Itself => "it is the document itself",
        NamedMiss::NotAReference => {
            "it is no key, `<book>:<key>` or whole identity (a short identity is not read)"
        }
    };
    format!(
        "{p} names `{}` under `{field}`, which names no document: {reason}",
        miss.written
    )
}

fn name_miss(p: &str, field: &str, miss: &NameMiss) -> NameMissOut {
    NameMissOut {
        written: miss.written.to_string(),
        why: miss.why.word(),
        detail: miss_sentence(p, field, miss),
    }
}
