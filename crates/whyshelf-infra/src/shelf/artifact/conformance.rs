//! The conformance test of the contract of an adapter (on the page of the parent
//! module): one test, given a hook of an adapter's tests, that holds the adapter to
//! the parts of the contract a test over one tree can see.
//!
//! A hook writes a tree of its space into a directory, builds the adapter over it,
//! and says what each name of the tree comes to: there, absent, no name, a thing that
//! cannot be read, one outside the root, one past a bound, one that matches two
//! things, two names of one thing, one whose address its store does not hold, and a
//! move of a prefix. The test checks:
//!
//! - the space the adapter names, and its presets: each for that space, the same each
//!   time;
//! - that every name asked has an answer and none is an error of the reading, a name
//!   that cannot be read asked with the others;
//! - the answer of each name: there under every comparison, absent, no name (with the
//!   same reason over a directory with nothing in it), and cannot be told, or there
//!   under presence only where the hook declares so ([`Unread`]) for a thing that is
//!   there and cannot be read;
//! - that the current bytes of a name there are the bytes hashed, and that no other
//!   name has any;
//! - the words of the macros the hook vouches for in the space ([`Tree::vouched`],
//!   none for most hooks): the adapter reads them, with no I/O (the same answer over
//!   nothing at all), and every reading, text and listing below is asked with them
//!   (where a name lives is asked with none);
//! - reproducibility over one machine: the same answers (kind, hashes, reason) asked
//!   again with the same words, each name alone and in two halves, and the same kinds
//!   and hashes over the tree written in another place;
//! - that each address given reads back, but for those the hook says its store does
//!   not hold, which read back none;
//! - one answer for a name of two things, the same hashes for two names of one thing,
//!   and the move of a prefix (the same answer again and over nothing, and a name of
//!   the space built);
//! - one name or root past each bound of bytes the hook declares, and none past an
//!   undeclared one; a name past the depth for an adapter that walks nesting;
//! - for an adapter whose text of a name holds what the name reaches, where the hook
//!   gives one: a name past the bound of the walk of one name cannot be told, alone or
//!   with others, and the names asked with it, before it in the order of names and
//!   after it, are told as when asked alone;
//! - the listing of the names a selection takes, as the type of the adapter declares
//!   it: an adapter that lists nothing says so for every selection (with no I/O for
//!   whether it reads one, and the same fixed answer for its listing), and one that
//!   lists reads a selection, refuses one that is none, lists names that `resolve`
//!   answers as there, asked with the same words, lists the same names asked again and
//!   over the tree written in another place, and, past a bound of names, says some of
//!   them and never all;
//! - where its names live, as the type of the adapter declares it: an adapter that
//!   places nothing gives the fixed answer for every name, and one that places says
//!   where each name of the tree lives as the hook declares, answers every name asked
//!   and no error, places no text that is no name (by the grammar alone: the same
//!   answer over nothing at all), places nowhere a name read through a link out of
//!   the root, places a name read through a link inside the root in the link and what
//!   it leads to, and gives the same answers asked again and over the tree written in
//!   another place;
//! - of its sources, as the hook declares what the adapter stands on ([`Basis`]): an
//!   adapter that reads something derived from its sources tells no name there or
//!   absent over a tree where that is not of them, and each cannot be told as not of
//!   them; one that reads its sources is asked nothing more;
//! - the eight headings of the module page.
//!
//! It does not check that large inputs are worked on a blocking thread, that nothing
//! else is read or written, the bound of time (the tests of the space `file` hold it
//! on their own), or that the answers do not depend on the time or the locale (it
//! runs on one machine, once). A kind the hook cannot make here (a file that opens to
//! every user, no Git, no symbolic links, or none in the space) is printed to standard
//! error as not checked, which a test run shows with `--nocapture`, and is never
//! passed: what the hook can make differs from one machine to another, so a fixed list
//! of it would pass or fail with the machine.
//!
//! The adapter is asked in one place (`ask`), the way a project asks it: through the
//! dispatch of the core over a registry of that adapter alone, by the ports the use
//! cases ask. So the asks are made one way for every adapter, and the move of a prefix
//! and reading back are answered the way the adapter's type declares.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use whyshelf_core::app::shelf::CannotPlace;
use whyshelf_core::domain::shelf::artifact::{
    ArtifactKey, ArtifactName, ArtifactReading, ArtifactState, Comparison, ContentAddress,
    NameListing, PrefixMove, Renamed, Selection, SelectionCheck, Space, SpacePrefixes,
    SpaceReadings, SpaceRenamed, Untold, VouchCheck, Vouched,
};
use whyshelf_core::domain::shelf::placement::Placement;
use whyshelf_core::domain::shelf::schema::BuiltinPresets;
use whyshelf_core::domain::shelf::store::StoreAnswer;

use super::Adapter;

/// The headings of the definition of a space each adapter writes on its module page,
/// read from the one place they are written: the table on the page of the parent
/// module (the first column of the rows under `| heading | what it says |`).
fn headings() -> Vec<&'static str> {
    const PAGE: &str = include_str!("mod.rs");
    let rows = match PAGE.split_once("//! | heading | what it says |\n//! |---|---|\n") {
        Some((_, rest)) => rest,
        None => panic!("the parent module page has no table of headings"),
    };
    let headings: Vec<&str> = rows
        .lines()
        .map_while(|line| line.strip_prefix("//! | `"))
        .filter_map(|row| row.split_once('`').map(|(heading, _)| heading))
        .collect();
    assert!(!headings.is_empty(), "the table of headings has rows");
    headings
}

/// Whether `git` can be run here: a test that lists through Git passes without it.
pub(super) async fn git_runs() -> bool {
    tokio::process::Command::new("git")
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .await
        .is_ok_and(|s| s.success())
}

