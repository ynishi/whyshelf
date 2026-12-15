//! What an amendment comes to now: [`Amended::of`] reads, from the shelf and the ledger
//! as they are, which documents a declaration of an amendment
//! ([`Amendment`]) reaches, and how each was judged within it.
//! The record names only the changed documents; everything below is read again each
//! time, so a document linked after the declaration is a member, and one unlinked since
//! is not.
//!
//! ```text
//!   Amendment (record) ──► Amended::of(shelf, ledger, &Amendment)
//!                            │ walk(docs, shelf) (reach R1): reached, untold (Unwalked)
//!                            │ members: reached ∪ the subjects of decisions naming it,
//!                            │          ordered by order::upstream_first
//!                            └ per member: Member { id, role, judged }
//!   Role       = Named | Below | Left
//!   Judged     = Open | Within { decision, verdict }
//!   Verdict    = Approved(Since) | Deprecated | Retired
//!   Since      = Same | Edited | NotCompared | NoneBefore
//!   Membership = Member(&Member) | Outside | Untold(&Unwalked)      (Amended::member)
//!   Progress   = All | Open { count } | Untold { open }             (Amended::progress)
//! ```
//!
//! | rule | what | the one place |
//! |---|---|---|
//! | M1 | the members: the documents the walk down from the named reaches (R1 of [`reach`](super::reach)), named ones [`Role::Named`], the rest [`Role::Below`]; and the subjects of the decisions not revoked that name the amendment and that the walk does not reach, [`Role::Left`]; upstream first ([`upstream_first`]) | [`Amended::of`] |
//! | M2 | a member is judged within the amendment when the decision that stands about it now names the amendment; else it is open, whatever its freshness (approved again without the key, it is open and fresh) | [`Judged`], in [`Amended::of`] |
//! | M3 | what the text of a member approved within it came to since the decision that stood about it just before the amendment | [`Since::of`] |
//! | M4 | a document may be judged within the amendment when the walk reaches it; when it does not and the walk could not follow everything, that cannot be told | [`Amended::member`] |
//! | M5 | whether every member the walk reaches is judged within it | [`Amended::progress`] |
//!
//! Freshness is not read here: the amendment settles nothing by itself, and each
//! judgement within it is an ordinary decision.

use std::collections::BTreeSet;

use crate::domain::id::DocId;

use super::build::Shelf;
use super::ledger::{Amendment, Before, Decision, DeclaredNow, JudgementId, Ledger, NotStanding};
use super::order::upstream_first;
use super::reach::{Unwalked, walk};

/// What an amendment comes to now: its members, each with how it was judged within it,
/// and what the walk down from the named documents could not follow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Amended {
    amendment: Amendment,
    members: Vec<Member>,
    untold: Option<Unwalked>,
}

/// One member of an amendment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    /// The document.
    pub id: DocId,
    /// How it is a member.
    pub role: Role,
    /// How it was judged within the amendment.
    pub judged: Judged,
}

/// How a document is a member of an amendment (rule M1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// The amendment names it: one of the changed documents.
    Named,
    /// It depends on a named one, through `Depends` links, directly or not.
    Below,
    /// A decision names the amendment, and the walk no longer reaches its subject.
    Left,
}

/// How a member was judged within an amendment (rule M2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Judged {
    /// The decision that stands about it now, if any, names no amendment, or another.
    Open,
    /// The decision that stands about it now names the amendment.
    Within {
        /// That decision.
        decision: JudgementId,
        /// What it decided.
        verdict: Verdict,
    },
}

/// What a decision within an amendment decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Approved, with what its text came to since before the amendment.
    Approved(Since),
    /// Deprecated: to be replaced.
    Deprecated,
    /// Retired: no longer kept.
    Retired,
}

/// What the text of a document approved within an amendment came to since the decision
/// that stood about it just before the amendment (rule M3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Since {
    /// The hash approved is the hash seen before.
    Same,
    /// The hash approved is another than the hash seen before.
    Edited,
    /// The two hashes cannot be compared: made under different versions of a
    /// document's interpretation, or nothing valid was seen before.
    NotCompared,
    /// No decision stood about it before the amendment.
    NoneBefore,
}

impl Since {
    /// What the text approved by `approval` came to since `before`, the decision that
    /// stood about the document just before the amendment:
    ///
    /// - none before: [`Since::NoneBefore`];
    /// - an approval before: its hash is compared with the approval's when both were
    ///   made under the same version of a document's interpretation, else
    ///   [`Since::NotCompared`];
    /// - a denial, a deprecation, or a retirement that saw a valid document: their hash
    ///   keeps no version of the interpretation, so it is read as made under the first,
    ///   and compared only when the approval was made under the first, else
    ///   [`Since::NotCompared`];
    /// - a retirement that saw no valid document: [`Since::NotCompared`].
    ///
    /// `approval` that is no approval has nothing to compare: [`Since::NotCompared`].
    pub fn of(approval: &Decision, before: Option<&Decision>) -> Self {
        let Some((seen, interpretation)) = approval.approved_text() else {
            return Self::NotCompared;
        };
        let Some(before) = before else {
            return Self::NoneBefore;
        };
        let Some((was, under)) = before.seen_text() else {
            return Self::NotCompared;
        };
        if under != interpretation {
            Self::NotCompared
        } else if was == seen {
            Self::Same
        } else {
            Self::Edited
        }
    }
}

