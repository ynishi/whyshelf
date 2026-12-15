//! The use cases that only read: `check`, `map`, `vocabulary`, `related`, `status`, `get`,
//! `trace`, `reach`, `impact`, `stale`, `units`, `stats`.
//!
//! Each builds the schema, the shelf and the ledger ([`load`](super::load)) and asks
//! the entries of the domain; none writes, and the type they are generic over
//! ([`ShelfRead`]) has nothing to write with. What each asks, and of whom:
//!
//! | use case | asks |
//! |---|---|
//! | `books_check` | first the map of who commits under which name, read by its port, whether it can be used told by [`CommitsFile::state`], and whether the ledger is read through a link while the map is there; then [`Schema::declared`] (the declaration expanded, then checked), then [`Shelf::tally_by_book`] and [`assess`] for the faults around the documents and the approvals that await other names, and [`Ledger::same_meaning_short`]; and, when `[check]` declares `unmet`, the related approved documents the pending documents have not met (`unmet::of` of the shelf, the ledger and the standings of the assessment, which makes the features of every document once, `Corpus`); and [`SharingCheck::of`] of what the version control leaves out of [`SharedPart::GATE`]; the reading of the covering links is [`cover_reading`](super::load::cover_reading)'s, and what can settle each name with nothing there is [`subjects`](crate::domain::shelf::notice::subjects) then [`settle_notice`](crate::domain::shelf::settle::settle_notice) |
//! | `map` | [`Schema::declared`], then [`ShelfMap::of`]; nothing else is read |
//! | `vocabulary` | [`load`](super::load), then [`VocabularyAsk::select`] of the shelf, which counts the use of each word with [`VocabularyUse::of`]; [`assess`] only for the health |
//! | `related` | [`load`](super::load), then the features of every valid document, made once (`Corpus`), then for a document [`resolve`] and its query from there, for a draft [`RelatedQuery::draft`]; [`assess`] for the standings and the health; then the ranking by the rules of [`rank`](crate::domain::shelf::related::rank). No port is asked besides those of the load, unless a place is asked: then the artifacts every candidate stands on are placed once ([`ArtifactSource::places`]), and the place leaves out the candidates that do not stand in it, after the ranking and with no change to its order |
//! | `status` | [`assess`]: every identity's [`Standing`], with [`Ledger::status_of`] beside it; with a filter ([`status_filtered`](ShelfApp::status_filtered)), [`StatusFilter::new`] against the declaration, then `StatusFilter::plan` (each identity [`StatusFilter::admits`], and what a place asks of them), where the artifacts a place asks about live ([`ArtifactSource::places`], asked once, and not at all when no place is asked), and `StatusPlan::admit` |
//! | `get` | [`resolve`] for the reference, then the same as `status` for the one document, and [`Assessment::roots_of`] |
//! | `book_links` | [`Shelf::book_of`] of each valid document, and [`Doc::links_named`] of those of the book (the artifacts alone), and [`Shelf::invalid_files_in`] |
//! | `trace` | [`resolve`], then [`trace`](domain_trace), and the same as `status` for every document it reaches |
//! | `reach` | [`resolve`] for each reference, then the reach of the documents named ([`reach`](crate::domain::shelf::reach): the walk down, the artifacts each document reached stands on), where each artifact lives ([`ArtifactSource::places`]), the files of all of it, and the same as `status` for every document reached |
//! | `impact` | both ends of the change, read at one time, and [`assess`] of each (the one reading of two ends, `ends`, shared with `contrast`; an end whose declaration cannot be used stops it), then [`impact`](crate::domain::shelf::impact::impact); with references ([`impact_within`](ShelfApp::impact_within)), each resolved at the end before (at the end after when it names nothing before), the walk down from them on the end before ([`reach`](crate::domain::shelf::reach)), `impact` of the change read backwards, and the gate ([`within`](crate::domain::shelf::within)) |
//! | `stale` | [`assess`]: the approvals that are [`Freshness::Degraded`], with [`Assessment::roots_of`], what can settle each origin, and the approvals the frame refuses of it ([`origins_asked`] of the origins, what the approving commands would approve foreseen once, [`Foreseen::of`], then [`settle_all`]), and the names approvals stand on that cannot be told now |
//! | `units` | [`assess`], then [`units::plan`](crate::domain::shelf::units::plan) (the approvals that are [`Freshness::Degraded`], and, asked, the pending documents, with what each stands on and what holds it back), where the artifacts they stand on live ([`ArtifactSource::places`]), then [`units::divide`](crate::domain::shelf::units::divide) |
//! | `stats` | [`stats::of`](crate::domain::shelf::stats::of), from the ledger and the keys of the shelf; [`assess`] only for the health |
//!
//! [`Schema::declared`]: crate::domain::shelf::schema::Schema::declared
//! [`ShelfMap::of`]: crate::domain::shelf::map::ShelfMap::of
//! [`VocabularyAsk::select`]: crate::domain::shelf::vocabulary_use::VocabularyAsk::select
//! [`VocabularyUse::of`]: crate::domain::shelf::vocabulary_use::VocabularyUse::of
//! [`Shelf::tally_by_book`]: crate::domain::shelf::build::Shelf::tally_by_book
//! [`Shelf::book_of`]: crate::domain::shelf::build::Shelf::book_of
//! [`Shelf::invalid_files_in`]: crate::domain::shelf::build::Shelf::invalid_files_in
//! [`Doc::links_named`]: crate::domain::shelf::doc::Doc::links_named
//! [`assess`]: crate::domain::shelf::freshness::assess
//! [`Ledger::status_of`]: crate::domain::shelf::ledger::Ledger::status_of
//! [`Ledger::same_meaning_short`]: crate::domain::shelf::ledger::Ledger::same_meaning_short
//! [`Standing`]: crate::domain::shelf::freshness::Standing
//! [`StatusFilter::new`]: crate::domain::shelf::filter::StatusFilter::new
//! [`StatusFilter::admits`]: crate::domain::shelf::filter::StatusFilter::admits
//! [`Assessment::roots_of`]: crate::domain::shelf::freshness::Assessment::roots_of
//! [`Freshness::Degraded`]: crate::domain::shelf::freshness::Freshness::Degraded
//! [`origins_asked`]: crate::domain::shelf::settle::origins_asked
//! [`Foreseen::of`]: crate::domain::shelf::order::Foreseen::of
//! [`settle_all`]: crate::domain::shelf::settle::settle_all
//! [`resolve`]: crate::domain::shelf::lookup::resolve
//! [`RelatedQuery::draft`]: crate::domain::shelf::related::RelatedQuery::draft
//! [domain_trace]: crate::domain::shelf::trace::trace
//! [`ArtifactSource::places`]: super::ports::ArtifactSource::places