/// Git run on `dir` with the person's own settings shut out: no system file, an
/// empty global file, a home of its own, and no `GIT_*` variable of the caller. For
/// the hooks and the tests of the adapters whose listing is read through Git.
pub(super) async fn isolated_git(dir: &Path, args: &[&str]) {
    let home = dir.join(".home");
    let global = home.join("gitconfig");
    if let Err(e) = tokio::fs::create_dir_all(&home).await {
        panic!("{}: {e}", home.display());
    }
    if let Err(e) = tokio::fs::write(&global, "").await {
        panic!("{}: {e}", global.display());
    }
    let mut command = tokio::process::Command::new("git");
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            command.env_remove(&name);
        }
    }
    let ran = command
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("GIT_CONFIG_GLOBAL", &global)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .output()
        .await;
    match ran {
        Ok(out) => assert!(out.status.success(), "git {args:?}: {out:?}"),
        Err(e) => panic!("git {args:?} cannot be run: {e}"),
    }
}

/// What a hook wrote, and what each of its names comes to.
pub(super) struct Tree {
    /// The adapter over the tree.
    pub(super) adapter: Adapter,
    /// Names of things that are there, whose content is read.
    pub(super) present: Vec<ArtifactName>,
    /// Names with nothing there.
    pub(super) absent: Vec<ArtifactName>,
    /// Texts that are no name of the space.
    pub(super) not_names: Vec<ArtifactName>,
    /// A name of a thing that is there and cannot be read.
    pub(super) unreadable: Option<ArtifactName>,
    /// A name that leads outside the root and the build directory, through a
    /// symbolic link.
    pub(super) outside: Option<ArtifactName>,
    /// One for each thing the adapter reads bytes of, past its bound.
    pub(super) over_bytes: Vec<OverBytes>,
    /// A name of a thing nested one past the depth the adapter walks.
    pub(super) too_deep: Option<ArtifactName>,
    /// A name that matches two things, which the rule of the space makes one answer.
    pub(super) two_things: Option<ArtifactName>,
    /// Two names of one thing.
    pub(super) spellings: Option<(ArtifactName, ArtifactName)>,
    /// Names there (among the others) whose address is of a content the store of the
    /// adapter does not hold (a file Git never added): each reads back none.
    pub(super) unstored: Vec<ArtifactName>,
    /// A move of a prefix, a name under its `from`, and that name under its `to`.
    pub(super) prefix: Option<(PrefixMove, ArtifactName, ArtifactName)>,
    /// What an adapter that lists names is asked, over this tree; none where the
    /// adapter lists nothing, or cannot list here (no Git).
    pub(super) listing: Option<ListCase>,
    /// Names of the tree with where each lives, as an adapter that places names
    /// places them (none for one that places nothing).
    pub(super) placed: Vec<(ArtifactName, Placement)>,
    /// A name whose content is read through a symbolic link inside the root, which
    /// [`Tree::placed`] says the place of: none where the hook cannot make a link.
    pub(super) linked: Option<ArtifactName>,
    /// For an adapter whose text of a name holds what the name reaches beyond its own
    /// text (a test, what runs with it): a name whose walk goes past the bound of the
    /// walk of one name, and names there beside it; none for another adapter.
    pub(super) held: Option<HeldCase>,
    /// The words of the macros the project vouches for in the space, as a declaration
    /// would write them: every reading, text and listing of this tree (and of the other
    /// trees of the hook) is asked with them, where a name lives with none. None for an
    /// adapter that reads no word.
    pub(super) vouched: Vouched,
}

/// What an adapter whose text of a name holds what the name reaches is asked about the
/// bound of the walk of one name: a name past it, and names there whose walks read
/// some of the files its walk reads, one before it in the order of names (the order a
/// reading asks them in) and one after it.
pub(super) struct HeldCase {
    /// A name whose walk goes past the bound of the walk of one name.
    pub(super) past: ArtifactName,
    /// Names there whose walks read some of the files the walk of `past` reads: at
    /// least one before `past` in the order of names, and one after it.
    pub(super) beside: Vec<ArtifactName>,
}

/// What an adapter that lists names is asked: a selection that takes at least two
/// names of the tree that are there, a text that is no selection of the space, and the
/// adapter over the same tree held to one name, past which the selection goes.
pub(super) struct ListCase {
    /// A selection of the space that takes two names there or more.
    pub(super) selection: Selection,
    /// A selection with a text that is no pattern of the space.
    pub(super) bad: Selection,
    /// The adapter over the tree with its bound of names at one.
    pub(super) bounded: Adapter,
    /// For an adapter that answers a listing in parts: a selection it lists so.
    pub(super) parts: Option<PartsCase>,
}

/// What an adapter that answers a listing in parts is asked: a selection of the tree
/// it lists in parts, and the adapter of the space its parts are named in, over the
/// same tree.
pub(super) struct PartsCase {
    /// A selection the adapter lists in parts.
    pub(super) selection: Selection,
    /// The adapter of the space of the parts.
    pub(super) of: Adapter,
}

impl Tree {
    /// A tree read by `adapter` with no name yet.
    pub(super) fn of(adapter: Adapter) -> Self {
        Self {
            adapter,
            present: Vec::new(),
            absent: Vec::new(),
            not_names: Vec::new(),
            unreadable: None,
            outside: None,
            over_bytes: Vec::new(),
            too_deep: None,
            two_things: None,
            spellings: None,
            unstored: Vec::new(),
            prefix: None,
            listing: None,
            placed: Vec::new(),
            linked: None,
            held: None,
            vouched: Vouched::none(),
        }
    }

