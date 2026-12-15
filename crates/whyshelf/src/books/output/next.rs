//! The commands an answer gives, as they are typed: those that can settle an origin
//! of `stale` or a notice of `check`, each with what it does ([`steps`]),
//! those to run after `init` ([`after_init`]), those to look further into a finding of
//! `doctor` ([`after_doctor`]) and the one that shows all of them
//! ([`after_doctor_cut`]), the one that shows every candidate of `related`
//! ([`after_related_cut`]), those that read a member of an amendment and judge it
//! within it ([`after_member`]), those of the guide ([`guide_command`]), and those of `gate`
//! ([`gate_words`]).
//!
//! What can settle an origin is decided once, by the model
//! ([`settle_all`](whyshelf_core::domain::shelf::settle::settle_all)), what can settle a
//! notice is decided once too
//! ([`settle_notice`](whyshelf_core::domain::shelf::settle::settle_notice)), and so is
//! what carrying each out does
//! ([`Settlement::effect`](whyshelf_core::domain::shelf::settle::Settlement::effect));
//! this module only says each [`Settlement`] in the words of the command line, and
//! decides nothing about whether it applies. An approval the frame refuses is not
//! among them: the model tells it apart
//! ([`Settled::withheld`](whyshelf_core::domain::shelf::settle::Settled::withheld)),
//! and no command is written for it.
//!
//! The words are drawn from the definition of the command line itself
//! ([`found`]), by [`word`], so that a command or an argument renamed there
//! is renamed here, and a test parses every command written here with the same
//! definition. Nothing else in this module writes the name of a command or of an
//! argument.
//!
//! Each command is put together in one place, a builder of its verb, which takes
//! the words of what it is about: `stale` gives a document as it is written in a
//! command ([`document`]), and the guide a word in `<...>` for a person to replace
//! (`<doc>`, `<file>`). A builder is the same for both, so a command of the guide is
//! the command `stale` gives, with the word left for a person.

use whyshelf_core::app::shelf::Names;
use whyshelf_core::domain::id::DocId;
use whyshelf_core::domain::nonempty::NonBlank;
use whyshelf_core::domain::shelf::artifact::ArtifactName;
use whyshelf_core::domain::shelf::doc::DocKey;
use whyshelf_core::domain::shelf::doctor::Finding;
use whyshelf_core::domain::shelf::ledger::JudgementId;
use whyshelf_core::domain::shelf::settle::{Approval, SameSubject, Settlement};
use whyshelf_infra::shelf::init::Template;

use super::step::{EffectOut, StepOut, next_of};
use super::topic::{GuideCommand, GuideTopic};
use super::words::{expiry_word, scope_word, writes_word};
use super::{NextRoot, shell_word};
use crate::args::found;

/// What a person writes in place of the reason that an edit keeps the meaning.
const WHY_SAME: &str = "<why the meaning is kept>";
/// What a person writes in place of the name an artifact moved to.
const NEW_NAME: &str = "<new name>";
/// What a person writes in place of the reason a moved artifact is the same thing.
const WHY_SAME_THING: &str = "<why it is the same thing>";
/// What a person writes in place of the reason one approval holds.
const WHY_HOLDS: &str = "<why it holds>";
/// What a person writes in place of the reason several approvals hold.
const WHY_THEY_HOLD: &str = "<why they hold>";
/// What a person writes in place of the time an approval lapses.
const UNTIL: &str = "<time>";
/// What a person writes in place of a name that has not approved the document.
const ANOTHER: &str = "<another name>";
/// What a person writes in place of a document, in the guide.
const DOC: &str = "<doc>";
/// What a person writes in place of a file, in the guide.
const FILE: &str = "<file>";
/// What a person writes in place of a book, in the guide.
const BOOK: &str = "<book>";
/// What a person writes in place of a title, in the guide.
const TITLE: &str = "<title>";
/// What a person writes in place of the revision before a change, in the guide.
const REV: &str = "<rev>";
/// What a person writes in place of the reason a document is to be replaced.
const WHY_REPLACED: &str = "<why it is replaced>";
/// What a person writes in place of the reason a document is no longer kept.
const WHY_NOT_KEPT: &str = "<why it is no longer kept>";
/// What a person writes in place of the reason approved documents change, in the guide.
const WHY_CHANGED: &str = "<why they change>";
/// What a person writes in place of the record id of an amendment, in the guide.
const AMENDMENT: &str = "<amendment>";

/// The words of a command or of one of its arguments, from the command line's own
/// definition: the names of the subcommands along `path` joined by a space (the
/// program's name for no path), or, with `argument`, the long name of the argument
/// with that id (the name of its field) of the command at `path`, as `--name`.
///
/// What the definition does not have is written as asked, which no command line
/// reads: the test that parses every command written here fails for it.
fn word(path: &[&str], argument: Option<&str>) -> String {
    found(path, argument).unwrap_or_else(|| match argument {
        Some(id) => format!("--{}", id.replace('_', "-")),
        None => path.join(" "),
    })
}

/// How a document is written in a command: its key in its book (`book:KEY`), which
/// no other document has and any reference reads; by its identity when it has no
/// valid key.
fn document(id: DocId, key: Option<&DocKey>) -> String {
    shell_word(&key.map_or_else(|| id.to_string(), ToString::to_string))
}

/// The program as the commands start, with the `--root` the run had; none when that
/// root is no text, since no command can be written with it. The one place a `next`
/// command's start is written, for `init` as for `stale` and the guide.
pub(super) fn invocation(root: NextRoot<'_>) -> Option<String> {
    let program = program();
    match root {
        NextRoot::Current => Some(program),
        NextRoot::Given(dir) => Some(format!(
            "{program} {}={}",
            word(&[], Some("root")),
            shell_word(dir)
        )),
        NextRoot::NotText => None,
    }
}

/// The program's name alone, as a command starts with no `--root`.
pub(super) fn program() -> String {
    word(&[], None)
}

/// The path of `judge same`.
const SAME: [&str; 2] = ["judge", "same"];
/// The path of `judge approve`.
const APPROVE: [&str; 2] = ["judge", "approve"];
/// The path of `judge moved`.
const MOVED: [&str; 2] = ["judge", "moved"];

/// `diff` of the document `doc` (a word of a command).
fn diff_command(program: &str, doc: &str) -> String {
    format!("{program} {} {doc}", word(&["diff"], None))
}

/// `judge same` of the document `doc`.
fn same_command(program: &str, doc: &str) -> String {
    format!(
        "{program} {} {doc} {} {}",
        word(&SAME, None),
        word(&SAME, Some("reason")),
        shell_word(WHY_SAME)
    )
}

/// `judge same --artifact` of the artifact named `name` (a word of a command).
fn same_artifact_command(program: &str, name: &str) -> String {
    format!(
        "{program} {} {} {name} {} {}",
        word(&SAME, None),
        word(&SAME, Some("artifacts")),
        word(&SAME, Some("reason")),
        shell_word(WHY_SAME)
    )
}

/// `moves`.
fn moves_command(program: &str) -> String {
    format!("{program} {}", word(&["moves"], None))
}

/// `judge moved` of the artifact named `old`, to a name a person gives.
fn moved_command(program: &str, old: &str) -> String {
    format!(
        "{program} {} {old} {} {} {}",
        word(&MOVED, None),
        shell_word(NEW_NAME),
        word(&MOVED, Some("reason")),
        shell_word(WHY_SAME_THING)
    )
}

