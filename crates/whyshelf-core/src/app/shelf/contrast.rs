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
//!
//! And it asks whether what the change wrote was committed by an identity the map of
//! the side before lets write it ([`committed`](crate::domain::shelf::committed)). The
//! map is read at both sides by its port, whatever the declaration says, as the ledger
//! is; the domain says what the change wrote and whether to ask who wrote it
//! ([`CommittedAsk::of`]), and the port of the writers is asked only then, once. Whether
//! the gate passes is the domain's ([`ContrastGate::of`]).

use std::borrow::Cow;

use crate::domain::shelf::committed::{CommittedAsk, CommittedLedger, RecordFiles, UnreadAt};
use crate::domain::shelf::contrast::{ContrastGate, EndView, contrast};
use crate::domain::shelf::kept::{LedgerSide, UnreadFile, kept};
use crate::domain::shelf::ledger::Record;
use crate::domain::shelf::ledger::changes::RecordChanges;
use crate::domain::shelf::store::StoreNotice;

use super::ShelfApp;
use super::ends::{End, EndAsks};
use super::error::ShelfError;
use super::load::View;
use super::ports::{
    ChangeWriters, CommitsRead, LedgerRead, ShelfCommits, ShelfPort, ShelfRead, UnreadableRecord,
    commits_file, port,
};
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

/// The ledger of an end: its records, the files of it that are no record (as the rule
/// of a ledger kept whole reads them, and as the rule of who committed them does), and
/// the files each record was read from.
struct EndLedger<'a> {
    records: Cow<'a, [Record]>,
    unreadable: Vec<UnreadFile>,
    unread_at: Vec<UnreadAt>,
    files: Cow<'a, RecordFiles>,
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

fn unread_at_of(unreadable: &[UnreadableRecord]) -> Vec<UnreadAt> {
    unreadable.iter().map(UnreadableRecord::unread_at).collect()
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
            unread_at: unread_at_of(&loaded.unreadable),
            files: Cow::Borrowed(&loaded.files),
        }),
        End::Undeclared(_) => {
            let contents = ports
                .ledger()
                .read(side)
                .await
                .map_err(port(ShelfPort::LedgerRead))?;
            Ok(EndLedger {
                unreadable: files_of(&contents.unreadable),
                unread_at: unread_at_of(&contents.unreadable),
                records: Cow::Owned(contents.records),
                files: Cow::Owned(contents.files),
            })
        }
    }
}

impl<P: ShelfCommits> ShelfApp<P> {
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
    /// Who committed what the change wrote is in [`ContrastReport::committed`], read
    /// against the map of the side before, which is read at both sides whatever the
    /// declaration says; who wrote what is asked of its port only when the domain asks
    /// it. Whether the gate passes is [`ContrastReport::gate`].
    ///
    /// The rules are the domain's ([`contrast`](crate::domain::shelf::contrast),
    /// [`kept`](crate::domain::shelf::kept), and
    /// [`committed`](crate::domain::shelf::committed)).
    pub async fn contrast(&self) -> Result<ContrastReport, ShelfError> {
        let ends = self.ends(EndAsks::CoverSelections).await?;
        let sides = contrast(view(&ends.before), view(&ends.after));
        let (kept, committed) = {
            let before = ledger_of(&self.ports, Side::Before, &ends.before).await?;
            let after = ledger_of(&self.ports, Side::After, &ends.after).await?;
            let kept = kept(before.side(), after.side());
            let map_before = commits_file(
                self.ports
                    .commits()
                    .read(Side::Before)
                    .await
                    .map_err(port(ShelfPort::Commits))?,
            );
            let map_after = commits_file(
                self.ports
                    .commits()
                    .read(Side::After)
                    .await
                    .map_err(port(ShelfPort::Commits))?,
            );
            let changes = RecordChanges::between(&before.records, &after.records);
            let asked = CommittedAsk::of(
                &map_before,
                &map_after,
                &before.unread_at,
                CommittedLedger {
                    files: &after.files,
                    unreadable: &after.unread_at,
                },
                &changes,
            );
            let committed = match asked {
                CommittedAsk::Answered(committed) => committed,
                CommittedAsk::NeedsWriters(pending) => {
                    let commits = self
                        .ports
                        .writers()
                        .writers(pending.asks())
                        .await
                        .map_err(port(ShelfPort::ChangeWriters))?;
                    pending.answer(commits)
                }
            };
            (kept, committed)
        };
        let gate = ContrastGate::of(&kept, &committed);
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
            committed,
            gate,
        })
    }
}
