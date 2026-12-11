//! `whyshelf ...`: the commands on a shelf of books, over
//! [`whyshelf_core::app::shelf`] and the adapters of `whyshelf_infra::shelf`.
//!
//! Every command answers in JSON.
//!
//! ```text
//!   whyshelf <cmd> --> Project (infra::shelf) --> ShelfApp (app::shelf) --> report
//!                                                                            |
//!                                            output::* (serde) -> stdout, exit status
//! ```
//!
//! `get --approved` and `diff` only read: they bring back the content an approval
//! saw (through Git, by the address the record kept) for a person to read, and
//! never put anything back in place; that is Git's work and a person's. The text of
//! a difference is made here, by [`textdiff`], from the two contents the use case
//! gives as values.
//!
//! The exit status:
//!
//! | exit | meaning |
//! |---|---|
//! | 0 | the answer was given |
//! | 1 | `check` found something wrong (or `map`, `cover` or `unlinked` a declaration that cannot be used), `gate` found a part that does not pass (when no part failed to answer), `stale --exit-code` found an approval that does not hold, `contrast --exit-code` found the ledger before not kept whole after, `fmt --check` found a file not in the form (one it would write, or one it would leave alone), or a rule of the model refused the judgement (nothing was written; for `judge same`, a document that is not valid, an edit pinned under a link that no longer writes the name or by a document that is not valid, or a pinned hash with nothing behind it now or that cannot be told now; for `judge moved`, something still at the old name, nothing at the new one, or a name that cannot be told now (with `--prefix`, any name under the prefix of that kind, each listed in `refused`, and a name an adapter gave no answer for); for `judge exempt`, a document whose file is invalid, or an artifact when the names its link's selection takes cannot all be listed; one no file carries is a reference that names no document, exit 2; for `rekey`, files that could not be read and may write the key or link to it, a file `fmt` would leave alone, or files that would not read as planned, each listed in `problems`) |
//! | 2 | the request is wrong (for `gate`, a part that could not answer for a wrong request, when none failed the run, or a `--within` that holds no reference or a word that is none; for every command that reads the ledger, a pin made under a version of whyshelf's interpretation newer than this whyshelf knows, and for every `judge`, a record of the ledger of a newer form than it reads: install a newer whyshelf; a reference that names nothing or several documents, a declaration that cannot be used, a `--book` of `unlinked` that is not declared, a filter of `status` that is not a request (a `--book` that is no name or not declared, a `--standing` that is no standing, a `--readers` that is no count of readers, a `--where` with no `=`, a field no book declares, or a value no book that declares the field reads), `get --approved` or `diff` of a document no approval stands about; for `new`, an unknown book, a key that is taken or malformed, a book of slugs with no `--key`, entries the book refuses, each listed in `problems`, or a file already at the path; for `new --from`, the same for every line of the file at once (each problem says its line), a line that is no JSON object of the shape of `schema`'s `inputs."new --from"`, a name that stands for no line, or a file with no line to write, with nothing written; for `init`, anything at the declaration's path or a document's, or a file that already writes a key the template gives, each listed in `problems`, a declaration template that is not sound, or a file that came to be at a path between the look and the write (the files written before are listed); for `judge same`, a path no valid document links (one only a document not valid links, or whose link dropped it, among them), a `--from` hash nothing pinned, several earlier hashes and none named, a pin whose comparison changed or whose hash was made under an older version of whyshelf's interpretation, nothing to declare (no pin of the name holds a hash, whatever is there now), or an edit the actor already declared, which awaits another name; for `judge moved`, two names that are one, an old name no pin of an approval that stands is read as now (one only a link writes, or one already moved away), or pins read as it in two spaces (with `--prefix`, two prefixes that are one, a prefix no pinned name of any space is under, or only names no space can write under the new prefix, each listed in `refused`); for `judge exempt`, a `--from` that is no covering link into the document's book (not declared, declared with no cover, or into another book), a document the link reaches now or one decided against (an exemption unneeded at once), or a document an exemption already exempts from it (with `--artifact`, a `--from` that is no link to artifacts with a cover, a name its selection does not take now, or one a document reaches); for `cover`, a `--link` that is no covering link to artifacts; for `vocabulary`, a name that is no vocabulary of the declaration; for `judge withdraw`, an id that is no decision or declaration, or one already withdrawn (with `--surplus`, a declaration that cannot be used; no exemption to withdraw is an answer, exit 0, with nothing written); for `rekey`, a document no file carries or that is not one file with an identity and a key that read, a new key that is taken or that the book refuses, a word for a document that writes no key in a link or two words for one, a document that writes the old key in a link and that no approval and no word decides, or whose word is against its approval (every one listed in `problems`), a file already at the new file, or a file no longer what was read) |
//! | 3 | the run failed (for `gate`, a part that could not answer because its run failed, the trailers of the change among them; no declaration of the books where a command reads one, at either end of a change for `impact` (for `contrast`, that side's answer, whose ledger is read all the same); a file could not be read or written, the file of `new --from` among them (missing, unreadable, not UTF-8) with nothing written; for `init` and `rekey`, part way too, with the files written (for `rekey`, those not put back) listed in `problems`; or a template `init` ships cannot be read) |
//!
//! `init` writes the declaration and the documents of a template of
//! `whyshelf_infra::shelf::init`, each where nothing is, or nothing at all.
//! `new` is the one command that writes new documents of a person's. Its values arrive as text
//! and are given to the use case as text; the use case reads them by the book's
//! declaration, and the domain judges the document before anything is written.
//! `new --from` writes a run of them from a file of JSON lines ([`new_lines`]), all
//! or none, reading the shelf once.
//! `fmt` writes over a document's file, in the form `new` writes, and only when that
//! changes no reading of it; `rekey` does so for the links it rewrites, makes the file
//! of the document that takes a new key and removes the one it was in, all or none.

// `ShelfError` and the refusals of the domain hold lists of problems; they are
// returned once, at the end of a command, so their size costs nothing.
#![allow(clippy::result_large_err)]

pub mod args;
pub mod new_lines;
pub mod output;
pub mod textdiff;

