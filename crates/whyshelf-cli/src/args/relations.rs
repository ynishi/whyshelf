//! The relations among the arguments of a command that clap enforces and does not give
//! back, each stated once, beside the fields it relates, and said in the help of the
//! arguments it relates.
//!
//! What clap gives back, it is not asked twice:
//!
//! | what | stated by | enforced and said by |
//! |---|---|---|
//! | an argument or a group is required | `required` or a required `ArgGroup` | clap's usage and refusal; no clause |
//! | exactly one of two is given | a required `ArgGroup` of the two | the usage `<A\|B>` and clap's refusal; no clause |
//! | an argument conflicts with another | `conflicts_with` (`conflicts_with_all`) | clap's refusal, and `with_conflicts`, which appends "Not with …" to both arguments |
//! | an argument needs another, or is needed unless others are given (except `judge approve`, until #353) | a row of `relations!`, in the `Related` impl of the `Args` type that holds it | `WithRelations`: `apply` sets `requires` / `required_unless_present_any` and appends the clause |
//!
//! A relation names no command: it names the arguments of the type that holds it, by
//! their fields, and a group of that type by its id. The group's members are written
//! once, in the group; a row holds only its id, and `apply` reads the members from
//! the command.
//!
//! An `Args` type with relations is added to a command through `WithRelations`, so
//! every reader of the definition meets them, wherever the type is flattened or is a
//! subcommand's arguments.

use std::collections::BTreeSet;

use clap::{Arg, ArgMatches, Args, Command, FromArgMatches, Id};

/// What a relation names besides its argument.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Other {
    /// An argument, by its id (its field's name).
    Arg(&'static str),
    /// A group of the command, by its id. Its members are the group's own, written
    /// once in the group; the row does not repeat them.
    Group(&'static str),
}

/// A relation clap enforces and does not give back.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Relation {
    /// `arg` needs `other`.
    Needs {
        /// The argument that needs, by its id.
        arg: &'static str,
        /// What it needs.
        other: Other,
    },
    /// `arg` is needed unless one of `others` is given.
    NeededUnless {
        /// The argument that is needed, by its id.
        arg: &'static str,
        /// What makes it not needed.
        others: &'static [Other],
    },
}

/// The relations among the arguments an `Args` type adds, stated beside its fields.
pub(crate) trait Related: Args {
    /// The relations, in the order of their rows.
    const RELATIONS: &'static [Relation];
}

/// An `Args` type with its relations: adding it to a command adds its arguments and
/// sets their relations, wherever it is flattened or is a subcommand's arguments.
#[derive(Debug)]
pub(crate) struct WithRelations<T>(pub T);

impl<T: Related> Args for WithRelations<T> {
    fn group_id() -> Option<Id> {
        T::group_id()
    }

    fn augment_args(command: Command) -> Command {
        apply(T::augment_args(command), T::RELATIONS)
    }

    fn augment_args_for_update(command: Command) -> Command {
        apply(T::augment_args_for_update(command), T::RELATIONS)
    }
}

impl<T: FromArgMatches> FromArgMatches for WithRelations<T> {
    fn from_arg_matches(matches: &ArgMatches) -> Result<Self, clap::Error> {
        T::from_arg_matches(matches).map(Self)
    }

    fn from_arg_matches_mut(matches: &mut ArgMatches) -> Result<Self, clap::Error> {
        T::from_arg_matches_mut(matches).map(Self)
    }

    fn update_from_arg_matches(&mut self, matches: &ArgMatches) -> Result<(), clap::Error> {
        self.0.update_from_arg_matches(matches)
    }

    fn update_from_arg_matches_mut(&mut self, matches: &mut ArgMatches) -> Result<(), clap::Error> {
        self.0.update_from_arg_matches_mut(matches)
    }
}

/// Sets each relation (`requires`, `required_unless_present_any`) with clap's
/// `mut_arg` on the row's field id. It also appends the clause to the help, and to the
/// long help when that is set: "Needs --x." / "Needs one of --x, --y." / "Not needed
/// with --x or --y.". An option is named `--long`, a positional `<VALUE_NAME>`, read
/// off the argument. For `Other::Group(id)` it sets `requires(id)`, finds the group in
/// `command.get_groups()` by id and writes the clause from its `get_args()`, in order:
/// the members are the group's, written once. The group is there because it is a
/// struct attribute of the same `T`, added by `T::augment_args` before `apply`.
///
/// It checks no id itself: a field id is checked by the macro, a group id and an
/// attribute id by `the_definition_passes_clap_s_own_checks`.
fn apply(command: Command, relations: &[Relation]) -> Command {
    relations.iter().fold(command, apply_one)
}

