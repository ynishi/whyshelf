//! The meanings a link to artifacts takes: `ArtifactPropagation::of` is the one
//! judgement of them, and `ArtifactPropagation::ALL`, which the schema of the
//! declaration and the problems that refuse `replaces` list their words from, is what it
//! takes. The problems' texts are written out here, as literals, so that a change of
//! them is a change of this test.

use super::{ArtifactPropagation, EntryName, Propagation, SchemaProblem};

#[test]
fn the_meanings_of_a_link_to_artifacts_are_those_its_reader_takes_in_their_order() {
    // Every meaning there is, through the one judgement, in the order of its table.
    let taken: Vec<ArtifactPropagation> = Propagation::ALL
        .into_iter()
        .filter_map(ArtifactPropagation::of)
        .collect();
    assert_eq!(taken, ArtifactPropagation::ALL);
    for propagation in Propagation::ALL {
        match ArtifactPropagation::of(propagation) {
            Some(read) => assert_eq!(read.propagation(), propagation),
            None => assert_eq!(propagation, Propagation::Replaces),
        }
    }
    for meaning in ArtifactPropagation::ALL {
        assert_eq!(
            ArtifactPropagation::of(meaning.propagation()),
            Some(meaning)
        );
        assert_eq!(meaning.word(), meaning.propagation().word());
    }
}

#[test]
fn the_problems_that_refuse_replaces_say_the_words_of_the_meanings_an_artifact_takes() {
    assert_eq!(ArtifactPropagation::in_words(), "depends or informs");
    let link = SchemaProblem::ArtifactReplaces {
        book: "decision".to_owned(),
        link: EntryName::new("code").unwrap(),
    };
    assert_eq!(
        link.to_string(),
        "book `decision`: the link `code` points at artifacts, so it depends or informs and does not replace"
    );
    let preset = SchemaProblem::PresetReplaces {
        preset: "p".to_owned(),
    };
    assert_eq!(
        preset.to_string(),
        "the preset `p` means `replaces`, and a preset of links to artifacts depends or informs"
    );
}
