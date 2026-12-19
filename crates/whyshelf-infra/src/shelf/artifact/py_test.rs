//! The adapter of the space `py-test`: the tests of a project's Python source, by the
//! file they are in, the classes around them and their function, read from the source
//! without running any program.
//!
//! | what | what it does | with |
//! |---|---|---|
//! | [`PyTestSpace::resolve`] | reads each file named, by the rules of the space `file`, lexes it once with the lexer of this module, indexes its levels once, reads the bases of its classes through the modules of the project where what they are may change an answer (bounded), and finds each test named in the index; the text of a test, and what runs with it from the test side of the project, is what is compared | [`file`](mod@file) |
//! | [`PyTestSpace::current`] | the text of a named test now | the same |
//! | `resolve_earlier` | each name read under version 1 of the interpretation, for `judge reinterpret` | the same |
//! | [`presets`] | the preset `py-test`: the space, `compare = "bytes"`, `means = "depends"` | values |
//! | the listing | the tests of the `.py` files a selection takes, through the one listing of the spaces of tests | `test_listing` |
//!
//! ```text
//!   name ──<file>.py::<Class>::…::<function>?── no ──► not a name (why)
//!     │ yes
//!   the file, by the rules of the space `file`
//!     ├─ no file there ──► absent
//!     ├─ a link out of the root, too large, cannot be read, not UTF-8 ──► cannot tell
//!     └─ lexed once (this module's lexer, no recursion), nesting held to MAX_DEPTH
//!          ├─ does not lex, or nests too deep ──► cannot tell
//!          └─ indexed once: the module body, and the body of each class read as a test
//!             class, with the blocks of their compound statements
//!               ├─ the bases of a class whose role or header they may change, read
//!               │  through the modules of the project (bounded) ──► take it out
//!               │  (`__test__`), leave it untold, or promote
//!               ├─ found: the decorators, the `def` and the suite, and what runs with
//!               │  it from the test side ──► there (its text)
//!               │    └─ a file it holds cannot be read, a base or a module cannot be
//!               │       told, a load by no literal, past the bound of its walk
//!               │       ──► cannot tell
//!               ├─ not found, and something on the way may make it ──► cannot tell
//!               └─ not found ──► absent
//! ```
//!
//! Resolving runs no program: it reads the file and lexes it. No test runner
//! (`pytest --collect-only`) is asked, since running one runs the project's code, its
//! `conftest.py` and its configuration.
//!
//! # The names of the space
//!
//! A name is `<file>::<segment>(::<segment>)*`:
//!
//! - `<file>` is everything before the first `::`: a path of the space `file`
//!   (relative to the root, `/` between parts, no empty, `.` or `..` part), ending in
//!   `.py`. A file whose path holds `::` cannot be named.
//! - Each segment is a Python identifier as written, read by the one lenient helper of
//!   the lexer (an ASCII letter or `_`, or any character beyond ASCII that is not
//!   white space, then the same and digits). A hard keyword is no segment; the soft
//!   keywords (`match`, `case`, `type`, `_`) are identifiers.
//! - The last segment is the function, and the segments before it are the classes it
//!   is in, outermost first: `tests/test_cart.py::TestCart::test_adds`.
//! - There is **no parameter id**: a segment with `[` is no name. The ids come from
//!   values at collection time and every case has the same source text, so the name of
//!   the function holds every case.
//!
//! A name is pytest's node id without its parameter part, when pytest's root
//! directory is the root of the project.
//!
//! # Positions
//!
//! A name holds no position in a file: it names a function whole.
//!
//! # Equal names
//!
//! Segments are compared code point by code point, as written. Python reads
//! identifiers through NFKC, so two spellings of one identifier that only NFKC makes
//! equal do not meet here. The path of the file is compared as the space `file`
//! compares one, case included. No name is rewritten into another.
//!
//! # One thing for a name
//!
//! Every `def` of the name on the level searched (twins under two `if`s, say, or one
//! after another) is one test, their texts joined in the order of the file, one empty
//! line between. A class is the one its level holds when its code ends ("What may make a
//! test"): twin classes are not joined.
//!
//! # Prefixes of the names
//!
//! `judge moved --prefix` moves every name under a prefix at once, and this adapter
//! says which names are under it and what each becomes
//! ([`NamePrefixes`]). A prefix is of one of two forms, and a text is of one only:
//!
//! - the parts of the path of a file, when the text has no `::` (`tests/test_cart.py`
//!   is the parts `tests` and `test_cart.py`; one `/` at its end is dropped): a name
//!   is under it when the parts of its file's path start with the prefix's;
//! - a file and the first segments of a path in it, `<file>.py::<segment>(::<segment>)*`:
//!   a name is under it when it is in that file and the segments of its path in it
//!   start with the prefix's.
//!
//! The same name under `to` is built of the parts as they were written: the parts of
//! `to`, then the rest of the name's. A `to` of the other form than `from`, one that
//! cannot be read, or a name built that is none (a file that is no `.py`, a name too
//! long) makes each name under `from` unbuildable, with why. A `from` of neither form
//! is no prefix of the space's names. The adapter looks for no text in a name.
//!
//! # Reading the file
//!
//! The file is read as the space `file` reads one ([`file`](mod@file)): its path is
//! compared as written, ASCII case included; a symbolic link on it is followed only
//! inside the root; and a file larger than [`MAX_FILE_BYTES`] is not read. It is
//! UTF-8, a mark of byte order at its start skipped; a coding cookie is not read.
//!
//! It is lexed once, in one loop with no recursion, into a flat list of tokens; no
//! expression is parsed, so no nesting can exhaust the stack. The lexer reads the line
//! ends `\n`, `\r\n` and `\r`, comments, continuation by backslash and by bracket,
//! `NEWLINE`, `INDENT` and `DEDENT` (a tab to the next multiple of eight; tabs and
//! spaces that disagree are a fault), strings with the prefixes `r u b br rb f fr rf t
//! tr rt`, single or triple quoted, f-strings and t-strings under PEP 701 (nested
//! quotes, nested f-strings, conversions, format specs with fields, `{{` and `}}`,
//! comments and line ends inside a field), numbers, identifiers, and operators by
//! longest match. Brackets, indents and fields of f-strings nest at most
//! [`MAX_DEPTH`] deep. Anything else is a fault, and the file cannot be told.
//!
//! # Finding the test
//!
//! It is pytest's **default** discovery, read statically, at interpretation 2:
//!
//! | pytest's default | py-test | why |
//! |---|---|---|
//! | `python_files = test_*.py *_test.py` | **not applied**: any `.py` file named or selected is read | the selection chooses the files, and applying the default would make a project with another configuration look to have no tests |
//! | `python_functions = test` (a prefix) | a `def` or `async def` whose name starts with [`TEST_PREFIX`] on a level | the default |
//! | `python_classes = Test` (a prefix) | a `class` whose name starts with [`CLASS_PREFIX`] on a level; its body is a level; classes nest | the default |
//! | a class with `__init__` or `__new__` is skipped, but not a `unittest.TestCase` subclass: pytest's collector of a unittest case does not look for a constructor, makes an instance of the class with the name of a method (`"runTest"`), which fails where the constructor does not take that name, so that nothing is collected, and otherwise collects the names unittest's loader gives, never a class nested in the test case | its own `def __init__` or `def __new__`, with no trusted `TestCase` base, makes it no test class: a name through it is absent; unless its bases reach a test case through the classes of the project, read to their end ("The bases of a class"): then it is a unittest test case, entered for the functions of its own level and those it takes from its bases only, and, as in every unittest test case, a class nested in it is never entered. A constructor counts as Python's lookup finds it, from a base too: a plain class that takes one from a base is no test class, and a unittest test case whose constructor does not take one argument by its place, or needs another, is none | the default |
//! | `@staticmethod` and `@classmethod` methods are collected | a `test*` method stays a test under them | the default |
//! | a function is collected only when it is callable and its `__test__` is not false, so a decorator may make it no test | a `def` under `property` or `functools.cached_property` is no test; one under a decorator of the project that is not read to give a function back cannot be told ("The decorators of a test") | the default |
//! | a class whose `__test__` is `True` is collected whatever its name | a class whose `__test__` certainly comes to `True` is read as one whose name starts with `Test`; one where it may be true, and nothing else makes it a test class, is not entered, and its header may make a test | the default |
//! | `unittest.TestCase` subclasses are collected whatever their name | a class with a base of [`TRUSTED_BASES`] (`unittest.TestCase`, `unittest.IsolatedAsyncioTestCase`, or `TestCase` and `IsolatedAsyncioTestCase` bound by `from unittest import …`, on the module level) is a test class; so is a class with `test*` methods whose bases reach one through the classes of the project, a class whose name starts with `Test`, with a constructor or not, whose bases reach one, and a class of another name with no `test*` function of its own whose bases reach one (row X) ("The bases of a class"). Each is a unittest test case, entered for the functions of its own level and those it takes only: a class nested in it is never entered, and a name through one is absent | a spelling alone is not trusted |
//! | a module collects the names its namespace binds, those it imports among them (`collect_imported_tests`, true by default); the plain collector of a class collects the names the `__dict__` of the class binds, those its body imports among them (the filter of imported tests applies to a module alone) | a name the module level, or the body of a class entered for the classes nested in it (a plain test class, or one that may be; never a unittest test case), holds when its code ends by `from m import N` or `from m import N as L`, whatever the name, is read as the class `class L(m.N): pass` ("The bases of a class"): it is a class with no level of its own, which takes the `test*` functions a unittest test case of the project adds by name, and a listing lists them under the name it binds (`TestOrders::OrderCases::test_total` for one in the body of `TestOrders`) | the default |
//! | unittest's loader collects the `test*` names a test case inherits (`dir`), each a method to it, a class named so among them, and enters no class nested in it | a name through a class nested in a unittest test case whose name starts with `test` cannot be told; a test class that is a unittest test case (a trusted base of its own, or bases that reach one), whose bases add `test*` functions by name and nothing else that may add a test, its `__test__` through them read as today, takes those functions: a name through it that is no `def` of its own level is there, its text the `def` Python's order of the class finds first ("What runs with a test"), unless its level may make a function or binds the name otherwise, or one of several classes of a name may be held on the way (cannot tell); a listing lists it. A class nested in such a test case is never entered | the default |
//! | `__test__ = False`, read by Python's lookup: the class's own `__dict__`, then its bases | on a level, it makes nothing a test there; `True` on the module level changes nothing; any other value may make or unmake tests; a class whose `__test__` certainly comes to `False`, by its body or its bases, is no test class, unless a file loaded beside its file may set it ("The files loaded beside a file of tests"), and one where a literal `False` on the way may decide but that cannot be told is not entered ("The bases of a class") | it can be told when literal |
//! | in a `unittest.TestCase` subclass in which unittest's loader finds no `test*` name, its own or one it inherits, the method [`RUN_TEST`] is collected when the class has it, its own or inherited; a plain class never collects it | a test class that is a test case (a trusted base of its own, or bases that reach one), with no `test*` function or class of its own that certainly stays one, whose bases add no test and whose `__test__` through them is read as today, and whose level, or a class its bases read, binds [`RUN_TEST`]: the name [`RUN_TEST`] through it cannot be told ("What may make a test"); any other name through it is answered as without it | a `def runTest` is never a test by its name, and answering it there, with its text, would change what is absent: a raise of the interpretation |
//!
//! A *level* is the module body or the body of a test class, together with the
//! blocks of its compound statements (`if`, `try`, `with`, `for`, `while`, `match`). The
//! body of a `def`, a `lambda` or a class that is not a test class is never part of a
//! level; the body of a test class that is a unittest test case (a trusted base of its
//! own, or bases that reach one: "The bases of a class") is a level for its functions
//! only, whose classes are never entered. A function decorated `@pytest.fixture` or
//! `@fixture` is no test. Decorators on a test are part of its text, and may make it no
//! test ("The decorators of a test").
//!
//! The pytest configuration (`python_files`, `python_functions`, `python_classes`,
//! `testpaths`, `norecursedirs`, `confcutdir`, `rootdir`) is not read, in any of its
//! files: which one pytest picks depends on its command line and environment, so
//! "content only, of its sources" could not be kept. Reading it later is a decision of
//! its own, not a free change.
//!
//! # What may make a test
//!
//! When a test is not found, the answer is "cannot tell" rather than "absent" if a
//! level on the way holds (each looked at only on the levels where the test, or the
//! class sought, would be):
//!
//! - `from x import *`;
//! - a name that starts with `test` (where a function is sought) or `Test` (where a
//!   class is) bound otherwise than by `def` or `class`: an import, an assignment, a
//!   `for` target, `with … as`, `except … as`, a walrus. On the module level, an
//!   import the module holds under a `Test` name, by `from m import C`, is read as
//!   the class pytest collects under the name (the last row of "The bases of a class"):
//!   it goes where that class keeps no header and runs no [`RUN_TEST`] (`m.C` adds
//!   nothing, or adds `test*` functions by name to a test case, which are then its
//!   names, or its `__test__` certainly comes to `False` and no file loaded beside the
//!   file of tests may set it). On another level, such an import stays a statement that
//!   may make a test, whatever `m.C` is;
//! - an import by `from m import C` on a level entered for its classes (the module level,
//!   or the body of a class entered for the classes nested in it), read as the class
//!   pytest collects under the name it binds, where it keeps its header (`m.C` is a test
//!   case that may add a test, or whether pytest collects it cannot be told, or a base on
//!   the way of the project is not read to its end), or where [`RUN_TEST`] is sought
//!   through it and it runs it;
//! - a class or an import of one its level **may** hold under the name when its code ends,
//!   beside another binding. A level holds, per name, what the last binding statement that
//!   ran stored: its statements of the level itself all run, in the order of the file, and
//!   one in a compound block may run or not; so the last binding of the level itself and
//!   every binding after it may be held, and, where none is of the level itself, any of
//!   them or none. Where the one held is a class, or an import of the level itself, it is
//!   entered as that, and every binding before it is nothing: a class a later class, import,
//!   assignment, `def` or `del` of its name overwrites is not entered, nor is an import a
//!   later one overwrites, under a `Test` name too. A class in a block that is the one
//!   binding of its name is entered as any. Otherwise (an import in a block of its level,
//!   as under `if TYPE_CHECKING:`; a class in each branch of an `if`; an import and `C =
//!   None` under `except ImportError:`; an import of a name its module may bind to no
//!   class) none of them is entered, and the first in the order of the file that would give
//!   a test under the name is a statement that may make one; where none would, they are
//!   nothing, but for a test sought through a class of a library (below);
//! - **a statement that calls or stores through a chain** (`f(…)`, `a.b[c](d)`,
//!   `a.b[c] = …`, `a.b += …`, `del a.b[c]`), unless the chain is harmless. A chain
//!   is harmless only when its first name is one of [`HARMLESS`] (`pytest`, `print`,
//!   `logging`, `warnings`, `sys`, `os`, `unittest`) **and** no link of it is one of
//!   [`HARMFUL_LINKS`] (`modules`, `__dict__`, `setattr`, `__setattr__`, `vars`,
//!   `globals`, `locals`, `exec`, `eval`), whether written as an attribute, a name
//!   called, or a subscript. So `sys.path.insert(0, d)` and `pytest.importorskip("x")`
//!   are harmless, and `sys.modules[__name__].__dict__["test_x"] = f`,
//!   `setattr(sys.modules[__name__], "test_y", f)`, `globals()["test_z"] = f` and
//!   `vars()[n] = f` may make tests;
//! - for a test class on the way: a base that is not trusted, unless its bases are read
//!   and add nothing, or add test functions by name to a test case that takes them
//!   ("The bases of a class"), a decorator on the class, a
//!   `metaclass=` keyword, a `__test__` that is no literal, or a chain store in its
//!   body. A base of `object` adds nothing, and is no such base; the bases of a generic
//!   class are read after its parameters (`class TestBox[T](Base):`). A class of pytest's
//!   plain collector keeps it too where the body of a base imports a class that gives a
//!   test, or may, as pytest collects it through the class;
//! - a `def` of the name whose decorators may leave it no test ("The decorators of a
//!   test"), by the decorator; and, in a unittest test case, a class of a name that starts
//!   with `test`, by its header;
//! - a class on the way whose bases leave untold whether pytest collects it (its
//!   `__test__` through them, or a base of the project not read to its end): its header,
//!   with what they came to. It is not entered, so a name through it, found or not,
//!   cannot be told, and a listing lists none of its names; a class nested in a class
//!   entered for its own functions only (a unittest test case: a trusted base of its
//!   own, or bases that reach one) is never entered either, and nothing of the
//!   class around it may make it: a name through it is absent, unless a level before
//!   that class holds something that may make it;
//! - a class on the way whose `__test__` certainly comes to `False`, or an import of one,
//!   where a file loaded beside the file of tests may set it ("The files loaded beside a
//!   file of tests"): its header, or the statement of the import, with that file and why.
//!   It is not entered, and a listing makes the file a part;
//! - where a name that starts with `test`, or [`RUN_TEST`], is sought in a class that is no
//!   test class by its name, or in an import read as one, that is, or is built on, a class
//!   imported from a module that is no file of the project, with no literal `False` of
//!   `__test__` on the way: the header of the class, or the statement of the import. The
//!   library's class is not read and may define the test. Any other name through it
//!   (`Fake::send`), and one through a class nested in it, is absent. A listing seeks no
//!   name, so it does not count this, and the file stays listed whole (Known limits);
//! - where [`RUN_TEST`] is sought in a test class that runs it (the table of "Finding
//!   the test"): the binding of it on the class's level, or, when the class takes it
//!   from its bases, the header of the class. A listing makes the file of such a class
//!   a part.
//!
//! A class that is not a test class by name, with a base that is not trusted and
//! `test*` methods, may be one: a name through it is there when found and cannot be
//! told when not, and a listing makes its file a part, with the methods found listed
//! in the part.
//!
//! The reason names the first statement that may make the test with its line and
//! column, and how many more there are; when that is the header of a class whose bases
//! were read, it says what they came to. Calls inside an expression (`x = f()`), inside
//! a function body, or in a decorator do not count: a helper that makes tests is seen
//! where it is called on a level, not where it is defined.
//!
//! # The decorators of a test
//!
//! Each decorator of a `test*` function is read the same way, whatever level the function
//! is on and whichever class takes it; the first line that holds tells:
//!
//! | the decorator | the function |
//! |---|---|
//! | `pytest.mark.<name>`, `staticmethod`, `classmethod` | stays a test |
//! | `property`, `functools.cached_property` | is no callable, so no test |
//! | a name of `pytest` or `unittest`, an alias of one, or a name bound to one call of one (`slow = pytest.mark.slow`, `needs_db = pytest.mark.skipif(…)`, `needs_net = unittest.skipIf(…)`) | stays a test |
//! | a name of a module that is no file of the project, or another builtin, or a name bound to one call of one (but of `property` or `functools.cached_property`) | stays a test: what it does is not read |
//! | a `def` of the module level of a file of the project that gives back a function | stays a test |
//! | anything else: another thing of the project (a class, another `def`, a value a call of one made), a name not read to its end, a name the body of the class binds, an expression that is no name | cannot be told |
//!
//! A `def` gives back a function where it is written so, and its body is read no further:
//! it is no `async def`, has no decorator of its own and no `yield`, names `__test__`
//! nowhere, and ends in a `return` of its own level; each `return` of it gives back its
//! first parameter, a mark of pytest of it, or a `def` written in it, itself with no
//! decorator but `functools.wraps` of that parameter; and it does nothing else with either
//! but look at an attribute, or store one it writes by name: it binds neither again, deletes
//! neither, calls neither itself and hands neither to another function. Used as `@deco(…)`,
//! each `return` gives back a mark of pytest, or a `def` written in it that is such a
//! decorator. So a decorator that registers the function (`REGISTRY.append(f)`) cannot be
//! told, as what it hands it to is not read.
//!
//! A function under one decorator that cannot be told cannot be told; else under one that
//! makes it no callable, it is no test. Twins of one name of which one is a test and
//! another is none cannot be told.
//!
//! # The bases of a class
//!
//! The bases of a class are read only where what they are may change an answer: a
//! class on a level that is read, read as a test class or as one that may be without
//! them, or whose name starts with `Test` and that has a constructor and no trusted base
//! (row C), or whose name does not start with `Test` and that has no `test*` function
//! of its own and no trusted base (row X), with a base that is neither trusted nor
//! `object`. Its other bases are trusted by the rule above. The body of a class with a
//! trusted base of its own, or of row C or X, is not read for more such classes: no
//! class nested in it is ever entered. The
//! classes of row X are read in a second stage of the same walk, after the others: the
//! walk reads them only in a pass where the others need no file, so what the others
//! come to, the files they ask for and their order are as without them. The names the
//! imports of the module level bind (the last row) are read in a third stage, after
//! both, the same way; and the names the imports of the bodies of classes bind (the
//! last row too, for a class entered for its classes) in a fourth, after the module
//! level's, the same way. What these come to opens more: the classes and imports of the
//! body of a class `__test__ = True` makes a test class, and the imports in the bodies of
//! the bases of a class of the plain collector, read in a fifth stage; and where the
//! decorators of the tests lead, read in a sixth. The files loaded beside the file of tests
//! are read in a seventh, only where a class or an import is switched off ("The files loaded
//! beside a file of tests"). What the bases come to is read in this order:
//!
//! 1. **`__test__` through them.** pytest collects a class only when Python's lookup of
//!    `__test__` finds no false value: the class's own `__dict__`, then its bases in the
//!    order C3 makes, a hook of a class it is built on able to set it. When that lookup
//!    certainly finds a literal `False`, the class is no test class: a name through it,
//!    found or not, is absent, and a listing lists none of its names, unless a file loaded
//!    beside the file of tests may set it ("The files loaded beside a file of tests"). When
//!    a literal `False` on the way may decide it but the lookup cannot be told, or a base of the
//!    project was not read to its end, the class is not entered: a name through it,
//!    found or not, cannot be told, and its header makes a listing of its file a part
//!    that lists none of its names. With no literal `False` on the way, a class whose name
//!    and bases make it a test class is read as without the switch. Any other class is a
//!    test class of the plain collector where the lookup certainly finds a literal `True`;
//!    where it may find a `True`, or a value bound and not read, it is not entered, and its
//!    header may make a test.
//! 2. **Otherwise they tell which collector collects it.** A class read as a test class
//!    stays one, and one that may be is one whenever they reach a test case. A class
//!    with a trusted base of its own, and a class whose bases reach a test case, whatever
//!    they add and whatever its name, is a unittest test case: pytest's collector of a
//!    unittest case collects any subclass of `unittest.TestCase`, and yields only the
//!    names unittest's loader gives, never a class nested in it. So such a class is
//!    entered for the functions of its own level and those it takes only: a class nested
//!    in it is never entered, and a name through one is absent, unless a level before
//!    the test case holds something that may make the class sought. Only a class whose
//!    name starts with `Test`, or whose `__test__` certainly comes to `True`, and whose
//!    bases do not reach a test case (they reach none, or a base is outside the project:
//!    Known limits), or one that may be a test class, enters the classes nested in it. So nothing that is there without them changes,
//!    but a test through a class nested in a class they make a test case, which turns
//!    absent. Row C, a class whose name starts with `Test` and that has an `__init__` or
//!    `__new__` and no trusted base, and row X, a class of another name with no `test*`
//!    function of its own and no trusted base, are no test class without their bases (but
//!    for a class of another name that `__test__ = True` in its body makes one), so
//!    a name through one is absent (or cannot be told, beside an import that may bind
//!    it); with them, a test through it may be there, and one not found cannot be told
//!    where they may add, or where whether it is collected is not told, and its file may
//!    then become a part. A test found through
//!    it is found only with its bases read, and its text is made of the spans found with
//!    them.
//!    What its constructors take is read for a unittest test case: pytest makes an
//!    instance of it with the name of a method. Where the `__init__` or the `__new__` the
//!    lookup finds takes no argument by its place, or needs another, no class is
//!    collected, and every name through it is absent; where that may be, or one is
//!    decorated or bound otherwise than by `def`, it is not entered. For a class of the
//!    plain collector only whether it has one counts, its own or a base's: where the
//!    lookup certainly finds one it is no test class, where it may, or a base is outside
//!    the project beside one, it is not entered.
//! 3. **What they add by name is taken.** A test class that is a unittest test case (a
//!    trusted base of its own, or bases that reach one) whose bases add `test*`
//!    functions by name, and nothing else that may add a test, takes them, as unittest's
//!    loader reads the names a class inherits: a name through it that is no function of
//!    its own is there, and one that is none of them is absent, where its own level may
//!    make no function and binds the name no other way (else cannot be told). A listing lists them. A class whose name alone makes
//!    it a test class, on bases that reach no test case, is collected by pytest's plain
//!    collector, which is not read: its header stays a statement that may make a test.
//!
//! | the class | without its bases | they reach a test case and add nothing | they reach a test case and add `test*` functions by name, nothing else | they reach none and add nothing | otherwise |
//! |---|---|---|---|---|---|
//! | `__test__ = False` in its body | no test class; not entered, its header may make a test, where a file loaded beside the file of tests may set it | not read | not read | not read | not read |
//! | a trusted base | a test class, its header may make a test | a test class | a test class that takes them | a test class | a test class that takes them where they add them by name and nothing else (a plain mixin); else a test class, its header may make a test |
//! | a name that starts with `Test`, no `__init__` or `__new__`, no trusted base | a test class, its header may make a test | a test class | a test class that takes them | a test class | a test class, its header may make a test |
//! | (row C) a name that starts with `Test`, an `__init__` or `__new__`, no trusted base, a base that is neither trusted nor `object` | no test class | a test class for its own functions only (a name [`RUN_TEST`] through it cannot be told where it runs it) | a test class for its own functions and those it takes | no test class | a test class for its own functions only, its header may make a test, where they reach a test case and may add; no test class where they reach none; not entered, its header may make a test, where a base is imported from a module that is no file of the project |
//! | a name that starts with `Test`, an `__init__` or `__new__`, no base but `object` | no test class | not read | not read | not read | not read |
//! | another name, `test*` methods | may be one, its header may make a test | a test class | a test class that takes them | may be one, its header may make a test | a test class, its header may make a test, where they reach a test case and may add; else may be one, its header may make a test |
//! | (row X) another name, no `test*` method, no trusted base, a base that is neither trusted nor `object` | no test class | a test class for its own functions only (a name [`RUN_TEST`] through it cannot be told where it runs it) | a test class for its own functions and those it takes | no test class | a test class for its own functions only, its header may make a test, where they reach a test case and may add; no test class where they reach none, or where a base is imported from a module that is no file of the project (a `test*` name, or [`RUN_TEST`], through it then cannot be told); not entered, its header may make a test, where a base is not read to its end and that base is of the project or another base reached a test case; no test class where every such base is a name the reading does not follow and none reached a test case |
//! | another name, no base but `object` | no test class | not read | not read | not read | not read |
//! | another name, `__test__` certainly `True` through its body or its bases, no test case reached | as a name that starts with `Test`: its row with a constructor where the lookup finds one | — | — | as that row | as that row |
//! | an import on the module level, or in the body of a class entered for its classes, the one its level holds under its name, by `from m import C` (`as L` or not), read as `class L(m.C): pass` | for a name that starts with `Test`, a statement that may make a test; for another, nothing | none | a class with no level of its own that takes them under the name | none | as the class of its name: a name that starts with `Test` as the row of such a class with no constructor, another as row X (one of a module that is no file of the project among them: a `test*` name, or [`RUN_TEST`], through it cannot be told) |
//!
//! Where the table says a test class, a class with a trusted base, and a class of any
//! row whose bases reach a test case, is a unittest test case: no class nested in it is
//! entered (item 2). A class whose name starts with `Test`, or that `__test__` certainly
//! `True` makes a test class, enters the classes nested in it only where its bases do not
//! reach a test case, and one that may be a test class while it may be.
//!
//! For row X, what bases not read to their end leave is told of them all, whatever
//! their order: a base not read to its end is *of the project* when it is a module that
//! is not read as Python, more than one file, above the root, a star import that may
//! bind the name, a cycle, past [`MAX_BASE_HOPS`], past the bound of the walk or not
//! settled; it is a *name not followed* when it is bound by nothing (a builtin such as
//! `Exception`), bound to what is no class, to a value not read or to one of several
//! things, shadowed, or no name (a call, a subscript). Row X is not entered where one such
//! base is of the project, is made by a call of a thing of the project (`make_cases()`), or
//! another base reached a test case, or where its `__test__` may be true, by its own body or
//! through a base, and is no test class otherwise. Where it is none, but one of its bases
//! reached a class of a module that is no file of the project, beside a name not followed
//! (`class Orders(OrderContract, Generic[T])`) or as one of several things a base may be (an
//! import under `try`, and another binding under `except ImportError`), a `test*` name, or
//! [`RUN_TEST`], through it cannot be told, as where that class is its one base. A class
//! made by a call of a thing outside the project (`namedtuple(…)`) and a builtin are no such
//! class. The other rows are not entered where any base is not read to its end, as before.
//!
//! A `False` of `__test__` that certainly decides, in any row, and a class of row X that is
//! no test class with a literal `False` on its way, are read once more against the files
//! loaded beside the file of tests (below).
//!
//! The last row reads an import that is a statement of its level itself (the module
//! level, or the body of a class entered for its classes), outside every compound block,
//! and that its level holds under the name when its code ends; one that may be held beside
//! another binding, or one in a block of its level, is never entered, and one overwritten
//! is nothing ("What may make a test"). It reads the import as `class
//! L(m.C): pass`, the class pytest collects under the name it binds: by what `m.C`
//! came to as one base alone (matched by its
//! module and its name, however a class of the file writes it), told in the same place
//! as the header of any class, with nothing of its own. An import from `__future__`,
//! and one of a trusted base of `unittest`, is not read so. A name that starts with
//! `Test` is the row of such a class with no constructor: without its base read, the
//! import is a statement that may make a test; read, it goes where the class keeps no
//! header and runs no [`RUN_TEST`]. Another name is row X: no test class without its
//! base read, and a test case for the `test*` functions it takes where `m.C` reaches a
//! test case of the project; it is not entered, and the import is a statement that may
//! make a test, where a base on the way of the project is not read to its end or one
//! reached a test case beside a name not followed; and it is nothing where `m.C` is
//! plain, of a module that is no file of the project, or a name not followed, one bound to
//! what a call made among them (`client = make_client()`): else every file of tests that
//! imports an object of the project would be a part. Only a `test*` name, or [`RUN_TEST`],
//! sought through one of a module that is no file of the project cannot be told, and the
//! file stays listed whole. A test
//! function the class takes is there, under the name the import binds
//! (`tests/test_orders.py::OrderCases::test_total`, or
//! `tests/test_orders.py::TestOrders::OrderCases::test_total` for one in the body of
//! `TestOrders`), its text the `def` Python's order of `m.C` finds first, `m.C` itself
//! first ("What is compared"). The class has no level: a class nested in `m.C` is never
//! sought through it, and [`RUN_TEST`] through it, where it runs it, cannot be told.
//! Its verdict is made in the third stage of the walk of the classes for an
//! import of the module level, and in the fourth for one in the body of a class, within
//! the same bounds: it is read only after the stages before it need no file, and spends
//! what they left of the bounds. A walk given up before its fourth stage settles leaves
//! a name through such an import cannot tell, never absent.
//!
//! What the lookup of `__test__` may find is carried as a set of outcomes (a literal
//! `False`, a literal `True`, a value not read, no binding), by three rules:
//!
//! - **past a class**, in the order of its bases: a base of the project not read to its
//!   end leaves it untold; else a first base that certainly binds it, with nothing that
//!   may change it, decides (it follows the class in every order Python can make); else
//!   the union of what each base may give, with no binding only when each may give
//!   none;
//! - **its own over that**: a binding of the body itself, outside every compound block,
//!   decides, and one only in a compound block (or beside `del __test__`) adds what is
//!   past it; `del __test__` with nothing bound before it raises `NameError`, the class
//!   is never made, and that reads as a `False` of its own. A value that is no literal,
//!   or a binding of another form (a tuple target,
//!   `+=`, `def`, `for`, an import, a walrus), a hook on the way of its bases, or
//!   anything that may set the class adds a value not read, and keeps a `False` past it
//!   possible, since it may copy it. A class may be set by a decorator that is not
//!   `pytest.mark.<name>` (with `(…)` or not: pytest's mark stores only `pytestmark`),
//!   a `metaclass=`, a statement of its body that may make a test, and, anywhere on a
//!   level of its file or of a module that hands it on, a statement that may make a
//!   test other than an import or a call whose chain is not harmless. A hook (`__init_subclass__` bound in any form,
//!   which does not run for the class itself, or a `metaclass=`), and anything that may
//!   set a class, reach every class built on it;
//! - **the answer**: a literal `False` alone takes the class out, unless a file loaded
//!   beside the file of tests may set it (below); one beside any other outcome cannot be
//!   told; with none, the class is read as item 1 says.
//!
//! The constructors, [`RUN_TEST`] and the `test*` names of a class are found by the first
//! two rules too: past a class, the first base that certainly binds the name decides, else
//! each base may; and a certain binding of its own decides over that.
//!
//! A trusted base and `object` bind no `__test__` and install no hook that sets it. A
//! base imported from a module that is no file of the project binds nothing read but
//! may carry a hook, so a literal `False` beside it cannot be told; with none on the
//! way, it changes nothing here. Any other base that cannot be told (below) is a base of
//! the project not read to its end.
//!
//! So `__test__ = True` in the body of a class built on a base switched off makes it a
//! test class here only where nothing may change it: the class itself has no decorator
//! but marks and no `metaclass=`, no statement of its file may make a test (an import
//! aside) or calls a chain that is not harmless, and every base on its way but a
//! trusted one and `object` is a class of the project read to its end, with no hook and
//! nothing that may set it. Otherwise it cannot be told.
//!
//! A base is followed through the classes of the same file and the modules of the
//! project it is imported from, by the module level of each file it reaches:
//!
//! - a base is what the module level may hold under its name where the header of the
//!   outermost class around runs: the last binding of the level itself before it, and every
//!   binding in a block after that one; an import binds what the other module holds when its
//!   code ends. An alias (`Base = OrderCases`) is followed to the name it is bound to, as
//!   held where it is bound. What is certainly no class (a literal, `del`, a `def`) is
//!   dropped, as the header ran: `C = None` under `except ImportError:` leaves the import.
//!   Where more than one thing is left, the base is one of several, not read to its end; the
//!   same class reached twice is one. Where no binding comes before the header, the one
//!   binding of the name in the file is followed;
//! - a name is followed through a `class` or an import:
//!   `from a.b import C [as D]`, `import a.b` and then `a.b.C`, `import a.b as m` and
//!   then `m.C`, `from a import b` and then `b.C` (the name `b` of the package `a`, or
//!   its module `a.b`), a relative import, and a name an `__init__.py` imports from
//!   another module and so hands on;
//! - an absolute module `a.b` is the file `a/b.py` or `a/b/__init__.py` under the
//!   basedir of the test file (the first directory upward from its own that holds no
//!   `__init__.py`) or under the root of the project; a relative one is found from the
//!   directory of the file that imports it;
//! - a base reaches a test case when one of its bases is trusted by the rule above, in
//!   its own file, and its verdict is a test case when one of the bases followed
//!   reaches one; the classes read on the way add the test functions of their bodies by
//!   name, and may add a test not told by name when one of them has a class in its body
//!   (pytest collects a test class nested in a plain base; one nested in a base that is
//!   a test case it does not, which is not read here: Known limits), a function named
//!   like a test that
//!   is none (a fixture), a statement that may make a test, a decorator, a `metaclass=`
//!   or a `__test__` that is no literal; what a class read holds of `__test__` is told by
//!   the rules above;
//! - a class read on the way that binds [`RUN_TEST`] adds no test by it: its verdict
//!   says so apart, since unittest runs it only in a test case in which it finds no
//!   `test*` name. The same reading, in the one place that tells whether the header of
//!   a class goes, tells whether a test class runs it (the table of "Finding the
//!   test"): a class with a `test*` function of its own or taken from its bases, or whose
//!   bases may add a test, does not, and one whose bases reach no test case does only by
//!   a trusted base of its own. A class that runs it and has a base that is not trusted keeps its header a
//!   maker until its bases are read, so reading them still makes no file a part.
//!
//! A base cannot be told, and the header of its class may make a test, with why (and,
//! but for a module that is no file of the project, the class is not entered: rule 1),
//! when
//! it is no name (a call, a subscript); when its name may be bound to more than one
//! thing, or to nothing read as a class, or by nothing (beside `from … import *` or
//! not); when the body of the class just around a nested class binds it; when its
//! module is no file of the project, is more than one, is above the root, or cannot be
//! read as Python; when it goes more than [`MAX_BASE_HOPS`] steps deep or comes back to
//! itself; and when the walk of the test file would ask for more than
//! [`MAX_BASE_FETCHES`] files or use more than [`MAX_BASE_BYTES`] bytes of them. The
//! bounds are of each test file alone, so what a class comes to never depends on the
//! other files read beside it; a listing counts the bytes of the modules among its
//! bytes in all, so it may stop before a file whose bases would pass them.
//!
//! ## The files loaded beside a file of tests
//!
//! A class or an import is *switched off* when its `__test__` certainly comes to a literal
//! `False`, by its own body or its bases, or when it is of row X, is no test class, and has a
//! literal `False` on its way. A file pytest loads with the file of tests may set `__test__`
//! again. So these files are read, in this order, where a level that is entered holds one
//! switched off:
//!
//! 1. each `conftest.py` from the directory of the file of tests up to the root, the nearest
//!    first;
//! 2. the modules of the project that `pytest_plugins` of the root `conftest.py` names in
//!    literals;
//! 3. the modules of the test side ("What runs with a test") that the file of tests and the
//!    files of 1 and 2 import, and those these import in turn, by an `import` statement
//!    anywhere in the file. Where two files may be a module, both are read. An absolute
//!    module is looked for under the basedir of the file of tests, the basedir of each
//!    `conftest.py` of 1, which pytest puts on the path too, and the root. A name taken by
//!    `from a import b` is looked for as the module `a.b` too, but not where an absolute `a`
//!    is found nowhere it was looked for (a library), unless `a` starts with the name of a
//!    directory the file of tests is in (`from tests import helper`, `tests` with no
//!    `__init__.py`).
//!
//! They are asked for under a count of paths of their own, [`MAX_BESIDE_FETCHES`], which the
//! stages before do not spend, and share [`MAX_BASE_BYTES`] with them.
//!
//! Where one of them may set it, the class is not entered: a name through it, found or not,
//! cannot be told, and a listing makes the file of tests a part. Where every one is read and
//! none may, the class is read as without them. Where one cannot be read as Python,
//! `pytest_plugins` names a module by no literal, an import goes above the root, or the
//! walk is past its bounds or given up, it cannot be told either. The files of one step are
//! all read before the next, and the steps stop at the first with a file that may set it.
//!
//! A file may set it by a statement on any level, the bodies of functions among them, told
//! by its tokens alone. It counts for every class switched off, as which class it sets is
//! not told:
//!
//! | the statement | may set it |
//! |---|---|
//! | a store into an attribute `__test__` (`X.__test__ = True`, with an annotation, among several targets, `+=`, a target of a `for` or a `with` statement) | yes, but for one target alone given the literal `False`; a target of the `for` of a comprehension is not counted |
//! | a store into an attribute `__init_subclass__` | yes |
//! | `del X.__test__`, `del X.__init_subclass__` | yes: what a base binds is seen again |
//! | a string, an f-string among them, that is `__test__` or `__init_subclass__`, or ends in one after a `.` (`"test_orders.TestOrders.__test__"`) | yes, but for the next two rows |
//! | such a string as an argument of `getattr(…)` or `hasattr(…)` called by that name alone | no; under a chain (`obj.getattr("__test__")`), yes |
//! | such a string that names `__test__`, as an argument of a call whose last name is `setattr`, with the literal `False` as the value (the argument after the string, where the string is the first or the second, or `value=`) | no; where the value cannot be told (`*args`, no value), yes |
//! | a `def` of `pytest_pycollect_makeitem` on any level, or a binding of it on the module level, an import among them | yes |
//! | `__test__ = …` or `def __init_subclass__` in the body of a class, or on the module level | no: it is of that class or module |
//! | a read of `X.__test__`, a comment, a string that only holds the word among others | no |
//!
//! The statements of the file of tests itself are not counted here, nor is its `__test__ =
//! False` on the module level read again: its own statements are read by the rules above.
//!
//! # Listing the names of a selection
//!
//! A selection of this space is one of the space `file` (patterns over paths); the
//! `.py` files it takes are listed through the one listing of the spaces of tests
//! (`test_listing`), which reads each file within the bounds of a listing and makes
//! the parts and the reasons; this adapter says only what a text holds and its own
//! words for a file it cannot read.
//!
//! | case | the listing |
//! |---|---|
//! | every file taken lexes, and nothing may make a test | all the names |
//! | a file does not lex, is not UTF-8, is too large, nests too deep, cannot be read, or is gone since it was listed | the file is a part that is unread, with why |
//! | a file where something may make a test | the file is a part, with the names found in it and why, of the kind [`Unseen::Names`] |
//! | a test with a parameter | no effect: one name for each function |
//! | past the bounds of one listing (files, bytes in all, names) | some of the names, with why |
//! | a selection that is no pattern, or a state that cannot list | no listing |
//!
//! # What is compared
//!
//! The text of a test is its own text, then what runs with it from the test side of
//! the project (below), at interpretation 2. Version 1, kept only for `judge
//! reinterpret`, differs in two places: it entered every class of a name on a level, so
//! that a test found in more than one of them had their texts joined, and it read no
//! fixture the body of a class imports.
//!
//! Its own text runs from the first decorator, or the `def`, to the end of its suite.
//! Each logical line is on a line of its own, its tokens joined by one space after as
//! many tabs as its block is deep below the `def`. Comments, blank lines and the breaks
//! of continued lines are gone, and literals are kept exactly as written. The docstring
//! (the first statement of the body, when it is one string literal or plain string
//! literals one after another) is left out. Twins come in the order of the file, one
//! empty line between.
//!
//! A test a class takes from its bases ("The bases of a class") has as its own text the
//! `def` of the first class of Python's order of that class (C3, the order of "What runs
//! with a test") whose level defines the name, its twins there joined, printed by the
//! same rule from the file it is in, and framed under the test's own file as every own
//! text is. Where that order cannot be made, the file of a class on it cannot be read,
//! or the first class that binds the name binds it otherwise than by a test function,
//! the test cannot be told. The class that defines it is among the classes its class is
//! built on, so its file is held, and what the `def` imports is read there. A test the
//! class an import binds takes is read the same way from the order of the class
//! imported, that class first, and the file of the class imported is held. For an
//! import of the module level, no class of its own file is on its way; for one in the
//! body of a class, the classes around the import are its way, as the classes around a
//! test found are: their headers, attributes and `setup_method` are in the context of
//! its file, and their fixtures in its scopes.
//!
//! ## What runs with a test
//!
//! Beyond its own text, a test holds, by units (a test, a class, a fixture's `def`, a
//! file), what runs with it from the test side of the project:
//!
//! - **The context of its own file**: every token of the file but the units of other
//!   tests and of the fixtures it does not ask for, each whole. The units of other tests
//!   are each other test's `def` (its decorators with it), and each test class off its
//!   way, whole; its way is the classes around it (around each twin), and in a class on
//!   its way the other tests and the test classes off its way are cut the same way. A
//!   class that is no test class is kept whole. So it holds the imports, helpers,
//!   statements and hooks of the module, and the header, the attributes, `setUp`,
//!   `setup_method` and the other methods of each class on its way; the docstrings of
//!   what it holds are kept.
//! - **The classes its class is built on**: the bases of each class on its way, read as
//!   the bases of a class are (below), each to a class of the project, in Python's
//!   order (C3). Each is held as a class on the way is (its header and its body, less
//!   the units of other tests and of fixtures not asked for); a trusted base of
//!   `unittest` and a class of a module that is no file of the project are outside it,
//!   and not held.
//! - **The fixtures it asks for**, found as pytest finds them. A fixture is a `def`
//!   decorated `@pytest.fixture` or `@fixture` (with `(…)` or not), asked for by the
//!   literal of its `name=`, or else by the name that binds it. A name is looked for,
//!   nearest first, in each class on its way (inner first) with the classes it is built
//!   on in their order; in its module; in each `conftest.py` from its directory up to
//!   the root; and in the modules of the project that `pytest_plugins` of the root
//!   `conftest.py` names in literals. In a class, a name is a fixture's `def` of its body,
//!   or a name its body imports by name from a module of the project; in a module, a
//!   fixture's `def` of its module level, a name its module level imports so (each followed
//!   through that module), or a fixture of a module it imports `*` from
//!   (`__all__` is not read). The first scope that has the name gives its fixtures; one
//!   that asks for its own name overrides, and the next scope's is held too. The names
//!   asked for are the parameters of the test (not `self` or `cls`) and of each fixture
//!   held, the literals of `usefixtures` on the test, on each class on its way and the
//!   classes they are built on, and in the `pytestmark` of those and of its module, and
//!   the literals of `getfixturevalue` in the test and in each fixture held. A fixture
//!   that is `autouse` in any of those scopes (or whose `autouse=` is no literal), and
//!   one whose `name=` is no literal, is held too. A `usefixtures` or `getfixturevalue`
//!   that names a fixture by no literal holds every fixture of the scopes. A name found
//!   nowhere (`tmp_path`, `request`, a fixture of a package) holds nothing.
//! - **The files of those**: a fixture held, a class held, a `conftest.py` above the
//!   test and a module of `pytest_plugins`, each in a file of the test side, holds that
//!   file's context (every token but the units of tests and of fixtures not asked for);
//!   in a file not of the test side, only the units held of it.
//! - **What the text held imports**: each `import a.b`, `from a.b import c` (and, unless
//!   `a.b` is found as a module of the test side that is no package, each name it takes
//!   as a module `a.b.c`), relative import,
//!   and `import_module` or `__import__` of a literal, in the text held, whose module is
//!   a file of the test side, held by its context, and what that imports in turn. A
//!   module is looked for as the bases of a class are (below); one no path of which of
//!   the test side is there is not read. A file of the code a test tries, and a module
//!   that is no file of the project, is not held.
//!
//! A file is of the test side when its name is `conftest.py`; when its name without its
//! last extension, cut into words at `.`, `-`, `_` and where a small letter is followed
//! by a capital, has the word `test`, `tests`, `testing` or `spec`, in any case
//! (`test_cart.py`, `cart_test.py`, `testing_utils.py`; not `contest.py` or
//! `latest.py`); when a directory on its path is `test`, `tests`, `testing`, `spec`,
//! `__tests__`, `__mocks__` or `fixtures`; or when it is the test's own file. No setting
//! of pytest is read.
//!
//! When it holds nothing that prints beyond its own text, the text of a test is its
//! own text alone. Else it is a run of frames, each cut by the lengths it carries, so
//! that no text and no path can make two runs read alike:
//!
//! ```text
//!   #@ <bytes of the path> <bytes of the text> <path>\n<text>    the tokens held of a file
//! ```
//!
//! Its own text comes first (its own file), then the context of its own file, then each
//! other file in the order of the bytes of its path. A file of which no token that
//! prints is held has no frame. The tokens held of one file are printed line by line:
//! each logical line of the file that holds a token, after as many tabs as it is deep
//! in the whole file, its tokens held joined by one space, so that two parts held apart
//! are two lines, never run together. The text depends on what is held alone, never on
//! the order the walk reached it in.
//!
//! So an edit of white space, comments or the docstring of the test, of another test,
//! or of a fixture it does not ask for makes nothing stale; any other edit of the test
//! does, and so does an edit of a helper, an import or a statement of its module, of a
//! class on its way or a class it is built on, of a fixture it holds or of the file of
//! the test side that fixture is in, of a `conftest.py` above it, or of a module of the
//! test side it imports. The text is what [`ArtifactReading::of_bytes`] hashes, so
//! every comparison works over it: `bytes` (the preset `py-test`) is every token;
//! `lines` tells the same under another hash; `presence` is only that the test is
//! there. There is no address: the text is made, not stored, so nothing is read back.
//! Each file is read up to [`MAX_FILE_BYTES`] and lexed to [`MAX_DEPTH`]. The walk of
//! what one test holds asks for at most 128 paths, a path that holds no file counted,
//! and uses at most 16 MiB of the files there; a file another test's walk read before is counted again, so what one test
//! holds does not depend on what else is asked.
//!
//! # What it costs
//!
//! What a test holds is not measured yet:
//!
//! - The file of tests is lexed and indexed once to find the tests asked, and once more
//!   for the walks of the tests found.
//! - A file a test holds is lexed and indexed again by the walk of each test that holds
//!   it, and lexed once more when its frame is printed: a `conftest.py` held by a
//!   hundred tests is lexed two hundred times in one ask.
//! - The walk of one test passes over what it holds again each time it reads more
//!   files, so its cost grows with the files it reaches times the rounds it reads them
//!   in, within its bound.
//! - Each module an import names is looked for at each path of the test side it may be
//!   (a file of tests in a directory with no `__init__.py` makes two for each absolute
//!   import, and two more for each name a `from … import` takes of a module that is not
//!   found there), and each counts against the bound of the walk.
//! - The reader of one ask keeps the bytes of each file a walk fetched until the ask
//!   ends, so that each is read once for the ask.
//! - The bases of the classes of a file of tests are read for an ask when a name asked
//!   is not found, or a name found goes through a class whose bases are read or is
//!   decorated by a name that is followed; then for every such class of the file, within the bounds of one walk, so that an ask whose
//!   names are found reads them as a listing of the file does. An ask whose names are
//!   all found, none through such a class, reads no base. The classes of row X are read
//!   in a second stage of that walk, after the others need no file: they may take a
//!   round more, and spend what the others left of its bounds. The names the imports of
//!   the module level bind are read in a third stage, after both, and so is every
//!   listing of a file with such an import: each module one names is looked for at each
//!   path it may be, whether or not it is a file of the project. The names the imports
//!   of the bodies of classes bind (of every class the walk of the classes goes into,
//!   whatever its bases come to) are read in a fourth stage, after the module level's
//!   need no file: they may take rounds more, and spend what the stages before them
//!   left of its bounds. Each absolute module a `from … import` names costs up to four
//!   of the [`MAX_BASE_FETCHES`] files of the walk of the file, a path with no file
//!   counted, so a file of tests with some thirty or more distinct modules it imports
//!   names from can pass the bound and become a part, though it imports no test case;
//!   and a package whose `__init__.py` hands names on by a star import makes a part of
//!   every file of tests that imports a name from it.
//! - The classes, the imports and the decorators the answers open are read in a fifth and a
//!   sixth stage, from what is left of the same bounds. A decorator of a library costs the
//!   paths its module may be, to tell that it is no file of the project (one of `pytest` or
//!   `unittest` costs none); past the bound, a test under it cannot be told.
//! - The files loaded beside a file of tests are read in a seventh stage, once the others
//!   need no file, and only for a file with a class or an import switched off: any other file
//!   asks for none of them. They have a count of their own, [`MAX_BESIDE_FETCHES`] paths, and
//!   what is left of the bytes of the walk. Each module imported is looked for at its paths of
//!   the test side alone, a path with no file counted and one a stage before asked for not:
//!   an absolute module costs two paths for each basedir of the test side, so some sixty
//!   modules the stages before did not look for pass the count in a directory `tests`, and
//!   some thirty where a `conftest.py` above gives a second basedir. The bytes they read count
//!   against the bytes in all of a listing.
//! - The bytes the fourth stage reads count, as every byte a walk reads does, against
//!   the bytes in all of a listing: a listing whose bytes would fit without them may
//!   stop at a file with imports in the bodies of its classes, that file and every file
//!   after it left unlisted, with why (Known limits).
//! - A listing looks up each test a class takes from its bases once more, in the index
//!   it has, so that it lists it exactly where the lookup of an ask finds it taken
//!   (whether its text can be told is not read there: Known limits).
//!
//! # The answers
//!
//! | answer | when |
//! |---|---|
//! | there | the test is found, or a class on its way, or the class an import of the module level or of the body of a class entered for its classes binds, takes it from its bases, with its text |
//! | absent | no file is there; or it is indexed, and has no class or test of the segments on the way, and nothing on the way may make one; or a class on the way is one no collector of pytest takes: its `__test__` certainly comes to `False` and no file loaded beside the file of tests may set it, or its constructor leaves it out; or the `def` is made no callable by its decorators |
//! | cannot tell | a symbolic link on the path leaves the root or is broken; the file cannot be read, is too large, is not UTF-8, does not lex, or nests too deep; the test is not found, and something on the way may make it (a [`RUN_TEST`] that unittest runs in its class among them); the name starts with `test`, or is [`RUN_TEST`], and is sought through a class of a library, which is not read ("What may make a test"); a class on the way is switched off, and a file loaded beside the file of tests may set its `__test__`, or that is not told ("The files loaded beside a file of tests"); the test is found in a class whose bases leave untold whether pytest collects it ("The bases of a class"), or under a decorator that may make it no test ("The decorators of a test"); or the test is found, and a file it holds cannot be read (as its own file cannot), a module it holds is more than one file of the project, is above the root or cannot be read, a base of a class it holds cannot be told or its classes have no order, an `import_module`, `__import__` or `pytest_plugins` of what it holds names a module by no literal, or what it holds is past the bound of its walk; or a class takes it from its bases, and its `def` cannot be told ("What is compared") |
//! | not a name | the text is not of the grammar above |
//!
//! # Where it reads
//!
//! The files under the root of the project, by the rules of the space `file` (through
//! a symbolic link only while it stays inside the root): the file of tests; the
//! modules of the project the bases of its classes are imported from, and those the
//! imports of its module level and of the bodies of its classes name (with the paths
//! each may be); where a class or an import is switched off, the files loaded beside the
//! file of tests; and, for a test
//! found, the files it holds and those it looks in for them (the `conftest.py` files
//! above it, the modules its fixtures and the classes it is built on are found in, and
//! the paths a module imported may be), each read once for an ask or a listing. It
//! declares no build directory, and runs no program.
//!
//! # What it stands on
//!
//! The file of tests a name names, and the files a test found holds, read by the rules
//! of the space `file`: sources, read as they are. The modules its bases are read from
//! are sources too, read the same way. It reads nothing derived from them, so there is
//! nothing to hold against them.
//!
//! # Where a name lives
//!
//! A test lives, whole ([`Placement::Only`]), in the files its own file (the file its
//! name writes before `::`) and each file whose tokens it holds are read from, each as
//! the space `file` places that path: the path as written when no link is on it, there
//! or not (a test that is not there lives where its own file would be); with links
//! inside the root on its way, each link entry and the name they lead to. A link that
//! leaves the root or is broken, a kind of file that cannot be told, and a text that is
//! not of the grammar place it nowhere ([`Placement::Unplaced`]), with the reason
//! `resolve` gives; so does any of the files it holds that the space `file` places
//! nowhere.
//!
//! A module the bases of its class, or the name an import binds, are read from to find
//! the test, and that it does not hold, is no place of it: what it may change is
//! whether a test not found is absent or cannot be told, and whether a test found is
//! there, absent (its class's `__test__`
//! comes to `False` through it) or cannot be told; never the text of a test there, and
//! a test that cannot be told is no answer an approval stands on.
//!
//! # Known limits
//!
//! - An edit of a helper, an import or a statement of a file of tests, outside its
//!   tests and fixtures, makes every test of the file that holds it stale, as
//!   `rust-test` does; so does an edit of a statement or a hook of a `conftest.py` for
//!   every test below it.
//! - What another test, its decorators (a `parametrize` list made by a call), or a test
//!   class off the way runs when the file is collected is not held: a test that leans
//!   on what they change in the state of the module does not see an edit of them.
//! - The test side is a rule of names: a helper of the tests under no such name is not
//!   held, and code tried that is under one is held.
//! - No setting of pytest is read: the plugins `-p` or a configuration loads, the
//!   `pythonpath`, `rootdir` or `confcutdir` that move where modules and `conftest.py`
//!   files are found. A fixture of a package (a plugin installed) is not held.
//! - `pytest_plugins` is read in the root `conftest.py` alone.
//! - A module `p.m` taken by `from p import m` is looked for at its paths of the test side
//!   alone, as any module is: it is not looked for when `p` is found as a module of the
//!   test side that is no package (it cannot hold a module).
//! - A fixture imported by its name from a module not of the test side is held when a
//!   test asks for it by name, and not as `autouse`, nor among the fixtures a name that
//!   is no literal asks for. One imported under another name than its own is asked for
//!   by the name the import binds; one with a `name=` that is imported by its name from
//!   a module not of the test side is found by that name only through `*`.
//! - `from m import *` holds every fixture of `m`: `__all__` is not read, so more may
//!   be held than pytest sees.
//! - A fixture's parameters are read as names: one with a default value is asked for as
//!   any other, so a fixture of that name is held too.
//! - A name a module is loaded by that is no literal (`importlib.import_module(name)`)
//!   makes what the test holds cannot be told; `getattr(module, name)` and other
//!   dynamic names are not followed.
//! - A file a test holds that cannot be read makes the test cannot be told, as its own
//!   file would; so does a base of a class it holds that cannot be told (one bound to
//!   nothing, a built-in among them).
//! - A `lines` comparison reads the frames as lines too. The text of a `#@` frame ends
//!   in the line end of its last line, so each header is a line of its own. An `ignore`
//!   of `#` drops each header: a line moved from one file a test holds to another, or
//!   between its own text and the context of its file, changes no hash.
//! - Docstrings are left out of the test's own text: an edit of its own makes nothing
//!   stale. The docstrings of what it holds are kept.
//! - Parameter ids are not names; a parametrized test is named by its function.
//! - The configuration of pytest is not read (above): a project that collects other
//!   files, prefixes or classes has tests this space reads as it reads any other.
//! - The tests a plain class (no test case) takes from plain bases, which pytest's plain
//!   collector collects, are not named: a name through it that is not found cannot be told,
//!   and a listing makes its file a part.
//! - A plain class whose name starts with `Test` and whose body binds `__init__` or
//!   `__new__` otherwise than by `def` (`__init__ = make_init`) is read as one with no
//!   constructor, and its tests are there, though pytest skips it (#486). A class built on
//!   it takes that constructor as any other.
//! - A `test*` function only in a block of the body of a unittest test case (`if FLAG:`)
//!   counts as one it has: [`RUN_TEST`] through the class is absent, though unittest runs it
//!   where the block does not run (#486).
//! - The body of a constructor is not read: one that takes the name of a method and raises
//!   is read as one that does not. One a class binds and then deletes (`del __init__`)
//!   counts as bound: a plain class built on it is read as one with a constructor, and its
//!   tests are absent, though pytest collects them.
//! - A class of another name with `test*` methods of its own, whose bases are all read and
//!   reach no test case, stays one that may be a test class: its methods are there, though
//!   pytest collects nothing of it (#483).
//! - A name bound to what a call made is read as no class where a level collects it (`client
//!   = make_client()`, imported or not), though it may be a test case.
//! - A name bound by an assignment is not collected under that name: with `Alias =
//!   OrderCases` in a file of tests, `Alias::test_total` is absent, though pytest collects
//!   it (#485).
//! - A class built on a name the body of the class just around it binds is not followed
//!   (#485).
//! - A base bound only after the header of its class is followed, though Python raises
//!   `NameError`; and a name an import of `unittest` binds stays trusted whatever binds it
//!   later (#486).
//! - A `test*` function switched off by a statement of its level (`test_x.__test__ =
//!   False`, #484), or by code that runs elsewhere, is there.
//! - What a decorator of a library does to a function is not read: one that makes it no
//!   test leaves it there.
//! - A test that only a class of a library defines (a base, or a class imported, of a
//!   module that is no file of the project), taken by a class or an import of another name
//!   than `Test*`, is in no listing, and the file is listed whole though pytest runs it: a
//!   listing does not see such a test, nor says that it may be missing. Making the file a
//!   part would make a part of every file of tests that imports a class of a library. Asked
//!   by its name, such a test cannot be told: its text is outside the project, so it is
//!   never there. The source of a library is not read, as its version and its place are the
//!   environment's.
//! - A base of a library that binds a constructor or a `__test__` of its own is not read: a
//!   class built on it is read as if it bound neither.
//! - The classes of row X spend the bounds of the walk after the others: a file near
//!   them may leave a class of row X not entered (cannot tell, a part), never another
//!   class.
//! - A class of row X, like a class of row C, is kept whole in the context of the other
//!   tests of its file (and of what holds that file), as it is without its bases.
//! - A listing lists a test a class takes from its bases where the index finds it taken,
//!   as it lists a test of a class's own level where the index finds it: what it holds
//!   is not read there. Where its text cannot be told (the classes the class is built on
//!   have no order Python can make, such as a class built on `TestCase` of `unittest`
//!   and then on a test case of the project; a file of them cannot be read when held),
//!   an ask of it cannot be told, and the listing still lists it.
//! - A base whose body holds a class or a function named like a test that is none (a
//!   fixture) may add a test not told by name: a test a class takes from such bases, and
//!   any name not found through it, cannot be told (pytest's collector of a unittest
//!   case collects no nested class, which is not read here).
//! - The names the imports of the module level bind are read in the third stage of the
//!   walk, from what the classes left of its bounds: a file whose classes and imports
//!   together pass them has the imports past them not read to their end, so a name
//!   through such an import cannot be told and the file is a part; no class changes.
//!   Each absolute module a `from … import` names costs up to four fetches against that
//!   bound, so a file of tests with some thirty or more distinct such modules can become
//!   a part though it imports no test case ("What it costs").
//! - The names the imports of the bodies of classes bind are read in the fourth stage,
//!   from what the stages before it left of the bounds: where they pass them, a name
//!   through such an import cannot be told and the file is a part, though nothing else
//!   in it changes (no class, no import of the module level); one a walk given up did
//!   not settle cannot be told, never absent. They are gathered from the body of every
//!   class the walk of the classes goes into, before any base is read, so some are read
//!   for a class its bases then make a unittest test case, whose body is not read.
//! - The bytes those imports read count against the bytes in all of a listing: a
//!   listing whose bytes would fit without them stops at a file with imports in the
//!   bodies of its classes, and leaves that file and every file after it unlisted, with
//!   why, whether or not those files hold such imports.
//! - An import of the module level, or of the body of a class entered for its classes,
//!   under any name, from a module of the project that is not read to its end (one
//!   that may bind the name by a star import, one too large, not UTF-8 or that does
//!   not lex, one two files may be, one above the root, a cycle, too deep, past the
//!   bound), or of a name whose bases mix a test case with a name the
//!   reading does not follow, is not entered: a name through it cannot be told, and a
//!   listing makes its file a part, though pytest may collect nothing there. So a
//!   package whose `__init__.py` hands names on by a star import makes a part of every
//!   file of tests that imports a name from it.
//! - Where a level may hold any of several bindings of a name, none is entered, and which of
//!   them pytest gets, if any, depends on running the file: a name through it cannot be told
//!   where one would give a test, though under `if TYPE_CHECKING:` pytest binds nothing
//!   there, and though both branches of an `if` may define the same test.
//! - A binding in a `finally` or a `with` block, which runs, is read as one that may not; a
//!   walrus in a statement of the level itself, as one that runs, though it may not;
//!   bindings the scan does not record (a store through `globals()`, `setattr` on the
//!   module, a `global` in a function called at import) are not read, and a `from … import
//!   *` is not ordered against the other bindings of a name.
//! - A test class overwritten by a later binding of its name is still a test class for what
//!   other tests hold: it is left out of their texts, though pytest collects nothing of it.
//!   Else an edit of a class no test runs would make the other tests of its file stale. A
//!   class `__test__ = True` alone makes a test class is kept whole in them, as one of row C
//!   or X is.
//! - Whether pytest collects what a module imports (`collect_imported_tests`) is not
//!   read: an imported test case is read as collected under the name it is imported as.
//! - A class of row C ("The bases of a class") is entered only where every base of the
//!   project is read to its end and one reaches a test case: a base imported from a
//!   module that is no file of the project leaves it not entered, whatever the library
//!   class is. A test case of a library (`django.test.TestCase`) gives cannot tell, not
//!   there; and a helper of the tests whose name starts with `Test`, with an `__init__`,
//!   built on a library class that is no test case, turns its file from listed whole to
//!   a part, and a name through it from absent to cannot tell, though pytest collects
//!   nothing there. `__test__ = False` in the helper's body, or a name that does not
//!   start with `Test`, keeps it out with no base read. So does a switch through its
//!   bases that cannot be told, where they reach no test case.
//! - A class of row C is kept whole in the context of the other tests of its file (and
//!   of what holds that file), as it is without its bases: an edit of it makes them
//!   stale. A twin of a test found through it is not in the text of a test found
//!   elsewhere without the bases read.
//! - Reading the bases of the classes of row C spends the bounds of the walk of the test
//!   file: a file just within them may pass them, and a class of another row read
//!   before may then not be entered (there turns to cannot tell, no text changes); a
//!   listing near its bytes in all may list some of the names, with why.
//! - A base read as reaching no test case does: a decorator or a metaclass on the way
//!   that would make one a test case is not read, so a class of row C built on it stays
//!   absent.
//! - A class nested in a class whose name starts with `Test`, or in one that may be a
//!   test class, on a base imported from a module that is no file of the project, is
//!   entered, and its tests are there, though that base may be a test case of a library,
//!   whose collector in pytest collects no nested class. Whether the library's class is a
//!   test case is not read, and answering cannot tell would leave every test of a class
//!   nested in one on a library mixin with no approval.
//! - A class whose name starts with `test` in lower case, nested in a unittest test case, is
//!   never entered: pytest collects it as a method of the test case, and whether it runs is
//!   not told.
//! - `__test__` through the bases is read from the class's own file, the files of the
//!   classes it is built on, and the modules that hand one of them on (an `__init__.py`
//!   that imports it, whose statements count as statements of a file of the class); and
//!   what may set it again, from the files loaded beside the file of tests too. A
//!   class whose `__test__` is read to come to `False` is
//!   answered absent though pytest collects it when:
//!   - a plugin installed, one `-p` loads, or pytest's configuration sets it or collects the
//!     class: these are of the environment and the command line, not of the project;
//!   - another file of the project sets it: a file of tests of another directory, a module
//!     imported that is not of the test side, one named by `pytest_plugins` of a
//!     `conftest.py` other than the root's, of the file of tests itself or of a plugin, an
//!     `__init__.py` no import names. Following them would read
//!     the whole project for each file of tests, and the answer would turn on the order
//!     pytest runs them in;
//!   - the module that sets it is in a directory with no `__init__.py` that the file of tests
//!     is not in, and is taken from it by name (`from lib import helper`): `lib` reads as a
//!     library;
//!   - a file loaded beside it sets it without writing the name, in a module
//!     `import_module` loads, by another hook than `pytest_pycollect_makeitem`, or by
//!     another metaclass: the tokens do not tell it;
//!   - the module that sets it is imported only on the line of a compound statement
//!     (`try: import switches`): such an import is not followed;
//!   - a statement in a function of the file of tests itself sets it for a class with
//!     `__test__ = False` in its own body (one on the module level may make a test);
//!   - a decorator of a function or a class in a body, or a call
//!     through a harmless first name (`sys._getframe()`), reaches the class (a decorator
//!     may give back a descriptor whose `__set_name__` gets the class it is set on); or
//!     `pytest` is bound to something else (a mark is trusted by its spelling).
//! - A statement of a file loaded beside a file of tests that may set `__test__` counts for
//!   every class switched off there, though it names another: those cannot be told rather
//!   than absent, and the file is a part.
//! - A class of another name than `Test*` with no literal `False` on its way, which a
//!   `conftest.py` gives `__test__ = True`, is absent: it is not read as switched off. Else
//!   one such line would make a part of every file of tests below it with a helper class.
//! - A class of row X with a literal `False` on its way beside a value that may change it is
//!   absent where no file loaded beside the file of tests may set it, though the value may
//!   make it `True`.
//! - An import in the body of a base that binds a class of a library, or one switched off,
//!   counts for nothing in the class built on that base: a name through it is absent, though
//!   the library may define the test, or a file loaded beside the file of tests may set the
//!   `__test__`.
//! - The files loaded beside a file of tests are asked for up to [`MAX_BESIDE_FETCHES`]
//!   paths ("What it costs"): a file of tests with a class switched off that, with those
//!   files, imports many modules that may be of the test side (all of them, in a directory of
//!   tests) may pass them, and so may one whose other stages passed a bound on a path these
//!   need, or left too few bytes; the class then cannot be told and the file is a part.
//! - What may set a class is read file-wide: any statement on a level of the file that
//!   may make a test (an import aside), and any call whose chain is not harmless, makes
//!   every class of the file with a literal `False` on its way, and every class built on
//!   one, cannot be told rather than absent, though it touches none of them.
//! - A `__test__` that is no literal `True` or `False` (`0`, `None`, `""`, a name), or one a
//!   decorator, a hook or a base outside the project sets, changes nothing of a class its
//!   name or its bases make a test class when no literal `False` is on the way: it stays one
//!   though pytest may not collect it. A base outside the project beside a literal `False`
//!   makes the class cannot be told, even where the library binds nothing.
//! - `del __test__` in a class body with nothing bound before it raises `NameError`,
//!   so the class is never made: it is read as a `False` of the class's own only where
//!   its bases are read. A class with no base but a trusted one or `object` is read as
//!   without it, and its tests stay there though pytest collects none.
//! - Whether one class's lookup reaches a literal `False` before a `True` of another
//!   base, or before a base that binds nothing, is not told by C3 here: where the first
//!   base does not decide, such a class cannot be told.
//! - The [`RUN_TEST`] unittest runs in a test class is not told there, with its text: it
//!   cannot be told, and a listing makes its file a part.
//! - An import of a name that starts with `Test` stays a statement that may make a test
//!   where it binds a plain class of the project that adds `test*` functions by name
//!   (pytest's plain collector, which is not read, collects them), a class of a module
//!   that is no file of the project, or a name the reading does not follow, though
//!   pytest may collect nothing under the name; so it does when it is on another level
//!   than the module's, and for every other binding of such a name (`import a as
//!   TestA`, an assignment, a second binding otherwise than by `from … import`, `from …
//!   import *`).
//! - A module name maps to a file by the basedir of the test file and the root of the
//!   project only (and, among the files loaded beside it, by the basedir of each
//!   `conftest.py` above it); the configuration of pytest that moves any is not read.
//! - Tests a helper makes are not followed into the helper: a test not found where a
//!   helper is called on the way cannot be told.
//! - The file is lexed, not parsed: one that lexes but is no valid program is read as
//!   far as its statements can be told. A character CPython refuses in an identifier
//!   lexes here.
//! - The file is read whether or not pytest collects it.
//! - Moves are not suggested: the adapter names [`CannotSuggest`].
//! - No word of the macros a project vouches for is read: the adapter names
//!   [`VouchesNothing`].
//!
//! [`ArtifactReading::of_bytes`]: whyshelf_core::domain::shelf::artifact::ArtifactReading::of_bytes
//! [`NamePrefixes`]: whyshelf_core::app::shelf::NamePrefixes
//! [`CannotSuggest`]: whyshelf_core::app::shelf::CannotSuggest
//! [`VouchesNothing`]: whyshelf_core::app::shelf::VouchesNothing
//! [`Placement::Only`]: whyshelf_core::domain::shelf::placement::Placement::Only
//! [`Placement::Unplaced`]: whyshelf_core::domain::shelf::placement::Placement::Unplaced

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

