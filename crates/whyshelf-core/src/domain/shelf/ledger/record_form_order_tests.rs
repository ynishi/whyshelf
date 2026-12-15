//! Tests of which problem reading a record tells first: the keys a form needs and may
//! leave out, the order the reader reads the values of a form in, a problem of a newer
//! form beside one that is broken, and the keys that are known but cannot be where they
//! are.
//!
//! These are characterization tests: they pin what reading a record does, whatever way
//! the reader is written. They are not the source of the names of the keys or of the
//! sentences: that is the code of `canon.rs`.

use std::collections::BTreeSet;

use crate::domain::canon::Canon;
use crate::domain::error::ValueError;
use crate::domain::shelf::artifact::OpaqueProblem;
use crate::domain::shelf::schema::{KeyProblem, NameProblem};

use super::record_form_cases_tests::{
    DECLARATION, FOREIGN_KEYS, NOBODYS_KEY, absent_pin, bad_value, broken, flag, forms, get, hash,
    int, list, map, missing, nested, newer, now_entry, path_pin, pinned_entry, problem_of, remove,
    s, set, unknown_key, valid, wrong,
};
use super::{Record, RecordProblem};

fn not_allowed(key: &str, why: &'static str) -> RecordProblem {
    RecordProblem::KeyNotAllowed {
        key: key.to_owned(),
        why,
    }
}

/// The approval with its artifact pins replaced by `pin`.
fn approval_of(pin: Canon) -> Canon {
    set(&valid("approve"), &["artifacts"], list([pin]))
}

/// The record of hashes with its pins replaced by `entry`.
fn hashes_of(entry: Canon) -> Canon {
    set(&valid("reinterpreted_hashes"), &["pins"], list([entry]))
}

/// The record `canon` read, written and read again: the same record, and the same bytes.
pub(super) fn assert_written_back_as_it_is(canon: &Canon, what: &str) {
    let record = match Record::from_canon(canon) {
        Ok(record) => record,
        Err(form) => panic!("{what}: {form:?}"),
    };
    assert_eq!(&record.to_canon(), canon, "{what}");
    assert_eq!(record.to_canon().to_bytes(), canon.to_bytes(), "{what}");
    let again = Record::from_canon(&record.to_canon()).expect("a record written is read");
    assert_eq!(again, record, "{what}");
    assert_eq!(again.hash(), record.hash(), "{what}");
}

#[test]
fn a_value_that_is_no_map_is_no_record() {
    for canon in [Canon::Null, flag(), int(1), s("record"), list([s("a")])] {
        assert_eq!(
            problem_of(&canon),
            broken(RecordProblem::NotAMap),
            "{canon:?}"
        );
    }
}

// ---- every form is read and written back as it is ----------------------------------------

#[test]
fn every_form_is_read_and_written_back_as_it_is_with_the_hash_it_has() {
    for form in forms() {
        assert_written_back_as_it_is(&form.valid, form.name);
    }
}

#[test]
fn a_pin_of_an_artifact_that_was_not_there_or_written_by_path_is_written_back_as_it_was() {
    assert_written_back_as_it_is(&approval_of(absent_pin()), "an absent pin");
    assert_written_back_as_it_is(&approval_of(path_pin()), "a pin by path");
    let by_path = set(
        &valid("same_meaning_artifact"),
        &["subject"],
        map([("kind", s("artifact")), ("path", s("src/a.rs"))]),
    );
    assert_written_back_as_it_is(&by_path, "a declaration about an artifact by path");
    assert_written_back_as_it_is(&hashes_of(pinned_entry()), "an entry of the one pinned");
    assert_written_back_as_it_is(&hashes_of(now_entry()), "an entry of a hash now");
}

