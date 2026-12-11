//! A generated text compared with what its file holds, whole or between markers, and
//! written only when [`BLESS`] asks. In [`compare_or_bless`], a missing file is held as
//! missing: a whole-file target compares it as the empty text, and a target between
//! markers fails naming the path.

use std::fmt;
use std::io::ErrorKind;
use std::ops::Range;
use std::path::{Path, PathBuf};

// The name of the variable and the value that asks are written once, here. Everything
// else in the crate, and the docs, are made from them.
macro_rules! bless_var {
    () => {
        "WHYSHELF_BLESS_DOC_LISTS"
    };
}
macro_rules! bless_on {
    () => {
        "1"
    };
}
macro_rules! ask {
    () => {
        concat!(bless_var!(), "=", bless_on!())
    };
}

#[doc = concat!("The variable that makes [`compare_or_bless`] write the generated files instead of comparing them, when set as `", ask!(), "`.")]
pub const BLESS: &str = bless_var!();

#[doc = concat!("The assignment that asks for writing: `", ask!(), "`.")]
pub const ASK: &str = ask!();

/// The line a failure ends with.
const RERUN: &str = concat!("rerun with ", ask!(), " to write them");

/// Where in its file a generated text goes.
pub enum Place {
    /// The whole file.
    Whole,
    /// Between two markers: what is after the first `open` and before the first `close`
    /// after it.
    Between {
        /// The marker before the text.
        open: &'static str,
        /// The marker after the text.
        close: &'static str,
    },
}

/// A generated text and its place.
pub struct Target {
    /// The file.
    pub path: PathBuf,
    /// Where in the file the text goes.
    pub place: Place,
    /// The text the file should hold there.
    pub rendered: String,
}

/// Compares the targets with their files, and writes them when [`BLESS`] asks; panics
/// with what failed and the line to rerun. Give every target of a file in one call
/// within a test binary, whose tests run in parallel: two calls on one file there would
/// race when writing. The binaries of `cargo test` run one after another, and each call
/// reads the file when it runs and replaces only its own targets, so one call per file
/// in each of two binaries holds.
#[track_caller]
pub fn compare_or_bless(targets: &[Target]) {
    match compare_or_bless_with(targets, asked()) {
        Ok(outcome) => {
            for path in &outcome.written {
                eprintln!("wrote {}", path.display());
            }
        }
        // Only a difference is mended by writing: the other failures say what is wrong.
        Err(failure @ Failure::Differ(_)) => crate::fail(format!("{failure}\n{RERUN}")),
        Err(failure) => crate::fail(failure.to_string()),
    }
}

/// Whether a call compares or writes.
enum Act {
    /// Compare, and fail on a difference.
    Compare,
    /// Write the generated texts where they differ.
    Write,
}

/// What a file holds now.
enum Held {
    /// There is no such file.
    Missing,
    /// Its text.
    Text(String),
}

/// What a call did.
struct Outcome {
    /// The files written, each once.
    written: Vec<PathBuf>,
}

/// One line-diff block of one differing target.
struct Block {
    path: PathBuf,
    diff: String,
}

/// Each way a call fails.
enum Failure {
    /// The held parts differ from the generated ones, one block per target.
    Differ(Vec<Block>),
    /// The file is missing, and a target between markers needs it.
    Missing(PathBuf),
    /// A marker is not in the file (the close marker: not after the open one).
    NoMarker { path: PathBuf, marker: &'static str },
    /// The file exists and cannot be read; `error` is the text of the I/O error.
    Unreadable { path: PathBuf, error: String },
    /// The file, or a directory above it, cannot be written; `error` is the text of the
    /// I/O error.
    Unwritable { path: PathBuf, error: String },
    /// A whole-file target shares its file with another target.
    WholeNotAlone(PathBuf),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Differ(blocks) => {
                for (n, block) in blocks.iter().enumerate() {
                    if n > 0 {
                        writeln!(f)?;
                    }
                    let name = block.path.display();
                    write!(f, "--- {name}: held\n+++ {name}: generated\n{}", block.diff)?;
                }
                Ok(())
            }
            Self::Missing(path) => write!(f, "{}: missing", path.display()),
            Self::NoMarker { path, marker } => {
                write!(f, "{}: no marker `{marker}`", path.display())
            }
            Self::Unreadable { path, error } => {
                write!(f, "{}: cannot be read: {error}", path.display())
            }
            Self::Unwritable { path, error } => {
                write!(f, "{}: cannot be written: {error}", path.display())
            }
            Self::WholeNotAlone(path) => write!(
                f,
                "{}: a whole-file target is not the only target of its file",
                path.display()
            ),
        }
    }
}

/// `Act::Write` when the variable is set to the value that asks, and `Act::Compare`
/// otherwise. The only read of the environment.
fn asked() -> Act {
    match std::env::var(BLESS) {
        Ok(value) if value == bless_on!() => Act::Write,
        _ => Act::Compare,
    }
}

