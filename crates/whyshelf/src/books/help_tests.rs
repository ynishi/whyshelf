//! Tests of the helps and the long texts of the commands: each value or form they say
//! is the wording kept beside the code that decides it, the usage keeps its value
//! names, a mark is one constant the parsers and the helps read, and no help or long
//! text states an exit (but `--exit-code` and `fmt --check`) or a key of its answer.

use std::collections::BTreeSet;
use std::str::FromStr;

use clap::Command;
use serde_json::Value;
use whyshelf_core::app::shelf::{EntryInput, LIST_MARK, RUN_ORDER};
use whyshelf_core::domain::hash::SCHEME;
use whyshelf_core::domain::shelf::build::{NEXT_KEY_SAID, NEXT_KEY_TRIES, doc_file_said};
use whyshelf_core::domain::shelf::change_gate::{WITHIN_KEY, reference_words_said};
use whyshelf_core::domain::shelf::doc::{FALSE_WORD, TRUE_WORD};
use whyshelf_core::domain::shelf::lookup::reference_forms;
use whyshelf_core::domain::shelf::order::UPSTREAM_FIRST;
use whyshelf_infra::shelf::PROJECT_ROOT_SAID;
use whyshelf_infra::shelf::init::Template;
use whyshelf_infra::shelf::state::DEFAULT_UNTIL;
use whyshelf_infra::shelf::system::{NO_OFFSET, time_forms};

use super::args::{
    BOOK_LINK_MARK, BookLink, ITEM_MARK, NAME_VALUE_MARK, TITLE_ENTRY, TimeArg, book_link_shape,
    declared, item_shape, name_value_shape, new_request, split_name_value,
};
use super::new_lines::STDIN_PATH;
use super::output::{GuideTopic, schemas};
use crate::args::command;

/// The command at `path` (the names of its commands, one after another) of `root`.
fn find<'a>(root: &'a Command, path: &[&str]) -> &'a Command {
    path.iter().fold(root, |command, name| {
        command
            .find_subcommand(name)
            .unwrap_or_else(|| panic!("no command {path:?}"))
    })
}

/// The help of the argument `id` of the command at `path` says every one of `needles`,
/// and, set by an expression, it has no long help beside it.
fn says(path: &[&str], id: &str, needles: &[&str]) {
    let root = command();
    let argument = find(&root, path)
        .get_arguments()
        .find(|argument| argument.get_id().as_str() == id)
        .unwrap_or_else(|| panic!("{path:?} has no argument {id}"));
    let help = argument
        .get_help()
        .unwrap_or_else(|| panic!("{path:?} {id}: no help"))
        .to_string();
    for needle in needles {
        assert!(
            help.contains(needle),
            "{path:?} {id}: `{needle}` is not in\n{help}"
        );
    }
    assert!(
        argument.get_long_help().is_none(),
        "{path:?} {id}: a long help beside the help"
    );
}

