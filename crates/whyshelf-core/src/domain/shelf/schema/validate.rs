//! The check of a declaration: what is read of each book ([`Draft`]), and the checks
//! that span the books, each collecting its problems with the others, so that
//! [`Schema::validate`](super::Schema::validate) returns every problem at once.

use std::collections::{BTreeMap, BTreeSet};

use crate::domain::nonempty::{Count, NonBlank, NonEmptySet, TextLiteral};

use super::super::artifact::{
    Comparison, ComparisonProblem, KnownSpaces, Selection, SelectionCheck, SelectionChecks, Space,
    SpaceStanding,
};
use super::link::{CoverRefusal, CoverTo, DraftCover, PartsLink, ReadCover, read_cover};
use super::vocabulary::{Found, Vocabularies};
use super::{
    ARTIFACT_TARGET, ArtifactCover, ArtifactLinkKind, ArtifactPropagation, BookCover,
    BookDescription, BookDir, BookName, BookRange, BookSchema, BookSchemaDecl, BookScope,
    Cardinality, CompareDecl, Declared, DeclaredLink, DocSelection, EntryName, FieldDecl,
    FieldEntryDecl, FieldType, FieldTypeDecl, FieldWord, KeyPattern, KeyPatternDecl, KeyPrefix,
    KeyWord, LinkEntryDecl, LinkKind, LinkTargetDecl, NamePlace, Origins, PresetOrigin,
    Propagation, SchemaProblem, Vocabulary, VocabularyDecl, VocabularyName, WordAt, WordsAt,
    offered, read_book_word, read_scope, read_word, report,
};

/// What [`Schema::validate`](super::Schema::validate) learns of one declaration before it can be judged
/// against the others. Every part that could be read is kept, so the problems that
/// span books are reported even when a book has a problem of its own.
pub(super) struct Draft {
    label: String,
    pub(super) name: Option<BookName>,
    dir: Option<BookDir>,
    scope: Option<BookScope>,
    pub(super) key: Option<KeyPattern>,
    description: Option<BookDescription>,
    fields: Declared<EntryName, FieldDecl>,
    links: Declared<EntryName, DraftEntry>,
    presets: BTreeMap<EntryName, PresetOrigin>,
    clean: bool,
}

/// A link of a draft, into a book or to artifacts.
enum DraftEntry {
    Book(DraftLink),
    Artifact(ArtifactLinkKind),
}

/// A link of a draft into a book: what is read of the declaration, before the
/// books are known together (the grammar of the target's keys is added when they
/// are).
struct DraftLink {
    target: BookName,
    cardinality: Cardinality,
    propagation: Propagation,
    cover: Option<DraftCover>,
}

impl Draft {
    pub(super) fn read(
        decl: BookSchemaDecl,
        vocabularies: &Vocabularies,
        spaces: &KnownSpaces,
        checks: &SelectionChecks,
        origins: &Origins,
        problems: &mut Vec<SchemaProblem>,
    ) -> Self {
        let label = decl.name.clone();
        let first_problem = problems.len();
        let name = read_book_name(&decl.name, problems);
        let dir = read_dir(&label, &decl.dir, problems);
        let key = read_key_pattern(&label, &decl.key, problems);
        let scope = read_scope(&label, decl.scope, problems);
        let description = read_description(&label, decl.description.as_deref(), problems);
        let fields = read_fields(&label, decl.fields, vocabularies, problems);
        let links = read_links(&label, decl.links, &fields, spaces, checks, problems);
        let presets = links
            .iter()
            .filter(|(_, entry)| matches!(entry, DraftEntry::Artifact(_)))
            .filter_map(|(link, _)| Some((link.clone(), origins.of(&label, link.as_str())?)))
            .collect();
        Self {
            label,
            name,
            dir,
            scope,
            key,
            description,
            fields,
            links,
            presets,
            clean: problems.len() == first_problem,
        }
    }

