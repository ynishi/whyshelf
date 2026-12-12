//! The doc tests of a Rust file, for the space `rust-test`: which code blocks of the
//! docs rustdoc runs as doc tests, the item each is of and its place among the doc
//! tests of that item, its text, and what the `cfg`s over it in its file come to. The
//! rules are on the page of the space, "Doc tests" ([`rust_test`](super)); this module
//! is where they are carried out.
//!
//! | what | what it does |
//! |---|---|
//! | `scan` | the doc tests of a file by the item they are of, and why it may hold one it does not name |
//! | `cfg_of`, `doc_cfg` | what `cfg`s come to under the cfgs rustdoc sets for doc tests (`doc` and `doctest` set, `test` not), every other predicate not evaluated |
//!
//! The docs of an item are read as rustdoc 1.95.0 reads them: its doc attributes in
//! their order (`///` and `//!` are such attributes, their text a string literal whose
//! escapes are read back), each line of each one with the common indent left out
//! (`unindent_doc_fragments` and `add_doc_fragment` of `rustc_resolve`), and the code
//! blocks found in that Markdown by the reader rustdoc uses (`pulldown-cmark` 0.11.3, with
//! the options of `main_body_opts`), as `find_codes` finds them.

use std::collections::BTreeMap;
use std::num::NonZeroU32;

use proc_macro2::{Delimiter, Group, Literal, TokenTree};
use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag};
use whyshelf_core::domain::nonempty::NonBlank;

use super::super::test_listing::said;
use super::tree::{declared_name, is_word, item_keyword, self_type};
use super::{
    Call, DocIndex, Items, Kind, Makers, Scanned, Scope, Segment, Trusted, bracket, is_test,
    is_test_path, path_at, predicates, punct,
};

/// What the `cfg`s over a doc test come to under the cfgs rustdoc sets for doc tests
/// (`doc` and `doctest` set, `test` not), every other predicate not evaluated. One that
/// is false leaves the doc test out, and is no value of this: such a doc test is not
/// counted, and where it is asked for, `None` of an `Option<DocCfg>` says so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum DocCfg {
    /// Every `cfg` holds (or there is none).
    Holds,
    /// A `cfg` that cannot be evaluated (a feature, a target, `any(test, feature =
    /// "x")`): which one.
    Unevaluated(NonBlank),
}

impl DocCfg {
    /// What is under `outer` and then under `inner`: false when either is, not
    /// evaluated when either is (the first of them), else it holds.
    pub(super) fn and(outer: Option<Self>, inner: Option<Self>) -> Option<Self> {
        match (outer?, inner?) {
            (Self::Holds, Self::Holds) => Some(Self::Holds),
            (Self::Unevaluated(why), _) | (_, Self::Unevaluated(why)) => {
                Some(Self::Unevaluated(why))
            }
        }
    }

    /// How strong it is, where two declarations of one module are folded: it holds
    /// (2) over it is not evaluated (1) over it is false (0).
    pub(super) fn rank(of: &Option<Self>) -> u8 {
        match of {
            None => 0,
            Some(Self::Unevaluated(_)) => 1,
            Some(Self::Holds) => 2,
        }
    }
}

/// What one predicate of a `cfg` comes to under the cfgs rustdoc sets for doc tests:
/// `test` is false, `doctest` and `doc` are true, and any other predicate (a feature, a
/// target) cannot be told (none); `not`, `all` and `any` fold the three values (`all`
/// is false when one is, `any` true when one is). The one rule of it, for the docs of a
/// file and for the declarations of its module alike.
pub(super) fn doc_cfg(predicate: &[TokenTree]) -> Option<bool> {
    match predicate {
        [TokenTree::Ident(word)] if word == "test" => Some(false),
        [TokenTree::Ident(word)] if word == "doctest" || word == "doc" => Some(true),
        [TokenTree::Ident(word), TokenTree::Group(list)]
            if list.delimiter() == Delimiter::Parenthesis =>
        {
            let inside: Vec<TokenTree> = list.stream().into_iter().collect();
            let each: Vec<Option<bool>> = predicates(&inside).into_iter().map(doc_cfg).collect();
            if word == "not" {
                match each.as_slice() {
                    [one] => one.map(|value| !value),
                    _ => None,
                }
            } else if word == "all" {
                if each.contains(&Some(false)) {
                    Some(false)
                } else if each.contains(&None) {
                    None
                } else {
                    Some(true)
                }
            } else if word == "any" {
                if each.contains(&Some(true)) {
                    Some(true)
                } else if each.contains(&None) {
                    None
                } else {
                    Some(false)
                }
            } else {
                None
            }
        }
        _ => None,
    }
}

/// What the `cfg`s among `attrs` come to for doc tests ([`doc_cfg`]), all of them:
/// none when one of them is false, not evaluated (the first such, as written) when one
/// cannot be told, else it holds. An attribute that is no `cfg` says nothing.
pub(super) fn cfg_of<'a>(attrs: impl IntoIterator<Item = &'a Group>) -> Option<DocCfg> {
    let mut all = Some(DocCfg::Holds);
    for attr in attrs {
        let tokens: Vec<TokenTree> = attr.stream().into_iter().collect();
        let [TokenTree::Ident(cfg), TokenTree::Group(predicate)] = tokens.as_slice() else {
            continue;
        };
        if cfg != "cfg" || predicate.delimiter() != Delimiter::Parenthesis {
            continue;
        }
        let inside: Vec<TokenTree> = predicate.stream().into_iter().collect();
        let told = match predicates(&inside).as_slice() {
            [one] => doc_cfg(one),
            _ => None,
        };
        let this = match told {
            Some(true) => Some(DocCfg::Holds),
            Some(false) => None,
            None => Some(DocCfg::Unevaluated(said(format!("`#{attr}`")))),
        };
        all = DocCfg::and(all, this);
    }
    all
}

