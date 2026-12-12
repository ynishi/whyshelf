//! Building what every use case stands on: the schema, the shelf and the ledger.
//!
//! This is the whole of the application's part in the question "what is the state of
//! the documents": it asks the ports for what they hold and hands it to the three
//! entries of the domain ([`Schema::declared`], [`Shelf::build`], [`Ledger::build`]),
//! in that order, and decides nothing itself. [`View`] then shows an identity as a
//! [`Row`], with what the model said about it, and shows no more than the model said.
//!
//! ```text
//!   BookSchemaSource -> declared_schema --Schema::selection_asks--> ArtifactSource::select
//!                          |            --the words of [space.*]---> ArtifactSource::vouch
//!                          |  (the answers, then Schema::declared: expand, then validate,
//!                          |   with ArtifactSource::presets, ::spaces)
//!                          |  dirs of the books
//!   DocSource <------------+
//!        |
//!        v  readings --Shelf::artifact_asks--> ArtifactSource::resolve (per space: present,
//!        |             (with Schema::vouched)  absent, cannot tell, or not a name)
//!        |                                            |
//!        v                                            v  ArtifactReadings
//!   Shelf::build <------------------------------------+
//!        |
//!        +---------------+--> Admit::of (who may decide, the book of each document)
//!                        |        |
//!                        +--> Loaded --assess--> Assessment --> View --> reports
//!   LedgerRead -> Ledger::build <-+
//!   Clock ---------------------------------------^ (now)
//!
//!   (no name written in a link to artifacts: the ArtifactSource is not asked to resolve)
//! ```
//!
//! The shelf is built with the versions of the interpretation this build has
//! ([`Interpretations`]: the document's, and each space's as its adapter says it), and
//! a ledger with a pin made under a newer one than that is refused
//! ([`ShelfError::NewerInterpretation`]): no answer is given from hashes this build
//! cannot read. A ledger with a record of a newer form is read, and written to by no
//! one ([`Loaded::take`]).
//!
//! Every port is read at one [`Side`] of a change, and the time is read once, by the
//! use case, before it ([`now`]): [`load_at`] is the one reading of a side, with that
//! time, and [`load`] is the reading of [`Side::After`] with a time read for it. A use
//! case that reads both sides of a change reads the time once, and both sides with it.
//!
//! A load, and the listings, answer a [`Noticed`]: beside what was read, what the
//! reading of the artifacts told of the store of content by address. A use case that
//! reads merges it into its report; one that writes takes `.answer` and says so.

use std::collections::{BTreeMap, BTreeSet};

use crate::domain::id::DocId;
use crate::domain::nonempty::NonEmptyVec;
use crate::domain::shelf::artifact::{
    ArtifactReadings, Listings, Selection, SelectionChecks, Space, VouchChecks, VouchedSpaces,
};
use crate::domain::shelf::build::Shelf;
use crate::domain::shelf::committed::RecordFiles;
use crate::domain::shelf::drift::{
    ArtifactReinterpretation, InterpretationCheck, Interpretations, VersionChange,
    interpretation_of,
};
use crate::domain::shelf::freshness::{Assessment, assess};
use crate::domain::shelf::ledger::{
    Admit, AdmittedRecord, JudgedAt, Ledger, PinnedInterpretation, Record,
};
use crate::domain::shelf::schema::{Schema, SchemaProblem, ShelfDecl, Undeclared};
use crate::domain::shelf::store::{Noticed, StoreNotice};

use super::error::{Interpreter, NewerInterpretation, ShelfError};
use super::ports::{
    ArtifactSource, BookSchemaSource, Clock, DocSource, EarlierSource, LedgerRead, ShelfPort,
    ShelfRead, UnreadableRecord, UnreadableWhy, port,
};
use super::report::{Health, Names, Row};
use super::state::Side;

/// What the ports gave, built by the domain.
#[derive(Debug)]
pub(super) struct Loaded {
    pub(super) shelf: Shelf,
    pub(super) ledger: Ledger,
    /// What the ledger was read with of who may decide, and is built again with.
    admit: Admit,
    /// The records the ledger was built from, so that a run of judgements can build it
    /// again with the ones it adds.
    pub(super) records: Vec<Record>,
    pub(super) unreadable: Vec<UnreadableRecord>,
    /// The files each record was read from, for the rule of who committed it.
    pub(super) files: RecordFiles,
    /// What the artifact source answered for the names the documents link to, with
    /// the addresses: a judgement keeps the address of what it pinned from here, so
    /// the address and the hash are of one reading.
    pub(super) artifacts: ArtifactReadings,
    pub(super) now: JudgedAt,
}

