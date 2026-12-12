//! The gate on a change: the verdict of each of its parts, folded into one outcome, and
//! what the change is meant for.
//!
//! A change (a base, and the project after it) passes the gate when each of its parts
//! passes or is not asked. The parts are the list of [`for_each_part!`]; [`Part`] and
//! every list of the parts outside this crate are made from it. Each part's
//! verdict is read from the one place that already decides it, and nothing here
//! decides it again:
//!
//! | part | passes when | not asked when |
//! |---|---|---|
//! | `check` | the check of the books is clean (`BooksCheck::is_clean`) | never |
//! | `form` | every file is in the one form (`FmtReport::all_in_form`) | never |
//! | `approvals` | the gate of `stale` passes (`Gate::passes`) | never |
//! | `ledger` | the gate of `contrast` passes: the ledger before is kept whole after, and what the change wrote was committed by those the base's map lets write it ([`ContrastGate::passes`](super::contrast::ContrastGate::passes)) | there is no base: which entry of the gate runs (`OverChange::NoBase` of the application) |
//! | `within` | the change stays inside the reach of the documents named ([`Within::passes`](super::within::Within::passes)) | there is no base, as for `ledger`; or, under a base, nothing is named ([`within_refs`] gives none, [`SkipWhy::NoneNamed`]) |
//!
//! [`fold`] is the one place the verdicts become an [`Outcome`]: a part that could not
//! answer makes the gate unanswered, with the heaviest weight among them; else a part
//! that fails, or a fault of the change, makes it fail; else it passes.
//!
//! What a change is meant for is [`Named`]: the documents the caller named, or those
//! the commits of the change declare in a trailer [`WITHIN_KEY`], or none. Which is
//! read is [`NamedFrom`]: the caller's references ([`Named::of_flag`]), with which the
//! declarations are not read, or the declarations ([`Named::of_declarations`]). The
//! words of a value are split by one function, [`reference_words`], for the caller's
//! values and the trailers' alike.
//!
//! The domain reads no commit: the declarations come in as values
//! ([`Declarations`]), read by an adapter.
//!
//! [`for_each_part!`]: crate::for_each_part

use thiserror::Error;

use crate::domain::error::ValueError;
use crate::domain::nonempty::{NonBlank, NonEmptyVec};

use super::lookup::{Reference, ReferenceProblem};

/// The parts of the gate on a change, each once, in their order: the one list
/// [`Part`], [`Part::ALL`] and [`Part::word`] are made from, and every other list
/// of the parts (such as the fields of an answer that has one per part).
///
/// It calls the macro named `$m` with the list
/// `(Variant, word), ...`: the identifier of the variant of [`Part`], and the
/// word an answer writes the part with (an identifier, so it can be a field's
/// name: snake_case, and no keyword of Rust). Adding or removing a part is a
/// line of this list, and nothing else: a macro made from it does not build
/// until what it maps each part to has the part.
///
/// ```
/// macro_rules! words {
///     ($(($variant:ident, $word:ident)),* $(,)?) => { [$(stringify!($word)),*] };
/// }
/// let words = whyshelf_core::for_each_part!(words);
/// assert_eq!(words, ["check", "form", "approvals", "ledger", "within"]);
/// ```
///
/// [`Part`]: crate::domain::shelf::change_gate::Part
/// [`Part::ALL`]: crate::domain::shelf::change_gate::Part::ALL
/// [`Part::word`]: crate::domain::shelf::change_gate::Part::word
#[macro_export]
macro_rules! for_each_part {
    ($m:ident) => {
        $m! {
            (Check, check),
            (Form, form),
            (Approvals, approvals),
            (Ledger, ledger),
            (Within, within),
        }
    };
}

/// Declares [`Part`], [`Part::ALL`] and [`Part::word`] from the list of
/// [`for_each_part!`](crate::for_each_part): a part is written once, there.
macro_rules! part_items {
    ($(($variant:ident, $word:ident)),* $(,)?) => {
        /// A part of the gate on a change: a closed set, made from
        /// [`for_each_part!`]. Not `#[non_exhaustive]`, so a
        /// `match` on it in any crate is exhaustive, and a part added does not
        /// build until every reader has it.
        ///
        /// [`for_each_part!`]: crate::for_each_part
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Part {
            $(
                #[doc = concat!("The part `", stringify!($word), "`.")]
                $variant,
            )*
        }

        impl Part {
            /// Every part, in the order of the list: the order the gate folds
            /// them in, and the order an answer in words shows them.
            pub const ALL: &[Part] = &[$(Part::$variant,)*];

            /// The word an answer writes the part with: the key of its answer
            /// among the parts, and the name of the part in words.
            pub fn word(self) -> &'static str {
                match self {
                    $(Part::$variant => stringify!($word),)*
                }
            }
        }
    };
}

crate::for_each_part!(part_items);

