//! What the tests of the adapters that read the documents share: the ranges a listing is
//! given (the core makes them from a declaration only) and the readings they give back
//! as one list.

use std::collections::BTreeSet;

use whyshelf_core::domain::shelf::build::{DocReading, NamedRange, RangeReading};
use whyshelf_core::domain::shelf::schema::{BookSchemaDecl, KeyPatternDecl, Schema};

/// The ranges of one book (`b0`, `b1`, ...) for each of these directories, with the
/// default range, as the declaration of them makes them.
pub(super) fn named(dirs: &[&str]) -> Vec<NamedRange> {
    let decls = dirs
        .iter()
        .enumerate()
        .map(|(i, dir)| BookSchemaDecl {
            name: format!("b{i}"),
            dir: (*dir).to_owned(),
            scope: Default::default(),
            key: KeyPatternDecl::slug(),
            description: None,
            fields: Vec::new(),
            links: Vec::new(),
        })
        .collect();
    Schema::validate(decls, &BTreeSet::new())
        .expect("a sound declaration")
        .ranges()
}

/// The range of the one directory `dir`.
pub(super) fn one(dir: &str) -> NamedRange {
    named(&[dir]).remove(0)
}

/// Every reading the ranges list, in order: a directory that is not there has none.
pub(super) fn flat(found: Vec<RangeReading>) -> Vec<DocReading> {
    found
        .iter()
        .flat_map(|range| range.readings().iter().cloned())
        .collect()
}