#[test]
fn each_value_a_help_says_is_the_wording_beside_its_decider() {
    let forms = reference_forms();
    let forms = forms.as_str();
    // The forms of a reference, wherever one is asked.
    for path in [&["get"][..], &["trace"], &["diff"]] {
        says(path, "reference", &[forms]);
    }
    says(&["reach"], "references", &[forms]);
    says(&["impact"], "within", &[forms]);
    says(&["rekey"], "reference", &[forms]);
    // The documents a verb judges, and the order they are judged in.
    for verb in ["approve", "deny", "deprecate", "retire", "revoke"] {
        says(&["judge", verb], "references", &[forms, RUN_ORDER]);
    }
    // An approval may be a run of a rule, which takes its documents in its own order:
    // said once, in the help of the documents, and in no help of the two rules.
    let run = format!("A run of --stale or --pending takes its documents {UPSTREAM_FIRST}");
    says(&["judge", "approve"], "references", &[&run]);
    // The file of a key and the next key.
    let file = doc_file_said();
    says(&["rekey"], "key", &[NEXT_KEY_SAID, &file]);
    says(
        &["new"],
        "key",
        &[NEXT_KEY_SAID, &file, &NEXT_KEY_TRIES.to_string()],
    );
    // A time, in the one form wherever one is asked.
    let times = time_forms();
    says(&["stats"], "since", &[&times, NO_OFFSET]);
    says(&["judge", "approve"], "until", &[&times, NO_OFFSET]);
    for rule in ["stale", "pending"] {
        let root = command();
        let help = find(&root, &["judge", "approve"])
            .get_arguments()
            .find(|argument| argument.get_id().as_str() == rule)
            .and_then(|argument| argument.get_help())
            .map(ToString::to_string)
            .unwrap_or_else(|| panic!("no help of --{rule}"));
        assert!(
            !help.contains(UPSTREAM_FIRST),
            "--{rule} says the order:\n{help}"
        );
    }
    // The marks of an entry, the truth values, the standard input.
    let entry = name_value_shape("entry", "value");
    let item = item_shape("entry", "item");
    let list = LIST_MARK.to_string();
    says(
        &["new"],
        "entries",
        &[&entry, &item, &list, TRUE_WORD, FALSE_WORD],
    );
    says(
        &["new"],
        "title",
        &[TITLE_ENTRY, &NAME_VALUE_MARK.to_string()],
    );
    says(&["new"], "from", &[STDIN_PATH]);
    says(&["status"], "wheres", &[&NAME_VALUE_MARK.to_string()]);
    // A link of a book.
    let link = book_link_shape();
    says(&["cover"], "link", &[&link]);
    // The key of the trailer and how its value is split.
    let words = reference_words_said();
    says(&["gate"], "within", &[WITHIN_KEY, &words]);
    // The ends a change takes when they are left out.
    says(&["impact"], "until", &[DEFAULT_UNTIL]);
    says(&["impact"], "after", &[PROJECT_ROOT_SAID]);
    // The scheme of a hash, the default template and the default topic.
    says(&["judge", "same"], "from", &[SCHEME]);
    says(&["init"], "template", &[Template::default().name()]);
    says(&["guide"], "topic", &[&GuideTopic::default().name()]);
}

#[test]
fn the_usage_lines_keep_their_value_names() {
    let root = command();
    for (path, line) in [
        (&["status"][..], "--where <FIELD=VALUE>"),
        (&["cover"], "--link <BOOK.LINK>"),
    ] {
        let mut shown = find(&root, path).clone();
        let help = shown.render_long_help().to_string();
        assert!(help.contains(line), "{path:?}: `{line}` is not in\n{help}");
    }
}

/// The commands under `command`, each with its path, `command` itself left out.
fn commands_under(command: &Command, path: &[String]) -> Vec<(Vec<String>, Command)> {
    let mut found = Vec::new();
    for sub in command.get_subcommands() {
        let mut here = path.to_vec();
        here.push(sub.get_name().to_owned());
        found.extend(commands_under(sub, &here));
        found.push((here, sub.clone()));
    }
    found
}

/// Every name a property of a schema has, and every word a field of it takes.
fn keys_of(schema: &Value, found: &mut BTreeSet<String>) {
    match schema {
        Value::Object(object) => {
            if let Some(Value::Object(properties)) = object.get("properties") {
                found.extend(properties.keys().cloned());
            }
            if let Some(Value::Array(words)) = object.get("enum") {
                found.extend(words.iter().filter_map(Value::as_str).map(str::to_owned));
            }
            if let Some(Value::String(word)) = object.get("const") {
                found.insert(word.clone());
            }
            for value in object.values() {
                keys_of(value, found);
            }
        }
        Value::Array(items) => {
            for item in items {
                keys_of(item, found);
            }
        }
        _ => {}
    }
}

