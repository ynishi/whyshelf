//! Tests of the map of who commits under which name: each problem
//! [`CommitRule::from_decl`] tells and its sentence, what an author may write
//! ([`CommitRule::admits`]) and whether it may change the map
//! ([`CommitRule::keeps`]), and the map file at an end ([`CommitsFile::state`],
//! [`CommitsFile::changed`]).

use crate::domain::hash::{ContentHash, HashKind};
use crate::domain::nonempty::NonBlank;
use crate::domain::shelf::stored::StoredName;

use super::*;

fn identity(id: &str, emails: &[&str], names: &[&str]) -> IdentityDecl {
    IdentityDecl {
        id: id.to_owned(),
        emails: emails.iter().map(|e| (*e).to_owned()).collect(),
        names: names.iter().map(|n| (*n).to_owned()).collect(),
        ran_for: None,
    }
}

fn ran_for(names: &[&str], kinds: &[&str]) -> Option<RanForDecl> {
    Some(RanForDecl {
        names: names.iter().map(|n| (*n).to_owned()).collect(),
        kinds: kinds.iter().map(|k| (*k).to_owned()).collect(),
    })
}

/// The map of the examples: ana keeps it and writes as ana; the agent writes as coder,
/// and may write records of the kind `kinds` for ana.
fn example_with(kinds: &[&str]) -> CommitsDecl {
    let mut agent = identity("agent", &["agent@example.org"], &["coder"]);
    agent.ran_for = ran_for(&["ana"], kinds);
    CommitsDecl {
        keepers: vec!["ana".to_owned()],
        identities: vec![identity("ana", &["ana@example.org"], &["ana"]), agent],
    }
}

fn example() -> CommitRule {
    CommitRule::from_decl(example_with(&["same"])).unwrap()
}

fn problems(decl: CommitsDecl) -> Vec<CommitsProblem> {
    CommitRule::from_decl(decl).unwrap_err().into_vec()
}

fn email(text: &str) -> CommitAuthor {
    CommitAuthor::Email(AuthorEmail::new(text).unwrap())
}

fn actor(name: &str) -> Actor {
    Actor::new(name).unwrap()
}

fn as_itself(name: &str) -> Attribution {
    Attribution::one(actor(name))
}

fn ran(actor_name: &str, ran_by: &str) -> Attribution {
    Attribution::ran_for(actor(actor_name), actor(ran_by)).unwrap()
}

fn names(list: &[&str]) -> NonEmptySet<Actor> {
    NonEmptySet::from_set(list.iter().map(|n| actor(n)).collect()).unwrap()
}

fn named(name: &str) -> StoredContent {
    StoredContent::Named(StoredName::from_validated(name.to_owned()))
}

fn rule_at(name: &str) -> CommitsFile {
    CommitsFile::Rule {
        rule: example(),
        stored: named(name),
    }
}

fn unusable_at(name: &str) -> CommitsFile {
    CommitsFile::Unusable {
        stored: named(name),
        why: CommitsUnusable::NotRead(CommitsUnread::NotText),
    }
}

#[test]
fn the_example_is_sound() {
    assert!(CommitRule::from_decl(example_with(&["same", "moved"])).is_ok());
}

#[test]
fn a_map_with_no_identity_and_no_keeper_tells_both() {
    assert_eq!(
        problems(CommitsDecl::default()),
        [CommitsProblem::NoIdentity, CommitsProblem::NoKeepers]
    );
}

#[test]
fn a_keeper_that_is_the_id_of_no_identity_is_told() {
    let mut decl = example_with(&["same"]);
    decl.keepers.push("bo".to_owned());
    assert_eq!(
        problems(decl),
        [CommitsProblem::KeeperUnknown {
            id: "bo".to_owned()
        }]
    );
}

#[test]
fn two_identities_with_one_id_are_told_once() {
    let mut decl = example_with(&["same"]);
    decl.identities
        .push(identity("ana", &["ana@example.net"], &["ana"]));
    assert_eq!(
        problems(decl),
        [CommitsProblem::IdTwice {
            id: "ana".to_owned()
        }]
    );
}

#[test]
fn a_blank_id_or_one_of_two_lines_is_told() {
    for id in ["", "  ", "a\nb"] {
        let decl = CommitsDecl {
            keepers: vec!["ana".to_owned()],
            identities: vec![
                identity("ana", &["ana@example.org"], &["ana"]),
                identity(id, &["x@example.org"], &["x"]),
            ],
        };
        assert_eq!(problems(decl), [CommitsProblem::IdBlank], "{id:?}");
    }
}

