//! The lexer of the space `py-test`: Python source into a flat list of tokens, in one
//! loop with no recursion, so that no nesting of the source can exhaust the stack.
//!
//! It reads logical lines, `INDENT` and `DEDENT`, brackets, strings and numbers, and
//! the f-strings and t-strings of PEP 701 (nested quotes, nested f-strings,
//! conversions, format specs with fields, `{{` and `}}`, comments and line ends inside
//! a field). It parses no expression. Anything it cannot read is a [`LexFault`], and
//! the file cannot be told.
//!
//! An f-string or a t-string is one token, whatever it holds: the tokens inside its
//! fields are read (to find where it ends) and left out.

use std::cell::Cell;
use std::fmt;

use whyshelf_core::domain::location::RelPath;

use super::MAX_DEPTH;

/// Whether `c` may start an identifier: an ASCII letter, `_`, or a character beyond
/// ASCII that is neither white space nor U+FEFF. Lenient: Python reads identifiers
/// through NFKC and XID, which this does not; it errs only toward a file that lexes
/// here and not in CPython. The one helper of the lexer and of the grammar of a name.
pub(super) fn ident_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_' || (!c.is_ascii() && !c.is_whitespace() && c != '\u{feff}')
}

/// Whether `c` may continue an identifier: [`ident_start`] or an ASCII digit.
pub(super) fn ident_part(c: char) -> bool {
    ident_start(c) || c.is_ascii_digit()
}

/// What a token is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tk {
    /// An identifier or a keyword.
    Name,
    /// A number.
    Number,
    /// A string literal that is no bytes and no f-string (`r`, `u` allowed).
    Str,
    /// A bytes literal.
    Bytes,
    /// An f-string or a t-string, whole.
    Template,
    /// An operator or a delimiter.
    Op,
    /// The end of a logical line.
    Newline,
    /// The start of a block: no text.
    Indent,
    /// The end of a block: no text.
    Dedent,
}

/// One token: its kind and where its text lies in the source (bytes).
#[derive(Debug, Clone, Copy)]
pub(super) struct Token {
    pub(super) kind: Tk,
    pub(super) start: u32,
    pub(super) end: u32,
}

/// The tokens of a source, with the source they are read from.
#[derive(Debug)]
pub(super) struct Tokens<'a> {
    src: &'a str,
    toks: Vec<Token>,
    /// The byte where each line starts.
    lines: Vec<u32>,
    /// The last place told: its byte, and the characters of its line before it, so that
    /// the places of the statements of one very long line cost its length once.
    last: Cell<(u32, usize)>,
}

impl Tokens<'_> {
    /// How many tokens.
    pub(super) fn len(&self) -> usize {
        self.toks.len()
    }

    /// The kind of token `i`.
    pub(super) fn kind(&self, i: usize) -> Option<Tk> {
        self.toks.get(i).map(|t| t.kind)
    }

    /// The text of token `i` as written; empty for a token that has none.
    pub(super) fn text(&self, i: usize) -> &str {
        match self.toks.get(i) {
            Some(t) => &self.src[t.start as usize..t.end as usize],
            None => "",
        }
    }

    /// Whether token `i` is the operator or delimiter `op`.
    pub(super) fn is_op(&self, i: usize, op: &str) -> bool {
        self.kind(i) == Some(Tk::Op) && self.text(i) == op
    }

    /// Whether token `i` is the name `word`.
    pub(super) fn is_name(&self, i: usize, word: &str) -> bool {
        self.kind(i) == Some(Tk::Name) && self.text(i) == word
    }

    /// The line and the column of the start of token `i`, from 1, the column in
    /// characters.
    pub(super) fn place(&self, i: usize) -> (u32, u32) {
        let at = self.toks.get(i).map_or(0, |t| t.start);
        let line = self.lines.partition_point(|&s| s <= at).max(1);
        let from = self.lines.get(line - 1).copied().unwrap_or(0);
        // A mark of byte order is skipped, as the lexer skips it: no column.
        let from = if from == 0 {
            bom_len(self.src).min(at)
        } else {
            from
        };
        // Counted on from the last place told when it is on this line, before it.
        let (last_at, last_chars) = self.last.get();
        let (base, chars) = if last_at >= from && last_at <= at {
            (last_at, last_chars)
        } else {
            (from, 0)
        };
        let before = chars + self.src[base as usize..at as usize].chars().count();
        self.last.set((at, before));
        let column = before + 1;
        (
            u32::try_from(line).unwrap_or(u32::MAX),
            u32::try_from(column).unwrap_or(u32::MAX),
        )
    }
}

