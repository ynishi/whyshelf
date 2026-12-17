//! Tests of the adapter of the space of the sections of a Markdown file: the contract
//! of an adapter, its preset, the grammar of the names, how a text is cut into sections
//! (examples of the cut), what the space extracts of a fixture of each rule of the cut,
//! by version (a golden table, held to the rows a release shipped), and what a name
//! comes to over files, in a listing and in a move of a prefix.
//!
//! The word of the space and the endings of its files are not written here: a name is
//! made of the table of the formats ([`MARKDOWN`]) by `file` and `nm` below.

use std::path::Path;

use sha2::{Digest, Sha256};
use whyshelf_core::domain::nonempty::NonEmptySet;
use whyshelf_core::domain::shelf::artifact::{
    ArtifactState, NamePrefix, PartRead, Renamed, Untold,
};

use super::super::Adapter;
use super::super::conformance;
use super::super::file::ScanLimits;
use super::super::part::{PartFormat, ReadFormat};
use super::super::test_listing::{FileTests, ListedTest};
use super::*;

/// A path of a file of the format, from the stem of it: the first ending of the table.
fn file(stem: &str) -> String {
    format!("{stem}{}", MARKDOWN.endings().first())
}

fn path(stem: &str) -> RelPath {
    file(stem).parse().unwrap()
}

/// The text of a name: the file of `stem`, then each heading as it is to be written.
fn text_name(stem: &str, headings: &[&str]) -> String {
    let mut text = file(stem);
    for heading in headings {
        text.push_str("::");
        text.push_str(heading);
    }
    text
}

fn nm(stem: &str, headings: &[&str]) -> ArtifactName {
    ArtifactName::new(&text_name(stem, headings)).unwrap()
}

fn n(text: &str) -> ArtifactName {
    ArtifactName::new(text).unwrap()
}

fn select(include: &[&str]) -> Selection {
    Selection::new(include.iter().map(|s| (*s).to_owned()).collect(), vec![]).unwrap()
}

fn asks(names: &[ArtifactName]) -> SpaceAsks {
    names
        .iter()
        .map(|name| (name.clone(), BTreeSet::from([Comparison::Bytes])))
        .collect()
}

async fn write(dir: &Path, at: &str, text: &str) {
    write_bytes(dir, at, text.as_bytes()).await;
}

async fn write_bytes(dir: &Path, at: &str, bytes: &[u8]) {
    let full = dir.join(at);
    if let Some(parent) = full.parent() {
        // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
        tokio::fs::create_dir_all(parent).await.unwrap();
    }
    // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
    tokio::fs::write(full, bytes).await.unwrap();
}

/// The bytes of a section as the adapter gives them now.
async fn current(root: &Path, name: &ArtifactName) -> Option<String> {
    MdSectionSpace::new(root.to_path_buf())
        .current_at(Side::After, name)
        .await
        .unwrap()
        .map(|b| String::from_utf8(b).unwrap())
}

async fn reading(root: &Path, name: &ArtifactName) -> ArtifactReading {
    let found = MdSectionSpace::new(root.to_path_buf())
        .resolve_at(Side::After, &asks(std::slice::from_ref(name)))
        .await
        .unwrap();
    found[name].clone()
}

async fn state(root: &Path, name: &ArtifactName) -> ArtifactState {
    reading(root, name).await.state(&Comparison::Bytes)
}

async fn unknown_why(root: &Path, name: &ArtifactName) -> String {
    match state(root, name).await {
        ArtifactState::Unknown(Untold::Said(why)) => why.as_str().to_owned(),
        other => panic!("{name}: {other:?}"),
    }
}

// --- the contract of an adapter ---------------------------------------------------

/// The bound of bytes of the files of the conformance test.
const MAX_TEST_FILE: u64 = 512;

/// The sections of the conformance test: a preamble, one with a section in it, and
/// twins.
const GUIDE: &str = "Preamble\n\n# Guide\nintro\n\n## Setup\nsteps\n\n## Usage\nuse\n\n# Twin\none\n\n# Twin\ntwo\n";

/// The hook of the conformance test: the sections above, a file that cannot be read,
/// one past the bound, and a link out of the root.
struct Docs;

impl conformance::Hook for Docs {
    fn space(&self) -> &'static str {
        MARKDOWN.space()
    }

    fn source(&self) -> &'static str {
        include_str!("md_section.rs")
    }

    fn bounds(&self) -> Vec<&'static str> {
        vec!["a file"]
    }

    fn unread(&self) -> conformance::Unread {
        conformance::Unread::CannotTell
    }

    fn walks_nesting(&self) -> bool {
        false
    }

    fn lists(&self) -> bool {
        true
    }

    fn places(&self) -> bool {
        true
    }

    fn adapter_at(&self, dir: &Path) -> Adapter {
        Adapter::MdSection(MdSectionSpace::new(dir.to_path_buf()).with_max_file(MAX_TEST_FILE))
    }

    /// It reads the files themselves.
    async fn basis(&self, _: &Path) -> conformance::Basis {
        conformance::Basis::Sources
    }

    async fn tree(&self, dir: &Path) -> conformance::Tree {
        let root = dir.join("root");
        write(&root, &file("docs/guide"), GUIDE).await;
        write(&root, &file("docs/locked"), "# T\n").await;
        write(&root, &file("docs/colon"), "# a:b\ntext\n").await;
        let pad = "x".repeat(usize::try_from(MAX_TEST_FILE).unwrap());
        write(&root, &file("docs/big"), &format!("# T\n{pad}\n")).await;

        let mut tree = conformance::Tree::of(self.adapter_at(&root));
        tree.present = vec![
            nm("docs/guide", &["Guide"]),
            nm("docs/guide", &["Guide", "Setup"]),
        ];
        tree.absent = vec![nm("docs/guide", &["Missing"]), nm("docs/none", &["T"])];
        tree.not_names = vec![
            n(&file("docs/guide")),
            n(&text_name("docs/guide", &[""])),
            n(&text_name("docs/guide", &[r"A\[b"])),
            n("docs/a.txt::T"),
        ];
        // A section lives in the file it names, there or not.
        let only = |stem: &str| Placement::Only(NonEmptySet::new(path(stem), []));
        tree.placed = vec![
            (nm("docs/guide", &["Guide", "Setup"]), only("docs/guide")),
            (nm("docs/guide", &["Missing"]), only("docs/guide")),
            (nm("docs/none", &["T"]), only("docs/none")),
        ];
        tree.over_bytes = vec![conformance::OverBytes::Name {
            bound: "a file",
            name: nm("docs/big", &["T"]),
        }];
        tree.two_things = Some(nm("docs/guide", &["Twin"]));
        tree.spellings = Some((nm("docs/colon", &["a:b"]), nm("docs/colon", &[r"a\:b"])));
        tree.prefix = Some((
            PrefixMove::new(
                NamePrefix::new(&text_name("docs/guide", &["Guide"])).unwrap(),
                NamePrefix::new(&text_name("docs/guide", &["Manual"])).unwrap(),
            )
            .unwrap(),
            nm("docs/guide", &["Guide", "Setup"]),
            nm("docs/guide", &["Manual", "Setup"]),
        ));
        // The files are listed through Git: with none here, no listing is made.
        if conformance::git_runs().await {
            conformance::isolated_git(&root, &["init", "-q"]).await;
            tree.listing = Some(conformance::ListCase {
                // The four sections of the file: the two of a section, its own, and the
                // twins as one.
                selection: select(&[&file("docs/guide")]),
                bad: select(&["/a.x"]),
                bounded: Adapter::MdSection(
                    MdSectionSpace::new(root.clone())
                        .with_max_file(MAX_TEST_FILE)
                        .with_limits(ScanLimits {
                            names: 1,
                            ..ScanLimits::default()
                        }),
                ),
                parts: None,
            });
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            write(dir, &file("outside/x"), "# T\n").await;
            // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
            tokio::fs::symlink(dir.join("outside"), root.join("out"))
                .await
                .unwrap();
            tree.outside = Some(nm("out/x", &["T"]));
            // A section read through a link inside the root lives in the link and in
            // the file it leads to.
            // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
            tokio::fs::symlink(file("guide"), root.join(file("docs/link")))
                .await
                .unwrap();
            tree.present.push(nm("docs/link", &["Guide"]));
            let both = NonEmptySet::new(path("docs/guide"), [path("docs/link")]);
            tree.placed
                .push((nm("docs/link", &["Guide"]), Placement::Only(both)));
            tree.linked = Some(nm("docs/link", &["Guide"]));
            let locked = root.join(file("docs/locked"));
            // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
            tokio::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000))
                .await
                .unwrap();
            // Run as a user every file opens to (root), it is no name to test.
            // arch-lint: allow(readers-read-through-the-state) reason="a test asks whether its tree locks a file"
            if tokio::fs::File::open(&locked).await.is_err() {
                tree.unreadable = Some(nm("docs/locked", &["T"]));
            }
        }
        tree
    }
}

