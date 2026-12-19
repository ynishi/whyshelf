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
| No change passes the gate unnoticed. | The gate fails for an edit under an approval, a deleted approval, a missing book directory, and a link to no document. A project can declare who may commit a record under which name, and the gate checks who committed each approval ([#269](https://github.com/ynishi/whyshelf/issues/269)). A project can have `check` list, for each *pending* document (one that waits for approval), the most related approved documents that it neither links to nor names as unrelated. It can also make such a document fail the check ([#324](https://github.com/ynishi/whyshelf/issues/324)). A tested list of the known ways past the gate ([Ways past the gate](../gate)). | A JavaScript or TypeScript test holds a helper that it loads through an alias the project declares. Today an edit of such a helper leaves the approval as it was ([#308](https://github.com/ynishi/whyshelf/issues/308)). Each new way past the gate that someone finds joins the list first ([Report a new way](../gate#report-a-new-way)). |
| The gate stays quiet when nothing an approval stood on changed. | An approval pins one Rust item or one test, not the whole file. A test in JavaScript, TypeScript, or Python holds its context and its helpers, and a Python test class may build on a base class of the project ([#259](https://github.com/ynishi/whyshelf/issues/259), [#262](https://github.com/ynishi/whyshelf/issues/262)). A Rust test holds a module by its place in the tree of its target, and doc tests are names ([#242](https://github.com/ynishi/whyshelf/issues/242), [#207](https://github.com/ynishi/whyshelf/issues/207)). A section of a Markdown file, named by its headings, can be pinned ([#315](https://github.com/ynishi/whyshelf/issues/315)). The other formats of data files have a place in a table of formats, where a declaration that names one is refused until it is read ([#316](https://github.com/ynishi/whyshelf/issues/316)). | Named items of source files, such as a function or a type, in Rust (private ones too) and in other languages, read from the source without a build ([#251](https://github.com/ynishi/whyshelf/issues/251)). Named parts of the other data files, such as a key or a table, once a decision says how to name them ([#298](https://github.com/ynishi/whyshelf/issues/298)). |
| Approving again costs little. | `whyshelf stale` shows where each cause starts. You can declare that an edit keeps the meaning. The answer of `judge approve --stale` and `--pending` counts what it approved, and why ([#301](https://github.com/ynishi/whyshelf/issues/301)). The notices of `check` that a command settles carry that command ([#317](https://github.com/ynishi/whyshelf/issues/317)). A project can declare that a name with nothing there fails the check, with a strength and no time ([#326](https://github.com/ynishi/whyshelf/issues/326)). A change to approved documents can be declared as one unit, with a judgement for each document below it ([#355](https://github.com/ynishi/whyshelf/issues/355)). | The counts of `judge approve` and the commands in the notices are single cases of a direction under study: what you can do next, from any answer ([#303](https://github.com/ynishi/whyshelf/issues/303)). Whether a fact written in more than one document can have one place, with a copy that differs told, waits on a decision ([#299](https://github.com/ynishi/whyshelf/issues/299)). A view of what changed under an approval for tests and Rust items, whose text whyshelf does not store, has no issue yet. |
| A project that exists can adopt whyshelf. | Templates start a new project. Schemas and a reference page for the files a project writes, so that your own script can bring documents in ([File formats](../file-formats), [#273](https://github.com/ynishi/whyshelf/issues/273)). A guide for adoption, which the command prints ([Adopt whyshelf](../adopt), [#264](https://github.com/ynishi/whyshelf/issues/264)). | Later, reading documents where they are, in the form they have ([#250](https://github.com/ynishi/whyshelf/issues/250)). |
| The answer reaches the pull request. | Every command answers in JSON. `whyshelf gate` also answers in words, with the command that settles each approval that no longer holds. On GitHub, the step `ynishi/whyshelf@v<version>` runs the gate and writes that answer to the job summary ([#270](https://github.com/ynishi/whyshelf/issues/270)). | What you can do next, in every answer, is under study ([#303](https://github.com/ynishi/whyshelf/issues/303)). |

## The direction of releases

This section names no dates and promises no release. A milestone on GitHub lists the work of each planned release, and the [changelog](https://github.com/ynishi/whyshelf/blob/main/CHANGELOG.md) says what each past release brought.

1. The next release is about reconsidering a document that others stand on, such as a concept or a decision of design. After its approval, people and agents keep building on it. They absorb each mismatch with an edit that keeps the meaning or an approval made again, until a change costs too much. The release also works on keeping the gate quiet: when an approval pins a whole file, an edit to another part of that file makes it stale. Many such alarms teach people to approve again without reading. And it closes a way for a change to go unnoticed: an edit of a test helper that a test loads through an alias. Its work is in [its milestone](https://github.com/ynishi/whyshelf/milestone/4).
   - Signals that a document needs reconsidering, worked out from the [ledger](../file-formats), the links, and the tags. A *tag* is a word from a list the project declares, and says what a document is about. The same shelf gives the same answer, and no model takes part ([#358](https://github.com/ynishi/whyshelf/issues/358)).
   - whyshelf can show a fresh document as possibly overtaken: a later approved document under one of its tags neither links to it nor replaces it. It does not fail the check ([#325](https://github.com/ynishi/whyshelf/issues/325)).
   - `doctor` adds up the approvals made again of the documents below a document. It leaves out a run that approves again more than a declared share of the shelf, and names the documents that reach a threshold the project declares ([#359](https://github.com/ynishi/whyshelf/issues/359)).
   - A field whose value is a condition that `check` evaluates, so a decision says when to reconsider it ([#361](https://github.com/ynishi/whyshelf/issues/361)).
   - A change declared as one unit can stay open for a stated time. Until then, a document made stale only by that change is counted and does not fail the gate ([#356](https://github.com/ynishi/whyshelf/issues/356)).
   - A person can declare two approved documents unrelated. The declaration holds while both stand as they were ([#421](https://github.com/ynishi/whyshelf/issues/421)).
   - A JavaScript or TypeScript test holds a helper that it loads through an alias the project declares ([#308](https://github.com/ynishi/whyshelf/issues/308)). An *interpretation version* numbers the rules by which whyshelf reads a test. With that change, the first one of `js-test` is removed ([#286](https://github.com/ynishi/whyshelf/issues/286)).
   - Named items of source files, such as a function or a type, in Rust (private ones too) and in other languages, read from the source without a build ([#251](https://github.com/ynishi/whyshelf/issues/251)).
2. After it comes more work on keeping the gate quiet, so that an approval pins only the named part it stood on.
   - Named parts of the other data files, such as a key or a table, once a decision says how to name them ([#298](https://github.com/ynishi/whyshelf/issues/298)).
   - The first interpretation version of `rust-test` is removed when its time comes ([#267](https://github.com/ynishi/whyshelf/issues/267)).
3. Under study, in no release yet: what you can do next from any answer ([#303](https://github.com/ynishi/whyshelf/issues/303)), whose survey and table of situations and intents are done ([#327](https://github.com/ynishi/whyshelf/issues/327)), and reading documents where they are ([#250](https://github.com/ynishi/whyshelf/issues/250)).
4. A decision, which comes with no release because a release is a version of the code: whether a fact written in more than one document can have one place ([#299](https://github.com/ynishi/whyshelf/issues/299)).

A fix of a defect goes into any release, and a defect that breaks the promise goes out in a release of its own. The order can change. The [open issues](https://github.com/ynishi/whyshelf/issues) show what is in progress.

## What whyshelf leaves out

whyshelf leaves these out on purpose.

- **Test results.** whyshelf tells you whether what you approved is still there. It does not judge whether it is true.
- **A server that runs beside the checkout.** The command line answers from the files as they are now, with no setup.
- **Procedures for agents to follow.** You declare a rule and whyshelf checks it. No procedure has to ask an agent to obey.
