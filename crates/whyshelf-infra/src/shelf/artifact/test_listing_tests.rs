//! Tests of the one listing of the spaces of tests, over a fake adapter that holds
//! what a text says and a tree in a repository of Git: that this module, and no
//! adapter, owns the files taken, the bounds, the reading, the parts and the causes.

use std::path::Path;

use whyshelf_core::domain::shelf::artifact::{ArtifactKey, Selection};

use super::super::super::state::files::FileStates;
use super::super::conformance;
use super::super::file::ScanLimits;
use super::*;

/// An adapter whose text says what it holds, a line each: `test NAME` is a test of the
/// name `<file>::NAME`, `unwritable` a test that has no name, `more` that the file may
/// hold more (names it does not see, and docs it cannot name too when a line is
/// `docs`), and `fail` that the text cannot be walked. It asks for no other file.
#[derive(Debug, Clone, Copy)]
struct Fake;

/// What the text of a file of [`Fake`] holds.
fn fake_tests(path: &RelPath, text: &str) -> Result<FileTests, NonBlank> {
    if text.lines().any(|line| line == "fail") {
        return Err(said(format!("fake cannot walk {path}")));
    }
    let found = text
        .lines()
        .filter_map(|line| {
            if line == "unwritable" {
                Some(ListedTest::Unwritable)
            } else {
                line.strip_prefix("test ").map(|name| {
                    ListedTest::Named(ArtifactName::new(&format!("{path}::{name}")).unwrap())
                })
            }
        })
        .collect();
    Ok(if text.lines().any(|line| line == "more") {
        let docs = text
            .lines()
            .any(|line| line == "docs")
            .then_some(Unseen::Docs);
        FileTests::MayHoldMore {
            found,
            why: PartWhy {
                unseen: NonEmptySet::new(Unseen::Names, docs),
                said: said(format!("fake: {path} may hold more")),
            },
        }
    } else {
        FileTests::Whole(found)
    })
}

impl TestsOfText for Fake {
    type Pending = Never;

    fn tests_of(&self, path: &RelPath, text: &str) -> Step<Never> {
        Step::Done(fake_tests(path, text))
    }

    fn resume(&self, pending: Never, _: Reached) -> Step<Never> {
        match pending {}
    }

    fn walk_bounds(&self) -> WalkBounds {
        WalkBounds::NONE
    }

    fn item(&self) -> Item {
        Item::Tests
    }

    fn unread_why(&self, path: &RelPath, fault: &ReadFault) -> NonBlank {
        let kind = match fault {
            ReadFault::TooLarge { max } => format!("too large for {max}"),
            ReadFault::Gone => "gone".to_owned(),
            ReadFault::Outside => "outside".to_owned(),
            ReadFault::Unreadable(why) => format!("unreadable: {why}"),
            ReadFault::NotUtf8 => "not utf-8".to_owned(),
            ReadFault::Stopped(why) => format!("stopped: {why}"),
        };
        said(format!("fake: {path} is {kind}"))
    }
}

fn n(text: &str) -> ArtifactName {
    ArtifactName::new(text).unwrap()
}

fn names(texts: &[&str]) -> BTreeSet<ArtifactName> {
    texts.iter().map(|t| n(t)).collect()
}

fn select(include: &[&str]) -> Selection {
    Selection::new(include.iter().map(|s| (*s).to_owned()).collect(), vec![]).unwrap()
}

