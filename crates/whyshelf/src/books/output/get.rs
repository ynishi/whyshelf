//! The answer of `get` ([`GetOut`]): a document as every answer shows it, its
//! content (its fields as JSON values, its links and its body), where the failure of
//! its approval starts, what is wrong around the documents, and what of the
//! reinterpretations of its approvals is settled.

use schemars::JsonSchema;
use serde::Serialize;
use serde_json::Value;
use whyshelf_core::app::shelf::GetReport;
use whyshelf_core::domain::shelf::coverage::{DocCover, DocStands};
use whyshelf_core::domain::shelf::doc::{Doc, FieldValue};
use whyshelf_core::domain::shelf::ledger::SettledReinterpretation;

use super::cause::SeverityOut;
use super::doc::artifact_target;
use super::{DocRef, HealthOut, LinkOut, Namer, RootOut, RowOut};

/// A document's content.
#[derive(Debug, Serialize, JsonSchema)]
pub struct DocOut {
    /// The fields, by name.
    pub fields: serde_json::Map<String, Value>,
    /// The links.
    pub links: Vec<LinkOut>,
    /// The body.
    pub body: String,
}

/// The answer of `get`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct GetOut {
    /// The document.
    pub row: RowOut,
    /// Its content, when it is valid.
    pub content: Option<DocOut>,
    /// Where the failure of its approval starts.
    pub roots: Vec<RootOut>,
    /// Each covering link into the document's book, in the order the declaration
    /// writes the books and links, with how the document stands with it; empty for a
    /// document decided against and for a document of a book no covering link points
    /// into. A link whose `where` does not select the document says `not_selected`:
    /// the document is then no gap of it.
    pub covering: Vec<CoveringOut>,
    /// What is wrong around the documents.
    pub health: HealthOut,
    /// The declarations of reinterpretations and the records of their hashes of its
    /// approvals that are settled, in the order of the records; none when there is
    /// none. They stay in the ledger and ask for nothing.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub settled: Vec<SettledOut>,
}

/// How a document stands with one covering link into its book.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CoveringOut {
    /// The book that declares the link.
    pub book: String,
    /// The covering link.
    pub link: String,
    /// How strongly the link expects the documents it selects to be reached: `warn`
    /// or `error`.
    pub severity: SeverityOut,
    /// How the document stands with the link.
    pub stands: StandsOut,
    /// For `reached`, the documents that reach it through the link; empty for `gap`
    /// and `not_selected`.
    pub reached_by: Vec<DocRef>,
}

/// How a document stands with a covering link into its book.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum StandsOut {
    /// The link expects the document and a document that counts reaches it.
    Reached,
    /// The link expects the document and nobody reaches it.
    Gap,
    /// The link does not expect the document: no gap.
    NotSelected,
}

impl Namer<'_> {
    /// The one place a [`DocCover`] is made into the form of an answer: the words of
    /// how the document stands are all it decides.
    fn covering(&self, cover: &DocCover) -> CoveringOut {
        let (stands, reached_by) = match cover.stands() {
            DocStands::Reached(from) => (
                StandsOut::Reached,
                from.iter().map(|id| self.doc(*id)).collect(),
            ),
            DocStands::Gap => (StandsOut::Gap, Vec::new()),
            DocStands::NotSelected => (StandsOut::NotSelected, Vec::new()),
        };
        CoveringOut {
            book: cover.link().book().to_string(),
            link: cover.link().link().to_string(),
            severity: cover.severity().into(),
            stands,
            reached_by,
        }
    }
}

/// A declaration or a hash record of a reinterpretation that is settled, by `how`.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "how", rename_all = "snake_case")]
pub enum SettledOut {
    /// `record`, a declaration of a step, is settled: `by`, another declaration of the
    /// step, applies.
    Superseded {
        /// The declaration settled.
        record: String,
        /// The declaration that applies.
        by: String,
    },
    /// `record`, a hash record, has no declaration that stands.
    Unused {
        /// The record of hashes.
        record: String,
    },
    /// An entry of `record`, a hash record of `declaration`, names no pin raised.
    EntryIgnored {
        /// The record of hashes.
        record: String,
        /// Its declaration.
        declaration: String,
        /// The link the entry names.
        link: String,
        /// The name of the artifact the entry names.
        artifact: String,
        /// Its space.
        space: String,
    },
}

/// What is settled, as the answer says it.
fn settled(settled: &SettledReinterpretation) -> SettledOut {
    match settled {
        SettledReinterpretation::Superseded { declaration, by } => SettledOut::Superseded {
            record: declaration.to_string(),
            by: by.to_string(),
        },
        SettledReinterpretation::Unused { record } => SettledOut::Unused {
            record: record.to_string(),
        },
        SettledReinterpretation::EntryIgnored {
            record,
            declaration,
            link,
            artifact,
        } => SettledOut::EntryIgnored {
            record: record.to_string(),
            declaration: declaration.to_string(),
            link: link.to_string(),
            artifact: artifact.name().to_string(),
            space: artifact.space().to_string(),
        },
    }
}

impl Namer<'_> {
    fn content(&self, doc: &Doc) -> DocOut {
        DocOut {
            fields: doc
                .fields()
                .iter()
                .map(|(name, value)| (name.to_string(), field(value)))
                .collect(),
            links: doc
                .links()
                .iter()
                .map(|(name, link)| LinkOut {
                    name: name.to_string(),
                    targets: link.states().iter().map(|s| self.target(s)).collect(),
                })
                .chain(doc.artifact_links().iter().map(|(name, link)| LinkOut {
                    name: name.to_string(),
                    targets: link.artifacts().iter().map(artifact_target).collect(),
                }))
                .collect(),
            body: doc.body().to_owned(),
        }
    }
}

/// The answer of `get`.
pub fn get(report: &GetReport) -> GetOut {
    let namer = Namer(&report.names);
    GetOut {
        row: namer.row(&report.row),
        content: report.doc.as_ref().map(|d| namer.content(d)),
        roots: report.roots.iter().map(|r| namer.root(r)).collect(),
        covering: report.covering.iter().map(|c| namer.covering(c)).collect(),
        health: namer.health(&report.health),
        settled: report.settled.iter().map(settled).collect(),
    }
}

fn field(value: &FieldValue) -> Value {
    match value {
        FieldValue::Text(s) => Value::String(s.as_str().to_owned()),
        FieldValue::Line(s) => Value::String(s.as_str().to_owned()),
        FieldValue::Integer(n) => Value::from(*n),
        FieldValue::Bool(b) => Value::Bool(*b),
        FieldValue::TextList(items) => Value::Array(
            items
                .iter()
                .map(|item| Value::String(item.as_str().to_owned()))
                .collect(),
        ),
        FieldValue::Enum(word) => Value::String(word.as_str().to_owned()),
        // The words in the order of the words, as a pin's canon lists them.
        FieldValue::Tags(words) => Value::Array(
            words
                .iter()
                .map(|word| Value::String(word.as_str().to_owned()))
                .collect(),
        ),
    }
}
