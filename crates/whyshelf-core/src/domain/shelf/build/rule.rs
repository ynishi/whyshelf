//! The rules of the entries of a front matter: for each book, how each entry it declares
//! is read, and whether a file may leave one out.
//!
//! ```text
//!   Schema ──► ShelfRules::of ──► BookRules (one per book, the order of the declaration)
//!                                   ├─ key    the rule of `key:` in the book's grammar
//!                                   └─ entries  each declared entry with its rule:
//!                                               a field, a link into a book, a link to
//!                                               artifacts (`entry_rule`, the one match)
//! ```
//!
//! A rule is made once for a book, and the build reads every file of the book by it, so
//! how an entry is read is told in one place and what a file leaves out is told by the
//! same rule that reads what it writes. Whether an entry may be left out at all is
//! [`omission`], the one judgement of it: the readers of a field take it from there, and
//! so does the rule of [`Shelf::form_entries`](super::Shelf::form_entries) that leaves out
//! an entry a file need not hold.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use crate::domain::id::DocId;
use crate::domain::location::RelPath;
use crate::domain::nonempty::{NonBlank, NonEmptySet, OneLine};
use crate::domain::shape::{Entry, Presence, Shape, Table, TextForm};
use crate::domain::shelf::doc::{DocKey, FieldValue, ValueMiss};
use crate::domain::shelf::schema::{
    ArtifactLinkKind, BookSchema, Cardinality, DeclaredEntry, EntryName, FieldDecl, FieldPresence,
    FieldType, FieldWord, ID_ENTRY, ItemType, KEY_ENTRY, Reading, Schema, Vocabulary, WholeType,
    first_taking,
};

use super::{
    DocProblem, IdFault, Items, LinkItems, RawKind, RawValue, Written, read_id, read_items,
    read_key, read_link,
};

/// Whether a file of a book may leave an entry out, or write it saying nothing: the one
/// judgement of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Omission {
    /// The entry may be left out, and written with nothing in it: the build reads either
    /// as the entry not written, and tells no problem.
    May,
    /// The entry may not be left out: the build tells a problem for either.
    MustNot,
}

/// Whether a file may leave `entry` out: a field by its presence, a link by whether its
/// count admits none.
pub(super) fn omission(entry: DeclaredEntry<'_>) -> Omission {
    match entry {
        DeclaredEntry::Field(decl) => match decl.presence {
            FieldPresence::Optional => Omission::May,
            FieldPresence::Required => Omission::MustNot,
        },
        DeclaredEntry::Link(kind) => by_count(kind.cardinality),
        DeclaredEntry::Artifacts(kind) => by_count(kind.cardinality),
    }
}

/// A link may be left out when its count admits none. How many links a document may
/// write is `Cardinality::admits`'s to say, and this asks it.
fn by_count(cardinality: Cardinality) -> Omission {
    if cardinality.admits(0) {
        Omission::May
    } else {
        Omission::MustNot
    }
}

/// Whether a file may leave an entry out, as the entry of a shape says it: the same
/// judgement ([`Omission`]), told in the words of a shape.
fn presence(omission: Omission) -> Presence {
    match omission {
        Omission::May => Presence::Optional,
        Omission::MustNot => Presence::Required,
    }
}

/// The rule of one entry: how it is read, with the answer of the reader as it is, and
/// what a file may write for it.
pub(super) struct Rule<R> {
    /// The reader of what a file wrote for the entry.
    pub(super) read: R,
    /// What the reader takes: the shape of what a file may write for the entry.
    pub(super) shape: Shape,
}

/// The reader of an `id:` entry: an identity, or why there is none.
pub(super) type IdRead = for<'w> fn(Written<'w>) -> Result<DocId, IdFault>;

/// The rule of `id:`: the same for every book, so it is made once and holds nothing.
pub(super) const ID_RULE: Rule<IdRead> = Rule {
    read: read_id,
    shape: Shape::Text(TextForm::Id),
};

/// The reader of a `key:` entry, in the grammar of a book: a key, or what is wrong with it.
pub(super) type KeyRead<'b> = Box<dyn Fn(Written<'_>) -> Result<DocKey, DocProblem> + 'b>;