/// `judge approve` of the document `doc`, in a run of one.
fn approve_command(program: &str, doc: &str) -> String {
    format!(
        "{program} {} {doc} {} {}",
        word(&APPROVE, None),
        word(&APPROVE, Some("reason")),
        shell_word(WHY_HOLDS)
    )
}

/// `judge approve` of the document `doc` by a name that has not approved it.
fn approve_as_another_command(program: &str, doc: &str) -> String {
    format!(
        "{program} {} {doc} {} {} {} {}",
        word(&APPROVE, None),
        word(&APPROVE, Some("actor")),
        shell_word(ANOTHER),
        word(&APPROVE, Some("reason")),
        shell_word(WHY_HOLDS)
    )
}

/// `judge approve` of the document `doc` with a new expiry.
fn approve_until_command(program: &str, doc: &str) -> String {
    format!(
        "{program} {} {doc} {} {} {} {}",
        word(&APPROVE, None),
        word(&APPROVE, Some("until")),
        shell_word(UNTIL),
        word(&APPROVE, Some("reason")),
        shell_word(WHY_HOLDS)
    )
}

/// `judge approve --stale`.
fn approve_stale_command(program: &str) -> String {
    format!(
        "{program} {} {} {} {}",
        word(&APPROVE, None),
        word(&APPROVE, Some("stale")),
        word(&APPROVE, Some("reason")),
        shell_word(WHY_THEY_HOLD)
    )
}

/// `judge approve --pending` of the documents `docs` (words of a command, joined),
/// with `reason` (a word of a command).
fn approve_pending_command(program: &str, docs: &str, reason: &str) -> String {
    format!(
        "{program} {} {} {docs} {} {reason}",
        word(&APPROVE, None),
        word(&APPROVE, Some("pending")),
        word(&APPROVE, Some("reason"))
    )
}

/// `new` of a document of `book` titled `title` (words of a command).
fn new_title_command(program: &str, book: &str, title: &str) -> String {
    format!(
        "{program} {} {book} {} {title}",
        word(&["new"], None),
        word(&["new"], Some("title"))
    )
}

/// `stale --exit-code`.
fn stale_exit_code_command(program: &str) -> String {
    format!(
        "{program} {} {}",
        word(&["stale"], None),
        word(&["stale"], Some("exit_code"))
    )
}

/// The path of `judge deprecate`.
const DEPRECATE: [&str; 2] = ["judge", "deprecate"];
/// The path of `judge retire`.
const RETIRE: [&str; 2] = ["judge", "retire"];
/// The path of `judge amend`.
const AMEND: [&str; 2] = ["judge", "amend"];

/// `judge amend` of the documents `docs` (words of a command, joined).
fn amend_command(program: &str, docs: &str) -> String {
    format!(
        "{program} {} {docs} {} {}",
        word(&AMEND, None),
        word(&AMEND, Some("reason")),
        shell_word(WHY_CHANGED)
    )
}

/// The verb at `verb` (`judge approve`, `judge deprecate` or `judge retire`) of the
/// document `doc` within the amendment `amendment` (words of a command), with `why`, a
/// reason for a person to replace.
fn within_command(program: &str, verb: &[&str], amendment: &str, doc: &str, why: &str) -> String {
    format!(
        "{program} {} {} {amendment} {doc} {} {}",
        word(verb, None),
        word(verb, Some("amendment")),
        word(verb, Some("reason")),
        shell_word(why)
    )
}

/// The commands that read the document `id` and judge it within the amendment
/// `amendment`, as they are typed, for a member of it with no judgement within it:
/// `diff`, then `judge approve`, `judge deprecate` and `judge retire` with
/// `--amendment`, in no order of preference; none when the run's `--root` is no text.
/// The document is written as [`document`] writes one, by its key in `names` or by its
/// identity.
pub(super) fn after_member(
    amendment: JudgementId,
    id: DocId,
    names: &Names,
    root: NextRoot<'_>,
) -> Vec<String> {
    let Some(program) = invocation(root) else {
        return Vec::new();
    };
    let doc = document(id, names.key_of(id));
    let amendment = shell_word(&amendment.to_string());
    vec![
        diff_command(&program, &doc),
        within_command(&program, &APPROVE, &amendment, &doc, WHY_HOLDS),
        within_command(&program, &DEPRECATE, &amendment, &doc, WHY_REPLACED),
        within_command(&program, &RETIRE, &amendment, &doc, WHY_NOT_KEPT),
    ]
}

/// A command with no argument, by its path.
fn bare_command(program: &str, path: &[&str]) -> String {
    format!("{program} {}", word(path, None))
}

/// A command of one document, by its path, about `doc`.
fn doc_command(program: &str, path: &[&str], doc: &str) -> String {
    format!("{program} {} {doc}", word(path, None))
}

/// The path of `gate`.
const GATE: [&str; 1] = ["gate"];

/// The ends of a change as the command of `gate` writes them.
pub(super) enum GateEnds<'a> {
    /// No base.
    None,
    /// Through Git: the revision before, and the end after.
    Git {
        /// The revision before the change.
        since: &'a str,
        /// The end after the change.
        until: GateUntil<'a>,
    },
    /// Through two directories: the one before, and the one after when it was given.
    Files {
        /// The directory before the change.
        before: &'a str,
        /// The directory after the change.
        after: GateAfter<'a>,
    },
}

/// The end after a change read through Git, as the command of `gate` writes it.
pub(super) enum GateUntil<'a> {
    /// No end was given
    /// ([`GitAfter::Default`](whyshelf_core::app::shelf::GitAfter::Default)): it is not
    /// written.
    Default,
    /// A revision that was given, whatever it is.
    Commit(&'a str),
    /// The index.
    Index,
}

/// The directory after a change read through two directories, as the command of `gate`
/// writes it.
pub(super) enum GateAfter<'a> {
    /// No directory was given
    /// ([`FilesAfter::ProjectRoot`](whyshelf_core::app::shelf::FilesAfter::ProjectRoot)):
    /// it is not written.
    ProjectRoot,
    /// A directory that was given.
    Dir(&'a str),
}

/// `gate` on the ends `ends`, with the documents `within` named: the one place the
/// words of a command of `gate` are written, for the command that runs it again and
/// for the guide.
pub(super) fn gate_words(program: &str, ends: &GateEnds<'_>, within: &[&str]) -> String {
    let mut words = vec![program.to_owned(), word(&GATE, None)];
    match ends {
        GateEnds::None => {}
        GateEnds::Git { since, until } => {
            words.push(word(&GATE, Some("since")));
            words.push(shell_word(since));
            match until {
                GateUntil::Default => {}
                GateUntil::Commit(rev) => {
                    words.push(word(&GATE, Some("until")));
                    words.push(shell_word(rev));
                }
                GateUntil::Index => words.push(word(&GATE, Some("index"))),
            }
        }
        GateEnds::Files { before, after } => {
            words.push(word(&GATE, Some("before")));
            words.push(shell_word(before));
            match after {
                GateAfter::ProjectRoot => {}
                GateAfter::Dir(dir) => {
                    words.push(word(&GATE, Some("after")));
                    words.push(shell_word(dir));
                }
            }
        }
    }
    if !within.is_empty() {
        words.push(word(&GATE, Some("within")));
        words.extend(within.iter().map(|reference| shell_word(reference)));
    }
    words.join(" ")
}

