//! What the hash a pin was made with comes to beside the hash an earlier version of its
//! space's interpretation makes of the content now: one case for each answer of
//! [`super::earlier_check`].

use super::super::artifact::{ArtifactHash, ArtifactSeen, Untold};
use super::{EarlierCheck, earlier_check};

fn h(text: &str) -> ArtifactHash {
    ArtifactHash::of_content(text.as_bytes())
}

/// A join that joins `a` to `b` alone, with the word `joined`.
fn joining(
    a: ArtifactHash,
    b: ArtifactHash,
) -> impl FnOnce(&ArtifactHash, &ArtifactHash) -> Option<&'static str> {
    move |then, now| (*then == a && *now == b).then_some("joined")
}

#[test]
fn the_same_hash_under_the_earlier_version_is_the_same_and_no_join_is_asked() {
    let check = earlier_check(h("a"), Ok(ArtifactSeen::Present(h("a"))), |_, _| {
        panic!("no join is asked of two hashes that are the same")
    });
    assert_eq!(check, EarlierCheck::<&str>::Same);
}

#[test]
fn another_hash_is_kept_in_its_meaning_when_joined_and_differs_when_not() {
    assert_eq!(
        earlier_check(
            h("a"),
            Ok(ArtifactSeen::Present(h("b"))),
            joining(h("a"), h("b"))
        ),
        EarlierCheck::KeptMeaning("joined")
    );
    assert_eq!(
        earlier_check(
            h("a"),
            Ok(ArtifactSeen::Present(h("c"))),
            joining(h("a"), h("b"))
        ),
        EarlierCheck::Differs
    );
}

#[test]
fn nothing_there_is_absent_and_what_cannot_be_told_is_not_told() {
    assert_eq!(
        earlier_check(h("a"), Ok(ArtifactSeen::Absent), joining(h("a"), h("b"))),
        EarlierCheck::Absent
    );
    let why = Untold::NoAnswer;
    assert_eq!(
        earlier_check(h("a"), Err(&why), joining(h("a"), h("b"))),
        EarlierCheck::Untold(Untold::NoAnswer)
    );
}
