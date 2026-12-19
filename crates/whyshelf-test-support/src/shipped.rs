//! The golden rows a release shipped, held to a record in the repository, so that a row
//! of an interpretation version a release shipped is never edited or deleted
//! (CONTRIBUTING.md, "Interpretations and the form of records").
//!
//! Each owner of an interpretation keeps a golden table, `(version, fixture, what it
//! expects)`, in its tests. Its golden test checks the rows of the current version
//! against what the code makes, so a row edited together with the code passes it. This
//! module holds each owner's rows to what a release recorded of them:
//!
//! ```text
//! shipped/<owner>.toml   held_by = "<source file of the owner's test>", then the owner's
//!                        rows a release shipped ([[row]] version, fixture, expects)
//! shipped/release.toml   release = "x.y.z": the last workspace version whose rows were recorded
//! ```
//!
//! An owner's file carries no stamp: one that holds no row says that no release recorded
//! the owner's rows, and nothing else. An owner that has no file adds it with no row in
//! the change that adds its table (a new owner, or one that shipped before it had a
//! table, whose rows the next release records); a missing file fails. The stamp is one
//! file for the whole directory, written only by the recording run, so it moves in the
//! same pull request as the workspace version.
//!
//! A record and its owner's test are tied by `held_by`: the test holds the record only
//! from that source file ([`holder_of`]), and a record whose source file is gone, or
//! calls [`hold_shipped`] fewer times than records name it, fails ([`hold_orphans`],
//! [`orphans_of`]). A recording run marks each owner whose test ran, and writes the stamp
//! only when every owner's test did ([`RUN`], [`unrun_of`]), so a filter that matches
//! no test, or misses one, records nothing.
//!
//! # The acts
//!
//! What a run does is its [`Act`], decided by [`act_of`] alone:
//!
//! | Act | Owner's rows ([`hold_shipped`], [`rows_of`]) | The stamp ([`hold_release`], [`release_of`]) | The base ([`hold_base`], [`base_of`]) |
//! | --- | --- | --- | --- |
//! | [`Act::Compare`]: every run that is not a release pull request's | a recorded row changed or gone fails; a row not recorded is free | a package version other than the stamp fails | a pull request's run holds the directory to its base's; see [The base](#the-base) |
//! | [`Act::Complete`]: a pull request that carries a release label | as `Compare`, and a row not recorded fails | as `Compare` | nothing compared |
//! | [`Act::Record`]: `just record-shipped` | adds every row not recorded, only while the package version is newer than the stamp, and never changes or removes a recorded row | writes the package version | nothing compared |
//!
//! The variable [`VARIABLE`] asks for an act by hand (`record` or `complete`). With none,
//! a pull request whose labels hold one of the labels the release configuration gives
//! release-plz (`pr_labels` of `release-plz.toml`, the one place the label is written)
//! is `Complete`, and every other run, a local one included, is `Compare`. The event is
//! the payload GitHub names in `GITHUB_EVENT_PATH` for every step of a job.
//!
//! The recording run, `just record-shipped`, runs every owner's test and then the
//! stamp's, so every owner reads the same stamp, and stops on the first failure, so no
//! stamp is written over an owner whose rows were not recorded. It names the run in
//! [`RUN`], which a recording act needs.
//!
//! # The base
//!
//! Recording is legal wherever the package version is ahead of the stamp, so a branch
//! that moves the version and records would pass the acts above. In a run of the act
//! `Compare` that has a base, [`hold_base`] holds the directory to the base's: the
//! stamp is the same, an owner on both sides has the same rows (a set, by version and
//! fixture, with what each expects; `held_by` may change), and a file of an owner may
//! be added, or go, only while it holds no row ([`moves_of`]). The stamp must be the
//! package version, so neither the stamp, nor the record, nor the version moves outside
//! a release pull request.
//!
//! The base is a full object name in [`BASE`] ([`Revision`]). The workflow `check`
//! passes the base the root action's step `base` finds (the first parent of the merge
//! GitHub checks out), and passes it empty when that step finds none. Whether a run
//! compares, and against what, is decided by [`base_of`] alone, before the variable is
//! read:
//!
//! | Act | Event | The base |
//! | --- | --- | --- |
//! | `Complete` or `Record` | any | not compared, the variable not read |
//! | `Compare` | a pull request | compared; no base, or none of a full object name, is refused |
//! | `Compare` | no pull request, `ref` the default branch (`refs/heads/` and `repository.default_branch`) | not compared, the variable not read |
//! | `Compare` | no pull request, any other `ref` (a branch, a tag), or no `ref` or no default branch | refused: a branch is checked by its pull request's run |
//! | `Compare` | none (a local run) | compared when the variable is set and not empty; not compared otherwise |
//!
//! So `just check`, `just pre-push` and the release procedure's
//! `WHYSHELF_SHIPPED=complete just check` compare nothing locally. To compare before a
//! push, against the point the branch left `main`, run
//! `WHYSHELF_SHIPPED_BASE="$(git merge-base origin/main HEAD)" just check`.
//!
//! Which files of the directory are records is [`records_of`], the one place of the
//! rule; [`shelf_of`] adds the stamp to them. Only [`hold_base`] reads through
//! `shelf_of`, as it compares the stamp; [`hold_orphans`] and [`hold_release`] read the
//! records through `records_of`, so a missing or unreadable stamp keeps their own
//! answers. The files are listed and read by [`tree_entries`] from the work tree and by
//! [`revision_entries`] from a revision, through Git.
//!
//! An owner that has rows is renamed or retired in an ordinary pull request: its record
//! stays, held by a test of its recorded rows, and a new name adds its file with no row
//! (CONTRIBUTING.md, "Interpretations and the form of records").

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io::ErrorKind;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::str::FromStr;

use serde::Deserialize;

/// The variable that asks for an act by hand: `record` ([`Act::Record`]) or `complete`
/// ([`Act::Complete`]). Any other value is refused.
pub const VARIABLE: &str = "WHYSHELF_SHIPPED";

/// The variable that names the base a run of the act `Compare` holds the directory to:
/// a full object name ([`Revision`]). Whether it is read at all is [`base_of`]'s.
pub const BASE: &str = "WHYSHELF_SHIPPED_BASE";

/// The directory of the records, at the root of the workspace.
const DIR: &str = "shipped";

/// The stem of the file of the stamp, which no owner may take.
const STAMP: &str = "release";

/// The file of the release configuration, at the root of the workspace.
const RELEASE_CONFIGURATION: &str = "release-plz.toml";

