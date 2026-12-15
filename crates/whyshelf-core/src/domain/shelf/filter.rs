//! Which documents `status` shows: a filter by book, by standing, by field and by
//! place, and the one rule of whether a document passes it.
//!
//! The people who read `status` want a page of it, not all of it. What they ask is a
//! [`StatusFilterAsk`]; [`StatusFilter::new`] checks it against the declaration and
//! answers a [`StatusFilter`] or every way it does not fit ([`FilterProblem`]);
//! [`StatusFilter::admits`] then says, per document, whether it passes every kind but
//! the place. A caller reads arguments into an ask and drops the rows that are not
//! admitted; it decides neither.
//!
//! The place needs where artifacts live, which only the adapters answer, so a page is
//! made in two steps, both here: `StatusFilter::plan` keeps the documents that pass
//! the kinds that need no adapter and, when a place is asked, reads what they stand on
//! (what to ask the adapters); `StatusPlan::admit` takes the answers and decides the
//! place, through `PlacePlan::select` ([`place`](super::place)).
//!
//! ```text
//!   StatusFilterAsk ──► StatusFilter::new(&Schema) ──► StatusFilter
//!    (books, standings,        │                          │
//!     readers, field=value,    └─► every FilterProblem    ├─► admits(&Shelf, id, &Standing)
//!     places, as given)                                     │     ──► whether a document passes
//!                                                           │         every kind but the place
//!                                                           └─► plan(&Shelf, standings, &Ledger)
//!                                                                 ──► StatusPlan { ids, PlacePlan }
//!                                                                      │ asks() ──► the artifacts to
//!                                                                      │            place (the adapters)
//!                                                                      └ admit(placements)
//!                                                                         ──► StatusPage { ids, InPlace }
//!
//!   admits:  Shelf::state_of ──► DocState (valid, invalid, gone, unknown)
//!            Schema::membership ──► the book of a file, through one private function
//!            FieldType::reading ──► FieldValue::read_value / read_item
//!                                   ──► what a condition wants, read once per declaring book
//!   admit:   PlacePlan::select ──► InPlace (the documents that stand on a file the place takes)
//! ```
//!
//! # The rule
//!
//! - **Kinds of condition combine by AND, a kind repeated by OR.** A document passes
//!   when it is in one of the books asked (if any), stands as one of the standings
//!   asked (if any), is read by one of the counts asked (if any), holds every
//!   field condition, and stands in the place asked (if any). A kind with nothing
//!   asked is no condition, so an empty ask admits every document. `--book a --book b
//!   --standing stale` is the stale documents of the books `a` and `b`; each `--where`
//!   is a condition of its own.
//! - **The place** is the patterns of [`StatusFilterAsk::places`], any of which may
//!   take a file ([`Place`]). A document passes it when an artifact it stands on
//!   (`Footing::artifacts`) lives, whole or in part, in a file the place takes; the
//!   page of [`place`](super::place) says the rule. It is decided by
//!   `StatusPlan::admit` among the documents the other kinds admit, and by no other
//!   function: [`StatusFilter::admits`] holds every kind but this one.
//! - **The book of a file is the one `Schema::membership` puts it in, valid or
//!   not** (the rule [`Shelf::tally_by_book`] counts by). A file under no book's
//!   directory has no book, so it passes no book condition and no field condition.
//!   A valid document is in the book of its file; an invalid identity passes the
//!   book condition when any of its files is in an asked book (its files can lie in
//!   different books); an identity no file carries and that a file may hold
//!   ([`DocState::Unknown`]) passes it by the same rule when any file a side of a
//!   merge conflict shows it in ([`MayHold::shown`](super::build::MayHold::shown)) is
//!   in an asked book, and a file whose identity could not be read, which may hold
//!   any, is no ground for it; an identity that is gone ([`DocState::Gone`]) has no
//!   book to ask.
//! - **The standing** is the [`StandingKind`] the caller gives, from
//!   [`Standing::kind`](super::freshness::Standing::kind); any document has one,
//!   whatever its state.
//! - **The readers** are the [`ReaderCount`] of the names that read the content an
//!   approval stands on now ([`ReadBy::count`](super::ledger::ReadBy::count)), from
//!   the standing the caller gives. Only an approved document has any: a document at
//!   another standing passes no readers condition.
//! - **A field condition** `<field>=<value>` holds only for a valid document whose
//!   book declares the field and writes a value that equals the condition. An
//!   invalid document, a document of a book that does not declare the field, and a
//!   document that does not write it do not pass. The value is compared by the type
//!   the book declares: a type that a text is the value of reads it by
//!   [`FieldValue::read_value`] and the document's value must equal it; a type that a
//!   text is an item of (a list of texts, a set of tags) reads it by
//!   [`FieldValue::read_item`] and the document's value must hold it
//!   ([`FieldValue::holds`]), the text as one item (it is not split at commas), a tag
//!   against its vocabulary. [`FieldType::reading`](super::schema::FieldType::reading)
//!   says which of the two a type is. A field a document writes with nothing in it is
//!   a field it does not write, so there is no value condition for it.
//! - **A condition of no value** ([`FieldWant::NoValue`]) holds only for a valid
//!   document whose book declares the field and holds no value for it: the document
//!   does not write it, or writes it with nothing in it (which the build reads as not
//!   written). An invalid document, and a document of a book that does not declare
//!   the field, do not pass it either. It is held by the same function as a value
//!   condition, and is a condition of its own beside them.
//! - **A condition of any value** ([`FieldWant::AnyValue`]) is the other side of it: it
//!   holds only for a valid document whose book declares the field and holds a value
//!   for it, whichever value that is. An invalid document, a document of a book that
//!   does not declare the field, and a document that holds no value (not written, or
//!   written with nothing in it) do not pass it. It is a condition of its own beside
//!   the others, and overlaps a value condition on the same field without clashing
//!   with it. It is for finding the documents that hold a field before its declaration
//!   is taken out of a book.
//! - **What fits the declaration** ([`StatusFilter::new`]): every book asked is
//!   declared, every field is declared by some book, the value is not empty or
//!   blank ([`FilterProblem::EmptyValue`]: it asks for no value, and a request that
//!   asks for none is refused, not answered with nothing; a condition of no value is
//!   asked for as [`FieldWant::NoValue`]), and the value can be read
//!   as the type of at least one book that declares the field (any text is an item
//!   of a list field, and a word of its vocabulary is an item of a field of tags). A book that declares the field with a type the value cannot
//!   be read as is not an error: its documents do not pass that condition. A request
//!   that no document could pass is refused too: a field asked with a value (a given
//!   one or any) and with no value ([`FilterProblem::Contradicts`]), and no value asked of a field that
//!   every book that declares it requires, among the books asked when any are and
//!   one of them declares it ([`FilterProblem::AlwaysWritten`]). Only
//!   those two are refused of this kind: a field asked with two values is answered,
//!   as it was.

use std::collections::{BTreeMap, BTreeSet};

use thiserror::Error;

use crate::domain::id::DocId;
use crate::domain::location::{PathGlob, RelPath};
use crate::domain::nonempty::{NonBlank, NonEmptyVec};

use super::artifact::ArtifactKey;
use super::build::{DocState, Shelf};
use super::doc::{Doc, FieldValue, Item};
use super::freshness::{Standing, StandingKind};
use super::ledger::{Ledger, ReaderCount};
use super::place::{InPlace, Place, PlacePlan};
use super::placement::Placement;
use super::schema::{BookName, BookSchema, EntryName, FieldPresence, Reading, Schema};