    /// Every name of the tree, each once.
    fn names(&self) -> Vec<ArtifactName> {
        let mut names: BTreeSet<ArtifactName> = BTreeSet::new();
        names.extend(self.present.iter().cloned());
        names.extend(self.unstored.iter().cloned());
        names.extend(self.absent.iter().cloned());
        names.extend(self.not_names.iter().cloned());
        names.extend(self.untold());
        names.extend(self.two_things.iter().cloned());
        if let Some((one, other)) = &self.spellings {
            names.extend([one.clone(), other.clone()]);
        }
        if let Some((_, name, _)) = &self.prefix {
            names.insert(name.clone());
        }
        names.into_iter().collect()
    }

    /// The names of things that are there and cannot be read: refused, or past a
    /// bound of bytes of that name. Each is told as the hook's [`Unread`] says.
    fn unread(&self) -> Vec<ArtifactName> {
        let over = self.over_bytes.iter().filter_map(|over| match over {
            OverBytes::Name { name, .. } => Some(name.clone()),
            OverBytes::Root { .. } => None,
        });
        self.unreadable.iter().cloned().chain(over).collect()
    }

    /// The names that cannot be told under any comparison: outside the root and the
    /// build directory, or nested past the depth.
    fn untold_whole(&self) -> Vec<ArtifactName> {
        self.outside.iter().chain(&self.too_deep).cloned().collect()
    }

    /// The names with no content to be told.
    fn untold(&self) -> Vec<ArtifactName> {
        let mut untold = self.unread();
        untold.extend(self.untold_whole());
        untold
    }

    /// The names of things that are there with a content.
    fn there(&self) -> Vec<ArtifactName> {
        let mut there = self.present.clone();
        there.extend(self.unstored.iter().cloned());
        there.extend(self.two_things.iter().cloned());
        if let Some((one, other)) = &self.spellings {
            there.extend([one.clone(), other.clone()]);
        }
        there
    }
}

/// A thing past a bound of bytes the adapter reads, by the bound (one of the hook's
/// [`Hook::bounds`]).
pub(super) enum OverBytes {
    /// A name in the tree whose thing is one byte past the bound: told as the hook's
    /// [`Unread`] says.
    Name {
        /// The bound.
        bound: &'static str,
        /// The name.
        name: ArtifactName,
    },
    /// A thing read for every name, not named by one (a file of settings): a root of
    /// its own where it is one byte past the bound, and names asked there, each of
    /// which cannot be told under any comparison.
    Root {
        /// The bound.
        bound: &'static str,
        /// The adapter over that root.
        adapter: Adapter,
        /// The names asked.
        names: Vec<ArtifactName>,
    },
}

impl OverBytes {
    /// The bound it is past.
    fn bound(&self) -> &'static str {
        match self {
            Self::Name { bound, .. } | Self::Root { bound, .. } => bound,
        }
    }
}

/// How an adapter tells a name whose thing is there and cannot be read (refused, or
/// past a bound of bytes of that name).
pub(super) enum Unread {
    /// It cannot be told, under any comparison.
    CannotTell,
    /// It is there under presence, and cannot be told under any other comparison
    /// (`rust-item`, as DEC-54 decides: the page of the item is listed).
    ThereForPresence,
}

/// What an adapter's answers stand on, as its hook says: the sources themselves, or
/// something derived from them, which the hook can write out of step with them.
pub(super) enum Basis {
    /// It reads the sources of its answers themselves (files of the side): nothing is
    /// written, and nothing more is checked.
    Sources,
    /// It reads something derived from its sources: a tree where that is not of them.
    /// Boxed: it holds an adapter, whose size follows the fields of every space, and
    /// this one value of a test is no reason to keep the other variant that big.
    Derived(Box<Shifted>),
}

/// A tree whose derived thing is not of its sources, the adapter over it, and the
/// names asked there, of which none is there or absent: each cannot be told, as not of
/// its sources.
pub(super) struct Shifted {
    /// The adapter over the tree.
    pub(super) adapter: Adapter,
    /// The names asked.
    pub(super) names: Vec<ArtifactName>,
}

/// What an adapter's tests give the conformance test.
pub(super) trait Hook {
    /// The space of the adapter.
    fn space(&self) -> &'static str;
    /// The source of the adapter's module, whose page holds the definition of its
    /// space.
    fn source(&self) -> &'static str;
    /// The bounds of bytes the adapter holds what it reads for a name to, one for
    /// each thing it reads for a name (a file, a page, a file of settings): the tree
    /// gives one [`OverBytes`] for each. The bounds of what is read back or searched
    /// for moves are held by the adapter's own tests.
    fn bounds(&self) -> Vec<&'static str>;
    /// How it tells a name whose thing is there and cannot be read.
    fn unread(&self) -> Unread;
    /// Whether the adapter walks a nesting of what it reads, and so holds it to a
    /// depth.
    fn walks_nesting(&self) -> bool;
    /// Whether the adapter lists the names a selection takes (it names `Answers`
    /// for the ask) or lists nothing (it names `CannotList`).
    fn lists(&self) -> bool;
    /// Whether the adapter says where its names live (it names `Answers` for the
    /// ask) or places nothing (it names `CannotPlace`).
    fn places(&self) -> bool;
    /// The adapter over `dir`, with nothing written there.
    fn adapter_at(&self, dir: &Path) -> Adapter;
    /// Writes the tree into `dir`, which is empty, and says what it wrote.
    async fn tree(&self, dir: &Path) -> Tree;
    /// What the adapter's answers stand on: for one that reads something derived from
    /// its sources, a tree written into `dir` (empty) whose derived thing is not of
    /// them; for one that reads its sources, nothing written.
    async fn basis(&self, dir: &Path) -> Basis;
}

/// The comparisons every name is asked under.
fn every() -> BTreeSet<Comparison> {
    BTreeSet::from([
        Comparison::Presence,
        Comparison::Bytes,
        Comparison::Lines {
            ignore: BTreeSet::new(),
        },
    ])
}

