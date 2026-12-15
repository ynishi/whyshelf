//! The answer of `map` ([`MapOut`]): what the declaration says, its books with their
//! keys and fields and its links with what they point at, the macros it vouches for,
//! and the drawing of them.

use std::borrow::Cow;
use std::collections::BTreeMap;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Serialize, Serializer};
use whyshelf_core::app::shelf::MapReport;
use whyshelf_core::domain::shelf::artifact::Selection;
use whyshelf_core::domain::shelf::map::MapTarget;
use whyshelf_core::domain::shelf::schema::{
    ArtifactCover, BookCover, CoverSeverity, FieldKind, FieldPresence, FieldType, KeyPattern,
    PresetOrigin, ScalarType, WithoutFrontMatter,
};

use super::words::schema_problem;
use crate::books::respond::Passing;

/// The answer of `map`: what the declaration says.
#[derive(Debug, Serialize, JsonSchema)]
pub struct MapOut {
    /// The problems of the declaration, as `check` gives them; when there are any,
    /// there is no book, no link and no drawing. The status of the command is made from
    /// whether this field is empty.
    pub schema_problems: Vec<String>,
    /// The books, in the order of the declaration.
    pub books: Vec<MapBookOut>,
    /// The links, book by book and within a book in the order of the declaration.
    pub links: Vec<MapLinkOut>,
    /// The vocabularies, in the order of the declaration, each with its words and no
    /// count of their use (`vocabulary` answers that); empty when the declaration
    /// cannot be used.
    pub vocabularies: Vec<MapVocabularyOut>,
    /// The macros the project vouches for, by space (`[space.<space>] vouch`), each
    /// space's words as written, in their order; a space with none is not named. Empty
    /// when the declaration cannot be used.
    pub vouch: BTreeMap<String, Vec<String>>,
    /// The books and links drawn as text, for a person to read at a glance; null when
    /// the declaration cannot be used. It draws what the declaration says and nothing
    /// more, in its order, and is the same for the same declaration.
    ///
    /// One block per book: a header (its name, the grammar of its keys, its
    /// description), then one line per link (its name, its meaning, its cover, its
    /// count, its preset, and what it points at). Every column is aligned across the
    /// whole drawing: the headers with one another, and the links of every block with
    /// one another.
    ///
    /// ```text
    /// decision      DEC-  how it is met
    /// ├─ serves    depends   cover  1..   ──► requirement
    /// └─ replaces  replaces         0..1  ──► decision (own book)
    /// verification  V-    how a decision is checked
    /// ├─ tests     depends          0..   ──► artifact space=file  compare=lines ignore="#","//"
    /// └─ checks    depends   cover  1..   ──► decision
    /// ```
    ///
    /// A count is `1` (one), `0..1` (optional), `0..` (many) or `1..` (at least one).
    /// A covering link shows `cover` when its strength is `error` and `cover(warn)`
    /// when it is `warn`; one into a book that selects documents shows
    /// ` where <field>=<value>` after it, the conditions joined by `,` in the order of
    /// their fields' names;
    /// one to artifacts that covers also shows its selection after
    /// the comparison, `include="..."` and then `exclude="..."` (each text quoted,
    /// `exclude` only when there is one). The column of `cover` is in every block when
    /// any link of the declaration covers, and in none when none does. A link to
    /// artifacts expanded from a preset shows `preset=<name>`, and
    /// `preset=<name>(default)` when it is the default; its column, after the count,
    /// is likewise in every block or in none. The values after `artifact` are the
    /// link's, whichever preset gave them. A link into the book that holds it ends in
    /// `(own book)`. Each prefix `ignore` names is a quoted string, escaped as JSON
    /// escapes it, so a prefix that holds a comma or a quote reads as one; they are
    /// joined by `,`, sorted. A book with no link is its header alone.
    pub diagram: Option<String>,
}

impl Passing for MapOut {
    type Says = bool;

    /// Whether `schema_problems` is empty.
    fn says(&self) -> bool {
        self.schema_problems.is_empty()
    }
}

