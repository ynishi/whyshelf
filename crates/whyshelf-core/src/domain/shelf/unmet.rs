//! The related approved documents a pending document has not met: what `check` lists
//! when `[check]` declares `unmet`.
//!
//! A pending document is approved while the approved documents it may contradict sit
//! unread. `check` asks, for each pending document, the first N of the approved
//! documents `related` lists for it (`Corpus::rank`, with no filter on the book), and
//! whether the pending document met each of them: it links to it, whatever the link
//! means, or it names it in its field of documents read and found unrelated. A
//! document it has not met is listed, with the ways it can still be met. `check`
//! tells that a document was looked at, and never that the documents are unrelated or
//! that they agree.
//!
//! The same list is made for a document that is approved when it was never approved
//! (below, "At approval"), whatever its standing. Where the docs of this module say "the
//! pending document", they name the document whose list is made: a pending one for
//! `check`, one never approved at its approval.
//!
//! ```text
//!   [check] unmet = { candidates = N, field = F, strength = S }
//!        │
//!        ▼  of(shelf, ledger, standings)               None when nothing is declared
//!   P = each valid, pending document of a book that declares F, by key, then identity
//!        │      (no P: Some with no entry, and no Corpus is made)
//!        ▼
//!   Corpus::of(shelf), once
//!        │
//!   for each P:  Corpus::query(P) ──► Corpus::rank(standings) ──► the first N
//!        │                                  (cut first, then subtract)
//!        ├─ items of F in P ──► NamedItem::read ──► Doc { id } | Miss(NamedMiss)
//!        ├─ met(P, items, A) ──► Linked(link) | Named | none
//!        └─ A not met ──► UnmetPair { related, standing, of: UnmetOf { ways } }
//!        ▼
//!   UnmetCheck { strength, entries: [UnmetEntry { doc, unmet, names_nothing }] }
//!        entries only for a P with a pair or an item that names nothing
//!
//!   at an approval of P:  Unmet::asks_at_approval(P)? ──► the list of P ──► at_approval(P)
//!        │ not asked, or nothing to say ─────────► Silent
//!        │ a pair, and the strength is error ────► HeldBack(UnmetTold)
//!        └ otherwise ────────────────────────────► Told(UnmetTold)
//! ```
//!
//! # Rules
//!
//! - **Which documents are looked at.** A valid document whose standing is pending
//!   and whose book declares the field `unmet` names (`Unmet::looks_at`, the one
//!   place this is decided). The pending document is the query; it is not a
//!   candidate. A denied document is not looked at: at `error` each document listed
//!   with a document not met is a fault of `check` and of the gate, and a denied
//!   document may stay denied for good, so the gate would fail for a document nobody
//!   means to approve. Its list is asked when it is approved (below).
//! - **Candidates.** The order and the points of `related` ([`rank`](super::related::rank)),
//!   book and all: the first N documents of `related <P> --all`. They are cut to N
//!   first, and the documents met are taken out of those, so a document met does not
//!   bring the N+1th in.
//! - **Met.** From the pending document to the candidate only ([`met`]): one of its
//!   links, of any meaning, names the candidate, or the field names it
//!   ([`NamedItem::read`]). A link from the candidate to the pending document meets
//!   nothing.
//! - **An item of the field** is read as a person reads a reference they type
//!   ([`Reference`] and [`resolve`]), each once for a run. An item that names no
//!   document is told with the reason ([`NamedMiss`]) and never fails the check.
//!   A short identity is not read (it may stop naming one document when another is
//!   written), and the pending document itself is no document to name.
//! - **The ways.** [`UnmetOf`] lists, for a pair, the links the pending document's
//!   book declares to the candidate's book, the pending document may still write:
//!   those that inform, those that depend, then those that replace, each in the order
//!   of their names. A link that holds at most one document and already holds one is
//!   not listed.
//! - **Time.** No clock is read: whether a document is pending does not change with
//!   a day, and a candidate is any approval ([`is_candidate`](super::related::is_candidate)),
//!   expired ones too. What changes with a day is only the word of the standing of a
//!   candidate.
//! - **Order of the answer.** The entries are in the order of the keys of the
//!   documents, then their identities; the pairs of an entry, in the order of
//!   `related`; the names that name nothing, in the order the field writes them.
//!
//! # At approval
//!
//! A document never approved is asked the same question when it is approved, on the ledger
//! and the standings the approval is decided on: one that is valid, of a book that
//! declares the field, and never approved, whatever its standing
//! (`Unmet::asks_at_approval`, the one place this is decided). A revoked approval
//! counts as never made, so every pending document is asked, and so is a denied one
//! that was never approved; a document approved before is not asked again, whatever
//! stands about it now, since an approval of it pinned what it met.
//! What an approval does with the list (`Unmet::at_approval`, the one place it is
//! decided):
//!
//! - **[`AtApproval::Silent`].** The document is not asked, or the list has nothing
//!   to say.
//! - **[`AtApproval::Told`].** The list has something to say, and does not fail at
//!   the strength of the declaration ([`UnmetEntry::fails`]). The approval is made and
//!   the list is told.
//! - **[`AtApproval::HeldBack`].** The list has a document not met and the strength is
//!   `error`. The approval is not made.
//!
//! The items of the field that name no document are told and never hold an approval
//! back, at either strength. A told list carries the field it names and the keys of
//! the documents it names ([`UnmetTold`]), so that it is written whole wherever it
//! travels.

