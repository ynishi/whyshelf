//! Tests of the ranking of `related` ([`rank`]): which documents are candidates, what a
//! query of a document and of a draft holds, the words of a text, the weights, the
//! order, and the arithmetic of integers, with values worked out by hand.

use std::collections::BTreeMap;

use crate::domain::id::DocId;
use crate::domain::nonempty::NonBlank;

use super::artifact::{ArtifactKey, Space};
use super::build::{DocReading, RawValue, Shelf};
use super::doc::WordMiss;
use super::fixtures_tests::{
    admitted, approve, approve_as, asking, decls, deny, deprecate, docid, fr, fr_titled, ledger,
    list, name, reading, retire, ruled_shelf, shelf, shelf_of, sp_testing, spaces, text,
};
use super::freshness::{FreshnessLevel, Standing, StandingKind, assess_unasked};
use super::ledger::{JudgedAt, Ledger, Record};
use super::related::{
    Asked, Corpus, NoText, Ranking, Related, RelatedQuery, TagMiss, is_candidate, ln_q16, log2_q16,
    rank,
};
use super::schema::{
    BuiltinPresets, Cardinality, CheckDecl, FieldEntryDecl, FieldPresence, FieldTypeDecl,
    LinkEntryDecl, LinkTargetDecl, Propagation, Schema, ShelfDecl, UnmetDecl, VocabularyDecl,
};
use super::tags_fixtures_tests::{about, fr_about, tagged_shelf, topics};

/// The standing of every document of `shelf` under `ledger`, judged at time 100.
fn standings(shelf: &Shelf, ledger: &Ledger) -> BTreeMap<DocId, Standing> {
    assess_unasked(shelf, ledger, JudgedAt::new(100))
        .standings()
        .clone()
}

/// The approvals of each of `subjects`, at time 10, each on its own frame (no subject
/// links another).
fn approvals(shelf: &Shelf, subjects: &[u128]) -> Vec<Record> {
    let none = ledger(Vec::new());
    subjects
        .iter()
        .map(|n| approve(shelf, &none, *n, 1000 + *n, 10, None))
        .collect()
}

/// The ranking of `query` on `shelf`, every one of `approved` approved.
fn ranked(shelf: &Shelf, approved: &[u128], query: &RelatedQuery) -> Ranking {
    let decided = ledger(approvals(shelf, approved));
    rank(shelf, &standings(shelf, &decided), query)
}

/// The query of the document `n`.
fn of_doc(shelf: &Shelf, n: u128) -> RelatedQuery {
    RelatedQuery::of_doc(shelf, docid(n)).unwrap()
}

/// The query of a draft of `text` alone.
fn draft(shelf: &Shelf, text: &str) -> RelatedQuery {
    RelatedQuery::draft(shelf, text, &[], &[]).unwrap()
}

/// The documents of a ranking, in order.
fn ids(ranking: &Ranking) -> Vec<DocId> {
    ranking.related().iter().map(Related::id).collect()
}

/// The words a candidate shares, as text.
fn words(related: &Related) -> Vec<&str> {
    related.words().iter().map(String::as_str).collect()
}

/// The tags a candidate shares, as (vocabulary, word).
fn tags(related: &Related) -> Vec<(&str, &str)> {
    related
        .tags()
        .iter()
        .map(|tag| (tag.vocabulary().as_str(), tag.word().as_str()))
        .collect()
}

fn word(text: &str) -> NonBlank {
    NonBlank::new(text).unwrap()
}

/// A candidate as the golden test of the words reads it: the document, its three
/// cosines (words, tags, artifacts) and the words it shares.
type Worded<'a> = (DocId, (u16, u16, u16), Vec<&'a str>);

