//! Tests of the pins of artifacts, the addresses and the revision of an approval
//! (rules A2 and A5), and of reading a record of the first version back unchanged.

use std::collections::BTreeMap;

use crate::domain::canon::Canon;
use crate::domain::shelf::artifact::{
    ArtifactHash, ArtifactReading, ArtifactReadings, ContentAddress, Revision,
};
use crate::domain::shelf::fixtures_tests::{
    approve, by, docid, file_artifact, file_space, fr, jid, ledger, name, shelf, shelf_with,
    sp_testing,
};

use super::*;

fn address(text: &str) -> ContentAddress {
    ContentAddress::from_validated(text.to_owned()).unwrap()
}

fn map_of(canon: &Canon) -> &BTreeMap<String, Canon> {
    match canon {
        Canon::Map(map) => map,
        other => panic!("not a map: {other:?}"),
    }
}

/// An approval of SP-2 (on FR-1, tested by a.rs that is there and b.rs that is
/// not), with every file addressed and a revision.
fn addressed_approval() -> Record {
    let s = shelf_with(
        vec![
            fr(1, &[]),
            sp_testing(2, &["FR-1"], &["tests/a.rs", "tests/b.rs"]),
        ],
        &[("tests/a.rs", Some(ArtifactHash::of_content(b"a")))],
    );
    let l = ledger(vec![approve(&s, &ledger(vec![]), 1, 1001, 10, None)]);
    let frame = frame_approve(&s, &l, docid(2)).unwrap();
    let addresses: BTreeMap<RelPath, ContentAddress> = frame
        .files()
        .into_iter()
        .map(|f| {
            let a = address(&format!("blob-of-{}", f.as_str().replace('/', "-")));
            (f, a)
        })
        .collect();
    // What the adapter answered for the artifacts, with an address for each that is
    // there (one for b.rs too, which was pinned as absent and keeps none).
    let artifacts: ArtifactReadings = ["tests/a.rs", "tests/b.rs"]
        .into_iter()
        .map(|at| {
            let mut reading = ArtifactReading::of_bytes(b"a", &Default::default(), None);
            reading.set_address(address(&format!("blob-of-{}", at.replace('/', "-"))));
            (file_space(), name(at), reading)
        })
        .collect();
    let frame = frame.addressed(
        &addresses,
        &artifacts,
        Some(Revision::from_validated("c1".into()).unwrap()),
    );
    Record::Decision(
        Decision::approve(jid(1002), frame, None, None, by(), JudgedAt::new(20), None).unwrap(),
    )
}

/// A record of the first version, as it is written in a file: no `artifacts`, no
/// `seen_address`, no `revision`, and a pin with no `address`.
fn first_version_approval() -> Canon {
    let pin = Canon::map([
        ("link", Canon::str("grounds")),
        ("target", Canon::str(docid(1).to_string())),
        (
            "key",
            Canon::map([
                ("book", Canon::str("finding")),
                (
                    "form",
                    Canon::map([
                        ("kind", Canon::str("prefixed")),
                        ("prefix", Canon::str("FR")),
                        (
                            "tail",
                            Canon::map([
                                ("kind", Canon::str("number")),
                                ("value", Canon::str("1")),
                            ]),
                        ),
                    ]),
                ),
            ]),
        ),
        (
            "hash",
            Canon::str("sha256:0000000000000000000000000000000000000000000000000000000000000001"),
        ),
    ]);
    Canon::map([
        ("v", Canon::Int(1)),
        ("kind", Canon::str("decision")),
        ("verb", Canon::str("approve")),
        ("id", Canon::str(jid(1001).to_string())),
        ("subject", Canon::str(docid(2).to_string())),
        ("actor", Canon::str("tester")),
        ("at", Canon::Int(10)),
        ("reason", Canon::Null),
        (
            "seen",
            Canon::str("sha256:0000000000000000000000000000000000000000000000000000000000000002"),
        ),
        ("frame", Canon::list([pin])),
        ("expires", Canon::Null),
    ])
}

