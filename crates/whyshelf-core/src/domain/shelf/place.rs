//! Where documents are asked to stand: a filter over documents by the files that the
//! artifacts they stand on live in.
//!
//! A [`Place`] is some patterns over the paths of the project. It selects documents
//! and never ranks them: a command that lists documents in an order of its own keeps
//! that order, and a place only leaves some of them out. What is left is told by an
//! [`InPlace`], the one value every caller reads, so that a command decides nothing
//! about a place itself.
//!
//! | rule | what | the one place |
//! |---|---|---|
//! | P1 | a pattern is matched whole, by the one grammar of [`PathGlob`]: a file is its path, and an area is written `dir/**`; `crates/foo` alone takes only a file of that exact path. A place takes a file when any of its patterns does | `Place::takes` |
//! | P2 | a document stands on the artifacts its `Depends` links to artifacts name now and those the approval that stands about it pinned (each pin as it is read now); its own file and its `Informs` links do not count | `PlacePlan::of`, by `Footing::artifacts` |
//! | P3 | an artifact is in the place when a file of its [`Placement`] is taken, whole or in part: a change to a file that holds part of the artifact changes what the document stands on, so [`Placement::Partly`] counts, and is kept as such | `PlacePlan::select` |
//! | P4 | a document passes when at least one artifact it stands on is in the place; it is told with those artifacts and the files that put it there, so a document admitted is never told with none. A document that stands on no artifact does not pass | `PlacePlan::select` |
//! | P5 | an artifact whose place cannot be told (its adapter says so, or gave no answer for it) is in no place, and is listed in [`InPlace::unplaced`] with why and every document considered that stands on it, whether or not another artifact of that document admitted it | `PlacePlan::select` |
//!
//! ```text
//!   Place (patterns)
//!        │
//!        │   ids, Shelf, Ledger
//!        │        │
//!        ▼        ▼
//!   PlacePlan::of ──► PlacePlan { stands: each document ──► the artifacts it stands on }
//!                          │
//!                          ├─ asks() ──► the artifacts to place ──► the adapters, once
//!                          │                                            │
//!                          └─ select(placements) ◄─────────────────────┘
//!                                    │      Place::takes: the files of each placement taken
//!                                    ▼
//!                          InPlace { docs: each document admitted, with the artifacts
//!                                    that put it there and the files taken;
//!                                    unplaced: each artifact with no place, why, and
//!                                    the documents that stand on it }
//! ```
//!
//! # What it costs
//!
//! A place needs where artifacts live, which only the adapters of the spaces answer.
//! The application asks them once for the artifacts of the documents considered
//! (`PlacePlan::asks`): for `status` the documents that pass the other conditions,
//! and for `related` every candidate, which can be most of the shelf. No adapter is
//! asked when no place is asked, nor when none of the documents considered stands on
//! an artifact. A name the answers do not hold is read as one whose place cannot be
//! told (`Placement::unanswered`).

use std::collections::{BTreeMap, BTreeSet};

use crate::domain::id::DocId;
use crate::domain::location::{PathGlob, RelPath};
use crate::domain::nonempty::{NonBlank, NonEmptySet, NonEmptyVec};

use super::artifact::ArtifactKey;
use super::build::Shelf;
use super::footing::Footing;
use super::ledger::Ledger;
use super::placement::Placement;

/// Where documents are asked to stand: the patterns over the paths of the project, of
/// which a document passes when an artifact it stands on lives in a file any of them
/// takes (the page says the rule, P1 to P5).
///
/// A pattern is matched whole by the one grammar of [`PathGlob`], so a file is its
/// path and an area is written `dir/**`: `crates/foo` alone takes only a file of that
/// exact path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    patterns: NonEmptyVec<PathGlob>,
}

impl Place {
    /// The place of these patterns, in the order given.
    pub fn new(patterns: NonEmptyVec<PathGlob>) -> Self {
        Self { patterns }
    }

    /// The patterns, as given.
    pub fn patterns(&self) -> &NonEmptyVec<PathGlob> {
        &self.patterns
    }

