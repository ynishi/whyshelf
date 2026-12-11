# whyshelf

Books of documents whose kinds a project declares, linked to the files they stand on, and whether each decision about them still holds.

A project keeps its reasons as Markdown documents with front matter: what was found, what is required, what was decided, and how it is checked. Each kind is a *book* the project declares, and documents link to each other and to the files, Rust items and tests they stand on. A person *approves* a document; the approval pins what it stood on. On every read, whyshelf tells whether each approval still holds:

- *fresh*;
- *stale*, when something it stood on changed;
- *expired*, past its `--until`;
- *broken*, when something it stood on is gone or no longer stands.

Nothing about freshness is stored; it is derived again each time.

## Getting started

```sh
cargo install --path crates/whyshelf-cli   # from a checkout: installs the `whyshelf` command
```

A project that already exists, with a spec, written rules or tests, starts here: `whyshelf guide adopt | jq -r .text` says how to bring what holds today onto a shelf, without editing the files of the project. The steps below are for a new project.

In the root of a project:

```sh
whyshelf init --template sample   # a declaration of four books, and one pending document of each
whyshelf check                    # nothing wrong: exit 0
whyshelf map | jq -r .diagram     # the books and their links, drawn
whyshelf trace V-1                # the chain, from the verification up to the finding
whyshelf judge approve --pending F-1 V-1 --reason "read, and it holds"
                                  # F-1, REQ-1, DEC-1 and V-1, upstream first
whyshelf status                   # each document, approved and fresh
```

Every command answers in JSON; `map` also carries a text drawing in `diagram`. `whyshelf --help` lists the commands in the order of the work, and `whyshelf guide | jq -r .text` says each step with the commands to type.

`--pending F-1 V-1` takes V-1 and the pending documents it depends on, DEC-1 and REQ-1. F-1 is named as well, because REQ-1 only *grounds* on it, an informs link, which an approval does not stand on.

Edit `books/requirement/REQ-1.md` and run `whyshelf stale`. REQ-1 no longer holds, nor do the decision and the verification that depend on it, and `stale` says it starts at REQ-1. F-1 still holds: a change makes stale what depends on it, never what it stands on.

How a verification names its tests, and how a shelf that names test files whole moves to test functions: `whyshelf guide tests | jq -r .text`.

`init --template <name>` chooses one of four templates, listed by `init --help`:

| template | what it writes |
|---|---|
| `minimal` | the default: one book of notes, with comments on how to add a field, a link and a link to files; no document |
| `sample` | four books, `finding` → `requirement` → `decision` → `verification`, and one document of each in one chain |
| `qa-first` | the same four books, with two rules loosened so checks can be written before the decisions they check; a finding, a requirement and a verification, no decision yet. The manual says how to tighten the rules at release |
| `experiment` | the same four books, for checks that are measurements planned before they are run: a decision names its code, and a plan and its result are two verifications; one chain ending in a plan, with its table of what is expected |

`init` writes over nothing and approves nothing. It makes the directory of every book the declaration names: a book that gets no document gets an empty `.gitkeep` in its directory, because `check` fails for a book whose directory is not there and Git keeps no empty directory, so a directory without a file is missing in a clone. A mistyped `dir` fails `check` and names the book and the directory; a link to a key no document has, of any meaning, fails it too, unless the document that holds it is denied, deprecated or retired.

## The model in brief

- **Books and links.** `.whyshelf/books.toml` declares each book: its directory, its key grammar, its fields and its links.
  - A link that *depends* makes a document stale when its target changes; one that *informs* does not.
  - A link may declare a *cover*: every pending or approved document of its target book is expected to be reached by it. `true` or `"error"` fails `check`; `"warn"` lists the gap and warns on stderr.
  - A book may declare which files of its directory are documents: `include`, `exclude` and `without_front_matter`.
- **Approvals.** An approval is a record in `.whyshelf/ledger/`, with who, when and why, pinning the hashes of what it stood on.
  - `judge approve --pending` approves pending documents: never approved, or with every decision withdrawn. Bare, it takes all of them; with references, it takes those and the pending documents they depend on.
  - `judge approve --stale` approves again what an edit made stale or what expired.
  - Both run upstream first, in one run. An approval that would only repeat the one that stands is left out, unless `--again`.