/// Read the project as it is ([`Side::After`]) through the ports and build the shelf
/// and the ledger, at a time read once for the reading ([`now`]).
///
/// A declaration that is not sound is [`ShelfError::Schema`]: nothing can be read
/// through it; none is [`ShelfError::NoDeclaration`]. (A use case that answers such a
/// declaration, or holds what it is asked against the declaration before the
/// documents are read, as `check`,
/// `status` with a filter, `cover` and `unlinked` do, reads the schema itself with
/// [`schema_of`] and the rest with [`load_with`], at the side and the time it gives.)
pub(super) async fn load<P: ShelfRead>(ports: &P) -> Result<Noticed<Loaded>, ShelfError> {
    let now = now(ports).await?;
    load_at(ports, Side::After, now).await
}

/// Read the project at `side` through the ports and build the shelf and the ledger,
/// judged at `now`, which the caller read once: the reading of a side for a use case
/// that needs nothing of the declaration first.
pub(super) async fn load_at<P: ShelfRead>(
    ports: &P,
    side: Side,
    now: JudgedAt,
) -> Result<Noticed<Loaded>, ShelfError> {
    let schema = schema_of(ports, side).await?.map_err(ShelfError::Schema)?;
    load_with(ports, side, &schema, now).await
}

/// Now, read once from the clock: the time every side a use case reads is judged at.
pub(super) async fn now<P: ShelfRead>(ports: &P) -> Result<JudgedAt, ShelfError> {
    ports.clock().now().await.map_err(port(ShelfPort::Clock))
}

/// The schema at `side`, or all its problems; no declaration there is
/// [`ShelfError::NoDeclaration`] ([`Undeclared::into_error`]).
pub(super) async fn schema_of<P: ShelfRead>(
    ports: &P,
    side: Side,
) -> Result<Result<Schema, NonEmptyVec<SchemaProblem>>, ShelfError> {
    match declared(ports, side).await? {
        Declared::Sound(schema) => Ok(Ok(schema)),
        Declared::Undeclared(Undeclared::Unsound(problems)) => Ok(Err(problems)),
        Declared::Undeclared(missing @ Undeclared::Missing) => Err(missing.into_error(side)),
    }
}

/// Whether a side has a declaration that can be used: the one place it is decided,
/// from what the port of the declaration answered ([`declared`]).
#[derive(Debug)]
pub(super) enum Declared {
    /// It is there and sound.
    Sound(Schema),
    /// It has problems, or is not there.
    Undeclared(Undeclared),
}

/// The declaration at `side`, as a [`Declared`]: none there is
/// [`Undeclared::Missing`], one with problems [`Undeclared::Unsound`]; a declaration
/// that cannot be read is the port's error.
pub(super) async fn declared<P: ShelfRead>(ports: &P, side: Side) -> Result<Declared, ShelfError> {
    let decl = ports
        .schemas()
        .declarations(side)
        .await
        .map_err(port(ShelfPort::Schema))?;
    let Some(decl) = decl else {
        return Ok(Declared::Undeclared(Undeclared::Missing));
    };
    Ok(match declared_schema(decl, ports.artifacts())? {
        Ok(schema) => Declared::Sound(schema),
        Err(problems) => Declared::Undeclared(Undeclared::Unsound(problems)),
    })
}

impl Undeclared {
    /// The error of a command that stops on a side whose declaration cannot be used:
    /// the one place it is made. Problems are [`ShelfError::Schema`] (the request is
    /// wrong: mend the declaration); none there is [`ShelfError::NoDeclaration`] (the
    /// run failed: a root that is not the project's, or a project not set up yet).
    pub(super) fn into_error(self, side: Side) -> ShelfError {
        match self {
            Self::Unsound(problems) => ShelfError::Schema(problems),
            Self::Missing => ShelfError::NoDeclaration { side },
        }
    }
}

