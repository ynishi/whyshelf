//! What the end-to-end tests of the command line share: a small project of files,
//! the binary run on it, its answer read as JSON, and the reading commands.
//!
//! Each project is made under the system's temporary directory with the standard
//! library only, and removed when the test ends.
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
        let dir = &project.0;
        fs::create_dir_all(dir.join(".whyshelf")).unwrap();
        fs::create_dir_all(dir.join("notes")).unwrap();
        fs::write(dir.join(".whyshelf/books.toml"), books).unwrap();
        fs::write(dir.join("notes/N-1.md"), note).unwrap();
        project
    }

    /// The binary run on the project, its Git kept apart ([`apart_from_git`]).
    pub(crate) fn run(&self, args: &[&str]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_whyshelf"));
        apart_from_git(&mut command, &self.0)
            .arg("--root")
            .arg(&self.0)
            .args(args)
            .env("WHYSHELF_ACTOR", "tester")
            .output()
            .expect("the binary runs")
    }

    /// Run the binary as [`Project::run`] runs it, with `input` on its standard input.
    pub(crate) fn run_with_stdin(&self, args: &[&str], input: &str) -> Output {
        use std::io::Write;

        let mut command = Command::new(env!("CARGO_BIN_EXE_whyshelf"));
        let mut child = apart_from_git(&mut command, &self.0)
            .arg("--root")
            .arg(&self.0)
            .args(args)
            .env("WHYSHELF_ACTOR", "tester")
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
        let mut command = Command::new(env!("CARGO_BIN_EXE_whyshelf"));
        apart_from_git(&mut command, &self.0)
            .arg("--root")
            .arg(&self.0)
            .args(args)
            .env("WHYSHELF_ACTOR", "tester")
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

pub(crate) fn note(n: u32, entries: &str) -> String {
    format!(
        "---\nid: \"01a1c4f0-0000-7000-8000-00000000000{n}\"\nkey: \"N-{n}\"\ntitle: \"Note {n}\"\n{entries}---\nThe body.\n"
    )
}

/// The reading commands, each with the arguments it runs with on [`NOTE`].
pub(crate) const READS: [&[&str]; 18] = [
    &["fmt", "--check"],
    &["check"],
    &["map"],
    &["status"],
    &["unlinked"],
    &["stale"],
    &["stale", "--exit-code"],
    &["units", "--pending"],
    &["get", "N-1"],
    &["trace", "N-1"],
    &["reach", "N-1"],
    &["get", "N-1", "--approved"],
    &["diff", "N-1"],
    &["schema"],
    &["schema", "--front-matter"],
    &["stats"],
    &["moves"],
    &["vocabulary"],
];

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
