//! Tests of the doc tests of the space `rust-test` (the module page, "Doc tests"): how
//! a doc test is named, what its text is, which ones rustdoc sees, what the scan does
//! not name or read, how a name of one is read and moved, where it lives, and when it
//! is there. Each reads a small source in memory, or a small project in a directory of
//! its own.

use std::path::Path;

use whyshelf_core::domain::shelf::artifact::{ArtifactState, NamePrefix, Renamed, Untold};

use super::*;

/// The manifest of a package `demo` with a library at `src/lib.rs`.
const PACKAGE: &str = "[package]\nname = \"demo\"\nedition = \"2021\"\n";

fn n(text: &str) -> ArtifactName {
    ArtifactName::new(text).unwrap()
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

/// A project of `files` under a new root.
async fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (at, text) in files {
        write(dir.path(), at, text).await;
    }
    dir
}

/// The names the listing gives of `src/lib.rs` whose source is `text`, in their order,
/// and why it may hold more (none: the listing is whole).
fn listing(text: &str) -> (Vec<String>, Option<String>) {
    let path: RelPath = "src/lib.rs".parse().unwrap();
    let names = |found: Vec<ListedTest>| -> Vec<String> {
        found
            .into_iter()
            .map(|test| match test {
                ListedTest::Named(name) => name.as_str().to_owned(),
                ListedTest::Unwritable => "(unwritable)".to_owned(),
            })
            .collect()
    };
    match tests_of(&path, text, &Trusted::known()).unwrap() {
        FileTests::Whole(found) => (names(found), None),
        FileTests::MayHoldMore { found, why } => (names(found), Some(why.said.as_str().to_owned())),
    }
}

/// What `name` (the part after `src/lib.rs::`) comes to in the source `text` of
/// `src/lib.rs`, read alone.
fn found_in(text: &str, name: &str) -> Found {
    let test = TestName::parse(&format!("src/lib.rs::{name}")).unwrap();
    look_up(&test.file, text, &[test.wanted()], &Trusted::known()).remove(0)
}

/// The text of the doc test `name` in the source `text`; it is found.
fn doc_text(text: &str, name: &str) -> String {
    match found_in(text, name) {
        Found::Doc(doc) => doc.text,
        other => panic!("{name}: {other:?}"),
    }
}

/// A doc test of one line of code, `code`, as `///` writes it.
fn block(code: &str) -> String {
    format!("/// ```\n/// {code}\n/// ```\n")
}

/// The answer to `name` under the project at `root`, compared by bytes.
async fn state(root: &Path, name: &str) -> ArtifactState {
    let asks: SpaceAsks = [(n(name), BTreeSet::from([Comparison::Bytes]))]
        .into_iter()
        .collect();
    let found = RustTestSpace::new(root.to_path_buf())
        .resolve(&asks)
        .await
        .unwrap();
    found[&n(name)].state(&Comparison::Bytes)
}

/// Why `name` cannot be told under the project at `root`.
async fn why_untold(root: &Path, name: &str) -> String {
    match state(root, name).await {
        ArtifactState::Unknown(Untold::Said(why)) => why.as_str().to_owned(),
        other => panic!("{name}: {other:?}"),
    }
}

/// The text of `name` under the project at `root`; it is there.
async fn there(root: &Path, name: &str) -> String {
    let bytes = RustTestSpace::new(root.to_path_buf())
        .current(&n(name))
        .await
        .unwrap()
        .unwrap_or_else(|| panic!("{name} is there"));
    String::from_utf8(bytes).unwrap()
}

