//! What the readers of Git answer where Git is there and cannot read the repository,
//! outside a work tree, and with no `git` to run, each for its own reason; how one
//! blob reads back (there, not there, past its bound, or an object Git holds and
//! cannot read); and that the space `file` tells a refusal beside each of its answers.
//!
//! Each test makes its own repository with the place apart of [`sharing_tests`]
//! (no settings of the person's), and passes where `git` cannot be run.
//!
//! [`sharing_tests`]: super::sharing_tests

use std::collections::BTreeSet;
use std::path::Path;

use whyshelf_core::app::shelf::{
    ByteBound, JudgeRequest, Judgement, LedgerRead, NameList, RevisionSource, SharingSource,
    ShelfApp, Side, SpaceAdapter, SpaceReadBack, SpaceSuggest, StateList, StateRead, TreeFiles,
};
use whyshelf_core::domain::location::RelPath;
use whyshelf_core::domain::shelf::artifact::{
    ArtifactName, ArtifactReadings, ArtifactState, Comparison, ContentAddress, NameListing,
    Revision, Selection, SpaceAsks, Vouched,
};
use whyshelf_core::domain::shelf::ledger::{Admit, GoneName, Ledger, MoveNote, PinnedNames};
use whyshelf_core::domain::shelf::sharing::SharedPart;
use whyshelf_core::domain::shelf::store::{StoreAnswer, StoreNotice};

use super::artifact::file::FileSpace;
use super::git::{BlobNames, BlobRead, Git, GitError, InRepo, Repository};
use super::ledger::JsonLedger;
use super::sharing::SharingError;
use super::sharing_tests::{Isolated, broken_gitdir, git_runs, isolated_git, stand_in};
use super::state::files::FileStates;

fn rel(text: &str) -> RelPath {
    text.parse().unwrap()
}

/// A name of Git's form that no repository of a test holds.
const NO_SUCH_OBJECT: &str = "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee";

fn address(oid: &str) -> ContentAddress {
    ContentAddress::from_validated(oid.to_owned()).unwrap()
}

fn revision(oid: &str) -> Revision {
    Revision::from_validated(oid.to_owned()).unwrap()
}

/// The words a refusal carries.
fn words<T>(answer: &InRepo<T>) -> String {
    match answer {
        InRepo::Refused(refusal) => refusal.clone().into_store().said().as_str().to_owned(),
        _ => panic!("not a refusal"),
    }
}

/// The answer of a reader, what it read left out.
fn unit<T>(answer: InRepo<T>) -> InRepo<()> {
    match answer {
        InRepo::Read(_) => InRepo::Read(()),
        InRepo::Outside => InRepo::Outside,
        InRepo::NoGit => InRepo::NoGit,
        InRepo::Refused(refusal) => InRepo::Refused(refusal),
    }
}

/// Every reader of `git`, asked once each: the blob names of `a.txt`, the files of
/// the work tree, the renames since a revision, and a blob by its name.
async fn every_reader(git: &Git) -> [InRepo<()>; 4] {
    let a = rel("a.txt");
    [
        unit(git.blob_names(&[&a]).await.unwrap()),
        unit(git.work_tree_files(1 << 20).await.unwrap()),
        unit(
            git.renames_since(&revision(NO_SUCH_OBJECT), 1 << 20)
                .await
                .unwrap(),
        ),
        unit(git.read_blob(&address(NO_SUCH_OBJECT)).await.unwrap()),
    ]
}

// Where the root is: the four answers of `Git::repository`.

