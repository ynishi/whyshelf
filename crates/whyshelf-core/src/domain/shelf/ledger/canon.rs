//! The canonical form of a record, its two ends ([`Record::to_canon`] and
//! [`Record::from_canon`]) and why a form is no record ([`RecordProblem`]): the one
//! version, the keys each kind of record has and the words of the form, for every
//! kind of record at once.
//!
//! The keys are named once, in tables both ends use. Each key is a `KeySpec`: its name,
//! whether its form needs it, and the `Kind` of value it holds, which reads a value of
//! it. Each map of a record has a `Form`, the keys of all the forms the map can take at
//! once, and a map is checked against it whole before its values are read, in one fixed
//! order that decides which problem is told first. A key the form holds that one value
//! of what tells its forms apart does not allow is refused, with the reason, by the
//! `Narrowed` of that value. The writer puts every key through its spec, and a
//! canonical map is ordered by key, so the order it puts them in does not reach the
//! bytes.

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

/// The entries of a map of a canonical form, as a writer puts them.
type Entries = Vec<(&'static str, Canon)>;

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

/// Whether a form needs a key or may leave it out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Presence {
    /// Every map of the form has the key.
    Required,
    /// A map of the form may leave the key out: the keys added after the first version
    /// of a record are optional, so a record written before them reads back as it was
    /// (rule A5), as `ran_by` is.
    Optional,
}

/// A kind of value a key of a record holds, and how a value of it is read: one impl for
/// each kind, each with the one text a value of another type is told with.
trait Kind {
    /// What a value of the kind is read as.
    type Out<'a>;

    /// The value under `key` read as a value of this kind.
    fn read<'a>(&self, key: &str, value: &'a Canon) -> Result<Self::Out<'a>, RecordProblem>;
}

/// A text.
struct Text;

impl Kind for Text {
    type Out<'a> = &'a str;

    fn read<'a>(&self, key: &str, value: &'a Canon) -> Result<Self::Out<'a>, RecordProblem> {
        match value {
            Canon::Str(text) => Ok(text.as_str()),
            _ => Err(wrong(key, "a text")),
        }
    }
}

/// A whole number.
struct WholeNumber;

impl Kind for WholeNumber {
    type Out<'a> = i64;

    fn read<'a>(&self, key: &str, value: &'a Canon) -> Result<Self::Out<'a>, RecordProblem> {
        match value {
            Canon::Int(n) => Ok(*n),
            _ => Err(wrong(key, "a whole number")),
        }
    }
}

/// A list.
struct List;

impl Kind for List {
    type Out<'a> = &'a [Canon];

    fn read<'a>(&self, key: &str, value: &'a Canon) -> Result<Self::Out<'a>, RecordProblem> {
        match value {
            Canon::List(items) => Ok(items.as_slice()),
            _ => Err(wrong(key, "a list")),
        }
    }
}

/// A map, read by a form of its own.
struct Map;

impl Kind for Map {
    type Out<'a> = &'a CanonMap;

    fn read<'a>(&self, key: &str, value: &'a Canon) -> Result<Self::Out<'a>, RecordProblem> {
        match value {
            Canon::Map(map) => Ok(map),
            _ => Err(wrong(key, "a map")),
        }
    }
}

/// A text, or null for none.
struct TextOrNull;

impl Kind for TextOrNull {
    type Out<'a> = Option<&'a str>;

    fn read<'a>(&self, key: &str, value: &'a Canon) -> Result<Self::Out<'a>, RecordProblem> {
        match value {
            Canon::Null => Ok(None),
            Canon::Str(text) => Ok(Some(text.as_str())),
            _ => Err(wrong(key, "a text or null")),
        }
    }
}

/// A whole number, or null for none.
struct WholeNumberOrNull;

impl Kind for WholeNumberOrNull {
    type Out<'a> = Option<i64>;

    fn read<'a>(&self, key: &str, value: &'a Canon) -> Result<Self::Out<'a>, RecordProblem> {
        match value {
            Canon::Null => Ok(None),
            Canon::Int(n) => Ok(Some(*n)),
            _ => Err(wrong(key, "a whole number or null")),
        }
    }
}

/// A text or a map.
struct TextOrMap;

/// A value read as a text or a map.
enum TextOrMapValue<'a> {
    Text(&'a str),
    Map(&'a CanonMap),
}

impl Kind for TextOrMap {
    type Out<'a> = TextOrMapValue<'a>;

    fn read<'a>(&self, key: &str, value: &'a Canon) -> Result<Self::Out<'a>, RecordProblem> {
        match value {
            Canon::Str(text) => Ok(TextOrMapValue::Text(text.as_str())),
            Canon::Map(map) => Ok(TextOrMapValue::Map(map)),
            _ => Err(wrong(key, "a text or a map")),
        }
    }
}

/// A version of the interpretation: a whole number, 1 and above.
struct Version;

impl Kind for Version {
    type Out<'a> = InterpretationVersion;

    fn read<'a>(&self, key: &str, value: &'a Canon) -> Result<Self::Out<'a>, RecordProblem> {
        let Canon::Int(n) = value else {
            return Err(wrong(key, "a whole number"));
        };
        u32::try_from(*n)
            .ok()
            .and_then(InterpretationVersion::new)
            .ok_or_else(|| RecordProblem::BadInterpretation {
                key: key.to_owned(),
            })
    }
}

/// The two versions of an artifact pin, as a map of `space` and `comparison`.
struct Versions;

impl Kind for Versions {
    type Out<'a> = ArtifactInterpretation;

    fn read<'a>(&self, key: &str, value: &'a Canon) -> Result<Self::Out<'a>, RecordProblem> {
        let Canon::Map(map) = value else {
            return Err(wrong(key, "a map of a space and a comparison"));
        };
        VERSIONS.exact(map)?;
        Ok(ArtifactInterpretation {
            space: SPACE_VERSION.read(map)?,
            comparison: COMPARISON_VERSION.read(map)?,
        })
    }
}

/// Any value, as it is: what it may be is told by another key of its map.
struct Value;

impl Kind for Value {
    type Out<'a> = &'a Canon;

    fn read<'a>(&self, _key: &str, value: &'a Canon) -> Result<Self::Out<'a>, RecordProblem> {
        Ok(value)
    }
}

/// A key of a record: its name, whether its form needs it, and the kind of value it
/// holds. The one place the name is written: the writer puts the key and the reader
/// reads it from here.
struct KeySpec<K: Kind> {
    name: &'static str,
    presence: Presence,
    kind: K,
}

impl<K: Kind> KeySpec<K> {
    /// A key every map of its form has.
    const fn required(name: &'static str, kind: K) -> Self {
        Self {
            name,
            presence: Presence::Required,
            kind,
        }
    }

    /// A key a map of its form may leave out.
    const fn optional(name: &'static str, kind: K) -> Self {
        Self {
            name,
            presence: Presence::Optional,
            kind,
        }
    }

    /// The value under the key, read as its kind: missing when the key is not there.
    fn read<'a>(&self, map: &'a CanonMap) -> Result<K::Out<'a>, RecordProblem> {
        self.kind.read(self.name, entry(map, self.name)?)
    }

    /// The value under the key, read as its kind, or none when the key is not there.
    fn read_optional<'a>(&self, map: &'a CanonMap) -> Result<Option<K::Out<'a>>, RecordProblem> {
        map.get(self.name)
            .map(|value| self.kind.read(self.name, value))
            .transpose()
    }

    /// Adds the key with `value` to the entries of a map a writer is making.
    fn put(&self, entries: &mut Entries, value: Canon) {
        entries.push((self.name, value));
    }
}

/// A key as a form holds it, whatever the kind of its value.
trait AnyKey {
    fn name(&self) -> &'static str;
    fn presence(&self) -> Presence;
}

