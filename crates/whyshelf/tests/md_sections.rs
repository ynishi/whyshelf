//! The promises of the sections of a Markdown file as artifacts, on the binary: two
//! verifications that name different sections of one file are approved on the text of
//! their own section, and an edit of one leaves the other fresh (an edit before the
//! first heading leaves both fresh); read through Git, `impact` says the edit made the
//! approval on its section not hold and the other's hold; a cover over the Markdown
//! files lists the sections no document names, a parent named alone not reaching its
//! children; a name in a file of a format kept for later makes the document invalid,
//! saying so; a declaration that names a space kept for later is refused, saying so
//! (`check` answers it with exit 1, a command that needs the declaration with exit 2); and
//! `doctor` says a document that names a Markdown file whole could name a section.
//!
//! The words of the spaces, the endings and the example names are read from the table
//! of the formats (`whyshelf_infra::shelf::artifact::part`), as no prose or test writes
//! them twice. The files are small Markdown files of the project, read and parsed by
//! the binary: no program but the binary (and Git, for the cover and `impact`) is run.

mod common;

use std::fs;
use std::process::{Command, Output};

use common::{BOOKS as NOTE_BOOKS, NOTE, Project, apart_from_git, json};
use serde_json::Value;
use whyshelf_core::domain::nonempty::NonBlank;
use whyshelf_infra::shelf::artifact::part::{MARKDOWN, PartFormat};

/// The file `docs/spec.md`: a lead, then two top-level headings, the first with two
/// sections under it.
const SPEC: &str = "What the rules are for.\n\n# Rules\n\n## Retention\n\nKeep records for 30 days.\n\n## Access\n\nOnly staff may read them.\n\n# Other\n\nAnything else.\n";

const RETENTION: &str = "docs/spec.md::Rules::Retention";
const ACCESS: &str = "docs/spec.md::Rules::Access";

/// The declaration: the book `verification`, whose link `sections` names sections of
/// Markdown files and whose link `files` names whole files.
fn books() -> String {
    format!(
        r#"[[book]]
name = "verification"
dir = "verifications"
key = {{ prefix = "V" }}
[[book.field]]
name = "title"
type = "text"
required = true
[[book.link]]
name = "sections"
target = "artifact"
preset = "{}"
[[book.link]]
name = "files"
target = "artifact"
preset = "file"
"#,
        MARKDOWN.space()
    )
}

/// The verification `V-<n>`, naming these sections and these files.
fn write_verification(project: &Project, n: u8, sections: &[&str], files: &[&str]) {
    let list = |names: &[&str]| -> String {
        let names: Vec<String> = names.iter().map(|name| format!("\"{name}\"")).collect();
        format!("[{}]", names.join(", "))
    };
    let mut doc = format!(
        "---\nid: \"01a1c4f0-0000-7000-8000-0000000000{n:02}\"\nkey: \"V-{n}\"\ntitle: \"Verification {n}\"\n"
    );
    if !sections.is_empty() {
        doc.push_str(&format!("sections: {}\n", list(sections)));
    }
    if !files.is_empty() {
        doc.push_str(&format!("files: {}\n", list(files)));
    }
    doc.push_str("---\nThe body.\n");
    fs::write(project.0.join(format!("verifications/V-{n}.md")), doc).unwrap();
}

/// A project with the declaration `books`, no note, the file `docs/spec.md`, and no
/// verification yet.
fn bare(name: &str, books: &str) -> Project {
    let project = Project::with(name, books, "");
    fs::remove_dir_all(project.0.join("notes")).unwrap();
    fs::create_dir_all(project.0.join("verifications")).unwrap();
    fs::create_dir_all(project.0.join("docs")).unwrap();
    fs::write(project.0.join("docs/spec.md"), SPEC).unwrap();
    project
}

/// A project whose verifications `V-1` and `V-2` name `RETENTION` and `ACCESS`.
fn project(name: &str) -> Project {
    let project = bare(name, &books());
    write_verification(&project, 1, &[RETENTION], &[]);
    write_verification(&project, 2, &[ACCESS], &[]);
    project
}

fn standing(project: &Project, key: &str) -> (Value, String) {
    let row = &json(&project.run(&["get", key]))["row"];
    (row["standing"].clone(), row["causes"].to_string())
}

fn edit(project: &Project, from: &str, to: &str) {
    let path = project.0.join("docs/spec.md");
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains(from), "{from}");
    fs::write(path, text.replace(from, to)).unwrap();
}

