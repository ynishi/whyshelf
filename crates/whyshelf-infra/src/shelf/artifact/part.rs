//! The formats of file whose parts a space names by the file and a path in it, in one
//! table ([`PartFormat`]): the word of each format's space, the endings of its files,
//! whether whyshelf reads the format or only keeps its space for later, and the
//! example of a name that the docs show.
//!
//! Nothing else writes a space word or an ending of these formats: the preset of a
//! space, the files a listing takes, the registry's list of adapters, the spaces it
//! keeps back and the list below are all made from the table. The list below is
//! generated: the test `crates/whyshelf/tests/doc_lists.rs` compares it with the
//! table, and rewrites it when the variable `whyshelf_test_support::bless::BLESS` names
//! asks.
//!
//! <!-- whyshelf:parts -->
//! | format | space | endings | state | example name, or what it is kept for |
//! |---|---|---|---|---|
//! | `Markdown` | `md-section` | `.md` | read | `docs/spec.md::Rules::Retention` |
//! | `Toml` | `toml-value` | `.toml` | kept | TOML |
//! | `Json` | `json-value` | `.json` | kept | JSON |
//! | `JsonLines` | `jsonl-value` | `.jsonl`, `.ndjson` | kept | JSON lines |
//! | `Yaml` | `yaml-value` | `.yaml`, `.yml` | kept | YAML |
//! <!-- /whyshelf:parts -->
//!
//! # The names of the spaces
//!
//! A name is `<file>::<segment>(::<segment>)*`. `<file>` is a path of the space
//! `file`, and ends in one of the endings the table gives its format. Inside a segment,
//! `\:` is a `:` and `\\` is a `\`. Nothing else is escaped: a `\` before any other
//! character is a bad escape, so a name that holds one is no name, and the ways to
//! write a `\` before another character stay free for later.
//!
//! An ending is added to the table by adding it to the format: a name that is not a
//! name today because of its ending becomes one, and no name that is one changes.
//!
//! The formats come in this order: Markdown, TOML, JSON, JSON lines, YAML. Markdown
//! is first because it is the one that is read; the others follow from the plainest
//! (TOML, JSON) to the one with the most to read (YAML, with its anchors, aliases and
//! many documents in a file).
//!
//! # What is kept for later
//!
//! A format that is kept has its space reserved: the space is no space a link may
//! name (the declaration is refused, saying the space is kept for a format and not
//! read yet), and a name in the space of the sections of a Markdown file, written
//! with a file of such a format, is no name, with the same words. To read a format, its word moves from the list of the
//! formats kept to the list of those read in the one call of the macro that writes
//! them. The list of every format is made from the same call, and the compiler then
//! asks for the adapter of the format (the match of the registry that names every
//! format) and for its example (the match here), so a format cannot be read without
//! both.
//!
//! The parts of a file of the formats that are data will be named by a path of keys
//! and positions: a key is written with the escapes above and `\[`, `[<n>]` is the
//! n-th element of a list (from 0), and `[<field>=<value>]` is the element whose field
//! is that value (when two are, their bytes follow one another in the order of the
//! file). The first segment of a name in a file of JSON lines is always one of the two
//! forms of an element. None of this is code while the formats are kept.
//!
//! What a name stands for is, for Markdown, the text as written; for the formats that
//! are data, the value read from the file: the order of keys, the layout and the
//! comments do not count, and the order of a list does.
//!
//! These spaces share no parser with the reading of the tests of a language
//! (`rust-test`, `py-test`, `js-test`), and no parser at all with each other. How
//! fine a name is (the file, then a part of it), what a name promises and how it is
//! compared are the contract of the spaces in [`SpaceAdapter`] and of the preset each
//! offers.
//!
//! [`SpaceAdapter`]: whyshelf_core::app::shelf::SpaceAdapter

use std::iter::{Chain, Copied, Once};
use std::slice;

use whyshelf_core::app::shelf::ReservedText;
use whyshelf_core::domain::location::RelPath;
use whyshelf_core::domain::nonempty::TextLiteral;

use super::names::escape_part;

/// A format of file whose parts a space names by the file and a path in it: the one
/// table of the formats, their spaces and endings, and whether whyshelf reads them.
/// The word of each space, the name of its preset, the endings its listing takes,
/// which adapters the registry lists for them and the generated list of the docs come
/// from here alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartFormat {
    /// A format whyshelf reads: its space has an adapter.
    Read(ReadFormat),
    /// A format kept for later: its space is reserved, and nothing reads it.
    Reserved(ReservedFormat),
}