impl<K: Kind> AnyKey for KeySpec<K> {
    fn name(&self) -> &'static str {
        self.name
    }

    fn presence(&self) -> Presence {
        self.presence
    }
}

/// The keys of one map of a record, closed: the keys of all the forms the map can take
/// at once, the set a map is checked against whole.
struct Form {
    /// The keys every map of the form has are in the order a missing one is told.
    keys: &'static [&'static dyn AnyKey],
}

impl Form {
    /// Whether the form holds a key of this name.
    fn holds(&self, name: &str) -> bool {
        self.keys.iter().any(|key| key.name() == name)
    }

    /// Checks that a map has every key the form needs, and no key beyond the form's: a
    /// key that is missing is told first, in the order of the keys, and then a key the
    /// form does not hold, in the order of the map.
    fn exact(&self, map: &CanonMap) -> Result<(), RecordProblem> {
        for key in self.keys {
            if key.presence() == Presence::Required && !map.contains_key(key.name()) {
                return Err(missing(key.name()));
            }
        }
        match map.keys().find(|name| !self.holds(name)) {
            Some(name) => Err(RecordProblem::UnknownKey { key: name.clone() }),
            None => Ok(()),
        }
    }
}

/// A key a form holds that one value of what tells its forms apart does not allow, and
/// why: the one place of the text a `KeyNotAllowed` tells.
struct NotAllowed {
    key: &'static str,
    why: &'static str,
}

/// The form a map takes for one value of what tells its forms apart, as the keys of its
/// `Form` that it does not allow. The map is checked against the whole `Form` first;
/// this refuses, after that, a key the value does not allow.
struct Narrowed {
    /// In the order they are looked for.
    not_allowed: &'static [NotAllowed],
}

impl Narrowed {
    /// The first key of `not_allowed`, in its order, that `map` holds, as
    /// `KeyNotAllowed` with its reason; when there is none, the map is of this form.
    fn refuse(&self, map: &CanonMap) -> Result<(), RecordProblem> {
        for refused in self.not_allowed {
            if map.contains_key(refused.key) {
                return Err(RecordProblem::KeyNotAllowed {
                    key: refused.key.to_owned(),
                    why: refused.why,
                });
            }
        }
        Ok(())
    }
}

/// The version of the canonical form a record is written in.
const V: KeySpec<WholeNumber> = KeySpec::required("v", WholeNumber);
/// The `kind` of a record, and of every map inside one that is told apart by its kind.
const KIND: KeySpec<Text> = KeySpec::required("kind", Text);
/// The identity of a record, and of the document a declaration of the same meaning is
/// about.
const ID: KeySpec<Text> = KeySpec::required("id", Text);
/// Who answers for a record.
const ACTOR: KeySpec<Text> = KeySpec::required("actor", Text);
/// The optional key of every kind of record that holds who ran the command, when it
/// was not the actor (left out otherwise, so a record of one name has the form, and
/// the hash, a record made before had).
const RAN_BY: KeySpec<Text> = KeySpec::optional("ran_by", Text);
/// When a record was made.
const AT: KeySpec<WholeNumber> = KeySpec::required("at", WholeNumber);
/// The reason of a record other than a decision: a text, always.
const REASON: KeySpec<Text> = KeySpec::required("reason", Text);
/// The reason of a decision: a text, or null for none.
const REASON_OR_NULL: KeySpec<TextOrNull> = KeySpec::required(REASON.name, TextOrNull);
/// The verb of a decision.
const VERB: KeySpec<Text> = KeySpec::required("verb", Text);
/// The document a decision is about.
const SUBJECT: KeySpec<Text> = KeySpec::required("subject", Text);
/// What a declaration of the same meaning is about: a document or an artifact.
const SUBJECT_MAP: KeySpec<Map> = KeySpec::required(SUBJECT.name, Map);
/// What an exemption is about: a document as its identity, or an artifact as a map.
const SUBJECT_TEXT_OR_MAP: KeySpec<TextOrMap> = KeySpec::required(SUBJECT.name, TextOrMap);
/// The hash of the document an approval, a denial or a deprecation saw.
const SEEN_HASH: KeySpec<Text> = KeySpec::required("seen", Text);
/// What a retirement saw.
const SEEN_MAP: KeySpec<Map> = KeySpec::required(SEEN_HASH.name, Map);
/// The pins of the frame of an approval.
const FRAME: KeySpec<List> = KeySpec::required("frame", List);
/// When an approval expires: a whole number, or null for never.
const EXPIRES: KeySpec<WholeNumberOrNull> = KeySpec::required("expires", WholeNumberOrNull);
/// The optional key of an approval that holds its pins of artifacts (left out when
/// there is none, so an approval that stands on no artifact has the first form).
const ARTIFACTS: KeySpec<List> = KeySpec::optional("artifacts", List);
/// The optional key of an approval that holds the [`ContentAddress`] of the approved
/// document's file.
const SEEN_ADDRESS: KeySpec<Text> = KeySpec::optional("seen_address", Text);
/// The optional key of an approval that holds its [`Revision`].
const REVISION: KeySpec<Text> = KeySpec::optional("revision", Text);
/// The book of an exemption, and of the key of a pinned document.
const BOOK: KeySpec<Text> = KeySpec::required("book", Text);
/// The optional key of a decision and of a declaration of the same meaning of a
/// document that holds the book its document was in when it was made, which who may
/// decide reads (left out when the shelf could not tell one, so a record without it
/// has the form, and the hash, a record made before had).
const BOOK_IF_KNOWN: KeySpec<Text> = KeySpec::optional(BOOK.name, Text);
/// The key of an approval that holds the version of the interpretation its hashes were
/// made under (left out when it is the first, so a record made before versions existed
/// has the form, and the hash, it had).
const INTERPRETATION: KeySpec<Version> = KeySpec::optional("interpretation", Version);
/// The same key of an artifact pin: the versions its hash was made under, left out when
/// both are the first.
const PIN_INTERPRETATION: KeySpec<Versions> = KeySpec::optional(INTERPRETATION.name, Versions);
/// The decisions a revocation revokes.
const TARGETS: KeySpec<List> = KeySpec::required("targets", List);
/// The name an artifact moved from.
const FROM: KeySpec<Text> = KeySpec::required("from", Text);
/// The earlier hashes a declaration of the same meaning names.
const FROM_LIST: KeySpec<List> = KeySpec::required(FROM.name, List);
/// The version a declaration of a reinterpretation raises a pin of a document from.
const FROM_VERSION: KeySpec<Version> = KeySpec::required(FROM.name, Version);
/// The versions a declaration of a reinterpretation raises a pin of an artifact from.
const FROM_VERSIONS: KeySpec<Versions> = KeySpec::required(FROM.name, Versions);
/// The name an artifact moved to, and the hash a declaration of the same meaning says
/// means the same.
const TO: KeySpec<Text> = KeySpec::required("to", Text);
/// The version a declaration of a reinterpretation raises a pin of a document to.
const TO_VERSION: KeySpec<Version> = KeySpec::required(TO.name, Version);
/// The versions a declaration of a reinterpretation raises a pin of an artifact to.
const TO_VERSIONS: KeySpec<Versions> = KeySpec::required(TO.name, Versions);
/// The space of an artifact in a record made now, and of a declaration of a move.
const SPACE: KeySpec<Text> = KeySpec::required("space", Text);
/// The name of an artifact in a record made now.
const NAME: KeySpec<Text> = KeySpec::required("name", Text);
/// The key that names an artifact in a record written before spaces existed.
const PATH: KeySpec<Text> = KeySpec::required("path", Text);
/// The version of the interpretation of the space of an artifact pin.
const SPACE_VERSION: KeySpec<Version> = KeySpec::required(SPACE.name, Version);
/// The version of the interpretation of the comparison of an artifact pin.
const COMPARISON_VERSION: KeySpec<Version> = KeySpec::required("comparison", Version);
/// The entry of a declaration that a pin names.
const LINK: KeySpec<Text> = KeySpec::required("link", Text);
/// The approval a declaration of a reinterpretation, or a record of its hashes, is of.
const APPROVAL: KeySpec<Text> = KeySpec::required("approval", Text);
/// The pins of a declaration of a reinterpretation, or the entries of a record of its
/// hashes.
const PINS: KeySpec<List> = KeySpec::required("pins", List);
/// The declaration of a reinterpretation a record of hashes is of.
const DECLARATION: KeySpec<Text> = KeySpec::required("declaration", Text);
/// The document a pin is of.
const TARGET: KeySpec<Text> = KeySpec::required("target", Text);
/// The key of the document a pin of a frame is of.
const KEY_MAP: KeySpec<Map> = KeySpec::required("key", Map);
/// The form of the key of a pinned document.
const FORM_MAP: KeySpec<Map> = KeySpec::required("form", Map);
/// The prefix of a prefixed key.
const PREFIX: KeySpec<Text> = KeySpec::required("prefix", Text);
/// The tail of a prefixed key.
const TAIL_MAP: KeySpec<Map> = KeySpec::required("tail", Map);
/// The text of a slug, and of the tail of a prefixed key.
const VALUE: KeySpec<Text> = KeySpec::required("value", Text);
/// What an approval saw of an artifact, and what a retirement saw.
const STATE: KeySpec<Text> = KeySpec::required("state", Text);
/// The hash of a pinned document, and the hash read where the state says there is one.
const HASH: KeySpec<Text> = KeySpec::required("hash", Text);
/// The hash of a pinned artifact and of what a retirement saw: a text or null, as the
/// state says.
const HASH_OR_NULL: KeySpec<Value> = KeySpec::required(HASH.name, Value);
/// The hash an entry of a record of the hashes of a reinterpretation gives when the
/// hash is the one now.
const HASH_IF_NOW: KeySpec<Text> = KeySpec::optional(HASH.name, Text);
/// The optional key of a pin, and of what an approval saw of its subject and of an
/// artifact, that holds a [`ContentAddress`] (rule A5).
const ADDRESS: KeySpec<Text> = KeySpec::optional("address", Text);
/// The optional key of an artifact pin that holds the comparison its hash was made
/// with, when it is not `bytes`.
const COMPARE_MAP: KeySpec<Map> = KeySpec::optional("compare", Map);
/// The prefixes of the lines a comparison leaves out.
const IGNORE: KeySpec<List> = KeySpec::required("ignore", List);
/// What an entry of a record of the hashes of a reinterpretation says of its pin.
const AS: KeySpec<Text> = KeySpec::required("as", Text);