/// The one place the conformance test asks an adapter: through the dispatch of the
/// core ([`Spaces`](whyshelf_core::app::shelf::Spaces)) over a registry of that
/// adapter alone, by the ports the use cases ask ([`ArtifactSource`], and the
/// reading back [`ContentStore`](whyshelf_core::app::shelf::ContentStore) is answered
/// by), as a project asks it.
mod ask {
    // arch-lint: allow(ports-by-the-dispatch) reason="the test asks the dispatch through the port it answers, and implements none"
    use whyshelf_core::app::shelf::{ArtifactSource, Side, Spaces};
    use whyshelf_core::domain::shelf::artifact::{
        ArtifactAsks, ArtifactKey, PrefixAsks, VouchedSpaces,
    };

    use super::super::Registry;
    use super::*;

    /// The dispatch over `adapter` alone, and the one space it names.
    fn dispatch(adapter: &Adapter) -> (Spaces<Registry>, Space) {
        let spaces = match Spaces::new(Registry::of_one(adapter.clone())) {
            Ok(spaces) => spaces,
            Err(e) => panic!("the adapter cannot be dispatched to: {e}"),
        };
        let named: Vec<Space> = spaces.spaces().offered().iter().cloned().collect();
        match named.as_slice() {
            [space] => (spaces, space.clone()),
            other => panic!("the adapter names one space, not {other:?}"),
        }
    }

    /// `words` as the words of `space`, as the schema hands them to the asks.
    fn of_space(space: &Space, words: &Vouched) -> VouchedSpaces {
        VouchedSpaces::new(BTreeMap::from([(space.clone(), words.clone())]))
    }

    /// The space the adapter names, and the presets it offers.
    pub(super) fn named(adapter: &Adapter) -> (String, BuiltinPresets) {
        let (spaces, space) = dispatch(adapter);
        (space.as_str().to_owned(), spaces.presets())
    }

    /// Whether the adapter reads `words`.
    pub(super) fn vouch(adapter: &Adapter, words: &Vouched) -> VouchCheck {
        let (spaces, space) = dispatch(adapter);
        match spaces.vouch(&space, words) {
            Ok(check) => check,
            Err(e) => panic!("whether {words:?} are read is an error: {e:?}"),
        }
    }

    pub(super) async fn resolve(
        adapter: &Adapter,
        names: &[ArtifactName],
        words: &Vouched,
    ) -> SpaceReadings {
        let (spaces, space) = dispatch(adapter);
        let mut asks = ArtifactAsks::new();
        for name in names {
            for comparison in every() {
                asks.ask(space.clone(), name.clone(), comparison);
            }
        }
        // What the store told beside the readings is not what this suite checks.
        match spaces
            .resolve(Side::After, &asks, &of_space(&space, words))
            .await
        {
            Ok(readings) => readings
                .answer
                .iter()
                .map(|(_, name, reading)| (name.clone(), reading.clone()))
                .collect(),
            Err(e) => panic!("the reading of {names:?} is an error: {e:?}"),
        }
    }

    pub(super) async fn current(
        adapter: &Adapter,
        name: &ArtifactName,
        words: &Vouched,
    ) -> Option<Vec<u8>> {
        let (spaces, space) = dispatch(adapter);
        let words = of_space(&space, words);
        match spaces
            .current(Side::After, &ArtifactKey::new(space, name.clone()), &words)
            .await
        {
            Ok(bytes) => bytes,
            Err(e) => panic!("the current bytes of {name} are an error: {e:?}"),
        }
    }

    pub(super) fn renamed(
        adapter: &Adapter,
        name: &ArtifactName,
        of: &PrefixMove,
    ) -> (SpacePrefixes, SpaceRenamed) {
        let (spaces, space) = dispatch(adapter);
        let mut asks = PrefixAsks::new();
        asks.ask(space.clone(), name.clone());
        let answers = match spaces.renamed(&asks, of) {
            Ok(answers) => answers,
            Err(e) => panic!("the move of a prefix of {name} is an error: {e:?}"),
        };
        let prefixes = match answers.prefixes_of(&space) {
            Some(prefixes) => prefixes.clone(),
            None => panic!("the space asked has no answer"),
        };
        let renamed = answers
            .renamed(&space, name)
            .map(|answer| (name.clone(), answer.clone()))
            .into_iter()
            .collect();
        (prefixes, renamed)
    }

    /// The content read back, or none when the store gave none (for whatever reason).
    pub(super) async fn read_back(adapter: &Adapter, address: &ContentAddress) -> Option<Vec<u8>> {
        let (spaces, space) = dispatch(adapter);
        match spaces.read_back(&space, address).await {
            Ok(StoreAnswer::Found(bytes)) => Some(bytes),
            Ok(StoreAnswer::NotKept | StoreAnswer::Withheld(_) | StoreAnswer::Refused(_)) => None,
            Err(e) => panic!("reading {address} back is an error: {e:?}"),
        }
    }

    pub(super) fn select(adapter: &Adapter, selection: &Selection) -> SelectionCheck {
        let (spaces, space) = dispatch(adapter);
        match spaces.select(&space, selection) {
            Ok(check) => check,
            Err(e) => panic!("whether {selection:?} is read is an error: {e:?}"),
        }
    }

    pub(super) async fn list(
        adapter: &Adapter,
        selection: &Selection,
        words: &Vouched,
    ) -> NameListing {
        let (spaces, space) = dispatch(adapter);
        let words = of_space(&space, words);
        match spaces.list(Side::After, &space, selection, &words).await {
            Ok(listing) => listing.answer,
            Err(e) => panic!("the listing of {selection:?} is an error: {e:?}"),
        }
    }

