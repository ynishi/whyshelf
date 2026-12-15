//! One record of every form, and the breaks the tests of reading a record make of it.
//!
//! These are characterization tests: they pin what reading a record does (which problem
//! comes first, which key it names, what the text of an expectation is, whether the
//! problem is of a newer form or broken), whatever way the reader is written. They are
//! not the source of the names of the keys or of the sentences: that is the code of
//! `canon.rs`.
//!
//! Every example holds every key its form can hold, so that any key can be broken.

use crate::domain::canon::Canon;
use crate::domain::error::ValueError;
use crate::domain::shelf::artifact::ComparisonProblem;

use super::{Record, RecordForm, RecordProblem};

pub(super) const AT: i64 = 1_794_284_172_507;
pub(super) const ID: &str = "01a1c3ab-b4ed-73a3-b256-57a0410ebfa4";
pub(super) const SUBJECT: &str = "01a1c332-342c-7260-9bfe-75a7d05fe5aa";
pub(super) const OTHER: &str = "01a1c3ab-b4fc-77b6-af1c-5a1eafee7ce9";
pub(super) const DECLARATION: &str = "01a1c3ab-b574-7f66-a192-6a7e8d9cab10";

/// The hash text of the number `n`: `sha256:` and 64 digits.
pub(super) fn hash(n: u64) -> String {
    format!("sha256:{n:064x}")
}

pub(super) fn s(text: &str) -> Canon {
    Canon::str(text)
}

pub(super) fn int(n: i64) -> Canon {
    Canon::Int(n)
}

/// A value no key of a record takes as its own: neither a text, nor a number, a list, a
/// map or null.
pub(super) fn flag() -> Canon {
    Canon::Bool(true)
}

pub(super) fn map<const N: usize>(entries: [(&str, Canon); N]) -> Canon {
    Canon::map(entries)
}

pub(super) fn list<const N: usize>(items: [Canon; N]) -> Canon {
    Canon::list(items)
}

/// The canonical form `canon` with the value at `path` replaced by `value` (or put
/// there, when the key is not): a number in a path is the place of an item of a list.
pub(super) fn set(canon: &Canon, path: &[&str], value: Canon) -> Canon {
    let mut out = canon.clone();
    let (last, parent) = path.split_last().expect("a path has a last segment");
    match at_mut(&mut out, parent) {
        Canon::Map(map) => {
            map.insert((*last).to_owned(), value);
        }
        Canon::List(items) => {
            let at: usize = last.parse().expect("a number is the place of an item");
            items[at] = value;
        }
        other => panic!("{other:?} holds no `{last}`"),
    }
    out
}

/// The canonical form `canon` without the key at `path`.
pub(super) fn remove(canon: &Canon, path: &[&str]) -> Canon {
    let mut out = canon.clone();
    let (last, parent) = path.split_last().expect("a path has a last segment");
    match at_mut(&mut out, parent) {
        Canon::Map(map) => {
            if map.remove(*last).is_none() {
                panic!("there is no `{last}` to remove");
            }
        }
        other => panic!("{other:?} holds no key `{last}`"),
    }
    out
}

/// The value at `path` of `canon`.
pub(super) fn get<'a>(canon: &'a Canon, path: &[&str]) -> &'a Canon {
    let mut here = canon;
    for segment in path {
        here = match here {
            Canon::Map(map) => map.get(*segment).expect("the key is there"),
            Canon::List(items) => &items[segment.parse::<usize>().expect("a place")],
            other => panic!("{other:?} holds no `{segment}`"),
        };
    }
    here
}

fn at_mut<'a>(canon: &'a mut Canon, path: &[&str]) -> &'a mut Canon {
    let mut here = canon;
    for segment in path {
        here = match here {
            Canon::Map(map) => map.get_mut(*segment).expect("the key is there"),
            Canon::List(items) => &mut items[segment.parse::<usize>().expect("a place")],
            other => panic!("{other:?} holds no `{segment}`"),
        };
    }
    here
}

/// What reading `canon` as a record tells, which must be a problem.
pub(super) fn problem_of(canon: &Canon) -> RecordForm {
    match Record::from_canon(canon) {
        Ok(record) => panic!("a problem was expected, and this was read: {record:?}"),
        Err(form) => form,
    }
}