#[tokio::test]
async fn the_adapter_keeps_the_contract_of_an_adapter() {
    conformance::check(&Docs).await;
}

// --- the preset and the space -----------------------------------------------------

#[test]
fn the_adapter_offers_the_preset_of_its_space() {
    assert_eq!(
        presets(),
        BuiltinPresets::from([(
            PresetName::new(MARKDOWN.space()).unwrap(),
            PresetValues {
                space: Some(MARKDOWN.space().to_owned()),
                compare: Some("bytes".to_owned()),
                ignore: None,
                means: Some(Propagation::Depends),
            }
        )])
    );
    assert_eq!(MAX_FILE_BYTES, ScanLimits::default().file_bytes);
}

// --- the grammar of the names -----------------------------------------------------

#[test]
fn a_name_is_a_file_and_the_headings_that_lead_to_a_section() {
    let name = SectionName::parse(&text_name("docs/a", &["Intro", "Scope"])).unwrap();
    assert_eq!(name.file, path("docs/a"));
    assert_eq!(name.values(), ["Intro", "Scope"]);
    // A name has a heading; a file alone does not.
    assert_eq!(
        SectionName::parse(&file("docs/a")).unwrap_err(),
        NotAName::NoHeading
    );
    // A heading is between the `::` no `\` escapes.
    let name = SectionName::parse(&text_name("a", &[r"x\:\:y", r"p\\"])).unwrap();
    assert_eq!(name.values(), ["x::y", r"p\"]);
    let spelled: Vec<String> = name.spelled().into_iter().map(|h| h.text).collect();
    assert_eq!(spelled, [r"x\:\:y", r"p\\"]);
    // A single colon is a character of a heading.
    let name = SectionName::parse(&text_name("a", &["Note: this"])).unwrap();
    assert_eq!(name.values(), ["Note: this"]);
}

#[test]
fn a_text_out_of_the_grammar_is_no_name_and_says_why() {
    let why = |text: &str| SectionName::parse(text).unwrap_err();
    assert_eq!(why(&text_name("a", &[""])), NotAName::EmptyHeading);
    assert_eq!(
        why(&text_name("a", &["x", "", "y"])),
        NotAName::EmptyHeading
    );
    // `\[` is not an escape of this space: a later format may give it a meaning.
    assert_eq!(
        why(&text_name("a", &[r"\[x"])),
        NotAName::BadEscape(r"\[".to_owned())
    );
    assert_eq!(
        why(&text_name("a", &["x\\"])),
        NotAName::BadEscape("\\".to_owned())
    );
    // The file is a path under the root.
    assert!(matches!(
        why(&format!("/{}", text_name("a", &["x"]))),
        NotAName::NoPath { .. }
    ));
    assert!(matches!(
        why(&text_name("../a", &["x"])),
        NotAName::NoPath { .. }
    ));
    // The file is of this format.
    let other = why("docs/a.txt::x");
    assert!(matches!(other, NotAName::NotThisFormat { .. }));
    let said = other.reason();
    assert!(
        said.contains("no Markdown file") && said.contains(MARKDOWN.endings().first()),
        "{said}"
    );
    // The reason names the form of a name.
    assert!(said.contains("<file>::<heading>"), "{said}");
}

#[test]
fn a_file_of_another_format_of_the_table_is_told_with_its_space_and_that_it_is_not_read_yet() {
    for format in PartFormat::ALL {
        if *format == MARKDOWN {
            continue;
        }
        for ending in format.endings().iter() {
            let text = format!("data/x{ending}::key");
            let why = SectionName::parse(&text).unwrap_err();
            assert!(
                matches!(&why, NotAName::OtherFormat { format: f, .. } if f == format),
                "{text}: {why:?}"
            );
            let said = why.reason();
            assert!(said.contains(format.space()), "{text}: {said}");
            match format {
                PartFormat::Reserved(kept) => {
                    let held_for = NonBlank::from(kept.held_for());
                    assert!(said.contains(held_for.as_str()), "{text}: {said}");
                    assert!(said.contains("does not read yet"), "{text}: {said}");
                }
                PartFormat::Read(_) => panic!("no other format is read: {text}"),
            }
        }
    }
}

#[test]
fn a_heading_that_begins_with_a_bracket_is_a_name() {
    let name = SectionName::parse(&text_name("CHANGELOG", &["[Unreleased]"])).unwrap();
    assert_eq!(name.values(), ["[Unreleased]"]);
}

#[test]
fn the_example_of_a_format_is_read_by_the_grammar() {
    let name = SectionName::parse(&ReadFormat::Markdown.example_name()).unwrap();
    assert_eq!(name.values(), ["Rules", "Retention"]);
    assert!(matches!(
        PartFormat::of_path(&name.file),
        FileFormat::Of(format) if format == MARKDOWN
    ));
}

#[test]
fn a_name_is_written_as_the_grammar_reads_it_and_a_path_with_colons_is_none() {
    for headings in [
        vec!["A"],
        vec!["a:b", "c::d"],
        vec![r"a\b", "x"],
        vec!["é", "日本語 見出し"],
    ] {
        let written = written(&path("docs/a"), &headings).unwrap();
        let read = SectionName::parse(written.as_str()).unwrap();
        assert_eq!(read.values(), headings, "{written}");
    }
    assert_eq!(written(&path("dir::x"), &["H"]), None);
    assert_eq!(written(&path("a"), &[&"x".repeat(5000)]), None);
}

// --- how a text is cut into sections ----------------------------------------------

/// The bytes of the section the headings lead to, as a text, or none.
fn section(text: &str, headings: &[&str]) -> Option<String> {
    let wanted: Vec<String> = headings.iter().map(|h| (*h).to_owned()).collect();
    match outline(text).find(text, &wanted) {
        Found::There(bytes) => Some(String::from_utf8(bytes).unwrap()),
        Found::Absent => None,
    }
}

/// The names the listing makes of a text, in order, none for a section no name is
/// written for.
fn listed(text: &str) -> Vec<Option<String>> {
    let FileTests::Whole(found) = outline(text).names(&path("a")) else {
        panic!("a text is listed whole");
    };
    found
        .into_iter()
        .map(|test| match test {
            ListedTest::Named(name) => Some(name.as_str().to_owned()),
            ListedTest::Unwritable => None,
        })
        .collect()
}

fn named(headings: &[&[&str]]) -> Vec<Option<String>> {
    headings
        .iter()
        .map(|headings| Some(text_name("a", headings)))
        .collect()
}

#[test]
fn a_section_runs_to_the_next_heading_of_the_same_or_a_smaller_level_and_holds_its_sub_sections() {
    let text = "pre\n\n# A\nbody a\n\n## B\nbody b\n\n# C\nbody c\n";
    assert_eq!(listed(text), named(&[&["A"], &["A", "B"], &["C"]]));
    assert_eq!(
        section(text, &["A"]).as_deref(),
        Some("# A\nbody a\n\n## B\nbody b\n\n")
    );
    assert_eq!(
        section(text, &["A", "B"]).as_deref(),
        Some("## B\nbody b\n\n")
    );
    assert_eq!(section(text, &["C"]).as_deref(), Some("# C\nbody c\n"));
    // The text before the first heading is no section, and neither is a heading that
    // is not under the one asked.
    assert_eq!(section(text, &["pre"]), None);
    assert_eq!(section(text, &["B"]), None);
    assert_eq!(section(text, &["C", "B"]), None);
    assert_eq!(section(text, &[]), None);
}

#[test]
fn a_heading_of_two_lines_and_a_heading_of_underlines_are_headings() {
    let text = "Title\n=====\ntext\n\nSub\n---\nmore\n";
    assert_eq!(listed(text), named(&[&["Title"], &["Title", "Sub"]]));
    assert_eq!(section(text, &["Title"]).as_deref(), Some(text));
    assert_eq!(
        section(text, &["Title", "Sub"]).as_deref(),
        Some("Sub\n---\nmore\n")
    );
    // The lines of a heading are one text, a break being one space.
    let text = "Line one\nline two\n===\n";
    assert_eq!(listed(text), named(&[&["Line one line two"]]));
    let text = "Line one  \nline two\n===\n";
    assert_eq!(listed(text), named(&[&["Line one line two"]]));
}

#[test]
fn the_parent_of_a_heading_is_the_nearest_one_before_it_of_a_smaller_level() {
    // A level skipped.
    let text = "# A\n### C\ntext\n## B\nx\n";
    assert_eq!(listed(text), named(&[&["A"], &["A", "C"], &["A", "B"]]));
    assert_eq!(section(text, &["A", "C"]).as_deref(), Some("### C\ntext\n"));
    // Siblings of one level, and a level that starts over.
    let text = "## X\na\n## Y\nb\n# Z\nc\n## X\nd\n";
    assert_eq!(listed(text), named(&[&["X"], &["Y"], &["Z"], &["Z", "X"]]));
    assert_eq!(section(text, &["X"]).as_deref(), Some("## X\na\n"));
    assert_eq!(section(text, &["Z", "X"]).as_deref(), Some("## X\nd\n"));
}

#[test]
fn only_the_headings_of_the_top_level_cut_the_text() {
    let text = "# A\n> # Q\n\n- # L\n\n```\n# F\n```\n\n    # indented\n\ntext\n# B\n";
    assert_eq!(listed(text), named(&[&["A"], &["B"]]));
    let a = section(text, &["A"]).unwrap();
    for inside in ["# Q", "# L", "# F", "# indented"] {
        assert!(a.contains(inside), "{inside} is in the text of A: {a:?}");
    }
    assert_eq!(section(text, &["B"]).as_deref(), Some("# B\n"));
    // A heading in an HTML block is its text.
    let text = "<div>\n# not a heading\n</div>\n\n# H\n";
    assert_eq!(listed(text), named(&[&["H"]]));
}

#[test]
fn sections_with_one_name_are_one_thing_joined_in_the_order_of_the_text() {
    let text = "# A\none\n# B\n# A\ntwo\n";
    assert_eq!(
        section(text, &["A"]).as_deref(),
        Some("# A\none\n# A\ntwo\n")
    );
    // A heading with the same text under another parent is another name.
    let text = "# P\n## A\none\n# Q\n## A\ntwo\n";
    assert_eq!(section(text, &["P", "A"]).as_deref(), Some("## A\none\n"));
    assert_eq!(section(text, &["Q", "A"]).as_deref(), Some("## A\ntwo\n"));
    assert_eq!(section(text, &["A"]), None);
}

#[test]
fn a_section_is_the_bytes_as_written_and_a_line_end_is_not_changed() {
    let text = "# A\r\nbody\r\n## B\r\nx\r\n";
    assert_eq!(listed(text), named(&[&["A"], &["A", "B"]]));
    assert_eq!(section(text, &["A", "B"]).as_deref(), Some("## B\r\nx\r\n"));
    assert_eq!(section(text, &["A"]).as_deref(), Some(text));
}

#[test]
fn the_text_of_a_heading_is_what_its_inlines_say_and_no_mark() {
    let text = "# *a* `b` [c](http://x) ![img](y.png) <b>d</b> &amp; e\n";
    assert_eq!(listed(text), named(&[&["a b c img d & e"]]));
    // The white space at its ends goes, inside it stays.
    let text = "#   Spaced   out  \n";
    assert_eq!(listed(text), named(&[&["Spaced   out"]]));
    // A footnote is not read, so its mark stays as written.
    let text = "# Note[^1]\n\ntext\n";
    assert_eq!(listed(text), named(&[&["Note[^1]"]]));
    // Case counts, and nothing is normalized.
    let text = "# Cafe\u{301}\n# CAFÉ\n";
    assert_eq!(
        section(text, &["Cafe\u{301}"]).as_deref(),
        Some("# Cafe\u{301}\n")
    );
    assert_eq!(section(text, &["cafe\u{301}"]), None);
}

#[test]
fn a_heading_no_name_is_written_for_is_counted_and_not_named() {
    // Empty, one that holds a control character, and one past the most bytes of a name.
    assert_eq!(listed("# \n"), vec![None]);
    assert_eq!(listed("# a\tb\n"), vec![None]);
    assert_eq!(listed(&format!("# {}\n", "x".repeat(5000))), vec![None]);
    // A section under such a heading has no name either, and one beside it has.
    assert_eq!(
        listed("# A\n## \n### C\n# B\n"),
        vec![
            Some(text_name("a", &["A"])),
            None,
            None,
            Some(text_name("a", &["B"]))
        ]
    );
    // It is no section a name finds.
    assert_eq!(section("# \ntext\n", &[""]), None);
}

#[test]
fn a_front_matter_that_is_closed_is_no_section_and_any_other_text_is_all_markdown() {
    // A front matter at the first byte: the `# x` in it is no heading.
    let text = "---\n# x\n---\n# A\nbody\n";
    assert_eq!(listed(text), named(&[&["A"]]));
    assert_eq!(section(text, &["A"]).as_deref(), Some("# A\nbody\n"));
    assert_eq!(section(text, &["x"]), None);
    // The same with CRLF.
    let text = "---\r\n# x\r\n---\r\n# A\r\nbody\r\n";
    assert_eq!(listed(text), named(&[&["A"]]));
    assert_eq!(section(text, &["A"]).as_deref(), Some("# A\r\nbody\r\n"));
    // A `---` in the middle, a paragraph, and another `---`: no metadata block, and the
    // heading after them is a section.
    let text = "intro\n\n---\n\npara\n\n---\n\n# H\n";
    assert_eq!(listed(text), named(&[&["H"]]));
    // A front matter that is not closed is Markdown: the heading in it is one.
    let text = "---\n# x\nsome\n";
    assert_eq!(listed(text), named(&[&["x"]]));
    // After blank lines, or a byte order mark, the `---` opens nothing.
    let text = "\n---\n# x\n---\n# A\n";
    assert_eq!(listed(text), named(&[&["x"], &["A"]]));
    let text = "\u{feff}---\n# x\n---\n# A\n";
    assert_eq!(listed(text), named(&[&["x"], &["A"]]));
    // A misspelt delimiter opens nothing.
    let text = "----\n# x\n----\n# A\n";
    assert_eq!(listed(text), named(&[&["x"], &["A"]]));
}

#[test]
fn a_hostile_text_is_cut_without_a_crash() {
    // A quote nested deeper than a person writes holds a heading, which is not one of
    // the top level.
    let quotes = format!("{}# h\n", "> ".repeat(10_000));
    assert_eq!(listed(&quotes), Vec::<Option<String>>::new());
    // A list nested as deep.
    let items = format!("{}# h\n", "- ".repeat(10_000));
    assert!(listed(&items).is_empty());
    // Many headings: each is a section, and the one name is all of them.
    let many = "# h\nx\n".repeat(50_000);
    assert_eq!(listed(&many).len(), 50_000);
    assert_eq!(section(&many, &["h"]).as_deref(), Some(many.as_str()));
}

// --- what the space extracts, by version ------------------------------------------

/// The SHA-256 of `bytes` in hex, of no kind and no version: what a golden row holds.
fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The fixtures of the golden table, one for each rule of the cut that has bytes to
/// extract, `(stem, text, headings)`: the file `docs/<stem>` with the first ending of
/// [`MARKDOWN`] holds the text, and each of the headings, written as in a name and
/// joined by `::`, is asked of it. The key of a fixture is `<stem>::<headings>`.
const FIXTURES: &[(&str, &str, &[&str])] = &[
    // A section to the next heading of the same or a smaller level, with its
    // sub-sections; the preamble is no section.
    (
        "cut",
        "pre\n\n# A\nbody a\n\n## B\nbody b\n\n# C\nbody c\n",
        &["A", "A::B", "C"],
    ),
    // Headings of underlines.
    (
        "setext",
        "Title\n=====\ntext\n\nSub\n---\nmore\n",
        &["Title", "Title::Sub"],
    ),
    // The lines of a heading are one text, a break being one space, a hard one too.
    (
        "two-lines",
        "Line one\nline two\n===\nx\n",
        &["Line one line two"],
    ),
    (
        "hard-break",
        "Line one  \nline two\n===\nx\n",
        &["Line one line two"],
    ),
    // The parent is the nearest heading before of a smaller level, over a skipped one.
    (
        "parent",
        "# A\n### C\ntext\n## B\nx\n",
        &["A", "A::C", "A::B"],
    ),
    // Siblings of one level, and a level that starts over.
    (
        "restart",
        "## X\na\n## Y\nb\n# Z\nc\n## X\nd\n",
        &["X", "Y", "Z", "Z::X"],
    ),
    // Only the headings of the top level cut: not in a quote, a list, fenced or
    // indented code, or an HTML block.
    (
        "top",
        "# A\n> # Q\n\n- # L\n\n```\n# F\n```\n\n    # indented\n\ntext\n# B\n",
        &["A", "B"],
    ),
    ("html", "# H\n<div>\n# not a heading\n</div>\n", &["H"]),
    // Twins joined in the order of the file; the same text under another parent is
    // another name.
    ("twins", "# A\none\n# B\n# A\ntwo\n", &["A", "B"]),
    (
        "parents",
        "# P\n## A\none\n# Q\n## A\ntwo\n",
        &["P::A", "Q::A"],
    ),
    // Headings that differ only in marks the reader drops are one name.
    ("marks", "# *a*\none\n# a\ntwo\n", &["a"]),
    // Code point by code point: the case counts, nothing is normalized.
    ("case", "# Cafe\u{301}\n# CAFÉ\n", &["Cafe\u{301}", "CAFÉ"]),
    // The bytes as written: a line end is not changed.
    ("crlf", "# A\r\nbody\r\n## B\r\nx\r\n", &["A", "A::B"]),
    // The text of a heading is what its inlines hold; a footnote mark stays.
    (
        "inlines",
        "# *a* `b` [c](http://x) ![img](y.png) <b>d</b> &amp; e\ntext\n# Note[^1]\nn\n",
        &["a b c img d & e", "Note[^1]"],
    ),
    // The white space at the ends of a heading goes, inside it stays.
    ("spaced", "#   Spaced   out  \nx\n", &["Spaced   out"]),
    // A text in brackets the file defines as a link reference says its text.
    ("refs", "# See [ref]\ns\n\n[ref]: http://x\n", &["See ref"]),
    // A heading that begins with `[` is a name.
    ("bracket", "# [Unreleased]\nu\n", &["[Unreleased]"]),
    // `a:b` and `a\:b` write one heading.
    ("colon", "# a:b\ntext\n", &["a:b", r"a\:b"]),
    // `\\` writes a `\` of a heading.
    ("backslash", "# p\\q\nx\n", &[r"p\\q"]),
    // A Markdown escape in a heading reads as the character it escapes.
    ("escaped", "# \\*a\\*\nx\n", &["*a*"]),
    // A heading with no text, or with a control character, has no name, and still
    // ends the section before it.
    ("empty", "# A\na\n# \nb\n", &["A"]),
    ("control", "# A\na\n# x\ty\nb\n", &["A"]),
    // A front matter that is closed is set aside, with LF and with CRLF.
    ("front", "---\n# x\n---\n# A\nbody\n", &["A"]),
    ("front-crlf", "---\r\n# x\r\n---\r\n# A\r\nbody\r\n", &["A"]),
    // A `---` in the middle opens nothing.
    ("middle", "intro\n\n---\n\npara\n\n---\n\n# H\n", &["H"]),
    // One that is not closed, one after blank lines or a byte order mark, and a
    // misspelt delimiter are Markdown like any other text.
    ("open", "---\n# x\nsome\n", &["x"]),
    ("blank", "\n---\n# x\n---\n# A\n", &["x", "A"]),
    ("bom", "\u{feff}---\n# x\n---\n# A\n", &["x", "A"]),
    ("misspelt", "----\n# x\n----\n# A\n", &["x", "A"]),
];

/// What the space extracted of each fixture, by the version of [`INTERPRETATION`] it
/// was fixed at, `(version, key, the text of the section)`. Append only: a row of a
/// past version is kept, and a change adds the rows of a new version; the rows a
/// release shipped are held to their record (`holds_its_shipped_rows`). The space
/// shipped version 1 in 0.5.0 and 0.6.0, so its rows are never changed in place.
/// Written a second time on purpose, by hand and apart from what the space extracts, so
/// that a change of the cut fails here.
///
/// A key is `<stem>::<heading>(::<heading>)*`, each heading written as in a name (`\:`
/// and `\\`); its name is `docs/<stem>` with the first ending of [`MARKDOWN`], then
/// `::` and the rest of the key. So the endings stay out of this file, and a key does
/// not move with the order of the endings.
const EXTRACTED: &[(u32, &str, &str)] = &[
    (1, "cut::A", "# A\nbody a\n\n## B\nbody b\n\n"),
    (1, "cut::A::B", "## B\nbody b\n\n"),
    (1, "cut::C", "# C\nbody c\n"),
    (1, "setext::Title", "Title\n=====\ntext\n\nSub\n---\nmore\n"),
    (1, "setext::Title::Sub", "Sub\n---\nmore\n"),
    (
        1,
        "two-lines::Line one line two",
        "Line one\nline two\n===\nx\n",
    ),
    (
        1,
        "hard-break::Line one line two",
        "Line one  \nline two\n===\nx\n",
    ),
    (1, "parent::A", "# A\n### C\ntext\n## B\nx\n"),
    (1, "parent::A::C", "### C\ntext\n"),
    (1, "parent::A::B", "## B\nx\n"),
    (1, "restart::X", "## X\na\n"),
    (1, "restart::Y", "## Y\nb\n"),
    (1, "restart::Z", "# Z\nc\n## X\nd\n"),
    (1, "restart::Z::X", "## X\nd\n"),
    (
        1,
        "top::A",
        "# A\n> # Q\n\n- # L\n\n```\n# F\n```\n\n    # indented\n\ntext\n",
    ),
    (1, "top::B", "# B\n"),
    (1, "html::H", "# H\n<div>\n# not a heading\n</div>\n"),
    (1, "twins::A", "# A\none\n# A\ntwo\n"),
    (1, "twins::B", "# B\n"),
    (1, "parents::P::A", "## A\none\n"),
    (1, "parents::Q::A", "## A\ntwo\n"),
    (1, "marks::a", "# *a*\none\n# a\ntwo\n"),
    (1, "case::Cafe\u{301}", "# Cafe\u{301}\n"),
    (1, "case::CAFÉ", "# CAFÉ\n"),
    (1, "crlf::A", "# A\r\nbody\r\n## B\r\nx\r\n"),
    (1, "crlf::A::B", "## B\r\nx\r\n"),
    (
        1,
        "inlines::a b c img d & e",
        "# *a* `b` [c](http://x) ![img](y.png) <b>d</b> &amp; e\ntext\n",
    ),
    (1, "inlines::Note[^1]", "# Note[^1]\nn\n"),
    (1, "spaced::Spaced   out", "#   Spaced   out  \nx\n"),
    (1, "refs::See ref", "# See [ref]\ns\n\n[ref]: http://x\n"),
    (1, "bracket::[Unreleased]", "# [Unreleased]\nu\n"),
    (1, "colon::a:b", "# a:b\ntext\n"),
    (1, r"colon::a\:b", "# a:b\ntext\n"),
    (1, r"backslash::p\\q", "# p\\q\nx\n"),
    (1, "escaped::*a*", "# \\*a\\*\nx\n"),
    (1, "empty::A", "# A\na\n"),
    (1, "control::A", "# A\na\n"),
    (1, "front::A", "# A\nbody\n"),
    (1, "front-crlf::A", "# A\r\nbody\r\n"),
    (1, "middle::H", "# H\n"),
    (1, "open::x", "# x\nsome\n"),
    (1, "blank::x", "# x\n---\n"),
    (1, "blank::A", "# A\n"),
    (1, "bom::x", "# x\n---\n"),
    (1, "bom::A", "# A\n"),
    (1, "misspelt::x", "# x\n----\n"),
    (1, "misspelt::A", "# A\n"),
];

/// The name of a key of the golden table: `docs/<stem>` with the first ending of
/// [`MARKDOWN`], then the headings of the key.
fn name_of_key(key: &str) -> ArtifactName {
    let (stem, headings) = key.split_once("::").expect("a key has a heading");
    n(&format!("{}::{headings}", file(&format!("docs/{stem}"))))
}

/// What each fixture is extracted as now, against the rows of `rows` of the version
/// `current`: every mismatch (shown as text), a row of each version up to the current
/// one, none past it, a row of the current one for each fixture, and a fixture for each
/// row of it. A fixture of which nothing is extracted is no fixture of what is
/// extracted, and a key twice in a version of the rows, or twice among the fixtures,
/// is wrong, for only the first would be compared.
fn golden_wrongs(
    rows: &[(u32, &str, &str)],
    current: u32,
    extracted: &[(String, Option<Vec<u8>>)],
) -> Vec<String> {
    let mut wrong = Vec::new();
    let mut seen_rows = BTreeSet::new();
    for (version, key, _) in rows {
        if !seen_rows.insert((*version, *key)) {
            wrong.push(format!("a row of {key:?} of version {version}, twice"));
        }
    }
    let mut seen_fixtures = BTreeSet::new();
    for (key, _) in extracted {
        if !seen_fixtures.insert(key.as_str()) {
            wrong.push(format!("a fixture of {key:?}, twice"));
        }
    }
    for version in 1..=current {
        if !rows.iter().any(|(v, _, _)| *v == version) {
            wrong.push(format!("no row of version {version}: keep the old rows"));
        }
    }
    for (version, key, _) in rows {
        if *version > current {
            wrong.push(format!(
                "a row of {key:?} of version {version}, past {current}"
            ));
        } else if *version == current && !extracted.iter().any(|(k, _)| k == key) {
            wrong.push(format!("a row of version {current} of {key:?}, no fixture"));
        }
    }
    for (key, bytes) in extracted {
        let Some(bytes) = bytes else {
            wrong.push(format!("{key:?}: nothing is extracted of it"));
            continue;
        };
        let now = String::from_utf8_lossy(bytes);
        match rows.iter().find(|(v, k, _)| *v == current && k == key) {
            Some((_, _, text)) => {
                if sha256_hex(text.as_bytes()) != sha256_hex(bytes) {
                    wrong.push(format!("{key:?}:\n  was {text:?}\n  now {now:?}"));
                }
            }
            None => wrong.push(format!(
                "{key:?} has no row, now: ({current}, {key:?}, {now:?}),"
            )),
        }
    }
    wrong
}

/// The fixtures walk the rules of the cut of the module page: each is written under
/// `docs/` and each of its keys is read through the space, as a reading reads it.
#[tokio::test]
async fn what_the_md_section_space_extracts_is_fixed_for_its_interpretation() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for (stem, text, _) in FIXTURES {
        write(root, &file(&format!("docs/{stem}")), text).await;
    }
    let space = MdSectionSpace::new(root.to_path_buf());
    let mut extracted = Vec::new();
    for (stem, _, headings) in FIXTURES {
        for heading in *headings {
            let key = format!("{stem}::{heading}");
            let bytes = space
                .current_at(Side::After, &name_of_key(&key))
                .await
                .unwrap();
            extracted.push((key, bytes));
        }
    }
    let wrong = golden_wrongs(EXTRACTED, INTERPRETATION.get(), &extracted);
    assert!(
        wrong.is_empty(),
        "what the md-section space extracts changed: raise INTERPRETATION and add rows for the new version (keep the old rows)\n{}",
        wrong.join("\n")
    );
}

#[test]
fn the_check_of_the_golden_table_refuses_what_each_of_its_guards_names() {
    let got = |key: &str, text: &str| (key.to_owned(), Some(text.as_bytes().to_vec()));
    let one = |wrong: Vec<String>, says: &str| {
        assert!(
            wrong.len() == 1 && wrong[0].contains(says),
            "{says}: {wrong:?}"
        );
    };
    let rows: &[(u32, &str, &str)] = &[(1, "a::X", "# X\n")];
    // What agrees is no wrong.
    assert_eq!(
        golden_wrongs(rows, 1, &[got("a::X", "# X\n")]),
        Vec::<String>::new()
    );
    // A version with no row.
    one(golden_wrongs(rows, 2, &[]), "no row of version 2");
    // A row past the current version.
    one(
        golden_wrongs(
            &[(1, "a::X", "# X\n"), (2, "a::X", "# X\n")],
            1,
            &[got("a::X", "# X\n")],
        ),
        "past 1",
    );
    // A fixture with no row of the current version.
    one(
        golden_wrongs(rows, 1, &[got("a::X", "# X\n"), got("a::Y", "# Y\n")]),
        "\"a::Y\" has no row",
    );
    // A row of the current version with no fixture.
    one(golden_wrongs(rows, 1, &[]), "no fixture");
    // A fixture of which nothing is extracted.
    one(
        golden_wrongs(rows, 1, &[("a::X".to_owned(), None)]),
        "nothing is extracted",
    );
    // A key twice in a version of the rows, and twice among the fixtures.
    one(
        golden_wrongs(
            &[(1, "a::X", "# X\n"), (1, "a::X", "# Y\n")],
            1,
            &[got("a::X", "# X\n")],
        ),
        "of version 1, twice",
    );
    one(
        golden_wrongs(rows, 1, &[got("a::X", "# X\n"), got("a::X", "# X\n")]),
        "a fixture of \"a::X\", twice",
    );
    // Bytes that are not the row's.
    one(
        golden_wrongs(rows, 1, &[got("a::X", "# X\nmore\n")]),
        "was \"# X\\n\"",
    );
}

#[test]
fn holds_its_shipped_rows() {
    use whyshelf_test_support::shipped::{self, OwnerName};
    let rows: Vec<shipped::Row> = EXTRACTED
        .iter()
        .map(|(version, key, text)| {
            shipped::Row::of_hex(*version, key, &sha256_hex(text.as_bytes())).expect("a row")
        })
        .collect();
    shipped::hold_shipped(OwnerName::new(MARKDOWN.space()).expect("a name"), &rows);
}

// --- what a name comes to over files ----------------------------------------------

#[tokio::test]
async fn a_section_changes_with_its_own_bytes_and_those_of_its_sub_sections_and_no_others() {
    let dir = tempfile::tempdir().unwrap();
    let doc = file("doc");
    let text = "Preamble\n\n# One\nfirst\n\n## Sub\nsub text\n\n# Two\nsecond\n";
    write(dir.path(), &doc, text).await;
    let (one, sub, two) = (
        nm("doc", &["One"]),
        nm("doc", &["One", "Sub"]),
        nm("doc", &["Two"]),
    );
    let before = [
        state(dir.path(), &one).await,
        state(dir.path(), &sub).await,
        state(dir.path(), &two).await,
    ];
    for state in &before {
        assert!(matches!(state, ArtifactState::Present(_)), "{state:?}");
    }

    // An edit of the preamble touches no section.
    write(
        dir.path(),
        &doc,
        &text.replace("Preamble", "Preamble, edited"),
    )
    .await;
    let after = [
        state(dir.path(), &one).await,
        state(dir.path(), &sub).await,
        state(dir.path(), &two).await,
    ];
    assert_eq!(after, before);

    // An edit of a sub-section is an edit of it and of the section that holds it.
    write(
        dir.path(),
        &doc,
        &text.replace("sub text", "sub text, edited"),
    )
    .await;
    let after = [
        state(dir.path(), &one).await,
        state(dir.path(), &sub).await,
        state(dir.path(), &two).await,
    ];
    assert_ne!(after[0], before[0]);
    assert_ne!(after[1], before[1]);
    assert_eq!(after[2], before[2]);

    // An edit of the section that follows touches that one.
    write(dir.path(), &doc, &text.replace("second", "second, edited")).await;
    let after = [
        state(dir.path(), &one).await,
        state(dir.path(), &sub).await,
        state(dir.path(), &two).await,
    ];
    assert_eq!(after[0], before[0]);
    assert_eq!(after[1], before[1]);
    assert_ne!(after[2], before[2]);

    // A section that goes away is absent, and so is a file that goes away.
    write(dir.path(), &doc, "# One\nfirst\n").await;
    assert_eq!(state(dir.path(), &sub).await, ArtifactState::Absent);
    assert_eq!(
        state(dir.path(), &nm("gone", &["One"])).await,
        ArtifactState::Absent
    );
}

#[tokio::test]
async fn the_current_text_of_a_name_is_the_bytes_of_its_section_or_none() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), &file("doc"), "# A\none\n# B\n# A\ntwo\n").await;
    assert_eq!(
        current(dir.path(), &nm("doc", &["A"])).await.as_deref(),
        Some("# A\none\n# A\ntwo\n")
    );
    assert_eq!(
        current(dir.path(), &nm("doc", &["B"])).await.as_deref(),
        Some("# B\n")
    );
    assert_eq!(current(dir.path(), &nm("doc", &["C"])).await, None);
    assert_eq!(current(dir.path(), &nm("none", &["A"])).await, None);
    assert_eq!(current(dir.path(), &n(&file("doc"))).await, None);
}