/// What a person asked `status` to show, as given and before it is checked against
/// the declaration. A caller that reads arguments makes this and nothing more, so the
/// rule of what it means is one, in [`StatusFilter`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StatusFilterAsk {
    /// The books the documents are of; a document of any of them passes. Empty: every
    /// book.
    pub books: BTreeSet<BookName>,
    /// The standings the documents are at; a document at any of them passes. Empty:
    /// every standing.
    pub standings: BTreeSet<StandingKind>,
    /// How many names read the content the documents stand on ([`ReaderCount`]); an
    /// approved document that is read by any of these passes, and no other does.
    /// Empty: no condition.
    pub readers: BTreeSet<ReaderCount>,
    /// The field conditions, each of which a document must hold, in the order given.
    /// Empty: no field condition.
    pub fields: Vec<FieldAsk>,
    /// The patterns of the place, as given, in order; a document that stands on an
    /// artifact living in a file any of them takes passes. Empty: no condition.
    pub places: Vec<PathGlob>,
}

/// One condition on a field, as given: a value stays a text until the declaration
/// says what type it is of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldAsk {
    /// The field.
    pub field: EntryName,
    /// What is asked of it.
    pub value: FieldWant,
}

/// What a condition wants of a field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldWant {
    /// The field holds this value, as typed.
    Value(String),
    /// The field holds no value: the document does not write it, or writes it with
    /// nothing in it (which the build reads as not written).
    NoValue,
    /// The field holds a value, whichever it is: the document writes it and has
    /// something in it to say.
    AnyValue,
}

/// A [`StatusFilterAsk`] checked against the declaration, so that
/// [`admits`](Self::admits) has no case of a book, a field or a value that makes no
/// sense: the rule of the page is in this type, and there is one way to make it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusFilter {
    ask: StatusFilterAsk,
    /// One per field condition of the ask, in its order.
    conditions: Vec<Condition>,
    /// The patterns of the ask as a place; none when none is asked.
    place: Option<Place>,
}

/// A field condition, with the value it wants read once for each book that declares
/// the field.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Condition {
    field: EntryName,
    /// Per book that declares the field and can read the value; a book that is not
    /// here passes nothing.
    wanted: BTreeMap<BookName, Wanted>,
}

/// What a book that declares a field wants of its value.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Wanted {
    /// The field is a list or a set of tags: it holds this item
    /// ([`FieldValue::holds`]).
    Item(Item),
    /// The field is of another type: it is equal to this value.
    Equal(FieldValue),
    /// The field holds no value.
    NoValue,
    /// The field holds a value, whichever it is.
    AnyValue,
}

impl Wanted {
    /// Whether what a document wrote of the field (none when it holds no value, as
    /// [`Doc::fields`] has it) is what is wanted.
    fn is_met_by(&self, value: Option<&FieldValue>) -> bool {
        match (self, value) {
            (Self::NoValue, value) => value.is_none(),
            (Self::AnyValue, value) => value.is_some(),
            (Self::Item(item), Some(value)) => value.holds(item),
            (Self::Equal(want), Some(value)) => want == value,
            (Self::Item(_) | Self::Equal(_), None) => false,
        }
    }
}

/// Why a filter does not fit the declaration.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FilterProblem {
    /// A book that is not declared is asked for. The words are those of
    /// `ShelfError::UnknownBook` without a reference, so one mistake reads one way
    /// whichever command makes it.
    #[error("there is no book `{0}`")]
    UnknownBook(BookName),
    /// No book declares the field.
    #[error("no book declares a field `{0}`")]
    UnknownField(EntryName),
    /// The value is of no type any book that declares the field gives it, so nothing
    /// could pass.
    #[error("`{value}` is no value of the field `{field}` in any book that declares it")]
    ValueNotOfField {
        /// The field.
        field: EntryName,
        /// The value, as typed.
        value: String,
    },
    /// The value is empty or blank. A condition of a value says which value a field
    /// holds; a field with no value is asked for as [`FieldWant::NoValue`], not as an
    /// empty value.
    #[error(
        "the value of the condition on `{field}` is empty: a condition names the value a field holds"
    )]
    EmptyValue {
        /// The field.
        field: EntryName,
    },
    /// The field is asked for with a value (a given one or any) and with no value,
    /// which no document can hold, so nothing could pass.
    #[error(
        "the field `{field}` is asked for with a value and with no value: no document holds both"
    )]
    Contradicts {
        /// The field.
        field: EntryName,
    },
    /// No value is asked of a field that every book that declares it requires (of the
    /// books asked, when any are), so every valid document the page could show has
    /// one and nothing could pass.
    #[error(
        "the field `{field}` is required in every book that declares it: no document is without a value"
    )]
    AlwaysWritten {
        /// The field.
        field: EntryName,
    },
}

impl StatusFilter {
    /// The filter, or every way it does not fit the declaration (the page says what
    /// fits). All the problems are collected, so one run tells a person all they
    /// have to mend.
    pub fn new(schema: &Schema, ask: StatusFilterAsk) -> Result<Self, NonEmptyVec<FilterProblem>> {
        let mut problems: Vec<FilterProblem> = ask
            .books
            .iter()
            .filter(|book| schema.book(*book).is_none())
            .cloned()
            .map(FilterProblem::UnknownBook)
            .collect();
        let mut conditions = Vec::with_capacity(ask.fields.len());
        let mut unknown = BTreeSet::new();
        for want in &ask.fields {
            let mut declared = false;
            // Whether a book the page can show declares the field, and whether every
            // such book requires it: the books asked with `--book`, or every book when
            // none is asked.
            let mut declared_in_page = false;
            let mut always_written = true;
            let mut wanted = BTreeMap::new();
            // The value, when one is asked, is made a text that says something once,
            // here: what is read from it below (an item, an integer, a word) is never
            // asked of nothing.
            let typed = match &want.value {
                FieldWant::Value(text) => Some((text, NonBlank::new(text.as_str()))),
                FieldWant::NoValue | FieldWant::AnyValue => None,
            };
            for book in schema.books().values() {
                let Some(decl) = book.fields().get(&want.field) else {
                    continue;
                };
                declared = true;
                if ask.books.is_empty() || ask.books.contains(book.name()) {
                    declared_in_page = true;
                    always_written &= decl.presence == FieldPresence::Required;
                }
                let read = match (&want.value, &typed) {
                    (FieldWant::NoValue, _) => Some(Wanted::NoValue),
                    (FieldWant::AnyValue, _) => Some(Wanted::AnyValue),
                    (_, None | Some((_, Err(_)))) => None,
                    (_, Some((_, Ok(value)))) => match decl.ty.reading() {
                        Reading::Whole(whole) => {
                            FieldValue::read_value(whole, value).ok().map(Wanted::Equal)
                        }
                        Reading::Items(item) => {
                            FieldValue::read_item(item, value).ok().map(Wanted::Item)
                        }
                    },
                };
                if let Some(read) = read {
                    wanted.insert(book.name().clone(), read);
                }
            }
            let field = want.field.clone();
            match &typed {
                _ if !declared => {
                    unknown.insert(&want.field);
                    problems.push(FilterProblem::UnknownField(field));
                }
                None if want.value == FieldWant::NoValue && declared_in_page && always_written => {
                    problems.push(FilterProblem::AlwaysWritten { field });
                }
                None => {}
                Some((_, Err(_))) => problems.push(FilterProblem::EmptyValue { field }),
                Some((text, Ok(_))) if wanted.is_empty() => {
                    problems.push(FilterProblem::ValueNotOfField {
                        field,
                        value: (*text).clone(),
                    });
                }
                Some(_) => {}
            }
            conditions.push(Condition {
                field: want.field.clone(),
                wanted,
            });
        }
        // A declared field asked for with a value (a given one or any) and with no
        // value, told once (a field no book declares is told as that already).
        let with_a_value: BTreeSet<&EntryName> = ask
            .fields
            .iter()
            .filter(|want| matches!(want.value, FieldWant::Value(_) | FieldWant::AnyValue))
            .map(|want| &want.field)
            .collect();
        let mut contradicted = BTreeSet::new();
        for want in ask
            .fields
            .iter()
            .filter(|want| want.value == FieldWant::NoValue)
        {
            if with_a_value.contains(&want.field)
                && !unknown.contains(&want.field)
                && contradicted.insert(&want.field)
            {
                problems.push(FilterProblem::Contradicts {
                    field: want.field.clone(),
                });
            }
        }
        match NonEmptyVec::from_vec(problems) {
            Ok(problems) => Err(problems),
            Err(_) => {
                // A pattern is checked when it is made, so none is a problem here.
                let place = NonEmptyVec::from_vec(ask.places.clone())
                    .ok()
                    .map(Place::new);
                Ok(Self {
                    ask,
                    conditions,
                    place,
                })
            }
        }
    }

