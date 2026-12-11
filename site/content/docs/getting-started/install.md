---
title: Install
weight: 1
---

This page shows how to install the `whyshelf` command and check that it runs.

You need Rust and Cargo for either install method.

## Install from crates.io

Run:

```sh
cargo install whyshelf
```

This installs one command, `whyshelf`.

If you installed the command from an earlier crate, `whyshelf-cli`, remove that install first. Cargo does not replace a command that another crate installed.

```sh
cargo uninstall whyshelf-cli
```

## Install from source

Clone the [whyshelf repository](https://github.com/ynishi/whyshelf) from GitHub, then run this in the repository root:

```sh
cargo install --path crates/whyshelf
```

## Check the install

Run:

```sh
whyshelf --version
```

The command prints its version number. If your shell cannot find `whyshelf`, add Cargo's `bin` directory to your `PATH`.

## Next step

Follow the [quickstart](../quickstart) to run whyshelf on a sample project.