use std::cell::OnceCell;
use std::collections::BTreeMap;

use crate::domain::id::DocId;
use crate::domain::nonempty::NonBlank;

use super::build::Shelf;
use super::doc::{Doc, DocKey, FieldValue, LinkNamed};
use super::freshness::{Standing, StandingKind};
use super::ledger::Ledger;
use super::lookup::{Reference, Resolution, resolve};
use super::related::{Corpus, Related};
use super::schema::{EntryName, FaultSeverity, Propagation, UnmetRule};

/// What `check` lists of the related approved documents the pending documents have not
/// met: how strongly it counts, and each pending document with something to say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnmetCheck {
    /// How strongly the list counts, as `[check] unmet` declares.
    pub strength: FaultSeverity,
    /// The pending documents with a document not met or an item that names nothing,
    /// in the order of their keys, then their identities.
    pub entries: Vec<UnmetEntry>,
}

/// A pending document, the related approved documents it has not met, and the items of
/// its field that name no document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnmetEntry {
    /// The pending document.
    pub doc: DocId,
    /// The approved documents among its first N it has not met, in the order of `related`.
    pub unmet: Vec<UnmetPair>,
    /// The items of its field that name no document, in the order written.
    pub names_nothing: Vec<NameMiss>,
}

impl UnmetEntry {
    /// Whether the list fails at `strength`: it counts at [`FaultSeverity::Error`] and
    /// has a document not met. The items of the field that name no document never
    /// fail it. The one place this is decided.
    pub fn fails(&self, strength: FaultSeverity) -> bool {
        strength == FaultSeverity::Error && !self.unmet.is_empty()
    }
}

/// The list of a document never approved that is approved, with the field it names
/// and the keys of the documents it names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnmetTold {
    /// The field of `[check] unmet`, in which the document may name the documents it
    /// read and found unrelated.
    pub field: EntryName,
    /// The list.
    pub entry: UnmetEntry,
    /// The key of the pending document and of each approved document the list names.
    pub keys: BTreeMap<DocId, DocKey>,
}

/// What an approval of a document never approved does with its list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AtApproval {
    /// The document is not asked (it is not valid, it was approved before, or its book
    /// does not declare the field), or the list has nothing to say.
    Silent,
    /// The approval is made and the list is told.
    Told(UnmetTold),
    /// The approval is not made: the list has a document not met and `[check] unmet`
    /// counts that at `error`.
    HeldBack(UnmetTold),
}

/// An approved document a pending document has not met.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnmetPair {
    /// The approved document, with what it shares with the pending one.
    pub related: Related,
    /// Where its approval stands.
    pub standing: StandingKind,
    /// What the pending document may write to meet it.
    pub of: UnmetOf,
}

/// What a pending document may write to meet an approved document by a link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnmetOf {
    /// The links, informs first, then depends, then replaces; each in the order of
    /// the names. None when the book declares no link to the book of the approved
    /// document, or each of them is full.
    pub ways: Vec<Way>,
}

/// A link a pending document may write to an approved document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Way {
    /// A link that informs or depends.
    Link {
        /// The link of the pending document's book.
        name: EntryName,
        /// What it means: informs or depends.
        means: Propagation,
    },
    /// A link that replaces: the pending document takes the approved one's place, and
    /// the approved one is then deprecated with the pending one as its successor.
    Replace {
        /// The link of the pending document's book.
        name: EntryName,
    },
}

