//! What a document links to outside the documents: an *artifact*, a name in a
//! *space*.
//!
//! A document may stand on such a thing (`depends`) or point at it (`informs`), as it
//! does on another document. What an approval wants to keep of it is the same as of
//! an upstream document: *what it was when the approval was made*, so that a later
//! change makes the approval stale.
//!
//! The model knows no kind of artifact. A [`Space`] is only a name to it (a book
//! declares one per link to artifacts), and an [`ArtifactName`] is opaque: which texts
//! are names of a space, and what a name comes to now, is the answer of the space's
//! adapter, through a port of the application. Every space goes through the same
//! values and rules.
//!
//! | value | what it is | who makes it |
//! |---|---|---|
//! | [`Space`] | the name of a space of names | a book's declaration of a link, checked against the spaces the adapters offer |
//! | [`KnownSpaces`], [`SpaceStanding`] | the spaces the adapters offer and the spaces kept for later (each with what it is kept for), and where one space stands among them: offered, kept, or neither | the adapters, through [`ArtifactSource::spaces`](crate::app::shelf::ArtifactSource::spaces) |
//! | [`ArtifactName`] | a name in a space, as a link writes it; opaque | the build, from the text written (rule A1) |
//! | [`ArtifactReading`] | the adapter's answer for one name: there (a hash per comparison asked, an address?), absent, cannot tell now (why), or not a name of the space (why) | the adapter, through [`ArtifactReading::of_bytes`] and its siblings |
//! | [`Artifact`] | a space, a name, and whether the thing is there now with which [`ArtifactHash`], absent, or unknown | the build of a shelf, from an [`ArtifactReading`] |
//! | [`ArtifactSeen`] | what an approval can pin of a name: there with a hash, or absent; a name that cannot be told is not one, and is told apart from both in one place, `ArtifactState::told` | the split of an [`ArtifactState`] (`told`), and what a pin kept of a name |
//! | [`ArtifactHash`] | the hash of the content as its link's [`Comparison`] counts it: the only thing freshness compares (A3, A4) | [`Comparison::fingerprint`], over the bytes the adapter read |
//! | [`Comparison`] | what counts: that the thing is there, every byte, or the lines with their white space collapsed, without blank lines and without the lines a prefix marks | a book's declaration of the link; kept in each pin |
//! | [`NamePrefix`], [`PrefixMove`] | a prefix of names as a person writes it, opaque like a name, and the move of every name under one prefix to the same name under another | the command line |
//! | [`Renamed`], [`SpacePrefixes`], [`PrefixAnswers`] | what a space's adapter says of a prefix move: per name, the same name under the new prefix, outside, or unbuildable (why); per space, whether the prefix is one of its names | the adapter, by its own grammar of names |
//! | [`ContentAddress`] | where the content can be read back later; opaque, only compared | an adapter, after its own check ([`ContentAddress::from_validated`], A7) |
//! | [`Revision`] | one point of the project's history, kept as a hint; opaque | the same ([`Revision::from_validated`]) |
//! | [`Selection`], [`SelectionCheck`], [`NameListing`], [`Listings`], [`Completeness`], [`ListedNames`] | which names of a space a link expects to be reached, as a link declares them (opaque), what the adapter says of it, the names it lists, and how complete the listing is; read only through [`ListedNames::of`] (page of the module `listing`) | the declaration of a link; the adapter ([`NameList`](crate::app::shelf::NameList)) |
//! | [`Vouched`], [`VouchedSpaces`], [`NotAVouch`], [`VouchCheck`] | the macros a project vouches for in a space, as the declaration writes them (opaque), and what the adapter says of them; given to every ask that reads a name (page of the module `vouch`) | the declaration (`[space.<space>]`); the adapter ([`SpaceVouch`](crate::app::shelf::SpaceVouch)) |
//!
//! ```text
//!   Shelf::artifact_asks ──► ArtifactAsks (space -> name -> comparisons)
//!   adapter of the space ──► ArtifactReading: present (a hash per comparison, address?)
//!                                             | absent | cannot tell (why) | not a name (why)
//!                        │
//!   Shelf::build ────────┴──► Artifact { space, name, ArtifactState }   (not a name: the
//!                                                                       document is invalid)
//!   frame_approve ──────────► ArtifactPin { link, space, name, PinnedArtifact, Comparison }
//!                              (refused when a name cannot be told now)
//!   assess ─────────────────► compares ArtifactHash of one comparison only; addresses never
//!                              count; a name that cannot be told now is a notice
//! ```
//!
//! # Opaque values
//!
//! A [`ContentAddress`] and a [`Revision`] have no form the domain knows: an adapter
//! checks the text it read against its own rules and only then makes
//! one with `from_validated`, which checks the weakest rules only (not empty, no
//! white space, no control character). The domain compares and shows them and never
//! reads through them; reading content back is a port of the application.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::num::NonZeroU32;

use thiserror::Error;

use crate::domain::canon::Canon;
use crate::domain::hash::{ContentHash, HashKind};
use crate::domain::location::RelPath;
use crate::domain::nonempty::{CONTROL, NonBlank, NonEmptySet, WHITE_SPACE};

use super::schema::{Words, find_word};

/// The name of a space of names outside the documents, such as `file`.
///
/// A space is only a name to the domain: what its names are, and what each comes to,
/// is its adapter's. A declaration names the space of each link to artifacts, and
/// [`Schema::validate`](super::schema::Schema::validate) refuses one that no adapter
/// offers and one that is kept for later ([`KnownSpaces`]); there is no space a link
/// has when it names none.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Space(String);

/// The most characters a [`Space`] has.
pub const SPACE_MAX: usize = 40;

impl Space {
    /// A space: a lowercase ASCII letter, then lowercase ASCII letters, digits and
    /// `-`, at most [`SPACE_MAX`] characters.
    pub fn new(text: &str) -> Result<Self, SpaceProblem> {
        let mut chars = text.chars();
        let first = chars.next().is_some_and(|c| c.is_ascii_lowercase());
        let rest = chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if first && rest && text.len() <= SPACE_MAX {
            Ok(Self(text.to_owned()))
        } else {
            Err(SpaceProblem {
                found: text.to_owned(),
            })
        }
    }

    /// The name of the space.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Space {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A text that is no [`Space`].
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error(
    "`{found}` is no space: a lowercase letter, then lowercase letters, digits and `-`, at most {SPACE_MAX}"
)]
pub struct SpaceProblem {
    /// What was written.
    pub found: String,
}

/// The spaces the adapters answer for: those they offer, and those kept for later,
/// which nothing reads yet, each with what it is kept for. A space is never both.
///
/// It is the one value that says which spaces a declaration may name
/// ([`KnownSpaces::standing`] decides, once, whether a space is offered, kept for
/// later or neither), so that a space kept for later is refused by a word of its own
/// and is never taken for one that does not exist.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KnownSpaces {
    offered: BTreeSet<Space>,
    reserved: BTreeMap<Space, NonBlank>,
}

/// Where a space stands among [`KnownSpaces`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceStanding<'k> {
    /// An adapter offers it.
    Offered,
    /// It is kept for later: nothing reads it yet.
    Reserved {
        /// What it is kept for.
        held_for: &'k NonBlank,
    },
    /// It is neither offered nor kept.
    Unknown,
}

