//! The decisions of [`super`] on values: the act, the rows, the stamp, the base and what
//! moved since it; the readers of the directory on a repository of their own; and the
//! tests of the repository's own directory: its stamp,
//! [`the_release_is_recorded`], and its base,
//! [`the_record_moves_only_in_a_release_pull_request`].

use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

use super::{
    Act, ActRefused, Digest, Event, MoveRefusal, NotOfShape, Outcome, OwnerName, Record, Refusal,
    Release, ReleaseRefusal, Revision, Row, Shelf, ShelfRefusal, act_of, base_of, event_at, git,
    hold_base, hold_orphans, hold_release, holder_of, moves_of, orphans_of, records_of,
    release_labels_of, release_of, render_stamp, revision_entries, rows_of, run_of, shelf_of,
    stamp_of, tree_entries, unrun_of,
};
use super::{base_variable, held_to};

/// The stamp of the repository is the package version, and is written by the recording
/// run alone, after every owner's rows (`just record-shipped`).
#[test]
fn the_release_is_recorded() {
    hold_release();
}

/// The repository's directory of records is its base's, in a run that compares: the
/// stamp, the record and so the version move only in a release pull request.
#[test]
fn the_record_moves_only_in_a_release_pull_request() {
    hold_base();
}

const OPENED: &str = include_str!("events/pull_request_opened.json");
const OPENED_RELEASE: &str = include_str!("events/pull_request_opened_release.json");
const SYNCHRONIZE: &str = include_str!("events/pull_request_synchronize.json");
const SYNCHRONIZE_RELEASE: &str = include_str!("events/pull_request_synchronize_release.json");
const PUSH: &str = include_str!("events/push.json");
const DISPATCH: &str = include_str!("events/workflow_dispatch.json");
const DISPATCH_BRANCH: &str = include_str!("events/workflow_dispatch_branch.json");
const DISPATCH_TAG: &str = include_str!("events/workflow_dispatch_tag.json");
const PUSH_BRANCH: &str = include_str!("events/push_branch.json");
const REF_NO_DEFAULT_BRANCH: &str = include_str!("events/ref_no_default_branch.json");

/// Full object names, of SHA-1 and of SHA-256.
const SHA1: &str = "0123456789abcdef0123456789abcdef01234567";
const SHA256: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

/// Values of the variable of the base that are no full object name.
const JUNK: [&str; 4] = [
    "origin/main",
    "-x",
    "0123456789ABCDEF0123456789ABCDEF01234567",
    "0123456789abcdef0123456789abcdef0123456",
];

fn labels() -> Vec<String> {
    vec!["release".to_owned()]
}

fn event(text: &str) -> Event {
    Event::read(text).unwrap()
}

fn release(text: &str) -> Release {
    text.parse().unwrap()
}

fn v(n: u32) -> NonZeroU32 {
    NonZeroU32::new(n).unwrap()
}

fn digest(c: char) -> Digest {
    Digest::from_hex(&c.to_string().repeat(64)).unwrap()
}

fn row(version: u32, fixture: &str, c: char) -> Row {
    Row::new(v(version), fixture, digest(c)).unwrap()
}

fn record(rows: &[Row]) -> Record {
    Record {
        held_by: "src/a.rs".to_owned(),
        rows: rows.to_vec(),
    }
}

const ACTS: [Act; 3] = [Act::Compare, Act::Complete, Act::Record];

/// A package version newer than the stamp, where recording is legal.
fn ahead() -> (Release, Release) {
    (release("0.7.0"), release("0.6.0"))
}

#[test]
fn no_variable_and_no_event_is_compare() {
    assert_eq!(act_of(None, None, &labels()), Ok(Act::Compare));
}

#[test]
fn a_push_or_a_manual_start_is_compare() {
    // A payload with no pull request is no payload that cannot be read.
    for payload in [PUSH, DISPATCH, "{}", "{\"pull_request\": null}"] {
        assert_eq!(
            act_of(None, Some(&event(payload)), &labels()),
            Ok(Act::Compare)
        );
    }
}

#[test]
fn a_pull_request_with_the_release_label_is_complete() {
    for payload in [OPENED_RELEASE, SYNCHRONIZE_RELEASE] {
        assert_eq!(
            act_of(None, Some(&event(payload)), &labels()),
            Ok(Act::Complete)
        );
    }
}

#[test]
fn a_pull_request_without_it_is_compare() {
    // The second carries a label, not the release's.
    for payload in [OPENED, SYNCHRONIZE] {
        assert_eq!(
            act_of(None, Some(&event(payload)), &labels()),
            Ok(Act::Compare)
        );
    }
}

#[test]
fn the_labels_of_the_repositorys_release_configuration_tell_its_release_pull_request() {
    let text = crate::read(&crate::workspace().join("release-plz.toml"));
    let labels = release_labels_of(&text).unwrap();
    assert_eq!(
        act_of(None, Some(&event(SYNCHRONIZE_RELEASE)), &labels),
        Ok(Act::Complete)
    );
    assert_eq!(
        act_of(None, Some(&event(SYNCHRONIZE)), &labels),
        Ok(Act::Compare)
    );
}

#[test]
fn the_variable_asks_record_or_complete() {
    // The variable decides whatever the event.
    for payload in [None, Some(event(PUSH)), Some(event(OPENED_RELEASE))] {
        assert_eq!(
            act_of(Some("record"), payload.as_ref(), &labels()),
            Ok(Act::Record)
        );
        assert_eq!(
            act_of(Some("complete"), payload.as_ref(), &labels()),
            Ok(Act::Complete)
        );
    }
}

#[test]
fn an_unknown_variable_value_is_refused() {
    for value in ["", "1", "Record", "compare"] {
        assert_eq!(
            act_of(Some(value), None, &labels()),
            Err(ActRefused::UnknownValue(value.to_owned()))
        );
    }
}