    /// The filter as given: what an answer shows beside the rows it kept.
    pub fn ask(&self) -> &StatusFilterAsk {
        &self.ask
    }

    /// Whether the document of this identity passes every kind of condition but the
    /// place, read from the shelf the filter was checked against (the page says the
    /// rule). The place needs where artifacts live and is decided by
    /// `StatusPlan::admit`, from `StatusFilter::plan`.
    ///
    /// The shelf is the one place that knows whether the identity is valid, invalid,
    /// gone or unknown, and which files it has, so the caller does not pass that in;
    /// it passes the standing the model gave the document.
    pub fn admits(&self, shelf: &Shelf, id: DocId, standing: &Standing) -> bool {
        let kind = standing.kind();
        if !self.ask.standings.is_empty() && !self.ask.standings.contains(&kind) {
            return false;
        }
        if !self.ask.readers.is_empty()
            && !standing
                .read_by()
                .is_some_and(|read_by| self.ask.readers.contains(&read_by.count()))
        {
            return false;
        }
        // Nothing but the standing and the readers asked: the shelf need not be read
        // (an empty ask, the plain `status`, passes every identity this way).
        if self.ask.books.is_empty() && self.conditions.is_empty() {
            return true;
        }
        let state = shelf.state_of(id);
        let schema = shelf.schema();
        if !self.ask.books.is_empty() && !self.is_in_asked_book(schema, &state) {
            return false;
        }
        if self.conditions.is_empty() {
            return true;
        }
        // A field condition holds only for a valid document in a book, read once.
        let DocState::Valid(doc) = state else {
            return false;
        };
        let Some(book) = book_of(schema, doc.origin()) else {
            return false;
        };
        self.conditions
            .iter()
            .all(|condition| condition.holds(book, doc))
    }

    /// The page, planned: every document of `standings` that passes the kinds that
    /// need no adapter ([`admits`](Self::admits)), in the order of `standings`, and,
    /// when a place is asked, what the place asks of them (what each stands on in
    /// `shelf` and `ledger`). The application asks the adapters for
    /// [`StatusPlan::asks`] and hands the answers to [`StatusPlan::admit`].
    pub(crate) fn plan<'a>(
        &'a self,
        shelf: &Shelf,
        standings: &BTreeMap<DocId, Standing>,
        ledger: &Ledger,
    ) -> StatusPlan<'a> {
        let ids: Vec<DocId> = standings
            .iter()
            .filter(|(id, standing)| self.admits(shelf, **id, standing))
            .map(|(id, _)| *id)
            .collect();
        let place = self
            .place
            .as_ref()
            .map(|place| PlacePlan::of(place, ids.iter().copied(), shelf, ledger));
        StatusPlan { ids, place }
    }

    /// Whether a file of the document is in a book asked.
    fn is_in_asked_book(&self, schema: &Schema, state: &DocState<'_>) -> bool {
        let in_asked = |origin: &RelPath| {
            book_of(schema, origin).is_some_and(|book| self.ask.books.contains(book))
        };
        match state {
            // The files a side of a merge conflict shows it in, by the same rule as the
            // files of an invalid identity; a file that may hold any is no ground.
            DocState::Unknown(may) => may.shown().iter().any(in_asked),
            DocState::Valid(_) | DocState::Invalid(_) | DocState::Gone => {
                state.files().into_iter().any(in_asked)
            }
        }
    }
}

/// A page planned by [`StatusFilter::plan`]: the documents that pass the kinds that
/// need no adapter, and what the place asks of them when one is asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StatusPlan<'a> {
    /// The documents that pass the kinds that need no adapter, in the order of the
    /// standings.
    ids: Vec<DocId>,
    /// What the place asks of them; none when no place is asked.
    place: Option<PlacePlan<'a>>,
}

impl StatusPlan<'_> {
    /// The artifacts to place: what the documents stand on, when a place is asked;
    /// none otherwise, and then no adapter need be asked.
    pub(crate) fn asks(&self) -> BTreeSet<ArtifactKey> {
        self.place.as_ref().map(PlacePlan::asks).unwrap_or_default()
    }

    /// The page, given where the artifacts live (`placements`, as
    /// `PlacePlan::select` reads them): every document planned when no place is
    /// asked; with one, those the place admits (`PlacePlan::select`, the one place a
    /// document is held to it), in the same order, and what it selected.
    pub(crate) fn admit(self, placements: &BTreeMap<ArtifactKey, Placement>) -> StatusPage {
        match self.place {
            None => StatusPage {
                ids: self.ids,
                places: None,
            },
            Some(plan) => {
                let in_place = plan.select(placements);
                let ids = self
                    .ids
                    .into_iter()
                    .filter(|id| in_place.admits(*id))
                    .collect();
                StatusPage {
                    ids,
                    places: Some(in_place),
                }
            }
        }
    }
}

/// The documents `status` shows, in order, and, when a place was asked, what the place
/// selected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StatusPage {
    /// The documents that pass every kind of condition, in the order of the standings.
    pub(crate) ids: Vec<DocId>,
    /// What the place selected among the documents the other kinds admit; none when
    /// no place was asked.
    pub(crate) places: Option<InPlace>,
}

impl Condition {
    /// Whether a valid document of this book holds the condition: the book declares
    /// the field and can read the value, and the value it wrote is the one wanted (or,
    /// for a condition of no value, it wrote none). The one place a document is held
    /// to a condition.
    fn holds(&self, book: &BookName, doc: &Doc) -> bool {
        self.wanted
            .get(book)
            .is_some_and(|wanted| wanted.is_met_by(doc.fields().get(&self.field)))
    }
}