/// The rule of `key:` in the grammar of `book`. The grammar is the reader's: a file may
/// write any text that says something, and the reader tells whether it is a key.
pub(super) fn key_rule(book: &BookSchema) -> Rule<KeyRead<'_>> {
    Rule {
        read: Box::new(move |written: Written<'_>| read_key(book, written)),
        shape: Shape::Text(TextForm::NonBlank),
    }
}

/// The reader of a field or a link: what is wrong with what a file wrote goes to the
/// problems, and there is no value then.
pub(super) type Reads<'b, T> = Box<dyn Fn(Written<'_>, &mut Vec<DocProblem>) -> Option<T> + 'b>;

/// The rule of a field `name` as `decl` declares it. `omission` says what a file that
/// leaves it out, or writes nothing in it, comes to.
pub(super) fn field_rule<'b>(
    name: &'b EntryName,
    decl: &'b FieldDecl,
    omission: Omission,
) -> Rule<Reads<'b, FieldValue>> {
    let ValueRule { shape, read } = value_rule(&decl.ty);
    let shape = match omission {
        Omission::May => Shape::OneOf(vec![shape, Shape::Nothing]),
        Omission::MustNot => shape,
    };
    Rule {
        read: Box::new(
            move |written: Written<'_>, problems: &mut Vec<DocProblem>| {
                read_field(name, decl, omission, &read, written, problems)
            },
        ),
        shape,
    }
}

/// The rule of a link `name`, into a book or to artifacts, that holds as many as
/// `cardinality` admits.
pub(super) fn link_rule<'b>(
    name: &'b EntryName,
    cardinality: Cardinality,
) -> Rule<Reads<'b, LinkItems>> {
    Rule {
        read: Box::new(
            move |written: Written<'_>, problems: &mut Vec<DocProblem>| {
                read_link(name, cardinality, written, problems)
            },
        ),
        shape: link_shape(cardinality),
    }
}

/// What a file may write for a link: a list of texts that say something, as many as
/// `cardinality` admits ([`Cardinality::bounds`]), or nothing when none is admitted.
///
/// The two are the two arms of `read_link`: a list that is written holds an item
/// (`Written::of` reads an empty list, like `null` and a blank text, as nothing), so the
/// list has one item at the fewest even where the count admits none, and none is the
/// arm of nothing. So no value is taken by both, and a file is one or the other.
pub(super) fn link_shape(cardinality: Cardinality) -> Shape {
    let (at_least, at_most) = cardinality.bounds();
    let list = Shape::List {
        item: Box::new(Shape::Text(TextForm::NonBlank)),
        at_least: at_least.max(1),
        at_most,
        distinct: false,
    };
    match by_count(cardinality) {
        Omission::May => Shape::OneOf(vec![list, Shape::Nothing]),
        Omission::MustNot => list,
    }
}

/// The rule of an entry, of the kind it is declared as.
pub(super) enum EntryRule<'b> {
    /// A field.
    Field(Rule<Reads<'b, FieldValue>>),
    /// A link into a book.
    Link(Rule<Reads<'b, LinkItems>>),
    /// A link to artifacts, with what it declares of them.
    Artifacts(Rule<Reads<'b, LinkItems>>, &'b ArtifactLinkKind),
}

impl EntryRule<'_> {
    /// What the entry comes to when a file does not write it: what is wrong with leaving
    /// it out goes to `problems`, and what it would have held is none.
    fn read_absent(&self, problems: &mut Vec<DocProblem>) {
        match self {
            Self::Field(rule) => {
                (rule.read)(Written::Absent, problems);
            }
            Self::Link(rule) | Self::Artifacts(rule, _) => {
                (rule.read)(Written::Absent, problems);
            }
        }
    }

    /// Where the entry comes among those a file leaves out: the fields, then the links
    /// into a book, then the links to artifacts.
    fn rank(&self) -> u8 {
        match self {
            Self::Field(_) => 0,
            Self::Link(_) => 1,
            Self::Artifacts(..) => 2,
        }
    }

    /// What a file may write for the entry: the shape its reader takes.
    fn shape(&self) -> &Shape {
        match self {
            Self::Field(rule) => &rule.shape,
            Self::Link(rule) | Self::Artifacts(rule, _) => &rule.shape,
        }
    }
}