#[tokio::test]
async fn a_file_that_is_not_text_cannot_be_told() {
    let dir = tempfile::tempdir().unwrap();
    write_bytes(dir.path(), &file("bad"), b"# A\n\xff\xfe\n").await;
    let why = unknown_why(dir.path(), &nm("bad", &["A"])).await;
    assert!(why.contains("not UTF-8"), "{why}");
}

#[tokio::test]
async fn a_text_that_is_no_name_is_told_so_with_why_whatever_is_there() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "data/x.dat", "# A\n").await;
    let name = n("data/x.dat::A");
    let reading = reading(dir.path(), &name).await;
    let why = reading
        .not_a_name_why()
        .expect("no name")
        .as_str()
        .to_owned();
    assert!(why.contains("no Markdown file"), "{why}");
}

// --- a move of a prefix -----------------------------------------------------------

fn moved(
    names: &[ArtifactName],
    from: &str,
    to: &str,
) -> (SpacePrefixes, BTreeMap<ArtifactName, Renamed>) {
    let names: BTreeSet<ArtifactName> = names.iter().cloned().collect();
    let of = PrefixMove::new(NamePrefix::new(from).unwrap(), NamePrefix::new(to).unwrap()).unwrap();
    let (answered, renamed) = renamed(&names, &of).unwrap();
    (answered, renamed.into_iter().collect())
}

