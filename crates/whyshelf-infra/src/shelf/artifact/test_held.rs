//! What a test holds beyond its own text, for the spaces of tests outside Rust
//! (`js-test`, `py-test`): the one rule of the test side ([`TestSide`]), the tokens each
//! file keeps and the one place two keeps are joined ([`KeptRanges`], [`HeldParts`]),
//! the frames of the text ([`HeldParts::print`]), and the bound of the holding walk of
//! one name ([`hold`]).
//!
//! The module knows no language. An adapter walks from a test by the static names it
//! reads, asks [`TestSide::of`] whether each file it reaches is of the test side, and
//! keeps, file by file, ranges of the tokens it lexed, the bytes of a file it does not
//! lex, or the absence of a file. When the walk ends the text is printed once: this
//! module writes the frames, and the adapter prints the tokens of each file kept, given
//! the ranges it keeps.
//!
//! # The test side
//!
//! A file of the project is of the test side when any of these holds, judged in this
//! order (the first one is the why):
//!
//! 1. its name is `conftest.py`;
//! 2. its stem (its name without its last extension: `cart.test.ts` → `cart.test`),
//!    cut into words at `.`, `-`, `_` and where a lower case letter is followed by an
//!    upper case one, has one of the words `test`, `tests`, `testing`, `spec`, in any
//!    case (`test_cart.py`, `cart.spec.js`, `testUtils.js`, `setupTests.ts`; not
//!    `latest.ts`, nor `contest.py`);
//! 3. one of the directories of its path is written `test`, `tests`, `testing`, `spec`,
//!    `__tests__`, `__mocks__` or `fixtures`;
//! 4. it is the test's own file.
//!
//! No setting of a runner is read. A space that changes this rule raises its version
//! once it is released.
//!
//! # Keeps, and how two are joined
//!
//! What a file keeps is the union of the tokens each keep of it keeps:
//!
//! - a keep of units keeps the tokens of its ranges;
//! - a keep of context keeps every token of the file that is in no range cut, the cut
//!   taken token by token, so ranges cut may nest or overlap;
//! - the union is taken in one place ([`KeptRanges::union`]), and is the same whatever
//!   order the keeps came in.
//!
//! A file kept by its bytes or by its absence is kept so once: a keep of another kind
//! that comes after it for the same path leaves it as it was.
//!
//! # The text
//!
//! When nothing is kept beyond the test's own text, the text is the own text alone.
//! Else it is a run of frames, each cut by the lengths it carries, so that no text
//! and no path can make two runs of frames read alike:
//!
//! ```text
//!   #@ <bytes of the path> <bytes of the text> <path>\n<text>    tokens kept of a file
//!   #= <bytes of the path> <path> <64 hex>\n                      a file by the sha256 of its bytes
//!   #! <bytes of the path> <path>\n                               no file there
//! ```
//!
//! The frames come in this order: the own text (`#@`, the own file, always); the
//! context kept of the own file (`#@`, the same path); then each other file, in the
//! order of the bytes of its path. A file that keeps no token has no frame. The order
//! depends on the keeps alone, never on the order the walk made them in.

use std::collections::{BTreeMap, BTreeSet};

use whyshelf_core::domain::location::RelPath;

use super::test_listing::{
    Reached, Settled, Sources, Step, Unsettle, WalkBounds, WalkBudget, settle,
};

/// The name of the one file of the test side by its name alone.
const CONFTEST: &str = "conftest.py";

/// The words of a stem that make a file of the test side, compared in any case.
const NAME_WORDS: [&str; 4] = ["test", "tests", "testing", "spec"];

/// The directories that make a file below them of the test side, compared as written.
const TEST_DIRS: [&str; 7] = [
    "test",
    "tests",
    "testing",
    "spec",
    "__tests__",
    "__mocks__",
    "fixtures",
];

/// Why a file is of the test side of a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum TestSideWhy {
    /// Its name is `conftest.py`.
    Conftest,
    /// Its stem has this word, as written in the stem.
    NameWord(String),
    /// It is below a directory of this name.
    Dir(String),
    /// It is the test's own file.
    OwnFile,
}

/// Whether a file is of the test side: held when a test reaches it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Side {
    /// Of the test side, and why.
    Test(TestSideWhy),
    /// Not of the test side: the code a test tries, never held.
    Tested,
}

/// The one rule of the test side (on the module page), for every space of tests.
pub(super) struct TestSide;

impl TestSide {
    /// Whether the file at `path` is of the test side, for a test whose own file is
    /// `own`.
    pub(super) fn of(path: &RelPath, own: &RelPath) -> Side {
        let (dirs, name) = match path.as_str().rsplit_once('/') {
            Some((dirs, name)) => (Some(dirs), name),
            None => (None, path.as_str()),
        };
        if name == CONFTEST {
            return Side::Test(TestSideWhy::Conftest);
        }
        if let Some(word) = words(stem(name))
            .into_iter()
            .find(|word| NAME_WORDS.iter().any(|w| word.eq_ignore_ascii_case(w)))
        {
            return Side::Test(TestSideWhy::NameWord(word.to_owned()));
        }
        if let Some(dir) = dirs
            .into_iter()
            .flat_map(|dirs| dirs.split('/'))
            .find(|dir| TEST_DIRS.contains(dir))
        {
            return Side::Test(TestSideWhy::Dir(dir.to_owned()));
        }
        if path == own {
            return Side::Test(TestSideWhy::OwnFile);
        }
        Side::Tested
    }
}