/// A doc test of a file: the item it is of (the path of it in the file, each segment
/// as the source spells it; none for the docs of the file itself), its place among the
/// doc tests of that path, its text, and what the `cfg`s over it in the file come to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct DocFound {
    pub(super) item: Vec<String>,
    pub(super) index: DocIndex,
    pub(super) text: String,
    pub(super) cfg: DocCfg,
}

/// The doc tests of a file, in the order of the file, and why it may hold one it does
/// not name or docs it does not read (none when it is all named).
#[derive(Debug, Default)]
pub(super) struct DocScan {
    pub(super) found: Vec<DocFound>,
    pub(super) unnamed: Makers,
}

/// The doc tests of the file whose items are `top`, by the rules on the page of the
/// space ("Doc tests"): the docs of the file, of each item of a list (the file and
/// each inline module) and of the items of an `impl` and a `trait` are named; the docs
/// rustdoc does not see (under a `cfg` that is false, of a test function) are not
/// counted; what it cannot name (on a field or a variant, in the body of a function, a
/// macro or an `extern` block, under an attribute that is not inert, in an `impl` whose
/// self type it cannot read) and docs it does not read are why the file may hold more.
/// It reads the source text of the spans of the doc attributes, so it is called while
/// the spans of the file are kept. The macros `trusted` are inert, and a call they
/// vouch for writes no docs but those in its tokens.
pub(super) fn scan(top: &Items, trusted: &Trusted) -> DocScan {
    let mut walk = DocWalk {
        found: Vec::new(),
        unnamed: Makers::default(),
        counts: BTreeMap::new(),
        trusted,
    };
    let inner: Vec<&Group> = top.inner.iter().map(|(_, attr)| attr).collect();
    let Some(cfg) = cfg_of(inner.iter().copied()) else {
        return walk.done();
    };
    let scope = Scope::of(top);
    let maker = top.inner_attrs(&scope, trusted).makers().into_iter().next();
    let naming = maker.map(|maker| {
        let why = format!(
            "{} may change its docs, and macros are not expanded{}",
            maker.attribute(),
            maker.note()
        );
        walk.unnamed.add(format!("{why} (in the file)"));
        why
    });
    let file: &[String] = &[];
    walk.node(
        Some(file),
        inner.iter().copied(),
        &cfg,
        naming.as_deref(),
        "the file",
    );
    let around = Around {
        path: &[],
        cfg: &cfg,
        naming: naming.as_deref(),
        scope: &scope,
    };
    walk.list(top, around);
    walk.done()
}

/// What a walk of the docs of one file gathers: the doc tests found, why it may hold
/// more, and how many doc tests each path (its segments unraw) has had so far; and the
/// macros it reads them with.
struct DocWalk<'t> {
    found: Vec<DocFound>,
    unnamed: Makers,
    counts: BTreeMap<Vec<String>, u32>,
    trusted: &'t Trusted,
}

/// What the items of a list are read in: the path of the list (each segment as the
/// source spells it; empty for the file), what the `cfg`s over it come to for doc
/// tests, why its docs are not named (none when they are), and the scope its
/// attributes are read in (that of the module the list is in).
#[derive(Clone, Copy)]
struct Around<'a> {
    path: &'a [String],
    cfg: &'a DocCfg,
    naming: Option<&'a str>,
    scope: &'a Scope,
}

impl<'a> Around<'a> {
    /// The same list, under `cfg` and named as `naming` says: an item of it, or a body
    /// once its inner attributes are read.
    fn with(self, cfg: &'a DocCfg, naming: Option<&'a str>) -> Self {
        Self {
            cfg,
            naming,
            ..self
        }
    }

    /// The body of an `impl` or a `trait`, its items counted under `path`. A body
    /// holds no `use`, so what is in it is read in the scope of the module around it.
    fn body(self, path: &'a [String]) -> Self {
        Self { path, ..self }
    }
}

/// The path `path` and then `name`, as the source spells each.
fn under(path: &[String], name: &str) -> Vec<String> {
    let mut at = path.to_vec();
    at.push(name.to_owned());
    at
}

/// The item at `path`, as a reason writes it.
fn place(path: &[String]) -> String {
    format!("the item `{}`", path.join("::"))
}