#[test]
fn a_doc_test_is_named_by_its_item_and_its_place_among_the_doc_tests_of_that_path() {
    let source = format!(
        "{}///\n{}pub fn f() {{}}\n\n{}pub struct S;\n\n{}impl S {{\n{}    pub fn x() {{}}\n}}\n\nimpl S {{\n{}    pub fn x(&self) {{}}\n}}\n",
        block("one();"),
        block("two();"),
        block("s();"),
        block("imp();"),
        block("x1();").replace("///", "    ///"),
        block("x2();").replace("///", "    ///"),
    );
    let (names, why) = listing(&source);
    assert_eq!(why, None);
    // Counted in the order of the file, for each path; the items of one path (a type and
    // its `impl`, two `impl`s of a type) together.
    assert_eq!(
        names,
        [
            "src/lib.rs::f#1",
            "src/lib.rs::f#2",
            "src/lib.rs::S#1",
            "src/lib.rs::S#2",
            "src/lib.rs::S::x#1",
            "src/lib.rs::S::x#2",
        ]
    );
    assert_eq!(doc_text(&source, "f#2"), "\ntwo();");
    assert_eq!(doc_text(&source, "S#2"), "\nimp();");
    assert_eq!(doc_text(&source, "S::x#2"), "\nx2();");
    // A place past the last is absent.
    assert_eq!(found_in(&source, "f#3"), Found::Absent);
    // The self type of an `impl` is spelled as the source spells it.
    let raw = format!(
        "pub struct r#type;\nimpl r#type {{\n{}    pub fn m() {{}}\n}}\n",
        block("m();").replace("///", "    ///")
    );
    assert_eq!(
        listing(&raw),
        (vec!["src/lib.rs::r#type::m#1".to_owned()], None)
    );
    assert_eq!(doc_text(&raw, "r#type::m#1"), "\nm();");
}

#[test]
fn the_docs_of_a_file_a_module_an_impl_item_and_a_trait_item_name_their_doc_tests() {
    let inner = |code: &str| format!("//! ```\n//! {code}\n//! ```\n");
    let indent = |text: String| text.replace("///", "    ///").replace("//!", "    //!");
    let source = format!(
        "{}\n{}pub mod m {{\n{}\n{}    pub fn g() {{}}\n}}\n\n{}mod out;\n\npub trait Tr {{\n{}\n{}    fn t();\n\n{}    fn d() {{}}\n}}\n\npub struct S;\n\nimpl S {{\n{}}}\n\nimpl Tr for S {{\n{}    fn t() {{}}\n}}\n\n{}macro_rules! mac {{ () => {{}} }}\n\n{}pub static ST: u8 = 1;\n\n{}extern crate alloc;\n",
        inner("file();"),
        block("outer();"),
        indent(inner("inside();")),
        indent(block("deep();")),
        block("decl();"),
        indent(inner("tr_inner();")),
        indent(block("tr();")),
        indent(block("d();")),
        indent(inner("s_inner();")),
        indent(block("impl_t();")),
        block("mac();"),
        block("st();"),
        block("ex();"),
    );
    let (names, why) = listing(&source);
    assert_eq!(why, None);
    assert_eq!(
        names,
        [
            "src/lib.rs::#1",
            "src/lib.rs::m#1",
            "src/lib.rs::m#2",
            "src/lib.rs::m::g#1",
            "src/lib.rs::out#1",
            "src/lib.rs::Tr#1",
            "src/lib.rs::Tr::t#1",
            "src/lib.rs::Tr::d#1",
            "src/lib.rs::S#1",
            "src/lib.rs::S::t#1",
            "src/lib.rs::mac#1",
            "src/lib.rs::ST#1",
            "src/lib.rs::alloc#1",
        ]
    );
    assert_eq!(doc_text(&source, "#1"), "\nfile();");
    // The docs of a module outside it come first, then those inside it.
    assert_eq!(doc_text(&source, "m#1"), "\nouter();");
    assert_eq!(doc_text(&source, "m#2"), "\ninside();");
    assert_eq!(doc_text(&source, "Tr::t#1"), "\ntr();");
    // The docs inside the body of a trait and of an `impl` are theirs.
    assert_eq!(doc_text(&source, "Tr#1"), "\ntr_inner();");
    assert_eq!(doc_text(&source, "S#1"), "\ns_inner();");
    assert_eq!(doc_text(&source, "S::t#1"), "\nimpl_t();");
}

