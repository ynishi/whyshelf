//! What a literal specifier a held text writes comes to: the one resolver of a
//! specifier ([`resolve`]), and where the manual mock of a module a literal
//! `jest.mock` or `vi.mock` names is looked for ([`Lookup::mocks`]). The rules are on
//! the page of the module of the space (`js_test`), "What runs with a test".
//!
//! ```text
//!   written in a held text: import … from '<s>', import '<s>', export … from '<s>',
//!   require('<s>'), import('<s>'); jest.mock('<s>'), vi.mock('<s>')
//!     ├─ not `./` or `../` ───────────────────► Package (outside the project)
//!     ├─ leaves the root, or names no path ───► outside the project
//!     └─ the path as written, then, for a JavaScript ending, each TypeScript substitute
//!          ├─ every file there of those, an ending js-test lexes ──► Files (all, in order)
//!          ├─ the path as written there, any other ending ────────► Bytes
//!          └─ none there: + each ending of a script, then + /index and each
//!               ├─ the first file there, an ending js-test lexes ──► Files (one)
//!               ├─ the first file there, any other ────────────────► Bytes
//!               └─ none there ─────────────────────────────────────► Missing (the path as written)
//!   a manual mock: __mocks__/<name>.js .mjs .cjs .jsx .ts .tsx beside the module found
//!          ├─ the first file there ──► Files (one)
//!          └─ none there ────────────► no mock
//! ```
//!
//! Whether a file found is held is not decided here: that is whether it is of the
//! test side (`test_held::TestSide`).
//!
//! Whether a `require(…)` or `import(…)` of no literal is a call or a definition
//! ([`written`]) is read from the list the name is in, by these, each decided in one
//! place:
//!
//! | decision | the one place | used by |
//! |---|---|---|
//! | what a `{` opens: a body of members, a block of statements (a case's, a label's, a class's `static` block too), a function's body, anything else | `Lexed::opens` | the index of a level (`== Opens::LevelBlock`), [`containers`] |
//! | the body of a class, an interface or an enum | `Lexed::body_of` | [`containers`], which tells `Lexed::opens` |
//! | a `{` that belongs to a return type, as the index reads it (`>` alone ends type arguments) | `Lexed::typed_brace` | `Lexed::body_after` |
//! | a token that closes a list of type arguments in a return type (`>`, `>>`, `>>>`) | `Lexed::closes_type_arguments` | `Lexed::signature_type_brace` (what `Lexed::opens` and [`containers`] read), the end of a typed signature at a line end in [`containers`] |
//! | the `:` of a case, a default or a label | `Lexed::statement_colon` | the index of a level, [`containers`] |
//! | a line end that ends a statement | `Lexed::line_ends_statement` | `Lexed::starts_statement`, [`begins_member`], [`containers`] (the end of a typed signature) |
//! | the list a name is in | [`containers`] | [`written`] |
//! | a call or a definition | [`defines`] (with [`begins_member`]) | [`written`] |
//!
//! The lexer's mark of where the body of a `class`, `interface`, `enum` or
//! `namespace` waits, which tells a block from an object for the rule of the regular
//! expression, is no input of `Lexed::opens`: it takes the `{` of a type in `class
//! X<T extends { a: 1 }> {`, which `Lexed::body_of` steps over. The search of
//! [`containers`] for the body of a signature with a return type is its own, not
//! `Lexed::body_after`'s, and so is its rule of a `{` that belongs to a type: the
//! index's keeps `>` alone, so that every text it makes is as it was, and the
//! search of a signature's body takes `>>` and `>>>` too, so that the body after
//! `): Promise<Map<K, V>>` holds statements.

use std::collections::HashMap;

use whyshelf_core::domain::location::RelPath;
use whyshelf_core::domain::nonempty::NonEmptyVec;

use super::super::test_held::TokenRange;
use super::super::test_listing::{Fetched, ReadFault};
use super::{Around, CLASS_KEYWORDS, Delim, EXTENSIONS, Lexed, Opens, Tk, decode, strip_ends};

/// The endings of a manual mock, in the order of Jest's default
/// `moduleFileExtensions`, those js-test reads.
const MOCK_EXTENSIONS: &[&str] = &["js", "mjs", "cjs", "jsx", "ts", "tsx"];

/// The directory of the manual mocks beside a module.
const MOCKS: &str = "__mocks__";

/// What a literal specifier finds in the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Specifier {
    /// Files js-test lexes: each held whole (its context) when test side,
    /// transitively.
    Files(Found),
    /// A file js-test does not lex (by its extension): its bytes' sha256 when test side.
    Bytes(RelPath),
    /// A relative path that finds no file: its absence when test side.
    Missing(RelPath),
    /// A bare name (not `./` or `../`): outside the project, not held.
    Package,
}

/// The files js-test lexes that a specifier, or the manual mock of a module, found:
/// one or more paths, in the order they were looked at, all of one name without its
/// last extension. Only [`resolve`] makes one: the path as written with each
/// substitute there, the substitutes there, or the one file of an ending added, of
/// an index or of a manual mock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Found(NonEmptyVec<RelPath>);

impl Found {
    /// The paths found, in the order they were looked at.
    pub(super) fn paths(&self) -> impl Iterator<Item = &RelPath> {
        self.0.iter()
    }

    /// The path found first.
    pub(super) fn first(&self) -> &RelPath {
        self.0.first()
    }
}

/// The files found at `paths`, in that order; none when there is none.
fn found(paths: Vec<RelPath>) -> Option<Found> {
    NonEmptyVec::from_vec(paths).ok().map(Found)
}

/// The paths a relative specifier is looked at, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ModulePaths {
    /// The path as written.
    written: RelPath,
    /// The paths a runner may load in its place, for a JavaScript ending: none, one or
    /// two.
    substitutes: Vec<RelPath>,
    /// The path as written with each ending added, then with `/index` and each.
    added: Vec<RelPath>,
}

impl ModulePaths {
    /// The paths, in the order they are looked at: the path as written, its
    /// substitutes, then the paths with an ending added.
    fn paths(&self) -> impl Iterator<Item = &RelPath> {
        std::iter::once(&self.written)
            .chain(&self.substitutes)
            .chain(&self.added)
    }
}

/// Where a specifier, or the manual mock of a module, is looked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Lookup {
    /// A bare name: nothing is looked at.
    Package,
    /// A relative path that leaves the root of the project, or names no path of it:
    /// outside the project, nothing is looked at.
    Outside,
    /// A relative path: the paths looked at, the path as written first.
    Module(ModulePaths),
    /// The manual mocks of a module: the paths looked at, in order.
    Mocks(NonEmptyVec<RelPath>),
}

impl Lookup {
    /// Where `written`, a specifier the file at `importer` writes, is looked for: a
    /// text that does not start with `./` or `../` is a bare name; any other is the
    /// path from the directory of `importer`, as written, then its substitutes
    /// ([`substitutes`]), then with each of the endings of a script (`EXTENSIONS`)
    /// added, then with `/index` and each of them.
    pub(super) fn of(importer: &RelPath, written: &str) -> Self {
        let relative = written.starts_with("./") || written.starts_with("../");
        if !relative {
            return Self::Package;
        }
        let Some(base) = joined(importer, written) else {
            return Self::Outside;
        };
        let mut added: Vec<String> = EXTENSIONS
            .iter()
            .map(|ending| format!("{base}{ending}"))
            .collect();
        added.extend(
            EXTENSIONS
                .iter()
                .map(|ending| format!("{base}/index{ending}")),
        );
        match (
            base.parse::<RelPath>(),
            parsed(substitutes(&base)),
            parsed(added),
        ) {
            (Ok(written), Some(substitutes), Some(added)) => Self::Module(ModulePaths {
                written,
                substitutes,
                added,
            }),
            _ => Self::Outside,
        }
    }

