//! What a test of js-test holds beyond the text of its call (the page of the module of
//! the space, `js_test`, "What runs with a test"): its way ([`path_of`]), the context
//! of its own file, and the walk ([`start`], [`resume`]) through what the text held
//! loads by literal specifiers, which the holding walk of one name
//! (`test_held::hold`) runs to its end.
//!
//! ```text
//!   the calls of the test found ──► its way: the describes around each (twins: all)
//!     └─ its own file: every token but the test calls, and the describes off its way
//!          └─ each literal specifier of what is held ──► specifier::resolve
//!               ├─ Files, each of the test side ──► its context (no test, no describe), walked in turn
//!               ├─ Bytes, of the test side ─► the sha256 of its bytes
//!               ├─ Missing, of the test side ► its absence
//!               └─ not of the test side, Package, outside the project ──► nothing
//!          jest.mock / vi.mock('<s>') ──► the first manual mock beside the module found first, as Files
//!   a file held that cannot be read, a load by no literal, the walk past its bound
//!     ──► cannot tell
//! ```
//!
//! A file is walked once, whatever reaches it. What is held of each file is kept by
//! [`HeldParts`], and printed once, when the walk ends.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use sha2::{Digest, Sha256};
use whyshelf_core::domain::location::RelPath;
use whyshelf_core::domain::nonempty::NonEmptyVec;

use super::super::test_held::{self, HeldParts, KeptRanges, TestSide, TokenRange};
use super::super::test_listing::{Fetched, Reached, ReadFault, Step, Unsettle};
use super::specifier::{self, Lookup, Resolving, Specifier, Written};
use super::{
    Found, Level, LexError, LexedFile, Lexer, MAX_DEPTH, Role, Told, Untellable, may_hold_jsx,
    places, wide,
};

/// The units of the index of one file: each call that is a unit of its own (a test's,
/// or a `describe`'s, with the `;` after it), and the levels they are on.
pub(super) struct Units {
    /// Each unit, by its tokens, with the level of its body for a `describe` that has
    /// one; in the order of the file.
    all: Vec<(TokenRange, Option<usize>)>,
    /// The level each test call is on, by the token its callee starts at.
    owner: HashMap<u32, usize>,
    /// The level each level is in, by its id; none for the top.
    parents: Vec<Option<usize>>,
}

impl Units {
    /// The units of the index `levels`.
    pub(super) fn of(levels: &[Level]) -> Self {
        let mut all = Vec::new();
        let mut owner = HashMap::new();
        for (id, level) in levels.iter().enumerate() {
            for unit in &level.units {
                let range = TokenRange {
                    start: wide(unit.start),
                    end: wide(unit.end),
                };
                all.push((range, unit.body));
                if unit.role == Role::Test {
                    owner.insert(unit.start, id);
                }
            }
        }
        all.sort_unstable();
        Self {
            all,
            owner,
            parents: levels.iter().map(|level| level.parent).collect(),
        }
    }

    /// What is cut of the file for a test whose way is `way`: every unit but the
    /// `describe`s on the way, which keep their head, their hooks and their
    /// statements (the units in them are cut each).
    fn cut(&self, way: &BTreeSet<usize>) -> BTreeSet<TokenRange> {
        self.all
            .iter()
            .filter(|(_, body)| !matches!(body, Some(level) if way.contains(level)))
            .map(|(range, _)| *range)
            .collect()
    }
}

/// The way of a test: the levels of the `describe`s around each of its `calls` (the
/// tokens of their callee and closing `)`), the one around it first, every one up to
/// the top. Twins in two `describe`s of the same title have the way of both; a
/// `describe` of that title in which the test is not found is not on it.
pub(super) fn path_of(units: &Units, calls: &[(u32, u32)]) -> BTreeSet<usize> {
    let mut way = BTreeSet::new();
    for (callee, _) in calls {
        let mut at = units.owner.get(callee).copied();
        while let Some(level) = at {
            // The top is no `describe`.
            let Some(parent) = units.parents.get(level).copied().flatten() else {
                break;
            };
            if !way.insert(level) {
                // Its way to the top is in already.
                break;
            }
            at = Some(parent);
        }
    }
    way
}