#[cfg(test)]
mod exit_tests;
#[cfg(test)]
mod new_tests;
#[cfg(test)]
mod same_meaning_tests;
#[cfg(test)]
mod stale_tests;
#[cfg(test)]
mod status_ask_tests;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use whyshelf_core::app::shelf::{
    ApproveChosenRequest, AttributionAsk, Choose, ContrastReport, CoverLinkAsk, CoverReport,
    EntryInput, ErrorClass, ExemptAsk, ExemptRequest, GateExit, ImpactReport, JudgeRequest,
    Judgement, MapReport, MovedRequest, NewDocRequest, PendingScope, PrefixMovedRequest,
    ReinterpretMode, ReinterpretRequest, RekeyRequest, SameMeaningAbout, SameMeaningRequest,
    ShelfApp, ShelfError, StaleReport, UnlinkedAsk, UnlinkedFilter, UnlinkedReport,
    WithdrawRequest, WithdrawSurplusRequest,
};
use whyshelf_core::domain::actor::Actor;
use whyshelf_core::domain::hash::ContentHash;
use whyshelf_core::domain::id::EntityId;
use whyshelf_core::domain::nonempty::{NonBlank, NonEmptyVec};
use whyshelf_core::domain::shelf::artifact::{ArtifactName, NamePrefix, PrefixMove};
use whyshelf_core::domain::shelf::build::DropAsk;
use whyshelf_core::domain::shelf::change_gate::Named;
use whyshelf_core::domain::shelf::filter::{FieldAsk, FieldWant, StatusFilterAsk};
use whyshelf_core::domain::shelf::freshness::StandingKind;
use whyshelf_core::domain::shelf::ledger::{JudgementId, ReaderCount};
use whyshelf_core::domain::shelf::lookup::Reference;
use whyshelf_core::domain::shelf::schema::{BookName, EntryName};
use whyshelf_core::domain::shelf::units::UnitsOf;
use whyshelf_core::domain::shelf::vocabulary_use::VocabularyAsk;
use whyshelf_infra::shelf::init;
use whyshelf_infra::shelf::state::ChangeAsk;
use whyshelf_infra::shelf::system::parse_time;
use whyshelf_infra::shelf::{OpenError, Project};

pub use args::BooksCommand;
use args::{
    AfterChangeCommand, Common, GateArgs, ImpactArgs, JudgeCommand, ReadCommand, RepairCommand,
    SameArgs, StartCommand, Verb,
};

use crate::args::relations::WithRelations;

/// The environment variable that names who judges.
const ACTOR_VAR: &str = "WHYSHELF_ACTOR";

/// The environment variable that names who ran the command, when it is not the one
/// who judges.
const RAN_BY_VAR: &str = "WHYSHELF_RAN_BY";

/// The environment variable that names cargo's build directory, where the docs of
/// the space `rust-item` are looked for first.
const CARGO_TARGET_DIR_VAR: &str = "CARGO_TARGET_DIR";

/// The exit status of a command.
#[derive(Debug, Clone, Copy)]
enum Exit {
    Ok = 0,
    Stopped = 1,
    Request = 2,
    Failed = 3,
}

/// The answer to arguments that are no command: `--help` and `--version` as the
/// text they are, with exit 0; any other as the error JSON of a request on stdout,
/// its text on stderr, and exit 2, as every wrong request is answered.
pub fn refuse_arguments(error: &clap::Error) -> ExitCode {
    use clap::error::ErrorKind;
    match error.kind() {
        ErrorKind::DisplayHelp | ErrorKind::DisplayVersion => {
            // clap writes help to stdout; a failure to write it is no answer to give.
            let _ = error.print();
            ExitCode::from(Exit::Ok as u8)
        }
        _ => {
            let text = error.render().to_string();
            eprint!("{text}");
            // The sentence is what comes before the usage and the tip, on one line.
            let message = text
                .lines()
                .take_while(|line| !line.starts_with("Usage:"))
                .map(str::trim)
                .filter(|line| {
                    !line.is_empty()
                        && !line.starts_with("tip:")
                        && !line.starts_with("For more information")
                })
                .collect::<Vec<_>>()
                .join(" ");
            let message = message.trim_start_matches("error: ").to_owned();
            let message = if message.is_empty()
                || error.kind() == ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
            {
                "a command is needed (see --help)".to_owned()
            } else {
                message
            };
            print(&output::usage(message));
            ExitCode::from(Exit::Request as u8)
        }
    }
}