pub(super) fn broken(problem: RecordProblem) -> RecordForm {
    RecordForm::Broken(problem)
}

pub(super) fn newer(problem: RecordProblem) -> RecordForm {
    RecordForm::Newer(problem)
}

pub(super) fn missing(key: &str) -> RecordProblem {
    RecordProblem::MissingKey {
        key: key.to_owned(),
    }
}

pub(super) fn unknown_key(key: &str) -> RecordProblem {
    RecordProblem::UnknownKey {
        key: key.to_owned(),
    }
}

pub(super) fn wrong(key: &str, expected: &'static str) -> RecordProblem {
    RecordProblem::WrongType {
        key: key.to_owned(),
        expected,
    }
}

pub(super) fn bad_value(key: &str, source: ValueError) -> RecordProblem {
    RecordProblem::BadValue {
        key: key.to_owned(),
        source,
    }
}

pub(super) fn bad_comparison(problem: ComparisonProblem) -> RecordProblem {
    RecordProblem::BadComparison(problem)
}

// ---- the parts the forms hold ------------------------------------------------------

/// A pin of the frame of an approval: of a document by a prefixed key, with an address.
pub(super) fn frame_pin() -> Canon {
    map([
        ("link", s("base")),
        ("target", s(OTHER)),
        (
            "key",
            map([
                ("book", s("finding")),
                (
                    "form",
                    map([
                        ("kind", s("prefixed")),
                        ("prefix", s("FR")),
                        ("tail", map([("kind", s("number")), ("value", s("2"))])),
                    ]),
                ),
            ]),
        ),
        ("hash", s(&hash(3))),
        ("address", s("blob")),
    ])
}

/// A pin of an approval of an artifact that is there, in a space, with every key.
pub(super) fn artifact_pin() -> Canon {
    map([
        ("link", s("tests")),
        ("state", s("present")),
        ("hash", s(&hash(4))),
        ("space", s("file")),
        ("name", s("tests/a.rs")),
        ("address", s("blob")),
        (
            "compare",
            map([("kind", s("lines")), ("ignore", list([s("#"), s("//")]))]),
        ),
        (
            "interpretation",
            map([("space", int(2)), ("comparison", int(1))]),
        ),
    ])
}

/// A pin of an approval of an artifact that was not there.
pub(super) fn absent_pin() -> Canon {
    map([
        ("link", s("tests")),
        ("state", s("absent")),
        ("hash", Canon::Null),
        ("space", s("file")),
        ("name", s("tests/b.rs")),
    ])
}

/// A pin of an artifact written the way a record was written before spaces: by `path`.
pub(super) fn path_pin() -> Canon {
    map([
        ("link", s("tests")),
        ("state", s("present")),
        ("hash", s(&hash(4))),
        ("path", s("tests/a.rs")),
    ])
}

/// An entry of a record of hashes that says the pin is the one pinned.
pub(super) fn pinned_entry() -> Canon {
    map([
        ("link", s("tests")),
        ("space", s("file")),
        ("name", s("tests/a.rs")),
        ("as", s("pinned")),
    ])
}

/// An entry of a record of hashes that gives the hash now, with its address.
pub(super) fn now_entry() -> Canon {
    map([
        ("link", s("tests")),
        ("space", s("file")),
        ("name", s("tests/b.rs")),
        ("as", s("now")),
        ("hash", s(&hash(5))),
        ("address", s("blob")),
    ])
}

// ---- the forms ---------------------------------------------------------------------

/// The keys every record has beside its own.
fn head(id: &str, kind: &str) -> Vec<(&'static str, Canon)> {
    vec![
        ("v", int(1)),
        ("kind", s(kind)),
        ("id", s(id)),
        ("actor", s("Alice")),
        ("ran_by", s("bot")),
        ("at", int(AT)),
        ("reason", s("a reason")),
    ]
}

fn record(head: Vec<(&'static str, Canon)>, own: Vec<(&'static str, Canon)>) -> Canon {
    Canon::map(head.into_iter().chain(own))
}