impl KnownSpaces {
    /// The spaces `offered`, and those `reserved` with what each is kept for; the
    /// first space that is both is the error.
    pub fn new(
        offered: BTreeSet<Space>,
        reserved: BTreeMap<Space, NonBlank>,
    ) -> Result<Self, Space> {
        match reserved.keys().find(|space| offered.contains(*space)) {
            Some(both) => Err(both.clone()),
            None => Ok(Self { offered, reserved }),
        }
    }

    /// The spaces an adapter offers.
    pub fn offered(&self) -> &BTreeSet<Space> {
        &self.offered
    }

    /// The spaces kept for later, each with what it is kept for, in the order of the
    /// spaces.
    pub fn reserved(&self) -> std::collections::btree_map::Iter<'_, Space, NonBlank> {
        self.reserved.iter()
    }

    /// Where `space` stands: offered, kept for later (with what for), or neither. The
    /// one place the question is answered.
    pub fn standing(&self, space: &Space) -> SpaceStanding<'_> {
        if self.offered.contains(space) {
            SpaceStanding::Offered
        } else if let Some(held_for) = self.reserved.get(space) {
            SpaceStanding::Reserved { held_for }
        } else {
            SpaceStanding::Unknown
        }
    }
}

impl From<BTreeSet<Space>> for KnownSpaces {
    /// The spaces `offered`, and none kept for later.
    fn from(offered: BTreeSet<Space>) -> Self {
        Self {
            offered,
            reserved: BTreeMap::new(),
        }
    }
}

/// A name in a space, as a link to artifacts writes it.
///
/// Opaque: the domain checks only what every name has (not empty, no control
/// character, at most [`NAME_MAX`] bytes) and compares it as written. Whether a text
/// is a name of its space is the answer of the space's adapter
/// ([`ArtifactReading::not_a_name`]).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ArtifactName(String);

/// The most bytes an [`ArtifactName`] has.
pub const NAME_MAX: usize = 4096;

impl ArtifactName {
    /// A name, as above.
    pub fn new(text: &str) -> Result<Self, ArtifactNameProblem> {
        if text.is_empty() {
            return Err(ArtifactNameProblem::Empty);
        }
        if text.len() > NAME_MAX {
            return Err(ArtifactNameProblem::TooLong { bytes: text.len() });
        }
        if text.chars().any(char::is_control) {
            return Err(ArtifactNameProblem::ControlChar);
        }
        Ok(Self(text.to_owned()))
    }

    /// The name as written.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ArtifactName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::str::FromStr for ArtifactName {
    type Err = ArtifactNameProblem;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::new(text)
    }
}

/// Why a text is no [`ArtifactName`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ArtifactNameProblem {
    /// The text is empty.
    #[error("a name is not empty")]
    Empty,
    /// The text is longer than a name can be.
    #[error("a name has at most {NAME_MAX} bytes, and this has {bytes}")]
    TooLong {
        /// How many bytes it has.
        bytes: usize,
    },
    /// The text holds a control character.
    #[error("a name holds no control character")]
    ControlChar,
}

/// One artifact: a name in a space. The same name in two spaces is two artifacts.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ArtifactKey {
    space: Space,
    name: ArtifactName,
}

impl ArtifactKey {
    /// The name `name` in the space `space`.
    pub fn new(space: Space, name: ArtifactName) -> Self {
        Self { space, name }
    }

    /// The space.
    pub fn space(&self) -> &Space {
        &self.space
    }

    /// The name.
    pub fn name(&self) -> &ArtifactName {
        &self.name
    }
}

impl fmt::Display for ArtifactKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "`{}` in `{}`", self.name, self.space)
    }
}

/// The hash of the content of an artifact: what an approval pins and what freshness
/// compares.
///
/// It is made by [`Comparison::fingerprint`] from the bytes an adapter read: which
/// part of them counts is the link's comparison, a value of the domain, and two
/// hashes are compared only when they were made with the same one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ArtifactHash(ContentHash);

impl ArtifactHash {
    /// The hash of these bytes, under its own [`HashKind`], so it never equals the
    /// hash of a document for the same bytes.
    pub(crate) fn of_content(bytes: &[u8]) -> Self {
        Self(ContentHash::of_bytes(HashKind::ShelfArtifact, bytes))
    }

    /// The hash a record of the ledger kept: only where a record is read back.
    pub(super) fn restore(hash: ContentHash) -> Self {
        Self(hash)
    }

    /// The digest.
    pub fn hash(&self) -> &ContentHash {
        &self.0
    }
}

impl fmt::Display for ArtifactHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

/// What of an artifact a link to it compares: the one place the hash of an artifact
/// is made.
///
/// A book declares it per link to artifacts (`compare` in the declaration), and an
/// approval keeps it with each artifact it pins, so the hash pinned and the hash now
/// are always made the same way. The adapter reads the bytes and asks
/// [`Comparison::fingerprint`]; which part of them counts is decided here, as a
/// value, and not by the adapter.
///
/// | comparison | what counts | what a change of it does not see |
/// |---|---|---|
/// | `Bytes` (the default) | every byte | nothing |
/// | `Lines` | the lines, each with its white space collapsed, without blank lines and without the lines that start with one of `ignore` | indentation, spacing, blank lines, and the lines it ignores (such as `//` comments) |
/// | `Presence` | only that the artifact is there | every change of its content |
///
/// `Lines` reads the bytes as UTF-8, each byte that is not UTF-8 kept as its value
/// (`\xNN`), so no change of such a byte is lost; a line ends at `\n`, `\r\n` or a
/// lone `\r`. It knows no language: a prefix is compared with the start of the line after its white
/// space, so `//` ignores `// a`, `/// a` and `//! a`, and not `x // a`. Its hashes
/// are of another [`HashKind`] and cover the prefixes, so they never equal a hash of
/// the bytes, nor one made with other prefixes. `Presence` has one hash, of a
/// [`HashKind`] of its own, for every artifact that is there: an artifact that came
/// or went is told, an edit is not.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Comparison {
    /// Every byte.
    #[default]
    Bytes,
    /// The lines, as above.
    Lines {
        /// The prefixes of the lines left out.
        ignore: BTreeSet<LinePrefix>,
    },
    /// Only that the artifact is there.
    Presence,
}

impl Comparison {
    /// The hash of `bytes` as this comparison counts them.
    pub fn fingerprint(&self, bytes: &[u8]) -> ArtifactHash {
        match self {
            Self::Bytes => ArtifactHash::of_content(bytes),
            Self::Lines { ignore } => {
                let text = text_of(bytes);
                let lines = text
                    .split(['\n', '\r'])
                    .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
                    .filter(|line| !line.is_empty())
                    .filter(|line| !ignore.iter().any(|p| line.starts_with(p.as_str())))
                    .map(Canon::str);
                let canon = Canon::map([
                    (
                        "ignore",
                        Canon::list(ignore.iter().map(|p| Canon::str(p.as_str()))),
                    ),
                    ("lines", Canon::list(lines)),
                ]);
                ArtifactHash(ContentHash::of(HashKind::ShelfArtifactLines, &canon))
            }
            Self::Presence => ArtifactHash(ContentHash::of(
                HashKind::ShelfArtifactPresence,
                &Canon::str(ComparisonKind::Presence.word()),
            )),
        }
    }

    /// The kind of the comparison, without its prefixes.
    pub fn kind(&self) -> ComparisonKind {
        match self {
            Self::Bytes => ComparisonKind::Bytes,
            Self::Lines { .. } => ComparisonKind::Lines,
            Self::Presence => ComparisonKind::Presence,
        }
    }