/// The keys of an approval.
const DECISION_APPROVE: Form = Form {
    keys: &[
        &V,
        &KIND,
        &VERB,
        &ID,
        &SUBJECT,
        &ACTOR,
        &AT,
        &REASON_OR_NULL,
        &SEEN_HASH,
        &FRAME,
        &EXPIRES,
        &RAN_BY,
        &INTERPRETATION,
        &ARTIFACTS,
        &SEEN_ADDRESS,
        &REVISION,
        &BOOK_IF_KNOWN,
    ],
};

/// The keys of a denial and of a deprecation.
const DECISION_DENY_OR_DEPRECATE: Form = Form {
    keys: &[
        &V,
        &KIND,
        &VERB,
        &ID,
        &SUBJECT,
        &ACTOR,
        &AT,
        &REASON_OR_NULL,
        &SEEN_HASH,
        &RAN_BY,
        &BOOK_IF_KNOWN,
    ],
};

/// The keys of a retirement.
const DECISION_RETIRE: Form = Form {
    keys: &[
        &V,
        &KIND,
        &VERB,
        &ID,
        &SUBJECT,
        &ACTOR,
        &AT,
        &REASON_OR_NULL,
        &SEEN_MAP,
        &RAN_BY,
        &BOOK_IF_KNOWN,
    ],
};

/// The keys of what a retirement saw.
const SEEN: Form = Form {
    keys: &[&STATE, &HASH_OR_NULL],
};

/// The keys of a pin of the frame of an approval.
const FRAME_PIN: Form = Form {
    keys: &[&LINK, &TARGET, &KEY_MAP, &HASH, &ADDRESS],
};

/// The keys of the key of a pinned document.
const PIN_KEY: Form = Form {
    keys: &[&BOOK, &FORM_MAP],
};

/// The keys of a key that is a slug.
const KEY_SLUG: Form = Form {
    keys: &[&KIND, &VALUE],
};

/// The keys of a key that is a prefix and a tail.
const KEY_PREFIXED: Form = Form {
    keys: &[&KIND, &PREFIX, &TAIL_MAP],
};

/// The keys of the tail of a prefixed key.
const TAIL: Form = Form {
    keys: &[&KIND, &VALUE],
};

/// The keys of a pin of an approval of an artifact named by its space and its name.
const ARTIFACT_PIN_SPACED: Form = Form {
    keys: &[
        &LINK,
        &STATE,
        &HASH_OR_NULL,
        &SPACE,
        &NAME,
        &ADDRESS,
        &COMPARE_MAP,
        &PIN_INTERPRETATION,
    ],
};

/// The keys of a pin of an approval of an artifact named by its path alone.
const ARTIFACT_PIN_PATH: Form = Form {
    keys: &[
        &LINK,
        &STATE,
        &HASH_OR_NULL,
        &PATH,
        &ADDRESS,
        &COMPARE_MAP,
        &PIN_INTERPRETATION,
    ],
};

/// The keys of the comparison of an artifact pin.
const COMPARE: Form = Form {
    keys: &[&KIND, &IGNORE],
};

/// The keys of the versions of an artifact pin.
const VERSIONS: Form = Form {
    keys: &[&SPACE_VERSION, &COMPARISON_VERSION],
};

/// The keys of a revocation.
const REVOCATION: Form = Form {
    keys: &[&V, &KIND, &ID, &TARGETS, &ACTOR, &AT, &REASON, &RAN_BY],
};

/// The keys of a declaration of the same meaning.
const SAME_MEANING: Form = Form {
    keys: &[
        &V,
        &KIND,
        &ID,
        &SUBJECT_MAP,
        &FROM_LIST,
        &TO,
        &ACTOR,
        &AT,
        &REASON,
        &RAN_BY,
        &BOOK_IF_KNOWN,
    ],
};

/// The keys of what a declaration of the same meaning of a document is about.
const SUBJECT_DOC: Form = Form {
    keys: &[&KIND, &ID],
};

/// The keys of what a declaration of the same meaning of an artifact is about, named
/// by its space and its name.
const SUBJECT_ARTIFACT_SPACED: Form = Form {
    keys: &[&KIND, &SPACE, &NAME],
};

/// The keys of what a declaration of the same meaning of an artifact is about, named
/// by its path alone.
const SUBJECT_ARTIFACT_PATH: Form = Form {
    keys: &[&KIND, &PATH],
};

/// The keys of a declaration of a move.
const MOVED: Form = Form {
    keys: &[
        &V, &KIND, &ID, &SPACE, &FROM, &TO, &ACTOR, &AT, &REASON, &RAN_BY,
    ],
};

/// The keys of an exemption.
const EXEMPT: Form = Form {
    keys: &[
        &V,
        &KIND,
        &ID,
        &SUBJECT_TEXT_OR_MAP,
        &BOOK,
        &LINK,
        &ACTOR,
        &AT,
        &REASON,
        &RAN_BY,
    ],
};

/// The keys of the artifact an exemption is about, named by its space and its name.
const EXEMPT_SUBJECT_SPACED: Form = Form {
    keys: &[&SPACE, &NAME],
};

/// The keys of the artifact an exemption is about, named by its path alone: checked,
/// and then refused, as an exemption of an artifact is newer than the spaces.
const EXEMPT_SUBJECT_PATH: Form = Form { keys: &[&PATH] };