/// Why a source does not lex.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum FaultKind {
    /// A character no token starts with.
    Unexpected(char),
    /// A string that is not closed on its line, or at all.
    UnterminatedString,
    /// An f-string that is not closed, or a brace in it that does not pair.
    BadTemplate(&'static str),
    /// A bracket that is not closed by the end of the file.
    Unclosed(char),
    /// A closing bracket that closes nothing, or another kind of bracket.
    Unmatched(char),
    /// An indent that no earlier one matches, or tabs and spaces that disagree.
    Indentation(&'static str),
    /// A `\` that continues nothing.
    Backslash,
    /// Brackets, indents or fields of f-strings nested deeper than [`MAX_DEPTH`].
    TooDeep,
}

impl fmt::Display for FaultKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unexpected(c) => write!(f, "no token starts with {c:?}"),
            Self::UnterminatedString => f.write_str("a string is not closed"),
            Self::BadTemplate(why) => write!(f, "an f-string or t-string is wrong: {why}"),
            Self::Unclosed(c) => write!(f, "`{c}` is not closed"),
            Self::Unmatched(c) => write!(f, "`{c}` closes nothing it matches"),
            Self::Indentation(why) => f.write_str(why),
            Self::Backslash => f.write_str("a `\\` continues no line"),
            Self::TooDeep => write!(f, "nests deeper than {MAX_DEPTH}"),
        }
    }
}

/// Why a source does not lex, and where (line and column from 1, in characters).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct LexFault {
    pub(super) kind: FaultKind,
    pub(super) line: u32,
    pub(super) column: u32,
}

impl LexFault {
    /// Why the file at `path` cannot be told, in the words of a reading: where it does
    /// not lex and why, or that it nests deeper than the lexer reads. The one place the
    /// two are told apart.
    pub(super) fn said(&self, path: &RelPath) -> String {
        match self.kind {
            FaultKind::TooDeep => {
                format!("{path} nests deeper than {MAX_DEPTH}, and is not read further")
            }
            ref kind => format!(
                "{path} does not lex as Python at {}:{}: {kind}",
                self.line, self.column
            ),
        }
    }
}

/// What is open while lexing: the brackets of the code, and the parts of an f-string.
#[derive(Debug, Clone, Copy)]
enum Frame {
    /// `(`, `[` or `{` of the code.
    Bracket(char),
    /// An f-string or t-string: the text of it, up to its quote.
    Text(Quote),
    /// A replacement field `{ … }` of one.
    Field,
    /// The format spec of a field (after its `:`): text, up to the `}` of the field.
    Spec(Quote),
}

/// How an f-string is quoted.
#[derive(Debug, Clone, Copy)]
struct Quote {
    mark: u8,
    triple: bool,
    raw: bool,
}

/// The operators and delimiters, the longest first.
const LONG_OPS: &[&str] = &[
    "**=", "//=", ">>=", "<<=", "...", "**", "//", ">>", "<<", "<=", ">=", "==", "!=", "->", "+=",
    "-=", "*=", "/=", "%=", "&=", "|=", "^=", "@=", ":=", "<>",
];

/// The one-character operators and delimiters.
const SHORT_OPS: &str = "+-*/%@&|^~<>=.,:;()[]{}";

/// The prefixes of a string, in lower case.
const PREFIXES: &[&str] = &["r", "u", "b", "f", "t", "br", "rb", "fr", "rf", "tr", "rt"];

/// The width of a tab stop.
const TAB: u32 = 8;

/// The state of the lexer.
struct Lexer<'a> {
    src: &'a str,
    b: &'a [u8],
    i: usize,
    toks: Vec<Token>,
    frames: Vec<Frame>,
    /// How many f-strings are open: while any is, no token is kept.
    templates: usize,
    /// The start of the outermost f-string open.
    template_start: usize,
    /// The columns of the open blocks: by tabs of eight, and by tabs of one.
    indents: Vec<(u32, u32)>,
    at_line_start: bool,
    line_has_tokens: bool,
}