#[test]
fn a_blank_email_or_one_with_a_control_character_is_told() {
    for text in ["", " ", "a\tb@example.org"] {
        let decl = CommitsDecl {
            keepers: vec!["ana".to_owned()],
            identities: vec![identity("ana", &[text], &["ana"])],
        };
        assert_eq!(
            problems(decl),
            [CommitsProblem::EmailBlank {
                identity: "ana".to_owned()
            }],
            "{text:?}"
        );
    }
}

#[test]
fn one_email_in_two_identities_is_told_whatever_its_ascii_case() {
    let mut decl = example_with(&["same"]);
    decl.identities[1].emails.push("Ana@Example.org".to_owned());
    assert_eq!(
        problems(decl),
        [CommitsProblem::EmailTwice {
            email: "Ana@Example.org".to_owned()
        }]
    );
}

#[test]
fn an_identity_with_no_email_or_no_name_is_told() {
    let decl = CommitsDecl {
        keepers: vec!["ana".to_owned()],
        identities: vec![identity("ana", &[], &[])],
    };
    assert_eq!(
        problems(decl),
        [
            CommitsProblem::NoEmails {
                identity: "ana".to_owned()
            },
            CommitsProblem::NoNames {
                identity: "ana".to_owned()
            },
        ]
    );
}

#[test]
fn a_name_that_is_no_actor_is_told() {
    let decl = CommitsDecl {
        keepers: vec!["ana".to_owned()],
        identities: vec![identity("ana", &["ana@example.org"], &["ana", "a\nb"])],
    };
    assert_eq!(
        problems(decl),
        [CommitsProblem::NameInvalid {
            identity: "ana".to_owned(),
            name: "a\nb".to_owned()
        }]
    );
}

#[test]
fn a_ran_for_with_no_names_or_no_kinds_is_told() {
    let mut decl = example_with(&["same"]);
    decl.identities[1].ran_for = ran_for(&[], &[]);
    assert_eq!(
        problems(decl),
        [
            CommitsProblem::RanForEmpty {
                identity: "agent".to_owned(),
                missing: RanForPart::Names
            },
            CommitsProblem::RanForEmpty {
                identity: "agent".to_owned(),
                missing: RanForPart::Kinds
            },
        ]
    );
}

#[test]
fn a_kind_of_ran_for_is_one_of_the_words_of_every_kind_as_written() {
    // The words are read with their case.
    for word in ["approval", "Same"] {
        assert_eq!(
            problems(example_with(&[word])),
            [CommitsProblem::RanForUnknownKind {
                identity: "agent".to_owned(),
                word: word.to_owned()
            }],
            "{word}"
        );
    }
    for kind in DecideKind::ALL {
        assert!(
            CommitRule::from_decl(example_with(&[kind.word()])).is_ok(),
            "{}",
            kind.word()
        );
    }
}

#[test]
fn a_name_of_ran_for_that_is_no_actor_is_told() {
    let mut decl = example_with(&["same"]);
    decl.identities[1].ran_for = ran_for(&[" "], &["same"]);
    assert_eq!(
        problems(decl),
        [CommitsProblem::RanForNameInvalid {
            identity: "agent".to_owned(),
            name: " ".to_owned()
        }]
    );
}

#[test]
fn each_problem_says_its_sentence() {
    let id = || "agent".to_owned();
    let told: Vec<(CommitsProblem, &str)> = vec![
        (
            CommitsProblem::NoIdentity,
            ".whyshelf/commits.toml declares no [[identity]]: declare at least one",
        ),
        (
            CommitsProblem::NoKeepers,
            ".whyshelf/commits.toml names no keeper: keepers names at least one identity by its id",
        ),
        (
            CommitsProblem::KeeperUnknown {
                id: "bo".to_owned(),
            },
            "the keeper \"bo\" is the id of no identity",
        ),
        (
            CommitsProblem::IdTwice { id: id() },
            "two identities have the id \"agent\"",
        ),
        (
            CommitsProblem::IdBlank,
            "an identity has a blank id, or one of more than one line",
        ),
        (
            CommitsProblem::EmailBlank { identity: id() },
            "the identity \"agent\" has a blank email, or one that holds a control character",
        ),
        (
            CommitsProblem::EmailTwice {
                email: "a@example.org".to_owned(),
            },
            "the email \"a@example.org\" is in two identities (emails are compared without regard to ASCII case)",
        ),
        (
            CommitsProblem::NoEmails { identity: id() },
            "the identity \"agent\" has no email",
        ),
        (
            CommitsProblem::NoNames { identity: id() },
            "the identity \"agent\" has no name in names",
        ),
        (
            CommitsProblem::NameInvalid {
                identity: id(),
                name: "x".to_owned(),
            },
            "the identity \"agent\" names \"x\" in names, which is no actor's name",
        ),
        (
            CommitsProblem::RanForEmpty {
                identity: id(),
                missing: RanForPart::Names,
            },
            "ran_for of the identity \"agent\" has no names",
        ),
        (
            CommitsProblem::RanForEmpty {
                identity: id(),
                missing: RanForPart::Kinds,
            },
            "ran_for of the identity \"agent\" has no kinds",
        ),
        (
            CommitsProblem::RanForUnknownKind {
                identity: id(),
                word: "approval".to_owned(),
            },
            "ran_for of the identity \"agent\" names the kind \"approval\", which is none of approve, deny, deprecate, retire, revoke, same, exempt, moved, reinterpret, amend",
        ),
        (
            CommitsProblem::RanForNameInvalid {
                identity: id(),
                name: "x".to_owned(),
            },
            "ran_for of the identity \"agent\" names \"x\", which is no actor's name",
        ),
    ];
    for (problem, sentence) in told {
        assert_eq!(problem.to_string(), sentence);
    }
}

