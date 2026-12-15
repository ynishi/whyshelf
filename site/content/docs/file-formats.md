---
title: File formats
weight: 8
---

This page is the reference for the three kinds of file that whyshelf reads: the declaration of the books, the front matter of a document, and a record of the ledger. For each, it gives an example, the rules that are easy to get wrong, and a JSON Schema. You can use a schema in an editor, or in a script that writes the files.

A *book* is one kind of document that a project declares. A *ledger* is the directory of records that whyshelf writes when a person decides something about a document. A *schema* here is a JSON Schema: a file that says which keys a file may hold and what each value may be.

## How the schemas are kept

Each schema is made by the `whyshelf` command from the same rules the command reads the files with. `whyshelf schema` prints them under `files`, and the repository keeps a copy of each in the directory `schemas/`. A test fails when a copy differs from what the command prints.

- **A schema can say less than the reader does.** A file that fits its schema may still be refused. The sections below say what the schema leaves out.
- **A schema never says more than the reader does.** A file that the reader accepts fits its schema. The one exception is a time with a zone name, in the section on the declaration.
- **Pin a schema to a release.** Every release is a tag of the repository, so the address of a file at a tag does not change: `https://raw.githubusercontent.com/ynishi/whyshelf/v<version>/schemas/declaration.json`. The [changelog](https://github.com/ynishi/whyshelf/blob/main/CHANGELOG.md) says when a release changes a schema.

## The declaration

The declaration is the file `.whyshelf/books.toml`. A person writes it. This example declares a book of findings and a book of requirements that stand on them and on a file of tests.

{{< file-example "books.toml" >}}

These rules are easy to get wrong.

- A word that the declaration takes is one of a short list: the schema lists the words of `type`, `key`, `count`, `means`, `compare`, `cover` and `without_front_matter`.
- A link to artifacts (`target = "artifact"`) means `depends` or `informs`. Only a link to a book may mean `replaces`.
- A table takes the keys it names and no other. A key it does not name is an error when whyshelf reads the file.
- A time (`since`, `from`, `until`) is written in the forms the schema of the file lists: run `whyshelf schema`. Write it as a quoted text, or as a TOML date or date-time, which whyshelf reads as its text. The schema says only the form of a text: whether an editor's check takes a TOML date there depends on the editor.
- An entry that you may leave out cannot be `null`, as TOML has no `null`.

To make an editor check the file, put this line at the top of `.whyshelf/books.toml`. Replace the version with the one you installed.

```toml
#:schema https://raw.githubusercontent.com/ynishi/whyshelf/v<version>/schemas/declaration.json
```

An editor that reads this line, such as one that uses the Taplo language server, checks the file with the schema. How much of draft 2020-12 of JSON Schema it checks depends on the editor.

What the schema does not say:

- Whether a name is in the grammar of names, and whether a book, a preset or a space that a link names exists. `whyshelf check` tells you.
- Whether the directories of two books overlap.
- Whether each field that the `where` of a cover names is a field of the book that the link points into, and whether its value is of the type of that field.
- Which kind of link a cover table belongs to. The schema takes `where` on a link to artifacts, and `include`, `exclude` or `parts` on a link to a book. whyshelf refuses each of them when it holds something, and reads an empty one as not written.
- A time with a zone name after the offset, such as `2026-12-31T00:00:00+09:00[Asia/Tokyo]`. whyshelf reads it, and the offset decides. The format `date-time` of JSON Schema does not take it, so a validator that checks formats refuses it.

The schema of the declaration:

{{< file-schema "declaration.json" >}}

## A document

A document is a Markdown file whose front matter holds the entries its book declares. The front matter always holds `id` and `key`. This example is a requirement of the book above.

{{< file-example "REQ-1.md" >}}

These rules are easy to get wrong.

- `id` is a UUID version 7, written in lowercase and with hyphens, as `whyshelf new` writes it.
- A link is a list of keys, even when it holds one key.
- An entry that may be left out can also be written as nothing: no value, a blank text or an empty list.
- A document holds no entry that its book does not declare.

The schema of a front matter depends on the declaration, so it is made for your project. Run this in the root of the project:

```sh
whyshelf schema --front-matter | jq '.files.front_matter'
```

The answer holds one schema for each book, under the name of the book. The repository holds the schemas of the sample project, which `whyshelf init --template sample` writes:

{{< file-schema "sample/front-matter.json" >}}

What the schema does not say: the grammar of the keys of a book (`REQ-1` or `req-1`), and whether a key that a link names belongs to a document. `whyshelf check` tells you.

## A record of the ledger

A record is a JSON file in `.whyshelf/ledger/`, named by its identity: `<id>.json`. Only `whyshelf judge` writes a record, and a person does not edit one. The schema marks it read only.

This is a record of the ledger of this repository, as `whyshelf judge` wrote it:

{{< file-example "record.json" >}}

A record is one of several forms. Its `kind` tells them apart, and for a decision its `verb` does.

- A file with a key, a word, a version or a hash scheme that the reader does not know is read as written by a newer whyshelf. Update whyshelf before you read it.
- A file that fits no form and holds nothing unknown is broken.
- A number must be whole: `1.0` is not a version, and is refused.

What the schema does not say: the order of the lines a comparison ignores, the rules that make a decision whole (for example, that an approval expires after it is made), that `ran_by` differs from the actor, the grammar of a name, a key and an actor, and that a number has no decimal point (JSON Schema takes `1.0` as a whole number). The reader checks these.

The schema of a record:

{{< file-schema "record.json" >}}

## The files a script writes, in order

If a script writes files for a project, write them in this order. Each file needs the one before it.

| Order | File | Who writes it | What reads it first |
|---|---|---|---|
| 1 | `.whyshelf/books.toml` | A person, or `whyshelf init` | `whyshelf check` |
| 2 | The documents, one Markdown file each | A person, or `whyshelf new` | `whyshelf check` |
| 3 | `.whyshelf/ledger/<id>.json` | `whyshelf judge`, and no one else | Every command that tells whether an approval holds |

A script never writes a record of the ledger. Run `whyshelf judge` instead: it writes the record, and refuses a decision that breaks a rule the schema cannot say. The steps to bring a project that exists under whyshelf are in `whyshelf guide adopt`, and on the page [Adopt whyshelf in a project that exists](../adopt).
