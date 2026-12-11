//! `gate` on the binary and one small project: two requirements, a decision serving
//! each on a file of its own, and two notes, one pending; all else approved and
//! committed. A change that edits the file a decision stands on fails the approvals;
//! a commit whose `Whyshelf-Within` trailer names a requirement, and that edits the
//! pending note outside its reach, fails the documents named; a file no approval
//! stands on passes. `--within` wins over the trailers, and is split as a trailer is;
//! a trailer that is no reference, or that names nothing, is a fault of the change,
//! and a flag that names nothing could not be answered (exit 2). With no base, the
//! ledger and the documents named are not asked; a ledger deleted fails the ledger.
//! Each part answers as its own command does. The directories of a change and a root
//! that are no UTF-8 text are told in `again`. `check` answers its faults.
//!
//! Each test writes its own project; the tests that need Git pass without it.

mod common;

#[cfg(unix)]
use std::ffi::OsStr;
use std::fs;
use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;
use std::process::Command;
#[cfg(unix)]
use std::process::Output;

#[cfg(unix)]
use common::git_home;
use common::{BOOKS, NOTE, Project, apart_from_git, json, stderr_lines};
use serde_json::Value;

const DECLARATION: &str = r#"[defaults]
artifact = "file"

[[book]]
name = "requirement"
dir = "requirements"
key = { prefix = "R" }
[[book.field]]
name = "title"
type = "line"
required = true

[[book]]
name = "decision"
dir = "decisions"
key = { prefix = "D" }
[[book.field]]
name = "title"
type = "line"
required = true
[[book.link]]
name = "serves"
target = "requirement"
means = "depends"
[[book.link]]
name = "data"
target = "artifact"
preset = "file"

[[book]]
name = "note"
dir = "notes"
key = { prefix = "N" }
[[book.field]]
name = "title"
type = "line"
required = true
"#;

/// The document `<prefix>-<n>` of the book in `dir`, its identity told apart by
/// `book`, with these lines of entries and this body.
fn write_doc(project: &Path, dir: &str, prefix: &str, book: u8, n: u8, extra: &str, body: &str) {
    let text = format!(
        "---\nid: \"01a1c4f0-0000-7000-8000-0000000{book:03}{n:02}\"\nkey: \"{prefix}-{n}\"\ntitle: \"{prefix} {n}\"\n{extra}---\n{body}\n"
    );
    fs::write(project.join(format!("{dir}/{prefix}-{n}.md")), text).unwrap();
}

fn git_installed() -> bool {
    Command::new("git")
        .arg("--version")
        .output()
        .is_ok_and(|out| out.status.success())
}