#[test]
fn an_event_file_that_cannot_be_read_is_refused() {
    let missing = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/shipped/events/no-such.json");
    assert!(matches!(
        event_at(&missing),
        Err(ActRefused::Unreadable { .. })
    ));
    for text in [
        "",
        "not json",
        "1",
        "{\"pull_request\": {\"labels\": [{}]}}",
    ] {
        assert!(
            matches!(Event::read(text), Err(ActRefused::Unreadable { .. })),
            "{text:?}"
        );
    }
    let present = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/shipped/events/push.json");
    assert!(event_at(&present).is_ok());
}

#[test]
fn no_pr_labels_in_the_release_configuration_is_refused() {
    for text in ["", "[workspace]\n", "[workspace]\npr_labels = []\n"] {
        assert_eq!(
            release_labels_of(text),
            Err(ActRefused::NoReleaseLabels),
            "{text:?}"
        );
    }
    assert!(matches!(
        release_labels_of("[workspace\n"),
        Err(ActRefused::Unreadable { .. })
    ));
    assert_eq!(act_of(None, None, &[]), Err(ActRefused::NoReleaseLabels));
}

#[test]
fn a_recorded_row_whose_expectation_changed_is_refused() {
    let (package, stamp) = ahead();
    for act in ACTS {
        let held = record(&[row(1, "a", 'a')]);
        let now = [row(1, "a", 'b')];
        assert_eq!(
            rows_of(act, package, stamp, Some(held), &now),
            Err(vec![Refusal::Edited {
                version: v(1),
                fixture: "a".to_owned(),
                was: digest('a'),
                now: digest('b'),
            }]),
            "{act:?}"
        );
    }
}

#[test]
fn a_recorded_row_taken_out_is_refused() {
    let (package, stamp) = ahead();
    for act in ACTS {
        let held = record(&[row(1, "a", 'a'), row(1, "b", 'b')]);
        let now = [row(1, "a", 'a')];
        assert_eq!(
            rows_of(act, package, stamp, Some(held), &now),
            Err(vec![Refusal::Deleted {
                version: v(1),
                fixture: "b".to_owned(),
            }]),
            "{act:?}"
        );
    }
}

#[test]
fn an_owner_with_no_file_is_refused() {
    let (package, stamp) = ahead();
    for act in ACTS {
        assert_eq!(
            rows_of(act, package, stamp, None, &[row(1, "a", 'a')]),
            Err(vec![Refusal::NoRecord]),
            "{act:?}"
        );
    }
}

#[test]
fn a_file_that_is_no_record_is_refused() {
    let hex = "a".repeat(64);
    let by = "held_by = \"src/a.rs\"\n";
    for text in [
        format!("{by}row = 1\n"),
        format!("{by}[[row]]\nversion = 1\nfixture = \"a\"\n"),
        format!("{by}[[row]]\nversion = 0\nfixture = \"a\"\nexpects = \"{hex}\"\n"),
        format!("{by}[[row]]\nversion = 1\nfixture = \"\"\nexpects = \"{hex}\"\n"),
        format!("{by}[[row]]\nversion = 1\nfixture = \"a\"\nexpects = \"sha256:ab\"\n"),
        format!("{by}[[row]]\nversion = 1\nfixture = \"a\"\nexpects = \"{hex}\"\nmore = 1\n"),
        format!(
            "{by}[[row]]\nversion = 1\nfixture = \"a\"\nexpects = \"{hex}\"\n[[row]]\nversion = 1\nfixture = \"a\"\nexpects = \"{hex}\"\n"
        ),
        "release = \"0.6.0\"\n".to_owned(),
        // A record names the source file of its test.
        "# no row\n".to_owned(),
        format!("[[row]]\nversion = 1\nfixture = \"a\"\nexpects = \"{hex}\"\n"),
        "held_by = \"\"\n".to_owned(),
        "held_by = \"/src/a.rs\"\n".to_owned(),
        "held_by = \"../a.rs\"\n".to_owned(),
        "held_by = \"src//a.rs\"\n".to_owned(),
        "held_by = \"src\\\\a.rs\"\n".to_owned(),
    ] {
        assert!(
            matches!(Record::parse(&text), Err(Refusal::Unreadable(_))),
            "{text}"
        );
    }
}

#[test]
fn a_record_is_held_only_from_the_file_it_names() {
    let held = Record::parse("held_by = \"src/a.rs\"\n").unwrap();
    assert_eq!(held.held_by(), "src/a.rs");
    assert_eq!(holder_of(&held, "src/a.rs"), Ok(()));
    assert_eq!(
        holder_of(&held, "src/b.rs"),
        Err(Refusal::HeldElsewhere {
            held_by: "src/a.rs".to_owned(),
            caller: "src/b.rs".to_owned(),
        })
    );
}

#[test]
fn a_record_whose_test_is_gone_is_refused() {
    let records = |pairs: &[(&str, &str)]| -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(owner, file)| ((*owner).to_owned(), (*file).to_owned()))
            .collect()
    };
    let calls = |file: &str| match file {
        "one.rs" => Some(1),
        "two.rs" => Some(2),
        "none.rs" => Some(0),
        _ => None,
    };
    // Each file holds as many records as it calls.
    let held = records(&[("a", "one.rs"), ("b", "two.rs"), ("c", "two.rs")]);
    assert!(orphans_of(&held, calls).is_empty());
    // A test deleted from its file, a file gone, and an owner renamed so that two
    // records name a file of one call.
    assert_eq!(
        orphans_of(&records(&[("a", "none.rs"), ("b", "gone.rs")]), calls),
        ["a", "b"]
    );
    assert_eq!(
        orphans_of(&records(&[("new", "one.rs"), ("old", "one.rs")]), calls),
        ["new", "old"]
    );
}