/// The keys and the words of the answers of the command at `path`: of every answer its
/// declaration says a command at or under it gives (its own and those its flags ask
/// for, the answers of its verbs, and, for a verb that answers as its command does,
/// the answer of its command), as the schemas show them.
///
/// A word that is the name of a command of the definition is no key told apart from
/// the command (a text names `check` as the command it is), and the two entries `id`
/// and `key`, which `fmt --drop` refuses, are named by the help of `--drop` as the
/// entries they are: neither is looked for.
fn keys_of_answers(path: &[String], commands: &BTreeSet<String>) -> BTreeSet<String> {
    let schemas = schemas().unwrap().outputs;
    let mut found = BTreeSet::new();
    for answer in declared().unwrap().outputs {
        if answer.given_by.iter().any(|by| by.starts_with(path)) {
            keys_of(&schemas[answer.key.as_str()], &mut found);
        }
    }
    found.retain(|key| !commands.contains(key));
    if path == ["fmt"] {
        found.retain(|key| key != "id" && key != "key");
    }
    found
}

/// The words a text names between backticks as a key could be named: the whole of
/// each span, and, for a span that is a dot and one word (`.text`, the way a key of
/// an answer is written for `jq`), the word. A span with a dot or `::` inside
/// (`user.name`, `domain::shelf::within`), a flag, a path or a shape is one name of
/// something else, and is looked at whole only.
fn named_between_backticks(text: &str) -> BTreeSet<String> {
    let mut named = BTreeSet::new();
    for (piece, span) in text.split('`').enumerate() {
        // The odd pieces are the ones between a pair of backticks.
        if piece % 2 == 0 || span.is_empty() {
            continue;
        }
        named.insert(span.to_owned());
        if let Some(word) = span.strip_prefix('.')
            && !word.is_empty()
            && word.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            named.insert(word.to_owned());
        }
    }
    named
}

#[test]
fn no_help_or_long_doc_states_an_exit_or_a_key_of_its_answer() {
    let root = command();
    let commands: BTreeSet<String> = commands_under(&root, &[])
        .into_iter()
        .map(|(path, _)| path[path.len() - 1].clone())
        .collect();
    let mut checked = 0;
    for (path, sub) in commands_under(&root, &[]) {
        let keys = keys_of_answers(&path, &commands);
        let mut texts: Vec<(String, String, bool)> = Vec::new();
        for text in [sub.get_about(), sub.get_long_about()]
            .into_iter()
            .flatten()
        {
            texts.push((format!("{path:?}"), text.to_string(), false));
        }
        for argument in sub.get_arguments() {
            // The flags that say their exit, and nothing else does.
            let id = argument.get_id().as_str();
            let may_say_exit = id == "exit_code" || (path == ["fmt"] && id == "check");
            for text in [argument.get_help(), argument.get_long_help()]
                .into_iter()
                .flatten()
            {
                texts.push((format!("{path:?} {id}"), text.to_string(), may_say_exit));
            }
        }
        for (place, text, may_say_exit) in texts {
            checked += 1;
            if !may_say_exit {
                assert!(
                    !text.to_lowercase().contains("exit"),
                    "{place} states an exit:\n{text}"
                );
            }
            for word in named_between_backticks(&text) {
                assert!(
                    !keys.contains(&word),
                    "{place} names `{word}`, a key of its answer:\n{text}"
                );
            }
        }
    }
    assert!(checked > 100, "{checked} texts were read");
}