    /// The word a declaration and a record write for its kind.
    pub fn kind_word(&self) -> &'static str {
        self.kind().word()
    }

    /// The prefixes of the lines it leaves out; none for `Bytes` and `Presence`.
    pub fn ignored(&self) -> impl Iterator<Item = &LinePrefix> {
        match self {
            Self::Bytes | Self::Presence => None,
            Self::Lines { ignore } => Some(ignore.iter()),
        }
        .into_iter()
        .flatten()
    }

    /// The comparison a declaration or a record names: `kind` (`bytes`, `lines` or
    /// `presence`) and the prefixes, which only `lines` takes. The one reader of the
    /// words.
    pub fn parse(kind: &str, ignore: &[String]) -> Result<Self, ComparisonProblem> {
        if kind.is_empty() {
            return Err(ComparisonProblem::NoKind);
        }
        let Some(read) = find_word::<ComparisonKind>(kind) else {
            return Err(ComparisonProblem::UnknownKind {
                found: kind.to_owned(),
            });
        };
        match read {
            ComparisonKind::Bytes if ignore.is_empty() => Ok(Self::Bytes),
            ComparisonKind::Presence if ignore.is_empty() => Ok(Self::Presence),
            ComparisonKind::Bytes => Err(ComparisonProblem::IgnoreWithBytes),
            ComparisonKind::Presence => Err(ComparisonProblem::IgnoreWithPresence),
            ComparisonKind::Lines => Ok(Self::Lines {
                ignore: ignore
                    .iter()
                    .map(|p| LinePrefix::new(p))
                    .collect::<Result<_, _>>()?,
            }),
        }
    }
}

impl Comparison {
    /// The version of the interpretation of this kind of comparison: of the rule by
    /// which [`Comparison::fingerprint`] makes a hash of the bytes. One per kind
    /// (`bytes`, `lines`, `presence`), the same for every `ignore`; it is raised when
    /// that rule changes, never otherwise, and a release that raises it is minor
    /// (CONTRIBUTING.md). The expectation tables of its golden test say which hash
    /// each version makes.
    pub fn interpretation(&self) -> InterpretationVersion {
        match self {
            Self::Bytes | Self::Lines { .. } | Self::Presence => InterpretationVersion::FIRST,
        }
    }
}

/// The version of an interpretation: of the rule by which whyshelf makes a hash from a
/// content. Each owner of such a rule has its own, from 1, raised by one each time its
/// rule changes: a document's ([`DOC_INTERPRETATION`](super::doc::DOC_INTERPRETATION)),
/// a comparison's ([`Comparison::interpretation`]) and a space's (what its adapter
/// takes out of what it reads, `SpaceAdapter::interpretation` of the application).
///
/// A pin keeps the version its hash was made under, so that a hash that differs only
/// because the rule changed is told as that ([`drift`](super::drift)), and an approval
/// made under a version this build does not know is refused rather than read.
///
/// A record that names none is of version 1, as every record was before versions were
/// kept; 0 is no version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct InterpretationVersion(NonZeroU32);

impl InterpretationVersion {
    /// The first version, of every owner: what a pin that names none was made under.
    pub const FIRST: Self = Self(NonZeroU32::MIN);

    /// The version `n`; none for 0.
    pub const fn new(n: u32) -> Option<Self> {
        match NonZeroU32::new(n) {
            Some(n) => Some(Self(n)),
            None => None,
        }
    }

    /// The number.
    pub fn get(self) -> u32 {
        self.0.get()
    }

    /// Whether it is the first version.
    pub fn is_first(self) -> bool {
        self == Self::FIRST
    }
}

impl fmt::Display for InterpretationVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

/// The versions the hash of an artifact pin was made under: the hash is what the
/// adapter of its space takes out of what it reads, counted by the pin's comparison,
/// so it has two owners, each with its version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ArtifactInterpretation {
    /// What the adapter of the space takes out of what it reads.
    pub space: InterpretationVersion,
    /// How the comparison counts it.
    pub comparison: InterpretationVersion,
}

impl ArtifactInterpretation {
    /// The first versions of both: what a pin that names none was made under.
    pub const FIRST: Self = Self {
        space: InterpretationVersion::FIRST,
        comparison: InterpretationVersion::FIRST,
    };

    /// Whether both are the first versions.
    pub fn is_first(self) -> bool {
        self == Self::FIRST
    }
}

/// The bytes as text for a `lines` comparison: UTF-8, each byte that is not written
/// as its value (`\xNN`) and each `\` of the text written twice, so no two files that
/// differ read alike (the text `\xe9` is `\\xe9`, the byte 0xE9 is `\xe9`).
fn text_of(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len());
    for chunk in bytes.utf8_chunks() {
        text.push_str(&chunk.valid().replace('\\', "\\\\"));
        for byte in chunk.invalid() {
            text.push_str(&format!("\\x{byte:02x}"));
        }
    }
    text
}

/// The kinds of [`Comparison`], each with the word a declaration and a record write for
/// it: the one table of those words, which [`Comparison::parse`] searches and
/// [`Comparison::kind_word`] reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComparisonKind {
    /// [`Comparison::Bytes`].
    Bytes,
    /// [`Comparison::Lines`].
    Lines,
    /// [`Comparison::Presence`].
    Presence,
}

impl ComparisonKind {
    /// Every kind, in the order a problem lists their words.
    pub const ALL: [Self; 3] = [Self::Bytes, Self::Lines, Self::Presence];

    /// The word of the kind in a declaration and in a record: `bytes`, `lines` or
    /// `presence`.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Bytes => "bytes",
            Self::Lines => "lines",
            Self::Presence => "presence",
        }
    }
}

impl Words for ComparisonKind {
    fn all() -> &'static [Self] {
        &Self::ALL
    }

    fn word(self) -> &'static str {
        ComparisonKind::word(self)
    }
}

/// The start of a line a `lines` comparison leaves out, such as `//` or `#`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LinePrefix(String);

impl LinePrefix {
    /// A prefix: not empty, and no white space or control character in it (a line
    /// is compared after its white space is collapsed, so a prefix with white space
    /// could never match as written). The text is held to the rule of an opaque value,
    /// and both of its ways of failing are a bad prefix.
    pub fn new(text: &str) -> Result<Self, ComparisonProblem> {
        check_opaque(text).map_err(|_| ComparisonProblem::BadPrefix {
            found: text.to_owned(),
        })?;
        Ok(Self(text.to_owned()))
    }

    /// The prefix.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Why a comparison cannot be made of what was written.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ComparisonProblem {
    /// Prefixes to ignore with no kind of comparison (`ignore` without `compare`).
    #[error("`ignore` needs `compare = \"lines\"`")]
    NoKind,
    /// A kind that is not `bytes`, `lines` or `presence`.
    #[error("`{found}` is no comparison (`bytes`, `lines` or `presence`)")]
    UnknownKind {
        /// What was written.
        found: String,
    },
    /// Prefixes to ignore with `bytes`, which counts every byte.
    #[error("`ignore` is for `compare = \"lines\"`: `bytes` counts every byte")]
    IgnoreWithBytes,
    /// Prefixes to ignore with `presence`, which reads no line.
    #[error("`ignore` is for `compare = \"lines\"`: `presence` counts only that it is there")]
    IgnoreWithPresence,
    /// A prefix that is empty or holds white space or a control character.
    #[error("`{found}` is no prefix of a line: it is empty or holds white space")]
    BadPrefix {
        /// What was written.
        found: String,
    },
}