#[test]
fn every_record_is_held_by_an_owners_test() {
    hold_orphans();
}

#[test]
fn a_recording_run_that_missed_an_owner_writes_no_stamp() {
    let owners = ["a".to_owned(), "b".to_owned()];
    assert!(unrun_of(&owners, &owners).is_empty());
    assert_eq!(unrun_of(&owners, &["a".to_owned()]), ["b"]);
    // A filter that matched no test.
    assert_eq!(unrun_of(&owners, &[]), owners);
}

#[test]
fn a_recording_act_needs_the_name_of_its_run() {
    // `hold_shipped` asks this before it writes a record, so a recording act outside
    // `just record-shipped` writes nothing.
    for value in [None, Some(""), Some("a/b"), Some("../x"), Some("a b")] {
        assert!(run_of(Act::Record, value).is_err(), "{value:?}");
    }
    assert_eq!(
        run_of(Act::Record, Some("1797409730988-42")),
        Ok(Some("1797409730988-42".to_owned()))
    );
    for act in [Act::Compare, Act::Complete] {
        assert_eq!(run_of(act, None), Ok(None));
        assert_eq!(run_of(act, Some("a/b")), Ok(None));
    }
}

#[test]
fn a_row_is_made_of_a_tables_hex() {
    let hex = "ab".repeat(32);
    assert_eq!(
        Row::of_hex(2, "a", &hex),
        Row::new(v(2), "a", Digest::from_hex(&hex).unwrap())
    );
    assert!(Row::of_hex(0, "a", &hex).is_err());
    assert!(Row::of_hex(1, "", &hex).is_err());
    assert!(Row::of_hex(1, "a", &format!("sha256:{hex}")).is_err());
}

#[test]
fn an_empty_record_leaves_rows_of_version_1_free() {
    let (package, stamp) = ahead();
    let empty = Record::parse("# no row\nheld_by = \"src/a.rs\"\n").unwrap();
    assert_eq!(empty, record(&[]));
    assert_eq!(
        rows_of(
            Act::Compare,
            package,
            stamp,
            Some(empty),
            &[row(1, "a", 'a')]
        ),
        Ok(Outcome::Held)
    );
}

#[test]
fn rows_of_a_new_version_pass() {
    let (package, stamp) = ahead();
    let held = record(&[row(1, "a", 'a')]);
    let now = [row(1, "a", 'a'), row(2, "a", 'b')];
    assert_eq!(
        rows_of(Act::Compare, package, stamp, Some(held), &now),
        Ok(Outcome::Held)
    );
}

#[test]
fn a_new_fixture_in_a_recorded_version_passes() {
    let (package, stamp) = ahead();
    let held = record(&[row(1, "a", 'a')]);
    let now = [row(1, "a", 'a'), row(1, "b", 'b')];
    assert_eq!(
        rows_of(Act::Compare, package, stamp, Some(held), &now),
        Ok(Outcome::Held)
    );
}

#[test]
fn complete_refuses_an_unrecorded_row() {
    let (package, stamp) = ahead();
    let held = record(&[row(1, "a", 'a')]);
    let now = [row(1, "a", 'a'), row(2, "a", 'b')];
    assert_eq!(
        rows_of(Act::Complete, package, stamp, Some(held.clone()), &now),
        Err(vec![Refusal::Unrecorded {
            version: v(2),
            fixture: "a".to_owned(),
        }])
    );
    assert_eq!(
        rows_of(Act::Complete, package, stamp, Some(held), &now[..1]),
        Ok(Outcome::Held)
    );
}

#[test]
fn recording_adds_only_unrecorded_rows() {
    let (package, stamp) = ahead();
    let held = record(&[row(1, "a", 'a')]);
    let now = [row(2, "a", 'c'), row(1, "a", 'a'), row(1, "b", 'b')];
    let Ok(Outcome::Write(grown)) = rows_of(Act::Record, package, stamp, Some(held), &now) else {
        panic!("nothing to write");
    };
    assert_eq!(
        grown,
        record(&[row(1, "a", 'a'), row(2, "a", 'c'), row(1, "b", 'b')])
    );
    // What is written reads back as the same rows, sorted, the recorded one kept.
    let owner = OwnerName::new("demo").unwrap();
    let text = grown.render(owner);
    let back = Record::parse(&text).unwrap();
    assert_eq!(
        back,
        record(&[row(1, "a", 'a'), row(1, "b", 'b'), row(2, "a", 'c')])
    );
    // Recording what is all recorded writes nothing.
    assert_eq!(
        rows_of(Act::Record, package, stamp, Some(back), &now),
        Ok(Outcome::Held)
    );
}

#[test]
fn recording_at_or_below_the_stamp_is_refused_and_writes_nothing() {
    for (package, stamp) in [("0.6.0", "0.6.0"), ("0.5.9", "0.6.0")] {
        let (package, stamp) = (release(package), release(stamp));
        assert_eq!(
            rows_of(
                Act::Record,
                package,
                stamp,
                Some(Record::default()),
                &[row(1, "a", 'a')]
            ),
            Err(vec![Refusal::NothingToRecord { package, stamp }])
        );
    }
}

#[test]
fn recording_over_an_edited_row_is_refused_and_writes_nothing() {
    let (package, stamp) = ahead();
    let held = record(&[row(1, "a", 'a')]);
    let now = [row(1, "a", 'b'), row(2, "a", 'c')];
    assert_eq!(
        rows_of(Act::Record, package, stamp, Some(held), &now),
        Err(vec![Refusal::Edited {
            version: v(1),
            fixture: "a".to_owned(),
            was: digest('a'),
            now: digest('b'),
        }])
    );
}

#[test]
fn a_package_version_ahead_of_the_stamp_fails_until_recorded() {
    let (package, stamp) = ahead();
    for act in [Act::Compare, Act::Complete] {
        assert_eq!(
            release_of(act, package, Some(stamp)),
            Err(ReleaseRefusal::VersionMoved { stamp, package })
        );
        assert_eq!(release_of(act, package, Some(package)), Ok(Outcome::Held));
    }
}

