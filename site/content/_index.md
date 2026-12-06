---
title: whyshelf
layout: hextra-home
---

{{< hextra/hero-badge link="https://github.com/ynishi/whyshelf/blob/main/CHANGELOG.md" >}}
  Latest release: see the changelog
{{< /hextra/hero-badge >}}

<div class="hx:mt-6 hx:mb-6">
{{< hextra/hero-headline >}}
  Keep the reasons behind your code, and know when they stop holding.
{{< /hextra/hero-headline >}}
</div>

<div class="hx:mb-12">
{{< hextra/hero-subtitle >}}
  whyshelf keeps findings, requirements, decisions and verifications as Markdown files. It links them to the files, Rust items and tests they stand on. A person approves a document and gives a reason; whyshelf records what the document stood on. On every read, it tells you whether each approval still holds. It suits projects where AI agents write the code.
{{< /hextra/hero-subtitle >}}
</div>

<div class="hx:mb-6">
{{< hextra/hero-button text="Get started" link="docs/getting-started/quickstart" >}}
</div>

Install it with Cargo:

```sh
cargo install whyshelf-cli
```

## What it does

Declare the kinds of document your project keeps. whyshelf checks them, links them, and holds every approval to what it saw.

{{< hextra/feature-grid >}}
  {{< hextra/feature-card
    title="Books you declare"
    subtitle="Each kind of document is a book. The declaration, `.whyshelf/books.toml`, gives a book a directory, a document ID format, fields, and links. Start from a template."
  >}}
  {{< hextra/feature-card
    title="Links to what they stand on"
    subtitle="Documents link to each other, and to files, public Rust items and test functions. When the target of a `depends` link changes, the document goes stale: its approval no longer holds. An `informs` link does not."
  >}}
  {{< hextra/feature-card
    title="Approvals that pin"
    subtitle="A person approves a document and gives a reason. whyshelf writes the record to the ledger, `.whyshelf/ledger/`. The record saves content hashes of everything the document stood on."
  >}}
  {{< hextra/feature-card
    title="Stale, with the cause"
    subtitle="Edit a requirement and `whyshelf stale` shows what no longer holds and where it starts. What the requirement stands on stays fresh."
  >}}
  {{< hextra/feature-card
    title="Coverage gaps"
    subtitle="A link may declare a cover: you expect the link to reach every document of its target book. A gap makes `whyshelf check` fail or print a warning."
  >}}
  {{< hextra/feature-card
    title="A gate for CI"
    subtitle="One command line fails the build when an approval no longer holds. Every command answers in JSON, for people and for agents."
  >}}
{{< /hextra/feature-grid >}}

## Approval states

whyshelf works out the state of each approval again on every read and never stores it. An approval is in one of four states.

- A document is *fresh* when its approval still holds.
- A document is *stale* when something it stood on changed.
- A document turns *expired* when it passes its `--until` date.
- A document turns *broken* when something it stood on disappears or no longer stands.

## Try it on a sample project

Run these in the root of any project. `whyshelf init` does not overwrite existing files and approves nothing.

```sh
whyshelf init --template sample
whyshelf check
whyshelf trace V-1
whyshelf judge approve --pending F-1 V-1 --reason "read, and it holds"
whyshelf status
```

The [quickstart](docs/getting-started/quickstart) explains each step and ends with an edit that makes a document stale.

## In CI

Run this on pull requests and on the main branch:

```sh
whyshelf gate --since "$(git merge-base origin/main HEAD)"
```

On GitHub, the step `ynishi/whyshelf@v<version>` runs it on every pull request and writes the answer in words to the job summary.

It fails in any of these cases:

- whyshelf cannot use the declaration.
- A cover has a gap that you configured as an error.
- A file is not in the form that `whyshelf fmt` writes.
- An approval no longer holds.
- The change deletes or rewrites a record of the ledger.
- The change reaches a document outside the documents it names.
