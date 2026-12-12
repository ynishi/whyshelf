//! The one reading of both ends of a change, for every use case that reads two
//! ([`impact`](super::ShelfApp::impact) and [`contrast`](super::ShelfApp::contrast)).
//!
//! ```text
//!   now (once) ──► for each side: declared(side) ──► Sound(schema)  ──► load_with, listings_of, assess ──► End::Read
//!                                                └─► Undeclared(u) ─────────────────────────────────────► End::Undeclared
//! ```
//!
//! Each side is read by its own declaration, documents and ledger, at the one time
//! read from the clock, the listings of its own covers asked as the use case asks
//! ([`EndAsks`]). A side whose declaration cannot be used is told as it is
//! ([`End::Undeclared`]): a use case that needs both stops on it
//! ([`Undeclared::into_error`]), one that answers each side tells it as that side's
//! answer.

use crate::domain::shelf::artifact::Listings;
use crate::domain::shelf::freshness::Assessment;
use crate::domain::shelf::ledger::JudgedAt;
use crate::domain::shelf::schema::Undeclared;
use crate::domain::shelf::store::{Noticed, StoreNotice};

use super::ShelfApp;
use super::error::ShelfError;
use super::load::{Declared, Loaded, declared, listings_of, load_with, now};
use super::ports::ShelfRead;
use super::state::Side;

/// What the adapters are asked to list at each end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum EndAsks {
    /// Nothing: no cover of artifacts is read ([`Listings::NotAsked`]).
    NotAsked,
    /// The selections of the covers each end's declaration declares
    /// ([`Schema::cover_selections`](crate::domain::shelf::schema::Schema::cover_selections)).
    CoverSelections,
}

/// One end of a change.
// One `End` per side of one run; boxing the reading would add an allocation and a
// deref to each read of it for nothing.
#[allow(clippy::large_enum_variant)]
#[derive(Debug)]
pub(super) enum End {
    /// Read by its own declaration, and assessed.
    Read {
        /// The shelf and the ledger, built by its declaration.
        loaded: Loaded,
        /// Their assessment, at the time of the run.
        assessment: Assessment,
        /// What the reading of this end told: its load's and its listings', merged.
        notice: StoreNotice,
    },
    /// Its declaration has problems, or there is none.
    Undeclared(Undeclared),
}

/// Both ends of a change, read at one time (which each end's reading keeps).
#[derive(Debug)]
pub(super) struct Ends {
    /// The end before.
    pub(super) before: End,
    /// The end after.
    pub(super) after: End,
}

impl<P: ShelfRead> ShelfApp<P> {
    /// Both ends of the change the run names ([`ShelfRead::way`]), each read by its
    /// own declaration and judged at one time read once from the clock.
    pub(super) async fn ends(&self, asks: EndAsks) -> Result<Ends, ShelfError> {
        let now = now(&self.ports).await?;
        let before = self.end(Side::Before, now, asks).await?;
        let after = self.end(Side::After, now, asks).await?;
        Ok(Ends { before, after })
    }

    /// Both ends of the change, for a use case that needs both: read as
    /// [`ends`](Self::ends) reads them, and the end before stops the run
    /// ([`End::read`]) before the end after is read, so an end after that cannot be
    /// read never hides why the end before cannot be used, and nothing is read for
    /// nothing.
    // The error is read once and ends the use case; it is not a hot path.
    #[allow(clippy::result_large_err)]
    pub(super) async fn both_ends(
        &self,
        asks: EndAsks,
    ) -> Result<(Noticed<(Loaded, Assessment)>, Noticed<(Loaded, Assessment)>), ShelfError> {
        let now = now(&self.ports).await?;
        let before = self
            .end(Side::Before, now, asks)
            .await?
            .read(Side::Before)?;
        let after = self.end(Side::After, now, asks).await?.read(Side::After)?;
        Ok((before, after))
    }

    /// One end, as [`ends`](Self::ends) reads each.
    async fn end(&self, side: Side, now: JudgedAt, asks: EndAsks) -> Result<End, ShelfError> {
        let schema = match declared(&self.ports, side).await? {
            Declared::Sound(schema) => schema,
            Declared::Undeclared(undeclared) => return Ok(End::Undeclared(undeclared)),
        };
        let Noticed {
            answer: loaded,
            notice,
        } = load_with(&self.ports, side, &schema, now).await?;
        let listings = match asks {
            EndAsks::NotAsked => Noticed::quiet(Listings::NotAsked),
            EndAsks::CoverSelections => {
                listings_of(
                    self.ports.artifacts(),
                    side,
                    schema.cover_selections(),
                    schema.vouched(),
                )
                .await?
            }
        };
        let assessment = loaded.assess(&listings.answer);
        Ok(End::Read {
            loaded,
            assessment,
            notice: notice.merge(listings.notice),
        })
    }
}

impl End {
    /// The reading of a use case that needs this end: its shelf and ledger with their
    /// assessment, with what its reading told, or the error of a declaration that
    /// cannot be used ([`Undeclared::into_error`]).
    // The error is read once and ends the use case; it is not a hot path.
    #[allow(clippy::result_large_err)]
    pub(super) fn read(self, side: Side) -> Result<Noticed<(Loaded, Assessment)>, ShelfError> {
        match self {
            Self::Read {
                loaded,
                assessment,
                notice,
            } => Ok(Noticed {
                answer: (loaded, assessment),
                notice,
            }),
            Self::Undeclared(undeclared) => Err(undeclared.into_error(side)),
        }
    }
}