/// The schema of a declaration, or all its problems: the one way a declaration
/// becomes a [`Schema`] in the application, for `load` and for `init`.
///
/// The selections of the `cover` of its links to artifacts
/// ([`Schema::selection_asks`]) are put to the adapters of their spaces
/// ([`ArtifactSource::select`], which does no I/O), and what they answered is handed
/// to [`Schema::declared`], which refuses a `cover` whose selection its space does
/// not read. The asks and the check read the same declaration the same way (the
/// domain's, once), so no selection is left without an answer; one that was would be
/// read as a space that cannot list, and refused.
///
/// The words each space of `[space.<space>]` vouches for are put to the adapter of the
/// space the same way ([`ArtifactSource::vouch`], no I/O), and what it answered is
/// handed to [`Schema::declared`] too, which says whether the space may take words at
/// all. A text that is no space is not asked about (`declared` tells it).
// The problems are the answer, read once per run; it is not a hot path.
#[allow(clippy::result_large_err)]
pub(super) fn declared_schema<A: ArtifactSource>(
    decl: ShelfDecl,
    artifacts: &A,
) -> Result<Result<Schema, NonEmptyVec<SchemaProblem>>, ShelfError> {
    let (presets, spaces) = (artifacts.presets(), artifacts.spaces());
    // `spaces` holds the spaces kept for later too: a link to one is refused by the
    // check of the declaration, and no selection of it is asked.
    let mut checks = SelectionChecks::new();
    for (space, selection) in Schema::selection_asks(&decl, &spaces, &presets) {
        let check = artifacts
            .select(&space, &selection)
            .map_err(port(ShelfPort::Artifacts))?;
        checks.insert((space, selection), check);
    }
    let mut vouch_checks = VouchChecks::new();
    // A space written with an empty list is not among them: no adapter is asked of it.
    for (text, vouched) in decl.vouched_said() {
        let Ok(space) = Space::new(text) else {
            continue;
        };
        let check = artifacts
            .vouch(&space, vouched)
            .map_err(port(ShelfPort::Artifacts))?;
        vouch_checks.insert(space, check);
    }
    Ok(Schema::declared(
        decl,
        &presets,
        &spaces,
        &checks,
        &vouch_checks,
    ))
}

/// What the adapters list of each (space, selection) in `asks` at `side`, once for
/// each, with the words the project vouches for (`vouched`, the schema's
/// [`Schema::vouched`]): the listings a command that reads an artifact cover reads it
/// with. `check` asks every selection the `cover` of a link to artifacts declares
/// ([`Schema::cover_selections`]); a command about some links asks theirs only. A
/// command that reads none passes [`Listings::NotAsked`] and asks no adapter. Beside
/// them, the notices of the listings, merged in the order they were asked.
pub(super) async fn listings_of<A: ArtifactSource>(
    artifacts: &A,
    side: Side,
    asks: BTreeSet<(Space, Selection)>,
    vouched: &VouchedSpaces,
) -> Result<Noticed<Listings>, ShelfError> {
    let mut asked = BTreeMap::new();
    let mut notice = StoreNotice::Quiet;
    for (space, selection) in asks {
        let listing = artifacts
            .list(side, &space, &selection, vouched)
            .await
            .map_err(port(ShelfPort::Artifacts))?;
        notice = notice.merge(listing.notice);
        asked.insert((space, selection), listing.answer);
    }
    Ok(Noticed {
        answer: Listings::Asked(asked),
        notice,
    })
}

/// What the covering links are read through, once: the declaration, the project as
/// [`load_with`] reads it, and the assessment made of it with the names every selection
/// takes now. What `check` reads, and `judge withdraw --surplus` with it, so that the
/// exemptions the one tells to be withdrawn are the ones the other withdraws.
pub(super) struct CoverRead {
    pub(super) schema: Schema,
    pub(super) loaded: Loaded,
    pub(super) assessment: Assessment,
    /// What the reading of the artifacts and of the listings told.
    pub(super) notice: StoreNotice,
}

/// The one reading the covering links are read through ([`CoverRead`]): the declaration
/// ([`schema_of`]), the project at [`Side::After`] ([`load_with`], at a time read
/// once), the names every selection of a cover takes ([`listings_of`], always asked,
/// as `check` always asks) and the assessment made from them. A declaration that is
/// not sound is the problems, which `check` answers and a command that writes refuses.
pub(super) async fn cover_reading<P: ShelfRead>(
    ports: &P,
) -> Result<Result<CoverRead, NonEmptyVec<SchemaProblem>>, ShelfError> {
    let schema = match schema_of(ports, Side::After).await? {
        Ok(schema) => schema,
        Err(problems) => return Ok(Err(problems)),
    };
    let Noticed {
        answer: loaded,
        notice,
    } = load_with(ports, Side::After, &schema, now(ports).await?).await?;
    let Noticed {
        answer: listings,
        notice: listed,
    } = listings_of(
        ports.artifacts(),
        Side::After,
        schema.cover_selections(),
        schema.vouched(),
    )
    .await?;
    let assessment = loaded.assess(&listings);
    Ok(Ok(CoverRead {
        schema,
        loaded,
        assessment,
        notice: notice.merge(listed),
    }))
}

