//! The use cases that look at what an approval saw: `show_approved` and `diff`.
//!
//! Both read only (they are generic over [`ShelfRead`]); bringing content back is
//! for a person to read, and putting it back in place is version control's work and a
//! person's, never this program's. Each asks the domain what the approval that stands
//! saw ([`Snapshot::of`]), asks the [`ContentStore`] for the content at every address
//! it keeps, and lets the domain say what that came to for each item
//! ([`SnapshotItem::retrieval`]).
//!
//! ```text
//!   reference --resolve--> id --Snapshot::of--> Snapshot
//!                                                 | addresses
//!                                                 v
//!                                ContentStore::read_back --> readable contents
//!                                                 |
//!   show_approved:  each item + SnapshotItem::retrieval
//!   diff:           each item + retrieval + SnapshotItem::compared (the shelf, and
//!                   what the ArtifactSource read of an artifact by the name it is read
//!                   as) + the bytes now (DocSource, or ArtifactSource)
//! ```
//!
//! [`ShelfRead`]: super::ShelfRead
//! [`ContentStore`]: super::ports::ContentStore

use std::collections::{BTreeMap, BTreeSet};

use crate::domain::location::RelPath;
use crate::domain::shelf::artifact::{ArtifactAsks, ArtifactReadings, ContentAddress, Listings};
use crate::domain::shelf::snapshot::{ItemKind, ItemView, Retrieval, Snapshot, SnapshotItem};
use crate::domain::shelf::store::{Noticed, StoreAnswer, StoreNotice};

use super::ShelfApp;
use super::error::ShelfError;
use super::load::{Loaded, View, load};
use super::ports::{
    ArtifactSource, ContentOf, ContentStore, DocSource, ShelfPort, ShelfRead, port,
};
use super::read::identity;
use super::report::{ApprovedItem, ApprovedReport, DiffItem, DiffReport};
use super::state::Side;
use crate::domain::shelf::lookup::Reference;

impl<P: ShelfRead> ShelfApp<P> {
    /// What the approval that stands about a document saw, each item with its
    /// content as it was approved, or why that could not be read back.
    ///
    /// A document no approval stands about is [`ShelfError::NotApproved`].
    pub async fn show_approved(&self, reference: &Reference) -> Result<ApprovedReport, ShelfError> {
        let Noticed {
            answer: (loaded, snapshot),
            notice,
        } = self.approved(reference).await?;
        let Noticed {
            answer: readable,
            notice: read_back,
        } = self.read_back(&snapshot).await?;
        let notice = notice.merge(read_back);
        let items = snapshot
            .items()
            .iter()
            .map(|item| ApprovedItem {
                item: item.clone(),
                retrieval: retrieval_of(item, &readable),
            })
            .collect();
        let assessment = loaded.assess(&Listings::NotAsked);
        let view = View {
            loaded: &loaded,
            assessment: &assessment,
        };
        Ok(ApprovedReport {
            row: view.row(snapshot.subject()),
            items,
            names: loaded.names(),
            health: view.health(),
            notice,
            snapshot,
        })
    }