#[test]
fn a_pin_by_path_is_read_by_space_when_it_has_a_space_or_has_no_path() {
    let by_path = approval_of(path_pin());
    // No `path` and no `space`: read by space, so it is `space` that is missing.
    assert_eq!(
        problem_of(&remove(&by_path, &["artifacts", "0", "path"])),
        broken(missing("space"))
    );
    // A `space` and no `name`.
    assert_eq!(
        problem_of(&set(&by_path, &["artifacts", "0", "space"], s("file"))),
        broken(missing("name"))
    );
    // A `space` and a `name`: the `path` is a key the form does not hold.
    let both = set(
        &set(&by_path, &["artifacts", "0", "space"], s("file")),
        &["artifacts", "0", "name"],
        s("tests/a.rs"),
    );
    assert_eq!(problem_of(&both), newer(unknown_key("path")));
    // The name written by path is a text, wherever an artifact is written by path.
    assert_eq!(
        problem_of(&set(&by_path, &["artifacts", "0", "path"], flag())),
        broken(wrong("path", "a text"))
    );
    let subject_by_path = set(
        &valid("same_meaning_artifact"),
        &["subject"],
        map([("kind", s("artifact")), ("path", flag())]),
    );
    assert_eq!(
        problem_of(&subject_by_path),
        broken(wrong("path", "a text"))
    );
    // The subject of an exemption is by space only.
    let exempt = set(
        &valid("exempt_artifact"),
        &["subject"],
        map([("path", s("src/a.rs"))]),
    );
    assert_eq!(
        problem_of(&exempt),
        broken(wrong("subject", "a map of a space and a name"))
    );
}

// ---- the keys of a form -------------------------------------------------------------------

#[test]
fn a_key_a_form_needs_is_told_missing_in_the_order_the_form_lists_them() {
    for form in forms() {
        for (at, key) in form.required.iter().copied().enumerate() {
            let without = remove(&form.valid, &[key]);
            assert_eq!(
                problem_of(&without),
                broken(missing(key)),
                "{}: {key}",
                form.name
            );
            for later in form.required[at + 1..].iter().copied() {
                assert_eq!(
                    problem_of(&remove(&without, &[later])),
                    broken(missing(key)),
                    "{}: {key} and {later}",
                    form.name
                );
            }
        }
    }
}

#[test]
fn a_key_a_form_may_leave_out_is_left_out_without_a_problem() {
    for form in forms() {
        for key in form.optional.iter().copied() {
            let without = remove(&form.valid, &[key]);
            assert_eq!(
                Record::from_canon(&without).err(),
                None,
                "{}: {key}",
                form.name
            );
        }
    }
}

#[test]
fn a_key_no_form_holds_or_the_form_does_not_is_a_key_of_a_newer_form() {
    for form in forms() {
        let held = |key: &str| form.required.contains(&key) || form.optional.contains(&key);
        for key in FOREIGN_KEYS.iter().copied().chain([NOBODYS_KEY]) {
            if held(key) {
                continue;
            }
            assert_eq!(
                problem_of(&set(&form.valid, &[key], s("x"))),
                newer(unknown_key(key)),
                "{}: {key}",
                form.name
            );
        }
        // A key is unknown before any value is read: a number where a text is.
        let unknown_and_wrong = set(&set(&form.valid, &[NOBODYS_KEY], s("x")), &["at"], flag());
        assert_eq!(
            problem_of(&unknown_and_wrong),
            newer(unknown_key(NOBODYS_KEY)),
            "{}",
            form.name
        );
        // Of two unknown keys, the first in the order of the keys.
        let two = set(&set(&form.valid, &["zz"], s("x")), &["aa"], s("x"));
        assert_eq!(problem_of(&two), newer(unknown_key("aa")), "{}", form.name);
        // A key that is missing is told before one that is unknown.
        let last = form.required[form.required.len() - 1];
        let missing_and_unknown = set(&remove(&form.valid, &[last]), &[NOBODYS_KEY], s("x"));
        assert_eq!(
            problem_of(&missing_and_unknown),
            broken(missing(last)),
            "{}",
            form.name
        );
    }
}

#[test]
fn a_record_that_is_not_about_a_book_or_a_space_does_not_hold_one() {
    for name in [
        "moved",
        "revocation",
        "reinterpreted",
        "reinterpreted_hashes",
        "amendment",
    ] {
        assert_eq!(
            problem_of(&set(&valid(name), &["book"], s("finding"))),
            newer(unknown_key("book")),
            "{name}"
        );
    }
}

