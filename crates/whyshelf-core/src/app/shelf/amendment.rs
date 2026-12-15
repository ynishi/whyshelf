//! The use cases of amendments: `judge amend` ([`ShelfApp::amend`]) declares that a
//! change of approved documents was meant, and `amendments`
//! ([`ShelfApp::amendments`]) reads what each amendment comes to now. A judgement
//! within an amendment is made by `judge` ([`Judgement`](super::Judgement)), which asks
//! `within` first.
//!
//! ```text
//!   references        ---- resolve -------------------> the named documents
//!   named             ---- frame_amend ---------------> an AmendFrame, or an AmendRefusal
//!   + time, actor (and who ran the command), new id, reason
//!                     ---- Amendment::new ------------> a Record
//!   record            ---- Loaded::take (Ledger::accept) -> admitted by who may decide
//!   admitted          ---- RunWrites::record ----------> the ledger (create-only)
//!   ledger with it    ---- Amended::of ----------------> its members, each with its Row
//! ```
//!
//! The application decides nothing: which documents may be named is
//! [`frame_amend`]'s, which documents an amendment reaches and how each was judged
//! within it is [`Amended::of`]'s, and whether a document may be judged within it is
//! [`Amended::member`]'s; this layer maps their answers.

use crate::domain::id::DocId;
use crate::domain::nonempty::{NonBlank, NonEmptySet, NonEmptyVec};
use crate::domain::shelf::amendment::{Amended, Membership};
use crate::domain::shelf::artifact::Listings;
use crate::domain::shelf::ledger::{Amendment, JudgementId, Ledger, Record, frame_amend};
use crate::domain::shelf::lookup::Reference;
use crate::domain::shelf::store::{Noticed, StoreNotice};

use super::ShelfApp;
use super::attribution::AttributionAsk;
use super::error::ShelfError;
use super::load::{Loaded, View, load};
use super::ports::{IdSource, ShelfPort, ShelfRead, ShelfWrite, port};
use super::read::identity;
use super::report::{Health, Names, Row};

/// A request to declare an amendment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AmendRequest {
    /// The documents changed, each approved and valid.
    pub refs: NonEmptyVec<Reference>,
    /// Why they were changed. Required.
    pub reason: NonBlank,
    /// Who declares it, and who runs the command.
    pub by: AttributionAsk,
}

/// One amendment as it comes to now, with the row of each member.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AmendedRows {
    /// The amendment, its members and how each was judged within it.
    pub amended: Amended,
    /// The row of each member, in the order of [`Amended::members`].
    pub rows: Vec<Row>,
}

/// What a declaration of an amendment wrote, and what it comes to on the ledger that
/// holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AmendReport {
    /// The amendment declared, with its members.
    pub amendment: AmendedRows,
    /// The keys of the valid documents.
    pub names: Names,
    /// What is wrong around them.
    pub health: Health,
}

/// The amendments asked for, each as it comes to now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AmendmentsReport {
    /// Each amendment, in the order of the records when none was named, else in the
    /// order named.
    pub amendments: Vec<AmendedRows>,
    /// The keys of the valid documents.
    pub names: Names,
    /// What is wrong around them.
    pub health: Health,
    /// What the run tells beside the answer ([`StoreNotice`]): not a fault, and not in
    /// `health`.
    pub notice: StoreNotice,
}

/// The declaration of an amendment `id` that stands (not revoked), or
/// [`ShelfError::NoAmendment`].
// The error is read once and ends the use case; it is not a hot path.
#[allow(clippy::result_large_err)]
pub(super) fn standing_amendment(
    ledger: &Ledger,
    id: JudgementId,
) -> Result<&Amendment, ShelfError> {
    ledger.amendment(id).ok_or(ShelfError::NoAmendment { id })
}