/// Read the documents and the ledger at `side` and build the shelf and the ledger,
/// judged at `now`, which the caller read once ([`now`]). Beside it, what the reading
/// of the artifacts told ([`ArtifactSource::resolve`]); nothing when no name was asked.
pub(super) async fn load_with<P: ShelfRead>(
    ports: &P,
    side: Side,
    schema: &Schema,
    now: JudgedAt,
) -> Result<Noticed<Loaded>, ShelfError> {
    let ranges = ports
        .docs()
        .read_docs(side, &schema.ranges())
        .await
        .map_err(port(ShelfPort::Docs))?;
    let asks = Shelf::artifact_asks(schema, &ranges);
    let Noticed {
        answer: artifacts,
        notice,
    } = if asks.is_empty() {
        Noticed::quiet(ArtifactReadings::new())
    } else {
        ports
            .artifacts()
            .resolve(side, &asks, schema.vouched())
            .await
            .map_err(port(ShelfPort::Artifacts))?
    };
    // The versions of this build, and the earlier ones each space keeps: values the
    // adapters declare, with no I/O; no earlier version is read here.
    let interpretations =
        Interpretations::new(ports.artifacts().interpretations(), ports.earlier().kept());
    let shelf = Shelf::build(schema, ranges, &artifacts).interpreted_by(interpretations);
    let contents = ports
        .ledger()
        .read(side)
        .await
        .map_err(port(ShelfPort::LedgerRead))?;
    let admit = Admit::of(&shelf);
    let ledger = Ledger::build(contents.records.clone(), &admit);
    if let Ok(newer) = NonEmptyVec::from_vec(newer_interpretations(&ledger, &shelf)) {
        return Err(ShelfError::NewerInterpretation(newer));
    }
    Ok(Noticed {
        answer: Loaded {
            shelf,
            ledger,
            admit,
            records: contents.records,
            unreadable: contents.unreadable,
            files: contents.files,
            artifacts,
            now,
        },
        notice,
    })
}

/// Every version of an interpretation a pin of the ledger is read as made under
/// ([`Ledger::pinned_interpretations`], which a declaration of a reinterpretation
/// raises) that is newer than this build's, each once: what [`load_with`] refuses. A
/// pin of a space no adapter offers is not compared (what is there cannot be told).
fn newer_interpretations(ledger: &Ledger, shelf: &Shelf) -> Vec<NewerInterpretation> {
    let now = shelf.interpretations();
    let mut newer: Vec<NewerInterpretation> = Vec::new();
    let mut add = |of: Interpreter, change: VersionChange| {
        let found = NewerInterpretation {
            of,
            pinned: change.pinned,
            known: change.now,
        };
        if !newer.contains(&found) {
            newer.push(found);
        }
    };
    for pinned in ledger.pinned_interpretations() {
        match pinned {
            PinnedInterpretation::Doc(version) => match interpretation_of(version, now.doc()) {
                InterpretationCheck::Newer(change) => add(Interpreter::Doc, change),
                InterpretationCheck::Current | InterpretationCheck::Older(_) => {}
            },
            PinnedInterpretation::Artifact {
                space,
                comparison,
                version,
            } => {
                let Some(known) = now.artifact(&space, &comparison) else {
                    continue;
                };
                match interpretation_of(version, known) {
                    InterpretationCheck::Newer(ArtifactReinterpretation::Space(change)) => {
                        add(Interpreter::Space(space), change);
                    }
                    InterpretationCheck::Newer(ArtifactReinterpretation::Comparison(change)) => {
                        add(Interpreter::Comparison(comparison), change);
                    }
                    InterpretationCheck::Newer(ArtifactReinterpretation::Both {
                        space: of_space,
                        comparison: of_comparison,
                    }) => {
                        add(Interpreter::Space(space), of_space);
                        add(Interpreter::Comparison(comparison), of_comparison);
                    }
                    InterpretationCheck::Current | InterpretationCheck::Older(_) => {}
                }
            }
        }
    }
    newer
}