#[test]
fn a_prefix_of_headings_ends_only_between_two_headings() {
    let (guide, setup, twin) = (
        nm("docs/guide", &["Guide"]),
        nm("docs/guide", &["Guide", "Setup"]),
        nm("docs/guide", &["Twin"]),
    );
    let (answered, renamed) = moved(
        &[
            guide.clone(),
            setup.clone(),
            twin.clone(),
            nm("docs/guide", &["Guided"]),
        ],
        &text_name("docs/guide", &["Guide"]),
        &text_name("docs/guide", &["Manual"]),
    );
    assert_eq!(answered, SpacePrefixes::Answered);
    assert_eq!(
        renamed[&guide],
        Renamed::Under(nm("docs/guide", &["Manual"]))
    );
    assert_eq!(
        renamed[&setup],
        Renamed::Under(nm("docs/guide", &["Manual", "Setup"]))
    );
    // Another heading, one that only begins with the same characters, and another file
    // are not under it.
    assert_eq!(renamed[&twin], Renamed::Outside);
    assert_eq!(renamed[&nm("docs/guide", &["Guided"])], Renamed::Outside);
}

#[test]
fn a_heading_keeps_the_escapes_it_was_written_with_under_a_new_prefix() {
    let name = nm("a", &[r"x\:y", r"p\\q"]);
    let (_, renamed) = moved(
        std::slice::from_ref(&name),
        &text_name("a", &[r"x\:y"]),
        &text_name("b", &["z"]),
    );
    assert_eq!(renamed[&name], Renamed::Under(nm("b", &["z", r"p\\q"])));
    // A prefix is read with its escapes undone: `x:y` and `x\:y` are one heading.
    let (_, renamed) = moved(
        std::slice::from_ref(&name),
        &text_name("a", &["x:y"]),
        &text_name("b", &["z"]),
    );
    assert_eq!(renamed[&name], Renamed::Under(nm("b", &["z", r"p\\q"])));
}