/// Why a text is not an opaque value ([`ContentAddress`], [`Revision`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum OpaqueProblem {
    /// The text is empty.
    #[error("an opaque value is not empty")]
    Empty,
    /// The text holds white space or a control character.
    #[error("an opaque value holds no white space and no control character")]
    BadChar,
}

/// The grammar of an opaque value: not empty (told first), and no character that is white
/// space or a control character. The one place it is held: [`ContentAddress`] and
/// [`Revision`] are made through it, and so is a [`LinePrefix`].
fn check_opaque(raw: &str) -> Result<(), OpaqueProblem> {
    if raw.is_empty() {
        return Err(OpaqueProblem::Empty);
    }
    let bad = |c: char| WHITE_SPACE.contains(&c) || CONTROL.iter().any(|range| range.contains(&c));
    if raw.chars().any(bad) {
        return Err(OpaqueProblem::BadChar);
    }
    Ok(())
}

macro_rules! opaque {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(String);

        impl $name {
            /// A value an adapter has already checked against its own form (rule
            /// A7). Only the weakest rules are checked here: not empty, no white
            /// space, no control character.
            pub fn from_validated(raw: String) -> Result<Self, OpaqueProblem> {
                check_opaque(&raw)?;
                Ok(Self(raw))
            }

            /// The value as text.
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

opaque!(
    /// Where the content of an artifact or of a document's file, as it was, can be
    /// read back later.
    ///
    /// Opaque: the domain only compares it and keeps it in a record (rule A5), and
    /// never decides freshness with it (A4). What it is, is the adapter's.
    ContentAddress
);

opaque!(
    /// One point of the history of the project, kept by an approval as a hint of
    /// where it was made.
    ///
    /// Opaque, like [`ContentAddress`], and never part of a freshness (rule A4).
    Revision
);

/// What a name of an artifact comes to now.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ArtifactState {
    /// The thing is there, with the hash of its content.
    Present(ArtifactHash),
    /// Nothing is there. A link to a name with nothing there is still an artifact
    /// (rule A1): the evidence may not be written yet.
    Absent,
    /// It cannot be told now, for the reason [`Untold`] gives. An approval cannot
    /// stand on it, and freshness does not change for it: it is a notice.
    ///
    /// It is told apart from the other two in one place (`ArtifactState::told` of
    /// this module), so that no pin holds one: what an approval can pin is an
    /// [`ArtifactSeen`]. It is not read as absent, which an approval can pin: an
    /// index not built would read as evidence gone (DEC-45).
    Unknown(Untold),
}

/// Why what a name comes to cannot be told now.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Untold {
    /// The adapter said it cannot tell, for this reason.
    Said(NonBlank),
    /// The adapter was asked and gave no answer for the name.
    NoAnswer,
    /// The adapter answered for the name, and was not asked for this comparison.
    NotAsked,
    /// The adapter said the text is not a name of its space, for this reason (the
    /// document that writes it is invalid).
    NotAName(NonBlank),
    /// What the adapter reads is derived from the sources of its answers (a build of
    /// them), and is not of them as they are: the promise "of its sources" of
    /// [`SpaceAdapter`](crate::app::shelf::SpaceAdapter).
    NotOfSources(NotOfSources),
}

impl Untold {
    /// The reason, as a person reads it.
    pub fn as_str(&self) -> Cow<'_, str> {
        match self {
            Self::Said(why) | Self::NotAName(why) => Cow::Borrowed(why.as_str()),
            Self::NoAnswer => Cow::Borrowed("the adapter gave no answer for it"),
            Self::NotAsked => Cow::Borrowed("the adapter was not asked for this comparison"),
            Self::NotOfSources(not) => Cow::Owned(not.to_string()),
        }
    }
}

impl fmt::Display for Untold {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.as_str())
    }
}

/// Why an adapter that reads something derived from its sources cannot tell from it:
/// what it read (`read`, a phrase the adapter writes, such as "the built docs" and
/// where they are), how that is not of the sources as they are ([`NotOfSourcesWhy`]),
/// and what a person may do (`hint`, a sentence for a person; the domain does not
/// hold it to be a command).
///
/// It is said as `{read} is not of the sources as they are: {why}; {hint}`, the one
/// place it is worded. Its parts are kept apart from it (one allocation), so that an
/// [`Untold`], which every answer that cannot be told carries, stays small.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NotOfSources(Box<NotOfSourcesParts>);

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct NotOfSourcesParts {
    read: NonBlank,
    why: NotOfSourcesWhy,
    hint: NonBlank,
}

impl NotOfSources {
    /// What was read, how it is not of the sources, and what a person may do.
    pub fn new(read: NonBlank, why: NotOfSourcesWhy, hint: NonBlank) -> Self {
        Self(Box::new(NotOfSourcesParts { read, why, hint }))
    }

    /// What the adapter read, as it says it.
    pub fn read(&self) -> &str {
        self.0.read.as_str()
    }

    /// How what it read is not of the sources as they are.
    pub fn why(&self) -> &NotOfSourcesWhy {
        &self.0.why
    }

    /// What a person may do, as the adapter says it.
    pub fn hint(&self) -> &str {
        self.0.hint.as_str()
    }
}

impl fmt::Display for NotOfSources {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} is not of the sources as they are: {}; {}",
            self.0.read, self.0.why, self.0.hint
        )
    }
}

/// How what an adapter read is not of its sources as they are.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NotOfSourcesWhy {
    /// A file of the sources differs in content from the copy of it in what was read.
    Differs {
        /// The file of the sources.
        file: RelPath,
    },
    /// What was read holds a copy of a file the sources do not have.
    Gone {
        /// The file, where the sources would have it.
        file: RelPath,
    },
    /// What was read holds no copy of the sources, or one that cannot be laid beside
    /// a file of them.
    NoTrace,
    /// What is read to hold it against the sources cannot be read, or is past a
    /// bound, and why.
    Unread(NonBlank),
}

impl fmt::Display for NotOfSourcesWhy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Differs { file } => write!(f, "{file} differs from the copy it holds"),
            Self::Gone { file } => write!(f, "it holds a copy of {file}, which is not there"),
            Self::NoTrace => f.write_str("it holds no copy of the sources to hold it against"),
            Self::Unread(why) => write!(f, "it cannot be held against them: {why}"),
        }
    }
}

impl ArtifactState {
    /// The hash, when the thing is there.
    pub fn hash(&self) -> Option<&ArtifactHash> {
        match self {
            Self::Present(hash) => Some(hash),
            Self::Absent | Self::Unknown(_) => None,
        }
    }

    /// What an approval can pin of this name, or why it cannot be told: the one
    /// place a reading is split into the two (the artifact side of what
    /// `DocState::valid_or_failure` does for a document).
    ///
    /// A name there and a name with nothing there are told, as an [`ArtifactSeen`];
    /// a name that cannot be told is told apart from both, with its [`Untold`]. A
    /// reader that asks what can be pinned matches this result, so which readings
    /// cannot be told is decided here alone; what each reader does with one that
    /// cannot be told stays its own.
    pub(crate) fn told(&self) -> Result<ArtifactSeen, &Untold> {
        match self {
            Self::Present(hash) => Ok(ArtifactSeen::Present(*hash)),
            Self::Absent => Ok(ArtifactSeen::Absent),
            Self::Unknown(why) => Err(why),
        }
    }
}

