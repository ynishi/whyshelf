//! The rules R1 to R7 of [`super`] on values, and on the release pull requests that
//! showed the fault: #439 (the title right, the body of the patch) and #492 (both of the
//! patch).

use super::{
    Corrected, Mismatch, NotCorrected, Pull, Release, Verdict, corrected, crate_version, verdict_of,
};
use crate::shipped::release_labels;

fn release(text: &str) -> Release {
    text.parse().expect("a release")
}

fn labels() -> Vec<String> {
    vec!["release".to_owned()]
}

fn pull_with(title: &str, body: &str, names: &[&str]) -> Pull {
    let labels: Vec<serde_json::Value> = names
        .iter()
        .map(|name| serde_json::json!({ "name": name }))
        .collect();
    let json = serde_json::json!({ "title": title, "body": body, "labels": labels });
    Pull::read(&json.to_string()).expect("a pull request")
}

fn pull(title: &str, body: &str) -> Pull {
    pull_with(title, body, &["release"])
}

/// A body in the form release-plz writes, with a character of several bytes before the
/// version lines, since they are written by byte position.
fn body_of(old: &str, new: &str) -> String {
    format!(
        "\n\n\n## ✨ New release\n\n* `whyshelf-core`: {old} -> {new}\n* `whyshelf-infra`: {old} -> {new}\n* `whyshelf`: {old} -> {new}\n\n<details><summary><i><b>Changelog</b></i></summary><p>\n\n</p></details>\n"
    )
}

fn verdict(pull: &Pull) -> Verdict {
    verdict_of(pull, &labels(), release("0.7.0"))
}

fn differs(pull: &Pull) -> Vec<Mismatch> {
    match verdict(pull) {
        Verdict::Differs { first, rest } => std::iter::once(first).chain(rest).collect(),
        other => panic!("expected a difference, got {other:?}"),
    }
}

fn fixed(pull: &Pull) -> Corrected {
    corrected(pull, &labels(), release("0.7.0")).expect("corrected")
}

fn crate_found(name: &str, found: &str) -> Mismatch {
    Mismatch::Crate {
        name: name.to_owned(),
        found: found.to_owned(),
        expected: release("0.7.0"),
    }
}

// R1

#[test]
fn a_pull_request_with_no_release_label_is_not_compared() {
    let pull = pull_with("feat: other", "nothing", &[]);
    assert_eq!(verdict(&pull), Verdict::NotARelease);
    assert_eq!(
        corrected(&pull, &labels(), release("0.7.0")),
        Err(NotCorrected::NotARelease)
    );
}

#[test]
fn another_label_alone_is_not_a_release() {
    let pull = pull_with(
        "chore: release v0.6.1",
        &body_of("0.6.0", "0.6.1"),
        &["docs"],
    );
    assert_eq!(verdict(&pull), Verdict::NotARelease);
}

#[test]
fn the_release_label_makes_it_compared() {
    let pull = pull_with(
        "chore: release v0.6.1",
        &body_of("0.6.0", "0.6.1"),
        &["docs", "release"],
    );
    assert!(matches!(verdict(&pull), Verdict::Differs { .. }));
}

#[test]
fn the_labels_are_those_of_the_release_configuration() {
    let release_labels = release_labels();
    let pull = pull_with(
        "chore: release v0.7.0",
        &body_of("0.6.0", "0.7.0"),
        &["release"],
    );
    assert_eq!(
        verdict_of(&pull, &release_labels, release("0.7.0")),
        Verdict::Matches
    );
    let other = pull_with("chore: release v0.6.1", &body_of("0.6.0", "0.6.1"), &[]);
    assert_eq!(
        verdict_of(&other, &release_labels, release("0.7.0")),
        Verdict::NotARelease
    );
}

#[test]
fn only_the_labels_given_tell_a_release() {
    let given = vec!["ship".to_owned()];
    let body = body_of("0.6.0", "0.6.1");
    let ship = pull_with("chore: release v0.6.1", &body, &["ship"]);
    assert!(matches!(
        verdict_of(&ship, &given, release("0.7.0")),
        Verdict::Differs { .. }
    ));
    let other = pull_with("chore: release v0.6.1", &body, &["release"]);
    assert_eq!(
        verdict_of(&other, &given, release("0.7.0")),
        Verdict::NotARelease
    );
}

#[test]
fn the_crate_version_is_that_of_the_package() {
    assert_eq!(crate_version().to_string(), env!("CARGO_PKG_VERSION"));
}