#[test]
fn each_reason_a_map_was_not_read_and_each_thing_that_is_no_file_says_its_sentence() {
    assert_eq!(
        CommitsUnread::NotText.to_string(),
        ".whyshelf/commits.toml is not UTF-8 text"
    );
    assert_eq!(
        CommitsUnread::NotTheForm {
            detail: "unknown field `keeper`".to_owned()
        }
        .to_string(),
        ".whyshelf/commits.toml is not in the form of the map: unknown field `keeper`"
    );
    assert_eq!(
        CommitsUnread::TooLarge { most: 1_048_576 }.to_string(),
        ".whyshelf/commits.toml is longer than 1048576 bytes"
    );
    assert_eq!(
        NotAFile::Dir.to_string(),
        ".whyshelf/commits.toml is a directory, not a file"
    );
    assert_eq!(
        NotAFile::Untold(Untold::Said(NonBlank::new("a socket").unwrap())).to_string(),
        "what is at .whyshelf/commits.toml cannot be read as a file: a socket"
    );
    assert!(
        MAP_THROUGH_LINK
            .starts_with(".whyshelf/commits.toml, or a directory above it, is a symbolic link")
    );
    assert!(LEDGER_THROUGH_LINK.starts_with("the ledger .whyshelf/ledger, or a directory above it, is a symbolic link while .whyshelf/commits.toml is there"));
}

#[test]
fn an_author_writes_its_own_names_as_itself_whatever_the_ascii_case_of_its_email() {
    let rule = example();
    let approve = DecideKind::Approve;
    assert_eq!(
        rule.admits(&email("ana@example.org"), &as_itself("ana"), approve),
        CommitPermission::AsItself
    );
    assert_eq!(
        rule.admits(&email("ANA@Example.ORG"), &as_itself("ana"), approve),
        CommitPermission::AsItself
    );
}

#[test]
fn an_author_the_map_does_not_know_or_none_is_refused() {
    let rule = example();
    assert_eq!(
        rule.admits(
            &email("bo@example.org"),
            &as_itself("bo"),
            DecideKind::Approve
        ),
        CommitPermission::Refused(CommitRefusal::UnknownAuthor)
    );
    assert_eq!(
        rule.admits(
            &CommitAuthor::Unnamed,
            &as_itself("ana"),
            DecideKind::Approve
        ),
        CommitPermission::Refused(CommitRefusal::NoAuthor)
    );
}

#[test]
fn an_author_that_writes_another_name_with_no_ran_by_is_refused() {
    assert_eq!(
        example().admits(
            &email("agent@example.org"),
            &as_itself("ana"),
            DecideKind::Approve
        ),
        CommitPermission::Refused(CommitRefusal::NotItsName {
            names: names(&["coder"])
        })
    );
}

#[test]
fn an_author_that_runs_a_kind_its_ran_for_lets_it_for_an_actor_it_names_writes_for_it() {
    let agent = email("agent@example.org");
    assert_eq!(
        example().admits(&agent, &ran("ana", "coder"), DecideKind::Same),
        CommitPermission::RanFor
    );
    // The example's ran_for has no approve.
    assert_eq!(
        example().admits(&agent, &ran("ana", "coder"), DecideKind::Approve),
        CommitPermission::Refused(CommitRefusal::KindNotRunFor {
            kinds: NonEmptySet::new(DecideKind::Same, [])
        })
    );
    // A map whose ran_for holds approve admits it.
    let wider = CommitRule::from_decl(example_with(&["same", "approve"])).unwrap();
    assert_eq!(
        wider.admits(&agent, &ran("ana", "coder"), DecideKind::Approve),
        CommitPermission::RanFor
    );
}

