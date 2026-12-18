//! What a `def` of a module level gives back where it is used as a decorator, read from
//! its tokens alone: a function pytest runs as it runs the one decorated, or something
//! not told. The one judgement of it ([`returned`]).
//!
//! It is told only for the plain forms: one that gives back the function it is given, or
//! a function written in it that takes its place, and does nothing with either that may
//! make it no test. Every other form is not told, never read as one that does nothing.
//! What code outside the `def` does to the function later is not read.

use std::collections::BTreeSet;

use super::super::lex::{Tk, Tokens};
use super::super::name::KEYWORDS;
use super::{Span, TEST_SWITCH};

/// What a decorator gives back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum Given {
    /// A function: the one decorated, or one written in the decorator.
    Function,
    /// It is not told.
    Unsettled,
}

impl Given {
    fn when(function: bool) -> Self {
        if function {
            Self::Function
        } else {
            Self::Unsettled
        }
    }
}

/// What a `def` gives back as a decorator, by how the decorator is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in super::super) struct Returned {
    /// Written as its name alone (`@deco`).
    pub(in super::super) bare: Given,
    /// Written as one call of it (`@deco(…)`).
    pub(in super::super) called: Given,
}

/// What the `def` whose tokens are `span`, its header ending before `head_end`, gives
/// back as a decorator. `plain` is whether it has no decorator of its own; `wraps` tells
/// whether a name, as its parts, is `functools.wraps`.
pub(super) fn returned(
    t: &Tokens<'_>,
    span: Span,
    head_end: usize,
    plain: bool,
    wraps: &dyn Fn(&[&str]) -> bool,
) -> Returned {
    let unsettled = Returned {
        bare: Given::Unsettled,
        called: Given::Unsettled,
    };
    if !plain || t.is_name(span.start, "async") {
        return unsettled;
    }
    let reader = Reader { t, wraps };
    let Some(def) = reader.def(span.start, head_end, span.end.min(t.len())) else {
        return unsettled;
    };
    Returned {
        bare: Given::when(reader.gives_a_function(&def)),
        called: Given::when(reader.gives_a_decorator(&def)),
    }
}

/// A logical line: its tokens, and how deep it is below the body it is in.
#[derive(Debug, Clone, Copy)]
struct Line {
    start: usize,
    end: usize,
    depth: usize,
}

/// A `def` or a `class` written in a body.
#[derive(Debug)]
struct Inner {
    name: String,
    class: bool,
    /// The places of its decorators among the lines of the body.
    decorators: Vec<usize>,
    /// The token that starts its header, and its body.
    start: usize,
    body: (usize, usize),
}

/// A `def` read: its first parameter, when it takes one by its place; each line of its
/// body, with whether it is of the body itself, not of a `def` or a `class` in it; and
/// those.
#[derive(Debug)]
struct Def {
    first: Option<String>,
    body: (usize, usize),
    lines: Vec<(Line, bool)>,
    inner: Vec<Inner>,
}