#[test]
fn a_prefix_of_a_path_moves_the_files_and_keeps_the_headings() {
    let name = nm("docs/guide", &["Guide", "Setup"]);
    let (answered, renamed) = moved(std::slice::from_ref(&name), "docs", "manual/en");
    assert_eq!(answered, SpacePrefixes::Answered);
    assert_eq!(
        renamed[&name],
        Renamed::Under(nm("manual/en/guide", &["Guide", "Setup"]))
    );
    // `doc` is no prefix of `docs`: a part of a path is never cut.
    let (_, renamed) = moved(std::slice::from_ref(&name), "doc", "manual");
    assert_eq!(renamed[&name], Renamed::Outside);
}

#[test]
fn a_prefix_of_the_other_form_or_none_makes_the_names_under_it_unbuildable() {
    let name = nm("docs/guide", &["Guide"]);
    // A path moved to headings, and headings moved to a path.
    let (_, renamed) = moved(std::slice::from_ref(&name), "docs", &text_name("x", &["Y"]));
    assert!(
        matches!(renamed[&name], Renamed::Unbuildable(_)),
        "{renamed:?}"
    );
    let (_, renamed) = moved(
        std::slice::from_ref(&name),
        &text_name("docs/guide", &["Guide"]),
        "elsewhere",
    );
    assert!(
        matches!(renamed[&name], Renamed::Unbuildable(_)),
        "{renamed:?}"
    );
    // A `to` that is no prefix of the space.
    let (_, renamed) = moved(
        std::slice::from_ref(&name),
        "docs",
        &text_name("x", &[r"\[y"]),
    );
    assert!(
        matches!(renamed[&name], Renamed::Unbuildable(_)),
        "{renamed:?}"
    );
    // A `from` that is no prefix of the space is under nothing.
    let (answered, renamed) = moved(
        std::slice::from_ref(&name),
        &text_name("docs/guide", &[""]),
        "x",
    );
    assert!(
        matches!(answered, SpacePrefixes::NotUnder(_)),
        "{answered:?}"
    );
    assert!(renamed.is_empty());
}

