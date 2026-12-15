//! Who may decide about the documents of a book: the groups of names a project
//! declares ([`Group`]), and, for a book and for the records of no book, which groups
//! may write each kind of judgement ([`DecideRule`]), read together as the project's
//! [`Authority`]. Whether one record is admitted is the ledger's question, asked of
//! [`Authority::permission`], the one place a rule is read.
//!
//! ```toml
//! [[group]]
//! name = "maintainers"
//! members = ["ana", "bo"]
//!
//! [[group]]
//! name = "agents"
//! members = ["coder", { name = "old-coder", until = "2026-12-01" }]
//!
//! [decide]                        # the records of no book, and of a book that cannot be told
//! default = ["maintainers"]
//! approvals = 2                   # at least the most a book asks for
//!
//! [[book]]
//! name = "requirement"
//! # ...
//! [book.decide]
//! approve = ["maintainers"]       # who may approve the documents of the book (and declare
//!                                 # the same meaning of one, as `same` is not named)
//! approvals = 2                   # different names that approve the same content
//! default = ["maintainers", "agents"]   # the kinds the rule does not name
//! since = "2026-12-01"            # the records made from then on; RFC 3339 also
//! ```
//!
//! # No authentication
//!
//! The rule is about the name a record writes, as it is declared: the `actor` of a
//! record is taken as written, like a Git author ([`Actor`]), and so is its time. One
//! person who writes another name, or another time, is read as that name at that time.
//! A rule is an arrangement among contributors who mean to keep it, checked against the
//! ledger; it does not stop someone who means to break it, and it is no proof that the
//! person named made the record.
//!
//! # The rules
//!
//! - A group has a name, used once, and one or more members, each an exact name of an
//!   actor (no pattern: a name is a member, or is not). A member may have a `from` and
//!   an `until`: it is in the group for the records made at or after `from` and before
//!   `until`, and `from` is before `until`. A member that leaves is kept with an
//!   `until`, not removed: removing it reads every record it made again under the
//!   rule.
//! - A rule names, for each kind of judgement ([`DecideKind`]), the groups whose
//!   members may write it, and a `default` for the kinds it does not name. Every group
//!   it names is declared. `same`, `reinterpret` and `amend` not named take the groups
//!   of `approve`, then the default, since each is a declaration about approvals that
//!   judges no content.
//! - A book with no rule is unruled: any name may write any record about its
//!   documents, as before rules existed. A kind a rule neither names nor covers with a
//!   default is open: any name may write it.
//! - A rule with `since` reads only the records made at or after it; those made before
//!   are unruled. Moving `since` later admits again what an earlier rule refused.
//! - When any book declares a rule, `[decide]` is declared too: it rules the records
//!   of no book (a declaration of a move, of the same meaning of an artifact) and those
//!   whose book cannot be told, so that no record escapes every rule.
//! - A rule may ask for `approvals`, from 1 (the default) to [`Approvals::MOST`]: an
//!   approval of a document it reads settles only once that many different names
//!   approve the same content, and a declaration that an edit keeps the meaning counts
//!   once that many different names declare it ([`Authority::approvals`] says how many
//!   a record needs; whether they are there is the ledger's,
//!   [`StandingApproval::quorum`](crate::domain::shelf::ledger::StandingApproval::quorum)).
//!   The names
//!   that may approve under it (the members of the groups of `approve`, else of the
//!   default, whatever their times), and those that may declare the same meaning (of
//!   `same`, else as `approve`), are at least that many: a time when fewer of them
//!   are members is no problem of the declaration, and an approval made then waits. The
//!   `approvals` of `[decide]` are at least the most a book asks for, since a
//!   declaration of the same meaning of an artifact keeps the approvals of every book
//!   that pins it: one name could otherwise keep an approval of a book fresh that asks
//!   for two. For the same reason `[decide]` reads every record a book that asks for
//!   more than one name reads: its `since`, when it has one, is not later than any
//!   such book's, and such a book with no `since` leaves `[decide]` none, as a
//!   declaration made before `[decide]`'s `since` would be read by no rule and need
//!   one name. A book that asks for one name puts no bound on it. A second name is a name declared, as
//!   every name is: one person who writes two names is two names.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::domain::actor::Actor;
use crate::domain::nonempty::{NonEmptySet, NonEmptyVec};

