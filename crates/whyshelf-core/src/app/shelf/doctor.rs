//! The use case that tells the signs of what a shelf costs to keep: `doctor`. It
//! writes nothing.
//!
//! ```text
//!   load -----------------------------------> the shelf, the ledger, the health
//!   PinnedNames::of, ArtifactSource::resolve
//!     (one reading), PinnedNames::gone -----> the pinned names that are gone
//!   ListingAsks::of ------------------------> each file a Depends link to the files
//!                                             names, and the other spaces
//!   ArtifactSource::select, then list, for
//!     each space and file ------------------> FileListings (a space that reads no
//!                                             selection is asked no more)
//!   listings_of, for the covers that take
//!     parts whole; Loaded::assess ----------> the assessment of coverage, as `cover`
//!                                             reads it; PartsTaken::of
//!   doctor::findings -----------------------> Findings
//! ```
//!
//! The signs of the links and of the order of the approvals are read from the shelf
//! and the ledger the load made, and ask nothing of the adapters.
//!
//! The application decides nothing: which files are asked about and in which spaces,
//! how a listing is read, which parts a cover takes whole and what is a finding are
//! the domain's ([`ListingAsks::of`], [`PartsTaken::of`], [`findings`]); the adapters
//! look, and this layer carries what they say. No suggestion of a move is asked:
//! `moves` asks it.

use crate::domain::shelf::artifact::{ArtifactReadings, SelectionCheck};
use crate::domain::shelf::doctor::{FileListing, FileListings, ListingAsks, PartsTaken, findings};
use crate::domain::shelf::ledger::PinnedNames;
use crate::domain::shelf::store::Noticed;

use super::ShelfApp;
use super::error::ShelfError;
use super::load::{View, listings_of, load};
use super::ports::{ArtifactSource, ShelfPort, ShelfRead, port};
use super::report::DoctorReport;
use super::state::Side;

impl<P: ShelfRead> ShelfApp<P> {
    /// The signs of what the shelf costs to keep ([`findings`]): the files named whole
    /// where another space lists names in them, the files no listing could be made of,
    /// the origins of approvals made again that no declaration names, the artifacts
    /// several documents stand on that changed under them, and the pinned names with
    /// nothing behind them now; and, read from the links and the order of the
    /// approvals alone, the bases left behind, the deepest chains, the documents with
    /// the most dependants, and the old documents with the deepest and widest subtrees
    /// ([`Finding::LeftBehind`](crate::domain::shelf::doctor::Finding::LeftBehind),
    /// [`Finding::DeepChain`](crate::domain::shelf::doctor::Finding::DeepChain),
    /// [`Finding::Wide`](crate::domain::shelf::doctor::Finding::Wide) and
    /// [`Finding::OldTop`](crate::domain::shelf::doctor::Finding::OldTop)); and the
    /// spaces that read no selection. Beside them, how
    /// many records of the kind exempt stand in the ledger, which have no effect since
    /// 0.6.0 ([`Ledger::exemption_records`](crate::domain::shelf::ledger::Ledger::exemption_records)).
    ///
    /// The artifact source is asked once by the load, about the names the documents
    /// link to, as for every reading; once more about the pinned names only (not at all
    /// when there are none); and, for each space but the files' and each file a
    /// `Depends` link to the files names, whether the space reads the selection of that
    /// file alone ([`ArtifactSource::select`], no I/O), and when it does, what it lists
    /// of it. A space that reads no selection is asked about no other file. Each cover
    /// that takes its parts whole is listed once, as `cover` lists it
    /// ([`Schema::parts_cover_selections`](crate::domain::shelf::schema::Schema::parts_cover_selections)).
    /// Nothing is written. A port that fails is the error of the use case.
    pub async fn doctor(&self) -> Result<DoctorReport, ShelfError> {
        let Noticed {
            answer: loaded,
            mut notice,
        } = load(&self.ports).await?;
        let pinned = PinnedNames::of(&loaded.ledger);
        let asks = pinned.asks();
        let vouched = loaded.shelf.schema().vouched();
        let readings = if asks.is_empty() {
            Noticed::quiet(ArtifactReadings::new())
        } else {
            self.ports
                .artifacts()
                .resolve(Side::After, &asks, vouched)
                .await
                .map_err(port(ShelfPort::Artifacts))?
        };
        notice = notice.merge(readings.notice);
        let gone = pinned.gone(&readings.answer);

        let artifacts = self.ports.artifacts();
        let files = ListingAsks::of(&loaded.shelf, artifacts.spaces().offered());
        let mut listed = FileListings::new();
        for space in files.spaces() {
            for (file, selection) in files.files() {
                let check = artifacts
                    .select(space, selection)
                    .map_err(port(ShelfPort::Artifacts))?;
                let listing = match check {
                    SelectionCheck::Ok => {
                        let listing = artifacts
                            .list(Side::After, space, selection, vouched)
                            .await
                            .map_err(port(ShelfPort::Artifacts))?;
                        notice = notice.merge(listing.notice);
                        FileListing::Listed(listing.answer)
                    }
                    SelectionCheck::NotASelection(why) => FileListing::NotASelection(why),
                    SelectionCheck::CannotList(_) => {
                        listed.not_asked(space.clone());
                        break;
                    }
                };
                listed.insert(file.clone(), space.clone(), listing);
            }
        }

        // The covers that take their parts whole are listed once each, as `cover` and
        // `check` list them, and read by the same assessment: the parts they take whole
        // are what a document that names a file whole through the link for them is
        // exempt by.
        let covers = listings_of(
            artifacts,
            Side::After,
            loaded.shelf.schema().parts_cover_selections(),
            vouched,
        )
        .await?;
        notice = notice.merge(covers.notice);
        let assessment = loaded.assess(&covers.answer);
        let taken = PartsTaken::of(assessment.cover());
        let view = View {
            loaded: &loaded,
            assessment: &assessment,
        };
        Ok(DoctorReport {
            findings: findings(&loaded.shelf, &loaded.ledger, &gone, &listed, &taken),
            names: loaded.names(),
            health: view.health(),
            exemption_records: loaded.ledger.exemption_records(),
            notice,
        })
    }
}