- **Artifacts and spaces.** What a document stands on outside the books is an artifact named in a *space*:
  - `file`, a path of the project;
  - `rust-item`, a public Rust path, read from the docs `cargo doc` builds. Build them afresh before you check or approve: before they are built a name cannot be told, and docs left from an earlier build are read as they are;
  - `rust-test`, a test function or a doc test, named as the page of `whyshelf_infra::shelf::artifact::rust_test` says, read from the source by a shallow scan that runs no program (a test holds the helpers beside it, the modules and the items compiled only under test that it reaches, and the files it includes, never the code under test); it lists the tests of the files a selection takes, so a link to tests may declare a cover;
  - `js-test`, a JavaScript or TypeScript test, `<file>::<title>::…`, by the file it is in and its titles, read from the source without running any program;
  - `py-test`, a Python test, `<file>.py::[<Class>::…]<function>`, by the file it is in, the classes around it and its function, read from the source without running any program; it lists the tests of the files a selection takes, so a link to tests may declare a cover.

  The parts of a file are named by the file and a path in it. The sections of a Markdown file are read, named by the file and the headings that lead to them; the formats whose parts are kept for later, and each one's name and ending, are listed on the page of `whyshelf_infra::shelf::artifact::part`.

  Each link says how to compare (`bytes`, `lines` or `presence`). *Presets* <!-- whyshelf:presets -->(`code`, `file`, `js-test`, `md-section`, `py-test`, `rustdoc`, `rustdoc-promise`, `test`)<!-- /whyshelf:presets --> are short names for the usual settings.
- **Declarations.** A person may declare:
  - that an edit keeps the meaning (`judge same`);
  - that an artifact moved (`judge moved`; `whyshelf moves` suggests where), or that every name under a prefix did, as when a directory or a module is renamed (`judge moved --prefix <old> <new>`);
  - that a document is not expected to be reached by a cover (`judge exempt`).

  Each is a ledger record with a reason, and `judge withdraw` takes it back.
- **Who may decide.** `.whyshelf/books.toml` may name groups of actors (`[[group]]`) and, per book (`[book.decide]`) and for the records of no book (`[decide]`), which groups may write each kind of judgement (an exemption is ruled by the book that declares the link it exempts from). `judge` refuses a name the rule does not admit; `check` fails on a record in the ledger it does not admit, which is not used. A rule may ask for `approvals = 2` (up to 10): an approval then settles only once that many different names approved the same content, and until then the document is `awaiting`, not `fresh`; it is fresh again once another name approves it, and awaits again when a reading lapses. An edit declared to keep the meaning (`judge same`) needs as many names. There is no authentication: the rule is about the name written, as declared, so one person who writes two names is two names. A rule declared over an earlier ledger is best given a `since`. Known limitation: what stands on an awaiting document is stale until the last name approves it, as on a pending one, so a CI that runs `stale --exit-code` fails between the first approval and the last.

  From a base that holds `.whyshelf/commits.toml`, a map of who commits under which name, a file a change adds to the ledger, and a change of `commits.toml` itself, pass the gate only if an identity the base's `commits.toml` lets write it committed it, and what cannot be told to have been written so does not pass. The identity is the email of a commit's author, which whoever commits can write, so the map protects a project where an agent commits under its own Git identity and the host requires the review of a code owner for every change under `.whyshelf/`, which alone keeps the first `commits.toml` and the ledger before it. An agent that commits under a person's own Git settings is, to Git, that person, and the rule does not stop it until signatures are read.

## Commands