use whyshelf_core::app::shelf::{
    Answers, CannotSuggest, NameList, NamePlaces, NamePrefixes, NoReadBack, Side, SpaceAdapter,
    SpaceEarlier, VouchesNothing,
};
use whyshelf_core::domain::error::ValueError;
use whyshelf_core::domain::location::RelPath;
use whyshelf_core::domain::nonempty::{NonBlank, NonEmptySet};
use whyshelf_core::domain::shelf::artifact::{
    ArtifactName, ArtifactReading, Comparison, InterpretationVersion, NameListing, NotASelection,
    PrefixMove, Selection, SpaceAsks, SpacePrefixes, SpaceReadings, SpaceRenamed, Unseen, Vouched,
};
use whyshelf_core::domain::shelf::placement::Placement;
use whyshelf_core::domain::shelf::schema::{BuiltinPresets, PresetName, PresetValues, Propagation};
use whyshelf_core::domain::shelf::store::Noticed;

use super::super::state::ProjectTree;
use super::super::state::StateError;
use super::super::state::files::FileStates;
use super::file::{self, FileSelection, Item, Lister};
use super::part::Endings;
use super::test_held::hold;
use super::test_listing::{
    FileTests, ListedTest, PartWhy, Reached, ReadFault, Settled, Sources, Step, TakenFile,
    TestsOfText, Unsettle, WalkBounds, WalkBudget, list_tests, said, settle,
};

