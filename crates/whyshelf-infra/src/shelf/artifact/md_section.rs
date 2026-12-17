//! The adapter of the space of the sections of a Markdown file ([`MARKDOWN`]): a
//! section by the file it is in and the headings that lead to it, read from the text
//! of the file without rendering it.
//!
//! | what | what it does | with |
//! |---|---|---|
//! | [`SpaceAdapter::resolve`] | reads each file named, by the rules of the space `file`, cuts it into its sections once, and finds each section named in it; the bytes of the section, as written, are what is compared | [`file`](mod@file), `pulldown-cmark`, `front_matter` |
//! | [`SpaceAdapter::current`] | the bytes of a named section now | the same |
//! | [`presets`] | the preset of the space: the space, `compare = "bytes"`, `means = "depends"` | values |
//! | the listing | the sections of the Markdown files a selection takes, through the one listing of the spaces of names inside a file | `test_listing` |
//!
//! ```text
//!   name ──<file>::<heading>(::<heading>)*── no ──► not a name (why)
//!     │ yes
//!   the file, by the rules of the space `file`
//!     ├─ no file there ──► absent
//!     ├─ a link out of the root, too large, cannot be read, not UTF-8 ──► cannot tell
//!     └─ cut once into sections (a front matter that is closed set aside)
//!          ├─ a section has the headings ──► there (its bytes, one after another when
//!          │                                  more than one has them)
//!          └─ none has ──► absent
//! ```
//!
//! A text is cut by the headings alone, so no program is run and nothing is rendered:
//! an edit of one section changes that section, and the sections that hold it, and
//! none other.
//!
//! The word of the space, the endings of the files it names and an example of a name
//! are in the table of the formats ([`part`](super::part)), and nowhere else.
//!
//! # The names of the space
//!
//! A name is `<file>::<heading>(::<heading>)*`.
//!
//! - `<file>` is everything before the first `::`: a path of the space `file`
//!   (relative to the root, `/` between parts, no empty, `.` or `..` part), ending in an
//!   ending of the format of this space ([`MARKDOWN`]). A file whose path holds `::`
//!   cannot be named. A path that ends in an ending of another format of the table is
//!   no name: the answer says which space the file is of, and, when that format is only
//!   kept for later, that this whyshelf does not read it yet.
//! - Each heading is the text of a heading of the file, written with `\:` for a `:` and
//!   `\\` for a `\`; any other `\` before a character is a bad escape (the ways to write
//!   it are left free for later). A heading is not empty.
//! - The headings go from the outside in: each is a heading below the one before it. The
//!   number of `#` (the level) is no part of a name; the parent of a heading is the
//!   nearest heading before it of a smaller level, whatever the levels in between.
//! - The text of a heading is what the Markdown reader (`pulldown-cmark`, with no
//!   option on) says its inlines hold, joined: the characters of the text and the code,
//!   those of a link and of an image, with the marks of emphasis, links and images left
//!   out, inline HTML left out, a break as one space, and the white space at its ends
//!   dropped. A footnote is not read, so `[^1]` stays as written; a text in brackets that
//!   the file defines as a link reference is a link, and says its text without the
//!   brackets, as the reader rendering the file would. A heading with no text, or with a
//!   control character, has no name.
//! - A heading that begins with `[` is a name like another here, and `\[` is a bad
//!   escape, so a later format that gives `[` a meaning leaves these names as they are.
//!
//! A text that is not a name is told as such, with why, by the grammar alone, with no
//! I/O.
//!
//! # Positions
//!
//! A name holds no position in a file: it names a section whole.
//!
//! # Equal names
//!
//! Headings are compared code point by code point: the case counts, and nothing is
//! normalized. `a:b` and `a\:b` write one heading and are one name. Two headings that
//! differ only in the marks the reader drops (`*a*` and `a`) have one text, and so are
//! one name.
//!
//! # One thing for a name
//!
//! Two sections or more with the same headings, from the outermost to their own, are
//! one thing: their bytes are joined, one after another, in the order of the file (as
//! `py-test` and `js-test` join twins). No number tells them apart, because a section
//! inserted before them would shift the names after it.
//!
//! # The answers
//!
//! - **there**: one section or more have the headings.
//! - **absent**: the file is there and no section has them (a heading is made only by
//!   the text of the file, so there is no "may be made").
//! - **cannot tell**: a link out of the root, or a broken one, on the path; a file past
//!   the most bytes one is read ([`MAX_FILE_BYTES`]); a file that cannot be read; a file
//!   that is not UTF-8.
//! - **not a name**: the grammar above refuses the text.
//!
//! # What is compared
//!
//! The bytes of a section as written: from the first byte of its heading to the first
//! byte of the next heading of the same or a smaller level, or the end of the file. It
//! holds its sub-sections. The text before the first heading (the preamble) is no
//! section. A front matter is set aside only when `front_matter` says it is closed: a
//! text that opens one and does not close it, a `---` after a mark or blank lines, and
//! a misspelt delimiter are Markdown like any other text. Only the headings of the top
//! level of the document cut it: a heading in a quote, in a list or in an HTML block, and
//! a `#` in fenced code, belong to the section around them.
//!
//! The preset of the space compares bytes and means depends: an edit of a section makes
//! the approvals that name it, or a section that holds it, stale; one of another section
//! does not, and a section that goes away breaks them. The interpretation is version 1.
//!
//! # Where it reads
//!
//! The files under the root of the project, by the rules of the space `file`: a link
//! inside the root is followed, one out of it is not. It declares no build directory.
//!
//! # What it stands on
//!
//! The file a name names, and nothing else: every answer is of its bytes, so a name is
//! in the files it names (the space `file` says where they live, links included).
//!
//! # Listing the names of a selection
//!
//! A selection is one of the space `file`: patterns over the paths of files. The files
//! it takes whose path ends in an ending of this format are read within the bounds of
//! the listing, each cut into its sections, and every section is a name (a parent and
//! its sub-sections alike). A section that no name can be written for (a heading with no
//! text or with a control character, or a name past the most bytes a name has) is
//! counted, not listed, and the listing says "section(s) whose heading cannot be
//! written as a name of the space"; a file that cannot be read whole is a part of the
//! listing, the file whole in the space `file`.
//!
//! # Prefixes
//!
//! A move of a prefix is answered by the grammar alone: a prefix is the path of a file
//! in parts (`a/b`, `a/b.…`) or a file and the first headings of a path in it, each
//! heading with its escapes; a name is under a prefix when its file's parts, or its file
//! and the first headings of its path in it, are the prefix's, and the same name under the
//! new prefix is built of its parts as written.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use whyshelf_core::app::shelf::{
    Answers, CannotSuggest, NameList, NamePlaces, NamePrefixes, NoEarlier, NoReadBack, Side,
    SpaceAdapter, VouchesNothing,
};
use whyshelf_core::domain::error::ValueError;
use whyshelf_core::domain::location::RelPath;
use whyshelf_core::domain::nonempty::{NonBlank, NonEmptyVec};
use whyshelf_core::domain::shelf::artifact::{
    ArtifactName, ArtifactReading, Comparison, InterpretationVersion, NameListing, NotASelection,
    PrefixMove, Selection, SpaceAsks, SpacePrefixes, SpaceReadings, SpaceRenamed, Vouched,
};
use whyshelf_core::domain::shelf::placement::Placement;
use whyshelf_core::domain::shelf::schema::{BuiltinPresets, PresetName, PresetValues, Propagation};
use whyshelf_core::domain::shelf::store::Noticed;

