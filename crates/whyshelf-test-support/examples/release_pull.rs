//! The title and the body of a release pull request, held to the version of the crates:
//! the I/O of [`whyshelf_test_support::release_pull`], which holds the rules.
//!
//! ```text
//! release_pull check <PR number>   compare the title and the body of the pull request
//!                                  with the version; exit 1 when they differ
//! release_pull correct             write the title and the body of the pull request of
//!                                  the current branch for the version
//! ```
//!
//! It starts `gh` with a list of arguments, never through a shell. The text of a pull
//! request is printed only quoted, in a line that starts with `release-names:`, so a
//! title cannot make a line a command of the workflow; what `gh` itself prints is passed
//! on as it is. It is an example, not a binary, so that cargo-dist does not ship it.

use std::io::Write;
use std::process::{Command, ExitCode, Stdio};

use whyshelf_test_support::release_pull::{
    Corrected, Pull, Verdict, corrected, crate_version, verdict_of,
};
use whyshelf_test_support::shipped::release_labels;

const FIX: &str = "run `just release-pr-names` on the branch of the pull request";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["check", number] => check(number),
        ["correct"] => correct(),
        _ => Err("usage: release_pull check <PR number> | release_pull correct".to_owned()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("release-names: {message}");
            ExitCode::FAILURE
        }
    }
}

/// The pull request `number` names, or of the current branch when none: as `gh` gives it.
fn read(number: Option<&str>) -> Result<Pull, String> {
    let mut command = Command::new("gh");
    command.args(["pr", "view"]);
    if let Some(number) = number {
        command.arg(number);
    }
    command.args(["--json", "title,body,labels"]);
    let output = command
        .output()
        .map_err(|error| format!("`gh` cannot be started: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "`gh pr view` failed ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let json = String::from_utf8(output.stdout)
        .map_err(|error| format!("the answer of `gh` is not text: {error}"))?;
    Pull::read(&json).map_err(|error| error.to_string())
}

fn check(number: &str) -> Result<(), String> {
    if number.is_empty() || !number.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(format!("{number:?} is no pull request number"));
    }
    let pull = read(Some(number))?;
    let version = crate_version();
    match verdict_of(&pull, &release_labels(), version) {
        Verdict::NotARelease => {
            println!("release-names: not a release pull request, so nothing was compared");
            Ok(())
        }
        Verdict::Matches => {
            println!("release-names: the title and the body name {version}");
            Ok(())
        }
        Verdict::Differs { first, rest } => {
            let all: Vec<_> = std::iter::once(first).chain(rest).collect();
            let mut no_versions = false;
            for mismatch in &all {
                eprintln!("release-names: {mismatch}");
                no_versions |= matches!(
                    mismatch,
                    whyshelf_test_support::release_pull::Mismatch::NoVersions
                );
            }
            if no_versions {
                eprintln!(
                    "release-names: put back a line \"* `crate`: old -> new\" for each crate in the body; the command cannot write one"
                );
            } else {
                eprintln!("release-names: to write both for {version}, {FIX}");
            }
            Err(format!(
                "the title or the body does not name {version} ({} found)",
                all.len()
            ))
        }
    }
}

fn correct() -> Result<(), String> {
    let pull = read(None)?;
    let version = crate_version();
    let labels = release_labels();
    let Corrected { title, body } =
        corrected(&pull, &labels, version).map_err(|refused| refused.to_string())?;
    if verdict_of(&pull, &labels, version) == Verdict::Matches {
        println!("release-names: the title and the body already name {version}");
        return Ok(());
    }
    let mut command = Command::new("gh");
    command
        .args(["pr", "edit", "--title", &title, "--body-file", "-"])
        .stdin(Stdio::piped());
    let mut child = command
        .spawn()
        .map_err(|error| format!("`gh` cannot be started: {error}"))?;
    child
        .stdin
        .take()
        .ok_or_else(|| "`gh` has no standard input".to_owned())?
        .write_all(body.as_bytes())
        .map_err(|error| format!("the body cannot be given to `gh`: {error}"))?;
    let status = child
        .wait()
        .map_err(|error| format!("`gh pr edit` cannot be waited for: {error}"))?;
    if !status.success() {
        return Err(format!("`gh pr edit` failed ({status})"));
    }
    let written = read(None)?;
    if verdict_of(&written, &labels, version) != Verdict::Matches {
        return Err(format!(
            "the pull request does not name {version} after it was written; read it on GitHub"
        ));
    }
    println!("release-names: the title and the body now name {version}");
    Ok(())
}
