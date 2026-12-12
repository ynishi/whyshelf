//! The registry of the adapters of a project: the list the dispatch of the core
//! ([`Spaces`]) hands each ask to, by the number of an adapter.
//!
//! It holds no rule and names no space: each adapter names its own space and presets
//! ([`SpaceAdapter`]), and the dispatch keys them, refuses two of one space, and
//! answers for a space with none. What is here is the list and the two matches that
//! hand an ask to the adapter at a number, whatever its type. An adapter is added by
//! a variant of [`Adapter`], an arm of each match, a variant of [`SpacesError`], and a
//! place in [`Registry::of_tree`], the one list of the adapters of a project.
//!
//! The spaces of the formats of [`part`](super::part) are not listed by hand: the list
//! walks the table of the formats, and a format that is read has its adapter chosen by
//! a match that names every one, so a format moved from kept to read is refused by the
//! compiler until its adapter is written. The spaces of the formats only kept are told
//! to the dispatch as reserved ([`SpaceRegistry::reserved`]).
//!
//! [`Spaces`]: whyshelf_core::app::shelf::Spaces
//! [`SpaceAdapter`]: whyshelf_core::app::shelf::SpaceAdapter

use std::path::PathBuf;

use whyshelf_core::app::shelf::{AsyncVisit, ReservedText, SpaceRegistry, Visit};
use whyshelf_core::domain::error::ValueError;

use super::super::state::ProjectTree;
use super::file::{ArtifactError, FileSpace};
use super::js_test::{JsTestError, JsTestSpace};
use super::md_section::{MdSectionError, MdSectionSpace};
use super::part::{self, PartFormat, ReadFormat};
use super::py_test::{PyTestError, PyTestSpace};
use super::rust_item::{RustItemError, RustItemSpace};
use super::rust_test::{RustTestError, RustTestSpace};

/// One adapter of a space.
#[derive(Debug, Clone)]
pub enum Adapter {
    /// The files of the project ([`file`](mod@super::file)).
    File(FileSpace),
    /// The items of the Rust crates of the project ([`rust_item`](super::rust_item)).
    RustItem(RustItemSpace),
    /// The test functions of the Rust source of the project
    /// ([`rust_test`](super::rust_test)).
    RustTest(RustTestSpace),
    /// The tests of the JavaScript and TypeScript source of the project
    /// ([`js_test`](super::js_test)).
    JsTest(JsTestSpace),
    /// The tests of the Python source of the project ([`py_test`](super::py_test)).
    PyTest(PyTestSpace),
    /// The sections of the Markdown files of the project
    /// ([`md_section`](super::md_section)).
    MdSection(MdSectionSpace),
}

impl Adapter {
    /// The answer of this adapter to an ask with no I/O.
    fn visit<V: Visit<SpacesError>>(&self, visit: V) -> V::Output {
        match self {
            Self::File(files) => visit.visit(files),
            Self::RustItem(items) => visit.visit(items),
            Self::RustTest(tests) => visit.visit(tests),
            Self::JsTest(tests) => visit.visit(tests),
            Self::PyTest(tests) => visit.visit(tests),
            Self::MdSection(sections) => visit.visit(sections),
        }
    }

    /// The answer of this adapter to an ask that reads.
    async fn visit_async<V: AsyncVisit<SpacesError>>(&self, visit: V) -> V::Output {
        match self {
            Self::File(files) => visit.visit(files).await,
            Self::RustItem(items) => visit.visit(items).await,
            Self::RustTest(tests) => visit.visit(tests).await,
            Self::JsTest(tests) => visit.visit(tests).await,
            Self::PyTest(tests) => visit.visit(tests).await,
            Self::MdSection(sections) => visit.visit(sections).await,
        }
    }
}