use super::super::state::ProjectTree;
use super::super::state::StateError;
use super::file::{self, Bounded, FileSelection, Item, Lister};
use super::names::{EscapeProblem, escape_part, split_parts, unescape_part};
use super::part::{FileFormat, MARKDOWN, PartFormat};
use super::test_listing::{
    Never, Reached, ReadFault, Step, TestsOfText, WalkBounds, list_tests, said,
};
use super::{Rename, Spelled, after};

mod outline;

use outline::{Found, outline};

/// The most bytes of a file read: the largest file the space `file` reads when it
/// searches for moves ([`ScanLimits::file_bytes`](super::file::ScanLimits::file_bytes));
/// a larger one cannot be told.
pub const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;

/// The version of what this space extracts of a name, the bytes of its section, before
/// a comparison makes a hash of them: raised when that changes (the golden test of this
/// module fixes it).
const INTERPRETATION: InterpretationVersion = InterpretationVersion::FIRST;

/// The comparison the preset of the space makes.
const PRESET_COMPARE: &str = "bytes";

/// The presets this adapter offers: one, named as its space is, for a link to the
/// sections of Markdown files that shows a document holds, standing on the bytes of each
/// (`compare = "bytes"`, `means = "depends"`): an edit of a section makes the approvals
/// that name it stale, one of another section does not, and a section that goes away
/// breaks them. The one definition of the preset.
pub fn presets() -> BuiltinPresets {
    let space = MARKDOWN.space();
    let values = PresetValues {
        space: Some(space.to_owned()),
        compare: Some(PRESET_COMPARE.to_owned()),
        ignore: None,
        means: Some(Propagation::Depends),
    };
    match PresetName::new(space) {
        Ok(name) => BuiltinPresets::from([(name, values)]),
        // Not a name: no preset. The test of this module holds it to be one.
        Err(_) => BuiltinPresets::new(),
    }
}