#[test]
fn a_block_rustdoc_reads_as_rust_is_a_doc_test_and_another_is_none() {
    let fenced = |info: &str, code: &str| format!("/// ```{info}\n/// {code}\n/// ```\n///\n");
    let mut docs = String::new();
    docs.push_str(&fenced("", "a();"));
    docs.push_str("/// ~~~\n/// b();\n/// ~~~\n///\n");
    docs.push_str("///     c();\n///\n");
    for (info, code) in [
        ("text", "no();"),
        ("custom", "no();"),
        ("rust,no_run", "d();"),
        ("compile_fail", "e();"),
        ("ignore", "f();"),
        ("ignore-wasm32", "g();"),
        ("edition2021", "h();"),
        ("rust2021", "i();"),
        ("text,rust", "j();"),
        ("no_run,text", "k();"),
    ] {
        docs.push_str(&fenced(info, code));
    }
    let source = format!(
        "{docs}pub fn f() {{}}\n\n/// ```compile_fail,text\n/// x();\n/// ```\npub fn g() {{}}\n\n/// ```{{.rust}}\n/// y();\n/// ```\npub fn h() {{}}\n\n/// ```E0277\n/// z();\n/// ```\npub fn e() {{}}\n"
    );
    let (names, why) = listing(&source);
    let expected: Vec<String> = (1..=11).map(|k| format!("src/lib.rs::f#{k}")).collect();
    assert_eq!(names, expected);
    // `compile_fail` beside another word, `{`, and an error code (read so by rustdoc on
    // nightly alone) are not read: not named.
    let why = why.unwrap_or_default();
    assert!(why.contains("does not name"), "{why}");
    assert_eq!(doc_text(&source, "f#2"), "\nb();");
    assert_eq!(doc_text(&source, "f#3"), "\nc();");
    assert_eq!(doc_text(&source, "f#4"), "rust,no_run\nd();");
    assert_eq!(doc_text(&source, "f#5"), "compile_fail\ne();");
    assert_eq!(doc_text(&source, "f#9"), "rust2021\ni();");
    assert_eq!(doc_text(&source, "f#11"), "no_run,text\nk();");
    // A name not found in a file that holds one not named cannot be told.
    for name in ["g#1", "h#1", "e#1"] {
        assert!(
            matches!(
                found_in(&source, name),
                Found::CannotTell(Untellable::DocNotNamed { .. })
            ),
            "{name}"
        );
    }
}

#[test]
fn the_text_of_a_doc_test_is_its_info_string_and_its_lines_as_rustdoc_reads_them() {
    let source = r##"/// ```
///     indented();
/// # hidden();
/// let s = "\"q\" \\ é";
/// ```
pub fn a() {}

#[doc = "```"]
#[doc = "raw();"]
/// ```
pub fn b() {}

/// ```
#[doc = "let t = '\u{e9}';"]
/// ```
pub fn c() {}
"##;
    // The common indent left out, a hidden line as written, escapes read back.
    assert_eq!(
        doc_text(source, "a#1"),
        concat!(
            "\n",
            "    indented();\n",
            "# hidden();\n",
            r#"let s = "\"q\" \\ é";"#
        )
    );
    // A doc attribute beside a doc comment counts one more of indent and has one less
    // left out.
    assert_eq!(doc_text(source, "b#1"), "\nraw();");
    // An escape of a literal written by hand.
    assert_eq!(doc_text(source, "c#1"), "\nlet t = 'é';");
}

#[test]
fn an_edit_of_prose_of_another_doc_test_or_of_the_item_leaves_the_text_and_one_of_its_code_changes_it()
 {
    let source = |prose: &str, other: &str, code: &str, item: &str| {
        format!(
            "/// {prose}\n///\n/// ```\n/// {code}\n/// ```\n///\n/// ```\n/// {other}\n/// ```\npub fn f() {{ {item} }}\n"
        )
    };
    let text = doc_text(&source("A text.", "two();", "one();", "1;"), "f#1");
    for edited in [
        source("Another text.", "two();", "one();", "1;"),
        source("A text.", "three();", "one();", "1;"),
        source("A text.", "two();", "one();", "2;"),
    ] {
        assert_eq!(doc_text(&edited, "f#1"), text, "{edited}");
    }
    assert_ne!(
        doc_text(&source("A text.", "two();", "uno();", "1;"), "f#1"),
        text
    );
}

