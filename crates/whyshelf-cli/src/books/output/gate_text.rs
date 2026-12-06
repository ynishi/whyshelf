//! The answer of `gate` in words ([`text`]): Markdown that a person reads on a pull
//! request (a job's summary renders it), and that any other host shows as text. It is
//! drawn from the answer ([`GateOut`]) and the lines the core's rules gave
//! ([`GateTextFacts`]): it says what they hold, decides nothing, and reads no clock and
//! no environment, so the same answer is the same text. The answer and the exit are
//! what a program reads; this is for a person.
//!
//! A name that comes from the project (a key, a path, a reference, an object name) is
//! in a code span ([`code`]), and the `|` of a cell of the table is escaped ([`cell`]).
//! A list shows its first [`SHOWN`] and points at the rest in the JSON.

use whyshelf_core::app::shelf::{GateReport, PartView};
use whyshelf_core::domain::shelf::change_gate::{Part, WITHIN_KEY};

use super::contrast::{GapOut, LinkSideOut, OnSidesOut, OnlyGapsOut};
use super::gate::{
    AgainOut, ChangeFaultOut, ChangeOut, EndOut, GateOut, NamedOut, OutcomeOut, PartOut, PartsOut,
    SkipOut, UnwritableOut,
};
use super::impact::VerdictOut;
use super::stale::{OriginOut, StartOut, origin_details, stale_untold_sentences};
use super::step::EffectOut;
use super::{BooksCheckOut, ContrastOut, DocRef, ErrorOut, FmtOut, ImpactOut, StaleOut};

/// How many items of a list the text shows; the rest are counted, with where they are
/// in the JSON.
const SHOWN: usize = 20;

/// How many characters of an object name the text shows.
const SHORT: usize = 7;

/// The sentences and details of the part `approvals` that the core's rules produced, which
/// the text places and does not derive: the text decides neither which names share a
/// cause nor which cause an origin starts with. Made from the report of the part
/// ([`facts`]), never part of the JSON; empty when the part did not answer.
#[derive(Debug, Default)]
pub(super) struct GateTextFacts {
    /// The sentence of each cause of the names that cannot be told now, in the order the
    /// causes first appear in `unknown`, without the `warning: ` of a line on stderr.
    pub(super) untold_sentences: Vec<String>,
    /// The sentence of the cause each origin starts with, in the order of `origins`;
    /// none for an origin no cause is under.
    pub(super) origin_details: Vec<Option<String>>,
}

/// What the text of the answer takes besides the answer, made from the report of the
/// part `approvals` when it answered; none otherwise.
pub(super) fn facts(report: &GateReport) -> GateTextFacts {
    match report.approvals() {
        PartView::Answered(stale) => GateTextFacts {
            untold_sentences: stale_untold_sentences(&stale.unknown),
            origin_details: origin_details(stale),
        },
        PartView::Skipped(_) | PartView::Error(_) => GateTextFacts::default(),
    }
}

/// The answer of `gate` in words.
pub(super) fn text(out: &GateOut, facts: &GateTextFacts) -> String {
    let mut blocks = vec![heading(out.outcome), compared(out), table(&out.parts)];
    let not_asked = not_asked(&out.parts);
    if out.outcome == OutcomeOut::Passes {
        let mut passing = passing(&out.parts);
        if let Some(sentence) = &not_asked {
            passing.push('\n');
            passing.push_str(sentence);
        }
        blocks.push(passing);
    } else {
        blocks.extend(
            Part::ALL
                .iter()
                .filter_map(|part| part_section(out, facts, *part)),
        );
        blocks.extend(not_asked);
    }
    blocks.extend(gaps_added(&out.parts));
    blocks.push(again(&out.again));
    let mut text = blocks.join("\n\n");
    text.push('\n');
    text
}

