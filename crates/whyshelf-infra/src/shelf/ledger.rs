//! The ledger: one record per file, `.whyshelf/ledger/<id>.json`.
//!
//! One file per record, named by the record's own identity, so that two branches
//! that each judge add two files and merge without a conflict. A record is never
//! changed: a write creates a new file and fails when the name is taken, and a
//! decision or a declaration is withdrawn by a revocation, which is a record of its
//! own. A record is written as any new file of the project is (`create_new`): whole,
//! or removed when its write fails; it is put on disk by the run that wrote it, with
//! the other files of the run, and not one by one.
//!
//! JSON is the wire form and nothing more. A record is written from its canonical
//! form ([`Record::to_canon`]) and read back into one ([`Record::from_canon`]); the
//! hash of a record is the hash of that form, so the order of the keys, the spaces
//! and the escapes of a file change nothing.
//!
//! ```text
//!   Record --to_canon--> Canon --json--> <id>.json
//!   <id>.json --json--> Canon --from_canon--> Record   (or an UnreadableRecord)
//! ```

mod append;
mod read;

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::Value;
use whyshelf_core::app::shelf::UnreadableWhy;
use whyshelf_core::domain::canon::Canon;
use whyshelf_core::domain::error::ValueError;
use whyshelf_core::domain::location::RelPath;
use whyshelf_core::domain::shelf::ledger::Record;

use super::state::files::FileStates;
use super::state::{ProjectTree, StateError};

/// Why the ledger could not be read or written.
#[derive(Debug, thiserror::Error)]
pub enum LedgerError {
    /// The directory or a file could not be used.
    #[error("cannot use {}", .path.display())]
    Io {
        /// The path.
        path: PathBuf,
        /// The operating system's error.
        #[source]
        source: io::Error,
    },
    /// A step of writing a record's file failed: what it was, with the path and what
    /// became of the file it made (removed, as a write that fails leaves no part of a
    /// record).
    #[error("cannot {step}")]
    Write {
        /// The step, with its path.
        step: String,
        /// The operating system's error.
        #[source]
        source: io::Error,
    },
    /// A record with this identity is already there. Records are never replaced.
    #[error("{} is already there: a record is never replaced", .path.display())]
    Taken {
        /// The file.
        path: PathBuf,
    },
    /// A file of the ledger has a name that is not a path of the project (not
    /// UTF-8, or a name a relative path refuses), so it cannot be reported by name
    /// as a file that is no record. The read stops and says so, rather than skip a
    /// file that may hold a decision.
    #[error("{} has a name that is not a relative path", .path.display())]
    Name {
        /// The path.
        path: PathBuf,
        /// Why the domain refused it, when it was the domain.
        #[source]
        source: Option<ValueError>,
    },
    /// A record's canonical form has no JSON form (a bug of this program).
    #[error("a record could not be written as JSON")]
    Json(#[source] serde_json::Error),
    /// What is at the directory or a record file cannot be told by the state of the
    /// project (a kind of file that is neither a file, a directory nor a link), and is
    /// not read. The read stops and says so, rather than skip what may hold a decision.
    #[error("cannot tell what {} is: {why}", .path.display())]
    Untold {
        /// The path.
        path: PathBuf,
        /// Why, as the state said it.
        why: String,
    },
    /// The state of the project could not be read at the side asked.
    #[error(transparent)]
    State(#[from] StateError),
}

/// Why a JSON value has no canonical form.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum NotCanon {
    /// A number that is not a whole number of 64 bits.
    #[error("{number} is not a whole number of 64 bits")]
    Float {
        /// The number as the JSON wrote it.
        number: serde_json::Number,
    },
}

/// The ledger in a directory of JSON files: read ([`LedgerRead`], in
/// `ledger/read.rs`), and a record added ([`LedgerAppend`], in `ledger/append.rs`).
///
/// [`LedgerRead`]: whyshelf_core::app::shelf::LedgerRead
/// [`LedgerAppend`]: whyshelf_core::app::shelf::LedgerAppend
#[derive(Debug, Clone)]
pub struct JsonLedger {
    dir: PathBuf,
    /// The directory as the project names it (`.whyshelf/ledger`): the path of
    /// every file of the ledger, a record or not, is made from it.
    rel: RelPath,
    /// The tree of the project the records are read from, under `rel`.
    state: ProjectTree,
}

impl JsonLedger {
    /// The ledger of the project at `root`, in the directory the project names `rel`
    /// (`<whyshelf_dir>/ledger`), read at one side (the root as it is): records are
    /// read from it and added to it, under that root, and the paths
    /// [`LedgerAppend::append`](whyshelf_core::app::shelf::LedgerAppend::append) gives
    /// are from it.
    pub fn new(root: &Path, rel: RelPath) -> Self {
        let tree = ProjectTree::files(FileStates::new(root.to_path_buf()));
        Self::on(tree, root.to_path_buf(), rel)
    }

    /// The ledger the project `state` reads names `rel`; records are added under
    /// `root`.
    pub fn on(state: ProjectTree, root: PathBuf, rel: RelPath) -> Self {
        Self {
            dir: root.join(rel.as_str()),
            rel,
            state,
        }
    }