mod around;
mod class;
mod collect;
mod fixture;
mod held;
mod index;
#[cfg(test)]
mod known_tests;
mod lex;
mod lineage;
mod module;
mod name;
mod text;

use collect::Why;
use index::{Found, Index, Makers, Span, Taken};
use lex::lex;
use lineage::{Lineage, Lineages};
use name::{TestName, Wanted};

/// The name of the space this adapter resolves names in.
pub const PY_TEST_SPACE: &str = "py-test";

/// The name of the built-in preset of links to Python tests.
pub const PY_TEST_PRESET: &str = "py-test";

/// The version of what this adapter extracts from the content of a name, and makes the
/// hash of it: raised when that changes (the golden test of this module fixes it).
/// Version 1 joined the text of every class of a name in the text of a test found in more
/// than one, and read no fixture the body of a class imports; version 2 reads the one
/// class its level holds, and those fixtures (the module page, "What is compared").
const INTERPRETATION: InterpretationVersion = match InterpretationVersion::new(2) {
    Some(version) => version,
    // Two is a version: never taken.
    None => InterpretationVersion::FIRST,
};

/// The earlier version of the interpretation this space keeps, so that `judge
/// reinterpret` reads a pin made under it as it was made ([`Reading::V1`]).
const EARLIER: InterpretationVersion = InterpretationVersion::FIRST;