/// A value that does not have the shape of what it was given as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotOfShape(String);

impl fmt::Display for NotOfShape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for NotOfShape {}

/// The name of an owner of an interpretation, which is the stem of its record's file:
/// lowercase ASCII letters, digits and `-`, not starting with `-`, and not the stem of
/// the stamp. A space passes its space constant; the domain passes the name its golden
/// test uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnerName(&'static str);

impl OwnerName {
    /// The name, or why it cannot name a file of the records.
    pub fn new(name: &'static str) -> Result<Self, NotOfShape> {
        let shaped = !name.is_empty()
            && !name.starts_with('-')
            && name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if !shaped {
            return Err(NotOfShape(format!(
                "{name:?} is no owner's name: lowercase letters, digits and '-', not first"
            )));
        }
        if name == STAMP {
            return Err(NotOfShape(format!(
                "{name:?} is the name of the stamp's file, not an owner's"
            )));
        }
        Ok(Self(name))
    }

    /// The name as written.
    pub fn as_str(&self) -> &'static str {
        self.0
    }
}

/// What a row expects: a SHA-256, as 64 lowercase hex characters with no prefix. A row
/// that expects a text expects the SHA-256 of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Digest(String);

impl Digest {
    /// The digest of 64 lowercase hex characters, or why they are not one.
    pub fn from_hex(hex: &str) -> Result<Self, NotOfShape> {
        let shaped = hex.len() == 64
            && hex
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        if shaped {
            Ok(Self(hex.to_owned()))
        } else {
            Err(NotOfShape(format!(
                "{hex:?} is no digest: 64 lowercase hex characters"
            )))
        }
    }

    /// The hex characters.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// One golden row: the version of the owner's interpretation, the fixture, and what the
/// owner made of it under that version. A row is known by its version and its fixture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    version: NonZeroU32,
    fixture: String,
    expects: Digest,
}

impl Row {
    /// The row, or why it is none: the fixture is not empty.
    pub fn new(
        version: NonZeroU32,
        fixture: impl Into<String>,
        expects: Digest,
    ) -> Result<Self, NotOfShape> {
        let fixture = fixture.into();
        if fixture.is_empty() {
            return Err(NotOfShape("a row of no fixture".to_owned()));
        }
        Ok(Self {
            version,
            fixture,
            expects,
        })
    }

    /// The row of a golden table's `(version, fixture, hex)`, the SHA-256 as 64 lowercase
    /// hex characters with no prefix; or why it is none: the one way an owner's test
    /// makes its rows.
    pub fn of_hex(version: u32, fixture: &str, hex: &str) -> Result<Self, NotOfShape> {
        let version = NonZeroU32::new(version)
            .ok_or_else(|| NotOfShape(format!("a row of {fixture:?} of version 0")))?;
        Self::new(version, fixture, Digest::from_hex(hex)?)
    }

    fn key(&self) -> (NonZeroU32, &str) {
        (self.version, &self.fixture)
    }
}

/// A version of the workspace, `x.y.z`, ordered by number. A pre-release suffix is
/// refused, for no order of it is defined here; release-plz writes `x.y.z`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Release {
    major: u64,
    minor: u64,
    patch: u64,
}

impl FromStr for Release {
    type Err = NotOfShape;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let refused = || NotOfShape(format!("{text:?} is no release: x.y.z, each a number"));
        let mut numbers = text.split('.').map(|part| {
            let shaped = !part.is_empty()
                && part.bytes().all(|b| b.is_ascii_digit())
                && (part == "0" || !part.starts_with('0'));
            if shaped {
                part.parse::<u64>().ok()
            } else {
                None
            }
        });
        match (
            numbers.next(),
            numbers.next(),
            numbers.next(),
            numbers.next(),
        ) {
            (Some(Some(major)), Some(Some(minor)), Some(Some(patch)), None) => Ok(Self {
                major,
                minor,
                patch,
            }),
            _ => Err(refused()),
        }
    }
}

impl fmt::Display for Release {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// A revision of the repository, given as a full object name: 40 (SHA-1) or 64
/// (SHA-256) lowercase hex characters. A ref name, an abbreviated name, upper case and
/// anything that starts with `-` are refused, so the value is never read by Git as an
/// option or resolved to something else than the one commit meant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Revision(String);

impl Revision {
    /// The revision, or why the text is no full object name.
    pub fn new(text: &str) -> Result<Self, NotOfShape> {
        let hex = !text.is_empty()
            && text
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        if hex && (text.len() == 40 || text.len() == 64) {
            return Ok(Self(text.to_owned()));
        }
        if hex && text.len() < 40 {
            return Err(NotOfShape(format!(
                "{text:?} is an abbreviated object name: give the full one, which `git rev-parse <revision>` prints"
            )));
        }
        Err(NotOfShape(format!(
            "{text:?} is no full object name (40 or 64 lowercase hex characters, which `git rev-parse <revision>` prints); a ref name is not taken"
        )))
    }

    /// The object name.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What a run does with the records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// A recorded row must hold; a row not recorded is free; the stamp must be the
    /// package version.
    Compare,
    /// As `Compare`, and every row must be recorded: a release pull request's run.
    Complete,
    /// Record the rows not recorded, and then the stamp: `just record-shipped`.
    Record,
}

/// The payload of the event a run of a workflow is for, as far as the act and the base
/// need it: the names of the labels of its pull request, and for a run of no pull
/// request its `ref` and the repository's default branch. Every other key is ignored. A
/// payload with no `pull_request` (a push, a manual start) is an event of no pull
/// request, which reads as [`Act::Compare`], not as a payload that cannot be read.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Event {
    #[serde(default)]
    pull_request: Option<PullRequest>,
    #[serde(default, rename = "ref")]
    reference: Option<String>,
    #[serde(default)]
    repository: Option<Repository>,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct Repository {
    #[serde(default)]
    default_branch: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct PullRequest {
    #[serde(default)]
    labels: Vec<Label>,
}

/// A label of a pull request, as the payload of an event and `gh pr view` give it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub(crate) struct Label {
    pub(crate) name: String,
}

/// Whether one of `labels` is one of `wanted`.
pub(crate) fn carries_one_of(labels: &[Label], wanted: &[String]) -> bool {
    labels.iter().any(|label| wanted.contains(&label.name))
}

impl Event {
    /// The event of a payload's JSON text, or why it is none.
    pub fn read(text: &str) -> Result<Self, ActRefused> {
        serde_json::from_str(text).map_err(|error| ActRefused::Unreadable {
            what: "the payload of the event".to_owned(),
            error: error.to_string(),
        })
    }