| reading | |
|---|---|
| `check` | the declaration, the documents and the ledger; exit 1 if anything is wrong, a book whose directory is not there and a link to a key no document has included |
| `status`, `get <ref>` | where each document stands, or one with why |
| `stale [--exit-code]` | the approvals that no longer hold, with where that starts, and the commands that can settle each origin with what each does |
| `units [--pending]` | the approvals that no longer hold (with `--pending`, the pending documents too), divided into units of work that share nothing |
| `trace <ref>`, `map` | the chain through a document, and the books and their links |
| `reach <ref>...` | what depends on documents, what all of it stands on, and the files that hold it |
| `impact (--since <rev> [--until <rev> \| --index] \| --before <dir> [--after <dir>])` | whether a change makes approvals not hold: `yes` with where it starts, `no`, or `cannot_tell` with what cannot be told |
| `impact ... --within <ref>... [--exit-code]` | and whether the change stays inside the documents it was meant for |
| `contrast (--since <rev> [--until <rev> \| --index] \| --before <dir> [--after <dir>]) [--all] [--exit-code]` | two revisions side by side, each read by its own declaration and ledger: every document on the sides it is on, with its standing and whether its content differs, each book and covering link with the gaps at one side only, whether the ledger before is kept whole after, and whether who committed what the change wrote may write it (`committed`); `--exit-code` exits 1 unless both pass |
| `gate [--since <rev> ... \| --before <dir> ...] [--within <ref>...]` | the gate on a change in one answer: check, the form, the approvals, the ledger against the base and, when the change names the documents it is meant for, whether it stays inside them; exit 1 unless it passes, with the answer in words in `text` (`jq -r .text`) |
| `unlinked` | the documents no link reaches, or that hold none |
| `vocabulary [<name>...]` | each vocabulary's words, with how many documents hold each |
| `doctor [--all]` | the signs of what the shelf costs to keep, the costliest first and the first of each kind unless `--all`: files named whole where test functions could be named, what changed under approvals made again with no declaration naming it, artifacts many documents stand on, and pinned names that are gone |
| `stats`, `moves` | how the work went, from the ledger; and where pinned files may have moved |
| `get <ref> --approved`, `diff <ref>` | what an approval saw; and that against now |
| `schema` | the JSON Schema of every answer |
| `guide [<topic>]` | the guide, in the order of the work, as text in the JSON (`jq -r .text`) |

| writing | |
|---|---|
| `init`, `new <book>` | start a project; make one document |
| `judge approve`, `deny`, `deprecate`, `retire`, `revoke` | decide about documents |
| `judge same`, `moved` (`--prefix` for a renamed directory or module), `exempt`, `withdraw` | declare, and take back |
| `fmt [--check]` | put every document in the one form |
| `rekey <ref>` | give a document a new key (two branches took one), and rewrite the links that mean it |

Every command prints one JSON document on stdout (`--help` and `--version` aside); warnings and errors also go to stderr.

`impact` reads the project before and after a change **one way**, the same at both ends, and answers for every registered document whether the change adds a cause that makes its approval not hold, by the rule `stale` uses: `yes` (where it starts), `no`, or `cannot_tell` (what cannot be told). A new edit of what already did not hold is a cause added too, so `yes` does not mean the approval held before (`before` says that). The flags choose the way, and the answer's `way` says which was used:

- Git: `--since <rev>` before, and `--until <rev>` or `--index` after (default `HEAD`). It reads the tracked content as a checkout of the repository writes it (no filter driver is run), each commit converted by its own `.gitattributes`; the attributes of your own Git settings (`core.attributesFile` and its default file) and of the system are not read, so nothing outside the repository decides a conversion. `--index` can be read only while the index's `.gitattributes` are `HEAD`'s (otherwise exit 2: ask with the file way), and a path added with `git add -N` reads there as an empty file. It needs a Git that knows `--attr-source`; each converted file costs one process of Git. Nothing is built in a commit, so an approval that stands on a `rust-item` cannot be told this way.
- Files: `--before <dir>` before, and `--after <dir>` after (default the project root). Prepare the directory before yourself (for example `git worktree add --detach <dir> <rev>`, and build the docs there to ask about `rust-item`); whyshelf makes nothing.