#[test]
fn only_documents_an_approval_stands_about_are_candidates_and_never_the_one_asked() {
    // Every document holds `gate` but FR-8, so `gate` weighs something.
    let readings = |seventh: DocReading| {
        vec![
            fr_about(1, &["gate"]),
            fr_about(2, &["gate"]),
            fr_about(3, &["gate"]),
            fr_about(4, &["gate"]),
            fr_about(5, &["gate"]),
            fr_about(6, &["gate"]),
            seventh,
            fr_about(8, &["ledger"]),
        ]
    };
    let before = tagged_shelf(readings(fr_about(7, &["gate"])));
    let mut records = approvals(&before, &[1, 2, 7, 8]);
    // FR-3 stays pending; FR-4 is denied, FR-5 deprecated, FR-6 retired.
    records.push(deny(&before, 4, 2004, 20));
    records.push(deprecate(&before, 5, 2005, 20));
    records.push(retire(&before, 6, 2006, 20));
    let decided = ledger(records);
    // FR-7 is edited after its approval, which stands, stale.
    let edited = reading(
        "findings/fr-7.md",
        7,
        "FR-7",
        &[("title", text("edited")), ("about", list(&["gate"]))],
    );
    let after = tagged_shelf(readings(edited));
    let standings = standings(&after, &decided);
    assert_eq!(
        standings[&docid(7)].kind(),
        StandingKind::Approved(FreshnessLevel::Stale)
    );
    for (n, candidate) in [
        (2, true),
        (3, false),
        (4, false),
        (5, false),
        (6, false),
        (7, true),
    ] {
        assert_eq!(is_candidate(&standings[&docid(n)]), candidate, "FR-{n}");
    }

    let ranking = rank(&after, &standings, &of_doc(&after, 1));
    // Both share the one tag alone, so they tie, and the key orders them.
    assert_eq!(ids(&ranking), [docid(2), docid(7)]);
}

#[test]
fn an_approval_that_awaits_other_names_is_a_candidate() {
    let shelf = ruled_shelf(
        asking(2, None),
        vec![
            fr_titled(1, "alpha", &[]),
            fr_titled(2, "alpha", &[]),
            fr_titled(3, "beta", &[]),
        ],
    );
    let none = admitted(&shelf, Vec::new());
    let records = (1..=3)
        .map(|n| approve_as(&shelf, &none, n, 1000 + n, ("ana", 10, None)))
        .collect();
    let decided = admitted(&shelf, records);
    let standings = standings(&shelf, &decided);
    assert_eq!(
        standings[&docid(2)].kind(),
        StandingKind::Approved(FreshnessLevel::Awaiting)
    );

    let ranking = rank(&shelf, &standings, &of_doc(&shelf, 1));
    assert_eq!(ids(&ranking), [docid(2)]);
}

#[test]
fn a_document_with_no_text_is_no_query() {
    // FR-2 has no title, which its book requires: it is not valid.
    let shelf = shelf(vec![
        fr(1, &[]),
        reading("findings/fr-2.md", 2, "FR-2", &[]),
    ]);
    assert!(RelatedQuery::of_doc(&shelf, docid(1)).is_ok());
    assert_eq!(RelatedQuery::of_doc(&shelf, docid(2)), Err(NoText));
    // No file holds FR-9.
    assert_eq!(RelatedQuery::of_doc(&shelf, docid(9)), Err(NoText));
    assert_eq!(of_doc(&shelf, 1).asked(), Asked::Doc(docid(1)));
}

#[test]
fn what_every_member_has_weighs_nothing_and_is_no_reason() {
    // Two members both hold `gate` and the word `body`: every one, so nothing is shared.
    let both = tagged_shelf(vec![fr_about(1, &["gate"]), fr_about(2, &["gate"])]);
    assert!(
        ranked(&both, &[1, 2], &of_doc(&both, 1))
            .related()
            .is_empty()
    );

    // `gate` is every member's, `ledger` two of three: FR-2 is listed for `ledger`
    // alone, and FR-3, which shares `gate` alone, is not listed.
    let three = tagged_shelf(vec![
        fr_about(1, &["gate", "ledger"]),
        fr_about(2, &["gate", "ledger"]),
        fr_about(3, &["gate"]),
    ]);
    let ranking = ranked(&three, &[1, 2, 3], &of_doc(&three, 1));
    assert_eq!(ids(&ranking), [docid(2)]);
    assert_eq!(tags(&ranking.related()[0]), [("topics", "ledger")]);
    assert!(ranking.related()[0].words().is_empty());
}

