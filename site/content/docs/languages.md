---
title: Supported languages
weight: 5
---

This page says what a document can stand on in each language, and what to do when your language is missing.

A document stands on *artifacts*: things of the project outside the documents, such as a test or a file. It names each artifact in a *space*, a kind of name that whyshelf knows how to read. An *approval* is a record that a person read a document and decided it holds. When an artifact changes, each document with a `depends` link to it goes stale: its approval no longer holds.

## Spaces by language

whyshelf reads the tests from the source and runs no program. It reads Rust items from the docs that `cargo doc` builds: build them before you check.

| What you name | Space | A name | What makes the document stale |
|---|---|---|---|
| A public Rust item | `rust-item` | `notes::Store::save` | With the preset `rustdoc-promise`, an edit of its declaration or its docs. With the preset `rustdoc`, its presence alone counts. |
| A Rust test | `rust-test` | `tests/notes.rs::saves_whole` | An edit of that test, of the items beside it in its test part, or of a test-only module or included file it uses. An edit of the code under test does not count. |
| A Rust doc test | `rust-test` | `src/lib.rs::Notes::save#1` | An edit of its code or of its info string. The prose around it does not count. |
| A JavaScript or TypeScript test | `js-test` | `tests/cart.test.ts::Cart::adds an item` | An edit of that test, or of what runs with it: the hooks and helpers of its file, the files of the test side it loads (by their name or directory, such as `test-utils.ts` or `__mocks__/`), and the manual mocks of what it mocks. Another test of the file does not count. |
| A Python test | `py-test` | `tests/test_cart.py::TestCart::test_adds` | An edit of that test, or of what runs with it: the context of its file and its classes, the classes of the project its class builds on, the fixtures it asks for wherever pytest finds them (such as a `conftest.py` in a directory that holds it), and the test modules it imports. Its docstring and the other tests of the file do not count. |

A *book* is one kind of document that a project declares, such as a verification. In `.whyshelf/books.toml`, a link to tests takes the *preset* of its space, a short name for the usual settings of a link: `test` for Rust tests, `js-test`, and `py-test`. In the templates `sample`, `qa-first`, and `experiment`, the book `verification` names tests under its link `cases`.

Each space has a page in the reference with its rules and its known limits: `whyshelf_infra::shelf::artifact::rust_item`, `rust_test`, `js_test` and `py_test`. The manual's section [Links to artifacts]({{< reference-url >}}#links-to-artifacts-things-outside-the-documents) points to them.

## Any language: name the whole file

The space `file` names a file of the project by its path, and compares the file whole. A test in a language with no space of its own can therefore stand only as a file today.

The cost: any edit of the file's code makes stale every document that names the file, whatever test in it the document stands on.

The templates `sample`, `qa-first` and `experiment` give the book `verification` a link `tests` for such files. A verification names the file under `tests`:

```yaml
tests: ["spec/cart_spec.rb"]
```

The link `tests` compares the lines of the file with their white space collapsed, and leaves out blank lines and the lines that start with a prefix of its `ignore`. In `.whyshelf/books.toml`, set `ignore` on the link `tests` of the book `verification` to the line comment of your language, such as `ignore = ["#"]` for Ruby. It holds for every file the link names: in Rust, `#` would also drop attributes. Run `whyshelf guide tests | jq -r .text` to read how a verification names its tests.

## Known limits of the space `py-test`

