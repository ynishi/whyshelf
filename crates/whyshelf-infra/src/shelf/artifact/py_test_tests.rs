//! Tests of the adapter of the space `py-test`: the contract of an adapter, its preset
//! and what it extracts, and what a name comes to over files.

use std::path::Path;

use sha2::{Digest, Sha256};
use whyshelf_core::domain::nonempty::NonEmptySet;
use whyshelf_core::domain::shelf::artifact::{ArtifactState, NamePrefix, Untold};

use super::super::Adapter;
use super::super::conformance;
use super::super::file::ScanLimits;
use super::*;

fn n(text: &str) -> ArtifactName {
    ArtifactName::new(text).unwrap()
}

/// The bound of bytes of the files of the conformance test.
const MAX_TEST_FILE: u64 = 512;

/// The tests of the conformance test: one, one in a class, and twins.
const TESTS: &str = "import pytest\n\n\ndef test_one():\n    assert 1 == 1\n\n\nclass TestGroup:\n    def test_inner(self):\n        pass\n\n\ndef test_twin():\n    pass\n\n\ndef test_twin():\n    pass\n";

fn select(include: &[&str]) -> Selection {
    Selection::new(include.iter().map(|s| (*s).to_owned()).collect(), vec![]).unwrap()
}

/// The hook of the conformance test: the tests above, a file that cannot be read, one
/// past the bound, one that nests one past the depth, and a link out of the root.
struct Tests;

impl conformance::Hook for Tests {
    fn space(&self) -> &'static str {
        PY_TEST_SPACE
    }

    fn source(&self) -> &'static str {
        include_str!("py_test.rs")
    }

    fn bounds(&self) -> Vec<&'static str> {
        vec!["a file"]
    }

    fn unread(&self) -> conformance::Unread {
        conformance::Unread::CannotTell
    }

    fn walks_nesting(&self) -> bool {
        true
    }

    fn lists(&self) -> bool {
        true
    }

    fn places(&self) -> bool {
        true
    }

    fn adapter_at(&self, dir: &Path) -> Adapter {
        Adapter::PyTest(PyTestSpace::new(dir.to_path_buf()).with_max_file(MAX_TEST_FILE))
    }

    /// It reads the files of tests themselves.
    async fn basis(&self, _: &Path) -> conformance::Basis {
        conformance::Basis::Sources
    }

    async fn tree(&self, dir: &Path) -> conformance::Tree {
        let root = dir.join("root");
        write(&root, "src/test_a.py", TESTS).await;
        write(&root, "src/locked.py", "def test_t():\n    pass\n").await;
        let pad = "#".repeat(usize::try_from(MAX_TEST_FILE).unwrap());
        write(
            &root,
            "src/big.py",
            &format!("def test_t():\n    pass\n{pad}\n"),
        )
        .await;
        let deep = format!(
            "def test_t():\n    x = {}{}\n",
            "(".repeat(MAX_DEPTH + 1),
            ")".repeat(MAX_DEPTH + 1)
        );
        write(&root, "src/deep.py", &deep).await;
        write(
            &root,
            "src/made.py",
            "from helpers import *\n\n\ndef test_t():\n    pass\n",
        )
        .await;

        let mut tree = conformance::Tree::of(self.adapter_at(&root));
        tree.present = vec![
            n("src/test_a.py::test_one"),
            n("src/test_a.py::TestGroup::test_inner"),
        ];
        tree.absent = vec![n("src/test_a.py::test_missing"), n("src/none.py::test_t")];
        tree.not_names = vec![
            n("src/test_a.py"),
            n("src/a.txt::t"),
            n("src/test_a.py::test_x[1]"),
        ];
        // A test lives in the file it names, there or not.
        let only =
            |file: &str| Placement::Only(NonEmptySet::new(file.parse::<RelPath>().unwrap(), []));
        tree.placed = vec![
            (
                n("src/test_a.py::TestGroup::test_inner"),
                only("src/test_a.py"),
            ),
            (n("src/test_a.py::test_missing"), only("src/test_a.py")),
            (n("src/none.py::test_t"), only("src/none.py")),
        ];
        tree.over_bytes = vec![conformance::OverBytes::Name {
            bound: "a file",
            name: n("src/big.py::test_t"),
        }];
        tree.too_deep = Some(n("src/deep.py::test_t"));
        tree.two_things = Some(n("src/test_a.py::test_twin"));
        tree.prefix = Some((
            PrefixMove::new(
                NamePrefix::new("src/test_a.py::TestGroup").unwrap(),
                NamePrefix::new("src/test_a.py::TestSuite").unwrap(),
            )
            .unwrap(),
            n("src/test_a.py::TestGroup::test_inner"),
            n("src/test_a.py::TestSuite::test_inner"),
        ));
        // The files are listed through Git: with none here, no listing is made.
        if conformance::git_runs().await {
            conformance::isolated_git(&root, &["init", "-q"]).await;
            tree.listing = Some(conformance::ListCase {
                // The three tests of the file: one, the one in its class, and the twins
                // as one.
                selection: select(&["src/test_a.py"]),
                bad: select(&["/a.py"]),
                bounded: Adapter::PyTest(
                    PyTestSpace::new(root.clone())
                        .with_max_file(MAX_TEST_FILE)
                        .with_limits(ScanLimits {
                            names: 1,
                            ..ScanLimits::default()
                        }),
                ),
                // A star import may make a test: the file is a part, the file whole in
                // the space `file`.
                parts: Some(conformance::PartsCase {
                    selection: select(&["src/made.py"]),
                    of: Adapter::File(file::FileSpace::new(root.clone())),
                }),
            });
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            write(dir, "outside/x.py", "def test_t():\n    pass\n").await;
            // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
            tokio::fs::symlink(dir.join("outside"), root.join("out"))
                .await
                .unwrap();
            tree.outside = Some(n("out/x.py::test_t"));
            // A test read through a link inside the root lives in the link and in the
            // file it leads to.
            // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
            tokio::fs::symlink("test_a.py", root.join("src/link.py"))
                .await
                .unwrap();
            tree.present.push(n("src/link.py::test_one"));
            let both = NonEmptySet::new(
                "src/test_a.py".parse::<RelPath>().unwrap(),
                ["src/link.py".parse::<RelPath>().unwrap()],
            );
            tree.placed
                .push((n("src/link.py::test_one"), Placement::Only(both)));
            tree.linked = Some(n("src/link.py::test_one"));
            let locked = root.join("src/locked.py");
            // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
            tokio::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000))
                .await
                .unwrap();
            // Run as a user every file opens to (root), it is no name to test.
            // arch-lint: allow(readers-read-through-the-state) reason="a test asks whether its tree locks a file"
            if tokio::fs::File::open(&locked).await.is_err() {
                tree.unreadable = Some(n("src/locked.py::test_t"));
            }
        }
        tree
    }
}