/// Git run in the project `dir`, kept apart from the person's settings as the binary
/// is ([`apart_from_git`]); its standard output.
fn git(dir: &Path, args: &[&str]) -> String {
    let mut command = Command::new("git");
    let out = apart_from_git(&mut command, dir)
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(["-c", "init.defaultBranch=main", "-c", "core.autocrlf=false"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

/// Everything in the project, as one commit with this message, and these lines after
/// it (a trailer); its object name.
fn commit(project: &Project, message: &str, trailer: Option<&str>) -> String {
    git(&project.0, &["add", "-A"]);
    match trailer {
        Some(trailer) => git(&project.0, &["commit", "-q", "-m", message, "-m", trailer]),
        None => git(&project.0, &["commit", "-q", "-m", message]),
    };
    git(&project.0, &["rev-parse", "HEAD"])
}

/// The project: `D-1` serves `R-1` on `a.txt`, `D-2` serves `R-2` on `b.txt`, the
/// note `N-1`, all approved, and the note `N-2`, pending; every file in the form. In a
/// Git repository, committed, when `in_git`.
fn project(name: &str, in_git: bool) -> Project {
    let project = Project::empty(name);
    let dir = &project.0;
    for sub in [".whyshelf", "requirements", "decisions", "notes"] {
        fs::create_dir_all(dir.join(sub)).unwrap();
    }
    fs::write(dir.join(".whyshelf/books.toml"), DECLARATION).unwrap();
    fs::write(dir.join("a.txt"), "one\n").unwrap();
    fs::write(dir.join("b.txt"), "two\n").unwrap();
    write_doc(dir, "requirements", "R", 1, 1, "", "The need.");
    write_doc(dir, "requirements", "R", 1, 2, "", "The other need.");
    write_doc(
        dir,
        "decisions",
        "D",
        2,
        1,
        "serves: [\"R-1\"]\ndata: [\"a.txt\"]\n",
        "The rule.",
    );
    write_doc(
        dir,
        "decisions",
        "D",
        2,
        2,
        "serves: [\"R-2\"]\ndata: [\"b.txt\"]\n",
        "The other rule.",
    );
    write_doc(dir, "notes", "N", 3, 1, "", "A note.");
    write_doc(dir, "notes", "N", 3, 2, "", "A pending note.");
    let formed = project.run(&["fmt"]);
    assert_eq!(formed.status.code(), Some(0), "{formed:?}");
    let approved = project.run(&["judge", "approve", "R-1", "R-2", "D-1", "D-2", "N-1"]);
    assert_eq!(approved.status.code(), Some(0), "{approved:?}");
    if in_git {
        git(dir, &["init", "-q"]);
        commit(&project, "the books, approved", None);
    }
    project
}

/// The pending note `N-2` edited, as it is in the form.
fn edit_pending_note(project: &Project) {
    let path = project.0.join("notes/N-2.md");
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains("A pending note."), "{text}");
    fs::write(
        &path,
        text.replace("A pending note.", "A pending note, edited."),
    )
    .unwrap();
}

/// The project's root as a command writes it, checked to be one shell word as it is.
fn root_word(project: &Project) -> String {
    let root = project.0.to_str().unwrap().to_owned();
    assert!(
        root.chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-".contains(c)),
        "a root a shell word keeps as it is: {root}"
    );
    root
}

/// An answer without its `version`.
fn unversioned(mut answer: Value) -> Value {
    answer.as_object_mut().unwrap().remove("version");
    answer
}

fn text_of(answer: &Value) -> &str {
    answer["text"]
        .as_str()
        .unwrap_or_else(|| panic!("a text in {answer}"))
}

#[test]
fn editing_a_file_an_approval_stands_on_fails_the_approvals_with_the_commands_in_words() {
    if !git_installed() {
        return;
    }
    let project = project("gate-file", true);
    let root = root_word(&project);
    fs::write(project.0.join("a.txt"), "one, edited\n").unwrap();
    commit(&project, "edit a.txt", None);
    let output = project.run(&["gate", "--since", "HEAD~1"]);
    let answer = json(&output);
    assert_eq!(output.status.code(), Some(1), "{answer}");
    assert_eq!(answer["outcome"]["outcome"], "fails", "{answer}");
    assert_eq!(answer["passes"], false);
    assert_eq!(answer["parts"]["approvals"]["verdict"], "fails", "{answer}");
    let text = text_of(&answer);
    let origin = &answer["parts"]["approvals"]["answer"]["origins"][0];
    assert_eq!(origin["start"]["name"], "a.txt", "{answer}");
    assert!(text.contains("`a.txt`"), "{text}");
    assert!(text.contains("decision:D-1"), "{text}");
    let next = origin["next"].as_array().unwrap();
    assert!(!next.is_empty(), "{answer}");
    for command in next {
        assert!(
            text.contains(command.as_str().unwrap()),
            "{command}\n{text}"
        );
    }
    assert_eq!(
        answer["again"],
        serde_json::json!({
            "is": "command",
            "command": format!("whyshelf --root={root} gate --since 'HEAD~1'"),
        })
    );
}

#[test]
fn a_trailer_names_the_documents_and_an_edit_outside_their_reach_fails() {
    if !git_installed() {
        return;
    }
    let project = project("gate-declared", true);
    edit_pending_note(&project);
    let sha = commit(
        &project,
        "edit the pending note",
        Some("Whyshelf-Within: R-1"),
    );
    let output = project.run(&["gate", "--since", "HEAD~1"]);
    let answer = json(&output);
    assert_eq!(output.status.code(), Some(1), "{answer}");
    assert_eq!(answer["parts"]["within"]["verdict"], "fails", "{answer}");
    assert_eq!(answer["named"]["by"], "declared", "{answer}");
    assert_eq!(answer["named"]["key"], "Whyshelf-Within");
    assert_eq!(answer["named"]["refs"][0]["ref"], "R-1", "{answer}");
    let commits = answer["named"]["refs"][0]["commits"].as_array().unwrap();
    assert!(commits.iter().any(|c| c == sha.as_str()), "{sha}: {answer}");
    let text = text_of(&answer);
    assert!(
        text.contains("### Reached outside the documents named"),
        "{text}"
    );
    assert!(text.contains("note:N-2"), "{text}");
    assert!(text.contains(&format!("(of `{}`)", &sha[..7])), "{text}");
}

#[test]
fn a_file_no_approval_stands_on_passes() {
    if !git_installed() {
        return;
    }
    let project = project("gate-passes", true);
    fs::write(project.0.join("c.txt"), "three\n").unwrap();
    commit(&project, "add c.txt", None);
    let output = project.run(&["gate", "--since", "HEAD~1"]);
    let answer = json(&output);
    assert_eq!(output.status.code(), Some(0), "{answer}");
    assert_eq!(answer["outcome"], serde_json::json!({"outcome": "passes"}));
    assert_eq!(answer["passes"], true);
    let text = text_of(&answer);
    assert!(text.starts_with("## whyshelf gate: passes\n"), "{text}");
    assert!(
        text.contains("| within | not asked: no document named |"),
        "{text}"
    );
}

#[test]
fn the_flag_wins_over_the_trailers() {
    if !git_installed() {
        return;
    }
    let project = project("gate-flag", true);
    edit_pending_note(&project);
    commit(
        &project,
        "edit the pending note",
        Some("Whyshelf-Within: R-1"),
    );
    let output = project.run(&["gate", "--since", "HEAD~1", "--within", "R-2"]);
    let answer = json(&output);
    assert_eq!(
        answer["named"],
        serde_json::json!({"by": "flag", "refs": ["R-2"]})
    );
    assert_eq!(
        answer["parts"]["within"]["answer"]["within"]["named"][0]["key"], "requirement:R-2",
        "{answer}"
    );
    let again = answer["again"]["command"].as_str().unwrap();
    assert!(again.ends_with(" --within R-2"), "{again}");
}

#[test]
fn the_flag_is_split_at_white_space_and_commas_and_holds_a_reference() {
    if !git_installed() {
        return;
    }
    let project = project("gate-split", true);
    edit_pending_note(&project);
    commit(&project, "edit the pending note", None);
    let one = json(&project.run(&["gate", "--since", "HEAD~1", "--within", "R-1,\n R-2 ,"]));
    let two = json(&project.run(&["gate", "--since", "HEAD~1", "--within", "R-1", "R-2"]));
    assert_eq!(
        one["named"],
        serde_json::json!({"by": "flag", "refs": ["R-1", "R-2"]}),
        "{one}"
    );
    assert_eq!(one["named"], two["named"]);
    assert_eq!(one["parts"]["within"], two["parts"]["within"]);
    for answer in [&one, &two] {
        let again = answer["again"]["command"].as_str().unwrap();
        assert!(again.ends_with(" --within R-1 R-2"), "{again}");
    }
    for empty in [" , ", ""] {
        let output = project.run(&["gate", "--since", "HEAD~1", "--within", empty]);
        let answer = json(&output);
        assert_eq!(output.status.code(), Some(2), "{empty:?}: {answer}");
        assert_eq!(answer["error"], "request", "{answer}");
        assert!(answer.get("text").is_none(), "{answer}");
    }
    let impact = project.run(&["impact", "--since", "HEAD~1", "--within"]);
    assert_eq!(impact.status.code(), Some(2));
}

#[test]
fn a_trailer_word_that_is_no_reference_is_a_fault_of_the_change() {
    if !git_installed() {
        return;
    }
    let project = project("gate-unreadable", true);
    edit_pending_note(&project);
    let sha = commit(&project, "edit", Some("Whyshelf-Within: R-1 a:"));
    let output = project.run(&["gate", "--since", "HEAD~1"]);
    let answer = json(&output);
    assert_eq!(output.status.code(), Some(1), "{answer}");
    assert_eq!(
        answer["named"],
        serde_json::json!({
            "by": "unreadable",
            "key": "Whyshelf-Within",
            "commit": sha,
            "word": "a:",
        })
    );
    assert_eq!(answer["parts"]["within"]["verdict"], "fault_of_change");
    assert_eq!(answer["parts"]["within"]["fault"]["kind"], "unreadable");
}

#[test]
fn a_trailer_reference_that_names_nothing_is_a_fault_of_the_change_with_its_commit() {
    if !git_installed() {
        return;
    }
    let project = project("gate-names-nothing", true);
    edit_pending_note(&project);
    let sha = commit(&project, "edit", Some("Whyshelf-Within: R-999"));
    let output = project.run(&["gate", "--since", "HEAD~1"]);
    let answer = json(&output);
    assert_eq!(output.status.code(), Some(1), "{answer}");
    let fault = &answer["parts"]["within"]["fault"];
    assert_eq!(fault["kind"], "names_nothing", "{answer}");
    assert_eq!(fault["ref"], "R-999");
    assert!(
        fault["commits"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c == sha.as_str()),
        "{answer}"
    );
}

#[test]
fn a_flag_that_names_nothing_could_not_be_answered_as_impact_answers_it() {
    if !git_installed() {
        return;
    }
    let project = project("gate-flag-nothing", true);
    edit_pending_note(&project);
    commit(&project, "edit", None);
    let output = project.run(&["gate", "--since", "HEAD~1", "--within", "R-999"]);
    let answer = json(&output);
    assert_eq!(output.status.code(), Some(2), "{answer}");
    let within = &answer["parts"]["within"];
    assert_eq!(within["verdict"], "unanswered", "{answer}");
    assert_eq!(within["class"], "request");
    assert_eq!(
        answer["outcome"],
        serde_json::json!({"outcome": "unanswered", "class": "request"})
    );
    let alone = project.run(&["impact", "--since", "HEAD~1", "--within", "R-999"]);
    assert_eq!(within["error"], unversioned(json(&alone)));
    assert!(
        text_of(&answer).starts_with("## whyshelf gate: could not answer\n"),
        "{answer}"
    );
}

#[test]
fn with_no_base_the_ledger_and_the_documents_named_are_not_asked() {
    let project = project("gate-no-base", false);
    let root = root_word(&project);
    let output = project.run(&["gate"]);
    let answer = json(&output);
    for part in ["ledger", "within"] {
        assert_eq!(
            answer["parts"][part],
            serde_json::json!({"verdict": "skipped", "why": "no_base"}),
            "{answer}"
        );
    }
    assert_eq!(answer["change"], Value::Null);
    assert_eq!(answer["named"], serde_json::json!({"by": "none"}));
    assert_eq!(
        answer["again"],
        serde_json::json!({"is": "command", "command": format!("whyshelf --root={root} gate")})
    );
    let text = text_of(&answer);
    assert!(text.contains("No base was given"), "{text}");
    assert!(
        text.contains("Whether the ledger is kept whole and whether the change stays inside the documents it is meant for were not asked"),
        "{text}"
    );
}

#[test]
fn a_ledger_deleted_fails_the_ledger_with_its_records_in_words() {
    if !git_installed() {
        return;
    }
    let project = project("gate-ledger", true);
    fs::remove_dir_all(project.0.join(".whyshelf/ledger")).unwrap();
    commit(&project, "delete the ledger", None);
    let output = project.run(&["gate", "--since", "HEAD~1"]);
    let answer = json(&output);
    assert_eq!(output.status.code(), Some(1), "{answer}");
    let ledger = &answer["parts"]["ledger"];
    assert_eq!(ledger["verdict"], "fails", "{answer}");
    let lost = &ledger["answer"]["ledger"]["lost"][0];
    let text = text_of(&answer);
    assert!(text.contains(lost["record"].as_str().unwrap()), "{text}");
    assert!(
        text.contains(lost["docs"][0]["key"].as_str().unwrap()),
        "{text}"
    );
}

#[test]
fn each_part_answers_as_its_own_command_does() {
    if !git_installed() {
        return;
    }
    let project = project("gate-parts", true);
    edit_pending_note(&project);
    commit(&project, "edit", None);
    let answer = json(&project.run(&["gate", "--since", "HEAD~1", "--within", "R-1"]));
    let parts = answer["parts"].as_object().unwrap();
    let mut keys: Vec<&str> = parts.keys().map(String::as_str).collect();
    let mut expected = ["check", "form", "approvals", "ledger", "within"];
    expected.sort_unstable();
    keys.sort_unstable();
    assert_eq!(keys, expected);
    for (part, args) in [
        ("check", &["check"][..]),
        ("form", &["fmt", "--check"][..]),
        ("approvals", &["stale"][..]),
        ("ledger", &["contrast", "--since", "HEAD~1"][..]),
        (
            "within",
            &["impact", "--since", "HEAD~1", "--within", "R-1"][..],
        ),
    ] {
        let alone = unversioned(json(&project.run(args)));
        assert_eq!(parts[part]["answer"], alone, "{part}");
    }
    let contrast = json(&project.run(&["contrast", "--since", "HEAD~1"]));
    assert_eq!(answer["change"]["way"], contrast["way"]);
}

#[test]
fn the_same_answer_is_the_same_text() {
    if !git_installed() {
        return;
    }
    let project = project("gate-twice", true);
    edit_pending_note(&project);
    commit(&project, "edit", Some("Whyshelf-Within: R-1"));
    let first = json(&project.run(&["gate", "--since", "HEAD~1"]));
    let second = json(&project.run(&["gate", "--since", "HEAD~1"]));
    assert_eq!(text_of(&first), text_of(&second));
}

/// The names of the definitions a schema refers to, in `text`.
fn refs(text: &str) -> Vec<&str> {
    text.split("#/$defs/")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .collect()
}

/// Whether `value` refers to the definition `name`, itself or through one definition.
fn refers_to(defs: &Value, value: &Value, name: &str) -> bool {
    let text = value.to_string();
    let named = |text: &str| refs(text).contains(&name);
    named(&text)
        || refs(&text)
            .into_iter()
            .any(|def| named(&defs[def].to_string()))
}

#[test]
fn the_schema_has_gate_with_each_part_of_its_own_type_and_the_ends_and_again() {
    let project = Project::new("gate-schema");
    let schema = json(&project.run(&["schema"]));
    let gate = &schema["outputs"]["gate"];
    assert!(gate.is_object(), "{schema}");
    let defs = &gate["$defs"];
    let before = defs["BeforeOut"].to_string();
    assert!(
        before.contains("\"text\"") && before.contains("\"not_utf8\""),
        "{before}"
    );
    assert!(!before.contains("\"project_root\""), "{before}");
    let after = defs["AfterOut"].to_string();
    for word in ["\"text\"", "\"not_utf8\"", "\"project_root\""] {
        assert!(after.contains(word), "{word}: {after}");
    }
    let again = defs["AgainOut"].to_string();
    for word in ["\"command\"", "\"cannot_write\""] {
        assert!(again.contains(word), "{word}: {again}");
    }
    let properties = &defs["PartsOut"]["properties"];
    assert!(
        refers_to(defs, &properties["check"], "BooksCheckOut"),
        "{gate}"
    );
    assert!(
        refers_to(defs, &properties["within"], "ImpactOut"),
        "{gate}"
    );
    let refused = project.run(&["gate", "--within", "N-1"]);
    assert_eq!(refused.status.code(), Some(2));
}

/// A directory removed with the Git home beside it when dropped.
#[cfg(unix)]
struct Dir(PathBuf);

#[cfg(unix)]
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
        let _ = fs::remove_dir_all(git_home(&self.0));
    }
}

