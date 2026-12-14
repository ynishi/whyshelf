//! Which approved documents a document or a draft is about: the candidates, ranked by
//! the tags, the words and the artifacts they share with it, each with what it shares.
//!
//! ```text
//!   Corpus::of(&Shelf)   the words, tags and artifacts of every valid document, made once
//!        │
//!        ├─ Corpus::query(DocId)                       ──► RelatedQuery   (a valid document)
//!        │     its features are those of its member, copied
//!        │
//!        │  RelatedQuery::draft(&Shelf, text, tags, names) ──► RelatedQuery   (a text, no document yet)
//!        │     its words, tags and artifacts are read once, here
//!        ▼
//!   Corpus::rank(&standings, &RelatedQuery) ──► Ranking [Related { id, tags, words, artifacts }]
//!
//!   RelatedQuery::of_doc(&Shelf, DocId) and rank(&Shelf, &standings, &RelatedQuery) make a
//!   Corpus and ask it once: the shorthand of a caller that asks once.
//!
//!   members   every valid document, whatever its standing, and the draft     N = how many
//!   for each signal (words, tags, artifacts), for each feature t of it:
//!     df(t)   the members that have t
//!     idf(t)  ln N - ln df(t)           (0 for a feature every member has)
//!     w(t)    (1 + ln tf(t)) · idf(t)   (tf is 1 for a tag and for an artifact)
//!     cosine  Σ wq·wd / (|wq| · |wd|), in thousandths, 0..=1000
//!   score     cosine(words) + cosine(tags) + cosine(artifacts), 0..=3000
//! ```
//!
//! # What each signal is
//!
//! - **Words.** The text of a document is its body and the values of its fields of
//!   text, of one line and of lists of texts, the fields in the order of their names;
//!   a whole number, a truth value, a word of an enum and tags are no text; nor is the
//!   field the declaration names under `[check] unmet` (the documents a document was
//!   read against and found unrelated), which is left out of the words of every
//!   document. A text is
//!   cut into words at every character that is not alphabetic or numeric
//!   ([`char::is_alphanumeric`]), each word in lower case ([`str::to_lowercase`]); a
//!   word of fewer than two characters as written is dropped, and a word of digits is
//!   kept. There
//!   is no stemming and no list of words left out. The text of a draft is read the same
//!   way, whole (a front matter in it is text too).
//! - **Tags.** A tag is a word of a vocabulary in a field of tags: the vocabulary and
//!   the word together, so the same word in two vocabularies is two tags.
//! - **Artifacts.** An artifact is a name in a space, as a link to artifacts writes it;
//!   for a draft, each name given is taken in every space a document writes it in
//!   ([`Shelf::spaces_linking`]).
//!
//! # Integers only
//!
//! The logarithms are in a fixed point of 16 bits ([`log2_q16`], [`ln_q16`]); the
//! products and the sums of squares are `u128`; a cosine is rounded to the nearest
//! thousandth. No float, no clock, no randomness and no map of an order that is not
//! fixed is read, so the same shelf gives the same ranking on every platform.
//!
//! # Limits
//!
//! A word is a run of letters and digits, so a text in a script written without
//! spaces (Chinese, Japanese) is a few long words, and the words then say little; the
//! tags and the artifacts still do. The idf is not smoothed: on a shelf of very few
//! documents the weight of a word is near nothing. The tables of Unicode that cut and
//! lower the words are the standard library's, so a newer toolchain can change the
//! words of a text written in letters that table changed.
//!
//! The ranking only orders: its numbers are not an answer, and a document listed is a
//! candidate a person or an agent reads, not a finding.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::domain::id::DocId;
use crate::domain::nonempty::{NonBlank, NonEmptyVec};
use crate::domain::words::{Join, Mark, listed};

use super::artifact::{ArtifactKey, ArtifactName};
use super::build::Shelf;
use super::doc::{Doc, DocKey, FieldValue, LinkNamed, NotInVocabulary};
use super::freshness::{FreshnessLevel, Standing, StandingKind};
use super::schema::{EntryName, FieldWord, UnmetRule, VocabularyName};

