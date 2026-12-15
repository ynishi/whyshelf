//! The guard of the templates: each makes, through the real adapters and in an empty
//! directory, a project that reads clean.

use whyshelf_core::app::shelf::{
    ArtifactSource, BooksCheck, DeclarationCheck, EntryInput, Initialized, NewDocRequest, Obstacle,
    ShelfApp, ShelfError, ShelfRead, UpstreamEnd,
};
use whyshelf_core::domain::shelf::lookup::Reference;
use whyshelf_core::domain::shelf::schema::{BookCover, BookName, CoverSeverity, Schema};

use super::super::Project;
use super::super::books::parse;
use super::*;

fn project(dir: &tempfile::TempDir) -> Project {
    Project::new(dir.path(), Some("tester".to_owned()), None, None).unwrap()
}

/// The template read and checked as the declaration of a project is.
fn declared(text: &str) -> Schema {
    let dir = tempfile::tempdir().unwrap();
    let spaces = project(&dir);
    let artifacts = spaces.artifacts();
    Schema::declared(
        parse(text).unwrap(),
        &artifacts.presets(),
        &artifacts.spaces(),
        &Default::default(),
        &Default::default(),
    )
    .unwrap_or_else(|problems| panic!("{problems:?}"))
}

/// The gaps a template means `check` to list right after `init`: `(key, book,
/// link, severity)`.
fn meant_gaps(
    template: Template,
) -> Vec<(&'static str, &'static str, &'static str, CoverSeverity)> {
    match template {
        Template::Minimal | Template::Sample | Template::Experiment => Vec::new(),
        // The requirement is written before any decision serves it.
        Template::QaFirst => vec![("REQ-1", "decision", "serves", CoverSeverity::Warn)],
    }
}

/// `check` of the project: sound, nothing wrong, the gaps `meant` and no other, no
/// name with nothing behind it and none that cannot be told.
fn assert_clean(check: &BooksCheck, meant: &[(&str, &str, &str, CoverSeverity)]) {
    assert!(check.is_clean(), "{check:?}");
    let DeclarationCheck::Checked {
        health,
        uncovered,
        absent,
        unknown,
        moved,
        ..
    } = &check.declaration
    else {
        panic!("{check:?}");
    };
    assert!(health.invalid.is_empty(), "{health:?}");
    let gaps: Vec<(String, &str, &str, CoverSeverity)> = uncovered
        .iter()
        .map(|u| {
            (
                u.key.as_ref().unwrap().form.to_string(),
                u.book.as_str(),
                u.link.as_str(),
                u.severity,
            )
        })
        .collect();
    let meant: Vec<(String, &str, &str, CoverSeverity)> = meant
        .iter()
        .map(|&(key, book, link, severity)| (key.to_owned(), book, link, severity))
        .collect();
    assert_eq!(gaps, meant);
    assert!(absent.is_empty(), "{absent:?}");
    assert!(unknown.is_empty(), "{unknown:?}");
    assert!(moved.is_empty(), "{moved:?}");
}

#[test]
fn the_templates_are_named_once_and_found_by_their_names() {
    let names: Vec<&str> = Template::ALL.iter().map(|t| t.name()).collect();
    assert_eq!(names, ["minimal", "sample", "qa-first", "experiment"]);
    for template in Template::ALL {
        assert_eq!(Template::named(template.name()), Some(template));
        assert!(!template.about().is_empty());
    }
    assert_eq!(Template::named("qa_first"), None);

    // `ALL` lists every template once, in place: a template added fails to compile
    // here until it has an arm, and the arms are counted against `ALL`.
    const ARMS: usize = 4;
    let place = |template: Template| match template {
        Template::Minimal => 0,
        Template::Sample => 1,
        Template::QaFirst => 2,
        Template::Experiment => 3,
    };
    assert_eq!(Template::ALL.len(), ARMS);
    for (at, template) in Template::ALL.into_iter().enumerate() {
        assert_eq!(place(template), at, "{template:?}");
    }
    assert_eq!(Template::default(), Template::Minimal);
}

#[test]
fn every_template_chooses_a_language_only_in_cases() {
    for template in Template::ALL {
        let schema = declared(template.declaration());
        let books: Vec<&str> = schema.books().keys().map(|b| b.as_str()).collect();
        match template {
            Template::Minimal => {
                assert_eq!(books, [MINIMAL_BOOK]);
                assert_eq!(template.first_book(), Some(MINIMAL_BOOK));
                // Its links to artifacts are comments only.
                assert!(
                    schema.books().values().all(|book| book
                        .artifact_links()
                        .iter()
                        .next()
                        .is_none())
                );
            }
            Template::Sample | Template::QaFirst | Template::Experiment => {
                for book in ["finding", "requirement", "decision", "verification"] {
                    assert!(books.contains(&book), "{template:?}: {books:?}");
                }
                assert_eq!(template.first_book(), None);
            }
        }
        // A template fits a project in any language: the declaration chooses one in
        // `cases` of a verification alone, by the preset `test`, and every other link
        // to artifacts names files, by a preset of the space `file`. The rule is
        // read on the schema, so a space added later fails it wherever it appears.
        for (book_name, book) in schema.books().iter() {
            for (link, kind) in book.artifact_links().iter() {
                let preset = book.preset_of(link).map(|p| p.name().as_str());
                let at = format!("{template:?} {}.{}", book_name.as_str(), link.as_str());
                if link.as_str() == "cases" {
                    assert_eq!(book_name.as_str(), "verification", "{at}");
                    assert_eq!(preset, Some("test"), "{at}");
                } else {
                    assert_eq!(kind.space.as_str(), "file", "{at}");
                    assert!(matches!(preset, Some("file" | "code")), "{at}: {preset:?}");
                }
            }
        }
        // The documents and the other files are prose and tables, not declarations:
        // they name no language in any case. A word is read whole, so `rustdoc` and
        // `rust-test` count and `trust` does not.
        let names_rust = |text: &str| {
            text.to_lowercase()
                .split(|c: char| !c.is_alphanumeric())
                .any(|word| word.starts_with("rust"))
        };
        for (_, name, text) in template.docs() {
            assert!(!names_rust(text), "{template:?} {name}");
        }
        for (name, text) in template.files() {
            assert!(!names_rust(text), "{template:?} {name}");
        }
    }
}

