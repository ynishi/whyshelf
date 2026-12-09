//! Where the front matter of a text is, and the judgements of a line it rests on: the
//! one place they are made, for the readers of a Markdown text that are siblings and
//! depend on each other not at all (the documents of the books, and the sections of a
//! Markdown file named by a link).
//!
//! A front matter is opened by a line that is exactly `---` as the very first line of
//! the text, and closed by the next line that is exactly `---`. Lines end at `\r\n`,
//! `\r` or `\n`, as the normalization rule of the domain splits them, and a line is
//! judged with the `\r`, the spaces and the tabs at its end not counted, so the text as
//! written and the text after the normalization rule have the same answer; only the
//! offsets differ. Nothing here reads the YAML, and `+++` is no delimiter.

use std::ops::Range;

/// How a text stands to a front matter: the one place "no front matter" is defined.
///
/// The rule, on the lines of the text:
///
/// 1. The first line is `---`: a front matter opens. One that a later line closes is
///    [`FrontMatter::Closed`]; one never closed is [`FrontMatter::Unclosed`].
/// 2. Otherwise, set aside a leading byte order mark (U+FEFF) and every blank line
///    before the first line with anything on it. When there is no such line (the
///    empty text, a text of blank lines, a lone mark), or that line neither begins
///    with `---` nor starts a merge conflict (4.), the text holds *no front matter at
///    all* ([`FrontMatter::None`]): a Markdown file that begins with a heading or a
///    paragraph, with `---` only later (a thematic break), is one.
/// 3. Otherwise that line begins with `---` and is not the exact opening at the first
///    byte: the text tried to open a front matter, and did not. Two ways it did not:
///    - The line is exactly `---`, in the wrong place (a mark or blank lines come
///      before it): a front matter in the wrong place ([`FrontMatter::Displaced`]).
///    - The line is `----`, `---x` or `--- x`: the delimiter is misspelt
///      ([`FrontMatter::BadOpening`]).
/// 4. Otherwise that line is the start of a merge conflict (`<<<<<<<`, [`Marker::Start`]):
///    the text may be a file whose two sides each open a front matter
///    ([`FrontMatter::MarkerOpens`]). Only the shape of the line is judged here.
///
/// The offsets are of the text given, in bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FrontMatter {
    /// A front matter opened and was closed: `yaml` is what lies between the two
    /// lines, and `body` is where the text after the closing line begins.
    Closed {
        /// The bytes between the opening line and the closing line.
        yaml: Range<usize>,
        /// Where the text after the closing line begins.
        body: usize,
    },
    /// The first line is `---` and no later line closes it; `rest` is where the text
    /// after the opening line begins.
    Unclosed {
        /// Where the text after the opening line begins.
        rest: usize,
    },
    /// The first line with anything on it is exactly `---`, but a mark or blank lines
    /// come before it; `rest` is where the text after that line begins.
    Displaced {
        /// Where the text after the misplaced opening line begins.
        rest: usize,
    },
    /// The first line with anything on it begins with `---` and is not exactly it: the
    /// delimiter is misspelt.
    BadOpening,
    /// The first line with anything on it starts a merge conflict.
    MarkerOpens,
    /// No front matter at all.
    None,
}

/// A line of a text: what it says without its break, and where it is.
#[derive(Debug, Clone, Copy)]
struct Line<'t> {
    /// The line without its line break.
    content: &'t str,
    /// Where the line begins.
    start: usize,
    /// Where the text after the line, and its break, begins.
    end: usize,
}

/// The lines of a text from an offset on, ending at `\r\n`, `\r` or `\n`. The text
/// after the last break is a line when it is not empty.
struct Lines<'t> {
    text: &'t str,
    at: usize,
}

impl<'t> Lines<'t> {
    fn from(text: &'t str, at: usize) -> Self {
        Self { text, at }
    }
}

impl<'t> Iterator for Lines<'t> {
    type Item = Line<'t>;

    fn next(&mut self) -> Option<Line<'t>> {
        if self.at >= self.text.len() {
            return None;
        }
        let start = self.at;
        let bytes = self.text.as_bytes();
        // Only the ASCII `\r` and `\n` are looked for, so every cut is at a
        // character's boundary.
        let content_end = bytes[start..]
            .iter()
            .position(|b| *b == b'\n' || *b == b'\r')
            .map_or(bytes.len(), |n| start + n);
        let end = match bytes.get(content_end) {
            Some(b'\r') if bytes.get(content_end + 1) == Some(&b'\n') => content_end + 2,
            Some(_) => content_end + 1,
            None => content_end,
        };
        self.at = end;
        Some(Line {
            content: &self.text[start..content_end],
            start,
            end,
        })
    }
}