fn approve() -> Canon {
    record(
        head(ID, "decision"),
        vec![
            ("verb", s("approve")),
            ("subject", s(SUBJECT)),
            ("seen", s(&hash(2))),
            ("interpretation", int(2)),
            ("frame", list([frame_pin()])),
            ("expires", int(AT + 1000)),
            ("artifacts", list([artifact_pin()])),
            ("seen_address", s("blob")),
            ("revision", s("rev")),
            ("book", s("finding")),
            ("amendment", s(DECLARATION)),
        ],
    )
}

/// A denial: made within no amendment, so it names none.
fn deny() -> Canon {
    record(
        head(ID, "decision"),
        vec![
            ("verb", s("deny")),
            ("subject", s(SUBJECT)),
            ("seen", s(&hash(2))),
            ("book", s("finding")),
        ],
    )
}

fn deprecate() -> Canon {
    record(
        head(ID, "decision"),
        vec![
            ("verb", s("deprecate")),
            ("subject", s(SUBJECT)),
            ("seen", s(&hash(2))),
            ("book", s("finding")),
            ("amendment", s(DECLARATION)),
        ],
    )
}

fn retire() -> Canon {
    record(
        head(ID, "decision"),
        vec![
            ("verb", s("retire")),
            ("subject", s(SUBJECT)),
            ("seen", map([("state", s("at")), ("hash", s(&hash(2)))])),
            ("book", s("finding")),
            ("amendment", s(DECLARATION)),
        ],
    )
}

/// A declaration of an amendment of two documents, in the order they are written in.
fn amendment() -> Canon {
    record(
        head(ID, "amendment"),
        vec![("docs", list([s(SUBJECT), s(OTHER)]))],
    )
}

fn revocation() -> Canon {
    record(head(ID, "revocation"), vec![("targets", list([s(OTHER)]))])
}

fn same_meaning_doc() -> Canon {
    record(
        head(ID, "same_meaning"),
        vec![
            ("subject", map([("kind", s("doc")), ("id", s(SUBJECT))])),
            ("from", list([s(&hash(3))])),
            ("to", s(&hash(2))),
            ("book", s("finding")),
        ],
    )
}

fn same_meaning_artifact() -> Canon {
    record(
        head(ID, "same_meaning"),
        vec![
            (
                "subject",
                map([
                    ("kind", s("artifact")),
                    ("space", s("file")),
                    ("name", s("src/a.rs")),
                ]),
            ),
            ("from", list([s(&hash(3))])),
            ("to", s(&hash(2))),
        ],
    )
}

fn moved() -> Canon {
    record(
        head(ID, "moved"),
        vec![
            ("space", s("file")),
            ("from", s("src/old.rs")),
            ("to", s("src/new.rs")),
        ],
    )
}

fn exempt_doc() -> Canon {
    record(
        head(ID, "exempt"),
        vec![
            ("subject", s(SUBJECT)),
            ("book", s("finding")),
            ("link", s("grounds")),
        ],
    )
}

fn exempt_artifact() -> Canon {
    record(
        head(ID, "exempt"),
        vec![
            (
                "subject",
                map([("space", s("file")), ("name", s("src/a.rs"))]),
            ),
            ("book", s("spec")),
            ("link", s("code")),
        ],
    )
}

fn reinterpreted() -> Canon {
    record(
        head(ID, "reinterpreted"),
        vec![
            ("approval", s(OTHER)),
            (
                "pins",
                list([
                    map([("kind", s("own")), ("from", int(1)), ("to", int(2))]),
                    map([
                        ("kind", s("upstream")),
                        ("link", s("base")),
                        ("target", s(SUBJECT)),
                        ("from", int(1)),
                        ("to", int(2)),
                    ]),
                    map([
                        ("kind", s("artifact")),
                        ("link", s("tests")),
                        ("space", s("file")),
                        ("name", s("tests/a.rs")),
                        ("from", map([("space", int(1)), ("comparison", int(1))])),
                        ("to", map([("space", int(2)), ("comparison", int(1))])),
                    ]),
                ]),
            ),
        ],
    )
}

fn reinterpreted_hashes() -> Canon {
    record(
        head(ID, "reinterpreted_hashes"),
        vec![
            ("declaration", s(DECLARATION)),
            ("approval", s(OTHER)),
            ("pins", list([pinned_entry(), now_entry()])),
        ],
    )
}