#[test]
fn the_four_book_templates_name_tests_by_function_and_files_by_lines() {
    use whyshelf_core::domain::shelf::schema::Propagation;
    for template in [Template::Sample, Template::QaFirst, Template::Experiment] {
        // The links are joined at build time from the one text of them.
        assert!(
            template.declaration().ends_with(VERIFICATION_TESTS),
            "{template:?}"
        );
        let schema = declared(template.declaration());
        let verification = schema.book("verification").unwrap();
        let links = verification.artifact_links();

        // `cases`: test functions by name, every byte of each, and no cover, as a
        // new project has no test yet.
        let cases = links.get("cases").unwrap();
        assert_eq!(
            verification.preset_of("cases").map(|p| p.name().as_str()),
            Some("test"),
            "{template:?}"
        );
        assert_eq!(cases.space.as_str(), "rust-test", "{template:?}");
        assert_eq!(cases.comparison.kind_word(), "bytes", "{template:?}");
        assert_eq!(cases.propagation.propagation(), Propagation::Depends);
        assert!(cases.cover.is_none(), "{template:?}");

        // `tests`: files whole, by their lines, line comments of `//` left out.
        let tests = links.get("tests").unwrap();
        assert_eq!(tests.space.as_str(), "file", "{template:?}");
        assert_eq!(tests.comparison.kind_word(), "lines", "{template:?}");
        let ignored: Vec<&str> = tests.comparison.ignored().map(|p| p.as_str()).collect();
        assert_eq!(ignored, ["//"], "{template:?}");
        assert_eq!(tests.propagation.propagation(), Propagation::Depends);

        // `cases` is read first.
        let order: Vec<&str> = links
            .iter()
            .map(|(name, _)| name.as_str())
            .filter(|name| ["cases", "tests"].contains(name))
            .collect();
        assert_eq!(order, ["cases", "tests"], "{template:?}");
    }
}

#[test]
fn experiment_declares_a_decision_s_code_and_both_halves_of_a_measurement() {
    use whyshelf_core::domain::shelf::schema::{Cardinality, FieldType, Propagation};
    let schema = declared(EXPERIMENT);

    // A decision's code: files, pinned by their being there only.
    let decision = schema.book("decision").unwrap();
    let code = decision.artifact_links().get("code").unwrap();
    assert_eq!(code.space.as_str(), "file");
    assert_eq!(code.comparison.kind_word(), "presence");
    assert_eq!(code.propagation.propagation(), Propagation::Depends);
    assert_eq!(code.cardinality, Cardinality::Many);
    assert_eq!(
        decision.preset_of("code").map(|p| p.name().as_str()),
        Some("code")
    );

    let verification = schema.book("verification").unwrap();
    let method = verification.fields().get("method").unwrap();
    let FieldType::Enum(words) = &method.ty else {
        panic!("{method:?}");
    };
    let words: std::collections::BTreeSet<&str> = words.iter().map(|w| w.as_str()).collect();
    assert_eq!(
        words,
        ["test", "review", "plan", "result"].into_iter().collect()
    );
    // The sheet and the log: files, every byte pinned, neither required of a
    // verification, so a plan needs no log and a result no sheet.
    for name in ["sheet", "log"] {
        let link = verification.artifact_links().get(name).unwrap();
        assert_eq!(link.space.as_str(), "file", "{name}");
        assert_eq!(link.comparison.kind_word(), "bytes", "{name}");
        assert_eq!(link.propagation.propagation(), Propagation::Depends);
        assert_eq!(link.cardinality, Cardinality::Many, "{name}");
    }
    // A result stands on its plan, one at most; a plan names none.
    let plans = verification.links().get("plans").unwrap();
    assert_eq!(plans.target.as_str(), "verification");
    assert_eq!(plans.propagation, Propagation::Depends);
    assert_eq!(plans.cardinality, Cardinality::Optional);
    // A result names the decision its plan checks: `checks` is required, as in
    // the sample.
    let checks = verification.links().get("checks").unwrap();
    assert_eq!(checks.cardinality, Cardinality::AtLeastOne);
    assert!(checks.cover.is_some());
}

// The parts of a declaration: the tests below read them through `Template::parts`
// and `PARTS_DIR`, and hold the rules of the module's page on them.

/// Whose a part of a declaration is: every template's, or one template's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PartOwner {
    /// A part with no `/` in its name, which any template may use.
    Shared,
    /// A part named `<template>/<part>`, which that template alone uses.
    Own(Template),
}

/// Whose a part is, by its name. A name under no template is a mistake of the
/// parts, so it fails the test.
fn owner(part: &str) -> PartOwner {
    match part.split_once('/') {
        None => PartOwner::Shared,
        Some((template, _)) => PartOwner::Own(
            Template::named(template)
                .unwrap_or_else(|| panic!("the part {part} is under no template")),
        ),
    }
}