/// The main case of the issue: Git does not trust the owner of the repository. Its
/// words are the line it stops with, not the hint on how to add an exception after it;
/// the gate still stops the run with them.
#[tokio::test]
async fn dubious_ownership_is_refused_with_git_s_fatal_line() {
    if !git_runs().await {
        return;
    }
    let mut iso = isolated_git().await;
    iso.init().await;
    // Git's own switch for its tests of this case: given to the adapter's Git, which
    // keeps no `GIT_*` variable of the caller's.
    iso.env
        .push(("GIT_TEST_ASSUME_DIFFERENT_OWNER".to_owned(), "1".to_owned()));
    let Repository::Refused(refusal) = iso.git().repository().await.unwrap() else {
        eprintln!("not checked: this git does not read GIT_TEST_ASSUME_DIFFERENT_OWNER");
        return;
    };
    let said = refusal.into_store().said().as_str().to_owned();
    assert!(
        said.starts_with("fatal: detected dubious ownership"),
        "{said}"
    );
    assert!(!said.contains("safe.directory"), "{said}");
    match iso.sharing().ignored(&SharedPart::GATE).await {
        Err(SharingError::Git(GitError::Unusable { stderr })) => {
            assert!(stderr.contains("dubious ownership"), "{stderr}");
        }
        other => panic!("{other:?}"),
    }
}

/// A repository Git cannot read (a `.git` file naming a directory that is not there)
/// is a refusal with Git's words, apart from outside and from no git; the gate and the
/// revision still fail the run with them.
#[tokio::test]
async fn repository_tells_a_repository_git_cannot_read_apart_as_refused_with_git_s_words() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    assert_eq!(iso.git().repository().await.unwrap(), Repository::Outside);
    let nowhere = iso.tmp.path().join("no-such-git");
    assert_eq!(
        iso.git().with_program(nowhere).repository().await.unwrap(),
        Repository::NoGit
    );
    broken_gitdir(&iso).await;
    let Repository::Refused(refusal) = iso.git().repository().await.unwrap() else {
        panic!("a broken `.git` file is a repository Git cannot read");
    };
    let said = refusal.into_store().said().as_str().to_owned();
    // What follows `fatal: ` differs between versions of Git (`not a git repository:
    // <path>`, `gitfile does not point to a valid repository: <path>`).
    assert!(said.starts_with("fatal: "), "{said}");
    assert!(
        matches!(
            iso.sharing().ignored(&SharedPart::GATE).await,
            Err(SharingError::Git(GitError::Unusable { .. }))
        ),
        "the gate fails the run"
    );
    assert!(
        matches!(iso.git().revision().await, Err(GitError::Unusable { .. })),
        "the revision fails the run"
    );
}

// The readers.

#[tokio::test]
async fn every_reader_answers_refused_where_git_cannot_read_the_repository() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.write("a.txt", "one\n").await;
    broken_gitdir(&iso).await;
    for answer in every_reader(&iso.git()).await {
        assert!(matches!(answer, InRepo::Refused(_)), "{answer:?}");
        assert!(words(&answer).starts_with("fatal: "), "{answer:?}");
    }
}

#[tokio::test]
async fn every_reader_answers_outside_and_no_git_for_their_own_reason() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.write("a.txt", "one\n").await;
    for answer in every_reader(&iso.git()).await {
        assert_eq!(answer, InRepo::Outside);
    }
    let nowhere = iso.tmp.path().join("no-such-git");
    for answer in every_reader(&iso.git().with_program(nowhere)).await {
        assert_eq!(answer, InRepo::NoGit);
    }
}

/// The blob name of the file at `at` under the project's root, as Git names it.
async fn oid_of(iso: &Isolated, at: &str) -> String {
    iso.run(&iso.root, &["hash-object", at])
        .await
        .trim()
        .to_owned()
}

/// The path of the loose object `oid` names, in the repository at `root`.
fn loose_object(root: &Path, oid: &str) -> std::path::PathBuf {
    root.join(".git/objects").join(&oid[..2]).join(&oid[2..])
}