/// What a declared entry holds, in a sentence, for a link; a field says no more than its
/// name and type do.
fn entry_about(entry: DeclaredEntry<'_>) -> String {
    match entry {
        DeclaredEntry::Field(_) => String::new(),
        DeclaredEntry::Link(kind) => format!(
            "The keys of the documents of the book `{}` this document links to.",
            kind.target.as_str()
        ),
        DeclaredEntry::Artifacts(kind) => format!(
            "The names of the artifacts in the space `{}` this document links to.",
            kind.space.as_str()
        ),
    }
}

/// The rule of the entry `name`, of the kind `entry` says: the one match from the kind
/// of an entry to how it is read.
pub(super) fn entry_rule<'b>(name: &'b EntryName, entry: DeclaredEntry<'b>) -> EntryRule<'b> {
    match entry {
        DeclaredEntry::Field(decl) => EntryRule::Field(field_rule(name, decl, omission(entry))),
        DeclaredEntry::Link(kind) => EntryRule::Link(link_rule(name, kind.cardinality)),
        DeclaredEntry::Artifacts(kind) => {
            EntryRule::Artifacts(link_rule(name, kind.cardinality), kind)
        }
    }
}

/// Whether a field meets its declaration, given what the document wrote of it
/// ([`Written`]): the value it holds, or `None` when it holds none. The one place that
/// says what a declared field requires and what nothing means for it: its type, and
/// whether it is there and says something.
///
/// - Not written, or written with nothing in it (any type, `source: ""` of an integer
///   included): an entry that may be left out (`omission`) has no value, as if it were
///   left out, and one that may not is [`DocProblem::FieldMissing`] when it is not
///   written and [`DocProblem::FieldEmpty`] when it is.
/// - A value is read by the declared type: a text as it was written (white space
///   around it kept; [`Written::of`] has proved it says something), a `line` that has
///   a line break is a [`DocProblem::NotOneLine`], a list is read item by item
///   ([`read_items`]) and every item that says nothing is a problem of its own.
///
/// What is wrong goes to `problems`, and there is no value then.
fn read_field(
    field: &EntryName,
    decl: &FieldDecl,
    omission: Omission,
    read: &ReadValue<'_>,
    written: Written<'_>,
    problems: &mut Vec<DocProblem>,
) -> Option<FieldValue> {
    let said = match written {
        Written::Absent => {
            return left_out(omission, problems, || DocProblem::FieldMissing {
                field: field.clone(),
            });
        }
        Written::Nothing => {
            return left_out(omission, problems, || DocProblem::FieldEmpty {
                field: field.clone(),
            });
        }
        Written::Text(text) => Said::Text(text),
        Written::Value(raw) => Said::Value(raw),
    };
    read(field, &decl.ty, said, problems)
}

/// What an entry that says nothing, or is not written, comes to for a field: no value
/// when it may be left out, and the problem `problem` makes when it may not.
fn left_out(
    omission: Omission,
    problems: &mut Vec<DocProblem>,
    problem: impl FnOnce() -> DocProblem,
) -> Option<FieldValue> {
    match omission {
        Omission::MustNot => refuse(problems, problem()),
        Omission::May => None,
    }
}

/// What a field written with something says: a text that says something, or a value that
/// is not a text (a whole number, a truth value, a list with an item).
enum Said<'a> {
    /// A text, as it was written.
    Text(NonBlank),
    /// A value of another kind, as the adapter read it.
    Value(&'a RawValue),
}

/// The reader of a field's value, for one type of field: the value, or what is wrong with
/// what was written (to `problems`, and there is no value then). A reader of the words of
/// a set holds the set it was made for ([`value_rule`]).
type ReadValue<'b> =
    Box<dyn Fn(&EntryName, &FieldType, Said<'_>, &mut Vec<DocProblem>) -> Option<FieldValue> + 'b>;

/// How one type of field takes what a file wrote: the reader of it, and what it may be.
/// [`value_rule`] makes one for each type, and nowhere else says what a type takes.
struct ValueRule<'b> {
    /// What a file may write, for a field that is written with something.
    shape: Shape,
    /// The reader of it.
    read: ReadValue<'b>,
}

