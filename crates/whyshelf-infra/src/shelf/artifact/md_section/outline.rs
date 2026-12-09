//! The sections of a Markdown text: where each begins and ends, and the headings that
//! lead to it. Pure: it reads a text and no file, and the one place a Markdown text is
//! cut into sections.
//!
//! The text is read by `pulldown-cmark` 0.11.3 with no option on (`Options::empty()`),
//! which reads the blocks of CommonMark and nothing more: no table, no footnote (so
//! `[^1]` stays the characters it is), no metadata block (it would take a text from a
//! `---` in the middle of a document to the next one and hide the headings between),
//! no heading attribute (`{#id}` would change the characters of a heading). Only the
//! headings of the top level of the document cut it: one in a block quote, an item of
//! a list or an HTML block, and a `#` in a fenced code block, are the text of their
//! section. A front matter that `front_matter` says is closed is set aside before the
//! rest is read; every other text is read whole as Markdown.
//!
//! ```text
//!   text ──front_matter──► Closed { body } ──► read from `body`, offsets put back
//!     │                       └─ any other answer ──► read whole
//!     └─► the headings of the top level, in order: (level, where it begins, its text)
//!          └─► a section runs from its heading to the next heading of the same or a
//!              smaller level (or the end), and holds its sub-sections; its headings
//!              are its own and those of the nearest heading of each smaller level
//!              before it
//! ```

use std::ops::Range;

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use whyshelf_core::domain::location::RelPath;

use super::super::test_listing::{FileTests, ListedTest};
use crate::shelf::front_matter::{FrontMatter, front_matter};

/// The sections of a text, in the order of the text.
#[derive(Debug, Clone)]
pub(super) struct Outline {
    sections: Vec<Section>,
}

/// One section: the headings that lead to it, outermost first and its own last, and the
/// bytes of the text it is.
#[derive(Debug, Clone)]
struct Section {
    headings: Vec<HeadingText>,
    bytes: Range<usize>,
}

/// The text of a heading, or that it has none a name can write.
#[derive(Debug, Clone, PartialEq, Eq)]
enum HeadingText {
    /// What the heading says: not empty, with no control character.
    Text(String),
    /// A heading with no text, or with a control character: a name cannot hold it.
    Unwritable,
}

/// What a name comes to in a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Found {
    /// The bytes of each section with these headings, one after another in the order of
    /// the text.
    There(Vec<u8>),
    /// No section has them.
    Absent,
}

/// A heading of the top level, as the parser found it.
struct Heading {
    level: u8,
    start: usize,
    text: HeadingText,
}

/// The level of a heading, 1 to 6.
fn rank(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

/// The text of a heading from what its inline events say, the white space at its ends
/// dropped: unwritable when it is empty or holds a control character.
fn heading_text(said: &str) -> HeadingText {
    let said = said.trim();
    if said.is_empty() || said.chars().any(char::is_control) {
        HeadingText::Unwritable
    } else {
        HeadingText::Text(said.to_owned())
    }
}

/// The headings of the top level of `text` after its front matter, in order.
fn headings(text: &str) -> Vec<Heading> {
    // A front matter closed is set aside; anything else (none, one that opens and does
    // not close, a mark or blank lines before the line `---`) is Markdown.
    let from = match front_matter(text) {
        FrontMatter::Closed { body, .. } => body,
        FrontMatter::Unclosed { .. }
        | FrontMatter::Displaced { .. }
        | FrontMatter::BadOpening
        | FrontMatter::MarkerOpens
        | FrontMatter::None => 0,
    };
    let mut found = Vec::new();
    // How many blocks (and inlines) are open: a heading begins the top level at 0.
    let mut depth = 0usize;
    // The heading of the top level that is open: its level, where it begins, and what
    // its inlines say so far.
    let mut open: Option<(u8, usize, String)> = None;
    for (event, range) in Parser::new_ext(&text[from..], Options::empty()).into_offset_iter() {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                if depth == 0 {
                    open = Some((rank(level), from + range.start, String::new()));
                }
                depth += 1;
            }
            Event::Start(_) => depth += 1,
            Event::End(TagEnd::Heading(_)) => {
                depth = depth.saturating_sub(1);
                if let Some((level, start, said)) = open.take() {
                    found.push(Heading {
                        level,
                        start,
                        text: heading_text(&said),
                    });
                }
            }
            Event::End(_) => depth = depth.saturating_sub(1),
            // The characters of the text and of the code, which a link, an image and
            // an emphasis only wrap; an inline HTML tag says nothing.
            Event::Text(said) | Event::Code(said) => {
                if let Some((_, _, text)) = open.as_mut() {
                    text.push_str(&said);
                }
            }
            Event::SoftBreak | Event::HardBreak => {
                if let Some((_, _, text)) = open.as_mut() {
                    text.push(' ');
                }
            }
            _ => {}
        }
    }
    found
}

/// The sections of `text`: the one place a text is cut into them.
pub(super) fn outline(text: &str) -> Outline {
    let found = headings(text);
    let mut sections = Vec::with_capacity(found.len());
    // The headings that lead to the one at hand: each of a smaller level than the next.
    let mut path: Vec<(u8, HeadingText)> = Vec::new();
    for (i, heading) in found.iter().enumerate() {
        while path
            .last()
            .is_some_and(|(level, _)| *level >= heading.level)
        {
            path.pop();
        }
        path.push((heading.level, heading.text.clone()));
        let end = found[i + 1..]
            .iter()
            .find(|next| next.level <= heading.level)
            .map_or(text.len(), |next| next.start);
        sections.push(Section {
            headings: path.iter().map(|(_, text)| text.clone()).collect(),
            bytes: heading.start..end,
        });
    }
    Outline { sections }
}

impl Outline {
    /// What the headings `wanted` (outermost first) come to in `text`, the text this
    /// outline was made of: the bytes of every section they lead to, in the order of
    /// the text, or that there is none. Headings are equal when their characters are,
    /// code point by code point.
    pub(super) fn find(&self, text: &str, wanted: &[String]) -> Found {
        let mut bytes = Vec::new();
        let mut any = false;
        for section in &self.sections {
            let same = section.headings.len() == wanted.len()
                && section.headings.iter().zip(wanted).all(
                    |(heading, wanted)| matches!(heading, HeadingText::Text(t) if t == wanted),
                );
            if same {
                any = true;
                bytes.extend_from_slice(&text.as_bytes()[section.bytes.clone()]);
            }
        }
        if any {
            Found::There(bytes)
        } else {
            Found::Absent
        }
    }

    /// The names of the sections, each of a file at `file`, in the order of the text
    /// (a name that two sections have is given by each, the listing keeps one); a
    /// section a name cannot be written for is counted, not named.
    pub(super) fn names(&self, file: &RelPath) -> FileTests {
        let found = self
            .sections
            .iter()
            .map(|section| {
                let texts: Option<Vec<&str>> = section
                    .headings
                    .iter()
                    .map(|heading| match heading {
                        HeadingText::Text(text) => Some(text.as_str()),
                        HeadingText::Unwritable => None,
                    })
                    .collect();
                match texts.and_then(|texts| super::written(file, &texts)) {
                    Some(name) => ListedTest::Named(name),
                    None => ListedTest::Unwritable,
                }
            })
            .collect();
        FileTests::Whole(found)
    }
}