/// An item of the field, read as a reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NamedItem {
    /// It names a document of the shelf (valid or not).
    Doc {
        /// The item, as written.
        written: NonBlank,
        /// The document.
        id: DocId,
    },
    /// It names no document.
    Miss(NameMiss),
}

/// An item of the field that names no document, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameMiss {
    /// The item, as written.
    pub written: NonBlank,
    /// Why it names no document.
    pub why: NamedMiss,
}

/// Why an item of the field names no document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NamedMiss {
    /// The reference is well formed and no document has it (or its book or the
    /// grammar of the key is not one the declaration has).
    NoDocument,
    /// Several documents have it.
    Ambiguous,
    /// The ledger knows it and no file holds it.
    NoFile,
    /// Files write the key and none carries an identity that can be read, or a side of
    /// a merge conflict shows it.
    Unreadable,
    /// It names the pending document itself.
    Itself,
    /// It is no key, `<book>:<key>` or identity: it cannot be read as a reference, or it
    /// is a short identity, which is not read.
    NotAReference,
}

impl NamedMiss {
    /// The word of the reason in an answer.
    pub fn word(self) -> &'static str {
        match self {
            Self::NoDocument => "no_document",
            Self::Ambiguous => "ambiguous",
            Self::NoFile => "no_file",
            Self::Unreadable => "unreadable",
            Self::Itself => "itself",
            Self::NotAReference => "not_a_reference",
        }
    }
}

/// How a pending document met an approved one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Met {
    /// By a link, of any meaning, that names it: the name of the link.
    Linked(EntryName),
    /// By its field, which names it.
    Named,
}

impl NamedItem {
    /// An item of the field of the pending document `p` read as a reference a person
    /// types (`Reference`, and `resolve`, the one reading of it): the document it names,
    /// or why it names none.
    ///
    /// | what the reading comes to | the item |
    /// |---|---|
    /// | a document, `p` itself | [`NamedMiss::Itself`] |
    /// | a document, any other (valid or not) | [`NamedItem::Doc`] |
    /// | no document, no book, a key the book's grammar refuses | [`NamedMiss::NoDocument`] |
    /// | several documents | [`NamedMiss::Ambiguous`] |
    /// | known by the ledger only | [`NamedMiss::NoFile`] |
    /// | files with no identity to read, or shown by a conflict | [`NamedMiss::Unreadable`] |
    /// | a short identity, or no reference | [`NamedMiss::NotAReference`] |
    pub fn read(shelf: &Shelf, ledger: &Ledger, p: &Doc, item: &NonBlank) -> Self {
        let miss = |why| {
            Self::Miss(NameMiss {
                written: item.clone(),
                why,
            })
        };
        let reference = match item.as_str().parse::<Reference>() {
            Ok(Reference::Short(_)) | Err(_) => return miss(NamedMiss::NotAReference),
            Ok(reference) => reference,
        };
        match resolve(shelf, ledger, &reference) {
            Resolution::Found(id) if id == p.id() => miss(NamedMiss::Itself),
            Resolution::Found(id) => Self::Doc {
                written: item.clone(),
                id,
            },
            Resolution::Missing
            | Resolution::UnknownBook(_)
            | Resolution::NotAKeyOf { .. }
            | Resolution::NotAKeyOfAnyBook => miss(NamedMiss::NoDocument),
            Resolution::Ambiguous(_) => miss(NamedMiss::Ambiguous),
            Resolution::LedgerOnly { .. } => miss(NamedMiss::NoFile),
            Resolution::Shown(_) | Resolution::NoIdentity(_) => miss(NamedMiss::Unreadable),
        }
    }
}

/// How the pending document `p` met the document `a`, or none when it has not: by the
/// first of its links (in the order of their names) that names `a`, whatever the link
/// means, or else by `items`, the items of its field read ([`NamedItem::read`]). A
/// link of `a` to `p` meets nothing: only `p` is asked.
pub fn met(p: &Doc, items: &[NamedItem], a: DocId) -> Option<Met> {
    let linked = p.links_named().into_iter().find_map(|(name, named)| {
        named
            .iter()
            .any(|n| matches!(n, LinkNamed::Doc(id) if *id == a))
            .then(|| name.clone())
    });
    if let Some(name) = linked {
        return Some(Met::Linked(name));
    }
    items
        .iter()
        .any(|item| matches!(item, NamedItem::Doc { id, .. } if *id == a))
        .then_some(Met::Named)
}

