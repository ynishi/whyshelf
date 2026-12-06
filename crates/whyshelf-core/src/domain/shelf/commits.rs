//! The map of who commits under which name: [`CommitRule`], read from the plain values
//! an adapter read ([`CommitsDecl`]) by [`CommitRule::from_decl`], the one place a map
//! is told sound; what a commit's author may write ([`CommitRule::admits`]) and whether
//! it may change the map ([`CommitRule::keeps`]); and the map file at one end
//! ([`CommitsFile`]), whose one judgement of whether it can be used is
//! [`CommitsFile::state`].
//!
//! The map stands alone: it names no book and no group and reads no time. Each
//! identity is known by the emails its commits are written under (compared without
//! regard to ASCII case), and says the names it writes records as itself (`names`),
//! and, when it runs a command for others, for whom and of which kinds (`ran_for`).
//! The keepers are the identities whose commits may change the map itself.
//!
//! An email is what whoever commits writes, so the map protects only a project whose
//! host has every change of it reviewed; the rule that reads it is on the page of
//! [`committed`](super::committed).
//!
//! The domain reads no file: the map comes as the values an adapter read, and what is
//! at its path, as the use case read it.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::hash::{Hash, Hasher};

use crate::domain::actor::{Actor, Attribution};
use crate::domain::nonempty::{NonEmptySet, NonEmptyVec, OneLine};

use super::artifact::Untold;
use super::schema::DecideKind;
use super::stored::{StoredAt, StoredContent};

/// The sentence `check` and the gate say of a map read through a link.
pub const MAP_THROUGH_LINK: &str = ".whyshelf/commits.toml, or a directory above it, is a symbolic link: the gate cannot tell who wrote what is read through it; put the file and its directories in place of the link";

/// The sentence `check` says of a ledger read through a link while the map is there.
pub const LEDGER_THROUGH_LINK: &str = "the ledger .whyshelf/ledger, or a directory above it, is a symbolic link while .whyshelf/commits.toml is there: the gate cannot tell who wrote the records read through it; put the directory in place of the link";

/// The map as the adapter read it, before any rule: plain values.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CommitsDecl {
    /// The ids of the identities whose commits may change the map, as written.
    pub keepers: Vec<String>,
    /// Every identity, in the order written.
    pub identities: Vec<IdentityDecl>,
}

/// One identity as the adapter read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentityDecl {
    /// Its id, as written.
    pub id: String,
    /// The emails its commits are written under, as written.
    pub emails: Vec<String>,
    /// The names it writes records as itself, as written.
    pub names: Vec<String>,
    /// For whom, and of which kinds, it may write a record it runs for another.
    pub ran_for: Option<RanForDecl>,
}

/// What an identity may write for others, as the adapter read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RanForDecl {
    /// The names of those it may write for, as written.
    pub names: Vec<String>,
    /// The words of the kinds it may write for them, as written.
    pub kinds: Vec<String>,
}

/// The id of an identity of the map: one line.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdentityId(OneLine);

impl IdentityId {
    /// The id, as written.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl fmt::Display for IdentityId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// An email a commit is written under, kept as written and compared without regard to
/// ASCII case.
#[derive(Debug, Clone)]
pub struct AuthorEmail(String);

impl AuthorEmail {
    /// An email as written; none when it is empty, blank, or holds a control character.
    pub fn new(text: &str) -> Option<Self> {
        if text.trim().is_empty() || text.chars().any(char::is_control) {
            return None;
        }
        Some(Self(text.to_owned()))
    }

    /// The email, as written.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    fn folded(&self) -> impl Iterator<Item = u8> + '_ {
        self.0.bytes().map(|byte| byte.to_ascii_lowercase())
    }
}

impl PartialEq for AuthorEmail {
    fn eq(&self, other: &Self) -> bool {
        self.0.eq_ignore_ascii_case(&other.0)
    }
}

impl Eq for AuthorEmail {}