#[test]
fn the_marks_are_one_constant_each_that_the_parsers_and_the_helps_read() {
    // An entry is split at the first mark, and its shape is written with it.
    assert_eq!(
        split_name_value(&format!("a{NAME_VALUE_MARK}b{NAME_VALUE_MARK}c")),
        Some(("a", format!("b{NAME_VALUE_MARK}c").as_str()))
    );
    assert_eq!(split_name_value("ab"), None);

    // A request reads the marks, and refuses in the same words.
    let one = |entries: &[&str]| {
        new_request(
            "note",
            None,
            None,
            entries.iter().map(|entry| (*entry).to_owned()).collect(),
            None,
        )
    };
    let request = one(&[
        &format!("a{NAME_VALUE_MARK}b"),
        &format!("c{ITEM_MARK}{NAME_VALUE_MARK}d"),
    ])
    .unwrap();
    assert!(matches!(
        request.entries.as_slice(),
        [(name, EntryInput::Text(value))] if name == "a" && value == "b"
    ));
    assert_eq!(request.items, [("c".to_owned(), "d".to_owned())]);
    let refused = one(&["nothing"]).unwrap_err();
    assert!(
        refused.contains(&name_value_shape("entry", "value"))
            && refused.contains(&item_shape("entry", "item")),
        "{refused}"
    );
    let refused = one(&[&format!("{ITEM_MARK}{NAME_VALUE_MARK}d")]).unwrap_err();
    assert!(refused.contains("names no entry"), "{refused}");
    let titled = new_request("note", Some("t".to_owned()), None, vec![], None).unwrap();
    assert_eq!(titled.entries[0].0, TITLE_ENTRY);

    // A link of a book is split at its mark, and refused in the shape's words.
    let link: BookLink = format!("note{BOOK_LINK_MARK}see").parse().unwrap();
    assert_eq!((link.book.as_str(), link.link.as_str()), ("note", "see"));
    let refused = BookLink::from_str("note").unwrap_err();
    assert!(refused.contains(&book_link_shape()), "{refused}");

    // A time typed is kept as typed, and refused when it is no time.
    let time = TimeArg::from_str("2026-12-31").unwrap();
    assert_eq!(time.text(), "2026-12-31");
    assert!(TimeArg::from_str("never").is_err());
}

/// The manual and the README list no keys of an answer by hand: outside the sections
/// written between the marks `<!-- whyshelf:… -->`, no text in backticks holds `{"`,
/// the form a hand list of keys takes. The shape of every answer is what
/// `whyshelf schema` gives.
#[test]
fn the_manual_and_the_readme_list_no_keys_of_an_answer() {
    let workspace = whyshelf_test_support::workspace();
    for file in ["crates/whyshelf/src/lib.rs", "README.md"] {
        let text = whyshelf_test_support::read(&workspace.join(file));
        // The text outside the written sections: each, from its open mark to the end
        // of its close mark, is left out.
        let mut outside = String::new();
        let mut rest = text.as_str();
        while let Some(open) = rest.find("<!-- whyshelf:") {
            outside.push_str(&rest[..open]);
            let section = &rest[open..];
            let close = section
                .find("<!-- /whyshelf:")
                .unwrap_or_else(|| panic!("{file}: a written section is not closed"));
            let end = section[close..]
                .find("-->")
                .unwrap_or_else(|| panic!("{file}: a close mark does not end"));
            rest = &section[close + end + "-->".len()..];
        }
        outside.push_str(rest);
        // A text in backticks is every other piece between two backticks.
        let quoted: Vec<&str> = outside
            .split('`')
            .skip(1)
            .step_by(2)
            .filter(|piece| piece.contains("{\""))
            .collect();
        assert!(
            quoted.is_empty(),
            "{file} lists keys of an answer by hand: {quoted:?}"
        );
    }
}