/// The name without its last extension; a name whose only `.` is its first character
/// has no extension.
fn stem(name: &str) -> &str {
    match name.rfind('.') {
        None | Some(0) => name,
        Some(dot) => &name[..dot],
    }
}

/// The words of a stem: cut at `.`, `-`, `_`, and between a lower case letter and an
/// upper case one that follows it; no word is empty.
fn words(stem: &str) -> Vec<&str> {
    let mut words = Vec::new();
    for part in stem.split(['.', '-', '_']) {
        let mut start = 0;
        let mut after_lower = false;
        for (at, ch) in part.char_indices() {
            if after_lower && ch.is_uppercase() {
                words.push(&part[start..at]);
                start = at;
            }
            after_lower = ch.is_lowercase();
        }
        words.push(&part[start..]);
    }
    words.retain(|word| !word.is_empty());
    words
}

/// A range of tokens of one file: the index of its first token and one past its last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct TokenRange {
    pub(super) start: usize,
    pub(super) end: usize,
}

/// The tokens one file keeps: ranges apart from one another (none touches another),
/// in the order of their positions. The one place two keeps are joined.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct KeptRanges(Vec<TokenRange>);

impl KeptRanges {
    /// Every token of `0..tokens` but those in `cut` (cut ranges may nest or overlap).
    pub(super) fn context(tokens: usize, cut: &BTreeSet<TokenRange>) -> Self {
        let cut = Self::units(cut.iter().copied());
        let mut kept = Vec::with_capacity(cut.0.len().saturating_add(1));
        let mut at = 0;
        for range in cut.0 {
            if range.start >= tokens {
                break;
            }
            if range.start > at {
                kept.push(TokenRange {
                    start: at,
                    end: range.start,
                });
            }
            at = at.max(range.end);
        }
        if at < tokens {
            kept.push(TokenRange {
                start: at,
                end: tokens,
            });
        }
        Self(kept)
    }

    /// The tokens of `ranges` (which may nest or overlap).
    pub(super) fn units(ranges: impl IntoIterator<Item = TokenRange>) -> Self {
        Self::apart(ranges.into_iter().collect())
    }

    /// The tokens either keeps: the union, made apart and in order again.
    pub(super) fn union(self, other: Self) -> Self {
        let mut ranges = self.0;
        ranges.extend(other.0);
        Self::apart(ranges)
    }

    /// The ranges kept: apart from one another, in the order of their positions.
    pub(super) fn ranges(&self) -> &[TokenRange] {
        &self.0
    }

    /// Whether no token is kept.
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The tokens of `ranges`, as ranges apart and in order: an empty range keeps
    /// nothing, and two that overlap or touch are one.
    fn apart(mut ranges: Vec<TokenRange>) -> Self {
        ranges.retain(|range| range.start < range.end);
        ranges.sort_unstable();
        let mut joined: Vec<TokenRange> = Vec::with_capacity(ranges.len());
        for range in ranges {
            match joined.last_mut() {
                Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
                _ => joined.push(range),
            }
        }
        Self(joined)
    }
}

/// What one file keeps for one test.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Kept {
    /// Ranges of its tokens.
    Tokens(KeptRanges),
    /// Its bytes, by their sha256 (a file the space does not lex).
    Bytes([u8; 32]),
    /// No file there (a relative path that finds none).
    Missing,
}

impl Kept {
    /// What a file keeps once `later` is kept of it too: the union of two keeps of
    /// tokens; a keep by bytes or by absence, or a keep of another kind after one of
    /// tokens, leaves what was kept first.
    fn join(self, later: Self) -> Self {
        match (self, later) {
            (Self::Tokens(earlier), Self::Tokens(later)) => Self::Tokens(earlier.union(later)),
            (earlier, _) => earlier,
        }
    }

    /// Whether it gives the file a frame.
    fn has_frame(&self) -> bool {
        match self {
            Self::Tokens(ranges) => !ranges.is_empty(),
            Self::Bytes(_) | Self::Missing => true,
        }
    }
}

/// What a test holds beyond its own text, by file; printed once when the walk ends.
#[derive(Debug)]
pub(super) struct HeldParts {
    own: RelPath,
    files: BTreeMap<RelPath, Kept>,
}

impl HeldParts {
    /// Nothing held yet, for a test whose own file is `own`.
    pub(super) fn new(own: RelPath) -> Self {
        Self {
            own,
            files: BTreeMap::new(),
        }
    }