/// Every file and directory under `from`, copied under `to`.
#[cfg(unix)]
fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if fs::read_dir(&path).is_ok() {
            copy(&path, &target);
        } else {
            fs::copy(&path, &target).unwrap();
        }
    }
}

/// A copy of the project beside it, its name the project's with the bytes `suffix`
/// after it; none when the file system refuses the name (as one that is no UTF-8
/// text can be).
#[cfg(unix)]
fn beside(project: &Project, suffix: &[u8]) -> Option<Dir> {
    use std::os::unix::ffi::OsStrExt;
    let mut name = project.0.file_name().unwrap().as_encoded_bytes().to_vec();
    name.extend_from_slice(suffix);
    let dir = project.0.with_file_name(OsStr::from_bytes(&name));
    fs::create_dir(&dir).ok()?;
    let dir = Dir(dir);
    copy(&project.0, &dir.0);
    Some(dir)
}

/// The binary run with `root` as its `--root` and these arguments, Git kept apart.
#[cfg(unix)]
fn run(root: &Path, args: &[&OsStr]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_whyshelf"));
    apart_from_git(&mut command, root)
        .arg("--root")
        .arg(root)
        .args(args)
        .env("WHYSHELF_ACTOR", "tester")
        .output()
        .expect("the binary runs")
}

