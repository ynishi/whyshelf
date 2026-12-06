//! What the pins of the approval that stands come to now: [`ApprovalPins`], asked of
//! the approval that stands ([`StandingApproval::compared`]).
//!
//! Each pin is read by the kind of its content, once: the document itself and each
//! upstream by what a document comes to ([`DocDrift`]), each artifact by what an
//! artifact comes to under the comparison its link declares now ([`ArtifactDrift`]),
//! and an edit is joined by the declarations this ledger reads for that pin. What each
//! comes to is told in the words of its role by freshness; nothing here is a cause.
//!
//! A pin of a kind not written here is a new arm of each match, which the compiler
//! stops at: no arm of this file is a wildcard.
//!
//! What `judge same` offers to declare, and what `check` tells as short of names, read
//! the same comparison, of every approval that stands on one shelf ([`PinsNow`]), as
//! one list of every pin in the order of the pins ([`ComparedNow`]). Each pin is told
//! apart once ([`ApprovalPins::pins`]), whether stale reads it now is decided once (a
//! private `read_now` of a [`Compared`]), the pins of one document or one name are a
//! group of that list ([`DocGroup`], [`ArtifactGroup`]), and why nothing is offered is
//! decided by one refusal, in one order, to its last step:
//!
//! ```text
//!   PinsNow::of(ledger, shelf) ──► ComparedNow::of: every pin, in the order of the pins
//!     Content (Doc: Own | Upstream, Artifact) | Rest (Remade | Gone | Arrived |
//!     StillAbsent | Untold) | NotCompared (SubjectNotValid | UpstreamNotValid | NotWritten)
//!       ├─► doc(id) / artifact(&key): the group, its edits (open) and its refusal
//!       └─► thens: the pins stale reads now, with the hash each pinned
//! ```

#![deny(clippy::wildcard_enum_match_arm)]

use std::collections::{BTreeMap, BTreeSet};

use crate::domain::actor::Attribution;
use crate::domain::error::ValueError;
use crate::domain::id::DocId;
use crate::domain::nonempty::{NonBlank, NonEmptyVec};

use super::super::artifact::{
    ArtifactHash, ArtifactInterpretation, ArtifactKey, ArtifactReading, ArtifactReadings,
    ArtifactState, Comparison, ContentAddress, EarlierAnswer, EarlierAsks, EarlierReadings,
    InterpretationVersion, Untold,
};
use super::super::build::{DocFailure, Shelf};
use super::super::doc::{DependsNow, Doc, DocHash, PinnedNow};
use super::super::drift::{
    ArtifactChange, ArtifactDrift, ArtifactReinterpretation, DocDrift, EarlierCheck, Edit,
    Interpretation, InterpretationCheck, Interpretations, VersionChange, Versions, WayOut,
    doc_drift, earlier_check, edit_of, interpretation_of,
};
use super::super::schema::EntryName;
use super::refusal::{NotComparedWhy, SameMeaningRefusal};
use super::{
    ApprovalView, FramePin, JudgedAt, JudgementId, Ledger, OwnPin, PinReinterpretation,
    PinnedArtifact, RaisedEntry, RaisedHash, ReadPin, Reinterpreted, ReinterpretedHashes,
    StandingApproval,
};

/// The edit of a document's hash, read with the versions of a document.
type DocEdit = Edit<DocHash, NonEmptyVec<JudgementId>, InterpretationVersion>;
/// The edit of an artifact's hash, read with the versions of an artifact.
type ArtifactEdit = Edit<ArtifactHash, NonEmptyVec<JudgementId>, ArtifactInterpretation>;

/// What the pins of the approval that stands come to now: nothing compared when its
/// document is no valid document now (why it is not), else each pin.
pub(in crate::domain::shelf) struct ApprovalPins<'l> {
    /// The approval.
    pub(in crate::domain::shelf) approval: ApprovalView<'l>,
    /// What its pins come to, when its document is valid.
    pub(in crate::domain::shelf) subject: Result<SubjectPins<'l>, DocFailure>,
}

/// What the pins of an approval whose document is valid come to now.
pub(in crate::domain::shelf) struct SubjectPins<'l> {
    /// The document.
    pub(in crate::domain::shelf) doc: &'l Doc,
    /// What its `Depends` links to artifacts write now.
    pub(in crate::domain::shelf) depends: DependsNow<'l>,
    /// Its own hash, then and now.
    pub(in crate::domain::shelf) seen: DocEdit,
    /// Each upstream, in the order of the record.
    pub(in crate::domain::shelf) frame:
        Vec<(&'l FramePin, DocDrift<NonEmptyVec<JudgementId>, DocFailure>)>,
    /// Each artifact as it is read now, in the order of the record.
    pub(in crate::domain::shelf) artifacts: Vec<(ReadPin, PinNow)>,
}

/// What an artifact pin comes to now.
pub(in crate::domain::shelf) enum PinNow {
    /// Its link writes the name it is read as: what that comes to.
    Written(ArtifactDrift<NonEmptyVec<JudgementId>>),
    /// Its link does not write it now.
    NotWritten,
}

impl<'l> StandingApproval<'l> {
    /// What its pins come to in `shelf` now ([`ApprovalPins`]): the one place the
    /// pins of the approval that stands are compared with what is there.
    pub(in crate::domain::shelf) fn compared(&self, shelf: &'l Shelf) -> ApprovalPins<'l> {
        let approval = self.view();
        let subject = match shelf.state_of(approval.subject()).valid_or_failure() {
            Ok(doc) => Ok(subject_pins(approval, shelf, doc)),
            Err(failure) => Err(failure),
        };
        ApprovalPins { approval, subject }
    }
}

/// What the pins of `approval`, whose document `doc` is valid, come to now.
fn subject_pins<'l>(approval: ApprovalView<'l>, shelf: &'l Shelf, doc: &'l Doc) -> SubjectPins<'l> {
    let ledger = approval.ledger;
    let id = approval.subject();
    let seen = edit_of(
        *approval.seen(),
        *doc.hash(),
        Versions {
            pinned: approval.effective_interpretation(OwnPin),
            now: Some(shelf.interpretations().doc()),
        },
        |a, b| ledger.doc_same_meaning(id, a, b),
    );
    let frame = approval
        .frame()
        .iter()
        .map(|pin| (pin, upstream_now(approval, shelf, pin)))
        .collect();
    let depends = doc.depends_now();
    let artifacts = approval
        .read_pins()
        .into_iter()
        .map(|read| {
            let now = pin_now(
                approval,
                shelf,
                &read,
                depends.get(read.pin().link(), read.read_as()),
            );
            (read, now)
        })
        .collect();
    SubjectPins {
        doc,
        depends,
        seen,
        frame,
        artifacts,
    }
}

/// What the upstream `pin` names comes to now in `shelf`: why it is no valid document,
/// as it is, or its hash then and now.
// The failure is the answer, carried as it is to the cause that tells it, as
// `DocState::valid_or_failure` gives it; a failure is the rare case.
#[allow(clippy::result_large_err)]
fn upstream_now(
    approval: ApprovalView<'_>,
    shelf: &Shelf,
    pin: &FramePin,
) -> DocDrift<NonEmptyVec<JudgementId>, DocFailure> {
    let target = pin.target();
    doc_drift(
        *pin.hash(),
        shelf
            .state_of(target)
            .valid_or_failure()
            .map(|upstream| *upstream.hash()),
        Versions {
            pinned: approval.effective_interpretation(pin),
            now: Some(shelf.interpretations().doc()),
        },
        |a, b| approval.ledger.doc_same_meaning(target, a, b),
    )
}

