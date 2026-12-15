//! The answer of `related` ([`RelatedOut`]): what was asked, and the approved documents
//! it is about, in the order of the ranking, each with what it shares with it; the
//! first [`SHOWN`] of them, and the first [`WORDS_SHOWN`] words of each, unless every
//! one is asked for (`--all`). With a place (`--place`), only the candidates the place
//! admits, in the same order, and what the place selected.
//!
//! The candidates, what each shares and their order are the model's
//! (`whyshelf_core::domain::shelf::related`); this module cuts and writes them, and the
//! command that shows every one is made where every command is (`after_related_cut`).

use schemars::JsonSchema;
use serde::Serialize;
use whyshelf_core::app::shelf::RelatedReport;
use whyshelf_core::domain::shelf::freshness::StandingKind;
use whyshelf_core::domain::shelf::related::{Asked, Draft, DraftArtifact, Related, Tag};

use super::doctor::KindCountOut;
use super::next::{RelatedAgain, RelatedAgainAsk, after_related_cut};
use super::place::PlacesOut;
use super::{ArtifactNamed, DocRef, HealthOut, Namer, NextRoot, standing};
use crate::books::args::RelatedAsk;
use crate::books::new_lines::TextSource;

/// How many candidates the answer shows, the most related first, unless asked for
/// every one (`--all`). The model returns them all; this is where an answer is cut.
pub const SHOWN: usize = 10;

/// How many of the words a candidate shares the answer shows, the rarest first, unless
/// asked for every one (`--all`).
pub const WORDS_SHOWN: usize = 10;

/// The answer of `related`: the approved documents a document or a draft is about,
/// ranked, each with what it shares with it. It writes nothing, and the order is no
/// number: a person or an agent reads the candidates and decides.
#[derive(Debug, Serialize, JsonSchema)]
pub struct RelatedOut {
    /// What was asked: a document, or a draft (whose text is not given back).
    pub query: QueryOut,
    /// The candidates, the most related first: the documents an approval stands about,
    /// at any freshness, that share with what was asked a tag, a word or an artifact
    /// that not every document has. A candidate is listed only when its score is more
    /// than nothing: one whose every share rounds to nothing is not listed. Their order
    /// is the ranking, and no score is given. Only the first, as many as `shown` in
    /// `counts`, unless every one was asked for (`--all`).
    pub related: Vec<RelatedDocOut>,
    /// How many candidates there are, and how many of them `related` holds.
    pub counts: KindCountOut,
    /// The command that shows every candidate and every word, as typed and carrying the
    /// run's `--root`, when some are cut: the command asked, with `--all`. None when
    /// nothing is cut, for a draft read from the standard input (which cannot be read
    /// again), and when the root is no text.
    pub next: Vec<String>,
    /// What the places asked selected: the artifacts that put each candidate in them,
    /// and those whose place cannot be told, of every candidate the ranking made, not
    /// only those shown. Only when a place was asked (`--place`); then `related`
    /// holds the candidates it admits, in the order the ranking gave, and `counts`
    /// counts them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub places: Option<PlacesOut>,
    /// What is wrong around the documents of the whole project: a file that is no valid
    /// document is no candidate, and is told here.
    pub health: HealthOut,
}

/// What `related` was asked: one key, `doc` or `draft`.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum QueryOut {
    /// A document, of any standing.
    Doc(DocRef),
    /// A draft that is no document yet.
    Draft(DraftOut),
}

/// A draft, as it was read: its tags and its artifacts. Its text is not given back.
#[derive(Debug, Serialize, JsonSchema)]
pub struct DraftOut {
    /// Each word given as a tag, in each vocabulary that has it, sorted by vocabulary
    /// and word.
    pub tags: Vec<TagOut>,
    /// Each name given as an artifact, in the order given, with the artifacts it is
    /// taken as.
    pub artifacts: Vec<DraftNameOut>,
}

/// A tag: a word of a vocabulary.
#[derive(Debug, Serialize, JsonSchema)]
pub struct TagOut {
    /// The vocabulary.
    pub vocabulary: String,
    /// The word.
    pub word: String,
}

/// A name a draft gives, and the artifacts it is taken as.
#[derive(Debug, Serialize, JsonSchema)]
pub struct DraftNameOut {
    /// The name, as given.
    pub name: String,
    /// The name in each space a document writes it in, by space; none when no document
    /// writes it, which is no error.
    pub keys: Vec<ArtifactNamed>,
}

/// One candidate, and what it shares with what was asked. Only what has a weight is
/// given: a tag, a word or an artifact every document has is shared and not given.
#[derive(Debug, Serialize, JsonSchema)]
pub struct RelatedDocOut {
    /// The document.
    pub doc: DocRef,
    /// Where its approval stands: `fresh`, `awaiting`, `expired`, `stale` or `broken`.
    pub standing: &'static str,
    /// Every tag it shares, sorted by vocabulary and word.
    pub tags: Vec<TagOut>,
    /// The words it shares.
    pub words: WordsOut,
    /// Every artifact it shares, sorted by space and name.
    pub artifacts: Vec<ArtifactNamed>,
}

