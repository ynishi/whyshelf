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
//! The exit status of a command that answers in JSON is made in two places:
//! [`exit_of`] for the class of an error, and [`respond`] for an answer (what it says
//! of whether it passes, and whether it could be written); `--help` and `--version`,
//! which answer in text, end as [`refuse_arguments`] says. The manual states the statuses once, in the table
//! of its section "Output and exit status", which a test writes from these.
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

mod answers;
pub mod args;
pub mod new_lines;
pub mod output;
mod own_error;
mod respond;
pub mod textdiff;

#[cfg(test)]
mod ask_tests;
#[cfg(test)]
mod declared_tests;
#[cfg(test)]
pub(crate) mod exit_list;
#[cfg(test)]
mod exit_tests;
#[cfg(test)]
mod help_tests;
#[cfg(test)]
mod new_tests;
#[cfg(test)]
pub(crate) mod own_error_list;
#[cfg(test)]
mod own_error_tests;
#[cfg(test)]
mod related_ask_tests;
#[cfg(test)]
mod same_meaning_tests;
#[cfg(test)]
mod stale_tests;
#[cfg(test)]
mod status_ask_tests;
#[cfg(test)]
mod verdict_tests;

use std::path::PathBuf;
use std::process::ExitCode;

use whyshelf_core::app::shelf::{
    AmendRequest, AttributionAsk, CoverLinkAsk, CoverReport, DispatchError, ErrorClass,
    JudgeRequest, Judgement, MovedRequest, PrefixMovedRequest, ReinterpretMode, ReinterpretRequest,
    RekeyRequest, RelatedRequest, SameMeaningRun, ShelfApp, ShelfError, UnlinkedAsk,
    UnlinkedFilter, UnlinkedReport, WithdrawRequest,
};
use whyshelf_core::domain::location::PathGlob;
use whyshelf_core::domain::nonempty::{NonBlank, NonEmptyVec};
use whyshelf_core::domain::shelf::artifact::{ArtifactName, NamePrefix, PrefixMove};
use whyshelf_core::domain::shelf::build::DropAsk;
use whyshelf_core::domain::shelf::filter::{FieldAsk, FieldWant, StatusFilterAsk};
use whyshelf_core::domain::shelf::freshness::StandingKind;
use whyshelf_core::domain::shelf::ledger::ReaderCount;
use whyshelf_core::domain::shelf::place::Place;
use whyshelf_core::domain::shelf::schema::{BookName, EntryName};
use whyshelf_core::domain::shelf::units::UnitsOf;
use whyshelf_core::domain::shelf::vocabulary_use::VocabularyAsk;
use whyshelf_infra::shelf::OpenError;
use whyshelf_infra::shelf::Project;
use whyshelf_infra::shelf::init;
use whyshelf_infra::shelf::state::ChangeAsk;
use whyshelf_infra::shelf::system::DeclaredNames;

pub use args::BooksCommand;
use args::{
    AfterChangeCommand, ApproveAsk, GateAsk, ImpactAsk, JudgeCommand, NewAsk, ReadCommand,
    RelatedAsk, RepairCommand, StartCommand, TimeArg, Verb, after_change, judge, read, repair,
    split_name_value, start, verb,
};
use own_error::{MovedSide, OwnError, Unparsed};

use crate::args::RootAsk;
use crate::args::decided::Decided;

/// The environment variable that names cargo's build directory, where the docs of
/// the space `rust-item` are looked for first.
const CARGO_TARGET_DIR_VAR: &str = "CARGO_TARGET_DIR";

/// What a run reads from its environment: the names declared to the actor port
/// ([`DeclaredNames`]) and cargo's build directory ([`CARGO_TARGET_DIR_VAR`]). Read
/// once, at the start of [`run`], and given to every project the run opens.
struct Environment {
    actor: Option<String>,
    ran_by: Option<String>,
    cargo_target_dir: Option<PathBuf>,
}

impl Environment {
    /// Read; each variable of the actor port set to bytes that are no UTF-8 text is
    /// told on stderr, one warning each, and counts as not set.
    fn read() -> Self {
        let (actor, ran_by, not_text) = DeclaredNames::from_environment().into_parts();
        for var in not_text {
            eprintln!(
                "warning: {var} is no UTF-8 text, so it counts as not set when a command asks for the name it gives"
            );
        }
        Self {
            actor,
            ran_by,
            cargo_target_dir: std::env::var_os(CARGO_TARGET_DIR_VAR).map(PathBuf::from),
        }
    }

    /// The project at the root `root` asks, read as it is ([`Project::new`]).
    fn project(&self, root: &RootAsk) -> Result<Project, DispatchError> {
        Project::new(
            root.path(),
            self.actor.clone(),
            self.ran_by.clone(),
            self.cargo_target_dir.clone(),
        )
    }

