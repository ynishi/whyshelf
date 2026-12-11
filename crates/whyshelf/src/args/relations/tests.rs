//! Tests of the relations: that the definition passes clap's own checks, that each
//! relation is said in the help of its arguments and enforced by the parser wherever its
//! type is mounted, and that the groups of exactly one of two refuse both and neither.
//!
//! The fixtures are built with clap's builder API, and the arguments of every test on
//! the real definition are made from the definition: none is written by hand.

use clap::error::ErrorKind;
use clap::{Arg, ArgAction, ArgGroup, ArgMatches, Command, CommandFactory};

use super::{Other, RelatedType, Relation, apply, name_of, with_conflicts};
use crate::args::{self, Cli};
use crate::books::args::RELATED;

/// A command of the definition, with the words that reach it.
type Found<'a> = (Vec<String>, &'a Command);

/// Every command of `root`, itself first, each with the words that reach it.
fn commands(root: &Command) -> Vec<Found<'_>> {
    let mut found: Vec<Found<'_>> = vec![(Vec::new(), root)];
    let mut next = 0;
    while next < found.len() {
        let (path, command) = found[next].clone();
        for sub in command.get_subcommands() {
            let mut deeper = path.clone();
            deeper.push(sub.get_name().to_owned());
            found.push((deeper, sub));
        }
        next += 1;
    }
    found
}

/// The argument of `command` with this id.
fn find<'a>(command: &'a Command, id: &str) -> Option<&'a Arg> {
    command
        .get_arguments()
        .find(|arg| arg.get_id().as_str() == id)
}

/// How an argument of `command` is written in a command line, as a clause names it.
fn written(command: &Command, id: &str) -> String {
    match find(command, id) {
        Some(arg) => name_of(arg),
        None => panic!("{id}: no such argument"),
    }
}

/// How a parse error names the argument `id`: an option by its `--long`, a positional
/// by its value name, which clap brackets as `<NAME>` or `[NAME]` by whether it is
/// required at that moment.
fn named_in_error(command: &Command, id: &str) -> String {
    written(command, id).trim_matches(['<', '>']).to_owned()
}

/// Whether `command` holds the arguments and the groups `raw` holds (the arguments of an
/// `Args` type on a command of its own), each as it is there: same id, same flag, same
/// requirement.
fn holds(command: &Command, raw: &Command) -> bool {
    raw.get_arguments().all(|arg| {
        find(command, arg.get_id().as_str()).is_some_and(|there| {
            there.get_long() == arg.get_long() && there.is_required_set() == arg.is_required_set()
        })
    }) && raw.get_groups().all(|group| {
        command
            .get_groups()
            .any(|there| there.get_id() == group.get_id())
    })
}

/// The commands of `all` that hold the arguments of a type that has relations.
fn mounts<'a>(related: &RelatedType, all: &[Found<'a>]) -> Vec<Found<'a>> {
    let raw = (related.augment)(Command::new(""));
    all.iter()
        .filter(|(_, command)| holds(command, &raw))
        .cloned()
        .collect()
}

/// The ids a relation names besides its argument: an argument, or the members of a
/// group, read from the group.
fn ids_of(command: &Command, other: &Other) -> Vec<String> {
    match other {
        Other::Arg(id) => vec![(*id).to_owned()],
        Other::Group(id) => command
            .get_groups()
            .filter(|group| group.get_id().as_str() == *id)
            .flat_map(|group| group.get_args().map(|member| member.as_str().to_owned()))
            .collect(),
    }
}

/// The ids a row of relations names, besides its argument, as one list.
fn all_ids(command: &Command, others: &[Other]) -> Vec<String> {
    others
        .iter()
        .flat_map(|other| ids_of(command, other))
        .collect()
}