#[tokio::test]
async fn a_doc_test_rustdoc_does_not_see_is_none_and_one_under_a_cfg_not_evaluated_cannot_be_told()
{
    let lib = format!(
        "mod only;\n#[cfg(feature = \"x\")]\nmod x;\n\n#[cfg(test)]\n{}pub fn t1() {{}}\n#[cfg(not(doctest))]\n{}pub fn t2() {{}}\n#[cfg(all(test, unix))]\n{}pub fn t3() {{}}\n#[test]\n{}fn t4() {{}}\n#[tokio::test]\n{}async fn t5() {{}}\n#[cfg(feature = \"x\")]\n{}pub fn u1() {{}}\n#[cfg(any(test, feature = \"x\"))]\n{}pub fn u2() {{}}\n#[cfg(doc)]\n{}pub fn s1() {{}}\n#[cfg(doctest)]\n{}pub fn s2() {{}}\n#[cfg(feature = \"x\")]\n{}pub fn k() {{}}\n#[cfg(doc)]\n{}pub fn k() {{}}\n",
        block("a();"),
        block("b();"),
        block("c();"),
        block("d();"),
        block("e();"),
        block("u();"),
        block("v();"),
        block("s();"),
        block("t();"),
        block("one();"),
        block("two();"),
    );
    // A test attribute under a `cfg_attr`: rustdoc builds with `test` unset.
    let lib = format!(
        "{lib}#[cfg_attr(test, test)]\n{}pub fn w1() {{}}\n#[cfg_attr(doc, test)]\n{}pub fn w2() {{}}\n#[cfg_attr(feature = \"x\", test)]\n{}pub fn w3() {{}}\n",
        block("w1();"),
        block("w2();"),
        block("w3();"),
    );
    let dir = project(&[
        ("Cargo.toml", PACKAGE),
        ("src/lib.rs", &lib),
        ("src/x.rs", &format!("{}pub fn xf() {{}}\n", block("xx();"))),
        (
            "src/only.rs",
            &format!("#![cfg(test)]\n{}pub fn z() {{}}\n", block("z();")),
        ),
    ])
    .await;
    let r = dir.path();
    // Not counted: what rustdoc does not see.
    for name in [
        "src/lib.rs::t1#1",
        "src/lib.rs::t2#1",
        "src/lib.rs::t3#1",
        "src/lib.rs::t4#1",
        "src/lib.rs::t5#1",
        "src/lib.rs::w2#1",
        "src/only.rs::z#1",
    ] {
        assert_eq!(state(r, name).await, ArtifactState::Absent, "{name}");
    }
    // A function whose test attribute stands under `cfg_attr(test, …)` is an ordinary
    // one for rustdoc: its docs are counted.
    assert_eq!(there(r, "src/lib.rs::w1#1").await, "\nw1();");
    // Counted, and cannot be told: under a cfg not evaluated, in the file or on the
    // declaration of its module, or a test attribute under one.
    for name in [
        "src/lib.rs::u1#1",
        "src/lib.rs::u2#1",
        "src/lib.rs::k#1",
        "src/lib.rs::w3#1",
    ] {
        let why = why_untold(r, name).await;
        assert!(why.contains("not evaluated"), "{name}: {why}");
    }
    let why = why_untold(r, "src/x.rs::xf#1").await;
    assert!(why.contains("not evaluated"), "{why}");
    // Under `doc` and `doctest`: there; and the one after a doc test that cannot be
    // told keeps its place.
    assert_eq!(there(r, "src/lib.rs::s1#1").await, "\ns();");
    assert_eq!(there(r, "src/lib.rs::s2#1").await, "\nt();");
    assert_eq!(there(r, "src/lib.rs::k#2").await, "\ntwo();");
}