    /// Whether it is a pull request that carries one of `labels`.
    fn carries_one_of(&self, labels: &[String]) -> bool {
        self.pull_request
            .as_ref()
            .is_some_and(|pull| carries_one_of(&pull.labels, labels))
    }
}

/// Why no act can be told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActRefused {
    /// The variable holds a value that asks for no act.
    UnknownValue(String),
    /// A file named for the act cannot be read, or is not what it should be.
    Unreadable {
        /// What the file is.
        what: String,
        /// Why it cannot be read.
        error: String,
    },
    /// The release configuration gives release-plz no label for its pull request.
    NoReleaseLabels,
    /// A run that compares the record with its base has none: [`BASE`] is unset or
    /// empty.
    NoBase,
    /// A run that compares the record with its base was given no full object name.
    BaseNotOfShape(NotOfShape),
    /// A run of no pull request on a `ref` other than the default branch.
    OffTheDefaultBranch {
        /// The `ref` of the run.
        reference: String,
        /// The default branch of the repository.
        default_branch: String,
    },
    /// A payload of no pull request that has no `ref`, or no default branch.
    NoRefOrDefaultBranch,
}

impl fmt::Display for ActRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownValue(value) => write!(
                f,
                "{VARIABLE}={value:?} asks for no act: `record`, `complete` or unset"
            ),
            Self::Unreadable { what, error } => write!(f, "{what} cannot be read: {error}"),
            Self::NoReleaseLabels => write!(
                f,
                "{RELEASE_CONFIGURATION} gives no `pr_labels`, so a release pull request cannot be told"
            ),
            Self::NoBase => write!(
                f,
                "{BASE} is unset or empty, and a pull request's run holds {DIR}/ to its base: the workflow passes the base the root action's step `base` finds"
            ),
            Self::BaseNotOfShape(error) => write!(f, "{BASE}: {error}"),
            Self::OffTheDefaultBranch {
                reference,
                default_branch,
            } => write!(
                f,
                "a run of no pull request on {reference} is not on the default branch refs/heads/{default_branch}: {DIR}/ is held to a base only in a pull request's run, so check a branch through its pull request"
            ),
            Self::NoRefOrDefaultBranch => write!(
                f,
                "the payload of the event has no pull request, and no `ref` or no default branch, so whether {DIR}/ is held to a base cannot be told"
            ),
        }
    }
}

/// The act of a run, from the value of [`VARIABLE`], the event of the workflow (none for
/// a run outside one) and the labels release-plz puts on its pull request. The variable
/// decides when it is set; otherwise a pull request that carries one of the labels is
/// [`Act::Complete`], and anything else [`Act::Compare`].
pub fn act_of(
    variable: Option<&str>,
    event: Option<&Event>,
    release_labels: &[String],
) -> Result<Act, ActRefused> {
    if release_labels.is_empty() {
        return Err(ActRefused::NoReleaseLabels);
    }
    match variable {
        Some("record") => Ok(Act::Record),
        Some("complete") => Ok(Act::Complete),
        Some(other) => Err(ActRefused::UnknownValue(other.to_owned())),
        None => match event {
            Some(event) if event.carries_one_of(release_labels) => Ok(Act::Complete),
            _ => Ok(Act::Compare),
        },
    }
}

/// The labels release-plz puts on its pull request, `pr_labels` of the text of the
/// release configuration; refused when there are none.
pub fn release_labels_of(text: &str) -> Result<Vec<String>, ActRefused> {
    #[derive(Deserialize)]
    struct Configuration {
        #[serde(default)]
        workspace: Workspace,
    }
    #[derive(Default, Deserialize)]
    struct Workspace {
        #[serde(default)]
        pr_labels: Vec<String>,
    }
    let configuration: Configuration =
        toml::from_str(text).map_err(|error| ActRefused::Unreadable {
            what: RELEASE_CONFIGURATION.to_owned(),
            error: error.to_string(),
        })?;
    let labels = configuration.workspace.pr_labels;
    if labels.is_empty() {
        Err(ActRefused::NoReleaseLabels)
    } else {
        Ok(labels)
    }
}

/// Whether a run holds the directory to a base, and to which: from its `act`, the event
/// of the workflow (none for a run outside one) and the value of [`BASE`]. First, from
/// the act and the event, whether the run compares: `Complete` and `Record` do not; a
/// pull request does; a run of no pull request does not when its `ref` is `refs/heads/`
/// and the repository's default branch, and is refused on any other `ref` and when the
/// payload has no `ref` or no default branch; a local run does when the value is set
/// and not empty. Only for a run that compares is the value read, once, as a
/// [`Revision`]: empty or unset is refused as no base, and anything but a full object
/// name is refused.
pub fn base_of(
    act: Act,
    event: Option<&Event>,
    variable: Option<&str>,
) -> Result<Option<Revision>, ActRefused> {
    if act != Act::Compare {
        return Ok(None);
    }
    let compares = match event {
        None => variable.is_some_and(|value| !value.is_empty()),
        Some(event) if event.pull_request.is_some() => true,
        Some(event) => {
            let default_branch = event
                .repository
                .as_ref()
                .and_then(|repository| repository.default_branch.as_deref());
            match (event.reference.as_deref(), default_branch) {
                (Some(reference), Some(default_branch)) => {
                    if reference.strip_prefix("refs/heads/") == Some(default_branch) {
                        false
                    } else {
                        return Err(ActRefused::OffTheDefaultBranch {
                            reference: reference.to_owned(),
                            default_branch: default_branch.to_owned(),
                        });
                    }
                }
                _ => return Err(ActRefused::NoRefOrDefaultBranch),
            }
        }
    };
    if !compares {
        return Ok(None);
    }
    match variable {
        None | Some("") => Err(ActRefused::NoBase),
        Some(value) => Revision::new(value)
            .map(Some)
            .map_err(ActRefused::BaseNotOfShape),
    }
}

