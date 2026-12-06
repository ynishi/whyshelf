//! The one listing of the spaces of tests (`rust-test`, `py-test`): the files a
//! selection takes, read within the bounds, each walked for the tests it holds, and
//! the names, the parts and the causes that come of them.
//!
//! This module owns every judgement of a listing that is not about a language:
//!
//! - the files taken ([`Lister::taken`]) and the ending of their path;
//! - the bound of files, the bound of bytes in all and the bound of names;
//! - reading each file ([`file::read_within`]), telling a file past the bytes the
//!   listing may still read from one too large for any file;
//! - a file gone since it was listed, outside the root, or unreadable;
//! - the UTF-8 decode, and the blocking thread ([`on_blocking`](super::on_blocking),
//!   the module's one rule for inputs over 1 MiB);
//! - the parts and the causes ([`file::listing`]).
//!
//! An adapter gives only what a text holds, as pure, synchronous functions of it
//! ([`TestsOfText`]): the tests of a text, and its own words for a file that could not
//! be read. This module writes no why about a file; the one why it writes is the
//! listing's own, that it stops after the bytes it may read.
//!
//! ```text
//!   list_tests(selection, ending, adapter)
//!     └─ the files taken ── for each ──► walk (private)
//!                                          ├─ PastBytes ────────────► the listing stops
//!                                          ├─ Unread(why) ──────────► a part, Unread
//!                                          └─ Read(FileTests)
//!                                               ├─ Whole(tests) ───► the names
//!                                               └─ MayHoldMore ────► the names, and a part
//! ```

use std::collections::BTreeSet;
use std::num::NonZeroUsize;

use whyshelf_core::app::shelf::Side;
use whyshelf_core::domain::error::ValueError;
use whyshelf_core::domain::location::RelPath;
use whyshelf_core::domain::nonempty::{NonBlank, TextLiteral};
use whyshelf_core::domain::shelf::artifact::{
    ArtifactName, ListingPart, NameListing, PartRead, Selection,
};
use whyshelf_core::domain::shelf::store::Noticed;

use super::super::state::{ProjectTree, StateError};
use super::file::{self, Bounded, Cause, FileSelection, Lister, Take, Taken, Unit};

/// The words of a why that came out blank, which no adapter is to write.
const NO_WHY: TextLiteral = TextLiteral::new("the file cannot be walked");

/// The domain's reason of a text an adapter wrote: a blank one (a bug) is told in a
/// word of the listing's, never as an error of a pure function.
pub(super) fn said(why: String) -> NonBlank {
    NonBlank::new(why).unwrap_or_else(|_| NonBlank::from(NO_WHY))
}

/// The tests one adapter of tests finds in the text of a file, and how it says why a
/// file is not listed whole. Pure: no I/O, no async, no state.
pub(super) trait TestsOfText: Clone + Send + Sync + 'static {
    /// The tests of the file `path` whose text is `text`, or the adapter's whole why
    /// when the text cannot be walked (it does not lex, nests too deep).
    fn tests_of(&self, path: &RelPath, text: &str) -> Result<FileTests, NonBlank>;

    /// The adapter's words for a file that could not be read, so that its listing says
    /// what it says today.
    fn unread_why(&self, path: &RelPath, fault: &ReadFault) -> NonBlank;
}

/// The tests found in one text.
pub(super) enum FileTests {
    /// Every test of the file.
    Whole(Vec<ListedTest>),
    /// The tests found, and the adapter's whole why the file may hold more.
    MayHoldMore {
        found: Vec<ListedTest>,
        why: NonBlank,
    },
}

/// One test found, as the listing counts it.
pub(super) enum ListedTest {
    /// A name of the space.
    Named(ArtifactName),
    /// A test whose name cannot be written as a name of the space: counted, not
    /// listed.
    Unwritable,
}