/// A pin of the frame of an approval of a released version: of the decision
/// `DEC-<number>`, by the link `checks`.
fn released_dec_pin(address: &str, hash: &str, number: &str, target: &str) -> Canon {
    Canon::map([
        ("address", Canon::str(address)),
        ("hash", Canon::str(hash)),
        (
            "key",
            Canon::map([
                ("book", Canon::str("decision")),
                (
                    "form",
                    Canon::map([
                        ("kind", Canon::str("prefixed")),
                        ("prefix", Canon::str("DEC")),
                        (
                            "tail",
                            Canon::map([
                                ("kind", Canon::str("number")),
                                ("value", Canon::str(number)),
                            ]),
                        ),
                    ]),
                ),
            ]),
        ),
        ("link", Canon::str("checks")),
        ("target", Canon::str(target)),
    ])
}

/// A pin of a file of an approval of a released version, compared by lines with
/// `//` left out: in the form before spaces (`path`) or in the spaced one (`space`
/// and `name`).
fn released_file_pin(address: &str, hash: &str, name_key: &str, name: &str) -> Canon {
    let compare = Canon::map([
        ("ignore", Canon::list([Canon::str("//")])),
        ("kind", Canon::str("lines")),
    ]);
    let mut entries = vec![
        ("address", Canon::str(address)),
        ("compare", compare),
        ("hash", Canon::str(hash)),
        ("link", Canon::str("tests")),
        ("state", Canon::str("present")),
    ];
    if name_key == "path" {
        entries.push(("path", Canon::str(name)));
    } else {
        entries.push(("name", Canon::str(name)));
        entries.push(("space", Canon::str("file")));
    }
    Canon::map(entries)
}