/// How many bits of a fixed-point value are its fraction: a value `v` stands for
/// `v / 2^16`.
const Q16: u32 = 16;

/// One in the fixed point of [`Q16`].
const ONE_Q16: u64 = 1 << Q16;

/// Two in the fixed point of 32 bits, where the mantissa of [`log2_q16`] is squared.
const TWO_Q32: u128 = 2 << 32;

/// ln 2 in the fixed point of 32 bits: round(ln 2 · 2^32).
const LN2_Q32: u128 = 2_977_044_472;

/// A whole cosine, in thousandths.
const PERMILLE: u16 = 1000;

/// The fewest characters a word has.
const WORD_CHARS: usize = 2;

/// The base-2 logarithm of `x`, in the fixed point of 16 bits (`log2(x) · 2^16`, the
/// fraction cut, not rounded). The whole part is the place of the highest bit; each bit
/// of the fraction is read by squaring the mantissa once, in `u128`. Zero, which has no
/// logarithm and which no caller gives (a count here is one or more), is 0.
pub fn log2_q16(x: u64) -> u64 {
    if x == 0 {
        return 0;
    }
    let whole = u64::BITS - 1 - x.leading_zeros();
    // The mantissa in [1, 2), as [2^32, 2^33).
    let mut mantissa: u128 = (u128::from(x) << 32) >> whole;
    let mut fraction: u64 = 0;
    for bit in (0..Q16).rev() {
        mantissa = (mantissa * mantissa) >> 32;
        if mantissa >= TWO_Q32 {
            mantissa >>= 1;
            fraction |= 1 << bit;
        }
    }
    (u64::from(whole) << Q16) | fraction
}

/// The natural logarithm of `x`, in the fixed point of 16 bits: [`log2_q16`] times
/// ln 2, the product in `u128`. Within two of `ln(x) · 2^16` for every `x` it is read
/// at, and never less for a larger `x`.
pub fn ln_q16(x: u64) -> u64 {
    let product = (u128::from(log2_q16(x)) * LN2_Q32) >> 32;
    u64::try_from(product).unwrap_or(u64::MAX)
}

/// A count as `u64`, the largest when it does not fit.
fn count(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

/// A tag: a word of a vocabulary. The same word in two vocabularies is two tags.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Tag {
    vocabulary: VocabularyName,
    word: FieldWord,
}

impl Tag {
    /// The vocabulary.
    pub fn vocabulary(&self) -> &VocabularyName {
        &self.vocabulary
    }

    /// The word.
    pub fn word(&self) -> &FieldWord {
        &self.word
    }
}

/// A name a draft gives, with the artifacts it is taken as: the name in each space a
/// document writes it in ([`Shelf::spaces_linking`]); none when no document writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftArtifact {
    name: ArtifactName,
    keys: BTreeSet<ArtifactKey>,
}

impl DraftArtifact {
    /// The name, as given.
    pub fn name(&self) -> &ArtifactName {
        &self.name
    }

    /// The artifacts it is taken as, by space.
    pub fn keys(&self) -> &BTreeSet<ArtifactKey> {
        &self.keys
    }
}

/// A draft: a text that is no document yet, with the tags read of the words given and
/// the names given. Its text is held as its words, in the query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    tags: BTreeSet<Tag>,
    artifacts: Vec<DraftArtifact>,
}

impl Draft {
    /// The tags: each word given, in every vocabulary that has it.
    pub fn tags(&self) -> &BTreeSet<Tag> {
        &self.tags
    }

    /// The names given, in the order given, each with the artifacts it is taken as.
    pub fn artifacts(&self) -> &[DraftArtifact] {
        &self.artifacts
    }
}

/// What a query asks about, as an answer names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked<'a> {
    /// A valid document of the shelf.
    Doc(DocId),
    /// A draft.
    Draft(&'a Draft),
}

/// What a query is about: a valid document, or a draft.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Subject {
    Doc(DocId),
    Draft(Draft),
}