use std::collections::{BTreeMap, BTreeSet};

use crate::domain::id::DocId;
use crate::domain::location::RelPath;
use crate::domain::nonempty::{NonEmptySet, NonEmptyVec};
use crate::domain::shape::{FileShape, Writer};
use crate::domain::shelf::artifact::{ArtifactKey, Listings};
use crate::domain::shelf::build::front_matter_shape;
use crate::domain::shelf::commits::{CommitsFile, MapState};
use crate::domain::shelf::doc::LinkNamed;
use crate::domain::shelf::filter::{StatusFilter, StatusFilterAsk};
use crate::domain::shelf::freshness::{Assessment, Cause, Holding, Notice};
use crate::domain::shelf::impact::{self, ImpactEntry};
use crate::domain::shelf::ledger::{JudgedAt, MovedTo, PinnedNames, Quorum};
use crate::domain::shelf::lookup::{Reference, Resolution, resolve};
use crate::domain::shelf::map::ShelfMap;
use crate::domain::shelf::notice::NoticeKey;
use crate::domain::shelf::order::Foreseen;
use crate::domain::shelf::place::{Place, PlacePlan};
use crate::domain::shelf::placement::Placement;
use crate::domain::shelf::reach::{Reach, walk};
use crate::domain::shelf::related::{Corpus, NoText, RelatedQuery};
use crate::domain::shelf::schema::BookName;
use crate::domain::shelf::settle::{origins_asked, settle_all};
use crate::domain::shelf::sharing::{SharedPart, SharingCheck};
use crate::domain::shelf::stats;
use crate::domain::shelf::store::Noticed;
use crate::domain::shelf::trace::{LinkEnd, trace};
use crate::domain::shelf::units::{self, UnitsOf};
use crate::domain::shelf::unmet;
use crate::domain::shelf::vocabulary_use::VocabularyAsk;
use crate::domain::shelf::within::End;

use super::ShelfApp;
use super::cover::{NoticeNext, artifact_lists};
use super::ends::EndAsks;
use super::error::ShelfError;
use super::load::{CoverRead, Loaded, View, cover_reading, load, load_with, now, schema_of};
use super::ports::{
    ArtifactSource, CommitsRead, Linked, SharingSource, ShelfCommits, ShelfPort, ShelfRead,
    ShelfSharing, commits_file, port,
};
use super::report::{
    Absent, Awaiting, BookCount, BookFrontMatter, BookLinks, BookLinksReport, BooksCheck,
    CommitsCheck, DeclarationCheck, DownstreamEdge, FrontMatterShapes, Gate, GetReport,
    ImpactReport, ImpactWithin, MapReport, MovedAway, ReachReport, ReachedArtifact, ReachedDoc,
    RelatedReport, RelatedRequest, RelatedRow, SettledOrigin, StaleEntry, StaleReport, StatsReport,
    StatusReport, TraceReport, Uncovered, UnitsReport, Unknown, UpstreamEdge, UpstreamEnd,
    VocabularyReport,
};
use super::state::Side;

/// The identity a reference names, or why it names none.
// The error is read once and ends the use case; it is not a hot path.
#[allow(clippy::result_large_err)]
pub(super) fn identity(loaded: &Loaded, reference: &Reference) -> Result<DocId, ShelfError> {
    match resolve(&loaded.shelf, &loaded.ledger, reference) {
        Resolution::Found(id) | Resolution::LedgerOnly { id, .. } | Resolution::Shown(id) => Ok(id),
        Resolution::Missing => Err(ShelfError::NotFound {
            reference: reference.clone(),
        }),
        Resolution::Ambiguous(candidates) => Err(ShelfError::Ambiguous {
            reference: reference.clone(),
            candidates,
        }),
        Resolution::NoIdentity(files) => Err(ShelfError::NoIdentity {
            reference: reference.clone(),
            files,
        }),
        Resolution::UnknownBook(book) => Err(ShelfError::UnknownBook {
            reference: Some(reference.clone()),
            book,
        }),
        Resolution::NotAKeyOf { book, problem } => Err(ShelfError::NotAKeyOf {
            reference: reference.clone(),
            book,
            problem,
        }),
        Resolution::NotAKeyOfAnyBook => Err(ShelfError::NotAKeyOfAnyBook {
            reference: reference.clone(),
        }),
    }
}

