//! The decisions of [`super`] on values: the act, the rows and the stamp; and the one
//! test of the repository's stamp, [`the_release_is_recorded`].

use std::num::NonZeroU32;
use std::path::Path;

use super::{
    Act, ActRefused, Digest, Event, NotOfShape, Outcome, OwnerName, Record, Refusal, Release,
    ReleaseRefusal, Row, act_of, event_at, hold_orphans, hold_release, holder_of, orphans_of,
    release_labels_of, release_of, render_stamp, rows_of, run_of, stamp_of, unrun_of,
};

/// The stamp of the repository is the package version, and is written by the recording
/// run alone, after every owner's rows (`just record-shipped`).
#[test]
fn the_release_is_recorded() {
    hold_release();
}

const OPENED: &str = include_str!("events/pull_request_opened.json");
const OPENED_RELEASE: &str = include_str!("events/pull_request_opened_release.json");
const SYNCHRONIZE: &str = include_str!("events/pull_request_synchronize.json");
const SYNCHRONIZE_RELEASE: &str = include_str!("events/pull_request_synchronize_release.json");
const PUSH: &str = include_str!("events/push.json");
const DISPATCH: &str = include_str!("events/workflow_dispatch.json");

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
