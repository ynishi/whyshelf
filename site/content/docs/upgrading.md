---
title: Upgrading
weight: 6
---

This page says what to do when a release of whyshelf raises an interpretation. You learn what the raises of `js-test`, `rust-test`, and `py-test` change and why, the steps to take in their order, and what an earlier release does with a ledger you migrated.

An *approval* is a record that a person read a document and decided it holds. It *pins* the hash of everything the document stood on. A document is *stale* when something it stood on has changed since its approval. An *interpretation* is the rule by which whyshelf makes a hash from a content, such as the text of a test. Each *space*, a kind of name a document can stand on, has an interpretation of its own.

When a release raises the interpretation of a space, the same content can give another hash. An approval whose pin gets another hash under the new interpretation reads as stale, with the cause `artifact_reinterpreted`, though nothing it stood on changed. A pin whose hash stays the same still holds. The *migration* raises each pin whose content did not change, so you approve again only what did.

## What the raises change

The raises described here take `js-test`, `rust-test`, and `py-test` to version 2 of their interpretation. The [changelog](https://github.com/ynishi/whyshelf/blob/main/CHANGELOG.md) says which release holds them: each release lists every raise under its heading `Interpretations`, with the exact entries.

### The space `js-test`

The space `js-test` names a JavaScript or TypeScript test by its file and its titles. The text of a test now holds what runs with it from the test side of the project: the hooks and helpers of its file, the files of the test side it loads, and the manual mocks of the modules it mocks. An edit of a hook, a helper, or a fixture file now makes the test stale. Almost every approval of the text of a test gets another hash, while an approval that compares `presence` keeps its own.

### The space `rust-test`

The space `rust-test` names a Rust test function by its file and its path. The text of a test holds the test-only modules it uses, and whyshelf now finds each such module by its place in the tree of its target, not by its file and path. The text changes in three cases: a test reaches two inline modules of one path, a module through a file that two targets compile, or a file that compiles both always and under test. whyshelf cannot tell a test whose newly held part reaches a module that it cannot read, or whose tree now passes its bounds. Doc tests are also names of the space now, such as `src/lib.rs::Notes::save#1`, and no earlier approval holds one.

### The space `py-test`

The space `py-test` names a Python test by its file, its classes, and its function. The text of a test changes in two cases. When a file defines two classes of one name, the text now comes from the class that Python keeps, not from both. When the body of a test class imports a fixture, the text now holds that fixture. Every other test that whyshelf finds under both versions keeps its hash.

The same release also corrects which tests whyshelf finds. A test that pytest never runs can now read as absent, and a test under a decorator that whyshelf cannot read can now read as unknown. The migration does not raise the pin of such a test. The changelog lists each case.

### Doc tests join the covers of `test` links

A *cover* of a link expects the link to reach every test of the files it selects. A cover of a link with the preset `test` now lists the doc tests of its files. A doc test that no document names is a gap, which fails `whyshelf check` where the strength of the cover is an error (the default). Name each doc test, or name the file whole where it is a *part*, a file that whyshelf cannot list whole.

## Upgrade in this order

{{% steps %}}

### Upgrade whyshelf, then migrate in one pull request

Install the new whyshelf on every machine of the team. Make the change of the CI step, the records of the migration, and the approvals made again one pull request, so that its gate runs the new release on a migrated ledger. Upgrade the machines of the team before that pull request merges, because an earlier release refuses a migrated ledger (see the section after these steps). On GitHub, the CI step is `ynishi/whyshelf@v<version>` with its input `version`.

### See what the migration would do

```sh
whyshelf judge reinterpret --dry-run
```

This run makes the same records as a run that writes, and writes none. The answer lists the pins it would raise, and each pin that stays stale under `kept_stale`, with why. It asks who acts as a run that writes does, as `whyshelf judge reinterpret --help` says under `--actor`.

### Run the migration

```sh
whyshelf judge reinterpret
```

It reads each pin of `js-test`, `rust-test`, or `py-test` under the interpretation before the raise, which the release keeps for this purpose, and raises each pin whose content did not change since the approval. For each approval it writes a record that raises the pins (a *declaration*) and, when it raises a space, a record of the hashes, written before the declaration. It does not write the approval again: who approved, why, and the expiry stay as they were. With nothing to raise it writes nothing. Name documents to migrate only their approvals (`whyshelf judge reinterpret <ref>...`); with none, it takes every approval that stands. Commit the new records under `.whyshelf/ledger/`.

### Read what stays stale, and approve it again

`whyshelf stale` lists the documents that stay stale, and `kept_stale` in the answer of the migration says why. `whyshelf diff V-1` names each pin that changed. whyshelf does not store the text of a test, so read the test and what it holds in Git since the approval. Then approve:

```sh
whyshelf diff V-1
whyshelf judge approve V-1 --reason "read the change, and it holds"
```

{{% /steps %}}

## What an earlier release does with a migrated ledger

An earlier release refuses it. Every command of an earlier release that reads the shelf stops with exit status 2. The error names the interpretation it does not know and asks you to install a newer whyshelf. Its `judge` also refuses to write while the ledger holds a record of the new kind `reinterpreted_hashes`. Do not edit the records by hand: install the newer whyshelf. A release from before this version check does not refuse such a ledger, and its `judge` writes beside records it cannot read; the manual's section on compatibility names those releases. Do not run one on your shelf.

The same holds without a migration once someone approves a pin of `js-test`, `rust-test`, or `py-test` with this whyshelf, a doc test among them. An earlier release refuses such a shelf too.

If you withdraw a declaration and no earlier whole one remains, its pins are of the version before the raise again: this whyshelf reads them as stale (`artifact_reinterpreted`), and an earlier release may answer them fresh.

## What the migration takes in unseen

The migration compares content under the interpretation before the raise, and that interpretation did not read all that the new one reads. A raised pin therefore holds, unseen, what the earlier interpretation did not read:

- for `js-test`, a helper or a hook;
- for `rust-test`, the other of two modules of one path, a module reached through a second target, or the part of a second compile;
- for `py-test`, a fixture that the body of a test class imports.

Where a document depends on such a part, read that part yourself.

## When a run stops halfway

`whyshelf judge reinterpret` writes two records for each approval whose space it raises. A run that stopped before it wrote both leaves one of them. `whyshelf check` warns of a declaration alone, and a record of hashes alone raises nothing. Run `whyshelf judge reinterpret` again: it writes a whole pair.

## Two branches that each migrated

When two branches each ran `whyshelf judge reinterpret` and then merge, the later raise applies. `whyshelf get <doc>` shows the earlier one as `superseded` under `settled`. When the content that the earlier branch raised is the one you mean, read it and approve it again.

## A project that declares who may commit

Where `.whyshelf/commits.toml` exists, its rule counts the new records as records of the kind `reinterpret`. Its rule must therefore let whoever commits them write records under the name of the actor: as its own name, or through `ran_for` with the kind `reinterpret`.

## A test of `py-test` that whyshelf cannot tell

You cannot approve a Python test whose holdings whyshelf now cannot tell until you resolve the cause: a base bound to nothing, classes Python cannot order, a module loaded by no literal, a file it cannot read, or a walk past its bound.

## Where to read more

The manual's section [Compatibility]({{< reference-url >}}#compatibility) describes the versions of an interpretation, the migration, and what an earlier release refuses.
