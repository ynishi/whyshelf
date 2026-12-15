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

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use thiserror::Error;

use crate::domain::actor::{Actor, Attribution, SameName};
use crate::domain::canon::Canon;
use crate::domain::error::ValueError;
use crate::domain::hash::{ContentHash, HashKind};
use crate::domain::id::{DocId, EntityId};
use crate::domain::nonempty::{NonBlank, NonEmptySet, NonEmptyVec};
use crate::domain::shape::{Entry, FileShape, Presence, Shape, Table, TextForm, Writer};

use super::super::artifact::{
    ArtifactHash, ArtifactInterpretation, ArtifactKey, ArtifactName, ArtifactNameProblem,
    Comparison, ComparisonKind, ComparisonProblem, ContentAddress, InterpretationVersion,
    OpaqueProblem, Revision, Space, SpaceProblem,
};
use super::super::build::FailureTag;
use super::super::doc::{DocHash, DocKey};
use super::super::schema::{
    BookName, EntryName, KeyForm, KeyPrefix, KeyProblem, KeyTail, NameProblem, Slug, parse_tail,
};
use super::{
    Amendment, ArtifactPin, Decision, DecisionProblem, DecisionVerb, Exempt, ExemptOf,
    ExemptSubject, FramePin, JudgedAt, JudgementId, Moved, MovedOf, MovedProblem, NameForm,
    PATH_ONLY_SPACE, PinReinterpretation, PinnedArtifact, RaisedEntry, RaisedHash, Record,
    RecordHash, Reinterpreted, ReinterpretedHashes, ReinterpretedProblem, Revocation, SameMeaning,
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
    /// A declaration of an amendment that names no document.
    #[error("a declaration of an amendment names no document")]
    EmptyDocs,
    /// A declaration of an amendment that names one document twice: no form this
    /// program writes.
    #[error("a declaration of an amendment names a document twice")]
    DocsRepeated,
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
            | RecordProblem::Reinterpreted(_)
            | RecordProblem::EmptyDocs
            | RecordProblem::DocsRepeated => false,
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

/// A kind of value a key of a record holds, how a value of it is read, and what a value
/// of it may be: one impl for each kind, each with the one text a value of another type
/// is told with.
trait Kind {
    /// What a value of the kind is read as.
    type Out<'a>;

    /// The value under `key` read as a value of this kind.
    fn read<'a>(&self, key: &str, value: &'a Canon) -> Result<Self::Out<'a>, RecordProblem>;

    /// What a value of this kind may be, as far as the kind says it: the keys of a map and
    /// the words of a text are told by the form and the value of another key of its map.
    fn shape(&self) -> Shape;
}

/// A text, of a form: the form says what its text may be.
struct Text(TextForm);

impl Text {
    /// A text that holds anything, as far as the form of a record says.
    const ANY: Self = Self(TextForm::Any);

    /// A text of this form.
    const fn of(form: TextForm) -> Self {
        Self(form)
    }
}

impl Kind for Text {
    type Out<'a> = &'a str;

    fn read<'a>(&self, key: &str, value: &'a Canon) -> Result<Self::Out<'a>, RecordProblem> {
        match value {
            Canon::Str(text) => Ok(text.as_str()),
            _ => Err(wrong(key, "a text")),
        }
    }

    fn shape(&self) -> Shape {
        Shape::Text(self.0)
    }
}

/// A whole number: any, or the one the form of a record is written in.
struct WholeNumber(Option<i64>);

impl WholeNumber {
    /// Any whole number.
    const ANY: Self = Self(None);

    /// This whole number and no other.
    const fn is(n: i64) -> Self {
        Self(Some(n))
    }
}

impl Kind for WholeNumber {
    type Out<'a> = i64;

    fn read<'a>(&self, key: &str, value: &'a Canon) -> Result<Self::Out<'a>, RecordProblem> {
        match value {
            Canon::Int(n) => Ok(*n),
            _ => Err(wrong(key, "a whole number")),
        }
    }

    fn shape(&self) -> Shape {
        match self.0 {
            Some(n) => Shape::IntegerIs(n),
            None => Shape::Integer {
                at_least: None,
                at_most: None,
            },
        }
    }
}

/// A list, of the items its shape says.
struct List {
    /// The shape of each item.
    item: fn() -> Shape,
    /// The fewest items the reader takes.
    at_least: usize,
    /// Whether no item is there twice.
    distinct: bool,
}

impl List {
    /// A list of any number of items of this shape.
    const fn of(item: fn() -> Shape) -> Self {
        Self {
            item,
            at_least: 0,
            distinct: false,
        }
    }

    /// The same list, with at least `n` items.
    const fn at_least(self, n: usize) -> Self {
        Self {
            at_least: n,
            ..self
        }
    }

    /// The same list, with no item twice.
    const fn distinct(self) -> Self {
        Self {
            distinct: true,
            ..self
        }
    }
}

impl Kind for List {
    type Out<'a> = &'a [Canon];

    fn read<'a>(&self, key: &str, value: &'a Canon) -> Result<Self::Out<'a>, RecordProblem> {
        match value {
            Canon::List(items) => Ok(items.as_slice()),
            _ => Err(wrong(key, "a list")),
        }
    }

    fn shape(&self) -> Shape {
        Shape::List {
            item: Box::new((self.item)()),
            at_least: self.at_least,
            at_most: None,
            distinct: self.distinct,
        }
    }
}

/// A map, read by a form of its own: the function makes the shape of the forms it may
/// take.
struct Map(fn() -> Shape);

impl Kind for Map {
    type Out<'a> = &'a CanonMap;

    fn read<'a>(&self, key: &str, value: &'a Canon) -> Result<Self::Out<'a>, RecordProblem> {
        match value {
            Canon::Map(map) => Ok(map),
            _ => Err(wrong(key, "a map")),
        }
    }

    fn shape(&self) -> Shape {
        (self.0)()
    }
}

/// A text of a form, or null for none.
struct TextOrNull(TextForm);

impl Kind for TextOrNull {
    type Out<'a> = Option<&'a str>;

    fn read<'a>(&self, key: &str, value: &'a Canon) -> Result<Self::Out<'a>, RecordProblem> {
        match value {
            Canon::Null => Ok(None),
            Canon::Str(text) => Ok(Some(text.as_str())),
            _ => Err(wrong(key, "a text or null")),
        }
    }

    fn shape(&self) -> Shape {
        Shape::OneOf(vec![Shape::Text(self.0), Shape::Null])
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

    fn shape(&self) -> Shape {
        Shape::OneOf(vec![WholeNumber::ANY.shape(), Shape::Null])
    }
}