/// Lexes `src`, or says why it cannot be.
pub(super) fn lex(src: &str) -> Result<Tokens<'_>, LexFault> {
    let mut lexer = Lexer {
        src,
        b: src.as_bytes(),
        i: bom_len(src) as usize,
        toks: Vec::new(),
        frames: Vec::new(),
        templates: 0,
        template_start: 0,
        indents: vec![(0, 0)],
        at_line_start: true,
        line_has_tokens: false,
    };
    match lexer.run() {
        Ok(()) => Ok(Tokens {
            src,
            toks: lexer.toks,
            lines: line_starts(src),
            last: Cell::new((0, 0)),
        }),
        Err((kind, at)) => Err(fault_at(src, kind, at)),
    }
}

/// The byte where each line of `src` starts, with `\n`, `\r\n` and `\r` as line ends.
fn line_starts(src: &str) -> Vec<u32> {
    let b = src.as_bytes();
    let mut starts = vec![0];
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\r' if b.get(i + 1) == Some(&b'\n') => {
                i += 2;
                starts.push(u32::try_from(i).unwrap_or(u32::MAX));
            }
            b'\r' | b'\n' => {
                i += 1;
                starts.push(u32::try_from(i).unwrap_or(u32::MAX));
            }
            _ => i += 1,
        }
    }
    starts
}

/// The bytes of the mark of byte order `src` starts with: 3, or 0 when it has none.
fn bom_len(src: &str) -> u32 {
    if src.starts_with('\u{feff}') { 3 } else { 0 }
}

/// The fault `kind` at the byte `at` of `src`.
fn fault_at(src: &str, kind: FaultKind, at: usize) -> LexFault {
    let at = at.min(src.len());
    let starts = line_starts(src);
    let line = starts.partition_point(|&s| s as usize <= at).max(1);
    let from = starts.get(line - 1).copied().unwrap_or(0) as usize;
    // A mark of byte order is skipped, as the lexer skips it: no column.
    let from = if from == 0 {
        bom_len(src) as usize
    } else {
        from
    };
    let from = from.min(at);
    let column = src.get(from..at).map_or(1, |s| s.chars().count() + 1);
    LexFault {
        kind,
        line: u32::try_from(line).unwrap_or(u32::MAX),
        column: u32::try_from(column).unwrap_or(u32::MAX),
    }
}

/// A fault and the byte it is at.
type Failed = (FaultKind, usize);