`contrast` reads two revisions the way `impact` does (the same flags), each side by its own declaration and ledger, and answers what each side holds: every document on the side or sides it is on, with its file, standing and holding there and whether its content is the same at both (a document the same in every way at both is counted in `hidden` and listed with `--all`); each book with its documents by standing; and each covering link with its gaps at each side and those at one side only. A side with no declaration (a commit before `init`), or one that cannot be used, is that side's answer. It also says, in `ledger`, whether the ledger before is kept whole after: the ledger only grows (a decision is taken back by `judge withdraw` or `judge revoke`, which add a record and keep the one they withdraw), so every record of the side before is expected in the side after, whatever either declaration says, and one that is gone or rewritten is listed with the documents it is about (`kept` is `whole`, `lost`, or `cannot_tell` when a file of the ledger that cannot be read stands in the way). It also says, in `committed`, whether who committed what the change wrote may write it, by the `.whyshelf/commits.toml` of the side before (see "Who may decide"): `verdict` is `no_rule` (that side has no map), `admitted`, `refused` or `cannot_tell`, `base` says that side's map, and `units` lists each record the change adds, each file of the ledger it adds or changes that cannot be read, and the change of the map, each with the commits that wrote it and what the map says of each (`whyshelf schema` lists the words of what it says). The exit is 0 whenever it answers; with `--exit-code` it is 1 unless `ledger.kept` is `whole` and `committed.verdict` is `no_rule` or `admitted`, and the answer is the same with or without it. It compares the two ends as given: for what a branch changed since it left `main`, give `--since $(git merge-base main <branch>) --until <branch>`. The rules are on the pages of the library's `domain::shelf::kept` and `domain::shelf::committed`.

`impact --within <ref>...` answers too, for every document, whether the change reaches it (a cause added or taken away, what was decided, on the shelf or off it, its content or links, a record about it), each by the rule `impact`, the ledger or the shelf already answers it with, and its verdict against the reach of the documents named as the project stood before the change (the named and those that depend on them). `--exit-code` (which requires `--within`) exits 1 unless the gate passes; `--within` alone exits 0. The verdicts, what keeps the gate from passing (a file of the books or of the ledger that cannot be read, at either end, among it) and the known limits are on the page of the library's `domain::shelf::within`, the one place they are stated. Read through Git, the built docs cannot be read, so an approval on a `rust-item` outside the reach cannot be told: to tell it, build the docs in both directories and ask with the file way.

## In CI

On GitHub, the step `ynishi/whyshelf@v<version>` (with `version:`) installs whyshelf, finds the base of the pull request (the first parent of the merge GitHub checks out), fetches the history it needs, runs `whyshelf gate`, writes the answer in words to the job summary, and fails when the gate does not pass:

```yaml
permissions:
  contents: read
on: [pull_request, merge_group]
jobs:
  whyshelf:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      # Build the docs here first if a book pins `rust-item`.
      - uses: ynishi/whyshelf@v0.5.0
        with:
          version: 0.5.0
```

Anywhere else, run it by hand; `jq -r .text` prints the answer in words:

```sh
whyshelf gate --since "$(git merge-base origin/main HEAD)"
```

The gate passes or fails as `check`, `fmt --check`, `stale --exit-code`, `contrast --exit-code` and, when the change names documents, `impact --within --exit-code` would, each run on its own. `contrast` compares the ledger with the one the change is based on, so that an approval deleted from the ledger does not pass as a document that was never approved. Where it runs on a push to the main branch, the base is the head before the push; the step fetches the history it needs.

Name the documents a change is meant for with a trailer in one of its commits, `Whyshelf-Within: DEC-3, REQ-4` (`git commit --trailer "Whyshelf-Within: DEC-3"`), the references split at white space or commas. The gate reads the trailers of every commit from the base to the change, those of a merged branch too. `--within` (the input `within` of the step, written with white space, commas or one reference a line: `--within "DEC-3, REQ-4"` is `--within DEC-3 REQ-4`) is used in place of them. With neither, whether the change stays inside is not asked, and the answer says so.

This fails in any of these cases:

