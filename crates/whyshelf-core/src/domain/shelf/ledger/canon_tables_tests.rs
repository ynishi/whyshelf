//! The tables of the keys, held against what reading and writing a record do: a form
//! needs the keys reading tells missing, in that order, and may leave out the rest; a
//! writer writes only keys the form of its map holds; and a key a narrowed form does not
//! allow is one its form may leave out.

use super::super::record_form_cases_tests::{
    self as cases, absent_pin, get, int, list, map, path_pin, s, set, valid,
};
use super::*;

/// How a map of a record is read: the form it is checked against, what narrows it, and
/// the keys the form may leave out that this map needs.
struct Read {
    form: &'static Form,
    narrowed: Option<&'static Narrowed>,
    needs: &'static [&'static str],
}

impl Read {
    fn by(form: &'static Form) -> Self {
        Self {
            form,
            narrowed: None,
            needs: &[],
        }
    }

    /// Whether the map refuses a key of this name.
    fn refuses(&self, name: &str) -> bool {
        let Some(narrowed) = self.narrowed else {
            return false;
        };
        narrowed.not_allowed.iter().any(|r| r.key == name)
    }

    /// The keys the map needs, in the order reading tells them missing, and the keys it
    /// may leave out.
    fn keys(&self) -> (Vec<&'static str>, BTreeSet<&'static str>) {
        let mut required = Vec::new();
        let mut optional = BTreeSet::new();
        for key in self.form.keys {
            match key.presence() {
                Presence::Required => required.push(key.name()),
                Presence::Optional if self.needs.contains(&key.name()) => {}
                Presence::Optional if self.refuses(key.name()) => {}
                Presence::Optional => {
                    optional.insert(key.name());
                }
            }
        }
        required.extend(self.needs);
        (required, optional)
    }
}

/// How the map at `path` of the example of the form `name` is read.
fn read_of(name: &str, path: &[&str]) -> Read {
    match (name, path) {
        ("approve", []) => Read::by(&DECISION_APPROVE),
        ("deny", []) => Read {
            narrowed: Some(&DECISION_DENY),
            ..Read::by(&DECISION_DENY_OR_DEPRECATE)
        },
        ("deprecate", []) => Read::by(&DECISION_DENY_OR_DEPRECATE),
        ("amendment", []) => Read::by(&AMENDMENT),
        ("retire", []) => Read::by(&DECISION_RETIRE),
        ("revocation", []) => Read::by(&REVOCATION),
        ("same_meaning_doc", []) => Read::by(&SAME_MEANING),
        ("same_meaning_artifact", []) => Read {
            narrowed: Some(&SAME_MEANING_ARTIFACT),
            ..Read::by(&SAME_MEANING)
        },
        ("moved", []) => Read::by(&MOVED),
        ("exempt_doc" | "exempt_artifact", []) => Read::by(&EXEMPT),
        ("reinterpreted", []) => Read::by(&REINTERPRETED),
        ("reinterpreted_hashes", []) => Read::by(&REINTERPRETED_HASHES),
        ("approve", ["frame", "0"]) => Read::by(&FRAME_PIN),
        ("approve", ["frame", "0", "key"]) => Read::by(&PIN_KEY),
        ("approve", ["frame", "0", "key", "form"]) => Read::by(&KEY_PREFIXED),
        ("approve", ["frame", "0", "key", "form", "tail"]) => Read::by(&TAIL),
        ("approve", ["artifacts", "0"]) => Read::by(&ARTIFACT_PIN_SPACED),
        ("approve", ["artifacts", "0", "compare"]) => Read::by(&COMPARE),
        ("approve", ["artifacts", "0", "interpretation"]) => Read::by(&VERSIONS),
        ("retire", ["seen"]) => Read::by(&SEEN),
        ("same_meaning_doc", ["subject"]) => Read::by(&SUBJECT_DOC),
        ("same_meaning_artifact", ["subject"]) => Read::by(&SUBJECT_ARTIFACT_SPACED),
        ("exempt_artifact", ["subject"]) => Read::by(&EXEMPT_SUBJECT_SPACED),
        ("reinterpreted", ["pins", "0"]) => Read::by(&PIN_OWN),
        ("reinterpreted", ["pins", "1"]) => Read::by(&PIN_UPSTREAM),
        ("reinterpreted", ["pins", "2"]) => Read::by(&PIN_ARTIFACT_SPACED),
        ("reinterpreted", ["pins", "2", "from" | "to"]) => Read::by(&VERSIONS),
        ("reinterpreted_hashes", ["pins", "0"]) => Read {
            narrowed: Some(&RAISED_ENTRY_PINNED),
            ..Read::by(&RAISED_ENTRY_SPACED)
        },
        ("reinterpreted_hashes", ["pins", "1"]) => Read {
            needs: &["hash"],
            ..Read::by(&RAISED_ENTRY_SPACED)
        },
        _ => panic!("no form reads the map at {path:?} of `{name}`"),
    }
}

/// A form of a map no example of a record takes, with the keys it needs, in the order
/// reading tells them missing, and the keys it may leave out.
struct Keys {
    form: &'static Form,
    required: &'static [&'static str],
    optional: &'static [&'static str],
}

/// The forms of an artifact named by its path alone, and of a key that is a slug.
const OTHER_FORMS: &[Keys] = &[
    Keys {
        form: &ARTIFACT_PIN_PATH,
        required: &["link", "state", "hash", "path"],
        optional: &["address", "compare", "interpretation"],
    },
    Keys {
        form: &SUBJECT_ARTIFACT_PATH,
        required: &["kind", "path"],
        optional: &[],
    },
    Keys {
        form: &EXEMPT_SUBJECT_PATH,
        required: &["path"],
        optional: &[],
    },
    Keys {
        form: &PIN_ARTIFACT_PATH,
        required: &["kind", "link", "from", "to", "path"],
        optional: &[],
    },
    Keys {
        form: &RAISED_ENTRY_PATH,
        required: &["link", "as", "path"],
        optional: &["hash", "address"],
    },
    Keys {
        form: &KEY_SLUG,
        required: &["kind", "value"],
        optional: &[],
    },
];

