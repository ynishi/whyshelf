//! The use case that raises the pins whose hash is the same under this build's
//! interpretation: `judge reinterpret`.
//!
//! A pin keeps the version of the interpretation its hash was made under. When
//! whyshelf's rule changes and the hash it makes now is the one pinned, the pin is
//! fresh, and stays of the older version: a later edit of its content would then be
//! told as a change of the rule. This use case writes, for each approval that stands
//! with such pins, one declaration that raises them
//! ([`Reinterpreted`](crate::domain::shelf::ledger::Reinterpreted)). Which pins are
//! such is drift's answer ([`Ledger::reinterpretable`]); nothing here compares a
//! version. The approval is not written again, so who made it, why, when it lapses
//! and who read it are as they were.
//!
//! ```text
//!   load ──► Ledger::reinterpretable (Edit::Same, older) ──► of the documents named, or all
//!     none ──► nothing written (no actor asked)
//!     some ──► actor ──► Reinterpretable::declare (one per approval) ──► Loaded::take ──► write
//! ```
//!
//! [`Ledger::reinterpretable`]: crate::domain::shelf::ledger::Ledger::reinterpretable

use std::collections::BTreeSet;

use crate::domain::id::DocId;
use crate::domain::shelf::doc::DocKey;
use crate::domain::shelf::ledger::{Record, Reinterpreted};
use crate::domain::shelf::lookup::Reference;

use super::ShelfApp;
use super::attribution::AttributionAsk;
use super::error::ShelfError;
use super::load::load;
use super::ports::{IdSource, ShelfPort, ShelfWrite, port};
use super::read::identity;

/// A request to raise the pins whose hash is the same under this build's
/// interpretation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReinterpretRequest {
    /// The documents whose approvals' pins to raise; every approval that stands when
    /// none is named.
    pub references: Vec<Reference>,
    /// Who declares it, and who runs the command.
    pub by: AttributionAsk,
}

/// One declaration of a reinterpretation written, with the document its approval is
/// about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReinterpretedOne {
    /// The declaration.
    pub record: Reinterpreted,
    /// The approved document.
    pub subject: DocId,
    /// Its key, when it is valid.
    pub key: Option<DocKey>,
}

impl<P: ShelfWrite> ShelfApp<P> {
    /// Raise the pins of the approvals that stand (of the documents named, or all)
    /// whose hash is the same under this build's interpretation and was made under an
    /// older one: one declaration for each approval, all written or none. With nothing
    /// to raise, nothing is written and no actor is asked.
    ///
    /// Refused (nothing written): a reference that names nothing, a ledger with a
    /// record of a newer form than this whyshelf reads ([`ShelfError::NewerRecords`]),
    /// and a name the rules of who may decide do not admit to declare a
    /// reinterpretation ([`ShelfError::NotAdmitted`]).
    pub async fn reinterpret(
        &mut self,
        request: ReinterpretRequest,
    ) -> Result<Vec<ReinterpretedOne>, ShelfError> {
        // A write: what the load told is not carried.
        let mut loaded = load(&self.ports).await?.answer;
        let mut named: BTreeSet<DocId> = BTreeSet::new();
        for reference in &request.references {
            named.insert(identity(&loaded, reference)?);
        }
        let raised: Vec<_> = loaded
            .ledger
            .reinterpretable(&loaded.shelf)
            .into_iter()
            .filter(|one| named.is_empty() || named.contains(&one.subject()))
            .collect();
        if raised.is_empty() {
            return Ok(Vec::new());
        }
        let by = self.attribution(request.by).await?;
        let mut taken = Vec::with_capacity(raised.len());
        let mut written = Vec::with_capacity(raised.len());
        for one in raised {
            let id = self
                .ports
                .ids()
                .new_judgement_id()
                .await
                .map_err(port(ShelfPort::Ids))?;
            let subject = one.subject();
            let record = one.declare(id, by.clone(), loaded.now)?;
            taken.push(loaded.take(Record::Reinterpreted(record.clone()))?);
            written.push(ReinterpretedOne {
                record,
                subject,
                key: loaded.shelf.doc(subject).map(|doc| doc.key().clone()),
            });
        }
        self.write(&taken).await?;
        Ok(written)
    }
}
