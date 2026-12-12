//! What a checked declaration says, gathered for one picture: every book and every
//! link, in the order the declaration writes them.
//!
//! [`ShelfMap::of`] reads a [`Schema`] and nothing else: no document, no ledger. It
//! adds nothing the declaration does not say (the model knows no kind of document,
//! so no meaning of a book is guessed here); a book is its name, directory, key
//! grammar, description and fields, and a link its holder, name, target, meaning,
//! count, cover and, for artifacts, its comparison and the preset it was expanded
//! from. The vocabularies the declaration names are listed with their words and no
//! count, and the macros the project vouches for with their words, by space, as the
//! declaration writes them. Drawing it is the adapter's.

use super::artifact::{Comparison, Space, VouchedSpaces};
use super::schema::{
    ArtifactCover, BookDescription, BookDir, BookName, BookScope, Cardinality, CoverSeverity,
    DeclaredLink, EntryName, FieldDecl, KeyPattern, PresetOrigin, Propagation, Schema, Vocabulary,
};

/// Every book and every link of a declaration, in the order it writes them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShelfMap {
    /// The books, as declared, one after another.
    pub books: Vec<BookMap>,
    /// The links of every book, book by book in the order of [`ShelfMap::books`],
    /// and within a book as declared.
    pub links: Vec<LinkMap>,
    /// The vocabularies the declaration has, in the order it writes them, each with
    /// its words and no count of their use (the use of a word is
    /// [`VocabularyUse`](super::vocabulary_use::VocabularyUse)'s, which reads the
    /// documents; the map reads the declaration only).
    pub vocabularies: Vec<Vocabulary>,
    /// The words of the macros the project vouches for, by space: the same words
    /// every ask that reads a name is given ([`Schema::vouched`]), so that what reads
    /// the declaration through the map asks with them as the use cases do.
    pub vouched: VouchedSpaces,
}

/// One book of a [`ShelfMap`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookMap {
    /// The name.
    pub name: BookName,
    /// The directory.
    pub dir: BookDir,
    /// Which files under the directory are its documents, and what one with no front
    /// matter is.
    pub scope: BookScope,
    /// The grammar of its keys.
    pub key: KeyPattern,
    /// What it is for, when the declaration says.
    pub description: Option<BookDescription>,
    /// Its fields, as declared.
    pub fields: Vec<(EntryName, FieldDecl)>,
}

/// One link of a [`ShelfMap`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkMap {
    /// The book that holds it.
    pub from: BookName,
    /// Its name.
    pub name: EntryName,
    /// What it points at.
    pub target: MapTarget,
    /// What it means for freshness.
    pub propagation: Propagation,
    /// How many a document writes.
    pub cardinality: Cardinality,
}

/// What a link of a [`ShelfMap`] points at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MapTarget {
    /// The documents of a book, which may be the book that holds the link.
    Book {
        /// The book.
        book: BookName,
        /// How strongly every document of it that no decision went against
        /// ([`NotStanding`](super::ledger::NotStanding)) is expected to be reached, or
        /// `None` ([`LinkKind::cover`](super::schema::LinkKind::cover)).
        cover: Option<CoverSeverity>,
    },
    /// Artifacts, by name in a space.
    Artifact {
        /// The space.
        space: Space,
        /// What of each artifact is compared.
        comparison: Comparison,
        /// The preset the link was expanded from, or none
        /// ([`BookSchema::preset_of`](super::schema::BookSchema::preset_of)). The
        /// values above are the link's, whichever it is.
        preset: Option<PresetOrigin>,
        /// How strongly, and which, of the names of the space are expected to be
        /// reached, or `None`
        /// ([`ArtifactLinkKind::cover`](super::schema::ArtifactLinkKind::cover)).
        cover: Option<ArtifactCover>,
    },
}

impl ShelfMap {
    /// The map of a checked declaration.
    pub fn of(schema: &Schema) -> Self {
        let books = schema
            .books()
            .values()
            .map(|book| BookMap {
                name: book.name().clone(),
                dir: book.dir().clone(),
                scope: book.scope().clone(),
                key: book.key().clone(),
                description: book.description().cloned(),
                fields: book
                    .fields()
                    .iter()
                    .map(|(name, decl)| (name.clone(), decl.clone()))
                    .collect(),
            })
            .collect();
        let links = schema
            .books()
            .values()
            .flat_map(|book| {
                book.all_links().iter().map(|(name, link)| {
                    let (target, propagation, cardinality) = match link {
                        DeclaredLink::Book(kind) => (
                            MapTarget::Book {
                                book: kind.target.clone(),
                                cover: kind.cover,
                            },
                            kind.propagation,
                            kind.cardinality,
                        ),
                        DeclaredLink::Artifact(kind) => (
                            MapTarget::Artifact {
                                space: kind.space.clone(),
                                comparison: kind.comparison.clone(),
                                preset: book.preset_of(name).cloned(),
                                cover: kind.cover.clone(),
                            },
                            kind.propagation.propagation(),
                            kind.cardinality,
                        ),
                    };
                    LinkMap {
                        from: book.name().clone(),
                        name: name.clone(),
                        target,
                        propagation,
                        cardinality,
                    }
                })
            })
            .collect();
        let vocabularies = schema.vocabularies().values().cloned().collect();
        Self {
            books,
            links,
            vocabularies,
            vouched: schema.vouched().clone(),
        }
    }
}

#[cfg(test)]
mod tests;