/// The rows of an owner that releases shipped, as its file holds them, and the source
/// file of the test that holds them (`held_by`, a path from the root of the workspace).
/// The test is the one that calls [`hold_shipped`] for the owner: a record holds only
/// to the test of its `held_by`, and a test that holds the record says so in each
/// run, so a record whose test is gone is told ([`orphans_of`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Record {
    held_by: String,
    rows: Vec<Row>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RecordFile {
    held_by: String,
    #[serde(default)]
    row: Vec<RowFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RowFile {
    version: u32,
    fixture: String,
    expects: String,
}

impl Record {
    /// The record of the text of an owner's file, or [`Refusal::Unreadable`]: a row of
    /// version 0, of no fixture or of no digest, and two rows of one version and fixture,
    /// make no record; nor does a `held_by` that is no path from the root of the workspace
    /// (empty, absolute, or with `..` or `\`).
    pub fn parse(text: &str) -> Result<Self, Refusal> {
        let unreadable = Refusal::Unreadable;
        let file: RecordFile = toml::from_str(text).map_err(|e| unreadable(e.to_string()))?;
        let held_by = file.held_by;
        let relative = !held_by.is_empty()
            && !held_by.starts_with('/')
            && !held_by.contains('\\')
            && held_by
                .split('/')
                .all(|part| !part.is_empty() && part != "..");
        if !relative {
            return Err(unreadable(format!(
                "held_by {held_by:?} is no path from the root of the workspace"
            )));
        }
        let mut rows = Vec::new();
        let mut keys = BTreeSet::new();
        for raw in file.row {
            let version = NonZeroU32::new(raw.version)
                .ok_or_else(|| unreadable(format!("a row of {:?} of version 0", raw.fixture)))?;
            let expects = Digest::from_hex(&raw.expects).map_err(|e| unreadable(e.to_string()))?;
            let row =
                Row::new(version, raw.fixture, expects).map_err(|e| unreadable(e.to_string()))?;
            if !keys.insert((row.version, row.fixture.clone())) {
                return Err(unreadable(format!(
                    "two rows of {:?} of version {}",
                    row.fixture, row.version
                )));
            }
            rows.push(row);
        }
        Ok(Self { held_by, rows })
    }

    /// The source file of the test that holds the record.
    pub fn held_by(&self) -> &str {
        &self.held_by
    }

    /// The text of the owner's file: a line that says what it is, the test that holds
    /// it, then the rows by version and fixture.
    pub fn render(&self, owner: OwnerName) -> String {
        let mut rows: Vec<&Row> = self.rows.iter().collect();
        rows.sort_by(|a, b| a.key().cmp(&b.key()));
        let mut text = format!(
            "# The golden rows of `{}` that a release shipped. Written by `just record-shipped`;\n# never edited by hand (CONTRIBUTING.md, \"Interpretations and the form of records\").\n\nheld_by = {}\n",
            owner.as_str(),
            quoted(&self.held_by)
        );
        for row in rows {
            text.push_str(&format!(
                "\n[[row]]\nversion = {}\nfixture = {}\nexpects = \"{}\"\n",
                row.version,
                quoted(&row.fixture),
                row.expects
            ));
        }
        text
    }

    fn get(&self, version: NonZeroU32, fixture: &str) -> Option<&Row> {
        self.rows.iter().find(|row| row.key() == (version, fixture))
    }
}

/// A TOML basic string of `text`.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// What a decision comes to when it does not fail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome<T> {
    /// Nothing to write.
    Held,
    /// Write this.
    Write(T),
}

/// Why an owner's rows do not hold to its record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// A recorded row expects something else now.
    Edited {
        /// Its version.
        version: NonZeroU32,
        /// Its fixture.
        fixture: String,
        /// What the record holds.
        was: Digest,
        /// What the table holds now.
        now: Digest,
    },
    /// A recorded row is not in the table.
    Deleted {
        /// Its version.
        version: NonZeroU32,
        /// Its fixture.
        fixture: String,
    },
    /// The owner has no file of the records.
    NoRecord,
    /// The owner's file is not a record.
    Unreadable(String),
    /// A row of the table is not recorded, in a release pull request's run.
    Unrecorded {
        /// Its version.
        version: NonZeroU32,
        /// Its fixture.
        fixture: String,
    },
    /// Recording, while the package version is not newer than the stamp.
    NothingToRecord {
        /// The package version.
        package: Release,
        /// The stamp.
        stamp: Release,
    },
    /// The record is held by the test of another source file than the one that holds it
    /// now.
    HeldElsewhere {
        /// The source file the record names.
        held_by: String,
        /// The source file of the test that holds it now.
        caller: String,
    },
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Edited {
                version,
                fixture,
                was,
                now,
            } => write!(
                f,
                "the row of {fixture:?} of version {version} was shipped as {was} and is now {now}: a shipped row is never edited; raise the owner's version and add rows of the new one, and leave the record as it is (it is not edited by hand)"
            ),
            Self::Deleted { version, fixture } => write!(
                f,
                "the row of {fixture:?} of version {version} was shipped and is gone: a shipped row is never deleted"
            ),
            Self::NoRecord => write!(
                f,
                "no record: add the owner's file under {DIR}/, with no row and held_by naming the source file of its test, in the change that adds it"
            ),
            Self::Unreadable(error) => write!(f, "the record cannot be read: {error}"),
            Self::Unrecorded { version, fixture } => write!(
                f,
                "the row of {fixture:?} of version {version} is not recorded: run `just record-shipped` on the release pull request"
            ),
            Self::NothingToRecord { package, stamp } => write!(
                f,
                "nothing to record: the package version {package} is not newer than the stamp {stamp}; only a release pull request records"
            ),
            Self::HeldElsewhere { held_by, caller } => write!(
                f,
                "the record is held by the test in {held_by}, and the test in {caller} holds it: one owner, one test, and its file names it"
            ),
        }
    }
}

/// Whether `record` is held by the test in the source file `caller`, the one its
/// `held_by` names.
pub fn holder_of(record: &Record, caller: &str) -> Result<(), Refusal> {
    if record.held_by == caller {
        Ok(())
    } else {
        Err(Refusal::HeldElsewhere {
            held_by: record.held_by.clone(),
            caller: caller.to_owned(),
        })
    }
}

/// The owners whose record no test holds: given each owner's name and the source file
/// its record names, and how many calls of [`hold_shipped`] each source file has (none
/// when there is no such file), the owners of every file that more records name than it
/// has calls, in the order given. A test deleted, or an owner renamed so that its old
/// record is left, leaves such a record.
pub fn orphans_of(
    records: &[(String, String)],
    calls_in: impl Fn(&str) -> Option<usize>,
) -> Vec<String> {
    let mut orphans = Vec::new();
    for (owner, held_by) in records {
        let named = records.iter().filter(|(_, file)| file == held_by).count();
        let held = calls_in(held_by).unwrap_or(0);
        if named > held {
            orphans.push(owner.clone());
        }
    }
    orphans
}

/// The owners of `records` whose test did not run in a recording run, given the owners
/// whose test did (`ran`), in the order given.
pub fn unrun_of(records: &[String], ran: &[String]) -> Vec<String> {
    records
        .iter()
        .filter(|owner| !ran.contains(owner))
        .cloned()
        .collect()
}