/// The version of the interpretation a name is read under. The two differ in two places
/// alone: which classes of a name a level enters (`Index::held`), and whether a fixture
/// the body of a class imports is one of the class (`fixture`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reading {
    /// Version 1, which [`EARLIER`] keeps.
    V1,
    /// Version 2, the current one.
    V2,
}

/// The most bytes of a file read: the largest file the space `file` reads when it
/// searches for moves.
pub const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;

/// The deepest brackets, indents and fields of f-strings the lexer reads; a file that
/// nests deeper cannot be told.
pub const MAX_DEPTH: usize = 128;

/// How many statements that may make a test a reason names, with their places.
pub const SHOWN: usize = 5;

/// The most characters of a statement a reason shows.
pub const MAKER_TEXT: usize = 80;

/// The most steps the bases of one class are followed through: from a class to a base
/// of it, and from a module to the module a name is imported from (a name an
/// `__init__.py` hands on is one step). A base deeper than this cannot be told.
pub const MAX_BASE_HOPS: usize = 16;

/// The most files the walk of one test file asks for while it reads the bases of its
/// classes: each path counted once, the `__init__.py` files looked for to find the
/// basedir among them, and a file read for another walk counted again, so that what a
/// file comes to never depends on the other files read beside it. A base past this
/// cannot be told.
pub const MAX_BASE_FETCHES: usize = 128;