    /// Each item of the approval that stands about a document, as it was approved and
    /// as it is now: the contents as values and whether the hash changed. Writing the
    /// difference as text is the surface's work.
    pub async fn diff(&self, reference: &Reference) -> Result<DiffReport, ShelfError> {
        let Noticed {
            answer: (loaded, snapshot),
            notice,
        } = self.approved(reference).await?;
        let Noticed {
            answer: readable,
            notice: read_back,
        } = self.read_back(&snapshot).await?;
        let notice = notice.merge(read_back);

        // An artifact is asked by the name it is read as (the one a declared move
        // took it to), as freshness compares it.
        let mut asks = ArtifactAsks::new();
        for ask in snapshot.items().iter().filter_map(SnapshotItem::ask) {
            asks.ask(
                ask.artifact.space().clone(),
                ask.artifact.name().clone(),
                ask.comparison.clone(),
            );
        }
        let vouched = loaded.shelf.schema().vouched();
        let Noticed {
            answer: artifacts_now,
            notice: read_now,
        } = if asks.is_empty() {
            Noticed::quiet(ArtifactReadings::new())
        } else {
            self.ports
                .artifacts()
                .resolve(Side::After, &asks, vouched)
                .await
                .map_err(port(ShelfPort::Artifacts))?
        };
        let notice = notice.merge(read_now);

        let mut items = Vec::with_capacity(snapshot.items().len());
        for item in snapshot.items() {
            let compared = item.compared(&loaded.shelf, &artifacts_now);
            // The bytes now: of the file that holds a document, or of an artifact that
            // is there now, by the name it is read as.
            let file = match compared.view() {
                ItemView::Doc { file, .. } => file,
                ItemView::Artifact { .. } => None,
            };
            let current = match (file, compared.artifact_now()) {
                (Some(file), _) => self.doc_bytes(file).await?,
                (None, Some(read_as)) => self
                    .ports
                    .artifacts()
                    .current(Side::After, read_as, vouched)
                    .await
                    .map_err(port(ShelfPort::Artifacts))?,
                (None, None) => None,
            };
            items.push(DiffItem {
                approved: retrieval_of(item, &readable),
                compared,
                current,
            });
        }

        let assessment = loaded.assess(&Listings::NotAsked);
        let view = View {
            loaded: &loaded,
            assessment: &assessment,
        };
        Ok(DiffReport {
            row: view.row(snapshot.subject()),
            items,
            names: loaded.names(),
            health: view.health(),
            notice,
            snapshot,
        })
    }

    /// The bytes of a document's file now.
    async fn doc_bytes(&self, file: &RelPath) -> Result<Option<Vec<u8>>, ShelfError> {
        self.ports
            .docs()
            .current(Side::After, file)
            .await
            .map_err(port(ShelfPort::Docs))
    }

    /// The project, loaded, and the snapshot of the approval that stands about what
    /// the reference names, with what the load told.
    async fn approved(
        &self,
        reference: &Reference,
    ) -> Result<Noticed<(Loaded, Snapshot)>, ShelfError> {
        let Noticed {
            answer: loaded,
            notice,
        } = load(&self.ports).await?;
        let id = identity(&loaded, reference)?;
        let snapshot =
            Snapshot::of(&loaded.ledger, id).ok_or(ShelfError::NotApproved { subject: id })?;
        Ok(Noticed {
            answer: (loaded, snapshot),
            notice,
        })
    }

    /// The contents the store gives back for the addresses the snapshot keeps, each
    /// asked of the adapter that named it (an address is one adapter's: the same
    /// address from the documents and from a space, or from two spaces, is two
    /// contents); an address it gives nothing for is left out, which the domain reads
    /// as not readable. Beside them, what each answer told, merged in the order of the
    /// addresses.
    async fn read_back(&self, snapshot: &Snapshot) -> Result<Noticed<Readable>, ShelfError> {
        let asked: BTreeSet<(ContentOf, ContentAddress)> = snapshot
            .items()
            .iter()
            .filter_map(|item| Some((content_of(item), item.address()?.clone())))
            .collect();
        let mut readable = Readable::new();
        let mut notice = StoreNotice::Quiet;
        for (of, address) in asked {
            let content = self
                .ports
                .store()
                .read_back(&of, &address)
                .await
                .map_err(port(ShelfPort::Store))?;
            notice = notice.merge(content.notice());
            if let StoreAnswer::Found(content) = content {
                readable.insert((of, address), content);
            }
        }
        Ok(Noticed {
            answer: readable,
            notice,
        })
    }
}

/// The contents read back, by whose they are and their address.
type Readable = BTreeMap<(ContentOf, ContentAddress), Vec<u8>>;

/// Whose content an item is: the adapter that named its address.
fn content_of(item: &SnapshotItem) -> ContentOf {
    match item.kind() {
        ItemKind::Doc(_) => ContentOf::Doc,
        ItemKind::Artifact(read) => ContentOf::Artifact(read.pin().artifact().space().clone()),
    }
}

/// What reading one item back came to ([`SnapshotItem::retrieval`]), given only the
/// content its own adapter gave back for its address.
fn retrieval_of(item: &SnapshotItem, readable: &Readable) -> Retrieval {
    let own: BTreeMap<ContentAddress, Vec<u8>> = item
        .address()
        .and_then(|address| {
            readable
                .get(&(content_of(item), address.clone()))
                .map(|content| (address.clone(), content.clone()))
        })
        .into_iter()
        .collect();
    item.retrieval(&own)
}