#[test]
fn the_maps_inside_a_record_tell_their_missing_keys_in_one_order_and_refuse_a_key_not_theirs() {
    for spec in nested() {
        let what = format!("{}: {}", spec.form, spec.path.join("."));
        let base = valid(spec.form);
        assert!(matches!(get(&base, spec.path), Canon::Map(_)), "{what}");
        let inside = |key: &'static str| {
            let mut path = spec.path.to_vec();
            path.push(key);
            path
        };
        for (at, key) in spec.required.iter().copied().enumerate() {
            let without = remove(&base, &inside(key));
            assert_eq!(problem_of(&without), broken(missing(key)), "{what}: {key}");
            for later in spec.required[at + 1..].iter().copied() {
                assert_eq!(
                    problem_of(&remove(&without, &inside(later))),
                    broken(missing(key)),
                    "{what}: {key} and {later}"
                );
            }
        }
        for key in spec.optional.iter().copied() {
            let without = remove(&base, &inside(key));
            assert_eq!(Record::from_canon(&without).err(), None, "{what}: {key}");
        }
        let with_unknown = set(&base, &inside(NOBODYS_KEY), s("x"));
        assert_eq!(
            problem_of(&with_unknown),
            newer(unknown_key(NOBODYS_KEY)),
            "{what}"
        );
    }
}

// ---- the order the values are read in -----------------------------------------------------

#[test]
fn a_value_broken_in_one_place_is_told_for_that_place() {
    for form in forms() {
        for step in &form.steps {
            assert_eq!(
                problem_of(&step.apply(&form.valid)),
                step.expect,
                "{}: {}",
                form.name,
                step.place()
            );
        }
    }
}

#[test]
fn of_two_values_broken_the_one_read_first_is_told() {
    let mut pairs = 0;
    for form in forms() {
        for (earlier_at, earlier) in form.steps.iter().enumerate() {
            for later in &form.steps[earlier_at + 1..] {
                // The later is put first: the earlier may replace the map it is in.
                let canon = earlier.apply(&later.apply(&form.valid));
                assert_eq!(
                    problem_of(&canon),
                    earlier.expect,
                    "{}: {} and {}",
                    form.name,
                    earlier.place(),
                    later.place()
                );
                pairs += 1;
            }
        }
    }
    assert!(pairs > 0, "the pairs are tried: {pairs}");
}

/// The places of `canon`, a number standing for the place of an item of a list.
fn places(canon: &Canon, here: &mut Vec<String>, found: &mut BTreeSet<String>) {
    match canon {
        Canon::Map(map) => {
            for (key, value) in map {
                here.push(key.clone());
                found.insert(here.join("."));
                places(value, here, found);
                here.pop();
            }
        }
        Canon::List(items) => {
            for item in items {
                here.push("#".to_owned());
                found.insert(here.join("."));
                places(item, here, found);
                here.pop();
            }
        }
        Canon::Null | Canon::Bool(_) | Canon::Int(_) | Canon::Str(_) => {}
    }
}