/// The words, the tags and the artifacts of a member of the ranking.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Features {
    /// Each word, with how many times the text has it.
    words: BTreeMap<String, u64>,
    tags: BTreeSet<Tag>,
    artifacts: BTreeSet<ArtifactKey>,
}

impl Features {
    /// The features of a valid document of `shelf`: the words of its text (`text_of`),
    /// the tags its fields of tags hold ([`BookSchema::tag_fields`] of its book), and the
    /// artifacts its links name ([`Doc::links_named`]).
    ///
    /// This is the one place a document is read for its features, and so the one place
    /// that decides what of a document is counted or left out: the field the
    /// declaration names under `[check] unmet` ([`CheckRules::unmet`]) is left out of
    /// the words, and nothing is left out when it names none. Only `Corpus::of` calls
    /// it.
    ///
    /// [`BookSchema::tag_fields`]: super::schema::BookSchema::tag_fields
    /// [`CheckRules::unmet`]: super::schema::CheckRules::unmet
    fn of_doc(shelf: &Shelf, doc: &Doc) -> Self {
        let mut tags = BTreeSet::new();
        // A valid document's book is in the shelf's schema, so `None` cannot happen;
        // were it to, no tag would be read.
        if let Some(book) = shelf.schema().book(&doc.key().book) {
            for (field, vocabulary) in book.tag_fields() {
                if let Some(FieldValue::Tags(words)) = doc.fields().get(field) {
                    tags.extend(words.iter().map(|word| Tag {
                        vocabulary: vocabulary.name().clone(),
                        word: word.clone(),
                    }));
                }
            }
        }
        let artifacts = doc
            .links_named()
            .into_values()
            .flatten()
            .filter_map(|named| match named {
                LinkNamed::Artifact(key) => Some(key.clone()),
                LinkNamed::Doc(_) | LinkNamed::Written(_) => None,
            })
            .collect();
        let left_out = shelf.schema().check_rules().unmet().map(UnmetRule::field);
        Self {
            words: tokens(&text_of(doc, left_out)),
            tags,
            artifacts,
        }
    }
}

/// The text of a document: its body, then the value of each field of text, of one line
/// and of a list of texts, in the order of the names of the fields, one per line; the
/// field `left_out`, when there is one, is not in it.
fn text_of(doc: &Doc, left_out: Option<&EntryName>) -> String {
    let mut text = doc.body().to_owned();
    let mut add = |value: &str| {
        text.push('\n');
        text.push_str(value);
    };
    for (name, value) in doc.fields() {
        if left_out == Some(name) {
            continue;
        }
        match value {
            FieldValue::Text(value) => add(value.as_str()),
            FieldValue::Line(value) => add(value.as_str()),
            FieldValue::TextList(items) => items.iter().for_each(|item| add(item.as_str())),
            FieldValue::Integer(_)
            | FieldValue::Bool(_)
            | FieldValue::Enum(_)
            | FieldValue::Tags(_) => {}
        }
    }
    text
}

/// The words of a text, each with how many times it has it: cut at every character
/// that is not alphabetic or numeric, those of fewer than [`WORD_CHARS`] characters as
/// written dropped (counted before lowering, which can change the count), and lowered.
fn tokens(text: &str) -> BTreeMap<String, u64> {
    let mut counted: BTreeMap<String, u64> = BTreeMap::new();
    for piece in text.split(|c: char| !c.is_alphanumeric()) {
        if piece.chars().count() < WORD_CHARS {
            continue;
        }
        let times = counted.entry(piece.to_lowercase()).or_insert(0);
        *times = times.saturating_add(1);
    }
    counted
}

/// What a query asks about, with its features read once.
///
/// The query of a document is made by `Corpus::query` (which [`RelatedQuery::of_doc`]
/// calls) and holds the features of its member, copied; the query of a draft is made by
/// [`RelatedQuery::draft`]. So a query of a document is always of a valid document of
/// the shelf it was made from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelatedQuery {
    subject: Subject,
    features: Features,
}

/// A reference that names a document with no text: it is not valid now, or no file
/// holds it. The reference is the caller's, which says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoText;