    pub(super) async fn places(
        adapter: &Adapter,
        names: &[ArtifactName],
    ) -> BTreeMap<ArtifactName, Placement> {
        let (spaces, space) = dispatch(adapter);
        let asked: BTreeSet<ArtifactKey> = names
            .iter()
            .map(|name| ArtifactKey::new(space.clone(), name.clone()))
            .collect();
        match spaces.places(Side::After, &asked).await {
            Ok(placed) => placed
                .into_iter()
                .map(|(key, placement)| (key.name().clone(), placement))
                .collect(),
            Err(e) => panic!("where {names:?} live is an error: {e:?}"),
        }
    }
}

/// Holds an adapter that says where its names live to the contract of the ask, over
/// the tree `adapter` reads (`tree`), the same tree in another place (`twin`) and
/// nothing at all (`bare`).
async fn check_places(space: &Space, tree: &Tree, twin: &Tree, bare: &Adapter) {
    let names = tree.names();
    let placed = ask::places(&tree.adapter, &names).await;
    assert_eq!(
        placed.keys().cloned().collect::<Vec<_>>(),
        names,
        "{space}: every name asked has a place, or why it has none"
    );
    for (name, expected) in &tree.placed {
        assert_eq!(
            placed.get(name),
            Some(expected),
            "{space}: where {name} lives"
        );
    }
    // A name read through a link out of the root is read nowhere, so it lives nowhere.
    if let Some(name) = &tree.outside {
        assert!(
            matches!(placed[name], Placement::Unplaced(_)),
            "{space}: {name}, read through a link out of the root, has no place: {:?}",
            placed[name]
        );
    }
    // A name read through a link inside the root lives in the link and in what it
    // leads to: the hook says where, and it is more than one file.
    if let Some(name) = &tree.linked {
        let files = placed[name].files().map(BTreeSet::len).unwrap_or_default();
        assert!(
            files >= 2,
            "{space}: {name}, read through a link inside the root, lives in the link and its target: {:?}",
            placed[name]
        );
        assert!(
            tree.placed.iter().any(|(placed, _)| placed == name),
            "{space}: the hook says where {name} lives"
        );
    }
    let over_nothing = ask::places(bare, &tree.not_names).await;
    for name in &tree.not_names {
        assert!(
            matches!(placed[name], Placement::Unplaced(_)),
            "{space}: {name} is no name, and has no place: {:?}",
            placed[name]
        );
        assert_eq!(
            over_nothing.get(name),
            placed.get(name),
            "{space}: {name} has no place whatever is there"
        );
    }
    assert_eq!(
        ask::places(&tree.adapter, &names).await,
        placed,
        "{space}: where its names live, again"
    );
    // A reason may name where the tree is; the kind and the files may not.
    let kinds = |placed: &BTreeMap<ArtifactName, Placement>| -> Vec<(ArtifactName, &'static str, Vec<String>)> {
        placed
            .iter()
            .map(|(name, placement)| {
                let kind = match placement {
                    Placement::Only(_) => "only",
                    Placement::Partly(_) => "partly",
                    Placement::Unplaced(_) => "unplaced",
                };
                let files = placement
                    .files()
                    .map(|files| files.iter().map(ToString::to_string).collect())
                    .unwrap_or_default();
                (name.clone(), kind, files)
            })
            .collect()
    };
    assert_eq!(
        kinds(&ask::places(&twin.adapter, &names).await),
        kinds(&placed),
        "{space}: where its names live, in another root"
    );
}

/// What a reading says under every comparison: the hash, absence or why it cannot
/// be told; not the address, which is outside reproducibility.
fn told(reading: &ArtifactReading) -> Vec<ArtifactState> {
    every().iter().map(|c| reading.state(c)).collect()
}

/// The kind of a reading, without its hashes or its reason.
fn kind(reading: &ArtifactReading) -> &'static str {
    if reading.not_a_name_why().is_some() {
        return "not a name";
    }
    match reading.state(&Comparison::Bytes) {
        ArtifactState::Present(_) => "there",
        ArtifactState::Absent => "absent",
        ArtifactState::Unknown(_) => "cannot tell",
    }
}

/// Whether the reading tells, with a reason, that it cannot be told under
/// `comparison`.
fn untold_under(reading: &ArtifactReading, comparison: &Comparison) -> bool {
    matches!(
        reading.state(comparison),
        ArtifactState::Unknown(Untold::Said(_))
    )
}

/// Whether the reading tells, with a reason, that it cannot be told under any
/// comparison.
fn cannot_tell(reading: &ArtifactReading) -> bool {
    every().iter().all(|c| untold_under(reading, c))
}

/// Whether the reading tells a thing that is there and cannot be read as `how` says.
fn unread_as(reading: &ArtifactReading, how: &Unread) -> bool {
    match how {
        Unread::CannotTell => cannot_tell(reading),
        Unread::ThereForPresence => every().iter().all(|c| match c {
            Comparison::Presence => matches!(reading.state(c), ArtifactState::Present(_)),
            _ => untold_under(reading, c),
        }),
    }
}