// --- the listing ------------------------------------------------------------------

/// `files` under a new root, in a repository of Git (untracked, so listed as files not
/// ignored); none when Git cannot be run here.
async fn in_git(files: &[(&str, &[u8])]) -> Option<tempfile::TempDir> {
    if !conformance::git_runs().await {
        return None;
    }
    let dir = tempfile::tempdir().unwrap();
    for (at, bytes) in files {
        write_bytes(dir.path(), at, bytes).await;
    }
    conformance::isolated_git(dir.path(), &["init", "-q"]).await;
    Some(dir)
}

async fn listing_of(space: &MdSectionSpace, include: &[&str]) -> NameListing {
    space
        .list(Side::After, &select(include), &Vouched::none())
        .await
        .unwrap()
        .answer
}

#[tokio::test]
async fn the_sections_of_the_files_a_selection_takes_are_all_listed_parents_and_children() {
    let files: [(&str, &[u8]); 3] = [
        (&file("docs/a"), b"pre\n# A\n## B\n### C\n# D\n"),
        (&file("docs/b"), b"# A\n"),
        ("docs/notes.txt", b"# not a section\n"),
    ];
    let Some(dir) = in_git(&files).await else {
        return;
    };
    let space = MdSectionSpace::new(dir.path().to_path_buf());
    let listing = listing_of(&space, &["docs/**"]).await;
    let expected: BTreeSet<ArtifactName> = [
        nm("docs/a", &["A"]),
        nm("docs/a", &["A", "B"]),
        nm("docs/a", &["A", "B", "C"]),
        nm("docs/a", &["D"]),
        nm("docs/b", &["A"]),
    ]
    .into_iter()
    .collect();
    assert_eq!(listing, NameListing::All(expected));
    // A selection of one file takes its sections only.
    let listing = listing_of(&space, &[&file("docs/b")]).await;
    assert_eq!(
        listing,
        NameListing::All(BTreeSet::from([nm("docs/b", &["A"])]))
    );
}

