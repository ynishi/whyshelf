//! What the end-to-end tests of the command line share: a small project of files,
//! the binary run on it, its answer read as JSON, and the commands its help lists,
//! with how each is run so that it writes nothing ([`RUNS`]).
//!
//! Each project is made under the system's temporary directory with the standard
//! library only, and removed when the test ends. [`Project`] is the one way the tests
//! make a project, write a file into it, make it a Git repository and run the binary
//! on it; a test keeps only what it does differently on purpose (the text it writes,
//! the arguments or the environment it gives). [`doc`] is the one place the text of a
//! document whose identity is made from its book and number and whose key is
//! `<prefix>-<n>` is written; a document whose identity or key is made another way
//! (those of `reach.rs`, `units.rs` and `contrast.rs`) keeps its own text.
//!
//! The binary runs with the person's Git settings shut out ([`apart_from_git`]): no
//! system file, a global file of the test's whose excludes file is empty, a home
//! beside the project, no repository looked for above the temporary directory, and
//! no `GIT_*` variable of the caller. So what Git leaves out of a project is what the
//! test wrote, on every machine and inside a hook.

// Each test file includes this module and uses only some of it.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) use whyshelf::infra::shelf::system::{ACTOR_VAR, RAN_BY_VAR};
use whyshelf_test_support::help::{self, HelpGroup};

pub(crate) const BOOKS: &str = r#"[[book]]
name = "note"
dir = "notes"
key = { prefix = "N" }
[[book.field]]
name = "title"
type = "text"
required = true
"#;

pub(crate) const NOTE: &str = "---\nid: \"01a1c4f0-0000-7000-8000-000000000001\"\nkey: \"N-1\"\ntitle: \"A note\"\n---\nThe body.\n";

/// A project directory that is removed when it goes out of scope.
pub(crate) struct Project(pub(crate) PathBuf);

/// How many projects this process has made: with the name the test gives, it keeps
/// two tests that run at once (in the same tick of a coarse clock) out of one
/// directory.
static MADE: AtomicUsize = AtomicUsize::new(0);

impl Project {
    pub(crate) fn new(name: &str) -> Self {
        Self::with(name, BOOKS, NOTE)
    }

    /// An empty directory, with no declaration and no document.
    pub(crate) fn empty(name: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("a clock after 1970")
            .as_nanos();
        let count = MADE.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "whyshelf-{name}-{}-{count}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    /// A project with this declaration of books and this text as `notes/N-1.md`.
    pub(crate) fn with(name: &str, books: &str, note: &str) -> Self {
        let project = Self::empty(name);
        project.write(".whyshelf/books.toml", books);
        project.write("notes/N-1.md", note);
        project
    }

    /// The file `path` of the project (relative, `/`-separated) holding `bytes`, its
    /// parent directories made; its path.
    pub(crate) fn write(&self, path: &str, bytes: impl AsRef<[u8]>) -> PathBuf {
        let file = self.0.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, bytes).unwrap();
        file
    }

    /// The project made a Git repository (`git init -q`), Git kept apart
    /// ([`apart_from_git`]), with this `user.name` of its own when given.
    pub(crate) fn repository(&self, user_name: Option<&str>) {
        let git = |args: &[&str]| {
            let status = apart_from_git(&mut Command::new("git"), &self.0)
                .arg("-C")
                .arg(&self.0)
                .args(args)
                .status()
                .expect("git runs");
            assert!(status.success(), "git {args:?}");
        };
        git(&["init", "-q"]);
        if let Some(user_name) = user_name {
            git(&["config", "user.name", user_name]);
        }
    }

