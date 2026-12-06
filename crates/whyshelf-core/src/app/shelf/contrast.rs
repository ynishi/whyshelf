//! The use case `contrast`: two revisions of the project side by side.
//!
//! It reads both ends with the one reading of two ends ([`ends`](super::ends)), each
//! with the listings of its own covers, and hands them to
//! [`contrast`](crate::domain::shelf::contrast::contrast), which decides everything;
//! a side whose declaration cannot be used is that side's answer, and stops nothing.

use crate::domain::shelf::contrast::{EndView, contrast};
use crate::domain::shelf::store::StoreNotice;

use super::ShelfApp;
use super::ends::{End, EndAsks};
use super::error::ShelfError;
use super::load::View;
use super::ports::ShelfRead;
use super::report::{ContrastReport, Health, Names};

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

impl<P: ShelfRead> ShelfApp<P> {
    /// Two revisions of the project side by side, read the one way the run names
    /// ([`ShelfRead::way`]), each by its own declaration, documents and ledger, judged
    /// at one time read once from the clock, each with the listings its covers declare:
    /// every document on the side or sides it is on, with its file, standing and
    /// holding there; every book and every covering link on the sides that declare it.
    /// A side whose declaration has problems or is not there is told in
    /// [`ContrastReport::declared_before`] or `declared_after`, and has nothing else.
    /// The rules are the domain's ([`contrast`](crate::domain::shelf::contrast)).
    pub async fn contrast(&self) -> Result<ContrastReport, ShelfError> {
        let ends = self.ends(EndAsks::CoverSelections).await?;
        let sides = contrast(view(&ends.before), view(&ends.after));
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
        })
    }
}