/// The record of the form `name` (one of [`forms`]).
pub(super) fn valid(name: &str) -> Canon {
    forms()
        .into_iter()
        .find(|form| form.name == name)
        .unwrap_or_else(|| panic!("no form `{name}`"))
        .valid
}

// ---- the breaks, in the order the reader reads ---------------------------------------

/// One value of one place of a record replaced, and what reading it tells.
pub(super) struct Step {
    pub(super) path: &'static [&'static str],
    pub(super) to: Canon,
    pub(super) expect: RecordForm,
}

impl Step {
    /// The record with this step applied.
    pub(super) fn apply(&self, canon: &Canon) -> Canon {
        set(canon, self.path, self.to.clone())
    }

    /// Where it is, as a text.
    pub(super) fn place(&self) -> String {
        self.path.join(".")
    }
}

/// The place `path` given a value no key takes, and the `WrongType` of `key` it makes.
fn typed(path: &'static [&'static str], key: &str, expected: &'static str) -> Step {
    Step {
        path,
        to: flag(),
        expect: broken(wrong(key, expected)),
    }
}

/// The place `path` given `to`, and what it makes.
fn valued(path: &'static [&'static str], to: Canon, expect: RecordForm) -> Step {
    Step { path, to, expect }
}

/// `v` and `kind`: read first, whatever the form.
fn first_steps() -> Vec<Step> {
    vec![
        typed(&["v"], "v", "a whole number"),
        typed(&["kind"], "kind", "a text"),
    ]
}

/// The keys every record has beside its own, in the order they are read: `reason` is
/// told as the form tells it.
fn common_steps(reason: &'static str) -> Vec<Step> {
    vec![
        typed(&["id"], "id", "a text"),
        typed(&["actor"], "actor", "a text"),
        typed(&["ran_by"], "ran_by", "a text"),
        typed(&["at"], "at", "a whole number"),
        typed(&["reason"], "reason", reason),
    ]
}

/// The steps of a pin of an approval's frame, at `frame.0`.
fn frame_pin_steps() -> Vec<Step> {
    vec![
        typed(&["frame", "0"], "frame", "a list of maps"),
        typed(&["frame", "0", "link"], "link", "a text"),
        typed(&["frame", "0", "target"], "target", "a text"),
        typed(&["frame", "0", "key"], "key", "a map"),
        typed(&["frame", "0", "key", "book"], "book", "a text"),
        typed(&["frame", "0", "key", "form"], "form", "a map"),
        typed(&["frame", "0", "key", "form", "kind"], "kind", "a text"),
        typed(&["frame", "0", "key", "form", "prefix"], "prefix", "a text"),
        typed(&["frame", "0", "key", "form", "tail"], "tail", "a map"),
        typed(
            &["frame", "0", "key", "form", "tail", "value"],
            "value",
            "a text",
        ),
        typed(
            &["frame", "0", "key", "form", "tail", "kind"],
            "kind",
            "a text",
        ),
        typed(&["frame", "0", "hash"], "hash", "a text"),
        typed(&["frame", "0", "address"], "address", "a text"),
    ]
}

/// The steps of a pin of an approval of an artifact, at `artifacts.0`.
fn artifact_pin_steps() -> Vec<Step> {
    vec![
        typed(&["artifacts", "0"], "artifacts", "a list of maps"),
        typed(&["artifacts", "0", "space"], "space", "a text"),
        typed(&["artifacts", "0", "name"], "name", "a text"),
        typed(&["artifacts", "0", "compare"], "compare", "a map"),
        typed(&["artifacts", "0", "compare", "ignore"], "ignore", "a list"),
        typed(
            &["artifacts", "0", "compare", "ignore", "0"],
            "ignore",
            "a list of texts",
        ),
        valued(
            &["artifacts", "0", "compare", "ignore"],
            list([s("//"), s("#")]),
            broken(wrong("ignore", "a sorted list of texts, each once")),
        ),
        typed(&["artifacts", "0", "compare", "kind"], "kind", "a text"),
        valued(
            &["artifacts", "0", "compare", "kind"],
            s("bogus"),
            newer(bad_comparison(ComparisonProblem::UnknownKind {
                found: "bogus".to_owned(),
            })),
        ),
        typed(
            &["artifacts", "0", "interpretation"],
            "interpretation",
            "a map of a space and a comparison",
        ),
        typed(
            &["artifacts", "0", "interpretation", "space"],
            "space",
            "a whole number",
        ),
        typed(
            &["artifacts", "0", "interpretation", "comparison"],
            "comparison",
            "a whole number",
        ),
        typed(&["artifacts", "0", "link"], "link", "a text"),
        typed(&["artifacts", "0", "state"], "state", "a text"),
        typed(&["artifacts", "0", "address"], "address", "a text"),
        typed(&["artifacts", "0", "hash"], "hash", "a text"),
    ]
}

