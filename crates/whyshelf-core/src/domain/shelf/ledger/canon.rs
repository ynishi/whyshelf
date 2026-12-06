//! The canonical form of a record, its two ends ([`Record::to_canon`] and
//! [`Record::from_canon`]) and why a form is no record ([`RecordProblem`]): the one
//! version, the keys each kind of record has and the words of the form, for every
//! kind of record at once.

use std::collections::{BTreeMap, BTreeSet};

use thiserror::Error;

use crate::domain::actor::{Actor, Attribution, SameName};
use crate::domain::canon::Canon;
use crate::domain::error::ValueError;
use crate::domain::hash::{ContentHash, HashKind};
use crate::domain::id::{DocId, EntityId};
use crate::domain::nonempty::{NonBlank, NonEmptySet, NonEmptyVec};

use super::super::artifact::{
    ArtifactHash, ArtifactInterpretation, ArtifactKey, ArtifactName, ArtifactNameProblem,
    Comparison, ComparisonProblem, ContentAddress, InterpretationVersion, OpaqueProblem, Revision,
    Space, SpaceProblem,
};
use super::super::build::FailureTag;
use super::super::doc::{DocHash, DocKey};
use super::super::schema::{
    BookName, EntryName, KeyForm, KeyPrefix, KeyProblem, KeyTail, NameProblem, Slug, parse_tail,
};
use super::{
    ArtifactPin, Decision, DecisionProblem, DecisionVerb, Exempt, ExemptOf, ExemptSubject,
    FramePin, JudgedAt, JudgementId, Moved, MovedOf, MovedProblem, NameForm, PATH_ONLY_SPACE,
    PinReinterpretation, PinnedArtifact, RaisedEntry, RaisedHash, Record, RecordHash,
    Reinterpreted, ReinterpretedHashes, ReinterpretedProblem, Revocation, SameMeaning,
    SameMeaningOf, SameMeaningProblem, Seen,
};

/// The version of the canonical form of a record.
const VERSION: i64 = 1;