impl PartialOrd for AuthorEmail {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for AuthorEmail {
    fn cmp(&self, other: &Self) -> Ordering {
        self.folded().cmp(other.folded())
    }
}

impl Hash for AuthorEmail {
    fn hash<H: Hasher>(&self, state: &mut H) {
        for byte in self.folded() {
            state.write_u8(byte);
        }
        state.write_u8(0xff);
    }
}

impl fmt::Display for AuthorEmail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Who wrote a commit, as the rule reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommitAuthor {
    /// The email the commit is written under.
    Email(AuthorEmail),
    /// The commit names no email the rule can read.
    Unnamed,
}

/// What an identity may write for others: records of these kinds, for these names,
/// naming itself as who ran the command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RanFor {
    names: NonEmptySet<Actor>,
    kinds: NonEmptySet<DecideKind>,
}

/// One identity of the map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitIdentity {
    id: IdentityId,
    emails: NonEmptySet<AuthorEmail>,
    names: NonEmptySet<Actor>,
    ran_for: Option<RanFor>,
}

/// A sound map: made by [`CommitRule::from_decl`] only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitRule {
    keepers: NonEmptySet<IdentityId>,
    identities: NonEmptyVec<CommitIdentity>,
}

/// The part of an identity's `ran_for` that holds nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RanForPart {
    /// Its names.
    Names,
    /// Its kinds.
    Kinds,
}

impl RanForPart {
    /// The key the part is written with.
    pub fn word(self) -> &'static str {
        match self {
            Self::Names => "names",
            Self::Kinds => "kinds",
        }
    }
}

/// What is wrong with a map. `identity` and `id` are as the map writes them, and so is
/// `email`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommitsProblem {
    /// The map declares no identity.
    NoIdentity,
    /// The map names no keeper.
    NoKeepers,
    /// A keeper is the id of no identity.
    KeeperUnknown {
        /// The keeper, as written.
        id: String,
    },
    /// Two identities have one id.
    IdTwice {
        /// The id.
        id: String,
    },
    /// An identity has a blank id, or one of more than one line.
    IdBlank,
    /// An identity has a blank email, or one that holds a control character.
    EmailBlank {
        /// The identity's id.
        identity: String,
    },
    /// One email is in two identities.
    EmailTwice {
        /// The email, as the later identity writes it.
        email: String,
    },
    /// An identity has no email.
    NoEmails {
        /// The identity's id.
        identity: String,
    },
    /// An identity has no name.
    NoNames {
        /// The identity's id.
        identity: String,
    },
    /// A name of an identity is no actor's name.
    NameInvalid {
        /// The identity's id.
        identity: String,
        /// The name, as written.
        name: String,
    },
    /// A part of an identity's `ran_for` holds nothing.
    RanForEmpty {
        /// The identity's id.
        identity: String,
        /// The part.
        missing: RanForPart,
    },
    /// A kind of an identity's `ran_for` is no kind of judgement.
    RanForUnknownKind {
        /// The identity's id.
        identity: String,
        /// The word, as written.
        word: String,
    },
    /// A name of an identity's `ran_for` is no actor's name.
    RanForNameInvalid {
        /// The identity's id.
        identity: String,
        /// The name, as written.
        name: String,
    },
}

