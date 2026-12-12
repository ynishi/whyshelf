# whyshelf — pointers for coding agents

- What the project is and promises: [README.md](README.md). The crate layout: the
  section `# Crates` of [crates/whyshelf/src/lib.rs](crates/whyshelf/src/lib.rs).
- Disclosure policy — read before anything ships:
  [PUBLIC_DEVELOPMENT.md](PUBLIC_DEVELOPMENT.md)
- Issue, branch, commit and PR conventions:
  [CONTRIBUTING.md](CONTRIBUTING.md)
- Security reports: [SECURITY.md](SECURITY.md)
- Where documents live:
  - requirements, decisions and verifications: whyshelf under `books/`
    (declared in `.whyshelf/books.toml`, decisions in `.whyshelf/ledger/`);
    check them with `whyshelf check` and `whyshelf stale`. How a change goes
    through them:
    [CONTRIBUTING.md](CONTRIBUTING.md#working-with-the-books).
  - everything else (concepts, file formats, the command line, the code):
    RustDoc (crate and module docs, diagrams as ASCII in code blocks tagged
    `text`). `cargo doc` must be warning-free (`just rust-doc`). Code
    documentation outranks stale issue text.
  - the JSON Schema of the declaration, of a record of the ledger and of a book's
    front matter: made by `whyshelf schema` from the rules the files are read
    with, and copied to `schemas/` by a test (`crates/whyshelf/tests/file_shapes.rs`,
    which writes them again when run with the assignment
    `whyshelf_test_support::bless::ASK`). Do not edit those files by hand (the examples in `schemas/examples/` are
    written by hand, except `record.json`, which copies a record of this ledger).
  - the project site: `site/` (Hugo and Hextra). Build and check it with
    `just site-serve`, `just site-build` and `just site-check`. The rules for
    writing its text are in [site/WRITING.md](site/WRITING.md).
- Never work on `main`; one branch per issue, cut from `origin/main` after a
  fetch. `just worktree-new <type> <slug>` from the main checkout does that and
  runs `just branch-check`; `just worktree-remove <slug>` removes it, with its
  build directory, once `origin/main` holds the branch.
- `just check` is green. [CONTRIBUTING.md](CONTRIBUTING.md#verification) says
  what it covers, and what to run at which stage (`just rust-check` before the
  books are approved, `just check` after, `just pre-push` before a push).
  `mise install` gets the tools the recipes run (`mise.toml`).
- Review a change locally before it goes up — by a person or an AI agent — and
  say in the PR body who or what reviewed it.
  [CONTRIBUTING.md](CONTRIBUTING.md#review) says how (blind, starting from
  whyshelf) and lists the questions a review answers.
- An agent pushes, opens and merges its pull request only through the procedure
  of [CONTRIBUTING.md](CONTRIBUTING.md#pull-requests).
- Layers: `whyshelf-core` (domain, app) never depends on an I/O crate; adapters
  go in `whyshelf-infra`. See `# Crates` in
  [crates/whyshelf/src/lib.rs](crates/whyshelf/src/lib.rs).