/// Run a command on the project at `root`.
///
/// `root` is the `--root` given, if one was (the current directory otherwise): the
/// `next` commands of `init` and of `stale` carry it as it was typed.
pub async fn run(root: Option<PathBuf>, command: BooksCommand) -> ExitCode {
    let typed_root = root.clone();
    let project = match Project::new(
        root.unwrap_or_else(|| PathBuf::from(".")),
        std::env::var(ACTOR_VAR).ok(),
        std::env::var(RAN_BY_VAR).ok(),
        std::env::var_os(CARGO_TARGET_DIR_VAR).map(PathBuf::from),
    ) {
        Ok(project) => project,
        Err(error) => return failed_run(&error),
    };
    let result = match command {
        BooksCommand::Start(StartCommand::Init { template, sample }) => {
            let template = if sample {
                init::Template::Sample
            } else {
                template.unwrap_or_default()
            };
            let request = match template.request() {
                Ok(request) => request,
                Err(error) => return failed_run(&error),
            };
            let book = template.first_book();
            let root = next_root(typed_root.as_deref());
            ShelfApp::new(project).init(request).await.map(|done| {
                let exit = print(&output::initialized(&done, book, root));
                for warning in output::init_warnings(&done) {
                    eprintln!("{warning}");
                }
                warn_no_next(root, typed_root.as_deref());
                exit
            })
        }
        BooksCommand::Start(StartCommand::Schema {
            front_matter: false,
        }) => Ok(print(&output::schemas())),
        BooksCommand::Start(StartCommand::Schema { front_matter: true }) => ShelfApp::new(project)
            .front_matter_shapes()
            .await
            .map(|shapes| print(&output::schemas_with_front_matter(&shapes))),
        // The guide reads nothing of the project; a text of it that cannot be made is
        // a text this whyshelf ships, as a template of `init` is.
        BooksCommand::Read(ReadCommand::Guide { topic }) => {
            let root = next_root(typed_root.as_deref());
            return match output::guide(topic.unwrap_or_default(), root) {
                Ok(answer) => {
                    let exit = print(&answer);
                    warn_guide_without_root(root, typed_root.as_deref());
                    ExitCode::from(exit as u8)
                }
                Err(error) => failed_run(&error),
            };
        }
        BooksCommand::Start(StartCommand::Check) => {
            let root = next_root(typed_root.as_deref());
            ShelfApp::new(project).books_check().await.map(|check| {
                print(&output::books_check(&check, root));
                warn_no_next(root, typed_root.as_deref());
                for warning in output::check_warnings(&check) {
                    eprintln!("{warning}");
                }
                for note in output::check_notes(&check) {
                    eprintln!("{note}");
                }
                if check.is_clean() {
                    Exit::Ok
                } else {
                    Exit::Stopped
                }
            })
        }
        BooksCommand::Start(StartCommand::Map) => {
            ShelfApp::new(project)
                .map()
                .await
                .map(|r| match print(&output::map(&r)) {
                    Exit::Ok => map_exit(&r),
                    failed => failed,
                })
        }
        BooksCommand::Read(ReadCommand::Cover { link }) => {
            let ask = link.map(|args::BookLink { book, link }| CoverLinkAsk { book, link });
            let root = next_root(typed_root.as_deref());
            ShelfApp::new(project).cover(ask).await.map(|r| {
                let exit = print(&output::cover(&r, root));
                warn_no_next(root, typed_root.as_deref());
                // A declaration that cannot be used reads nothing, so tells nothing.
                if let CoverReport::Covered { notice, .. } = &r {
                    for warning in output::store_warnings(notice) {
                        eprintln!("{warning}");
                    }
                }
                match exit {
                    Exit::Ok => cover_exit(&r),
                    failed => failed,
                }
            })
        }
        BooksCommand::Read(ReadCommand::Status {
            books,
            standings,
            readers,
            wheres,
            withouts,
            withs,
        }) => match status_ask(&books, &standings, &readers, &wheres, &withouts, &withs) {
            Ok(ask) => ShelfApp::new(project).status_filtered(&ask).await.map(|r| {
                let exit = print(&output::status(&r));
                for warning in output::store_warnings(&r.notice) {
                    eprintln!("{warning}");
                }
                exit
            }),
            Err(message) => {
                eprintln!("error: {message}");
                print(&output::usage(message));
                return ExitCode::from(Exit::Request as u8);
            }
        },
        BooksCommand::Read(ReadCommand::Get {
            reference,
            approved: false,
        }) => ShelfApp::new(project).get(&reference).await.map(|r| {
            let exit = print(&output::get(&r));
            for warning in output::store_warnings(&r.notice) {
                eprintln!("{warning}");
            }
            exit
        }),
        BooksCommand::Read(ReadCommand::Get {
            reference,
            approved: true,
        }) => ShelfApp::new(project)
            .show_approved(&reference)
            .await
            .map(|r| {
                let exit = print(&output::approved(&r));
                for warning in output::store_warnings(&r.notice) {
                    eprintln!("{warning}");
                }
                exit
            }),
        BooksCommand::Read(ReadCommand::Trace { reference }) => {
            ShelfApp::new(project).trace(&reference).await.map(|r| {
                let exit = print(&output::trace(&r));
                for warning in output::store_warnings(&r.notice) {
                    eprintln!("{warning}");
                }
                exit
            })
        }
        // clap requires one reference or more; a list with none is the domain's refusal.
        BooksCommand::Read(ReadCommand::Reach { references }) => {
            match NonEmptyVec::from_vec(references).map_err(|e| e.to_string()) {
                Ok(references) => ShelfApp::new(project).reach(&references).await.map(|r| {
                    let exit = print(&output::reach(&r));
                    for warning in output::reach_warnings(&r) {
                        eprintln!("{warning}");
                    }
                    exit
                }),
                Err(message) => {
                    eprintln!("error: {message}");
                    print(&output::usage(message));
                    return ExitCode::from(Exit::Request as u8);
                }
            }
        }
        // The commands that read two ends of a change open them as asked, in place of
        // the project as it is.
        BooksCommand::AfterChange(AfterChangeCommand::Impact(WithRelations(ImpactArgs {
            way,
            within,
            exit_code,
        }))) => {
            return match change_ask(way) {
                Ok(ask) => impact(typed_root, ask, within, exit_code).await,
                Err(refused) => refused,
            };
        }
        BooksCommand::AfterChange(AfterChangeCommand::Contrast {
            way,
            all,
            exit_code,
        }) => {
            return match change_ask(way) {
                Ok(ask) => contrast(typed_root, ask, all, exit_code).await,
                Err(refused) => refused,
            };
        }
        BooksCommand::AfterChange(AfterChangeCommand::Gate(WithRelations(GateArgs {
            flags,
            within,
        }))) => {
            return gate(project, typed_root, flags.0, within).await;
        }
        BooksCommand::Read(ReadCommand::Unlinked {
            book,
            no_incoming,
            no_outgoing,
        }) => match unlinked_filter(book.as_deref(), no_incoming, no_outgoing) {
            Ok(filter) => ShelfApp::new(project).unlinked(&filter).await.map(|r| {
                let exit = print(&output::unlinked(&r));
                // A declaration that cannot be used reads nothing, so tells nothing.
                if let UnlinkedReport::Answered { notice, .. } = &r {
                    for warning in output::store_warnings(notice) {
                        eprintln!("{warning}");
                    }
                }
                match exit {
                    Exit::Ok => unlinked_exit(&r),
                    failed => failed,
                }
            }),
            Err(message) => {
                eprintln!("error: {message}");
                print(&output::usage(message));
                return ExitCode::from(Exit::Request as u8);
            }
        },
        BooksCommand::AfterChange(AfterChangeCommand::Stale { exit_code }) => {
            ShelfApp::new(project).stale().await.map(|r| {
                let root = next_root(typed_root.as_deref());
                let exit = print(&output::stale(&r, root));
                warn_no_next(root, typed_root.as_deref());
                for warning in output::stale_warnings(&r) {
                    eprintln!("{warning}");
                }
                match exit {
                    Exit::Ok => stale_exit(&r, exit_code),
                    failed => failed,
                }
            })
        }
        BooksCommand::AfterChange(AfterChangeCommand::Units { pending }) => {
            let of = match pending {
                true => UnitsOf::DegradedAndPending,
                false => UnitsOf::Degraded,
            };
            ShelfApp::new(project).units(of).await.map(|r| {
                let exit = print(&output::units(&r));
                for warning in output::units_warnings(&r) {
                    eprintln!("{warning}");
                }
                exit
            })
        }
        BooksCommand::Read(ReadCommand::Stats { since }) => {
            match since
                .as_deref()
                .map(|t| parse_time(t).map_err(|e| format!("--since `{t}`: {e}")))
                .transpose()
            {
                Ok(at) => ShelfApp::new(project).stats(at).await.map(|r| {
                    let exit = print(&output::stats(&r, since.as_deref()));
                    for warning in output::store_warnings(&r.notice) {
                        eprintln!("{warning}");
                    }
                    exit
                }),
                Err(message) => {
                    eprintln!("error: {message}");
                    print(&output::usage(message));
                    return ExitCode::from(Exit::Request as u8);
                }
            }
        }
        BooksCommand::Read(ReadCommand::Doctor { all }) => {
            ShelfApp::new(project).doctor().await.map(|r| {
                let root = next_root(typed_root.as_deref());
                let exit = print(&output::doctor(&r, root, all));
                warn_no_next(root, typed_root.as_deref());
                for warning in output::store_warnings(&r.notice) {
                    eprintln!("{warning}");
                }
                exit
            })
        }
        BooksCommand::Read(ReadCommand::Vocabulary { names }) => ShelfApp::new(project)
            .vocabulary(&VocabularyAsk { names })
            .await
            .map(|r| {
                let exit = print(&output::vocabulary(&r));
                for warning in output::store_warnings(&r.notice) {
                    eprintln!("{warning}");
                }
                exit
            }),
        BooksCommand::AfterChange(AfterChangeCommand::Moves) => {
            ShelfApp::new(project).moves().await.map(|r| {
                let exit = print(&output::moves(&r));
                for warning in output::store_warnings(&r.notice) {
                    eprintln!("{warning}");
                }
                exit
            })
        }
        BooksCommand::AfterChange(AfterChangeCommand::Diff { reference }) => {
            ShelfApp::new(project).diff(&reference).await.map(|r| {
                let exit = print(&output::diff(&r));
                for warning in output::store_warnings(&r.notice) {
                    eprintln!("{warning}");
                }
                exit
            })
        }
        BooksCommand::Repair(RepairCommand::Fmt { check, drops }) => {
            let ask = match drop_ask(&drops) {
                Ok(ask) => ask,
                Err(message) => {
                    eprintln!("error: {message}");
                    print(&output::usage(message));
                    return ExitCode::from(Exit::Request as u8);
                }
            };
            let mut app = ShelfApp::new(project);
            let report = if check {
                app.fmt_check(&ask).await
            } else {
                app.fmt(&ask).await
            };
            report.map(|r| {
                let exit = print(&output::fmt(&r, check));
                for warning in output::fmt_warnings(&r) {
                    eprintln!("{warning}");
                }
                match exit {
                    Exit::Ok if check && !r.all_in_form() => Exit::Stopped,
                    other => other,
                }
            })
        }
        BooksCommand::Repair(RepairCommand::Rekey {
            reference,
            key,
            follow,
            stay,
            both,
            dry_run,
        }) => ShelfApp::new(project)
            .rekey(RekeyRequest {
                target: reference,
                key,
                follow,
                stay,
                both,
                dry_run,
            })
            .await
            .map(|r| print(&output::rekey(&r))),
        BooksCommand::Start(StartCommand::New {
            from: Some(path), ..
        }) => match new_lines::requests_from(&path).await {
            Ok(requests) if requests.is_empty() => {
                let message = format!("--from {path}: no line to write");
                eprintln!("error: {message}");
                print(&output::usage(message));
                return ExitCode::from(Exit::Request as u8);
            }
            Ok(requests) => ShelfApp::new(project)
                .new_docs(requests)
                .await
                .map(|many| print(&output::new_many(&many))),
            Err(new_lines::FromRefused::Unreadable(error)) => return failed_run(&error),
            Err(new_lines::FromRefused::Lines(refused)) => {
                eprintln!("error: {}", refused.messages.join("; "));
                for problem in &refused.problems {
                    eprintln!("  {problem}");
                }
                print(&output::lines_refused(refused.messages, refused.problems));
                return ExitCode::from(Exit::Request as u8);
            }
        },
        BooksCommand::Start(StartCommand::New {
            book,
            title,
            key,
            entries,
            body,
            from: None,
        }) => match new_request(
            book.as_deref().unwrap_or_default(),
            title,
            key,
            entries,
            body,
        ) {
            Ok(request) => ShelfApp::new(project)
                .new_doc(request)
                .await
                .map(|created| print(&output::created(&created))),
            Err(message) => {
                eprintln!("error: {message}");
                print(&output::usage(message));
                return ExitCode::from(Exit::Request as u8);
            }
        },
        BooksCommand::Judge(JudgeCommand::Judge(verb)) => match judge_run(verb) {
            Ok(JudgeRun::Decide(requests)) => {
                ShelfApp::new(project).judge_all(requests).await.map(|r| {
                    let exit = print(&output::judged(&r));
                    for warning in output::judged_warnings(&r) {
                        eprintln!("{warning}");
                    }
                    exit
                })
            }
            Ok(JudgeRun::Chosen(request)) => ShelfApp::new(project)
                .approve_chosen(request)
                .await
                .map(|r| {
                    let exit = print(&output::chosen_approved(&r));
                    for warning in output::chosen_approved_warnings(&r) {
                        eprintln!("{warning}");
                    }
                    exit
                }),
            Ok(JudgeRun::Same(requests)) => ShelfApp::new(project)
                .same_meaning(requests)
                .await
                .map(|r| print(&output::same_meaning(&r))),
            Ok(JudgeRun::Moved(requests)) => ShelfApp::new(project)
                .moved(requests)
                .await
                .map(|r| print(&output::moved(&r))),
            Ok(JudgeRun::MovedPrefix(request)) => ShelfApp::new(project)
                .moved_prefix(request)
                .await
                .map(|r| print(&output::moved_prefix(&r))),
            Ok(JudgeRun::Exempt(requests)) => ShelfApp::new(project)
                .exempt(requests)
                .await
                .map(|r| print(&output::exempted(&r))),
            Ok(JudgeRun::Withdraw(request)) => ShelfApp::new(project)
                .withdraw(request)
                .await
                .map(|r| print(&output::withdrawn(&r))),
            Ok(JudgeRun::WithdrawSurplus(request)) => ShelfApp::new(project)
                .withdraw_surplus(request)
                .await
                .map(|r| {
                    let exit = print(&output::surplus_withdrawn(&r));
                    for line in output::surplus_withdrawn_lines(&r) {
                        eprintln!("{line}");
                    }
                    exit
                }),
            Ok(JudgeRun::Reinterpret(request)) => ShelfApp::new(project)
                .reinterpret(request)
                .await
                .map(|r| print(&output::reinterpreted(&r))),
            Err(message) => {
                eprintln!("error: {message}");
                print(&output::usage(message));
                return ExitCode::from(Exit::Request as u8);
            }
        },
    };
    let exit = match result {
        Ok(exit) => exit,
        Err(error) => report(&error),
    };
    ExitCode::from(exit as u8)
}