/// Records of this repository's own ledger as they were at the tags v0.1.0 and
/// v0.2.0, but for the actor, one of each kind and form there, the smallest; each
/// named by its tag and its file under `.whyshelf/ledger`. The same records, as the files hold them, are
/// read by the ledger of the infrastructure.
fn released_records() -> Vec<(&'static str, Canon)> {
    vec![
        // v0.1.0, 01a1c3ab-b4ed-73a3-b256-57a0410ebfa4.json: an approval of no frame.
        (
            "v0.1.0 approve",
            Canon::map([
                ("actor", Canon::str("A Maintainer")),
                ("at", Canon::Int(1_794_284_172_507)),
                ("expires", Canon::Null),
                ("frame", Canon::List(Vec::new())),
                ("id", Canon::str("01a1c3ab-b4ed-73a3-b256-57a0410ebfa4")),
                ("kind", Canon::str("decision")),
                (
                    "reason",
                    Canon::str("First decisions of whyshelf's own requirements, kept in the repo."),
                ),
                (
                    "seen",
                    Canon::str(
                        "sha256:923dcd6d7517e77750bd2d9a4bec0e40b52029d52b169932ec2d9fd5709cf308",
                    ),
                ),
                (
                    "subject",
                    Canon::str("01a1c332-342c-7260-9bfe-75a7d05fe5aa"),
                ),
                ("v", Canon::Int(1)),
                ("verb", Canon::str("approve")),
            ]),
        ),
        // v0.1.0, 01a1c568-14a7-7387-b161-181cf26f796d.json: a deprecation.
        (
            "v0.1.0 deprecate",
            Canon::map([
                ("actor", Canon::str("A Maintainer")),
                ("at", Canon::Int(1_794_313_294_995)),
                ("id", Canon::str("01a1c568-14a7-7387-b161-181cf26f796d")),
                ("kind", Canon::str("decision")),
                (
                    "reason",
                    Canon::str("Split into DEC-34 and DEC-35, one rule each (#30)"),
                ),
                (
                    "seen",
                    Canon::str(
                        "sha256:641f5c05a7e145247080920deb93e9144c6d7f9513cf9f17ba699fd8e3f2ba36",
                    ),
                ),
                (
                    "subject",
                    Canon::str("01a1c4ba-1504-776c-973e-60e3911490da"),
                ),
                ("v", Canon::Int(1)),
                ("verb", Canon::str("deprecate")),
            ]),
        ),
        // v0.1.0, 01a1c43e-b621-71b5-a88d-d335a045307b.json: the same meaning of a
        // file, named by `path`.
        (
            "v0.1.0 same_meaning path",
            Canon::map([
                ("actor", Canon::str("A Maintainer")),
                ("at", Canon::Int(1_794_293_806_607)),
                (
                    "from",
                    Canon::list([Canon::str(
                        "sha256:4df59e31254091f5f8586bc0d926dc284a681cf204e473edf08c7547cef56e97",
                    )]),
                ),
                ("id", Canon::str("01a1c43e-b621-71b5-a88d-d335a045307b")),
                ("kind", Canon::str("same_meaning")),
                (
                    "reason",
                    Canon::str(
                        "A match arm of a test helper also names the new kind of record; what the tests check is unchanged",
                    ),
                ),
                (
                    "subject",
                    Canon::map([
                        ("kind", Canon::str("artifact")),
                        (
                            "path",
                            Canon::str("crates/whyshelf-core/src/app/shelf/artifact_tests.rs"),
                        ),
                    ]),
                ),
                (
                    "to",
                    Canon::str(
                        "sha256:fd77bd033d5b7b6650f844ac08d7207dfed5d7e4eb6f7b0a79d232c5579897cc",
                    ),
                ),
                ("v", Canon::Int(1)),
            ]),
        ),
        // v0.1.0, 01a1c4cb-ce2b-7120-99e6-86600c40b747.json: an approval that pins a
        // file by `path`.
        (
            "v0.1.0 approve path pin",
            Canon::map([
                ("actor", Canon::str("A Maintainer")),
                (
                    "artifacts",
                    Canon::list([released_file_pin(
                        "fb5d348ec63da10c858dfc33c6613ab174bf2972",
                        "sha256:8933bae4f557ee88e3bebc58cf33cd0256916b048e0f40a67056055e3cb59b96",
                        "path",
                        "crates/whyshelf-core/tests/architecture.rs",
                    )]),
                ),
                ("at", Canon::Int(1_794_303_051_580)),
                ("expires", Canon::Null),
                (
                    "frame",
                    Canon::list([released_dec_pin(
                        "5edc41db98e0c4cc578c9cedb438a41761e27bf3",
                        "sha256:d45c66e275347ed5324362e6c7c3dc4fb996d7eff1f733e376cba2412b0d3968",
                        "22",
                        "01a1c4ba-155d-70fa-a267-9044c79b42b7",
                    )]),
                ),
                ("id", Canon::str("01a1c4cb-ce2b-7120-99e6-86600c40b747")),
                ("kind", Canon::str("decision")),
                (
                    "reason",
                    Canon::str(
                        "Corrected to what the code does after an independent review of the books; the tests the verifications link were added or extended; just check green",
                    ),
                ),
                (
                    "revision",
                    Canon::str("18e7dd8a358adf08304029589fea61bafcf667d4"),
                ),
                (
                    "seen",
                    Canon::str(
                        "sha256:5500a43d22b6d47a5b328e9a6738b1cbae00244d74520ea548c452b666dc21a0",
                    ),
                ),
                (
                    "seen_address",
                    Canon::str("3a8e55a1f5de7df17e480ead442500bcdfde6e52"),
                ),
                (
                    "subject",
                    Canon::str("01a1c4ba-1c7a-7445-809d-046cf7ef0267"),
                ),
                ("v", Canon::Int(1)),
                ("verb", Canon::str("approve")),
            ]),
        ),
        // v0.1.0, 01a1c69a-2680-743e-a25b-1c550c7f2b22.json: an approval that pins a
        // file by `space` and `name`.
        (
            "v0.1.0 approve spaced pin",
            Canon::map([
                ("actor", Canon::str("A Maintainer")),
                (
                    "artifacts",
                    Canon::list([released_file_pin(
                        "7c6852bdc83da8ae463d8f1c1ae1c9872182beb0",
                        "sha256:7592ec6ce2c729c0508a4355a5a396159c848b21baed990911634a7fa34937b2",
                        "name",
                        "crates/whyshelf-cli/tests/command_line.rs",
                    )]),
                ),
                ("at", Canon::Int(1_794_333_352_480)),
                ("expires", Canon::Null),
                (
                    "frame",
                    Canon::list([released_dec_pin(
                        "bac0999d408e1c279c43992dc2812b698e24ee5e",
                        "sha256:44384a821945e1074a5299e54915512c9d2efa8056b2084c043799d3730012e8",
                        "47",
                        "01a1c64b-b4b9-723c-b0d7-3a6afd9617d3",
                    )]),
                ),
                ("id", Canon::str("01a1c69a-2680-743e-a25b-1c550c7f2b22")),
                ("kind", Canon::str("decision")),
                (
                    "reason",
                    Canon::str(
                        "Restated for the strength of cover and shared tests changed for #49; checked by a blind review",
                    ),
                ),
                (
                    "revision",
                    Canon::str("18b77b51c1ecaccbefc3eddb6e377e0f88b6862d"),
                ),
                (
                    "seen",
                    Canon::str(
                        "sha256:369627b5475f54d9bd6245ab57dd846c31e7c93140b274895ccd16a21b36e69d",
                    ),
                ),
                (
                    "seen_address",
                    Canon::str("87a623d701aae83ef2376f453517d3817fc402aa"),
                ),
                (
                    "subject",
                    Canon::str("01a1c64b-b9cd-7146-b41d-df0d32fecbb3"),
                ),
                ("v", Canon::Int(1)),
                ("verb", Canon::str("approve")),
            ]),
        ),
        // v0.2.0, 01a210e5-29be-766d-9cc7-60d9c02205c7.json: an approval of no frame,
        // with a revision and the address of what was seen.
        (
            "v0.2.0 approve",
            Canon::map([
                ("actor", Canon::str("A Maintainer")),
                ("at", Canon::Int(1_795_579_780_085)),
                ("expires", Canon::Null),
                ("frame", Canon::List(Vec::new())),
                ("id", Canon::str("01a210e5-29be-766d-9cc7-60d9c02205c7")),
                ("kind", Canon::str("decision")),
                (
                    "reason",
                    Canon::str(
                        "#120 stage R, batch over the core domain: the findings of the batch, measured on its branch",
                    ),
                ),
                (
                    "revision",
                    Canon::str("ee3f8544e23d045665d55f4caa525897016356d5"),
                ),
                (
                    "seen",
                    Canon::str(
                        "sha256:c7af556be38585b1d6f750ed5e7f03f1ec7f87da78bb40c7ec8a864fb25f0845",
                    ),
                ),
                (
                    "seen_address",
                    Canon::str("3421f3de0b0c3a0d7a4d602f92b7c68ce4bcd37e"),
                ),
                (
                    "subject",
                    Canon::str("01a210e4-99ef-744d-8c70-4aa0f9c604e3"),
                ),
                ("v", Canon::Int(1)),
                ("verb", Canon::str("approve")),
            ]),
        ),
        // v0.2.0, 01a1f672-3b74-71c1-a9e4-0b07444af6ba.json: the same meaning of a
        // file, named by `space` and `name`.
        (
            "v0.2.0 same_meaning spaced",
            Canon::map([
                ("actor", Canon::str("A Maintainer")),
                ("at", Canon::Int(1_795_136_043_828)),
                (
                    "from",
                    Canon::list([Canon::str(
                        "sha256:2076f40100fafda92b60cfe104fd9eb545ea8e7c85b92a2d24e183b3545e465d",
                    )]),
                ),
                ("id", Canon::str("01a1f672-3b74-71c1-a9e4-0b07444af6ba")),
                ("kind", Canon::str("same_meaning")),
                (
                    "reason",
                    Canon::str(
                        "The split of #107 moved the answer types of output.rs into child modules unchanged (their fields, order and docs); schemas, versioned, FORMAT_VERSION and the inline test stay in output.rs, byte for byte the same",
                    ),
                ),
                (
                    "subject",
                    Canon::map([
                        ("kind", Canon::str("artifact")),
                        (
                            "name",
                            Canon::str("crates/whyshelf-cli/src/books/output.rs"),
                        ),
                        ("space", Canon::str("file")),
                    ]),
                ),
                (
                    "to",
                    Canon::str(
                        "sha256:5d2105fb35ac9ee9a940a6cde1eb7585735ed9111b069c5b650ff2f10e30ce41",
                    ),
                ),
                ("v", Canon::Int(1)),
            ]),
        ),
        // v0.2.0, 01a210e4-3128-734d-8b26-14319701cb75.json: an exemption.
        (
            "v0.2.0 exempt",
            Canon::map([
                ("actor", Canon::str("A Maintainer")),
                ("at", Canon::Int(1_795_579_714_346)),
                ("book", Canon::str("verification")),
                ("id", Canon::str("01a210e4-3128-734d-8b26-14319701cb75")),
                ("kind", Canon::str("exempt")),
                ("link", Canon::str("cases")),
                (
                    "reason",
                    Canon::str(
                        "These source files of the core domain hold no test: rust-test cannot list them whole only for the derive of thiserror's Error, and no verification names them as evidence of their own; the exemption stands only while no test is found in them (DEC-112)",
                    ),
                ),
                (
                    "subject",
                    Canon::map([
                        (
                            "name",
                            Canon::str("crates/whyshelf-core/src/domain/error.rs"),
                        ),
                        ("space", Canon::str("file")),
                    ]),
                ),
                ("v", Canon::Int(1)),
            ]),
        ),
        // v0.2.0, 01a2108b-9867-73b8-8f53-2041101ada8f.json: an approval that pins a
        // test of the space `rust-test`, with no comparison and no address.
        (
            "v0.2.0 approve rust-test pin",
            Canon::map([
                ("actor", Canon::str("A Maintainer")),
                (
                    "artifacts",
                    Canon::list([Canon::map([
                        (
                            "hash",
                            Canon::str(
                                "sha256:cadb2a8f483f35def74de63b56f01fcd88b66675389a165b06777693a0232107",
                            ),
                        ),
                        ("link", Canon::str("cases")),
                        (
                            "name",
                            Canon::str(
                                "crates/whyshelf-cli/tests/repository_ledger.rs::the_repository_s_ledger_reads_with_no_unreadable_record_and_no_problem",
                            ),
                        ),
                        ("space", Canon::str("rust-test")),
                        ("state", Canon::str("present")),
                    ])]),
                ),
                ("at", Canon::Int(1_795_573_898_337)),
                ("expires", Canon::Null),
                (
                    "frame",
                    Canon::list([released_dec_pin(
                        "e4894a2b3e0e23aa63e7a3936ccc1ddaf023bd48",
                        "sha256:728a8801003dacb50886f495ac9a9d364b391f894c9a8a5f95e67250e8a23e73",
                        "46",
                        "01a1c60b-bf0d-70d9-a6b0-d454e6662c4d",
                    )]),
                ),
                ("id", Canon::str("01a2108b-9867-73b8-8f53-2041101ada8f")),
                ("kind", Canon::str("decision")),
                (
                    "reason",
                    Canon::str(
                        "#120 stage R, batch over the end-to-end tests: the test files named whole under tests are named instead by their tests under cases, each test where the body says what it shows, the shared helper named whole where a file uses it; blind review by Opus (from the issue and the change only) read each test against the body; no must-fix, its points fixed",
                    ),
                ),
                (
                    "revision",
                    Canon::str("5080ddd16f0d664881ac84c24cbaf2c5bc3c8cc5"),
                ),
                (
                    "seen",
                    Canon::str(
                        "sha256:0c7448460969b5289f1bf1e6a8b0b35790bbecc2c8d6e7df32c4f67b23e7fe6c",
                    ),
                ),
                (
                    "seen_address",
                    Canon::str("aed7f7e6478bd438a049030acdf69b1dfeff321f"),
                ),
                (
                    "subject",
                    Canon::str("01a1c765-2707-72a5-97a0-25758305061d"),
                ),
                ("v", Canon::Int(1)),
                ("verb", Canon::str("approve")),
            ]),
        ),
    ]
}

