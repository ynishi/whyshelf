//! Tests of `[check]`: a table that says nothing keeps the default `warn`, each word
//! of a strength is read, and a word that is none is a problem of the declaration that
//! says where it was written and keeps the default.

use super::*;

fn read(word: Option<&str>) -> (CheckRules, Vec<SchemaProblem>) {
    let mut problems = Vec::new();
    let rules = CheckRules::read(
        &CheckDecl {
            absent: word.map(str::to_owned),
        },
        &mut problems,
    );
    (rules, problems)
}

#[test]
fn a_table_that_says_nothing_keeps_the_default_warn() {
    assert_eq!(read(None), (CheckRules::default(), Vec::new()));
    assert_eq!(CheckRules::default().absent(), FaultSeverity::Warn);
}

#[test]
fn each_word_of_a_strength_is_read() {
    assert_eq!(read(Some("warn")).0.absent(), FaultSeverity::Warn);
    assert_eq!(read(Some("error")).0.absent(), FaultSeverity::Error);
    assert!(read(Some("error")).1.is_empty());
}

#[test]
fn a_word_that_is_no_strength_is_a_problem_and_keeps_the_default() {
    let (rules, problems) = read(Some("fatal"));
    assert_eq!(rules.absent(), FaultSeverity::Warn);
    assert_eq!(
        problems,
        [SchemaProblem::UnknownWord {
            at: WordAt::Check {
                notice: CheckedNotice::Absent
            },
            word: "fatal".to_owned(),
            of: WordOf::Strength,
        }]
    );
    assert_eq!(
        problems[0].to_string(),
        "`[check]`: the strength of `absent` is \"fatal\", and it takes one of \"warn\", \"error\""
    );
}