/// Why a canonical form is not a record.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RecordProblem {
    /// The value is not a map.
    #[error("a record is a map")]
    NotAMap,
    /// A key every record of its kind has is missing.
    #[error("the record has no `{key}`")]
    MissingKey {
        /// The key.
        key: String,
    },
    /// A key the map it is in does not have in this kind of record as this reader
    /// knows it, a key known in other kinds included: a record of a newer form, as the
    /// form grows by keys and a newer one may allow a known key in another place (see
    /// [`RecordForm`]).
    #[error("the record has `{key}`, which this whyshelf does not know where it is")]
    UnknownKey {
        /// The key.
        key: String,
    },
    /// A key this reader knows, where it cannot be: no form this program writes.
    #[error("the record has `{key}` where it cannot be: {why}")]
    KeyNotAllowed {
        /// The key.
        key: String,
        /// Why it cannot be there.
        why: &'static str,
    },
    /// A value of the wrong shape.
    #[error("`{key}` is not {expected}")]
    WrongType {
        /// The key.
        key: String,
        /// What it should be.
        expected: &'static str,
    },
    /// A version this reader does not know.
    #[error("version {found} of a record is not known")]
    UnknownVersion {
        /// The version found.
        found: i64,
    },
    /// A `kind` that is neither `decision` nor `revocation`.
    #[error("`{found}` is not a kind of record")]
    UnknownKind {
        /// What was found.
        found: String,
    },
    /// A `kind` of a key in a frame that this reader does not know: of the key, or of
    /// its tail.
    #[error("`{found}` is not a kind of key")]
    UnknownKeyKind {
        /// What was found.
        found: String,
    },
    /// A `verb` this reader does not know.
    #[error("`{found}` is not a verb of a decision")]
    UnknownVerb {
        /// What was found.
        found: String,
    },
    /// A retirement's `seen` that is not one of the four.
    #[error("`{found}` is not something a retirement saw")]
    UnknownSeen {
        /// What was found.
        found: String,
    },
    /// A text that is not a valid identifier, hash, actor or reason.
    #[error("`{key}` is not valid")]
    BadValue {
        /// The key.
        key: String,
        /// Why.
        #[source]
        source: ValueError,
    },
    /// A content address or a revision that is no opaque value.
    #[error("`{key}` is not an opaque value")]
    BadOpaque {
        /// The key.
        key: String,
        /// Why.
        #[source]
        source: OpaqueProblem,
    },
    /// The `state` of a pinned artifact that is neither `present` nor `absent`.
    #[error("`{found}` is not something an approval saw of an artifact")]
    UnknownArtifactState {
        /// What was found.
        found: String,
    },
    /// A key of a document in a frame that breaks the key grammar.
    #[error("a key in the record is not valid")]
    BadKey(#[source] KeyProblem),
    /// A name in a frame that breaks the name grammar.
    #[error("a name in the record is not valid")]
    BadName(#[source] NameProblem),
    /// A revocation that names no decision.
    #[error("a revocation names no decision")]
    EmptyTargets,
    /// The record is well formed but breaks an invariant of a decision.
    #[error("the record breaks an invariant of a decision")]
    Invariant(#[source] DecisionProblem),
    /// A declaration that an edit keeps the meaning names no earlier hash.
    #[error("a declaration of the same meaning names no earlier hash")]
    EmptyFrom,
    /// The record is well formed but breaks an invariant of a declaration.
    #[error("the record breaks an invariant of a declaration of the same meaning")]
    SameMeaning(#[source] SameMeaningProblem),
    /// The comparison of an artifact pin is not one.
    #[error("the comparison of a pinned artifact is not one")]
    BadComparison(#[source] ComparisonProblem),
    /// The `kind` of what a declaration is about is neither `doc` nor `artifact`.
    #[error("`{found}` is not something a declaration of the same meaning is about")]
    UnknownSubjectKind {
        /// What was found.
        found: String,
    },
    /// The space of an artifact is no space.
    #[error("the space of an artifact in the record is not one")]
    BadSpace(#[source] SpaceProblem),
    /// The name of an artifact is no name.
    #[error("the name of an artifact in the record is not one")]
    BadArtifactName(#[source] ArtifactNameProblem),
    /// The record is well formed but breaks an invariant of a declaration of a move.
    #[error("the record breaks an invariant of a declaration of a move")]
    Moved(#[source] MovedProblem),
    /// A `ran_by` that is the record's `actor`: a name is written once, so this is no
    /// form this program writes, and reading it as one name would give a record whose
    /// form, and hash, are not the stored one's.
    #[error("the record's `ran_by` is its actor `{name}`: one name is written once")]
    RanByIsActor {
        /// The name.
        name: String,
    },
    /// The `kind` of a pin a declaration of a reinterpretation raises that is none of
    /// `own`, `upstream` and `artifact`.
    #[error("`{found}` is not a kind of pin a declaration of a reinterpretation raises")]
    UnknownPinKind {
        /// What was found.
        found: String,
    },
    /// A version of the interpretation that is no version: 0, below it, or too large.
    #[error("`{key}` is not a version of the interpretation: versions are 1 and above")]
    BadInterpretation {
        /// The key.
        key: String,
    },
    /// The record is well formed but breaks an invariant of a declaration of a
    /// reinterpretation.
    #[error("the record breaks an invariant of a declaration of a reinterpretation")]
    Reinterpreted(#[source] ReinterpretedProblem),
    /// The `as` of an entry of a record of the hashes of a reinterpretation that is
    /// neither `pinned` nor `now`.
    #[error("`{found}` is not what a record of the hashes of a reinterpretation says of a pin")]
    UnknownRaisedAs {
        /// What was found.
        found: String,
    },
}

/// Why a canonical form is not a record this reader reads, as told by
/// [`Record::from_canon`]: written by a newer whyshelf, or broken. The one place it is
/// decided, by the variant of the [`RecordProblem`] alone (no key name is looked up).
///
/// The form grows only by new keys, new kinds and words, and new prefixes of a hash;
/// the type of a known key is never changed. So what this reader does not know is
/// newer, and what it knows but cannot read is broken.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RecordForm {
    /// Written by a newer whyshelf: a version, a kind, a word, a key or a prefix of a
    /// hash this reader does not know.
    #[error("the record is of a form newer than this whyshelf")]
    Newer(#[source] RecordProblem),
    /// Not a record of any form: a known key of the wrong type or where it cannot be, a
    /// value that is not valid, a record that breaks an invariant.
    #[error("the record is no record")]
    Broken(#[source] RecordProblem),
}

impl RecordForm {
    /// Tells a problem as newer or broken: by its variant alone, with no wildcard.
    fn of(problem: RecordProblem) -> Self {
        let newer = match &problem {
            RecordProblem::UnknownVersion { .. }
            | RecordProblem::UnknownKind { .. }
            | RecordProblem::UnknownKeyKind { .. }
            | RecordProblem::UnknownVerb { .. }
            | RecordProblem::UnknownSeen { .. }
            | RecordProblem::UnknownArtifactState { .. }
            | RecordProblem::UnknownSubjectKind { .. }
            | RecordProblem::UnknownPinKind { .. }
            | RecordProblem::UnknownRaisedAs { .. }
            | RecordProblem::UnknownKey { .. }
            | RecordProblem::BadComparison(ComparisonProblem::UnknownKind { .. })
            | RecordProblem::BadValue {
                source: ValueError::HashPrefix,
                ..
            } => true,
            RecordProblem::NotAMap
            | RecordProblem::MissingKey { .. }
            | RecordProblem::KeyNotAllowed { .. }
            | RecordProblem::WrongType { .. }
            | RecordProblem::BadValue { .. }
            | RecordProblem::BadOpaque { .. }
            | RecordProblem::BadKey(_)
            | RecordProblem::BadName(_)
            | RecordProblem::EmptyTargets
            | RecordProblem::Invariant(_)
            | RecordProblem::EmptyFrom
            | RecordProblem::SameMeaning(_)
            | RecordProblem::BadComparison(_)
            | RecordProblem::BadSpace(_)
            | RecordProblem::BadArtifactName(_)
            | RecordProblem::Moved(_)
            | RecordProblem::RanByIsActor { .. }
            | RecordProblem::BadInterpretation { .. }
            | RecordProblem::Reinterpreted(_) => false,
        };
        if newer {
            Self::Newer(problem)
        } else {
            Self::Broken(problem)
        }
    }

    /// The problem, newer or broken.
    pub fn problem(&self) -> &RecordProblem {
        match self {
            Self::Newer(problem) | Self::Broken(problem) => problem,
        }
    }

    /// Whether a newer whyshelf wrote it.
    pub fn is_newer(&self) -> bool {
        matches!(self, Self::Newer(_))
    }
}

type CanonMap = BTreeMap<String, Canon>;

fn missing(key: &str) -> RecordProblem {
    RecordProblem::MissingKey {
        key: key.to_owned(),
    }
}

fn wrong(key: &str, expected: &'static str) -> RecordProblem {
    RecordProblem::WrongType {
        key: key.to_owned(),
        expected,
    }
}

fn bad(key: &str, source: ValueError) -> RecordProblem {
    RecordProblem::BadValue {
        key: key.to_owned(),
        source,
    }
}

fn entry<'a>(map: &'a CanonMap, key: &str) -> Result<&'a Canon, RecordProblem> {
    map.get(key).ok_or_else(|| missing(key))
}

fn text<'a>(map: &'a CanonMap, key: &str) -> Result<&'a str, RecordProblem> {
    match entry(map, key)? {
        Canon::Str(s) => Ok(s),
        _ => Err(wrong(key, "a text")),
    }
}

fn int(map: &CanonMap, key: &str) -> Result<i64, RecordProblem> {
    match entry(map, key)? {
        Canon::Int(n) => Ok(*n),
        _ => Err(wrong(key, "a whole number")),
    }
}

fn items<'a>(map: &'a CanonMap, key: &str) -> Result<&'a [Canon], RecordProblem> {
    match entry(map, key)? {
        Canon::List(items) => Ok(items),
        _ => Err(wrong(key, "a list")),
    }
}

fn submap<'a>(map: &'a CanonMap, key: &str) -> Result<&'a CanonMap, RecordProblem> {
    match entry(map, key)? {
        Canon::Map(m) => Ok(m),
        _ => Err(wrong(key, "a map")),
    }
}

/// Checks that a map has exactly these keys.
fn exact(map: &CanonMap, keys: &[&str]) -> Result<(), RecordProblem> {
    exact_with(map, keys, &[])
}

/// Checks that a map has every key of `required`, and no key beyond those and
/// `optional`: the keys added after the first version of a record are optional, so
/// a record written before them reads back as it was (rule A5), as `ran_by` is.
fn exact_with(map: &CanonMap, required: &[&str], optional: &[&str]) -> Result<(), RecordProblem> {
    if let Some(key) = required.iter().find(|k| !map.contains_key(**k)) {
        return Err(missing(key));
    }
    if let Some(key) = map
        .keys()
        .find(|k| !required.contains(&k.as_str()) && !optional.contains(&k.as_str()))
    {
        return Err(RecordProblem::UnknownKey { key: key.clone() });
    }
    Ok(())
}

/// The key of an approval, and of an artifact pin, that holds the version of the
/// interpretation its hashes were made under (left out when every version is the
/// first, so a record made before versions existed has the form, and the hash, it had).
const INTERPRETATION: &str = "interpretation";

/// A version of the interpretation, as written under `key`: a whole number, 1 and
/// above.
fn version_of(canon: &Canon, key: &str) -> Result<InterpretationVersion, RecordProblem> {
    let Canon::Int(n) = canon else {
        return Err(wrong(key, "a whole number"));
    };
    u32::try_from(*n)
        .ok()
        .and_then(InterpretationVersion::new)
        .ok_or_else(|| RecordProblem::BadInterpretation {
            key: key.to_owned(),
        })
}

fn version_canon(version: InterpretationVersion) -> Canon {
    Canon::Int(i64::from(version.get()))
}

/// The two versions of an artifact pin, as a map of `space` and `comparison`.
fn artifact_versions_canon(versions: ArtifactInterpretation) -> Canon {
    Canon::map([
        ("space", version_canon(versions.space)),
        ("comparison", version_canon(versions.comparison)),
    ])
}

fn artifact_versions_of(canon: &Canon, key: &str) -> Result<ArtifactInterpretation, RecordProblem> {
    let Canon::Map(map) = canon else {
        return Err(wrong(key, "a map of a space and a comparison"));
    };
    exact(map, &["space", "comparison"])?;
    Ok(ArtifactInterpretation {
        space: version_of(entry(map, "space")?, "space")?,
        comparison: version_of(entry(map, "comparison")?, "comparison")?,
    })
}

/// The version of the interpretation an approval's document hashes were made under:
/// the first when the key is not there. The first is never written, so a record that
/// writes it was not made here.
fn doc_interpretation_of(map: &CanonMap) -> Result<InterpretationVersion, RecordProblem> {
    match map.get(INTERPRETATION) {
        None => Ok(InterpretationVersion::FIRST),
        Some(canon) => match version_of(canon, INTERPRETATION)? {
            version if version.is_first() => Err(wrong(
                INTERPRETATION,
                "a version after the first (the first is written as no key)",
            )),
            version => Ok(version),
        },
    }
}

/// The versions of the interpretation an artifact pin's hash was made under: the
/// first of both when the key is not there, which is never written.
fn artifact_interpretation_of(map: &CanonMap) -> Result<ArtifactInterpretation, RecordProblem> {
    match map.get(INTERPRETATION) {
        None => Ok(ArtifactInterpretation::FIRST),
        Some(canon) => match artifact_versions_of(canon, INTERPRETATION)? {
            versions if versions.is_first() => Err(wrong(
                INTERPRETATION,
                "versions not all the first (the first is written as no key)",
            )),
            versions => Ok(versions),
        },
    }
}

/// An optional opaque value: absent when the key is not there.
fn opaque_of<T>(
    map: &CanonMap,
    key: &str,
    make: fn(String) -> Result<T, OpaqueProblem>,
) -> Result<Option<T>, RecordProblem> {
    match map.get(key) {
        None => Ok(None),
        Some(Canon::Str(s)) => {
            make(s.clone())
                .map(Some)
                .map_err(|source| RecordProblem::BadOpaque {
                    key: key.to_owned(),
                    source,
                })
        }
        Some(_) => Err(wrong(key, "a text")),
    }
}

/// Adds an optional text to the entries of a canonical form, only when there is one:
/// a record without it has the form a record of the first version had.
fn push_opaque<'a>(entries: &mut Vec<(&'a str, Canon)>, key: &'a str, value: Option<&str>) {
    if let Some(value) = value {
        entries.push((key, Canon::str(value)));
    }
}