/// A line as it is judged: without its break, and without the spaces and tabs at its
/// end (and without a `\r` that a text not yet normalized leaves there).
fn judged(line: &str) -> &str {
    line.trim_end_matches(['\n', '\r', ' ', '\t'])
}

/// Whether a line is the delimiter of a front matter, opening or closing: exactly
/// `---`, not counting its line break, nor the spaces and tabs at its end. The one
/// place the question is answered.
pub(crate) fn is_delimiter(line: &str) -> bool {
    judged(line) == "---"
}

/// Whether a line tries to be the delimiter that opens a front matter: it begins with
/// `---`. One that is not exactly the delimiter ([`is_delimiter`]) is a mistyped
/// opening. The one place the question is answered.
pub(crate) fn tries_to_open(line: &str) -> bool {
    line.starts_with("---")
}

/// A line of the markers a merge conflict leaves in a text.
///
/// ```text
///   <<<<<<< ours        Start    the side that was here
///   ||||||| base        Base     the common ancestor (diff3 and zdiff3 only)
///   =======             Middle   between the sides
///   >>>>>>> theirs      End      the side that came
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Marker {
    /// `<<<<<<<`: the side that was here.
    Start,
    /// `|||||||`: the common ancestor.
    Base,
    /// `=======`: between the sides.
    Middle,
    /// `>>>>>>>`: the side that came.
    End,
}

/// The marker a line is, if it is one: seven of the marker's character, then white
/// space or the end of the line. The one place the shape of a marker is known. The
/// length is fixed at seven; the `conflict-marker-size` attribute is not read.
pub(crate) fn marker(line: &str) -> Option<Marker> {
    let line = judged(line);
    [
        ("<<<<<<<", Marker::Start),
        ("|||||||", Marker::Base),
        ("=======", Marker::Middle),
        (">>>>>>>", Marker::End),
    ]
    .into_iter()
    .find_map(|(seven, marker)| {
        let rest = line.strip_prefix(seven)?;
        rest.chars()
            .next()
            .is_none_or(char::is_whitespace)
            .then_some(marker)
    })
}