    /// The links of the draft into books.
    fn book_links(&self) -> impl Iterator<Item = (&EntryName, &DraftLink)> {
        self.links.iter().filter_map(|(name, entry)| match entry {
            DraftEntry::Book(link) => Some((name, link)),
            DraftEntry::Artifact(_) => None,
        })
    }

    /// The book, when the declaration had no problem of its own. `key_of` gives the
    /// grammar of the keys of every book whose name and key were read; a link into
    /// a book that is not there was refused before, so a clean draft finds its
    /// targets. `selections` are the conditions of the `where` of each link, read
    /// against the fields of its target ([`resolve_wheres`]), by the book that declares
    /// the link and its name.
    pub(super) fn into_schema(
        self,
        key_of: &BTreeMap<BookName, KeyPattern>,
        selections: &BTreeMap<(BookName, EntryName), DocSelection>,
    ) -> Option<BookSchema> {
        if !self.clean {
            return None;
        }
        let own = self.name.clone()?;
        let mut links = Declared::default();
        for (name, entry) in self.links.into_entries() {
            let link = match entry {
                DraftEntry::Artifact(kind) => DeclaredLink::Artifact(kind),
                DraftEntry::Book(link) => DeclaredLink::Book(LinkKind {
                    target_key: key_of.get(&link.target)?.clone(),
                    target: link.target,
                    cardinality: link.cardinality,
                    propagation: link.propagation,
                    cover: link.cover.map(|cover| {
                        BookCover::new(
                            cover.severity,
                            selections.get(&(own.clone(), name.clone())).cloned(),
                        )
                    }),
                }),
            };
            links.insert(name, link);
        }
        Some(BookSchema {
            name: self.name?,
            range: BookRange::new(self.dir?, self.scope?),
            key: self.key?,
            description: self.description,
            fields: self.fields,
            links,
            presets: self.presets,
        })
    }
}

fn read_description(
    book: &str,
    text: Option<&str>,
    problems: &mut Vec<SchemaProblem>,
) -> Option<BookDescription> {
    match BookDescription::new(text?) {
        Ok(description) => Some(description),
        Err(why) => {
            problems.push(SchemaProblem::BadDescription {
                book: book.to_owned(),
                why,
            });
            None
        }
    }
}

fn read_book_name(text: &str, problems: &mut Vec<SchemaProblem>) -> Option<BookName> {
    if text == ARTIFACT_TARGET {
        problems.push(SchemaProblem::ReservedBookName);
        return None;
    }
    match BookName::new(text) {
        Ok(name) => Some(name),
        Err(why) => {
            problems.push(SchemaProblem::BadName {
                place: NamePlace::Book,
                text: text.to_owned(),
                why,
            });
            None
        }
    }
}

fn read_dir(book: &str, text: &str, problems: &mut Vec<SchemaProblem>) -> Option<BookDir> {
    match BookDir::new(text) {
        Ok(dir) => Some(dir),
        Err(source) => {
            problems.push(SchemaProblem::BadDir {
                book: book.to_owned(),
                source,
            });
            None
        }
    }
}

pub(super) fn read_key_pattern(
    book: &str,
    decl: &KeyPatternDecl,
    problems: &mut Vec<SchemaProblem>,
) -> Option<KeyPattern> {
    match decl {
        KeyPatternDecl::Word(word) => {
            report(read_book_word(word, book), problems).map(|word| match word {
                KeyWord::Slug => KeyPattern::Slug,
            })
        }
        KeyPatternDecl::Prefixed { prefix } => match KeyPrefix::new(prefix) {
            Ok(prefix) => Some(KeyPattern::Prefixed(prefix)),
            Err(why) => {
                problems.push(SchemaProblem::BadKeyPrefix {
                    book: book.to_owned(),
                    why,
                });
                None
            }
        },
    }
}