#[cfg(unix)]
fn os(text: &str) -> &OsStr {
    OsStr::new(text)
}

#[cfg(unix)]
#[test]
fn a_directory_of_the_change_that_is_no_utf8_text_is_read_and_cannot_be_written() {
    let project = project("gate-dirs", false);
    let Some(not_text) = beside(&project, b"-before-\xff") else {
        return;
    };
    let Some(text) = beside(&project, b"-before") else {
        return;
    };
    let root = project.0.as_path();
    // `contrast` and `impact` read such a directory as before.
    for args in [
        vec![
            os("contrast"),
            os("--before"),
            not_text.0.as_os_str(),
            os("--after"),
            root.as_os_str(),
        ],
        vec![os("impact"), os("--before"), not_text.0.as_os_str()],
    ] {
        let output = run(root, &args);
        assert_eq!(output.status.code(), Some(0), "{args:?}: {output:?}");
    }

    let output = run(root, &[os("gate"), os("--before"), not_text.0.as_os_str()]);
    let answer = json(&output);
    assert_eq!(answer["change"]["by"], "files", "{answer}");
    assert_eq!(
        answer["change"]["before"],
        serde_json::json!({"is": "not_utf8"})
    );
    assert_eq!(
        answer["change"]["after"],
        serde_json::json!({"is": "project_root"})
    );
    assert_eq!(
        answer["again"],
        serde_json::json!({"is": "cannot_write", "why": "directory", "end": "before"})
    );
    assert!(
        stderr_lines(&output)
            .iter()
            .any(|line| line.contains("the directory before the change")),
        "{output:?}"
    );
    assert!(
        text_of(&answer).contains(
            "The command to run it again cannot be written: the directory before the change is no UTF-8 text."
        ),
        "{answer}"
    );

    let output = run(
        root,
        &[
            os("gate"),
            os("--before"),
            text.0.as_os_str(),
            os("--after"),
            not_text.0.as_os_str(),
        ],
    );
    let answer = json(&output);
    assert_eq!(
        answer["change"]["before"],
        serde_json::json!({"is": "text", "path": text.0.to_str().unwrap()})
    );
    assert_eq!(
        answer["change"]["after"],
        serde_json::json!({"is": "not_utf8"})
    );
    assert_eq!(
        answer["again"],
        serde_json::json!({"is": "cannot_write", "why": "directory", "end": "after"})
    );

    let output = run(root, &[os("gate"), os("--before"), text.0.as_os_str()]);
    let answer = json(&output);
    assert_eq!(
        answer["change"]["after"],
        serde_json::json!({"is": "project_root"})
    );
    assert_eq!(answer["again"]["is"], "command", "{answer}");
    let again = answer["again"]["command"].as_str().unwrap();
    assert!(!again.contains("--after"), "{again}");
}