#[tokio::test]
async fn the_adapter_keeps_the_contract_of_an_adapter() {
    conformance::check(&Tests).await;
}

fn asks(names: &[&str]) -> SpaceAsks {
    names
        .iter()
        .map(|t| (n(t), BTreeSet::from([Comparison::Bytes])))
        .collect()
}

async fn write(dir: &Path, at: &str, text: &str) {
    let full = dir.join(at);
    if let Some(parent) = full.parent() {
        // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
        tokio::fs::create_dir_all(parent).await.unwrap();
    }
    // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
    tokio::fs::write(full, text).await.unwrap();
}

async fn text(root: &Path, name: &str) -> Option<String> {
    PyTestSpace::new(root.to_path_buf())
        .current(&n(name))
        .await
        .unwrap()
        .map(|b| String::from_utf8(b).unwrap())
}

async fn reading(root: &Path, name: &str) -> ArtifactReading {
    let found = PyTestSpace::new(root.to_path_buf())
        .resolve(&asks(&[name]))
        .await
        .unwrap();
    found[&n(name)].clone()
}

async fn unknown_why(root: &Path, name: &str) -> String {
    match reading(root, name).await.state(&Comparison::Bytes) {
        ArtifactState::Unknown(Untold::Said(why)) => why.as_str().to_owned(),
        other => panic!("{name}: {other:?}"),
    }
}