/// What an approval can pin of a name of an artifact: the thing is there, with the
/// hash of its content, or nothing is there.
///
/// A name that cannot be told now ([`ArtifactState::Unknown`]) is not here: no pin
/// holds one, and two approvals are compared on what they pinned alone. The reading
/// is split into a pin and a reason in one place, `ArtifactState::told` of this
/// module. A pin is compared by this alone: the address it keeps is never read
/// (rule A4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ArtifactSeen {
    /// The thing is there, with the hash of its content.
    Present(ArtifactHash),
    /// Nothing is there (rule A1).
    Absent,
}

impl ArtifactSeen {
    /// The hash, when the thing is there.
    pub fn hash(&self) -> Option<&ArtifactHash> {
        match self {
            Self::Present(hash) => Some(hash),
            Self::Absent => None,
        }
    }
}

/// What an adapter answered for one name of its space: there (the hash under each
/// comparison it was asked for, and where its content can be read back), absent,
/// cannot tell now, or not a name of the space. Every name asked about has one of
/// the four.
///
/// Opaque: the hashes of a thing that is there are made only by
/// [`ArtifactReading::of_bytes`], from the bytes the adapter read, so no adapter can
/// bring a hash made by a rule of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactReading(Answer);

#[derive(Debug, Clone, PartialEq, Eq)]
enum Answer {
    Present(Found),
    Absent,
    CannotTell(NonBlank),
    NotOfSources(NotOfSources),
    NotAName(NonBlank),
}

/// A thing that is there: its hashes, its address when the adapter can say, and,
/// when the adapter said why no other comparison can be made of it, that reason.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Found {
    hashes: BTreeMap<Comparison, ArtifactHash>,
    address: Option<ContentAddress>,
    others: Option<NonBlank>,
}

impl ArtifactReading {
    /// The reading of a thing whose bytes the adapter read: its hash under each of
    /// `comparisons`, and under [`Comparison::Bytes`] always.
    pub fn of_bytes(
        bytes: &[u8],
        comparisons: &BTreeSet<Comparison>,
        address: Option<ContentAddress>,
    ) -> Self {
        let hashes = comparisons
            .iter()
            .chain([&Comparison::Bytes])
            .map(|c| (c.clone(), c.fingerprint(bytes)))
            .collect();
        Self(Answer::Present(Found {
            hashes,
            address,
            others: None,
        }))
    }

    /// The reading of a thing that is there and has no content the adapter reads:
    /// its hash under [`Comparison::Presence`] only, so that any other comparison
    /// of it cannot be told, for the reason `others` (`Untold::Said`), rather than
    /// be made of bytes it does not have. It has no address.
    pub fn there(others: NonBlank) -> Self {
        let hashes =
            BTreeMap::from([(Comparison::Presence, Comparison::Presence.fingerprint(&[]))]);
        Self(Answer::Present(Found {
            hashes,
            address: None,
            others: Some(others),
        }))
    }

    /// Nothing is there.
    pub fn absent() -> Self {
        Self(Answer::Absent)
    }

    /// The adapter cannot tell now, for this reason (what it needs is not there or
    /// cannot be read now).
    pub fn cannot_tell(why: NonBlank) -> Self {
        Self(Answer::CannotTell(why))
    }

    /// The adapter cannot tell now, for what it reads is derived from the sources of
    /// its answers and is not of them as they are ([`Untold::NotOfSources`]).
    pub fn not_of_sources(why: NotOfSources) -> Self {
        Self(Answer::NotOfSources(why))
    }

    /// The text is not a name of the space, for this reason: the document that writes
    /// it is invalid.
    pub fn not_a_name(why: NonBlank) -> Self {
        Self(Answer::NotAName(why))
    }

    /// A reading of a thing with the hashes given, for a test that has no bytes.
    #[cfg(test)]
    pub(crate) fn of_hashes(
        hashes: BTreeMap<Comparison, ArtifactHash>,
        address: Option<ContentAddress>,
    ) -> Self {
        Self(Answer::Present(Found {
            hashes,
            address,
            others: None,
        }))
    }

    /// Whether the thing is there.
    pub fn is_present(&self) -> bool {
        matches!(self.0, Answer::Present(_))
    }

    /// Why the text is not a name of the space, when the adapter said it is not.
    pub fn not_a_name_why(&self) -> Option<&NonBlank> {
        match &self.0 {
            Answer::NotAName(why) => Some(why),
            Answer::Present(_)
            | Answer::Absent
            | Answer::CannotTell(_)
            | Answer::NotOfSources(_) => None,
        }
    }

    /// What the shelf keeps of it under `comparison`: the hash, its absence, or that
    /// it cannot be told, without the address, which no judgement of freshness reads
    /// (rule A4). A comparison the adapter has no hash for cannot be told: for the
    /// reason the adapter gave ([`ArtifactReading::there`]), or else because it was
    /// not asked ([`Untold::NotAsked`]). Neither can a text that is not a name
    /// ([`Untold::NotAName`]; the build makes the document that writes it invalid).
    /// Nothing is read as absent that the adapter did not say is absent.
    pub fn state(&self, comparison: &Comparison) -> ArtifactState {
        match &self.0 {
            Answer::Present(found) => match found.hashes.get(comparison) {
                Some(hash) => ArtifactState::Present(*hash),
                None => ArtifactState::Unknown(match &found.others {
                    Some(why) => Untold::Said(why.clone()),
                    None => Untold::NotAsked,
                }),
            },
            Answer::Absent => ArtifactState::Absent,
            Answer::NotAName(why) => ArtifactState::Unknown(Untold::NotAName(why.clone())),
            Answer::CannotTell(why) => ArtifactState::Unknown(Untold::Said(why.clone())),
            Answer::NotOfSources(why) => ArtifactState::Unknown(Untold::NotOfSources(why.clone())),
        }
    }

    /// Where the content can be read back, when the thing is there and the adapter
    /// could say.
    pub fn address(&self) -> Option<&ContentAddress> {
        match &self.0 {
            Answer::Present(found) => found.address.as_ref(),
            Answer::Absent
            | Answer::CannotTell(_)
            | Answer::NotOfSources(_)
            | Answer::NotAName(_) => None,
        }
    }

    /// Give a thing that is there the address its content can be read back at, once
    /// the adapter has found it; any other reading takes none.
    pub fn set_address(&mut self, address: ContentAddress) {
        if let Answer::Present(found) = &mut self.0 {
            found.address = Some(address);
        }
    }
}

/// The names of one space an adapter is asked about, each with the comparisons its
/// hash is wanted under ([`Comparison::Bytes`] is always given).
pub type SpaceAsks = BTreeMap<ArtifactName, BTreeSet<Comparison>>;

/// What an adapter answered for each name of one space it was asked about.
pub type SpaceReadings = BTreeMap<ArtifactName, ArtifactReading>;

/// What the adapters are asked to resolve: per space, each name with its
/// comparisons.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ArtifactAsks(BTreeMap<Space, SpaceAsks>);

impl ArtifactAsks {
    /// Nothing asked.
    pub fn new() -> Self {
        Self::default()
    }

    /// Ask for `name` in `space` under `comparison` (and the comparisons already
    /// asked).
    pub fn ask(&mut self, space: Space, name: ArtifactName, comparison: Comparison) {
        self.0
            .entry(space)
            .or_default()
            .entry(name)
            .or_default()
            .insert(comparison);
    }