/// Whether `doc` may be judged within the amendment `amendment` on what is loaded (the
/// ledger the run has left): [`Amended::member`], mapped. An amendment that does not
/// stand is [`ShelfError::NoAmendment`], a document the walk does not reach
/// [`ShelfError::NotInAmendment`], and one it cannot tell of
/// [`ShelfError::AmendmentUntold`].
#[allow(clippy::result_large_err)]
pub(super) fn within(
    loaded: &Loaded,
    amendment: JudgementId,
    doc: DocId,
) -> Result<(), ShelfError> {
    let declared = standing_amendment(&loaded.ledger, amendment)?;
    match Amended::of(&loaded.shelf, &loaded.ledger, declared).member(doc) {
        Membership::Member(_) => Ok(()),
        Membership::Outside => Err(ShelfError::NotInAmendment { amendment, doc }),
        Membership::Untold(_) => Err(ShelfError::AmendmentUntold { amendment, doc }),
    }
}

/// What `amendment` comes to on what `view` read, with the row of each member.
fn rows_of(view: &View<'_>, amendment: &Amendment) -> AmendedRows {
    let amended = Amended::of(&view.loaded.shelf, &view.loaded.ledger, amendment);
    let rows = amended
        .members()
        .iter()
        .map(|member| view.row(member.id))
        .collect();
    AmendedRows { amended, rows }
}

impl<P: ShelfWrite> ShelfApp<P> {
    /// Declare that a change of the documents named was meant, with its reason, and
    /// append the declaration; answer what it comes to on the ledger that holds it: the
    /// documents it reaches, each with its row.
    ///
    /// Refused (nothing written): a reference that names no document or several, a
    /// document that is not valid or that no approval stands about
    /// ([`ShelfError::Amend`]), and a name who may decide does not admit.
    pub async fn amend(&mut self, request: AmendRequest) -> Result<AmendReport, ShelfError> {
        // A write: what the load told is not carried.
        let mut loaded = load(&self.ports).await?.answer;
        let mut named = NonEmptySet::new(identity(&loaded, request.refs.first())?, []);
        for reference in request.refs.iter().skip(1) {
            named.insert(identity(&loaded, reference)?);
        }
        let frame = frame_amend(&loaded.shelf, &loaded.ledger, named)?;
        let by = self.attribution(request.by).await?;
        let id = self
            .ports
            .ids()
            .new_judgement_id()
            .await
            .map_err(port(ShelfPort::Ids))?;
        let amendment = Amendment::new(id, frame, by, loaded.now, request.reason);
        let taken = loaded.take(Record::Amendment(amendment.clone()))?;
        self.write(std::slice::from_ref(&taken)).await?;
        let assessment = loaded.assess(&Listings::NotAsked);
        let view = View {
            loaded: &loaded,
            assessment: &assessment,
        };
        Ok(AmendReport {
            amendment: rows_of(&view, &amendment),
            names: loaded.names(),
            health: view.health(),
        })
    }
}

impl<P: ShelfRead> ShelfApp<P> {
    /// What amendments come to now: with no `ids`, every amendment that stands, in the
    /// order of the records; else those named, in the order named. Each with its
    /// members ([`Amended::of`]) and the row of each.
    ///
    /// An id that is no amendment that stands (none, or withdrawn) is
    /// [`ShelfError::NoAmendment`].
    pub async fn amendments(&self, ids: Vec<JudgementId>) -> Result<AmendmentsReport, ShelfError> {
        let Noticed {
            answer: loaded,
            notice,
        } = load(&self.ports).await?;
        let chosen: Vec<&Amendment> = if ids.is_empty() {
            loaded.ledger.amendments().collect()
        } else {
            let mut named = Vec::with_capacity(ids.len());
            for id in &ids {
                named.push(standing_amendment(&loaded.ledger, *id)?);
            }
            named
        };
        let assessment = loaded.assess(&Listings::NotAsked);
        let view = View {
            loaded: &loaded,
            assessment: &assessment,
        };
        let amendments = chosen
            .into_iter()
            .map(|amendment| rows_of(&view, amendment))
            .collect();
        Ok(AmendmentsReport {
            amendments,
            names: loaded.names(),
            health: view.health(),
            notice,
        })
    }
}