#[test]
fn records_written_by_v0_1_0_and_v0_2_0_read_back_in_their_form() {
    for (what, canon) in released_records() {
        let record = Record::from_canon(&canon).unwrap_or_else(|form| panic!("{what}: {form:?}"));
        // Written again, it is the form it was stored in, so its hash is unchanged.
        assert_eq!(record.to_canon(), canon, "{what}");
        assert_eq!(
            record.hash(),
            RecordHash(ContentHash::of(HashKind::ShelfJudgement, &canon)),
            "{what}"
        );
    }
}

#[test]
fn a_record_of_the_first_version_reads_back_unchanged() {
    let golden = first_version_approval();
    let record = Record::from_canon(&golden).unwrap();
    // Written again, it is the same form, so its hash (and every conflict check on
    // it) is what it was.
    assert_eq!(record.to_canon(), golden);
    let Record::Decision(decision) = &record else {
        panic!("a decision");
    };
    let DecisionVerb::Approve {
        frame,
        artifacts,
        seen_address,
        revision,
        ..
    } = decision.verb()
    else {
        panic!("an approval");
    };
    assert!(artifacts.is_empty());
    assert_eq!(*seen_address, None);
    assert_eq!(*revision, None);
    assert!(frame.iter().all(|pin| pin.address().is_none()));
}