    /// Where the manual mock of the module at `module` is looked for: in the
    /// directory `__mocks__` beside it, a file of its name without its last
    /// extension, with each of the endings of a manual mock (Jest's resolution of the
    /// manual mock of a module of the project).
    pub(super) fn mocks(module: &RelPath) -> Self {
        let (dir, name) = match module.as_str().rsplit_once('/') {
            Some((dir, name)) => (Some(dir), name),
            None => (None, module.as_str()),
        };
        let base = match name.rfind('.') {
            None | Some(0) => name,
            Some(dot) => &name[..dot],
        };
        let texts = MOCK_EXTENSIONS
            .iter()
            .map(|ending| match dir {
                Some(dir) => format!("{dir}/{MOCKS}/{base}.{ending}"),
                None => format!("{MOCKS}/{base}.{ending}"),
            })
            .collect();
        match paths(texts) {
            Some(paths) => Self::Mocks(paths),
            None => Self::Outside,
        }
    }

    /// The paths it looks at, in order: none for a bare name or a path outside the
    /// project.
    pub(super) fn paths(&self) -> Vec<&RelPath> {
        match self {
            Self::Package | Self::Outside => Vec::new(),
            Self::Module(paths) => paths.paths().collect(),
            Self::Mocks(paths) => paths.iter().collect(),
        }
    }
}

/// The TypeScript endings a runner may load for a path written with `ending`, an
/// element of `EXTENSIONS`, in the order they are looked at; none for an ending
/// without `js`. The first is `ending` with its `js` read as `ts`, the second the
/// same with a last `x` taken off or added; each only when it is an element of
/// `EXTENSIONS`.
///
/// An ending is a `&'static str`, not a type of its own: the list of endings is the
/// public constant `EXTENSIONS`, whose order is part of the interpretation, and this
/// reads its elements and writes none, so each ending given is an element of it.
fn typescript_for(ending: &'static str) -> impl Iterator<Item = &'static str> {
    let first = if ending.contains("js") {
        element(&ending.replace("js", "ts"))
    } else {
        None
    };
    let pair = first.and_then(|first| match first.strip_suffix('x') {
        Some(bare) => element(bare),
        None => element(&format!("{first}x")),
    });
    first.into_iter().chain(pair)
}

/// The element of `EXTENSIONS` that is `text`, if one is.
fn element(text: &str) -> Option<&'static str> {
    EXTENSIONS.iter().copied().find(|ending| *ending == text)
}

/// The element of `EXTENSIONS` the path `path` ends in, when its name is more than
/// that ending: no two elements end one path, since each is a `.` and a text with no
/// `.`.
fn ending_of(path: &str) -> Option<&'static str> {
    let name = path.rsplit_once('/').map_or(path, |(_, name)| name);
    EXTENSIONS
        .iter()
        .copied()
        .find(|ending| name.len() > ending.len() && name.ends_with(ending))
}

/// The paths a runner may load for `written`, a path that ends in a JavaScript
/// ending: its name with each TypeScript ending [`typescript_for`] gives in place of
/// that ending, in that order; none for any other path. Case counts: `h.JS` has
/// none.
fn substitutes(written: &str) -> Vec<String> {
    let Some(ending) = ending_of(written) else {
        return Vec::new();
    };
    let Some(stem) = written.strip_suffix(ending) else {
        return Vec::new();
    };
    typescript_for(ending)
        .map(|substitute| format!("{stem}{substitute}"))
        .collect()
}

/// The path of `written` from the directory of `importer`, its `.` and `..` read;
/// none when it leaves the root or comes to the root itself.
fn joined(importer: &RelPath, written: &str) -> Option<String> {
    let mut parts: Vec<&str> = importer.as_str().split('/').collect();
    parts.pop();
    for part in written.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// The texts as paths of the project; none when one of them is no path.
fn paths(texts: Vec<String>) -> Option<NonEmptyVec<RelPath>> {
    NonEmptyVec::from_vec(parsed(texts)?).ok()
}

/// The texts as paths of the project, any number of them; none when one of them is
/// no path.
fn parsed(texts: Vec<String>) -> Option<Vec<RelPath>> {
    texts
        .iter()
        .map(|text| text.parse::<RelPath>().ok())
        .collect()
}

/// What a lookup comes to so far, given what each path asked for came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Resolving {
    /// What the specifier finds.
    Is(Specifier),
    /// A relative path outside the project: nothing is held.
    Outside,
    /// The module mocked has no manual mock beside it: nothing is held.
    NoMock,
    /// The next path to look at, not read yet.
    Reads(RelPath),
    /// The first file there cannot be read, and why.
    Unread { path: RelPath, fault: ReadFault },
    /// The next path to look at is past the bound of the walk.
    PastBound(RelPath),
}

/// The one resolver of a specifier, and of the manual mock of a module, by what
/// `reached` says each path asked for came to. The paths are looked at in order, so
/// a path is read only once each before it is found to hold no file. A specifier
/// finds the path as written and every substitute of it that holds a file, all of
/// them read, the path as written there or not; when none does, the first of the
/// paths with an ending added that holds a file. A specifier none of whose paths
/// holds a file is [`Specifier::Missing`] of the path as written; a module none of
/// whose manual mocks is there has none.
pub(super) fn resolve(lookup: &Lookup, reached: &HashMap<RelPath, Fetched>) -> Resolving {
    let module = match lookup {
        Lookup::Package => return Resolving::Is(Specifier::Package),
        Lookup::Outside => return Resolving::Outside,
        Lookup::Mocks(paths) => {
            return first_there(paths.iter(), reached).unwrap_or(Resolving::NoMock);
        }
        Lookup::Module(module) => module,
    };
    let written = &module.written;
    let mut there = Vec::new();
    match reached.get(written) {
        None => return Resolving::Reads(written.clone()),
        Some(Fetched::NoFile) => {}
        Some(Fetched::Bytes(_)) if lexes(written) => there.push(written.clone()),
        // An ending js-test does not lex has no substitute.
        Some(Fetched::Bytes(_)) => return Resolving::Is(Specifier::Bytes(written.clone())),
        Some(Fetched::Unread(fault)) => return unread(written, fault),
        Some(Fetched::PastBound(_)) => return Resolving::PastBound(written.clone()),
    }
    for substitute in &module.substitutes {
        match reached.get(substitute) {
            None => return Resolving::Reads(substitute.clone()),
            Some(Fetched::NoFile) => {}
            Some(Fetched::Bytes(_)) => there.push(substitute.clone()),
            Some(Fetched::Unread(fault)) => return unread(substitute, fault),
            Some(Fetched::PastBound(_)) => return Resolving::PastBound(substitute.clone()),
        }
    }
    if let Some(found) = found(there) {
        return Resolving::Is(Specifier::Files(found));
    }
    first_there(&module.added, reached)
        .unwrap_or_else(|| Resolving::Is(Specifier::Missing(written.clone())))
}