/// Whether an owner's `rows` hold to its `record` under `act`, and what to write. The
/// `package` version and the `stamp` decide only whether recording is legal. Every
/// refusal is given, and a refused run writes nothing.
pub fn rows_of(
    act: Act,
    package: Release,
    stamp: Release,
    record: Option<Record>,
    rows: &[Row],
) -> Result<Outcome<Record>, Vec<Refusal>> {
    let Some(record) = record else {
        return Err(vec![Refusal::NoRecord]);
    };
    let mut refused = Vec::new();
    for row in rows {
        if let Some(was) = record.get(row.version, &row.fixture)
            && was.expects != row.expects
        {
            refused.push(Refusal::Edited {
                version: row.version,
                fixture: row.fixture.clone(),
                was: was.expects.clone(),
                now: row.expects.clone(),
            });
        }
    }
    for was in &record.rows {
        if !rows.iter().any(|row| row.key() == was.key()) {
            refused.push(Refusal::Deleted {
                version: was.version,
                fixture: was.fixture.clone(),
            });
        }
    }
    let mut unrecorded: Vec<&Row> = Vec::new();
    for row in rows {
        let new = record.get(row.version, &row.fixture).is_none()
            && !unrecorded.iter().any(|seen| seen.key() == row.key());
        if new {
            unrecorded.push(row);
        }
    }
    match act {
        Act::Compare => {}
        Act::Complete => refused.extend(unrecorded.iter().map(|row| Refusal::Unrecorded {
            version: row.version,
            fixture: row.fixture.clone(),
        })),
        Act::Record => {
            if package <= stamp {
                refused.push(Refusal::NothingToRecord { package, stamp });
            }
        }
    }
    if !refused.is_empty() {
        return Err(refused);
    }
    match act {
        Act::Record if !unrecorded.is_empty() => {
            let mut grown = record.clone();
            grown.rows.extend(unrecorded.into_iter().cloned());
            Ok(Outcome::Write(grown))
        }
        _ => Ok(Outcome::Held),
    }
}

/// Why the stamp does not hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReleaseRefusal {
    /// Not recording, and the package version is not the stamp: the version moved and
    /// the rows of the release were not recorded.
    VersionMoved {
        /// The stamp.
        stamp: Release,
        /// The package version.
        package: Release,
    },
    /// Recording, while the package version is not newer than the stamp.
    NothingToRecord {
        /// The stamp.
        stamp: Release,
        /// The package version.
        package: Release,
    },
    /// There is no stamp.
    NoStamp,
    /// The stamp's file is not a stamp.
    Unreadable(String),
}

impl fmt::Display for ReleaseRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::VersionMoved { stamp, package } => write!(
                f,
                "the package version is {package} and the rows were recorded for {stamp}: on a release pull request, run `just record-shipped`; elsewhere, only a release pull request moves the version"
            ),
            Self::NothingToRecord { stamp, package } => write!(
                f,
                "nothing to record: the package version {package} is not newer than the stamp {stamp}"
            ),
            Self::NoStamp => write!(f, "no stamp: {DIR}/{STAMP}.toml is missing"),
            Self::Unreadable(error) => write!(f, "the stamp cannot be read: {error}"),
        }
    }
}

/// The stamp of the text of its file, `release = "x.y.z"`.
pub fn stamp_of(text: &str) -> Result<Release, ReleaseRefusal> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct StampFile {
        release: String,
    }
    let file: StampFile =
        toml::from_str(text).map_err(|error| ReleaseRefusal::Unreadable(error.to_string()))?;
    file.release
        .parse()
        .map_err(|error: NotOfShape| ReleaseRefusal::Unreadable(error.to_string()))
}

/// The text of the stamp's file for `release`.
pub fn render_stamp(release: Release) -> String {
    format!(
        "# The last workspace version whose golden rows were recorded under {DIR}/. Written by\n# `just record-shipped`; never edited by hand.\nrelease = \"{release}\"\n"
    )
}

/// Whether the stamp holds under `act`, and what to write: the package version, when
/// recording.
pub fn release_of(
    act: Act,
    package: Release,
    stamp: Option<Release>,
) -> Result<Outcome<Release>, ReleaseRefusal> {
    let Some(stamp) = stamp else {
        return Err(ReleaseRefusal::NoStamp);
    };
    match act {
        Act::Compare | Act::Complete if package != stamp => {
            Err(ReleaseRefusal::VersionMoved { stamp, package })
        }
        Act::Compare | Act::Complete => Ok(Outcome::Held),
        Act::Record if package <= stamp => Err(ReleaseRefusal::NothingToRecord { stamp, package }),
        Act::Record => Ok(Outcome::Write(package)),
    }
}

/// The files directly under the directory of the records, each its name and its text.
pub type Entries = Vec<(String, String)>;

/// The directory of the records as one side of a change: the stamp and each owner's
/// record, by the owner's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shelf {
    stamp: Release,
    records: BTreeMap<String, Record>,
}

/// Why the files of the directory are no records, or no shelf.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShelfRefusal {
    /// A file that is neither the stamp's nor `<owner>.toml`.
    OtherEnding(String),
    /// An owner's file that is no record.
    RecordUnreadable(String, Refusal),
    /// There is no stamp.
    NoStamp,
    /// The stamp's file is not a stamp.
    StampUnreadable(String),
}

impl fmt::Display for ShelfRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OtherEnding(name) => write!(
                f,
                "{DIR}/{name}: no record of an owner (`<owner>.toml`) and not the stamp ({STAMP}.toml)"
            ),
            Self::RecordUnreadable(owner, refused) => write!(f, "{DIR}/{owner}.toml: {refused}"),
            Self::NoStamp => write!(f, "no stamp: {DIR}/{STAMP}.toml is missing"),
            Self::StampUnreadable(error) => {
                write!(f, "{DIR}/{STAMP}.toml: the stamp cannot be read: {error}")
            }
        }
    }
}

/// Every owner's record of the files of the directory, by the owner's name: the one
/// place that says which files are records. The stamp's file is passed over, unread;
/// `<owner>.toml` is the record of the owner of its stem; any other name, one of a
/// file under a directory of it included, is refused.
pub fn records_of(entries: &[(String, String)]) -> Result<BTreeMap<String, Record>, ShelfRefusal> {
    let mut records = BTreeMap::new();
    for (name, text) in entries {
        let Some(owner) = name
            .strip_suffix(".toml")
            .filter(|owner| !owner.is_empty() && !owner.contains('/'))
        else {
            return Err(ShelfRefusal::OtherEnding(name.clone()));
        };
        if owner == STAMP {
            continue;
        }
        let record = Record::parse(text)
            .map_err(|refused| ShelfRefusal::RecordUnreadable(owner.to_owned(), refused))?;
        records.insert(owner.to_owned(), record);
    }
    Ok(records)
}