#[test]
fn an_answer_that_is_no_pull_request_is_unreadable() {
    assert!(Pull::read("not json").is_err());
    assert!(Pull::read(r#"{"body":"x"}"#).is_err());
}

#[test]
fn a_null_body_reads_as_empty() {
    let pull = Pull::read(r#"{"title":"t","body":null,"labels":[{"name":"release"}]}"#)
        .expect("a pull request");
    assert_eq!(
        differs(&pull),
        vec![
            Mismatch::Title {
                found: "t".to_owned(),
                expected: "chore: release v0.7.0".to_owned(),
            },
            Mismatch::NoVersions,
        ]
    );
}

// R2

#[test]
fn a_title_and_a_body_of_the_version_match() {
    let pull = pull("chore: release v0.7.0", &body_of("0.6.0", "0.7.0"));
    assert_eq!(verdict(&pull), Verdict::Matches);
}

#[test]
fn a_title_of_another_version_differs() {
    let pull = pull("chore: release v0.6.1", &body_of("0.6.0", "0.7.0"));
    assert_eq!(
        differs(&pull),
        vec![Mismatch::Title {
            found: "chore: release v0.6.1".to_owned(),
            expected: "chore: release v0.7.0".to_owned(),
        }]
    );
}

#[test]
fn a_title_with_other_words_differs() {
    for title in [
        "chore: release v0.7.0 now",
        "Re: chore: release v0.7.0",
        " chore: release v0.7.0",
    ] {
        let pull = pull(title, &body_of("0.6.0", "0.7.0"));
        assert_eq!(differs(&pull).len(), 1, "{title:?}");
    }
}

// R3

#[test]
fn every_crate_of_the_body_is_compared() {
    let all = pull("chore: release v0.7.0", &body_of("0.6.0", "0.6.1"));
    assert_eq!(
        differs(&all),
        vec![
            crate_found("whyshelf-core", "0.6.1"),
            crate_found("whyshelf-infra", "0.6.1"),
            crate_found("whyshelf", "0.6.1"),
        ]
    );
    let body = body_of("0.6.0", "0.7.0").replace(
        "* `whyshelf-infra`: 0.6.0 -> 0.7.0",
        "* `whyshelf-infra`: 0.6.0 -> 0.6.1",
    );
    let one = pull("chore: release v0.7.0", &body);
    assert_eq!(differs(&one), vec![crate_found("whyshelf-infra", "0.6.1")]);
}

#[test]
fn a_line_with_no_old_version_is_read() {
    let ok = pull("chore: release v0.7.0", "* `whyshelf`: 0.7.0\n");
    assert_eq!(verdict(&ok), Verdict::Matches);
    let old = pull("chore: release v0.7.0", "* `whyshelf`: 0.6.1\n");
    assert_eq!(differs(&old), vec![crate_found("whyshelf", "0.6.1")]);
}

#[test]
fn words_after_the_new_version_are_ignored() {
    let pull = pull(
        "chore: release v0.7.0",
        "* `whyshelf`: 0.6.0 -> 0.7.0 (minor)\n",
    );
    assert_eq!(verdict(&pull), Verdict::Matches);
}

#[test]
fn a_new_version_that_is_no_release_differs() {
    let pull = pull("chore: release v0.7.0", "* `whyshelf`: 0.6.0 -> v0.7.0\n");
    assert_eq!(differs(&pull), vec![crate_found("whyshelf", "v0.7.0")]);
}

#[test]
fn a_line_that_gives_no_version_is_not_a_version_line() {
    let body = "* `whyshelf`: old_name -> new_name\n\
                * `whyshelf`: 1.5 times faster\n\
                * `whyshelf`: see the notes\n\
                * `whyshelf`: 3\n\
                * `whyshelf`: 0.7.0\n";
    let pull = pull("chore: release v0.7.0", body);
    assert_eq!(verdict(&pull), Verdict::Matches);
    assert_eq!(fixed(&pull).body, body);
}

#[test]
fn a_line_inside_the_details_is_not_read() {
    let body = format!(
        "{}\n* `whyshelf`: 0.1.0 -> 0.2.0\n",
        body_of("0.6.0", "0.7.0")
    );
    let pull = pull("chore: release v0.7.0", &body);
    assert_eq!(verdict(&pull), Verdict::Matches);
    assert_eq!(fixed(&pull).body, body);
}

// R4

#[test]
fn a_release_pull_request_with_no_version_line_differs() {
    for body in ["", "no versions here\n", "* `whyshelf`: see the notes\n"] {
        let pull = pull("chore: release v0.7.0", body);
        assert_eq!(differs(&pull), vec![Mismatch::NoVersions], "{body:?}");
        assert_eq!(
            corrected(&pull, &labels(), release("0.7.0")),
            Err(NotCorrected::NoVersions)
        );
    }
}

#[test]
fn a_body_that_lost_only_its_version_lines_differs() {
    let body = "## Release\n\n<details><summary>Changelog</summary>\n* `whyshelf`: 0.6.0 -> 0.7.0\n</details>\n";
    let pull = pull("chore: release v0.7.0", body);
    assert_eq!(differs(&pull), vec![Mismatch::NoVersions]);
}

// R5

#[test]
fn the_title_of_439_is_right_and_its_body_is_written() {
    let pull = pull("chore: release v0.7.0", &body_of("0.5.0", "0.5.1"));
    assert_eq!(differs(&pull).len(), 3);
    let fixed = fixed(&pull);
    assert_eq!(fixed.title, "chore: release v0.7.0");
    assert_eq!(fixed.body, body_of("0.5.0", "0.7.0"));
}

#[test]
fn the_title_and_the_body_of_492_are_written() {
    let pull = pull("chore: release v0.6.1", &body_of("0.6.0", "0.6.1"));
    let fixed = fixed(&pull);
    assert_eq!(fixed.title, "chore: release v0.7.0");
    assert_eq!(fixed.body, body_of("0.6.0", "0.7.0"));
}

#[test]
fn the_old_versions_and_the_other_characters_stay() {
    let body = "intro 0.1.0 text\n* `a`: 0.5.0 -> 0.6.1 (x)\n* `b`: 0.6.1\nend 0.6.1\n";
    let fixed = fixed(&pull("t", body));
    assert_eq!(
        fixed.body,
        "intro 0.1.0 text\n* `a`: 0.5.0 -> 0.7.0 (x)\n* `b`: 0.7.0\nend 0.6.1\n"
    );
}

#[test]
fn the_line_ends_of_a_body_edited_on_github_stay() {
    let body = body_of("0.6.0", "0.6.1").replace('\n', "\r\n");
    let pull = pull("chore: release v0.6.1", &body);
    let fixed = fixed(&pull);
    assert_eq!(fixed.body, body_of("0.6.0", "0.7.0").replace('\n', "\r\n"));
    assert_eq!(differs(&pull).len(), 4);
}

#[test]
fn a_new_version_that_is_missing_is_written() {
    let fixed = fixed(&pull("t", "* `whyshelf`: 0.6.0 -> \n"));
    assert_eq!(fixed.body, "* `whyshelf`: 0.6.0 -> 0.7.0\n");
}

#[test]
fn an_arrow_that_lost_a_space_keeps_its_old_version() {
    for (body, found, written) in [
        (
            "* `whyshelf`: 0.6.0 ->0.6.1\n",
            "0.6.1",
            "* `whyshelf`: 0.6.0 ->0.7.0\n",
        ),
        (
            "* `whyshelf`: 0.6.0-> 0.6.1\n",
            "0.6.1",
            "* `whyshelf`: 0.6.0-> 0.7.0\n",
        ),
        (
            "* `whyshelf`: 0.6.0 ->\n",
            "",
            "* `whyshelf`: 0.6.0 ->0.7.0\n",
        ),
    ] {
        let pull = pull("chore: release v0.7.0", body);
        assert_eq!(
            differs(&pull),
            vec![crate_found("whyshelf", found)],
            "{body:?}"
        );
        assert_eq!(fixed(&pull).body, written);
    }
}

// R6

#[test]
fn what_is_written_matches_and_is_written_again_as_it_is() {
    let bodies = [
        body_of("0.5.0", "0.5.1"),
        body_of("0.6.0", "0.6.1"),
        body_of("0.6.0", "0.7.0"),
        body_of("0.6.0", "0.6.1").replace('\n', "\r\n"),
        "* `whyshelf`: 0.6.1\n".to_owned(),
        "* `whyshelf`: 0.6.0 -> v0.6.1 (note)\n".to_owned(),
        "* `whyshelf`: 0.6.0 -> \n".to_owned(),
    ];
    for body in bodies {
        let once = fixed(&pull("chore: release v0.1.0", &body));
        let again_pull = pull(&once.title, &once.body);
        assert_eq!(verdict(&again_pull), Verdict::Matches, "{body:?}");
        assert_eq!(fixed(&again_pull), once, "{body:?}");
    }
}

// R7

#[test]
fn a_title_with_a_command_is_quoted_on_one_line() {
    let pull = pull(
        "::error::stop\n::set-output name=x::y",
        &body_of("0.6.0", "0.7.0"),
    );
    let text = differs(&pull)[0].to_string();
    assert_eq!(text.lines().count(), 1);
    assert!(!text.starts_with("::"));
    assert!(text.contains(r#""::error::stop\n::set-output name=x::y""#));
}

#[test]
fn a_new_version_with_a_command_is_quoted_on_one_line() {
    let pull = pull(
        "chore: release v0.7.0",
        "* `whyshelf`: 0.6.0 -> ::error::x\n",
    );
    let text = differs(&pull)[0].to_string();
    assert_eq!(text.lines().count(), 1);
    assert!(text.contains(r#""::error::x""#));
}