/// What the first of `paths` that holds a file comes to, or the path it waits on to
/// be read; none when none of them holds a file.
fn first_there<'a>(
    paths: impl IntoIterator<Item = &'a RelPath>,
    reached: &HashMap<RelPath, Fetched>,
) -> Option<Resolving> {
    for path in paths {
        match reached.get(path) {
            None => return Some(Resolving::Reads(path.clone())),
            Some(Fetched::NoFile) => {}
            Some(Fetched::Bytes(_)) if lexes(path) => {
                return found(vec![path.clone()])
                    .map(|found| Resolving::Is(Specifier::Files(found)));
            }
            Some(Fetched::Bytes(_)) => return Some(Resolving::Is(Specifier::Bytes(path.clone()))),
            Some(Fetched::Unread(fault)) => return Some(unread(path, fault)),
            Some(Fetched::PastBound(_)) => return Some(Resolving::PastBound(path.clone())),
        }
    }
    None
}

/// The file at `path` is there and cannot be read, by `fault`.
fn unread(path: &RelPath, fault: &ReadFault) -> Resolving {
    Resolving::Unread {
        path: path.clone(),
        fault: fault.clone(),
    }
}

/// Whether js-test lexes the file at `path`, by its ending.
fn lexes(path: &RelPath) -> bool {
    EXTENSIONS
        .iter()
        .any(|ending| path.as_str().ends_with(ending))
}

/// A specifier a held text writes, as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Written {
    /// A module it loads: `import … from '<s>'`, `import '<s>'`, `export … from
    /// '<s>'`, `require('<s>')`, `import('<s>')`.
    Module(String),
    /// A module a literal `jest.mock('<s>')` or `vi.mock('<s>')` mocks.
    Mock(String),
    /// A `require(…)` or `import(…)` whose argument is not a literal (a name, a
    /// template with `${}`), or a literal whose value is no text: by the token of its
    /// callee.
    Dynamic(usize),
}

/// The specifiers the tokens of `ranges` of `lexed` write, in the order of the file.
/// Only the tokens kept are read: what is cut is not held, and loads nothing. Whether
/// a `require(` or `import(` of no literal is a call or a definition is read by the
/// list it is in ([`Container`]), found by one pass over the whole file, made only
/// when such a name is met.
pub(super) fn written(lexed: &Lexed<'_>, ranges: &[TokenRange]) -> Vec<Written> {
    let mut read = Vec::new();
    for range in ranges {
        for k in range.start..range.end.min(lexed.t.len()) {
            if let Some(at) = written_at(lexed, k) {
                read.push(at);
            }
        }
    }
    let mut asked: Vec<usize> = read
        .iter()
        .filter_map(|at| match at {
            Read::Unless(k) => Some(*k),
            Read::Is(_) => None,
        })
        .collect();
    asked.sort_unstable();
    asked.dedup();
    let held = containers(lexed, &asked);
    read.into_iter()
        .filter_map(|at| match at {
            Read::Is(written) => Some(written),
            Read::Unless(k) => {
                let container = asked
                    .binary_search(&k)
                    .ok()
                    .and_then(|at| held.get(at).copied())
                    .unwrap_or(Container::Other);
                (!defines(lexed, k, container)).then_some(Written::Dynamic(k))
            }
        })
        .collect()
}

/// What the name at a token writes, as far as the tokens next to it tell.
enum Read {
    /// A specifier.
    Is(Written),
    /// A `require(` or `import(` of no literal at the token: a load of no literal
    /// unless it defines a method or a signature, which its list tells.
    Unless(usize),
}

/// What the name at `k` writes, if it starts a specifier.
fn written_at(lexed: &Lexed<'_>, k: usize) -> Option<Read> {
    if lexed.kind(k) != Some(Tk::Ident) {
        return None;
    }
    let next = lexed.kind(k + 1);
    let called = next == Some(Tk::Open(Delim::Paren));
    let declared = k > 0 && lexed.is_word(k - 1, "function");
    match lexed.text(k) {
        // `import … from '<s>'`, `export … from '<s>'`, `import '<s>'`.
        "from" | "import" if !lexed.after_dot(k) && next == Some(Tk::Str) => Some(Read::Is(
            literal(lexed, k + 1).map_or(Written::Dynamic(k), Written::Module),
        )),
        // `require('<s>')`, `import('<s>')`; not the declaration of a function so named.
        "require" | "import" if called && !lexed.after_dot(k) && !declared => {
            Some(match argument(lexed, k + 1) {
                Some(text) => Read::Is(Written::Module(text)),
                // A call, or a method or a signature of that name, whose parameters
                // are no literal.
                None => Read::Unless(k),
            })
        }
        // `jest.mock('<s>')`, `vi.mock('<s>')`: a mock named by no literal holds nothing.
        "mock"
            if called
                && k >= 2
                && lexed.is_punct(k - 1, ".")
                && (lexed.is_word(k - 2, "jest") || lexed.is_word(k - 2, "vi")) =>
        {
            argument(lexed, k + 1).map(|text| Read::Is(Written::Mock(text)))
        }
        _ => None,
    }
}

/// The list a name is in, as far as the tokens tell: what decides whether a
/// `require(…)` or `import(…)` of no literal there may be a member.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Container {
    /// The top of the file, or a block of a statement ([`Opens::LevelBlock`]): a list
    /// of statements.
    Level,
    /// The body of a function, a method or a constructor ([`Opens::Body`]): a list of
    /// statements too.
    Body,
    /// The body of a class, an interface or an enum ([`Opens::Members`]).
    Members,
    /// The inside of `( … )`, `[ … ]` or a substitution `${ … }`.
    Expression,
    /// Any other `{ … }` ([`Opens::Other`]): an object literal, an object type, or
    /// braces the tokens do not settle.
    Other,
}

impl Container {
    /// The list a `{` that opens `opens` starts.
    fn of(opens: Opens) -> Self {
        match opens {
            Opens::Members => Self::Members,
            Opens::LevelBlock => Self::Level,
            Opens::Body => Self::Body,
            Opens::Other => Self::Other,
        }
    }

    /// Whether the list holds statements.
    fn statements(self) -> bool {
        matches!(self, Self::Level | Self::Body)
    }
}

/// One list of the pass of [`containers`], and what it has seen at its own depth.
struct Frame {
    container: Container,
    /// Its first token.
    lo: usize,
    /// The token that closes it (the end of the file for the top).
    hi: usize,
    /// The `:` of the case, default or label last seen in it; `usize::MAX` for none.
    colon: usize,
    /// The `}` of its last brace group that is no block; `usize::MAX` for none.
    object_close: usize,
    /// The `{` of the body of the `class`, `interface` or `enum` last met in it.
    body: Option<usize>,
    /// Whether a signature with a return type waits for its body in it.
    typed: bool,
    /// How many lists of type arguments of that return type are open at its depth.
    angles: usize,
}

impl Frame {
    fn new(container: Container, lo: usize, hi: usize) -> Self {
        Self {
            container,
            lo,
            hi,
            colon: usize::MAX,
            object_close: usize::MAX,
            body: None,
            typed: false,
            angles: 0,
        }
    }

    /// What [`Lexed::opens`] is told of it.
    fn around(&self) -> Around {
        Around {
            statements: self.container.statements(),
            members: self.container == Container::Members,
            lo: self.lo,
            colon: self.colon,
            object_close: self.object_close,
            body: self.body,
            typed: self.typed,
        }
    }
}