/// A vocabulary of `map`: a name and the words a `tags` field of it may hold.
#[derive(Debug, Serialize, JsonSchema)]
pub struct MapVocabularyOut {
    /// The name, which a `tags` field names as the vocabulary it holds words of.
    pub name: String,
    /// The words, sorted, not in the order written: the model keeps them as a set.
    pub words: Vec<String>,
}

/// A book of `map`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct MapBookOut {
    /// The name.
    pub name: String,
    /// The directory.
    pub dir: String,
    /// The patterns of `include`, relative to the directory, as written; null when
    /// not written, which is every `.md` file under the directory.
    pub include: Option<Vec<String>>,
    /// The patterns of `exclude`, relative to the directory, as written; null when
    /// not written.
    pub exclude: Option<Vec<String>>,
    /// What a file in range with no front matter is, `invalid` or `skip`, as
    /// written; null when not written, which is `invalid`.
    pub without_front_matter: Option<&'static str>,
    /// The grammar of its keys.
    pub key: KeyGrammarOut,
    /// What it is for, when the declaration says.
    pub description: Option<String>,
    /// Its fields, in the order of the declaration.
    pub fields: Vec<MapFieldOut>,
}

/// The grammar of the keys of a book.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum KeyGrammarOut {
    /// `<prefix>-<number or name>`.
    Prefix {
        /// The prefix, without the `-`.
        prefix: String,
    },
    /// A path of lowercase words.
    Slug,
}

/// A field of a book of `map`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct MapFieldOut {
    /// The name.
    pub name: String,
    /// The type, with what that type carries.
    #[serde(flatten)]
    pub form: MapFieldFormOut,
    /// Whether a document must carry it.
    pub required: bool,
}

/// The type of a field of `map` and what it carries, told apart by `type`: an
/// `enum` carries its `words`, a field of `tags` its `vocabulary`, any other type
/// neither.
///
/// Why one form for each: a key that means something for one type alone would be
/// there, empty, for every type, and a new type would add one more. Here each form
/// holds the keys of its type alone, and `type` says which form it is: in the
/// schema by the word of `type` (the words of the three forms are not the same) and
/// by the keys each form requires.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum MapFieldFormOut {
    /// A type that is one word: `text`, `line`, `integer`, `bool` or `list`.
    Plain {
        /// The type as the declaration writes it.
        #[serde(rename = "type")]
        ty: ScalarWord,
    },
    /// An `enum`.
    Enum {
        /// The type: `enum`.
        #[serde(rename = "type")]
        ty: EnumWord,
        /// The words of the enum, sorted, not in the order written: the model keeps
        /// them as a set, as a pin's canon does. Never empty.
        #[schemars(length(min = 1))]
        words: Vec<String>,
    },
    /// A field of `tags`.
    Tags {
        /// The type: `tags`.
        #[serde(rename = "type")]
        ty: TagsWord,
        /// The vocabulary the field holds words of, which `vocabularies` lists with
        /// its words.
        vocabulary: String,
    },
}

impl MapFieldFormOut {
    /// The form of the type of a field: the one place a type is made into the form
    /// of an answer.
    pub(super) fn of(ty: &FieldType) -> Self {
        match ty {
            FieldType::Scalar(scalar) => Self::Plain {
                ty: ScalarWord(*scalar),
            },
            FieldType::Enum(words) => Self::Enum {
                ty: EnumWord,
                words: words.iter().map(ToString::to_string).collect(),
            },
            FieldType::Tags(vocabulary) => Self::Tags {
                ty: TagsWord,
                vocabulary: vocabulary.name().to_string(),
            },
        }
    }
}

/// The word of a scalar type, as [`ScalarType::word`] says it.
///
/// Why a type of its own: the word is core's, and a serde tag could only write it a
/// second time. Its schema is a string that is one of the words of
/// [`ScalarType::ALL`].
#[derive(Debug, Clone, Copy)]
pub struct ScalarWord(ScalarType);

impl Serialize for ScalarWord {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.0.word())
    }
}

impl JsonSchema for ScalarWord {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("ScalarWord")
    }

    fn json_schema(_generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "The word of a type that is one word in a declaration.",
            "type": "string",
            "enum": ScalarType::ALL.map(ScalarType::word)
        })
    }
}

