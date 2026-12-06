//! The use case `contrast`: two revisions of the project side by side.
//!
//! It reads both ends with the one reading of two ends ([`ends`](super::ends)), each
//! with the listings of its own covers, and hands them to
//! [`contrast`](crate::domain::shelf::contrast::contrast), which decides everything;
//! a side whose declaration cannot be used is that side's answer, and stops nothing.
//!
//! It also asks whether the ledger of the side before is kept whole in the ledger of the
//! side after ([`kept`](crate::domain::shelf::kept::kept)). The ledger is where the
//! project keeps it whatever its declaration says, so a side whose declaration cannot be
//! used has its ledger read here, by the port alone, beside the sides that were read
//! whole, whose ledger the reading already holds.

use std::borrow::Cow;

use crate::domain::shelf::contrast::{EndView, contrast};
use crate::domain::shelf::kept::{LedgerSide, UnreadFile, kept};
use crate::domain::shelf::ledger::Record;
use crate::domain::shelf::store::StoreNotice;

use super::ShelfApp;
use super::ends::{End, EndAsks};
use super::error::ShelfError;
use super::load::View;
use super::ports::{LedgerRead, ShelfPort, ShelfRead, UnreadableRecord, port};
use super::report::{ContrastReport, Health, Names};
use super::state::Side;

/// One end as the domain reads it.
fn view(end: &End) -> EndView<'_> {
    match end {
        End::Read {
            loaded, assessment, ..
        } => EndView::Read {
            shelf: &loaded.shelf,
            assessment,
        },
        End::Undeclared(undeclared) => EndView::Undeclared(undeclared),
    }
}

/// The names and the health of an end that was read; none of either otherwise.
fn names_and_health(end: &End) -> (Names, Option<Health>) {
    match end {
        End::Read {
            loaded, assessment, ..
        } => (loaded.names(), Some(View { loaded, assessment }.health())),
        End::Undeclared(_) => (Names::default(), None),
    }
}

/// What the reading of an end told; nothing of an end that was not read.
fn notice_of(end: &End) -> StoreNotice {
    match end {
        End::Read { notice, .. } => notice.clone(),
        End::Undeclared(_) => StoreNotice::Quiet,
    }
}

/// The ledger of an end: its records and the files of it that are no record.
struct EndLedger<'a> {
    records: Cow<'a, [Record]>,
    unreadable: Vec<UnreadFile>,
}

impl EndLedger<'_> {
    fn side(&self) -> LedgerSide<'_> {
        LedgerSide {
            records: &self.records,
            unreadable: &self.unreadable,
        }
    }
}

fn files_of(unreadable: &[UnreadableRecord]) -> Vec<UnreadFile> {
    unreadable
        .iter()
        .map(UnreadableRecord::unread_file)
        .collect()
}

/// The ledger of `end` at `side`: what the reading of an end that was read holds, so the
/// ledger is not read twice; for an end whose declaration cannot be used, the port's
/// reading, which takes no declaration (a ledger that is not there reads as empty).
async fn ledger_of<'a, P: ShelfRead>(
    ports: &P,
    side: Side,
    end: &'a End,
) -> Result<EndLedger<'a>, ShelfError> {
    match end {
        End::Read { loaded, .. } => Ok(EndLedger {
            records: Cow::Borrowed(&loaded.records),
            unreadable: files_of(&loaded.unreadable),
        }),
        End::Undeclared(_) => {
            let contents = ports
                .ledger()
                .read(side)
                .await
                .map_err(port(ShelfPort::LedgerRead))?;
            Ok(EndLedger {
                unreadable: files_of(&contents.unreadable),
                records: Cow::Owned(contents.records),
            })
        }
    }
}

impl<P: ShelfRead> ShelfApp<P> {
    /// Two revisions of the project side by side, read the one way the run names
    /// ([`ShelfRead::way`]), each by its own declaration, documents and ledger, judged
    /// at one time read once from the clock, each with the listings its covers declare:
    /// every document on the side or sides it is on, with its file, standing and
    /// holding there; every book and every covering link on the sides that declare it.
    /// A side whose declaration has problems or is not there is told in
    /// [`ContrastReport::declared_before`] or `declared_after`, and has nothing else of
    /// the documents.
    ///
    /// Whether the ledger before is kept whole after is in [`ContrastReport::kept`],
    /// for every pair of sides, since the ledger is where the project keeps it whatever
    /// the declaration says: a side whose declaration cannot be used has its ledger read
    /// by the port, and a ledger the port cannot read stops the run with the port's
    /// error, where such a side was once only that side's answer. A ledger that is not
    /// there reads as empty, so this does not happen in an ordinary project.
    /// The rules are the domain's ([`contrast`](crate::domain::shelf::contrast), and
    /// [`kept`](crate::domain::shelf::kept)).
    pub async fn contrast(&self) -> Result<ContrastReport, ShelfError> {
        let ends = self.ends(EndAsks::CoverSelections).await?;
        let sides = contrast(view(&ends.before), view(&ends.after));
        let kept = {
            let before = ledger_of(&self.ports, Side::Before, &ends.before).await?;
            let after = ledger_of(&self.ports, Side::After, &ends.after).await?;
            kept(before.side(), after.side())
        };
        let (names_before, health_before) = names_and_health(&ends.before);
        let (names_after, health_after) = names_and_health(&ends.after);
        let notice = notice_of(&ends.before).merge(notice_of(&ends.after));
        let undeclared = |end: End| match end {
            End::Read { .. } => None,
            End::Undeclared(undeclared) => Some(undeclared),
        };
        Ok(ContrastReport {
            way: self.ports.way(),
            rows: sides.rows,
            books: sides.books,
            links: sides.links,
            declared_before: undeclared(ends.before),
            declared_after: undeclared(ends.after),
            names_before,
            names_after,
            health_before,
            health_after,
            notice,
            kept,
        })
    }
}
