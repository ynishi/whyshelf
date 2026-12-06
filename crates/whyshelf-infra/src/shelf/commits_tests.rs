//! Tests of [`CommitsToml`]: what is at the path of the map, read in a directory and in
//! commits of Git, each kind of file that is no map, and the identity of the content as
//! each side keeps it.

use std::path::Path;

use whyshelf_core::app::shelf::{CommitsRead, CommitsReading, Linked, Side};
use whyshelf_core::domain::location::RelPath;
use whyshelf_core::domain::shelf::commits::{CommitsDecl, CommitsUnread, IdentityDecl, NotAFile};
use whyshelf_core::domain::shelf::stored::StoredContent;

use super::super::sharing_tests::{git_runs, isolated_git};
use super::super::state::files::FileStates;
use super::super::state::git::GitStates;
use super::super::state::{GitAfter, ProjectTree};
use super::*;

const MAP: &str = ".whyshelf/commits.toml";

fn rel(text: &str) -> RelPath {
    text.parse().unwrap()
}

fn on(state: ProjectTree) -> CommitsToml {
    CommitsToml::on(state, rel(MAP), rel(".whyshelf/ledger"))
}

fn in_dir(dir: &Path) -> CommitsToml {
    on(ProjectTree::files(FileStates::new(dir.to_path_buf())))
}

async fn write_bytes(dir: &Path, at: &str, bytes: &[u8]) {
    let path = dir.join(at);
    tokio::fs::create_dir_all(path.parent().unwrap())
        .await
        .unwrap();
    tokio::fs::write(path, bytes).await.unwrap();
}

/// What the map at `bytes` reads as, in a directory.
async fn read_of(bytes: &[u8]) -> CommitsReading {
    let dir = tempfile::tempdir().unwrap();
    write_bytes(dir.path(), MAP, bytes).await;
    in_dir(dir.path()).read(Side::After).await.unwrap()
}

/// Why the map at `bytes` is not read as one.
async fn unread_of(bytes: &[u8]) -> CommitsUnread {
    match read_of(bytes).await {
        CommitsReading::Read { decl: Err(why), .. } => why,
        other => panic!("{other:?}"),
    }
}

const SOUND: &str = "keepers = [\"ana\"]\n\n[[identity]]\nid = \"ana\"\nemails = [\"ana@example.org\"]\nnames = [\"ana\"]\nran_for = { names = [\"bo\"], kinds = [\"same\"] }\n";

#[tokio::test]
async fn a_map_of_the_form_is_read_as_its_plain_values() {
    let CommitsReading::Read { decl, stored } = read_of(SOUND.as_bytes()).await else {
        panic!("a file");
    };
    let decl: CommitsDecl = decl.unwrap();
    assert_eq!(decl.keepers, ["ana"]);
    let [
        IdentityDecl {
            id,
            emails,
            names,
            ran_for: Some(ran_for),
        },
    ] = decl.identities.as_slice()
    else {
        panic!("{decl:?}");
    };
    assert_eq!((id.as_str(), emails.len(), names.len()), ("ana", 1, 1));
    assert_eq!((ran_for.names.len(), ran_for.kinds.len()), (1, 1));
    assert!(matches!(stored, StoredContent::Hashed(_)));
}

#[tokio::test]
async fn nothing_at_the_path_is_absent_and_a_directory_is_no_file() {
    let dir = tempfile::tempdir().unwrap();
    let map = in_dir(dir.path());
    assert_eq!(map.read(Side::After).await.unwrap(), CommitsReading::Absent);
    tokio::fs::create_dir_all(dir.path().join(MAP))
        .await
        .unwrap();
    assert_eq!(
        map.read(Side::After).await.unwrap(),
        CommitsReading::NotAFile(NotAFile::Dir)
    );
}

#[tokio::test]
async fn each_file_that_is_no_map_says_why() {
    assert_eq!(unread_of(b"\xff\xfe").await, CommitsUnread::NotText);
    for not_the_form in [
        "keepers = [".as_bytes(),
        b"keeper = [\"ana\"]\n",
        b"[[identity]]\nid = \"a\"\nran_for = { names = [\"b\"] }\n",
    ] {
        assert!(
            matches!(
                unread_of(not_the_form).await,
                CommitsUnread::NotTheForm { .. }
            ),
            "{}",
            String::from_utf8_lossy(not_the_form)
        );
    }
    let large = vec![b'#'; usize::try_from(MOST_BYTES).unwrap() + 1];
    assert_eq!(
        unread_of(&large).await,
        CommitsUnread::TooLarge { most: MOST_BYTES }
    );
}

#[tokio::test]
async fn the_same_bytes_in_a_directory_are_the_same_digest_and_one_byte_more_is_not() {
    let stored = |reading: CommitsReading| match reading {
        CommitsReading::Read { stored, .. } => stored,
        other => panic!("{other:?}"),
    };
    let one = stored(read_of(SOUND.as_bytes()).await);
    let same = stored(read_of(SOUND.as_bytes()).await);
    let more = stored(read_of(format!("{SOUND}\n").as_bytes()).await);
    assert_eq!(one, same);
    assert_ne!(one, more);
}