/// Whether `part` is the head of `template`'s own, the paragraph on its flow: it
/// carries no mark.
fn is_head(template: Template, part: &str) -> bool {
    part == format!("{}/head", template.name())
}

/// The parts of its own that a template leaves unmarked: a mark would change the
/// text `init` writes.
const UNMARKED: &[&str] = &["qa-first/verification-description"];

/// Whether every part of `template`'s own is marked, or carries on the mark of the
/// part of its own before it, and no part of another template or mark of a
/// template is among the shared ones; Err says which is not.
fn marks_hold(template: Template, parts: &[(&str, &str)]) -> Result<(), String> {
    let mark = format!("# {}:", template.name());
    let mut before: Option<usize> = None;
    for (at, &(name, text)) in parts.iter().enumerate() {
        match owner(name) {
            PartOwner::Shared => {
                for other in Template::ALL {
                    let other_mark = format!("# {}:", other.name());
                    if text.lines().any(|line| line.starts_with(&other_mark)) {
                        return Err(format!(
                            "the shared part {name} holds the mark of {}",
                            other.name()
                        ));
                    }
                }
            }
            PartOwner::Own(other) if other != template => {
                return Err(format!(
                    "the part {name} is {}'s own, among the parts of {}",
                    other.name(),
                    template.name()
                ));
            }
            PartOwner::Own(_) => {
                let marked = text.starts_with(&mark);
                if !marked && !is_head(template, name) && !UNMARKED.contains(&name) {
                    // It may carry on the mark of the part of its own before it:
                    // between the two, one table heading, the first line.
                    let Some(prior) = before else {
                        return Err(format!("the part {name} is not marked"));
                    };
                    let (prior_name, prior_text) = parts[prior];
                    if !prior_text.starts_with(&mark) {
                        return Err(format!(
                            "the part {name} carries on {prior_name}, which is not marked"
                        ));
                    }
                    let between: String = parts[prior + 1..at].iter().map(|&(_, t)| t).collect();
                    let headings = between
                        .lines()
                        .filter(|line| line.starts_with("[["))
                        .count();
                    if headings != 1 || !between.starts_with("[[") {
                        return Err(format!(
                            "the part {name} is not marked, and is not on the table that the mark of {prior_name} is on"
                        ));
                    }
                }
                before = Some(at);
            }
        }
    }
    Ok(())
}

/// The names of the parts under `dir`, a directory of them: `<part>` for a file in
/// it and `<dir>/<part>` for one a directory below, without `.toml`.
fn part_names(dir: &std::path::Path, below: &str, found: &mut std::collections::BTreeSet<String>) {
    // arch-lint: allow(no-sync-io) reason="a test with no async runtime lists the files of the parts"
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let file = path.file_name().unwrap().to_str().unwrap().to_owned();
        // arch-lint: allow(no-sync-io) reason="a test with no async runtime lists the files of the parts"
        if path.is_dir() {
            part_names(&path, &format!("{below}{file}/"), found);
        } else if let Some(part) = file.strip_suffix(".toml") {
            found.insert(format!("{below}{part}"));
        }
    }
}

#[test]
fn every_part_of_a_declaration_is_named_and_ends_a_line() {
    let mut listed = std::collections::BTreeSet::new();
    for template in Template::ALL {
        for &(name, text) in template.parts().unwrap_or_default() {
            assert!(!text.is_empty(), "{name}");
            assert!(text.ends_with('\n'), "{name}");
            listed.insert(name.to_owned());
        }
    }
    // `init.rs` is in `src/shelf/`: that is where the path of a part is read from,
    // and the directory of the parts is below it.
    let dir =
        std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src/shelf/")).join(PARTS_DIR);
    let mut on_disk = std::collections::BTreeSet::new();
    part_names(&dir, "", &mut on_disk);
    // A directory of no template is a mistake of the parts.
    for name in &on_disk {
        owner(name);
    }
    assert!(!on_disk.is_empty(), "no part under {}", dir.display());
    assert_eq!(on_disk, listed);
}

/// The lines of a part that are neither empty nor a `#` alone: the lines a cut may
/// not copy from the lines beside it.
fn lines_that_say(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|line| !line.trim().is_empty() && line.trim() != "#")
        .collect()
}

#[test]
fn no_part_copies_another_or_the_lines_beside_it() {
    // Two parts of different names are not the same text.
    let mut all: Vec<(&str, &str)> = Vec::new();
    for template in Template::ALL {
        for &(name, text) in template.parts().unwrap_or_default() {
            if !all.iter().any(|&(seen, _)| seen == name) {
                all.push((name, text));
            }
        }
    }
    for (at, &(name, text)) in all.iter().enumerate() {
        for &(other, other_text) in &all[at + 1..] {
            assert_ne!(text, other_text, "{name} and {other}");
        }
    }

    // The sample is the base: it has no part of its own.
    let sample = Template::Sample.parts().unwrap();
    for &(name, _) in sample {
        assert_eq!(owner(name), PartOwner::Shared, "{name}");
    }

    // The ends of a part of a template's own are not the lines beside it, nor the
    // lines the sample has in its place: a cut that copies one is a line off.
    for template in Template::ALL {
        let parts = template.parts().unwrap_or_default();
        for (at, &(name, text)) in parts.iter().enumerate() {
            if owner(name) != PartOwner::Own(template) {
                continue;
            }
            let shared = |&&(part, _): &&(&str, &str)| owner(part) == PartOwner::Shared;
            let prev = parts[..at].iter().rev().find(shared).unwrap();
            let next = parts[at + 1..].iter().find(shared).unwrap();
            let place = |part: &str| sample.iter().position(|&(base, _)| base == part).unwrap();
            let between = &sample[place(prev.0) + 1..place(next.0)];
            assert!(between.len() <= 1, "{name}: {between:?}");

            let own = lines_that_say(text);
            let (first, last) = (own.first().unwrap(), own.last().unwrap());
            let prev_last = *lines_that_say(prev.1).last().unwrap();
            let next_first = *lines_that_say(next.1).first().unwrap();
            assert_ne!(*first, next_first, "{name} starts as {}", next.0);
            assert_ne!(*last, prev_last, "{name} ends as {}", prev.0);
            for &(replaced, replaced_text) in between {
                let sample_lines = lines_that_say(replaced_text);
                assert_ne!(
                    *first,
                    *sample_lines.first().unwrap(),
                    "{name} and {replaced}"
                );
                assert_ne!(
                    *last,
                    *sample_lines.last().unwrap(),
                    "{name} and {replaced}"
                );
            }
        }
    }
}

