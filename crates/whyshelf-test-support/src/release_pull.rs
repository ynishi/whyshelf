//! The title and the body of a release pull request, held to the version of the crates.
//!
//! release-plz writes the version into the title and into the body when it opens the pull
//! request, and bumps the patch. A person who sets another version in the files does not
//! change either, so the pull request a person reads before the merge, and the one the
//! approval of the publishing sees, would name a version the crates do not have
//! (CONTRIBUTING.md, "Releases"). This module is the one rule for that, used by the check
//! `release-names` and by the command that writes both (`just release-pr-names`); the
//! example `release_pull` is its only I/O.
//!
//! ```text
//! title   chore: release v<version>
//! body    * `<crate>`: <old> -> <new>      one line per crate, before the first <details
//!         * `<crate>`: <new>               the same with no old version
//! ```
//!
//! - R1: `Pull::is_release` alone decides whether a pull request is compared: it
//!   carries one of the labels release-plz puts on its pull request (`pr_labels` of the
//!   release configuration, [`crate::shipped::release_labels`]). A pull request that
//!   does not is [`Verdict::NotARelease`]. The branch name is not read: DEC-117 refused
//!   it. A person who takes the label off a pull request is not stopped; this guards
//!   against a version forgotten, not against one that is hidden.
//! - R2: the title is `chore: release v<version>`, whole.
//! - R3: a version line is a line before the first `<details` that is
//!   ``* `<crate>`: <old> -> <new>`` or ``* `<crate>`: <new>``. With `->`, spaces
//!   around it or not, the text left of it must read as `x.y.z`, and the word right of it
//!   is the new version, always (so `0.6.0 -> v0.7.1` differs, and one that is missing
//!   too). Without `->` the first word must read as `x.y.z` and is the new version. Any
//!   other line (a note a person added, `old_name -> new_name`) is not a version line,
//!   and is neither compared nor written. Words after the new version are ignored.
//! - R4: a release pull request with no version line differs.
//! - R5: [`corrected`] changes the whole title and the new version of each version line,
//!   and nothing else: the old versions, the other characters and the line ends (a body
//!   edited on GitHub has CRLF) stay.
//! - R6: what [`corrected`] gives is always [`Verdict::Matches`], and correcting it again
//!   changes nothing.
//! - R7: the text of a title or a body is quoted with `{:?}` in every message, and never
//!   starts a line, so that a log does not read it as a command of the workflow.

use std::fmt;

use serde::{Deserialize, Deserializer};

use crate::shipped::{Label, Release, carries_one_of, package_version};

/// The version of the crates. It calls [`crate::shipped`]'s reading of the package
/// version, the one place that reads it.
#[track_caller]
pub fn crate_version() -> Release {
    package_version()
}

/// An open pull request, as far as this check reads it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Pull {
    title: String,
    #[serde(default, deserialize_with = "text_or_empty")]
    body: String,
    #[serde(default)]
    labels: Vec<Label>,
}

fn text_or_empty<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    Ok(Option::<String>::deserialize(deserializer)?.unwrap_or_default())
}

/// The answer of `gh` that cannot be read as a [`Pull`]. It holds the sentence of the
/// reader's error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unreadable(String);

impl fmt::Display for Unreadable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the pull request cannot be read: {}", self.0)
    }
}

impl std::error::Error for Unreadable {}

impl Pull {
    /// The pull request of the answer of `gh pr view --json title,body,labels`.
    pub fn read(json: &str) -> Result<Self, Unreadable> {
        serde_json::from_str(json).map_err(|error| Unreadable(error.to_string()))
    }

    /// Whether it is a release pull request (R1): it carries one of `release_labels`.
    /// The only place that decides whether the title and the body are compared.
    fn is_release(&self, release_labels: &[String]) -> bool {
        carries_one_of(&self.labels, release_labels)
    }
}

/// One way the title or the body differs from the version of the crates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mismatch {
    /// The title is not the one of the version.
    Title {
        /// The title the pull request has.
        found: String,
        /// The title of the version.
        expected: String,
    },
    /// A version line names another new version.
    Crate {
        /// The crate of the line.
        name: String,
        /// The word where the new version is.
        found: String,
        /// The version of the crates.
        expected: Release,
    },
    /// The body has no version line.
    NoVersions,
}

impl fmt::Display for Mismatch {
    /// A sentence; the text of the pull request is quoted (R7).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Title { found, expected } => {
                write!(f, "the title is {found:?}, expected {expected:?}")
            }
            Self::Crate {
                name,
                found,
                expected,
            } => write!(
                f,
                "the body gives the crate {name:?} the new version {found:?}, expected {expected:?}",
                expected = expected.to_string()
            ),
            Self::NoVersions => f.write_str(
                "the body has no line of the form \"* `crate`: old -> new\", so no version can be compared",
            ),
        }
    }
}