/// The formats, written once: the arms of `ReadFormat` and `ReservedFormat` and
/// `PartFormat::ALL` are made from the same lists, so no format can be an arm and
/// miss the list. Each arm takes the doc written on it in the call.
macro_rules! part_formats {
    (
        read: [$( $(#[$read_meta:meta])* $read:ident ),+ $(,)?],
        reserved: [$( $(#[$reserved_meta:meta])* $reserved:ident ),+ $(,)?] $(,)?
    ) => {
        /// A format whyshelf reads: each has an adapter, chosen by the registry with
        /// a match that names every format.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum ReadFormat {
            $( $(#[$read_meta])* $read ),+
        }

        /// A format kept for later: its space is reserved, and nothing reads it.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum ReservedFormat {
            $( $(#[$reserved_meta])* $reserved ),+
        }

        impl PartFormat {
            /// Every format: those read, then those kept, each in the order written.
            pub const ALL: &'static [PartFormat] = &[
                $(PartFormat::Read(ReadFormat::$read),)+
                $(PartFormat::Reserved(ReservedFormat::$reserved),)+
            ];
        }
    };
}

part_formats! {
    read: [
        /// Markdown: the documents a project writes in prose.
        Markdown,
    ],
    reserved: [
        /// TOML: the settings and the rules of a project, often of Rust.
        Toml,
        /// JSON: the files of expected results.
        Json,
        /// Lines of JSON: one value to a line.
        JsonLines,
        /// YAML: the largest reader, with anchors, aliases and many documents.
        Yaml,
    ],
}

/// An example of a name of a space, without the ending of its file.
#[derive(Debug, Clone, Copy)]
struct PartExample {
    /// The path of the file, without its ending.
    stem: &'static str,
    /// The parts of the name after the file, as they are before they are escaped.
    path: &'static [&'static str],
}

/// What a path says of its format: one of the formats of the table, by its ending, or
/// none of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FileFormat {
    /// The path ends in an ending of this format.
    Of(PartFormat),
    /// The path ends in no ending of the table.
    Other,
}

/// The format of the sections of a Markdown file.
pub const MARKDOWN: PartFormat = PartFormat::Read(ReadFormat::Markdown);

impl PartFormat {
    /// The word of the space of the format, and the name of its preset.
    pub fn space(self) -> &'static str {
        match self {
            PartFormat::Read(ReadFormat::Markdown) => "md-section",
            PartFormat::Reserved(ReservedFormat::Toml) => "toml-value",
            PartFormat::Reserved(ReservedFormat::Json) => "json-value",
            PartFormat::Reserved(ReservedFormat::JsonLines) => "jsonl-value",
            PartFormat::Reserved(ReservedFormat::Yaml) => "yaml-value",
        }
    }

    /// The endings of the files of the format, the first first.
    pub fn endings(self) -> Endings {
        match self {
            PartFormat::Read(ReadFormat::Markdown) => Endings::one(".md"),
            PartFormat::Reserved(ReservedFormat::Toml) => Endings::one(".toml"),
            PartFormat::Reserved(ReservedFormat::Json) => Endings::one(".json"),
            PartFormat::Reserved(ReservedFormat::JsonLines) => {
                Endings::with(".jsonl", &[".ndjson"])
            }
            PartFormat::Reserved(ReservedFormat::Yaml) => Endings::with(".yaml", &[".yml"]),
        }
    }

    /// The format of a path: the one of the table whose ending the path ends in.
    pub(super) fn of_path(path: &RelPath) -> FileFormat {
        Self::ALL
            .iter()
            .copied()
            .find(|format| format.endings().matches(path.as_str()))
            .map_or(FileFormat::Other, FileFormat::Of)
    }
}

/// The endings of the files of a format: the first, and any more. Never empty: the
/// first is held apart from the rest, so nothing takes "the first" of a list that may
/// have none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Endings {
    first: &'static str,
    rest: &'static [&'static str],
}

impl Endings {
    /// A format with one ending.
    pub(crate) const fn one(first: &'static str) -> Self {
        Self { first, rest: &[] }
    }

    /// A format with a first ending and more.
    pub(crate) const fn with(first: &'static str, rest: &'static [&'static str]) -> Self {
        Self { first, rest }
    }

    /// The first ending, the one an example name is written with.
    pub(crate) fn first(self) -> &'static str {
        self.first
    }

    /// Every ending, the first first.
    pub fn iter(self) -> EndingsIter {
        EndingsIter {
            inner: std::iter::once(self.first).chain(self.rest.iter().copied()),
        }
    }

    /// Whether a path ends in one of the endings.
    pub(crate) fn matches(self, path: &str) -> bool {
        self.iter().any(|ending| path.ends_with(ending))
    }
}

/// The endings of a format one by one, the first first ([`Endings::iter`]).
#[derive(Debug, Clone)]
pub struct EndingsIter {
    inner: Chain<Once<&'static str>, Copied<slice::Iter<'static, &'static str>>>,
}

impl Iterator for EndingsIter {
    type Item = &'static str;

    fn next(&mut self) -> Option<&'static str> {
        self.inner.next()
    }
}

impl ReadFormat {
    /// The example of a name of the format.
    fn example(self) -> PartExample {
        match self {
            ReadFormat::Markdown => PartExample {
                stem: "docs/spec",
                path: &["Rules", "Retention"],
            },
        }
    }

    /// `<stem><first ending>::<part>(::<part>)*`, each part escaped as the grammar
    /// writes it: the one place an example name is put together.
    pub fn example_name(self) -> String {
        let example = self.example();
        let ending = PartFormat::Read(self).endings().first();
        let mut name = format!("{}{ending}", example.stem);
        for part in example.path {
            name.push_str("::");
            name.push_str(&escape_part(part));
        }
        name
    }
}

impl ReservedFormat {
    /// What the format is called where a space is said to be kept for it: the words
    /// of "kept for ..., which this whyshelf does not read yet".
    pub fn held_for(self) -> TextLiteral {
        const TOML: TextLiteral = TextLiteral::new("TOML");
        const JSON: TextLiteral = TextLiteral::new("JSON");
        const JSON_LINES: TextLiteral = TextLiteral::new("JSON lines");
        const YAML: TextLiteral = TextLiteral::new("YAML");
        match self {
            ReservedFormat::Toml => TOML,
            ReservedFormat::Json => JSON,
            ReservedFormat::JsonLines => JSON_LINES,
            ReservedFormat::Yaml => YAML,
        }
    }
}

/// The spaces kept for later, each with the format it is kept for: what the registry
/// tells the dispatch of the core.
pub(super) fn reserved() -> Vec<ReservedText> {
    PartFormat::ALL
        .iter()
        .filter_map(|format| match format {
            PartFormat::Read(_) => None,
            PartFormat::Reserved(kept) => Some(ReservedText {
                space: format.space(),
                held_for: kept.held_for(),
            }),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_word_and_no_ending_of_two_formats_are_the_same_or_one_ends_the_other() {
        for (i, a) in PartFormat::ALL.iter().enumerate() {
            for b in &PartFormat::ALL[i + 1..] {
                assert_ne!(a.space(), b.space(), "{a:?} and {b:?}");
                for x in a.endings().iter() {
                    for y in b.endings().iter() {
                        assert!(
                            !x.ends_with(y) && !y.ends_with(x),
                            "{a:?} ends {x:?} and {b:?} ends {y:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_path_is_of_the_format_whose_ending_it_ends_in_and_of_none_otherwise() {
        for format in PartFormat::ALL {
            for ending in format.endings().iter() {
                let path: RelPath = format!("a/b{ending}").parse().unwrap();
                assert_eq!(PartFormat::of_path(&path), FileFormat::Of(*format));
            }
        }
        let none: RelPath = "a/b.unknown".parse().unwrap();
        assert_eq!(PartFormat::of_path(&none), FileFormat::Other);
    }

    #[test]
    fn the_example_of_a_format_is_a_path_of_that_format_with_its_parts_after_two_colons() {
        for format in PartFormat::ALL {
            if let PartFormat::Read(read) = format {
                let name = read.example_name();
                let (file, parts) = name.split_once("::").expect("a file and parts");
                let path: RelPath = file.parse().expect("the file is a path");
                assert_eq!(PartFormat::of_path(&path), FileFormat::Of(*format));
                assert!(!parts.is_empty());
            }
        }
        assert_eq!(
            ReadFormat::Markdown.example_name(),
            format!("docs/spec{}::Rules::Retention", MARKDOWN.endings().first())
        );
    }

    #[test]
    fn the_endings_are_the_first_and_the_rest_in_order() {
        let yaml = PartFormat::Reserved(ReservedFormat::Yaml).endings();
        assert_eq!(yaml.iter().collect::<Vec<_>>(), [".yaml", ".yml"]);
        assert_eq!(yaml.first(), ".yaml");
        assert!(yaml.matches("a.yml") && yaml.matches("a.yaml") && !yaml.matches("a.json"));
    }
}