/// Why an adapter could not do its work.
#[derive(Debug, thiserror::Error)]
pub enum SpacesError {
    /// The adapter of the space `file`.
    #[error(transparent)]
    File(#[from] ArtifactError),
    /// The adapter of the space `rust-item`.
    #[error(transparent)]
    RustItem(#[from] RustItemError),
    /// The adapter of the space `rust-test`.
    #[error(transparent)]
    RustTest(#[from] RustTestError),
    /// The adapter of the space `js-test`.
    #[error(transparent)]
    JsTest(#[from] JsTestError),
    /// The adapter of the space `py-test`.
    #[error(transparent)]
    PyTest(#[from] PyTestError),
    /// The adapter of the space of the sections of a Markdown file.
    #[error(transparent)]
    MdSection(#[from] MdSectionError),
    /// The domain refused a reason the dispatch gave (a bug if it ever happens: the
    /// reason is never blank).
    #[error("the domain refused a reason of the artifact source")]
    Reason(#[from] ValueError),
}

/// The adapters, in a list.
#[derive(Debug, Clone, Default)]
pub struct Registry {
    adapters: Vec<Adapter>,
}

impl Registry {
    /// The adapters of a project whose files `tree` reads, at `root`: the files under
    /// it, the items of its Rust crates (their docs under `cargo_target_dir` when it
    /// is declared), the test functions of its Rust source, the tests of its
    /// JavaScript and TypeScript source, the tests of its Python source, and then one
    /// for each format of the table of [`part`](super::part) that is read. The one
    /// place the adapters are listed: the composition root and the docs lists both
    /// take them from here.
    ///
    /// The first five are listed by hand, as they always were. The adapters of the
    /// formats of the table are not: the table is walked, and each format that is read
    /// has its adapter chosen by `part_adapter`, a match that names every format with no
    /// arm for the rest. That is not an adapter made from a row of the table: what each
    /// adapter is (its type, its reading) is still written by hand, and only which of
    /// them are listed follows from the table.
    pub fn of_tree(tree: ProjectTree, root: PathBuf, cargo_target_dir: Option<PathBuf>) -> Self {
        let mut adapters = vec![
            Adapter::File(FileSpace::on(tree.clone(), root)),
            Adapter::RustItem(RustItemSpace::on(tree.clone(), cargo_target_dir)),
            Adapter::RustTest(RustTestSpace::on(tree.clone())),
            Adapter::JsTest(JsTestSpace::on(tree.clone())),
            Adapter::PyTest(PyTestSpace::on(tree.clone())),
        ];
        adapters.extend(PartFormat::ALL.iter().filter_map(|format| match format {
            PartFormat::Read(read) => Some(part_adapter(*read, &tree)),
            PartFormat::Reserved(_) => None,
        }));
        Self { adapters }
    }

    /// `adapter` alone: for the tests of an adapter, which ask it through the
    /// dispatch as a project does.
    #[cfg(test)]
    pub(super) fn of_one(adapter: Adapter) -> Self {
        Self {
            adapters: vec![adapter],
        }
    }
}

/// The adapter of a format that is read, over the files `tree` reads: a match that names
/// every format, with no arm for the rest, so that a format moved from the formats kept
/// to the formats read in the table is refused here until its adapter is written.
fn part_adapter(format: ReadFormat, tree: &ProjectTree) -> Adapter {
    match format {
        ReadFormat::Markdown => Adapter::MdSection(MdSectionSpace::on(tree.clone())),
    }
}

impl SpaceRegistry for Registry {
    type Error = SpacesError;

    /// The spaces of the formats kept for later, from the table of the formats.
    fn reserved(&self) -> Vec<ReservedText> {
        part::reserved()
    }

    fn visit<V: Visit<SpacesError>>(&self, at: usize, visit: V) -> Option<V::Output> {
        self.adapters.get(at).map(|adapter| adapter.visit(visit))
    }

    async fn visit_async<V: AsyncVisit<SpacesError>>(
        &self,
        at: usize,
        visit: V,
    ) -> Option<V::Output> {
        match self.adapters.get(at) {
            Some(adapter) => Some(adapter.visit_async(visit).await),
            None => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    // arch-lint: allow(ports-by-the-dispatch) reason="the test asks the dispatch through the port it answers, and implements none"
    use whyshelf_core::app::shelf::{ArtifactSource, Side, Spaces};
    use whyshelf_core::domain::nonempty::NonBlank;
    use whyshelf_core::domain::shelf::artifact::{
        ArtifactAsks, ArtifactKey, ArtifactName, Comparison, Space, VouchedSpaces,
    };
    use whyshelf_core::domain::shelf::ledger::PATH_ONLY_SPACE;

    use super::super::super::state::files::FileStates;
    use super::super::part::MARKDOWN;
    use super::super::{file, js_test, md_section, py_test, rust_item, rust_test};
    use super::*;

    fn space(text: &str) -> Space {
        Space::new(text).unwrap()
    }

    fn name(text: &str) -> ArtifactName {
        ArtifactName::new(text).unwrap()
    }

    /// The adapters of a project at `root`, as the composition root lists them.
    fn of_tree(root: &std::path::Path) -> Spaces<Registry> {
        Spaces::new(Registry::of_tree(
            ProjectTree::files(FileStates::new(root.to_path_buf())),
            root.to_path_buf(),
            None,
        ))
        .unwrap()
    }

    #[test]
    fn the_adapters_of_a_project_name_their_spaces_and_presets() {
        let source = of_tree(std::path::Path::new("."));
        assert_eq!(
            source.spaces().offered(),
            &BTreeSet::from([
                space("file"),
                space("js-test"),
                space(MARKDOWN.space()),
                space("py-test"),
                space("rust-item"),
                space("rust-test")
            ])
        );
        let mut presets = file::presets();
        presets.extend(rust_item::presets());
        presets.extend(rust_test::presets());
        presets.extend(js_test::presets());
        presets.extend(py_test::presets());
        presets.extend(md_section::presets());
        assert_eq!(source.presets(), presets);
    }

    #[test]
    fn the_spaces_of_the_formats_kept_are_told_to_the_dispatch_as_reserved() {
        let source = of_tree(std::path::Path::new("."));
        let known = source.spaces();
        let kept: Vec<(&str, &str)> = known
            .reserved()
            .map(|(space, held_for)| (space.as_str(), held_for.as_str()))
            .collect();
        let told: Vec<(&str, String)> = part::reserved()
            .into_iter()
            .map(|text| (text.space, NonBlank::from(text.held_for).into_string()))
            .collect();
        assert_eq!(kept.len(), told.len());
        for (space, held_for) in &told {
            assert!(kept.contains(&(*space, held_for.as_str())), "{space}");
        }
        // A space kept is not one offered.
        assert!(
            known
                .reserved()
                .all(|(space, _)| !known.offered().contains(space))
        );
    }

    #[tokio::test]
    async fn each_space_is_resolved_by_its_own_adapter() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::write(dir.path().join("a.rs"), "one\n")
            .await
            .unwrap();
        let source = of_tree(dir.path());
        let mut asks = ArtifactAsks::new();
        asks.ask(space("file"), name("a.rs"), Comparison::Bytes);
        asks.ask(space("rust-test"), name("a.rs"), Comparison::Bytes);
        let none = VouchedSpaces::none();
        let found = source
            .resolve(Side::After, &asks, &none)
            .await
            .unwrap()
            .answer;
        assert!(
            found
                .get(&space("file"), &name("a.rs"))
                .is_some_and(|reading| reading.is_present())
        );
        // The same text in another space is another artifact, read by that space's
        // adapter: no test is named.
        assert!(
            found
                .get(&space("rust-test"), &name("a.rs"))
                .is_some_and(|reading| reading.not_a_name_why().is_some())
        );
        let key = ArtifactKey::new(space("file"), name("a.rs"));
        assert_eq!(
            source
                .current(Side::After, &key, &none)
                .await
                .unwrap()
                .as_deref(),
            Some(&b"one\n"[..])
        );
    }

    #[test]
    fn a_record_written_before_spaces_names_a_space_the_files_answer_for() {
        let source = of_tree(std::path::Path::new("."));
        let old = Space::new(PATH_ONLY_SPACE).unwrap();
        assert!(source.spaces().offered().contains(&old));
    }
}
