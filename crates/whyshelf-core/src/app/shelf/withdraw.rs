//! The use case that withdraws records by their identity: `judge withdraw`.
//!
//! `judge revoke <ref>` withdraws the decision that stands about a document. A
//! declaration that an edit keeps the meaning stands about no document's status, and
//! an older decision may be the one to take back, so a record can also be withdrawn
//! by its identity (the `id` of the record, which every answer that names a record
//! shows). Each identity is checked by [`Ledger::check_withdraw`]; one revocation
//! withdraws them all, or nothing is written.
//!
//! `judge withdraw --surplus` ([`withdraw_surplus`](ShelfApp::withdraw_surplus))
//! withdraws, with one revocation, the exemptions that need no decision of a person to
//! withdraw: those [`ExemptionGroup::surplus`] names, of every group of the shelf,
//! documents and artifacts alike. It reads the shelf as `check` does
//! ([`cover_reading`](super::load::cover_reading)), so that what `check` tells to be
//! withdrawn is what it withdraws, and decides nothing itself.
//!
//! ```text
//!   cover_reading ──► CoverAssessment ──► ExemptionGroup::surplus (each group)
//!                                              │  none: SurplusWithdrawn::Nothing, nothing written
//!                                              v
//!   Ledger::check_withdraw (each) ──► Revocation, one ──► Loaded::take ──► written
//! ```
//!
//! [`Ledger::check_withdraw`]: crate::domain::shelf::ledger::Ledger::check_withdraw
//! [`ExemptionGroup::surplus`]: crate::domain::shelf::coverage::ExemptionGroup::surplus

use std::collections::BTreeSet;

use crate::domain::nonempty::{NonBlank, NonEmptySet, NonEmptyVec};
use crate::domain::shelf::coverage::Surplus;
use crate::domain::shelf::ledger::{ExemptOf, JudgementId, Record, Revocation};

use super::ShelfApp;
use super::attribution::AttributionAsk;
use super::error::ShelfError;
use super::load::{CoverRead, cover_reading, load};
use super::ports::{IdSource, ShelfPort, ShelfWrite, port};
use super::report::Names;

/// A request to withdraw records by their identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WithdrawRequest {
    /// The records to withdraw.
    pub records: Vec<JudgementId>,
    /// Why. Required.
    pub reason: NonBlank,
    /// Who withdraws them, and who runs the command.
    pub by: AttributionAsk,
}

impl<P: ShelfWrite> ShelfApp<P> {
    /// Withdraw the records named, with one revocation, and append it.
    ///
    /// Refused (nothing written): a record that is no decision or declaration of the
    /// ledger, or one already withdrawn, and a name the rules of who may decide do not
    /// admit to revoke a record named in that record's book
    /// ([`ShelfError::NotAdmitted`]), and a ledger with a record of a newer form than
    /// this whyshelf reads ([`ShelfError::NewerRecords`]). A record those rules do not admit can be
    /// withdrawn, by a name they admit to revoke. An empty list is
    /// [`ShelfError::NothingRequested`].
    pub async fn withdraw(&mut self, request: WithdrawRequest) -> Result<Record, ShelfError> {
        // A write: what the load told is not carried.
        let mut loaded = load(&self.ports).await?.answer;
        for id in &request.records {
            loaded.ledger.check_withdraw(*id)?;
        }
        let targets = NonEmptySet::from_set(request.records.into_iter().collect::<BTreeSet<_>>())
            .map_err(|_| ShelfError::NothingRequested)?;
        let by = self.attribution(request.by).await?;
        let id = self
            .ports
            .ids()
            .new_judgement_id()
            .await
            .map_err(port(ShelfPort::Ids))?;
        let record =
            Record::Revocation(Revocation::new(id, targets, by, loaded.now, request.reason));
        let taken = loaded.take(record)?;
        self.write([&taken]).await?;
        Ok(taken.admitted().record().clone())
    }