    /// The binary on the project, Git kept apart ([`apart_from_git`]) and `--root`
    /// given; it declares no name of who acts or who ran it, and none of the caller's
    /// passes through ([`declare`]): what [`Project::run`], [`Project::run_with_stdin`]
    /// and [`Project::spawn`] build on, and what a test that declares names, sets its
    /// standard output or more of its environment starts from.
    pub(crate) fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_whyshelf"));
        declare(apart_from_git(&mut command, &self.0), None, None)
            .arg("--root")
            .arg(&self.0);
        command
    }

    /// The binary run on the project as `tester` ([`declare_tester`]), its Git kept
    /// apart ([`apart_from_git`]).
    pub(crate) fn run(&self, args: &[&str]) -> Output {
        declare_tester(&mut self.command())
            .args(args)
            .output()
            .expect("the binary runs")
    }

    /// Run the binary as [`Project::run`] runs it, with `input` on its standard input.
    pub(crate) fn run_with_stdin(&self, args: &[&str], input: &str) -> Output {
        use std::io::Write;

        let mut child = declare_tester(&mut self.command())
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the binary starts");
        child
            .stdin
            .take()
            .expect("a pipe to the standard input")
            .write_all(input.as_bytes())
            .expect("the input is written");
        child.wait_with_output().expect("the run ends")
    }

    /// Start the binary as [`Project::run`] runs it, without waiting: the process
    /// runs beside the ones started after it until `wait_with_output` is called.
    pub(crate) fn spawn(&self, args: &[&str]) -> Child {
        declare_tester(&mut self.command())
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the binary starts")
    }

    /// Every file under the project with its bytes, and every directory (with none),
    /// so that a directory made empty counts too.
    pub(crate) fn files(&self) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
        fn walk(dir: &Path, out: &mut BTreeMap<PathBuf, Option<Vec<u8>>>) {
            for entry in fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                // A directory is what can be listed (the workspace's arch-lint refuses
                // `is_dir`, a blocking call, in every file).
                if fs::read_dir(&path).is_ok() {
                    out.insert(path.clone(), None);
                    walk(&path, out);
                } else {
                    out.insert(path.clone(), Some(fs::read(&path).unwrap()));
                }
            }
        }
        let mut out = BTreeMap::new();
        walk(&self.0, &mut out);
        out
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
        let _ = fs::remove_dir_all(git_home(&self.0));
    }
}

/// The home of the Git a test runs on `project`: a directory beside it (not in it, so
/// that it is no file of the project), removed with it.
pub(crate) fn git_home(project: &Path) -> PathBuf {
    let mut name = project.file_name().unwrap_or_default().to_os_string();
    name.push("-home");
    project.with_file_name(name)
}

/// `command` with the person's Git settings shut out, for a run on `project`: no
/// `GIT_*` variable of the caller, no system file, a global file whose excludes file
/// is an empty one, the home and the configuration directory beside the project
/// ([`git_home`], made when first needed), and no repository looked for at or above
/// the temporary directory. The binary and the Git a test runs on the project's
/// files read the same rules with it.
pub(crate) fn apart_from_git<'a>(command: &'a mut Command, project: &Path) -> &'a mut Command {
    let home = git_home(project);
    let global = home.join("gitconfig");
    let excludes = home.join("no-ignore");
    if fs::metadata(&global).is_err() {
        fs::create_dir_all(home.join("xdg")).unwrap();
        fs::write(&excludes, "").unwrap();
        let path = excludes.display().to_string().replace('\\', "/");
        fs::write(&global, format!("[core]\n\texcludesFile = {path}\n")).unwrap();
    }
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            command.env_remove(&name);
        }
    }
    command
        .env("GIT_CEILING_DIRECTORIES", std::env::temp_dir())
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", &global)
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", home.join("xdg"))
}

/// `command` declaring to the binary only these names, in the variables the adapters
/// read them from ([`ACTOR_VAR`], [`RAN_BY_VAR`]), and none of the caller's.
pub(crate) fn declare<'a>(
    command: &'a mut Command,
    actor: Option<&str>,
    ran_by: Option<&str>,
) -> &'a mut Command {
    for (var, name) in [(ACTOR_VAR, actor), (RAN_BY_VAR, ran_by)] {
        match name {
            Some(name) => command.env(var, name),
            None => command.env_remove(var),
        };
    }
    command
}

/// `command` run as `tester`, with no one else declared to have run it.
pub(crate) fn declare_tester(command: &mut Command) -> &mut Command {
    declare(command, Some("tester"), None)
}

pub(crate) fn json(output: &Output) -> serde_json::Value {
    serde_json::from_slice(&output.stdout).unwrap_or_else(|e| {
        panic!(
            "not JSON ({e}): {}",
            String::from_utf8_lossy(&output.stdout)
        )
    })
}

