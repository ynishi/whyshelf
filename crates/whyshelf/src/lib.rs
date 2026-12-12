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
//!   whyshelf check            nothing wrong: exit 0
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
//! short:
//!
//! ```text
//!   minimal     the default: one book of notes, with comments that show how to add
//!               a field, a link and a link to files; no document
//!   sample      the four books above, and one pending document of each
//!   qa-first    the four books, with two rules loosened for checks written before
//!               decisions; a finding, a requirement and a verification
//!   experiment  the four books, for measurements planned before they are run, and
//!               one chain ending in a plan, with the table it expects
//! ```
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
//! A link into a book may also say `cover`: every document of the target book that no
//! decision went against ([`NotStanding`](domain::shelf::ledger::NotStanding)) is
//! expected to be reached by it, from such a document. A project uses it to see a hole in its chain of reasons (a requirement
//! no decision serves, a decision no verification checks). `cover` has a strength:
//! `"error"` (or `true`) or `"warn"`; `false`, or no `cover`, expects nothing, and
//! any other value is a problem of the declaration. A document no covering link
//! reaches has a `not_covered` notice and is listed in `check`'s `uncovered`, each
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
//! same globs takes, and for `py-test` the tests of the `.py` files it takes. A `cover` on a link to a space whose adapter lists nothing, a strength alone (`cover = true`, `cover = "warn"`) and a table on
//! a link into a book are problems of the declaration. It fails closed: a listing
//! that is not the whole (more names than the adapter lists, a name it cannot tell
//! or cannot write, or no listing at all) proves no gap, so `check` of an `error`
//! cover is not clean for it, and for a selection that takes no name; a `warn` cover
//! says either on stderr and leaves `check` clean. `check` answers the gaps in
//! `artifact_uncovered` and, for each covering link to artifacts, its selection and
//! whether every name is listed in `artifact_cover`; `cover` tells it link by link
//! and fails nothing (see its entry below).
//!
//! The rule stays declared for the whole book; one document can be exempt from it.
//! `judge exempt <ref>... --from <book>.<link> --reason <text>` records, by an
//! actor, at a time, for a reason, that the document is not expected to be reached
//! by that link (a finding kept on purpose that grounds no requirement). It is
//! accepted only when it would be needed the moment it is written: the document is
//! valid now, the link is declared with a cover (of either strength) and points
//! into the document's book, the document is not decided against (no cover expects
//! it), and the link does not reach it now (the refusal names the
//! documents it is reached from); and when no exemption that stands already exempts
//! the document from the link (a second is refused, not repeated: withdraw the
//! first to say it again). An exemption is accepted and read by the one rule, so
//! whatever would read as unneeded at once is refused; anything else is refused
//! too, and the run writes nothing. An exempt document has no `not_covered` notice for that link
//! but an `exempt` one, is not in `uncovered`, and does not fail `check` under a
//! `true` cover; `check` lists the exemptions apart in `exempt`, with who, when and
//! why. When the link reaches the document again, or no longer expects to (it is
//! no longer declared, or declared with no cover, or into another book), or the
//! document is not valid or decided against, the exemption is no longer needed, as
//! Rust's `#[expect]` tells an expectation no longer met: the notice
//! `exemption_unneeded`, with why, listed by `check` in `exemption_unneeded` and
//! warned of on stderr, one line each, every document by its key (by its identity
//! when it has none, as a document that is not valid):
//!
//! ```text
//!   warning: <record id> exempts <key> from `<book>.<link>` and is not needed: <why>; withdraw it with `judge withdraw <record id>`
//! ```
//!
//! where `<why>` is one of `` `<book>.<link>` reaches it now, from <key>, <key> ``,
//! `` no link `<book>.<link>` into a book is declared now ``, `` `<book>.<link>` is
//! declared with no cover now ``, `` `<book>.<link>` points into `<book>` now, and
//! the document is of `<book>` ``, `the document is invalid` (or `no file in the
//! books' ranges carries the document`, for a document whose file is gone or that a
//! book's range leaves out, or `whether a file carries the document cannot be
//! told`), and `the document is decided against, and no covering link expects to
//! reach it`. It does not fail `check`. `judge withdraw <record id>` takes an
//! exemption back. Two exemptions that stand of one document from one link (branches
//! merged, each with one) are the notice `exemption_repeated`, listed by `check` in
//! `exemption_repeated` and warned of on stderr:
//!
//! ```text
//!   warning: 2 exemptions exempt <key> from `<book>.<link>` (<record id>, <record id>): one is enough, withdraw the others, with `judge withdraw <id>`
//! ```
//!
//! `judge withdraw --surplus --reason <text>` takes back, with one revocation, every
//! exemption of the project that needs no decision of a person to take back: of two
//! or more of one subject from one link, every one but the first in the order of
//! identity (the one that stays is the one that exempts), whatever they read as; and an
//! exemption that is not needed because the link reaches the subject now, because the
//! link is no covering link of it any more (not declared, declared with no cover, or
//! pointing into another book or covering another space), or because the document is
//! decided against, the one that stays included. An exemption that is not needed
//! because the document is not valid now (an edit may be half way), because the
//! selection does not list the artifact now, or because names are found in a part is
//! left for you to look at, and is taken back by naming its id. `--surplus` reads the
//! project as `check` does, so what `check` lists as not needed or repeated is what it
//! takes back, and the next `check` says none of it. It
//! answers `{"outcome": "withdrawn", "record", "withdrawn": [...]}`, `record` the
//! revocation, each of `withdrawn` one exemption as `{"why": "exemption_unneeded",
//! "exemption", "subject", "book", "link", "reason"}` (`reason` one of the `why` words
//! of `exemption_unneeded`) or `{"why": "exemption_repeated", "exemption", "subject",
//! "book", "link", "kept"}` (`kept` the one that stays), `subject` `{"kind": "doc",
//! "doc"}` or `{"kind": "artifact", "name", "space"}`, and writes one line of stderr for
//! each, starting `note: withdrew`. With nothing to take back it answers
//! `{"outcome": "nothing"}` and writes nothing, and exits 0.
//!
//! `judge exempt --artifact <name>... --from <book>.<link> --reason <text>` does the
//! same for a name of a link to artifacts (the space is the link's). It is accepted
//! by the same rule, for an artifact: the link
//! declares a `cover` over the names of a space, the selection takes the name now, no
//! document reaches it, and the names the selection takes can all be listed (one
//! that cannot is refused, as it cannot be told to be needed). The exemption does
//! not move with the file: after `judge moved`, the exemption of the old name is no
//! longer needed (`why` is `not_listed`: the selection does not list it now) and the
//! new name is a gap to reach or exempt. `check` lists them apart in
//! `artifact_exempt`, `artifact_exemption_unneeded` (`why` is `reached`,
//! `not_declared`, `no_cover`, `other_space` or `not_listed`) and
//! `artifact_exemption_repeated`, and warns on stderr as for a document, naming the
//! artifact by its name and space.
//!
//! `unlinked` asks nothing of a cover, and lists an exempt document as it lists any
//! other.
//!
//! The files:
//!
//! ```text
//!   .whyshelf/books.toml         the declaration of the books
//!   <book dir>/**/*.md           the documents: Markdown with a flat YAML front matter
//!   .whyshelf/ledger/<id>.json   one decision per file (two branches merge without a conflict)
//! ```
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
//! By default every `.md` file under a book's `dir` is a document of it, and a file
//! with no front matter is an invalid one. A project that brings a book into a
//! directory that already holds other files says which are the book's:
//!
//! ```text
//!   [[book]]
//!   name = "spec"
//!   dir = "docs"
//!   key = { prefix = "S" }
//!   include = ["**/*.md"]                    # globs relative to dir; default: every .md below it
//!   exclude = ["archive/**", "**/README.md"] # default: none
//!   without_front_matter = "skip"            # "invalid" (the default) or "skip"
//! ```
//!
//! A file is a document of the book when it is a `.md` file under `dir` whose path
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
//! (`sub**`); or whose last segment has no `*` or `?` and does not end in `.md`, so
//! that it takes no file (an `exclude = ["archive"]` is told to write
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
//! refuses a document whose file, `<dir>/<key>.md`, the range leaves out, for a
//! `--key` and for the next key alike (exit 2, naming the book, the path and the
//! patterns, before anything is written).
//!
//! A file in the range that has *no front matter at all* is invalid, or, with
//! `without_front_matter = "skip"`, is not a document: it is skipped, and not
//! silently. `check` gives, for each book, `skipped` (the count) and `skipped_files`
//! (`{"path", "why": "no_front_matter"}`, in the order they were read), beside
//! `valid` and `invalid`, and writes a line on stderr per book that skipped any,
//! `note: book spec skipped 3 files with no front matter`, so that a run which
//! shows the answer only when it fails still says that files were left out. A
//! skipped file changes no exit and is no row of `status`. A file has *no front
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
//! `map` gives, for each book, `include`, `exclude` and `without_front_matter` as
//! written, each null when not written.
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
//! `check` still exits 0 for such a name (an approval cannot stand on it, and one that
//! stands is unchanged by it); `stale --exit-code` exits 1 while an approval pins one.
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
//! nothing, as its page's table of the bases says); a test that holds a file it
//! cannot read, a module or a base that cannot be told, classes Python cannot order,
//! or a module loaded by no literal name (`importlib.import_module(name)`, or a
//! `pytest_plugins` that is no literal), or whose walk passes its bound. It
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
//! pinned as absent too: `check` lists it under `absent` (the check stays clean),
//! `judge approve` under each judgement's `absent`, and its row has an
//! `artifact_absent` notice. A name its adapter cannot tell about now is listed under
//! `check`'s `unknown` (the check stays clean) with an `artifact_unknown` notice, each
//! with `why`, a sentence, and `kind`: `told` (the adapter said why), `no_answer`,
//! `not_asked` (not asked for the link's comparison), `not_a_name`, or
//! `not_of_sources`, which alone has `read` (what the adapter read), `reason`
//! (`differs` or `gone`, each with the `file` of the project, `no_trace`, or `unread`
//! with `what`) and `hint` (what to do); an
//! approval that would pin one is refused, and one already pinned changes nothing of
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
//! `unknown` (`doc`, `link`, `name`, `space`, `why`, `kind`, as `check`'s), and
//! `stale --exit-code` exits 1 for one too, with the lines of that rule, worded as a
//! pin, on stderr (`warning: <key> pins <name> in <space>, which cannot be told now,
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
//! A name added to or taken from the link since is `links_changed` (`stale`). An
//! `informs` link to an artifact changes no freshness. The same name in two spaces is
//! two artifacts. Every answer that names an artifact gives its `space` beside the
//! name. The name is in `artifact` in a cause, a notice and the declarations of
//! `judge same`; in `path` and, the same, `name` in `check`'s `absent`, `judge
//! approve`'s `absent`, a link target of `get` and `trace`, an origin of `stale` and
//! of `stats`, and an item of `get --approved` and `diff`; and in `name` alone in the `unknown` of
//! `check` and `stale`. A `links_changed` cause of a link to artifacts gives `space` when every
//! name added and removed is in one space (none when the link moved to another).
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
//!    error (exit 2), so a declaration not taken out of every book is noticed here;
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
//! nothing is written; so is a prefix nothing under which is pinned. The answer is
//! `{"moved": [...], "not_asked": [...]}`: `moved` as for `judge moved`, and
//! `not_asked` the spaces whose adapter takes no prefix, whose names may be under it
//! and were not moved.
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
//! not try whether the actor is admitted to declare it. A move that stands is in
//! `prefixes`, with the names it moves and `not_asked`, the spaces whose adapter takes
//! no prefix (as for `judge moved --prefix`); one that does not stand (a name under it
//! is still where it was, say) is in `refused_prefixes`, with how many names it cannot
//! move. At most 32 moves are tried, and `untried_prefixes` counts the rest: the ones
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
//! `withheld`, one entry for each, with the document it would be of (`doc`), which
//! approval it is (`approve`: `pending`, `as_another` or `until`) and why the frame
//! refuses it (`detail`, the sentence `judge approve --stale` gives for a document it
//! leaves out as refused). No command is written for it, and `withheld` does not
//! depend on `--root`. Each is also a line on stderr, `warning: <key> is not offered an
//! approval <as pending | by another name | with a new expiry>: <detail>`, after those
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
//! Each origin also has `steps`: the commands of `next`, in the same order, each as
//! `{"command", "effect"}`, where `effect` says what carrying it out does, in three
//! words: `scope`, what it acts on (`one_doc`, `one_artifact`, `every_stale`: every
//! approval of the shelf that is stale or expired, or `every_missing_name`: every
//! name of the shelf pinned with nothing behind it, which `moves` reads,
//! `named_records`: the records the command names, or `every_surplus_exemption`: every
//! exemption of the shelf that needs no decision to take back; the last two are of the
//! `steps` of a notice of `check`, which has them as an origin has); `writes`,
//! what it writes (`nothing`, `same_meaning`: a declaration of one edit and no
//! approval, `moved`: a declaration of a move and no approval, `approvals`,
//! `withdrawal`: one revocation, or `exemption`); and
//! `expiry` (`untouched`, `given`: a new one, or `dropped`: the approval made has
//! none unless `--until` is given, as for an approval by another name or of every
//! stale approval, so an expiry the approval that stood had is gone). The rule is the table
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
//! approve = ["maintainers"]  # approve, deny, deprecate, retire, revoke, same, exempt, moved
//! since = "2026-12-01"       # the records made from then on
//! approvals = 2              # different names to approve the same content (1 to 10)
//! ```
//!
//! There is no authentication: the rule is about the name a record writes, taken
//! as declared (`--actor`, `WHYSHELF_ACTOR`, Git's `user.name`), as its time is; who
//! ran the command (`ran_by`) is read by none of these rules (the map of committers,
//! below, reads it). It
//! checks the ledger against what contributors agreed, and stops no one who writes
//! another name. `judge` refuses a record whose name the rule does not admit, exit 1,
//! and writes nothing; `judge approve --stale` and `--pending` leave such a document
//! out as `not_admitted`. A record in the ledger the rule does not admit (one written
//! by hand, say) is not used, so it makes no decision stand, and `check` lists it
//! under `ledger_problems`, exit 1, until `judge withdraw <id>` by a name the rule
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
//! with `"awaiting": {"readers", "need"}` (and by `check` under `awaiting`, with a
//! `note:` line on stderr, leaving it clean); a degraded one keeps its level and lists
//! the same. `stale` and `stale --exit-code` look at degraded approvals only, so an
//! awaiting document does not fail them, and `--stale` does not take it: another name
//! settles it, with `judge approve <ref>`. What stands on an approval that awaits, at
//! any freshness, an expired one included, is stale through it as on a pending
//! upstream (a cause `upstream_declared`, "unseconded"), and a run of `--stale` or
//! `--pending` holds it back as `stands_on` with `upstream_is` `awaiting`; so a CI
//! that runs `stale --exit-code` fails between the first approval and the last. An
//! edit declared to keep the meaning joins two hashes only once as many different
//! names declared that edit as one of its declarations needs (the `approvals` of the
//! record's book, of `[decide]` for an artifact, over every name of the artifact's
//! way through its moves), counted per edit, never per way; `check` lists one with
//! fewer that a pin `stale` reads now meets under `same_meaning_short`, with a `note:`
//! line, and leaves it clean. `[decide]` asks for at least the most a book asks for,
//! and reads every record a book that asks for more than one name reads (no later
//! `since`). A name that declared an edit already, along the moves of every pin that
//! holds the hash, is refused a second declaration of it (`judge same`, exit 2: that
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
//!   trailers `Whyshelf-Within:` of the commits from the base to the change, those of a
//!   merged branch among them (`git commit --trailer "Whyshelf-Within: DEC-3, REQ-4"`).
//!   References are split at white space, new lines included, and at commas, the same
//!   for the flag and for a trailer, so `--within DEC-3 REQ-4` and `--within "DEC-3,
//!   REQ-4"` name the same two. The trailers are not read when `--within` is given;
//!   with neither, `within` is not asked (`none_named`), and the answer says so.
//! - A word of a trailer that is no reference, or a reference a trailer writes that
//!   names no document, is a fault of the change: `within` does not pass
//!   (`fault_of_change`), and the answer names the commit. A reference of `--within`
//!   that names no document is the caller's mistake: `within` could not answer, exit 2,
//!   as for `impact --within`. A `--within` with no reference, or with a word that is
//!   no reference, is refused before anything is read (exit 2). Trailers that cannot
//!   be read leave `within` unanswered (exit 3).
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
//! - `again` is that command, with the `--root` the run had, `--until` only when it is
//!   not `HEAD`, `--after` only when it is not the project root, and `--within` only
//!   when it was given. It cannot be written when the root is no UTF-8 text (`why`
//!   `root`), or a directory of the change is none (`why` `directory`, with `end`
//!   `before` or `after`); a line on stderr says so.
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
//!         The project root (default: the current directory)
//!
//! Start:
//!
//!   whyshelf init [OPTIONS]
//!
//!       Start a project: the declaration and the documents of a template.
//!
//!       Write `.whyshelf/books.toml` and the documents of a template beside it, with the
//!       files they name (by default `minimal`, one book of notes with comments that show
//!       how to extend it), where no declaration is; it writes nothing when one of the
//!       files it would write is there already, and writes no approval.
//!
//!       --template <NAME>
//!           The template to write. Not with --sample.
//!           - minimal: one book of notes, commented to show how to extend it; no document
//!           - sample: four books, finding -> requirement -> decision -> verification, and
//!           one pending document of each, in one chain
//!           - qa-first: the four books of sample, loosened for checks written before
//!           decisions, and a finding, a requirement and a verification
//!           - experiment: the four books of sample, for measurements planned before they
//!           are run, and one chain ending in a plan with its table
//!       --sample
//!           A shorthand for `--template sample`. Not with --template.
//!
//!   whyshelf new [OPTIONS] <BOOK|--from <PATH>> [ENTRIES]...
//!
//!       Create one new document, or every document of a file of JSON lines.
//!
//!       Create one new document, valid for its book, at `<book dir>/<key>.md` (never in
//!       place of a file that is there), or with `--from` every document of a file of JSON
//!       lines, all or none.
//!
//!       [BOOK]
//!           The book
//!       [ENTRIES]...
//!           More entries, `<entry>=<value>`. A list or tags field or a link takes `a,b`,
//!           or one item at a time with `<entry>+=<item>`, commas kept; a truth value
//!           `true` or `false`; a whole number its digits. Links are keys. Not with --from.
//!       --title <TITLE>
//!           A shorthand for the entry `title=<text>`, for a book that declares a `title`
//!           field; a book declares whether a title is required. Not with --from.
//!       --key <KEY>
//!           The key (default: the book's next number; a book of slugs needs one). Without
//!           --key, a key whose file is already there is passed over for the next number,
//!           up to 64 keys. Not with --from.
//!       --body <BODY>
//!           The body. Not with --from.
//!       --from <PATH>
//!           Write the documents of this file, one JSON object per line (`-` is the
//!           standard input): each line has `book`, `key`, `as`, `entries` and `body`, and
//!           an item of a link may be `{"as": "<name>"}`, the document of the line of that
//!           name. The shape of a line is `inputs."new --from"` of `schema`. Every line is
//!           judged before any file is written, and any line refused writes nothing; the
//!           shelf is read once. Not with <ENTRIES>, --title, --key, --body.
//!
//!   whyshelf check [OPTIONS]
//!
//!       Check the declaration, the documents and the ledger.
//!
//!       Check the declaration, the documents and the ledger: whether Git leaves out the
//!       declaration or the ledger, the books whose directory is not there, the links that
//!       cannot be followed, what no covering link reaches, and the names with nothing
//!       there and those that cannot be told now, the last two told and not wrong; exit 1
//!       if anything is wrong.
//!
//!   whyshelf map [OPTIONS]
//!
//!       What the declaration says: every book, every link and every vocabulary.
//!
//!       What the declaration says: every book and every link, in the order the declaration
//!       writes them, with a drawing of them, and every vocabulary with its words (no count
//!       of use: that is `vocabulary`); it reads nothing else, and exits 1 as `check` does
//!       when the declaration cannot be used.
//!
//!   whyshelf schema [OPTIONS]
//!
//!       The JSON Schema of the answer of every command, and of the files whyshelf reads.
//!
//!       The JSON Schema of the answer of every command, and under `files` what the
//!       declaration, a document's front matter and a record of the ledger may hold. It
//!       reads no document and no record.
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
//!       document unless filtered. A document must pass every kind of filter given, and any
//!       one of the values of a kind repeated. `health` is of the whole project, not of the
//!       documents listed. A book or a field that is not declared, a value no book reads as
//!       the field's type, a value left empty (`--where field=`), a field asked with a
//!       value (`--where`, `--with`) and with no value, no value asked of a field every
//!       book that declares it requires, or a word that is no standing or no count of
//!       readers is a request error (exit 2).
//!
//!       --book <NAME>
//!           Only the documents of this book; repeat it for any of several books
//!       --standing <WORD>
//!           Only the documents at this standing, in the word an answer gives as a
//!           document's `standing` (a word that is none is told with the words there are);
//!           repeat it for any of several
//!       --readers <WORD>
//!           Only the approved documents read by this many names now, in the word an answer
//!           gives as a document's `readers.count` (a word that is none is told with the
//!           words there are); repeat it for any of several
//!       --where <FIELD=VALUE>
//!           Only the documents of a book that declares the field, with the value given:
//!           equal to it, or for a list or tags field holding it as an item; the text after
//!           the first `=` is the value. Repeat it for each condition a document must hold
//!       --without <FIELD>
//!           Only the documents of a book that declares the field, which hold no value for
//!           it: they do not write it, or write it with nothing in it. Repeat it for each
//!           field a document must hold none of; it is one more condition beside the
//!           others, as `--where` is. A field no book declares, one that is also asked with
//!           `--where`, and one that every book that declares it requires are request
//!           errors (exit 2)
//!       --with <FIELD>
//!           Only the documents of a book that declares the field, which hold a value for
//!           it, whichever value: they write it with something in it. Repeat it for each
//!           field a document must hold; it is one more condition beside the others, as
//!           `--where` is, and may be given with `--where` on the same field. A field no
//!           book declares, and one that is also asked with `--without`, are request errors
//!           (exit 2). It is for finding the documents that hold a field before the
//!           declaration of it is taken out
//!
//!   whyshelf get [OPTIONS] <REFERENCE>
//!
//!       One document in full, with where its approval stops holding
//!
//!       <REFERENCE>
//!           A key (`REQ-1`, `requirement:REQ-1`), an identifier or a short identifier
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
//!           A key, an identifier or a short identifier
//!
//!   whyshelf reach [OPTIONS] <REFERENCE>...
//!
//!       What depends on the documents named, and what they stand on.
//!
//!       What depends on the documents named and what all of them stand on: every document
//!       whose `Depends` links reach one named, transitively, the artifacts each stands on
//!       (its links now and the pins of its approval) with where each lives, and the files
//!       of the project all of it is in; what may depend on them and could not be read is
//!       counted (`untold`), with a warning on stderr. A reference that names no document,
//!       or several, is a request error (exit 2).
//!
//!       <REFERENCE>...
//!           Keys, identifiers or short identifiers
//!
//!   whyshelf cover [OPTIONS]
//!
//!       What the covering links to artifacts expect, and how each stands.
//!
//!       What the covering links to artifacts expect, and how each stands: for each link
//!       that declares a `cover`, the selection of names it takes, whether every name it
//!       takes is listed, and which names are reached by a document, exempt or a gap. A
//!       gap, a listing that is not the whole and a selection that takes nothing are told,
//!       not failed (`check` fails them); exit 1 only when the declaration cannot be used,
//!       as for `map`.
//!
//!       --link <BOOK.LINK>
//!           Only this link, as `<book>.<link>`: the book that declares it, and its name.
//!           One that is no link to artifacts with a `cover` is a request error (exit 2)
//!
//!   whyshelf unlinked [OPTIONS]
//!
//!       The documents linked neither way.
//!
//!       The documents linked neither way (look there first), those no link reaches and
//!       those that hold none, those decided against apart; exit 0 whenever the declaration
//!       can be used, whatever it lists.
//!
//!       --book <BOOK>
//!           Only the documents of this book
//!       --no-incoming
//!           Of the two one-way lists, only `no_incoming`. Not with --no-outgoing.
//!       --no-outgoing
//!           Of the two one-way lists, only `no_outgoing`. Not with --no-incoming.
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
//!           (`2026-11-11T00:00:00+09:00`, `2026-11-11T00:00:00Z`), or a date `YYYY-MM-DD`,
//!           the start of that day in UTC. A time with no offset is refused
//!
//!   whyshelf doctor [OPTIONS]
//!
//!       The signs of what the shelf costs to keep.
//!
//!       The signs of what the shelf costs to keep, each a fact of the ledger, the
//!       declaration or a listing, with the commands to look further (`next`): a file named
//!       whole where another space lists names in it (`whole_files`), a file no listing
//!       could be made of (`unlisted`), a document or an artifact changed under approvals
//!       made again with no declaration naming it (`again_undeclared`), an artifact several
//!       documents stand on (`shared_artifact`), and a pinned name with nothing behind it
//!       now (`absent`). Each kind is told the costliest first, and only the first of each
//!       kind are shown (`counts` has, per kind, how many there are and how many are shown,
//!       and `next` the command with `--all` when any is cut). It never says what an edit
//!       meant, writes nothing, and exits 0 whatever it finds.
//!
//!       --all
//!           Show every finding of every kind, not only the costliest of each
//!
//!   whyshelf vocabulary [OPTIONS] [NAME]...
//!
//!       The words of each vocabulary and how many documents hold each.
//!
//!       Each vocabulary of the declaration, in the order the declaration writes them (or
//!       only those named), with each of its words and how many valid documents hold it, by
//!       book and field; a word no document holds is listed with none. A document of any
//!       standing counts, once for each word it holds; one that is not valid does not. A
//!       name that is no vocabulary of the declaration is a request error (exit 2). It
//!       writes nothing.
//!
//!       [NAME]...
//!           Only this vocabulary; repeat it for several. Without one, every vocabulary
//!
//!   whyshelf guide [OPTIONS] [TOPIC]
//!
//!       The guide: how the commands are used, in the order of the work.
//!
//!       One topic of the guide, as text in the JSON (`text`; `jq -r .text` prints it),
//!       with the commands it gives (`commands`), each made from this command line and
//!       carrying the `--root` the run had. Without a topic, `start`. It reads nothing of
//!       the project and writes nothing.
//!
//!       [TOPIC]
//!           The topic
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
//!       by the rule `stale` uses (`yes` with where it starts, `no`, or `cannot_tell` with
//!       what cannot be told). The way is the flags': through Git (`--since`) or through
//!       two directories (`--before`); an end that cannot be opened as asked is a request
//!       error (exit 2). With `--within`, it also answers for every document whether the
//!       change reaches it and, if so, whether it is inside the reach of the documents
//!       named as the project stood before the change (`within`). It writes nothing, and
//!       the exit is 0 unless `--exit-code` is given.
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
//!           The documents the change is meant for: keys, identifiers or short identifiers,
//!           each read at the end before the change, or at the end after when it names
//!           nothing before (a document the change adds). A key only the ledger knows
//!           before the change names the identity it had then; to name a document that took
//!           that key since, give its identifier. Their reach is the documents named and
//!           those that depend on them, transitively, on the shelf before the change. A
//!           reference that names no document, or several, is a request error (exit 2)
//!       --exit-code
//!           Exit 1 when the gate does not pass (`within.passes` is false), otherwise 0.
//!           The verdicts and when the gate passes are on the page of the library's
//!           `domain::shelf::within`. Needs --within.
//!
//!   whyshelf contrast [OPTIONS] <--since <SINCE>|--before <BEFORE>>
//!
//!       Two revisions of the project side by side.
//!
//!       Two revisions of the project side by side: each read by its own declaration and
//!       ledger, the same one way and each judged at one time (the flags of `impact`:
//!       through Git (`--since`) or through two directories (`--before`)), every document
//!       on the side or sides it is on, with its file, standing and holding there and
//!       whether its content is the same; each book and each covering link with what each
//!       side declares and holds (the gaps at one side only told). A side with no
//!       declaration, or one that cannot be used, is that side's answer. By default a
//!       document that is the same at both sides is counted in `hidden` and not listed. It
//!       compares the two ends as given: for what a branch changed since it left another,
//!       give `--since $(git merge-base A B) --until B`. It also says whether the ledger
//!       before is kept whole after (`ledger`), and whether who committed what the change
//!       wrote may write it, by the side before's `.whyshelf/commits.toml` (`committed`).
//!       The ledger only grows: a decision is taken back by a record that withdraws it, so
//!       every record of the side before is expected in the side after, and one that is
//!       gone or rewritten is told with the documents it is about. It writes nothing; the
//!       exit is 0 whenever it answers, whatever differs, unless `--exit-code` is given; 2
//!       for an end that cannot be opened and 3 when Git fails, or when the ledger of a
//!       side with no declaration cannot be read.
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
//!           List every document, the same at both sides too
//!       --exit-code
//!           Exit 1 when the gate of contrast does not pass (the library's `ContrastGate`:
//!           the ledger before kept whole after, `ledger`, and who committed what the
//!           change wrote, `committed`), otherwise 0. What differs in the documents does
//!           not change the exit
//!
//!   whyshelf gate [OPTIONS]
//!
//!       The gate on a change: every part of it, in one answer.
//!
//!       The gate on a change, in one answer: `check`, `fmt --check` and `stale` on the
//!       work tree, and, with a base (`--since` or `--before`, the flags of `impact`),
//!       whether the ledger before is kept whole after and who committed what the change
//!       wrote may write it (`contrast`) and, when the change names the documents it is
//!       meant for, whether it stays inside them (`impact --within`). The documents named
//!       are `--within`, else the values of the `Whyshelf-Within` trailers of the commits
//!       of the change (`--since` only). Each part answers as its own command does, and
//!       `text` says the whole in words (`jq -r .text`). The exit is 0 when it passes, 1
//!       when a part does not pass, and, when a part could not answer, the exit of the
//!       gravest error (2 for a request, 3 for a failed run); an end that cannot be opened
//!       is answered as `contrast` answers it. It writes nothing.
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
//!           The documents the change is meant for, as for `impact --within`; the trailers
//!           of the commits are not read then. References are split at white space (new
//!           lines too) and commas, as a `Whyshelf-Within` trailer's value is. Needs one of
//!           --since, --before.
//!
//!   whyshelf stale [OPTIONS]
//!
//!       The approvals that no longer hold, with where each starts to fail.
//!
//!       The approvals that no longer hold, strongest first, with where each starts to
//!       fail, and for each origin the commands that can settle it with what each does
//!       (`steps`); `guide` opens the topic `after-change`.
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
//!       unit with its documents upstream first, the files its artifacts live in, and the
//!       upstreams it waits on. It writes nothing, and the exit is 0.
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
//!           A key, an identifier or a short identifier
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
//!           The documents, as for every verb: keys, identifiers or short identifiers; with
//!           --pending, the pending documents to approve with the pending ones they stand
//!           on. Not needed with --stale or --pending.
//!       --stale
//!           Approve again, in one run and upstream first by the links, every approval that
//!           is expired or stale and would hold once approved; the rest are left out, each
//!           with a warning on stderr. It takes no document without --pending. Needs
//!           --reason. Not with --again.
//!       --pending
//!           Approve, in one run and upstream first by the links, every pending document
//!           (never approved, or every approval withdrawn) that would hold once approved,
//!           or only the documents named, each pending, and the pending documents they
//!           stand on through `depends` links; the rest are left out, each with a warning
//!           on stderr (may be given with --stale, as one run). Needs --reason. Not with
//!           --again.
//!       --again
//!           Approve even a document whose approval would only repeat the actor's own (same
//!           pins, same expiry, by one who approved that content), for a person who read it
//!           again; without it, such a document is left out, with a warning on stderr.
//!           Another actor's approval of the same content is written without it. Not with
//!           --stale, --pending.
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
//!           (`2026-11-11T00:00:00+09:00`, `2026-11-11T00:00:00Z`), or a date `YYYY-MM-DD`,
//!           the start of that day in UTC. A time with no offset is refused
//!
//!   whyshelf judge deny [OPTIONS] <REFERENCES>...
//!
//!       The document is refused as it is now
//!
//!       <REFERENCES>...
//!           The documents, in order: keys, identifiers or short identifiers. They are
//!           judged one after another on one reading of the project, upstream first as
//!           written, and written all together, or none when one is refused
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
//!           The documents, in order: keys, identifiers or short identifiers. They are
//!           judged one after another on one reading of the project, upstream first as
//!           written, and written all together, or none when one is refused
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
//!
//!   whyshelf judge retire [OPTIONS] <REFERENCES>...
//!
//!       The document is no longer kept
//!
//!       <REFERENCES>...
//!           The documents, in order: keys, identifiers or short identifiers. They are
//!           judged one after another on one reading of the project, upstream first as
//!           written, and written all together, or none when one is refused
//!       --reason <REASON>
//!           Why
//!       --actor <ACTOR>
//!           Who answers for what the command records (default: `WHYSHELF_ACTOR`, else
//!           Git's `user.name`).
//!       --ran-by <NAME>
//!           Who ran the command, when not the one who answers for it (default:
//!           `WHYSHELF_RAN_BY`, else no one).
//!
//!   whyshelf judge revoke [OPTIONS] --reason <REASON> <REFERENCES>...
//!
//!       Withdraw the decision that stands about the document
//!
//!       <REFERENCES>...
//!           The documents, in order: keys, identifiers or short identifiers. They are
//!           judged one after another on one reading of the project, upstream first as
//!           written, and written all together, or none when one is refused
//!       --reason <REASON>
//!           Why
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
//!           file, when approvals pinned several that do not mean the same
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
//!       has something, as the space's adapter says. With `--prefix`, the two are prefixes,
//!       and every name an approval pins under the first (in any space) is declared moved
//!       to the same name under the second, one declaration for each, in one run: all or
//!       none.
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
//!           names pinned are under OLD and what each is under NEW
//!       --reason <REASON>
//!           Why it is the same thing
//!       --actor <ACTOR>
//!           Who answers for what the command records (default: `WHYSHELF_ACTOR`, else
//!           Git's `user.name`).
//!       --ran-by <NAME>
//!           Who ran the command, when not the one who answers for it (default:
//!           `WHYSHELF_RAN_BY`, else no one).
//!
//!   whyshelf judge exempt [OPTIONS] --from <BOOK.LINK> --reason <REASON>
//!       <REFERENCES|--artifact <NAME>>
//!
//!       Declare that documents or artifacts need not be reached by one covering link.
//!
//!       Declare that each document, or each artifact with `--artifact`, is not expected to
//!       be reached by one covering link: it is not listed in `check`'s `uncovered`
//!       (`artifact_uncovered`) for that link, and does not fail `check` under `cover =
//!       true`. The link is declared with a cover and points into the document's book (or
//!       to artifacts, for an artifact), does not reach the subject now, and a document is
//!       not decided against; an artifact is one the link's selection takes now.
//!
//!       [REFERENCES]...
//!           The documents, in order: keys, identifiers or short identifiers
//!       --artifact <NAME>
//!           An artifact, by its name as a link writes it (for the space `file`, its path
//!           under the root), in the space of the link; may be repeated
//!       --from <BOOK.LINK>
//!           The covering link, as `<book>.<link>`: the book that declares it, and its name
//!       --reason <REASON>
//!           Why the document is meant to stay unreached
//!       --actor <ACTOR>
//!           Who answers for what the command records (default: `WHYSHELF_ACTOR`, else
//!           Git's `user.name`).
//!       --ran-by <NAME>
//!           Who ran the command, when not the one who answers for it (default:
//!           `WHYSHELF_RAN_BY`, else no one).
//!
//!   whyshelf judge withdraw [OPTIONS] --reason <REASON> <RECORD_ID|--surplus>
//!
//!       Withdraw decisions or declarations by their record, or the surplus exemptions.
//!
//!       Withdraw decisions or declarations by the `id` of their record, or with
//!       `--surplus` the exemptions that need no decision to withdraw, with one revocation.
//!
//!       [RECORD_ID]...
//!           The ids of the records, as answers and notices show them
//!       --surplus
//!           Withdraw, in one run, the exemptions that need no decision to withdraw:
//!           unneeded exemptions (the link reaches the document or name now, is no covering
//!           link of it any more, or the document was decided against), and all but one of
//!           each repeated; one that is unneeded because the document is not valid now, the
//!           listing does not take the name now, or names are found in the part is left for
//!           you to look at and to withdraw by its id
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
//!       Write every document's file in the one form `new` writes (`id` and `key` first,
//!       every text in double quotes, the whole text normalized as it is read: `\n` line
//!       endings, no trailing white space), when that changes no reading of it; a file it
//!       cannot write so is left as it is, and listed with why. With `--drop NAME` it also
//!       takes out of each file the entry of that name, when the book of the file declares
//!       no field, link or link to artifacts of that name, and says which names it took out
//!       of which file. A name that is `id` or `key`, or that every book declares, or that
//!       is empty is a request error (exit 2), and nothing is written.
//!
//!       --check
//!           Write nothing: list the files not in the form, those it would write and those
//!           it would leave alone apart, and exit 1 when there is any of either; with
//!           `--drop`, the names it would take out of each file too
//!       --drop <NAME>
//!           Take the entry of this name out of every file whose book does not declare it
//!           (a field, a link or a link to artifacts taken out of the declaration of the
//!           books); an entry of that name in a book that declares it stays. Repeat it for
//!           each name
//!
//!   whyshelf rekey [OPTIONS] <REFERENCE>
//!
//!       Give one document a new key, and rewrite the links that mean it.
//!
//!       Give one document a new key, and rewrite the links that mean it: for two documents
//!       of one key after a merge, the one to renumber. The new key is the book's next (or
//!       `--key`), the file is `<book dir>/<key>.md` and the identity stays. Each document
//!       that writes the old key in a link is decided by the approval that stands about it
//!       (what it pinned) or by `--follow`, `--stay` or `--both`; one that is neither is
//!       refused with every such document listed, and nothing is written. The files are
//!       written all or none, and the ledger is not written.
//!
//!       <REFERENCE>
//!           The document that takes the new key: an identifier or a short identifier (a
//!           key that two files write names two documents)
//!       --key <KEY>
//!           The new key (default: the book's next number); it must be free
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
//! `<command> --help` says the same of each command. The commands are verbs at the
//! top level all the same.
//!
//! - The parts of `gate` (`check`, `form`, `approvals`, `ledger`, `within`, in that
//!   order) are the words of the library's one list of them,
//!   [`for_each_part!`](crate::for_each_part!): the keys of its `parts`, and the rows of
//!   its `text`.
//! - A `<ref>` is a key (`REQ-1`), a key in a book (`requirement:REQ-1`), an identity, or the
//!   end of one. It is read once, into one type, before anything runs: a reference
//!   that is not one, a book that is not declared, or a key the book's grammar
//!   refuses is told as such, not as "not found".
//! - `judge` takes several references and decides them in order on one reading of
//!   the project, each on what the ones before it left (so `judge approve REQ-1 DEC-1`
//!   frames DEC-1 on REQ-1's new approval); it writes all of them, or none when one is
//!   refused. The answer is `{"judged": [...], "left_out": [...]}`.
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
//!   after now: an expiry already past is refused, exit 1, as for any approval).
//!   Once the approval that stands lapsed, anyone's approval of it approves it again. Addresses, the revision and why are not
//!   compared, and freshness is not asked: an approval stale only through an
//!   upstream (one pending, say) is left out too, as a new one would be as stale.
//!   An edit kept by `judge same` is a new hash, so that document is approved.
//!   Another actor's approval of the same content with the expiry of the approval
//!   that stands is a second reading, written in every project; one with another
//!   expiry moves when the document lapses and is an approval made again, as is an
//!   actor's whose own approval of it expired.
//!   No record is written for one that repeats; it is listed under `left_out` with
//!   `"reason": "repeats"` (it is the repeat that is told, not a freshness), its
//!   `detail` and the id of the approval that stands as `approval`, in the shape
//!   `--stale` uses, and written on stderr as `warning: <key> was not approved again:
//!   <detail>; pass --again to approve it anyway`. Leaving out is no refusal: the
//!   others of the run are judged and written as before, and a run that leaves out
//!   every document writes nothing and exits 0. The actor (`--actor`, else
//!   `WHYSHELF_ACTOR`, else Git's `user.name`), and who ran the command (`--ran-by`,
//!   else `WHYSHELF_RAN_BY`) with it, is asked once per run, after every
//!   reference resolves and every expiry is after now, and before any document is
//!   decided, since what an approval is depends on who makes it: with no name the
//!   run fails (exit 3), even one that would only leave out repeats, which exited 0
//!   before second readings were written. One whose `depends` link names an
//!   artifact that cannot be told now is refused as before. A document decided
//!   against, a pending one, and one whose approval was withdrawn with
//!   nothing before it are approved as before; withdrawing a later approval leaves
//!   the earlier one standing, and it is that one that is compared. `--again` makes
//!   the approval anyway, for a person who read the document again and wants that
//!   recorded (it is counted as an approval made again by `stats`; a second reading
//!   is not). In the library,
//!   [`ShelfApp::judge`](app::shelf::ShelfApp::judge) and `judge_all` return a
//!   [`JudgedAll`](app::shelf::JudgedAll), the records written and those left out.
//! - `judge approve --stale` takes no reference (one given beside it is a request
//!   error, exit 2). It approves again, in one such run, every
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
//!   listed under `left_out` as `{"doc", "reason", "detail", "upstream", "link",
//!   "upstream_is", "approval", "kinds", "causes"}` (`kinds` and `causes` for
//!   `broken`, `upstream`, `link` and `upstream_is` for `stands_on`, `approval`, the
//!   id of the approval that stands, for `repeats` and `second_reading`), and written as a line on
//!   stderr: `warning: <key> is broken and was not approved again (<kinds>)`, or
//!   `warning: <key> was not approved again: <detail>`. A name with nothing there is
//!   pinned as absent, as by any approval, listed in the judgement's `absent`, and
//!   written on stderr as `warning: <key> pins <name> in <space>, which has nothing
//!   behind it`; what is never approved again is an artifact pinned there and gone.
//!   Leaving out is no failure. One `--until` applies to every approval of the run
//!   (an expiry an approval had before is not carried over), and one not after now
//!   is refused, exit 1, even when nothing is stale. The answer is `{"judged":
//!   [...], "left_out": [...]}`, each of `judged` as `judge approve` answers it and
//!   each of `left_out` as above, both with `"rule": "stale"`, and `judged` empty,
//!   with exit 0, when nothing can be approved. Otherwise the exits are those of
//!   `judge`.
//! - `judge approve --pending` approves in the same way, in one
//!   run upstream first, every pending document: a valid document no decision stands
//!   about, never approved or with every decision about it withdrawn (`status` says
//!   `"declared": "pending"` of it). An invalid one (its `presence` there has
//!   `"state": "invalid"`, though it is pending in the ledger) is not taken, nor one
//!   approved or decided against. The ledger knows no standing
//!   "superseded": a pending document another replaces is pending, and is approved
//!   with its replacement. With references, it takes the documents named, each
//!   pending, and every pending document they stand on through `depends` links,
//!   transitively, as the documents link now (through documents that are not
//!   pending too), and nothing else; a named one that is not pending is a request
//!   error, exit 2, that names it and says what it is. Nothing that is not pending
//!   is approved. Each document is decided on the ledger the earlier ones of the run
//!   left, and so is what holds it back: a document whose `depends` link names one
//!   that is broken, or pending or stale and not in the run, or left out, as it
//!   stands after the approvals made before it in the run, is left out as
//!   `stands_on` (`upstream_is` `broken`, `pending`, `stale`, `awaiting` or `left_out`); an
//!   upstream stale only through one the run approved holds nothing back. One whose
//!   approval the model refuses is left out as `refused`. Each is told on stderr as
//!   `warning: <key> was not approved: <detail>`. A pending document has no approval
//!   to repeat or read again, so `repeats` and `second_reading` come only from a
//!   stale document in a run with `--stale`. With `--stale` too, both are one run on one reading, upstream first,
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
//!   of slugs needs `--key`, and a key that is taken is refused. Each `<entry>` is
//!   read by the book's declaration: a list or tags field or a link takes `a,b` (links are
//!   keys), or one item at a time with `<entry>+=<item>`, commas kept and white space
//!   around it left out (after the items of `<entry>=`, in the order given; an empty
//!   item is refused); a truth value
//!   `true` or `false`, a whole number its digits. The document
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
//!   front matter cannot be read) is a failure of this program, exit 3; a
//!   declaration template that reads and is not sound is refused as every
//!   declaration that cannot be used is, exit 2, with its problems. Then everything
//!   in the way is looked for: anything at the declaration's path, another file's
//!   or a document's (a file, a directory, a link even to nothing), or at a parent of one, inside
//!   the root, that is no directory (a file, a link to nothing or to what is no
//!   directory; a link to a directory is a way through, as for `new`); and, when no
//!   path is in the way, each file of a book that already writes a key the
//!   template gives. Any of it is exit 2, nothing written,
//!   and each is named in `problems` (`<path> is already there`, `<file> already
//!   writes the key <book>:<key>`). It writes no approval, and never over a file.
//!   The declaration is written first, then the other files, then the documents, and a write that fails
//!   removes the file it made (on Unix only while the file at the path is still
//!   the one it made; elsewhere the file at the path): a run that fails part way leaves, at worst, the
//!   declaration with fewer files, each whole, and its error lists in
//!   `problems` each file written (`<path> was written`) and the one that was not,
//!   with why; it exits 3 when a write failed, and 2 when a file came to be at a
//!   path after it was looked at, but 3 whatever stopped it when the files written
//!   could not be put on disk either (a further line in `problems` says why). The
//!   files a run of `init` or `new` writes are put on disk together when it ends;
//!   when that fails, they are left whole and each is listed, and it exits 3. `new`
//!   removes a file it made and could not write
//!   too. Before it writes, and when nothing is in the way, it asks Git whether it
//!   leaves out the declaration or the ledger, as `check` does: where Git is there
//!   and cannot read the repository it writes nothing and exits 3. The answer is
//!   `{"declaration": <file>, "files": [<file>], "documents": [{"key", "path"}],
//!   "commit": [<file>], "ledger": <dir>, "ignored": {...}, "next": [...]}`, `files`
//!   the other files written (none but for `experiment`), `commit` every file it
//!   wrote, to be committed (the declaration, the other files and the documents, in
//!   the order written, each once), `ledger` the directory the records `judge`
//!   writes go to, each to be committed, `ignored` what Git leaves out of a clone,
//!   as `check` answers it (each of its `faults` is also a `warning: <detail>` line
//!   on stderr, and none changes the exit), `next` the commands to run after it, as they are typed
//!   (`check`, `map`, the approval of what it made or a first document, and last
//!   `guide project`, the section a project puts in its own guide), each
//!   with `--root=<dir>` when it ran with one (in single quotes when a shell would
//!   read anything in it); for a root that is no UTF-8 text, `next` is empty and a
//!   line on stderr says why.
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
//!   the others are still written, and `fmt` exits 0. A file is compared with what
//!   was read just before it is replaced, and is replaced whole; an edit saved in
//!   the short time between the two is overwritten, and a file removed in it is
//!   written again. The file written in its place keeps the permissions, not the
//!   owner or extended attributes, and a directory the user cannot write is
//!   found only when the write fails. A run that fails part way leaves the first
//!   files written, each a sound file of its own. `fmt --check` writes nothing, lists the files `fmt`
//!   would write and, apart, those it would leave alone, and exits 1 when there is
//!   any of either: a file left alone is not in the form either.
//! - `fmt --drop <name>`, repeated for each name, is the second half of retiring a
//!   field, a link or a link to artifacts (see "Retire a field" below): it takes the
//!   entry of that name out of every file whose book declares nothing of that name
//!   (no field, link or link to artifacts), whatever the entry holds; an entry of the
//!   name in a book that declares it stays, and so does every entry no `--drop` names. It
//!   is also the dry run when given with `--check`, which lists, for each file it
//!   would write, the names it would take out. Every other rule of `fmt` holds: a file
//!   with a comment, a read-only file and a hard link are left alone, and the entry
//!   stays in them. The names are checked against the declaration before anything is
//!   read or written: an empty name is an argument error, and `id`, `key` and a name
//!   every book declares are request errors (exit 2), each told, nothing written.
//!   The last is so that a name still declared everywhere is noticed.
//! - `rekey <ref>` gives one document a new key (the reasons and how a link is read are
//!   under "Working from several branches"). The document is one file with an identity
//!   and a key that read; the new key is `--key` (free, as for `new`) or the book's
//!   next, and its file `<book dir>/<key>.md`. The documents that write the old key are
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
//!   disk, the files not put back are listed and the exit is 3. A removal that cannot be
//!   put on disk leaves what was written, each file whole, lists it, and exits 3. The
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
//!   is `--actor`, else `WHYSHELF_ACTOR`, else Git's `user.name`; never a committed
//!   file.
//! - Who ran the command is told beside who judges, when it is another: a program (a
//!   coding agent, a script) may run `judge` for a person who answers for it, and the
//!   record then names both, the person as `actor` and the program as `ran_by`. Every
//!   `judge` verb takes `--ran-by <name>`; without it `WHYSHELF_RAN_BY` names one (a
//!   blank value is none), else no one: never Git's `user.name`, which names the person
//!   whose checkout it is whoever runs the command in it, and never a committed file.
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
//! `1`; within a version the shape only grows: new fields, new words in a field of
//! words); `schema` prints the JSON Schema of each, made from the same types.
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
//! are answered too, with the error of a request and exit 2, and their text on
//! stderr; only `--help` and `--version` answer in text. A value the parser of an
//! argument refuses (a `--from` or `--link` that is no `<book>.<link>`, a template or
//! a topic that is none) is such an argument, with its text on stderr. `guide`
//! answers `{"topic", "topics", "text", "commands"}`: the text is for a person
//! (`jq -r .text`), `topics` each `{"name", "about"}`, and `commands` the commands
//! the text gives, each once, made from the command line with the `--root` the run
//! had and a word in `<...>` for what a person names. A
//! document is
//! `{"id": ..., "key": ...}`; its `standing` is `pending`, `denied`, `deprecated`,
//! `retired`, or for an approval `fresh`, `awaiting`, `expired`, `stale` or `broken`; its
//! `decision` is the decision that stands (the record's `judgement` id, `actor`,
//! `ran_by` (null when the actor ran the command), `at` and `reason`, null when none
//! was given), or null while it is pending; `get --approved` shows `actor` and
//! `ran_by` of the approval in the same way; a cause has
//! a `kind`, a `severity`, the `upstream` it names (or the `artifact`, a name, with
//! its `space`) and a `detail` sentence; every answer that reads the documents (`check`, `cover` and
//! `unlinked` when the declaration can be used, `status`, `get`, `trace`, `reach`, `stale`, `units`, `stats`, `moves`, `doctor`, `vocabulary`, `diff`) carries
//! (`impact` and `contrast` carry one for each end, `health_before` and `health_after`)
//! `health` (files that are no document, cycles, records that contradict one another
//! or cannot be read, and `book_dirs`: each book whose directory is not there). The
//! answers of the writes, of `map` and of `schema` carry none.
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
//! `gate` answers `{"outcome", "passes", "change", "named", "parts", "again",
//! "text"}` (the keys of an answer come in no promised order):
//!
//! - `outcome` is `{"outcome": "passes"}`, `{"outcome": "fails"}`, or
//!   `{"outcome": "unanswered", "class"}` with the class of the gravest error of a part
//!   that could not answer (`request`, `refused` or `failed`); `passes` is whether it
//!   is `passes`.
//! - `change` is null with no base; else `{"by": "git", "since", "until", "way"}`,
//!   `until` `{"is": "commit", "rev"}` (`HEAD` when none was given) or `{"is":
//!   "index"}`, or `{"by": "files", "before", "after", "way"}`, `before` `{"is":
//!   "text", "path"}` or `{"is": "not_utf8"}` (a directory read all the same, whose name
//!   cannot be written), `after` one of those or `{"is": "project_root"}`; `way` says
//!   how the ends were read, as `impact` says it.
//! - `named` is `{"by": "none"}`, `{"by": "flag", "refs"}`, `{"by": "declared",
//!   "key", "refs": [{"ref", "commits"}]}`, `{"by": "unreadable", "key", "commit",
//!   "word"}` (a trailer's word that is no reference) or `{"by": "unread", "key"}` (the
//!   trailers could not be read; the error is the part `within`'s); a commit is its full
//!   object name, and `key` is `Whyshelf-Within`.
//! - `parts` has one key for each part, by its word, each `{"verdict": "passes" |
//!   "fails", "answer"}` with the answer its own command gives (`check`, `fmt --check`,
//!   `stale`, `contrast` and `impact --within` with the same `--root` and base, as
//!   `schema` shows each), `{"verdict": "skipped", "why": "no_base" | "none_named"}`,
//!   `{"verdict": "fault_of_change", "fault"}` with `fault` `{"kind": "unreadable"}`
//!   or `{"kind": "names_nothing", "ref", "commits", "error"}`, or `{"verdict":
//!   "unanswered", "class", "error"}` with the error as a command answers one.
//! - `again` is `{"is": "command", "command"}` or `{"is": "cannot_write", "why":
//!   "root"}` or `{"is": "cannot_write", "why": "directory", "end": "before" |
//!   "after"}` (see "The gate on a change"), and `text` the answer in words.
//!
//! Beside it, on stderr, `gate` writes the lines each part that answered writes as its
//! own command, in the order of the parts. Its own arguments that are wrong, and an end
//! that cannot be opened, are answered as for every command, with no `text`.
//!
//! `contrast` answers `committed` (and so does the part `ledger` of `gate`), whose four
//! keys are always there: `{"verdict", "base", "units", "unasked"}` (see "Who may
//! decide"). `verdict` is `no_rule`, `admitted`, `refused` or `cannot_tell`; `base` is
//! the map of the side before: `absent`, `rule`, or why it cannot be used, `unusable`,
//! `not_a_file` or `through_link`. For `rule`, `units` lists each unit the change wrote,
//! by `unit`, each with its `verdict` (`admitted`, `refused` or `cannot_tell`):
//! `{"unit": "record", "verdict", "record", "kind", "actor", "ran_by", "docs",
//! "writes", "files"}`, `ran_by` null when the actor ran the command, `writes` `files`
//! (each of `files` `{"file", "writes", "commits"}`), `unplaced` (read from no path of
//! the project), `not_yet_committed` (`--index`), `directories`, `history_cut_short`
//! (a shallow clone) or `ends_not_in_line` (the end before is not before the end
//! after); `{"unit": "unreadable", "verdict", "file", "why"}`, `why` `newer_record` or
//! `no_record`; and `{"unit": "map", "verdict", "file", "writes", "commits"}`, `writes`
//! one of a file's or one of the four words of what cannot be told at all. A file's
//! `writes` is `commits`, `no_commit` (no commit between the ends wrote what the end
//! after holds there, as the resolution of a merge), `through_link` or `not_a_file`;
//! each of its `commits` is `{"commit", "author", "said"}`, `author` the email as
//! recorded, null when the commit names none that can be read, and `said` what the map
//! says of the commit, one word, which `schema` lists. For a base that cannot be used,
//! `unasked` lists the same units without verdicts or commits (`{"unit": "map",
//! "file"}` for the map). The words are the library's, copied.
//!
//! | status | meaning |
//! |---|---|
//! | 0 | the answer was given |
//! | 1 | `check` found something wrong (a book whose directory is not there or is no directory, a link of a document that counts that cannot be followed, or Git leaves out the declaration or the ledger, or `.whyshelf/commits.toml` cannot be used or is left out, among the rest), `gate` found a part that does not pass or a fault of the change (when every part answered), `map`, `cover` or `unlinked` was given a declaration that cannot be used, `stale --exit-code` found an approval that does not hold or one that stands on a name that cannot be told now, the gate of `impact --within --exit-code` did not pass (its rule is on the page of `whyshelf_core::domain::shelf::within`), `contrast --exit-code` found the ledger before not kept whole after (a record gone or rewritten, or a file of the ledger that cannot be read: the rule is on the page of `whyshelf_core::domain::shelf::kept`), or `committed` that does not pass (`refused` or `cannot_tell`: the rule is on the page of `whyshelf_core::domain::shelf::committed`), `fmt --check` found a file not in the form (one it would write, or one it would leave alone), or a rule of the model refused the judgement (nothing was written; for `judge same`, a document that is not valid, an edit pinned under a link that no longer writes the name or by a document that is not valid, or a pinned hash with nothing behind it now or that cannot be told now; for `judge moved`, something still at the old name, nothing at the new one, or a name that cannot be told now (with `--prefix`, any name under the prefix of that kind, each listed in `refused`, and a name an adapter gave no answer for); for `judge exempt`, a document whose file is invalid, or an artifact when the names its link's selection takes cannot all be listed; a document no file carries is a reference that names no document, exit 2, even when an exemption of it stands; for `rekey`, files that could not be read and may write the key or link to it, a file whose identity cannot be told, a file `fmt` would leave alone, or files that would not read as planned, a file changed since the first reading among them, each listed in `problems`) |
//! | 2 | the request is wrong: for `gate`, a part that could not answer for a wrong request (a reference of `--within` that names no document), when none failed its run, a `--within` with no reference or a word that is no reference, or `--within` with no base; for every command that reads the ledger, a pin made under a version of whyshelf's interpretation newer than this whyshelf knows, and for every `judge`, a record of the ledger of a newer form than it reads (install a newer whyshelf; see "Compatibility"); bad arguments, a reference that names nothing, more than one document, an unknown book (in a reference, `unlinked --book` or `status --book`) or a key its grammar refuses, a `status` filter that is no request (a `--standing` that is no standing, a `--readers` that is no count of readers, a `--where` with no `=` or with an empty value, a field no book declares, a value no book that declares the field reads, a field asked with `--where` or `--with` and with `--without`, or a `--without` of a field that every book declaring it requires, of the books asked when any are and one of them declares it), an `fmt --drop` with an empty name, with `id` or `key`, or with a name every book declares, a declaration that cannot be used, `get --approved` / `diff` of a document no approval stands about, a `--successor` that does not take the place of the document deprecated, for `new` a key that is taken, a book of slugs with no `--key`, entries the book refuses, a file already at the path, or a path the range of the book does not take (`include`, `exclude`), for `init` anything at the declaration's path, another file's of the template or a document's, a file that already writes a key the template gives, a declaration template that is not sound, or a file that came to be at a path between the look and the write, for `judge same` a name no valid document links (one only a document not valid links, or whose link dropped it, among them) or one linked in two spaces, a `--from` hash nothing pinned, several earlier hashes and none named, a pin whose comparison changed or whose hash was made under an older version of whyshelf's interpretation, nothing to declare (no pin of the name holds a hash, whatever is there now), or an edit the actor already declared, which awaits another name, for `judge moved` two names that are one, an old name no pin of an approval that stands is read as now (one only a link writes, or one already moved away), or pins read as it in two spaces (with `--prefix`, two prefixes that are one, a prefix no pinned name of any space is under, or only names no space can write under the new prefix, each listed in `refused`), for `judge exempt` a `--from` that is no `<book>.<link>` or no covering link into the document's book (not declared, declared with no cover, or into another book), a document the link reaches now or one decided against (an exemption unneeded at once), or a document an exemption already exempts from it (with `--artifact`: a `--from` that is no link to artifacts with a `cover`, a name its selection does not take now, or one a document reaches or already exempt, and, with `--artifact` together with document references, bad arguments), for `cover` a `--link` that is no covering link to artifacts, for `vocabulary` a name that is no vocabulary of the declaration, for `judge withdraw` an id that is no decision or declaration, or one already withdrawn, and for `rekey` a document no file carries or that is not one file with an identity and a key that read, a new key that is taken or that the book refuses, a book with no next key, a new file the range of the book does not take, a word for a document that writes no key in a link or two words for one, a document that writes the old key in a link and that no approval and no word decides, or whose word is against its approval (every one is listed in `problems`), a file already at the new file, or a file that is no longer what was read when it is written over (one changed before, between the two readings, is exit 1) |
//! | 3 | the run failed: for `gate`, a part that could not answer because its run failed (the trailers of the change that cannot be read among them); no declaration of the books is there (for `impact`, at either end; `contrast` tells it as that side's answer, though the ledger of such a side is read, and a ledger that cannot be read is exit 3), a file could not be read, written or put on disk (for `new`, `init` and `rekey`, part way too: the files written, or for `rekey` those not put back, are listed), a template `init` ships cannot be read, or Git is there and cannot read the repository (`check`, `init` and `judge approve`, which write nothing then) or, for `judge approve`, cannot read a HEAD that was born (a broken or unreadable branch ref) |
//!
//! `status` answers `{"docs", "filters", "health"}`: the documents that pass the
//! filters (all of them when none is given), the filters as given (`books` by
//! name and each once, `standings` in a fixed order, `where` as `{"field",
//! "value"}` in the order given, and `without` and `with` as the field names in the
//! order given, each empty when none was; `readers` by word, in a fixed order), and
//! the `health` of the whole project, not of the documents listed. A row of an
//! approved document
//! also carries `readers`: `{"count", "counted", "lapsed"}`, the names that approved
//! the content it stands on now, in every project whether or not it declares a rule
//! (`count` is `nobody`, `one` or `several`; `counted` are the names whose own latest
//! approval of that content has not lapsed, `lapsed` those whose has, so that an
//! approval every reading of which lapsed has none counted); a row with no approval
//! has none. The readers are those of the content the approval stands on, so a
//! stale row keeps the readers of what was approved (`--standing fresh` with
//! `--readers` asks what is read now), and `awaiting.readers` still names the last
//! reader when `readers` counts nobody. The filters are:
//!
//! - `--book <name>`: the documents of this book;
//! - `--standing <word>`: the documents at this standing, in the words of a
//!   document's `standing` in the answers (above);
//! - `--readers <word>`: the approved documents read by this many names now, in the
//!   words of `readers.count` (`nobody`, `one`, `several`), as the answers show them;
//!   `--readers one` lists what no second name reads now (one whose reading lapsed
//!   is `lapsed`, not counted), and does not list an approval
//!   every reading of which lapsed (that is `--readers nobody`). A document with no
//!   approval passes none. A name is the actor declared, so one person who gives two
//!   names reads as two;
//! - `--where <field>=<value>`: the documents whose book declares the field and
//!   whose value equals this one; for a list or tags field, whose list holds it as an
//!   item (for a tags field, one word of its vocabulary).
//!   The text after the first `=` is the value, read as the type of the field.
//! - `--without <field>`: the documents whose book declares the field and that
//!   hold no value for it (left out, or written with nothing in it).
//! - `--with <field>`: the documents whose book declares the field and that hold a
//!   value for it, whichever (written, with something in it). A field every book
//!   that declares it requires is answered: every valid document of those books has
//!   a value.
//!
//! Each may be repeated. A document must pass every kind given; of one kind
//! repeated, it passes by any one (`--book a --book b --standing stale` is the stale
//! documents of `a` or `b`), except that each `--where`, each `--without` and each
//! `--with` is a condition it must hold. A book or a field that is not declared, a
//! value no book that declares the field reads as its type, an empty value, a field
//! asked with `--where` or `--with` and with `--without`, a `--without` of a
//! field that every book declaring it requires (of the books asked, when any are and
//! one of them declares it), and a `--standing` or a `--readers` that is no word of
//! theirs are a request error
//! (exit 2) that lists every problem. A document that is not valid passes the
//! `--book` of any of its files and never a `--where`, a `--without` or a `--with`. The rule is on the page of [`domain::shelf::filter`].
//!
//! `check` answers `faults`: each thing that keeps `clean` false, one entry each,
//! empty exactly when `clean` is true, each with a `kind` and a sentence (`detail`), and
//! a field beside them for the kinds that have one: `schema`, `commits` (`file`; an
//! entry of `commits_problems`, its sentences joined by `; `), `left_out` (the fields of
//! its entry of `ignored.faults`: `why`, `part`, `asked`, `rule` or `link`), `book_dir`
//! (`book`, `dir`, as in `health.book_dirs`), `invalid` (`file`, `problems` as in
//! `health.invalid`, and `keys`, each `book:KEY` a problem names as written by another
//! file too), `cycle` (`docs`),
//! `ledger_problem`, `unreadable_record` (`file`), `unresolved_link` (`doc`, `link`),
//! `uncovered` (`doc`, `link` as `<book>.<link>`), `artifact_uncovered` (`name`,
//! `link`), `cover_unsound`, `cover_not_whole` and `cover_selects_nothing` (`link`).
//! Which of them count is the library's
//! ([`BooksCheck::faults`](app::shelf::BooksCheck::faults)); the sentence of an
//! unresolved link, a listing not whole and a selection that takes nothing is the line
//! `check` writes on stderr for one of strength `warn`, after `warning: `.
//!
//! `check` answers `commits_problems`: what is wrong with `.whyshelf/commits.toml` (see
//! "Who may decide"), read before the declaration and apart from it, so told whether
//! the declaration can be used or not; empty when the project has no map. Each is
//! `{"kind", "file", "details"}`: `kind` `unusable` (it cannot be read, or is not a
//! sound map: `details` has a sentence for each problem), `not_a_file`, `through_link`
//! (it, or a directory above it, is a symbolic link; said once, whatever else goes
//! through that link) or `ledger_through_link` (the ledger's directory goes through a
//! symbolic link while the map is there, `file` `.whyshelf/ledger`). Each makes `clean`
//! false (exit 1).
//!
//! `check` answers `clean` (whether it exits 0) beside what it found; each of its
//! `books` is `{"name", "dir", "valid", "invalid", "skipped", "skipped_files"}`; its
//! `uncovered` lists each document a covering link does not reach as `{"doc",
//! "book", "link", "severity"}`, the book and link expected to reach it and their
//! strength (`warn` or `error`), and the `not_covered` notice carries the same
//! `severity` and `book`. Its `exempt` lists each exemption that stands in the place
//! of a gap as `{"doc", "book", "link", "severity", "exemption", "actor", "ran_by",
//! "at", "reason"}` (`exemption` is the record id `judge withdraw` takes); its
//! `exemption_unneeded` each exemption no longer needed as `{"doc", "book", "link",
//! "exemption", "actor", "ran_by", "at", "reason", "why", "detail"}`, with `why` one of
//! `reached`, `not_declared`, `no_cover`, `other_book`, `not_valid` or
//! `decided_against` and `detail` the sentence of the stderr line, after
//! `warning: ` and before `; withdraw it`; and its `exemption_repeated` each
//! document two or more exemptions exempt from one link as `{"doc", "book",
//! "link", "exemptions", "detail"}`. A `doc` is `{"id", "key"}`, with a null key
//! for a document that is not valid. The notices `not_covered`, `exempt`,
//! `exemption_unneeded` and `exemption_repeated` carry the `book` and the `link`;
//! `exempt` and `exemption_unneeded` carry the exemption in `declared`, and
//! `exemption_repeated` every one of them; `exemption_unneeded` carries the same
//! `why`, and its `detail` names the document `it`. Each entry of `uncovered`,
//! `absent`, `exemption_unneeded` and `exemption_repeated` also has `next` and `steps`,
//! as an origin of `stale` has them (see "What settles an origin"): the commands that
//! can settle it, as they are typed, each with the `--root` the run had, and `steps`,
//! the same commands each as `{"command", "effect": {"scope", "writes", "expiry"}}`;
//! a person completes what is in `<...>` and runs them, and whyshelf runs none. An
//! entry of `uncovered` has the `judge exempt` of the document from its link, whatever
//! its strength (the gap is what an exemption is for); one of `exemption_unneeded` has
//! `judge withdraw <record id>`, and, when it is surplus, `judge withdraw --surplus`
//! after it; one of `exemption_repeated` has `judge withdraw` of every record that
//! `--surplus` would take back of the group, and `judge withdraw --surplus`; an entry
//! of `absent` has `moves` and `judge moved` when an approval that stands pinned
//! something at the name (it may have moved), and none when only a document writes it
//! (the document is mended by editing it). Their `effect` words are `named_records`
//! or `every_surplus_exemption` for `scope` of a withdrawal (`one_doc` or `one_artifact`
//! for an exemption), and `withdrawal` or `exemption` for `writes`. `next` and `steps`
//! are empty together, and for every entry when the root is no UTF-8 text; then `check`
//! (and `cover`) write on stderr the same warning `stale` writes, that no next command
//! is given. `check`'s `collisions` (left
//! out when there is none) lists each key that two or more files write, once, as
//! `{"key", "files": [{"path", "id"}], "detail"}`, every file and its identity
//! (null when it cannot be read), without saying which to renumber.
//!
//! `check` also answers, as every answer that carries `health` does, `health.book_dirs`:
//! each book whose directory is not there, as `{"book", "dir", "why", "unfollowed",
//! "gaps", "gone", "detail"}`, with `dir` as declared, `why` `missing` or
//! `not_a_directory`, `unfollowed` the documents with a link into the book that cannot be
//! followed for that reason, `gaps` the covering links into it (each `<book>.<link>`), `gone` the approved
//! documents that are gone and that the pin of another approval ties to the book, and
//! `detail` the sentence, which says to make the directory with a file in it (Git keeps
//! no empty directory) or to correct `dir`. A book whose directory is there and holds no
//! document is no fault. `init` writes an empty `.gitkeep` into the directory of each book
//! that gets no document. `check`'s `unresolved` lists each link of a valid document, of
//! any meaning, that cannot be followed, as `{"doc", "link", "means", "written", "book",
//! "key", "why", "counts", ..., "told_by", "detail"}`: `why` one of `malformed`,
//! `missing`, `ambiguous`, `no_identity`, `target_invalid` or `no_book_dir`; `counts`
//! `fails` with a `severity` (`error` for every meaning) or `aside` with an `aside`
//! (`denied`, `deprecated` or `retired`: the document is decided against, and the fault is
//! listed and counts for nothing), the field of the other being absent, not null;
//! `told_by` `notice` or `cause` (an approved document's `depends` link is told by its
//! `links_changed` cause alone, and by no notice); and `detail` the one sentence of a link
//! that cannot be followed, as `stale`, `get` and `new` tell it. An entry that `fails` at
//! `error` makes `clean` false. The notices `depends_unresolved` and `replaces_unresolved`
//! join `informs_unresolved`, with `severity`, `counts` and `aside` as above; the answer of
//! `new` lists each `unresolved_links` entry with its `means`. The answer's version stays
//! 1: fields and words are only added.
//!
//! `check` also answers `ignored`: whether Git leaves out of a clone the declaration,
//! the ledger or, when the tree holds one, `.whyshelf/commits.toml` (without it a
//! clone's gate asks nothing of who committed a record), which a clone needs to check
//! as this tree does, as `{"state", "faults"}`
//! (null when the declaration cannot be used). `state` is `asked`, or why nothing was
//! asked, which is clean: `not_a_repository` (the project is in no Git repository) or
//! `no_git` (no `git` can be run here; `check` says so in a `note:` line on stderr).
//! Each entry of `faults` is one reason one part is left out, the declaration's first,
//! as `{"part", "why", "asked", "rule" or "link", "detail"}`: `part` `declaration`,
//! `ledger` or `commits`; `why` `ignored` (a rule of Git, with `rule`: `{"file", "line",
//! "pattern"}`) or `beyond_link` (a symbolic link on the way, with `link`: `{"path",
//! "leads"}`, `leads` `outside` for a link out of the project or `nowhere` for one that
//! is broken or cannot be followed), the field of the other being absent; `asked` each
//! path the reason leaves out, in the order asked, as `{"kind", "path", "at"}`, `kind`
//! `declaration` (its file), `new_records` (the ledger's directory, as the place the
//! records `judge` writes go), `record` (a record there that is not committed, or
//! one that is a symbolic link, committed or not) or `commits` (the file of the map of
//! committers), and
//! `at`, only where a rule met the path past a symbolic link inside the project, the
//! path it met (where the link led, or the link itself); and `detail` the sentence,
//! which names the path, the rule and the mend. A link that stays inside the project
//! is followed, and where it leads is asked about with the link itself; one out of the
//! project is a fault though the repository holds where it leads (where the project
//! root is a subdirectory of it), as Git keeps the link and not what it points to. A
//! committed record is never left out by a rule, though one that is a link is followed
//! like any link (out of the project, or to a path a rule leaves out, it is a fault),
//! and a record neither ignored nor committed yet
//! is no fault. `rule.file` is as Git names it: an ignore file of the work tree from the
//! top of the repository (not from the project root), `.git/info/exclude`, or the
//! global excludes file by the path the settings give it, often an absolute path in
//! the home directory, so the answer may hold a path of the machine it ran on. Any entry
//! makes `clean` false (exit 1). Where Git is there and cannot read the repository (an
//! owner it does not trust, a broken `.git` file), `check` fails the run (exit 3) with
//! Git's words, and never passes.
//!
//! Beside them `check` answers, for the covering links to artifacts, five more lists
//! (the answer's version stays 1: fields are only added). `artifact_uncovered` lists
//! each name or part nobody reaches as `{"book", "link", "name", "space", "severity",
//! "of", "whole", "part_kinds"}`, with `of` `name` (`whole` and `part_kinds` null) or
//! `part` (`whole` the link of `parts = { whole = "<link>" }` the part is to be named
//! under, `part_kinds` the words of `kinds` of the part in the answer of `cover`, and
//! `severity` the strength its cover gives a part: `warn` when `parts` say
//! `strength = "warn"`);
//! `artifact_exempt`, `artifact_exemption_unneeded` and `artifact_exemption_repeated`
//! list the exemptions of artifacts as `exempt`, `exemption_unneeded` and
//! `exemption_repeated` list those of documents, with `name` and `space` in the place
//! of `doc` (and, for `artifact_exempt`, `severity` the strength of the cover for a
//! name and, for a part, the strength its cover gives a part, `warn` when `parts` say
//! `strength = "warn"`; for `artifact_exemption_unneeded`, `why` one of `reached`,
//! `not_declared`, `no_cover`, `other_space`, `not_listed` or `names_found`: an
//! exemption of a part stands only while no name is found in it, so one in which
//! names are found now leaves the part a gap until a document names it under the link
//! of parts, and is told here and on stderr); and `artifact_cover`
//! lists each covering link as `{"book", "link", "space", "severity", "selection":
//! {"include", "exclude"}, "completeness", "why", "parts_whole", "assessed_whole",
//! "selects_nothing", "selected", "reached", "exempt", "gaps", "problems", "detail"}`,
//! with `completeness` `all`, `partial`, `cannot_list` or `not_asked` (`why` says why
//! when it is not `all`), `parts_whole` the link of `parts = { whole = "<link>" }`
//! (null when the cover declares none), `assessed_whole` true when the listing is
//! `all` or is in parts the cover takes whole through `parts_whole` and the link has
//! no `problems`, and the counts (of names and parts) null unless it is
//! `assessed_whole`. A link with `problems` (a part in another space than that of
//! `parts_whole`) is assessed in nothing: it is not `assessed_whole`, its counts are
//! null, it tells no gap, and no exemption from it can be told needed or not. A gap is told only of a link that is `assessed_whole`; a
//! part that is a gap, whatever was read of it (one read with no name found in it as
//! well), is in `artifact_uncovered` in the space it is in, and is exempt by that
//! name with `judge exempt --artifact <name> --from <book>.<covering link>`. Each entry
//! of `artifact_uncovered`, `artifact_exemption_unneeded` and
//! `artifact_exemption_repeated` has `next` and `steps` as the entries of documents
//! have them (the `judge exempt --artifact` of a name or a part, or a `judge
//! withdraw`). `clean`
//! is false for a gap of an `error` link (but a part its `parts` lower to `warn`), for
//! such a link that is not `assessed_whole`, for such a link that `selects_nothing`,
//! and for a link of either strength with `problems`. On stderr `check` writes a line
//! for each name or part nobody reaches at `warn` (`warning: <name> in <space> is
//! reached by no <book>.<link> (cover = "warn")`, the name and the space each in
//! backticks; for a part an `error` cover lowers, `(parts = { strength = "warn" })` in
//! the place of `(cover = "warn")`; and for a part, `, a part taken whole through
//! <book>.<link of parts>` after it), for a `warn` link one for each such link that is
//! not `assessed_whole` or that selects nothing, and
//! one for each exemption of an artifact no longer needed (with its `judge
//! withdraw`) or repeated, as it does for documents.
//!
//! `cover` answers `{"schema_problems": [...], "links": [...], "uncovered": [...],
//! "exempt": [...], "exemption_unneeded": [...], "exemption_repeated": [...],
//! "health": ...}`: each link is the entry of `artifact_cover` with `names`, each
//! name the link takes (when it is `assessed_whole`) as `{"name", "stands",
//! "exemption"}` with `stands` `reached`, `exempt` (and the record id) or `gap`, and
//! `parts`, each part of a listing the cover takes whole as `{"name", "space",
//! "read", "found", "why", "kinds", "stands", "exemption"}` with `read` `found` or
//! `unread`, `kinds` what keeps it from being listed whole in words the same for every
//! space (`unseen_names`, names reading its text does not show, such as what a macro
//! that is not expanded writes or names another text holds, and `unnamed_docs`, docs
//! the listing cannot name or does not read, each once and in that order; `["unread"]`
//! for a part that could not be read, as `read` says), `why` the adapter's sentence,
//! and `stands` as for a name; the lists are those of `check`, of the link asked for
//! with `--link` or of every one.
//! A `--link` that is no covering link to artifacts is a request error (exit 2).
//! `judge exempt --artifact` answers each exemption with `artifact` and `space` in
//! the place of `doc`, null for the one that is not.
//!
//! `map` answers `{"schema_problems": [...], "books": [...], "links": [...],
//! "vocabularies": [...], "vouch": {...}, "diagram": ...}`: each book with its `name`, `dir`, `key`
//! (`{"kind": "prefix", "prefix"}` or `{"kind": "slug"}`), `include`, `exclude` and
//! `without_front_matter` as written, or null (see "A book in an existing
//! directory"),
//! `description` and `fields` (`name`, `type`,
//! `words` of an enum, `vocabulary` of a `tags` field (null for any other type),
//! `required`); each vocabulary, in the order declared, with its `name` and its
//! `words`, sorted, and no count of their use; each link with the book it is `from`, its
//! `name`, its `target` (`{"kind": "book", "book"}` or `{"kind": "artifact",
//! "space", "compare", "ignore"}`), `means`, `count`, `cover` (true for either
//! strength, of a link into a book or to artifacts), `cover_severity` (`warn`,
//! `error`, or null when `cover` is false), `selection` (`{"include", "exclude"}` of
//! a link to artifacts that covers, as written; null for any other), `parts_whole`
//! (the link of `parts = { whole = "<link>" }` of such a cover; null otherwise),
//! `preset` (the preset a link to artifacts was expanded from, or null) and
//! `preset_by_default` (whether that preset is the default), as the declaration
//! writes them, its presets expanded, and in its order, with one exception: the
//! `words` of an enum and the prefixes of `ignore` are sets, so they are answered
//! sorted. `vouch` holds, by space, the macros the project vouches for
//! (`[space.<space>] vouch`), each space's words as written and in their order; a
//! space with none is not named. `diagram` is the same as text, one block per book: a line of its name,
//! key and description, then a line per link with its meaning, `cover` (`cover`, or
//! `cover(warn)` for `warn`), count (`1`, `0..1`, `0..`, `1..`), preset
//! (`preset=<name>`, or `preset=<name>(default)`) and target (for a covering link to
//! artifacts, ending in `include="..."` and `exclude="..."`), every column aligned
//! across the drawing. It
//! is null, and `books`, `links`, `vocabularies` and `vouch` are empty, when `schema_problems` lists why
//! the declaration cannot be used, as `check` lists it.
//!
//! `vocabulary` answers `{"vocabularies": [...], "health": ...}`: each vocabulary asked for (every
//! one without a name), in the order declared, as `{"name", "words"}`, each word
//! sorted, as `{"word", "documents", "fields"}`: `documents` is how many valid
//! documents hold the word, of any standing and each once, and 0 for a word none
//! holds; `fields` lists, as `{"book", "field", "documents"}` and in the order of the
//! books and their fields, each field that holds it in some document. A document that
//! is not valid holds no word, and is told in `health` as in every answer that reads
//! the documents. A name that is no vocabulary of the declaration is a request error
//! (exit 2), and a declaration with no vocabulary answers an empty list.
//!
//! `unlinked` answers `{"isolated": [...], "schema_problems": [...], "no_incoming":
//! [...], "no_outgoing": [...], "decided_against": {"isolated": [...],
//! "no_incoming": [...], "no_outgoing": [...]}, "health": ...}`, each entry
//! `{"book", "row"}` with the document as `status` shows it. The three lists are
//! disjoint. `isolated` is the place to look first: the documents that hold no link
//! and that no link from a document that stands reaches. `no_incoming`
//! holds those no link reaches, and `no_outgoing` those that hold none. What the
//! declaration makes inevitable is left out, and a document decided against reaches
//! nothing; the rule is on [`Linkage`](domain::shelf::trace::Linkage). The documents
//! decided against ([`NotStanding`](domain::shelf::ledger::NotStanding)) are listed
//! in `decided_against`, the pending and approved ones at the top. Lists are in the order the declaration
//! writes the books, then by identity. `--no-incoming` or `--no-outgoing` asks for
//! one of the two one-way lists, and the other is null; `isolated` is always
//! answered. Files that are no document are in `health`, not in a list. When
//! `schema_problems` lists why the declaration cannot be used, as `check` lists it,
//! the lists asked for are empty and `health` is null.
//!
//! `new` answers `{"doc": {"id", "key"}, "file": ..., "unresolved_links": [{"link",
//! "written", "why"}]}`. On 1 (a refusal), 2 and 3 the JSON is `{"error": "refused" |
//! "request" | "failed", "messages": [...], "candidates": [...], "problems": [...]}`
//! (`problems`: each problem of a declaration that cannot be used, or of a new
//! document that would be invalid) and the same chain goes to stderr.
//!
//! `stats` answers `{"since", "approvals": {"docs": [{"doc", "approvals", "again",
//! "revoked"}], "books": [{"book", "docs", "approvals", "again", "revoked"}]},
//! "pending": [{"book", "count", "median_ms", "p90_ms", "max_ms"}], "runs": {"count",
//! "median", "p90", "max", "largest": [{"at", "actor", "size"}]}, "origins":
//! [{"origin", "count"}], "health", "drawing"}`: `since` as given (as `--until`: an
//! RFC 3339 time with an offset or `Z`, or a date `YYYY-MM-DD`, the start of that
//! day in UTC; a time with no offset is refused, exit 2; null without it), an origin as `stale` names one (`{"kind": "doc",
//! "doc"}` or `{"kind": "artifact", "path", "name", "space"}`). `drawing` is the
//! same as text for a person (`jq -r .drawing`), made from the answer alone: the
//! approvals per book, the documents approved again most often, the pending time
//! per book in hours and minutes, the runs and the largest (their times RFC 3339
//! in UTC), and the origins most often under an approval made again, each section
//! in aligned columns and saying so when it has nothing. Each measure, what
//! `--since` keeps and the order of every list are defined on
//! [`stats`](domain::shelf::stats). No measure reads a clock: the times are those of
//! the records and of the identities, so the same ledger and documents always give
//! the same measures. `health` beside them is read as every answer's is.
//!
//! `moves` answers `{"absent": [{"space", "name", "pinned_by": [{"id", "key"}],
//! "candidates": [{"name", "found", "similarity", "present"}], "notes": [{"kind",
//! "detail"}]}], "cannot_suggest": [...], "prefixes": [{"from", "to", "moved":
//! [{"space", "name"}], "not_asked": [...]}], "refused_prefixes": [{"from", "to",
//! "refused"}],
//! "untried_prefixes", "health", "drawing"}`: the gone names by
//! space and then by name, each with the documents whose approvals pin it; its
//! candidates `same_content` first, then `renamed` from the most alike
//! (`similarity`, a percent, null when none was given), then `same_end` (the name
//! ends as the gone one does, and nothing more is known; `similarity` null), then by
//! name, a candidate
//! that is the name itself or another gone name left out, each a name as written on
//! disk (a move in case only is one); `present` whether something is at the
//! candidate now; `notes` what could not be looked at, each `kind` one of
//! `in_two_spaces`, `no_repository`, `no_revision`, `unknown_revision`,
//! `history_unreadable`, `search_unavailable`, `scan_truncated`,
//! `unreadable_skipped`, `too_large_skipped`, `candidates_cut`,
//! `no_content` (every pin of it compares presence only, as the preset `code` does:
//! there is no content to search for, and only Git's renames can suggest), in that
//! order, each once, with a `detail` sentence (`history_unreadable` also where Git is
//! there and cannot read the repository, its `detail` what Git said; the files are
//! then looked through without Git); `cannot_suggest` the spaces
//! of gone names whose adapter cannot suggest, sorted; `prefixes` and
//! `refused_prefixes` the moves of a prefix that gone names share, those that stand
//! against what is there now (with the names each moves, as they are now, and
//! `not_asked`, the spaces whose adapter takes no prefix, as `judge moved --prefix`
//! gives them) and those that do not (with how many names cannot be moved), each in
//! the order the moves were tried: first a move that a candidate found the best way
//! carries (`same_content` before `renamed` before `same_end`), then the one the most
//! gone names share, then by the move (whether the actor is admitted to declare a move
//! is not tried); `untried_prefixes` how many were not tried. `drawing` is the same as text
//! (`jq -r .drawing`). A file or a directory or a page that cannot be read, a history
//! that cannot be read and a bound reached are notes, and the answer is given: exit 0. A
//! declaration that cannot be used is exit 2, as for every reading command, and a
//! port that fails (a ledger or a document that cannot be read, Git that cannot be
//! run or takes longer than 30 s for a listing) exit 3.
//!
//! `doctor` answers `{"findings": [...], "counts", "next", "not_asked_spaces": [...],
//! "health", "drawing"}`: each finding has a `kind` and `next`, the commands to look further
//! (with the `--root` the run had; none when that root is no text). The kinds, in
//! this order:
//!
//! | `kind` | when | fields | `next` |
//! |---|---|---|---|
//! | `whole_files` | a document's `depends` link in the space `file` names a file, another space lists one name or more in that file alone, and the document names none of them in a link of that space; not when the file is a part of the listing and a `cover` of the book, whose own listing (as `cover` tells it) has the file among its parts, takes parts whole through the link that names it; a file the selection of the cover does not take is told | `doc`, `link`, `file`, `space`, `listing` (`{"kind": "all"}`, or `{"kind": "at_least", "why"}`), `again` (approvals made again the file is an origin of) | `guide tests`, `check` |
//! | `unlisted` | a space reads the selection of the file alone and can tell no name of it: it listed nothing, a listing cut short or in parts found none, or the file could not be read (never read as a file with no name in it; only a listing of everything with no name is one, and no finding; nor is a part that a `cover` takes whole) | `file`, `space`, `why` | `cover` |
//! | `again_undeclared` | a document or an artifact is the origin of two approvals made again or more (as `stats` counts them) and no declaration names it: no `judge same` of it, and no `judge moved` to it (a name read through the moves, as a pin is) | `origin` (as `stats` writes one), `count` | `stats`, `guide after-change` |
//! | `shared_artifact` | an artifact two documents or more name in a `depends` link is the origin of an approval made again | `artifact`, `documents`, `again` | `units`, `guide wide` |
//! | `absent` | a name an approval that stands pinned something at has nothing behind it now (the names of `moves`) | `artifact`, `documents` | `moves` |
//!
//! Within a kind the costliest come first and a tie is told by a key, so the order is
//! the same every time: `whole_files` and `again_undeclared` by the approvals made
//! again (`again`, `count`), the most first, then (`whole_files`) by file, space,
//! document and link and (`again_undeclared`) as `stats` orders its origins;
//! `shared_artifact` by the documents standing on it, then by `again`, then by space
//! and name; `unlisted` by file and space; `absent` by space and name.
//! `not_asked_spaces` are the spaces whose adapter reads no selection (`rust-item`,
//! `js-test`), so no file is put to them, sorted. The rules are on the page of
//! [`doctor`](domain::shelf::doctor).
//!
//! `findings` holds at most the first 20 of each kind, the costliest, unless
//! `doctor --all` is run. `counts` is `{"whole_files": {"total", "shown"}, "unlisted":
//! ..., "again_undeclared": ..., "shared_artifact": ..., "absent": ...}`, with how
//! many findings of each kind there are and how many `findings` holds; the answer's
//! own `next` is `[]` unless something is cut, and then the command with `--all` (with
//! the `--root` the run had; none when that root is no text); `drawing` says how many
//! of each kind were cut. It says only what the ledger, the declaration
//! and the listings show, and never what an edit meant. `drawing` is the same as text
//! (`jq -r .drawing`). Exit 0 whatever it finds; a declaration that cannot be used is
//! exit 2 and a port that fails exit 3, as for every reading command.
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
//! `fmt` answers `{"rewritten": [...], "in_form": <count>, "not_in_form": null,
//! "left_alone": [{"file", "reason", "line", "detail"}], "dropped": [{"file",
//! "names"}]}`, the files by their path under the root; `fmt --check` answers the
//! same with `rewritten` empty and `not_in_form` the files `fmt` would write.
//! `dropped` is, for each file in `rewritten` (for `--check`, in `not_in_form`) that
//! loses an entry of a name given to `--drop`, the names it loses, in the order of
//! the names; it is empty without `--drop`. `in_form` is a count, not a list: it
//! is most files, and nothing is to be done about them. A `reason` is `unparsed`,
//! `comment` (with its `line` in the file), `reads_otherwise`, `read_only`,
//! `linked` or `changed`. A
//! declaration that cannot be used is exit 2, as for every reading command, and a
//! file that cannot be read or written exit 3.
//!
//! `rekey` answers `{"dry_run", "moved", "rewritten", "stayed", "both", "mentions",
//! "approvals", "written"}`:
//!
//! | field | holds |
//! |---|---|
//! | `dry_run` | whether nothing was written (`--dry-run`) |
//! | `moved` | the document that took the new key: `{"doc": {"id", "key"}, "from_key", "to_key", "from_file", "to_file"}`, the keys as `book:KEY` |
//! | `rewritten` | each document whose links that wrote the old key now write the new one |
//! | `stayed` | each document whose links keep the old key, which another document has now |
//! | `both` | each document whose links keep the old key and gained the new one |
//! | `mentions` | the valid documents `{"id", "key"}`, and the document that took the new key, whose body names the old key, not changed (the hash covers a body) |
//! | `approvals` | the document that took the new key and each document of the three lists above, as `status` shows one, read from the files after the write; empty with `--dry-run` |
//! | `written` | `{"created", "replaced": [...], "removed"}`, the files, or null with `--dry-run` |
//!
//! Each of `rewritten`, `stayed` and `both` is `{"doc", "file", "why", "items": [{"link",
//! "written"}], "detail"}`: `items` the keys it wrote for the old key, `why` one of
//! `only_writer` (no other file writes the old key), `pinned` (its approval pinned the
//! document) or `asked` (a word said so), and `detail` a sentence that names `--both`
//! where a document can have meant both. A document with no identity that can be read has
//! a null `doc`. A refusal lists in `problems` each document that is not decided, each
//! word against an approval, each file that could not be read, and each difference
//! between the files and the plan; a refusal that lists none says all in `messages`.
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
//! know) stops every `judge`, both exit 2, naming them, while the reading commands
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
//! of the answers; their version stays 1.
//!
//! The table `[space.<space>]` of the declaration (`vouch`, the macros a project vouches
//! for) is a key a whyshelf before it does not know: it refuses the declaration, so a
//! project that writes one runs a whyshelf that reads it, in its CI too. Words written
//! or changed over the same content can turn a test not found from cannot tell
//! (`unknown`) to absent: that is a change of the declaration, not of an
//! interpretation, so no version goes up and `judge reinterpret` takes nothing of it.
//! `map`'s `vouch` is a new key of the answer; its version stays 1.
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
//! | `whyshelf-cli` | No code: its last release, 0.6.0, says that the command is in the crate `whyshelf`. | — |
//! | `whyshelf-test-support` | Tests only, not published: the root of the repository, the directory of each package, reading and writing its files, and (`bless`) the one comparison of a generated file with its file, written when asked. | — |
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