    /// Withdraw, with one revocation, every exemption of the shelf that is surplus
    /// ([`ExemptionGroup::surplus`], of each group), and append it.
    ///
    /// The shelf is read as `check` reads it, with the names every selection takes now
    /// asked of the adapters: a surplus that is not told by `check` is not withdrawn,
    /// and the next `check` does not say the notices of what was withdrawn. The rules
    /// of who may decide are the ones of [`withdraw`](Self::withdraw): a name they do
    /// not admit to revoke in the book of an exemption is [`ShelfError::NotAdmitted`],
    /// and nothing is written, as it is for a ledger with a record of a newer form
    /// ([`ShelfError::NewerRecords`]). A declaration that is not sound is
    /// [`ShelfError::Schema`]: nothing is written.
    ///
    /// Nothing to withdraw is [`SurplusWithdrawn::Nothing`], which writes nothing and
    /// is no error, as an empty run of `judge approve --stale` is none.
    ///
    /// [`ExemptionGroup::surplus`]: crate::domain::shelf::coverage::ExemptionGroup::surplus
    pub async fn withdraw_surplus(
        &mut self,
        request: WithdrawSurplusRequest,
    ) -> Result<SurplusWithdrawn, ShelfError> {
        // A write: what the load told is not carried.
        let CoverRead {
            mut loaded,
            assessment,
            ..
        } = match cover_reading(&self.ports).await? {
            Ok(read) => read,
            Err(problems) => return Err(ShelfError::Schema(problems)),
        };
        let withdrawn: Vec<WithdrawnExemption> = assessment
            .cover()
            .exemptions()
            .flat_map(|group| {
                group
                    .surplus()
                    .into_iter()
                    .map(move |surplus| WithdrawnExemption {
                        of: group.of().clone(),
                        surplus,
                    })
            })
            .collect();
        let Ok(withdrawn) = NonEmptyVec::from_vec(withdrawn) else {
            return Ok(SurplusWithdrawn::Nothing);
        };
        let targets = NonEmptySet::new(
            withdrawn.first().surplus.id(),
            withdrawn.iter().map(|one| one.surplus.id()),
        );
        for id in targets.iter() {
            loaded.ledger.check_withdraw(*id)?;
        }
        let by = self.attribution(request.by).await?;
        let id = self
            .ports
            .ids()
            .new_judgement_id()
            .await
            .map_err(port(ShelfPort::Ids))?;
        let record =
            Record::Revocation(Revocation::new(id, targets, by, loaded.now, request.reason));
        let taken = loaded.take(record)?;
        self.write([&taken]).await?;
        Ok(SurplusWithdrawn::Withdrawn {
            record: id,
            withdrawn,
            names: loaded.names(),
        })
    }
}

/// A request to withdraw every exemption that is surplus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WithdrawSurplusRequest {
    /// Why, for the one revocation. Required.
    pub reason: NonBlank,
    /// Who withdraws them, and who runs the command.
    pub by: AttributionAsk,
}

/// One exemption a run of `judge withdraw --surplus` withdrew.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WithdrawnExemption {
    /// What it is of: the subject, and the covering link.
    pub of: ExemptOf,
    /// The exemption, and why it was surplus.
    pub surplus: Surplus,
}

/// What a run of `judge withdraw --surplus` did.
// One per run, answered once; boxing what was withdrawn would add an allocation and
// a deref for nothing.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SurplusWithdrawn {
    /// No exemption is surplus: nothing was written.
    Nothing,
    /// The exemptions that are surplus, withdrawn with one revocation.
    Withdrawn {
        /// The revocation.
        record: JudgementId,
        /// What it withdrew, in the order of the subject and the link, and in each
        /// group of the identity.
        withdrawn: NonEmptyVec<WithdrawnExemption>,
        /// The keys of the documents, for the documents the exemptions are of.
        names: Names,
    },
}
