//! Tests of the answer of `gate` in words (`gate_text`): the heading by the outcome,
//! each sentence of the table of sentences, the section of each part, the lists cut
//! at twenty, and the names of the project in code spans and cells.

use whyshelf_core::app::shelf::{ShelfError, Side};
use whyshelf_core::domain::shelf::change_gate::{Part, WITHIN_KEY};

use super::check::CheckFaultOut;
use super::contrast::{
    BaseOut, CommittedOut, CommittedVerdictOut, DeclaredOut, GapOut, KeepSaidOut, LedgerOut,
    LinkContrastOut, LinkSideOut, ListingOut, LostRecordOut, MapCommitOut, MapWritesOut,
    NotCommitsOut, OnSidesOut, OnlyGapsOut, PathWritesOut, RecordCommitOut, RecordFileOut,
    RecordPlaceOut, RecordWritesOut, SaidOut, UnaskedOut, UnitOut, UnitVerdictOut, UnreadWhyOut,
};
use super::doc::PresenceOut;
use super::fmt::LeftAloneOut;
use super::gate::{
    AfterOut, AgainOut, BeforeOut, ChangeFaultOut, ChangeOut, DeclaredRefOut, EndOut, GateOut,
    NamedOut, OutcomeOut, PartOut, PartsOut, SkipOut, UntilOut, UnwritableOut,
};
use super::gate_text::{GateTextFacts, cell, code, part_cell, text as text_with};
use super::impact::{ReachBeforeOut, VerdictOut, WithinDocOut, WithinOut};
use super::stale::{OriginOut, StaleEntryOut, StartOut};
use super::step::{EffectOut, StepOut};
use super::words::UntoldOut;
use super::{
    ArtifactNamed, BooksCheckOut, CauseOut, ClassOut, ContrastOut, DocRef, FmtOut, HealthOut,
    ImpactOut, NextRoot, RootOut, RowOut, StaleOut, UnknownOut, error,
};