#[test]
fn the_text_of_a_document_is_its_body_and_its_fields_of_text() {
    // `note` is text, `tags` a list of texts; `level` an enum, `count` a whole number
    // and `flag` a truth value, none of which is text.
    let shelf = shelf(vec![
        reading(
            "findings/fr-1.md",
            1,
            "FR-1",
            &[
                ("title", text("t")),
                ("note", text("alpha")),
                ("tags", list(&["beta"])),
                ("level", text("low")),
                ("count", RawValue::Integer(42)),
                ("flag", RawValue::Bool(true)),
            ],
        ),
        fr_titled(2, "zeta", &[]),
    ]);
    let ranking = ranked(&shelf, &[1, 2], &draft(&shelf, "alpha beta low 42 true"));
    assert_eq!(ids(&ranking), [docid(1)]);
    assert_eq!(words(&ranking.related()[0]), ["alpha", "beta"]);
}

#[test]
fn words_are_cut_at_what_is_no_letter_or_digit_and_lowered_and_one_character_is_dropped() {
    let shelf = shelf(vec![
        fr_titled(1, "Gate-keeper, x 42 Ünïcode ÉCOLE", &[]),
        fr_titled(2, "other", &[]),
    ]);
    let ranking = ranked(
        &shelf,
        &[1, 2],
        &draft(&shelf, "gate KEEPER/42 ünïcode école x"),
    );
    assert_eq!(ids(&ranking), [docid(1)]);
    // Each held by two of the three members, so in their order; `x` is dropped.
    assert_eq!(
        words(&ranking.related()[0]),
        ["42", "gate", "keeper", "école", "ünïcode"]
    );
}

#[test]
fn every_valid_document_is_a_member_whatever_its_standing() {
    let readings = vec![
        fr_titled(1, "alpha", &[]),
        fr_titled(2, "beta", &[]),
        fr_titled(3, "alpha", &[]),
        fr_titled(4, "alpha", &[]),
    ];
    // Without FR-3 and FR-4, `alpha` and `beta` weigh the same, and the key orders a
    // tie: FR-1, FR-2.
    let two = shelf(readings[..2].to_vec());
    let alone = ranked(&two, &[1, 2], &draft(&two, "alpha beta"));
    assert_eq!(ids(&alone), [docid(1), docid(2)]);

    // FR-3 pending and FR-4 retired are no candidates, and they hold `alpha`, which
    // then weighs less than `beta`: FR-2 comes first.
    let four = shelf(readings);
    let mut records = approvals(&four, &[1, 2, 4]);
    records.push(retire(&four, 4, 2004, 20));
    let decided = ledger(records);
    let ranking = rank(
        &four,
        &standings(&four, &decided),
        &draft(&four, "alpha beta"),
    );
    assert_eq!(ids(&ranking), [docid(2), docid(1)]);
}

#[test]
fn a_rarer_tag_weighs_more() {
    // `gate` is held by four members, `ledger` by two; FR-4 and FR-5 are pending.
    let shelf = tagged_shelf(vec![
        fr_about(1, &["gate", "ledger"]),
        fr_about(2, &["gate"]),
        fr_about(3, &["ledger"]),
        fr_about(4, &["gate"]),
        fr_about(5, &["gate"]),
    ]);
    let ranking = ranked(&shelf, &[1, 2, 3], &of_doc(&shelf, 1));
    assert_eq!(ids(&ranking), [docid(3), docid(2)]);
}