#[test]
fn recording_writes_the_stamp_once_and_refuses_again() {
    let (package, stamp) = ahead();
    assert_eq!(
        release_of(Act::Record, package, Some(stamp)),
        Ok(Outcome::Write(package))
    );
    let written = stamp_of(&render_stamp(package)).unwrap();
    assert_eq!(written, package);
    assert_eq!(
        release_of(Act::Record, package, Some(written)),
        Err(ReleaseRefusal::NothingToRecord {
            stamp: package,
            package
        })
    );
}

#[test]
fn no_stamp_is_refused() {
    for act in ACTS {
        assert_eq!(
            release_of(act, release("0.6.0"), None),
            Err(ReleaseRefusal::NoStamp)
        );
    }
    for text in [
        "",
        "release = 1\n",
        "release = \"0.6\"\n",
        "release = \"0.6.0\"\nmore = 1\n",
    ] {
        assert!(
            matches!(stamp_of(text), Err(ReleaseRefusal::Unreadable(_))),
            "{text:?}"
        );
    }
}

#[test]
fn a_stamp_of_0_0_0_lets_the_bootstrap_record() {
    let package = release("0.6.0");
    let stamp = stamp_of("release = \"0.0.0\"\n").unwrap();
    assert_eq!(
        rows_of(
            Act::Record,
            package,
            stamp,
            Some(record(&[])),
            &[row(1, "a", 'a')]
        ),
        Ok(Outcome::Write(record(&[row(1, "a", 'a')])))
    );
    assert_eq!(
        release_of(Act::Record, package, Some(stamp)),
        Ok(Outcome::Write(package))
    );
}

#[test]
fn names_digests_rows_and_releases_are_parsed_or_refused() {
    for name in ["document", "rust-test", "py-test", "v2"] {
        assert_eq!(OwnerName::new(name).map(|n| n.as_str()), Ok(name));
    }
    for name in ["", "-a", "Rust", "a_b", "a.b", "a/b", "release"] {
        assert!(OwnerName::new(name).is_err(), "{name:?}");
    }
    let hex = "0123456789abcdef".repeat(4);
    assert_eq!(
        Digest::from_hex(&hex).map(|d| d.to_string()),
        Ok(hex.clone())
    );
    for bad in [
        String::new(),
        hex.to_uppercase(),
        format!("sha256:{hex}"),
        hex[..63].to_owned(),
        format!("{hex}0"),
        "g".repeat(64),
    ] {
        assert!(Digest::from_hex(&bad).is_err(), "{bad:?}");
    }
    assert!(Row::new(v(1), "", digest('a')).is_err());
    assert!(Row::new(v(1), "a", digest('a')).is_ok());
    // A fixture of any text reads back as written.
    let odd = Row::new(v(1), "a \"b\" \\ c\td::r#type#1", digest('a')).unwrap();
    let text = record(std::slice::from_ref(&odd)).render(OwnerName::new("demo").unwrap());
    assert_eq!(Record::parse(&text), Ok(record(&[odd])));
    assert_eq!(release("0.10.2").to_string(), "0.10.2");
    assert!(release("0.10.0") > release("0.9.9"));
    assert!(release("1.0.0") > release("0.99.99"));
    for bad in [
        "",
        "0.6",
        "0.6.0.1",
        "0.6.0-rc.1",
        "v0.6.0",
        "0.06.0",
        "0.6.x",
        "0..6",
    ] {
        assert!(
            matches!(bad.parse::<Release>(), Err(NotOfShape(_))),
            "{bad:?}"
        );
    }
}

#[test]
fn a_partial_run_leaves_unrecorded_rows_that_complete_refuses() {
    // A recording run in which one owner's test did not run: the other owner is
    // recorded and the stamp written.
    let (package, stamp) = ahead();
    let ran = [row(1, "a", 'a')];
    let skipped = [row(1, "b", 'b')];
    let Ok(Outcome::Write(recorded)) =
        rows_of(Act::Record, package, stamp, Some(Record::default()), &ran)
    else {
        panic!("nothing to write");
    };
    let Ok(Outcome::Write(stamp)) = release_of(Act::Record, package, Some(stamp)) else {
        panic!("no stamp to write");
    };
    // The release pull request's run then refuses the owner that was not recorded, and
    // it can no longer be recorded under this stamp.
    assert_eq!(
        rows_of(Act::Complete, package, stamp, Some(recorded), &ran),
        Ok(Outcome::Held)
    );
    assert_eq!(
        rows_of(
            Act::Complete,
            package,
            stamp,
            Some(Record::default()),
            &skipped
        ),
        Err(vec![Refusal::Unrecorded {
            version: v(1),
            fixture: "b".to_owned(),
        }])
    );
    assert_eq!(
        rows_of(
            Act::Record,
            package,
            stamp,
            Some(Record::default()),
            &skipped
        ),
        Err(vec![Refusal::NothingToRecord { package, stamp }])
    );
    assert_eq!(
        release_of(Act::Complete, package, Some(stamp)),
        Ok(Outcome::Held)
    );
}

// Whether a run compares with its base, and with which (`base_of`).

/// The base of a run of the act `Compare` of `payload` (none for a local run).
fn compare_base(
    payload: Option<&str>,
    variable: Option<&str>,
) -> Result<Option<Revision>, ActRefused> {
    base_of(Act::Compare, payload.map(event).as_ref(), variable)
}

fn revision(text: &str) -> Revision {
    Revision::new(text).unwrap()
}