/// What the error of a listing of this test is: no more than the two the module is
/// generic over.
#[derive(Debug, thiserror::Error)]
enum Failed {
    #[error(transparent)]
    Value(#[from] ValueError),
    #[error(transparent)]
    State(#[from] StateError),
}

/// `files` under a new root, in a repository of Git; none when Git cannot be run.
async fn in_git(files: &[(&str, &[u8])]) -> Option<tempfile::TempDir> {
    if !conformance::git_runs().await {
        return None;
    }
    let dir = tempfile::tempdir().unwrap();
    for (at, bytes) in files {
        let full = dir.path().join(at);
        // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
        tokio::fs::create_dir_all(full.parent().unwrap())
            .await
            .unwrap();
        // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
        tokio::fs::write(&full, bytes).await.unwrap();
    }
    conformance::isolated_git(dir.path(), &["init", "-q"]).await;
    Some(dir)
}

fn lister(root: &Path) -> (Lister, ProjectTree) {
    let tree = ProjectTree::files(FileStates::new(root.to_path_buf()));
    (Lister::on(tree.clone(), 1024), tree)
}

async fn list(
    lister: &Lister,
    tree: &ProjectTree,
    include: &[&str],
) -> Result<NameListing, Failed> {
    list_tests(
        lister,
        tree,
        Side::After,
        &select(include),
        Endings::one(".t"),
        &Fake,
    )
    .await
    .map(|listed| listed.answer)
}

#[tokio::test]
async fn the_files_taken_are_those_of_the_selection_that_end_as_asked_and_each_is_walked() {
    let Some(dir) = in_git(&[
        ("a.t", b"test one\ntest two\n"),
        ("sub/b.t", b"test one\n"),
        ("c.other", b"test not_taken\n"),
        ("d.t", b"nothing\n"),
    ])
    .await
    else {
        return;
    };
    let (lister, tree) = lister(dir.path());
    assert_eq!(
        list(&lister, &tree, &["**"]).await.unwrap(),
        NameListing::All(names(&["a.t::one", "a.t::two", "sub/b.t::one"]))
    );
    assert_eq!(
        list(&lister, &tree, &["sub/*"]).await.unwrap(),
        NameListing::All(names(&["sub/b.t::one"]))
    );
    // A selection that is none gives no listing, and no error.
    assert!(matches!(
        list(&lister, &tree, &["/a"]).await.unwrap(),
        NameListing::CannotList(_)
    ));
    // A side the run does not read is an error.
    assert!(
        list_tests::<_, Failed>(
            &lister,
            &tree,
            Side::Before,
            &select(&["**"]),
            Endings::one(".t"),
            &Fake
        )
        .await
        .is_err()
    );
}

#[test]
fn the_endings_of_a_format_are_the_first_and_any_more_and_a_path_ends_in_one_of_them() {
    let two = Endings::with(".t", &[".u"]);
    assert_eq!(two.first(), ".t");
    assert_eq!(two.iter().collect::<Vec<_>>(), [".t", ".u"]);
    assert!(two.matches("a.t") && two.matches("dir/b.u"));
    assert!(!two.matches("a.v") && !two.matches("a.t.v") && !two.matches("t"));
    let one = Endings::one(".t");
    assert_eq!(one.first(), ".t");
    assert_eq!(one.iter().collect::<Vec<_>>(), [".t"]);
    assert!(one.matches("a.t") && !one.matches("a.u"));
}

#[tokio::test]
async fn a_listing_takes_the_files_that_end_in_any_of_its_endings() {
    let Some(dir) = in_git(&[
        ("a.t", b"test one\n"),
        ("b.u", b"test two\n"),
        ("c.v", b"test not_taken\n"),
    ])
    .await
    else {
        return;
    };
    let (lister, tree) = lister(dir.path());
    let listing = list_tests::<_, Failed>(
        &lister,
        &tree,
        Side::After,
        &select(&["**"]),
        Endings::with(".t", &[".u"]),
        &Fake,
    )
    .await
    .unwrap()
    .answer;
    assert_eq!(listing, NameListing::All(names(&["a.t::one", "b.u::two"])));
}

#[tokio::test]
async fn a_file_that_may_hold_more_is_a_part_with_the_adapters_why_and_the_names_it_found() {
    let Some(dir) = in_git(&[
        ("a.t", b"test one\nmore\ndocs\ntest two\n"),
        ("b.t", b"test three\n"),
    ])
    .await
    else {
        return;
    };
    let (lister, tree) = lister(dir.path());
    let listing = list(&lister, &tree, &["**"]).await.unwrap();
    let NameListing::Parted { found, parts } = &listing else {
        panic!("{listing:?}");
    };
    assert_eq!(found, &names(&["b.t::three"]));
    assert_eq!(parts.len(), 1);
    let part = parts.first();
    assert_eq!(
        part.key(),
        &ArtifactKey::new(
            whyshelf_core::domain::shelf::artifact::Space::new("file").unwrap(),
            n("a.t")
        )
    );
    assert_eq!(part.why().as_str(), "fake: a.t may hold more");
    // The kinds are the adapter's, carried as it gave them.
    assert_eq!(
        part.read(),
        &PartRead::Found {
            names: names(&["a.t::one", "a.t::two"]),
            unseen: NonEmptySet::new(Unseen::Names, [Unseen::Docs]),
        }
    );
}

#[tokio::test]
async fn a_file_that_cannot_be_walked_or_read_is_an_unread_part_in_the_adapters_words() {
    let Some(dir) = in_git(&[
        ("walk.t", b"fail\n"),
        ("utf.t", &[0x74, 0xff, 0x0a]),
        ("ok.t", b"test one\n"),
    ])
    .await
    else {
        return;
    };
    let (lister, tree) = lister(dir.path());
    let listing = list(&lister, &tree, &["**"]).await.unwrap();
    let NameListing::Parted { found, parts } = &listing else {
        panic!("{listing:?}");
    };
    assert_eq!(found, &names(&["ok.t::one"]));
    assert_eq!(parts.len(), 2);
    let said: Vec<(String, PartRead)> = parts
        .iter()
        .map(|p| (p.why().as_str().to_owned(), p.read().clone()))
        .collect();
    assert!(
        said.contains(&("fake cannot walk walk.t".to_owned(), PartRead::Unread)),
        "{said:?}"
    );
    assert!(
        said.contains(&("fake: utf.t is not utf-8".to_owned(), PartRead::Unread)),
        "{said:?}"
    );
}

#[tokio::test]
async fn the_bounds_of_a_listing_are_held_here_names_files_and_bytes_in_all() {
    let Some(dir) = in_git(&[
        ("a.t", b"test one\ntest two\n"),
        ("b.t", b"test three\ntest four\n"),
        ("c.t", b"unwritable\ntest five\n"),
    ])
    .await
    else {
        return;
    };
    let (base, tree) = lister(dir.path());
    // Names: the bound is of the tests listed.
    let names_bound = base.clone().with_limits(ScanLimits {
        names: 3,
        ..ScanLimits::default()
    });
    let listing = list(&names_bound, &tree, &["**"]).await.unwrap();
    let NameListing::Some { found, why } = &listing else {
        panic!("{listing:?}");
    };
    assert_eq!(found.len(), 3);
    assert!(why.as_str().contains("more than 3 names"), "{why}");
    // Files: the listing stops after the files it may read.
    let files_bound = base.clone().with_limits(ScanLimits {
        files: 2,
        ..ScanLimits::default()
    });
    let listing = list(&files_bound, &tree, &["**"]).await.unwrap();
    let NameListing::Some { found, why } = &listing else {
        panic!("{listing:?}");
    };
    assert_eq!(
        found,
        &names(&["a.t::one", "a.t::two", "b.t::three", "b.t::four"])
    );
    assert!(
        why.as_str()
            .starts_with("the listing stops after reading 2 file(s) of 39 bytes in all"),
        "{why}"
    );
    // Bytes in all: a file past the bytes left stops it, though it is within the bound
    // of a file.
    let bytes_bound = base.with_limits(ScanLimits {
        total_bytes: 30,
        ..ScanLimits::default()
    });
    let listing = list(&bytes_bound, &tree, &["**"]).await.unwrap();
    let NameListing::Some { found, why } = &listing else {
        panic!("{listing:?}");
    };
    assert_eq!(found, &names(&["a.t::one", "a.t::two"]));
    assert!(
        why.as_str()
            .starts_with("the listing stops after reading 1 file(s) of 18 bytes in all"),
        "{why}"
    );
}

#[tokio::test]
async fn a_test_that_has_no_name_is_counted_and_a_name_listed_twice_is_one() {
    let Some(dir) = in_git(&[
        ("a.t", b"test one\ntest one\nunwritable\nunwritable\n"),
        ("b.t", b"test two\n"),
    ])
    .await
    else {
        return;
    };
    let (lister, tree) = lister(dir.path());
    let listing = list(&lister, &tree, &["**"]).await.unwrap();
    let NameListing::Some { found, why } = &listing else {
        panic!("{listing:?}");
    };
    assert_eq!(found, &names(&["a.t::one", "b.t::two"]));
    assert_eq!(
        why.as_str(),
        "2 test(s) whose name cannot be written as a name of the space"
    );
}

/// An adapter whose text says what it holds and what other files it reads, a line
/// each: `test NAME` is a test of the name `<file>::NAME`, and `read PATH` a file it
/// asks for before it answers.
#[derive(Debug, Clone, Copy)]
struct Reader;

/// A walk of [`Reader`] waiting for the files it asked for: the names it found.
struct ReadPending {
    names: Vec<String>,
}

impl Unsettle for ReadPending {
    type Answer = Result<FileTests, NonBlank>;

    fn unsettled(self) -> Self::Answer {
        Err(said("reader: the walk did not settle".to_owned()))
    }
}

/// The names `names`, every test of a file.
fn whole(names: &[String]) -> FileTests {
    FileTests::Whole(
        names
            .iter()
            .map(|name| ListedTest::Named(n(name)))
            .collect(),
    )
}

impl TestsOfText for Reader {
    type Pending = ReadPending;

    fn tests_of(&self, path: &RelPath, text: &str) -> Step<ReadPending> {
        let names: Vec<String> = text
            .lines()
            .filter_map(|line| line.strip_prefix("test "))
            .map(|name| format!("{path}::{name}"))
            .collect();
        let reads: Vec<RelPath> = text
            .lines()
            .filter_map(|line| line.strip_prefix("read "))
            .map(|at| at.parse().unwrap())
            .collect();
        match NonEmptyVec::from_vec(reads) {
            Ok(paths) => Step::Reads {
                paths,
                pending: ReadPending { names },
            },
            Err(_) => Step::Done(Ok(whole(&names))),
        }
    }

    fn resume(&self, pending: ReadPending, _: Reached) -> Step<ReadPending> {
        Step::Done(Ok(whole(&pending.names)))
    }

    fn walk_bounds(&self) -> WalkBounds {
        WalkBounds {
            fetches: 8,
            bytes: 1024,
        }
    }

    fn unread_why(&self, path: &RelPath, _: &ReadFault) -> NonBlank {
        said(format!("reader: {path} is not read"))
    }

    fn item(&self) -> Item {
        Item::Tests
    }
}

async fn read_listing(lister: &Lister, tree: &ProjectTree) -> NameListing {
    list_tests::<_, Failed>(
        lister,
        tree,
        Side::After,
        &select(&["**"]),
        Endings::one(".t"),
        &Reader,
    )
    .await
    .unwrap()
    .answer
}

#[tokio::test]
async fn the_bytes_in_all_are_counted_once_in_the_reader() {
    // `a.t` and `b.t` are 20 bytes each, `c.t` 11, and the file both read 11.
    let Some(dir) = in_git(&[
        ("a.t", b"read m.mod\ntest one\n"),
        ("b.t", b"read m.mod\ntest two\n"),
        ("c.t", b"test three\n"),
        ("m.mod", b"0123456789\n"),
    ])
    .await
    else {
        return;
    };
    let (base, tree) = lister(dir.path());
    assert_eq!(
        read_listing(&base, &tree).await,
        NameListing::All(names(&["a.t::one", "b.t::two", "c.t::three"]))
    );
    // The file both read is counted once: 20, 11 and 20.
    let files = base.clone().with_limits(ScanLimits {
        files: 2,
        ..ScanLimits::default()
    });
    let listing = read_listing(&files, &tree).await;
    let NameListing::Some { found, why } = &listing else {
        panic!("{listing:?}");
    };
    assert_eq!(found, &names(&["a.t::one", "b.t::two"]));
    assert!(
        why.as_str()
            .starts_with("the listing stops after reading 2 file(s) of 51 bytes in all"),
        "{why}"
    );
    // A file past the bytes left stops the listing as before, the bytes of the file
    // read for the walk among those read.
    let bytes = base.clone().with_limits(ScanLimits {
        total_bytes: 50,
        ..ScanLimits::default()
    });
    let listing = read_listing(&bytes, &tree).await;
    let NameListing::Some { found, why } = &listing else {
        panic!("{listing:?}");
    };
    assert_eq!(found, &names(&["a.t::one"]));
    assert!(
        why.as_str()
            .starts_with("the listing stops after reading 1 file(s) of 31 bytes in all"),
        "{why}"
    );
    // A file a walk asks for past the bytes left stops the listing before the file
    // walked, in the same words.
    let walked = base.with_limits(ScanLimits {
        total_bytes: 25,
        ..ScanLimits::default()
    });
    let listing = read_listing(&walked, &tree).await;
    let NameListing::Some { found, why } = &listing else {
        panic!("{listing:?}");
    };
    assert!(found.is_empty(), "{found:?}");
    assert!(
        why.as_str()
            .starts_with("the listing stops after reading 0 file(s) of 20 bytes in all"),
        "{why}"
    );
}

#[tokio::test]
async fn an_adapter_that_reaches_nothing_lists_as_before() {
    // `Fake` asks for no other file: its walk is never pending, and the listing reads
    // and counts the files taken alone.
    assert_eq!(Fake.walk_bounds(), WalkBounds::NONE);
    let Some(dir) = in_git(&[("a.t", b"test one\n"), ("b.t", b"test two\n")]).await else {
        return;
    };
    let (base, tree) = lister(dir.path());
    assert_eq!(
        list(&base, &tree, &["**"]).await.unwrap(),
        NameListing::All(names(&["a.t::one", "b.t::two"]))
    );
    let bound = base.with_limits(ScanLimits {
        total_bytes: 12,
        ..ScanLimits::default()
    });
    let listing = list(&bound, &tree, &["**"]).await.unwrap();
    let NameListing::Some { found, why } = &listing else {
        panic!("{listing:?}");
    };
    assert_eq!(found, &names(&["a.t::one"]));
    assert!(
        why.as_str()
            .starts_with("the listing stops after reading 1 file(s) of 9 bytes in all"),
        "{why}"
    );
}

/// A walk that asks for one path each round, the same one or a new one, and counts
/// how often it was resumed; when `done_on_past`, it answers once every path it was
/// given is past the bound.
struct Walk {
    resumed: usize,
    new_each_round: bool,
    done_on_past: bool,
}

impl Unsettle for Walk {
    type Answer = (usize, &'static str);

    fn unsettled(self) -> Self::Answer {
        (self.resumed, "unsettled")
    }
}

/// The next round of `walk`.
fn asks(walk: Walk) -> Step<Walk> {
    let path = if walk.new_each_round {
        format!("f{}.t", walk.resumed)
    } else {
        "a.t".to_owned()
    };
    Step::Reads {
        paths: NonEmptyVec::new(path.parse().unwrap(), Vec::new()),
        pending: walk,
    }
}

/// `walk`, resumed with `read`.
fn resumed(mut walk: Walk, read: Reached) -> Step<Walk> {
    walk.resumed += 1;
    let past = read
        .0
        .iter()
        .all(|(_, fetched)| matches!(fetched, Fetched::PastBound(_)));
    if past && walk.done_on_past {
        return Step::Done((walk.resumed, "done"));
    }
    asks(walk)
}

/// What the asking of `walk` comes to, over an empty tree, held to 128 paths.
async fn settled(walk: Walk) -> Settled<(usize, &'static str)> {
    let dir = tempfile::tempdir().unwrap();
    let tree = ProjectTree::files(FileStates::new(dir.path().to_path_buf()));
    let mut sources = Sources::for_ask(&tree, Side::After, 1024);
    let mut budget = WalkBudget::new(WalkBounds {
        fetches: 128,
        bytes: 1024,
    });
    settle(&mut sources, &mut budget, asks(walk), resumed).await
}

#[tokio::test]
async fn settle_ends_by_itself_when_an_adapter_asks_for_nothing_new() {
    // The same path again: the second round names nothing new, its path is given past
    // the bound, the walk is resumed once, and still asking it is given up.
    let Settled::Done(again) = settled(Walk {
        resumed: 0,
        new_each_round: false,
        done_on_past: false,
    })
    .await
    else {
        panic!("the asking ends");
    };
    assert_eq!(again, (2, "unsettled"));
    // A new path each round: the round after the bound of paths ends it the same way.
    let Settled::Done(new) = settled(Walk {
        resumed: 0,
        new_each_round: true,
        done_on_past: false,
    })
    .await
    else {
        panic!("the asking ends");
    };
    assert_eq!(new, (129, "unsettled"));
}

#[tokio::test]
async fn receiving_past_bound_in_the_129th_round_ends_as_done() {
    let Settled::Done(done) = settled(Walk {
        resumed: 0,
        new_each_round: true,
        done_on_past: true,
    })
    .await
    else {
        panic!("the asking ends");
    };
    assert_eq!(done, (129, "done"));
}

/// A walk that asks the rounds `rounds` in turn, each of the walk or of a stage with a
/// count of two paths of its own, and keeps the bound each path given was past.
struct Staged {
    rounds: &'static [(&'static [&'static str], bool)],
    got: Vec<Vec<Option<WalkBound>>>,
}

impl Staged {
    fn next(self) -> Step<Self> {
        let Some((paths, _)) = self.rounds.get(self.got.len()) else {
            return Step::Done(self.got);
        };
        let paths = paths.iter().map(|path| path.parse().unwrap()).collect();
        Step::Reads {
            paths: NonEmptyVec::from_vec(paths).unwrap(),
            pending: self,
        }
    }
}

impl Unsettle for Staged {
    type Answer = Vec<Vec<Option<WalkBound>>>;

    fn unsettled(self) -> Self::Answer {
        self.got
    }

    fn own_fetches(&self) -> Option<usize> {
        self.rounds
            .get(self.got.len())
            .and_then(|(_, own)| own.then_some(2))
    }
}

#[tokio::test]
async fn a_stage_with_a_count_of_its_own_spends_none_of_the_walks() {
    let dir = tempfile::tempdir().unwrap();
    let tree = ProjectTree::files(FileStates::new(dir.path().to_path_buf()));
    let mut sources = Sources::for_ask(&tree, Side::After, 1024);
    let mut budget = WalkBudget::new(WalkBounds {
        fetches: 3,
        bytes: 1024,
    });
    let walk = Staged {
        rounds: &[
            (&["a.t", "b.t", "c.t", "d.t"], false),
            // `a.t` was asked for before: it is not counted again.
            (&["a.t", "e.t"], true),
            (&["f.t", "g.t"], true),
        ],
        got: Vec::new(),
    };
    let resume = |mut walk: Staged, read: Reached| {
        let past = read.0.iter().map(|(_, fetched)| match fetched {
            Fetched::PastBound(bound) => Some(*bound),
            _ => None,
        });
        walk.got.push(past.collect());
        walk.next()
    };
    let Settled::Done(got) = settle(&mut sources, &mut budget, walk.next(), resume).await else {
        panic!("the asking ends");
    };
    assert_eq!(
        got,
        [
            vec![None, None, None, Some(WalkBound::Fetches { max: 3 })],
            vec![None, None],
            vec![None, Some(WalkBound::Fetches { max: 2 })],
        ]
    );
}