#[test]
fn the_adapter_offers_the_preset_py_test_for_its_space() {
    assert_eq!(
        presets(),
        BuiltinPresets::from([(
            PresetName::new(PY_TEST_PRESET).unwrap(),
            PresetValues {
                space: Some("py-test".to_owned()),
                compare: Some("bytes".to_owned()),
                ignore: None,
                means: Some(Propagation::Depends),
            }
        )])
    );
    assert_eq!(MAX_FILE_BYTES, ScanLimits::default().file_bytes);
    assert_eq!(std::mem::size_of::<lex::Token>(), 12);
}

/// The built-in presets of the space as released, `(name, space, compare, ignore,
/// means)`: a row is never changed, and a preset of a new name adds one. Written a
/// second time on purpose, and apart from [`presets`], which is the one definition:
/// a change of the preset after release fails here (DEC-53).
type PresetRow = (
    &'static str,
    &'static str,
    &'static str,
    Option<&'static [&'static str]>,
    Propagation,
);
const PRESETS: &[PresetRow] = &[("py-test", "py-test", "bytes", None, Propagation::Depends)];

#[test]
fn the_built_in_presets_of_py_test_keep_their_values() {
    let fixed: BuiltinPresets = PRESETS
        .iter()
        .map(|(name, space, compare, ignore, means)| {
            let values = PresetValues {
                space: Some((*space).to_owned()),
                compare: Some((*compare).to_owned()),
                ignore: ignore.map(|i| i.iter().map(|p| (*p).to_owned()).collect()),
                means: Some(*means),
            };
            (PresetName::new(name).unwrap(), values)
        })
        .collect();
    assert_eq!(fixed.len(), PRESETS.len(), "a name of two rows");
    assert_eq!(
        presets(),
        fixed,
        "a built-in preset's values are fixed once released: add a preset of a new name instead"
    );
}

/// The SHA-256 of `bytes` in hex, of no kind and no version: what a golden row holds.
fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

const SOURCE: &str = r#"import pytest


@pytest.fixture
def test_fixture():
    return 1


@pytest.mark.parametrize("x", [1, 2])
def test_adds(x):
    """Adds one."""
    # A comment inside.
    assert x + 1 > x


async def test_waits():
    await go(f"{x!r:>{w}}")


class TestCart:
    def test_empty(self):
        assert not self.items

    @staticmethod
    def test_static():
        pass

    class TestInner:
        def test_deep(self):
            if flag:
                pass
            else:
                return [
                    1,
                ]


def test_twin():
    return 1


if flag:
    def test_twin():
        return 2
"#;

/// What the space extracted of each fixture, by the version of [`INTERPRETATION`] it
/// was fixed at, `(version, fixture, sha256)`. Append only: a row of a past version
/// is kept, and a change adds the rows of a new version. Written a second time on
/// purpose, and apart from what the space extracts, so that a change of the text of a
/// test after release fails here.
const EXTRACTED: &[(u32, &str, &str)] = &[
    (
        1,
        "tests/test_cart.py::test_adds",
        "8847c0086eb70339834748b437cfea53464a005d4a0901b293194d8fe42bcb72",
    ),
    (
        1,
        "tests/test_cart.py::test_waits",
        "c671c419f605a6fb369ab97c83f9d587200205b6160b2b595855ba0d5b77e594",
    ),
    (
        1,
        "tests/test_cart.py::TestCart::test_empty",
        "2d15dd62362513ea8cdd5eba661465c27b438faed08624a76ea5356c85fbc48d",
    ),
    (
        1,
        "tests/test_cart.py::TestCart::test_static",
        "2444339ab9c47fe3e80554bc311cb817be22eb7a4bfdd2bf15fc5977dba37201",
    ),
    (
        1,
        "tests/test_cart.py::TestCart::TestInner::test_deep",
        "845565e56ca7984e019738c1c6e9135e907cab7210940646fa3b81ef219c4bd0",
    ),
    (
        1,
        "tests/test_cart.py::test_twin",
        "802735a14ab31a610a8c86009b956ae39dc6caf3fdabafe9fb247f7b79a0c260",
    ),
    (
        1,
        "src/test_a.py::test_one",
        "8a0ce85c42265e8b2746aafbc01ad8c8c7a63d9b9c9edfd9a09b6169cac99112",
    ),
    (
        1,
        "src/test_a.py::TestGroup::test_inner",
        "89e0fb3f43b3e0386a6409c4799e359bcdb83d4578bd88acc73300920f6dbaa9",
    ),
    (
        1,
        "src/test_a.py::test_twin",
        "a284f447f5d1a6c3028549a947c88b649be1f79c9ba2147d60fa458d1b927779",
    ),
    (
        1,
        "lines.py::test_t",
        "f4330ede6f239b9d25a2923a27963242694281a827c08f924ead6d996dbbb5c8",
    ),
];