fn approve_steps() -> Vec<Step> {
    let mut steps = first_steps();
    steps.push(typed(&["verb"], "verb", "a text"));
    steps.push(valued(
        &["verb"],
        s("bogus"),
        newer(RecordProblem::UnknownVerb {
            found: "bogus".to_owned(),
        }),
    ));
    steps.extend(common_steps("a text or null"));
    steps.push(typed(&["subject"], "subject", "a text"));
    steps.push(typed(&["amendment"], "amendment", "a text"));
    steps.push(typed(&["frame"], "frame", "a list"));
    steps.extend(frame_pin_steps());
    steps.push(typed(&["expires"], "expires", "a whole number or null"));
    steps.push(typed(&["artifacts"], "artifacts", "a list"));
    steps.extend(artifact_pin_steps());
    steps.extend([
        typed(&["seen"], "seen", "a text"),
        typed(&["interpretation"], "interpretation", "a whole number"),
        typed(&["seen_address"], "seen_address", "a text"),
        typed(&["revision"], "revision", "a text"),
        typed(&["book"], "book", "a text"),
    ]);
    steps
}

fn deny_steps() -> Vec<Step> {
    let mut steps = first_steps();
    steps.push(typed(&["verb"], "verb", "a text"));
    steps.extend(common_steps("a text or null"));
    steps.extend([
        typed(&["subject"], "subject", "a text"),
        typed(&["seen"], "seen", "a text"),
        typed(&["book"], "book", "a text"),
    ]);
    steps
}

fn deprecate_steps() -> Vec<Step> {
    let mut steps = first_steps();
    steps.push(typed(&["verb"], "verb", "a text"));
    steps.extend(common_steps("a text or null"));
    steps.extend([
        typed(&["subject"], "subject", "a text"),
        typed(&["amendment"], "amendment", "a text"),
        typed(&["seen"], "seen", "a text"),
        typed(&["book"], "book", "a text"),
    ]);
    steps
}

fn retire_steps() -> Vec<Step> {
    let mut steps = first_steps();
    steps.push(typed(&["verb"], "verb", "a text"));
    steps.extend(common_steps("a text or null"));
    steps.extend([
        typed(&["subject"], "subject", "a text"),
        typed(&["amendment"], "amendment", "a text"),
        typed(&["seen"], "seen", "a map"),
        typed(&["seen", "state"], "state", "a text"),
        typed(&["seen", "hash"], "hash", "a text"),
        typed(&["book"], "book", "a text"),
    ]);
    steps
}

fn revocation_steps() -> Vec<Step> {
    let mut steps = first_steps();
    steps.extend(common_steps("a text"));
    steps.extend([
        typed(&["targets"], "targets", "a list"),
        typed(&["targets", "0"], "targets", "a list of texts"),
    ]);
    steps
}

fn same_meaning_doc_steps() -> Vec<Step> {
    let mut steps = first_steps();
    // The book is read before the keys every record has.
    steps.push(typed(&["book"], "book", "a text"));
    steps.extend(common_steps("a text"));
    steps.extend([
        typed(&["subject"], "subject", "a map"),
        typed(&["subject", "kind"], "kind", "a text"),
        typed(&["subject", "id"], "id", "a text"),
        typed(&["from"], "from", "a list"),
        typed(&["from", "0"], "from", "a list of texts"),
        typed(&["to"], "to", "a text"),
    ]);
    steps
}