- the declaration cannot be used, or a document or the ledger is not sound;
- a covering link leaves an error gap;
- the directory of a book is not there or is no directory (a mistyped `dir`, or an empty directory Git did not keep: make it with a file in it, or correct `dir`);
- a link of a pending or approved document cannot be followed (it writes a key no document has, whatever the link means);
- a file is not in the one form;
- an approval no longer holds;
- an approval stands on a name that cannot be told now. For `rust-item`, build the docs first (`cargo doc --no-deps`);
- a record of the ledger at the base is gone or rewritten (withdraw an approval with `judge withdraw` instead of deleting it), or a file of the ledger that cannot be read stands where it may be;
- a file the change adds to the ledger, or a change of `.whyshelf/commits.toml`, was committed by an identity the base's `commits.toml` does not let write it, or who wrote it cannot be told (a merge's resolution, a link under `.whyshelf/`, a shallow checkout, a file that cannot be read, or a change read with `--index` or from directories);
- a record was committed under an email the base's `commits.toml` does not know: a new person or a new email. A keeper first lands a change that adds the identity or the email to `commits.toml`; the record's change runs after it, on the main branch that holds it;
- `commits.toml` cannot be read, is no file, or `.whyshelf` goes through a link while it is there;
- version control leaves out `commits.toml` (a rule of `.gitignore`), so a clone's gate would have no rule;
- the change reaches a document outside the reach of the documents it names;
- a `Whyshelf-Within` trailer writes a word that is no reference, or a reference that names no document;
- the base of the change cannot be fetched (a push that rewrote the branch can remove it).

Run it on pull requests as well as on the main branch, on the result of merging the pull request into the main branch (what a GitHub workflow on `pull_request` checks out), so that a key two branches took in files of different names is reported before the merge rather than after it. Two runs of `new` that took one key write one file, and that merge conflicts: there is no result to check until the conflict is resolved. The result is made from the main branch of the time: once the main branch moves, run the check again, or require a branch to be up to date before it is merged, or merge through a merge queue (on GitHub, give the workflow the `merge_group` trigger), so that what lands was checked against what it lands on.

Where `.whyshelf/commits.toml` is there, the runs on a push to the main branch and in a merge queue are for a project that merges or rebases. A project that lands by squashing runs the gate on the result of merging the pull request only, and requires a branch to be up to date before it is merged. When the main branch and a pull request both changed `commits.toml`, no commit wrote the result of their merge: rebase the pull request onto the main branch. `whyshelf guide commits | jq -r .text` says the map, what it protects, and what to do when it fails.

Each known way a change could pass this gate, and whether it is closed or left open by a decision, is an entry of one list in `crates/whyshelf-cli/tests/gate_scenarios.rs`: `just check` runs `whyshelf gate` on each, and the site shows the list on the page Ways past the gate.

## whyshelf's own books

The findings, requirements, decisions and verifications of whyshelf itself are books under `books/`, approved in `.whyshelf/ledger/`. `just check` builds the docs and runs the gate above on them. `whyshelf status` lists them.

## Documentation

Everything else is the RustDoc: the model, the file formats, the command line, its output and exit status. Build and read it with:

```sh
just rust-doc
```

Cargo prints the path of each page it generates. Start at the `whyshelf` crate page, which is the manual. The page of the `whyshelf` binary (the `whyshelf-cli` crate) is built as the second step.

How several people or branches add documents to one shelf at once is the manual's section "Working from several branches".

## Crates

| crate | role | depends on |
|---|---|---|
| `whyshelf` | Umbrella: the name users depend on. Re-exports the core; the adapters behind the `infra` feature. | `-core`, `-infra` (optional) |
| `whyshelf-core` | Core (SDK): `domain` (pure rules and types), `app` (use cases and their ports). No I/O crate. | — |
| `whyshelf-infra` | Adapters of the ports: file system, Git, clock, TOML / YAML front matter / JSON, and the spaces. | `-core` |
| `whyshelf-cli` | The `whyshelf` command. | `-core`, `-infra` |
| `whyshelf-test-support` | Tests only, not published: the root of the repository, reading and writing its files, and (`bless`) the one comparison of a generated file with its file, written when asked. | — |

The layer rules inside the core are in `arch-lint.toml` and run with `cargo test`.
The rule between crates is the `[dependencies]` table: the core never depends on an I/O crate.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.