/// The names of the books of a schema, in order.
fn book_names(schema: &Schema) -> Vec<&str> {
    schema.books().keys().map(|book| book.as_str()).collect()
}

#[test]
fn qa_first_loosens_two_rules_of_the_sample_and_keeps_its_books() {
    use whyshelf_core::domain::shelf::schema::Cardinality;
    let sample = declared(SAMPLE);
    let qa_first = declared(QA_FIRST);
    assert_eq!(book_names(&qa_first), book_names(&sample));

    let mut different_links = Vec::new();
    let mut different_descriptions = Vec::new();
    for (name, base) in sample.books() {
        let book = qa_first.book(name.as_str()).unwrap();
        assert_eq!(book.fields(), base.fields(), "{name}");
        let links: Vec<&str> = base.all_links().keys().map(|l| l.as_str()).collect();
        let loosened: Vec<&str> = book.all_links().keys().map(|l| l.as_str()).collect();
        assert_eq!(loosened, links, "{name}");
        for (link, kind) in base.all_links() {
            if book.all_links().get(link) != Some(kind) {
                different_links.push((name.as_str(), link.as_str()));
            }
        }
        // The description of a book is no rule: it is told apart from the two.
        if book.description() != base.description() {
            different_descriptions.push(name.as_str());
        }
    }
    assert_eq!(
        different_links,
        [("decision", "serves"), ("verification", "checks")]
    );
    assert_eq!(different_descriptions, ["verification"]);

    // The two rules: a requirement no decision serves is listed, not failed, and a
    // verification may check no decision; every other thing of the two links is the
    // sample's.
    let serves = |schema: &Schema| {
        schema
            .book("decision")
            .unwrap()
            .links()
            .get("serves")
            .unwrap()
            .clone()
    };
    assert_eq!(
        serves(&sample).cover.as_ref().map(BookCover::severity),
        Some(CoverSeverity::Error)
    );
    assert_eq!(
        serves(&qa_first).cover.as_ref().map(BookCover::severity),
        Some(CoverSeverity::Warn)
    );
    let mut tightened = serves(&qa_first);
    tightened.cover = serves(&sample).cover;
    assert_eq!(tightened, serves(&sample));

    let checks = |schema: &Schema| {
        schema
            .book("verification")
            .unwrap()
            .links()
            .get("checks")
            .unwrap()
            .clone()
    };
    assert_eq!(checks(&sample).cardinality, Cardinality::AtLeastOne);
    assert_eq!(checks(&qa_first).cardinality, Cardinality::Many);
    let mut tightened = checks(&qa_first);
    tightened.cardinality = checks(&sample).cardinality;
    assert_eq!(tightened, checks(&sample));
}

/// The words of the `method` of a verification, as a set.
fn method_words(schema: &Schema) -> std::collections::BTreeSet<&str> {
    use whyshelf_core::domain::shelf::schema::FieldType;
    let method = schema
        .book("verification")
        .unwrap()
        .fields()
        .get("method")
        .unwrap();
    let FieldType::Enum(words) = &method.ty else {
        panic!("{method:?}");
    };
    words.iter().map(|word| word.as_str()).collect()
}

#[test]
fn experiment_adds_to_the_sample_only_what_it_declares() {
    let sample = declared(SAMPLE);
    let experiment = declared(EXPERIMENT);
    assert_eq!(book_names(&experiment), book_names(&sample));

    let mut added = Vec::new();
    for (name, base) in sample.books() {
        let book = experiment.book(name.as_str()).unwrap();
        assert_eq!(book.description(), base.description(), "{name}");
        // The links of the sample are all there, as the sample has them.
        for (link, kind) in base.all_links() {
            assert_eq!(book.all_links().get(link), Some(kind), "{name}.{link}");
        }
        for link in book.all_links().keys() {
            if !base.all_links().contains_key(link) {
                added.push((name.as_str(), link.as_str()));
            }
        }
        // The fields are the sample's but for the words of `method`.
        let fields: Vec<&str> = base.fields().keys().map(|f| f.as_str()).collect();
        let kept: Vec<&str> = book.fields().keys().map(|f| f.as_str()).collect();
        assert_eq!(kept, fields, "{name}");
        for (field, decl) in base.fields() {
            if (name.as_str(), field.as_str()) != ("verification", "method") {
                assert_eq!(book.fields().get(field), Some(decl), "{name}.{field}");
            }
        }
    }
    assert_eq!(
        added,
        [
            ("decision", "code"),
            ("verification", "sheet"),
            ("verification", "log"),
            ("verification", "plans"),
        ]
    );

    let mut words = method_words(&sample);
    words.extend(["plan", "result"]);
    assert_eq!(method_words(&experiment), words);
}

