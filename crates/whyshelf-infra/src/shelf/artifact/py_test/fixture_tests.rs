//! Tests of the order of the classes a class is built on (C3).

use std::collections::HashMap;

use whyshelf_core::domain::location::RelPath;

use super::super::index::{Index, UnitKind};
use super::super::lex::lex;
use super::*;

/// The classes of the module level of `src`, as nodes of the file `t.py`, in the order
/// of the file.
fn classes(src: &str) -> Vec<Node> {
    let tokens = lex(src).unwrap();
    let index = Index::of(&tokens);
    let file: RelPath = "t.py".parse().unwrap();
    index
        .units(0)
        .iter()
        .filter_map(|unit| match unit.kind {
            UnitKind::Class { at, .. } => Some(Node::Class {
                file: file.clone(),
                at,
            }),
            UnitKind::Def { .. } => None,
        })
        .collect()
}

#[test]
fn the_order_of_a_diamond_is_python_s() {
    let nodes = classes(
        "class A:\n    pass\n\n\nclass B:\n    pass\n\n\nclass C:\n    pass\n\n\nclass D:\n    pass\n",
    );
    let [a, b, c, d] = [&nodes[0], &nodes[1], &nodes[2], &nodes[3]];
    // A(B, C), B(D), C(D): A, B, C, D.
    let bases = HashMap::from([
        (a.clone(), vec![b.clone(), c.clone()]),
        (b.clone(), vec![d.clone()]),
        (c.clone(), vec![d.clone()]),
        (d.clone(), vec![]),
    ]);
    assert_eq!(
        c3(a, &bases),
        Ok(vec![a.clone(), b.clone(), c.clone(), d.clone()])
    );
}

#[test]
fn a_class_whose_bases_have_no_order_or_come_back_to_it_is_told() {
    let nodes = classes("class A:\n    pass\n\n\nclass B:\n    pass\n\n\nclass X:\n    pass\n");
    let [a, b, x] = [&nodes[0], &nodes[1], &nodes[2]];
    // X(A, B), B(A): no order.
    let bases = HashMap::from([
        (x.clone(), vec![a.clone(), b.clone()]),
        (b.clone(), vec![a.clone()]),
        (a.clone(), vec![]),
    ]);
    assert_eq!(c3(x, &bases), Err(x.clone()));
    // A(B), B(A): it comes back.
    let cycle = HashMap::from([(a.clone(), vec![b.clone()]), (b.clone(), vec![a.clone()])]);
    assert!(c3(a, &cycle).is_err());
}

#[test]
fn the_trusted_bases_of_unittest_are_ordered_as_unittest_builds_them() {
    let nodes = classes("class T:\n    pass\n\n\nclass Mixin:\n    pass\n");
    let [t, mixin] = [&nodes[0], &nodes[1]];
    let asynchronous = trusted("unittest.IsolatedAsyncioTestCase");
    let case = trusted("unittest.TestCase");
    // T(IsolatedAsyncioTestCase, Mixin), Mixin(TestCase): Python's order.
    let bases = HashMap::from([
        (t.clone(), vec![asynchronous.clone(), mixin.clone()]),
        (mixin.clone(), vec![case.clone()]),
        (
            asynchronous.clone(),
            trusted_bases("unittest.IsolatedAsyncioTestCase"),
        ),
        (case.clone(), trusted_bases("unittest.TestCase")),
    ]);
    assert_eq!(
        c3(t, &bases),
        Ok(vec![t.clone(), asynchronous, mixin.clone(), case])
    );
}

#[test]
fn a_class_outside_the_project_ends_its_line() {
    let nodes = classes("class A:\n    pass\n");
    let a = &nodes[0];
    let outside = Node::Outside(vec!["unittest".to_owned()]);
    let bases = HashMap::from([(a.clone(), vec![outside.clone()])]);
    assert_eq!(c3(a, &bases), Ok(vec![a.clone(), outside]));
}