/// What a row asks of two command lines: the ids the first gives (the relation does not
/// hold), the ids the second gives (it does), the ids neither may carry, and the ids
/// the error of the first must name.
///
/// When a required group of the command can be filled only with a member that conflicts
/// with the row's argument, clap does not ask for the row's other (it conflicts with the
/// argument that is there): the first line then gives that member too, and the parser
/// must refuse the two as a conflict, naming the row's argument (`conflict`).
struct Case {
    arg: String,
    without: Vec<String>,
    with: Vec<String>,
    avoid: Vec<String>,
    named: Vec<String>,
    conflict: bool,
}

/// Whether the arguments `a` and `b` of `command` conflict, said from either side.
fn conflicts(command: &Command, a: &str, b: &str) -> bool {
    let said = |x: &str, y: &str| {
        find(command, x).is_some_and(|arg| {
            command
                .get_arg_conflicts_with(arg)
                .iter()
                .any(|other| other.get_id().as_str() == y)
        })
    };
    said(a, b) || said(b, a)
}

/// A member of a required group of `command` that `arg` conflicts with, when every member
/// the command line may carry (not in `avoid`) conflicts with `arg`: the group can be
/// filled with nothing else. Read from the groups and the conflicts of the definition.
fn forced_conflict(command: &Command, arg: &str, avoid: &[String]) -> Option<String> {
    for group in command.get_groups().filter(|group| group.is_required_set()) {
        let members: Vec<&str> = group.get_args().map(|member| member.as_str()).collect();
        if members.contains(&arg) {
            continue;
        }
        let free: Vec<&str> = members
            .into_iter()
            .filter(|member| !avoid.iter().any(|held| held == member))
            .collect();
        if free.iter().all(|member| conflicts(command, arg, member))
            && let Some(first) = free.first()
        {
            return Some((*first).to_owned());
        }
    }
    None
}

/// The two command lines of a relation, made from it and from the command it is mounted
/// on.
fn case(command: &Command, relation: &Relation) -> Case {
    match relation {
        Relation::Needs { arg, other } => {
            let others = ids_of(command, other);
            let mut with = vec![(*arg).to_owned()];
            with.extend(others.first().cloned());
            let mut without = vec![(*arg).to_owned()];
            let forced = forced_conflict(command, arg, &others);
            let conflict = forced.is_some();
            without.extend(forced);
            Case {
                arg: (*arg).to_owned(),
                without,
                with,
                avoid: others.clone(),
                named: others,
                conflict,
            }
        }
        Relation::NeededUnless { arg, others } => {
            let others = all_ids(command, others);
            let mut avoid = vec![(*arg).to_owned()];
            avoid.extend(others.iter().cloned());
            Case {
                arg: (*arg).to_owned(),
                without: Vec::new(),
                with: others.first().cloned().into_iter().collect(),
                avoid,
                named: vec![(*arg).to_owned()],
                conflict: false,
            }
        }
    }
}

/// Whether an argument takes no value.
fn is_flag(arg: &Arg) -> bool {
    matches!(
        arg.get_action(),
        ArgAction::SetTrue | ArgAction::SetFalse | ArgAction::Count
    )
}

/// The words that give `arg` the value `value`.
fn tokens(arg: &Arg, value: &str) -> Vec<String> {
    if arg.is_positional() {
        return vec![value.to_owned()];
    }
    let long = arg.get_long().unwrap_or_else(|| arg.get_id().as_str());
    if is_flag(arg) {
        vec![format!("--{long}")]
    } else {
        vec![format!("--{long}"), value.to_owned()]
    }
}

/// A value the parser of `arg` reads: the first possible value there is, else the first
/// of a few words that it does not refuse.
fn value_for(definition: &Command, path: &[String], arg: &Arg) -> String {
    if let Some(value) = arg
        .get_possible_values()
        .iter()
        .find(|value| !value.is_hide_set())
    {
        return value.get_name().to_owned();
    }
    for candidate in ["DEC-1", "a.b", "x"] {
        let mut words = vec!["whyshelf".to_owned()];
        words.extend(path.iter().cloned());
        words.extend(tokens(arg, candidate));
        let refused = definition
            .clone()
            .try_get_matches_from(words)
            .err()
            .is_some_and(|error| {
                matches!(
                    error.kind(),
                    ErrorKind::ValueValidation | ErrorKind::InvalidValue
                )
            });
        if !refused {
            return candidate.to_owned();
        }
    }
    "x".to_owned()
}