#[test]
fn every_part_of_a_variant_is_marked_as_its_template() {
    // The templates with a part of their own: counted from the parts, not listed.
    let variants: Vec<Template> = Template::ALL
        .into_iter()
        .filter(|&template| {
            template
                .parts()
                .unwrap_or_default()
                .iter()
                .any(|&(name, _)| owner(name) == PartOwner::Own(template))
        })
        .collect();
    assert!(!variants.is_empty());
    for template in variants {
        let parts = template.parts().unwrap();
        marks_hold(template, parts).unwrap_or_else(|why| panic!("{}: {why}", template.name()));
    }

    // What is refused: the parts of experiment, written over, each is an Err and
    // names the part at fault.
    let base: Vec<(&str, String)> = Template::Experiment
        .parts()
        .unwrap()
        .iter()
        .map(|&(name, text)| (name, text.to_owned()))
        .collect();
    let judged = |parts: &[(&str, String)]| {
        let parts: Vec<(&str, &str)> = parts.iter().map(|(n, t)| (*n, t.as_str())).collect();
        marks_hold(Template::Experiment, &parts)
    };
    let at = |parts: &[(&str, String)], name: &str| {
        parts.iter().position(|(part, _)| *part == name).unwrap()
    };
    assert_eq!(judged(&base), Ok(()));

    // A key with no mark: the code of a decision, its comment taken out.
    let mut unmarked = base.clone();
    let code = at(&unmarked, "experiment/decision-code");
    unmarked[code].1 = unmarked[code]
        .1
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| format!("{line}\n"))
        .collect();
    assert_ne!(unmarked[code].1, base[code].1);
    let why = judged(&unmarked).unwrap_err();
    assert!(why.contains("experiment/decision-code"), "{why}");

    // A link between the sheet and the log, with no mark.
    let mut between = base.clone();
    let measurement = at(&between, "experiment/verification-measurement");
    let text = between[measurement].1.clone();
    let (first, rest) = text.split_at(text.find("# experiment: a result's record").unwrap());
    between[measurement].1 = first.to_owned();
    between.insert(
        measurement + 1,
        (
            "experiment/verification-between",
            "[[book.link]]\nname = \"between\"\ntarget = \"artifact\"\n".to_owned(),
        ),
    );
    between.insert(
        measurement + 2,
        ("experiment/verification-rest", rest.to_owned()),
    );
    let why = judged(&between).unwrap_err();
    assert!(why.contains("experiment/verification-between"), "{why}");

    // The table that the mark is on is no longer the next: a shared part is put
    // between the comment on the method and its `type`.
    let mut moved = base.clone();
    let required = at(&moved, "verification-method-required");
    let kind = at(&moved, "experiment/verification-method-type");
    assert_eq!(required, kind + 1);
    moved.swap(required, kind);
    let why = judged(&moved).unwrap_err();
    assert!(why.contains("experiment/verification-method-type"), "{why}");

    // A part of another template among them.
    let mut mixed = base.clone();
    let (strange, text) = Template::QaFirst
        .parts()
        .unwrap()
        .iter()
        .copied()
        .find(|&(name, _)| name == "qa-first/verification-checks-count")
        .unwrap();
    mixed.insert(at(&mixed, "tests-lead"), (strange, text.to_owned()));
    let why = judged(&mixed).unwrap_err();
    assert!(why.contains("qa-first"), "{why}");
}

#[tokio::test]
async fn every_template_makes_a_project_that_reads_clean_in_the_form_and_pending() {
    for template in Template::ALL {
        let dir = tempfile::tempdir().unwrap();
        let mut app = ShelfApp::new(project(&dir));
        let request = template.request().unwrap();
        let count = request.docs.len();
        assert_eq!(count, template.docs().len());
        let done = app.init(request).await.unwrap();
        assert_eq!(done.declaration.as_str(), ".whyshelf/books.toml");
        assert_eq!(done.docs.len(), count);
        assert!(done.docs.iter().all(|d| d.unresolved.is_empty()));
        // The declaration is written as it is, comments and all.
        let written = tokio::fs::read_to_string(dir.path().join(".whyshelf/books.toml"))
            .await
            .unwrap();
        assert_eq!(written, template.declaration());
        // The other files too, as they are, so no name a document writes has
        // nothing behind it.
        // Beside them, each book that gets no document has its directory made by an
        // empty keep file, so that the directory outlives its first commit.
        let (keeps, files): (Vec<&str>, Vec<&str>) = done
            .files
            .iter()
            .map(|f| f.as_str())
            .partition(|f| f.ends_with("/.gitkeep"));
        let meant: Vec<&str> = template.files().iter().map(|(path, _)| *path).collect();
        assert_eq!(files, meant);
        for keep in keeps {
            let bytes = tokio::fs::read(dir.path().join(keep)).await.unwrap();
            assert!(bytes.is_empty(), "{template:?} {keep}");
        }
        for (path, text) in template.files() {
            let there = tokio::fs::read_to_string(dir.path().join(path))
                .await
                .unwrap();
            assert_eq!(there, *text, "{template:?} {path}");
        }

        assert_clean(&app.books_check().await.unwrap(), &meant_gaps(template));
        let form = app.fmt_check(&Default::default()).await.unwrap();
        assert!(form.all_in_form(), "{template:?}: {form:?}");
        assert_eq!(form.in_form.len(), count);

        // Nothing is approved: every document is pending.
        let status = app.status().await.unwrap();
        assert_eq!(status.rows.len(), count);
        assert!(status.rows.iter().all(|row| row.decision.is_none()));
    }
}