/// The related approved documents the pending documents have not met, as `[check]`
/// declares it (`shelf.schema().check_rules().unmet()`): none when nothing is declared,
/// and then nothing is computed. The one place the list of `check` is made (each
/// document's by [`Unmet::entry`]); the page of the module has its rules.
///
/// `standings` are those of the assessment of the same `shelf` and `ledger`.
pub(crate) fn of(
    shelf: &Shelf,
    ledger: &Ledger,
    standings: &BTreeMap<DocId, Standing>,
) -> Option<UnmetCheck> {
    let unmet = Unmet::declared(shelf)?;
    let mut pending: Vec<&Doc> = shelf
        .docs()
        .values()
        .filter(|doc| unmet.looks_at(standings, doc))
        .collect();
    let strength = unmet.strength();
    if pending.is_empty() {
        return Some(UnmetCheck {
            strength,
            entries: Vec::new(),
        });
    }
    pending.sort_by(|a, b| (a.key(), a.id()).cmp(&(b.key(), b.id())));
    let entries = pending
        .into_iter()
        .filter_map(|p| unmet.entry(ledger, standings, p.id()))
        .collect();
    Some(UnmetCheck { strength, entries })
}

/// The question of the related approved documents a pending document has not met, put
/// to one reading of the shelf: what `[check] unmet` declares, and the features of the
/// documents, made at the first list that needs them. The list of `check` ([`of`]) and
/// of an approval ([`Unmet::at_approval`]) are both made by `Unmet::list`, each after
/// its own question of which documents are asked.
pub(crate) struct Unmet<'s> {
    shelf: &'s Shelf,
    rule: &'s UnmetRule,
    corpus: OnceCell<Corpus<'s>>,
}

impl<'s> Unmet<'s> {
    /// The question `[check]` declares for `shelf`: none when it writes no `unmet`, and
    /// then nothing is computed.
    pub(crate) fn declared(shelf: &'s Shelf) -> Option<Self> {
        let rule = shelf.schema().check_rules().unmet()?;
        Some(Self {
            shelf,
            rule,
            corpus: OnceCell::new(),
        })
    }

    /// How strongly the list counts.
    pub(crate) fn strength(&self) -> FaultSeverity {
        self.rule.strength()
    }

    /// The field in which a document names the documents it read and found unrelated.
    pub(crate) fn field(&self) -> &EntryName {
        self.rule.field()
    }

    /// Whether the document `p` is looked at by `check`: it may take part
    /// ([`takes_part`](Self::takes_part)) and its standing is pending. The one place
    /// this is decided.
    ///
    /// `standings` are those of the assessment of the same `shelf` and ledger.
    pub(crate) fn looks_at(&self, standings: &BTreeMap<DocId, Standing>, p: &Doc) -> bool {
        self.takes_part(standings, p)
            && standings
                .get(&p.id())
                .is_some_and(|standing| standing.kind() == StandingKind::Pending)
    }

    /// Whether an approval of the document `p` is asked its list: it may take part
    /// ([`takes_part`](Self::takes_part)) and it was never approved
    /// ([`Ledger::was_approved`]: no approval of it that a revocation has not
    /// withdrawn), whatever its standing. The one place this is decided.
    ///
    /// A pending document was never approved, so every document `check` looks at
    /// ([`looks_at`](Self::looks_at)) is asked at its approval; so is a denied one that
    /// was never approved, which `check` does not look at. A document approved before
    /// is not asked again, whatever stands about it now: that approval was asked.
    pub(crate) fn asks_at_approval(
        &self,
        ledger: &Ledger,
        standings: &BTreeMap<DocId, Standing>,
        p: &Doc,
    ) -> bool {
        self.takes_part(standings, p) && !ledger.was_approved(p.id())
    }

    /// Whether the document `p` may take part at all: it is valid (a document of the
    /// shelf the standings know) and its book declares the field. The one place this
    /// is decided, for `check` and the approval alike.
    fn takes_part(&self, standings: &BTreeMap<DocId, Standing>, p: &Doc) -> bool {
        standings.contains_key(&p.id())
            && self
                .shelf
                .schema()
                .book(&p.key().book)
                .is_some_and(|book| book.fields().contains_key(self.rule.field()))
    }

    /// The list of the pending document `p` that `check` makes: none when it is not
    /// looked at ([`looks_at`](Self::looks_at)) or has nothing to say.
    pub(crate) fn entry(
        &self,
        ledger: &Ledger,
        standings: &BTreeMap<DocId, Standing>,
        p: DocId,
    ) -> Option<UnmetEntry> {
        let p = self.shelf.doc(p).filter(|p| self.looks_at(standings, p))?;
        self.list(ledger, standings, p)
    }