/// The keys of a declaration of a reinterpretation.
const REINTERPRETED: Form = Form {
    keys: &[
        &V, &KIND, &ID, &APPROVAL, &PINS, &ACTOR, &AT, &REASON, &RAN_BY,
    ],
};

/// The keys of a pin of the approval's own document a declaration of a
/// reinterpretation raises.
const PIN_OWN: Form = Form {
    keys: &[&KIND, &FROM_VERSION, &TO_VERSION],
};

/// The keys of a pin of an upstream document a declaration of a reinterpretation
/// raises.
const PIN_UPSTREAM: Form = Form {
    keys: &[&KIND, &LINK, &TARGET, &FROM_VERSION, &TO_VERSION],
};

/// The keys of a pin of an artifact a declaration of a reinterpretation raises, named
/// by its space and its name.
const PIN_ARTIFACT_SPACED: Form = Form {
    keys: &[&KIND, &LINK, &FROM_VERSIONS, &TO_VERSIONS, &SPACE, &NAME],
};

/// The keys of a pin of an artifact a declaration of a reinterpretation raises, named
/// by its path alone.
const PIN_ARTIFACT_PATH: Form = Form {
    keys: &[&KIND, &LINK, &FROM_VERSIONS, &TO_VERSIONS, &PATH],
};

/// The keys of a record of the hashes of a reinterpretation.
const REINTERPRETED_HASHES: Form = Form {
    keys: &[
        &V,
        &KIND,
        &ID,
        &DECLARATION,
        &APPROVAL,
        &PINS,
        &ACTOR,
        &AT,
        &REASON,
        &RAN_BY,
    ],
};

/// The keys of an entry of a record of the hashes of a reinterpretation, of an artifact
/// named by its space and its name.
const RAISED_ENTRY_SPACED: Form = Form {
    keys: &[&LINK, &AS, &SPACE, &NAME, &HASH_IF_NOW, &ADDRESS],
};

/// The keys of an entry of a record of the hashes of a reinterpretation, of an artifact
/// named by its path alone.
const RAISED_ENTRY_PATH: Form = Form {
    keys: &[&LINK, &AS, &PATH, &HASH_IF_NOW, &ADDRESS],
};

/// A pin of an artifact that was not there: it has no address.
const ARTIFACT_PIN_ABSENT: Narrowed = Narrowed {
    not_allowed: &[NotAllowed {
        key: ADDRESS.name,
        why: "an absent artifact has no address",
    }],
};

/// A declaration of the same meaning of an artifact: an artifact is of no book, so the
/// declaration names none.
const SAME_MEANING_ARTIFACT: Narrowed = Narrowed {
    not_allowed: &[NotAllowed {
        key: BOOK_IF_KNOWN.name,
        why: "an artifact is of no book",
    }],
};

/// Why an entry of the one pinned holds neither a hash nor an address.
const PINNED_WHY: &str = "the hash of a pin that is the one pinned is not written again";

/// An entry of a record of the hashes of a reinterpretation that says its pin is the
/// one pinned: the hash is not written again, the hash before the address.
const RAISED_ENTRY_PINNED: Narrowed = Narrowed {
    not_allowed: &[
        NotAllowed {
            key: HASH_IF_NOW.name,
            why: PINNED_WHY,
        },
        NotAllowed {
            key: ADDRESS.name,
            why: PINNED_WHY,
        },
    ],
};

fn version_canon(version: InterpretationVersion) -> Canon {
    Canon::Int(i64::from(version.get()))
}

/// The two versions of an artifact pin, as a map of `space` and `comparison`.
fn artifact_versions_canon(versions: ArtifactInterpretation) -> Canon {
    let mut entries = Vec::new();
    SPACE_VERSION.put(&mut entries, version_canon(versions.space));
    COMPARISON_VERSION.put(&mut entries, version_canon(versions.comparison));
    Canon::map(entries)
}

/// The version of the interpretation an approval's document hashes were made under:
/// the first when the key is not there. The first is never written, so a record that
/// writes it was not made here.
fn doc_interpretation_of(map: &CanonMap) -> Result<InterpretationVersion, RecordProblem> {
    match INTERPRETATION.read_optional(map)? {
        None => Ok(InterpretationVersion::FIRST),
        Some(version) if version.is_first() => Err(wrong(
            INTERPRETATION.name,
            "a version after the first (the first is written as no key)",
        )),
        Some(version) => Ok(version),
    }
}

/// The versions of the interpretation an artifact pin's hash was made under: the
/// first of both when the key is not there, which is never written.
fn artifact_interpretation_of(map: &CanonMap) -> Result<ArtifactInterpretation, RecordProblem> {
    match PIN_INTERPRETATION.read_optional(map)? {
        None => Ok(ArtifactInterpretation::FIRST),
        Some(versions) if versions.is_first() => Err(wrong(
            PIN_INTERPRETATION.name,
            "versions not all the first (the first is written as no key)",
        )),
        Some(versions) => Ok(versions),
    }
}

/// An optional opaque value: absent when the key is not there.
fn opaque_of<T>(
    map: &CanonMap,
    spec: &KeySpec<Text>,
    make: fn(String) -> Result<T, OpaqueProblem>,
) -> Result<Option<T>, RecordProblem> {
    let Some(raw) = spec.read_optional(map)? else {
        return Ok(None);
    };
    make(raw.to_owned())
        .map(Some)
        .map_err(|source| RecordProblem::BadOpaque {
            key: spec.name.to_owned(),
            source,
        })
}

/// Adds an optional text to the entries of a canonical form, only when there is one:
/// a record without it has the form a record of the first version had.
fn push_opaque(entries: &mut Entries, spec: &KeySpec<Text>, value: Option<&str>) {
    if let Some(value) = value {
        spec.put(entries, Canon::str(value));
    }
}

fn doc_hash(map: &CanonMap, spec: &KeySpec<Text>) -> Result<DocHash, RecordProblem> {
    spec.read(map)?
        .parse::<ContentHash>()
        .map(DocHash::restore)
        .map_err(|e| bad(spec.name, e))
}

fn doc_id(map: &CanonMap, spec: &KeySpec<Text>) -> Result<DocId, RecordProblem> {
    spec.read(map)?
        .parse::<DocId>()
        .map_err(|e| bad(spec.name, e))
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
    let mut entries = Vec::new();
    match form {
        KeyForm::Prefixed { prefix, tail } => {
            let mut written = Vec::new();
            match tail {
                KeyTail::Number(n) => {
                    KIND.put(&mut written, Canon::str(TailKind::Number.as_str()));
                    // A `u64` may not fit the `i64` a canonical integer is, so the
                    // number is kept as its text.
                    VALUE.put(&mut written, Canon::str(n.to_string()));
                }
                KeyTail::Name(name) => {
                    KIND.put(&mut written, Canon::str(TailKind::Name.as_str()));
                    VALUE.put(&mut written, Canon::str(name.as_str()));
                }
            }
            KIND.put(&mut entries, Canon::str(KeyFormKind::Prefixed.as_str()));
            PREFIX.put(&mut entries, Canon::str(prefix.as_str()));
            TAIL_MAP.put(&mut entries, Canon::map(written));
        }
        KeyForm::Slug(slug) => {
            KIND.put(&mut entries, Canon::str(KeyFormKind::Slug.as_str()));
            VALUE.put(&mut entries, Canon::str(slug.as_str()));
        }
    }
    Canon::map(entries)
}