/// What the rows of `Needs` of the types mounted on `command` add to `set`: for each
/// row, in order, whose argument is in the set, the row's other (for a group, its first
/// member that is not in `avoid` and conflicts with nothing in the set), unless it is
/// in `avoid`. One pass over a finite list that only adds, so it ends; one pass is
/// enough while no row's other is itself the argument of a row, and a row that chains
/// two deep makes the second command line of its case fail to parse, naming the row.
/// Read from `RELATED`: no row is written here.
fn close_under_needs(command: &Command, set: &mut Vec<String>, avoid: &[String]) {
    let has = |set: &[String], id: &str| set.iter().any(|held| held == id);
    for related in RELATED {
        let raw = (related.augment)(Command::new(""));
        if !holds(command, &raw) {
            continue;
        }
        for relation in related.relations {
            let Relation::Needs { arg, other } = relation else {
                continue;
            };
            if !has(set, arg) {
                continue;
            }
            let added = match other {
                Other::Arg(id) => Some((*id).to_owned()),
                Other::Group(_) => ids_of(command, other).into_iter().find(|member| {
                    !has(avoid, member) && !set.iter().any(|held| conflicts(command, held, member))
                }),
            };
            if let Some(id) = added
                && !has(avoid, &id)
                && !has(set, &id)
            {
                set.push(id);
            }
        }
    }
}

/// The command line that gives the arguments `given`, and every argument the command
/// requires besides, and one member of each group it requires that neither is in
/// `avoid` nor conflicts with what is given, and what the rows of `Needs` of the types
/// mounted on the command add to all of these ([`close_under_needs`]). Made from the
/// definition alone.
fn argv(definition: &Command, path: &[String], given: &[String], avoid: &[String]) -> Vec<String> {
    let mut command = definition;
    for word in path {
        command = match command.find_subcommand(word) {
            Some(sub) => sub,
            None => panic!("{path:?}: no such command"),
        };
    }
    let has = |set: &[String], id: &str| set.iter().any(|held| held == id);
    let mut set: Vec<String> = given.to_vec();
    for arg in command.get_arguments() {
        let id = arg.get_id().as_str();
        if arg.is_required_set() && !has(avoid, id) && !has(&set, id) {
            set.push(id.to_owned());
        }
    }
    for group in command.get_groups().filter(|group| group.is_required_set()) {
        let members: Vec<&str> = group.get_args().map(|member| member.as_str()).collect();
        if members.iter().any(|member| has(&set, member)) {
            continue;
        }
        let pick = members.iter().find(|member| {
            !has(avoid, member) && !set.iter().any(|held| conflicts(command, held, member))
        });
        if let Some(member) = pick {
            set.push((*member).to_owned());
        }
    }
    close_under_needs(command, &mut set, avoid);
    let mut words = vec!["whyshelf".to_owned()];
    words.extend(path.iter().cloned());
    // The positionals first: an option that takes several values would take them.
    let mut positional = Vec::new();
    let mut options = Vec::new();
    for arg in command.get_arguments() {
        if !has(&set, arg.get_id().as_str()) {
            continue;
        }
        let value = if is_flag(arg) {
            String::new()
        } else {
            value_for(definition, path, arg)
        };
        let made = tokens(arg, &value);
        if arg.is_positional() {
            positional.extend(made);
        } else {
            options.extend(made);
        }
    }
    words.extend(positional);
    words.extend(options);
    words
}