/// The books of the fixtures, the spec with a link `elsewhere` to the space `other`
/// beside its links to files.
fn shelf_of_two_spaces(readings: Vec<DocReading>) -> Shelf {
    let mut books = decls();
    books[1].links.push(LinkEntryDecl {
        name: "elsewhere".to_owned(),
        target: LinkTargetDecl::Artifact,
        cardinality: Cardinality::Many,
        propagation: Propagation::Informs,
        space: Some("other".to_owned()),
        compare: None,
        cover: None,
    });
    shelf_of(&Schema::validate(books, &spaces()).unwrap(), readings)
}

#[test]
fn an_artifact_is_shared_by_its_space_and_its_name() {
    let shelf = shelf_of_two_spaces(vec![
        sp_testing(1, &[], &["src/a.rs"]),
        sp_testing(2, &[], &["src/a.rs"]),
        reading(
            "specs/sp-3.md",
            3,
            "SP-3",
            &[("title", text("spec")), ("elsewhere", list(&["src/a.rs"]))],
        ),
        sp_testing(4, &[], &["src/b.rs"]),
    ]);
    let file = ArtifactKey::new(Space::new("file").unwrap(), name("src/a.rs"));
    let other = ArtifactKey::new(Space::new("other").unwrap(), name("src/a.rs"));

    // The same name in the space `other` is another artifact.
    let ranking = ranked(&shelf, &[1, 2, 3, 4], &of_doc(&shelf, 1));
    assert_eq!(ids(&ranking), [docid(2)]);
    assert_eq!(
        ranking.related()[0].artifacts(),
        std::slice::from_ref(&file)
    );

    // A name a draft gives is taken in every space a document writes it in, and in none
    // when no document writes it.
    let query = RelatedQuery::draft(&shelf, "", &[], &[name("src/a.rs"), name("none.rs")]).unwrap();
    let Asked::Draft(asked) = query.asked() else {
        panic!("a draft");
    };
    let taken: Vec<(&str, Vec<&ArtifactKey>)> = asked
        .artifacts()
        .iter()
        .map(|artifact| (artifact.name().as_str(), artifact.keys().iter().collect()))
        .collect();
    assert_eq!(
        taken,
        [("src/a.rs", vec![&file, &other]), ("none.rs", vec![])]
    );
    // The name in `other` is held by two members (SP-3 and the draft), in `file` by
    // three, so SP-3 shares the rarer artifact and comes first.
    let ranking = ranked(&shelf, &[1, 2, 3, 4], &query);
    assert_eq!(ids(&ranking), [docid(3), docid(1), docid(2)]);
}

/// The findings with `about` of `topics` and `area` of a second vocabulary, `areas`
/// (`docs`, `gate`): FR-1 about `gate`, FR-2 in the area `gate`.
fn shelf_of_two_vocabularies() -> Shelf {
    let mut books = decls();
    books[0].fields.push(about(FieldPresence::Optional));
    books[0].fields.push(FieldEntryDecl {
        name: "area".to_owned(),
        ty: FieldTypeDecl::Tags("areas".to_owned()),
        presence: FieldPresence::Optional,
    });
    let decl = ShelfDecl {
        vocabularies: vec![
            topics(),
            VocabularyDecl {
                name: "areas".to_owned(),
                words: vec!["docs".to_owned(), "gate".to_owned()],
            },
        ],
        ..ShelfDecl::of_books(books)
    };
    let schema = Schema::declared(
        decl,
        &BuiltinPresets::new(),
        &spaces(),
        &Default::default(),
        &Default::default(),
    )
    .unwrap();
    shelf_of(
        &schema,
        vec![
            reading(
                "findings/fr-1.md",
                1,
                "FR-1",
                &[("title", text("t")), ("about", list(&["gate"]))],
            ),
            reading(
                "findings/fr-2.md",
                2,
                "FR-2",
                &[("title", text("t")), ("area", list(&["gate"]))],
            ),
        ],
    )
}