/// The keys of the documents the links reach from `reference`, upstream.
async fn reached(app: &ShelfApp<Project>, reference: &str) -> Vec<String> {
    let trace = app
        .trace(&reference.parse::<Reference>().unwrap())
        .await
        .unwrap();
    trace
        .upstream
        .iter()
        .filter_map(|edge| match &edge.to {
            UpstreamEnd::Doc(row) => trace.names.key_of(row.id).map(ToString::to_string),
            UpstreamEnd::Unresolved(_) | UpstreamEnd::Artifact(_) => None,
        })
        .collect()
}

#[tokio::test]
async fn the_sample_documents_are_one_chain_with_no_file_named() {
    let request = Template::Sample.request().unwrap();
    let keys: Vec<&str> = request
        .docs
        .iter()
        .map(|d| d.key.as_deref().unwrap())
        .collect();
    assert_eq!(keys, ["F-1", "REQ-1", "DEC-1", "V-1"]);
    let v1 = &request.docs[3];
    assert!(v1.entries.contains(&("method".to_owned(), text("review"))));
    // It names neither a test nor a file: a new project has neither to name.
    assert!(
        v1.items
            .iter()
            .all(|(link, _)| link != "tests" && link != "cases")
    );
    // A list is given an item at a time, as `name+=item`, so its commas are kept.
    assert!(
        request.docs[2]
            .items
            .contains(&("serves".to_owned(), "REQ-1".to_owned()))
    );

    let dir = tempfile::tempdir().unwrap();
    let mut app = ShelfApp::new(project(&dir));
    let Initialized { docs, heads, .. } = app.init(request).await.unwrap();
    // F-1 is stood on by no `depends` link (REQ-1 only grounds on it), V-1 by none.
    let heads: Vec<String> = heads.iter().map(|k| k.form.to_string()).collect();
    assert_eq!(heads, ["F-1", "V-1"]);
    let files: Vec<&str> = docs.iter().map(|d| d.file.as_str()).collect();
    assert_eq!(
        files,
        [
            "books/finding/F-1.md",
            "books/requirement/REQ-1.md",
            "books/decision/DEC-1.md",
            "books/verification/V-1.md"
        ]
    );
    // From V-1, the links reach F-1 through DEC-1 and REQ-1.
    assert_eq!(
        reached(&app, "V-1").await,
        ["decision:DEC-1", "requirement:REQ-1", "finding:F-1"]
    );
}

#[tokio::test]
async fn qa_first_writes_a_verification_that_checks_no_decision_and_takes_another() {
    let request = Template::QaFirst.request().unwrap();
    let keys: Vec<&str> = request
        .docs
        .iter()
        .map(|d| d.key.as_deref().unwrap())
        .collect();
    assert_eq!(keys, ["F-1", "REQ-1", "V-1"]);
    let v1 = &request.docs[2];
    assert!(v1.entries.contains(&("method".to_owned(), text("review"))));
    let given: Vec<&String> = v1
        .items
        .iter()
        .map(|(link, _)| link)
        .chain(v1.entries.iter().map(|(link, _)| link))
        .collect();
    assert!(
        given
            .iter()
            .all(|link| *link != "checks" && *link != "tests")
    );

    let dir = tempfile::tempdir().unwrap();
    let mut app = ShelfApp::new(project(&dir));
    let Initialized { heads, .. } = app.init(request).await.unwrap();
    // No `depends` link stands on any of the three: REQ-1 only grounds on F-1, and
    // V-1 checks nothing yet.
    let heads: Vec<String> = heads.iter().map(|k| k.form.to_string()).collect();
    assert_eq!(heads, ["F-1", "REQ-1", "V-1"]);
    assert_eq!(reached(&app, "REQ-1").await, ["finding:F-1"]);
    assert!(reached(&app, "V-1").await.is_empty());

    // Another verification with no decision is valid there too, and the check stays
    // as it was.
    let made = app
        .new_doc(NewDocRequest {
            row: 1,
            book: BookName::new("verification").unwrap(),
            key: None,
            name: None,
            entries: vec![
                ("title".to_owned(), text("Save twice at once")),
                ("method".to_owned(), text("review")),
            ],
            items: Vec::new(),
            body: String::new(),
        })
        .await
        .unwrap();
    assert_eq!(made.key.form.to_string(), "V-2");
    assert_clean(
        &app.books_check().await.unwrap(),
        &meant_gaps(Template::QaFirst),
    );
}

/// Approve these documents in one run, in this order (each after what it stands on).
async fn approve(app: &mut ShelfApp<Project>, keys: &[&str]) {
    use whyshelf_core::app::shelf::{JudgeRequest, Judgement};
    let requests = keys
        .iter()
        .map(|key| JudgeRequest {
            judgement: Judgement::Approve {
                until: None,
                reason: None,
                again: false,
                amendment: None,
            },
            reference: key.parse().unwrap(),
            by: Default::default(),
        })
        .collect();
    app.judge_all(NonEmptyVec::from_vec(requests).unwrap())
        .await
        .unwrap();
}

/// Where the document of this key stands now.
async fn standing(
    app: &ShelfApp<Project>,
    key: &str,
) -> whyshelf_core::domain::shelf::freshness::StandingKind {
    let report = app.get(&key.parse::<Reference>().unwrap()).await.unwrap();
    report.row.standing.kind()
}

