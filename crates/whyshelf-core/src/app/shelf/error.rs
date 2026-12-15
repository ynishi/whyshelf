//! Why a use case of the shelf gives no answer.
//!
//! A use case does not fail because the answer is "something is wrong with the
//! documents": that is the answer (a [`BooksCheck`](super::BooksCheck) with its
//! problems, a stale list). An error is for a request that has no answer (a reference
//! that names nothing), a refusal of a judgement, and a port that failed. One variant
//! for each reason, none a message string, so a surface can decide its exit on the
//! reason ([`ShelfError::class`]).

use std::fmt;

use thiserror::Error;

use crate::domain::error::ValueError;
use crate::domain::id::DocId;
use crate::domain::location::RelPath;
use crate::domain::nonempty::{NonEmptyVec, TwoOrMore};
use crate::domain::shelf::artifact::{Comparison, InterpretationVersion, Space};
use crate::domain::shelf::build::{
    ClaimKeyProblem, DropProblem, NewDocProblem, NextKeyProblem, NoFreeKey, PlanProblem,
};
use crate::domain::shelf::cover::CoverMiss;
use crate::domain::shelf::doc::{DocKey, DocLabel};
use crate::domain::shelf::filter::FilterProblem;
use crate::domain::shelf::ledger::{
    AmendRefusal, DecisionProblem, FrameRefusal, JudgementId, MovedRefusal, NamedWhy, NotAdmitted,
    NotComparedWhy, PrefixRefusal, SameMeaningProblem, SameMeaningRefusal, WithdrawRefusal,
};
use crate::domain::shelf::lookup::Reference;
use crate::domain::shelf::order::NotPending;
use crate::domain::shelf::rekey::{PlanDiffers, RekeyProblem};
use crate::domain::shelf::related::NotATag;
use crate::domain::shelf::schema::{BookName, EntryName, KeyProblem, SchemaProblem};
use crate::domain::shelf::store::StoreRefusal;
use crate::domain::shelf::unmet::UnmetTold;
use crate::domain::words::{Join, Mark, listed};

use super::fmt::LeftAloneWhy;
use super::ports::{ShelfPort, UnreadableRecord};
use super::state::Side;

/// How an error names the document of a list: by its key when the list has it,
/// else by its identity.
fn told_subject(told: &UnmetTold) -> DocLabel {
    DocLabel::new(told.entry.doc, told.keys.get(&told.entry.doc).cloned())
}

/// Where a side is, as an error says it.
fn at_side(side: Side) -> &'static str {
    match side {
        Side::Before => "before the change",
        Side::After => "in the project (after the change, for a command that reads two ends)",
    }
}

/// Whose interpretation a version is of: the one of a document, of a space (what its
/// adapter extracts) or of a comparison.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Interpreter {
    /// A document's.
    Doc,
    /// A space's.
    Space(Space),
    /// A comparison's.
    Comparison(Comparison),
}

impl fmt::Display for Interpreter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Doc => f.write_str("a document"),
            Self::Space(space) => write!(f, "the space `{space}`"),
            Self::Comparison(comparison) => {
                write!(f, "the comparison `{}`", comparison.kind_word())
            }
        }
    }
}

/// A version of an interpretation a pin was made under that is newer than the one
/// this whyshelf knows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewerInterpretation {
    /// Whose interpretation.
    pub of: Interpreter,
    /// The version the pin is read as made under.
    pub pinned: InterpretationVersion,
    /// The version this whyshelf knows.
    pub known: InterpretationVersion,
}

impl fmt::Display for NewerInterpretation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "version {} of the interpretation of {} (this whyshelf knows version {})",
            self.pinned, self.of, self.known
        )
    }
}