fn same_meaning_artifact_steps() -> Vec<Step> {
    let mut steps = first_steps();
    steps.extend(common_steps("a text"));
    steps.extend([
        typed(&["subject"], "subject", "a map"),
        typed(&["subject", "kind"], "kind", "a text"),
        typed(&["subject", "space"], "space", "a text"),
        typed(&["subject", "name"], "name", "a text"),
        typed(&["from"], "from", "a list"),
        typed(&["from", "0"], "from", "a list of texts"),
        typed(&["to"], "to", "a text"),
    ]);
    steps
}

fn moved_steps() -> Vec<Step> {
    let mut steps = first_steps();
    steps.extend(common_steps("a text"));
    steps.extend([
        typed(&["space"], "space", "a text"),
        typed(&["from"], "from", "a text"),
        typed(&["to"], "to", "a text"),
    ]);
    steps
}

fn exempt_doc_steps() -> Vec<Step> {
    let mut steps = first_steps();
    steps.extend(common_steps("a text"));
    steps.extend([
        typed(&["book"], "book", "a text"),
        typed(&["link"], "link", "a text"),
        typed(&["subject"], "subject", "a text or a map"),
    ]);
    steps
}

fn exempt_artifact_steps() -> Vec<Step> {
    let mut steps = first_steps();
    steps.extend(common_steps("a text"));
    steps.extend([
        typed(&["book"], "book", "a text"),
        typed(&["link"], "link", "a text"),
        typed(&["subject"], "subject", "a text or a map"),
        typed(&["subject", "space"], "space", "a text"),
        typed(&["subject", "name"], "name", "a text"),
    ]);
    steps
}

fn reinterpreted_steps() -> Vec<Step> {
    let mut steps = first_steps();
    steps.extend(common_steps("a text"));
    steps.extend([
        typed(&["approval"], "approval", "a text"),
        typed(&["pins"], "pins", "a list"),
        typed(&["pins", "0"], "pins", "a list of maps"),
        typed(&["pins", "0", "kind"], "kind", "a text"),
        typed(&["pins", "0", "from"], "from", "a whole number"),
        typed(&["pins", "0", "to"], "to", "a whole number"),
        typed(&["pins", "1"], "pins", "a list of maps"),
        typed(&["pins", "1", "kind"], "kind", "a text"),
        typed(&["pins", "1", "link"], "link", "a text"),
        typed(&["pins", "1", "target"], "target", "a text"),
        typed(&["pins", "1", "from"], "from", "a whole number"),
        typed(&["pins", "1", "to"], "to", "a whole number"),
        typed(&["pins", "2"], "pins", "a list of maps"),
        typed(&["pins", "2", "kind"], "kind", "a text"),
        typed(&["pins", "2", "space"], "space", "a text"),
        typed(&["pins", "2", "name"], "name", "a text"),
        typed(&["pins", "2", "link"], "link", "a text"),
        typed(
            &["pins", "2", "from"],
            "from",
            "a map of a space and a comparison",
        ),
        typed(&["pins", "2", "from", "space"], "space", "a whole number"),
        typed(
            &["pins", "2", "from", "comparison"],
            "comparison",
            "a whole number",
        ),
        typed(
            &["pins", "2", "to"],
            "to",
            "a map of a space and a comparison",
        ),
        typed(&["pins", "2", "to", "space"], "space", "a whole number"),
        typed(
            &["pins", "2", "to", "comparison"],
            "comparison",
            "a whole number",
        ),
    ]);
    steps
}

fn reinterpreted_hashes_steps() -> Vec<Step> {
    let mut steps = first_steps();
    steps.extend(common_steps("a text"));
    steps.extend([
        typed(&["declaration"], "declaration", "a text"),
        typed(&["approval"], "approval", "a text"),
        typed(&["pins"], "pins", "a list"),
        typed(&["pins", "0"], "pins", "a list of maps"),
        typed(&["pins", "0", "space"], "space", "a text"),
        typed(&["pins", "0", "name"], "name", "a text"),
        typed(&["pins", "0", "link"], "link", "a text"),
        typed(&["pins", "0", "as"], "as", "a text"),
        typed(&["pins", "1"], "pins", "a list of maps"),
        typed(&["pins", "1", "space"], "space", "a text"),
        typed(&["pins", "1", "name"], "name", "a text"),
        typed(&["pins", "1", "link"], "link", "a text"),
        typed(&["pins", "1", "as"], "as", "a text"),
        typed(&["pins", "1", "hash"], "hash", "a text"),
        typed(&["pins", "1", "address"], "address", "a text"),
    ]);
    steps
}