#[test]
fn a_tag_of_a_draft_is_read_in_every_vocabulary_that_has_it() {
    let shelf = shelf_of_two_vocabularies();
    let query = RelatedQuery::draft(&shelf, "", &[word("gate")], &[]).unwrap();
    let Asked::Draft(asked) = query.asked() else {
        panic!("a draft");
    };
    let read: Vec<(&str, &str)> = asked
        .tags()
        .iter()
        .map(|tag| (tag.vocabulary().as_str(), tag.word().as_str()))
        .collect();
    // The same word in two vocabularies is two tags.
    assert_eq!(read, [("areas", "gate"), ("topics", "gate")]);

    let ranking = ranked(&shelf, &[1, 2], &query);
    assert_eq!(ids(&ranking), [docid(1), docid(2)]);
    assert_eq!(tags(&ranking.related()[0]), [("topics", "gate")]);
    assert_eq!(tags(&ranking.related()[1]), [("areas", "gate")]);
}

#[test]
fn a_word_no_vocabulary_has_is_no_tag_with_why_for_each_vocabulary() {
    let two = shelf_of_two_vocabularies();
    let refused = RelatedQuery::draft(&two, "", &[word("gate"), word("nope")], &[]).unwrap_err();
    assert_eq!(refused.tag, word("nope"));
    let TagMiss::Outside(misses) = &refused.why else {
        panic!("no vocabulary has it: {refused:?}");
    };
    let told: Vec<(&str, &WordMiss)> = misses
        .iter()
        .map(|miss| (miss.vocabulary.as_str(), &miss.why))
        .collect();
    assert_eq!(
        told,
        [
            ("topics", &WordMiss::Outside),
            ("areas", &WordMiss::Outside)
        ]
    );

    // A text that is no word is told apart from a word no vocabulary holds.
    let refused = RelatedQuery::draft(&two, "", &[word("Not A Word")], &[]).unwrap_err();
    let TagMiss::Outside(misses) = &refused.why else {
        panic!("no vocabulary has it: {refused:?}");
    };
    assert!(
        misses
            .iter()
            .all(|miss| matches!(miss.why, WordMiss::NotAWord(_))),
        "{refused:?}"
    );

    // A declaration with no vocabulary has no tag at all.
    let plain = shelf(vec![fr(1, &[])]);
    let refused = RelatedQuery::draft(&plain, "", &[word("gate")], &[]).unwrap_err();
    assert_eq!(refused.why, TagMiss::NoVocabulary);
}

#[test]
fn a_draft_of_nothing_has_no_candidate() {
    let shelf = shelf(vec![fr_titled(1, "alpha", &[]), fr_titled(2, "alpha", &[])]);
    assert!(
        ranked(&shelf, &[1, 2], &draft(&shelf, ""))
            .related()
            .is_empty()
    );
}

#[test]
fn the_ranking_does_not_depend_on_the_order_the_documents_were_read_in() {
    let readings = vec![
        fr_about(1, &["gate", "ledger"]),
        fr_about(2, &["gate"]),
        fr_about(3, &["ledger"]),
        fr_about(4, &["release"]),
    ];
    let forward = tagged_shelf(readings.clone());
    let backward = tagged_shelf(readings.into_iter().rev().collect());
    assert_eq!(
        ranked(&forward, &[1, 2, 3, 4], &of_doc(&forward, 1)),
        ranked(&backward, &[1, 2, 3, 4], &of_doc(&backward, 1))
    );
}