/// The most bytes of other files the walk of one test file uses while it reads the
/// bases of its classes, counted as [`MAX_BASE_FETCHES`] counts the files. A base past
/// this cannot be told.
pub const MAX_BASE_BYTES: u64 = 16 * 1024 * 1024;

/// The most files the walk of one test file asks for, beside those of
/// [`MAX_BASE_FETCHES`], to read the files loaded beside it: each path counted once, and
/// one asked for before they are read not counted. Past this, a class or an import switched
/// off cannot be told. The bytes of these files count in [`MAX_BASE_BYTES`].
pub const MAX_BESIDE_FETCHES: usize = 128;

/// The bounds of the walk of one test file: [`MAX_BASE_FETCHES`] and
/// [`MAX_BASE_BYTES`].
const BASES: WalkBounds = WalkBounds {
    fetches: MAX_BASE_FETCHES,
    bytes: MAX_BASE_BYTES,
};

/// What the name of a test function starts with (pytest's default `python_functions`).
pub const TEST_PREFIX: &str = "test";

/// What the name of a test class starts with (pytest's default `python_classes`).
pub const CLASS_PREFIX: &str = "Test";

/// The name of the method unittest's loader runs in a test case in which it finds no
/// name that starts with [`TEST_PREFIX`], its own or one it inherits, when the class
/// has it, its own or inherited; pytest collects it so, in a test case of `unittest`
/// only ("The bases of a class").
pub const RUN_TEST: &str = "runTest";

