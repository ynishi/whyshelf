//! The `whyshelf` command: parses the arguments, wires the adapters of
//! `whyshelf-infra` into the use cases of `whyshelf-core`, prints the answer.
//!
//! The command is an adapter and nothing more; what a command means is decided by the
//! use cases ([`whyshelf_core::app::shelf`]). The commands, their output and the exit
//! status are documented in the "Commands" part of the `whyshelf` crate's page.
//!
//! This file and the modules beside it in `src/` are the command's, compiled by the
//! bin only; the library of the same package (`lib.rs`) declares none of them.
//!
//! | module | job |
//! |---|---|
//! | [`args`] | the commands as clap types, the help in their groups, and the parse of the arguments |
//! | [`books`] | the commands: run one, print its JSON, give its exit status |

mod args;
mod books;

use std::process::ExitCode;

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let cli = match args::parse(std::env::args_os()) {
        Ok(cli) => cli,
        Err(error) => return books::refuse_arguments(&error),
    };
    books::run(args::RootAsk::from(cli.root), cli.command).await
}