#[test]
fn a_doc_test_the_scan_does_not_name_makes_the_listing_not_whole_and_a_name_not_found_cannot_be_told()
 {
    let doc = block("x();").replace("///", "    ///");
    for (source, maker) in [
        (format!("pub struct S {{\n{doc}    pub a: u8,\n}}\n"), false),
        (format!("pub enum E {{\n{doc}    A,\n}}\n"), false),
        (format!("extern \"C\" {{\n{doc}    fn x();\n}}\n"), false),
        (
            format!("pub fn f() {{\n{doc}    fn inner() {{}}\n}}\n"),
            false,
        ),
        (
            format!("impl<T> Tr for &T {{\n{doc}    fn x() {{}}\n}}\n"),
            false,
        ),
        (format!("foo! {{\n{doc}    fn x() {{}}\n}}\n"), true),
        (
            format!("#[async_trait]\nimpl Tr for S {{\n{doc}    fn x() {{}}\n}}\n"),
            true,
        ),
        (
            format!("#[some_crate::attr]\n{}pub fn f() {{}}\n", block("x();")),
            true,
        ),
        // A test attribute on an item that is no function is a macro of a crate.
        (
            format!("#[my_crate::test]\n{}pub struct S;\n", block("x();")),
            true,
        ),
        (
            format!(
                "#[cfg_attr(feature = \"x\", some::test)]\n{}pub struct S;\n",
                block("x();")
            ),
            true,
        ),
    ] {
        let (names, why) = listing(&source);
        assert!(names.is_empty(), "{source}: {names:?}");
        let why = why.unwrap_or_else(|| panic!("{source}: the listing is whole"));
        // Where an attribute or a macro may make a test, the reason is that.
        match maker {
            true => assert!(why.contains("may make a test"), "{source}: {why}"),
            false => assert!(why.contains("does not name"), "{source}: {why}"),
        }
        for name in ["x#1", "f#1", "S::x#1", "Tr::x#1"] {
            assert!(
                matches!(found_in(&source, name), Found::CannotTell(_)),
                "{source}: {name}"
            );
        }
    }
    // A doc test the scan does not name keeps its place: the place of a named one of
    // the same path does not change when another item of the path gains an attribute
    // that is not inert.
    let indented = |code: &str| block(code).replace("///", "    ///");
    let impls = |attr: &str| {
        format!(
            "impl S {{\n{}    pub fn x() {{}}\n}}\n{attr}impl S {{\n{}    pub fn x() {{}}\n}}\nimpl S {{\n{}    pub fn x(&self) {{}}\n}}\n",
            indented("a();"),
            indented("b();"),
            indented("c();"),
        )
    };
    for attr in ["", "#[async_trait]\n"] {
        assert_eq!(doc_text(&impls(attr), "S::x#3"), "\nc();", "{attr}");
    }
}

#[test]
fn an_attribute_not_inert_over_docs_is_recorded_in_its_order_and_the_list_around_wins() {
    let unnamed = |source: &str, name: &str| match found_in(source, name) {
        Found::CannotTell(Untellable::DocNotNamed { why, .. }) => why,
        other => panic!("{name}: {other:?}"),
    };
    let changes = |attribute: &str| {
        format!("the attribute `{attribute}` may change its docs, and macros are not expanded")
    };
    let holds =
        |at: &str, why: &str| format!("{at} holds a doc test the scan does not name ({why})");
    let inner = "//! ```\n//! x();\n//! ```\n";
    let inside = inner.replace("//!", "    //!");
    // The inner attributes of the file: recorded with the place.
    let file = format!("#![my_attr]\n{inner}");
    assert_eq!(
        unnamed(&file, "#1"),
        [
            format!("{} (in the file)", changes("#![my_attr]")),
            holds("the file", &changes("#![my_attr]")),
        ]
        .join(", ")
    );
    // The outer attributes of an item.
    let item = format!("{}#[my_attr]\npub struct S;\n", block("x();"));
    assert_eq!(
        unnamed(&item, "S#1"),
        [
            changes("#[my_attr]"),
            holds("the item `S`", &changes("#[my_attr]")),
        ]
        .join(", ")
    );
    // The inner attributes of an inline module; under an outer one, the item's reason
    // wins, and the module's is recorded after it.
    let module = |outer: &str| format!("{outer}pub mod m {{\n    #![my_inner]\n{inside}}}\n");
    assert_eq!(
        unnamed(&module(""), "m#1"),
        [
            changes("#![my_inner]"),
            holds("the item `m`", &changes("#![my_inner]")),
        ]
        .join(", ")
    );
    assert_eq!(
        unnamed(&module("#[my_outer]\n"), "m#1"),
        [
            changes("#[my_outer]"),
            changes("#![my_inner]"),
            holds("the item `m`", &changes("#[my_outer]")),
        ]
        .join(", ")
    );
    // The inner attributes of the body of an `impl`, alone and under an outer one.
    let method = block("x();").replace("///", "    ///");
    let body = |outer: &str| {
        format!("{outer}impl S {{\n    #![my_inner]\n{method}    pub fn f() {{}}\n}}\n")
    };
    assert_eq!(
        unnamed(&body(""), "S::f#1"),
        [
            changes("#![my_inner]"),
            holds("the item `S::f`", &changes("#![my_inner]")),
        ]
        .join(", ")
    );
    assert_eq!(
        unnamed(&body("#[my_outer]\n"), "S::f#1"),
        [
            changes("#[my_outer]"),
            changes("#![my_inner]"),
            holds("the item `S::f`", &changes("#[my_outer]")),
        ]
        .join(", ")
    );
    // Past the reasons a reason shows, how many more were recorded.
    let many = Makers::SHOWN + 2;
    let source: String = (1..=many)
        .map(|k| format!("#[my_attr_{k}]\npub struct S{k};\n"))
        .collect();
    let shown: Vec<String> = (1..=Makers::SHOWN)
        .map(|k| changes(&format!("#[my_attr_{k}]")))
        .collect();
    assert_eq!(
        unnamed(&source, "S1#1"),
        format!("{}, and {} more", shown.join(", "), many - Makers::SHOWN)
    );
}