/// The fields of a book, in the order written; one that breaks a rule is reported
/// and left out.
fn read_fields(
    book: &str,
    entries: Vec<FieldEntryDecl>,
    vocabularies: &Vocabularies,
    problems: &mut Vec<SchemaProblem>,
) -> Declared<EntryName, FieldDecl> {
    let mut fields = Declared::default();
    for entry in entries {
        let name = match EntryName::new(&entry.name) {
            Ok(name) => name,
            Err(why) => {
                problems.push(SchemaProblem::BadName {
                    place: NamePlace::Field {
                        book: book.to_owned(),
                    },
                    text: entry.name,
                    why,
                });
                continue;
            }
        };
        let Some(ty) = read_field_type(book, &entry.name, entry.ty, vocabularies, problems) else {
            continue;
        };
        let decl = FieldDecl {
            ty,
            presence: entry.presence,
        };
        if !fields.insert(name.clone(), decl) {
            problems.push(SchemaProblem::DuplicateField {
                book: book.to_owned(),
                name,
            });
        }
    }
    fields
}

/// The type of a field; none when its word is no type, it is an enum that cannot be
/// made, or it names a vocabulary the declaration does not have (the problem is
/// reported, except for a vocabulary left out for a problem of its own, told where it
/// was written).
fn read_field_type(
    book: &str,
    field: &str,
    ty: FieldTypeDecl,
    vocabularies: &Vocabularies,
    problems: &mut Vec<SchemaProblem>,
) -> Option<FieldType> {
    let words = match ty {
        FieldTypeDecl::Word(word) => {
            let at = WordAt::Field {
                book: book.to_owned(),
                field: field.to_owned(),
            };
            return report(read_word(&word, at), problems).map(FieldType::Scalar);
        }
        FieldTypeDecl::Tags(name) => {
            return match vocabularies.find(&name) {
                Found::Kept(vocabulary) => Some(FieldType::Tags(vocabulary.clone())),
                Found::Refused => None,
                Found::Unknown => {
                    problems.push(SchemaProblem::UnknownVocabulary {
                        book: book.to_owned(),
                        field: field.to_owned(),
                        name,
                    });
                    None
                }
            };
        }
        FieldTypeDecl::Enum(words) => words,
    };
    let at = WordsAt::Enum {
        book: book.to_owned(),
        field: field.to_owned(),
    };
    read_word_set(words, &at, problems).map(FieldType::Enum)
}

/// The words of an enum or of a vocabulary: the one reading of a list of words in a
/// declaration, for both.
///
/// Every word must keep the grammar of words ([`FieldWord`]), and the list must hold
/// one. A word written twice is kept once, and what else is done is the one place of
/// the rule, chosen by where the list was written ([`WordsAt`]):
///
/// - the words of an enum: nothing more. Every release has read an enum that lists a
///   word twice as the word once, and a project that wrote one keeps being read after
///   an upgrade (REQ-46), so the repeat is no problem of the declaration.
/// - the words of a vocabulary: [`SchemaProblem::RepeatedWord`], told once for each
///   word however many times it is written. A vocabulary is a form no earlier release
///   read, so there is nothing written that it could refuse to read.
///
/// A word that breaks a rule is reported, and the words that do not are still read, so
/// the problems of the list come at once. The set is given whenever it holds a word, a
/// problem told or not: whoever reads the list tells from the problems whether to keep
/// what it made.
fn read_word_set(
    words: Vec<String>,
    at: &WordsAt,
    problems: &mut Vec<SchemaProblem>,
) -> Option<NonEmptySet<FieldWord>> {
    let before_words = problems.len();
    let mut set = BTreeSet::new();
    let mut told = BTreeSet::new();
    for word in words {
        match FieldWord::new(&word) {
            Ok(word) => {
                if !set.insert(word.clone())
                    && told.insert(word.clone())
                    && let Some(problem) = at.repeated(word)
                {
                    problems.push(problem);
                }
            }
            Err(why) => problems.push(SchemaProblem::BadName {
                place: at.place(),
                text: word,
                why,
            }),
        }
    }
    match NonEmptySet::from_set(set) {
        Ok(set) => Some(set),
        Err(_) => {
            // A word that broke the grammar was reported above; a list that listed
            // nothing at all is the problem here.
            if problems.len() == before_words {
                problems.push(at.empty());
            }
            None
        }
    }
}