/// One commit, read back each way: there; not there (Git's `missing`, nothing on
/// stderr); past the bound read within; and an object Git holds and cannot read, a
/// damaged one and one it may not open, with the line that names it as Git's words.
#[tokio::test]
async fn a_blob_is_read_missing_past_its_bound_or_unreadable_each_for_its_own_reason() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init().await;
    iso.write("a.txt", "one\n").await;
    iso.write("b.txt", "two\n").await;
    iso.run(&iso.root, &["add", "."]).await;
    iso.run(&iso.root, &["commit", "-q", "-m", "first"]).await;
    let (a, b) = (oid_of(&iso, "a.txt").await, oid_of(&iso, "b.txt").await);
    let git = iso.git();

    assert_eq!(
        git.read_blob(&address(&a)).await.unwrap(),
        InRepo::Read(BlobRead::Content(b"one\n".to_vec()))
    );
    let missing = git.read_blob(&address(NO_SUCH_OBJECT)).await.unwrap();
    assert_eq!(missing, InRepo::Read(BlobRead::NotThere));
    assert_eq!(missing.into_store(), StoreAnswer::NotKept);
    let past = git.read_blob_within(&address(&a), 1).await.unwrap();
    assert_eq!(past, InRepo::Read(BlobRead::PastBound { len: 4, cap: 1 }));
    assert!(matches!(past.into_store(), StoreAnswer::Withheld(_)));
    // A commit and a tree are no content of a file: not there, as `cat-file blob`
    // refused them.
    let commit = iso.run(&iso.root, &["rev-parse", "HEAD"]).await;
    let tree = iso.run(&iso.root, &["rev-parse", "HEAD^{tree}"]).await;
    for other in [commit.trim(), tree.trim()] {
        assert_eq!(
            git.read_blob(&address(other)).await.unwrap(),
            InRepo::Read(BlobRead::NotThere),
            "{other}"
        );
    }

    // A damaged object: its file is no zlib stream.
    let file = loose_object(&iso.root, &a);
    tokio::fs::remove_file(&file).await.unwrap();
    tokio::fs::write(&file, b"not an object").await.unwrap();
    let damaged = git.read_blob(&address(&a)).await.unwrap();
    let InRepo::Read(BlobRead::Unreadable(refusal)) = damaged.clone() else {
        panic!("a damaged object is one Git cannot read: {damaged:?}");
    };
    let said = refusal.into_store().said().as_str().to_owned();
    assert!(said.contains(&a), "the line that names the object: {said}");
    assert!(matches!(damaged.into_store(), StoreAnswer::Refused(_)));

    // An object Git may not open: not checked where the file can be read anyway (as
    // root).
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let file = loose_object(&iso.root, &b);
        tokio::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000))
            .await
            .unwrap();
        if tokio::fs::read(&file).await.is_ok() {
            eprintln!("not checked: a file of mode 000 can be read here");
        } else {
            let closed = git.read_blob(&address(&b)).await.unwrap();
            let InRepo::Read(BlobRead::Unreadable(refusal)) = closed.clone() else {
                panic!("an object Git may not open is one it cannot read: {closed:?}");
            };
            let said = refusal.into_store().said().as_str().to_owned();
            assert!(said.contains(&b), "the line that names the object: {said}");
            assert!(matches!(closed.into_store(), StoreAnswer::Refused(_)));
        }
        tokio::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o444))
            .await
            .unwrap();
    }
}

/// A filter driver whose name holds `=` cannot be shut out: no blob is named, and the
/// address is held back, not read as outside a repository.
#[tokio::test]
async fn a_driver_that_cannot_be_shut_out_is_withheld_not_outside() {
    if !git_runs().await {
        return;
    }
    let iso = isolated_git().await;
    iso.init().await;
    iso.write("a.txt", "one\n").await;
    let config = iso.root.join(".git/config");
    let mut text = tokio::fs::read_to_string(&config).await.unwrap();
    text.push_str("[filter \"x=y\"]\n\tclean = cat\n");
    tokio::fs::write(&config, text).await.unwrap();
    assert_eq!(
        iso.git().blob_names(&[&rel("a.txt")]).await.unwrap(),
        InRepo::Read(BlobNames::DriverUnshut)
    );
    let states = FileStates::new(iso.root.clone());
    let names = BTreeSet::from([rel("a.txt")]);
    assert!(matches!(
        StateRead::addresses(&states, Side::After, &names)
            .await
            .unwrap(),
        StoreAnswer::Withheld(_)
    ));
}

// The space `file`.

const BOOKS: &str = "[[book]]\nname = \"note\"\ndir = \"notes\"\nkey = { prefix = \"N\" }\n[[book.field]]\nname = \"title\"\ntype = \"text\"\nrequired = true\n[[book.link]]\nname = \"files\"\ntarget = \"artifact\"\nspace = \"file\"\nmeans = \"depends\"\n";