    /// The list of the document `p`: none when it has nothing to say. The one place the
    /// list of a document is made. It asks nothing of whether `p` is asked: each caller
    /// has decided that first, `check` with [`looks_at`](Self::looks_at) and the
    /// approval with [`asks_at_approval`](Self::asks_at_approval).
    fn list(
        &self,
        ledger: &Ledger,
        standings: &BTreeMap<DocId, Standing>,
        p: &Doc,
    ) -> Option<UnmetEntry> {
        let shelf = self.shelf;
        let corpus = self.corpus.get_or_init(|| Corpus::of(shelf));
        let query = corpus.query(p.id()).ok()?;
        let ranking = corpus.rank(standings, &query);
        let items: Vec<NamedItem> = match p.fields().get(self.rule.field()) {
            Some(FieldValue::TextList(items)) => items
                .iter()
                .map(|item| NamedItem::read(shelf, ledger, p, item))
                .collect(),
            _ => Vec::new(),
        };
        let unmet: Vec<UnmetPair> = ranking
            .related()
            .iter()
            .take(self.rule.candidates().get())
            .filter(|related| met(p, &items, related.id()).is_none())
            .filter_map(|related| {
                let a = shelf.doc(related.id())?;
                Some(UnmetPair {
                    related: related.clone(),
                    standing: standings.get(&a.id())?.kind(),
                    of: ways(shelf, p, a),
                })
            })
            .collect();
        let names_nothing: Vec<NameMiss> = items
            .into_iter()
            .filter_map(|item| match item {
                NamedItem::Miss(miss) => Some(miss),
                NamedItem::Doc { .. } => None,
            })
            .collect();
        (!unmet.is_empty() || !names_nothing.is_empty()).then_some(UnmetEntry {
            doc: p.id(),
            unmet,
            names_nothing,
        })
    }

    /// What an approval of the document `p` does with its list (the page of the module,
    /// "At approval"). The one place it is decided.
    pub(crate) fn at_approval(
        &self,
        ledger: &Ledger,
        standings: &BTreeMap<DocId, Standing>,
        p: DocId,
    ) -> AtApproval {
        let Some(entry) = self
            .shelf
            .doc(p)
            .filter(|p| self.asks_at_approval(ledger, standings, p))
            .and_then(|p| self.list(ledger, standings, p))
        else {
            return AtApproval::Silent;
        };
        let fails = entry.fails(self.strength());
        let keys: BTreeMap<DocId, DocKey> = std::iter::once(entry.doc)
            .chain(entry.unmet.iter().map(|pair| pair.related.id()))
            .filter_map(|id| Some((id, self.shelf.doc(id)?.key().clone())))
            .collect();
        let told = UnmetTold {
            field: self.field().clone(),
            entry,
            keys,
        };
        if fails {
            AtApproval::HeldBack(told)
        } else {
            AtApproval::Told(told)
        }
    }
}

/// The links `p` may still write to `a`: those its book declares to the book of `a`
/// that are not full, informs, then depends, then replaces, each in the order of the
/// names.
fn ways(shelf: &Shelf, p: &Doc, a: &Doc) -> UnmetOf {
    let Some(book) = shelf.schema().book(&p.key().book) else {
        return UnmetOf { ways: Vec::new() };
    };
    let of = |means: Propagation| {
        let mut names: Vec<&EntryName> = book
            .links()
            .iter()
            .filter(|(_, kind)| kind.target == a.key().book && kind.propagation == means)
            .filter(|(name, kind)| {
                let holds_one = kind.cardinality.bounds().1 == Some(1)
                    && p.links()
                        .get(*name)
                        .is_some_and(|link| !link.states().is_empty());
                !holds_one
            })
            .map(|(name, _)| name)
            .collect();
        names.sort();
        names.into_iter().cloned().collect::<Vec<_>>()
    };
    let informs = of(Propagation::Informs);
    let depends = of(Propagation::Depends);
    let replaces = of(Propagation::Replaces);
    let ways = informs
        .into_iter()
        .map(|name| Way::Link {
            name,
            means: Propagation::Informs,
        })
        .chain(depends.into_iter().map(|name| Way::Link {
            name,
            means: Propagation::Depends,
        }))
        .chain(replaces.into_iter().map(|name| Way::Replace { name }))
        .collect();
    UnmetOf { ways }
}
