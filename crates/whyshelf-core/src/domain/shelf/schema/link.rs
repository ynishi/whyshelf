//! The links a book declares: how many a document holds ([`Cardinality`]), what they
//! mean for freshness ([`Propagation`], [`ArtifactPropagation`]), a link into a book
//! ([`LinkKind`]) or to artifacts ([`ArtifactLinkKind`]), whether it is expected to
//! cover its target ([`CoverSeverity`], [`CoverDecl`]), which documents of its book a
//! link into a book expects ([`BookCover`], [`DocSelection`]), and the two in one
//! ([`DeclaredLink`]).

use thiserror::Error;

use super::super::artifact::{Comparison, Selection, SelectionProblem, Space};
use super::super::doc::{ValueWant, WantMiss};
use super::word::find_word;
use super::{BookName, DeclWord, Declared, EntryName, FieldDecl, KeyPattern, WordOf, Words};
use crate::domain::nonempty::{NonBlank, NonEmptyVec};

/// How many links of a kind a document holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cardinality {
    /// Exactly one.
    One,
    /// None or one.
    Optional,
    /// Any number.
    Many,
    /// One or more.
    AtLeastOne,
}

impl Cardinality {
    /// The count of a link that writes none: any number.
    pub const WHEN_UNWRITTEN: Self = Self::Many;

    /// Every count, in the order a problem lists their words.
    pub const ALL: [Self; 4] = [Self::One, Self::Optional, Self::Many, Self::AtLeastOne];

    /// The fewest and the most links of this kind a document may write; none for the
    /// most is any number. The one table of the counts: `admits` is made from it, and so is
    /// the shape of a link.
    pub fn bounds(self) -> (usize, Option<usize>) {
        match self {
            Self::One => (1, Some(1)),
            Self::Optional => (0, Some(1)),
            Self::Many => (0, None),
            Self::AtLeastOne => (1, None),
        }
    }

    /// Whether a document may write `count` links of this kind.
    pub(in crate::domain::shelf) fn admits(self, count: usize) -> bool {
        let (least, most) = self.bounds();
        count >= least && most.is_none_or(|most| count <= most)
    }

    /// How many links this count admits, in words, as a problem says it: `exactly
    /// one`, `none or one`, `any number` or `one or more`. It is what `admits` decides,
    /// said aloud.
    pub fn admits_in_words(self) -> &'static str {
        match self {
            Self::One => "exactly one",
            Self::Optional => "none or one",
            Self::Many => "any number",
            Self::AtLeastOne => "one or more",
        }
    }

    /// The word of the count in a declaration and in the answers: `one`, `optional`,
    /// `many` or `at-least-one`.
    pub fn word(self) -> &'static str {
        match self {
            Self::One => "one",
            Self::Optional => "optional",
            Self::Many => "many",
            Self::AtLeastOne => "at-least-one",
        }
    }

    /// The count a word names, or none.
    pub fn from_word(word: &str) -> Option<Self> {
        find_word(word)
    }
}

/// What a link means for the freshness of the document that holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Propagation {
    /// The document stands on the target: an approval pins the target, and a change
    /// of the target makes the approval stale.
    Depends,
    /// The document points at the target for information: a target that is not fresh
    /// is a notice, never a staleness.
    Informs,
    /// The document takes the place of the target: it is a successor candidate of a
    /// deprecated target, and affects no freshness.
    Replaces,
}

impl Propagation {
    /// Every meaning, in the order a problem lists their words.
    pub const ALL: [Self; 3] = [Self::Depends, Self::Informs, Self::Replaces];

    /// The word of the meaning in a declaration and in the answers: `depends`,
    /// `informs` or `replaces`.
    pub fn word(self) -> &'static str {
        match self {
            Self::Depends => "depends",
            Self::Informs => "informs",
            Self::Replaces => "replaces",
        }
    }

    /// The meaning a word names, or none.
    pub fn from_word(word: &str) -> Option<Self> {
        find_word(word)
    }

    /// How strongly a link of this meaning that cannot be followed counts for the gate
    /// ([`FaultSeverity`]): the one place it is said. A key no document has is never a
    /// legitimate state, whatever the link means, so each meaning is an error.
    pub fn when_unresolved(self) -> FaultSeverity {
        match self {
            Self::Depends | Self::Informs | Self::Replaces => FaultSeverity::Error,
        }
    }
}

