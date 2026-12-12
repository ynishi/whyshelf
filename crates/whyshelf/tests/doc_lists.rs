//! The lists and the texts the docs show, held to the library: the spaces and presets to
//! the one list of the adapters ([`Registry::of_tree`]), and the templates and the
//! trailer to the constants of the library. They are generated between markers,
//! compared by a test, and rewritten only when the variable
//! `whyshelf_test_support::bless::BLESS` names asks.
//!
//! Four docs hold a list, each between a pair of markers:
//!
//! - `README.md`: the names of the presets, between `<!-- whyshelf:presets -->` and
//!   `<!-- /whyshelf:presets -->`, on one line;
//! - `crates/whyshelf/src/lib.rs`, the manual: each preset with its values, between
//!   `//! <!-- whyshelf:presets -->` and `//! <!-- /whyshelf:presets -->`;
//! - `crates/whyshelf-infra/src/shelf/artifact/mod.rs`: a table of each space with the
//!   presets it offers, between `//! <!-- whyshelf:spaces -->` and
//!   `//! <!-- /whyshelf:spaces -->`;
//! - `crates/whyshelf-infra/src/shelf/artifact/part.rs`: a table of each format of the
//!   table of the formats (`PartFormat::ALL`) with its space, its endings, whether it is
//!   read or kept, and an example name or what it is kept for, between
//!   `//! <!-- whyshelf:parts -->` and `//! <!-- /whyshelf:parts -->`.
//!
//! Four texts that a person types or reads as they stand are generated in the same
//! call, from the constants of the library, each between its markers:
//!
//! - `README.md`: the table of the templates of `init`, each with what it writes and
//!   the default marked (`Template::ALL`), between `<!-- whyshelf:templates -->` and
//!   `<!-- /whyshelf:templates -->`;
//! - `crates/whyshelf/src/lib.rs`, the manual: the same table, between
//!   `//! <!-- whyshelf:templates -->` and `//! <!-- /whyshelf:templates -->`;
//! - `README.md`: the sentence that names the trailer of the documents a change is meant
//!   for, with its key and how its references are split ([`WITHIN_KEY`],
//!   [`reference_words_said`]), between `<!-- whyshelf:within -->` and
//!   `<!-- /whyshelf:within -->`, on one line;
//! - `CONTRIBUTING.md`: the same trailer as a contributor types it, between
//!   `<!-- whyshelf:within-contributing -->` and `<!-- /whyshelf:within-contributing -->`,
//!   on one line.
//!
//! No set is written here: the spaces and the presets come from the registry, and the
//! formats from the table of them. The prose that is no list stays hand-written, and the
//! second test holds the spaces it names to the registry's, but for the spaces of the
//! table of the formats, which the prose does not name (their list is the fourth one).

use std::collections::BTreeSet;
use std::path::PathBuf;

use whyshelf::app::shelf::{ArtifactSource, Spaces};
use whyshelf::domain::nonempty::NonBlank;
use whyshelf::domain::shelf::change_gate::{WITHIN_KEY, reference_words_said};
use whyshelf::domain::shelf::schema::PresetValues;
use whyshelf::infra::shelf::artifact::part::PartFormat;
use whyshelf::infra::shelf::artifact::{ArtifactSpaces, Registry};
use whyshelf::infra::shelf::init::Template;
use whyshelf::infra::shelf::state::ProjectTree;
use whyshelf::infra::shelf::state::files::FileStates;
use whyshelf_test_support::bless::{Place, Target, compare_or_bless};
use whyshelf_test_support::{read, workspace};

/// The dispatch over the adapters of a project, as the composition root lists them.
fn registry() -> ArtifactSpaces {
    let root = PathBuf::from(".");
    let tree = ProjectTree::files(FileStates::new(root.clone()));
    Spaces::new(Registry::of_tree(tree, root, None)).expect("the adapters of a project dispatch")
}

/// The values of a preset, as the docs write them: each that it gives, in the order of
/// the declaration.
fn values(preset: &PresetValues) -> String {
    let mut parts = Vec::new();
    if let Some(space) = &preset.space {
        parts.push(format!("`space = \"{space}\"`"));
    }
    if let Some(compare) = &preset.compare {
        parts.push(format!("`compare = \"{compare}\"`"));
    }
    if let Some(ignore) = &preset.ignore {
        let list: Vec<String> = ignore.iter().map(|p| format!("\"{p}\"")).collect();
        parts.push(format!("`ignore = [{}]`", list.join(", ")));
    }
    if let Some(means) = preset.means {
        parts.push(format!("`means = \"{}\"`", means.word()));
    }
    parts.join(", ")
}