    /// The project at the root `root` asks, with the two ends of a change opened as
    /// `ask` asks ([`Project::for_change`]).
    async fn change(&self, root: &RootAsk, ask: ChangeAsk) -> Result<Project, OpenError> {
        Project::for_change(
            root.path(),
            ask,
            self.actor.clone(),
            self.ran_by.clone(),
            self.cargo_target_dir.clone(),
        )
        .await
    }
}

/// The exit status of a command.
#[derive(Debug, Clone, Copy)]
enum Exit {
    Ok = 0,
    Stopped = 1,
    Request = 2,
    Failed = 3,
}

impl From<Exit> for ExitCode {
    fn from(exit: Exit) -> Self {
        Self::from(exit as u8)
    }
}

/// The answer to arguments that are no command: `--help` and `--version` as the
/// text they are, with exit 0 ([`Unparsed::of`] tells them apart); any other as the
/// refusal [`OwnError::Arguments`].
pub fn refuse_arguments(error: clap::Error) -> ExitCode {
    match Unparsed::of(error) {
        Ok(refused) => refuse(OwnError::Arguments(refused)).into(),
        Err(asked) => {
            // clap writes help to stdout; a failure to write it is no answer to give.
            let _ = asked.print();
            Exit::Ok.into()
        }
    }
}

