---
title: Roadmap
weight: 3
---

This page says what whyshelf sets out to do, what comes next, and what it leaves out. The plan changes as work lands. The [direction issue](https://github.com/ynishi/whyshelf/issues/271) holds its current state.

## The problem whyshelf solves

A project agrees on something: a requirement, a decision, or a way to check it. Later the code, the tests, or the documents change. Nobody can tell at low cost whether the project still has what it agreed on.

AI agents make this harder. An agent changes code, tests, and specifications together, faster than a person reads. An agent can rewrite a test to agree with the code, and the build stays green.

## The promise

What a person approved does not change unnoticed, and approving it again costs little.

whyshelf keeps this promise with approvals. An *approval* is a record that a person read a document and decided it holds. The record pins the content of everything the document stood on. A document is *stale* when something it stood on has changed since its approval. whyshelf works this out again on every read.

The *gate* is the command `whyshelf gate`: it fails a build in CI when an approval no longer holds.

## Five conditions for the promise

The promise needs all five conditions. Each row names what whyshelf does today and the work that remains.

| Condition | Today | Next |
|---|---|---|
| No change passes the gate unnoticed. | The gate fails for an edit under an approval, a deleted approval, a missing book directory, and a link to no document. A project can declare who may commit a record under which name, and the gate checks who committed each approval ([#269](https://github.com/ynishi/whyshelf/issues/269)). A tested list of the known ways past the gate ([Ways past the gate](../gate)). | Each new way past the gate that someone finds joins the list first ([Report a new way](../gate#report-a-new-way)). |
| The gate stays quiet when nothing an approval stood on changed. | An approval pins one Rust item or one test, not the whole file. A test in JavaScript, TypeScript, or Python holds its context and its helpers, and a Python test class may build on a base class of the project ([#259](https://github.com/ynishi/whyshelf/issues/259), [#262](https://github.com/ynishi/whyshelf/issues/262)). A Rust test holds a module by its place in the tree of its target, and doc tests are names ([#242](https://github.com/ynishi/whyshelf/issues/242), [#207](https://github.com/ynishi/whyshelf/issues/207)). A section of a Markdown file, named by its headings, can be pinned ([#315](https://github.com/ynishi/whyshelf/issues/315)). The other formats of data files have a place in a table of formats, where a declaration that names one is refused until it is read ([#316](https://github.com/ynishi/whyshelf/issues/316)). | Named items of source files, such as a function or a type, in Rust (private ones too) and in other languages, read from the source without a build ([#251](https://github.com/ynishi/whyshelf/issues/251)). Named parts of the other data files, such as a key or a table, once a decision says how to name them ([#298](https://github.com/ynishi/whyshelf/issues/298)). |
| Approving again costs little. | `whyshelf stale` shows where each cause starts. You can declare that an edit keeps the meaning. | The answer of `judge approve --stale` and `--pending` counts what it approved, and why ([#301](https://github.com/ynishi/whyshelf/issues/301)). Notices carry the commands that settle them, and one run settles those that need no decision ([#317](https://github.com/ynishi/whyshelf/issues/317)). Both are single cases of a direction under study: what you can do next, from any answer ([#303](https://github.com/ynishi/whyshelf/issues/303)). Later, a notice may fail the check after a strength or a time a project sets ([#300](https://github.com/ynishi/whyshelf/issues/300)). Whether a fact written in more than one document can have one place, with a copy that differs told, waits on a decision ([#299](https://github.com/ynishi/whyshelf/issues/299)). A view of what changed under an approval for tests and Rust items, whose text whyshelf does not store, has no issue yet. |
| A project that exists can adopt whyshelf. | Templates start a new project. | Schemas and a reference page for the files a project writes, so that your own script can bring documents in ([#273](https://github.com/ynishi/whyshelf/issues/273)). A guide for adoption ([#264](https://github.com/ynishi/whyshelf/issues/264)). Later, reading documents where they are, in the form they have ([#250](https://github.com/ynishi/whyshelf/issues/250)). |
| The answer reaches the pull request. | Every command answers in JSON. `whyshelf gate` also answers in words, with the command that settles each approval that no longer holds. On GitHub, the step `ynishi/whyshelf@v<version>` runs the gate and writes that answer to the job summary ([#270](https://github.com/ynishi/whyshelf/issues/270)). | What you can do next, in every answer, is under study ([#303](https://github.com/ynishi/whyshelf/issues/303)). |

## The direction of releases

This section names no dates and promises no release. A milestone on GitHub lists the work of each planned release.

1. The next release is about a project that exists: it can adopt whyshelf and keep using it. Its work is in [its milestone](https://github.com/ynishi/whyshelf/milestone/1). It holds the schemas and the reference page ([#273](https://github.com/ynishi/whyshelf/issues/273)), the guide for adoption ([#264](https://github.com/ynishi/whyshelf/issues/264)), and templates that keep the parts they share once in the source ([#241](https://github.com/ynishi/whyshelf/issues/241)). Approving again costs less: the answer of `judge approve --stale` and `--pending` counts what it approved ([#301](https://github.com/ynishi/whyshelf/issues/301)), and notices carry the commands that settle them, with one run for those that need no decision ([#317](https://github.com/ynishi/whyshelf/issues/317)). An approval can pin one section of a Markdown file, named by its headings ([#315](https://github.com/ynishi/whyshelf/issues/315)), and the other formats of data files have a place in a table of formats ([#316](https://github.com/ynishi/whyshelf/issues/316)). It settles one decision: whether a fact written in more than one document can have one place ([#299](https://github.com/ynishi/whyshelf/issues/299)). A workflow builds each release and attaches the binaries ([#310](https://github.com/ynishi/whyshelf/issues/310)).
2. Under study, in no release yet: named parts of other data files, such as a key or a table, together with named items of source files, such as a function or a type, in Rust (private ones too) and in other languages, read from the source without a build ([#298](https://github.com/ynishi/whyshelf/issues/298), [#251](https://github.com/ynishi/whyshelf/issues/251)), a strength or a time after which a notice fails the check ([#300](https://github.com/ynishi/whyshelf/issues/300)), what you can do next from any answer ([#303](https://github.com/ynishi/whyshelf/issues/303)), and reading documents where they are ([#250](https://github.com/ynishi/whyshelf/issues/250)).

A fix of a defect goes into any release, and a defect that breaks the promise goes out in a release of its own. The order can change. The [open issues](https://github.com/ynishi/whyshelf/issues) show what is in progress.

## What whyshelf leaves out

whyshelf leaves these out on purpose.

- **Test results.** whyshelf tells you whether what you approved is still there. It does not judge whether it is true.
- **A server that runs beside the checkout.** The command line answers from the files as they are now, with no setup.
- **Procedures for agents to follow.** You declare a rule and whyshelf checks it. No procedure has to ask an agent to obey.
