# The whyshelf site

This is the source of the project site. It uses Hugo, with the Hextra theme as a Hugo module. The pages are in `content/`. The rules for writing them are in [WRITING.md](WRITING.md).

## Tools

The tools the site needs, and their versions, are in `mise.toml` at the root of the repository. `mise install` installs them.

The `just site-*` recipes need [mise](https://mise.jdx.dev). They check the tools they need first (`just tools-check`), and stop, saying to run `mise install`, when mise or one of them is missing.

## Commands

Run these from the root of the repository.

| Command | What it does |
|---|---|
| `just site-serve` | Serves the site on this machine, with live reload. |
| `just site-build` | Builds the site into `site/public`. |
| `just site-lint` | Runs `vale sync`, then Vale on every Markdown file the site tracks. |
| `just site-check` | Runs `site-build` and `site-lint`. The `site` job of the `check` workflow runs it. |

`just site-build <base_url>` builds for another address. The deploy uses this.

## The site's own directories

`data/` and `words/` hold only files that tests write, and nobody edits them by hand. They hold the ways past the gate, which the test `gate_scenarios` makes from its list: the data that the page Ways past the gate shows (`data/`), and the words that Vale checks (`words/`, which Hugo does not build). The constants of that test say where each file is. A change under `site/` runs `just check`, so a hand edit fails the test that writes the files.

## What the site reads from outside `site/`

- The page of the file formats (`content/docs/file-formats.md`): the files in `schemas/` at the root of the repository, which `hugo.yaml` mounts at `assets/schemas`. The shortcodes `file-schema` and `file-example` show them, and the build fails when a file is missing. A test makes `declaration.json`, `record.json` and `sample/front-matter.json` from `whyshelf schema`; run it with the assignment `whyshelf_test_support::bless::ASK` to write them again. People write the examples in `schemas/examples/` by hand, and a test holds each to its schema.

## Publishing

Publishing is a person's decision. The workflow `pages.yml` runs only when someone starts it by hand, and only on `main`.

The repository owner sets this up once:

1. In the repository settings, turn on GitHub Pages and choose GitHub Actions as the source.
2. In the `github-pages` environment, add required reviewers, and limit deployment branches to `main`.
3. To make the `site` job a required check, add it to the ruleset of `main`.

To publish, run the `pages` workflow from the Actions tab. Publish after a release that has the commands the pages say: a page can name a command that only the next release has.