/// The vocabularies of a declaration, in the order written. One that breaks a rule
/// (a name that breaks the grammar of names, a name written twice, a list of words
/// that [`read_word_set`] has a problem with) is reported and left out, and its name
/// is kept as written, so that a field that names it is left out with no problem of
/// its own.
pub(super) fn read_vocabularies(
    decls: Vec<VocabularyDecl>,
    problems: &mut Vec<SchemaProblem>,
) -> Vocabularies {
    let mut vocabularies = Vocabularies::default();
    // Every name read, kept or not: a name written twice is told whether or not either
    // has a problem of its own.
    let mut seen = BTreeSet::new();
    for decl in decls {
        let VocabularyDecl {
            name: written,
            words,
        } = decl;
        let before = problems.len();
        let name = match VocabularyName::new(&written) {
            Ok(name) => Some(name),
            Err(why) => {
                problems.push(SchemaProblem::BadName {
                    place: NamePlace::Vocabulary,
                    text: written.clone(),
                    why,
                });
                None
            }
        };
        let at = WordsAt::Vocabulary {
            name: written.clone(),
        };
        let words = read_word_set(words, &at, problems);
        if let Some(name) = &name
            && !seen.insert(name.clone())
        {
            problems.push(SchemaProblem::DuplicateVocabulary { name: name.clone() });
        }
        let kept = match (name, words) {
            (Some(name), Some(words)) if problems.len() == before => vocabularies
                .kept
                .insert(name.clone(), Vocabulary::new(name, words)),
            _ => false,
        };
        if !kept {
            vocabularies.refused.insert(written);
        }
    }
    vocabularies
}

/// The links of a book, into books and to artifacts; one that breaks a rule is
/// reported and left out. `fields` are the fields already read, for a name that is
/// both. A name is one link, whichever its target: a name written twice is reported
/// whether the two point at books or at artifacts. `spaces` are the spaces the
/// adapters offer. The links kept are in the order written.
fn read_links(
    book: &str,
    entries: Vec<LinkEntryDecl>,
    fields: &Declared<EntryName, FieldDecl>,
    spaces: &KnownSpaces,
    checks: &SelectionChecks,
    problems: &mut Vec<SchemaProblem>,
) -> Declared<EntryName, DraftEntry> {
    let mut links = Declared::default();
    // The links of the book as declared, for the `parts` of a cover to name one.
    let declared = entries.clone();
    let link_of = parts_link_of(&declared);
    for entry in entries {
        let name = match EntryName::new(&entry.name) {
            Ok(name) => name,
            Err(why) => {
                problems.push(SchemaProblem::BadName {
                    place: NamePlace::Link {
                        book: book.to_owned(),
                    },
                    text: entry.name,
                    why,
                });
                continue;
            }
        };
        let target = match entry.target {
            LinkTargetDecl::Artifact => None,
            LinkTargetDecl::Book(target) => match BookName::new(&target) {
                Ok(target) => Some(target),
                Err(why) => {
                    problems.push(SchemaProblem::BadName {
                        place: NamePlace::LinkTarget {
                            book: book.to_owned(),
                            link: entry.name,
                        },
                        text: target,
                        why,
                    });
                    continue;
                }
            },
        };
        if fields.contains_key(&name) {
            problems.push(SchemaProblem::NameCollision {
                book: book.to_owned(),
                name: name.clone(),
            });
        }
        if links.contains_key(&name) {
            problems.push(SchemaProblem::DuplicateLink {
                book: book.to_owned(),
                name: name.clone(),
            });
        }
        let to = if target.is_some() {
            CoverTo::Book
        } else {
            CoverTo::Artifacts
        };
        let cover = match read_cover(entry.cover.as_ref(), to, &link_of) {
            Ok(cover) => cover,
            Err(refusal) => {
                problems.push(cover_problem(book, name, refusal));
                continue;
            }
        };
        match target {
            Some(target) => {
                let cover = match cover {
                    ReadCover::Book(cover) => Some(cover),
                    ReadCover::Nothing | ReadCover::Artifacts(_) => None,
                };
                if entry.compare.is_some() {
                    problems.push(SchemaProblem::CompareOnBookLink {
                        book: book.to_owned(),
                        link: name,
                    });
                    continue;
                }
                if entry.space.is_some() {
                    problems.push(SchemaProblem::SpaceOnBookLink {
                        book: book.to_owned(),
                        link: name,
                    });
                    continue;
                }
                let link = DraftLink {
                    target,
                    cardinality: entry.cardinality,
                    propagation: entry.propagation,
                    cover,
                };
                links.insert(name, DraftEntry::Book(link));
            }
            None => {
                let Some(space) = read_space(book, &name, entry.space.as_deref(), spaces, problems)
                else {
                    continue;
                };
                let cover = match cover {
                    ReadCover::Artifacts(cover) => {
                        if let Some(problem) =
                            selection_problem(book, &name, &space, &cover, checks)
                        {
                            problems.push(problem);
                            continue;
                        }
                        Some(cover)
                    }
                    ReadCover::Nothing | ReadCover::Book(_) => None,
                };
                let comparison = match comparison_of(entry.compare.as_ref()) {
                    Ok(comparison) => comparison,
                    Err(why) => {
                        problems.push(SchemaProblem::BadComparison {
                            book: book.to_owned(),
                            link: name,
                            why,
                        });
                        continue;
                    }
                };
                let Some(propagation) = ArtifactPropagation::of(entry.propagation) else {
                    problems.push(SchemaProblem::ArtifactReplaces {
                        book: book.to_owned(),
                        link: name,
                    });
                    continue;
                };
                let link = ArtifactLinkKind {
                    space,
                    cardinality: entry.cardinality,
                    propagation,
                    comparison,
                    cover,
                };
                links.insert(name, DraftEntry::Artifact(link));
            }
        }
    }
    links
}

