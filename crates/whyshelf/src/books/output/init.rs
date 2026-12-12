//! The answer of `init`: the declaration and the files and documents written beside
//! it, what to commit, what the version control leaves out, and the commands to run
//! next; and the lines it writes on stderr beside it ([`init_warnings`]).

use schemars::JsonSchema;
use serde::Serialize;
use whyshelf_core::app::shelf::Initialized;

use super::NextRoot;
use super::check::{IgnoredOut, ignored_out};

/// The answer of `init`: what was written, and what to run next.
#[derive(Debug, Serialize, JsonSchema)]
pub struct InitOut {
    /// The file of the declaration, relative to the project root.
    pub declaration: String,
    /// The other files written beside it, relative to the project root, in the
    /// order they were written: what the documents name as artifacts (the table of
    /// the template `experiment`); none for the other templates.
    pub files: Vec<String>,
    /// The documents made beside it, in the order they were written; none for
    /// the template `minimal`.
    pub documents: Vec<InitDocOut>,
    /// The files init wrote, to be committed: the declaration, the other files and
    /// the documents, relative to the project root, in the order they were written,
    /// each once.
    pub commit: Vec<String>,
    /// The ledger's directory, relative to the project root: the records `judge`
    /// writes go there, and each is to be committed.
    pub ledger: String,
    /// What the version control leaves out of a clone, as `check` answers it, asked
    /// before anything was written; each entry is also written on stderr, after
    /// `warning: `. It changes no exit.
    pub ignored: IgnoredOut,
    /// The commands to run next, in order: `check`, `map`, the approval of the
    /// documents it made (or a first document of its book), and last `guide project`,
    /// the section a project puts in its own guide; each as typed and carrying the
    /// run's `--root`, as the `next` of an origin of `stale` says of its commands.
    /// When that root is no UTF-8 text, a line on stderr says that none is given.
    pub next: Vec<String>,
}

/// A document `init` made.
#[derive(Debug, Serialize, JsonSchema)]
pub struct InitDocOut {
    /// Its key (`book:KEY`).
    pub key: String,
    /// Its file, relative to the project root.
    pub path: String,
}

/// The answer of `init`. `book` is the book `next` makes a first document of, when
/// `init` made none; `root` the `--root` it ran with, which every command of `next`
/// carries.
pub fn initialized(done: &Initialized, book: Option<&str>, root: NextRoot<'_>) -> InitOut {
    // A book's directory may hold documents of the person's own: `next` names the
    // documents `init` made that no other of them stands on.
    let heads: Vec<String> = if done.docs.is_empty() {
        Vec::new()
    } else {
        done.heads.iter().map(|k| k.form.to_string()).collect()
    };
    let next = super::next::after_init(book, &heads, root);
    InitOut {
        declaration: done.declaration.to_string(),
        files: done.files.iter().map(ToString::to_string).collect(),
        documents: done
            .docs
            .iter()
            .map(|d| InitDocOut {
                key: d.key.to_string(),
                path: d.file.to_string(),
            })
            .collect(),
        commit: done.commit.iter().map(ToString::to_string).collect(),
        ledger: done.ledger.to_string(),
        ignored: ignored_out(&done.sharing),
        next,
    }
}

/// The lines `init` writes on stderr: one per part the version control leaves out, in
/// the order of `ignored.faults`, each `warning: <detail>`. They change no exit: the
/// files are written, and the rule or the link is for the person to mend.
pub fn init_warnings(done: &Initialized) -> Vec<String> {
    done.sharing
        .unshared()
        .iter()
        .map(|unshared| format!("warning: {unshared}"))
        .collect()
}
