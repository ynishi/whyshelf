# Contributing

Conventions for changes to this repository, for humans and coding agents alike.
The disclosure policy in [PUBLIC_DEVELOPMENT.md](PUBLIC_DEVELOPMENT.md) outranks
this file.

This file states what the repository decides, and only that. What installed
tooling decides (a plugin's agents) travels with the tool and is not restated
here. What one setup decides (where a second checkout lives) binds nobody; where
a recipe here fixes such a choice, it is said as a fact about the recipe. Your
own setup goes where the tree does not track it — for Claude Code, a
`CLAUDE*.md` of your own, which `.gitignore` keeps out.

## The loop

```text
issue -> just worktree-new -> read the books the change touches -> design
      -> implement -> just rust-check -> write the books
      -> review locally (blind) -> judge approve -> just check -> commit
      -> git fetch origin -> just pre-push
      -> write the PR body to a file -> push / PR / merge
```

Each step is a section below. An agent pushes, opens and merges only through
the procedure of [Pull requests](#pull-requests).

## Issues

Assign at least one label when you open an issue. Start it from what it should
make possible, written apart from the means its text proposes (DEC-87).

| Label         | The change                                           |
| ------------- | ---------------------------------------------------- |
| `bug`         | behaviour contradicts what it promises               |
| `enhancement` | behaviour that does not exist yet                    |
| `refactor`    | behaviour unchanged                                  |
| `chore`       | production code untouched — CI, tests, tooling, docs |

### Milestones

A release is planned as a milestone named `v<version>`, and the milestone is the
list of the work of that release. The Roadmap page of the site gives the
direction of each release and links its milestone.

An issue goes on a milestone only when all of it is in that release. When only a
part is, split that part into an issue of its own first, and keep the original as
the umbrella, off the milestone (PUBLIC_DEVELOPMENT.md, "Role of each public
artifact"). A fix of a defect may join any milestone.

### A way past the gate

A change that could pass `whyshelf gate` while an approval no longer holds is
reported as a new entry of the list `ENTRIES` of the test `gate_scenarios`, the one
list of those ways. Add the entry first, with the answer the gate should give, so that its test fails;
then close it. A way the project leaves open is an entry that passes, with the
decision that says why. Rewrite the site's files by running
`cargo test -p whyshelf --test gate_scenarios` with the assignment
`whyshelf_test_support::bless::ASK`.

## Branches

Never work on `main`. One branch per issue, cut from `origin/main` after a fetch
and named `<type>/<slug>`. The type follows the label of the issue: `fix` for
`bug`, `feat` for `enhancement`, `refactor` for `refactor`, and for `chore`
either `chore` or, when the change is of the CI alone or of the documents
alone, the narrower `ci` or `docs`. No check refuses another type.

```bash
just worktree-new <type> <slug>
```

The recipe fetches, adds a worktree for a new `<type>/<slug>` branch cut from
`origin/main` in a directory `.gitignore` covers (the `Justfile` names it), and
runs `just branch-check` to verify the base. Run it from the main checkout, and
remove the worktree once the branch is merged. A branch in the checkout you
already have is equally fine; that choice is your setup's.

Each worktree builds into a `target` directory of its own, so builds in two
worktrees neither wait on each other's lock nor rebuild each other's crates;
one shared `CARGO_TARGET_DIR` would do both. A build directory is several
gigabytes, so keep the number of worktrees down:

```bash
just worktree-disk              # the size of each build directory
just worktree-remove <slug>     # once origin/main holds the branch
```

`worktree-disk` counts storage a directory clones from another in each, so its
sum is an upper bound. `worktree-remove` refuses a worktree on no branch, a
branch `origin/main` does not hold and a worktree with changes not committed;
it removes the worktree with its build directory, and then the branch. With
[cargo-shared-target](https://crates.io/crates/cargo-shared-target) installed
(optional, installed by hand; it is not in `mise.toml` because no check needs
it), `worktree-new` seeds the new `target` directory from the main
checkout's, so the first build reuses what was built there and shares the
storage where the filesystem allows it. Without it, the first build starts
from nothing. `cargo clean` empties a build directory that has grown.

## Verification

### Tools

The tools the recipes run besides the Rust toolchain (`rust-toolchain.toml`),
and their versions, are in `mise.toml`. Install [mise](https://mise.jdx.dev),
then run `mise install` at the root. That is the one setup command, and no
recipe installs anything. mise installs into its own data directory, shared by
every checkout, not into the repository.

`just` is one of those tools, so it is on your path only when mise is
activated in your shell or its shims directory is on your path; otherwise run
it as `mise exec -- just <recipe>`, or with a `just` of your own. Once a recipe
runs, it uses the declared versions either way.

`just check`, `just deny` and the `just site-*` recipes need mise: without it
they stop and say so. `just rust-check` needs only the Rust toolchain.

`just tools-check` says which declared tool is not installed; with tool names,
only those. The recipes run it first for what they need, and `just pre-push`
runs the site's before `check` starts. mise also reads a parent directory's
`mise.toml`, so in a worktree under `.worktrees/` the main checkout's
declaration is read too: a tool a branch removes from `mise.toml` is still
found on this machine, and only CI tells.

### The checks

`just check` is the definition of green, and CI runs it and nothing else. It
formats, lints with warnings denied, tests (the architecture rules in
`arch-lint.toml` and the doctests included), builds the documentation with
warnings denied (`just rust-doc`), runs `cargo deny`, and checks the
repository's own books (`just books`: `whyshelf check` is clean and no approval
is stale).

What to run on your own machine, and when. It is the same for a person and for
an agent, and each is a recipe, so nobody picks the steps by hand:

- After writing code and tests, before the books are approved: `just rust-check`.
  It makes the checks of the code that `just check` makes (format, clippy, the
  docs, the tests) and runs every step even when an earlier one fails, so one
  run shows every failure. `just check` often cannot pass at this stage: its
  last step, the gate on the books, fails while an approval the change made
  stale is not approved again.
- After the books are approved: `just check`, which is what CI runs.
- Before a push: `just pre-push`. It checks the branch and the commit messages,
  then runs the gates the change needs, as CI decides them (`just changes`):
  `just check` for a change outside the skip list, `just site-check` for a
  change the site depends on.

Report what was actually run. "I did not verify X" is a usable report; a green
claim resting on a recipe nobody ran is not.

### Snapshots of the answers

What each command writes is held whole by snapshots (DEC-170): for every
command, its help, its refusal of an option it does not know and an answer; and
the errors of chosen requests; each as its exit status, its standard output and
its standard error. They are the files under
`crates/whyshelf/tests/snapshots/`, taken by
`crates/whyshelf/tests/answer_snapshots.rs`, whose module docs say what each
snapshot replaces because it is not the same from one run to the next.

`just check` and `just rust-check` never write a snapshot: the recipe
`rust-test` runs the tests with `INSTA_UPDATE=no` unless you set it, so a
snapshot that differs, or one that is new, fails and the test prints the diff.
A change that changes what a command writes therefore changes a snapshot in
the same commit, or `just check`, and so CI, fails.

To accept the snapshots of a change, write them and read what changed:

```bash
INSTA_UPDATE=always cargo test -p whyshelf --test answer_snapshots
git diff -- crates/whyshelf/tests/snapshots/
```

([cargo-insta](https://crates.io/crates/cargo-insta)'s
`cargo insta test --review -p whyshelf --test answer_snapshots` does the same one
snapshot at a time; it is optional and not in `mise.toml`.)
A snapshot of a command that is gone fails the test until its file is
removed. Commit the snapshots with the change that made them.

A review reads every changed snapshot as part of the diff. A snapshot that
changes where the issue asked for no change of that command is a finding, as is
one that holds something that would not be the same on another machine (a path,
an identifier, a time).

## Commits

```text
<subject: what changed, one line>

<prose: the problem, why this fix and not the alternative, what it
cost. This is where the reasoning lives.>

Verified: <the recipes actually run, and their outcome>

Refs #<issue>
```

- No AI attribution of any kind — no `Co-Authored-By`, no "Generated with", no
  `Signed-off-by`. `just commit-msg-check` looks for them.
- `cargo fmt` output and clippy fixes go in their own commits, separate from
  behaviour changes.
- Update `CHANGELOG.md` under `## [Unreleased]` as its own commit.
- Never commit working notes, another checkout, or local agent state;
  `.gitignore` names them. If a commit needs `git add -f`, stop: something is
  filed wrong.

## Review

Review every change locally before it goes up, by a person or by an AI agent
other than the one that wrote it (REQ-13). Ask five questions of every diff:

1. Does it do what its issue asked?
2. May everything in it be published?
   ([PUBLIC_DEVELOPMENT.md](PUBLIC_DEVELOPMENT.md#agent-publication-check))
3. Are the comments beside the code still true?
4. Is every sentence of the books it touches true of the code (DEC-25)?
5. If it brings a new kind of fact, which one place of DEC-87 is it in, were the
   requirements and decisions of that place, with their rejected forms and
   revisit, read before the design, and changed first where it contradicts
   one, and does it keep no program's verdict on a content?

Review blind: give the reviewer the issue and the branch, not a summary of the
change, which keeps the review inside the summary. The reviewer starts from
whyshelf — `status`, `stale` and `check`, then `get` and `trace` of the documents
that name the issue (or, for a change of code alone, of the documents whose
`rustdoc`, `tests` or `cases` (whose names start with the path of the file)
name the changed files), and `get --approved` and `diff` of
the approved ones — follows their `rustdoc` items and `tests` into the code, and
reads the diff for what the documents did not lead to. This is the one place the
procedure is written.

Outside a pull request labelled `release`, the checks refuse a move of the
stamp of the records of shipped golden rows (`shipped/`), and so of the
workspace version, or of the rows they record: a pull request's run holds the
stamp and each owner's rows to its base's (`whyshelf_test_support::shipped`,
"The base"). That run is the pull request's own, so review still reads:

- a change of what holds it: the workflow `check` (`.github/workflows/check.yml`,
  which passes the base and must not set the act), `pr_labels` of
  `release-plz.toml` (read from the pull request's own tree to tell its act),
  `shipped.rs` and `shipped/tests.rs` of `whyshelf-test-support`, and the
  recipes of the Justfile that run the tests (`check`, `rust-test`) and
  `record-shipped`;
- a holder moved (the `held_by` of a record changed), which the checks allow for
  an owner retired or renamed: the test it names holds the record's rows as its
  table, and the owner was retired or renamed as
  [Interpretations](#interpretations-and-the-form-of-records) says;
- a label `release` on a pull request that is not release-plz's.

Say in the PR body who or what reviewed it, that it was blind, and what it found.

## Pull requests

A coding agent pushes the branch of its own change, opens its pull request and
merges that pull request into `main` only through one fixed procedure
(DEC-166). This section is the one statement of what the procedure confirms;
how a setup runs it is the setup's. It replaced a rule by which an agent handed
the push and the pull request to a person whatever the checks said: what
decides is what holds, not who types the command.

On its own open pull request the agent writes three things: the body, the
pushes and the merge. It writes nothing else there: no comment, no review, no
reply in a thread, no resolving of a thread, no dismissal, no hiding of a
comment. So everything else on the pull request is someone else's. Issues,
labels, comments anywhere but that pull request, and deleting a merged branch
are outside this rule.

Before each operation (a push, the opening, a change of the body, the merge),
the procedure confirms every gate below that applies to the operation, for
the commit the operation concerns.
If one does not hold, it stops and writes nothing to the remote.

1. **Checks.** `git fetch origin`, then `just pre-push` (`branch-check`,
   `commit-msg-check`, then the gates the branch's change needs, as CI decides
   them: `check`, `site-check`, or both) passed on that commit. A new commit (a
   fix, a later commit, a merge of `main`) is checked again. Neither command
   writes to anything remote, so being denied `git push` is no reason to skip
   them. Report the result.
2. **Review, tied to a commit.** The blind review of [Review](#review) was
   made, by a person or by an agent other than the author, of a commit the body
   names (the reviewed head). The commit going up is one of these:
   - the reviewed head;
   - the reviewed head followed only by merges of `main` with no conflict
     (merging again gives the same tree);
   - a commit whose range since the last reviewed head was itself reviewed
     blind.

   A merge resolved by hand, or a fix made after the review, needs a review of
   what changed since. Each setup decides which agent counts as other than the
   author; the least the repository asks is a run that did not write the change
   and was given only the issue and the branch.
3. **Findings settled.** Each finding was fixed and the fix reviewed under
   gate 2, or the reviewer who made it, or a person, accepted the author's
   answer. The author's own word settles nothing. An acceptance is in the
   reviewer's own output, or where a person wrote it. The procedure reads the
   reviewed heads (gate 2), the findings and each acceptance from there: the
   reviewer's own output, or the person's words, which the setup keeps where
   the author does not write. What the body says of them is for the reader.
4. **Publication.** The
   [agent publication check](PUBLIC_DEVELOPMENT.md#agent-publication-check)
   found nothing that blocks and left no redistribution question open.
5. **The body.** The PR body is a file outside the tree. It says what
   [Review](#review) asks for, the reviewed heads (gate 2) and how each finding
   was settled (gate 3). At the push and at the opening the procedure checks the
   file, and the pull request is opened with `--body-file <path>`. At the merge
   it checks the body as posted, which must equal the file.
6. **Records written for a person.** Every record the change adds to
   `.whyshelf/ledger/` that the agent wrote carries `ran_by`, naming the agent
   (DEC-91). The change runs from the merge-base of `origin/main` and the
   commit going up to that commit, the base `just pre-push` uses, so records
   that came in from `main` are not counted; each file it adds under
   `.whyshelf/ledger/` is read for `ran_by`.
   - A record with no `ran_by` reads as one its actor ran themselves. The push
     and the opening go on with it. The merge stops on it unless that person
     said so on the pull request, in a review thread or a comment that names
     the record ids and that the body points to. Under gate 7 that thread or
     comment blocks the merge until someone other than the agent resolves or
     hides it, and that act is the confirmation.
   - The setup supplies the name, outside the tree; nothing committed sets it
     (REQ-38). The agent runs `judge` only on the instruction, for that change,
     of the person it names, and the setup enforces that.
   - Records that carry `ran_by` are enough for the agent to merge; the person
     named is not waited for.
7. **Nothing on the pull request holds it back (the merge only).** Just before
   the merge, the procedure reads the pull request through the host and stops
   while it has any of these:

   | What blocks | What lifts it | The state the host keeps |
   | --- | --- | --- |
   | A review requesting changes: its author's latest review is "changes requested", and it is not dismissed | That author's later review that does not request changes, or a dismissal by someone other than the agent | The review's state |
   | A review submitted as "Comment" with a body, whenever posted, unless hidden | Hiding by someone other than the agent | The review's hidden (minimized) state |
   | A review thread that is not resolved | Resolving by someone other than the agent | The thread's resolved state |
   | A comment from an account the host does not mark as a bot or app, not hidden, whenever posted | Hiding (minimizing) by someone other than the agent | The comment's hidden (minimized) state |

   A later comment never lifts an earlier one, and a push lifts nothing. A
   state the procedure cannot read counts as blocking. The gate depends on no
   setting of the ruleset.

What the gates leave open:

- A change of only the files the recipe `changes` lists to skip runs no
  `check`, in `just pre-push` or in CI (below), so gate 1 does not say there
  that the books are clean: an approval that names such a file can go stale
  unseen.
- Which run is the author and which the reviewer, and where the reviewer's
  output is kept out of the author's reach (gates 2 and 3), are the setup's:
  a setup that reads only the body takes the author's word, which is less
  than gate 3 asks.
- After a merge of `main` with no conflict there is no new review (gate 2); CI
  on the merge result holds there.
- `ran_by` says who ran the command, not that the person named read the change.
  The confirmation of gate 6 is an act by someone other than the agent, not
  necessarily by the person named.
- "Someone other than the agent" (gates 6 and 7) holds only as far as the setup
  keeps the agent's writes on the pull request to the body, the pushes and the
  merge.
- When the person and the agent act under one account, the host lets nobody
  request changes on that account's own pull request. The person's objection
  reaches the agent as a thread, a comment or a "Comment" review, never as
  "request changes".
- A reviewing agent that writes on the pull request is someone other than the
  author agent: what it writes blocks, and what it resolves or hides is lifted,
  like anyone's.
- Comments from an account the host marks as a bot or app do not block. A
  reviewing agent's findings are held by gate 3, not by gate 7, so posting them
  from such an account is no way past.
- Every other comment blocks until it is hidden, whenever it was posted, an
  approving one included: someone other than the agent hides each before the
  merge.
- The host may offer no way to hide or dismiss a "Comment" review; it then
  blocks for good, and a person merges that pull request by hand.
- The states are read just before the merge call. A comment posted between the
  read and the merge is not seen.

What stays forbidden:

- A push, a pull request or a merge made by an agent in any way other than the
  procedure.
- Any write of the agent's own on its own open pull request beyond the body,
  the pushes and the merge.
- Merging anything [Releases](#releases) forbids an agent, or a pull request
  whose branch is named `release-plz-…`, whatever its labels. The procedure
  does not apply to a release.
- Changing the repository's settings, the ruleset included.

A setup may require more before the procedure runs; it may never require less.
The repository cannot tell a person from an agent that uses the person's
credentials, so each setup enforces the procedure, with a hook or a permission
rule of its own, and keeps the agent's writes on the pull request to the three
above. The ruleset of `main` (below) holds whatever a setup does.

The PR body records what changed, what was verified (or that it was not), and
what it deliberately does not cover, under the same disclosure policy as
everything else.

### How a pull request lands

`main` is protected by a ruleset: a pull request merges only when the checks
`changes` and `check` of the workflow `check`, and `release-names` of the
workflow of that name, passed on its merge with the latest `main`.
`release-names` compares nothing, and passes, on a pull request without the
label `release`. When `main` moves, update the branch (merge `main` into it) and
wait for the checks to run again; two pull requests that each passed against
an older `main` can break it together, as two documents given one key would.

- A pull request that changes only the files the job `changes` lists skips
  `check`, and a skipped `check` counts as passed. The lists are in the recipe
  `changes` of the Justfile, the one place they live; the job and
  `just pre-push` both ask it.
- The job `check` runs, after `just check`, the gate step of the repository's
  own action (`uses: ./`) on the books, with the `whyshelf` it built; its answer
  in words is the job's summary. The base of the change is found by the
  action's step `base` alone (the first parent of the merge GitHub checks out),
  which the job `changes` runs too (`run: false`).
- The job `check` gives `just check` that base (`WHYSHELF_SHIPPED_BASE`, from the
  job `changes`), and a pull request's run holds the stamp and the rows of
  `shipped/` to it (Review). A
  manual start of the workflow on a branch other than `main` fails `check`: a
  branch is checked by its pull request's run.
- A commit may name the documents the change is meant for with a trailer
  <!-- whyshelf:within-contributing -->`Whyshelf-Within: <doc>, <doc>` (`git commit --trailer`)<!-- /whyshelf:within-contributing -->.
  It need not: with none, whether the change stays inside them is not asked.
- The job `site` runs the site's gate (`just site-check`). It is skipped, and
  counts as passed, when a change touches nothing the site depends on, so it
  can be a required check as well as `changes` and `check`.
- The ruleset has no bypass. If the workflow itself is broken so that no pull
  request can pass, a maintainer lifts the ruleset, merges the fix, and puts it
  back.
- A pull request opened with the workflow's own token starts no workflow, so
  its required checks stay pending. The workflow `release-plz` opens a release
  pull request with the token of the release App, so the required checks run on
  it.

A PR title reaches `main`'s merge commit, and GitHub reads a CI skip keyword
there as it reads one in a message: the run is skipped, its checks stay
_pending_ rather than failing, and nothing looks wrong. Write "the skip keyword"
instead, or name the mechanism.

The repository's own settings are changed by a human hand. How a release is cut
is the section Releases.

## Releases

A release is cut by a person. A merge publishes nothing: opening the release
pull request and publishing each take two operations, the start of the workflow
`release-plz` and the approval of its environment `release`.

1. Start the workflow `release-plz` with the step `release-pr`, and approve the
   environment `release`. It opens a release pull request, labelled `release`,
   on a branch named `release-plz-…`; it bumps the version of the workspace,
   the versions of the dependencies between the crates, and the lock file.
2. On that branch, make the CHANGELOG's `[Unreleased]` the heading
   `## [<version>] - <date>`, put an empty `[Unreleased]` above it, and check
   the version. release-plz bumps the patch; a release that changes a public
   API or a reading of the books is a minor, set in the workspace version, the
   versions of the dependencies between the crates, and the lock file. Then run
   `just release-pr-names` on the branch: it writes the version of the crates
   into the title and the body of the pull request, which release-plz wrote
   with the patch. The check `release-names` fails until both name that
   version, and runs again when either is edited. A person who cuts the release
   runs it; it is not one of the writes an agent may make on its pull request.
   The subsection Interpretations is written as the next section says. The section
   of the version is the body of the GitHub Release, so shorten it before the
   release when it is longer than 100,000 characters. Name the version in the
   CI step of the README, in `ynishi/whyshelf@v<version>` and in its input
   `version`: release-plz does not. The documents that pin the README are then
   stale, and that edit keeps their meaning: declare it with
   `whyshelf judge same --artifact README.md`, with a reason. The checks of
   the release pull request fail until that record is on its branch.
   Once the version is set, record the golden rows the release ships: run
   `just record-shipped` on the branch, which writes `shipped/` and its stamp,
   check with `WHYSHELF_SHIPPED=complete just check`, which is what the checks
   of a pull request labelled `release` run, then commit and push; do not re-run
   the checks, since each push runs them with the labels the pull request has
   then. The checks fail until every row is recorded and the stamp is the
   version. When `main` is merged into the branch after the recording, a row it
   brought is not recorded and recording again is refused: restore the records
   with `git checkout origin/main -- shipped/`, run `just record-shipped` again,
   and commit.
3. Merge the release pull request with a merge commit, so that the commits of
   its branch stay in the history, and do not rename the branch release-plz
   gave it (`release-plz-…`): the job `plan` knows a release pull request by
   that name.
4. Start the workflow with the step `release`. When `main` has moved since the
   merge, put the full SHA of the merge commit in the input `commit`; a short
   SHA cannot be checked out. The job `plan` stops
   unless that commit is the merge commit of a release pull request, merged
   into `main`, and writes the merge commit (under "The commit to publish"),
   the pull request and the version in its summary. Read the summary: the
   merge commit, the release pull request it merged and the version. Then
   approve the environment `release`. This approval alone decides whether to
   publish.
5. The job `release` then checks out the merge commit, and release-plz
   publishes the crates to crates.io (Trusted Publishing) from the release
   commit (defined in the next section) and creates the tag `v<version>` on it
   with the token of the release App, through GitHub's API (or, when the
   runner's git signs tags, makes it locally and pushes it). The tag starts the
   workflow in `.github/workflows/release.yml`, which cargo-dist generates from
   `dist-workspace.toml`: it builds the binaries and makes the GitHub Release
   with them, their checksums and the install scripts. The body of the Release
   is the section of the CHANGELOG for the version.
6. A tag is not pushed by hand, whatever its name, except in a case of the
   table below. The generated workflow starts on the push of any tag that
   holds a version number and makes the GitHub Release with its own token,
   with no approval of the environment `release` in between. Its trigger is a
   push of a tag whose name holds a version number, with no further condition.
   Moving an existing version tag to another commit reaches the host as a push
   of that tag, so it would start the workflow too; this was not tested.
7. A coding agent does not start the workflow `release-plz`, does not approve
   its environment, and does not merge a pull request that is labelled
   `release` or that changes the release workflows or their configuration.
   GitHub cannot tell a person from an agent that uses the person's
   credentials, so each setup keeps this rule.
8. What this flow needs outside the repository is set by a person; the workflow
   does not work before it is:
   - A GitHub App for releases, installed on this repository only, with the
     repository permissions Contents and Pull requests set to read and write.
   - The environment `release`: a person as required reviewer, `main` as the
     only deployment branch, and the secrets `RELEASE_APP_ID` and
     `RELEASE_APP_PRIVATE_KEY`.
   - A trusted publisher on crates.io for each crate: this repository, the
     workflow `release-plz.yml`, the environment `release`.
   - The check `release-names` (GitHub Actions) as a required check of the
     ruleset of `main`, added once the workflow `release-names` is on `main`;
     added before, it stops every pull request.
   - A ruleset on all tags that limits their creation, their update and their
     deletion, with the release App as its only bypass.

   The token of the release App reaches only the approved jobs of the
   environment `release`. The generated workflow does not pass through that
   environment, so this ruleset guards the entrance of step 6: creation keeps
   a new tag to the release App, update keeps a released tag from being moved,
   and deletion keeps it from being deleted, by anyone else who can push.

### When a release stops half way

Two commits of a release are named apart here:

- The merge commit of the release pull request, made in step 3: the commit
  given in the input `commit`, which the job `plan` checks and writes to its
  summary, and which the job `release` checks out.
- The release commit: the last commit of the release pull request, the head
  of its branch when it was merged, which the merge commit holds as its second
  parent (`git rev-parse <merge commit>^2`, or the last commit on the pull
  request's page). release-plz, run on the merge commit, checks it out, publishes
  the crates from it and tags it, and the workflow Release builds the binaries
  from the tag. The job `plan` refuses it in the input `commit`.

The two hold the same files because the ruleset of `main` merges a branch only
when it is up to date with `main`. Should release-plz fail to check out the
release commit, which its source does not expect, it writes a warning to the
log of the job `release` ("failed to checkout commit … Releasing from HEAD.")
and publishes and tags the merge commit instead: the same files, the other
commit. Where a row below puts a tag by hand, read that log first: with the
warning, the tag goes on the merge commit, the commit the crates came from;
without it, on the release commit.

| State                                     | What shows                                  | What to do                                                                                                                                                                                                                                                                                      |
| ----------------------------------------- | ------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Approval rejected or expired              | The job `release` does not run              | Nothing was published. Start again from step 4 if needed: with the merge commit in the input `commit` when `main` has moved since the merge.                                                                                                                                                    |
| `main` moved after the merge              | The job `plan` stops: not a release merge   | Start again with the merge commit of the release pull request in the input `commit`, not the release commit, which the job `plan` refuses.                                                                                                                                                      |
| Some crates published                     | The job `release` is red part way           | Mend the cause and start again with the merge commit of the release pull request in the input `commit`. The versions out are skipped; the rest are published.                                                                                                                                   |
| Every crate published, no tag made        | The registry has the version; no tag        | release-plz does not make the tag again. A maintainer reads the log of the job `release` (above), lifts the ruleset of the tags, pushes `v<version>` on the release commit, or on the merge commit if the log shows the warning, and puts the ruleset back, as for the ruleset of `main` above. |
| Tag exists, no run of `release.yml`       | No run in Actions                           | A maintainer reads the log of the job `release` (above), lifts the ruleset of the tags, deletes the tag, pushes it again on the release commit, or on the merge commit if the log shows the warning, and puts the ruleset back.                                                                 |
| Tag out, the build of the binaries failed | The run of `release.yml` is red; no Release | Re-run it. If the workflow itself needs a fix, merge the fix and release the next patch.                                                                                                                                                                                                        |
| Release made, an asset is missing         | The Release lacks an asset                  | Delete the Release, then re-run the run of `release.yml`.                                                                                                                                                                                                                                       |
| Release made, its body is empty           | The Release has no body                     | The heading of the CHANGELOG does not have the form of step 2. Write the body by hand. Check the heading in the release pull request next time.                                                                                                                                                 |

## Interpretations and the form of records

An interpretation is a rule by which whyshelf makes a hash from a content; each
has an owner with a version, and a pin keeps the versions its hash was made
under (DEC-117). On 0.x the minor is the compatibility unit:

- A release that raises any interpretation version is a minor release, and its
  CHANGELOG section has a subsection `Interpretations` that says: each owner
  raised and why, the command that migrates, what an older binary does on a
  migrated ledger, and that the team and CI are upgraded before the migration
  is run.
- The gate: a binary that meets an interpretation version newer than its own
  refuses every command that loads the shelf, and one that meets a record of a
  newer form refuses to write; each says which whyshelf to install (DEC-117).
  Every release since 0.3.0 has it, so a raise, its migration and what the
  migration writes go in one release. No release that only reads comes first.
- The first raise of an interpretation version is made only in a release after
  the first release that knows the record key `interpretation`. Releases before
  it read a record with that key as unreadable; the key is written only when a
  version is not 1, so until the first raise every record keeps their form.
- To raise one: when an owner's golden test fails, raise that owner's version
  constant and append rows for the new version to its table of expectations.
  Never edit or delete a row of an earlier version. A space that no release has
  shipped may change its rows of version 1 in place. The values of a built-in
  preset and the default comparison are never changed (DEC-53): add a preset
  under a new name instead.
- The rows a release shipped are recorded under `shipped/`, one file per owner,
  named by the owner's name (a space's name, or the name the golden test of the
  document or of the comparisons gives), and a test beside each table, whose name
  ends in `holds_its_shipped_rows`, fails on a recorded row that is edited or
  gone; a row not recorded is free. Only a release pull request records
  (Releases, step 2), and the record is not edited by hand. A new owner adds, in
  the change that adds it, its test beside its table and its file with no row,
  whose `held_by` names the source file of that test. An owner that shipped with
  no table adds the same in one change, its rows written to what the release it
  shipped in reads, and the next release records them.
  `whyshelf_test_support::shipped` says how a run is told.
- Outside a pull request labelled `release`, the checks hold the stamp and each
  owner's rows to the base's (`whyshelf_test_support::shipped`, "The base"):
  the stamp moved, a row added, edited or removed, a file of an owner added with
  rows, and one with rows removed, each fails. The rows are compared as a set,
  so their order in the file, and the file's comments and spacing, are not; a
  record's `held_by` is not compared either, and moving it is no edit of its
  rows.
- An owner that has rows is retired in an ordinary pull request, and its record
  stays for good, held by a test of its rows:
  1. Remove the space or the comparison and its test. Add a test to the library
     tests of `whyshelf-infra` (of `whyshelf-core` for an owner of the domain),
     whose name ends in `holds_its_shipped_rows`, that calls `hold_shipped` once
     for the owner with the rows of its record, written as a golden table
     (`Row::of_hex`). Change the record's `held_by` to that test's source file,
     and leave its rows. `just rust-check` passes: the test holds the record
     from the file it names, and its rows are the record's.
  2. The pull request's run finds the same stamp and the same rows on both
     sides; `held_by` is not compared, and no file holding rows is gone.
  3. The next release's `just record-shipped` runs that test, which adds
     nothing, so the stamp is written and the release pull request's run finds
     no row of the owner not recorded.

  The owner's name is not used again: a new owner of that name would meet the
  old record.
- An owner that has rows is renamed (a space's name is what users write in
  their declarations) as a retirement of the old name and a new owner of the new
  one, in ordinary pull requests, so that nothing is done on the release pull
  request but recording:
  1. Retire the old name as above: its record stays, held by a test of its rows.
     In the same change, the owner's test holds its table under the new name,
     and the new name's file is added with no row, `held_by` naming that test's
     source file. `just rust-check` passes: the new name's rows are not
     recorded, so they are free, as a new owner's are.
  2. The pull request's run finds the old record's rows as they were and a new
     file with no row. Moving the file instead (`git mv`) is refused there: the
     base's file holding rows is gone, and a file the base has not holds rows.
  3. The next release's `just record-shipped` records the new name's rows and
     runs the old name's holding test, which adds nothing.

  Until that release the new name's rows are those the old name shipped, and
  they are not changed in place, as for an owner that shipped with no table. The
  old name is not used again.
- Upgrading alone makes no approval stale. A raise ships with its migration in
  the same release: the binary keeps the earlier interpretation of that owner,
  only so that `judge reinterpret` raises a pin whose hash under the earlier
  version, made now, still equals the pin (its content did not change since the
  approval). Approving again is not offered in place of a migration.
- How long an earlier interpretation is kept is not counted in releases. It is
  removed at the next raise of the same owner, or in the last release before
  1.0, whichever comes first. Each removal has an issue from the day of the
  raise, and the CHANGELOG of the release before the removal says what to run
  first.
- The form of a record changes only by a new key, a new kind or a new hash
  prefix, never by changing the type of a known key, so an older binary tells
  it a newer form and stops before writing. The declaration that raises keeps a
  form every binary since the gate reads, so that the version gate stops each
  binary that does not know the new version. What a raise needs beyond it, such
  as the hash a content has under the new version, is written in the same run in
  a record of a new kind that refers to the declaration, never as a new key of
  the declaration: a binary that does not know such a key cannot read the
  declaration, and would answer under its own version without the raise that
  stops it. A binary that does not know the space at all refuses the
  declaration of the books that names it. A record that carries what a raise
  needs is written before the declaration it refers to. Of the declarations of
  one step, the last whole one applies, and the others are told as settled. A
  key that comes without a raise may be written in
  the release that first reads it; the CHANGELOG of that release says that an
  older binary refuses to write to such a ledger.
- This section names no release and no issue of a plan. Which release does
  what is the CHANGELOG's; what is planned is an issue's and the roadmap's.

## Documentation

Requirements, decisions and verifications are whyshelf books: the documents
under `books/`, declared in `.whyshelf/books.toml`, with one decision per file in
`.whyshelf/ledger/`. Write them in public-safe English (see
PUBLIC_DEVELOPMENT.md) and check them with `whyshelf check`.

### Working with the books

`whyshelf map` answers the books, their fields and the links between them, as
`.whyshelf/books.toml` declares them; its `diagram` draws the books and the
links.

A change starts from the books and ends in them. Before the design, read the
documents the change touches: the requirements, and the decisions with their
rejected forms and their revisit. The design says which documents change or are
added, and how. The text of each is written once the code is settled, so that it
is read against the code that is there, as the review reads it (DEC-25).

```text
issue -> read the books it touches -> design (which documents change, and how)
      -> code and tests -> just rust-check
      -> finding -> requirement / decision / verification (pending),
         and the edits of the documents it touches
      -> blind review -> judge approve
      -> just check -> commit (the ledger records too) -> just pre-push
      -> PR (Closes #<issue>)
```

The design does not hold the final text of a document: that text is written
against the code. One text comes before the design: where a new kind of fact
contradicts a requirement or a decision of its place, that document is changed
first (DEC-87).

- Conventions of these books that the declaration does not state: a finding
  gives the issue it came from in `source`; a requirement and a decision name
  their issues in `issues`; a decision says in `revisit` when to look at it
  again, and names in `rustdoc` the public items whose docs state its rule (a
  link resolved in the docs `just rust-doc` builds: an item that goes away
  breaks the decision); a
  verification's `method` `e2e` is for tests that run the binary (where DEC-56
  says they live), `unit` for the tests inside the crates, and
  `review` for a check made by reading, such as the blind review. A
  verification has one method: one that rests on both kinds of test is two
  verifications, one of each, each checking the decisions its own tests reach.
- A key a task took that main took first is renumbered on the task's branch,
  as the manual's section "Working from several branches" says.
- Write a document with <!-- whyshelf:new-example -->`whyshelf new <book> --title <text> <entry>=<value>`; give a list item that holds `,` with `<entry>+=<item>`.<!-- /whyshelf:new-example -->
  A document edited by hand is put back in the one form with `whyshelf fmt`,
  which changes nothing it reads as; `just check` fails while a file is not in
  the form.
- A bug against a promise the books already make needs no new requirement or
  decision: add the finding, ground it on the requirement whose promise it
  found broken, correct the decision it breaks, and extend the verification's
  tests.
- `serves` and `checks` cover their books, so `whyshelf check` fails while a
  requirement has no decision or a decision has no verification. `grounds`
  covers findings as a warning: a finding no requirement grounds is listed by
  `check`, with a warning line on stderr that `just check` shows, and leaves it
  clean. `whyshelf unlinked` lists the documents nothing links, whatever is
  covered.
- After the review, the author approves the new documents in one `judge
  approve`, in the order `judge approve --help` says to write them, and then
  what the change made stale with
  `judge approve --stale`, each with a reason that names the review and says why
  it holds. `--stale` takes the order `judge approve --help` says, and leaves out, each with
  a warning, what is broken or would not hold once approved again: mend what
  its reason names, or look at it again, then approve it with `judge approve`.
  An edit that keeps the meaning (a typo, a struct literal that
  gained a field) can be declared with `judge same` instead. The records in
  `.whyshelf/ledger/` are committed with the change. A `judge` an agent runs
  for another person says who ran it (as `whyshelf judge approve --help` says
  under `--ran-by`), as gate 6 of [Pull requests](#pull-requests) asks.
- `whyshelf check` is clean and `whyshelf stale` is empty before a PR goes up:
  `just check`, and so CI, fails otherwise (`just books`). An approval made with
  `--until` fails it once it expires. Pending documents pass it; approve them.
- `tests` names files whole, by path, in the space `file` through the default
  of `.whyshelf/books.toml`: its names are paths, compared as written, case
  included. Write a path as Git tracks it (`Justfile`, not `justfile`), or it
  names no file, on every system. `cases` names test functions and doc tests
  (the preset `test`: a test function or a doc test, named as the page of
  `whyshelf_infra::shelf::artifact::rust_test` says). Which of the two names a
  file follows from the include of the cover of `cases`: DEC-112. `check` lists
  the names with nothing there (`absent`) and those that cannot be told now
  (`unknown`); it lists a part of a listing that is not reached with `of: part`
  and the link to name it under (`whole`, here `tests`); `whyshelf cover` tells
  each part's reason, what was read of it and how it stands. Name that file
  whole under `tests`, whatever was read of it, one that could not be read
  included: the cover writes no `exclude` and does not lower its parts
  (DEC-112). When a macro of this repository that writes no test keeps the file
  a part, vouch for the macro under `[space.rust-test]` in
  `.whyshelf/books.toml` instead (DEC-161); the file is then listed whole, and
  its tests are names to name under `cases`.

Everything else is RustDoc: crate and module docs (`//!`) and item docs (`///`),
with diagrams as ASCII in code blocks tagged `text`; concepts, file formats,
settings, the command line, compatibility and known limits sit beside the code
they describe. `cargo doc` must be warning-free (`just rust-doc`, part of
`just check`). When two texts disagree the code wins, then the doc comment; a
comment contradicting an issue is a finding about the issue.

Four rules for writing that prose:

- **State a rule once, where the thing it constrains is defined.** Elsewhere,
  link to it and write only what that site adds. A second full statement is the
  copy nobody edits the day the rule moves.
- **Do not write the state of the tree where nothing maintains it.** "Not yet",
  "the only caller" are true when written and go false in silence. Keep the rule
  and cut the clause about today.
- **A number describing a list belongs in the file holding the list, or
  nowhere.** Point at the list instead.
- **A sentence recording that a rule changed stays.** It is a constraint in the
  past tense, and it stops the next reader undoing the rule. If deleting it
  costs nothing, it is a report on how a change went, and belongs in the commit
  message.

## Writing for the site

The text of the project site (`site/`) follows [site/WRITING.md](site/WRITING.md).
What is only here: run `just site-check` before a change to `site/` goes up.