/// What the artifact pin `read` comes to, given what its link writing the name it is
/// read as comes to now (`written`), if it does: its versions are those of the space it
/// is read in now, by the comparison it was pinned with.
fn pin_now(
    approval: ApprovalView<'_>,
    shelf: &Shelf,
    read: &ReadPin,
    written: Option<PinnedNow<'_>>,
) -> PinNow {
    match written {
        Some(now) => PinNow::Written(ArtifactDrift::of(
            read.seen().state(),
            read.pin().comparison(),
            now.state().told(),
            now.comparison(),
            Versions {
                pinned: approval.effective_interpretation(read.pin()),
                now: shelf
                    .interpretations()
                    .artifact(read.read_as().space(), read.pin().comparison()),
            },
            |a, b| approval.ledger.pin_same_meaning(read, a, b),
        )),
        None => PinNow::NotWritten,
    }
}

/// What the pins of every approval that stands come to on one shelf, held with that
/// shelf: a group reads whether a document is valid on the shelf its pins were compared
/// on, and no caller can hand it another.
pub(super) struct PinsNow<'l> {
    shelf: &'l Shelf,
    approvals: Vec<ApprovalPins<'l>>,
}

impl<'l> PinsNow<'l> {
    /// What the pins of every approval that stands in `ledger` come to on `shelf`, by
    /// the identity of their documents.
    pub(super) fn of(ledger: &'l Ledger, shelf: &'l Shelf) -> Self {
        Self {
            shelf,
            approvals: ledger
                .approvals_that_stand()
                .map(|standing| standing.compared(shelf))
                .collect(),
        }
    }
}

/// Every pin of every approval that stands, as [`ApprovalPins::pins`] tells it apart, in
/// the order of the pins: the approvals by the identity of their documents, each one's
/// own pin, then its upstreams, then its artifacts, in the order of the record.
pub(super) struct ComparedNow<'p> {
    shelf: &'p Shelf,
    pins: Vec<Compared<'p>>,
}

impl<'p> ComparedNow<'p> {
    /// Every pin of `pins`, each told apart once, with the interpretations of the shelf
    /// they were compared on.
    pub(super) fn of(pins: &'p PinsNow<'_>) -> Self {
        let interpretations = pins.shelf.interpretations();
        Self {
            shelf: pins.shelf,
            pins: pins
                .approvals
                .iter()
                .flat_map(|approval| approval.pins(interpretations))
                .collect(),
        }
    }

    /// The pins of the document `id`, once it is valid on the shelf the pins were
    /// compared on: its own pin and every pin of an upstream that is `id`, of an
    /// approval whose document is valid or not; else why it is not valid.
    // The failure is the answer, carried as it is to the refusal that tells it, as
    // `DocState::valid_or_failure` gives it; a failure is the rare case.
    #[allow(clippy::result_large_err)]
    pub(super) fn doc(&self, id: DocId) -> Result<DocGroup<'_, 'p>, DocFailure> {
        self.shelf.state_of(id).valid_or_failure()?;
        Ok(DocGroup {
            pins: self.pins.iter().filter(|pin| pin.of_doc(id)).collect(),
        })
    }

    /// The pins read as the artifact `key`, whatever they come to.
    pub(super) fn artifact(&self, key: &ArtifactKey) -> ArtifactGroup<'_, 'p> {
        ArtifactGroup {
            pins: self
                .pins
                .iter()
                .filter(|pin| pin.of_artifact(key))
                .collect(),
        }
    }

    /// The pins stale reads now, each with the hash it pinned, in the order of the pins.
    pub(super) fn thens(&self) -> Vec<Then<'_>> {
        self.pins
            .iter()
            .filter_map(|pin| match pin.read_now() {
                ReadNow::Read(then) => Some(then),
                ReadNow::NotCompared { .. } | ReadNow::NoHash => None,
            })
            .collect()
    }
}

/// A pin of an approval that stands, told apart by what it comes to now: a content stale
/// compares, an artifact it does not compare as content, or a pin it does not compare
/// now at all.
pub(super) enum Compared<'a> {
    /// A content compared now: what it came to.
    Content(Content<'a>),
    /// An artifact under a link that still writes the name it is read as, whose content
    /// is not compared.
    Rest {
        /// The pin, as it is read now.
        read: &'a ReadPin,
        /// What it came to.
        rest: Rest<'a>,
    },
    /// A pin stale does not compare now.
    NotCompared(NotCompared<'a>),
}

/// A content compared now, with what it came to.
pub(super) enum Content<'a> {
    /// A document: the approved one or an upstream, as its role says.
    Doc {
        /// The document.
        id: DocId,
        /// Its role in the approval.
        role: DocPinRole,
        /// Its hash then and now.
        edit: &'a DocEdit,
    },
    /// An artifact there then and now, its hashes made by the comparison it was pinned
    /// with.
    Artifact {
        /// The pin, as it is read now.
        read: &'a ReadPin,
        /// Its hash then and now.
        edit: &'a ArtifactEdit,
        /// When its hash differs under an older version ([`Edit::Reinterpreted`]), how
        /// it is taken out of stale, as `WayOut::of` decides it from the shelf it was
        /// compared on; none for any other edit.
        way_out: Option<WayOut>,
    },
}

/// The role of a document's pin in an approval.
pub(super) enum DocPinRole {
    /// The approved document itself.
    Own,
    /// An upstream it stands on.
    Upstream,
}

/// What an artifact pin whose content is not compared came to.
pub(super) enum Rest<'a> {
    /// There then and now, under another comparison than the one it was pinned with.
    Remade,
    /// There then, nothing there now.
    Gone {
        /// The hash pinned.
        then: ArtifactHash,
    },
    /// Nothing there then, there now.
    Arrived,
    /// Nothing there then, nothing there now.
    StillAbsent,
    /// What is there cannot be told now.
    Untold(&'a Untold),
}

/// A pin stale does not compare now.
pub(super) enum NotCompared<'a> {
    /// A pin of an approval whose document is not valid now.
    SubjectNotValid {
        /// The pin.
        pin: PinRef<'a>,
    },
    /// An upstream that is not a valid document now.
    UpstreamNotValid(&'a FramePin),
    /// An artifact whose link no longer writes the name it is read as.
    NotWritten(&'a ReadPin),
}

/// A pin of an approval whose document is not valid now, as the view of the approval
/// reads it.
pub(super) enum PinRef<'a> {
    /// The hash of the approved document (its identity, and the hash it saw).
    Own(DocId, DocHash),
    /// An upstream.
    Upstream(&'a FramePin),
    /// An artifact, as it is read now: held as a value, since the view makes it each
    /// time it is asked, and boxed, as the rare case it is.
    Artifact(Box<ReadPin>),
}

/// A pin stale reads now, with the hash it pinned: the identity of its document, or the
/// pin of its artifact as it is read now.
pub(super) enum Then<'a> {
    /// A document, and the hash pinned.
    Doc(DocId, DocHash),
    /// An artifact, and the hash pinned.
    Artifact(&'a ReadPin, ArtifactHash),
}

impl Then<'_> {
    /// The hash pinned.
    fn hash(&self) -> PinnedHash {
        match self {
            Then::Doc(.., hash) => PinnedHash::Doc(*hash),
            Then::Artifact(.., hash) => PinnedHash::Artifact(*hash),
        }
    }
}