/// The walk of what one test holds, pending: what it holds so far, and the
/// specifiers it has not answered.
pub(super) struct Walk {
    /// The test's own file.
    own: RelPath,
    /// The text of its call (or calls, for twins), version 1's text.
    own_text: String,
    /// What it holds of each file.
    parts: HeldParts,
    /// Each file whose tokens it holds, lexed: what its text is printed from.
    lexed: BTreeMap<RelPath, Arc<LexedFile>>,
    /// Each file it holds by the sha256 of its bytes.
    bytes: BTreeSet<RelPath>,
    /// The files walked: each, its own file with them, once.
    walked: BTreeSet<RelPath>,
    /// The specifiers not answered yet.
    open: Vec<Open>,
    /// What each path asked for came to.
    reached: HashMap<RelPath, Fetched>,
}

/// A specifier, or a module mocked, the walk has not answered yet.
enum Open {
    /// A module a held text loads, or the manual mocks of a module: held when what
    /// is found is of the test side.
    Module(Lookup),
    /// A module a literal `jest.mock` or `vi.mock` names: once it is found, its
    /// manual mocks are looked for.
    Mocked(Lookup),
}

/// What taking one open specifier came to.
enum Taken {
    /// It is answered: what it finds is held, or nothing is.
    Answered,
    /// It waits for a path to be read.
    Waits(RelPath, Open),
}

impl Unsettle for Walk {
    type Answer = Told;

    /// A walk given up past its bound cannot tell what the test holds.
    fn unsettled(self) -> Told {
        Told::untold(
            &self.own,
            Untellable::HeldPastBound {
                path: self.own.clone(),
            },
        )
    }
}

/// The units of a test's own file, and what is cut of it for each way asked: made
/// once for every test of the file, so that the tests of one way cost its units once.
pub(super) struct Own {
    units: Units,
    /// For each way: what is cut, and the context that leaves.
    cuts: HashMap<BTreeSet<usize>, (BTreeSet<TokenRange>, KeptRanges)>,
}

impl Own {
    /// The own file of the index `levels`, no way asked yet.
    pub(super) fn of(levels: &[Level]) -> Self {
        Self {
            units: Units::of(levels),
            cuts: HashMap::new(),
        }
    }
}

/// The first step of the walk of the test whose calls are `calls` (the tokens of
/// their callee and closing `)`) in the file at `path`, lexed as `file`, whose units
/// `own` holds; `own_text` is the text of its calls. Its own file is held as context
/// (every token but the units cut for its way), and what that and its calls load is
/// walked.
pub(super) fn start(
    path: &RelPath,
    file: &Arc<LexedFile>,
    own: &mut Own,
    calls: &[(u32, u32)],
    own_text: String,
) -> Step<Walk> {
    let tokens = file.t.len();
    let way = path_of(&own.units, calls);
    let units = &own.units;
    let (cut, context) = own.cuts.entry(way).or_insert_with_key(|way| {
        let cut = units.cut(way);
        let context = KeptRanges::context(tokens, &cut);
        (cut, context)
    });
    let mut parts = HeldParts::new(path.clone());
    parts.keep_context(path, tokens, cut);
    // What loads is read in its calls and in the context of its file alike.
    let own_calls = KeptRanges::units(calls.iter().map(|(start, close)| TokenRange {
        start: wide(*start),
        end: wide(*close) + 1,
    }));
    let read = context.clone().union(own_calls);
    let mut walk = Walk {
        own: path.clone(),
        own_text,
        parts,
        lexed: BTreeMap::from([(path.clone(), Arc::clone(file))]),
        bytes: BTreeSet::new(),
        walked: BTreeSet::from([path.clone()]),
        open: Vec::new(),
        reached: HashMap::new(),
    };
    if let Err(why) = walk.loads(path, file, read.ranges()) {
        return Step::Done(Told::untold(path, why));
    }
    advance(walk)
}

