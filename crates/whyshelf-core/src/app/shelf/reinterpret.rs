//! The use case that raises the pins whose hash holds under this build's
//! interpretation: `judge reinterpret`.
//!
//! A pin keeps the version of the interpretation its hash was made under. When
//! whyshelf's rule changes and the hash it makes now is the one pinned, the pin is
//! fresh, and stays of the older version: a later edit of its content would then be
//! told as a change of the rule. When the rule of a space changes and the hash differs,
//! the space may keep the version the pin was made under: the hash that version makes
//! of the content now is set beside the hash pinned, and when it is the same (or
//! declared to keep the meaning) the content did not change since the approval. This
//! use case writes, for each approval that stands with such pins, one declaration that
//! raises them ([`Reinterpreted`](crate::domain::shelf::ledger::Reinterpreted)), and,
//! when it raises the space of an artifact pin, the record of the hashes under the
//! version raised to
//! ([`ReinterpretedHashes`](crate::domain::shelf::ledger::ReinterpretedHashes)), written
//! first. Which pins are such, and which stay stale and why, is the domain's answer
//! ([`Ledger::reinterpretation`]); nothing here compares a version or a hash. The
//! approval is not written again, so who made it, why, when it lapses and who read it
//! are as they were.
//!
//! ```text
//!   load ─► Ledger::earlier_asks ─► EarlierSource::resolve_earlier (none asked: not called)
//!        ─► Ledger::reinterpretation ─► of the documents named, or all
//!     nothing to raise ─► nothing asked, nothing made (both modes)
//!     some ─► actor ─► two ids and Reinterpretable::declare (one per approval)
//!          ─► Loaded::take (the declaration, then its record of hashes)
//!          ─► Write: written, each record of hashes before its declaration
//!             DryRun: nothing written
//! ```
//!
//! `--dry-run` and the run that writes are this one function: both ask who acts, make
//! the identities and the records, and take them on the ledger, so a dry run is refused
//! where the write would be and shows the records the write would write; only the write
//! is left out.
//!
//! [`Ledger::reinterpretation`]: crate::domain::shelf::ledger::Ledger::reinterpretation

use std::collections::BTreeSet;

use crate::domain::id::DocId;
use crate::domain::nonempty::NonEmptyVec;
use crate::domain::shelf::artifact::EarlierReadings;
use crate::domain::shelf::doc::DocKey;
use crate::domain::shelf::ledger::{Declared, KeptPin, PinRaise, Record, Reinterpretation};
use crate::domain::shelf::lookup::Reference;

use super::ShelfApp;
use super::attribution::AttributionAsk;
use super::error::ShelfError;
use super::load::load;
use super::ports::{EarlierSource, IdSource, ShelfPort, ShelfWrite, port};
use super::read::identity;
use super::report::Names;
use super::state::Side;

/// A request to raise the pins whose hash holds under this build's interpretation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReinterpretRequest {
    /// The documents whose approvals' pins to raise; every approval that stands when
    /// none is named.
    pub references: Vec<Reference>,
    /// Who declares it, and who runs the command.
    pub by: AttributionAsk,
    /// Whether the records are written.
    pub mode: ReinterpretMode,
}

/// Whether `judge reinterpret` writes what it makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReinterpretMode {
    /// The records are written.
    Write,
    /// Everything is done as for a write, but the write (`--dry-run`).
    DryRun,
}

/// What `judge reinterpret` did, or would do with [`ReinterpretMode::DryRun`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReinterpretAnswer {
    /// The mode it ran in.
    pub mode: ReinterpretMode,
    /// The declarations written (or that would be), by the identity of their documents.
    pub raised: Vec<ReinterpretedOne>,
    /// The pins of an older version left stale, with why, in the same order.
    pub kept: Vec<KeptPin>,
    /// The keys of the valid documents, to name the documents of `kept` by.
    pub names: Names,
}

/// One declaration of a reinterpretation, with its record of hashes when it has one,
/// the pins it raises and the document its approval is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReinterpretedOne {
    /// The declaration, alone or with its record of hashes.
    pub declared: Declared,
    /// The pins it raises, each with what its hash comes to.
    pub raised: NonEmptyVec<PinRaise>,
    /// The approved document.
    pub subject: DocId,
    /// Its key, when it is valid.
    pub key: Option<DocKey>,
}