/// Holds an adapter whose text of a name holds what the name reaches to the bound of
/// the walk of one name (`case`): the name past it cannot be told, alone or asked with
/// the names beside it; each name beside it is there, and is told the same alone, with
/// it, and with all of them, whether it comes before it in the order of names or after.
/// So the answer of a name does not depend on the names asked with it, nor on which of
/// them read a file first.
async fn check_held(space: &Space, adapter: &Adapter, case: &HeldCase, words: &Vouched) {
    let HeldCase { past, beside } = case;
    assert!(
        beside.iter().any(|name| name < past) && beside.iter().any(|name| name > past),
        "{space}: the hook gives a name beside {past} before it and one after it: {beside:?}"
    );
    let alone = ask::resolve(adapter, std::slice::from_ref(past), words).await;
    assert!(
        cannot_tell(&alone[past]),
        "{space}: {past}, past the bound of the walk of one name, cannot be told: {:?}",
        alone[past]
    );
    let mut all = beside.clone();
    all.push(past.clone());
    let together = ask::resolve(adapter, &all, words).await;
    assert_eq!(
        told(&together[past]),
        told(&alone[past]),
        "{space}: {past} asked with the names beside it"
    );
    for name in beside {
        let one = ask::resolve(adapter, std::slice::from_ref(name), words).await;
        for state in told(&one[name]) {
            assert!(
                matches!(state, ArtifactState::Present(_)),
                "{space}: {name}, beside {past}, is there: {state:?}"
            );
        }
        assert_eq!(
            told(&together[name]),
            told(&one[name]),
            "{space}: {name} asked with {past} and the others"
        );
        let pair = ask::resolve(adapter, &[name.clone(), past.clone()], words).await;
        assert_eq!(
            told(&pair[name]),
            told(&one[name]),
            "{space}: {name} asked with {past}"
        );
        assert_eq!(
            told(&pair[past]),
            told(&alone[past]),
            "{space}: {past} asked with {name}"
        );
    }
}

/// Holds an adapter that lists names to the contract of the listing, over the tree
/// `adapter` reads (`case`) and the same tree written in another place (`twin`, with
/// its own `other` case).
async fn check_listing(
    space: &Space,
    adapter: &Adapter,
    case: &ListCase,
    twin: &Adapter,
    other: &ListCase,
    words: &Vouched,
) {
    assert_eq!(
        ask::select(adapter, &case.selection),
        SelectionCheck::Ok,
        "{space}: the adapter reads its own selection"
    );
    assert!(
        matches!(
            ask::select(adapter, &case.bad),
            SelectionCheck::NotASelection(_)
        ),
        "{space}: a text that is no pattern of the space is no selection of it"
    );
    assert!(
        matches!(
            ask::list(adapter, &case.bad, words).await,
            NameListing::CannotList(_)
        ),
        "{space}: no listing of a selection that is none"
    );

    // The names a selection takes: all of them, and each is there under `resolve`,
    // asked with the same words.
    let NameListing::All(listed) = ask::list(adapter, &case.selection, words).await else {
        panic!("{space}: the selection of the hook is listed whole");
    };
    assert!(
        listed.len() >= 2,
        "{space}: the selection of the hook takes two names or more, not {listed:?}"
    );
    let names: Vec<ArtifactName> = listed.iter().cloned().collect();
    let found = ask::resolve(adapter, &names, words).await;
    for name in &names {
        for state in told(&found[name]) {
            assert!(
                matches!(state, ArtifactState::Present(_)),
                "{space}: {name} is listed and is not there: {state:?}"
            );
        }
    }

    // The same content gives the same names, again and in another place.
    assert_eq!(
        ask::list(adapter, &case.selection, words).await,
        NameListing::All(listed.clone()),
        "{space}: the listing again"
    );
    assert_eq!(
        ask::list(twin, &other.selection, words).await,
        NameListing::All(listed.clone()),
        "{space}: the listing in another root"
    );

    // Past a bound of names, some of them are said, never all: every name is one
    // the whole listing has.
    match ask::list(&case.bounded, &case.selection, words).await {
        NameListing::Some { found, .. } => {
            assert!(
                !found.is_empty() && found.len() < listed.len(),
                "{space}: the names past the bound are some of {listed:?}, not {found:?}"
            );
            assert!(
                found.is_subset(&listed),
                "{space}: {found:?} is not among {listed:?}"
            );
        }
        answer => panic!("{space}: past a bound of names it is not all of them: {answer:?}"),
    }

    // A listing in parts: each part is a key of another space, which the adapter of
    // that space answers as there, at the side the listing was made at, and the
    // listing is the same again.
    if let Some(parts) = &case.parts {
        let listing = ask::list(adapter, &parts.selection, words).await;
        let NameListing::Parted { parts: listed, .. } = &listing else {
            panic!("{space}: the selection of the hook is listed in parts, not {listing:?}");
        };
        let (of_space, _) = ask::named(&parts.of);
        // Each part is given once (the promise of the ask; the domain keeps the first
        // of a key, and an adapter that gives one twice fails here).
        let keys: BTreeSet<&ArtifactKey> = listed.iter().map(|part| part.key()).collect();
        assert_eq!(
            keys.len(),
            listed.len(),
            "{space}: each part of a listing is given once: {listed:?}"
        );
        for part in listed.iter() {
            assert_eq!(
                part.key().space().as_str(),
                of_space,
                "{space}: the part {} is named in the space of the hook",
                part.key()
            );
            // The part is of another space, whose words are none here.
            let name = part.key().name().clone();
            let found =
                ask::resolve(&parts.of, std::slice::from_ref(&name), &Vouched::none()).await;
            for state in told(&found[&name]) {
                assert!(
                    matches!(state, ArtifactState::Present(_)),
                    "{space}: the part {} is not there in its space: {state:?}",
                    part.key()
                );
            }
        }
        assert_eq!(
            ask::list(adapter, &parts.selection, words).await,
            listing,
            "{space}: the listing in parts again"
        );
    }
}

