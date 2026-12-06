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

The *gate* is the set of commands that fail a build in CI when an approval no longer holds.

## Five conditions for the promise

The promise needs all five conditions. Each row names what whyshelf does today and the work that remains.

| Condition | Today | Next |
|---|---|---|
| No change passes the gate unnoticed. | The gate fails for an edit under an approval, a deleted approval, a missing book directory, and a link to no document. | One tested list of every known way past the gate ([#268](https://github.com/ynishi/whyshelf/issues/268)). A check of the name on an approval against the person who committed it ([#269](https://github.com/ynishi/whyshelf/issues/269)). |
| The gate stays quiet when nothing an approval stood on changed. | An approval pins one Rust item or one test function, not the whole file. | Finer units for tests ([#242](https://github.com/ynishi/whyshelf/issues/242), [#259](https://github.com/ynishi/whyshelf/issues/259), [#262](https://github.com/ynishi/whyshelf/issues/262), [#207](https://github.com/ynishi/whyshelf/issues/207)). Named items of source files in other languages, read without a build ([#251](https://github.com/ynishi/whyshelf/issues/251)). |
| Approving again costs little. | `whyshelf stale` shows where each cause starts. You can declare that an edit keeps the meaning. | A view of what changed under an approval, for files and items. This work has no issue yet. |
| A project that exists can adopt whyshelf. | Templates start a new project. | Schemas and a reference page for the files a project writes, so that your own script can bring documents in ([#273](https://github.com/ynishi/whyshelf/issues/273)). A guide for adoption ([#264](https://github.com/ynishi/whyshelf/issues/264)). Later, reading documents where they are, in the form they have ([#250](https://github.com/ynishi/whyshelf/issues/250)). |
| The answer reaches the pull request. | Every command answers in JSON. | A summary in words on the pull request, and a step for CI ([#270](https://github.com/ynishi/whyshelf/issues/270)). |

## The order of the work

1. Finer units for tests. This work is in progress.
2. The list of ways past the gate, and the check of who committed an approval.
3. Named items of source files, read without a build.
4. The schemas and the reference page for the files, the guide for adoption, and the summary on the pull request.
5. Reading documents kept in another form. This work waits until people bring documents in with their own scripts.

The order can change. The [open issues](https://github.com/ynishi/whyshelf/issues) show what is in progress.

## What whyshelf leaves out

whyshelf leaves these out on purpose.

- **Test results.** whyshelf tells you whether what you approved is still there. It does not judge whether it is true.
- **A server that runs beside the checkout.** The command line answers from the files as they are now, with no setup.
- **Procedures for agents to follow.** You declare a rule and whyshelf checks it. No procedure has to ask an agent to obey.
