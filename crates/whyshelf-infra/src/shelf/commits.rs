//! Reading the map of who commits under which name, `.whyshelf/commits.toml`: what is
//! at its path at a side, and whether the directory of the ledger is a link there.
//!
//! The file is read through the state of the project at the side asked
//! ([`StateRead::read`]). A link at the path, or at a directory above it, is then
//! followed as the system (or the Git tree) resolves it, to tell what is behind it: a
//! link with nothing behind it is [`CommitsReading::Absent`], at every side, and anything
//! else behind a link (a file of any size, a directory) is [`CommitsReading::ThroughLink`],
//! as a project with no map has no rule and nothing to share, whatever the layout of
//! `.whyshelf`. A directory at the path, and a
//! kind of file the state cannot tell, are [`CommitsReading::NotAFile`]. A file is read
//! within [`MOST_BYTES`]; its content is the TOML of `CommitsDto`, translated here to
//! the plain values of the domain ([`CommitsDecl`]) and to nothing else: whether those
//! make a sound map is the domain's. Beside what it reads as, a file's content is
//! named as the side keeps it (`ProjectTree::stored`), whatever it reads as.
//!
//! | what is at the path | answer |
//! |---|---|
//! | nothing | [`CommitsReading::Absent`] |
//! | a link, there or above, with nothing behind it | [`CommitsReading::Absent`] |
//! | a link, there or above, with anything behind it; in a revision of Git, also one that leaves the tree or cannot be resolved | [`CommitsReading::ThroughLink`] |
//! | a link in a directory that the system cannot resolve (a loop) or may not look at | an error of the state, never `Absent` |
//! | a directory | [`CommitsReading::NotAFile`] of [`NotAFile::Dir`] |
//! | what the state cannot tell | [`CommitsReading::NotAFile`] of [`NotAFile::Untold`] |
//! | a file longer than the bound | [`CommitsUnread::TooLarge`] |
//! | a file that is not UTF-8 | [`CommitsUnread::NotText`] |
//! | text that is not TOML, or not of the form (a key it does not know, a `ran_for` without both keys) | [`CommitsUnread::NotTheForm`], with the reader's words |
//! | the form | the [`CommitsDecl`] |

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde::Deserialize;
use whyshelf_core::app::shelf::{
    AtSide, ByteBound, CommitsRead, CommitsReading, Linked, Side, StateRead,
};
use whyshelf_core::domain::location::RelPath;
use whyshelf_core::domain::shelf::commits::{
    CommitsDecl, CommitsUnread, IdentityDecl, NotAFile, RanForDecl,
};
use whyshelf_core::domain::shelf::stored::StoredAt;

use super::state::paths::nothing_allowed;
use super::state::{ProjectTree, StateError};

/// The most bytes of the map read: past them it is [`CommitsUnread::TooLarge`].
pub const MOST_BYTES: u64 = 1024 * 1024;

/// The map of who commits under which name, and the directory of the ledger, read at
/// either side of the tree of the project.
#[derive(Debug, Clone)]
pub struct CommitsToml {
    /// The tree the file is read from.
    state: ProjectTree,
    /// The file, as the project names it (`.whyshelf/commits.toml`).
    file: RelPath,
    /// The directory of the ledger, as the project names it (`.whyshelf/ledger`).
    ledger: RelPath,
}

impl CommitsToml {
    /// The map at `file` and the ledger at `ledger`, read from `state`.
    pub fn on(state: ProjectTree, file: RelPath, ledger: RelPath) -> Self {
        Self {
            state,
            file,
            ledger,
        }
    }
}

/// Why what is at the path of the map, or of the ledger, could not be read at all.
#[derive(Debug, thiserror::Error)]
pub enum CommitsError {
    /// The state of the tree could not be read.
    #[error(transparent)]
    State(#[from] StateError),
    /// The state answered nothing for the name it was asked (a bug if it ever happens).
    #[error("the state of the tree gave no answer for {}", .path.display())]
    NoAnswer {
        /// The name, as the side writes it.
        path: PathBuf,
    },
}

/// The map as TOML writes it. A key it does not know is no map.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CommitsDto {
    #[serde(default)]
    keepers: Vec<String>,
    #[serde(default, rename = "identity")]
    identities: Vec<IdentityDto>,
}