/// The shelf of the files of the directory: [`records_of`] and the stamp, which must be
/// there and be read.
pub fn shelf_of(entries: &[(String, String)]) -> Result<Shelf, ShelfRefusal> {
    let records = records_of(entries)?;
    let stamp_file = format!("{STAMP}.toml");
    let Some((_, text)) = entries.iter().find(|(name, _)| *name == stamp_file) else {
        return Err(ShelfRefusal::NoStamp);
    };
    let stamp = stamp_of(text).map_err(|refused| match refused {
        ReleaseRefusal::Unreadable(error) => ShelfRefusal::StampUnreadable(error),
        other => ShelfRefusal::StampUnreadable(other.to_string()),
    })?;
    Ok(Shelf { stamp, records })
}

/// What moved in the directory since its base, outside a release pull request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoveRefusal {
    /// The stamp is not the base's.
    StampMoved {
        /// The base's stamp.
        base: Release,
        /// The stamp now.
        head: Release,
    },
    /// The rows of an owner on both sides are not the base's.
    RowsMoved {
        /// The owner.
        owner: String,
        /// Rows the base has not.
        added: Vec<Row>,
        /// Rows of the base that expect something else now, as they are now.
        edited: Vec<Row>,
        /// Rows of the base that are gone.
        removed: Vec<Row>,
    },
    /// The file of an owner the base has not holds a row.
    NewWithRows {
        /// The owner.
        owner: String,
    },
    /// The file of an owner of the base that holds a row is gone.
    RecordRemoved {
        /// The owner.
        owner: String,
    },
}

impl fmt::Display for MoveRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let keys = |rows: &[Row]| {
            rows.iter()
                .map(|row| format!("{:?} of version {}", row.fixture, row.version))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let only = "only a release pull request (labelled as release-plz labels it) moves the stamp and records rows";
        match self {
            Self::StampMoved { base, head } => write!(
                f,
                "{DIR}/{STAMP}.toml: the stamp is {head} and the base's is {base}: {only}, and the package version moves with the stamp"
            ),
            Self::RowsMoved {
                owner,
                added,
                edited,
                removed,
            } => {
                write!(f, "{DIR}/{owner}.toml: the rows are not the base's:")?;
                for (what, rows) in [("added", added), ("edited", edited), ("removed", removed)] {
                    if !rows.is_empty() {
                        write!(f, " {what} {};", keys(rows))?;
                    }
                }
                write!(f, " {only}")
            }
            Self::NewWithRows { owner } => write!(
                f,
                "{DIR}/{owner}.toml: a file the base has not holds rows: a new owner adds its file with no row, and {only}"
            ),
            Self::RecordRemoved { owner } => write!(
                f,
                "{DIR}/{owner}.toml: the base's file holds rows and is gone: a record a release wrote stays, held by a test of its rows when its owner is retired or renamed (CONTRIBUTING.md, \"Interpretations and the form of records\")"
            ),
        }
    }
}

/// Every move of the directory from `base` to `head`, in the order: the stamp, then the
/// owners by name. The rows of an owner on both sides are compared as a set by version
/// and fixture, with what each expects, so their order is not compared, and neither is
/// `held_by`. A file of an owner on one side only is a move only when it holds a row.
pub fn moves_of(base: &Shelf, head: &Shelf) -> Vec<MoveRefusal> {
    let mut moves = Vec::new();
    if base.stamp != head.stamp {
        moves.push(MoveRefusal::StampMoved {
            base: base.stamp,
            head: head.stamp,
        });
    }
    let owners: BTreeSet<&String> = base.records.keys().chain(head.records.keys()).collect();
    for owner in owners {
        match (base.records.get(owner), head.records.get(owner)) {
            (Some(was), Some(now)) => {
                let sorted = |rows: Vec<&Row>| {
                    let mut rows: Vec<Row> = rows.into_iter().cloned().collect();
                    rows.sort_by(|a, b| a.key().cmp(&b.key()));
                    rows
                };
                let added = sorted(
                    now.rows
                        .iter()
                        .filter(|row| was.get(row.version, &row.fixture).is_none())
                        .collect(),
                );
                let edited = sorted(
                    now.rows
                        .iter()
                        .filter(|row| {
                            was.get(row.version, &row.fixture)
                                .is_some_and(|old| old.expects != row.expects)
                        })
                        .collect(),
                );
                let removed = sorted(
                    was.rows
                        .iter()
                        .filter(|row| now.get(row.version, &row.fixture).is_none())
                        .collect(),
                );
                if !(added.is_empty() && edited.is_empty() && removed.is_empty()) {
                    moves.push(MoveRefusal::RowsMoved {
                        owner: owner.clone(),
                        added,
                        edited,
                        removed,
                    });
                }
            }
            (None, Some(now)) if !now.rows.is_empty() => moves.push(MoveRefusal::NewWithRows {
                owner: owner.clone(),
            }),
            (Some(was), None) if !was.rows.is_empty() => {
                moves.push(MoveRefusal::RecordRemoved {
                    owner: owner.clone(),
                });
            }
            _ => {}
        }
    }
    moves
}

