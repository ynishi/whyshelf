//! The kinds of finding that read the shape of the links: `LeftBehind`, `DeepChain`,
//! `Wide` and `OldTop`. What each is, and the order and the ranks, are on the page of
//! the parent module ("The shape of the links"); this module only computes them.
//!
//! ```text
//!   Shelf ── Dependants::of ──┬─ direct, reached ──► dependants, below
//!                             └─ stands_on ── graph::components ──► depth (per component)
//!   Ledger ── Readers::earliest ───────────────────► approved (per document)
//!                                       │
//!      left_behind  deep_chain  wide  old_top  ◄────┘   each: entries with an order key,
//!                                                        sorted, equal keys sharing a rank
//! ```
//!
//! The links are read once, the components once, the approvals once for each document.
//! No order here uses a key, a book, a file or an identity: those order the entries
//! inside a tie, for presentation only.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroUsize;

use crate::domain::id::DocId;
use crate::domain::nonempty::NonEmptySet;
use crate::domain::shelf::build::Shelf;
use crate::domain::shelf::doc::DocKey;
use crate::domain::shelf::graph;
use crate::domain::shelf::ledger::{Before, JudgedAt, Ledger};
use crate::domain::shelf::reach::Dependants;

use super::Finding;

/// The kinds of the shape of the links, in the order of the page: those of
/// `LeftBehind`, then of `DeepChain`, `Wide` and `OldTop`.
pub(super) fn shape(shelf: &Shelf, ledger: &Ledger) -> Vec<Finding> {
    let shape = Shape::of(shelf, ledger);
    let mut out = shape.left_behind();
    out.extend(shape.deep_chain());
    out.extend(shape.wide());
    out.extend(shape.old_top());
    out
}

/// A document with documents that stand on it: how many name it directly, and which
/// are below it.
struct Under {
    /// How many documents name it directly.
    dependants: usize,
    /// The documents below it, itself left out.
    below: BTreeSet<DocId>,
}

/// What the four kinds read, made once.
struct Shape<'a> {
    shelf: &'a Shelf,
    dependants: Dependants,
    /// The strongly connected components of the links, a component after every
    /// component its members stand on.
    components: Vec<Vec<DocId>>,
    /// The place in `components` of each document that is in a link.
    component_of: BTreeMap<DocId, usize>,
    /// The depth of each component: the links of the longest chain down from it.
    depth: Vec<usize>,
    /// The earliest approval of the content that stands, of each document that has one.
    approved: BTreeMap<DocId, JudgedAt>,
    /// Each valid document that has dependants.
    under: BTreeMap<DocId, Under>,
}

impl<'a> Shape<'a> {
    fn of(shelf: &'a Shelf, ledger: &Ledger) -> Self {
        let dependants = Dependants::of(shelf);
        let components = graph::components(dependants.stands_on());
        let component_of: BTreeMap<DocId, usize> = components
            .iter()
            .enumerate()
            .flat_map(|(i, members)| members.iter().map(move |id| (*id, i)))
            .collect();
        // A component's dependants are in components after it, so the last is
        // measured first.
        let mut depth = vec![0usize; components.len()];
        for (i, members) in components.iter().enumerate().rev() {
            let deepest = members
                .iter()
                .flat_map(|member| dependants.direct(*member))
                .filter_map(|dependant| component_of.get(&dependant).copied())
                .filter(|other| *other != i)
                .map(|other| depth[other] + 1)
                .max()
                .unwrap_or(0);
            depth[i] = deepest;
        }
        let approved = shelf
            .docs()
            .keys()
            .filter_map(|id| {
                let readers = ledger.readers(*id, Before::Now);
                readers.earliest().map(|view| (*id, view.at()))
            })
            .collect();
        let mut under = BTreeMap::new();
        for id in shelf.docs().keys() {
            let direct = dependants.direct(*id);
            if direct.is_empty() {
                continue;
            }
            let mut below = dependants.reached(&NonEmptySet::new(*id, []));
            below.remove(id);
            under.insert(
                *id,
                Under {
                    dependants: direct.len(),
                    below,
                },
            );
        }
        Self {
            shelf,
            dependants,
            components,
            component_of,
            depth,
            approved,
            under,
        }
    }