/// `guide` of a topic.
fn guide_topic_command(program: &str, topic: GuideTopic) -> String {
    format!("{program} {} {}", word(&["guide"], None), topic.name())
}

/// One settlement as a command, after `whyshelf` (with its `--root`) as `program`.
fn command(settlement: &Settlement, names: &Names, program: &str) -> String {
    let doc = |id: &DocId| document(*id, names.key_of(*id));
    match settlement {
        Settlement::ReadDiff(id) => diff_command(program, &doc(id)),
        Settlement::DeclareSame(SameSubject::Doc(id)) => same_command(program, &doc(id)),
        Settlement::DeclareSame(SameSubject::Artifact(artifact)) => {
            same_artifact_command(program, &shell_word(artifact.name().as_str()))
        }
        Settlement::FindMoves => moves_command(program),
        Settlement::DeclareMoved(artifact) => {
            moved_command(program, &shell_word(artifact.name().as_str()))
        }
        Settlement::Approve(Approval::Pending(id)) => approve_command(program, &doc(id)),
        Settlement::Approve(Approval::AsAnother(id)) => {
            approve_as_another_command(program, &doc(id))
        }
        Settlement::Approve(Approval::Until(id)) => approve_until_command(program, &doc(id)),
        Settlement::ApproveStale => approve_stale_command(program),
    }
}

/// One settlement as a step: its command and what carrying it out does, in the
/// words of an answer. The one place the two are made, so `next` and `steps` of an
/// origin cannot differ.
fn step(settlement: &Settlement, names: &Names, program: &str) -> StepOut {
    let effect = settlement.effect();
    StepOut {
        command: command(settlement, names, program),
        effect: EffectOut {
            scope: scope_word(effect.scope),
            writes: writes_word(effect.writes),
            expiry: expiry_word(effect.expiry),
        },
    }
}

/// The steps that can settle an origin, in the order the model gives them. None when
/// the run's `--root` is no text: no command can be written with it.
pub(super) fn steps(settlements: &[Settlement], names: &Names, root: NextRoot<'_>) -> Vec<StepOut> {
    let Some(program) = invocation(root) else {
        return Vec::new();
    };
    settlements
        .iter()
        .map(|settlement| step(settlement, names, &program))
        .collect()
}

/// The commands that can settle an origin or a notice, as `next` and as `steps` of an
/// answer: the same commands in the same order, the first being the commands of the
/// second ([`next_of`]).
pub(super) fn next_and_steps(
    settlements: &[Settlement],
    names: &Names,
    root: NextRoot<'_>,
) -> (Vec<String>, Vec<StepOut>) {
    let steps = steps(settlements, names, root);
    (next_of(&steps), steps)
}

/// One command of the guide, after `whyshelf` (with its `--root`) as `program`, with
/// a word in `<...>` where a person writes what it is about.
pub(super) fn guide_command(command: &GuideCommand, program: &str) -> String {
    let doc = shell_word(DOC);
    let file = shell_word(FILE);
    match command {
        GuideCommand::InitSample => format!(
            "{program} {} {} {}",
            word(&["init"], None),
            word(&["init"], Some("template")),
            Template::Sample.name()
        ),
        GuideCommand::Check => bare_command(program, &["check"]),
        GuideCommand::Map => bare_command(program, &["map"]),
        GuideCommand::Status => bare_command(program, &["status"]),
        GuideCommand::Trace => doc_command(program, &["trace"], &doc),
        GuideCommand::Get => doc_command(program, &["get"], &doc),
        GuideCommand::NewTitle => new_title_command(program, &shell_word(BOOK), &shell_word(TITLE)),
        GuideCommand::NewFrom => format!(
            "{program} {} {} {file}",
            word(&["new"], None),
            word(&["new"], Some("from"))
        ),
        GuideCommand::Approve => approve_command(program, &doc),
        GuideCommand::ApprovePending => {
            approve_pending_command(program, &doc, &shell_word(WHY_THEY_HOLD))
        }
        GuideCommand::Reach => doc_command(program, &["reach"], &doc),
        GuideCommand::ImpactWithin => format!(
            "{program} {} {} {} {} {doc}",
            word(&["impact"], None),
            word(&["impact"], Some("since")),
            shell_word(REV),
            word(&["impact"], Some("within"))
        ),
        GuideCommand::Stale => bare_command(program, &["stale"]),
        GuideCommand::StaleExitCode => stale_exit_code_command(program),
        GuideCommand::Diff => diff_command(program, &doc),
        GuideCommand::Same => same_command(program, &doc),
        GuideCommand::SameArtifact => same_artifact_command(program, &file),
        GuideCommand::Moves => moves_command(program),
        GuideCommand::Moved => moved_command(program, &file),
        GuideCommand::ApproveUntil => approve_until_command(program, &doc),
        GuideCommand::ApproveStale => approve_stale_command(program),
        GuideCommand::Units => bare_command(program, &["units"]),
        GuideCommand::Stats => bare_command(program, &["stats"]),
        GuideCommand::Cover => bare_command(program, &["cover"]),
        GuideCommand::Amend => amend_command(program, &doc),
        GuideCommand::ApproveWithin => {
            within_command(program, &APPROVE, &shell_word(AMENDMENT), &doc, WHY_HOLDS)
        }
        GuideCommand::Amendments => bare_command(program, &["amendments"]),
        GuideCommand::Gate => gate_words(
            program,
            &GateEnds::Git {
                since: REV,
                until: GateUntil::Default,
            },
            &[],
        ),
        GuideCommand::Guide(topic) => guide_topic_command(program, *topic),
    }
}

/// The command that opens a topic of the guide, as an answer gives it: one, with the
/// `--root` the run had, or none when that root is no text.
pub(super) fn guide_of(topic: GuideTopic, root: NextRoot<'_>) -> Vec<String> {
    invocation(root)
        .map(|program| guide_topic_command(&program, topic))
        .into_iter()
        .collect()
}

/// The reason the `next` of `init` gives to the approval of the documents it made,
/// for a person to replace with theirs.
const INIT_REASON: &str = "read, and it holds";

/// The commands to run after `init`, as they are typed: `check` and `map`, then a
/// first document of `book` when `init` made none, or else the approval of `heads`,
/// the documents it made that no other of them stands on (so the run takes those and
/// the pending ones they stand on, upstream first, and nothing else); last, the
/// topic of the guide a project gives its contributors. None when the run's `--root`
/// is no text.
pub(super) fn after_init(book: Option<&str>, heads: &[String], root: NextRoot<'_>) -> Vec<String> {
    let Some(program) = invocation(root) else {
        return Vec::new();
    };
    let mut next = vec![
        bare_command(&program, &["check"]),
        bare_command(&program, &["map"]),
    ];
    if heads.is_empty() {
        next.extend(
            book.map(|book| new_title_command(&program, book, &format!("\"A first {book}\""))),
        );
    } else {
        next.push(approve_pending_command(
            &program,
            &heads.join(" "),
            &format!("\"{INIT_REASON}\""),
        ));
    }
    next.push(guide_topic_command(&program, GuideTopic::Project));
    next
}