/// The list each token of `asked` (in order, each once) is in, in that order: one
/// pass over the file, up to the last of them, with a stack of the lists open. A
/// frame is pushed only for `(`, `[`, `{` and `${`, which the lexer nests at most
/// `MAX_DEPTH` deep, so the stack is never deeper. None is made when nothing is asked.
///
/// In each list the pass keeps what [`Lexed::opens`] is told: the `:` of its last
/// case or label (in a list of statements), the `}` of its last group that is no
/// block, the body of the class last met ([`Lexed::body_of`]), and a signature with
/// a return type that waits for its body. That signature starts at a `)` followed by
/// a `:` that is no case's or label's, and ends at its body (the first `{` of the
/// list that does not belong to its type, [`Lexed::signature_type_brace`]); with no
/// body, at a `;` of the list, at a `,` or a `=>` of it outside the lists of type
/// arguments of the return type (`Map<K, V>`, `Promise<() => void>`), at a line end before a name that ends
/// a statement ([`Lexed::line_ends_statement`]) or that follows a `>`, `>>` or `>>>`
/// that closes a list of type arguments ([`Lexed::closes_type_arguments`]: a return
/// type never compares nor shifts), and at the close of the list. So it never
/// reaches out of its member.
fn containers(lexed: &Lexed<'_>, asked: &[usize]) -> Vec<Container> {
    let mut out = Vec::with_capacity(asked.len());
    let Some(last) = asked.last().copied() else {
        return out;
    };
    let len = lexed.t.len();
    let mut stack = vec![Frame::new(Container::Level, 0, len)];
    for i in 0..=last.min(len.saturating_sub(1)) {
        let Some(top) = stack.last_mut() else {
            break;
        };
        if asked.get(out.len()) == Some(&i) {
            out.push(top.container);
        }
        match lexed.kind(i) {
            Some(Tk::Open(Delim::Brace)) => {
                let opens = lexed.opens(i, &top.around());
                if !lexed.signature_type_brace(i) {
                    top.typed = false;
                }
                let hi = lexed.t.partner(i);
                stack.push(Frame::new(Container::of(opens), i + 1, hi));
            }
            Some(Tk::Open(_) | Tk::TemplateHead) => {
                let hi = lexed.t.partner(i);
                stack.push(Frame::new(Container::Expression, i + 1, hi));
            }
            Some(Tk::TemplateMiddle) => {
                let hi = top.hi;
                *top = Frame::new(Container::Expression, i + 1, hi);
            }
            Some(close @ (Tk::Close(_) | Tk::TemplateTail)) => {
                let closed = if stack.len() > 1 { stack.pop() } else { None };
                if let (Some(closed), Some(top)) = (closed, stack.last_mut()) {
                    if close == Tk::Close(Delim::Brace) && closed.container == Container::Other {
                        top.object_close = i;
                    }
                    if close == Tk::Close(Delim::Paren)
                        && lexed.is_punct(i + 1, ":")
                        && i + 1 != top.colon
                    {
                        top.typed = true;
                        top.angles = 0;
                    }
                }
            }
            Some(Tk::Punct) if top.typed => match lexed.text(i) {
                "<" => top.angles += 1,
                closes @ (">" | ">>" | ">>>") => {
                    top.angles = top.angles.saturating_sub(closes.len());
                }
                ";" => top.typed = false,
                // A `,` or a `=>` inside a list of type arguments of the return type
                // (`Map<K, V>`, `Promise<() => void>`) ends nothing.
                "," | "=>" if top.angles == 0 => top.typed = false,
                _ => {}
            },
            Some(Tk::Ident) => {
                if top.typed && (lexed.line_ends_statement(i) || after_type_arguments(lexed, i)) {
                    top.typed = false;
                }
                let word = lexed.text(i);
                if !lexed.after_dot(i) && CLASS_KEYWORDS.contains(&word) {
                    top.body = lexed.body_of(i);
                }
                if top.container.statements()
                    && (matches!(word, "case" | "default") || lexed.is_punct(i + 1, ":"))
                    && lexed.starts_statement(i, top.lo, top.colon)
                    && let Some(colon) = lexed.statement_colon(i, top.hi)
                {
                    top.colon = colon;
                }
            }
            _ => {}
        }
    }
    out
}

/// Whether the name at `i` follows a line end after a token that closes a list of
/// type arguments (`): Promise<T>` / `export default {`): in a return type that
/// ends the type.
fn after_type_arguments(lexed: &Lexed<'_>, i: usize) -> bool {
    lexed.t.line_before(i)
        && i.checked_sub(1)
            .is_some_and(|p| lexed.closes_type_arguments(p))
}

/// The words that may come before the name of a member of a class or an object type.
const MEMBER_MODIFIERS: &[&str] = &[
    "static",
    "async",
    "get",
    "set",
    "public",
    "private",
    "protected",
    "readonly",
    "abstract",
    "override",
    "declare",
];

/// Whether the name at `k`, in the list `container`, with the parameters after it,
/// defines a method (`{ require(id) { … } }`, a class's `import(data) {}`) or
/// declares a signature (`require(id: string): any;`) rather than calls. A list of
/// statements or an expression holds no member:
///
/// | the list | `)` and `{` on its line | `)`, a line end, `{` | `)` and `:` |
/// |---|---|---|---|
/// | [`Container::Level`] | a method | a call | a call |
/// | [`Container::Body`] | a method | a call | a signature when the name begins a member |
/// | [`Container::Members`], [`Container::Other`] | a method | a method | a signature when the name begins a member |
/// | [`Container::Expression`] | a method | a call | a call |
///
/// In a body the `:` is read by [`begins_member`], so that an object type after an
/// arrow in a type keeps its signatures (`cb: (x) => { require(id: string): any }`);
/// a statement `require(x):` there is no valid call. Any other `:` (`c ? await
/// import(x) : y`, `case a, require(x):`) follows a call: when in doubt it is a call,
/// so a name that is not literal cannot be told.
fn defines(lexed: &Lexed<'_>, k: usize, container: Container) -> bool {
    let Some(close) = lexed.group(k + 1, Delim::Paren) else {
        return false;
    };
    let after = close + 1;
    if lexed.kind(after) == Some(Tk::Open(Delim::Brace)) {
        let on_its_line = !lexed.t.line_before(after);
        return on_its_line || matches!(container, Container::Members | Container::Other);
    }
    let members = matches!(
        container,
        Container::Body | Container::Members | Container::Other
    );
    lexed.is_punct(after, ":") && members && begins_member(lexed, k)
}

/// Whether the name at `k` begins a member: it comes after `{`, `}`, `;`, `,` or a
/// modifier of a member, or after a `*` that comes after one of those (a generator
/// method, `async *require(…)`); after the end of a decorator (`@name`, `@a.b`,
/// `@Dec(…)`); or after a line end that ends a statement
/// ([`Lexed::line_ends_statement`]: `a: string` / `require(id: string): any`).
fn begins_member(lexed: &Lexed<'_>, k: usize) -> bool {
    let Some(mut before) = k.checked_sub(1) else {
        return false;
    };
    if lexed.is_punct(before, "*") {
        let Some(star) = before.checked_sub(1) else {
            return false;
        };
        before = star;
    } else if lexed.line_ends_statement(k) {
        return true;
    }
    match lexed.kind(before) {
        Some(Tk::Open(Delim::Brace) | Tk::Close(Delim::Brace)) => true,
        Some(Tk::Punct) => matches!(lexed.text(before), ";" | ","),
        Some(Tk::Ident) if MEMBER_MODIFIERS.contains(&lexed.text(before)) => true,
        _ => ends_decorator(lexed, before),
    }
}