#[test]
fn an_approval_without_artifacts_or_addresses_has_the_first_form() {
    // A project that declares no rule of who may decide names no book.
    let s = shelf(vec![fr(1, &[])]);
    let canon = approve(&s, &ledger(vec![]), 1, 1001, 10, None).to_canon();
    let keys: Vec<&str> = map_of(&canon).keys().map(String::as_str).collect();
    assert_eq!(
        keys,
        [
            "actor", "at", "expires", "frame", "id", "kind", "reason", "seen", "subject", "v",
            "verb"
        ]
    );
}

#[test]
fn an_approval_pins_every_artifact_of_a_depends_link_present_or_not() {
    let record = addressed_approval();
    let Record::Decision(decision) = &record else {
        panic!("a decision");
    };
    let DecisionVerb::Approve {
        frame,
        artifacts,
        seen_address,
        revision,
        ..
    } = decision.verb()
    else {
        panic!("an approval");
    };
    let pins: Vec<(&str, bool, bool)> = artifacts
        .iter()
        .map(|p| {
            (
                p.name().as_str(),
                matches!(p.seen(), PinnedArtifact::Present { .. }),
                p.seen().address().is_some(),
            )
        })
        .collect();
    assert_eq!(
        pins,
        [("tests/a.rs", true, true), ("tests/b.rs", false, false)]
    );
    assert_eq!(*seen_address, Some(address("blob-of-specs-sp-2.md")));
    assert_eq!(
        frame.iter().next().and_then(FramePin::address),
        Some(&address("blob-of-findings-fr-1.md"))
    );
    assert_eq!(revision.as_ref().map(Revision::as_str), Some("c1"));
}