/// Declares [`ShelfError`] and the class of each of its variants, in one place.
///
/// The enum is written as it is, each variant followed by `=>` and how its class is
/// decided, in one of three ways:
///
/// - one class: `=> Request`, `=> Refused` or `=> Failed` (a variant of
///   [`ErrorClass`], by its name);
/// - the class of each kind of the refusal a variant of one field holds:
///   `=> [kinds f { Request: A, B; Refused: C { field: Nested::{D, E} }; }]`, every
///   kind named by its ident under its class (and, for a kind whose field holds an
///   enum of its own, the kinds of that enum, named the same way), from which the
///   function `f` is made, matching every kind with no catch-all;
/// - a function of its fields: `=> [by f(a, b)]` for a variant with named fields,
///   `f` taking a reference to each field named, or `=> [by f]` for a variant of one
///   field, `f` taking a reference to it.
///
/// From the one declaration it makes the enum, with a last paragraph of each
/// variant's doc that says its class; [`ShelfError::class`], whose match has an arm
/// for each variant and no catch-all; and the functions of the kinds. A variant with
/// no `=>` matches no rule, so it does not build.
///
/// The rules that start with `@` are its parts, each called once for each variant:
/// `@doc` the sentence of the class, `@kinds_fn` the function of the kinds, `@pat`
/// and `@class` the two sides of the variant's arm of the match (`@and` joins the
/// names of the fields for `@doc`). `@doc` and `@kinds_fn` take the same grammar of
/// the kinds. The name an arm binds (`refusal`) is written once, by the rule that
/// writes the match, and handed to both sides, so the pattern and the expression see
/// the one name.
macro_rules! shelf_errors {
    (
        $(#[$enum_attr:meta])*
        pub enum ShelfError {
            $(
                $(#[$attr:meta])*
                $variant:ident $(($($tuple:tt)*))? $({$($named:tt)*})? => $spec:tt
            ),* $(,)?
        }
    ) => {
        $(#[$enum_attr])*
        pub enum ShelfError {
            $(
                $(#[$attr])*
                #[doc = ""]
                #[doc = concat!(shelf_errors!(@doc $spec; $(($($tuple)*))?))]
                $variant $(($($tuple)*))? $({$($named)*})?,
            )*
        }

        $(shelf_errors! { @kinds_fn $spec; $(($($tuple)*))? })*

        impl ShelfError {
            /// What kind of trouble this is. Each variant's doc says its class; both come
            /// from the one declaration of the variants, which takes no variant without a
            /// class, and whose match has no catch-all.
            pub fn class(&self) -> ErrorClass {
                match self {
                    $(
                        shelf_errors!(
                            @pat refusal; $spec; $variant $(($($tuple)*))? $({$($named)*})?
                        ) => shelf_errors!(@class refusal; $spec),
                    )*
                }
            }
        }
    };

    (@doc $class:ident; $($held:tt)*) => {
        concat!("Its class: [`ErrorClass::", stringify!($class), "`].")
    };
    (@doc [kinds $fn:ident {
        $($class:ident : $($kind:ident $({
            $field:ident : $nested:ident :: { $first:ident $(, $rest:ident)* }
        })?),+ ;)+
    }]; ($(#[$field_attr:meta])* $held:ident)) => {
        concat!(
            "Its class is the class of the kind of the [`", stringify!($held), "`] it holds:\n",
            $($(
                "\n- [`", stringify!($held), "::", stringify!($kind), "`]",
                $(
                    " of [`", stringify!($nested), "::", stringify!($first), "`]",
                    $(" or [`", stringify!($nested), "::", stringify!($rest), "`]",)*
                )?
                ": [`ErrorClass::", stringify!($class), "`]",
            )+)+
            ""
        )
    };
    (@doc [by $fn:ident]; ($(#[$field_attr:meta])* $held:ident)) => {
        concat!(
            "Its class is decided by the [`",
            stringify!($held),
            "`] it holds, in the function `",
            stringify!($fn),
            "` that [`ShelfError::class`] calls."
        )
    };
    (@doc [by $fn:ident ($field:ident)]; $($held:tt)*) => {
        concat!(
            "Its class is decided by its field `",
            stringify!($field),
            "`, in the function `",
            stringify!($fn),
            "` that [`ShelfError::class`] calls."
        )
    };
    (@doc [by $fn:ident ($first:ident $(, $rest:ident)+)]; $($held:tt)*) => {
        concat!(
            "Its class is decided by its fields ",
            shelf_errors!(@and $first $(, $rest)+),
            ", in the function `",
            stringify!($fn),
            "` that [`ShelfError::class`] calls."
        )
    };

    (@and $only:ident) => {
        concat!("`", stringify!($only), "`")
    };
    (@and $first:ident, $last:ident) => {
        concat!("`", stringify!($first), "` and `", stringify!($last), "`")
    };
    (@and $first:ident, $($rest:ident),+) => {
        concat!("`", stringify!($first), "`, ", shelf_errors!(@and $($rest),+))
    };

    (@kinds_fn [kinds $fn:ident {
        $($class:ident : $($kind:ident $({
            $field:ident : $nested:ident :: { $first:ident $(, $rest:ident)* }
        })?),+ ;)+
    }]; ($(#[$field_attr:meta])* $held:ident)) => {
        #[doc = concat!(
            "The class of each kind of a [`",
            stringify!($held),
            "`], as the declaration of [`ShelfError`] gives it."
        )]
        // Every kind is matched as `{ .. }`, whatever its shape, so a unit kind is too.
        #[allow(clippy::unneeded_struct_pattern)]
        fn $fn(refusal: &$held) -> ErrorClass {
            match refusal {
                $(
                    $($held::$kind {
                        $($field: $nested::$first { .. } $(| $nested::$rest { .. })*, )?
                        ..
                    })|+
                        => ErrorClass::$class,
                )+
            }
        }
    };
    (@kinds_fn $($other:tt)*) => {};

    (@pat $bound:ident; $class:ident; $variant:ident) => {
        ShelfError::$variant
    };
    (@pat $bound:ident; $class:ident; $variant:ident ($($tuple:tt)*)) => {
        ShelfError::$variant(..)
    };
    (@pat $bound:ident; $class:ident; $variant:ident {$($named:tt)*}) => {
        ShelfError::$variant { .. }
    };
    (@pat $bound:ident; [kinds $($kinds:tt)*]; $variant:ident ($($tuple:tt)*)) => {
        ShelfError::$variant($bound)
    };
    (@pat $bound:ident; [by $fn:ident]; $variant:ident ($($tuple:tt)*)) => {
        ShelfError::$variant($bound)
    };
    (@pat $bound:ident; [by $fn:ident ($($field:ident),+)]; $variant:ident {$($named:tt)*}) => {
        ShelfError::$variant { $($field,)+ .. }
    };

    (@class $bound:ident; $class:ident) => {
        ErrorClass::$class
    };
    (@class $bound:ident; [kinds $fn:ident $($kinds:tt)*]) => {
        $fn($bound)
    };
    (@class $bound:ident; [by $fn:ident]) => {
        $fn($bound)
    };
    (@class $bound:ident; [by $fn:ident ($($field:ident),+)]) => {
        $fn($($field),+)
    };
}

shelf_errors! {
/// Why a use case gave no answer.
#[derive(Debug, Error)]
pub enum ShelfError {
    /// A port failed: [`ShelfPort`] names which (the message names it by the `Display`
    /// of `ShelfPort`), and the trait that variant links to says where that port's error
    /// starts. The adapter's own error is kept as the source.
    #[error("the {port} port failed")]
    Port {
        /// Which port.
        port: ShelfPort,
        /// The adapter's error.
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    } => Failed,
    /// The store of content by address is there and cannot be read, where an approval
    /// was to carry addresses: the approval is not written, since it would lose the
    /// addresses it can carry.
    #[error("the store of content by address cannot be read: {}", .0.said())]
    // As a port that could not do its work.
    StoreRefused(StoreRefusal) => Failed,
    /// The declaration of the books is not sound, so nothing can be read through it.
    /// Every problem is listed.
    #[error("the declaration of the books has {} problem(s)", .0.len())]
    Schema(NonEmptyVec<SchemaProblem>) => Request,
    /// No declaration of the books is there at the side read: the root is not the
    /// project's, or the books were not declared yet.
    #[error(
        "no declaration of the books is there {}: run where the project declares its books, or declare them (`whyshelf init`)",
        at_side(*side)
    )]
    // Not a request to mend: the exit a declaration that could not be read has, which it
    // had before it was told apart from one.
    NoDeclaration {
        /// The side read.
        side: Side,
    } => Failed,
    /// The filter of `status` does not fit the declaration of the books: a book or a
    /// field that is not declared, or a value no book that declares the field reads.
    /// Every problem is listed.
    #[error("the filter has {} problem(s)", .0.len())]
    Filter(NonEmptyVec<FilterProblem>) => Request,
    /// The names `fmt --drop` was asked to drop do not fit the declaration of the
    /// books: `id` or `key`, or a name every book declares. Every problem is listed,
    /// and nothing is written.
    #[error("the names to drop have {} problem(s)", .0.len())]
    Drop(NonEmptyVec<DropProblem>) => Request,
    /// The reference names nothing: no document, and no record of the ledger.
    #[error("`{reference}` names no document")]
    NotFound {
        /// The reference.
        reference: Reference,
    } => Request,
    /// The reference names more than one document.
    #[error("`{reference}` names {} documents", candidates.len())]
    Ambiguous {
        /// The reference.
        reference: Reference,
        /// The documents it could be.
        candidates: TwoOrMore<DocId>,
    } => Request,
    /// The reference names a key that only files with no identity that could be read
    /// write, so no document is known to have it: the files are to be mended first.
    #[error(
        "`{reference}` is written by {}, which carry no identity that can be read",
        listed(files.iter(), Mark::Plain, Join::And)
    )]
    NoIdentity {
        /// The reference.
        reference: Reference,
        /// The files that write the key.
        files: NonEmptyVec<RelPath>,
    } => Request,
    /// A document cannot be given a new key, or the plan of it is not settled: the
    /// problem says which, and every document that is not decided is in it.
    #[error("the document cannot be given a new key")]
    Rekey(#[from] RekeyProblem) => [kinds rekey_class {
        // As a judgement the model refuses what cannot be told now: files that could not
        // be read, so that the writers of a key are not known whole.
        Refused: NotAllRead, Unknown;
        // A request that names nothing, or that does not say enough.
        Request: Gone, InSeveralFiles, NoKey, ClaimKey, NextKey, File, NotAWriter, Unsettled;
    }],
    /// The files `rekey` would write do not read as the plan said, so none is written.
    #[error(transparent)]
    // As a judgement the model refuses what cannot be done now.
    PlanDiffers(#[from] PlanDiffers) => Refused,
    /// A document is named twice to `rekey`, as one whose link means another thing.
    #[error("{doc} is named twice")]
    SaidTwice {
        /// The document.
        doc: DocId,
    } => Request,
    /// A file `rekey` would write cannot be written in the form (the rule of `fmt`):
    /// nothing was written.
    #[error("{file} cannot be written in the form: {why}; nothing was written")]
    // As a judgement the model refuses: a file the form cannot hold.
    NotInForm {
        /// The file.
        file: RelPath,
        /// Why.
        why: LeftAloneWhy,
    } => Refused,
    /// A file is no longer what was read: it changed, or it is gone, between the
    /// reading and the write.
    #[error("{file} is no longer what was read: it changed, or it is gone")]
    Changed {
        /// The file.
        file: RelPath,
    } => Request,
    /// A book that is not declared is named: by a reference, or by its name alone.
    #[error(
        "{}there is no book `{book}`",
        .reference.as_ref().map(|r| format!("`{r}`: ")).unwrap_or_default()
    )]
    UnknownBook {
        /// The reference that names it, when it was named by one.
        reference: Option<Reference>,
        /// The book named.
        book: BookName,
    } => Request,
    /// A vocabulary that the declaration does not have is named.
    #[error("there is no vocabulary `{name}`")]
    UnknownVocabulary {
        /// The name, as typed.
        name: String,
    } => Request,
    /// The reference names a document that has no text to rank by: it is not valid
    /// now, or no file holds it ([`NoText`](crate::domain::shelf::related::NoText)).
    #[error("`{reference}` names no valid document, so it has no text to rank by")]
    NoText {
        /// The reference.
        reference: Reference,
    } => Request,
    /// A word given as a tag of a draft is a word of no vocabulary of the declaration,
    /// or the declaration has none.
    #[error(transparent)]
    NotATag(#[from] NotATag) => Request,
    /// The reference writes a key that the book's grammar refuses.
    #[error("`{reference}` is not a key of the book `{book}`")]
    NotAKeyOf {
        /// The reference.
        reference: Reference,
        /// The book.
        book: BookName,
        /// Why the grammar refuses it.
        #[source]
        problem: KeyProblem,
    } => Request,
    /// The reference is a key alone that no book's grammar accepts.
    #[error("`{reference}` is not a key of any book")]
    NotAKeyOfAnyBook {
        /// The reference.
        reference: Reference,
    } => Request,
    /// The document cannot be judged as asked: it is not valid, a link it stands on
    /// cannot be followed, or it is in a cycle.
    #[error("the judgement is refused")]
    Refused(#[from] FrameRefusal) => Refused,
    /// The decision breaks an invariant of a decision.
    #[error("the decision is not sound")]
    Decision(#[from] DecisionProblem) => Refused,
    /// The edit cannot be declared to keep the meaning: the document is not valid,
    /// the artifact is not linked, not there or cannot be told now, or no approval
    /// pinned another hash of it.
    #[error("the declaration of the same meaning is refused")]
    SameMeaningRefused(#[from] SameMeaningRefusal) => [kinds same_meaning_class {
        // As a reference that names nothing and a revocation of nothing: a name of an
        // artifact no document links or that is linked in two spaces, a hash that names
        // nothing pinned, a pin whose comparison changed since it was made (approve
        // again), an earlier hash that cannot be told without being named, nothing left
        // to declare.
        Request: ArtifactNotLinked, ArtifactInSpaces, NotPinned, SeveralEarlier,
            NotComparedNow { why: NotComparedWhy::{ComparisonChanged, Reinterpreted} },
            NothingToDeclare, AlreadyDeclaredBy;
        // As a judgement the model refuses: no valid document, an artifact with nothing
        // behind it now or that cannot be told now, a pin under a link that no longer
        // writes its name, or of a document that is not valid.
        Refused: DocNotValid, ArtifactAbsent, ArtifactUnknown,
            NotComparedNow { why: NotComparedWhy::{LinkDropped, DocumentNotValid} };
    }],
    /// The declaration breaks an invariant of a declaration.
    #[error("the declaration of the same meaning is not sound")]
    SameMeaning(#[from] SameMeaningProblem) => Refused,
    /// The move cannot be declared: the two names are one, no pin is read as the old
    /// name now or pins are in two spaces, something is still at it, nothing is at
    /// the new one, or either cannot be told now.
    #[error("the declaration of a move is refused")]
    MovedRefused(#[from] MovedRefusal) => [kinds moved_class {
        // As a reference that names nothing: two names that are one, an old name no pin
        // is read as now, and one pins read as in two spaces.
        Request: NotAMove, NotKnown, InSpaces;
        // As a judgement the model refuses: a copy, a name with nothing behind it, or one
        // that cannot be told now.
        Refused: FromPresent, FromUntold, ToAbsent, ToUntold;
    }],
    /// The move of a prefix cannot be declared: no name an approval pins is under it
    /// in any space, or a name under it cannot be moved (every one is listed, and
    /// none is moved).
    #[error("the declaration of the move of a prefix is refused")]
    MovedPrefixRefused(#[from] PrefixRefusal) => [by prefix_class],
    /// `cover` was asked about a link that is no covering link to artifacts: not
    /// declared as one, or declared with no `cover`.
    #[error("{book}.{link} is no covering link to artifacts")]
    NotACoverLink {
        /// The book named.
        book: BookName,
        /// The link named.
        link: EntryName,
        /// Why it is not one.
        #[source]
        miss: CoverMiss,
    } => Request,
    /// A record named to be withdrawn is no decision or declaration, or is already
    /// withdrawn.
    #[error("the withdrawal is refused")]
    Withdraw(#[from] WithdrawRefusal) => [kinds withdraw_class {
        // As a revocation of nothing: nothing left to withdraw.
        Request: Unknown, AlreadyWithdrawn;
    }],
    /// The rules of who may decide do not admit the name the record would write for
    /// it (there is no authentication: the rule is about the name written); nothing
    /// was written.
    #[error("the record is not admitted by who may decide")]
    NotAdmitted(#[from] NotAdmitted) => Refused,
    /// A document never approved (no approval of it that a revocation has not
    /// withdrawn, whatever its standing, a denied one included) named to `judge
    /// approve` has not met a related approved document, and `[check] unmet` counts
    /// that at `error`: it is not approved, and
    /// nothing was written. The list is the error's, with the field it names and the
    /// keys it names.
    #[error(
        "{} has not met the related approved documents `unmet` lists, and `[check] unmet` counts that at error: it is not approved",
        told_subject(.0)
    )]
    Unmet(Box<UnmetTold>) => Refused,
    /// The ledger has a pin whose hash was made under a version of an interpretation
    /// newer than this whyshelf knows: a newer whyshelf made it, and this one cannot
    /// tell what the hash says. Nothing is answered.
    #[error(
        "the ledger has pins made under {}, newer than this whyshelf knows: install a newer whyshelf (do not edit the records by hand)",
        listed(.0.iter(), Mark::Plain, Join::And)
    )]
    NewerInterpretation(NonEmptyVec<NewerInterpretation>) => Request,
    /// The ledger has records of a form newer than this whyshelf reads: a newer
    /// whyshelf wrote them, and a record written beside them might contradict what they
    /// say. Nothing is written.
    #[error(
        "the ledger has {} record(s) of a form newer than this whyshelf reads ({}): install a newer whyshelf to write to it (do not edit the records by hand)",
        .0.len(),
        listed(.0.iter().map(|record| &record.file), Mark::Plain, Join::And)
    )]
    NewerRecords(NonEmptyVec<UnreadableRecord>) => Request,
    /// A document named to `judge approve --pending` is not pending: it is approved
    /// or decided against, or no valid document has it now.
    #[error("`{reference}` is not pending: it is {why}")]
    NotPending {
        /// The reference.
        reference: Reference,
        /// The document it names.
        subject: DocId,
        /// What it is instead.
        why: NotPending,
    } => Request,
    /// A decision about a document that no decision stands about cannot be revoked.
    #[error("no decision stands about {subject}, so there is nothing to revoke")]
    NothingToRevoke {
        /// The document.
        subject: DocId,
    } => Request,
    /// A value was refused by its rule where the code made it: a mistake of this
    /// program.
    #[error("a value the use case made is refused")]
    // A mistake of this program, not of the request.
    Value(#[from] ValueError) => Failed,
    /// The document named as a successor does not take the place of the one deprecated.
    #[error(
        "{successor} is not a successor of {subject}: it has no `Replaces` link to it, or it is not pending or approved"
    )]
    NotASuccessor {
        /// The document deprecated.
        subject: DocId,
        /// The one named.
        successor: DocId,
    } => Request,
    /// The documents named cannot be amended: one is not valid, or no approval stands
    /// about it.
    #[error("the amendment is refused")]
    // As a judgement the model refuses: a person can mend the document or approve it.
    Amend(#[from] AmendRefusal) => Refused,
    /// The amendment a judgement is to be made within is none the ledger holds: never
    /// declared, or withdrawn.
    #[error("no amendment {id} stands: none was declared with it, or it was withdrawn")]
    NoAmendment {
        /// The identity named.
        id: JudgementId,
    } => Request,
    /// The document is not reached by the amendment a judgement is to be made within:
    /// it is neither named by it nor below a named one now. Nothing was written.
    #[error(
        "{doc} is not reached by the amendment {amendment}, so it cannot be judged within it"
    )]
    NotInAmendment {
        /// The amendment.
        amendment: JudgementId,
        /// The document.
        doc: DocId,
    } => Refused,
    /// Whether the document is reached by the amendment a judgement is to be made
    /// within cannot be told: the walk down from its documents could not read every
    /// file. Nothing was written.
    #[error(
        "whether {doc} is reached by the amendment {amendment} cannot be told: some files cannot be read; mend them, then judge it again"
    )]
    // As a judgement the model refuses what cannot be told now.
    AmendmentUntold {
        /// The amendment.
        amendment: JudgementId,
        /// The document.
        doc: DocId,
    } => Refused,
    /// What an approval saw was asked of a document no approval stands about.
    #[error("no approval stands about {subject}, so there is nothing it saw")]
    NotApproved {
        /// The document.
        subject: DocId,
    } => Request,
    /// The book has no next key (a book of slugs, an unknown book, no number left).
    #[error("no key for the new document")]
    NextKey(#[from] NextKeyProblem) => Request,
    /// The key given for a new document is malformed or taken, or its book unknown.
    #[error("the key cannot be the new document's")]
    ClaimKey(#[from] ClaimKeyProblem) => Request,
    /// The new document would be invalid, or cannot be made of what was given.
    #[error("the new document is refused")]
    NewDoc(#[from] NewDocProblem) => Request,
    /// Rows of a run of new documents are refused, or cannot be planned together:
    /// every one is listed, each with the number of its row. Nothing is written for
    /// a run that is refused when it is planned.
    #[error("{}", plan_problems(.0))]
    Plan(NonEmptyVec<PlanProblem>) => Request,
    /// A row of a run of new documents is refused for a fault that is told with no
    /// row of its own (an entry given twice, an item for no list, an empty item or
    /// name): the row it is of, and what is wrong with it.
    #[error("row {row}: {cause}")]
    InRow {
        /// The row.
        row: usize,
        /// What is wrong with it.
        cause: Box<ShelfError>,
    } => [by cause_class(cause)],
    /// Two or more rows of a run of new documents are each refused for a fault (as
    /// [`ShelfError::InRow`] and [`ShelfError::NameOutsideLink`] tell it for one row),
    /// every one listed, in the order of the rows. A run with such a fault is not
    /// planned, so no other problem of its rows is told with them.
    #[error("{}", row_faults(.0))]
    // A fault of the request in each row.
    Rows(Box<TwoOrMore<ShelfError>>) => Request,
    /// An item of an entry that is no link to documents names a row of the run (an
    /// entry of a text list, or a link to artifacts, takes texts only).
    #[error("row {row}: `{entry}` is no link, so it cannot name a row")]
    NameOutsideLink {
        /// The row.
        row: usize,
        /// The entry.
        entry: String,
    } => Request,
    /// A key of the run was taken while the run wrote, and a row already written links
    /// to that row by name: its file holds a key that no longer stands for it.
    /// Nothing more was written.
    #[error(
        "the key of row {row} was taken while the run wrote, and row {written_row}, already written, links to it by name"
    )]
    Stuck {
        /// The row whose key was taken.
        row: usize,
        /// The row already written that links to it.
        written_row: usize,
    } => Request,
    /// One entry was given twice for a new document.
    #[error("the entry `{name}` is given twice")]
    EntryTwice {
        /// The entry.
        name: String,
    } => Request,
    /// The name given for a row of a run is empty.
    #[error("the name of the document is empty")]
    EmptyName => Request,
    /// An item (`name+=text`) was given for an entry the book does not read as a
    /// list.
    #[error("`{name}` is no list field or link of the book, so it takes no item")]
    ItemOfNoList {
        /// The entry.
        name: String,
    } => Request,
    /// A name of a row of the run, given as an item of a link, with nothing in it
    /// but white space. (An item that is a text of nothing is not this: it is a
    /// [`DocProblem::ItemBlank`](crate::domain::shelf::build::DocProblem::ItemBlank)
    /// of the document, which the domain tells.)
    #[error("the name given as an item of `{name}` is empty")]
    EmptyItem {
        /// The entry.
        name: String,
    } => Request,
    /// A file is already where the new document would be written (a file whose key
    /// is not its name), for a key that was asked for, or for `init`'s files and
    /// documents; nothing was written.
    #[error("{path} is already there; nothing was written")]
    FileTaken {
        /// The file.
        path: RelPath,
    } => Request,
    /// A new document's key was chosen, and a file was there at every key tried;
    /// nothing was written. The files were written by other runs at the same time,
    /// or are files the shelf did not count (one whose front matter cannot be read,
    /// say), which `check` lists as no valid document.
    #[error(
        "{0}; nothing was written: other runs may be writing at the same time, or files that are no valid document are in the way (`check` lists them); run `new` again once they are done or put right"
    )]
    NoFreeKey(NoFreeKey) => Request,
    /// A project cannot be started here: something is at the declaration's file or
    /// at a document's, or a file of a book already writes a key a document would
    /// take. Nothing was written.
    #[error("{}; nothing was written", in_the_way(.obstacles))]
    InTheWay {
        /// Each thing in the way: the paths first (the declaration's before the
        /// documents'), then the keys taken.
        obstacles: NonEmptyVec<Obstacle>,
    } => Request,
    /// `init` was asked to write two files at one path, or one under the other (the
    /// declaration, another file or a document), found before anything is written.
    /// Nothing was written.
    #[error(
        "{path} would be written twice, or under {with}, which is written too; nothing was written"
    )]
    // A fault of the request.
    Overlapping {
        /// The later of the two, in the order they would be written.
        path: RelPath,
        /// The earlier.
        with: RelPath,
    } => Request,
    /// A run of writes (`new`, `init`, `rekey`) wrote some files and then failed to write
    /// one: those it wrote stay, each whole, in the order they were written (for `init`:
    /// the declaration, its other files, then the documents), and
    /// the rest were not written. The files written were put on disk before this was
    /// answered; when that failed too, `not_durable` says why, and they may not
    /// survive a power loss. For `rekey`, which undoes what it wrote when it stops, the
    /// files are those it could not put back as they were (or, when it put every one
    /// back and could not put that on disk, every one it touched).
    #[error(
        "{} written, then {failed} was not{}",
        and_list(.written.iter(), "was", "were"),
        not_durable_note(.not_durable)
    )]
    PartWay {
        /// The files written, in order.
        written: NonEmptyVec<RelPath>,
        /// The file that was not.
        failed: RelPath,
        /// Why.
        #[source]
        cause: Box<ShelfError>,
        /// Why putting the files written on disk failed, when it did.
        not_durable: Option<PersistProblem>,
        /// Whether the run was an edit (`rekey`) that stopped and could not put back
        /// every file it had written: the files listed are those not put back. False
        /// for `new` and `init`, which undo nothing.
        undo_failed: bool,
    } => [by part_way_class(cause, not_durable, undo_failed)],
    /// A run of writes wrote every file, and then putting them on disk failed. The
    /// files are there, each whole, and are not removed; a power loss may lose them.
    /// For `rekey`, which also removes a file, the removed file is named too: it may
    /// come back.
    #[error(
        "{} written whole and left in place, but could not be put on disk: a power loss may lose what was written",
        and_list(.files.iter(), "was", "were")
    )]
    NotDurable {
        /// The files written, in order.
        files: NonEmptyVec<RelPath>,
        /// Why they could not be put on disk.
        #[source]
        cause: PersistProblem,
    } => Failed,
}
}