/// The word of an `enum`, as [`FieldKind::Enum`] says it. Its schema is that word
/// alone.
#[derive(Debug, Clone, Copy)]
pub struct EnumWord;

impl Serialize for EnumWord {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(FieldKind::Enum.word())
    }
}

impl JsonSchema for EnumWord {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("EnumWord")
    }

    fn json_schema(_generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "The word of an enum.",
            "type": "string",
            "const": FieldKind::Enum.word()
        })
    }
}

/// The word of a field of `tags`, as [`FieldKind::Tags`] says it. Its schema is
/// that word alone.
#[derive(Debug, Clone, Copy)]
pub struct TagsWord;

impl Serialize for TagsWord {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(FieldKind::Tags.word())
    }
}

impl JsonSchema for TagsWord {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("TagsWord")
    }

    fn json_schema(_generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "The word of a field of tags.",
            "type": "string",
            "const": FieldKind::Tags.word()
        })
    }
}

/// A link of `map`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct MapLinkOut {
    /// The book that holds it.
    pub from: String,
    /// The name.
    pub name: String,
    /// What it points at.
    pub target: MapTargetOut,
    /// `depends`, `informs` or `replaces`.
    pub means: &'static str,
    /// How many a document writes, as the declaration writes it: `one`,
    /// `optional`, `many` or `at-least-one`.
    pub count: &'static str,
    /// Whether the link is expected to reach what it covers, of either strength:
    /// every document of the target book that no decision went against (not denied,
    /// deprecated or retired) and that its `where` selects, or, for a link to
    /// artifacts, every name its `selection` takes.
    pub cover: bool,
    /// How strongly it is expected, beside `cover`: `warn` or `error`; null when
    /// `cover` is false.
    pub cover_severity: Option<&'static str>,
    /// For a link to artifacts with a `cover`, the selection of the names of its
    /// space that it expects to reach, as the declaration writes it; null for any
    /// other link.
    pub selection: Option<SelectionOut>,
    /// For a link into a book whose `cover` has a `where`, its conditions in the order
    /// of their fields' names, as the declaration is read (a table of TOML keeps no
    /// order; the documents it expects are those that meet all of them);
    /// null for any other link.
    pub r#where: Option<Vec<MapWhereOut>>,
    /// For a link to artifacts whose `cover` declares `parts = { whole = "<link>" }`,
    /// that link of the book, through which each part of a listing is taken whole;
    /// null for any other link.
    pub parts_whole: Option<String>,
    /// The name of the preset a link to artifacts was expanded from, the one it
    /// names or the default; null when there is none, and for a link into a book.
    /// The values in `target` are the link's, whichever it is.
    pub preset: Option<String>,
    /// Whether `preset` is the default (`[defaults] artifact`), beside `preset`:
    /// false when the link names its preset, or has none.
    pub preset_by_default: bool,
}

/// A condition of the `where` of the `cover` of a link into a book: a field of the
/// target book and the value it is wanted to hold, as the declaration writes it.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct MapWhereOut {
    /// The field of the target book.
    pub field: String,
    /// The value, as written.
    pub value: String,
}

/// The selection of the names a link to artifacts expects to reach, as the
/// declaration writes it: the texts are of the grammar of the space (for `file`, a
/// glob over the paths), and `map` keeps them as written.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct SelectionOut {
    /// What takes names.
    pub include: Vec<String>,
    /// What leaves names out.
    pub exclude: Vec<String>,
}

impl SelectionOut {
    /// The selection `selection` is, as written.
    pub(super) fn of(selection: &Selection) -> Self {
        Self {
            include: selection.include().to_vec(),
            exclude: selection.exclude().to_vec(),
        }
    }
}

/// What a link of `map` points at.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MapTargetOut {
    /// The documents of a book (which may be the book that holds the link).
    Book {
        /// The book.
        book: String,
    },
    /// Artifacts, by name in a space.
    Artifact {
        /// The space.
        space: String,
        /// What of each is compared: `bytes`, `lines` or `presence`.
        compare: &'static str,
        /// The prefixes of the lines `lines` leaves out, sorted, not in the order
        /// written: the model keeps them as a set, as a pin's canon does.
        ignore: Vec<String>,
    },
}

