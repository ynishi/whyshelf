//! The answer of `doctor`: the signs of what the shelf costs to keep, each with the
//! commands to look further, and the same as text for a person.
//!
//! What is a finding, its threshold and the order are the model's
//! (`whyshelf_core::domain::shelf::doctor`); this module writes each in the words of
//! the wire, and the commands of each are made where every command is
//! ([`after_doctor`]).

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::Serialize;
use whyshelf_core::app::shelf::DoctorReport;
use whyshelf_core::domain::id::DocId;
use whyshelf_core::domain::shelf::doctor::{Finding, WholeListing};
use whyshelf_core::domain::shelf::stats::Origin;

use super::next::{after_doctor, after_doctor_cut};
use super::words::plural;
use super::{ArtifactNamed, ChangedOut, DocNamed, DocRef, HealthOut, Namer, NextRoot};

/// How many findings of one kind the answer shows, the costliest first, unless asked
/// for every one (`--all`). The model returns them all, in the order of the page of
/// `whyshelf_core::domain::shelf::doctor`; this is where an answer is cut.
const SHOWN_PER_KIND: usize = 20;

/// The answer of `doctor`: the signs of what the shelf costs to keep, each a fact of
/// the ledger, the declaration or a listing. It writes nothing, and nothing it finds
/// is an error.
#[derive(Debug, Serialize, JsonSchema)]
pub struct DoctorOut {
    /// The findings: `whole_files`, then `unlisted`, then `again_undeclared`, then
    /// `shared_artifact`, then `absent`, each kind in the order the page of
    /// `whyshelf_core::domain::shelf::doctor` gives (the costliest first), and only
    /// the first of each kind, as many as its `shown` in `counts`, unless every one
    /// was asked for (`--all`).
    pub findings: Vec<FindingOut>,
    /// For each kind, how many findings there are and how many of them `findings`
    /// holds.
    pub counts: CountsOut,
    /// The commands to look further into the answer as a whole, each as typed and
    /// carrying the run's `--root`, as the `next` of an origin of `stale` says of its
    /// commands: the one that shows every finding, when some are cut; none when none
    /// is.
    pub next: Vec<String>,
    /// The spaces whose adapter reads no selection, so no file was put to them,
    /// sorted.
    pub not_asked_spaces: Vec<String>,
    /// What is wrong around the documents.
    pub health: HealthOut,
    /// The records of the kind exempt that stand: neither withdrawn by a revocation,
    /// nor set aside by the rules of who may decide or by a conflict. They have no
    /// effect since 0.6.0; a release before it still reads them as exemptions.
    pub exemption_records: usize,
    /// The same as text for a person (`jq -r .drawing`), made from this answer alone;
    /// it says how many of each kind were cut, and how many records of the kind exempt
    /// stand when one or more does.
    pub drawing: String,
}