/// Whether the token at `at` ends a decorator: `@` then a name, `.name`s, and a
/// group `( … )` if any.
fn ends_decorator(lexed: &Lexed<'_>, at: usize) -> bool {
    let mut j = at;
    if lexed.kind(j) == Some(Tk::Close(Delim::Paren)) {
        let Some(name) = lexed.t.partner(j).checked_sub(1) else {
            return false;
        };
        j = name;
    }
    loop {
        if lexed.kind(j) != Some(Tk::Ident) {
            return false;
        }
        match j.checked_sub(2) {
            Some(name) if lexed.is_punct(j - 1, ".") => j = name,
            _ => break,
        }
    }
    j > 0 && lexed.is_punct(j - 1, "@")
}

/// The value of the first argument of the call whose `(` is at `open`, when it is a
/// literal and the whole of that argument.
fn argument(lexed: &Lexed<'_>, open: usize) -> Option<String> {
    let close = lexed.group(open, Delim::Paren)?;
    let first = open + 1;
    let whole = first + 1 == close || lexed.is_punct(first + 1, ",");
    if first >= close || !whole {
        return None;
    }
    literal(lexed, first)
}

/// The value of the string, or template with no `${}`, at `i`.
fn literal(lexed: &Lexed<'_>, i: usize) -> Option<String> {
    match lexed.kind(i) {
        Some(Tk::Str) => decode(strip_ends(lexed.text(i)), false),
        Some(Tk::Template) => decode(strip_ends(lexed.text(i)), true),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::super::super::test_listing::WalkBound;
    use super::super::{LexError, Lexer, MAX_DEPTH};
    use super::*;

    fn p(text: &str) -> RelPath {
        text.parse().unwrap()
    }

    fn texts(lookup: &Lookup) -> Vec<&str> {
        lookup.paths().into_iter().map(RelPath::as_str).collect()
    }

    #[test]
    fn a_relative_specifier_is_looked_for_as_written_then_with_each_ending_then_as_an_index() {
        let lookup = Lookup::of(&p("web/cart.test.ts"), "./test-utils");
        let mut wanted = vec!["web/test-utils".to_owned()];
        wanted.extend(EXTENSIONS.iter().map(|e| format!("web/test-utils{e}")));
        wanted.extend(
            EXTENSIONS
                .iter()
                .map(|e| format!("web/test-utils/index{e}")),
        );
        assert_eq!(texts(&lookup), wanted);
        assert_eq!(
            texts(&Lookup::of(&p("web/a/cart.test.ts"), "../../lib/./x.json"))[0],
            "lib/x.json"
        );
        // A bare name, a path from the root, and a path that leaves it.
        assert_eq!(
            Lookup::of(&p("web/cart.test.ts"), "vitest"),
            Lookup::Package
        );
        assert_eq!(
            Lookup::of(&p("web/cart.test.ts"), "/abs/x"),
            Lookup::Package
        );
        assert_eq!(
            Lookup::of(&p("web/cart.test.ts"), "../../x"),
            Lookup::Outside
        );
        assert_eq!(Lookup::of(&p("cart.test.ts"), "./"), Lookup::Outside);
    }

    #[test]
    fn the_first_path_there_is_the_file_and_none_there_is_the_path_as_written_missing() {
        let lookup = Lookup::of(&p("web/cart.test.ts"), "./util");
        let bytes = || Fetched::Bytes(Arc::from(&b"x"[..]));
        let mut reached = HashMap::new();
        assert_eq!(resolve(&lookup, &reached), Resolving::Reads(p("web/util")));
        reached.insert(p("web/util"), Fetched::NoFile);
        assert_eq!(
            resolve(&lookup, &reached),
            Resolving::Reads(p("web/util.ts"))
        );
        reached.insert(p("web/util.ts"), Fetched::NoFile);
        reached.insert(p("web/util.tsx"), bytes());
        assert_eq!(
            resolve(&lookup, &reached),
            Resolving::Is(Specifier::Files(found(vec![p("web/util.tsx")]).unwrap()))
        );
        let json = Lookup::of(&p("web/cart.test.ts"), "./data.json");
        let mut reached = HashMap::new();
        reached.insert(p("web/data.json"), bytes());
        assert_eq!(
            resolve(&json, &reached),
            Resolving::Is(Specifier::Bytes(p("web/data.json")))
        );
        let mut reached = HashMap::new();
        for path in lookup.paths() {
            reached.insert(path.clone(), Fetched::NoFile);
        }
        assert_eq!(
            resolve(&lookup, &reached),
            Resolving::Is(Specifier::Missing(p("web/util")))
        );
        assert_eq!(
            resolve(&Lookup::Package, &reached),
            Resolving::Is(Specifier::Package)
        );
        let mut reached = HashMap::new();
        reached.insert(
            p("web/util"),
            Fetched::Unread(ReadFault::TooLarge { max: 1 }),
        );
        assert_eq!(
            resolve(&lookup, &reached),
            Resolving::Unread {
                path: p("web/util"),
                fault: ReadFault::TooLarge { max: 1 }
            }
        );
    }

    #[test]
    fn a_manual_mock_is_beside_the_module_by_its_name_in_the_order_of_jest() {
        let lookup = Lookup::mocks(&p("src/api.ts"));
        assert_eq!(
            texts(&lookup),
            [
                "src/__mocks__/api.js",
                "src/__mocks__/api.mjs",
                "src/__mocks__/api.cjs",
                "src/__mocks__/api.jsx",
                "src/__mocks__/api.ts",
                "src/__mocks__/api.tsx",
            ]
        );
        assert_eq!(texts(&Lookup::mocks(&p("api")))[0], "__mocks__/api.js");
        let mut reached = HashMap::new();
        for path in lookup.paths() {
            reached.insert(path.clone(), Fetched::NoFile);
        }
        assert_eq!(resolve(&lookup, &reached), Resolving::NoMock);
    }

    /// The TypeScript endings of each ending of `EXTENSIONS`, in its order:
    /// `(ending, its TypeScript endings)`.
    const TYPESCRIPT_FOR: &[(&str, &[&str])] = &[
        (".ts", &[]),
        (".tsx", &[]),
        (".mts", &[]),
        (".cts", &[]),
        (".js", &[".ts", ".tsx"]),
        (".jsx", &[".tsx", ".ts"]),
        (".mjs", &[".mts"]),
        (".cjs", &[".cts"]),
    ];

    #[test]
    fn the_typescript_endings_for_each_ending_of_extensions() {
        let endings: Vec<&str> = TYPESCRIPT_FOR.iter().map(|(ending, _)| *ending).collect();
        assert_eq!(endings, EXTENSIONS);
        for (ending, wanted) in TYPESCRIPT_FOR {
            let got: Vec<&str> = typescript_for(ending).collect();
            assert_eq!(got, *wanted, "{ending}");
            assert_eq!(ending_of(&format!("web/h{ending}")), Some(*ending));
        }
        // A name that is an ending alone, an ending in capitals, and no ending of a
        // script have none.
        assert_eq!(ending_of("web/.js"), None);
        assert_eq!(ending_of("web/h.JS"), None);
        assert_eq!(ending_of("web/h.json"), None);
    }

    /// The paths with an ending added to `base`, then with `/index` and each.
    fn added(base: &str) -> Vec<String> {
        let mut added: Vec<String> = EXTENSIONS.iter().map(|e| format!("{base}{e}")).collect();
        added.extend(EXTENSIONS.iter().map(|e| format!("{base}/index{e}")));
        added
    }

    #[test]
    fn a_javascript_ending_is_looked_for_under_its_typescript_endings_after_the_path_as_written() {
        let importer = p("web/cart.test.ts");
        let mut wanted = vec![
            "web/testing/h.js".to_owned(),
            "web/testing/h.ts".to_owned(),
            "web/testing/h.tsx".to_owned(),
        ];
        wanted.extend(added("web/testing/h.js"));
        assert_eq!(texts(&Lookup::of(&importer, "./testing/h.js")), wanted);
        let mut wanted = vec!["web/h.mjs".to_owned(), "web/h.mts".to_owned()];
        wanted.extend(added("web/h.mjs"));
        assert_eq!(texts(&Lookup::of(&importer, "./h.mjs")), wanted);
        // No ending, a TypeScript ending, another ending, a name that is an ending
        // alone, and an ending in capitals: no substitute, the paths as before.
        for (written, base) in [
            ("./h", "web/h"),
            ("./h.ts", "web/h.ts"),
            ("./d.json", "web/d.json"),
            ("./.js", "web/.js"),
            ("./h.JS", "web/h.JS"),
        ] {
            let mut wanted = vec![base.to_owned()];
            wanted.extend(added(base));
            assert_eq!(texts(&Lookup::of(&importer, written)), wanted, "{written}");
        }
        // A declaration file only where the specifier names it so.
        assert_eq!(
            texts(&Lookup::of(&importer, "./x.d.js"))[1..3],
            ["web/x.d.ts", "web/x.d.tsx"]
        );
    }

    #[test]
    fn the_file_as_written_and_every_substitute_there_are_found_together() {
        let lookup = Lookup::of(&p("web/cart.test.ts"), "./h.js");
        let all = ["web/h.js", "web/h.ts", "web/h.tsx"];
        let bytes = || Fetched::Bytes(Arc::from(&b"x"[..]));
        let reached = |there: &[&str]| -> HashMap<RelPath, Fetched> {
            all.iter()
                .map(|path| {
                    let fetched = if there.contains(path) {
                        bytes()
                    } else {
                        Fetched::NoFile
                    };
                    (p(path), fetched)
                })
                .collect()
        };
        let found_at = |paths: &[&str]| {
            let paths = paths.iter().map(|path| p(path)).collect();
            Resolving::Is(Specifier::Files(found(paths).unwrap()))
        };
        let js_tsx = ["web/h.js", "web/h.tsx"];
        for there in [&all[..1], &all[..2], &js_tsx[..], &all[..], &all[1..]] {
            assert_eq!(
                resolve(&lookup, &reached(there)),
                found_at(there),
                "{there:?}"
            );
        }
        // The substitutes are read whether or not the path as written holds a file.
        let mut partly = HashMap::new();
        partly.insert(p("web/h.js"), bytes());
        assert_eq!(resolve(&lookup, &partly), Resolving::Reads(p("web/h.ts")));
        partly.insert(p("web/h.ts"), Fetched::NoFile);
        assert_eq!(resolve(&lookup, &partly), Resolving::Reads(p("web/h.tsx")));
        // A substitute that cannot be read, or is past the bound, is told by its path.
        let mut unread = HashMap::new();
        unread.insert(p("web/h.js"), bytes());
        unread.insert(
            p("web/h.ts"),
            Fetched::Unread(ReadFault::TooLarge { max: 1 }),
        );
        assert_eq!(
            resolve(&lookup, &unread),
            Resolving::Unread {
                path: p("web/h.ts"),
                fault: ReadFault::TooLarge { max: 1 }
            }
        );
        let mut past = HashMap::new();
        past.insert(p("web/h.js"), Fetched::NoFile);
        past.insert(p("web/h.ts"), Fetched::NoFile);
        past.insert(
            p("web/h.tsx"),
            Fetched::PastBound(WalkBound::Fetches { max: 128 }),
        );
        assert_eq!(
            resolve(&lookup, &past),
            Resolving::PastBound(p("web/h.tsx"))
        );
    }

    #[test]
    fn none_there_is_the_path_as_written_missing_though_substitutes_were_looked_at() {
        let lookup = Lookup::of(&p("web/cart.test.ts"), "./h.js");
        assert_eq!(lookup.paths().len(), 19);
        // Every path but the substitutes holds no file: they are read before the
        // answer.
        let mut asked: HashMap<RelPath, Fetched> = lookup
            .paths()
            .into_iter()
            .map(|path| (path.clone(), Fetched::NoFile))
            .collect();
        asked.remove(&p("web/h.ts"));
        asked.remove(&p("web/h.tsx"));
        assert_eq!(resolve(&lookup, &asked), Resolving::Reads(p("web/h.ts")));
        asked.insert(p("web/h.ts"), Fetched::NoFile);
        assert_eq!(resolve(&lookup, &asked), Resolving::Reads(p("web/h.tsx")));
        asked.insert(p("web/h.tsx"), Fetched::NoFile);
        assert_eq!(
            resolve(&lookup, &asked),
            Resolving::Is(Specifier::Missing(p("web/h.js")))
        );
        // A path with an ending added is found as before, after the substitutes.
        asked.insert(p("web/h.js.ts"), Fetched::Bytes(Arc::from(&b"x"[..])));
        assert_eq!(
            resolve(&lookup, &asked),
            Resolving::Is(Specifier::Files(found(vec![p("web/h.js.ts")]).unwrap()))
        );
    }

    #[test]
    fn the_specifiers_written_are_the_literal_ones_of_the_tokens_kept() {
        let src = "import a from './a';\nimport './b';\nexport * from \"./c\";\nconst d = require(`./d`);\nawait import('./e', { with: {} });\nvi.mock('./f');\njest.mock(name);\nx.require('./g');\nfunction require(m) {}\nconst h = require(name);\nconst i = import(`./${n}`);\n";
        let lexed = Lexer::run(src, false).unwrap();
        let all = [TokenRange {
            start: 0,
            end: lexed.t.len(),
        }];
        let found = written(&lexed, &all);
        let dynamic: Vec<usize> = found
            .iter()
            .filter_map(|w| match w {
                Written::Dynamic(at) => Some(*at),
                Written::Module(_) | Written::Mock(_) => None,
            })
            .collect();
        let named: Vec<Written> = found
            .into_iter()
            .filter(|w| !matches!(w, Written::Dynamic(_)))
            .collect();
        assert_eq!(
            named,
            [
                Written::Module("./a".to_owned()),
                Written::Module("./b".to_owned()),
                Written::Module("./c".to_owned()),
                Written::Module("./d".to_owned()),
                Written::Module("./e".to_owned()),
                Written::Mock("./f".to_owned()),
            ]
        );
        assert_eq!(dynamic.len(), 2, "{dynamic:?}");
        assert!(
            dynamic
                .iter()
                .all(|at| lexed.text(*at) == "require" || lexed.text(*at) == "import")
        );
        // Nothing is read of the tokens not kept.
        assert!(written(&lexed, &[]).is_empty());
    }

    /// The specifiers written in all of `src`.
    fn written_in(src: &str) -> Vec<Written> {
        let lexed = Lexer::run(src, false).unwrap();
        let all = [TokenRange {
            start: 0,
            end: lexed.t.len(),
        }];
        written(&lexed, &all)
    }

    #[test]
    fn a_method_or_a_signature_named_require_or_import_loads_nothing() {
        for src in [
            "const o = { require(id) { return id; } };\n",
            "class C { import(data) {} }\n",
            "export default { import(x) {} };\n",
            "class D { static async import(x) {} }\n",
            "interface R { require(id: string): any; }\n",
            "declare namespace N { interface I { a: string; require(id: string): any; } }\n",
            "declare const r: { import(m: string): Promise<unknown>; };\n",
            "abstract class E { abstract require(id: string): unknown; }\n",
        ] {
            let found = written_in(src);
            assert!(found.is_empty(), "{src}: {found:?}");
        }
        // A call, whatever comes before it and after it, loads: a name that is not
        // literal cannot be told. A signature at the top of a file, which no valid
        // program has, is read as a call: the top holds no member.
        for src in [
            "require(id: string): any;\n",
            "const a = c ? require(name) : 1;\n",
            "const b = c ? await import(name) : null;\n",
            "const d = c ? !require(x) : y;\n",
            "const e = c ? void import(x) : y;\n",
            "const g = c ? a + require(x) : y;\n",
            "switch (k) { case await import(x): break; }\n",
            "const o = { a: require(x) };\n",
            "foo(require(x));\n",
            "const f = () => require(x);\n",
            "const h = c ? () => require(x) : y;\n",
        ] {
            let found = written_in(src);
            assert!(
                matches!(found.as_slice(), [Written::Dynamic(_)]),
                "{src}: {found:?}"
            );
        }
        // A literal loads anywhere.
        let found = written_in("const b = c ? require(\"./b\") : require(\"./c\");\n");
        assert_eq!(
            found,
            [
                Written::Module("./b".to_owned()),
                Written::Module("./c".to_owned())
            ]
        );
    }

    /// Whether all of `src`, read as a file that may hold JSX when `jsx`, writes no
    /// specifier.
    fn loads_nothing_as(src: &str, jsx: bool) -> bool {
        let lexed = Lexer::run(src, jsx).unwrap();
        let all = [TokenRange {
            start: 0,
            end: lexed.t.len(),
        }];
        written(&lexed, &all).is_empty()
    }

    /// Whether all of `src` writes no specifier.
    fn loads_nothing(src: &str) -> bool {
        loads_nothing_as(src, false)
    }

    /// Whether all of `src` writes one load of no literal, and nothing else.
    fn one_call(src: &str) -> bool {
        matches!(written_in(src).as_slice(), [Written::Dynamic(_)])
    }

    /// A shape 1 load (a load of no literal followed by a block on the next line),
    /// as a statement.
    const SHAPE_ONE: &str = "const m = require(name)\n{\n  setup(m)\n}\n";

    /// The same, as a statement that starts by the rule that inserts `;`.
    const SHAPE_ONE_ASI: &str = "require(name)\n{\n  setup()\n}\n";

    #[test]
    fn a_brace_on_the_line_of_the_paren_is_always_a_method() {
        for src in [
            "require(x) {}\n",
            "function f() { require(x) {} }\n",
            "class C { require(x) {} }\n",
            "const o = { require(x) {} };\n",
            "f(require(x) {});\n",
            "[require(x) {}];\n",
            "`${require(x) {}}`;\n",
        ] {
            assert!(loads_nothing(src), "{src}");
        }
    }

    #[test]
    fn statements_and_expressions_hold_no_member() {
        // Shape 1, the `=` form and the form that starts a statement by the rule
        // that inserts `;`, in a list of statements: first, after `;`, `{` and `}`.
        let mut lists = Vec::new();
        for shape in [SHAPE_ONE, SHAPE_ONE_ASI] {
            for before in ["", "a;\n", "foo()\n", "if (a) {}\n"] {
                // The top, a block, the blocks of a case, a default and a label, and
                // the bodies of a function, an arrow and a method with no return type.
                lists.push(format!("{before}{shape}"));
                lists.push(format!("{{\n{before}{shape}}}\n"));
                lists.push(format!("if (a) {{\n{before}{shape}}}\n"));
                lists.push(format!(
                    "switch (k) {{\n  case x: {{\n{before}{shape}}}\n}}\n"
                ));
                lists.push(format!(
                    "switch (k) {{\n  default: {{\n{before}{shape}}}\n}}\n"
                ));
                lists.push(format!("outer: {{\n{before}{shape}}}\n"));
                lists.push(format!("function f() {{\n{before}{shape}}}\n"));
                lists.push(format!("const f = () => {{\n{before}{shape}}};\n"));
                lists.push(format!("class C {{\n  m() {{\n{before}{shape}}}\n}}\n"));
            }
        }
        // Shape 2, in a switch at the top and in a case block.
        lists.push("switch (k) {\n  case a, require(x):\n    run()\n}\n".to_owned());
        lists.push(
            "switch (j) {\n  case 1: {\n    switch (k) {\n      case a, require(x):\n        run()\n    }\n  }\n}\n"
                .to_owned(),
        );
        // In `( … )`, `[ … ]` and `${ … }`: a next-line `{` and a `:`.
        for src in [
            "f(require(name)\n{})\n",
            "[require(name)\n{}]\n",
            "`${require(name)\n{}}`\n",
            "f(c ? require(name) : 1)\n",
            "[c ? require(name) : 1]\n",
            "`${c ? require(name) : 1}`\n",
        ] {
            lists.push(src.to_owned());
        }
        for src in &lists {
            assert!(one_call(src), "{src}: {:?}", written_in(src));
        }
    }

    #[test]
    fn typed_function_and_method_bodies_and_static_blocks_hold_statements() {
        for head in [
            "function setup(): void {\n",
            "class C {\n  async run(): Promise<void> {\n",
            "class C {\n  get x(): T[] {\n",
            "class C {\n  m(): { a: 1 } {\n",
            "class C {\n  foo(): T\n  {\n",
            "const o = {\n  m(): T {\n",
            "const f = (): T => {\n",
            "class C {\n  static {\n",
            "function f(this: W, x: A): asserts x is B {\n",
            // A return type that ends in `>>` or `>>>`, on the line or before it.
            "class C {\n  async m(): Promise<Array<T>> {\n",
            "class C {\n  m(): A<B<C<D>>> {\n",
            "function f(): Promise<Map<K, V>> {\n",
            "function f(): Promise<Map<K, V>>\n{\n",
            // A `,` and a `=>` inside the type arguments end nothing.
            "function f(): Record<string, T> {\n",
            "function f(): Promise<(x: A) => void> {\n",
        ] {
            let open = head.matches('{').count() - head.matches('}').count();
            let closes = "}\n".repeat(open);
            let src = format!("{head}{SHAPE_ONE}{closes}");
            assert!(one_call(&src), "{src}: {:?}", written_in(&src));
        }
        // An overload: the first signature ends at its line end, the second finds its
        // body.
        let src = format!(
            "class L {{\n  require(x: string): A\n  require(x: any): B {{\n{SHAPE_ONE}  }}\n}}\n"
        );
        assert!(one_call(&src), "{src}: {:?}", written_in(&src));
    }

    #[test]
    fn a_typed_signature_ends_with_its_member() {
        // After each, a brace that follows a name and is no body (`as {`,
        // `extends {`), whose method keeps its reading: no false body.
        let object = "{\n    require(x)\n    {\n    }\n  }";
        for src in [
            // A `;`.
            format!("class C {{\n  foo(): T;\n  bar = baz as {object}\n}}\n"),
            // A `,`.
            format!("type O = {{\n  foo(): T,\n  bar: X extends {object} ? A : B\n}}\n"),
            // A line end that ends a statement.
            format!("interface I {{\n  foo(): T\n  bar: X extends {object} ? A : B\n}}\n"),
            // The close of the list.
            format!("interface I {{ foo(): T }}\nconst v = x as {object}\n"),
            // A statement after it, at the top: a name that no keyword of a class is.
            "declare function f(): T\nconst v = x as {\n  require(x)\n  {\n  }\n}\n".to_owned(),
        ] {
            assert!(loads_nothing(&src), "{src}: {:?}", written_in(&src));
        }
    }

    #[test]
    fn a_typed_signature_ends_at_an_arrow_with_no_body() {
        // The member after the signature starts with no name, so only the `=>` of its
        // return type ends it.
        let src = "interface Box {\n  make(): () => Box\n  \"kind\": Mode extends {\n    require(x)\n    {\n    }\n  } ? A : B\n}\n";
        assert!(loads_nothing(src), "{src}: {:?}", written_in(src));
    }

    #[test]
    fn a_typed_signature_after_a_return_type_in_angles_ends_at_its_line_end() {
        // `declare function f(): Promise<T>` with no `;`: the object after it is not
        // the function's body.
        let src = "declare function f(): Promise<T>\nexport default {\n  require(x)\n  {\n  }\n}\n";
        assert!(loads_nothing(src), "{src}: {:?}", written_in(src));
        let src =
            "declare function f(): Map<K, Set<V>>\nexport default {\n  require(x)\n  {\n  }\n}\n";
        assert!(loads_nothing(src), "{src}: {:?}", written_in(src));
        // A body on the next line after such a type is still its body.
        let src = format!("function f(): Promise<T>\n{{\n{SHAPE_ONE}}}\n");
        assert!(one_call(&src), "{src}: {:?}", written_in(&src));
    }

    #[test]
    fn a_member_begins_after_a_decorator_a_statement_end_or_a_star() {
        for src in [
            // Shape 3.
            "class Loader {\n  @bound\n  require(name: string): Module { return lookUp(name) }\n}\n",
            "class Loader {\n  @bound require(name: string): Module { return lookUp(name) }\n}\n",
            "class Loader {\n  @a.b require(name: string): Module {}\n}\n",
            "class Loader {\n  @Dec({\n    a: 1,\n  }) require(name: string): Module {}\n}\n",
            "class Loader {\n  @Dec({\n    a: 1,\n  })\n  require(name: string): Module {}\n}\n",
            // Shape 4, in an interface, a class and an object type.
            "interface R {\n  a: string\n  require(id: string): any\n}\n",
            "abstract class R {\n  a = 1\n  abstract require(id: string): any\n  b: number\n  import(id: string): any\n}\n",
            "declare const r: {\n  a: string\n  import(m: string): Promise<unknown>\n};\n",
            // A star of a generator method.
            "class G {\n  *require(x)\n  {\n  }\n}\n",
            "class G {\n  async *require(x): Iterable<T> {}\n}\n",
            "const g = { *import(x): Iterable<T> {} };\n",
        ] {
            assert!(loads_nothing(src), "{src}: {:?}", written_in(src));
        }
        // A `*` that multiplies, and a call with no `@` before it, begin no member.
        for src in [
            "function f() {\n  return c ? n * require(x) : 0\n}\n",
            "const o = { a: c ? n * require(x) : 0 };\n",
            "function f() {\n  return c ? d(e) require(x) : 0\n}\n",
        ] {
            assert!(one_call(src), "{src}: {:?}", written_in(src));
        }
    }

    #[test]
    fn objects_the_lexer_reads_as_blocks_keep_their_members() {
        let method = "{\n  require(x)\n  {\n  }\n}";
        for src in [
            "class C extends mixin(A) {\n  abstract require(id: string): unknown;\n  require(x)\n  {\n  }\n}\n".to_owned(),
            "class C extends (Base as any) {\n  abstract require(id: string): unknown;\n  require(x)\n  {\n  }\n}\n".to_owned(),
            "class C {\n  items: Array<string>\n  require(x)\n  {\n  }\n}\n".to_owned(),
            format!("export default {method}\n"),
            format!("const v = x as {method}\n"),
            format!("function f<T extends {method}>() {{}}\n"),
            format!("const f = (): {method} => 1\n"),
            format!("class X<T extends {{ a: 1 }}> {method}\n"),
            "type O = {\n  cb: (x) => { require(id: string): any }\n}\n".to_owned(),
        ] {
            assert!(loads_nothing(&src), "{src}: {:?}", written_in(&src));
        }
        // An object in the braces of JSX.
        assert!(loads_nothing_as(
            "const v = <A b={{\n  require(x)\n  {\n  }\n}} />;\n",
            true
        ));
    }

    #[test]
    fn a_brace_after_the_braces_of_jsx_is_no_block() {
        // In a function's body, with no `(` around the element: the second `{`
        // follows the `}` of `{a}`, which closes no block.
        let src =
            "function f() {\n  return <div>{a}{ {\n    require(x)\n    {\n    }\n  } }</div>\n}\n";
        assert!(loads_nothing_as(src, true), "{src}");
    }

    #[test]
    fn the_limits_of_what_ends_a_member_are_kept() {
        // A signature after a line that ends in `>` with no `;` is read as a call; a
        // `;` after that line makes it a signature.
        assert!(one_call(
            "interface I {\n  items: Array<string>\n  require(id: string): any\n}\n"
        ));
        assert!(loads_nothing(
            "interface I {\n  items: Array<string>;\n  require(id: string): any\n}\n"
        ));
        // A type predicate with an object type: the object is taken for the body, so
        // a method's real body is read as before, and a function's at the top is a
        // block of the top.
        let src = format!("class C {{\n  is(x): x is {{ a: 1 }} {{\n{SHAPE_ONE}  }}\n}}\n");
        assert!(loads_nothing(&src), "{src}");
        let src = format!("function is(x): x is {{ a: 1 }} {{\n{SHAPE_ONE}}}\n");
        assert!(one_call(&src), "{src}");
        // A return type that ends in an arrow's type, one broken after `is` (the
        // line end ends the signature), and a block after the `}` of an object
        // literal: read as objects, as before.
        for src in [
            format!("function f(): () => void {{\n{SHAPE_ONE}}}\n"),
            format!("class C {{\n  is(x): x is\n    Foo {{\n{SHAPE_ONE}  }}\n}}\n"),
            format!("function is(x): x is\n  Foo {{\n{SHAPE_ONE}}}\n"),
            format!("const o = {{}}\n{{\n{SHAPE_ONE}}}\n"),
        ] {
            assert!(loads_nothing(&src), "{src}");
        }
    }

    #[test]
    fn the_container_stack_holds_the_deepest_file_the_lexer_takes() {
        let deepest = format!(
            "x = {}require(name){}\n",
            "[".repeat(MAX_DEPTH - 1),
            "]".repeat(MAX_DEPTH - 1)
        );
        assert!(one_call(&deepest), "{deepest}");
        let method = format!(
            "x = {}{{ require(x)\n{{}} }}{}\n",
            "[".repeat(MAX_DEPTH - 2),
            "]".repeat(MAX_DEPTH - 2)
        );
        assert!(loads_nothing(&method), "{method}");
        // One more is refused by the lexer: such a file cannot be told.
        let deeper = format!(
            "x = {}require(name){}\n",
            "[".repeat(MAX_DEPTH),
            "]".repeat(MAX_DEPTH)
        );
        assert_eq!(Lexer::run(&deeper, false).err(), Some(LexError::TooDeep));
    }
}