/// A word given as a tag of a draft that no vocabulary of the declaration has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotATag {
    /// The word, as given.
    pub tag: NonBlank,
    /// Why it is no tag.
    pub why: TagMiss,
}

/// Why a word is no tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TagMiss {
    /// The declaration has no vocabulary.
    NoVocabulary,
    /// No vocabulary has it: why, for each vocabulary, in the order of the declaration.
    Outside(NonEmptyVec<NotInVocabulary>),
}

impl fmt::Display for NotATag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.why {
            TagMiss::NoVocabulary => write!(
                f,
                "`{}` cannot be a tag: the declaration has no vocabulary",
                self.tag
            ),
            TagMiss::Outside(misses) => write!(
                f,
                "`{}` is a word of no vocabulary ({})",
                self.tag,
                listed(
                    misses.iter().map(|miss| format!(
                        "not of `{}`{}",
                        miss.vocabulary,
                        miss.why.because()
                    )),
                    Mark::Plain,
                    Join::Semicolon
                )
            ),
        }
    }
}

impl std::error::Error for NotATag {}

impl RelatedQuery {
    /// The query of the document `id`: its features taken from the `Corpus` of `shelf`,
    /// or [`NoText`] when `shelf` has no valid document of it (it is not valid now, or no
    /// file holds it).
    ///
    /// It makes the features of every document of `shelf`: a caller in this crate that
    /// also ranks makes one `Corpus` (crate-private) and takes both from it.
    pub fn of_doc(shelf: &Shelf, id: DocId) -> Result<Self, NoText> {
        Corpus::of(shelf).query(id)
    }

    /// The query of a draft: the words of `text`; each word of `tags` read as a word of
    /// every vocabulary of the declaration that has it ([`FieldValue::read_tag`]), or
    /// the first one no vocabulary has, refused ([`NotATag`]); and each of `names` taken
    /// in every space a document writes it in ([`Shelf::spaces_linking`]), in none when
    /// no document writes it. A draft of nothing is a query of nothing, not refused.
    pub fn draft(
        shelf: &Shelf,
        text: &str,
        tags: &[NonBlank],
        names: &[ArtifactName],
    ) -> Result<Self, NotATag> {
        let mut read = BTreeSet::new();
        for tag in tags {
            let mut found = Vec::new();
            let mut misses = Vec::new();
            for vocabulary in shelf.schema().vocabularies().values() {
                match FieldValue::read_tag(vocabulary, tag) {
                    Ok(word) => found.push(Tag {
                        vocabulary: vocabulary.name().clone(),
                        word,
                    }),
                    Err(miss) => misses.push(miss),
                }
            }
            if found.is_empty() {
                // No vocabulary has it: with no miss, there is no vocabulary at all.
                let why = match NonEmptyVec::from_vec(misses) {
                    Ok(misses) => TagMiss::Outside(misses),
                    Err(_) => TagMiss::NoVocabulary,
                };
                return Err(NotATag {
                    tag: tag.clone(),
                    why,
                });
            }
            read.extend(found);
        }
        let artifacts: Vec<DraftArtifact> = names
            .iter()
            .map(|name| DraftArtifact {
                name: name.clone(),
                keys: shelf
                    .spaces_linking(name)
                    .into_iter()
                    .map(|space| ArtifactKey::new(space, name.clone()))
                    .collect(),
            })
            .collect();
        let features = Features {
            words: tokens(text),
            tags: read.clone(),
            artifacts: artifacts
                .iter()
                .flat_map(|artifact| artifact.keys.iter().cloned())
                .collect(),
        };
        Ok(Self {
            subject: Subject::Draft(Draft {
                tags: read,
                artifacts,
            }),
            features,
        })
    }

    /// What it asks about.
    pub fn asked(&self) -> Asked<'_> {
        match &self.subject {
            Subject::Doc(id) => Asked::Doc(*id),
            Subject::Draft(draft) => Asked::Draft(draft),
        }
    }

    /// The document it asks about; none for a draft.
    fn doc(&self) -> Option<DocId> {
        match &self.subject {
            Subject::Doc(id) => Some(*id),
            Subject::Draft(_) => None,
        }
    }
}