/// One relation set on `command`.
fn apply_one(command: Command, relation: &Relation) -> Command {
    match *relation {
        Relation::Needs { arg, other } => {
            let names = names_of(&command, other);
            let said = match other {
                Other::Arg(_) => sentence("Needs", &names.join(", ")),
                Other::Group(_) => sentence("Needs one of", &names.join(", ")),
            };
            let id = id_of(other);
            edit(command, arg, |arg| with_clause(arg.requires(id), &said))
        }
        Relation::NeededUnless { arg, others } => {
            let names: Vec<String> = others
                .iter()
                .flat_map(|other| names_of(&command, *other))
                .collect();
            let said = sentence("Not needed with", &or_list(&names));
            let ids: Vec<&'static str> = others.iter().map(|other| id_of(*other)).collect();
            edit(command, arg, |arg| {
                with_clause(arg.required_unless_present_any(ids), &said)
            })
        }
    }
}

/// The id of what a relation names.
fn id_of(other: Other) -> &'static str {
    match other {
        Other::Arg(id) | Other::Group(id) => id,
    }
}

/// How `other` is named in a clause: an argument by itself, a group by its members, in
/// the group's order. An id that is not there gives no name, so no clause is written
/// for it (the help test fails on that).
fn names_of(command: &Command, other: Other) -> Vec<String> {
    match other {
        Other::Arg(id) => command
            .get_arguments()
            .filter(|arg| arg.get_id().as_str() == id)
            .map(name_of)
            .collect(),
        Other::Group(id) => command
            .get_groups()
            .filter(|group| group.get_id().as_str() == id)
            .flat_map(|group| group.get_args())
            .flat_map(move |member| {
                command
                    .get_arguments()
                    .filter(move |arg| arg.get_id() == member)
                    .map(name_of)
            })
            .collect(),
    }
}

/// How an argument is written in a command line: `--long`, `-s`, or `<VALUE_NAME>`
/// for a positional.
fn name_of(arg: &Arg) -> String {
    match (arg.get_long(), arg.get_short()) {
        (Some(long), _) => format!("--{long}"),
        (None, Some(short)) => format!("-{short}"),
        (None, None) => {
            let value = arg
                .get_value_names()
                .and_then(|names| names.first())
                .map_or_else(
                    || arg.get_id().as_str().to_uppercase(),
                    |name| name.as_str().to_owned(),
                );
            format!("<{value}>")
        }
    }
}

/// The names joined for "not needed with": `--x`, `--x or --y`, `--x, --y or --z`.
fn or_list(names: &[String]) -> String {
    match names.split_last() {
        None => String::new(),
        Some((last, [])) => last.clone(),
        Some((last, before)) => format!("{} or {last}", before.join(", ")),
    }
}

/// A sentence of a help: the words, the names they apply to, a full stop. Nothing when
/// there is no name to say.
fn sentence(words: &str, names: &str) -> String {
    if names.is_empty() {
        String::new()
    } else {
        format!("{words} {names}.")
    }
}

/// `arg` with `clause` ended on its help, and on its long help when that is set.
fn with_clause(arg: Arg, clause: &str) -> Arg {
    if clause.is_empty() {
        return arg;
    }
    let help = arg.get_help().map(ToString::to_string);
    let long = arg.get_long_help().map(ToString::to_string);
    let arg = arg.help(ended(help.as_deref(), clause));
    match long {
        Some(long) => arg.long_help(ended(Some(&long), clause)),
        None => arg,
    }
}

/// `text` with `clause` after it, as another sentence. clap's derive leaves the full
/// stop off a help of one line, so one is put back where the text has none.
fn ended(text: Option<&str>, clause: &str) -> String {
    match text.map(str::trim_end) {
        None | Some("") => clause.to_owned(),
        Some(text) if text.ends_with(['.', '!', '?']) => format!("{text} {clause}"),
        Some(text) => format!("{text}. {clause}"),
    }
}

/// `command` with the argument `id` changed by `change`. clap's `mut_arg` moves an
/// argument last, and positionals are numbered by place, so the positionals that came
/// after it are put back behind it, in their order.
fn edit(command: Command, id: &str, change: impl FnOnce(Arg) -> Arg) -> Command {
    let behind: Vec<String> = command
        .get_positionals()
        .skip_while(|arg| arg.get_id().as_str() != id)
        .skip(1)
        .map(|arg| arg.get_id().as_str().to_owned())
        .collect();
    behind
        .iter()
        .fold(command.mut_arg(id, change), |command, behind| {
            command.mut_arg(behind.as_str(), |arg| arg)
        })
}