/// The book a file is in, for a valid or an invalid one: the one entry of the
/// question for the book condition and for the field condition, so that the two
/// cannot disagree. A file under no book's directory has none.
fn book_of<'a>(schema: &'a Schema, origin: &RelPath) -> Option<&'a BookName> {
    schema.book_of(origin).map(BookSchema::name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::actor::Actor;
    use crate::domain::shelf::build::{DocReading, RawProblem, RawValue, ReadId};
    use crate::domain::shelf::fixtures_tests::{actor, docid, ledger, list, path, reading, text};
    use crate::domain::shelf::freshness::{Against, Cause, Freshness, FreshnessLevel};
    use crate::domain::shelf::ledger::{Quorum, ReadBy};
    use crate::domain::shelf::schema::{
        BookSchemaDecl, Cardinality, FieldEntryDecl, FieldPresence, FieldTypeDecl, KeyPatternDecl,
        LinkEntryDecl, LinkTargetDecl, Propagation,
    };

    fn field(name: &str, ty: FieldTypeDecl) -> FieldEntryDecl {
        FieldEntryDecl {
            name: name.to_owned(),
            ty,
            presence: if name == "title" {
                FieldPresence::Required
            } else {
                FieldPresence::Optional
            },
        }
    }

    fn book(name: &str, dir: &str, prefix: &str, fields: Vec<FieldEntryDecl>) -> BookSchemaDecl {
        BookSchemaDecl {
            name: name.to_owned(),
            dir: dir.to_owned(),
            scope: Default::default(),
            key: KeyPatternDecl::Prefixed {
                prefix: prefix.to_owned(),
            },
            description: None,
            fields,
            links: vec![LinkEntryDecl {
                name: "base".to_owned(),
                target: LinkTargetDecl::Book(name.to_owned()),
                cardinality: Cardinality::Many,
                propagation: Propagation::Informs,
                space: None,
                compare: None,
                cover: None,
            }],
        }
    }

    fn scalar(word: &str) -> FieldTypeDecl {
        FieldTypeDecl::Word(word.to_owned())
    }

    fn words(of: &[&str]) -> FieldTypeDecl {
        FieldTypeDecl::Enum(of.iter().map(|w| (*w).to_owned()).collect())
    }

    /// Three books. `topic` is a field of `decision` (a list) and `note` (a text), and
    /// not of `plain`; `size` is an integer in `decision` and an enum in `note`;
    /// `level`, `count` and `flag` are of `decision` alone.
    fn schema() -> Schema {
        let decls = vec![
            book(
                "decision",
                "decisions",
                "DEC",
                vec![
                    field("title", scalar("text")),
                    field("topic", scalar("list")),
                    field("size", scalar("integer")),
                    field("level", words(&["low", "high"])),
                    field("count", scalar("integer")),
                    field("flag", scalar("bool")),
                ],
            ),
            book(
                "note",
                "notes",
                "N",
                vec![
                    field("title", scalar("text")),
                    field("topic", scalar("text")),
                    field("size", words(&["big", "small"])),
                ],
            ),
            book("plain", "plain", "P", vec![field("title", scalar("text"))]),
        ];
        Schema::validate(decls, &Default::default()).expect("a sound declaration")
    }

    fn shelf_of(readings: Vec<DocReading>) -> Shelf {
        Shelf::build_listed(&schema(), readings, &Default::default())
    }

    fn ask() -> StatusFilterAsk {
        StatusFilterAsk::default()
    }

    fn book_name(text: &str) -> BookName {
        BookName::new(text).expect("a book name")
    }

    fn field_ask(field: &str, value: &str) -> FieldAsk {
        FieldAsk {
            field: EntryName::new(field).expect("a field name"),
            value: FieldWant::Value(value.to_owned()),
        }
    }

    fn without(field: &str) -> FieldAsk {
        FieldAsk {
            field: EntryName::new(field).expect("a field name"),
            value: FieldWant::NoValue,
        }
    }

    fn with(field: &str) -> FieldAsk {
        FieldAsk {
            field: EntryName::new(field).expect("a field name"),
            value: FieldWant::AnyValue,
        }
    }

    fn entry(name: &str) -> EntryName {
        EntryName::new(name).expect("a name")
    }

    fn books(names: &[&str]) -> BTreeSet<BookName> {
        names.iter().map(|n| book_name(n)).collect()
    }

    fn filter(ask: StatusFilterAsk) -> StatusFilter {
        StatusFilter::new(&schema(), ask).expect("a filter that fits")
    }

    fn problems(ask: StatusFilterAsk) -> Vec<FilterProblem> {
        StatusFilter::new(&schema(), ask)
            .expect_err("a filter that does not fit")
            .into_vec()
    }

    const FRESH: StandingKind = StandingKind::Approved(FreshnessLevel::Fresh);
    const STALE: StandingKind = StandingKind::Approved(FreshnessLevel::Stale);

    /// A decision `DEC-<n>`, identity `n`, with these extra entries.
    fn dec(n: u128, extra: &[(&str, RawValue)]) -> DocReading {
        let mut entries = vec![("title", text("t"))];
        entries.extend(extra.iter().cloned());
        reading(
            &format!("decisions/dec-{n}.md"),
            n,
            &format!("DEC-{n}"),
            &entries,
        )
    }

    fn note(n: u128, extra: &[(&str, RawValue)]) -> DocReading {
        let mut entries = vec![("title", text("t"))];
        entries.extend(extra.iter().cloned());
        reading(&format!("notes/n-{n}.md"), n, &format!("N-{n}"), &entries)
    }

    fn plain(n: u128) -> DocReading {
        reading(
            &format!("plain/p-{n}.md"),
            n,
            &format!("P-{n}"),
            &[("title", text("t"))],
        )
    }

    /// A file of no valid document, as far as an adapter could read: it names this
    /// identity.
    fn broken(file: &str, id: u128) -> DocReading {
        DocReading::Unparsed {
            origin: path(file),
            id: ReadId::Read(docid(id)),
            why: RawProblem::NotAMapping,
        }
    }

    /// A standing of this kind, for the kinds these tests ask: an approval is read by
    /// one name.
    fn standing_of(kind: StandingKind) -> Standing {
        match kind {
            StandingKind::Pending => Standing::Pending,
            StandingKind::Denied => Standing::Against(Against::Denied),
            StandingKind::Retired => Standing::Against(Against::Retired),
            FRESH => Standing::fresh(),
            STALE => {
                let hash = *shelf_of(vec![dec(1, &[])]).doc(docid(1)).unwrap().hash();
                let freshness = Freshness::from_causes(vec![Cause::SelfChanged {
                    approved: hash,
                    now: hash,
                }]);
                Standing::Approved {
                    freshness,
                    quorum: Quorum::Met,
                    read_by: ReadBy::of_counted(BTreeSet::from([actor()])),
                }
            }
            other => panic!("a kind these tests do not ask: {other:?}"),
        }
    }

    fn admits(filter: &StatusFilter, shelf: &Shelf, n: u128, standing: StandingKind) -> bool {
        filter.admits(shelf, docid(n), &standing_of(standing))
    }

    fn int(n: i64) -> RawValue {
        RawValue::Integer(n)
    }

    #[test]
    fn an_empty_ask_admits_every_document_in_every_state() {
        let shelf = shelf_of(vec![dec(1, &[]), broken("notes/x.md", 2)]);
        let all = filter(ask());
        assert!(admits(&all, &shelf, 1, FRESH));
        assert!(admits(&all, &shelf, 2, StandingKind::Pending));
        // An identity no file carries.
        assert!(admits(&all, &shelf, 3, StandingKind::Retired));
    }

    #[test]
    fn the_books_asked_are_one_or_the_other() {
        let shelf = shelf_of(vec![dec(1, &[]), note(2, &[]), plain(3)]);
        let one = filter(StatusFilterAsk {
            books: books(&["decision"]),
            ..ask()
        });
        assert!(admits(&one, &shelf, 1, FRESH));
        assert!(!admits(&one, &shelf, 2, FRESH));
        let two = filter(StatusFilterAsk {
            books: books(&["decision", "note"]),
            ..ask()
        });
        assert!(admits(&two, &shelf, 1, FRESH));
        assert!(admits(&two, &shelf, 2, FRESH));
        assert!(!admits(&two, &shelf, 3, FRESH));
    }

    #[test]
    fn the_standings_asked_are_one_or_the_other() {
        let shelf = shelf_of(vec![dec(1, &[])]);
        let some = filter(StatusFilterAsk {
            standings: [STALE, StandingKind::Pending].into(),
            ..ask()
        });
        assert!(admits(&some, &shelf, 1, STALE));
        assert!(admits(&some, &shelf, 1, StandingKind::Pending));
        assert!(!admits(&some, &shelf, 1, FRESH));
        assert!(!admits(&some, &shelf, 1, StandingKind::Denied));
    }

    /// An approval that holds, read by these names.
    fn read_by(names: &[&str]) -> Standing {
        Standing::Approved {
            freshness: Freshness::Fresh,
            quorum: Quorum::Met,
            read_by: ReadBy::of_counted(names.iter().map(|n| Actor::new(n).unwrap()).collect()),
        }
    }

    fn readers(counts: &[ReaderCount]) -> StatusFilter {
        filter(StatusFilterAsk {
            readers: counts.iter().copied().collect(),
            ..ask()
        })
    }

    #[test]
    fn the_readers_asked_are_one_or_the_other() {
        let shelf = shelf_of(vec![dec(1, &[])]);
        let at =
            |filter: &StatusFilter, standing: &Standing| filter.admits(&shelf, docid(1), standing);
        let (nobody, one, several) = (
            read_by(&[]),
            read_by(&["ana"]),
            read_by(&["ana", "bo", "cy"]),
        );

        let only_one = readers(&[ReaderCount::One]);
        assert!(at(&only_one, &one));
        assert!(
            !at(&only_one, &nobody),
            "an approval nobody counts is not one"
        );
        assert!(!at(&only_one, &several));

        let either = readers(&[ReaderCount::Nobody, ReaderCount::Several]);
        assert!(at(&either, &nobody));
        assert!(at(&either, &several));
        assert!(!at(&either, &one));

        // Nothing asked is no condition.
        let any = readers(&[]);
        assert!(at(&any, &nobody) && at(&any, &one) && at(&any, &several));
    }

    #[test]
    fn only_an_approval_passes_a_readers_condition() {
        let shelf = shelf_of(vec![dec(1, &[])]);
        let all = readers(&ReaderCount::ALL);
        for standing in [
            Standing::Pending,
            Standing::Against(Against::Denied),
            Standing::Against(Against::Retired),
        ] {
            assert!(!all.admits(&shelf, docid(1), &standing), "{standing:?}");
        }
        assert!(all.admits(&shelf, docid(1), &read_by(&["ana"])));
        // An approval that is stale is still read.
        assert!(all.admits(&shelf, docid(1), &standing_of(STALE)));
    }

    #[test]
    fn the_readers_and_the_other_kinds_all_have_to_hold() {
        let shelf = shelf_of(vec![dec(1, &[]), note(2, &[])]);
        let both = filter(StatusFilterAsk {
            books: books(&["decision"]),
            readers: [ReaderCount::One].into(),
            standings: [FRESH].into(),
            ..ask()
        });
        let one = read_by(&["ana"]);
        assert!(both.admits(&shelf, docid(1), &one));
        assert!(!both.admits(&shelf, docid(2), &one), "the book");
        assert!(
            !both.admits(&shelf, docid(1), &read_by(&["ana", "bo"])),
            "the readers"
        );
        assert!(
            !both.admits(&shelf, docid(1), &standing_of(STALE)),
            "the standing"
        );
    }

    #[test]
    fn kinds_of_condition_all_have_to_hold() {
        let shelf = shelf_of(vec![
            dec(1, &[("topic", list(&["#41"]))]),
            dec(2, &[("topic", list(&["#42"]))]),
            note(3, &[("topic", text("#41"))]),
        ]);
        let all_three = filter(StatusFilterAsk {
            books: books(&["decision", "plain"]),
            standings: [STALE].into(),
            readers: BTreeSet::new(),
            fields: vec![field_ask("topic", "#41")],
            places: Vec::new(),
        });
        assert!(admits(&all_three, &shelf, 1, STALE));
        assert!(!admits(&all_three, &shelf, 1, FRESH), "the standing");
        assert!(!admits(&all_three, &shelf, 2, STALE), "the field");
        assert!(!admits(&all_three, &shelf, 3, STALE), "the book");
    }

    #[test]
    fn each_where_is_a_condition_of_its_own() {
        let shelf = shelf_of(vec![
            dec(1, &[("count", int(2)), ("flag", RawValue::Bool(true))]),
            dec(2, &[("count", int(2)), ("flag", RawValue::Bool(false))]),
            dec(3, &[("count", int(3)), ("flag", RawValue::Bool(true))]),
        ]);
        let both = filter(StatusFilterAsk {
            fields: vec![field_ask("count", "2"), field_ask("flag", "true")],
            ..ask()
        });
        assert!(admits(&both, &shelf, 1, FRESH));
        assert!(!admits(&both, &shelf, 2, FRESH));
        assert!(!admits(&both, &shelf, 3, FRESH));
    }

    #[test]
    fn a_value_is_compared_by_the_type_of_the_field() {
        let shelf = shelf_of(vec![
            dec(
                1,
                &[
                    ("count", int(12)),
                    ("flag", RawValue::Bool(true)),
                    ("level", text("high")),
                    ("topic", list(&["a, b", "c"])),
                ],
            ),
            dec(2, &[("count", int(1))]),
            note(3, &[("topic", text("a, b"))]),
        ]);
        let admitted = |field: &str, value: &str, n: u128| {
            filter(StatusFilterAsk {
                fields: vec![field_ask(field, value)],
                ..ask()
            })
            .admits(&shelf, docid(n), &standing_of(FRESH))
        };
        // An integer is a number, not the text it is written as.
        assert!(admitted("count", "12", 1));
        assert!(!admitted("count", "1", 1));
        assert!(admitted("count", "1", 2));
        // A truth value.
        assert!(admitted("flag", "true", 1));
        assert!(!admitted("flag", "false", 1));
        // An enum word.
        assert!(admitted("level", "high", 1));
        assert!(!admitted("level", "low", 1));
        // A list holds the text as one item, which is not split at a comma.
        assert!(admitted("topic", "c", 1));
        assert!(admitted("topic", "a, b", 1));
        assert!(!admitted("topic", "a", 1));
        // A text is equal as a whole.
        assert!(admitted("topic", "a, b", 3));
        assert!(!admitted("topic", "a", 3));
    }

    #[test]
    fn a_book_that_cannot_read_the_value_passes_nothing_while_one_that_can_does() {
        // `size` is an integer in `decision` and an enum in `note`.
        let shelf = shelf_of(vec![
            dec(1, &[("size", int(3))]),
            note(2, &[("size", text("big"))]),
        ]);
        let by = |value: &str| {
            filter(StatusFilterAsk {
                fields: vec![field_ask("size", value)],
                ..ask()
            })
        };
        let three = by("3");
        assert!(admits(&three, &shelf, 1, FRESH));
        assert!(!admits(&three, &shelf, 2, FRESH));
        let big = by("big");
        assert!(!admits(&big, &shelf, 1, FRESH));
        assert!(admits(&big, &shelf, 2, FRESH));
    }

    #[test]
    fn a_document_of_a_book_without_the_field_or_without_the_value_does_not_pass() {
        let shelf = shelf_of(vec![
            plain(1),
            dec(2, &[]),
            dec(3, &[("topic", list(&["x"]))]),
        ]);
        let by = filter(StatusFilterAsk {
            fields: vec![field_ask("topic", "x")],
            ..ask()
        });
        assert!(!admits(&by, &shelf, 1, FRESH), "the book has no such field");
        assert!(!admits(&by, &shelf, 2, FRESH), "the field is not written");
        assert!(admits(&by, &shelf, 3, FRESH));
    }

    #[test]
    fn an_invalid_document_passes_by_the_book_of_any_of_its_files_and_never_by_a_field() {
        // One identity in two invalid files, of two books.
        let shelf = shelf_of(vec![
            broken("decisions/a.md", 1),
            broken("notes/b.md", 1),
            broken("plain/c.md", 2),
        ]);
        let in_books = |names: &[&str]| {
            filter(StatusFilterAsk {
                books: books(names),
                ..ask()
            })
        };
        assert!(admits(&in_books(&["decision"]), &shelf, 1, FRESH));
        assert!(admits(&in_books(&["note"]), &shelf, 1, FRESH));
        assert!(admits(&in_books(&["note", "plain"]), &shelf, 1, FRESH));
        assert!(!admits(&in_books(&["plain"]), &shelf, 1, FRESH));
        assert!(admits(&in_books(&["plain"]), &shelf, 2, FRESH));
        let by_field = filter(StatusFilterAsk {
            fields: vec![field_ask("topic", "x")],
            ..ask()
        });
        assert!(!admits(&by_field, &shelf, 1, FRESH));
        // The standing of an invalid document is asked as for any.
        let pending = filter(StatusFilterAsk {
            standings: [StandingKind::Pending].into(),
            ..ask()
        });
        assert!(admits(&pending, &shelf, 1, StandingKind::Pending));
        assert!(!admits(&pending, &shelf, 1, FRESH));
    }

    #[test]
    fn an_identity_that_is_gone_or_unknown_passes_by_standing_alone() {
        let gone = shelf_of(vec![dec(1, &[])]);
        let unknown = shelf_of(vec![DocReading::Unparsed {
            origin: path("decisions/lost.md"),
            id: ReadId::Unreadable,
            why: RawProblem::NotAMapping,
        }]);
        let by_book = filter(StatusFilterAsk {
            books: books(&["decision"]),
            ..ask()
        });
        let by_field = filter(StatusFilterAsk {
            fields: vec![field_ask("topic", "x")],
            ..ask()
        });
        let by_standing = filter(StatusFilterAsk {
            standings: [StandingKind::Retired].into(),
            ..ask()
        });
        for (shelf, n) in [(&gone, 9), (&unknown, 1)] {
            assert!(!admits(&by_book, shelf, n, StandingKind::Retired));
            assert!(!admits(&by_field, shelf, n, StandingKind::Retired));
            assert!(admits(&by_standing, shelf, n, StandingKind::Retired));
            assert!(!admits(&by_standing, shelf, n, FRESH));
        }
    }

    #[test]
    fn an_identity_a_side_of_a_conflict_shows_passes_the_book_of_that_file_and_no_other() {
        use crate::domain::shelf::fixtures_tests::{sided, unreadable_at};
        // A file of the book `decision` holds both sides of 1 and 2; a file of the
        // book `note` may hold any.
        let shelf = shelf_of(vec![
            sided("decisions/x.md", &[1, 2]),
            unreadable_at("notes/u.md"),
        ]);
        let in_books = |names: &[&str]| {
            filter(StatusFilterAsk {
                books: books(names),
                ..ask()
            })
        };
        for n in [1, 2] {
            assert!(admits(&in_books(&["decision"]), &shelf, n, FRESH), "{n}");
            assert!(!admits(&in_books(&["note"]), &shelf, n, FRESH), "{n}");
        }
        // An identity no side shows has no book, though a file may hold it.
        assert!(!admits(&in_books(&["note"]), &shelf, 3, FRESH));
        assert!(!admits(&in_books(&["decision"]), &shelf, 3, FRESH));
    }

    #[test]
    fn a_file_under_no_book_passes_neither_the_book_nor_the_field() {
        // `Schema::membership` puts a file outside every directory in no book.
        let shelf = shelf_of(vec![
            broken("elsewhere/a.md", 1),
            reading(
                "elsewhere/b.md",
                2,
                "DEC-2",
                &[("title", text("t")), ("topic", list(&["x"]))],
            ),
        ]);
        let by_book = filter(StatusFilterAsk {
            books: books(&["decision"]),
            ..ask()
        });
        let by_field = filter(StatusFilterAsk {
            fields: vec![field_ask("topic", "x")],
            ..ask()
        });
        for n in [1, 2] {
            assert!(!admits(&by_book, &shelf, n, FRESH));
            assert!(!admits(&by_field, &shelf, n, FRESH));
        }
    }

    fn standings_of(kinds: &[(u128, StandingKind)]) -> BTreeMap<DocId, Standing> {
        kinds
            .iter()
            .map(|(n, kind)| (docid(*n), standing_of(*kind)))
            .collect()
    }

    #[test]
    fn with_no_place_the_page_is_what_the_other_kinds_admit_and_nothing_is_asked() {
        let shelf = shelf_of(vec![dec(1, &[]), dec(2, &[]), note(3, &[])]);
        let standings = standings_of(&[(1, FRESH), (2, STALE), (3, FRESH)]);
        let fresh = filter(StatusFilterAsk {
            standings: [FRESH].into(),
            ..ask()
        });
        let plan = fresh.plan(&shelf, &standings, &ledger(vec![]));
        assert!(plan.asks().is_empty());
        let page = plan.admit(&BTreeMap::new());
        assert_eq!(page.ids, vec![docid(1), docid(3)]);
        assert_eq!(page.places, None);
    }

    #[test]
    fn a_place_over_documents_that_stand_on_no_artifact_asks_nothing_and_admits_none() {
        let shelf = shelf_of(vec![dec(1, &[]), note(2, &[])]);
        let standings = standings_of(&[(1, FRESH), (2, FRESH)]);
        let in_src = filter(StatusFilterAsk {
            places: vec![PathGlob::new("src/**").expect("a pattern")],
            ..ask()
        });
        let plan = in_src.plan(&shelf, &standings, &ledger(vec![]));
        assert!(plan.asks().is_empty());
        let page = plan.admit(&BTreeMap::new());
        assert!(page.ids.is_empty());
        let places = page.places.expect("a place was asked");
        assert!(places.docs().is_empty() && places.unplaced().is_empty());
    }

    #[test]
    fn the_ask_is_kept_as_given() {
        let given = StatusFilterAsk {
            books: books(&["note", "decision"]),
            standings: [STALE].into(),
            readers: [ReaderCount::Nobody, ReaderCount::One].into(),
            fields: vec![field_ask("topic", "x"), field_ask("count", "1")],
            places: vec![PathGlob::new("src/**").expect("a pattern")],
        };
        assert_eq!(filter(given.clone()).ask(), &given);
    }

    #[test]
    fn a_book_that_is_not_declared_is_a_problem() {
        assert_eq!(
            problems(StatusFilterAsk {
                books: books(&["nothing"]),
                ..ask()
            }),
            vec![FilterProblem::UnknownBook(book_name("nothing"))]
        );
        assert_eq!(
            FilterProblem::UnknownBook(book_name("nothing")).to_string(),
            "there is no book `nothing`"
        );
    }

    #[test]
    fn a_field_no_book_declares_is_a_problem_and_a_link_is_no_field() {
        for name in ["nothing", "base"] {
            assert_eq!(
                problems(StatusFilterAsk {
                    fields: vec![field_ask(name, "x")],
                    ..ask()
                }),
                vec![FilterProblem::UnknownField(
                    EntryName::new(name).expect("a name")
                )],
                "{name}"
            );
        }
    }

    #[test]
    fn a_value_no_declaring_book_can_read_is_a_problem() {
        // `count` is an integer in the one book that declares it.
        assert_eq!(
            problems(StatusFilterAsk {
                fields: vec![field_ask("count", "many")],
                ..ask()
            }),
            vec![FilterProblem::ValueNotOfField {
                field: EntryName::new("count").expect("a name"),
                value: "many".to_owned(),
            }]
        );
        // `size` is an integer in one book and an enum in the other: neither reads this.
        assert_eq!(
            problems(StatusFilterAsk {
                fields: vec![field_ask("size", "huge")],
                ..ask()
            })
            .len(),
            1
        );
        // A list field reads any text as an item.
        assert!(
            StatusFilter::new(
                &schema(),
                StatusFilterAsk {
                    fields: vec![field_ask("topic", "anything at all")],
                    ..ask()
                }
            )
            .is_ok()
        );
    }

    #[test]
    fn an_empty_value_is_a_problem_whatever_the_type_of_the_field() {
        for field in ["topic", "count", "level", "flag", "title"] {
            for value in ["", "   ", "\t"] {
                assert_eq!(
                    problems(StatusFilterAsk {
                        fields: vec![field_ask(field, value)],
                        ..ask()
                    }),
                    vec![FilterProblem::EmptyValue {
                        field: EntryName::new(field).expect("a name")
                    }],
                    "{field}={value:?}"
                );
            }
        }
        assert!(
            FilterProblem::EmptyValue {
                field: EntryName::new("topic").expect("a name")
            }
            .to_string()
            .contains("`topic`")
        );
    }

    #[test]
    fn an_empty_value_of_a_field_no_book_declares_is_told_as_no_field() {
        assert_eq!(
            problems(StatusFilterAsk {
                fields: vec![field_ask("nothing", "")],
                ..ask()
            }),
            vec![FilterProblem::UnknownField(
                EntryName::new("nothing").expect("a name")
            )]
        );
    }

    #[test]
    fn the_item_of_a_list_asked_is_a_text_that_says_something_and_is_found_as_written() {
        let shelf = shelf_of(vec![
            dec(1, &[("topic", list(&["a", " b "]))]),
            dec(2, &[("topic", list(&["c"]))]),
        ]);
        for (value, in_one) in [("a", true), (" b ", true), ("b", false), ("c", false)] {
            let by_item = filter(StatusFilterAsk {
                fields: vec![field_ask("topic", value)],
                ..ask()
            });
            assert_eq!(admits(&by_item, &shelf, 1, FRESH), in_one, "{value:?}");
        }
    }

    #[test]
    fn a_field_written_with_nothing_is_no_value_so_no_condition_holds_for_it() {
        let shelf = shelf_of(vec![
            dec(1, &[("topic", list(&[])), ("count", text(""))]),
            dec(2, &[("topic", RawValue::Null)]),
        ]);
        for n in [1, 2] {
            let by_topic = filter(StatusFilterAsk {
                fields: vec![field_ask("topic", "a")],
                ..ask()
            });
            let by_count = filter(StatusFilterAsk {
                fields: vec![field_ask("count", "0")],
                ..ask()
            });
            assert!(!admits(&by_topic, &shelf, n, FRESH));
            assert!(!admits(&by_count, &shelf, n, FRESH));
        }
    }

    #[test]
    fn a_condition_of_no_value_holds_for_a_valid_document_of_a_declaring_book_with_none() {
        let shelf = shelf_of(vec![
            dec(1, &[("topic", list(&["x"]))]),
            // Not written, and written with nothing in it, which is not written.
            dec(2, &[]),
            dec(3, &[("topic", list(&[]))]),
            dec(4, &[("topic", RawValue::Null)]),
            note(5, &[("topic", text(" "))]),
            note(6, &[("topic", text("y"))]),
            // A book that does not declare the field, and files that are no valid
            // document.
            plain(7),
            broken("decisions/b.md", 8),
        ]);
        let none = filter(StatusFilterAsk {
            fields: vec![without("topic")],
            ..ask()
        });
        for n in [2, 3, 4, 5] {
            assert!(admits(&none, &shelf, n, FRESH), "{n}");
        }
        for (n, why) in [
            (1, "it has a value"),
            (6, "it has a value"),
            (7, "its book does not declare the field"),
            (8, "it is invalid"),
            (9, "no file carries it"),
        ] {
            assert!(!admits(&none, &shelf, n, FRESH), "{n}: {why}");
        }
    }

    #[test]
    fn a_condition_of_no_value_is_one_of_its_own_beside_the_others() {
        let shelf = shelf_of(vec![
            dec(1, &[("count", int(2))]),
            dec(2, &[("count", int(2)), ("flag", RawValue::Bool(true))]),
            dec(3, &[("flag", RawValue::Bool(true))]),
            note(4, &[]),
        ]);
        // No flag, and a count of 2: both hold.
        let both = filter(StatusFilterAsk {
            fields: vec![field_ask("count", "2"), without("flag")],
            ..ask()
        });
        assert!(admits(&both, &shelf, 1, FRESH));
        assert!(!admits(&both, &shelf, 2, FRESH));
        assert!(!admits(&both, &shelf, 3, FRESH));
        // Two fields without a value: every one has to hold.
        let neither = filter(StatusFilterAsk {
            fields: vec![without("count"), without("flag")],
            ..ask()
        });
        assert!(!admits(&neither, &shelf, 1, FRESH));
        assert!(!admits(&neither, &shelf, 3, FRESH));
        // With a book and a standing, as every kind of condition combines.
        let in_books = filter(StatusFilterAsk {
            books: books(&["decision"]),
            standings: [STALE].into(),
            readers: BTreeSet::new(),
            fields: vec![without("flag")],
            places: Vec::new(),
        });
        assert!(admits(&in_books, &shelf, 1, STALE));
        assert!(!admits(&in_books, &shelf, 1, FRESH));
        assert!(!admits(&in_books, &shelf, 3, STALE));
        // The same field asked twice with no value is the same condition.
        let twice = filter(StatusFilterAsk {
            fields: vec![without("flag"), without("flag")],
            ..ask()
        });
        assert!(admits(&twice, &shelf, 1, FRESH));
        assert!(!admits(&twice, &shelf, 2, FRESH));
    }

    #[test]
    fn a_condition_of_any_value_holds_for_a_valid_document_of_a_declaring_book_with_one() {
        let shelf = shelf_of(vec![
            dec(1, &[("topic", list(&["x"]))]),
            note(2, &[("topic", text("y"))]),
            // Not written, and written with nothing in it, which is not written.
            dec(3, &[]),
            dec(4, &[("topic", list(&[]))]),
            dec(5, &[("topic", RawValue::Null)]),
            note(6, &[("topic", text(" "))]),
            // A book that does not declare the field, and files that are no valid
            // document.
            plain(7),
            broken("decisions/b.md", 8),
        ]);
        let any = filter(StatusFilterAsk {
            fields: vec![with("topic")],
            ..ask()
        });
        for n in [1, 2] {
            assert!(admits(&any, &shelf, n, FRESH), "{n}");
        }
        for (n, why) in [
            (3, "it does not write it"),
            (4, "it writes it with nothing in it"),
            (5, "it writes it as null"),
            (6, "it writes it blank"),
            (7, "its book does not declare the field"),
            (8, "it is invalid"),
            (9, "no file carries it"),
        ] {
            assert!(!admits(&any, &shelf, n, FRESH), "{n}: {why}");
        }
    }

    #[test]
    fn a_condition_of_any_value_is_one_of_its_own_beside_the_others() {
        let shelf = shelf_of(vec![
            dec(1, &[("count", int(2)), ("topic", list(&["x"]))]),
            dec(2, &[("count", int(2))]),
            dec(3, &[("count", int(3)), ("topic", list(&["x"]))]),
        ]);
        // Any value of the field and a value of another, or of the same field.
        let both = filter(StatusFilterAsk {
            fields: vec![with("topic"), field_ask("count", "2")],
            ..ask()
        });
        assert!(admits(&both, &shelf, 1, FRESH));
        assert!(!admits(&both, &shelf, 2, FRESH));
        assert!(!admits(&both, &shelf, 3, FRESH));
        let same_field = filter(StatusFilterAsk {
            fields: vec![with("topic"), field_ask("topic", "x"), without("count")],
            ..ask()
        });
        assert!(!admits(&same_field, &shelf, 1, FRESH));
        let overlap = filter(StatusFilterAsk {
            fields: vec![with("topic"), field_ask("topic", "x")],
            ..ask()
        });
        assert!(admits(&overlap, &shelf, 1, FRESH));
        assert!(!admits(&overlap, &shelf, 2, FRESH));
        // With a book and a standing, as every kind of condition combines.
        let in_books = filter(StatusFilterAsk {
            books: books(&["decision"]),
            standings: [STALE].into(),
            readers: BTreeSet::new(),
            fields: vec![with("topic")],
            places: Vec::new(),
        });
        assert!(admits(&in_books, &shelf, 1, STALE));
        assert!(!admits(&in_books, &shelf, 1, FRESH));
        assert!(!admits(&in_books, &shelf, 2, STALE));
    }

    #[test]
    fn a_condition_of_any_value_of_a_required_field_passes_every_valid_document() {
        // `title` is required in the three books, so any value of it is asked without
        // a problem and every valid document passes, where no value of it is refused.
        let shelf = shelf_of(vec![dec(1, &[]), note(2, &[]), plain(3)]);
        let any = filter(StatusFilterAsk {
            fields: vec![with("title")],
            ..ask()
        });
        for n in [1, 2, 3] {
            assert!(admits(&any, &shelf, n, FRESH), "{n}");
        }
    }

    #[test]
    fn a_field_asked_with_any_value_and_with_no_value_is_one_problem() {
        for fields in [
            vec![with("topic"), without("topic")],
            vec![without("topic"), with("topic")],
            vec![
                without("topic"),
                with("topic"),
                without("topic"),
                field_ask("topic", "b"),
            ],
        ] {
            assert_eq!(
                problems(StatusFilterAsk { fields, ..ask() }),
                vec![FilterProblem::Contradicts {
                    field: entry("topic")
                }]
            );
        }
    }

    #[test]
    fn any_value_of_a_field_every_declaring_book_requires_is_not_a_problem() {
        // The refusal of a field that is always written is the one of no value alone.
        for field in ["title", "topic", "count"] {
            assert!(
                StatusFilter::new(
                    &schema(),
                    StatusFilterAsk {
                        fields: vec![with(field)],
                        ..ask()
                    }
                )
                .is_ok(),
                "{field}"
            );
        }
    }

    #[test]
    fn a_field_no_book_declares_is_a_problem_asked_with_any_value_too() {
        assert_eq!(
            problems(StatusFilterAsk {
                fields: vec![with("nothing"), with("base")],
                ..ask()
            }),
            vec![
                FilterProblem::UnknownField(entry("nothing")),
                FilterProblem::UnknownField(entry("base")),
            ]
        );
        // With no value too, it is told as not declared only.
        assert_eq!(
            problems(StatusFilterAsk {
                fields: vec![with("nothing"), without("nothing")],
                ..ask()
            }),
            vec![
                FilterProblem::UnknownField(entry("nothing")),
                FilterProblem::UnknownField(entry("nothing")),
            ]
        );
    }

    #[test]
    fn a_book_that_declares_the_field_with_another_type_still_holds_no_value() {
        // `size` is an integer in `decision` and an enum in `note`.
        let shelf = shelf_of(vec![
            dec(1, &[]),
            note(2, &[]),
            note(3, &[("size", text("big"))]),
        ]);
        let none = filter(StatusFilterAsk {
            fields: vec![without("size")],
            ..ask()
        });
        assert!(admits(&none, &shelf, 1, FRESH));
        assert!(admits(&none, &shelf, 2, FRESH));
        assert!(!admits(&none, &shelf, 3, FRESH));
    }

    #[test]
    fn a_field_asked_with_a_value_and_with_no_value_is_one_problem() {
        // However many times each is asked, and in any order.
        for fields in [
            vec![field_ask("topic", "a"), without("topic")],
            vec![without("topic"), field_ask("topic", "a")],
            vec![
                without("topic"),
                field_ask("topic", "a"),
                without("topic"),
                field_ask("topic", "b"),
            ],
        ] {
            assert_eq!(
                problems(StatusFilterAsk { fields, ..ask() }),
                vec![FilterProblem::Contradicts {
                    field: entry("topic")
                }]
            );
        }
        // Two values of one field are no contradiction of this kind, nor are two fields.
        assert!(
            StatusFilter::new(
                &schema(),
                StatusFilterAsk {
                    fields: vec![
                        field_ask("topic", "a"),
                        field_ask("topic", "b"),
                        without("count")
                    ],
                    ..ask()
                }
            )
            .is_ok()
        );
        assert_eq!(
            FilterProblem::Contradicts {
                field: entry("topic")
            }
            .to_string(),
            "the field `topic` is asked for with a value and with no value: no document holds both"
        );
    }

    #[test]
    fn no_value_asked_of_a_field_every_declaring_book_requires_is_a_problem() {
        // `title` is required in the three books.
        assert_eq!(
            problems(StatusFilterAsk {
                fields: vec![without("title")],
                ..ask()
            }),
            vec![FilterProblem::AlwaysWritten {
                field: entry("title")
            }]
        );
        assert_eq!(
            FilterProblem::AlwaysWritten {
                field: entry("title")
            }
            .to_string(),
            "the field `title` is required in every book that declares it: no document is without a value"
        );
        // An optional field is not, and nor is one required in only some books.
        let decls = vec![
            book(
                "decision",
                "decisions",
                "DEC",
                vec![
                    field("title", scalar("text")),
                    FieldEntryDecl {
                        name: "owner".to_owned(),
                        ty: scalar("text"),
                        presence: FieldPresence::Required,
                    },
                ],
            ),
            book(
                "note",
                "notes",
                "N",
                vec![
                    field("title", scalar("text")),
                    field("owner", scalar("text")),
                ],
            ),
        ];
        let some_require = Schema::validate(decls, &Default::default()).expect("a sound one");
        let ask_without = |name: &str| StatusFilterAsk {
            fields: vec![without(name)],
            ..ask()
        };
        assert!(StatusFilter::new(&some_require, ask_without("owner")).is_ok());
        assert!(StatusFilter::new(&schema(), ask_without("topic")).is_ok());
        // A book that requires it passes nothing, as a valid document always has one.
        let shelf = Shelf::build_listed(
            &some_require,
            vec![
                reading(
                    "decisions/dec-1.md",
                    1,
                    "DEC-1",
                    &[("title", text("t")), ("owner", text("me"))],
                ),
                reading("notes/n-2.md", 2, "N-2", &[("title", text("t"))]),
            ],
            &Default::default(),
        );
        let owned = StatusFilter::new(&some_require, ask_without("owner")).unwrap();
        assert!(!owned.admits(&shelf, docid(1), &standing_of(FRESH)));
        assert!(owned.admits(&shelf, docid(2), &standing_of(FRESH)));
        // With `--book`, only the books asked count: in `decision` alone the field is
        // always written, while `note` alone, or both, can be without it.
        let in_books = |names: &[&str]| StatusFilterAsk {
            books: books(names),
            fields: vec![without("owner")],
            ..ask()
        };
        assert_eq!(
            StatusFilter::new(&some_require, in_books(&["decision"]))
                .expect_err("decision requires it")
                .into_vec(),
            vec![FilterProblem::AlwaysWritten {
                field: entry("owner")
            }]
        );
        assert!(StatusFilter::new(&some_require, in_books(&["note"])).is_ok());
        assert!(StatusFilter::new(&some_require, in_books(&["decision", "note"])).is_ok());
    }

    #[test]
    fn a_field_no_book_declares_is_a_problem_asked_with_no_value_too() {
        assert_eq!(
            problems(StatusFilterAsk {
                fields: vec![without("nothing"), without("base")],
                ..ask()
            }),
            vec![
                FilterProblem::UnknownField(entry("nothing")),
                FilterProblem::UnknownField(entry("base")),
            ]
        );
        // Asked with a value and with no value too, it is told as not declared only.
        assert_eq!(
            problems(StatusFilterAsk {
                fields: vec![field_ask("nothing", "a"), without("nothing")],
                ..ask()
            }),
            vec![
                FilterProblem::UnknownField(entry("nothing")),
                FilterProblem::UnknownField(entry("nothing")),
            ]
        );
    }

    #[test]
    fn every_problem_is_collected() {
        let all = problems(StatusFilterAsk {
            books: books(&["nothing", "decision", "zero"]),
            standings: [STALE].into(),
            readers: BTreeSet::new(),
            fields: vec![
                field_ask("nothing", "x"),
                field_ask("count", "many"),
                field_ask("topic", "fine"),
            ],
            places: Vec::new(),
        });
        assert_eq!(
            all,
            vec![
                FilterProblem::UnknownBook(book_name("nothing")),
                FilterProblem::UnknownBook(book_name("zero")),
                FilterProblem::UnknownField(EntryName::new("nothing").expect("a name")),
                FilterProblem::ValueNotOfField {
                    field: EntryName::new("count").expect("a name"),
                    value: "many".to_owned(),
                },
            ]
        );
    }
}