fn doc_hash(map: &CanonMap, key: &str) -> Result<DocHash, RecordProblem> {
    text(map, key)?
        .parse::<ContentHash>()
        .map(DocHash::restore)
        .map_err(|e| bad(key, e))
}

fn doc_id(map: &CanonMap, key: &str) -> Result<DocId, RecordProblem> {
    text(map, key)?.parse::<DocId>().map_err(|e| bad(key, e))
}

fn judgement_id_of(raw: &str, key: &str) -> Result<JudgementId, RecordProblem> {
    raw.parse::<EntityId>()
        .map(JudgementId::new)
        .map_err(|e| bad(key, e))
}

/// A closed set of words of the canonical form, each with its one spelling. `as_str`
/// writes it and `parse` reads it, both from the one table, so the two ends of the
/// form cannot disagree about a word and no code compares a text with a literal.
macro_rules! tags {
    ($(#[$meta:meta])* $name:ident { $($variant:ident => $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        enum $name {
            $($variant),+
        }

        impl $name {
            const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $text),+
                }
            }

            fn parse(text: &str) -> Option<Self> {
                match text {
                    $($text => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }
    };
}

tags!(
    /// The `kind` of a record.
    RecordKind {
        Decision => "decision",
        Revocation => "revocation",
        SameMeaning => "same_meaning",
        Moved => "moved",
        Exempt => "exempt",
        Reinterpreted => "reinterpreted",
        ReinterpretedHashes => "reinterpreted_hashes",
    }
);

tags!(
    /// What an entry of a record of the hashes of a reinterpretation says of its pin's
    /// hash under the version raised to.
    RaisedAs {
        Pinned => "pinned",
        Now => "now",
    }
);

tags!(
    /// The `kind` of a pin a declaration of a reinterpretation raises.
    PinKind {
        Own => "own",
        Upstream => "upstream",
        Artifact => "artifact",
    }
);

tags!(
    /// The `kind` of what a declaration of the same meaning is about.
    SubjectKind {
        Doc => "doc",
        Artifact => "artifact",
    }
);

tags!(
    /// The `verb` of a decision.
    Verb {
        Approve => "approve",
        Deny => "deny",
        Deprecate => "deprecate",
        Retire => "retire",
    }
);

tags!(
    /// The `state` of what a retirement saw.
    SeenState {
        At => "at",
        Invalid => "invalid",
        Gone => "gone",
        Unknown => "unknown",
    }
);

tags!(
    /// The `kind` of a key in a frame.
    KeyFormKind {
        Prefixed => "prefixed",
        Slug => "slug",
    }
);

tags!(
    /// The `kind` of the tail of a prefixed key.
    TailKind {
        Number => "number",
        Name => "name",
    }
);

impl Verb {
    fn of(verb: &DecisionVerb) -> Self {
        match verb {
            DecisionVerb::Approve { .. } => Self::Approve,
            DecisionVerb::Deny { .. } => Self::Deny,
            DecisionVerb::Deprecate { .. } => Self::Deprecate,
            DecisionVerb::Retire { .. } => Self::Retire,
        }
    }
}

fn key_form_canon(form: &KeyForm) -> Canon {
    match form {
        KeyForm::Prefixed { prefix, tail } => {
            let tail = match tail {
                KeyTail::Number(n) => Canon::map([
                    ("kind", Canon::str(TailKind::Number.as_str())),
                    // A `u64` may not fit the `i64` a canonical integer is, so the
                    // number is kept as its text.
                    ("value", Canon::str(n.to_string())),
                ]),
                KeyTail::Name(name) => Canon::map([
                    ("kind", Canon::str(TailKind::Name.as_str())),
                    ("value", Canon::str(name.as_str())),
                ]),
            };
            Canon::map([
                ("kind", Canon::str(KeyFormKind::Prefixed.as_str())),
                ("prefix", Canon::str(prefix.as_str())),
                ("tail", tail),
            ])
        }
        KeyForm::Slug(slug) => Canon::map([
            ("kind", Canon::str(KeyFormKind::Slug.as_str())),
            ("value", Canon::str(slug.as_str())),
        ]),
    }
}

fn key_form_from(map: &CanonMap) -> Result<KeyForm, RecordProblem> {
    let kind = text(map, "kind")?;
    match KeyFormKind::parse(kind) {
        Some(KeyFormKind::Slug) => {
            exact(map, &["kind", "value"])?;
            Slug::new(text(map, "value")?)
                .map(KeyForm::Slug)
                .map_err(RecordProblem::BadKey)
        }
        Some(KeyFormKind::Prefixed) => {
            exact(map, &["kind", "prefix", "tail"])?;
            let prefix = KeyPrefix::new(text(map, "prefix")?).map_err(RecordProblem::BadKey)?;
            let tail = submap(map, "tail")?;
            exact(tail, &["kind", "value"])?;
            let value = text(tail, "value")?;
            // The tail is read by the grammar's own reader, so a record holds no key
            // a document could not have (a number with a leading zero, or too long).
            let read = parse_tail(value).map_err(RecordProblem::BadKey)?;
            let tail_kind = text(tail, "kind")?;
            let tail = match (TailKind::parse(tail_kind), read) {
                (Some(TailKind::Number), tail @ KeyTail::Number(_))
                | (Some(TailKind::Name), tail @ KeyTail::Name(_)) => tail,
                (Some(_), _) => {
                    return Err(wrong(
                        "value",
                        "the kind of the tail is the kind its text reads as",
                    ));
                }
                (None, _) => {
                    return Err(RecordProblem::UnknownKeyKind {
                        found: tail_kind.to_owned(),
                    });
                }
            };
            Ok(KeyForm::Prefixed { prefix, tail })
        }
        None => Err(RecordProblem::UnknownKeyKind {
            found: kind.to_owned(),
        }),
    }
}

/// The optional key of a pin, and of what an approval saw of its subject and of an
/// artifact, that holds a [`ContentAddress`] (rule A5).
const ADDRESS: &str = "address";
/// The optional key of an approval that holds the [`ContentAddress`] of the approved
/// document's file.
const SEEN_ADDRESS: &str = "seen_address";
/// The optional key of an approval that holds its [`Revision`].
const REVISION: &str = "revision";
/// The optional key of an approval that holds its pins of artifacts (left out when
/// there is none, so an approval that stands on no artifact has the first form).
const ARTIFACTS: &str = "artifacts";
/// The optional key of a decision and of a declaration of the same meaning of a
/// document that holds the book its document was in when it was made, which who may
/// decide reads (left out when the shelf could not tell one, so a record without it
/// has the form, and the hash, a record made before had).
const BOOK: &str = "book";