/// Whether stale reads a pin now: it does, with the hash pinned; it does not, with why
/// and the hash pinned when there is one; or it pinned no hash.
enum ReadNow<'a> {
    Read(Then<'a>),
    NotCompared {
        why: NotComparedWhy,
        then: Option<Then<'a>>,
    },
    NoHash,
}

/// A hash pinned, of either kind of content: read only by [`refusal`], which counts the
/// pins of a group by the hash they pinned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum PinnedHash {
    Doc(DocHash),
    Artifact(ArtifactHash),
}

impl std::fmt::Display for PinnedHash {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Doc(hash) => hash.fmt(f),
            Self::Artifact(hash) => hash.fmt(f),
        }
    }
}

impl ApprovalPins<'_> {
    /// Each pin of the approval, told apart by what it comes to now: the one place a pin
    /// is told apart. Of an approval whose document is valid, its own pin and each
    /// upstream are contents, but an upstream that is not a valid document; each
    /// artifact is a content, the rest of what an artifact comes to, or not written.
    /// Of an approval whose document is not valid, every pin is not compared. An
    /// artifact's hash made under an older version that differs carries its way out,
    /// read from `interpretations`, those of the shelf the pins were compared on.
    pub(super) fn pins(&self, interpretations: &Interpretations) -> Vec<Compared<'_>> {
        match &self.subject {
            Ok(subject) => subject_compared(self.approval.subject(), subject, interpretations),
            Err(..) => not_valid(self.approval),
        }
    }
}

/// The pins of the approval of `id`, whose document is valid, as they came to
/// (`subject`), in the order of the pins.
fn subject_compared<'a>(
    id: DocId,
    subject: &'a SubjectPins<'_>,
    interpretations: &Interpretations,
) -> Vec<Compared<'a>> {
    let own = Compared::Content(Content::Doc {
        id,
        role: DocPinRole::Own,
        edit: &subject.seen,
    });
    let upstreams = subject.frame.iter().map(|(pin, drift)| match drift {
        Ok(edit) => Compared::Content(Content::Doc {
            id: pin.target(),
            role: DocPinRole::Upstream,
            edit,
        }),
        Err(..) => Compared::NotCompared(NotCompared::UpstreamNotValid(pin)),
    });
    let artifacts = subject
        .artifacts
        .iter()
        .map(|(read, now)| artifact_compared(read, now, interpretations));
    std::iter::once(own)
        .chain(upstreams)
        .chain(artifacts)
        .collect()
}

/// The artifact pin `read`, told apart by what it came to (`now`), with the way out of
/// a hash made under an older version, read from `interpretations`.
fn artifact_compared<'a>(
    read: &'a ReadPin,
    now: &'a PinNow,
    interpretations: &Interpretations,
) -> Compared<'a> {
    match now {
        PinNow::Written(ArtifactDrift::Change(ArtifactChange::Content(edit))) => {
            let way_out = match edit {
                Edit::Reinterpreted { changed, .. } => {
                    Some(WayOut::of(read.read_as().space(), changed, interpretations))
                }
                Edit::Same { .. } | Edit::Edited { .. } | Edit::KeptMeaning { .. } => None,
            };
            Compared::Content(Content::Artifact {
                read,
                edit,
                way_out,
            })
        }
        PinNow::Written(ArtifactDrift::Change(ArtifactChange::Gone { then })) => Compared::Rest {
            read,
            rest: Rest::Gone { then: *then },
        },
        PinNow::Written(ArtifactDrift::Change(ArtifactChange::Arrived { .. })) => Compared::Rest {
            read,
            rest: Rest::Arrived,
        },
        PinNow::Written(ArtifactDrift::Change(ArtifactChange::StillAbsent)) => Compared::Rest {
            read,
            rest: Rest::StillAbsent,
        },
        PinNow::Written(ArtifactDrift::Change(ArtifactChange::Untold(why))) => Compared::Rest {
            read,
            rest: Rest::Untold(why),
        },
        PinNow::Written(ArtifactDrift::Remade { .. }) => Compared::Rest {
            read,
            rest: Rest::Remade,
        },
        PinNow::NotWritten => Compared::NotCompared(NotCompared::NotWritten(read)),
    }
}