/// The words a candidate shares with what was asked.
#[derive(Debug, Serialize, JsonSchema)]
pub struct WordsOut {
    /// The words, the rarest first (held by the fewest documents), then sorted; only
    /// the first, unless every one was asked for (`--all`).
    pub shared: Vec<String>,
    /// How many words it shares, those not in `shared` included.
    pub count: usize,
}

/// The answer of `related`, its command carrying the `--root` the run had (none when
/// that root is no text): the first [`SHOWN`] candidates, and the first [`WORDS_SHOWN`]
/// words of each, or every one when `ask` asks for all.
pub fn related(report: &RelatedReport, ask: &RelatedAsk, root: NextRoot<'_>) -> RelatedOut {
    let namer = Namer(&report.names);
    let all = ask.all();
    let held = if all { report.related.len() } else { SHOWN };
    let mut words_cut = false;
    let related: Vec<RelatedDocOut> = report
        .related
        .iter()
        .take(held)
        .map(|row| {
            let (out, cut) = related_doc(&row.related, row.row.standing.kind(), &namer, all);
            words_cut |= cut;
            out
        })
        .collect();
    let counts = KindCountOut {
        total: report.related.len(),
        shown: related.len(),
    };
    let next = match again(report, ask) {
        Some(asked) if words_cut || counts.shown < counts.total => after_related_cut(asked, root),
        Some(_) | None => Vec::new(),
    };
    RelatedOut {
        query: query(report, &namer),
        related,
        counts,
        next,
        places: report
            .places
            .as_ref()
            .map(|in_place| namer.places(in_place)),
        health: namer.health(&report.health),
    }
}

/// What was asked, in the words of the wire.
fn query(report: &RelatedReport, namer: &Namer<'_>) -> QueryOut {
    match report.query.asked() {
        Asked::Doc(id) => QueryOut::Doc(namer.doc(id)),
        Asked::Draft(draft) => QueryOut::Draft(draft_out(draft)),
    }
}

fn draft_out(draft: &Draft) -> DraftOut {
    DraftOut {
        tags: draft.tags().iter().map(tag_out).collect(),
        artifacts: draft.artifacts().iter().map(draft_name).collect(),
    }
}

fn draft_name(artifact: &DraftArtifact) -> DraftNameOut {
    DraftNameOut {
        name: artifact.name().to_string(),
        keys: artifact.keys().iter().map(ArtifactNamed::of).collect(),
    }
}

fn tag_out(tag: &Tag) -> TagOut {
    TagOut {
        vocabulary: tag.vocabulary().to_string(),
        word: tag.word().to_string(),
    }
}

/// One candidate in the words of the wire, and whether some of its words were cut: the
/// one place a candidate is written, for `related` and for the documents `check` lists
/// as not met. `standing` is where its approval stands, and the first [`WORDS_SHOWN`]
/// of its words are given unless `all`.
pub(super) fn related_doc(
    related: &Related,
    standing_of: StandingKind,
    namer: &Namer<'_>,
    all: bool,
) -> (RelatedDocOut, bool) {
    let words = related.words();
    let held = if all { words.len() } else { WORDS_SHOWN };
    let shared: Vec<String> = words.iter().take(held).cloned().collect();
    let cut = shared.len() < words.len();
    let out = RelatedDocOut {
        doc: namer.doc(related.id()),
        standing: standing(standing_of),
        tags: related.tags().iter().map(tag_out).collect(),
        words: WordsOut {
            shared,
            count: words.len(),
        },
        artifacts: related.artifacts().iter().map(ArtifactNamed::of).collect(),
    };
    (out, cut)
}

/// What was asked, as the command that asks it again writes it: the document of the
/// answer by its identity and key, or the draft of the file, with its words and names.
/// None for a draft read from the standard input, which cannot be read again.
/// The places asked go with either, in the order given.
fn again<'a>(report: &'a RelatedReport, ask: &'a RelatedAsk) -> Option<RelatedAgainAsk<'a>> {
    let places = ask.places();
    match (report.query.asked(), ask) {
        (Asked::Doc(id), RelatedAsk::Doc { .. }) => Some(RelatedAgainAsk {
            what: RelatedAgain::Doc {
                id,
                key: report.names.key_of(id),
            },
            places,
        }),
        (
            Asked::Draft(_),
            RelatedAsk::Draft {
                source: TextSource::Stdin,
                ..
            },
        ) => None,
        (
            Asked::Draft(_),
            RelatedAsk::Draft {
                source: TextSource::File(path),
                tags,
                artifacts,
                ..
            },
        ) => Some(RelatedAgainAsk {
            what: RelatedAgain::DraftFile {
                path,
                tags,
                artifacts,
            },
            places,
        }),
        // Cannot happen: the dispatch makes the request from this ask, and the use case
        // answers a document for a document and a draft for a draft. Were the two of
        // different kinds, no command would ask it again, so the answer has no `next`.
        (Asked::Doc(_), RelatedAsk::Draft { .. }) | (Asked::Draft(_), RelatedAsk::Doc { .. }) => {
            None
        }
    }
}