/// The optional key of every kind of record that holds who ran the command, when it
/// was not the actor (left out otherwise, so a record of one name has the form, and
/// the hash, a record made before had).
const RAN_BY: &str = "ran_by";
/// The keys every kind of record may have beside its own, which says who ran the
/// command ([`Attribution`]).
const ATTRIBUTION_OPTIONAL: [&str; 1] = [RAN_BY];

/// The optional keys of a kind of record: its own, and [`ATTRIBUTION_OPTIONAL`].
fn with_attribution<'a>(own: &[&'a str]) -> Vec<&'a str> {
    own.iter().chain(&ATTRIBUTION_OPTIONAL).copied().collect()
}

/// Adds who answers for a record, and who ran the command when it is another, to
/// the entries of its canonical form: the one writer of an [`Attribution`].
fn push_attribution(entries: &mut Vec<(&str, Canon)>, by: &Attribution) {
    entries.push(("actor", Canon::str(by.actor().as_str())));
    push_opaque(entries, RAN_BY, by.ran_by().map(Actor::as_str));
}

/// The optional `book` of a record: absent when the key is not there.
fn book_of(map: &CanonMap) -> Result<Option<BookName>, RecordProblem> {
    match map.get(BOOK) {
        None => Ok(None),
        Some(Canon::Str(s)) => BookName::new(s).map(Some).map_err(RecordProblem::BadName),
        Some(_) => Err(wrong(BOOK, "a text")),
    }
}

fn pin_canon(pin: &FramePin) -> Canon {
    let mut entries = vec![
        ("link", Canon::str(pin.link().as_str())),
        ("target", Canon::str(pin.target().to_string())),
        (
            "key",
            Canon::map([
                ("book", Canon::str(pin.key().book.as_str())),
                ("form", key_form_canon(&pin.key().form)),
            ]),
        ),
        ("hash", Canon::str(pin.hash().to_string())),
    ];
    push_opaque(
        &mut entries,
        ADDRESS,
        pin.address().map(ContentAddress::as_str),
    );
    Canon::map(entries)
}

fn pin_from(canon: &Canon) -> Result<FramePin, RecordProblem> {
    let Canon::Map(map) = canon else {
        return Err(wrong("frame", "a list of maps"));
    };
    exact_with(map, &["link", "target", "key", "hash"], &[ADDRESS])?;
    let link = EntryName::new(text(map, "link")?).map_err(RecordProblem::BadName)?;
    let target = doc_id(map, "target")?;
    let key = submap(map, "key")?;
    exact(key, &["book", "form"])?;
    let book = BookName::new(text(key, "book")?).map_err(RecordProblem::BadName)?;
    let form = key_form_from(submap(key, "form")?)?;
    let hash = doc_hash(map, "hash")?;
    let address = opaque_of(map, ADDRESS, ContentAddress::from_validated)?;
    Ok(FramePin::new(
        link,
        target,
        DocKey { book, form },
        hash,
        address,
    ))
}

tags!(
    /// The `state` of what an approval saw of an artifact.
    ArtifactSeenState {
        Present => "present",
        Absent => "absent",
    }
);

fn artifact_pin_canon(pin: &ArtifactPin) -> Canon {
    let (state, hash) = match &pin.seen {
        PinnedArtifact::Present { hash, .. } => {
            (ArtifactSeenState::Present, Canon::str(hash.to_string()))
        }
        PinnedArtifact::Absent => (ArtifactSeenState::Absent, Canon::Null),
    };
    let mut entries = vec![
        ("link", Canon::str(pin.link.as_str())),
        ("state", Canon::str(state.as_str())),
        ("hash", hash),
    ];
    push_artifact(&mut entries, &pin.artifact, pin.form);
    push_opaque(
        &mut entries,
        ADDRESS,
        pin.seen.address().map(ContentAddress::as_str),
    );
    // `bytes` is written as no key, so a pin made the way every pin was made before
    // comparisons existed has the same form, and the same record hash, as before.
    if pin.comparison != Comparison::Bytes {
        entries.push((
            COMPARE,
            Canon::map([
                ("kind", Canon::str(pin.comparison.kind_word())),
                (
                    "ignore",
                    Canon::list(pin.comparison.ignored().map(|p| Canon::str(p.as_str()))),
                ),
            ]),
        ));
    }
    if !pin.interpretation.is_first() {
        entries.push((INTERPRETATION, artifact_versions_canon(pin.interpretation)));
    }
    Canon::map(entries)
}

/// The optional key of an artifact pin that holds the comparison its hash was made
/// with, when it is not `bytes`.
const COMPARE: &str = "compare";

fn comparison_from(map: &CanonMap) -> Result<Comparison, RecordProblem> {
    let Some(entry) = map.get(COMPARE) else {
        return Ok(Comparison::Bytes);
    };
    let Canon::Map(compare) = entry else {
        return Err(wrong(COMPARE, "a map"));
    };
    exact(compare, &["kind", "ignore"])?;
    let ignore = items(compare, "ignore")?
        .iter()
        .map(|c| match c {
            Canon::Str(s) => Ok(s.clone()),
            _ => Err(wrong("ignore", "a list of texts")),
        })
        .collect::<Result<Vec<_>, _>>()?;
    // As this code writes it: sorted, each once. Another order is no form made here.
    if ignore.windows(2).any(|w| w[0] >= w[1]) {
        return Err(wrong("ignore", "a sorted list of texts, each once"));
    }
    match Comparison::parse(text(compare, "kind")?, &ignore) {
        // `bytes` is never written as a key, so a record that writes it was not made
        // here.
        Ok(Comparison::Bytes) => Err(wrong(COMPARE, "a comparison other than bytes")),
        Ok(comparison) => Ok(comparison),
        Err(why) => Err(RecordProblem::BadComparison(why)),
    }
}

/// The keys that name an artifact in a record made now.
const SPACED_KEYS: [&str; 2] = ["space", "name"];
/// The key that names an artifact in a record written before spaces existed.
const PATH_KEY: &str = "path";

/// Adds the artifact to the entries of a canonical form, in the form the record
/// had: `space` and `name`, or, for a record read back that was written before
/// spaces existed, `path` alone, so that it keeps its form and its hash.
fn push_artifact(entries: &mut Vec<(&str, Canon)>, artifact: &ArtifactKey, form: NameForm) {
    match form {
        NameForm::Spaced => {
            entries.push(("space", Canon::str(artifact.space().as_str())));
            entries.push(("name", Canon::str(artifact.name().as_str())));
        }
        NameForm::PathOnly => entries.push((PATH_KEY, Canon::str(artifact.name().as_str()))),
    }
}

/// The artifact a map names, and the form it is written in: `space` and `name`, or
/// `path` and no `space` (a record written before spaces existed, whose path is a
/// name in [`PATH_ONLY_SPACE`]). `others` are the keys the map has beside these,
/// `optional` those it may have; both forms are checked to have no key beyond them.
fn artifact_of(
    map: &CanonMap,
    others: &[&str],
    optional: &[&str],
) -> Result<(ArtifactKey, NameForm), RecordProblem> {
    let name_of =
        |key: &str| ArtifactName::new(text(map, key)?).map_err(RecordProblem::BadArtifactName);
    if map.contains_key("space") || !map.contains_key(PATH_KEY) {
        let required: Vec<&str> = others.iter().copied().chain(SPACED_KEYS).collect();
        exact_with(map, &required, optional)?;
        let space = Space::new(text(map, "space")?).map_err(RecordProblem::BadSpace)?;
        Ok((ArtifactKey::new(space, name_of("name")?), NameForm::Spaced))
    } else {
        let required: Vec<&str> = others.iter().copied().chain([PATH_KEY]).collect();
        exact_with(map, &required, optional)?;
        let space = Space::new(PATH_ONLY_SPACE).map_err(RecordProblem::BadSpace)?;
        Ok((
            ArtifactKey::new(space, name_of(PATH_KEY)?),
            NameForm::PathOnly,
        ))
    }
}