/// The answer of `map`.
pub fn map(report: &MapReport) -> MapOut {
    let map = match report {
        MapReport::SchemaInvalid(problems) => {
            return MapOut {
                schema_problems: problems.iter().map(schema_problem).collect(),
                books: Vec::new(),
                links: Vec::new(),
                vocabularies: Vec::new(),
                vouch: BTreeMap::new(),
                diagram: None,
            };
        }
        MapReport::Mapped(map) => map,
    };
    MapOut {
        schema_problems: Vec::new(),
        books: map
            .books
            .iter()
            .map(|book| MapBookOut {
                name: book.name.to_string(),
                dir: book.dir.as_rel().to_string(),
                include: book
                    .scope
                    .include()
                    .map(|patterns| patterns.iter().map(ToString::to_string).collect()),
                exclude: book
                    .scope
                    .exclude()
                    .map(|patterns| patterns.iter().map(ToString::to_string).collect()),
                without_front_matter: book
                    .scope
                    .without_front_matter_declared()
                    .map(WithoutFrontMatter::word),
                key: match &book.key {
                    KeyPattern::Prefixed(prefix) => KeyGrammarOut::Prefix {
                        prefix: prefix.to_string(),
                    },
                    KeyPattern::Slug => KeyGrammarOut::Slug,
                },
                description: book.description.as_ref().map(ToString::to_string),
                fields: book
                    .fields
                    .iter()
                    .map(|(name, decl)| MapFieldOut {
                        name: name.to_string(),
                        form: MapFieldFormOut::of(&decl.ty),
                        required: decl.presence == FieldPresence::Required,
                    })
                    .collect(),
            })
            .collect(),
        links: map
            .links
            .iter()
            .map(|link| {
                let (cover, preset, selection, parts_whole) = match &link.target {
                    MapTarget::Book { cover, .. } => {
                        (cover.as_ref().map(BookCover::severity), None, None, None)
                    }
                    MapTarget::Artifact { preset, cover, .. } => (
                        cover.as_ref().map(ArtifactCover::severity),
                        preset.as_ref(),
                        cover.as_ref().map(|c| SelectionOut::of(c.selection())),
                        cover
                            .as_ref()
                            .and_then(ArtifactCover::parts_whole)
                            .map(ToString::to_string),
                    ),
                };
                MapLinkOut {
                    from: link.from.to_string(),
                    name: link.name.to_string(),
                    target: match &link.target {
                        MapTarget::Book { book, .. } => MapTargetOut::Book {
                            book: book.to_string(),
                        },
                        MapTarget::Artifact {
                            space, comparison, ..
                        } => MapTargetOut::Artifact {
                            space: space.to_string(),
                            compare: comparison.kind_word(),
                            ignore: comparison
                                .ignored()
                                .map(|p| p.as_str().to_owned())
                                .collect(),
                        },
                    },
                    means: link.propagation.word(),
                    count: link.cardinality.word(),
                    cover: cover.is_some(),
                    cover_severity: cover.map(CoverSeverity::word),
                    selection,
                    r#where: match &link.target {
                        MapTarget::Book {
                            cover: Some(cover), ..
                        } => cover.selection().map(|selection| {
                            selection
                                .conditions()
                                .iter()
                                .map(|c| MapWhereOut {
                                    field: c.field().to_string(),
                                    value: c.written().to_string(),
                                })
                                .collect()
                        }),
                        _ => None,
                    },
                    parts_whole,
                    preset: preset.map(|p| p.name().to_string()),
                    preset_by_default: preset.is_some_and(PresetOrigin::is_default),
                }
            })
            .collect(),
        vocabularies: map
            .vocabularies
            .iter()
            .map(|vocabulary| MapVocabularyOut {
                name: vocabulary.name().to_string(),
                words: vocabulary.words().iter().map(ToString::to_string).collect(),
            })
            .collect(),
        vouch: map
            .vouched
            .iter()
            .map(|(space, vouched)| (space.to_string(), vouched.words().to_vec()))
            .collect(),
        diagram: Some(super::diagram::draw(map)),
    }
}