#[test]
fn the_cosines_of_fixed_shelves_are_these_thousandths() {
    // Tags. Four members; `gate` and `ledger` are held by two each, so both weigh
    // ln(4/2), the same w: FR-2 shares one of the two tags of FR-1, cos = w² / (√(2w²)
    // · w) = 1/√2 = 0.7071 → 707; FR-3 the same; FR-4 nothing. The word `body` is every
    // member's and weighs nothing; `t` is one character.
    let tagged = tagged_shelf(vec![
        fr_about(1, &["gate", "ledger"]),
        fr_about(2, &["gate"]),
        fr_about(3, &["ledger"]),
        fr_about(4, &["release"]),
    ]);
    let ranking = ranked(&tagged, &[1, 2, 3, 4], &of_doc(&tagged, 1));
    let cosines: Vec<(DocId, (u16, u16, u16))> = ranking
        .related()
        .iter()
        .map(|related| (related.id(), related.permilles()))
        .collect();
    assert_eq!(cosines, [(docid(2), (0, 707, 0)), (docid(3), (0, 707, 0))]);

    // Words. Four members: FR-1 `alpha beta`, FR-2 `alpha gamma`, FR-3 `delta`, each
    // with `body`, and the draft `alpha beta body`. df: alpha 3, beta 2, gamma 1,
    // body 4; idf = ln(4/df): a = ln(4/3) = 0.287682, b = ln 2 = 0.693147, g = ln 4 =
    // 1.386294, body 0. FR-1 holds what the draft holds: 1000. FR-2: a² / √((a² + b²)
    // · (a² + g²)) = 0.082761 / √(0.563214 · 2.004573) = 0.082761 / 1.062544 = 0.077889
    // → 78. The rarer word first: beta (2) before alpha (3).
    let worded = shelf(vec![
        fr_titled(1, "alpha beta", &[]),
        fr_titled(2, "alpha gamma", &[]),
        fr_titled(3, "delta", &[]),
    ]);
    let ranking = ranked(&worded, &[1, 2, 3], &draft(&worded, "alpha beta body"));
    let cosines: Vec<Worded<'_>> = ranking
        .related()
        .iter()
        .map(|related| (related.id(), related.permilles(), words(related)))
        .collect();
    assert_eq!(
        cosines,
        [
            (docid(1), (1000, 0, 0), vec!["beta", "alpha"]),
            (docid(2), (78, 0, 0), vec!["alpha"]),
        ]
    );

    // Artifacts. Three specs: SP-1 tests `src/a.rs` and `src/b.rs`, SP-2 `src/a.rs`,
    // SP-3 `src/c.rs`. a = ln(3/2) = 0.405465, b = ln 3 = 1.098612: SP-2, cos = a /
    // √(a² + b²) = 0.405465 / 1.171047 = 0.346241 → 346. The words `spec` and `body`
    // are every member's.
    let tested = shelf(vec![
        sp_testing(1, &[], &["src/a.rs", "src/b.rs"]),
        sp_testing(2, &[], &["src/a.rs"]),
        sp_testing(3, &[], &["src/c.rs"]),
    ]);
    let ranking = ranked(&tested, &[1, 2, 3], &of_doc(&tested, 1));
    let cosines: Vec<(DocId, (u16, u16, u16))> = ranking
        .related()
        .iter()
        .map(|related| (related.id(), related.permilles()))
        .collect();
    assert_eq!(cosines, [(docid(2), (0, 0, 346))]);
}

#[test]
fn the_logarithms_are_exact_at_powers_of_two_and_near_elsewhere() {
    assert_eq!(log2_q16(1), 0);
    assert_eq!(log2_q16(2), 65_536);
    assert_eq!(log2_q16(1024), 655_360);
    assert_eq!(ln_q16(1), 0);
    // round(ln(x) · 2^16), by hand: ln 3 = 1.0986123 → 71_998; ln 10 = 2.3025851 →
    // 150_902; ln 1000 = 6.9077553 → 452_707.
    for (x, near) in [(3, 71_998), (10, 150_902), (1000, 452_707)] {
        let got = ln_q16(x);
        assert!(got.abs_diff(near) <= 2, "ln_q16({x}) = {got}, near {near}");
    }
}

#[test]
fn the_logarithms_never_fall_and_do_not_overflow() {
    let mut last = 0;
    for x in 1..=5000 {
        let now = ln_q16(x);
        assert!(now >= last, "ln_q16({x}) = {now} < {last}");
        last = now;
    }
    for shift in 1u32..64 {
        let power = 1u64 << shift;
        assert_eq!(log2_q16(power), u64::from(shift) << 16, "2^{shift}");
        assert!(log2_q16(power - 1) <= log2_q16(power), "2^{shift} - 1");
    }
    let top = log2_q16(u64::MAX);
    assert!(((63 << 16)..(64 << 16)).contains(&top), "{top}");
    // ln(2^64) · 2^16 = 64 · ln 2 · 65536 = 2_907_270.0.
    assert!(ln_q16(u64::MAX).abs_diff(2_907_270) <= 2);
    // Zero has no logarithm, and is 0, not a panic.
    assert_eq!(log2_q16(0), 0);
    assert_eq!(ln_q16(0), 0);
}