/// Run a command on the project at `root`.
///
/// `root` is what `--root` asked (the current directory when none was given): the
/// `next` commands of `init` and of `stale` carry it as it was typed.
pub async fn run(root: RootAsk, command: BooksCommand) -> ExitCode {
    let environment = Environment::read();
    let project = match environment.project(&root) {
        Ok(project) => project,
        Err(error) => return refuse(OwnError::Dispatch(error)).into(),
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
                Err(error) => return refuse(OwnError::Template(error)).into(),
            };
            let book = template.first_book();
            let next = next_root(&root);
            ShelfApp::new(project).init(request).await.map(|done| {
                let exit = respond::own::<start::Init>(&output::initialized(&done, book, next));
                for warning in output::init_warnings(&done) {
                    eprintln!("{warning}");
                }
                warn_no_next(next, &root);
                exit
            })
        }
        BooksCommand::Start(StartCommand::Schema {
            front_matter: false,
        }) => match output::schemas() {
            Ok(schemas) => Ok(respond::own::<start::Schema>(&schemas)),
            Err(error) => return refuse(OwnError::Unlisted(error)).into(),
        },
        BooksCommand::Start(StartCommand::Schema { front_matter: true }) => {
            match ShelfApp::new(project).front_matter_shapes().await {
                Ok(shapes) => match output::schemas_with_front_matter(&shapes) {
                    Ok(schemas) => Ok(respond::own::<start::Schema>(&schemas)),
                    Err(error) => return refuse(OwnError::Unlisted(error)).into(),
                },
                Err(error) => Err(error),
            }
        }
        BooksCommand::Read(ReadCommand::Guide { topic }) => {
            let next = next_root(&root);
            return match output::guide(topic.unwrap_or_default(), next) {
                Ok(answer) => {
                    let exit = respond::own::<read::Guide>(&answer);
                    warn_guide_without_root(next, &root);
                    ExitCode::from(exit as u8)
                }
                Err(error) => refuse(OwnError::Guide(error)).into(),
            };
        }
        BooksCommand::Start(StartCommand::Check) => {
            let next = next_root(&root);
            ShelfApp::new(project).books_check().await.map(|check| {
                let exit = respond::gated::<start::Check>(&output::books_check(&check, next));
                warn_no_next(next, &root);
                for warning in output::check_warnings(&check) {
                    eprintln!("{warning}");
                }
                for note in output::check_notes(&check) {
                    eprintln!("{note}");
                }
                exit
            })
        }
        BooksCommand::Start(StartCommand::Map) => ShelfApp::new(project)
            .map()
            .await
            .map(|r| respond::gated::<start::Map>(&output::map(&r))),
        BooksCommand::Read(ReadCommand::Cover { link }) => {
            let ask = link.map(|args::BookLink { book, link }| CoverLinkAsk { book, link });
            ShelfApp::new(project).cover(ask).await.map(|r| {
                let exit = respond::gated::<read::Cover>(&output::cover(&r));
                // A declaration that cannot be used reads nothing, so tells nothing.
                if let CoverReport::Covered { notice, .. } = &r {
                    for warning in output::store_warnings(notice) {
                        eprintln!("{warning}");
                    }
                }
                exit
            })
        }
        BooksCommand::Read(ReadCommand::Status {
            books,
            standings,
            readers,
            wheres,
            withouts,
            withs,
            places,
        }) => match status_ask(
            &books, &standings, &readers, &wheres, &withouts, &withs, &places,
        ) {
            Ok(ask) => ShelfApp::new(project).status_filtered(&ask).await.map(|r| {
                let exit = respond::own::<read::Status>(&output::status(&r));
                for warning in output::store_warnings(&r.notice) {
                    eprintln!("{warning}");
                }
                exit
            }),
            Err(error) => return refuse(error).into(),
        },
        BooksCommand::Read(ReadCommand::Get {
            reference,
            approved: false,
        }) => ShelfApp::new(project).get(&reference).await.map(|r| {
            let exit = respond::own::<read::Get>(&output::get(&r));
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
                let exit = respond::flagged::<read::Get>(&output::approved(&r));
                for warning in output::store_warnings(&r.notice) {
                    eprintln!("{warning}");
                }
                exit
            }),
        BooksCommand::Read(ReadCommand::Trace { reference }) => {
            ShelfApp::new(project).trace(&reference).await.map(|r| {
                let exit = respond::own::<read::Trace>(&output::trace(&r));
                for warning in output::store_warnings(&r.notice) {
                    eprintln!("{warning}");
                }
                exit
            })
        }
        // clap requires one reference or more; a list with none is the domain's refusal.
        BooksCommand::Read(ReadCommand::Reach { references }) => {
            match NonEmptyVec::from_vec(references) {
                Ok(references) => ShelfApp::new(project).reach(&references).await.map(|r| {
                    let exit = respond::own::<read::Reach>(&output::reach(&r));
                    for warning in output::reach_warnings(&r) {
                        eprintln!("{warning}");
                    }
                    exit
                }),
                Err(error) => return refuse(OwnError::NoReference(error)).into(),
            }
        }
        BooksCommand::Read(ReadCommand::Amendments { records }) => {
            ShelfApp::new(project).amendments(records).await.map(|r| {
                let next = next_root(&root);
                let exit = respond::own::<read::Amendments>(&output::amendments(&r, next));
                for warning in output::amendments_warnings(&r) {
                    eprintln!("{warning}");
                }
                warn_no_next(next, &root);
                exit
            })
        }
        // The commands that read two ends of a change open them as asked, in place of
        // the project as it is.
        BooksCommand::AfterChange(AfterChangeCommand::Impact(Decided(ask))) => {
            return impact(&environment, &root, ask).await;
        }
        BooksCommand::AfterChange(AfterChangeCommand::Contrast {
            way: Decided(ask),
            all,
            exit_code,
        }) => {
            return contrast(&environment, &root, ask, all, exit_code).await;
        }
        BooksCommand::AfterChange(AfterChangeCommand::Gate(Decided(ask))) => {
            return gate(&environment, project, &root, ask).await;
        }
        BooksCommand::Read(ReadCommand::Unlinked {
            book,
            no_incoming,
            no_outgoing,
        }) => match unlinked_filter(book.as_deref(), no_incoming, no_outgoing) {
            Ok(filter) => ShelfApp::new(project).unlinked(&filter).await.map(|r| {
                let exit = respond::gated::<read::Unlinked>(&output::unlinked(&r));
                // A declaration that cannot be used reads nothing, so tells nothing.
                if let UnlinkedReport::Answered { notice, .. } = &r {
                    for warning in output::store_warnings(notice) {
                        eprintln!("{warning}");
                    }
                }
                exit
            }),
            Err(error) => return refuse(error).into(),
        },
        BooksCommand::AfterChange(AfterChangeCommand::Stale { exit_code }) => {
            ShelfApp::new(project).stale().await.map(|r| {
                let next = next_root(&root);
                let answer = output::stale(&r, next);
                let exit = if exit_code {
                    respond::gated::<after_change::Stale>(&answer)
                } else {
                    respond::own::<after_change::Stale>(&answer)
                };
                warn_no_next(next, &root);
                for warning in output::stale_warnings(&r) {
                    eprintln!("{warning}");
                }
                exit
            })
        }
        BooksCommand::AfterChange(AfterChangeCommand::Units { pending }) => {
            let of = match pending {
                true => UnitsOf::DegradedAndPending,
                false => UnitsOf::Degraded,
            };
            ShelfApp::new(project).units(of).await.map(|r| {
                let exit = respond::own::<after_change::Units>(&output::units(&r));
                for warning in output::units_warnings(&r) {
                    eprintln!("{warning}");
                }
                exit
            })
        }
        BooksCommand::Read(ReadCommand::Stats { since }) => ShelfApp::new(project)
            .stats(since.as_ref().map(TimeArg::at))
            .await
            .map(|r| {
                let stats = output::stats(&r, since.as_ref().map(TimeArg::text));
                let exit = respond::own::<read::Stats>(&stats);
                for warning in output::store_warnings(&r.notice) {
                    eprintln!("{warning}");
                }
                exit
            }),
        BooksCommand::Read(ReadCommand::Doctor { all }) => {
            ShelfApp::new(project).doctor().await.map(|r| {
                let next = next_root(&root);
                let exit = respond::own::<read::Doctor>(&output::doctor(&r, next, all));
                warn_no_next(next, &root);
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
                let exit = respond::own::<read::Vocabulary>(&output::vocabulary(&r));
                for warning in output::store_warnings(&r.notice) {
                    eprintln!("{warning}");
                }
                exit
            }),
        // The file of a draft is read here, as part of the run: a file that cannot be read
        // is the command line's own failure, before the project is read.
        BooksCommand::Read(ReadCommand::Related(Decided(ask))) => {
            // The patterns are read before the file of a draft: a refusal of the
            // arguments comes before a failure of the run.
            let place = match related_place(ask.places()) {
                Ok(place) => place,
                Err(error) => return refuse(error).into(),
            };
            let request = match related_request(&ask).await {
                Ok(request) => request,
                Err(error) => return refuse(error).into(),
            };
            let related = ShelfApp::new(project)
                .related(&request, place.as_ref())
                .await;
            related.map(|r| {
                let next = next_root(&root);
                let exit = respond::own::<read::Related>(&output::related(&r, &ask, next));
                warn_no_next(next, &root);
                for warning in output::store_warnings(&r.notice) {
                    eprintln!("{warning}");
                }
                exit
            })
        }
        BooksCommand::AfterChange(AfterChangeCommand::Moves) => {
            ShelfApp::new(project).moves().await.map(|r| {
                let exit = respond::own::<after_change::Moves>(&output::moves(&r));
                for warning in output::store_warnings(&r.notice) {
                    eprintln!("{warning}");
                }
                exit
            })
        }
        BooksCommand::AfterChange(AfterChangeCommand::Diff { reference }) => {
            ShelfApp::new(project).diff(&reference).await.map(|r| {
                let exit = respond::own::<after_change::Diff>(&output::diff(&r));
                for warning in output::store_warnings(&r.notice) {
                    eprintln!("{warning}");
                }
                exit
            })
        }
        BooksCommand::Repair(RepairCommand::Fmt { check, drops }) => {
            let ask = match drop_ask(&drops) {
                Ok(ask) => ask,
                Err(error) => return refuse(error).into(),
            };
            let mut app = ShelfApp::new(project);
            let report = if check {
                app.fmt_check(&ask).await
            } else {
                app.fmt(&ask).await
            };
            report.map(|r| {
                let answer = output::fmt(&r, check);
                let exit = if check {
                    respond::gated::<repair::Fmt>(&answer)
                } else {
                    respond::own::<repair::Fmt>(&answer)
                };
                for warning in output::fmt_warnings(&r) {
                    eprintln!("{warning}");
                }
                exit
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
            .map(|r| respond::own::<repair::Rekey>(&output::rekey(&r))),
        BooksCommand::Start(StartCommand::New(Decided(NewAsk::Lines { path }))) => {
            match new_lines::requests_from(&path).await {
                Ok(requests) => ShelfApp::new(project)
                    .new_docs(requests)
                    .await
                    .map(|many| respond::flagged::<start::New>(&output::new_many(&many))),
                Err(refused) => return refuse(refused.into()).into(),
            }
        }
        BooksCommand::Start(StartCommand::New(Decided(NewAsk::One(request)))) => {
            ShelfApp::new(project)
                .new_doc(request)
                .await
                .map(|created| respond::own::<start::New>(&output::created(&created)))
        }
        BooksCommand::Judge(JudgeCommand::Judge(verb)) => match judge_run(verb) {
            Ok(JudgeRun::Decide(requests) | JudgeRun::Approve(ApproveAsk::Named(requests))) => {
                ShelfApp::new(project).judge_all(requests).await.map(|r| {
                    let next = next_root(&root);
                    let exit = respond::own::<judge::Judge>(&output::judged(&r, next));
                    for warning in output::judged_warnings(&r) {
                        eprintln!("{warning}");
                    }
                    exit
                })
            }
            Ok(JudgeRun::Approve(ApproveAsk::Chosen(request))) => ShelfApp::new(project)
                .approve_chosen(request)
                .await
                .map(|r| {
                    let next = next_root(&root);
                    let exit =
                        respond::flagged::<verb::Approve>(&output::chosen_approved(&r, next));
                    for warning in output::chosen_approved_warnings(&r) {
                        eprintln!("{warning}");
                    }
                    exit
                }),
            Ok(JudgeRun::Amend(request)) => ShelfApp::new(project).amend(request).await.map(|r| {
                let next = next_root(&root);
                let exit = respond::own::<verb::Amend>(&output::amended(&r, next));
                for warning in output::amended_warnings(&r) {
                    eprintln!("{warning}");
                }
                warn_no_next(next, &root);
                exit
            }),
            Ok(JudgeRun::Same(run)) => ShelfApp::new(project)
                .same_meaning(run)
                .await
                .map(|r| respond::own::<verb::Same>(&output::same_meaning(&r))),
            Ok(JudgeRun::Moved(requests)) => ShelfApp::new(project)
                .moved(requests)
                .await
                .map(|r| respond::own::<verb::Moved>(&output::moved(&r))),
            Ok(JudgeRun::MovedPrefix(request)) => ShelfApp::new(project)
                .moved_prefix(request)
                .await
                .map(|r| respond::flagged::<verb::Moved>(&output::moved_prefix(&r))),
            Ok(JudgeRun::Withdraw(request)) => ShelfApp::new(project)
                .withdraw(request)
                .await
                .map(|r| respond::own::<verb::Withdraw>(&output::withdrawn(&r))),
            Ok(JudgeRun::Reinterpret(request)) => ShelfApp::new(project)
                .reinterpret(request)
                .await
                .map(|r| respond::own::<verb::Reinterpret>(&output::reinterpreted(&r))),
            Err(error) => return refuse(error).into(),
        },
    };
    let exit = match result {
        Ok(exit) => exit,
        Err(error) => report(&error, next_root(&root)),
    };
    ExitCode::from(exit as u8)
}

/// What a `judge` command asks for: decisions, declarations that an edit keeps the
/// meaning, that an artifact moved, that pins hold under a later interpretation or that
/// a change of approved documents is meant, or a withdrawal. Each is a use case, with
/// requests of its own. The kinds of an approval are held once, by [`ApproveAsk`],
/// which this nests.
enum JudgeRun {
    Decide(NonEmptyVec<JudgeRequest>),
    Approve(ApproveAsk),
    Amend(AmendRequest),
    Same(SameMeaningRun),
    Moved(NonEmptyVec<MovedRequest>),
    MovedPrefix(PrefixMovedRequest),
    Withdraw(WithdrawRequest),
    Reinterpret(ReinterpretRequest),
}

/// The requests of a `judge` command, or the refusal ([`OwnError`]) of the first
/// argument that is not one: the decided value of `approve`, `withdraw` and `same` as it
/// is, and for every other verb one request per document named, or the move. The reason
/// and who acts are read as the arguments are.
fn judge_run(verb: Verb) -> Result<JudgeRun, OwnError> {
    let (judgement, documents, by) = match verb {
        Verb::Approve(Decided(ask)) => return Ok(JudgeRun::Approve(ask)),
        Verb::Withdraw(Decided(ask)) => return Ok(JudgeRun::Withdraw(ask)),
        Verb::Same(Decided(run)) => return Ok(JudgeRun::Same(run)),
        Verb::Amend(Decided(request)) => return Ok(JudgeRun::Amend(request)),
        Verb::Moved {
            prefix,
            from,
            to,
            reason,
            by,
        } => {
            let by = AttributionAsk::from(by);
            if prefix {
                let of = PrefixMove::new(
                    NamePrefix::new(&from).map_err(|problem| OwnError::MovedPrefix {
                        side: MovedSide::Old,
                        given: from.clone(),
                        problem,
                    })?,
                    NamePrefix::new(&to).map_err(|problem| OwnError::MovedPrefix {
                        side: MovedSide::New,
                        given: to.clone(),
                        problem,
                    })?,
                )
                .map_err(OwnError::PrefixMove)?;
                return Ok(JudgeRun::MovedPrefix(PrefixMovedRequest { of, reason, by }));
            }
            return Ok(JudgeRun::Moved(NonEmptyVec::new(
                MovedRequest {
                    from: ArtifactName::new(&from).map_err(|problem| OwnError::MovedName {
                        side: MovedSide::Old,
                        given: from.clone(),
                        problem,
                    })?,
                    to: ArtifactName::new(&to).map_err(|problem| OwnError::MovedName {
                        side: MovedSide::New,
                        given: to.clone(),
                        problem,
                    })?,
                    reason,
                    by,
                },
                Vec::new(),
            )));
        }
        Verb::Reinterpret {
            references,
            by,
            dry_run,
        } => {
            return Ok(JudgeRun::Reinterpret(ReinterpretRequest {
                references,
                by: AttributionAsk::from(by),
                mode: if dry_run {
                    ReinterpretMode::DryRun
                } else {
                    ReinterpretMode::Write
                },
            }));
        }
        Verb::Deny {
            documents: Decided(documents),
            reason,
            by,
        } => (Judgement::Deny { reason }, documents, by),
        Verb::Deprecate {
            documents: Decided(documents),
            successor,
            reason,
            by,
            amendment,
        } => (
            Judgement::Deprecate {
                successor,
                reason,
                amendment,
            },
            documents,
            by,
        ),
        Verb::Retire {
            documents: Decided(documents),
            reason,
            by,
            amendment,
        } => (Judgement::Retire { reason, amendment }, documents, by),
        Verb::Revoke {
            documents: Decided(documents),
            reason,
            by,
        } => (Judgement::Revoke { reason }, documents, by),
    };
    let by = AttributionAsk::from(by);
    Ok(JudgeRun::Decide(documents.map(|reference| JudgeRequest {
        judgement: judgement.clone(),
        reference: reference.clone(),
        by: by.clone(),
    })))
}

/// A `--book` argument as a book name, or the refusal [`OwnError::Book`]: the one
/// refusal of the mistake for every command that takes one.
fn book_arg(given: &str) -> Result<BookName, OwnError> {
    BookName::new(given).map_err(|problem| OwnError::Book {
        given: given.to_owned(),
        problem,
    })
}

/// A `--place` argument as a pattern of paths, or the refusal [`OwnError::Place`]: the
/// one refusal of the mistake for the two commands that take one.
fn place_arg(given: &str) -> Result<PathGlob, OwnError> {
    PathGlob::new(given).map_err(|problem| OwnError::Place {
        given: given.to_owned(),
        problem,
    })
}

/// The places `related` is asked for: none when no `--place` is given, else every
/// pattern read ([`place_arg`]) and held as one [`Place`].
fn related_place(given: &[String]) -> Result<Option<Place>, OwnError> {
    let patterns = given
        .iter()
        .map(|pattern| place_arg(pattern))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(NonEmptyVec::from_vec(patterns).ok().map(Place::new))
}

/// What `related` asks the use case: the document as it is, or the draft with the whole
/// text of its source ([`new_lines::read_text`]: the standard input or a file), or the
/// refusal [`OwnError::DraftUnreadable`] of a text that cannot be read.
async fn related_request(ask: &RelatedAsk) -> Result<RelatedRequest, OwnError> {
    match ask {
        RelatedAsk::Doc { reference, .. } => Ok(RelatedRequest::Doc(reference.clone())),
        RelatedAsk::Draft {
            source,
            tags,
            artifacts,
            ..
        } => {
            let text = new_lines::read_text(source, format!("--draft {source}"))
                .await
                .map_err(OwnError::DraftUnreadable)?;
            Ok(RelatedRequest::Draft {
                text,
                tags: tags.clone(),
                artifacts: artifacts.clone(),
            })
        }
    }
}

/// The filter of an `unlinked` command, or the refusal of its `--book`
/// ([`OwnError::Book`]) (clap keeps the two flags from being given together).
fn unlinked_filter(
    book: Option<&str>,
    no_incoming: bool,
    no_outgoing: bool,
) -> Result<UnlinkedFilter, OwnError> {
    let book = book.map(book_arg).transpose()?;
    let ask = match (no_incoming, no_outgoing) {
        (true, _) => UnlinkedAsk::NoIncoming,
        (false, true) => UnlinkedAsk::NoOutgoing,
        (false, false) => UnlinkedAsk::Both,
    };
    Ok(UnlinkedFilter { book, ask })
}

/// What a `status` command asks, or the refusal ([`OwnError`]) of the first argument
/// that is no request: the books as names, the standings by the words
/// [`output::standing`] prints, the counts of readers by the words [`output::readers`]
/// prints, and each `--where` split at its first `=` into a field and a value, and each
/// `--without` and `--with` a field, and each `--place` a pattern of paths
/// ([`place_arg`]). Whether the filter fits the declaration is the model's to say
/// ([`StatusFilter::new`](whyshelf_core::domain::shelf::filter::StatusFilter::new));
/// here only the shape of each argument is read.
fn status_ask(
    books: &[String],
    standings: &[String],
    readers: &[String],
    wheres: &[String],
    withouts: &[String],
    withs: &[String],
    places: &[String],
) -> Result<StatusFilterAsk, OwnError> {
    let books = books
        .iter()
        .map(|b| book_arg(b))
        .collect::<Result<_, _>>()?;
    let standings = standings
        .iter()
        .map(|word| {
            read_word(word, StandingKind::ALL, output::standing).ok_or_else(|| OwnError::Standing {
                given: word.clone(),
            })
        })
        .collect::<Result<_, _>>()?;
    let readers = readers
        .iter()
        .map(|word| {
            read_word(word, ReaderCount::ALL, output::readers).ok_or_else(|| OwnError::Readers {
                given: word.clone(),
            })
        })
        .collect::<Result<_, _>>()?;
    let mut fields = wheres
        .iter()
        .map(|given| {
            let (field, value) = split_name_value(given).ok_or_else(|| OwnError::WhereShape {
                given: given.clone(),
            })?;
            let field = EntryName::new(field).map_err(|problem| OwnError::WhereField {
                field: field.to_owned(),
                value: value.to_owned(),
                problem,
            })?;
            Ok(FieldAsk {
                field,
                value: FieldWant::Value(value.to_owned()),
            })
        })
        .collect::<Result<Vec<_>, OwnError>>()?;
    for given in withouts {
        let field = EntryName::new(given).map_err(|problem| OwnError::Without {
            given: given.clone(),
            problem,
        })?;
        fields.push(FieldAsk {
            field,
            value: FieldWant::NoValue,
        });
    }
    for given in withs {
        let field = EntryName::new(given).map_err(|problem| OwnError::With {
            given: given.clone(),
            problem,
        })?;
        fields.push(FieldAsk {
            field,
            value: FieldWant::AnyValue,
        });
    }
    let places = places
        .iter()
        .map(|given| place_arg(given))
        .collect::<Result<_, _>>()?;
    Ok(StatusFilterAsk {
        books,
        standings,
        readers,
        fields,
        places,
    })
}

/// The one of `all` whose word (`word_of`, the word an answer prints) is `word`, or
/// none: how `status` reads a `--standing` and a `--readers` back. The refusal of a
/// word that is none tells the words there are ([`OwnError::Standing`],
/// [`OwnError::Readers`]).
fn read_word<T: Copy, const N: usize>(
    word: &str,
    all: [T; N],
    word_of: fn(T) -> &'static str,
) -> Option<T> {
    all.into_iter().find(|item| word_of(*item) == word)
}

/// What an `fmt` command is asked to drop, or the refusal of a `--drop` that is no
/// name ([`OwnError::DropName`]): each `--drop` a name that says something. Whether the
/// names fit the declaration is the model's to say
/// ([`DropNames::new`](whyshelf_core::domain::shelf::build::DropNames::new)); here only
/// the shape of each argument is read.
fn drop_ask(drops: &[String]) -> Result<DropAsk, OwnError> {
    let names = drops
        .iter()
        .map(|given| {
            NonBlank::new(given.as_str()).map_err(|_| OwnError::DropName {
                given: given.clone(),
            })
        })
        .collect::<Result<_, _>>()?;
    Ok(DropAsk { names })
}

/// The `--root` a run had, as the commands of a `next` carry it: none when none was
/// given, the text as typed, or, for one that is no UTF-8 text, a root no command can
/// be written with. The one place this is decided, for `init` and `stale`.
fn next_root(root: &RootAsk) -> output::NextRoot<'_> {
    match root {
        RootAsk::CurrentDirectory => output::NextRoot::Current,
        RootAsk::Given(dir) => dir
            .to_str()
            .map_or(output::NextRoot::NotText, output::NextRoot::Given),
    }
}

/// Say on stderr that no `next` command is given, when `next` is a root none can be
/// written with ([`next_root`]); nothing otherwise. `root` is the root asked.
fn warn_no_next(next: output::NextRoot<'_>, root: &RootAsk) {
    if let (output::NextRoot::NotText, RootAsk::Given(typed)) = (next, root) {
        eprintln!(
            "warning: no next command is given: the root {} is no UTF-8 text, so a command cannot be written with it",
            typed.display()
        );
    }
}

/// Say on stderr that the commands of the guide carry no `--root`, when `next` is a
/// root none can be written with ([`next_root`]); nothing otherwise. The guide is the
/// same for every project, so it still gives its commands, as [`warn_no_next`] says for
/// the commands an answer about the project leaves out. `root` is the root asked.
fn warn_guide_without_root(next: output::NextRoot<'_>, root: &RootAsk) {
    if let (output::NextRoot::NotText, RootAsk::Given(typed)) = (next, root) {
        eprintln!(
            "warning: the commands of the guide carry no --root: the root {} is no UTF-8 text, so a command cannot be written with it",
            typed.display()
        );
    }
}

/// Answer one of the command line's own refusals or failures ([`OwnError`]): its text
/// on stderr, then its answer, and the status of its class.
#[must_use]
fn refuse(error: OwnError) -> Exit {
    eprint!("{}", error.told());
    respond::error(&output::own_error(&error))
}

/// `gate` on `project`: with a base, its two ends opened as they ask ([`open_change`])
/// and the gate on the change, with the documents it names as `ask` says; without one,
/// the gate on the work tree. The documents named were read as the arguments were (a
/// value that holds no reference, or a word that is none, is refused then, as a request
/// error, before any end is opened). The answer is printed by [`respond::gated`], which
/// gives the status of what it says, then the warnings of each part that answered on
/// stderr.
async fn gate(
    environment: &Environment,
    project: Project,
    root: &RootAsk,
    ask: GateAsk,
) -> ExitCode {
    let next = next_root(root);
    let app = ShelfApp::new(project);
    let report = match ask {
        GateAsk::Tree => app.gate_tree().await,
        GateAsk::Change { ends, named } => {
            let change = match open_change(environment, root, ends.clone()).await {
                Ok(change) => change,
                Err(refused) => return refused,
            };
            app.gate_change(&ShelfApp::new(change), ends, named).await
        }
    };
    let answer = output::gate(&report, next);
    let exit = respond::gated::<after_change::Gate>(&answer);
    warn_no_next(next, root);
    for warning in output::gate::gate_warnings(&report, &answer) {
        eprintln!("{warning}");
    }
    ExitCode::from(exit as u8)
}

/// The project at `root` with its two ends opened as `ask` asks, with what the run
/// read of its `environment`, or the end of the command when they cannot be: the
/// error met is answered as the [`OwnError`] it is (`ends::split` of `own_error`, the
/// one place its cases are told apart).
async fn open_change(
    environment: &Environment,
    root: &RootAsk,
    ask: ChangeAsk,
) -> Result<Project, ExitCode> {
    match environment.change(root, ask).await {
        Ok(project) => Ok(project),
        Err(error) => Err(refuse(error.into()).into()),
    }
}

/// `contrast` on the project at `root`, its two sides opened as `ask` asks
/// ([`open_change`]): every document listed with `all`, else those that differ. An
/// error met while reading is a port's. With `exit_code`, the answer is printed by
/// [`respond::gated`], which gives the status of what it says.
async fn contrast(
    environment: &Environment,
    root: &RootAsk,
    ask: ChangeAsk,
    all: bool,
    exit_code: bool,
) -> ExitCode {
    let project = match open_change(environment, root, ask).await {
        Ok(project) => project,
        Err(refused) => return refused,
    };
    let exit = match ShelfApp::new(project).contrast().await {
        Ok(answer) => {
            let out = output::contrast(&answer, all);
            let exit = if exit_code {
                respond::gated::<after_change::Contrast>(&out)
            } else {
                respond::own::<after_change::Contrast>(&out)
            };
            for warning in output::store_warnings(&answer.notice) {
                eprintln!("{warning}");
            }
            exit
        }
        Err(error) => report(&error, next_root(root)),
    };
    ExitCode::from(exit as u8)
}

/// `impact` on the project at `root`, its two ends opened as `ask` asks
/// ([`open_change`]): alone, or with the gate on the documents named
/// ([`ImpactAsk::Within`]); an error met while reading is a port's. With `exit_code`,
/// the answer with the gate ([`output::WithinAnswer`], which says whether the gate
/// passes) is printed by [`respond::gated`], which gives the status of what it says.
async fn impact(environment: &Environment, root: &RootAsk, ask: ImpactAsk) -> ExitCode {
    let ends = match &ask {
        ImpactAsk::Alone { ends } | ImpactAsk::Within { ends, .. } => ends.clone(),
    };
    let project = match open_change(environment, root, ends).await {
        Ok(project) => project,
        Err(refused) => return refused,
    };
    let app = ShelfApp::new(project);
    let exit = match ask {
        ImpactAsk::Alone { .. } => match app.impact().await {
            Ok(answer) => {
                let exit = respond::own::<after_change::Impact>(&output::impact(&answer));
                for warning in output::store_warnings(&answer.notice) {
                    eprintln!("{warning}");
                }
                exit
            }
            Err(error) => report(&error, next_root(root)),
        },
        ImpactAsk::Within {
            references,
            exit_code,
            ..
        } => match app.impact_within(&references).await {
            Ok(answer) => {
                let exit = if exit_code {
                    respond::gated::<after_change::Impact>(&output::WithinAnswer::of(&answer))
                } else {
                    respond::own::<after_change::Impact>(&output::impact_within(&answer))
                };
                for warning in output::store_warnings(&answer.impact.notice) {
                    eprintln!("{warning}");
                }
                exit
            }
            Err(error) => report(&error, next_root(root)),
        },
    };
    ExitCode::from(exit as u8)
}

/// Print an error as JSON on stdout and its chain on stderr, and give its exit. The
/// root is the run's `--root`, which only the error of an approval refused for the
/// documents it has not met reads (to write the command that shows them).
fn report(error: &ShelfError, root: output::NextRoot<'_>) -> Exit {
    let chain = output::messages_of(error);
    eprintln!("error: {}", chain.join(": "));
    respond::error(&output::error(error, chain, root))
}

/// The exit status of each class of error: the one place it is given.
fn exit_of(class: ErrorClass) -> Exit {
    match class {
        ErrorClass::Request => Exit::Request,
        ErrorClass::Refused => Exit::Stopped,
        ErrorClass::Failed => Exit::Failed,
    }
}
