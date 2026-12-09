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

use std::collections::BTreeMap;

use crate::domain::id::DocId;
use crate::domain::location::RelPath;
use crate::domain::nonempty::OneLine;
use crate::domain::shelf::doc::{DocKey, FieldValue};
use crate::domain::shelf::schema::{
    ArtifactLinkKind, BookSchema, Cardinality, DeclaredEntry, EntryName, FieldDecl, FieldPresence,
    FieldType, ScalarType, Schema, first_taking,
};

use super::{
    DocProblem, IdFault, LinkItems, RawKind, RawValue, Written, read_id, read_items, read_key,
    read_link,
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

/// The rule of one entry: how it is read, with the answer of the reader as it is.
pub(super) struct Rule<R> {
    /// The reader of what a file wrote for the entry.
    pub(super) read: R,
}

/// The reader of an `id:` entry: an identity, or why there is none.
pub(super) type IdRead = for<'w> fn(Written<'w>) -> Result<DocId, IdFault>;

/// The rule of `id:`: the same for every book, so it is made once and holds nothing.
pub(super) const ID_RULE: Rule<IdRead> = Rule { read: read_id };

/// The reader of a `key:` entry, in the grammar of a book: a key, or what is wrong with it.
pub(super) type KeyRead<'b> = Box<dyn Fn(Written<'_>) -> Result<DocKey, DocProblem> + 'b>;

/// The rule of `key:` in the grammar of `book`.
pub(super) fn key_rule(book: &BookSchema) -> Rule<KeyRead<'_>> {
    Rule {
        read: Box::new(move |written: Written<'_>| read_key(book, written)),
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
    Rule {
        read: Box::new(
            move |written: Written<'_>, problems: &mut Vec<DocProblem>| {
                read_field(name, decl, omission, written, problems)
            },
        ),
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
    written: Written<'_>,
    problems: &mut Vec<DocProblem>,
) -> Option<FieldValue> {
    let mut refuse = |problem: DocProblem| {
        problems.push(problem);
        None
    };
    let ty = &decl.ty;
    let value = match (ty, written) {
        (_, Written::Absent) => {
            return match omission {
                Omission::MustNot => refuse(DocProblem::FieldMissing {
                    field: field.clone(),
                }),
                Omission::May => None,
            };
        }
        (_, Written::Nothing) => {
            return match omission {
                Omission::MustNot => refuse(DocProblem::FieldEmpty {
                    field: field.clone(),
                }),
                Omission::May => None,
            };
        }
        (FieldType::Scalar(ScalarType::Text), Written::Text(text)) => FieldValue::Text(text),
        (FieldType::Scalar(ScalarType::Line), Written::Text(text)) => {
            // Not blank is proved; only a line break is left for `OneLine` to refuse.
            match OneLine::new(text.into_string()) {
                Ok(line) => FieldValue::Line(line),
                Err(_) => {
                    return refuse(DocProblem::NotOneLine {
                        field: field.clone(),
                    });
                }
            }
        }
        (FieldType::Scalar(ScalarType::Integer), Written::Value(RawValue::Integer(n))) => {
            FieldValue::Integer(*n)
        }
        (FieldType::Scalar(ScalarType::Bool), Written::Value(RawValue::Bool(b))) => {
            FieldValue::Bool(*b)
        }
        (FieldType::Scalar(ScalarType::TextList), Written::Value(RawValue::List(items))) => {
            match read_items(field, items).whole() {
                Ok(items) => FieldValue::TextList(items),
                Err(blank) => {
                    blank.into_iter().for_each(|problem| {
                        refuse(problem);
                    });
                    return None;
                }
            }
        }
        (FieldType::Enum(_), Written::Text(word)) => match FieldValue::read(ty, &word) {
            Some(value) => value,
            None => {
                return refuse(DocProblem::FieldNotInEnum {
                    field: field.clone(),
                    found: word.into_string(),
                });
            }
        },
        (_, Written::Text(_)) => {
            return refuse(DocProblem::FieldMismatch {
                field: field.clone(),
                expected: ty.clone(),
                found: RawKind::Text,
            });
        }
        (_, Written::Value(raw)) => {
            return refuse(DocProblem::FieldMismatch {
                field: field.clone(),
                expected: ty.clone(),
                found: raw.kind(),
            });
        }
    };
    Some(value)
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