use super::{BookName, GroupName, NamePlace, SchemaProblem};

/// How many different names a rule asks to approve the same content, or to declare
/// the same meaning of one edit, before it counts: from one, the default, to
/// [`Approvals::MOST`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Approvals(u8);

impl Approvals {
    /// One name, as before rules could ask for more: what a record no rule reads
    /// needs.
    pub const ONE: Self = Self(1);

    /// The most a rule may ask for. A rule asking more names than a team gives is
    /// more likely a slip than an intent, and one that cannot be met keeps every
    /// approval of its book waiting.
    pub const MOST: u8 = 10;

    /// The number a declaration writes, when it is from one to [`Approvals::MOST`].
    pub fn new(written: i64) -> Option<Self> {
        u8::try_from(written)
            .ok()
            .filter(|n| (1..=Self::MOST).contains(n))
            .map(Self)
    }

    /// How many names.
    pub fn count(self) -> usize {
        usize::from(self.0)
    }
}

impl Default for Approvals {
    fn default() -> Self {
        Self::ONE
    }
}

impl fmt::Display for Approvals {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// A moment a rule names (`since`, a member's `from` and `until`), in unix
/// milliseconds, as an adapter read it from what the declaration writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RuleTime(i64);

impl RuleTime {
    /// The moment `millis` milliseconds after the unix epoch.
    pub fn from_millis(millis: i64) -> Self {
        Self(millis)
    }

    /// The milliseconds after the unix epoch.
    pub fn millis(self) -> i64 {
        self.0
    }
}

impl fmt::Display for RuleTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unix ms {}", self.0)
    }
}

/// The kind of judgement a record is, as a rule names it: one per kind of record and
/// verb of a decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DecideKind {
    /// An approval.
    Approve,
    /// A denial.
    Deny,
    /// A deprecation.
    Deprecate,
    /// A retirement.
    Retire,
    /// A revocation, of one record it names.
    Revoke,
    /// A declaration that an edit keeps the meaning.
    Same,
    /// An exemption from a covering link, a record a release before 0.6.0 wrote: read
    /// for the records of the ledger, which have no effect. No command writes one.
    Exempt,
    /// A declaration that an artifact moved.
    Moved,
    /// A declaration that the hashes of an approval's pins hold under a later version
    /// of the interpretation.
    Reinterpret,
    /// A declaration of an amendment of approved documents, which the judgements of the
    /// documents it reaches name.
    Amend,
}

impl DecideKind {
    /// Every kind, in the order a declaration lists them.
    pub const ALL: [Self; 10] = [
        Self::Approve,
        Self::Deny,
        Self::Deprecate,
        Self::Retire,
        Self::Revoke,
        Self::Same,
        Self::Exempt,
        Self::Moved,
        Self::Reinterpret,
        Self::Amend,
    ];

    /// The word a declaration writes for it, the key of the rule.
    pub fn word(self) -> &'static str {
        match self {
            Self::Approve => "approve",
            Self::Deny => "deny",
            Self::Deprecate => "deprecate",
            Self::Retire => "retire",
            Self::Revoke => "revoke",
            Self::Same => "same",
            Self::Exempt => "exempt",
            Self::Moved => "moved",
            Self::Reinterpret => "reinterpret",
            Self::Amend => "amend",
        }
    }

    /// What a record of the kind does, said after "may not": `approve`, `declare a
    /// same meaning`, `declare a move`, ...
    pub fn deed(self) -> &'static str {
        match self {
            Self::Approve => "approve",
            Self::Deny => "deny",
            Self::Deprecate => "deprecate",
            Self::Retire => "retire",
            Self::Revoke => "revoke",
            Self::Same => "declare a same meaning",
            Self::Exempt => "exempt",
            Self::Moved => "declare a move",
            Self::Reinterpret => "declare a reinterpretation",
            Self::Amend => "declare an amendment",
        }
    }
}