/// What a link to artifacts compares, as declared: `bytes` when it says none. The one
/// reading of `compare`, for the link and for the `parts` of a cover that names it.
fn comparison_of(compare: Option<&CompareDecl>) -> Result<Comparison, ComparisonProblem> {
    match compare {
        None => Ok(Comparison::Bytes),
        Some(decl) => Comparison::parse(&decl.kind, &decl.ignore),
    }
}

/// Each link of a book (`entries`) as the reader of `parts` needs to know it, by its
/// name as written: none, a link into a book, or a link to artifacts with what it
/// means and compares.
fn parts_link_of(entries: &[LinkEntryDecl]) -> impl Fn(&str) -> PartsLink + '_ {
    move |name: &str| match entries.iter().find(|entry| entry.name == name) {
        None => PartsLink::Undeclared,
        Some(entry) => match entry.target {
            LinkTargetDecl::Book(_) => PartsLink::IntoABook,
            LinkTargetDecl::Artifact => PartsLink::ToArtifacts {
                propagation: entry.propagation,
                comparison: comparison_of(entry.compare.as_ref()).ok(),
            },
        },
    }
}

/// The problem a `cover` that the reader refused is.
fn cover_problem(book: &str, link: EntryName, refusal: CoverRefusal) -> SchemaProblem {
    let book = book.to_owned();
    match refusal {
        CoverRefusal::Word(value) => SchemaProblem::BadCover { book, link, value },
        CoverRefusal::SelectionOnBookLink => SchemaProblem::SelectionOnBookLink { book, link },
        CoverRefusal::WhereOnArtifactLink => SchemaProblem::WhereOnArtifactLink { book, link },
        CoverRefusal::NeedsSelection => SchemaProblem::CoverNeedsSelection { book, link },
        CoverRefusal::Selection(why) => SchemaProblem::BadSelection { book, link, why },
        CoverRefusal::Parts { whole, why } => SchemaProblem::BadParts {
            book,
            link,
            whole,
            why,
        },
        CoverRefusal::PartsStrength(value) => SchemaProblem::BadPartsStrength { book, link, value },
    }
}

/// What a selection that nobody asked about is read as: a space that cannot list.
const NOT_ASKED: TextLiteral = TextLiteral::new("not asked");