/// The bases that make a class a test case whatever its name, written with the
/// module: `unittest` bound by `import unittest` (or an alias of it). Bare, the same
/// two names bound by `from unittest import …` are trusted too.
pub const TRUSTED_BASES: &[&str] = &["unittest.TestCase", "unittest.IsolatedAsyncioTestCase"];

/// Whether `name` is the bare name (the part after the module) of one of
/// [`TRUSTED_BASES`].
fn is_trusted_bare(name: &str) -> bool {
    trusted_of(name).is_some()
}

/// The one of [`TRUSTED_BASES`] whose bare name is `name`.
fn trusted_of(name: &str) -> Option<&'static str> {
    TRUSTED_BASES
        .iter()
        .copied()
        .find(|b| b.rsplit_once('.').is_some_and(|(_, n)| n == name))
}

/// The first names of a chain that make no test, when no link of it is one of
/// [`HARMFUL_LINKS`].
pub const HARMLESS: &[&str] = &[
    "pytest", "print", "logging", "warnings", "sys", "os", "unittest",
];

/// The names that make a chain harmful wherever they are in it: as an attribute, as a
/// name called, or as a subscript.
pub const HARMFUL_LINKS: &[&str] = &[
    "modules",
    "__dict__",
    "setattr",
    "__setattr__",
    "vars",
    "globals",
    "locals",
    "exec",
    "eval",
];

/// The built-in presets this adapter offers: `py-test`
/// (`space` [`PY_TEST_SPACE`], `compare = "bytes"`, `means = "depends"`): an edit of a
/// test makes the approvals that name it stale, one of another test in the file does
/// not, and a test that goes away breaks them. The one definition of the preset.
pub fn presets() -> BuiltinPresets {
    let values = PresetValues {
        space: Some(PY_TEST_SPACE.to_owned()),
        compare: Some("bytes".to_owned()),
        ignore: None,
        means: Some(Propagation::Depends),
    };
    match PresetName::new(PY_TEST_PRESET) {
        Ok(name) => BuiltinPresets::from([(name, values)]),
        // Not a name: no preset. The test of this module holds it to be one.
        Err(_) => BuiltinPresets::new(),
    }
}

/// Why the tests could not be resolved.
#[derive(Debug, thiserror::Error)]
pub enum PyTestError {
    /// The domain refused a reason this adapter gave (a bug if it ever happens: the
    /// reason is never blank).
    #[error("the domain refused a reason of the adapter")]
    Reason(#[from] ValueError),
    /// The state of the project could not be read at the side asked.
    #[error(transparent)]
    State(#[from] StateError),
}

/// The space [`PY_TEST_SPACE`]: it answers a move of a prefix, cannot suggest where a
/// test moved, keeps nothing by address, lists the tests of the files a selection
/// takes, and says where a test lives (the file it names).
impl SpaceAdapter for PyTestSpace {
    type Error = PyTestError;
    type Prefixes = Answers;
    type Suggest = CannotSuggest;
    type ReadBack = NoReadBack;
    type List = Answers;
    type Places = Answers;
    type Earlier = Answers;
    type Vouch = VouchesNothing;

    fn space(&self) -> &str {
        PY_TEST_SPACE
    }

    fn presets(&self) -> BuiltinPresets {
        presets()
    }

    fn interpretation(&self) -> InterpretationVersion {
        INTERPRETATION
    }

    /// Its readings make no address, so they tell nothing of the store.
    async fn resolve(
        &self,
        side: Side,
        asks: &SpaceAsks,
        _: &Vouched,
    ) -> Result<Noticed<SpaceReadings>, PyTestError> {
        self.resolve_at(side, asks, Reading::V2)
            .await
            .map(Noticed::quiet)
    }

    async fn current(
        &self,
        side: Side,
        name: &ArtifactName,
        _: &Vouched,
    ) -> Result<Option<Vec<u8>>, PyTestError> {
        self.current_at(side, name, Reading::V2).await
    }
}

/// Version 1 of the interpretation is kept: the same finder, the classes of one name and
/// the fixtures of the body of a class read as version 1 read them.
impl SpaceEarlier for PyTestSpace {
    fn earlier(&self) -> NonEmptySet<InterpretationVersion> {
        NonEmptySet::new(EARLIER, [])
    }

    /// Under version 1, each test there under both has the text version 1 gave it. A
    /// version it does not keep (the dispatch asks none) cannot tell, each name.
    async fn resolve_earlier(
        &self,
        version: InterpretationVersion,
        side: Side,
        asks: &SpaceAsks,
        _: &Vouched,
    ) -> Result<Noticed<SpaceReadings>, PyTestError> {
        if version != EARLIER {
            self.state.reads(side)?;
            let why = NonBlank::new(format!(
                "the space {PY_TEST_SPACE} keeps version {} of its interpretation and no other earlier one, so it cannot read version {}",
                EARLIER.get(),
                version.get()
            ))?;
            let mut readings = SpaceReadings::new();
            for name in asks.keys() {
                readings.insert(name.clone(), ArtifactReading::cannot_tell(why.clone()));
            }
            return Ok(Noticed::quiet(readings));
        }
        self.resolve_at(side, asks, Reading::V1)
            .await
            .map(Noticed::quiet)
    }
}

impl NamePrefixes for PyTestSpace {
    fn renamed(
        &self,
        names: &BTreeSet<ArtifactName>,
        of: &PrefixMove,
    ) -> Result<(SpacePrefixes, SpaceRenamed), PyTestError> {
        name::renamed(names, of).map_err(PyTestError::Reason)
    }
}

impl NameList for PyTestSpace {
    /// A selection is one of the space `file`: patterns over the paths of files.
    fn select(&self, selection: &Selection) -> Result<(), NotASelection> {
        FileSelection::read(selection).map(|_| ())
    }

    /// The tests of the `.py` files the selection takes at `side`: the module page,
    /// "Listing the names of a selection". Where Git cannot read the repository to
    /// list the files, its refusal is told beside the listing.
    async fn list(
        &self,
        side: Side,
        selection: &Selection,
        _: &Vouched,
    ) -> Result<Noticed<NameListing>, PyTestError> {
        self.state.reads(side)?;
        let texts = PyTexts { bases: self.bases };
        list_tests(
            &self.lister,
            &self.state,
            side,
            selection,
            Endings::one(".py"),
            &texts,
        )
        .await
    }
}

impl NamePlaces for PyTestSpace {
    /// A test lives, whole, in the files of its own file and of each file whose tokens
    /// it holds: the module page, "Where a name lives".
    async fn places(
        &self,
        side: Side,
        names: &BTreeSet<ArtifactName>,
    ) -> Result<BTreeMap<ArtifactName, Placement>, PyTestError> {
        self.state.reads(side)?;
        let mut placed = BTreeMap::new();
        let mut by_file: BTreeMap<RelPath, Vec<(&ArtifactName, Wanted)>> = BTreeMap::new();
        for name in names {
            let wanted = TestName::parse(name.as_str()).and_then(|t| {
                let wanted = t.wanted()?;
                Ok((t.file, wanted))
            });
            match wanted {
                Ok((file, wanted)) => by_file.entry(file).or_default().push((name, wanted)),
                Err(why) => {
                    placed.insert(
                        name.clone(),
                        Placement::Unplaced(NonBlank::new(why.reason())?),
                    );
                }
            }
        }
        // One reader for the ask: a file the walks of two tests reach is read once.
        let mut sources = Sources::for_ask(&self.state, side, self.lister.max_file());
        for (path, tests) in by_file {
            let wanted: Vec<Wanted> = tests.iter().map(|(_, w)| w.clone()).collect();
            let told = self.find_in(&mut sources, &path, wanted, Reading::V2).await;
            for ((name, _), told) in tests.into_iter().zip(told) {
                let placement = self.placed(side, &path, &told.files).await?;
                placed.insert(name.clone(), placement);
            }
        }
        Ok(placed)
    }
}

/// Why a test cannot be told.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
enum Untellable {
    #[error(
        "a symbolic link on the path of {0} leads outside the root of the project, or is broken: nothing is read through it"
    )]
    Outside(RelPath),
    #[error("{path} is larger than {max} bytes, and is not read")]
    TooLarge { path: RelPath, max: u64 },
    #[error("{path} cannot be read: {why}")]
    Unreadable { path: RelPath, why: String },
    #[error("{0} is not UTF-8, so it is no Python source read here")]
    NotUtf8(RelPath),
    /// The file does not lex, or nests deeper than it is read: the lexer's own words.
    #[error("{0}")]
    NotLexed(String),
    #[error(
        "{path} has no such test as written, but {}, and the file is read, not run",
        .made.said("one")
    )]
    MayBeMade { path: RelPath, made: MayMake },
    /// A test found, in a class whose bases leave untold whether pytest collects it.
    #[error(
        "{path} has the test as written, but {}, and the file is read, not run",
        .made.changes()
    )]
    MayNotBeCollected { path: RelPath, made: MayMake },
    /// A test found without the bases of its classes read, where its text was made, and
    /// not found so again when what it holds is read; or a test found only with them
    /// whose file does not lex again. The file is the same bytes both times, so this is
    /// never met. (A test found only with them, through a class of row C, has its text
    /// made of the spans found with them: `Looked::Late`.)
    #[error(
        "{0} holds the test only once the bases of its classes are read, which the reading does not expect, so its text is not told"
    )]
    FoundLate(RelPath),
    #[error("the reading of {path} stopped: {why}")]
    Stopped { path: RelPath, why: String },
    /// A file the test holds cannot be read, is too large, is not UTF-8 or does not
    /// lex; a module it holds is more than one file, above the root, or cannot be
    /// read; a base of a class it holds cannot be told.
    #[error("{path}, which the test holds, cannot be told: {why}")]
    Held { path: RelPath, why: String },
    #[error(
        "the walk of what the test holds goes past {path}: past the most files, or bytes of them, the walk of one test reads, so what it holds cannot be told"
    )]
    HeldPastBound { path: RelPath },
    #[error(
        "{path} names a module to load by what is not a literal (at {at}), so what the test holds cannot be told"
    )]
    Dynamic { path: RelPath, at: String },
    #[error(
        "the classes the class `{class}` of {path} is built on have no order Python can make, so what the test holds cannot be told"
    )]
    Mro { path: RelPath, class: String },
}

/// What is said of a reading stopped for want of bytes, which an ask never runs out
/// of.
const NO_BYTES_LEFT: &str = "no bytes are left to read";