/// How strongly a fault counts for the gate (`check`). It has the two strengths
/// [`CoverSeverity`] has, and is a type of its own: what [`CoverSeverity`] says is about
/// `cover`, and a fault is not a gap.
///
/// It is also how strongly a notice of `check` counts where the declaration says it
/// ([`CheckRules`](super::CheckRules)), written as its word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FaultSeverity {
    /// The weaker strength: listed, and the check stays clean.
    Warn,
    /// The stronger strength: the check is not clean.
    Error,
}

impl FaultSeverity {
    /// Every strength, in the order a problem lists their words.
    pub const ALL: [Self; 2] = [Self::Warn, Self::Error];

    /// The word of the strength in a declaration: `warn` or `error`, the words of a
    /// cover's strength.
    pub fn word(self) -> &'static str {
        match self {
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }
}

impl Words for FaultSeverity {
    fn all() -> &'static [Self] {
        &FaultSeverity::ALL
    }

    fn word(self) -> &'static str {
        FaultSeverity::word(self)
    }
}

impl DeclWord for FaultSeverity {
    const OF: WordOf = WordOf::Strength;
}

impl Words for Cardinality {
    fn all() -> &'static [Self] {
        &Cardinality::ALL
    }

    fn word(self) -> &'static str {
        Cardinality::word(self)
    }
}

impl DeclWord for Cardinality {
    const OF: WordOf = WordOf::Count;
}

impl Words for Propagation {
    fn all() -> &'static [Self] {
        &Propagation::ALL
    }

    fn word(self) -> &'static str {
        Propagation::word(self)
    }
}

impl DeclWord for Propagation {
    const OF: WordOf = WordOf::Means;
}

impl Words for ArtifactPropagation {
    fn all() -> &'static [Self] {
        &Self::ALL
    }

    fn word(self) -> &'static str {
        ArtifactPropagation::word(self)
    }
}

/// What a link to an artifact (a thing outside the documents) means for freshness:
/// one of the two meanings of [`Propagation`] an artifact can have.
///
/// There is no `Replaces`: an artifact takes no document's place, so a declaration
/// that says so is refused ([`SchemaProblem::ArtifactReplaces`](super::SchemaProblem::ArtifactReplaces)) and the type cannot
/// hold it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactPropagation {
    /// The document stands on the artifact: an approval pins what is there (rule
    /// A2), and a change makes the approval stale (A3).
    Depends,
    /// The document points at the artifact for information; it changes no freshness.
    Informs,
}

impl ArtifactPropagation {
    /// Every meaning a link to artifacts can have: the meanings of
    /// [`Propagation::ALL`] that [`of`](Self::of) takes, in their order. The schema of
    /// the declaration lists their words from it, and so do the problems that refuse
    /// `replaces` on a link to artifacts or on a preset
    /// ([`in_words`](Self::in_words)).
    pub const ALL: [Self; 2] = [Self::Depends, Self::Informs];

    /// The meaning of a link to artifacts that a [`Propagation`] is, or none when an
    /// artifact cannot have it (`replaces`): the one judgement of which meanings a link
    /// to artifacts or a preset takes.
    pub fn of(propagation: Propagation) -> Option<Self> {
        match propagation {
            Propagation::Depends => Some(Self::Depends),
            Propagation::Informs => Some(Self::Informs),
            Propagation::Replaces => None,
        }
    }

    /// The words of [`ALL`](Self::ALL), as a problem says them: `depends or informs`.
    pub fn in_words() -> String {
        Self::ALL.map(Self::word).join(" or ")
    }

    /// The word of the meaning in a declaration: the word of the [`Propagation`] it
    /// is one of.
    pub fn word(self) -> &'static str {
        self.propagation().word()
    }

    /// The meaning as a [`Propagation`], for an answer that lists every link.
    pub fn propagation(self) -> Propagation {
        match self {
            Self::Depends => Propagation::Depends,
            Self::Informs => Propagation::Informs,
        }
    }
}

/// A kind of link a book declares to artifacts: things outside the documents, named
/// in one [`Space`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactLinkKind {
    /// The space its names are in (`space` in the declaration, which every link to
    /// artifacts writes: there is no space a link has when it names none). One of
    /// the spaces [`Schema::validate`](super::Schema::validate) was given.
    pub space: Space,
    /// How many names a document writes.
    pub cardinality: Cardinality,
    /// What the link means for freshness.
    pub propagation: ArtifactPropagation,
    /// What of each artifact is compared (`compare` in the declaration; `bytes` when
    /// it says none).
    pub comparison: Comparison,
    /// How strongly, and which, of the names in its space are expected to be reached
    /// by this link from a document no decision went against; `None` when none is
    /// expected. One that is not reached is a gap of the cover assessment, with the
    /// strength.
    pub cover: Option<ArtifactCover>,
}