/// The problem of a `cover` whose selection the space of its link does not read, as
/// the adapters answered it (`checks`), or none when it reads it. A selection with no
/// answer is read as an adapter that lists nothing: the refusal is the side it falls
/// to.
fn selection_problem(
    book: &str,
    link: &EntryName,
    space: &Space,
    cover: &ArtifactCover,
    checks: &SelectionChecks,
) -> Option<SchemaProblem> {
    let (book, link, space) = (book.to_owned(), link.clone(), space.clone());
    match checks.get(&(space.clone(), cover.selection().clone())) {
        Some(SelectionCheck::Ok) => None,
        Some(SelectionCheck::NotASelection(why)) => Some(SchemaProblem::NotASelection {
            book,
            link,
            space,
            why: why.clone(),
        }),
        Some(SelectionCheck::CannotList(why)) => Some(SchemaProblem::SpaceCannotList {
            book,
            link,
            space,
            why: why.clone(),
        }),
        None => Some(SchemaProblem::SpaceCannotList {
            book,
            link,
            space,
            why: NonBlank::from(NOT_ASKED),
        }),
    }
}

/// The (space, selection)s to ask the adapters about: the selection of the `cover` of
/// each link to artifacts that [`read_links`] would read a selection of, by the same
/// reader. A link that has a problem of its name, its `cover` or its space is not
/// asked about, and its problem is told, once, by [`read_links`].
pub(super) fn asked_selections(
    books: &[BookSchemaDecl],
    spaces: &KnownSpaces,
) -> BTreeSet<(Space, Selection)> {
    let mut asks = BTreeSet::new();
    // The problems are told by `read_links`: here only the links they leave out.
    let mut told_elsewhere = Vec::new();
    for book in books {
        for entry in &book.links {
            let Ok(name) = EntryName::new(&entry.name) else {
                continue;
            };
            if !matches!(entry.target, LinkTargetDecl::Artifact) {
                continue;
            }
            let Ok(ReadCover::Artifacts(cover)) = read_cover(
                entry.cover.as_ref(),
                CoverTo::Artifacts,
                &parts_link_of(&book.links),
            ) else {
                continue;
            };
            if let Some(space) = read_space(
                &book.name,
                &name,
                entry.space.as_deref(),
                spaces,
                &mut told_elsewhere,
            ) {
                asks.insert((space, cover.selection().clone()));
            }
        }
    }
    asks
}

/// The space of a link to artifacts: written, a space, and one the adapters offer
/// (the spaces come from the port, as a value). Each of the three that is not so is
/// reported, and a space kept for later is reported as that, with what it is kept
/// for, and not as one that is unknown.
fn read_space(
    book: &str,
    link: &EntryName,
    written: Option<&str>,
    spaces: &KnownSpaces,
    problems: &mut Vec<SchemaProblem>,
) -> Option<Space> {
    let Some(written) = written else {
        problems.push(SchemaProblem::NoSpace {
            book: book.to_owned(),
            link: link.clone(),
        });
        return None;
    };
    let space = match Space::new(written) {
        Ok(space) => space,
        Err(why) => {
            problems.push(SchemaProblem::BadSpace {
                book: book.to_owned(),
                link: link.clone(),
                why,
            });
            return None;
        }
    };
    match spaces.standing(&space) {
        SpaceStanding::Offered => Some(space),
        SpaceStanding::Reserved { held_for } => {
            problems.push(SchemaProblem::ReservedSpace {
                book: book.to_owned(),
                link: link.clone(),
                space,
                held_for: held_for.clone(),
            });
            None
        }
        SpaceStanding::Unknown => {
            problems.push(SchemaProblem::UnknownSpace {
                book: book.to_owned(),
                link: link.clone(),
                space,
                offered: offered(spaces),
            });
            None
        }
    }
}

