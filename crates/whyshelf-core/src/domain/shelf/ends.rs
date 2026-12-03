//! The rows of an answer about two ends of a change: the one place their identities
//! are taken, so that [`impact`](super::impact), its read backwards and
//! [`contrast`](super::contrast) answer for the same documents.

use std::collections::BTreeSet;

use crate::domain::id::DocId;

use super::freshness::Assessment;

/// The identities of the rows: every one the standings of an end list (the ledger's
/// subjects, and the identities of the shelf's valid and readable invalid files),
/// each once. An end that was not read (its declaration cannot be used) is not
/// given.
pub(crate) fn rows_of<'a>(ends: impl IntoIterator<Item = &'a Assessment>) -> BTreeSet<DocId> {
    ends.into_iter()
        .flat_map(|end| end.standings().keys().copied())
        .collect()
}