/// Whether a document of this standing is a candidate: an approval stands, at any
/// freshness and quorum (fresh, awaiting, expired, stale, broken). A pending document
/// and one decided against (denied, deprecated, retired) is none.
pub fn is_candidate(standing: &Standing) -> bool {
    match standing.kind() {
        StandingKind::Approved(
            FreshnessLevel::Fresh
            | FreshnessLevel::Awaiting
            | FreshnessLevel::Expired
            | FreshnessLevel::Stale
            | FreshnessLevel::Broken,
        ) => true,
        StandingKind::Pending
        | StandingKind::Denied
        | StandingKind::Deprecated
        | StandingKind::Retired => false,
    }
}

/// The weight of a feature `tf` times in a member, of the inverse document frequency
/// `idf`: `(1 + ln tf) · idf`, in the fixed point of 16 bits. One time is `idf`.
fn weight(tf: u64, idf: u64) -> u64 {
    let factor = u128::from(ONE_Q16) + u128::from(ln_q16(tf));
    u64::try_from((factor * u128::from(idf)) >> Q16).unwrap_or(u64::MAX)
}

/// One signal over the members: for each feature, how many members have it and its
/// inverse document frequency.
struct Signal<'a, K> {
    of: BTreeMap<&'a K, (u64, u64)>,
}

/// The cosine of a candidate in one signal, and the features it shares with the query
/// whose weight is more than nothing.
struct Cosine<'a, K> {
    permille: u16,
    shared: Vec<&'a K>,
}

impl<'a, K: Ord> Signal<'a, K> {
    /// The signal of `n` members, each given as its features (each once).
    fn of<M, I>(n: u64, members: M) -> Self
    where
        M: Iterator<Item = I>,
        I: Iterator<Item = &'a K>,
    {
        let mut df: BTreeMap<&'a K, u64> = BTreeMap::new();
        for member in members {
            for feature in member {
                let have = df.entry(feature).or_insert(0);
                *have = have.saturating_add(1);
            }
        }
        let ln_n = ln_q16(n);
        // `ln_q16` never falls as its count grows, so `ln_n` is never below; the
        // difference stops at 0 all the same.
        let of = df
            .into_iter()
            .map(|(feature, df)| (feature, (df, ln_n.saturating_sub(ln_q16(df)))))
            .collect();
        Self { of }
    }

    /// How many members have `feature`.
    fn df(&self, feature: &K) -> u64 {
        self.of.get(feature).map_or(0, |(df, _)| *df)
    }

    /// The inverse document frequency of `feature`.
    fn idf(&self, feature: &K) -> u64 {
        self.of.get(feature).map_or(0, |(_, idf)| *idf)
    }

    /// The sum of the squares of the weights of a member.
    fn norm(&self, bag: &BTreeMap<&K, u64>) -> u128 {
        bag.iter().fold(0u128, |sum, (feature, tf)| {
            let w = u128::from(weight(*tf, self.idf(feature)));
            sum.saturating_add(w.saturating_mul(w))
        })
    }

    /// The cosine of `query` and `doc`, in thousandths, rounded to the nearest and at
    /// most [`PERMILLE`]; 0 when either has no weight. The root of each sum of squares
    /// is taken apart, so that no product of two of them is made.
    fn cosine<'b>(
        &self,
        query: &BTreeMap<&'b K, u64>,
        doc: &BTreeMap<&'b K, u64>,
    ) -> Cosine<'b, K> {
        let mut dot = 0u128;
        let mut shared = Vec::new();
        for (feature, tf) in query {
            if let Some(other) = doc.get(feature) {
                let idf = self.idf(feature);
                let product =
                    u128::from(weight(*tf, idf)).saturating_mul(u128::from(weight(*other, idf)));
                dot = dot.saturating_add(product);
                if idf > 0 {
                    shared.push(*feature);
                }
            }
        }
        let root = self
            .norm(query)
            .isqrt()
            .saturating_mul(self.norm(doc).isqrt());
        // A norm of nothing gives a cosine of nothing.
        let permille = u128::from(PERMILLE)
            .saturating_mul(dot)
            .saturating_add(root / 2)
            .checked_div(root)
            .map_or(0, |scaled| {
                u16::try_from(scaled.min(u128::from(PERMILLE))).unwrap_or(PERMILLE)
            });
        Cosine { permille, shared }
    }
}