/// What a `judge` command asks for: decisions, declarations that an edit keeps the
/// meaning, that an artifact moved, that a document is exempt from a covering link or
/// that pins hold under a later interpretation, or a withdrawal. Each is a use case,
/// with requests of its own.
enum JudgeRun {
    Decide(Vec<JudgeRequest>),
    Chosen(ApproveChosenRequest),
    Same(Vec<SameMeaningRequest>),
    Moved(Vec<MovedRequest>),
    MovedPrefix(PrefixMovedRequest),
    Exempt(Vec<ExemptRequest>),
    Withdraw(WithdrawRequest),
    WithdrawSurplus(WithdrawSurplusRequest),
    Reinterpret(ReinterpretRequest),
}

/// The requests of a `judge` command, one per document or file named, or why the
/// arguments are not one.
fn judge_run(verb: Verb) -> Result<JudgeRun, String> {
    let reason = |text: &Option<String>| {
        text.as_deref()
            .map(|t| NonBlank::new(t).map_err(|e| format!("--reason: {e}")))
            .transpose()
    };
    // The names a command line gives of who judges and who ran it: a form that is no
    // name is a wrong request, and a name left out is the port's.
    let by_of = |actor: Option<String>, ran_by: Option<String>| -> Result<AttributionAsk, String> {
        let name_of = |flag: &str, name: Option<String>| {
            name.map(|n| Actor::new(&n).map_err(|e| format!("--{flag} `{n}`: {e}")))
                .transpose()
        };
        Ok(AttributionAsk {
            actor: name_of("actor", actor)?,
            ran_by: name_of("ran-by", ran_by)?,
        })
    };
    let (judgement, common) = match verb {
        Verb::Same(WithRelations(SameArgs {
            references,
            artifacts,
            from,
            reason,
            actor,
            ran_by,
        })) => {
            let reason = NonBlank::new(&reason).map_err(|e| format!("--reason: {e}"))?;
            let by = by_of(actor, ran_by)?;
            let about: Vec<SameMeaningAbout> = references
                .into_iter()
                .map(SameMeaningAbout::Doc)
                .chain(artifacts.into_iter().map(SameMeaningAbout::Artifact))
                .collect();
            let from = from
                .map(|h| {
                    h.parse::<ContentHash>()
                        .map_err(|e| format!("--from `{h}`: {e}"))
                })
                .transpose()?;
            if from.is_some() && about.len() != 1 {
                return Err("--from names the earlier hash of one document or file".to_owned());
            }
            return Ok(JudgeRun::Same(
                about
                    .into_iter()
                    .map(|about| SameMeaningRequest {
                        about,
                        from,
                        reason: reason.clone(),
                        by: by.clone(),
                    })
                    .collect(),
            ));
        }
        Verb::Moved {
            prefix,
            from,
            to,
            reason,
            actor,
            ran_by,
        } => {
            let reason = NonBlank::new(&reason).map_err(|e| format!("--reason: {e}"))?;
            let by = by_of(actor, ran_by)?;
            if prefix {
                let of = PrefixMove::new(
                    NamePrefix::new(&from).map_err(|e| format!("OLD `{from}`: {e}"))?,
                    NamePrefix::new(&to).map_err(|e| format!("NEW `{to}`: {e}"))?,
                )
                .map_err(|e| e.to_string())?;
                return Ok(JudgeRun::MovedPrefix(PrefixMovedRequest { of, reason, by }));
            }
            return Ok(JudgeRun::Moved(vec![MovedRequest {
                from: ArtifactName::new(&from).map_err(|e| format!("OLD `{from}`: {e}"))?,
                to: ArtifactName::new(&to).map_err(|e| format!("NEW `{to}`: {e}"))?,
                reason,
                by,
            }]));
        }
        Verb::Exempt {
            references,
            artifacts,
            from,
            reason,
            actor,
            ran_by,
        } => {
            let args::BookLink { book, link } = from;
            let reason = NonBlank::new(&reason).map_err(|e| format!("--reason: {e}"))?;
            let by = by_of(actor, ran_by)?;
            // Documents or artifacts, never both: clap refuses the two together.
            let subjects = references
                .into_iter()
                .map(ExemptAsk::Doc)
                .chain(artifacts.into_iter().map(ExemptAsk::Artifact));
            return Ok(JudgeRun::Exempt(
                subjects
                    .map(|subject| ExemptRequest {
                        subject,
                        book: book.clone(),
                        link: link.clone(),
                        reason: reason.clone(),
                        by: by.clone(),
                    })
                    .collect(),
            ));
        }
        Verb::Withdraw {
            records,
            surplus: true,
            reason,
            actor,
            ran_by,
        } => {
            // No record is named with it: clap refuses the two together.
            debug_assert!(records.is_empty());
            return Ok(JudgeRun::WithdrawSurplus(WithdrawSurplusRequest {
                reason: NonBlank::new(&reason).map_err(|e| format!("--reason: {e}"))?,
                by: by_of(actor, ran_by)?,
            }));
        }
        Verb::Withdraw {
            records,
            surplus: false,
            reason,
            actor,
            ran_by,
        } => {
            let records = records
                .iter()
                .map(|r| {
                    r.parse::<EntityId>()
                        .map(JudgementId::new)
                        .map_err(|e| format!("`{r}` is not the id of a record: {e}"))
                })
                .collect::<Result<Vec<_>, _>>()?;
            return Ok(JudgeRun::Withdraw(WithdrawRequest {
                records,
                reason: NonBlank::new(&reason).map_err(|e| format!("--reason: {e}"))?,
                by: by_of(actor, ran_by)?,
            }));
        }
        Verb::Reinterpret {
            references,
            actor,
            ran_by,
            dry_run,
        } => {
            return Ok(JudgeRun::Reinterpret(ReinterpretRequest {
                references,
                by: by_of(actor, ran_by)?,
                mode: if dry_run {
                    ReinterpretMode::DryRun
                } else {
                    ReinterpretMode::Write
                },
            }));
        }
        Verb::Approve {
            references,
            stale,
            pending,
            again,
            reason: text,
            actor,
            ran_by,
            until,
        } => {
            let until = until
                .map(|t| parse_time(&t).map_err(|e| format!("--until `{t}`: {e}")))
                .transpose()?;
            if stale || pending {
                // No reference is every pending document.
                let scope = if references.is_empty() {
                    PendingScope::All
                } else {
                    PendingScope::UpstreamOf(
                        NonEmptyVec::from_vec(references).map_err(|e| e.to_string())?,
                    )
                };
                let choose = match (stale, pending, scope) {
                    (true, false, PendingScope::UpstreamOf(_)) => {
                        return Err(
                            "--stale takes no document; name documents with --pending".to_owned()
                        );
                    }
                    (true, false, PendingScope::All) => Choose::Stale,
                    (false, _, scope) => Choose::Pending(scope),
                    (true, true, scope) => Choose::StaleAndPending(scope),
                };
                // clap keeps --reason beside --stale and --pending, so the `None` arm
                // below is not reached; it is kept so that the request, whose reason
                // is required, is still made from the type alone should the arguments
                // change.
                let flag = if stale { "--stale" } else { "--pending" };
                return Ok(JudgeRun::Chosen(ApproveChosenRequest {
                    choose,
                    reason: reason(&text)?.ok_or_else(|| format!("{flag} needs --reason"))?,
                    by: by_of(actor, ran_by)?,
                    until,
                }));
            }
            (
                Judgement::Approve {
                    until,
                    reason: reason(&text)?,
                    again,
                },
                Common {
                    references,
                    reason: text,
                    actor,
                    ran_by,
                },
            )
        }
        Verb::Deny { common } => (
            Judgement::Deny {
                reason: reason(&common.reason)?,
            },
            common,
        ),
        Verb::Deprecate { common, successor } => (
            Judgement::Deprecate {
                successor,
                reason: reason(&common.reason)?,
            },
            common,
        ),
        Verb::Retire { common } => (
            Judgement::Retire {
                reason: reason(&common.reason)?,
            },
            common,
        ),
        Verb::Revoke { common } => (
            Judgement::Revoke {
                reason: reason(&common.reason)?
                    .ok_or_else(|| "revoke needs --reason".to_owned())?,
            },
            common,
        ),
    };
    let by = by_of(common.actor, common.ran_by)?;
    Ok(JudgeRun::Decide(
        common
            .references
            .into_iter()
            .map(|reference| JudgeRequest {
                judgement: judgement.clone(),
                reference,
                by: by.clone(),
            })
            .collect(),
    ))
}