/// What a link to artifacts expects to reach: the names of its space a [`Selection`]
/// takes, with how strongly ([`CoverSeverity`]); and, when it declares `parts`, the
/// link of its book through which each part a listing could not list whole is
/// expected to be reached, whole.
///
/// A cover that declares no `parts` reads a listing in parts as one that is not the
/// whole ([`NameListing::Parted`](super::super::artifact::NameListing::Parted)), as it
/// reads any other. One that does takes the names listed by name, and each part as the
/// one artifact the part is, reached only through that link: a link of the same book,
/// to artifacts, that depends on what it names and compares its content, as
/// [`Schema::validate`](super::Schema::validate) holds it to. Its `parts` may lower the
/// gap of a part no document reaches to `warn` under an `error` cover
/// ([`part_severity`](Self::part_severity)).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactCover {
    severity: CoverSeverity,
    selection: Selection,
    parts: Option<(EntryName, PartsStrength)>,
}

/// The strength `parts` declares for a part, beside its cover: the same as the cover,
/// or lowered below it. It does not copy the cover's strength: what a part comes to is
/// [`ArtifactCover::part_severity`]'s to say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PartsStrength {
    /// Not written, or the cover's own strength.
    AsCover,
    /// `warn` under an `error` cover.
    Lowered,
}

/// The strength of the gap of a part a listing could not list whole and no document
/// reaches, once its cover's strength is known: the cover's, or lowered to
/// [`Warn`](CoverSeverity::Warn) by the cover's `parts` (`parts = { whole = "<link>",
/// strength = "warn" }` under an `error` cover).
///
/// Told by [`ArtifactCover::part_severity`] alone. It keeps the two apart so that what
/// is said of a part can say which: a part lowered is a warning the project declared,
/// not a cover that only warns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartSeverity {
    /// The strength of the cover.
    AsCover(CoverSeverity),
    /// Lowered to `warn` by the cover's `parts`, under an `error` cover.
    Lowered,
}

impl PartSeverity {
    /// The strength the gap has: the cover's, or [`Warn`](CoverSeverity::Warn) when
    /// lowered.
    pub fn severity(self) -> CoverSeverity {
        match self {
            Self::AsCover(severity) => severity,
            Self::Lowered => CoverSeverity::Warn,
        }
    }
}

impl ArtifactCover {
    /// The names `selection` takes, expected with this strength, with no `parts`.
    pub fn new(severity: CoverSeverity, selection: Selection) -> Self {
        Self {
            severity,
            selection,
            parts: None,
        }
    }

    /// The same cover, taking each part whole through the link `whole`, at the
    /// strength `declared` (`parts.strength`, when written). Read by [`read_cover`]
    /// alone: refuses a strength above the cover's, so that no part is ever held more
    /// strongly than its cover, and a lowered part is only ever under an `error` cover.
    fn with_parts(
        self,
        whole: EntryName,
        declared: Option<CoverSeverity>,
    ) -> Result<Self, CoverRefusal> {
        let strength = match (declared, self.severity) {
            (None, _)
            | (Some(CoverSeverity::Error), CoverSeverity::Error)
            | (Some(CoverSeverity::Warn), CoverSeverity::Warn) => PartsStrength::AsCover,
            (Some(CoverSeverity::Warn), CoverSeverity::Error) => PartsStrength::Lowered,
            (Some(declared @ CoverSeverity::Error), CoverSeverity::Warn) => {
                return Err(CoverRefusal::PartsStrength(declared.word().to_owned()));
            }
        };
        Ok(Self {
            parts: Some((whole, strength)),
            ..self
        })
    }

    /// The link of the book through which each part a listing could not list whole is
    /// taken whole (`parts = { whole = "<link>" }`), when the cover declares one.
    pub fn parts_whole(&self) -> Option<&EntryName> {
        self.parts.as_ref().map(|(whole, _)| whole)
    }

    /// The strength of the gap of a part no document reaches: lowered when the cover's
    /// `parts` say so, otherwise the cover's (a cover without `parts` too).
    ///
    /// The one rule of a part's strength: the assessment of coverage and the list of
    /// what nobody reaches each ask it, and neither decides it again.
    pub fn part_severity(&self) -> PartSeverity {
        match &self.parts {
            Some((_, PartsStrength::Lowered)) => PartSeverity::Lowered,
            Some((_, PartsStrength::AsCover)) | None => PartSeverity::AsCover(self.severity),
        }
    }

