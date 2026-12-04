//! The index of the tests of one Python file: pytest's default discovery, read from
//! the tokens, once for the file, and the one place that tells what is a test, what
//! is a class, what is a level, and what may make a test.
//!
//! A *level* is the module body or the body of a class, together with the blocks of
//! its compound statements (`if`, `try`, `with`, `for`, `while`, `match`). The body of
//! a `def` is never part of a level, nor is the body of a class that is not read as a
//! test class.
//!
//! No expression is parsed and nothing recurses: the file is walked once, line by
//! line, with a stack of open blocks that the lexer bounds.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::lex::{Tk, Tokens};
use super::name::{KEYWORDS, Wanted};
use super::{
    CLASS_PREFIX, HARMFUL_LINKS, HARMLESS, MAKER_TEXT, SHOWN, TEST_PREFIX, is_trusted_bare,
};

/// A span of tokens of a file: from the first decorator (or the `def`) of a test to
/// the end of its suite. `end` is not part of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Span {
    pub(super) start: usize,
    pub(super) end: usize,
}

/// A statement that may make a test the index cannot see: where it starts (line and
/// column from 1, the column in characters) and its tokens as written, cut to
/// [`MAKER_TEXT`] characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Maker {
    pub(super) line: u32,
    pub(super) column: u32,
    pub(super) text: String,
}

/// The statements that may make a test: the first [`SHOWN`], and how many more.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Makers {
    pub(super) first: Vec<Maker>,
    pub(super) more: usize,
}

impl Makers {
    fn add(&mut self, maker: Maker) {
        if self.first.len() < SHOWN {
            self.first.push(maker);
        } else {
            self.more = self.more.saturating_add(1);
        }
    }

    fn absorb(&mut self, other: &Makers) {
        for maker in &other.first {
            self.add(maker.clone());
        }
        self.more = self.more.saturating_add(other.more);
    }

    /// Whether there is none.
    pub(super) fn is_empty(&self) -> bool {
        self.first.is_empty()
    }

    /// The first one, with its place: "`f(x)` at 3:1".
    pub(super) fn first_said(&self) -> String {
        match self.first.first() {
            Some(first) => format!("`{}` at {}:{}", first.text, first.line, first.column),
            None => String::new(),
        }
    }

    /// How many there are besides the first.
    pub(super) fn others(&self) -> usize {
        self.first.len().saturating_sub(1).saturating_add(self.more)
    }

    /// " (and N more)" when there are others, else nothing: how a why of the adapter
    /// counts what else may make a test.
    pub(super) fn and_more(&self) -> String {
        match self.others() {
            0 => String::new(),
            more => format!(" (and {more} more)"),
        }
    }
}

/// What a name comes to in the index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Found {
    /// The test is there: its spans, in the order of the file (twins).
    Text(Vec<Span>),
    /// Nothing of that name, and nothing on the way may make it.
    Absent,
    /// Nothing of that name, and these on the way may make it.
    CannotTell(Makers),
}

/// The tests an index lists: the segments of each (the classes, then the function),
/// and what may make more.
#[derive(Debug)]
pub(super) struct Listed {
    pub(super) names: Vec<Vec<String>>,
    pub(super) makers: Makers,
}

/// Whether a chain of a statement makes no test.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Harmless {
    /// It makes none.
    Yes,
    /// It may, and this is the statement.
    MayMake(Maker),
}

/// A link of a chain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Link {
    /// `.name`.
    Attribute(String),
    /// `[…]`, with the string it holds when it holds one alone.
    Subscript(Subscript),
    /// `(…)`.
    Call,
}

/// What a subscript holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Subscript {
    /// One string literal alone, its text between the quotes.
    Literal(String),
    /// Anything else.
    Other,
}

/// What a statement calls or stores through: its first name, then each link, and the
/// statement itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Chain {
    pub(super) statement: Maker,
    pub(super) head: String,
    pub(super) links: Vec<Link>,
}

/// The one judgement of whether a chain makes no test: harmless only when its first
/// name is one of [`HARMLESS`] and no link of it is one of [`HARMFUL_LINKS`], whether
/// written as an attribute, a name called, or a subscript.
pub(super) fn chain_is_harmless(chain: &Chain) -> Harmless {
    let harmful = |name: &str| HARMFUL_LINKS.contains(&name);
    let link_harms = chain.links.iter().any(|link| match link {
        Link::Attribute(name) => harmful(name),
        Link::Subscript(Subscript::Literal(text)) => harmful(text),
        Link::Subscript(Subscript::Other) | Link::Call => false,
    });
    if HARMLESS.contains(&chain.head.as_str()) && !harmful(&chain.head) && !link_harms {
        Harmless::Yes
    } else {
        Harmless::MayMake(chain.statement.clone())
    }
}

