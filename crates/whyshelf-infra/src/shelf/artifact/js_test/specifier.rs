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
//!     └─ the path as written, then + each ending of a script, then + /index and each
//!          ├─ the first file there, an ending js-test lexes ──► File
//!          ├─ the first file there, any other ────────────────► Bytes
//!          └─ none there ─────────────────────────────────────► Missing (the path as written)
//!   a manual mock: __mocks__/<name>.js .mjs .cjs .jsx .ts .tsx beside the module found
//!          ├─ the first file there ──► File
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
    /// A file js-test lexes: held whole (its context) when test side, transitively.
    File(RelPath),
    /// A file js-test does not lex (by its extension): its bytes' sha256 when test side.
    Bytes(RelPath),
    /// A relative path that finds no file: its absence when test side.
    Missing(RelPath),
    /// A bare name (not `./` or `../`): outside the project, not held.
    Package,
}

/// Where a specifier, or the manual mock of a module, is looked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Lookup {
    /// A bare name: nothing is looked at.
    Package,
    /// A relative path that leaves the root of the project, or names no path of it:
    /// outside the project, nothing is looked at.
    Outside,
    /// A relative path: the paths looked at, in order, the path as written first.
    Module(NonEmptyVec<RelPath>),
    /// The manual mocks of a module: the paths looked at, in order.
    Mocks(NonEmptyVec<RelPath>),
}

impl Lookup {
    /// Where `written`, a specifier the file at `importer` writes, is looked for: a
    /// text that does not start with `./` or `../` is a bare name; any other is the
    /// path from the directory of `importer`, as written, then with each of the
    /// endings of a script (`EXTENSIONS`) added, then with `/index` and each of them.
    pub(super) fn of(importer: &RelPath, written: &str) -> Self {
        let relative = written.starts_with("./") || written.starts_with("../");
        if !relative {
            return Self::Package;
        }
        let Some(base) = joined(importer, written) else {
            return Self::Outside;
        };
        let mut texts = vec![base.clone()];
        texts.extend(EXTENSIONS.iter().map(|ending| format!("{base}{ending}")));
        texts.extend(
            EXTENSIONS
                .iter()
                .map(|ending| format!("{base}/index{ending}")),
        );
        match paths(texts) {
            Some(paths) => Self::Module(paths),
            None => Self::Outside,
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
            Self::Module(paths) | Self::Mocks(paths) => paths.iter().collect(),
        }
    }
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
    let paths = texts
        .iter()
        .map(|text| text.parse::<RelPath>().ok())
        .collect::<Option<Vec<_>>>()?;
    NonEmptyVec::from_vec(paths).ok()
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

/// The one resolver of a specifier, and of the manual mock of a module: the first
/// path of `lookup` a file is at, by what `reached` says each path asked for came to.
/// The paths are looked at in order, so a path is read only once each before it is
/// found to hold no file. A specifier none of whose paths holds a file is
/// [`Specifier::Missing`] of the path as written; a module none of whose manual
/// mocks is there has none.
pub(super) fn resolve(lookup: &Lookup, reached: &HashMap<RelPath, Fetched>) -> Resolving {
    let paths = match lookup {
        Lookup::Package => return Resolving::Is(Specifier::Package),
        Lookup::Outside => return Resolving::Outside,
        Lookup::Module(paths) | Lookup::Mocks(paths) => paths,
    };
    for path in paths.iter() {
        match reached.get(path) {
            None => return Resolving::Reads(path.clone()),
            Some(Fetched::NoFile) => {}
            Some(Fetched::Bytes(_)) if lexes(path) => {
                return Resolving::Is(Specifier::File(path.clone()));
            }
            Some(Fetched::Bytes(_)) => return Resolving::Is(Specifier::Bytes(path.clone())),
            Some(Fetched::Unread(fault)) => {
                return Resolving::Unread {
                    path: path.clone(),
                    fault: fault.clone(),
                };
            }
            Some(Fetched::PastBound(_)) => return Resolving::PastBound(path.clone()),
        }
    }
    match lookup {
        Lookup::Mocks(_) => Resolving::NoMock,
        Lookup::Package | Lookup::Outside | Lookup::Module(_) => {
            Resolving::Is(Specifier::Missing(paths.first().clone()))
        }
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
            Resolving::Is(Specifier::File(p("web/util.tsx")))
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