fn artifact_pin_from(canon: &Canon) -> Result<ArtifactPin, RecordProblem> {
    let Canon::Map(map) = canon else {
        return Err(wrong(ARTIFACTS, "a list of maps"));
    };
    let (artifact, form) = artifact_of(
        map,
        &["link", "state", "hash"],
        &[ADDRESS, COMPARE, INTERPRETATION],
    )?;
    let comparison = comparison_from(map)?;
    let interpretation = artifact_interpretation_of(map)?;
    let link = EntryName::new(text(map, "link")?).map_err(RecordProblem::BadName)?;
    let state = text(map, "state")?;
    let address = opaque_of(map, ADDRESS, ContentAddress::from_validated)?;
    let seen = match (ArtifactSeenState::parse(state), entry(map, "hash")?) {
        (Some(ArtifactSeenState::Present), _) => PinnedArtifact::Present {
            hash: text(map, "hash")?
                .parse::<ContentHash>()
                .map(ArtifactHash::restore)
                .map_err(|e| bad("hash", e))?,
            address,
        },
        (Some(ArtifactSeenState::Absent), Canon::Null) if address.is_none() => {
            PinnedArtifact::Absent
        }
        (Some(ArtifactSeenState::Absent), Canon::Null) => {
            return Err(RecordProblem::KeyNotAllowed {
                key: ADDRESS.to_owned(),
                why: "an absent artifact has no address",
            });
        }
        (Some(ArtifactSeenState::Absent), _) => return Err(wrong("hash", "null")),
        (None, _) => {
            return Err(RecordProblem::UnknownArtifactState {
                found: state.to_owned(),
            });
        }
    };
    Ok(ArtifactPin {
        link,
        artifact,
        seen,
        comparison,
        form,
        interpretation,
    })
}

fn seen_canon(seen: &Seen) -> Canon {
    let (state, hash) = match seen {
        Seen::At(hash) => (SeenState::At, Canon::str(hash.to_string())),
        Seen::Not(FailureTag::Invalid) => (SeenState::Invalid, Canon::Null),
        Seen::Not(FailureTag::Gone) => (SeenState::Gone, Canon::Null),
        Seen::Not(FailureTag::Unknown) => (SeenState::Unknown, Canon::Null),
    };
    Canon::map([("state", Canon::str(state.as_str())), ("hash", hash)])
}

fn seen_from(map: &CanonMap) -> Result<Seen, RecordProblem> {
    exact(map, &["state", "hash"])?;
    let state = text(map, "state")?;
    match (SeenState::parse(state), entry(map, "hash")?) {
        (Some(SeenState::At), _) => doc_hash(map, "hash").map(Seen::At),
        (Some(SeenState::Invalid), Canon::Null) => Ok(Seen::Not(FailureTag::Invalid)),
        (Some(SeenState::Gone), Canon::Null) => Ok(Seen::Not(FailureTag::Gone)),
        (Some(SeenState::Unknown), Canon::Null) => Ok(Seen::Not(FailureTag::Unknown)),
        (Some(_), _) => Err(wrong("hash", "null")),
        (None, _) => Err(RecordProblem::UnknownSeen {
            found: state.to_owned(),
        }),
    }
}

/// The keys every decision has, besides the ones its verb adds.
const DECISION_KEYS: [&str; 8] = [
    "v", "kind", "id", "subject", "verb", "actor", "at", "reason",
];

/// The keys a revocation has, and no more.
const REVOCATION_KEYS: [&str; 7] = ["v", "kind", "id", "targets", "actor", "at", "reason"];

/// The keys a declaration of the same meaning has, and no more.
const SAME_MEANING_KEYS: [&str; 9] = [
    "v", "kind", "id", "subject", "from", "to", "actor", "at", "reason",
];

/// The keys a declaration of a move has, and no more.
const MOVED_KEYS: [&str; 9] = [
    "v", "kind", "id", "space", "from", "to", "actor", "at", "reason",
];

/// The keys an exemption has, and no more.
const EXEMPT_KEYS: [&str; 9] = [
    "v", "kind", "id", "subject", "book", "link", "actor", "at", "reason",
];

/// The keys a declaration of a reinterpretation has, and no more.
const REINTERPRETED_KEYS: [&str; 8] = [
    "v", "kind", "id", "approval", "pins", "actor", "at", "reason",
];

/// The keys a record of the hashes of a reinterpretation has, and no more.
const REINTERPRETED_HASHES_KEYS: [&str; 9] = [
    "v",
    "kind",
    "id",
    "declaration",
    "approval",
    "pins",
    "actor",
    "at",
    "reason",
];

impl Record {
    /// The canonical form of the record: the one thing an adapter turns into a wire
    /// format.
    pub fn to_canon(&self) -> Canon {
        match self {
            Self::Decision(d) => decision_canon(d),
            Self::Revocation(r) => revocation_canon(r),
            Self::SameMeaning(s) => same_meaning_canon(s),
            Self::Moved(m) => moved_canon(m),
            Self::Exempt(e) => exempt_canon(e),
            Self::Reinterpreted(r) => reinterpreted_canon(r),
            Self::ReinterpretedHashes(h) => reinterpreted_hashes_canon(h),
        }
    }

    /// The record a canonical form is the form of: the one reader of a record.
    ///
    /// Refuses a form that is not a map, a version it does not know, a key too many
    /// or too few for the kind (and the verb) of the record, a verb it does not
    /// know, an identifier that is not a UUID v7, and a decision that
    /// `Decision::assemble` refuses, and tells whether what it refuses was written by
    /// a newer whyshelf or is broken ([`RecordForm`]). The hashes it reads are
    /// restored with `DocHash::restore`, the one place a hash is made from a record.
    pub fn from_canon(canon: &Canon) -> Result<Self, RecordForm> {
        Self::read(canon).map_err(RecordForm::of)
    }

    fn read(canon: &Canon) -> Result<Self, RecordProblem> {
        let Canon::Map(map) = canon else {
            return Err(RecordProblem::NotAMap);
        };
        match int(map, "v")? {
            VERSION => {}
            found => return Err(RecordProblem::UnknownVersion { found }),
        }
        let kind = text(map, "kind")?;
        match RecordKind::parse(kind) {
            Some(RecordKind::Decision) => decision_from(map).map(Self::Decision),
            Some(RecordKind::Revocation) => revocation_from(map).map(Self::Revocation),
            Some(RecordKind::SameMeaning) => same_meaning_from(map).map(Self::SameMeaning),
            Some(RecordKind::Moved) => moved_from(map).map(Self::Moved),
            Some(RecordKind::Exempt) => exempt_from(map).map(Self::Exempt),
            Some(RecordKind::Reinterpreted) => reinterpreted_from(map).map(Self::Reinterpreted),
            Some(RecordKind::ReinterpretedHashes) => {
                reinterpreted_hashes_from(map).map(Self::ReinterpretedHashes)
            }
            None => Err(RecordProblem::UnknownKind {
                found: kind.to_owned(),
            }),
        }
    }

    /// The hash of the canonical form.
    pub fn hash(&self) -> RecordHash {
        RecordHash(ContentHash::of(HashKind::ShelfJudgement, &self.to_canon()))
    }
}

fn revocation_canon(r: &Revocation) -> Canon {
    let mut entries: Vec<(&str, Canon)> = vec![
        ("v", Canon::Int(VERSION)),
        ("kind", Canon::str(RecordKind::Revocation.as_str())),
        ("id", Canon::str(r.id.to_string())),
        (
            "targets",
            Canon::list(r.targets.iter().map(|t| Canon::str(t.to_string()))),
        ),
        ("at", Canon::Int(r.at.millis())),
        ("reason", Canon::str(r.reason.as_str())),
    ];
    push_attribution(&mut entries, &r.by);
    Canon::map(entries)
}