const NOTE: &str = "---\nid: \"01a1c4f0-0000-7000-8000-000000000001\"\nkey: \"N-1\"\ntitle: \"A note\"\nfiles: [\"src/a.rs\"]\n---\nThe body.\n";

const CODE: &str = "fn one() {}\nfn two() {}\nfn three() {}\n";

/// A project whose note stands on `src/a.rs`, committed and approved at that commit
/// (its pin compares `compare` when given), then `src/a.rs` moved to `src/b.rs` in the
/// work tree, and the `.git` directory replaced by a `.git` file naming a directory
/// that is not there: what the search for moves reads.
async fn approved_then_unreadable(compare: Option<&str>) -> Isolated {
    let iso = isolated_git().await;
    let books = match compare {
        Some(compare) => format!("{BOOKS}compare = \"{compare}\"\n"),
        None => BOOKS.to_owned(),
    };
    iso.write(".whyshelf/books.toml", &books).await;
    iso.write("notes/N-1.md", NOTE).await;
    iso.write("src/a.rs", CODE).await;
    iso.init().await;
    iso.run(&iso.root, &["add", "."]).await;
    iso.run(&iso.root, &["commit", "-q", "-m", "start"]).await;
    let mut app = ShelfApp::new(
        super::Project::new(iso.root.clone(), Some("t".to_owned()), None, None).unwrap(),
    );
    app.judge_all(whyshelf_core::domain::nonempty::NonEmptyVec::new(
        JudgeRequest {
            judgement: Judgement::Approve {
                until: None,
                reason: None,
                again: false,
                amendment: None,
            },
            reference: "N-1".parse().unwrap(),
            by: Default::default(),
        },
        Vec::new(),
    ))
    .await
    .unwrap();
    tokio::fs::remove_file(iso.root.join("src/a.rs"))
        .await
        .unwrap();
    iso.write("src/b.rs", CODE).await;
    tokio::fs::remove_dir_all(iso.root.join(".git"))
        .await
        .unwrap();
    broken_gitdir(&iso).await;
    iso
}

/// The gone names of the project at `root`, read as the use case reads them: the
/// ledger's pinned names, resolved by the space `file`.
async fn gone_at(root: &Path) -> Vec<GoneName> {
    let ledger = JsonLedger::new(root, ".whyshelf/ledger".parse().unwrap());
    let pinned = PinnedNames::of(&Ledger::build(
        ledger.read(Side::After).await.unwrap().records,
        &Admit::unruled(),
    ));
    let source = FileSpace::new(root.to_path_buf());
    let mut readings = ArtifactReadings::new();
    for (space, names) in pinned.asks().spaces() {
        readings.extend_space(space.clone(), source.resolve(names).await.unwrap());
    }
    pinned
        .gone(&readings)
        .spaces()
        .flat_map(|(_, names)| names)
        .collect()
}

/// A pin that compares presence has no content to look for, so the files of the work
/// tree are never asked: the refusal met by the renames since its revision is still
/// told, and its note says Git's words.
#[tokio::test]
async fn only_a_pin_without_a_content_hash_still_tells_the_refusal() {
    if !git_runs().await {
        return;
    }
    let iso = approved_then_unreadable(Some("presence")).await;
    let gone = gone_at(&iso.root).await;
    assert_eq!(gone.len(), 1, "{gone:?}");
    let space = FileSpace::new(iso.root.clone());
    let said = SpaceSuggest::suggest(&space, &gone).await.unwrap();
    assert!(
        matches!(said.notice, StoreNotice::Refused(_)),
        "{:?}",
        said.notice
    );
    let notes = &said.answer[gone[0].name()].notes;
    assert!(
        notes.iter().any(|note| matches!(
            note,
            MoveNote::HistoryUnreadable { detail } if detail.as_str().starts_with("fatal: ")
        )),
        "{notes:?}"
    );
}

