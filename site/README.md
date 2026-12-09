# The whyshelf site

The source of the project site: Hugo, with the Hextra theme as a Hugo module. The pages are in `content/`. The rules for writing them are in [WRITING.md](WRITING.md).

## Tools

- Hugo (extended): the version is in [.hugo-version](.hugo-version).
- Vale: the version is in [.vale-version](.vale-version).
- Go: the version is in [go.mod](go.mod). Hugo needs it to fetch the theme.
- [just](https://github.com/casey/just).

A `just site-*` recipe stops when the Hugo or Vale on your path differs from the version in those files.

## Commands

Run these from the root of the repository.

| Command | What it does |
|---|---|
| `just site-serve` | Serves the site on this machine, with live reload. |
| `just site-build` | Builds the site into `site/public`. |
| `just site-lint` | Runs `vale sync`, then Vale on `site/content/`, on `WRITING.md` and on the words file of the ways past the gate, `crates/whyshelf-cli/tests/gate/scenarios.md`. |
| `just site-check` | Runs `site-build` and `site-lint`. The `site` job of the `check` workflow runs it. |

`just site-build <base_url>` builds for another address. The deploy uses this.

## What the site reads from outside `site/`

- The ways past the gate: the data in `crates/whyshelf-cli/tests/gate/data`, made by a test.
- The page of the file formats (`content/docs/file-formats.md`): the files in `schemas/` at the root of the repository, which `hugo.yaml` mounts at `assets/schemas`. The shortcodes `file-schema` and `file-example` show them, and the build fails when a file is missing. A test makes `declaration.json`, `record.json` and `sample/front-matter.json` from `whyshelf schema`; run it with `WHYSHELF_BLESS_DOC_LISTS=1` to write them again. The examples in `schemas/examples/` are written by hand, and a test holds each to its schema.

## Publishing

Publishing is a person's decision. The workflow `pages.yml` runs only when someone starts it by hand, and only on `main`.

The repository owner sets this up once:

1. In the repository settings, turn on GitHub Pages and choose GitHub Actions as the source.
2. In the `github-pages` environment, add required reviewers, and limit deployment branches to `main`.
3. To make the `site` job a required check, add it to the ruleset of `main`.

To publish, run the `pages` workflow from the Actions tab. Publish after a release that has the commands the pages say: a page can name a command that only the next release has.