pub(crate) fn succeeded(output: &Output) {
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// The lines a run wrote on stderr.
pub(crate) fn stderr_lines(output: &Output) -> Vec<String> {
    String::from_utf8_lossy(&output.stderr)
        .lines()
        .map(str::to_owned)
        .collect()
}

/// Whether the command line refused the arguments of the run, as its parser or the
/// reading of what it matched refuses them: exit 2, the error JSON of a request, and on
/// stderr what clap writes with such a refusal, the usage or, for a value it refuses,
/// which has no usage, the hint to the help. A command that refuses what it was asked
/// writes its error with neither, so its refusal is not this.
pub(crate) fn arguments_refused(output: &Output) -> bool {
    output.status.code() == Some(2)
        && json(output)["error"] == "request"
        && stderr_lines(output)
            .iter()
            .any(|line| line.starts_with("Usage: ") || line.contains("try '--help'"))
}

pub(crate) fn origins_of(project: &Project) -> serde_json::Value {
    json(&project.run(&["stale"]))["origins"].clone()
}

/// A project of notes `N-1` .. that stand on one another (`on`) and on files.
pub(crate) fn linked_books() -> String {
    format!(
        "{BOOKS}[[book.link]]\nname = \"on\"\ntarget = \"note\"\nmeans = \"depends\"\n\
         [[book.link]]\nname = \"files\"\ntarget = \"artifact\"\nspace = \"file\"\nmeans = \"depends\"\n"
    )
}

/// The document `<prefix>-<n>` in the one form of the end-to-end tests: its identity
/// told apart by `book` and `n`, this title, these lines of entries and this body.
pub(crate) fn doc(
    prefix: &str,
    book: u32,
    n: u32,
    title: &str,
    entries: &str,
    body: &str,
) -> String {
    format!(
        "---\nid: \"01a1c4f0-0000-7000-8000-0000000{book:03}{n:02}\"\nkey: \"{prefix}-{n}\"\ntitle: \"{title}\"\n{entries}---\n{body}\n"
    )
}

/// The note `N-<n>` with these entries: [`doc`] of the book 0, titled `Note <n>`.
pub(crate) fn note(n: u32, entries: &str) -> String {
    doc("N", 0, n, &format!("Note {n}"), entries, "The body.")
}

/// The groups of the help the binary prints for `args` (`--help`, `judge --help`),
/// as `whyshelf_test_support::help::groups` reads them, clap's own command left out.
pub(crate) fn help_groups(project: &Project, args: &[&str]) -> Vec<HelpGroup> {
    let output = project.run(args);
    succeeded(&output);
    help::groups(&String::from_utf8_lossy(&output.stdout))
        .into_iter()
        .map(|group| HelpGroup {
            heading: group.heading,
            commands: group
                .commands
                .into_iter()
                .filter(|name| !help::added_by_clap(name))
                .collect(),
        })
        .collect()
}

/// How a command of the help is run on the small project, where it is not run bare.
#[derive(Debug)]
pub(crate) enum Run {
    /// It writes the project's files whenever it does what it is asked, and no argument
    /// makes it only read: never run as a read.
    Writes { why: &'static str },
    /// It writes the project's files, but not in these runs, which it is run with.
    WritesUnless {
        runs: &'static [&'static [&'static str]],
        why: &'static str,
    },
    /// It is not run on the small project.
    Skipped { why: &'static str },
    /// It reads, and is run with these arguments.
    ReadsWith {
        runs: &'static [&'static [&'static str]],
        why: &'static str,
    },
}

/// A command of the help that is not run bare, and how it is run instead.
pub(crate) struct Row {
    /// The command, as the help names it.
    pub(crate) command: &'static str,
    /// How it is run.
    pub(crate) run: Run,
}

/// The commands of the help that are not run bare on [`NOTE`], each with how it is run
/// instead and why: every other command of the help is run with no argument.
pub(crate) const RUNS: &[Row] = &[
    Row {
        command: "init",
        run: Run::Writes {
            why: "writes the declaration and the documents of a template",
        },
    },
    Row {
        command: "new",
        run: Run::Writes {
            why: "writes new documents",
        },
    },
    Row {
        command: "rekey",
        run: Run::WritesUnless {
            runs: &[&["N-1", "--dry-run"]],
            why: "writes the file of the document it gives a new key, and the files that link \
                  to it, unless --dry-run, which plans and checks the same and writes nothing",
        },
    },
    Row {
        command: "fmt",
        run: Run::WritesUnless {
            runs: &[&["--check"]],
            why: "writes the files of documents unless --check",
        },
    },
    Row {
        command: "judge",
        run: Run::WritesUnless {
            runs: &[&["reinterpret", "--dry-run"]],
            why: "writes the ledger, and reinterpret --dry-run makes its records and writes none",
        },
    },
    Row {
        command: "impact",
        run: Run::Skipped {
            why: "reads two revisions of the project",
        },
    },
    Row {
        command: "contrast",
        run: Run::Skipped {
            why: "reads two revisions of the project",
        },
    },
    Row {
        command: "get",
        run: Run::ReadsWith {
            runs: &[&["N-1"], &["N-1", "--approved"]],
            why: "takes a document",
        },
    },
    Row {
        command: "trace",
        run: Run::ReadsWith {
            runs: &[&["N-1"]],
            why: "takes a document",
        },
    },
    Row {
        command: "reach",
        run: Run::ReadsWith {
            runs: &[&["N-1"]],
            why: "takes one document or more",
        },
    },
    Row {
        command: "related",
        run: Run::ReadsWith {
            runs: &[&["N-1"], &["--draft", "-", "--artifact", "src.txt"]],
            why: "takes a document or a draft (the run's standard input is closed: a draft of \
                  no word, about a file)",
        },
    },
    Row {
        command: "diff",
        run: Run::ReadsWith {
            runs: &[&["N-1"]],
            why: "takes a document",
        },
    },
    Row {
        command: "stale",
        run: Run::ReadsWith {
            runs: &[&[], &["--exit-code"]],
            why: "--exit-code changes its exit",
        },
    },
    Row {
        command: "units",
        run: Run::ReadsWith {
            runs: &[&["--pending"]],
            why: "with --pending it reads the pending documents too",
        },
    },
    Row {
        command: "schema",
        run: Run::ReadsWith {
            runs: &[&[], &["--front-matter"]],
            why: "--front-matter reads the declaration",
        },
    },
];

/// The runs of `command` that write nothing, each its words in order: the command bare
/// when [`RUNS`] has no row for it, the runs of its row for [`Run::ReadsWith`] and
/// [`Run::WritesUnless`], none for [`Run::Writes`] and [`Run::Skipped`].
pub(crate) fn runs_of(command: &str) -> Vec<Vec<String>> {
    let with = |runs: &[&[&str]]| -> Vec<Vec<String>> {
        runs.iter()
            .map(|run| {
                std::iter::once(command)
                    .chain(run.iter().copied())
                    .map(str::to_owned)
                    .collect()
            })
            .collect()
    };
    match RUNS.iter().find(|row| row.command == command) {
        None => vec![vec![command.to_owned()]],
        Some(Row {
            run: Run::ReadsWith { runs, .. } | Run::WritesUnless { runs, .. },
            ..
        }) => with(runs),
        Some(Row {
            run: Run::Writes { .. } | Run::Skipped { .. },
            ..
        }) => Vec::new(),
    }
}

/// Every run that writes nothing, each its words in order, of every command the help
/// lists, in the order it lists them.
pub(crate) fn reads(project: &Project) -> Vec<Vec<String>> {
    help_groups(project, &["--help"])
        .iter()
        .flat_map(|group| &group.commands)
        .flat_map(|command| runs_of(command))
        .collect()
}

/// An RFC 3339 time in UTC, `seconds` from now, no later than that (the seconds
/// of now are whole).
pub(crate) fn in_seconds(seconds: u64) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
        + seconds;
    let (days, day_secs) = (now / 86_400, now % 86_400);
    // The civil date of a day count (Howard Hinnant's days-to-civil).
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        day_secs / 3_600,
        day_secs % 3_600 / 60,
        day_secs % 60
    )
}

/// The source of the crate `demo` at the root `root` that hand-written docs at `docs`
/// are of: its manifest, its root file `src/lib.rs` of text `lib` (with no character
/// HTML escapes), and its page of the source in the docs, as rustdoc lays one out, so
/// that the docs are of the sources as they are. The one place the end-to-end tests
/// that write docs by hand write it.
pub(crate) fn demo_sources(root: &Path, docs: &Path, lib: &str) {
    fs::write(root.join("Cargo.toml"), "[package]\nname = \"demo\"\n").unwrap();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/lib.rs"), lib).unwrap();
    let page = docs.join("src/demo/lib.rs.html");
    fs::create_dir_all(page.parent().unwrap()).unwrap();
    fs::write(
        page,
        format!(
            "<html><head><meta name=\"generator\" content=\"rustdoc\"></head><body><pre class=\"rust\"><code>{lib}</code></pre></body></html>"
        ),
    )
    .unwrap();
}