/// A text of a form, or a map of the shape the function makes.
struct TextOrMap {
    text: TextForm,
    map: fn() -> Shape,
}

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

    fn shape(&self) -> Shape {
        Shape::OneOf(vec![Shape::Text(self.text), (self.map)()])
    }
}

/// A version of the interpretation: a whole number, 1 and above, and when it is the one a
/// record leaves out for the first, after the first.
struct Version {
    after_first: bool,
}

impl Version {
    /// Any version, the first included.
    const ANY: Self = Self { after_first: false };

    /// A version after the first: the first is written as no key.
    const AFTER_FIRST: Self = Self { after_first: true };
}

/// The first version, as a whole number: the one every record that names none is of.
fn first_version() -> i64 {
    i64::from(InterpretationVersion::FIRST.get())
}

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

    fn shape(&self) -> Shape {
        let least = first_version() + i64::from(self.after_first);
        Shape::Integer {
            at_least: Some(least),
            at_most: Some(i64::from(u32::MAX)),
        }
    }
}

/// The two versions of an artifact pin, as a map of `space` and `comparison`; when it is
/// the one a record leaves out for the first, not both the first.
struct Versions {
    not_first: bool,
}

impl Versions {
    /// Any two versions, the first of both included.
    const ANY: Self = Self { not_first: false };

    /// Two versions that are not the first of both: the first is written as no key.
    const NOT_FIRST: Self = Self { not_first: true };
}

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

    fn shape(&self) -> Shape {
        let versions = VERSIONS_BRANCH.shape();
        if !self.not_first {
            return versions;
        }
        let first = |spec: &dyn AnyKey| Entry {
            name: Cow::Borrowed(spec.name()),
            presence: Presence::Required,
            shape: Shape::IntegerIs(first_version()),
            about: String::new(),
        };
        let both_first = Shape::Table(Table {
            about: "The first version of both.".to_owned(),
            entries: vec![first(&SPACE_VERSION), first(&COMPARISON_VERSION)],
        });
        Shape::AllOf(vec![versions, Shape::Not(Box::new(both_first))])
    }
}

/// Any value, as it is: what it may be is told by another key of its map. It is a hash
/// or null, and a form tells which.
struct Value;

impl Kind for Value {
    type Out<'a> = &'a Canon;

    fn read<'a>(&self, _key: &str, value: &'a Canon) -> Result<Self::Out<'a>, RecordProblem> {
        Ok(value)
    }

    fn shape(&self) -> Shape {
        Shape::OneOf(vec![Shape::Text(TextForm::Hash), Shape::Null])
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
    /// What a value under the key may be, as far as its kind says it.
    fn shape(&self) -> Shape;
}

impl<K: Kind> AnyKey for KeySpec<K> {
    fn name(&self) -> &'static str {
        self.name
    }

    fn presence(&self) -> Presence {
        self.presence
    }

    fn shape(&self) -> Shape {
        self.kind.shape()
    }
}