/// What each fixture is extracted as now, against the rows of [`EXTRACTED`]: every
/// mismatch, a row of each version up to the current one, and a row of the current
/// one for each fixture. A fixture of which nothing is extracted is no fixture of
/// what is extracted.
fn golden_wrongs(extracted: &[(&str, Option<Vec<u8>>)]) -> Vec<String> {
    let current = INTERPRETATION.get();
    let mut wrong = Vec::new();
    let mut now = Vec::new();
    for (fixture, bytes) in extracted {
        match bytes {
            Some(bytes) => now.push((*fixture, sha256_hex(bytes))),
            None => wrong.push(format!("{fixture:?}: nothing is extracted of it")),
        }
    }
    for version in 1..=current {
        if !EXTRACTED.iter().any(|(v, _, _)| *v == version) {
            wrong.push(format!("no row of version {version}: keep the old rows"));
        }
    }
    for (version, fixture, _) in EXTRACTED {
        if *version > current {
            wrong.push(format!(
                "a row of {fixture:?} of version {version}, past {current}"
            ));
        } else if *version == current && !now.iter().any(|(f, _)| f == fixture) {
            wrong.push(format!(
                "a row of version {current} of {fixture:?}, no fixture"
            ));
        }
    }
    for (fixture, hex) in &now {
        let row = EXTRACTED
            .iter()
            .find(|(v, f, _)| *v == current && f == fixture);
        match row {
            Some((_, _, expected)) if *expected == hex.as_str() => {}
            Some((_, _, expected)) => wrong.push(format!(
                "{fixture:?} was {expected}, now: ({current}, {fixture:?}, {hex:?}),"
            )),
            None => wrong.push(format!(
                "{fixture:?} has no row, now: ({current}, {fixture:?}, {hex:?}),"
            )),
        }
    }
    wrong
}

/// The fixtures walk the module page: a test's decorators, `def` and suite, comments,
/// blank lines and the docstring left out, one logical line each with its tabs; a
/// test in a class and in a class in a class; a static method; an `async def`; a
/// fixture that is no test; an f-string; twins joined in the order of the file. Each
/// fixture is the name asked.
#[tokio::test]
async fn what_the_py_test_space_extracts_is_fixed_for_its_interpretation() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "tests/test_cart.py", SOURCE).await;
    write(r, "src/test_a.py", TESTS).await;
    write(
        r,
        "lines.py",
        "def test_t():\n    x = (1 +\n         2)\n    y = 3 \\\n        + 4\n    z = 1; w = 2\n",
    )
    .await;
    let names = [
        "tests/test_cart.py::test_adds",
        "tests/test_cart.py::test_waits",
        "tests/test_cart.py::TestCart::test_empty",
        "tests/test_cart.py::TestCart::test_static",
        "tests/test_cart.py::TestCart::TestInner::test_deep",
        "tests/test_cart.py::test_twin",
        "src/test_a.py::test_one",
        "src/test_a.py::TestGroup::test_inner",
        "src/test_a.py::test_twin",
        "lines.py::test_t",
    ];
    let space = PyTestSpace::new(r.to_path_buf());
    let mut extracted = Vec::new();
    for name in names {
        extracted.push((name, space.current(&n(name)).await.unwrap()));
    }
    let wrong = golden_wrongs(&extracted);
    assert!(
        wrong.is_empty(),
        "what the py-test space extracts changed: raise INTERPRETATION and add rows for the new version (keep the old rows)\n{}",
        wrong.join("\n")
    );
}