/// Holds an owner's rows to its record, or records them, as the act of this run says;
/// panics with every refusal. The only entry an owner's test calls, once, from the
/// source file its record names (`held_by`). In a recording run it marks the owner as
/// run ([`RUN`]).
#[track_caller]
pub fn hold_shipped(owner: OwnerName, rows: &[Row]) {
    let caller = std::panic::Location::caller().file().replace('\\', "/");
    let act = this_act();
    // A recording act needs the name of its run before anything is written.
    let marks = this_run(act);
    let package = package_version();
    let stamp = match read_stamp() {
        Ok(Some(stamp)) => stamp,
        Ok(None) => crate::fail(ReleaseRefusal::NoStamp.to_string()),
        Err(refused) => crate::fail(refused.to_string()),
    };
    let path = dir().join(format!("{}.toml", owner.as_str()));
    let record = match held(&path) {
        Ok(None) => None,
        Ok(Some(text)) => match Record::parse(&text) {
            Ok(record) => Some(record),
            Err(refused) => crate::fail(format!("{}: {refused}", path.display())),
        },
        Err(error) => crate::fail(format!("{}: {error}", path.display())),
    };
    let elsewhere = record
        .as_ref()
        .and_then(|record| holder_of(record, &caller).err());
    let outcome = match (rows_of(act, package, stamp, record, rows), elsewhere) {
        (Ok(outcome), None) => Ok(outcome),
        (Ok(_), Some(refused)) => Err(vec![refused]),
        (Err(mut refused), elsewhere) => {
            refused.extend(elsewhere);
            Err(refused)
        }
    };
    match outcome {
        Ok(outcome) => {
            if let Outcome::Write(record) = outcome {
                crate::write(&path, &record.render(owner));
                eprintln!("wrote {}", path.display());
            }
            if let Some(marks) = marks {
                crate::write(&marks.join(owner.as_str()), "");
            }
        }
        Err(refused) => crate::fail(format!(
            "{} ({}):\n{}",
            path.display(),
            owner.as_str(),
            refused
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        )),
    }
}

/// Holds the stamp to the package version, or writes it, as the act of this run says;
/// panics with the refusal. The test of the stamp calls it, and nothing else writes the
/// stamp.
#[track_caller]
pub fn hold_release() {
    let act = this_act();
    let package = package_version();
    let stamp = match read_stamp() {
        Ok(stamp) => stamp,
        Err(refused) => crate::fail(refused.to_string()),
    };
    if let Some(marks) = this_run(act) {
        let owners: Vec<String> = records().into_iter().map(|(owner, _)| owner).collect();
        let ran: Vec<String> = owners
            .iter()
            // arch-lint: allow(no-sync-io) reason="a crate that supports tests reads and writes the files of the workspace, with no async runtime"
            .filter(|owner| marks.join(owner.as_str()).is_file())
            .cloned()
            .collect();
        let unrun = unrun_of(&owners, &ran);
        if !unrun.is_empty() {
            crate::fail(format!(
                "{}: not written, for the test of {} did not run in this recording run: run `just record-shipped`, whose filter is to match every owner's test",
                stamp_path().display(),
                unrun.join(", ")
            ));
        }
    }
    match release_of(act, package, stamp) {
        Ok(Outcome::Held) => {}
        Ok(Outcome::Write(release)) => {
            let path = stamp_path();
            crate::write(&path, &render_stamp(release));
            eprintln!("wrote {}", path.display());
        }
        Err(refused) => crate::fail(format!("{}: {refused}", stamp_path().display())),
    }
}

/// Fails naming every owner whose record no test holds ([`orphans_of`]): the source
/// file its record names is gone, or holds fewer calls of [`hold_shipped`] than records
/// name it.
///
/// The calls are counted by their text, `hold_shipped(`, in the file: a call in a
/// comment, in a string or in code compiled out counts too, so it keeps a record whose
/// test is gone from being told. Review reads such a text.
#[track_caller]
pub fn hold_orphans() {
    let records = records();
    let call = "hold_shipped(";
    let calls_in = |file: &str| {
        held(&crate::workspace().join(file))
            .ok()
            .flatten()
            .map(|text| text.matches(call).count())
    };
    let orphans = orphans_of(&records, calls_in);
    if !orphans.is_empty() {
        crate::fail(format!(
            "{}/: the record of {} is held by no test: a record names the source file of its owner's test (held_by), and that file calls hold_shipped once for each record that names it",
            dir().display(),
            orphans.join(", ")
        ));
    }
}

/// Holds the directory to its base, as [`base_of`] decides for this run, and fails
/// naming every move ([`moves_of`]); compares nothing when the run does not compare. The
/// base is read through Git ([`revision_entries`]) and the head from the work tree
/// ([`tree_entries`]), each through [`shelf_of`].
#[track_caller]
pub fn hold_base() {
    let event = this_event();
    let act = act_with(event.as_ref());
    let variable = base_variable(std::env::var(BASE));
    let base = match base_of(act, event.as_ref(), variable.as_deref()) {
        Ok(Some(base)) => base,
        Ok(None) => return,
        Err(refused) => crate::fail(refused.to_string()),
    };
    if let Err(refused) = held_to(&crate::workspace(), &base) {
        crate::fail(refused);
    }
}

/// The value of [`BASE`] as read from the environment: none when it is not there, and a
/// value that is no text kept as text (its bytes that are not replaced), so that a run
/// that compares refuses it as no full object name.
fn base_variable(read: Result<String, std::env::VarError>) -> Option<String> {
    match read {
        Ok(value) => Some(value),
        Err(std::env::VarError::NotPresent) => None,
        Err(std::env::VarError::NotUnicode(value)) => Some(value.to_string_lossy().into_owned()),
    }
}

/// Whether the directory of the work tree at `root` holds to the one of the revision
/// `base`: the error names the base and every move, or why a side cannot be read.
fn held_to(root: &Path, base: &Revision) -> Result<(), String> {
    let base_shelf = revision_entries(root, base)
        .and_then(|entries| shelf_of(&entries).map_err(|refused| refused.to_string()))
        .map_err(|error| format!("the base {}: {error}", base.as_str()))?;
    let head_shelf = tree_entries(root)
        .and_then(|entries| shelf_of(&entries).map_err(|refused| refused.to_string()))?;
    let moves = moves_of(&base_shelf, &head_shelf);
    if moves.is_empty() {
        return Ok(());
    }
    Err(format!(
        "{DIR}/ moved since the base {}:\n{}",
        base.as_str(),
        moves
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    ))
}

/// The files directly under `<root>/shipped/` of the work tree, each its name and its
/// text, by name; the error of a directory or a file that cannot be read, one that is
/// no file included.
pub fn tree_entries(root: &Path) -> Result<Entries, String> {
    let dir = root.join(DIR);
    // arch-lint: allow(no-sync-io) reason="a crate that supports tests reads and writes the files of the workspace, with no async runtime"
    let listing = std::fs::read_dir(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    let mut entries = Vec::new();
    for entry in listing {
        let path = entry
            .map_err(|error| format!("{}: {error}", dir.display()))?
            .path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            return Err(format!("{}: a name that is no text", path.display()));
        };
        let name = name.to_owned();
        // arch-lint: allow(no-sync-io) reason="a crate that supports tests reads and writes the files of the workspace, with no async runtime"
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        entries.push((name, text));
    }
    entries.sort();
    Ok(entries)
}