impl<P: ShelfWrite> ShelfApp<P> {
    /// Raise the pins of the approvals that stand (of the documents named, or all)
    /// that hold under this build's interpretation ([`ReinterpretAnswer`]): one
    /// declaration for each approval, with its record of hashes when it raises the space
    /// of an artifact pin, all written or none; with [`ReinterpretMode::DryRun`], the
    /// same records made and none written. With nothing to raise, nothing is made and no
    /// actor is asked. The pins left stale are answered with why.
    ///
    /// Refused (nothing written): a reference that names nothing, a reading under an
    /// earlier version that fails (`ShelfError::Port` of [`ShelfPort::Earlier`]), a
    /// ledger with a record of a newer form than this whyshelf reads
    /// ([`ShelfError::NewerRecords`]), and a name the rules of who may decide do not
    /// admit to declare a reinterpretation ([`ShelfError::NotAdmitted`]).
    pub async fn reinterpret(
        &mut self,
        request: ReinterpretRequest,
    ) -> Result<ReinterpretAnswer, ShelfError> {
        // A write: what the load told is not carried.
        let mut loaded = load(&self.ports).await?.answer;
        let mut named: BTreeSet<DocId> = BTreeSet::new();
        for reference in &request.references {
            named.insert(identity(&loaded, reference)?);
        }
        let asks = loaded.ledger.earlier_asks(&loaded.shelf);
        let earlier = if asks.is_empty() {
            EarlierReadings::new()
        } else {
            self.ports
                .earlier()
                .resolve_earlier(Side::After, &asks, loaded.shelf.schema().vouched())
                .await
                .map_err(port(ShelfPort::Earlier))?
                .answer
        };
        let Reinterpretation { raise, kept } =
            loaded
                .ledger
                .reinterpretation(&loaded.shelf, &loaded.artifacts, &earlier);
        let asked = |subject: DocId| named.is_empty() || named.contains(&subject);
        let raise: Vec<_> = raise
            .into_iter()
            .filter(|one| asked(one.subject()))
            .collect();
        let kept: Vec<KeptPin> = kept.into_iter().filter(|one| asked(one.subject)).collect();
        if raise.is_empty() {
            return Ok(ReinterpretAnswer {
                mode: request.mode,
                raised: Vec::new(),
                kept,
                names: loaded.names(),
            });
        }
        let by = self.attribution(request.by).await?;
        let mut taken = Vec::with_capacity(raise.len() * 2);
        let mut raised = Vec::with_capacity(raise.len());
        for one in raise {
            let ids = (self.new_id().await?, self.new_id().await?);
            let subject = one.subject();
            let pins = one.pins().clone();
            let declared = one.declare(ids, by.clone(), loaded.now)?;
            // The ledger accepts the declaration first, as the record of hashes names
            // it; the record of hashes is written first, so a run that stops leaves it
            // alone, which no binary reads as a raise.
            match &declared {
                Declared::Alone(declaration) => {
                    taken.push(loaded.take(Record::Reinterpreted(declaration.clone()))?);
                }
                Declared::WithHashes(declaration, hashes) => {
                    let declaration = loaded.take(Record::Reinterpreted(declaration.clone()))?;
                    let hashes = loaded.take(Record::ReinterpretedHashes(hashes.clone()))?;
                    taken.push(hashes);
                    taken.push(declaration);
                }
            }
            raised.push(ReinterpretedOne {
                declared,
                raised: pins,
                subject,
                key: loaded.shelf.doc(subject).map(|doc| doc.key().clone()),
            });
        }
        match request.mode {
            ReinterpretMode::Write => self.write(&taken).await?,
            ReinterpretMode::DryRun => {}
        }
        Ok(ReinterpretAnswer {
            mode: request.mode,
            raised,
            kept,
            names: loaded.names(),
        })
    }

    /// The identity of a new record.
    async fn new_id(&self) -> Result<crate::domain::shelf::ledger::JudgementId, ShelfError> {
        self.ports
            .ids()
            .new_judgement_id()
            .await
            .map_err(port(ShelfPort::Ids))
    }
}
