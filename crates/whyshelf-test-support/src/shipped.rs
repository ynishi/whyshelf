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
//! | Act | Owner's rows ([`hold_shipped`], [`rows_of`]) | The stamp ([`hold_release`], [`release_of`]) |
//! | --- | --- | --- |
//! | [`Act::Compare`]: every run that is not a release pull request's | a recorded row changed or gone fails; a row not recorded is free | a package version other than the stamp fails |
//! | [`Act::Complete`]: a pull request that carries a release label | as `Compare`, and a row not recorded fails | as `Compare` |
//! | [`Act::Record`]: `just record-shipped` | adds every row not recorded, only while the package version is newer than the stamp, and never changes or removes a recorded row | writes the package version |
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

use std::collections::BTreeSet;
use std::fmt;
use std::io::ErrorKind;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use serde::Deserialize;

/// The variable that asks for an act by hand: `record` ([`Act::Record`]) or `complete`
/// ([`Act::Complete`]). Any other value is refused.
pub const VARIABLE: &str = "WHYSHELF_SHIPPED";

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

/// The payload of the event a run of a workflow is for, as far as the act needs it: the
/// names of the labels of its pull request. Every other key is ignored. A payload with no
/// `pull_request` (a push, a manual start) is an event of no pull request, which reads
/// as [`Act::Compare`], not as a payload that cannot be read.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Event {
    #[serde(default)]
    pull_request: Option<PullRequest>,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct PullRequest {
    #[serde(default)]
    labels: Vec<Label>,
}

#[derive(Debug, Clone, Deserialize)]
struct Label {
    name: String,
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
            .is_some_and(|pull| pull.labels.iter().any(|label| labels.contains(&label.name)))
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

/// Every owner's record under the directory, `(owner, held_by)`, by the name of the
/// file; fails on a file that is no record.
#[track_caller]
fn records() -> Vec<(String, String)> {
    let dir = dir();
    // arch-lint: allow(no-sync-io) reason="a crate that supports tests reads and writes the files of the workspace, with no async runtime"
    let entries = match std::fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(error) => crate::fail(format!("{}: {error}", dir.display())),
    };
    let mut found = Vec::new();
    for entry in entries {
        let path = match entry {
            Ok(entry) => entry.path(),
            Err(error) => crate::fail(format!("{}: {error}", dir.display())),
        };
        let Some(owner) = path
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.strip_suffix(".toml"))
        else {
            crate::fail(format!("{}: no record of an owner", path.display()));
        };
        if owner == STAMP {
            continue;
        }
        match Record::parse(&crate::read(&path)) {
            Ok(record) => found.push((owner.to_owned(), record.held_by)),
            Err(refused) => crate::fail(format!("{}: {refused}", path.display())),
        }
    }
    found.sort();
    found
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
    let variable = std::env::var(VARIABLE).ok();
    let event = match std::env::var_os("GITHUB_EVENT_PATH") {
        Some(path) => match event_at(Path::new(&path)) {
            Ok(event) => Some(event),
            Err(refused) => crate::fail(refused.to_string()),
        },
        None => None,
    };
    let labels = release_labels_of(&crate::read(
        &crate::workspace().join(RELEASE_CONFIGURATION),
    ))
    .unwrap_or_else(|refused| crate::fail(refused.to_string()));
    act_of(variable.as_deref(), event.as_ref(), &labels)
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

/// The version of the workspace's packages.
#[track_caller]
fn package_version() -> Release {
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