/// Appends "Not with --x, --y." to every argument of every command that conflicts
/// with another: the union of `get_arg_conflicts_with` from both sides, the names in
/// the order of the definition (positionals first, then by `get_display_order()`, which
/// `mut_arg` leaves as it was). Called once, by `args::command()`.
pub(super) fn with_conflicts(command: Command) -> Command {
    // The ids each argument conflicts with, from either side.
    let mut pairs: BTreeSet<(String, String)> = BTreeSet::new();
    for arg in command.get_arguments() {
        for other in command.get_arg_conflicts_with(arg) {
            let (a, b) = (arg.get_id().as_str(), other.get_id().as_str());
            pairs.insert((a.to_owned(), b.to_owned()));
            pairs.insert((b.to_owned(), a.to_owned()));
        }
    }
    // The clause of each argument that has one, the others named in the definition's order.
    let mut in_order: Vec<&Arg> = command.get_arguments().collect();
    in_order.sort_by_key(|arg| {
        (
            !arg.is_positional(),
            arg.get_index(),
            arg.get_display_order(),
        )
    });
    let clauses: Vec<(String, String)> = command
        .get_arguments()
        .filter_map(|arg| {
            let names: Vec<String> = in_order
                .iter()
                .filter(|other| {
                    pairs.contains(&(
                        arg.get_id().as_str().to_owned(),
                        other.get_id().as_str().to_owned(),
                    ))
                })
                .map(|other| name_of(other))
                .collect();
            (!names.is_empty()).then(|| {
                (
                    arg.get_id().as_str().to_owned(),
                    sentence("Not with", &names.join(", ")),
                )
            })
        })
        .collect();
    let command = clauses.iter().fold(command, |command, (id, said)| {
        edit(command, id, |arg| with_clause(arg, said))
    });
    let subcommands: Vec<String> = command
        .get_subcommands()
        .map(|sub| sub.get_name().to_owned())
        .collect();
    subcommands.into_iter().fold(command, |command, name| {
        command.mut_subcommand(name, with_conflicts)
    })
}

/// A type that has relations, as `relations!` lists it for the tests.
#[cfg(test)]
pub(crate) struct RelatedType {
    /// The type's name.
    pub name: &'static str,
    /// Its rows.
    pub relations: &'static [Relation],
    /// Adds its arguments to a command, as `T::augment_args` does, with no relation set.
    pub augment: fn(Command) -> Command,
}

/// `relations! { T { field => needs other, field => needs group g, field => needed_unless [a, b] } … }`
/// expands to `impl Related for T`, with ids from `stringify!` of the fields, and to a
/// `const _` that touches each field it names on `T`, so a wrong field does not compile.
/// For the tests it also lists every type it was given, as `RELATED`.
macro_rules! relations {
    ($($type:ident { $($rows:tt)* })+) => {
        $( relations!(@rows $type [] [] $($rows)*); )+

        #[cfg(test)]
        pub(crate) const RELATED: &[$crate::args::relations::RelatedType] = &[
            $($crate::args::relations::RelatedType {
                name: stringify!($type),
                relations: <$type as $crate::args::relations::Related>::RELATIONS,
                augment: <$type as ::clap::Args>::augment_args,
            },)+
        ];
    };
    (@rows $type:ident [$($relation:tt)*] [$($touched:ident)*]
        $field:ident => needs group $group:ident $(, $($rest:tt)*)?) => {
        relations!(@rows $type
            [$($relation)*
                $crate::args::relations::Relation::Needs {
                    arg: stringify!($field),
                    other: $crate::args::relations::Other::Group(stringify!($group)),
                },
            ]
            [$($touched)* $field]
            $($($rest)*)?);
    };
    (@rows $type:ident [$($relation:tt)*] [$($touched:ident)*]
        $field:ident => needs $other:ident $(, $($rest:tt)*)?) => {
        relations!(@rows $type
            [$($relation)*
                $crate::args::relations::Relation::Needs {
                    arg: stringify!($field),
                    other: $crate::args::relations::Other::Arg(stringify!($other)),
                },
            ]
            [$($touched)* $field $other]
            $($($rest)*)?);
    };
    (@rows $type:ident [$($relation:tt)*] [$($touched:ident)*]
        $field:ident => needed_unless [$($other:ident),+ $(,)?] $(, $($rest:tt)*)?) => {
        relations!(@rows $type
            [$($relation)*
                $crate::args::relations::Relation::NeededUnless {
                    arg: stringify!($field),
                    others: &[$($crate::args::relations::Other::Arg(stringify!($other))),+],
                },
            ]
            [$($touched)* $field $($other)+]
            $($($rest)*)?);
    };
    (@rows $type:ident [$($relation:tt)*] [$($touched:ident)*]) => {
        impl $crate::args::relations::Related for $type {
            const RELATIONS: &'static [$crate::args::relations::Relation] = &[$($relation)*];
        }

        const _: fn(&$type) = |row| {
            $( let _field = &row.$touched; )*
        };
    };
}
pub(crate) use relations;

#[cfg(test)]
mod tests;
