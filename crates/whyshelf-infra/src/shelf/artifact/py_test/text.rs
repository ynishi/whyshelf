//! The text of a test, which a reading hashes: fixed by the golden table for
//! interpretation 1.
//!
//! It runs from the first decorator (or the `def`) to the end of the suite. Each
//! logical line is on a line of its own: its tokens joined by one space, after as many
//! tabs as its block is deep below the `def`. Comments, blank lines and the breaks of
//! continued lines are gone; literals are kept exactly as written. The docstring (the
//! first statement of the body when it is one string literal, or plain string
//! literals one after another) is left out, also in a `def` written on one line. Twins come in the order of the file, one
//! empty line between.
//!
//! What a test holds beyond its own text is printed by [`of_ranges`], a frame of each
//! file: each logical line of the file that keeps a token, at its depth in the whole
//! file, its tokens kept joined by one space; no docstring is left out.

use super::super::test_held::TokenRange;
use super::index::Span;
use super::lex::{Tk, Tokens};

/// The tokens of `ranges` (apart, in order) of a file lexed as `tokens`, printed as
/// one run: each logical line of the file with a token kept, after as many tabs as its
/// first token is deep in the file (the indents before it less the dedents, counted
/// over every token of the file, kept or not), its tokens kept joined by one space,
/// and a line end. A line none of whose tokens is kept is not printed, so two ranges
/// apart are joined as two lines are, never run together.
pub(super) fn of_ranges(tokens: &Tokens<'_>, ranges: &[TokenRange]) -> String {
    let mut out = String::new();
    let mut depth = 0usize;
    // The depth of the line now read, and its tokens kept.
    let mut line_depth: Option<usize> = None;
    let mut line: Vec<usize> = Vec::new();
    let mut next = 0usize;
    let flush = |out: &mut String, line_depth: &mut Option<usize>, line: &mut Vec<usize>| {
        if let Some(depth) = line_depth.take()
            && !line.is_empty()
        {
            for _ in 0..depth {
                out.push('\t');
            }
            for (n, &i) in line.iter().enumerate() {
                if n > 0 {
                    out.push(' ');
                }
                out.push_str(tokens.text(i));
            }
            out.push('\n');
        }
        line.clear();
    };
    for i in 0..tokens.len() {
        match tokens.kind(i) {
            Some(Tk::Indent) => depth += 1,
            Some(Tk::Dedent) => depth = depth.saturating_sub(1),
            Some(Tk::Newline) => flush(&mut out, &mut line_depth, &mut line),
            _ => {
                line_depth.get_or_insert(depth);
                while ranges.get(next).is_some_and(|range| range.end <= i) {
                    next += 1;
                }
                if ranges.get(next).is_some_and(|range| range.start <= i) {
                    line.push(i);
                }
            }
        }
    }
    flush(&mut out, &mut line_depth, &mut line);
    out
}

/// The text of the tests at `spans`, in the order given.
pub(super) fn of(tokens: &Tokens<'_>, spans: &[Span]) -> String {
    let mut out = String::new();
    for (n, span) in spans.iter().enumerate() {
        if n > 0 {
            out.push('\n');
        }
        one(tokens, *span, &mut out);
    }
    out
}

/// The text of one test.
fn one(tokens: &Tokens<'_>, span: Span, out: &mut String) {
    let end = span.end.min(tokens.len());
    let mut depth = 0usize;
    // The first statement of the body may be a docstring: it is the first line after
    // the first indent.
    let mut body_starts = false;
    let mut docstring_possible = true;
    let mut i = span.start;
    while i < end {
        match tokens.kind(i) {
            Some(Tk::Indent) => {
                depth += 1;
                if docstring_possible {
                    body_starts = true;
                }
                i += 1;
            }
            Some(Tk::Dedent) => {
                depth = depth.saturating_sub(1);
                i += 1;
            }
            Some(Tk::Newline) => i += 1,
            _ => {
                let mut line_end = i;
                while line_end < end && tokens.kind(line_end) != Some(Tk::Newline) {
                    line_end += 1;
                }
                let only_strings = (i..line_end).all(|j| tokens.kind(j) == Some(Tk::Str));
                if docstring_possible
                    && !body_starts
                    && let Some(skip) = one_line_docstring(tokens, i, line_end)
                {
                    docstring_possible = false;
                    for _ in 0..depth {
                        out.push('\t');
                    }
                    let mut first = true;
                    for j in (i..line_end).filter(|j| !skip.contains(j)) {
                        if !first {
                            out.push(' ');
                        }
                        first = false;
                        out.push_str(tokens.text(j));
                    }
                    out.push('\n');
                    i = line_end + 1;
                    continue;
                }
                if body_starts {
                    body_starts = false;
                    docstring_possible = false;
                    if only_strings {
                        i = line_end + 1;
                        continue;
                    }
                }
                for _ in 0..depth {
                    out.push('\t');
                }
                for j in i..line_end {
                    if j > i {
                        out.push(' ');
                    }
                    out.push_str(tokens.text(j));
                }
                out.push('\n');
                i = line_end + 1;
            }
        }
    }
}

/// The tokens of the docstring of a `def` written on one line (`def f(): "doc"; x`),
/// with the `;` after it: the plain string literals right after the colon that ends
/// the header, when they are the whole first statement. `None` when the line is no
/// `def`, its suite starts on the next line, or the first statement is no docstring.
fn one_line_docstring(
    tokens: &Tokens<'_>,
    start: usize,
    line_end: usize,
) -> Option<std::ops::Range<usize>> {
    let def = if tokens.text(start) == "async" {
        start + 1
    } else {
        start
    };
    if tokens.kind(def) != Some(Tk::Name) || tokens.text(def) != "def" {
        return None;
    }
    let mut depth = 0usize;
    let mut colon = None;
    for j in def..line_end {
        if tokens.kind(j) != Some(Tk::Op) {
            continue;
        }
        match tokens.text(j) {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => depth = depth.saturating_sub(1),
            ":" if depth == 0 => {
                colon = Some(j);
                break;
            }
            _ => {}
        }
    }
    let first = colon? + 1;
    let mut after = first;
    while after < line_end && tokens.kind(after) == Some(Tk::Str) {
        after += 1;
    }
    if after == first {
        return None;
    }
    if after == line_end {
        Some(first..after)
    } else if tokens.is_op(after, ";") {
        Some(first..after + 1)
    } else {
        None
    }
}

#[cfg(test)]
#[path = "text_tests.rs"]
mod tests;