/// Why a part was not asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkipWhy {
    /// There is no base: the ledger and the documents named cannot be asked about.
    NoBase,
    /// Under a base, no document is named for the change ([`within_refs`] gives none).
    NoneNamed,
}

/// The verdict of one part of the gate. `W` is how heavy a part that could not answer
/// is, which the application gives (its class of error); the domain only orders it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartVerdict<W> {
    /// The part passes, as its own owner says.
    Passes,
    /// The part fails, as its own owner says.
    Fails,
    /// The part was not asked.
    Skipped(SkipWhy),
    /// What the change wrote of the documents it is meant for cannot be read, or names
    /// nothing: a fault of the change.
    FaultOfChange,
    /// The part could not answer, this heavy.
    Unanswered(W),
}

/// The outcome of the gate: the verdicts of its parts, folded by [`fold`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome<W> {
    /// Every part passes or was not asked.
    Passes,
    /// A part fails, or the change is at fault, and every part answered.
    Fails,
    /// A part could not answer: the heaviest of those that could not.
    Unanswered(W),
}

/// The outcome of the verdicts: the one place whether the gate answered, and how
/// heavy what kept it from answering is, are decided.
///
/// A part that could not answer makes it [`Outcome::Unanswered`], with the heaviest
/// `W` among them; else a part that fails or a fault of the change makes it
/// [`Outcome::Fails`]; else it is [`Outcome::Passes`] (a part not asked passes).
pub fn fold<W: Ord + Copy>(verdicts: impl IntoIterator<Item = PartVerdict<W>>) -> Outcome<W> {
    let mut heaviest: Option<W> = None;
    let mut fails = false;
    for verdict in verdicts {
        match verdict {
            PartVerdict::Unanswered(weight) => {
                heaviest = Some(heaviest.map_or(weight, |most| most.max(weight)));
            }
            PartVerdict::Fails | PartVerdict::FaultOfChange => fails = true,
            PartVerdict::Passes | PartVerdict::Skipped(_) => {}
        }
    }
    match (heaviest, fails) {
        (Some(weight), _) => Outcome::Unanswered(weight),
        (None, true) => Outcome::Fails,
        (None, false) => Outcome::Passes,
    }
}

/// The key of the trailer a commit names the documents a change is meant for with.
pub const WITHIN_KEY: &str = "Whyshelf-Within";

/// The name of a commit, as the adapter that read it wrote it: a text that is not
/// empty, never read here.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CommitName(NonBlank);

impl CommitName {
    /// A name, refused when it is empty or only white space.
    pub fn new(text: impl Into<String>) -> Result<Self, ValueError> {
        NonBlank::new(text).map(Self)
    }

    /// The name.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

/// What the commits of a change declare, as an adapter read them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Declarations {
    /// The change has no history to read declarations in: no base, or two
    /// directories.
    NoHistory,
    /// Each commit of the change, with the values of its trailers [`WITHIN_KEY`].
    Commits(Vec<CommitDeclaration>),
}

/// The values one commit declares in its trailers [`WITHIN_KEY`], as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitDeclaration {
    /// The commit.
    pub commit: CommitName,
    /// The value of each of its trailers of the key, in their order; none when it has
    /// none.
    pub values: Vec<String>,
}

/// A document the commits of a change declare it is meant for, and the commits that
/// declare it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredRef {
    /// The reference, as declared.
    pub reference: Reference,
    /// The commits that declare it, in the order they were read, each once.
    pub commits: NonEmptyVec<CommitName>,
}

/// The references a caller gave for the documents named, split and read: made only by
/// [`Named::of_flag`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlagRefs(NonEmptyVec<Reference>);

impl FlagRefs {
    /// The references, in the order they were written.
    pub fn refs(&self) -> &NonEmptyVec<Reference> {
        &self.0
    }

    /// The references, owned.
    pub fn into_refs(self) -> NonEmptyVec<Reference> {
        self.0
    }
}

/// Where what a change is meant for is read from: the references the caller gave, with
/// which the trailers of the commits are not read, or the trailers.
///
/// The rule is DEC-136's: the caller's references win. It is the shape of the input,
/// so no reader of it decides it by the order it asks in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NamedFrom {
    /// The references the caller gave.
    Flag(FlagRefs),
    /// The `Whyshelf-Within` trailers of the commits of the change.
    Trailers,
}

/// What a change is meant for: the documents it names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Named {
    /// The documents the caller named.
    Flag(NonEmptyVec<Reference>),
    /// The documents the commits of the change declare, each with the commits that
    /// declare it.
    Declared(NonEmptyVec<DeclaredRef>),
    /// Neither the caller nor a commit names one.
    None,
}

/// Why the declarations of a change cannot be read as references.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NamedFault {
    /// A commit's trailer writes a word that is no reference: the first such.
    NotAReference {
        /// The commit.
        commit: CommitName,
        /// The word.
        word: String,
    },
}