/// The request of a `new` command, or why the arguments are not one. Every value
/// stays a text here: which becomes a list, a number or a truth value is decided by
/// the book's declaration, in the use case.
fn new_request(
    book: &str,
    title: Option<String>,
    key: Option<String>,
    entries: Vec<String>,
    body: Option<String>,
) -> Result<NewDocRequest, String> {
    let book = BookName::new(book).map_err(|e| format!("book `{book}`: {e}"))?;
    // The title is an entry like any other: the book's declaration says whether it
    // is there and whether it must be.
    let mut pairs: Vec<(String, EntryInput)> = title
        .into_iter()
        .map(|title| ("title".to_owned(), EntryInput::Text(title)))
        .collect();
    // `name+=text` is one item of a list, exactly as written; `name=text` an entry.
    let mut items = Vec::new();
    for entry in entries {
        let (name, value) = entry
            .split_once('=')
            .ok_or_else(|| format!("`{entry}` is not `<entry>=<value>` or `<entry>+=<item>`"))?;
        match name.strip_suffix('+') {
            Some("") => return Err(format!("`{entry}` names no entry before `+=`")),
            Some(name) => items.push((name.to_owned(), value.to_owned())),
            None => pairs.push((name.to_owned(), EntryInput::Text(value.to_owned()))),
        }
    }
    Ok(NewDocRequest {
        row: 1,
        book,
        key,
        name: None,
        entries: pairs,
        items,
        body: body.unwrap_or_default(),
    })
}