/// What the parser of the definition makes of `words`.
fn parse(definition: &Command, words: &[String]) -> Result<ArgMatches, clap::Error> {
    definition.clone().try_get_matches_from(words)
}

#[test]
fn the_definition_passes_clap_s_own_checks() {
    // Every group id, and every id an attribute or a group names (a `requires` set by
    // `apply` included), is an argument or a group that is there: the one check of
    // those ids.
    Cli::command().debug_assert();
    args::command().debug_assert();
}

/// The text a help gives of `arg`: its help, and its long help when it has one.
fn helps(arg: &Arg) -> Vec<String> {
    [arg.get_help(), arg.get_long_help()]
        .into_iter()
        .flatten()
        .map(ToString::to_string)
        .collect()
}

/// The clause a row of `T` ends the help of its argument with, made from the command
/// alone (the members of a group are read from it), and the id of that argument.
fn clause(command: &Command, relation: &Relation) -> (&'static str, String) {
    match relation {
        Relation::Needs {
            arg,
            other: Other::Arg(id),
        } => (*arg, format!("Needs {}.", written(command, id))),
        Relation::Needs {
            arg,
            other: other @ Other::Group(_),
        } => {
            let members: Vec<String> = ids_of(command, other)
                .iter()
                .map(|member| written(command, member))
                .collect();
            (*arg, format!("Needs one of {}.", members.join(", ")))
        }
        Relation::NeededUnless { arg, others } => {
            let names: Vec<String> = all_ids(command, others)
                .iter()
                .map(|id| written(command, id))
                .collect();
            let said = match names.split_last() {
                Some((last, before)) if !before.is_empty() => {
                    format!("{} or {last}", before.join(", "))
                }
                Some((last, _)) => last.clone(),
                None => String::new(),
            };
            (*arg, format!("Not needed with {said}."))
        }
    }
}

/// `help` without the clause of conflicts that `with_conflicts` puts last, if it has one:
/// the last sentence, when it starts `Not with `.
fn before_conflicts(help: &str) -> &str {
    match help.rfind("Not with ") {
        Some(at) if help[at..].matches('.').count() == 1 && help[at..].ends_with('.') => {
            help[..at].trim_end()
        }
        _ => help,
    }
}