The space `py-test` has these known limits. Each has an open issue, and the [changelog](https://github.com/ynishi/whyshelf/blob/main/CHANGELOG.md) says which release holds a fix.

- A class whose base sets `__test__ = False` reads as no test class, and its tests as absent, even when code that whyshelf does not read sets `__test__` again, such as a `conftest.py`, a plugin, or a `monkeypatch`. pytest then runs those tests ([#453](https://github.com/ynishi/whyshelf/issues/453)).
- A `unittest` test case whose `__init__` or `__new__` does not take the name of a method reads as a test class, and its tests as there, though pytest fails to collect it and runs none of them ([#456](https://github.com/ynishi/whyshelf/issues/456)).
- A class with no test of its own whose base is a `unittest` test case bound by an assignment (`Cases = OrderCases`) or bound twice reads as no test class. Its tests read as absent, though pytest runs them ([#458](https://github.com/ynishi/whyshelf/issues/458)).
- A test that a `unittest` test case of a library defines reads as absent where a class of your project takes it, or where a test file imports that test case. pytest runs it. A class nested in a class whose base is such a test case, where that class's name starts with `Test` or the class defines tests of its own, reads as a test class, and its tests as there, though pytest collects none of them ([#459](https://github.com/ynishi/whyshelf/issues/459)).
- A class that sets `__test__ = True` reads as no test class when its name does not start with `Test` and no base makes it a test case. Its tests read as absent, though pytest collects it ([#460](https://github.com/ynishi/whyshelf/issues/460)).
- A test class that takes its `__init__` or `__new__` from a base that is not a `unittest` test case reads as a test class, and its tests as there. pytest skips such a class and runs none of its tests ([#461](https://github.com/ynishi/whyshelf/issues/461)).
- A test function that a decorator switches off, or turns into something that is not callable, reads as there, though pytest runs no such test ([#462](https://github.com/ynishi/whyshelf/issues/462)).
- A class whose name starts with `test` in lower case, nested in a `unittest` test case, reads as no test, and a test through it as absent, though pytest collects it ([#472](https://github.com/ynishi/whyshelf/issues/472)).
- A `unittest` test case that a test class imports in its own body reads as nothing there, and its tests as absent, though pytest collects that test case in the class and runs its tests ([#464](https://github.com/ynishi/whyshelf/issues/464)).
- A later statement can replace the name of a test class: a class of the same name, an assignment, a `def`, a `del` or an `import`. The replaced class still reads as a test class, and its tests as there, though pytest collects none of them. This holds unless a `from … import` of the name can be the last binding when the module finishes. Then whyshelf reads the import, and the class still counts as a test class for the text of the other tests in its file ([#474](https://github.com/ynishi/whyshelf/issues/474)).

## A known limit of the space `js-test`

The space `js-test` reads a helper that a test imports through an alias of the compiler or of the runner as a package, so it does not hold the helper. Such aliases include the `paths` or `baseUrl` of `tsconfig.json`, Vitest's `resolve.alias`, and Jest's `moduleNameMapper`. An edit of such a helper leaves an approval fresh ([#308](https://github.com/ynishi/whyshelf/issues/308)). An import by a relative path holds the helper.

## Parts of a file

A document can also stand on one part of a file instead of the whole file. The sections of a Markdown file are named by the file and the headings that lead to them, outermost first: a section runs to the next heading of its own level or a higher one, and holds the sections under it. An edit of that section makes the document stale, and an edit elsewhere in the file does not.

The other formats of data files, such as TOML, JSON, JSON lines and YAML, have a place in the table of formats, where each has its word and its endings. whyshelf does not read them yet: a declaration that names one is refused, with the reason. The reference page `whyshelf_infra::shelf::artifact::part` lists each format with an example name, and `whyshelf_infra::shelf::artifact::md_section` has the rules for the sections of a Markdown file.

## A language you need is missing

Open an issue with the form *A language for tests*, from the [new issue page](https://github.com/ynishi/whyshelf/issues/new/choose) of the repository. The form asks for the language and its test runner, how a test file looks, how it loads other files, where fixtures and helpers live, and what your project does today. Until a space for your language exists, name its test files whole under `tests`, as the preceding section shows.

Two open issues ask for spaces that reach past tests:

- named items of source files, such as a function or a type, in Rust (private ones too) and in other languages, read from the source without a build ([#251](https://github.com/ynishi/whyshelf/issues/251));
- named parts of the other data files, such as a key or a table, not the whole file ([#298](https://github.com/ynishi/whyshelf/issues/298)).

The [roadmap](../roadmap) says where they stand.
