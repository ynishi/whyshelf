//! The lists of spaces and presets the docs show, held to the one list of the adapters
//! ([`Registry::of_tree`]): generated between markers, compared by a test, and
//! rewritten only when `WHYSHELF_BLESS_DOC_LISTS=1` asks.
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
//! No set is written here: the spaces and the presets come from the registry, and the
//! formats from the table of them. The prose that is no list stays hand-written, and the
//! second test holds the spaces it names to the registry's, but for the spaces of the
//! table of the formats, which the prose does not name (their list is the fourth one).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use whyshelf::app::shelf::{ArtifactSource, Spaces};
use whyshelf::domain::nonempty::NonBlank;
use whyshelf::domain::shelf::schema::PresetValues;
use whyshelf::infra::shelf::artifact::part::PartFormat;
use whyshelf::infra::shelf::artifact::{ArtifactSpaces, Registry};
use whyshelf::infra::shelf::state::ProjectTree;
use whyshelf::infra::shelf::state::files::FileStates;

/// The variable that makes the first test write the docs instead of comparing them.
const BLESS: &str = "WHYSHELF_BLESS_DOC_LISTS";

/// The line the failure ends with.
const RERUN: &str = "rerun with WHYSHELF_BLESS_DOC_LISTS=1 to write them";

/// The dispatch over the adapters of a project, as the composition root lists them.
fn registry() -> ArtifactSpaces {
    let root = PathBuf::from(".");
    let tree = ProjectTree::files(FileStates::new(root.clone()));
    Spaces::new(Registry::of_tree(tree, root, None)).expect("the adapters of a project dispatch")
}

/// The root of the workspace: two directories above this crate's.
fn workspace() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest
        .parent()
        .and_then(Path::parent)
        .expect("the crate is two directories below the workspace")
        .to_path_buf()
}

fn read(path: &Path) -> String {
    // arch-lint: allow(no-sync-io) reason="a test with no async runtime reads the docs of the workspace"
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn write(path: &Path, text: &str) {
    // arch-lint: allow(no-sync-io) reason="a test with no async runtime writes the docs of the workspace, only when asked to"
    std::fs::write(path, text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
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

/// One list of a doc: where it is, between which markers, and what it should be.
struct List {
    path: PathBuf,
    open: &'static str,
    close: &'static str,
    rendered: String,
}

/// The lists of the docs, each with its markers.
fn lists(blocks: Blocks) -> Vec<List> {
    let root = workspace();
    vec![
        List {
            path: root.join("README.md"),
            open: "<!-- whyshelf:presets -->",
            close: "<!-- /whyshelf:presets -->",
            rendered: blocks.readme,
        },
        List {
            path: root.join("crates/whyshelf/src/lib.rs"),
            open: "//! <!-- whyshelf:presets -->",
            close: "//! <!-- /whyshelf:presets -->",
            rendered: blocks.manual,
        },
        List {
            path: root.join("crates/whyshelf-infra/src/shelf/artifact/mod.rs"),
            open: "//! <!-- whyshelf:spaces -->",
            close: "//! <!-- /whyshelf:spaces -->",
            rendered: blocks.page,
        },
        List {
            path: root.join("crates/whyshelf-infra/src/shelf/artifact/part.rs"),
            open: "//! <!-- whyshelf:parts -->",
            close: "//! <!-- /whyshelf:parts -->",
            rendered: blocks.parts,
        },
    ]
}

/// The byte range of a doc between a pair of markers.
fn between(text: &str, list: &List) -> std::ops::Range<usize> {
    let name = list.path.display();
    let Some(open) = text.find(list.open) else {
        panic!("{name}: no marker `{}`", list.open);
    };
    let from = open + list.open.len();
    let Some(close) = text[from..].find(list.close) else {
        panic!("{name}: no marker `{}` after `{}`", list.close, list.open);
    };
    from..from + close
}

/// A line diff of `docs` against `rendered`: `-` for what only the docs have, `+` for
/// what only the registry renders, and the lines they share around them.
fn diff(docs: &str, rendered: &str) -> String {
    let a: Vec<&str> = docs.lines().collect();
    let b: Vec<&str> = rendered.lines().collect();
    // The longest common subsequence of the lines, by the table of its lengths.
    let mut longest = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            longest[i][j] = if a[i] == b[j] {
                longest[i + 1][j + 1] + 1
            } else {
                longest[i + 1][j].max(longest[i][j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut out = Vec::new();
    while i < a.len() && j < b.len() {
        if a[i] == b[j] {
            out.push(format!(" {}", a[i]));
            i += 1;
            j += 1;
        } else if longest[i + 1][j] >= longest[i][j + 1] {
            out.push(format!("-{}", a[i]));
            i += 1;
        } else {
            out.push(format!("+{}", b[j]));
            j += 1;
        }
    }
    out.extend(a[i..].iter().map(|line| format!("-{line}")));
    out.extend(b[j..].iter().map(|line| format!("+{line}")));
    out.join("\n")
}

#[test]
fn the_lists_of_spaces_and_presets_in_the_docs_are_generated_from_the_registry() {
    let spaces = registry();
    let bless = std::env::var(BLESS).is_ok_and(|v| v == "1");
    let mut wrong = Vec::new();
    for list in lists(render(&spaces)) {
        let text = read(&list.path);
        let range = between(&text, &list);
        let docs = &text[range.clone()];
        if docs == list.rendered {
            continue;
        }
        if bless {
            let mut blessed = text.clone();
            blessed.replace_range(range, &list.rendered);
            write(&list.path, &blessed);
        } else {
            wrong.push(format!(
                "--- {name}: between the markers\n+++ {name}: from the registry\n{diff}",
                name = list.path.display(),
                diff = diff(docs, &list.rendered)
            ));
        }
    }
    assert!(wrong.is_empty(), "{}\n{RERUN}", wrong.join("\n"));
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