/// The same walk, once given what the paths it asked for came to.
pub(super) fn resume(mut walk: Walk, read: Reached) -> Step<Walk> {
    walk.reached.extend(read.0);
    advance(walk)
}

/// Each open specifier taken as far as what was read allows: the paths the walk
/// needs read next, or, when it needs none, what the test holds, printed; or why it
/// cannot be told.
fn advance(mut walk: Walk) -> Step<Walk> {
    let mut reads = BTreeSet::new();
    let mut waiting = Vec::new();
    while let Some(open) = walk.open.pop() {
        match walk.take(open) {
            Ok(Taken::Answered) => {}
            Ok(Taken::Waits(path, open)) => {
                reads.insert(path);
                waiting.push(open);
            }
            Err(why) => return Step::Done(Told::untold(&walk.own, why)),
        }
    }
    walk.open = waiting;
    match NonEmptyVec::from_vec(reads.into_iter().collect()) {
        Ok(paths) => Step::Reads {
            paths,
            pending: walk,
        },
        Err(_) => Step::Done(walk.finish()),
    }
}

impl Walk {
    /// Whether the file at `path` is not of the test side: the code a test tries,
    /// never held.
    fn tested(&self, path: &RelPath) -> bool {
        matches!(TestSide::of(path, &self.own), test_held::Side::Tested)
    }

    /// The specifiers the tokens `ranges` of `file`, at `path`, write, opened; a load
    /// by no literal cannot be told.
    fn loads(
        &mut self,
        path: &RelPath,
        file: &LexedFile,
        ranges: &[TokenRange],
    ) -> Result<(), Untellable> {
        let lexed = file.lexed();
        for written in specifier::written(&lexed, ranges) {
            match written {
                Written::Module(text) => self.open.push(Open::Module(Lookup::of(path, &text))),
                Written::Mock(text) => self.open.push(Open::Mocked(Lookup::of(path, &text))),
                Written::Dynamic(callee) => {
                    let at = match places(&file.src, &[lexed.start(callee)]).first() {
                        Some(place) => format!("line {}, column {}", place.line, place.column),
                        None => "a place not found".to_owned(),
                    };
                    return Err(Untellable::Dynamic {
                        path: path.clone(),
                        at,
                    });
                }
            }
        }
        Ok(())
    }

    /// Takes `open` as far as what was read allows.
    fn take(&mut self, open: Open) -> Result<Taken, Untellable> {
        match open {
            Open::Module(lookup) => {
                // A module none of whose paths is of the test side is not held,
                // whichever of them is there: none is read.
                if lookup.paths().into_iter().all(|path| self.tested(path)) {
                    return Ok(Taken::Answered);
                }
                match specifier::resolve(&lookup, &self.reached) {
                    Resolving::Reads(path) => Ok(Taken::Waits(path, Open::Module(lookup))),
                    Resolving::Is(found) => {
                        self.hold(found)?;
                        Ok(Taken::Answered)
                    }
                    Resolving::Unread { path, .. } if self.tested(&path) => Ok(Taken::Answered),
                    Resolving::Unread { path, fault } => Err(Untellable::Held {
                        path,
                        why: unread_why(&fault),
                    }),
                    Resolving::PastBound(path) => Err(Untellable::HeldPastBound { path }),
                    Resolving::Outside | Resolving::NoMock => Ok(Taken::Answered),
                }
            }
            Open::Mocked(lookup) => match specifier::resolve(&lookup, &self.reached) {
                Resolving::Reads(path) => Ok(Taken::Waits(path, Open::Mocked(lookup))),
                // The module is found (or is there and cannot be read): its manual
                // mocks are beside it, whether or not it is held. The files found are
                // all of one name without its last extension, so the first tells where.
                Resolving::Is(Specifier::Files(found)) => {
                    self.open.push(Open::Module(Lookup::mocks(found.first())));
                    Ok(Taken::Answered)
                }
                Resolving::Is(Specifier::Bytes(module) | Specifier::Missing(module))
                | Resolving::Unread { path: module, .. } => {
                    self.open.push(Open::Module(Lookup::mocks(&module)));
                    Ok(Taken::Answered)
                }
                Resolving::PastBound(path) => Err(Untellable::HeldPastBound { path }),
                Resolving::Is(Specifier::Package) | Resolving::Outside | Resolving::NoMock => {
                    Ok(Taken::Answered)
                }
            },
        }
    }