/// The relations of a type on one command, as the clauses the help of each argument says,
/// in the order of the rows: the id of the argument, and its clauses.
fn clauses_by_argument(command: &Command, relations: &[Relation]) -> Vec<(&'static str, String)> {
    let mut by_argument: Vec<(&'static str, Vec<String>)> = Vec::new();
    for relation in relations {
        let (arg, said) = clause(command, relation);
        match by_argument.iter_mut().find(|(id, _)| *id == arg) {
            Some((_, clauses)) => clauses.push(said),
            None => by_argument.push((arg, vec![said])),
        }
    }
    by_argument
        .into_iter()
        .map(|(arg, clauses)| (arg, clauses.join(" ")))
        .collect()
}

/// The relations of each type that has them come right before the optional last clause
/// of conflicts of the help, and of the long help when it is set, of their argument, on
/// every command that holds the arguments of the type.
fn rows_end_the_help(related: &RelatedType, all: &[Found<'_>]) {
    let held = mounts(related, all);
    assert!(
        !held.is_empty(),
        "{}: no command holds its arguments",
        related.name
    );
    for (path, command) in held {
        for (arg, said) in clauses_by_argument(command, related.relations) {
            let Some(there) = find(command, arg) else {
                panic!("{path:?}: {arg} is not there");
            };
            let all_helps = helps(there);
            assert!(!all_helps.is_empty(), "{path:?}: {arg} has no help");
            for help in all_helps {
                let body = before_conflicts(&help);
                assert!(
                    body.ends_with(&said),
                    "{}: {path:?}: `{help}` does not end with `{said}` before its conflicts",
                    related.name
                );
            }
        }
    }
}

#[test]
fn the_help_of_an_argument_ends_with_each_of_its_relations() {
    let definition = args::command();
    let all = commands(&definition);
    for related in RELATED {
        rows_end_the_help(related, &all);
    }
    clauses_of_the_fixture();

    // Every pair of arguments that conflict is named in the help of each.
    for (path, command) in &all {
        for arg in command.get_arguments() {
            for other in command.get_arg_conflicts_with(arg) {
                let name = name_of(other);
                let helps = helps(arg);
                assert!(
                    !helps.is_empty() && helps.iter().all(|help| help.contains(&name)),
                    "{path:?}: `{}` does not name `{name}`: {helps:?}",
                    arg.get_id()
                );
            }
        }
    }
}

/// The relations of the fixture.
const ROWS: &[Relation] = &[
    Relation::Needs {
        arg: "delta",
        other: Other::Arg("alpha"),
    },
    Relation::Needs {
        arg: "delta",
        other: Other::Arg("gamma"),
    },
    Relation::Needs {
        arg: "eps",
        other: Other::Group("g"),
    },
    Relation::NeededUnless {
        arg: "gamma",
        others: &[Other::Arg("alpha"), Other::Arg("beta")],
    },
    Relation::NeededUnless {
        arg: "zeta",
        others: &[Other::Arg("alpha"), Other::Arg("beta"), Other::Arg("eps")],
    },
];

/// A command with every form of argument a clause names: an option, a positional with
/// a value name, a group, one of them with a long help, and a conflict.
fn fixture() -> Command {
    Command::new("fixture")
        .arg(Arg::new("alpha").long("alpha").help("The alpha."))
        .arg(Arg::new("beta").long("beta").help("The beta"))
        .arg(Arg::new("gamma").value_name("GAMMA").help("The gamma"))
        .arg(Arg::new("omega").value_name("OMEGA").help("The omega."))
        .arg(
            Arg::new("delta")
                .long("delta")
                .help("The delta.")
                .long_help("The delta, long."),
        )
        .arg(
            Arg::new("eps")
                .long("eps")
                .help("The eps")
                .conflicts_with_all(["delta", "zeta"]),
        )
        .arg(Arg::new("zeta").long("zeta").help("The zeta"))
        .group(ArgGroup::new("g").args(["alpha", "beta"]))
}

/// The help and the long help of the fixture's argument `id`.
fn fixture_helps(command: &Command, id: &str) -> (String, Option<String>) {
    let Some(arg) = find(command, id) else {
        panic!("{id}: no such argument");
    };
    (
        arg.get_help().map(ToString::to_string).unwrap_or_default(),
        arg.get_long_help().map(ToString::to_string),
    )
}

/// The clause of each form, on the fixture, through `apply` and `with_conflicts`: an
/// option is `--long`, a positional `<VALUE_NAME>`; one other, two, three, a group; the
/// help and the long help; a conflict said on both sides.
fn clauses_of_the_fixture() {
    let command = with_conflicts(apply(fixture(), ROWS));
    let said = |id: &str| fixture_helps(&command, id);

    // An option is `--long`, a positional `<VALUE_NAME>`; a stop is put where the help
    // has none; the long help ends the same way.
    assert_eq!(
        said("delta"),
        (
            "The delta. Needs --alpha. Needs <GAMMA>. Not with --eps.".to_owned(),
            Some("The delta, long. Needs --alpha. Needs <GAMMA>. Not with --eps.".to_owned())
        )
    );
    // A group is named by its members, in its order.
    assert_eq!(
        said("eps").0,
        "The eps. Needs one of --alpha, --beta. Not with --delta, --zeta."
    );
    // One other, then two, then three.
    assert_eq!(
        said("gamma").0,
        "The gamma. Not needed with --alpha or --beta."
    );
    assert_eq!(
        said("zeta").0,
        "The zeta. Not needed with --alpha, --beta or --eps. Not with --eps."
    );
    // An argument no relation names is left as it is.
    assert_eq!(said("alpha").0, "The alpha.");

    let positionals: Vec<&str> = command
        .get_positionals()
        .map(|arg| arg.get_id().as_str())
        .collect();
    // A positional that is changed keeps its place among the positionals.
    assert_eq!(positionals, ["gamma", "omega"]);
}

/// Each row of a type is enforced by the parser on every command that holds the arguments
/// of the type: the first command line leaves the row's other out and fails naming it,
/// the second gives it and parses.
fn rows_are_enforced(related: &RelatedType, definition: &Command, all: &[Found<'_>]) {
    let held = mounts(related, all);
    assert!(
        !held.is_empty(),
        "{}: no command holds its arguments",
        related.name
    );
    for (path, command) in held {
        for relation in related.relations {
            let case = case(command, relation);
            let row = format!("{} {relation:?} at {path:?}", related.name);

            let words = argv(definition, &path, &case.without, &case.avoid);
            let error = match parse(definition, &words) {
                Ok(_) => panic!("{row}: {words:?} parses"),
                Err(error) => error,
            };
            let text = error.to_string();
            if case.conflict {
                // The group can be filled only with an argument that conflicts with the
                // row's: the parser refuses the two, naming the row's argument.
                assert_eq!(
                    error.kind(),
                    ErrorKind::ArgumentConflict,
                    "{row}: {words:?}: {error}"
                );
                assert!(
                    text.contains(&named_in_error(command, &case.arg)),
                    "{row}: {words:?}: the error does not name {}: {text}",
                    case.arg
                );
            } else {
                assert_eq!(
                    error.kind(),
                    ErrorKind::MissingRequiredArgument,
                    "{row}: {words:?}: {error}"
                );
                assert!(
                    case.named
                        .iter()
                        .any(|id| text.contains(&named_in_error(command, id))),
                    "{row}: {words:?}: the error does not name {:?}: {text}",
                    case.named
                );
            }

            let words = argv(definition, &path, &case.with, &[]);
            if let Err(error) = parse(definition, &words) {
                panic!("{row}: {words:?} does not parse: {error}");
            }
        }
    }
}

#[test]
fn a_relation_is_enforced_by_the_parser_wherever_its_type_is_mounted() {
    let definition = args::command();
    let all = commands(&definition);
    for related in RELATED {
        rows_are_enforced(related, &definition, &all);
    }
}

#[test]
fn the_exactly_one_of_two_groups_refuse_both_and_neither() {
    let definition = args::command();
    // The required groups of two members, found by walking the definition: none is named.
    let mut found = 0;
    for (path, command) in commands(&definition) {
        let required: Vec<Vec<String>> = command
            .get_groups()
            .filter(|group| group.is_required_set() && group.get_args().count() == 2)
            .map(|group| group.get_args().map(|id| id.as_str().to_owned()).collect())
            .collect();
        for members in &required {
            found += 1;

            let neither = argv(&definition, &path, &[], members);
            match parse(&definition, &neither) {
                Ok(_) => panic!("{path:?}: {neither:?} parses"),
                Err(error) => assert_eq!(
                    error.kind(),
                    ErrorKind::MissingRequiredArgument,
                    "{path:?}: {neither:?}: {error}"
                ),
            }

            let both = argv(&definition, &path, members, &[]);
            match parse(&definition, &both) {
                Ok(_) => panic!("{path:?}: {both:?} parses"),
                Err(error) => assert_eq!(
                    error.kind(),
                    ErrorKind::ArgumentConflict,
                    "{path:?}: {both:?}: {error}"
                ),
            }

            for member in members {
                let alone = argv(&definition, &path, std::slice::from_ref(member), &[]);
                if let Err(error) = parse(&definition, &alone) {
                    panic!("{path:?}: {alone:?} does not parse: {error}");
                }
            }
        }
    }
    assert!(found > 0, "no required group of two members is defined");
}