/// Every pin of `approval`, whose document is not valid, as its view reads it: none is
/// compared.
fn not_valid(approval: ApprovalView<'_>) -> Vec<Compared<'_>> {
    std::iter::once(PinRef::Own(approval.subject(), *approval.seen()))
        .chain(approval.frame().iter().map(PinRef::Upstream))
        .chain(
            approval
                .read_pins()
                .into_iter()
                .map(|read| PinRef::Artifact(Box::new(read))),
        )
        .map(|pin| Compared::NotCompared(NotCompared::SubjectNotValid { pin }))
        .collect()
}

impl Compared<'_> {
    /// Whether it is a pin of the document `id`, valid on the shelf the pins were
    /// compared on.
    fn of_doc(&self, id: DocId) -> bool {
        match self {
            Compared::Content(Content::Doc { id: of, .. }) => *of == id,
            Compared::NotCompared(NotCompared::SubjectNotValid {
                pin: PinRef::Upstream(pin),
            }) => pin.target() == id,
            // The approval's own document is not valid on the shelf `id` is valid on,
            // so it is another document.
            Compared::NotCompared(NotCompared::SubjectNotValid {
                pin: PinRef::Own(..),
            }) => false,
            // An upstream not valid on the shelf `id` is valid on is another document.
            Compared::NotCompared(NotCompared::UpstreamNotValid(..)) => false,
            Compared::Content(Content::Artifact { .. })
            | Compared::Rest { .. }
            | Compared::NotCompared(
                NotCompared::NotWritten(..)
                | NotCompared::SubjectNotValid {
                    pin: PinRef::Artifact(..),
                },
            ) => false,
        }
    }

    /// Whether it is a pin read as the artifact `key`.
    fn of_artifact(&self, key: &ArtifactKey) -> bool {
        match self {
            Compared::Content(Content::Artifact { read, .. })
            | Compared::Rest { read, .. }
            | Compared::NotCompared(NotCompared::NotWritten(read)) => read.read_as() == key,
            Compared::NotCompared(NotCompared::SubjectNotValid {
                pin: PinRef::Artifact(read),
            }) => read.read_as() == key,
            Compared::Content(Content::Doc { .. })
            | Compared::NotCompared(
                NotCompared::UpstreamNotValid(..)
                | NotCompared::SubjectNotValid {
                    pin: PinRef::Own(..) | PinRef::Upstream(..),
                },
            ) => false,
        }
    }

    /// Whether stale reads it now: the one place that is decided. It reads a content, an
    /// artifact gone, or not told when it pinned a hash, and an upstream that is not
    /// valid (and says so); it does not compare a pin whose comparison changed, whose
    /// link no longer writes its name, or of an approval whose document is not valid;
    /// an artifact that arrived or is still absent pinned no hash.
    fn read_now(&self) -> ReadNow<'_> {
        match self {
            Compared::Content(Content::Doc { id, edit, .. }) => match edit {
                // No earlier version of a document's interpretation is kept: the way out
                // is to approve it again.
                Edit::Reinterpreted { then, .. } => ReadNow::NotCompared {
                    why: NotComparedWhy::Reinterpreted {
                        way_out: WayOut::ApproveAgain,
                    },
                    then: Some(Then::Doc(*id, *then)),
                },
                Edit::Same { .. } | Edit::Edited { .. } | Edit::KeptMeaning { .. } => {
                    ReadNow::Read(Then::Doc(*id, edit.then()))
                }
            },
            Compared::Content(Content::Artifact {
                read,
                edit,
                way_out,
            }) => match edit {
                // The way out decided where the pin was told apart, carried as it is.
                Edit::Reinterpreted { then, .. } => ReadNow::NotCompared {
                    why: NotComparedWhy::Reinterpreted {
                        way_out: way_out.unwrap_or(WayOut::ApproveAgain),
                    },
                    then: Some(Then::Artifact(read, *then)),
                },
                Edit::Same { .. } | Edit::Edited { .. } | Edit::KeptMeaning { .. } => {
                    ReadNow::Read(Then::Artifact(read, edit.then()))
                }
            },
            Compared::Rest {
                read,
                rest: Rest::Gone { then },
            } => ReadNow::Read(Then::Artifact(read, *then)),
            Compared::Rest {
                read,
                rest: Rest::Untold(..),
            } => match artifact_then(read) {
                Some(then) => ReadNow::Read(then),
                None => ReadNow::NoHash,
            },
            Compared::Rest {
                rest: Rest::Arrived | Rest::StillAbsent,
                ..
            } => ReadNow::NoHash,
            Compared::Rest {
                read,
                rest: Rest::Remade,
            } => ReadNow::NotCompared {
                why: NotComparedWhy::ComparisonChanged,
                then: artifact_then(read),
            },
            Compared::NotCompared(NotCompared::UpstreamNotValid(pin)) => {
                ReadNow::Read(Then::Doc(pin.target(), *pin.hash()))
            }
            Compared::NotCompared(NotCompared::NotWritten(read)) => ReadNow::NotCompared {
                why: NotComparedWhy::LinkDropped,
                then: artifact_then(read),
            },
            Compared::NotCompared(NotCompared::SubjectNotValid { pin }) => ReadNow::NotCompared {
                why: NotComparedWhy::DocumentNotValid,
                then: match pin {
                    PinRef::Own(id, seen) => Some(Then::Doc(*id, *seen)),
                    PinRef::Upstream(pin) => Some(Then::Doc(pin.target(), *pin.hash())),
                    PinRef::Artifact(read) => artifact_then(read),
                },
            },
        }
    }

    /// The hash it pinned, when it pinned one, read now or not.
    fn then_hash(&self) -> Option<PinnedHash> {
        match self.read_now() {
            ReadNow::Read(then) => Some(then.hash()),
            ReadNow::NotCompared { then, .. } => then.map(|then| then.hash()),
            ReadNow::NoHash => None,
        }
    }

    /// Why stale does not compare it now, when it does not.
    fn not_compared_why(&self) -> Option<NotComparedWhy> {
        match self.read_now() {
            ReadNow::NotCompared { why, .. } => Some(why),
            ReadNow::Read(..) | ReadNow::NoHash => None,
        }
    }

    /// Whether it is a content that holds: the same hash, or an edit kept in its
    /// meaning.
    fn holds(&self) -> bool {
        match self {
            Compared::Content(Content::Doc { edit, .. }) => kept(edit),
            Compared::Content(Content::Artifact { edit, .. }) => kept(edit),
            Compared::Rest { .. } | Compared::NotCompared(..) => false,
        }
    }
}

/// Whether `edit` holds: no edit, or one kept in its meaning. A hash made under an older
/// version that differs does not: whether its content changed cannot be told.
fn kept<H, D, I: Interpretation>(edit: &Edit<H, D, I>) -> bool {
    match edit {
        Edit::Same { .. } | Edit::KeptMeaning { .. } => true,
        Edit::Edited { .. } | Edit::Reinterpreted { .. } => false,
    }
}

/// The artifact pin `read` with the hash it pinned, when it pinned one.
fn artifact_then(read: &ReadPin) -> Option<Then<'_>> {
    match read.seen() {
        PinnedArtifact::Present { hash, .. } => Some(Then::Artifact(read, *hash)),
        PinnedArtifact::Absent => None,
    }
}

/// The pins of one document ([`ComparedNow::doc`]), in the order of the pins.
pub(super) struct DocGroup<'g, 'p> {
    pins: Vec<&'g Compared<'p>>,
}

/// The edits of a document's pins: the hash now, and every hash pinned that is edited.
pub(super) struct DocOpen {
    /// The hash now.
    pub(super) now: DocHash,
    /// The hashes pinned that are edited.
    pub(super) from: BTreeSet<DocHash>,
}

impl<'g, 'p> DocGroup<'g, 'p> {
    /// The pins.
    pub(super) fn pins(&self) -> &[&'g Compared<'p>] {
        &self.pins
    }

    /// The hash the document's own approval saw, when stale tells it as edited.
    pub(super) fn own_edited(&self) -> Option<DocHash> {
        self.pins.iter().find_map(|pin| match pin {
            Compared::Content(Content::Doc {
                role: DocPinRole::Own,
                edit,
                ..
            }) => match edit {
                Edit::Edited { then, .. } => Some(*then),
                Edit::Same { .. } | Edit::KeptMeaning { .. } | Edit::Reinterpreted { .. } => None,
            },
            Compared::Content(
                Content::Doc {
                    role: DocPinRole::Upstream,
                    ..
                }
                | Content::Artifact { .. },
            )
            | Compared::Rest { .. }
            | Compared::NotCompared(..) => None,
        })
    }

    /// The edits stale tells of its pins, when there is one.
    pub(super) fn open(&self) -> Option<DocOpen> {
        let mut open: Option<DocOpen> = None;
        for pin in &self.pins {
            match pin {
                Compared::Content(Content::Doc { edit, .. }) => match edit {
                    Edit::Edited { then, now } => {
                        open.get_or_insert_with(|| DocOpen {
                            now: *now,
                            from: BTreeSet::new(),
                        })
                        .from
                        .insert(*then);
                    }
                    Edit::Same { .. } | Edit::KeptMeaning { .. } | Edit::Reinterpreted { .. } => {}
                },
                Compared::Content(Content::Artifact { .. })
                | Compared::Rest { .. }
                | Compared::NotCompared(..) => {}
            }
        }
        open
    }

    /// Why nothing is offered of it, for the hash `named` or none ([`refusal`]).
    pub(super) fn refusal(&self, named: Option<DocHash>) -> SameMeaningRefusal {
        refusal(self.pins(), named.map(PinnedHash::Doc))
    }
}