    /// The files of `placement` this place takes (P1): those of a placement whole or
    /// in part that any pattern matches; none for one that is unplaced.
    fn takes<'a>(&self, placement: &'a Placement) -> BTreeSet<&'a RelPath> {
        placement
            .files()
            .into_iter()
            .flatten()
            .filter(|path| {
                self.patterns
                    .iter()
                    .any(|pattern| pattern.matches(path.as_str()))
            })
            .collect()
    }
}

/// What a place asks of some documents: what each stands on (P2), read once. It says
/// which artifacts to place ([`asks`](Self::asks)) and, given where they live, what
/// the place selects ([`select`](Self::select)).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PlacePlan<'a> {
    place: &'a Place,
    /// Each document considered, with the artifacts it stands on (none, perhaps).
    stands: BTreeMap<DocId, BTreeSet<ArtifactKey>>,
}

impl<'a> PlacePlan<'a> {
    /// The plan of `place` for `ids`: what each stands on in `shelf` and `ledger`, by
    /// `Footing::artifacts`, the one reading of what a document stands on.
    pub(crate) fn of(
        place: &'a Place,
        ids: impl IntoIterator<Item = DocId>,
        shelf: &Shelf,
        ledger: &Ledger,
    ) -> Self {
        let stands = ids
            .into_iter()
            .map(|id| {
                let artifacts = Footing::of(shelf, id, ledger).artifacts(shelf, ledger);
                (id, artifacts)
            })
            .collect();
        Self { place, stands }
    }

    /// The artifacts to place: every one a document considered stands on, each once.
    /// Empty when none stands on an artifact, and then no adapter need be asked.
    pub(crate) fn asks(&self) -> BTreeSet<ArtifactKey> {
        self.stands.values().flatten().cloned().collect()
    }

    /// What the place selects, given where the artifacts live (`placements`, the
    /// adapters' answers; an artifact with no answer is `Placement::unanswered`): P3
    /// to P5. This is the one constructor of an [`InPlace`], so a document in its
    /// `docs` is there with at least one artifact, and the files of each are files the
    /// place takes.
    pub(crate) fn select(self, placements: &BTreeMap<ArtifactKey, Placement>) -> InPlace {
        let unanswered = Placement::unanswered();
        let mut docs: BTreeMap<DocId, BTreeMap<ArtifactKey, InPlaceArtifact>> = BTreeMap::new();
        let mut unplaced: BTreeMap<ArtifactKey, Unplaced> = BTreeMap::new();
        for (id, artifacts) in &self.stands {
            let mut put: BTreeMap<ArtifactKey, InPlaceArtifact> = BTreeMap::new();
            for artifact in artifacts {
                let placement = placements.get(artifact).unwrap_or(&unanswered);
                match placement {
                    Placement::Unplaced(why) => {
                        unplaced
                            .entry(artifact.clone())
                            .and_modify(|held| held.docs.insert(*id))
                            .or_insert_with(|| Unplaced {
                                why: why.clone(),
                                docs: NonEmptySet::new(*id, []),
                            });
                    }
                    Placement::Only(_) | Placement::Partly(_) => {
                        let taken: BTreeSet<RelPath> =
                            self.place.takes(placement).into_iter().cloned().collect();
                        if let Ok(files) = NonEmptySet::from_set(taken) {
                            put.insert(
                                artifact.clone(),
                                InPlaceArtifact {
                                    placement: placement.clone(),
                                    files,
                                },
                            );
                        }
                    }
                }
            }
            if !put.is_empty() {
                docs.insert(*id, put);
            }
        }
        InPlace {
            place: self.place.clone(),
            docs,
            unplaced,
        }
    }
}

/// What a place selected: the one value every caller reads (the page says the rule,
/// P1 to P5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InPlace {
    place: Place,
    /// Each document admitted, with each artifact that put it there; never empty for
    /// a document in it.
    docs: BTreeMap<DocId, BTreeMap<ArtifactKey, InPlaceArtifact>>,
    /// Each artifact of the documents considered whose place cannot be told.
    unplaced: BTreeMap<ArtifactKey, Unplaced>,
}

impl InPlace {
    /// The place asked.
    pub fn place(&self) -> &Place {
        &self.place
    }

    /// Each document admitted, with each artifact it stands on that lives in a file
    /// the place takes. A document is here only with at least one.
    pub fn docs(&self) -> &BTreeMap<DocId, BTreeMap<ArtifactKey, InPlaceArtifact>> {
        &self.docs
    }