/// A text as a code span: its fence one backtick longer than the longest run of
/// backticks in it, with a space inside each end when the text starts or ends with a
/// backtick, or with a space a reader would otherwise drop.
pub(super) fn code(text: &str) -> String {
    let fence = "`".repeat(longest_run(text, '`') + 1);
    let padded = text.starts_with('`')
        || text.ends_with('`')
        || (text.starts_with(' ') && text.ends_with(' ') && !text.trim().is_empty());
    if padded {
        format!("{fence} {text} {fence}")
    } else {
        format!("{fence}{text}{fence}")
    }
}

/// A text as a fenced code block of info string `info` (none when empty): its fence
/// one backtick longer than the longest run of backticks in it, and at least three.
fn code_block(info: &str, text: &str) -> String {
    let fence = "`".repeat(longest_run(text, '`').max(2) + 1);
    format!("{fence}{info}\n{text}\n{fence}")
}

/// A text as it is put in a cell of the table: on one line, each `|` escaped.
pub(super) fn cell(text: &str) -> String {
    text.replace('\n', " ").replace('|', "\\|")
}

/// The longest run of `of` in `text`.
fn longest_run(text: &str, of: char) -> usize {
    let (mut longest, mut run) = (0, 0);
    for c in text.chars() {
        if c == of {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    longest
}

/// The first [`SHORT`] characters of an object name.
fn short(name: &str) -> &str {
    name.get(..SHORT).unwrap_or(name)
}

/// A count with its noun: `1 fault`, `2 faults`.
fn counted(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

/// A document as the text names it: its key, else its identity.
fn label(doc: &DocRef) -> String {
    doc.key.clone().unwrap_or_else(|| doc.id.clone())
}

/// What is left of a list of `total` after the first [`SHOWN`], with where the list
/// is in the JSON; none when nothing is left.
fn more(total: usize, path: &str) -> Option<String> {
    (total > SHOWN).then(|| format!("and {} more: {}", total - SHOWN, code(path)))
}

/// The first [`SHOWN`] items, one bullet each, then what is left ([`more`]).
fn bullets(items: impl IntoIterator<Item = String>, path: &str) -> Vec<String> {
    let items: Vec<String> = items.into_iter().collect();
    let mut lines: Vec<String> = items
        .iter()
        .take(SHOWN)
        .map(|item| format!("- {item}"))
        .collect();
    lines.extend(more(items.len(), path).map(|more| format!("- {more}")));
    lines
}

/// The first [`SHOWN`] items in one line, joined by commas, then what is left
/// ([`more`]).
fn inline(items: impl IntoIterator<Item = String>, path: &str) -> String {
    let items: Vec<String> = items.into_iter().collect();
    let mut shown: Vec<String> = items.iter().take(SHOWN).cloned().collect();
    shown.extend(more(items.len(), path));
    shown.join(", ")
}

/// The heading: the outcome alone.
fn heading(outcome: OutcomeOut) -> String {
    let heading = match outcome {
        OutcomeOut::Passes => "## whyshelf gate: passes",
        OutcomeOut::Fails => "## whyshelf gate: does not pass",
        OutcomeOut::Unanswered { .. } => "## whyshelf gate: could not answer",
    };
    heading.to_owned()
}

/// What was compared, and the documents the change names.
fn compared(out: &GateOut) -> String {
    match &out.change {
        None => {
            "No base was given: the ledger and the documents named were not asked about.".to_owned()
        }
        Some(change) => {
            let way = match change {
                ChangeOut::Git { way, .. } | ChangeOut::Files { way, .. } => way,
            };
            format!("The change {}. {}", code(way), named_sentence(&out.named))
        }
    }
}

/// The documents the change names, in one sentence.
fn named_sentence(named: &NamedOut) -> String {
    match named {
        NamedOut::None => "No document was named for it.".to_owned(),
        NamedOut::Flag { refs } => format!(
            "Documents named for it by {}: {}.",
            code("--within"),
            inline(refs.iter().map(|r| code(r)), "named.refs")
        ),
        NamedOut::Declared { refs, .. } => format!(
            "Documents named for it by {} trailers: {}.",
            code(WITHIN_KEY),
            inline(
                refs.iter().map(|r| {
                    let commits: Vec<String> =
                        r.commits.iter().map(|commit| code(short(commit))).collect();
                    format!("{} (of {})", code(&r.reference), commits.join(", "))
                }),
                "named.refs"
            )
        ),
        NamedOut::Unreadable { commit, word, .. } => format!(
            "The {} trailer of {} writes {}, which is no reference.",
            code(WITHIN_KEY),
            code(short(commit)),
            code(word)
        ),
        NamedOut::Unread { .. } => format!(
            "The {} trailers of the change could not be read: see the part within.",
            code(WITHIN_KEY)
        ),
    }
}

/// The table of the parts, in the order of the parts.
fn table(parts: &PartsOut) -> String {
    let mut lines = vec!["| part | answer |".to_owned(), "|---|---|".to_owned()];
    for part in Part::ALL {
        lines.push(format!(
            "| {} | {} |",
            part.word(),
            cell(&part_cell(parts, *part))
        ));
    }
    lines.join("\n")
}

/// The answer of one part in the table. Each part's sentence of its own: a part the
/// library adds does not build here until it has one.
pub(super) fn part_cell(parts: &PartsOut, part: Part) -> String {
    match part {
        Part::Check => cell_of(&parts.check, "passes", |check| {
            format!(
                "does not pass: {}",
                counted(check.faults.len(), "fault", "faults")
            )
        }),
        Part::Form => cell_of(&parts.form, "passes", |form| {
            format!(
                "does not pass: {} not in the form",
                counted(not_in_form(form), "file", "files")
            )
        }),
        Part::Approvals => cell_of(
            &parts.approvals,
            "passes: no approval stops holding",
            approvals_cell,
        ),
        Part::Ledger => cell_of(&parts.ledger, "passes: kept whole", ledger_cell),
        Part::Within => cell_of(
            &parts.within,
            "passes: nothing reached outside the documents named",
            within_cell,
        ),
    }
}

/// The cell of a part: `passes`, what `fails` says of its answer, or why it has none.
fn cell_of<A>(part: &PartOut<A>, passes: &str, fails: impl FnOnce(&A) -> String) -> String {
    match part {
        PartOut::Passes { .. } => passes.to_owned(),
        PartOut::Fails { answer } => fails(answer),
        PartOut::Skipped {
            why: SkipOut::NoBase,
        } => "not asked: no base".to_owned(),
        PartOut::Skipped {
            why: SkipOut::NoneNamed,
        } => "not asked: no document named".to_owned(),
        PartOut::FaultOfChange {
            fault: ChangeFaultOut::Unreadable,
        } => format!(
            "does not pass: a {} trailer is no reference",
            code(WITHIN_KEY)
        ),
        PartOut::FaultOfChange {
            fault: ChangeFaultOut::NamesNothing { reference, .. },
        } => format!("does not pass: {} names no document", code(reference)),
        PartOut::Unanswered { error, .. } => {
            format!("could not answer: {}", first_message(error))
        }
    }
}

/// The first message of an error: the error itself.
fn first_message(error: &ErrorOut) -> &str {
    error.messages.first().map_or("", String::as_str)
}

/// How many files are not in the form: those `fmt` would write, and those it would
/// leave alone.
fn not_in_form(form: &FmtOut) -> usize {
    form.not_in_form.as_ref().map_or(0, Vec::len) + form.left_alone.len()
}

fn approvals_cell(stale: &StaleOut) -> String {
    let (held, origins, untold) = (stale.stale.len(), stale.origins.len(), stale.unknown.len());
    let cannot = format!("{} cannot be told now", counted(untold, "name", "names"));
    if held == 0 {
        return format!("does not pass: {cannot}");
    }
    let hold = if held == 1 {
        "approval no longer holds"
    } else {
        "approvals no longer hold"
    };
    let mut cell = format!(
        "does not pass: {held} {hold}, from {}",
        counted(origins, "origin", "origins")
    );
    if untold > 0 {
        cell.push_str("; ");
        cell.push_str(&cannot);
    }
    cell
}

fn ledger_cell(contrast: &ContrastOut) -> String {
    let ledger = &contrast.ledger;
    if ledger.kept == "cannot_tell" {
        format!(
            "does not pass: {} of the ledger cannot be read",
            counted(ledger.unreadable.len(), "file", "files")
        )
    } else {
        format!(
            "does not pass: {} gone from the ledger",
            counted(ledger.lost.len(), "record", "records")
        )
    }
}

fn within_cell(impact: &ImpactOut) -> String {
    let (outside, unreadable) = impact.within.as_ref().map_or((0, false), |within| {
        (
            within.docs.iter().filter(|doc| !doc.passes).count(),
            within.unreadable.is_some(),
        )
    });
    if outside == 0 {
        return "does not pass: some files cannot be read".to_owned();
    }
    let mut cell = format!(
        "does not pass: {} reached outside the reach of the documents named",
        counted(outside, "document", "documents")
    );
    if unreadable {
        cell.push_str("; some files cannot be read");
    }
    cell
}

/// What a gate that passes says: the parts of the change that were asked.
fn passing(parts: &PartsOut) -> String {
    let ledger = !matches!(parts.ledger, PartOut::Skipped { .. });
    let within = !matches!(parts.within, PartOut::Skipped { .. });
    let sentence = match (ledger, within) {
        (true, true) => {
            "No approval stops holding, the ledger is kept whole, and nothing was reached outside the documents named."
        }
        (true, false) => "No approval stops holding, and the ledger is kept whole.",
        (false, _) => "No approval stops holding.",
    };
    sentence.to_owned()
}

/// What was not asked, and how to ask it; none when every part was asked.
fn not_asked(parts: &PartsOut) -> Option<String> {
    if matches!(
        parts.ledger,
        PartOut::Skipped {
            why: SkipOut::NoBase
        }
    ) {
        Some(format!(
            "Whether the ledger is kept whole and whether the change stays inside the documents it is meant for were not asked: no base was given ({} or {}).",
            code("--since"),
            code("--before")
        ))
    } else if matches!(
        parts.within,
        PartOut::Skipped {
            why: SkipOut::NoneNamed
        }
    ) {
        Some(format!(
            "Whether the change stays inside the documents it is meant for was not asked: name them with a trailer {} in a commit of the change, or with {}.",
            code(&format!("{WITHIN_KEY}: <doc>, <doc>")),
            code("--within")
        ))
    } else {
        None
    }
}

/// The section of a part that does not pass or could not answer; none for one that
/// passes or was not asked.
fn part_section(out: &GateOut, facts: &GateTextFacts, part: Part) -> Option<String> {
    let parts = &out.parts;
    let named = &out.named;
    let lines = match part {
        Part::Check => section_of(&parts.check, part, named, check_section),
        Part::Form => section_of(&parts.form, part, named, form_section),
        Part::Approvals => section_of(&parts.approvals, part, named, |stale| {
            approvals_section(stale, facts)
        }),
        Part::Ledger => section_of(&parts.ledger, part, named, ledger_section),
        Part::Within => section_of(&parts.within, part, named, within_section),
    };
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// The lines of the section of a part: what `fails` says of its answer, what the
/// change wrote of itself that cannot be used, or the error.
fn section_of<A>(
    part: &PartOut<A>,
    which: Part,
    named: &NamedOut,
    fails: impl FnOnce(&A) -> Vec<String>,
) -> Vec<String> {
    match part {
        PartOut::Fails { answer } => fails(answer),
        PartOut::FaultOfChange { fault } => cannot_be_read(named, fault),
        PartOut::Unanswered { error, .. } => {
            let mut lines = vec![
                format!("### {} could not answer", which.word()),
                String::new(),
            ];
            lines.extend(error.messages.iter().map(|message| format!("- {message}")));
            lines
        }
        PartOut::Passes { .. } | PartOut::Skipped { .. } => Vec::new(),
    }
}

fn check_section(check: &BooksCheckOut) -> Vec<String> {
    let mut lines = vec!["### What check found".to_owned(), String::new()];
    lines.extend(bullets(
        check.faults.iter().map(|fault| fault.detail().to_owned()),
        "parts.check.answer.faults",
    ));
    lines
}

fn form_section(form: &FmtOut) -> Vec<String> {
    let mut lines = vec!["### Files not in the form".to_owned(), String::new()];
    lines.extend(bullets(
        form.not_in_form
            .as_deref()
            .unwrap_or_default()
            .iter()
            .map(|file| code(file)),
        "parts.form.answer.not_in_form",
    ));
    lines.extend(bullets(
        form.left_alone
            .iter()
            .map(|left| format!("{}: {}", code(&left.file), left.detail)),
        "parts.form.answer.left_alone",
    ));
    lines.push(String::new());
    lines.push(format!("{} writes them in the form.", code("whyshelf fmt")));
    lines
}

/// The words that say where an origin starts.
fn start_words(start: &StartOut) -> String {
    match start {
        StartOut::Doc(named) => format!("**{}**", code(&label(&named.doc))),
        StartOut::Artifact(artifact) => format!(
            "**{}** (artifact, space {})",
            code(&artifact.name),
            code(&artifact.space)
        ),
        StartOut::Declaration => "**the declaration of the books**".to_owned(),
        StartOut::Cycle { among, smallest } => {
            format!("**a cycle among {among}**, at {}", code(&label(smallest)))
        }
    }
}

/// What carrying out a command does, in the words of the answer.
fn effect_words(effect: &EffectOut) -> String {
    format!(
        "{}, writes {}, expiry {}",
        code(effect.scope),
        code(effect.writes),
        code(effect.expiry)
    )
}

/// The lines of one origin: where it starts with the cause (`detail`, as the facts
/// give it), what it makes no longer hold, the commands that can settle it, and the
/// approvals not offered.
fn origin_lines(origin: &OriginOut, detail: Option<&str>, at: usize) -> Vec<String> {
    let start = start_words(&origin.start);
    let mut lines = vec![match detail {
        Some(detail) => format!("{start}: {detail}"),
        None => start,
    }];
    lines.push(format!(
        "It makes these no longer hold: {}.",
        inline(
            origin.degraded.iter().map(|doc| code(&label(doc))),
            &format!("parts.approvals.answer.origins[{at}].degraded")
        )
    ));
    if !origin.steps.is_empty() {
        lines.push(
            "Commands that can settle it, in the order to try them (whyshelf runs none; replace each `<...>`):"
                .to_owned(),
        );
        lines.push(String::new());
        lines.extend(
            origin
                .steps
                .iter()
                .take(SHOWN)
                .enumerate()
                .map(|(n, step)| {
                    format!(
                        "{}. {} — {}",
                        n + 1,
                        code(&step.command),
                        effect_words(&step.effect)
                    )
                }),
        );
        lines.extend(more(
            origin.steps.len(),
            &format!("parts.approvals.answer.origins[{at}].steps"),
        ));
    }
    if !origin.withheld.is_empty() {
        lines.push(String::new());
        lines.extend(bullets(
            origin.withheld.iter().map(|withheld| {
                format!(
                    "{} ({}): {}",
                    code(&label(&withheld.doc)),
                    code(withheld.approve),
                    withheld.detail
                )
            }),
            &format!("parts.approvals.answer.origins[{at}].withheld"),
        ));
    }
    lines
}

/// The names that cannot be told now: the sentence that says what they are, then the
/// sentences the facts give, one per cause, in one code block (they carry names of the
/// project, which stand as text and never as Markdown), then what is left of them.
fn untold_lines(facts: &GateTextFacts) -> Vec<String> {
    let mut lines = vec![
        "Names that cannot be told now, so whether the approvals that pin them hold cannot be said:"
            .to_owned(),
        String::new(),
    ];
    let shown = facts
        .untold_sentences
        .iter()
        .take(SHOWN)
        .cloned()
        .collect::<Vec<String>>()
        .join("\n");
    lines.push(code_block("text", &shown));
    lines.extend(more(
        facts.untold_sentences.len(),
        "parts.approvals.answer.unknown",
    ));
    lines
}

fn approvals_section(stale: &StaleOut, facts: &GateTextFacts) -> Vec<String> {
    let mut lines = vec!["### Approvals that no longer hold".to_owned()];
    for (at, origin) in stale.origins.iter().enumerate().take(SHOWN) {
        lines.push(String::new());
        let detail = facts.origin_details.get(at).and_then(Option::as_deref);
        lines.extend(origin_lines(origin, detail, at));
    }
    if let Some(more) = more(stale.origins.len(), "parts.approvals.answer.origins") {
        lines.push(String::new());
        lines.push(more);
    }
    if !facts.untold_sentences.is_empty() {
        lines.push(String::new());
        lines.extend(untold_lines(facts));
    }
    lines
}

fn ledger_section(contrast: &ContrastOut) -> Vec<String> {
    let ledger = &contrast.ledger;
    let mut lines = vec!["### Records gone from the ledger".to_owned(), String::new()];
    lines.extend(bullets(
        ledger.lost.iter().map(|lost| {
            let record = format!("{} ({})", code(&lost.record), lost.how);
            if lost.docs.is_empty() {
                record
            } else {
                format!(
                    "{record}, about {}",
                    inline(
                        lost.docs.iter().map(|doc| code(&label(doc))),
                        "parts.ledger.answer.ledger.lost"
                    )
                )
            }
        }),
        "parts.ledger.answer.ledger.lost",
    ));
    lines.extend(bullets(
        ledger
            .unreadable
            .iter()
            .map(|file| format!("{} cannot be read", code(file))),
        "parts.ledger.answer.ledger.unreadable",
    ));
    lines.push(String::new());
    lines.push(format!(
        "Withdraw a record with {} instead of deleting it.",
        code("judge withdraw")
    ));
    lines
}

/// A verdict that does not pass, in the words of the answer: the verdict, and how the
/// change is shown to reach the document.
fn verdict_words(verdict: &VerdictOut) -> String {
    match verdict {
        VerdictOut::NotClaimed => code("not_claimed"),
        VerdictOut::Inside { by, .. } => format!("{} ({})", code("inside"), code(by)),
        VerdictOut::Outside { witnesses } => witnessed("outside", witnesses),
        VerdictOut::Unproven { witnesses, .. } => witnessed("unproven", witnesses),
        VerdictOut::Undetermined { .. } => code("undetermined"),
    }
}

/// A verdict with the words of how the change is shown to reach the document.
fn witnessed(verdict: &str, witnesses: &[&str]) -> String {
    let witnesses: Vec<String> = witnesses.iter().map(|witness| code(witness)).collect();
    format!("{}; {}", code(verdict), witnesses.join(", "))
}

fn within_section(impact: &ImpactOut) -> Vec<String> {
    let mut lines = vec![
        "### Reached outside the documents named".to_owned(),
        String::new(),
    ];
    let Some(within) = &impact.within else {
        return lines;
    };
    lines.push(format!(
        "Named: {}. Their reach before the change: {}.",
        inline(
            within.named.iter().map(|doc| code(&label(doc))),
            "parts.within.answer.within.named"
        ),
        inline(
            within
                .reach_before
                .reached
                .iter()
                .map(|doc| code(&label(doc))),
            "parts.within.answer.within.reach_before.reached"
        )
    ));
    let outside: Vec<String> = within
        .docs
        .iter()
        .filter(|doc| !doc.passes)
        .map(|doc| {
            format!(
                "{}: {}",
                code(&label(&doc.doc)),
                verdict_words(&doc.verdict)
            )
        })
        .collect();
    if !outside.is_empty() {
        lines.push(String::new());
        lines.extend(bullets(outside, "parts.within.answer.within.docs"));
    }
    if let Some(unreadable) = &within.unreadable {
        let files = unreadable
            .files_before
            .iter()
            .chain(&unreadable.files_after)
            .chain(&unreadable.sided_before)
            .chain(&unreadable.sided_after)
            .chain(&unreadable.records_before)
            .chain(&unreadable.records_after);
        lines.push(String::new());
        lines.extend(bullets(
            files.map(|file| format!("{} cannot be read", code(file))),
            "parts.within.answer.within.unreadable",
        ));
    }
    lines
}

/// The section of documents named that cannot be read: what the trailer writes, or
/// the reference that names nothing, with the commits.
fn cannot_be_read(named: &NamedOut, fault: &ChangeFaultOut) -> Vec<String> {
    let mut lines = vec![
        "### The documents named cannot be read".to_owned(),
        String::new(),
    ];
    match fault {
        ChangeFaultOut::Unreadable => {
            if let NamedOut::Unreadable { commit, word, .. } = named {
                lines.push(format!("- {} writes {}", code(short(commit)), code(word)));
            }
        }
        ChangeFaultOut::NamesNothing {
            reference,
            commits,
            error,
        } => {
            let commits: Vec<String> = commits.iter().map(|commit| code(short(commit))).collect();
            lines.push(format!(
                "- {} writes {}: {}",
                commits.join(", "),
                code(reference),
                first_message(error)
            ));
        }
    }
    lines.push(String::new());
    lines.push(format!(
        "Add a commit whose {} trailer writes the documents meant, or give them with {}.",
        code(WITHIN_KEY),
        code("--within")
    ));
    lines
}

/// The strength of a covering link at the side after (before, for one only there).
fn strength_after(sides: &OnSidesOut<LinkSideOut>) -> &str {
    match sides {
        OnSidesOut::After { after } | OnSidesOut::Both { after, .. } => after.strength,
        OnSidesOut::Before { before } => before.strength,
    }
}

/// A gap, as the text names it.
fn gap_words(gap: &GapOut) -> String {
    match gap {
        GapOut::Doc { doc } => code(&label(doc)),
        GapOut::Artifact { name } => code(name),
        GapOut::Part { space, name } => format!("{} (a part, space {})", code(name), code(space)),
    }
}

/// The gaps the change adds, when the ledger was asked: the side after's only.
fn gaps_added(parts: &PartsOut) -> Option<String> {
    let contrast = match &parts.ledger {
        PartOut::Passes { answer } | PartOut::Fails { answer } => answer,
        PartOut::Skipped { .. } | PartOut::FaultOfChange { .. } | PartOut::Unanswered { .. } => {
            return None;
        }
    };
    let gaps: Vec<String> = contrast
        .links
        .iter()
        .flat_map(|link| {
            let after: &[GapOut] = match &link.only_gaps {
                OnlyGapsOut::Compared { after, .. } => after,
                OnlyGapsOut::OneSide | OnlyGapsOut::NotListedWhole => &[],
            };
            let name = code(&format!("{}.{}", link.book, link.link));
            let strength = code(strength_after(&link.sides));
            after
                .iter()
                .map(move |gap| format!("{name} ({strength}): {}", gap_words(gap)))
        })
        .collect();
    if gaps.is_empty() {
        return None;
    }
    let mut lines = vec!["### Gaps the change adds".to_owned(), String::new()];
    lines.extend(bullets(gaps, "parts.ledger.answer.links"));
    Some(lines.join("\n"))
}

/// The command that runs the gate again, or why it cannot be written.
fn again(again: &AgainOut) -> String {
    match again {
        AgainOut::Command { command } => {
            format!("### Run it again\n\n{}", code_block("", command))
        }
        AgainOut::CannotWrite(UnwritableOut::Root) => {
            "The command to run it again cannot be written: the root is no UTF-8 text.".to_owned()
        }
        AgainOut::CannotWrite(UnwritableOut::Directory { end }) => format!(
            "The command to run it again cannot be written: the directory {} the change is no UTF-8 text.",
            match end {
                EndOut::Before => "before",
                EndOut::After => "after",
            }
        ),
    }
}