fn decision_canon(d: &Decision) -> Canon {
    let mut entries: Vec<(&str, Canon)> = vec![
        ("v", Canon::Int(VERSION)),
        ("kind", Canon::str(RecordKind::Decision.as_str())),
        ("verb", Canon::str(Verb::of(d.verb()).as_str())),
        ("id", Canon::str(d.id().to_string())),
        ("subject", Canon::str(d.subject().to_string())),
        ("at", Canon::Int(d.at().millis())),
        (
            "reason",
            d.reason().map_or(Canon::Null, |r| Canon::str(r.as_str())),
        ),
    ];
    push_attribution(&mut entries, d.attribution());
    match d.verb() {
        DecisionVerb::Approve {
            seen,
            interpretation,
            frame,
            artifacts,
            expires,
            seen_address,
            revision,
        } => {
            entries.push(("seen", Canon::str(seen.to_string())));
            if !interpretation.is_first() {
                entries.push((INTERPRETATION, version_canon(*interpretation)));
            }
            entries.push(("frame", Canon::list(frame.iter().map(pin_canon))));
            entries.push((
                "expires",
                expires.map_or(Canon::Null, |e| Canon::Int(e.millis())),
            ));
            if !artifacts.is_empty() {
                entries.push((
                    ARTIFACTS,
                    Canon::list(artifacts.iter().map(artifact_pin_canon)),
                ));
            }
            push_opaque(
                &mut entries,
                SEEN_ADDRESS,
                seen_address.as_ref().map(ContentAddress::as_str),
            );
            push_opaque(
                &mut entries,
                REVISION,
                revision.as_ref().map(Revision::as_str),
            );
        }
        DecisionVerb::Deny { seen } | DecisionVerb::Deprecate { seen } => {
            entries.push(("seen", Canon::str(seen.to_string())));
        }
        DecisionVerb::Retire { seen } => entries.push(("seen", seen_canon(seen))),
    }
    push_opaque(&mut entries, BOOK, d.book().map(BookName::as_str));
    Canon::map(entries)
}

/// The fields every kind of record has in the same way, read in this order.
struct Common<R> {
    id: JudgementId,
    by: Attribution,
    at: JudgedAt,
    reason: R,
}

/// The `id`, `actor`, `ran_by` and `at` of a record, and its `reason` as `reason`
/// reads it (a decision may have none, a revocation must give one). The one reader of
/// an [`Attribution`]: a `ran_by` that is the actor is refused, as the writer never
/// writes it.
fn read_common<R>(
    map: &CanonMap,
    reason: impl FnOnce(&CanonMap) -> Result<R, RecordProblem>,
) -> Result<Common<R>, RecordProblem> {
    let id = judgement_id_of(text(map, "id")?, "id")?;
    let actor = Actor::new(text(map, "actor")?).map_err(|e| bad("actor", e))?;
    let by = match map.get(RAN_BY) {
        None => Attribution::one(actor),
        Some(Canon::Str(name)) => {
            let ran_by = Actor::new(name).map_err(|e| bad(RAN_BY, e))?;
            Attribution::ran_for(actor, ran_by).map_err(|SameName(name)| {
                RecordProblem::RanByIsActor {
                    name: name.to_string(),
                }
            })?
        }
        Some(_) => return Err(wrong(RAN_BY, "a text")),
    };
    Ok(Common {
        id,
        by,
        at: JudgedAt::new(int(map, "at")?),
        reason: reason(map)?,
    })
}

/// The `reason` of a decision: a text, or null for none.
fn optional_reason(map: &CanonMap) -> Result<Option<NonBlank>, RecordProblem> {
    match entry(map, "reason")? {
        Canon::Null => Ok(None),
        Canon::Str(s) => NonBlank::new(s.as_str())
            .map(Some)
            .map_err(|e| bad("reason", e)),
        _ => Err(wrong("reason", "a text or null")),
    }
}

/// The `reason` of a revocation: a text, always.
fn required_reason(map: &CanonMap) -> Result<NonBlank, RecordProblem> {
    NonBlank::new(text(map, "reason")?).map_err(|e| bad("reason", e))
}

fn decision_from(map: &CanonMap) -> Result<Decision, RecordProblem> {
    let verb_name = text(map, "verb")?;
    let Some(verb) = Verb::parse(verb_name) else {
        return Err(RecordProblem::UnknownVerb {
            found: verb_name.to_owned(),
        });
    };
    let (extra, own): (&[&str], &[&str]) = match verb {
        Verb::Approve => (
            &["seen", "frame", "expires"],
            &[ARTIFACTS, SEEN_ADDRESS, REVISION, BOOK, INTERPRETATION],
        ),
        Verb::Deny | Verb::Deprecate | Verb::Retire => (&["seen"], &[BOOK]),
    };
    let keys: Vec<&str> = DECISION_KEYS.iter().chain(extra).copied().collect();
    exact_with(map, &keys, &with_attribution(own))?;

    let Common { id, by, at, reason } = read_common(map, optional_reason)?;
    let subject = doc_id(map, "subject")?;
    let verb = match verb {
        Verb::Approve => {
            let frame = items(map, "frame")?
                .iter()
                .map(pin_from)
                .collect::<Result<BTreeSet<_>, _>>()?;
            let expires = match entry(map, "expires")? {
                Canon::Null => None,
                Canon::Int(n) => Some(JudgedAt::new(*n)),
                _ => return Err(wrong("expires", "a whole number or null")),
            };
            let artifacts = match map.get(ARTIFACTS) {
                None => BTreeSet::new(),
                Some(_) => items(map, ARTIFACTS)?
                    .iter()
                    .map(artifact_pin_from)
                    .collect::<Result<BTreeSet<_>, _>>()?,
            };
            DecisionVerb::Approve {
                seen: doc_hash(map, "seen")?,
                interpretation: doc_interpretation_of(map)?,
                frame,
                artifacts,
                expires,
                seen_address: opaque_of(map, SEEN_ADDRESS, ContentAddress::from_validated)?,
                revision: opaque_of(map, REVISION, Revision::from_validated)?,
            }
        }
        Verb::Deny => DecisionVerb::Deny {
            seen: doc_hash(map, "seen")?,
        },
        Verb::Deprecate => DecisionVerb::Deprecate {
            seen: doc_hash(map, "seen")?,
        },
        Verb::Retire => DecisionVerb::Retire {
            seen: seen_from(submap(map, "seen")?)?,
        },
    };
    Decision::assemble(id, subject, verb, by, at, reason, book_of(map)?)
        .map_err(RecordProblem::Invariant)
}

fn revocation_from(map: &CanonMap) -> Result<Revocation, RecordProblem> {
    exact_with(map, &REVOCATION_KEYS, &ATTRIBUTION_OPTIONAL)?;
    let Common { id, by, at, reason } = read_common(map, required_reason)?;
    let targets = items(map, "targets")?
        .iter()
        .map(|c| match c {
            Canon::Str(s) => judgement_id_of(s, "targets"),
            _ => Err(wrong("targets", "a list of texts")),
        })
        .collect::<Result<BTreeSet<_>, _>>()?;
    let targets = NonEmptySet::from_set(targets).map_err(|_| RecordProblem::EmptyTargets)?;
    Ok(Revocation::new(id, targets, by, at, reason))
}