/// Whether a class is read as a test class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ClassRole {
    /// Its name starts with [`CLASS_PREFIX`], or a base is trusted, and nothing keeps
    /// it from being collected.
    Test,
    /// It is not collected, and why.
    NotTest(&'static str),
    /// Its name does not say, its base is not trusted, and it has `test*` methods:
    /// they may be collected.
    MayBe(&'static str),
}

/// One thing a level holds by name.
#[derive(Debug, Clone)]
pub(super) enum Entry {
    /// A test function: where it is.
    Test(Span),
    /// A function that starts like a test and is none (a fixture).
    NotTest,
    /// A class: what its header says, and the level of its body.
    Class { class: Class, level: usize },
}

/// Whether a base adds nothing to a class: `object`, which every class has already,
/// so `class TestCart(object):` reads as `class TestCart:`.
fn inert(base: &Base) -> bool {
    matches!(base, Base::Dotted(written) if written == "object")
}

/// What the header of a class says.
#[derive(Debug, Clone)]
pub(super) struct Class {
    name: String,
    bases: Vec<Base>,
    /// The statement of the header.
    header: Maker,
    /// The first decorator of the class, when it has any.
    decorated: Option<Maker>,
    /// Whether a `metaclass=` is among its keywords.
    metaclass: Metaclass,
}

/// Whether a class names a metaclass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Metaclass {
    Default,
    Named,
}

/// A base of a class, as written.
#[derive(Debug, Clone)]
enum Base {
    /// A name, or names joined by dots.
    Dotted(String),
    /// Any other expression (a call, a subscript, a star).
    Other,
}

/// What a level is, as `__test__` says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Switch {
    On,
    Off,
}

/// What a statement may make: a test function, a test class, or either.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sought {
    Any,
    Function,
    Class,
}

#[derive(Debug)]
struct Slot {
    name: String,
    entry: Entry,
}

/// The module body or a class body, with its blocks.
#[derive(Debug)]
struct Level {
    slots: Vec<Slot>,
    by_name: HashMap<String, Vec<usize>>,
    /// What may make a test, by what is sought: any, a function, a class.
    makers: [Makers; 3],
    switch: Switch,
    /// How many `def __init__` and `def __new__` it holds.
    constructors: usize,
    /// How many functions it holds whose name starts like a test.
    test_defs: usize,
}

impl Level {
    fn new() -> Self {
        Self {
            slots: Vec::new(),
            by_name: HashMap::new(),
            makers: [Makers::default(), Makers::default(), Makers::default()],
            switch: Switch::On,
            constructors: 0,
            test_defs: 0,
        }
    }

    fn push(&mut self, name: &str, entry: Entry) {
        self.by_name
            .entry(name.to_owned())
            .or_default()
            .push(self.slots.len());
        self.slots.push(Slot {
            name: name.to_owned(),
            entry,
        });
    }

    fn named(&self, name: &str) -> impl Iterator<Item = &Entry> {
        self.by_name
            .get(name)
            .into_iter()
            .flatten()
            .map(|&at| &self.slots[at].entry)
    }

    fn makers_of(&mut self, sought: Sought) -> &mut Makers {
        &mut self.makers[match sought {
            Sought::Any => 0,
            Sought::Function => 1,
            Sought::Class => 2,
        }]
    }

    /// What may make what is sought, here.
    fn collect(&self, sought: Sought, into: &mut Makers) {
        into.absorb(&self.makers[0]);
        match sought {
            Sought::Any => {
                into.absorb(&self.makers[1]);
                into.absorb(&self.makers[2]);
            }
            Sought::Function => into.absorb(&self.makers[1]),
            Sought::Class => into.absorb(&self.makers[2]),
        }
    }
}

/// The index of one file.
#[derive(Debug)]
pub(super) struct Index {
    levels: Vec<Level>,
    /// The local names of the module `unittest` bound by `import` on the module level.
    unittest: BTreeSet<String>,
    /// The local names bound to a name of `unittest` by `from unittest import`.
    from_unittest: BTreeMap<String, String>,
}

impl Index {
    /// Reads the tokens of a file into its index, once.
    pub(super) fn of(tokens: &Tokens<'_>) -> Self {
        Scan::new(tokens).run()
    }

    /// Whether `base` is trusted to make a class a `unittest` test case: a spelling
    /// alone is not trusted, the module or the name must be bound by an import of the
    /// module level.
    fn trusts(&self, base: &Base) -> bool {
        let Base::Dotted(written) = base else {
            return false;
        };
        match written.rsplit_once('.') {
            Some((module, name)) => self.unittest.contains(module) && is_trusted_bare(name),
            None => self
                .from_unittest
                .get(written)
                .is_some_and(|name| is_trusted_bare(name)),
        }
    }

    /// How a class is read.
    fn role(&self, class: &Class, level: usize) -> ClassRole {
        let body = &self.levels[level];
        let trusted = class.bases.iter().any(|b| self.trusts(b));
        if body.switch == Switch::Off {
            return ClassRole::NotTest("`__test__ = False` is in its body");
        }
        if class.name.starts_with(CLASS_PREFIX) || trusted {
            if !trusted && body.constructors > 0 {
                return ClassRole::NotTest(
                    "it has an `__init__` or `__new__`, and pytest does not collect such a class",
                );
            }
            ClassRole::Test
        } else if class.bases.iter().any(|b| !inert(b)) && body.test_defs > 0 {
            ClassRole::MayBe("its name does not start with `Test`, and its base is not trusted")
        } else {
            ClassRole::NotTest("its name does not start with `Test`")
        }
    }

    /// What the header of a class may make: an untrusted base, a decorator, a
    /// `metaclass=`.
    fn header_makers(&self, class: &Class) -> Makers {
        let mut makers = Makers::default();
        if let Some(decorated) = &class.decorated {
            makers.add(decorated.clone());
        }
        let untrusted = class.bases.iter().any(|b| !self.trusts(b) && !inert(b));
        if untrusted || class.metaclass == Metaclass::Named {
            makers.add(class.header.clone());
        }
        makers
    }