/// `doctor --all`.
fn doctor_all_command(program: &str) -> String {
    format!(
        "{program} {} {}",
        word(&["doctor"], None),
        word(&["doctor"], Some("all"))
    )
}

/// The command that shows every finding of `doctor`, for an answer that cut some: one,
/// with the `--root` the run had, or none when that root is no text.
pub(super) fn after_doctor_cut(root: NextRoot<'_>) -> Vec<String> {
    invocation(root)
        .map(|program| doctor_all_command(&program))
        .into_iter()
        .collect()
}

/// The path of `reach`.
const REACH: [&str; 1] = ["reach"];
/// The path of `trace`.
const TRACE: [&str; 1] = ["trace"];
/// The path of `get`.
const GET: [&str; 1] = ["get"];

/// The commands to look further into a finding of `doctor`, as they are typed; none
/// when the run's `--root` is no text.
///
/// A finding about a file, a name or an origin is given the commands of the guide
/// (the guide's builder writes each, so a command here is the one the guide gives). A
/// finding of the shape of the links is about a document, so its commands name it, as
/// a command that settles a document of `stale` does: `reach` and `trace` for what is
/// left behind, `trace` of the end of the chain and `reach` of its top for a deep
/// chain, `reach` for a wide document, and `reach` and `get` for an old top. The
/// document is written as [`document`] writes one, by its key in `names` (the report's)
/// or by its identity.
pub(super) fn after_doctor(finding: &Finding, names: &Names, root: NextRoot<'_>) -> Vec<String> {
    let Some(program) = invocation(root) else {
        return Vec::new();
    };
    let guide = |commands: &[GuideCommand]| -> Vec<String> {
        commands
            .iter()
            .map(|command| guide_command(command, &program))
            .collect()
    };
    let of =
        |path: &[&str], id: &DocId| doc_command(&program, path, &document(*id, names.key_of(*id)));
    match finding {
        Finding::WholeFiles { .. } => {
            guide(&[GuideCommand::Guide(GuideTopic::Tests), GuideCommand::Check])
        }
        Finding::Unlisted { .. } => guide(&[GuideCommand::Cover]),
        Finding::AgainUndeclared { .. } => guide(&[
            GuideCommand::Stats,
            GuideCommand::Guide(GuideTopic::AfterChange),
        ]),
        Finding::SharedArtifact { .. } => {
            guide(&[GuideCommand::Units, GuideCommand::Guide(GuideTopic::Wide)])
        }
        Finding::Absent { .. } => guide(&[GuideCommand::Moves]),
        Finding::LeftBehind { doc, .. } => vec![of(&REACH, doc), of(&TRACE, doc)],
        Finding::DeepChain { top, bottom, .. } => vec![of(&TRACE, bottom), of(&REACH, top)],
        Finding::Wide { doc, .. } => vec![of(&REACH, doc)],
        Finding::OldTop { doc, .. } => vec![of(&REACH, doc), of(&GET, doc)],
    }
}

/// The path of `related`.
const RELATED: [&str; 1] = ["related"];

/// What `related` was asked, as a command that asks it again writes it: the document
/// by its identity and its key, or a draft read from a file, with the words of its tags
/// and the names of its artifacts as given. A draft read from the standard input is
/// none of them: that input cannot be read again, so no command asks it again.
pub(super) enum RelatedAgain<'a> {
    /// The document asked.
    Doc {
        /// Its identity.
        id: DocId,
        /// Its key, when it is valid.
        key: Option<&'a DocKey>,
    },
    /// A draft read from the file at `path`.
    DraftFile {
        /// The path, as typed.
        path: &'a str,
        /// The words of its tags, as given.
        tags: &'a [NonBlank],
        /// The names of its artifacts, as given.
        artifacts: &'a [ArtifactName],
    },
}

/// What `related` was asked as a command that asks it again writes it: the query
/// ([`RelatedAgain`]) and the patterns of the places asked (`--place`), which any query
/// carries.
pub(super) struct RelatedAgainAsk<'a> {
    /// The document or the draft.
    pub(super) what: RelatedAgain<'a>,
    /// The patterns of the places, as given, in order; none when no place was asked.
    pub(super) places: &'a [String],
}

/// `related --all` of what was asked. Each value of a draft and each place is written
/// after its argument and `=`, one shell word, so that a value that starts with `-` is
/// read as the value it is; the places come after the query and before `--all`.
fn related_all_command(program: &str, asked: &RelatedAgainAsk<'_>) -> String {
    let valued =
        |id: &str, value: &str| format!("{}={}", word(&RELATED, Some(id)), shell_word(value));
    let what = match &asked.what {
        RelatedAgain::Doc { id, key } => document(*id, *key),
        RelatedAgain::DraftFile {
            path,
            tags,
            artifacts,
        } => std::iter::once(valued("draft", path))
            .chain(tags.iter().map(|tag| valued("tags", tag.as_str())))
            .chain(
                artifacts
                    .iter()
                    .map(|name| valued("artifacts", name.as_str())),
            )
            .collect::<Vec<_>>()
            .join(" "),
    };
    let places: String = asked
        .places
        .iter()
        .map(|pattern| format!(" {}", valued("places", pattern)))
        .collect();
    format!(
        "{program} {} {what}{places} {}",
        word(&RELATED, None),
        word(&RELATED, Some("all"))
    )
}