/// What may make a test a reading did not find, by the first statement that may: the
/// one choice of its words, for the reading of a name and for the listing alike.
#[derive(Debug, Clone, PartialEq, Eq)]
enum MayMake {
    /// A statement, with its place, and how many more there are.
    Statement { by: String, more: String },
    /// The header of a class, with its place, kept for what is known of it; and how many
    /// more there are.
    Bases {
        class: String,
        why: Box<Why>,
        more: String,
    },
    /// An import, or the header of a class beside another binding of its name (`class`), with
    /// its place, kept as it binds its name only in a block of its level (the module
    /// level, or the body of a class entered for its classes), or beside another binding
    /// of it the level may hold, where a class it may bind would give a test under the
    /// name; and how many more there are.
    Bound {
        by: String,
        more: String,
        class: bool,
    },
}

/// Why an import bound only in a block of its level, or beside another binding of its
/// name, may make a test.
const BOUND_SAID: &str = "the name it binds is bound by it only where its block runs, or beside another binding of it, so pytest may collect under it a test case that it reads as giving a test";

/// Why a class beside another binding of its name, either of which its level may hold, may
/// make a test.
const CLASS_BOUND_SAID: &str = "the name it binds is bound by it only where its block runs, or beside another binding of it, so pytest may collect under it the class, which it reads as giving a test";

impl MayMake {
    /// What `makers` says first.
    fn of(makers: &Makers) -> Self {
        match makers.first_base() {
            Some(why) => Self::Bases {
                class: makers.first_said(),
                why: Box::new(why.clone()),
                more: makers.and_more(),
            },
            None if makers.first_bound() => Self::Bound {
                by: makers.first_said(),
                more: makers.and_more(),
                class: makers.first_bound_class(),
            },
            None => Self::Statement {
                by: makers.first_said(),
                more: makers.and_more(),
            },
        }
    }

    /// Its words: what may make `what` (`one`, `a test`), and, for the bases of a
    /// class, what they came to.
    fn said(&self, what: &str) -> String {
        match self {
            Self::Statement { by, more } => format!("{by} may make {what}{more}"),
            Self::Bases { class, why, more } => {
                format!("{class} may make {what}, as {}{more}", why.said())
            }
            Self::Bound { by, more, class } => {
                let said = if *class { CLASS_BOUND_SAID } else { BOUND_SAID };
                format!("{by} may make {what}, as {said}{more}")
            }
        }
    }

    /// Its words for a test found: what may change whether pytest collects it, and,
    /// for the bases of a class, what they came to.
    fn changes(&self) -> String {
        match self {
            Self::Statement { by, more } | Self::Bound { by, more, .. } => {
                format!("{by} may change whether pytest collects it{more}")
            }
            Self::Bases { class, why, more } => {
                format!("{class} may not be collected, as {}{more}", why.said())
            }
        }
    }
}

impl Untellable {
    /// Why the file at `path` does not lex.
    fn of_lex(path: &RelPath, fault: &lex::LexFault) -> Self {
        Self::NotLexed(fault.said(path))
    }

    /// Why a test of the file at `path` is not found, and may be made by `makers`.
    fn of_makers(path: &RelPath, makers: &Makers) -> Self {
        Self::MayBeMade {
            path: path.clone(),
            made: MayMake::of(makers),
        }
    }

    /// Why a test of the file at `path`, found, may not be collected, by `makers`.
    fn of_uncollected(path: &RelPath, makers: &Makers) -> Self {
        Self::MayNotBeCollected {
            path: path.clone(),
            made: MayMake::of(makers),
        }
    }

    /// Why the file at `path` could not be read, as the shared reading tells it.
    fn of_fault(path: &RelPath, fault: &ReadFault) -> Self {
        let path = path.clone();
        match fault {
            ReadFault::TooLarge { max } => Self::TooLarge { path, max: *max },
            ReadFault::Gone => Self::Unreadable {
                path,
                why: "no file is there now".to_owned(),
            },
            ReadFault::Outside => Self::Outside(path),
            ReadFault::Unreadable(why) => Self::Unreadable {
                path,
                why: why.clone(),
            },
            ReadFault::NotUtf8 => Self::NotUtf8(path),
            ReadFault::Stopped(why) => Self::Stopped {
                path,
                why: why.clone(),
            },
        }
    }
}

/// Why a file may hold more tests than it lists, for `makers`.
fn may_hold_more(makers: &Makers) -> String {
    format!(
        "{}, and the file is read, not run",
        MayMake::of(makers).said("a test")
    )
}

/// What a name comes to in a file.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Told {
    Text(String),
    Absent,
    CannotTell(Untellable),
}

/// What a name comes to, and the files its text was read from: its own file, and, for
/// a test found, each file whose tokens it holds.
#[derive(Debug, Clone)]
struct ToldFrom {
    told: Told,
    files: BTreeSet<RelPath>,
}

impl ToldFrom {
    /// `told`, read from the file at `own` alone.
    fn of(own: &RelPath, told: Told) -> Self {
        Self {
            told,
            files: BTreeSet::from([own.clone()]),
        }
    }
}

/// What a name comes to in its own file, before what it holds is read: its answer, or,
/// for a test found, the first step of the walk of what it holds.
enum Holding {
    Told(ToldFrom),
    Walk(Box<Step<held::Walk>>),
}

/// A name asked about, the comparisons asked of it, and what it wants.
type Asked<'a> = (&'a ArtifactName, &'a BTreeSet<Comparison>, Wanted);

/// The tests of the Python source of a project.
#[derive(Debug, Clone)]
pub struct PyTestSpace {
    /// The tree of the project the files are read from.
    state: ProjectTree,
    /// The files a selection takes, the bounds of a listing, and the most bytes of a
    /// file read ([`MAX_FILE_BYTES`]): one value for each, for the listing and the
    /// reading alike.
    lister: Lister,
    /// The bounds of the walk of one test file through the bases of its classes
    /// ([`MAX_BASE_FETCHES`], [`MAX_BASE_BYTES`]), for the listing and the reading
    /// alike.
    bases: WalkBounds,
}

impl PyTestSpace {
    /// The tests in the files under `root`, read at one side (the root as it is).
    pub fn new(root: PathBuf) -> Self {
        Self::on(ProjectTree::files(FileStates::new(root)))
    }

    /// The tests in the files of the project `state` reads.
    pub fn on(state: ProjectTree) -> Self {
        Self {
            lister: Lister::on(state.clone(), MAX_FILE_BYTES),
            state,
            bases: BASES,
        }
    }

    /// The same, each walk through the bases of the classes of a test file held to
    /// `bases`.
    #[cfg(test)]
    fn with_base_bounds(mut self, bases: WalkBounds) -> Self {
        self.bases = bases;
        self
    }

    /// The same, listing within `limits`.
    #[cfg(test)]
    fn with_limits(mut self, limits: super::file::ScanLimits) -> Self {
        self.lister = self.lister.with_limits(limits);
        self
    }

    /// The same, a file being read up to `max_file` bytes.
    #[cfg(test)]
    fn with_max_file(mut self, max_file: u64) -> Self {
        self.lister = self.lister.with_max_file(max_file);
        self
    }

    /// For each name, as the project is ([`Side::After`]): not a name, the hash of the
    /// test's text under each comparison asked, absent, or cannot tell (with why).
    /// Every name asked about has an answer; each file is read, lexed and indexed once.
    pub async fn resolve(&self, asks: &SpaceAsks) -> Result<SpaceReadings, PyTestError> {
        self.resolve_at(Side::After, asks, Reading::V2).await
    }

    /// The text of a test as the project is ([`Side::After`], what is compared), or
    /// none when the name is none, or the test is not there or cannot be told.
    pub async fn current(&self, name: &ArtifactName) -> Result<Option<Vec<u8>>, PyTestError> {
        self.current_at(Side::After, name, Reading::V2).await
    }

    /// [`resolve`](Self::resolve), at `side`, under the interpretation `reading`.
    async fn resolve_at(
        &self,
        side: Side,
        asks: &SpaceAsks,
        reading: Reading,
    ) -> Result<SpaceReadings, PyTestError> {
        self.state.reads(side)?;
        // One reader for the ask: a module the walks of two files reach is read once.
        let mut sources = Sources::for_ask(&self.state, side, self.lister.max_file());
        let mut readings = SpaceReadings::new();
        let mut by_file: BTreeMap<RelPath, Vec<Asked<'_>>> = BTreeMap::new();
        for (name, comparisons) in asks {
            let wanted = TestName::parse(name.as_str()).and_then(|t| {
                let wanted = t.wanted()?;
                Ok((t.file, wanted))
            });
            match wanted {
                Ok((file, wanted)) => {
                    by_file
                        .entry(file)
                        .or_default()
                        .push((name, comparisons, wanted))
                }
                Err(why) => {
                    readings.insert(
                        name.clone(),
                        ArtifactReading::not_a_name(NonBlank::new(why.reason())?),
                    );
                }
            }
        }
        for (path, tests) in by_file {
            let wanted: Vec<Wanted> = tests.iter().map(|(_, _, w)| w.clone()).collect();
            let found: Vec<Told> = self
                .find_in(&mut sources, &path, wanted, reading)
                .await
                .into_iter()
                .map(|told| told.told)
                .collect();
            // The texts may be as large as the file: large ones are hashed on a
            // blocking thread.
            let asked: Vec<BTreeSet<Comparison>> =
                tests.iter().map(|(_, c, _)| (*c).clone()).collect();
            let len = found
                .iter()
                .map(|found| match found {
                    Told::Text(text) => text.len(),
                    Told::Absent | Told::CannotTell(_) => 0,
                })
                .sum();
            let told = super::on_blocking(len, move || {
                found
                    .into_iter()
                    .zip(asked)
                    .map(|(found, asked)| {
                        Ok(match found {
                            Told::Text(text) => {
                                ArtifactReading::of_bytes(text.as_bytes(), &asked, None)
                            }
                            Told::Absent => ArtifactReading::absent(),
                            Told::CannotTell(why) => {
                                ArtifactReading::cannot_tell(NonBlank::new(why.to_string())?)
                            }
                        })
                    })
                    .collect::<Result<Vec<_>, PyTestError>>()
            })
            .await;
            let told = match told {
                Ok(told) => told?,
                Err(why) => {
                    let why = Untellable::Stopped {
                        path: path.clone(),
                        why,
                    };
                    vec![ArtifactReading::cannot_tell(NonBlank::new(why.to_string())?); tests.len()]
                }
            };
            for ((name, _, _), reading) in tests.into_iter().zip(told) {
                readings.insert(name.clone(), reading);
            }
        }
        Ok(readings)
    }

    /// [`current`](Self::current), at `side`, under the interpretation `reading`.
    async fn current_at(
        &self,
        side: Side,
        name: &ArtifactName,
        reading: Reading,
    ) -> Result<Option<Vec<u8>>, PyTestError> {
        self.state.reads(side)?;
        let Ok(test) = TestName::parse(name.as_str()) else {
            return Ok(None);
        };
        let Ok(wanted) = test.wanted() else {
            return Ok(None);
        };
        let mut sources = Sources::for_ask(&self.state, side, self.lister.max_file());
        let found = self
            .find_in(&mut sources, &test.file, vec![wanted], reading)
            .await;
        Ok(match found.into_iter().next().map(|told| told.told) {
            Some(Told::Text(text)) => Some(text.into_bytes()),
            Some(Told::Absent | Told::CannotTell(_)) | None => None,
        })
    }

    /// Where a test of the file at `path` whose text was read from `files` lives: the
    /// files of each, as the space `file` places a path; nowhere, with why, when one of
    /// them is.
    async fn placed(
        &self,
        side: Side,
        path: &RelPath,
        files: &BTreeSet<RelPath>,
    ) -> Result<Placement, PyTestError> {
        let mut placed = BTreeSet::new();
        // Its own file first: a test whose own file is placed nowhere is so for the
        // reason of its own file.
        let others = files.iter().filter(|held| *held != path);
        for at in std::iter::once(path).chain(others) {
            match file::placed_only(&self.state, side, at).await? {
                Placement::Only(paths) => placed.extend(paths.iter().cloned()),
                other @ (Placement::Partly(_) | Placement::Unplaced(_)) => return Ok(other),
            }
        }
        match NonEmptySet::from_set(placed) {
            Ok(files) => Ok(Placement::Only(files)),
            // Its own file is among them, so there is one.
            Err(_) => Ok(file::placed_only(&self.state, side, path).await?),
        }
    }

    /// What each of `wanted` comes to in the file at `path`, in their order, and the
    /// files its text was read from: the file read by `sources`, the modules the bases
    /// of its classes are imported from read by the same within the bounds of one walk
    /// of the file, then, for each test found, what it holds, read by the same within
    /// the bounds of the walk of that test.
    async fn find_in(
        &self,
        sources: &mut Sources<'_>,
        path: &RelPath,
        wanted: Vec<Wanted>,
        reading: Reading,
    ) -> Vec<ToldFrom> {
        let count = wanted.len();
        let every = |found: Told| -> Vec<ToldFrom> {
            (0..count)
                .map(|_| ToldFrom::of(path, found.clone()))
                .collect()
        };
        let bytes = match sources.taken(path).await {
            TakenFile::Bytes(bytes) => bytes,
            TakenFile::NoFile => return every(Told::Absent),
            TakenFile::Unread(fault) => {
                return every(Told::CannotTell(Untellable::of_fault(path, &fault)));
            }
            TakenFile::PastBytes => {
                return every(Told::CannotTell(Untellable::Stopped {
                    path: path.clone(),
                    why: NO_BYTES_LEFT.to_owned(),
                }));
            }
        };
        let found = self
            .look_in(sources, path, Arc::clone(&bytes), wanted.clone(), reading)
            .await;
        let found = match Looked::answered(found) {
            Ok(told) => {
                return told
                    .into_iter()
                    .map(|told| ToldFrom::of(path, told))
                    .collect();
            }
            Err(found) => found,
        };
        let len = bytes.len();
        let at = path.clone();
        let start = move || held_start(&at, &bytes, &wanted, found, reading);
        self.held_in(sources, path, count, len, start).await
    }