/// The text of an answer when the core gave the text no line and no detail.
fn text(out: &GateOut) -> String {
    text_with(out, &GateTextFacts::default())
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

fn doc(key: &str) -> DocRef {
    DocRef {
        id: format!("id-{key}"),
        key: Some(key.to_owned()),
    }
}

fn health() -> HealthOut {
    HealthOut {
        clean: true,
        book_dirs: Vec::new(),
        invalid: Vec::new(),
        cycles: Vec::new(),
        ledger_problems: Vec::new(),
        unreadable_records: Vec::new(),
    }
}

fn fault(detail: &str) -> CheckFaultOut {
    CheckFaultOut::LedgerProblem {
        detail: detail.to_owned(),
    }
}

fn check_out(faults: Vec<CheckFaultOut>) -> BooksCheckOut {
    BooksCheckOut {
        clean: faults.is_empty(),
        faults,
        schema_problems: Vec::new(),
        commits_problems: Vec::new(),
        books: Vec::new(),
        health: None,
        ignored: None,
        unresolved: Vec::new(),
        uncovered: Vec::new(),
        absent: Vec::new(),
        unmet: None,
        unknown: Vec::new(),
        moved: Vec::new(),
        awaiting: Vec::new(),
        same_meaning_short: Vec::new(),
        artifact_uncovered: Vec::new(),
        artifact_cover: Vec::new(),
        collisions: Vec::new(),
    }
}

fn fmt_out(not_in_form: &[&str], left_alone: &[&str]) -> FmtOut {
    FmtOut {
        all_in_form: not_in_form.is_empty() && left_alone.is_empty(),
        rewritten: Vec::new(),
        in_form: 0,
        not_in_form: Some(strings(not_in_form)),
        left_alone: left_alone
            .iter()
            .map(|file| LeftAloneOut {
                file: (*file).to_owned(),
                reason: "comment",
                line: Some(1),
                detail: "its front matter holds a comment".to_owned(),
            })
            .collect(),
        dropped: Vec::new(),
    }
}

fn row(key: &str) -> RowOut {
    RowOut {
        doc: doc(key),
        presence: PresenceOut::Gone,
        declared: "approved",
        decision: None,
        expires: None,
        standing: "stale",
        awaiting: None,
        readers: None,
        successors: Vec::new(),
        causes: Vec::new(),
        notices: Vec::new(),
    }
}

/// A stale approval of `key`, its root an edit of the file `file`.
fn stale_entry(key: &str, file: &str) -> StaleEntryOut {
    StaleEntryOut {
        row: row(key),
        roots: vec![RootOut {
            path: vec![doc(key)],
            cause: CauseOut {
                kind: "artifact_changed",
                severity: "stale",
                upstream: None,
                link: Some("data".to_owned()),
                artifact: Some(file.to_owned()),
                space: Some("file".to_owned()),
                read_as: None,
                detail: format!("{file} changed since it was approved"),
            },
        }],
    }
}

fn step(command: &str) -> StepOut {
    StepOut {
        command: command.to_owned(),
        effect: EffectOut {
            scope: "one_doc",
            writes: "nothing",
            expiry: "untouched",
        },
    }
}

/// The origin at the file `file`, degrading `degraded`, settled by `commands`.
fn file_origin(file: &str, degraded: &[&str], commands: &[&str]) -> OriginOut {
    OriginOut {
        start: StartOut::Artifact(ArtifactNamed {
            path: file.to_owned(),
            name: file.to_owned(),
            space: "file".to_owned(),
        }),
        degraded: degraded.iter().map(|key| doc(key)).collect(),
        next: strings(commands),
        steps: commands.iter().map(|command| step(command)).collect(),
        withheld: Vec::new(),
    }
}

fn stale_out(
    stale: Vec<StaleEntryOut>,
    origins: Vec<OriginOut>,
    unknown: Vec<UnknownOut>,
) -> StaleOut {
    StaleOut {
        passes: stale.is_empty() && unknown.is_empty(),
        stale,
        origins,
        unknown,
        health: health(),
        guide: Vec::new(),
    }
}

fn unknown(key: &str, name: &str) -> UnknownOut {
    UnknownOut {
        doc: doc(key),
        link: "on".to_owned(),
        name: name.to_owned(),
        space: "rust-item".to_owned(),
        why: "the docs are not built".to_owned(),
        cause: UntoldOut::NoAnswer,
    }
}

fn side() -> LinkSideOut {
    LinkSideOut {
        strength: "error",
        listing: ListingOut::Docs,
        gaps: Vec::new(),
    }
}

fn contrast_out(
    kept: &'static str,
    lost: Vec<LostRecordOut>,
    unreadable: &[&str],
    links: Vec<LinkContrastOut>,
    committed: CommittedOut,
) -> ContrastOut {
    ContrastOut {
        passes: kept == "whole"
            && matches!(
                committed.verdict,
                CommittedVerdictOut::NoRule | CommittedVerdictOut::Admitted
            ),
        way: "git: 3f2a91c -> HEAD".to_owned(),
        docs: Vec::new(),
        hidden: 0,
        books: Vec::new(),
        links,
        declared_before: DeclaredOut::Sound,
        declared_after: DeclaredOut::Sound,
        health_before: None,
        health_after: None,
        ledger: LedgerOut {
            kept,
            lost,
            unreadable: strings(unreadable),
        },
        committed,
    }
}

/// The answer on who committed what the change wrote when the base holds no map.
fn no_rule() -> CommittedOut {
    CommittedOut {
        verdict: CommittedVerdictOut::NoRule,
        base: BaseOut::Absent,
        units: Vec::new(),
        unasked: Vec::new(),
    }
}

/// A commit of a record, by `author`, which the map says `said` of.
fn record_commit(commit: &str, author: Option<&str>, said: SaidOut) -> RecordCommitOut {
    RecordCommitOut {
        commit: commit.to_owned(),
        author: author.map(str::to_owned),
        said,
    }
}

/// A unit that is a record, read from the one file, which `commits` wrote.
fn record_unit(
    verdict: UnitVerdictOut,
    record: &str,
    file: &str,
    commits: Vec<RecordCommitOut>,
) -> UnitOut {
    UnitOut::Record {
        verdict,
        record: record.to_owned(),
        kind: "approve",
        actor: "ana".to_owned(),
        ran_by: None,
        docs: vec![doc("N-1")],
        writes: RecordWritesOut::Place(RecordPlaceOut::Files),
        files: vec![RecordFileOut {
            file: file.to_owned(),
            writes: PathWritesOut::Commits,
            commits,
        }],
    }
}

/// An answer on who committed what the change wrote, by a sound map of the base.
fn judged(verdict: CommittedVerdictOut, units: Vec<UnitOut>) -> CommittedOut {
    CommittedOut {
        verdict,
        base: BaseOut::Rule,
        units,
        unasked: Vec::new(),
    }
}

fn lost(record: &str, about: &[&str]) -> LostRecordOut {
    LostRecordOut {
        record: record.to_owned(),
        how: "gone",
        docs: about.iter().map(|key| doc(key)).collect(),
    }
}

fn outside(key: &str) -> WithinDocOut {
    WithinDocOut {
        doc: doc(key),
        passes: false,
        verdict: VerdictOut::Outside {
            witnesses: vec!["edited"],
        },
    }
}

fn impact_out(docs: Vec<WithinDocOut>, unreadable: bool) -> ImpactOut {
    ImpactOut {
        way: "git: 3f2a91c -> HEAD".to_owned(),
        docs: Vec::new(),
        health_before: health(),
        health_after: health(),
        within: Some(WithinOut {
            named: vec![doc("R-1")],
            reach_before: ReachBeforeOut {
                reached: vec![doc("R-1"), doc("D-1")],
                untold: None,
            },
            passes: docs.iter().all(|doc| doc.passes) && !unreadable,
            docs,
            unreadable: unreadable.then(|| super::impact::UnreadableOut {
                files_before: strings(&["notes/x.md"]),
                files_after: Vec::new(),
                sided_before: Vec::new(),
                sided_after: Vec::new(),
                records_before: Vec::new(),
                records_after: Vec::new(),
            }),
        }),
    }
}

/// Every part passing, but `within`, which no document named leaves not asked.
fn parts() -> PartsOut {
    PartsOut {
        check: PartOut::Passes {
            answer: check_out(Vec::new()),
        },
        form: PartOut::Passes {
            answer: fmt_out(&[], &[]),
        },
        approvals: PartOut::Passes {
            answer: stale_out(Vec::new(), Vec::new(), Vec::new()),
        },
        ledger: PartOut::Passes {
            answer: contrast_out("whole", Vec::new(), &[], Vec::new(), no_rule()),
        },
        within: PartOut::Skipped {
            why: SkipOut::NoneNamed,
        },
    }
}

fn git_change() -> Option<ChangeOut> {
    Some(ChangeOut::Git {
        since: "3f2a91c".to_owned(),
        until: UntilOut::Commit {
            rev: "HEAD".to_owned(),
        },
        way: "git: 3f2a91c -> HEAD".to_owned(),
    })
}

/// An answer that passes, on a change through Git, naming nothing.
fn answer() -> GateOut {
    GateOut {
        outcome: OutcomeOut::Passes,
        passes: true,
        change: git_change(),
        named: NamedOut::None,
        parts: parts(),
        again: AgainOut::Command {
            command: "whyshelf gate --since 3f2a91c".to_owned(),
        },
        text: String::new(),
        exit: whyshelf_core::app::shelf::GateExit::Passes,
    }
}

/// An answer that does not pass, made by `edit` from [`answer`].
fn failing(edit: impl FnOnce(&mut GateOut)) -> GateOut {
    let mut out = answer();
    out.outcome = OutcomeOut::Fails;
    out.passes = false;
    out.exit = whyshelf_core::app::shelf::GateExit::Fails;
    edit(&mut out);
    out
}

fn error_out(message: &str) -> super::ErrorOut {
    error(
        &ShelfError::EmptyName,
        vec![message.to_owned()],
        NextRoot::Current,
    )
}

#[test]
fn an_answer_that_passes_is_the_text_of_the_design() {
    let expected = "## whyshelf gate: passes

The change `git: 3f2a91c -> HEAD`. No document was named for it.

| part | answer |
|---|---|
| check | passes |
| form | passes |
| approvals | passes: no approval stops holding |
| ledger | passes: kept whole |
| within | not asked: no document named |

No approval stops holding, and the ledger is kept whole.
Whether the change stays inside the documents it is meant for was not asked: name them with a trailer `Whyshelf-Within: <doc>, <doc>` in a commit of the change, or with `--within`.

### Run it again

```
whyshelf gate --since 3f2a91c
```
";
    assert_eq!(text(&answer()), expected);
}

#[test]
fn the_heading_is_the_outcome_alone() {
    assert!(text(&answer()).starts_with("## whyshelf gate: passes\n"));
    let fails = failing(|_| {});
    assert!(text(&fails).starts_with("## whyshelf gate: does not pass\n"));
    let mut unanswered = failing(|_| {});
    unanswered.outcome = OutcomeOut::Unanswered {
        class: ClassOut::Failed,
    };
    unanswered.exit =
        whyshelf_core::app::shelf::GateExit::Run(whyshelf_core::app::shelf::ErrorClass::Failed);
    assert!(text(&unanswered).starts_with("## whyshelf gate: could not answer\n"));
}

#[test]
fn the_rows_of_the_table_are_the_parts_in_their_order() {
    let text = text(&answer());
    let words: Vec<&str> = text
        .lines()
        .skip_while(|line| *line != "|---|---|")
        .skip(1)
        .take_while(|line| line.starts_with("| "))
        .map(|line| line.split(" | ").next().unwrap().trim_start_matches("| "))
        .collect();
    let parts: Vec<&str> = Part::ALL.iter().map(|part| part.word()).collect();
    assert_eq!(words, parts);
}

#[test]
fn each_cell_says_its_part_in_the_words_of_the_table() {
    let mut parts = parts();
    parts.within = PartOut::Passes {
        answer: impact_out(Vec::new(), false),
    };
    let passing: Vec<String> = Part::ALL
        .iter()
        .map(|part| part_cell(&parts, *part))
        .collect();
    assert_eq!(
        passing,
        [
            "passes",
            "passes",
            "passes: no approval stops holding",
            "passes: kept whole",
            "passes: nothing reached outside the documents named",
        ]
    );

    parts.check = PartOut::Fails {
        answer: check_out(vec![fault("one")]),
    };
    assert_eq!(part_cell(&parts, Part::Check), "does not pass: 1 fault");
    parts.check = PartOut::Fails {
        answer: check_out(vec![fault("one"), fault("two")]),
    };
    assert_eq!(part_cell(&parts, Part::Check), "does not pass: 2 faults");

    parts.form = PartOut::Fails {
        answer: fmt_out(&["notes/a.md"], &[]),
    };
    assert_eq!(
        part_cell(&parts, Part::Form),
        "does not pass: 1 file not in the form"
    );
    parts.form = PartOut::Fails {
        answer: fmt_out(&["notes/a.md"], &["notes/b.md"]),
    };
    assert_eq!(
        part_cell(&parts, Part::Form),
        "does not pass: 2 files not in the form"
    );

    let one = stale_out(
        vec![stale_entry("D-1", "a.txt")],
        vec![file_origin("a.txt", &["D-1"], &[])],
        Vec::new(),
    );
    parts.approvals = PartOut::Fails { answer: one };
    assert_eq!(
        part_cell(&parts, Part::Approvals),
        "does not pass: 1 approval no longer holds, from 1 origin"
    );
    let two = stale_out(
        vec![stale_entry("D-1", "a.txt"), stale_entry("D-2", "b.txt")],
        vec![
            file_origin("a.txt", &["D-1"], &[]),
            file_origin("b.txt", &["D-2"], &[]),
        ],
        vec![unknown("D-3", "demo::f")],
    );
    parts.approvals = PartOut::Fails { answer: two };
    assert_eq!(
        part_cell(&parts, Part::Approvals),
        "does not pass: 2 approvals no longer hold, from 2 origins; 1 name cannot be told now"
    );

    parts.ledger = PartOut::Fails {
        answer: contrast_out(
            "lost",
            vec![lost("r1", &["R-1"])],
            &[],
            Vec::new(),
            no_rule(),
        ),
    };
    assert_eq!(
        part_cell(&parts, Part::Ledger),
        "does not pass: 1 record gone from the ledger"
    );
    parts.ledger = PartOut::Fails {
        answer: contrast_out(
            "cannot_tell",
            Vec::new(),
            &["x.json", "y.json"],
            Vec::new(),
            no_rule(),
        ),
    };
    assert_eq!(
        part_cell(&parts, Part::Ledger),
        "does not pass: 2 files of the ledger cannot be read"
    );

    parts.within = PartOut::Fails {
        answer: impact_out(vec![outside("N-2")], false),
    };
    assert_eq!(
        part_cell(&parts, Part::Within),
        "does not pass: 1 document reached outside the reach of the documents named"
    );
    parts.within = PartOut::Fails {
        answer: impact_out(vec![outside("N-2"), outside("N-3")], true),
    };
    assert_eq!(
        part_cell(&parts, Part::Within),
        "does not pass: 2 documents reached outside the reach of the documents named; some files cannot be read"
    );
    parts.within = PartOut::Fails {
        answer: impact_out(Vec::new(), true),
    };
    assert_eq!(
        part_cell(&parts, Part::Within),
        "does not pass: some files cannot be read"
    );

    parts.ledger = PartOut::Skipped {
        why: SkipOut::NoBase,
    };
    assert_eq!(part_cell(&parts, Part::Ledger), "not asked: no base");
    parts.within = PartOut::Skipped {
        why: SkipOut::NoneNamed,
    };
    assert_eq!(
        part_cell(&parts, Part::Within),
        "not asked: no document named"
    );
    parts.within = PartOut::FaultOfChange {
        fault: ChangeFaultOut::Unreadable,
    };
    assert_eq!(
        part_cell(&parts, Part::Within),
        format!("does not pass: a `{WITHIN_KEY}` trailer is no reference")
    );
    parts.within = PartOut::FaultOfChange {
        fault: ChangeFaultOut::NamesNothing {
            reference: "R-9".to_owned(),
            commits: strings(&["9c1e0d4aa"]),
            error: error_out("R-9 names no document"),
        },
    };
    assert_eq!(
        part_cell(&parts, Part::Within),
        "does not pass: `R-9` names no document"
    );
    parts.within = PartOut::Unanswered {
        class: ClassOut::Request,
        error: error_out("R-9 names no document"),
    };
    assert_eq!(
        part_cell(&parts, Part::Within),
        "could not answer: R-9 names no document"
    );
}

#[test]
fn approvals_with_only_names_that_cannot_be_told_say_so_and_list_them() {
    let out = failing(|out| {
        out.parts.approvals = PartOut::Fails {
            answer: stale_out(
                Vec::new(),
                Vec::new(),
                vec![unknown("D-1", "demo::f"), unknown("D-2", "demo::g")],
            ),
        };
    });
    assert_eq!(
        part_cell(&out.parts, Part::Approvals),
        "does not pass: 2 names cannot be told now"
    );
    // The sentences are the library's (one per cause); the text only places them, in
    // one code block under the sentence that says what they are.
    let facts = GateTextFacts {
        untold_sentences: strings(&[
            "2 names in rust-item, pinned by the approvals of 2 documents (D-1, D-2), cannot be told now, each for this reason: the docs are not built; names: demo::f, demo::g",
            "D-3 pins demo::h in rust-item, which cannot be told now: the file is gone",
        ]),
        origin_details: Vec::new(),
    };
    let text = text_with(&out, &facts);
    assert!(text.contains("### Approvals that no longer hold"), "{text}");
    assert!(
        text.contains(
            "\n\nNames that cannot be told now, so whether the approvals that pin them hold cannot be said:\n\n```text\n2 names in rust-item, pinned by the approvals of 2 documents (D-1, D-2), cannot be told now, each for this reason: the docs are not built; names: demo::f, demo::g\nD-3 pins demo::h in rust-item, which cannot be told now: the file is gone\n```\n"
        ),
        "{text}"
    );
    assert!(!text.contains("warning:"), "{text}");
    assert!(!text.contains("- D-3 pins"), "{text}");
}

#[test]
fn a_name_of_the_project_in_a_sentence_that_cannot_be_told_stays_inside_the_fence() {
    let out = failing(|out| {
        out.parts.approvals = PartOut::Fails {
            answer: stale_out(
                Vec::new(),
                Vec::new(),
                vec![unknown("D-1", "demo::W<T>::f```x")],
            ),
        };
    });
    let facts = GateTextFacts {
        untold_sentences: strings(&[
            "D-1 pins demo::W<T>::f```x in rust-item, which cannot be told now: the file is gone",
        ]),
        origin_details: Vec::new(),
    };
    let text = text_with(&out, &facts);
    // A run of three backticks in a sentence makes the fence four.
    assert!(
        text.contains(
            "\n\n````text\nD-1 pins demo::W<T>::f```x in rust-item, which cannot be told now: the file is gone\n````\n"
        ),
        "{text}"
    );
}

#[test]
fn an_origin_says_the_cause_it_is_given_and_none_when_it_has_none() {
    let out = failing(|out| {
        out.parts.approvals = PartOut::Fails {
            answer: stale_out(
                vec![stale_entry("D-1", "a.txt"), stale_entry("D-2", "b.txt")],
                vec![
                    file_origin("a.txt", &["D-1"], &[]),
                    file_origin("b.txt", &["D-2"], &[]),
                ],
                Vec::new(),
            ),
        };
    });
    let facts = GateTextFacts {
        untold_sentences: Vec::new(),
        origin_details: vec![Some("a.txt was edited".to_owned()), None],
    };
    let text = text_with(&out, &facts);
    assert!(
        text.contains("**`a.txt`** (artifact, space `file`): a.txt was edited\nIt makes these no longer hold: `D-1`."),
        "{text}"
    );
    assert!(
        text.contains(
            "**`b.txt`** (artifact, space `file`)\nIt makes these no longer hold: `D-2`."
        ),
        "{text}"
    );
}

#[test]
fn a_gate_that_passes_says_what_was_asked_and_what_was_not() {
    // Every part asked.
    let mut out = answer();
    out.parts.within = PartOut::Passes {
        answer: impact_out(Vec::new(), false),
    };
    let asked = text(&out);
    assert!(
        asked.contains("\n\nNo approval stops holding, the ledger is kept whole, and nothing was reached outside the documents named.\n\n"),
        "{asked}"
    );
    assert!(!asked.contains("was not asked"), "{asked}");

    // No document named.
    let unnamed = text(&answer());
    assert!(
        unnamed.contains("\n\nNo approval stops holding, and the ledger is kept whole.\nWhether the change stays inside the documents it is meant for was not asked: name them with a trailer `Whyshelf-Within: <doc>, <doc>` in a commit of the change, or with `--within`.\n\n"),
        "{unnamed}"
    );

    // No base.
    let mut out = answer();
    out.change = None;
    out.parts.ledger = PartOut::Skipped {
        why: SkipOut::NoBase,
    };
    out.parts.within = PartOut::Skipped {
        why: SkipOut::NoBase,
    };
    out.again = AgainOut::Command {
        command: "whyshelf gate".to_owned(),
    };
    let tree = text(&out);
    assert!(
        tree.contains(
            "\n\nNo base was given: the ledger and the documents named were not asked about.\n\n"
        ),
        "{tree}"
    );
    assert!(
        tree.contains("\n\nNo approval stops holding.\nWhether the ledger is kept whole and whether the change stays inside the documents it is meant for were not asked: no base was given (`--since` or `--before`).\n\n"),
        "{tree}"
    );
    assert!(tree.contains("| ledger | not asked: no base |"), "{tree}");
    assert!(!tree.contains("No document was named"), "{tree}");
}

#[test]
fn a_gate_that_does_not_pass_says_what_was_not_asked_after_its_sections() {
    let out = failing(|out| {
        out.parts.check = PartOut::Fails {
            answer: check_out(vec![fault("the records contradict")]),
        };
    });
    let text = text(&out);
    let section = text.find("### What check found").unwrap();
    let not_asked = text.find("Whether the change stays inside").unwrap();
    assert!(section < not_asked, "{text}");
    assert!(!text.contains("No approval stops holding"), "{text}");
}

#[test]
fn the_documents_named_are_said_by_how_they_were_named() {
    let named = |named: NamedOut| {
        let mut out = answer();
        out.named = named;
        text(&out)
    };
    assert!(named(NamedOut::None).contains("No document was named for it."));
    assert!(
        named(NamedOut::Flag {
            refs: strings(&["R-1", "R-2"])
        })
        .contains("Documents named for it by `--within`: `R-1`, `R-2`.")
    );
    let sha = "9c1e0d4f00112233445566778899aabbccddeeff";
    let declared = named(NamedOut::Declared {
        key: WITHIN_KEY,
        refs: vec![DeclaredRefOut {
            reference: "REQ-2".to_owned(),
            commits: strings(&[sha]),
        }],
    });
    assert!(
        declared.contains(
            "Documents named for it by `Whyshelf-Within` trailers: `REQ-2` (of `9c1e0d4`)."
        ),
        "{declared}"
    );
    // The short id is the first seven characters, and no more.
    assert!(!declared.contains("9c1e0d4f"), "{declared}");
    assert!(
        named(NamedOut::Unreadable {
            key: WITHIN_KEY,
            commit: sha.to_owned(),
            word: "a:".to_owned(),
        })
        .contains("The `Whyshelf-Within` trailer of `9c1e0d4` writes `a:`, which is no reference.")
    );
    assert!(named(NamedOut::Unread { key: WITHIN_KEY }).contains(
        "The `Whyshelf-Within` trailers of the change could not be read: see the part within."
    ));
}

#[test]
fn a_trailer_that_cannot_be_used_has_a_section_with_the_commit() {
    let sha = "9c1e0d4f00112233445566778899aabbccddeeff";
    let unreadable = failing(|out| {
        out.named = NamedOut::Unreadable {
            key: WITHIN_KEY,
            commit: sha.to_owned(),
            word: "a:".to_owned(),
        };
        out.parts.within = PartOut::FaultOfChange {
            fault: ChangeFaultOut::Unreadable,
        };
    });
    let text_of = text(&unreadable);
    assert!(
        text_of.contains("### The documents named cannot be read\n\n- `9c1e0d4` writes `a:`\n\nAdd a commit whose `Whyshelf-Within` trailer writes the documents meant, or give them with `--within`."),
        "{text_of}"
    );
    let nothing = failing(|out| {
        out.parts.within = PartOut::FaultOfChange {
            fault: ChangeFaultOut::NamesNothing {
                reference: "R-9".to_owned(),
                commits: strings(&[sha]),
                error: error_out("no document is R-9"),
            },
        };
    });
    let text_of = text(&nothing);
    assert!(
        text_of.contains("- `9c1e0d4` writes `R-9`: no document is R-9"),
        "{text_of}"
    );
}

#[test]
fn a_part_that_could_not_answer_lists_the_messages() {
    let out = failing(|out| {
        out.outcome = OutcomeOut::Unanswered {
            class: ClassOut::Failed,
        };
        out.exit =
            whyshelf_core::app::shelf::GateExit::Run(whyshelf_core::app::shelf::ErrorClass::Failed);
        out.named = NamedOut::Unread { key: WITHIN_KEY };
        out.parts.within = PartOut::Unanswered {
            class: ClassOut::Failed,
            error: error(
                &ShelfError::NoDeclaration { side: Side::After },
                strings(&["the change declarations port failed", "git died"]),
                NextRoot::Current,
            ),
        };
    });
    let text = text(&out);
    assert!(
        text.contains(
            "### within could not answer\n\n- the change declarations port failed\n- git died"
        ),
        "{text}"
    );
    assert!(
        text.contains("| within | could not answer: the change declarations port failed |"),
        "{text}"
    );
}

#[test]
fn each_part_that_does_not_pass_has_its_section() {
    let out = failing(|out| {
        out.parts.check = PartOut::Fails {
            answer: check_out(vec![fault("the records contradict")]),
        };
        out.parts.form = PartOut::Fails {
            answer: fmt_out(&["notes/a.md"], &["notes/b.md"]),
        };
        out.parts.approvals = PartOut::Fails {
            answer: stale_out(
                vec![stale_entry("D-1", "a.txt")],
                vec![file_origin(
                    "a.txt",
                    &["D-1"],
                    &[
                        "whyshelf diff D-1",
                        "whyshelf judge approve D-1 --reason '<why it holds>'",
                    ],
                )],
                Vec::new(),
            ),
        };
        out.parts.ledger = PartOut::Fails {
            answer: contrast_out(
                "lost",
                vec![lost("0190a000-r1", &["R-1"])],
                &[],
                vec![LinkContrastOut {
                    book: "decision".to_owned(),
                    link: "serves".to_owned(),
                    sides: OnSidesOut::Both {
                        before: side(),
                        after: side(),
                    },
                    only_gaps: OnlyGapsOut::Compared {
                        before: Vec::new(),
                        after: vec![GapOut::Doc { doc: doc("R-3") }],
                    },
                }],
                no_rule(),
            ),
        };
        out.parts.within = PartOut::Fails {
            answer: impact_out(vec![outside("N-2")], false),
        };
    });
    let facts = GateTextFacts {
        untold_sentences: Vec::new(),
        origin_details: vec![Some("a.txt changed since it was approved".to_owned())],
    };
    let text = text_with(&out, &facts);
    for expected in [
        "### What check found\n\n- the records contradict",
        "### Files not in the form\n\n- `notes/a.md`\n- `notes/b.md`: its front matter holds a comment\n\n`whyshelf fmt` writes them in the form.",
        "### Approvals that no longer hold\n\n**`a.txt`** (artifact, space `file`): a.txt changed since it was approved\nIt makes these no longer hold: `D-1`.\nCommands that can settle it, in the order to try them (whyshelf runs none; replace each `<...>`):\n\n1. `whyshelf diff D-1` — `one_doc`, writes `nothing`, expiry `untouched`\n2. `whyshelf judge approve D-1 --reason '<why it holds>'` — ",
        "### Records gone from the ledger\n\n- `0190a000-r1` (gone), about `R-1`\n\nWithdraw a record with `judge withdraw` instead of deleting it.",
        "### Reached outside the documents named\n\nNamed: `R-1`. Their reach before the change: `R-1`, `D-1`.\n\n- `N-2`: `outside`; `edited`",
        "### Gaps the change adds\n\n- `decision.serves` (`error`): `R-3`",
    ] {
        assert!(text.contains(expected), "{expected}\n---\n{text}");
    }
    // The sections are in the order of the parts, before the gaps the change adds.
    let at = |heading: &str| text.find(heading).unwrap();
    assert!(at("### What check found") < at("### Files not in the form"));
    assert!(at("### Files not in the form") < at("### Approvals that no longer hold"));
    assert!(at("### Approvals that no longer hold") < at("### Records gone from the ledger"));
    assert!(at("### Records gone from the ledger") < at("### Reached outside"));
    assert!(at("### Reached outside") < at("### Gaps the change adds"));
    assert!(at("### Gaps the change adds") < at("### Run it again"));
}

/// The text of an answer whose ledger part does not pass, with `committed`, over a ledger
/// that `kept` and `lost` say; and the cell of that part.
fn ledger_text(
    kept: &'static str,
    lost: Vec<LostRecordOut>,
    committed: CommittedOut,
) -> (String, String) {
    let out = failing(|out| {
        out.parts.ledger = PartOut::Fails {
            answer: contrast_out(kept, lost, &[], Vec::new(), committed),
        };
    });
    let cell = part_cell(&out.parts, Part::Ledger);
    (text(&out), cell)
}

#[test]
fn a_refused_record_with_the_ledger_whole_names_who_committed_it_and_the_word() {
    let ok = record_unit(
        UnitVerdictOut::Admitted,
        "0190a000-ok",
        "ok.json",
        Vec::new(),
    );
    let refused = record_unit(
        UnitVerdictOut::Refused,
        "0190a000-r2",
        ".whyshelf/ledger/0190a000-r2.json",
        vec![record_commit(
            "a1b2c3d4e5f6",
            Some("agent@example.org"),
            SaidOut::NotItsName,
        )],
    );
    let committed = judged(CommittedVerdictOut::Refused, vec![ok, refused]);
    let (text, cell) = ledger_text("whole", Vec::new(), committed);
    assert_eq!(
        cell,
        "does not pass: 1 unit refused and 0 cannot be told, of who committed what the change wrote"
    );
    assert!(!text.contains("0 records"), "{text}");
    assert!(!text.contains("Records gone from the ledger"), "{text}");
    assert!(!text.contains("judge withdraw"), "{text}");
    assert!(!text.contains("0190a000-ok"), "{text}");
    let expected = "### Who committed what the change wrote\n\n- `record` `0190a000-r2`: `.whyshelf/ledger/0190a000-r2.json` writes `commits`: `a1b2c3d` by `agent@example.org` (the map says `not_its_name`)\n\nWhat to do for each is in `whyshelf guide commits`.";
    assert!(text.contains(expected), "{expected}\n---\n{text}");
}

#[test]
fn a_unit_that_cannot_be_told_says_why_for_a_record_and_for_the_map() {
    let record = UnitOut::Record {
        verdict: UnitVerdictOut::CannotTell,
        record: "0190a000-r3".to_owned(),
        kind: "approve",
        actor: "ana".to_owned(),
        ran_by: None,
        docs: vec![doc("N-1")],
        writes: RecordWritesOut::NotCommits(NotCommitsOut::HistoryCutShort),
        files: Vec::new(),
    };
    let map = UnitOut::Map {
        verdict: UnitVerdictOut::CannotTell,
        file: ".whyshelf/commits.toml",
        writes: MapWritesOut::Path(PathWritesOut::NoCommit),
        commits: Vec::new(),
    };
    let unreadable = UnitOut::Unreadable {
        verdict: UnitVerdictOut::CannotTell,
        file: ".whyshelf/ledger/x.json".to_owned(),
        why: UnreadWhyOut::NoRecord,
    };
    let committed = judged(
        CommittedVerdictOut::CannotTell,
        vec![record, map, unreadable],
    );
    let (text, cell) = ledger_text("whole", Vec::new(), committed);
    assert_eq!(
        cell,
        "does not pass: 0 units refused and 3 cannot be told, of who committed what the change wrote"
    );
    let expected = "### Who committed what the change wrote\n\n- `record` `0190a000-r3` writes `history_cut_short`\n- `map` `.whyshelf/commits.toml` writes `no_commit`\n- `unreadable` `.whyshelf/ledger/x.json` cannot be read: `no_record`\n\nWhat to do for each is in `whyshelf guide commits`.";
    assert!(text.contains(expected), "{expected}\n---\n{text}");
    assert!(!text.contains("Records gone from the ledger"), "{text}");
}

#[test]
fn a_base_whose_map_cannot_be_used_says_the_word_and_lists_what_was_not_asked() {
    let committed = CommittedOut {
        verdict: CommittedVerdictOut::CannotTell,
        base: BaseOut::Unusable,
        units: Vec::new(),
        unasked: vec![UnaskedOut::Map {
            file: ".whyshelf/commits.toml",
        }],
    };
    let (text, cell) = ledger_text("whole", Vec::new(), committed);
    assert_eq!(
        cell,
        "does not pass: the map of the base is `unusable`, with 1 unit not asked about"
    );
    let expected = "### Who committed what the change wrote\n\n- `map` `.whyshelf/commits.toml`\n\nWhat to do for each is in `whyshelf guide commits`.";
    assert!(text.contains(expected), "{expected}\n---\n{text}");
    assert!(!text.contains("Records gone from the ledger"), "{text}");
}

#[test]
fn a_lost_record_and_a_refused_record_have_both_clauses_and_both_sections() {
    let refused = record_unit(
        UnitVerdictOut::Refused,
        "0190a000-r2",
        ".whyshelf/ledger/0190a000-r2.json",
        vec![record_commit("a1b2c3d4e5f6", None, SaidOut::NoAuthor)],
    );
    let map = UnitOut::Map {
        verdict: UnitVerdictOut::Refused,
        file: ".whyshelf/commits.toml",
        writes: MapWritesOut::Path(PathWritesOut::Commits),
        commits: vec![MapCommitOut {
            commit: "b2c3d4e5f6a".to_owned(),
            author: Some("agent@example.org".to_owned()),
            said: KeepSaidOut::NotAKeeper,
        }],
    };
    let committed = judged(CommittedVerdictOut::Refused, vec![refused, map]);
    let (text, cell) = ledger_text("lost", vec![lost("0190a000-r1", &["R-1"])], committed);
    assert_eq!(
        cell,
        "does not pass: 1 record gone from the ledger; 2 units refused and 0 cannot be told, of who committed what the change wrote"
    );
    let expected = "### Records gone from the ledger\n\n- `0190a000-r1` (gone), about `R-1`\n\nWithdraw a record with `judge withdraw` instead of deleting it.\n\n### Who committed what the change wrote\n\n- `record` `0190a000-r2`: `.whyshelf/ledger/0190a000-r2.json` writes `commits`: `a1b2c3d` by no author (the map says `no_author`)\n- `map` `.whyshelf/commits.toml` writes `commits`: `b2c3d4e` by `agent@example.org` (the map says `not_a_keeper`)\n\nWhat to do for each is in `whyshelf guide commits`.";
    assert!(text.contains(expected), "{expected}\n---\n{text}");
}

#[test]
fn a_list_shows_twenty_and_points_at_the_rest() {
    let out = failing(|out| {
        out.parts.check = PartOut::Fails {
            answer: check_out((1..=25).map(|n| fault(&format!("fault {n}."))).collect()),
        };
    });
    let text = text(&out);
    assert!(text.contains("- fault 20."), "{text}");
    assert!(!text.contains("- fault 21."), "{text}");
    assert!(
        text.contains("- and 5 more: `parts.check.answer.faults`"),
        "{text}"
    );
}

#[test]
fn the_command_to_run_it_again_or_why_it_cannot_be_written() {
    assert!(
        text(&answer()).ends_with("### Run it again\n\n```\nwhyshelf gate --since 3f2a91c\n```\n")
    );
    let mut out = answer();
    out.again = AgainOut::CannotWrite(UnwritableOut::Root);
    let root = text(&out);
    assert!(
        root.ends_with(
            "\n\nThe command to run it again cannot be written: the root is no UTF-8 text.\n"
        ),
        "{root}"
    );
    assert!(!root.contains("### Run it again"), "{root}");
    for (end, word) in [(EndOut::Before, "before"), (EndOut::After, "after")] {
        let mut out = answer();
        out.change = Some(ChangeOut::Files {
            before: BeforeOut::NotUtf8,
            after: AfterOut::ProjectRoot,
            way: "files: ? -> the project root".to_owned(),
        });
        out.again = AgainOut::CannotWrite(UnwritableOut::Directory { end });
        let dir = text(&out);
        assert!(
            dir.ends_with(&format!(
                "\n\nThe command to run it again cannot be written: the directory {word} the change is no UTF-8 text.\n"
            )),
            "{dir}"
        );
    }
}

#[test]
fn a_name_with_backticks_has_a_longer_fence_and_a_bar_is_escaped_in_a_cell() {
    assert_eq!(code("R-1"), "`R-1`");
    assert_eq!(code("a`b"), "``a`b``");
    assert_eq!(code("a``b"), "```a``b```");
    assert_eq!(code("`x"), "`` `x ``");
    assert_eq!(cell("a|b"), "a\\|b");
    let out = failing(|out| {
        out.named = NamedOut::Flag {
            refs: strings(&["it`s"]),
        };
        out.parts.within = PartOut::FaultOfChange {
            fault: ChangeFaultOut::NamesNothing {
                reference: "R|1".to_owned(),
                commits: strings(&["9c1e0d4f00"]),
                error: error_out("R|1 names nothing"),
            },
        };
    });
    let text = text(&out);
    assert!(text.contains("by `--within`: ``it`s``."), "{text}");
    assert!(
        text.contains("| within | does not pass: `R\\|1` names no document |"),
        "{text}"
    );
}