fn amendment_steps() -> Vec<Step> {
    let mut steps = first_steps();
    steps.extend(common_steps("a text"));
    steps.extend([
        typed(&["docs"], "docs", "a list"),
        typed(&["docs", "0"], "docs", "a list of texts"),
    ]);
    steps
}

// ---- the table of the forms ------------------------------------------------------------

/// One form of record: an example with every key, the steps that break it in the order
/// they are read, the keys that are missing in the order the reader tells them, and the
/// keys it may leave out.
pub(super) struct Form {
    pub(super) name: &'static str,
    pub(super) valid: Canon,
    pub(super) steps: Vec<Step>,
    /// The order in which the reader tells the keys that are not there.
    pub(super) required: &'static [&'static str],
    /// The keys the form may leave out.
    pub(super) optional: &'static [&'static str],
}

/// A key a form of record does not hold, whatever it is: no form has it.
pub(super) const NOBODYS_KEY: &str = "mood";

/// Keys some form of record holds, to be given to a form that does not hold them. (Not
/// `book`: a declaration of the same meaning may name one, whatever it is about. Not
/// `amendment`: a denial is read by the form of a deprecation, which holds it, and
/// refuses it as a key it does not allow.)
pub(super) const FOREIGN_KEYS: &[&str] = &[
    "targets",
    "docs",
    "frame",
    "pins",
    "approval",
    "space",
    "link",
    "seen",
    "interpretation",
    "subject",
];

pub(super) fn forms() -> Vec<Form> {
    vec![
        Form {
            name: "approve",
            valid: approve(),
            steps: approve_steps(),
            required: &[
                "v", "kind", "verb", "id", "subject", "actor", "at", "reason", "seen", "frame",
                "expires",
            ],
            optional: &[
                "ran_by",
                "interpretation",
                "artifacts",
                "seen_address",
                "revision",
                "book",
                "amendment",
            ],
        },
        Form {
            name: "deny",
            valid: deny(),
            steps: deny_steps(),
            required: &[
                "v", "kind", "verb", "id", "subject", "actor", "at", "reason", "seen",
            ],
            optional: &["ran_by", "book"],
        },
        Form {
            name: "deprecate",
            valid: deprecate(),
            steps: deprecate_steps(),
            required: &[
                "v", "kind", "verb", "id", "subject", "actor", "at", "reason", "seen",
            ],
            optional: &["ran_by", "book", "amendment"],
        },
        Form {
            name: "retire",
            valid: retire(),
            steps: retire_steps(),
            required: &[
                "v", "kind", "verb", "id", "subject", "actor", "at", "reason", "seen",
            ],
            optional: &["ran_by", "book", "amendment"],
        },
        Form {
            name: "revocation",
            valid: revocation(),
            steps: revocation_steps(),
            required: &["v", "kind", "id", "targets", "actor", "at", "reason"],
            optional: &["ran_by"],
        },
        Form {
            name: "same_meaning_doc",
            valid: same_meaning_doc(),
            steps: same_meaning_doc_steps(),
            required: &[
                "v", "kind", "id", "subject", "from", "to", "actor", "at", "reason",
            ],
            optional: &["ran_by", "book"],
        },
        Form {
            name: "same_meaning_artifact",
            valid: same_meaning_artifact(),
            steps: same_meaning_artifact_steps(),
            required: &[
                "v", "kind", "id", "subject", "from", "to", "actor", "at", "reason",
            ],
            optional: &["ran_by"],
        },
        Form {
            name: "moved",
            valid: moved(),
            steps: moved_steps(),
            required: &[
                "v", "kind", "id", "space", "from", "to", "actor", "at", "reason",
            ],
            optional: &["ran_by"],
        },
        Form {
            name: "exempt_doc",
            valid: exempt_doc(),
            steps: exempt_doc_steps(),
            required: &[
                "v", "kind", "id", "subject", "book", "link", "actor", "at", "reason",
            ],
            optional: &["ran_by"],
        },
        Form {
            name: "exempt_artifact",
            valid: exempt_artifact(),
            steps: exempt_artifact_steps(),
            required: &[
                "v", "kind", "id", "subject", "book", "link", "actor", "at", "reason",
            ],
            optional: &["ran_by"],
        },
        Form {
            name: "reinterpreted",
            valid: reinterpreted(),
            steps: reinterpreted_steps(),
            required: &[
                "v", "kind", "id", "approval", "pins", "actor", "at", "reason",
            ],
            optional: &["ran_by"],
        },
        Form {
            name: "reinterpreted_hashes",
            valid: reinterpreted_hashes(),
            steps: reinterpreted_hashes_steps(),
            required: &[
                "v",
                "kind",
                "id",
                "declaration",
                "approval",
                "pins",
                "actor",
                "at",
                "reason",
            ],
            optional: &["ran_by"],
        },
        Form {
            name: "amendment",
            valid: amendment(),
            steps: amendment_steps(),
            required: &["v", "kind", "id", "docs", "actor", "at", "reason"],
            optional: &["ran_by"],
        },
    ]
}