    /// What the test `wanted` comes to: found, absent, or not told because something
    /// on the way may make it. Each case is looked at only on the levels on the way.
    pub(super) fn find(&self, wanted: &Wanted) -> Found {
        let mut levels = vec![0usize];
        let mut makers = Makers::default();
        for class in &wanted.classes {
            let mut next = Vec::new();
            for &at in &levels {
                self.levels[at].collect(Sought::Class, &mut makers);
                if self.levels[at].switch == Switch::Off {
                    continue;
                }
                for entry in self.levels[at].named(class.as_str()) {
                    if let Entry::Class {
                        class: found,
                        level,
                    } = entry
                    {
                        match self.role(found, *level) {
                            ClassRole::Test | ClassRole::MayBe(_) => {
                                makers.absorb(&self.header_makers(found));
                                next.push(*level);
                            }
                            ClassRole::NotTest(_) => {}
                        }
                    }
                }
            }
            levels = next;
            if levels.is_empty() {
                return Self::unfound(makers);
            }
        }
        let mut spans = Vec::new();
        for &at in &levels {
            self.levels[at].collect(Sought::Function, &mut makers);
            if self.levels[at].switch == Switch::Off {
                continue;
            }
            for entry in self.levels[at].named(wanted.function.as_str()) {
                if let Entry::Test(span) = entry {
                    spans.push(*span);
                }
            }
        }
        spans.sort_by_key(|s| s.start);
        if spans.is_empty() {
            Self::unfound(makers)
        } else {
            Found::Text(spans)
        }
    }

    fn unfound(makers: Makers) -> Found {
        if makers.is_empty() {
            Found::Absent
        } else {
            Found::CannotTell(makers)
        }
    }

    /// Every test of every level that is read, and everything that may make more.
    pub(super) fn tests(&self) -> Listed {
        let mut names = Vec::new();
        let mut makers = Makers::default();
        let mut stack: Vec<(usize, Vec<String>)> = vec![(0, Vec::new())];
        while let Some((at, path)) = stack.pop() {
            let level = &self.levels[at];
            level.collect(Sought::Any, &mut makers);
            if level.switch == Switch::Off {
                continue;
            }
            for slot in &level.slots {
                match &slot.entry {
                    Entry::Test(_) => {
                        let mut name = path.clone();
                        name.push(slot.name.clone());
                        names.push(name);
                    }
                    Entry::NotTest => {}
                    Entry::Class { class, level } => match self.role(class, *level) {
                        ClassRole::Test | ClassRole::MayBe(_) => {
                            makers.absorb(&self.header_makers(class));
                            let mut inner = path.clone();
                            inner.push(slot.name.clone());
                            stack.push((*level, inner));
                        }
                        ClassRole::NotTest(_) => {}
                    },
                }
            }
        }
        Listed { names, makers }
    }
}

/// What a block opened by a header is, once its first line comes.
#[derive(Debug)]
struct Block {
    /// The level its statements are on, none when they are on no level (the body of a
    /// function, or of a class that is on none).
    level: Option<usize>,
    /// The test whose suite this is, to give its end.
    of_test: Option<(usize, usize)>,
}

/// What the decorators before a `def` or a `class` are.
#[derive(Debug, Clone, Copy)]
struct Decorators {
    first: usize,
    fixture: Fixture,
}

/// Whether a decorator makes its function a fixture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fixture {
    No,
    Yes,
}

const ASSIGNMENTS: &[&str] = &[
    "+=", "-=", "*=", "/=", "//=", "%=", "**=", ">>=", "<<=", "&=", "|=", "^=", "@=",
];

/// The compound statements whose blocks are part of a level.
const COMPOUND: &[&str] = &[
    "if", "elif", "else", "try", "except", "finally", "for", "while", "with",
];

/// The scan of one file: its tokens, and the index it builds.
struct Scan<'a, 'b> {
    t: &'a Tokens<'b>,
    index: Index,
}

impl<'a, 'b> Scan<'a, 'b> {
    fn new(t: &'a Tokens<'b>) -> Self {
        Self {
            t,
            index: Index {
                levels: vec![Level::new()],
                unittest: BTreeSet::new(),
                from_unittest: BTreeMap::new(),
            },
        }
    }

    fn run(mut self) -> Index {
        let n = self.t.len();
        let mut blocks: Vec<Block> = vec![Block {
            level: Some(0),
            of_test: None,
        }];
        let mut pending: Option<Block> = None;
        let mut decorators: Option<Decorators> = None;
        let mut i = 0;
        while i < n {
            match self.t.kind(i) {
                Some(Tk::Indent) => {
                    blocks.push(pending.take().unwrap_or(Block {
                        level: None,
                        of_test: None,
                    }));
                    i += 1;
                }
                Some(Tk::Dedent) => {
                    if blocks.len() > 1
                        && let Some(Block {
                            of_test: Some((level, slot)),
                            ..
                        }) = blocks.pop()
                        && let Some(Slot {
                            entry: Entry::Test(span),
                            ..
                        }) = self.index.levels[level].slots.get_mut(slot)
                    {
                        span.end = i;
                    }
                    i += 1;
                }
                Some(Tk::Newline) => i += 1,
                _ => {
                    let end = self.line_end(i);
                    let level = blocks.last().and_then(|b| b.level);
                    pending = self.line(i, end, level, &mut decorators);
                    i = end + 1;
                }
            }
        }
        self.index
    }