/// The keys of one map of a record, closed: the keys of all the forms the map can take
/// at once, the set a map is checked against whole.
struct Form {
    /// What the map is, in a sentence: the text a shape tells of it.
    about: &'static str,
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

/// What one value of what tells the forms apart says of a key of its `Form`, in the place
/// of what the key's own kind says.
enum Says {
    /// The key holds one of these words.
    Words(&'static str, &'static [&'static str]),
    /// The key holds null.
    Null(&'static str),
    /// The key holds a hash.
    Hash(&'static str),
    /// The key is there, though the form may leave it out.
    Needs(&'static str),
    /// The key holds a value of this shape.
    Is(&'static str, fn() -> Shape),
}

impl Says {
    /// The key it says something of.
    fn key(&self) -> &'static str {
        match *self {
            Self::Words(key, _)
            | Self::Null(key)
            | Self::Hash(key)
            | Self::Needs(key)
            | Self::Is(key, _) => key,
        }
    }

    /// Puts what it says in the shape and the presence of the key.
    fn put(&self, shape: &mut Shape, presence: &mut Presence) {
        match self {
            Self::Words(_, words) => {
                *shape = Shape::Words(words.iter().map(|word| Cow::Borrowed(*word)).collect());
            }
            Self::Null(_) => *shape = Shape::Null,
            Self::Hash(_) => *shape = Shape::Text(TextForm::Hash),
            Self::Needs(_) => *presence = Presence::Required,
            Self::Is(_, make) => *shape = make(),
        }
    }
}

/// The form a map takes for one value of what tells its forms apart: its `Form`, less the
/// keys the value does not allow, with what the value says of the others. The map is
/// checked against the whole `Form` first; `refuse` refuses, after that, a key the value
/// does not allow, and `shape` is what a map of this form may hold.
struct Narrowed {
    /// The map the value is of, with every key of every value.
    of: &'static Form,
    /// What the value says of the keys it allows.
    says: &'static [Says],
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

    /// What a map of this form may hold: a closed table of the keys of `of` that the
    /// value allows, each as its kind and what the value says of it tell. The reason a
    /// key is not allowed is told in the table's own words.
    fn shape(&self) -> Shape {
        let allowed = self
            .of
            .keys
            .iter()
            .filter(|key| !self.not_allowed.iter().any(|r| r.key == key.name()));
        let entries = allowed
            .map(|key| {
                let mut shape = key.shape();
                let mut presence = key.presence();
                for says in self.says.iter().filter(|s| s.key() == key.name()) {
                    says.put(&mut shape, &mut presence);
                }
                Entry {
                    name: Cow::Borrowed(key.name()),
                    presence,
                    shape,
                    about: String::new(),
                }
            })
            .collect();
        let mut about = self.of.about.to_owned();
        for refused in self.not_allowed {
            about = format!("{about} It has no `{}`: {}.", refused.key, refused.why);
        }
        Shape::Table(Table { about, entries })
    }
}

/// The shape of a map that is one of these forms.
fn one_of(forms: &[&Narrowed]) -> Shape {
    match forms {
        [only] => only.shape(),
        several => Shape::OneOf(several.iter().map(|form| form.shape()).collect()),
    }
}

/// The version of the canonical form a record is written in.
const V: KeySpec<WholeNumber> = KeySpec::required("v", WholeNumber::is(VERSION));
/// The `kind` of a record, and of every map inside one that is told apart by its kind.
const KIND: KeySpec<Text> = KeySpec::required("kind", Text::ANY);
/// The identity of a record, and of the document a declaration of the same meaning is
/// about.
const ID: KeySpec<Text> = KeySpec::required("id", Text::of(TextForm::Id));
/// Who answers for a record.
const ACTOR: KeySpec<Text> = KeySpec::required("actor", Text::ANY);
/// The optional key of every kind of record that holds who ran the command, when it
/// was not the actor (left out otherwise, so a record of one name has the form, and
/// the hash, a record made before had).
const RAN_BY: KeySpec<Text> = KeySpec::optional("ran_by", Text::ANY);
/// When a record was made.
const AT: KeySpec<WholeNumber> = KeySpec::required("at", WholeNumber::ANY);
/// The reason of a record other than a decision: a text, always.
const REASON: KeySpec<Text> = KeySpec::required("reason", Text::of(TextForm::NonBlank));
/// The reason of a decision: a text, or null for none.
const REASON_OR_NULL: KeySpec<TextOrNull> =
    KeySpec::required(REASON.name, TextOrNull(TextForm::NonBlank));
/// The verb of a decision.
const VERB: KeySpec<Text> = KeySpec::required("verb", Text::ANY);
/// The document a decision is about.
const SUBJECT: KeySpec<Text> = KeySpec::required("subject", Text::of(TextForm::Id));
/// What a declaration of the same meaning is about: a document or an artifact.
const SUBJECT_MAP: KeySpec<Map> = KeySpec::required(SUBJECT.name, Map(same_meaning_subject_shape));
/// What an exemption is about: a document as its identity, or an artifact as a map.
const SUBJECT_TEXT_OR_MAP: KeySpec<TextOrMap> = KeySpec::required(
    SUBJECT.name,
    TextOrMap {
        text: TextForm::Id,
        map: exempt_subject_shape,
    },
);
/// The hash of the document an approval, a denial or a deprecation saw.
const SEEN_HASH: KeySpec<Text> = KeySpec::required("seen", Text::of(TextForm::Hash));
/// What a retirement saw.
const SEEN_MAP: KeySpec<Map> = KeySpec::required(SEEN_HASH.name, Map(seen_shape));
/// The pins of the frame of an approval.
const FRAME: KeySpec<List> = KeySpec::required("frame", List::of(frame_pin_shape));
/// When an approval expires: a whole number, or null for never.
const EXPIRES: KeySpec<WholeNumberOrNull> = KeySpec::required("expires", WholeNumberOrNull);
/// The optional key of an approval that holds its pins of artifacts (left out when
/// there is none, so an approval that stands on no artifact has the first form).
const ARTIFACTS: KeySpec<List> = KeySpec::optional("artifacts", List::of(artifact_pin_shape));
/// The optional key of an approval that holds the [`ContentAddress`] of the approved
/// document's file.
const SEEN_ADDRESS: KeySpec<Text> = KeySpec::optional("seen_address", Text::of(TextForm::Opaque));
/// The optional key of an approval that holds its [`Revision`].
const REVISION: KeySpec<Text> = KeySpec::optional("revision", Text::of(TextForm::Opaque));
/// The book of an exemption, and of the key of a pinned document.
const BOOK: KeySpec<Text> = KeySpec::required("book", Text::ANY);
/// The optional key of a decision and of a declaration of the same meaning of a
/// document that holds the book its document was in when it was made, which who may
/// decide reads (left out when the shelf could not tell one, so a record without it
/// has the form, and the hash, a record made before had).
const BOOK_IF_KNOWN: KeySpec<Text> = KeySpec::optional(BOOK.name, Text::ANY);
/// The key of an approval that holds the version of the interpretation its hashes were
/// made under (left out when it is the first, so a record made before versions existed
/// has the form, and the hash, it had).
const INTERPRETATION: KeySpec<Version> = KeySpec::optional("interpretation", Version::AFTER_FIRST);
/// The same key of an artifact pin: the versions its hash was made under, left out when
/// both are the first.
const PIN_INTERPRETATION: KeySpec<Versions> =
    KeySpec::optional(INTERPRETATION.name, Versions::NOT_FIRST);
/// The decisions a revocation revokes.
const TARGETS: KeySpec<List> = KeySpec::required("targets", List::of(id_shape).at_least(1));
/// The name an artifact moved from.
const FROM: KeySpec<Text> = KeySpec::required("from", Text::ANY);
/// The earlier hashes a declaration of the same meaning names.
const FROM_LIST: KeySpec<List> = KeySpec::required(FROM.name, List::of(hash_shape).at_least(1));
/// The version a declaration of a reinterpretation raises a pin of a document from.
const FROM_VERSION: KeySpec<Version> = KeySpec::required(FROM.name, Version::ANY);
/// The versions a declaration of a reinterpretation raises a pin of an artifact from.
const FROM_VERSIONS: KeySpec<Versions> = KeySpec::required(FROM.name, Versions::ANY);
/// The name an artifact moved to.
const TO: KeySpec<Text> = KeySpec::required("to", Text::ANY);
/// The hash a declaration of the same meaning says means the same.
const TO_HASH: KeySpec<Text> = KeySpec::required(TO.name, Text::of(TextForm::Hash));
/// The version a declaration of a reinterpretation raises a pin of a document to.
const TO_VERSION: KeySpec<Version> = KeySpec::required(TO.name, Version::ANY);
/// The versions a declaration of a reinterpretation raises a pin of an artifact to.
const TO_VERSIONS: KeySpec<Versions> = KeySpec::required(TO.name, Versions::ANY);
/// The space of an artifact in a record made now, and of a declaration of a move.
const SPACE: KeySpec<Text> = KeySpec::required("space", Text::ANY);
/// The name of an artifact in a record made now.
const NAME: KeySpec<Text> = KeySpec::required("name", Text::ANY);
/// The key that names an artifact in a record written before spaces existed.
const PATH: KeySpec<Text> = KeySpec::required("path", Text::ANY);
/// The version of the interpretation of the space of an artifact pin.
const SPACE_VERSION: KeySpec<Version> = KeySpec::required(SPACE.name, Version::ANY);
/// The version of the interpretation of the comparison of an artifact pin.
const COMPARISON_VERSION: KeySpec<Version> = KeySpec::required("comparison", Version::ANY);
/// The entry of a declaration that a pin names.
const LINK: KeySpec<Text> = KeySpec::required("link", Text::ANY);
/// The approval a declaration of a reinterpretation, or a record of its hashes, is of.
const APPROVAL: KeySpec<Text> = KeySpec::required("approval", Text::of(TextForm::Id));
/// The pins of a declaration of a reinterpretation.
const PINS: KeySpec<List> =
    KeySpec::required("pins", List::of(pin_reinterpretation_shape).at_least(1));
/// The entries of a record of the hashes of a reinterpretation.
const RAISED_PINS: KeySpec<List> =
    KeySpec::required(PINS.name, List::of(raised_entry_shape).at_least(1));
/// The declaration of a reinterpretation a record of hashes is of.
const DECLARATION: KeySpec<Text> = KeySpec::required("declaration", Text::of(TextForm::Id));
/// The document a pin is of.
const TARGET: KeySpec<Text> = KeySpec::required("target", Text::of(TextForm::Id));
/// The key of the document a pin of a frame is of.
const KEY_MAP: KeySpec<Map> = KeySpec::required("key", Map(pin_key_shape));
/// The form of the key of a pinned document.
const FORM_MAP: KeySpec<Map> = KeySpec::required("form", Map(key_form_shape));
/// The prefix of a prefixed key.
const PREFIX: KeySpec<Text> = KeySpec::required("prefix", Text::ANY);
/// The tail of a prefixed key.
const TAIL_MAP: KeySpec<Map> = KeySpec::required("tail", Map(tail_shape));
/// The text of a slug, and of the tail of a prefixed key.
const VALUE: KeySpec<Text> = KeySpec::required("value", Text::ANY);
/// What an approval saw of an artifact, and what a retirement saw.
const STATE: KeySpec<Text> = KeySpec::required("state", Text::ANY);
/// The hash of a pinned document, and the hash read where the state says there is one.
const HASH: KeySpec<Text> = KeySpec::required("hash", Text::of(TextForm::Hash));
/// The hash of a pinned artifact and of what a retirement saw: a text or null, as the
/// state says.
const HASH_OR_NULL: KeySpec<Value> = KeySpec::required(HASH.name, Value);
/// The hash an entry of a record of the hashes of a reinterpretation gives when the
/// hash is the one now.
const HASH_IF_NOW: KeySpec<Text> = KeySpec::optional(HASH.name, Text::of(TextForm::Hash));
/// The optional key of a pin, and of what an approval saw of its subject and of an
/// artifact, that holds a [`ContentAddress`] (rule A5).
const ADDRESS: KeySpec<Text> = KeySpec::optional("address", Text::of(TextForm::Opaque));
/// The optional key of an artifact pin that holds the comparison its hash was made
/// with, when it is not `bytes`.
const COMPARE_MAP: KeySpec<Map> = KeySpec::optional("compare", Map(compare_shape));
/// The prefixes of the lines a comparison leaves out.
const IGNORE: KeySpec<List> = KeySpec::required("ignore", List::of(opaque_shape).distinct());
/// What an entry of a record of the hashes of a reinterpretation says of its pin.
const AS: KeySpec<Text> = KeySpec::required("as", Text::ANY);
/// The amendment an approval, a deprecation or a retirement is made within: written
/// only when it is made within one, so a decision made within none keeps its form.
const WITHIN_AMENDMENT: KeySpec<Text> = KeySpec::optional("amendment", Text::of(TextForm::Id));
/// The documents a declaration of an amendment names: one or more, none twice.
const DOCS: KeySpec<List> = KeySpec::required("docs", List::of(id_shape).at_least(1).distinct());

/// The keys of an approval.
const DECISION_APPROVE: Form = Form {
    about: "An approval of a document: what it saw, the pins it stands on, and when it expires.",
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
        &WITHIN_AMENDMENT,
    ],
};

/// The keys of a denial and of a deprecation.
const DECISION_DENY_OR_DEPRECATE: Form = Form {
    about: "A denial or a deprecation of a document: the hash of the document it saw.",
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
        &WITHIN_AMENDMENT,
    ],
};

/// The keys of a retirement.
const DECISION_RETIRE: Form = Form {
    about: "A retirement of a document: what it saw of the document, which may be gone.",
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
        &WITHIN_AMENDMENT,
    ],
};

/// The keys of what a retirement saw.
const SEEN: Form = Form {
    about: "What a retirement saw of the document: its hash, or why there was none.",
    keys: &[&STATE, &HASH_OR_NULL],
};

/// The keys of a pin of the frame of an approval.
const FRAME_PIN: Form = Form {
    about: "A document an approval stands on: the link it was named by, and its hash.",
    keys: &[&LINK, &TARGET, &KEY_MAP, &HASH, &ADDRESS],
};

/// The keys of the key of a pinned document.
const PIN_KEY: Form = Form {
    about: "The key of a pinned document: its book and its form.",
    keys: &[&BOOK, &FORM_MAP],
};

/// The keys of a key that is a slug.
const KEY_SLUG: Form = Form {
    about: "A key that is a slug.",
    keys: &[&KIND, &VALUE],
};

/// The keys of a key that is a prefix and a tail.
const KEY_PREFIXED: Form = Form {
    about: "A key that is a prefix and a tail.",
    keys: &[&KIND, &PREFIX, &TAIL_MAP],
};

/// The keys of the tail of a prefixed key.
const TAIL: Form = Form {
    about: "The tail of a prefixed key: a number or a name, as its text reads.",
    keys: &[&KIND, &VALUE],
};

/// The keys of a pin of an approval of an artifact named by its space and its name.
const ARTIFACT_PIN_SPACED: Form = Form {
    about: "An artifact an approval stands on, named by its space and its name.",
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
    about: "An artifact an approval stands on, named by its path alone (a record written before spaces existed).",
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
    about: "The comparison an artifact pin was made with, when it is not `bytes`.",
    keys: &[&KIND, &IGNORE],
};

/// The keys of the versions of an artifact pin.
const VERSIONS: Form = Form {
    about: "The versions of the interpretation of a space and of a comparison.",
    keys: &[&SPACE_VERSION, &COMPARISON_VERSION],
};

/// The keys of a revocation.
const REVOCATION: Form = Form {
    about: "A revocation of decisions and declarations that it names.",
    keys: &[&V, &KIND, &ID, &TARGETS, &ACTOR, &AT, &REASON, &RAN_BY],
};

/// The keys of a declaration of the same meaning.
const SAME_MEANING: Form = Form {
    about: "A declaration that an edit of a document or of an artifact keeps its meaning.",
    keys: &[
        &V,
        &KIND,
        &ID,
        &SUBJECT_MAP,
        &FROM_LIST,
        &TO_HASH,
        &ACTOR,
        &AT,
        &REASON,
        &RAN_BY,
        &BOOK_IF_KNOWN,
    ],
};

/// The keys of what a declaration of the same meaning of a document is about.
const SUBJECT_DOC: Form = Form {
    about: "A document a declaration of the same meaning is about.",
    keys: &[&KIND, &ID],
};

/// The keys of what a declaration of the same meaning of an artifact is about, named
/// by its space and its name.
const SUBJECT_ARTIFACT_SPACED: Form = Form {
    about: "An artifact a declaration of the same meaning is about, named by its space and its name.",
    keys: &[&KIND, &SPACE, &NAME],
};

/// The keys of what a declaration of the same meaning of an artifact is about, named
/// by its path alone.
const SUBJECT_ARTIFACT_PATH: Form = Form {
    about: "An artifact a declaration of the same meaning is about, named by its path alone.",
    keys: &[&KIND, &PATH],
};

/// The keys of a declaration of a move.
const MOVED: Form = Form {
    about: "A declaration that an artifact moved from one name to another in its space.",
    keys: &[
        &V, &KIND, &ID, &SPACE, &FROM, &TO, &ACTOR, &AT, &REASON, &RAN_BY,
    ],
};

/// The keys of an exemption.
const EXEMPT: Form = Form {
    about: "An exemption, written by a release before 0.6.0: a declaration that a document or an artifact was not expected to be reached by one covering link. It is read and kept as a record, and has no effect on any cover.",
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
    about: "An artifact an exemption is about, named by its space and its name.",
    keys: &[&SPACE, &NAME],
};

/// The keys of the artifact an exemption is about, named by its path alone: checked,
/// and then refused, as an exemption of an artifact is newer than the spaces.
const EXEMPT_SUBJECT_PATH: Form = Form {
    about: "An artifact an exemption is about, named by its path alone: read, and then refused.",
    keys: &[&PATH],
};

/// The keys of a declaration of an amendment.
const AMENDMENT: Form = Form {
    about: "A declaration that a change of approved documents was meant: the documents changed, and why.",
    keys: &[&V, &KIND, &ID, &DOCS, &ACTOR, &AT, &REASON, &RAN_BY],
};

/// The keys of a declaration of a reinterpretation.
const REINTERPRETED: Form = Form {
    about: "A declaration that the pins of an approval are raised from one version of the interpretation to another.",
    keys: &[
        &V, &KIND, &ID, &APPROVAL, &PINS, &ACTOR, &AT, &REASON, &RAN_BY,
    ],
};

/// The keys of a pin of the approval's own document a declaration of a
/// reinterpretation raises.
const PIN_OWN: Form = Form {
    about: "A pin of the approval's own document, raised from one version to another.",
    keys: &[&KIND, &FROM_VERSION, &TO_VERSION],
};

/// The keys of a pin of an upstream document a declaration of a reinterpretation
/// raises.
const PIN_UPSTREAM: Form = Form {
    about: "A pin of an upstream document, raised from one version to another.",
    keys: &[&KIND, &LINK, &TARGET, &FROM_VERSION, &TO_VERSION],
};

/// The keys of a pin of an artifact a declaration of a reinterpretation raises, named
/// by its space and its name.
const PIN_ARTIFACT_SPACED: Form = Form {
    about: "A pin of an artifact named by its space and its name, raised from one pair of versions to another.",
    keys: &[&KIND, &LINK, &FROM_VERSIONS, &TO_VERSIONS, &SPACE, &NAME],
};

/// The keys of a pin of an artifact a declaration of a reinterpretation raises, named
/// by its path alone.
const PIN_ARTIFACT_PATH: Form = Form {
    about: "A pin of an artifact named by its path alone, raised from one pair of versions to another.",
    keys: &[&KIND, &LINK, &FROM_VERSIONS, &TO_VERSIONS, &PATH],
};

/// The keys of a record of the hashes of a reinterpretation.
const REINTERPRETED_HASHES: Form = Form {
    about: "The hashes of the artifacts of a reinterpretation, under the version it raised to.",
    keys: &[
        &V,
        &KIND,
        &ID,
        &DECLARATION,
        &APPROVAL,
        &RAISED_PINS,
        &ACTOR,
        &AT,
        &REASON,
        &RAN_BY,
    ],
};

/// The keys of an entry of a record of the hashes of a reinterpretation, of an artifact
/// named by its space and its name.
const RAISED_ENTRY_SPACED: Form = Form {
    about: "An artifact named by its space and its name, with its hash under the version raised to, or that its pin is the one pinned.",
    keys: &[&LINK, &AS, &SPACE, &NAME, &HASH_IF_NOW, &ADDRESS],
};

/// The keys of an entry of a record of the hashes of a reinterpretation, of an artifact
/// named by its path alone.
const RAISED_ENTRY_PATH: Form = Form {
    about: "An artifact named by its path alone, with its hash under the version raised to, or that its pin is the one pinned.",
    keys: &[&LINK, &AS, &PATH, &HASH_IF_NOW, &ADDRESS],
};

/// What no value of a discriminator refuses.
const ALLOWS_ALL: &[NotAllowed] = &[];

/// What an absent artifact does not have: an address. The one list of it, for both ways
/// the artifact is named.
const ABSENT_PIN_NOT_ALLOWED: &[NotAllowed] = &[NotAllowed {
    key: ADDRESS.name,
    why: "an absent artifact has no address",
}];

/// Why an entry of the one pinned holds neither a hash nor an address.
const PINNED_WHY: &str = "the hash of a pin that is the one pinned is not written again";

/// What an entry that says its pin is the one pinned does not have: the hash is not
/// written again, the hash before the address. The one list of it, for both ways the
/// artifact is named.
const PINNED_ENTRY_NOT_ALLOWED: &[NotAllowed] = &[
    NotAllowed {
        key: HASH_IF_NOW.name,
        why: PINNED_WHY,
    },
    NotAllowed {
        key: ADDRESS.name,
        why: PINNED_WHY,
    },
];

/// A pin of an artifact that was not there: it has no address, and no hash.
const ARTIFACT_PIN_ABSENT: Narrowed = Narrowed {
    of: &ARTIFACT_PIN_SPACED,
    says: &[
        Says::Words(STATE.name, &[ArtifactSeenState::Absent.as_str()]),
        Says::Null(HASH.name),
    ],
    not_allowed: ABSENT_PIN_NOT_ALLOWED,
};

/// A pin of an artifact that was not there, named by its path alone.
const ARTIFACT_PIN_ABSENT_PATH: Narrowed = Narrowed {
    of: &ARTIFACT_PIN_PATH,
    says: ARTIFACT_PIN_ABSENT.says,
    not_allowed: ABSENT_PIN_NOT_ALLOWED,
};

/// A pin of an artifact that was there: its hash, named by its space and its name.
const ARTIFACT_PIN_PRESENT: Narrowed = Narrowed {
    of: &ARTIFACT_PIN_SPACED,
    says: &[
        Says::Words(STATE.name, &[ArtifactSeenState::Present.as_str()]),
        Says::Hash(HASH.name),
    ],
    not_allowed: ALLOWS_ALL,
};

/// A pin of an artifact that was there, named by its path alone.
const ARTIFACT_PIN_PRESENT_PATH: Narrowed = Narrowed {
    of: &ARTIFACT_PIN_PATH,
    says: ARTIFACT_PIN_PRESENT.says,
    not_allowed: ALLOWS_ALL,
};

/// A declaration of the same meaning of an artifact: an artifact is of no book, so the
/// declaration names none.
const SAME_MEANING_ARTIFACT: Narrowed = Narrowed {
    of: &SAME_MEANING,
    says: &[
        Says::Words(KIND.name, &[RecordKind::SameMeaning.as_str()]),
        Says::Is(SUBJECT.name, same_meaning_artifact_shape),
    ],
    not_allowed: &[NotAllowed {
        key: BOOK_IF_KNOWN.name,
        why: "an artifact is of no book",
    }],
};

/// A declaration of the same meaning of a document.
const SAME_MEANING_DOC: Narrowed = Narrowed {
    of: &SAME_MEANING,
    says: &[
        Says::Words(KIND.name, &[RecordKind::SameMeaning.as_str()]),
        Says::Is(SUBJECT.name, same_meaning_doc_shape),
    ],
    not_allowed: ALLOWS_ALL,
};

/// An entry of a record of the hashes of a reinterpretation that says its pin is the
/// one pinned: the hash is not written again, the hash before the address.
const RAISED_ENTRY_PINNED: Narrowed = Narrowed {
    of: &RAISED_ENTRY_SPACED,
    says: &[Says::Words(AS.name, &[RaisedAs::Pinned.as_str()])],
    not_allowed: PINNED_ENTRY_NOT_ALLOWED,
};

/// The same, for an artifact named by its path alone.
const RAISED_ENTRY_PINNED_PATH: Narrowed = Narrowed {
    of: &RAISED_ENTRY_PATH,
    says: RAISED_ENTRY_PINNED.says,
    not_allowed: PINNED_ENTRY_NOT_ALLOWED,
};

/// An entry that says its pin is the hash it has now: the hash is there.
const RAISED_ENTRY_NOW: Narrowed = Narrowed {
    of: &RAISED_ENTRY_SPACED,
    says: &[
        Says::Words(AS.name, &[RaisedAs::Now.as_str()]),
        Says::Needs(HASH.name),
    ],
    not_allowed: ALLOWS_ALL,
};

/// The same, for an artifact named by its path alone.
const RAISED_ENTRY_NOW_PATH: Narrowed = Narrowed {
    of: &RAISED_ENTRY_PATH,
    says: RAISED_ENTRY_NOW.says,
    not_allowed: ALLOWS_ALL,
};

/// The forms of a record, one for each value of what tells them apart: its `kind`, and
/// for a decision its `verb`. A map of a record is of one of these.
const RECORD_FORMS: &[&Narrowed] = &[
    &Narrowed {
        of: &DECISION_APPROVE,
        says: &[
            Says::Words(KIND.name, &[RecordKind::Decision.as_str()]),
            Says::Words(VERB.name, &[Verb::Approve.as_str()]),
        ],
        not_allowed: ALLOWS_ALL,
    },
    &DECISION_DENY,
    &Narrowed {
        of: &DECISION_DENY_OR_DEPRECATE,
        says: &[
            Says::Words(KIND.name, &[RecordKind::Decision.as_str()]),
            Says::Words(VERB.name, &[Verb::Deprecate.as_str()]),
        ],
        not_allowed: ALLOWS_ALL,
    },
    &Narrowed {
        of: &DECISION_RETIRE,
        says: &[
            Says::Words(KIND.name, &[RecordKind::Decision.as_str()]),
            Says::Words(VERB.name, &[Verb::Retire.as_str()]),
        ],
        not_allowed: ALLOWS_ALL,
    },
    &Narrowed {
        of: &REVOCATION,
        says: &[Says::Words(KIND.name, &[RecordKind::Revocation.as_str()])],
        not_allowed: ALLOWS_ALL,
    },
    &SAME_MEANING_DOC,
    &SAME_MEANING_ARTIFACT,
    &Narrowed {
        of: &MOVED,
        says: &[Says::Words(KIND.name, &[RecordKind::Moved.as_str()])],
        not_allowed: ALLOWS_ALL,
    },
    &Narrowed {
        of: &EXEMPT,
        says: &[Says::Words(KIND.name, &[RecordKind::Exempt.as_str()])],
        not_allowed: ALLOWS_ALL,
    },
    &Narrowed {
        of: &REINTERPRETED,
        says: &[Says::Words(
            KIND.name,
            &[RecordKind::Reinterpreted.as_str()],
        )],
        not_allowed: ALLOWS_ALL,
    },
    &Narrowed {
        of: &REINTERPRETED_HASHES,
        says: &[Says::Words(
            KIND.name,
            &[RecordKind::ReinterpretedHashes.as_str()],
        )],
        not_allowed: ALLOWS_ALL,
    },
    &Narrowed {
        of: &AMENDMENT,
        says: &[Says::Words(KIND.name, &[RecordKind::Amendment.as_str()])],
        not_allowed: ALLOWS_ALL,
    },
];

/// A denial: it is made within no amendment, so it names none.
const DECISION_DENY: Narrowed = Narrowed {
    of: &DECISION_DENY_OR_DEPRECATE,
    says: &[
        Says::Words(KIND.name, &[RecordKind::Decision.as_str()]),
        Says::Words(VERB.name, &[Verb::Deny.as_str()]),
    ],
    not_allowed: &[NotAllowed {
        key: WITHIN_AMENDMENT.name,
        why: "a denial is made within no amendment",
    }],
};

/// The versions of the interpretation of a space and of a comparison.
const VERSIONS_BRANCH: Narrowed = Narrowed {
    of: &VERSIONS,
    says: &[],
    not_allowed: ALLOWS_ALL,
};

/// What a record of the ledger may hold, as a shape: a map of one of the forms of a
/// record, told apart by its `kind`, and for a decision by its `verb`.
///
/// It is made from the tables the reader and the writer of a record use, so a record the
/// shape takes is one the reader reads as far as a shape can say it. What it cannot say
/// is the reader's: the order of the `ignore` of a comparison, the invariants of a
/// decision or of a declaration, a `ran_by` that is the actor, the grammar of a name, of
/// a key and of an actor, and a number that is not whole. A record that is not of this
/// shape is broken, or written by a newer whyshelf when it holds a key, a word, a version
/// or a hash scheme that this one does not know.
pub fn record_shape() -> FileShape {
    FileShape {
        writer: Writer::Whyshelf,
        shape: one_of(RECORD_FORMS),
    }
}

/// An item that is an identity.
fn id_shape() -> Shape {
    Shape::Text(TextForm::Id)
}

/// An item that is a hash.
fn hash_shape() -> Shape {
    Shape::Text(TextForm::Hash)
}

/// An item that is an opaque value.
fn opaque_shape() -> Shape {
    Shape::Text(TextForm::Opaque)
}

/// A pin of the frame of an approval.
const FRAME_PIN_FORM: Narrowed = Narrowed {
    of: &FRAME_PIN,
    says: &[],
    not_allowed: ALLOWS_ALL,
};

/// The key of a pinned document.
const PIN_KEY_FORM: Narrowed = Narrowed {
    of: &PIN_KEY,
    says: &[],
    not_allowed: ALLOWS_ALL,
};

/// A key that is a slug.
const KEY_SLUG_FORM: Narrowed = Narrowed {
    of: &KEY_SLUG,
    says: &[Says::Words(KIND.name, &[KeyFormKind::Slug.as_str()])],
    not_allowed: ALLOWS_ALL,
};

/// A key that is a prefix and a tail.
const KEY_PREFIXED_FORM: Narrowed = Narrowed {
    of: &KEY_PREFIXED,
    says: &[Says::Words(KIND.name, &[KeyFormKind::Prefixed.as_str()])],
    not_allowed: ALLOWS_ALL,
};

/// The tail of a prefixed key: a number or a name.
const TAIL_FORM: Narrowed = Narrowed {
    of: &TAIL,
    says: &[Says::Words(
        KIND.name,
        &[TailKind::Number.as_str(), TailKind::Name.as_str()],
    )],
    not_allowed: ALLOWS_ALL,
};

/// A pin of the frame of an approval.
fn frame_pin_shape() -> Shape {
    one_of(&[&FRAME_PIN_FORM])
}

/// The key of a pinned document.
fn pin_key_shape() -> Shape {
    one_of(&[&PIN_KEY_FORM])
}

/// The form of the key of a pinned document: a slug, or a prefix and a tail.
fn key_form_shape() -> Shape {
    one_of(&[&KEY_SLUG_FORM, &KEY_PREFIXED_FORM])
}

/// The tail of a prefixed key: a number or a name.
fn tail_shape() -> Shape {
    one_of(&[&TAIL_FORM])
}

/// A pin of an artifact of an approval: there or not, named by its space and its name or
/// by its path alone.
fn artifact_pin_shape() -> Shape {
    one_of(&[
        &ARTIFACT_PIN_PRESENT,
        &ARTIFACT_PIN_PRESENT_PATH,
        &ARTIFACT_PIN_ABSENT,
        &ARTIFACT_PIN_ABSENT_PATH,
    ])
}

/// A comparison that counts lines, leaving out the lines that start with a prefix.
const COMPARE_LINES: Narrowed = Narrowed {
    of: &COMPARE,
    says: &[Says::Words(KIND.name, &[ComparisonKind::Lines.word()])],
    not_allowed: ALLOWS_ALL,
};

/// A comparison of whether the artifact is there, which leaves out no line.
const COMPARE_PRESENCE: Narrowed = Narrowed {
    of: &COMPARE,
    says: &[
        Says::Words(KIND.name, &[ComparisonKind::Presence.word()]),
        Says::Is(IGNORE.name, nothing_to_ignore),
    ],
    not_allowed: ALLOWS_ALL,
};

/// The comparison of an artifact pin, when it is not `bytes`: `lines` with the prefixes
/// it leaves out, or `presence` with none.
fn compare_shape() -> Shape {
    one_of(&[&COMPARE_LINES, &COMPARE_PRESENCE])
}

/// The prefixes of the lines a `presence` comparison leaves out: none.
fn nothing_to_ignore() -> Shape {
    Shape::List {
        item: Box::new(opaque_shape()),
        at_least: 0,
        at_most: Some(0),
        distinct: false,
    }
}

/// What a retirement saw of a document that is there: its hash.
const SEEN_AT_FORM: Narrowed = Narrowed {
    of: &SEEN,
    says: &[
        Says::Words(STATE.name, &[SeenState::At.as_str()]),
        Says::Hash(HASH.name),
    ],
    not_allowed: ALLOWS_ALL,
};

/// What a retirement saw of a document that is not there to be read: no hash.
const SEEN_NOT_FORM: Narrowed = Narrowed {
    of: &SEEN,
    says: &[
        Says::Words(
            STATE.name,
            &[
                SeenState::Invalid.as_str(),
                SeenState::Gone.as_str(),
                SeenState::Unknown.as_str(),
            ],
        ),
        Says::Null(HASH.name),
    ],
    not_allowed: ALLOWS_ALL,
};

/// What a retirement saw: a hash, or why there was none, with no hash.
fn seen_shape() -> Shape {
    one_of(&[&SEEN_AT_FORM, &SEEN_NOT_FORM])
}

/// A document a declaration of the same meaning is about.
const SUBJECT_DOC_FORM: Narrowed = Narrowed {
    of: &SUBJECT_DOC,
    says: &[Says::Words(KIND.name, &[SubjectKind::Doc.as_str()])],
    not_allowed: ALLOWS_ALL,
};

/// What an artifact a declaration of the same meaning is about says of its `kind`.
const SUBJECT_ARTIFACT_SAYS: &[Says] = &[Says::Words(KIND.name, &[SubjectKind::Artifact.as_str()])];

/// An artifact a declaration of the same meaning is about, named by its space and its
/// name.
const SUBJECT_ARTIFACT_SPACED_FORM: Narrowed = Narrowed {
    of: &SUBJECT_ARTIFACT_SPACED,
    says: SUBJECT_ARTIFACT_SAYS,
    not_allowed: ALLOWS_ALL,
};

/// An artifact a declaration of the same meaning is about, named by its path alone.
const SUBJECT_ARTIFACT_PATH_FORM: Narrowed = Narrowed {
    of: &SUBJECT_ARTIFACT_PATH,
    says: SUBJECT_ARTIFACT_SAYS,
    not_allowed: ALLOWS_ALL,
};

/// A document a declaration of the same meaning is about.
fn same_meaning_doc_shape() -> Shape {
    one_of(&[&SUBJECT_DOC_FORM])
}

/// An artifact a declaration of the same meaning is about, named by its space and its
/// name or by its path alone.
fn same_meaning_artifact_shape() -> Shape {
    one_of(&[&SUBJECT_ARTIFACT_SPACED_FORM, &SUBJECT_ARTIFACT_PATH_FORM])
}

/// What a declaration of the same meaning is about: a document or an artifact.
fn same_meaning_subject_shape() -> Shape {
    one_of(&[
        &SUBJECT_DOC_FORM,
        &SUBJECT_ARTIFACT_SPACED_FORM,
        &SUBJECT_ARTIFACT_PATH_FORM,
    ])
}

/// An artifact an exemption is about: named by its space and its name.
const EXEMPT_SUBJECT_FORM: Narrowed = Narrowed {
    of: &EXEMPT_SUBJECT_SPACED,
    says: &[],
    not_allowed: ALLOWS_ALL,
};

/// An artifact an exemption is about: named by its space and its name.
fn exempt_subject_shape() -> Shape {
    one_of(&[&EXEMPT_SUBJECT_FORM])
}

/// A pin of the approval's own document a declaration of a reinterpretation raises.
const PIN_OWN_FORM: Narrowed = Narrowed {
    of: &PIN_OWN,
    says: &[Says::Words(KIND.name, &[PinKind::Own.as_str()])],
    not_allowed: ALLOWS_ALL,
};

/// A pin of an upstream document a declaration of a reinterpretation raises.
const PIN_UPSTREAM_FORM: Narrowed = Narrowed {
    of: &PIN_UPSTREAM,
    says: &[Says::Words(KIND.name, &[PinKind::Upstream.as_str()])],
    not_allowed: ALLOWS_ALL,
};

/// What a pin of an artifact a declaration of a reinterpretation raises says of its
/// `kind`.
const PIN_ARTIFACT_SAYS: &[Says] = &[Says::Words(KIND.name, &[PinKind::Artifact.as_str()])];

/// A pin of an artifact a declaration of a reinterpretation raises, named by its space
/// and its name.
const PIN_ARTIFACT_SPACED_FORM: Narrowed = Narrowed {
    of: &PIN_ARTIFACT_SPACED,
    says: PIN_ARTIFACT_SAYS,
    not_allowed: ALLOWS_ALL,
};

/// A pin of an artifact a declaration of a reinterpretation raises, named by its path
/// alone.
const PIN_ARTIFACT_PATH_FORM: Narrowed = Narrowed {
    of: &PIN_ARTIFACT_PATH,
    says: PIN_ARTIFACT_SAYS,
    not_allowed: ALLOWS_ALL,
};

/// A pin a declaration of a reinterpretation raises: of the approval's own document, of
/// an upstream document, or of an artifact.
fn pin_reinterpretation_shape() -> Shape {
    one_of(&[
        &PIN_OWN_FORM,
        &PIN_UPSTREAM_FORM,
        &PIN_ARTIFACT_SPACED_FORM,
        &PIN_ARTIFACT_PATH_FORM,
    ])
}

/// An entry of a record of the hashes of a reinterpretation: the pin is the one pinned,
/// or it has the hash it has now.
fn raised_entry_shape() -> Shape {
    one_of(&[
        &RAISED_ENTRY_PINNED,
        &RAISED_ENTRY_PINNED_PATH,
        &RAISED_ENTRY_NOW,
        &RAISED_ENTRY_NOW_PATH,
    ])
}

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
        Amendment => "amendment",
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
            Self::Amendment(a) => amendment_canon(a),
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
            Some(RecordKind::Amendment) => amendment_from(map).map(Self::Amendment),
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
            amendment: _,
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
        DecisionVerb::Deny { seen } | DecisionVerb::Deprecate { seen, .. } => {
            SEEN_HASH.put(&mut entries, Canon::str(seen.to_string()));
        }
        DecisionVerb::Retire { seen, .. } => SEEN_MAP.put(&mut entries, seen_canon(seen)),
    }
    let book = d.book().map(BookName::as_str);
    push_opaque(&mut entries, &BOOK_IF_KNOWN, book);
    if let Some(amendment) = d.amendment() {
        WITHIN_AMENDMENT.put(&mut entries, Canon::str(amendment.to_string()));
    }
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
    if verb == Verb::Deny {
        DECISION_DENY.refuse(map)?;
    }