impl DocWalk<'_> {
    fn done(self) -> DocScan {
        DocScan {
            found: self.found,
            unnamed: self.unnamed,
        }
    }

    /// The doc tests of the docs among `attrs`, those of the item at `path` (written
    /// `place` in a reason; none when the item has no path the scan reads), under
    /// `cfg`; each counted in its path, named or not, so that the places of the others
    /// of the path do not hang on it, and named unless `naming` says why not.
    fn node<'a>(
        &mut self,
        path: Option<&[String]>,
        attrs: impl IntoIterator<Item = &'a Group>,
        cfg: &DocCfg,
        naming: Option<&str>,
        place: &str,
    ) {
        let fragments = match fragments(attrs) {
            Ok(fragments) => fragments,
            Err(why) => {
                self.unnamed
                    .add(format!("{place} has docs the scan does not read ({why})"));
                return;
            }
        };
        if fragments.is_empty() {
            return;
        }
        for block in blocks(&joined(&fragments)) {
            let index = path.and_then(|path| {
                let key: Vec<String> = path.iter().map(|part| Segment::of(part).0).collect();
                let count = self.counts.entry(key).or_insert(0);
                *count = count.saturating_add(1);
                NonZeroU32::new(*count)
            });
            let why = match (&block, naming) {
                (_, Some(why)) => why,
                (Block::Unnamed(why), None) => *why,
                (Block::Test(_), None) => "",
            };
            match (block, path, index) {
                (Block::Test(text), Some(path), Some(index)) if naming.is_none() => {
                    self.found.push(DocFound {
                        item: path.to_vec(),
                        index: DocIndex(index),
                        text,
                        cfg: cfg.clone(),
                    });
                }
                _ => self.unnamed.add(format!(
                    "{place} holds a doc test the scan does not name ({why})"
                )),
            }
        }
    }

    /// The docs of an item with a body of items (an `impl`, a `trait`) at `path` (none
    /// when the scan reads no path of it), its items in the list `around` says, made
    /// by [`Around::body`]: its docs outside, then those inside its body, one item's,
    /// under the `cfg`s of both and an attribute that is not inert inside as well as
    /// outside.
    fn bodied(
        &mut self,
        item: &Scanned,
        body: Option<&Group>,
        path: Option<&[String]>,
        place: &str,
        around: Around<'_>,
    ) {
        let items = body.map(|body| Items::scan(body.stream()));
        let inner: Vec<&Group> = items
            .iter()
            .flat_map(|items| items.inner.iter().map(|(_, attr)| attr))
            .collect();
        let Some(cfg) = DocCfg::and(Some(around.cfg.clone()), cfg_of(inner.iter().copied())) else {
            return;
        };
        let maker = items
            .as_ref()
            .and_then(|items| {
                items
                    .inner_attrs(around.scope, self.trusted)
                    .makers()
                    .into_iter()
                    .next()
            })
            .map(|maker| {
                let why = format!(
                    "{} may change its docs, and macros are not expanded{}",
                    maker.attribute(),
                    maker.note()
                );
                self.unnamed.add(why.clone());
                why
            });
        let naming = around.naming.map(str::to_owned).or(maker);
        self.node(
            path,
            item.attrs.iter().chain(inner.iter().copied()),
            &cfg,
            naming.as_deref(),
            place,
        );
        if let Some(items) = &items {
            self.list(items, around.with(&cfg, naming.as_deref()));
        }
    }

    /// The doc tests of the items of `items`, the list `around` says.
    fn list(&mut self, items: &Items, around: Around<'_>) {
        let path = around.path;
        for item in &items.items {
            // A `cfg` false for doc tests: rustdoc does not see it, nor what is in it.
            let Some(cfg) = DocCfg::and(Some(around.cfg.clone()), cfg_of(&item.attrs)) else {
                continue;
            };
            // A test function is not compiled outside a test, nor its docs; one whose
            // test attribute stands under a `cfg_attr` not evaluated may be either.
            let cfg = match tested(item) {
                Tested::Is => continue,
                Tested::Not => cfg,
                Tested::Maybe(why) => {
                    match DocCfg::and(Some(cfg), Some(DocCfg::Unevaluated(why))) {
                        Some(cfg) => cfg,
                        None => continue,
                    }
                }
            };
            // A test attribute left on a function that is no test here (under a
            // `cfg_attr`) writes no docs, and `attrs` leaves it out; any other
            // attribute not inert may.
            let maker = item
                .attrs(around.scope, self.trusted)
                .makers()
                .into_iter()
                .next()
                .map(|maker| {
                    let why = format!(
                        "{} may change its docs, and macros are not expanded{}",
                        maker.attribute(),
                        maker.note()
                    );
                    self.unnamed.add(why.clone());
                    why
                });
            let naming = around.naming.map(str::to_owned).or(maker);
            let naming = naming.as_deref();
            match &item.kind {
                Kind::Fn(name) => {
                    let at = under(path, &name.to_string());
                    self.node(Some(&at), &item.attrs, &cfg, naming, &place(&at));
                    self.unnamed_in(
                        items.after_attrs(item),
                        &format!("the body of the function `{}`", at.join("::")),
                    );
                }
                Kind::Mod {
                    name,
                    body: Some(body),
                } => {
                    let inside = Items::scan(body.stream());
                    let inner: Vec<&Group> = inside.inner.iter().map(|(_, attr)| attr).collect();
                    let Some(cfg) = DocCfg::and(Some(cfg), cfg_of(inner.iter().copied())) else {
                        continue;
                    };
                    let at = under(path, &name.to_string());
                    // The module's own scope, for its inner attributes and its items.
                    let own = Scope::of(&inside);
                    let maker = inside
                        .inner_attrs(&own, self.trusted)
                        .makers()
                        .into_iter()
                        .next()
                        .map(|maker| {
                            let why = format!(
                                "{} may change its docs, and macros are not expanded{}",
                                maker.attribute(),
                                maker.note()
                            );
                            self.unnamed.add(why.clone());
                            why
                        });
                    let naming = naming.map(str::to_owned).or(maker);
                    // Its docs outside, then inside: one item's.
                    self.node(
                        Some(&at),
                        item.attrs.iter().chain(inner.iter().copied()),
                        &cfg,
                        naming.as_deref(),
                        &place(&at),
                    );
                    let around = Around {
                        path: &at,
                        cfg: &cfg,
                        naming: naming.as_deref(),
                        scope: &own,
                    };
                    self.list(&inside, around);
                }
                Kind::Mod { name, body: None } => {
                    let at = under(path, &name.to_string());
                    self.node(Some(&at), &item.attrs, &cfg, naming, &place(&at));
                }
                // A call not vouched for may write docs, whatever its kind; one vouched
                // for writes none but those in its tokens, which are read as data.
                // Every kind is named so that one added to `Call` is decided here too.
                Kind::Macro { path, name } => {
                    match Call::of(path, items.after_attrs(item), around.scope, self.trusted) {
                        Call::Include | Call::Macro(_) => self.unnamed.add(format!(
                            "the macro call `{name}!` may write docs, and macros are not expanded"
                        )),
                        Call::Vouched => {
                            let whole: Vec<TokenTree> = items.tokens_of(item).into_iter().collect();
                            self.unnamed_in(&whole, &format!("the macro call `{name}!`"));
                        }
                    }
                }
                Kind::Other => self.other(items, item, around.with(&cfg, naming)),
            }
        }
    }

    /// The doc tests of an item that is no function with a body, no module and no
    /// macro call: by the keyword that starts it, the body of an `impl` or a `trait`
    /// read as [`Around::body`] says. `around` is the list the item is in, with the
    /// item's own `cfg` and naming.
    fn other(&mut self, items: &Items, item: &Scanned, around: Around<'_>) {
        let Around {
            path, cfg, naming, ..
        } = around;
        let t: Vec<TokenTree> = items.tokens_of(item).into_iter().collect();
        let (k, _) = item_keyword(&t, 2 * item.attrs.len());
        let rest = items.after_attrs(item);
        // A function with no body (in a trait).
        let mut f = k;
        while ["async", "const", "unsafe", "safe", "extern"]
            .iter()
            .any(|word| is_word(&t, f, word))
        {
            f += 1;
            if matches!(t.get(f), Some(TokenTree::Literal(_))) {
                f += 1;
            }
        }
        if is_word(&t, f, "fn")
            && let Some(TokenTree::Ident(name)) = t.get(f + 1)
        {
            let at = under(path, &name.to_string());
            self.node(Some(&at), &item.attrs, cfg, naming, &place(&at));
            return;
        }
        if is_word(&t, k, "impl") {
            let body = last_brace(&t);
            match self_type(&t[k + 1..]) {
                Some(name) => {
                    // Spelled as the source spells it (`r#type`), as a name is.
                    let at = under(path, &spelled(&t, k + 1, name));
                    let place = place(&at);
                    self.bodied(item, body, Some(&at), &place, around.body(&at));
                }
                None => {
                    let why = naming
                        .unwrap_or("an `impl` whose self type the scan does not read")
                        .to_owned();
                    // Its items are counted under a path no item has, so that they
                    // change the places of no doc test of an item the scan names.
                    let inside = under(path, "<impl>");
                    self.bodied(
                        item,
                        body,
                        None,
                        "an `impl`",
                        Around {
                            naming: Some(&why),
                            ..around.body(&inside)
                        },
                    );
                }
            }
            return;
        }
        if is_word(&t, k, "macro_rules")
            && punct(&t, k + 1, '!')
            && let Some(TokenTree::Ident(name)) = t.get(k + 2)
        {
            let at = under(path, &name.to_string());
            self.node(Some(&at), &item.attrs, cfg, naming, &place(&at));
            self.unnamed_in(rest, &format!("the body of the macro `{name}!`"));
            return;
        }
        if is_word(&t, k, "extern") && is_word(&t, k + 1, "crate") {
            let named = match (t.get(k + 3), t.get(k + 4)) {
                (Some(TokenTree::Ident(word)), Some(TokenTree::Ident(alias))) if word == "as" => {
                    Some(alias)
                }
                _ => match t.get(k + 2) {
                    Some(TokenTree::Ident(name)) => Some(name),
                    _ => None,
                },
            };
            if let Some(name) = named {
                let at = under(path, &name.to_string());
                self.node(Some(&at), &item.attrs, cfg, naming, &place(&at));
                return;
            }
        }
        if let Some((keyword, name)) = declared_name(&t, k) {
            let at = under(path, &spelled(&t, k + 1, name));
            if keyword == "trait" {
                let place = place(&at);
                self.bodied(item, last_brace(&t), Some(&at), &place, around.body(&at));
            } else {
                self.node(Some(&at), &item.attrs, cfg, naming, &place(&at));
                self.unnamed_in(
                    rest,
                    &format!("a field, a variant or the value of `{}`", at.join("::")),
                );
            }
            return;
        }
        // Any other item (a `use`, an `extern` block): its docs and what is in it are
        // not named.
        let why = naming
            .unwrap_or("an item the scan does not name")
            .to_owned();
        let at = match path.is_empty() {
            true => "an item at the top of the file".to_owned(),
            false => format!("an item in `{}`", path.join("::")),
        };
        self.node(None, &item.attrs, cfg, Some(&why), &at);
        self.unnamed_in(rest, &at);
    }

    /// Notes each run of doc attributes inside `tokens` (at any depth) that holds a doc
    /// test, or docs not read, as what the scan does not name, at `place`.
    fn unnamed_in(&mut self, tokens: &[TokenTree], place: &str) {
        let mut stack: Vec<Vec<TokenTree>> = vec![tokens.to_vec()];
        while let Some(list) = stack.pop() {
            let mut run: Vec<Group> = Vec::new();
            let mut i = 0;
            while i < list.len() {
                if punct(&list, i, '#') {
                    let at = i + 1 + usize::from(punct(&list, i + 1, '!'));
                    if let Some(attr) = bracket(&list, at) {
                        run.push(attr.clone());
                        i = at + 1;
                        continue;
                    }
                }
                self.flag(&run, place);
                run.clear();
                if let TokenTree::Group(group) = &list[i] {
                    stack.push(group.stream().into_iter().collect());
                }
                i += 1;
            }
            self.flag(&run, place);
        }
    }

    /// Notes the run of attributes `run`, when it holds docs not read or a doc test.
    fn flag(&mut self, run: &[Group], place: &str) {
        if run.is_empty() {
            return;
        }
        match fragments(run) {
            Err(why) => self
                .unnamed
                .add(format!("{place} has docs the scan does not read ({why})")),
            Ok(fragments) if !fragments.is_empty() && !blocks(&joined(&fragments)).is_empty() => {
                self.unnamed
                    .add(format!("{place} holds a doc test the scan does not name"));
            }
            Ok(_) => {}
        }
    }
}