#[test]
fn an_approval_with_artifacts_and_addresses_survives_its_canonical_form() {
    let record = addressed_approval();
    let canon = record.to_canon();
    let map = map_of(&canon);
    assert!(matches!(map.get("artifacts"), Some(Canon::List(items)) if items.len() == 2));
    assert_eq!(map.get("revision"), Some(&Canon::str("c1")));
    assert!(map.contains_key("seen_address"));
    let back = Record::from_canon(&canon).unwrap();
    assert_eq!(back, record);
    assert_eq!(back.hash(), record.hash());
}

#[test]
fn an_absent_artifact_with_an_address_is_refused() {
    let mut canon = addressed_approval().to_canon();
    let Canon::Map(map) = &mut canon else {
        panic!("a map");
    };
    let Some(Canon::List(items)) = map.get_mut("artifacts") else {
        panic!("artifacts");
    };
    let absent = items
        .iter_mut()
        .find(|i| map_of(i).get("state") == Some(&Canon::str("absent")))
        .unwrap();
    if let Canon::Map(pin) = absent {
        pin.insert("address".to_owned(), Canon::str("x"));
    }
    assert!(Record::from_canon(&canon).is_err());
}

#[test]
fn an_address_that_is_no_opaque_value_is_refused() {
    let mut canon = addressed_approval().to_canon();
    if let Canon::Map(map) = &mut canon {
        map.insert("revision".to_owned(), Canon::str("a b"));
    }
    assert!(matches!(
        Record::from_canon(&canon),
        Err(RecordForm::Broken(RecordProblem::BadOpaque { key, .. })) if key == "revision"
    ));
}

#[test]
fn a_frame_that_pins_one_path_of_one_link_twice_is_refused() {
    let mut canon = addressed_approval().to_canon();
    if let Canon::Map(map) = &mut canon
        && let Some(Canon::List(items)) = map.get_mut("artifacts")
    {
        // The present pin again, said to be absent.
        let mut twin = items[0].clone();
        if let Canon::Map(pin) = &mut twin {
            pin.insert("state".to_owned(), Canon::str("absent"));
            pin.insert("hash".to_owned(), Canon::Null);
            pin.remove("address");
        }
        items.push(twin);
    }
    assert!(matches!(
        Record::from_canon(&canon),
        Err(RecordForm::Broken(RecordProblem::Invariant(
            DecisionProblem::ArtifactPinsTwice { artifact, .. }
        ))) if artifact == file_artifact("tests/a.rs")
    ));
}

/// The pin of `tests/a.rs` in an approval, as a record of this version writes it.
fn pin_of_a(canon: &Canon) -> BTreeMap<String, Canon> {
    let Some(Canon::List(items)) = map_of(canon).get("artifacts") else {
        panic!("artifacts");
    };
    items
        .iter()
        .map(|i| map_of(i).clone())
        .find(|m| m.get("name") == Some(&Canon::str("tests/a.rs")))
        .expect("the pin of tests/a.rs")
}