/// Why a file taken could not be read, as the shared reading tells it.
pub(super) enum ReadFault {
    /// The file is larger than `max` bytes, the most a file may be.
    TooLarge { max: u64 },
    /// The listing saw the file, and no file is there now.
    Gone,
    /// A symbolic link on the path leads outside the root, or is broken.
    Outside,
    /// The file is there and cannot be read, and why.
    Unreadable(String),
    /// The file is not UTF-8.
    NotUtf8,
    /// The blocking thread stopped, and why.
    Stopped(String),
}

/// What reading and walking one file came to: private to this module.
enum FileWalk {
    /// The tests the text holds.
    Read(FileTests),
    /// The file is not listed whole, in the adapter's words.
    Unread(NonBlank),
    /// The file is larger than the bytes the listing may still read.
    PastBytes,
}

/// The reader of the files of one listing: the one place a file is read and walked.
struct Reading<'a, T> {
    lister: &'a Lister,
    state: &'a ProjectTree,
    side: Side,
    tests: &'a T,
}

impl<T: TestsOfText> Reading<'_, T> {
    /// What the file at `path` comes to, with the bytes read for it, when the listing
    /// may still read `left` bytes. The size of the file is looked at before it is
    /// opened, so no file is read past the bytes left.
    async fn walk(&self, path: &RelPath, left: u64) -> (FileWalk, u64) {
        let max = self.lister.max_file();
        let fault = |fault: ReadFault| FileWalk::Unread(self.tests.unread_why(path, &fault));
        let bytes = match file::read_within(self.state, self.side, path, max.min(left)).await {
            Ok(Bounded::Bytes(bytes)) => bytes,
            // Past what the listing may still read, and within what a file may be.
            Ok(Bounded::TooLarge) if left < max => return (FileWalk::PastBytes, 0),
            Ok(Bounded::TooLarge) => return (fault(ReadFault::TooLarge { max }), 0),
            // The listing saw it there: what is not there now cannot be passed over.
            Ok(Bounded::NoFile) => return (fault(ReadFault::Gone), 0),
            Ok(Bounded::Outside) => return (fault(ReadFault::Outside), 0),
            Ok(Bounded::Untold(why)) => {
                return (fault(ReadFault::Unreadable(why.as_str().to_owned())), 0);
            }
            Err(e) => return (fault(ReadFault::Unreadable(e.to_string())), 0),
        };
        let read = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        let (at, tests) = (path.clone(), self.tests.clone());
        let len = bytes.len();
        let walked = super::on_blocking(len, move || match String::from_utf8(bytes) {
            Ok(text) => Ok(tests.tests_of(&at, &text)),
            Err(_) => Err(ReadFault::NotUtf8),
        })
        .await;
        let walk = match walked {
            Ok(Ok(Ok(tests))) => FileWalk::Read(tests),
            Ok(Ok(Err(why))) => FileWalk::Unread(why),
            Ok(Err(not)) => fault(not),
            Err(why) => fault(ReadFault::Stopped(why)),
        };
        (walk, read)
    }
}

/// The files a listing could not list whole: the one place a part of a listing is
/// made. Each is a part, the file whole in the space `file` ([`file::name_of`]), in
/// the order of the files. A file whose path is no name of the space `file` cannot be
/// a part, and is counted.
#[derive(Default)]
struct Unlisted {
    parts: Vec<ListingPart>,
    unnamed: usize,
}

impl Unlisted {
    /// The file at `path` is a part, for `why`, with `read` of it.
    fn add(&mut self, path: &RelPath, why: NonBlank, read: PartRead) {
        match file::name_of(path) {
            Some(key) => self.parts.push(ListingPart::new(key, why, read)),
            None => self.unnamed = self.unnamed.saturating_add(1),
        }
    }
}