/// What a `return` gives back.
#[derive(Debug, PartialEq, Eq)]
enum Value<'t> {
    Name(&'t str),
    /// `pytest.mark.<name>(…)` or `pytest.mark.<name>`.
    Mark,
    /// `pytest.mark.<name>(x)`, with one name: the mark given a value, or, where the name
    /// holds a function, that function marked.
    MarkOf(&'t str),
    /// A mark called with one name after its own brackets: `pytest.mark.<name>(…)(f)`.
    Marked(&'t str),
    Other,
}

struct Reader<'r, 'b> {
    t: &'r Tokens<'b>,
    wraps: &'r dyn Fn(&[&str]) -> bool,
}

impl Reader<'_, '_> {
    /// The `def` whose header starts at `start` and whose body is `from..to`.
    fn def(&self, start: usize, from: usize, to: usize) -> Option<Def> {
        let t = self.t;
        let name = if t.is_name(start, "async") {
            start + 2
        } else {
            start + 1
        };
        let mut open = name + 1;
        if t.is_op(open, "[") {
            open = self.close(open, from)? + 1;
        }
        if !t.is_op(open, "(") {
            return None;
        }
        let first = (t.kind(open + 1) == Some(Tk::Name) && !KEYWORDS.contains(&t.text(open + 1)))
            .then(|| t.text(open + 1).to_owned());
        let lines = self.lines(from, to);
        let mut marked: Vec<(Line, bool)> = Vec::with_capacity(lines.len());
        let mut inner = Vec::new();
        let mut decorators = Vec::new();
        let mut i = 0;
        while i < lines.len() {
            let line = lines[i];
            marked.push((line, true));
            i += 1;
            if t.is_op(line.start, "@") {
                decorators.push(i - 1);
                continue;
            }
            let at = if t.is_name(line.start, "async") {
                line.start + 1
            } else {
                line.start
            };
            let class = t.is_name(at, "class");
            if !class && !t.is_name(at, "def") {
                decorators.clear();
                continue;
            }
            let colon = self.colon(at, line.end)?;
            let body = if colon + 1 < line.end {
                (colon + 1, line.end)
            } else {
                let body_from = line.end;
                let mut body_to = line.end;
                while let Some(next) = lines.get(i).filter(|next| next.depth > line.depth) {
                    marked.push((*next, false));
                    body_to = next.end;
                    i += 1;
                }
                (body_from, body_to)
            };
            inner.push(Inner {
                name: t.text(at + 1).to_owned(),
                class,
                decorators: std::mem::take(&mut decorators),
                start: line.start,
                body,
            });
        }
        Some(Def {
            first,
            body: (from, to),
            lines: marked,
            inner,
        })
    }

    /// The logical lines of `from..to`, the blocks counted from its first.
    fn lines(&self, from: usize, to: usize) -> Vec<Line> {
        let mut out = Vec::new();
        let mut depth = 0usize;
        let mut start: Option<usize> = None;
        for i in from..to {
            match self.t.kind(i) {
                Some(Tk::Indent) => depth += 1,
                Some(Tk::Dedent) => depth = depth.saturating_sub(1),
                Some(Tk::Newline) | None => {
                    if let Some(start) = start.take() {
                        out.push(Line {
                            start,
                            end: i,
                            depth,
                        });
                    }
                }
                Some(_) => {
                    start.get_or_insert(i);
                }
            }
        }
        if let Some(start) = start {
            out.push(Line {
                start,
                end: to,
                depth,
            });
        }
        let least = out.iter().map(|line| line.depth).min().unwrap_or_default();
        for line in &mut out {
            line.depth -= least;
        }
        out
    }

    /// Whether the `def`, given a function, gives back a function pytest runs as a test.
    fn gives_a_function(&self, def: &Def) -> bool {
        let Some(first) = def.first.as_deref() else {
            return false;
        };
        let Some(returns) = self.returns(def) else {
            return false;
        };
        let mut given: BTreeSet<&str> = BTreeSet::from([first]);
        for value in &returns {
            match value {
                Value::Name(name) | Value::MarkOf(name) | Value::Marked(name) if *name == first => {
                }
                Value::Name(name) => {
                    let written: Vec<&Inner> =
                        def.inner.iter().filter(|one| one.name == *name).collect();
                    if written.is_empty()
                        || !written.iter().all(|one| {
                            !one.class
                                && one
                                    .decorators
                                    .iter()
                                    .all(|&at| self.is_wraps(def.lines[at].0, first))
                        })
                    {
                        return false;
                    }
                    given.insert(*name);
                }
                Value::Mark | Value::MarkOf(_) | Value::Marked(_) | Value::Other => {
                    return false;
                }
            }
        }
        self.only_looked_at(def, &given, Some(first))
    }

    /// Whether the `def`, called, gives back a decorator that gives back a function: one
    /// written in it, or a mark of pytest.
    fn gives_a_decorator(&self, def: &Def) -> bool {
        let Some(returns) = self.returns(def) else {
            return false;
        };
        let mut given: BTreeSet<&str> = BTreeSet::new();
        for value in &returns {
            match value {
                Value::Mark => {}
                Value::MarkOf(name) if def.inner.iter().all(|one| one.name != *name) => {}
                // A mark of a function written in it gives that function back.
                Value::Name(name) | Value::MarkOf(name) => {
                    let written: Vec<&Inner> =
                        def.inner.iter().filter(|one| one.name == *name).collect();
                    if written.is_empty()
                        || !written.iter().all(|one| {
                            !one.class
                                && one.decorators.is_empty()
                                && !self.t.is_name(one.start, "async")
                                && self
                                    .def(one.start, one.body.0, one.body.1)
                                    .is_some_and(|inner| self.gives_a_function(&inner))
                        })
                    {
                        return false;
                    }
                    given.insert(*name);
                }
                Value::Marked(_) | Value::Other => return false,
            }
        }
        self.only_looked_at(def, &given, None)
    }

    /// What each `return` of the body itself gives back; none when the body may end
    /// another way, is a generator's, names `__test__` anywhere, or binds a name of a
    /// scope around it.
    fn returns(&self, def: &Def) -> Option<Vec<Value<'_>>> {
        let t = self.t;
        if (def.body.0..def.body.1).any(|i| {
            t.text(i).contains(TEST_SWITCH) || t.is_name(i, "nonlocal") || t.is_name(i, "global")
        }) {
            return None;
        }
        let (last, own) = def.lines.last()?;
        if !own || last.depth != 0 || !t.is_name(last.start, "return") {
            return None;
        }
        let mut out = Vec::new();
        for (line, _) in def.lines.iter().filter(|(_, own)| *own) {
            let mut within = line.start + 1..line.end;
            if within
                .clone()
                .chain([line.start])
                .any(|i| t.is_name(i, "yield"))
                || within.any(|i| t.is_name(i, "return") || t.is_op(i, ";"))
            {
                return None;
            }
            if t.is_name(line.start, "return") {
                out.push(self.value(line.start + 1, line.end));
            }
        }
        Some(out)
    }

    /// What `a..b`, the value of a `return`, is.
    fn value(&self, a: usize, b: usize) -> Value<'_> {
        let t = self.t;
        let name = |at: usize| t.kind(at) == Some(Tk::Name) && !KEYWORDS.contains(&t.text(at));
        if b == a + 1 && name(a) {
            return Value::Name(t.text(a));
        }
        let Some(mut at) = self.mark(a) else {
            return Value::Other;
        };
        if at == b {
            return Value::Mark;
        }
        if b == at + 3 && t.is_op(at, "(") && name(at + 1) && t.is_op(at + 2, ")") {
            return Value::MarkOf(t.text(at + 1));
        }
        match self.close(at, b) {
            Some(close) => at = close + 1,
            None => return Value::Other,
        }
        if at == b {
            return Value::Mark;
        }
        if b == at + 3 && t.is_op(at, "(") && name(at + 1) && t.is_op(at + 2, ")") {
            return Value::Marked(t.text(at + 1));
        }
        Value::Other
    }

    /// The token after `pytest.mark.<name>` at `at`, when it is there.
    fn mark(&self, at: usize) -> Option<usize> {
        let t = self.t;
        (t.is_name(at, "pytest")
            && t.is_op(at + 1, ".")
            && t.is_name(at + 2, "mark")
            && t.is_op(at + 3, ".")
            && t.kind(at + 4) == Some(Tk::Name))
        .then_some(at + 5)
    }

    /// Whether `line` is the decorator `functools.wraps(first)`.
    fn is_wraps(&self, line: Line, first: &str) -> bool {
        line.end >= line.start + 5
            && self.t.is_name(line.end - 2, first)
            && self.t.is_op(line.end - 1, ")")
            && self.called_before(line.end - 2) == Some(line.start + 1)
            && self.is_wraps_call(line.end - 2)
    }

    /// The first token of the name called with the argument at `at`, its first: `a.b` of
    /// `a.b(…`.
    fn called_before(&self, at: usize) -> Option<usize> {
        let t = self.t;
        let open = at.checked_sub(1).filter(|&open| t.is_op(open, "("))?;
        let mut head = open.checked_sub(1)?;
        while head >= 2 && t.is_op(head - 1, ".") && t.kind(head - 2) == Some(Tk::Name) {
            head -= 2;
        }
        (t.kind(head) == Some(Tk::Name)).then_some(head)
    }

    /// Whether the name at `at` is the first argument of a call of `functools.wraps`.
    fn is_wraps_call(&self, at: usize) -> bool {
        let Some(head) = self.called_before(at) else {
            return false;
        };
        let parts: Vec<&str> = (head..at - 1).step_by(2).map(|i| self.t.text(i)).collect();
        (self.wraps)(&parts)
    }

    /// Whether the name at `at` is the one thing a mark of pytest is called with:
    /// `pytest.mark.<name>(…)(f)` or `pytest.mark.<name>(f)`.
    fn is_marked(&self, at: usize) -> bool {
        let t = self.t;
        if at < 6 || !t.is_op(at - 1, "(") || !t.is_op(at + 1, ")") {
            return false;
        }
        let mut last = at - 2;
        if t.is_op(last, ")") {
            let mut depth = 0usize;
            loop {
                if t.is_op(last, ")") || t.is_op(last, "]") || t.is_op(last, "}") {
                    depth += 1;
                } else if t.is_op(last, "(") || t.is_op(last, "[") || t.is_op(last, "{") {
                    depth -= 1;
                }
                let Some(before) = last.checked_sub(1) else {
                    return false;
                };
                last = before;
                if depth == 0 {
                    break;
                }
            }
        }
        last >= 4 && self.mark(last - 4) == Some(last + 1)
    }

    /// Whether the body itself, outside the `def`s and classes in it, does nothing with
    /// the names `given` but give them back, look at an attribute, store one it writes by
    /// name, and hand one to `functools.wraps` (only `first`, the function decorated) or
    /// to a mark of pytest: none is bound again, deleted, called, or handed to anything
    /// else.
    fn only_looked_at(&self, def: &Def, given: &BTreeSet<&str>, first: Option<&str>) -> bool {
        let t = self.t;
        def.lines.iter().filter(|(_, own)| *own).all(|(line, _)| {
            t.is_name(line.start, "return")
                || (line.start..line.end).all(|i| {
                    let named = t.kind(i) == Some(Tk::Name)
                        && given.contains(t.text(i))
                        && !(i > 0 && t.is_op(i - 1, "."));
                    !named
                        || (i > 0 && t.is_name(i - 1, "def") && first != Some(t.text(i)))
                        || self.is_marked(i)
                        || (first == Some(t.text(i))
                            && t.is_op(i + 1, ")")
                            && self.is_wraps_call(i))
                        || self.is_attribute(i)
                })
        })
    }

    /// Whether the name at `at` is only looked through, at attributes that are not
    /// `__dict__`, with nothing called or looked up in what is found.
    fn is_attribute(&self, at: usize) -> bool {
        let t = self.t;
        let mut last = at;
        while t.is_op(last + 1, ".") && t.kind(last + 2) == Some(Tk::Name) {
            if t.text(last + 2) == "__dict__" {
                return false;
            }
            last += 2;
        }
        last != at && !t.is_op(last + 1, "(") && !t.is_op(last + 1, "[")
    }

    /// The bracket that closes the one at `open`, before `limit`.
    fn close(&self, open: usize, limit: usize) -> Option<usize> {
        let mut depth = 0usize;
        for i in open..limit {
            if self.t.is_op(i, "(") || self.t.is_op(i, "[") || self.t.is_op(i, "{") {
                depth += 1;
            } else if self.t.is_op(i, ")") || self.t.is_op(i, "]") || self.t.is_op(i, "}") {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(i);
                }
            } else if depth == 0 {
                return None;
            }
        }
        None
    }

    /// The colon that ends the header on `from..to`: the first outside every bracket.
    fn colon(&self, from: usize, to: usize) -> Option<usize> {
        let mut depth = 0usize;
        (from..to).find(|&i| {
            if self.t.is_op(i, "(") || self.t.is_op(i, "[") || self.t.is_op(i, "{") {
                depth += 1;
            } else if self.t.is_op(i, ")") || self.t.is_op(i, "]") || self.t.is_op(i, "}") {
                depth = depth.saturating_sub(1);
            }
            depth == 0 && self.t.is_op(i, ":")
        })
    }
}