/// The pins read as one artifact ([`ComparedNow::artifact`]), in the order of the pins.
pub(super) struct ArtifactGroup<'g, 'p> {
    pins: Vec<&'g Compared<'p>>,
}

/// The edits of an artifact's pins under one comparison: the hash now under it, and
/// every hash pinned that is edited, each with the pins that hold it.
pub(super) struct ArtifactOpen<'p> {
    /// The hash now.
    pub(super) now: ArtifactHash,
    /// The hashes pinned that are edited, each with the pins that hold it.
    pub(super) from: BTreeMap<ArtifactHash, NonEmptyVec<&'p ReadPin>>,
}

impl<'g, 'p> ArtifactGroup<'g, 'p> {
    /// The pins.
    pub(super) fn pins(&self) -> &[&'g Compared<'p>] {
        &self.pins
    }

    /// The comparisons of the pins stale tells as edited.
    pub(super) fn comparisons(&self) -> BTreeSet<&'p Comparison> {
        self.pins
            .iter()
            .filter_map(|pin| match pin {
                Compared::Content(Content::Artifact { read, edit, .. }) => match edit {
                    Edit::Edited { .. } => {
                        let read: &'p ReadPin = read;
                        Some(read.pin().comparison())
                    }
                    Edit::Same { .. } | Edit::KeptMeaning { .. } | Edit::Reinterpreted { .. } => {
                        None
                    }
                },
                Compared::Content(Content::Doc { .. })
                | Compared::Rest { .. }
                | Compared::NotCompared(..) => None,
            })
            .collect()
    }

    /// The edits stale tells of its pins made by the comparison `comparison`, when there
    /// is one.
    pub(super) fn open(&self, comparison: &Comparison) -> Option<ArtifactOpen<'p>> {
        let mut open: Option<ArtifactOpen<'p>> = None;
        for pin in &self.pins {
            match pin {
                Compared::Content(Content::Artifact { read, edit, .. }) => match edit {
                    Edit::Edited { then, now } => {
                        let read: &'p ReadPin = read;
                        if read.pin().comparison() == comparison {
                            open.get_or_insert_with(|| ArtifactOpen {
                                now: *now,
                                from: BTreeMap::new(),
                            })
                            .from
                            .entry(*then)
                            .and_modify(|reads| reads.push(read))
                            .or_insert_with(|| NonEmptyVec::new(read, Vec::new()));
                        }
                    }
                    Edit::Same { .. } | Edit::KeptMeaning { .. } | Edit::Reinterpreted { .. } => {}
                },
                Compared::Content(Content::Doc { .. })
                | Compared::Rest { .. }
                | Compared::NotCompared(..) => {}
            }
        }
        open
    }

    /// Why nothing is offered of it, for the hash `named` or none ([`refusal`]).
    pub(super) fn refusal(&self, named: Option<ArtifactHash>) -> SameMeaningRefusal {
        refusal(self.pins(), named.map(PinnedHash::Artifact))
    }
}

/// Why nothing is offered of a group of `pins`, for the hash `named` or none: the one
/// place the refusals are decided, in one order, to the last step. Only the pins that
/// pinned a hash are read, and of those only the ones of the hash named, when one is.
/// In order: one that holds (at the hash now, or kept in its meaning) is not pinned as
/// changed when a hash was named, else nothing to declare; one not told now cannot be
/// told; one gone has nothing there; one stale does not compare now is refused with the
/// first such pin's reason; and with none of these, not pinned when a hash was named,
/// else nothing to declare.
fn refusal(pins: &[&Compared<'_>], named: Option<PinnedHash>) -> SameMeaningRefusal {
    let held: Vec<&Compared<'_>> = pins
        .iter()
        .copied()
        .filter(|pin| match (pin.then_hash(), named) {
            (Some(then), Some(named)) => then == named,
            (Some(..), None) => true,
            (None, Some(..) | None) => false,
        })
        .collect();
    if held.iter().any(|pin| pin.holds()) {
        return last_step(named);
    }
    held.iter()
        .find_map(|pin| match pin {
            Compared::Rest {
                read,
                rest: Rest::Untold(why),
            } => Some(SameMeaningRefusal::ArtifactUnknown {
                artifact: read.read_as().clone(),
                why: (*why).clone(),
            }),
            Compared::Rest {
                rest: Rest::Remade | Rest::Gone { .. } | Rest::Arrived | Rest::StillAbsent,
                ..
            }
            | Compared::Content(..)
            | Compared::NotCompared(..) => None,
        })
        .or_else(|| {
            held.iter().find_map(|pin| match pin {
                Compared::Rest {
                    read,
                    rest: Rest::Gone { .. },
                } => Some(SameMeaningRefusal::ArtifactAbsent {
                    artifact: read.read_as().clone(),
                }),
                Compared::Rest {
                    rest: Rest::Remade | Rest::Arrived | Rest::StillAbsent | Rest::Untold(..),
                    ..
                }
                | Compared::Content(..)
                | Compared::NotCompared(..) => None,
            })
        })
        .or_else(|| {
            held.iter()
                .find_map(|pin| pin.not_compared_why())
                .map(|why| SameMeaningRefusal::NotComparedNow {
                    hash: named.map(|hash| hash.to_string()),
                    why,
                })
        })
        .unwrap_or_else(|| last_step(named))
}

/// One pin a declaration raises, by the kind of pin: only an artifact pin whose space
/// version is raised carries what its hash comes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PinRaise {
    /// The approved document's own hash or an upstream (`PinReinterpretation::Own` /
    /// `Upstream`): the hash is the same, as today.
    Doc(PinReinterpretation),
    /// An artifact pin whose comparison's version alone is raised: the hash is the same.
    ArtifactComparison(PinReinterpretation),
    /// An artifact pin whose space's version is raised (with its comparison's or not).
    ArtifactSpace {
        /// The pin, as the declaration names it.
        pin: PinReinterpretation,
        /// Why it may be raised, with the hash it has after.
        raise: SpaceRaise,
    },
}

impl PinRaise {
    /// The pin as the declaration names it, whatever its kind.
    pub fn pin(&self) -> &PinReinterpretation {
        match self {
            Self::Doc(pin) | Self::ArtifactComparison(pin) | Self::ArtifactSpace { pin, .. } => pin,
        }
    }
}

/// Why an artifact pin's space version may be raised, with the hash it has after.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpaceRaise {
    /// The hash made now under this version is the one pinned.
    Same,
    /// The hash made now under the earlier version is the one pinned.
    SameUnderEarlier {
        /// The earlier version, the one the pin was made under.
        version: InterpretationVersion,
        /// The hash made now under this version.
        hash: ArtifactHash,
        /// Where the content it was made of can be read back, when the reading said.
        address: Option<ContentAddress>,
    },
    /// The hash made now under the earlier version is joined to the pinned one.
    KeptMeaningUnderEarlier {
        /// The earlier version, the one the pin was made under.
        version: InterpretationVersion,
        /// The declarations of the same meaning that join the two.
        declared: NonEmptyVec<JudgementId>,
        /// The hash made now under this version.
        hash: ArtifactHash,
        /// Where the content it was made of can be read back, when the reading said.
        address: Option<ContentAddress>,
    },
}