#[tokio::test]
async fn a_test_found_is_there_with_the_hash_of_its_text() {
    let root = tempfile::tempdir().unwrap();
    let r = root.path();
    write(r, "tests/test_cart.py", SOURCE).await;
    let present = [
        "tests/test_cart.py::test_adds",
        "tests/test_cart.py::test_waits",
        "tests/test_cart.py::TestCart::test_empty",
        "tests/test_cart.py::TestCart::TestInner::test_deep",
    ];
    let found = PyTestSpace::new(r.to_path_buf())
        .resolve(&asks(&present))
        .await
        .unwrap();
    for name in present {
        let text = text(r, name).await.unwrap_or_else(|| panic!("{name}"));
        assert_eq!(
            found[&n(name)],
            ArtifactReading::of_bytes(text.as_bytes(), &BTreeSet::from([Comparison::Bytes]), None),
            "{name}"
        );
    }
    assert_eq!(
        text(r, "tests/test_cart.py::test_adds").await.unwrap(),
        "@ pytest . mark . parametrize ( \"x\" , [ 1 , 2 ] )\ndef test_adds ( x ) :\n\tassert x + 1 > x\n"
    );
    assert_eq!(
        text(r, "tests/test_cart.py::TestCart::TestInner::test_deep")
            .await
            .unwrap(),
        "def test_deep ( self ) :\n\tif flag :\n\t\tpass\n\telse :\n\t\treturn [ 1 , ]\n"
    );
    // The fixture is no test; a name that is not there is absent.
    for absent in [
        "tests/test_cart.py::test_fixture",
        "tests/test_cart.py::TestCart::test_missing",
        "tests/test_cart.py::TestMissing::test_empty",
        "tests/none.py::test_adds",
    ] {
        assert_eq!(text(r, absent).await, None, "{absent}");
        assert_eq!(
            reading(r, absent).await.state(&Comparison::Bytes),
            ArtifactState::Absent,
            "{absent}"
        );
    }
}

#[tokio::test]
async fn an_edit_of_another_test_keeps_a_text_and_an_edit_of_its_own_changes_it() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(
        r,
        "t.py",
        "def test_a():\n    return 1\n\n\ndef test_b():\n    return 2\n",
    )
    .await;
    let a = text(r, "t.py::test_a").await.unwrap();
    let b = text(r, "t.py::test_b").await.unwrap();
    write(
        r,
        "t.py",
        "# new\nimport x\n\ndef test_a():\n    return 1  # same\n\n\ndef test_b():\n    return 3\n",
    )
    .await;
    assert_eq!(text(r, "t.py::test_a").await.unwrap(), a);
    assert_ne!(text(r, "t.py::test_b").await.unwrap(), b);
}

#[tokio::test]
async fn a_test_not_found_where_something_may_make_it_cannot_be_told_and_says_what() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(
        r,
        "made.py",
        "def test_a():\n    pass\n\n\nsetattr(sys.modules[__name__], \"test_b\", f)\nregister()\n",
    )
    .await;
    assert!(text(r, "made.py::test_a").await.is_some());
    let why = unknown_why(r, "made.py::test_b").await;
    assert_eq!(
        why,
        "made.py has no such test as written, but `setattr ( sys . modules [ __name__ ] , \"test_b\" , f )` at 5:1 may make one (and 1 more), and the file is read, not run"
    );
    write(r, "plain.py", "def test_a():\n    pass\n").await;
    assert_eq!(
        reading(r, "plain.py::test_b")
            .await
            .state(&Comparison::Bytes),
        ArtifactState::Absent
    );
}

#[tokio::test]
async fn a_file_that_cannot_be_read_as_python_cannot_be_told() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "lex.py", "def test_a():\n    x = (\n").await;
    write(r, "indent.py", "def test_a():\n        x = 1\n    y = 2\n").await;
    let nest = "(".repeat(MAX_DEPTH + 1);
    write(r, "deep.py", &format!("x = {nest}\n")).await;
    tokio::fs::write(r.join("bytes.py"), [0x64u8, 0xff, 0xfe, 0x0a])
        .await
        .unwrap();
    let why = unknown_why(r, "lex.py::test_a").await;
    assert!(
        why.starts_with("lex.py does not lex as Python at ") && why.contains("`(` is not closed"),
        "{why}"
    );
    let why = unknown_why(r, "indent.py::test_a").await;
    assert!(why.contains("does not lex as Python at 3:5"), "{why}");
    assert_eq!(
        unknown_why(r, "deep.py::test_a").await,
        "deep.py nests deeper than 128, and is not read further"
    );
    assert_eq!(
        unknown_why(r, "bytes.py::test_a").await,
        "bytes.py is not UTF-8, so it is no Python source read here"
    );
    // The file is lexed whatever the test asked for is, and a test asked of it in a
    // file that does not lex is the same.
    assert!(text(r, "lex.py::test_a").await.is_none());
}