    /// How strongly the names are expected to be reached.
    pub fn severity(&self) -> CoverSeverity {
        self.severity
    }

    /// Which names of the space are expected to be reached: opaque to the domain,
    /// read by the adapter of the space.
    pub fn selection(&self) -> &Selection {
        &self.selection
    }
}

/// The name no book can have: the word a declaration uses for the target of a link to
/// artifacts (`target = "artifact"`), so that the word never names a book as well.
pub const ARTIFACT_TARGET: &str = "artifact";

/// A kind of link a book declares to another book.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkKind {
    /// The book the link points into.
    pub target: BookName,
    /// The grammar of the keys of that book, put here by [`Schema::validate`](super::Schema::validate) (which
    /// has refused a link into a book it does not declare), so that a key written in
    /// the link is read without asking the schema for the book again.
    pub(in crate::domain::shelf) target_key: KeyPattern,
    /// How many links a document holds.
    pub cardinality: Cardinality,
    /// What the link means for freshness.
    pub propagation: Propagation,
    /// How strongly, and which, of the documents of the target book are expected to be
    /// reached by this link from a document that counts ([`BookCover`] says which);
    /// `None` when none is expected ([`CoverDecl`] says how `cover` is written). One that
    /// is expected and not reached is a
    /// [`Notice::NotCovered`](super::super::freshness::Notice::NotCovered) on it, with the
    /// strength, and is listed by a check of the books; its freshness is unchanged. A
    /// link into its own book is met only by another document of that book, so the
    /// first of a chain of `depends` links within one book can never be reached.
    pub cover: Option<BookCover>,
}

/// How strongly a covering link expects to reach the documents it expects of its
/// target book ([`BookCover`]). What each strength does to a check of the books is
/// stated on [`BooksCheck::is_clean`](crate::app::shelf::BooksCheck::is_clean).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CoverSeverity {
    /// The weaker strength.
    Warn,
    /// The stronger strength.
    Error,
}

impl CoverSeverity {
    /// The strength `cover` declares, or none.
    ///
    /// | `cover` | strength |
    /// |---|---|
    /// | not written, or `false` | none |
    /// | `true` or `"error"` | [`Error`](Self::Error) |
    /// | `"warn"` | [`Warn`](Self::Warn) |
    /// | any other word | refused: the word, as written |
    /// | a table | refused here: this reads a truth value or a word, and the reader of a link's `cover` reads a table |
    pub fn read(decl: &CoverDecl) -> Result<Option<Self>, String> {
        match decl {
            CoverDecl::Truth(false) => Ok(None),
            CoverDecl::Truth(true) => Ok(Some(Self::Error)),
            CoverDecl::Word(word) => Self::of_word(word).map(Some).ok_or_else(|| word.clone()),
            CoverDecl::Table { .. } => Err("a table".to_owned()),
        }
    }

    /// Every strength, in the order a problem lists their words.
    pub(in crate::domain::shelf) const ALL: [Self; 2] = [Self::Warn, Self::Error];

    /// The strength a word names: `warn` or `error`.
    fn of_word(word: &str) -> Option<Self> {
        find_word(word)
    }

    /// The word of the strength in a declaration and in the answers: `warn` or
    /// `error`.
    pub fn word(self) -> &'static str {
        match self {
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }
}

impl Words for CoverSeverity {
    fn all() -> &'static [Self] {
        &Self::ALL
    }

    fn word(self) -> &'static str {
        CoverSeverity::word(self)
    }
}

/// `cover` on a link, as declared: a truth value, a word or a table, read by
/// [`CoverSeverity::read`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoverDecl {
    /// `true` or `false`.
    Truth(bool),
    /// A word, as written.
    Word(String),
    /// A table: `{ strength, include, exclude, parts }` for a link to artifacts, `{
    /// strength, where }` for a link into a book, as written.
    Table {
        /// The strength, as a word, when written (a strength not written is `error`).
        strength: Option<String>,
        /// The texts to include, as written.
        include: Vec<String>,
        /// The texts to leave out, as written.
        exclude: Vec<String>,
        /// How the parts a listing could not list whole are taken, when written.
        parts: Option<PartsDecl>,
        /// The conditions of `where`, each field and text as written, in the order the
        /// reader of the file gives them; none when it is not written.
        where_: Vec<WhereDecl>,
    },
}