#[test]
fn docs_not_read_make_the_listing_not_whole() {
    for source in [
        "#[doc = include_str!(\"x.md\")]\npub fn a() {}\n",
        "#[doc = concat!(\"a\", \"b\")]\npub fn a() {}\n",
        "#[cfg_attr(unix, doc = \"x\")]\npub fn a() {}\n",
        "/** A block. */\npub fn a() {}\n",
    ] {
        let (names, why) = listing(source);
        assert!(names.is_empty(), "{source}");
        let why = why.unwrap_or_else(|| panic!("{source}: the listing is whole"));
        assert!(why.contains("does not read"), "{source}: {why}");
        assert!(
            matches!(found_in(source, "a#1"), Found::CannotTell(_)),
            "{source}"
        );
    }
    // A `doc(…)` is no docs: nothing changes.
    for source in [
        "#[doc(hidden)]\npub fn a() {}\n",
        "#[doc(cfg(unix))]\npub fn a() {}\n",
    ] {
        assert_eq!(listing(source), (Vec::new(), None), "{source}");
        assert_eq!(found_in(source, "a#1"), Found::Absent, "{source}");
    }
}

#[test]
fn a_doc_test_name_is_read_back_spelled_once_and_moved_under_a_prefix() {
    let doc = |text: &str| match TestName::parse(text).map(|name| name.kind) {
        Ok(Named::Doc { item, index }) => Some((
            item.into_iter()
                .map(|segment| segment.0)
                .collect::<Vec<_>>(),
            index.0.get(),
        )),
        _ => None,
    };
    assert_eq!(doc("src/a.rs::r#1"), Some((vec!["r".to_owned()], 1)));
    assert_eq!(
        doc("src/a.rs::r#type#1"),
        Some((vec!["type".to_owned()], 1))
    );
    assert_eq!(doc("src/a.rs::#1"), Some((Vec::new(), 1)));
    assert_eq!(
        doc("src/a.rs::m::Item#12"),
        Some((vec!["m".to_owned(), "Item".to_owned()], 12))
    );
    // A function written raw is a function, as before.
    assert!(matches!(
        TestName::parse("src/a.rs::r#try").map(|name| name.kind),
        Ok(Named::Function { function, .. }) if function.0 == "try"
    ));
    // A `#` in the path of the file is the file's.
    assert_eq!(
        TestName::parse("src/a#b.rs::t").map(|name| name.file.as_str().to_owned()),
        Ok("src/a#b.rs".to_owned())
    );
    for none in [
        "src/a.rs::#0",
        "src/a.rs::Item#01",
        "src/a.rs::m::#1",
        "src/a.rs::#",
        "src/a.rs::Item#",
        // Past the largest place.
        "src/a.rs::Item#4294967296",
    ] {
        assert!(TestName::parse(none).is_err(), "{none}");
    }
    // Built of the item as spelled, and read back.
    let file: RelPath = "src/a.rs".parse().unwrap();
    let one = DocIndex(NonZeroU32::MIN);
    assert_eq!(
        TestName::of_doc(&file, &["r#type".to_owned()], one).map(|name| name.as_str().to_owned()),
        Ok("src/a.rs::r#type#1".to_owned())
    );
    assert_eq!(
        TestName::of_doc(&file, &[], one).map(|name| name.as_str().to_owned()),
        Ok("src/a.rs::#1".to_owned())
    );
    // Moved under a prefix of the segments: the place follows the item; the docs of
    // the file are under the prefix of the path alone.
    let names = BTreeSet::from([
        n("src/a.rs::Foo#1"),
        n("src/a.rs::#1"),
        n("src/a.rs::Foo::x#2"),
    ]);
    let moving = |from: &str, to: &str| {
        PrefixMove::new(NamePrefix::new(from).unwrap(), NamePrefix::new(to).unwrap()).unwrap()
    };
    let (_, renamed_now) = renamed(&names, &moving("src/a.rs::Foo", "src/a.rs::Bar")).unwrap();
    assert_eq!(
        renamed_now[&n("src/a.rs::Foo#1")],
        Renamed::Under(n("src/a.rs::Bar#1"))
    );
    assert_eq!(
        renamed_now[&n("src/a.rs::Foo::x#2")],
        Renamed::Under(n("src/a.rs::Bar::x#2"))
    );
    assert_eq!(renamed_now[&n("src/a.rs::#1")], Renamed::Outside);
    let (_, renamed_now) = renamed(&names, &moving("src", "lib")).unwrap();
    assert_eq!(
        renamed_now[&n("src/a.rs::#1")],
        Renamed::Under(n("lib/a.rs::#1"))
    );
    assert_eq!(
        renamed_now[&n("src/a.rs::Foo#1")],
        Renamed::Under(n("lib/a.rs::Foo#1"))
    );
    // A name of a doc test is no prefix.
    let (prefixes, _) = renamed(&names, &moving("src/a.rs::Foo#1", "src/a.rs::Bar")).unwrap();
    assert!(
        matches!(prefixes, SpacePrefixes::NotUnder(_)),
        "{prefixes:?}"
    );
}