    /// The path of the file of `record`: `<rel>/<id>.json`.
    fn file_of(&self, record: &Record) -> Result<RelPath, ValueError> {
        record_file(Some(&self.rel), record.id())
    }

    /// The directory.
    pub fn dir(&self) -> &Path {
        &self.dir
    }
}

/// The file of the record of identity `id` in the ledger whose directory the project
/// names `dir` (none: the top of the tree): `<dir>/<id>.json`, the one name a record's
/// file is given (and that a record's place is asked about before one is written).
pub(crate) fn record_file(
    dir: Option<&RelPath>,
    id: impl std::fmt::Display,
) -> Result<RelPath, ValueError> {
    match dir {
        Some(dir) => format!("{dir}/{id}.json").parse(),
        None => format!("{id}.json").parse(),
    }
}

/// Whether an entry of the ledger's directory names a record: its extension is
/// `json`. Only the entries of the directory itself are records, not what is under a
/// directory in it.
pub(crate) fn is_record(name: &str) -> bool {
    Path::new(name).extension().is_some_and(|e| e == "json")
}

/// The record a file's bytes hold.
pub fn decode(bytes: &[u8]) -> Result<Record, UnreadableWhy> {
    let text = std::str::from_utf8(bytes).map_err(|_| UnreadableWhy::NotText)?;
    let value: Value = serde_json::from_str(text).map_err(|e| UnreadableWhy::NotJson {
        detail: e.to_string(),
    })?;
    let canon = from_json(value).map_err(|NotCanon::Float { number }| UnreadableWhy::NotWhole {
        number: number.to_string(),
    })?;
    Record::from_canon(&canon).map_err(UnreadableWhy::from)
}

/// The JSON form of a canonical value.
pub fn to_json(canon: &Canon) -> Value {
    match canon {
        Canon::Null => Value::Null,
        Canon::Bool(b) => Value::Bool(*b),
        Canon::Int(n) => Value::from(*n),
        Canon::Str(s) => Value::String(s.clone()),
        Canon::List(items) => Value::Array(items.iter().map(to_json).collect()),
        Canon::Map(map) => {
            Value::Object(map.iter().map(|(k, v)| (k.clone(), to_json(v))).collect())
        }
    }
}

/// The canonical value a JSON value is the form of. A number that is not a whole
/// number of 64 bits has none.
pub fn from_json(value: Value) -> Result<Canon, NotCanon> {
    Ok(match value {
        Value::Null => Canon::Null,
        Value::Bool(b) => Canon::Bool(b),
        Value::Number(n) => Canon::Int(n.as_i64().ok_or(NotCanon::Float { number: n })?),
        Value::String(s) => Canon::Str(s),
        Value::Array(items) => {
            Canon::List(items.into_iter().map(from_json).collect::<Result<_, _>>()?)
        }
        Value::Object(map) => Canon::Map(
            map.into_iter()
                .map(|(k, v)| from_json(v).map(|v| (k, v)))
                .collect::<Result<BTreeMap<_, _>, _>>()?,
        ),
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use uuid::Uuid;
    use whyshelf_core::app::shelf::{LedgerAppend, LedgerRead, Side};
    use whyshelf_core::domain::actor::{Actor, Attribution};
    use whyshelf_core::domain::id::EntityId;
    use whyshelf_core::domain::nonempty::{NonBlank, NonEmptySet};
    use whyshelf_core::domain::shelf::ledger::{
        Admit, AdmittedRecord, JudgedAt, JudgementId, Ledger, Revocation,
    };

    use super::*;

    /// `record`, admitted as a project that declares no rule admits it.
    fn admitted(record: &Record) -> AdmittedRecord {
        Ledger::build(Vec::new(), &Admit::unruled())
            .accept(record.clone())
            .unwrap()
    }

    fn jid(n: u128) -> JudgementId {
        let bits = (n & 0x0fff_ffff_ffff_ffff) | (0x7u128 << 76) | (0b10u128 << 62);
        JudgementId::new(EntityId::new(Uuid::from_u128(bits)).unwrap())
    }

    fn revocation() -> Record {
        Record::Revocation(Revocation::new(
            jid(2),
            NonEmptySet::from_set(BTreeSet::from([jid(1)])).unwrap(),
            Attribution::one(Actor::new("ana").unwrap()),
            JudgedAt::new(1_700_000_000_000),
            NonBlank::new("wrong file").unwrap(),
        ))
    }

    /// The ledger of a project at `root`, as the project names it.
    fn ledger_in(root: &Path) -> JsonLedger {
        JsonLedger::new(root, ".whyshelf/ledger".parse().unwrap())
    }

    /// The ledger in `dir`, which the project above it names `.whyshelf/ledger`.
    fn ledger_at(dir: PathBuf) -> JsonLedger {
        ledger_in(dir.ancestors().nth(2).unwrap())
    }

    #[tokio::test]
    async fn a_record_is_written_once_and_read_back_the_same() {
        let root = tempfile::tempdir().unwrap();
        let ledger = ledger_in(root.path());
        assert!(ledger.read(Side::After).await.unwrap().records.is_empty());
        assert!(!ledger.dir().exists(), "a read creates nothing");

        let record = revocation();
        let file = ledger.append(&admitted(&record)).await.unwrap();
        assert_eq!(file, ledger.path_of(&record));
        assert_eq!(file.as_str(), format!(".whyshelf/ledger/{}.json", jid(2)));
        assert!(root.path().join(file.as_str()).is_file());
        assert!(matches!(
            ledger.append(&admitted(&record)).await,
            Err(LedgerError::Taken { .. })
        ));
        let read = ledger.read(Side::After).await.unwrap();
        assert_eq!(read.records, vec![record]);
        assert!(read.unreadable.is_empty());
    }

    #[tokio::test]
    async fn a_record_that_is_taken_is_left_as_it_was() {
        let root = tempfile::tempdir().unwrap();
        let ledger = ledger_in(root.path());
        let record = revocation();
        let file = root.path().join(ledger.path_of(&record).as_str());
        tokio::fs::create_dir_all(file.parent().unwrap())
            .await
            .unwrap();
        tokio::fs::write(&file, b"theirs").await.unwrap();
        let Err(LedgerError::Taken { path }) = ledger.append(&admitted(&record)).await else {
            panic!("the record is taken");
        };
        assert_eq!(path, file);
        assert_eq!(tokio::fs::read(&file).await.unwrap(), b"theirs");
    }

    /// The bytes of a file of the ledger that is no record, kept as a directory keeps
    /// them: their digest.
    fn hashed(bytes: &[u8]) -> whyshelf_core::domain::shelf::stored::StoredAt {
        use whyshelf_core::domain::hash::{ContentHash, HashKind};
        use whyshelf_core::domain::shelf::stored::{StoredAt, StoredContent};
        StoredAt::Content(StoredContent::Hashed(ContentHash::of_bytes(
            HashKind::ShelfFileBytes,
            bytes,
        )))
    }

    #[tokio::test]
    async fn each_record_read_names_its_file_and_a_file_that_is_none_its_content() {
        let root = tempfile::tempdir().unwrap();
        let ledger = ledger_in(root.path());
        let record = revocation();
        let file = ledger.append(&admitted(&record)).await.unwrap();
        tokio::fs::write(ledger.dir().join("broken.json"), b"broken")
            .await
            .unwrap();
        let read = ledger.read(Side::After).await.unwrap();
        assert_eq!(
            read.files
                .get(record.id(), record.hash())
                .map(|files| files.iter().cloned().collect::<Vec<_>>()),
            Some(vec![file])
        );
        let [broken] = read.unreadable.as_slice() else {
            panic!("{:?}", read.unreadable);
        };
        assert_eq!(broken.stored, hashed(b"broken"));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_file_that_is_none_read_through_a_link_is_told_so() {
        use whyshelf_core::domain::shelf::stored::StoredAt;
        let root = tempfile::tempdir().unwrap();
        let ledger = ledger_in(root.path());
        tokio::fs::create_dir_all(ledger.dir()).await.unwrap();
        tokio::fs::write(root.path().join("elsewhere.json"), b"broken")
            .await
            .unwrap();
        tokio::fs::symlink("../../elsewhere.json", ledger.dir().join("linked.json"))
            .await
            .unwrap();
        let read = ledger.read(Side::After).await.unwrap();
        let [linked] = read.unreadable.as_slice() else {
            panic!("{:?}", read.unreadable);
        };
        assert_eq!(linked.stored, StoredAt::ThroughLink);
    }

    #[tokio::test]
    async fn a_file_that_is_none_in_a_commit_is_kept_as_the_name_of_its_blob() {
        use super::super::sharing_tests::{git_runs, isolated_git};
        use super::super::state::git::GitStates;
        use super::super::state::{GitAfter, ProjectTree};
        use whyshelf_core::domain::shelf::stored::{StoredAt, StoredContent, StoredName};
        if !git_runs().await {
            return;
        }
        let iso = isolated_git().await;
        iso.init().await;
        iso.write(".whyshelf/ledger/broken.json", "broken\n").await;
        iso.run(&iso.root, &["add", "-A"]).await;
        iso.run(&iso.root, &["commit", "-q", "-m", "broken"]).await;
        let blob = iso
            .run(
                &iso.root,
                &["rev-parse", "HEAD:.whyshelf/ledger/broken.json"],
            )
            .await
            .trim()
            .to_owned();
        let states = GitStates::open(
            iso.root.clone(),
            "HEAD",
            &GitAfter::Commit("HEAD".to_owned()),
        )
        .await
        .unwrap();
        let ledger = JsonLedger::on(
            ProjectTree::git(states),
            iso.root.clone(),
            ".whyshelf/ledger".parse().unwrap(),
        );
        let read = ledger.read(Side::Before).await.unwrap();
        let [broken] = read.unreadable.as_slice() else {
            panic!("{:?}", read.unreadable);
        };
        assert_eq!(
            broken.stored,
            StoredAt::Content(StoredContent::Named(StoredName::from_validated(blob)))
        );
    }

    /// A record whose write fails is the error of the write and leaves no file of it,
    /// and the files beside it stay. (That a write that fails after its file was made
    /// removes that file is the test of `create.rs`, which `append` writes through.)
    #[cfg(unix)]
    #[tokio::test]
    async fn a_record_whose_write_fails_leaves_no_file() {
        use std::os::unix::fs::PermissionsExt;

        let root = tempfile::tempdir().unwrap();
        let ledger = ledger_in(root.path());
        let record = revocation();
        ledger
            .append(&admitted(&revocation_of(5, 1)))
            .await
            .unwrap();
        // A directory that takes no new entry.
        let mut closed = tokio::fs::metadata(ledger.dir())
            .await
            .unwrap()
            .permissions();
        let open = closed.mode();
        closed.set_mode(0o500);
        tokio::fs::set_permissions(ledger.dir(), closed)
            .await
            .unwrap();
        let result = ledger.append(&admitted(&record)).await;
        let mut reopened = tokio::fs::metadata(ledger.dir())
            .await
            .unwrap()
            .permissions();
        reopened.set_mode(open);
        tokio::fs::set_permissions(ledger.dir(), reopened)
            .await
            .unwrap();
        // A user who may write anywhere (root) is not stopped by the mode.
        if result.is_ok() {
            return;
        }
        assert!(matches!(result, Err(LedgerError::Write { .. })));
        assert_eq!(names(ledger.dir()).await, [format!("{}.json", jid(5))]);
    }

    #[test]
    fn the_hash_does_not_depend_on_the_order_of_the_keys() {
        let record = revocation();
        let Value::Object(map) = to_json(&record.to_canon()) else {
            panic!("an object");
        };
        // The text is written by hand with the keys in the reverse order: a JSON map
        // would sort them back when it is written.
        let pairs: Vec<String> = map
            .iter()
            .rev()
            .map(|(key, value)| {
                format!(
                    "{}:{}",
                    serde_json::to_string(key).unwrap(),
                    serde_json::to_string(value).unwrap()
                )
            })
            .collect();
        let reversed = format!("{{{}}}", pairs.join(","));
        let sorted = serde_json::to_string(&Value::Object(map)).unwrap();
        assert_ne!(reversed, sorted, "the keys are in another order");
        let back = decode(reversed.as_bytes()).unwrap();
        assert_eq!(back, record);
        assert_eq!(back.hash(), record.hash());
    }

    #[test]
    fn two_spellings_of_one_text_give_one_record_and_one_hash() {
        // `é` and `é`, `\/` and `/`, are one text in JSON: a record written with
        // either reads back as the same record, with the same hash.
        let record = Record::Revocation(Revocation::new(
            jid(4),
            NonEmptySet::from_set(BTreeSet::from([jid(1)])).unwrap(),
            Attribution::one(Actor::new("ana").unwrap()),
            JudgedAt::new(1_700_000_000_000),
            NonBlank::new("caf\u{e9} a/b").unwrap(),
        ));
        let plain = serde_json::to_string(&to_json(&record.to_canon())).unwrap();
        assert!(plain.contains("café a/b"), "{plain}");
        let escaped = plain.replace("café a/b", "caf\\u00e9 a\\/b");
        assert_ne!(plain, escaped);
        let back = decode(escaped.as_bytes()).unwrap();
        assert_eq!(back, record);
        assert_eq!(back.hash(), record.hash());
    }

    #[test]
    fn a_reason_with_quotes_backslashes_lines_and_accents_reads_back_the_same() {
        let record = Record::Revocation(Revocation::new(
            jid(3),
            NonEmptySet::from_set(BTreeSet::from([jid(1)])).unwrap(),
            Attribution::one(Actor::new("ana").unwrap()),
            JudgedAt::new(1_700_000_000_000),
            NonBlank::new("a \"quoted\" word, a \\ and a / ,\nsecond line\twith é and 日本")
                .unwrap(),
        ));
        let text = serde_json::to_string(&to_json(&record.to_canon())).unwrap();
        let back = decode(text.as_bytes()).unwrap();
        assert_eq!(back, record);
        assert_eq!(back.hash(), record.hash());
    }

    #[tokio::test]
    async fn a_file_that_is_no_record_is_reported_and_not_dropped() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join(".whyshelf/ledger");
        tokio::fs::create_dir_all(&dir).await.unwrap();
        tokio::fs::write(dir.join("x.json"), "{\"v\": 1.5}")
            .await
            .unwrap();
        tokio::fs::write(dir.join("y.json"), "{}").await.unwrap();
        let read = ledger_at(dir).read(Side::After).await.unwrap();
        assert!(read.records.is_empty());
        assert_eq!(read.unreadable.len(), 2);
        assert_eq!(read.unreadable[0].file.as_str(), ".whyshelf/ledger/x.json");
        assert_eq!(
            read.unreadable[0].why,
            UnreadableWhy::NotWhole {
                number: "1.5".to_owned()
            }
        );
        assert!(matches!(
            read.unreadable[1].why,
            UnreadableWhy::NotARecord(_)
        ));
    }

    /// An approval as a file of the first version holds it: no `artifacts`, no
    /// `seen_address`, no `revision`, a pin with no `address`.
    const FIRST_VERSION_APPROVAL: &str = r#"{
  "v": 1,
  "kind": "decision",
  "verb": "approve",
  "id": "00000000-0000-7000-8000-000000000003",
  "subject": "00000000-0000-7000-8000-000000000002",
  "actor": "ana",
  "at": 1700000000000,
  "reason": null,
  "seen": "sha256:2222222222222222222222222222222222222222222222222222222222222222",
  "frame": [
    {
      "link": "grounds",
      "target": "00000000-0000-7000-8000-000000000001",
      "key": {
        "book": "finding",
        "form": { "kind": "prefixed", "prefix": "F", "tail": { "kind": "number", "value": "1" } }
      },
      "hash": "sha256:1111111111111111111111111111111111111111111111111111111111111111"
    }
  ],
  "expires": null
}"#;

    #[test]
    fn a_record_of_the_first_version_reads_back_unchanged() {
        let record = decode(FIRST_VERSION_APPROVAL.as_bytes()).unwrap();
        let original: Value = serde_json::from_str(FIRST_VERSION_APPROVAL).unwrap();
        assert_eq!(to_json(&record.to_canon()), original);
        assert_eq!(
            record.hash(),
            Record::from_canon(&from_json(original).unwrap())
                .unwrap()
                .hash()
        );
    }

    /// Files of this repository's own ledger as they were at the tags v0.1.0 and
    /// v0.2.0, byte for byte but for the actor, one of each kind and form there, the
    /// smallest; each named by its tag and its file under `.whyshelf/ledger`. The same
    /// records, as canonical values, are read by the tests of the ledger of the core.
    const RELEASED_FILES: &[(&str, &str)] = &[
        // v0.1.0, an approval of no frame.
        (
            "v0.1.0 01a1c3ab-b4ed-73a3-b256-57a0410ebfa4.json",
            r##"{
  "actor": "A Maintainer",
  "at": 1794284172507,
  "expires": null,
  "frame": [],
  "id": "01a1c3ab-b4ed-73a3-b256-57a0410ebfa4",
  "kind": "decision",
  "reason": "First decisions of whyshelf's own requirements, kept in the repo.",
  "seen": "sha256:923dcd6d7517e77750bd2d9a4bec0e40b52029d52b169932ec2d9fd5709cf308",
  "subject": "01a1c332-342c-7260-9bfe-75a7d05fe5aa",
  "v": 1,
  "verb": "approve"
}
"##,
        ),
        // v0.1.0, a deprecation.
        (
            "v0.1.0 01a1c568-14a7-7387-b161-181cf26f796d.json",
            r##"{
  "actor": "A Maintainer",
  "at": 1794313294995,
  "id": "01a1c568-14a7-7387-b161-181cf26f796d",
  "kind": "decision",
  "reason": "Split into DEC-34 and DEC-35, one rule each (#30)",
  "seen": "sha256:641f5c05a7e145247080920deb93e9144c6d7f9513cf9f17ba699fd8e3f2ba36",
  "subject": "01a1c4ba-1504-776c-973e-60e3911490da",
  "v": 1,
  "verb": "deprecate"
}
"##,
        ),
        // v0.1.0, the same meaning of a file, named by `path`.
        (
            "v0.1.0 01a1c43e-b621-71b5-a88d-d335a045307b.json",
            r##"{
  "actor": "A Maintainer",
  "at": 1794293806607,
  "from": [
    "sha256:4df59e31254091f5f8586bc0d926dc284a681cf204e473edf08c7547cef56e97"
  ],
  "id": "01a1c43e-b621-71b5-a88d-d335a045307b",
  "kind": "same_meaning",
  "reason": "A match arm of a test helper also names the new kind of record; what the tests check is unchanged",
  "subject": {
    "kind": "artifact",
    "path": "crates/whyshelf-core/src/app/shelf/artifact_tests.rs"
  },
  "to": "sha256:fd77bd033d5b7b6650f844ac08d7207dfed5d7e4eb6f7b0a79d232c5579897cc",
  "v": 1
}
"##,
        ),
        // v0.1.0, an approval that pins a file by `path`.
        (
            "v0.1.0 01a1c4cb-ce2b-7120-99e6-86600c40b747.json",
            r##"{
  "actor": "A Maintainer",
  "artifacts": [
    {
      "address": "fb5d348ec63da10c858dfc33c6613ab174bf2972",
      "compare": {
        "ignore": [
          "//"
        ],
        "kind": "lines"
      },
      "hash": "sha256:8933bae4f557ee88e3bebc58cf33cd0256916b048e0f40a67056055e3cb59b96",
      "link": "tests",
      "path": "crates/whyshelf-core/tests/architecture.rs",
      "state": "present"
    }
  ],
  "at": 1794303051580,
  "expires": null,
  "frame": [
    {
      "address": "5edc41db98e0c4cc578c9cedb438a41761e27bf3",
      "hash": "sha256:d45c66e275347ed5324362e6c7c3dc4fb996d7eff1f733e376cba2412b0d3968",
      "key": {
        "book": "decision",
        "form": {
          "kind": "prefixed",
          "prefix": "DEC",
          "tail": {
            "kind": "number",
            "value": "22"
          }
        }
      },
      "link": "checks",
      "target": "01a1c4ba-155d-70fa-a267-9044c79b42b7"
    }
  ],
  "id": "01a1c4cb-ce2b-7120-99e6-86600c40b747",
  "kind": "decision",
  "reason": "Corrected to what the code does after an independent review of the books; the tests the verifications link were added or extended; just check green",
  "revision": "18e7dd8a358adf08304029589fea61bafcf667d4",
  "seen": "sha256:5500a43d22b6d47a5b328e9a6738b1cbae00244d74520ea548c452b666dc21a0",
  "seen_address": "3a8e55a1f5de7df17e480ead442500bcdfde6e52",
  "subject": "01a1c4ba-1c7a-7445-809d-046cf7ef0267",
  "v": 1,
  "verb": "approve"
}
"##,
        ),
        // v0.1.0, an approval that pins a file by `space` and `name`.
        (
            "v0.1.0 01a1c69a-2680-743e-a25b-1c550c7f2b22.json",
            r##"{
  "actor": "A Maintainer",
  "artifacts": [
    {
      "address": "7c6852bdc83da8ae463d8f1c1ae1c9872182beb0",
      "compare": {
        "ignore": [
          "//"
        ],
        "kind": "lines"
      },
      "hash": "sha256:7592ec6ce2c729c0508a4355a5a396159c848b21baed990911634a7fa34937b2",
      "link": "tests",
      "name": "crates/whyshelf-cli/tests/command_line.rs",
      "space": "file",
      "state": "present"
    }
  ],
  "at": 1794333352480,
  "expires": null,
  "frame": [
    {
      "address": "bac0999d408e1c279c43992dc2812b698e24ee5e",
      "hash": "sha256:44384a821945e1074a5299e54915512c9d2efa8056b2084c043799d3730012e8",
      "key": {
        "book": "decision",
        "form": {
          "kind": "prefixed",
          "prefix": "DEC",
          "tail": {
            "kind": "number",
            "value": "47"
          }
        }
      },
      "link": "checks",
      "target": "01a1c64b-b4b9-723c-b0d7-3a6afd9617d3"
    }
  ],
  "id": "01a1c69a-2680-743e-a25b-1c550c7f2b22",
  "kind": "decision",
  "reason": "Restated for the strength of cover and shared tests changed for #49; checked by a blind review",
  "revision": "18b77b51c1ecaccbefc3eddb6e377e0f88b6862d",
  "seen": "sha256:369627b5475f54d9bd6245ab57dd846c31e7c93140b274895ccd16a21b36e69d",
  "seen_address": "87a623d701aae83ef2376f453517d3817fc402aa",
  "subject": "01a1c64b-b9cd-7146-b41d-df0d32fecbb3",
  "v": 1,
  "verb": "approve"
}
"##,
        ),
        // v0.2.0, an approval of no frame, with a revision and the address of what
        // was seen.
        (
            "v0.2.0 01a210e5-29be-766d-9cc7-60d9c02205c7.json",
            r##"{
  "actor": "A Maintainer",
  "at": 1795579780085,
  "expires": null,
  "frame": [],
  "id": "01a210e5-29be-766d-9cc7-60d9c02205c7",
  "kind": "decision",
  "reason": "#120 stage R, batch over the core domain: the findings of the batch, measured on its branch",
  "revision": "ee3f8544e23d045665d55f4caa525897016356d5",
  "seen": "sha256:c7af556be38585b1d6f750ed5e7f03f1ec7f87da78bb40c7ec8a864fb25f0845",
  "seen_address": "3421f3de0b0c3a0d7a4d602f92b7c68ce4bcd37e",
  "subject": "01a210e4-99ef-744d-8c70-4aa0f9c604e3",
  "v": 1,
  "verb": "approve"
}
"##,
        ),
        // v0.2.0, the same meaning of a file, named by `space` and `name`.
        (
            "v0.2.0 01a1f672-3b74-71c1-a9e4-0b07444af6ba.json",
            r##"{
  "actor": "A Maintainer",
  "at": 1795136043828,
  "from": [
    "sha256:2076f40100fafda92b60cfe104fd9eb545ea8e7c85b92a2d24e183b3545e465d"
  ],
  "id": "01a1f672-3b74-71c1-a9e4-0b07444af6ba",
  "kind": "same_meaning",
  "reason": "The split of #107 moved the answer types of output.rs into child modules unchanged (their fields, order and docs); schemas, versioned, FORMAT_VERSION and the inline test stay in output.rs, byte for byte the same",
  "subject": {
    "kind": "artifact",
    "name": "crates/whyshelf-cli/src/books/output.rs",
    "space": "file"
  },
  "to": "sha256:5d2105fb35ac9ee9a940a6cde1eb7585735ed9111b069c5b650ff2f10e30ce41",
  "v": 1
}
"##,
        ),
        // v0.2.0, an exemption.
        (
            "v0.2.0 01a210e4-3128-734d-8b26-14319701cb75.json",
            r##"{
  "actor": "A Maintainer",
  "at": 1795579714346,
  "book": "verification",
  "id": "01a210e4-3128-734d-8b26-14319701cb75",
  "kind": "exempt",
  "link": "cases",
  "reason": "These source files of the core domain hold no test: rust-test cannot list them whole only for the derive of thiserror's Error, and no verification names them as evidence of their own; the exemption stands only while no test is found in them (DEC-112)",
  "subject": {
    "name": "crates/whyshelf-core/src/domain/error.rs",
    "space": "file"
  },
  "v": 1
}
"##,
        ),
        // v0.2.0, an approval that pins a test of the space `rust-test`, with no
        // comparison and no address.
        (
            "v0.2.0 01a2108b-9867-73b8-8f53-2041101ada8f.json",
            r##"{
  "actor": "A Maintainer",
  "artifacts": [
    {
      "hash": "sha256:cadb2a8f483f35def74de63b56f01fcd88b66675389a165b06777693a0232107",
      "link": "cases",
      "name": "crates/whyshelf-cli/tests/repository_ledger.rs::the_repository_s_ledger_reads_with_no_unreadable_record_and_no_problem",
      "space": "rust-test",
      "state": "present"
    }
  ],
  "at": 1795573898337,
  "expires": null,
  "frame": [
    {
      "address": "e4894a2b3e0e23aa63e7a3936ccc1ddaf023bd48",
      "hash": "sha256:728a8801003dacb50886f495ac9a9d364b391f894c9a8a5f95e67250e8a23e73",
      "key": {
        "book": "decision",
        "form": {
          "kind": "prefixed",
          "prefix": "DEC",
          "tail": {
            "kind": "number",
            "value": "46"
          }
        }
      },
      "link": "checks",
      "target": "01a1c60b-bf0d-70d9-a6b0-d454e6662c4d"
    }
  ],
  "id": "01a2108b-9867-73b8-8f53-2041101ada8f",
  "kind": "decision",
  "reason": "#120 stage R, batch over the end-to-end tests: the test files named whole under tests are named instead by their tests under cases, each test where the body says what it shows, the shared helper named whole where a file uses it; blind review by Opus (from the issue and the change only) read each test against the body; no must-fix, its points fixed",
  "revision": "5080ddd16f0d664881ac84c24cbaf2c5bc3c8cc5",
  "seen": "sha256:0c7448460969b5289f1bf1e6a8b0b35790bbecc2c8d6e7df32c4f67b23e7fe6c",
  "seen_address": "aed7f7e6478bd438a049030acdf69b1dfeff321f",
  "subject": "01a1c765-2707-72a5-97a0-25758305061d",
  "v": 1,
  "verb": "approve"
}
"##,
        ),
    ];

    #[test]
    fn files_written_by_v0_1_0_and_v0_2_0_read_as_records() {
        use whyshelf_core::domain::hash::{ContentHash, HashKind};

        for (file, text) in RELEASED_FILES {
            let record = decode(text.as_bytes()).unwrap_or_else(|why| panic!("{file}: {why:?}"));
            let stored = from_json(serde_json::from_str::<Value>(text).unwrap()).unwrap();
            // Its canonical form is the stored one, so its hash is unchanged.
            assert_eq!(record.to_canon(), stored, "{file}");
            assert_eq!(
                *record.hash().hash(),
                ContentHash::of(HashKind::ShelfJudgement, &stored),
                "{file}"
            );
            // And the file this program would write for it is the file, byte for byte.
            let mut written = serde_json::to_string_pretty(&to_json(&record.to_canon())).unwrap();
            written.push('\n');
            assert_eq!(written, *text, "{file} would be written otherwise");
        }
    }

    #[test]
    fn a_float_has_no_canonical_form() {
        let value: Value = serde_json::from_str("[1.5]").unwrap();
        assert!(matches!(from_json(value), Err(NotCanon::Float { .. })));
    }

    #[tokio::test]
    async fn only_json_files_are_looked_at_and_a_syntax_error_is_reported() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join(".whyshelf/ledger");
        tokio::fs::create_dir_all(&dir).await.unwrap();
        tokio::fs::write(dir.join("a.json"), "{").await.unwrap();
        tokio::fs::write(dir.join("notes.txt"), "{").await.unwrap();
        let read = ledger_at(dir).read(Side::After).await.unwrap();
        assert_eq!(read.unreadable.len(), 1);
        assert!(matches!(
            read.unreadable[0].why,
            UnreadableWhy::NotJson { .. }
        ));
    }

    // Linux file systems take any bytes in a name; APFS (macOS) refuses a name that
    // is not UTF-8, so the file cannot be made there.
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn a_file_whose_name_is_not_utf8_is_not_dropped() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join(".whyshelf/ledger");
        tokio::fs::create_dir_all(&dir).await.unwrap();
        let name = OsStr::from_bytes(b"\xff\xfe.json");
        tokio::fs::write(dir.join(name), "{}").await.unwrap();
        let result = ledger_at(dir).read(Side::After).await;
        assert!(matches!(result, Err(LedgerError::Name { .. })));
    }

    fn revocation_of(id: u128, target: u128) -> Record {
        Record::Revocation(Revocation::new(
            jid(id),
            NonEmptySet::from_set(BTreeSet::from([jid(target)])).unwrap(),
            Attribution::one(Actor::new("ana").unwrap()),
            JudgedAt::new(1_700_000_000_000),
            NonBlank::new("wrong file").unwrap(),
        ))
    }

    /// The names of the files of a directory, sorted.
    async fn names(dir: &Path) -> Vec<String> {
        let mut names = Vec::new();
        let mut entries = tokio::fs::read_dir(dir).await.unwrap();
        while let Some(entry) = entries.next_entry().await.unwrap() {
            names.push(entry.file_name().into_string().unwrap());
        }
        names.sort();
        names
    }

    #[tokio::test]
    async fn two_branches_add_two_files_and_the_same_record_is_the_same_file() {
        // Two worktrees, each with its own ledger directory. Each writes a record of
        // its own, and both write one record that is the same.
        let root = tempfile::tempdir().unwrap();
        let one = ledger_in(&root.path().join("one"));
        let other = ledger_in(&root.path().join("other"));
        let (own, theirs, same) = (
            revocation_of(2, 1),
            revocation_of(3, 1),
            revocation_of(4, 1),
        );
        one.append(&admitted(&own)).await.unwrap();
        one.append(&admitted(&same)).await.unwrap();
        other.append(&admitted(&theirs)).await.unwrap();
        other.append(&admitted(&same)).await.unwrap();

        // Each file is named by the id of its record, so the records of the two
        // branches are two files, and the same record is one name with one content.
        let one_names = names(one.dir()).await;
        let other_names = names(other.dir()).await;
        assert_eq!(
            one_names,
            vec![format!("{}.json", jid(2)), format!("{}.json", jid(4))]
        );
        assert_eq!(
            other_names,
            vec![format!("{}.json", jid(3)), format!("{}.json", jid(4))]
        );
        let shared = format!("{}.json", jid(4));
        assert_eq!(
            tokio::fs::read(one.dir().join(&shared)).await.unwrap(),
            tokio::fs::read(other.dir().join(&shared)).await.unwrap()
        );

        // The merge is the union of the files.
        let merged = ledger_in(&root.path().join("merged"));
        tokio::fs::create_dir_all(merged.dir()).await.unwrap();
        for ledger in [&one, &other] {
            for name in names(ledger.dir()).await {
                tokio::fs::copy(ledger.dir().join(&name), merged.dir().join(&name))
                    .await
                    .unwrap();
            }
        }
        let read = merged.read(Side::After).await.unwrap();
        assert!(read.unreadable.is_empty());
        assert_eq!(read.records.len(), 3);
        for record in [&own, &theirs, &same] {
            assert!(read.records.contains(record), "{record:?}");
        }
    }

    /// Every record of the repository's own ledger, written by every version so far
    /// (before comparisons, before spaces), is written back exactly as it was stored:
    /// its canonical form is the stored one, so its hash is the hash of what is
    /// stored, and the file is named by its identity. Read-only.
    #[tokio::test]
    async fn every_record_of_the_repository_s_ledger_is_written_back_as_stored() {
        use whyshelf_core::domain::hash::{ContentHash, HashKind};

        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.whyshelf/ledger");
        let mut entries = tokio::fs::read_dir(&dir).await.unwrap();
        let mut seen = 0;
        while let Some(entry) = entries.next_entry().await.unwrap() {
            let path = entry.path();
            if path.extension().is_none_or(|e| e != "json") {
                continue;
            }
            let bytes = tokio::fs::read(&path).await.unwrap();
            let stored = from_json(serde_json::from_slice::<Value>(&bytes).unwrap())
                .unwrap_or_else(|e| {
                    panic!("{}: {e:?}", path.display());
                });
            let record = decode(&bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            assert_eq!(record.to_canon(), stored, "{}", path.display());
            // And the file this program would write for it is the file that is there,
            // byte for byte.
            let mut written = serde_json::to_string_pretty(&to_json(&record.to_canon())).unwrap();
            written.push('\n');
            assert_eq!(
                written.as_bytes(),
                bytes.as_slice(),
                "{} would be written otherwise",
                path.display()
            );
            assert_eq!(
                *record.hash().hash(),
                ContentHash::of(HashKind::ShelfJudgement, &stored),
                "{}",
                path.display()
            );
            assert_eq!(
                path.file_stem().and_then(|s| s.to_str()),
                Some(record.id().to_string().as_str()),
                "{}",
                path.display()
            );
            seen += 1;
        }
        assert!(seen > 0, "the repository has records in {}", dir.display());
    }
}