/// The listing of the files `selection` takes at `side` whose path ends in `ending`:
/// the files are those the state lists, taken as the space `file` takes them; each is
/// read within the bounds and walked by `tests`; and the listing is all of them only
/// when nothing kept it from being so ([`file::listing`]). A selection that is none,
/// and a state that cannot list, give no listing, and no error; where Git cannot read
/// the repository to list the files, the listing says so with Git's words and the
/// refusal is told beside it ([`file::refused_listing`]).
pub(super) async fn list_tests<T, E>(
    lister: &Lister,
    state: &ProjectTree,
    side: Side,
    selection: &Selection,
    ending: &str,
    tests: &T,
) -> Result<Noticed<NameListing>, E>
where
    T: TestsOfText,
    E: From<ValueError> + From<StateError>,
{
    let chosen = match FileSelection::read(selection) {
        Ok(chosen) => chosen,
        Err(not) => return Ok(Noticed::quiet(NameListing::CannotList(not.why().clone()))),
    };
    let takes = |path: &RelPath| {
        if path.as_str().ends_with(ending) && chosen.takes(path.as_str()) {
            Take::Named(path.clone())
        } else {
            Take::Skip
        }
    };
    // The bound of names is of the tests listed, counted where their names are made
    // (below), not of the files.
    let (files, mut causes) = match lister.taken(side, takes, None).await? {
        Taken::CannotList(why) => return Ok(Noticed::quiet(NameListing::CannotList(why))),
        Taken::Refused(refusal) => return Ok(file::refused_listing(refusal)),
        Taken::All(files) => (files, Vec::new()),
        Taken::Some { found, short } => (
            found,
            short.into_vec().into_iter().map(Cause::from).collect(),
        ),
    };
    let limits = *lister.limits();
    let limit = limits.names;
    let reading = Reading {
        lister,
        state,
        side,
        tests,
    };
    let mut found = BTreeSet::new();
    // The names listed, of the files listed whole and of the parts alike: the bound of
    // names is of all of them.
    let mut listed = 0usize;
    let mut unwritten = 0usize;
    let mut unlisted = Unlisted::default();
    // The bytes the listing has read, held to the bound of what one listing reads.
    let mut read_bytes = 0u64;
    'files: for (read_files, path) in files.iter().enumerate() {
        let left = limits.total_bytes.saturating_sub(read_bytes);
        let stop = |read_bytes: u64| {
            Cause::Own(said(format!(
                "the listing stops after reading {read_files} file(s) of {read_bytes} bytes in all, the most one listing reads"
            )))
        };
        if read_files >= limits.files || left == 0 {
            causes.push(stop(read_bytes));
            break;
        }
        let (walked, read) = reading.walk(path, left).await;
        read_bytes = read_bytes.saturating_add(read);
        let (listed_tests, may_hold_more) = match walked {
            FileWalk::PastBytes => {
                causes.push(stop(read_bytes));
                break;
            }
            FileWalk::Unread(why) => {
                unlisted.add(path, why, PartRead::Unread);
                continue;
            }
            FileWalk::Read(FileTests::Whole(tests)) => (tests, None),
            FileWalk::Read(FileTests::MayHoldMore { found, why }) => (found, Some(why)),
        };
        let mut here = BTreeSet::new();
        let mut past = false;
        for test in listed_tests {
            let ListedTest::Named(name) = test else {
                unwritten += 1;
                continue;
            };
            if found.contains(&name) || here.contains(&name) {
                continue;
            }
            if listed == limit {
                causes.push(Cause::PastNames { limit });
                past = true;
                break;
            }
            listed += 1;
            here.insert(name);
        }
        match may_hold_more {
            Some(why) => unlisted.add(path, why, PartRead::Found(here)),
            None => found.extend(here),
        }
        if past {
            break 'files;
        }
    }
    if let Some(count) = NonZeroUsize::new(unwritten) {
        causes.push(Cause::Unnameable {
            count,
            of: Unit::Tests,
        });
    }
    let Unlisted { parts, unnamed } = unlisted;
    if let Some(count) = NonZeroUsize::new(unnamed) {
        causes.push(Cause::Unnameable {
            count,
            of: Unit::Files,
        });
    }
    Ok(Noticed::quiet(file::listing(found, causes, parts)?))
}

#[cfg(test)]
#[path = "test_listing_tests.rs"]
mod tests;