/// The name `name` (unraw, as the scan reads it) as the source spells it (`r#type`):
/// the last identifier of that name among the tokens of an item from `from` up to its
/// body; `name` itself when none is.
fn spelled(t: &[TokenTree], from: usize, name: String) -> String {
    t.iter()
        .skip(from)
        .take_while(|token| !matches!(token, TokenTree::Group(group) if group.delimiter() == Delimiter::Brace))
        .filter_map(|token| match token {
            TokenTree::Ident(ident) if Segment::of(&ident.to_string()).0 == name => {
                Some(ident.to_string())
            }
            _ => None,
        })
        .last()
        .unwrap_or(name)
}

/// Whether a function is a test for rustdoc, which builds doc tests with `test` unset.
enum Tested {
    /// A test attribute stands on it, or under a `cfg_attr` that holds: it is not
    /// compiled, nor its docs.
    Is,
    /// None stands on it: an ordinary function.
    Not,
    /// One stands under a `cfg_attr` that cannot be evaluated (which, as written).
    Maybe(NonBlank),
}

/// What the attributes of `item` make it for rustdoc: a function with a test attribute
/// is a test, unless the attribute stands under a `cfg_attr`, whose condition is
/// evaluated as a `cfg` is ([`doc_cfg`]): false, the attribute is not there; true, it
/// is; not evaluated, it may be. Any other item is no test.
fn tested(item: &Scanned) -> Tested {
    if !matches!(item.kind, Kind::Fn(_)) {
        return Tested::Not;
    }
    let mut maybe = None;
    for attr in &item.attrs {
        let tokens: Vec<TokenTree> = attr.stream().into_iter().collect();
        let told = match tokens.as_slice() {
            [TokenTree::Ident(cfg_attr), TokenTree::Group(list)] if cfg_attr == "cfg_attr" => {
                let inside: Vec<TokenTree> = list.stream().into_iter().collect();
                let parts = predicates(&inside);
                let Some((condition, attrs)) = parts.split_first() else {
                    continue;
                };
                let names_test = attrs
                    .iter()
                    .any(|part| is_test_path(&path_at(part)) || matches!(part.first(), Some(TokenTree::Ident(word)) if word == "cfg_attr"));
                if !names_test || !is_test(attr) {
                    continue;
                }
                // A `cfg_attr` inside a `cfg_attr` is not evaluated here.
                let nested = attrs.iter().any(|part| matches!(part.first(), Some(TokenTree::Ident(word)) if word == "cfg_attr"));
                match nested {
                    true => None,
                    false => doc_cfg(condition),
                }
            }
            _ if is_test(attr) => Some(true),
            _ => Some(false),
        };
        match told {
            Some(true) => return Tested::Is,
            Some(false) => {}
            None => {
                maybe.get_or_insert_with(|| said(format!("`#{attr}`")));
            }
        }
    }
    match maybe {
        Some(why) => Tested::Maybe(why),
        None => Tested::Not,
    }
}