#[cfg(unix)]
#[test]
fn a_root_that_is_no_utf8_text_gives_no_command_to_run_it_again() {
    let project = project("gate-root", false);
    let Some(root) = beside(&project, b"-root-\xff") else {
        return;
    };
    let output = run(&root.0, &[os("gate")]);
    let answer = json(&output);
    assert_eq!(
        answer["again"],
        serde_json::json!({"is": "cannot_write", "why": "root"}),
        "{answer}"
    );
    let warned = stderr_lines(&output)
        .iter()
        .filter(|line| line.starts_with("warning: no next command is given"))
        .count();
    assert_eq!(warned, 1, "{output:?}");
}

/// A note book whose link `files` covers the `.rs` files under `src` at `strength`, in
/// a Git repository where `src` holds none: the selection takes no name.
fn covers_nothing(name: &str, strength: &str) -> Project {
    let books = format!(
        "{BOOKS}[[book.link]]\nname = \"files\"\ntarget = \"artifact\"\nspace = \"file\"\nmeans = \"depends\"\ncover = {{ strength = \"{strength}\", include = [\"src/**/*.rs\"] }}\n"
    );
    let note = NOTE.replace("title: \"A note\"\n", "title: \"A note\"\nfiles: []\n");
    let project = Project::with(name, &books, &note);
    fs::create_dir_all(project.0.join("docs")).unwrap();
    fs::write(project.0.join("docs/not-code.txt"), "one\n").unwrap();
    git(&project.0, &["init", "-q"]);
    project
}

#[test]
fn check_answers_a_cover_that_selects_nothing_as_its_fault_and_warns_of_it_at_warn() {
    if !git_installed() {
        return;
    }
    let project = covers_nothing("gate-check-error", "error");
    let output = project.run(&["check"]);
    let answer = json(&output);
    assert_eq!(output.status.code(), Some(1), "{answer}");
    let selects_nothing: Vec<&Value> = answer["faults"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|fault| fault["kind"] == "cover_selects_nothing")
        .collect();
    assert_eq!(selects_nothing.len(), 1, "{answer}");
    assert_eq!(selects_nothing[0]["link"], "note.files");

    let project = covers_nothing("gate-check-warn", "warn");
    let output = project.run(&["check"]);
    let answer = json(&output);
    assert_eq!(output.status.code(), Some(0), "{answer}");
    assert_eq!(answer["faults"], serde_json::json!([]));
    assert!(
        stderr_lines(&output).contains(
            &"warning: the selection of note.files takes no name in `file`, so it expects nothing"
                .to_owned()
        ),
        "{output:?}"
    );
}