/// The documents references name across the two ends of a change: each at the end
/// before, or, only when it names nothing there, at the end after, whose answer (a
/// document or an error) is then the answer. A reference names nothing before when
/// no document has it there, and when the declaration before cannot read it as one:
/// a book the change adds, or a key only the declaration after takes.
// The error is read once and ends the use case; it is not a hot path.
#[allow(clippy::result_large_err)]
fn named_across(
    before: &Loaded,
    after: &Loaded,
    references: &NonEmptyVec<Reference>,
) -> Result<NonEmptySet<DocId>, ShelfError> {
    let one = |reference: &Reference| match identity(before, reference) {
        Err(
            ShelfError::NotFound { .. }
            | ShelfError::UnknownBook { .. }
            | ShelfError::NotAKeyOf { .. }
            | ShelfError::NotAKeyOfAnyBook { .. },
        ) => identity(after, reference),
        answered => answered,
    };
    let mut named = NonEmptySet::new(one(references.first())?, []);
    for reference in references.iter().skip(1) {
        named.insert(one(reference)?);
    }
    Ok(named)
}

/// The files of the ledger of one end that are no record that could be read.
fn unread_records(loaded: &Loaded) -> Vec<RelPath> {
    loaded.unreadable.iter().map(|u| u.file.clone()).collect()
}

/// One end of a change as the gate reads it.
fn end_of<'a>(loaded: &'a Loaded, unreadable_records: &'a [RelPath]) -> End<'a> {
    End {
        shelf: &loaded.shelf,
        ledger: &loaded.ledger,
        records: &loaded.records,
        unreadable_records,
    }
}

impl<P: ShelfSharing + ShelfCommits> ShelfApp<P> {
    /// Check the map of who commits under which name, the declaration of the books,
    /// the documents and the ledger, and say everything that is wrong: the problems of
    /// the map, the problems of the declaration, the files that are not valid
    /// documents, the cycles, the records that contradict one another or could not be
    /// read, and the parts a clone must have that the version control leaves out
    /// ([`SharingCheck::of`] of what [`SharingSource`] answers for
    /// [`SharedPart::GATE`]).
    ///
    /// The map is read first, apart from the declaration and whatever it is
    /// ([`BooksCheck::commits`]): whether it can be used is
    /// [`CommitsFile::state`]'s, and while it is there and is no link, a ledger read
    /// through a link is a problem too. No map is no problem, and then the ledger's
    /// directory is not looked at.
    ///
    /// A declaration that is not sound is an answer, not an error, and then nothing
    /// else of it is read, the version control not asked: there is no way to tell which
    /// files are books without it. A version control that is there and cannot be
    /// asked is [`ShelfError::Port`], a run that failed, never a clean answer.
    pub async fn books_check(&self) -> Result<BooksCheck, ShelfError> {
        let commits = self.commits_check().await?;
        let declaration = self.declaration_check().await?;
        Ok(BooksCheck {
            commits,
            declaration,
        })
    }

    /// What is wrong with the map at the side after, read through
    /// [`CommitsFile::state`] alone.
    async fn commits_check(&self) -> Result<Vec<CommitsCheck>, ShelfError> {
        let file = commits_file(
            self.ports
                .commits()
                .read(Side::After)
                .await
                .map_err(port(ShelfPort::Commits))?,
        );
        let mut commits = Vec::new();
        match file.state() {
            MapState::Absent => return Ok(commits),
            MapState::Rule(_) => {}
            MapState::Unusable(why) => commits.push(CommitsCheck::Unusable(why)),
        }
        // A `.whyshelf` that is a link makes both the map and the ledger go through it:
        // one link, told once, as the map's.
        if !matches!(file, CommitsFile::ThroughLink)
            && let Linked::ThroughLink = self
                .ports
                .commits()
                .ledger_linked(Side::After)
                .await
                .map_err(port(ShelfPort::Commits))?
        {
            commits.push(CommitsCheck::LedgerThroughLink);
        }
        Ok(commits)
    }
}

