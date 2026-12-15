---
title: Adopt whyshelf in a project that exists
weight: 7
---

This page explains how to put whyshelf on a project that already has code, tests and written rules. It says what you bring in, what you get, and where the limit is. The steps are in a guide that the `whyshelf` command prints.

A *book* is one kind of document that a project declares, such as a requirement. A *shelf* is the set of books and documents declared in a project. An *approval* is a record that a person read a document and decided it holds. A document is *stale* when something it stood on has changed since its approval.

## Get the steps

Run this in the root of your project:

```sh
whyshelf guide adopt | jq -r .text
```

The text has the declaration of two books and the lines that write the documents. When a coding agent does the work, give it the same line.

The topic `adopt` comes with the release after 0.4.0. To see the topics that your version has, run `whyshelf guide --help`.

## What you bring in

You bring in only what holds today. Writing the documents approves nothing: each starts pending, and a person reads it before approving. A release, a merge or the conclusion of an agent is no approval.

Your project fits one of two cases.

- **A spec file exists.** Other tools may read the file, so whyshelf does not change it. You write one requirement for each requirement of the spec. Each requirement links to the file by its path. The document holds a title and says where in the file the requirement is. It does not copy the spec.
- **The rules sit in many places.** You find them in a README, a changelog, design notes, tags, merged pull requests and issues. You write one requirement for each rule that holds today. A commit or a pull request is evidence, so the requirement says in a field where you read the rule. If no record says why a rule holds, the document says so and gives no made-up reason.

You start from two books: the requirements, and the verifications that name the tests which check them. You add a book of findings or decisions later, when you learn why a rule holds.

## What you get

Once a person has approved the documents, whyshelf tells you what to read again.

- When a test or a spec file changes, you see which requirements need a new look.
- A list shows each requirement that no test checks, and each test that no verification names.
- A gap a project means to keep is left listed under a cover at warn, or its document is deprecated or retired. A cover of a link into a book with a `where` takes only the documents whose fields hold its values. A cover of a link to artifacts takes only what its selection takes.

## The limit

A requirement that names a whole file goes stale on any edit of that file. A document cannot yet name a part of a file. As a result, a change to one section of a spec makes every requirement that names the file need a new look. Do not copy the spec into the documents to avoid this: the copy would drift from the file.

## Next

After the documents exist, the guide `whyshelf guide after-change | jq -r .text` says what to do when a change makes approvals stale. [Ways past the gate](../gate) says what the gate checks in CI.