#[test]
fn a_pull_requests_run_compares_with_the_full_object_name_given() {
    for payload in [OPENED, SYNCHRONIZE] {
        assert_eq!(
            act_of(None, Some(&event(payload)), &labels()),
            Ok(Act::Compare)
        );
        for name in [SHA1, SHA256] {
            assert_eq!(
                compare_base(Some(payload), Some(name)),
                Ok(Some(revision(name))),
                "{name}"
            );
        }
    }
}

#[test]
fn a_pull_requests_run_with_the_base_unset_is_refused() {
    assert_eq!(compare_base(Some(OPENED), None), Err(ActRefused::NoBase));
}

#[test]
fn a_pull_requests_run_with_the_base_empty_is_refused() {
    assert_eq!(
        compare_base(Some(OPENED), Some("")),
        Err(ActRefused::NoBase)
    );
}

#[test]
fn a_release_pull_requests_run_with_a_base_compares_nothing() {
    for payload in [SYNCHRONIZE_RELEASE, OPENED_RELEASE] {
        let event = event(payload);
        let act = act_of(None, Some(&event), &labels()).unwrap();
        assert_eq!(act, Act::Complete);
        assert_eq!(base_of(act, Some(&event), Some(SHA1)), Ok(None));
    }
}

#[test]
fn a_release_pull_requests_run_with_no_base_compares_nothing_and_is_not_refused() {
    let event = event(SYNCHRONIZE_RELEASE);
    let act = act_of(None, Some(&event), &labels()).unwrap();
    assert_eq!(base_of(act, Some(&event), None), Ok(None));
}

#[test]
fn a_recording_run_compares_nothing_with_or_without_a_base() {
    let event = event(SYNCHRONIZE);
    let act = act_of(Some("record"), Some(&event), &labels()).unwrap();
    assert_eq!(act, Act::Record);
    for variable in [None, Some(SHA1)] {
        assert_eq!(
            base_of(act, Some(&event), variable),
            Ok(None),
            "{variable:?}"
        );
    }
}

#[test]
fn complete_asked_by_hand_on_an_ordinary_pull_request_compares_nothing() {
    let event = event(SYNCHRONIZE);
    let act = act_of(Some("complete"), Some(&event), &labels()).unwrap();
    assert_eq!(act, Act::Complete);
    assert_eq!(base_of(act, Some(&event), None), Ok(None));
}

#[test]
fn complete_and_record_read_no_base_so_a_junk_one_is_not_refused() {
    for act in [Act::Complete, Act::Record] {
        for payload in [Some(event(SYNCHRONIZE)), Some(event(PUSH)), None] {
            for junk in JUNK.iter().chain(&[""]) {
                assert_eq!(
                    base_of(act, payload.as_ref(), Some(junk)),
                    Ok(None),
                    "{act:?} {junk:?}"
                );
            }
        }
    }
}

#[test]
fn a_push_or_a_manual_start_on_the_default_branch_compares_nothing() {
    for payload in [PUSH, DISPATCH] {
        for variable in [None, Some(SHA1)] {
            assert_eq!(
                compare_base(Some(payload), variable),
                Ok(None),
                "{variable:?}"
            );
        }
    }
}

#[test]
fn a_push_or_a_manual_start_on_the_default_branch_with_the_base_empty_is_not_refused() {
    for payload in [PUSH, DISPATCH] {
        assert_eq!(compare_base(Some(payload), Some("")), Ok(None));
    }
}

#[test]
fn a_push_or_a_manual_start_on_the_default_branch_reads_no_junk_base() {
    for payload in [PUSH, DISPATCH] {
        for junk in ["origin/main", "-x"] {
            assert_eq!(compare_base(Some(payload), Some(junk)), Ok(None), "{junk}");
        }
    }
}

fn off_the_default_branch(reference: &str) -> ActRefused {
    ActRefused::OffTheDefaultBranch {
        reference: reference.to_owned(),
        default_branch: "main".to_owned(),
    }
}

#[test]
fn a_manual_start_on_another_branch_with_no_base_is_refused() {
    assert_eq!(
        compare_base(Some(DISPATCH_BRANCH), None),
        Err(off_the_default_branch("refs/heads/fix/445"))
    );
}

#[test]
fn a_manual_start_on_another_branch_with_a_base_is_refused() {
    assert_eq!(
        compare_base(Some(DISPATCH_BRANCH), Some(SHA1)),
        Err(off_the_default_branch("refs/heads/fix/445"))
    );
}

#[test]
fn a_manual_start_on_a_tag_is_refused() {
    for variable in [None, Some(SHA1)] {
        assert_eq!(
            compare_base(Some(DISPATCH_TAG), variable),
            Err(off_the_default_branch("refs/tags/v0.6.0"))
        );
    }
}

#[test]
fn a_push_to_another_branch_is_refused() {
    for variable in [None, Some(SHA1)] {
        assert_eq!(
            compare_base(Some(PUSH_BRANCH), variable),
            Err(off_the_default_branch("refs/heads/fix/445"))
        );
    }
}

#[test]
fn a_payload_with_a_ref_and_no_default_branch_is_refused() {
    for variable in [None, Some(SHA1)] {
        assert_eq!(
            compare_base(Some(REF_NO_DEFAULT_BRANCH), variable),
            Err(ActRefused::NoRefOrDefaultBranch)
        );
    }
}

#[test]
fn a_payload_with_neither_a_pull_request_nor_a_ref_is_refused() {
    for payload in ["{}", "{\"pull_request\": null}"] {
        assert_eq!(
            compare_base(Some(payload), Some(SHA1)),
            Err(ActRefused::NoRefOrDefaultBranch),
            "{payload}"
        );
    }
}

#[test]
fn a_local_run_with_the_base_unset_compares_nothing() {
    assert_eq!(compare_base(None, None), Ok(None));
}

#[test]
fn a_local_run_with_the_base_empty_compares_nothing() {
    assert_eq!(compare_base(None, Some("")), Ok(None));
}