#[tokio::test]
async fn a_heading_no_name_is_written_for_keeps_the_listing_from_being_all() {
    let files: [(&str, &[u8]); 1] = [(&file("docs/a"), b"# A\n## \n# B\n")];
    let Some(dir) = in_git(&files).await else {
        return;
    };
    let space = MdSectionSpace::new(dir.path().to_path_buf());
    let NameListing::Some { found, why } = listing_of(&space, &["docs/**"]).await else {
        panic!("a section with no name keeps the listing from being all");
    };
    assert_eq!(
        found,
        BTreeSet::from([nm("docs/a", &["A"]), nm("docs/a", &["B"])])
    );
    assert!(
        why.as_str()
            .contains("1 section(s) whose heading cannot be written as a name of the space"),
        "{}",
        why.as_str()
    );
}

#[tokio::test]
async fn a_file_that_cannot_be_read_whole_is_a_part_of_the_listing_the_file_whole() {
    let files: [(&str, &[u8]); 1] = [(&file("docs/bad"), b"# A\n\xff\n")];
    let Some(dir) = in_git(&files).await else {
        return;
    };
    let space = MdSectionSpace::new(dir.path().to_path_buf());
    let listing = listing_of(&space, &["docs/**"]).await;
    let NameListing::Parted { found, parts } = &listing else {
        panic!("a part: {listing:?}");
    };
    assert!(found.is_empty(), "{found:?}");
    assert_eq!(parts.len(), 1);
    let part = parts.first();
    assert_eq!(
        part.key(),
        &file::name_of(&path("docs/bad")).unwrap(),
        "the part is the file whole, in the space file"
    );
    assert!(matches!(part.read(), PartRead::Unread));
    assert!(part.why().as_str().contains("not UTF-8"), "{}", part.why());
}