/// Why the files a run wrote could not be put on disk ([`FileSync::persist`]
/// failed): the adapter's own error is kept as the source, as
/// [`ShelfError::Port`] keeps one.
///
/// [`FileSync::persist`]: super::ports::FileSync::persist
#[derive(Debug, Error)]
#[error("the {} port failed", ShelfPort::FileSync)]
pub struct PersistProblem {
    /// The adapter's error.
    #[source]
    source: Box<dyn std::error::Error + Send + Sync>,
}

impl PersistProblem {
    /// The problem a failure of the port is.
    pub(super) fn of(source: impl std::error::Error + Send + Sync + 'static) -> Self {
        Self {
            source: Box::new(source),
        }
    }

    /// The adapter's error with the reasons under it, as one line (`a: b: c`).
    pub fn reason(&self) -> String {
        let mut text = self.source.to_string();
        let mut source = self.source.source();
        while let Some(cause) = source {
            text.push_str(": ");
            text.push_str(&cause.to_string());
            source = cause.source();
        }
        text
    }
}

/// What a message adds when putting the files written on disk failed too, or
/// nothing.
fn not_durable_note(problem: &Option<PersistProblem>) -> String {
    match problem {
        Some(problem) => format!(
            "; putting what was written on disk failed too: {}",
            problem.reason()
        ),
        None => String::new(),
    }
}