/// What a comparison found: not made, equal, or different.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// The pull request is not a release pull request, so nothing was compared (R1).
    NotARelease,
    /// The title and every version line name the version.
    Matches,
    /// Every difference; there is never none.
    Differs {
        /// The first difference.
        first: Mismatch,
        /// The others.
        rest: Vec<Mismatch>,
    },
}

/// The title of the pull request that raises the crates to `version`.
fn title_of(version: Release) -> String {
    format!("chore: release v{version}")
}

/// What stands between the old version and the new one in a version line.
const ARROW: &str = "->";

/// A version line: the crate it names and where its new version is in the body.
struct VersionLine<'a> {
    name: &'a str,
    /// The word of the new version, which may be empty.
    found: &'a str,
    /// The byte range of `found` in the body.
    start: usize,
    end: usize,
}

/// The version lines of `body` (R3).
fn version_lines(body: &str) -> Vec<VersionLine<'_>> {
    let head = &body[..body.find("<details").unwrap_or(body.len())];
    let mut lines = Vec::new();
    let mut offset = 0;
    for raw in head.split_inclusive('\n') {
        let content = raw.trim_end_matches(['\n', '\r']);
        if let Some(line) = version_line(content, offset) {
            lines.push(line);
        }
        offset += raw.len();
    }
    lines
}

/// The version line `content` is, which starts at `base` of the body.
fn version_line(content: &str, base: usize) -> Option<VersionLine<'_>> {
    let rest = content.strip_prefix("* `")?;
    let name_end = rest.find('`')?;
    let name = &rest[..name_end];
    let after = rest[name_end + 1..].strip_prefix(": ")?;
    let after_at = content.len() - after.len();
    // The arrow is found with or without its spaces: taken for a line with no arrow, a
    // line that lost one would have its old version read, and written, as the new one.
    let word_from = match after.find(ARROW) {
        Some(arrow) => {
            after[..arrow].trim().parse::<Release>().ok()?;
            arrow + ARROW.len()
        }
        None => {
            let first = after.split_whitespace().next()?;
            first.parse::<Release>().ok()?;
            0
        }
    };
    let tail = &after[word_from..];
    let skipped = tail.len() - tail.trim_start().len();
    let word = tail.split_whitespace().next().unwrap_or("");
    let start = after_at + word_from + skipped;
    let found = &content[start..start + word.len()];
    Some(VersionLine {
        name,
        found,
        start: base + start,
        end: base + start + word.len(),
    })
}

/// Compares the title and the body of `pull` with `version` (R1 to R4).
pub fn verdict_of(pull: &Pull, release_labels: &[String], version: Release) -> Verdict {
    if !pull.is_release(release_labels) {
        return Verdict::NotARelease;
    }
    let mut found = Vec::new();
    let expected = title_of(version);
    if pull.title != expected {
        found.push(Mismatch::Title {
            found: pull.title.clone(),
            expected,
        });
    }
    let lines = version_lines(&pull.body);
    if lines.is_empty() {
        found.push(Mismatch::NoVersions);
    }
    let text = version.to_string();
    for line in lines {
        if line.found != text {
            found.push(Mismatch::Crate {
                name: line.name.to_owned(),
                found: line.found.to_owned(),
                expected: version,
            });
        }
    }
    let mut found = found.into_iter();
    match found.next() {
        None => Verdict::Matches,
        Some(first) => Verdict::Differs {
            first,
            rest: found.collect(),
        },
    }
}

/// A title and a body written for a version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Corrected {
    /// The title.
    pub title: String,
    /// The body.
    pub body: String,
}

/// Why no title and body can be written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotCorrected {
    /// The pull request is not a release pull request (R1).
    NotARelease,
    /// The body has no version line to write a version into (R4).
    NoVersions,
}

impl fmt::Display for NotCorrected {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotARelease => f.write_str("the pull request is not a release pull request"),
            Self::NoVersions => f.write_str(
                "the body has no line of the form \"* `crate`: old -> new\", so no version can be written",
            ),
        }
    }
}

impl std::error::Error for NotCorrected {}

/// The title and the body of `pull` written for `version` (R5, R6).
pub fn corrected(
    pull: &Pull,
    release_labels: &[String],
    version: Release,
) -> Result<Corrected, NotCorrected> {
    if !pull.is_release(release_labels) {
        return Err(NotCorrected::NotARelease);
    }
    let lines = version_lines(&pull.body);
    if lines.is_empty() {
        return Err(NotCorrected::NoVersions);
    }
    let text = version.to_string();
    let mut body = String::with_capacity(pull.body.len());
    let mut copied = 0;
    for line in &lines {
        body.push_str(&pull.body[copied..line.start]);
        body.push_str(&text);
        copied = line.end;
    }
    body.push_str(&pull.body[copied..]);
    Ok(Corrected {
        title: title_of(version),
        body,
    })
}

#[cfg(test)]
mod tests;