fn same_meaning_canon(s: &SameMeaning) -> Canon {
    let (subject, from, to) = match &s.of {
        SameMeaningOf::Doc { id, from, to } => (
            Canon::map([
                ("kind", Canon::str(SubjectKind::Doc.as_str())),
                ("id", Canon::str(id.to_string())),
            ]),
            Canon::list(from.iter().map(|h| Canon::str(h.to_string()))),
            Canon::str(to.to_string()),
        ),
        SameMeaningOf::Artifact { artifact, from, to } => {
            let mut subject = vec![("kind", Canon::str(SubjectKind::Artifact.as_str()))];
            push_artifact(&mut subject, artifact, s.form);
            (
                Canon::map(subject),
                Canon::list(from.iter().map(|h| Canon::str(h.to_string()))),
                Canon::str(to.to_string()),
            )
        }
    };
    let mut entries = vec![
        ("v", Canon::Int(VERSION)),
        ("kind", Canon::str(RecordKind::SameMeaning.as_str())),
        ("id", Canon::str(s.id.to_string())),
        ("subject", subject),
        ("from", from),
        ("to", to),
        ("at", Canon::Int(s.at.millis())),
        ("reason", Canon::str(s.reason.as_str())),
    ];
    push_attribution(&mut entries, &s.by);
    push_opaque(&mut entries, BOOK, s.book.as_ref().map(BookName::as_str));
    Canon::map(entries)
}

/// The hashes of `from`: a list of one or more texts, each read by `read`.
fn hashes_of<H: Ord>(
    map: &CanonMap,
    read: impl Fn(&str) -> Result<H, RecordProblem>,
) -> Result<NonEmptySet<H>, RecordProblem> {
    let hashes = items(map, "from")?
        .iter()
        .map(|c| match c {
            Canon::Str(s) => read(s),
            _ => Err(wrong("from", "a list of texts")),
        })
        .collect::<Result<BTreeSet<_>, _>>()?;
    NonEmptySet::from_set(hashes).map_err(|_| RecordProblem::EmptyFrom)
}

fn artifact_hash_of(raw: &str, key: &str) -> Result<ArtifactHash, RecordProblem> {
    raw.parse::<ContentHash>()
        .map(ArtifactHash::restore)
        .map_err(|e| bad(key, e))
}

fn same_meaning_from(map: &CanonMap) -> Result<SameMeaning, RecordProblem> {
    exact_with(map, &SAME_MEANING_KEYS, &with_attribution(&[BOOK]))?;
    let book = book_of(map)?;
    let Common { id, by, at, reason } = read_common(map, required_reason)?;
    let subject = submap(map, "subject")?;
    let kind = text(subject, "kind")?;
    let (of, form) = match SubjectKind::parse(kind) {
        Some(SubjectKind::Doc) => {
            exact(subject, &["kind", "id"])?;
            let of = SameMeaningOf::Doc {
                id: doc_id(subject, "id")?,
                from: hashes_of(map, |s| {
                    s.parse::<ContentHash>()
                        .map(DocHash::restore)
                        .map_err(|e| bad("from", e))
                })?,
                to: doc_hash(map, "to")?,
            };
            (of, NameForm::Spaced)
        }
        Some(SubjectKind::Artifact) => {
            // An artifact is of no book, so a declaration about one names none.
            if book.is_some() {
                return Err(RecordProblem::KeyNotAllowed {
                    key: BOOK.to_owned(),
                    why: "an artifact is of no book",
                });
            }
            let (artifact, form) = artifact_of(subject, &["kind"], &[])?;
            let of = SameMeaningOf::Artifact {
                artifact,
                from: hashes_of(map, |s| artifact_hash_of(s, "from"))?,
                to: artifact_hash_of(text(map, "to")?, "to")?,
            };
            (of, form)
        }
        None => {
            return Err(RecordProblem::UnknownSubjectKind {
                found: kind.to_owned(),
            });
        }
    };
    let mut declared =
        SameMeaning::new(id, of, by, at, reason).map_err(RecordProblem::SameMeaning)?;
    declared.form = form;
    declared.book = book;
    Ok(declared)
}

fn moved_canon(m: &Moved) -> Canon {
    let mut entries = vec![
        ("v", Canon::Int(VERSION)),
        ("kind", Canon::str(RecordKind::Moved.as_str())),
        ("id", Canon::str(m.id.to_string())),
        ("space", Canon::str(m.of.space().as_str())),
        ("from", Canon::str(m.of.from_name().as_str())),
        ("to", Canon::str(m.of.to_name().as_str())),
        ("at", Canon::Int(m.at.millis())),
        ("reason", Canon::str(m.reason.as_str())),
    ];
    push_attribution(&mut entries, &m.by);
    Canon::map(entries)
}

fn moved_from(map: &CanonMap) -> Result<Moved, RecordProblem> {
    exact_with(map, &MOVED_KEYS, &ATTRIBUTION_OPTIONAL)?;
    let Common { id, by, at, reason } = read_common(map, required_reason)?;
    let space = Space::new(text(map, "space")?).map_err(RecordProblem::BadSpace)?;
    let name_of =
        |key: &str| ArtifactName::new(text(map, key)?).map_err(RecordProblem::BadArtifactName);
    let of = MovedOf::new(space, name_of("from")?, name_of("to")?).map_err(RecordProblem::Moved)?;
    Ok(Moved::new(id, of, by, at, reason))
}

/// The subject of an exemption: a document is its identity as a text, as it always
/// was written; an artifact is a map of its space and its name, written as the
/// artifact of a pin is.
fn exempt_subject_canon(of: &ExemptOf) -> Canon {
    match of.subject() {
        ExemptSubject::Doc(id) => Canon::str(id.to_string()),
        ExemptSubject::Artifact(artifact) => {
            let mut subject = Vec::new();
            push_artifact(&mut subject, artifact, NameForm::Spaced);
            Canon::map(subject)
        }
    }
}

/// The subject of an exemption read back: a text is a document, a map is an artifact
/// in its `space` and `name`. The old form of an artifact (a `path` and no `space`)
/// is none: an exemption of an artifact is newer than the spaces.
fn exempt_subject_from(map: &CanonMap) -> Result<ExemptSubject, RecordProblem> {
    match entry(map, "subject")? {
        Canon::Str(_) => Ok(ExemptSubject::Doc(doc_id(map, "subject")?)),
        Canon::Map(subject) => match artifact_of(subject, &[], &[])? {
            (artifact, NameForm::Spaced) => Ok(ExemptSubject::Artifact(artifact)),
            (_, NameForm::PathOnly) => Err(wrong("subject", "a map of a space and a name")),
        },
        _ => Err(wrong("subject", "a text or a map")),
    }
}

fn exempt_canon(e: &Exempt) -> Canon {
    let mut entries = vec![
        ("v", Canon::Int(VERSION)),
        ("kind", Canon::str(RecordKind::Exempt.as_str())),
        ("id", Canon::str(e.id.to_string())),
        ("subject", exempt_subject_canon(&e.of)),
        ("book", Canon::str(e.of.book().as_str())),
        ("link", Canon::str(e.of.link().as_str())),
        ("at", Canon::Int(e.at.millis())),
        ("reason", Canon::str(e.reason.as_str())),
    ];
    push_attribution(&mut entries, &e.by);
    Canon::map(entries)
}

fn exempt_from(map: &CanonMap) -> Result<Exempt, RecordProblem> {
    exact_with(map, &EXEMPT_KEYS, &ATTRIBUTION_OPTIONAL)?;
    let Common { id, by, at, reason } = read_common(map, required_reason)?;
    let book = BookName::new(text(map, "book")?).map_err(RecordProblem::BadName)?;
    let link = EntryName::new(text(map, "link")?).map_err(RecordProblem::BadName)?;
    let of = match exempt_subject_from(map)? {
        ExemptSubject::Doc(doc) => ExemptOf::new(doc, book, link),
        ExemptSubject::Artifact(artifact) => ExemptOf::of_artifact(artifact, book, link),
    };
    Ok(Exempt::new(id, of, by, at, reason))
}

