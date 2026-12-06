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
/// hold more, and `fail` that the text cannot be walked.
#[derive(Debug, Clone, Copy)]
struct Fake;

impl TestsOfText for Fake {
    fn tests_of(&self, path: &RelPath, text: &str) -> Result<FileTests, NonBlank> {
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
            FileTests::MayHoldMore {
                found,
                why: said(format!("fake: {path} may hold more")),
            }
        } else {
            FileTests::Whole(found)
        })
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
    list_tests(lister, tree, Side::After, &select(include), ".t", &Fake)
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
        list_tests::<_, Failed>(&lister, &tree, Side::Before, &select(&["**"]), ".t", &Fake)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn a_file_that_may_hold_more_is_a_part_with_the_adapters_why_and_the_names_it_found() {
    let Some(dir) = in_git(&[
        ("a.t", b"test one\nmore\ntest two\n"),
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
    assert_eq!(
        part.read(),
        &PartRead::Found(names(&["a.t::one", "a.t::two"]))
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
