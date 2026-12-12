//! The map of a declaration holds its vocabularies.

use super::fixtures_tests::spaces;
use super::map::ShelfMap;
use super::schema::{BuiltinPresets, Schema, ShelfDecl, VocabularyDecl};
use super::tags_fixtures_tests::tagged_decls;

fn vocabulary(name: &str, words: &[&str]) -> VocabularyDecl {
    VocabularyDecl {
        name: name.to_owned(),
        words: words.iter().map(|word| (*word).to_owned()).collect(),
    }
}

#[test]
fn the_map_holds_the_vocabularies_in_the_order_declared() {
    // `topics` is declared before `areas`, so the map keeps that order and not the
    // one of the names; the words of each are those of the set, not as written.
    let decl = ShelfDecl {
        vocabularies: vec![
            vocabulary("topics", &["release", "gate", "ledger"]),
            vocabulary("areas", &["web", "cli"]),
        ],
        ..ShelfDecl::of_books(tagged_decls())
    };
    let schema = Schema::declared(
        decl,
        &BuiltinPresets::new(),
        &spaces(),
        &Default::default(),
        &Default::default(),
    )
    .unwrap();
    let map = ShelfMap::of(&schema);
    let listed: Vec<(&str, Vec<&str>)> = map
        .vocabularies
        .iter()
        .map(|vocabulary| {
            (
                vocabulary.name().as_str(),
                vocabulary
                    .words()
                    .iter()
                    .map(|word| word.as_str())
                    .collect(),
            )
        })
        .collect();
    assert_eq!(
        listed,
        [
            ("topics", vec!["gate", "ledger", "release"]),
            ("areas", vec!["cli", "web"]),
        ]
    );
}