impl<P: ShelfSharing> ShelfApp<P> {
    /// The part of `check` read through the declaration (the page of
    /// [`books_check`](Self::books_check)).
    async fn declaration_check(&self) -> Result<DeclarationCheck, ShelfError> {
        // `check` is the gate on a cover of artifacts, so it always asks the adapters
        // for the names the selections take.
        let CoverRead {
            schema,
            loaded,
            assessment,
            notice,
        } = match cover_reading(&self.ports).await? {
            Ok(read) => read,
            Err(problems) => return Ok(DeclarationCheck::SchemaInvalid(problems)),
        };
        let sharing = SharingCheck::of(
            self.ports
                .sharing()
                .ignored(&SharedPart::GATE)
                .await
                .map_err(port(ShelfPort::Sharing))?,
        );
        let view = View {
            loaded: &loaded,
            assessment: &assessment,
        };
        // What can settle each notice: the names pinned with nothing behind them, as
        // the readings of the names the documents write say, and the subjects the
        // domain makes of the notices.
        let gone = PinnedNames::of(&loaded.ledger).gone(&loaded.artifacts);
        let next = NoticeNext::of(&assessment, &gone);
        let next = &next;
        let tally = loaded.shelf.tally_by_book();
        let books = schema
            .books()
            .values()
            .map(|book| BookCount {
                name: book.name().clone(),
                dir: book.dir().clone(),
                tally: tally.get(book.name()).copied().unwrap_or_default(),
                skipped: loaded
                    .shelf
                    .skipped()
                    .iter()
                    .filter(|file| file.book() == book.name())
                    .cloned()
                    .collect(),
            })
            .collect();
        let uncovered = assessment
            .standings()
            .keys()
            .flat_map(|id| {
                let key = loaded.shelf.doc(*id).map(|doc| doc.key().clone());
                assessment
                    .notices_of(*id)
                    .iter()
                    .filter_map(move |notice| match notice {
                        Notice::NotCovered {
                            book,
                            link,
                            severity,
                        } => Some(Uncovered {
                            doc: *id,
                            key: key.clone(),
                            book: book.clone(),
                            link: link.clone(),
                            severity: *severity,
                        }),
                        _ => None,
                    })
            })
            .collect();
        let absent = assessment
            .standings()
            .keys()
            .flat_map(|id| {
                let key = loaded.shelf.doc(*id).map(|doc| doc.key().clone());
                assessment
                    .notices_of(*id)
                    .iter()
                    .filter_map(move |notice| match notice {
                        Notice::ArtifactAbsent { link, artifact } => Some(Absent {
                            doc: *id,
                            key: key.clone(),
                            link: link.clone(),
                            artifact: artifact.clone(),
                            next: next.of_key(&NoticeKey {
                                doc: *id,
                                link: link.clone(),
                                artifact: artifact.clone(),
                            }),
                        }),
                        _ => None,
                    })
            })
            .collect();
        let unknown = assessment
            .standings()
            .keys()
            .flat_map(|id| {
                let key = loaded.shelf.doc(*id).map(|doc| doc.key().clone());
                assessment
                    .notices_of(*id)
                    .iter()
                    .filter_map(move |notice| match notice {
                        Notice::ArtifactUnknown {
                            link,
                            artifact,
                            why,
                        } => Some(Unknown {
                            doc: *id,
                            key: key.clone(),
                            link: link.clone(),
                            artifact: artifact.clone(),
                            why: why.clone(),
                        }),
                        _ => None,
                    })
            })
            .collect();
        // The links behind a move: the `ArtifactMoved` causes of every approval.
        let moved = assessment
            .degraded()
            .flat_map(|(id, degradation)| {
                let key = loaded.shelf.doc(id).map(|doc| doc.key().clone());
                degradation
                    .causes()
                    .iter()
                    .filter_map(move |cause| match cause {
                        Cause::ArtifactMoved { link, written, pin } => Some(MovedAway {
                            doc: id,
                            key: key.clone(),
                            link: link.clone(),
                            artifact: written.clone(),
                            moved_to: pin.read_as().clone(),
                            declared: pin.moved().map(MovedTo::declared)?,
                        }),
                        _ => None,
                    })
            })
            .collect();
        // The approvals that await other names, at any freshness, as the ledger
        // counted them for the assessment.
        let awaiting = assessment
            .standings()
            .iter()
            .filter_map(|(id, standing)| match standing.quorum()? {
                Quorum::Met => None,
                Quorum::Short { readers, need } => Some(Awaiting {
                    doc: *id,
                    key: loaded.shelf.doc(*id).map(|doc| doc.key().clone()),
                    standing: standing.kind(),
                    readers: readers.clone(),
                    need: *need,
                }),
            })
            .collect();
        Ok(DeclarationCheck::Checked {
            books,
            health: view.health(),
            notice,
            unresolved: assessment.link_faults().to_vec(),
            uncovered,
            absent,
            rules: schema.check_rules().clone(),
            unmet: unmet::of(&loaded.shelf, &loaded.ledger, assessment.standings()),
            unknown,
            moved,
            awaiting,
            same_meaning_short: loaded.ledger.same_meaning_short(&loaded.shelf),
            reinterpretable: loaded.ledger.reinterpret_candidates(&loaded.shelf),
            reinterpretation_warnings: loaded.ledger.reinterpretation_warnings(),
            collisions: loaded.shelf.collisions(),
            artifacts: artifact_lists(assessment.cover(), None),
            cover: assessment.cover().clone(),
            names: loaded.names(),
            sharing,
        })
    }
}

impl<P: ShelfRead> ShelfApp<P> {
    /// What the declaration of the books says: every book and every link, in its
    /// order ([`ShelfMap::of`]).
    ///
    /// It reads the declaration and nothing else, no document and no ledger. A
    /// declaration that is not sound is an answer, as for
    /// [`books_check`](Self::books_check).
    pub async fn map(&self) -> Result<MapReport, ShelfError> {
        Ok(match schema_of(&self.ports, Side::After).await? {
            Ok(schema) => MapReport::Mapped(ShelfMap::of(&schema)),
            Err(problems) => MapReport::SchemaInvalid(problems),
        })
    }

    /// What the front matter of a document of each book may hold, in the order the
    /// declaration writes the books ([`front_matter_shape`]).
    ///
    /// It reads the declaration and nothing else, no document and no ledger. A
    /// declaration that is not sound is [`ShelfError::Schema`] with its problems, and
    /// none is [`ShelfError::NoDeclaration`].
    pub async fn front_matter_shapes(&self) -> Result<FrontMatterShapes, ShelfError> {
        let schema = schema_of(&self.ports, Side::After)
            .await?
            .map_err(ShelfError::Schema)?;
        let books = schema
            .books()
            .values()
            .map(|book| BookFrontMatter {
                book: book.name().clone(),
                dir: book.dir().clone(),
                file: FileShape {
                    writer: Writer::Project,
                    shape: front_matter_shape(book),
                },
            })
            .collect();
        Ok(FrontMatterShapes { books })
    }

    /// Every document with what was decided about it and whether the decision still
    /// holds: [`status_filtered`](Self::status_filtered) with nothing asked.
    pub async fn status(&self) -> Result<StatusReport, ShelfError> {
        self.status_filtered(&StatusFilterAsk::default()).await
    }