/// The files under `shipped/` of the revision `rev` of the repository at `root`, each
/// its name and its text, by name, read through Git; a file under a directory of it is
/// named with its path from `shipped/`, which [`records_of`] refuses. A revision that
/// cannot be read, or a file of it, is refused, never read as no file.
pub fn revision_entries(root: &Path, rev: &Revision) -> Result<Entries, String> {
    let listing = git_output(
        root,
        &[
            "ls-tree",
            "-r",
            "-z",
            "--name-only",
            rev.as_str(),
            "--",
            &format!("{DIR}/"),
        ],
    )?;
    let mut entries = Vec::new();
    for path in listing.split('\0').filter(|path| !path.is_empty()) {
        let Some(name) = path.strip_prefix(&format!("{DIR}/")) else {
            return Err(format!("{path}: listed for {DIR}/ and not under it"));
        };
        let text = git_output(
            root,
            &["cat-file", "blob", &format!("{}:{path}", rev.as_str())],
        )?;
        entries.push((name.to_owned(), text));
    }
    entries.sort();
    Ok(entries)
}

/// Git on the repository at `root`, with no `GIT_*` variable of the caller (a hook's
/// `GIT_DIR` would name another repository).
fn git(root: &Path) -> Command {
    let mut command = Command::new("git");
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            command.env_remove(&name);
        }
    }
    command.arg("-C").arg(root);
    command
}

/// What Git prints for `args` on the repository at `root`; the error when it cannot be
/// started, fails, or prints what is no text.
fn git_output(root: &Path, args: &[&str]) -> Result<String, String> {
    let output = git(root)
        .args(args)
        .output()
        .map_err(|error| format!("git {}: {error}", args.join(" ")))?;
    if !output.status.success() {
        return Err(format!(
            "git {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    String::from_utf8(output.stdout).map_err(|error| format!("git {}: {error}", args.join(" ")))
}

/// Every owner's record under the directory, `(owner, held_by)`, by the name of the
/// file ([`records_of`]); fails on a file that is no record. The stamp is not parsed.
#[track_caller]
fn records() -> Vec<(String, String)> {
    let entries = match tree_entries(&crate::workspace()) {
        Ok(entries) => entries,
        Err(error) => crate::fail(error),
    };
    match records_of(&entries) {
        Ok(records) => records
            .into_iter()
            .map(|(owner, record)| (owner, record.held_by))
            .collect(),
        Err(refused) => crate::fail(refused.to_string()),
    }
}

/// The variable that names a recording run, which `just record-shipped` sets: its
/// owners' tests mark themselves as run under it, and the stamp is written only when
/// every owner's test did.
pub const RUN: &str = "WHYSHELF_SHIPPED_RUN";

/// The name of the recording run under `act`, from the value of [`RUN`]: none for an act
/// that does not record, and refused for a recording act whose value is unset or not
/// of letters, digits and `-`.
pub fn run_of(act: Act, value: Option<&str>) -> Result<Option<String>, String> {
    if act != Act::Record {
        return Ok(None);
    }
    let run = value.unwrap_or_default();
    let shaped = !run.is_empty() && run.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    if shaped {
        Ok(Some(run.to_owned()))
    } else {
        Err(format!(
            "{RUN}={run:?} names no recording run: record with `just record-shipped`"
        ))
    }
}

/// The directory of the marks of this recording run, outside the workspace, when `act`
/// records; fails before anything is written when the run has no name.
#[track_caller]
fn this_run(act: Act) -> Option<PathBuf> {
    let value = std::env::var(RUN).ok();
    match run_of(act, value.as_deref()) {
        Ok(run) => run.map(|run| std::env::temp_dir().join("whyshelf-shipped").join(run)),
        Err(refused) => crate::fail(refused),
    }
}

/// The act of this run: the variable, the event GitHub names, and the labels of the
/// release configuration, each read once.
#[track_caller]
fn this_act() -> Act {
    act_with(this_event().as_ref())
}

/// The event GitHub names for this run, none outside a workflow; fails when it cannot be
/// read.
#[track_caller]
fn this_event() -> Option<Event> {
    match std::env::var_os("GITHUB_EVENT_PATH") {
        Some(path) => match event_at(Path::new(&path)) {
            Ok(event) => Some(event),
            Err(refused) => crate::fail(refused.to_string()),
        },
        None => None,
    }
}

/// The act of a run of `event`: the variable and the labels of the release
/// configuration, each read once.
#[track_caller]
fn act_with(event: Option<&Event>) -> Act {
    let variable = std::env::var(VARIABLE).ok();
    let labels = release_labels();
    act_of(variable.as_deref(), event, &labels)
        .unwrap_or_else(|refused| crate::fail(refused.to_string()))
}

/// The event of the payload at `path`; refused when it cannot be read or is no payload.
pub fn event_at(path: &Path) -> Result<Event, ActRefused> {
    // arch-lint: allow(no-sync-io) reason="a crate that supports tests reads and writes the files of the workspace, with no async runtime"
    let text = std::fs::read_to_string(path).map_err(|error| ActRefused::Unreadable {
        what: format!("the payload of the event ({})", path.display()),
        error: error.to_string(),
    })?;
    Event::read(&text)
}

/// The labels release-plz puts on its pull request, read from the release configuration
/// of the workspace; panics, naming the file, when it cannot be read or gives none.
#[track_caller]
pub fn release_labels() -> Vec<String> {
    release_labels_of(&crate::read(
        &crate::workspace().join(RELEASE_CONFIGURATION),
    ))
    .unwrap_or_else(|refused| crate::fail(refused.to_string()))
}

/// The version of the workspace's packages.
#[track_caller]
pub(crate) fn package_version() -> Release {
    env!("CARGO_PKG_VERSION")
        .parse()
        .unwrap_or_else(|error: NotOfShape| crate::fail(format!("the package version: {error}")))
}

/// The stamp, none when its file is missing.
fn read_stamp() -> Result<Option<Release>, ReleaseRefusal> {
    match held(&stamp_path()) {
        Ok(None) => Ok(None),
        Ok(Some(text)) => stamp_of(&text).map(Some),
        Err(error) => Err(ReleaseRefusal::Unreadable(error)),
    }
}

fn dir() -> PathBuf {
    crate::workspace().join(DIR)
}

fn stamp_path() -> PathBuf {
    dir().join(format!("{STAMP}.toml"))
}

/// The text of `path`, none when it is missing; the error of any other failure.
fn held(path: &Path) -> Result<Option<String>, String> {
    // arch-lint: allow(no-sync-io) reason="a crate that supports tests reads and writes the files of the workspace, with no async runtime"
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

#[cfg(test)]
mod tests;