/// Declares the kinds of finding once, each with its variant of `Finding` (the same
/// name) and its word on the wire (the name of its field of [`CountsOut`] and, in
/// snake case, of the variant of [`FindingOut`]), and makes from that list:
///
/// - `Kind`, with `Kind::of`, which reads the kind of a `Finding` by one match that
///   names every variant, so a variant of `Finding` that is not declared here does
///   not build;
/// - `Kind::word`, the word of a kind;
/// - [`CountsOut`], a field of [`KindCountOut`] for each, and what reads and counts
///   it by kind (`of_mut`, `each`), so no other place maps the kinds by hand.
///
/// That the word is the `kind` the variant of `FindingOut` writes is a test of
/// `doctor_tests`: the two are written once each, here and by serde from the name of
/// the variant.
macro_rules! kinds {
    ($($(#[$doc:meta])* $variant:ident => $word:ident,)+) => {
        /// The kinds of finding, closed as `Finding` is.
        #[derive(Debug, Clone, Copy)]
        enum Kind {
            $($variant,)+
        }

        impl Kind {
            /// The kind of a finding.
            fn of(finding: &Finding) -> Self {
                match finding {
                    $(Finding::$variant { .. } => Kind::$variant,)+
                }
            }

            /// Its word on the wire.
            fn word(self) -> &'static str {
                match self {
                    $(Kind::$variant => stringify!($word),)+
                }
            }
        }

        /// How many findings of each kind there are, and how many are shown.
        #[derive(Debug, Default, Serialize, JsonSchema)]
        pub struct CountsOut {
            $($(#[$doc])* pub $word: KindCountOut,)+
        }

        impl CountsOut {
            /// The count of `kind`, to change.
            fn of_mut(&mut self, kind: Kind) -> &mut KindCountOut {
                match kind {
                    $(Kind::$variant => &mut self.$word,)+
                }
            }

            /// Every kind with its count, in the order of the answer.
            fn each(&self) -> impl Iterator<Item = (Kind, KindCountOut)> {
                [$((Kind::$variant, self.$word)),+].into_iter()
            }
        }
    };
}

kinds! {
    /// Files named whole where another space lists names in them.
    WholeFiles => whole_files,
    /// Files no listing could be made of.
    Unlisted => unlisted,
    /// Origins of approvals made again that no declaration names.
    AgainUndeclared => again_undeclared,
    /// Artifacts several documents stand on that changed under approvals made again.
    SharedArtifact => shared_artifact,
    /// Pinned names with nothing behind them now.
    Absent => absent,
}

/// The findings of one kind.
#[derive(Debug, Clone, Copy, Default, Serialize, JsonSchema)]
pub struct KindCountOut {
    /// How many there are.
    pub total: usize,
    /// How many of them the answer holds.
    pub shown: usize,
}

impl CountsOut {
    /// Meets a finding of `kind`: whether the answer holds it, which is so for the
    /// first [`SHOWN_PER_KIND`] of a kind, or for every one with `all`.
    fn take(&mut self, kind: Kind, all: bool) -> bool {
        let count = self.of_mut(kind);
        count.total += 1;
        let held = all || count.shown < SHOWN_PER_KIND;
        count.shown += usize::from(held);
        held
    }

    /// Whether any finding was cut.
    fn cut(&self) -> bool {
        self.each().any(|(_, count)| count.shown < count.total)
    }
}

/// One finding. Its `kind` is a word of the versioned wire, written from the sum type
/// `Finding` by the one match of this module.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FindingOut {
    /// A document names a file whole (a `Depends` link in the space `file`) where
    /// another space lists names in it, and names none of them.
    WholeFiles {
        /// The document.
        doc: DocRef,
        /// Its link that names the file.
        link: String,
        /// The file, a path under the root.
        file: String,
        /// The space that lists names in it.
        space: String,
        /// Whether the names listed are all of them.
        listing: WholeListingOut,
        /// How many approvals made again the file is an origin of.
        again: usize,
        /// The commands to look further, each as typed and carrying the run's
        /// `--root`, as the `next` of an origin of `stale` says of its commands.
        next: Vec<String>,
    },
    /// The adapter of a space could tell no name of a file (it listed nothing, a
    /// listing cut short or in parts found none, or the file could not be read): it is
    /// not read as a file with no name in it.
    Unlisted {
        /// The file, a path under the root.
        file: String,
        /// The space.
        space: String,
        /// Why.
        why: String,
        /// The commands to look further, each as typed and carrying the run's
        /// `--root`, as the `next` of an origin of `stale` says of its commands.
        next: Vec<String>,
    },
    /// A document or an artifact changed under approvals made again, at least as often
    /// as the threshold of the domain (`AGAIN_AT_LEAST` of
    /// `whyshelf_core::domain::shelf::doctor`), and no declaration (`judge same`, or
    /// `judge moved` to it) names it.
    AgainUndeclared {
        /// What changed, as `stats` names an origin.
        origin: ChangedOut,
        /// Under how many approvals made again, counted as the answer of `stats`
        /// counts them.
        count: usize,
        /// The commands to look further, each as typed and carrying the run's
        /// `--root`, as the `next` of an origin of `stale` says of its commands.
        next: Vec<String>,
    },
    /// An artifact two documents or more stand on changed under approvals made again.
    SharedArtifact {
        /// The artifact.
        artifact: ArtifactNamed,
        /// The documents whose `Depends` links name it.
        documents: Vec<DocRef>,
        /// Under how many approvals made again it changed.
        again: usize,
        /// The commands to look further, each as typed and carrying the run's
        /// `--root`, as the `next` of an origin of `stale` says of its commands.
        next: Vec<String>,
    },
    /// A name approvals that stand pinned something at has nothing behind it now: one
    /// of the names the answer of `moves` lists.
    Absent {
        /// The name.
        artifact: ArtifactNamed,
        /// The documents whose approvals pin it.
        documents: Vec<DocRef>,
        /// The commands to look further, each as typed and carrying the run's
        /// `--root`, as the `next` of an origin of `stale` says of its commands.
        next: Vec<String>,
    },
}

/// Whether the names a space listed in a file are all of them.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WholeListingOut {
    /// Every name there is.
    All,
    /// Those, and others may be there (the listing was cut, or the file holds what
    /// the adapter does not see).
    AtLeast {
        /// Why the listing is not the whole.
        why: String,
    },
}

/// The answer of `doctor`, its commands carrying the `--root` the run had (none when
/// that root is no text): the first [`SHOWN_PER_KIND`] findings of each kind, or every
/// one with `all`.
pub fn doctor(report: &DoctorReport, root: NextRoot<'_>, all: bool) -> DoctorOut {
    let namer = Namer(&report.names);
    let mut counts = CountsOut::default();
    let mut findings: Vec<FindingOut> = Vec::new();
    for finding in &report.findings.findings {
        if counts.take(Kind::of(finding), all) {
            findings.push(finding_out(finding, &namer, after_doctor(finding, root)));
        }
    }
    let not_asked_spaces: Vec<String> = report
        .findings
        .not_asked_spaces
        .iter()
        .map(ToString::to_string)
        .collect();
    let next = if counts.cut() {
        after_doctor_cut(root)
    } else {
        Vec::new()
    };
    let drawing = doctor_drawing(
        &findings,
        &counts,
        &next,
        &not_asked_spaces,
        report.exemption_records,
    );
    DoctorOut {
        findings,
        counts,
        next,
        not_asked_spaces,
        health: namer.health(&report.health),
        exemption_records: report.exemption_records,
        drawing,
    }
}

/// One finding in the words of the wire, with its commands `next`.
fn finding_out(finding: &Finding, namer: &Namer<'_>, next: Vec<String>) -> FindingOut {
    let docs =
        |ids: &BTreeSet<DocId>| -> Vec<DocRef> { ids.iter().map(|id| namer.doc(*id)).collect() };
    match finding {
        Finding::WholeFiles {
            doc,
            link,
            file,
            space,
            listing,
            again,
        } => FindingOut::WholeFiles {
            doc: namer.doc(*doc),
            link: link.to_string(),
            file: file.name().to_string(),
            space: space.to_string(),
            listing: match listing {
                WholeListing::All => WholeListingOut::All,
                WholeListing::AtLeast { why } => WholeListingOut::AtLeast {
                    why: why.to_string(),
                },
            },
            again: *again,
            next,
        },
        Finding::Unlisted { file, space, why } => FindingOut::Unlisted {
            file: file.name().to_string(),
            space: space.to_string(),
            why: why.to_string(),
            next,
        },
        Finding::AgainUndeclared { origin, count } => FindingOut::AgainUndeclared {
            origin: match origin {
                Origin::Doc { doc, .. } => ChangedOut::Doc(DocNamed {
                    doc: namer.doc(*doc),
                }),
                Origin::Artifact(artifact) => ChangedOut::Artifact(ArtifactNamed::of(artifact)),
            },
            count: *count,
            next,
        },
        Finding::SharedArtifact {
            artifact,
            documents,
            again,
        } => FindingOut::SharedArtifact {
            artifact: ArtifactNamed::of(artifact),
            documents: docs(documents),
            again: *again,
            next,
        },
        Finding::Absent { name, documents } => FindingOut::Absent {
            artifact: ArtifactNamed::of(name),
            documents: docs(documents),
            next,
        },
    }
}

/// A document as the text names it: its key, or its identity when it has none.
fn doc_word(doc: &DocRef) -> &str {
    doc.key.as_deref().unwrap_or(doc.id.as_str())
}

/// The text of `doctor`: a line per finding, in the order of the answer, then how many
/// of each kind were cut, the spaces not asked, and, when there is one or more, how
/// many records of the kind exempt stand.
fn doctor_drawing(
    findings: &[FindingOut],
    counts: &CountsOut,
    next: &[String],
    not_asked_spaces: &[String],
    exemption_records: usize,
) -> String {
    let mut text = String::new();
    if findings.is_empty() {
        text.push_str("no finding\n");
    }
    for finding in findings {
        let line = match finding {
            FindingOut::WholeFiles {
                doc,
                link,
                file,
                space,
                listing,
                again,
                ..
            } => {
                let some = match listing {
                    WholeListingOut::All => String::new(),
                    WholeListingOut::AtLeast { why } => format!(" (at least those: {why})"),
                };
                // A file that never changed under an approval made again has no cost
                // to tell yet.
                let changed = match again {
                    0 => String::new(),
                    n => format!("; it changed under {n} approval{} made again", plural(*n)),
                };
                format!(
                    "whole file: {} names {file} whole in `{link}` and none of the names `{space}` lists in it{some}{changed}",
                    doc_word(doc),
                )
            }
            FindingOut::Unlisted {
                file, space, why, ..
            } => format!("unlisted: `{space}` could list nothing of {file}: {why}"),
            FindingOut::AgainUndeclared { origin, count, .. } => {
                let what = match origin {
                    ChangedOut::Doc(named) => doc_word(&named.doc).to_owned(),
                    ChangedOut::Artifact(named) => format!("{} {}", named.space, named.name),
                };
                format!(
                    "made again, undeclared: {what} changed under {count} approval{} made again, and no declaration names it",
                    plural(*count)
                )
            }
            FindingOut::SharedArtifact {
                artifact,
                documents,
                again,
                ..
            } => format!(
                "shared: {} {} is stood on by {} documents ({}) and changed under {again} approval{} made again",
                artifact.space,
                artifact.name,
                documents.len(),
                documents
                    .iter()
                    .map(doc_word)
                    .collect::<Vec<_>>()
                    .join(", "),
                plural(*again)
            ),
            FindingOut::Absent {
                artifact,
                documents,
                ..
            } => format!(
                "absent: {} {} has nothing there now, pinned by {}",
                artifact.space,
                artifact.name,
                documents
                    .iter()
                    .map(doc_word)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        };
        text.push_str(&line);
        text.push('\n');
    }
    let how = match next.first() {
        Some(command) => format!("`{command}` shows every one"),
        None => "`--all` shows every one".to_owned(),
    };
    for (kind, count) in counts.each() {
        if count.shown < count.total {
            text.push_str(&format!(
                "cut: {} of {} {} not shown (the costliest are above); {how}\n",
                count.total - count.shown,
                count.total,
                kind.word()
            ));
        }
    }
    if !not_asked_spaces.is_empty() {
        text.push_str(&format!("not asked: {}\n", not_asked_spaces.join(", ")));
    }
    if exemption_records > 0 {
        let (stand, have) = if exemption_records == 1 {
            ("stands", "it has")
        } else {
            ("stand", "they have")
        };
        text.push_str(&format!(
            "{exemption_records} record{} of the kind exempt {stand} in the ledger; {have} no effect since 0.6.0\n",
            plural(exemption_records)
        ));
    }
    text
}