    /// Ask for `name` in `space`, under no comparison but [`Comparison::Bytes`].
    pub fn ask_name(&mut self, space: Space, name: ArtifactName) {
        self.0.entry(space).or_default().entry(name).or_default();
    }

    /// Whether nothing is asked.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The comparisons asked for `name` in `space`, if it is asked about.
    pub fn get(&self, space: &Space, name: &ArtifactName) -> Option<&BTreeSet<Comparison>> {
        self.0.get(space).and_then(|names| names.get(name))
    }

    /// What is asked of each space.
    pub fn spaces(&self) -> impl Iterator<Item = (&Space, &SpaceAsks)> {
        self.0.iter()
    }

    /// Every name asked, with its space and its comparisons.
    pub fn iter(&self) -> impl Iterator<Item = (&Space, &ArtifactName, &BTreeSet<Comparison>)> {
        self.0.iter().flat_map(|(space, names)| {
            names
                .iter()
                .map(move |(name, comparisons)| (space, name, comparisons))
        })
    }
}

/// What the adapters answered, per space and name.
///
/// A name with no answer here cannot be told ([`Untold::NoAnswer`]): only an answer
/// of the adapter says that nothing is there ([`ArtifactReadings::state_of`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ArtifactReadings(BTreeMap<Space, SpaceReadings>);

impl ArtifactReadings {
    /// No answer.
    pub fn new() -> Self {
        Self::default()
    }

    /// The answer for `name` in `space`.
    pub fn insert(&mut self, space: Space, name: ArtifactName, reading: ArtifactReading) {
        self.0.entry(space).or_default().insert(name, reading);
    }

    /// The answers of one space, added to those already there.
    pub fn extend_space(&mut self, space: Space, readings: SpaceReadings) {
        self.0.entry(space).or_default().extend(readings);
    }

    /// The answer for `name` in `space`, if there is one.
    pub fn get(&self, space: &Space, name: &ArtifactName) -> Option<&ArtifactReading> {
        self.0.get(space).and_then(|names| names.get(name))
    }

    /// The answer for one artifact, if there is one.
    pub fn of(&self, key: &ArtifactKey) -> Option<&ArtifactReading> {
        self.get(key.space(), key.name())
    }

    /// What one artifact comes to under `comparison`: the state of its answer
    /// ([`ArtifactReading::state`]), or [`Untold::NoAnswer`] when there is none. The
    /// one place a missing answer is read.
    pub fn state_of(&self, key: &ArtifactKey, comparison: &Comparison) -> ArtifactState {
        self.of(key)
            .map_or(ArtifactState::Unknown(Untold::NoAnswer), |r| {
                r.state(comparison)
            })
    }

    /// Whether there is no answer.
    pub fn is_empty(&self) -> bool {
        self.0.values().all(BTreeMap::is_empty)
    }

    /// Every answer, with its space and its name.
    pub fn iter(&self) -> impl Iterator<Item = (&Space, &ArtifactName, &ArtifactReading)> {
        self.0.iter().flat_map(|(space, names)| {
            names
                .iter()
                .map(move |(name, reading)| (space, name, reading))
        })
    }
}

impl FromIterator<(Space, ArtifactName, ArtifactReading)> for ArtifactReadings {
    fn from_iter<I: IntoIterator<Item = (Space, ArtifactName, ArtifactReading)>>(iter: I) -> Self {
        let mut readings = Self::new();
        for (space, name, reading) in iter {
            readings.insert(space, name, reading);
        }
        readings
    }
}

/// The names to read under an earlier version of their space's interpretation: for
/// each space and version, the names with the comparisons their hash is wanted under.
/// What `judge reinterpret` asks, and nothing else
/// ([`Ledger::earlier_asks`](super::ledger::Ledger::earlier_asks) makes it).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EarlierAsks(BTreeMap<(Space, InterpretationVersion), SpaceAsks>);

impl EarlierAsks {
    /// Nothing asked.
    pub fn new() -> Self {
        Self::default()
    }

    /// Ask for `name` in `space` under the version `version` of its interpretation,
    /// with `comparison` (and the comparisons already asked).
    pub fn ask(
        &mut self,
        space: Space,
        version: InterpretationVersion,
        name: ArtifactName,
        comparison: Comparison,
    ) {
        self.0
            .entry((space, version))
            .or_default()
            .entry(name)
            .or_default()
            .insert(comparison);
    }

    /// Whether nothing is asked.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// What is asked of each space under each version.
    pub fn iter(&self) -> impl Iterator<Item = (&Space, InterpretationVersion, &SpaceAsks)> {
        self.0
            .iter()
            .map(|((space, version), asks)| (space, *version, asks))
    }
}

/// What a space answered for a reading under an earlier version of its
/// interpretation: the readings, as `resolve` would have answered under it, or that
/// it keeps no such version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EarlierAnswer {
    /// The readings of the names asked, under that version.
    Read(SpaceReadings),
    /// The space keeps no such version (or no adapter offers it): nothing was read.
    NotKept,
}

/// What each (space, version) of an [`EarlierAsks`] was answered.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EarlierReadings(BTreeMap<(Space, InterpretationVersion), EarlierAnswer>);

impl EarlierReadings {
    /// No answer.
    pub fn new() -> Self {
        Self::default()
    }

    /// The answer of `space` under `version`.
    pub fn insert(&mut self, space: Space, version: InterpretationVersion, answer: EarlierAnswer) {
        self.0.insert((space, version), answer);
    }

    /// The answer of `space` under `version`, if it was asked.
    pub fn get(&self, space: &Space, version: InterpretationVersion) -> Option<&EarlierAnswer> {
        self.0.get(&(space.clone(), version))
    }
}

/// The earlier versions of its interpretation each space keeps, as its adapter says:
/// a space that keeps none is not in it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeptInterpretations(BTreeMap<Space, NonEmptySet<InterpretationVersion>>);

impl KeptInterpretations {
    /// No space keeps an earlier version.
    pub fn new() -> Self {
        Self::default()
    }

    /// `space` keeps `versions`.
    pub fn insert(&mut self, space: Space, versions: NonEmptySet<InterpretationVersion>) {
        self.0.insert(space, versions);
    }

    /// Whether `space` keeps `version`.
    pub fn keeps(&self, space: &Space, version: InterpretationVersion) -> bool {
        self.0
            .get(space)
            .is_some_and(|versions| versions.contains(&version))
    }

    /// Every space that keeps an earlier version, with the versions it keeps.
    pub fn iter(&self) -> impl Iterator<Item = (&Space, &NonEmptySet<InterpretationVersion>)> {
        self.0.iter()
    }
}

/// An artifact a document links to: its space, its name, and what it comes to now.
///
/// Made by the build only, from what the adapter answered, so what it says is what
/// the project has: an approval pins it as it is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Artifact {
    key: ArtifactKey,
    state: ArtifactState,
}

impl Artifact {
    pub(super) fn new(key: ArtifactKey, state: ArtifactState) -> Self {
        Self { key, state }
    }

    /// The space and the name.
    pub fn key(&self) -> &ArtifactKey {
        &self.key
    }

    /// The space.
    pub fn space(&self) -> &Space {
        self.key.space()
    }

    /// The name, as written.
    pub fn name(&self) -> &ArtifactName {
        self.key.name()
    }

    /// What it comes to now.
    pub fn state(&self) -> &ArtifactState {
        &self.state
    }
}