    /// The index of the `Newline` that ends the line from `from`, or the end.
    fn line_end(&self, from: usize) -> usize {
        let mut i = from;
        while i < self.t.len() && self.t.kind(i) != Some(Tk::Newline) {
            i += 1;
        }
        i
    }

    /// The statement or header on the tokens `s..e` of a line on `level`, and the
    /// block its colon opens.
    fn line(
        &mut self,
        s: usize,
        e: usize,
        level: Option<usize>,
        decorators: &mut Option<Decorators>,
    ) -> Option<Block> {
        if self.t.is_op(s, "@") {
            let fixture = self.decorator_is_fixture(s + 1, e);
            match decorators {
                Some(d) => {
                    if fixture == Fixture::Yes {
                        d.fixture = Fixture::Yes;
                    }
                }
                None => *decorators = Some(Decorators { first: s, fixture }),
            }
            return None;
        }
        let decorated = decorators.take();
        let mut at = s;
        if self.t.is_name(at, "async") && at + 1 < e {
            at += 1;
        }
        let keyword = if self.t.kind(at) == Some(Tk::Name) {
            self.t.text(at)
        } else {
            ""
        };
        match keyword {
            "def" => self.def(s, at, e, level, decorated),
            "class" => self.class(s, at, e, level, decorated),
            _ if COMPOUND.contains(&keyword) => self.compound(at, e, level),
            "match" | "case" if self.is_soft_compound(at, e) => self.compound(at, e, level),
            _ => {
                if let Some(level) = level {
                    for (a, b) in self.statements(s, e) {
                        self.simple(level, a, b);
                    }
                }
                None
            }
        }
    }

    /// Whether `match` or `case` at `at` heads a compound statement: its line ends in
    /// the colon, and it is not a name used in an expression.
    fn is_soft_compound(&self, at: usize, e: usize) -> bool {
        e > at + 1
            && self.t.is_op(e - 1, ":")
            && !["=", ".", ",", ":", ")", "]"]
                .iter()
                .any(|op| self.t.is_op(at + 1, op))
            && !ASSIGNMENTS.iter().any(|op| self.t.is_op(at + 1, op))
    }

    fn decorator_is_fixture(&self, s: usize, e: usize) -> Fixture {
        let mut dotted = String::new();
        let mut i = s;
        while i < e {
            match self.t.kind(i) {
                Some(Tk::Name) => dotted.push_str(self.t.text(i)),
                Some(Tk::Op) if self.t.is_op(i, ".") => dotted.push('.'),
                _ => break,
            }
            i += 1;
        }
        if dotted == "fixture" || dotted == "pytest.fixture" {
            Fixture::Yes
        } else {
            Fixture::No
        }
    }

    /// The colon of the header on `s..e` that opens its block: the first one outside
    /// every bracket, not one that a `lambda` takes.
    fn block_colon(&self, s: usize, e: usize) -> Option<usize> {
        let mut lambdas = 0usize;
        for i in self.top(s, e) {
            if self.t.is_name(i, "lambda") {
                lambdas += 1;
            } else if self.t.is_op(i, ":") {
                if lambdas == 0 {
                    return Some(i);
                }
                lambdas -= 1;
            }
        }
        None
    }