/// The last brace group at the top of the tokens of an item: the body of an `impl` or
/// a `trait`.
fn last_brace(t: &[TokenTree]) -> Option<&Group> {
    t.iter().rev().find_map(|token| match token {
        TokenTree::Group(group) if group.delimiter() == Delimiter::Brace => Some(group),
        _ => None,
    })
}

/// One doc attribute, as rustdoc takes it: its text, and whether it is written as a
/// doc comment (`///`, `//!`) or as an attribute (`#[doc = "…"]`).
struct Fragment {
    text: String,
    sugared: bool,
}

/// The docs among `attrs`, in their order; why, when one of them is docs the scan
/// does not read (`#[doc = include_str!(…)]`, a `doc` that is no string literal, one
/// under a `cfg_attr`, a block doc comment). An attribute that is not docs (`doc(…)`,
/// any other) is no fragment.
fn fragments<'a>(attrs: impl IntoIterator<Item = &'a Group>) -> Result<Vec<Fragment>, String> {
    let mut out = Vec::new();
    for attr in attrs {
        let tokens: Vec<TokenTree> = attr.stream().into_iter().collect();
        match tokens.as_slice() {
            [TokenTree::Ident(doc), TokenTree::Punct(eq), rest @ ..]
                if doc == "doc" && eq.as_char() == '=' =>
            {
                // A doc comment's attribute spans the comment; one written as an
                // attribute spans its brackets.
                let written = attr.span().source_text().unwrap_or_default();
                if written.starts_with("/*") {
                    return Err("a block doc comment".to_owned());
                }
                let [TokenTree::Literal(literal)] = rest else {
                    return Err(format!("`#{attr}`, a `doc` that is no string literal"));
                };
                let Some(text) = literal_value(literal) else {
                    return Err(format!(
                        "`#{attr}`, a `doc` that is no string literal it reads"
                    ));
                };
                let sugared = written.starts_with("//");
                // rustc trims a raw one of more than one line (`beautify_doc_string`),
                // which is not read here.
                if !sugared && text.contains('\n') {
                    return Err(format!(
                        "`#{attr}`, a `doc` written as an attribute over more than one line"
                    ));
                }
                out.push(Fragment { text, sugared });
            }
            [TokenTree::Ident(cfg_attr), TokenTree::Group(list)]
                if cfg_attr == "cfg_attr" && doc_under(list) =>
            {
                return Err(format!("`#{attr}`, a `doc` under a `cfg_attr`"));
            }
            _ => {}
        }
    }
    Ok(out)
}

