//! What the tests of the workspace share: its root ([`workspace`]), where its packages
//! are ([`package`], [`packages`]), reading a file a test needs ([`read`], which fails
//! naming the path, a missing file included), writing a file ([`write()`]), the
//! comparison of a generated text with its file ([`bless`]), the commands a help
//! of the command line lists ([`help`]), and the golden rows a release shipped, held to
//! their record and to the base's ([`shipped`]), which it reads from a revision by
//! starting `git`, and the title and the body of a release pull request, held to the
//! version of the crates ([`release_pull`]).
#![warn(missing_docs)]

use std::path::{Path, PathBuf};

pub mod bless;
pub mod help;
pub mod release_pull;
pub mod shipped;

/// The root of the workspace: two directories above every crate's. Lexical: no file is
/// read.
#[track_caller]
pub fn workspace() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    match manifest.parent().and_then(Path::parent) {
        Some(root) => root.to_path_buf(),
        None => fail(format!(
            "{}: the crate is not two directories below the workspace",
            manifest.display()
        )),
    }
}

/// The directory of the workspace's package `name`. The layout is the root manifest's
/// `members`, which puts every package at `crates/<name>`; `crates` is written here and
/// nowhere else. The directory's `Cargo.toml` is read and its table `[package]` must
/// name `name` (not any `name =` line: a `[[bin]]` or a `[[test]]` has one too), so a
/// package whose name differs from its directory is caught; panics naming the path when
/// it is so, when there is no such manifest, or when it is not TOML.
#[track_caller]
pub fn package(name: &str) -> PathBuf {
    let dir = crates().join(name);
    let manifest = dir.join("Cargo.toml");
    match package_name(&read(&manifest)) {
        Ok(Some(found)) if found == name => dir,
        Ok(Some(found)) => fail(format!(
            "{}: the package is named {found}, not {name}",
            manifest.display()
        )),
        Ok(None) => fail(format!(
            "{}: the manifest names no package",
            manifest.display()
        )),
        Err(error) => fail(format!("{}: {error}", manifest.display())),
    }
}

/// The directory of every package of the workspace, sorted: each directory of `crates`
/// with a `Cargo.toml` (see [`package`] for the layout).
#[track_caller]
pub fn packages() -> Vec<PathBuf> {
    let crates = crates();
    // arch-lint: allow(no-sync-io) reason="a crate that supports tests reads and writes the files of the workspace, with no async runtime"
    let entries = match std::fs::read_dir(&crates) {
        Ok(entries) => entries,
        Err(error) => fail(format!("{}: {error}", crates.display())),
    };
    let mut found = Vec::new();
    for entry in entries {
        let dir = match entry {
            Ok(entry) => entry.path(),
            Err(error) => fail(format!("{}: {error}", crates.display())),
        };
        // arch-lint: allow(no-sync-io) reason="a crate that supports tests reads and writes the files of the workspace, with no async runtime"
        if dir.join("Cargo.toml").is_file() {
            found.push(dir);
        }
    }
    found.sort();
    found
}

/// The directory the packages of the workspace are in.
#[track_caller]
fn crates() -> PathBuf {
    workspace().join("crates")
}

/// The name in the table `[package]` of a manifest's text, if it has one; the error
/// when the text is not TOML.
fn package_name(manifest: &str) -> Result<Option<String>, toml::de::Error> {
    let table: toml::Table = manifest.parse()?;
    Ok(table
        .get("package")
        .and_then(toml::Value::as_table)
        .and_then(|package| package.get("name"))
        .and_then(toml::Value::as_str)
        .map(str::to_owned))
}

/// The text of a file a test needs; panics naming the path on any error, a missing file
/// included.
#[track_caller]
pub fn read(path: &Path) -> String {
    // arch-lint: allow(no-sync-io) reason="a crate that supports tests reads and writes the files of the workspace, with no async runtime"
    match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => fail(format!("{}: {error}", path.display())),
    }
}

/// Writes a file, making its parent directories; panics naming the path on any error.
#[track_caller]
pub fn write(path: &Path, text: &str) {
    if let Some(dir) = path.parent() {
        // arch-lint: allow(no-sync-io) reason="a crate that supports tests reads and writes the files of the workspace, with no async runtime"
        if let Err(error) = std::fs::create_dir_all(dir) {
            fail(format!("{}: {error}", dir.display()));
        }
    }
    // arch-lint: allow(no-sync-io) reason="a crate that supports tests reads and writes the files of the workspace, with no async runtime"
    if let Err(error) = std::fs::write(path, text) {
        fail(format!("{}: {error}", path.display()));
    }
}

/// The one panic of the crate: a test that cannot go on says why.
#[track_caller]
fn fail(message: String) -> ! {
    panic!("{message}")
}

#[cfg(test)]
mod tests {
    use super::{package, package_name, packages};

    #[test]
    fn a_package_is_found_by_its_name() {
        let dir = package("whyshelf");
        assert!(dir.ends_with("crates/whyshelf"));
        assert!(dir.join("Cargo.toml").is_file());
    }

    #[test]
    fn every_package_of_the_workspace_is_listed() {
        let names: Vec<String> = packages()
            .iter()
            .filter_map(|dir| dir.file_name()?.to_str().map(str::to_owned))
            .collect();
        for expected in [
            "whyshelf",
            "whyshelf-core",
            "whyshelf-infra",
            "whyshelf-test-support",
        ] {
            assert!(names.iter().any(|name| name == expected), "{expected}");
        }
        let mut sorted = packages();
        sorted.sort();
        assert_eq!(packages(), sorted);
    }

    #[test]
    #[should_panic(expected = "no-such-package")]
    fn a_name_with_no_package_panics() {
        package("no-such-package");
    }

    #[test]
    fn a_bin_of_a_name_is_not_the_package_of_that_name() {
        let manifest = "[package]\nname = \"y\"\n\n[[bin]]\nname = \"x\"\npath = \"src/main.rs\"\n";
        assert_eq!(package_name(manifest).unwrap().as_deref(), Some("y"));
        let only_a_bin = "[[bin]]\nname = \"x\"\npath = \"src/main.rs\"\n";
        assert_eq!(package_name(only_a_bin).unwrap(), None);
    }
}