#[tokio::test]
async fn a_hostile_file_is_answered_without_a_crash() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    let long_line = format!("x = [{}]\n", "1, ".repeat(100_000));
    let many_tokens = "f();".repeat(100_000);
    let deep_blocks: String = (0..MAX_DEPTH + 5)
        .map(|i| format!("{}if x:\n", " ".repeat(i)))
        .collect();
    for (name, body) in [
        ("long.py", long_line),
        ("tokens.py", many_tokens),
        ("blocks.py", deep_blocks),
        ("quotes.py", "'''".repeat(1000)),
        ("braces.py", "f'{'".repeat(1000)),
    ] {
        write(r, name, &body).await;
        let found = reading(r, &format!("{name}::test_a")).await;
        let state = found.state(&Comparison::Bytes);
        assert!(
            matches!(state, ArtifactState::Unknown(_) | ArtifactState::Absent),
            "{name}: {state:?}"
        );
    }
}

#[tokio::test]
async fn many_names_of_one_file_are_found_in_one_index() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    let body: String = (0..2000)
        .map(|i| format!("def test_{i}():\n    assert {i}\n\n"))
        .collect();
    write(r, "many.py", &body).await;
    let names: Vec<String> = (0..2000).map(|i| format!("many.py::test_{i}")).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let found = PyTestSpace::new(r.to_path_buf())
        .resolve(&asks(&refs))
        .await
        .unwrap();
    assert_eq!(found.len(), 2000);
    assert!(found.values().all(ArtifactReading::is_present));
}

#[tokio::test]
async fn a_file_through_a_link_out_of_the_root_cannot_be_told() {
    #[cfg(unix)]
    {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("root");
        write(dir.path(), "outside/x.py", "def test_t():\n    pass\n").await;
        write(&root, "t.py", "def test_t():\n    pass\n").await;
        // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
        tokio::fs::symlink(dir.path().join("outside"), root.join("out"))
            .await
            .unwrap();
        let why = unknown_why(&root, "out/x.py::test_t").await;
        assert!(
            why.contains("leads outside the root of the project"),
            "{why}"
        );
        assert!(text(&root, "t.py::test_t").await.is_some());
    }
}

#[tokio::test]
async fn a_text_out_of_the_grammar_is_not_a_name() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    for text in [
        "t.py",
        "t.txt::test_a",
        "t.py::test_a[1]",
        "t.py::1a",
        "t.py::A::class",
        "t.py::",
        "../t.py::test_a",
    ] {
        let state = reading(r, text).await;
        assert!(state.not_a_name_why().is_some(), "{text}: {state:?}");
    }
    let why = reading(r, "t.py::test_a[1]")
        .await
        .not_a_name_why()
        .unwrap()
        .as_str()
        .to_owned();
    assert!(why.contains("parameter id"), "{why}");
    assert!(why.contains("name the function"), "{why}");
}

#[tokio::test]
async fn a_name_with_a_parameter_id_is_placed_nowhere_and_a_test_where_its_file_is() {
    let dir = tempfile::tempdir().unwrap();
    let space = PyTestSpace::new(dir.path().to_path_buf());
    let names: BTreeSet<ArtifactName> = [n("t.py::test_a"), n("t.py::test_a[1]")].into();
    let placed = space.places(Side::After, &names).await.unwrap();
    assert!(matches!(placed[&n("t.py::test_a")], Placement::Only(_)));
    assert!(matches!(
        placed[&n("t.py::test_a[1]")],
        Placement::Unplaced(_)
    ));
}