    /// Keep the units `ranges` of `file`: joined (`union`) with what is kept of it.
    #[cfg_attr(not(test), allow(dead_code, reason = "py-test keeps units"))]
    pub(super) fn keep_units(
        &mut self,
        file: &RelPath,
        ranges: impl IntoIterator<Item = TokenRange>,
    ) {
        self.keep(file, Kept::Tokens(KeptRanges::units(ranges)));
    }

    /// Keep `file`, of `tokens` tokens, as context: `KeptRanges::context(tokens, cut)`,
    /// joined (`union`) with what is kept of it.
    pub(super) fn keep_context(
        &mut self,
        file: &RelPath,
        tokens: usize,
        cut: &BTreeSet<TokenRange>,
    ) {
        self.keep(file, Kept::Tokens(KeptRanges::context(tokens, cut)));
    }

    /// Keep `file` by the sha256 of its bytes.
    pub(super) fn keep_bytes(&mut self, file: &RelPath, sha256: [u8; 32]) {
        self.keep(file, Kept::Bytes(sha256));
    }

    /// Keep the absence of `file`.
    pub(super) fn keep_missing(&mut self, file: &RelPath) {
        self.keep(file, Kept::Missing);
    }

    /// Whether anything is kept beyond the test's own text.
    pub(super) fn is_empty(&self) -> bool {
        !self.files.values().any(Kept::has_frame)
    }

    /// The text (on the module page): `own_text` alone when nothing is kept; else the
    /// frames. Each file that keeps tokens is printed by `render`, given its
    /// `KeptRanges::ranges()` (apart, in order); a file that keeps no token has no
    /// frame.
    pub(super) fn print(
        self,
        own_text: &str,
        mut render: impl FnMut(&RelPath, &[TokenRange]) -> String,
    ) -> String {
        if self.is_empty() {
            return own_text.to_owned();
        }
        let Self { own, mut files } = self;
        let mut out = String::new();
        text_frame(&mut out, &own, own_text);
        if let Some(kept) = files.remove(&own) {
            frame(&mut out, &own, &kept, &mut render);
        }
        for (path, kept) in &files {
            frame(&mut out, path, kept, &mut render);
        }
        out
    }

    /// The one place a keep of a file is joined with what is kept of it.
    fn keep(&mut self, file: &RelPath, kept: Kept) {
        let joined = match self.files.remove(file) {
            Some(earlier) => earlier.join(kept),
            None => kept,
        };
        self.files.insert(file.clone(), joined);
    }
}

/// The frame of `file` as `kept` keeps it, written to `out`: none for a file that keeps
/// no token.
fn frame<F>(out: &mut String, file: &RelPath, kept: &Kept, render: &mut F)
where
    F: FnMut(&RelPath, &[TokenRange]) -> String,
{
    match kept {
        Kept::Tokens(ranges) if ranges.is_empty() => {}
        Kept::Tokens(ranges) => text_frame(out, file, &render(file, ranges.ranges())),
        Kept::Bytes(sha256) => out.push_str(&format!(
            "#= {} {} {}\n",
            file.as_str().len(),
            file.as_str(),
            hex(sha256)
        )),
        Kept::Missing => {
            out.push_str(&format!("#! {} {}\n", file.as_str().len(), file.as_str()));
        }
    }
}

/// The frame of a text of `file`, written to `out`.
fn text_frame(out: &mut String, file: &RelPath, text: &str) {
    out.push_str(&format!(
        "#@ {} {} {}\n",
        file.as_str().len(),
        text.len(),
        file.as_str()
    ));
    out.push_str(text);
}

/// A sha256 in lower case hex.
fn hex(sha256: &[u8; 32]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(64);
    for byte in sha256 {
        out.push(char::from(DIGITS[usize::from(byte >> 4)]));
        out.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
    }
    out
}

/// The most paths the holding walk of one name asks for.
pub(super) const MAX_HELD_FETCHES: usize = 128;
/// The most bytes of other files the holding walk of one name uses.
pub(super) const MAX_HELD_BYTES: u64 = 16 * 1024 * 1024;
/// The bounds of the holding walk of one name.
pub(super) const HELD_BOUNDS: WalkBounds = WalkBounds {
    fetches: MAX_HELD_FETCHES,
    bytes: MAX_HELD_BYTES,
};

/// Run the holding walk of one name to its end, with a budget of its own
/// (`WalkBudget::new(HELD_BOUNDS)`): `settle` with that budget. A file another name's
/// walk read before is counted again, so what one name holds does not depend on what
/// else was asked.
pub(super) async fn hold<P: Unsettle>(
    sources: &mut Sources<'_>,
    first: Step<P>,
    resume: impl Fn(P, Reached) -> Step<P> + Clone + Send + 'static,
) -> Settled<P::Answer> {
    let mut budget = WalkBudget::new(HELD_BOUNDS);
    settle(sources, &mut budget, first, resume).await
}

#[cfg(test)]
#[path = "test_held_tests.rs"]
mod tests;