fn approve_both(project: &Project) {
    let output = project.run(&["judge", "approve", "V-1", "V-2"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(standing(project, "V-1").0, "fresh");
    assert_eq!(standing(project, "V-2").0, "fresh");
}

/// Git run on the project, apart from the person's own settings.
fn git(project: &Project, args: &[&str]) {
    let mut command = Command::new("git");
    let status = apart_from_git(&mut command, &project.0)
        .arg("-C")
        .arg(&project.0)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(["-c", "core.autocrlf=false", "-c", "commit.gpgsign=false"])
        .args(["-c", "init.defaultBranch=main"])
        .args(args)
        .status()
        .expect("git runs");
    assert!(status.success(), "git {args:?}");
}

/// Whether `git` can be run here.
fn git_installed() -> bool {
    Command::new("git")
        .arg("--version")
        .output()
        .is_ok_and(|out| out.status.success())
}

/// What a run printed, both streams as one text.
fn printed(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

#[test]
fn a_verification_stands_on_its_own_section_and_the_other_stays_fresh() {
    let project = project("md-sections");
    let map = json(&project.run(&["map"]));
    assert!(
        map["links"]
            .as_array()
            .unwrap()
            .iter()
            .any(|link| link["preset"] == MARKDOWN.space()),
        "{map}"
    );
    let check = json(&project.run(&["check"]));
    assert_eq!(check["clean"], true, "{check}");
    assert_eq!(check["absent"], serde_json::json!([]));
    assert_eq!(check["unknown"], serde_json::json!([]));
    approve_both(&project);

    // The lead, before the first heading, is in no section.
    edit(
        &project,
        "What the rules are for.",
        "What the rules are about.",
    );
    assert_eq!(standing(&project, "V-1").0, "fresh");
    assert_eq!(standing(&project, "V-2").0, "fresh");

    // The other top-level section is not in the one named either.
    edit(&project, "Anything else.", "Anything at all.");
    assert_eq!(standing(&project, "V-1").0, "fresh");
    assert_eq!(standing(&project, "V-2").0, "fresh");

    // The first one's own text: it is stale, and the second is not.
    edit(&project, "30 days", "90 days");
    let (now, causes) = standing(&project, "V-1");
    assert_eq!(now, "stale", "{causes}");
    assert!(causes.contains("artifact_changed"), "{causes}");
    assert!(causes.contains(RETENTION), "{causes}");
    assert_eq!(standing(&project, "V-2").0, "fresh");
}

#[test]
fn a_section_renamed_or_removed_breaks_the_approval_on_it() {
    let project = project("md-sections-renamed");
    approve_both(&project);
    edit(&project, "## Retention", "## Keeping");
    let (now, causes) = standing(&project, "V-1");
    assert_eq!(now, "broken", "{causes}");
    assert!(causes.contains("artifact_gone"), "{causes}");
    assert_eq!(standing(&project, "V-2").0, "fresh");
}

#[test]
fn impact_says_the_edit_made_the_approval_on_its_section_not_hold() {
    if !git_installed() {
        return;
    }
    let project = project("md-sections-impact");
    approve_both(&project);
    git(&project, &["init", "-q"]);
    git(&project, &["add", "-A"]);
    git(&project, &["commit", "-q", "-m", "approved"]);
    edit(&project, "30 days", "90 days");
    git(&project, &["commit", "-q", "-am", "edited"]);

    let output = project.run(&["impact", "--since", "HEAD~1"]);
    let answer = json(&output);
    assert_eq!(output.status.code(), Some(0), "{answer}");
    let made = |key: &str| -> Value {
        answer["docs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|doc| doc["doc"]["key"] == key)
            .unwrap_or_else(|| panic!("{key} in {answer}"))["made"]["made"]
            .clone()
    };
    assert_eq!(made("verification:V-1"), "yes", "{answer}");
    assert_eq!(made("verification:V-2"), "no", "{answer}");
}

/// A note book whose link `cases` names sections of the Markdown files under `docs`
/// and covers them.
fn covering() -> String {
    format!(
        "[[book.link]]\nname = \"cases\"\ntarget = \"artifact\"\npreset = \"{}\"\ncover = {{ include = [\"docs/**/*.md\"] }}\n",
        MARKDOWN.space()
    )
}

fn note_naming(cases: &[&str]) -> String {
    let names: Vec<String> = cases.iter().map(|name| format!("\"{name}\"")).collect();
    NOTE.replace(
        "title: \"A note\"\n",
        &format!("title: \"A note\"\ncases: [{}]\n", names.join(", ")),
    )
}

#[test]
fn a_cover_lists_the_sections_no_document_names_and_a_parent_does_not_reach_its_children() {
    if !git_installed() {
        return;
    }
    // The note names the parent `Rules` only.
    let project = Project::with(
        "md-sections-cover",
        &format!("{NOTE_BOOKS}{}", covering()),
        &note_naming(&["docs/spec.md::Rules"]),
    );
    fs::create_dir_all(project.0.join("docs")).unwrap();
    fs::write(project.0.join("docs/spec.md"), SPEC).unwrap();
    git(&project, &["init", "-q"]);

    let output = project.run(&["check"]);
    assert_eq!(output.status.code(), Some(1), "{}", printed(&output));
    let answer = json(&output);
    assert_eq!(answer["clean"], false, "{answer}");
    let mut gaps: Vec<String> = answer["artifact_uncovered"]
        .as_array()
        .unwrap()
        .iter()
        .map(|gap| gap["name"].as_str().unwrap().to_owned())
        .collect();
    gaps.sort();
    assert_eq!(
        gaps,
        [
            "docs/spec.md::Other",
            "docs/spec.md::Rules::Access",
            "docs/spec.md::Rules::Retention",
        ],
        "{answer}"
    );
    assert_eq!(
        answer["artifact_uncovered"][0]["space"],
        MARKDOWN.space(),
        "{answer}"
    );
    let link = &answer["artifact_cover"][0];
    assert_eq!(link["completeness"], "all", "{link}");

    // Named by a document, the gaps close.
    fs::write(
        project.0.join("notes/N-1.md"),
        note_naming(&[
            "docs/spec.md::Rules",
            "docs/spec.md::Rules::Retention",
            "docs/spec.md::Rules::Access",
            "docs/spec.md::Other",
        ]),
    )
    .unwrap();
    let output = project.run(&["check"]);
    assert_eq!(output.status.code(), Some(0), "{}", printed(&output));
    assert_eq!(json(&output)["artifact_cover"][0]["gaps"], 0);
}

/// The formats kept for later, each with its word and its first ending.
fn kept() -> Vec<(PartFormat, &'static str, &'static str)> {
    PartFormat::ALL
        .iter()
        .filter_map(|format| match format {
            PartFormat::Read(_) => None,
            PartFormat::Reserved(_) => Some((
                *format,
                format.space(),
                format.endings().iter().next().expect("an ending"),
            )),
        })
        .collect()
}

#[test]
fn a_name_in_a_file_of_a_format_kept_for_later_makes_the_document_invalid_and_says_so() {
    let kept = kept();
    assert!(!kept.is_empty());
    for (format, word, ending) in kept {
        let project = bare("md-sections-kept", &books());
        let name = format!("settings{ending}::Part");
        write_verification(&project, 1, &[&name], &[]);
        let check = json(&project.run(&["check"]));
        assert_eq!(check["clean"], false, "{check}");
        let text = check.to_string();
        assert!(text.contains(word), "{format:?}: {text}");
        assert!(text.contains("does not read yet"), "{format:?}: {text}");
        let refused = project.run(&["judge", "approve", "V-1"]);
        assert_ne!(refused.status.code(), Some(0), "{format:?}");
    }
}

#[test]
fn a_declaration_that_names_a_space_kept_for_later_is_refused() {
    for (format, word, _) in kept() {
        let PartFormat::Reserved(reserved) = format else {
            unreachable!("kept() holds the formats kept for later");
        };
        // The link writes all else a link needs (`means` among them), so that the space
        // is the one thing wrong with it.
        let declared = format!(
            "{}[[book.link]]\nname = \"parts\"\ntarget = \"artifact\"\nspace = \"{word}\"\nmeans = \"depends\"\n",
            books()
        );
        let project = bare("md-sections-reserved", &declared);
        write_verification(&project, 1, &[RETENTION], &[]);
        let held_for = NonBlank::from(reserved.held_for());
        let sentence = format!("kept for {held_for}, which this whyshelf does not read yet");
        // `check` says a declaration that cannot be used with exit 1; a command that
        // needs one usable, such as `get`, refuses the request with exit 2.
        for (args, code) in [(&["check"][..], 1), (&["get", "V-1"][..], 2)] {
            let output = project.run(args);
            let text = printed(&output);
            assert_eq!(
                output.status.code(),
                Some(code),
                "{format:?} {args:?}: {text}"
            );
            assert!(text.contains(word), "{format:?} {args:?}: {text}");
            assert!(text.contains(&sentence), "{format:?} {args:?}: {text}");
        }
    }
}

#[test]
fn doctor_says_a_document_that_names_a_markdown_file_whole_could_name_a_section() {
    if !git_installed() {
        return;
    }
    let project = bare("md-sections-doctor", &books());
    write_verification(&project, 1, &[], &["docs/spec.md"]);
    git(&project, &["init", "-q"]);
    let output = project.run(&["doctor"]);
    assert_eq!(output.status.code(), Some(0), "{}", printed(&output));
    let answer = json(&output);
    let finding = &answer["findings"][0];
    assert_eq!(finding["kind"], "whole_files", "{answer}");
    assert_eq!(finding["file"], "docs/spec.md", "{answer}");
    assert_eq!(finding["space"], MARKDOWN.space(), "{answer}");
    assert_eq!(finding["listing"]["kind"], "all", "{answer}");
}