/// What a file may write for a set of words: each of them, as a text.
fn words_shape(words: &NonEmptySet<FieldWord>) -> Shape {
    Shape::Words(
        words
            .iter()
            .map(|word| Cow::Owned(word.as_str().to_owned()))
            .collect(),
    )
}

/// The rule of the value of a field of type `ty`: one arm for each way the type reads a
/// text ([`FieldType::reading`], which is the one place a type says whether a text is
/// its value or an item of it), telling how it is read and what it takes in the same
/// place.
fn value_rule(ty: &FieldType) -> ValueRule<'_> {
    match ty.reading() {
        Reading::Whole(WholeType::Text) => ValueRule {
            shape: Shape::Text(TextForm::NonBlank),
            read: Box::new(read_text),
        },
        Reading::Whole(WholeType::Line) => ValueRule {
            shape: Shape::Text(TextForm::OneLine),
            read: Box::new(read_line),
        },
        Reading::Whole(WholeType::Integer) => ValueRule {
            shape: Shape::Integer {
                at_least: None,
                at_most: None,
            },
            read: Box::new(read_integer),
        },
        Reading::Whole(WholeType::Bool) => ValueRule {
            shape: Shape::Bool,
            read: Box::new(read_bool),
        },
        Reading::Whole(whole @ WholeType::Enum(words)) => ValueRule {
            shape: words_shape(words),
            read: Box::new(
                move |field: &EntryName,
                      ty: &FieldType,
                      said: Said<'_>,
                      problems: &mut Vec<DocProblem>| {
                    read_enum(field, ty, whole, said, problems)
                },
            ),
        },
        Reading::Items(ItemType::Text) => ValueRule {
            shape: Shape::List {
                item: Box::new(Shape::Text(TextForm::NonBlank)),
                at_least: 1,
                at_most: None,
                distinct: false,
            },
            read: Box::new(read_list),
        },
        Reading::Items(ItemType::Tag(vocabulary)) => ValueRule {
            shape: Shape::List {
                item: Box::new(words_shape(vocabulary.words())),
                at_least: 1,
                at_most: None,
                distinct: true,
            },
            read: Box::new(
                move |field: &EntryName,
                      ty: &FieldType,
                      said: Said<'_>,
                      problems: &mut Vec<DocProblem>| {
                    read_tags(field, ty, vocabulary, said, problems)
                },
            ),
        },
    }
}

/// Tells `problem`, and there is no value.
fn refuse(problems: &mut Vec<DocProblem>, problem: DocProblem) -> Option<FieldValue> {
    problems.push(problem);
    None
}

/// What is wrong with a value of a kind the type of the field does not take.
fn mismatch(
    field: &EntryName,
    ty: &FieldType,
    said: &Said<'_>,
    problems: &mut Vec<DocProblem>,
) -> Option<FieldValue> {
    let found = match said {
        Said::Text(_) => RawKind::Text,
        Said::Value(raw) => raw.kind(),
    };
    refuse(
        problems,
        DocProblem::FieldMismatch {
            field: field.clone(),
            expected: ty.clone(),
            found,
        },
    )
}

/// A field of type `text`: a text, as it was written.
fn read_text(
    field: &EntryName,
    ty: &FieldType,
    said: Said<'_>,
    problems: &mut Vec<DocProblem>,
) -> Option<FieldValue> {
    match said {
        Said::Text(text) => Some(FieldValue::Text(text)),
        other => mismatch(field, ty, &other, problems),
    }
}

/// A field of type `line`: a text with no line break. Not blank is proved; only a line
/// break is left for `OneLine` to refuse.
fn read_line(
    field: &EntryName,
    ty: &FieldType,
    said: Said<'_>,
    problems: &mut Vec<DocProblem>,
) -> Option<FieldValue> {
    match said {
        Said::Text(text) => match OneLine::new(text.into_string()) {
            Ok(line) => Some(FieldValue::Line(line)),
            Err(_) => refuse(
                problems,
                DocProblem::NotOneLine {
                    field: field.clone(),
                },
            ),
        },
        other => mismatch(field, ty, &other, problems),
    }
}

/// A field of type `integer`: a whole number.
fn read_integer(
    field: &EntryName,
    ty: &FieldType,
    said: Said<'_>,
    problems: &mut Vec<DocProblem>,
) -> Option<FieldValue> {
    match said {
        Said::Value(RawValue::Integer(n)) => Some(FieldValue::Integer(*n)),
        other => mismatch(field, ty, &other, problems),
    }
}

