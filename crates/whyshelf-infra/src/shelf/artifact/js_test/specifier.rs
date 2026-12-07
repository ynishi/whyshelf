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

use std::collections::HashMap;

use whyshelf_core::domain::location::RelPath;
use whyshelf_core::domain::nonempty::NonEmptyVec;

use super::super::test_held::TokenRange;
use super::super::test_listing::{Fetched, ReadFault};
use super::{Delim, EXTENSIONS, Lexed, Tk, decode, strip_ends};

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
/// Only the tokens kept are read: what is cut is not held, and loads nothing.
pub(super) fn written(lexed: &Lexed<'_>, ranges: &[TokenRange]) -> Vec<Written> {
    let mut out = Vec::new();
    for range in ranges {
        for k in range.start..range.end.min(lexed.t.len()) {
            if let Some(written) = written_at(lexed, k) {
                out.push(written);
            }
        }
    }
    out
}

/// The specifier written from the name at `k`, if it starts one.
fn written_at(lexed: &Lexed<'_>, k: usize) -> Option<Written> {
    if lexed.kind(k) != Some(Tk::Ident) {
        return None;
    }
    let next = lexed.kind(k + 1);
    let called = next == Some(Tk::Open(Delim::Paren));
    let declared = k > 0 && lexed.is_word(k - 1, "function");
    match lexed.text(k) {
        // `import … from '<s>'`, `export … from '<s>'`, `import '<s>'`.
        "from" | "import" if !lexed.after_dot(k) && next == Some(Tk::Str) => {
            Some(literal(lexed, k + 1).map_or(Written::Dynamic(k), Written::Module))
        }
        // `require('<s>')`, `import('<s>')`; not the declaration of a function so named.
        "require" | "import" if called && !lexed.after_dot(k) && !declared => {
            match argument(lexed, k + 1) {
                Some(text) => Some(Written::Module(text)),
                // A method or a signature of that name, whose parameters are no literal.
                None if defines(lexed, k) => None,
                None => Some(Written::Dynamic(k)),
            }
        }
        // `jest.mock('<s>')`, `vi.mock('<s>')`: a mock named by no literal holds nothing.
        "mock"
            if called
                && k >= 2
                && lexed.is_punct(k - 1, ".")
                && (lexed.is_word(k - 2, "jest") || lexed.is_word(k - 2, "vi")) =>
        {
            argument(lexed, k + 1).map(Written::Mock)
        }
        _ => None,
    }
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

/// Whether the name at `k`, with the parameters after it, defines a method
/// (`{ require(id) { … } }`, a class's `import(data) {}`) or declares a signature
/// (`require(id: string): any;`) rather than calls. Its `)` followed by a `{` is a
/// method. Its `)` followed by a `:` is a signature only when the name begins a member:
/// it starts the file, or comes after `{`, `}`, `;`, `,` or a modifier of a member.
/// Any other `:` (`c ? await import(x) : y`, `case require(x):`) follows a call: when
/// in doubt it is a call, so a name that is not literal cannot be told.
fn defines(lexed: &Lexed<'_>, k: usize) -> bool {
    let Some(close) = lexed.group(k + 1, Delim::Paren) else {
        return false;
    };
    let after = close + 1;
    if lexed.kind(after) == Some(Tk::Open(Delim::Brace)) {
        return true;
    }
    lexed.is_punct(after, ":") && begins_member(lexed, k)
}

/// Whether the name at `k` begins a member: it starts the file, or comes after `{`,
/// `}`, `;`, `,` or a modifier of a member.
fn begins_member(lexed: &Lexed<'_>, k: usize) -> bool {
    let Some(before) = k.checked_sub(1) else {
        return true;
    };
    match lexed.kind(before) {
        Some(Tk::Open(Delim::Brace) | Tk::Close(Delim::Brace)) => true,
        Some(Tk::Punct) => matches!(lexed.text(before), ";" | ","),
        Some(Tk::Ident) => MEMBER_MODIFIERS.contains(&lexed.text(before)),
        _ => false,
    }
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
    use super::super::Lexer;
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
            "require(id: string): any;\n",
        ] {
            let found = written_in(src);
            assert!(found.is_empty(), "{src}: {found:?}");
        }
        // A call, whatever comes before it and after it, loads: a name that is not
        // literal cannot be told.
        for src in [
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
}