    let Common { id, by, at, reason } = read_common(map, optional_reason)?;
    let subject = doc_id(map, &SUBJECT)?;
    let amendment = WITHIN_AMENDMENT
        .read_optional(map)?
        .map(|raw| judgement_id_of(raw, WITHIN_AMENDMENT.name))
        .transpose()?;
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
                amendment,
            }
        }
        Verb::Deny => DecisionVerb::Deny {
            seen: doc_hash(map, &SEEN_HASH)?,
        },
        Verb::Deprecate => DecisionVerb::Deprecate {
            seen: doc_hash(map, &SEEN_HASH)?,
            amendment,
        },
        Verb::Retire => DecisionVerb::Retire {
            seen: seen_from(SEEN_MAP.read(map)?)?,
            amendment,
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

fn amendment_canon(a: &Amendment) -> Canon {
    let kind = Canon::str(RecordKind::Amendment.as_str());
    let docs = Canon::list(a.docs.iter().map(|doc| Canon::str(doc.to_string())));
    let mut entries = Vec::new();
    V.put(&mut entries, Canon::Int(VERSION));
    KIND.put(&mut entries, kind);
    ID.put(&mut entries, Canon::str(a.id.to_string()));
    DOCS.put(&mut entries, docs);
    AT.put(&mut entries, Canon::Int(a.at.millis()));
    REASON.put(&mut entries, Canon::str(a.reason.as_str()));
    push_attribution(&mut entries, &a.by);
    Canon::map(entries)
}

/// A declaration of an amendment: its `docs` are one or more identities of documents,
/// none twice.
fn amendment_from(map: &CanonMap) -> Result<Amendment, RecordProblem> {
    AMENDMENT.exact(map)?;
    let Common { id, by, at, reason } = read_common(map, required_reason)?;
    let written = DOCS
        .read(map)?
        .iter()
        .map(|c| match c {
            Canon::Str(s) => s.parse::<DocId>().map_err(|e| bad(DOCS.name, e)),
            _ => Err(wrong(DOCS.name, "a list of texts")),
        })
        .collect::<Result<Vec<DocId>, _>>()?;
    let count = written.len();
    let docs: BTreeSet<DocId> = written.into_iter().collect();
    if docs.len() != count {
        return Err(RecordProblem::DocsRepeated);
    }
    let docs = NonEmptySet::from_set(docs).map_err(|_| RecordProblem::EmptyDocs)?;
    Ok(Amendment {
        id,
        docs,
        by,
        at,
        reason,
    })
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
    TO_HASH.put(&mut entries, to);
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
                to: doc_hash(map, &TO_HASH)?,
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
                to: artifact_hash_of(TO_HASH.read(map)?, TO_HASH.name)?,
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
    RAISED_PINS.put(&mut entries, pins);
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
    let pins = RAISED_PINS
        .read(map)?
        .iter()
        .map(raised_entry_from)
        .collect::<Result<Vec<_>, _>>()?;
    let pins = NonEmptyVec::from_vec(pins)
        .map_err(|_| wrong(RAISED_PINS.name, "a list of one entry or more"))?;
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
#[path = "canon_shape_tests.rs"]
mod shape_tests;
#[cfg(test)]
#[path = "canon_tables_tests.rs"]
mod tables_tests;