#[test]
fn every_key_of_every_form_has_a_place_in_the_order_and_no_place_is_not_a_key() {
    for form in forms() {
        let mut keys = BTreeSet::new();
        places(&form.valid, &mut Vec::new(), &mut keys);
        let ordered: BTreeSet<String> = form
            .steps
            .iter()
            .map(|step| {
                step.path
                    .iter()
                    .map(|segment| {
                        if segment.parse::<usize>().is_ok() {
                            "#"
                        } else {
                            *segment
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(".")
            })
            .collect();
        assert_eq!(ordered, keys, "{}", form.name);
    }
}

// ---- a problem of a newer form beside one that is broken -------------------------------------

#[test]
fn a_key_that_is_missing_is_told_before_a_key_that_is_not_known() {
    let approve = valid("approve");
    let without_seen = remove(&approve, &["seen"]);
    assert_eq!(problem_of(&without_seen), broken(missing("seen")));
    let and_unknown = set(&without_seen, &[NOBODYS_KEY], s("x"));
    assert_eq!(problem_of(&and_unknown), broken(missing("seen")));
    // In the order the form lists its keys: `reason` before `seen`.
    let without_reason = remove(&without_seen, &["reason"]);
    let and_unknown = set(&without_reason, &[NOBODYS_KEY], s("x"));
    assert_eq!(problem_of(&and_unknown), broken(missing("reason")));
    // A key of another kind of record is an unknown key to this one.
    let with_targets = set(&approve, &["targets"], list([s(&hash(1))]));
    assert_eq!(problem_of(&with_targets), newer(unknown_key("targets")));
}

#[test]
fn a_hash_of_a_newer_scheme_and_a_value_of_the_wrong_type_are_told_as_the_reader_reaches_them() {
    let approve = valid("approve");
    let newer_seen = set(&approve, &["seen"], s("blake3:00"));
    let seen_is_newer = newer(bad_value("seen", ValueError::HashPrefix));
    assert_eq!(problem_of(&newer_seen), seen_is_newer);
    // `expires` is read before `seen`: the value of the wrong type is told.
    let and_expires = set(&newer_seen, &["expires"], flag());
    assert_eq!(
        problem_of(&and_expires),
        broken(wrong("expires", "a whole number or null"))
    );
    // `seen` is read before `interpretation` and `book`: the hash of a newer form is told.
    let and_later = set(
        &set(&newer_seen, &["interpretation"], flag()),
        &["book"],
        flag(),
    );
    assert_eq!(problem_of(&and_later), seen_is_newer);
    // A pin of the frame is read before a pin of an artifact.
    let frame_hash = set(&approve, &["frame", "0", "hash"], s("blake3:00"));
    let and_link = set(&frame_hash, &["artifacts", "0", "link"], flag());
    assert_eq!(
        problem_of(&and_link),
        newer(bad_value("hash", ValueError::HashPrefix))
    );
    let artifact_hash = set(&approve, &["artifacts", "0", "hash"], s("blake3:00"));
    let and_frame = set(&artifact_hash, &["frame", "0", "link"], flag());
    assert_eq!(problem_of(&and_frame), broken(wrong("link", "a text")));
    // A hash that is of the known scheme and no hash is broken, not newer.
    let short = set(&approve, &["seen"], s("sha256:zz"));
    assert_eq!(
        problem_of(&short),
        broken(bad_value("seen", ValueError::HashLength { len: 2 }))
    );
}

#[test]
fn a_verb_a_kind_and_a_version_that_are_not_known_are_told_before_the_keys_are_checked() {
    let approve = valid("approve");
    let unknown_verb = newer(RecordProblem::UnknownVerb {
        found: "bogus".to_owned(),
    });
    let without_seen = remove(&approve, &["seen"]);
    assert_eq!(
        problem_of(&set(&without_seen, &["verb"], s("bogus"))),
        unknown_verb
    );
    let and_unknown = set(
        &set(&approve, &["verb"], s("bogus")),
        &[NOBODYS_KEY],
        s("x"),
    );
    assert_eq!(problem_of(&and_unknown), unknown_verb);
    let and_wrong = set(&set(&approve, &["verb"], s("bogus")), &["at"], flag());
    assert_eq!(problem_of(&and_wrong), unknown_verb);

    let moved = valid("moved");
    let unknown_kind = newer(RecordProblem::UnknownKind {
        found: "bogus".to_owned(),
    });
    assert_eq!(
        problem_of(&set(&remove(&moved, &["to"]), &["kind"], s("bogus"))),
        unknown_kind
    );
    assert_eq!(
        problem_of(&set(&set(&moved, &["kind"], s("bogus")), &["id"], flag())),
        unknown_kind
    );

    for found in [0, -1, 2, i64::MAX] {
        let version = newer(RecordProblem::UnknownVersion { found });
        let other = set(&moved, &["v"], int(found));
        assert_eq!(problem_of(&other), version, "{found}");
        let and_unknown = set(&other, &[NOBODYS_KEY], s("x"));
        assert_eq!(problem_of(&and_unknown), version, "{found}");
        let and_no_kind = remove(&other, &["kind"]);
        assert_eq!(problem_of(&and_no_kind), version, "{found}");
    }
    // A version that is there is read before the kind; one that is not is missing.
    let no_version = remove(&set(&moved, &["kind"], s("bogus")), &["v"]);
    assert_eq!(problem_of(&no_version), broken(missing("v")));
    let wrong_version = set(&set(&moved, &["kind"], s("bogus")), &["v"], flag());
    assert_eq!(
        problem_of(&wrong_version),
        broken(wrong("v", "a whole number"))
    );
}

// ---- a key that is known where it cannot be -----------------------------------------------

#[test]
fn a_declaration_about_an_artifact_that_names_a_book_is_told_not_to() {
    let why = "an artifact is of no book";
    let with_book = set(&valid("same_meaning_artifact"), &["book"], s("finding"));
    let refused = broken(not_allowed("book", why));
    assert_eq!(problem_of(&with_book), refused);
    // The key of the book is told before the keys of the subject are checked.
    assert_eq!(
        problem_of(&remove(&with_book, &["subject", "name"])),
        refused
    );
    assert_eq!(
        problem_of(&set(&with_book, &["subject", "space"], flag())),
        refused
    );
    assert_eq!(
        problem_of(&set(&with_book, &["subject", "kind"], s("artifact"))),
        refused
    );
    // A key that is missing is told before it, the keys every record has are read before it.
    assert_eq!(
        problem_of(&remove(&with_book, &["to"])),
        broken(missing("to"))
    );
    assert_eq!(
        problem_of(&set(&with_book, &["reason"], flag())),
        broken(wrong("reason", "a text"))
    );
    // The book is read before it is refused.
    assert_eq!(
        problem_of(&set(&with_book, &["book"], flag())),
        broken(wrong("book", "a text"))
    );
    assert_eq!(
        problem_of(&set(&with_book, &["book"], s("Finding"))),
        broken(RecordProblem::BadName(NameProblem::BadChar { ch: 'F' }))
    );
    // A declaration about a document names one.
    assert_eq!(Record::from_canon(&valid("same_meaning_doc")).err(), None);
    assert_eq!(
        not_allowed("book", why).to_string(),
        "the record has `book` where it cannot be: an artifact is of no book"
    );
}

#[test]
fn a_denial_that_names_an_amendment_is_told_not_to() {
    let why = "a denial is made within no amendment";
    let within = set(&valid("deny"), &["amendment"], s(DECLARATION));
    let refused = broken(not_allowed("amendment", why));
    assert_eq!(problem_of(&within), refused);
    // A key that is missing is told before it; it is told before the values are read.
    assert_eq!(
        problem_of(&remove(&within, &["seen"])),
        broken(missing("seen"))
    );
    assert_eq!(problem_of(&set(&within, &["reason"], flag())), refused);
    assert_eq!(problem_of(&set(&within, &["amendment"], flag())), refused);
    // A deprecation and a retirement may name one.
    for name in ["deprecate", "retire"] {
        assert_eq!(Record::from_canon(&valid(name)).err(), None, "{name}");
    }
    assert_eq!(
        not_allowed("amendment", why).to_string(),
        "the record has `amendment` where it cannot be: a denial is made within no amendment"
    );
}

#[test]
fn a_pin_of_an_artifact_that_was_not_there_has_no_address() {
    let why = "an absent artifact has no address";
    let absent = absent_pin();
    let with_address = set(&absent, &["address"], s("blob"));
    let refused = broken(not_allowed("address", why));
    assert_eq!(problem_of(&approval_of(with_address.clone())), refused);
    assert_eq!(
        not_allowed("address", why).to_string(),
        "the record has `address` where it cannot be: an absent artifact has no address"
    );
    // The hash of a pin that was not there is null: another hash is told first.
    let hash_text = s(&hash(4));
    let hash_is_not_null = broken(wrong("hash", "null"));
    assert_eq!(
        problem_of(&approval_of(set(
            &with_address,
            &["hash"],
            hash_text.clone()
        ))),
        hash_is_not_null
    );
    assert_eq!(
        problem_of(&approval_of(set(&absent, &["hash"], hash_text))),
        hash_is_not_null
    );
    assert_eq!(
        problem_of(&approval_of(set(&absent, &["hash"], int(1)))),
        hash_is_not_null
    );
    // The address is read before it is refused, and the state is read as well.
    assert_eq!(
        problem_of(&approval_of(set(&absent, &["address"], s("")))),
        broken(RecordProblem::BadOpaque {
            key: "address".to_owned(),
            source: OpaqueProblem::Empty,
        })
    );
    assert_eq!(
        problem_of(&approval_of(set(&with_address, &["state"], s("bogus")))),
        newer(RecordProblem::UnknownArtifactState {
            found: "bogus".to_owned()
        })
    );
    // The keys of the pin are checked before any of this.
    assert_eq!(
        problem_of(&approval_of(set(&with_address, &[NOBODYS_KEY], s("x")))),
        newer(unknown_key(NOBODYS_KEY))
    );
    assert_eq!(
        problem_of(&approval_of(remove(&with_address, &["hash"]))),
        broken(missing("hash"))
    );
    // A pin of an artifact that is there has a hash that is a text.
    let present_without_hash = set(&artifact_pin_of_a_present(), &["hash"], Canon::Null);
    assert_eq!(
        problem_of(&approval_of(present_without_hash)),
        broken(wrong("hash", "a text"))
    );
}

fn artifact_pin_of_a_present() -> Canon {
    set(&absent_pin(), &["state"], s("present"))
}

#[test]
fn an_entry_of_the_one_pinned_has_neither_a_hash_nor_an_address() {
    let why = "the hash of a pin that is the one pinned is not written again";
    let pinned = pinned_entry();
    let hash_text = s(&hash(5));
    let with_both = set(
        &set(&pinned, &["hash"], hash_text.clone()),
        &["address"],
        s("blob"),
    );
    // The hash first, then the address, in that order.
    assert_eq!(
        problem_of(&hashes_of(with_both.clone())),
        broken(not_allowed("hash", why))
    );
    assert_eq!(
        problem_of(&hashes_of(set(&pinned, &["address"], s("blob")))),
        broken(not_allowed("address", why))
    );
    assert_eq!(
        problem_of(&hashes_of(set(&pinned, &["hash"], hash_text.clone()))),
        broken(not_allowed("hash", why))
    );
    // What is written there is not read: an address that is no address, a hash that is no text.
    assert_eq!(
        problem_of(&hashes_of(set(&pinned, &["address"], s("")))),
        broken(not_allowed("address", why))
    );
    assert_eq!(
        problem_of(&hashes_of(set(&pinned, &["hash"], flag()))),
        broken(not_allowed("hash", why))
    );
    assert_eq!(
        not_allowed("hash", why).to_string(),
        "the record has `hash` where it cannot be: the hash of a pin that is the one pinned is not written again"
    );
    // A key that is not the form's at all is told first, and the keys before the state.
    assert_eq!(
        problem_of(&hashes_of(set(&with_both, &[NOBODYS_KEY], s("x")))),
        newer(unknown_key(NOBODYS_KEY))
    );
    assert_eq!(
        problem_of(&hashes_of(set(&with_both, &["link"], flag()))),
        broken(wrong("link", "a text"))
    );
    assert_eq!(
        problem_of(&hashes_of(set(&with_both, &["as"], flag()))),
        broken(wrong("as", "a text"))
    );
    assert_eq!(
        problem_of(&hashes_of(set(&with_both, &["as"], s("bogus")))),
        newer(RecordProblem::UnknownRaisedAs {
            found: "bogus".to_owned()
        })
    );
}

#[test]
fn an_entry_of_a_hash_now_has_a_hash_that_is_a_hash_and_an_address_that_is_one_if_it_is_there() {
    let now = now_entry();
    assert_eq!(
        problem_of(&hashes_of(remove(&now, &["hash"]))),
        broken(missing("hash"))
    );
    assert_eq!(
        problem_of(&hashes_of(set(&now, &["hash"], flag()))),
        broken(wrong("hash", "a text"))
    );
    assert_eq!(
        problem_of(&hashes_of(set(&now, &["hash"], s("sha256:zz")))),
        broken(bad_value("hash", ValueError::HashLength { len: 2 }))
    );
    assert_eq!(
        problem_of(&hashes_of(set(&now, &["hash"], s("blake3:00")))),
        newer(bad_value("hash", ValueError::HashPrefix))
    );
    assert_eq!(
        problem_of(&hashes_of(set(&now, &["address"], s("")))),
        broken(RecordProblem::BadOpaque {
            key: "address".to_owned(),
            source: OpaqueProblem::Empty,
        })
    );
    assert_eq!(
        problem_of(&hashes_of(set(&now, &["address"], flag()))),
        broken(wrong("address", "a text"))
    );
}

// ---- the key of a document in a frame --------------------------------------------------------

#[test]
fn a_key_of_a_frame_with_a_tail_that_is_broken_is_told_by_the_tail_before_its_kind() {
    let approve = valid("approve");
    let tail = ["frame", "0", "key", "form", "tail"];
    let with_tail = |kind: &str, value: &str| {
        set(
            &approve,
            &tail,
            map([("kind", s(kind)), ("value", s(value))]),
        )
    };
    assert_eq!(with_tail("number", "2"), approve);
    assert_eq!(
        Record::from_canon(&with_tail("name", "LATENCY")).err(),
        None
    );
    // The value is read as the grammar of a tail reads it, before the kind of the tail.
    assert_eq!(
        problem_of(&with_tail("bogus", "012")),
        broken(RecordProblem::BadKey(KeyProblem::NumberLeadingZero))
    );
    assert_eq!(
        problem_of(&with_tail("number", "x1")),
        broken(RecordProblem::BadKey(KeyProblem::BadTail {
            text: "x1".to_owned()
        }))
    );
    assert_eq!(
        problem_of(&with_tail("bogus", "2")),
        newer(RecordProblem::UnknownKeyKind {
            found: "bogus".to_owned()
        })
    );
    assert_eq!(
        problem_of(&with_tail("", "2")),
        newer(RecordProblem::UnknownKeyKind {
            found: String::new()
        })
    );
    // A kind of a tail that is known and is not what the text reads as.
    let not_what_it_reads_as = broken(wrong(
        "value",
        "the kind of the tail is the kind its text reads as",
    ));
    assert_eq!(problem_of(&with_tail("name", "2")), not_what_it_reads_as);
    assert_eq!(
        problem_of(&with_tail("number", "LATENCY")),
        not_what_it_reads_as
    );
}

#[test]
fn a_key_of_a_frame_is_a_slug_or_a_prefix_and_a_tail_and_each_is_read_by_its_grammar() {
    let approve = valid("approve");
    let form = ["frame", "0", "key", "form"];
    let slug = |value: &str| map([("kind", s("slug")), ("value", s(value))]);
    assert_eq!(
        Record::from_canon(&set(&approve, &form, slug("my-key"))).err(),
        None
    );
    for (value, why) in [
        ("UPPER", KeyProblem::SlugBadChar { ch: 'U' }),
        ("", KeyProblem::Empty),
        ("abcdef12", KeyProblem::SlugLooksLikeShortId),
    ] {
        assert_eq!(
            problem_of(&set(&approve, &form, slug(value))),
            broken(RecordProblem::BadKey(why)),
            "{value:?}"
        );
    }
    let slug_with_prefix = set(&slug("my-key_"), &["prefix"], s("FR"));
    assert_eq!(
        problem_of(&set(&approve, &form, slug_with_prefix)),
        newer(unknown_key("prefix"))
    );
    let prefix_at = ["frame", "0", "key", "form", "prefix"];
    for prefix in ["fr", ""] {
        assert_eq!(
            problem_of(&set(&approve, &prefix_at, s(prefix))),
            broken(RecordProblem::BadKey(KeyProblem::BadPrefix {
                text: prefix.to_owned()
            })),
            "{prefix:?}"
        );
    }
    // A kind of a key that is not known is told whatever else the map holds.
    let kind_at = ["frame", "0", "key", "form", "kind"];
    let unknown = set(&approve, &kind_at, s("bogus"));
    assert_eq!(
        problem_of(&unknown),
        newer(RecordProblem::UnknownKeyKind {
            found: "bogus".to_owned()
        })
    );
}