    /// The documents that pass a filter by book, standing, field and place, each with
    /// what was decided about it and whether the decision still holds.
    ///
    /// Whether the filter fits the declaration, and whether a document passes it, are
    /// [`StatusFilter`]'s (its page says the rule); this reads the declaration, asks
    /// the first, loads, plans the page, and keeps the rows the plan admits. A place
    /// needs where artifacts live: the adapters are asked once for the artifacts of
    /// the documents the other kinds admit, and not at all when no place is asked or
    /// none of them stands on an artifact. A declaration that is not sound is
    /// [`ShelfError::Schema`], as for [`status`](Self::status), and a filter that does
    /// not fit it is [`ShelfError::Filter`] with every problem; the documents are not
    /// read then. The answer carries the filter as given, what the place selected
    /// (`places`, when one was asked), and its `health` and `names` are of the whole
    /// project, not of the rows.
    pub async fn status_filtered(&self, ask: &StatusFilterAsk) -> Result<StatusReport, ShelfError> {
        let schema = schema_of(&self.ports, Side::After)
            .await?
            .map_err(ShelfError::Schema)?;
        let filter = StatusFilter::new(&schema, ask.clone()).map_err(ShelfError::Filter)?;
        let Noticed {
            answer: loaded,
            notice,
        } = load_with(&self.ports, Side::After, &schema, now(&self.ports).await?).await?;
        let assessment = loaded.assess(&Listings::NotAsked);
        let view = View {
            loaded: &loaded,
            assessment: &assessment,
        };
        let plan = filter.plan(&loaded.shelf, assessment.standings(), &loaded.ledger);
        let placements = self.placements(&plan.asks()).await?;
        let page = plan.admit(&placements);
        let rows = page.ids.iter().map(|id| view.row(*id)).collect();
        Ok(StatusReport {
            rows,
            filters: filter.ask().clone(),
            places: page.places,
            names: loaded.names(),
            health: view.health(),
            notice,
        })
    }

    /// Where the artifacts asked live at the side after, by the adapter of each space
    /// ([`ArtifactSource::places`]), asked once. None asked, none is asked of the
    /// adapters, and the answer is empty. What a name with no answer is, is the
    /// domain's (`Placement::unanswered`).
    async fn placements(
        &self,
        asked: &BTreeSet<ArtifactKey>,
    ) -> Result<BTreeMap<ArtifactKey, Placement>, ShelfError> {
        if asked.is_empty() {
            return Ok(BTreeMap::new());
        }
        self.ports
            .artifacts()
            .places(Side::After, asked)
            .await
            .map_err(port(ShelfPort::Artifacts))
    }

    /// One document: what the reference names, with its standing, its notices and
    /// where the degradation of its approval starts.
    pub async fn get(&self, reference: &Reference) -> Result<GetReport, ShelfError> {
        let Noticed {
            answer: loaded,
            notice,
        } = load(&self.ports).await?;
        let id = identity(&loaded, reference)?;
        let assessment = loaded.assess(&Listings::NotAsked);
        let view = View {
            loaded: &loaded,
            assessment: &assessment,
        };
        Ok(GetReport {
            row: view.row(id),
            doc: loaded.shelf.doc(id).cloned(),
            roots: assessment.roots_of(id),
            covering: assessment.cover().covers_of(id).to_vec(),
            names: loaded.names(),
            health: view.health(),
            notice,
            settled: loaded.ledger.settled_of(id),
        })
    }

    /// What each valid document of the book `book` names in its links to artifacts,
    /// read once at the side after as a check reads them: each link in which it names
    /// an artifact, with the artifacts it names in the order written, by their space
    /// and name ([`Doc::links_named`], the one place a document's links are
    /// read; a blank item, a null, an empty list or a text is told there, and a file
    /// that writes one that is no name is no valid document). Beside them, every file
    /// of the book that is no valid document ([`Shelf::invalid_files_in`], a file with
    /// no `id:` among them): what it names cannot be told. Nothing is decided here.
    ///
    /// A book the declaration does not declare is [`ShelfError::UnknownBook`], never
    /// an empty answer; a declaration that is not sound is [`ShelfError::Schema`].
    ///
    /// [`Doc::links_named`]: crate::domain::shelf::doc::Doc::links_named
    /// [`Shelf::invalid_files_in`]: crate::domain::shelf::build::Shelf::invalid_files_in
    pub async fn book_links(&self, book: &BookName) -> Result<BookLinksReport, ShelfError> {
        let Noticed {
            answer: loaded,
            notice,
        } = load(&self.ports).await?;
        let shelf = &loaded.shelf;
        if shelf.schema().book(book).is_none() {
            return Err(ShelfError::UnknownBook {
                reference: None,
                book: book.clone(),
            });
        }
        let docs = shelf
            .docs()
            .iter()
            .filter(|(id, _)| shelf.book_of(**id) == Some(book))
            .map(|(_, doc)| BookLinks {
                key: doc.key().clone(),
                file: doc.origin().clone(),
                links: doc
                    .links_named()
                    .into_iter()
                    .filter_map(|(name, named)| {
                        let artifacts: Vec<ArtifactKey> = named
                            .into_iter()
                            .filter_map(|named| match named {
                                LinkNamed::Artifact(key) => Some(key.clone()),
                                LinkNamed::Doc(_) | LinkNamed::Written(_) => None,
                            })
                            .collect();
                        (!artifacts.is_empty()).then(|| (name.clone(), artifacts))
                    })
                    .collect(),
            })
            .collect();
        let not_valid = shelf
            .invalid_files_in(book)
            .iter()
            .map(|file| file.origin().clone())
            .collect();
        Ok(BookLinksReport {
            docs,
            not_valid,
            notice,
        })
    }