/// One pin a declaration of a reinterpretation raises: its `kind`, what names it (as
/// the approval's record wrote it), and the versions `from` and `to`, each written in
/// full.
fn pin_reinterpretation_canon(pin: &PinReinterpretation) -> Canon {
    let mut entries: Vec<(&str, Canon)> = Vec::new();
    match pin {
        PinReinterpretation::Own { from, to } => {
            entries.push(("kind", Canon::str(PinKind::Own.as_str())));
            entries.push(("from", version_canon(*from)));
            entries.push(("to", version_canon(*to)));
        }
        PinReinterpretation::Upstream {
            link,
            target,
            from,
            to,
        } => {
            entries.push(("kind", Canon::str(PinKind::Upstream.as_str())));
            entries.push(("link", Canon::str(link.as_str())));
            entries.push(("target", Canon::str(target.to_string())));
            entries.push(("from", version_canon(*from)));
            entries.push(("to", version_canon(*to)));
        }
        PinReinterpretation::Artifact {
            link,
            artifact,
            form,
            from,
            to,
        } => {
            entries.push(("kind", Canon::str(PinKind::Artifact.as_str())));
            entries.push(("link", Canon::str(link.as_str())));
            push_artifact(&mut entries, artifact, *form);
            entries.push(("from", artifact_versions_canon(*from)));
            entries.push(("to", artifact_versions_canon(*to)));
        }
    }
    Canon::map(entries)
}

fn pin_reinterpretation_from(canon: &Canon) -> Result<PinReinterpretation, RecordProblem> {
    let Canon::Map(map) = canon else {
        return Err(wrong("pins", "a list of maps"));
    };
    let kind = text(map, "kind")?;
    match PinKind::parse(kind) {
        Some(PinKind::Own) => {
            exact(map, &["kind", "from", "to"])?;
            Ok(PinReinterpretation::Own {
                from: version_of(entry(map, "from")?, "from")?,
                to: version_of(entry(map, "to")?, "to")?,
            })
        }
        Some(PinKind::Upstream) => {
            exact(map, &["kind", "link", "target", "from", "to"])?;
            Ok(PinReinterpretation::Upstream {
                link: EntryName::new(text(map, "link")?).map_err(RecordProblem::BadName)?,
                target: doc_id(map, "target")?,
                from: version_of(entry(map, "from")?, "from")?,
                to: version_of(entry(map, "to")?, "to")?,
            })
        }
        Some(PinKind::Artifact) => {
            let (artifact, form) = artifact_of(map, &["kind", "link", "from", "to"], &[])?;
            Ok(PinReinterpretation::Artifact {
                link: EntryName::new(text(map, "link")?).map_err(RecordProblem::BadName)?,
                artifact,
                form,
                from: artifact_versions_of(entry(map, "from")?, "from")?,
                to: artifact_versions_of(entry(map, "to")?, "to")?,
            })
        }
        None => Err(RecordProblem::UnknownPinKind {
            found: kind.to_owned(),
        }),
    }
}

fn reinterpreted_canon(r: &Reinterpreted) -> Canon {
    let mut entries = vec![
        ("v", Canon::Int(VERSION)),
        ("kind", Canon::str(RecordKind::Reinterpreted.as_str())),
        ("id", Canon::str(r.id.to_string())),
        ("approval", Canon::str(r.approval.to_string())),
        (
            "pins",
            Canon::list(r.pins.iter().map(pin_reinterpretation_canon)),
        ),
        ("at", Canon::Int(r.at.millis())),
        ("reason", Canon::str(r.reason.as_str())),
    ];
    push_attribution(&mut entries, &r.by);
    Canon::map(entries)
}

fn reinterpreted_from(map: &CanonMap) -> Result<Reinterpreted, RecordProblem> {
    exact_with(map, &REINTERPRETED_KEYS, &ATTRIBUTION_OPTIONAL)?;
    let Common { id, by, at, reason } = read_common(map, required_reason)?;
    let approval = judgement_id_of(text(map, "approval")?, "approval")?;
    let pins = items(map, "pins")?
        .iter()
        .map(pin_reinterpretation_from)
        .collect::<Result<Vec<_>, _>>()?;
    let pins =
        NonEmptyVec::from_vec(pins).map_err(|_| wrong("pins", "a list of one pin or more"))?;
    Reinterpreted::new(id, approval, pins, by, at, reason).map_err(RecordProblem::Reinterpreted)
}

/// One entry of a record of the hashes of a reinterpretation: the pin, by its link and
/// its artifact (as the approval's record wrote it), and `as`: `pinned` alone, or `now`
/// with the `hash` (and the `address`, when there is one) under the version raised to.
fn raised_entry_canon(entry: &RaisedEntry) -> Canon {
    let mut entries: Vec<(&str, Canon)> = vec![("link", Canon::str(entry.link.as_str()))];
    push_artifact(&mut entries, &entry.artifact, entry.form);
    match &entry.hash {
        RaisedHash::Pinned => entries.push(("as", Canon::str(RaisedAs::Pinned.as_str()))),
        RaisedHash::Now { hash, address } => {
            entries.push(("as", Canon::str(RaisedAs::Now.as_str())));
            entries.push(("hash", Canon::str(hash.to_string())));
            push_opaque(
                &mut entries,
                ADDRESS,
                address.as_ref().map(ContentAddress::as_str),
            );
        }
    }
    Canon::map(entries)
}

fn raised_entry_from(canon: &Canon) -> Result<RaisedEntry, RecordProblem> {
    let Canon::Map(map) = canon else {
        return Err(wrong("pins", "a list of maps"));
    };
    let (artifact, form) = artifact_of(map, &["link", "as"], &["hash", ADDRESS])?;
    let link = EntryName::new(text(map, "link")?).map_err(RecordProblem::BadName)?;
    let said = text(map, "as")?;
    let hash = match RaisedAs::parse(said) {
        Some(RaisedAs::Pinned) => {
            for key in ["hash", ADDRESS] {
                if map.contains_key(key) {
                    return Err(RecordProblem::KeyNotAllowed {
                        key: key.to_owned(),
                        why: "the hash of a pin that is the one pinned is not written again",
                    });
                }
            }
            RaisedHash::Pinned
        }
        Some(RaisedAs::Now) => RaisedHash::Now {
            hash: artifact_hash_of(text(map, "hash")?, "hash")?,
            address: opaque_of(map, ADDRESS, ContentAddress::from_validated)?,
        },
        None => {
            return Err(RecordProblem::UnknownRaisedAs {
                found: said.to_owned(),
            });
        }
    };
    Ok(RaisedEntry {
        link,
        artifact,
        form,
        hash,
    })
}

fn reinterpreted_hashes_canon(h: &ReinterpretedHashes) -> Canon {
    let mut entries = vec![
        ("v", Canon::Int(VERSION)),
        ("kind", Canon::str(RecordKind::ReinterpretedHashes.as_str())),
        ("id", Canon::str(h.id.to_string())),
        ("declaration", Canon::str(h.declaration.to_string())),
        ("approval", Canon::str(h.approval.to_string())),
        ("pins", Canon::list(h.pins.iter().map(raised_entry_canon))),
        ("at", Canon::Int(h.at.millis())),
        ("reason", Canon::str(h.reason.as_str())),
    ];
    push_attribution(&mut entries, &h.by);
    Canon::map(entries)
}

fn reinterpreted_hashes_from(map: &CanonMap) -> Result<ReinterpretedHashes, RecordProblem> {
    exact_with(map, &REINTERPRETED_HASHES_KEYS, &ATTRIBUTION_OPTIONAL)?;
    let Common { id, by, at, reason } = read_common(map, required_reason)?;
    let declaration = judgement_id_of(text(map, "declaration")?, "declaration")?;
    let approval = judgement_id_of(text(map, "approval")?, "approval")?;
    let pins = items(map, "pins")?
        .iter()
        .map(raised_entry_from)
        .collect::<Result<Vec<_>, _>>()?;
    let pins =
        NonEmptyVec::from_vec(pins).map_err(|_| wrong("pins", "a list of one entry or more"))?;
    Ok(ReinterpretedHashes {
        id,
        declaration,
        approval,
        pins,
        by,
        at,
        reason,
    })
}