/// A `--book` argument as a book name, or why it is none: the one wording of the
/// mistake for every command that takes one.
fn book_arg(given: &str) -> Result<BookName, String> {
    BookName::new(given).map_err(|e| format!("--book `{given}`: {e}"))
}

/// The filter of an `unlinked` command, or why the arguments are not one (clap keeps
/// the two flags from being given together).
fn unlinked_filter(
    book: Option<&str>,
    no_incoming: bool,
    no_outgoing: bool,
) -> Result<UnlinkedFilter, String> {
    let book = book.map(book_arg).transpose()?;
    let ask = match (no_incoming, no_outgoing) {
        (true, _) => UnlinkedAsk::NoIncoming,
        (false, true) => UnlinkedAsk::NoOutgoing,
        (false, false) => UnlinkedAsk::Both,
    };
    Ok(UnlinkedFilter { book, ask })
}

/// What a `status` command asks, or why its arguments are not a request: the books
/// as names, the standings by the words [`output::standing`] prints, the counts of
/// readers by the words [`output::readers`] prints, and each
/// `--where` split at its first `=` into a field and a value, and each `--without`
/// and `--with` a field. Whether the filter fits the declaration is the model's to say
/// ([`StatusFilter::new`](whyshelf_core::domain::shelf::filter::StatusFilter::new));
/// here only the shape of each argument is read.
fn status_ask(
    books: &[String],
    standings: &[String],
    readers: &[String],
    wheres: &[String],
    withouts: &[String],
    withs: &[String],
) -> Result<StatusFilterAsk, String> {
    let books = books
        .iter()
        .map(|b| book_arg(b))
        .collect::<Result<_, _>>()?;
    let standings = standings
        .iter()
        .map(|word| {
            read_word(word, StandingKind::ALL, output::standing)
                .map_err(|known| format!("--standing `{word}`: not a standing, one of {known}"))
        })
        .collect::<Result<_, _>>()?;
    let readers = readers
        .iter()
        .map(|word| {
            read_word(word, ReaderCount::ALL, output::readers).map_err(|known| {
                format!("--readers `{word}`: not a count of readers, one of {known}")
            })
        })
        .collect::<Result<_, _>>()?;
    let mut fields = wheres
        .iter()
        .map(|given| {
            let (field, value) = given
                .split_once('=')
                .ok_or_else(|| format!("--where `{given}`: expected `<field>=<value>`"))?;
            let field = EntryName::new(field)
                .map_err(|e| format!("--where `{given}`: the field `{field}`: {e}"))?;
            Ok(FieldAsk {
                field,
                value: FieldWant::Value(value.to_owned()),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    for given in withouts {
        let field =
            EntryName::new(given).map_err(|e| format!("--without `{given}`: not a field: {e}"))?;
        fields.push(FieldAsk {
            field,
            value: FieldWant::NoValue,
        });
    }
    for given in withs {
        let field =
            EntryName::new(given).map_err(|e| format!("--with `{given}`: not a field: {e}"))?;
        fields.push(FieldAsk {
            field,
            value: FieldWant::AnyValue,
        });
    }
    Ok(StatusFilterAsk {
        books,
        standings,
        readers,
        fields,
    })
}

/// The one of `all` whose word (`word_of`, the word an answer prints) is `word`, or
/// the words there are, joined, to tell what can be asked: how `status` reads a
/// `--standing` and a `--readers` back.
fn read_word<T: Copy, const N: usize>(
    word: &str,
    all: [T; N],
    word_of: fn(T) -> &'static str,
) -> Result<T, String> {
    all.into_iter()
        .find(|item| word_of(*item) == word)
        .ok_or_else(|| all.map(word_of).join(", "))
}

/// What an `fmt` command is asked to drop, or why its arguments are not a request: each
/// `--drop` a name that says something. Whether the names fit the declaration is the
/// model's to say
/// ([`DropNames::new`](whyshelf_core::domain::shelf::build::DropNames::new)); here only
/// the shape of each argument is read.
fn drop_ask(drops: &[String]) -> Result<DropAsk, String> {
    let names = drops
        .iter()
        .map(|given| {
            NonBlank::new(given.as_str()).map_err(|_| {
                format!("--drop `{given}`: expected the name of an entry, not an empty one")
            })
        })
        .collect::<Result<_, _>>()?;
    Ok(DropAsk { names })
}

/// The exit of `unlinked` once its answer is printed: 1 for a declaration that
/// cannot be used, as `check` gives for one; otherwise 0, whatever it lists.
fn unlinked_exit(report: &UnlinkedReport) -> Exit {
    match report {
        UnlinkedReport::SchemaInvalid { .. } => Exit::Stopped,
        UnlinkedReport::Answered { .. } => Exit::Ok,
    }
}

/// The `--root` a run had, as the commands of a `next` carry it: none when none was
/// typed, the text as typed, or, for one that is no UTF-8 text, a root no command can
/// be written with. The one place this is decided, for `init` and `stale`.
fn next_root(typed: Option<&Path>) -> output::NextRoot<'_> {
    match typed {
        None => output::NextRoot::Current,
        Some(root) => root
            .to_str()
            .map_or(output::NextRoot::NotText, output::NextRoot::Given),
    }
}

/// Say on stderr that no `next` command is given, when `root` is one none can be
/// written with ([`next_root`]); nothing otherwise. `typed` is the root as typed.
fn warn_no_next(root: output::NextRoot<'_>, typed: Option<&Path>) {
    if let (output::NextRoot::NotText, Some(typed)) = (root, typed) {
        eprintln!(
            "warning: no next command is given: the root {} is no UTF-8 text, so a command cannot be written with it",
            typed.display()
        );
    }
}

/// Say on stderr that the commands of the guide carry no `--root`, when `root` is one
/// none can be written with ([`next_root`]); nothing otherwise. The guide is the same
/// for every project, so it still gives its commands, as [`warn_no_next`] says for
/// the commands an answer about the project leaves out. `typed` is the root as typed.
fn warn_guide_without_root(root: output::NextRoot<'_>, typed: Option<&Path>) {
    if let (output::NextRoot::NotText, Some(typed)) = (root, typed) {
        eprintln!(
            "warning: the commands of the guide carry no --root: the root {} is no UTF-8 text, so a command cannot be written with it",
            typed.display()
        );
    }
}

/// The exit of `stale` once its answer is printed: with `--exit-code`, 1 when the
/// report's gate does not pass ([`StaleReport::gate`]); otherwise 0.
fn stale_exit(report: &StaleReport, exit_code: bool) -> Exit {
    if exit_code && !report.gate().passes() {
        Exit::Stopped
    } else {
        Exit::Ok
    }
}

/// The exit of `impact` once its answer is printed: with `--exit-code`, 1 when the
/// gate on the documents named does not pass ([`Within::passes`]); otherwise 0.
///
/// [`Within::passes`]: whyshelf_core::domain::shelf::within::Within::passes
fn impact_exit(report: &ImpactReport, exit_code: bool) -> Exit {
    if exit_code && report.within.as_ref().is_some_and(|gate| !gate.passes()) {
        Exit::Stopped
    } else {
        Exit::Ok
    }
}

/// The exit of `contrast` once its answer is printed: with `--exit-code`, 1 when the
/// gate of contrast does not pass ([`ContrastGate`], the library's one entry: the
/// ledger before kept whole after, and who committed what the change wrote); otherwise
/// 0.
///
/// [`ContrastGate`]: whyshelf_core::domain::shelf::contrast::ContrastGate
fn contrast_exit(report: &ContrastReport, exit_code: bool) -> Exit {
    if exit_code && !report.gate.passes() {
        Exit::Stopped
    } else {
        Exit::Ok
    }
}

/// The exit of `map` once its answer is printed: 1 for a declaration that cannot be
/// used, as `check` gives for one; otherwise 0.
fn map_exit(report: &MapReport) -> Exit {
    match report {
        MapReport::SchemaInvalid(_) => Exit::Stopped,
        MapReport::Mapped(_) => Exit::Ok,
    }
}

/// The exit of `cover` once its answer is printed: 1 for a declaration that cannot be
/// used, as `check` gives for one; otherwise 0, whatever the answer lists (the gate on
/// it is `check`'s).
fn cover_exit(report: &CoverReport) -> Exit {
    match report {
        CoverReport::SchemaInvalid(_) => Exit::Stopped,
        CoverReport::Covered { .. } => Exit::Ok,
    }
}

/// Print an answer as one JSON document on stdout.
fn print<T: serde::Serialize>(value: &T) -> Exit {
    let mut out = std::io::stdout().lock();
    let written = serde_json::to_value(value)
        .map(output::versioned)
        .and_then(|answer| serde_json::to_writer_pretty(&mut out, &answer))
        .map_err(std::io::Error::from)
        .and_then(|()| writeln!(out));
    match written {
        Ok(()) => Exit::Ok,
        Err(error) => {
            eprintln!("error: cannot write the answer: {error}");
            Exit::Failed
        }
    }
}

/// The end of a command when what it runs on cannot be had: adapters of the spaces
/// that cannot be dispatched to (one that names no space, two of one space, two
/// built-in presets of one name, or a built-in preset for another space than its
/// adapter's own), a template `init` ships that is no request, or the file `new --from` is to
/// read and cannot (not there, not readable, not UTF-8). A failed run, told as every
/// failed run is.
fn failed_run(error: &dyn std::error::Error) -> ExitCode {
    let chain = output::messages_of(error);
    eprintln!("error: {}", chain.join(": "));
    print(&output::failure(chain));
    ExitCode::from(Exit::Failed as u8)
}

/// The way the flags name to read the two ends of a change, or the end of a request
/// that names none.
fn change_ask(way: args::ChangeWay) -> Result<ChangeAsk, ExitCode> {
    match way.flags.0.ask() {
        Some(ask) => Ok(ask),
        // The flags' group asks for one of them; clap refuses neither first.
        None => {
            let message = "name the change: --since or --before".to_owned();
            eprintln!("error: {message}");
            print(&output::usage(message));
            Err(ExitCode::from(Exit::Request as u8))
        }
    }
}

/// `gate` on `project`: with a base the flags name, its two ends opened as they ask
/// ([`open_change`]) and the gate on the change; without one, the gate on the work
/// tree. The documents named are read from `within` first (a value that holds no
/// reference, or a word that is none, is refused before any end is opened, as a
/// request error). Once the answer is printed, with the warnings of each part that
/// answered on stderr, the exit is [`gate_exit`]'s.
async fn gate(
    project: Project,
    typed_root: Option<PathBuf>,
    flags: args::ChangeFlags,
    within: Vec<String>,
) -> ExitCode {
    let root = next_root(typed_root.as_deref());
    let flag = match Named::of_flag(&within) {
        Ok(flag) => flag,
        Err(fault) => {
            let message = fault.to_string();
            eprintln!("error: {message}");
            print(&output::usage(message));
            return ExitCode::from(Exit::Request as u8);
        }
    };
    let app = ShelfApp::new(project);
    let report = match flags.ask() {
        Some(ask) => {
            let change = match open_change(typed_root.clone(), ask.clone()).await {
                Ok(change) => change,
                Err(refused) => return refused,
            };
            app.gate_change(&ShelfApp::new(change), ask, flag).await
        }
        // clap refuses `--within` with no base, so there is no flag here.
        None => app.gate_tree(flag).await,
    };
    let answer = output::gate(&report, root);
    let exit = print(&answer);
    warn_no_next(root, typed_root.as_deref());
    for warning in output::gate::gate_warnings(&report, &answer) {
        eprintln!("{warning}");
    }
    let exit = match exit {
        Exit::Ok => gate_exit(report.exit()),
        failed => failed,
    };
    ExitCode::from(exit as u8)
}

/// The exit of `gate` once its answer is printed: 0 when it passes, 1 when a part does
/// not pass, and the exit of the class of error ([`exit_of`]) when a part could not
/// answer.
fn gate_exit(exit: GateExit) -> Exit {
    match exit {
        GateExit::Passes => Exit::Ok,
        GateExit::Fails => Exit::Stopped,
        GateExit::Run(class) => exit_of(class),
    }
}

/// The project at `root` with its two ends opened as `ask` asks: an end that cannot be
/// opened so is an error of the request (exit 2), and adapters of the spaces that
/// cannot be dispatched to and a Git that could not be asked a failed run (exit 3).
async fn open_change(root: Option<PathBuf>, ask: ChangeAsk) -> Result<Project, ExitCode> {
    match Project::for_change(
        root.unwrap_or_else(|| PathBuf::from(".")),
        ask,
        std::env::var(ACTOR_VAR).ok(),
        std::env::var(RAN_BY_VAR).ok(),
        std::env::var_os(CARGO_TARGET_DIR_VAR).map(PathBuf::from),
    )
    .await
    {
        Ok(project) => Ok(project),
        Err(OpenError::Dispatch(error)) => Err(failed_run(&error)),
        // Git that could not be found, started or asked (it failed or ran past its
        // time) is no error of the request: the run failed.
        Err(error @ (OpenError::NoGit | OpenError::Unreadable { .. })) => Err(failed_run(&error)),
        Err(OpenError::Git(error)) => Err(failed_run(&error)),
        Err(error) => {
            let message = error.to_string();
            eprintln!("error: {message}");
            print(&output::usage(message));
            Err(ExitCode::from(Exit::Request as u8))
        }
    }
}

/// `contrast` on the project at `root`, its two sides opened as `ask` asks
/// ([`open_change`]): every document listed with `all`, else those that differ. An
/// error met while reading is a port's. Once the answer is printed, the exit is
/// [`contrast_exit`]'s.
async fn contrast(root: Option<PathBuf>, ask: ChangeAsk, all: bool, exit_code: bool) -> ExitCode {
    let project = match open_change(root, ask).await {
        Ok(project) => project,
        Err(refused) => return refused,
    };
    let exit = match ShelfApp::new(project).contrast().await {
        Ok(answer) => {
            let exit = print(&output::contrast(&answer, all));
            for warning in output::store_warnings(&answer.notice) {
                eprintln!("{warning}");
            }
            match exit {
                Exit::Ok => contrast_exit(&answer, exit_code),
                failed => failed,
            }
        }
        Err(error) => report(&error),
    };
    ExitCode::from(exit as u8)
}

/// `impact` on the project at `root`, its two ends opened as `ask` asks
/// ([`open_change`]), with the gate on the documents `within` names when it names
/// any; an error met while reading is a port's. Once the answer is printed, the exit
/// is [`impact_exit`]'s.
async fn impact(
    root: Option<PathBuf>,
    ask: ChangeAsk,
    within: Vec<Reference>,
    exit_code: bool,
) -> ExitCode {
    let project = match open_change(root, ask).await {
        Ok(project) => project,
        Err(refused) => return refused,
    };
    let app = ShelfApp::new(project);
    // No reference is no gate: `impact` alone.
    let answered = match NonEmptyVec::from_vec(within) {
        Ok(references) => app.impact_within(&references).await,
        Err(_) => app.impact().await,
    };
    let exit = match answered {
        Ok(answer) => {
            let exit = print(&output::impact(&answer));
            for warning in output::store_warnings(&answer.notice) {
                eprintln!("{warning}");
            }
            match exit {
                Exit::Ok => impact_exit(&answer, exit_code),
                failed => failed,
            }
        }
        Err(error) => report(&error),
    };
    ExitCode::from(exit as u8)
}

/// Print an error as JSON on stdout and its chain on stderr, and give its exit.
fn report(error: &ShelfError) -> Exit {
    let chain = output::messages_of(error);
    eprintln!("error: {}", chain.join(": "));
    print(&output::error(error, chain));
    exit_of(error.class())
}

/// The exit status of each class of error: the one place it is given.
fn exit_of(class: ErrorClass) -> Exit {
    match class {
        ErrorClass::Request => Exit::Request,
        ErrorClass::Refused => Exit::Stopped,
        ErrorClass::Failed => Exit::Failed,
    }
}
