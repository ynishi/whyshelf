//! Tests of what flows into `diff-tree --stdin` (`Fed::commits`) and of how its answer
//! is read (`changes_of`); the calls themselves are run against a repository in the
//! tests of the writers.

use std::collections::BTreeSet;

use super::*;

const A: &str = "1111111111111111111111111111111111111111";
const B: &str = "2222222222222222222222222222222222222222";

#[test]
fn the_commits_fed_to_diff_tree_flow_one_to_a_line() {
    let fed = Fed::commits(&[A.to_owned(), B.to_owned()]).unwrap();
    assert_eq!(fed.0, format!("{A}\n{B}\n").into_bytes());
}

#[test]
fn a_commit_that_is_no_object_name_is_not_fed() {
    assert!(matches!(
        Fed::commits(&["--all".to_owned()]),
        Err(GitError::BadName { .. })
    ));
}

const ZEROS: &str = "0000000000000000000000000000000000000000";

fn fed() -> Vec<String> {
    vec![A.to_owned(), B.to_owned()]
}

/// The paths asked, from the top of the work tree.
fn wanted(paths: &[&[u8]]) -> BTreeSet<Vec<u8>> {
    paths.iter().map(|path| path.to_vec()).collect()
}

/// The raw line and the path of an addition of `path`.
fn added(path: &[u8]) -> Vec<u8> {
    let mut raw = format!(":000000 100644 {ZEROS} {B} A\0").into_bytes();
    raw.extend_from_slice(path);
    raw.push(0);
    raw
}

#[test]
fn a_path_that_holds_a_header_forges_none_and_leaves_the_real_entry_whole() {
    // The path `d/\x01<B>` (under the directory a pathspec `d` matches), read as
    // Git writes it: its NUL ends the path, as a header's NUL would end an object name.
    let mut forged = b"d/\x01".to_vec();
    forged.extend_from_slice(B.as_bytes());
    let mut out = Vec::new();
    out.extend_from_slice(format!("\x01{A}\0ana@example.org\0").as_bytes());
    out.extend_from_slice(&added(b"f"));
    out.extend_from_slice(&added(&forged));
    out.extend_from_slice(&added(b"f2"));
    let read = changes_of(&out, &fed(), &wanted(&[b"f", b"f2"])).unwrap();
    assert_eq!(read.len(), 1, "{read:?}");
    assert_eq!(read[0].commit, A);
    assert_eq!(read[0].author, b"ana@example.org");
    let paths: Vec<&[u8]> = read[0]
        .changes
        .iter()
        .map(|change| change.path.as_slice())
        .collect();
    assert_eq!(paths, [b"f".as_slice(), b"f2".as_slice()]);
}

#[test]
fn a_header_in_the_middle_of_a_raw_record_is_no_answer() {
    // A raw line that is no raw line: what a forged header would leave.
    let mut out = format!("\x01{A}\0ana@example.org\0").into_bytes();
    out.extend_from_slice(b"d/\x01");
    out.extend_from_slice(format!("{B}\0evil@example.org\0").as_bytes());
    assert!(matches!(
        changes_of(&out, &fed(), &wanted(&[b"d"])),
        Err(GitError::Unreadable { .. })
    ));
}

#[test]
fn a_commit_that_comes_twice_or_was_not_fed_is_no_answer() {
    let mut twice = format!("\x01{A}\0ana@example.org\0").into_bytes();
    twice.extend_from_slice(&added(b"f"));
    twice.extend_from_slice(format!("\0\x01{A}\0agent@example.org\0").as_bytes());
    twice.extend_from_slice(&added(b"f"));
    assert!(matches!(
        changes_of(&twice, &fed(), &wanted(&[b"f"])),
        Err(GitError::Unreadable { .. })
    ));
    let other = format!("\x01{}\0ana@example.org\0", "3".repeat(40)).into_bytes();
    assert!(matches!(
        changes_of(&other, &fed(), &wanted(&[b"f"])),
        Err(GitError::Unreadable { .. })
    ));
}

#[test]
fn only_the_paths_asked_exactly_are_kept() {
    let mut out = format!("\x01{A}\0ana@example.org\0").into_bytes();
    out.extend_from_slice(&added(b"f"));
    out.extend_from_slice(&added(b"f/inside"));
    out.extend_from_slice(&added(b"g"));
    let read = changes_of(&out, &fed(), &wanted(&[b"f"])).unwrap();
    assert_eq!(read[0].changes.len(), 1);
    assert_eq!(read[0].changes[0].path, b"f");
}

#[test]
fn a_nul_not_followed_by_a_header_and_a_header_without_its_nul_are_no_answer() {
    let head = format!("\x01{A}\0ana@example.org\0");
    // A stray NUL after the last path, and one in the middle of the records.
    let mut stray_end = head.clone().into_bytes();
    stray_end.extend_from_slice(&added(b"f"));
    stray_end.push(0);
    let mut stray_mid = head.clone().into_bytes();
    stray_mid.extend_from_slice(&added(b"f"));
    stray_mid.extend_from_slice(b"\0x");
    stray_mid.extend_from_slice(&added(b"f"));
    // A second header with no NUL before it.
    let mut bare = head.into_bytes();
    bare.extend_from_slice(&added(b"f"));
    bare.extend_from_slice(format!("\x01{B}\0ana@example.org\0").as_bytes());
    bare.extend_from_slice(&added(b"f"));
    for out in [stray_end, stray_mid, bare] {
        assert!(matches!(
            changes_of(&out, &fed(), &wanted(&[b"f"])),
            Err(GitError::Unreadable { .. })
        ));
    }
}

#[test]
fn the_answer_of_diff_tree_is_read_commit_by_commit() {
    let mut out = Vec::new();
    out.extend_from_slice(format!("\x01{A}\0agent@example.org\0").as_bytes());
    out.extend_from_slice(
        format!(
            ":000000 100644 {} {B} A\0.whyshelf/ledger/x.json\0",
            "0".repeat(40)
        )
        .as_bytes(),
    );
    out.extend_from_slice(format!("\0\x01{B}\0Ana@Example.org\0\n").as_bytes());
    out.extend_from_slice(
        format!(
            ":100644 000000 {B} {} D\0.whyshelf/ledger/x.json\0",
            "0".repeat(40)
        )
        .as_bytes(),
    );
    let read = changes_of(&out, &fed(), &wanted(&[b".whyshelf/ledger/x.json"])).unwrap();
    assert_eq!(read.len(), 2);
    assert_eq!(read[0].commit, A);
    assert_eq!(read[0].author, b"agent@example.org");
    assert_eq!(
        read[0].changes,
        [PathChange {
            path: b".whyshelf/ledger/x.json".to_vec(),
            status: ChangeStatus::Added,
            dst: B.to_owned(),
            dst_mode: "100644".to_owned(),
        }]
    );
    assert_eq!(read[1].author, b"Ana@Example.org");
    assert_eq!(read[1].changes[0].status, ChangeStatus::Deleted);
    assert_eq!(read[1].changes[0].dst_mode, "000000");
}