/// A record accepted on the ledger and taken into the reading ([`Loaded::take`], its
/// only maker): what a run of writes writes ([`RunWrites::record`](super::run_writes::RunWrites::record)).
/// A record the rules admit is not enough to be written: the ledger it is written to
/// must hold no record of a newer form, which might say what this one contradicts.
#[derive(Debug)]
pub(super) struct TakenRecord(AdmittedRecord);

impl TakenRecord {
    /// The record, as the rules admitted it.
    pub(super) fn admitted(&self) -> &AdmittedRecord {
        &self.0
    }
}

impl Loaded {
    /// `record`, accepted on the ledger as the run has left it ([`Ledger::accept`]),
    /// and taken into the reading, so that the next record of the run is decided and
    /// accepted on the ledger this one leaves: the one way a use case adds a record it
    /// writes. A ledger with records of a newer form than this whyshelf reads is
    /// [`ShelfError::NewerRecords`], and a record the rules of who may decide refuse is
    /// [`ShelfError::NotAdmitted`]; neither is taken.
    // The error is read once and ends the use case; it is not a hot path.
    #[allow(clippy::result_large_err)]
    pub(super) fn take(&mut self, record: Record) -> Result<TakenRecord, ShelfError> {
        let newer: Vec<UnreadableRecord> = self
            .unreadable
            .iter()
            .filter(|unreadable| matches!(unreadable.why, UnreadableWhy::NewerForm(_)))
            .cloned()
            .collect();
        if let Ok(newer) = NonEmptyVec::from_vec(newer) {
            return Err(ShelfError::NewerRecords(newer));
        }
        let admitted = self.ledger.accept(record)?;
        self.records.push(admitted.record().clone());
        self.ledger = Ledger::build(self.records.clone(), &self.admit);
        Ok(TakenRecord(admitted))
    }

    /// The freshness of everything, at the time of the load, with the assessment of
    /// coverage made from `listings`: [`Listings::NotAsked`] for a use case that reads
    /// no cover of artifacts, what [`listings_of`] returned for one that does.
    pub(super) fn assess(&self, listings: &Listings) -> Assessment {
        assess(&self.shelf, &self.ledger, self.now, listings)
    }

    /// The keys of the valid documents, and what each upstream a decision of the
    /// ledger pinned comes to now ([`Shelf::now_named`]), so that an answer can name a
    /// pin by the key its upstream has.
    pub(super) fn names(&self) -> Names {
        // Each upstream once: many approvals pin the same one.
        let pinned = self
            .ledger
            .upstreams_pinned()
            .into_iter()
            .map(|id| (id, self.shelf.now_named(id)))
            .collect();
        Names {
            keys: self
                .shelf
                .docs()
                .iter()
                .map(|(id, doc)| (*id, doc.key().clone()))
                .collect(),
            pinned,
        }
    }
}

/// A loaded shelf with its assessment: what the reports are made from.
pub(super) struct View<'a> {
    pub(super) loaded: &'a Loaded,
    pub(super) assessment: &'a Assessment,
}

impl<'a> View<'a> {
    /// What is wrong around the documents.
    pub(super) fn health(&self) -> Health {
        Health {
            dirs: self.assessment.dir_faults().to_vec(),
            invalid: self.assessment.invalid().to_vec(),
            cycles: self.assessment.cycles().to_vec(),
            ledger_problems: self.assessment.ledger_problems().to_vec(),
            unreadable_records: self.loaded.unreadable.clone(),
        }
    }

    /// An identity as the answers show it: each part is one entry of the domain
    /// ([`DocState::presence`](crate::domain::shelf::build::DocState::presence),
    /// [`Ledger::status_of`], [`Ledger::standing_decision`], [`Assessment::standing_of`],
    /// [`Assessment::notices_of`]), and nothing is decided here.
    pub(super) fn row(&self, id: DocId) -> Row {
        Row {
            id,
            presence: self.loaded.shelf.state_of(id).presence(),
            declared: self.loaded.ledger.status_of(id),
            decision: self.loaded.ledger.standing_decision(id).cloned(),
            standing: self.assessment.standing_of(id),
            notices: self.assessment.notices_of(id).to_vec(),
        }
    }
}