/// `parts` of the `cover` of a link to artifacts, as declared: `{ whole = "<link>",
/// strength = "warn" }`, the link of the same book through which each part a listing
/// could not list whole is taken whole, and the strength of the gap of a part no
/// document reaches, when written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartsDecl {
    /// The name of the link, as written.
    pub whole: String,
    /// The strength of a part, as a word, when written: `warn`, or `error` under an
    /// `error` cover. Not written, a part has its cover's strength
    /// ([`ArtifactCover::part_severity`]).
    pub strength: Option<String>,
}

/// What a link points at, as the reader of its `cover` needs to know it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CoverTo {
    /// A book: `cover` is a strength, or a table of a strength and a `where`.
    Book,
    /// Artifacts: `cover` is a table of a selection, with a strength when it is not
    /// `error`.
    Artifacts,
}

/// What the `cover` of a link comes to once read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ReadCover {
    /// Not written, or `false`: nothing is expected.
    Nothing,
    /// A strength, and the conditions of a `where` as written: the documents of the
    /// book the link points into that [`BookCover`] says are expected. The conditions
    /// are read against the fields of that book once the books are known together.
    Book(DraftCover),
    /// A strength and a selection: the names the selection takes are expected.
    Artifacts(ArtifactCover),
}

/// The `cover` of a link into a book as far as it can be read before the target book
/// is: its strength, and the conditions of its `where` as written, if it has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct DraftCover {
    /// How strongly the link expects the documents it takes.
    pub(super) severity: CoverSeverity,
    /// The conditions of `where`; none when it is not written.
    pub(super) r#where: Option<NonEmptyVec<WhereDecl>>,
}

/// Why a `cover` is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum CoverRefusal {
    /// A word that is no strength, as written.
    Word(String),
    /// A table with `include`, `exclude` or `parts` on a link into a book.
    SelectionOnBookLink,
    /// A table with a `where` on a link to artifacts.
    WhereOnArtifactLink,
    /// `true` or a strength alone on a link to artifacts, which takes a selection.
    NeedsSelection,
    /// A selection that cannot be made.
    Selection(SelectionProblem),
    /// `parts` that name no link a part can be taken whole through, as written.
    Parts {
        /// The link named, as written.
        whole: String,
        /// Why it cannot take a part.
        why: PartsProblem,
    },
    /// A strength of `parts` that is no strength, or one above its cover's (`error`
    /// under a `warn` cover), as written.
    PartsStrength(String),
}

/// Why the link `parts = { whole = "<link>" }` names cannot take a part whole: a part
/// is reached only through a link of the same book to artifacts that depends on what
/// it names and reads its content, so that a link that only informs, or that sees no
/// edit, never stands for a part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PartsProblem {
    /// The book declares no link of that name.
    #[error("the book declares no link of that name")]
    NoSuchLink,
    /// The link points into a book: a part is an artifact.
    #[error("it points into a book, and a part is an artifact")]
    IntoABook,
    /// The link does not depend on what it names (it informs): nothing stands on it.
    #[error(
        "it does not mean `depends`, and a part is taken whole only through a link that depends on it"
    )]
    NotDepends,
    /// The link compares that an artifact is there, and sees no edit of it.
    #[error(
        "it compares `presence`, and a part is taken whole only through a link that reads its content"
    )]
    Presence,
    /// The link's own `compare` is not one, so what it compares cannot be told.
    #[error("its `compare` is not one")]
    NoComparison,
}

/// A link of the book a `parts` names, as the book declares it: what the reader of
/// `parts` judges it by. The check of the declaration says it of each name
/// ([`Schema::validate`](super::Schema::validate)); whether such a link can take a
/// part is [`read_cover`]'s alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum PartsLink {
    /// The book declares no link of that name.
    Undeclared,
    /// A link into a book.
    IntoABook,
    /// A link to artifacts, with what it means and what it compares (none when its
    /// `compare` is not one).
    ToArtifacts {
        /// What it means for freshness.
        propagation: Propagation,
        /// What it compares, when that can be read.
        comparison: Option<Comparison>,
    },
}

