---
title: Quickstart
weight: 2
---

This page walks you through whyshelf on a sample project. You write a sample shelf, approve its documents, then edit one and see what stops holding.

A *book* is one kind of document that a project declares, such as a requirement. A *shelf* is the set of books and documents declared in a project. An *approval* is a record that a person read a document and decided it holds. whyshelf keeps approvals in the *ledger*, `.whyshelf/ledger/`. A document is *stale* when something it stood on has changed since its approval.

## Prerequisites

- Install the `whyshelf` command: see [Install](../install).
- Run every command in the root of a project.
- Set your name in `WHYSHELF_ACTOR`, or in `git config user.name`. whyshelf records this name on each approval and refuses to approve without one.

## Walk through a sample project

{{% steps %}}

### Write a sample shelf

```sh
whyshelf init --template sample
```

This creates the declaration, `.whyshelf/books.toml`, with four books: `finding`, `requirement`, `decision` and `verification`. It also writes one pending document of each, linked in one chain. A pending document has no approval yet. `init` writes over nothing and approves nothing.

### Check the shelf

```sh
whyshelf check
```

`whyshelf check` reads the declaration, the documents and the ledger. It finds nothing wrong and exits with status 0.

### Follow the chain

```sh
whyshelf trace V-1
```

`trace` shows the chain through one document. It goes from the verification `V-1` up to the finding `F-1`.

### Approve the documents

```sh
whyshelf judge approve --pending F-1 V-1 --reason "read, and it holds"
```

A `depends` link makes a document stale when its target changes. An `informs` link does not. This command approves `V-1` and the pending documents it reaches through `depends` links, `DEC-1` and `REQ-1`. It also approves `F-1`. You name `F-1` because `REQ-1` has an `informs` link to it, and an approval does not stand on an `informs` link. It approves the documents from the start of the chain down: `F-1`, `REQ-1`, `DEC-1`, `V-1`.

### Check the status

```sh
whyshelf status
```

Each of the four documents shows as approved and *fresh*: its approval still holds.

### Edit a document and see what goes stale

Edit `books/requirement/REQ-1.md`, then run:

```sh
whyshelf stale
```

`REQ-1` no longer holds. Neither do `DEC-1` and `V-1`, which have `depends` links to it, and `stale` says the cause starts at `REQ-1`. `F-1` still holds. A change makes stale what depends on the document you changed, and never what that document stands on.

{{% /steps %}}

## Where to go next

Use the built-in help to explore the commands. Run `whyshelf --help` to list them in the order of the work. Every command answers in JSON, so if you have `jq` installed, run `whyshelf guide | jq -r .text` to read each step with the commands to type.

To start from another template, use `whyshelf init --template <name>`. The `minimal` template is the default. The `qa-first` and `experiment` templates suit checks written before the decisions they check.

The manual on [docs.rs]({{< reference-url >}}) describes the model, the file formats and the command line in full.