    /// Holds what a specifier found, when it is of the test side: each file it lexes
    /// by its context (every token but its tests and its `describe`s), walked in
    /// turn; another file by the sha256 of its bytes; no file by its absence.
    fn hold(&mut self, found: Specifier) -> Result<(), Untellable> {
        match found {
            Specifier::Package => Ok(()),
            Specifier::Missing(path) => {
                if !self.tested(&path) {
                    self.parts.keep_missing(&path);
                }
                Ok(())
            }
            Specifier::Bytes(path) => {
                if self.tested(&path) {
                    return Ok(());
                }
                let bytes = self.bytes_of(&path)?;
                let sha256: [u8; 32] = Sha256::digest(&bytes[..]).into();
                self.parts.keep_bytes(&path, sha256);
                self.bytes.insert(path);
                Ok(())
            }
            Specifier::Files(found) => {
                for path in found.paths() {
                    // A file of the code tried, or one walked (the test's own among
                    // them), adds nothing.
                    if self.tested(path) || !self.walked.insert(path.clone()) {
                        continue;
                    }
                    let bytes = self.bytes_of(path)?;
                    let file = Arc::new(lex(path, &bytes)?);
                    let units = Units::of(&file.lexed().index());
                    let cut = units.cut(&BTreeSet::new());
                    let tokens = file.t.len();
                    self.parts.keep_context(path, tokens, &cut);
                    let kept = KeptRanges::context(tokens, &cut);
                    self.loads(path, &file, kept.ranges())?;
                    self.lexed.insert(path.clone(), file);
                }
                Ok(())
            }
        }
    }

    /// The bytes read of the file at `path`, which the resolver found there.
    fn bytes_of(&self, path: &RelPath) -> Result<Arc<[u8]>, Untellable> {
        match self.reached.get(path) {
            Some(Fetched::Bytes(bytes)) => Ok(Arc::clone(bytes)),
            Some(Fetched::NoFile | Fetched::Unread(_) | Fetched::PastBound(_)) | None => {
                Err(Untellable::Held {
                    path: path.clone(),
                    why: "it was not read".to_owned(),
                })
            }
        }
    }

    /// What the test holds, printed: the text of its call alone when it holds nothing
    /// more, else the frames; and the files it was read from (its own, each whose
    /// tokens are printed, each held by its bytes).
    fn finish(self) -> Told {
        let Walk {
            own,
            own_text,
            parts,
            lexed,
            bytes,
            ..
        } = self;
        let mut files = bytes;
        files.insert(own);
        let text = parts.print(&own_text, |path, ranges| {
            files.insert(path.clone());
            match lexed.get(path) {
                Some(file) => file.lexed().print_ranges(ranges),
                // Each file whose tokens are kept is lexed first.
                None => String::new(),
            }
        });
        Told {
            found: Found::Text(text),
            files,
        }
    }
}