impl SpaceRaise {
    /// The entry of the hash record: `Same` → `Pinned`, the two others → `Now`.
    pub fn entry(&self) -> RaisedHash {
        match self {
            Self::Same => RaisedHash::Pinned,
            Self::SameUnderEarlier { hash, address, .. }
            | Self::KeptMeaningUnderEarlier { hash, address, .. } => RaisedHash::Now {
                hash: *hash,
                address: address.clone(),
            },
        }
    }
}

/// Why `judge reinterpret` leaves a pin of an older version as it is: it stays stale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeptStale {
    /// Under the version it was made under, the content now makes another hash than
    /// the one pinned, and nothing joins them: it changed since the approval.
    EarlierDiffers {
        /// The version it was made under.
        version: InterpretationVersion,
    },
    /// Under the version it was made under, nothing is there now.
    EarlierAbsent {
        /// The version it was made under.
        version: InterpretationVersion,
    },
    /// Under the version it was made under, what is there cannot be told now.
    EarlierUntold {
        /// The version it was made under.
        version: InterpretationVersion,
        /// Why.
        why: Untold,
    },
    /// The space keeps no such version: it cannot be read under it.
    NotKept {
        /// The version it was made under.
        version: InterpretationVersion,
    },
    /// Its comparison's version changed: what is compared is no longer the same.
    ComparisonChanged,
    /// What is there cannot be told now, and the pin was made under an older version.
    UntoldNow {
        /// Why.
        why: Untold,
    },
}

/// A pin of an approval that stands that `judge reinterpret` does not raise, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptPin {
    /// The approval.
    pub approval: JudgementId,
    /// The approved document.
    pub subject: DocId,
    /// The link of the pin.
    pub link: EntryName,
    /// The artifact, as it is read now.
    pub artifact: ArtifactKey,
    /// The versions the pin is read as made under.
    pub from: ArtifactInterpretation,
    /// Why it is not raised.
    pub why: KeptStale,
}

/// What `judge reinterpret` does with the pins of the approvals that stand
/// ([`Ledger::reinterpretation`]): the declarations it makes, one for each approval
/// with a pin to raise, and the pins it leaves stale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reinterpretation {
    /// One for each approval with a pin to raise, by the identity of its document.
    pub raise: Vec<Reinterpretable>,
    /// The pins of an older version left as they are, in the same order.
    pub kept: Vec<KeptPin>,
}

/// What `check` counts of the pins `judge reinterpret` may raise, without reading any
/// earlier version ([`Ledger::reinterpret_candidates`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Candidates {
    /// The pins whose hash is the same under this version, made under an older one.
    pub same: usize,
    /// The artifact pins whose hash differs under a newer version of their space, which
    /// keeps the version they were made under: `judge reinterpret` checks them under it.
    pub to_check: usize,
}

/// The pins of one approval that stands that `judge reinterpret` raises, in one
/// declaration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reinterpretable {
    approval: JudgementId,
    subject: DocId,
    pins: NonEmptyVec<PinRaise>,
}

/// What one approval's raise writes: the declaration alone (no artifact pin's space is
/// raised), or with its hash record.
// `WithHashes` holds two records inline (the enum is as large as that). One is made per
// approval raised, once per run of `judge reinterpret`, and read where it is written:
// boxing the records would add an allocation to each and a deref at each reading.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Declared {
    /// The declaration alone.
    Alone(Reinterpreted),
    /// The declaration, and the record of the hashes of the pins whose space it raises.
    WithHashes(Reinterpreted, ReinterpretedHashes),
}

impl Reinterpretable {
    /// The approval.
    pub fn approval(&self) -> JudgementId {
        self.approval
    }

    /// The approved document.
    pub fn subject(&self) -> DocId {
        self.subject
    }

    /// Its pins to raise, each from the version it is read as made under to this
    /// build's, in the order of the pins.
    pub fn pins(&self) -> &NonEmptyVec<PinRaise> {
        &self.pins
    }

    /// What raises them: the declaration, of the identity `ids.0`, in the form it has
    /// always had (each [`PinRaise`]'s pin), and, when an artifact pin's space is
    /// raised, the record of their hashes, of the identity `ids.1` (one entry for each
    /// such pin, [`SpaceRaise::entry`]), both by `by` at `at`, with the one reason
    /// whyshelf gives. Each pin is raised and named once, so the declaration's own
    /// invariants hold.
    pub fn declare(
        self,
        ids: (JudgementId, JudgementId),
        by: Attribution,
        at: JudgedAt,
    ) -> Result<Declared, ValueError> {
        let (id, hashes_id) = ids;
        let mut under_earlier = false;
        let mut entries = Vec::new();
        for one in self.pins.iter() {
            match one {
                PinRaise::ArtifactSpace {
                    pin:
                        PinReinterpretation::Artifact {
                            link,
                            artifact,
                            form,
                            ..
                        },
                    raise,
                } => {
                    match raise {
                        SpaceRaise::SameUnderEarlier { .. }
                        | SpaceRaise::KeptMeaningUnderEarlier { .. } => under_earlier = true,
                        SpaceRaise::Same => {}
                    }
                    entries.push(RaisedEntry {
                        link: link.clone(),
                        artifact: artifact.clone(),
                        form: *form,
                        hash: raise.entry(),
                    });
                }
                PinRaise::ArtifactSpace {
                    pin: PinReinterpretation::Own { .. } | PinReinterpretation::Upstream { .. },
                    ..
                }
                | PinRaise::Doc(_)
                | PinRaise::ArtifactComparison(_) => {}
            }
        }
        let reason = NonBlank::new(if under_earlier {
            REINTERPRETED_UNDER_EARLIER_REASON
        } else {
            REINTERPRETED_REASON
        })?;
        let declaration = Reinterpreted {
            id,
            approval: self.approval,
            pins: self.pins.map(|raise| raise.pin().clone()),
            by: by.clone(),
            at,
            reason: reason.clone(),
        };
        Ok(match NonEmptyVec::from_vec(entries) {
            Err(_) => Declared::Alone(declaration),
            Ok(pins) => Declared::WithHashes(
                declaration,
                ReinterpretedHashes {
                    id: hashes_id,
                    declaration: id,
                    approval: self.approval,
                    pins,
                    by,
                    at,
                    reason,
                },
            ),
        })
    }
}

/// The reason of a declaration `judge reinterpret` makes when every hash it raises is
/// the same under this version, and of its record of hashes.
const REINTERPRETED_REASON: &str =
    "whyshelf found each hash the same under this version of its interpretation";

/// The reason of a declaration `judge reinterpret` makes when it read a content under
/// the version a pin was made under, and of its record of hashes.
const REINTERPRETED_UNDER_EARLIER_REASON: &str = "whyshelf read each content under the version of its interpretation the pin was made under and found it unchanged; the hashes under this version are in the record that names this one";