/// A prefix of names, as a person writes it: not empty, no control character, at
/// most [`NAME_MAX`] bytes (what every [`ArtifactName`] has).
///
/// Opaque like a name, and it need not name anything: a directory, a module. Whether
/// it is a prefix of the names of a space, and which names are under it, is the
/// answer of the space's adapter ([`Renamed`], [`SpacePrefixes`]).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NamePrefix(String);

impl NamePrefix {
    /// A prefix, as above.
    pub fn new(text: &str) -> Result<Self, ArtifactNameProblem> {
        ArtifactName::new(text).map(|name| Self(name.0))
    }

    /// The prefix as written.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for NamePrefix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::str::FromStr for NamePrefix {
    type Err = ArtifactNameProblem;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::new(text)
    }
}

/// A move of every name under one prefix to the same name under another.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PrefixMove {
    from: NamePrefix,
    to: NamePrefix,
}

impl PrefixMove {
    /// A move from `from` to `to`. Refuses a move to the same prefix: the one place
    /// that rule is held.
    pub fn new(from: NamePrefix, to: NamePrefix) -> Result<Self, PrefixMoveProblem> {
        if from == to {
            return Err(PrefixMoveProblem::Same { prefix: from });
        }
        Ok(Self { from, to })
    }

    /// The prefix the names are under now.
    pub fn from(&self) -> &NamePrefix {
        &self.from
    }

    /// The prefix they are moved under.
    pub fn to(&self) -> &NamePrefix {
        &self.to
    }
}

/// Why a move of a prefix cannot be made as given.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PrefixMoveProblem {
    /// The two prefixes are one: a move to where it is.
    #[error("`{prefix}` is moved to itself")]
    Same {
        /// The prefix.
        prefix: NamePrefix,
    },
}

/// What a space's adapter says of one name under a [`PrefixMove`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Renamed {
    /// The name is under `from` at a boundary of the space's names; this is the same
    /// name under `to`, built by the adapter's own grammar.
    Under(ArtifactName),
    /// The name is not under `from`.
    Outside,
    /// The name is under `from`, but no name of the space is the same name under
    /// `to` (a form `to` is not written in, too long, a part the grammar refuses),
    /// with why.
    Unbuildable(NonBlank),
}

/// What a space's adapter says of a [`PrefixMove`] as a whole, for the space.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpacePrefixes {
    /// The adapter read `from` as a prefix of its names, and answered each name
    /// ([`Renamed`]); a `to` it cannot read in the same form makes each name under
    /// `from` [`Renamed::Unbuildable`], with why, and the request is not refused for
    /// it.
    Answered,
    /// `from` is no prefix of the space's names (a directory for `rust-item`, a
    /// module path for `file`), with why: no name of the space is under it. The why
    /// is kept for a refusal that nothing is under the prefix, and for that only.
    NotUnder(NonBlank),
    /// No adapter of the space takes prefixes: whether names of it are under `from`
    /// cannot be told.
    NoPrefixes,
}

/// The names each space's adapter is asked about for a [`PrefixMove`]: every name a
/// move may be declared of, by its space.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PrefixAsks(BTreeMap<Space, BTreeSet<ArtifactName>>);

impl PrefixAsks {
    /// Nothing asked.
    pub fn new() -> Self {
        Self::default()
    }

    /// Ask about `name` in `space`.
    pub fn ask(&mut self, space: Space, name: ArtifactName) {
        self.0.entry(space).or_default().insert(name);
    }

    /// The names asked of each space, in the order of the spaces.
    pub fn spaces(&self) -> impl Iterator<Item = (&Space, &BTreeSet<ArtifactName>)> {
        self.0.iter()
    }

    /// Whether nothing is asked.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// What an adapter answered for each name of one space it was asked about for a
/// [`PrefixMove`].
pub type SpaceRenamed = BTreeMap<ArtifactName, Renamed>;

/// What the adapters answered for a [`PrefixMove`]: per space asked, whether `from`
/// is a prefix of it ([`SpacePrefixes`]) and, per name asked, its [`Renamed`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrefixAnswers {
    of: PrefixMove,
    spaces: BTreeMap<Space, (SpacePrefixes, SpaceRenamed)>,
}

impl PrefixAnswers {
    /// No answer yet, for this move.
    pub fn new(of: PrefixMove) -> Self {
        Self {
            of,
            spaces: BTreeMap::new(),
        }
    }

    /// The move the answers are for.
    pub fn of(&self) -> &PrefixMove {
        &self.of
    }

    /// The answer of one space: whether `from` is a prefix of it and, when it is,
    /// what each name asked comes to. Replaces an answer of the space made before.
    pub fn answer(&mut self, space: Space, prefixes: SpacePrefixes, renamed: SpaceRenamed) {
        self.spaces.insert(space, (prefixes, renamed));
    }

    /// What the space's adapter said of `from`, if the space was answered.
    pub fn prefixes_of(&self, space: &Space) -> Option<&SpacePrefixes> {
        self.spaces.get(space).map(|(prefixes, _)| prefixes)
    }

    /// What the adapter said of one name, if it did.
    pub fn renamed(&self, space: &Space, name: &ArtifactName) -> Option<&Renamed> {
        self.spaces
            .get(space)
            .and_then(|(_, renamed)| renamed.get(name))
    }
}

mod listing;
pub use listing::{
    Completeness, ListedNames, ListingPart, Listings, NameListing, NotASelection, PartRead,
    Selection, SelectionCheck, SelectionChecks, SelectionList, SelectionProblem, Unseen,
};

mod vouch;
pub use vouch::{NotAVouch, VouchCheck, VouchChecks, Vouched, VouchedSpaces};