/// A text without the byte order mark it may begin with: what the first line with
/// anything on it is looked for in, and what the lines of a conflict are read from.
/// The one place the mark is set aside.
pub(crate) fn without_mark(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

/// How a text stands to a front matter ([`FrontMatter`]): the one place it is judged.
pub(crate) fn front_matter(text: &str) -> FrontMatter {
    let mut lines = Lines::from(text, 0);
    let mut candidate = None;
    for (n, line) in lines.by_ref().enumerate() {
        if n == 0 && is_delimiter(line.content) {
            return closing(text, line.end);
        }
        // The mark is set aside from the first line only.
        let content = if n == 0 {
            without_mark(line.content)
        } else {
            line.content
        };
        if !judged(content).is_empty() {
            candidate = Some((line, content));
            break;
        }
    }
    match candidate {
        None => FrontMatter::None,
        Some((line, content)) if is_delimiter(content) => FrontMatter::Displaced { rest: line.end },
        Some((_, content)) if tries_to_open(content) => FrontMatter::BadOpening,
        Some((_, content)) if marker(content) == Some(Marker::Start) => FrontMatter::MarkerOpens,
        Some(_) => FrontMatter::None,
    }
}

/// A front matter opened by the line that ends at `rest`: closed by the next line that
/// is the delimiter, or never.
fn closing(text: &str, rest: usize) -> FrontMatter {
    Lines::from(text, rest)
        .find(|line| is_delimiter(line.content))
        .map_or(FrontMatter::Unclosed { rest }, |line| FrontMatter::Closed {
            yaml: rest..line.start,
            body: line.end,
        })
}

#[cfg(test)]
mod tests {
    use whyshelf_core::domain::shelf::doc::normalize;

    use super::*;

    /// The same answer, but for the offsets, as the text as written and as normalized.
    fn same_kind(a: &FrontMatter, b: &FrontMatter) -> bool {
        std::mem::discriminant(a) == std::mem::discriminant(b)
    }

    #[test]
    fn what_is_no_front_matter_is_stated_once_and_its_edges_are_exact() {
        use FrontMatter::{BadOpening, Closed, Displaced, MarkerOpens, None, Unclosed};
        let closed = "---\nid: x\n---\nbody\n";
        assert_eq!(
            front_matter(closed),
            Closed {
                yaml: 4..10,
                body: 14
            }
        );
        assert_eq!(&closed[4..10], "id: x\n");
        assert_eq!(&closed[14..], "body\n");
        assert_eq!(front_matter("---\nid: x\n"), Unclosed { rest: 4 });
        assert_eq!(front_matter("---"), Unclosed { rest: 3 });
        assert_eq!(
            front_matter("---\n---"),
            Closed {
                yaml: 4..4,
                body: 7
            }
        );
        // A mark or blank lines before the first line: in the wrong place.
        assert_eq!(
            front_matter("\u{feff}---\nid: x\n---\n"),
            Displaced { rest: 7 }
        );
        assert_eq!(front_matter("\n---\nid: x\n---\n"), Displaced { rest: 5 });
        assert_eq!(front_matter("\u{feff}\n\n---\n"), Displaced { rest: 9 });
        // A delimiter that is misspelt, or that starts a conflict.
        assert_eq!(front_matter("----\nid: x\n---\n"), BadOpening);
        assert_eq!(front_matter("--- x\n---\n"), BadOpening);
        assert_eq!(front_matter("---x\n"), BadOpening);
        assert_eq!(front_matter("<<<<<<< ours\n---\n"), MarkerOpens);
        assert_eq!(front_matter("\n\n<<<<<<<\n"), MarkerOpens);
        // Nothing before a heading or a paragraph is a front matter, whatever follows.
        assert_eq!(front_matter(""), None);
        assert_eq!(front_matter("\n\n \t\n"), None);
        assert_eq!(front_matter("\u{feff}"), None);
        assert_eq!(front_matter("# Title\n\n---\nid: x\n---\n"), None);
        assert_eq!(front_matter("text\n---\n"), None);
        assert_eq!(front_matter("  ---\n"), None);
        assert_eq!(front_matter("=======\n---\n"), None);
        // A mark that is not at the very start is a character like any other.
        assert_eq!(front_matter("\n\u{feff}---\n"), None);
    }

    #[test]
    fn a_text_as_written_and_after_the_normalization_rule_have_the_same_answer() {
        for text in [
            "---\nid: x\n---\nbody\n",
            "---\r\nid: x\r\n---\r\nbody\r\n",
            "---\rid: x\r---\rbody\r",
            "---\r\r\nid: x\n---",
            "--- \t\nid: x\n--- \nbody",
            "---\nid: x\n",
            "---\nid: x\n--- x\n",
            "\u{feff}---\nid: x\n---\n",
            "\u{feff}  \n---\n",
            "\n\n---\nid: x\n---\n",
            "\r\n\r\n---\r\nid: x\r\n---\r\n",
            "----\n",
            "--- x\n",
            "<<<<<<< ours\n---\nid: a\n=======\n---\nid: b\n>>>>>>> theirs\n",
            "<<<<<<<\r\n",
            "# heading\n\n---\n",
            "",
            "\n",
            " \t \n",
            "---",
            "---\n---",
        ] {
            let written = front_matter(text);
            let normalized = front_matter(&normalize(text));
            assert!(
                same_kind(&written, &normalized),
                "{text:?}: {written:?} as written, {normalized:?} normalized"
            );
        }
    }

    #[test]
    fn the_yaml_and_the_body_of_a_closed_front_matter_are_cut_at_the_lines_of_the_text() {
        for (text, yaml, body) in [
            ("---\r\nid: x\r\n---\r\nbody\r\n", "id: x\r\n", "body\r\n"),
            ("---\rid: x\r---\rbody", "id: x\r", "body"),
            ("--- \t\nid: x\n--- \nbody\n", "id: x\n", "body\n"),
            ("---\n---\n", "", ""),
            ("---\nid: x\n---", "id: x\n", ""),
        ] {
            let FrontMatter::Closed { yaml: y, body: b } = front_matter(text) else {
                panic!("{text:?} is closed");
            };
            assert_eq!(&text[y], yaml, "{text:?}");
            assert_eq!(&text[b..], body, "{text:?}");
        }
    }

    #[test]
    fn a_line_is_a_delimiter_or_a_marker_whatever_ends_it() {
        for line in ["---", "---\n", "---\r\n", "---\r", "--- \t", "---\t\n"] {
            assert!(is_delimiter(line), "{line:?}");
        }
        for line in ["--", "----", "--- x", " ---", "- --", "-- -"] {
            assert!(!is_delimiter(line), "{line:?}");
        }
        assert!(tries_to_open("----") && tries_to_open("--- x") && !tries_to_open("--"));
        assert_eq!(marker("<<<<<<< ours\r\n"), Some(Marker::Start));
        assert_eq!(marker("|||||||"), Some(Marker::Base));
        assert_eq!(marker("=======\t\n"), Some(Marker::Middle));
        assert_eq!(marker(">>>>>>> theirs"), Some(Marker::End));
        assert_eq!(marker("<<<<<<"), None);
        assert_eq!(marker("<<<<<<<<"), None);
        assert_eq!(marker("=======x"), None);
        assert_eq!(without_mark("\u{feff}a"), "a");
        assert_eq!(without_mark("a\u{feff}"), "a\u{feff}");
    }
}