    /// What each of the `count` names asked of the file at `path`, of `len` bytes, holds:
    /// the walk of each test found, to its end, within its own bounds, from its first step
    /// (`start`). A name not found is answered as it was.
    async fn held_in(
        &self,
        sources: &mut Sources<'_>,
        path: &RelPath,
        count: usize,
        len: usize,
        start: impl FnOnce() -> Vec<Holding> + Send + 'static,
    ) -> Vec<ToldFrom> {
        // The file is lexed again, on a blocking thread when it is over 1 MiB.
        let firsts = super::on_blocking(len, start).await;
        let firsts = match firsts {
            Ok(firsts) => firsts,
            Err(why) => {
                let told = Told::CannotTell(Untellable::Stopped {
                    path: path.clone(),
                    why,
                });
                return (0..count)
                    .map(|_| ToldFrom::of(path, told.clone()))
                    .collect();
            }
        };
        let mut out = Vec::with_capacity(count);
        for first in firsts {
            out.push(match first {
                Holding::Told(told) => told,
                // The walk of each test, to its end, within its own bounds.
                Holding::Walk(first) => match hold(sources, *first, held::resume).await {
                    Settled::Done(told) => told,
                    Settled::Stopped(why) => ToldFrom::of(
                        path,
                        Told::CannotTell(Untellable::Stopped {
                            path: path.clone(),
                            why,
                        }),
                    ),
                    // An ask holds no bound of bytes in all: never taken.
                    Settled::PastListingBytes => ToldFrom::of(
                        path,
                        Told::CannotTell(Untellable::HeldPastBound { path: path.clone() }),
                    ),
                },
            });
        }
        out
    }

    /// What each of `wanted` comes to in the file at `path`, whose bytes are `bytes`, in
    /// their order, with its own text: the modules the bases of its classes are
    /// imported from read by `sources`, within the bounds of one walk.
    async fn look_in(
        &self,
        sources: &mut Sources<'_>,
        path: &RelPath,
        bytes: Arc<[u8]>,
        wanted: Vec<Wanted>,
        reading: Reading,
    ) -> Vec<Looked> {
        let count = wanted.len();
        let every = |found: Told| vec![Looked::Told(found); count];
        let at = path.clone();
        // The file may be as large as the bound: it is lexed on a blocking thread
        // when it is over 1 MiB.
        let len = bytes.len();
        let first =
            super::on_blocking(len, move || look_up_start(&at, &bytes, wanted, reading)).await;
        let reads = match first {
            Ok(Step::Done(found)) => return found,
            Ok(reads @ Step::Reads { .. }) => reads,
            Err(why) => {
                return every(Told::CannotTell(Untellable::Stopped {
                    path: path.clone(),
                    why,
                }));
            }
        };
        let mut budget = WalkBudget::new(self.bases);
        match settle(sources, &mut budget, reads, look_up_resume).await {
            Settled::Done(found) => found,
            // The walk stopped: no name of the file is told, as for a file not read to
            // its end.
            Settled::Stopped(why) => every(Told::CannotTell(Untellable::Stopped {
                path: path.clone(),
                why,
            })),
            Settled::PastListingBytes => every(Told::CannotTell(Untellable::Stopped {
                path: path.clone(),
                why: NO_BYTES_LEFT.to_owned(),
            })),
        }
    }
}

/// What the names asked of one file come to, once the bases of its classes are read:
/// the file, its index, the names, and the text of each name found with no base read,
/// made while its tokens were there.
struct Look {
    path: RelPath,
    index: Arc<Index>,
    wanted: Vec<Wanted>,
    texts: Vec<Option<String>>,
    reading: Reading,
}

impl Look {
    /// What each name comes to, given what the bases of the classes came to: each is
    /// read again with them. A name found stays there with its text, or, in a class
    /// they take out, or nested in a class they make a unittest test case, is absent,
    /// or, in a class they leave untold, cannot be told; no
    /// text of a name found without them changes. A name not found without them is
    /// absent or cannot be told, or, through a class of row C its bases make a test
    /// case, found with them: its spans, the text to be made of them; or taken by a
    /// class from its bases, its text to be made of the `def` the holding walk finds.
    fn told(self, lineages: &Lineages) -> Vec<Looked> {
        let Look {
            path,
            index,
            wanted,
            texts,
            reading,
        } = self;
        wanted
            .iter()
            .zip(texts)
            .map(
                |(wanted, text)| match (text, index.find_as(wanted, lineages, reading)) {
                    (Some(text), Found::Text(_)) => Looked::Text(text),
                    (_, Found::Absent) => Looked::Told(Told::Absent),
                    (Some(_), Found::CannotTell(makers)) => {
                        Looked::Told(Told::CannotTell(Untellable::of_uncollected(&path, &makers)))
                    }
                    (None, Found::CannotTell(makers)) => {
                        Looked::Told(Told::CannotTell(Untellable::of_makers(&path, &makers)))
                    }
                    (None, Found::Text(spans)) => Looked::Late(spans),
                    // A name found without the bases keeps its spans with them: never
                    // taken with a text.
                    (_, Found::Taken(taken)) => Looked::Taken(taken),
                },
            )
            .collect()
    }
}

/// What a name comes to in its own file once the bases of its classes are read, before
/// what a test found holds is read.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Looked {
    /// Answered: absent, or cannot be told.
    Told(Told),
    /// Found without the bases read: the text made then, from the spans found then.
    Text(String),
    /// Found only with them, through a class of row C they make a test case: its spans,
    /// in the order of the file, its text to be made of them.
    Late(Vec<Span>),
    /// Taken by a class from its bases: the class and the name, its text to be made of
    /// the `def` that Python's order of the class finds first.
    Taken(Taken),
}

impl Looked {
    /// Each answer of `looked`, when none of them is a test found; else `looked` as it
    /// is.
    fn answered(looked: Vec<Self>) -> Result<Vec<Told>, Vec<Self>> {
        if looked.iter().all(|one| matches!(one, Self::Told(_))) {
            Ok(looked
                .into_iter()
                .filter_map(|one| match one {
                    Self::Told(told) => Some(told),
                    Self::Text(_) | Self::Late(_) | Self::Taken(_) => None,
                })
                .collect())
        } else {
            Err(looked)
        }
    }
}

/// An ask of one file whose walk through the bases of its classes is pending.
struct LookPending {
    look: Look,
    lineage: Lineage,
}

impl Unsettle for LookPending {
    type Answer = Vec<Looked>;

    /// A class whose bases did not settle cannot be told; a name that does not go
    /// through one is answered as before.
    fn unsettled(self) -> Vec<Looked> {
        let lineages = self.lineage.unsettled();
        self.look.told(&lineages)
    }

    fn own_fetches(&self) -> Option<usize> {
        self.lineage.own_fetches()
    }
}

/// What each of `wanted` comes to in the file at `path` whose bytes are given, or the
/// files the bases of its classes need read first: the file is decoded, lexed and
/// indexed once, and the text of each name found made then.
fn look_up_start(
    path: &RelPath,
    bytes: &[u8],
    wanted: Vec<Wanted>,
    reading: Reading,
) -> Step<LookPending> {
    let every = |found: Told| vec![Looked::Told(found); wanted.len()];
    let Ok(source) = std::str::from_utf8(bytes) else {
        return Step::Done(every(Told::CannotTell(Untellable::NotUtf8(path.clone()))));
    };
    let tokens = match lex(source) {
        Ok(tokens) => tokens,
        Err(fault) => {
            return Step::Done(every(Told::CannotTell(Untellable::of_lex(path, &fault))));
        }
    };
    let index = Index::of(&tokens);
    let none = Lineages::default();
    // The bases are read when a name is not found, a name found goes through a class whose
    // bases are read, or a `def` found has a decorator told by where it leads; then for the
    // whole file, so that an answer does not depend on the names asked.
    let mut reads = false;
    let texts: Vec<Option<String>> = wanted
        .iter()
        .map(|wanted| match index.find_as(wanted, &none, reading) {
            Found::Text(spans) => {
                reads |= index.through_traced(wanted, reading) || index.follows_a_decorator(&spans);
                Some(text::of(&tokens, &spans))
            }
            Found::Absent | Found::CannotTell(_) | Found::Taken(_) => {
                reads = true;
                None
            }
        })
        .collect();
    let look = Look {
        path: path.clone(),
        index: Arc::new(index),
        wanted,
        texts,
        reading,
    };
    if !reads {
        return Step::Done(look.told(&none));
    }
    match lineage::start(Arc::clone(&look.index), path, reading) {
        Step::Done(lineages) => Step::Done(look.told(&lineages)),
        Step::Reads { paths, pending } => Step::Reads {
            paths,
            pending: LookPending {
                look,
                lineage: pending,
            },
        },
    }
}

/// The same, once given what the files asked for came to.
fn look_up_resume(pending: LookPending, read: Reached) -> Step<LookPending> {
    let LookPending { look, lineage } = pending;
    match lineage.resume(read) {
        Step::Done(lineages) => Step::Done(look.told(&lineages)),
        Step::Reads { paths, pending } => Step::Reads {
            paths,
            pending: LookPending {
                look,
                lineage: pending,
            },
        },
    }
}

/// What each name of `wanted`, found as `found` in the file at `path` whose bytes are
/// `bytes`, holds: for a test found, the first step of the walk of what it holds, the
/// file read once for every test of it; any other answer as it is. A test found without
/// the bases read walks from the spans found without them, where its text was made; one
/// found only with them, from its own spans, its text made of them here; one a class
/// takes from its bases, from that class, its text made by the walk.
fn held_start(
    path: &RelPath,
    bytes: &[u8],
    wanted: &[Wanted],
    found: Vec<Looked>,
    reading: Reading,
) -> Vec<Holding> {
    let file = match held::PyFile::read(path, bytes) {
        Ok(file) => Arc::new(file),
        // The file lexed when its tests were found: never taken.
        Err(why) => {
            return found
                .into_iter()
                .map(|looked| {
                    let told = match looked {
                        Looked::Text(_) | Looked::Late(_) | Looked::Taken(_) => {
                            Told::CannotTell(why.clone())
                        }
                        Looked::Told(told) => told,
                    };
                    Holding::Told(ToldFrom::of(path, told))
                })
                .collect();
        }
    };
    let none = Lineages::default();
    // The tokens a test found only with the bases read is printed from: the file read
    // above, lexed once more for them.
    let late = found
        .iter()
        .any(|looked| matches!(looked, Looked::Late(_)))
        .then(|| std::str::from_utf8(bytes).ok().and_then(|s| lex(s).ok()))
        .flatten();
    found
        .into_iter()
        .zip(wanted)
        .map(|(looked, wanted)| match looked {
            Looked::Text(text) => match file.index.find_as(wanted, &none, reading) {
                Found::Text(spans) => Holding::Walk(Box::new(held::start(
                    path,
                    &file,
                    held::Anchor::Spans { spans, text },
                    reading,
                ))),
                Found::Absent | Found::CannotTell(_) | Found::Taken(_) => Holding::Told(
                    ToldFrom::of(path, Told::CannotTell(Untellable::FoundLate(path.clone()))),
                ),
            },
            Looked::Late(spans) => match &late {
                Some(tokens) => {
                    let text = text::of(tokens, &spans);
                    Holding::Walk(Box::new(held::start(
                        path,
                        &file,
                        held::Anchor::Spans { spans, text },
                        reading,
                    )))
                }
                // The file lexed above: never taken.
                None => Holding::Told(ToldFrom::of(
                    path,
                    Told::CannotTell(Untellable::FoundLate(path.clone())),
                )),
            },
            // Taken from the bases: the walk finds its `def` and makes its text.
            Looked::Taken(taken) => Holding::Walk(Box::new(held::start(
                path,
                &file,
                held::Anchor::Taken(taken),
                reading,
            ))),
            Looked::Told(told) => Holding::Told(ToldFrom::of(path, told)),
        })
        .collect()
}

/// What the one listing of the spaces of tests ([`list_tests`]) asks of this adapter:
/// the tests of a text, the files the bases of its classes need read first, and its
/// words for a file it could not read. Pure.
#[derive(Debug, Clone, Copy)]
struct PyTexts {
    /// The bounds of one walk.
    bases: WalkBounds,
}

/// A listing of one file whose walk through the bases of its classes is pending.
struct PyListPending {
    path: RelPath,
    index: Arc<Index>,
    lineage: Lineage,
}

impl Unsettle for PyListPending {
    type Answer = Result<FileTests, NonBlank>;

    /// A class whose bases did not settle keeps the maker of its header, with why:
    /// the file is a part.
    fn unsettled(self) -> Self::Answer {
        let lineages = self.lineage.unsettled();
        listed(&self.path, &self.index, &lineages)
    }

    fn own_fetches(&self) -> Option<usize> {
        self.lineage.own_fetches()
    }
}

/// The tests of the file at `path` indexed as `index`, given what the bases of its
/// classes came to. A file that may hold more is a part whose kind is always
/// [`Unseen::Names`]: the one collection of reasons is what may make a test, and no
/// docstring makes one.
fn listed(path: &RelPath, index: &Index, lineages: &Lineages) -> Result<FileTests, NonBlank> {
    let listed = index.tests(lineages);
    let found = listed
        .names
        .iter()
        .map(|segments| match TestName::of(path, segments) {
            Ok(name) => ListedTest::Named(name),
            Err(_) => ListedTest::Unwritable,
        })
        .collect();
    Ok(if listed.makers.is_empty() {
        FileTests::Whole(found)
    } else {
        FileTests::MayHoldMore {
            found,
            why: PartWhy {
                unseen: NonEmptySet::new(Unseen::Names, []),
                said: said(may_hold_more(&listed.makers)),
            },
        }
    })
}

impl TestsOfText for PyTexts {
    type Pending = PyListPending;

    fn tests_of(&self, path: &RelPath, text: &str) -> Step<PyListPending> {
        let tokens = match lex(text) {
            Ok(tokens) => tokens,
            Err(fault) => {
                return Step::Done(Err(said(Untellable::of_lex(path, &fault).to_string())));
            }
        };
        let index = Arc::new(Index::of(&tokens));
        match lineage::start(Arc::clone(&index), path, Reading::V2) {
            Step::Done(lineages) => Step::Done(listed(path, &index, &lineages)),
            Step::Reads { paths, pending } => Step::Reads {
                paths,
                pending: PyListPending {
                    path: path.clone(),
                    index,
                    lineage: pending,
                },
            },
        }
    }

    fn resume(&self, pending: PyListPending, read: Reached) -> Step<PyListPending> {
        let PyListPending {
            path,
            index,
            lineage,
        } = pending;
        match lineage.resume(read) {
            Step::Done(lineages) => Step::Done(listed(&path, &index, &lineages)),
            Step::Reads { paths, pending } => Step::Reads {
                paths,
                pending: PyListPending {
                    path,
                    index,
                    lineage: pending,
                },
            },
        }
    }

    fn unread_why(&self, path: &RelPath, fault: &ReadFault) -> NonBlank {
        said(Untellable::of_fault(path, fault).to_string())
    }

    fn walk_bounds(&self) -> WalkBounds {
        self.bases
    }

    fn item(&self) -> Item {
        Item::Tests
    }
}

#[cfg(test)]
#[path = "py_test_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "py_test_list_tests.rs"]
mod list_tests_of_py;