impl fmt::Display for CommitsProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoIdentity => f.write_str(
                ".whyshelf/commits.toml declares no [[identity]]: declare at least one",
            ),
            Self::NoKeepers => f.write_str(
                ".whyshelf/commits.toml names no keeper: keepers names at least one identity by its id",
            ),
            Self::KeeperUnknown { id } => {
                write!(f, "the keeper \"{id}\" is the id of no identity")
            }
            Self::IdTwice { id } => write!(f, "two identities have the id \"{id}\""),
            Self::IdBlank => {
                f.write_str("an identity has a blank id, or one of more than one line")
            }
            Self::EmailBlank { identity } => write!(
                f,
                "the identity \"{identity}\" has a blank email, or one that holds a control character"
            ),
            Self::EmailTwice { email } => write!(
                f,
                "the email \"{email}\" is in two identities (emails are compared without regard to ASCII case)"
            ),
            Self::NoEmails { identity } => {
                write!(f, "the identity \"{identity}\" has no email")
            }
            Self::NoNames { identity } => {
                write!(f, "the identity \"{identity}\" has no name in names")
            }
            Self::NameInvalid { identity, name } => write!(
                f,
                "the identity \"{identity}\" names \"{name}\" in names, which is no actor's name"
            ),
            Self::RanForEmpty { identity, missing } => write!(
                f,
                "ran_for of the identity \"{identity}\" has no {}",
                missing.word()
            ),
            Self::RanForUnknownKind { identity, word } => {
                let words: Vec<&str> = DecideKind::ALL.iter().map(|kind| kind.word()).collect();
                write!(
                    f,
                    "ran_for of the identity \"{identity}\" names the kind \"{word}\", which is none of {}",
                    words.join(", ")
                )
            }
            Self::RanForNameInvalid { identity, name } => write!(
                f,
                "ran_for of the identity \"{identity}\" names \"{name}\", which is no actor's name"
            ),
        }
    }
}

/// The kind of reason the content at the path was not read as a map, before any rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommitsUnread {
    /// The content is not text.
    NotText,
    /// Text, not in the form of the map; `detail` is the reader's words, for a person.
    NotTheForm {
        /// What the reader said.
        detail: String,
    },
    /// Longer than the reading takes.
    TooLarge {
        /// The most the reading takes, in bytes.
        most: u64,
    },
}

impl fmt::Display for CommitsUnread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotText => f.write_str(".whyshelf/commits.toml is not UTF-8 text"),
            Self::NotTheForm { detail } => write!(
                f,
                ".whyshelf/commits.toml is not in the form of the map: {detail}"
            ),
            Self::TooLarge { most } => {
                write!(f, ".whyshelf/commits.toml is longer than {most} bytes")
            }
        }
    }
}

/// Something that is no file is at the path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotAFile {
    /// A directory.
    Dir,
    /// What is there cannot be told.
    Untold(Untold),
}

impl fmt::Display for NotAFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Dir => f.write_str(".whyshelf/commits.toml is a directory, not a file"),
            Self::Untold(why) => write!(
                f,
                "what is at .whyshelf/commits.toml cannot be read as a file: {why}"
            ),
        }
    }
}

/// Whether an author may write a record under its names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommitPermission {
    /// The record's actor is a name of the author's identity.
    AsItself,
    /// The author's identity ran the command for the record's actor, as its `ran_for`
    /// lets it.
    RanFor,
    /// It may not, and why.
    Refused(CommitRefusal),
}

/// Why an author may not write a record under its names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommitRefusal {
    /// The commit names no email.
    NoAuthor,
    /// The email is in no identity of the map.
    UnknownAuthor,
    /// The record names no one who ran it for its actor, and its actor is none of the
    /// identity's names.
    NotItsName {
        /// The names the identity writes as itself.
        names: NonEmptySet<Actor>,
    },
    /// The record names who ran it, and that is none of the identity's names.
    RanByNotItsName {
        /// The names the identity writes as itself.
        names: NonEmptySet<Actor>,
    },
    /// The identity may not write for others at all.
    NoRanFor,
    /// The identity may not write for the record's actor.
    ActorNotRunFor {
        /// The names it may write for.
        names: NonEmptySet<Actor>,
    },
    /// The identity may not write records of the record's kind for others.
    KindNotRunFor {
        /// The kinds it may write for others.
        kinds: NonEmptySet<DecideKind>,
    },
}

/// Whether an author may change the map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeepPermission {
    /// The author's identity is a keeper.
    Keeper,
    /// It may not, and why.
    Refused(KeepRefusal),
}

/// Why an author may not change the map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeepRefusal {
    /// The commit names no email.
    NoAuthor,
    /// The email is in no identity of the map.
    UnknownAuthor,
    /// The identity is no keeper.
    NotAKeeper {
        /// The keepers.
        keepers: NonEmptySet<IdentityId>,
    },
}