/// The text each marker pair holds.
struct Blocks {
    /// The names of the presets, in parentheses.
    readme: String,
    /// Each preset with its values, a bullet each, as lines of a doc comment.
    manual: String,
    /// Each space with its presets, a table, as lines of a doc comment.
    page: String,
    /// Each format of the table of the formats, a table, as lines of a doc comment.
    parts: String,
}

/// The table of the formats as the docs show it: each format with its space, its endings,
/// whether it is read or kept, and an example of a name (read) or what it is kept for.
/// Made of `PartFormat::ALL` alone, with a `match` of each format into what the table
/// says of it.
fn render_parts() -> String {
    let mut rows = vec![
        "//! | format | space | endings | state | example name, or what it is kept for |"
            .to_owned(),
        "//! |---|---|---|---|---|".to_owned(),
    ];
    for format in PartFormat::ALL {
        let (name, state, last) = match format {
            PartFormat::Read(read) => (
                format!("{read:?}"),
                "read",
                format!("`{}`", read.example_name()),
            ),
            PartFormat::Reserved(kept) => (
                format!("{kept:?}"),
                "kept",
                NonBlank::from(kept.held_for()).to_string(),
            ),
        };
        let endings: Vec<String> = format
            .endings()
            .iter()
            .map(|ending| format!("`{ending}`"))
            .collect();
        rows.push(format!(
            "//! | `{name}` | `{}` | {} | {state} | {last} |",
            format.space(),
            endings.join(", ")
        ));
    }
    format!("\n{}\n", rows.join("\n"))
}

/// The blocks of the docs, from the dispatch over the adapters alone.
fn render(spaces: &ArtifactSpaces) -> Blocks {
    let presets = spaces.presets();
    let names: Vec<String> = presets
        .keys()
        .map(|name| format!("`{}`", name.as_str()))
        .collect();
    let bullets: Vec<String> = presets
        .iter()
        .map(|(name, preset)| format!("//! - `{}`: {}", name.as_str(), values(preset)))
        .collect();
    let mut rows = vec![
        "//! | space | presets |".to_owned(),
        "//! |---|---|".to_owned(),
    ];
    for space in spaces.spaces().offered() {
        let offered: Vec<String> = presets
            .iter()
            .filter(|(_, preset)| preset.space.as_deref() == Some(space.as_str()))
            .map(|(name, preset)| format!("`{}`: {}", name.as_str(), values(preset)))
            .collect();
        rows.push(format!(
            "//! | `{}` | {} |",
            space.as_str(),
            offered.join("; ")
        ));
    }
    Blocks {
        readme: format!("({})", names.join(", ")),
        manual: format!("\n{}\n", bullets.join("\n")),
        page: format!("\n{}\n", rows.join("\n")),
        parts: render_parts(),
    }
}

/// The table of the templates of `init`: a row for each, with what it writes, and the
/// default marked. `prefix` begins each line: none in the README, `//! ` in the manual.
fn templates_table(prefix: &str) -> String {
    let mut rows = vec![
        format!("{prefix}| template | what it writes |"),
        format!("{prefix}|---|---|"),
    ];
    for template in Template::ALL {
        let default = if template == Template::default() {
            "the default: "
        } else {
            ""
        };
        rows.push(format!(
            "{prefix}| `{}` | {default}{} |",
            template.name(),
            template.about()
        ));
    }
    format!("\n{}\n", rows.join("\n"))
}

/// The sentence of the README that names the trailer, as a person types it.
fn within_sentence() -> String {
    format!(
        "Name the documents a change is meant for with a trailer in one of its commits, \
         `{WITHIN_KEY}: DEC-3, REQ-4` (`git commit --trailer \"{WITHIN_KEY}: DEC-3\"`), the \
         references {}.",
        reference_words_said()
    )
}

/// The trailer as the guide for contributors writes it.
fn within_contributing() -> String {
    format!("`{WITHIN_KEY}: <doc>, <doc>` (`git commit --trailer`)")
}