#[cfg(test)]
mod comparison_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn why(text: &str) -> NonBlank {
        NonBlank::new(text).unwrap()
    }

    #[test]
    fn an_opaque_value_is_not_empty_and_has_no_space() {
        assert_eq!(
            ContentAddress::from_validated(String::new()),
            Err(OpaqueProblem::Empty)
        );
        assert_eq!(
            Revision::from_validated("a b".to_owned()),
            Err(OpaqueProblem::BadChar)
        );
        assert_eq!(
            ContentAddress::from_validated("e69de29".to_owned())
                .unwrap()
                .as_str(),
            "e69de29"
        );
    }

    #[test]
    fn a_space_is_a_lowercase_word_of_at_most_forty_characters() {
        for good in ["file", "rust-item", "a", "x2", &"a".repeat(SPACE_MAX)] {
            assert_eq!(Space::new(good).unwrap().as_str(), good);
        }
        for bad in [
            "",
            "File",
            "2x",
            "-a",
            "a_b",
            "a b",
            "fíle",
            &"a".repeat(SPACE_MAX + 1),
        ] {
            assert_eq!(
                Space::new(bad),
                Err(SpaceProblem {
                    found: bad.to_owned()
                }),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn a_name_is_opaque_and_checked_only_for_what_every_name_has() {
        for good in ["tests/a.rs", "crate::m::f", "a b", "../x", "/abs", "é"] {
            assert_eq!(ArtifactName::new(good).unwrap().as_str(), good);
        }
        assert_eq!(ArtifactName::new(""), Err(ArtifactNameProblem::Empty));
        assert_eq!(
            ArtifactName::new("a\nb"),
            Err(ArtifactNameProblem::ControlChar)
        );
        // White space at an end is kept, as a path could have it.
        for edge in [" a", "a ", "a\u{a0}"] {
            assert_eq!(ArtifactName::new(edge).unwrap().as_str(), edge);
        }
        assert!(ArtifactName::new(&"a".repeat(NAME_MAX)).is_ok());
        assert_eq!(
            ArtifactName::new(&"a".repeat(NAME_MAX + 1)),
            Err(ArtifactNameProblem::TooLong {
                bytes: NAME_MAX + 1
            })
        );
    }

    #[test]
    fn the_same_name_in_two_spaces_is_two_artifacts() {
        let name = ArtifactName::new("a").unwrap();
        let file = ArtifactKey::new(Space::new("file").unwrap(), name.clone());
        let other = ArtifactKey::new(Space::new("other").unwrap(), name.clone());
        assert_ne!(file, other);
        let mut readings = ArtifactReadings::new();
        readings.insert(
            file.space().clone(),
            name.clone(),
            ArtifactReading::absent(),
        );
        readings.insert(
            other.space().clone(),
            name,
            ArtifactReading::of_bytes(b"x", &BTreeSet::new(), None),
        );
        assert_eq!(readings.of(&file), Some(&ArtifactReading::absent()));
        assert!(readings.of(&other).is_some_and(ArtifactReading::is_present));
        assert_eq!(
            readings.state_of(&file, &Comparison::Bytes),
            ArtifactState::Absent
        );
    }

    #[test]
    fn a_name_with_no_answer_and_a_comparison_not_asked_cannot_be_told() {
        let key = ArtifactKey::new(Space::new("file").unwrap(), ArtifactName::new("a").unwrap());
        assert_eq!(
            ArtifactReadings::new().state_of(&key, &Comparison::Bytes),
            ArtifactState::Unknown(Untold::NoAnswer)
        );
        let reading = ArtifactReading::of_bytes(b"x", &BTreeSet::new(), None);
        assert_eq!(
            reading.state(&Comparison::Presence),
            ArtifactState::Unknown(Untold::NotAsked)
        );
        assert_eq!(
            Untold::NoAnswer.to_string(),
            "the adapter gave no answer for it"
        );
    }

    #[test]
    fn the_hash_of_an_artifact_is_kept_apart_from_other_hashes_of_the_same_bytes() {
        let bytes = b"fn main() {}\n";
        let artifact = ArtifactHash::of_content(bytes);
        assert_eq!(artifact, ArtifactHash::of_content(bytes));
        assert_ne!(
            *artifact.hash(),
            ContentHash::of_bytes(HashKind::ShelfDoc, bytes)
        );
        assert_ne!(artifact, ArtifactHash::of_content(b"fn main() { }\n"));
    }

    #[test]
    fn a_reading_keeps_its_address_apart_from_its_state() {
        let hash = ArtifactHash::of_content(b"x");
        let address = ContentAddress::from_validated("abc".to_owned()).unwrap();
        let reading = ArtifactReading::of_bytes(b"x", &BTreeSet::new(), Some(address.clone()));
        assert_eq!(
            reading.state(&Comparison::Bytes),
            ArtifactState::Present(hash)
        );
        assert_eq!(reading.address(), Some(&address));
        assert!(reading.is_present());
        let absent = ArtifactReading::absent();
        assert!(!absent.is_present());
        assert_eq!(absent.state(&Comparison::Bytes), ArtifactState::Absent);
        assert_eq!(absent.address(), None);
        // An address is set on a thing found, and not on any other answer.
        let mut later = ArtifactReading::of_bytes(b"x", &BTreeSet::new(), None);
        later.set_address(address.clone());
        assert_eq!(later.address(), Some(&address));
        for mut none in [
            ArtifactReading::absent(),
            ArtifactReading::cannot_tell(why("offline")),
            ArtifactReading::not_a_name(why("climbs out")),
        ] {
            none.set_address(address.clone());
            assert_eq!(none.address(), None);
        }
    }

    #[test]
    fn cannot_tell_is_an_unknown_state_and_not_a_name_says_why() {
        let unknown = ArtifactReading::cannot_tell(why("no docs built"));
        assert!(!unknown.is_present());
        assert_eq!(
            unknown.state(&Comparison::Bytes),
            ArtifactState::Unknown(Untold::Said(why("no docs built")))
        );
        assert_eq!(unknown.not_a_name_why(), None);
        assert_eq!(unknown.state(&Comparison::Bytes).hash(), None);

        let no_name = ArtifactReading::not_a_name(why("climbs out"));
        assert_eq!(no_name.not_a_name_why(), Some(&why("climbs out")));
        assert_eq!(
            no_name.state(&Comparison::Bytes),
            ArtifactState::Unknown(Untold::NotAName(why("climbs out")))
        );
        assert_eq!(ArtifactReading::absent().not_a_name_why(), None);
    }

    fn not_of_sources(how: NotOfSourcesWhy) -> NotOfSources {
        NotOfSources::new(
            why("the built docs at target/doc"),
            how,
            why("build the docs again"),
        )
    }

    #[test]
    fn what_is_not_of_its_sources_is_said_in_one_sentence_with_what_was_read_why_and_the_hint() {
        let file: RelPath = "src/lib.rs".parse().unwrap();
        let said = |how: NotOfSourcesWhy| not_of_sources(how).to_string();
        assert_eq!(
            said(NotOfSourcesWhy::Differs { file: file.clone() }),
            "the built docs at target/doc is not of the sources as they are: src/lib.rs differs from the copy it holds; build the docs again"
        );
        assert_eq!(
            said(NotOfSourcesWhy::Gone { file }),
            "the built docs at target/doc is not of the sources as they are: it holds a copy of src/lib.rs, which is not there; build the docs again"
        );
        assert_eq!(
            said(NotOfSourcesWhy::NoTrace),
            "the built docs at target/doc is not of the sources as they are: it holds no copy of the sources to hold it against; build the docs again"
        );
        assert_eq!(
            said(NotOfSourcesWhy::Unread(why("too many pages"))),
            "the built docs at target/doc is not of the sources as they are: it cannot be held against them: too many pages; build the docs again"
        );
        let one = not_of_sources(NotOfSourcesWhy::NoTrace);
        assert_eq!(one.read(), "the built docs at target/doc");
        assert_eq!(one.why(), &NotOfSourcesWhy::NoTrace);
        assert_eq!(one.hint(), "build the docs again");
        assert_eq!(Untold::NotOfSources(one.clone()).as_str(), one.to_string());
    }

    #[test]
    fn names_of_one_build_not_of_its_sources_are_one_reason() {
        let file: RelPath = "src/a.rs".parse().unwrap();
        let reasons: BTreeSet<Untold> = [
            Untold::NotOfSources(not_of_sources(NotOfSourcesWhy::Differs {
                file: file.clone(),
            })),
            Untold::NotOfSources(not_of_sources(NotOfSourcesWhy::Differs { file })),
        ]
        .into_iter()
        .collect();
        assert_eq!(reasons.len(), 1);
    }

    #[test]
    fn a_reading_not_of_its_sources_cannot_be_told_under_any_comparison() {
        let not = not_of_sources(NotOfSourcesWhy::NoTrace);
        let reading = ArtifactReading::not_of_sources(not.clone());
        assert!(!reading.is_present());
        assert_eq!(reading.not_a_name_why(), None);
        assert_eq!(reading.address(), None);
        for comparison in [Comparison::Presence, Comparison::Bytes] {
            assert_eq!(
                reading.state(&comparison),
                ArtifactState::Unknown(Untold::NotOfSources(not.clone()))
            );
        }
    }
}