impl CommitRule {
    /// The one place a map is told sound: every problem, or the rule.
    /// Kinds are found by matching the word against [`DecideKind::ALL`]'s
    /// [`word`](DecideKind::word), as written.
    pub fn from_decl(decl: CommitsDecl) -> Result<Self, NonEmptyVec<CommitsProblem>> {
        let mut problems: Vec<CommitsProblem> = Vec::new();
        if decl.identities.is_empty() {
            problems.push(CommitsProblem::NoIdentity);
        }
        if decl.keepers.is_empty() {
            problems.push(CommitsProblem::NoKeepers);
        }
        let mut ids: BTreeSet<IdentityId> = BTreeSet::new();
        let mut twice: BTreeSet<String> = BTreeSet::new();
        let mut owners: BTreeMap<AuthorEmail, usize> = BTreeMap::new();
        let mut told_twice: BTreeSet<AuthorEmail> = BTreeSet::new();
        let mut identities: Vec<CommitIdentity> = Vec::new();
        for (index, one) in decl.identities.iter().enumerate() {
            let label = one.id.clone();
            let id = match OneLine::new(one.id.as_str()) {
                Ok(line) => {
                    let id = IdentityId(line);
                    if !ids.insert(id.clone()) && twice.insert(one.id.clone()) {
                        problems.push(CommitsProblem::IdTwice { id: one.id.clone() });
                    }
                    Some(id)
                }
                Err(_) => {
                    problems.push(CommitsProblem::IdBlank);
                    None
                }
            };
            let mut emails: BTreeSet<AuthorEmail> = BTreeSet::new();
            if one.emails.is_empty() {
                problems.push(CommitsProblem::NoEmails {
                    identity: label.clone(),
                });
            }
            for text in &one.emails {
                match AuthorEmail::new(text) {
                    None => problems.push(CommitsProblem::EmailBlank {
                        identity: label.clone(),
                    }),
                    Some(email) => {
                        match owners.get(&email) {
                            Some(owner) if *owner != index => {
                                if told_twice.insert(email.clone()) {
                                    problems.push(CommitsProblem::EmailTwice {
                                        email: text.clone(),
                                    });
                                }
                            }
                            Some(_) => {}
                            None => {
                                owners.insert(email.clone(), index);
                            }
                        }
                        emails.insert(email);
                    }
                }
            }
            if one.names.is_empty() {
                problems.push(CommitsProblem::NoNames {
                    identity: label.clone(),
                });
            }
            let mut names: BTreeSet<Actor> = BTreeSet::new();
            for name in &one.names {
                match Actor::new(name) {
                    Ok(actor) => {
                        names.insert(actor);
                    }
                    Err(_) => problems.push(CommitsProblem::NameInvalid {
                        identity: label.clone(),
                        name: name.clone(),
                    }),
                }
            }
            let ran_for = one
                .ran_for
                .as_ref()
                .and_then(|ran_for| ran_for_of(&label, ran_for, &mut problems));
            if let (Some(id), Ok(emails), Ok(names)) = (
                id,
                NonEmptySet::from_set(emails),
                NonEmptySet::from_set(names),
            ) {
                identities.push(CommitIdentity {
                    id,
                    emails,
                    names,
                    ran_for,
                });
            }
        }
        let mut keepers: BTreeSet<IdentityId> = BTreeSet::new();
        for keeper in &decl.keepers {
            match decl.identities.iter().find(|one| one.id == *keeper) {
                Some(_) => {
                    if let Ok(line) = OneLine::new(keeper.as_str()) {
                        keepers.insert(IdentityId(line));
                    }
                }
                None => problems.push(CommitsProblem::KeeperUnknown { id: keeper.clone() }),
            }
        }
        if let Ok(problems) = NonEmptyVec::from_vec(problems) {
            return Err(problems);
        }
        match (
            NonEmptySet::from_set(keepers),
            NonEmptyVec::from_vec(identities),
        ) {
            (Ok(keepers), Ok(identities)) => Ok(Self {
                keepers,
                identities,
            }),
            // With no problem told, every keeper is the id of an identity that was
            // made, and there is one; this arm is not reached.
            _ => Err(NonEmptyVec::new(CommitsProblem::NoIdentity, Vec::new())),
        }
    }