/// The manual and the README state an exit status by its number only in two sections,
/// each named: the table of the statuses (`whyshelf:exit-statuses`, written from the
/// code) and the list of the commands (`whyshelf:commands`, whose helps of
/// `--exit-code` and `fmt --check` say when they count). Every other text is read, the
/// other written sections and the code blocks among it: a run of words such as
/// `exit 2`, `exits with 1`, `exit status of 3`, `status 0` or `returns 1`, or a line
/// of a hand table that starts `| 3 |`, is a status written by hand. A status said in
/// words (`ends with three`, `exits non-zero`) is not seen; a review reads for it.
#[test]
fn the_manual_and_the_readme_state_exit_statuses_only_in_their_table() {
    const SKIPPED: [&str; 2] = ["exit-statuses", "commands"];
    const NUMBERS: [&str; 4] = ["0", "1", "2", "3"];
    let workspace = whyshelf_test_support::workspace();
    // Each file, whether its text is the `//!` lines of a crate's doc, and how many
    // of each skipped section it holds, so a section cannot leave and take the rule
    // with it.
    for (file, in_doc_lines, held) in [
        ("crates/whyshelf/src/lib.rs", true, [1, 1]),
        ("README.md", false, [0, 1]),
    ] {
        let text = whyshelf_test_support::read(&workspace.join(file));
        let lines: Vec<&str> = if in_doc_lines {
            text.lines()
                .filter_map(|line| line.strip_prefix("//!"))
                .map(|line| line.strip_prefix(' ').unwrap_or(line))
                .collect()
        } else {
            text.lines().collect()
        };
        // The lines read: those outside the skipped sections, a fence of a code block
        // taken out (what the block holds is read as text, each fence a break).
        let mut found = [0; 2];
        let mut inside: Option<usize> = None;
        let mut read: Vec<&str> = Vec::new();
        for line in lines {
            let trimmed = line.trim();
            if let Some(at) = inside {
                if trimmed == format!("<!-- /whyshelf:{} -->", SKIPPED[at]) {
                    inside = None;
                }
                continue;
            }
            if let Some(at) = SKIPPED
                .iter()
                .position(|name| trimmed == format!("<!-- whyshelf:{name} -->"))
            {
                found[at] += 1;
                inside = Some(at);
                continue;
            }
            read.push(if trimmed.starts_with("```") { "" } else { line });
        }
        assert!(inside.is_none(), "{file}: a written section is not closed");
        assert_eq!(
            found, held,
            "{file}: the sections {SKIPPED:?} are not there as many times as held"
        );
        let mut stated: Vec<String> = Vec::new();
        for paragraph in read.split(|line| line.trim().is_empty()) {
            // A line of a hand table, by the number in its first cell.
            for line in paragraph {
                let cells: Vec<&str> = line.trim().split('|').map(str::trim).collect();
                if line.trim().starts_with('|') && cells.len() > 1 && NUMBERS.contains(&cells[1]) {
                    stated.push(line.trim().to_owned());
                }
            }
            // The words of the paragraph, its lines joined (a status may be split over
            // two) and every text in backticks taken out (`--exit-code`, `status`).
            let joined = paragraph.join(" ");
            let unquoted: Vec<&str> = joined.split('`').step_by(2).collect();
            let words: Vec<String> = unquoted
                .join(" ")
                .split(|c: char| !c.is_ascii_alphanumeric())
                .filter(|word| !word.is_empty())
                .map(str::to_lowercase)
                .collect();
            let one_of = |at: usize, these: &[&str]| {
                words
                    .get(at)
                    .is_some_and(|word| these.contains(&word.as_str()))
            };
            for (at, word) in words.iter().enumerate() {
                let mut next = at + 1;
                let states = if ["exit", "exits", "exited"].contains(&word.as_str()) {
                    if one_of(next, &["status", "code"]) {
                        next += 1;
                    }
                    if one_of(next, &["is", "of", "with"]) {
                        next += 1;
                    }
                    one_of(next, &NUMBERS)
                } else if ["status", "statuses"].contains(&word.as_str()) {
                    if one_of(next, &["is", "of"]) {
                        next += 1;
                    }
                    one_of(next, &NUMBERS)
                } else {
                    word == "returns" && one_of(next, &NUMBERS)
                };
                if states {
                    stated.push(words[at..=next].join(" "));
                }
            }
        }
        assert!(
            stated.is_empty(),
            "{file} states an exit status by its number outside its table: {stated:?}"
        );
    }
}
