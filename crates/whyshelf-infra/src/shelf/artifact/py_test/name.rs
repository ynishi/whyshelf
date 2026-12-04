//! The grammar of the names of the space `py-test`, and of a prefix of them: the one
//! reader of each.
//!
//! A name is `<file>::<segment>(::<segment>)*`, a file ending in `.py` and segments
//! that are Python identifiers as written: the classes outermost first, then the
//! function.

use std::collections::BTreeSet;
use std::fmt;

use whyshelf_core::domain::error::ValueError;
use whyshelf_core::domain::location::RelPath;
use whyshelf_core::domain::nonempty::NonEmptyVec;
use whyshelf_core::domain::shelf::artifact::{
    ArtifactName, PrefixMove, SpacePrefixes, SpaceRenamed,
};

use super::super::file;
use super::super::{Rename, Spelled, after, renamed_tests};
use super::lex::{ident_part, ident_start};

/// The words Python reserves: no segment of a name is one. The soft keywords
/// (`match`, `case`, `type`, `_`) are identifiers.
pub(super) const KEYWORDS: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import",
    "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while",
    "with", "yield",
];

/// A class or a function of a name: an identifier as written, compared code point by
/// code point.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) struct Ident(String);

impl Ident {
    /// The identifier `text` writes, or why it is none.
    pub(super) fn new(text: &str) -> Result<Self, NotAName> {
        if text.is_empty() {
            return Err(NotAName::EmptySegment);
        }
        if text.contains('[') {
            return Err(NotAName::ParameterId(text.to_owned()));
        }
        let mut chars = text.chars();
        let starts = chars.next().is_some_and(ident_start);
        if !starts || !chars.all(ident_part) || KEYWORDS.contains(&text) {
            return Err(NotAName::NoIdentifier(text.to_owned()));
        }
        Ok(Self(text.to_owned()))
    }

    /// The text.
    pub(super) fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Ident {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Why a text is no name of the space.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(super) enum NotAName {
    #[error("no `::` follows the path of the file, so no function is named")]
    NoFunction,
    #[error("the path `{0}` does not end in `.py`")]
    NotPython(String),
    #[error("`{path}` is no path under the root of the project: {why}")]
    NoPath { path: String, why: String },
    #[error("a segment between `::` is empty")]
    EmptySegment,
    #[error(
        "`{0}` holds a parameter id (`[…]`), which names one case that pytest makes as it runs; name the function, which holds every case"
    )]
    ParameterId(String),
    #[error("`{0}` is no Python identifier")]
    NoIdentifier(String),
    #[error("`{0}` does not read back as the file and the segments it was written of")]
    NotReadBack(String),
    #[error("`{name}` is refused as a name: {why}")]
    Refused { name: String, why: String },
}

impl NotAName {
    /// The reason a reading gives.
    pub(super) fn reason(&self) -> String {
        format!("no test name (`<file>.py::<Class>::<function>`): {self}")
    }
}

/// A name of the space, read: the file, then the classes and the function as written.
#[derive(Debug, Clone)]
pub(super) struct TestName {
    pub(super) file: RelPath,
    pub(super) segments: Vec<Spelled<Ident>>,
}

/// What is looked for in one file: the classes, outermost first, and the function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Wanted {
    pub(super) classes: Vec<Ident>,
    pub(super) function: Ident,
}

impl TestName {
    /// The one reader of the grammar of the names (on the page of the module).
    pub(super) fn parse(text: &str) -> Result<Self, NotAName> {
        let Some((file, rest)) = text.split_once("::") else {
            return Err(NotAName::NoFunction);
        };
        if !file.ends_with(".py") {
            return Err(NotAName::NotPython(file.to_owned()));
        }
        let path: RelPath = file.parse().map_err(|e: ValueError| NotAName::NoPath {
            path: file.to_owned(),
            why: e.to_string(),
        })?;
        let segments = rest
            .split("::")
            .map(|part| Ident::new(part).map(|ident| Spelled::new(ident, part)))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            file: path,
            segments,
        })
    }

    /// What is looked for: the segments but the last are classes, the last is the
    /// function.
    pub(super) fn wanted(&self) -> Result<Wanted, NotAName> {
        let mut classes: Vec<Ident> = self.segments.iter().map(|s| s.value.clone()).collect();
        let Some(function) = classes.pop() else {
            return Err(NotAName::NoFunction);
        };
        Ok(Wanted { classes, function })
    }

    /// The name of the test the source writes as `segments` (the classes, then the
    /// function) in the file at `file`, so that a document written in that spelling
    /// meets it (a cover compares names as written). The one place a name is built
    /// from the source; it is read back by the one reader of the grammar
    /// ([`TestName::parse`]) to the same file and the same segments, or it is none,
    /// with why.
    pub(super) fn of(file: &RelPath, segments: &[String]) -> Result<ArtifactName, NotAName> {
        let text = std::iter::once(file.as_str())
            .chain(segments.iter().map(String::as_str))
            .collect::<Vec<_>>()
            .join("::");
        let read = Self::parse(&text)?;
        if read.file != *file
            || read
                .segments
                .iter()
                .map(|s| s.text.as_str())
                .ne(segments.iter().map(String::as_str))
        {
            return Err(NotAName::NotReadBack(text));
        }
        ArtifactName::new(text.as_str()).map_err(|why| NotAName::Refused {
            name: text.clone(),
            why: why.to_string(),
        })
    }
}