#[tokio::test]
async fn experiment_writes_a_plan_with_its_table_and_takes_a_result_with_no_sheet() {
    use whyshelf_core::domain::shelf::freshness::{FreshnessLevel, StandingKind};
    let request = Template::Experiment.request().unwrap();
    let keys: Vec<&str> = request
        .docs
        .iter()
        .map(|d| d.key.as_deref().unwrap())
        .collect();
    assert_eq!(keys, ["F-1", "REQ-1", "DEC-1", "V-1"]);
    // V-1 is a plan with its table, and no log: the run has not happened.
    let v1 = &request.docs[3];
    assert!(v1.entries.contains(&("method".to_owned(), text("plan"))));
    assert!(
        v1.items
            .contains(&("sheet".to_owned(), "measurements/save-time.csv".to_owned()))
    );
    assert!(v1.items.iter().all(|(link, _)| link != "log"));
    // DEC-1 names no code yet: none is written.
    assert!(request.docs[2].items.iter().all(|(link, _)| link != "code"));

    let dir = tempfile::tempdir().unwrap();
    let mut app = ShelfApp::new(project(&dir));
    let Initialized { heads, .. } = app.init(request).await.unwrap();
    // What `next` approves: F-1 (only grounded on) and V-1, the plan, which stands
    // on DEC-1 and REQ-1.
    let heads: Vec<String> = heads.iter().map(|k| k.form.to_string()).collect();
    assert_eq!(heads, ["F-1", "V-1"]);
    assert_eq!(
        reached(&app, "V-1").await,
        ["decision:DEC-1", "requirement:REQ-1", "finding:F-1"]
    );

    // Approved before the run, the plan, which names no log, holds.
    approve(&mut app, &["F-1", "REQ-1", "DEC-1", "V-1"]).await;
    let fresh = StandingKind::Approved(FreshnessLevel::Fresh);
    assert_eq!(standing(&app, "V-1").await, fresh);

    // After the run: its log, and a result that links the decision, its plan and
    // the log, with no sheet, is valid, and the check stays clean.
    tokio::fs::write(dir.path().join("measurements/run-1.txt"), "1 MB: 0.04 s\n")
        .await
        .unwrap();
    let result = |items: &[(&str, &str)]| NewDocRequest {
        row: 1,
        book: BookName::new("verification").unwrap(),
        key: None,
        name: None,
        entries: vec![
            ("title".to_owned(), text("Result: the four sizes timed")),
            ("method".to_owned(), text("result")),
        ],
        items: items
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
        body: String::new(),
    };
    // One that names no decision is refused: `checks` is required, as in the
    // sample, so no verification checks nothing.
    let refused = app
        .new_doc(result(&[
            ("plans", "V-1"),
            ("log", "measurements/run-1.txt"),
        ]))
        .await
        .unwrap_err();
    assert!(matches!(refused, ShelfError::NewDoc(_)), "{refused:?}");
    let made = app
        .new_doc(result(&[
            ("checks", "DEC-1"),
            ("plans", "V-1"),
            ("log", "measurements/run-1.txt"),
        ]))
        .await
        .unwrap();
    assert_eq!(made.key.form.to_string(), "V-2");
    assert!(made.unresolved.is_empty());
    assert_clean(&app.books_check().await.unwrap(), &[]);
    assert!(
        reached(&app, "V-2")
            .await
            .contains(&"verification:V-1".to_owned())
    );
    approve(&mut app, &["V-2"]).await;
    assert_eq!(standing(&app, "V-2").await, fresh);

    // The table edited after the run: the plan is stale, and the result with it.
    tokio::fs::write(
        dir.path().join("measurements/save-time.csv"),
        "size_mb,saves,slowest_expected_seconds\n1,5,0.5\n",
    )
    .await
    .unwrap();
    let stale = StandingKind::Approved(FreshnessLevel::Stale);
    assert_eq!(standing(&app, "V-1").await, stale);
    assert_eq!(standing(&app, "V-2").await, stale);
}