/// A map inside a record, with the keys it must have (in the order the reader tells
/// them missing) and the keys it may leave out.
pub(super) struct MapKeys {
    pub(super) form: &'static str,
    pub(super) path: &'static [&'static str],
    pub(super) required: &'static [&'static str],
    pub(super) optional: &'static [&'static str],
}

pub(super) fn nested() -> Vec<MapKeys> {
    vec![
        MapKeys {
            form: "approve",
            path: &["frame", "0"],
            required: &["link", "target", "key", "hash"],
            optional: &["address"],
        },
        MapKeys {
            form: "approve",
            path: &["frame", "0", "key"],
            required: &["book", "form"],
            optional: &[],
        },
        MapKeys {
            form: "approve",
            path: &["frame", "0", "key", "form"],
            required: &["kind", "prefix", "tail"],
            optional: &[],
        },
        MapKeys {
            form: "approve",
            path: &["frame", "0", "key", "form", "tail"],
            required: &["kind", "value"],
            optional: &[],
        },
        MapKeys {
            form: "approve",
            path: &["artifacts", "0"],
            required: &["link", "state", "hash", "space", "name"],
            optional: &["address", "compare", "interpretation"],
        },
        MapKeys {
            form: "approve",
            path: &["artifacts", "0", "compare"],
            required: &["kind", "ignore"],
            optional: &[],
        },
        MapKeys {
            form: "approve",
            path: &["artifacts", "0", "interpretation"],
            required: &["space", "comparison"],
            optional: &[],
        },
        MapKeys {
            form: "retire",
            path: &["seen"],
            required: &["state", "hash"],
            optional: &[],
        },
        MapKeys {
            form: "same_meaning_doc",
            path: &["subject"],
            required: &["kind", "id"],
            optional: &[],
        },
        MapKeys {
            form: "same_meaning_artifact",
            path: &["subject"],
            required: &["kind", "space", "name"],
            optional: &[],
        },
        MapKeys {
            form: "exempt_artifact",
            path: &["subject"],
            required: &["space", "name"],
            optional: &[],
        },
        MapKeys {
            form: "reinterpreted",
            path: &["pins", "0"],
            required: &["kind", "from", "to"],
            optional: &[],
        },
        MapKeys {
            form: "reinterpreted",
            path: &["pins", "1"],
            required: &["kind", "link", "target", "from", "to"],
            optional: &[],
        },
        MapKeys {
            form: "reinterpreted",
            path: &["pins", "2"],
            required: &["kind", "link", "from", "to", "space", "name"],
            optional: &[],
        },
        MapKeys {
            form: "reinterpreted",
            path: &["pins", "2", "from"],
            required: &["space", "comparison"],
            optional: &[],
        },
        MapKeys {
            form: "reinterpreted",
            path: &["pins", "2", "to"],
            required: &["space", "comparison"],
            optional: &[],
        },
        MapKeys {
            form: "reinterpreted_hashes",
            path: &["pins", "0"],
            required: &["link", "as", "space", "name"],
            optional: &[],
        },
        MapKeys {
            form: "reinterpreted_hashes",
            path: &["pins", "1"],
            required: &["link", "as", "space", "name", "hash"],
            optional: &["address"],
        },
    ]
}