#[test]
fn an_actor_its_ran_for_does_not_name_is_refused() {
    let mut decl = example_with(&["same"]);
    decl.identities
        .push(identity("bo", &["bo@example.org"], &["bo"]));
    let rule = CommitRule::from_decl(decl).unwrap();
    assert_eq!(
        rule.admits(
            &email("agent@example.org"),
            &ran("bo", "coder"),
            DecideKind::Same
        ),
        CommitPermission::Refused(CommitRefusal::ActorNotRunFor {
            names: names(&["ana"])
        })
    );
}

#[test]
fn an_identity_with_no_ran_for_runs_for_no_one() {
    let mut decl = example_with(&["same"]);
    decl.identities[1].ran_for = None;
    let rule = CommitRule::from_decl(decl).unwrap();
    assert_eq!(
        rule.admits(
            &email("agent@example.org"),
            &ran("ana", "coder"),
            DecideKind::Same
        ),
        CommitPermission::Refused(CommitRefusal::NoRanFor)
    );
}

#[test]
fn a_ran_by_that_is_not_the_authors_name_is_refused() {
    assert_eq!(
        example().admits(
            &email("agent@example.org"),
            &ran("ana", "someone"),
            DecideKind::Same
        ),
        CommitPermission::Refused(CommitRefusal::RanByNotItsName {
            names: names(&["coder"])
        })
    );
}

#[test]
fn only_a_keeper_may_change_the_map() {
    let rule = example();
    assert_eq!(
        rule.keeps(&email("ana@example.org")),
        KeepPermission::Keeper
    );
    assert_eq!(
        rule.keeps(&email("agent@example.org")),
        KeepPermission::Refused(KeepRefusal::NotAKeeper {
            keepers: NonEmptySet::new(IdentityId(OneLine::new("ana").unwrap()), [])
        })
    );
    assert_eq!(
        rule.keeps(&CommitAuthor::Unnamed),
        KeepPermission::Refused(KeepRefusal::NoAuthor)
    );
    assert_eq!(
        rule.keeps(&email("bo@example.org")),
        KeepPermission::Refused(KeepRefusal::UnknownAuthor)
    );
}

#[test]
fn the_state_of_each_map_file() {
    let rule = example();
    assert_eq!(CommitsFile::Absent.state(), MapState::Absent);
    assert_eq!(rule_at("a1").state(), MapState::Rule(&rule));
    assert_eq!(
        unusable_at("a1").state(),
        MapState::Unusable(BaseUnusable::Unusable(CommitsUnusable::NotRead(
            CommitsUnread::NotText
        )))
    );
    assert_eq!(
        CommitsFile::NotAFile(NotAFile::Dir).state(),
        MapState::Unusable(BaseUnusable::NotAFile(NotAFile::Dir))
    );
    assert_eq!(
        CommitsFile::ThroughLink.state(),
        MapState::Unusable(BaseUnusable::ThroughLink)
    );
}

#[test]
fn a_map_file_changed_unless_absent_at_both_or_the_same_content_at_both() {
    let changed = CommitsFile::changed;
    // Not changed.
    assert!(!changed(&CommitsFile::Absent, &CommitsFile::Absent));
    assert!(!changed(&rule_at("a1"), &rule_at("a1")));
    assert!(!changed(&rule_at("a1"), &unusable_at("a1")));
    assert!(!changed(&unusable_at("a1"), &rule_at("a1")));
    // Changed.
    assert!(changed(&rule_at("a1"), &rule_at("b2")));
    assert!(changed(&CommitsFile::Absent, &rule_at("a1")));
    assert!(changed(&rule_at("a1"), &CommitsFile::Absent));
    assert!(changed(
        &CommitsFile::NotAFile(NotAFile::Dir),
        &rule_at("a1")
    ));
    assert!(changed(
        &rule_at("a1"),
        &CommitsFile::NotAFile(NotAFile::Dir)
    ));
    assert!(changed(&CommitsFile::ThroughLink, &rule_at("a1")));
    assert!(changed(&rule_at("a1"), &CommitsFile::ThroughLink));
    assert!(changed(
        &CommitsFile::ThroughLink,
        &CommitsFile::ThroughLink
    ));
    // A name and a digest are never the same.
    let hashed = CommitsFile::Rule {
        rule: example(),
        stored: StoredContent::Hashed(ContentHash::of_bytes(HashKind::ShelfFileBytes, b"a1")),
    };
    assert!(changed(&hashed, &rule_at("a1")));
}