#[tokio::test]
async fn a_selection_that_is_none_is_refused_and_a_file_of_another_format_is_not_taken() {
    let files: [(&str, &[u8]); 1] = [("docs/data.toml", b"# not a section\n")];
    let Some(dir) = in_git(&files).await else {
        return;
    };
    let space = MdSectionSpace::new(dir.path().to_path_buf());
    assert!(space.select(&select(&["/a"])).is_err());
    assert_eq!(
        listing_of(&space, &["docs/**"]).await,
        NameListing::All(BTreeSet::new())
    );
}

// --- where a name lives -----------------------------------------------------------

#[tokio::test]
async fn a_section_lives_in_the_file_it_names_and_a_text_that_is_no_name_lives_nowhere() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), &file("doc"), "# A\n").await;
    let space = MdSectionSpace::new(dir.path().to_path_buf());
    let names = BTreeSet::from([nm("doc", &["A"]), nm("doc", &["Missing"]), n("x.dat::A")]);
    let placed = space.places(Side::After, &names).await.unwrap();
    let only = Placement::Only(NonEmptySet::new(path("doc"), []));
    assert_eq!(placed[&nm("doc", &["A"])], only);
    assert_eq!(placed[&nm("doc", &["Missing"])], only);
    assert!(matches!(placed[&n("x.dat::A")], Placement::Unplaced(_)));
}