impl Lexer<'_> {
    fn run(&mut self) -> Result<(), Failed> {
        while self.i < self.b.len() {
            match self.frames.last() {
                Some(Frame::Text(q) | Frame::Spec(q)) => {
                    let q = *q;
                    self.text(q)?;
                }
                _ => self.code()?,
            }
        }
        if let Some(frame) = self.frames.last() {
            return Err(match frame {
                Frame::Bracket(c) => (FaultKind::Unclosed(*c), self.i),
                Frame::Field => (FaultKind::Unclosed('{'), self.i),
                Frame::Text(_) | Frame::Spec(_) => (
                    FaultKind::BadTemplate("it is not closed"),
                    self.template_start,
                ),
            });
        }
        let end = u32::try_from(self.b.len()).unwrap_or(u32::MAX);
        if self.line_has_tokens {
            self.push(Tk::Newline, end, end);
        }
        for _ in 1..self.indents.len() {
            self.push(Tk::Dedent, end, end);
        }
        Ok(())
    }

    /// Keeps a token, unless an f-string is open, which holds it.
    fn push(&mut self, kind: Tk, start: u32, end: u32) {
        if self.templates == 0 {
            self.toks.push(Token { kind, start, end });
            if !matches!(kind, Tk::Newline | Tk::Indent | Tk::Dedent) {
                self.line_has_tokens = true;
            }
        }
    }

    fn at(&self, i: usize) -> u8 {
        self.b.get(i).copied().unwrap_or(0)
    }

    fn char_at(&self, i: usize) -> Option<char> {
        self.src.get(i..).and_then(|s| s.chars().next())
    }

    fn open(&mut self, frame: Frame) -> Result<(), Failed> {
        if self.frames.len() >= MAX_DEPTH {
            return Err((FaultKind::TooDeep, self.i));
        }
        self.frames.push(frame);
        Ok(())
    }

    /// The length of the line end at `i`, none when there is not one.
    fn line_end(&self, i: usize) -> usize {
        match self.at(i) {
            b'\r' if self.at(i + 1) == b'\n' => 2,
            b'\r' | b'\n' => 1,
            _ => 0,
        }
    }

    /// One step of code: the white space, a comment, a line end, or a token.
    fn code(&mut self) -> Result<(), Failed> {
        if self.at_line_start && self.frames.is_empty() {
            return self.indentation();
        }
        let c = self.at(self.i);
        match c {
            b' ' | b'\t' | 0x0c => self.i += 1,
            b'\n' | b'\r' => {
                let at = u32::try_from(self.i).unwrap_or(u32::MAX);
                self.i += self.line_end(self.i);
                if self.frames.is_empty() {
                    if self.line_has_tokens {
                        self.push(Tk::Newline, at, at);
                        self.line_has_tokens = false;
                    }
                    self.at_line_start = true;
                }
            }
            b'#' => {
                while self.i < self.b.len() && self.line_end(self.i) == 0 {
                    self.i += 1;
                }
            }
            b'\\' => {
                let n = self.line_end(self.i + 1);
                if n == 0 {
                    return Err((FaultKind::Backslash, self.i));
                }
                self.i += 1 + n;
            }
            b'0'..=b'9' => self.number(),
            b'.' if self.at(self.i + 1).is_ascii_digit() => self.number(),
            b'"' | b'\'' => self.string(self.i, Tk::Str, false)?,
            _ => {
                let Some(ch) = self.char_at(self.i) else {
                    return Err((FaultKind::Unexpected('\u{fffd}'), self.i));
                };
                if ident_start(ch) {
                    self.name()?;
                } else {
                    self.operator(ch)?;
                }
            }
        }
        Ok(())
    }

    /// The indentation at the start of a line of code: a blank or comment line has
    /// none to read; any other gives an `Indent` or `Dedent`s.
    fn indentation(&mut self) -> Result<(), Failed> {
        let (mut col, mut alt) = (0u32, 0u32);
        let mut j = self.i;
        loop {
            match self.at(j) {
                b' ' => {
                    col += 1;
                    alt += 1;
                }
                b'\t' => {
                    col = (col / TAB + 1) * TAB;
                    alt += 1;
                }
                0x0c => {
                    col = 0;
                    alt = 0;
                }
                _ => break,
            }
            j += 1;
        }
        if j >= self.b.len() || self.line_end(j) > 0 || self.at(j) == b'#' {
            // Nothing on this line: its end is read as code, and starts no logical line.
            self.i = j;
            self.at_line_start = false;
            return self.skip_blank();
        }
        let at = u32::try_from(j).unwrap_or(u32::MAX);
        let (top_col, top_alt) = self.indents.last().copied().unwrap_or((0, 0));
        if col > top_col {
            if alt <= top_alt {
                return Err((FaultKind::Indentation("tabs and spaces disagree"), j));
            }
            if self.indents.len() > MAX_DEPTH {
                return Err((FaultKind::TooDeep, j));
            }
            self.indents.push((col, alt));
            self.push(Tk::Indent, at, at);
        } else if col == top_col {
            if alt != top_alt {
                return Err((FaultKind::Indentation("tabs and spaces disagree"), j));
            }
        } else {
            while self.indents.last().is_some_and(|&(c, _)| c > col) {
                self.indents.pop();
                self.push(Tk::Dedent, at, at);
            }
            match self.indents.last() {
                Some(&(c, a)) if c == col && a == alt => {}
                Some(&(c, _)) if c == col => {
                    return Err((FaultKind::Indentation("tabs and spaces disagree"), j));
                }
                _ => {
                    return Err((
                        FaultKind::Indentation("a dedent matches no earlier indent"),
                        j,
                    ));
                }
            }
        }
        self.i = j;
        self.at_line_start = false;
        Ok(())
    }

    /// A line with nothing on it: its comment and its end are skipped, and the next
    /// line starts a logical line.
    fn skip_blank(&mut self) -> Result<(), Failed> {
        while self.i < self.b.len() && self.line_end(self.i) == 0 {
            self.i += 1;
        }
        self.i += self.line_end(self.i);
        self.at_line_start = true;
        Ok(())
    }

    fn number(&mut self) {
        let start = self.i;
        let hex = matches!(self.at(self.i + 1), b'x' | b'X') && self.at(self.i) == b'0';
        if self.at(self.i) == b'.' {
            self.i += 1;
        }
        loop {
            let c = self.at(self.i);
            if c.is_ascii_alphanumeric() || c == b'_' {
                let exponent = matches!(c, b'e' | b'E') && !hex;
                self.i += 1;
                if exponent && matches!(self.at(self.i), b'+' | b'-') {
                    self.i += 1;
                }
            } else if c == b'.' {
                self.i += 1;
            } else {
                break;
            }
        }
        self.push(
            Tk::Number,
            u32::try_from(start).unwrap_or(u32::MAX),
            u32::try_from(self.i).unwrap_or(u32::MAX),
        );
    }

    /// An identifier, or a string with a prefix.
    fn name(&mut self) -> Result<(), Failed> {
        let start = self.i;
        let mut end = start;
        while let Some(c) = self.char_at(end) {
            if !ident_part(c) {
                break;
            }
            end += c.len_utf8();
        }
        let word = &self.src[start..end];
        let quote = self.at(end);
        if (quote == b'"' || quote == b'\'')
            && word.len() <= 2
            && PREFIXES.contains(&word.to_ascii_lowercase().as_str())
        {
            let lower = word.to_ascii_lowercase();
            let raw = lower.contains('r');
            let kind = if lower.contains('b') {
                Tk::Bytes
            } else if lower.contains('f') || lower.contains('t') {
                Tk::Template
            } else {
                Tk::Str
            };
            self.i = end;
            return self.string(start, kind, raw);
        }
        self.i = end;
        self.push(
            Tk::Name,
            u32::try_from(start).unwrap_or(u32::MAX),
            u32::try_from(end).unwrap_or(u32::MAX),
        );
        Ok(())
    }

    /// A string whose token starts at `start` (its prefix) and whose quote is at
    /// `self.i`.
    fn string(&mut self, start: usize, kind: Tk, raw: bool) -> Result<(), Failed> {
        let mark = self.at(self.i);
        let triple = self.at(self.i + 1) == mark && self.at(self.i + 2) == mark;
        if kind == Tk::Template {
            if self.templates == 0 {
                self.template_start = start;
            }
            let quote = Quote { mark, triple, raw };
            self.i += if triple { 3 } else { 1 };
            self.open(Frame::Text(quote))?;
            self.templates += 1;
            return Ok(());
        }
        self.i += if triple { 3 } else { 1 };
        loop {
            let Some(&c) = self.b.get(self.i) else {
                return Err((FaultKind::UnterminatedString, start));
            };
            if c == b'\\' {
                // The next character is escaped: a quote, a backslash, a line end.
                let n = self.line_end(self.i + 1);
                self.i += if n > 0 {
                    1 + n
                } else {
                    1 + self.char_at(self.i + 1).map_or(1, char::len_utf8)
                };
            } else if c == mark {
                if !triple {
                    self.i += 1;
                    break;
                }
                if self.at(self.i + 1) == mark && self.at(self.i + 2) == mark {
                    self.i += 3;
                    break;
                }
                self.i += 1;
            } else if !triple && self.line_end(self.i) > 0 {
                return Err((FaultKind::UnterminatedString, start));
            } else {
                self.i += self.char_at(self.i).map_or(1, char::len_utf8);
            }
        }
        self.push(
            kind,
            u32::try_from(start).unwrap_or(u32::MAX),
            u32::try_from(self.i).unwrap_or(u32::MAX),
        );
        Ok(())
    }

    /// The text of an f-string, or of the spec of a field, up to what ends or opens a
    /// part of it.
    fn text(&mut self, quote: Quote) -> Result<(), Failed> {
        let in_spec = matches!(self.frames.last(), Some(Frame::Spec(_)));
        while self.i < self.b.len() {
            let c = self.at(self.i);
            if c == b'\\' {
                // `\N{NAME}` of a string that is not raw is a character; any other
                // escape skips what follows it, but a brace, which still opens or
                // closes a field.
                if !quote.raw && self.at(self.i + 1) == b'N' && self.at(self.i + 2) == b'{' {
                    let mut j = self.i + 3;
                    while self.at(j) != b'}' {
                        if j >= self.b.len() || self.line_end(j) > 0 {
                            return Err((FaultKind::BadTemplate("a \\N{…} is not closed"), self.i));
                        }
                        j += 1;
                    }
                    self.i = j + 1;
                } else if matches!(self.at(self.i + 1), b'{' | b'}') {
                    self.i += 1;
                } else {
                    let n = self.line_end(self.i + 1);
                    self.i += if n > 0 {
                        1 + n
                    } else {
                        1 + self.char_at(self.i + 1).map_or(1, char::len_utf8)
                    };
                }
            } else if c == quote.mark
                && (!quote.triple || (self.at(self.i + 1) == c && self.at(self.i + 2) == c))
            {
                if in_spec {
                    return Err((
                        FaultKind::BadTemplate("a quote ends the string inside a format spec"),
                        self.i,
                    ));
                }
                self.i += if quote.triple { 3 } else { 1 };
                self.frames.pop();
                self.templates -= 1;
                if self.templates == 0 {
                    self.toks.push(Token {
                        kind: Tk::Template,
                        start: u32::try_from(self.template_start).unwrap_or(u32::MAX),
                        end: u32::try_from(self.i).unwrap_or(u32::MAX),
                    });
                    self.line_has_tokens = true;
                }
                return Ok(());
            } else if c == b'{' {
                if !in_spec && self.at(self.i + 1) == b'{' {
                    self.i += 2;
                } else {
                    self.i += 1;
                    return self.open(Frame::Field);
                }
            } else if c == b'}' {
                if in_spec {
                    // The `}` closes the field: the code reads it.
                    self.frames.pop();
                    return Ok(());
                }
                if self.at(self.i + 1) == b'}' {
                    self.i += 2;
                } else {
                    return Err((
                        FaultKind::BadTemplate("a single `}` is no part of the text"),
                        self.i,
                    ));
                }
            } else if !quote.triple && self.line_end(self.i) > 0 {
                return Err((FaultKind::UnterminatedString, self.template_start));
            } else {
                self.i += self.char_at(self.i).map_or(1, char::len_utf8);
            }
        }
        Err((
            FaultKind::BadTemplate("it is not closed"),
            self.template_start,
        ))
    }

    fn operator(&mut self, ch: char) -> Result<(), Failed> {
        let start = self.i;
        let at_field_top = matches!(self.frames.last(), Some(Frame::Field));
        if at_field_top {
            match ch {
                ':' => {
                    self.i += 1;
                    let Some(Frame::Text(q) | Frame::Spec(q)) = self
                        .frames
                        .iter()
                        .rev()
                        .find(|f| matches!(f, Frame::Text(_) | Frame::Spec(_)))
                    else {
                        return Err((FaultKind::Unexpected(':'), start));
                    };
                    let q = *q;
                    return self.open(Frame::Spec(q));
                }
                '!' if self.at(start + 1) != b'=' => {
                    // A conversion: `!r`, `!s`, `!a`.
                    self.i += 1;
                    return Ok(());
                }
                _ => {}
            }
        }
        let rest = &self.src[start..];
        let len = LONG_OPS
            .iter()
            .find(|op| rest.starts_with(**op))
            .map(|op| op.len());
        if let Some(len) = len {
            self.i += len;
            self.push(
                Tk::Op,
                u32::try_from(start).unwrap_or(u32::MAX),
                u32::try_from(self.i).unwrap_or(u32::MAX),
            );
            return Ok(());
        }
        if !SHORT_OPS.contains(ch) {
            return Err((FaultKind::Unexpected(ch), start));
        }
        match ch {
            '(' | '[' | '{' => self.open(Frame::Bracket(ch))?,
            ')' | ']' => match self.frames.last() {
                Some(Frame::Bracket(open)) if matches!((open, ch), ('(', ')') | ('[', ']')) => {
                    self.frames.pop();
                }
                _ => return Err((FaultKind::Unmatched(ch), start)),
            },
            '}' => match self.frames.last() {
                Some(Frame::Bracket('{') | Frame::Field) => {
                    self.frames.pop();
                }
                _ => return Err((FaultKind::Unmatched(ch), start)),
            },
            _ => {}
        }
        self.i += 1;
        // The `}` that closes a field is the end of it: the text goes on.
        self.push(
            Tk::Op,
            u32::try_from(start).unwrap_or(u32::MAX),
            u32::try_from(self.i).unwrap_or(u32::MAX),
        );
        Ok(())
    }
}

#[cfg(test)]
#[path = "lex_tests.rs"]
mod tests;
