//! Tests of the gate on a change in the domain: the word of each part and the list
//! with no part twice, the fold of the verdicts with the weight of what could not
//! answer, the references `within` is asked about, and how a value that names
//! documents is split and read, from the caller and from the commits.

use std::collections::BTreeSet;

use super::*;

fn reference(text: &str) -> Reference {
    text.parse().unwrap()
}

fn refs(texts: &[&str]) -> Vec<Reference> {
    texts.iter().map(|text| reference(text)).collect()
}

fn commit(name: &str) -> CommitName {
    CommitName::new(name).unwrap()
}

fn owned(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

/// The values a caller gave, at least one.
fn given(values: &[&str]) -> NonEmptyVec<String> {
    NonEmptyVec::from_vec(owned(values)).unwrap()
}

/// The commits `(name, values)` of a change, as an adapter reads them.
fn commits(of: &[(&str, &[&str])]) -> Declarations {
    Declarations::Commits(
        of.iter()
            .map(|(name, values)| CommitDeclaration {
                commit: commit(name),
                values: owned(values),
            })
            .collect(),
    )
}

#[test]
fn each_part_has_its_word() {
    assert_eq!(Part::Check.word(), "check");
    assert_eq!(Part::Form.word(), "form");
    assert_eq!(Part::Approvals.word(), "approvals");
    assert_eq!(Part::Ledger.word(), "ledger");
    assert_eq!(Part::Within.word(), "within");
}

#[test]
fn the_list_of_the_parts_holds_no_part_twice() {
    let words: BTreeSet<&str> = Part::ALL.iter().map(|part| part.word()).collect();
    assert_eq!(words.len(), Part::ALL.len());
}

#[test]
fn a_part_that_could_not_answer_makes_the_gate_unanswered_with_the_heaviest_weight() {
    use PartVerdict::{Fails, FaultOfChange, Passes, Skipped, Unanswered};
    assert_eq!(
        fold([Passes, Unanswered(1u8), Fails, Unanswered(3), Unanswered(2)]),
        Outcome::Unanswered(3)
    );
    // It is stronger than a part that fails and than a fault of the change.
    assert_eq!(
        fold([FaultOfChange, Unanswered(1u8)]),
        Outcome::Unanswered(1)
    );
    assert_eq!(fold([Unanswered(2u8), Fails]), Outcome::Unanswered(2));
    // A part that fails, or a fault of the change, fails it.
    assert_eq!(fold([Passes, Fails::<u8>]), Outcome::Fails);
    assert_eq!(
        fold([Passes, Skipped(SkipWhy::NoBase), FaultOfChange::<u8>]),
        Outcome::Fails
    );
    // A part not asked passes, and so does no part at all.
    assert_eq!(
        fold([
            Passes,
            Skipped(SkipWhy::NoBase),
            Skipped::<u8>(SkipWhy::NoneNamed)
        ]),
        Outcome::Passes
    );
    assert_eq!(fold(Vec::<PartVerdict<u8>>::new()), Outcome::Passes);
}

#[test]
fn within_is_asked_about_the_documents_named_and_not_when_none_is() {
    assert_eq!(within_refs(&Named::None), None);
    let flag = NonEmptyVec::from_vec(refs(&["DEC-3", "REQ-4"])).unwrap();
    assert_eq!(within_refs(&Named::Flag(flag.clone())), Some(flag));
    let declared = NonEmptyVec::new(
        DeclaredRef {
            reference: reference("REQ-4"),
            commits: NonEmptyVec::new(commit("c1"), Vec::new()),
        },
        vec![DeclaredRef {
            reference: reference("DEC-3"),
            commits: NonEmptyVec::new(commit("c2"), Vec::new()),
        }],
    );
    assert_eq!(
        within_refs(&Named::Declared(declared)).map(NonEmptyVec::into_vec),
        Some(refs(&["REQ-4", "DEC-3"]))
    );
}

#[test]
fn the_words_of_a_value_are_said_by_the_mark_the_value_is_split_by() {
    let said = reference_words_said();
    assert!(said.contains(&format!("`{WORD_MARK}`")), "{said}");
    let value = format!("DEC-3{WORD_MARK}REQ-4");
    assert_eq!(reference_words(&value), ["DEC-3", "REQ-4"]);
}

#[test]
fn a_value_is_split_at_white_space_new_lines_and_commas() {
    assert_eq!(reference_words("DEC-3 REQ-4"), ["DEC-3", "REQ-4"]);
    assert_eq!(reference_words("DEC-3, REQ-4"), ["DEC-3", "REQ-4"]);
    assert_eq!(reference_words("DEC-3,,REQ-4"), ["DEC-3", "REQ-4"]);
    assert_eq!(reference_words("DEC-3\nREQ-4"), ["DEC-3", "REQ-4"]);
    assert_eq!(reference_words(" DEC-3,\n REQ-4 ,\n"), ["DEC-3", "REQ-4"]);
    assert!(reference_words(" , \n,").is_empty());
    assert!(reference_words("").is_empty());
}

#[test]
fn the_flag_is_split_as_a_trailer_is_and_read_in_the_order_of_its_words() {
    for flag in [
        given(&["DEC-3", "REQ-4"]),
        given(&["DEC-3, REQ-4"]),
        given(&["DEC-3,\nREQ-4"]),
    ] {
        let read = Named::of_flag(&flag).unwrap();
        assert_eq!(
            read.refs().clone().into_vec(),
            refs(&["DEC-3", "REQ-4"]),
            "{flag:?}"
        );
    }
    // A value with no word is the caller's mistake.
    for flag in [given(&[" , \n"]), given(&[""])] {
        assert_eq!(
            Named::of_flag(&flag),
            Err(FlagFault::NoReference),
            "{flag:?}"
        );
    }
    // The first word that is no reference (`a:` has an empty key).
    let fault = Named::of_flag(&given(&["DEC-3 a:"])).unwrap_err();
    assert!(
        matches!(&fault, FlagFault::NotAReference { word, .. } if word == "a:"),
        "{fault:?}"
    );
}

#[test]
fn the_declarations_are_split_as_the_flag_is_and_each_reference_is_held_once() {
    let named =
        Named::of_declarations(commits(&[("c1", &["DEC-3,\nREQ-4"]), ("c2", &["DEC-3"])])).unwrap();
    let Named::Declared(declared) = named else {
        panic!("declared: {named:?}");
    };
    let read: Vec<(Reference, Vec<CommitName>)> = declared
        .iter()
        .map(|d| (d.reference.clone(), d.commits.clone().into_vec()))
        .collect();
    assert_eq!(
        read,
        [
            (reference("DEC-3"), vec![commit("c1"), commit("c2")]),
            (reference("REQ-4"), vec![commit("c1")]),
        ]
    );
}

#[test]
fn a_word_of_a_declaration_that_is_no_reference_is_a_fault_with_its_commit() {
    let fault = Named::of_declarations(commits(&[("c1", &["DEC-3"]), ("c2", &["DEC-3 a:"])]));
    assert_eq!(
        fault,
        Err(NamedFault::NotAReference {
            commit: commit("c2"),
            word: "a:".to_owned(),
        })
    );
}

#[test]
fn no_history_and_no_word_name_nothing() {
    assert_eq!(
        Named::of_declarations(Declarations::NoHistory),
        Ok(Named::None)
    );
    assert_eq!(
        Named::of_declarations(Declarations::Commits(Vec::new())),
        Ok(Named::None)
    );
    assert_eq!(
        Named::of_declarations(commits(&[("c1", &[]), ("c2", &["", " , "])])),
        Ok(Named::None)
    );
}

#[test]
fn the_declaration_of_a_reference_is_the_one_that_declares_it() {
    let named = Named::of_declarations(commits(&[("c1", &["DEC-3"]), ("c2", &["REQ-4"])])).unwrap();
    let declared = named.declared(&reference("REQ-4")).expect("declared");
    assert_eq!(declared.commits.clone().into_vec(), [commit("c2")]);
    assert_eq!(named.declared(&reference("DEC-9")), None);
    // What the caller named is declared by no commit.
    let flag = Named::Flag(NonEmptyVec::from_vec(refs(&["REQ-4"])).unwrap());
    assert_eq!(flag.declared(&reference("REQ-4")), None);
}