/// The link `parts` names for a part to be taken whole through, as `link_of` says
/// the book declares it, or why it cannot take one.
fn parts_whole(
    whole: &str,
    link_of: &dyn Fn(&str) -> PartsLink,
) -> Result<EntryName, PartsProblem> {
    match link_of(whole) {
        PartsLink::Undeclared => Err(PartsProblem::NoSuchLink),
        PartsLink::IntoABook => Err(PartsProblem::IntoABook),
        PartsLink::ToArtifacts { propagation, .. } if propagation != Propagation::Depends => {
            Err(PartsProblem::NotDepends)
        }
        PartsLink::ToArtifacts {
            comparison: None, ..
        } => Err(PartsProblem::NoComparison),
        PartsLink::ToArtifacts {
            comparison: Some(Comparison::Presence),
            ..
        } => Err(PartsProblem::Presence),
        PartsLink::ToArtifacts {
            comparison: Some(Comparison::Bytes | Comparison::Lines { .. }),
            ..
        } => EntryName::new(whole).map_err(|_| PartsProblem::NoSuchLink),
    }
}

/// The `cover` of a link as declared, read for what the link points at.
///
/// The one reading of it: [`Schema::validate`](super::Schema::validate) reads every
/// link's `cover` with it, and so does [`Schema::selection_asks`](super::Schema::selection_asks),
/// which asks the adapters of the spaces about the selections it finds. A selection is
/// kept as written ([`Selection`] is opaque here); whether a space reads it is the
/// adapter's to say, not this reader's.
///
/// | `to` | `cover` | read as |
/// |---|---|---|
/// | any | not written, or `false` | [`ReadCover::Nothing`] |
/// | a book | `true`, `"error"` or `"warn"` | [`ReadCover::Book`] ([`CoverSeverity::read`]), the whole book ([`BookCover`]) |
/// | a book | a table of `strength` (`error` when not written) and `where`; an empty `include` or `exclude`, and an empty `where`, are read as not written | [`ReadCover::Book`], taking the documents `where` selects ([`BookCover`]) |
/// | a book | a table with `include`, `exclude` or `parts` | refused ([`CoverRefusal::SelectionOnBookLink`]) |
/// | artifacts | a table with a `where` that is not empty | refused ([`CoverRefusal::WhereOnArtifactLink`]) |
/// | artifacts | a table (`strength` `error` when not written, `include`, `exclude`) | [`ReadCover::Artifacts`] |
/// | artifacts | `true`, `"error"` or `"warn"` | refused ([`CoverRefusal::NeedsSelection`]) |
/// | any | a word that is no strength, as the strength of a table or alone | refused ([`CoverRefusal::Word`]) |
/// | artifacts | a table whose selection cannot be made | refused ([`CoverRefusal::Selection`]) |
/// | artifacts | a table with `parts = { whole = "<link>" }`, `<link>` a link of the same book (as `link_of` says it declares it) to artifacts that means `depends` and compares `bytes` or `lines` | [`ReadCover::Artifacts`], taking each part whole through `<link>` |
/// | artifacts | a table with `parts` naming any other link, or none of the book | refused ([`CoverRefusal::Parts`], [`PartsProblem`]) |
/// | artifacts | `parts.strength` not written, or the cover's own strength | a part at the cover's strength ([`PartSeverity::AsCover`]) |
/// | artifacts | `parts.strength = "warn"` under an `error` cover | a part lowered to `warn` ([`PartSeverity::Lowered`]) |
/// | artifacts | `parts.strength = "error"` under a `warn` cover, or a word that is no strength | refused ([`CoverRefusal::PartsStrength`]) |
///
/// The one place what `parts` may name is decided. Whether the parts a listing gives
/// are of the space of that link is known only once the listing is made, and is the
/// assessment of coverage's to tell ([`coverage::assess`](super::super::coverage::assess)).
/// A `parts` over a space whose adapter never answers in parts is no problem: it takes
/// nothing.
pub(super) fn read_cover(
    decl: Option<&CoverDecl>,
    to: CoverTo,
    link_of: &dyn Fn(&str) -> PartsLink,
) -> Result<ReadCover, CoverRefusal> {
    let Some(decl) = decl else {
        return Ok(ReadCover::Nothing);
    };
    match (to, decl) {
        (_, CoverDecl::Truth(false)) => Ok(ReadCover::Nothing),
        (
            CoverTo::Book,
            CoverDecl::Table {
                strength,
                include,
                exclude,
                parts,
                where_,
            },
        ) => {
            if !include.is_empty() || !exclude.is_empty() || parts.is_some() {
                return Err(CoverRefusal::SelectionOnBookLink);
            }
            let severity = match strength {
                None => CoverSeverity::Error,
                Some(word) => {
                    CoverSeverity::of_word(word).ok_or_else(|| CoverRefusal::Word(word.clone()))?
                }
            };
            Ok(ReadCover::Book(DraftCover {
                severity,
                r#where: NonEmptyVec::from_vec(where_.clone()).ok(),
            }))
        }
        (CoverTo::Book, decl) => Ok(CoverSeverity::read(decl)
            .map_err(CoverRefusal::Word)?
            .map_or(ReadCover::Nothing, |severity| {
                ReadCover::Book(DraftCover {
                    severity,
                    r#where: None,
                })
            })),
        (CoverTo::Artifacts, CoverDecl::Truth(true)) => Err(CoverRefusal::NeedsSelection),
        (CoverTo::Artifacts, CoverDecl::Word(word)) => match CoverSeverity::of_word(word) {
            Some(_) => Err(CoverRefusal::NeedsSelection),
            None => Err(CoverRefusal::Word(word.clone())),
        },
        (
            CoverTo::Artifacts,
            CoverDecl::Table {
                strength,
                include,
                exclude,
                parts,
                where_,
            },
        ) => {
            if !where_.is_empty() {
                return Err(CoverRefusal::WhereOnArtifactLink);
            }
            let severity = match strength {
                None => CoverSeverity::Error,
                Some(word) => {
                    CoverSeverity::of_word(word).ok_or_else(|| CoverRefusal::Word(word.clone()))?
                }
            };
            let selection = Selection::new(include.clone(), exclude.clone())
                .map_err(CoverRefusal::Selection)?;
            let cover = ArtifactCover::new(severity, selection);
            Ok(ReadCover::Artifacts(match parts {
                None => cover,
                Some(PartsDecl { whole, strength }) => {
                    let link = parts_whole(whole, link_of).map_err(|why| CoverRefusal::Parts {
                        whole: whole.clone(),
                        why,
                    })?;
                    let declared = match strength {
                        None => None,
                        Some(word) => Some(
                            CoverSeverity::of_word(word)
                                .ok_or_else(|| CoverRefusal::PartsStrength(word.clone()))?,
                        ),
                    };
                    cover.with_parts(link, declared)?
                }
            }))
        }
    }
}