/// The names of the books declared, each once; a name written twice is reported
/// (once, however many times it is written).
pub(super) fn declared_names<'a>(
    drafts: &'a [Draft],
    problems: &mut Vec<SchemaProblem>,
) -> BTreeSet<&'a BookName> {
    let mut seen = BTreeSet::new();
    let mut reported = BTreeSet::new();
    for name in drafts.iter().filter_map(|d| d.name.as_ref()) {
        if !seen.insert(name) && reported.insert(name) {
            problems.push(SchemaProblem::DuplicateBook { name: name.clone() });
        }
    }
    seen
}

/// A link into a book that is not declared, and a `Replaces` link that leaves its
/// own book.
pub(super) fn check_links(
    drafts: &[Draft],
    declared: &BTreeSet<&BookName>,
    problems: &mut Vec<SchemaProblem>,
) {
    for draft in drafts {
        for (link, kind) in draft.book_links() {
            if !declared.contains(&kind.target) {
                problems.push(SchemaProblem::UnknownLinkTarget {
                    book: draft.label.clone(),
                    link: link.clone(),
                    target: kind.target.clone(),
                });
            }
            if kind.propagation == Propagation::Replaces
                && draft.name.as_ref().is_some_and(|own| *own != kind.target)
            {
                problems.push(SchemaProblem::ReplacesForeign {
                    book: draft.label.clone(),
                    link: link.clone(),
                    target: kind.target.clone(),
                });
            }
        }
    }
}

/// The selection of each link into a book that writes a `where`, read against the
/// fields of its target book, by the book that declares the link and its name. A
/// condition that cannot be read is a problem, each told. A link whose target is not a
/// book of the declaration, or whose target book has a problem of its own, is left
/// out: that problem is told already, and no second one is made of it.
pub(super) fn resolve_wheres(
    drafts: &[Draft],
    problems: &mut Vec<SchemaProblem>,
) -> BTreeMap<(BookName, EntryName), DocSelection> {
    let mut selections = BTreeMap::new();
    for draft in drafts {
        let Some(own) = &draft.name else {
            continue;
        };
        for (link, kind) in draft.book_links() {
            let Some(decls) = kind.cover.as_ref().and_then(|cover| cover.r#where.as_ref()) else {
                continue;
            };
            let Some(target) = drafts
                .iter()
                .find(|other| other.name.as_ref() == Some(&kind.target) && other.clean)
            else {
                continue;
            };
            match DocSelection::read(&target.fields, decls) {
                Ok(selection) => {
                    selections.insert((own.clone(), link.clone()), selection);
                }
                Err(refusals) => {
                    for refusal in refusals.iter() {
                        problems.push(SchemaProblem::BadWhere {
                            book: draft.label.clone(),
                            link: link.clone(),
                            target: kind.target.clone(),
                            field: refusal.field.clone(),
                            value: refusal.value.clone(),
                            why: refusal.why.clone(),
                        });
                    }
                }
            }
        }
    }
    selections
}

/// Two or more books that use one key prefix.
pub(super) fn check_prefixes(drafts: &[Draft], problems: &mut Vec<SchemaProblem>) {
    let mut by_prefix: BTreeMap<&KeyPrefix, BTreeSet<&BookName>> = BTreeMap::new();
    for draft in drafts {
        if let (Some(name), Some(KeyPattern::Prefixed(prefix))) = (&draft.name, &draft.key) {
            by_prefix.entry(prefix).or_default().insert(name);
        }
    }
    for (prefix, books) in by_prefix {
        if let Count::Many(books) = Count::of(books.into_iter().cloned()) {
            problems.push(SchemaProblem::PrefixClash {
                prefix: prefix.clone(),
                books,
            });
        }
    }
}

/// Two books whose directories are the same or nest.
pub(super) fn check_dirs(drafts: &[Draft], problems: &mut Vec<SchemaProblem>) {
    for (i, a) in drafts.iter().enumerate() {
        for b in &drafts[i + 1..] {
            if let (Some(an), Some(ad), Some(bn), Some(bd)) = (&a.name, &a.dir, &b.name, &b.dir)
                && an != bn
                && ad.overlaps(bd)
            {
                problems.push(SchemaProblem::DirOverlap {
                    first: an.clone(),
                    second: bn.clone(),
                });
            }
        }
    }
}