#[tokio::test]
async fn a_doc_test_lives_in_its_file_alone_and_its_answer_does_not_pass_through_the_holding() {
    let dir = project(&[
        ("Cargo.toml", PACKAGE),
        (
            "src/lib.rs",
            "//! ```\n//! top();\n//! ```\nmod other;\n#[cfg(test)]\nmod tests { #[test] fn t() {} }\n",
        ),
        ("src/other.rs", "pub fn o() {}\n"),
    ])
    .await;
    let r = dir.path();
    // The tree of the crate is cut at its bounds: no test function of it can be told.
    let space = RustTestSpace::new(r.to_path_buf()).with_tree_bounds(1, u64::MAX);
    let asks: SpaceAsks = ["src/lib.rs::#1", "src/lib.rs::tests::t"]
        .into_iter()
        .map(|name| (n(name), BTreeSet::from([Comparison::Bytes])))
        .collect();
    let found = space.resolve(&asks).await.unwrap();
    assert_eq!(
        found[&n("src/lib.rs::#1")],
        ArtifactReading::of_bytes(b"\ntop();", &BTreeSet::from([Comparison::Bytes]), None)
    );
    assert!(matches!(
        found[&n("src/lib.rs::tests::t")].state(&Comparison::Bytes),
        ArtifactState::Unknown(_)
    ));
    let names = BTreeSet::from([n("src/lib.rs::#1"), n("src/lib.rs::tests::t")]);
    let placed = space.places(Side::After, &names).await.unwrap();
    assert_eq!(
        placed[&n("src/lib.rs::#1")],
        Placement::Only(NonEmptySet::new("src/lib.rs".parse().unwrap(), []))
    );
    assert!(matches!(
        placed[&n("src/lib.rs::tests::t")],
        Placement::Unplaced(_)
    ));
}

