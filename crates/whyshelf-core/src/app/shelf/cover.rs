//! The use case that tells what the covering links to artifacts expect and how each
//! stands: `cover`.
//!
//! ```text
//!   schema_of ----------------------------------------> Schema, or its problems (an answer)
//!   load_with, listings_of (ArtifactSource::list) ------> the shelf, the ledger, and the names
//!                                                         each selection takes now
//!   Loaded::assess(&Listings::Asked(..)) --------------> Assessment::cover(): per link, the names
//!                                                         selected and which are reached or a
//!                                                         gap, and how complete the listing is
//!   artifact_lists --------------------------------------> the gaps
//! ```
//!
//! It decides nothing: what is a gap and how complete a listing is are the assessment
//! of coverage's ([`coverage::assess`]), told here per link. It reads and writes nothing else, and `check` tells the same from the same
//! assessment ([`artifact_lists`]); the difference is that this one asks about one
//! link when it is asked to, and fails nothing: a gap, a listing that is not the whole
//! and a selection that takes nothing are its answer, and the gate on them is
//! `check`'s ([`BooksCheck::is_clean`](super::BooksCheck::is_clean)).
//!
//! [`coverage::assess`]: crate::domain::shelf::coverage::assess

use std::collections::{BTreeMap, BTreeSet};

use crate::domain::shelf::artifact::ArtifactKey;
use crate::domain::shelf::cover::artifact_cover_of;
use crate::domain::shelf::coverage::{Assessed, CoverAssessment, NameCover, PartCover};
use crate::domain::shelf::freshness::Assessment;
use crate::domain::shelf::ledger::GoneNames;
use crate::domain::shelf::notice::{NoticeKey, subjects};
use crate::domain::shelf::schema::{BookName, EntryName};
use crate::domain::shelf::settle::{Settlement, settle_notice};
use crate::domain::shelf::store::Noticed;

use super::ShelfApp;
use super::error::ShelfError;
use super::load::{View, listings_of, load_with, now, schema_of};
use super::ports::ShelfRead;
use super::report::{ArtifactCoverLists, CoverReport, UncoveredArtifact, UncoveredOf};
use super::state::Side;

/// A covering link to artifacts by the book that declares it and its name: what
/// `cover` is asked about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverLinkAsk {
    /// The book that declares the link.
    pub book: BookName,
    /// The link.
    pub link: EntryName,
}

impl CoverLinkAsk {
    fn is(&self, book: &BookName, link: &EntryName) -> bool {
        self.book == *book && self.link == *link
    }
}

/// What can settle each notice of the assessment, by the key of the notice: the
/// subjects the domain made of them ([`subjects`]) settled by the one rule
/// ([`settle_notice`]). A notice this does not know has nothing to settle it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct NoticeNext(BTreeMap<NoticeKey, Vec<Settlement>>);

impl NoticeNext {
    /// What can settle each notice of `assessment`; `gone` is the names pinned with
    /// nothing behind them, by which a name with nothing there is told.
    pub(super) fn of(assessment: &Assessment, gone: &GoneNames) -> Self {
        Self(
            subjects(assessment, gone)
                .into_iter()
                .map(|(key, subject)| (key, settle_notice(&subject)))
                .collect(),
        )
    }

    /// What can settle the notice `key`.
    pub(super) fn of_key(&self, key: &NoticeKey) -> Vec<Settlement> {
        self.0.get(key).cloned().unwrap_or_default()
    }
}

/// The gaps of the covering links to artifacts, as the assessment of coverage read
/// them, of the link `only` or of every one: the one place they are made, for `check`
/// and for `cover`. No command settles a gap; what does is said of it in words by the
/// surface, from what it is of.
pub(super) fn artifact_lists(
    cover: &CoverAssessment,
    only: Option<&CoverLinkAsk>,
) -> ArtifactCoverLists {
    let asked = |book: &BookName, link: &EntryName| only.is_none_or(|ask| ask.is(book, link));
    let mut lists = ArtifactCoverLists::default();
    for link in cover.links().iter().filter(|l| asked(l.book(), l.link())) {
        let Assessed::Whole { names, parts } = link.assessed() else {
            continue;
        };
        let uncovered = |of: UncoveredOf| UncoveredArtifact {
            book: link.book().clone(),
            link: link.link().clone(),
            of,
        };
        for (name, state) in names {
            if *state == NameCover::Gap {
                lists.uncovered.push(uncovered(UncoveredOf::Name {
                    artifact: ArtifactKey::new(link.space().clone(), name.clone()),
                    severity: link.severity(),
                }));
            }
        }
        // A part is of a cover that takes parts whole, through its link of parts, at
        // the strength the cover gives a part (its one rule, not decided here).
        if let Some(whole) = link.parts_whole() {
            let severity = link.part_severity();
            for (part, state) in parts {
                if *state == PartCover::Gap {
                    lists.uncovered.push(uncovered(UncoveredOf::Part {
                        part: part.clone(),
                        whole: whole.clone(),
                        severity,
                    }));
                }
            }
        }
    }
    lists
}

impl<P: ShelfRead> ShelfApp<P> {
    /// What the covering links to artifacts expect, and how each stands: for each, the
    /// selection it declares, how complete the listing of the names it takes is, and
    /// each name that is reached or a gap.
    ///
    /// With `link`, only that link: a link that is declared with no cover over
    /// artifacts (not declared, a link into a book, or `cover` not written) is
    /// [`ShelfError::NotACoverLink`]. A declaration that is not sound is an answer, as
    /// for [`books_check`](Self::books_check). The names are asked of the adapters
    /// once for each (space, selection): two links that declare the same selection
    /// share one listing and show the same completeness. It exits as every reading
    /// does: what it tells is not a failure.
    pub async fn cover(&self, link: Option<CoverLinkAsk>) -> Result<CoverReport, ShelfError> {
        let schema = match schema_of(&self.ports, Side::After).await? {
            Ok(schema) => schema,
            Err(problems) => return Ok(CoverReport::SchemaInvalid(problems)),
        };
        // The selections to list: the asked link's alone, or every one.
        let asks = match &link {
            Some(ask) => {
                let not_a_cover = |miss| ShelfError::NotACoverLink {
                    book: ask.book.clone(),
                    link: ask.link.clone(),
                    miss,
                };
                let (space, cover) =
                    artifact_cover_of(&schema, &ask.book, &ask.link).map_err(not_a_cover)?;
                BTreeSet::from([(space.clone(), cover.selection().clone())])
            }
            None => schema.cover_selections(),
        };
        let Noticed {
            answer: loaded,
            notice,
        } = load_with(&self.ports, Side::After, &schema, now(&self.ports).await?).await?;
        let Noticed {
            answer: listings,
            notice: listed,
        } = listings_of(self.ports.artifacts(), Side::After, asks, schema.vouched()).await?;
        let assessment = loaded.assess(&listings);
        let view = View {
            loaded: &loaded,
            assessment: &assessment,
        };
        let cover = assessment.cover();
        Ok(CoverReport::Covered {
            links: cover
                .links()
                .iter()
                .filter(|l| link.as_ref().is_none_or(|ask| ask.is(l.book(), l.link())))
                .cloned()
                .collect(),
            lists: artifact_lists(cover, link.as_ref()),
            names: loaded.names(),
            health: view.health(),
            notice: notice.merge(listed),
        })
    }
}