impl fmt::Display for DecideKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.word())
    }
}

/// A member of a group: an exact name, in the group from `from` (when given) until
/// `until` (when given).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    name: Actor,
    from: Option<RuleTime>,
    until: Option<RuleTime>,
}

impl Member {
    /// The name.
    pub fn name(&self) -> &Actor {
        &self.name
    }

    /// From when it is in the group, if not always.
    pub fn from(&self) -> Option<RuleTime> {
        self.from
    }

    /// Until when it is in the group, if not always.
    pub fn until(&self) -> Option<RuleTime> {
        self.until
    }

    /// Whether `actor` is this member for a record made at `at`.
    fn holds(&self, actor: &Actor, at: RuleTime) -> bool {
        self.name == *actor
            && self.from.is_none_or(|from| from <= at)
            && self.until.is_none_or(|until| at < until)
    }
}

/// A group of names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    name: GroupName,
    members: NonEmptyVec<Member>,
}

impl Group {
    /// The name.
    pub fn name(&self) -> &GroupName {
        &self.name
    }

    /// The members, in the order written.
    pub fn members(&self) -> &NonEmptyVec<Member> {
        &self.members
    }
}

/// Which groups may write each kind of judgement, for one book or for the records of
/// no book.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DecideRule {
    kinds: BTreeMap<DecideKind, NonEmptySet<GroupName>>,
    default: Option<NonEmptySet<GroupName>>,
    since: Option<RuleTime>,
    approvals: Approvals,
}

impl DecideRule {
    /// How many different names an approval of the same content, or a declaration of
    /// the same meaning, needs under the rule.
    pub fn approvals(&self) -> Approvals {
        self.approvals
    }

    /// The groups named for one kind.
    pub fn named(&self, kind: DecideKind) -> Option<&NonEmptySet<GroupName>> {
        self.kinds.get(&kind)
    }

    /// The groups of the kinds not named.
    pub fn default_groups(&self) -> Option<&NonEmptySet<GroupName>> {
        self.default.as_ref()
    }

    /// From when the rule reads records, if not always.
    pub fn since(&self) -> Option<RuleTime> {
        self.since
    }

    /// The groups whose members may write `kind`: those named for it; for `same`,
    /// `reinterpret` and `amend` not named (declarations that judge no content), those
    /// of `approve`; else the default. None is open.
    fn groups_of(&self, kind: DecideKind) -> Option<&NonEmptySet<GroupName>> {
        self.kinds
            .get(&kind)
            .or_else(|| match kind {
                DecideKind::Same | DecideKind::Reinterpret | DecideKind::Amend => {
                    self.kinds.get(&DecideKind::Approve)
                }
                _ => None,
            })
            .or(self.default.as_ref())
    }
}

/// What the rules say of a record ([`Authority::permission`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Permission {
    /// No rule reads it: the book has none, or the record was made before its
    /// `since`.
    Unruled,
    /// A rule reads it and names no group for its kind, nor a default: any name may.
    Open,
    /// A member of a group the rule names for its kind wrote it.
    Admitted,
    /// No member of the groups the rule names for its kind wrote it.
    Refused {
        /// The groups whose members may.
        groups: NonEmptySet<GroupName>,
        /// From when the rule reads records, if not always.
        since: Option<RuleTime>,
    },
}

/// Who may decide, for the whole project: the groups, the rule of each book that
/// declares one, and the rule of the records of no book (`[decide]`). A project that
/// declares none is unruled throughout.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Authority {
    groups: BTreeMap<GroupName, Group>,
    books: BTreeMap<BookName, DecideRule>,
    shelf: Option<DecideRule>,
}