#[tokio::test]
async fn a_doc_test_is_there_only_in_a_file_a_library_compiles_whose_doc_tests_cargo_runs() {
    let doc = format!("{}pub fn f() {{}}\n", block("x();"));
    let lib = |decls: &str| {
        format!(
            "{decls}#[cfg(test)]\nmod under_test;\n{doc}#[cfg(test)]\nmod tests {{ #[test] fn t() {{}} }}\n"
        )
    };
    let files = |lib: String, manifest: &str| -> Vec<(String, String)> {
        vec![
            ("Cargo.toml".to_owned(), manifest.to_owned()),
            ("src/lib.rs".to_owned(), lib),
            (
                "src/main.rs".to_owned(),
                "mod bin_only;\nfn main() {}\n".to_owned(),
            ),
            ("src/bin_only.rs".to_owned(), doc.clone()),
            ("src/under_test.rs".to_owned(), doc.clone()),
            ("src/both.rs".to_owned(), doc.clone()),
            ("src/uneval.rs".to_owned(), doc.clone()),
            ("tests/it.rs".to_owned(), doc.clone()),
            (
                "examples/ex.rs".to_owned(),
                format!("{doc}fn main() {{}}\n"),
            ),
        ]
    };
    let made = |files: Vec<(String, String)>| async move {
        let borrowed: Vec<(&str, &str)> = files
            .iter()
            .map(|(at, text)| (at.as_str(), text.as_str()))
            .collect();
        project(&borrowed).await
    };
    // Two declarations of one module that differ only in what they come to for doc
    // tests are one module, the stronger of the two winning, in either order; of two
    // not evaluated, the reason does not hang on the order either.
    let mut reasons = Vec::new();
    for decls in [
        "#[cfg(doc)]\nmod both;\n#[cfg(not(doc))]\nmod both;\n#[cfg(feature = \"a\")]\nmod uneval;\n#[cfg(feature = \"b\")]\nmod uneval;\n",
        "#[cfg(not(doc))]\nmod both;\n#[cfg(doc)]\nmod both;\n#[cfg(feature = \"b\")]\nmod uneval;\n#[cfg(feature = \"a\")]\nmod uneval;\n",
    ] {
        let dir = made(files(lib(decls), PACKAGE)).await;
        let r = dir.path();
        assert_eq!(there(r, "src/lib.rs::f#1").await, "\nx();", "{decls}");
        assert_eq!(there(r, "src/both.rs::f#1").await, "\nx();", "{decls}");
        let why = why_untold(r, "src/uneval.rs::f#1").await;
        assert!(why.contains("not evaluated"), "{decls}: {why}");
        reasons.push(why);
        for name in [
            "src/bin_only.rs::f#1",
            "tests/it.rs::f#1",
            "examples/ex.rs::f#1",
            "src/under_test.rs::f#1",
        ] {
            let why = why_untold(r, name).await;
            assert!(why.contains("cargo runs no doc test"), "{name}: {why}");
        }
    }
    assert_eq!(reasons[0], reasons[1]);
    let decls = "#[cfg(doc)]\nmod both;\n";
    // `doctest = false`: cargo runs none of the library's.
    let dir = made(files(
        lib(decls),
        &format!("{PACKAGE}[lib]\ndoctest = false\n"),
    ))
    .await;
    let why = why_untold(dir.path(), "src/lib.rs::f#1").await;
    assert!(why.contains("cargo runs no doc test"), "{why}");
    // Its tree cut at its bounds changes nothing: such a library runs none of them.
    let asks: SpaceAsks = [(n("src/lib.rs::f#1"), BTreeSet::from([Comparison::Bytes]))]
        .into_iter()
        .collect();
    let cut = RustTestSpace::new(dir.path().to_path_buf())
        .with_tree_bounds(1, u64::MAX)
        .resolve(&asks)
        .await
        .unwrap();
    match cut[&n("src/lib.rs::f#1")].state(&Comparison::Bytes) {
        ArtifactState::Unknown(Untold::Said(why)) => {
            assert!(why.as_str().contains("cargo runs no doc test"), "{why}");
        }
        other => panic!("{other:?}"),
    }
    // A `doctest` that is no boolean: whether cargo runs them cannot be told; it is no
    // part of the project left unread, so a test function reads as it did.
    let plain = made(files(lib(decls), PACKAGE)).await;
    let dir = made(files(
        lib(decls),
        &format!("{PACKAGE}[lib]\ndoctest = \"yes\"\n"),
    ))
    .await;
    let why = why_untold(dir.path(), "src/lib.rs::f#1").await;
    assert!(why.contains("cannot be told"), "{why}");
    assert!(why.contains("no boolean"), "{why}");
    assert_eq!(
        there(dir.path(), "src/lib.rs::tests::t").await,
        there(plain.path(), "src/lib.rs::tests::t").await
    );
    // A file in no crate read, while some of the project could not be read.
    let dir = project(&[
        (
            "Cargo.toml",
            &format!("[workspace]\nmembers = [\"c/**\"]\n{PACKAGE}"),
        ),
        ("src/lib.rs", "pub fn code() {}\n"),
        ("src/stray.rs", &doc),
    ])
    .await;
    let why = why_untold(dir.path(), "src/stray.rs::f#1").await;
    assert!(why.contains("could not be read"), "{why}");
    // The listing names each of them, whatever compiles the file.
    let path: RelPath = "src/bin_only.rs".parse().unwrap();
    match tests_of(&path, &doc, &Trusted::known()).unwrap() {
        FileTests::Whole(found) => assert!(
            matches!(found.as_slice(), [ListedTest::Named(name)] if name.as_str() == "src/bin_only.rs::f#1")
        ),
        FileTests::MayHoldMore { why, .. } => panic!("{}", why.said),
    }
}