#[test]
fn every_form_needs_the_keys_reading_tells_missing_in_that_order_and_may_leave_out_the_rest() {
    let records = cases::forms()
        .into_iter()
        .map(|form| (form.name, &[] as &[&str], form.required, form.optional));
    let maps = cases::nested()
        .into_iter()
        .map(|keys| (keys.form, keys.path, keys.required, keys.optional));
    for (name, path, required, optional) in records.chain(maps) {
        let (needs, may) = read_of(name, path).keys();
        let optional: BTreeSet<_> = optional.iter().copied().collect();
        assert_eq!(
            needs, required,
            "the keys the map at {path:?} of `{name}` needs"
        );
        assert_eq!(
            may, optional,
            "the keys the map at {path:?} of `{name}` may leave out"
        );
    }
    for keys in OTHER_FORMS {
        let (needs, may) = Read::by(keys.form).keys();
        let optional: BTreeSet<_> = keys.optional.iter().copied().collect();
        assert_eq!(needs, keys.required);
        assert_eq!(may, optional);
    }
}

/// A record that reads, a place in it, and how the map at that place is read.
struct Place {
    record: Canon,
    path: &'static [&'static str],
    read: Read,
}

/// Every map of the examples of the records, and of records that hold the forms of a map
/// the examples do not take.
fn places() -> Vec<Place> {
    let mut places = Vec::new();
    for form in cases::forms() {
        places.push(Place {
            read: read_of(form.name, &[]),
            record: form.valid,
            path: &[],
        });
    }
    for keys in cases::nested() {
        places.push(Place {
            record: valid(keys.form),
            path: keys.path,
            read: read_of(keys.form, keys.path),
        });
    }
    let approval = valid("approve");
    let slug = map([("kind", s("slug")), ("value", s("my-key"))]);
    let artifact = map([("kind", s("artifact")), ("path", s("src/a.rs"))]);
    let versions = |space| map([("space", int(space)), ("comparison", int(1))]);
    let raised = map([
        ("kind", s("artifact")),
        ("link", s("tests")),
        ("path", s("tests/a.rs")),
        ("from", versions(1)),
        ("to", versions(2)),
    ]);
    let pinned = map([
        ("link", s("tests")),
        ("path", s("tests/a.rs")),
        ("as", s("pinned")),
    ]);
    places.extend([
        Place {
            record: set(&approval, &["artifacts"], list([path_pin()])),
            path: &["artifacts", "0"],
            read: Read::by(&ARTIFACT_PIN_PATH),
        },
        Place {
            record: set(&approval, &["artifacts"], list([absent_pin()])),
            path: &["artifacts", "0"],
            read: Read {
                narrowed: Some(&ARTIFACT_PIN_ABSENT),
                ..Read::by(&ARTIFACT_PIN_SPACED)
            },
        },
        Place {
            record: set(&approval, &["frame", "0", "key", "form"], slug),
            path: &["frame", "0", "key", "form"],
            read: Read::by(&KEY_SLUG),
        },
        Place {
            record: set(&valid("same_meaning_artifact"), &["subject"], artifact),
            path: &["subject"],
            read: Read::by(&SUBJECT_ARTIFACT_PATH),
        },
        Place {
            record: set(&valid("reinterpreted"), &["pins", "2"], raised),
            path: &["pins", "2"],
            read: Read::by(&PIN_ARTIFACT_PATH),
        },
        Place {
            record: set(&valid("reinterpreted_hashes"), &["pins", "0"], pinned),
            path: &["pins", "0"],
            read: Read {
                narrowed: Some(&RAISED_ENTRY_PINNED),
                ..Read::by(&RAISED_ENTRY_PATH)
            },
        },
    ]);
    places
}

#[test]
fn every_key_a_writer_writes_is_held_by_the_form_its_map_is_read_by() {
    for place in places() {
        let path = place.path;
        let written = Record::from_canon(&place.record)
            .unwrap_or_else(|e| panic!("the record with the map at {path:?} reads: {e}"))
            .to_canon();
        let Canon::Map(held) = get(&written, path) else {
            panic!("the record writes a map at {path:?}");
        };
        for key in held.keys() {
            assert!(
                place.read.form.holds(key),
                "the form of the map at {path:?} holds `{key}`"
            );
            assert!(
                !place.read.refuses(key),
                "the map at {path:?} may hold `{key}`"
            );
        }
    }
}

#[test]
fn a_key_a_narrowed_form_does_not_allow_is_one_its_form_may_leave_out() {
    let narrowed = [
        (&ARTIFACT_PIN_ABSENT, &ARTIFACT_PIN_SPACED),
        (&ARTIFACT_PIN_ABSENT, &ARTIFACT_PIN_PATH),
        (&SAME_MEANING_ARTIFACT, &SAME_MEANING),
        (&RAISED_ENTRY_PINNED, &RAISED_ENTRY_SPACED),
        (&RAISED_ENTRY_PINNED, &RAISED_ENTRY_PATH),
        (&DECISION_DENY, &DECISION_DENY_OR_DEPRECATE),
    ];
    for (narrowed, form) in narrowed {
        let (_, may) = Read::by(form).keys();
        for refused in narrowed.not_allowed {
            assert!(
                may.contains(refused.key),
                "a form may leave out `{}`",
                refused.key
            );
        }
    }
}