/// Holds the adapter of `hook` to the contract.
pub(super) async fn check(hook: &impl Hook) {
    let space = match Space::new(hook.space()) {
        Ok(space) => space,
        Err(e) => panic!("the hook names no space: {e:?}"),
    };
    let mut unchecked: Vec<&str> = Vec::new();
    let dir = || match tempfile::tempdir() {
        Ok(dir) => dir,
        Err(e) => panic!("no directory for a tree: {e}"),
    };
    let (one, two, empty) = (dir(), dir(), dir());
    let tree = hook.tree(one.path()).await;
    let adapter = &tree.adapter;
    let names = tree.names();

    // Its space and its presets: each preset for its own space, the same each time.
    let (named, presets) = ask::named(adapter);
    assert_eq!(named, space.as_str(), "{space}: its space");
    assert!(!presets.is_empty(), "{space}: no preset");
    for (name, values) in &presets {
        assert_eq!(
            values.space.as_deref(),
            Some(space.as_str()),
            "{space}: the preset {name} is for another space"
        );
    }
    assert_eq!(presets, ask::named(adapter).1, "{space}: presets");

    // The words the hook vouches for are read, with no I/O: the same answer over
    // nothing at all. Every reading below is asked with them.
    let words = &tree.vouched;
    let bare = hook.adapter_at(empty.path());
    assert_eq!(
        ask::vouch(adapter, words),
        VouchCheck::Ok,
        "{space}: the adapter reads the words the hook vouches for: {words:?}"
    );
    assert_eq!(
        ask::vouch(&bare, words),
        VouchCheck::Ok,
        "{space}: the words are read whatever is there"
    );

    // Every name is answered, a name that cannot be read beside the others, with no
    // error of the whole reading.
    let whole = ask::resolve(adapter, &names, words).await;
    assert_eq!(
        whole.keys().cloned().collect::<Vec<_>>(),
        names,
        "{space}: every name asked has an answer"
    );
    for name in &tree.present {
        for state in told(&whole[name]) {
            assert!(
                matches!(state, ArtifactState::Present(_)),
                "{space}: {name} is there: {state:?}"
            );
        }
    }
    for name in &tree.absent {
        for state in told(&whole[name]) {
            assert_eq!(state, ArtifactState::Absent, "{space}: {name} is absent");
        }
    }
    for name in &tree.not_names {
        assert!(
            whole[name].not_a_name_why().is_some(),
            "{space}: {name} is no name: {:?}",
            whole[name]
        );
    }
    let unread = hook.unread();
    for name in tree.unread() {
        assert!(
            unread_as(&whole[&name], &unread),
            "{space}: {name}, there and not read, is told as the hook says: {:?}",
            whole[&name]
        );
    }
    for name in tree.untold_whole() {
        assert!(
            cannot_tell(&whole[&name]),
            "{space}: {name} cannot be told: {:?}",
            whole[&name]
        );
    }

    // A text is no name by the grammar alone: the same answer over nothing at all.
    let over_nothing = ask::resolve(&bare, &tree.not_names, words).await;
    for name in &tree.not_names {
        assert_eq!(
            told(&over_nothing[name]),
            told(&whole[name]),
            "{space}: {name} is no name whatever is there"
        );
    }

    // The current bytes are the bytes the reading hashed, and none for a name with
    // no content.
    for name in tree.there() {
        let bytes = ask::current(adapter, &name, words).await;
        let Some(bytes) = bytes else {
            panic!("{space}: {name} is there and has no current bytes");
        };
        assert_eq!(
            whole[&name].state(&Comparison::Bytes),
            ArtifactState::Present(Comparison::Bytes.fingerprint(&bytes)),
            "{space}: the current bytes of {name} are the ones hashed"
        );
    }
    let no_content = tree
        .absent
        .iter()
        .chain(&tree.not_names)
        .cloned()
        .chain(tree.untold());
    for name in no_content {
        assert_eq!(
            ask::current(adapter, &name, words).await,
            None,
            "{space}: {name} has no current bytes"
        );
    }

    // Reproducible: again with the same words, each name alone, and in two halves, the
    // same answers.
    let again = ask::resolve(adapter, &names, words).await;
    for name in &names {
        assert_eq!(
            told(&again[name]),
            told(&whole[name]),
            "{space}: {name} again"
        );
        let alone = ask::resolve(adapter, std::slice::from_ref(name), words).await;
        assert_eq!(
            told(&alone[name]),
            told(&whole[name]),
            "{space}: {name} alone"
        );
    }
    let (odd, even): (Vec<_>, Vec<_>) = names
        .iter()
        .cloned()
        .enumerate()
        .partition(|(i, _)| i % 2 == 1);
    for half in [odd, even] {
        let half: Vec<ArtifactName> = half.into_iter().map(|(_, name)| name).collect();
        let found = ask::resolve(adapter, &half, words).await;
        for name in &half {
            assert_eq!(
                told(&found[name]),
                told(&whole[name]),
                "{space}: {name} in half"
            );
        }
    }

    // The same tree in another place: the same kinds, and the same hashes.
    let twin = hook.tree(two.path()).await;
    assert_eq!(twin.names(), names, "{space}: the hook writes one tree");
    let elsewhere = ask::resolve(&twin.adapter, &names, words).await;
    for name in &names {
        assert_eq!(
            kind(&elsewhere[name]),
            kind(&whole[name]),
            "{space}: {name} in another root"
        );
    }
    for name in tree.there() {
        assert_eq!(
            told(&elsewhere[&name]),
            told(&whole[&name]),
            "{space}: the content of {name} does not depend on where the tree is"
        );
    }

    // An address is read back by the adapter that gave it, while its store holds the
    // content; one of a content it does not hold reads back none.
    let mut addresses = 0;
    for name in tree.there() {
        if let Some(address) = whole[&name].address() {
            addresses += 1;
            let stored = !tree.unstored.contains(&name);
            assert_eq!(
                ask::read_back(adapter, address).await.is_some(),
                stored,
                "{space}: the address of {name} reads back while its store holds it"
            );
        }
    }
    if addresses == 0 {
        unchecked.push("reading back (no address given)");
    }

    // A name that matches two things has one answer.
    match &tree.two_things {
        Some(name) => assert!(whole[name].is_present(), "{space}: {name} is one thing"),
        None => unchecked.push("a name of two things"),
    }

    // Two names of one thing have its content.
    match &tree.spellings {
        Some((one, other)) => assert_eq!(
            told(&whole[one]),
            told(&whole[other]),
            "{space}: {one} and {other} name one thing"
        ),
        None => unchecked.push("two names of one thing"),
    }

    // A move of a prefix reads nothing, and builds a name of the space.
    match &tree.prefix {
        Some((of, name, moved)) => {
            let answer = ask::renamed(adapter, name, of);
            assert_eq!(answer.0, SpacePrefixes::Answered, "{space}: {of:?}");
            assert_eq!(
                answer.1.get(name),
                Some(&Renamed::Under(moved.clone())),
                "{space}: {name} under {of:?}"
            );
            assert_eq!(answer, ask::renamed(adapter, name, of), "{space}: again");
            assert_eq!(
                answer,
                ask::renamed(&bare, name, of),
                "{space}: over nothing"
            );
            let built = ask::resolve(adapter, std::slice::from_ref(moved), words).await;
            assert!(
                built[moved].not_a_name_why().is_none(),
                "{space}: {moved} is a name of the space"
            );
        }
        None => unchecked.push("a move of a prefix"),
    }

    // Each thing read is held to a bound of bytes: one past each bound declared, and
    // none past one that is not.
    let mut declared = hook.bounds();
    declared.sort_unstable();
    assert!(
        !declared.is_empty(),
        "{space}: the hook declares no bound of bytes, and every adapter reads bytes"
    );
    let mut given: Vec<&str> = tree.over_bytes.iter().map(OverBytes::bound).collect();
    given.sort_unstable();
    assert_eq!(
        given, declared,
        "{space}: one past each bound of bytes declared"
    );
    for over in &tree.over_bytes {
        if let OverBytes::Root { adapter, names, .. } = over {
            assert!(
                !names.is_empty(),
                "{space}: a root past a bound asks no name"
            );
            let found = ask::resolve(adapter, names, words).await;
            for name in names {
                assert!(
                    cannot_tell(&found[name]),
                    "{space}: {name}, past a bound of what is read for every name, cannot be told: {:?}",
                    found[name]
                );
            }
        }
    }
    // Of its sources: what it reads derived from them, out of step with them, tells no
    // name there or absent.
    let shifted = dir();
    match hook.basis(shifted.path()).await {
        Basis::Sources => {}
        Basis::Derived(shifted) => {
            let Shifted { adapter, names } = *shifted;
            assert!(
                !names.is_empty(),
                "{space}: a tree of a derived thing not of its sources asks no name"
            );
            let found = ask::resolve(&adapter, &names, words).await;
            for name in &names {
                assert!(
                    every().iter().all(|c| matches!(
                        found[name].state(c),
                        ArtifactState::Unknown(Untold::NotOfSources(_))
                    )),
                    "{space}: {name}, read from what is not of its sources, cannot be told as not of them: {:?}",
                    found[name]
                );
            }
        }
    }
    if hook.walks_nesting() {
        assert!(
            tree.too_deep.is_some(),
            "{space}: the adapter walks nesting, and the hook gives nothing past its depth"
        );
    } else if tree.too_deep.is_none() {
        unchecked.push("a depth (it walks no nesting)");
    }
    if tree.unreadable.is_none() {
        unchecked.push("a thing that cannot be read");
    }
    if tree.outside.is_none() {
        unchecked.push("a name outside the root");
    }

    // The walk of what one name holds is held to a bound of its own: the answer of a
    // name does not depend on the names asked with it.
    match &tree.held {
        Some(case) => check_held(&space, adapter, case, words).await,
        None => unchecked.push("a name past the bound of the walk of one name (none given)"),
    }

    // The names a selection takes, as the type of the adapter declares.
    let everything = match Selection::new(vec!["**".to_owned()], Vec::new()) {
        Ok(selection) => selection,
        Err(e) => panic!("{space}: no selection of everything: {e}"),
    };
    if hook.lists() {
        match (&tree.listing, &twin.listing) {
            (Some(case), Some(other)) => {
                check_listing(&space, adapter, case, &twin.adapter, other, words).await;
            }
            _ => unchecked.push("a listing (the adapter cannot list here)"),
        }
    } else {
        for over in [adapter, &bare] {
            assert!(
                matches!(
                    ask::select(over, &everything),
                    SelectionCheck::CannotList(_)
                ),
                "{space}: an adapter that lists nothing says so for a selection"
            );
            assert!(
                matches!(
                    ask::list(over, &everything, words).await,
                    NameListing::CannotList(_)
                ),
                "{space}: an adapter that lists nothing says so for a listing"
            );
        }
        assert!(
            tree.listing.is_none(),
            "{space}: the hook gives a listing for an adapter that lists nothing"
        );
    }

    // Where its names live, as the type of the adapter declares.
    if hook.places() {
        assert!(
            !tree.placed.is_empty(),
            "{space}: the adapter places names, and the hook says where none lives"
        );
        check_places(&space, &tree, &twin, &bare).await;
        if tree.linked.is_none() {
            unchecked.push("a name read through a link inside the root (no symbolic links)");
        }
    } else {
        let asked: BTreeSet<ArtifactName> = names.iter().cloned().collect();
        assert_eq!(
            ask::places(adapter, &names).await,
            CannotPlace::answer(&asked),
            "{space}: an adapter that places nothing says so for every name"
        );
        assert!(
            tree.placed.is_empty(),
            "{space}: the hook places names for an adapter that places nothing"
        );
    }

    // The definition of the space, under the eight headings.
    for heading in headings() {
        assert!(
            hook.source().contains(&format!("\n//! # {heading}\n")),
            "{space}: the module page has no heading `# {heading}`"
        );
    }

    if !unchecked.is_empty() {
        eprintln!(
            "conformance of {space}: not checked: {}",
            unchecked.join("; ")
        );
    }
}