    /// How a document is placed among the entries of a tie: by key, then identity.
    fn present(&self, id: DocId) -> (Option<&'a DocKey>, DocId) {
        (self.shelf.docs().get(&id).map(|doc| doc.key()), id)
    }

    /// The depth of a document: that of its component, none for a document in no link.
    fn depth_of(&self, id: DocId) -> usize {
        self.component_of
            .get(&id)
            .map_or(0, |component| self.depth[*component])
    }

    /// The earliest approval of the content of `id` that stands, as an order key puts
    /// it: the earliest first, none last.
    fn approved_none_last(&self, id: DocId) -> (bool, Option<JudgedAt>) {
        let approved = self.approved.get(&id).copied();
        (approved.is_none(), approved)
    }

    fn left_behind(&self) -> Vec<Finding> {
        let mut entries = Vec::new();
        for (id, under) in &self.under {
            let Some(base) = self.approved.get(id) else {
                continue;
            };
            let after = under
                .below
                .iter()
                .filter(|other| self.approved.get(*other).is_some_and(|at| at > base))
                .count();
            if after == 0 {
                continue;
            }
            let below = under.below.len();
            entries.push((
                (Reverse(after), Reverse(below), *base),
                self.present(*id),
                (*id, after, below),
            ));
        }
        ranked(entries)
            .into_iter()
            .map(|(rank, (doc, after, below))| Finding::LeftBehind {
                doc,
                after,
                below,
                rank,
            })
            .collect()
    }

    fn deep_chain(&self) -> Vec<Finding> {
        let mut entries = Vec::new();
        for (i, members) in self.components.iter().enumerate() {
            let depth = self.depth[i];
            if depth == 0 || !self.is_top(i) {
                continue;
            }
            // The top names the chain, the first member by key then identity; the order
            // reads the earliest approval of any member, so that which member names a
            // cycle never moves its place.
            let Some(top) = members.iter().copied().min_by_key(|id| self.present(*id)) else {
                continue;
            };
            let earliest = members
                .iter()
                .filter_map(|member| self.approved.get(member).copied())
                .min();
            entries.push((
                (Reverse(depth), (earliest.is_none(), earliest)),
                self.present(top),
                (top, depth, self.bottom(top)),
            ));
        }
        ranked(entries)
            .into_iter()
            .map(|(rank, (top, depth, bottom))| Finding::DeepChain {
                top,
                depth,
                bottom,
                rank,
            })
            .collect()
    }

    /// Whether no member of the component `i` stands on a document outside it.
    fn is_top(&self, i: usize) -> bool {
        self.components[i].iter().all(|member| {
            self.dependants
                .stands_on()
                .get(member)
                .into_iter()
                .flatten()
                .all(|on| self.component_of.get(on) == Some(&i))
        })
    }

    /// The end of a longest chain down from `top`: from the component, at each step the
    /// dependant in a component one level less deep, the first by key then identity.
    fn bottom(&self, top: DocId) -> DocId {
        let mut current = top;
        loop {
            let Some(i) = self.component_of.get(&current).copied() else {
                return current;
            };
            let depth = self.depth[i];
            let next = self.components[i]
                .iter()
                .flat_map(|member| self.dependants.direct(*member))
                .filter(|dependant| {
                    self.component_of
                        .get(dependant)
                        .is_some_and(|other| *other != i && self.depth[*other] + 1 == depth)
                })
                .min_by_key(|dependant| self.present(*dependant));
            match next {
                Some(dependant) if depth > 0 => current = dependant,
                _ => return current,
            }
        }
    }

