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
| Approving again costs little. | `whyshelf stale` shows where each cause starts. You can declare that an edit keeps the meaning. The answer of `judge approve --stale` and `--pending` counts what it approved, and why ([#301](https://github.com/ynishi/whyshelf/issues/301)). The notices of `check` that a command settles carry that command ([#317](https://github.com/ynishi/whyshelf/issues/317)). A project can declare that a name with nothing there fails the check, with a strength and no time ([#326](https://github.com/ynishi/whyshelf/issues/326)). | The counts of `judge approve` and the commands in the notices are single cases of a direction under study: what you can do next, from any answer ([#303](https://github.com/ynishi/whyshelf/issues/303)). Whether a fact written in more than one document can have one place, with a copy that differs told, waits on a decision ([#299](https://github.com/ynishi/whyshelf/issues/299)). A view of what changed under an approval for tests and Rust items, whose text whyshelf does not store, has no issue yet. |
| A project that exists can adopt whyshelf. | Templates start a new project. Schemas and a reference page for the files a project writes, so that your own script can bring documents in ([File formats](../file-formats), [#273](https://github.com/ynishi/whyshelf/issues/273)). A guide for adoption, which the command prints ([Adopt whyshelf](../adopt), [#264](https://github.com/ynishi/whyshelf/issues/264)). | Later, reading documents where they are, in the form they have ([#250](https://github.com/ynishi/whyshelf/issues/250)). |
| The answer reaches the pull request. | Every command answers in JSON. `whyshelf gate` also answers in words, with the command that settles each approval that no longer holds. On GitHub, the step `ynishi/whyshelf@v<version>` runs the gate and writes that answer to the job summary ([#270](https://github.com/ynishi/whyshelf/issues/270)). | What you can do next, in every answer, is under study ([#303](https://github.com/ynishi/whyshelf/issues/303)). Its survey and its table of situations and intents come first ([#327](https://github.com/ynishi/whyshelf/issues/327)). |

## The direction of releases

This section names no dates and promises no release. A milestone on GitHub lists the work of each planned release.

1. The next release is about keeping the meaning of what was approved: a contradiction, and a change of direction. Its work is in [its milestone](https://github.com/ynishi/whyshelf/milestone/2). Today an approved document can be undone without an edit: a new document goes against it, nothing is stale, and the shelf says everything holds ([#321](https://github.com/ynishi/whyshelf/issues/321)). The release holds these parts.
   - A field of tags holds a set of words from a vocabulary the declaration lists. `status` selects by tag, and a book may require at least one tag ([#322](https://github.com/ynishi/whyshelf/issues/322)).
   - One command takes a document or a draft text and lists the approved documents it is most likely about. It ranks them by the tags, the words, and the artifacts they share, and gives the reason for each. It uses no model and no network, and a person or an agent decides ([#323](https://github.com/ynishi/whyshelf/issues/323)).
   - `status` and that command take a place, a file or an area of the project. They then list only the documents that stand on something that lives there. A place filters and never ranks. When whyshelf cannot tell where a name lives, the answer shows the name and the reason ([#420](https://github.com/ynishi/whyshelf/issues/420)).
   - `check` lists, for each pending document, the related approved documents that it neither links to nor names in a field as read and found unrelated. The project declares how many of the related documents `check` reads and which field names them. The notice carries the ways out in words: link to the old document, replace it, deprecate it, edit it and approve it again, or name it in the field. A project can make such a document fail the check ([#324](https://github.com/ynishi/whyshelf/issues/324)). `judge approve` shows the same list when it approves such a document, and where the list fails the check it does not approve it ([#425](https://github.com/ynishi/whyshelf/issues/425)). It does the same for a document that someone denied and nobody ever approved ([#430](https://github.com/ynishi/whyshelf/issues/430)).
   - `doctor` shows where to look first, from the links and the order of the approvals alone. It lists a document approved before documents that stand on it, the longest chains of links, the documents that the most documents name, and old documents with deep, wide parts of the shelf below them. Each is a list in an order with no threshold, and none fails the check ([#422](https://github.com/ynishi/whyshelf/issues/422)).
   - A project can declare a change to approved documents upstream as one unit. The unit lists the documents below it and records a judgement for each, with the name of who decided it ([#355](https://github.com/ynishi/whyshelf/issues/355)).
   - A covering link can expect only the documents that a field selects. A document it does not select is no gap ([#249](https://github.com/ynishi/whyshelf/issues/249)).
   - A project can set the strength of a name with nothing there to `error`, and the name then fails the check. The strength has no time ([#326](https://github.com/ynishi/whyshelf/issues/326)).
   - For what you can do next from any answer, a survey and a table of situations and intents come first. They change no code ([#327](https://github.com/ynishi/whyshelf/issues/327)).
   - Releases are cut by workflows that a person starts and approves. The command built for Linux, macOS, and Windows already comes with each release from its tag; the workflow that raises the version and publishes the crates runs once the settings kept outside the repository are in place ([#310](https://github.com/ynishi/whyshelf/issues/310)).
2. The release after it is about keeping the gate quiet. When an approval pins a whole file, an edit to another part of that file makes it stale. Many such alarms teach people to approve again without reading. An approval then pins only the named part it stood on. Its work is in [the list of milestones](https://github.com/ynishi/whyshelf/milestones).
   - Named items of source files, such as a function or a type, in Rust (private ones too) and in other languages, read from the source without a build ([#251](https://github.com/ynishi/whyshelf/issues/251)).
   - Named parts of the other data files, such as a key or a table, once a decision says how to name them ([#298](https://github.com/ynishi/whyshelf/issues/298)).
   - A test fails when a golden row of an interpretation version that a release shipped is edited or deleted. Each release records the rows it ships ([#287](https://github.com/ynishi/whyshelf/issues/287)).
   - The first interpretation version of `rust-test` and of `js-test` is removed when its time comes ([#267](https://github.com/ynishi/whyshelf/issues/267), [#286](https://github.com/ynishi/whyshelf/issues/286)).
3. The release after that is about reconsidering a document that others stand on, such as a concept or a decision of design. After its approval, people and agents keep building on it. They absorb each mismatch with an edit that keeps the meaning or an approval made again, until a change costs too much. Its work is in [its milestone](https://github.com/ynishi/whyshelf/milestone/4).
   - Signals that a document needs reconsidering, worked out from the [ledger](../file-formats), the links, and the tags. The same shelf gives the same answer, and no model takes part ([#358](https://github.com/ynishi/whyshelf/issues/358)).
   - whyshelf can show a fresh document as possibly overtaken: a later approved document under one of its tags neither links to it nor replaces it. It does not fail the check ([#325](https://github.com/ynishi/whyshelf/issues/325)).
   - `doctor` adds up the approvals made again of the documents below a document. It leaves out a run that approves again more than a declared share of the shelf, and names the documents that reach a threshold the project declares ([#359](https://github.com/ynishi/whyshelf/issues/359)).
   - A field whose value is a condition that `check` evaluates, so a decision says when to reconsider it ([#361](https://github.com/ynishi/whyshelf/issues/361)).
   - A change declared as one unit can stay open for a stated time. Until then, a document made stale only by that change is counted and does not fail the gate ([#356](https://github.com/ynishi/whyshelf/issues/356)).
4. Under study, in no release yet: what you can do next from any answer, past its survey and its table ([#303](https://github.com/ynishi/whyshelf/issues/303)), and reading documents where they are ([#250](https://github.com/ynishi/whyshelf/issues/250)).
5. A decision, which comes with no release because a release is a version of the code: whether a fact written in more than one document can have one place ([#299](https://github.com/ynishi/whyshelf/issues/299)).

A fix of a defect goes into any release, and a defect that breaks the promise goes out in a release of its own. The order can change. The [open issues](https://github.com/ynishi/whyshelf/issues) show what is in progress.

## What whyshelf leaves out

whyshelf leaves these out on purpose.

- **Test results.** whyshelf tells you whether what you approved is still there. It does not judge whether it is true.
- **A server that runs beside the checkout.** The command line answers from the files as they are now, with no setup.
- **Procedures for agents to follow.** You declare a rule and whyshelf checks it. No procedure has to ask an agent to obey.