/// A prefix of the names of the space, read: of one of two forms, and a text is of one
/// only.
#[derive(Debug, Clone)]
pub(super) enum Prefix {
    /// The parts of the path of a file: a text with no `::` (so `tests/test_a.py` is
    /// this, the parts `tests` and `test_a.py`, and a prefix of the names of a file
    /// only as far as its path goes).
    Path(file::FilePrefix),
    /// A file and the first segments of the path in it: `<file>.py::<segment>` and
    /// more segments after it, each `::` before, each segment as written.
    InFile {
        file: RelPath,
        segments: NonEmptyVec<Spelled<Ident>>,
    },
}

impl Prefix {
    /// The one reader of the prefixes: a text with a `::` is read as a name is
    /// ([`TestName::parse`]), its segments all of the prefix's; one without, as a path
    /// ([`file::FilePrefix::parse`], which drops one `/` at its end).
    pub(super) fn parse(text: &str) -> Result<Self, NotAName> {
        if !text.contains("::") {
            let path = file::FilePrefix::parse(text).map_err(|e: ValueError| NotAName::NoPath {
                path: text.to_owned(),
                why: e.to_string(),
            })?;
            return Ok(Self::Path(path));
        }
        let TestName { file, segments } = TestName::parse(text)?;
        Ok(Self::InFile {
            file,
            segments: NonEmptyVec::from_vec(segments).map_err(|_| NotAName::NoFunction)?,
        })
    }

    /// The name of the same test under `to`, when the test (its `file` and its
    /// `segments`, the classes and then the function, as written) is under this
    /// prefix: of the two forms, the form of this prefix only. None when it is not
    /// under it. The name is built of the parts of `to` as it writes them, then the
    /// rest of the test's as it writes them.
    fn rename(
        &self,
        file: &RelPath,
        segments: &[Spelled<Ident>],
        to: &Result<Self, NotAName>,
    ) -> Option<Rename> {
        match self {
            Self::Path(from) => {
                let parts = file::parts_of(file);
                let rest = from.rest(&parts)?;
                Some(match to {
                    Err(why) => Rename::NoPrefix(why.to_string()),
                    Ok(Self::InFile { .. }) => Rename::OtherForm,
                    Ok(Self::Path(to)) => {
                        let joined: Vec<file::Part> =
                            to.parts().iter().chain(rest).cloned().collect();
                        match file::path_from(&joined) {
                            Ok(path) => built(path.as_str(), segments.iter()),
                            Err(e) => Rename::NoPrefix(e.to_string()),
                        }
                    }
                })
            }
            Self::InFile {
                file: from_file,
                segments: from,
            } => {
                if file != from_file {
                    return None;
                }
                let rest = after(segments, from.iter())?;
                Some(match to {
                    Err(why) => Rename::NoPrefix(why.to_string()),
                    Ok(Self::Path(_)) => Rename::OtherForm,
                    Ok(Self::InFile { file, segments }) => {
                        built(file.as_str(), segments.iter().chain(rest))
                    }
                })
            }
        }
    }
}

/// The name of the file and the segments, each as written, joined with `::`, and the
/// parts it is to be read back as.
fn built<'a>(file: &str, segments: impl Iterator<Item = &'a Spelled<Ident>>) -> Rename {
    let mut text = file.to_owned();
    let mut parts = vec![file.to_owned()];
    for segment in segments {
        text.push_str("::");
        text.push_str(&segment.text);
        parts.push(segment.text.clone());
    }
    Rename::Built { text, parts }
}

/// What this adapter says of a move of a prefix, for the `names` of its space asked
/// about. A prefix is the path of a file, in parts (`tests/test_a.py` is that and
/// nothing more), or a file and the first segments of a path in it
/// (`tests/test_a.py::TestCart`); a name is under one when its file's parts, or its
/// file and the first segments of its path in it, are the prefix's, the same name
/// under `to` being built of `to`'s parts and the rest of the name's, each as it was
/// written. A `from` that cannot be read as either is no prefix of the space's names;
/// a `to` that cannot, or that is of the other form, makes each name under `from`
/// unbuildable, and so does a name built that is no name of the space (a file that
/// does not end in `.py`). A text that is no name is not under any prefix. Nothing is
/// looked for in the text of a name.
pub(super) fn renamed(
    names: &BTreeSet<ArtifactName>,
    of: &PrefixMove,
) -> Result<(SpacePrefixes, SpaceRenamed), ValueError> {
    renamed_tests(
        names,
        of,
        "a path of a file, or a file and a path in it",
        Prefix::parse,
        |from, name, to| {
            let test = TestName::parse(name).ok()?;
            from.rename(&test.file, &test.segments, to)
        },
        |text| {
            let test = TestName::parse(text)?;
            Ok(std::iter::once(test.file.as_str().to_owned())
                .chain(test.segments.into_iter().map(|s| s.text))
                .collect())
        },
    )
}

#[cfg(test)]
#[path = "name_tests.rs"]
mod tests;