/// A link of a book as declared, into a book or to artifacts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeclaredLink {
    /// A link into a book.
    Book(LinkKind),
    /// A link to artifacts.
    Artifact(ArtifactLinkKind),
}

impl DeclaredLink {
    pub(super) fn book(&self) -> Option<&LinkKind> {
        match self {
            Self::Book(kind) => Some(kind),
            Self::Artifact(_) => None,
        }
    }

    pub(super) fn artifact(&self) -> Option<&ArtifactLinkKind> {
        match self {
            Self::Artifact(kind) => Some(kind),
            Self::Book(_) => None,
        }
    }
}

/// The `cover` of a link into a book: how strongly the link expects the documents of
/// its target book to be reached, and which of them.
///
/// **Which documents a covering link into a book expects** (the one statement of the
/// rule; what else says it links here): a document of the target book that counts and
/// that the cover's selection takes.
///
/// - A document **counts** when no decision went against it
///   ([`NotStanding`](super::super::ledger::NotStanding)).
/// - The **selection** is the cover's `where`, written
///   `cover = { strength = "error", where = { <field> = "<text>" } }`. A cover without
///   one takes every document of the book. A document meets a selection when it meets
///   every one of its conditions (they combine by AND), and a condition is read as
///   `status --where <field>=<text>` is: the text is read in the type the target book
///   declares for the field, and the document's value must equal it, or, for a list or
///   tags, hold it as an item ([`ValueWant`]). A document that does not write the field
///   is not selected.
///
/// A document the link expects that no document that counts reaches through it is a gap
/// ([`CoverGap`](super::super::coverage::CoverGap)), with the strength of the cover. A
/// document the link does not expect is no gap and has no notice. Whether a document is
/// expected is told by [`Doc::is_expected_by`](super::super::doc::Doc::is_expected_by)
/// alone, and how it stands with the link by
/// [`assess`](super::super::coverage::assess).
///
/// It is made by [`Schema::validate`](super::Schema::validate), which reads the
/// selection against the fields the target book declares, so that no cover holds a
/// condition on a field the book does not declare.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookCover {
    severity: CoverSeverity,
    selection: Option<DocSelection>,
}

impl BookCover {
    /// A cover with this strength, taking the documents `selection` takes, or every
    /// document of the book when it is none.
    pub(super) fn new(severity: CoverSeverity, selection: Option<DocSelection>) -> Self {
        Self {
            severity,
            selection,
        }
    }