/// The file at `path`, whose bytes are `bytes`, lexed as a script: UTF-8, a mark of
/// byte order at its start skipped, as the test's own file is.
fn lex(path: &RelPath, bytes: &[u8]) -> Result<LexedFile, Untellable> {
    let held = |why: String| Untellable::Held {
        path: path.clone(),
        why,
    };
    let text = std::str::from_utf8(bytes).map_err(|_| held("it is not UTF-8".to_owned()))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let tokens = match Lexer::run(text, may_hold_jsx(path)) {
        Ok(lexed) => lexed.t.into_owned(),
        Err(LexError::TooDeep) => {
            return Err(held(format!(
                "it nests brackets, substitutions of templates or elements deeper than {MAX_DEPTH}"
            )));
        }
        Err(LexError::Fault { fault, at }) => {
            let place = match places(text, &[at]).first() {
                Some(place) => place.to_string(),
                None => String::new(),
            };
            return Err(held(format!(
                "it does not lex as JavaScript or TypeScript: {fault}{place}"
            )));
        }
    };
    Ok(LexedFile {
        src: text.to_owned(),
        t: tokens,
    })
}

/// The words of why a file found cannot be read.
fn unread_why(fault: &ReadFault) -> String {
    match fault {
        ReadFault::TooLarge { max } => format!("it is larger than {max} bytes, and is not read"),
        ReadFault::Gone => "it was there, and is not now".to_owned(),
        ReadFault::Outside => {
            "a symbolic link on its path leads outside the root of the project, or is broken"
                .to_owned()
        }
        ReadFault::Unreadable(why) => why.clone(),
        ReadFault::NotUtf8 => "it is not UTF-8".to_owned(),
        ReadFault::Stopped(why) => format!("its reading stopped: {why}"),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{reading, unknown_why, write};

    /// Loads of no literal that the tokens next to the name read as definitions
    /// before (#285): a block on the next line, at the top, in a case block and in a
    /// method with a return type; a call in the list of a case.
    const MISSED: &[(&str, &str)] = &[
        ("top", "const m = require(name)\n{\n  setup(m)\n}\n"),
        (
            "case",
            "switch (k) {\n  case 1: {\n    const m = require(name)\n    {\n      setup(m)\n    }\n  }\n}\n",
        ),
        (
            "typed",
            "class S {\n  async run(): Promise<void> {\n    const m = require(name)\n    {\n      setup(m)\n    }\n  }\n}\n",
        ),
        (
            "list",
            "switch (k) {\n  case a, require(x):\n    run()\n}\n",
        ),
    ];

    #[tokio::test]
    async fn a_load_of_no_literal_missed_before_makes_the_test_cannot_tell() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        for (shape, code) in MISSED {
            // In the test's own file, and in a helper of the test side it loads.
            write(
                r,
                &format!("web/{shape}.test.ts"),
                &format!("{code}it(\"t\", () => {{}});\n"),
            )
            .await;
            write(r, &format!("web/testing/{shape}.ts"), code).await;
            write(
                r,
                &format!("web/{shape}-helper.test.ts"),
                &format!("import \"./testing/{shape}\";\nit(\"t\", () => {{}});\n"),
            )
            .await;
        }
        for (shape, _) in MISSED {
            for (file, at) in [
                (
                    format!("web/{shape}.test.ts"),
                    format!("web/{shape}.test.ts"),
                ),
                (
                    format!("web/{shape}-helper.test.ts"),
                    format!("web/testing/{shape}.ts"),
                ),
            ] {
                let why = unknown_why(r, &format!("{file}::t")).await;
                assert!(
                    why.contains(&format!(
                        "{at} loads a module by a name that is not a literal"
                    )),
                    "{file}: {why}"
                );
            }
        }
        // A method after a decorator and a signature after a line with no `;`,
        // named `require`, in a helper: definitions, and the test is told.
        write(
            r,
            "web/testing/loader.ts",
            "export class Loader {\n  @bound\n  require(name: string): Module { return lookUp(name) }\n}\nexport interface R {\n  a: string\n  require(id: string): any\n}\n",
        )
        .await;
        write(
            r,
            "web/told.test.ts",
            "import { Loader } from \"./testing/loader\";\nit(\"t\", () => { new Loader(); });\n",
        )
        .await;
        assert!(reading(r, "web/told.test.ts::t").await.is_present());
    }
}