impl Authority {
    /// Whether no rule is declared at all: every record is unruled.
    pub fn is_unruled(&self) -> bool {
        self.books.is_empty() && self.shelf.is_none()
    }

    /// The groups, by name.
    pub fn groups(&self) -> &BTreeMap<GroupName, Group> {
        &self.groups
    }

    /// The rule of `book`, or of the records of no book when `book` is none.
    pub fn rule_of(&self, book: Option<&BookName>) -> Option<&DecideRule> {
        match book {
            Some(book) => self.books.get(book),
            None => self.shelf.as_ref(),
        }
    }

    /// What the rule of `book` (of the records of no book, when none) says of a
    /// record of `kind` written by `actor` at `at`: the one place a rule is read for
    /// who may write a record (the rules are on the module page).
    pub fn permission(
        &self,
        book: Option<&BookName>,
        kind: DecideKind,
        actor: &Actor,
        at: RuleTime,
    ) -> Permission {
        let Some(rule) = self.reading(book, at) else {
            return Permission::Unruled;
        };
        let Some(groups) = rule.groups_of(kind) else {
            return Permission::Open;
        };
        let member = groups.iter().any(|name| {
            self.groups
                .get(name)
                .is_some_and(|group| group.members.iter().any(|m| m.holds(actor, at)))
        });
        if member {
            Permission::Admitted
        } else {
            Permission::Refused {
                groups: groups.clone(),
                since: rule.since,
            }
        }
    }

    /// How many different names a record of `book` (of no book, when none) made at
    /// `at` needs to count: the `approvals` of the rule that reads it, admitted or
    /// open; one when none does (an unruled book, a record made before `since`).
    pub fn approvals(&self, book: Option<&BookName>, at: RuleTime) -> Approvals {
        self.reading(book, at)
            .map_or(Approvals::ONE, |rule| rule.approvals)
    }

    /// The rule that reads a record of `book` made at `at`: none when the book has
    /// none, or the record was made before its `since`.
    fn reading(&self, book: Option<&BookName>, at: RuleTime) -> Option<&DecideRule> {
        self.rule_of(book)
            .filter(|rule| rule.since.is_none_or(|since| since <= at))
    }
}

/// Where a rule of who may decide is declared, for a problem to say so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RulePlace {
    /// `[decide]`, the rule of the records of no book.
    Shelf,
    /// `[book.decide]` of the book, as written.
    Book(String),
}

impl fmt::Display for RulePlace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Shelf => f.write_str("`[decide]`"),
            Self::Book(book) => write!(f, "book `{book}`: `[book.decide]`"),
        }
    }
}

/// Who may decide, as an adapter read it: nothing checked but the shape (the kinds
/// are the keys a rule may write, and the times are read).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DecideDecl {
    /// The groups, in the order written.
    pub groups: Vec<GroupDecl>,
    /// `[decide]`, when written.
    pub shelf: Option<RuleDecl>,
    /// `[book.decide]` of each book that writes one.
    pub books: Vec<BookRuleDecl>,
}

/// A group as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupDecl {
    /// The name.
    pub name: String,
    /// The members.
    pub members: Vec<MemberDecl>,
}

/// A member as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberDecl {
    /// The name.
    pub name: String,
    /// `from`, when written.
    pub from: Option<RuleTime>,
    /// `until`, when written.
    pub until: Option<RuleTime>,
}

/// A rule as written.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuleDecl {
    /// The groups named for each kind it writes.
    pub kinds: Vec<(DecideKind, Vec<String>)>,
    /// The groups of the kinds it does not name, when written.
    pub default: Option<Vec<String>>,
    /// `since`, when written.
    pub since: Option<RuleTime>,
    /// `approvals`, the number as written, when written.
    pub approvals: Option<i64>,
}