/// Why the sections could not be resolved.
#[derive(Debug, thiserror::Error)]
pub enum MdSectionError {
    /// The state of the project could not be read at the side asked.
    #[error(transparent)]
    State(#[from] StateError),
    /// The domain refused a reason this adapter gave (a bug if it ever happens: the
    /// reason is never blank).
    #[error("the domain refused a reason of the adapter")]
    Reason(#[from] ValueError),
}

/// The space of the sections of a Markdown file: it answers a move of a prefix, cannot
/// suggest where a section moved, keeps nothing by address, lists the sections of the
/// files a selection takes, and says where a section lives (the file it names).
impl SpaceAdapter for MdSectionSpace {
    type Error = MdSectionError;
    type Prefixes = Answers;
    type Suggest = CannotSuggest;
    type ReadBack = NoReadBack;
    type List = Answers;
    type Places = Answers;
    type Earlier = NoEarlier;
    type Vouch = VouchesNothing;

    fn space(&self) -> &str {
        MARKDOWN.space()
    }

    fn presets(&self) -> BuiltinPresets {
        presets()
    }

    fn interpretation(&self) -> InterpretationVersion {
        INTERPRETATION
    }

    /// Its readings make no address, so they tell nothing of the store.
    async fn resolve(
        &self,
        side: Side,
        asks: &SpaceAsks,
        _: &Vouched,
    ) -> Result<Noticed<SpaceReadings>, MdSectionError> {
        self.resolve_at(side, asks).await.map(Noticed::quiet)
    }

    async fn current(
        &self,
        side: Side,
        name: &ArtifactName,
        _: &Vouched,
    ) -> Result<Option<Vec<u8>>, MdSectionError> {
        self.current_at(side, name).await
    }
}

impl NamePrefixes for MdSectionSpace {
    fn renamed(
        &self,
        names: &BTreeSet<ArtifactName>,
        of: &PrefixMove,
    ) -> Result<(SpacePrefixes, SpaceRenamed), MdSectionError> {
        renamed(names, of).map_err(MdSectionError::Reason)
    }
}

impl NameList for MdSectionSpace {
    /// A selection is one of the space `file`: patterns over the paths of files.
    fn select(&self, selection: &Selection) -> Result<(), NotASelection> {
        FileSelection::read(selection).map(|_| ())
    }

    /// The sections of the Markdown files the selection takes at `side`: the module
    /// page, "Listing the names of a selection". Where Git cannot read the repository to
    /// list the files, its refusal is told beside the listing.
    async fn list(
        &self,
        side: Side,
        selection: &Selection,
        _: &Vouched,
    ) -> Result<Noticed<NameListing>, MdSectionError> {
        self.state.reads(side)?;
        list_tests(
            &self.lister,
            &self.state,
            side,
            selection,
            MARKDOWN.endings(),
            &Sections,
        )
        .await
    }
}

impl NamePlaces for MdSectionSpace {
    /// A section lives, whole, in the files of its own file: the space `file` says
    /// where a path lives (a link inside the root is the link and what it leads to), or
    /// that it lives nowhere (a link out of the root).
    async fn places(
        &self,
        side: Side,
        names: &BTreeSet<ArtifactName>,
    ) -> Result<BTreeMap<ArtifactName, Placement>, MdSectionError> {
        self.state.reads(side)?;
        let mut placed = BTreeMap::new();
        for name in names {
            let placement = match SectionName::parse(name.as_str()) {
                Ok(section) => file::placed_only(&self.state, side, &section.file).await?,
                Err(why) => Placement::Unplaced(reason(why.reason())?),
            };
            placed.insert(name.clone(), placement);
        }
        Ok(placed)
    }
}

/// The sections of the Markdown files of a project.
#[derive(Debug, Clone)]
pub struct MdSectionSpace {
    /// The tree of the project the files are read from.
    state: ProjectTree,
    /// The files a selection takes, the bounds of a listing, and the most bytes of a
    /// file read ([`MAX_FILE_BYTES`]): one value for each, for the listing and the
    /// reading alike.
    lister: Lister,
}

impl MdSectionSpace {
    /// The sections in the files of the project `state` reads.
    pub fn on(state: ProjectTree) -> Self {
        Self {
            lister: Lister::on(state.clone(), MAX_FILE_BYTES),
            state,
        }
    }

    /// The sections in the files under `root`, read at one side (the root as it is).
    #[cfg(test)]
    fn new(root: std::path::PathBuf) -> Self {
        Self::on(ProjectTree::files(
            super::super::state::files::FileStates::new(root),
        ))
    }

    /// The same, listing within `limits`.
    #[cfg(test)]
    fn with_limits(mut self, limits: super::file::ScanLimits) -> Self {
        self.lister = self.lister.with_limits(limits);
        self
    }

    /// The same, a file being read up to `max_file` bytes.
    #[cfg(test)]
    fn with_max_file(mut self, max_file: u64) -> Self {
        self.lister = self.lister.with_max_file(max_file);
        self
    }

    /// For each name, as the project is at `side`: not a name, the hash of the bytes of
    /// its section under each comparison asked, absent, or cannot tell (with why). Every
    /// name asked about has an answer; each file is read and cut once.
    async fn resolve_at(
        &self,
        side: Side,
        asks: &SpaceAsks,
    ) -> Result<SpaceReadings, MdSectionError> {
        self.state.reads(side)?;
        let mut readings = SpaceReadings::new();
        let mut by_file: BTreeMap<RelPath, Vec<Asked<'_>>> = BTreeMap::new();
        for (name, comparisons) in asks {
            match SectionName::parse(name.as_str()) {
                Ok(section) => {
                    let wanted = section.values();
                    by_file
                        .entry(section.file)
                        .or_default()
                        .push((name, comparisons, wanted));
                }
                Err(why) => {
                    readings.insert(
                        name.clone(),
                        ArtifactReading::not_a_name(reason(why.reason())?),
                    );
                }
            }
        }
        for (path, asked) in by_file {
            let wants = asked
                .iter()
                .map(|(_, comparisons, wanted)| ((*comparisons).clone(), wanted.clone()))
                .collect();
            let told = self.read_in(side, &path, wants).await?;
            for ((name, _, _), reading) in asked.into_iter().zip(told) {
                readings.insert(name.clone(), reading);
            }
        }
        Ok(readings)
    }

    /// The bytes of the section a name names as the project is at `side`, or none when
    /// the name is none, or the section is not there or cannot be told.
    async fn current_at(
        &self,
        side: Side,
        name: &ArtifactName,
    ) -> Result<Option<Vec<u8>>, MdSectionError> {
        self.state.reads(side)?;
        let Ok(section) = SectionName::parse(name.as_str()) else {
            return Ok(None);
        };
        let Source::Bytes(bytes) = self.source_at(side, &section.file).await else {
            return Ok(None);
        };
        let wanted = section.values();
        let found = super::on_blocking(bytes.len(), move || {
            let text = String::from_utf8(bytes).ok()?;
            match outline(&text).find(&text, &wanted) {
                Found::There(bytes) => Some(bytes),
                Found::Absent => None,
            }
        })
        .await;
        Ok(found.ok().flatten())
    }

    /// What each of `wants` (the comparisons asked, and the headings wanted) comes to in
    /// the file at `path`, in their order: the file is read as the space `file` reads
    /// one, then decoded, cut into its sections, found in and hashed once, on a blocking
    /// thread when it is large.
    async fn read_in(
        &self,
        side: Side,
        path: &RelPath,
        wants: Vec<(BTreeSet<Comparison>, Vec<String>)>,
    ) -> Result<Vec<ArtifactReading>, MdSectionError> {
        let count = wants.len();
        let every = |why: Untellable| -> Result<Vec<ArtifactReading>, MdSectionError> {
            Ok(vec![
                ArtifactReading::cannot_tell(reason(why.to_string())?);
                count
            ])
        };
        let bytes = match self.source_at(side, path).await {
            Source::Bytes(bytes) => bytes,
            Source::NoFile => return Ok(vec![ArtifactReading::absent(); count]),
            Source::Untold(why) => return every(why),
        };
        let at = path.clone();
        let len = bytes.len();
        let told = super::on_blocking(len, move || readings_of(&at, bytes, &wants)).await;
        match told {
            Ok(told) => Ok(told?),
            Err(why) => every(Untellable::Stopped {
                path: path.clone(),
                why,
            }),
        }
    }

    /// The bytes of the file at `path` at `side`, read by the rules of the space `file`
    /// up to the most bytes a file is read (its size looked at before it is opened), or
    /// what keeps them from being read.
    async fn source_at(&self, side: Side, path: &RelPath) -> Source {
        let max = self.lister.max_file();
        let unreadable = |why: String| {
            Source::Untold(Untellable::Unreadable {
                path: path.clone(),
                why,
            })
        };
        match file::read_within(&self.state, side, path, max).await {
            Ok(Bounded::Bytes(bytes)) => Source::Bytes(bytes),
            Ok(Bounded::NoFile) => Source::NoFile,
            Ok(Bounded::Outside) => Source::Untold(Untellable::Outside(path.clone())),
            Ok(Bounded::TooLarge) => Source::Untold(Untellable::TooLarge {
                path: path.clone(),
                max,
            }),
            Ok(Bounded::Untold(why)) => unreadable(why.as_str().to_owned()),
            Err(e) => unreadable(e.to_string()),
        }
    }
}

/// A name asked about, the comparisons asked of it, and the headings it wants.
type Asked<'a> = (&'a ArtifactName, &'a BTreeSet<Comparison>, Vec<String>);

/// What each of `wants` comes to in the file at `path` whose bytes are `bytes`: pure.
fn readings_of(
    path: &RelPath,
    bytes: Vec<u8>,
    wants: &[(BTreeSet<Comparison>, Vec<String>)],
) -> Result<Vec<ArtifactReading>, ValueError> {
    let Ok(text) = String::from_utf8(bytes) else {
        let why = reason_of(Untellable::NotUtf8(path.clone()).to_string())?;
        return Ok(vec![ArtifactReading::cannot_tell(why); wants.len()]);
    };
    let outline = outline(&text);
    Ok(wants
        .iter()
        .map(|(comparisons, wanted)| match outline.find(&text, wanted) {
            Found::There(bytes) => ArtifactReading::of_bytes(&bytes, comparisons, None),
            Found::Absent => ArtifactReading::absent(),
        })
        .collect())
}

/// The domain's reason of a text this adapter wrote.
fn reason(why: String) -> Result<NonBlank, MdSectionError> {
    Ok(reason_of(why)?)
}

/// The domain's reason of a text this adapter wrote, refused only as a value.
fn reason_of(why: String) -> Result<NonBlank, ValueError> {
    NonBlank::new(why)
}

/// What a file is for a reading of its sections: its bytes, no file there, or why it
/// cannot be told.
enum Source {
    Bytes(Vec<u8>),
    NoFile,
    Untold(Untellable),
}

/// Why a section cannot be told.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
enum Untellable {
    #[error(
        "a symbolic link on the path of {0} leads outside the root of the project, or is broken: nothing is read through it"
    )]
    Outside(RelPath),
    #[error("{path} is larger than {max} bytes, and is not read")]
    TooLarge { path: RelPath, max: u64 },
    #[error("{path} cannot be read: {why}")]
    Unreadable { path: RelPath, why: String },
    #[error("{0} is not UTF-8, so it is no Markdown text")]
    NotUtf8(RelPath),
    #[error("the reading of {path} stopped: {why}")]
    Stopped { path: RelPath, why: String },
}