/// One thing in the way of `init` ([`ShelfError::InTheWay`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Obstacle {
    /// Something is at a path it would write: a file, a directory, a link.
    There(RelPath),
    /// A file of a book already writes a key a document it makes would take.
    KeyTaken {
        /// The key.
        key: DocKey,
        /// The file that writes it.
        file: RelPath,
    },
}

impl std::fmt::Display for Obstacle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::There(path) => write!(f, "{path} is already there"),
            Self::KeyTaken { key, file } => write!(f, "{file} already writes the key {key}"),
        }
    }
}

/// The sentence of what is in the way: `a and b are already there; c already
/// writes the key k`.
fn in_the_way(obstacles: &NonEmptyVec<Obstacle>) -> String {
    let there: Vec<&RelPath> = obstacles
        .iter()
        .filter_map(|o| match o {
            Obstacle::There(path) => Some(path),
            Obstacle::KeyTaken { .. } => None,
        })
        .collect();
    let mut clauses = Vec::new();
    if !there.is_empty() {
        clauses.push(format!(
            "{} already there",
            and_list(there.into_iter(), "is", "are")
        ));
    }
    clauses.extend(obstacles.iter().filter_map(|o| match o {
        Obstacle::KeyTaken { .. } => Some(o.to_string()),
        Obstacle::There(_) => None,
    }));
    clauses.join("; ")
}