/// A field of type `bool`: a truth value.
fn read_bool(
    field: &EntryName,
    ty: &FieldType,
    said: Said<'_>,
    problems: &mut Vec<DocProblem>,
) -> Option<FieldValue> {
    match said {
        Said::Value(RawValue::Bool(b)) => Some(FieldValue::Bool(*b)),
        other => mismatch(field, ty, &other, problems),
    }
}

/// A field of type `list`: a list read item by item ([`read_items`]), every item that
/// says nothing a problem of its own.
fn read_list(
    field: &EntryName,
    ty: &FieldType,
    said: Said<'_>,
    problems: &mut Vec<DocProblem>,
) -> Option<FieldValue> {
    match said {
        Said::Value(RawValue::List(items)) => match read_items(field, items).whole() {
            Ok(items) => Some(FieldValue::TextList(items)),
            Err(blank) => {
                problems.extend(blank);
                None
            }
        },
        other => mismatch(field, ty, &other, problems),
    }
}

/// A field that is an enum: a text that is one of its words. A text that is no word at
/// all is told so, apart from a word the enum does not hold ([`DocProblem::FieldNotInEnum`]).
fn read_enum(
    field: &EntryName,
    ty: &FieldType,
    whole: WholeType<'_>,
    said: Said<'_>,
    problems: &mut Vec<DocProblem>,
) -> Option<FieldValue> {
    match said {
        Said::Text(word) => match FieldValue::read_value(whole, &word) {
            Ok(value) => Some(value),
            Err(ValueMiss::NotInEnum(why)) => refuse(
                problems,
                DocProblem::FieldNotInEnum {
                    field: field.clone(),
                    found: word.into_string(),
                    why,
                },
            ),
            Err(ValueMiss::NotOfType) => mismatch(field, ty, &Said::Text(word), problems),
        },
        other => mismatch(field, ty, &other, problems),
    }
}

/// A field of tags: a list of words of its vocabulary, each once, read item by item
/// ([`read_items`], then [`FieldValue::read_tag`], the reading of an item of a field of
/// tags). Every item that says nothing, every word the vocabulary does not hold (told
/// apart from a text that is no word at all) and every word written twice (told once for
/// each word) is a problem of its own, so one run tells all of them.
fn read_tags(
    field: &EntryName,
    ty: &FieldType,
    vocabulary: &Vocabulary,
    said: Said<'_>,
    problems: &mut Vec<DocProblem>,
) -> Option<FieldValue> {
    let texts = match said {
        Said::Value(RawValue::List(texts)) => texts,
        other => return mismatch(field, ty, &other, problems),
    };
    let Items { said, blank } = read_items(field, texts);
    let before = problems.len();
    problems.extend(blank);
    let mut words = BTreeSet::new();
    let mut repeated = BTreeSet::new();
    for text in said {
        match FieldValue::read_tag(vocabulary, &text) {
            Ok(word) => {
                if !words.insert(word.clone()) && repeated.insert(word.clone()) {
                    problems.push(DocProblem::TagRepeated {
                        field: field.clone(),
                        word,
                    });
                }
            }
            Err(miss) => problems.push(DocProblem::TagNotInVocabulary {
                field: field.clone(),
                vocabulary: miss.vocabulary,
                found: miss.found,
                why: miss.why,
            }),
        }
    }
    if problems.len() > before {
        return None;
    }
    NonEmptySet::from_set(words).ok().map(FieldValue::Tags)
}

/// The rules of one book, made once: its key's rule, and each entry's rule in the order of
/// the declaration.
pub(super) struct BookRules<'b> {
    /// The book the rules are of.
    pub(super) book: &'b BookSchema,
    /// The rule of `key:`.
    pub(super) key: Rule<KeyRead<'b>>,
    /// Each entry the book declares with the kind it is and its rule, in the order of the
    /// declaration ([`BookSchema::entries`]).
    pub(super) entries: Vec<(&'b EntryName, DeclaredEntry<'b>, EntryRule<'b>)>,
    /// Where each name is in `entries`: private, so that [`BookRules::entry`] is the one
    /// lookup of an entry by its name.
    by_name: BTreeMap<&'b str, usize>,
}