/// `init` of `template` in a project at `outer/project` whose `link` is a link to
/// `outer/out`: refused, the link named, and nothing written outside the root.
#[cfg(unix)]
async fn refused_through_a_link_out(template: Template, link: &str) {
    let outer = tempfile::tempdir().unwrap();
    let root = outer.path().join("project");
    tokio::fs::create_dir_all(&root).await.unwrap();
    tokio::fs::create_dir_all(outer.path().join("out"))
        .await
        .unwrap();
    tokio::fs::symlink("../out", root.join(link)).await.unwrap();
    let mut app =
        ShelfApp::new(Project::new(&root, Some("tester".to_owned()), None, None).unwrap());
    let error = app.init(template.request().unwrap()).await.unwrap_err();
    let ShelfError::InTheWay { obstacles } = &error else {
        panic!("{template:?}: {error:?}");
    };
    assert!(
        obstacles
            .iter()
            .any(|o| *o == Obstacle::There(link.parse().unwrap())),
        "{template:?}: {obstacles:?}"
    );
    let mut out = tokio::fs::read_dir(outer.path().join("out")).await.unwrap();
    assert!(out.next_entry().await.unwrap().is_none(), "{template:?}");
    assert!(
        tokio::fs::symlink_metadata(root.join(".whyshelf"))
            .await
            .is_err()
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_table_or_a_document_is_never_written_through_a_link_out_of_the_root() {
    // The table of experiment, under `measurements`.
    refused_through_a_link_out(Template::Experiment, "measurements").await;
    // The documents of sample, under `books`.
    refused_through_a_link_out(Template::Sample, "books").await;
}

#[tokio::test]
async fn a_second_init_finds_every_file_in_the_way() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = ShelfApp::new(project(&dir));
    app.init(Template::Sample.request().unwrap()).await.unwrap();
    let error = app
        .init(Template::Sample.request().unwrap())
        .await
        .unwrap_err();
    let ShelfError::InTheWay { obstacles } = &error else {
        panic!("{error:?}");
    };
    // The five paths, and no key: a file at its own path is told once, as a path.
    assert_eq!(obstacles.len(), 5, "{obstacles:?}");
    assert!(obstacles.iter().all(|o| matches!(o, Obstacle::There(_))));
    assert_eq!(
        *obstacles.first(),
        Obstacle::There(".whyshelf/books.toml".parse().unwrap())
    );
    // A minimal one over a sample finds the declaration alone in the way.
    let error = app
        .init(Template::Minimal.request().unwrap())
        .await
        .unwrap_err();
    assert!(
        error
            .to_string()
            .starts_with(".whyshelf/books.toml is already")
    );
    // A qa-first one over a sample finds its four paths, the declaration first.
    let error = app
        .init(Template::QaFirst.request().unwrap())
        .await
        .unwrap_err();
    let ShelfError::InTheWay { obstacles } = &error else {
        panic!("{error:?}");
    };
    assert_eq!(obstacles.len(), 4, "{obstacles:?}");
    // An experiment over a sample finds five: the declaration and the four
    // documents (the table is not there).
    let error = app
        .init(Template::Experiment.request().unwrap())
        .await
        .unwrap_err();
    let ShelfError::InTheWay { obstacles } = &error else {
        panic!("{error:?}");
    };
    assert_eq!(obstacles.len(), 5, "{obstacles:?}");
    assert!(
        !obstacles
            .iter()
            .any(|o| *o == Obstacle::There("measurements/save-time.csv".parse().unwrap()))
    );
    // Over an experiment, the table is in the way too.
    let dir = tempfile::tempdir().unwrap();
    let mut app = ShelfApp::new(project(&dir));
    app.init(Template::Experiment.request().unwrap())
        .await
        .unwrap();
    let error = app
        .init(Template::Experiment.request().unwrap())
        .await
        .unwrap_err();
    let ShelfError::InTheWay { obstacles } = &error else {
        panic!("{error:?}");
    };
    assert_eq!(obstacles.len(), 6, "{obstacles:?}");
    assert_eq!(
        obstacles.iter().nth(1),
        Some(&Obstacle::There(
            "measurements/save-time.csv".parse().unwrap()
        ))
    );
}

#[test]
fn a_template_of_a_document_that_cannot_be_read_is_an_error() {
    assert!(matches!(
        doc_request(1, "finding", "F-1.md", "no front matter"),
        Err(TemplateError::Unread { .. })
    ));
    assert!(matches!(
        doc_request(1, "finding", "F-1.md", "---\ntitle: \"t\"\n---\n"),
        Err(TemplateError::NoKey { .. })
    ));
    let made = doc_request(
        7,
        "finding",
        "F-1.md",
        "---\nkey: \"F-1\"\nn: 3\nyes: true\n---\nBody.\n",
    )
    .unwrap();
    assert_eq!(made.row, 7);
    assert_eq!(made.name, None);
    assert_eq!(made.key.as_deref(), Some("F-1"));
    assert_eq!(made.body, "Body.\n");
    assert!(made.entries.contains(&("n".to_owned(), text("3"))));
    assert!(made.entries.contains(&("yes".to_owned(), text("true"))));
}

#[test]
fn a_template_that_writes_no_value_gives_it_as_it_was_read_and_decides_nothing() {
    let made = doc_request(
        1,
        "finding",
        "F-1.md",
        "---\nkey: \"F-1\"\nsource:\nother: null\nnone: \"\"\n---\n",
    )
    .unwrap();
    assert!(
        made.entries
            .contains(&("source".to_owned(), EntryInput::Null))
    );
    assert!(
        made.entries
            .contains(&("other".to_owned(), EntryInput::Null))
    );
    // A text that is empty is a text, given as it is.
    assert!(made.entries.contains(&("none".to_owned(), text(""))));
}

#[test]
fn the_title_of_every_template_is_a_line() {
    for (name, text) in [
        ("minimal", MINIMAL),
        ("sample", SAMPLE),
        ("experiment", EXPERIMENT),
        ("qa-first", QA_FIRST),
    ] {
        let schema = declared(text);
        for book in schema.books().values() {
            let title = book
                .fields()
                .get("title")
                .unwrap_or_else(|| panic!("{name}: the book `{}` declares a title", book.name()));
            assert_eq!(
                title.ty,
                whyshelf_core::domain::shelf::schema::FieldType::Scalar(
                    whyshelf_core::domain::shelf::schema::ScalarType::Line
                ),
                "{name}: {}",
                book.name()
            );
        }
    }
}

#[test]
fn the_comment_on_the_links_to_tests_names_the_preset_of_each_language_it_reads() {
    // The one text of the links of every template that has them.
    for preset in ["test", "js-test", "py-test"] {
        assert!(
            VERIFICATION_TESTS.contains(&format!("preset = \"{preset}\"")),
            "{preset}"
        );
        // And each is a preset the adapters offer, as the declaration is checked.
        let dir = tempfile::tempdir().unwrap();
        assert!(
            project(&dir)
                .artifacts()
                .presets()
                .keys()
                .any(|name| name.as_str() == preset),
            "{preset}"
        );
    }
}

/// An entry given as a text, as the templates give every scalar.
fn text(value: &str) -> EntryInput {
    EntryInput::Text(value.to_owned())
}