/// Each problem of a run, as the answer says them: `row 2: a; row 3: b`.
fn plan_problems(problems: &NonEmptyVec<PlanProblem>) -> String {
    listed(problems.iter(), Mark::Plain, Join::Semicolon)
}

/// Each fault of the rows of a run, as the answer says them: `row 2: a; row 5: b`.
fn row_faults(faults: &TwoOrMore<ShelfError>) -> String {
    listed(faults.iter(), Mark::Plain, Join::Semicolon)
}

/// `a is`, `a and b are`, `a, b and c are`.
fn and_list<T: std::fmt::Display>(items: impl Iterator<Item = T>, one: &str, many: &str) -> String {
    let items: Vec<T> = items.collect();
    let verb = match items.len() {
        0 => return String::new(),
        1 => one,
        _ => many,
    };
    format!("{} {verb}", listed(items, Mark::Plain, Join::And))
}

/// What kind of trouble an error is, for a surface to decide how to end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorClass {
    /// The request is wrong: what it names is not there or is not one thing, or the
    /// project's declaration of its books cannot be used.
    Request,
    /// A rule of the model refused the judgement; a person can set right what it
    /// names (a file, a link, an expiry).
    Refused,
    /// The run failed: a port could not do its work.
    Failed,
}

impl ErrorClass {
    /// How heavy the trouble is, the heavier the larger: a run that failed, then a
    /// request that is wrong, then a refusal. The one place the order is decided; the
    /// order of the type ([`Ord`]) reads it.
    pub fn severity(self) -> u8 {
        match self {
            Self::Failed => 3,
            Self::Request => 2,
            Self::Refused => 1,
        }
    }
}