    /// The one place a commit's author is read against a record's names: the record's
    /// actor is a name of the author's identity, or the identity ran the command for
    /// the actor, naming itself as who ran it, as its `ran_for` lets it.
    pub fn admits(
        &self,
        author: &CommitAuthor,
        by: &Attribution,
        kind: DecideKind,
    ) -> CommitPermission {
        let identity = match self.identity_of(author) {
            Ok(identity) => identity,
            Err(refusal) => {
                return CommitPermission::Refused(match refusal {
                    Unknown::NoAuthor => CommitRefusal::NoAuthor,
                    Unknown::UnknownAuthor => CommitRefusal::UnknownAuthor,
                });
            }
        };
        if identity.names.contains(by.actor()) {
            return CommitPermission::AsItself;
        }
        let Some(ran_by) = by.ran_by() else {
            return CommitPermission::Refused(CommitRefusal::NotItsName {
                names: identity.names.clone(),
            });
        };
        if !identity.names.contains(ran_by) {
            return CommitPermission::Refused(CommitRefusal::RanByNotItsName {
                names: identity.names.clone(),
            });
        }
        let Some(ran_for) = &identity.ran_for else {
            return CommitPermission::Refused(CommitRefusal::NoRanFor);
        };
        if !ran_for.names.contains(by.actor()) {
            return CommitPermission::Refused(CommitRefusal::ActorNotRunFor {
                names: ran_for.names.clone(),
            });
        }
        if !ran_for.kinds.contains(&kind) {
            return CommitPermission::Refused(CommitRefusal::KindNotRunFor {
                kinds: ran_for.kinds.clone(),
            });
        }
        CommitPermission::RanFor
    }

    /// The one place a commit's author is read against the right to change the map:
    /// its identity is a keeper.
    pub fn keeps(&self, author: &CommitAuthor) -> KeepPermission {
        match self.identity_of(author) {
            Err(Unknown::NoAuthor) => KeepPermission::Refused(KeepRefusal::NoAuthor),
            Err(Unknown::UnknownAuthor) => KeepPermission::Refused(KeepRefusal::UnknownAuthor),
            Ok(identity) if self.keepers.contains(&identity.id) => KeepPermission::Keeper,
            Ok(_) => KeepPermission::Refused(KeepRefusal::NotAKeeper {
                keepers: self.keepers.clone(),
            }),
        }
    }

    /// The identity whose emails hold the author's.
    fn identity_of(&self, author: &CommitAuthor) -> Result<&CommitIdentity, Unknown> {
        let CommitAuthor::Email(email) = author else {
            return Err(Unknown::NoAuthor);
        };
        self.identities
            .iter()
            .find(|identity| identity.emails.contains(email))
            .ok_or(Unknown::UnknownAuthor)
    }
}

/// Why an author is no identity of the map.
enum Unknown {
    NoAuthor,
    UnknownAuthor,
}

/// The `ran_for` of the identity `label`, or none when a problem of it was told.
fn ran_for_of(
    label: &str,
    decl: &RanForDecl,
    problems: &mut Vec<CommitsProblem>,
) -> Option<RanFor> {
    let told = problems.len();
    for (part, empty) in [
        (RanForPart::Names, decl.names.is_empty()),
        (RanForPart::Kinds, decl.kinds.is_empty()),
    ] {
        if empty {
            problems.push(CommitsProblem::RanForEmpty {
                identity: label.to_owned(),
                missing: part,
            });
        }
    }
    let mut names: BTreeSet<Actor> = BTreeSet::new();
    for name in &decl.names {
        match Actor::new(name) {
            Ok(actor) => {
                names.insert(actor);
            }
            Err(_) => problems.push(CommitsProblem::RanForNameInvalid {
                identity: label.to_owned(),
                name: name.clone(),
            }),
        }
    }
    let mut kinds: BTreeSet<DecideKind> = BTreeSet::new();
    for word in &decl.kinds {
        match DecideKind::ALL
            .iter()
            .find(|kind| kind.word() == word.as_str())
        {
            Some(kind) => {
                kinds.insert(*kind);
            }
            None => problems.push(CommitsProblem::RanForUnknownKind {
                identity: label.to_owned(),
                word: word.clone(),
            }),
        }
    }
    if problems.len() != told {
        return None;
    }
    Some(RanFor {
        names: NonEmptySet::from_set(names).ok()?,
        kinds: NonEmptySet::from_set(kinds).ok()?,
    })
}