/// One `[[identity]]`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct IdentityDto {
    id: String,
    #[serde(default)]
    emails: Vec<String>,
    #[serde(default)]
    names: Vec<String>,
    #[serde(default)]
    ran_for: Option<RanForDto>,
}

/// A `ran_for`: both keys required (a missing one is no map); an empty list is the
/// domain's problem to tell.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RanForDto {
    names: Vec<String>,
    kinds: Vec<String>,
}

/// The plain values of the domain, field by field.
fn decl_of(dto: CommitsDto) -> CommitsDecl {
    CommitsDecl {
        keepers: dto.keepers,
        identities: dto
            .identities
            .into_iter()
            .map(|identity| IdentityDecl {
                id: identity.id,
                emails: identity.emails,
                names: identity.names,
                ran_for: identity.ran_for.map(|ran_for| RanForDecl {
                    names: ran_for.names,
                    kinds: ran_for.kinds,
                }),
            })
            .collect(),
    }
}

/// What the bytes of the file read as.
fn read_as(bytes: Vec<u8>) -> Result<CommitsDecl, CommitsUnread> {
    if !u64::try_from(bytes.len()).is_ok_and(|len| len <= MOST_BYTES) {
        return Err(CommitsUnread::TooLarge { most: MOST_BYTES });
    }
    let text = String::from_utf8(bytes).map_err(|_| CommitsUnread::NotText)?;
    toml::from_str::<CommitsDto>(&text)
        .map(decl_of)
        .map_err(|error| CommitsUnread::NotTheForm {
            detail: error.message().to_owned(),
        })
}

impl CommitsRead for CommitsToml {
    type Error = CommitsError;

    async fn read(&self, side: Side) -> Result<CommitsReading, CommitsError> {
        let names = BTreeSet::from([self.file.clone()]);
        let mut read = self
            .state
            .read(side, &names, ByteBound::at_most(MOST_BYTES))
            .await?;
        let answer = read
            .remove(&self.file)
            .ok_or_else(|| CommitsError::NoAnswer {
                path: self
                    .state
                    .path_of(side, &self.file)
                    .unwrap_or_else(|_| PathBuf::from(self.file.as_str())),
            })??;
        Ok(match answer {
            AtSide::Absent => CommitsReading::Absent,
            // A link on the way is told only where something is behind it: a project
            // whose `.whyshelf` leads to a directory with no map has none, as any.
            AtSide::Elsewhere { .. } => {
                if nothing_allowed(&self.state, side, &self.file).await? {
                    CommitsReading::Absent
                } else {
                    CommitsReading::ThroughLink
                }
            }
            AtSide::Dir => CommitsReading::NotAFile(NotAFile::Dir),
            AtSide::Untold(why) => CommitsReading::NotAFile(NotAFile::Untold(why)),
            AtSide::There(bytes) => {
                let stored = match self.state.stored(side, &names).await?.remove(&self.file) {
                    Some(StoredAt::Content(stored)) => stored,
                    // Read as a file with no link on its way, and not named so: what is
                    // there changed under the reading.
                    Some(StoredAt::ThroughLink) => return Ok(CommitsReading::ThroughLink),
                    None => {
                        return Err(CommitsError::NoAnswer {
                            path: self.state.path_of(side, &self.file)?,
                        });
                    }
                };
                CommitsReading::Read {
                    decl: read_as(bytes),
                    stored,
                }
            }
        })
    }

    async fn ledger_linked(&self, side: Side) -> Result<Linked, CommitsError> {
        let names = BTreeSet::from([self.ledger.clone()]);
        let looked = self
            .state
            .look(side, &names)
            .await?
            .remove(&self.ledger)
            .transpose()?;
        Ok(match looked {
            Some(AtSide::Elsewhere { .. }) => Linked::ThroughLink,
            _ => Linked::Direct,
        })
    }
}

#[cfg(test)]
#[path = "commits_tests.rs"]
mod tests;