#[test]
fn a_local_run_compares_with_the_full_object_name_given() {
    for name in [SHA1, SHA256] {
        assert_eq!(compare_base(None, Some(name)), Ok(Some(revision(name))));
    }
}

#[test]
fn a_base_that_is_no_full_object_name_is_refused() {
    for payload in [Some(OPENED), None] {
        for junk in JUNK {
            assert!(
                matches!(
                    compare_base(payload, Some(junk)),
                    Err(ActRefused::BaseNotOfShape(_))
                ),
                "{junk:?}"
            );
        }
    }
    for junk in [
        String::new(),
        "g".repeat(40),
        format!("{SHA1}0"),
        format!("{SHA256}0"),
        " ".to_owned(),
    ] {
        assert!(Revision::new(&junk).is_err(), "{junk:?}");
    }
}

#[test]
fn an_abbreviated_base_is_refused_with_how_to_give_the_full_one() {
    let refused = compare_base(Some(OPENED), Some("0123456")).unwrap_err();
    assert!(matches!(refused, ActRefused::BaseNotOfShape(_)));
    let message = refused.to_string();
    assert!(message.contains("abbreviated"), "{message}");
    assert!(message.contains("give the full one"), "{message}");
    assert!(message.contains("git rev-parse"), "{message}");
}

// What moved in the directory since its base (`moves_of`).

fn shelf(stamp: &str, owners: &[(&str, &[Row])]) -> Shelf {
    Shelf {
        stamp: release(stamp),
        records: owners
            .iter()
            .map(|(owner, rows)| ((*owner).to_owned(), record(rows)))
            .collect(),
    }
}

fn rows_moved(owner: &str, added: &[Row], edited: &[Row], removed: &[Row]) -> MoveRefusal {
    MoveRefusal::RowsMoved {
        owner: owner.to_owned(),
        added: added.to_vec(),
        edited: edited.to_vec(),
        removed: removed.to_vec(),
    }
}

#[test]
fn recording_on_an_ordinary_branch_moves_the_stamp_and_the_rows() {
    // What `just record-shipped` writes after the version moved on an ordinary branch:
    // the stamp, and rows added to the owners on both sides.
    let base = shelf(
        "0.6.0",
        &[("a", &[row(1, "x", 'a')]), ("b", &[]), ("c", &[])],
    );
    let head = shelf(
        "0.7.0",
        &[
            ("a", &[row(1, "x", 'a'), row(2, "x", 'b')]),
            ("b", &[row(1, "y", 'c')]),
            ("c", &[]),
        ],
    );
    assert_eq!(
        moves_of(&base, &head),
        [
            MoveRefusal::StampMoved {
                base: release("0.6.0"),
                head: release("0.7.0"),
            },
            rows_moved("a", &[row(2, "x", 'b')], &[], &[]),
            rows_moved("b", &[row(1, "y", 'c')], &[], &[]),
        ]
    );
}

#[test]
fn an_equal_directory_moves_nothing() {
    let side = shelf("0.6.0", &[("a", &[row(1, "x", 'a')]), ("b", &[])]);
    assert_eq!(moves_of(&side, &side), Vec::<MoveRefusal>::new());
}

#[test]
fn a_stamp_edited_alone_is_a_move() {
    let base = shelf("0.6.0", &[("a", &[row(1, "x", 'a')])]);
    let head = shelf("0.6.1", &[("a", &[row(1, "x", 'a')])]);
    assert_eq!(
        moves_of(&base, &head),
        [MoveRefusal::StampMoved {
            base: release("0.6.0"),
            head: release("0.6.1"),
        }]
    );
}

#[test]
fn a_row_added_by_hand_to_an_owner_with_rows_is_a_move() {
    let base = shelf("0.6.0", &[("a", &[row(1, "x", 'a')])]);
    let head = shelf("0.6.0", &[("a", &[row(1, "x", 'a'), row(1, "y", 'b')])]);
    assert_eq!(
        moves_of(&base, &head),
        [rows_moved("a", &[row(1, "y", 'b')], &[], &[])]
    );
}

#[test]
fn rows_given_by_hand_to_an_owner_with_none_are_a_move() {
    let base = shelf("0.6.0", &[("md-section", &[])]);
    let head = shelf("0.6.0", &[("md-section", &[row(1, "x", 'a')])]);
    assert_eq!(
        moves_of(&base, &head),
        [rows_moved("md-section", &[row(1, "x", 'a')], &[], &[])]
    );
}

#[test]
fn a_recorded_row_whose_expectation_was_edited_is_a_move() {
    let base = shelf("0.6.0", &[("a", &[row(1, "x", 'a')])]);
    let head = shelf("0.6.0", &[("a", &[row(1, "x", 'b')])]);
    assert_eq!(
        moves_of(&base, &head),
        [rows_moved("a", &[], &[row(1, "x", 'b')], &[])]
    );
}

#[test]
fn a_recorded_row_removed_is_a_move() {
    let base = shelf("0.6.0", &[("a", &[row(1, "x", 'a'), row(1, "y", 'b')])]);
    let head = shelf("0.6.0", &[("a", &[row(1, "x", 'a')])]);
    assert_eq!(
        moves_of(&base, &head),
        [rows_moved("a", &[], &[], &[row(1, "y", 'b')])]
    );
}

#[test]
fn the_same_rows_in_another_order_move_nothing() {
    let base = shelf("0.6.0", &[("a", &[row(1, "x", 'a'), row(2, "y", 'b')])]);
    let head = shelf("0.6.0", &[("a", &[row(2, "y", 'b'), row(1, "x", 'a')])]);
    assert_eq!(moves_of(&base, &head), Vec::<MoveRefusal>::new());
}