#[cfg(unix)]
#[tokio::test]
async fn a_link_on_the_way_to_the_map_or_the_ledger_is_told() {
    let dir = tempfile::tempdir().unwrap();
    write_bytes(dir.path(), "elsewhere/commits.toml", SOUND.as_bytes()).await;
    tokio::fs::create_dir_all(dir.path().join(".whyshelf"))
        .await
        .unwrap();
    tokio::fs::symlink("../elsewhere/commits.toml", dir.path().join(MAP))
        .await
        .unwrap();
    let map = in_dir(dir.path());
    assert_eq!(
        map.read(Side::After).await.unwrap(),
        CommitsReading::ThroughLink
    );
    assert_eq!(
        map.ledger_linked(Side::After).await.unwrap(),
        Linked::Direct
    );
    tokio::fs::create_dir_all(dir.path().join("store"))
        .await
        .unwrap();
    tokio::fs::symlink("../store", dir.path().join(".whyshelf/ledger"))
        .await
        .unwrap();
    assert_eq!(
        map.ledger_linked(Side::After).await.unwrap(),
        Linked::ThroughLink
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_broken_link_at_the_map_is_absent() {
    let dir = tempfile::tempdir().unwrap();
    tokio::fs::create_dir_all(dir.path().join(".whyshelf"))
        .await
        .unwrap();
    tokio::fs::symlink("../nothing/commits.toml", dir.path().join(MAP))
        .await
        .unwrap();
    assert_eq!(
        in_dir(dir.path()).read(Side::After).await.unwrap(),
        CommitsReading::Absent
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_link_to_a_directory_at_the_map_is_through_a_link() {
    let dir = tempfile::tempdir().unwrap();
    tokio::fs::create_dir_all(dir.path().join(".whyshelf"))
        .await
        .unwrap();
    tokio::fs::create_dir_all(dir.path().join("store"))
        .await
        .unwrap();
    tokio::fs::symlink("../store", dir.path().join(MAP))
        .await
        .unwrap();
    assert_eq!(
        in_dir(dir.path()).read(Side::After).await.unwrap(),
        CommitsReading::ThroughLink
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_loop_of_links_at_the_map_is_an_error_and_not_absent() {
    let dir = tempfile::tempdir().unwrap();
    tokio::fs::create_dir_all(dir.path().join(".whyshelf"))
        .await
        .unwrap();
    tokio::fs::symlink("commits.toml", dir.path().join(MAP))
        .await
        .unwrap();
    assert!(in_dir(dir.path()).read(Side::After).await.is_err());
}

/// A repository with an empty commit and then one holding `.whyshelf` as a link to
/// `target` (a directory `docs` with a file, and `outside/` beside the project), read
/// at the side after; none when no `git` runs.
#[cfg(unix)]
async fn git_reading_with_whyshelf_link(target: &str) -> Option<CommitsReading> {
    if !git_runs().await {
        return None;
    }
    let iso = isolated_git().await;
    iso.init().await;
    iso.run(&iso.root, &["commit", "-q", "--allow-empty", "-m", "first"])
        .await;
    iso.write("docs/readme.md", "no map here\n").await;
    tokio::fs::symlink(target, iso.root.join(".whyshelf"))
        .await
        .unwrap();
    iso.run(&iso.root, &["add", "-A"]).await;
    iso.run(&iso.root, &["commit", "-q", "-m", "link"]).await;
    let states = GitStates::open(
        iso.root.clone(),
        "HEAD~1",
        &GitAfter::Commit("HEAD".to_owned()),
    )
    .await
    .unwrap();
    Some(
        on(ProjectTree::git(states))
            .read(Side::After)
            .await
            .unwrap(),
    )
}

#[cfg(unix)]
#[tokio::test]
async fn in_git_a_link_inside_the_tree_to_a_directory_with_no_map_is_absent() {
    if let Some(reading) = git_reading_with_whyshelf_link("docs").await {
        assert_eq!(reading, CommitsReading::Absent);
    }
}

#[cfg(unix)]
#[tokio::test]
async fn in_git_a_link_out_of_the_tree_is_through_a_link() {
    if let Some(reading) = git_reading_with_whyshelf_link("../outside").await {
        assert_eq!(reading, CommitsReading::ThroughLink);
    }
}

#[tokio::test]
async fn a_change_of_the_attributes_changes_what_is_read_and_not_what_is_kept() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init().await;
    iso.write(MAP, SOUND).await;
    iso.run(&iso.root, &["add", "-A"]).await;
    iso.run(&iso.root, &["commit", "-q", "-m", "map"]).await;
    iso.write(".gitattributes", "* text eol=crlf\n").await;
    iso.run(&iso.root, &["add", ".gitattributes"]).await;
    iso.run(&iso.root, &["commit", "-q", "-m", "crlf"]).await;
    let states = GitStates::open(
        iso.root.clone(),
        "HEAD~1",
        &GitAfter::Commit("HEAD".to_owned()),
    )
    .await
    .unwrap();
    let tree = ProjectTree::git(states);
    let map = on(tree.clone());
    let (before, after) = (
        map.read(Side::Before).await.unwrap(),
        map.read(Side::After).await.unwrap(),
    );
    let stored_of = |reading: &CommitsReading| match reading {
        CommitsReading::Read { stored, .. } => stored.clone(),
        other => panic!("{other:?}"),
    };
    assert!(matches!(stored_of(&before), StoredContent::Named(_)));
    assert_eq!(stored_of(&before), stored_of(&after));
    // What a reading sees differs: the side after converts the line ends.
    let names = std::collections::BTreeSet::from([rel(MAP)]);
    let bytes = |side| {
        let tree = tree.clone();
        let names = names.clone();
        async move {
            match whyshelf_core::app::shelf::StateRead::read(
                &tree,
                side,
                &names,
                whyshelf_core::app::shelf::ByteBound::WHOLE,
            )
            .await
            .unwrap()
            .remove(&rel(MAP))
            .unwrap()
            .unwrap()
            {
                whyshelf_core::app::shelf::AtSide::There(bytes) => bytes,
                other => panic!("{other:?}"),
            }
        }
    };
    assert_ne!(bytes(Side::Before).await, bytes(Side::After).await);
}