impl<'b> BookRules<'b> {
    /// The rules of `book`.
    pub(super) fn of(book: &'b BookSchema) -> Self {
        let entries: Vec<_> = book
            .entries()
            .map(|(name, entry)| (name, entry, entry_rule(name, entry)))
            .collect();
        let by_name: BTreeMap<&'b str, usize> = entries
            .iter()
            .enumerate()
            .map(|(at, &(name, _, _))| (name.as_str(), at))
            .collect();
        Self {
            book,
            key: key_rule(book),
            entries,
            by_name,
        }
    }

    /// What the book declares under `name`, with its rule; none is an entry the book does
    /// not declare.
    pub(super) fn entry(
        &self,
        name: &str,
    ) -> Option<&(&'b EntryName, DeclaredEntry<'b>, EntryRule<'b>)> {
        self.by_name.get(name).and_then(|&at| self.entries.get(at))
    }

    /// What a front matter of a document of the book may hold: a closed table of `id`,
    /// `key` and each declared entry, in the order of the declaration, each as its rule
    /// takes it, and each left out as [`omission`] says.
    pub(super) fn shape(&self) -> Shape {
        let mut entries = vec![
            Entry {
                name: Cow::Borrowed(ID_ENTRY),
                presence: Presence::Required,
                shape: ID_RULE.shape,
                about: "The identity of the document: a UUID version 7, as it is written."
                    .to_owned(),
            },
            Entry {
                name: Cow::Borrowed(KEY_ENTRY),
                presence: Presence::Required,
                shape: self.key.shape.clone(),
                about: "The key of the document, in the grammar of the keys of the book."
                    .to_owned(),
            },
        ];
        entries.extend(self.entries.iter().map(|(name, entry, rule)| Entry {
            name: Cow::Owned(name.as_str().to_owned()),
            presence: presence(omission(*entry)),
            shape: rule.shape().clone(),
            about: entry_about(*entry),
        }));
        Shape::Table(Table {
            about: format!(
                "The front matter of a document of the book `{}`: the entries listed, and no other.",
                self.book.name().as_str()
            ),
            entries,
        })
    }

    /// What the entries a file leaves out come to, `written` being what it wrote: what is
    /// wrong with leaving one out goes to `problems`. The problems come in the order of the
    /// fields, then the links into a book, then the links to artifacts, each in the order
    /// of the declaration.
    pub(super) fn read_left_out(
        &self,
        written: &BTreeMap<String, RawValue>,
        problems: &mut Vec<DocProblem>,
    ) {
        let mut left_out: Vec<&EntryRule<'_>> = self
            .entries
            .iter()
            .filter(|(name, _, _)| !written.contains_key(name.as_str()))
            .map(|(_, _, rule)| rule)
            .collect();
        left_out.sort_by_key(|rule| rule.rank());
        for rule in left_out {
            rule.read_absent(problems);
        }
    }
}

/// The rules of every book of one schema, made once per build, holding that schema.
pub(super) struct ShelfRules<'s> {
    schema: &'s Schema,
    /// In the order of the declaration of the books.
    books: Vec<BookRules<'s>>,
}

/// Whether a file is under a book, with the rules of the book: what
/// [`ShelfRules::membership`] answers.
pub(super) enum RuleMembership<'r, 's> {
    /// The file is under the directory of this book.
    In(&'r BookRules<'s>),
    /// The file is under no book's directory.
    Outside,
}

impl<'s> ShelfRules<'s> {
    /// The rules of every book of `schema`.
    pub(super) fn of(schema: &'s Schema) -> Self {
        Self {
            schema,
            books: schema.books().values().map(BookRules::of).collect(),
        }
    }

    /// The schema the rules are of.
    pub(super) fn schema(&self) -> &'s Schema {
        self.schema
    }

    /// The book a file is under, with its rules: asked of the books the way
    /// `Schema::membership` asks them, so the book is the same.
    pub(super) fn membership(&self, path: &RelPath) -> RuleMembership<'_, 's> {
        first_taking(self.books.iter().map(|rules| (rules.book, rules)), path)
            .map_or(RuleMembership::Outside, RuleMembership::In)
    }
}