// A document asked is ranked by the features its member holds in the corpus, counted
// once, as the query.
#[test]
fn a_document_asked_is_ranked_by_its_features_in_the_corpus() {
    // Each of the three has its title and `body`. The corpus holds `beta` as the only
    // word of FR-1, which its text does not. Members: FR-2 {beta, body}, FR-3 {gamma,
    // body} and the query {beta}; n = 3. df: beta 2, body 2, gamma 1; idf of beta and of
    // body = ln(3/2), the same w. FR-2: cos = w² / (w · √(2w²)) = 1/√2 = 0.7071 → 707;
    // FR-3 shares nothing. Tags and artifacts: none.
    //
    // Were the features of the document asked made from its text (`alpha` and `body`),
    // it would share nothing with FR-2 but `body`, which every member has; were the
    // document asked also counted as a member, n and the frequencies would differ and so
    // would the cosine.
    let shelf = shelf(vec![
        fr_titled(1, "alpha", &[]),
        fr_titled(2, "beta", &[]),
        fr_titled(3, "gamma", &[]),
    ]);
    let standings = standings(&shelf, &ledger(approvals(&shelf, &[1, 2, 3])));
    let corpus = Corpus::of(&shelf).with_words(docid(1), "beta");
    let ranking = corpus.rank(&standings, &corpus.query(docid(1)).unwrap());
    assert_eq!(ids(&ranking), [docid(2)]);
    assert_eq!(words(&ranking.related()[0]), ["beta"]);
    assert_eq!(ranking.related()[0].permilles(), (707, 0, 0));
}

// A document and a draft are ranked against the members of one corpus, and the
// shorthands of the domain are that corpus asked once.
#[test]
fn a_document_and_a_draft_read_the_members_from_the_same_corpus() {
    // The same shelf and corpus, the draft `beta`. Members: FR-1 {beta} (by the corpus,
    // not by its text), FR-2 {beta, body}, FR-3 {gamma, body} and the draft {beta}; n =
    // 4. df: beta 3, body 2, gamma 1; a = ln(4/3) = 0.287682 for beta, b = ln 2 =
    // 0.693147 for body. FR-1 holds what the draft holds: 1000. FR-2: a / √(a² + b²) =
    // 0.287682 / 0.750476 = 0.383339 → 383. FR-3 shares nothing. So FR-1 comes before
    // FR-2, and FR-1 is listed only through the corpus: its text has no `beta`.
    let shelf = shelf(vec![
        fr_titled(1, "alpha", &[]),
        fr_titled(2, "beta", &[]),
        fr_titled(3, "gamma", &[]),
    ]);
    let standings = standings(&shelf, &ledger(approvals(&shelf, &[1, 2, 3])));
    let corpus = Corpus::of(&shelf).with_words(docid(1), "beta");
    let ranking = corpus.rank(&standings, &draft(&shelf, "beta"));
    assert_eq!(ids(&ranking), [docid(1), docid(2)]);
    assert_eq!(words(&ranking.related()[0]), ["beta"]);
    assert_eq!(ranking.related()[0].permilles(), (1000, 0, 0));
    assert_eq!(ranking.related()[1].permilles(), (383, 0, 0));

    // With no member replaced, the shorthands are the corpus asked once.
    let plain = Corpus::of(&shelf);
    assert_eq!(of_doc(&shelf, 1), plain.query(docid(1)).unwrap());
    assert_eq!(
        rank(&shelf, &standings, &of_doc(&shelf, 1)),
        plain.rank(&standings, &plain.query(docid(1)).unwrap())
    );
    assert_eq!(
        rank(&shelf, &standings, &draft(&shelf, "alpha beta")),
        plain.rank(&standings, &draft(&shelf, "alpha beta"))
    );
}