/// What an artifact pin of an approval that stands comes to for a raise, read from what
/// drift answered, never compared again: the one place the three readers of a raise
/// ([`Ledger::earlier_asks`], [`Ledger::reinterpretation`],
/// [`Ledger::reinterpret_candidates`]) take it from.
enum ArtifactStep<'a> {
    /// The hash is the one pinned, made under older versions (`Edit::Same`, older).
    Same(ArtifactReinterpretation),
    /// The hash differs and only its space's version changed: read it under the version
    /// the pin was made under, when its way out is [`WayOut::Reinterpret`] (the space
    /// keeps that version).
    Earlier {
        change: VersionChange,
        then: ArtifactHash,
        now: ArtifactHash,
        way_out: WayOut,
    },
    /// The hash differs and its comparison's version changed.
    ComparisonChanged,
    /// What is there cannot be told now, and the pin was made under an older version.
    UntoldNow(&'a Untold),
    /// Nothing to raise, and nothing left stale by a change of version.
    Nothing,
}

/// What the artifact pin `read` of `approval`, which came to `now` on `shelf`, comes to
/// for a raise ([`ArtifactStep`]).
fn artifact_step<'a>(
    approval: ApprovalView<'_>,
    shelf: &Shelf,
    read: &ReadPin,
    now: &'a PinNow,
) -> ArtifactStep<'a> {
    let drift = match now {
        PinNow::Written(drift) => drift,
        PinNow::NotWritten => return ArtifactStep::Nothing,
    };
    match drift {
        ArtifactDrift::Change(ArtifactChange::Content(edit)) => match edit {
            Edit::Same {
                interpretation: InterpretationCheck::Older(change),
                ..
            } => ArtifactStep::Same(*change),
            Edit::Reinterpreted { then, now, changed } => match changed {
                ArtifactReinterpretation::Space(change) => ArtifactStep::Earlier {
                    change: *change,
                    then: *then,
                    now: *now,
                    way_out: WayOut::of(read.read_as().space(), changed, shelf.interpretations()),
                },
                ArtifactReinterpretation::Comparison(_) | ArtifactReinterpretation::Both { .. } => {
                    ArtifactStep::ComparisonChanged
                }
            },
            Edit::Same { .. } | Edit::Edited { .. } | Edit::KeptMeaning { .. } => {
                ArtifactStep::Nothing
            }
        },
        ArtifactDrift::Change(ArtifactChange::Untold(why)) => {
            let known = shelf
                .interpretations()
                .artifact(read.read_as().space(), read.pin().comparison());
            let older = known.map(|known| {
                interpretation_of(approval.effective_interpretation(read.pin()), known)
            });
            match older {
                Some(InterpretationCheck::Older(_)) => ArtifactStep::UntoldNow(why),
                Some(InterpretationCheck::Current | InterpretationCheck::Newer(_)) | None => {
                    ArtifactStep::Nothing
                }
            }
        }
        ArtifactDrift::Change(
            ArtifactChange::Gone { .. }
            | ArtifactChange::Arrived { .. }
            | ArtifactChange::StillAbsent,
        )
        | ArtifactDrift::Remade { .. } => ArtifactStep::Nothing,
    }
}

impl ApprovalPins<'_> {
    /// What `judge reinterpret` does with its pins: the declaration of those it raises
    /// (to the version of this build), added to `out.raise`, and those it leaves stale,
    /// added to `out.kept` (the table of [`Ledger::reinterpretation`]). An artifact pin
    /// whose hash differs under a newer version of its space alone is set beside what
    /// `earlier` read under the version it was made under (`earlier_check`); every
    /// other pin is read from what drift answered, never compared again.
    fn reinterpretation(
        &self,
        shelf: &Shelf,
        now: &ArtifactReadings,
        earlier: &EarlierReadings,
        out: &mut Reinterpretation,
    ) {
        let Ok(subject) = &self.subject else {
            return;
        };
        let approval = self.approval;
        let mut pins = Vec::new();
        if let Some((from, to)) = doc_raise(&subject.seen) {
            pins.push(PinRaise::Doc(PinReinterpretation::Own { from, to }));
        }
        for (pin, drift) in &subject.frame {
            if let Ok(edit) = drift
                && let Some((from, to)) = doc_raise(edit)
            {
                pins.push(PinRaise::Doc(PinReinterpretation::Upstream {
                    link: pin.link().clone(),
                    target: pin.target(),
                    from,
                    to,
                }));
            }
        }
        for (read, drift) in &subject.artifacts {
            let pin = read.pin();
            let from = approval.effective_interpretation(pin);
            let declared = |change: ArtifactReinterpretation| PinReinterpretation::Artifact {
                link: pin.link.clone(),
                artifact: pin.artifact.clone(),
                form: pin.form,
                from,
                to: raised(from, change),
            };
            let stays = |why: KeptStale| KeptPin {
                approval: approval.judgement(),
                subject: approval.subject(),
                link: pin.link.clone(),
                artifact: read.read_as().clone(),
                from,
                why,
            };
            match artifact_step(approval, shelf, read, drift) {
                ArtifactStep::Same(change) => pins.push(match change {
                    ArtifactReinterpretation::Comparison(_) => {
                        PinRaise::ArtifactComparison(declared(change))
                    }
                    ArtifactReinterpretation::Space(_) | ArtifactReinterpretation::Both { .. } => {
                        PinRaise::ArtifactSpace {
                            pin: declared(change),
                            raise: SpaceRaise::Same,
                        }
                    }
                }),
                ArtifactStep::Earlier {
                    change,
                    then,
                    now: hash,
                    ..
                } => {
                    let version = change.pinned;
                    let readings = match earlier.get(read.read_as().space(), version) {
                        Some(EarlierAnswer::Read(readings)) => readings,
                        Some(EarlierAnswer::NotKept) | None => {
                            out.kept.push(stays(KeptStale::NotKept { version }));
                            continue;
                        }
                    };
                    let state = readings
                        .get(read.read_as().name())
                        .map_or(ArtifactState::Unknown(Untold::NoAnswer), |reading| {
                            reading.state(pin.comparison())
                        });
                    let address = now
                        .of(read.read_as())
                        .and_then(ArtifactReading::address)
                        .cloned();
                    let check = earlier_check(then, state.told(), |a, b| {
                        approval.ledger.pin_same_meaning(read, a, b)
                    });
                    let raise = match check {
                        EarlierCheck::Same => SpaceRaise::SameUnderEarlier {
                            version,
                            hash,
                            address,
                        },
                        EarlierCheck::KeptMeaning(joined) => SpaceRaise::KeptMeaningUnderEarlier {
                            version,
                            declared: joined,
                            hash,
                            address,
                        },
                        EarlierCheck::Differs => {
                            out.kept.push(stays(KeptStale::EarlierDiffers { version }));
                            continue;
                        }
                        EarlierCheck::Absent => {
                            out.kept.push(stays(KeptStale::EarlierAbsent { version }));
                            continue;
                        }
                        EarlierCheck::Untold(why) => {
                            out.kept
                                .push(stays(KeptStale::EarlierUntold { version, why }));
                            continue;
                        }
                    };
                    pins.push(PinRaise::ArtifactSpace {
                        pin: declared(ArtifactReinterpretation::Space(change)),
                        raise,
                    });
                }
                ArtifactStep::ComparisonChanged => {
                    out.kept.push(stays(KeptStale::ComparisonChanged));
                }
                ArtifactStep::UntoldNow(why) => {
                    out.kept
                        .push(stays(KeptStale::UntoldNow { why: why.clone() }));
                }
                ArtifactStep::Nothing => {}
            }
        }
        if let Ok(pins) = NonEmptyVec::from_vec(pins) {
            out.raise.push(Reinterpretable {
                approval: approval.judgement(),
                subject: approval.subject(),
                pins,
            });
        }
    }
}