#[test]
fn a_new_pin_writes_its_space_and_its_name() {
    let canon = addressed_approval().to_canon();
    let pin = pin_of_a(&canon);
    assert_eq!(pin.get("space"), Some(&Canon::str("file")));
    assert_eq!(pin.get("name"), Some(&Canon::str("tests/a.rs")));
    assert!(!pin.contains_key("path"));
}

#[test]
fn a_stored_pin_without_a_space_reads_as_a_file_and_its_record_is_unchanged() {
    // The record as one written before spaces existed: `path` in place of `space`
    // and `name`.
    let mut stored = addressed_approval().to_canon();
    if let Canon::Map(map) = &mut stored
        && let Some(Canon::List(items)) = map.get_mut("artifacts")
    {
        for item in items {
            if let Canon::Map(pin) = item {
                pin.remove("space");
                let name = pin.remove("name").expect("a name");
                pin.insert("path".to_owned(), name);
            }
        }
    }
    let record = Record::from_canon(&stored).unwrap();
    let Record::Decision(decision) = &record else {
        panic!("a decision");
    };
    let DecisionVerb::Approve { artifacts, .. } = decision.verb() else {
        panic!("an approval");
    };
    let read: Vec<ArtifactKey> = artifacts.iter().map(|p| p.artifact().clone()).collect();
    assert_eq!(
        read,
        [file_artifact("tests/a.rs"), file_artifact("tests/b.rs")]
    );
    // Written again, it is the form it was stored in, and so its hash.
    assert_eq!(record.to_canon(), stored);
    assert_eq!(
        record.hash(),
        RecordHash(ContentHash::of(HashKind::ShelfJudgement, &stored))
    );
    // And it means what the record of this version means.
    let now = addressed_approval();
    let Record::Decision(made) = &now else {
        panic!("a decision");
    };
    let DecisionVerb::Approve {
        artifacts: made, ..
    } = made.verb()
    else {
        panic!("an approval");
    };
    assert!(
        artifacts
            .iter()
            .zip(made)
            .all(|(a, b)| a.artifact() == b.artifact()
                && a.seen() == b.seen()
                && a.comparison() == b.comparison())
    );
}

#[test]
fn a_pin_with_both_forms_or_neither_is_refused() {
    let mut both = addressed_approval().to_canon();
    let mut neither = both.clone();
    for (canon, edit) in [(&mut both, true), (&mut neither, false)] {
        if let Canon::Map(map) = canon
            && let Some(Canon::List(items)) = map.get_mut("artifacts")
            && let Some(Canon::Map(pin)) = items.first_mut()
        {
            if edit {
                pin.insert("path".to_owned(), Canon::str("tests/a.rs"));
            } else {
                pin.remove("space");
                pin.remove("name");
            }
        }
    }
    // `path` beside `space` and `name` is a key the spaced form does not know.
    assert!(matches!(
        Record::from_canon(&both),
        Err(RecordForm::Newer(RecordProblem::UnknownKey { key })) if key == "path"
    ));
    assert!(matches!(
        Record::from_canon(&neither),
        Err(RecordForm::Broken(RecordProblem::MissingKey { .. }))
    ));
}

#[test]
fn a_pin_of_a_space_that_is_no_space_is_refused() {
    let mut canon = addressed_approval().to_canon();
    if let Canon::Map(map) = &mut canon
        && let Some(Canon::List(items)) = map.get_mut("artifacts")
        && let Some(Canon::Map(pin)) = items.first_mut()
    {
        pin.insert("space".to_owned(), Canon::str("File"));
    }
    assert!(matches!(
        Record::from_canon(&canon),
        Err(RecordForm::Broken(RecordProblem::BadSpace(_)))
    ));
}

#[test]
fn an_artifact_that_is_not_there_is_pinned_and_refuses_nothing() {
    // Rule A2: no file is a fact an approval stands on; it is not an upstream that
    // does not stand.
    let s = shelf_with(
        vec![fr(1, &[]), sp_testing(2, &[], &["tests/none.rs"])],
        &[],
    );
    let frame = frame_approve(&s, &ledger(vec![]), docid(2)).unwrap();
    assert!(matches!(
        frame.artifacts().iter().next().map(ArtifactPin::seen),
        Some(PinnedArtifact::Absent)
    ));
}