fn key_form_from(map: &CanonMap) -> Result<KeyForm, RecordProblem> {
    let kind = KIND.read(map)?;
    match KeyFormKind::parse(kind) {
        Some(KeyFormKind::Slug) => {
            KEY_SLUG.exact(map)?;
            Slug::new(VALUE.read(map)?)
                .map(KeyForm::Slug)
                .map_err(RecordProblem::BadKey)
        }
        Some(KeyFormKind::Prefixed) => {
            KEY_PREFIXED.exact(map)?;
            let prefix = KeyPrefix::new(PREFIX.read(map)?).map_err(RecordProblem::BadKey)?;
            let tail = TAIL_MAP.read(map)?;
            TAIL.exact(tail)?;
            let value = VALUE.read(tail)?;
            // The tail is read by the grammar's own reader, so a record holds no key
            // a document could not have (a number with a leading zero, or too long).
            let read = parse_tail(value).map_err(RecordProblem::BadKey)?;
            let tail_kind = KIND.read(tail)?;
            let tail = match (TailKind::parse(tail_kind), read) {
                (Some(TailKind::Number), tail @ KeyTail::Number(_))
                | (Some(TailKind::Name), tail @ KeyTail::Name(_)) => tail,
                (Some(_), _) => {
                    return Err(wrong(
                        VALUE.name,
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

/// Adds who answers for a record, and who ran the command when it is another, to
/// the entries of its canonical form: the one writer of an [`Attribution`].
fn push_attribution(entries: &mut Entries, by: &Attribution) {
    ACTOR.put(entries, Canon::str(by.actor().as_str()));
    push_opaque(entries, &RAN_BY, by.ran_by().map(Actor::as_str));
}

/// The optional `book` of a record: absent when the key is not there.
fn book_of(map: &CanonMap) -> Result<Option<BookName>, RecordProblem> {
    match BOOK_IF_KNOWN.read_optional(map)? {
        None => Ok(None),
        Some(s) => BookName::new(s).map(Some).map_err(RecordProblem::BadName),
    }
}

fn pin_canon(pin: &FramePin) -> Canon {
    let mut key = Vec::new();
    BOOK.put(&mut key, Canon::str(pin.key().book.as_str()));
    FORM_MAP.put(&mut key, key_form_canon(&pin.key().form));
    let mut entries = Vec::new();
    LINK.put(&mut entries, Canon::str(pin.link().as_str()));
    TARGET.put(&mut entries, Canon::str(pin.target().to_string()));
    KEY_MAP.put(&mut entries, Canon::map(key));
    HASH.put(&mut entries, Canon::str(pin.hash().to_string()));
    let address = pin.address().map(ContentAddress::as_str);
    push_opaque(&mut entries, &ADDRESS, address);
    Canon::map(entries)
}

fn pin_from(canon: &Canon) -> Result<FramePin, RecordProblem> {
    let Canon::Map(map) = canon else {
        return Err(wrong(FRAME.name, "a list of maps"));
    };
    FRAME_PIN.exact(map)?;
    let link = EntryName::new(LINK.read(map)?).map_err(RecordProblem::BadName)?;
    let target = doc_id(map, &TARGET)?;
    let key = KEY_MAP.read(map)?;
    PIN_KEY.exact(key)?;
    let book = BookName::new(BOOK.read(key)?).map_err(RecordProblem::BadName)?;
    let form = key_form_from(FORM_MAP.read(key)?)?;
    let hash = doc_hash(map, &HASH)?;
    let address = opaque_of(map, &ADDRESS, ContentAddress::from_validated)?;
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
    let mut entries = Vec::new();
    LINK.put(&mut entries, Canon::str(pin.link.as_str()));
    STATE.put(&mut entries, Canon::str(state.as_str()));
    HASH_OR_NULL.put(&mut entries, hash);
    push_artifact(&mut entries, &pin.artifact, pin.form);
    let address = pin.seen.address().map(ContentAddress::as_str);
    push_opaque(&mut entries, &ADDRESS, address);
    // `bytes` is written as no key, so a pin made the way every pin was made before
    // comparisons existed has the same form, and the same record hash, as before.
    if pin.comparison != Comparison::Bytes {
        let ignore = pin.comparison.ignored().map(|p| Canon::str(p.as_str()));
        let mut compare = Vec::new();
        KIND.put(&mut compare, Canon::str(pin.comparison.kind_word()));
        IGNORE.put(&mut compare, Canon::list(ignore));
        COMPARE_MAP.put(&mut entries, Canon::map(compare));
    }
    if !pin.interpretation.is_first() {
        let versions = artifact_versions_canon(pin.interpretation);
        PIN_INTERPRETATION.put(&mut entries, versions);
    }
    Canon::map(entries)
}

fn comparison_from(map: &CanonMap) -> Result<Comparison, RecordProblem> {
    let Some(compare) = COMPARE_MAP.read_optional(map)? else {
        return Ok(Comparison::Bytes);
    };
    COMPARE.exact(compare)?;
    let ignore = IGNORE
        .read(compare)?
        .iter()
        .map(|c| match c {
            Canon::Str(s) => Ok(s.clone()),
            _ => Err(wrong(IGNORE.name, "a list of texts")),
        })
        .collect::<Result<Vec<_>, _>>()?;
    // As this code writes it: sorted, each once. Another order is no form made here.
    if ignore.windows(2).any(|w| w[0] >= w[1]) {
        return Err(wrong(IGNORE.name, "a sorted list of texts, each once"));
    }
    match Comparison::parse(KIND.read(compare)?, &ignore) {
        // `bytes` is never written as a key, so a record that writes it was not made
        // here.
        Ok(Comparison::Bytes) => Err(wrong(COMPARE_MAP.name, "a comparison other than bytes")),
        Ok(comparison) => Ok(comparison),
        Err(why) => Err(RecordProblem::BadComparison(why)),
    }
}

/// Adds the artifact to the entries of a canonical form, in the form the record
/// had: `space` and `name`, or, for a record read back that was written before
/// spaces existed, `path` alone, so that it keeps its form and its hash.
fn push_artifact(entries: &mut Entries, artifact: &ArtifactKey, form: NameForm) {
    match form {
        NameForm::Spaced => {
            SPACE.put(entries, Canon::str(artifact.space().as_str()));
            NAME.put(entries, Canon::str(artifact.name().as_str()));
        }
        NameForm::PathOnly => PATH.put(entries, Canon::str(artifact.name().as_str())),
    }
}

/// The name of an artifact, under the key of `spec`.
fn artifact_name(map: &CanonMap, spec: &KeySpec<Text>) -> Result<ArtifactName, RecordProblem> {
    ArtifactName::new(spec.read(map)?).map_err(RecordProblem::BadArtifactName)
}

/// The artifact a map names, and the form it is written in: `space` and `name`, or
/// `path` and no `space` (a record written before spaces existed, whose path is a
/// name in [`PATH_ONLY_SPACE`]). `spaced` and `path` are the keys of the map in each
/// form; the map is checked to have no key beyond those of its form.
fn artifact_of(
    map: &CanonMap,
    spaced: &Form,
    path: &Form,
) -> Result<(ArtifactKey, NameForm), RecordProblem> {
    if map.contains_key(SPACE.name) || !map.contains_key(PATH.name) {
        spaced.exact(map)?;
        let space = Space::new(SPACE.read(map)?).map_err(RecordProblem::BadSpace)?;
        Ok((
            ArtifactKey::new(space, artifact_name(map, &NAME)?),
            NameForm::Spaced,
        ))
    } else {
        path.exact(map)?;
        let space = Space::new(PATH_ONLY_SPACE).map_err(RecordProblem::BadSpace)?;
        Ok((
            ArtifactKey::new(space, artifact_name(map, &PATH)?),
            NameForm::PathOnly,
        ))
    }
}

fn artifact_pin_from(canon: &Canon) -> Result<ArtifactPin, RecordProblem> {
    let Canon::Map(map) = canon else {
        return Err(wrong(ARTIFACTS.name, "a list of maps"));
    };
    let (artifact, form) = artifact_of(map, &ARTIFACT_PIN_SPACED, &ARTIFACT_PIN_PATH)?;
    let comparison = comparison_from(map)?;
    let interpretation = artifact_interpretation_of(map)?;
    let link = EntryName::new(LINK.read(map)?).map_err(RecordProblem::BadName)?;
    let state = STATE.read(map)?;
    let address = opaque_of(map, &ADDRESS, ContentAddress::from_validated)?;
    let seen = match (ArtifactSeenState::parse(state), HASH_OR_NULL.read(map)?) {
        (Some(ArtifactSeenState::Present), _) => PinnedArtifact::Present {
            hash: artifact_hash_of(HASH.read(map)?, HASH.name)?,
            address,
        },
        (Some(ArtifactSeenState::Absent), Canon::Null) => {
            ARTIFACT_PIN_ABSENT.refuse(map)?;
            PinnedArtifact::Absent
        }
        (Some(ArtifactSeenState::Absent), _) => return Err(wrong(HASH.name, "null")),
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
    let mut entries = Vec::new();
    STATE.put(&mut entries, Canon::str(state.as_str()));
    HASH_OR_NULL.put(&mut entries, hash);
    Canon::map(entries)
}

fn seen_from(map: &CanonMap) -> Result<Seen, RecordProblem> {
    SEEN.exact(map)?;
    let state = STATE.read(map)?;
    match (SeenState::parse(state), HASH_OR_NULL.read(map)?) {
        (Some(SeenState::At), _) => doc_hash(map, &HASH).map(Seen::At),
        (Some(SeenState::Invalid), Canon::Null) => Ok(Seen::Not(FailureTag::Invalid)),
        (Some(SeenState::Gone), Canon::Null) => Ok(Seen::Not(FailureTag::Gone)),
        (Some(SeenState::Unknown), Canon::Null) => Ok(Seen::Not(FailureTag::Unknown)),
        (Some(_), _) => Err(wrong(HASH.name, "null")),
        (None, _) => Err(RecordProblem::UnknownSeen {
            found: state.to_owned(),
        }),
    }
}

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
        match V.read(map)? {
            VERSION => {}
            found => return Err(RecordProblem::UnknownVersion { found }),
        }
        let kind = KIND.read(map)?;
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
    let kind = Canon::str(RecordKind::Revocation.as_str());
    let targets = Canon::list(r.targets.iter().map(|t| Canon::str(t.to_string())));
    let mut entries = Vec::new();
    V.put(&mut entries, Canon::Int(VERSION));
    KIND.put(&mut entries, kind);
    ID.put(&mut entries, Canon::str(r.id.to_string()));
    TARGETS.put(&mut entries, targets);
    AT.put(&mut entries, Canon::Int(r.at.millis()));
    REASON.put(&mut entries, Canon::str(r.reason.as_str()));
    push_attribution(&mut entries, &r.by);
    Canon::map(entries)
}

fn decision_canon(d: &Decision) -> Canon {
    let kind = Canon::str(RecordKind::Decision.as_str());
    let reason = d.reason().map_or(Canon::Null, |r| Canon::str(r.as_str()));
    let mut entries = Vec::new();
    V.put(&mut entries, Canon::Int(VERSION));
    KIND.put(&mut entries, kind);
    VERB.put(&mut entries, Canon::str(Verb::of(d.verb()).as_str()));
    ID.put(&mut entries, Canon::str(d.id().to_string()));
    SUBJECT.put(&mut entries, Canon::str(d.subject().to_string()));
    AT.put(&mut entries, Canon::Int(d.at().millis()));
    REASON_OR_NULL.put(&mut entries, reason);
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
            SEEN_HASH.put(&mut entries, Canon::str(seen.to_string()));
            if !interpretation.is_first() {
                INTERPRETATION.put(&mut entries, version_canon(*interpretation));
            }
            FRAME.put(&mut entries, Canon::list(frame.iter().map(pin_canon)));
            let expires = expires.map_or(Canon::Null, |e| Canon::Int(e.millis()));
            EXPIRES.put(&mut entries, expires);
            if !artifacts.is_empty() {
                let pins = Canon::list(artifacts.iter().map(artifact_pin_canon));
                ARTIFACTS.put(&mut entries, pins);
            }
            let seen_address = seen_address.as_ref().map(ContentAddress::as_str);
            push_opaque(&mut entries, &SEEN_ADDRESS, seen_address);
            let revision = revision.as_ref().map(Revision::as_str);
            push_opaque(&mut entries, &REVISION, revision);
        }
        DecisionVerb::Deny { seen } | DecisionVerb::Deprecate { seen } => {
            SEEN_HASH.put(&mut entries, Canon::str(seen.to_string()));
        }
        DecisionVerb::Retire { seen } => SEEN_MAP.put(&mut entries, seen_canon(seen)),
    }
    let book = d.book().map(BookName::as_str);
    push_opaque(&mut entries, &BOOK_IF_KNOWN, book);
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
    let id = judgement_id_of(ID.read(map)?, ID.name)?;
    let actor = Actor::new(ACTOR.read(map)?).map_err(|e| bad(ACTOR.name, e))?;
    let by = match RAN_BY.read_optional(map)? {
        None => Attribution::one(actor),
        Some(name) => {
            let ran_by = Actor::new(name).map_err(|e| bad(RAN_BY.name, e))?;
            Attribution::ran_for(actor, ran_by).map_err(|SameName(name)| {
                RecordProblem::RanByIsActor {
                    name: name.to_string(),
                }
            })?
        }
    };
    Ok(Common {
        id,
        by,
        at: JudgedAt::new(AT.read(map)?),
        reason: reason(map)?,
    })
}

/// The `reason` of a decision: a text, or null for none.
fn optional_reason(map: &CanonMap) -> Result<Option<NonBlank>, RecordProblem> {
    match REASON_OR_NULL.read(map)? {
        None => Ok(None),
        Some(text) => NonBlank::new(text)
            .map(Some)
            .map_err(|e| bad(REASON.name, e)),
    }
}

/// The `reason` of a revocation: a text, always.
fn required_reason(map: &CanonMap) -> Result<NonBlank, RecordProblem> {
    NonBlank::new(REASON.read(map)?).map_err(|e| bad(REASON.name, e))
}

fn decision_from(map: &CanonMap) -> Result<Decision, RecordProblem> {
    let verb_name = VERB.read(map)?;
    let Some(verb) = Verb::parse(verb_name) else {
        return Err(RecordProblem::UnknownVerb {
            found: verb_name.to_owned(),
        });
    };
    let form = match verb {
        Verb::Approve => &DECISION_APPROVE,
        Verb::Deny | Verb::Deprecate => &DECISION_DENY_OR_DEPRECATE,
        Verb::Retire => &DECISION_RETIRE,
    };
    form.exact(map)?;

    let Common { id, by, at, reason } = read_common(map, optional_reason)?;
    let subject = doc_id(map, &SUBJECT)?;
    let verb = match verb {
        Verb::Approve => {
            let frame = FRAME
                .read(map)?
                .iter()
                .map(pin_from)
                .collect::<Result<BTreeSet<_>, _>>()?;
            let expires = EXPIRES.read(map)?.map(JudgedAt::new);
            let artifacts = match ARTIFACTS.read_optional(map)? {
                None => BTreeSet::new(),
                Some(pins) => pins
                    .iter()
                    .map(artifact_pin_from)
                    .collect::<Result<BTreeSet<_>, _>>()?,
            };
            DecisionVerb::Approve {
                seen: doc_hash(map, &SEEN_HASH)?,
                interpretation: doc_interpretation_of(map)?,
                frame,
                artifacts,
                expires,
                seen_address: opaque_of(map, &SEEN_ADDRESS, ContentAddress::from_validated)?,
                revision: opaque_of(map, &REVISION, Revision::from_validated)?,
            }
        }
        Verb::Deny => DecisionVerb::Deny {
            seen: doc_hash(map, &SEEN_HASH)?,
        },
        Verb::Deprecate => DecisionVerb::Deprecate {
            seen: doc_hash(map, &SEEN_HASH)?,
        },
        Verb::Retire => DecisionVerb::Retire {
            seen: seen_from(SEEN_MAP.read(map)?)?,
        },
    };
    Decision::assemble(id, subject, verb, by, at, reason, book_of(map)?)
        .map_err(RecordProblem::Invariant)
}

fn revocation_from(map: &CanonMap) -> Result<Revocation, RecordProblem> {
    REVOCATION.exact(map)?;
    let Common { id, by, at, reason } = read_common(map, required_reason)?;
    let targets = TARGETS
        .read(map)?
        .iter()
        .map(|c| match c {
            Canon::Str(s) => judgement_id_of(s, TARGETS.name),
            _ => Err(wrong(TARGETS.name, "a list of texts")),
        })
        .collect::<Result<BTreeSet<_>, _>>()?;
    let targets = NonEmptySet::from_set(targets).map_err(|_| RecordProblem::EmptyTargets)?;
    Ok(Revocation::new(id, targets, by, at, reason))
}

fn same_meaning_canon(s: &SameMeaning) -> Canon {
    let (subject, from, to) = match &s.of {
        SameMeaningOf::Doc { id, from, to } => {
            let mut subject = Vec::new();
            KIND.put(&mut subject, Canon::str(SubjectKind::Doc.as_str()));
            ID.put(&mut subject, Canon::str(id.to_string()));
            (
                Canon::map(subject),
                Canon::list(from.iter().map(|h| Canon::str(h.to_string()))),
                Canon::str(to.to_string()),
            )
        }
        SameMeaningOf::Artifact { artifact, from, to } => {
            let mut subject = Vec::new();
            KIND.put(&mut subject, Canon::str(SubjectKind::Artifact.as_str()));
            push_artifact(&mut subject, artifact, s.form);
            (
                Canon::map(subject),
                Canon::list(from.iter().map(|h| Canon::str(h.to_string()))),
                Canon::str(to.to_string()),
            )
        }
    };
    let kind = Canon::str(RecordKind::SameMeaning.as_str());
    let mut entries = Vec::new();
    V.put(&mut entries, Canon::Int(VERSION));
    KIND.put(&mut entries, kind);
    ID.put(&mut entries, Canon::str(s.id.to_string()));
    SUBJECT_MAP.put(&mut entries, subject);
    FROM_LIST.put(&mut entries, from);
    TO.put(&mut entries, to);
    AT.put(&mut entries, Canon::Int(s.at.millis()));
    REASON.put(&mut entries, Canon::str(s.reason.as_str()));
    push_attribution(&mut entries, &s.by);
    let book = s.book.as_ref().map(BookName::as_str);
    push_opaque(&mut entries, &BOOK_IF_KNOWN, book);
    Canon::map(entries)
}

/// The hashes of `from`: a list of one or more texts, each read by `read`.
fn hashes_of<H: Ord>(
    map: &CanonMap,
    read: impl Fn(&str) -> Result<H, RecordProblem>,
) -> Result<NonEmptySet<H>, RecordProblem> {
    let hashes = FROM_LIST
        .read(map)?
        .iter()
        .map(|c| match c {
            Canon::Str(s) => read(s),
            _ => Err(wrong(FROM_LIST.name, "a list of texts")),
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
    SAME_MEANING.exact(map)?;
    let book = book_of(map)?;
    let Common { id, by, at, reason } = read_common(map, required_reason)?;
    let subject = SUBJECT_MAP.read(map)?;
    let kind = KIND.read(subject)?;
    let (of, form) = match SubjectKind::parse(kind) {
        Some(SubjectKind::Doc) => {
            SUBJECT_DOC.exact(subject)?;
            let of = SameMeaningOf::Doc {
                id: doc_id(subject, &ID)?,
                from: hashes_of(map, |s| {
                    s.parse::<ContentHash>()
                        .map(DocHash::restore)
                        .map_err(|e| bad(FROM_LIST.name, e))
                })?,
                to: doc_hash(map, &TO)?,
            };
            (of, NameForm::Spaced)
        }
        Some(SubjectKind::Artifact) => {
            // An artifact is of no book, so a declaration about one names none.
            SAME_MEANING_ARTIFACT.refuse(map)?;
            let (artifact, form) =
                artifact_of(subject, &SUBJECT_ARTIFACT_SPACED, &SUBJECT_ARTIFACT_PATH)?;
            let of = SameMeaningOf::Artifact {
                artifact,
                from: hashes_of(map, |s| artifact_hash_of(s, FROM_LIST.name))?,
                to: artifact_hash_of(TO.read(map)?, TO.name)?,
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
    let kind = Canon::str(RecordKind::Moved.as_str());
    let mut entries = Vec::new();
    V.put(&mut entries, Canon::Int(VERSION));
    KIND.put(&mut entries, kind);
    ID.put(&mut entries, Canon::str(m.id.to_string()));
    SPACE.put(&mut entries, Canon::str(m.of.space().as_str()));
    FROM.put(&mut entries, Canon::str(m.of.from_name().as_str()));
    TO.put(&mut entries, Canon::str(m.of.to_name().as_str()));
    AT.put(&mut entries, Canon::Int(m.at.millis()));
    REASON.put(&mut entries, Canon::str(m.reason.as_str()));
    push_attribution(&mut entries, &m.by);
    Canon::map(entries)
}

fn moved_from(map: &CanonMap) -> Result<Moved, RecordProblem> {
    MOVED.exact(map)?;
    let Common { id, by, at, reason } = read_common(map, required_reason)?;
    let space = Space::new(SPACE.read(map)?).map_err(RecordProblem::BadSpace)?;
    let from = artifact_name(map, &FROM)?;
    let of = MovedOf::new(space, from, artifact_name(map, &TO)?).map_err(RecordProblem::Moved)?;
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
    match SUBJECT_TEXT_OR_MAP.read(map)? {
        TextOrMapValue::Text(raw) => raw
            .parse::<DocId>()
            .map(ExemptSubject::Doc)
            .map_err(|e| bad(SUBJECT_TEXT_OR_MAP.name, e)),
        TextOrMapValue::Map(subject) => {
            let named = artifact_of(subject, &EXEMPT_SUBJECT_SPACED, &EXEMPT_SUBJECT_PATH)?;
            match named {
                (artifact, NameForm::Spaced) => Ok(ExemptSubject::Artifact(artifact)),
                (_, NameForm::PathOnly) => Err(wrong(
                    SUBJECT_TEXT_OR_MAP.name,
                    "a map of a space and a name",
                )),
            }
        }
    }
}

fn exempt_canon(e: &Exempt) -> Canon {
    let kind = Canon::str(RecordKind::Exempt.as_str());
    let mut entries = Vec::new();
    V.put(&mut entries, Canon::Int(VERSION));
    KIND.put(&mut entries, kind);
    ID.put(&mut entries, Canon::str(e.id.to_string()));
    SUBJECT_TEXT_OR_MAP.put(&mut entries, exempt_subject_canon(&e.of));
    BOOK.put(&mut entries, Canon::str(e.of.book().as_str()));
    LINK.put(&mut entries, Canon::str(e.of.link().as_str()));
    AT.put(&mut entries, Canon::Int(e.at.millis()));
    REASON.put(&mut entries, Canon::str(e.reason.as_str()));
    push_attribution(&mut entries, &e.by);
    Canon::map(entries)
}

fn exempt_from(map: &CanonMap) -> Result<Exempt, RecordProblem> {
    EXEMPT.exact(map)?;
    let Common { id, by, at, reason } = read_common(map, required_reason)?;
    let book = BookName::new(BOOK.read(map)?).map_err(RecordProblem::BadName)?;
    let link = EntryName::new(LINK.read(map)?).map_err(RecordProblem::BadName)?;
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
    let mut entries = Vec::new();
    match pin {
        PinReinterpretation::Own { from, to } => {
            KIND.put(&mut entries, Canon::str(PinKind::Own.as_str()));
            FROM_VERSION.put(&mut entries, version_canon(*from));
            TO_VERSION.put(&mut entries, version_canon(*to));
        }
        PinReinterpretation::Upstream {
            link,
            target,
            from,
            to,
        } => {
            KIND.put(&mut entries, Canon::str(PinKind::Upstream.as_str()));
            LINK.put(&mut entries, Canon::str(link.as_str()));
            TARGET.put(&mut entries, Canon::str(target.to_string()));
            FROM_VERSION.put(&mut entries, version_canon(*from));
            TO_VERSION.put(&mut entries, version_canon(*to));
        }
        PinReinterpretation::Artifact {
            link,
            artifact,
            form,
            from,
            to,
        } => {
            KIND.put(&mut entries, Canon::str(PinKind::Artifact.as_str()));
            LINK.put(&mut entries, Canon::str(link.as_str()));
            push_artifact(&mut entries, artifact, *form);
            FROM_VERSIONS.put(&mut entries, artifact_versions_canon(*from));
            TO_VERSIONS.put(&mut entries, artifact_versions_canon(*to));
        }
    }
    Canon::map(entries)
}

fn pin_reinterpretation_from(canon: &Canon) -> Result<PinReinterpretation, RecordProblem> {
    let Canon::Map(map) = canon else {
        return Err(wrong(PINS.name, "a list of maps"));
    };
    let kind = KIND.read(map)?;
    match PinKind::parse(kind) {
        Some(PinKind::Own) => {
            PIN_OWN.exact(map)?;
            Ok(PinReinterpretation::Own {
                from: FROM_VERSION.read(map)?,
                to: TO_VERSION.read(map)?,
            })
        }
        Some(PinKind::Upstream) => {
            PIN_UPSTREAM.exact(map)?;
            Ok(PinReinterpretation::Upstream {
                link: EntryName::new(LINK.read(map)?).map_err(RecordProblem::BadName)?,
                target: doc_id(map, &TARGET)?,
                from: FROM_VERSION.read(map)?,
                to: TO_VERSION.read(map)?,
            })
        }
        Some(PinKind::Artifact) => {
            let (artifact, form) = artifact_of(map, &PIN_ARTIFACT_SPACED, &PIN_ARTIFACT_PATH)?;
            Ok(PinReinterpretation::Artifact {
                link: EntryName::new(LINK.read(map)?).map_err(RecordProblem::BadName)?,
                artifact,
                form,
                from: FROM_VERSIONS.read(map)?,
                to: TO_VERSIONS.read(map)?,
            })
        }
        None => Err(RecordProblem::UnknownPinKind {
            found: kind.to_owned(),
        }),
    }
}

fn reinterpreted_canon(r: &Reinterpreted) -> Canon {
    let kind = Canon::str(RecordKind::Reinterpreted.as_str());
    let pins = Canon::list(r.pins.iter().map(pin_reinterpretation_canon));
    let mut entries = Vec::new();
    V.put(&mut entries, Canon::Int(VERSION));
    KIND.put(&mut entries, kind);
    ID.put(&mut entries, Canon::str(r.id.to_string()));
    APPROVAL.put(&mut entries, Canon::str(r.approval.to_string()));
    PINS.put(&mut entries, pins);
    AT.put(&mut entries, Canon::Int(r.at.millis()));
    REASON.put(&mut entries, Canon::str(r.reason.as_str()));
    push_attribution(&mut entries, &r.by);
    Canon::map(entries)
}

fn reinterpreted_from(map: &CanonMap) -> Result<Reinterpreted, RecordProblem> {
    REINTERPRETED.exact(map)?;
    let Common { id, by, at, reason } = read_common(map, required_reason)?;
    let approval = judgement_id_of(APPROVAL.read(map)?, APPROVAL.name)?;
    let pins = PINS
        .read(map)?
        .iter()
        .map(pin_reinterpretation_from)
        .collect::<Result<Vec<_>, _>>()?;
    let pins =
        NonEmptyVec::from_vec(pins).map_err(|_| wrong(PINS.name, "a list of one pin or more"))?;
    Reinterpreted::new(id, approval, pins, by, at, reason).map_err(RecordProblem::Reinterpreted)
}

/// One entry of a record of the hashes of a reinterpretation: the pin, by its link and
/// its artifact (as the approval's record wrote it), and `as`: `pinned` alone, or `now`
/// with the `hash` (and the `address`, when there is one) under the version raised to.
fn raised_entry_canon(entry: &RaisedEntry) -> Canon {
    let mut entries = Vec::new();
    LINK.put(&mut entries, Canon::str(entry.link.as_str()));
    push_artifact(&mut entries, &entry.artifact, entry.form);
    match &entry.hash {
        RaisedHash::Pinned => AS.put(&mut entries, Canon::str(RaisedAs::Pinned.as_str())),
        RaisedHash::Now { hash, address } => {
            AS.put(&mut entries, Canon::str(RaisedAs::Now.as_str()));
            HASH_IF_NOW.put(&mut entries, Canon::str(hash.to_string()));
            let address = address.as_ref().map(ContentAddress::as_str);
            push_opaque(&mut entries, &ADDRESS, address);
        }
    }
    Canon::map(entries)
}

fn raised_entry_from(canon: &Canon) -> Result<RaisedEntry, RecordProblem> {
    let Canon::Map(map) = canon else {
        return Err(wrong(PINS.name, "a list of maps"));
    };
    let (artifact, form) = artifact_of(map, &RAISED_ENTRY_SPACED, &RAISED_ENTRY_PATH)?;
    let link = EntryName::new(LINK.read(map)?).map_err(RecordProblem::BadName)?;
    let said = AS.read(map)?;
    let hash = match RaisedAs::parse(said) {
        Some(RaisedAs::Pinned) => {
            RAISED_ENTRY_PINNED.refuse(map)?;
            RaisedHash::Pinned
        }
        Some(RaisedAs::Now) => RaisedHash::Now {
            hash: artifact_hash_of(HASH.read(map)?, HASH.name)?,
            address: opaque_of(map, &ADDRESS, ContentAddress::from_validated)?,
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
    let kind = Canon::str(RecordKind::ReinterpretedHashes.as_str());
    let pins = Canon::list(h.pins.iter().map(raised_entry_canon));
    let mut entries = Vec::new();
    V.put(&mut entries, Canon::Int(VERSION));
    KIND.put(&mut entries, kind);
    ID.put(&mut entries, Canon::str(h.id.to_string()));
    DECLARATION.put(&mut entries, Canon::str(h.declaration.to_string()));
    APPROVAL.put(&mut entries, Canon::str(h.approval.to_string()));
    PINS.put(&mut entries, pins);
    AT.put(&mut entries, Canon::Int(h.at.millis()));
    REASON.put(&mut entries, Canon::str(h.reason.as_str()));
    push_attribution(&mut entries, &h.by);
    Canon::map(entries)
}

fn reinterpreted_hashes_from(map: &CanonMap) -> Result<ReinterpretedHashes, RecordProblem> {
    REINTERPRETED_HASHES.exact(map)?;
    let Common { id, by, at, reason } = read_common(map, required_reason)?;
    let declaration = judgement_id_of(DECLARATION.read(map)?, DECLARATION.name)?;
    let approval = judgement_id_of(APPROVAL.read(map)?, APPROVAL.name)?;
    let pins = PINS
        .read(map)?
        .iter()
        .map(raised_entry_from)
        .collect::<Result<Vec<_>, _>>()?;
    let pins =
        NonEmptyVec::from_vec(pins).map_err(|_| wrong(PINS.name, "a list of one entry or more"))?;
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

#[cfg(test)]
#[path = "canon_tables_tests.rs"]
mod tables_tests;