    /// Each artifact of the documents considered whose place cannot be told, with why
    /// and the documents considered that stand on it, those admitted by another
    /// artifact included.
    pub fn unplaced(&self) -> &BTreeMap<ArtifactKey, Unplaced> {
        &self.unplaced
    }

    /// Whether the document is admitted: it stands on an artifact in the place.
    pub fn admits(&self, id: DocId) -> bool {
        self.docs.contains_key(&id)
    }
}

/// One artifact that put a document in a place: where it lives, and the files of that
/// the place takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InPlaceArtifact {
    placement: Placement,
    files: NonEmptySet<RelPath>,
}

impl InPlaceArtifact {
    /// Where the artifact lives, as its adapter said: whole in its files, or partly.
    pub fn placement(&self) -> &Placement {
        &self.placement
    }

    /// The files of the placement that the place takes.
    pub fn files(&self) -> &NonEmptySet<RelPath> {
        &self.files
    }
}

/// An artifact of the documents considered whose place cannot be told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unplaced {
    why: NonBlank,
    docs: NonEmptySet<DocId>,
}

impl Unplaced {
    /// Why its place cannot be told.
    pub fn why(&self) -> &NonBlank {
        &self.why
    }

    /// The documents considered that stand on it.
    pub fn docs(&self) -> &NonEmptySet<DocId> {
        &self.docs
    }
}

#[cfg(test)]
mod tests {
    use crate::domain::shelf::artifact::ArtifactHash;
    use crate::domain::shelf::fixtures_tests::{
        approved, docid, file_artifact, fr, ledger, shelf, shelf_with, sp_testing,
    };

    use super::*;

    fn rel(text: &str) -> RelPath {
        text.parse().expect("a path")
    }

    fn place(patterns: &[&str]) -> Place {
        let globs = patterns
            .iter()
            .map(|text| PathGlob::new(text).expect("a pattern"))
            .collect();
        Place::new(NonEmptyVec::from_vec(globs).expect("some patterns"))
    }

    fn files(paths: &[&str]) -> NonEmptySet<RelPath> {
        NonEmptySet::from_set(paths.iter().map(|p| rel(p)).collect()).expect("some files")
    }

    fn only(paths: &[&str]) -> Placement {
        Placement::Only(files(paths))
    }

    fn partly(paths: &[&str]) -> Placement {
        Placement::Partly(files(paths))
    }

    fn unplaced(why: &str) -> Placement {
        Placement::Unplaced(NonBlank::new(why).expect("a reason"))
    }

    fn taken(place: &Place, placement: &Placement) -> Vec<String> {
        place
            .takes(placement)
            .into_iter()
            .map(|path| path.as_str().to_owned())
            .collect()
    }

    fn stands(of: &[(u128, &[&str])]) -> BTreeMap<DocId, BTreeSet<ArtifactKey>> {
        of.iter()
            .map(|(n, names)| (docid(*n), names.iter().map(|n| file_artifact(n)).collect()))
            .collect()
    }

    fn select(
        place: &Place,
        stands: BTreeMap<DocId, BTreeSet<ArtifactKey>>,
        placements: &[(&str, Placement)],
    ) -> InPlace {
        let placements: BTreeMap<ArtifactKey, Placement> = placements
            .iter()
            .map(|(name, placement)| (file_artifact(name), placement.clone()))
            .collect();
        PlacePlan { place, stands }.select(&placements)
    }

    #[test]
    fn a_pattern_with_no_wildcard_takes_only_the_file_of_that_path() {
        let a_file = place(&["src/a.rs"]);
        let held = only(&["src/a.rs", "src/b.rs", "src/dir/a.rs", "other/src/a.rs"]);
        assert_eq!(taken(&a_file, &held), vec!["src/a.rs"]);
        // A directory written as itself takes a file of that path, and no file below it.
        let dir = place(&["crates/foo"]);
        let held = only(&["crates/foo", "crates/foo/src/lib.rs"]);
        assert_eq!(taken(&dir, &held), vec!["crates/foo"]);
        assert!(taken(&a_file, &only(&["src/b.rs"])).is_empty());
    }