/// Why a text is no name of the space.
#[derive(Debug, Clone, PartialEq, Eq)]
enum NotAName {
    /// No `::` follows the path of the file.
    NoHeading,
    /// A heading holds a `\` that is no escape, with it and the character after it.
    BadEscape(String),
    /// A heading between two `::` is empty.
    EmptyHeading,
    /// The text before the first `::` is no path under the root.
    NoPath { path: String, why: String },
    /// The path ends in an ending of another format of the table.
    OtherFormat { path: String, format: PartFormat },
    /// The path ends in no ending of the table.
    NotThisFormat { path: String },
}

impl NotAName {
    /// The reason a reading gives.
    fn reason(&self) -> String {
        format!(
            "no name of a section (`<file>::<heading>(::<heading>)*`): {}",
            self.why()
        )
    }

    /// Why, without the form the name is to have.
    fn why(&self) -> String {
        match self {
            Self::NoHeading => {
                "no `::` follows the path of the file, so no section is named".to_owned()
            }
            Self::BadEscape(escape) => format!(
                "a heading holds `{escape}`, and only `\\:` and `\\\\` are escapes in a heading"
            ),
            Self::EmptyHeading => "a heading between `::` is empty".to_owned(),
            Self::NoPath { path, why } => {
                format!("`{path}` is no path under the root of the project: {why}")
            }
            Self::OtherFormat { path, format } => match format {
                PartFormat::Reserved(kept) => format!(
                    "`{path}` is a file of the space `{}`, kept for {}, which this whyshelf does not read yet",
                    format.space(),
                    NonBlank::from(kept.held_for())
                ),
                PartFormat::Read(_) => format!(
                    "`{path}` is a file of the space `{}`; name its parts there",
                    format.space()
                ),
            },
            Self::NotThisFormat { path } => {
                let endings: Vec<String> = MARKDOWN
                    .endings()
                    .iter()
                    .map(|ending| format!("`{ending}`"))
                    .collect();
                format!(
                    "`{path}` is no Markdown file (its endings are {})",
                    endings.join(" or ")
                )
            }
        }
    }
}