/// The command that shows every candidate of `related` and every word each shares, for
/// an answer that cut some: one, asking again what was asked, with the `--root` the run
/// had, or none when that root is no text.
pub(super) fn after_related_cut(asked: RelatedAgainAsk<'_>, root: NextRoot<'_>) -> Vec<String> {
    invocation(root)
        .map(|program| related_all_command(&program, &asked))
        .into_iter()
        .collect()
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroUsize;
    use std::path::PathBuf;

    use clap::{Parser, ValueEnum};
    use whyshelf_core::app::shelf::{
        ApproveChosenRequest, ChangeAsk, Choose, FilesAfter, GitAfter, Judgement,
    };
    use whyshelf_core::domain::id::EntityId;
    use whyshelf_core::domain::shelf::artifact::{ArtifactKey, ArtifactName, Space};
    use whyshelf_core::domain::shelf::change_gate::NamedFrom;
    use whyshelf_core::domain::shelf::lookup::Reference;
    use whyshelf_core::domain::shelf::schema::{BookName, KeyPattern};
    use whyshelf_infra::shelf::system::parse_time;

    #[cfg(unix)]
    use super::super::gate::DirEnd;
    use super::super::gate::{GateUnwritable, gate_command};
    use super::*;
    use crate::args::Cli;
    use crate::args::decided::Decided;
    use crate::books::BooksCommand;
    use crate::books::args::{
        AfterChangeCommand, ApproveAsk, GateAsk, JudgeCommand, ReadCommand, Verb,
    };

    /// A time, in the place of the placeholder `<time>`: the parse of `--until` reads a
    /// time, and a placeholder is no time.
    const A_TIME: &str = "2030-01-01T00:00:00Z";
    /// A book, in the place of the placeholder `<book>`: the parse of `new` reads the
    /// book as a name, and a placeholder is no name.
    const A_BOOK: &str = "note";
    /// A record id, in the place of the placeholder `<amendment>`: the parse of
    /// `--amendment` reads the id of a record, and a placeholder is none.
    const A_RECORD: &str = "01900000-0000-7000-8000-0000000000aa";
    /// The placeholders the parse reads as a value, each with the value a test gives in
    /// its place. Every other placeholder is a value the parse takes, so it is parsed as
    /// written. A placeholder a later reading of the parse refuses is added here: the
    /// tests that parse the commands fail naming the line.
    const FILLED: &[(&str, &str)] = &[(UNTIL, A_TIME), (BOOK, A_BOOK), (AMENDMENT, A_RECORD)];

    /// A command the code wrote, parsed: each word that is a placeholder of [`FILLED`]
    /// is given its value first, and every other word is read as written. The one place
    /// the tests parse a command they made.
    fn parsed(line: &str) -> Result<Cli, clap::Error> {
        let words: Vec<String> = shell_words(line)
            .into_iter()
            .map(|word| {
                FILLED
                    .iter()
                    .find(|(placeholder, _)| *placeholder == word)
                    .map_or(word, |(_, value)| (*value).to_owned())
            })
            .collect();
        Cli::try_parse_from(words)
    }

    fn docid(n: u8) -> DocId {
        DocId::new(
            format!("01900000-0000-7000-8000-0000000000{n:02x}")
                .parse::<EntityId>()
                .unwrap(),
        )
    }

    fn file(name: &str) -> ArtifactKey {
        ArtifactKey::new(
            Space::new("file").unwrap(),
            ArtifactName::new(name).unwrap(),
        )
    }

    fn key(book: &str, text: &str) -> DocKey {
        DocKey {
            book: BookName::new(book).unwrap(),
            form: KeyPattern::Slug.parse(text).unwrap(),
        }
    }

    /// Every settlement, one of each shape.
    fn every_settlement() -> Vec<Settlement> {
        vec![
            Settlement::ReadDiff(docid(1)),
            Settlement::DeclareSame(SameSubject::Doc(docid(1))),
            Settlement::DeclareSame(SameSubject::Artifact(file("tests/a.rs"))),
            Settlement::FindMoves,
            Settlement::DeclareMoved(file("tests/a.rs")),
            Settlement::Approve(Approval::Pending(docid(1))),
            Settlement::Approve(Approval::AsAnother(docid(1))),
            Settlement::Approve(Approval::Until(docid(1))),
            Settlement::ApproveStale,
        ]
    }

    fn names() -> Names {
        Names::default()
    }

    /// The commands of the steps, as `next` gives them.
    fn commands(settlements: &[Settlement], names: &Names, root: NextRoot<'_>) -> Vec<String> {
        steps(settlements, names, root)
            .into_iter()
            .map(|step| step.command)
            .collect()
    }

    /// The words a POSIX shell reads from a line of single-quoted and plain words.
    fn shell_words(line: &str) -> Vec<String> {
        let mut words = Vec::new();
        let mut word: Option<String> = None;
        let mut chars = line.chars();
        let mut quoted = false;
        // `init` writes its texts in double quotes, with nothing a shell reads in them.
        let mut double = false;
        while let Some(c) = chars.next() {
            match c {
                '\'' if !double => {
                    quoted = !quoted;
                    word.get_or_insert_with(String::new);
                }
                '"' if !quoted => {
                    double = !double;
                    word.get_or_insert_with(String::new);
                }
                '\\' if !quoted && !double => {
                    word.get_or_insert_with(String::new).extend(chars.next());
                }
                c if c.is_whitespace() && !quoted && !double => words.extend(word.take()),
                c => word.get_or_insert_with(String::new).push(c),
            }
        }
        assert!(!quoted && !double, "a quote is left open in {line}");
        words.extend(word);
        words
    }

    #[test]
    fn each_settlement_is_one_command_with_what_a_person_writes_in_angle_brackets() {
        let id = docid(1).to_string();
        let got = commands(&every_settlement(), &names(), NextRoot::Current);
        assert_eq!(
            got,
            [
                format!("whyshelf diff {id}"),
                format!("whyshelf judge same {id} --reason '<why the meaning is kept>'"),
                "whyshelf judge same --artifact tests/a.rs --reason '<why the meaning is kept>'"
                    .to_owned(),
                "whyshelf moves".to_owned(),
                "whyshelf judge moved tests/a.rs '<new name>' --reason '<why it is the same thing>'"
                    .to_owned(),
                format!("whyshelf judge approve {id} --reason '<why it holds>'"),
                format!(
                    "whyshelf judge approve {id} --actor '<another name>' --reason '<why it holds>'"
                ),
                format!("whyshelf judge approve {id} --until '<time>' --reason '<why it holds>'"),
                "whyshelf judge approve --stale --reason '<why they hold>'".to_owned(),
            ]
        );
    }

    #[test]
    fn each_step_is_its_command_with_the_words_of_its_effect() {
        let got = steps(&every_settlement(), &names(), NextRoot::Current);
        let effects: Vec<(&str, &str, &str)> = got
            .iter()
            .map(|step| (step.effect.scope, step.effect.writes, step.effect.expiry))
            .collect();
        assert_eq!(
            effects,
            [
                ("one_doc", "nothing", "untouched"),
                ("one_doc", "same_meaning", "untouched"),
                ("one_artifact", "same_meaning", "untouched"),
                ("every_missing_name", "nothing", "untouched"),
                ("one_artifact", "moved", "untouched"),
                ("one_doc", "approvals", "untouched"),
                ("one_doc", "approvals", "dropped"),
                ("one_doc", "approvals", "given"),
                ("every_stale", "approvals", "dropped"),
            ]
        );
        assert!(steps(&every_settlement(), &names(), NextRoot::NotText).is_empty());
    }

    #[test]
    fn the_root_the_run_had_is_carried_as_one_word_and_none_gives_no_command() {
        let settlements = [Settlement::FindMoves, Settlement::ApproveStale];
        assert_eq!(
            commands(&settlements, &names(), NextRoot::Given("books")),
            [
                "whyshelf --root=books moves",
                "whyshelf --root=books judge approve --stale --reason '<why they hold>'",
            ]
        );
        // A root with a space, and with a quote, is one word.
        let got = commands(&settlements[..1], &names(), NextRoot::Given("my 'dir"));
        assert_eq!(got, [r"whyshelf --root='my '\''dir' moves"]);
        assert_eq!(
            shell_words(&got[0]),
            ["whyshelf", "--root=my 'dir", "moves"]
        );
        // No text, no command (the run says so on stderr).
        assert_eq!(
            commands(&settlements, &names(), NextRoot::NotText),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_document_is_written_by_its_key_in_its_book_else_by_its_identity() {
        let id = docid(1);
        assert_eq!(document(id, None), id.to_string());
        assert_eq!(document(id, Some(&key("note", "one"))), "note:one");
        // The same key in two books is two references: the book tells them apart.
        assert_ne!(
            document(id, Some(&key("note", "one"))),
            document(docid(2), Some(&key("memo", "one")))
        );
    }

    #[test]
    fn the_names_are_drawn_from_the_definition_of_the_command_line() {
        assert_eq!(word(&[], None), "whyshelf");
        assert_eq!(word(&["judge", "approve"], None), "judge approve");
        assert_eq!(word(&["judge", "approve"], Some("stale")), "--stale");
        assert_eq!(word(&["judge", "approve"], Some("until")), "--until");
        // The id of the field of `--artifact`, which is not its long name.
        assert_eq!(word(&["judge", "same"], Some("artifacts")), "--artifact");
        assert_eq!(word(&[], Some("root")), "--root");
        // A command of a group is at the top level, as before.
        assert_eq!(word(&["guide"], None), "guide");
        assert_eq!(word(&["impact"], Some("within")), "--within");
    }

    #[test]
    fn the_commands_after_init_parse_and_are_the_ones_meant() {
        let heads = vec!["F-1".to_owned(), "V-1".to_owned()];
        for root in [NextRoot::Current, NextRoot::Given("my dir")] {
            let first = after_init(Some("note"), &[], root);
            let made = after_init(Some("note"), &heads, root);
            for line in first.iter().chain(&made) {
                parsed(line).unwrap_or_else(|error| panic!("{line} does not parse: {error}"));
            }
            assert_eq!(first.len(), 4, "{first:?}");
            assert!(
                first[2].contains(" new note --title \"A first note\""),
                "{first:?}"
            );
            assert_eq!(made.len(), 4, "{made:?}");
            assert!(
                made[2]
                    .ends_with(" judge approve --pending F-1 V-1 --reason \"read, and it holds\""),
                "{made:?}"
            );
            for next in [&first, &made] {
                assert!(next[3].ends_with(" guide project"), "{next:?}");
            }
        }
        assert!(after_init(Some("note"), &heads, NextRoot::NotText).is_empty());
    }

    #[test]
    fn the_commands_of_each_finding_of_doctor_parse_and_none_when_the_root_is_no_text() {
        use whyshelf_core::domain::nonempty::NonBlank;
        use whyshelf_core::domain::shelf::doctor::WholeListing;
        use whyshelf_core::domain::shelf::schema::EntryName;
        use whyshelf_core::domain::shelf::stats::Origin;

        let space = Space::new("other").unwrap();
        let finding_of = |kind: &str| match kind {
            "whole_files" => Finding::WholeFiles {
                doc: docid(1),
                link: EntryName::new("tests").unwrap(),
                file: file("src/t.rs"),
                space: space.clone(),
                listing: WholeListing::All,
                again: 2,
            },
            "unlisted" => Finding::Unlisted {
                file: file("src/t.rs"),
                space: space.clone(),
                why: NonBlank::new("too big").unwrap(),
            },
            "again_undeclared" => Finding::AgainUndeclared {
                origin: Origin::Artifact(file("src/t.rs")),
                count: 2,
            },
            "shared_artifact" => Finding::SharedArtifact {
                artifact: file("src/t.rs"),
                documents: [docid(1), docid(2)].into(),
                again: 2,
            },
            "left_behind" => Finding::LeftBehind {
                doc: docid(1),
                after: 2,
                below: 3,
                rank: NonZeroUsize::MIN,
            },
            "deep_chain" => Finding::DeepChain {
                top: docid(1),
                depth: 2,
                bottom: docid(2),
                rank: NonZeroUsize::MIN,
            },
            "wide" => Finding::Wide {
                doc: docid(1),
                dependants: 2,
                below: 3,
                rank: NonZeroUsize::MIN,
            },
            "old_top" => Finding::OldTop {
                doc: docid(1),
                within: 1,
                depth: 2,
                below: 3,
                rank: NonZeroUsize::MIN,
            },
            _ => Finding::Absent {
                name: file("src/gone.rs"),
                documents: [docid(1)].into(),
            },
        };
        // Each kind, with the commands meant (the last words of each), in order; the
        // kinds of the shape of the links name their document (here by its identity,
        // as these names know no key).
        let (one, two) = (docid(1).to_string(), docid(2).to_string());
        let kinds: Vec<(&str, Vec<String>)> = vec![
            ("whole_files", vec!["guide tests".into(), "check".into()]),
            ("unlisted", vec!["cover".into()]),
            (
                "again_undeclared",
                vec!["stats".into(), "guide after-change".into()],
            ),
            ("shared_artifact", vec!["units".into(), "guide wide".into()]),
            ("absent", vec!["moves".into()]),
            (
                "left_behind",
                vec![format!("reach {one}"), format!("trace {one}")],
            ),
            (
                "deep_chain",
                vec![format!("trace {two}"), format!("reach {one}")],
            ),
            ("wide", vec![format!("reach {one}")]),
            (
                "old_top",
                vec![format!("reach {one}"), format!("get {one}")],
            ),
        ];
        for root in [NextRoot::Current, NextRoot::Given("my dir")] {
            for (kind, meant) in &kinds {
                let next = after_doctor(&finding_of(kind), &names(), root);
                assert_eq!(next.len(), meant.len(), "{kind}: {next:?}");
                for (line, end) in next.iter().zip(meant) {
                    parsed(line).unwrap_or_else(|error| panic!("{line} does not parse: {error}"));
                    assert!(line.ends_with(&format!(" {end}")), "{kind}: {line}");
                    assert_eq!(
                        line.starts_with("whyshelf --root="),
                        matches!(root, NextRoot::Given(_)),
                        "{line}"
                    );
                }
            }
        }
        for (kind, _) in &kinds {
            assert!(after_doctor(&finding_of(kind), &names(), NextRoot::NotText).is_empty());
        }
        // The command that shows every finding is `doctor --all`, with the root the
        // run had, and none when that root is no text.
        for root in [NextRoot::Current, NextRoot::Given("my dir")] {
            let next = after_doctor_cut(root);
            assert_eq!(next.len(), 1, "{next:?}");
            let cli = parsed(&next[0]).unwrap();
            assert!(
                matches!(
                    cli.command,
                    BooksCommand::Read(ReadCommand::Doctor { all: true })
                ),
                "{next:?}"
            );
            assert_eq!(cli.root.is_some(), matches!(root, NextRoot::Given(_)));
        }
        assert!(after_doctor_cut(NextRoot::NotText).is_empty());
    }

    #[test]
    fn every_command_parses_with_the_placeholders_the_parse_reads_given_a_value() {
        for root in [
            NextRoot::Current,
            NextRoot::Given("books"),
            NextRoot::Given("my dir"),
        ] {
            for line in commands(&every_settlement(), &names(), root) {
                let words = shell_words(&line);
                let cli =
                    parsed(&line).unwrap_or_else(|error| panic!("{line} does not parse: {error}"));
                // What it parsed to is the command that was meant, not only some
                // command: the first word after the program and its `--root`.
                let first = words
                    .iter()
                    .skip(1)
                    .find(|w| !w.starts_with("--root="))
                    .map(String::as_str);
                let meant = matches!(
                    (&cli.command, first),
                    (
                        BooksCommand::AfterChange(AfterChangeCommand::Diff { .. }),
                        Some("diff")
                    ) | (
                        BooksCommand::AfterChange(AfterChangeCommand::Moves),
                        Some("moves")
                    ) | (
                        BooksCommand::Judge(JudgeCommand::Judge(
                            Verb::Same(..) | Verb::Moved { .. } | Verb::Approve(..)
                        )),
                        Some("judge")
                    )
                );
                assert!(meant, "{line} parsed as {:?}", cli.command);
                assert_eq!(cli.root.is_some(), matches!(root, NextRoot::Given(_)));
            }
        }
    }

    #[test]
    fn the_commands_of_a_member_of_an_amendment_parse_as_the_judgements_within_it() {
        let amendment = JudgementId::new(A_RECORD.parse::<EntityId>().unwrap());
        let id = docid(1);
        for root in [NextRoot::Current, NextRoot::Given("my dir")] {
            let next = after_member(amendment, id, &names(), root);
            assert_eq!(next.len(), 4, "{next:?}");
            let got: Vec<BooksCommand> = next
                .iter()
                .map(|line| {
                    let cli = parsed(line)
                        .unwrap_or_else(|error| panic!("{line} does not parse: {error}"));
                    assert_eq!(cli.root.is_some(), matches!(root, NextRoot::Given(_)));
                    cli.command
                })
                .collect();
            let reference: Reference = id.to_string().parse().unwrap();
            assert!(
                matches!(
                    &got[0],
                    BooksCommand::AfterChange(AfterChangeCommand::Diff { reference: r }) if *r == reference
                ),
                "{next:?}"
            );
            let BooksCommand::Judge(JudgeCommand::Judge(Verb::Approve(Decided(
                ApproveAsk::Named(requests),
            )))) = &got[1]
            else {
                panic!("an approval of one document: {next:?}");
            };
            assert_eq!(requests.len(), 1);
            assert_eq!(requests.first().reference, reference);
            assert!(
                matches!(
                    requests.first().judgement,
                    Judgement::Approve { amendment: Some(a), .. } if a == amendment
                ),
                "{next:?}"
            );
            for (command, verb) in got[2..].iter().zip(["deprecate", "retire"]) {
                let BooksCommand::Judge(JudgeCommand::Judge(judged)) = command else {
                    panic!("a judgement: {next:?}");
                };
                let within = match judged {
                    Verb::Deprecate {
                        documents: Decided(documents),
                        amendment: Some(a),
                        ..
                    } if verb == "deprecate" => documents.first() == &reference && *a == amendment,
                    Verb::Retire {
                        documents: Decided(documents),
                        amendment: Some(a),
                        ..
                    } if verb == "retire" => documents.first() == &reference && *a == amendment,
                    _ => false,
                };
                assert!(within, "{verb}: {next:?}");
            }
        }
        assert!(after_member(amendment, id, &names(), NextRoot::NotText).is_empty());
    }

    #[test]
    fn every_command_of_the_guide_parses_with_its_other_words_left_as_they_are() {
        for root in [NextRoot::Current, NextRoot::Given("my dir")] {
            let program = invocation(root).unwrap();
            for command in GuideCommand::all() {
                let line = guide_command(&command, &program);
                parsed(&line).unwrap_or_else(|error| panic!("{line} does not parse: {error}"));
            }
        }
        // A topic of the guide is the topic it names.
        for topic in GuideTopic::value_variants() {
            let line = guide_topic_command("whyshelf", *topic);
            let cli = Cli::try_parse_from(shell_words(&line)).unwrap();
            assert!(
                matches!(
                    cli.command,
                    BooksCommand::Read(ReadCommand::Guide { topic: Some(t) }) if t == *topic
                ),
                "{line}"
            );
        }
    }

    #[test]
    fn the_guide_and_stale_write_one_verb_by_one_builder() {
        // The command of the guide is the command `stale` gives, with the word for
        // the document left for a person.
        let id = docid(1);
        let written = document(id, None);
        for (settlement, of_guide) in [
            (Settlement::ReadDiff(id), GuideCommand::Diff),
            (
                Settlement::DeclareSame(SameSubject::Doc(id)),
                GuideCommand::Same,
            ),
            (
                Settlement::Approve(Approval::Until(id)),
                GuideCommand::ApproveUntil,
            ),
        ] {
            let of_stale = command(&settlement, &names(), "whyshelf");
            let guide = guide_command(&of_guide, "whyshelf");
            assert_eq!(of_stale.replace(&written, "'<doc>'"), guide);
        }
        assert_eq!(
            command(&Settlement::ApproveStale, &names(), "whyshelf"),
            guide_command(&GuideCommand::ApproveStale, "whyshelf")
        );
    }

    #[test]
    fn stale_gives_each_origin_its_commands_and_none_when_the_root_is_no_text() {
        use whyshelf_core::app::shelf::{Health, SettledOrigin, StaleReport};
        use whyshelf_core::domain::nonempty::NonEmptySet;
        use whyshelf_core::domain::shelf::freshness::{Origin, OriginEvent, OriginGroup};

        let report = StaleReport {
            entries: Vec::new(),
            origins: vec![
                SettledOrigin {
                    group: OriginGroup {
                        origin: Origin::Doc(docid(1)),
                        degraded: [docid(1)].into(),
                        held: NonEmptySet::new((OriginEvent::Edited, docid(1)), []),
                    },
                    next: vec![Settlement::ReadDiff(docid(1)), Settlement::FindMoves],
                    withheld: Vec::new(),
                },
                SettledOrigin {
                    group: OriginGroup {
                        origin: Origin::Doc(docid(2)),
                        degraded: [docid(2)].into(),
                        held: NonEmptySet::new((OriginEvent::NotValid, docid(2)), []),
                    },
                    next: Vec::new(),
                    withheld: Vec::new(),
                },
            ],
            unknown: Vec::new(),
            held: whyshelf_core::app::shelf::Gate::Holds,
            names: Names::default(),
            health: Health::default(),
            notice: whyshelf_core::domain::shelf::store::StoreNotice::Quiet,
        };
        let given = super::super::stale(&report, NextRoot::Given("books"));
        let nexts: Vec<Vec<String>> = given.origins.iter().map(|o| o.next.clone()).collect();
        assert_eq!(
            nexts,
            [
                vec![
                    format!("whyshelf --root=books diff {}", docid(1)),
                    "whyshelf --root=books moves".to_owned()
                ],
                Vec::new()
            ]
        );
        // `next` is the commands of `steps`, in their order.
        for origin in &given.origins {
            let of_steps: Vec<&str> = origin.steps.iter().map(|s| s.command.as_str()).collect();
            assert_eq!(origin.next, of_steps);
        }
        assert_eq!(given.guide, ["whyshelf --root=books guide after-change"]);
        let not_text = super::super::stale(&report, NextRoot::NotText);
        for origin in &not_text.origins {
            assert!(origin.next.is_empty() && origin.steps.is_empty());
        }
        assert!(not_text.guide.is_empty());
    }

    /// The ends of a change through Git, with the end after.
    fn git(since: &str, until: GitAfter) -> ChangeAsk {
        ChangeAsk::Git {
            since: since.to_owned(),
            until,
        }
    }

    /// The ends of a change through two directories.
    fn files(before: &str, after: FilesAfter) -> ChangeAsk {
        ChangeAsk::Files {
            before: PathBuf::from(before),
            after,
        }
    }

    /// A directory after a change that was given.
    fn dir(path: &str) -> FilesAfter {
        FilesAfter::Dir(PathBuf::from(path))
    }

    /// A revision after a change that was given.
    fn rev(rev: &str) -> GitAfter {
        GitAfter::Commit(rev.to_owned())
    }

    #[test]
    fn gate_again_writes_an_end_only_when_it_was_given() {
        let none: &[String] = &[];
        let again = |change: &ChangeAsk, root| gate_command(Some(change), none, root);
        // An end left out is left out again.
        assert_eq!(
            again(&git("3f2a91c", GitAfter::Default), NextRoot::Current),
            Ok("whyshelf gate --since 3f2a91c".to_owned())
        );
        // An end given is written, `HEAD` too: it is no longer the same as none.
        assert_eq!(
            again(&git("3f2a91c", rev("HEAD")), NextRoot::Current),
            Ok("whyshelf gate --since 3f2a91c --until HEAD".to_owned())
        );
        assert_eq!(
            again(&git("3f2a91c", rev("v2")), NextRoot::Current),
            Ok("whyshelf gate --since 3f2a91c --until v2".to_owned())
        );
        assert_eq!(
            again(&git("3f2a91c", GitAfter::Index), NextRoot::Current),
            Ok("whyshelf gate --since 3f2a91c --index".to_owned())
        );
        assert_eq!(
            again(&git("HEAD~1", GitAfter::Default), NextRoot::Given("p")),
            Ok("whyshelf --root=p gate --since 'HEAD~1'".to_owned())
        );
        assert_eq!(
            gate_command(None, none, NextRoot::Current),
            Ok("whyshelf gate".to_owned())
        );
        // The project root after, left out, is left out; a directory given is written.
        assert_eq!(
            again(&files("old", FilesAfter::ProjectRoot), NextRoot::Current),
            Ok("whyshelf gate --before old".to_owned())
        );
        assert_eq!(
            again(&files("old", dir("new dir")), NextRoot::Current),
            Ok("whyshelf gate --before old --after 'new dir'".to_owned())
        );
        // The references given are written, one word each.
        let within = ["DEC-3".to_owned(), "REQ-4".to_owned()];
        let default = git("a", GitAfter::Default);
        assert_eq!(
            gate_command(Some(&default), &within, NextRoot::Current),
            Ok("whyshelf gate --since a --within DEC-3 REQ-4".to_owned())
        );
    }

    #[test]
    fn the_command_of_gate_again_cannot_be_written_for_the_root_first_then_each_directory() {
        let none: &[String] = &[];
        let default = git("a", GitAfter::Default);
        assert_eq!(
            gate_command(Some(&default), none, NextRoot::NotText),
            Err(GateUnwritable::Root)
        );
        assert_eq!(
            gate_command(None, none, NextRoot::NotText),
            Err(GateUnwritable::Root)
        );
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            let not_text = || PathBuf::from(std::ffi::OsStr::from_bytes(b"old\xff"));
            let before = ChangeAsk::Files {
                before: not_text(),
                after: FilesAfter::ProjectRoot,
            };
            assert_eq!(
                gate_command(Some(&before), none, NextRoot::Current),
                Err(GateUnwritable::Directory(DirEnd::Before))
            );
            let both = ChangeAsk::Files {
                before: not_text(),
                after: FilesAfter::Dir(not_text()),
            };
            assert_eq!(
                gate_command(Some(&both), none, NextRoot::Current),
                Err(GateUnwritable::Directory(DirEnd::Before))
            );
            let after = ChangeAsk::Files {
                before: PathBuf::from("old"),
                after: FilesAfter::Dir(not_text()),
            };
            assert_eq!(
                gate_command(Some(&after), none, NextRoot::Current),
                Err(GateUnwritable::Directory(DirEnd::After))
            );
            // The root is said before a directory.
            assert_eq!(
                gate_command(Some(&both), none, NextRoot::NotText),
                Err(GateUnwritable::Root)
            );
        }
    }

    #[test]
    fn every_command_of_gate_again_parses_as_gate_with_its_ends() {
        let within = ["DEC-3".to_owned()];
        for root in [NextRoot::Current, NextRoot::Given("my dir")] {
            for change in [
                git("HEAD~1", GitAfter::Default),
                git("HEAD~1", rev("HEAD")),
                git("a b", GitAfter::Index),
                git("a", rev("v2")),
                files("old dir", FilesAfter::ProjectRoot),
                files("old", dir("new")),
            ] {
                let line = gate_command(Some(&change), &within, root).unwrap();
                let cli =
                    parsed(&line).unwrap_or_else(|error| panic!("{line} does not parse: {error}"));
                match cli.command {
                    BooksCommand::AfterChange(AfterChangeCommand::Gate(Decided(
                        GateAsk::Change {
                            ends,
                            named: NamedFrom::Flag(refs),
                        },
                    ))) => {
                        assert_eq!(
                            refs.refs().clone().into_vec(),
                            ["DEC-3".parse::<Reference>().unwrap()],
                            "{line}"
                        );
                        // The command asks for the ends it was written from: an end
                        // left out is left out as it was, and one given is kept.
                        assert_eq!(ends, change, "{line}");
                    }
                    other => panic!("{line} parsed as {other:?}"),
                }
                assert_eq!(cli.root.is_some(), matches!(root, NextRoot::Given(_)));
            }
        }
    }

    #[test]
    fn the_guide_gives_gate_since_a_revision() {
        assert_eq!(
            guide_command(&GuideCommand::Gate, "whyshelf"),
            "whyshelf gate --since '<rev>'"
        );
    }

    #[test]
    fn the_stale_approval_takes_no_document_and_the_until_one_takes_a_time() {
        let line = &commands(&[Settlement::ApproveStale], &names(), NextRoot::Current)[0];
        let cli = parsed(line).unwrap();
        assert!(matches!(
            cli.command,
            BooksCommand::Judge(JudgeCommand::Judge(Verb::Approve(Decided(
                ApproveAsk::Chosen(ApproveChosenRequest {
                    choose: Choose::Stale,
                    until: None,
                    ..
                })
            ))))
        ));
        let line = &commands(
            &[Settlement::Approve(Approval::Until(docid(1)))],
            &names(),
            NextRoot::Current,
        )[0];
        // The time is written as the placeholder, right after `--until`.
        let words = shell_words(line);
        let at = words.iter().position(|word| word == "--until").unwrap();
        assert_eq!(words[at + 1], UNTIL, "{line}");
        let cli = parsed(line).unwrap();
        let BooksCommand::Judge(JudgeCommand::Judge(Verb::Approve(Decided(ApproveAsk::Named(
            requests,
        ))))) = cli.command
        else {
            panic!("{line} is not the approval of the documents named");
        };
        assert_eq!(requests.len(), 1, "{line}");
        assert!(
            matches!(
                &requests.first().judgement,
                Judgement::Approve { until: Some(until), .. }
                    if *until == parse_time(A_TIME).unwrap()
            ),
            "{line}"
        );
    }

    #[test]
    fn the_placeholders_the_parse_reads_are_written_as_they_are() {
        // The commands a person sees keep each placeholder of `FILLED` as one word: the
        // tests give it a value only to parse it.
        let guide = GuideCommand::all()
            .into_iter()
            .map(|command| guide_command(&command, "whyshelf"));
        let lines: Vec<String> = commands(&every_settlement(), &names(), NextRoot::Current)
            .into_iter()
            .chain(guide)
            .collect();
        for (placeholder, _) in FILLED {
            assert!(
                lines
                    .iter()
                    .any(|line| shell_words(line).iter().any(|word| word == placeholder)),
                "no command writes {placeholder} as one word"
            );
        }
    }
}