/// The rule of one book, with the book's name as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookRuleDecl {
    /// The book.
    pub book: String,
    /// Its rule.
    pub rule: RuleDecl,
}

/// The authority `decl` declares, every problem of it pushed to `problems`: a group
/// whose name breaks the grammar or is used twice, that has no member, a member that
/// is no name of an actor or whose `from` is not before its `until`, a rule that
/// names a group not declared or a list of no group, a rule of a book `books` does
/// not hold (the names of the books as written) or of one book twice, rules of
/// books with no `[decide]`, an `approvals` out of its range or above the names that
/// may approve, and a `[decide]` that asks fewer than a book or reads fewer records
/// (a later `since`). What is wrong is left out of what is returned, which is used
/// only when nothing is.
pub(super) fn read_authority(
    decl: DecideDecl,
    books: &BTreeSet<String>,
    problems: &mut Vec<SchemaProblem>,
) -> Authority {
    let mut groups = BTreeMap::new();
    // Every group as written, read or not: one with problems of its own is declared,
    // so a second of its name is a duplicate and a rule naming it names no unknown.
    let mut written = BTreeSet::new();
    for group in decl.groups {
        let first = written.insert(group.name.clone());
        if let Some(group) = read_group(group, problems) {
            if first {
                groups.insert(group.name.clone(), group);
            } else {
                problems.push(SchemaProblem::DuplicateGroup {
                    name: group.name.clone(),
                });
            }
        }
    }
    let declared = Groups {
        read: &groups,
        written: &written,
    };
    let mut rules = BTreeMap::new();
    let ruled_books = !decl.books.is_empty();
    for BookRuleDecl { book, rule } in decl.books {
        let place = RulePlace::Book(book.clone());
        let name = match BookName::new(&book) {
            Ok(name) if books.contains(&book) => name,
            _ => {
                problems.push(SchemaProblem::DecideOfUnknownBook { book });
                continue;
            }
        };
        if rules.contains_key(&name) {
            problems.push(SchemaProblem::DecideTwice { book });
            continue;
        }
        rules.insert(name, read_rule(rule, &place, &declared, problems));
    }
    let shelf = decl
        .shelf
        .map(|rule| read_rule(rule, &RulePlace::Shelf, &declared, problems));
    if ruled_books && shelf.is_none() {
        problems.push(SchemaProblem::NoShelfRule);
    }
    // The book that asks the most, the first by name of those that ask as many.
    let most = rules.iter().fold(
        None,
        |most: Option<(&BookName, Approvals)>, (book, rule)| match most {
            Some((_, asked)) if asked >= rule.approvals => most,
            _ => Some((book, rule.approvals)),
        },
    );
    if let (Some(shelf), Some((book, asked))) = (&shelf, most)
        && shelf.approvals < asked
    {
        problems.push(SchemaProblem::ShelfApprovalsBelowBook {
            approvals: shelf.approvals,
            book: book.clone(),
            book_approvals: asked,
        });
    }
    // Nor may `[decide]` read fewer records than a book that asks for more than one
    // name: a record made before its `since` is read by no rule, so its need would be
    // one name whatever that book asks for. A book that asks for one loses nothing.
    // The first such book by name that reads earlier records is told.
    if let Some(shelf) = &shelf
        && let Some(since) = shelf.since
        && let Some((book, _)) = rules.iter().find(|(_, rule)| {
            rule.approvals > Approvals::ONE && rule.since.is_none_or(|from| from < since)
        })
    {
        problems.push(SchemaProblem::ShelfSinceAfterBook {
            since,
            book: book.clone(),
        });
    }
    Authority {
        groups,
        books: rules,
        shelf,
    }
}