/// Whether the list of a `cfg_attr` holds a `doc = …` among its attributes, at any depth
/// of `cfg_attr`s inside it.
fn doc_under(list: &Group) -> bool {
    let inside: Vec<TokenTree> = list.stream().into_iter().collect();
    predicates(&inside)
        .into_iter()
        .skip(1)
        .any(|part| match part {
            [TokenTree::Ident(doc), TokenTree::Punct(eq), ..] => {
                doc == "doc" && eq.as_char() == '='
            }
            [TokenTree::Ident(cfg_attr), TokenTree::Group(nested)] => {
                cfg_attr == "cfg_attr" && doc_under(nested)
            }
            _ => false,
        })
}

/// The value of a string literal: `"…"` with its escapes read back (`\"`, `\\`, `\n`,
/// `\r`, `\t`, `\0`, `\'`, `\x..`, `\u{..}`, a line end after `\` and the white space
/// after it), or a raw one (`r"…"`, `r#"…"#`) as written; none for any other literal.
/// A doc comment is such a literal (`proc-macro2` escapes its text), and so is a doc
/// attribute written by hand.
fn literal_value(literal: &Literal) -> Option<String> {
    let written = literal.to_string();
    if let Some(rest) = written.strip_prefix('r') {
        let hashes = rest.len() - rest.trim_start_matches('#').len();
        let quoted = rest.get(hashes..rest.len().checked_sub(hashes)?)?;
        return quoted
            .strip_prefix('"')?
            .strip_suffix('"')
            .map(str::to_owned);
    }
    let inside = written.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::with_capacity(inside.len());
    let mut chars = inside.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next()? {
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            '\\' => out.push('\\'),
            '0' => out.push('\0'),
            '\'' => out.push('\''),
            '"' => out.push('"'),
            'x' => {
                let high = chars.next()?.to_digit(16)?;
                let low = chars.next()?.to_digit(16)?;
                let value = high * 16 + low;
                if value > 0x7f {
                    return None;
                }
                out.push(char::from_u32(value)?);
            }
            'u' => {
                if chars.next()? != '{' {
                    return None;
                }
                let mut value: u32 = 0;
                let mut digits = 0;
                loop {
                    match chars.next()? {
                        '}' => break,
                        '_' => {}
                        digit => {
                            value = value.checked_mul(16)?.checked_add(digit.to_digit(16)?)?;
                            digits += 1;
                        }
                    }
                }
                if digits == 0 || digits > 6 {
                    return None;
                }
                out.push(char::from_u32(value)?);
            }
            '\n' | '\r' => {
                while chars
                    .peek()
                    .is_some_and(|next| matches!(next, ' ' | '\t' | '\n' | '\r'))
                {
                    chars.next();
                }
            }
            _ => return None,
        }
    }
    Some(out)
}

/// The docs of one item, its fragments joined as rustdoc joins them: of the lines that
/// are not blank, the least indent (spaces and tabs) is left out of each line; where
/// fragments of both kinds are and one is a doc comment, one written as an attribute
/// counts one more and has one less left out; each line is followed by a line end, and
/// an empty fragment is one line end.
fn joined(fragments: &[Fragment]) -> String {
    let add = usize::from(
        fragments
            .windows(2)
            .any(|two| two[0].sugared != two[1].sugared)
            && fragments.iter().any(|fragment| fragment.sugared),
    );
    let least = fragments
        .iter()
        .filter_map(|fragment| {
            fragment
                .text
                .lines()
                .filter(|line| line.chars().any(|c| !c.is_whitespace()))
                .map(|line| {
                    let white = line.chars().take_while(|c| *c == ' ' || *c == '\t').count();
                    match fragment.sugared {
                        true => white,
                        false => white + add,
                    }
                })
                .min()
        })
        .min()
        .unwrap_or(usize::MAX);
    let mut out = String::new();
    for fragment in fragments {
        if fragment.text.is_empty() {
            out.push('\n');
            continue;
        }
        let indent = match !fragment.sugared && least > 0 {
            true => least - add,
            false => least,
        };
        for line in fragment.text.lines() {
            match line.chars().any(|c| !c.is_whitespace()) {
                true => out.push_str(line.get(indent..).unwrap_or_default()),
                false => out.push_str(line),
            }
            out.push('\n');
        }
    }
    out
}

