# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed

- A release pull request now names the version of the crates in its title and
  its body (#493). `just release-pr-names` writes both for the version the
  branch sets, and the check `release-names` fails until they name it; the
  guide in CONTRIBUTING.md says when to run it.

## [0.7.0] - 2026-12-19

### Added

- A test fails when a golden row of an interpretation version that a release
  shipped is edited or deleted (#287). The rows each release shipped are
  recorded under `shipped/`, with the version that recorded them, starting from
  the rows of 0.6.0; the space `md-section`, which shipped in 0.5.0 with no
  golden table, gains one, and this release records its rows of version 1
  (#446); a release pull request records the rows of its release with
  `just record-shipped`, and its checks fail until every row is recorded. The
  guide for contributors says how.
- The checks of a pull request not labelled `release` fail when the stamp or the
  rows of `shipped/` moved since its base (#445): the stamp, and so the
  workspace version, rows added, edited or removed, a new owner's file that
  holds rows, or a file that holds rows removed. The rows are compared as a set,
  so their order and the file's comments are not. The workflow `check` gives
  the test the base the root action finds. A push or a manual start on `main`
  compares nothing, a manual start on another branch fails, and a local run
  compares nothing while `WHYSHELF_SHIPPED_BASE` is unset or empty, compares
  when it holds a full object name, and fails on any other value. An owner that
  has rows is retired or renamed in an ordinary pull request, its record held by
  a test of its rows; the guide for contributors walks both.

### Changed

- The guide for contributors says that the ruleset of the tags limits their
  creation, their update and their deletion, with the release App as its only
  bypass, and that moving a version tag, a push of that tag, would start the
  workflow that makes the GitHub Release; that was not tested (#438).
- The guide for contributors names two commits of a release apart (#442): the
  merge commit of the release pull request, which is given to the workflow
  `release-plz` and checked by its job `plan`, and the release commit, the last
  commit of the release pull request, which release-plz publishes the crates
  from and tags, as it did for 0.6.0. A restart of the workflow takes the merge
  commit, and a tag pushed by hand goes on the release commit, or on the merge
  commit when the log of the job `release` shows that release-plz could not
  check out the release commit and released the merge commit. Nothing in the
  workflows or their configuration changes.
- The interpretation of `py-test` goes from version 1 to version 2
  ("Interpretations" below): the text of a test found in more than one class of
  one name is that of the class the module holds alone, and a test holds the
  fixtures the body of its class imports (#474, #477).

### Removed

- The package `whyshelf-cli` is no longer in the repository (#372). Its 0.6.0,
  which holds no code and says that the command is in the crate `whyshelf`, is
  its last release; no later version is published, and nothing is yanked. The
  install page still says what to do on a machine that has the command from
  `whyshelf-cli`.

### Fixed

- `py-test` answered a test absent in two cases where code it does not read may
  make pytest run it. It now answers unknown there:
  - a name that starts with `test`, or `runTest`, asked through a class whose name
    does not start with `Test` and that is built on a class of a library
    (`class SqliteOrders(OrderContract):`, `OrderContract` imported from an
    installed package), or through an import of such a class under such a name.
    The library may define the test (#459);
  - a name through a class with `__test__ = False`, in its body or through its
    bases, or through an import of one, where a file pytest loads with the test
    file may set `__test__` again, or cannot be read. whyshelf looks in each
    `conftest.py` from the directory of the test file up to the root, in the
    modules of your project that `pytest_plugins` of the root one names, and in
    the test helpers these and the test file import. A statement there such as
    `TestOrders.__test__ = True` or `setattr(cls, "__test__", True)`, or a
    `pytest_pycollect_makeitem` hook, counts for every such class of the test
    file, as which class it sets is not read; one that only gives `False` does not
    count (#453).

  In the second case the file becomes a part of a listing, where it was listed
  whole. It does so too where whyshelf would look in more than 128 places for the
  files loaded with it (`MAX_BESIDE_FETCHES`, new in the library): some thirty to
  sixty modules that the test file, its `conftest.py` files and its helpers import
  may reach that. In the first the file stays listed whole, so a listing, and a cover over
  it, does not show a test that only a library defines, nor say that one may be
  missing. To name such a test, write it in a class of your project. An installed
  plugin, or another file of your project, that sets `__test__` is not seen, and
  the class stays absent. An approval that pinned such a test as absent now cannot
  be told: through a `depends` link that fails `stale --exit-code`, and so CI;
  through another link it is a notice. No interpretation is raised: nothing that
  was there changes, nor any text of a test.
- `py-test` read what pytest collects by another rule at each place that asked,
  and answered nine forms wrongly. It now reads which binding of a name Python
  holds at the point it is used, and looks up each attribute of a class as Python
  does, by one rule each:
  - a class built on an alias of a test case (`Cases = OrderCases`), or on a name
    bound more than once, is read by the binding its header finds: the tests it
    takes turn from absent to there. Where the base may be one of several things,
    one of them a test case, or is made by a call of your project
    (`class Orders(make_cases()):`), they turn from absent to unknown (#480);
  - a class that a later `class`, `def`, `del` or assignment of its name replaces
    is no longer entered: its tests turn from there to absent. With a class of one
    name in each branch of an `if`, they turn to unknown, as which one pytest gets
    depends on running the file (#474);
  - a class with `__test__ = True` is a test class whatever its name: its tests
    turn from absent to there, and to unknown where `__test__` may be true but is
    not certainly so (`__test__ = flag`) (#460);
  - a plain test class that takes an `__init__` or `__new__` from a base, which
    pytest skips, and a `unittest` test case whose constructor does not take the
    name of a method, which pytest fails to collect, are no test classes: their
    tests turn from there to absent, or to unknown where it cannot be told which
    constructor the class has or what it takes (#461, #456);
  - a test under `property` or `functools.cached_property` is no callable, and
    turns from there to absent. One under a decorator of your project turns from
    there to unknown unless whyshelf reads that the decorator gives a function
    back (below) (#462);
  - a class whose name starts with `test` in lower case, nested in a `unittest`
    test case, and an import of a test case in the body of a plain base of a test
    class, may make a test: a name through them turns from absent to unknown
    (#472, #476);
  - a fixture that the body of a test class imports is held by the tests that ask
    for it, so an edit of it makes them stale (#477).

  A file where a test turned unknown is a part of a listing, where it was listed
  whole. A link that names a test now absent breaks as when the test is gone, and
  no approval of a test now unknown can be made until that is resolved: through a
  `depends` link both fail `stale --exit-code`, and so CI; through another link
  they are a notice.

  A decorator of your project keeps its test there when it returns the function
  it is given, or a function written in it under no decorator but
  `functools.wraps` of that function, and does nothing else with either but read
  or set an attribute. One that hands the function to something else, such as
  `REGISTRY.append(f)`, or that names `__test__`, leaves the test unknown. Marks
  of pytest, the decorators of `unittest` and those of libraries keep it there, as
  before.
- `py-test` read a `from … import` only on the module level, though pytest's
  plain collector of a test class collects what the body of the class binds, an
  import among them: a `unittest` test case imported in the body of a test class
  (`class TestOrders:` with `from support import OrderCases` in it) had its
  tests answered absent, and a listing listed the file whole without them. Such
  an import, in the body of a class entered for its classes (a plain test class,
  or one that may be; never a `unittest` test case), is now read as one of the
  module level is: a test it takes turns from absent to there, its text the
  `def` of the class imported with the class around it held as the way of the
  test, and a listing lists it (`TestOrders::OrderCases::test_total`); a name
  through such an import turns from absent to unknown, and its file from whole
  to a part, where what it imports may add a test in another way, runs
  `runTest`, is not read to its end, or where the import is in a block or beside
  another binding of the name and one of those bindings would give a test (where
  none would, the name stays absent and the file whole). A class nested in a test
  class whose body overwrites it by a later `from … import` of its name, or holds
  such an import beside it in a block, is no longer entered: its tests turn from
  there to what the import gives (taken, unknown or absent). A link that names a
  test of such a nested class reads changed, or breaks as when the test is gone.
  Their bases are read in a fourth
  stage of the walk of the file, after every other: no other answer changes
  within the bounds of the walk, and a walk given up there leaves such a name
  unknown, never absent. Their bytes count against a listing's bytes in all, so
  a listing near that bound may now stop at a file with such imports, that file
  and every later one unlisted, with why. A `from … import` of a name that
  starts with `Test` in a class body stays a statement that may make a test. No
  interpretation is raised: no text of a test that was told changes, but for a
  nested class pytest never collects (#464).
- `py-test` read a name bound on the module level by a `from … import` and also
  by a `class` or an `import` of a module by the other binding alone, though
  pytest collects under a name only what the module holds when its import ends,
  the last binding that ran. Now such a name is read by the binding the module
  holds: a test case imported after a class of the same name, or after an
  `import` of a module under it, is read as a direct import is, and the class is
  not entered, so its tests turn from absent, or from there with the text of the
  class, to what the import gives; a fallback class beside an import in a block
  (`try` and `except ImportError`) is no longer entered, so its tests turn from
  there to unknown where the import or the class would give a test, and the file
  is a part; an import of a name that starts with `Test` that a later class
  overwrites is no longer a statement that may make a test, so a name not found
  turns from unknown to absent where it was the only one. A link that names a
  test of a class an import now overwrites reads changed, or breaks as when the
  test is gone. Every other name is read so too (#474, above). A class an import overwrites
  is still read as a test class for the texts other tests hold. This change alone
  raises no interpretation: a test of a class pytest never collects was no
  evidence (#466).
- `py-test` entered a class nested in a `unittest` test case, and answered its
  tests there and listed them, though pytest's collector of a test case yields
  only the names unittest's loader gives and collects no class nested in it:
  a class nested in a class built on `unittest.TestCase` (with a mixin or not),
  or in a class whose bases of the project reach a test case (a name that
  starts with `Test`, or another with `test*` methods), whatever those bases
  add. No class nested in a test case is entered now, at any depth: a test
  through one turns from there to absent, and a name not found through one from
  unknown to absent, unless a statement before the test case may make the class;
  a listing lists none of them, and a file that was a part only for them is
  listed whole. A link that names such a test breaks as when the test is gone:
  through a `depends` link that fails `stale --exit-code`, and so CI; through
  another link it is a notice. The classes nested in a class with a `unittest`
  base of its own are no longer read for their bases; it follows that the walk
  of a file reads no more files than before, so a name past its bounds may now
  be read, turning from unknown to there, to absent, or to found with its bases
  read, and a listing from a part to whole. A class nested in a class whose name
  starts with `Test`, on a base imported from outside the project, is still
  entered, as whether a class of a library is a test case is not read. No
  interpretation is raised: no text of a test still told
  changes (#455).
- `py-test` read a class whose name does not start with `Test`, with no `test*`
  method of its own and no `unittest` base of its own, as no test class though
  its bases reach a `unittest` test case of the project, which pytest collects
  whatever its name (`class SqliteOrders(OrderCases): backend = "sqlite"`): the
  tests it takes were absent. And a test case did not name the `test*` methods
  it takes from its bases: they could not be told, and its file was a part. Such
  a class is now read through its bases, after the other classes of the file,
  and a test case takes the `test*` methods its bases add by name: each is there,
  its text the `def` that Python's order of the class finds first, framed under
  the test's own file, and an edit of that `def` makes an approval of it stale;
  a listing lists it. Where its bases may add a test in another way (a class in
  a base's body, a fixture named like a test), bind `runTest`, leave `__test__`
  untold, or are not read to their end (a module of the project not read, or a
  name not followed beside a base that reaches a test case, in either order), a
  name through such a class turns from absent to unknown and its file from whole
  to a part. Through a test case that takes the methods of its bases, a test not
  found turns from unknown to absent and its file from a part to whole. A class
  nested in such a class stays absent, as pytest collects none. An approval that
  pinned such a test as absent reads changed and is approved again. No
  interpretation is raised: no text of a test that was told changes (#289).
- `py-test` did not read a `unittest` test case of the project imported into a
  test file (`from support import OrderCases`, under any name) under the name it
  is imported as, where pytest collects it: its tests were absent there, and the
  file was listed whole without them; under a name that starts with `Test` they
  could not be told. Each name the module level of a test file binds once by
  `from … import`, outside every block, is now read as a class built on what it
  imports, with nothing of its own, after the classes of the file and within the
  same bounds: the tests such a test case adds are there under that name, their
  text the `def` Python's order of the imported class finds first, and a listing
  lists them. Toward unknown and a part: a test file now becomes a part wherever
  its module level imports, under any name, from a module of the project that
  cannot be read to its end (one that may bind the name by a star import, so
  every test file importing from a package whose `__init__` hands names on by
  a star import; one too large, not UTF-8 or that does not lex, one two files
  may be, above the root, a cycle, too deep), not only where the imports pass
  the bound of the walk; where what it imports may add a test in another way,
  binds `runTest` or leaves `__test__` untold; and where an import in a block
  (`if TYPE_CHECKING:`, `try`), or a name bound by two imports or by an import
  and an assignment, may bind such a test case. A name through such an import turns from absent to unknown. Each
  absolute module a `from … import` names costs up to four fetches against the
  bound of the file's walk, so a test file with some thirty or more distinct
  such modules can become a part though it imports no test case. Toward whole
  and absent: an import under a name that starts with `Test` is read whether or
  not a class of the file is built on it, and no longer makes the file a part
  where what it imports adds nothing, adds tests to a test case (now named
  there) or is switched off, so a name not found turns from unknown to absent
  and the file from a part to whole (#452). An approval that pinned such a test
  as absent reads changed and is approved again. No interpretation is raised:
  no text of a test that was told changes (#449).
- `js-test` passed a test that loads a module by a `require(…)` or `import(…)`
  whose name is no literal as one that loads nothing, where the `)` of the load
  was followed by a block on the next line (`const m = require(name)`, then a
  block) or the load stood in the list of a `case` (`case a, require(x):`): it
  read them as a method or a signature of that name, so the module was not held
  and an edit of it left an approval of the test fresh. Such a test now cannot be
  told. Only
  through a `depends` link does that fail `stale --exit-code`, and so CI; through
  another link it is a notice. Under any link no approval of it can be made until
  the load names its module by a literal (the remedy) or the test changes. A
  method after a decorator, or a signature after a line with no `;`, named
  `require` or `import`, is now read as a definition, so a test that could not be
  told for it is told. Which a name is, is read from the list it is in; the page
  of `js_test` says how, and what it still reads as before. No interpretation is
  raised: no text of a test that was told changes (#285).
- `py-test` answered `runTest` of a test case of `unittest` in which no `test*`
  name is found, its own or through its bases, absent, though pytest runs it: a
  class built on `TestCase` whose only method is `runTest`, or one built on a
  base of the project that binds `runTest` and no `test*` name. A listing listed
  its file whole without it. It is now answered cannot tell, its reason naming
  its binding of `runTest` or the header of the class, and a listing makes the
  file a part. A link that pinned its absence now cannot be told: through a
  `depends` link that fails `stale --exit-code`, and so CI; through another link
  it is a notice. To name such a test, give its method a name that starts with
  `test`, which is told with its text. A plain class, and a test case with a
  `test*` method of its own, answer as before. No interpretation is raised: no
  text of a test that was told changes (#448).
- `py-test` kept an import that binds a name starting with `Test`
  (`from support import TestBase`) a statement that may make a test after a
  class of the file was built on that name and its base was read and found to
  add nothing, so a file that imports its project's base under such a name was
  still a part of a listing that naming every test under `cases` could not
  clear, and a test not found in it could not be told. Such an import, on the
  module level and the one binding of its name, now goes once the base it binds
  settles as a test case or a plain class that adds nothing: the file is listed
  whole where nothing else may make a test, and a test not found in it is absent
  rather than unknown. An import of a base that binds `runTest` and no `test*`
  name stays one, as unittest runs `runTest` under the name. No file more is
  read, nothing that was there or absent changes, no file listed whole becomes
  a part, and no interpretation is raised (#280).
- `py-test` read `__test__ = False` only where a class held it itself, so a
  class built on a base that holds it, which pytest never collects, was read as
  a test class: its tests were answered there and listed, and a verification
  could pin a test that never runs. `__test__` is now read as Python looks it
  up, the class first, then its bases, with what may set it on the way. Where it
  certainly comes to `False`, every name through the class is absent and a
  listing lists none of them, so a link that names such a test breaks as when
  the test is gone: through a `depends` link that fails `stale --exit-code`, and
  so CI; through another link it is a notice. Name a test pytest runs (move it,
  or bind `__test__ = True` in its class, which counts only where nothing in the
  class, its file or its bases may set `__test__` otherwise: no decorator but
  `pytest.mark`, no `metaclass=`, no hook, no statement or call of the file that
  may set a class), or drop the link. Where a literal `False` on the way may
  decide but cannot be told (beside a value, a decorator, a hook, a call or a
  base outside the project that may set it, or a `True` of another base), or a
  base of the project is not read to its end, the class is not entered: a test
  found through it, though it may run, now cannot be told, and a listing makes
  its file a part that lists none of its names; no approval stands on it until
  that is resolved. A base imported under a name that starts with `Test` and
  switched off no longer keeps its import a statement that may make a test. No
  interpretation is raised: no text of a test still told changes (#290).
- `py-test` read a class whose name starts with `Test` and that has an
  `__init__` or `__new__` as no test class unless a base of its own was a
  trusted test case, so where its test case was reached through a base of the
  project (`class TestOrders(AppCase):`, `AppCase` built on
  `unittest.TestCase` in another file), its tests, which pytest runs, were
  answered absent, and a listing listed its file whole without them. Its bases
  are now read: where they reach a test case, its own tests are there with
  their text and listed, and a link that named such a test as absent can now
  be approved; a test class nested in it stays absent, as pytest collects none
  there. Where a base is outside the project, or is not read to its end, the
  class is not entered: a helper of the tests named `Test…` with an `__init__`,
  built on a class of a library, turns its file from listed whole to a part and
  the names through it from absent to cannot tell. Put `__test__ = False` in
  such a helper, or give it a name that does not start with `Test`. What its
  constructor takes is read too (#456, above); a test class nested in any other test case is no
  longer entered either (#455, above). No interpretation is raised: no text of
  a test that was told changes (#288).

### Interpretations

- `py-test` goes from version 1 to version 2, as the text of a test changes in two
  forms. A test found in more than one class of one name had their texts joined;
  it now has the text of the one class the module, or the class around, holds when
  its code ends, the one pytest collects (#474). And a test holds the fixtures the
  body of its class imports (`from db_fixtures import db` in `class TestDb:`),
  which version 1 did not read, so that an edit of such a fixture makes it stale
  (#477). Every other test that is there under both versions keeps its hash.
- Migrate with `whyshelf judge reinterpret --dry-run`, to see what it raises, then
  `whyshelf judge reinterpret`. It reads each pin of `py-test` under version 1,
  which this release keeps, and raises the pins whose content did not change since
  the approval; a test whose content changed stays stale, listed under
  `kept_stale`, to be read and approved again. So does a test that version 2
  answers absent or unknown ("Fixed" above): the migration does not raise it. The
  migration takes in, unseen, the fixtures of class bodies that version 1 did not
  read (#474, #477).
- Upgrade the team and CI before the migration is run. On a migrated ledger a
  whyshelf of 0.6.0 reads the declaration of version 2 and refuses every command
  that reads the shelf (exit 2, naming the whyshelf to install). A pin of `py-test`
  approved with this release is of version 2 too, so 0.6.0 refuses such a shelf
  whether it was migrated or not (#474, #477).
- Version 1 of `py-test` is kept for the migration alone. It is removed at the next
  raise of the space or before 1.0, whichever comes first (#487), and the changelog of
  the release before its removal says what to run first (#474, #477).
- Version 1 of `js-test` is removed at the next raise of the space (#286), which the
  fix of #308 makes. A shelf with pins of `js-test` approved with 0.3.0 or earlier
  and never migrated runs `whyshelf judge reinterpret --dry-run`, then
  `whyshelf judge reinterpret`, with this release, before it upgrades to the one
  that removes version 1. After the removal such a pin whose hash is not the one the
  new version makes is stale with no way to carry it over, and its test is read and
  approved again; one that compares by `presence` keeps its hash. Pins of version 2,
  those migrated or approved with 0.4.0 or later, need nothing for this removal (#286).

## [0.6.0] - 2026-12-15

### Breaking

- Exemptions are removed (#377, #371). `judge exempt` and `judge withdraw
  --surplus` are no commands: each is a wrong request (exit 2) that writes
  nothing, and `judge withdraw` takes record ids only. A covering link leaves out
  what the `exclude` of its selection leaves out and nothing else. A record of
  the kind `exempt` that a release before this one wrote, and the withdrawals of
  it, stay in the ledger and are read as records: kept whole, admitted by who
  may write one as the declaration says, withdrawn by its id, and seen by the
  gate. It has no effect on any cover: a document, a name or a part it named is a
  gap as if it were not there, and no notice, list or count tells it. One the
  rules do not admit still fails `check` as a problem of the ledger, as in 0.5.0,
  until an admitted name withdraws it with `judge withdraw <RECORD_ID>...`.
  `doctor` counts those that stand (`exemption_records`). An exemption named its
  subject by path and did not follow `judge moved --prefix` (#371); that is gone
  with it.
- The answers are version 2: every answer's `version` is `2`. Version 2 removes
  the keys that told exemptions: of `check`, `exempt`, `exemption_unneeded`,
  `exemption_repeated`, `artifact_exempt`, `artifact_exemption_unneeded` and
  `artifact_exemption_repeated`, and the `next` and `steps` of each entry of
  `uncovered` and `artifact_uncovered` (a gap has a `detail` instead); of
  `cover`, the count `exempt` of each link, `exempt`, `exemption_unneeded`,
  `exemption_repeated`, the `exemption` of each name and part, the word
  `exempt` of `stands`, and the `next` and `steps` of each entry of `uncovered`
  (which has a `detail` instead); the words `exempt`, `exemption_unneeded` and
  `exemption_repeated` of a notice, and its field `why`; the words
  `named_records` and `every_surplus_exemption` of the scope of a step, and
  `withdrawal` and `exemption` of what it writes; the answers of `judge exempt`
  and `judge withdraw --surplus` in `schema`; and the command `exempt` of
  `guide`. Version 2 also gives each field of `map` the form of its type, told
  apart by `type` (#339): an `enum` carries its `words`, a field of tags its
  `vocabulary`, and any other type neither, so the `words` of a field that is no
  enum, which was always empty, is gone; a type of field added later brings a
  form of its own and leaves the others as they are. The answer of `schema` says
  each form. A reader that checks `version == 1` checks `2`. The GitHub Action
  reads only `.text` and is not changed.
- Before the upgrade, settle each exemption that stands (the `exempt` and
  `artifact_exempt` of `check` in 0.5.0 list them), since its gap comes back:
  - a document: link it from a document that counts, deprecate or retire it if
    it is no longer wanted, or lower the strength of the link's cover to `warn`;
  - a name (a test or a file the selection takes): name it from a document, or
    leave it out with the `exclude` of the cover's selection;
  - a part: name its file whole under the link of parts, leave it out with
    `exclude`, or lower the strength of the cover to `warn`.
  Only after the upgrade, in the same change, since 0.5.0 refuses both: vouch
  for the macro that makes a file a part under `[space.<space>]` with `vouch`
  (#376), or lower only the parts with
  `parts = { whole = "…", strength = "warn" }` (#379). After the upgrade a file
  that was a part may be listed whole (`rust-test` knows macros that write no
  test (#373), and the project may vouch for others), so its tests and doc tests
  become names to reach one by one, and naming the file whole reaches none of
  them.
  The records need not be withdrawn after the upgrade, since they have no
  effect. Do not delete them: a record taken out of the ledger makes `gate` and
  `contrast --exit-code` say the ledger is not kept whole.
- Keep `exempt = [...]` in `[decide]` and `[book.decide]` while the ledger holds
  exemptions written under that rule: without it the kind is read with the
  rule's `default` (or by any name when there is none), and a record written by
  a name outside that group is no longer admitted and fails `check`.
- Upgrade the team and CI together: a release before this one still reads the
  exemptions, so on one ledger its `check` may pass where this one fails.

### Added

- A change to approved documents that others stand on can be declared as one
  unit, an amendment, with a judgement for each document below it (#355).
  `judge amend <REFERENCE>... --reason <REASON>` writes one record of a new kind,
  `amendment`, naming the documents to change, each of which must stand
  approved; it approves nothing. Its answer, and that of the new reading command
  `amendments [RECORD_ID]...`, lists the members of each amendment, read again on
  every run: the documents named and those that depend on them through
  `Depends` links, transitively (the reach of `reach` and `impact --within`),
  upstream first, and the documents judged within it that no longer depend on
  them (`left`). For each member it gives its row, whether the decision that
  stands about it was made within the amendment (`judgement`: `approved`, with
  whether its text is the `same` as before the amendment or `edited`,
  `deprecated` or `retired`), and, while it is not, the commands that judge it
  within the amendment (`next`); `progress` says whether every member is judged
  (`all`, `open`, or `untold` while the walk could not read everything). Each
  document is judged on its own with `--amendment <RECORD_ID>` on `judge
  approve`, `judge deprecate` (with `--successor` as before) and `judge retire`,
  which records the id in the decision's key `amendment` (an approval within an
  amendment is written where it would otherwise only repeat its actor's own,
  unless the approval that stands is already within it); a document the
  amendment does not reach is refused (exit 1), and `--amendment` is not taken
  with `--stale` or `--pending`. An amendment settles nothing by itself: a
  member with no judgement stays stale. The `decision` of a document's row gains
  `amendment` when it was made within one, and is as before otherwise. Who may
  declare one is the kind `amend` of `[decide]`; not named, it takes the groups
  of `approve`. `judge withdraw` takes an amendment's id. A ledger with no
  amendment reads and answers as before; a binary from before this release
  refuses to write to a ledger that holds a record of the kind `amendment` or a
  decision with the key `amendment`.
- A covering link into a book can expect only the documents of its target book
  that a field selects (#249): its `cover` may be a table of `strength` (`error`
  when not written) and `where`, a table of fields of the target book, each with
  a text, as `cover = { strength = "error", where = { needs = "integration" } }`.
  A document is expected when it counts and meets every condition, each read as
  `status --where <field>=<text>` reads it (a whole value is equal, a list or a
  field of tags holds the text as an item); a document that does not write the
  field is not selected, so a project that wants every document to say declares
  the field `required`. A document the link does not select is no gap: it is not
  in `uncovered`, has no notice and needs nothing in the ledger. The values of
  `where` are texts (`"true"`, `"3"` for a bool or an integer field). A field the
  target book does not declare, a blank value or one that is not of the field's
  type, a `where` on a link to artifacts and `include`, `exclude` or `parts` on
  a link into a book are problems of the declaration. The answer of `get` gains
  `covering`: each covering link into the document's book with its strength and
  how the document stands, `reached` (with `reached_by`), `gap` or
  `not_selected`. The answer of `map` gains `where` on each link (the conditions
  of a cover that selects, null otherwise), and the drawing of `map --diagram`
  writes them after the word of the cover. A declaration with no such table is
  read and answered as before; a binary from before this release refuses a
  declaration whose `cover` of a link into a book is a table. An exception that a
  single document is, with no exemption since this release, is settled by the
  value of its field, or as before by lowering the cover to `warn` or by
  deprecating or retiring the document.
- `status` and `related` take `--place <PATTERN>` (#420), a filter by where the
  artifacts a document stands on live: only the documents with an artifact (a
  `Depends` link to an artifact, or a pin of the approval that stands) that
  lives, whole or in part, in a file a pattern takes. A pattern is in the grammar
  of the paths a book's range is written in: a file is its path, an area is
  written `src/**`; repeat `--place` for any of several. For `status` it is one
  more condition beside the others. For `related` the ranking is made as
  without it, and the place only leaves out the candidates that stand on nothing
  there, so those that stay keep their order; the counts and the command with
  `--all` are of those that stay, and the command carries every `--place`. A
  place never ranks. With `--place`, both answers gain `places`: the patterns
  asked, each document listed with the artifacts that put it there (their place
  and the files of it in the place), and each artifact whose place cannot be
  told, with why and the documents that stand on it, so that none is left out in
  silence. Only the artifacts of the documents considered are placed, and none
  when no place is asked. The `filters` of the answer of `status` gain `places`,
  empty when none is asked; with no `--place` the documents listed are as
  before. A text that is no pattern is a request error (exit 2). The library
  changes are under Changed.
- `doctor` tells where to look first (#422), from the `Depends` links among the
  documents and the order of the approvals alone, in four kinds of finding after
  the signs of cost: `left_behind`, an approved document with documents below it
  approved after its own approval (`after`, of `below`); `deep_chain`, a chain of
  links down from a document that stands on no valid document outside itself
  (`top`, `depth`, and a `bottom`); `wide`, a document the links of others name
  (`dependants` directly, `below` in all); and `old_top`, an approved document
  with documents below it, placed among the deepest, the widest and the oldest
  approved (`within`). An approval counts from the earliest approval of the
  content that stands now, and approvals are only compared with each other:
  nothing is read from the clock, so the same shelf gives the same answer on any
  day. No kind has a threshold or a score, and none fails `check`; a shelf where
  one valid document names another valid document always has some. Each entry
  carries `rank`, its competition rank in the order of its kind, which no key,
  book or file decides: entries equal in the order share a rank, and the
  answer cuts these kinds by rank, so a tie at the cut is shown whole and `shown`
  in `counts` may be more than twenty. The `next` of each names its document
  (`reach`, `trace`, `get`). The answer of `doctor` only grows: its `counts` gain
  the four kinds. In the library, `domain::shelf::doctor::Finding` gains the four
  variants (a match on it that names every variant has to name them),
  `Finding::rank` tells how a finding places (`Rank`), and
  `domain::shelf::ledger::Readers::earliest` gives the earliest approval of the
  content that stands.
- Tags (#322): a field that holds a set of words from a vocabulary the shelf
  declares once. A declaration names a vocabulary with a table
  `[[vocabulary]]` (`name`, `words`; a word written twice in one is refused, and
  the words of an enum are read as before), and a field takes the type
  `{ tags = "<name>" }`, so that the books spell a subject from one list. A
  document holds the words as a list in its front matter; a word outside the
  vocabulary, a word written twice and an empty item are each a problem of the
  document that `check` tells, and `required = true` asks for one word at the
  least. `status --where <field>=<word>` selects the documents that hold a word,
  and `get` shows the value as a list of words. The hash of a document keeps the
  set of its words, not their order. A declaration with no vocabulary and no tag
  field is read and answered as before. A binary from before this release
  refuses a declaration that has `[[vocabulary]]` or the type `{ tags = … }`.
- `whyshelf vocabulary [<name>...]` (#322) writes nothing and answers, for each
  vocabulary of the declaration in the order it is written, each of its words
  with how many valid documents hold it (a deprecated or retired one included)
  and in which book and field, and with none for a word no document holds; like
  every answer that reads the documents, it carries `health`, which tells the
  files that are no valid document and are not counted. The answer of `map`
  gains the vocabularies of the declaration, with their words and no count, and
  a field of tags in it carries `vocabulary`, the vocabulary it holds words of
  (the form of each field is under Breaking, with version 2); the answers of the
  other commands are as they were.
- `whyshelf related` (#323) writes nothing and answers the approved documents a
  document or a draft is about, ranked by the tags, the words and the artifacts
  each shares with it. It takes a document of any standing (`related REQ-1`), or
  a draft that is no document yet (`--draft <PATH>`, `-` for the standard input,
  with `--tag <WORD>` and `--artifact <NAME>`, each repeatable, for what it is
  tagged with and about). A candidate is a document an approval stands about, at
  any freshness, and is given with its standing and what it shares; no score is
  given, and the order only ranks. The ranking is computed in integers only, so
  the same shelf gives the same answer on every platform. The first ten are
  shown, with how many there are and, when any is cut, the command with `--all`.
  A word of `--tag` no vocabulary has and a reference to a document that is not
  valid are request errors (exit 2), and a file of a draft that cannot be read
  is a failed run (exit 3). The root help lists `related`, and the answer of
  `schema` gains its answer.
- `mise.toml` declares the tools the checks and the site recipes run besides the
  Rust toolchain, each at one version (#340): `mise install` at the root
  installs them, and CI installs the same set. `just tools-check [<tool>...]`
  names each declared tool that is not installed and says to run
  `mise install`; `just check` runs it first for what it needs, the `just site-*`
  recipes for the site's tools, and `just pre-push` runs the site's before
  `check` starts, so a missing Hugo is told before the long check. `just check`,
  `just deny` and the site recipes now need mise.
- The macros a project vouches for (#376): a declaration may give a space a table
  `[space.<space>]` with `vouch`, a list of words the space's adapter reads, and
  `rust-test` reads three kinds: `call <path>` (a macro called where an item
  stands, in a file or a module, as `arch_lint::check!();`), `attribute <path>`
  and `derive <path>` (with
  the helper attributes it registers, as `derive serde::Serialize(serde)`). A
  word is matched with the path as the module resolves it, as the macros
  `rust-test` knows are, and what it vouches for writes no test: a file whose only
  makers were such macros is listed whole, and a test not found past them is
  absent. A call whose tokens hold a test attribute or an `include!` stays a
  maker, and the docs in the tokens of a call vouched for are read as data: a doc
  test there, or docs the scan does not read, keep the file a part. A word that is
  none of the grammar, words for a space whose adapter reads none, for a space no
  adapter offers, for one kept for later and for a text that is no space, and a key
  the table does not know are each refused with the declaration, with the place and
  the text. The answer of `map` gains
  `vouch`, the words of each space as written (empty when the declaration cannot
  be read). A binary from before this release refuses a declaration that has a
  table `[space.<space>]`.
- How a part of a listing is told and treated (#379): each part a listing could
  not list whole says what keeps it from being listed whole, `unseen_names` and
  `unnamed_docs`, or `unread`, the same words for every space. `cover` answers
  them as `kinds` of each part, and `check` and `cover` as `part_kinds` of each
  part nobody reaches (null for a name). A cover that takes its parts whole may
  write `parts = { whole = "<link>", strength = "warn" }`: under an `error` cover
  a part no document names is then listed at `warn` and leaves `check` clean, and
  its line on stderr says `(parts = { strength = "warn" })`; `strength = "error"`
  is taken only under an `error` cover, and any other word is refused with the
  declaration. A declaration without `parts.strength` is read and answered as
  before, but for the new keys. A binary from
  before this release refuses a declaration whose `parts` has `strength`.
- `doctor` answers `exemption_records` (#377): how many records of the kind
  `exempt` stand in the ledger, neither withdrawn nor set aside by the rules of
  who may decide or by a conflict; they have no effect. When there is one at
  least, its drawing says so in one line.
- Each entry of `uncovered` and `artifact_uncovered` of `check` and `cover` has a
  `detail` (#377), one sentence that says what settles the gap: for a document,
  to link it from one, or to deprecate or retire it if it is no longer wanted;
  for a name, to name it from a document or to leave it out of the selection;
  for a part, what keeps it a part, then to name it whole under the link of parts
  or to leave it out of the selection, and, when the part is held at `error`,
  that lowering the parts of the cover to `warn` lets `check` pass and leaves it
  listed as a gap.
- The answers of `stale` and `contrast` gain `passes`, and the answer of `fmt`
  gains `all_in_form` (#394), each also in the answers of the parts of `gate`:
  whether the answer passes what was asked. `passes` has the same value with or
  without `--exit-code`. `all_in_form` is read by the same rule with or without
  `--check`, of the files as they are once `fmt` is done: without `--check` the
  files it wrote are in the form, so only a file left alone keeps it false. The
  description of the field in `schema` says that
  the exit status is made from it, as the descriptions of `clean` of `check`,
  `schema_problems` of `map`, `cover` and `unlinked`, `passes` of `within` of
  `impact` and `outcome` of `gate` now say too, and the descriptions of some
  other fields that said the flag counts them now point to that field. No exit
  status and no line on stderr changes.
- A project can declare that a name with nothing there fails `check` (#326): the
  declaration takes a table `[check]` whose key `absent` is a strength, `"warn"`
  (the default: the name is listed and the check stays clean, as before) or
  `"error"`. At `error` each name a pending or approved document writes with
  nothing there is also a fault of `check`, of the new kind `absent`, so `check`
  and the gate fail; its entry of `absent` is the same and keeps the commands
  that settle it, and the line on stderr that tells it at `warn` is not written.
  The strength is one for the project and has no time. A word that is no
  strength is a problem of the declaration. A declaration with no `[check]` is
  read and answered as before; a binary from before this release refuses a
  declaration that has one. The answer of `schema` gains the table and the
  fault kind, and the help of `check` says that such a name is then wrong.
  The library gains `CheckRules` (with `read` and `absent`), `CheckDecl`,
  `CheckedNotice` (with `ALL`, `word` and `Words`) and `Schema::check_rules`;
  `FaultSeverity::ALL`, `FaultSeverity::word` and the impls of `Words` and
  `DeclWord` for `FaultSeverity`; the field `check` of `ShelfDecl`, `rules` of
  `DeclarationCheck::Checked` and the variants `CheckFault::Absent`,
  `WordAt::Check` and `WordOf::Strength`.
- A project can have `check` list, for each pending document, the related
  approved documents it has not met (#324): `[check]` takes the key `unmet`, a
  table of `candidates` (how many of the first documents of `related <doc>
  --all` are looked at, at least one, no default), `field` (the field in which a
  document names those it was read against and found unrelated, which each
  book that takes part declares as an optional `list`) and `strength` (`"warn"`
  by default, or `"error"`). A pending document has met a candidate when it
  links to it, with any meaning, or names it in that field by its key, its book
  and key, or its identity. The list is cut to `candidates` first and the
  documents met are taken out after. `check` answers it under the new key
  `unmet`: each pending document with the command that makes its ranking again,
  each candidate not met with what it shares and the ways out in words
  (`detail`), and the names of the field that name no document with why
  (`names_nothing`), which fail nothing. At `error` each pending document with a
  candidate not met is a fault of the new kind `unmet`, so `check` and the gate
  fail; at `warn` it is a line on stderr. What the field names is left out of
  the words `related` reads, in a project that declares it. A declaration with
  no `unmet` is read and answered as before, with no key `unmet` and nothing
  computed; a binary from before this release refuses a declaration that writes
  it. The answer of `schema` gains the table, the list and the fault kind. The
  library gains the module `domain::shelf::unmet` (`UnmetCheck`, `UnmetEntry`,
  `UnmetPair`, `UnmetOf`, `Way`, `NamedItem` with `read`, `NameMiss`,
  `NamedMiss` with `word`, `Met` and the function `met`), `UnmetDecl` and
  `UnmetRule` (with `candidates`, `field` and `strength`); the field `unmet` of
  `CheckDecl` and of `DeclarationCheck::Checked`, `CheckRules::unmet`, and the
  variants `CheckedNotice::Unmet`, `CheckFault::Unmet`, `NamePlace::CheckUnmet`,
  `SchemaProblem::UnmetCandidates`, `SchemaProblem::UnmetFieldUndeclared` and
  `SchemaProblem::UnmetFieldType`. `CheckedNotice::ALL` has two notices, its type
  `[CheckedNotice; 2]` where it was `[CheckedNotice; 1]`. `CheckRules` is no
  longer `Copy`.
- `judge approve` tells the list `unmet` of a pending document it approves
  (#425), in a project that declares `[check] unmet`, so that a project that
  approves before it runs `check` sees it too. At `warn` the document is
  approved, its judged entry has the key `unmet` (the same entry as `check`
  writes) and stderr has the lines `check` writes of it. At `error` it is not
  approved while it has a candidate not met: a named `judge approve` is refused
  (class `refused`, the list under the new key `unmet` of the error answer and
  each way out in `problems`) and writes nothing; `judge approve --pending`
  leaves it out with the new reason `unmet` (the list under `unmet` of the
  entry) and holds back what stands on it, and approves the others. The list
  of each document is made on the ledger the run has left, so a document the
  run approved first is a candidate of the ones after it. To approve the
  document all the same, name the other in its field: nothing new is written to
  the ledger. A document is asked when it was never approved (an approval
  withdrawn with `judge revoke` counts as never made), whatever its standing:
  `judge deny` and then `judge approve` of a document never approved asks it
  too (#430), and
  `check`, which still lists only pending documents, does not list a denied one.
  A document approved before is not asked again, whatever stands about it now,
  so `--stale` asks nothing, and a project that declares no `unmet`
  approves as before, with the same answers. The answer of `schema` gains the
  keys and the word. The library gains `UnmetTold`, `AtApproval` and
  `UnmetEntry::fails` in `domain::shelf::unmet`, `Names::keyed`, the field
  `unmet` of `Judged`, and the variants `LeftOutWhy::Unmet`, `LeftOutKind::Unmet`
  and `ShelfError::Unmet`.
- Library (#339): whyshelf-core gains `FieldKind` (with `word`), the kind of a
  type of field without what it holds, which says the word of a type, and
  `FieldType::kind`. `FieldType::word` answers as before.

### Changed

- Library (#249): `LinkKind::cover` is an `Option<BookCover>` (its strength is
  `BookCover::severity`, its selection `BookCover::selection`, a `DocSelection` of
  `WhereCondition`s), and so is the `cover` of `MapTarget::Book`;
  `CoverDecl::Table` gains the field `where_` (a `Vec<WhereDecl>`, empty when not
  written), so a struct literal of it names it; `SchemaProblem` gains
  `WhereOnArtifactLink` and `BadWhere` (with `WhereMiss`), a match that names
  every variant has to name them; `CoverAssessment::expected_of` is replaced by
  `covers_of`, which gives each covering link into a document's book with how the
  document stands (`DocCover`, `DocStands`); `GetReport` gains `covering`. The
  module `domain::shelf::doc` gains `ValueWant` (the one reading of a text as the
  value a condition wants of a field, which the filter of `status` now reads
  through), `WantMiss` and `Doc::is_expected_by`. This changes the public API: the
  release is a minor.
- Library (#420): `ShelfApp::related` takes the place as a second argument
  (`Option<&Place>`, none for no place); `StatusFilterAsk` gains the field
  `places`, so a struct literal of it names it or ends in `..Default::default()`;
  and `StatusReport` and `RelatedReport` gain `places`, what a place selected.
  The new module `domain::shelf::place` holds `Place` and `InPlace`. This changes
  the public API: the release is a minor.
- A variable of the environment that names who acts or who ran the command and
  whose value is no UTF-8 text still counts as not set, and now one line on
  standard error says so when the run starts (#351), one line for each such
  variable:
  `warning: <variable> is no UTF-8 text, so it counts as not set when a command asks for the name it gives`.
  It is written once at the start of every command, one that asks for no name
  included, and not for `--help`, `--version` or arguments the command line
  refuses. Nothing a command answers, no exit status and no record changes. The
  guide (`guide adopt`) and the site point to the help of `--actor` in place of
  naming the variable.
- Library (#351): whyshelf-infra names the two variables in `ACTOR_VAR` and
  `RAN_BY_VAR` of `shelf::system`, and reads them in `DeclaredNames`
  (`from_environment`, and `into_parts`, which gives the two names declared with
  the names of the variables that are no UTF-8 text). `Project::new`,
  `Project::for_change`, `ProjectActor::new` and `ActorError` are unchanged, the
  texts of its errors byte for byte. This adds to the public API: the release
  is a minor.
- A hash of `judge same --from` in the wrong form is refused by the argument
  parser when the arguments are read (#350), as a value of `--artifact` is: still
  a request error with exit 2, its message the parser's words
  (`invalid value … for '--from <HASH>'`) before the same sentence of what is
  wrong, and when it meets another refusal of the arguments (a missing
  reference or reason, an empty reason or name) the hash is the one reported.
  The refusal of `--from` with more than one document or file says the same line
  and now shows the usage after it. `FromHash` and `FromOfMany` are gone from the
  manual's list of the command line's own errors. Nothing else a command answers
  changes.
- Library (#350): `ShelfApp::judge_all`, `ShelfApp::moved` and
  `ShelfApp::new_docs` take a `NonEmptyVec` of their requests; `ShelfApp::same_meaning`
  takes a `SameMeaningRun`, whose `subjects` are a `SameSubjects` (`From`: one
  document or file with the earlier hash, or `Each`: one or more with none), in
  place of a list of `SameMeaningRequest`, which is removed; and
  `ShelfError::NothingRequested` is removed, since no request of nothing can be
  made. `ShelfApp::new_doc`, should its run of one answer no document, fails with
  `ShelfError::Value`, a mistake of the program. `ImpactReport` no longer holds
  the gate (its field `within` is removed): `ShelfApp::impact_within` answers an
  `ImpactWithin`, which holds the `ImpactReport` under `impact` and the gate,
  always there, under `within`, and `GateReport::within` answers a
  `PartView<'_, ImpactWithin>`. This changes the public API: the release is a
  minor.
- The manual lists the cases in which the command line itself, outside the
  errors of the library, refuses a request or fails a run (#393): each by its
  name, with the word its answer carries under `error` and when it is answered.
  A test writes the list from the one place the cases are declared, each with
  its class; before, the class of each was chosen where it was answered, and no
  list said them. No answer, line on stderr or exit status changes.
- The doc of each variant of `ShelfError` says its class (#395): a request to
  mend, a refusal or a failed run, or, for those whose class follows the kind of
  the refusal they hold or their fields, which kind has which class or which
  fields decide it. Each variant is declared once, beside what decides its
  class, and the docs and `ShelfError::class` are made from that one place;
  some docs said the class again by hand before. The variants, their fields,
  messages and sources, the conversions, `class` and the class of each error do
  not change, nor does any answer, exit status or schema.
- The docs of the library say where each port's error starts in one place
  (#396): one paragraph of the doc of each port's trait, which the doc of
  `ShelfError::Port` leads to through `ShelfPort`. It was said before in the docs
  of some methods, method by method, and for six ports nowhere. No answer, exit
  status or schema changes.
- The manual's section on the output and the exit status ends with a
  subsection, "Exit status", that states the exit statuses once (#347), in one
  table a test writes from the code: each status, the answers that end with it
  and the classes of the errors that end with it. The list of the command
  line's own errors moved under it. The sentences of the manual, the README and
  the docs of the library that stated a status by its number now say what
  happens or point to the table, and the older table in the docs of the command
  line's module, which disagreed with the manual's, is gone. Nothing a command
  does changes: no answer, line on stderr, exit status or schema.
- `check` exits 3, a failed run, when its answer cannot be written to standard
  output (#346), as every other command does: for instance on a pipe whose
  reader has gone before the answer is written, or on a full disk. It ended
  with 0 or 1 before, whether or not the answer was written. Its stderr, its
  answer and its exit when the answer is written do not change.
- The manual's section on the output and the README no longer list the keys of
  the answers by hand (#397): `whyshelf schema` gives the shape of each answer,
  and its field descriptions now say what those lists said (when a field is
  null or empty, the order of a list, which line on stderr a field's sentence
  is, what a field points to, and how the drawings of `map` and `stats` are
  written). Five descriptions no longer state an exit status by number and
  point to where it is said. A test keeps the backticked form of a hand list of
  keys out of the manual and the README. No answer, exit status or schema shape
  changes.
- The guide for contributors gives the type of a branch by the label of its
  issue (#333): `fix`, `feat`, `refactor`, and `chore` or the narrower `ci`
  or `docs`. It listed four types and left out `chore` and `refactor`, which
  merged branches carry.
- The guide for contributors says when a coding agent may push, open a pull
  request and merge (#402): only through one procedure that first confirms
  its gates (the checks, the blind review tied to a commit, its findings
  settled, the publication check, the body, who ran the records of the
  ledger, and nothing on the pull request that holds the merge back) and
  stops when one does not hold. It said that an agent hands the push and the
  pull request to a person, whatever the checks said. Releases stay with a
  person.
- The exit status of an error the command line answers is made in one place,
  from the class its answer names in `error` (#390); each caller of the
  function that writes the error set a status of its own beside that class
  before. No status, answer or schema changes.
- The guide for contributors says the order a change is made in (#385): the
  books a change touches are read before its design, the design says which
  documents change and how, and their text is written once the code is settled.
  It said the books were written before the code.
- The problem of a document whose enum value is no word at all (it does not
  follow the grammar of a word) now also says why (#322).
- The site's tool versions moved from `site/.hugo-version` and
  `site/.vale-version`, now removed, to `mise.toml`, and the composite action
  `site-tools` is gone (#340). Since Hugo 0.170 there is no extended build, so
  the site asks for plain Hugo.
- This repository's books: every finding, requirement and decision says what it
  is about with `about`, in words of the vocabulary `topics`, which gains
  `change`, `key`, `template` and `writing`; `about` is now required on those
  three books. The edits were declared with `judge same`, so no approval went
  stale (#343).
- The tests that compare a generated file with the one kept in the repository
  share one test-only crate, `whyshelf-test-support` (not published), which
  also gives every test the root of the repository (#352). Every such test now
  fails with one line-diff block per differing target, headed `--- <path>: held`
  / `+++ <path>: generated`, and the line to rerun. A missing file compares as
  empty for a whole file, a missing file with markers fails naming the path, and
  any other read or write error names the path. Only the files that differ are
  written when writing is asked, and each one written is named on stderr
  (`wrote <path>`, shown with `-- --show-output`).
- The README's tables of commands and the manual's block of commands are
  generated from the definition of the command line (#345), so `cover`, missing
  from the README, is listed, and each command shows its usage, its text and its
  arguments as the binary does. The help of an argument now ends with what it
  needs and what it cannot go with ("Needs --since.", "Not with --from."), made
  from the definition and not written in words, and a command that takes one of
  two arguments shows it in its usage (`<BOOK|--from <PATH>>`). The texts of
  `same`, `moved`, `withdraw` and `reinterpret` say what each command
  declares or does in their first line.
- `judge approve` shows the usage the command line makes, and its arguments say
  what they need as every other command's do (`--stale` and `--pending` need
  `--reason`; the documents are not needed with either); the three forms written
  by hand are gone (#353).
- A blank `--reason`, an `--actor` or `--ran-by` that is no name, a `gate
  --within` that names no reference, an `--until` that is no time and a record id
  of `judge withdraw` that is none are refused as the arguments are read, for
  every verb, with the same exit (2); the refusal comes before the project is
  read, so a line with a bad `--root` and a bad argument now reports the
  argument, and the text of the message is the command line's (#353).
- `judge approve --stale` given documents without `--pending` now says
  "--stale takes no document without --pending; name documents with --pending"
  (it said "--stale takes no document; …"), and the help of `--stale` says the
  same rule (#353).
- `judge revoke` shows `--reason <REASON>` in its usage, and its short line no
  longer says "(needs --reason)". `--actor` and `--ran-by` have one help for
  every verb (#353).
- Library: `ShelfApp::gate_tree` takes no references and `gate_change` takes a
  `NamedFrom` (the caller's references, or the trailers); `Named::of_flag` takes
  a list that is not empty and returns the references; `WithdrawRequest::records`
  is a set that is not empty; `NonBlank` and `Actor` implement `FromStr` (#353).
  This changes the public API: the release is a minor.
- The `whyshelf` command is installed with `cargo install whyshelf` (from a
  checkout, `cargo install --path crates/whyshelf`); the package `whyshelf-cli`
  holds it no more (#369). A machine that has the command from `whyshelf-cli`
  runs `cargo uninstall whyshelf-cli` first: cargo does not replace a binary
  another package installed.
- The crate `whyshelf` has a feature `cli`, on by default, that builds the
  command (#369). A library that depends on `whyshelf` writes
  `default-features = false, features = ["infra"]` to keep the adapters without
  the command's own dependencies (clap, unicode-width), or
  `default-features = false` for the core alone.
- The GitHub Action installs the crate `whyshelf`; its `version` is 0.6.0 or
  later, and an older version is installed by the action of that version
  (`ynishi/whyshelf@v<version>`) (#369).
- `whyshelf-cli` 0.6.0 is its last release: it installs nothing, and its page
  says where the command went (#369).
- The documentation is built in one run of `cargo doc --workspace --no-deps`;
  the crates and their features are in the manual's section Crates (#369).
- `rust-test` knows that some macros of crates write no test (#373): the derives
  of `thiserror`, `serde`, `schemars` and `clap`, with the helper attributes each
  registers on the item it is on, and `#[tokio::main]` (`KNOWN_INERT` on the page of
  the space). The name of a derive or of an attribute is read through the `use` and
  `extern crate` items of its module, so `use thiserror::Error;` with
  `#[derive(Error)]` is that derive, and `use std::fmt::Debug;` with
  `#[derive(Debug)]` is the standard library's and inert (it was a maker); a name
  that a glob `use` may bring in, that two `use`s bring in, or whose path starts at a
  module of the file or a name brought in from elsewhere stays a maker, whatever it is
  spelled, and the reason says which. So a file whose only makers were these is
  listed whole, a test not found past them is absent rather than one that cannot be
  told, and the docs of an item that carries them are named, their doc tests listed.
  The reading of a named test that is not found reads the attributes on its way in
  the scope of their module too, as a listing did, and so does every reading of an
  inner attribute and, for the docs, of the items in the body of an `impl` or a
  `trait`: a bare derive of a name of the standard library's under a glob `use` is a
  maker there now as well. The text of a test found is the same, so no approval goes
  stale by its text; an approval of a name that could not be told before and is
  absent or there now (one of a `#[tokio::main] fn main`, or of a doc test of an item
  that carries a derive of these crates) is read as absent or there.
- After the upgrade, run `whyshelf check`. A file that was a part and is listed
  whole now has its tests and its doc tests as names to reach: one no document
  names under the link of the cover is a gap, so name them there (a file named whole
  under the link of its parts reaches none of them) (#373).
- In a project whose declaration vouches for macros, the answer for a named name
  whose file only those macros made a part may change from one that cannot be
  told to absent, and its file is listed whole (#376). A project that declares no
  word reads as before. After declaring words, run `whyshelf check`: the tests
  and doc tests of a file now listed whole are names to reach, so name them under
  the link of the cover.
- Library: `SpaceAdapter` has `type Vouch` (`VouchesNothing`, or `Answers` with
  `SpaceVouch`); its `resolve` and `current`, `NameList::list` and
  `SpaceEarlier::resolve_earlier` take `&Vouched`, and `ArtifactSource` and
  `EarlierSource` take `&VouchedSpaces`; `Schema::declared` takes
  `VouchChecks`, and `ShelfDecl` has `spaces`; the inherent `resolve` and
  `current` of `RustTestSpace`, which would read with no word of the declaration,
  are no longer public: a project reads through the port (#376). This changes the public
  API: the release is a minor.
- Library: `PartRead::Found` holds the names found and the kinds of what keeps the
  part from being listed whole (`Unseen`, a set that is not empty);
  `UncoveredArtifact` tells its artifact and its strength through `artifact()`,
  `severity()` and `UncoveredOf`, whose `Name` is now a variant with fields (the
  artifact and its strength) and whose `Part` carries the strength of the part
  (`PartSeverity`); `ArtifactCover` answers `part_severity`, and `with_parts_whole`
  is removed (the cover takes its parts in a function of its own, which is not
  public); `PartsDecl` has the public field `strength`, so a struct
  literal of it writes one; and `SchemaProblem` has the variant `BadPartsStrength`
  (#379). This changes the public API: the release is a minor.
- The helps of the commands (#354) say each value or form in the words kept
  beside the code that decides it: the forms of a reference and of a time, the
  marks of an entry (`=`, `+=`, `,`), of a link of a book (`.`) and of the
  standard input (`-`), the default ends of a change and the default root, the
  next key and the file of a key, the default template and topic, the key of a
  trailer, the scheme of a hash and the order `judge` runs in; each parser, and
  each value name in the usage, reads the same mark. A command says each rule
  once, in an argument's help or in its long text, and no help or long text
  states an exit (but `--exit-code` and `fmt --check`) or a key of an answer.
  The manual's bullets and its section on the gate, the README, the guide for
  contributors and the site point to the helps; the tables of the templates in
  the README and in the manual, the README's example of a trailer, and the
  contributors' examples of `new` and a trailer, are generated from the code.
- `stats --since` with a value that is no time is refused when the arguments
  are read, as `judge approve --until` is; both are told in the parser's words
  (`invalid value … for '--since <SINCE>'`), still a request error with exit 2.
  The message of a time that is neither form reads `neither <one form> nor
  <the other>: …`.
- `again` of `gate` writes `--until` whenever it was given, `--until HEAD`
  included; before, a `--until` that named `HEAD` was left out as if none had
  been given. With no `--until` it is left out as before.
- Library (#354): `GitAfter` gains `Default` (no end was named; the adapter
  opens `HEAD`), and `ChangeAsk::Files` holds the end after as a `FilesAfter`
  (`ProjectRoot` or `Dir`) in place of an optional path. The words the library
  decides are constants and functions beside the code (`reference_forms`,
  `DOC_EXTENSION`, `NEXT_KEY_SAID`, `doc_file_said`, `RUN_ORDER`,
  `UPSTREAM_FIRST`, `LIST_MARK`, `WORD_MARK`, `BOOK_KEY_MARK`, `TRUE_WORD`,
  `FALSE_WORD`, `reference_words_said`, and in whyshelf-infra `time_forms`,
  `DEFAULT_UNTIL` and `PROJECT_ROOT_SAID`). This changes the public API: the
  release is a minor.
- Each command declares the types of its answers where it is defined (#338),
  and `schema` lists exactly what is declared: a command can no longer be
  written with no schema. The declarations change nothing in the answers of
  `schema` and of `schema --front-matter`, byte for byte, beside what version 2
  changes (see Breaking). The manual says that
  the answers are declared where the commands are defined and that the answer
  of `schema` has no key of its own.
- The end-to-end tests read the commands from the help the binary prints
  (#338) and keep by hand one row for each command that is not run bare. The
  commands that write nothing are all run now, `cover`, `doctor`, `guide`,
  `gate`, `rekey --dry-run` and `judge reinterpret --dry-run` among them, and
  every verb of `judge`, `reinterpret` among them, is held to take `--ran-by`.
- This repository's books name the five commands that write (`judge`, `new`,
  `init`, `fmt` and `rekey`), as the manual does; they named three.
- The end-to-end tests share one helper for the steps many files did again
  with helpers of their own (#349): to make the project, to write a file of
  it, to turn it into a repository of Git and to give the command of the
  binary on it with Git kept apart. Those helpers are gone. A test that
  writes a file in its own body does so still, and the runners that run the
  binary another way (with a build directory named, in a working directory,
  with a changed `PATH`, on no project) stay in their files.
  No test was added or removed, what each asserts is unchanged, and the files
  a test writes hold the same bytes. The home that keeps Git apart now sits beside the
  project in every test, where seven files put it inside, and the tests of two
  files that ran the binary with the Git of the machine keep it apart. The test of how
  verifications spread keeps its own project: it reads it in process and runs
  no binary.
- What each command writes is held whole by snapshot tests (#417), with the
  crate `insta`: for every command of the help, its help, its refusal of an
  option it does not know and an answer, and the errors of chosen requests,
  each as its exit status, its standard output and its standard error, in
  `crates/whyshelf/tests/snapshots/`. What is not the same from one run to the
  next (paths, identifiers, hashes, times, the version) is replaced, so a
  snapshot is the same on every machine. The recipe `rust-test` runs the tests
  with `INSTA_UPDATE=no` unless it is set, so `just check`, and CI, fail on a
  snapshot that differs or is new and write none. `insta` and `regex` are new
  development dependencies of the crate `whyshelf` only. CONTRIBUTING.md has a
  section, "Snapshots of the answers", on how a snapshot is accepted and read in
  a review.
- The guide for contributors says that the release pull request also names the
  version in the CI step of the README, and how the approvals that edit makes
  stale are kept (#310).
- The lock file leaves `serde` 1.0.229, which was yanked, for 1.0.230, with
  `serde_core` and `serde_derive` (#310).

### Removed

- `judge exempt` and `judge withdraw --surplus` (#377); see Breaking.
- In the library (#377): the module `domain::shelf::exemption` with all its
  items (`exemption_reading`, `read_exemption`, `ExemptionReading`, `Unneeded`,
  `DocUnneeded`, `ArtifactRead`, `frame_exempt`, `frame_exempt_artifact`,
  `first_exemption`, `ExemptRefusal`, `cover_of`, `artifact_cover_of`,
  `artifact_space_of`); the refusal of `cover --link`
  (`ShelfError::NotACoverLink`) still carries a `CoverMiss` (now `coverage::CoverMiss`), of two variants
  (`NotDeclaredToArtifacts`, `NoCover`). In `coverage`: `ReadExemption`,
  `ExemptionGroup`, `Surplus`, `CoverAssessment::exemptions` and
  `CoverAssessment::exemptions_of`, and the variants `NameCover::Exempt` and
  `PartCover::Exempt`. The notices `Notice::Exempt`,
  `Notice::ExemptionUnneeded` and `Notice::ExemptionRepeated`; the subjects
  `NoticeSubject::UnneededSurplus`, `UnneededHeld`, `Repeated` and `Uncovered`,
  and `NoticeKey::Uncovered`, `Unneeded` and `Repeated` (`NoticeKey` is now a
  struct of `doc`, `link` and `artifact`, what `NoticeKey::Absent` held); the
  settlements
  `Settlement::Withdraw`, `WithdrawSurplus` and `Exempt`, `WithdrawTargets`,
  `ExemptTarget`, `EffectScope::NamedRecords` and `EverySurplusExemption`, and
  `EffectWrites::Withdrawal` and `Exemption`. `Ledger::exemptions` and
  `Ledger::exemption` (`Ledger::exemption_records` counts those that stand).
  `ShelfApp::exempt`, `ExemptAsk`, `ExemptRequest` and `Exempted`;
  `ShelfApp::withdraw_surplus`, `WithdrawSurplusRequest`, `WithdrawnExemption`
  and `SurplusWithdrawn`; `ShelfError::ExemptRefused`; `ExemptEntry`,
  `UnneededExemption`, `RepeatedExemption`, `ExemptArtifact`,
  `UnneededArtifact` and `RepeatedArtifact`, the fields `exempt`, `unneeded` and
  `repeated` of `ArtifactCoverLists` and of `DeclarationCheck::Checked`, and
  `Uncovered::next` and `UncoveredArtifact::next`. The record types `Exempt`,
  `ExemptOf` and `ExemptSubject` stay, with their constructors and accessors.
  This changes the public API: the release is a minor.

### Fixed

- `impact`, `contrast` and `gate` refuse `--until` or `--index` given with
  `--before`, which they took and ignored (#345).

## [0.5.0] - 2026-12-10

### Added

- The sections of a Markdown file as artifacts (#315): the space `md-section`
  names a section by the file and the plain text of the headings that lead to
  it, outermost first, as `docs/spec.md::Rules::Retention`. A section is its
  bytes as written, from its heading to the next heading of its own level or a
  higher one, and holds the sections under it, so a document that names a
  section is made stale by an edit in it or under it and by no other edit of the
  file. The level of a heading is no part of a name, and sections with the same
  headings are one. A front matter that is closed is left out of the file before
  it is cut, by the one judgement the reader of the documents makes. The preset
  `md-section` compares bytes. A cover over Markdown files lists every section,
  and `doctor` says that a document that names a Markdown file whole could name a
  section. A binary from before this release refuses a declaration that names the
  space `md-section`.
- The formats whose parts a space will name are settled in one table (#316): a
  name is the file and a path in it, and the segments of the formats of data
  files are fixed now, so that the names written for Markdown are not read again
  under another form when those formats come. Markdown is read. TOML, JSON, lines
  of JSON and YAML are kept for later, with the spaces `toml-value`, `json-value`,
  `jsonl-value` and `yaml-value` and their endings, and no parser of them is
  added. A declaration that names one of those spaces in a link or a preset, and
  a name in a file of one of those formats, are refused with the words that
  whyshelf does not read that format yet (`check` exits 1; a command that needs
  the declaration exits 2). The reference page of the table lists each format
  with an example name.
- The shape of the three files a project writes (#273): the answer of `schema`
  has `files` with a JSON Schema (draft 2020-12) of the declaration
  `.whyshelf/books.toml`, of a record of the ledger (read only, since only `judge`
  writes one) and, with the new flag `--front-matter`, of the front matter of each
  book of the project, by its name (null without the flag). Each is made from the
  rules the reader reads the file with, so a key the reader refuses is a key the
  schema does not name; what a schema cannot say (the grammar of a name, the
  invariants of a decision) stays with the reader. The repository keeps a copy of
  each in `schemas/`, and the site has a page of the file formats with an example
  and a schema of each. The answers `schema` gave are as they were.
- `whyshelf guide adopt` (#264): how a project that already exists gets onto a
  shelf without editing its files. It brings in only what holds today, names a
  specification another tool reads by a link and does not copy it, and starts
  from a declaration of two books, `requirement` and `verification`, which the
  topic gives with the lines of `new --from` that make the first documents. With
  the declaration, `check` lists a requirement no verification reaches and a test
  no verification names as warnings, and only a group of names may write an
  exemption from them. Both examples are files a test runs. The guide also
  gives `new --from` and `judge exempt` as commands, the list of topics of
  `guide` is made from the topics themselves, and the README and the site point
  to the topic.
- The answer of `judge approve --stale` and `--pending` carries a `summary`
  beside its lists (#301): the approvals made by how each document was taken
  (pending, expired, stale), the origins they were made again under, as the
  project stood before the run, and the documents left out by the kind of reason.
  The lists `judged` and `left_out` are as they were, and the command line counts
  nothing of its own.
- Each gap, exemption no longer needed, group of repeated exemptions and name
  with nothing there that `check` lists carries `next` and `steps` (#317), as an
  origin of `stale` does: the commands that settle it, and what carrying each out
  does. A gap is settled by an exemption from its link, an exemption by its
  withdrawal, and a name an approval pinned by `moves` and `judge moved`; a name
  that only a document writes has none. Both are empty when the root is no UTF-8
  text, and `check` and `cover` then warn on stderr, as `stale` does; apart from
  that warning, the sentences on stderr and the exit code of `check` are as they
  were.
- `judge withdraw --surplus --reason` (#317) withdraws, with one revocation,
  every exemption that needs no decision: all but one of those that stand of one
  subject from one link, and the one that stays when the link reaches its subject,
  is no covering link of it any more, or its document was decided against. It
  answers each exemption withdrawn with why, and a run with nothing to withdraw
  answers `nothing` and writes nothing.

### Changed

- Releases are cut by workflows (#310). The workflow `release-plz`, which a
  person starts and approves in the environment `release`, opens the pull
  request that raises the version and, once that is merged, publishes the crates
  and pushes the tag. The workflow `release`, which cargo-dist generates from
  `dist-workspace.toml`, builds the command for Linux, macOS and Windows from the
  tag and makes the release page, with checksums and install scripts. A merge
  publishes nothing. The steps, what to do when one of them fails, and the
  settings kept outside the repository are the section Releases of
  CONTRIBUTING.md.
- The declarations that `init` writes for the templates `sample`, `qa-first` and
  `experiment` are put together at build time from parts, each written once
  (#241). They were three whole copies, and the parts they share were kept equal
  by two tests that wrote the differences out again. What `init` writes is as it
  was, byte for byte, and so are the texts of the library constants `SAMPLE`,
  `QA_FIRST` and `EXPERIMENT`; the page of each constant now shows its
  declaration whole, where only the sample's was shown. A new test holds the
  rules of the parts and the marks that the templates' own parts carry.

### Security

- The lock file takes `serde_json` 1.0.157, which fixes RUSTSEC-2026-0649 (a
  `RawValue` read from a map could hold what is no single JSON value) and
  RUSTSEC-2026-0650 (a crafted input could overflow the stack while it was
  parsed). Release 0.4.0 locked 1.0.154. An install without `--locked` already
  takes the newer one. The lock file also leaves `pin-project-lite` 0.2.17,
  which was yanked, for 0.2.19.

## [0.4.0] - 2026-12-07

### Added

- A project site under `site/` (Hugo and the Hextra theme): a home page, an
  install page and a quickstart; the manual stays on docs.rs, and the site links
  to it. `just site-check` builds it and checks its words with Vale, and the job
  `site` of the workflow `check` runs that gate. Publishing to GitHub Pages is the
  workflow `pages`, which a person starts from `main`. The writing rules for the
  site are in `site/WRITING.md`. The site also has a roadmap and pages on
  upgrading (what to do when a release raises an interpretation) and on the
  supported languages, and the issue form `language.yml` asks for a language whyshelf
  does not read yet.
- `just changes <base>` says which gates a change needs, and both the job
  `changes` of the workflow `check` and `just pre-push` ask it: `pre-push` now
  runs `check` only for a change outside the skip list and `site-check` only for
  a change the site depends on, as CI does, instead of always running `check`.
- `just rust-check` (#297): the checks of the code that `just check` makes
  (format, clippy, the docs, the tests), for the stage where the books are not
  approved yet and `just check` often cannot pass (its gate on the books fails
  while an approval the change made stale is not approved again). It runs every
  step even when an earlier one fails, so one run shows every failure. CONTRIBUTING
  ("Verification") says what to run locally at which stage.
- The space `py-test` and its preset `py-test` (#238): a Python test is named by
  its file, the classes around it and its function,
  `<file>.py::[<Class>::…]<function>` (pytest's node id without the values of its
  parameters, which are no name: name the function). The adapter runs no program:
  it reads the file with a lexer of its own (PEP 701 f-strings included, no
  recursion, no new dependency) and finds the tests by pytest's default discovery
  (`test*` functions, `Test*` classes, `unittest.TestCase` subclasses bound by an
  import, `__test__ = False`, fixtures left out). What is compared is the test's own
  text, its docstring left out, and what runs with it (below); a test not found
  where something may make one (`from x import *`, a call or a store through a
  chain that is not harmless, a name that starts with `test` bound otherwise, a base that is not trusted)
  cannot be told, with the first statement and its place. It lists the tests of the
  `.py` files a selection takes, so a link to tests may declare a cover, and
  `doctor` asks it. The rules and the limits are on the page of
  `whyshelf_infra::shelf::artifact::py_test` and in the manual. The comment of the
  templates and `whyshelf guide tests` name the preset.
- The text of a `py-test` test holds, after its own text, what runs with it from
  the test side of the project (#259). That is the context of its file (its
  imports, helpers, statements and hooks, and the header, the attributes,
  `setUp`, `setup_method` and the other methods of each class around it, the
  other tests, the classes off its way and the fixtures it does not ask for cut),
  the classes of the project its class is built on, in Python's order, the
  fixtures it asks for (by its parameters, `usefixtures`, `pytestmark`,
  `getfixturevalue`, and those that are `autouse`), found as pytest finds them
  through its classes, its module, each `conftest.py` above it and the modules
  the root `conftest.py` names in `pytest_plugins`, and the modules of the test
  side it imports, followed in turn. A file of the test side is held by its
  context, a file of the code tried by the units held of it alone. A file held
  that cannot be read, a module or a base that cannot be told, classes Python
  cannot order, a module loaded by a name that is no literal and a walk past its
  bound (128 paths asked, a path that holds no file counted, and 16 MiB of the
  files there) make a test found cannot tell. A test lives in each
  file whose tokens it holds. No release has shipped `py-test`, so its
  interpretation stays at version 1 and nothing is migrated: an approval of a
  `py-test` pin made with an unreleased build, whose test now holds more, reads
  as changed once, to be read (`diff` names the pin; the test and what it
  holds are read in Git) and approved again; a test that now
  cannot be told for what it holds (a base bound to nothing, classes Python
  cannot order, a module loaded by no literal, a file it holds that cannot be
  read, or a walk past its bound) cannot be approved until that is resolved.
  The rules and the limits are on the page of
  `whyshelf_infra::shelf::artifact::py_test`.
- In the library (#238): `whyshelf_infra::shelf::artifact::py_test`
  (`PyTestSpace`, `PyTestError`, `presets`, `PY_TEST_SPACE`, `PY_TEST_PRESET`,
  `MAX_FILE_BYTES`, `MAX_DEPTH`, `SHOWN`, `MAKER_TEXT`, `TEST_PREFIX`,
  `CLASS_PREFIX`, `TRUSTED_BASES`, `HARMLESS`, `HARMFUL_LINKS`),
  `Registry::of_tree`, the one list of the adapters of a project (it replaces
  `Registry::of_project`), and `Adapter::PyTest` with `SpacesError::PyTest`.
- `contrast --exit-code` exits 1 when the ledger before is not kept whole after:
  a record of the ledger at the base that is gone or rewritten (or one of two that
  conflict and is gone), where an approval deleted from the ledger passed `check`,
  `fmt --check` and `stale --exit-code` as a document never approved (#247). The
  answer has `ledger`, always, with or without the flag: `kept` (`whole`, `lost`,
  or `cannot_tell` when a file of the ledger that cannot be read stands where a
  record may be), `lost` (each `record` with `how`, `gone` or `rewritten`, and the
  `docs` it is about) and `unreadable`. A record the change adds is no loss, so
  `judge withdraw` and `judge revoke` pass. The ledger of a side with no
  declaration is read too, so a change that removes `.whyshelf/` fails the same;
  a ledger the adapter cannot read there is now exit 3, where that side was only
  its own answer. To gate a pull request, add `whyshelf contrast --since "$(git
  merge-base origin/main HEAD)" --exit-code` to the CI of the README, with a
  checkout deep enough to reach the base. In the library: `domain::shelf::kept`
  (`kept`, `Kept`, `LedgerSide`, `LostRecord`, `LostHow`, `UnreadFile`),
  `domain::shelf::ledger::changes` (`RecordChanges`, `RecordChange`),
  `UnreadableRecord::unread_file` and `ContrastReport::kept`; `impact --within` now reads a record as unchanged when
  the hashes of the records of its identity are the same at both ends, so taking
  away a copy of a record that is already there no longer reaches its document.
- `whyshelf gate [--since <rev> [--until <rev> | --index] | --before <dir>
  [--after <dir>]] [--within <ref>...]`: the gate on a change in one answer
  (#270). Its parts are `check`, `form` (`fmt --check`), `approvals`
  (`stale --exit-code`), `ledger` (`contrast --exit-code`) and `within`
  (`impact --within --exit-code`); each part has a `verdict` (`passes`, `fails`,
  `skipped` with `why`, `fault_of_change`, `unanswered`) and, when it was
  answered, the `answer` the command alone gives. With no base, the ledger and
  `within` are skipped (`no_base`). The answer has `outcome`, `passes`, `change`,
  `named`, `again` (the line that runs the gate again, or why it cannot be
  written) and `text`, the same answer in words as Markdown (`jq -r .text`):
  what does not pass, the approvals that no longer hold with the command that
  settles each, and what the change reaches outside the documents it names. It
  exits 1 unless the gate passes; there is no `--exit-code`.
- A change says which documents it is meant for with the commit trailer
  `Whyshelf-Within: DEC-3, REQ-4` (#270). `gate` reads the trailers of the
  commits from the base to the end of the change, those of a merged branch too,
  and asks `within` about them; `--within` wins over the trailers, and with
  neither the part is skipped (`none_named`) and the answer says so. References
  are split at spaces, line ends and commas, in a trailer and in a value of
  `--within` alike. A word that is no reference, and a reference that names no
  document, are faults of the change that name the commit.
- The answer of `check` has `faults`: each reason it does not pass, with a
  `kind`, a sentence in `detail` and the fields that name what it is about
  (#270).
- A composite action at the root of the repository, `ynishi/whyshelf@v<version>`
  (#270): it installs `whyshelf-cli` at the `version` given (required), finds
  the base of a pull request, a merge group or a push, fetches the history it
  needs, runs `whyshelf gate`, writes `text` to the summary of the job and fails
  unless the gate passes. Inputs `run`, `version`, `install`, `base`, `within`
  and `root`; outputs `base`, `base-state`, `answer` and `exit`. A base that
  should be there and cannot be fetched fails the step. The README's "In CI"
  shows the workflow.
- In the library (#270): `domain::shelf::change_gate` (the parts, their verdicts
  and the outcome of a gate), the exported macro `for_each_part!`, the one list
  of the parts of the gate, from which `Part`, `Part::ALL`, `Part::word` and the
  CLI's `parts` are made; `ShelfApp::gate_tree` and `gate_change` with
  `GateReport`; `BooksCheck::faults`, `Health::faults` and `LinkCover::problem`;
  and, in `whyshelf-infra`, the reading of commit trailers over a range.
- A project may say who may commit what under which name, in
  `.whyshelf/commits.toml` (#269): `keepers`, the identities whose commits may
  change the file, and each `[[identity]]` with its `id`, its `emails` (the
  author of a commit, compared without case), the actor `names` it writes as
  itself and, when it may, `ran_for = { names, kinds }`, the actors and the kinds
  of record it may write for a person, naming itself in `ran_by`. `contrast`
  answers `committed`, always: for each record the change adds, each file of
  the ledger it adds or changes that cannot be read, and its change of the map,
  whether the commits that wrote it are of an identity the map of the base
  allows. `verdict` is `no_rule` (the base has no map), `admitted`, `refused` or
  `cannot_tell`; `base` says the state of the base's map; `units` lists each
  with its commits and what the map says of each. What the rule cannot attribute
  does not pass: content only the resolution of a merge made, a path through a
  link, a history cut short, an end in the index or a directory. `contrast
  --exit-code`, and so the ledger part of `whyshelf gate`, now exits 1 unless the
  ledger is kept whole and `committed.verdict` is `no_rule` or `admitted`. A
  project with no `commits.toml` is asked nothing, as before. The rule guards a
  project whose agents commit under an identity of their own and whose host asks
  a code owner's review for `.whyshelf/`; an agent that commits under a person's
  own Git settings is, to Git, that person. The README's "Who may decide" and
  `whyshelf guide commits` say the promise and the way out of each answer.
- `check` reads the map (#269): `commits_problems` lists a map that cannot be
  used or is reached through a link, each a fault of kind `commits`, and a map
  in the work tree that version control leaves out is a fault of `ignored` with
  the part `commits`.
- `whyshelf guide commits` (#269).
- The known ways a change could pass the gate are one list (#268), the constant
  `ENTRIES` of `crates/whyshelf-cli/tests/gate_scenarios.rs`: each entry says the
  change, the answer the gate must give (the parts that fail and what they name,
  or that it passes) and the decision whose rule gives it, and a test runs
  `whyshelf gate` on every entry. The site's page "Ways past the gate" shows the
  list, from data generated from it that a test holds to it
  (`WHYSHELF_BLESS_DOC_LISTS=1` rewrites the generated files). CONTRIBUTING says
  how to add a way.
- In the library (#269): `domain::shelf::commits` (the map and its problems),
  `domain::shelf::committed` (the units of a change and their verdicts),
  `domain::shelf::stored` (`StoredContent`, `StoredAt`), `ContrastGate`, the
  ports `ShelfCommits`, `CommitsRead` and `ChangeWriters`, and
  `ContrastReport::committed` and `gate`.
- `judge reinterpret` migrates the pins of a space that keeps the version of its
  interpretation before its current one (`js-test` keeps version 1): it reads the
  content now under the version a pin was made under, and raises the pin when the
  hash that version makes is the one pinned, or one a `judge same` joined to it,
  since the content did not change since the approval. Any other such pin stays
  stale, and the answer lists it under `kept_stale` with `why`
  (`earlier_differs`, `earlier_absent`, `earlier_untold`, `not_kept`,
  `comparison_changed` or `untold_now`). No other command reads under an earlier
  version (#259).
- `judge reinterpret --dry-run`: the same run, which asks who acts (`--actor`,
  `WHYSHELF_ACTOR` or `git config user.name`) and makes the same records, and
  writes none. The ids and the time of the records it shows are not those a later
  run that writes uses (#259).
- New fields of the answer of `judge reinterpret`, whose other fields (`doc`,
  `approval`, `pins`, `record`) and version are unchanged: `mode` (`written` or
  `dry_run`), `kept_stale`, and for each declaration `raised`, each pin by `kind`
  (`own`, `upstream` or `artifact`, an artifact with its `raise` by `why`: `same`,
  `same_under_earlier` or `kept_meaning_under_earlier`, the last two with the hash
  under the new version), and `hashes_record` (#259).
- A record of a new kind, `reinterpreted_hashes`, which `judge reinterpret` writes
  in the same run as the declaration it names, and before it: for each pin whose
  space it raises, the hash under the version raised to and where that content is
  read back (`now`), or that the hash is the one pinned (`pinned`). The declaration
  keeps the form it always had. A step that raises an artifact pin's space applies
  only when its pair is whole, and of two whole declarations of one step the later
  applies. The rule of `.whyshelf/commits.toml` reads a record of the new kind as
  of the kind `reinterpret`, as the admission of the ledger does. A whyshelf of 0.3.0 reads the
  kind as of a newer form, and its `judge` refuses to write (#259).
- `get <doc>` answers `settled`, left out when empty: the declarations of a
  reinterpretation of its approvals that another declaration of the step settles
  (`superseded`), the records of hashes no declaration that stands uses (`unused`),
  and the entries of a record that name no pin raised (`entry_ignored`), each by
  `how`. `get --approved` and `doctor` do not answer it, and no cause carries it
  (#259).
- In the library (#259): `SpaceEarlier`, `NoEarlier` and `EarlierWay`, the port
  `EarlierSource`, `ReinterpretMode` and `ReinterpretAnswer`; in the domain
  `EarlierAsks`, `EarlierAnswer`, `EarlierReadings`, `KeptInterpretations`,
  `drift::WayOut`, `drift::EarlierCheck`, `ReinterpretedHashes`, `RaisedEntry`,
  `RaisedHash`, `RaisedStep`, `SettledReinterpretation`,
  `ReinterpretationWarning`, `PinRaise`, `SpaceRaise`, `KeptPin`, `KeptStale`,
  `Reinterpretation`, `Candidates`, `Declared`, `EffectiveArtifact`,
  `ApprovalView::effective_artifact`, `ReadPin::seen`, and `Ledger::raised_step`,
  `settled_of`, `reinterpretation_warnings`, `earlier_asks`, `reinterpretation`
  and `reinterpret_candidates`.
- `rust-test` names doc tests (#207): `src/lib.rs::Shelf::open#1` is the first doc
  test of the docs of `Shelf::open` in that file, counted in the order of the file;
  the page of `whyshelf_infra::shelf::artifact::rust_test` gives the names. A doc
  test is a code block rustdoc runs, read as rustdoc 1.95.0 reads one (its Markdown
  by `pulldown-cmark` 0.11.3, a new dependency), and its text is the block's info
  string and its lines, so an edit of the prose around it, of another doc test or
  of the item it documents changes nothing, and an edit of its code or of its info
  string (`compile_fail` to `no_run`) does. A block
  under a `cfg` that is false for doc tests (`#[cfg(test)]`,
  `#[cfg(not(doctest))]`) or on a test function is none. A doc test is there only
  in a file a library compiles whose doc tests `cargo test` runs (not one with
  `doctest = false`), under no `cfg` it cannot evaluate (a feature, a target);
  elsewhere it cannot be told. It is listed with the tests of its file, so a cover
  of a link with the preset `test` expects it to be named. A doc test the scan does
  not name (on a field or a variant, in a function body, a macro call or an
  `extern` block, in an `impl` whose self type it cannot read, on an item with an
  attribute macro or a derive of a crate, whose expansion may change its docs, or
  in a block whose info string rustdoc may read otherwise, such as an error code
  or `compile_fail` beside another word) and docs it does not read
  (`#[doc = include_str!(…)]`, a `doc` that is no string literal, a `doc` under a
  `cfg_attr`, a `#[doc = "…"]` over more than one line, a block doc comment) make
  the listing of the file not whole, and a doc test not found there cannot be
  told. The rules and the limits are on that page.

### Changed

- `just books` runs `whyshelf gate`, where it ran `check`, `fmt --check` and
  `stale --exit-code` one after another, and the job `changes` of the workflow
  `check` finds its base with the action (#270). `whyshelf guide` gives the gate
  as that one command.
- In the library (#270): `ChangeAsk` and `GitAfter` are in `whyshelf-core`
  (`app::shelf`); the old path in `whyshelf-infra` still names them.
- In the library, breaking (#269): `BooksCheck` is a struct of `commits` and
  `declaration` (`DeclarationCheck` holds what `BooksCheck` was), `books_check`
  and the gate ask for `ShelfCommits` too, `LedgerContents` has `files` and
  `UnreadableRecord` has `stored`. An implementer of the ports adds
  `ShelfCommits`, `CommitsRead` and `ChangeWriters`.

- The lists of spaces and presets in the README, the manual and the page of the
  artifacts are generated from the registry between markers, and the test
  `crates/whyshelf/tests/doc_lists.rs` holds them to it; `WHYSHELF_BLESS_DOC_LISTS=1`
  rewrites them (#238).
- `rust-test` lists through the one listing of the spaces of tests, which reads
  each file within the bounds and makes the parts; what it answers is unchanged.
  Only the thread of the work: a file of at most 1 MiB is walked where it is asked
  for, and a larger one on a blocking thread (#238).
- `check` exits 1 for a book whose directory is not there or is no directory
  (#245), and for a link of a pending or approved document that cannot be
  followed, of any meaning (#246). On an existing project this can newly fail
  `check`: a mistyped `dir` (correct it), an empty book directory Git did not
  keep (put a file in it; `init` now writes an empty `.gitkeep`), or a link to a
  key no document has (correct the key). An `informs` link to a key no document
  has is an error as a `depends` or `replaces` one is; a document denied,
  deprecated or retired has its faults listed (`counts` is `aside`) and counted
  for nothing. A link into a book whose directory is not there cannot be
  followed for that reason (`no_book_dir`). No approval goes stale on upgrade: no
  hash, pin or record changes, and no version of the interpretation is raised.
- `init` makes the directory of every book the declaration names: a book that
  gets no document gets an empty `.gitkeep` in its directory, written create-only
  with the other files; a `.gitkeep` already there is kept as it is and is no
  obstacle.
- A directory of a book that is a file is an answer of `check` (exit 1) and a
  fault in `health` instead of the failed run (exit 3) every reading command made
  of it.
- The answers (version 1, fields and words only added): `health.book_dirs` in
  every answer that carries `health`; `check.unresolved`; the notice kinds
  `depends_unresolved` and `replaces_unresolved` beside `informs_unresolved`, each
  with `counts` and `aside` (and `severity` when it counts); `new`'s
  `unresolved_links` carry `means`; `stale` writes a line on stderr for each
  directory that is not there, first. In the JSON Schema of `check`, `cover` and
  the notices, the `severity` fields are now the words of one enum, with the same
  two words; `contrast.strength` and `map.cover_severity` are unchanged.
- In the library: `DocSource::read_docs` takes `&[NamedRange]` and gives
  `Vec<RangeReading>` (the range asked and `DirFound`: `Listed`, `Missing` or
  `NotADirectory`), `DocSource::forms` takes `&[NamedRange]`, `Schema::ranges`
  returns `Vec<NamedRange>`, `Shelf::build` and `Shelf::artifact_asks` take
  `RangeReading`s, `Notice::InformsUnresolved` is replaced by
  `Notice::LinkUnresolved`, `UnresolvedWhy` gains `NoBookDir`, `Health` has
  `dirs`, `BooksCheck::Checked` has `unresolved`, and `Created::unresolved` lists
  `UnresolvedIn` (with the meaning). A type of your own that implements
  `DocSource` does not build until it takes the new arguments and answers. New:
  `Shelf::dir_faults`, `Shelf::dir_of`, `Doc::unresolved_links`,
  `Assessment::link_faults`, `Assessment::dir_faults`,
  `Propagation::when_unresolved`, `FaultSeverity`.
- `check` exits 1 when Git leaves out the declaration or the ledger (#248):
  `ignored` names each part, what was asked, and the rule with its file and line,
  and says how to mend it. A link on the way is followed as the readers follow
  it: one that stays inside the project is asked about where it leads (and the
  link itself), and one that leads out of the project or nowhere is a fault of
  its own (`why` is `beyond_link`), since Git keeps the link and not what it
  points to. A record that is itself a link is asked about the same way, committed
  or not. A record not ignored and not yet committed is no fault, and a
  project outside a Git repository is not asked (`ignored.state` is
  `not_a_repository`; `no_git` when no git can be run, with a note on stderr). A
  repository Git refuses to read (an unsafe owner, a broken `.git` file) is a
  failed run (exit 3), never a pass. On an existing project this can newly fail
  `check`: a `.gitignore`, `.git/info/exclude` or global excludes file whose rule
  matches `.whyshelf/` (change the rule so that the declaration and the ledger
  are left in, and commit them), or a `.whyshelf` that is a symbolic link out of
  the project. No approval goes stale on upgrade: no hash, pin or record changes,
  and no version of the interpretation is raised.
- In a repository Git is there for and cannot read (an owner it does not trust,
  a broken `.git` file, a place it may not look), `judge approve` now fails the
  run (exit 3) and writes nothing, where it wrote an approval with no address and
  no revision; so does `judge approve` where HEAD was born and cannot be read (a
  broken or unreadable branch ref), which before was taken as a repository with
  no commit yet. The other judgements (`deny`, `deprecate`, `retire`, `revoke`)
  carry no address and are written as before. `check` and `init` fail the run too
  (nothing written). The reading commands are unchanged. A project outside a
  repository, or where no git can be run, reads as before.
- A CI job whose checkout belongs to another user than the one that runs
  whyshelf (a container, for example) now gets exit 3 from `check` and
  `judge approve` where Git refuses the repository as unsafe: set
  `safe.directory` for the checkout
  (`git config --global --add safe.directory <path>`), as Git asks.
- `init` answers `commit`, the files it wrote, and `ledger`, the directory whose
  records `judge` writes, and warns on stderr when Git leaves out the declaration
  or the ledger.
- The answers (version 1, fields and words only added): `check.ignored` and
  `init.ignored` (`state`, `faults` with `part`, `why`, `asked`, `rule` or
  `link`, and `detail`), `init.commit`, `init.ledger`; an entry of `asked` has
  `at` where a rule matched past a link inside the project, and `link` has `path`
  and `leads` (`outside`, or `nowhere` for a link that is broken or cannot be
  followed). Where the project root is a subdirectory of the repository, a link
  out of the root is `outside` even when it stays in the repository. `rule.file`
  is as Git names it: a global excludes file is named by its own path, often an
  absolute path in the home directory.
- In the library: `books_check` needs the new trait `ShelfSharing` (a
  `ShelfRead` with a `SharingSource`), and `init` needs it beside `ShelfWrite`; a
  type of your own that implements only `ShelfRead` builds as before.
  `LedgerAppend` has `dir`, so a type of your own that implements it does not
  build until it gives one. `BooksCheck::Checked` has `sharing`, `Initialized`
  has `commit`, `ledger` and `sharing`. New: `SharingSource`, `ShelfSharing`, the
  module `domain::shelf::sharing`.
- Where Git is there and cannot read the repository (an owner it does not trust, a
  broken `.git` file, a place it may not look), the reading commands now say so
  once on stderr, with Git's words (`warning: git cannot read the repository,
  ...`), where they read it as no repository and said nothing (#261). Their exit
  codes and JSON answers are as before: content read there has no address to read
  it back by, the listing of the space `file` (and of `rust-test` and `py-test`)
  cannot be made and now says what Git said, `get --approved` and `diff` cannot
  read content back (`address_not_readable`), and `moves` lists the files without
  Git and its rename note is `history_unreadable` with Git's words, where it said
  `no_repository`. Where a filter driver the settings define cannot be shut out,
  the reading commands now say once that no address is named. `get --approved` and
  `diff` now tell apart content Git does not hold (still `address_not_readable`,
  said nothing) from an object Git holds and cannot read (`address_not_readable`,
  and the warning with Git's words) and from content larger than they read back
  (`address_not_readable`, and a warning that it is held back). Outside a
  repository, or where no git can be run, nothing changes and nothing is said.
  `check`, `init` and `judge approve` stop there as before (exit 3); `judge
  approve` now stops at the address it cannot name, with Git's words, before it
  asks for the revision. Where Git writes other lines around the reason it stops
  for (a warning before it, or a hint on how to add an exception after it), the
  words `check`, `init` and `judge approve` carry are now the line Git stops with
  (`fatal: ...`), where they were the first line Git wrote.
- In the library: `StateRead::addresses`, `DocSource::addresses`,
  `SpaceReadBack::read_back` and `ContentStore::read_back` answer a `StoreAnswer`
  (`Found`, `NotKept`, `Withheld`, or `Refused`); `SpaceAdapter::resolve`,
  `ArtifactSource::resolve`, `NameList::list`, `ArtifactSource::list`,
  `SpaceSuggest::suggest` and `MoveSource::suggest` answer a `Noticed`;
  `TreeFiles` has `Refused`; `ShelfError` has `StoreRefused`; the reports that
  carry `health`, and `BookLinksReport`, carry `notice`. `Health` and
  `ArtifactReadings` are unchanged. A type of your own that implements one of
  these traits does not build until it answers the new type (`Noticed::quiet` and
  `StoreAnswer::NotKept` keep its old answers). In `whyshelf-infra`, the readers of
  `Git` (`blob_names`, `work_tree_files`, `renames_since`, `read_blob`,
  `read_blob_within`) and `Listing`, `RenamesSince`, `Rename` are no longer public.
  New: the module `domain::shelf::store`.
- `js-test` (its interpretation goes to version 2: "Interpretations" below): the
  text of a test holds, after its call, what runs with it from the test side of
  the project. That is the context of its file (its imports, helpers, constants,
  hooks and `vi.mock` / `jest.mock`, and the head and the hooks of each
  `describe` around it, the other tests and the `describe`s off its way cut), the
  files of the test side it loads by a literal relative specifier (by their
  context, followed in turn), a file js-test does not lex by the sha256 of its
  bytes, a relative path of the test side that holds no file by its absence, and
  the manual mock under `__mocks__` of a module it mocks. A relative specifier that
  ends in `.js`, `.jsx`, `.mjs` or `.cjs` is also looked for under the TypeScript
  endings a runner may load for it (`.ts` and `.tsx`, `.tsx` and `.ts`, `.mts`,
  `.cts`), and every such file there is held, with the file as written when it is
  there too (#305). A test lives in each
  file whose tokens or bytes it holds. A `require` or `import()` of no literal, a
  file held that cannot be read and a walk past its bound (128 paths asked, a
  path that holds no file counted, and 16 MiB of the files there) make
  it cannot tell. A helper imported through an alias of the compiler or the runner
  (the `paths` or `baseUrl` of `tsconfig.json`, Vitest's `resolve.alias`, Jest's
  `moduleNameMapper`) is read as a package, and not held (#308). The rules and the
  limits are on the page of `whyshelf_infra::shelf::artifact::js_test` (#259).
- The cause `artifact_reinterpreted` of a pin whose space keeps the version it was
  made under says so in its `detail` and points at `judge reinterpret --dry-run`,
  and so does the refusal of `judge same` for such a pin (#259).
- `check`'s warning on stderr counts the pins `judge reinterpret` raises in two
  numbers, those that hold as they are and those it checks under the version
  kept, and names each raise that is not whole, of an approval that stands, with
  `judge reinterpret` as the way out. The answer of `check` is unchanged (#259).
- In the library, breaking (#259): `SpaceAdapter` has `type Earlier` (`NoEarlier`
  for an adapter that keeps no earlier version) and `ShelfRead` has
  `type Earlier: EarlierSource` with `fn earlier()`; `Interpretations::new` takes
  the versions kept; `ReinterpretRequest` has `mode` and `ShelfApp::reinterpret`
  answers a `ReinterpretAnswer`; `Ledger::reinterpretable` is replaced by
  `Ledger::reinterpretation` and `Ledger::reinterpret_candidates`, and
  `Reinterpretable::pins` holds `PinRaise`; `Record` has `ReinterpretedHashes`. A
  type of your own that implements these traits does not build until it names
  them.
- `rust-test` (its interpretation goes to version 2: "Interpretations" below): a
  module a test holds is taken by its place in its target's tree (#242). Of two
  inline modules of one path under their own `cfg`, each is held; a module reached
  from a file of two targets is followed in each; and a file read as a module under
  two compiles (always, and only under test) is a part under each, the one compiled
  always first. Each part is a line `@ <file> <module>` and its text, so two parts of
  one module are two such lines. A test that reaches none of these keeps its text.
  A file and a path read under two compiles count once toward the bounds of a tree;
  where one of the two declarations is by `#[path]`, the modules that file declares
  out of line may be two files, each counted, or one that cannot be read, so such a
  tree may now pass its bounds, or a test reach a module that cannot be read, and
  its tests cannot be told.
- After the upgrade, a cover of a link with the preset `test` lists the doc tests of
  the files it takes (#207): one no document names is a gap, a file named whole
  under another link because `rust-test` listed no test in it now lists some, and an
  exemption of a part stands no more once a doc test is found in it. Name the doc
  tests, or name the file whole where it is a part.
- The reason `rust-test` gives for a text that is no name of the space points at
  the page of the space (`no test name (a test function or a doc test of the space
  rust-test, as its page names them)`) instead of writing the grammar (#207).
- In the library, breaking (#242): `RustTestSpace` keeps version 1 of its
  interpretation (`type Earlier = Answers`, and it implements `SpaceEarlier`).

### Fixed

- `check` passed when the `dir` of a book named no directory, counting the book as
  no document, and the answers that failed for it never named the directory
  (#245).
- A link to a key no document has passed `check`, and each command told it by a
  filter of its own: `informs` as a notice, `depends` only once approved,
  `replaces` nowhere (#246).
- `check` passed while Git ignored `.whyshelf/`, so the gate read a declaration
  and a ledger a clone does not have; it now fails. `fmt --check` and
  `stale --exit-code` still answer as before and do not ask Git (#248).
- `py-test` read a class built on a base of the project, imported from another
  module, as one that may be a test class, so its file was a part of a listing
  that naming every test under `cases` could not clear. It now reads the base of
  such a class through the modules of the project it is imported from (bounded:
  `MAX_BASE_HOPS`, `MAX_BASE_FETCHES` and `MAX_BASE_BYTES`, new in the library),
  so a class built on a project's own `TestCase` base is a test class: its file
  is listed whole where nothing else may make a test, and a test not found under
  it is absent rather than unknown. Nothing that was there or absent changes, no
  file listed whole becomes a part, and no interpretation is raised. The bases
  are read only for a class whose file is a part without them, and a listing
  counts the bytes of those modules among its bytes in all, so a selection near
  that bound may now stop sooner. A base imported under a name that starts with
  `Test` is not helped: the import stays a statement that may make a test. A
  class whose name starts with `Test` and that has a constructor, one with no
  `test*` function of its own, and one whose bases reach no test case or hold
  `__test__ = False` are read as before; the page of `py_test` lists these
  limits (#262).
- The manual (the crate docs of `whyshelf`) described the spaces `rust-test`,
  `js-test` and `py-test` as they were before a test held what runs with it: that
  nothing outside a test's call, its own text or its test part counted, and that a
  Python class was a test class only by a base of `unittest` bound by an import. It
  now says what each holds and what it cannot tell, as the page of each space does,
  and that the preset `test` takes doc tests; the README's line on `rust-test` too.

### Interpretations

- `js-test` goes from version 1 to version 2: the text of a test holds what runs
  with it from the test side of the project ("Changed" above), so that an edit of
  a hook, a helper, a module of helpers, a fixture file or a manual mock a test
  runs with makes it stale. Nearly every approval of the text of a test (`bytes`,
  `lines`) gets another hash; one of `presence` does not (#259).
- `rust-test` goes from version 1 to version 2: a module a test holds is taken by
  its place in its target's tree ("Changed" above), and doc tests are names of the
  space ("Added" above). The text of a test changes only where it reaches two inline
  modules of one path, a module through a file of two targets, or a file under two
  compiles; a test whose newly held part reaches a module that cannot be read, or
  whose tree now passes its bounds, cannot be told. A doc test was no name under
  version 1, so no approval holds one (#242, #207).
- Migrate with `whyshelf judge reinterpret --dry-run`, to see what it raises, then
  `whyshelf judge reinterpret`. It reads each such pin of `js-test` or `rust-test`
  under version 1, which this release keeps, and raises the pins whose content did
  not change since the approval; a test whose content changed stays stale, listed
  under `kept_stale`, to be read (`diff` names the pin; the test is read in
  Git since the approval) and approved again. The migration takes
  in, unseen, what a test holds that version 1 did not read as it is now (for
  `js-test`, a helper or a hook; for `rust-test`, the other of two modules of one
  path, a module reached through a second target, or the part of a second compile),
  since version 1 did not read it (#259, #242).
- Upgrade the team and CI before the migration is run. On a migrated ledger a
  whyshelf of 0.3.0 reads the declaration of version 2 and refuses every command
  that reads the shelf (exit 2, naming the whyshelf to install), and its `judge`
  refuses to write while a record of kind `reinterpreted_hashes` is there. A pin of
  `js-test` or `rust-test` approved with this release, a doc test among them, is of
  version 2 too, so 0.3.0 refuses such a shelf whether it was migrated or not. If a
  declaration is withdrawn and no earlier whole one is left, the pin is of version 1
  again: 0.3.0 may then answer it fresh, where this release answers
  `artifact_reinterpreted` (#259, #242).
- A run that stopped before writing both records leaves one of them: `check` warns
  of a declaration alone, and a record of hashes alone raises nothing; run
  `judge reinterpret` again (#259).
- Two branches that each ran `judge reinterpret` and are merged: the later raise
  applies. A test that then reads changed is shown with the earlier raise as
  `superseded` under `settled` in `get <doc>`. When the content the earlier
  branch raised is the one meant, read it and approve it again (#259).
- Version 1 of `js-test` and of `rust-test` is kept for the migration alone. Each is
  removed at the next raise of its space or before 1.0, whichever comes first, and
  the changelog of the release before its removal says what to run first (#259,
  #242).

## [0.3.0] - 2026-12-04

### Added

- In the library (#230): `shelf::init::VERIFICATION_TESTS`, the one text of the
  links of a verification to tests, which `SAMPLE`, `QA_FIRST` and `EXPERIMENT`
  end with.
- `whyshelf guide [<topic>]`: the guide in the binary, the commands in the order
  of the work, as `text` in its JSON (`jq -r .text`) with the `commands` it gives,
  each made from the command line. Topics: `start`, `write`, `before-change`,
  `after-change`, `wide`, `tests` (how a verification names its tests, and how a
  shelf moves from files named whole to test functions, moved here from the
  README) and `project` (#232).
- Each origin of `stale` carries `steps`, the commands of `next` each with what it
  does (`effect`: `scope`, `writes`, `expiry`), and the answer carries `guide`, the
  command that opens the topic `after-change`. `init`'s `next` ends with the topic
  `project` (#232).
- In the library (#232): `Settlement::effect` with `Effect`, `EffectScope`,
  `EffectWrites` and `EffectExpiry`.
- `whyshelf doctor`: the signs of what the shelf costs to keep, each a fact of the
  ledger, the declaration or a listing, with the commands to look further
  (`next`). `whole_files`: a document names a file whole where another space
  lists names in it (as `rust-test` lists test functions), and names none of
  them, with how many approvals made again the file is an origin of; a part that a
  cover lists (as `cover` lists it) and takes whole through that link is not one,
  and a file the selection of the cover does not take is. `unlisted`: a space could
  tell no name of such a file (it listed nothing, a listing cut short or in parts
  found none, or the file could not be read), which is never read as a file with
  no name in it; a part a cover takes whole is not one. `again_undeclared`: a document or an artifact changed
  under two approvals made again or more, and no `judge same` or `judge moved`
  names it. `shared_artifact`: an artifact several documents stand on changed
  under an approval made again. `absent`: a pinned name with nothing behind it
  now. Each kind is told the costliest first (a tie by its key), and `doctor`
  shows the first 20 of each kind: `counts` has, per kind, `total` and `shown`,
  `next` the command with `--all` when some are cut, and the text says how many;
  `doctor --all` shows every one. It writes nothing and exits 0 whatever it finds.
  `stats` is unchanged: the approvals made again per file named whole are `again`
  of `whole_files` (#232).
- In the library (#232): `domain::shelf::doctor` (`findings`, `Finding`,
  `Findings`, `FileListing`, `FileListings`, `ListingAsks`, `PartsTaken`,
  `WholeListing`, `AGAIN_AT_LEAST`), `ShelfApp::doctor` with `DoctorReport`,
  `Ledger::declarations_naming_doc`, `Ledger::declarations_naming_artifact`,
  `GoneNames::names` and `Schema::parts_cover_selections`.
- `whyshelf contrast`: two revisions of the project side by side, read the way
  `impact` reads a change (`--since` with `--until` or `--index`, or `--before`
  with `--after`), each by its own declaration and ledger. Every document is on
  the side or sides it is on (`sides`, `on`: `before`, `after` or `both`), with
  its `file`, `standing`, `holding` and the names that cannot be told there, and
  whether its `content` is `same`, `differs`, `unreadable` or on `one_side`; one
  the same in every way at both is counted in `hidden` (listed with `--all`).
  Each book carries its documents by standing and how many cannot be told; each
  covering link its gaps at each side and `only_gaps`, those at one side only. A
  side with no declaration, or one that cannot be used, is told in
  `declared_before` or `declared_after`, and the exit is 0 whenever it answers
  (#115).
- In the library (#115): `domain::shelf::contrast` (`contrast`, `EndView`,
  `ContrastRow`, `SideDoc`, `DocFile`, `Content`, `BookContrast`, `BookSide`,
  `LinkContrast`, `LinkSide`, `CoverListing`, `GapsCompared`, `OnlyGaps`), `domain::shelf::sides`
  (`OnSides`, `On`), `schema::Undeclared`, `ShelfApp::contrast` with
  `ContrastReport`, and `ShelfError::NoDeclaration`.
- Each origin of `stale` carries `withheld`: the approvals by name that would
  settle it and the frame refuses now, each with the document it would be of
  (`doc`), which approval it is (`approve`: `pending`, `as_another` or `until`)
  and why the frame refuses it (`detail`). No command is written for one, and
  each is also a line on stderr; before, such an approval was dropped from
  `next` without a word (#184).
- `check` and `health` list, for each invalid file, `sides`: the identities the
  sides of a merge conflict in it show, when each shows one and they differ
  (empty for any other file). `reach` and `units` count such a file in `untold`
  as `sided`, with a warning on stderr, and the gate of `impact --within` lists
  it in `unreadable` as `sided_before` and `sided_after` and does not pass while
  one is there (#217).
- In the library (#217): `ReadId::OneOf` of a `Sides`, made by
  `ReadId::of_sides`; `MayHold`, the files that may hold a document no file
  carries; `Resolution::Shown`; `DocProblem::MaybeDuplicateId`;
  `InvalidDoc::sides`; and `sided` of `Unwalked`, `Unjoined` and
  `within::Unreadable`.
- Each entry of `unknown` of `check` and `stale` carries `kind`, why the name
  cannot be told: `told`, `no_answer`, `not_asked`, `not_a_name` or
  `not_of_sources`; the last has `read` (what was read), `reason` (`differs` or
  `gone`, each with `file`, `no_trace`, or `unread` with `what`) and `hint`
  (what to do) (#225).
- The contract of an adapter has a fourth promise, of its sources, and each
  adapter's page a heading `What it stands on` (#225).
- In the library (#225): `Untold::NotOfSources` of a `NotOfSources`, with its
  `NotOfSourcesWhy`, and `ArtifactReading::not_of_sources`.
- In the library (#184): `settle::Approval`, an approval of one document by
  naming it, `settle::Withheld`, one the frame refuses with its
  `ledger::FrameRefusal`, and `settle::Settled`, what can be said of an origin
  (`next` and `withheld`).
- A pin keeps the versions of whyshelf's interpretations its hash was made
  under: of the document, of the comparison and of the space. A record writes
  them in an optional key `interpretation` only when one is not 1. A pin whose
  hash differs and whose version is older than the binary's is stale with a
  cause of its own, `self_reinterpreted`, `upstream_reinterpreted` or
  `artifact_reinterpreted`, which says whose interpretation changed and that
  the content is to be reviewed and approved again, where it was told as an
  edit (`self_changed`, `artifact_changed`) (#231).
- `judge reinterpret [<keys>]` raises the pins of an older version whose hash
  still holds, writing one record `Reinterpreted` per approval and leaving the
  approval as it was, and writes nothing when there is none; `check` warns of
  such pins. A rule of who may decide takes the kind `reinterpret`, which, not
  named, takes the groups of `approve` as `same` does (#231).
- A binary refuses, with exit 2, every command on a ledger holding a pin of an
  interpretation version newer than its own (`NewerInterpretation`), and
  `judge` on a ledger holding a record of a newer form (`NewerRecords`), each
  saying to install a newer whyshelf; `check` and `stale` still answer over a
  record of a newer form (#231).
- In the library (#231): `InterpretationVersion`, `ArtifactInterpretation`,
  `DOC_INTERPRETATION`, `Comparison::interpretation`, `interpretation_of`,
  `Interpretations`, the record `Reinterpreted` and `RecordForm`.

### Changed

- The templates `sample`, `qa-first` and `experiment` declare two links of a
  verification to tests: `cases`, test functions by name (the preset `test`),
  so an edit of one test makes stale only what names it, and `tests`, files
  whole compared by their lines with `//` comments left out, for what cannot be
  named by function. Before, `tests` named files by every byte, so any edit of
  a test file made stale every verification that named it. The language is
  chosen in `cases` alone (`js-test` for JavaScript or TypeScript); the
  sample's and qa-first's `V-1` say to name a test under `cases`, and the
  comments of `minimal` show both. A project made before keeps its
  declaration; `whyshelf guide tests` says how to move a shelf that names test
  files whole to `cases`, through a cover of `cases` (#230).
- rust-test: what a part of a module a test holds names is resolved once for
  each module of each target and referred to by every test that holds it, so a
  command that reads the shelf of a Rust project spends less time on what each
  test holds; what each test holds and its text are unchanged (#235).
- `whyshelf --help` lists the commands in five groups (start, read, after a change,
  judge, repair), one short line each; `<command> --help` keeps the rest. No
  command line changes, and a wrong argument is answered as before (#232).
- `BookSchemaSource::declarations` returns no declaration as `None`, told apart
  from one that cannot be read; `BooksError::Missing` is gone. A command of one
  side with no declaration fails as before (exit 3), now with
  `ShelfError::NoDeclaration`, whose message says no declaration of the books is
  there (#115).
- In the library (#231): `SpaceAdapter` has a required method,
  `interpretation`, the version of what the adapter extracts. An adapter
  written outside this repository no longer builds until it writes one; this is
  why the release is a minor one.
- In the library (#184): `settle::settle_all` returns a `settle::Settled` for
  each origin, and `app::shelf::SettledOrigin` has a new field, `withheld`. The
  variants `Settlement::ApprovePending`, `ApproveAsAnother` and `ApproveUntil`
  are now `Settlement::Approve` of `Approval::Pending`, `AsAnother` and `Until`:
  code that names them no longer builds.
- `RawProblem` has a new variant, `ConflictMarkers`: a match over it that names
  every variant no longer builds (#166).
- `check` and `health` write no `id` for a file left with both sides of a merge
  conflict whose sides show different identities; they wrote the identity of the
  side the file opens with (#166).
- The presence of a document that cannot be told has `shown` beside
  `unreadable`: a file left in a merge conflict a side of which shows the
  document is listed under `shown`, and no longer under `unreadable`, which
  keeps the files whose identity cannot be read. Each end of `untold.shelf` of a
  verdict of `impact --within` is in that form, `{shown, unreadable}`, and no
  longer a list of files (#217).
- In the library (#217): `ReadId` is no longer `Copy`; `DocState::Unknown`,
  `DocFailure::Unknown`, `DocPresence::Unknown`, `lookup::Absence::Unknown`,
  `RekeyProblem::Unknown` and the ends of `within::UnknownAt` carry a `MayHold`
  in place of a list of files; `Resolution` and `DocProblem` have a new variant,
  and `ReadId` one more: a match that names every variant no longer builds.
- In the library (#225): `Untold` has a new variant, `NotOfSources`, and
  `Untold::as_str` returns a `Cow<str>`: a match that names every variant, or
  code that takes the text as a `&str`, no longer builds.
- The space `rust-item` tells the names of the docs of a crate that is none of
  the manifests it reads (a dependency's, or one of a package those manifests do
  not reach) as cannot tell, `not_of_sources`, and `moves` no longer finds
  candidates in them; it answered them and searched them (#225). The manifests
  read are the `Cargo.toml` at the root with its workspace, and, when the root
  has none, the `Cargo.toml` of each directory at the top of the tree with its
  workspace, so a project whose crate is in a directory of its own is answered
  as before (#228). The space `rust-test` reads the crates of a project by the
  same rule, so a test of such a crate now holds the helpers it names (an
  approval of one may go stale once) where its file was in no crate (#228).
- Docs built for some crates of the project only, where a crate documented
  depends by a path on a crate of the project whose pages of the source they do
  not hold, cannot be told (`not_of_sources`, `no_trace`): what it re-exports of
  that crate has no copy of its files in them (#228).

### Fixed

- The space `rust-item` holds the docs `cargo doc` built against the sources of
  the tree before it reads them: every page of the source the docs hold of a
  crate of the project is compared with its file, and when one is not the same
  (an item added or removed since the docs were built), every name of those docs
  cannot be told (`not_of_sources`, with the file and what to do), and `moves`
  searches nothing. It told an item added since as gone, with moves to declare,
  and would have told an item removed since as there (#225).
- The holding of the docs of `rust-item` tells a directory of the docs that
  cannot be listed whole (an error, or a listing cut at its bound) as `unread`,
  with why; it was told as docs not built, or as `no_trace`, and the names of a
  crate of the project were given the hint of a dependency. A page under the
  root by its whole path is compared wherever the build directory is
  (`build.target-dir = "."` included); only the output of a build script under
  it is not, where every page under a build directory at or above the root was
  passed over (#228).

- A file left with both sides of a merge conflict whose text starts with the
  marker after a byte order mark is told as holding merge conflict markers too;
  it was told as having no front matter, which a book that skips such files
  passes over (#221).
- A file left with both sides of a merge conflict whose front matter opens with
  the line `---` after a byte order mark or blank lines is told as holding merge
  conflict markers, with the identities its sides show, when the conflict
  touches that front matter; it was told as a front matter that does not open
  at the start of the file, with no identity (#226).
- A file that a merge left both sides of a conflict in, where the conflict
  touches a front matter, is told by `check` as holding merge conflict markers,
  not as YAML that cannot be read, and is never skipped. When its sides show
  different identities, or one shows none, the documents of both sides are
  `unknown` in `status` until the conflict is resolved, not `gone` or `invalid`:
  the side the file opens with was told as invalid in that file, and the other
  side as gone. When every side shows the one identity, the file is that
  document's, and invalid. While such a file is in the tree, a document no file
  carries is `unknown` too, as with any file whose identity cannot be read
  (#166).
- A file left in a merge conflict whose sides each show one identity, and not
  the same one, is held to those identities: a document no file carries and no
  side shows is `gone`, not `unknown`; a document of a side is found by its
  identifier, also with no record (`get` tells it `unknown`); a record about one
  that names no book is read with the book of the file, not with the rule of the
  whole shelf; `status --book` lists one that has a record under the book of
  the file; and another file that carries the identifier of a side is invalid,
  as the file of the conflict is, each naming the other (#217).
- `judge retire` of a document a side of such a file shows, with no record,
  retires it as any document that cannot be told: the record keeps that it
  cannot be told and names the book of the file. Its identifier named nothing
  before (#217).

- This repository's books: the nine verifications that name the reader tests of
  whyshelf-infra whole under `tests` name again the helper file those tests use.
  A file named whole pins only its own bytes and follows no helper, so its
  helpers are named with it; 0.2.0 had dropped the name, and an edit of that
  helper made none of them stale (#205).

### Interpretations

- No interpretation version was raised in this release: the document, every
  comparison and every space are at version 1, so no record writes the key
  `interpretation` (#231).
- whyshelf 0.2.0 and earlier read a record holding the key `interpretation` as
  unreadable. That is why the key is written only when a version is not 1, and
  why the first raise of a version waits for a release after this one
  (CONTRIBUTING) (#231).

## [0.2.0] - 2026-11-27

### Added

- `ShelfApp::book_links` (#120): the names each document of a book writes in its
  links to artifacts, read once, with the files of the book that are no valid
  document; `Shelf::invalid_files` and `Shelf::invalid_files_in`, the one place the
  files that are no valid document are joined.
- `rust-test` lists the tests of the files a selection takes (#120), so a link to
  tests can declare a cover: a selection is globs over the paths of files, as for
  `file`, and the files are those the state of the project lists at the side, chosen
  by the same code as for `file`. A test is named as the source spells it. The
  listing is not whole where something may make a test the scan does not see (an
  item macro; an attribute that is not inert on any item, an `impl` or a `struct`
  among them; a derive other than those of the standard library; an attribute
  beside the test attribute of a test), and the reason names the file and what in
  it; past the files or the bytes one listing reads, it stops and says so.
  `#[proc_macro]`, `#[proc_macro_derive]`, `#[proc_macro_attribute]`,
  `#[panic_handler]`, every other built-in attribute of the language that is no
  macro (the Reference's index of built-in attributes: `repr`, `non_exhaustive`,
  `used`, `link`, `naked` and the rest), an `#[unsafe(…)]` of an inert attribute and
  a `derive` of the standard library's derives only (`INERT_DERIVES`, by a bare name
  only when no `use` of the file names an item so) are now inert, so they make no
  file's listing partial, nor a test not found one that cannot be told. A test
  attribute that is a path (`#[tokio::test]`) and a module read by `#[path]` from a
  file that is not `.rs` keep a listing from being whole. The page of the space
  `file` now says its listing is of the files the state lists (through Git, those of
  the commit or the index).
- `impact --within <ref>... [--exit-code]` (#174): whether a change stays inside the
  documents it was meant for. For every document `impact` answers, `within` gives a
  `verdict` (tagged `verdict`: `not_claimed`, `inside`, `outside`, `unproven`,
  `undetermined`, each with what it carries) against the reach of the documents named
  as the project stood before the change, and whether the gate `passes`. The change
  reaches a document when it adds a cause that makes its approval not hold
  (`adds_cause`), takes one away (`removes_cause`), changes what was decided about it
  (`decided`), puts it on the shelf or takes it off (`on_shelf`), changes its content
  or what its links name (`edited`), or adds, withdraws or rewrites a record about it
  (`recorded`); the two holdings differing is not read. A file of the books whose
  identity cannot be read, or a file of the ledger that is no record, at either end,
  keeps the gate from passing (`unreadable`). A reference is read at the end before,
  or at the end after when it names nothing before; one that names no document is a
  request error (exit 2). `--exit-code` exits 1 unless the gate passes, and requires
  `--within` (exit 2 without); `--within` alone exits 0. The verdicts, the rule of the
  gate and the known limits are on the page of `domain::shelf::within`, which also
  holds `Within`, `Verdict`, `VerdictKind`, `Witness`, `ClaimUntold` and `Unreadable`;
  beside them `ShelfApp::impact_within`, the field `ImpactReport::within`,
  `ledger::Record::about` and `doc::Doc::links_named`.
- The command `impact` (#112): whether a change makes approvals not hold. It reads
  the project before and after the change the same one way, named by the flags:
  through Git (`--since <rev>`, and `--until <rev>` or `--index`; the default after is
  `HEAD`), reading the tracked content as a checkout of the repository writes it, each
  commit converted by its own `.gitattributes` and no filter driver run (the attributes
  of a person's settings and of the system are not read); or through two directories
  (`--before <dir>`, and `--after <dir>`, by default the project root), which whyshelf
  does not make. Both ends are judged at one time. For every document either end
  lists (`docs`) it answers whether its approval held (`before`) and holds (`after`),
  by the rule `stale` uses (`holding`: `not_there`, `pending`, `against`, `holds`,
  `cannot_tell`, `does_not_hold`), whether the two differ (`changed`), and whether the
  change adds a cause that makes it not hold (`made`): `yes` with the causes added
  (`certain`, and `uncertain`: on a name the side before could not tell), `no`, or
  `cannot_tell` with the side and the names that could not be told. A cause is the
  document that holds it and the cause itself, so a new way to the same cause is no
  new one, and a new edit of what already did not hold is a cause added: `yes` does
  not say the approval held before. Its `way` says how it read. Both ways at once or
  neither, a revision that names no commit, Git outside a repository, a Git that does
  not know a form the reading needs (`--attr-source` among them), an index whose
  `.gitattributes` are not `HEAD`'s, and a directory that is not there are request
  errors (exit 2); no Git to run, a Git that fails, and a declaration, a document or
  the ledger reached through a link out of the project, which the two ends cannot
  read alike, fail the run (exit 3). Nothing is written. Known limits: through Git,
  nothing is built, so an approval that stands on a `rust-item` cannot be told; a
  submodule and a path of a conflict in the index cannot be told; a path added with
  `git add -N` reads at the index as an empty file; a file a filter driver names is
  read as a checkout that runs no driver writes it, and the attributes of a person's
  settings do not convert a file; each converted file costs one process of Git.
- `stale`'s gate is now the fold of each document's holding (`Gate::fold` of
  `Gate::from`), made as each document is asked whether its approval holds; the
  entries and the names that cannot be told are made from that one answer per
  document. In the library, `StaleReport` carries the fold (`held`), which
  `StaleReport::gate` answers. Its answer does not change.
- The command `units [--pending]` (#113): the approvals that no longer hold (with
  `--pending`, the pending documents too) divided into units of work that share
  nothing, at the side after, so that each unit can be mended and approved again
  apart from the others. Two documents are in one unit when one stands on the other
  (its `Depends` links, or what its approval pinned) or its `Depends` link names the
  other, which it cannot stand on (a document that is not valid, or a key two files
  write); when they stand on artifacts that live in one file, whole or in part (two
  tests of one file are one unit); or when the same upstreams outside the documents
  divided hold both back, directly or through what holds such an upstream back in
  turn (that chain joins as the documents divided do, and stops at what holds nothing
  back: an approval that holds, an upstream a new approval may not stand on, and a
  document divided). Documents that wait on one upstream decided against, or on one
  document their links cannot be followed to, are one unit, and so are those whose
  links write one key no document has; such an upstream is followed no further.
  Each unit (`units`) lists its `documents` in the order
  `judge approve` takes them, each with its `standing`; the `files` its artifacts
  live in; its `artifacts`, each with the `documents` that stand on it and its
  `place` as `reach` writes it; and `waits_on`, the upstreams outside it to mend or
  approve first, each once, with `waits`: `held` with its `hold` (`pending` or
  `awaiting`), `refused` with its `status` (`denied`, `deprecated`, `retired`), or
  `unfollowed` with `why` (`invalid`, `ambiguous`). An artifact whose place
  cannot be told joins only what stands on the same name, and is listed in
  `unplaced`. The files of the documents and of the declaration are no key, so two
  units may write the declaration. What could join units without being seen (a
  document whose links cannot be read that is divided, or that a document divided or
  of the chain stands on or names; a file whose identity cannot be read) is counted
  in `untold` (`invalid`,
  `unreadable`, as `reach` names them), with a warning on stderr. Its schema is
  `outputs.units` of `schema`; the JSON stays version 1. It writes nothing, and the
  exit is 0.
- In the library (#113): `units`, the division of what does not hold (`UnitsOf`,
  `plan` and `UnitsPlan` with `asks`, `divide`, and the answer `Units` with `Unit`,
  `UnitDoc`, `UnitArtifact`, `UnplacedArtifact` and `Unjoined` through
  `Units::untold`), and `app::shelf::ShelfApp::units` with its answer `UnitsReport`.
- The command `reach <ref>...` (#112): what depends on the documents named and what
  all of them stand on, at the side after. Its answer lists every document whose
  `Depends` links reach one named, transitively (`docs`, each with `named`, its
  `standing` and the `files` it may be in); the artifacts each stands on, what its
  links to artifacts name now and what the approval that stands about it pinned
  (`artifacts`, each with `by` and its `place`: `only` these files, `partly` these
  files, or `unplaced` with why); the files of the project all of it is in
  (`files`); the artifacts with no place (`unplaced`) and the documents that are
  gone (`gone`) apart; and, when the walk could not read what may depend on them,
  how many (`untold`: `invalid`, documents not reached whose links cannot be read,
  and `unreadable`, files whose identity cannot be read), with a warning on stderr.
  Its schema is `outputs.reach` of `schema`; the JSON stays version 1. A reference
  that names no document, or several, is a request error (exit 2).
- Where a name of a space lives in the files of the project (#112), the fifth ask an
  adapter may answer: `app::shelf::NamePlaces` (`places`, at a side), the
  not-answering `app::shelf::CannotPlace` and `app::shelf::PlacesWay`, the answer
  `placement::Placement` (`Only`, `Partly`, `Unplaced`, with `files`), and
  `app::shelf::ArtifactSource::places`, which the dispatch answers (a space with no
  adapter is unplaced, each name, with why). A placement is the files the content of
  a name is read from, by the rule its reading follows links by: through a link inside
  the root, the link entry and the file it leads to; through one that leaves the root
  or is broken, none, with the reason the reading gives. `file` places a name in the
  file it writes; `rust-test` and `js-test` in the file a test name writes before
  `::`; `rust-item` in part in the file its page in the docs links to as its source,
  under the directory the manifests of the project (`Cargo.toml` at the root and of
  the members of its workspace) give its crate, which must be a file of the project.
  In the library,
  `app::shelf::ShelfApp::reach` and its answer `ReachReport` (with `ReachedDoc` and
  `ReachedArtifact`).
- In the library (#112): the state of a tree of names at one side of a change,
  `app::shelf::state` (`Side`, `StateRead` with `read`, `look`, `read_outside`,
  `read_beyond` and `addresses`, `StateList` with `list`, `list_outside`,
  `list_beyond` and `files`, `AtSide`, `NameAnswers`, `Leads`, `DirListing`,
  `NotADir`, `Entries`, `EntryKind`, `Unnamed`, `Beyond`, `RawPart`,
  `TreeFiles`, `ReadWay`, `ByteBound`), and its adapter for a directory of the
  file system, `infra::shelf::state` (`files::FileStates`, at one side with
  `new` or at two with `between`, with `root`, `dir`, `path_of` and
  `with_timeout`; `files::LEAVES`; `StateError`); every reader of a project
  reads its tree through it. The constructors `BooksToml::on`, `MarkdownDocs::on`, `JsonLedger::on`,
  `FileSpace::on`, `RustTestSpace::on`, `JsTestSpace::on` and
  `RustItemSpace::on`, which read through a given state.
- In the library (#112): `reach::Unwalked`, what a walk down from named
  documents could not follow, counted (`invalid`, `unreadable`).
- In the library (#182): `settle::origins_asked`, `order::OriginsAsked`,
  `order::Foreseen` and `settle::settle_all`, the way origins are settled with
  what is foreseen of them.
- In the library (#176): `ledger::Ledger::may_stand_on`, whether a new approval
  may stand on an upstream, and `ledger::ApproveFrame::foresee`, whether the
  frame of an approval is refused for what the shelf and the declared statuses
  tell.
- In the library (#175): `ledger::Framed`, the edit `judge same` frames, which
  tells a second declaration by the same name (`Framed::not_declared_by`), and
  `ledger::NotComparedWhy`, why a pin is not compared now.
- In the library, the view of an approval tied to its ledger and what a pinned
  content comes to (#153): `ledger::Ledger::declared` and `ledger::DeclaredNow`,
  `ledger::StandingApproval` (`view`, `reading`, `quorum`), `ledger::ApprovalView`
  (`subject`, `judgement`, `at`, `actor`, `attribution`, `seen`, `seen_address`,
  `frame`, `artifacts`, `expires`, `revision`, `read_pins`), `ledger::Approval`
  (`judgement`, `frame`, `expires`), `ledger::RecordOrder`; `drift::Edit`
  (`then`, `now`), `drift::DocDrift`, `drift::ArtifactChange`;
  `snapshot::SnapshotItem::compared` and `kind`, `snapshot::ItemKind`,
  `snapshot::DocRole` (`id`, `seen`, `address`), `snapshot::ItemCompared`
  (`view`, `changed`, `now_hash`, `artifact_now`, `item`), `snapshot::ItemView`
  and `snapshot::HashNow` (which is `Display`).
- `moves` suggests where a gone name of the space `rust-item` moved (#142), from
  the names the built docs hold now: a candidate ends as the gone name does, in
  the most segments of its crate, and is `same_content` when its promise hashes
  to what was pinned, `same_end` otherwise; a member needs a type whose page has
  it. A name keeps at most 16 candidates (`candidates_cut` says how many were
  found), the search is held to bounds that are notes, and docs whose place is
  not known are `search_unavailable`. A move of a prefix that two gone names or
  more carry among their candidates is tried as `judge moved --prefix` would
  plan and frame it, with no admission tried: `prefixes` lists those that stand
  (`{"from", "to", "moved", "not_asked"}`), `refused_prefixes` those refused
  (`{"from", "to", "refused"}`) and `untried_prefixes` how many were past the
  bound of 32. The JSON stays version 1, with these fields added. In the
  library, `FoundBy::SameEnd`, `MoveCandidate::under`, `prefixes` and
  `cmp_rank`, `MoveSuggestions::prefix_trials` and `offer`, `PrefixSuggestion`,
  `RefusedPrefix` and the notes `SearchUnavailable` and `CandidatesCut` are new,
  and `PinnedNames::gone` takes `&self`. The notes of a search that stopped at
  a bound or passed over an entry say entries (files, directories or pages)
  rather than files.
- Who read the content an approval stands on is answered for every approved
  document, in every project, and the approvals read by one name can be asked
  for (#105). A row of `status`, `get` and `trace` of an approved document carries
  `readers`: `{"count", "counted", "lapsed"}`, the names that approved the
  content it stands on now, each once. A name counts while its own latest
  approval of that content has not lapsed and is `lapsed` otherwise, so
  `count` is `nobody`, `one` or `several`, and an approval every reading of which
  lapsed is `nobody`. `status --readers <word>` (repeatable, any of the words)
  lists the approved documents read by that many names: `--readers one` is the
  approvals no second name reads now (a lapsed reading is not counted), after an
  edit approved again by one name too. A project needs no rule of who may decide for it: a second name's
  approval of the same content is written whether or not it declares one. In the
  library, `Ledger::reading` gives the readers (`ReadBy`) and the `Quorum` from
  one walk, `Standing::read_by` reads them, and `StatusFilterAsk::readers` asks
  for a `ReaderCount`; `StatusFilter::admits` takes the `Standing` of the
  document. The documentation of `Readers` no longer says the key of an upstream
  is compared: the content an approval stands on is the pin's link, identity and
  hash.
- `rekey <ref> [--key <key>] [--follow <ref>]... [--stay <ref>]... [--both
  <ref>]... [--dry-run]` gives one document a new key (#117), for two documents
  of one key after a merge. The new key is the book's next (or `--key`, which
  must be free), the file is where `new` would put it, the identity stays, and
  the document's `key:` and the links that mean it are rewritten; its approvals
  hold, as the ledger pins identities, and it is not written. A link writes the
  old key as text, so which document it meant is read from the approval that
  stands about the document that wrote it (what it pinned), or said with
  `--follow` (the renumbered document), `--stay` (the other) or `--both` (the link
  keeps the old key and gains the new one); a document with neither, or a word
  against the approval, is refused with every such document listed, and
  nothing is written. Files that could not be read and may write the key or link
  to it (a file that still holds conflict markers) are listed and stop it too.
  The files are written in the form `fmt` writes, held against the plan before
  any is written, and all or none: a stop puts back what was written, and when
  that cannot be done the files not put back are listed (exit 3). `--dry-run`
  writes nothing. The answer lists what moved, rewrote, stayed and keeps both,
  the documents whose body names the old key (not changed), whether each
  approval holds after the write, and the files written; `schema` describes it.
  In the library, `ShelfApp::rekey` takes a `RekeyRequest` and gives a
  `RekeyReport`; the plan, its reading of each link and its check of the files
  are `domain::shelf::rekey`.
- A cover over artifacts (#111). A link to artifacts may declare `cover = {
  strength = "error", include = ["src/**/*.rs"], exclude = ["src/gen/**"] }`
  (`strength` is `error` when left out): every name its selection takes in a
  space that lists its names, and that is there now, is expected to be reached
  by a pending or approved document that writes it in that link. Only the space
  `file` lists its names (the regular files Git lists, tracked or untracked and
  not ignored); a `cover` on a link to a space that does not, a strength alone
  (`cover = true`) on a link to artifacts, a table on a link into a book, and a
  selection the space does not read are problems of the declaration. `check`
  lists a name no document reaches in `artifact_uncovered`, and each covering
  link, with its selection and whether every name it takes is listed
  (`completeness`), in `artifact_cover`; it fails (exit 1) for a gap of an
  `error` link, and also for an `error` link whose listing is not the whole (too
  many files, a file a reading cannot tell or whose path is no name, or no Git
  work tree) or whose selection takes no name, since a gap
  cannot be ruled out then; a `warn` link is listed, written on stderr and leaves
  `check` clean. `map` and the diagram show a covering link's `selection` (an
  added field; the answers' version stays 1), and `cover` is true of a covering
  link to artifacts as of one into a book. `whyshelf cover [--link
  <book>.<link>]` tells, for each covering link, its selection, whether the
  listing is the whole and which names are reached, exempt or gaps; it fails
  nothing (exit 1 only for a declaration that cannot be used, as `map`).
- `judge exempt --artifact <name>... --from <book>.<link> --reason <text>`
  records that an artifact is not expected to be reached by a covering link to
  artifacts, by the rule of an exemption of a document: needed the moment it is
  written, so a name the selection does not take now, one a document reaches, one
  whose names cannot all be listed, and one already exempt are refused. It does
  not move with the file: after `judge moved` it is no longer needed (`why` is
  `not_listed`). `check` lists them in `artifact_exempt`,
  `artifact_exemption_unneeded` and `artifact_exemption_repeated`, and warns on
  stderr as it does for documents. The record is the exemption's, with the
  subject a map of the `space` and the `name` instead of the document's identity;
  a record of a document keeps its form and hash. A build from before this
  cannot read an exemption of an artifact, and its `check` fails on it (its
  other commands act as if the record were not there).
- The manual has a section "Working from several branches" (#132): what to push
  together, when to fetch and run `check`, which document to renumber when two
  branches took one key and what renumbering rewrites, to link only keys the
  main branch or the branch itself holds, and what to do after two branches approved one document.
  The README's "In CI" says to run the gate on pull requests too, on the result
  of their merge, and how to keep that result current once the main branch
  moves.
- A record keeps who ran a judgement apart from who answers for it (#156).
  `--ran-by <name>` on every `judge` verb, else the variable `WHYSHELF_RAN_BY`
  (a blank value is none), names who ran the command when it is not the actor,
  such as a coding agent running it for a person; there is no other source, so
  neither Git's `user.name` nor a file of the project names one. A record of any
  kind keeps it as an optional key `ran_by` only when it is another name than
  the actor's, so a record written before, and one whose command the actor ran,
  keep the form and the hash they had. A `--ran-by` that is the actor is one
  name: no key, and the answers say `null`. `ran_by` is told and read by no
  judgement: who may decide, who has read a document, what an approval repeats
  and the runs of `stats` read the actor alone. The answers that show a
  record's actor (`decision` of every row, `get --approved`, `exempt` and
  `exemption_unneeded` of `check`) show `ran_by` beside it, `null` when the
  actor ran the command. Like the actor, it is as declared: a variable a
  committed file sets (a direnv `.envrc`, say) is not told from one a person
  set.
- The stale report says whether a gate can say the approvals hold (#151). In
  the library, `StaleReport::gate` answers `Gate::Holds`, `Gate::DoesNotHold`
  (an approval that does not hold, or only expired) or `Gate::CannotTell` (one
  pins a name that cannot be told now), as DEC-26 decides, so a program that
  uses the library no longer writes that rule again; `stale --exit-code` maps
  it to its exit status and behaves as before.
- Who may decide (#114). `.whyshelf/books.toml` may name groups of actors
  (`[[group]]`, each member an exact name, with an optional `from` and `until`)
  and declare, for a book (`[book.decide]`) and for the records of no book
  (`[decide]`, required once a book declares a rule), which groups may write
  each kind of judgement (`approve`, `deny`, `deprecate`, `retire`, `revoke`,
  `same`, `exempt`, `moved`), a `default`, and a `since`. `judge` refuses a
  record whose name the rule does not admit, exit 1, and writes nothing;
  `judge approve --stale` and `--pending` leave such a document out as
  `not_admitted`. A record in the ledger the rule does not admit is not used and
  is a `ledger_problems` entry of `check` (exit 1) until `judge withdraw` by a
  name admitted to `revoke` takes it back. There is no authentication: the rule
  is about the name written, as declared. A project that declares no rule takes
  any name and writes records of the same form as before. In a project that
  declares a rule, decisions and declarations of the same meaning of a document
  name their document's book in an optional record key `book`; a record without
  it keeps its form and hash, and is read with the book its document is in now,
  so a rule declared over an earlier ledger is best given a `since`. A build
  from before this cannot read a record that has the key. In
  the library, `Ledger::build` takes the admission (`Admit::of(&shelf)`, or
  `Admit::unruled()`), and `LedgerAppend::append` takes an `AdmittedRecord`,
  which only `Ledger::accept` makes.
- A second approval by another name (#114). A rule may ask for `approvals = N`
  (1 to 10, 1 when not given): an approval under it holds once N distinct
  names approved the same content, each counted while its own latest reading
  has not lapsed. Until then the document is `awaiting` in `status` (and
  `status --standing awaiting`), listed by `check` (exit unchanged), and not
  failed by `stale --exit-code` itself; what stands on it is stale
  (`upstream_declared`, `unseconded`), `judge approve --stale` holds it back
  (`stands_on`, `upstream_is` `awaiting`), and `stale` offers approving the
  upstream with another `--actor`. A same meaning joins the content it
  declares once N names declared that one edge (the top-level rule's
  `approvals` for an artifact); `check` notes a short edge that a standing
  approval meets (`same_meaning_short`), and a name declaring an edge again
  writes nothing. The declaration is a problem when no N names may approve or
  declare the same meaning, when the top-level `approvals` is below a book's,
  or when its `since` is later than that of a book asking for more than one
  name. A project with no rule counts nothing and answers as before. In the
  library, `Standing::Approved` holds `freshness` and `quorum`, and
  `FreshnessLevel`, `UpstreamStatus`, `OriginEvent`, `Settlement` and `Hold`
  have a new variant each.
- The preset `rustdoc-promise` (`space = "rust-item"`, `compare = "lines"`,
  `means = "depends"`) pins what a Rust item promises: its declaration and its
  docs, read from the page `cargo doc` wrote for it. An edit of a function's
  body, of an inherent method or of an impl leaves an approval that names the
  type fresh; an edit of the declaration or of the docs, docs written for an
  item that had none, or docs taken away, makes it stale (`artifact_changed`).
  The declaration of a type as rustdoc writes it lists its public fields, its
  variants and, for a trait, its items' signatures, and that of a constant holds
  its value, so a change of those is a change of the item's promise; a member
  named on its own is its own promise. For a variant its fields count too, and
  for a module, a crate, a primitive type or a keyword only its docs. The text
  compared is each line of the declaration after `decl ` and each line of the
  docs after `doc `, with the line breaks rustdoc wrote; whether white space and
  blank lines count is the link's `compare` (`lines` collapses white space and
  leaves out blank lines, `bytes` does neither). An item whose page cannot be
  read as that (no declaration where its kind has one, a layout not read, an
  item whose own page is too large) is there for `presence` and cannot be told
  for any other comparison, with why; a member is found by reading its type's
  page, so a too-large page of the type makes its members cannot-tell for
  presence too. `rustdoc` is unchanged (`presence`); a link that changes from
  one preset to the other is a change of comparison
  (`artifact_comparison_changed`). In the library, `RustItemSpace::resolve`
  gives the reading of the text of the promise (`ArtifactReading::of_bytes`)
  instead of presence only, and `RustItemSpace::current` returns that text (none
  when the item is absent or cannot be told), so the library's `diff` report
  item carries it for a link of any comparison, `rustdoc` included; the `diff`
  command shows none, since no text is kept at approval. rustdoc's HTML is no
  contract: a toolchain that writes a declaration another way can make an
  approval stale; the end-to-end tests run
  `cargo doc` and watch the layout of the pinned toolchain (#104).

- Retiring a field, a link or a link to artifacts from a book. `status --with
  <field>`, repeatable, lists the valid documents of a book that declares the
  field and holds a value for it, whichever (one more condition beside
  `--where` and `--without`; the answer's `filters` has `with`); `--with` and
  `--without` of one field is a request error (exit 2), as no document could
  pass. `fmt --drop <name>`, repeatable, takes the entry of that name out of
  each file whose book declares no field, link or link to artifacts of that
  name, whatever the entry holds; an entry of the name in a book that declares
  it, and every entry not named, stay, and a file `fmt` leaves alone (a
  comment, read-only, a hard link) keeps its entry. With `--check` it writes
  nothing, and the answer's new `dropped` lists, for each file written (or
  that would be), the names it loses. `id`, `key` and a name every book
  declares are request errors (exit 2), each told, and so is an empty name;
  nothing is written. `fmt` without `--drop` does what it did. To retire a
  field: `status --with f`, take it out of the declaration (the documents that
  still write it are not valid, and their approvals broken, until the entry is
  out; then those that held a value have another hash, so their approvals are
  stale), `fmt --check --drop f`, `fmt --drop f`, `check`. In the library,
  `FieldWant::AnyValue`,
  `DropAsk`, `DropNames` and `DropProblem`, `ShelfError::Drop`,
  `FmtReport::dropped` (`Dropped`), and `FormEntries::dropped`;
  `ShelfApp::fmt` and `fmt_check` take a `&DropAsk`, and `Shelf::form_entries`
  a `&DropNames` (`DropNames::none()` for what `new` writes) (#143).

- `judge moved --prefix <old> <new> --reason <text>` declares, in one run, that
  every name under a prefix moved to the same name under another, as when a
  directory or a Rust module is renamed. Every name an approval that stands
  pins, in any space, that is under `<old>` is declared moved, one declaration
  each, so that `judge withdraw` takes one back. Where a prefix ends in a name,
  and what the name is under `<new>`, is each space's own grammar, said by its
  adapter: a part of a path is never cut, a Rust path breaks at `::`, the
  titles of a test are read as in a name and keep the spelling they have, and
  one `/` at the end of a directory is as none. A space whose names the prefix
  is not a prefix of has none under it. Every old and new name is held to the
  rule of `judge moved` in one reading, and the run is all or none: each name
  that cannot be moved is listed with why in `refused` (exit 1 when one is
  still at its old name or nothing is at its new one, exit 2 when each is a
  wrong request, such as a new name its space cannot write), and a prefix
  nothing pinned is under is a request error (exit 2).
  In the library, `ShelfApp::moved_prefix`, the port method
  `ArtifactSource::renamed`, and the domain's `plan_prefix_moves` and
  `frame_prefix_moves` (#103).

- Each origin of `stale` carries `next`: the commands that can settle it, as
  they are typed and in the order a person would try them (read the diff,
  declare the edit the same, look for moves and declare one, approve a pending
  upstream, approve again with an expiry, or approve again what an edit made
  stale), with the run's `--root`. A command is offered only where it can
  settle that origin, and whyshelf runs none of them. In the library, an
  origin keeps what happened there and the approvals that hold its causes, and
  `settle::settlements` lists what settles it (#102).
- `status --book <name>`, `--standing <word>` and `--where <field>=<value>`,
  each repeatable: the answer has only the documents that pass, with the
  filters beside the rows. A book or field the declaration does not have, or a
  value no book that declares the field can read, is a request error (exit 2)
  with every problem. In the library, `ShelfApp::status_filtered` beside
  `status`, which is unchanged (#101).
- `new --from <file>` (`-` for standard input) writes several documents in
  one run, from JSON lines, one document per line, whose shape `schema` prints
  under `inputs`. The shelf is read once; each line takes a key as `new` does
  (`key` claims one, none takes the next free number), may be named with `as`
  so that other lines link to it by `{"as": "<name>"}`, and every line is
  judged before anything is written: one refused line makes the run write
  nothing, and every bad line is named. The answer lists the documents
  written and the heads of the run. A file that cannot be read is a failed
  run (exit 3). In the library, `Shelf::plan_new` plans a run and
  `ShelfApp::new_docs` writes it; `new` of one document and `init` go through
  the same plan (#125).
- The field type `line`: a text of one line. A line break in it, the one a YAML
  block scalar (`|`, `>`) leaves at the end included, is a problem; `|-` and
  `>-` write none. A `line` hashes as a `text`, so declaring a `text` field
  `line` changes no approval. The declarations `init` writes declare `title` a
  `line` (#128).
- `status --without <field>`, repeatable: only the valid documents of a book
  that declares the field and holds no value for it (left out, or written with
  nothing in it). The answer's `filters` has `without` beside `where`. A field
  asked both with `--where` and `--without`, and `--without` of a field that
  every book declaring it requires (of the books asked with `--book`, when any
  are and one of them declares it), are request errors (exit 2), as no document could pass. In the library,
  a `FieldAsk` holds a `FieldWant` (`Value` or `NoValue`), and `FilterProblem`
  has `Contradicts` and `AlwaysWritten` (#136).

### Changed

- A listing says which parts it cannot list whole, and a cover can take each part
  whole (#120). `rust-test` answers a file it cannot read, or in which something may
  make a test, as a part of its listing: the file whole in the space `file`, with
  why and the tests found in it, or that it could not be read. A cover may declare
  `parts = { whole = "<link>" }`, a link of the same book to artifacts that depends
  and compares bytes or lines: each part, one read with no test found in it too, is
  a gap until a document names the file under that link (or `judge exempt
  --artifact` exempts it, by its name, from the covering link, with a reason, which
  stands only while no test is found in it: one found later makes the part a gap
  again and the exemption is told as `names_found`), and a
  part in another space than that link's keeps `check` from being clean and leaves
  the link assessed in nothing. A cover with no `parts` reads such a listing as not
  whole, as before. In the library, `NameListing` has `Parted` (`ListingPart`,
  `PartRead`), `CoverDecl::Table` has `parts`, `CoverTarget` has `Part`, `LinkCover`
  tells what it is assessed as (`Assessed`: `Whole` with its names and parts,
  `NotWhole`, or `Unsound` with its `CoverProblem`s), and `UncoveredArtifact` says
  whether it is a name or a part (`UncoveredOf`), and `Unneeded` has `NamesFound`;
  the answers of `check`, `cover` and `map` add `parts_whole`, `assessed_whole`,
  `problems`, each part, and `of` and `whole` of each artifact nobody reaches.
- In the library (#112): a `SpaceAdapter` names how it answers where its names
  live (`type Places`, `Answers` with `NamePlaces` or `CannotPlace`), and an
  `ArtifactSource` answers `places`.
- In the library (#112): the ports that read the project take the `Side` of a
  change they read: `BookSchemaSource::declarations`, `DocSource::read_docs`,
  `forms`, `current` and `addresses`, `LedgerRead::read`, and
  `ArtifactSource::resolve`, `current` and `list`; so do the asks of a space that
  read, `SpaceAdapter::resolve` and `current` and `NameList::list`. Every command
  reads `Side::After`, at a time read once from the clock (`load_at` in the
  application). `ShelfRead::way` names how a run reads. `JsonLedger::new` takes
  the root of the project, from which records are both read and added, where it
  took the directory of the ledger.
- In the library (#112): `BooksError`, `DocsError` and `LedgerError` have an
  `Untold` variant and a `State` one; `ArtifactError`, `RustTestError`,
  `JsTestError` and `RustItemError` a `State` one.
- A kind of file that is none of a file, a directory or a link (a pipe, a socket,
  a device) is not opened by any reader (#112): in the place of the declaration,
  a record, the directory of the ledger or of a range, or a document's file, it
  fails the reading as a file that cannot be read does; among the entries of a
  range it is passed over, as a link is; and a name of a space it is told by
  cannot be told, where the space `file` answered absent.
- The architecture rules `readers-read-through-the-state` and
  `readers-ask-not-git` hold the modules that read the project to its state
  (#112).
- In the library (#182): `settle::settlements` is no longer public;
  `settle::settle_all` settles the origins `settle::origins_asked` was given,
  with the `order::Foreseen` of them.
- `check` lists as short only the declarations a pin that `stale` reads now
  meets: no longer one met only by a pin of an approval whose document is not
  valid (its own hash included), by an artifact's pin under a link that no
  longer writes the name, or by one whose comparison changed; the order is as
  before (#175).
- `judge same` tells nothing behind a name, or a name that cannot be told, by
  the pins that hold a hash of it: a name no pin holds a hash of is nothing to
  declare (exit 2), where it was refused as not there or not told (exit 1); a
  pin `stale` does not compare now is refused, saying why: a link that no
  longer writes the name or a document that is not valid (exit 1), or a
  comparison that changed (exit 2, as before) (#175). In the library,
  `frame_same_meaning` returns a `Framed`, `Ledger::same_meaning_short` takes
  the shelf, and `SameMeaningRefusal::PinnedUnderOtherComparison` is
  `SameMeaningRefusal::NotComparedNow`.
- What a pinned content comes to now is decided once for each kind of content,
  from the approval that stands, and `stale` and `diff` read it (#153). No
  freshness, cause, notice, answer or record changes. In the library,
  `DeclaredStatus::Approved` holds an `Approval` (`judgement`, `frame`,
  `expires`) in place of its fields, and no longer carries `seen` or `artifacts`:
  a library user goes through `Ledger::declared`, `StandingApproval::view()` and
  `ApprovalView::seen()`, `artifacts()` and `read_pins()`; `Before::Record`
  holds a `RecordOrder`, in place of the fields `at` and `id`, which has no
  public constructor, so `Before::decision` is the way to make one;
  `Readers::approvals`, `Readers::standing`
  and `Readers::latest_of` give `ApprovalView`s, not `Decision`s
  (`Readers::actors` and `Readers::at` keep their form), and `Readers` is no
  longer `PartialEq` or `Eq`; `DiffItem` holds `compared: ItemCompared`,
  `approved` and `current`, and no `item` (it is `ItemCompared::item`), `now`,
  `file` or `changed`; a `SnapshotItem`
  says what it is and what was seen of it by `kind()`, an `ItemKind`:
  `ItemKind::Doc(DocRole)`, where `DocRole::Subject { id, seen, address }` is the
  approved document and `DocRole::Upstream(FramePin)` an upstream, or
  `ItemKind::Artifact(ReadPin)`. The doc of
  what an item of `diff` compares no longer says it compares as freshness does:
  it compares the content as it was approved the way it was pinned, whether or
  not `stale` compares it now.
- What was decided against a document is read once from its record, and what an
  upstream is to what stands on it is one reading (#150). No decision, count,
  strength, event or run changes. The words of a cause of an approval on an
  upstream no decision stands about change: `pending (its approval was
  withdrawn)` says `pending (no decision stands about it)`, since the value says
  only that. In the library, `DeclaredStatus` has `Pending`, `Approved` and
  `Against { judgement, status: NotStanding }`; `Standing` has `Pending`,
  `Against(Against)` (`Denied`, `Deprecated { successors }` and `Retired`, with
  `Against::status`) and `Approved`; `UpstreamStatus` is `Unapproved(Unapproved)`
  (`Pending`, `Superseded { successors }` and `Refused(Refused)`, which is
  `Denied`, `Retired` or `Unreplaced`) or `Unseconded`; `Cause::Via` holds
  `carried: Carried` (`Stale` or `Broken`) in place of `severity`, so that no
  `Via` holds an expiry; `Unneeded::DecidedAgainst` and
  `ExemptRefusal::DecidedAgainst` say which decision it was. `NotStanding` moved
  to the ledger's module and keeps its path `ledger::NotStanding`. The module
  `cover` (`cover::Decided`, `cover::counts`, `cover::covering_reach` and
  `cover::Reached`) is no longer public: nothing outside the crate read it.

- What an approval can pin of an artifact is told apart from a name that cannot
  be told in one place, and a snapshot keeps a document that cannot be told apart
  from one that is gone (#152). No answer, JSON or stored record changes. In the
  library, `ArtifactSeen` (there or absent) is new: `PinnedArtifact::state` returns
  it and `SeenHash::Artifact` holds it, so a pin cannot hold "cannot tell";
  `ItemNow::Doc` holds `Result<DocHash, FailureTag>` in place of an `Option`, so a
  document that cannot be told is no longer read as gone.

- Who writes a key is read in one way (#117). A file whose `key:` reads in the
  book's grammar is a writer of that key whether or not its `id:` can be read, for
  the next key, for what `check` says of a key written twice, and for a link
  or a reference to it. A link to a key that such a file writes beside a
  document with an identity is not followed to that document: the key is written
  twice (`Ambiguous`). A link to a key that only such a file writes says why it
  cannot be followed (`NoIdentity`: the file carries no identity that can be
  read), and a reference to it is `ShelfError::NoIdentity`, not "names no
  document". `check` lists each key two or more files write once, in
  `collisions`, with every file and the identity of each that could be read, and the
  sentence of each of those files names the other files, not only how many.
- The repeat rule of `judge approve` no longer compares the key of an upstream
  (#117): a key is a name, and a renumbered upstream is the same document, so
  approving again after a renumber is a repeat (left out unless `--again`). An
  answer names the upstream a record pinned by the key it has now, with the key
  it was pinned under beside it when that is another, and says so when the
  upstream is invalid, gone or cannot be told.
- In the library, `rekey` adds: `DocRemove` (`ShelfWrite::DocRemover`,
  `doc_remover`), `DocReplace::restore`, `FileSync::persist_gone`, `ShelfPort::DocRemove`;
  `DocSource::render` must give the text `DocWrite::create` writes (a type that
  implements these ports does not build until it does: a breaking change before
  1.0). `Shelf::collisions`, `KeyWriter`, `KeyCollision` (`UnresolvedWhy::Ambiguous` holds
  one), `UnresolvedWhy::NoIdentity`, `Resolution::NoIdentity`, `Shelf::now_named`
  (`NowNamed`), `FramePin::named` (`PinName`) and `Names::pin_name` are the reading
  of who writes a key and of what a pin names.
- The contract of a space's adapter has a new optional ask for a library user
  (#111): which names a selection takes. An adapter names `type List: ListWay<Self>`,
  `Answers` (and implements `NameList`: `select`, whether it reads a selection and
  does no I/O, and `list`, the names there now: all, some with why, or that none
  can be listed) or `CannotList`; the dispatch answers `ArtifactSource::select` and
  `ArtifactSource::list`, `CannotList` for a space no adapter names. The
  adapter of `file` answers; the others name `CannotList`. In the library,
  `Schema::declared` takes the answers to `Schema::selection_asks`
  (`SelectionChecks`), and `Schema::validate`, which asks nothing, refuses a cover
  of artifacts; the application builds a schema with one function for `load` and
  `init`; `freshness::assess` and `Loaded::assess` take `&Listings`
  (`Listings::NotAsked` for a command that reads no cover of artifacts), and
  `Assessment::cover()` is the assessment of coverage
  (`coverage::assess`), which decides a gap, a repeated exemption, how complete a
  listing is and a selection that takes nothing for documents and artifacts
  alike; `BooksCheck::Checked` has `cover` and `artifacts`, `BooksCheck::is_clean`
  reads the assessment only, `ExemptRequest` holds an `ExemptAsk` (a document or
  an artifact), `Exempted::doc` is an `Option`, `ExemptOf::doc` an `Option` and
  `ExemptSubject` tells which, and `SchemaProblem::CoverOnArtifactLink` is gone
  (`CoverNeedsSelection`, `SelectionOnBookLink`, `BadSelection`, `NotASelection`
  and `SpaceCannotList` take its place). The glob grammar of a book's `include`
  and `exclude` is `PathGlob`, which the adapter of `file` matches with too.
- A build from before `ran_by` (#156) does not read a record that has the key,
  and its `check` fails on it; its other commands act as if the record were not
  there, so its `judge` can write over that decision with no warning. A CI that
  checks the books, and everyone who judges in the project, needs this version
  before such a record is committed. Every other record is written and read as
  before, with the same hash; a stored record whose `ran_by` is its `actor` is
  refused as unreadable, not read as one name. In the library, the requests of
  the `judge` use cases (`JudgeRequest`, `ApproveChosenRequest`,
  `ApproveStaleRequest`, `SameMeaningRequest`, `MovedRequest`,
  `PrefixMovedRequest`, `ExemptRequest`, `WithdrawRequest`) take
  `by: AttributionAsk` instead of `actor`, the record constructors (`Decision`,
  `Revocation`, `SameMeaning`, `Moved`, `Exempt`) take an `Attribution` instead
  of an `Actor` (`Attribution::new` holds the one place two names are
  compared), `ActorSource` gains `ran_by`, `ProjectActor::new` and
  `Project::new` take the declared `ran_by`, `RecordProblem` has
  `RanByIsActor`, and `ActorError` has `RanByRefused` (a `WHYSHELF_RAN_BY` that is
  no name, said as that variable's).
- The text a name of the space `rust-test` comes to holds the items beside the
  test in its test part (#155): the outermost inline module on the way whose
  `cfg` holds only under test, or the file when none does. Every item there
  but the functions read as tests is taken, inner modules read through, so an
  edit of a helper, a `use`, a constant, a type or an impl beside a test makes
  its approvals stale, while an edit of another test, of the code outside the
  part, or a module renamed inside it does not. A module declared out of line
  and a file `include!` reads are not followed. An approval of a test made
  before reads as stale once, unless nothing is beside it.
- The text of a `rust-test` name holds the helpers the test reaches (#205): the
  modules and items of its crate that compile only under test, found by the paths
  its text writes, in any file, and the files its includes read (as a hash).
  Editing a shared helper (`tests/common/mod.rs`, a `fixtures_tests` module) makes
  stale the approvals of exactly the tests that use it, so no verification names
  one by hand any more, and a guard fails when one does. An approval of a test that
  holds something is stale once on upgrade, since its text changed; a test that
  holds nothing keeps its approval. `rust-test` places a test in its own file and
  the files it holds.
- The origins of `stats` match an artifact's pin by the name it is read as now
  through the declared moves, as freshness reads it (#154): a pin of the old
  name before a move and one of the new name after it are one pin, counted
  once under the new name when its content changed; before, each was held by
  one approval only and no origin was counted. When moves bring two pins of the
  earlier approval to one name, each is compared. In the library,
  `Ledger::pins_read_now` reads the pins of any approval as `Ledger::read_pins`
  reads those of the approval that stands.
- Another actor's approval of the content that stands is a second reading, and
  `judge approve <ref>` writes it in every project; before, it repeated the
  approval that stands and was left out as `repeats` unless `--again` was given.
  An approval repeats only when its actor already approved that content and asks
  for the expiry that reading and the approval that stands both have, which has
  not passed; once the approval that stands expired, when a new one would
  make the document expire at another time, or while a declared move reads one
  of its pins (where a repeat was left out before), anyone's approval of it is
  an approval made again, `--stale` too. `judge approve --stale` and `--pending` write no
  second reading: such a document is left out with the reason `second_reading`
  and the approval that stands, warned of on stderr, and holds back nothing on it.
  `stats` counts a second reading as an approval and in its run, not as one made
  again, so a ledger that holds approvals made with `--again` by another actor
  answers fewer approvals made again. The actor is now asked once per run, after
  every reference resolves and every expiry is after now and before any document
  is decided: with no `--actor`, `WHYSHELF_ACTOR` or Git `user.name`, a run of
  `judge approve` that would only leave out repeats fails (exit 3) where it
  exited 0, and so does an empty `--stale` or `--pending` run. Every verb of
  `judge` asks it there, so with no name `judge deny`, `deprecate`, `retire` or
  `revoke` fails (exit 3) where the document's state would refuse it (a revoke
  of a pending document exits 2 with a name). In the library,
  `ledger::repeated` is gone: `Ledger::readers` lists who approved the content
  that stands (`Readers`), `Ledger::kind_of` tells a new approval apart
  (`ApprovalKind`: `New`, `SecondReading`, `Repeat`, `Renewal`, asked with
  `Asked` and `Before`), and `ApprovalKind::left_out` says what a run leaves out
  by how it took the document (`Taking`, `LeaveOut`); `LeftOutWhy` has
  `SecondReading`; `JudgedAt::lapsed_by` and `DecisionProblem::expires_after`
  say once when an expiry has passed (#114).
- Two adapters that name one space, two built-in presets of one name, a preset
  an adapter offers for another space, or a name of a space that is no space,
  are an error when the project is opened: the command reads nothing and exits
  with 3 (DEC-86). Before, the later one silently won. In the library, the
  contract of a space's adapter is one trait in the core, `SpaceAdapter` (its
  space and built-in presets, reading names, the current bytes of a name), with
  the optional asks declared by type (`NamePrefixes`, `SpaceSuggest`,
  `SpaceReadBack`, answered with `Answers` or not with `NoPrefixes`,
  `CannotSuggest`, `NoReadBack`); the dispatch `Spaces` in the core answers
  `ArtifactSource` and `MoveSource` and reads back for `ContentStore`, and holds
  the answers for a space with no adapter. `ArtifactSpaces` is now
  `Spaces<Registry>`, `Project::new` returns a `Result` with `DispatchError`,
  and the adapters' `presets` take no space (#146).
- One name of the space `file` that cannot be read is told as cannot tell, with
  why, and every other name asked with it is answered; before, it failed the
  whole reading (exit 3). An approval that pinned such a file stays fresh, with
  a notice, as for every name that cannot be told (DEC-45, DEC-85). Each thing
  an adapter reads for a name is held to a bound of bytes: a file of the space
  `file` (and a blob it reads back) to 16 MiB, past which it cannot be told
  (and reads back none), and the cargo settings rust-item reads to 1 MiB, past
  which none of its names can be told; Git's answer of the renames is held to
  the listing's bound, past which the suggestions give a note and no rename.
  rust-item tells a page or a directory of modules outside the project root and
  the build directory as cannot tell, settings linked out of the root included.
  Inputs past 1 MiB are hashed, scanned and parsed on a blocking thread. In the
  library, `ArtifactError::Io` is gone (the adapter of `file` no longer fails a
  reading for one name), and `GitError` gains `Stopped` and `Cut` (#146).
- The records a `judge` run writes (`judge`, `judge approve --stale` and
  `--pending`, `judge same`, `judge moved`, `judge exempt`, `judge withdraw`)
  are put on disk once, at the end of the run, as the files of `new` and
  `init` are: each record is written whole or removed, not synced one at a
  time. A run that stops part way puts on disk the records it wrote before it
  lists them. In the library, `LedgerAppend::append` returns the path of the
  record it wrote and no longer syncs it (#103).
- A run of `new` (one document or `--from`) or of `init` puts its files on
  disk once, at its end, not one file at a time: each file is written whole,
  then every file and directory the run wrote is synced and, on macOS, the
  drive is asked once to flush its cache (one `F_FULLFSYNC` a device, which a
  file system that cannot do it leaves at `fsync`). With release builds on
  macOS, 100 rows of `new --from` in a project with no document take 0.08 s
  where they took 0.6 s; one row takes the same. A run that stops part way
  still puts on disk the files it wrote before it lists them. When the files
  cannot be put on disk, the answer says so: after the cause when the run
  stopped part way (and the run is a failure, exit 3, whatever stopped it), or
  as "written whole and left in place, but could not be put on disk" when every
  file was written. In the library, the new port `FileSync` (which `Project`
  implements), `ShelfError::NotDurable`, `PersistProblem`, and
  `ShelfError::PartWay::not_durable` (#133).
- A word of `key` the declaration does not have (`key = "uuid"`) is a problem
  of the declaration, told with the others (`check` exits 1, and a command that
  needs a sound declaration exits 2): "book `note`: `key` is "uuid", and it
  takes "slug" or a table { prefix = "..." }"; it used to fail the read of the
  declaration (exit 3). A `key` that is neither a word nor a table still does.
  A word of `without_front_matter` it does not have is told as before, word
  for word. `map` draws the word of a key from the domain. In the library,
  `KeyPatternDecl` keeps a key as written (`Word`, made by
  `KeyPatternDecl::slug()`), the words of an entry of a book are read by
  `read_book_word` (`BookWord`, `BookEntry`, `KeyWord`,
  `WithoutFrontMatter::ALL`), `SchemaProblem::BadWithoutFrontMatter` is
  `UnknownBookWord { book, entry, word }`, and `DeclWord`'s `all` and `word`
  are on its supertrait `Words` (#130).
- A failed document is said one way wherever it is told: "no file in the
  books' ranges carries the document" (for `stale`, `self_gone`; was "no file
  carries the document"), "whether a file carries the document cannot be told;
  unreadable: ..." (`self_unknown`), "no file in the books' ranges carries
  `<key>`" (`upstream_gone`; was "`<key>` is gone"), and "whether a file
  carries `<key>` cannot be told; unreadable: ..." (`upstream_unknown`). A
  refused exemption or declaration of a document that is not valid says that
  clause of it ("`<id>` is invalid"), not "is not a valid document now". An
  unneeded exemption of one says "the document is invalid". `in_cycle` says
  which cycle: "the document is in a cycle of `Depends` links (see
  health.cycles)", or "of approvals' frames". A link that names two documents
  says "it names 2 documents with the key `K`: `<id>` and `<id>`". In the
  library, `FailureTag` and `DocFailure` have `said_of` (with `Detail`) and the
  Display of `FailureTag` is its clause of "it" ("it is invalid", was "its
  files are invalid"), `DocLabel` names a document by its key,
  `UnresolvedLink` and `LabelledCycle` have a Display, `FrameRefusal::InCycle`
  holds a `LabelledCycle`, `FrameRefusal::UpstreamNotStanding` has the `key` of
  its target, and `words::listed` joins names for the messages (#130).

- `fmt` writes the form `new` writes: an entry with nothing in it that the
  build reads as not written (an optional field, or a link whose count admits
  none) is left out, and the file reads as the same document, so no approval
  changes; `fmt --check` lists a file that holds one. A required field, a link
  whose count does not admit none, an `id`, a `key` or an undeclared entry
  written with nothing is kept as it is written (`key:` is written back as
  `key: null`). In the library,
  `Shelf::form_entries` gives the entries of the form as `FormEntries`, which
  `DocWrite::create` takes; `DocSource::forms` returns each file's reading,
  bytes and first comment (`FileRead`), and `DocSource` has `render` and
  `replaceable`; `Form` and `FileForm` are gone (#136).
- `init` resolves a link of its documents to a document it writes later in
  the same run: such a link is no longer listed as unresolved (#125).
- A required field written with nothing in it makes the document invalid: a
  `text` that is empty or white space only, or a `list` with no item, is the
  problem "the required field `<name>` is empty or blank". `new` refuses such a
  document and writes nothing, and `check` lists a file that has one as
  invalid. An optional field written with nothing in it reads as left out
  (#128). A project whose documents write a required field empty sees them
  invalid after upgrading; `check` names each field to fill (#123).
- A value written with nothing in it (`key:` or `null`, a text of white space
  only, a list with no item, for a field of any type) is no value: an optional
  field so written is as if it were left out, in `status`, in filters and in
  the hash; a required one is empty, and an `id` or a `key` so written is
  empty. A document that writes an optional field `""` or `[]` hashes as one
  that leaves it out, so its approval is stale once after upgrading (`judge
  approve --stale`). A null value no longer makes a document invalid, and an
  optional integer, truth value or enum written `""` is now valid. Every item of
  a list (a field, a link to documents or to artifacts) that is empty or white
  space only is a problem, so a document that writes one is invalid. `new`
  writes no entry that says nothing, and `new --from` takes `null`. `status
  --where <field>=` with an empty value is a request error (exit 2). In the
  library, `FieldValue`
  holds `NonBlank` texts and `RawValue` has `Null` (#128).
- Problems say a count, a type and a book as the declaration writes them: "the
  link `grounds` has 2 keys, which its count `optional` (none or one) does not
  admit", "the field `n` is a text, not `integer`", and "the book `note`
  declares no field or link `source`: declare it in the book first". A
  `count`, `type` or `means` that is no word of whyshelf no longer fails the
  read of the declaration (exit 3, with the TOML line and column): it is a
  problem in `schema_problems`, naming the book and the entry and the words it
  takes, told with the others (exit 1). In the library, `FieldType` is
  `Scalar(ScalarType) | Enum(..)`, a declaration as written keeps these words
  as text (`FieldTypeDecl::Word`, `WrittenLinkDecl::count` and `means`,
  `WrittenPresetValues`), and `read_word` reads them, with
  `SchemaProblem::UnknownWord` for one it does not take (#126).
- `check` and `stale` write one warning line on stderr per cause of names that
  cannot be told now, not one per name: names of one space with an equal reason
  are one line, which says the reason once, how many names, and the documents
  that write them by key. A cause of one name keeps the line it had. The JSON
  answers still list every name (#99).

### Removed

- In the library (#175): `Ledger::artifact_same_meaning` and
  `Ledger::not_declared_by` (the frame has it: `Framed::not_declared_by`).
- In the library (#153): `Ledger::read_pins`, `Ledger::reading` and
  `Ledger::quorum` (the approval that stands has them:
  `ApprovalView::read_pins`, `StandingApproval::reading` and
  `StandingApproval::quorum`), `Ledger::pins_read_now` and `Asked::decision`,
  the public `Ledger::pin_same_meaning`; `snapshot::ItemNow`,
  `snapshot::ItemRole`, `snapshot::SeenHash`, `SnapshotItem::changed_from`,
  `SnapshotItem::role`, `SnapshotItem::seen` and `SnapshotItem::moved`, and the
  public `snapshot::doc_now` and `snapshot::DocNow`. No answer changes.

### Fixed

- `judge exempt --artifact` (#120): when parts of the listing of a cover are in
  another space than its link of parts, the name is no longer taken as a part, and
  the exemption is refused as one that cannot be told.
- `stale` offers `judge approve <ref>` (with `--until`, `--actor`, or for a
  pending upstream) only when the frame would take the approval: no longer for
  an approval on an upstream decided against, of a document that is not valid,
  on a link that cannot be followed, on an artifact that cannot be told now, or
  one that would close a cycle among the frames (#182).
- `stale` offers `judge approve --stale` for an origin only when the run would
  approve one of its approvals again: an approval the run refuses (on an
  upstream decided against, a deprecated one with successors included, or on an
  artifact that cannot be told now), and what stands on it, are no longer
  counted (#176).
- `judge same` offers only an edit that `stale` tells as a change: of an
  approval whose document is valid, of a document or of a name under a Depends
  link that still writes it, with the comparison that link declares, and not
  one a declaration made before a move already keeps. It joins pinned hashes
  along each pin's own moves, tells a second declaration by the same name by
  each pin's own way, and its refusals follow the same pins, in one order
  (#175).
- No problem or refusal prints a value as Rust debug output: books clashing on
  a key prefix ("the books `a` and `b` use the key prefix `X`"), a refused
  approval of a document that is not valid, of a link that cannot be followed
  and of a cycle (which names its members by key), and a name read or linked in
  more than one space ("`file` and `rust-item`"). A refused approval on a
  document that does not stand names it by its key (#130).

- The page of `whyshelf_core::domain::shelf` and the doc of `Slug` no longer
  describe the earlier model, removed in #9, as present; the doc of `Slug`
  states its own rules (#98).
- `new` with no `--key`, finding a file at the key it chose (another run
  writing at the same time, or a file whose front matter cannot be read),
  passes over it to the next number, so runs started together in one working
  tree each write a document at a key of their own. After 64 keys each with a
  file it writes nothing and says to run again once the other runs are done or
  the files `check` lists are put right. `new --key` of a key that is there is
  refused as before. In the library, `Shelf::replan_after_taken` decides, with
  `PlanAfterTaken` and `NoFreeKey` (#124, #125).

## [0.1.0] - 2026-11-12

### Added

- Books: a project declares its own kinds of document (books, with key
  grammars, fields and links that depend, inform or replace), and approvals
  are records whose freshness is derived on every read (#7).
- `whyshelf new`, which makes a document valid for its book and never writes
  over a file (#8); `--title` is optional, a shorthand for `title=` (#19), and
  `<entry>+=<item>` gives a list item that holds commas (#20).
- Links to files that are no document (artifacts), pinned by an approval, and
  `get --approved` and `diff`, which read back what an approval saw (#7).
- `judge same`, a declaration that an edit keeps the meaning, and
  `judge withdraw`, which takes back a record by its id (#10).
- `compare = "lines"` and `ignore` on a link to files: indentation and runs of
  white space, blank lines and declared comment lines do not count (#11).
- `cover = true` on a link into a book: `check` reports a document no such link
  reaches (#18).
- A value a front matter does not hold is told with the kind it was read as
  (#22).
- `whyshelf stale --exit-code`, and `just check` (so CI) fails when the
  repository's own books are not clean or an approval does not hold (#24).
- Every row of an answer carries `decision`: the decision that stands about
  the document, with its record's `judgement` id, `actor`, `at` and `reason`
  (#32).
- `stale` answers `origins` too: each document, file, cycle or the
  declaration where the stale approvals start, with the approvals it
  degrades, so an edit of a file several approvals pin is read once (#34).
- A path of a link to artifacts that names no file is told: `check` lists it
  under `absent` (it stays clean), `judge approve` under each judgement's
  `absent`, and its row has an `artifact_absent` notice (#36).
- `whyshelf map` answers what the declaration says, every book and every link
  in its order, with a drawing of them; a book may say what it is for with
  `description`, one line (#39). Answers that list books, fields or links
  (`check`'s `books`, the missing entries of an invalid document, `not_covered`
  notices) now follow the declaration's order, not the order of the names.
- `whyshelf unlinked` answers the documents no link reaches and none leaves
  (`isolated`), then those with no link in or out where the declaration lets
  one be; documents decided against are listed apart. It is a question, not a
  rule, and never fails the check (#47).
- `whyshelf fmt` writes every document's file in the one form `new` writes
  (`id` and `key` first, every text in double quotes, the whole text with
  `\n` line endings and no trailing white space, as it is read), only
  where the text read back is the same reading, so no hash or approval
  changes; a file it cannot write so (unparsed, a comment in its front matter,
  a form that would read otherwise, read-only, more than one link, changed
  since it was read) is left as it is and listed. A rewrite replaces the file,
  so its owner and extended attributes are not kept. `fmt --check` writes
  nothing and exits 1 while a file is not in the form or would be left alone
  (#44).
- `cover` takes a strength: `true` or `"error"` fails `check` as before, and
  `"warn"` lists the documents the link does not reach and leaves `check`
  clean, with a warning line on stderr for each. `check`'s `uncovered` and the
  `not_covered` notice gain `severity`, and `map`'s links `cover_severity`. A
  quoted `cover = "true"` is now a problem of the declaration, not a failure
  to read it (#49).
- `judge approve --stale --reason <text>` approves again, in one run and
  upstream first by the links, every approval that is expired or stale and
  would hold once approved. The rest are left out, listed under `left_out` with
  why (`broken`, `refused`, `stands_on`) and warned of on stderr; pending
  documents are not touched (#41).
- Presets of links to artifacts, and a default: a link may name
  `preset = "<name>"` and write only what differs; a project declares its own
  with `[[preset]]` (optionally `from` another), and `[defaults] artifact =
  "<preset>"` is the preset of a link that names neither a preset nor a space.
  The file adapter offers `file` (space `file`, `bytes`, `depends`). Presets
  are expanded before the declaration is checked, so pins, causes and notices
  see only the values; `map` gives each link's `preset` and
  `preset_by_default`, and draws `preset=<name>`. `means` may be left to a
  preset. `compare` and its `ignore` are one value, and a `from` of a preset's
  own name refines the built-in of that name. A problem of the declaration now
  says its reason (#54).
- The space `rust-item`: a Rust path (`crate::module::Item`, `Type::member`)
  is looked up in the docs rustdoc wrote in the project's build directory
  (`CARGO_TARGET_DIR`, `build.target-dir`, or beside `Cargo.toml`; no program
  is run), and is there, absent, or cannot be told when the docs of its crate
  are not built or not rustdoc's. Its adapter offers the preset `rustdoc`
  (space `rust-item`, `presence`, `depends`): an edit of an item changes
  nothing, and an item that goes away breaks the approvals that stand on it.
  `check` writes each name that is absent or cannot be told on stderr, and
  `stale --exit-code` exits 1 while an approval stands on a name that cannot
  be told (#56).
- `whyshelf stats [--since <time>]`, a reading command that derives from the
  ledger how the work went: approvals per document and per book with those
  made again and those revoked, the time from a document's identity to its
  first approval, the runs of `judge` (decisions of one time and actor) and
  their sizes, and the documents and files whose pinned hash changed under
  approvals made again. No measure reads a clock, so the same ledger gives the
  same answer (#58).
- The answer of `whyshelf stats` carries a `drawing`, a plain text summary in
  five sections that a person reads with `jq -r .drawing`, made from the
  answer alone (#64).
- `judge approve` leaves out a document whose standing approval a new one
  would only repeat (the same frame and the same expiry), lists it under
  `left_out` with the reason `repeats` and warns of it on stderr, so a command
  run twice writes its records once; `--again` writes it anyway. In the library,
  `ShelfApp::judge` and `judge_all` return `JudgedAll` (`judged` and
  `left_out`) (#66).
- `whyshelf judge moved <old> <new> --reason` declares that an artifact moved.
  An approval's pin of the old name, made at or before the declaration, is
  read as the new name: an unchanged move leaves the approval as it was, a move
  with an edit is `artifact_changed` at the new name instead of broken, and a
  link that still writes a name left behind is the cause `artifact_moved`,
  listed by `check` and warned of on stderr. `get --approved`, `diff` and the
  causes show the name pinned and, beside it, `read_as` (#42).
- `whyshelf moves` lists the names approvals pinned that are gone now, and
  the moves each space can suggest for them: for files, one whose content is
  what was pinned, and the renames Git sees between the approval's revision
  and the index. It declares nothing and writes nothing (#69).
- `whyshelf init` writes a minimal declaration, and `whyshelf init --sample` a
  declaration of four books (finding, requirement, decision, verification)
  with one pending document each, in one chain. Neither writes over anything,
  a parent directory included, nor approves; a write that fails part way names
  what was written and leaves no file half written. The manual starts with
  Getting started (#71).
- `judge approve --pending [<ref>...] --reason` approves the documents never
  approved, or those the named ones stand on through `depends` links, upstream
  first in one run, as `--stale` does for stale ones; the two may be given
  together, and each entry names the rule that took it. In the library,
  `ShelfApp::approve_chosen` is the one use case of both (#91).
- A book may declare which files under its `dir` are its documents: `include`
  and `exclude` patterns of `*`, `?` and `**`, and `without_front_matter =
  "skip"` to leave aside a file with no front matter at all, which `check`
  lists. A front matter that opens wrongly is never skipped, `new` refuses a
  key outside the range, and a book that declares none of them reads as
  before (#92).
- A space `rust-test` names test functions (`<file>.rs::<module>::<fn>`), and
  the built-in preset `test` pins each one's own tokens, so an edit of another
  test in the file, or of whitespace, comments or docs, makes nothing stale.
  It reads the file with a shallow scan of its tokens and runs no program
  (#79).
- `whyshelf judge exempt <ref>... --from <book>.<link> --reason` records that
  one document is not expected to be reached by one covering link. It is then
  no gap of that cover, `check` lists it, and an exemption that is no longer
  needed, or is held twice, is told until it is withdrawn. An exemption that
  would be unneeded at once is refused (#78).
- `whyshelf init --template minimal | sample | qa-first` chooses a built-in
  template; `--sample` stays as a shorthand for `--template sample`.
  `qa-first` is the sample's four books with two rules loosened and marked, so
  verifications can be written before the decisions they check, and the manual
  says how to tighten them at release (#82).
- A template `experiment` keeps a pre-registered measurement as two
  verifications: a plan that pins its table (`sheet`), approved before the run,
  and a result that pins its record (`log`) and names its plan (`plans`),
  approved after it. `init` writes the table beside the documents. A built-in
  preset `code` pins only that a file is there, for a decision's link to its
  code (#93).
- A space `js-test` names TypeScript and JavaScript tests by their titles
  (`<file>::<describe>::…::<test>`), Playwright's `test.describe` and the usual
  aliases included, and the built-in preset `js-test` pins each one's own call,
  so an edit of another test, or of whitespace or comments, makes nothing
  stale. It reads the file with a lexer of its own and runs no program (#90).
- whyshelf's own requirements, decisions and verifications are kept as books
  in the repository (#7; extended in #12).
- `release-plz.toml`: a release is a release PR that bumps the workspace
  version; after its merge, `release-plz release` publishes the four crates
  and tags `v<version>`.

### Fixed

- A front matter that holds several values of kinds it does not hold tells
  every one, each with its key and kind, not only the first; and a whole
  number beyond 64 bits is told as too large or too small, not as a front
  matter that is not valid YAML (#21).
- `init` and `new` follow a link on a path only while it stays inside the
  root: a book's directory, or another parent, that links out of the root is
  in the way, where a document could be written outside the project (#93).
- Every call of Git goes through one runner that lets nothing of the
  repository choose a program or write: a clean or process filter the
  repository configures no longer runs when an address is made, a partial
  clone fetches nothing, and every call stops after a bound of time. A name of
  a file whose path leaves the root through a symbolic link cannot be told,
  where it was read from outside the root (#69).
- `--since` and `--until` take an RFC 3339 time with an offset or `Z`, or a
  date written `YYYY-MM-DD` (the start of that day in UTC). A time with no
  offset was read as its date, its time dropped in silence; it is now refused
  with exit 2, as is a date in another form (#64).
- whyshelf's own verifications say `e2e` for the tests that run the binary: a
  verification that rested on both kinds of test is split in two (#45).
- A path names a file only as written, ASCII case included: on a file system that
  does not tell case apart, `justfile` read the file `Justfile`, which Git and
  CI on Linux do not find. An approval made there that pinned such a path is
  now broken (`artifact_gone`) until the path is written as the file is named
  (#36).
- An upstream edited inside a cycle of frames, where no `Via` passes, is a
  root of the approval that pinned it; it was left out of the roots. An edit
  or a cycle reached two ways up is one root (#34).
- A wrong argument, or none, is answered with the error JSON of a request and
  exit 2, as every wrong request is; only `--help` and `--version` answer in
  text, and there is no `help` command (#28).
- Statements of the books and of the documentation that the code does not
  hold, found by a blind evaluation, and a test of the ledger that checked
  nothing (#26).

### Changed

- The README is the way in: what whyshelf does, getting started with
  `init --template`, the model in brief, the commands at a glance and the gate
  for CI. Every command it shows runs as written; the manual keeps the rules
  (#84).
- A link to artifacts names its space (`space = "file"` for files of the
  project); one with no space, or an unknown one, is refused. Everything
  outside the documents is an artifact of a space, resolved by that space's
  adapter, and files are one space among others. A name resolves to present,
  absent, cannot tell or not a name: an approval on a name that cannot be told
  is refused, and one that later cannot be told is a notice, listed by `check`
  under `unknown`. `presence` compares only whether an artifact is there. Every
  answer about an artifact carries its `space`; pins stored before spaces read
  as files and stay as stored (#38).

- The commands are flat verbs (`whyshelf check`, not `whyshelf books check`),
  and every JSON answer carries `"version": 1` (#9).
- The normalization of a document's text is a function of the domain,
  `whyshelf_core::domain::shelf::doc::normalize`; `whyshelf_infra` no longer
  has one of its own. whyshelf's own decisions state one rule each (#30).
- The end-to-end tests of `whyshelf-cli` are one file per feature, sharing
  their helpers in one module, and whyshelf's own verifications each name the
  files of their feature; a test fails when one file is named by more than two
  verifications. Temporary directories of these tests hold a counter, so tests
  run in parallel never share one (#60).
- The end-to-end tests show on the binary the whole order of who judges: the
  actor given, else `WHYSHELF_ACTOR`, else Git's `user.name`, and with none the
  judgement is refused, whatever a file of the project says; they run with the
  person's Git settings shut out (#62).

### Removed

- The fixed-stage model that came before books (#9).
- The sample declaration `books.sample.toml` and `whyshelf_infra::shelf::books::SAMPLE`,
  in favour of `whyshelf init --sample` (#71).