/// The three books of the fixtures, whose findings have the field `tags` (a list of
/// texts), with `[check] unmet` naming it (when `declared`) or nothing.
fn shelf_naming_tags(declared: bool, readings: Vec<DocReading>) -> Shelf {
    let check = CheckDecl {
        unmet: declared.then(|| UnmetDecl {
            candidates: 3,
            field: "tags".to_owned(),
            strength: None,
        }),
        ..CheckDecl::default()
    };
    let schema = Schema::declared(
        ShelfDecl {
            check,
            ..ShelfDecl::of_books(decls())
        },
        &BuiltinPresets::new(),
        &spaces(),
        &Default::default(),
        &Default::default(),
    )
    .unwrap();
    shelf_of(&schema, readings)
}

/// A finding `FR-<n>` with a title and these items in `tags`.
fn fr_tagged(n: u128, title: &str, tags: &[&str]) -> DocReading {
    reading(
        &format!("findings/fr-{n}.md"),
        n,
        &format!("FR-{n}"),
        &[("title", text(title)), ("tags", list(tags))],
    )
}

#[test]
fn the_field_the_declaration_names_under_unmet_is_left_out_of_the_words_of_a_document() {
    // FR-2 has `omega` in `tags` only; the draft has `omega`. Every member but FR-2
    // has none, so it weighs something.
    let readings = || {
        vec![
            fr_tagged(1, "alpha", &[]),
            fr_tagged(2, "beta", &["omega"]),
            fr_tagged(3, "gamma", &[]),
        ]
    };
    let without = shelf_naming_tags(false, readings());
    let ranking = ranked(&without, &[1, 2, 3], &draft(&without, "omega"));
    assert_eq!(ids(&ranking), [docid(2)]);
    assert_eq!(words(&ranking.related()[0]), ["omega"]);

    let with = shelf_naming_tags(true, readings());
    let ranking = ranked(&with, &[1, 2, 3], &draft(&with, "omega"));
    assert!(ids(&ranking).is_empty(), "{ranking:?}");
    // Its other words, and the body, are still the document's.
    let ranking = ranked(&with, &[1, 2, 3], &draft(&with, "beta"));
    assert_eq!(ids(&ranking), [docid(2)]);
}

#[test]
fn the_query_of_a_document_and_its_member_have_the_same_features_with_the_field_left_out() {
    // FR-1 has `omega` in `tags` only and FR-2 has it in its title: with the field left
    // out of both ways a document is read, neither is about what the other is about.
    // Left out of the query alone, or of the member alone, FR-1 and FR-2 would meet.
    let readings = || {
        vec![
            fr_tagged(1, "alpha", &["omega"]),
            fr_tagged(2, "omega", &[]),
            fr_tagged(3, "gamma", &[]),
        ]
    };
    let with = shelf_naming_tags(true, readings());
    // The query of FR-1 against the member FR-2, and the query of FR-2 against the
    // member FR-1.
    assert!(ids(&ranked(&with, &[2], &of_doc(&with, 1))).is_empty());
    assert!(ids(&ranked(&with, &[1], &of_doc(&with, 2))).is_empty());
    // The query is the member's features, copied.
    let corpus = Corpus::of(&with);
    assert_eq!(corpus.query(docid(1)).unwrap(), of_doc(&with, 1));
    assert_eq!(corpus.query(docid(2)).unwrap(), of_doc(&with, 2));

    // Where the field is no one's to leave out, they meet.
    let without = shelf_naming_tags(false, readings());
    assert_eq!(
        ids(&ranked(&without, &[2], &of_doc(&without, 1))),
        [docid(2)]
    );
    assert_eq!(
        ids(&ranked(&without, &[1], &of_doc(&without, 2))),
        [docid(1)]
    );
}
