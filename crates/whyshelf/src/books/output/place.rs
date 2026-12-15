//! Where artifacts live, and what a place selected: [`PlaceOut`], how an answer tells
//! where one artifact lives (`reach`, `units`, and the answers of a place), and
//! [`PlacesOut`], what `--place` of `status` and `related` selected, which the two
//! answers write alike ([`Namer::places`]).

use schemars::JsonSchema;
use serde::Serialize;
use whyshelf_core::domain::location::RelPath;
use whyshelf_core::domain::nonempty::NonEmptySet;
use whyshelf_core::domain::shelf::artifact::ArtifactKey;
use whyshelf_core::domain::shelf::place::{InPlace, InPlaceArtifact, Unplaced};
use whyshelf_core::domain::shelf::placement::Placement;

use super::{DocRef, Namer};

/// Where an artifact lives in the files of the project, as the adapter of its space
/// says.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "place", rename_all = "snake_case")]
pub enum PlaceOut {
    /// The thing it names is these files, whole.
    Only {
        /// The files, as paths of the project.
        files: Vec<String>,
    },
    /// These files hold part of the thing it names; the rest is outside the files of
    /// the project (the docs of a Rust item are made by the build).
    Partly {
        /// The files, as paths of the project.
        files: Vec<String>,
    },
    /// The adapter cannot say where it lives.
    Unplaced {
        /// Why.
        why: String,
    },
}

impl From<&Placement> for PlaceOut {
    /// Where an artifact lives, as every answer that says so writes it.
    fn from(placement: &Placement) -> Self {
        let files = |files: &NonEmptySet<RelPath>| files.iter().map(ToString::to_string).collect();
        match placement {
            Placement::Only(only) => Self::Only { files: files(only) },
            Placement::Partly(part) => Self::Partly { files: files(part) },
            Placement::Unplaced(why) => Self::Unplaced {
                why: why.as_str().to_owned(),
            },
        }
    }
}

/// What the places asked (`--place`) selected: the documents that stand on an artifact
/// living in them, each with the artifacts that put it there, and the artifacts whose
/// place could not be told. It is in an answer only when a place was asked.
#[derive(Debug, Serialize, JsonSchema)]
pub struct PlacesOut {
    /// The patterns as given, in order. In `status` they are the same as
    /// `filters.places`.
    pub asked: Vec<String>,
    /// The documents the place admits, in the order of their identities, each with
    /// every artifact it stands on that lives in the place.
    pub docs: Vec<PlacedDocOut>,
    /// The artifacts of the documents considered whose place cannot be told, so that
    /// whether they are in the place is not known, sorted by space and name. A document
    /// that another artifact admits is told here too.
    pub unplaced: Vec<PlaceUnplacedOut>,
}

/// A document a place admits, and why.
#[derive(Debug, Serialize, JsonSchema)]
pub struct PlacedDocOut {
    /// The document.
    pub doc: DocRef,
    /// The artifacts it stands on that live in the place, sorted by space and name;
    /// never none.
    pub artifacts: Vec<PlacedArtifactOut>,
}

/// An artifact in the place.
#[derive(Debug, Serialize, JsonSchema)]
pub struct PlacedArtifactOut {
    /// Its space.
    pub space: String,
    /// Its name.
    pub name: String,
    /// Where it lives.
    pub place: PlaceOut,
    /// The files of its place the patterns take.
    pub in_place: Vec<String>,
}

/// An artifact of the documents considered whose place cannot be told.
#[derive(Debug, Serialize, JsonSchema)]
pub struct PlaceUnplacedOut {
    /// Its space.
    pub space: String,
    /// Its name.
    pub name: String,
    /// Why its place cannot be told.
    pub why: String,
    /// The documents considered that stand on it, in the order of their identities.
    pub docs: Vec<DocRef>,
}

impl Namer<'_> {
    /// What a place selected, in the words of the wire: the one place it is written, for
    /// `status` and for `related`.
    pub(super) fn places(&self, in_place: &InPlace) -> PlacesOut {
        PlacesOut {
            asked: in_place
                .place()
                .patterns()
                .iter()
                .map(ToString::to_string)
                .collect(),
            docs: in_place
                .docs()
                .iter()
                .map(|(id, artifacts)| PlacedDocOut {
                    doc: self.doc(*id),
                    artifacts: artifacts
                        .iter()
                        .map(|(key, artifact)| placed_artifact(key, artifact))
                        .collect(),
                })
                .collect(),
            unplaced: in_place
                .unplaced()
                .iter()
                .map(|(key, unplaced)| self.place_unplaced(key, unplaced))
                .collect(),
        }
    }

    fn place_unplaced(&self, key: &ArtifactKey, unplaced: &Unplaced) -> PlaceUnplacedOut {
        PlaceUnplacedOut {
            space: key.space().to_string(),
            name: key.name().to_string(),
            why: unplaced.why().as_str().to_owned(),
            docs: unplaced.docs().iter().map(|id| self.doc(*id)).collect(),
        }
    }
}

fn placed_artifact(key: &ArtifactKey, artifact: &InPlaceArtifact) -> PlacedArtifactOut {
    PlacedArtifactOut {
        space: key.space().to_string(),
        name: key.name().to_string(),
        place: PlaceOut::from(artifact.placement()),
        in_place: artifact.files().iter().map(ToString::to_string).collect(),
    }
}