    /// How many valid documents hold each word of each vocabulary the declaration has
    /// ([`VocabularyAsk::select`], which counts it: [`VocabularyUse`]).
    ///
    /// A name asked that no vocabulary has is [`ShelfError::UnknownVocabulary`], never
    /// an empty answer; a declaration that is not sound is [`ShelfError::Schema`]. With
    /// no name asked, every vocabulary is listed, and a declaration that has none lists
    /// none. A file that is no valid document holds no word and is not counted; the
    /// `health` beside the counts tells it, as it does in every answer that reads the
    /// documents.
    ///
    /// [`VocabularyUse`]: crate::domain::shelf::vocabulary_use::VocabularyUse
    pub async fn vocabulary(&self, ask: &VocabularyAsk) -> Result<VocabularyReport, ShelfError> {
        let Noticed {
            answer: loaded,
            notice,
        } = load(&self.ports).await?;
        let vocabularies = ask
            .select(&loaded.shelf)
            .map_err(|name| ShelfError::UnknownVocabulary { name })?;
        let assessment = loaded.assess(&Listings::NotAsked);
        let view = View {
            loaded: &loaded,
            assessment: &assessment,
        };
        Ok(VocabularyReport {
            vocabularies,
            names: loaded.names(),
            health: view.health(),
            notice,
        })
    }

    /// The approved documents a document or a draft is about, ranked, each with the
    /// tags, the words and the artifacts it shares with it. The features of every
    /// document are made once, by `Corpus`; the query of a document ([`RelatedQuery::of_doc`]
    /// is its shorthand) and the ranking both read them from there. The query of a draft
    /// ([`RelatedQuery::draft`]) is the domain's too, and so are the candidates, what
    /// each shares and their order ([`rank`](crate::domain::shelf::related::rank)); this
    /// reads the shelf and the standings, hands them over, and shows each candidate as a
    /// row. Nothing is cut but by a place.
    ///
    /// A place is a filter and no signal: the ranking is made as it is with none, and
    /// the place only leaves out the candidates that do not stand on an artifact living
    /// in it (`PlacePlan`, the domain's), so the order of those left is the order
    /// without it. The adapters are asked once where the artifacts of every candidate
    /// live, which can be most of the shelf; with no place, none is asked, and
    /// `places` is none.
    ///
    /// A reference that names no document, or several, is the error it is for `get`;
    /// one that names a document with no text (not valid now, or held by no file) is
    /// [`ShelfError::NoText`]; a word of a tag no vocabulary has is
    /// [`ShelfError::NotATag`]. A file that is no valid document is no candidate, and
    /// the `health` tells it.
    pub async fn related(
        &self,
        ask: &RelatedRequest,
        place: Option<&Place>,
    ) -> Result<RelatedReport, ShelfError> {
        let Noticed {
            answer: loaded,
            notice,
        } = load(&self.ports).await?;
        let corpus = Corpus::of(&loaded.shelf);
        let query = match ask {
            RelatedRequest::Doc(reference) => {
                let id = identity(&loaded, reference)?;
                corpus.query(id).map_err(|_: NoText| ShelfError::NoText {
                    reference: reference.clone(),
                })?
            }
            RelatedRequest::Draft {
                text,
                tags,
                artifacts,
            } => RelatedQuery::draft(&loaded.shelf, text, tags, artifacts)?,
        };
        let assessment = loaded.assess(&Listings::NotAsked);
        let view = View {
            loaded: &loaded,
            assessment: &assessment,
        };
        let ranked = corpus.rank(assessment.standings(), &query).into_vec();
        let (ranked, places) = match place {
            None => (ranked, None),
            Some(place) => {
                let plan = PlacePlan::of(
                    place,
                    ranked.iter().map(|related| related.id()),
                    &loaded.shelf,
                    &loaded.ledger,
                );
                let placements = self.placements(&plan.asks()).await?;
                let in_place = plan.select(&placements);
                let kept = ranked
                    .into_iter()
                    .filter(|related| in_place.admits(related.id()))
                    .collect();
                (kept, Some(in_place))
            }
        };
        let related = ranked
            .into_iter()
            .map(|related| RelatedRow {
                row: view.row(related.id()),
                related,
            })
            .collect();
        Ok(RelatedReport {
            query,
            related,
            places,
            names: loaded.names(),
            health: view.health(),
            notice,
        })
    }

    /// What a document is linked to, and what is linked to it, each node with where
    /// it stands. The walk is the domain's ([`trace`]); this shows each document it
    /// reaches as a row.
    pub async fn trace(&self, reference: &Reference) -> Result<TraceReport, ShelfError> {
        let Noticed {
            answer: loaded,
            notice,
        } = load(&self.ports).await?;
        let id = identity(&loaded, reference)?;
        let assessment = loaded.assess(&Listings::NotAsked);
        let view = View {
            loaded: &loaded,
            assessment: &assessment,
        };
        let walked = trace(&loaded.shelf, id);
        let upstream = walked
            .upstream
            .into_iter()
            .map(|edge| UpstreamEdge {
                from: edge.holder,
                link: edge.link,
                propagation: edge.propagation,
                depth: edge.depth,
                to: match edge.end {
                    LinkEnd::Doc(target) => UpstreamEnd::Doc(Box::new(view.row(target))),
                    LinkEnd::Unresolved(unresolved) => UpstreamEnd::Unresolved(unresolved),
                    LinkEnd::Artifact(artifact) => UpstreamEnd::Artifact(artifact),
                },
            })
            .collect();
        let downstream = walked
            .downstream
            .into_iter()
            .filter_map(|edge| match edge.end {
                LinkEnd::Doc(to) => Some(DownstreamEdge {
                    to,
                    link: edge.link,
                    propagation: edge.propagation,
                    depth: edge.depth,
                    holder: Box::new(view.row(edge.holder)),
                }),
                // A walk down only follows resolved links to documents.
                LinkEnd::Unresolved(_) | LinkEnd::Artifact(_) => None,
            })
            .collect();
        Ok(TraceReport {
            root: view.row(id),
            upstream,
            downstream,
            names: loaded.names(),
            health: view.health(),
            notice,
        })
    }