/// What a call comes to: the targets of each file applied in order to one text, read
/// once and written at most once, and the files written; or the way it fails. Never
/// reads the environment.
fn compare_or_bless_with(targets: &[Target], act: Act) -> Result<Outcome, Failure> {
    // The targets of each file, the files in the order of their first target.
    let mut files: Vec<(&Path, Vec<&Target>)> = Vec::new();
    for target in targets {
        match files
            .iter()
            .position(|(path, _)| *path == target.path.as_path())
        {
            Some(at) => files[at].1.push(target),
            None => files.push((target.path.as_path(), vec![target])),
        }
    }
    let mut blocks = Vec::new();
    let mut written = Vec::new();
    for (path, group) in files {
        if group.len() > 1
            && group
                .iter()
                .any(|target| matches!(target.place, Place::Whole))
        {
            return Err(Failure::WholeNotAlone(path.to_path_buf()));
        }
        let now = held(path)?;
        let mut text = match &now {
            Held::Text(text) => text.clone(),
            Held::Missing => String::new(),
        };
        let mut differing = Vec::new();
        for target in group {
            let range = match target.place {
                Place::Whole => 0..text.len(),
                Place::Between { open, close } => {
                    if matches!(now, Held::Missing) {
                        return Err(Failure::Missing(path.to_path_buf()));
                    }
                    between(&text, path, open, close)?
                }
            };
            let part = &text[range.clone()];
            if part == target.rendered {
                continue;
            }
            differing.push(Block {
                path: path.to_path_buf(),
                diff: diff(part, &target.rendered),
            });
            text.replace_range(range, &target.rendered);
        }
        if differing.is_empty() {
            continue;
        }
        match act {
            Act::Compare => blocks.extend(differing),
            Act::Write => {
                put(path, &text)?;
                written.push(path.to_path_buf());
            }
        }
    }
    if blocks.is_empty() {
        Ok(Outcome { written })
    } else {
        Err(Failure::Differ(blocks))
    }
}

#[cfg(test)]
mod tests;

/// What `path` holds: its text, or that it is missing; any other error is a failure.
fn held(path: &Path) -> Result<Held, Failure> {
    // arch-lint: allow(no-sync-io) reason="a crate that supports tests reads and writes the files of the workspace, with no async runtime"
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Held::Text(text)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Held::Missing),
        Err(error) => Err(Failure::Unreadable {
            path: path.to_path_buf(),
            error: error.to_string(),
        }),
    }
}

/// Writes `text` to `path`, making its parent directories; any error is a failure, not
/// a panic.
fn put(path: &Path, text: &str) -> Result<(), Failure> {
    if let Some(dir) = path.parent() {
        // arch-lint: allow(no-sync-io) reason="a crate that supports tests reads and writes the files of the workspace, with no async runtime"
        if let Err(error) = std::fs::create_dir_all(dir) {
            return Err(Failure::Unwritable {
                path: dir.to_path_buf(),
                error: error.to_string(),
            });
        }
    }
    // arch-lint: allow(no-sync-io) reason="a crate that supports tests reads and writes the files of the workspace, with no async runtime"
    if let Err(error) = std::fs::write(path, text) {
        return Err(Failure::Unwritable {
            path: path.to_path_buf(),
            error: error.to_string(),
        });
    }
    Ok(())
}

/// The byte range of a text between a pair of markers.
fn between(
    text: &str,
    path: &Path,
    open: &'static str,
    close: &'static str,
) -> Result<Range<usize>, Failure> {
    let Some(at) = text.find(open) else {
        return Err(Failure::NoMarker {
            path: path.to_path_buf(),
            marker: open,
        });
    };
    let from = at + open.len();
    let Some(end) = text[from..].find(close) else {
        return Err(Failure::NoMarker {
            path: path.to_path_buf(),
            marker: close,
        });
    };
    Ok(from..from + end)
}

/// A line diff of `held` against `rendered`: `-` for what only the held text has, `+`
/// for what only the generated text has, and a space for the lines they share around
/// them.
fn diff(held: &str, rendered: &str) -> String {
    let a: Vec<&str> = held.lines().collect();
    let b: Vec<&str> = rendered.lines().collect();
    // The longest common subsequence of the lines, by the table of its lengths.
    let mut longest = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            longest[i][j] = if a[i] == b[j] {
                longest[i + 1][j + 1] + 1
            } else {
                longest[i + 1][j].max(longest[i][j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut out = Vec::new();
    while i < a.len() && j < b.len() {
        if a[i] == b[j] {
            out.push(format!(" {}", a[i]));
            i += 1;
            j += 1;
        } else if longest[i + 1][j] >= longest[i][j + 1] {
            out.push(format!("-{}", a[i]));
            i += 1;
        } else {
            out.push(format!("+{}", b[j]));
            j += 1;
        }
    }
    out.extend(a[i..].iter().map(|line| format!("-{line}")));
    out.extend(b[j..].iter().map(|line| format!("+{line}")));
    out.join("\n")
}