    #[test]
    fn an_area_written_with_a_double_star_takes_the_files_under_it() {
        let area = place(&["crates/foo/**"]);
        let held = only(&[
            "crates/foo/src/lib.rs",
            "crates/foo/Cargo.toml",
            "crates/bar/src/lib.rs",
            "crates/foobar/src/lib.rs",
        ]);
        assert_eq!(
            taken(&area, &held),
            vec!["crates/foo/Cargo.toml", "crates/foo/src/lib.rs"]
        );
    }

    #[test]
    fn a_place_takes_a_file_when_any_of_its_patterns_does() {
        let either = place(&["src/a.rs", "docs/**"]);
        let held = only(&["src/a.rs", "src/b.rs", "docs/x/y.md"]);
        assert_eq!(taken(&either, &held), vec!["docs/x/y.md", "src/a.rs"]);
        assert_eq!(either.patterns().len(), 2);
    }

    #[test]
    fn a_placement_that_is_unplaced_has_no_file_a_place_takes() {
        let all = place(&["**"]);
        assert!(taken(&all, &unplaced("no name of the space")).is_empty());
    }

    #[test]
    fn a_document_standing_on_an_artifact_in_the_place_is_admitted_with_it() {
        let area = place(&["src/**"]);
        let in_place = select(
            &area,
            stands(&[(1, &["src/a.rs", "doc/b.md"]), (2, &["doc/b.md"])]),
            &[
                ("src/a.rs", only(&["src/a.rs", "other/a.rs"])),
                ("doc/b.md", only(&["doc/b.md"])),
            ],
        );
        assert!(in_place.admits(docid(1)));
        assert!(!in_place.admits(docid(2)));
        assert_eq!(in_place.docs().len(), 1);
        let put = &in_place.docs()[&docid(1)];
        // Only the artifact that put it there is held, with the files taken of it.
        assert_eq!(put.keys().collect::<Vec<_>>(), [&file_artifact("src/a.rs")]);
        let artifact = &put[&file_artifact("src/a.rs")];
        assert_eq!(artifact.placement(), &only(&["src/a.rs", "other/a.rs"]));
        assert_eq!(artifact.files().as_set(), files(&["src/a.rs"]).as_set());
        assert_eq!(in_place.place(), &area);
        assert!(in_place.unplaced().is_empty());
    }

    #[test]
    fn an_artifact_partly_in_a_file_counts_and_is_kept_as_partly() {
        let one = place(&["src/a.rs"]);
        let held = partly(&["src/a.rs"]);
        let in_place = select(
            &one,
            stands(&[(1, &["rust/item"])]),
            &[("rust/item", held.clone())],
        );
        assert!(in_place.admits(docid(1)));
        let artifact = &in_place.docs()[&docid(1)][&file_artifact("rust/item")];
        assert_eq!(artifact.placement(), &held);
        assert!(matches!(artifact.placement(), Placement::Partly(_)));
        assert_eq!(artifact.files().as_set(), files(&["src/a.rs"]).as_set());
    }

    #[test]
    fn an_unplaced_artifact_and_a_missing_answer_are_listed_with_why_and_every_document() {
        let area = place(&["src/**"]);
        let in_place = select(
            &area,
            // Document 1 is admitted by `a`, and stands on `b` too; 2 stands on `b`
            // and on `c`, which has no answer; 3 stands on nothing.
            stands(&[(1, &["src/a.rs", "b"]), (2, &["b", "c"]), (3, &[])]),
            &[
                ("src/a.rs", only(&["src/a.rs"])),
                (
                    "b",
                    unplaced("a name read through a link that leaves the root"),
                ),
            ],
        );
        assert_eq!(
            in_place.docs().keys().copied().collect::<Vec<_>>(),
            vec![docid(1)]
        );
        assert_eq!(
            in_place.unplaced().keys().collect::<Vec<_>>(),
            [&file_artifact("b"), &file_artifact("c")]
        );
        let b = &in_place.unplaced()[&file_artifact("b")];
        assert_eq!(
            b.why().as_str(),
            "a name read through a link that leaves the root"
        );
        assert_eq!(
            b.docs().as_set(),
            &BTreeSet::from([docid(1), docid(2)]),
            "the document `a` admitted is listed beside it"
        );
        let c = &in_place.unplaced()[&file_artifact("c")];
        let Placement::Unplaced(unanswered) = Placement::unanswered() else {
            panic!("an answer that is missing is unplaced");
        };
        assert_eq!(c.why(), &unanswered);
        assert_eq!(c.docs().as_set(), &BTreeSet::from([docid(2)]));
    }