    /// The indices of the tokens of `s..e` outside every bracket (a bracket itself
    /// counts at the depth outside it).
    fn top(&self, s: usize, e: usize) -> impl Iterator<Item = usize> + '_ {
        let mut depth = 0usize;
        (s..e).filter(move |&i| {
            if self.t.kind(i) == Some(Tk::Op) {
                match self.t.text(i) {
                    "(" | "[" | "{" => {
                        depth += 1;
                        return depth == 1;
                    }
                    ")" | "]" | "}" => {
                        depth = depth.saturating_sub(1);
                        return depth == 0;
                    }
                    _ => {}
                }
            }
            depth == 0
        })
    }

    /// The statements of a line: its tokens split at each `;` outside a bracket.
    fn statements(&self, s: usize, e: usize) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        let mut from = s;
        for i in self.top(s, e) {
            if self.t.is_op(i, ";") {
                out.push((from, i));
                from = i + 1;
            }
        }
        out.push((from, e));
        out.retain(|(a, b)| a < b);
        out
    }

    /// The statement on `s..e` as a maker: its place and its tokens as written.
    fn maker(&self, s: usize, e: usize) -> Maker {
        let (line, column) = self.t.place(s);
        let mut text = String::new();
        let mut shown = 0usize;
        let mut cut = false;
        'tokens: for i in s..e {
            if matches!(
                self.t.kind(i),
                Some(Tk::Newline | Tk::Indent | Tk::Dedent) | None
            ) {
                continue;
            }
            // One space between two tokens, counted as a character like the rest.
            let separator = if text.is_empty() { None } else { Some(' ') };
            for c in separator.into_iter().chain(self.t.text(i).chars()) {
                if shown >= MAKER_TEXT {
                    cut = true;
                    break 'tokens;
                }
                text.push(if c == '\n' || c == '\r' { ' ' } else { c });
                shown += 1;
            }
        }
        if cut {
            text.push('…');
        }
        Maker { line, column, text }
    }

    fn def(
        &mut self,
        s: usize,
        at: usize,
        e: usize,
        level: Option<usize>,
        decorated: Option<Decorators>,
    ) -> Option<Block> {
        let Some(level) = level else {
            return self.opaque(at, e);
        };
        let name = if self.t.kind(at + 1) == Some(Tk::Name) {
            self.t.text(at + 1).to_owned()
        } else {
            String::new()
        };
        let colon = self.block_colon(at + 1, e);
        let inline = colon.is_some_and(|c| c + 1 < e);
        let body = &mut self.index.levels[level];
        if name == "__init__" || name == "__new__" {
            body.constructors += 1;
        }
        let mut block = Block {
            level: None,
            of_test: None,
        };
        if name.starts_with(TEST_PREFIX) {
            body.test_defs += 1;
            let fixture = decorated.is_some_and(|d| d.fixture == Fixture::Yes);
            if fixture {
                body.push(&name, Entry::NotTest);
            } else {
                let start = decorated.map_or(s, |d| d.first);
                let end = if inline { e + 1 } else { usize::MAX };
                body.push(&name, Entry::Test(Span { start, end }));
                block.of_test = Some((level, body.slots.len() - 1));
            }
        }
        if inline { None } else { Some(block) }
    }

    /// The block of a header on no level: its statements are on none.
    fn opaque(&self, at: usize, e: usize) -> Option<Block> {
        let colon = self.block_colon(at, e)?;
        if colon + 1 < e {
            None
        } else {
            Some(Block {
                level: None,
                of_test: None,
            })
        }
    }

    fn class(
        &mut self,
        s: usize,
        at: usize,
        e: usize,
        level: Option<usize>,
        decorated: Option<Decorators>,
    ) -> Option<Block> {
        let Some(parent) = level else {
            return self.opaque(at, e);
        };
        let name = if self.t.kind(at + 1) == Some(Tk::Name) {
            self.t.text(at + 1).to_owned()
        } else {
            String::new()
        };
        let colon = self.block_colon(at + 1, e).unwrap_or(e);
        let mut bases = Vec::new();
        let mut metaclass = Metaclass::Default;
        // The parameters of a generic class (`class TestBox[T](Base):`) come before its
        // bases.
        let open = if self.t.is_op(at + 2, "[") {
            self.close_of(at + 2, colon).map_or(colon, |c| c + 1)
        } else {
            at + 2
        };
        if self.t.is_op(open, "(")
            && let Some(close) = self.close_of(open, colon)
        {
            let mut from = open + 1;
            let mut elements: Vec<(usize, usize)> = Vec::new();
            for i in self.top(open + 1, close) {
                if self.t.is_op(i, ",") {
                    elements.push((from, i));
                    from = i + 1;
                }
            }
            elements.push((from, close));
            for (a, b) in elements {
                if a >= b {
                    continue;
                }
                if self.t.kind(a) == Some(Tk::Name) && self.t.is_op(a + 1, "=") {
                    if self.t.text(a) == "metaclass" {
                        metaclass = Metaclass::Named;
                    }
                    continue;
                }
                bases.push(self.base(a, b));
            }
        }
        let header = self.maker(s, colon);
        let decorated_maker = decorated.map(|d| {
            let end = self.line_end(d.first);
            self.maker(d.first, end)
        });
        let new_level = self.index.levels.len();
        self.index.levels.push(Level::new());
        self.index.levels[parent].push(
            &name,
            Entry::Class {
                class: Class {
                    name: name.clone(),
                    bases,
                    header,
                    decorated: decorated_maker,
                    metaclass,
                },
                level: new_level,
            },
        );
        if colon + 1 < e {
            for (a, b) in self.statements(colon + 1, e) {
                self.simple(new_level, a, b);
            }
            None
        } else {
            Some(Block {
                level: Some(new_level),
                of_test: None,
            })
        }
    }

    fn base(&self, a: usize, b: usize) -> Base {
        let mut written = String::new();
        let mut expect_name = true;
        for i in a..b {
            if expect_name && self.t.kind(i) == Some(Tk::Name) {
                written.push_str(self.t.text(i));
                expect_name = false;
            } else if !expect_name && self.t.is_op(i, ".") {
                written.push('.');
                expect_name = true;
            } else {
                return Base::Other;
            }
        }
        if expect_name {
            Base::Other
        } else {
            Base::Dotted(written)
        }
    }

    /// The bracket that closes the one at `open`, before `limit`.
    fn close_of(&self, open: usize, limit: usize) -> Option<usize> {
        let mut depth = 0usize;
        for i in open..limit {
            if self.t.kind(i) == Some(Tk::Op) {
                match self.t.text(i) {
                    "(" | "[" | "{" => depth += 1,
                    ")" | "]" | "}" => {
                        depth = depth.saturating_sub(1);
                        if depth == 0 {
                            return Some(i);
                        }
                    }
                    _ => {}
                }
            }
        }
        None
    }

    /// A compound statement whose block is part of the level it is on.
    fn compound(&mut self, at: usize, e: usize, level: Option<usize>) -> Option<Block> {
        let Some(level) = level else {
            return self.opaque(at, e);
        };
        let colon = self.block_colon(at, e).unwrap_or(e);
        // What the header binds.
        match self.t.text(at) {
            "for" => {
                let end = self
                    .top(at + 1, colon)
                    .find(|&i| self.t.is_name(i, "in"))
                    .unwrap_or(colon);
                for i in self.bare_names(at + 1, end) {
                    self.bind(level, i, at, colon);
                }
                self.stores(level, at + 1, end, at, colon);
            }
            "with" | "except" => {
                for i in at..colon {
                    if self.t.is_name(i, "as") {
                        if self.t.is_op(i + 1, "(") {
                            let end = self.close_of(i + 1, colon).map_or(colon, |c| c + 1);
                            for n in self.bare_names(i + 1, end.min(colon)) {
                                self.bind(level, n, at, colon);
                            }
                            self.stores(level, i + 1, end.min(colon), at, colon);
                        } else if let Some(chain) = self.chain(i + 1, colon, at, colon)
                            && !chain.links.is_empty()
                        {
                            // `with cm() as module.test_x:` stores through a chain.
                            self.judge(level, &chain);
                        } else {
                            for n in self.bare_names(i + 1, (i + 2).min(colon)) {
                                self.bind(level, n, at, colon);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        self.walruses(level, at, colon.min(e));
        if colon + 1 < e {
            for (a, b) in self.statements(colon + 1, e) {
                self.simple(level, a, b);
            }
            None
        } else {
            Some(Block {
                level: Some(level),
                of_test: None,
            })
        }
    }

    /// Binds the names before each `:=` of `s..e`.
    fn walruses(&mut self, level: usize, s: usize, e: usize) {
        for i in s..e {
            if self.t.is_op(i, ":=") && i > s && self.t.kind(i - 1) == Some(Tk::Name) {
                self.bind(level, i - 1, s, e);
            }
        }
    }

    /// A name bound by the statement on `s..e`: one that starts like a test or a test
    /// class may make one.
    fn bind(&mut self, level: usize, name_at: usize, s: usize, e: usize) {
        let name = self.t.text(name_at);
        let sought = if name.starts_with(TEST_PREFIX) {
            Sought::Function
        } else if name.starts_with(CLASS_PREFIX) {
            Sought::Class
        } else {
            return;
        };
        let maker = self.maker(s, e);
        self.index.levels[level].makers_of(sought).add(maker);
    }

    /// The names of `s..e` that are bound there, not looked through: not after a `.`,
    /// not before a `.`, `(` or `[`, and not inside a call or a subscript.
    fn bare_names(&self, s: usize, e: usize) -> Vec<usize> {
        let mut found = Vec::new();
        let mut trailer = 0usize;
        let mut stack: Vec<bool> = Vec::new();
        for i in s..e.min(self.t.len()) {
            match self.t.kind(i) {
                Some(Tk::Op) => match self.t.text(i) {
                    "(" | "[" | "{" => {
                        let after_value = i > s
                            && (self.t.kind(i - 1) == Some(Tk::Name)
                                || self.t.is_op(i - 1, ")")
                                || self.t.is_op(i - 1, "]"))
                            && !self.t.is_name(i - 1, "in");
                        stack.push(after_value);
                        if after_value {
                            trailer += 1;
                        }
                    }
                    ")" | "]" | "}" => {
                        let was_trailer = stack.pop() == Some(true);
                        trailer -= usize::from(was_trailer);
                    }
                    _ => {}
                },
                Some(Tk::Name) => {
                    let after_dot = i > s && self.t.is_op(i - 1, ".");
                    let looks_on = self.t.is_op(i + 1, ".")
                        || self.t.is_op(i + 1, "(")
                        || self.t.is_op(i + 1, "[");
                    let word = self.t.text(i);
                    if trailer == 0 && !after_dot && !looks_on && !KEYWORDS.contains(&word) {
                        found.push(i);
                    }
                }
                _ => {}
            }
        }
        found
    }

    /// The stores through a chain among the targets `a..b` of the statement `s..e`
    /// (`for module.test_x in …`, `[globals()["test_y"]] = …`): each chain that
    /// starts at a name not looked through, and goes on with `.`, `[` or `(`, is
    /// judged.
    fn stores(&mut self, level: usize, a: usize, b: usize, s: usize, e: usize) {
        let mut heads = Vec::new();
        let mut trailer = 0usize;
        let mut stack: Vec<bool> = Vec::new();
        for i in a..b.min(self.t.len()) {
            match self.t.kind(i) {
                Some(Tk::Op) => match self.t.text(i) {
                    "(" | "[" | "{" => {
                        let after_value = i > a
                            && (self.t.kind(i - 1) == Some(Tk::Name)
                                || self.t.is_op(i - 1, ")")
                                || self.t.is_op(i - 1, "]"));
                        stack.push(after_value);
                        trailer += usize::from(after_value);
                    }
                    ")" | "]" | "}" => {
                        trailer -= usize::from(stack.pop() == Some(true));
                    }
                    _ => {}
                },
                Some(Tk::Name) => {
                    let after_dot = i > a && self.t.is_op(i - 1, ".");
                    let goes_on = self.t.is_op(i + 1, ".")
                        || self.t.is_op(i + 1, "[")
                        || self.t.is_op(i + 1, "(");
                    if trailer == 0 && !after_dot && goes_on {
                        heads.push(i);
                    }
                }
                _ => {}
            }
        }
        for head in heads {
            if let Some(chain) = self.chain(head, b, s, e)
                && !chain.links.is_empty()
            {
                self.judge(level, &chain);
            }
        }
    }

    /// A simple statement on `s..e` on `level`.
    fn simple(&mut self, level: usize, s: usize, e: usize) {
        match self.t.kind(s) {
            Some(Tk::Name) => {}
            Some(Tk::Op)
                if self.t.is_op(s, "(") || self.t.is_op(s, "[") || self.t.is_op(s, "{") =>
            {
                let assigns = self.top(s, e).any(|i| {
                    self.t.is_op(i, "=")
                        || (self.t.kind(i) == Some(Tk::Op) && ASSIGNMENTS.contains(&self.t.text(i)))
                });
                if assigns {
                    self.assignment_or_call(level, s, e);
                } else {
                    self.bracketed(level, s, e);
                }
                self.walruses(level, s, e);
                return;
            }
            // A starred target: `*test_a, b = values`.
            Some(Tk::Op) if self.t.is_op(s, "*") => {
                self.assignment_or_call(level, s, e);
                self.walruses(level, s, e);
                return;
            }
            _ => return,
        }
        match self.t.text(s) {
            "import" => self.import(level, s, e),
            "from" => self.import_from(level, s, e),
            "del" => self.deleted(level, s, e),
            "global" | "nonlocal" | "pass" | "break" | "continue" | "return" | "raise"
            | "assert" | "yield" | "await" | "lambda" | "not" | "None" | "True" | "False" => {
                self.walruses(level, s, e);
            }
            _ => {
                self.assignment_or_call(level, s, e);
                self.walruses(level, s, e);
            }
        }
    }

    /// A statement that starts with a bracket: it may call, and so make a test.
    fn bracketed(&mut self, level: usize, s: usize, e: usize) {
        let calls = (s + 1..e).any(|i| {
            self.t.is_op(i, "(")
                && (self.t.kind(i - 1) == Some(Tk::Name)
                    || self.t.is_op(i - 1, ")")
                    || self.t.is_op(i - 1, "]"))
        });
        if calls {
            let maker = self.maker(s, e);
            self.index.levels[level].makers_of(Sought::Any).add(maker);
        }
    }

    fn import(&mut self, level: usize, s: usize, e: usize) {
        let mut from = s + 1;
        let mut elements: Vec<(usize, usize)> = Vec::new();
        for i in self.top(s + 1, e) {
            if self.t.is_op(i, ",") {
                elements.push((from, i));
                from = i + 1;
            }
        }
        elements.push((from, e));
        for (a, b) in elements {
            if a >= b {
                continue;
            }
            let alias = if b >= a + 2 && self.t.is_name(b - 2, "as") && b > 0 {
                Some(b - 1)
            } else {
                None
            };
            let bound = alias.unwrap_or(a);
            // `import unittest` and `import unittest.mock` bind `unittest`; an alias
            // binds the module it names.
            let module = self.dotted(a, alias.map_or(b, |x| x - 1));
            let binds_unittest = match alias {
                Some(_) => module == "unittest",
                None => module.split('.').next() == Some("unittest"),
            };
            if level == 0 && binds_unittest {
                self.index.unittest.insert(self.t.text(bound).to_owned());
            }
            self.bind(level, bound, s, e);
        }
    }

    /// The names of `a..b` written as `name.name`, joined with dots.
    fn dotted(&self, a: usize, b: usize) -> String {
        (a..b).map(|i| self.t.text(i)).collect()
    }

    fn import_from(&mut self, level: usize, s: usize, e: usize) {
        let Some(import) = (s + 1..e).find(|&i| self.t.is_name(i, "import")) else {
            return;
        };
        if self.t.is_op(import + 1, "*") {
            let maker = self.maker(s, e);
            self.index.levels[level].makers_of(Sought::Any).add(maker);
            return;
        }
        let from_unittest = level == 0 && self.dotted(s + 1, import) == "unittest";
        let (mut a, mut b) = (import + 1, e);
        if self.t.is_op(a, "(") {
            a += 1;
            if b > a && self.t.is_op(b - 1, ")") {
                b -= 1;
            }
        }
        let mut from = a;
        let mut elements: Vec<(usize, usize)> = Vec::new();
        for i in a..b {
            if self.t.is_op(i, ",") {
                elements.push((from, i));
                from = i + 1;
            }
        }
        elements.push((from, b));
        for (x, y) in elements {
            if x >= y {
                continue;
            }
            let (name, bound) = if y >= x + 3 && self.t.is_name(y - 2, "as") {
                (x, y - 1)
            } else {
                (x, x)
            };
            if from_unittest {
                self.index
                    .from_unittest
                    .insert(self.t.text(bound).to_owned(), self.t.text(name).to_owned());
                // The test case classes themselves hold no test: importing one is not
                // a name that may make one, whatever it starts with.
                if is_trusted_bare(self.t.text(name)) {
                    continue;
                }
            }
            self.bind(level, bound, s, e);
        }
    }

    /// `del a.b[c]`: a store through a chain.
    fn deleted(&mut self, level: usize, s: usize, e: usize) {
        let mut from = s + 1;
        let mut elements: Vec<(usize, usize)> = Vec::new();
        for i in self.top(s + 1, e) {
            if self.t.is_op(i, ",") {
                elements.push((from, i));
                from = i + 1;
            }
        }
        elements.push((from, e));
        for (a, b) in elements {
            if let Some(chain) = self.chain(a, b, s, e)
                && !chain.links.is_empty()
            {
                self.judge(level, &chain);
            }
        }
    }

    /// A statement that assigns, or calls.
    fn assignment_or_call(&mut self, level: usize, s: usize, e: usize) {
        let tops: Vec<usize> = self.top(s, e).collect();
        let equals: Vec<usize> = tops
            .iter()
            .copied()
            .filter(|&i| self.t.is_op(i, "="))
            .collect();
        let augmented = tops
            .iter()
            .copied()
            .find(|&i| self.t.kind(i) == Some(Tk::Op) && ASSIGNMENTS.contains(&self.t.text(i)));
        if let Some(&last) = equals.last() {
            let mut from = s;
            let mut targets = Vec::new();
            for &eq in &equals {
                targets.push((from, eq));
                from = eq + 1;
            }
            for (a, b) in targets {
                self.target(level, a, b, s, e, Some((last + 1, e)));
            }
        } else if let Some(op) = augmented {
            self.target(level, s, op, s, e, None);
        } else if self.t.kind(s) == Some(Tk::Name) && self.t.is_op(s + 1, ":") {
            // An annotation with no value binds nothing.
        } else if let Some(chain) = self.chain(s, e, s, e)
            && chain.links.contains(&Link::Call)
        {
            self.judge(level, &chain);
        }
    }

    /// The targets `a..b` of an assignment, of the statement `s..e` whose value is
    /// `value`.
    fn target(
        &mut self,
        level: usize,
        a: usize,
        b: usize,
        s: usize,
        e: usize,
        value: Option<(usize, usize)>,
    ) {
        let mut from = a;
        let mut elements: Vec<(usize, usize)> = Vec::new();
        for i in self.top(a, b) {
            if self.t.is_op(i, ",") {
                elements.push((from, i));
                from = i + 1;
            }
        }
        elements.push((from, b));
        for (x, mut y) in elements {
            if x >= y {
                continue;
            }
            let mut x = x;
            if self.t.is_op(x, "*") {
                x += 1;
            }
            // An annotated target binds its name: `name: type = value`.
            if self.t.kind(x) == Some(Tk::Name) && self.t.is_op(x + 1, ":") {
                y = x + 1;
            }
            if x >= y {
                continue;
            }
            if self.t.is_op(x, "(") || self.t.is_op(x, "[") {
                for n in self.bare_names(x, y) {
                    self.bind(level, n, s, e);
                }
                self.stores(level, x, y, s, e);
            } else if let Some(chain) = self.chain(x, y, s, e) {
                if chain.links.is_empty() {
                    if chain.head == "__test__" {
                        self.switch(level, value, s, e);
                    } else {
                        self.bind(level, x, s, e);
                    }
                } else {
                    self.judge(level, &chain);
                }
            }
        }
    }

    /// `__test__ = value`: `False` makes nothing of the level a test, `True` changes
    /// nothing, any other value may make tests or unmake them.
    fn switch(&mut self, level: usize, value: Option<(usize, usize)>, s: usize, e: usize) {
        let literal = match value {
            Some((a, b)) if b == a + 1 && self.t.kind(a) == Some(Tk::Name) => {
                Some(self.t.text(a).to_owned())
            }
            _ => None,
        };
        match literal.as_deref() {
            Some("False") => self.index.levels[level].switch = Switch::Off,
            Some("True") => {}
            _ => {
                let maker = self.maker(s, e);
                self.index.levels[level].makers_of(Sought::Any).add(maker);
            }
        }
    }

    /// Judges a chain a statement calls or stores through.
    fn judge(&mut self, level: usize, chain: &Chain) {
        if let Harmless::MayMake(maker) = chain_is_harmless(chain) {
            self.index.levels[level].makers_of(Sought::Any).add(maker);
        }
    }

    /// The chain a statement of `s..e` starts with on `a..b`: its first name, then
    /// each `.name`, `[…]` and `(…)`; none when it starts with no name.
    fn chain(&self, a: usize, b: usize, s: usize, e: usize) -> Option<Chain> {
        if self.t.kind(a) != Some(Tk::Name) || KEYWORDS.contains(&self.t.text(a)) {
            return None;
        }
        let head = self.t.text(a).to_owned();
        let mut links = Vec::new();
        let mut i = a + 1;
        while i < b {
            if self.t.is_op(i, ".") && self.t.kind(i + 1) == Some(Tk::Name) {
                links.push(Link::Attribute(self.t.text(i + 1).to_owned()));
                i += 2;
            } else if self.t.is_op(i, "[") {
                let close = self.close_of(i, b)?;
                let literal = close == i + 2 && self.t.kind(i + 1) == Some(Tk::Str);
                links.push(Link::Subscript(if literal {
                    Subscript::Literal(strip_quotes(self.t.text(i + 1)))
                } else {
                    Subscript::Other
                }));
                i = close + 1;
            } else if self.t.is_op(i, "(") {
                let close = self.close_of(i, b)?;
                links.push(Link::Call);
                i = close + 1;
            } else {
                break;
            }
        }
        Some(Chain {
            statement: self.maker(s, e),
            head,
            links,
        })
    }
}

/// The text of a string literal between its quotes (any prefix dropped).
fn strip_quotes(literal: &str) -> String {
    let body = literal.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    for quote in ["\"\"\"", "'''", "\"", "'"] {
        if let Some(inner) = body
            .strip_prefix(quote)
            .and_then(|rest| rest.strip_suffix(quote))
        {
            return inner.to_owned();
        }
    }
    body.to_owned()
}

#[cfg(test)]
#[path = "index_tests.rs"]
mod tests;