/// The map file at one end, as the use case read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommitsFile {
    /// No file is at the path.
    Absent,
    /// A file, read as a map and sound.
    Rule {
        /// The map.
        rule: CommitRule,
        /// The identity of its content at the end.
        stored: StoredContent,
    },
    /// A file, and not a sound map, with why. Its content's identity is always there.
    Unusable {
        /// The identity of its content at the end.
        stored: StoredContent,
        /// Why it is not a sound map.
        why: CommitsUnusable,
    },
    /// Something that is no file is at the path.
    NotAFile(NotAFile),
    /// The path, or a directory above it, is a link: what is read there is elsewhere.
    ThroughLink,
}

/// Why a file at the path is not a sound map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommitsUnusable {
    /// It was not read as a map.
    NotRead(CommitsUnread),
    /// It was read, and is not sound.
    Problems(NonEmptyVec<CommitsProblem>),
}

/// Why a map that is there cannot be used: the one set of reasons, for the gate and for
/// `check`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BaseUnusable {
    /// A file, and not a sound map.
    Unusable(CommitsUnusable),
    /// Something that is no file is at the path.
    NotAFile(NotAFile),
    /// The path, or a directory above it, is a link.
    ThroughLink,
}

/// What a map file at one end is to a rule: the one place it is decided.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MapState<'a> {
    /// No map: no rule.
    Absent,
    /// The rule.
    Rule(&'a CommitRule),
    /// A map is there and cannot be used, and why.
    Unusable(BaseUnusable),
}

impl CommitsFile {
    /// The one judgement of whether the map at an end can be used, and if not why.
    /// [`CommittedAsk::of`](super::committed::CommittedAsk::of) and `books_check` both
    /// read it and map nothing themselves.
    pub fn state(&self) -> MapState<'_> {
        match self {
            Self::Absent => MapState::Absent,
            Self::Rule { rule, .. } => MapState::Rule(rule),
            Self::Unusable { why, .. } => MapState::Unusable(BaseUnusable::Unusable(why.clone())),
            Self::NotAFile(not) => MapState::Unusable(BaseUnusable::NotAFile(not.clone())),
            Self::ThroughLink => MapState::Unusable(BaseUnusable::ThroughLink),
        }
    }

    /// The one place two ends' map files are told apart: absent/absent is the same;
    /// otherwise each end is read as a [`StoredAt`] (a file's `stored`, or
    /// `ThroughLink`) and compared by [`StoredAt::same`]; an end that is absent or no
    /// file, against one that is not the same, is a change.
    pub fn changed(before: &CommitsFile, after: &CommitsFile) -> bool {
        match (before, after) {
            (Self::Absent, Self::Absent) => false,
            _ => match (before.stored_at(), after.stored_at()) {
                (Some(was), Some(is)) => !StoredAt::same(&was, &is),
                _ => true,
            },
        }
    }

    /// The file as compared at two ends: its content's identity, or a link; none for
    /// no file or something that is no file.
    fn stored_at(&self) -> Option<StoredAt> {
        match self {
            Self::Rule { stored, .. } | Self::Unusable { stored, .. } => {
                Some(StoredAt::Content(stored.clone()))
            }
            Self::ThroughLink => Some(StoredAt::ThroughLink),
            Self::Absent | Self::NotAFile(_) => None,
        }
    }
}

#[cfg(test)]
mod tests;