    /// What depends on the documents the references name, and what all of them stand
    /// on: every document reached by a walk down their `Depends` links, the artifacts
    /// each stands on (its links to artifacts now and the pins of its approval) with
    /// where each lives, the files of the project all of it is in, and what may depend
    /// on them that the walk could not read. The rules are the domain's
    /// ([`reach`](crate::domain::shelf::reach)); where an artifact lives is its
    /// adapter's ([`ArtifactSource::places`]). It reads the side after, as every
    /// command but one that compares two ends of a change does.
    ///
    /// A reference that names no document, or several, is the error it is for `get`;
    /// a document only the ledger knows is reached, and gone.
    pub async fn reach(
        &self,
        references: &NonEmptyVec<Reference>,
    ) -> Result<ReachReport, ShelfError> {
        let Noticed {
            answer: loaded,
            notice,
        } = load(&self.ports).await?;
        let first = identity(&loaded, references.first())?;
        let mut named = NonEmptySet::new(first, []);
        for reference in references.iter().skip(1) {
            named.insert(identity(&loaded, reference)?);
        }
        let assessment = loaded.assess(&Listings::NotAsked);
        let view = View {
            loaded: &loaded,
            assessment: &assessment,
        };
        let reach = Reach::of(&named, &loaded.shelf, &loaded.ledger);
        let asked: BTreeSet<ArtifactKey> = reach.artifacts().keys().cloned().collect();
        let placements = match asked.is_empty() {
            true => BTreeMap::new(),
            false => self
                .ports
                .artifacts()
                .places(Side::After, &asked)
                .await
                .map_err(port(ShelfPort::Artifacts))?,
        };
        let found = reach.files(&loaded.shelf, &placements);
        let docs = found
            .docs
            .into_iter()
            .map(|(id, files)| ReachedDoc {
                row: view.row(id),
                named: named.contains(&id),
                files,
            })
            .collect();
        let artifacts = found
            .artifacts
            .into_iter()
            .map(|(artifact, placed)| ReachedArtifact {
                artifact,
                by: placed.by,
                placement: placed.placement,
            })
            .collect();
        Ok(ReachReport {
            docs,
            artifacts,
            files: found.files,
            gone: found.gone.into_iter().collect(),
            untold: reach.untold().copied(),
            names: loaded.names(),
            health: view.health(),
            notice,
        })
    }

    /// Whether a change makes approvals not hold: the two ends of it, read the one way
    /// the run names ([`ShelfRead::way`]), each judged at the one time read once from
    /// the clock, so an expiry changes with the records alone; and for every document
    /// either lists, its holding at each end and what the change made of it. The
    /// rules are the domain's ([`impact`]).
    pub async fn impact(&self) -> Result<ImpactReport, ShelfError> {
        let (before, after) = self.both_ends(EndAsks::NotAsked).await?;
        let entries = impact::impact(
            (&before.answer.0.shelf, &before.answer.1),
            (&after.answer.0.shelf, &after.answer.1),
        );
        Ok(self.impact_report(before, after, entries))
    }

    /// [`impact`](Self::impact), and whether the change stays inside the reach of the
    /// documents the references name, as the shelf stood before it: for every
    /// document, whether the change reaches it and where it stands against that
    /// reach. The rules are the domain's ([`within`](crate::domain::shelf::within)).
    ///
    /// A reference is resolved at the end before the change; only when it names
    /// nothing there (no document has it, or the declaration before cannot read it: a
    /// book the change adds, a key only the declaration after takes) is it resolved
    /// at the end after (so a document the change adds can be named), and that end's
    /// answer, a document or an error, is the answer. An error is the one it is for
    /// `get`. The gate is always in the answer ([`ImpactWithin`]).
    pub async fn impact_within(
        &self,
        references: &NonEmptyVec<Reference>,
    ) -> Result<ImpactWithin, ShelfError> {
        let (before, after) = self.both_ends(EndAsks::NotAsked).await?;
        let (loaded_before, loaded_after) = (&before.answer.0, &after.answer.0);
        let named = named_across(loaded_before, loaded_after, references)?;
        // Both directions from one set of identities, each row paired with its other;
        // the rows of the answer are the forward ones, as `impact` builds them.
        let rows = impact::both_ways(
            (&loaded_before.shelf, &before.answer.1),
            (&loaded_after.shelf, &after.answer.1),
        );
        let walked = walk(&named, &loaded_before.shelf);
        let (unread_before, unread_after) =
            (unread_records(loaded_before), unread_records(loaded_after));
        let within = crate::domain::shelf::within::within(
            named,
            walked,
            end_of(loaded_before, &unread_before),
            end_of(loaded_after, &unread_after),
            &rows,
        );
        let entries = rows.into_iter().map(|(forward, _)| forward).collect();
        Ok(ImpactWithin {
            impact: self.impact_report(before, after, entries),
            within,
        })
    }