/// Why the references a caller gave cannot be read: a mistake of the caller.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FlagFault {
    /// A value was given and holds no word.
    #[error("the documents named were given no reference")]
    NoReference,
    /// A word is no reference: the first such.
    #[error("`{word}` is no reference: {problem}")]
    NotAReference {
        /// The word.
        word: String,
        /// Why it is none.
        problem: ReferenceProblem,
    },
}

/// What the gate holds of what a change is meant for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NamedAnswer {
    /// It was read (nothing named among the answers).
    Named(Named),
    /// The declarations were read, and a word of them is no reference: the one place
    /// the fault is held.
    Fault(NamedFault),
    /// The declarations could not be read: the error is the part `within`'s.
    Unread,
}

/// The mark between two words of a value that names documents, beside white space:
/// the one mark [`reference_words`] splits by, and [`reference_words_said`] words.
pub const WORD_MARK: char = ',';

/// How a value that names documents is split into words, in the words of the domain:
/// at white space (new lines too) and at [`WORD_MARK`], as [`reference_words`] does.
///
/// What holds it: a value is split at white space, new lines and the mark
/// (`a_value_is_split_at_white_space_new_lines_and_commas`), and the said words name
/// that mark (`the_words_of_a_value_are_said_by_the_mark_the_value_is_split_by`).
pub fn reference_words_said() -> String {
    format!("split at white space (new lines too) and at `{WORD_MARK}`")
}

/// The words of a value that names documents: split at white space (new lines too)
/// and at [`WORD_MARK`], the empty ones left out. The one place a value is split, for
/// the caller's values and the trailers' alike.
pub fn reference_words(value: &str) -> Vec<&str> {
    value
        .split(|c: char| c.is_whitespace() || c == WORD_MARK)
        .filter(|word| !word.is_empty())
        .collect()
}

impl Named {
    /// The references the caller gave, as written (each value split by
    /// [`reference_words`]), in the order of their words. Whether the caller gave a
    /// value at all is the caller's to say (a list that is not empty is what is
    /// given). A value given with no word in it, and a word that is no reference, are
    /// the caller's mistake.
    pub fn of_flag(flag: &NonEmptyVec<String>) -> Result<FlagRefs, FlagFault> {
        let mut refs = Vec::new();
        for value in flag.iter() {
            for word in reference_words(value) {
                let reference =
                    word.parse::<Reference>()
                        .map_err(|problem| FlagFault::NotAReference {
                            word: word.to_owned(),
                            problem,
                        })?;
                refs.push(reference);
            }
        }
        NonEmptyVec::from_vec(refs)
            .map(FlagRefs)
            .map_err(|_| FlagFault::NoReference)
    }

    /// What the declarations of a change name: each reference once, with every commit
    /// that declares it in the order they were read; none when there is no history or
    /// no word. A word that is no reference is a fault, the first one met.
    pub fn of_declarations(declarations: Declarations) -> Result<Named, NamedFault> {
        let commits = match declarations {
            Declarations::NoHistory => return Ok(Named::None),
            Declarations::Commits(commits) => commits,
        };
        let mut declared: Vec<DeclaredRef> = Vec::new();
        for CommitDeclaration { commit, values } in commits {
            for value in &values {
                for word in reference_words(value) {
                    let Ok(reference) = word.parse::<Reference>() else {
                        return Err(NamedFault::NotAReference {
                            commit,
                            word: word.to_owned(),
                        });
                    };
                    match declared.iter_mut().find(|d| d.reference == reference) {
                        Some(one) => {
                            if !one.commits.iter().any(|c| *c == commit) {
                                one.commits.push(commit.clone());
                            }
                        }
                        None => declared.push(DeclaredRef {
                            reference,
                            commits: NonEmptyVec::new(commit.clone(), Vec::new()),
                        }),
                    }
                }
            }
        }
        Ok(match NonEmptyVec::from_vec(declared) {
            Ok(declared) => Named::Declared(declared),
            Err(_) => Named::None,
        })
    }

    /// The declaration of `reference`, when the commits of the change declare it.
    pub fn declared(&self, reference: &Reference) -> Option<&DeclaredRef> {
        match self {
            Self::Declared(declared) => declared.iter().find(|d| d.reference == *reference),
            Self::Flag(_) | Self::None => None,
        }
    }
}

/// The references the part `within` is asked about under a base: the documents
/// named, by the caller's flag or by the changes' declarations; none when nothing is
/// named, and then the part is not asked ([`SkipWhy::NoneNamed`]). Whether there is a
/// base is not asked here: it is which entry of the gate runs.
pub fn within_refs(named: &Named) -> Option<NonEmptyVec<Reference>> {
    match named {
        Named::Flag(refs) => Some(refs.clone()),
        Named::Declared(declared) => Some(declared.map(|d| d.reference.clone())),
        Named::None => None,
    }
}

#[cfg(test)]
mod tests;