/// A code block of docs that may be a doc test: one rustdoc runs, with its text; or one
/// the scan does not name, with why.
enum Block {
    Test(String),
    Unnamed(&'static str),
}

/// The code blocks of the Markdown `docs` rustdoc runs as doc tests, in their order,
/// as `find_codes` finds them: each fenced block whose info string makes it Rust
/// ([`lang_of`]) and each indented one. The text of one is its info string, trimmed,
/// then its lines as the reader gives them (the hidden lines `# …` as written), a line
/// end between two and none after the last.
fn blocks(docs: &str) -> Vec<Block> {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_SMART_PUNCTUATION;
    let mut parser = Parser::new_ext(docs, options);
    let mut out = Vec::new();
    while let Some(event) = parser.next() {
        let Event::Start(Tag::CodeBlock(kind)) = event else {
            continue;
        };
        let info = match kind {
            CodeBlockKind::Fenced(info) => info.trim().to_owned(),
            CodeBlockKind::Indented => String::new(),
        };
        let lang = lang_of(&info);
        if lang == Lang::NotRust {
            continue;
        }
        let mut code = String::new();
        while let Some(Event::Text(text)) = parser.next() {
            code.push_str(&text);
        }
        out.push(match lang {
            Lang::Unnamed(why) => Block::Unnamed(why),
            Lang::Rust | Lang::NotRust => {
                let lines: Vec<&str> = code.lines().collect();
                Block::Test(format!("{info}\n{}", lines.join("\n")))
            }
        });
    }
    out
}

/// What the info string of a fenced block makes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lang {
    /// A doc test.
    Rust,
    /// No doc test.
    NotRust,
    /// One whose words the scan does not read as rustdoc does, with why.
    Unnamed(&'static str),
}

/// Whether rustdoc runs a block of the info string `info` (trimmed) as Rust, by
/// `LangString::parse`: word by word (between commas and white space), `should_panic`,
/// `no_run`, `ignore` and `ignore-<target>` are Rust words when no other word came
/// before, `rust` is one, `test_harness`, `compile_fail` and `standalone_crate` are one
/// when no other word came before or one was seen, `edition…` and `rust` with an
/// edition (`rust2021`) are neither, `custom` makes it no Rust, and any other word is
/// another word; Rust when no other word was seen, or a Rust word was. An empty one is
/// Rust. Not read, where rustdoc's answer is not certain: one with `{` (a class, the
/// syntax of attributes); one with a character rustdoc's words do not hold (a quote, a
/// parenthesis, `=`, a character that is not ASCII), or a word that starts with one
/// no word starts with; an error code (`E` and four digits), which rustdoc reads as one
/// on a nightly toolchain alone; and `compile_fail` or `standalone_crate` beside
/// another word.
fn lang_of(info: &str) -> Lang {
    if info.contains('{') {
        return Lang::Unnamed("its info string holds `{`, which the scan does not read");
    }
    let starts = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ':');
    let holds = |c: char| starts(c) || ".!#$%&*+/;<>?@^|~".contains(c);
    if info
        .chars()
        .any(|c| !holds(c) && !matches!(c, ',' | ' ' | '\t'))
    {
        return Lang::Unnamed(
            "its info string holds a character no word of rustdoc's holds, which the scan does not read",
        );
    }
    let words: Vec<&str> = info
        .split([',', ' ', '\t'])
        .filter(|word| !word.is_empty())
        .collect();
    if words.iter().any(|word| !word.starts_with(starts)) {
        return Lang::Unnamed(
            "its info string holds a word that starts with a character no word of rustdoc's starts with, which the scan does not read",
        );
    }
    if words.iter().any(|word| {
        // As rustdoc's nightly reading: four characters after `E` that parse as a number
        // (`E+123` among them).
        word.strip_prefix('E')
            .is_some_and(|code| code.len() == 4 && code.parse::<u32>().is_ok())
    }) {
        return Lang::Unnamed(
            "its info string holds an error code, which rustdoc reads as one on a nightly toolchain alone",
        );
    }
    let mut rust = false;
    let mut other = false;
    let mut custom = false;
    let mut alone = false;
    for word in words {
        match word {
            "should_panic" | "no_run" | "ignore" => rust = !other,
            "rust" => rust = true,
            "custom" => custom = true,
            "test_harness" => rust = !other || rust,
            "compile_fail" | "standalone_crate" => {
                alone = true;
                rust = !other || rust;
            }
            word if word.starts_with("ignore-") => rust = !other,
            word if word.starts_with("edition") => {}
            // `rust` and an edition: rustdoc only says so, and sets nothing.
            word if word.strip_prefix("rust").is_some_and(|edition| {
                matches!(edition, "2015" | "2018" | "2021" | "2024" | "future")
            }) => {}
            _ => other = true,
        }
    }
    if alone && other {
        return Lang::Unnamed(
            "its info string holds `compile_fail` or `standalone_crate` beside another word, which the scan does not read",
        );
    }
    match !custom && (!other || rust) {
        true => Lang::Rust,
        false => Lang::NotRust,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cfg_is_folded_over_three_values() {
        let of = |text: &str| -> Option<bool> {
            let tokens: Vec<TokenTree> = text
                .parse::<proc_macro2::TokenStream>()
                .unwrap()
                .into_iter()
                .collect();
            doc_cfg(&tokens)
        };
        assert_eq!(of("test"), Some(false));
        assert_eq!(of("doctest"), Some(true));
        assert_eq!(of("doc"), Some(true));
        assert_eq!(of("unix"), None);
        assert_eq!(of("feature = \"x\""), None);
        assert_eq!(of("not(test)"), Some(true));
        assert_eq!(of("not(doctest)"), Some(false));
        assert_eq!(of("all(test, unix)"), Some(false));
        assert_eq!(of("all(doc, unix)"), None);
        assert_eq!(of("any(test, feature = \"x\")"), None);
        assert_eq!(of("any(doc, unix)"), Some(true));
        assert_eq!(of("any()"), Some(false));
        assert_eq!(of("all()"), Some(true));
    }

    #[test]
    fn an_info_string_makes_a_block_rust_as_rustdoc_reads_it() {
        for (info, lang) in [
            ("", Lang::Rust),
            ("rust", Lang::Rust),
            ("rust,no_run", Lang::Rust),
            ("ignore", Lang::Rust),
            ("ignore-wasm32", Lang::Rust),
            ("edition2021", Lang::Rust),
            ("rust2021", Lang::Rust),
            ("rustfuture", Lang::Rust),
            ("text,rust2021", Lang::NotRust),
            ("compile_fail", Lang::Rust),
            ("should_panic", Lang::Rust),
            ("text,rust", Lang::Rust),
            ("no_run,text", Lang::Rust),
            ("text", Lang::NotRust),
            ("toml", Lang::NotRust),
            ("custom", Lang::NotRust),
            ("rust,custom", Lang::NotRust),
            ("text,no_run", Lang::NotRust),
        ] {
            assert_eq!(lang_of(info), lang, "{info:?}");
        }
        // Not read where rustdoc's answer is not certain: beside another word, a class,
        // an error code (read so on nightly alone), a character or a start of a word
        // rustdoc's words do not have.
        for info in [
            "compile_fail,text",
            "{.class}",
            "E0277",
            "E0277,compile_fail",
            "E+123",
            "rust,foo=1",
            "rust,日本",
            "rust \"quoted\"",
            "rust (x)",
            ".rust",
        ] {
            assert!(matches!(lang_of(info), Lang::Unnamed(_)), "{info:?}");
        }
    }

    /// The doc attributes of the attributes written `text`, as the scan reads them.
    fn fragments_of(text: &str) -> Result<Vec<Fragment>, String> {
        let tokens: Vec<TokenTree> = text
            .parse::<proc_macro2::TokenStream>()
            .unwrap()
            .into_iter()
            .collect();
        let groups: Vec<Group> = tokens
            .into_iter()
            .filter_map(|token| match token {
                TokenTree::Group(group) if group.delimiter() == Delimiter::Bracket => Some(group),
                _ => None,
            })
            .collect();
        fragments(&groups)
    }

    #[test]
    fn a_doc_under_a_cfg_attr_or_written_over_lines_is_not_read() {
        for text in [
            "#[cfg_attr(unix, doc = \"x\")]",
            "#[cfg_attr(unix, cfg_attr(doc, doc = \"x\"))]",
            "#[doc = \"a\nb\"]",
            "#[doc = \"a\\nb\"]",
        ] {
            assert!(fragments_of(text).is_err(), "{text}");
        }
        // One line written as an attribute, and a `doc(…)`, are read.
        let read =
            fragments_of("#[doc = \"a\"] #[doc(hidden)] #[cfg_attr(unix, allow(x))]").unwrap();
        assert_eq!(read.len(), 1);
        assert!(!read[0].sugared);
    }

    #[test]
    fn a_literal_is_read_back_with_its_escapes() {
        let of = |text: &str| -> Option<String> {
            match text
                .parse::<proc_macro2::TokenStream>()
                .unwrap()
                .into_iter()
                .next()
            {
                Some(TokenTree::Literal(literal)) => literal_value(&literal),
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(
            of(r#""a \"b\" \\ \n\t\u{e9}\x41""#).as_deref(),
            Some("a \"b\" \\ \n\t\u{e9}A")
        );
        assert_eq!(of(r##"r#"raw "x""#"##).as_deref(), Some("raw \"x\""));
        assert_eq!(of("\"a\\\n   b\"").as_deref(), Some("ab"));
        assert_eq!(of("1"), None);
        assert_eq!(of("b\"x\""), None);
    }

    #[test]
    fn fragments_of_both_kinds_are_unindented_as_rustdoc_does() {
        let sugared = |text: &str| Fragment {
            text: text.to_owned(),
            sugared: true,
        };
        let raw = |text: &str| Fragment {
            text: text.to_owned(),
            sugared: false,
        };
        assert_eq!(
            joined(&[sugared(" a"), sugared(""), sugared("     code")]),
            "a\n\n    code\n"
        );
        // A raw one beside a doc comment counts one more, and has one less left out.
        assert_eq!(joined(&[sugared(" a"), raw("b")]), "a\nb\n");
        assert_eq!(joined(&[raw("  a"), raw("b")]), "  a\nb\n");
    }
}