    /// The answer of `impact` from the one reading of both ends of a change
    /// ([`both_ends`](Self::both_ends)) and the rows made of them.
    fn impact_report(
        &self,
        before: Noticed<(Loaded, Assessment)>,
        after: Noticed<(Loaded, Assessment)>,
        entries: Vec<ImpactEntry>,
    ) -> ImpactReport {
        let Noticed {
            answer: (before, was),
            notice: told_before,
        } = before;
        let Noticed {
            answer: (after, is),
            notice: told_after,
        } = after;
        let health = |loaded: &Loaded, assessment| View { loaded, assessment }.health();
        ImpactReport {
            way: self.ports.way(),
            entries,
            names_before: before.names(),
            names_after: after.names(),
            health_before: health(&before, &was),
            health_after: health(&after, &is),
            notice: told_before.merge(told_after),
        }
    }

    /// The approvals that no longer hold, the strongest degradation first, each with
    /// where it starts to fail.
    pub async fn stale(&self) -> Result<StaleReport, ShelfError> {
        let Noticed {
            answer: loaded,
            notice,
        } = load(&self.ports).await?;
        let assessment = loaded.assess(&Listings::NotAsked);
        let view = View {
            loaded: &loaded,
            assessment: &assessment,
        };
        // Each document is asked once whether its approval holds, and both lists are
        // made from that answer alone.
        let mut entries: Vec<StaleEntry> = Vec::new();
        let mut unknown: Vec<Unknown> = Vec::new();
        let mut gates = Vec::new();
        for id in assessment.standings().keys() {
            let holding = assessment.holding(&loaded.shelf, *id);
            gates.push(Gate::from(&holding));
            let untold = match holding {
                Holding::DoesNotHold {
                    level,
                    roots,
                    untold,
                } => {
                    entries.push(StaleEntry {
                        row: view.row(*id),
                        level,
                        roots,
                    });
                    untold
                }
                Holding::CannotTell { untold, .. } => untold.into_vec(),
                Holding::NotThere | Holding::Pending | Holding::Against(_) | Holding::Holds(_) => {
                    continue;
                }
            };
            let key = loaded.shelf.doc(*id).map(|doc| doc.key().clone());
            unknown.extend(untold.into_iter().map(|pin| Unknown {
                doc: *id,
                key: key.clone(),
                link: pin.link,
                artifact: pin.artifact,
                why: pin.why,
            }));
        }
        entries.sort_by(|a, b| b.level.cmp(&a.level).then(a.row.id.cmp(&b.row.id)));
        // What the approving commands would approve, foreseen once for every origin,
        // and each origin settled with it.
        let foreseen = Foreseen::of(
            &loaded.shelf,
            &loaded.ledger,
            &assessment,
            origins_asked(assessment.origins()),
        );
        let origins = settle_all(foreseen)
            .into_iter()
            .map(|(group, settled)| SettledOrigin {
                group,
                next: settled.next,
                withheld: settled.withheld,
            })
            .collect();
        Ok(StaleReport {
            entries,
            origins,
            unknown,
            held: Gate::fold(gates),
            names: loaded.names(),
            health: view.health(),
            notice,
        })
    }

    /// What does not hold, divided into units of work that share nothing: the
    /// approvals that no longer hold, and with [`UnitsOf::DegradedAndPending`] the
    /// pending documents too. The rules are the domain's
    /// ([`units`]): it reads what to divide once
    /// ([`plan`](units::plan)), asks the adapters where the artifacts those stand on
    /// live ([`ArtifactSource::places`], once, at the side after, and not at all when
    /// none is stood on), and divides by the answers ([`divide`](units::divide)). An
    /// adapter that cannot say where a name lives answers so for that name; an error
    /// of the ask as a whole is [`ShelfError::Port`].
    pub async fn units(&self, of: UnitsOf) -> Result<UnitsReport, ShelfError> {
        let Noticed {
            answer: loaded,
            notice,
        } = load(&self.ports).await?;
        let assessment = loaded.assess(&Listings::NotAsked);
        let view = View {
            loaded: &loaded,
            assessment: &assessment,
        };
        let plan = units::plan(&loaded.shelf, &loaded.ledger, &assessment, of);
        let asked = plan.asks();
        let placements = match asked.is_empty() {
            true => BTreeMap::new(),
            false => self
                .ports
                .artifacts()
                .places(Side::After, &asked)
                .await
                .map_err(port(ShelfPort::Artifacts))?,
        };
        Ok(UnitsReport {
            units: units::divide(plan, &placements),
            names: loaded.names(),
            health: view.health(),
            notice,
        })
    }

    /// How the work went, from the ledger and the documents: the measures of
    /// [`stats::of`], of the records at or after
    /// `since` when it is given.
    ///
    /// No measure reads a clock: each time is one a record or an identity carries.
    /// The project is read as for every answer, and `health` beside the measures is
    /// read as every answer's is (the load reads the clock for the assessment it
    /// comes from, which changes no measure).
    pub async fn stats(&self, since: Option<JudgedAt>) -> Result<StatsReport, ShelfError> {
        let Noticed {
            answer: loaded,
            notice,
        } = load(&self.ports).await?;
        let assessment = loaded.assess(&Listings::NotAsked);
        let view = View {
            loaded: &loaded,
            assessment: &assessment,
        };
        Ok(StatsReport {
            stats: stats::of(&loaded.ledger, &loaded.shelf, since),
            names: loaded.names(),
            health: view.health(),
            notice,
        })
    }
}