/// The words of a member as a bag of its features.
fn bag_of_words(words: &BTreeMap<String, u64>) -> BTreeMap<&String, u64> {
    words.iter().map(|(word, tf)| (word, *tf)).collect()
}

/// A set of features as a bag, each once.
fn bag_of_set<K: Ord>(set: &BTreeSet<K>) -> BTreeMap<&K, u64> {
    set.iter().map(|feature| (feature, 1)).collect()
}

/// A candidate of the ranking, with what it shares with the query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Related {
    id: DocId,
    tags: Vec<Tag>,
    words: Vec<String>,
    artifacts: Vec<ArtifactKey>,
    /// The cosine of each signal, in thousandths: words, tags, artifacts. Only the
    /// order reads them; no answer shows them.
    permilles: [u16; 3],
}

impl Related {
    /// The document.
    pub fn id(&self) -> DocId {
        self.id
    }

    /// The tags it shares with the query, in their order.
    pub fn tags(&self) -> &[Tag] {
        &self.tags
    }

    /// The words it shares with the query, the rarest first (by how many members have
    /// each), then in their order.
    pub fn words(&self) -> &[String] {
        &self.words
    }

    /// The artifacts it shares with the query, in their order.
    pub fn artifacts(&self) -> &[ArtifactKey] {
        &self.artifacts
    }

    /// The score that orders it: the sum of its three cosines.
    fn score(&self) -> u32 {
        self.permilles.iter().map(|p| u32::from(*p)).sum()
    }

    /// The cosine of each signal, in thousandths (words, tags, artifacts): what the
    /// tests of the arithmetic read.
    #[cfg(test)]
    pub(crate) fn permilles(&self) -> (u16, u16, u16) {
        let [words, tags, artifacts] = self.permilles;
        (words, tags, artifacts)
    }
}

/// The candidates, in their order. Nothing is cut: how many an answer shows is the
/// answer's.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ranking(Vec<Related>);

impl Ranking {
    /// The candidates, in order.
    pub fn related(&self) -> &[Related] {
        &self.0
    }

    /// The candidates, in order, owned.
    pub fn into_vec(self) -> Vec<Related> {
        self.0
    }
}

/// The approved documents `query` is about, ranked: the one place the candidates, what
/// each shares and their order are decided.
///
/// It makes the features of every document of `shelf` (`Corpus`, crate-private): a
/// caller in this crate that ranks several times makes one `Corpus` and ranks with it.
///
/// - **Members.** Every valid document of `shelf`, whatever its standing, and the
///   query itself. The features of every document are those of the `Corpus` (made
///   once), and a document asked is counted once, by the features its query took from
///   there; the frequencies of every feature are counted over them.
/// - **Candidates.** The valid documents but the one asked whose standing in
///   `standings` is an approval ([`is_candidate`]); a document `standings` does not
///   list is none.
/// - **Listed.** A candidate whose score (the sum of its three cosines) is more than
///   0. So a candidate listed shares at least one feature of a weight more than
///   nothing, and one whose shared features round to a cosine of 0 in every signal is
///   not listed.
/// - **Reasons.** The features a candidate shares with the query whose weight is more
///   than nothing (an idf more than 0): a feature every member has is shared and not
///   told. Tags and artifacts in their order; words the rarest first, then in their
///   order. Every one is given; the answer cuts.
/// - **Order.** The score, the highest first; then the key of the document; then its
///   identity, since two documents can write one key.
pub fn rank(shelf: &Shelf, standings: &BTreeMap<DocId, Standing>, query: &RelatedQuery) -> Ranking {
    Corpus::of(shelf).rank(standings, query)
}