#[test]
fn a_new_owners_file_with_no_row_moves_nothing() {
    let base = shelf("0.6.0", &[("a", &[row(1, "x", 'a')])]);
    let head = shelf("0.6.0", &[("a", &[row(1, "x", 'a')]), ("new", &[])]);
    assert_eq!(moves_of(&base, &head), Vec::<MoveRefusal>::new());
}

#[test]
fn a_new_owners_file_with_a_row_is_a_move() {
    let base = shelf("0.6.0", &[]);
    let head = shelf("0.6.0", &[("new", &[row(1, "x", 'a')])]);
    assert_eq!(
        moves_of(&base, &head),
        [MoveRefusal::NewWithRows {
            owner: "new".to_owned()
        }]
    );
}

#[test]
fn an_owners_file_with_no_row_may_go() {
    let base = shelf("0.6.0", &[("a", &[row(1, "x", 'a')]), ("gone", &[])]);
    let head = shelf("0.6.0", &[("a", &[row(1, "x", 'a')])]);
    assert_eq!(moves_of(&base, &head), Vec::<MoveRefusal>::new());
}

#[test]
fn an_owners_file_with_rows_removed_is_a_move() {
    let base = shelf("0.6.0", &[("gone", &[row(1, "x", 'a')])]);
    let head = shelf("0.6.0", &[]);
    assert_eq!(
        moves_of(&base, &head),
        [MoveRefusal::RecordRemoved {
            owner: "gone".to_owned()
        }]
    );
}

#[test]
fn an_owner_with_rows_renamed_by_moving_its_file_is_two_moves() {
    let base = shelf("0.6.0", &[("old", &[row(1, "x", 'a')])]);
    let head = shelf("0.6.0", &[("new", &[row(1, "x", 'a')])]);
    assert_eq!(
        moves_of(&base, &head),
        [
            MoveRefusal::NewWithRows {
                owner: "new".to_owned()
            },
            MoveRefusal::RecordRemoved {
                owner: "old".to_owned()
            },
        ]
    );
}

#[test]
fn a_record_held_by_another_file_with_the_same_rows_moves_nothing() {
    // An owner retired or renamed: its record is held by a test of its rows.
    let base = shelf("0.6.0", &[("old", &[row(1, "x", 'a')])]);
    let mut head = base.clone();
    head.records.insert(
        "old".to_owned(),
        Record {
            held_by: "src/held.rs".to_owned(),
            rows: vec![row(1, "x", 'a')],
        },
    );
    assert_ne!(base, head);
    assert_eq!(moves_of(&base, &head), Vec::<MoveRefusal>::new());
}

#[test]
fn every_move_is_given_at_once() {
    let base = shelf(
        "0.6.0",
        &[
            ("a", &[row(1, "x", 'a'), row(1, "y", 'b')]),
            ("gone", &[row(1, "x", 'a')]),
        ],
    );
    let head = shelf(
        "0.7.0",
        &[
            ("a", &[row(1, "x", 'c'), row(1, "z", 'd')]),
            ("new", &[row(1, "x", 'a')]),
        ],
    );
    assert_eq!(
        moves_of(&base, &head),
        [
            MoveRefusal::StampMoved {
                base: release("0.6.0"),
                head: release("0.7.0"),
            },
            rows_moved(
                "a",
                &[row(1, "z", 'd')],
                &[row(1, "x", 'c')],
                &[row(1, "y", 'b')]
            ),
            MoveRefusal::RecordRemoved {
                owner: "gone".to_owned()
            },
            MoveRefusal::NewWithRows {
                owner: "new".to_owned()
            },
        ]
    );
}

// Which files are records (`records_of`), the shelf (`shelf_of`) and the readers.

fn owner_file(rows: &[Row]) -> String {
    record(rows).render(OwnerName::new("demo").unwrap())
}

fn entries(files: &[(&str, &str)]) -> Vec<(String, String)> {
    files
        .iter()
        .map(|(name, text)| ((*name).to_owned(), (*text).to_owned()))
        .collect()
}

/// A Git repository of its own, under the temporary directory, removed when dropped.
struct Repo(PathBuf);

impl Repo {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
        let repo = Self(root);
        repo.remove();
        run(git(&std::env::temp_dir())
            .args(["init", "-q", "-b", "main"])
            .arg(&repo.0));
        repo
    }

    fn write(&self, path: &str, text: &str) {
        crate::write(&self.0.join(path), text);
    }

    /// Commits the whole tree, and gives the commit's full object name.
    fn commit(&self) -> Revision {
        run(git(&self.0).args(["add", "-A"]));
        run(git(&self.0).args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.com",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-q",
            "-m",
            "x",
        ]));
        let output = git(&self.0).args(["rev-parse", "HEAD"]).output().unwrap();
        revision(String::from_utf8(output.stdout).unwrap().trim())
    }

    fn remove(&self) {
        // arch-lint: allow(no-sync-io) reason="a test with no async runtime removes the repository it made"
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        self.remove();
    }
}

fn run(command: &mut std::process::Command) {
    let output = command.output().unwrap();
    assert!(output.status.success(), "{command:?}: {output:?}");
}

#[test]
fn a_revision_and_the_tree_read_as_the_same_shelf() {
    let repo = Repo::new("whyshelf-shipped-same-shelf");
    repo.write("shipped/release.toml", &render_stamp(release("0.6.0")));
    repo.write("shipped/a.toml", &owner_file(&[row(1, "x", 'a')]));
    repo.write("shipped/b.toml", &owner_file(&[]));
    let head = repo.commit();
    let from_git = shelf_of(&revision_entries(&repo.0, &head).unwrap()).unwrap();
    let from_tree = shelf_of(&tree_entries(&repo.0).unwrap()).unwrap();
    assert_eq!(from_git, from_tree);
    assert_eq!(
        from_git,
        shelf("0.6.0", &[("a", &[row(1, "x", 'a')]), ("b", &[])])
    );
}