    #[test]
    fn a_document_admitted_has_artifacts_and_one_that_stands_on_none_is_not_admitted() {
        let all = place(&["**"]);
        let in_place = select(
            &all,
            stands(&[
                (1, &["a"]),
                (2, &[]),
                (3, &["b"]),
                (4, &["c"]),
                (5, &["a", "c"]),
            ]),
            &[
                ("a", only(&["x/a.rs"])),
                ("b", unplaced("no place")),
                ("c", only(&["x/c.rs"])),
            ],
        );
        assert!(in_place.docs().values().all(|put| !put.is_empty()));
        assert_eq!(
            in_place.docs().keys().copied().collect::<Vec<_>>(),
            vec![docid(1), docid(4), docid(5)]
        );
        assert!(!in_place.admits(docid(2)), "it stands on no artifact");
        assert!(!in_place.admits(docid(3)), "its one artifact has no place");
        assert_eq!(in_place.docs()[&docid(5)].len(), 2);
    }

    #[test]
    fn nothing_is_asked_and_nothing_admitted_when_no_document_stands_on_an_artifact() {
        let all = place(&["**"]);
        let plan = PlacePlan {
            place: &all,
            stands: stands(&[(1, &[]), (2, &[])]),
        };
        assert!(plan.asks().is_empty());
        let in_place = plan.select(&BTreeMap::new());
        assert!(in_place.docs().is_empty());
        assert!(in_place.unplaced().is_empty());
    }

    #[test]
    fn a_plan_asks_each_artifact_the_documents_stand_on_once() {
        let all = place(&["**"]);
        let plan = PlacePlan {
            place: &all,
            stands: stands(&[(1, &["a", "b"]), (2, &["b", "c"])]),
        };
        assert_eq!(
            plan.asks(),
            BTreeSet::from([file_artifact("a"), file_artifact("b"), file_artifact("c")])
        );
    }

    #[test]
    fn a_plan_of_documents_reads_what_each_stands_on_by_its_links_to_artifacts() {
        let hash = Some(ArtifactHash::of_content(b"a\n"));
        let shelf = shelf_with(
            vec![fr(1, &[]), sp_testing(2, &["FR-1"], &["t/a.rs"])],
            &[("t/a.rs", hash)],
        );
        let records = ledger(vec![]);
        // The document's own file and the finding it grounds are no artifact.
        let area = place(&["specs/**", "findings/**", "t/**"]);
        let plan = PlacePlan::of(&area, [docid(1), docid(2)], &shelf, &records);
        assert_eq!(plan.asks(), BTreeSet::from([file_artifact("t/a.rs")]));
        let placements = BTreeMap::from([(file_artifact("t/a.rs"), only(&["t/a.rs"]))]);
        let in_place = plan.select(&placements);
        assert!(in_place.admits(docid(2)));
        assert!(!in_place.admits(docid(1)));
    }

    #[test]
    fn a_document_stands_in_a_place_by_a_pin_of_its_approval_with_no_link_left() {
        // Approved while it named `t/old.rs`; it names no artifact now.
        let before = shelf(vec![fr(1, &[]), sp_testing(2, &["FR-1"], &["t/old.rs"])]);
        let approvals = approved(&before, &[1, 2]);
        let now = shelf(vec![fr(1, &[]), sp_testing(2, &["FR-1"], &[])]);
        let old = place(&["t/old.rs"]);
        let plan = PlacePlan::of(&old, [docid(1), docid(2)], &now, &approvals);
        assert_eq!(plan.asks(), BTreeSet::from([file_artifact("t/old.rs")]));
        let placements = BTreeMap::from([(file_artifact("t/old.rs"), only(&["t/old.rs"]))]);
        let in_place = plan.select(&placements);
        assert!(in_place.admits(docid(2)));
        assert!(!in_place.admits(docid(1)));
        assert_eq!(
            in_place.docs()[&docid(2)].keys().collect::<Vec<_>>(),
            [&file_artifact("t/old.rs")]
        );
    }
}