/// The features of every valid document of a shelf, each made once: the one place a
/// document is read for its features. What is counted of a document and what is left
/// out is decided in `Features::of_doc`, which only `Corpus::of` calls. A caller that
/// ranks several times makes one `Corpus` and asks it each time.
#[derive(Debug)]
pub(crate) struct Corpus<'s> {
    members: BTreeMap<DocId, Member<'s>>,
}

/// A valid document of the corpus, with its features.
#[derive(Debug)]
struct Member<'s> {
    doc: &'s Doc,
    features: Features,
}

impl<'s> Corpus<'s> {
    /// The corpus of `shelf`: every valid document of it ([`Shelf::docs`]), each with
    /// its `Features::of_doc`.
    pub(crate) fn of(shelf: &'s Shelf) -> Self {
        let members = shelf
            .docs()
            .iter()
            .map(|(id, doc)| {
                let features = Features::of_doc(shelf, doc);
                (*id, Member { doc, features })
            })
            .collect();
        Self { members }
    }

    /// The query of the document `id`: its features are those of its member, copied; or
    /// [`NoText`] when the corpus holds no member of it (it is not valid now, or no file
    /// holds it). The one place that decides whether a document asked has a text.
    pub(crate) fn query(&self, id: DocId) -> Result<RelatedQuery, NoText> {
        let member = self.members.get(&id).ok_or(NoText)?;
        Ok(RelatedQuery {
            subject: Subject::Doc(id),
            features: member.features.clone(),
        })
    }

    /// The ranking of `query`, by the rules of [`rank`]. The members are the members of
    /// the corpus but the document asked, and the query by the features it holds.
    pub(crate) fn rank(
        &self,
        standings: &BTreeMap<DocId, Standing>,
        query: &RelatedQuery,
    ) -> Ranking {
        let asked = query.doc();
        let others: Vec<(&Doc, &Features)> = self
            .members
            .iter()
            .filter(|(id, _)| Some(**id) != asked)
            .map(|(_, member)| (member.doc, &member.features))
            .collect();
        let members = || {
            others
                .iter()
                .map(|(_, features)| *features)
                .chain(std::iter::once(&query.features))
        };
        let n = count(members().count());
        let words = Signal::of(n, members().map(|member| member.words.keys()));
        let tags = Signal::of(n, members().map(|member| member.tags.iter()));
        let artifacts = Signal::of(n, members().map(|member| member.artifacts.iter()));
        let query_words = bag_of_words(&query.features.words);
        let query_tags = bag_of_set(&query.features.tags);
        let query_artifacts = bag_of_set(&query.features.artifacts);
        let mut ranked: Vec<(&DocKey, Related)> = others
            .iter()
            .filter(|(doc, _)| standings.get(&doc.id()).is_some_and(is_candidate))
            .filter_map(|(doc, features)| {
                let by_words = words.cosine(&query_words, &bag_of_words(&features.words));
                let by_tags = tags.cosine(&query_tags, &bag_of_set(&features.tags));
                let by_artifacts =
                    artifacts.cosine(&query_artifacts, &bag_of_set(&features.artifacts));
                let mut shared_words = by_words.shared;
                shared_words.sort_by_key(|word| (words.df(word), *word));
                let related = Related {
                    id: doc.id(),
                    tags: by_tags.shared.into_iter().cloned().collect(),
                    words: shared_words.into_iter().cloned().collect(),
                    artifacts: by_artifacts.shared.into_iter().cloned().collect(),
                    permilles: [by_words.permille, by_tags.permille, by_artifacts.permille],
                };
                (related.score() > 0).then_some((doc.key(), related))
            })
            .collect();
        ranked.sort_by_key(|(key, related)| (Reverse(related.score()), *key, related.id));
        Ranking(ranked.into_iter().map(|(_, related)| related).collect())
    }

    /// The corpus with the words of the member `id` replaced by those of `text`. It
    /// exists only so that a test can break, on purpose, the invariant that the features
    /// of a member are made from its document (to show that a query and a ranking read
    /// them from the corpus).
    #[cfg(test)]
    pub(crate) fn with_words(mut self, id: DocId, text: &str) -> Self {
        if let Some(member) = self.members.get_mut(&id) {
            member.features.words = tokens(text);
        }
        self
    }
}
