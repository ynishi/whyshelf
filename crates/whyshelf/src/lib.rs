//! Books of documents whose kinds a project declares, linked to the files they
//! stand on, and whether each decision about them still holds.
//!
//! The umbrella crate: the one name users depend on. The code lives in
//! `whyshelf-core`, re-exported here; the adapters of `whyshelf-infra` are
//! [`infra`], behind the `infra` feature (on by default).
//!
//! This documentation is the manual: the model, the files, the command line, its
//! output and exit status. The pages it links to document each part next to its
//! code.
//!
//! - [Getting started](#getting-started)
//! - [Books: kinds of document you declare](#books-kinds-of-document-you-declare),
//!   with the [commands](#commands) and their [output and exit
//!   status](#output-and-exit-status)
//! - [Crates](#crates)
//!
//! # Getting started
//!
//! In the root of a project:
//!
//! ```text
//!   whyshelf init --template sample
//!                             a declaration of four books, and one document of each
//!   whyshelf check            nothing wrong: it passes
//!   whyshelf map              the books and their links, with a drawing of them in `diagram`
//!   whyshelf trace V-1        the chain, from the verification up to the finding
//!   whyshelf judge approve --pending F-1 V-1 --reason "read, and it holds"
//!                             the four, upstream first: F-1, REQ-1, DEC-1, V-1
//!   whyshelf status           each document, approved and fresh
//! ```
//!
//! `--pending F-1 V-1` approves F-1 and V-1 and the pending documents V-1 stands on
//! through `depends` links, DEC-1 and REQ-1, and nothing else, so a document of your
//! own already in a book's directory is left as it is. `judge approve --pending V-1
//! --reason …` alone would leave F-1 pending: REQ-1 only `grounds` on it, an
//! `informs` link, which an approval does not stand on. `init` answers this
//! command in its `next`.
//!
//! The template `sample` writes `.whyshelf/books.toml` with four books, `finding`,
//! `requirement`, `decision` and `verification`, and one pending document of each
//! under `books/`, linked in one chain about a small command that must not lose a
//! user's file:
//!
//! ```text
//!   F-1    finding        A save that fails can empty the user's file
//!    ^ grounds (informs)
//!   REQ-1  requirement    Saving never loses what was saved before
//!    ^ serves (depends)
//!   DEC-1  decision       Write a new file, then rename it over the old one
//!    ^ checks (depends)
//!   V-1    verification   Review every write of a user's file   (method: review)
//! ```
//!
//! Once they are approved, edit `books/requirement/REQ-1.md` and run `whyshelf
//! stale`: REQ-1 no longer holds, nor do DEC-1 and V-1, which depend on it, and
//! `stale` says where that starts. F-1 still holds: a change makes stale what
//! depends on the document changed, downstream, and never what it stands on. Change the declaration and the documents to the project's
//! own, or remove them and start again with another template.
//!
//! `init --template <name>` chooses the template (`--sample` is `--template
//! sample`), and `init --help` lists them, each with a line on what it is. In
//! short (the table is generated from the templates, and a test holds it to them):
//!
//! <!-- whyshelf:templates -->
//! | template | what it writes |
//! |---|---|
//! | `minimal` | the default: one book of notes, with comments on how to add a field, a link and a link to files; no document |
//! | `sample` | four books, finding -> requirement -> decision -> verification, and one pending document of each, in one chain |
//! | `qa-first` | the four books of sample, with two rules loosened so checks can be written before the decisions they check; a finding, a requirement and a verification, no decision yet |
//! | `experiment` | the four books of sample, for checks that are measurements planned before they are run: a decision names its code, and a plan and its result are two verifications; one chain ending in a plan, with its table of what is expected |
//! <!-- /whyshelf:templates -->
//!
//! Each is a template of `whyshelf_infra::shelf::init`, a whole set of files;
//! whyshelf itself knows no kind of document.
//!
//! ## Checks first: `qa-first`
//!
//! Where the checks are fixed first and the decisions written at release,
//! `whyshelf init --template qa-first` writes the four books with two rules
//! loosened, each marked `qa-first` in `.whyshelf/books.toml`: a verification's
//! `checks` is `count = "many"`, so a verification may check no decision yet, and
//! `serves` has `cover = "warn"`, so a requirement no decision serves is listed,
//! not failed. Beside it are F-1, REQ-1, which F-1 grounds, and V-1, a `review`
//! that checks what REQ-1 asks; it links nothing yet, and gets its link
//! (`checks`) when the decision is written. `check` is clean, with a warning:
//!
//! ```text
//!   warning: requirement:REQ-1 is reached by no decision.serves (cover = "warn")
//! ```
//!
//! and `next` approves the three with `judge approve --pending F-1 REQ-1 V-1`, as no
//! `depends` link stands on any of them. At release, tighten the rules:
//!
//! 1. In `.whyshelf/books.toml`, set `checks` back to `count = "at-least-one"` and
//!    the cover of `serves` back to `cover = true`. `check` now fails: V-1 checks
//!    no decision, and no decision serves REQ-1.
//! 2. Write the decisions, and link them from the verifications:
//!    `whyshelf new decision --title "Write a new file, then rename it over the
//!    old one" serves=REQ-1` makes DEC-1, and `checks: ["DEC-1"]` in the front
//!    matter of `books/verification/V-1.md` links it.
//! 3. `whyshelf judge approve --pending DEC-1 --reason "read, and it holds"`
//!    approves DEC-1, then `whyshelf judge approve V-1 --reason "checks DEC-1
//!    now"` approves V-1 again: its new link made its approval stale. A bare
//!    `judge approve --pending` (or `--stale`) approves every pending (or stale)
//!    document of the project that would hold, not only these.
//! 4. `whyshelf check`: clean, with nothing uncovered.
//!
//! ## Measurements planned first: `experiment`
//!
//! Where a check is a measurement, what it expects is worth fixing before it is
//! run, and the ledger's times of the approvals let a reader see that it was.
//! `whyshelf init --template
//! experiment` writes the four books with the changes for that, each marked
//! `experiment` in `.whyshelf/books.toml`: a decision names the files of its code
//! in `code` (the preset `code`, below), and a verification's `method` may be
//! `plan` or `result` as well as `test` and `review`. A plan names its table of
//! what is expected in `sheet`; a result names the record of its run in `log`,
//! and its plan in `plans`, a `depends` link. `sheet` and `log` take the preset
//! `file`, so every byte of them is pinned, and neither is required: a plan names
//! no log, and a result no sheet. A result checks the decision its plan checks,
//! and names it in `checks` as well. Beside the declaration are F-1, REQ-1 and
//! DEC-1, a chain about a save that is too slow, the plan V-1, whose `sheet` names
//! `measurements/save-time.csv`, and that table, written too, so `check` is clean
//! and names nothing with nothing behind it. There is no result: the run has not
//! happened.
//!
//! The plan and the result are two verifications, approved in order:
//!
//! 1. Before the run, approve the plan: `whyshelf judge approve --pending F-1 V-1
//!    --reason "read, and it holds"`, which `init` gives in its `next`, approves it
//!    with what it stands on, and the ledger records its time.
//! 2. Run the measurement, and write what it gave to a file, say
//!    `measurements/run-1.txt`.
//! 3. Write the result, linking its decision, its plan and the log: `whyshelf new
//!    verification --title "Result: the four sizes timed" method=result
//!    checks+=DEC-1 plans+=V-1 log+=measurements/run-1.txt` makes V-2.
//! 4. Approve it: `whyshelf judge approve V-2 --reason "the run is as planned"`.
//!
//! Edit the table after the plan is approved, and `whyshelf stale` lists V-1 as
//! stale (`artifact_changed`, through `sheet`), and V-2 with it, as it stands on
//! its plan.
//!
//! Which half names what, and the order of the two approvals, are conventions of
//! the template, and `check` does not enforce them: a result may name a `sheet`, a
//! plan a `log`, and `plans` a verification that is no plan, and a result may be
//! approved before its plan, as `plans` pins the plan's document, not its
//! approval. The ledger records the time of each approval, so a reader can see
//! the order; whyshelf does not refuse the other order, and the ledger does not
//! record when the run happened.
//!
//! One verification cannot be both halves: one approval stands per document. The
//! log added to the plan and approved after the run would stand in the place of
//! the approval made before it, and the plan approved again unchanged is left out
//! as `repeats` (see `judge approve`, below).
//!
//! # Books: kinds of document you declare
//!
//! `whyshelf ...` knows no kind of document of its own. A project declares its
//! *books* in `.whyshelf/books.toml`: for each, a directory, how its keys are
//! written, what it is for (`description`, one line, optional), its fields, and
//! the kinds of link it may hold to other books; `map` answers what it declares,
//! with a drawing. People decide about documents (approve, deny, deprecate,
//! retire, or revoke an earlier decision), each decision is a record of its own,
//! and whether an approval still holds is computed on every read. The model is
//! [`domain::shelf`], the use cases [`app::shelf`], the files and their formats
//! `whyshelf_infra::shelf`.
//!
//! | kind of link | what it means for an approval |
//! |---|---|
//! | `depends` | the approval pins the target; a change of it makes the approval stale, and a target that is gone or decided against makes it broken |
//! | `informs` | the target is worth reading: one that does not hold is a notice, never a staleness |
//! | `replaces` | the document takes the place of the target, and is its successor when the target is deprecated |
//!
//! A link into a book may also say `cover`: the documents of the target book that no
//! decision went against ([`NotStanding`](domain::shelf::ledger::NotStanding)) and
//! that its `where` selects (every one, without a `where`) are expected to be reached
//! by it, from such a document. A project uses it to see a hole in its chain of reasons (a requirement
//! no decision serves, a decision no verification checks). `cover` has a strength:
//! `"error"` (or `true`) or `"warn"`, alone or as the `strength` of a table; `false`,
//! or no `cover`, expects nothing, and a word that is no strength is a problem of the
//! declaration. A table `cover = { strength =
//! "error", where = { needs = "integration" } }` expects only the documents of the
//! target book that meet every condition of its `where`, each a field of that book and
//! a text read as `status --where <field>=<text>` reads it; a document that does not
//! write the field is not selected, and one not selected is no gap (the rule is
//! [`BookCover`](domain::shelf::schema::BookCover)'s). `get` tells, for one document,
//! how it stands with each covering link into its book (`covering`). A field the
//! target book does not declare, or a value not of its type, is a problem of the
//! declaration. A document a covering link expects and none reaches has a
//! `not_covered` notice and is listed in `check`'s `uncovered`, each
//! with the strength; one of `error` makes `check` not clean, and one of `warn`
//! leaves it clean, for a hole that may stand a while, and is written by `check` as
//! a line on stderr, `warning: <key> is reached by no <book>.<link> (cover =
//! "warn")` (its identity when it has no key), so that a run which shows the answer only when it fails still shows
//! it. Its freshness is unchanged either way. A link into its own book is met only
//! by another document of that book.
//!
//! A link to artifacts may declare a `cover` over a *selection* of the names of its
//! space: `cover = { strength = "error", include = ["src/**/*.rs"], exclude =
//! ["src/gen/**"] }` (`strength` is `"error"` when left out, `include` holds at least
//! one text, `exclude` is optional). Every name the selection takes that is there
//! now is expected to be reached by a document no decision went against that writes
//! it in that link, and one that none does is a gap of the strength, as a document is.
//! Only a space whose adapter lists its names takes one (each adapter's page says
//! whether it does, and how it reads a selection); for `file`, the regular files the
//! state of the project lists (in the work tree, those Git lists, tracked, or
//! untracked and not ignored; read through Git, those of the commit or the index),
//! named by their path under the root, with `include` and `exclude` as globs over the
//! path (`*` and `?` within a segment, `**` across segments); for `rust-test`, the
//! test functions and the doc tests of the `.rs` files among those a selection of the
//! same globs takes, and for `py-test` the tests of the `.py` files it takes. A `cover` on a link to a space whose adapter lists nothing, a strength alone (`cover = true`, `cover = "warn"`), a `where`
//! on a link to artifacts and `include`, `exclude` or `parts` on a link into a book are
//! problems of the declaration. It fails closed: a listing
//! that is not the whole (more names than the adapter lists, a name it cannot tell
//! or cannot write, or no listing at all) proves no gap, so `check` of an `error`
//! cover is not clean for it, and for a selection that takes no name; a `warn` cover
//! says either on stderr and leaves `check` clean. `check` answers the gaps in
//! `artifact_uncovered` and, for each covering link to artifacts, its selection and
//! whether every name is listed in `artifact_cover`; `cover` tells it link by link
//! and fails nothing (see its entry below).
//!
//! The files:
//!
//! ```text
//!   .whyshelf/books.toml         the declaration of the books
//!   <book dir>/**                the documents: Markdown with a flat YAML front matter
//!   .whyshelf/ledger/<id>.json   one decision per file (two branches merge without a conflict)
//! ```
//!
//! The file of a document ends in the extension
//! [`DOC_EXTENSION`](domain::shelf::schema::DOC_EXTENSION), and `new --help` says where
//! the file of a key is.
//!
//! A chain of four books, finding -> requirement -> decision -> verification, is
//! what `whyshelf init --template sample` writes (a test keeps it clean); change what you
//! need. A document of its `requirement` book:
//!
//! ```text
//!   ---
//!   id: "019a6f3e-0000-7000-8000-000000000002"   a UUID v7: the identity, never changed
//!   key: "REQ-1"                                 how people name it; may change
//!   grounds: ["F-1"]                             a link: keys in the target book
//!   title: "Saving never loses what was saved before"
//!   ---
//!   The body.
//! ```
//!
//! A document's hash covers its book, its fields and its body (not its key, its
//! place or its links), so it can be renamed or moved and stay approved.
//!
//! ## Tags: words of a vocabulary
//!
//! A *vocabulary* is a list of words the declaration names, for the whole shelf; a
//! field of the type `tags` holds some of them, so that the documents of every book
//! spell a subject the same way. A word is written as the name of a book is (1 to 64
//! characters of `a-z 0-9 - _`), as the words of an enum are. A word of a vocabulary
//! written twice, a vocabulary with no word, two vocabularies of one name and a field
//! that names a vocabulary the declaration does not have are problems of the
//! declaration, listed by `check` as the others are. (A word of an enum written twice
//! is no problem: it is kept once, as every release has read it.)
//!
//! ```text
//!   [[vocabulary]]
//!   name = "topics"
//!   words = ["gate", "ledger", "release"]
//!
//!   [[book.field]]
//!   name = "about"
//!   type = { tags = "topics" }
//! ```
//!
//! A document writes the words as a list in its front matter (`about: ["gate",
//! "ledger"]`), and `new` takes `about=gate,ledger` as it takes any list. A word
//! that is no word, one the vocabulary does not have and one written twice are
//! problems of the document, each told with the field and the vocabulary;
//! `required = true` asks for at least one. The order written does not matter: a
//! document's hash holds its words sorted. `status --where about=gate` lists the
//! documents that hold the word, `get` answers the words as an array, `map` lists
//! each vocabulary with its words, and `vocabulary` answers each word with how many
//! valid documents hold it.
//!
//! ## A book in an existing directory
//!
//! A file that another tool reads (a spec, say) is not made a book: a link to
//! artifacts names it where it is, and `guide adopt` says how.
//!
//! By default every file of the extension
//! [`DOC_EXTENSION`](domain::shelf::schema::DOC_EXTENSION) under a book's `dir` is a
//! document of it, and a file with no front matter is an invalid one. A project that
//! brings a book into a directory that already holds other files says which are the
//! book's:
//!
//! ```text
//!   [[book]]
//!   name = "spec"
//!   dir = "docs"
//!   key = { prefix = "S" }
//!   include = ["**/*.md"]                    # globs relative to dir; default: every document below it
//!   exclude = ["archive/**", "**/README.md"] # default: none
//!   without_front_matter = "skip"            # "invalid" (the default) or "skip"
//! ```
//!
//! A file is a document of the book when its extension is the one above and it is
//! under `dir`, and its path
//! below `dir` (with `/` between its segments) matches some `include` and no
//! `exclude`. A pattern is matched against that path segment by segment, and has
//! three wildcards and nothing else:
//!
//! | written | matches |
//! |---|---|
//! | `**`, a whole segment | any number of segments, none included |
//! | `*` in a segment | any characters of one segment, none included |
//! | `?` in a segment | one character of one segment |
//! | any other character | itself, case and bytes as written |
//!
//! So `*.md` is the files of `dir` itself, `**/*.md` every file below it, and
//! `archive/**` everything under `archive`. Unicode is compared byte for byte: a
//! pattern written in NFC does not take a name stored in NFD (as macOS may store
//! one), so write the name as the file system holds it.
//!
//! A problem of the declaration, which names the book and the pattern, is: a
//! pattern that is empty; that leaves `dir` (absolute, or with a `..` segment); that
//! has an empty or `.` segment; that begins with `!` (write what to leave out in
//! `exclude`); that holds a `\` (`/` is the one separator), or a `[`, `]`, `{` or
//! `}` (there is no class and no alternative); that writes `**` inside a segment
//! (`sub**`); or whose last segment has no `*` or `?` and does not end in the extension
//! above, so that it takes no file (an `exclude = ["archive"]` is told to write
//! `archive/**`). So are an `include = []`, which would take no file, and a
//! `without_front_matter` that is neither word. Two books whose directories are the
//! same or nest are refused as before, whatever their ranges.
//!
//! A file the range leaves out is not read, and a directory an `exclude` takes
//! whole (`archive/**`) is not even opened, so a name there that is no path, or a
//! directory there that cannot be read, is no error: `check` does not mention it,
//! `fmt` does not touch it, a link to a key only it writes is a link to no
//! document, and the key it writes is not taken. A document that was approved and
//! that the range comes to leave out is gone, as if its file were deleted: `stale`
//! lists its approval as broken, because no file in the books' ranges carries the
//! document. `new`
//! refuses a document whose file (the one `new --help` says of `--key`) the range leaves out, for a
//! `--key` and for the next key alike (naming the book, the path and the patterns,
//! before anything is written).
//!
//! A file in the range that has *no front matter at all* is invalid, or, with
//! `without_front_matter = "skip"`, is not a document: it is skipped, and not
//! silently. `check` gives, for each book, the files it skipped and why, beside the
//! counts of the valid and the invalid ones, and writes a line on stderr per book
//! that skipped any, `note: book spec skipped 3 files with no front matter`, so that
//! a run which shows the answer only when it fails still says that files were left
//! out. A skipped file changes no exit and is no row of `status`. A file has *no front
//! matter* when its first line with anything on it (after a leading byte order mark
//! and blank lines) does not begin with `---`: the empty file, a file that opens
//! with a heading or a paragraph, and one whose only `---` is a thematic break in
//! the middle are all such files. A file that tries to open a front matter and
//! does not is *broken*, never skipped, so a mistyped delimiter is not passed over:
//! an opening line `---` never closed, a front matter that is not YAML or not a
//! mapping, a byte order mark or blank line before the opening `---`, and a first
//! line that is `----`, `---x` or `--- x`. Under `skip`, such an opening is told as
//! "the front matter must open with a line that is exactly `---` at the start of
//! the file"; a book that does not skip tells every file as it did before it could
//! (a file that does not open with the line `---` has no front matter). A Markdown
//! file whose first line is a thematic break `---` is read as opening a front
//! matter, so under `skip` it is invalid, not skipped: exclude it, or begin it
//! otherwise.
//!
//! A file that a merge left both sides of a conflict in (`<<<<<<<`, `=======` and
//! `>>>>>>>` lines) where the conflict touches a front matter is told by `check` as
//! holding merge conflict markers, not as YAML that cannot be read, and is never
//! skipped; a conflict only in the body of a file whose front matter reads is not told.
//! When each side shows one identity and they differ, the file holds the document of
//! one of them: until the conflict is resolved, each of those documents that no other
//! file carries is `unknown`, its presence naming the file in `shown`, and neither
//! `gone` nor `invalid`; `check` and `health` give the file no `id` and list the
//! identities in `sides`. Every other document is told as it would be without the
//! file: one no file carries is `gone`. Such a document is found by its identifier
//! (`get` answers it `unknown`, an approval refuses it, and `judge retire` retires it
//! as any document that cannot be told), even with no record; a record of it that names no
//! book is read with the book of the file (when every file that may hold it is under
//! that book); `status --book` lists it under the book of the file when it has a
//! record (one with none is not a row of `status`, the file is); and another file
//! that carries one of its identifiers is invalid, as the file is, each naming the
//! other. `reach` and `units` count the file in `untold` (`sided`), and the gate of
//! `impact --within` does not pass while it is there (`sided_before`,
//! `sided_after`). When one side shows no identity, or several, the file is one whose
//! identity cannot be read, which may hold any document: every document no file
//! carries is `unknown`, its presence naming the file in `unreadable`. When every
//! side shows the one identity, the file is that document's, and invalid.
//!
//! `map` gives the range of each book as written, as `whyshelf schema` says of its
//! answer.
//!
//! ## Links to artifacts: things outside the documents
//!
//! A link may point at *artifacts*, things of the project outside the documents
//! (code, tests, data), with `target = "artifact"`; it `depends` or `informs`, never
//! `replaces` (and no book can be called `artifact`). Every such link names the
//! *space* its names are in, with `space`, itself or through a preset (below): there
//! is no space a link has when it names none, and a space no adapter offers is
//! refused, as a declaration that cannot be used. The spaces offered, and what the
//! names of each are, are listed on the page of `whyshelf_infra::shelf::artifact`.
//! The sample's `verification` book has two such
//! links, so a verification names the tests that show it holds: `cases`, test
//! functions and doc tests by the preset `test` (the space `rust-test`, below), and
//! `tests`, in the space `file` (the files of the project, by their path, compared by
//! their lines), for what cannot be named by function:
//!
//! ```text
//!   cases: [crates/cache/tests/expiry.rs::expires_after_ttl]   a file, then the test in it
//!   tests: [scripts/load.sh]                                   paths under the root, with `/`
//! ```
//!
//! The space `rust-item` holds the items of the project's Rust crates, by their
//! path (`cache::Expiry`, `cache::Expiry::check`, `cache::Kind::Soft`), as the docs
//! `cargo doc` builds know them: they are looked up in the HTML rustdoc writes in
//! the project's build directory (`CARGO_TARGET_DIR`, else `build.target-dir` of
//! the cargo settings at the root, else the one beside the root's `Cargo.toml`).
//! Finding them runs no program. A path is there or absent only when the docs of
//! its crate are built and are rustdoc's; before that, or when the build directory
//! cannot be told, it cannot be told. A link to items compares what it says:
//! `presence` (the preset `rustdoc`, below) stands on an item being there, so an
//! edit of an item changes nothing and an item renamed, moved or removed is gone;
//! `lines` or `bytes` (the preset `rustdoc-promise` is `lines`) stand on what the
//! item promises, its declaration and its docs as its page says them (for a
//! variant, its fields too; for a module, a crate, a primitive type or a keyword,
//! its docs only): an edit of a function's body, of an inherent method or of an
//! impl changes nothing of a type, while its declaration as rustdoc writes it lists
//! its public fields, its variants and, for a trait, its items' signatures (a
//! constant's declaration holds its value), so those are part of its promise, and a
//! member named on its own is its own promise; an edit of the declaration or of the
//! docs, docs written or taken away, makes the approval stale (`artifact_changed`).
//! An item whose page cannot be read as that cannot be told for such a comparison,
//! with why, and is still there for `presence`; so is an item whose own page is too
//! large (a member is found by reading its type's page, so a too-large page of the
//! type makes its members cannot-tell for presence too). The docs are held against the
//! sources they were built from before a page of them is read (below, "Keeping built
//! docs with the sources"): docs that are not of the sources as they are tell no name
//! there or absent. A name reached only through
//! a glob re-export of a public module, a member reached only through a type alias,
//! and an item hidden from the docs (`#[doc(hidden)]`) read as absent; a member a
//! type has through `Deref` or a blanket impl reads as there; a raw identifier
//! (`r#type`) is no name. rustdoc's HTML is no contract: after the toolchain is
//! raised, a declaration written another way can make an approval stale. The rules
//! and the limits are on the page of `whyshelf_infra::shelf::artifact::rust_item`.
//! A link to items, and one to what they promise:
//!
//! ```text
//!   [[book.link]]
//!   name = "rustdoc"
//!   target = "artifact"
//!   preset = "rustdoc"       # space = "rust-item", compare = "presence", means = "depends"
//!
//!   [[book.link]]
//!   name = "promised"
//!   target = "artifact"
//!   preset = "rustdoc-promise"   # space = "rust-item", compare = "lines", means = "depends"
//! ```
//!
//! ### Keeping built docs with the sources
//!
//! An adapter answers from the content of the sources it says it stands on, and one
//! that reads something built from them holds what it reads against them. The docs
//! `cargo doc` writes hold a copy of each file of a crate they document (a page of the
//! source); `rust-item` lays every such page of the crates of the project beside the
//! file of the tree it is of, the whole build at once, and when one is not the same
//! (a file edited, added to a module or taken away since the docs were built), no name
//! read from those docs is there or absent: each cannot be told, `not_of_sources`
//! (below), with the file, what was read and what to do. A re-export crosses crates,
//! so one file that differs holds back the names of every crate. Every page of the
//! source of a file of the project is compared, wherever the build directory is (the
//! root itself, with `build.target-dir = "."`, included); only the output of a build
//! script under it is not. So are docs built for some crates only (`cargo doc -p`)
//! when a crate documented depends by a path on a crate of the project they hold no
//! page of the source of: what it re-exports of that crate is written into its own
//! docs with no copy of the other's files, so such docs cannot be told (`no_trace`).
//!
//! The crates of the project are those of the manifests read: the `Cargo.toml` at the
//! root with its workspace, and, when the root has none, the `Cargo.toml` of each
//! directory at the top of the tree (not one whose name starts with `.`), each with its
//! workspace, so that a project whose crate is in a directory of its own is read. The
//! docs of any other crate (a dependency's, or one of a package those manifests do not
//! reach, deeper in a project with no manifest at its root or named by no workspace)
//! are not held, and each of their names cannot be told the same way, nor is any a
//! candidate of `moves`. A directory of the docs that cannot be listed whole (an error,
//! or a listing cut at its bound) is `unread`, with why. whyshelf builds nothing and
//! runs no program: building the docs again is the project's.
//!
//! 1. Build them in the recipe that checks, every time, before it checks: this
//!    repository's `just check` removes the docs and builds them before the books
//!    gate.
//! 2. Run the same recipe in CI, which then builds them from nothing.
//! 3. A Git hook may help by hand (`post-merge`, `post-checkout`, running the build of
//!    the docs), but a clone does not copy hooks, so do not lean on one alone.
//! 4. Know what cannot be held (the page of `whyshelf_infra::shelf::artifact::rust_item`,
//!    "What it stands on", lists it): a source a build script made and what a macro
//!    reads from outside the sources, a file read by `include_str!` or
//!    `include_bytes!`, an item re-exported from a dependency whose version moved, and
//!    docs built with other features, `cfg` or toolchain can answer old with nothing
//!    said; a crate with two files that are one page once `..` is dropped, one that
//!    reads a file outside both the project and the build directory, a tree moved with
//!    its build directory, docs that write no page of the source, and the crates of a
//!    package the manifests read do not reach cannot be told, though they may be of
//!    the sources.
//!
//! `check` still passes for such a name (an approval cannot stand on it, and one that
//! stands is unchanged by it); `stale --exit-code` does not pass while an approval pins
//! one.
//!
//! The space `rust-test` holds the test functions and the doc tests of the project's
//! Rust source, named as the page of `whyshelf_infra::shelf::artifact::rust_test`
//! says: a test function by its file, the inline modules it is in and its name
//! (`crates/cache/src/lib.rs::tests::a_fresh_entry_is_kept`), a doc test by its
//! file, the path of the item it documents and its place among that item's doc tests
//! (`crates/cache/src/lib.rs::Cache::get#1`). A function is a test when it carries
//! an attribute whose path ends in `test` (`#[test]`, `#[tokio::test]`); `#[rstest]`
//! and `#[test_case]` are not one. Finding them runs no program: the files are read
//! and lexed, never expanded or built.
//!
//! What is compared for a test function is what it holds: its own text, then the
//! items beside it in its test part (the outermost inline module on its way compiled
//! only under test, `#[cfg(test)]`, or its file when there is none: the helpers,
//! `use`s, constants and types there, other tests left out), then what it reaches in
//! other files: the modules compiled only under test that it or what it holds names
//! by a path (`common::seed()` names the module of `tests/common/mod.rs`), and those
//! every test of its target holds (one that exports a macro, stands under
//! `#[macro_use]`, or holds an `impl` of a type declared elsewhere, and the root file
//! of an integration test); the items compiled only under test in a module of code
//! that it names: an item by its name, an inherent `impl` by the name of one of its
//! items after `.` or `::` (`Cache::seeded()` holds `#[cfg(test)] impl Cache { fn
//! seeded() … }`), and a trait `impl`, a test-only derive or a `use` that every test
//! of its target or of its module reaches without a name; and the files it includes
//! by a literal path (`include!`, `include_str!`, `include_bytes!`), by their bytes.
//! The modules are read from the root file of each target of the project's manifests
//! (the ones `rust-item` reads, by the one rule of both), and a module is taken by its
//! place in its target's tree (version 2 of the interpretation): two inline modules of
//! one path, each under its own `cfg`, are each held, a module reached from a file of
//! two targets is followed in each, and a file compiled as one module both always and
//! only under test is read under each. So an
//! edit of white space, comments or docs, or of another test, changes nothing; any
//! other edit of the test, of an item beside it (so for every test of its part) or of
//! what it holds makes the approvals that name it stale, and a test renamed or removed
//! breaks them. The code under test, compiled always, is never held, `use super::*`
//! reaching it or not; nor is a fixture the test reads as it runs (`std::fs::read`):
//! name such a file whole beside the test.
//!
//! A doc test holds nothing: its text is its info string and its lines, so an edit of
//! its code or of its info string makes it stale, and the prose around it, the item it
//! documents and the code it calls do not count. It is there only in a file that a
//! library compiles always and whose doc tests cargo runs; in a binary, an integration
//! test or an example alone, in a module compiled only under test, under a
//! `doctest = false`, or under a `cfg` of a feature or a target, it cannot be told.
//!
//! What cannot be told leaves an approval as it is, with a notice: a file that cannot
//! be read, is too large or does not lex; a test not found where a macro on the way may
//! make it (an item macro call the project does not vouch for, an attribute that is
//! not inert: one that is no built-in attribute, no derive of the standard library,
//! none of the macros of crates the page of rust-test holds to write no test,
//! `KNOWN_INERT`, such as a derive of `serde` with its helper attributes or
//! `#[tokio::main]`, and none the project vouches for, each read through the `use` and
//! `extern crate` items of its module), or under a module
//! declared out of line (`mod x;`), which is not followed to find a test (name such a
//! test by the file of its module); a test whose held module or included file is not
//! there or cannot be read, that includes by a path that is no literal, or whose
//! crate's tree passes its bounds. A test in a file no crate compiles reads as there
//! and holds nothing when all of the project was read; while some of it could not be
//! read (a manifest, a module whose file cannot be read), it cannot be told. It lists
//! the test functions and the doc tests of the files a selection takes, so a link to
//! tests may declare a cover. A file where a macro may make a test, or with a doc test
//! or docs the scan does not read, is listed not whole, so its cover proves no gap; a
//! code block under a `cfg` false for doc tests (`#[cfg(test)]`,
//! `#[cfg(not(doctest))]`) is no doc test. The page lists these cases. The text is
//! made, not stored, so `diff` has nothing to set beside it. The rules and the limits
//! are on the page of `whyshelf_infra::shelf::artifact::rust_test`. A link to tests,
//! and names in it:
//!
//! ```text
//!   [[book.link]]
//!   name = "tests"
//!   target = "artifact"
//!   preset = "test"          # space = "rust-test", compare = "bytes", means = "depends"
//!
//!   tests: ["crates/cache/tests/expiry.rs::an_entry_past_its_time_expires",
//!           "crates/cache/src/lib.rs::tests::a_fresh_entry_is_kept",
//!           "crates/cache/src/lib.rs::Cache::get#1"]
//! ```
//!
//! A project may vouch for macros of its own, or of crates rust-test does not know,
//! that write no test, once for the space, in the declaration:
//!
//! ```text
//!   [space.rust-test]
//!   vouch = ["call tags", "derive my_crate::Make(make)", "attribute my_crate::wrap"]
//! ```
//!
//! A word's path is matched as the module resolves the name the macro is written by:
//! `call tags` matches `tags!` that no `use` of its module brings in (a `macro_rules!`
//! of the file, say), and a call written from `crate`, `self` or `super`, or by a name
//! a `use` brings in from such a path, cannot be vouched for, since no word starts so.
//! A call vouched for (`tags! { … }` in the place of an item) is no maker unless its
//! tokens hold a test attribute or an `include!`, and a derive or an attribute vouched
//! for is inert, its helpers with it; the listing and the reading of every name are given
//! the same words. A word is the project's: a macro vouched for that writes a test makes
//! its file whole all the same. `check` refuses a word that is none of the grammar, words
//! for a space whose adapter reads none (it names `VouchesNothing`), and words for a space
//! no adapter offers, for one kept for later and for a text that is no space. The grammar
//! of the words is on the page of rust-test.
//!
//! The space `js-test` holds the tests of the project's JavaScript and TypeScript
//! source, each by its file (one ending in `.ts`, `.tsx`, `.js` or another ending
//! its page lists), then the titles of the `describe`s it is in, outermost first,
//! then the title of its `it` or `test`, as the source writes them:
//! `tests/cart.test.ts::Cart::adds an item` (its page says how a title that holds
//! `::` is written, and which calls are a `describe` or a test). Finding them runs no
//! program: the file is lexed by whyshelf's own lexer, no expression is parsed, and
//! no runner or configuration of one is asked.
//!
//! What is compared is the test's call, from its callee to the `)` that closes it,
//! then what runs with it from the test side of the project (version 2 of the
//! interpretation): the context of its file on its way, that is the `import`s,
//! helpers, constants, hooks (`beforeEach`, …) and `vi.mock` / `jest.mock` of the top
//! of the file and the head, the hooks and the statements of each `describe` around
//! it, the other tests and the `describe`s off its way cut; the files of the test side
//! that what it holds loads by a literal relative path (`import … from "./helpers"`,
//! `require("../fixtures/cart.json")`), followed in turn, a file that is no script by
//! its bytes and a path that holds no file by its absence; and the manual mock under
//! `__mocks__` of a module it mocks. A specifier is looked for as written and, for a
//! JavaScript ending (`./helpers.js`), under the TypeScript endings a runner may load
//! (`helpers.ts`), every file found held; when none is there, with each ending added,
//! in the order its page gives. A
//! file is of the test side by its name or a directory on its path (`cart.test.ts`,
//! `test-utils.ts`, `__tests__/`, `fixtures/`, as its page lists). So an edit of white space or comments (but for the
//! white space inside a JSX text), or of another test, changes nothing; an edit of the
//! call (its title, its modifiers, its body), of a hook, a helper, an `import` or a
//! constant of its file, of a `describe` on its way, or of a file of the test side it
//! loads makes the approvals that name it stale, and a test renamed or removed breaks
//! them. The code under test, a package (`node_modules`) and the settings of a runner
//! (`setupFiles`, the `paths` of `tsconfig.json`) are not held.
//!
//! What cannot be told leaves an approval as it is, with a notice: a file that cannot
//! be read, is too large or does not lex; a test not found where a level on the way
//! has a title that is not literal (a variable, a template with `${}`, `it.each`) or
//! calls a helper that may make tests (`cases.forEach(…)`, `sharedBehaviour()`); a
//! test that loads a file of the test side that cannot be read, or loads a module by
//! no literal name (`require(name)`), or whose walk passes its bound. A test in a file
//! no configuration includes reads as there. Its names are not listed, so a link to
//! such tests declares no cover. The text is made, not stored, so `diff` has nothing
//! to set beside it. The rules and the limits are on the page of
//! `whyshelf_infra::shelf::artifact::js_test`. A link to such tests, and a name in it:
//!
//! ```text
//!   [[book.link]]
//!   name = "tests"
//!   target = "artifact"
//!   preset = "js-test"       # space = "js-test", compare = "bytes", means = "depends"
//!
//!   tests: ["tests/cart.test.ts::Cart::adds an item"]
//! ```
//!
//! The space `py-test` holds the tests of the project's Python source, each by its
//! file, the classes around it, outermost first, and its function:
//! `tests/test_cart.py::TestCart::test_adds`. It is pytest's node id without its
//! parameter part, so a parametrized test is named by its function, which holds every
//! case. A test is what pytest's default discovery makes one, read from the source:
//! a `test*` function on the module level or in a test class, which is a class whose
//! name starts with `Test` (with no `__init__` or `__new__` of its own) or one built
//! on `unittest.TestCase` or `IsolatedAsyncioTestCase`, bound by an import; its page
//! has the whole rule. pytest's configuration is read nowhere. A class is told by its
//! bases, and a base of the project is read through the module it is imported from,
//! so a class with `test*` functions of its own, built on the project's own
//! `TestCase` base, is a test class; the page's table of the bases says where reading
//! them changes an answer, and its limits. Finding them runs no program: the files
//! are lexed by whyshelf's own lexer, and no expression is parsed.
//!
//! What is compared is the test's own text (its decorators, its `def` and its body,
//! its docstring left out), then what runs with it from the test side of the
//! project: the context of its file (its imports, helpers and statements, and the
//! header, `setUp`, `setup_method` and the other methods of each class around it, the
//! other tests and the fixtures it does not ask for cut); the classes of the project
//! its class is built on; the fixtures it asks for (by its parameters, `usefixtures`,
//! `pytestmark`, `getfixturevalue`, and those that are `autouse`), found as pytest
//! finds them in its classes, its module, each `conftest.py` above it and the modules
//! the root `conftest.py` names in `pytest_plugins`, with the file of the test side
//! each is in; and the modules of the test side it imports, followed in turn. A file is
//! of the test side by its name or a directory on its path (`conftest.py`,
//! `test_cart.py`, `testing_utils.py`, `tests/`, `fixtures/`, as its page lists). So
//! an edit of white space, comments or its docstring, of another test, or of a fixture
//! it does not ask for changes nothing; any other edit of the test, or of what it
//! holds (a fixture it asks for, a `conftest.py` above it, a helper or an import of its
//! module, a class around it or one it is built on, a module of the test side it
//! imports) makes the approvals that name it stale, and a test renamed or removed
//! breaks them. The rest of the code under test, a module that is no file of the
//! project and a fixture of a package are not held: of a module of the code under
//! test, only a fixture the test asks for or a class its class is built on is held,
//! without the rest of the file.
//!
//! What cannot be told leaves an approval as it is, with a notice: a file that cannot
//! be read, is too large or does not lex; a test not found where something on the way
//! may make one (`from x import *`, a call or a store through a chain that is not
//! harmless such as `setattr(sys.modules[__name__], …)`, a class on the way built on a
//! base that is not `unittest`'s and is not read through the project to one that adds
//! nothing, as its page's table of the bases says; `runTest` of a test case of
//! `unittest` in which no `test*` name is found, which unittest runs); a test that
//! holds a file it cannot read, a module or a base that cannot be told, classes Python
//! cannot order, or a module loaded by no literal name (`importlib.import_module(name)`,
//! or a `pytest_plugins` that is no literal), or whose walk passes its bound. It
//! lists the tests of the files a selection takes, so a link to tests may declare a
//! cover. The text is made, not stored, so `diff` has nothing to set beside it. The
//! rules and the limits are on the page of `whyshelf_infra::shelf::artifact::py_test`.
//! A link to such tests, and a name in it:
//!
//! ```text
//!   [[book.link]]
//!   name = "tests"
//!   target = "artifact"
//!   preset = "py-test"       # space = "py-test", compare = "bytes", means = "depends"
//!
//!   tests: ["tests/test_cart.py::TestCart::test_adds"]
//! ```
//!
//! The parts of a file are named by the file and a path in it. The sections of a
//! Markdown file are named by the file and the headings that lead to them, outermost
//! first, each after `::`. A section runs to the next heading of its own level or a
//! higher one and holds the sections under it; what is compared is its bytes, as the
//! file writes them, so an edit of the section makes the approvals that name it stale,
//! and a heading renamed or removed breaks them. Finding them runs no program. A `:`
//! or a `\` in a file name or a heading is written `\:` or `\\`; in a YAML list, write
//! such a name in single quotes, or write `\\:` inside double quotes, so that YAML
//! does not read it first. Each such format has its word, its endings and an example
//! name in the generated list on the page of `whyshelf_infra::shelf::artifact::part`,
//! which says which are read and which are kept for later; the rules of the sections
//! are on the page of `whyshelf_infra::shelf::artifact::md_section`.
//!
//! A text that is no name of the link's space makes the document invalid, with a
//! problem that names the link, the text and why. For each name, its adapter answers
//! one of four: the thing is there (with its hash), not there, it cannot tell now
//! (with why), or the text is not a name. An approval pins, for each name of a
//! `depends` link, the hash of what is there (of its bytes, unless the link compares
//! otherwise, below), or that nothing was there: a name with nothing there yet is the
//! evidence not written yet, not a broken link. A path names a file only as written,
//! ASCII case included, on every system: where the file system does not tell case
//! apart, `justfile` still names no file `Justfile`, as for Git. Every name of a
//! document no decision went against with nothing there is told, since a wrong name is
//! pinned as absent too: `check` lists it under `absent` (the check stays clean,
//! unless the declaration says `[check] absent = "error"`, below),
//! `judge approve` under each judgement's `absent`, and its row has an
//! `artifact_absent` notice. A name its adapter cannot tell about now is listed under
//! `check`'s `unknown` (the check stays clean) with an `artifact_unknown` notice, each
//! with why, as `whyshelf schema` gives its fields; an approval that would pin one
//! is refused, and one already pinned changes nothing of
//! the approval while it lasts. `check` also writes such names on stderr, as it does
//! a gap of `warn`, one line for each cause, not for each name: what is mended is
//! the cause (the docs of a crate are built), and names of one space with an equal
//! reason share one (the adapter of `rust-item` gives one reason for each crate
//! whose docs are not built). A cause that holds back one name of one document is
//! `warning: <key> names <name> in <space>, which cannot be told: <why>`; one that
//! holds back more names of one document is `warning: <key> names <n> names in
//! <space>, which cannot be told, each for this reason: <why>; names: <names>`, and
//! of two or more documents `warning: <n> names in <space>, named by <d> documents
//! (<keys>), cannot be told, each for this reason: <why>; names: <names>` (`1 name`
//! when the documents write one name). Here
//! `<names>` is the first three names joined by `, `, followed by `, and <k> more`
//! when there are more, and `<keys>` the keys of the first three documents the same
//! way (a document with no key by its identity), so a line says which documents to
//! look at. The answer on stdout keeps every
//! name. A name with nothing there is a
//! line of its own, `…, which has nothing behind it`. A gate cannot say an approval
//! holds that stands on a name that cannot be told, so `stale` lists each name an
//! approved document pins through a `depends` link that cannot be told now in its
//! `unknown`, each as `check` lists one, and
//! `stale --exit-code` does not pass for one either, with the lines of that rule,
//! worded as a pin, on stderr (`warning: <key> pins <name> in <space>, which cannot be told now,
//! …`); its freshness is still unchanged. Afterwards:
//!
//! | the pinned artifact | now | the approval is |
//! |---|---|---|
//! | there, with hash A | there, with hash A | unchanged by it |
//! | there, with hash A | there, with hash B | `stale` (`artifact_changed`) |
//! | there | gone | `broken` (`artifact_gone`) |
//! | not there | not there | unchanged by it |
//! | not there | there | `stale` (`artifact_arrived`): the evidence came, look again |
//! | there, under one comparison | there, and the link now declares another | `stale` (`artifact_comparison_changed`): the hashes are not compared |
//! | there or not | cannot be told now (its adapter says so, gives no answer, or was not asked for the link's comparison) | unchanged by it (`artifact_unknown` notice); in `diff`, `now: "unknown"` and `changed: true`, since it is not known to be what was approved |
//!
//! "Cannot be told" is never read as "not there": only the adapter's answer says
//! that nothing is there. `diff` gives each artifact's `now` (`present`, `absent` or
//! `unknown`), and so does the artifact target of `trace`.
//!
//! A project that writes its evidence before the documents that name it may declare
//! that a name with nothing there fails the check:
//!
//! ```text
//!   [check]
//!   absent = "error"         # default "warn": listed, and the check stays clean
//! ```
//!
//! Each such name of a pending or approved document is then also a fault of `check`
//! (`faults`, of kind `absent`, with the sentence the line on stderr has otherwise) and
//! so of the gate, and no line on stderr says it; its entry of `absent` is the same,
//! with what settles it. A name of a document decided against still counts for nothing.
//! The strength is one for the whole project and has no time: the check gives the same
//! answer on every day. A declaration that writes no `[check]` checks as before.
//!
//! A project may also have `check` ask whether each pending document met the approved
//! documents it is most likely about, before it is approved:
//!
//! ```text
//!   [check]
//!   unmet = { candidates = 5, field = "unrelated", strength = "error" }   # strength: default "warn"
//!
//!   [[book.field]]           # in each book whose pending documents are asked
//!   name = "unrelated"       # the documents read and found unrelated: keys, <book>:<key> or identities
//!   type = "list"            # an optional list, and no other type
//! ```
//!
//! For each pending document of a book that declares the field, `check` takes the first
//! `candidates` documents of `related <doc> --all` and lists, under `unmet`, those it has
//! not met: it neither links to them, with any meaning (`replaces` among them), nor
//! names them in the field. Each comes with what it shares and, in `detail`, the ways
//! out in words: link to it, replace it and deprecate it with the pending document as
//! its successor, edit it and approve it again and then link to it or name it, name it
//! in the field, or deprecate it. The documents met are taken out after the cut, so one
//! settled does not bring the next in. A name in the field that names no document is
//! listed with why (`names_nothing`) and fails nothing. At `error` each pending document
//! with a document not met is a fault of `check` (kind `unmet`) and of the gate; at
//! `warn` it is a line on stderr. What the field names is left out of the words
//! `related` reads. A declaration that writes no `unmet` gets no key `unmet` and nothing
//! is computed for it.
//!
//! The list is also asked when a document never approved is approved, so that one who
//! approves first and checks after still sees it. When `judge approve` approves a
//! document never approved, whatever its standing (a denied one included), that the
//! list names, it tells the same list: the key `unmet` of the judged entry, and its
//! lines on stderr. At `error` it does not approve the document. An approval
//! that names it is refused (class `refused`, nothing written): the list is under `unmet`
//! of the error answer, and each way to meet a document in `problems`. With `--pending`
//! the document is left out (reason `unmet`, the list under `unmet` of the entry), the
//! others are approved, and what stands on it is held back as with a document refused
//! or not admitted. An item of the field that names no document never holds an approval
//! back. A document approved earlier in the same run counts as one of the candidates of
//! the next, as `check` would see it after the run. To approve it all the same, name the
//! document in the field: the approval pins that content, and nothing else is recorded.
//! Approving again a document that was approved before asks nothing, whatever stands
//! about it now (a denial after the approval included); an approval withdrawn with
//! `judge revoke` counts as never made. `check` does not list a denied document: at
//! `error` that would fail the gate for a document nobody may mean to approve, so its
//! list is told when it is approved.
//!
//! A name added to or taken from the link since is `links_changed` (`stale`). An
//! `informs` link to an artifact changes no freshness. The same name in two spaces is
//! two artifacts. Every answer that names an artifact gives its `space` beside the
//! name; `whyshelf schema` says in which field of each answer the name is. A
//! `links_changed` cause of a link to artifacts gives `space` when every name added
//! and removed is in one space (none when the link moved to another).
//!
//! What of an artifact counts is declared per link, with `compare`:
//!
//! ```text
//!   [[book.link]]
//!   name = "tests"
//!   target = "artifact"
//!   space = "file"
//!   means = "depends"
//!   compare = "lines"        # default "bytes": every byte counts; "presence": only that it is there
//!   ignore = ["//"]          # lines that start with these (after white space) do not count
//! ```
//!
//! `lines` compares the lines of the file with their white space collapsed and the
//! blank lines left out, so indentation, spacing and blank lines change nothing, and
//! neither do the lines `ignore` names (`//` takes `//`, `///` and `//!` comments; `#`
//! takes those of TOML, shell or Python). It knows no language: a comment at the end
//! of a line of code still counts, and so does every byte that is not UTF-8 (a file
//! that is no text is better compared as `bytes`). `presence` counts no content: an
//! edit changes nothing, and only an artifact that comes or goes is told. Each pin
//! keeps the comparison its hash was made with. A link whose `compare` is changed
//! afterwards makes the approvals that pinned an artifact through it `stale`
//! (`artifact_comparison_changed`), and the hashes are not compared, since they were
//! made differently: look again and approve. An artifact gone or come is told as
//! such, whatever the comparison.
//!
//! ### Presets and a default
//!
//! A *preset* names values of a link to artifacts (`space`, `compare`, `ignore`,
//! `means`), so that a link writes `preset = "<name>"` and only what differs:
//!
//! ```text
//!   [defaults]
//!   artifact = "file"        # the preset of a link that names neither a preset nor a space
//!
//!   [[preset]]
//!   name = "rust"            # a preset of the project
//!   from = "file"            # optional: the preset it starts from
//!   compare = "lines"
//!   ignore = ["//"]
//!
//!   [[book.link]]
//!   name = "code"
//!   target = "artifact"
//!   preset = "rust"
//!   means = "informs"        # a value the link writes wins over the preset's
//! ```
//!
//! Each adapter offers presets for its own space, each with its values (the page of
//! `whyshelf_infra::shelf::artifact` lists them too; both lists are generated from the
//! one list of the adapters, and a test holds them to it):
//!
//! <!-- whyshelf:presets -->
//! - `code`: `space = "file"`, `compare = "presence"`, `means = "depends"`
//! - `file`: `space = "file"`, `compare = "bytes"`, `means = "depends"`
//! - `js-test`: `space = "js-test"`, `compare = "bytes"`, `means = "depends"`
//! - `md-section`: `space = "md-section"`, `compare = "bytes"`, `means = "depends"`
//! - `py-test`: `space = "py-test"`, `compare = "bytes"`, `means = "depends"`
//! - `rustdoc`: `space = "rust-item"`, `compare = "presence"`, `means = "depends"`
//! - `rustdoc-promise`: `space = "rust-item"`, `compare = "lines"`, `means = "depends"`
//! - `test`: `space = "rust-test"`, `compare = "bytes"`, `means = "depends"`
//! <!-- /whyshelf:presets -->
//!
//! `code` suits a decision's link to the code that carries it out. Under `file`
//! every edit of the code would make the decision stale, though the decision is
//! the same; an `informs` link would notice nothing, even the file removed. Under
//! `code` an edit changes nothing, and a file removed or renamed breaks the
//! decision (`artifact_gone`). `judge moved` follows a rename, and the decision
//! holds again. `moves` can suggest the new name only from Git's renames (one
//! staged with `git mv`, or committed): a presence pin has no content to search
//! for, so after a plain `mv` it gives no candidate, with the note `no_content`.
//! A link of the preset:
//!
//! ```text
//!   [[book.link]]
//!   name = "code"
//!   target = "artifact"
//!   preset = "code"          # space = "file", compare = "presence", means = "depends"
//! ```
//!
//! A project declares its own with `[[preset]]`. One of the name of a built-in
//! preset and with no `from` replaces
//! the built-in one whole: it takes none of its values. With `from` of its own name
//! it refines the built-in one instead (`name = "file", from = "file"`); any other
//! `from` names a preset of the project first, then a built-in one. `compare` and
//! `ignore` go together: a link or preset that writes `compare` takes no `ignore`
//! from its preset, and one that writes only `ignore` keeps its preset's `compare`.
//! Without `[defaults]` there is no default, and a link that names no space is
//! refused as above. How the values are taken is stated on
//! [`expand`](domain::shelf::schema::expand): the declaration is expanded before it
//! is checked, and only the expanded values are checked, answered and pinned, so
//! editing a preset changes the next approval and never how an old pin reads (a
//! comparison that changes is `artifact_comparison_changed`, as above). A preset that
//! is not there, a cycle of `from`, a preset named twice, a preset that `replaces`,
//! a preset's `space` that is not offered or `compare` that is none (checked on the
//! preset, whether a link uses it or not), `preset` on a link into a book, and a link
//! left with no `means` are problems of the declaration, told with the others.
//! `map` gives each link to artifacts its `preset` (null when none)
//! and `preset_by_default`, and draws `preset=<name>` (`preset=<name>(default)`).
//!
//! In a Git repository an approval also records, for the approved document, each
//! upstream it pinned and each file, the Git blob its content is in, and the commit
//! `HEAD` names (a hint). Freshness never reads either: it is decided by hashes, so a
//! directory outside Git works the same, with nothing recorded to read back. Where Git
//! is there and cannot read the repository, nothing is recorded to read back either,
//! and the reading commands say so once on stderr, with what Git said. The
//! records of the ledger written before these were kept read back unchanged, and so
//! do those written before spaces were declared: a pin that names its file by `path`
//! alone is a name in the space `file`.
//!
//! ## An edit that keeps the meaning
//!
//! Any change of a hash makes the approvals that pinned it stale, a typo fixed as
//! much as a rule rewritten: whyshelf does not guess what an edit means. When a person
//! has read an edit and it keeps the meaning, `judge same <ref>` (or `--artifact
//! <name>` for an artifact, in the one space the documents link the name in; a name
//! linked in two spaces is refused) records that, with a reason. The declaration is of the edit
//! from one earlier hash to the hash now: the one the document's own approval saw, or
//! the only one stale tells as changed, or the one `--from <hash>` names when several
//! changed ones do not mean the same (then, unnamed, it is refused with the list). It
//! covers every approval that pinned that hash (its own approval, and every downstream
//! at once); an older pin, from before a change no one declared, stays a change. The
//! approvals it covers hold again: each tells the edit as a notice
//! (`self_same_meaning`, `upstream_same_meaning`, `artifact_same_meaning`) naming the
//! declaration, instead of a cause. Declarations chain (A to B, then B to C), and a
//! later edit is a change again until it is declared too. A declaration is a record of
//! the ledger like a decision: it is read on every run, never stored as a result, and
//! is refused when the document is not valid, the file is not there, or nothing
//! pinned another hash of it. A pin stale does not compare now is refused, saying why.
//! One made by mistake is taken back with `judge withdraw
//! <record id>` (the id each notice names), and the edit is a change again. `stale`
//! lists this declaration, typed, beside the other ways to settle an edit: see
//! [What settles an origin](#what-settles-an-origin).
//!
//! ## Retire a field
//!
//! Taking a field, a link or a link to artifacts out of a book's declaration leaves the
//! documents that wrote it with an entry the book does not declare: `check` tells each
//! as an unknown entry, and a document that tells one is not valid. `status --with` finds
//! the valid documents that hold a value for a field before (not those that write it
//! with nothing in it, nor invalid ones, which `check` tells after), and `fmt --drop`
//! takes the entry out of all of them after, in this order:
//!
//! 1. `status --with <field>` lists the documents that hold a value for the field
//!    (add `--book` for one book). A link is not a field to `--with`: look for the
//!    documents that write it with `check` once the declaration no longer has it.
//! 2. Take the declaration out of `.whyshelf/books.toml`. A document that still writes
//!    the entry (with a value or with nothing in it) is now not valid, and `check`
//!    tells the unknown entry: until the entry is taken out, its approval and those
//!    that stand on it are broken, not stale. Once it is out (step 4), a document
//!    that held a value reads without it, so its hash is another, and its approval
//!    is stale: this is the declaration's doing, not `fmt`'s, and those documents
//!    are approved again (`judge approve --stale`).
//! 3. `fmt --check --drop <name>` lists the files `fmt` would write and, for each, the
//!    names it would take out (`dropped` in the answer). Nothing is written.
//! 4. `fmt --drop <name>` writes them. A name every book still declares is a request
//!    error, so a declaration not taken out of every book is noticed here;
//!    where only some books declared it, a declaration not taken out shows as an
//!    empty `dropped`. `id` and `key` cannot be dropped, and a book that still
//!    declares the name keeps its entries.
//! 5. `check`. A file `fmt` leaves alone (a YAML comment in its front matter, a
//!    read-only file, a hard link, a file that changed while `fmt` ran) still tells the
//!    unknown entry, and is edited by hand; `fmt --check --drop <name>` lists it under
//!    `left_alone`, with why.
//!
//! ## An artifact that moved
//!
//! A file moved (or a Rust item renamed) is, to its approvals, a file gone: the pin
//! of the old name has nothing behind it. When a person knows the two names are one
//! thing, `judge moved <old> <new> --reason <text>` records it, one move per run. It
//! is accepted when the old name is the name some pin of an approval that stands,
//! one that pinned something there, is read as now (through the moves already
//! declared), in one space; when nothing is
//! behind it now; and when the new name has something, as the space's adapter says.
//! A move is of something that was there: a name only a document's link writes, or
//! only pinned as absent, is not known; a name
//! already moved away cannot be moved again (no pin reads as it), so a copy in two
//! steps is refused as a copy in one is (both there), and a move back is accepted.
//! Anything else is refused and writes nothing. A move onto a name that was there
//! all along is not refused: the approvals that pinned that name see what replaced
//! it as a change.
//!
//! From then on, a pin of the old name made at or before the declaration is read as a
//! pin of the new name, with the hash and the state it pinned, and a chain of moves
//! (A to B, then B to C) is followed in order of time; of two moves of one name at
//! one time, the larger record id, as for decisions. So a move that changed nothing
//! leaves the approval as it was; a move with an edit is `artifact_changed` at the new
//! name (stale, not broken, and the change is the new name's, which `stale` names as
//! the origin); a pin of a name that had nothing behind it when it was approved held
//! no content to move, and is read as written, as is a pin made after the
//! declaration. A link that still writes a name a pin was moved
//! away from (the old name, or one a chain passed) is one cause, `artifact_moved`
//! (stale): its `artifact` is the name written and its `read_as` the name to write,
//! and it is no `links_changed`. `check` lists it in `moved` and warns of it on
//! stderr. Write the name it is read as in the link and the approval holds again. A
//! cause, `get --approved` and `diff` show the name pinned and, beside it as
//! `read_as`, the name it is read as; what it is now is asked of that name. A
//! declaration is a record like the others, and `judge withdraw <record id>` takes it
//! back. `stale` lists `moves` and `judge moved` for a file that is gone, with the
//! old name filled in: see [What settles an origin](#what-settles-an-origin).
//!
//! A directory moved or a module renamed moves every name under it, and
//! `judge moved --prefix <old> <new> --reason <text>` declares them at once: the two
//! are prefixes (a directory, `src/a`; a Rust module, `app::m`; a test's file and a
//! module in it, `src/a.rs::m`; a script's file and a title, `tests/cart.test.ts::Cart`),
//! and each name an approval that stands pins, in any space, that is under `<old>` is
//! declared moved to the same name under `<new>`, one declaration for each, so that
//! `judge withdraw` takes one back. Which names are under a prefix, and what each is
//! under the new one, is each space's own grammar of names (a part of a path is never
//! cut, a Rust path breaks at `::`, a title of a test is read as in a name, and one `/`
//! at the end of a directory is as none): the adapter of the space says, and a prefix
//! that is no prefix of a space's names (a directory, for `rust-item`) has none in it.
//! A new name keeps the spelling of what follows the prefix in the old name, and is
//! `<new>` as it is typed. Every old and new name is then held to
//! the rule above in one reading, and the answer is all or none: a name under the
//! prefix that cannot be moved (something still at the old name, nothing at the new
//! one, a new name its space cannot write) is listed, each with why, in `refused`, and
//! nothing is written; so is a prefix nothing under which is pinned.
//!
//! `moves` finds the names to declare, and declares nothing. It lists every name a
//! `judge moved` could be declared of now (a name some pin of something there, of an
//! approval that stands, is read as through the moves declared) that has nothing
//! behind it, and asks the adapter of its space where it may have gone. For `file`,
//! a file there now with the content pinned comes first (`same_content`, in the
//! hash the pin was made with, among the files Git lists, or outside Git the files
//! under the root but those in a directory or of a name that starts with `.`), then
//! the renames Git's rename detection pairs between the commit the approval was made
//! at and the index (`renamed`, with Git's similarity). The index holds what `git mv`
//! and `git add` put there, so a file moved and edited is found once it is added,
//! and nothing of the work tree is read through a filter. The search for the same
//! content reads only regular files, through a symbolic link only while it stays
//! inside the root (as every reading of a file does), each of at most
//! 16 MiB, and stops at 20,000 files or 512 MiB; a name pins are read as in two
//! spaces is listed with no candidate, as `judge moved` refuses it. What could not be
//! looked at is a `note` of the name.
//!
//! For `rust-item`, the docs keep no history, so a candidate is a name the built docs
//! have now that ends as the gone one does: of the modules (a directory with an
//! `index.html`) and the items (a page `<kind>.<Name>.html`) of the crates rustdoc
//! wrote for the crates of the project (the docs of a crate that is none of the
//! manifests read are not searched), those
//! that end with the most segments in common with it, counted from the last, in each
//! crate (`app::old::m::Foo` has `app::new::m::Foo`, and not `app::other::Foo` when it
//! has the first; another crate's `http::Error`, which ends alike in two segments with
//! `myapp::http::Error`, does not hide `myapp::net::Error`, which does in one). A member `Type::m` has the members of that name of the types that
//! end as `Type` does and whose page has the anchor of `m` (the most alike in each
//! crate of those, so a type that ends alike in more segments and has no such member
//! does not hide one that has it), and the names that end as the member does,
//! as a whole (a function `m`, say), are candidates as any other, so that a member no
//! type has the anchor of has those only. When an approval pinned content (a
//! preset that compares more than presence, as `rustdoc-promise` does), a candidate
//! whose promise, hashed as the pin was, is the hash pinned is `same_content`; any
//! other is `same_end`, which is the form of a name and no evidence that it is the same
//! thing. At most 16 candidates are kept for a name: `same_content` before `same_end`,
//! and of one rank those in the crate of the gone name before the others, then by
//! name; that order decides only which are kept, for the answer is in the order of
//! candidates, then by name, and `candidates_cut` says how many were found. The bounds
//! below are shared by every gone name, searched one after another; for one, the pages
//! read for content are those of the candidates in its crate first, and a page read
//! already (the page of a member's type) is used whatever the bound, so that a bound
//! spent by the names before can leave a later one's candidate `same_end`, with
//! `scan_truncated`. The search stops at 20,000 names, 64 modules deep, 2,000 pages or
//! 512 MiB of them, and passes over a page of more than 32 MiB (`scan_truncated`,
//! `unreadable_skipped`, `too_large_skipped`); when where the docs are built cannot be
//! told, they are not built, or they are not of the sources as they are (above,
//! "Keeping built docs with the sources"), nothing is searched (`search_unavailable`,
//! which says why). A name only a public re-export reaches is not a candidate, and a
//! name renamed where it stands (`m::Foo` to `m::Bar`) has none. The crates of the
//! gone names are walked first, and the others in the order of their names. A gone
//! name counts toward a move of a prefix (below) only
//! through the candidates kept, at most 16: one whose candidate was cut does not.
//!
//! A candidate carries every move of a prefix that leads from the gone name to it, the
//! widest first: a leading part of each of the two names, or the whole of it, with the
//! same segments after it in both. The two names end with some segments alike, and the
//! segments left out of the parts are some of that end, down to none, when the parts are
//! the whole of both names (`app::old::Foo` to `app::new::Foo` is moved by `app::old` to
//! `app::new` and by the whole name; a candidate that ends alike in no segment has the
//! whole name alone). For `app::x::Foo` and `domain::x::Foo` they are `app` to
//! `domain`, `app::x` to `domain::x` and the whole name, so that a module that keeps its
//! name under another parent is moved by the parent, by itself or by each name in it.
//! When one name ends with all of the other (`app::parser::Token` and `parser::Token`),
//! they are the leading parts that keep one segment of that end on each side
//! (`app::parser` to `parser`) and the whole name.
//! When two gone names or more have candidates carrying one such move, `moves` holds
//! it as `judge moved --prefix <old> <new>` would, against what is there now, and does
//! not try whether the actor is admitted to declare it. A move that stands is listed
//! with the names it moves and the spaces whose adapter takes no prefix (as for
//! `judge moved --prefix`); one that does not stand (a name under it is still where it
//! was, say) is listed apart, with how many names it cannot move. At most 32 moves are
//! tried, and the answer counts the rest: the ones
//! tried are first the moves a candidate found the best way carries (`same_content`
//! before `same_end`), then those the most gone names have, then by the move. The moves
//! that stand are alternatives, each held alone against what is there now, and not
//! together: two of them may move the same names (`app` to `domain`, and `app::x` to
//! `domain::x` when nothing else is left under `app`; or one prefix to two places), and
//! after one is declared another that moves the same names has nothing under it (or
//! only what the first did not move), as `judge moved --prefix` then holds it.
//!
//! A space that has no way to suggest (`rust-test`, `js-test` and `py-test`) is listed in
//! `cannot_suggest`, and its names with no candidate.
//!
//! ## What settles an origin
//!
//! `stale` gives each origin (where degradations start) a `next`: the commands that
//! can settle it, as they are typed, in the order a person would try them: read
//! what changed (`diff`), then declare (`judge same`, `moves`, `judge moved`), then
//! approve. whyshelf does not guess what an edit means: `next` lists what can be
//! said and says none of it, and whyshelf runs none of it. What a person is to
//! write is a word in `<...>` (a reason, a time, a new name), which a shell reads
//! as one quoted word, so it is replaced and not left. A document is written as
//! `book:KEY`, which no other document has, or by its identity when it has no valid
//! key; an artifact by its name. Each command carries `--root=<dir>` when the run
//! had a `--root`, as the `next` of `init` does; a `--root` that is not UTF-8 text
//! gives an empty `next` and a warning on stderr.
//!
//! What can settle an origin depends on what happened there, and the last column is
//! whether `judge approve --stale` can: the rule is stated once, on the page of
//! [`domain::shelf::settle`], and this is its summary.
//!
//! | what happened | what `next` lists | `judge approve --stale` |
//! |---|---|---|
//! | a document or an artifact was edited | `diff` of an approval that holds the cause, `judge same` of the document or the artifact, and `--stale` | listed |
//! | an artifact came where there was none, or a link names something else, or compares otherwise | `diff`, and `--stale` | listed |
//! | an artifact is gone | `moves`, and `judge moved <name> '<new name>'` with the old name filled in | not listed: it is broken |
//! | an approval lapsed | `judge approve <ref> --until '<time>'` | not listed: it would approve without an expiry |
//! | an upstream has no decision | `judge approve <upstream>` | not listed: approving again changes nothing until it is decided |
//! | an upstream's approval awaits the approvals of other names (see "Who may decide") | `judge approve <upstream> --actor '<another name>'` | not listed: `--stale` holds back what stands on it until another name approves it |
//! | an upstream was replaced, or a link writes a name the artifact moved away from | nothing to type: write the link to the successor, or to the new name | not listed |
//! | an upstream was decided against, a document is not valid, or a cycle | nothing to type: mend the file, or look at the decision again | not listed |
//!
//! A `judge approve` of one document is listed only when the frame that run of one
//! meets would take the approval, read before it is run: not when an approval of it
//! is refused as [Commands](#commands) says, a cycle among the frames of approvals
//! included. What only the person writes (the name, the time) is not foreseen
//! ([`domain::shelf::order::Foreseen`]).
//!
//! An approval the frame refuses is not given in `next`: it is told in the origin's
//! `withheld`, one entry for each, with the document, which approval it is and why
//! the frame refuses it, as `whyshelf schema` gives its fields. No command is written
//! for it, and `withheld` does not depend on `--root`. Each is also a line on
//! stderr, `warning: <key> is not offered an approval <as pending | by another name |
//! with a new expiry>: <detail>`, after those
//! of the names that cannot be told now. An origin the frame refuses nothing of has an
//! empty `withheld`.
//!
//! `--stale` is listed last, and only when it would take an approval under the
//! origin. Three things to know before using it:
//!
//! - it acts on the whole shelf: every approval that is expired or stale, not only
//!   those under this origin;
//! - it approves with no expiry unless `--until` is given, so an approval that had
//!   one loses it; when an origin holds both an expiry and an edit, `--until` and
//!   `--stale` are both listed, and the second drops what the first keeps;
//! - `judge same` may be refused when approvals pinned several earlier hashes that
//!   do not mean the same: `next` gives it without `--from`, and the refusal lists
//!   the hashes, from which a person picks one and adds `--from <hash>`.
//!
//! An origin that is the declaration (a link to artifacts that now declares another
//! comparison) is no one document or artifact, so nothing is declared of it.
//!
//! Each origin also has `steps`: the commands of `next`, in the same order, each with
//! what carrying it out does (`effect`), in three words. The rule is the table
//! "What carrying one out does" on the page of [`domain::shelf::settle`]. `next` and
//! `steps` are made together, so they are empty together. The answer's `guide` is the
//! command that opens the topic `after-change` of the guide, which says what each
//! costs later: an approval made after an edit is counted by `stats` as made again,
//! with what changed under it as an origin; `judge same` and `judge moved` write no
//! approval, and `judge same` holds for one edit.
//!
//! ## What an approval saw
//!
//! `get <ref> --approved` lists what the approval that stands saw (the
//! document, its upstreams and its files), each with its content as it was approved,
//! read back from Git, or why it cannot be: `no_address` (made outside Git, by an
//! older version, or no file was there) or `address_not_readable` (the content was
//! never committed, or is not in this clone, or Git cannot read the repository or the
//! object (a warning on stderr says what Git said), or it is larger than a reading
//! reads back (a warning says it is held back)). `diff <ref>` sets each beside
//! the file now: the approved and current hash, whether it changed, and a unified
//! line diff when both are text. Both only read; putting a file back as it was is
//! Git's work (`git checkout`) and yours. A release is a Git tag: check it out and
//! `status` says what held then, because freshness is derived, never stored.
//!
//! ## Who may decide
//!
//! A project may name groups of actors and declare, for a book, which groups may
//! write each kind of judgement about its documents:
//!
//! ```toml
//! [[group]]
//! name = "maintainers"
//! members = ["ana", { name = "bo", until = "2026-12-01" }]
//!
//! [decide]                   # the records of no book: moves, the same meaning of an artifact
//! default = ["maintainers"]
//! approvals = 2              # at least the most a book asks for
//!
//! [[book]]
//! name = "requirement"
//! # ...
//! [book.decide]
//! approve = ["maintainers"]  # approve, deny, deprecate, retire, revoke, same, moved (and exempt, read for records of a release before 0.6.0)
//! since = "2026-12-01"       # the records made from then on
//! approvals = 2              # different names to approve the same content (1 to 10)
//! ```
//!
//! There is no authentication: the rule is about the name a record writes, taken
//! as declared (the name `--actor` gives, or its default as `judge approve --help`
//! says), as its time is; who
//! ran the command (`ran_by`) is read by none of these rules (the map of committers,
//! below, reads it). It
//! checks the ledger against what contributors agreed, and stops no one who writes
//! another name. `judge` refuses a record whose name the rule does not admit, and
//! writes nothing; `judge approve --stale` and `--pending` leave such a document
//! out as `not_admitted`. A record in the ledger the rule does not admit (one written
//! by hand, say) is not used, so it makes no decision stand, and `check` lists it
//! under `ledger_problems`, and does not pass, until `judge withdraw <id>` by a name the rule
//! admits to `revoke` in its book takes it back. A record made from now on names the
//! book its document is in (its key `book`); one made before is read with the book
//! the document is in now, so a rule declared over an earlier ledger is best given a
//! `since`. A project that declares no rule takes any name, as before. The rules are
//! on [`Authority`](domain::shelf::schema::Authority)'s page, and how a record is
//! read with them on [`Admit`](domain::shelf::ledger::Admit)'s.
//!
//! A rule's `approvals` (1, the default, to 10) is how many different names approve
//! the same content before an approval of its book settles
//! ([`StandingApproval::quorum`](domain::shelf::ledger::StandingApproval::quorum)). A
//! name counts once,
//! and only while its own latest approval of that content has not lapsed, whoever
//! approved last, so a document waits again once any reading it needed lapses (with
//! every reading lapsed, the approval is `expired`, its last reader told alone). Until there
//! are enough, a fresh approval is `awaiting`, listed by `status`, `get` and `check`
//! with its `awaiting`, who read it and how many are asked for (and by `check`
//! under `awaiting`, with a `note:` line on stderr, leaving it clean); a degraded
//! one keeps its level and lists the same. `stale` and `stale --exit-code` look at
//! degraded approvals only, so an awaiting document does not fail them, and `--stale`
//! does not take it: another name settles it, with `judge approve <ref>`. What stands
//! on an approval that awaits, at any freshness, an expired one included, is stale
//! through it as on a pending upstream (a cause `upstream_declared`, "unseconded"),
//! and a run of `--stale` or `--pending` holds it back as `stands_on` with
//! `upstream_is` `awaiting`; so a CI that runs `stale --exit-code` fails between the
//! first approval and the last. An edit declared to keep the meaning joins two
//! hashes only once as many different names declared that edit as one of its
//! declarations needs (the `approvals` of the record's book, of `[decide]` for an
//! artifact, over every name of the artifact's way through its moves), counted per
//! edit, never per way; `check` lists one with fewer that a pin `stale` reads now
//! meets under `same_meaning_short`, with a `note:` line, and leaves it clean.
//! `[decide]` asks for at least the most a book asks for, and reads every record a
//! book that asks for more than one name reads (no later `since`). A name that
//! declared an edit already, along the moves of every pin that
//! holds the hash, is refused a second declaration of it (`judge same`: that
//! name already declared the edit, and it awaits another name): one name counts once. The names
//! are as declared as every name is: one person who writes two names is two names.
//!
//! What a name is worth can be tied to who committed it. From a base that holds
//! `.whyshelf/commits.toml`, a map of who commits under which name, a file a change adds
//! to the ledger, and a change of `commits.toml` itself, pass the gate only if an
//! identity the base's `commits.toml` lets write it committed it; what cannot be told to
//! have been written so does not pass. The identity is the email of a commit's author,
//! which whoever commits can write, so the map protects a project where an agent
//! commits under its own Git identity and the host requires the review of a code owner
//! for every change under `.whyshelf/`, which alone keeps the first `commits.toml` and
//! the ledger before it. An agent that commits under a person's own Git settings is, to
//! Git, that person, and the rule does not stop it until signatures are read. The map
//! stands by itself and reads nothing of `books.toml`:
//!
//! ```toml
//! keepers = ["ana"]                 # identities (by id) whose commits may change this file
//!
//! [[identity]]
//! id = "ana"
//! emails = ["ana@example.org"]      # compared without regard to ASCII case
//! names = ["ana"]                   # the actor names it writes as itself
//!
//! [[identity]]
//! id = "agent"
//! emails = ["agent@example.org"]
//! names = ["coder"]
//! ran_for = { names = ["ana"], kinds = ["same"] }
//!                                   # records of these kinds for these actors, itself in ran_by
//! ```
//!
//! A record is admitted when every commit between the base and the change that touched
//! its file is by an identity that writes its actor as itself, or that writes it for the
//! actor (the record's `ran_by` one of its names, the actor and the kind in its
//! `ran_for`); a change of the map, when every such commit is by a keeper; an email no
//! identity has is refused. The base's map judges the change, so a change cannot loosen
//! the rule that judges it: a keeper first lands the identity of a new person, or a new
//! email, and the record's change runs after it. The rule is the base's alone, and it
//! reads no time. `contrast` answers it in `committed`, and so does the part `ledger` of
//! `gate`. `check` fails while `commits.toml` cannot be read, is no file, or goes, or
//! the ledger goes, through a symbolic link, and while version control leaves it out of
//! a clone. `guide commits` says what the map protects and what to do when it fails;
//! the rules are on the pages of `whyshelf_core::domain::shelf::commits` and
//! `whyshelf_core::domain::shelf::committed`.
//!
//! ## Working from several branches
//!
//! A key is a short name a branch takes at once; the identity is what a document is.
//! Two branches can take the same key, and nothing prevents it: it is found and
//! repaired. whyshelf reads only the shelf it is run on, never another branch or an
//! open pull request, so that `check` holds only what that shelf contains.
//!
//! - Push documents early and apart from the code they are about, so that they are
//!   reviewed and merged quickly. The unit is the documents the books' `cover` rules
//!   of strength `error` ask for together (in the `sample` template, a requirement,
//!   a decision that serves it and a verification that checks it), pending or
//!   approved: less than that fails `check`.
//! - Before starting and before merging, fetch and merge the main branch and run
//!   `check`. Run it in CI on pull requests too, on the result of their merge (the
//!   README, "In CI").
//! - When the main branch took a key the branch took too, renumber the branch's
//!   document, the one the main branch does not hold yet. Which one to renumber is a
//!   person's choice; this is the default. With two files of one key, `check` reports
//!   both as invalid, the main branch's too, until one is renumbered. `new` names a
//!   file after its key, so two runs of `new` that took one key wrote one file, and
//!   Git stops the merge on it: put the main branch's side back in that file and the
//!   branch's side in a file of its own, then renumber the branch's.
//! - Renumbering a document is `rekey <ref>` (name it by its identity or the end of it:
//!   its key is the one two files write). It gives the document the key `new` would take
//!   now (`new`, under Commands; `--key` gives another), puts its file where `new` would,
//!   rewrites its `key:` and the links that mean it, and removes its old file, all or
//!   none. Its identity stays, and its approvals hold, for the reason the document's
//!   hash gives under Books. A link writes a key as text, so after a merge nothing in a
//!   file says which of the two documents it meant. The approval of the document that
//!   wrote the link does (it pinned the identity it stood on), and a person does:
//!   `--follow <ref>`, `--stay <ref>` or `--both <ref>` for a document whose link means
//!   the one that is renumbered, the other, or both. `rekey` decides none by a default:
//!   it lists every document that has neither, and writes nothing. `--dry-run` says
//!   what it would write. The body of a document that names the old key is not changed
//!   (the hash covers it); `mentions` lists those that are valid, and the document
//!   renumbered.
//! - Link only keys the main branch or this branch holds. A link names a key, so a
//!   link to a document of another branch means another document once that one is
//!   renumbered: a pending document says nothing of it, and an approved one is stale
//!   through a `depends` link that changed.
//! - Two branches that approve one document each keep their record, and the later
//!   approval stands. A document whose text conflict was resolved is stale unless it
//!   is the text that approval saw: read it and approve it again.
//!
//! ## The gate on a change
//!
//! `gate` answers, for one change, what a pull request is held to, in one JSON answer
//! and in words. Its parts, in their order, are `check` (`check`), `form` (`fmt
//! --check`), `approvals` (`stale`), `ledger` (whether the ledger before is kept whole
//! after, and who committed what the change wrote, as `contrast` answers it and passes
//! by its `--exit-code`) and `within` (whether the change stays inside the
//! documents it is meant for, as `impact --within` answers it): the words of the
//! library's one list of them, [`for_each_part!`](crate::for_each_part!). Each part
//! answers as its own command does, and passes by that command's rule; the gate passes
//! when every part passes or was not asked, and could not answer when a part could not
//! ([`GateReport`](app::shelf::GateReport) holds the rule).
//!
//! - The base is given with the flags of `impact`, as its help says. Without one,
//!   `ledger` and
//!   `within` are not asked (`no_base`): only the work tree is read. By hand, the base
//!   of a branch is `--since "$(git merge-base origin/main HEAD)"`. On a pull request,
//!   the step `ynishi/whyshelf@v<version>` finds it: the first parent of the merge
//!   GitHub checks out, or, for a head checked out, the point the branch left its base,
//!   with a notice that what lands is not what was checked. It fetches the history it
//!   needs, and a base it cannot fetch fails the step.
//! - The documents a change is meant for are named by `--within <ref>...`, else by the
//!   trailers of the commits from the base to the change, those of a merged branch among
//!   them: `gate --help` says the key of the trailer and how references are split, the
//!   same for the flag and for a trailer. The trailers are not read when `--within` is
//!   given; with neither, `within` is not asked (`none_named`), and the answer says so.
//! - A word of a trailer that is no reference, or a reference a trailer writes that
//!   names no document, is a fault of the change: `within` does not pass
//!   (`fault_of_change`), and the answer names the commit. A reference of `--within`
//!   that names no document is the caller's mistake: `within` could not answer, as for
//!   `impact --within`. A `--within` with no reference, or with a word that is no
//!   reference, is a request error, told before anything is read. Trailers that
//!   cannot be read leave `within` unanswered.
//! - `check`, `form` and `approvals` read the work tree; `ledger` and `within` read the
//!   commits (or the directories). In CI the two are the same; on your machine a change
//!   not committed is seen by the first three only.
//! - `text` is the answer in Markdown, for a person (`jq -r .text`): a heading by the
//!   outcome, the ends compared and the documents named, a table of the parts, a
//!   section for each part that does not pass (what `check` found, the files not in
//!   the form, the approvals that no longer hold with the commands that can settle
//!   each, the records gone from the ledger, what was reached outside the documents
//!   named, a trailer that cannot be used, the error of a part that could not answer),
//!   the gaps the change adds, and the command that runs the gate again. It is drawn
//!   from the answer alone and decides nothing: the answer and the exit are what a
//!   program reads.
//! - `again` is that command, written from the flags the run was given (the schema of
//!   the answer says what it carries, and when it cannot be written); a line on stderr
//!   says when it cannot.
//!
//! ## Commands
//!
//! The commands, in the groups `--help` shows them in, each with its usage, its text
//! and its arguments as the definition of the command line gives them; a command that
//! has verbs is listed by its verbs. A test holds the block to the definition. The
//! shape of each answer is `whyshelf schema`'s.
//!
//! <!-- whyshelf:commands -->
//! ```text
//! whyshelf [OPTIONS] <COMMAND>
//!
//!     whyshelf: documents a project declares, linked to one another and to the files they
//!     stand on
//!
//!     --root <DIR>
//!         The project root (default: the current directory).
//!
//! Start:
//!
//!   whyshelf init [OPTIONS]
//!
//!       Start a project: the declaration and the documents of a template.
//!
//!       Write `.whyshelf/books.toml` and the documents of a template beside it, with the
//!       files they name, where no declaration is; it writes nothing when one of the files
//!       it would write is there already, and writes no approval.
//!
//!       --template <NAME>
//!           The template to write (default: `minimal`). Not with --sample.
//!           - minimal: one book of notes, with comments on how to add a field, a link and
//!           a link to files; no document
//!           - sample: four books, finding -> requirement -> decision -> verification, and
//!           one pending document of each, in one chain
//!           - qa-first: the four books of sample, with two rules loosened so checks can be
//!           written before the decisions they check; a finding, a requirement and a
//!           verification, no decision yet
//!           - experiment: the four books of sample, for checks that are measurements
//!           planned before they are run: a decision names its code, and a plan and its
//!           result are two verifications; one chain ending in a plan, with its table of
//!           what is expected
//!       --sample
//!           A shorthand for `--template sample`. Not with --template.
//!
//!   whyshelf new [OPTIONS] <BOOK|--from <PATH>> [ENTRIES]...
//!
//!       Create one new document, or every document of a file of JSON lines.
//!
//!       Create one new document, valid for its book, at the file of its key (see `--key`;
//!       never in place of a file that is there), or with `--from` every document of a file
//!       of JSON lines, all or none.
//!
//!       [BOOK]
//!           The book
//!       [ENTRIES]...
//!           More entries, `<entry>=<value>`. A list or tags field or a link takes `a,b`,
//!           or one item at a time with `<entry>+=<item>`, the `,` kept; a truth value
//!           `true` or `false`; a whole number its digits. Links are keys. Not with --from.
//!       --title <TITLE>
//!           A shorthand for the entry `title=<text>`, for a book that declares a `title`
//!           field; a book declares whether a title is required. Not with --from.
//!       --key <KEY>
//!           The key (default: the book's next number; a book of slugs needs one). Without
//!           --key, a key whose file is already there is passed over for the next number,
//!           up to 64 keys. The file is `<book dir>/<key>.md`. Not with --from.
//!       --body <BODY>
//!           The body. Not with --from.
//!       --from <PATH>
//!           Write the documents of this file, one JSON object per line (`-` is the
//!           standard input); the shape of a line is `inputs."new --from"` of `schema`. An
//!           item of a link may be `{"as": "<name>"}`, the document of the line of that
//!           name. Every line is judged before any file is written, and any line refused
//!           writes nothing; the shelf is read once. Not with <ENTRIES>, --title, --key,
//!           --body.
//!
//!   whyshelf check [OPTIONS]
//!
//!       Check the declaration, the documents and the ledger.
//!
//!       Check the declaration, the documents and the ledger: whether Git leaves out the
//!       declaration or the ledger, the books whose directory is not there, the links that
//!       cannot be followed, what no covering link reaches, and the names with nothing
//!       there and those that cannot be told now, the last two told and not wrong (a name
//!       with nothing there is wrong where the declaration says `[check] absent =
//!       "error"`).
//!
//!   whyshelf map [OPTIONS]
//!
//!       What the declaration says: every book, every link and every vocabulary.
//!
//!       What the declaration says: every book and every link, in the order the declaration
//!       writes them, with a drawing of them, and every vocabulary with its words (no count
//!       of use: that is `vocabulary`); it reads nothing else.
//!
//!   whyshelf schema [OPTIONS]
//!
//!       The JSON Schema of the answer of every command, and of the files whyshelf reads.
//!
//!       The JSON Schema of the answer of every command, and of what the declaration, a
//!       document's front matter and a record of the ledger may hold. It reads no document
//!       and no record.
//!
//!       --front-matter
//!           Also the schema of the front matter of the documents of each book, made from
//!           the declaration of this project
//!
//! Read:
//!
//!   whyshelf status [OPTIONS]
//!
//!       The documents, what was decided about each and whether it holds.
//!
//!       The documents, what was decided about each and whether it still holds; every
//!       document unless filtered. A document must pass every kind of filter given; what
//!       repeating a filter means is said by the help of each. The health is of the whole
//!       project, not of the documents listed.
//!
//!       --book <NAME>
//!           Only the documents of this book; repeat it for any of several books. A book
//!           that is not declared is a request error
//!       --standing <WORD>
//!           Only the documents at this standing, in the word an answer gives (a word that
//!           is none is a request error, told with the words there are); repeat it for any
//!           of several
//!       --readers <WORD>
//!           Only the approved documents read by this many names now, in the word an answer
//!           gives (a word that is none is a request error, told with the words there are);
//!           repeat it for any of several
//!       --where <FIELD=VALUE>
//!           Only the documents of a book that declares the field, with the value given:
//!           equal to it, or for a list or tags field holding it as an item; the text after
//!           the first `=` is the value. Repeat it for each condition a document must hold.
//!           A field no book declares, a value no book reads as the field's type, and a
//!           value left empty (`--where field=`) are request errors.
//!       --without <FIELD>
//!           Only the documents of a book that declares the field, which hold no value for
//!           it: they do not write it, or write it with nothing in it. Repeat it for each
//!           field a document must hold none of; it is one more condition beside the
//!           others, as `--where` is. A field no book declares, one that is also asked with
//!           `--where`, and one that every book that declares it requires are request
//!           errors
//!       --with <FIELD>
//!           Only the documents of a book that declares the field, which hold a value for
//!           it, whichever value: they write it with something in it. Repeat it for each
//!           field a document must hold; it is one more condition beside the others, as
//!           `--where` is, and may be given with `--where` on the same field. A field no
//!           book declares, and one that is also asked with `--without`, are request
//!           errors. It is for finding the documents that hold a field before the
//!           declaration of it is taken out
//!       --place <PATTERN>
//!           Only the documents that stand on an artifact (a Depends link to an artifact,
//!           or a pin of their approval) that lives, whole or in part, in a file the
//!           pattern takes. A file is its path; an area is written as `src/**` (a pattern
//!           is matched whole, so `src` alone takes only a file of that exact path). A
//!           pattern that is none is a request error. Repeat it for any of several; it is
//!           one more condition beside the others
//!
//!   whyshelf get [OPTIONS] <REFERENCE>
//!
//!       One document in full, with where its approval stops holding
//!
//!       <REFERENCE>
//!           The document: a key (`REQ-1`, `requirement:REQ-1`), an identifier or a short
//!           identifier.
//!       --approved
//!           Show what the approval that stands saw instead: the document, the upstreams
//!           and the artifacts, each with its content as it was approved, or why that
//!           cannot be read back
//!
//!   whyshelf trace [OPTIONS] <REFERENCE>
//!
//!       What a document links to and what links to it, transitively
//!
//!       <REFERENCE>
//!           The document: a key (`REQ-1`, `requirement:REQ-1`), an identifier or a short
//!           identifier.
//!
//!   whyshelf reach [OPTIONS] <REFERENCE>...
//!
//!       What depends on the documents named, and what they stand on.
//!
//!       What depends on the documents named and what all of them stand on: every document
//!       whose `Depends` links reach one named, transitively, the artifacts each stands on
//!       (its links now and the pins of its approval) with where each lives, and the files
//!       of the project all of it is in; what may depend on them and could not be read is
//!       counted, with a warning on stderr.
//!
//!       <REFERENCE>...
//!           The documents, each a key (`REQ-1`, `requirement:REQ-1`), an identifier or a
//!           short identifier. A reference that names no document, or several, is a request
//!           error.
//!
//!   whyshelf amendments [OPTIONS] [RECORD_ID]...
//!
//!       The amendments declared, with what each reaches and how each was judged
//!
//!       The amendments declared with `judge amend` that stand, in the order of the ledger,
//!       or only those named: each with the documents it names, the documents it reaches
//!       now (those named and every document whose `Depends` links reach one of them,
//!       transitively), each with its row, how it was judged within the amendment and,
//!       while it was not, the commands that can judge it; and whether every one was. It
//!       writes nothing.
//!
//!       [RECORD_ID]...
//!           Only the amendments of these records, by the id `judge amend` answers; every
//!           amendment that stands when none is named. An id that is no amendment that
//!           stands is a request error
//!
//!   whyshelf cover [OPTIONS]
//!
//!       What the covering links to artifacts expect, and how each stands.
//!
//!       What the covering links to artifacts expect, and how each stands: for each link
//!       that declares a `cover`, the selection of names it takes, whether every name it
//!       takes is listed, and which names are reached by a document or are a gap. A gap, a
//!       listing that is not the whole and a selection that takes nothing are told, not
//!       failed (`check` fails them).
//!
//!       --link <BOOK.LINK>
//!           Only this link, as `<book>.<link>`: the book that declares it, and its name.
//!           One that is no link to artifacts with a `cover` is a request error.
//!
//!   whyshelf unlinked [OPTIONS]
//!
//!       The documents linked neither way.
//!
//!       The documents linked neither way (look there first), those no link reaches and
//!       those that hold none, those decided against apart.
//!
//!       --book <BOOK>
//!           Only the documents of this book
//!       --no-incoming
//!           Of the two one-way lists, only the documents no link reaches. Not with
//!           --no-outgoing.
//!       --no-outgoing
//!           Of the two one-way lists, only the documents that hold no link. Not with
//!           --no-incoming.
//!
//!   whyshelf stats [OPTIONS]
//!
//!       How the work went, from the ledger and the documents.
//!
//!       How the work went, from the ledger and the documents: approvals made again, the
//!       time documents stayed pending, the runs of `judge` (one that writes no decision,
//!       as `revoke`, `same` and `withdraw`, is no run here), and the documents and
//!       artifacts that changed under approvals made again; it writes nothing.
//!
//!       --since <SINCE>
//!           Only the records at or after this time: an RFC 3339 time with an offset or `Z`
//!           (`2026-12-31T00:00:00+09:00`, `2026-12-31T00:00:00Z`), or a date `YYYY-MM-DD`
//!           (`2026-12-31`), the start of that day in UTC. A time with no offset is
//!           refused.
//!
//!   whyshelf doctor [OPTIONS]
//!
//!       The signs of what the shelf costs to keep.
//!
//!       The signs of what the shelf costs to keep, each a fact of the ledger, the
//!       declaration, a listing or the links among the documents, with the commands to look
//!       further: a file named whole where another space lists names in it, a file no
//!       listing could be made of, a document or an artifact changed under approvals made
//!       again with no declaration naming it, an artifact several documents stand on, and a
//!       pinned name with nothing behind it now. Besides, from the links and the order of
//!       the approvals alone (no threshold, and no clock), where to look first: a base left
//!       behind (documents below it approved after it), the deepest chains, the documents
//!       with the most dependants, and the old tops of deep, wide parts of the shelf. A
//!       shelf where one valid document names another valid document always has some of
//!       them. Each kind is told in its own order: the costliest first for the signs of
//!       cost, and for those of the links, the first in the order of each, entries equal in
//!       it sharing a rank. Only the first of each kind are shown, with how many there are
//!       and how many are shown, a tie at the cut shown whole with no upper bound, and the
//!       command with `--all` when any is cut. It never says what an edit meant, and writes
//!       nothing.
//!
//!       --all
//!           Show every finding of every kind, not only the first of each
//!
//!   whyshelf vocabulary [OPTIONS] [NAME]...
//!
//!       The words of each vocabulary and how many documents hold each.
//!
//!       Each vocabulary of the declaration, in the order the declaration writes them (or
//!       only those named), with each of its words and how many valid documents hold it, by
//!       book and field; a word no document holds is listed with none. A document of any
//!       standing counts, once for each word it holds; one that is not valid does not. It
//!       writes nothing.
//!
//!       [NAME]...
//!           Only this vocabulary; repeat it for several. Without one, every vocabulary. A
//!           name that is no vocabulary of the declaration is a request error
//!
//!   whyshelf related [OPTIONS] <REFERENCE|--draft <PATH>>
//!
//!       The approved documents a document or a draft is about, ranked.
//!
//!       The approved documents a document or a draft is about, ranked by the tags, the
//!       words and the artifacts each shares with it, each with what it shares: of a
//!       document of any standing, or of a draft that is no document yet (its text, the
//!       words of its tags and the names of the artifacts it is about). A document is a
//!       candidate when an approval stands about it, at any freshness. The order only
//!       ranks: no number is given, and nothing is decided. Only the first are shown, with
//!       how many there are, and the command with `--all` when any is cut. It writes
//!       nothing.
//!
//!       [REFERENCE]
//!           The document: a key (`REQ-1`, `requirement:REQ-1`), an identifier or a short
//!           identifier. Not with --tag, --artifact.
//!       --draft <PATH>
//!           A draft that is no document yet: the text of this file, whole, a front matter
//!           in it read as text too (`-` is the standard input), its path from the
//!           directory the command runs in.
//!       --tag <WORD>
//!           A word of a tag of the draft, read in every vocabulary that has it (a word no
//!           vocabulary has is a request error); may be repeated. Not with <REFERENCE>.
//!       --artifact <NAME>
//!           An artifact the draft is about, by its name as a link writes it (in the space
//!           of files, its path under the root), taken in every space a document writes it
//!           in; may be repeated. Not with <REFERENCE>.
//!       --place <PATTERN>
//!           Leave out the candidates that stand on no artifact living, whole or in part,
//!           in a file the pattern takes (a file is its path, an area is written as
//!           `src/**`, as for `status --place`); the order of the others is the order
//!           without it. Repeat it for any of several. A pattern that is none is a request
//!           error
//!       --all
//!           Show every candidate, and every word each shares, not only the first
//!
//!   whyshelf guide [OPTIONS] [TOPIC]
//!
//!       The guide: how the commands are used, in the order of the work.
//!
//!       One topic of the guide, as text, with the commands it gives, each made from this
//!       command line and carrying the `--root` the run had. It reads nothing of the
//!       project and writes nothing.
//!
//!       [TOPIC]
//!           The topic (default: `start`).
//!           - start: Start a project, check it and approve its first documents
//!           - adopt: Bring a project that already exists onto a shelf
//!           - write: Write a document, link it, check it and approve it
//!           - before-change: Before a change: what it reaches, and whether it stays inside
//!           - after-change: After a change: what each command of stale does, and costs
//!           later
//!           - wide: A change that makes many approvals stale
//!           - tests: Test functions under cases, files under tests, and moving between
//!           them
//!           - commits: Who may commit a record under which name, as the gate checks it
//!           - project: A section for a project's own guide for contributors
//!
//! After a change:
//!
//!   whyshelf impact [OPTIONS] <--since <SINCE>|--before <BEFORE>>
//!
//!       Whether a change makes approvals not hold.
//!
//!       Whether a change makes approvals not hold: the project before and after it, read
//!       the same one way and each judged at one time, and for every document whether its
//!       approval held, holds, and whether the change adds a cause that makes it not hold,
//!       by the rule `stale` uses, with where it starts, or what cannot be told. The way is
//!       the flags': through Git (`--since`) or through two directories (`--before`); an
//!       end that cannot be opened as asked is a request error. With `--within`, it also
//!       answers for every document whether the change reaches it and, if so, whether it is
//!       inside the reach of the documents named as the project stood before the change. It
//!       writes nothing.
//!
//!       --since <SINCE>
//!           The commit before the change: a revision Git reads. Each end read through Git
//!           is converted by its own `.gitattributes`, and no filter driver is run. Only
//!           the repository's attributes convert a file, not those of your own settings.
//!           Not with --before, --after.
//!       --until <UNTIL>
//!           The commit after the change (default `HEAD`). Needs --since. Not with --index,
//!           --before.
//!       --index
//!           The index after the change: what is staged. A path added with `git add -N`
//!           reads there as an empty file. Needs --since. Not with --until, --before.
//!       --before <BEFORE>
//!           The directory of the project before the change (whyshelf makes none: `git
//!           worktree add --detach <dir> <rev>` makes one). Not with --since, --until,
//!           --index.
//!       --after <AFTER>
//!           The directory of the project after the change (default the project root).
//!           Needs --before. Not with --since.
//!       --within <REFERENCE>...
//!           The documents the change is meant for, each a key (`REQ-1`,
//!           `requirement:REQ-1`), an identifier or a short identifier, each read at the
//!           end before the change, or at the end after when it names nothing before (a
//!           document the change adds). A key only the ledger knows before the change names
//!           the identity it had then; to name a document that took that key since, give
//!           its identifier. Their reach is the documents named and those that depend on
//!           them, transitively, on the shelf before the change. A reference that names no
//!           document, or several, is a request error.
//!       --exit-code
//!           Exit 1 when the gate on the documents named does not pass, otherwise 0. The
//!           verdicts and when the gate passes are on the page of the library's
//!           `domain::shelf::within`. Needs --within.
//!
//!   whyshelf contrast [OPTIONS] <--since <SINCE>|--before <BEFORE>>
//!
//!       Two revisions of the project side by side.
//!
//!       Two revisions of the project side by side: each read by its own declaration and
//!       ledger, the same one way and each judged at one time, every document on the side
//!       or sides it is on, with its file, standing and holding there and whether its
//!       content is the same; each book and each covering link with what each side declares
//!       and holds (the gaps at one side only told). A side with no declaration, or one
//!       that cannot be used, is that side's answer. It compares the two ends as given: for
//!       what a branch changed since it left another, give `--since $(git merge-base A B)
//!       --until B`. It also says whether the ledger before is kept whole after, and
//!       whether who committed what the change wrote may write it, by the side before's
//!       `.whyshelf/commits.toml`. The ledger only grows: a decision is taken back by a
//!       record that withdraws it, so every record of the side before is expected in the
//!       side after, and one that is gone or rewritten is told with the documents it is
//!       about. It writes nothing.
//!
//!       --since <SINCE>
//!           The commit before the change: a revision Git reads. Each end read through Git
//!           is converted by its own `.gitattributes`, and no filter driver is run. Only
//!           the repository's attributes convert a file, not those of your own settings.
//!           Not with --before, --after.
//!       --until <UNTIL>
//!           The commit after the change (default `HEAD`). Needs --since. Not with --index,
//!           --before.
//!       --index
//!           The index after the change: what is staged. A path added with `git add -N`
//!           reads there as an empty file. Needs --since. Not with --until, --before.
//!       --before <BEFORE>
//!           The directory of the project before the change (whyshelf makes none: `git
//!           worktree add --detach <dir> <rev>` makes one). Not with --since, --until,
//!           --index.
//!       --after <AFTER>
//!           The directory of the project after the change (default the project root).
//!           Needs --before. Not with --since.
//!       --all
//!           List every document, the same at both sides too; by default those that are the
//!           same at both sides are only counted
//!       --exit-code
//!           Exit 1 when the gate of contrast does not pass (the ledger before kept whole
//!           after, and who committed what the change wrote), otherwise 0. What differs in
//!           the documents does not change the exit
//!
//!   whyshelf gate [OPTIONS]
//!
//!       The gate on a change: every part of it, in one answer.
//!
//!       The gate on a change, in one answer: `check`, `fmt --check` and `stale` on the
//!       work tree, and, with a base (`--since` or `--before`, the flags of `impact`),
//!       whether the ledger before is kept whole after and who committed what the change
//!       wrote may write it (`contrast`) and, when the change names the documents it is
//!       meant for, whether it stays inside them (`impact --within`). Each part answers as
//!       its own command does; an end that cannot be opened is answered as `contrast`
//!       answers it. It writes nothing.
//!
//!       --since <SINCE>
//!           The commit before the change: a revision Git reads. Each end read through Git
//!           is converted by its own `.gitattributes`, and no filter driver is run. Only
//!           the repository's attributes convert a file, not those of your own settings.
//!           Not with --before, --after.
//!       --until <UNTIL>
//!           The commit after the change (default `HEAD`). Needs --since. Not with --index,
//!           --before.
//!       --index
//!           The index after the change: what is staged. A path added with `git add -N`
//!           reads there as an empty file. Needs --since. Not with --until, --before.
//!       --before <BEFORE>
//!           The directory of the project before the change (whyshelf makes none: `git
//!           worktree add --detach <dir> <rev>` makes one). Not with --since, --until,
//!           --index.
//!       --after <AFTER>
//!           The directory of the project after the change (default the project root).
//!           Needs --before. Not with --since.
//!       --within <REFERENCE>...
//!           The documents the change is meant for, as for `impact --within`; without it,
//!           the values of the `Whyshelf-Within` trailers of the commits of the change are
//!           read (`--since` only). References are split at white space (new lines too) and
//!           at `,`, as the value of a trailer is. Needs one of --since, --before.
//!
//!   whyshelf stale [OPTIONS]
//!
//!       The approvals that no longer hold, with where each starts to fail.
//!
//!       The approvals that no longer hold, strongest first, with where each starts to
//!       fail, and for each origin the commands that can settle it with what each does;
//!       `guide` opens the topic `after-change`.
//!
//!       --exit-code
//!           Exit 1 when any approval does not hold (as `git diff --exit-code`), or stands
//!           on a name that cannot be told now, so a script or CI can fail on it; without
//!           it the exit is 0
//!
//!   whyshelf units [OPTIONS]
//!
//!       The approvals that no longer hold, in units of work that share nothing.
//!
//!       The approvals that no longer hold, divided into units of work that share nothing:
//!       no unit stands on an artifact that lives in a file another stands on, on a
//!       document of another, or on an upstream outside them that holds another back; each
//!       unit with its documents in the order `judge approve --stale` takes them, the files
//!       its artifacts live in, and the upstreams it waits on. It writes nothing.
//!
//!       --pending
//!           Divide the pending documents too
//!
//!   whyshelf diff [OPTIONS] <REFERENCE>
//!
//!       Each item of an approval, as approved and as it is now.
//!
//!       Each item of the approval that stands about a document, as it was approved and as
//!       it is now, with a line diff where both are text.
//!
//!       <REFERENCE>
//!           The document: a key (`REQ-1`, `requirement:REQ-1`), an identifier or a short
//!           identifier.
//!
//!   whyshelf moves [OPTIONS]
//!
//!       The pinned names with nothing behind them now, and where they may be.
//!
//!       The names approvals pinned something at that have nothing behind them now (read
//!       through the moves declared), each with the documents that pin it and where its
//!       space's adapter suggests it moved (for files: the same content, then Git's renames
//!       since the approval); it declares nothing and writes nothing.
//!
//! Judge:
//!
//!   whyshelf judge approve [OPTIONS] [REFERENCES]...
//!
//!       The document is sound as it is now
//!
//!       [REFERENCES]...
//!           The documents, each a key (`REQ-1`, `requirement:REQ-1`), an identifier or a
//!           short identifier. Without --stale and --pending, they are judged in the order
//!           written, each decided on the ledger as the ones before it left it, on one
//!           reading of the project, and all written together or none when one is refused;
//!           write an upstream before what stands on it. A run of --stale or --pending
//!           takes its documents upstream first by the links. Not needed with --stale or
//!           --pending.
//!       --stale
//!           Approve again, in one run, every approval that is expired or stale and would
//!           hold once approved; the rest are left out, each with a warning on stderr. It
//!           takes no document without --pending. Needs --reason. Not with --again,
//!           --amendment.
//!       --pending
//!           Approve, in one run, every pending document (never approved, or every approval
//!           withdrawn) that would hold once approved, or only the documents named, each
//!           pending, and the pending documents they stand on through `depends` links; the
//!           rest are left out, each with a warning on stderr (may be given with --stale,
//!           as one run). Needs --reason. Not with --again, --amendment.
//!       --again
//!           Approve even a document whose approval would only repeat the actor's own (same
//!           pins, same expiry, by one who approved that content), for a person who read it
//!           again; without it, such a document is left out, with a warning on stderr.
//!           Another actor's approval of the same content is written without it, and so is
//!           one within an amendment (--amendment) that the approval that stands is not
//!           made within: neither is a repeat. Not with --stale, --pending.
//!       --reason <REASON>
//!           Why
//!       --actor <ACTOR>
//!           Who answers for what the command records (default: `WHYSHELF_ACTOR`, else
//!           Git's `user.name`).
//!       --ran-by <NAME>
//!           Who ran the command, when not the one who answers for it (default:
//!           `WHYSHELF_RAN_BY`, else no one).
//!       --until <UNTIL>
//!           When the approval lapses: an RFC 3339 time with an offset or `Z`
//!           (`2026-12-31T00:00:00+09:00`, `2026-12-31T00:00:00Z`), or a date `YYYY-MM-DD`
//!           (`2026-12-31`), the start of that day in UTC. A time with no offset is
//!           refused.
//!       --amendment <RECORD_ID>
//!           Judge the document within this amendment (`judge amend`), which must reach it.
//!           Not with --stale, --pending.
//!
//!   whyshelf judge deny [OPTIONS] <REFERENCES>...
//!
//!       The document is refused as it is now
//!
//!       <REFERENCES>...
//!           The documents, each a key (`REQ-1`, `requirement:REQ-1`), an identifier or a
//!           short identifier. They are judged in the order written, each decided on the
//!           ledger as the ones before it left it, on one reading of the project, and all
//!           written together or none when one is refused; write an upstream before what
//!           stands on it.
//!       --reason <REASON>
//!           Why
//!       --actor <ACTOR>
//!           Who answers for what the command records (default: `WHYSHELF_ACTOR`, else
//!           Git's `user.name`).
//!       --ran-by <NAME>
//!           Who ran the command, when not the one who answers for it (default:
//!           `WHYSHELF_RAN_BY`, else no one).
//!
//!   whyshelf judge deprecate [OPTIONS] <REFERENCES>...
//!
//!       The document is to be replaced
//!
//!       <REFERENCES>...
//!           The documents, each a key (`REQ-1`, `requirement:REQ-1`), an identifier or a
//!           short identifier. They are judged in the order written, each decided on the
//!           ledger as the ones before it left it, on one reading of the project, and all
//!           written together or none when one is refused; write an upstream before what
//!           stands on it.
//!       --successor <SUCCESSOR>
//!           A document that replaces it (checked against its `replaces` links)
//!       --reason <REASON>
//!           Why
//!       --actor <ACTOR>
//!           Who answers for what the command records (default: `WHYSHELF_ACTOR`, else
//!           Git's `user.name`).
//!       --ran-by <NAME>
//!           Who ran the command, when not the one who answers for it (default:
//!           `WHYSHELF_RAN_BY`, else no one).
//!       --amendment <RECORD_ID>
//!           Judge the document within this amendment (`judge amend`), which must reach it.
//!
//!   whyshelf judge retire [OPTIONS] <REFERENCES>...
//!
//!       The document is no longer kept
//!
//!       <REFERENCES>...
//!           The documents, each a key (`REQ-1`, `requirement:REQ-1`), an identifier or a
//!           short identifier. They are judged in the order written, each decided on the
//!           ledger as the ones before it left it, on one reading of the project, and all
//!           written together or none when one is refused; write an upstream before what
//!           stands on it.
//!       --reason <REASON>
//!           Why
//!       --actor <ACTOR>
//!           Who answers for what the command records (default: `WHYSHELF_ACTOR`, else
//!           Git's `user.name`).
//!       --ran-by <NAME>
//!           Who ran the command, when not the one who answers for it (default:
//!           `WHYSHELF_RAN_BY`, else no one).
//!       --amendment <RECORD_ID>
//!           Judge the document within this amendment (`judge amend`), which must reach it.
//!
//!   whyshelf judge revoke [OPTIONS] --reason <REASON> <REFERENCES>...
//!
//!       Withdraw the decision that stands about the document
//!
//!       <REFERENCES>...
//!           The documents, each a key (`REQ-1`, `requirement:REQ-1`), an identifier or a
//!           short identifier. They are judged in the order written, each decided on the
//!           ledger as the ones before it left it, on one reading of the project, and all
//!           written together or none when one is refused; write an upstream before what
//!           stands on it.
//!       --reason <REASON>
//!           Why
//!       --actor <ACTOR>
//!           Who answers for what the command records (default: `WHYSHELF_ACTOR`, else
//!           Git's `user.name`).
//!       --ran-by <NAME>
//!           Who ran the command, when not the one who answers for it (default:
//!           `WHYSHELF_RAN_BY`, else no one).
//!
//!   whyshelf judge amend [OPTIONS] --reason <REASON> <REFERENCE>...
//!
//!       Declare a change to approved documents as one unit, and list the documents it
//!       reaches.
//!
//!       Declare that a change of the approved documents named is meant, as one unit with
//!       its reason, and list the documents it reaches: those named and every document
//!       whose `Depends` links reach one of them, transitively, each with its row and the
//!       commands that can judge it within the amendment. It writes one record and no
//!       approval, so no approval holds or fails by it. Each document it reaches is then
//!       judged on its own, by `judge approve`, `judge deprecate` or `judge retire` with
//!       `--amendment` and the id it answers; `amendments` shows how each was judged.
//!
//!       <REFERENCE>...
//!           The approved documents the change is of, each a key (`REQ-1`,
//!           `requirement:REQ-1`), an identifier or a short identifier. A reference that
//!           names no document, or several, is a request error.
//!       --reason <REASON>
//!           Why they change
//!       --actor <ACTOR>
//!           Who answers for what the command records (default: `WHYSHELF_ACTOR`, else
//!           Git's `user.name`).
//!       --ran-by <NAME>
//!           Who ran the command, when not the one who answers for it (default:
//!           `WHYSHELF_RAN_BY`, else no one).
//!
//!   whyshelf judge same [OPTIONS] --reason <REASON> [REFERENCES]...
//!
//!       Declare that an edit keeps the meaning of what it changed.
//!
//!       Declare that an edit keeps the meaning: the approvals that pinned the hash before
//!       it stay fresh, with a notice.
//!
//!       [REFERENCES]...
//!           The documents edited, in order. Not needed with --artifact.
//!       --artifact <NAME>
//!           An artifact, by its name as a link writes it (for the space `file`, its path
//!           under the root), in the one space the documents link it in; may be repeated
//!       --from <HASH>
//!           The earlier hash the edit was read from (`sha256:...`), for one document or
//!           file, when approvals pinned several that do not mean the same.
//!       --reason <REASON>
//!           Why the meaning is kept
//!       --actor <ACTOR>
//!           Who answers for what the command records (default: `WHYSHELF_ACTOR`, else
//!           Git's `user.name`).
//!       --ran-by <NAME>
//!           Who ran the command, when not the one who answers for it (default:
//!           `WHYSHELF_RAN_BY`, else no one).
//!
//!   whyshelf judge moved [OPTIONS] --reason <REASON> <OLD> <NEW>
//!
//!       Declare that an artifact moved from one name to another.
//!
//!       Declare that an artifact moved from one name to another, one move per run: an
//!       approval's pin of something at the old name, made at or before the declaration, is
//!       read as a pin of the new one, with the hash it pinned (a pin of the old name as
//!       absent is read as written). The old name has nothing behind it now and the new one
//!       has something, as the space's adapter says.
//!
//!       <OLD>
//!           The old name (for the space `file`, its path under the root): the name a pin
//!           of something there, of an approval that stands, is read as now, in the one
//!           space it is in. With `--prefix`, the prefix the names are under now
//!       <NEW>
//!           The new name, in the same space. With `--prefix`, the prefix they are moved
//!           under
//!       --prefix
//!           Move every name under a prefix: OLD and NEW are prefixes (a directory, a
//!           module, a file and a path in it), and each space's adapter says which of the
//!           names pinned are under OLD and what each is under NEW. Every name an approval
//!           pins under OLD (in any space) is declared moved to the same name under NEW,
//!           one declaration for each, in one run: all or none
//!       --reason <REASON>
//!           Why it is the same thing
//!       --actor <ACTOR>
//!           Who answers for what the command records (default: `WHYSHELF_ACTOR`, else
//!           Git's `user.name`).
//!       --ran-by <NAME>
//!           Who ran the command, when not the one who answers for it (default:
//!           `WHYSHELF_RAN_BY`, else no one).
//!
//!   whyshelf judge withdraw [OPTIONS] --reason <REASON> <RECORD_ID>...
//!
//!       Withdraw decisions or declarations by their record
//!
//!       <RECORD_ID>...
//!           The ids of the records, as answers and notices show them
//!       --reason <REASON>
//!           Why
//!       --actor <ACTOR>
//!           Who answers for what the command records (default: `WHYSHELF_ACTOR`, else
//!           Git's `user.name`).
//!       --ran-by <NAME>
//!           Who ran the command, when not the one who answers for it (default:
//!           `WHYSHELF_RAN_BY`, else no one).
//!
//!   whyshelf judge reinterpret [OPTIONS] [REFERENCES]...
//!
//!       Raise the pins that read the same under this whyshelf's interpretation.
//!
//!       Raise the pins whose hash is the same under this whyshelf's interpretation and was
//!       made under an older version of it, and those whose content, read under the version
//!       of its space they were made under (a space that keeps it), is unchanged: one
//!       declaration for each approval, with the record of the hashes when a space is
//!       raised; the approval is not written again (who approved, why, the expiry and the
//!       readers stay). With nothing to raise, nothing is written. `check` says how many
//!       pins there are.
//!
//!       [REFERENCES]...
//!           The documents whose approvals' pins to raise; every approval that stands when
//!           none is named
//!       --actor <ACTOR>
//!           Who answers for what the command records (default: `WHYSHELF_ACTOR`, else
//!           Git's `user.name`).
//!       --ran-by <NAME>
//!           Who ran the command, when not the one who answers for it (default:
//!           `WHYSHELF_RAN_BY`, else no one).
//!       --dry-run
//!           Make the records and write none: the answer shows the records a run that
//!           writes would write (their ids and time are this run's), and the pins left
//!           stale with why. Who acts is asked as for a run that writes
//!
//! Repair:
//!
//!   whyshelf fmt [OPTIONS]
//!
//!       Write every document's file in the one form `new` writes.
//!
//!       Write every document's file in the one form `new` writes, when that changes no
//!       reading of it; a file it cannot write so is left as it is, and listed with why.
//!       With `--drop` it also takes entries out of the files, and says which names it took
//!       out of which file: the help of `--drop` says which entries.
//!
//!       --check
//!           Write nothing: list the files not in the form, those it would write and those
//!           it would leave alone apart, and exit 1 when there is any of either; with
//!           `--drop`, the names it would take out of each file too
//!       --drop <NAME>
//!           Take the entry of this name out of every file whose book does not declare it
//!           (a field, a link or a link to artifacts taken out of the declaration of the
//!           books); an entry of that name in a book that declares it stays. A name that is
//!           `id` or `key`, or that every book declares, or that is empty is a request
//!           error, and nothing is written. Repeat it for each name
//!
//!   whyshelf rekey [OPTIONS] <REFERENCE>
//!
//!       Give one document a new key, and rewrite the links that mean it.
//!
//!       Give one document a new key, and rewrite the links that mean it: for two documents
//!       of one key after a merge, the one to renumber. The identity stays. Each document
//!       that writes the old key in a link is decided by the approval that stands about it
//!       (what it pinned) or by `--follow`, `--stay` or `--both`; one that is neither is
//!       refused with every such document listed, and nothing is written. The files are
//!       written all or none, and the ledger is not written.
//!
//!       <REFERENCE>
//!           The document that takes the new key: a key (`REQ-1`, `requirement:REQ-1`), an
//!           identifier or a short identifier; a key that two files write names two
//!           documents, so give its identifier.
//!       --key <KEY>
//!           The new key (default: the book's next number); it must be free. The file is
//!           `<book dir>/<key>.md`.
//!       --follow <REF>
//!           A document whose link to the old key means the document that takes the new
//!           key: it is rewritten to the new key. Repeat it for each
//!       --stay <REF>
//!           A document whose link to the old key means the other document that writes it:
//!           it is left as it is. Repeat it for each
//!       --both <REF>
//!           A document whose link to the old key means both: it keeps the old key and
//!           gains the new one. Repeat it for each
//!       --dry-run
//!           Plan and check as before a write, and write nothing
//! ```
//! <!-- /whyshelf:commands -->
//!
//! `<command> --help` says the same of each command; the forms of a reference and of a
//! time, the marks of an entry and the defaults are said there, and the bullets below
//! do not say them again. The commands are verbs at the top level all the same.
//!
//! - The parts of `gate` are the words of the library's one list of them, in its order,
//!   [`for_each_part!`](crate::for_each_part!): the keys of its `parts`, and the rows of
//!   its `text`.
//! - A `<ref>` is one of the forms `get --help` says. It is read once, into one type,
//!   before anything runs: a reference that is not one, a book that is not declared,
//!   or a key the book's grammar refuses is told as such, not as "not found".
//! - `judge` takes several references and decides them in the order `judge deny --help`
//!   says (so `judge approve REQ-1 DEC-1` frames DEC-1 on REQ-1's new approval).
//! - `judge approve` leaves out a document whose approval would only repeat the
//!   reading of the one who approves (the rule is on
//!   [`ApprovalKind`](domain::shelf::ledger::ApprovalKind)): the approval it would
//!   make pins exactly what the standing one pins (the document's hash; each
//!   upstream's link, identity, key and hash; each artifact's link, space, name,
//!   comparison, and whether it was there and its hash), the actor is one of those
//!   who approved that content since anything else was decided about the document
//!   ([`Readers`](domain::shelf::ledger::Readers)), and `--until` gives the expiry
//!   both that actor's latest approval of it and the approval that stands have,
//!   which has not passed (none and none, or the same time, which must still be
//!   after now: an expiry already past is refused, as for any approval).
//!   Once the approval that stands lapsed, anyone's approval of it approves it again. Addresses, the revision and why are not
//!   compared, and freshness is not asked: an approval stale only through an
//!   upstream (one pending, say) is left out too, as a new one would be as stale.
//!   An edit kept by `judge same` is a new hash, so that document is approved.
//!   Another actor's approval of the same content with the expiry of the approval
//!   that stands is a second reading, written in every project; one with another
//!   expiry moves when the document lapses and is an approval made again, as is an
//!   actor's whose own approval of it expired.
//!   No record is written for one that repeats; it is listed under `left_out` with
//!   the reason `repeats` (it is the repeat that is told, not a freshness), as
//!   `--stale` lists one, and written on stderr as `warning: <key> was not approved
//!   again: <detail>; pass --again to approve it anyway`. Leaving out is no refusal: the
//!   others of the run are judged and written as before, and a run that leaves out
//!   every document writes nothing and answers. The actor (`--actor`), and who ran the
//!   command (`--ran-by`) with it, as `judge approve --help` says their defaults, is
//!   asked once per run, after every
//!   reference resolves and every expiry is after now, and before any document is
//!   decided, since what an approval is depends on who makes it: with no name the
//!   run fails, even one that would only leave out repeats, which answered before
//!   second readings were written. One whose `depends` link names an
//!   artifact that cannot be told now is refused as before. A document decided
//!   against, a pending one, and one whose approval was withdrawn with
//!   nothing before it are approved as before; withdrawing a later approval leaves
//!   the earlier one standing, and it is that one that is compared. `--again` makes
//!   the approval anyway, for a person who read the document again and wants that
//!   recorded (it is counted as an approval made again by `stats`; a second reading
//!   is not). In the library,
//!   [`ShelfApp::judge`](app::shelf::ShelfApp::judge) and `judge_all` return a
//!   [`JudgedAll`](app::shelf::JudgedAll), the records written and those left out.
//! - `judge approve --stale` approves again, in one such run, every
//!   approval whose standing is `expired` or `stale` and that would hold once
//!   approved, each after every one of them it stands on (the rule is on
//!   [`upstream_first`](domain::shelf::order::upstream_first)); no order of books is
//!   read. A pending document is not touched (it was never approved) unless
//!   `--pending` is given too, below. Every other
//!   approval that does not hold is left out, never in silence, with a `reason`:
//!   `broken` (it is broken now: an artifact pinned there that is gone, an upstream
//!   that is not valid, a cycle), `refused` (the approval would be refused now, as
//!   below: an upstream decided against, an artifact that cannot be told), or
//!   `stands_on` (a `depends` link names a document that is broken, pending, whose
//!   approval awaits other names (see "Who may decide"), or
//!   itself left out for any reason but `repeats` or `second_reading`; a pending one is approved first, with `judge approve`
//!   or in the same run with `--pending`), or
//!   `repeats` (it was stale only through its upstream's upstream, whose hash is new,
//!   and the run approved its upstream again: nothing it pinned changed, so it holds
//!   again with no new approval, as `judge approve` leaves out one that would
//!   repeat; such a document stands, and holds back nothing on it), or
//!   `second_reading` (an approval now would be of the content that stands by an
//!   actor who has not approved it, as when another person's run takes one stale
//!   only through its upstream's upstream; an expired approval is approved again
//!   by anyone's run: a run that chooses
//!   its documents by a rule did not read them, so it writes no second reading,
//!   which is made by naming the document with `judge approve`; such a document
//!   stands too, and holds back nothing on it), or `not_admitted` (who may decide
//!   does not admit the actor to approve in the document's book, see "Who may
//!   decide"; the others are approved, and what stands on it is held back as
//!   `left_out`; `--pending` leaves one out the same way). Each is
//!   listed under `left_out`, and written as a line on
//!   stderr: `warning: <key> is broken and was not approved again (<kinds>)`, or
//!   `warning: <key> was not approved again: <detail>`. A name with nothing there is
//!   pinned as absent, as by any approval, listed in the judgement's `absent`, and
//!   written on stderr as `warning: <key> pins <name> in <space>, which has nothing
//!   behind it`; what is never approved again is an artifact pinned there and gone.
//!   Leaving out is no failure. One `--until` applies to every approval of the run
//!   (an expiry an approval had before is not carried over), and one not after now
//!   is refused, even when nothing is stale. A run in which nothing can be approved
//!   answers, and is no error; otherwise the exits are those of `judge`.
//! - `judge approve --pending` approves in the same way, in one
//!   run, every pending document: a valid document no decision stands
//!   about, never approved or with every decision about it withdrawn (`status` says
//!   `"declared": "pending"` of it). An invalid one (its `presence` there has
//!   `"state": "invalid"`, though it is pending in the ledger) is not taken, nor one
//!   approved or decided against. The ledger knows no standing
//!   "superseded": a pending document another replaces is pending, and is approved
//!   with its replacement. Which pending documents it takes is said by `judge approve
//!   --help`; the pending documents a named one stands on are those it stands on
//!   through `depends` links, transitively, as the documents link now (through
//!   documents that are not pending too). A named one that is not pending is a request
//!   error that names it and says what it is. Nothing that is not pending
//!   is approved. Each document is decided on the ledger the earlier ones of the run
//!   left, and so is what holds it back: a document whose `depends` link names one
//!   that is broken, or pending or stale and not in the run, or left out, as it
//!   stands after the approvals made before it in the run, is left out as
//!   `stands_on` (`upstream_is` `broken`, `pending`, `stale`, `awaiting` or `left_out`); an
//!   upstream stale only through one the run approved holds nothing back. One whose
//!   approval the model refuses is left out as `refused`, and, where `[check] unmet`
//!   counts at `error`, one that has not met a related approved document as `unmet`
//!   (with its list under `unmet`). Each is told on stderr as
//!   `warning: <key> was not approved: <detail>`. A pending document has no approval
//!   to repeat or read again, so `repeats` and `second_reading` come only from a
//!   stale document in a run with `--stale`. With `--stale` too, both are one run on one
//!   reading, in the order `judge approve --help` says,
//!   so a pending upstream is approved before the stale document on it, and a stale
//!   upstream again before the pending document on it; each entry of `judged` and
//!   of `left_out` says which rule took it, `"rule": "stale"` or `"pending"`.
//!   `--until`, `--actor` and `--ran-by` reach every approval of the run, and the answer, the
//!   exits and the time of the records are those of `--stale`; nothing pending is an
//!   empty run.
//! - An approval is refused when the document is not valid, a `depends` link cannot
//!   be followed, it would close a cycle, a `depends` link names an artifact its
//!   adapter cannot tell about now, or a `depends` link names a document people
//!   decided against (pin the successor of a deprecated one). An
//!   upstream that is only pending is accepted, and the approval is stale from the
//!   start.
//! - `new` takes the book's next key (`V-4` after `V-3`, counting every key a file
//!   of the book writes, valid or not; a file whose front matter cannot be read is
//!   not counted) unless `--key` gives one; a book
//!   of slugs needs `--key`, and a key that is taken is refused. Each entry is
//!   read by the book's declaration, in the forms `new --help` says: an item given
//!   one at a time goes after the items of the entry of its name, in the order given
//!   (an empty item is refused). The document
//!   is checked by the same rules as every file before anything is written (fields,
//!   required fields, enum words, link names and counts, types), with every problem
//!   listed; a link to a key no document has yet is allowed, and listed in
//!   `unresolved_links`. The identity is a new UUID v7.
//! - `init` writes `.whyshelf/books.toml` as its template is written, comments
//!   included, each other file of the template as it is (the table of
//!   `experiment`, which its plan names), and each document of the template as `new` makes
//!   one: a new identity, the key the template gives, in the one form, pending. The
//!   declaration is read by the reader of every command and checked, and each
//!   document by the rules of `new`, before anything is written. A template that
//!   cannot be read (a declaration that is no TOML declaration, a document whose
//!   front matter cannot be read) is a failure of this program; a
//!   declaration template that reads and is not sound is refused as every
//!   declaration that cannot be used is, with its problems. Then everything
//!   in the way is looked for: anything at the declaration's path, another file's
//!   or a document's (a file, a directory, a link even to nothing), or at a parent of one, inside
//!   the root, that is no directory (a file, a link to nothing or to what is no
//!   directory; a link to a directory is a way through, as for `new`); and, when no
//!   path is in the way, each file of a book that already writes a key the
//!   template gives. Any of it is an error, nothing written,
//!   and each is named in `problems` (`<path> is already there`, `<file> already
//!   writes the key <book>:<key>`). It writes no approval, and never over a file.
//!   The declaration is written first, then the other files, then the documents, and a write that fails
//!   removes the file it made (on Unix only while the file at the path is still
//!   the one it made; elsewhere the file at the path): a run that fails part way leaves, at worst, the
//!   declaration with fewer files, each whole, and its error lists in
//!   `problems` each file written (`<path> was written`) and the one that was not,
//!   with why. That error ([`PartWay`](app::shelf::ShelfError::PartWay)) has the
//!   class of what stopped it (a write that failed, or a file that came to be at a
//!   path after it was looked at), but the run fails, whatever stopped it, when the
//!   files written could not be put on disk either (a further line in `problems` says
//!   why) or, for `rekey`, when what it wrote could not all be put back. The files a run of `init` or `new` writes are put on disk
//!   together when it ends; when that fails, they are left whole and each is listed,
//!   and the run fails. `new`
//!   removes a file it made and could not write
//!   too. Before it writes, and when nothing is in the way, it asks Git whether it
//!   leaves out the declaration or the ledger, as `check` does: where Git is there
//!   and cannot read the repository it writes nothing and fails. Each part Git
//!   leaves out of a clone is also a `warning: <detail>` line on stderr, and none
//!   changes the exit; for a root that is no UTF-8 text, no next command is given and
//!   a line on stderr says why.
//! - `fmt` writes each document's file in the one form `new` writes: a flat front
//!   matter with `id` and `key` first and the other entries by name, every text in
//!   double quotes, and then the body, the whole text normalized as every file is
//!   read (line endings `\n`, no white space at the end of a line, no blank lines
//!   at the end, one final newline), so a body's line endings and trailing white
//!   space are normalized too; the hash is taken after the same rule. The form
//!   leaves out an entry written with nothing in it that the build reads as not
//!   written (an optional field, or a link whose count admits none), by the rule
//!   `new` writes with ([`domain::shelf::build::Shelf::form_entries`]); every other
//!   entry is kept as it is written, except an entry of a name given to `--drop`
//!   (below). A file is written only when its text in the
//!   form reads back as what the file reads as now without those entries (the
//!   same other entries, the same body), so no hash or approval changes, and
//!   no problem does but the unknown entry of a name given to `--drop`, which goes
//!   (a document that told only those is valid afterwards); the check is made on
//!   every file, on every run. A file already in the
//!   form is not written; `new` writes this form, so what it writes is in it. A
//!   file whose front matter cannot be read, one whose front matter holds a YAML
//!   comment (the form would lose it; the rule is on
//!   `whyshelf_infra::shelf::docs::comment_line`), one whose text in the form would
//!   read otherwise, one the user cannot write, one with more than one link (a hard
//!   link, which a file written in its place would not keep), and one that changed
//!   between the reading and the write are left as they are, each listed with why
//!   and written as a line on stderr, `warning: <file> is left as it is: <why>`;
//!   the others are still written, and `fmt` answers. A file is compared with what
//!   was read just before it is replaced, and is replaced whole; an edit saved in
//!   the short time between the two is overwritten, and a file removed in it is
//!   written again. The file written in its place keeps the permissions, not the
//!   owner or extended attributes, and a directory the user cannot write is
//!   found only when the write fails. A run that fails part way leaves the first
//!   files written, each a sound file of its own. `fmt --check` writes nothing, lists the files `fmt`
//!   would write and, apart, those it would leave alone, and does not pass when there
//!   is any of either: a file left alone is not in the form either.
//! - `fmt --drop <name>`, repeated for each name, is the second half of retiring a
//!   field, a link or a link to artifacts (see "Retire a field" below): it takes the
//!   entry of that name out of every file whose book declares nothing of that name
//!   (no field, link or link to artifacts), whatever the entry holds; an entry of the
//!   name in a book that declares it stays, and so does every entry no `--drop` names. It
//!   is also the dry run when given with `--check`, which lists, for each file it
//!   would write, the names it would take out. Every other rule of `fmt` holds: a file
//!   with a comment, a read-only file and a hard link are left alone, and the entry
//!   stays in them. The names are checked against the declaration before anything is
//!   read or written: each refused is told, nothing is written, and a name still
//!   declared everywhere is noticed. Which are refused is said by `fmt --help` of
//!   `--drop`, and the rule is on [`DropProblem`](domain::shelf::build::DropProblem).
//! - `rekey <ref>` gives one document a new key (the reasons and how a link is read are
//!   under "Working from several branches"). The document is one file with an identity
//!   and a key that read; the new key and its file are the ones `rekey --help` says
//!   (free, as for `new`). The documents that write the old key are
//!   every file whose `key:` reads in the book's grammar, valid or not and whatever its
//!   `id:`; the documents that write it in a link are every file that has it in a link,
//!   valid or not. A file that could not be read at all and may write the key (any file
//!   of the book of the key), or link to it (any file of a book that declares a link
//!   into that book, and a link entry that is no list), stops `rekey` before it writes
//!   anything, and is listed: a file that still holds a merge's conflict markers is one.
//!   The document's file and the files whose links are rewritten are written in the one
//!   form `fmt` writes, by the rule of `fmt`: one it would leave alone (a comment in its
//!   front matter, read-only, a hard link) is refused with why. Before anything is
//!   written the files are read back as the adapter says they read, built as the books
//!   are built, and held against the plan: the document is one file with the new key,
//!   each link is where its word puts it, and no file written has a problem it did not
//!   have (a `--both` on a link whose count admits one key is one); any difference is
//!   listed and nothing is written. Then the document's file is made, the others written
//!   over (compared with what was read, as `fmt` does, and whole), those put on disk, the
//!   old file removed, and that put on disk. A stop before the removal (a file in the
//!   way, one no longer what was read, a port that failed) puts back what was written, in
//!   reverse, and gives its cause as it is; when that cannot be done, or cannot be put on
//!   disk, the files not put back are listed and the run fails. A removal that cannot be
//!   put on disk leaves what was written, each file whole, lists it, and fails. The
//!   ledger is not written: an approval pinned the identity of what it stood on, and an
//!   identity stays. A power loss between the write and the removal leaves one identity
//!   in two files, which `check` tells.
//! - Only `judge`, `new`, `init`, `fmt` and `rekey` write: `judge` one new file per decision
//!   or declaration, `new` one new document's file, never in place of a file that is
//!   there, `init` the declaration, its other files and its documents, never in place of a file that
//!   is there either, `fmt` over documents' files that are there, as above, and `rekey`
//!   one new file, documents' files that are there written over, and one removed, as
//!   above; every other
//!   command, `fmt --check` and `rekey --dry-run` among them, only reads and creates nothing. Who judges
//!   is the name `--actor` gives, or its default as `judge approve --help` says; never
//!   a committed file.
//! - Who ran the command is told beside who judges, when it is another: a program (a
//!   coding agent, a script) may run `judge` for a person who answers for it, and the
//!   record then names both, the person as `actor` and the program as `ran_by`. Every
//!   `judge` verb takes `--ran-by <name>`; without it, its default as `judge approve
//!   --help` says (a blank value is none): never Git's `user.name`, which names the
//!   person whose checkout it is whoever runs the command in it, and never a committed
//!   file.
//!   A name that is the actor's is one name: no `ran_by` is written, and the answers
//!   say `null`. A record has the key only when there is one, so every other record
//!   keeps the form, and the hash, it has always had; a whyshelf that does not know
//!   the key refuses such a record, and its `check` lists it under
//!   `unreadable_records` (one of 0.2.0 or before also writes beside it with no
//!   warning; a later one refuses to, see "Compatibility"). A stored record whose `ran_by` is its `actor` is refused
//!   in the same way, never read as one name. It is told and nothing more: who may decide, who has read a
//!   document, what an approval would repeat, what an actor declared and the runs
//!   `stats` counts are all read from the actor alone. Like the actor, it is as
//!   declared, and whyshelf cannot tell a variable a committed file set (a direnv
//!   `.envrc`, say) from one a person set: such a file can name either.
//! - None of these commands needs a Git repository. Git is used, when it is there,
//!   to name and read back the content an approval saw and to keep `HEAD` as a hint
//!   of the revision, and for `moves` to list the files of the work tree and the
//!   renames since an approval's commit; its `user.name`, read even outside a
//!   repository, says who judges when nothing else does. No freshness depends on any
//!   of it.
//!
//! ## Output and exit status
//!
//! Every command prints one JSON document on stdout, with a `version` field (now
//! `2`; within a version the shape only grows: new fields, new words in a field of
//! words); `schema` prints the JSON Schema of each, made from the same types. The
//! keys of an answer come in no promised order.
//!
//! The shape of each answer is what `whyshelf schema` gives, and this manual does not
//! list the keys of any. Under `outputs`, an answer is keyed by the path of its
//! command (`judge same`), the answer a flag asks for by that path and the flag's
//! long (`judge moved --prefix`), and the answer of a failure by `error`; a verb
//! that answers as its command does is under the key of its command. The description
//! of each field says what the field holds: what it means, when it is null or empty,
//! the order of a list, and which line on stderr its sentence is.
//!
//! The answers each command gives are declared where the command is defined, so
//! `schema` lists every one; the answer of `schema` itself, the schemas, has no key of
//! its own.
//!
//! `schema` also prints, under `files`, the JSON Schema (draft 2020-12) of the three
//! files a project writes: `declaration` (`.whyshelf/books.toml`, as JSON), `record`
//! (`.whyshelf/ledger/<id>.json`, which only `judge` writes, so the schema is read
//! only) and, with `--front-matter`, `front_matter`, the schema of the front matter of
//! each book by its name (null without the flag). A schema is made from the rules the
//! reader reads the file with, so it names no key the reader refuses. It can say less
//! than the reader: a name's grammar, the order of the lines a comparison ignores and
//! the invariants of a decision are the reader's alone. A file that holds a key, a word,
//! a version or a hash scheme this version does not know was written by a newer one.
//! The repository keeps a copy of each schema in `schemas/`, and the site shows them
//! on the page of the file formats. `schema --front-matter` of a project with no
//! declaration, or with one that cannot be used, answers with an error, as the commands
//! that read the books do.
//!
//! Arguments that are no command (an unknown command, a missing value, none at all)
//! are answered too, as the case `Arguments` under "Exit status" below, and their
//! text on stderr; only `--help` and `--version` answer in text. A value the parser
//! of an argument refuses (the forms of a value are said by the help of its argument)
//! is such an argument, with its text on stderr.
//!
//! Where Git is there and cannot read the repository (an owner it does not trust, a
//! broken `.git` file, a place it may not look) or an object in it, a reading command
//! answers as it would, with the same exit code and the same JSON, and says so in one
//! line on stderr, with the line Git stopped with: `warning: git cannot read the
//! repository, or an object in it, so what this run reads through it is left out (an
//! address to read content back by, a listing of files, content read back); the answer
//! is otherwise whole: <what Git said>`. Where content is held back, the line is
//! `warning: content is held back, and the answer is otherwise whole: <why>`: a filter
//! driver the settings define cannot be shut out, so no address is named, or the
//! content at an address is larger than a reading reads back. A run writes at most one
//! such line, the first refusal it met, or else the first content held back. Outside
//! a repository, and where no `git` can be run, nothing is written. The JSON answers
//! do not carry it.
//!
//! Beside its answer, on stderr, `gate` writes the lines each part that answered
//! writes as its own command, in the order of the parts. Its own arguments that are
//! wrong, and an end that cannot be opened, are answered as for every command, with
//! no `text`.
//!
//! `contrast` answers `committed`, and so does the part `ledger` of `gate`: who
//! committed each unit the change wrote, held to the map of committers of the base
//! (see "Who may decide").
//!
//! What each filter of `status` selects is said by `status --help`, and how they
//! combine and which requests are refused by the page of [`domain::shelf::filter`].
//! A request it refuses is a request error that lists every problem.
//!
//! Which faults keep `check` from being clean is the library's
//! ([`BooksCheck::faults`](app::shelf::BooksCheck::faults)). The map of committers,
//! `.whyshelf/commits.toml` (see "Who may decide"), is read before the declaration
//! and apart from it, so what is wrong with it is told whether the declaration can be
//! used or not. `check` passes when its answer is clean.
//!
//! When the root is no UTF-8 text, `check` writes on stderr the same warning `stale`
//! writes, that no next command is given. A record of the kind exempt, which a
//! release before 0.6.0 wrote, changes nothing `check` answers: `check` answers as if
//! it were not there when the rules admit it and it conflicts with no other record
//! (one they do not admit is a problem of the ledger, as any record is), and `doctor`
//! counts those that stand.
//!
//! `init` writes an empty `.gitkeep` into the directory of each book that gets no
//! document.
//!
//! `check` also asks whether Git leaves out of a clone the declaration, the ledger
//! or, when the tree holds one, `.whyshelf/commits.toml` (without it a clone's gate
//! asks nothing of who committed a record), which a clone needs to check as this tree
//! does. When no `git` can be run here, `check` says so in a `note:` line on stderr.
//! How a link on the way is followed, and which records are asked about, is on the
//! page of `whyshelf_infra::shelf::sharing`. Where Git is there and cannot read the
//! repository (an owner it does not trust, a broken `.git` file), `check` fails the
//! run with Git's words, and never passes.
//!
//! For the covering links to artifacts, on stderr `check` writes a line
//! for each name or part nobody reaches at `warn` (`warning: <name> in <space> is
//! reached by no <book>.<link> (cover = "warn")`, the name and the space each in
//! backticks; for a part an `error` cover lowers, `(parts = { strength = "warn" })` in
//! the place of `(cover = "warn")`; and for a part, `, a part taken whole through
//! <book>.<link of parts>` after it), and for a `warn` link one for each such link
//! that is not `assessed_whole` or that selects nothing.
//!
//! Which documents `unlinked` leaves out, and that a document decided against
//! reaches nothing, is the rule on [`Linkage`](domain::shelf::trace::Linkage); the
//! documents decided against are those of
//! [`NotStanding`](domain::shelf::ledger::NotStanding).
//!
//! When `new` answers with an error, of any class, the answer is the one
//! `whyshelf schema` gives under `error`, and the same chain goes to stderr.
//!
//! The forms of `stats --since` are those `stats --help` gives; a time with no offset
//! is a request error. Each measure, what `--since` keeps and the order of every
//! list are defined on [`stats`](domain::shelf::stats). No measure reads a clock: the
//! times are those of the records and of the identities, so the same ledger and
//! documents always give the same measures.
//!
//! For `moves`, a file or a directory or a page that cannot be read, a history
//! that cannot be read and a bound reached are notes, and the answer is given. A
//! declaration that cannot be used is an error, as for every reading command, and so
//! is a port that fails (a ledger or a document that cannot be read, Git that cannot
//! be run or takes longer than 30 s for a listing).
//!
//! What each kind of finding of `doctor` is, and the order of the findings of a kind,
//! are on the page of [`doctor`](domain::shelf::doctor). `doctor` answers whatever it
//! finds, and its answer cannot fail what it was asked; a declaration that cannot be
//! used and a port that fails are errors, as for every reading command.
//!
//! What Git may and may not do, for `moves` and every command: it runs as the `git`
//! on the path, with no shell and no prompt; it reads the repository's settings and
//! ignore rules; it runs no program a repository's settings name (no file system
//! monitor, no attributes file of the settings or the system, no filter driver, text
//! conversion or external diff: every driver the settings define is shut out on the
//! command line, while Git's own line-ending conversion, which runs no program, is
//! kept, so the address of a text file of a repository that converts line endings
//! reads back); it
//! writes nothing (no object, no refreshed index, no object fetched by a partial
//! clone); and each call is stopped after 30 s.
//!
//! For `fmt`, a declaration that cannot be used is an error, as for every reading
//! command, and so is a file that cannot be read or written.
//!
//! ### Exit status
//!
//! Apart from the helps in the list of commands, this is the one place of the manual
//! that states an exit status by its number. A test writes the table from the code
//! that makes each status. It holds for the answers in JSON: `--help` and `--version`
//! answer in text (see the case `Arguments` below).
//!
//! <!-- whyshelf:exit-statuses -->
//! | status | the answers that end with it | the errors that end with it, by their class |
//! |---|---|---|
//! | 0 | an answer that cannot fail what it was asked, written; an answer that passes what it was asked | none |
//! | 1 | an answer that does not pass what it was asked; an answer of `gate` in which a part could not answer, with an error of the class `refused` | `refused` |
//! | 2 | an answer of `gate` in which a part could not answer, with an error of the class `request` | `request` |
//! | 3 | an answer of `gate` in which a part could not answer, with an error of the class `failed`; an answer that is no error and cannot be written to standard output | `failed` |
//! <!-- /whyshelf:exit-statuses -->
//!
//! An error ends with the status of its class even when its answer cannot be written
//! to standard output.
//!
//! A command whose answer can fail what it was asked says whether it does in one field
//! of the answer. The description of that field, in `whyshelf schema`, says that the
//! exit status is made from it (for `gate`, that the status follows it).
//!
//! Each error of the library says its class in its docs, on the page of
//! [`ShelfError`](app::shelf::ShelfError). Outside the errors of the library, the
//! command line itself answers with an error in the cases below, each by its name, with
//! the word its answer carries under `error` (a test writes the list from the one place
//! the cases are declared):
//!
//! <!-- whyshelf:own-errors -->
//! - `Arguments` (`request`): The arguments are no command: an unknown command or argument, a missing value, a value the parser of its argument refuses, no argument at all, a command that has verbs given none of them, or arguments the command refuses once they are read, together or one by one, such as `judge approve --stale` with documents, or a word of `judge withdraw` that is no id of a record. `--help` and `--version` are not this: they answer in text.
//! - `NoReference` (`request`): `reach` was given no reference. The parser asks for one or more first, so a run of the command line does not meet this.
//! - `Book` (`request`): A `--book` of `status` or `unlinked` is no name of a book.
//! - `Standing` (`request`): A `--standing` of `status` is none of the words of a standing; the message lists them.
//! - `Readers` (`request`): A `--readers` of `status` is none of the words of a count of readers; the message lists them.
//! - `WhereShape` (`request`): A `--where` of `status` holds no `=` between a field and a value.
//! - `WhereField` (`request`): The field of a `--where` of `status`, what is before its first `=`, is no name of a field.
//! - `Without` (`request`): A `--without` of `status` is no name of a field.
//! - `With` (`request`): A `--with` of `status` is no name of a field.
//! - `Place` (`request`): A `--place` of `status` or `related` is no pattern of paths.
//! - `DropName` (`request`): A `--drop` of `fmt` is empty, or white space only.
//! - `NoLine` (`request`): The file of `new --from` has no line to write: it is empty, or its lines are blank. Nothing is written.
//! - `Lines` (`request`): A line of the file of `new --from` is no JSON object of the shape of `schema`'s `inputs."new --from"`: each such line is in `problems`, with its number, and nothing is written.
//! - `MovedPrefix` (`request`): With `--prefix`, the old or the new prefix of `judge moved` is no prefix of a name.
//! - `PrefixMove` (`request`): With `--prefix`, the two prefixes of `judge moved` make no move: they are one.
//! - `MovedName` (`request`): The old or the new name of `judge moved` is no name of an artifact.
//! - `EndUnopened` (`request`): An end of the change `gate`, `contrast` or `impact` reads cannot be opened as the arguments ask: what they name is not there as asked, or cannot be read the way they ask it, or the Git that runs cannot read it the way they ask. The message says which.
//! - `Dispatch` (`failed`): The adapters of the spaces cannot be dispatched to (two of them name one space, for one): a whyshelf built wrong.
//! - `Template` (`failed`): A template `init` ships is no request for its documents: a whyshelf built wrong. Nothing is written.
//! - `Unlisted` (`failed`): The answers of the commands cannot be listed, for `schema`: a whyshelf built wrong.
//! - `Guide` (`failed`): A text of `guide` cannot be made: the guide reads nothing of the project, so this is a whyshelf built wrong.
//! - `FromUnreadable` (`failed`): The file of `new --from` cannot be read: it is not there, may not be read or is not UTF-8, or the standard input failed. Nothing is written.
//! - `DraftUnreadable` (`failed`): The file of `related --draft` cannot be read: it is not there, may not be read or is not UTF-8, or the standard input failed.
//! - `EndUnrun` (`failed`): An end of the change `gate`, `contrast` or `impact` reads cannot be opened for a cause of the run, not of the arguments: no Git can be run, Git failed or could not be asked, or a directory could not be looked at.
//! <!-- /whyshelf:own-errors -->
//!
//! ## Compatibility
//!
//! A whyshelf reads all that an earlier release wrote: the declaration, the
//! documents and the ledger. Its own answer about content changes only when a version
//! of its interpretation goes up: what it takes a document's hash to be (the
//! document's), what the adapter of a space takes out of an artifact (each space's),
//! and how a comparison counts it (each comparison's). Each pin keeps the versions its
//! hash was made under, in the key `interpretation`, written only when one is not the
//! first (`1`), so a record of the first versions keeps the form it has always had.
//! A pin whose hash differs and was made under an older version is a cause of its own,
//! `self_reinterpreted`, `upstream_reinterpreted` or `artifact_reinterpreted` (stale):
//! whether the content changed too cannot be told by a reading, so it is read (`diff`)
//! and approved again. A pin whose hash is the same under the newer version still holds,
//! and `check` counts such pins in a warning; `judge reinterpret` raises them, one
//! record for each approval, which `judge withdraw` takes back like any other. The
//! content another program makes (the HTML of rustdoc, say) is outside these versions:
//! its changes are told as edits, as before.
//!
//! A space whose version went up may keep the version before it. For an artifact pin of
//! such a space whose hash differs, `artifact_reinterpreted` says so and points at
//! `judge reinterpret --dry-run`: `judge reinterpret` reads the content now under the
//! version the pin was made under, and raises the pin when that hash is the one pinned
//! (or a `judge same` joins the two), since the content did not change since the
//! approval; a pin whose content changed stays stale, and the answer lists it under
//! `kept_stale` with why, to be read (`diff`) and approved again. `check` counts, in its
//! warning, the pins raised as they are and those checked under the version kept.
//! Beside the declaration, which keeps the form every release since the gate reads, it
//! writes a record of kind `reinterpreted_hashes` with the hash of each such pin under
//! the new version, before the declaration; the pair applies only when both are there.
//! `--dry-run` asks who acts and makes the same records as a run that writes, and writes
//! none. A run that stopped between the two leaves one of them: a declaration alone
//! makes `check` warn that the raise is not whole, and a record of hashes alone raises
//! nothing; either way `judge reinterpret` run again writes a whole pair. A declaration
//! of a step that another one applies for, and a record of hashes no declaration uses,
//! are listed by `get <doc>` under `settled`, and ask for nothing. Two branches
//! that each ran `judge reinterpret` and are merged: the later raise applies. A test
//! that then reads changed is shown with the earlier raise as `superseded` under
//! `settled` in `get <doc>`.
//!
//! A whyshelf refuses what is newer than it: a pin made under a version of its
//! interpretation it does not know stops every command that reads the ledger, and a
//! record of a form it does not read (a key, a kind or a hash prefix it does not
//! know) stops every `judge`, naming them, while the reading commands
//! list such a record under `unreadable_records` and answer. The remedy is a newer
//! whyshelf, never an edit of the records by hand. A whyshelf of 0.2.0 or before
//! takes a record with the key `interpretation` as a record it cannot read, and its
//! `judge` writes beside it with no warning; so the first version that goes up does
//! so in a release after one that knows the key. A release that raises any version is
//! a minor one, and the changelog says which, under "Interpretations".
//!
//! `.whyshelf/commits.toml` is a file a whyshelf before it does not know and does not
//! read: the gate of such a whyshelf asks nothing of who committed a record, and its
//! `check` says nothing of the map, so a project that declares one runs a whyshelf that
//! reads it in its CI. `check`'s `commits_problems`, its fault `commits`, the part and
//! the kind `commits` of `ignored`, and `contrast`'s `committed` are new keys and words
//! of the answers; fields and words were only added.
//!
//! The table `[space.<space>]` of the declaration (`vouch`, the macros a project vouches
//! for) is a key a whyshelf before it does not know: it refuses the declaration, so a
//! project that writes one runs a whyshelf that reads it, in its CI too. Words written
//! or changed over the same content can turn a test not found from cannot tell
//! (`unknown`) to absent: that is a change of the declaration, not of an
//! interpretation, so no version goes up and `judge reinterpret` takes nothing of it.
//! `map`'s `vouch` is a new key of the answer; fields were only added.
//!
//! The table `[check]` of the declaration (how strongly a notice of `check` counts) is a
//! key a whyshelf before it does not know either: it refuses the declaration, so a
//! project that writes one runs a whyshelf that reads it. The fault `absent` of `check`
//! is a new word of the answer, and the answer of `schema` gains the table and that
//! kind; a project that writes no `[check]` gets the answers it got from every other
//! command.
//!
//! The key `unmet` of `[check]` is refused, as a key the table does not have, by a
//! whyshelf that only knows `absent`. The list `unmet` and the fault `unmet` of `check`
//! are new in the answer and in `schema`; a project that writes no `unmet` gets the
//! answers it got, `related` included. A project that writes it gets the answers of
//! `related` without the words of the field it names.
//!
//! An approval of a document never approved, whatever its standing, tells its list,
//! and at `error` is not made, when the project writes `unmet`. The key `unmet` is new
//! in three places, each there only where the list is: an entry of `judged` (of `judge` and of `judge approve --stale`
//! and `--pending`), an entry of `left_out` (for the reason `unmet`) and the error
//! answer, which is then of the class `refused`. The reason `unmet` is a new word of
//! `left_out`, and `summary.left_out` counts it under that word. A project that writes no
//! `unmet` gets the answers it got, only `schema` says more.
//!
//! ## For implementers of the ports
//!
//! `ShelfRead` has a port more, `type Moves: MoveSource` with `fn moves()`, which
//! `moves` asks. A type of your own that implements `ShelfRead` does not build
//! until it names one: a breaking change of the library, before 1.0. A
//! `MoveSource` that has no way to suggest answers `SpaceSuggestions::CannotSuggest`
//! for every space.
//!
//! `rekey` needs three ports more: `ShelfWrite` has `type DocRemover: DocRemove` with
//! `fn doc_remover()` (a file removed after a comparison with what was read),
//! `DocReplace` has `restore` (the bytes a file had put back over the text written,
//! whether or not they are in the form), and `FileSync` has `persist_gone` (a removal put
//! on disk). `DocSource::render` must give the text `DocWrite::create` writes, byte for
//! byte: `rekey` removes the file it made again, when it stops, by comparing it with the
//! text it took before. A type of your own that implements these traits does not build
//! until it implements them: a breaking change of the library, before 1.0.
//!
//! The versions of interpretation (see "Compatibility") need two methods more:
//! `SpaceAdapter` has `interpretation` (the version of what the adapter takes out of
//! what it reads; raise it whenever that changes), and `ArtifactSource` has
//! `interpretations` (the version of each space it reads, as its adapters say). A
//! type of your own that implements these traits does not build until it implements
//! them: a breaking change of the library, before 1.0.
//!
//! An earlier version a space keeps needs a type and a port more: `SpaceAdapter` has
//! `type Earlier`, `NoEarlier` for an adapter that keeps none, or `Answers` with
//! `SpaceEarlier` (the versions it keeps and a reading under one); and `ShelfRead` has
//! `type Earlier: EarlierSource` with `fn earlier()` (the dispatch `Spaces` is one), which
//! `judge reinterpret` alone reads. A type of your own that implements these traits does
//! not build until it names them: a breaking change of the library, before 1.0.
//!
//! The directory of a book is told as a value at the port. `DocSource::read_docs` takes
//! `&[NamedRange]` (each range with the book it is of, which `Schema::ranges` makes) and
//! gives one `RangeReading` back for each, with the range it was asked and what it found at
//! its directory: the files listed, a directory that is not there, or a path that is no
//! directory (`DirFound`). `DocSource::forms` takes the same ranges and keeps its flat
//! answer. An adapter says only what the tree holds; the shelf makes the faults of it. A type
//! of your own that implements `DocSource` does not build until it takes the new
//! arguments and answers: a breaking change of the library, before 1.0.
//!
//! The map of committers (see "Who may decide") needs ports more. `ShelfCommits`
//! (beside `ShelfRead`) has `type Commits: CommitsRead` with `fn commits()`, which reads
//! `.whyshelf/commits.toml` at a side through the state, links told (`CommitsReading`:
//! absent, through a link, no file, or what the file reads as with the identity of its
//! content as that end keeps it), and whether the ledger's directory goes through a link
//! (`ledger_linked`, `Linked`); and `type Writers: ChangeWriters` with `fn writers()`,
//! which answers, for the asks the rule makes, who wrote each path between the two ends
//! (`ChangeCommits`), its answers made from the asks alone. `LedgerContents` has
//! `files` (the files each record was read from, `RecordFiles`), and `UnreadableRecord`
//! has `stored` (the identity of the content of a file that cannot be read). `contrast`
//! asks `ShelfCommits`, and so does `books_check`, which is now over
//! `ShelfSharing + ShelfCommits`. `BooksCheck` is now a struct of the problems of the map
//! (`commits`, `CommitsCheck`) and the declaration's part (`declaration`), and what was
//! the enum `BooksCheck` is `DeclarationCheck`, with the same variants and fields. A type
//! of your own that implements these traits, or code that matches `BooksCheck`, does not
//! build until it is changed: a breaking change of the library, before 1.0.
//!
//! The macros a project vouches for (`[space.<space>] vouch`) need a type more and an
//! argument more. `SpaceAdapter` has `type Vouch`: `VouchesNothing` for an adapter that
//! reads no word, or `Answers` with `SpaceVouch` (whether each word is one it reads). Its
//! `resolve` and `current`, `NameList::list` and `SpaceEarlier::resolve_earlier` take the
//! words of the adapter's space (`&Vouched`); `ArtifactSource` and `EarlierSource` take
//! the words of every space (`&VouchedSpaces`, which `Schema::vouched` and
//! `ShelfMap::vouched` give). `Schema::declared` takes the checks of the words
//! (`VouchChecks`), and `ShelfDecl` has `spaces`. The inherent `resolve` and `current` of
//! `RustTestSpace`, which would read with no word of the declaration, are no longer
//! public: read through the port, given the words. A type of your own that implements
//! these traits, or code that calls them, does not build until it is changed: a breaking
//! change of the library, before 1.0.
//!
//! The table `[check]` adds to the types of the library: `ShelfDecl` has `check`
//! (`CheckDecl`), `DeclarationCheck::Checked` has `rules` (`CheckRules`, with `read`,
//! `absent` and `Default`, which `Schema::check_rules` gives), `CheckedNotice` (with
//! `ALL`, `word` and `Words`) is new, `FaultSeverity` has `ALL` and `word` and
//! implements `Words` and `DeclWord`, `CheckFault` has the variant `Absent`, `WordAt`
//! the variant `Check` and `WordOf` the variant `Strength`. Code that writes a `ShelfDecl` or
//! a `DeclarationCheck::Checked` field by field, or that matches every variant of one of
//! these enums, does not build until it is changed: a breaking change of the library,
//! before 1.0.
//!
//! `unmet` in `[check]` (the related approved documents a pending document has not met)
//! adds to the types of the library: `CheckDecl` has `unmet` (`Option<UnmetDecl>`, a
//! struct of `candidates`, `field` and `strength`, each as written), `CheckedNotice` the
//! variant `Unmet` (and `ALL` has two, its type `[CheckedNotice; 2]`), `CheckRules`
//! has `unmet` (`Option<&UnmetRule>`, with `candidates`, `field` and `strength`) and
//! is no longer `Copy` (`Clone`),
//! `NamePlace` has the variant `CheckUnmet`, `SchemaProblem` the variants
//! `UnmetCandidates`, `UnmetFieldUndeclared` and `UnmetFieldType`, `DeclarationCheck::Checked`
//! has `unmet` (`Option<UnmetCheck>`) and `CheckFault` the variant `Unmet`. The module
//! `domain::shelf::unmet` is new: `UnmetCheck` (`strength`, `entries`), `UnmetEntry`
//! (`doc`, `unmet`, `names_nothing`), `UnmetPair` (`related`, `standing`, `of`), `UnmetOf`
//! (`ways`), `Way` (`Link`, `Replace`), `NamedItem` (`Doc`, `Miss`, and `read`), `NameMiss`
//! (`written`, `why`), `NamedMiss` (with `word`), `Met` (`Linked`, `Named`) and the
//! function `met`; the function that makes the list is crate-private. The words of the
//! field `unmet` names are left out of the words of every document for `related`. Code
//! that copies a `CheckRules`, writes a `CheckDecl` or a `DeclarationCheck::Checked`
//! field by field, or matches every variant of one of these enums, does not build until
//! it is changed: a breaking change of the library, before 1.0.
//!
//! That an approval of a pending document tells its list and, at `error`, is not made
//! adds to the types of the library: `Judged` has `unmet` (`Option<UnmetTold>`),
//! `LeftOutWhy` the variant `Unmet` and `LeftOutKind` the variant `Unmet`, `ShelfError`
//! the variant `Unmet` (class `Refused`), `Names` the function `keyed` (the names of the
//! documents of one list it carries, and of no pinned upstream) and `UnmetEntry` the
//! function `fails`. `domain::shelf::unmet` gains `UnmetTold` (`field`, `entry`, `keys`)
//! and `AtApproval` (`Silent`, `Told`, `HeldBack`); the function that asks it is
//! crate-private. Code that writes a `Judged` field by field, or matches every variant of
//! `LeftOutWhy`, `LeftOutKind` or `ShelfError`, does not build until it is changed: a
//! breaking change of the library, before 1.0.
//!
//! ## Not yet in books
//!
//! Books has no gates, no private documents, no tags and no search of the text of
//! the documents. Every read reads every document; `status` can show only some.
//!
//! # Crates
//!
//! | crate | role | depends on |
//! |---|---|---|
//! | `whyshelf` | Umbrella: the name users depend on, as the library and as the `whyshelf` command. The library re-exports the core; the adapters are behind the feature `infra`, the command behind the feature `cli`. | `-core`, `-infra` (optional) |
//! | `whyshelf-core` | Core (SDK): [`domain`] (pure rules and types), [`app`] (use cases and their ports). No I/O crate. | — |
//! | `whyshelf-infra` | Adapters of the ports: file system, Git, clock, TOML / YAML front matter / JSON, and the spaces. | `-core` |
//! | `whyshelf-test-support` | Tests only, not published: the root of the repository, the directory of each package, reading and writing its files, (`bless`) the one comparison of a generated file with its file, written when asked, (`help`) the commands a help lists, and (`shipped`) the golden rows a release shipped, held to their record and to the base's, which it reads from a revision by starting `git`. | — |
//!
//! The crate `whyshelf-cli` held the command until 0.5.0. Its last release, 0.6.0, holds
//! no code and says that the command is in the crate `whyshelf`; after it, the package
//! left the repository (DEC-159).
//!
//! The picture of the layers is in the documentation of the core crate. The layer
//! rules inside the core are in `arch-lint.toml` and run with `cargo test`. The rule
//! between crates is the `[dependencies]` table: the core never depends on an I/O
//! crate.
//!
//! The features of `whyshelf`, both on by default:
//!
//! - `infra` brings the adapters, `whyshelf-infra`, as the module `infra`. Off for a
//!   caller that brings its own.
//! - `cli` builds the `whyshelf` command, and turns `infra` on. The dependencies that
//!   only the command uses (the parser of the command line, the width of a character
//!   and the standard streams of the async runtime) are built only with it.
//!
//! A library that depends on `whyshelf` writes `default-features = false` for the core
//! alone, and `default-features = false, features = ["infra"]` for the core and the
//! adapters without the command's own dependencies.
//!
//! The command's modules are in `src/` beside this file, and only the command is
//! compiled from them: this library declares none of them.
#![warn(missing_docs)]

pub use whyshelf_core::*;

#[cfg(feature = "infra")]
pub use whyshelf_infra as infra;
