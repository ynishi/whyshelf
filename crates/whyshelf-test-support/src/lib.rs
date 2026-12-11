//! What the tests of the workspace share: its root ([`workspace`]), reading a file a
//! test needs ([`read`], which fails naming the path, a missing file included),
//! writing a file ([`write()`]), and the comparison of a generated text with its file
//! ([`bless`]).
#![warn(missing_docs)]

use std::path::{Path, PathBuf};

pub mod bless;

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