    /// How strongly the link expects the documents it takes to be reached.
    pub fn severity(&self) -> CoverSeverity {
        self.severity
    }

    /// The documents of the book the cover takes, when it takes only some; none when
    /// it takes every document of the book.
    pub fn selection(&self) -> Option<&DocSelection> {
        self.selection.as_ref()
    }
}

/// The documents a cover takes: those that meet every condition of its `where`.
///
/// Each condition holds a [`ValueWant`], a type of [`doc`](super::super::doc): the
/// reading of a text as a value of a field belongs to the document, and the declaration
/// borrows it rather than copying it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocSelection {
    conditions: NonEmptyVec<WhereCondition>,
}

impl DocSelection {
    /// The conditions `decls` write, each read against the fields the target book
    /// declares (`target_fields`), or every one that cannot be read, each with the
    /// problem it has. The one reading of a `where`.
    pub(super) fn read(
        target_fields: &Declared<EntryName, FieldDecl>,
        decls: &NonEmptyVec<WhereDecl>,
    ) -> Result<Self, NonEmptyVec<WhereRefusal>> {
        let read = |decl: &WhereDecl| {
            WhereCondition::read(target_fields, decl).map_err(|why| WhereRefusal {
                field: decl.field.clone(),
                value: decl.value.clone(),
                why,
            })
        };
        let mut conditions = Vec::new();
        let mut refusals = Vec::new();
        for result in decls.iter().skip(1).map(&read) {
            match result {
                Ok(condition) => conditions.push(condition),
                Err(refusal) => refusals.push(refusal),
            }
        }
        match read(decls.first()) {
            Err(first) => Err(NonEmptyVec::new(first, refusals)),
            Ok(first) => {
                let mut refusals = refusals.into_iter();
                match refusals.next() {
                    Some(head) => Err(NonEmptyVec::new(head, refusals.collect())),
                    None => Ok(Self {
                        conditions: NonEmptyVec::new(first, conditions),
                    }),
                }
            }
        }
    }

    /// The conditions, in the order the declaration was read in ([`CoverDecl::Table`]:
    /// the reader of the file gives them in the order of their fields' names).
    pub fn conditions(&self) -> &NonEmptyVec<WhereCondition> {
        &self.conditions
    }
}

/// One condition of a `where`: a field of the target book, and the value it is wanted
/// to hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhereCondition {
    field: EntryName,
    written: NonBlank,
    want: ValueWant,
}

impl WhereCondition {
    fn read(
        target_fields: &Declared<EntryName, FieldDecl>,
        decl: &WhereDecl,
    ) -> Result<Self, WhereMiss> {
        let field = EntryName::new(&decl.field).map_err(|_| WhereMiss::NoSuchField)?;
        let declared = target_fields.get(&field).ok_or(WhereMiss::NoSuchField)?;
        let written = NonBlank::new(decl.value.as_str()).map_err(|_| WhereMiss::EmptyValue)?;
        let want = ValueWant::read(&declared.ty, &written)
            .map_err(|miss| WhereMiss::NotOfField(Box::new(miss)))?;
        Ok(Self {
            field,
            written,
            want,
        })
    }

    /// The field of the target book.
    pub fn field(&self) -> &EntryName {
        &self.field
    }

    /// The value, as written, for an answer to say.
    pub fn written(&self) -> &NonBlank {
        &self.written
    }

    /// What the field is wanted to hold, read in its type.
    pub fn want(&self) -> &ValueWant {
        &self.want
    }
}

/// One condition of a `where`, as written: the field and the text, both as the
/// declaration has them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhereDecl {
    /// The field of the target book, as written.
    pub field: String,
    /// The value, as written.
    pub value: String,
}

/// A condition of a `where` that cannot be read, as written, with why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhereRefusal {
    /// The field, as written.
    pub field: String,
    /// The value, as written.
    pub value: String,
    /// Why the condition cannot be read.
    pub why: WhereMiss,
}

/// Why a condition of a `where` cannot be read against the target book.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum WhereMiss {
    /// The field is no name of a field, or the target book declares no field of that
    /// name.
    #[error("the book declares no such field")]
    NoSuchField,
    /// The value is empty or blank: a condition names the value a field holds.
    #[error("the value is empty: a condition names the value a field holds")]
    EmptyValue,
    /// The value is no value of the field in the type the book declares for it.
    #[error("it is no value of the field: {0}")]
    NotOfField(Box<WantMiss>),
}