/// The lists of the docs, each as a target between its markers.
fn lists(blocks: Blocks) -> Vec<Target> {
    let root = workspace();
    vec![
        Target {
            path: root.join("README.md"),
            place: Place::Between {
                open: "<!-- whyshelf:templates -->",
                close: "<!-- /whyshelf:templates -->",
            },
            rendered: templates_table(""),
        },
        Target {
            path: root.join("crates/whyshelf/src/lib.rs"),
            place: Place::Between {
                open: "//! <!-- whyshelf:templates -->",
                close: "//! <!-- /whyshelf:templates -->",
            },
            rendered: templates_table("//! "),
        },
        Target {
            path: root.join("README.md"),
            place: Place::Between {
                open: "<!-- whyshelf:within -->",
                close: "<!-- /whyshelf:within -->",
            },
            rendered: within_sentence(),
        },
        Target {
            path: root.join("CONTRIBUTING.md"),
            place: Place::Between {
                open: "<!-- whyshelf:within-contributing -->",
                close: "<!-- /whyshelf:within-contributing -->",
            },
            rendered: within_contributing(),
        },
        Target {
            path: root.join("README.md"),
            place: Place::Between {
                open: "<!-- whyshelf:presets -->",
                close: "<!-- /whyshelf:presets -->",
            },
            rendered: blocks.readme,
        },
        Target {
            path: root.join("crates/whyshelf/src/lib.rs"),
            place: Place::Between {
                open: "//! <!-- whyshelf:presets -->",
                close: "//! <!-- /whyshelf:presets -->",
            },
            rendered: blocks.manual,
        },
        Target {
            path: root.join("crates/whyshelf-infra/src/shelf/artifact/mod.rs"),
            place: Place::Between {
                open: "//! <!-- whyshelf:spaces -->",
                close: "//! <!-- /whyshelf:spaces -->",
            },
            rendered: blocks.page,
        },
        Target {
            path: root.join("crates/whyshelf-infra/src/shelf/artifact/part.rs"),
            place: Place::Between {
                open: "//! <!-- whyshelf:parts -->",
                close: "//! <!-- /whyshelf:parts -->",
            },
            rendered: blocks.parts,
        },
    ]
}

#[test]
fn the_lists_and_the_texts_in_the_docs_are_generated_from_the_library() {
    let spaces = registry();
    compare_or_bless(&lists(render(&spaces)));
}

/// The names between backticks that follow each `after` in `text`.
fn named_after(text: &str, after: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut rest = text;
    while let Some(at) = rest.find(after) {
        rest = &rest[at + after.len()..];
        if let Some(end) = rest.find('`') {
            found.insert(rest[..end].to_owned());
        }
    }
    found
}

#[test]
fn the_spaces_the_prose_names_are_the_registered_ones() {
    // The spaces of the table of the formats are listed by the generated table of its
    // page, and the prose does not write them: it names the others.
    let of_formats: BTreeSet<&str> = PartFormat::ALL
        .iter()
        .map(|format| format.space())
        .collect();
    let registered: BTreeSet<String> = registry()
        .spaces()
        .offered()
        .iter()
        .map(|space| space.as_str().to_owned())
        .filter(|space| !of_formats.contains(space.as_str()))
        .collect();
    let root = workspace();

    // The README: the bullets of "Artifacts and spaces".
    let readme = read(&root.join("README.md"));
    let (_, section) = readme
        .split_once("- **Artifacts and spaces.**")
        .expect("the README has a section of the artifacts and spaces");
    let (section, _) = section
        .split_once("Each link says how to compare")
        .expect("the README says how a link compares");
    let in_readme: BTreeSet<String> = section
        .lines()
        .filter_map(|line| line.strip_prefix("  - `"))
        .filter_map(|rest| rest.split_once('`').map(|(name, _)| name.to_owned()))
        .collect();

    // The manual: each space it names as "the space `…`".
    let in_manual = named_after(&read(&root.join("crates/whyshelf/src/lib.rs")), "pace `");

    // The page of the artifacts: the first column of the table of the adapters.
    let page = read(&root.join("crates/whyshelf-infra/src/shelf/artifact/mod.rs"));
    let (_, table) = page
        .split_once("//! | space | adapter |")
        .expect("the page has a table of the adapters");
    let in_page: BTreeSet<String> = table
        .lines()
        .skip(2)
        .take_while(|line| line.starts_with("//! |"))
        .filter_map(|line| line.strip_prefix("//! | `"))
        .filter_map(|rest| rest.split_once('`').map(|(name, _)| name.to_owned()))
        .collect();

    for (doc, named) in [
        ("README.md", in_readme),
        ("crates/whyshelf/src/lib.rs", in_manual),
        ("crates/whyshelf-infra/src/shelf/artifact/mod.rs", in_page),
    ] {
        assert_eq!(
            named, registered,
            "{doc}: the spaces its prose names are not the spaces the registry offers"
        );
    }
}

#[test]
fn the_table_of_templates_and_the_trailer_are_made_from_the_library() {
    // A row for each template, with what it writes, and the default marked once.
    let table = templates_table("");
    for template in Template::ALL {
        assert!(
            table.contains(&format!("| `{}` | ", template.name())),
            "{table}"
        );
        assert!(table.contains(template.about()), "{table}");
    }
    assert_eq!(table.matches("the default: ").count(), 1, "{table}");
    assert!(
        table.contains(&format!(
            "| `{}` | the default: {}",
            Template::default().name(),
            Template::default().about()
        )),
        "{table}"
    );
    // The trailer is written with its key, and the references as the gate splits them.
    for text in [within_sentence(), within_contributing()] {
        assert!(text.contains(WITHIN_KEY), "{text}");
    }
    assert!(within_sentence().contains(&reference_words_said()));
}