/// The versions a document's pin is raised from and to, when drift tells its hash as
/// the same under an older version.
fn doc_raise(edit: &DocEdit) -> Option<(InterpretationVersion, InterpretationVersion)> {
    match edit {
        Edit::Same {
            interpretation: InterpretationCheck::Older(change),
            ..
        } => Some((change.pinned, change.now)),
        Edit::Same { .. }
        | Edit::Reinterpreted { .. }
        | Edit::Edited { .. }
        | Edit::KeptMeaning { .. } => None,
    }
}

/// The versions of an artifact pin read as made under `from`, with what `change` says
/// is older raised to this build's.
fn raised(
    from: ArtifactInterpretation,
    change: ArtifactReinterpretation,
) -> ArtifactInterpretation {
    match change {
        ArtifactReinterpretation::Space(space) => ArtifactInterpretation {
            space: space.now,
            ..from
        },
        ArtifactReinterpretation::Comparison(comparison) => ArtifactInterpretation {
            comparison: comparison.now,
            ..from
        },
        ArtifactReinterpretation::Both { space, comparison } => ArtifactInterpretation {
            space: space.now,
            comparison: comparison.now,
        },
    }
}

impl Ledger {
    /// What to read under an earlier version of a space's interpretation for
    /// `judge reinterpret`: each artifact pin of an approval that stands in `shelf` whose
    /// hash differs under a newer version of its space alone
    /// ([`Edit::Reinterpreted`] of [`ArtifactReinterpretation::Space`]), when its space
    /// keeps the version the pin was made under, by (space, that version), by the name it
    /// is read as, with its comparison. Read from what drift answered: no version is
    /// compared again. Only `judge reinterpret` asks it.
    pub fn earlier_asks(&self, shelf: &Shelf) -> EarlierAsks {
        let mut asks = EarlierAsks::new();
        for pins in &PinsNow::of(self, shelf).approvals {
            let Ok(subject) = &pins.subject else {
                continue;
            };
            for (read, now) in &subject.artifacts {
                match artifact_step(pins.approval, shelf, read, now) {
                    ArtifactStep::Earlier {
                        change,
                        way_out: WayOut::Reinterpret,
                        ..
                    } => asks.ask(
                        read.read_as().space().clone(),
                        change.pinned,
                        read.read_as().name().clone(),
                        read.pin().comparison().clone(),
                    ),
                    ArtifactStep::Earlier {
                        way_out: WayOut::ApproveAgain,
                        ..
                    }
                    | ArtifactStep::Same(_)
                    | ArtifactStep::ComparisonChanged
                    | ArtifactStep::UntoldNow(_)
                    | ArtifactStep::Nothing => {}
                }
            }
        }
        asks
    }

    /// Which pins of the approvals that stand in `shelf` `judge reinterpret` raises, and
    /// which it leaves stale, with why: the one place it is decided, for each pin, from
    /// what drift answered and, for an artifact pin whose hash differs under a newer
    /// version of its space alone, from what that space's earlier version made of the
    /// content now (`earlier`, the answer to [`Ledger::earlier_asks`]) beside the pin's
    /// hash ([`EarlierCheck`]). The hash raised to is the one made now under this
    /// version, with the address `now` (the readings of the same run) gives for its name.
    ///
    /// | what drift answered of the pin | under the earlier version | what comes of it |
    /// |---|---|---|
    /// | a document's (own, upstream): the same, older | — | [`PinRaise::Doc`] |
    /// | an artifact's: the same, older by its comparison alone | — | [`PinRaise::ArtifactComparison`] |
    /// | an artifact's: the same, older by its space | — | [`SpaceRaise::Same`] |
    /// | an artifact's: differs, older by its space alone | the same hash | [`SpaceRaise::SameUnderEarlier`] |
    /// | the same | another hash, joined | [`SpaceRaise::KeptMeaningUnderEarlier`] |
    /// | the same | another hash | [`KeptStale::EarlierDiffers`] |
    /// | the same | nothing there | [`KeptStale::EarlierAbsent`] |
    /// | the same | cannot be told | [`KeptStale::EarlierUntold`] |
    /// | the same | the version not kept | [`KeptStale::NotKept`] |
    /// | an artifact's: differs, older by its comparison | — | [`KeptStale::ComparisonChanged`] |
    /// | an artifact's: cannot be told now, older | — | [`KeptStale::UntoldNow`] |
    pub fn reinterpretation(
        &self,
        shelf: &Shelf,
        now: &ArtifactReadings,
        earlier: &EarlierReadings,
    ) -> Reinterpretation {
        let mut out = Reinterpretation {
            raise: Vec::new(),
            kept: Vec::new(),
        };
        for pins in &PinsNow::of(self, shelf).approvals {
            pins.reinterpretation(shelf, now, earlier, &mut out);
        }
        out
    }

    /// What `check` counts of the pins of the approvals that stand in `shelf`, reading
    /// no earlier version: those whose hash is the same under this version and was made
    /// under an older one (`judge reinterpret` raises them), and the artifact pins whose
    /// hash differs under a newer version of their space alone, which keeps the version
    /// they were made under (`judge reinterpret` checks them under it).
    pub fn reinterpret_candidates(&self, shelf: &Shelf) -> Candidates {
        let mut counted = Candidates {
            same: 0,
            to_check: 0,
        };
        for pins in &PinsNow::of(self, shelf).approvals {
            let Ok(subject) = &pins.subject else {
                continue;
            };
            if doc_raise(&subject.seen).is_some() {
                counted.same += 1;
            }
            for (_, drift) in &subject.frame {
                if let Ok(edit) = drift
                    && doc_raise(edit).is_some()
                {
                    counted.same += 1;
                }
            }
            for (read, now) in &subject.artifacts {
                match artifact_step(pins.approval, shelf, read, now) {
                    ArtifactStep::Same(_) => counted.same += 1,
                    ArtifactStep::Earlier {
                        way_out: WayOut::Reinterpret,
                        ..
                    } => counted.to_check += 1,
                    ArtifactStep::Earlier {
                        way_out: WayOut::ApproveAgain,
                        ..
                    }
                    | ArtifactStep::ComparisonChanged
                    | ArtifactStep::UntoldNow(_)
                    | ArtifactStep::Nothing => {}
                }
            }
        }
        counted
    }
}

/// The last step of [`refusal`]: not pinned as changed when a hash was named, else
/// nothing to declare.
fn last_step(named: Option<PinnedHash>) -> SameMeaningRefusal {
    match named {
        Some(hash) => SameMeaningRefusal::NotPinned {
            hash: hash.to_string(),
        },
        None => SameMeaningRefusal::NothingToDeclare,
    }
}

#[cfg(test)]
mod tests;