    fn wide(&self) -> Vec<Finding> {
        let mut entries = Vec::new();
        for (id, under) in &self.under {
            let below = under.below.len();
            entries.push((
                (
                    Reverse(under.dependants),
                    Reverse(below),
                    self.approved_none_last(*id),
                ),
                self.present(*id),
                (*id, under.dependants, below),
            ));
        }
        ranked(entries)
            .into_iter()
            .map(|(rank, (doc, dependants, below))| Finding::Wide {
                doc,
                dependants,
                below,
                rank,
            })
            .collect()
    }

    fn old_top(&self) -> Vec<Finding> {
        // The documents of the kind: approved, with documents below.
        let candidates: Vec<(DocId, usize, usize, JudgedAt)> = self
            .under
            .iter()
            .filter_map(|(id, under)| {
                self.approved
                    .get(id)
                    .map(|at| (*id, self.depth_of(*id), under.below.len(), *at))
            })
            .collect();
        let deepest = places(&candidates.iter().map(|c| Reverse(c.1)).collect::<Vec<_>>());
        let widest = places(&candidates.iter().map(|c| Reverse(c.2)).collect::<Vec<_>>());
        let oldest = places(&candidates.iter().map(|c| c.3).collect::<Vec<_>>());
        let places_of = deepest.into_iter().zip(widest).zip(oldest);
        let mut entries = Vec::new();
        for (candidate, ((deep, wide), old)) in candidates.iter().zip(places_of) {
            let (id, depth, below, approved) = *candidate;
            let within = deep.max(wide).max(old);
            entries.push((
                (within, approved),
                self.present(id),
                (id, within.get(), depth, below),
            ));
        }
        ranked(entries)
            .into_iter()
            .map(|(rank, (doc, within, depth, below))| Finding::OldTop {
                doc,
                within,
                depth,
                below,
                rank,
            })
            .collect()
    }
}

/// The entries in the order of their keys `K`, with the competition rank of each
/// (equal keys share a rank, the next takes the place after them: 1, 2, 2, 4). Inside a
/// tie they are in the order of `P`, which only presents them: it is no part of the
/// order and never makes two entries differ in rank.
fn ranked<K: Ord, P: Ord, T>(mut entries: Vec<(K, P, T)>) -> Vec<(NonZeroUsize, T)> {
    entries.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let ranks = competition(entries.iter().map(|entry| &entry.0));
    entries
        .into_iter()
        .zip(ranks)
        .map(|((_, _, item), rank)| (rank, item))
        .collect()
}

/// The competition rank of each of `keys`, which are in order: equal keys share the
/// rank of the first of them.
fn competition<'k, K: PartialEq + 'k>(keys: impl IntoIterator<Item = &'k K>) -> Vec<NonZeroUsize> {
    let mut ranks: Vec<NonZeroUsize> = Vec::new();
    let mut previous: Option<&K> = None;
    for (position, key) in keys.into_iter().enumerate() {
        let rank = match (previous, ranks.last()) {
            (Some(before), Some(rank)) if before == key => *rank,
            _ => NonZeroUsize::MIN.saturating_add(position),
        };
        ranks.push(rank);
        previous = Some(key);
    }
    ranks
}

/// The place of each of `keys` among them, as `keys` are in order: the competition
/// rank of the key, in the order the keys were given.
fn places<K: Ord>(keys: &[K]) -> Vec<NonZeroUsize> {
    let mut order: Vec<usize> = (0..keys.len()).collect();
    order.sort_by(|a, b| keys[*a].cmp(&keys[*b]));
    let ranks = competition(order.iter().map(|i| &keys[*i]));
    let mut placed = vec![NonZeroUsize::MIN; keys.len()];
    for (i, rank) in order.into_iter().zip(ranks) {
        placed[i] = rank;
    }
    placed
}

#[cfg(test)]
mod tests;