/// By [`ErrorClass::severity`].
impl Ord for ErrorClass {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.severity().cmp(&other.severity())
    }
}

/// By [`ErrorClass::severity`], as [`Ord`].
impl PartialOrd for ErrorClass {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl ShelfError {
    /// The reference the error is about, when it is one that names nothing: no
    /// document, more than one, one with no identity that could be read, a book that is
    /// not declared, or a key no grammar accepts ([`ShelfError::NotFound`],
    /// [`ShelfError::Ambiguous`], [`ShelfError::NoIdentity`], [`ShelfError::UnknownBook`]
    /// when it was named by a reference, [`ShelfError::NotAKeyOf`],
    /// [`ShelfError::NotAKeyOfAnyBook`]); none for every other. The arms name every
    /// variant, with no catch-all, so an error added without a decision here does not
    /// build.
    pub fn reference(&self) -> Option<&Reference> {
        match self {
            Self::NotFound { reference }
            | Self::Ambiguous { reference, .. }
            | Self::NoIdentity { reference, .. }
            | Self::NotAKeyOf { reference, .. }
            | Self::NotAKeyOfAnyBook { reference } => Some(reference),
            Self::UnknownBook { reference, .. } => reference.as_ref(),
            // A reference that names a document with no text names one, so it is not here.
            Self::Schema(_)
            | Self::UnknownVocabulary { .. }
            | Self::NoText { .. }
            | Self::NotATag(_)
            | Self::Filter(_)
            | Self::Drop(_)
            | Self::SaidTwice { .. }
            | Self::Changed { .. }
            | Self::NotPending { .. }
            | Self::NothingToRevoke { .. }
            | Self::NotASuccessor { .. }
            | Self::Amend(_)
            | Self::NoAmendment { .. }
            | Self::NotInAmendment { .. }
            | Self::AmendmentUntold { .. }
            | Self::NotApproved { .. }
            | Self::NextKey(_)
            | Self::ClaimKey(_)
            | Self::NewDoc(_)
            | Self::Plan(_)
            | Self::Rows(_)
            | Self::NameOutsideLink { .. }
            | Self::Stuck { .. }
            | Self::EmptyName
            | Self::EntryTwice { .. }
            | Self::ItemOfNoList { .. }
            | Self::EmptyItem { .. }
            | Self::FileTaken { .. }
            | Self::NoFreeKey(_)
            | Self::InTheWay { .. }
            | Self::Overlapping { .. }
            | Self::NotACoverLink { .. }
            | Self::NewerInterpretation(_)
            | Self::NewerRecords(_)
            | Self::SameMeaningRefused(_)
            | Self::Withdraw(_)
            | Self::Refused(_)
            | Self::Decision(_)
            | Self::NotAdmitted(_)
            | Self::Unmet(_)
            | Self::SameMeaning(_)
            | Self::PlanDiffers(_)
            | Self::NotInForm { .. }
            | Self::Rekey(_)
            | Self::MovedRefused(_)
            | Self::MovedPrefixRefused(_)
            | Self::Port { .. }
            | Self::StoreRefused(_)
            | Self::NoDeclaration { .. }
            | Self::Value(_)
            | Self::NotDurable { .. }
            | Self::PartWay { .. }
            | Self::InRow { .. } => None,
        }
    }
}

/// The class of [`ShelfError::InRow`], from the field the declaration hands it.
fn cause_class(cause: &ShelfError) -> ErrorClass {
    cause.class()
}

/// The class of [`ShelfError::PartWay`], from the fields the declaration hands it.
fn part_way_class(
    cause: &ShelfError,
    not_durable: &Option<PersistProblem>,
    undo_failed: &bool,
) -> ErrorClass {
    // What was written could not be put on disk, or an edit could not put back what it
    // had written: the run failed, whatever stopped it, so a caller does not take it for
    // a request to mend and run again. Else the class is the cause's (a port that
    // failed, or a file that came to be at a path between the check and the write).
    if not_durable.is_some() || *undo_failed {
        ErrorClass::Failed
    } else {
        cause_class(cause)
    }
}

/// The class of one name of a move of a prefix that cannot be moved.
fn named_class(why: &NamedWhy) -> ErrorClass {
    match why {
        // The class of the rule's refusal, as for a move of one name.
        NamedWhy::Move(refusal) => moved_class(refusal),
        // No space has a name of the same form under the new prefix: the new prefix is
        // to mend.
        NamedWhy::Unbuildable { .. } => ErrorClass::Request,
        // Its adapter gave no answer: it cannot be told now, as for a move of one name
        // whose old name cannot be told.
        NamedWhy::NoAnswer { .. } => ErrorClass::Refused,
    }
}

/// The class of [`ShelfError::MovedPrefixRefused`], from the refusal the declaration
/// hands it.
fn prefix_class(refusal: &PrefixRefusal) -> ErrorClass {
    match refusal {
        // Nothing is under it: the prefix is wrong.
        PrefixRefusal::NothingUnder { .. } => ErrorClass::Request,
        // Names that cannot be moved: refused when any one of them is, else a request.
        PrefixRefusal::Names(names) => {
            if names
                .iter()
                .any(|named| named_class(&named.why) == ErrorClass::Refused)
            {
                ErrorClass::Refused
            } else {
                ErrorClass::Request
            }
        }
    }
}
