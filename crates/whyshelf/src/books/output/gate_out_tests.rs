//! Tests of the answer of `gate` made without a report: the keys of the parts are the
//! words of the library's parts, the answer of one part by its verdict, what the
//! change names, and the directories of a change. The answer made from a report is
//! tested on the binary (`tests/change_gate.rs`), against each part's own command.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use whyshelf_core::app::shelf::{
    ChangeFault, ErrorClass, FilesAfter, PartError, PartView, ShelfError,
};
use whyshelf_core::domain::nonempty::NonEmptyVec;
use whyshelf_core::domain::shelf::change_gate::{
    CommitDeclaration, CommitName, Declarations, DeclaredRef, Named, NamedAnswer, NamedFault, Part,
    PartVerdict, SkipWhy, WITHIN_KEY,
};

use super::gate::{AfterOut, dir_end, dir_text, named_out, part_out, parts_not_asked};

fn word<T: serde::Serialize>(value: T) -> Value {
    serde_json::to_value(value).unwrap()
}

fn not_found() -> ShelfError {
    ShelfError::NotFound {
        reference: "R-9".parse().unwrap(),
    }
}

#[test]
fn the_keys_of_the_parts_are_the_words_of_the_parts() {
    // Both are made from the one list of the library: this guards that the two macros
    // read it alike.
    let answer = word(parts_not_asked());
    let keys: BTreeSet<String> = answer.as_object().unwrap().keys().cloned().collect();
    let words: BTreeSet<String> = Part::ALL
        .iter()
        .map(|part| part.word().to_owned())
        .collect();
    assert_eq!(keys, words);
    assert_eq!(words.len(), Part::ALL.len());
}

#[test]
fn a_part_is_its_answer_with_the_verdict_or_why_it_has_none() {
    let answer = 7_u32;
    let out = |r: &u32| r * 2;
    assert_eq!(
        word(part_out(
            PartVerdict::Passes,
            PartView::Answered(&answer),
            out
        )),
        json!({"verdict": "passes", "answer": 14})
    );
    assert_eq!(
        word(part_out(
            PartVerdict::Fails,
            PartView::Answered(&answer),
            out
        )),
        json!({"verdict": "fails", "answer": 14})
    );
    for (why, said) in [
        (SkipWhy::NoBase, "no_base"),
        (SkipWhy::NoneNamed, "none_named"),
    ] {
        assert_eq!(
            word(part_out(
                PartVerdict::Skipped(why),
                PartView::<u32>::Skipped(why),
                out
            )),
            json!({"verdict": "skipped", "why": said})
        );
    }
    let unreadable = PartError::OfChange(ChangeFault::Unreadable);
    assert_eq!(
        word(part_out(
            PartVerdict::FaultOfChange,
            PartView::<u32>::Error(&unreadable),
            out
        )),
        json!({"verdict": "fault_of_change", "fault": {"kind": "unreadable"}})
    );
    let run = PartError::Run(not_found());
    let unanswered = word(part_out(
        PartVerdict::Unanswered(ErrorClass::Request),
        PartView::<u32>::Error(&run),
        out,
    ));
    assert_eq!(unanswered["verdict"], "unanswered");
    assert_eq!(unanswered["class"], "request");
    assert_eq!(unanswered["error"]["error"], "request");
    assert_eq!(unanswered["error"]["messages"][0], not_found().to_string());
    assert!(unanswered.get("answer").is_none(), "{unanswered}");
}

#[test]
fn what_the_change_names_is_one_shape_by_by() {
    assert_eq!(
        word(named_out(&NamedAnswer::Named(Named::None))),
        json!({"by": "none"})
    );
    assert_eq!(
        word(named_out(&NamedAnswer::Unread)),
        json!({"by": "unread", "key": WITHIN_KEY})
    );
    let flag = Named::of_flag(&NonEmptyVec::new("R-1, R-2".to_owned(), vec![])).unwrap();
    assert_eq!(
        word(named_out(&NamedAnswer::Named(Named::Flag(
            flag.into_refs()
        )))),
        json!({"by": "flag", "refs": ["R-1", "R-2"]})
    );
    let declared = Named::of_declarations(Declarations::Commits(vec![CommitDeclaration {
        commit: commit(SHA),
        values: vec!["R-1".to_owned()],
    }]))
    .unwrap();
    assert_eq!(
        word(named_out(&NamedAnswer::Named(declared))),
        json!({"by": "declared", "key": WITHIN_KEY, "refs": [{"ref": "R-1", "commits": [SHA]}]})
    );
    assert_eq!(
        word(named_out(&NamedAnswer::Fault(NamedFault::NotAReference {
            commit: commit(SHA),
            word: "a:".to_owned(),
        }))),
        json!({"by": "unreadable", "key": WITHIN_KEY, "commit": SHA, "word": "a:"})
    );
}

/// The full object name of a commit, as the tests write one.
const SHA: &str = "9c1e0d4f00112233445566778899aabbccddeeff";

fn commit(name: &str) -> CommitName {
    CommitName::new(name).unwrap()
}

#[test]
fn a_reference_a_trailer_writes_that_names_nothing_is_the_fault_with_its_commits() {
    let fault = PartError::OfChange(ChangeFault::NamesNothing {
        declared: DeclaredRef {
            reference: "R-9".parse().unwrap(),
            commits: NonEmptyVec::new(commit(SHA), Vec::new()),
        },
        error: not_found(),
    });
    let out = word(part_out(
        PartVerdict::FaultOfChange,
        PartView::<u32>::Error(&fault),
        |r: &u32| *r,
    ));
    assert_eq!(out["verdict"], "fault_of_change");
    assert_eq!(out["fault"]["kind"], "names_nothing");
    assert_eq!(out["fault"]["ref"], "R-9");
    assert_eq!(out["fault"]["commits"], json!([SHA]));
    assert_eq!(out["fault"]["error"]["error"], "request");
}

#[test]
fn a_directory_is_its_text_or_not_utf8_and_an_after_not_given_is_the_project_root() {
    assert_eq!(dir_text(Path::new("old dir")), Some("old dir"));
    assert_eq!(
        word(dir_end(Path::new("old dir"))),
        json!({"is": "text", "path": "old dir"})
    );
    assert_eq!(
        word(AfterOut::of(&FilesAfter::ProjectRoot)),
        json!({"is": "project_root"})
    );
    assert_eq!(
        word(AfterOut::of(&FilesAfter::Dir(PathBuf::from("new")))),
        json!({"is": "text", "path": "new"})
    );
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let not_text = Path::new(std::ffi::OsStr::from_bytes(b"old\xff"));
        assert_eq!(dir_text(not_text), None);
        assert_eq!(word(dir_end(not_text)), json!({"is": "not_utf8"}));
        assert_eq!(
            word(AfterOut::of(&FilesAfter::Dir(not_text.to_path_buf()))),
            json!({"is": "not_utf8"})
        );
    }
}