/// Where Git cannot read the repository, the space `file` answers as before and tells
/// the refusal beside each answer: a reading has its hash and no address, the listing
/// says Git's words, the search for moves walks the files and notes the history as
/// unreadable, and content is not read back.
#[tokio::test]
async fn the_file_space_tells_a_refusal_from_reading_listing_suggesting_and_reading_back() {
    if !git_runs().await {
        return;
    }
    let iso = approved_then_unreadable(None).await;
    let root = iso.root.clone();

    // The state of the project.
    let states = FileStates::new(root.clone());
    let names = BTreeSet::from([rel("src/b.rs")]);
    let StoreAnswer::Refused(refusal) = StateRead::addresses(&states, Side::After, &names)
        .await
        .unwrap()
    else {
        panic!("no address where Git cannot read the repository");
    };
    let words = refusal.said().as_str().to_owned();
    assert!(words.starts_with("fatal: "), "{words}");
    assert!(matches!(
        StateList::files(&states, Side::After, ByteBound::at_most(1 << 20))
            .await
            .unwrap(),
        TreeFiles::Refused(_)
    ));

    let space = FileSpace::new(root.clone());
    // Reading: the hash, and no address.
    let b = ArtifactName::new("src/b.rs").unwrap();
    let asks: SpaceAsks = [(b.clone(), BTreeSet::from([Comparison::Bytes]))]
        .into_iter()
        .collect();
    let read = SpaceAdapter::resolve(&space, Side::After, &asks, &Vouched::none())
        .await
        .unwrap();
    assert_eq!(read.notice, StoreNotice::Refused(refusal.clone()));
    assert_eq!(
        read.answer[&b].state(&Comparison::Bytes),
        ArtifactState::Present(Comparison::Bytes.fingerprint(CODE.as_bytes()))
    );
    assert_eq!(read.answer[&b].address(), None);

    // Listing: none, with Git's words.
    let selection = Selection::new(vec!["**".to_owned()], vec![]).unwrap();
    let listed = NameList::list(&space, Side::After, &selection, &Vouched::none())
        .await
        .unwrap();
    assert_eq!(listed.notice, StoreNotice::Refused(refusal.clone()));
    match &listed.answer {
        NameListing::CannotList(why) => {
            assert!(why.as_str().contains(&words), "{why}");
        }
        other => panic!("{other:?}"),
    }

    // Suggesting: the files walked, the history unreadable.
    let gone = gone_at(&root).await;
    assert_eq!(gone.len(), 1, "{gone:?}");
    let suggested = SpaceSuggest::suggest(&space, &gone).await.unwrap();
    assert_eq!(suggested.notice, StoreNotice::Refused(refusal.clone()));
    let one = &suggested.answer[gone[0].name()];
    assert!(
        one.candidates
            .iter()
            .any(|candidate| candidate.name().as_str() == "src/b.rs"),
        "{one:?}"
    );
    assert!(
        one.notes.iter().any(|note| matches!(
            note,
            MoveNote::HistoryUnreadable { detail } if detail.as_str() == words
        )),
        "{one:?}"
    );

    // Reading back: the store's refusal.
    assert!(matches!(
        SpaceReadBack::read_back(&space, &address(NO_SUCH_OBJECT))
            .await
            .unwrap(),
        StoreAnswer::Refused(_)
    ));
}

/// A Git that answers the question of the work tree with neither `true` nor `false`
/// is a repository Git did not answer for as it does: a refusal with what it answered
/// (the gate stops on it, a reader tells it), not an error that fails a reading run.
#[cfg(unix)]
#[tokio::test]
async fn an_answer_of_neither_true_nor_false_is_a_refusal_with_that_answer() {
    let iso = isolated_git().await;
    let program = stand_in(iso.tmp.path(), "echo maybe\nexit 0\n").await;
    let git = iso.git().with_program(program);
    match git.repository().await {
        Ok(Repository::Refused(refusal)) => match GitError::from(refusal) {
            GitError::Unusable { stderr } => {
                assert!(stderr.contains("answered \"maybe\""), "{stderr}");
            }
            other => panic!("{other:?}"),
        },
        other => panic!("{other:?}"),
    }
}