fn read_group(decl: GroupDecl, problems: &mut Vec<SchemaProblem>) -> Option<Group> {
    let name = match GroupName::new(&decl.name) {
        Ok(name) => Some(name),
        Err(why) => {
            problems.push(SchemaProblem::BadName {
                place: NamePlace::Group,
                text: decl.name.clone(),
                why,
            });
            None
        }
    };
    let written = decl.members.len();
    let mut members = Vec::new();
    for member in decl.members {
        match Actor::new(&member.name) {
            Err(source) => problems.push(SchemaProblem::BadMember {
                group: decl.name.clone(),
                member: member.name,
                source,
            }),
            Ok(actor) => {
                if let (Some(from), Some(until)) = (member.from, member.until)
                    && from >= until
                {
                    problems.push(SchemaProblem::MemberSpan {
                        group: decl.name.clone(),
                        member: actor,
                    });
                    continue;
                }
                members.push(Member {
                    name: actor,
                    from: member.from,
                    until: member.until,
                });
            }
        }
    }
    if written == 0 {
        problems.push(SchemaProblem::EmptyGroup { group: decl.name });
        return None;
    }
    // A group whose members are all refused has its problems told already.
    Some(Group {
        name: name?,
        members: NonEmptyVec::from_vec(members).ok()?,
    })
}

/// The groups a rule may name: those read, and every name written for one.
struct Groups<'a> {
    read: &'a BTreeMap<GroupName, Group>,
    written: &'a BTreeSet<String>,
}

fn read_rule(
    decl: RuleDecl,
    place: &RulePlace,
    groups: &Groups<'_>,
    problems: &mut Vec<SchemaProblem>,
) -> DecideRule {
    let told = problems.len();
    let mut names = |kind: Option<DecideKind>, written: Vec<String>| {
        if written.is_empty() {
            problems.push(SchemaProblem::NoGroup {
                at: place.clone(),
                kind,
            });
            return None;
        }
        let mut named = BTreeSet::new();
        for group in written {
            match GroupName::new(&group) {
                Ok(name) if groups.read.contains_key(&name) => {
                    named.insert(name);
                }
                // A group with problems of its own, told already.
                _ if groups.written.contains(&group) => {}
                _ => problems.push(SchemaProblem::UnknownGroup {
                    at: place.clone(),
                    group,
                }),
            }
        }
        NonEmptySet::from_set(named).ok()
    };
    let mut kinds = BTreeMap::new();
    for (kind, written) in decl.kinds {
        if let Some(set) = names(Some(kind), written) {
            kinds.insert(kind, set);
        }
    }
    let default = decl.default.and_then(|written| names(None, written));
    let approvals = match decl.approvals {
        None => Approvals::ONE,
        Some(written) => Approvals::new(written).unwrap_or_else(|| {
            problems.push(SchemaProblem::ApprovalsOutOfRange {
                at: place.clone(),
                written,
            });
            Approvals::ONE
        }),
    };
    let rule = DecideRule {
        kinds,
        default,
        since: decl.since,
        approvals,
    };
    // The names that may approve, and those that may declare the same meaning,
    // whatever their times: a rule that asks for more is one no approval of its book
    // (no declaration of an edit) could ever meet. An open kind admits any name. A
    // rule whose groups have problems told already is not counted: the names it
    // would count are not the ones it means.
    if problems.len() == told {
        let approve = rule.groups_of(DecideKind::Approve);
        for kind in [DecideKind::Approve, DecideKind::Same] {
            let Some(writers) = rule.groups_of(kind) else {
                continue;
            };
            if kind == DecideKind::Same && approve == Some(writers) {
                continue;
            }
            let names: BTreeSet<&Actor> = writers
                .iter()
                .filter_map(|group| groups.read.get(group))
                .flat_map(|group| group.members.iter().map(Member::name))
                .collect();
            if names.len() < rule.approvals.count() {
                problems.push(SchemaProblem::TooFewApprovers {
                    at: place.clone(),
                    kind,
                    approvals: rule.approvals,
                    names: names.len(),
                });
            }
        }
    }
    rule
}
