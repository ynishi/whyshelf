---
title: Install
weight: 1
---

This page shows how to install the `whyshelf` command and check that it runs.

You need Rust and Cargo for either install method.

## Install from crates.io

Run:

```sh
cargo install whyshelf-cli
```

The crate name is `whyshelf-cli`. It installs one command, `whyshelf`.

## Install from source

Clone the [whyshelf repository](https://github.com/ynishi/whyshelf) from GitHub, then run this in the repository root:

```sh
cargo install --path crates/whyshelf-cli
```

## Check the install

Run:

```sh
whyshelf --version
```

The command prints its version number. If your shell cannot find `whyshelf`, add Cargo's `bin` directory to your `PATH`.

## Next step

Follow the [quickstart](../quickstart) to run whyshelf on a sample project.