/// Whether a document may be judged within an amendment (rule M4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Membership<'a> {
    /// The walk reaches it: named, or below a named one.
    Member(&'a Member),
    /// The walk does not reach it, and followed everything.
    Outside,
    /// The walk does not reach it, and could not follow everything: it may be below a
    /// named document unseen.
    Untold(&'a Unwalked),
}

/// Whether every member of an amendment the walk reaches is judged within it (rule M5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    /// Every member reached is judged within it, and the walk followed everything.
    All,
    /// This many members reached are open; the walk followed everything.
    Open {
        /// The members reached that are open; at least one.
        count: usize,
    },
    /// The walk could not follow everything, so there may be members unseen; this many
    /// of those reached are open.
    Untold {
        /// The members reached that are open.
        open: usize,
    },
}

impl Amended {
    /// What `amendment` comes to in `shelf` and `ledger` (rules M1 and M2): the members,
    /// upstream first, each with its role and how it was judged within it.
    pub fn of(shelf: &Shelf, ledger: &Ledger, amendment: &Amendment) -> Self {
        let walked = walk(amendment.docs(), shelf);
        let reached = walked.reached();
        let names = |decision: &Decision| decision.amendment() == Some(amendment.id());
        let left: BTreeSet<DocId> = ledger
            .subjects()
            .iter()
            .copied()
            .filter(|id| !reached.contains(id))
            .filter(|id| ledger.decisions_of(*id, Before::Now).any(names))
            .collect();
        let among: BTreeSet<DocId> = reached.union(&left).copied().collect();
        let members = upstream_first(shelf, ledger, &among)
            .into_iter()
            .map(|id| {
                let role = if amendment.docs().contains(&id) {
                    Role::Named
                } else if reached.contains(&id) {
                    Role::Below
                } else {
                    Role::Left
                };
                Member {
                    id,
                    role,
                    judged: judged(ledger, amendment, id),
                }
            })
            .collect();
        Self {
            amendment: amendment.clone(),
            members,
            untold: walked.untold().copied(),
        }
    }

    /// The declaration.
    pub fn amendment(&self) -> &Amendment {
        &self.amendment
    }

    /// The members, upstream first.
    pub fn members(&self) -> &[Member] {
        &self.members
    }

    /// What the walk down from the named documents could not follow, when anything:
    /// there may be members unseen.
    pub fn untold(&self) -> Option<&Unwalked> {
        self.untold.as_ref()
    }

    /// Whether `doc` may be judged within the amendment (rule M4): a member the walk
    /// reaches ([`Role::Named`] or [`Role::Below`]) is; one it does not reach (a
    /// [`Role::Left`] member included) is outside, or untold when the walk could not
    /// follow everything.
    pub fn member(&self, doc: DocId) -> Membership<'_> {
        let reached = self
            .members
            .iter()
            .find(|member| member.id == doc && member.role != Role::Left);
        match (reached, &self.untold) {
            (Some(member), _) => Membership::Member(member),
            (None, Some(untold)) => Membership::Untold(untold),
            (None, None) => Membership::Outside,
        }
    }

    /// Whether every member the walk reaches is judged within the amendment (rule M5):
    /// untold when the walk could not follow everything (its count of open members
    /// beside), else all, or the count of those open.
    pub fn progress(&self) -> Progress {
        let open = self
            .members
            .iter()
            .filter(|member| member.role != Role::Left && member.judged == Judged::Open)
            .count();
        match (self.untold, open) {
            (Some(_), open) => Progress::Untold { open },
            (None, 0) => Progress::All,
            (None, count) => Progress::Open { count },
        }
    }
}

/// How `id` was judged within `amendment` (rule M2): within it when the decision that
/// stands about it now names it.
fn judged(ledger: &Ledger, amendment: &Amendment, id: DocId) -> Judged {
    let Some(standing) = ledger.standing(id, Before::Now) else {
        return Judged::Open;
    };
    if standing.amendment() != Some(amendment.id()) {
        return Judged::Open;
    }
    // What the decision that stands is, read once by the ledger's view of it.
    let verdict = match ledger.declared(id) {
        DeclaredNow::Approved(_) => {
            let before = ledger.standing(id, Before::Record(amendment.order()));
            Verdict::Approved(Since::of(standing, before))
        }
        DeclaredNow::Against {
            status: NotStanding::Deprecated,
            ..
        } => Verdict::Deprecated,
        DeclaredNow::Against {
            status: NotStanding::Retired,
            ..
        } => Verdict::Retired,
        // A denial names no amendment; and a decision stands, so it is not pending.
        DeclaredNow::Against {
            status: NotStanding::Denied,
            ..
        }
        | DeclaredNow::Pending => return Judged::Open,
    };
    Judged::Within {
        decision: standing.id(),
        verdict,
    }
}