#[test]
fn a_shelf_is_the_stamp_and_each_owners_rows() {
    let files = [
        ("a.toml", owner_file(&[row(1, "x", 'a'), row(2, "x", 'b')])),
        ("b.toml", owner_file(&[])),
        ("release.toml", render_stamp(release("0.6.0"))),
    ];
    let files: Vec<(&str, &str)> = files.iter().map(|(n, t)| (*n, t.as_str())).collect();
    assert_eq!(
        shelf_of(&entries(&files)),
        Ok(shelf(
            "0.6.0",
            &[("a", &[row(1, "x", 'a'), row(2, "x", 'b')]), ("b", &[])]
        ))
    );
}

#[test]
fn a_file_of_another_ending_is_refused() {
    let stamp = render_stamp(release("0.6.0"));
    for name in ["notes.md", "README", ".toml", "sub/a.toml"] {
        let files = entries(&[("release.toml", &stamp), (name, "held_by = \"src/a.rs\"\n")]);
        let refused = ShelfRefusal::OtherEnding(name.to_owned());
        assert_eq!(records_of(&files).err(), Some(refused.clone()), "{name}");
        assert_eq!(shelf_of(&files).err(), Some(refused), "{name}");
    }
}

#[test]
fn a_file_that_is_no_record_is_refused_by_the_shelf() {
    let stamp = render_stamp(release("0.6.0"));
    let files = entries(&[("release.toml", &stamp), ("a.toml", "row = 1\n")]);
    assert!(matches!(
        records_of(&files),
        Err(ShelfRefusal::RecordUnreadable(owner, Refusal::Unreadable(_))) if owner == "a"
    ));
    assert!(matches!(
        shelf_of(&files),
        Err(ShelfRefusal::RecordUnreadable(owner, Refusal::Unreadable(_))) if owner == "a"
    ));
}

#[test]
fn a_revision_that_does_not_exist_is_refused_not_read_as_empty() {
    let repo = Repo::new("whyshelf-shipped-no-revision");
    repo.write("shipped/release.toml", &render_stamp(release("0.6.0")));
    repo.commit();
    assert!(revision_entries(&repo.0, &revision(&"0".repeat(40))).is_err());
    assert!(revision_entries(&repo.0, &revision(SHA1)).is_err());
}

#[test]
fn no_stamp_leaves_the_records_and_refuses_the_shelf() {
    let text = owner_file(&[row(1, "x", 'a')]);
    let files = entries(&[("a.toml", &text)]);
    let expected: BTreeMap<String, Record> = [("a".to_owned(), record(&[row(1, "x", 'a')]))].into();
    assert_eq!(records_of(&files), Ok(expected));
    assert_eq!(shelf_of(&files), Err(ShelfRefusal::NoStamp));
    // A revision whose directory has no stamp, and one with no directory at all.
    let repo = Repo::new("whyshelf-shipped-no-stamp");
    repo.write("other.txt", "");
    let bare = repo.commit();
    assert_eq!(
        shelf_of(&revision_entries(&repo.0, &bare).unwrap()),
        Err(ShelfRefusal::NoStamp)
    );
    repo.write("shipped/a.toml", &text);
    let unstamped = repo.commit();
    assert_eq!(
        shelf_of(&revision_entries(&repo.0, &unstamped).unwrap()),
        Err(ShelfRefusal::NoStamp)
    );
}

#[test]
fn the_base_variable_is_read_as_unset_as_given_or_as_text_to_refuse() {
    use std::env::VarError;
    assert_eq!(base_variable(Err(VarError::NotPresent)), None);
    assert_eq!(base_variable(Ok(String::new())), Some(String::new()));
    assert_eq!(base_variable(Ok(SHA1.to_owned())), Some(SHA1.to_owned()));
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        let bytes = [SHA1.as_bytes(), &[0xff]].concat();
        let value = base_variable(Err(VarError::NotUnicode(std::ffi::OsString::from_vec(
            bytes,
        ))))
        .unwrap();
        assert!(matches!(
            compare_base(Some(OPENED), Some(&value)),
            Err(ActRefused::BaseNotOfShape(_))
        ));
    }
}

#[test]
fn the_work_tree_is_held_to_a_revision_and_a_base_git_cannot_read_is_refused() {
    let repo = Repo::new("whyshelf-shipped-held-to");
    repo.write("shipped/release.toml", &render_stamp(release("0.6.0")));
    repo.write("shipped/a.toml", &owner_file(&[row(1, "x", 'a')]));
    let base = repo.commit();
    assert_eq!(held_to(&repo.0, &base), Ok(()));
    // A stamp and a row moved in the work tree.
    repo.write("shipped/release.toml", &render_stamp(release("0.7.0")));
    repo.write(
        "shipped/a.toml",
        &owner_file(&[row(1, "x", 'a'), row(1, "y", 'b')]),
    );
    let moved = held_to(&repo.0, &base).unwrap_err();
    assert!(moved.contains(base.as_str()), "{moved}");
    assert!(moved.contains("release.toml"), "{moved}");
    assert!(moved.contains("a.toml"), "{moved}");
    // A base that is no commit of the repository.
    let missing = held_to(&repo.0, &revision(SHA1)).unwrap_err();
    assert!(
        missing.starts_with(&format!("the base {SHA1}")),
        "{missing}"
    );
}

#[test]
fn an_unreadable_stamp_leaves_the_records_and_refuses_the_shelf() {
    let text = owner_file(&[]);
    let files = entries(&[("a.toml", &text), ("release.toml", "release = \"0.6\"\n")]);
    // `hold_orphans` reads the records so, and keeps its answer.
    assert_eq!(
        records_of(&files).map(|records| records.into_keys().collect::<Vec<_>>()),
        Ok(vec!["a".to_owned()])
    );
    assert!(matches!(
        shelf_of(&files),
        Err(ShelfRefusal::StampUnreadable(_))
    ));
}