impl fmt::Display for NotAName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.why())
    }
}

impl From<EscapeProblem> for NotAName {
    /// A heading that is empty, or that holds an escape no name has.
    fn from(problem: EscapeProblem) -> Self {
        match problem {
            EscapeProblem::Empty => Self::EmptyHeading,
            EscapeProblem::BadEscape(escape) => Self::BadEscape(escape),
        }
    }
}

/// A name of the space, read: the file, and the headings as written and as read.
#[derive(Debug, Clone)]
struct SectionName {
    file: RelPath,
    headings: NonEmptyVec<Spelled<String>>,
}

impl SectionName {
    /// The one reader of the grammar of the names (on the page of the module).
    fn parse(text: &str) -> Result<Self, NotAName> {
        let parts = split_parts(text);
        let Some((file, headings)) = parts.split_first() else {
            return Err(NotAName::NoHeading);
        };
        if headings.is_empty() {
            return Err(NotAName::NoHeading);
        }
        let path: RelPath = file.parse().map_err(|e: ValueError| NotAName::NoPath {
            path: (*file).to_owned(),
            why: e.to_string(),
        })?;
        match PartFormat::of_path(&path) {
            FileFormat::Of(format) if format == MARKDOWN => {}
            FileFormat::Of(format) => {
                return Err(NotAName::OtherFormat {
                    path: (*file).to_owned(),
                    format,
                });
            }
            FileFormat::Other => {
                return Err(NotAName::NotThisFormat {
                    path: (*file).to_owned(),
                });
            }
        }
        let written = headings
            .iter()
            .map(|heading| {
                unescape_part(heading)
                    .map(|read| Spelled::new(read, heading))
                    .map_err(NotAName::from)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let headings = NonEmptyVec::from_vec(written).map_err(|_| NotAName::NoHeading)?;
        Ok(Self {
            file: path,
            headings,
        })
    }

    /// The headings as read, outermost first.
    fn values(&self) -> Vec<String> {
        self.headings
            .iter()
            .map(|heading| heading.value.clone())
            .collect()
    }

    /// The headings as written, outermost first.
    fn spelled(&self) -> Vec<Spelled<String>> {
        self.headings.iter().cloned().collect()
    }
}

/// The name of the section of the file at `file` that the headings (each as read, not
/// escaped) lead to, written as the grammar writes it, or none when no name is: a path
/// that holds `::` is read as other parts, and a text is a name only as far as a name
/// goes (not empty, at most the most bytes a name has, no control character). The one
/// place a name is written.
fn written(file: &RelPath, headings: &[&str]) -> Option<ArtifactName> {
    if file.as_str().contains("::") {
        return None;
    }
    let mut text = file.as_str().to_owned();
    for heading in headings {
        text.push_str("::");
        text.push_str(&escape_part(heading));
    }
    ArtifactName::new(&text).ok()
}

/// A prefix of the names of the space, read: of one of two forms, and a text is of one
/// only.
#[derive(Debug, Clone)]
enum SectionPrefix {
    /// The parts of the path of a file: a text with no `::` that no `\` escapes, a
    /// prefix of the names of a file only as far as its path goes.
    FileParts(file::FilePrefix),
    /// A file and the first headings of the path in it: the file and one heading or
    /// more, each `::` before, each heading with its escapes read and as written.
    Headings {
        file: RelPath,
        headings: NonEmptyVec<Spelled<String>>,
    },
}

impl SectionPrefix {
    /// The one reader of the prefixes: a text with a `::` that no `\` escapes is read as
    /// a name is ([`SectionName::parse`]), its headings all of the prefix's; one
    /// without, as a path ([`file::FilePrefix::parse`], which drops one `/` at its end).
    fn parse(text: &str) -> Result<Self, NotAName> {
        if split_parts(text).len() == 1 {
            let path = file::FilePrefix::parse(text).map_err(|e: ValueError| NotAName::NoPath {
                path: text.to_owned(),
                why: e.to_string(),
            })?;
            return Ok(Self::FileParts(path));
        }
        let SectionName { file, headings } = SectionName::parse(text)?;
        Ok(Self::Headings { file, headings })
    }

    /// The name of the same section under `to`, when the section (its `file` and its
    /// `headings`, as written) is under this prefix: of the two forms, the form of this
    /// prefix only. None when it is not under it. The name is built of the parts of `to`
    /// as it writes them, then the rest of the section's as it writes them: a heading
    /// keeps the escapes it was typed with.
    fn rename(
        &self,
        file: &RelPath,
        headings: &[Spelled<String>],
        to: &Result<Self, NotAName>,
    ) -> Option<Rename> {
        match self {
            Self::FileParts(from) => {
                let parts = file::parts_of(file);
                let rest = from.rest(&parts)?;
                Some(match to {
                    Err(why) => Rename::NoPrefix(why.to_string()),
                    Ok(Self::Headings { .. }) => Rename::OtherForm,
                    Ok(Self::FileParts(to)) => {
                        let joined: Vec<file::Part> =
                            to.parts().iter().chain(rest).cloned().collect();
                        match file::path_from(&joined) {
                            Ok(path) => rebuilt(path.as_str(), headings.iter()),
                            Err(e) => Rename::NoPrefix(e.to_string()),
                        }
                    }
                })
            }
            Self::Headings {
                file: from_file,
                headings: from,
            } => {
                if file != from_file {
                    return None;
                }
                let rest = after(headings, from.iter())?;
                Some(match to {
                    Err(why) => Rename::NoPrefix(why.to_string()),
                    Ok(Self::FileParts(_)) => Rename::OtherForm,
                    Ok(Self::Headings { file, headings }) => {
                        rebuilt(file.as_str(), headings.iter().chain(rest))
                    }
                })
            }
        }
    }
}

/// The name of the file and the headings, each as written, joined with `::`, and the
/// parts it is to be read back as.
fn rebuilt<'a>(file: &str, headings: impl Iterator<Item = &'a Spelled<String>>) -> Rename {
    let mut text = file.to_owned();
    let mut parts = vec![file.to_owned()];
    for heading in headings {
        text.push_str("::");
        text.push_str(&heading.text);
        parts.push(heading.text.clone());
    }
    Rename::Built { text, parts }
}

/// What this adapter says of a move of a prefix, for the `names` of its space asked
/// about. A prefix is the path of a file, in parts, or a file and the first headings of
/// a path in it (with `\:` and `\\` read as in a name); a name is under one when its
/// file's parts, or its file and the first headings of its path in it, are the prefix's
/// (headings are compared as read, escapes undone), the same name under `to` being built
/// of `to`'s parts and the rest of the name's, each as it was written, an escape
/// included. A `from` that cannot be read as either is no prefix of the space's names; a
/// `to` that cannot, or that is of the other form, makes each name under `from`
/// unbuildable, and so does a name built that is read back as other parts than were
/// joined, or is no name. A text that is no name is not under any prefix. Nothing is
/// looked for in the text of a name.
fn renamed(
    names: &BTreeSet<ArtifactName>,
    of: &PrefixMove,
) -> Result<(SpacePrefixes, SpaceRenamed), ValueError> {
    super::renamed_tests(
        names,
        of,
        "a path of a file, or a file and headings in it",
        SectionPrefix::parse,
        |from, name, to| {
            let section = SectionName::parse(name).ok()?;
            from.rename(&section.file, &section.spelled(), to)
        },
        |text| {
            let section = SectionName::parse(text)?;
            Ok(std::iter::once(section.file.as_str().to_owned())
                .chain(section.spelled().into_iter().map(|heading| heading.text))
                .collect())
        },
    )
}

/// What the one listing of the spaces of names inside a file ([`list_tests`]) asks of
/// this adapter: the sections of a text, and its words for a file that could not be
/// read. Pure.
#[derive(Debug, Clone, Copy)]
struct Sections;

impl TestsOfText for Sections {
    /// It needs no other file: it answers at once.
    type Pending = Never;

    fn tests_of(&self, path: &RelPath, text: &str) -> Step<Never> {
        Step::Done(Ok(outline(text).names(path)))
    }

    fn resume(&self, pending: Never, _: Reached) -> Step<Never> {
        match pending {}
    }

    fn unread_why(&self, path: &RelPath, fault: &ReadFault) -> NonBlank {
        let path = path.clone();
        let why = match fault {
            ReadFault::TooLarge { max } => Untellable::TooLarge { path, max: *max },
            ReadFault::Gone => Untellable::Unreadable {
                path,
                why: "no file is there now".to_owned(),
            },
            ReadFault::Outside => Untellable::Outside(path),
            ReadFault::Unreadable(why) => Untellable::Unreadable {
                path,
                why: why.clone(),
            },
            ReadFault::NotUtf8 => Untellable::NotUtf8(path),
            ReadFault::Stopped(why) => Untellable::Stopped {
                path,
                why: why.clone(),
            },
        };
        said(why.to_string())
    }

    fn walk_bounds(&self) -> WalkBounds {
        WalkBounds::NONE
    }

    fn item(&self) -> Item {
        Item::Sections
    }
}

#[cfg(test)]
#[path = "md_section_tests.rs"]
mod tests;
