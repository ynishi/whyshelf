//! The adapter of the space `js-test`: the tests of a project's JavaScript and
//! TypeScript source, by the file they are in and their titles, read from the
//! source without running any program.
//!
//! | what | what it does | with |
//! |---|---|---|
//! | [`JsTestSpace::resolve`] | reads each file named, by the rules of the space `file`, lexes it once with the lexer of this module, indexes its levels once, and finds each test named in the index; the text of a test call, and what runs with it from the test side of the project, is what is compared | [`file`](mod@file) |
//! | [`JsTestSpace::current`] | the text of a named test now | the same |
//! | `resolve_earlier` | each name read under version 1 of the interpretation, the text of the test call alone, for `judge reinterpret` | the same |
//! | [`presets`] | the preset `js-test`: the space, `compare = "bytes"`, `means = "depends"` | values |
//!
//! ```text
//!   name ──<file>.ts::<title>::…::<title>?── no ──► not a name (why)
//!     │ yes
//!   the file, by the rules of the space `file`
//!     ├─ no file there ──► absent
//!     ├─ a link out of the root, too large, cannot be read, not UTF-8 ──► cannot tell
//!     └─ lexed once (this module's lexer, no recursion), nesting held to MAX_DEPTH
//!          ├─ does not lex, or nests too deep ──► cannot tell
//!          └─ indexed once: the top level, and the body of every `describe` with a
//!             literal title, each scanned once, their calls by title
//!               ├─ found: the test call's tokens, comments left out, and what runs
//!               │  with it from the test side ──► there (its text)
//!               │    └─ a file it holds cannot be read, a load by no literal, past
//!               │       the bound of its walk ──► cannot tell
//!               ├─ not found, and something on the way may make it ──► cannot tell
//!               └─ not found ──► absent
//! ```
//!
//! Resolving runs no program: it reads the file and lexes it. No test runner
//! (`vitest list`, `jest --listTests`, `playwright test --list`) is asked, since
//! running one runs the project's code and its configuration.
//!
//! # The names of the space
//!
//! A name is `<file>::<title>(::<title>)*`:
//!
//! - `<file>` is everything before the first `::` that no `\` escapes: a path of the
//!   space `file` (relative to the root, `/` between parts, no empty, `.` or `..`
//!   part), ending in one of [`EXTENSIONS`] (`.ts`, `.tsx`, `.mts`, `.cts`, `.js`,
//!   `.jsx`, `.mjs`, `.cjs`).
//! - Each title is a non-empty string, the parts being split at each `::` that no
//!   `\` escapes. In a title `\:` stands for `:` and `\\` for `\`; any other `\` is
//!   no name. So a title that holds `::` is written `a\:\:b`, and one that ends in
//!   `:` before the next title `a\:::b`; `a:::b` is the titles `a` and `:b`.
//! - The last title is a test's, the ones before it those of the `describe`s it is
//!   in, outermost first:
//!   `tests/cart.test.ts::Cart::adds an item`.
//!
//! A name holds no control character, so a test whose title holds one (a tab, a line
//! break) cannot be named. Any other text is not a name of the space, and the adapter
//! says so with why.
//!
//! # Positions
//!
//! A name holds no position in a file: it names a test call whole.
//!
//! # Equal names
//!
//! A title is compared with the value of the literal in the source, code point by
//! code point, case included, not normalized; so the spellings of one value name one
//! title (`a:b` and `a\:b`). The path of the file is compared as the space `file`
//! compares one, case included. No name is rewritten into another.
//!
//! # One thing for a name
//!
//! Each `describe` of a title on the way is searched, and two tests of the name on
//! the levels searched are one, their texts joined in the order of the file (finding
//! the test, below).
//!
//! # Prefixes of the names
//!
//! `judge moved --prefix` moves every name under a prefix at once, and this adapter
//! says which names are under it and what each becomes
//! ([`NamePrefixes`]).
//! A prefix is of one of two forms, and a text is of one only:
//!
//! - the parts of the path of a file, when the text has no `::` that no `\` escapes
//!   (`tests/cart.test.ts` is the parts `tests` and `cart.test.ts`; one `/` at its end
//!   is dropped, so `tests/` is `tests`): a name is under it when the parts of its
//!   file's path start with the prefix's;
//! - a file and the first titles of a path in it, `<file>.ts::<title>(::<title>)*`,
//!   each title with its escapes read as in a name (`\:` for `:`, `\\` for `\`): a
//!   name is under it when it is in that file and the titles of its path in it start
//!   with the prefix's. A `/` in a title is a character of it, and no boundary.
//!
//! The same name under `to` is built of the parts as they were written: the parts of
//! `to` as the person typed them, then the rest of the name's as the name has them,
//! each title with the escapes it was written with (`Cart: adds` stays so under a new
//! file, and `a\:\:b` stays so; a title is not written out again, so no escape is
//! added or taken away). Where a part ends is what the grammar of a name found in
//! reading it, and the name built is read back by it. A `to` of the other form than
//! `from`, one that cannot be read, or a name built that is none (a file that is no
//! script, a name too long) or that reads as other parts than were joined (a title of
//! `to` that ends in a `:` no `\` escapes, before the `::` that follows it), makes
//! each name under `from` unbuildable, with why. A `from` of neither form is no prefix
//! of the space's names. The adapter looks for no text in a name.
//!
//! # Reading the file
//!
//! The file is read as the space `file` reads one ([`file`](mod@file)): its path is
//! compared as written, ASCII case included; a symbolic link on it is followed only
//! inside the root; and a file larger than [`MAX_FILE_BYTES`] (the largest file the
//! space `file` reads when it searches for moves) is not read. It is UTF-8, a mark
//! of byte order at its start skipped.
//!
//! It is lexed once, in one loop with no recursion, into a flat list of tokens in
//! which each bracket knows its partner; no expression is parsed, so no nesting of
//! them (a long chain of operators, of arrows, of awaits) can exhaust the stack.
//! The lexer reads:
//!
//! - a hashbang (`#!…`) on the first line, skipped;
//! - white space and line ends (`\n`, `\r`, U+2028, U+2029), which separate tokens;
//! - line comments (`//…`) and block comments (`/*…*/`), dropped;
//! - strings in `'` or `"`, with `\` escaping the next character (a line end, too);
//!   an unescaped line end in one is a fault;
//! - template literals in `` ` ``, with `\` escaping the next character, and
//!   substitutions `${ … }` whose code is lexed as code, nested to any depth up to
//!   the bound: the `}` that closes a substitution resumes the template;
//! - regular expression literals `/…/flags`, with `\` escapes and classes `[…]` (in
//!   which `/` closes nothing), on one line, told from division by the rule below;
//! - numbers (decimal with `.`, `e±`, `_` and `n`; `0x`, `0o`, `0b`);
//! - identifiers and keywords (ASCII letters, digits, `$`, `_`, `\u` escapes, and
//!   every character beyond ASCII that is not white space), and private names
//!   (`#x`);
//! - punctuators, the longest that fits (`>>>=`, `...`, `?.`, `=>`, …); `?.` before
//!   a digit is `?`;
//! - brackets `( )`, `[ ]`, `{ }`, each closed by its own kind;
//! - in a file that may hold JSX (`.tsx`, `.jsx`, `.js`, `.mjs`, `.cjs`; not `.ts`,
//!   `.mts`, `.cts`, where `<T>x` is a cast): an element. A `<` where an operand
//!   starts, before a name or `>`, opens a tag; in a tag, `/` is a punctuator,
//!   strings may span lines and hold no escapes, `{ … }` is code, and `>` ends the
//!   tag. After an opening tag that does not end in `/>` come its children: text up
//!   to the next `<` or `{` is one token (its white space at both ends left out),
//!   `{ … }` is code, `<…>` is a child element, and `</…>` closes the element. A
//!   tag in which a `,` or `extends` comes first is a list of type parameters
//!   (`<T,>(x: T) => x`), and no tag.
//!
//! The brackets, the substitutions of templates and the elements of JSX nest at
//! most [`MAX_DEPTH`] deep. Anything else (a character no token starts with, a
//! string, template, comment, expression or element not closed, a bracket closed by
//! another kind or closing nothing) is a fault, and the file cannot be told.
//!
//! ## A regular expression or a division
//!
//! A `/` that starts no comment starts a regular expression when the token before
//! it (comments do not count) cannot end an operand, and is division (`/` or `/=`)
//! when it can:
//!
//! | the token before `/` | `/` is |
//! |---|---|
//! | none (the start of the file) | a regular expression |
//! | `(`, `[`, `{`, or the `${` that opens a substitution | a regular expression |
//! | a punctuator but `++`, `--` and a postfix `!` (`=`, `,`, `(`, `&&`, `?`, `:`, `=>`, …) | a regular expression |
//! | `++`, `--` | division |
//! | `!` right after an identifier, a literal, `)` or `]`, with no space (`total!`, TypeScript's non-null) | division |
//! | a keyword that is followed by an operand (`return`, `typeof`, `instanceof`, `in`, `new`, `delete`, `void`, `throw`, `case`, `do`, `else`, `yield`, `await`; `of` only in the head of a `for`), not after `.` or `?.` | a regular expression |
//! | any other identifier or keyword (`this`, `x`, `a.return`, `of` elsewhere) | division |
//! | a number, a string, a template, a regular expression | division |
//! | `]` | division |
//! | `)` whose `(` follows `if`, `while`, `for`, `with` (or `for await`) | a regular expression |
//! | any other `)` | division |
//! | `}` whose `{` opens a block | a regular expression |
//! | `}` whose `{` opens an object literal | division |
//! | in a tag of JSX | a punctuator, never a regular expression |
//!
//! A `{` opens a block, not an object literal, when it is the body of a `class`,
//! `interface`, `enum` or `namespace` (the first `{` after the keyword, at its
//! depth), or when the token before it is none, `;`, `{`, `}`, `)`, `=>`, an
//! identifier that is not a keyword followed by an operand, or a literal; after
//! `(`, `[`, `,`, the `${` of a substitution, `]`, any other punctuator (`=`, `:`,
//! `?`, `&&`, …) or a keyword followed by an operand, it opens an object literal.
//!
//! # Finding the test
//!
//! The source is indexed level by level. A level is the top of the file, or the
//! brace body of the callback of a `describe` with a literal title. With it go the
//! blocks of its statements, read as part of the level: the braces after
//! `if (…)`, `for (…)`, `while (…)`, `with (…)`, `switch (…)`, `catch (…)`, `else`,
//! `do`, `try`, `finally`, the `:` of a `case …` or `default` and of a label
//! (`outer: { … }`), a `namespace X.Y`, `module X`, `declare module "x"` or
//! `declare global`, and a block that starts a statement. The body of a function
//! is never part of a level: a `function` on a level is stepped over, its name,
//! type parameters, parameters and return type (`): { done: boolean } {`) with it;
//! nor is an arrow's body, a class's, or an object literal.
//!
//! On a level, a test call is a callee, then its argument list `( … )`:
//!
//! - the callee is one of [`DESCRIBES`] (`describe`, `suite`, `context`,
//!   `xcontext`, `xdescribe`, `fdescribe`) or [`TESTS`] (`it`, `test`, `specify`,
//!   `xspecify`, `xit`, `fit`, `xtest`), not after `.`, `?.`, `function` or
//!   `class`;
//! - followed by any of the members [`MODIFIERS`] (`.only`, `.skip`, `.todo`,
//!   `.concurrent`, `.sequential`), for a test also [`TEST_MODIFIERS`] (`.fails`,
//!   `.failing`, `.fixme`, `.fail`, `.slow`), and `.skipIf(…)` or `.runIf(…)`
//!   applied, in any order: `it.concurrent.only(…)`, `test.skipIf(isCi)(…)`;
//! - Playwright's `test.describe` is a `describe`, with any of
//!   [`PLAYWRIGHT_DESCRIBE_MODIFIERS`] (`.only`, `.skip`, `.fixme`, `.serial`,
//!   `.parallel`): `test.describe.serial.only(…)`;
//! - then a list of type arguments `<…>` may come before the `(`:
//!   `it<Ctx>("title", …)`. One longer than [`MAX_TYPE_ARGUMENTS`] tokens is not
//!   stepped over: the call is not read, and may make a test (below).
//!
//! Its first argument (the tokens up to the first `,` of the list) is its title
//! when it is one string literal, or one template literal with no `${}`, decoded
//! to its value (escapes as JavaScript reads them; a template's line ends as
//! `\n`); any other first argument (a variable, a template with `${}`, a
//! concatenation, a class) is a title that is not literal, as is a literal whose
//! value is no Unicode text (a lone surrogate).
//!
//! A call of Playwright's `test` (the callee `test` itself, not `it` or another
//! alias) with `.skip`, `.fixme`, `.slow` or `.fail` whose first argument is not a
//! literal title is an annotation, and makes nothing, when it has no argument
//! (`test.slow()`), a callback first (`test.skip(({ browserName }) => …)`), or a
//! first argument that is no string or template followed by a literal description
//! and nothing more (`test.skip(isMobile, "why")`). Any other such call, one
//! argument that could be a title (`test.skip(name)`, `it.skip(name)`) among them,
//! is a test whose title is not literal: Vitest's `test.skip(name)` registers one.
//!
//! The children of a `describe` are the calls of the body of its callback: the first
//! argument after the title that is a function (`function (…) { … }`, with a name,
//! `*`, type parameters or a return type) or an arrow (`… => { … }`) whose body is a
//! brace group. Each `describe` of the title on the level is searched (twins under
//! two `if`s, say), and two tests of the name on the levels searched are one, their
//! texts joined by a line end in the order of the file.
//!
//! Each level is scanned once, and its `describe`s and tests are kept by title, so
//! finding many names in one file costs the length of the file once, then the
//! length of each name's way.
//!
//! # What may make a test
//!
//! When a test is not found, the answer is "cannot tell" rather than "absent" if a
//! level searched holds (each looked at only on the levels where the test, or the
//! `describe` sought there, would be):
//!
//! - a call of the role sought (a `describe` on a level where a `describe` is
//!   sought, a test where the test is) whose title is not literal;
//! - a `.each` of that role (`describe.each`, `it.each`, `test.each`);
//! - a `describe` of the title sought whose callback is not a function with a brace
//!   body (`describe('x', makeCases)`);
//! - a call of the role whose type arguments are too long to be stepped over;
//! - a call of another function that starts a statement of the level: a statement
//!   that begins with a name, `[…]` or `(…)`, after `await` or `void` if any, and
//!   is a chain of `.name`, `?.name`, `[…]`, `(…)` and tagged templates holding a
//!   call (`cases.forEach(…)`, `[1, 2].map(…)`, `sharedBehaviour()`), but where the
//!   chain starts with one of [`HARMLESS`] (the hooks `beforeEach`, `afterAll`, …,
//!   and `vi`, `jest`, `expect`, `console`, `require`), or with `test.` and one of
//!   [`PLAYWRIGHT_HARMLESS`] (`test.use`, `test.beforeEach`, `test.setTimeout`,
//!   `test.slow()`, …) or `test.describe.configure`, which make no test.
//!
//! A statement starts at the start of the level or of a block, after `;`, `}`,
//! `else`, `do`, the `)` of the head of `if`, `for`, `while` or `with`, the `:` of a
//! case or a label, and after a line end that follows a token that can end an
//! operand (the rule that inserts `;`). A call inside an expression
//! (`const server = setupServer()`), inside a test's body, a hook's, or a helper
//! function's, does not count: a helper that makes tests is seen where it is called
//! on the level, not where it is defined.
//!
//! The reason names the first [`SHOWN`] that may make the test, in the order of the
//! way, each with its line and column, and how many more there are: every call or
//! title seen is one, and each is counted once.
//!
//! So where a level on the way calls a helper or has a title that is not literal, a
//! test removed (or renamed) reads as "cannot tell", not as gone: an approval of it
//! stays fresh, with a notice that it cannot be told.
//!
//! # What is compared
//!
//! The text of a test is the text of its call, then what runs with it from the test
//! side of the project (below). This is version 2 of the interpretation of the
//! space; version 1, the text of the call alone, is kept, so that `judge reinterpret`
//! reads a pin made under it as it was made.
//!
//! The text of a call is the test call's own tokens, from its callee to the `)`
//! that closes its arguments (`test.skipIf(a)("t", () => { … })` whole), each as the
//! source writes it, comments left out, one space between two tokens: the contents
//! of strings, templates and regular expressions are kept exactly. A line end
//! between two tokens is kept, as a line end in place of the space, where it
//! changes what the code does (where JavaScript inserts `;` whatever comes next):
//! after `return`, `throw`, `break`, `continue`, `yield` and `async`, and before
//! `++` and `--`. Elsewhere a line end is white space: an edit that only breaks a
//! line or joins two (a formatter's) makes nothing stale. Twins, two tests of the
//! name, are one: the texts of their calls joined by a line end, in the order of the
//! file.
//!
//! ## What runs with a test
//!
//! Beyond its call, a test holds, by units (a test call, a `describe` call, a file),
//! what runs with it from the test side of the project:
//!
//! - **The context of its own file**: every token of the file but the test calls
//!   (its own and every other, each with the `;` after it) and the `describe` calls
//!   off its way (each whole, with its `;`). Its way is the `describe`s around its
//!   call, and, for twins, around each of them: a `describe` of the same title in
//!   which it is not found is off it. So it holds the `import`s, helpers, constants,
//!   hooks (`beforeEach`, `afterAll`, …) and `vi.mock` / `jest.mock` of the top of the
//!   file, and the head, the hooks and the statements of each `describe` on its way; a
//!   hook of a `describe` off its way does not run with it, and is cut with it.
//! - **What the text held loads, by a literal specifier** (`import … from '<s>'`,
//!   `import '<s>'`, `export … from '<s>'`, `require('<s>')`, `import('<s>')`),
//!   read in the text of its call and in the context held. A specifier that does not
//!   start with `./` or `../` names a package: outside the project, nothing of it is
//!   held. A relative one is looked for as written; then, when it ends in a
//!   JavaScript ending, under each TypeScript ending a runner may load in its place,
//!   in this order: `.ts` and `.tsx` for `.js`, `.tsx` and `.ts` for `.jsx`, `.mts`
//!   for `.mjs`, `.cts` for `.cjs` (an ending in capitals, or a name that is an ending
//!   alone, has none). These substitutes are looked for whether or not the path as
//!   written holds a file, and every file there of them and of the path as written is
//!   one it loads: which of them runs is for the configuration of the runner to
//!   choose, and that is not read. A declaration file (`.d.ts`) is no substitute, and is found
//!   only where the specifier names it so (`./x.d.js` finds `x.d.ts`). When none of
//!   them holds a file, it is looked for with each ending of [`EXTENSIONS`] added in
//!   that order, then with `/index` and each of them; the first file there is the one
//!   it loads. When a file found is of the test side, it is held:
//!   - a file of one of [`EXTENSIONS`] by its context (every token but its test calls
//!     and its `describe` calls), and what that loads in turn, each file once;
//!   - any other file (`.json`, `.svg`, …) by the sha256 of its bytes;
//!   - when no file is there, the path as written, by its absence: a test that
//!     imports a file not there is broken, and a file put there later changes its
//!     text.
//!
//!   A file of the code a test tries, not of the test side, is not held, whether or
//!   not it is there; a specifier none of whose paths is of the test side is not
//!   read.
//!
//!   A `require(…)` or `import(…)` whose argument is no literal loads a module by a
//!   name that is not a literal, and the test cannot be told; unless it defines a
//!   method or declares a signature of that name, which loads nothing. Which of the
//!   two it is, is read from the list it is in. A list of statements (the top of the
//!   file, a block, the body of a function, a method or a constructor, a class's
//!   `static { … }`) and an expression (`( … )`, `[ … ]`, `${ … }`) hold no member:
//!   there it is a call, but where its `)` is followed by a `{` on the same line,
//!   which is a method. In any other list (the body of a class, an interface or an
//!   enum, an object literal, an object type, braces the tokens do not settle) its
//!   `)` followed by a `{` is a method; followed by a `:`, there and in the body of
//!   a function (an object type after an arrow in a type), a signature when the name
//!   begins a member: after `{`, `}`, `;`, `,`, a modifier of a member (`static`,
//!   `async`, `get`, …) or a `*` after one of those, after the end of a decorator
//!   (`@bound`, `@a.b`, `@Dec(…)`), or after a line end that ends a statement
//!   (`a: string` / `require(id: string): any`). Any other `:` follows a call
//!   (`c ? require(x) : y`, `case a, require(x):`). What a `{` opens is read once,
//!   in this order: the body of a `class`, `interface` or `enum`, found from its
//!   keyword over its name, its type parameters and its heritage clause
//!   (`extends mixin(A)`); a block of a statement, as a level reads one (below), but
//!   after a `}` only when that `}` closes a block, and a class's `static { … }`;
//!   the body of a function, after any other `)`, after `=>`, or after the return
//!   type of a signature (`): Promise<void> {`, `): Promise<Map<K, V>> {`, `): T` /
//!   `{`; a `{` after another punctuator belongs to the type), whose wait for its
//!   body ends at a `;`, a `,` or a `=>` of its list, at a line end before a name
//!   that ends a statement or follows the `>`, `>>` or `>>>` that closes a list of
//!   type arguments, and at the close of its list; anything else.
//! - **The manual mock of a module mocked**: for a literal `jest.mock('<s>')` or
//!   `vi.mock('<s>')` of a relative specifier, the file it finds (or the path as
//!   written), and in the directory `__mocks__` beside it the first of its name
//!   without its last extension with `.js`, `.mjs`, `.cjs`, `.jsx`, `.ts` or `.tsx`,
//!   held by its context (Jest's manual mock of a module of the project). The paths
//!   of the module mocked are read to find where its mock is, code tried among them,
//!   and count against the bound of the walk; the module itself is held only as any
//!   other module is.
//!
//! A file is of the test side when its name is `conftest.py`; when its name without
//! its last extension, cut into words at `.`, `-`, `_` and where a small letter is
//! followed by a capital, has the word `test`, `tests`, `testing` or `spec`, in any
//! case (`cart.test.ts`, `cart.spec.js`, `test-utils.ts`, `testUtils.js`,
//! `setupTests.ts`; not `latest.ts`); when a directory on its path is `test`,
//! `tests`, `testing`, `spec`, `__tests__`, `__mocks__` or `fixtures`; or when it is
//! the test's own file. No setting of a runner is read.
//!
//! When it holds nothing beyond its call, the text of a test is the text of its call
//! alone, as under version 1. Else it is a run of frames, each cut by the lengths it
//! carries, so that no text and no path can make two runs read alike:
//!
//! ```text
//!   #@ <bytes of the path> <bytes of the text> <path>\n<text>    the tokens held of a file
//!   #= <bytes of the path> <path> <64 hex>\n                      a file by the sha256 of its bytes
//!   #! <bytes of the path> <path>\n                               no file there
//! ```
//!
//! The text of its call comes first (its own file), then the context of its own file,
//! then each other file in the order of the bytes of its path. A file of which no
//! token is held has no frame (so a file whose every token is a test has none). The
//! tokens held of one file are printed as one run, by the rule of the text of a call,
//! each token after the token printed before it: two parts held apart are joined as
//! two tokens of one part are, never run together. The text depends on what is held
//! alone, never on the order the walk reached it in.
//!
//! So an edit of white space or comments, or of another test, makes nothing stale;
//! any other edit of the call (its title, its modifiers, its body) does, and so does
//! an edit of a helper, a hook, an `import` or a constant of its file outside the
//! tests, of a `describe` on its way, or of a file of the test side it loads. The
//! text is what [`ArtifactReading::of_bytes`] hashes, so every comparison works over
//! it:
//!
//! - `bytes` (the preset `js-test`): every token.
//! - `lines`: the lines of the text (the line ends kept above, and those inside a
//!   template), so it tells what `bytes` tells, under another hash.
//! - `presence`: only that the test is there.
//!
//! There is no address: the text is made, not stored, so nothing is read back. Each
//! file is read up to [`MAX_FILE_BYTES`] and lexed to [`MAX_DEPTH`] (reading the
//! file, above). The walk of what one test holds asks for at most 128 paths, a path
//! that holds no file counted, and uses at most 16 MiB of the files there; a file
//! another test's walk read before is counted again, so what one test holds does not
//! depend on what else is asked.
//!
//! # What it costs
//!
//! A token is 12 bytes, and a file of `n` bytes has at most `n` tokens (one a byte,
//! as in `f();f();…`), so lexing holds the file and at most `12 n` bytes of tokens,
//! and up to half as much again while the list of tokens grows. A level holds its
//! calls by title and no more than [`SHOWN`] of what may make a test, with a count.
//! Measured (`whyshelf check`, built for release, the most resident memory) on a
//! file of 16 MiB, the largest a reading takes: 296 MB for `f();` repeated (18
//! times the file), 293 MB for `{}` repeated, 193 MB for `x` on 8 Mi lines.
//!
//! What a test holds costs more, and is not measured yet:
//!
//! - The file of tests is lexed and indexed once, for all the tests of that file that
//!   are asked, and what is cut of it is made once for each way. A file a test holds
//!   is lexed and indexed
//!   again by the walk of each test that holds it: a module of the test side held by a
//!   hundred tests is lexed a hundred times in one ask.
//! - The walk of one test may lex, and keep until its text is printed, up to the
//!   bound of the bytes it holds (16 MiB of other files) besides its own file.
//! - The reader of one ask keeps the bytes of each file a walk fetched until the ask
//!   ends, so that each is read once for the ask.
//! - Where a text held has a `require(…)` or `import(…)` of no literal, the list it
//!   is in is found by one more pass over the tokens of its file, up to the last such
//!   name: a frame for each bracket open (no more than [`MAX_DEPTH`]), and the body of
//!   each `class`, `interface` or `enum` looked for once, from its keyword, each
//!   token of their heads read for one keyword at most, and a list of type arguments
//!   in them read for at most [`MAX_TYPE_ARGUMENTS`] tokens.
//!
//! # The answers
//!
//! | answer | when |
//! |---|---|
//! | there | the test is found, with its text |
//! | absent | no file is there; or it is scanned, and has no `describe` or test of the titles on the way, and nothing on the way may make one |
//! | cannot tell | a symbolic link on the path leaves the root or is broken; the file cannot be read, is too large, is not UTF-8, does not lex, or nests too deep; the test is not found, and something on the way may make it; or the test is found, and a file it holds cannot be read (as its own file cannot), a `require(…)` or `import(…)` of what it holds names its module by no literal, or what it holds is past the bound of its walk |
//! | not a name | the text is not of the grammar above |
//!
//! # Where it reads
//!
//! The files under the root of the project, by the rules of the space `file`
//! (through a symbolic link only while it stays inside the root): the file a name
//! names, and the files of the test side a test found holds. It declares no build
//! directory, and runs no program.
//!
//! # What it stands on
//!
//! The file of tests a name names, and the files of the test side a test found
//! holds, read by the rules of the space `file`: sources, read as they are. It reads
//! nothing derived from them, so there is nothing to hold against them.
//!
//! # Where a name lives
//!
//! A test lives, whole ([`Placement::Only`]), in the files its own file (the file
//! its name writes before `::`) and each file whose tokens or bytes it holds are read
//! from, each as the space `file` places that path: the path as written when no link
//! is on it, there or not (a test that is not there lives where its own file would
//! be); with links inside the root on its way, each link entry and the name they lead
//! to. A file held by its absence is no place of it. A link that leaves the root or
//! is broken, a kind of file that cannot be told, and a text that is not of the
//! grammar (by the grammar alone, with nothing read) place it nowhere
//! ([`Placement::Unplaced`]), with the reason `resolve` gives; so does any of the
//! files it holds that the space `file` places nowhere.
//!
//! # Known limits
//!
//! - An edit of a helper, an `import` or a statement of a file of tests, outside its
//!   tests, makes every test of the file that holds it stale, as `rust-test` does.
//! - What another test, a `describe` off the way, or the body of either runs when the
//!   file is loaded is not held: a test that leans on what they change in the state
//!   of the module does not see an edit of them.
//! - The test side is a rule of names: a helper of the tests under no such name is
//!   not held, and code tried that is under one is held.
//! - No setting of a runner is read: the `setupFiles`, `setupFilesAfterEach` and
//!   `globalSetup` of Jest or Vitest. A helper imported through an alias of the
//!   compiler or of the runner (the `paths` or `baseUrl` of `tsconfig.json`,
//!   Vitest's `resolve.alias`, Jest's `moduleNameMapper`) is read as a package, and
//!   not held (#308).
//! - A specifier with a JavaScript ending asks for its TypeScript substitutes too,
//!   also when its file is there: one that ends in `.js` or `.jsx` uses three paths
//!   of the bound of the walk, and one in `.mjs` or `.cjs` two, where it used one.
//!   One whose file is not there but a substitute is uses three or two where it used
//!   seventeen; one that finds none of them uses two or one more than before.
//! - Where the path as written holds no file and a substitute is found, the path as
//!   written with an ending added (a file named with both endings, `h.js.ts`) is not
//!   looked for.
//! - A package, the files of `node_modules`, and the manual mocks of a package are
//!   not held. Nor is anything a relative specifier names that leaves the root of the
//!   project or names no path of it: it is not read. A module loaded by another call
//!   than those above (`jest.requireActual`, `vi.importActual`, `require.resolve`) is
//!   not followed.
//! - A file of the test side that a relative specifier names and that is not there is
//!   held by its absence: a file made by a build and not tracked, imported by a
//!   relative path, gives the test another text where it is not there (a commit read
//!   by `impact --base`, say). Commit such a file, or load it otherwise.
//! - A file the space does not lex is held by its bytes whole: an edit of any of it
//!   makes the test stale, though the test reads a part.
//! - Whether a `require(…)` or `import(…)` of no literal is a call or a definition is
//!   read from the tokens, not parsed (What runs with a test, above). A signature
//!   after a line that ends in `>` with no `;` (`items: Array<string>` /
//!   `require(id: string): any`) is read as a call, so the test cannot be told: put a
//!   `;` after that line. Some bodies of functions are read as objects, so a load of
//!   no literal there followed by a block on the next line is read as a method and
//!   missed: the body of a method whose return type is a type predicate with an
//!   object type (`): x is { a: 1 } {`, the object taken for the body; a function's
//!   body in a list of statements is a block of it); the body of a function or a
//!   method whose return type ends in an arrow's type (`): () => void {`), or is
//!   broken after a name that ends an operand (`): x is` / `Foo {`, where the line
//!   end ends the signature); and a block after the `}` of an object literal
//!   (`const o = {}` / `{`). Name such a module by a literal.
//! - A `lines` comparison reads the frames as lines too. No line end follows the text
//!   of a `#@` frame, so the header of the frame after it goes on the last line of
//!   that text; the header of the first frame, of a frame after a `#=` or `#!` frame,
//!   and the whole of each `#=` and `#!` frame start a line. An `ignore` of `#` drops
//!   those lines: the first header, each `#=` and `#!` frame (so a file held by its
//!   bytes or its absence is no longer compared), and each header that starts a line;
//!   a header that goes on a line of text is compared with that line, or dropped with
//!   it when the line is ignored.
//! - Titles are read only as literals: a test whose title is a variable, a
//!   template with `${}`, or comes from `.each`, cannot be named; when one is on the
//!   way, a test not found cannot be told.
//! - Tests a helper makes are not followed into the helper: a test not found where
//!   a helper is called on the way cannot be told. A helper called inside an
//!   expression (`const t = makeTests()`) or after `export default` is not seen,
//!   and a test it makes reads as absent; so does one made by a callee this adapter
//!   does not know (`test.extend`'s result, say) when it is not called where a
//!   statement starts.
//! - The file is lexed, not parsed: one that lexes but is no valid program is read
//!   as far as its calls can be told. A `/` after the `}` of a function expression
//!   (`f = function () {} / 2`) is read as a regular expression. In JSX, the white
//!   space inside a text (not at its ends) is kept as written, so re-indenting a
//!   text of several lines makes the call that holds it stale. In a file that may
//!   hold JSX, a generic function type after an operator (`type F = <T>(x: T) =>
//!   T`) is read as a tag, and the file may not lex (cannot tell).
//! - A list of type arguments longer than [`MAX_TYPE_ARGUMENTS`] tokens before the
//!   `(` of a test call is not stepped over: the call is not read, and a test not
//!   found where one is on the way cannot be told.
//! - The file is read whether or not the runner runs it: a test in a file no
//!   configuration includes, or under a condition never met, reads as there.
//! - Moves are not suggested: the adapter names [`CannotSuggest`].
//! - Names are not listed: the adapter names [`CannotList`].
//! - No word of the macros a project vouches for is read: the adapter names
//!   [`VouchesNothing`].

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use whyshelf_core::app::shelf::{
    Answers, CannotList, CannotSuggest, NamePlaces, NamePrefixes, NoReadBack, Side, SpaceAdapter,
    SpaceEarlier, VouchesNothing,
};
use whyshelf_core::domain::error::ValueError;
use whyshelf_core::domain::location::RelPath;
use whyshelf_core::domain::nonempty::{NonBlank, NonEmptySet, NonEmptyVec};
use whyshelf_core::domain::shelf::artifact::{
    ArtifactName, ArtifactReading, Comparison, InterpretationVersion, PrefixMove, SpaceAsks,
    SpacePrefixes, SpaceReadings, SpaceRenamed, Vouched,
};
use whyshelf_core::domain::shelf::placement::Placement;
use whyshelf_core::domain::shelf::schema::{BuiltinPresets, PresetName, PresetValues, Propagation};
use whyshelf_core::domain::shelf::store::Noticed;

use super::super::state::ProjectTree;
use super::super::state::StateError;
use super::super::state::files::FileStates;
use super::Spelled;
use super::file::{self, Bounded};
use super::names::{EscapeProblem, split_parts, unescape_part};
use super::test_held::{TokenRange, hold};
use super::test_listing::{Settled, Sources, Step};

mod held;
mod specifier;

/// The name of the space this adapter resolves names in.
pub const JS_TEST_SPACE: &str = "js-test";

/// The name of the preset this adapter offers.
pub const JS_TEST_PRESET: &str = "js-test";

/// The version of what this space extracts of a name before a comparison makes a
/// hash of it: raised when that changes (the golden test of this module fixes it).
/// Version 1 was the text of a test call; version 2 is that and what runs with the
/// test from the test side of the project (the module page, "What is compared").
const INTERPRETATION: InterpretationVersion = match InterpretationVersion::new(2) {
    Some(version) => version,
    // Two is a version: never taken.
    None => InterpretationVersion::FIRST,
};

/// The earlier version of the interpretation this space keeps, so that `judge
/// reinterpret` reads a pin made under it as it was made: the text of a test call
/// alone, read by the same finder with nothing held ([`Holding::Own`]).
const EARLIER: InterpretationVersion = InterpretationVersion::FIRST;

/// Whether the text of a test found holds what runs with it: the one difference of
/// the versions of the interpretation this space reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Holding {
    /// The text of its call alone: version 1, which [`EARLIER`] keeps.
    Own,
    /// The text of its call, then what runs with it: version 2, the current one.
    Reached,
}

/// The most bytes of a file read: the largest file the space `file` reads when it
/// searches for moves ([`ScanLimits::file_bytes`](super::file::ScanLimits::file_bytes));
/// a larger one cannot be told.
pub const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;

/// The deepest nesting of brackets, substitutions of templates and elements of JSX
/// a file is lexed with; a deeper one cannot be told. Nothing recurses on the
/// nesting, so the bound is not for the stack but for the reader: code people
/// write nests far less, and a file that nests deeper is more likely made than
/// written.
pub const MAX_DEPTH: usize = 128;

/// The most tokens (a group being one) of a list of type arguments stepped over
/// between a test call's callee and its `(`: a longer one is no test call. The
/// bound keeps a file of many `<` from costing the square of its length.
pub const MAX_TYPE_ARGUMENTS: usize = 256;

/// How many of what may make a test a reason names; the rest are counted.
pub const SHOWN: usize = 5;

/// The endings of the path of a file a name may name.
pub const EXTENSIONS: &[&str] = &[".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs"];

/// The endings of the files that may not hold JSX: TypeScript's, where `<T>x` is a
/// cast.
const NO_JSX: &[&str] = &[".ts", ".mts", ".cts"];

/// The callees of a `describe`: its aliases in Mocha, Jasmine and Jest.
pub const DESCRIBES: &[&str] = &[
    "describe",
    "suite",
    "context",
    "xcontext",
    "xdescribe",
    "fdescribe",
];

/// The callees of a test: its aliases in Mocha, Jasmine and Jest.
pub const TESTS: &[&str] = &["it", "test", "specify", "xspecify", "xit", "fit", "xtest"];

/// The members a test call's callee may have, which change how the test or the
/// `describe` runs and not what it is.
pub const MODIFIERS: &[&str] = &["only", "skip", "todo", "concurrent", "sequential"];

/// The members a test's callee may have beyond [`MODIFIERS`]: Vitest's `fails`,
/// Jest's `failing`, and Playwright's `fixme`, `fail` and `slow`.
pub const TEST_MODIFIERS: &[&str] = &["fails", "failing", "fixme", "fail", "slow"];

/// The members Playwright's `test.describe` may have.
pub const PLAYWRIGHT_DESCRIBE_MODIFIERS: &[&str] = &["only", "skip", "fixme", "serial", "parallel"];

/// The members of `test` that, called where a statement starts, make no test in
/// Playwright: its hooks, its settings, and its annotations.
pub const PLAYWRIGHT_HARMLESS: &[&str] = &[
    "use",
    "beforeEach",
    "afterEach",
    "beforeAll",
    "afterAll",
    "setTimeout",
    "slow",
    "fixme",
    "skip",
    "fail",
    "info",
];

/// The members that, on a test call with a title that is not literal, may make it
/// an annotation of Playwright.
const ANNOTATIONS: &[&str] = &["skip", "fixme", "slow", "fail"];

/// The first names of the calls that start a statement of a level and make no test:
/// the hooks of the runners, their objects of mocks and assertions, and loading a
/// module.
pub const HARMLESS: &[&str] = &[
    "beforeEach",
    "afterEach",
    "beforeAll",
    "afterAll",
    "before",
    "after",
    "setup",
    "teardown",
    "suiteSetup",
    "suiteTeardown",
    "vi",
    "jest",
    "expect",
    "console",
    "require",
];

/// The keywords after which an operand starts: a `/` after one starts a regular
/// expression, and a `{` an object literal (`of` only in the head of a `for`).
const OPERAND_KEYWORDS: &[&str] = &[
    "return",
    "typeof",
    "instanceof",
    "in",
    "of",
    "new",
    "delete",
    "void",
    "throw",
    "case",
    "yield",
    "await",
];

/// The keywords after which a line end ends the statement whatever comes next.
const RESTRICTED: &[&str] = &["return", "throw", "break", "continue", "yield", "async"];

/// The keywords whose first `{` (at their depth) is a body, a block.
const BODY_KEYWORDS: &[&str] = &["class", "interface", "enum", "namespace"];

/// The keywords whose body is a list of members, found by `Lexed::body_of`.
const CLASS_KEYWORDS: &[&str] = &["class", "interface", "enum"];

/// The words that are never the first name of a call of a helper (a statement that
/// starts with one is no call: `if (…)`, `import(…)`, `new X()`).
const KEYWORDS: &[&str] = &[
    "async",
    "await",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "declare",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "if",
    "import",
    "in",
    "instanceof",
    "interface",
    "let",
    "namespace",
    "new",
    "null",
    "return",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "type",
    "typeof",
    "var",
    "void",
    "while",
    "with",
    "yield",
];

/// The presets this adapter offers: one, [`JS_TEST_PRESET`], for a link to the tests
/// that show a document holds, that stands on each token of them
/// (`space` [`JS_TEST_SPACE`], `compare = "bytes"`, `means = "depends"`): an edit of
/// a test makes the approvals that name it stale, one of another test in the file
/// does not, and a test that goes away breaks them.
pub fn presets() -> BuiltinPresets {
    let values = PresetValues {
        space: Some(JS_TEST_SPACE.to_owned()),
        compare: Some("bytes".to_owned()),
        ignore: None,
        means: Some(Propagation::Depends),
    };
    match PresetName::new(JS_TEST_PRESET) {
        Ok(name) => BuiltinPresets::from([(name, values)]),
        // Not a name: no preset. The test of this module holds it to be one.
        Err(_) => BuiltinPresets::new(),
    }
}

/// Why the tests could not be resolved.
#[derive(Debug, thiserror::Error)]
pub enum JsTestError {
    /// The domain refused a reason this adapter gave (a bug if it ever happens: the
    /// reason is never blank).
    #[error("the domain refused a reason of the adapter")]
    Reason(#[source] ValueError),
    /// The state of the project could not be read at the side asked.
    #[error(transparent)]
    State(#[from] StateError),
}

/// The space [`JS_TEST_SPACE`]: it answers a move of a prefix, cannot suggest where
/// a test moved, keeps nothing by address, lists no names, says where a test lives
/// (the files its text is read from), and keeps version 1 of its interpretation.
impl SpaceAdapter for JsTestSpace {
    type Error = JsTestError;
    type Prefixes = Answers;
    type Suggest = CannotSuggest;
    type ReadBack = NoReadBack;
    type List = CannotList;
    type Places = Answers;
    type Earlier = Answers;
    type Vouch = VouchesNothing;

    fn space(&self) -> &str {
        JS_TEST_SPACE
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
    ) -> Result<Noticed<SpaceReadings>, JsTestError> {
        self.resolve_at(side, asks, Holding::Reached)
            .await
            .map(Noticed::quiet)
    }

    async fn current(
        &self,
        side: Side,
        name: &ArtifactName,
        _: &Vouched,
    ) -> Result<Option<Vec<u8>>, JsTestError> {
        self.current_at(side, name, Holding::Reached).await
    }
}

/// Version 1 of the interpretation, the text of a test call alone, is kept: the same
/// finder, with nothing held.
impl SpaceEarlier for JsTestSpace {
    fn earlier(&self) -> NonEmptySet<InterpretationVersion> {
        NonEmptySet::new(EARLIER, [])
    }

    /// Under version 1, each name as `resolve` answered it before version 2: the
    /// text of its call alone. A version it does not keep (the dispatch asks none)
    /// cannot tell, each name.
    async fn resolve_earlier(
        &self,
        version: InterpretationVersion,
        side: Side,
        asks: &SpaceAsks,
        _: &Vouched,
    ) -> Result<Noticed<SpaceReadings>, JsTestError> {
        if version != EARLIER {
            self.state.reads(side)?;
            let why = reason(format!(
                "the space {JS_TEST_SPACE} keeps version {} of its interpretation and no other earlier one, so it cannot read version {}",
                EARLIER.get(),
                version.get()
            ))?;
            let mut readings = SpaceReadings::new();
            for name in asks.keys() {
                readings.insert(name.clone(), ArtifactReading::cannot_tell(why.clone()));
            }
            return Ok(Noticed::quiet(readings));
        }
        self.resolve_at(side, asks, Holding::Own)
            .await
            .map(Noticed::quiet)
    }
}

impl NamePrefixes for JsTestSpace {
    fn renamed(
        &self,
        names: &BTreeSet<ArtifactName>,
        of: &PrefixMove,
    ) -> Result<(SpacePrefixes, SpaceRenamed), JsTestError> {
        renamed(names, of).map_err(JsTestError::Reason)
    }
}

impl NamePlaces for JsTestSpace {
    /// A test lives, whole, in the files of its own file and of each file whose
    /// tokens or bytes it holds: the module page, "Where a name lives".
    async fn places(
        &self,
        side: Side,
        names: &BTreeSet<ArtifactName>,
    ) -> Result<BTreeMap<ArtifactName, Placement>, JsTestError> {
        self.state.reads(side)?;
        let mut placed = BTreeMap::new();
        let mut by_file: BTreeMap<RelPath, Vec<(&ArtifactName, Wanted)>> = BTreeMap::new();
        for name in names {
            match TestName::parse(name.as_str()) {
                Ok(test) => by_file
                    .entry(test.file)
                    .or_default()
                    .push((name, test.wanted)),
                Err(why) => {
                    placed.insert(name.clone(), Placement::Unplaced(reason(why.reason())?));
                }
            }
        }
        // One reader for the ask: a file the walks of two tests reach is read once.
        let mut sources = Sources::for_ask(&self.state, side, self.max_file);
        for (path, tests) in by_file {
            let wanted: Vec<Wanted> = tests.iter().map(|(_, w)| w.clone()).collect();
            let told = self
                .read_in(&mut sources, side, &path, wanted, Holding::Reached)
                .await;
            for ((name, _), told) in tests.into_iter().zip(told) {
                let placement = self.placed(side, &path, &told.files).await?;
                placed.insert(name.clone(), placement);
            }
        }
        Ok(placed)
    }
}

/// Why a text is no name of the space.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
enum NotAName {
    #[error("no `::` follows the path of the file, so no test is named")]
    NoTitle,
    #[error(
        "the path `{0}` does not end in `.ts`, `.tsx`, `.mts`, `.cts`, `.js`, `.jsx`, `.mjs` or `.cjs`"
    )]
    NotScript(String),
    #[error("`{path}` is no path under the root of the project: {why}")]
    NoPath { path: String, why: String },
    #[error("a title between `::` is empty")]
    EmptyTitle,
    #[error("a title holds `{0}`, and only `\\:` and `\\\\` are escapes in a title")]
    BadEscape(String),
}

impl NotAName {
    /// The reason a reading gives.
    fn reason(&self) -> String {
        format!("no test name (`<file>.ts::<describe>::…::<test>`): {self}")
    }
}

impl From<EscapeProblem> for NotAName {
    /// A title that is empty, or that holds an escape no name has.
    fn from(problem: EscapeProblem) -> Self {
        match problem {
            EscapeProblem::Empty => Self::EmptyTitle,
            EscapeProblem::BadEscape(escape) => Self::BadEscape(escape),
        }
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
    #[error("{0} is not UTF-8, so it is no JavaScript or TypeScript source")]
    NotUtf8(RelPath),
    #[error("{path} does not lex as JavaScript or TypeScript: {fault}{at}")]
    Lex {
        path: RelPath,
        fault: LexFault,
        at: Place,
    },
    #[error(
        "{path} nests brackets, substitutions of templates or elements deeper than {max}, and is not read further"
    )]
    TooDeep { path: RelPath, max: usize },
    #[error(
        "{path} has no such test as written, but these may make one, and no program is run: {by}"
    )]
    MayBeMade { path: RelPath, by: String },
    #[error("the reading of {path} stopped: {why}")]
    Stopped { path: RelPath, why: String },
    #[error("{path}, which the test holds, cannot be read: {why}")]
    Held { path: RelPath, why: String },
    #[error(
        "the walk of what the test holds goes past {path}: past the most files, or bytes of them, the walk of one test reads, so what it holds cannot be told"
    )]
    HeldPastBound { path: RelPath },
    #[error(
        "{path} loads a module by a name that is not a literal (at {at}), so what the test holds cannot be told"
    )]
    Dynamic { path: RelPath, at: String },
}

/// A line and a column (in characters) of a file, from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Place {
    line: usize,
    column: usize,
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, " (at line {}, column {})", self.line, self.column)
    }
}

/// The tests of the JavaScript and TypeScript source of a project.
#[derive(Debug, Clone)]
pub struct JsTestSpace {
    /// The tree of the project the files are read from.
    state: ProjectTree,
    /// The most bytes of a file read.
    max_file: u64,
}

impl JsTestSpace {
    /// The tests in the files under `root`, read at one side (the root as it is).
    pub fn new(root: PathBuf) -> Self {
        Self::on(ProjectTree::files(FileStates::new(root)))
    }

    /// The tests in the files of the project `state` reads.
    pub fn on(state: ProjectTree) -> Self {
        Self {
            state,
            max_file: MAX_FILE_BYTES,
        }
    }

    /// For each name, as the project is ([`Side::After`]): not a name, the hash of the
    /// test's text under each comparison asked, absent, or cannot tell (with why).
    /// Every name asked about has an answer; each file of tests is read, lexed and
    /// indexed once, and each file a test holds is read once for the ask.
    pub async fn resolve(&self, asks: &SpaceAsks) -> Result<SpaceReadings, JsTestError> {
        self.resolve_at(Side::After, asks, Holding::Reached).await
    }

    /// The text of a test as the project is ([`Side::After`], what is compared), or
    /// none when the name is none, or the test is not there or cannot be told.
    pub async fn current(&self, name: &ArtifactName) -> Result<Option<Vec<u8>>, JsTestError> {
        self.current_at(Side::After, name, Holding::Reached).await
    }

    /// [`resolve`](Self::resolve), at `side`, under the version `holding` says.
    async fn resolve_at(
        &self,
        side: Side,
        asks: &SpaceAsks,
        holding: Holding,
    ) -> Result<SpaceReadings, JsTestError> {
        self.state.reads(side)?;
        // One reader for the ask: a file the walks of two tests reach is read once.
        let mut sources = Sources::for_ask(&self.state, side, self.max_file);
        let mut readings = SpaceReadings::new();
        let mut by_file: BTreeMap<RelPath, Vec<Asked<'_>>> = BTreeMap::new();
        for (name, comparisons) in asks {
            match TestName::parse(name.as_str()) {
                Ok(test) => {
                    by_file
                        .entry(test.file.clone())
                        .or_default()
                        .push((name, comparisons, test))
                }
                Err(why) => {
                    readings.insert(
                        name.clone(),
                        ArtifactReading::not_a_name(reason(why.reason())?),
                    );
                }
            }
        }
        for (path, tests) in by_file {
            let wanted: Vec<Wanted> = tests.iter().map(|(_, _, t)| t.wanted.clone()).collect();
            let found: Vec<Found> = self
                .read_in(&mut sources, side, &path, wanted, holding)
                .await
                .into_iter()
                .map(|told| told.found)
                .collect();
            // The texts may be as large as the file: large ones are hashed on a
            // blocking thread.
            let asked: Vec<BTreeSet<Comparison>> =
                tests.iter().map(|(_, c, _)| (*c).clone()).collect();
            let len = found
                .iter()
                .map(|found| match found {
                    Found::Text(text) => text.len(),
                    Found::Absent | Found::CannotTell(_) => 0,
                })
                .sum();
            let told = super::on_blocking(len, move || {
                found
                    .into_iter()
                    .zip(asked)
                    .map(|(found, asked)| {
                        Ok(match found {
                            Found::Text(text) => {
                                ArtifactReading::of_bytes(text.as_bytes(), &asked, None)
                            }
                            Found::Absent => ArtifactReading::absent(),
                            Found::CannotTell(why) => {
                                ArtifactReading::cannot_tell(reason(why.to_string())?)
                            }
                        })
                    })
                    .collect::<Result<Vec<_>, JsTestError>>()
            })
            .await;
            let told = match told {
                Ok(told) => told?,
                Err(why) => {
                    let why = Untellable::Stopped {
                        path: path.clone(),
                        why,
                    };
                    vec![ArtifactReading::cannot_tell(reason(why.to_string())?); tests.len()]
                }
            };
            for ((name, _, _), reading) in tests.into_iter().zip(told) {
                readings.insert(name.clone(), reading);
            }
        }
        Ok(readings)
    }

    /// [`current`](Self::current), at `side`, under the version `holding` says.
    async fn current_at(
        &self,
        side: Side,
        name: &ArtifactName,
        holding: Holding,
    ) -> Result<Option<Vec<u8>>, JsTestError> {
        self.state.reads(side)?;
        let Ok(test) = TestName::parse(name.as_str()) else {
            return Ok(None);
        };
        let mut sources = Sources::for_ask(&self.state, side, self.max_file);
        let told = self
            .read_in(&mut sources, side, &test.file, vec![test.wanted], holding)
            .await;
        Ok(match told.into_iter().next().map(|told| told.found) {
            Some(Found::Text(text)) => Some(text.into_bytes()),
            Some(Found::Absent | Found::CannotTell(_)) | None => None,
        })
    }

    /// Where a test of the file at `path` whose text was read from `files` lives: the
    /// files of each, as the space `file` places a path; nowhere, with why, when one
    /// of them is.
    async fn placed(
        &self,
        side: Side,
        path: &RelPath,
        files: &BTreeSet<RelPath>,
    ) -> Result<Placement, JsTestError> {
        let mut placed = BTreeSet::new();
        // Its own file first: a test whose own file is placed nowhere is so for the
        // reason of its own file.
        let others = files.iter().filter(|held| *held != path);
        for at in std::iter::once(path).chain(others) {
            match file::placed_only(&self.state, side, at)
                .await
                .map_err(JsTestError::Reason)?
            {
                Placement::Only(paths) => placed.extend(paths.iter().cloned()),
                other @ (Placement::Partly(_) | Placement::Unplaced(_)) => return Ok(other),
            }
        }
        match NonEmptySet::from_set(placed) {
            Ok(files) => Ok(Placement::Only(files)),
            // Its own file is among them, so there is one.
            Err(_) => file::placed_only(&self.state, side, path)
                .await
                .map_err(JsTestError::Reason),
        }
    }

    /// What each of `wanted` comes to in the file at `path`, in their order, under the
    /// version `holding` says, and the files its text was read from. The file is read
    /// as the space `file` reads one; the files a test holds are read by `sources`,
    /// the walk of each test held to its own bounds.
    async fn read_in(
        &self,
        sources: &mut Sources<'_>,
        side: Side,
        path: &RelPath,
        wanted: Vec<Wanted>,
        holding: Holding,
    ) -> Vec<Told> {
        let count = wanted.len();
        let every = |found: Found| -> Vec<Told> {
            (0..count).map(|_| Told::of(path, found.clone())).collect()
        };
        let untold = |why: Untellable| every(Found::CannotTell(why));
        let bytes = match file::read_within(&self.state, side, path, self.max_file).await {
            Ok(Bounded::Bytes(bytes)) => bytes,
            Ok(Bounded::NoFile) => return every(Found::Absent),
            Ok(Bounded::Outside) => return untold(Untellable::Outside(path.clone())),
            Ok(Bounded::TooLarge) => {
                return untold(Untellable::TooLarge {
                    path: path.clone(),
                    max: self.max_file,
                });
            }
            Ok(Bounded::Untold(why)) => {
                return untold(Untellable::Unreadable {
                    path: path.clone(),
                    why: why.as_str().to_owned(),
                });
            }
            Err(e) => {
                return untold(Untellable::Unreadable {
                    path: path.clone(),
                    why: e.to_string(),
                });
            }
        };
        let at = path.clone();
        let looked = match tokio::task::spawn_blocking(move || {
            look_up(&at, bytes, &wanted, holding)
        })
        .await
        {
            Ok(looked) => looked,
            Err(e) => {
                return untold(Untellable::Stopped {
                    path: path.clone(),
                    why: e.to_string(),
                });
            }
        };
        let mut told = Vec::with_capacity(count);
        for looked in looked {
            told.push(match looked {
                Looked::Found(found) => Told::of(path, found),
                // The walk of each test, to its end, within its own bounds.
                Looked::Holding(first) => match hold(sources, *first, held::resume).await {
                    Settled::Done(held) => held,
                    Settled::Stopped(why) => Told::untold(
                        path,
                        Untellable::Stopped {
                            path: path.clone(),
                            why,
                        },
                    ),
                    // An ask holds no bound of bytes in all: never taken.
                    Settled::PastListingBytes => {
                        Told::untold(path, Untellable::HeldPastBound { path: path.clone() })
                    }
                },
            });
        }
        told
    }
}

/// The domain's reason of a text this adapter wrote.
fn reason(why: String) -> Result<NonBlank, JsTestError> {
    NonBlank::new(why).map_err(JsTestError::Reason)
}

/// What a name comes to in its file, and the files its text was read from: its own
/// file, and, for a test found, each file whose tokens or bytes it holds.
#[derive(Debug, Clone)]
struct Told {
    found: Found,
    files: BTreeSet<RelPath>,
}

impl Told {
    /// `found`, read from the file at `own` alone.
    fn of(own: &RelPath, found: Found) -> Self {
        Self {
            found,
            files: BTreeSet::from([own.clone()]),
        }
    }

    /// Cannot tell, for `why`, read from the file at `own` alone.
    fn untold(own: &RelPath, why: Untellable) -> Self {
        Self::of(own, Found::CannotTell(why))
    }
}

/// A name of the space, read.
#[derive(Debug, Clone, PartialEq, Eq)]
struct TestName {
    file: RelPath,
    wanted: Wanted,
}

/// What is looked for in one file: the titles of the `describe`s, outermost first,
/// and the title of the test.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Wanted {
    describes: Vec<String>,
    test: String,
}

/// A name asked about, the comparisons asked of it, and the name read.
type Asked<'a> = (&'a ArtifactName, &'a BTreeSet<Comparison>, TestName);

impl TestName {
    /// The one reader of the grammar of the names (on the page of the module).
    fn parse(text: &str) -> Result<Self, NotAName> {
        Self::parse_spelled(text).map(|(name, _)| name)
    }

    /// The name read, and its titles (the `describe`s, then the test) as the text wrote
    /// each, escapes and all: `Cart\:\:x` stays so, though it reads as `Cart::x`.
    fn parse_spelled(text: &str) -> Result<(Self, Vec<Spelled<String>>), NotAName> {
        let parts = split_parts(text);
        let Some((file, titles)) = parts.split_first() else {
            return Err(NotAName::NoTitle);
        };
        if titles.is_empty() {
            return Err(NotAName::NoTitle);
        }
        if !EXTENSIONS.iter().any(|e| file.ends_with(e)) {
            return Err(NotAName::NotScript((*file).to_owned()));
        }
        let path: RelPath = file.parse().map_err(|e: ValueError| NotAName::NoPath {
            path: (*file).to_owned(),
            why: e.to_string(),
        })?;
        let written = titles
            .iter()
            .map(|t| {
                unescape_part(t)
                    .map(|title| Spelled::new(title, t))
                    .map_err(NotAName::from)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut describes: Vec<String> = written.iter().map(|t| t.value.clone()).collect();
        let Some(test) = describes.pop() else {
            return Err(NotAName::NoTitle);
        };
        Ok((
            Self {
                file: path,
                wanted: Wanted { describes, test },
            },
            written,
        ))
    }
}

/// A prefix of the names of the space, read: of one of two forms, and a text is of one
/// only.
#[derive(Debug, Clone)]
enum JsPrefix {
    /// The parts of the path of a file: a text with no `::` that no `\` escapes (so
    /// `tests/cart.test.ts` is this, the parts `tests` and `cart.test.ts`, and a
    /// prefix of the names of a file only as far as its path goes).
    FileParts(file::FilePrefix),
    /// A file and the first titles of the path in it: `<file>.ts::<title>` and more
    /// titles after it, each `::` before, each title with its escapes read and as
    /// written.
    Titles {
        file: RelPath,
        titles: NonEmptyVec<Spelled<String>>,
    },
}

impl JsPrefix {
    /// The one reader of the prefixes: a text with a `::` that no `\` escapes is read
    /// as a name is ([`TestName::parse_spelled`]), its titles all of the prefix's; one
    /// without, as a path ([`file::FilePrefix::parse`], which drops one `/` at its
    /// end).
    fn parse(text: &str) -> Result<Self, NotAName> {
        if split_parts(text).len() == 1 {
            let path = file::FilePrefix::parse(text).map_err(|e: ValueError| NotAName::NoPath {
                path: text.to_owned(),
                why: e.to_string(),
            })?;
            return Ok(Self::FileParts(path));
        }
        let (TestName { file, .. }, titles) = TestName::parse_spelled(text)?;
        Ok(Self::Titles {
            file,
            titles: NonEmptyVec::from_vec(titles).map_err(|_| NotAName::NoTitle)?,
        })
    }

    /// The name of the same test under `to`, when the test (its `file` and its
    /// `titles`, the `describe`s and then the test, as written) is under this prefix:
    /// of the two forms, the form of this prefix only. None when it is not under it. The
    /// name is built of the parts of `to` as it writes them, then the rest of the
    /// test's as it writes them: a title keeps the escapes it was typed with.
    fn rename(
        &self,
        file: &RelPath,
        titles: &[Spelled<String>],
        to: &Result<Self, NotAName>,
    ) -> Option<super::Rename> {
        use super::Rename;
        match self {
            Self::FileParts(from) => {
                let parts = file::parts_of(file);
                let rest = from.rest(&parts)?;
                Some(match to {
                    Err(why) => Rename::NoPrefix(why.to_string()),
                    Ok(Self::Titles { .. }) => Rename::OtherForm,
                    Ok(Self::FileParts(to)) => {
                        let joined: Vec<file::Part> =
                            to.parts().iter().chain(rest).cloned().collect();
                        match file::path_from(&joined) {
                            Ok(path) => built(path.as_str(), titles.iter()),
                            Err(e) => Rename::NoPrefix(e.to_string()),
                        }
                    }
                })
            }
            Self::Titles {
                file: from_file,
                titles: from,
            } => {
                if file != from_file {
                    return None;
                }
                let rest = super::after(titles, from.iter())?;
                Some(match to {
                    Err(why) => Rename::NoPrefix(why.to_string()),
                    Ok(Self::FileParts(_)) => Rename::OtherForm,
                    Ok(Self::Titles { file, titles }) => {
                        built(file.as_str(), titles.iter().chain(rest))
                    }
                })
            }
        }
    }
}

/// The name of the file and the titles, each as written, joined with `::`, and the
/// parts it is to be read back as.
fn built<'a>(file: &str, titles: impl Iterator<Item = &'a Spelled<String>>) -> super::Rename {
    let mut text = file.to_owned();
    let mut parts = vec![file.to_owned()];
    for title in titles {
        text.push_str("::");
        text.push_str(&title.text);
        parts.push(title.text.clone());
    }
    super::Rename::Built { text, parts }
}

/// What this adapter says of a move of a prefix, for the `names` of its space asked
/// about. A prefix is the path of a file, in parts (`tests/cart.test.ts` is that and
/// nothing more), or a file and the first titles of a path in it
/// (`tests/cart.test.ts::Cart`, with `\:` and `\\` read as in a name); a name is under
/// one when its file's parts, or its file and the first titles of its path in it, are
/// the prefix's (titles are compared as read, escapes undone), the same name under `to`
/// being built of `to`'s parts and the rest of the name's, each as it was written, an
/// escape included. A `from` that cannot be read as either is no prefix of the space's
/// names; a `to` that cannot, or that is of the other form, makes each name under
/// `from` unbuildable, and so does a name built that is read back as other parts than
/// were joined, or is no name (a title with a control character, a file that does not
/// end in an extension of a script). A text that is no name is not under any prefix.
/// Nothing is looked for in the text of a name.
pub(super) fn renamed(
    names: &BTreeSet<ArtifactName>,
    of: &PrefixMove,
) -> Result<(SpacePrefixes, SpaceRenamed), ValueError> {
    super::renamed_tests(
        names,
        of,
        "a path of a file, or a file and titles in it",
        JsPrefix::parse,
        |from, name, to| {
            let (test, titles) = TestName::parse_spelled(name).ok()?;
            from.rename(&test.file, &titles, to)
        },
        |text| {
            let (test, titles) = TestName::parse_spelled(text)?;
            Ok(std::iter::once(test.file.as_str().to_owned())
                .chain(titles.into_iter().map(|title| title.text))
                .collect())
        },
    )
}

/// What a name comes to in a file.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Found {
    Text(String),
    Absent,
    CannotTell(Untellable),
}

/// What a name comes to in its own file: its answer, or, for a test found while
/// holding, the first step of the walk of what it holds.
enum Looked {
    Found(Found),
    Holding(Box<Step<held::Walk>>),
}

/// Whether the file at `path` may hold JSX, by its ending.
fn may_hold_jsx(path: &RelPath) -> bool {
    !NO_JSX.iter().any(|e| path.as_str().ends_with(e))
}

/// What each of `wanted` comes to in the bytes of the file at `path`, under the
/// version `holding` says: the file is read as text, lexed once and indexed once; then
/// each name is found in the index, and the places of what the reasons name are found
/// in one pass over the text. A test found while holding is the first step of the
/// walk of what it holds, the file lexed once for every test of it.
fn look_up(path: &RelPath, bytes: Vec<u8>, wanted: &[Wanted], holding: Holding) -> Vec<Looked> {
    let every = |why: Untellable| -> Vec<Looked> {
        wanted
            .iter()
            .map(|_| Looked::Found(Found::CannotTell(why.clone())))
            .collect()
    };
    let Ok(text) = String::from_utf8(bytes) else {
        return every(Untellable::NotUtf8(path.clone()));
    };
    let text = match text.strip_prefix('\u{feff}').map(str::to_owned) {
        Some(rest) => rest,
        None => text,
    };
    let tokens = match Lexer::run(&text, may_hold_jsx(path)) {
        Ok(lexed) => lexed.t.into_owned(),
        Err(LexError::TooDeep) => {
            return every(Untellable::TooDeep {
                path: path.clone(),
                max: MAX_DEPTH,
            });
        }
        Err(LexError::Fault { fault, at }) => {
            let at = places(&text, &[at])
                .first()
                .copied()
                .unwrap_or(Place { line: 1, column: 1 });
            return every(Untellable::Lex {
                path: path.clone(),
                fault,
                at,
            });
        }
    };
    let file = Arc::new(LexedFile {
        src: text,
        t: tokens,
    });
    let lexed = file.lexed();
    let text = file.src.as_str();
    let levels = lexed.index();
    let outcomes: Vec<Outcome> = wanted.iter().map(|w| find(&levels, w)).collect();
    let mut offsets: Vec<usize> = outcomes
        .iter()
        .flat_map(|o| match o {
            Outcome::MayBeMade(shown) => shown.first.as_slice(),
            Outcome::Calls(_) | Outcome::Absent => &[],
        })
        .map(|m| lexed.start(wide(m.at)))
        .collect();
    offsets.sort_unstable();
    offsets.dedup();
    let at = places(text, &offsets);
    let place_of = |token: u32| {
        offsets
            .binary_search(&lexed.start(wide(token)))
            .ok()
            .and_then(|k| at.get(k).copied())
    };
    // The units of the file, made once for every test of it that is held.
    let found = outcomes.iter().any(|o| matches!(o, Outcome::Calls(_)));
    let mut units = (holding == Holding::Reached && found).then(|| held::Own::of(&levels));
    outcomes
        .into_iter()
        .map(|outcome| match outcome {
            Outcome::Calls(calls) => {
                let own = calls
                    .iter()
                    .map(|(start, close)| lexed.print(wide(*start), wide(*close)))
                    .collect::<Vec<_>>()
                    .join("\n");
                match units.as_mut() {
                    Some(units) => {
                        Looked::Holding(Box::new(held::start(path, &file, units, &calls, own)))
                    }
                    None => Looked::Found(Found::Text(own)),
                }
            }
            Outcome::Absent => Looked::Found(Found::Absent),
            Outcome::MayBeMade(shown) => Looked::Found(Found::CannotTell(Untellable::MayBeMade {
                path: path.clone(),
                by: shown.say(&lexed, &place_of),
            })),
        })
        .collect()
}

/// The places of the byte `offsets` (in order, each at a character) of `src`, in one
/// pass over it.
fn places(src: &str, offsets: &[usize]) -> Vec<Place> {
    let mut out = Vec::with_capacity(offsets.len());
    let mut next = offsets.iter().peekable();
    let (mut line, mut column) = (1, 1);
    let mut after_cr = false;
    for (k, c) in src.char_indices() {
        while next.next_if(|o| **o <= k).is_some() {
            out.push(Place { line, column });
        }
        if next.peek().is_none() {
            return out;
        }
        match c {
            '\n' if after_cr => {}
            c if is_line_end(c) => {
                line += 1;
                column = 1;
            }
            _ => column += 1,
        }
        after_cr = c == '\r';
    }
    out.extend(next.map(|_| Place { line, column }));
    out
}

/// An offset or an index of a lexed file, as a token stores it. Each fits:
/// [`Lexer::run`] refuses a source longer than `u32::MAX` bytes, and a token is at
/// least a byte long, so the fallback is never taken.
fn narrow(x: usize) -> u32 {
    u32::try_from(x).unwrap_or(u32::MAX)
}

/// An offset or an index a token stores, as one of the source. `usize` is at least
/// 32 bits on every target whyshelf builds for, so the fallback is never taken.
fn wide(x: u32) -> usize {
    usize::try_from(x).unwrap_or(usize::MAX)
}

// ---------------------------------------------------------------------------
// The lexer
// ---------------------------------------------------------------------------

/// The kind of a bracket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Delim {
    Paren,
    Bracket,
    Brace,
}

impl Delim {
    fn open(self) -> char {
        match self {
            Self::Paren => '(',
            Self::Bracket => '[',
            Self::Brace => '{',
        }
    }

    fn close(self) -> char {
        match self {
            Self::Paren => ')',
            Self::Bracket => ']',
            Self::Brace => '}',
        }
    }
}

/// The kind of a token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tk {
    Ident,
    Number,
    Str,
    /// A template literal with no substitution.
    Template,
    /// A template literal up to its first `${`; its partner is the tail.
    TemplateHead,
    /// The `}` … `${` between two substitutions of a template literal.
    TemplateMiddle,
    /// The `}` … `` ` `` that ends a template literal.
    TemplateTail,
    Regex,
    Punct,
    /// The text of an element of JSX, its white space at both ends left out.
    JsxText,
    /// An opening bracket; its partner is the closing one.
    Open(Delim),
    /// A closing bracket; its partner is the opening one.
    Close(Delim),
}

/// One token, in 12 bytes: where it starts; where it ends, but for a bracket, which
/// is one byte long, the index of its partner; its kind; whether a line end comes
/// between it and the token before; and, for `{`, whether it opens a block.
#[derive(Debug, Clone, Copy)]
struct Token {
    start: u32,
    end_or_partner: u32,
    kind: Tk,
    line_before: bool,
    block: bool,
}

/// The tokens of a file, and the partners of the heads of its templates.
#[derive(Debug, Default, Clone)]
struct Tokens {
    t: Vec<Token>,
    /// Each head of a template (by its index) and its tail, in the order of the
    /// heads.
    heads: Vec<(u32, u32)>,
}

impl Tokens {
    fn len(&self) -> usize {
        self.t.len()
    }

    fn kind(&self, i: usize) -> Option<Tk> {
        self.t.get(i).map(|k| k.kind)
    }

    fn start(&self, i: usize) -> usize {
        self.t.get(i).map_or(0, |k| wide(k.start))
    }

    fn end(&self, i: usize) -> usize {
        match self.t.get(i) {
            Some(k) if matches!(k.kind, Tk::Open(_) | Tk::Close(_)) => wide(k.start) + 1,
            Some(k) => wide(k.end_or_partner),
            None => 0,
        }
    }

    /// A bracket's other bracket, a template's tail; the token itself for the rest.
    fn partner(&self, i: usize) -> usize {
        match self.t.get(i) {
            Some(k) if matches!(k.kind, Tk::Open(_) | Tk::Close(_)) => wide(k.end_or_partner),
            Some(k) if k.kind == Tk::TemplateHead => {
                let index = narrow(i);
                match self.heads.binary_search_by_key(&index, |(head, _)| *head) {
                    Ok(k) => wide(self.heads[k].1),
                    Err(_) => i,
                }
            }
            _ => i,
        }
    }

    fn line_before(&self, i: usize) -> bool {
        self.t.get(i).is_some_and(|k| k.line_before)
    }
}

/// Why a file does not lex.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LexError {
    Fault { fault: LexFault, at: usize },
    TooDeep,
}

/// What does not lex, in words of fixed length (a character at most).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LexFault {
    String,
    Template,
    Regex,
    Comment,
    Unclosed(Delim),
    Stray(Delim),
    Mismatch(Delim),
    Element,
    StrayTag,
    Char(char),
    TooLong,
}

impl fmt::Display for LexFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::String => f.write_str("a string is not closed on its line"),
            Self::Template => f.write_str("a template literal is not closed"),
            Self::Regex => f.write_str("a regular expression is not closed on its line"),
            Self::Comment => f.write_str("a block comment is not closed"),
            Self::Unclosed(d) => write!(f, "a `{}` is not closed", d.open()),
            Self::Stray(d) => write!(f, "a `{}` closes nothing", d.close()),
            Self::Mismatch(d) => write!(f, "a `{}` closes another kind of bracket", d.close()),
            Self::Element => f.write_str("an element of JSX is not closed"),
            Self::StrayTag => f.write_str("a closing tag of JSX closes no element"),
            Self::Char(c) => write!(f, "the character {c:?} starts no token"),
            Self::TooLong => f.write_str("the file is longer than a lexer can index"),
        }
    }
}

fn fault(fault: LexFault, at: usize) -> LexError {
    LexError::Fault { fault, at }
}

/// What is open: a bracket, a substitution of a template, a tag of JSX or the
/// children of an element, each with the token it opened at.
#[derive(Debug, Clone, Copy)]
enum Frame {
    Group(Delim, usize),
    /// A substitution, by the head of its template and the head's place in
    /// [`Tokens::heads`].
    Subst(usize, usize),
    /// A tag (`closing` for `</…>`), by its `<`.
    Tag {
        closing: bool,
        open: usize,
    },
    /// The children of an element, by the `<` of its opening tag.
    Children(usize),
}

/// The punctuators of more than one character, the longest first.
const LONG_PUNCTS: &[&str] = &[
    ">>>=", "...", "===", "!==", "**=", "<<=", ">>=", ">>>", "&&=", "||=", "??=", "=>", "==", "!=",
    "<=", ">=", "&&", "||", "??", "?.", "++", "--", "+=", "-=", "*=", "%=", "&=", "|=", "^=", "<<",
    ">>", "**",
];

/// The punctuators of one character (`/` and the brackets apart).
const PUNCTS: &str = ";,<>+-*%&|^!~?:=.@#";

/// Whether `c` is a line end.
fn is_line_end(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// Whether `c` starts an identifier: an ASCII letter, `$`, `_`, the `\` of a `\u`
/// escape, or any character beyond ASCII that is not white space (a lenient reading
/// of `ID_Start`: a character no program may hold there makes no test either).
fn ident_start(c: char) -> bool {
    c.is_ascii_alphabetic()
        || matches!(c, '$' | '_' | '\\')
        || (!c.is_ascii() && !c.is_whitespace() && c != '\u{feff}')
}

fn ident_part(c: char) -> bool {
    ident_start(c) || c.is_ascii_digit()
}

/// The lexer: one loop over the source, what is open on a stack of its own.
struct Lexer<'a> {
    src: &'a str,
    /// Whether the file may hold JSX.
    jsx: bool,
    pos: usize,
    line_before: bool,
    out: Tokens,
    frames: Vec<Frame>,
    /// The depth of frames at which a keyword of [`BODY_KEYWORDS`] waits for its body.
    body_at: Option<usize>,
}

impl<'a> Lexer<'a> {
    /// The tokens of `src`, or why it does not lex.
    fn run(src: &'a str, jsx: bool) -> Result<Lexed<'a>, LexError> {
        if u32::try_from(src.len()).is_err() {
            return Err(fault(LexFault::TooLong, 0));
        }
        let mut lexer = Self {
            src,
            jsx,
            pos: 0,
            line_before: false,
            out: Tokens {
                t: Vec::with_capacity(src.len() / 4),
                heads: Vec::new(),
            },
            frames: Vec::new(),
            body_at: None,
        };
        if src.starts_with("#!") {
            lexer.pos = lexer.line_end(0);
        }
        while lexer.pos < src.len() {
            if matches!(lexer.frames.last(), Some(Frame::Children(_))) {
                lexer.children()?;
                continue;
            }
            let Some(c) = lexer.src[lexer.pos..].chars().next() else {
                break;
            };
            lexer.step(c)?;
        }
        let unclosed = match lexer.frames.last() {
            Some(Frame::Group(d, open)) => Some((LexFault::Unclosed(*d), *open)),
            Some(Frame::Subst(head, _)) => Some((LexFault::Template, *head)),
            Some(Frame::Tag { open, .. } | Frame::Children(open)) => {
                Some((LexFault::Element, *open))
            }
            None => None,
        };
        match unclosed {
            Some((what, open)) => Err(fault(what, lexer.out.start(open))),
            None => Ok(Lexed {
                src,
                t: Cow::Owned(lexer.out),
            }),
        }
    }

    fn in_tag(&self) -> Option<bool> {
        match self.frames.last() {
            Some(Frame::Tag { closing, .. }) => Some(*closing),
            _ => None,
        }
    }

    /// Reads what starts with `c` at the position.
    fn step(&mut self, c: char) -> Result<(), LexError> {
        let start = self.pos;
        let b = self.src.as_bytes();
        let next = b.get(start + 1).copied();
        let tag = self.in_tag();
        match c {
            c if is_line_end(c) => {
                self.line_before = true;
                self.pos += c.len_utf8();
            }
            c if c.is_whitespace() || c == '\u{feff}' => self.pos += c.len_utf8(),
            '/' if next == Some(b'/') && tag.is_none() => self.pos = self.line_end(start),
            '/' if next == Some(b'*') => {
                let Some(len) = self.src[start + 2..].find("*/") else {
                    return Err(fault(LexFault::Comment, start));
                };
                if self.src[start + 2..start + 2 + len].contains(is_line_end) {
                    self.line_before = true;
                }
                self.pos = start + 2 + len + 2;
            }
            '/' if tag.is_some() => self.push(Tk::Punct, start, start + 1),
            '/' => {
                if self.regex_allowed() {
                    let end = self.regex(start)?;
                    self.push(Tk::Regex, start, end);
                } else {
                    let end = if next == Some(b'=') {
                        start + 2
                    } else {
                        start + 1
                    };
                    self.push(Tk::Punct, start, end);
                }
            }
            '>' if tag.is_some() => self.end_tag(start)?,
            ',' if tag == Some(false) => {
                // A list of type parameters, not a tag.
                self.frames.pop();
                self.push(Tk::Punct, start, start + 1);
            }
            '\'' | '"' => {
                let end = self.string(start, b[start], tag.is_some())?;
                self.push(Tk::Str, start, end);
            }
            '`' => self.template(start)?,
            '}' if matches!(self.frames.last(), Some(Frame::Subst(..))) => self.template(start)?,
            '(' => self.open(Delim::Paren, start)?,
            '[' => self.open(Delim::Bracket, start)?,
            '{' => self.open(Delim::Brace, start)?,
            ')' => self.close(Delim::Paren, start)?,
            ']' => self.close(Delim::Bracket, start)?,
            '}' => self.close(Delim::Brace, start)?,
            '0'..='9' => self.number(start),
            '.' if next.is_some_and(|d| d.is_ascii_digit()) => self.number(start),
            '#' if self.src[start + 1..]
                .chars()
                .next()
                .is_some_and(ident_start) =>
            {
                self.ident(start, start + 1)?;
            }
            c if ident_start(c) => self.ident(start, start)?,
            '<' if self.jsx
                && tag.is_none()
                && self.regex_allowed()
                && self.src[start + 1..]
                    .chars()
                    .next()
                    .is_some_and(|d| ident_start(d) || d == '>') =>
            {
                let open = self.out.len();
                self.push(Tk::Punct, start, start + 1);
                self.enter(Frame::Tag {
                    closing: false,
                    open,
                })?;
            }
            _ => self.punct(start, c)?,
        }
        Ok(())
    }

    /// The children of an element: a text up to the next `<` or `{`, then a tag or
    /// code.
    fn children(&mut self) -> Result<(), LexError> {
        let start = self.pos;
        let rest = &self.src[start..];
        let Some(len) = rest.find(['<', '{']) else {
            let open = match self.frames.last() {
                Some(Frame::Children(open)) => self.out.start(*open),
                _ => start,
            };
            return Err(fault(LexFault::Element, open));
        };
        let text = &rest[..len];
        let content = text.trim();
        if !content.is_empty() {
            let lead = text.len() - text.trim_start().len();
            self.push(Tk::JsxText, start + lead, start + lead + content.len());
        }
        if text.contains(is_line_end) {
            self.line_before = true;
        }
        self.pos = start + len;
        let at = self.pos;
        if rest.as_bytes()[len] == b'{' {
            return self.open(Delim::Brace, at);
        }
        let closing = self.src.as_bytes().get(at + 1) == Some(&b'/');
        let open = self.out.len();
        self.push(Tk::Punct, at, at + 1);
        self.enter(Frame::Tag { closing, open })
    }

    /// The `>` at `start` that ends a tag.
    fn end_tag(&mut self, start: usize) -> Result<(), LexError> {
        let self_closing = self.out.t.last().is_some_and(|k| {
            k.kind == Tk::Punct && &self.src[wide(k.start)..self.out.end(self.out.len() - 1)] == "/"
        });
        let Some(Frame::Tag { closing, open }) = self.frames.pop() else {
            return Err(fault(LexFault::StrayTag, start));
        };
        self.push(Tk::Punct, start, start + 1);
        if closing {
            match self.frames.pop() {
                Some(Frame::Children(_)) => Ok(()),
                _ => Err(fault(LexFault::StrayTag, self.out.start(open))),
            }
        } else if self_closing {
            Ok(())
        } else {
            self.enter(Frame::Children(open))
        }
    }

    /// Adds a token from `start` to `end`, and moves past it.
    fn push(&mut self, kind: Tk, start: usize, end: usize) {
        let index = self.out.len();
        self.out.t.push(Token {
            start: narrow(start),
            end_or_partner: if matches!(kind, Tk::Open(_) | Tk::Close(_)) {
                narrow(index)
            } else {
                narrow(end)
            },
            kind,
            line_before: std::mem::take(&mut self.line_before),
            block: false,
        });
        self.pos = end;
    }

    fn enter(&mut self, frame: Frame) -> Result<(), LexError> {
        self.frames.push(frame);
        if self.frames.len() > MAX_DEPTH {
            return Err(LexError::TooDeep);
        }
        Ok(())
    }

    /// The text of the token at `i`.
    fn text(&self, i: usize) -> &str {
        self.src
            .get(self.out.start(i)..self.out.end(i))
            .unwrap_or("")
    }

    fn is(&self, i: usize, kind: Tk, text: &str) -> bool {
        self.out.kind(i) == Some(kind) && self.text(i) == text
    }

    /// Whether the token at `i` is a name after `.` or `?.` (a property, whatever
    /// its word).
    fn after_dot(&self, i: usize) -> bool {
        i > 0 && (self.is(i - 1, Tk::Punct, ".") || self.is(i - 1, Tk::Punct, "?."))
    }

    /// Whether the `(` at `open` starts the head of `for` (or `for await`).
    fn after_for(&self, open: usize) -> bool {
        let Some(k) = open.checked_sub(1) else {
            return false;
        };
        (self.is(k, Tk::Ident, "for") && !self.after_dot(k))
            || (self.is(k, Tk::Ident, "await") && k > 0 && self.is(k - 1, Tk::Ident, "for"))
    }

    /// Whether the `(` at `open` starts the head of `if`, `while`, `for`, `with` (or
    /// `for await`), after which an operand starts a statement.
    fn after_control(&self, open: usize) -> bool {
        let Some(k) = open.checked_sub(1) else {
            return false;
        };
        self.after_for(open)
            || (self.out.kind(k) == Some(Tk::Ident)
                && !self.after_dot(k)
                && matches!(self.text(k), "if" | "while" | "with"))
    }

    /// Whether the token at `i` (an identifier) is a keyword after which an operand
    /// starts: `of` only in the head of a `for`.
    fn operand_keyword(&self, i: usize) -> bool {
        let word = self.text(i);
        if self.after_dot(i) || !OPERAND_KEYWORDS.contains(&word) {
            return false;
        }
        if word != "of" {
            return true;
        }
        matches!(self.frames.last(), Some(Frame::Group(Delim::Paren, open)) if self.after_for(*open))
    }

    /// Whether the token at `i` ends an operand.
    fn ends_operand(&self, i: usize) -> bool {
        match self.out.kind(i) {
            Some(
                Tk::Number
                | Tk::Str
                | Tk::Template
                | Tk::TemplateTail
                | Tk::Regex
                | Tk::Close(Delim::Paren | Delim::Bracket),
            ) => true,
            Some(Tk::Ident) => !self.operand_keyword(i),
            _ => false,
        }
    }

    /// Whether a `/` here starts a regular expression, and a `<` here may start a
    /// tag (the table on the page of the module).
    fn regex_allowed(&self) -> bool {
        let Some(last) = self.out.len().checked_sub(1) else {
            return true;
        };
        let prev = self.out.t[last];
        match prev.kind {
            Tk::Number | Tk::Str | Tk::Template | Tk::TemplateTail | Tk::Regex | Tk::JsxText => {
                false
            }
            Tk::TemplateHead | Tk::TemplateMiddle | Tk::Open(_) => true,
            Tk::Close(Delim::Paren) => self.after_control(self.out.partner(last)),
            Tk::Close(Delim::Bracket) => false,
            Tk::Close(Delim::Brace) => self.out.t[self.out.partner(last)].block,
            Tk::Punct => match self.text(last) {
                "++" | "--" => false,
                // TypeScript's non-null: `total!` then division.
                "!" => {
                    !(last > 0
                        && self.ends_operand(last - 1)
                        && self.out.end(last - 1) == self.out.start(last))
                }
                _ => true,
            },
            Tk::Ident => {
                self.operand_keyword(last)
                    || (!self.after_dot(last) && matches!(self.text(last), "do" | "else"))
            }
        }
    }

    /// Whether a `{` here opens a block rather than an object literal (the rule on
    /// the page of the module).
    fn brace_is_block(&self) -> bool {
        if self.body_at == Some(self.frames.len()) {
            return true;
        }
        let Some(last) = self.out.len().checked_sub(1) else {
            return true;
        };
        match self.out.t[last].kind {
            Tk::Open(Delim::Brace) | Tk::Close(Delim::Brace) | Tk::Close(Delim::Paren) => true,
            Tk::Open(_) | Tk::Close(Delim::Bracket) | Tk::TemplateHead | Tk::TemplateMiddle => {
                false
            }
            Tk::Punct => matches!(self.text(last), ";" | "=>"),
            Tk::Ident => !self.operand_keyword(last),
            Tk::Number | Tk::Str | Tk::Template | Tk::TemplateTail | Tk::Regex | Tk::JsxText => {
                true
            }
        }
    }

    /// Where the line that `from` is on ends (at its line end, or the end of the
    /// source).
    fn line_end(&self, from: usize) -> usize {
        self.src[from..]
            .find(is_line_end)
            .map_or(self.src.len(), |k| from + k)
    }

    fn open(&mut self, d: Delim, start: usize) -> Result<(), LexError> {
        let index = self.out.len();
        let block = d == Delim::Brace && self.brace_is_block();
        if d == Delim::Brace && self.body_at == Some(self.frames.len()) {
            self.body_at = None;
        }
        self.push(Tk::Open(d), start, start + 1);
        self.out.t[index].block = block;
        self.enter(Frame::Group(d, index))
    }

    fn close(&mut self, d: Delim, start: usize) -> Result<(), LexError> {
        match self.frames.pop() {
            Some(Frame::Group(open_d, open)) if open_d == d => {
                let index = self.out.len();
                self.push(Tk::Close(d), start, start + 1);
                self.out.t[open].end_or_partner = narrow(index);
                self.out.t[index].end_or_partner = narrow(open);
                Ok(())
            }
            Some(_) => Err(fault(LexFault::Mismatch(d), start)),
            None => Err(fault(LexFault::Stray(d), start)),
        }
    }

    /// The end of the string that starts with `quote` at `start`; in a tag of JSX
    /// it may span lines and holds no escapes. The bytes looked at are ASCII, so an
    /// escape of a wider character steps into it harmlessly: its other bytes are
    /// none of them.
    fn string(&self, start: usize, quote: u8, in_tag: bool) -> Result<usize, LexError> {
        let b = self.src.as_bytes();
        let mut p = start + 1;
        loop {
            match b.get(p) {
                None => return Err(fault(LexFault::String, start)),
                Some(&q) if q == quote => return Ok(p + 1),
                Some(_) if in_tag => p += 1,
                Some(b'\n' | b'\r') => return Err(fault(LexFault::String, start)),
                Some(b'\\') => {
                    p += if b.get(p + 1) == Some(&b'\r') && b.get(p + 2) == Some(&b'\n') {
                        3
                    } else {
                        2
                    };
                }
                Some(_) => p += 1,
            }
        }
    }

    /// The end of the regular expression literal that starts at `start`, its flags
    /// included.
    fn regex(&self, start: usize) -> Result<usize, LexError> {
        let b = self.src.as_bytes();
        let mut p = start + 1;
        let mut class = false;
        loop {
            match b.get(p) {
                None | Some(b'\n' | b'\r') => return Err(fault(LexFault::Regex, start)),
                Some(b'\\') => {
                    if matches!(b.get(p + 1), None | Some(b'\n' | b'\r')) {
                        return Err(fault(LexFault::Regex, start));
                    }
                    p += 2;
                }
                Some(b'[') => {
                    class = true;
                    p += 1;
                }
                Some(b']') => {
                    class = false;
                    p += 1;
                }
                Some(b'/') if !class => {
                    p += 1;
                    break;
                }
                Some(_) => p += 1,
            }
        }
        while b
            .get(p)
            .is_some_and(|c| c.is_ascii_alphanumeric() || matches!(*c, b'_' | b'$'))
        {
            p += 1;
        }
        Ok(p)
    }

    /// A part of a template literal that starts at `start`: its `` ` ``, or the `}`
    /// that closes a substitution.
    fn template(&mut self, start: usize) -> Result<(), LexError> {
        let b = self.src.as_bytes();
        let continuing = b[start] == b'}';
        let opened_at = match self.frames.last() {
            Some(Frame::Subst(head, _)) if continuing => self.out.start(*head),
            _ => start,
        };
        let mut p = start + 1;
        let (end, closed) = loop {
            match b.get(p) {
                None => return Err(fault(LexFault::Template, opened_at)),
                Some(b'`') => break (p + 1, true),
                Some(b'\\') => p += 2,
                Some(b'$') if b.get(p + 1) == Some(&b'{') => break (p + 2, false),
                Some(_) => p += 1,
            }
        };
        let index = self.out.len();
        match (continuing, closed) {
            (false, true) => self.push(Tk::Template, start, end),
            (false, false) => {
                self.push(Tk::TemplateHead, start, end);
                let slot = self.out.heads.len();
                self.out.heads.push((narrow(index), narrow(index)));
                self.enter(Frame::Subst(index, slot))?;
            }
            (true, false) => self.push(Tk::TemplateMiddle, start, end),
            (true, true) => {
                let Some(Frame::Subst(_, slot)) = self.frames.pop() else {
                    return Err(fault(LexFault::Template, start));
                };
                self.push(Tk::TemplateTail, start, end);
                if let Some(head) = self.out.heads.get_mut(slot) {
                    head.1 = narrow(index);
                }
            }
        }
        Ok(())
    }

    fn number(&mut self, start: usize) {
        let b = self.src.as_bytes();
        let radix = b[start] == b'0'
            && matches!(
                b.get(start + 1),
                Some(b'x' | b'X' | b'b' | b'B' | b'o' | b'O')
            );
        let mut dot = false;
        let mut p = start;
        loop {
            match b.get(p) {
                Some(c) if c.is_ascii_alphanumeric() || *c == b'_' => p += 1,
                Some(b'.') if !dot && !radix => {
                    dot = true;
                    p += 1;
                }
                Some(b'+' | b'-') if !radix && p > start && matches!(b[p - 1], b'e' | b'E') => {
                    p += 1;
                }
                _ => break,
            }
        }
        self.push(Tk::Number, start, p);
    }

    /// An identifier whose characters start at `from` (after the `#` of a private
    /// name, which `start` is at).
    fn ident(&mut self, start: usize, from: usize) -> Result<(), LexError> {
        let b = self.src.as_bytes();
        let mut p = from;
        while let Some(c) = self.src[p..].chars().next() {
            if !ident_part(c) {
                break;
            }
            if c == '\\' {
                if b.get(p + 1) != Some(&b'u') {
                    return Err(fault(LexFault::Char('\\'), p));
                }
                p += 2;
                if b.get(p) == Some(&b'{') {
                    match self.src[p..].find('}') {
                        Some(k) => p += k + 1,
                        None => return Err(fault(LexFault::Char('\\'), p - 2)),
                    }
                }
                continue;
            }
            p += c.len_utf8();
        }
        let index = self.out.len();
        self.push(Tk::Ident, start, p);
        let word = &self.src[start..p];
        if !self.after_dot(index) {
            if BODY_KEYWORDS.contains(&word) {
                self.body_at = Some(self.frames.len());
            } else if word == "extends" && self.in_tag() == Some(false) {
                // A list of type parameters (`<T extends U>`), not a tag.
                self.frames.pop();
            }
        }
        Ok(())
    }

    fn punct(&mut self, start: usize, c: char) -> Result<(), LexError> {
        let rest = &self.src[start..];
        let long = LONG_PUNCTS.iter().find(|p| {
            rest.starts_with(**p)
                && !(**p == "?." && rest.as_bytes().get(2).is_some_and(|d| d.is_ascii_digit()))
        });
        if let Some(p) = long {
            self.push(Tk::Punct, start, start + p.len());
            return Ok(());
        }
        if PUNCTS.contains(c) {
            if c == ';' && self.body_at == Some(self.frames.len()) {
                self.body_at = None;
            }
            self.push(Tk::Punct, start, start + 1);
            return Ok(());
        }
        Err(fault(LexFault::Char(c), start))
    }
}

/// The value of a string literal (`template` false) or of a template literal with
/// no substitution, written `raw` between its quotes or backticks, as JavaScript
/// reads it; none when it holds an escape a template may not hold, or its value is
/// no Unicode text (a lone surrogate): such a title is not literal.
fn decode(raw: &str, template: bool) -> Option<String> {
    fn push(units: &mut Vec<u16>, c: char) {
        let mut buf = [0_u16; 2];
        units.extend_from_slice(c.encode_utf16(&mut buf));
    }
    fn hex(c: Option<char>) -> Option<u32> {
        c?.to_digit(16)
    }
    let mut units: Vec<u16> = Vec::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\r' && template {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            units.push(0x0A);
            continue;
        }
        if c != '\\' {
            push(&mut units, c);
            continue;
        }
        let e = chars.next()?;
        match e {
            'n' => units.push(0x0A),
            't' => units.push(0x09),
            'r' => units.push(0x0D),
            'b' => units.push(0x08),
            'f' => units.push(0x0C),
            'v' => units.push(0x0B),
            '0' if !chars.peek().is_some_and(char::is_ascii_digit) => units.push(0),
            '0'..='7' if !template => {
                // A legacy octal escape: up to three digits from 0–3, two from 4–7.
                let mut value = e.to_digit(8)?;
                let most = if value < 4 { 2 } else { 1 };
                for _ in 0..most {
                    match chars.peek().and_then(|d| d.to_digit(8)) {
                        Some(d) => {
                            value = value * 8 + d;
                            chars.next();
                        }
                        None => break,
                    }
                }
                units.push(u16::try_from(value).ok()?);
            }
            '8' | '9' if !template => push(&mut units, e),
            '0'..='9' => return None,
            'x' => {
                let value = hex(chars.next())? * 16 + hex(chars.next())?;
                units.push(u16::try_from(value).ok()?);
            }
            'u' if chars.peek() == Some(&'{') => {
                chars.next();
                let mut value: u32 = 0;
                let mut digits = 0;
                loop {
                    match chars.next()? {
                        '}' if digits > 0 => break,
                        d => {
                            value = value.checked_mul(16)?.checked_add(d.to_digit(16)?)?;
                            digits += 1;
                            if value > 0x10_FFFF {
                                return None;
                            }
                        }
                    }
                }
                match char::from_u32(value) {
                    Some(c) => push(&mut units, c),
                    // A surrogate, written alone: kept as the unit it is.
                    None => units.push(u16::try_from(value).ok()?),
                }
            }
            'u' => {
                let mut value = 0;
                for _ in 0..4 {
                    value = value * 16 + hex(chars.next())?;
                }
                units.push(u16::try_from(value).ok()?);
            }
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
            }
            '\n' | '\u{2028}' | '\u{2029}' => {}
            other => push(&mut units, other),
        }
    }
    String::from_utf16(&units).ok()
}

// ---------------------------------------------------------------------------
// The index
// ---------------------------------------------------------------------------

/// The role of a test call: a `describe` holds tests, a test is one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    Describe,
    Test,
}

impl Role {
    /// Its place in [`Level::roles`].
    fn slot(self) -> usize {
        match self {
            Self::Describe => 0,
            Self::Test => 1,
        }
    }
}

/// Where the children of a `describe` are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Body {
    /// It has no argument after its title.
    None,
    /// The `{` of the body of its callback.
    Brace(usize),
    /// It has arguments after its title, and none is a function with a brace body.
    Unreadable,
}

/// What a test call on a level comes to.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Call {
    /// A `describe` or a test, its title when it is literal, and where its children
    /// are.
    Made {
        role: Role,
        close: usize,
        title: Option<String>,
        body: Body,
    },
    /// A `.each` of the role.
    Each(Role),
    /// An annotation of Playwright, which makes nothing.
    Harmless,
    /// A call of the role whose list of type arguments is too long to step over.
    TooLong(Role),
}

/// What a list of type arguments comes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Angles {
    /// It ends, before the token at this index.
    Ends(usize),
    /// It is no list: a `;` or the end of the file comes first.
    NoList,
    /// It runs past [`MAX_TYPE_ARGUMENTS`] tokens.
    TooLong,
}

/// What may make a test.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum What {
    /// A call of the role whose title is not literal.
    NotLiteral,
    /// A `.each` of the role.
    Each,
    /// A call of another function that starts a statement.
    Helper,
    /// A `describe` of the title sought whose callback cannot be read.
    Unreadable,
    /// A call of the role whose type arguments are too long to be stepped over.
    TooLong,
}

/// One thing that may make a test, by the first token of its callee.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Maker {
    what: What,
    at: u32,
}

/// The makers of one kind on a level: the first [`SHOWN`] of them, and how many
/// there are in all.
#[derive(Debug, Default)]
struct Seen {
    first: Vec<Maker>,
    count: usize,
}

impl Seen {
    fn add(&mut self, maker: Maker) {
        if self.first.len() < SHOWN {
            self.first.push(maker);
        }
        self.count = self.count.saturating_add(1);
    }
}

/// A `describe` of a title on a level: its own level, or one whose callback cannot
/// be read (by the first token of its callee).
#[derive(Debug, Clone, Copy)]
enum Child {
    Level(usize),
    Unreadable(u32),
}

/// One level, indexed: its `describe`s and tests by title, and what on it may make
/// a `describe` (by [`Role::slot`]) or a test, and its calls of helpers; and, for
/// what a test holds, its units and the level it is in.
#[derive(Debug, Default)]
struct Level {
    describes: HashMap<String, Vec<Child>>,
    /// Each test of a title: the tokens of its callee and of its closing `)`.
    tests: HashMap<String, Vec<(u32, u32)>>,
    roles: [Seen; 2],
    helpers: Seen,
    /// Each call on it that is a unit of its own, in the order of the file.
    units: Vec<Unit>,
    /// The level it is in: none for the top.
    parent: Option<usize>,
}

/// A call of a level that is a unit of its own: a test call, or a `describe` call
/// (`.each` of either among them), what a test that is not it cuts of the file.
#[derive(Debug, Clone, Copy)]
struct Unit {
    role: Role,
    /// The token its callee starts at.
    start: u32,
    /// One past its last token: its closing `)`, or the `;` after it.
    end: u32,
    /// The level of its body, for a `describe` with a literal title whose callback
    /// has one.
    body: Option<usize>,
}

/// What may make a test on the way of a name: the first [`SHOWN`], and how many
/// more. Every maker is one call or title of the file, counted once.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct Shown {
    first: Vec<Maker>,
    more: usize,
}

impl Shown {
    /// Takes the makers of a role on a level and its helpers, in the order of the
    /// file.
    fn take(&mut self, a: &Seen, b: &Seen) {
        let (mut x, mut y) = (a.first.iter().peekable(), b.first.iter().peekable());
        let mut taken = 0;
        while self.first.len() < SHOWN {
            let next = match (x.peek(), y.peek()) {
                (Some(m), Some(n)) if m.at <= n.at => x.next(),
                (Some(_), Some(_)) | (None, Some(_)) => y.next(),
                (Some(_), None) => x.next(),
                (None, None) => None,
            };
            let Some(maker) = next else {
                break;
            };
            self.first.push(*maker);
            taken += 1;
        }
        self.more = self
            .more
            .saturating_add((a.count + b.count).saturating_sub(taken));
    }

    fn one(&mut self, maker: Maker) {
        if self.first.len() < SHOWN {
            self.first.push(maker);
        } else {
            self.more = self.more.saturating_add(1);
        }
    }

    fn is_empty(&self) -> bool {
        self.first.is_empty()
    }

    /// The makers as a reason says them, with the place of each.
    fn say(&self, lexed: &Lexed<'_>, place_of: &dyn Fn(u32) -> Option<Place>) -> String {
        let mut parts: Vec<String> = self
            .first
            .iter()
            .map(|m| {
                let at = match place_of(m.at) {
                    Some(p) => format!("line {}, column {}", p.line, p.column),
                    None => "a place not found".to_owned(),
                };
                let i = wide(m.at);
                match m.what {
                    What::NotLiteral => format!(
                        "`{}` ({at}), whose title is not a literal",
                        lexed.callee_words(i)
                    ),
                    What::Each => format!("`{}` ({at})", lexed.callee_words(i)),
                    What::Helper => {
                        format!("the call of `{}` ({at})", lexed.chain(i).callee)
                    }
                    What::Unreadable => format!(
                        "`{}` ({at}), whose callback is not a function with a body",
                        lexed.callee_words(i)
                    ),
                    What::TooLong => format!(
                        "`{}` ({at}), whose type arguments are longer than {MAX_TYPE_ARGUMENTS} tokens, so its call is not read",
                        lexed.callee_words(i)
                    ),
                }
            })
            .collect();
        if self.more > 0 {
            parts.push(format!("and {} more", self.more));
        }
        parts.join("; ")
    }
}

/// What a name comes to in the index of a file.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Outcome {
    /// The test calls of the name, by the tokens of their callee and closing `)`.
    Calls(Vec<(u32, u32)>),
    Absent,
    MayBeMade(Shown),
}

/// The test `wanted` in the index `levels` (the rules on the page of the module).
fn find(levels: &[Level], wanted: &Wanted) -> Outcome {
    let mut shown = Shown::default();
    let mut current: Vec<usize> = vec![0];
    let not_found = |shown: Shown| {
        if shown.is_empty() {
            Outcome::Absent
        } else {
            Outcome::MayBeMade(shown)
        }
    };
    for title in &wanted.describes {
        let mut next = Vec::new();
        for level in current.iter().filter_map(|id| levels.get(*id)) {
            shown.take(&level.roles[Role::Describe.slot()], &level.helpers);
            for child in level.describes.get(title).into_iter().flatten() {
                match child {
                    Child::Level(id) => next.push(*id),
                    Child::Unreadable(at) => shown.one(Maker {
                        what: What::Unreadable,
                        at: *at,
                    }),
                }
            }
        }
        if next.is_empty() {
            return not_found(shown);
        }
        current = next;
    }
    let mut calls = Vec::new();
    for level in current.iter().filter_map(|id| levels.get(*id)) {
        shown.take(&level.roles[Role::Test.slot()], &level.helpers);
        calls.extend(level.tests.get(&wanted.test).into_iter().flatten().copied());
    }
    if calls.is_empty() {
        not_found(shown)
    } else {
        Outcome::Calls(calls)
    }
}

/// The text between the quotes, or backticks, of a literal.
fn strip_ends(literal: &str) -> &str {
    literal
        .get(1..literal.len().saturating_sub(1))
        .unwrap_or("")
}

/// `text`, cut to at most `most` characters, with `…` when it is cut.
fn bounded(text: &str, most: usize) -> String {
    match text.char_indices().nth(most) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text.to_owned(),
    }
}

/// A chain of a call of a helper: where it ends, whether it calls and makes no test,
/// and its callee as a reason writes it.
struct Chain {
    end: usize,
    helper: bool,
    callee: String,
}

/// The levels left to index, by their id and their tokens, and the next id; the
/// level being indexed, and the level each level found is in.
struct Queue {
    next_id: usize,
    work: Vec<(usize, usize, usize)>,
    at: usize,
    parents: Vec<(usize, usize)>,
}

/// What a `{` opens, as [`Lexed::opens`] answers it. The arms are tried in this
/// order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Opens {
    /// The body of a `class` (a class expression too), `interface` or `enum`, as
    /// [`Lexed::body_of`] finds it from its keyword: a list of members. First, so a
    /// body after `extends mixin(A)` is never taken for a function's.
    Members,
    /// A block of a statement of a list of statements (the rule on the page of the
    /// module: the start of the list; after `;`, `{`, or a `}` that closes a block;
    /// after the `:` of a case, a default or a label; after the `)` of the head of
    /// `if`, `for`, `while`, `with`, `switch` or `catch`; after `else`, `do`, `try`,
    /// `finally` or `catch`; after the head of a namespace or of `declare module
    /// "x"`), or a class's `static { … }`.
    LevelBlock,
    /// The body of a function, a method or a constructor: after any other `)`,
    /// after `=>`, or the body of a signature with a return type pending in its
    /// list.
    Body,
    /// Anything else: an object literal, an object type, or a `{` the tokens do not
    /// settle.
    Other,
}

/// What [`Lexed::opens`] is told of the list a `{` is in.
#[derive(Debug, Clone, Copy)]
struct Around {
    /// Whether the list holds statements: the top of the file, a block, or the body
    /// of a function.
    statements: bool,
    /// Whether the list is the body of a class, an interface or an enum.
    members: bool,
    /// The first token of the list.
    lo: usize,
    /// The `:` of the case, default or label last seen in it; `usize::MAX` for none.
    colon: usize,
    /// The `}` of the last brace group of it that is not a block (an object literal, a
    /// type, the braces of JSX); `usize::MAX` for none.
    object_close: usize,
    /// The `{` of the body of the `class`, `interface` or `enum` whose head it is
    /// in, when one is.
    body: Option<usize>,
    /// Whether a signature with a return type (a `)` then `:`) waits for its body in
    /// it.
    typed: bool,
}

impl Around {
    /// A level of the index, from `lo`, with the `:` of its case or label last seen:
    /// a list of statements, of which no other fact is read, so that the index finds
    /// the blocks it always found.
    fn level(lo: usize, colon: usize) -> Self {
        Self {
            statements: true,
            members: false,
            lo,
            colon,
            object_close: usize::MAX,
            body: None,
            typed: false,
        }
    }
}

/// A file lexed: its source and its tokens, its own or a [`LexedFile`]'s.
struct Lexed<'a> {
    src: &'a str,
    t: Cow<'a, Tokens>,
}

/// A file lexed that keeps its source: what the text of a test is printed from when
/// the walk of what it holds ends, the test's own file shared by every test of it.
#[derive(Debug)]
struct LexedFile {
    src: String,
    t: Tokens,
}

impl LexedFile {
    /// The file, to read.
    fn lexed(&self) -> Lexed<'_> {
        Lexed {
            src: &self.src,
            t: Cow::Borrowed(&self.t),
        }
    }
}

impl Lexed<'_> {
    fn text(&self, i: usize) -> &str {
        self.src.get(self.t.start(i)..self.t.end(i)).unwrap_or("")
    }

    fn start(&self, i: usize) -> usize {
        self.t.start(i)
    }

    fn kind(&self, i: usize) -> Option<Tk> {
        self.t.kind(i)
    }

    fn is_punct(&self, i: usize, p: &str) -> bool {
        self.kind(i) == Some(Tk::Punct) && self.text(i) == p
    }

    fn is_word(&self, i: usize, w: &str) -> bool {
        self.kind(i) == Some(Tk::Ident) && self.text(i) == w && !self.after_dot(i)
    }

    /// The partner of the bracket `d` that opens at `i`.
    fn group(&self, i: usize, d: Delim) -> Option<usize> {
        (self.kind(i) == Some(Tk::Open(d))).then(|| self.t.partner(i))
    }

    fn after_dot(&self, i: usize) -> bool {
        i > 0 && self.kind(i - 1) == Some(Tk::Punct) && matches!(self.text(i - 1), "." | "?.")
    }

    /// The token after the one at `i`, a group or a template being one.
    fn skip(&self, i: usize) -> usize {
        match self.kind(i) {
            Some(Tk::Open(_) | Tk::TemplateHead) => self.t.partner(i) + 1,
            _ => i + 1,
        }
    }

    /// The text of the tokens from `start` to `close`, one space between two, or a
    /// line end where one changes what the code does (the rule on the page of the
    /// module).
    fn print(&self, start: usize, close: usize) -> String {
        let mut out = String::new();
        for k in start..=close.min(self.t.len().saturating_sub(1)) {
            if k > start {
                let kept = self.t.line_before(k)
                    && ((self.kind(k - 1) == Some(Tk::Ident)
                        && !self.after_dot(k - 1)
                        && RESTRICTED.contains(&self.text(k - 1)))
                        || self.is_punct(k, "++")
                        || self.is_punct(k, "--"));
                out.push(if kept { '\n' } else { ' ' });
            }
            out.push_str(self.text(k));
        }
        out
    }

    /// The text of the tokens of `ranges` (apart from one another, in the order of
    /// their positions), printed as one run by the rule of [`print`](Self::print):
    /// before each token but the first, one space, or a line end where one changes
    /// what the code does, judged against the token printed before it. So the border
    /// of two ranges is printed as two tokens of one range are, the tokens between
    /// them standing for no line end but those they hold; inside a range, it prints
    /// what `print` prints.
    fn print_ranges(&self, ranges: &[TokenRange]) -> String {
        let mut out = String::new();
        let mut before: Option<usize> = None;
        for range in ranges {
            for k in range.start..range.end.min(self.t.len()) {
                if let Some(p) = before {
                    let line = (p + 1..=k).any(|j| self.t.line_before(j));
                    let kept = line
                        && ((self.kind(p) == Some(Tk::Ident)
                            && !self.after_dot(p)
                            && RESTRICTED.contains(&self.text(p)))
                            || self.is_punct(k, "++")
                            || self.is_punct(k, "--"));
                    out.push(if kept { '\n' } else { ' ' });
                }
                out.push_str(self.text(k));
                before = Some(k);
            }
        }
        out
    }

    /// The names of a callee from `i`: its first and the members after it
    /// (`test.describe.serial`), at most 60 characters.
    fn callee_words(&self, i: usize) -> String {
        let mut words = self.text(i).to_owned();
        let mut j = i + 1;
        while self.is_punct(j, ".") && self.kind(j + 1) == Some(Tk::Ident) && words.len() < 64 {
            words.push('.');
            words.push_str(self.text(j + 1));
            j += 2;
        }
        bounded(&words, 60)
    }

    /// Whether the `(` at `open` starts the head of a statement among `words` (or
    /// `for await`).
    fn control_head(&self, open: usize, words: &[&str]) -> bool {
        let Some(k) = open.checked_sub(1) else {
            return false;
        };
        (self.kind(k) == Some(Tk::Ident) && !self.after_dot(k) && words.contains(&self.text(k)))
            || (self.is_word(k, "await") && k > 0 && self.is_word(k - 1, "for"))
    }

    /// Whether the token at `i` starts a statement of the level that starts at `lo`
    /// (the rule on the page of the module), `await` and `void` before it skipped;
    /// `colon` is the `:` of the case or the label last seen.
    fn starts_statement(&self, i: usize, lo: usize, colon: usize) -> bool {
        let mut k = i;
        loop {
            if k == lo {
                return true;
            }
            let p = k - 1;
            match self.kind(p) {
                Some(Tk::Punct) if self.text(p) == ";" || p == colon => return true,
                Some(Tk::Open(Delim::Brace) | Tk::Close(Delim::Brace)) => return true,
                Some(Tk::Close(Delim::Paren))
                    if self.control_head(self.t.partner(p), &["if", "for", "while", "with"]) =>
                {
                    return true;
                }
                Some(Tk::Ident) if !self.after_dot(p) => match self.text(p) {
                    "else" | "do" => return true,
                    "await" | "void" => {
                        k = p;
                        continue;
                    }
                    _ => {}
                },
                _ => {}
            }
            return self.line_ends_statement(k);
        }
    }

    /// Whether a line end before the token at `k` ends the statement before it (the
    /// rule that inserts `;`, as the page of the module reads it): `k` is a name after
    /// a line end, and the token before it can end an operand. The one statement of
    /// the rule: the start of a statement, the start of a member
    /// (`specifier::begins_member`) and the end of a typed signature read it.
    fn line_ends_statement(&self, k: usize) -> bool {
        let Some(p) = k.checked_sub(1) else {
            return false;
        };
        let ends_operand = match self.kind(p) {
            Some(
                Tk::Ident
                | Tk::Number
                | Tk::Str
                | Tk::Template
                | Tk::TemplateTail
                | Tk::Regex
                | Tk::JsxText
                | Tk::Close(_),
            ) => true,
            Some(Tk::Punct) => matches!(self.text(p), "++" | "--"),
            _ => false,
        };
        self.t.line_before(k) && self.kind(k) == Some(Tk::Ident) && ends_operand
    }

    /// What the `{` at `i` opens, by the tokens before it and what `around` says of
    /// the list it is in: the one answer of the space to "what does this brace
    /// open", which the index of the file (with [`Around::level`]) and the reading
    /// of a load of no literal (`specifier::written`) both ask. The arms are tried in
    /// the order of [`Opens`].
    fn opens(&self, i: usize, around: &Around) -> Opens {
        if around.body == Some(i) {
            return Opens::Members;
        }
        if around.statements && self.level_block(i, around) {
            return Opens::LevelBlock;
        }
        let Some(p) = i.checked_sub(1) else {
            return Opens::Other;
        };
        // A class's `static { … }`.
        if around.members && self.is_word(p, "static") {
            return Opens::LevelBlock;
        }
        if self.kind(p) == Some(Tk::Close(Delim::Paren))
            || self.is_punct(p, "=>")
            || (around.typed && !self.signature_type_brace(i))
        {
            return Opens::Body;
        }
        Opens::Other
    }

    /// Whether the `{` at `i`, in a list of statements, opens a block of a statement
    /// of it, read as part of it (the rule on the page of the module).
    fn level_block(&self, i: usize, around: &Around) -> bool {
        if i == around.lo {
            return true;
        }
        let p = i - 1;
        match self.kind(p) {
            Some(Tk::Punct) => self.text(p) == ";" || p == around.colon,
            Some(Tk::Open(Delim::Brace)) => true,
            // A `}` that closes a block; not one of an object literal, a type or the
            // braces of JSX (`<div>{a}{ … }</div>`).
            Some(Tk::Close(Delim::Brace)) => p != around.object_close,
            Some(Tk::Close(Delim::Paren)) => self.control_head(
                self.t.partner(p),
                &["if", "for", "while", "with", "switch", "catch"],
            ),
            Some(Tk::Ident) => {
                (!self.after_dot(p)
                    && matches!(self.text(p), "else" | "do" | "try" | "finally" | "catch"))
                    || self.namespace_head(p)
            }
            Some(Tk::Str) => {
                p > 1 && self.is_word(p - 1, "module") && self.is_word(p - 2, "declare")
            }
            _ => false,
        }
    }

    /// Whether the name at `p` ends the head of a namespace (`namespace A.B`,
    /// `module A`, `declare global`).
    fn namespace_head(&self, p: usize) -> bool {
        if self.text(p) == "global" && p > 0 && self.is_word(p - 1, "declare") {
            return true;
        }
        let mut k = p;
        while k >= 2 && self.is_punct(k - 1, ".") && self.kind(k - 2) == Some(Tk::Ident) {
            k -= 2;
        }
        k > 0 && (self.is_word(k - 1, "namespace") || self.is_word(k - 1, "module"))
    }

    /// The list of type arguments that starts with the `<` at `j`, read for at most
    /// [`MAX_TYPE_ARGUMENTS`] tokens.
    fn skip_angles(&self, j: usize) -> Angles {
        let mut depth: isize = 0;
        let mut k = j;
        for _ in 0..MAX_TYPE_ARGUMENTS {
            if k >= self.t.len() {
                return Angles::NoList;
            }
            if self.kind(k) == Some(Tk::Punct) {
                match self.text(k) {
                    "<" => depth += 1,
                    ">" => depth -= 1,
                    ">>" => depth -= 2,
                    ">>>" => depth -= 3,
                    ";" => return Angles::NoList,
                    _ => {}
                }
                if depth <= 0 {
                    return Angles::Ends(k + 1);
                }
            }
            k = self.skip(k);
        }
        Angles::TooLong
    }

    /// The `{` of the body of a function whose parameters end before `from`, before
    /// `limit`: the first brace at the top that does not follow a punctuator (but
    /// `>`), so that a return type's braces (`): { done: boolean } {`) are stepped
    /// over; none when a `;` or another `function` comes first.
    fn body_after(&self, from: usize, limit: usize) -> Option<usize> {
        let mut k = from;
        while k < limit {
            match self.kind(k) {
                Some(Tk::Punct) if self.text(k) == ";" => return None,
                Some(Tk::Ident) if self.text(k) == "function" => return None,
                Some(Tk::Open(Delim::Brace)) if !self.typed_brace(k) => return Some(k),
                _ => {}
            }
            k = self.skip(k);
        }
        None
    }

    /// Whether the `{` at `i`, after the parameters of a function and before its
    /// body, belongs to its return type, as the index reads it
    /// ([`body_after`](Self::body_after)): it follows a punctuator but `>`
    /// (`): { done: boolean } {`, `): A | { b: 1 } {`). Kept so, a `{` after `>>`
    /// included, so that the index finds what it found.
    fn typed_brace(&self, i: usize) -> bool {
        i.checked_sub(1)
            .is_some_and(|p| self.kind(p) == Some(Tk::Punct) && self.text(p) != ">")
    }

    /// Whether the token at `p` closes a list of type arguments, one or more at once
    /// (`>`, `>>`, `>>>`), where a type is read: in a return type a `>` never
    /// compares nor shifts. The one statement of the rule for a signature with a
    /// return type: [`signature_type_brace`](Self::signature_type_brace) and the end
    /// of such a signature at a line end (`specifier::written`) read it.
    fn closes_type_arguments(&self, p: usize) -> bool {
        self.kind(p) == Some(Tk::Punct) && matches!(self.text(p), ">" | ">>" | ">>>")
    }

    /// Whether the `{` at `i`, while a signature with a return type waits for its
    /// body, belongs to that return type: it follows a punctuator that closes no list
    /// of type arguments (`): { a: 1 } {`, but not `): Promise<Map<K, V>> {`). What
    /// [`opens`](Self::opens) and the reading of a load of no literal
    /// (`specifier::written`) read; the index reads [`typed_brace`](Self::typed_brace).
    fn signature_type_brace(&self, i: usize) -> bool {
        i.checked_sub(1)
            .is_some_and(|p| self.kind(p) == Some(Tk::Punct) && !self.closes_type_arguments(p))
    }

    /// The `{` of the body of the `class`, `interface` or `enum` at `k`: the first
    /// `{` at its depth after its name, its type parameters and its heritage clause,
    /// whose groups `( … )` and `[ … ]` are stepped over whole and whose lists of
    /// type arguments after a name are stepped over by
    /// [`skip_angles`](Self::skip_angles) (`class C<T> extends mixin(A) implements
    /// I<{ a: 1 }> {`). None when a token no head of such a body holds comes first
    /// (a `;`, a `}`, an `=`, a string), or another `class`, `interface` or `enum`
    /// (so each token is read for one keyword at most), or the end.
    fn body_of(&self, k: usize) -> Option<usize> {
        let mut j = k + 1;
        while j < self.t.len() {
            match self.kind(j) {
                Some(Tk::Open(Delim::Brace)) => return Some(j),
                Some(Tk::Open(Delim::Paren | Delim::Bracket)) => j = self.skip(j),
                Some(Tk::Ident) if !self.after_dot(j) && CLASS_KEYWORDS.contains(&self.text(j)) => {
                    return None;
                }
                Some(Tk::Ident) => j += 1,
                Some(Tk::Punct) => match self.text(j) {
                    "<" if self.kind(j - 1) == Some(Tk::Ident) => match self.skip_angles(j) {
                        Angles::Ends(after) => j = after,
                        Angles::NoList | Angles::TooLong => return None,
                    },
                    "." | "?." | "," | "!" => j += 1,
                    _ => return None,
                },
                _ => return None,
            }
        }
        None
    }

    /// The `:` of the head that starts with the name at `i`, which starts a statement
    /// of a list that ends before `hi`: of a `case …` or `default`, the first `:` of
    /// the head at its depth (`usize::MAX` when none is found, [`case_colon`](Self::case_colon));
    /// of a label (`outer:`), the `:` after it; none for any other name. The one
    /// statement of the rule: the index of a level and the reading of a load of no
    /// literal (`specifier::written`) read it.
    fn statement_colon(&self, i: usize, hi: usize) -> Option<usize> {
        if self.after_dot(i) {
            return None;
        }
        match self.text(i) {
            "case" | "default" => Some(self.case_colon(i + 1, hi)),
            word if !KEYWORDS.contains(&word) && self.is_punct(i + 1, ":") => Some(i + 1),
            _ => None,
        }
    }

    /// The parameters of a function whose `function` is at `i`: its `(`, after its
    /// `*`, name and type parameters.
    fn function_params(&self, i: usize) -> Option<usize> {
        let mut j = i + 1;
        if self.is_punct(j, "*") {
            j += 1;
        }
        if self.kind(j) == Some(Tk::Ident) {
            j += 1;
        }
        if self.is_punct(j, "<") {
            let Angles::Ends(after) = self.skip_angles(j) else {
                return None;
            };
            j = after;
        }
        (self.kind(j) == Some(Tk::Open(Delim::Paren))).then_some(j)
    }

    /// The token after a function whose `function` is at `i`, its body with it.
    fn skip_function(&self, i: usize, hi: usize) -> usize {
        let Some(open) = self.function_params(i) else {
            return i + 1;
        };
        let params = self.t.partner(open);
        match self.body_after(params + 1, hi) {
            Some(body) => self.t.partner(body) + 1,
            None => params + 1,
        }
    }

    /// The `:` that ends the head of a `case` from `from`, before `hi`; none
    /// (`usize::MAX`) when a `;`, another `case` or the end comes first.
    fn case_colon(&self, from: usize, hi: usize) -> usize {
        let mut questions = 0_usize;
        let mut k = from;
        while k < hi {
            match self.kind(k) {
                Some(Tk::Punct) => match self.text(k) {
                    "?" => questions += 1,
                    ":" if questions == 0 => return k,
                    ":" => questions -= 1,
                    ";" => return usize::MAX,
                    _ => {}
                },
                Some(Tk::Ident) if matches!(self.text(k), "case" | "default") => {
                    return usize::MAX;
                }
                _ => {}
            }
            k = self.skip(k);
        }
        usize::MAX
    }

    /// The chain of a call of a helper that starts at `i` (the rules on the page of
    /// the module).
    fn chain(&self, i: usize) -> Chain {
        let (mut callee, mut j) = match self.kind(i) {
            Some(Tk::Ident) => (self.text(i).to_owned(), i + 1),
            Some(Tk::Open(Delim::Paren)) => ("(…)".to_owned(), self.t.partner(i) + 1),
            Some(Tk::Open(Delim::Bracket)) => ("[…]".to_owned(), self.t.partner(i) + 1),
            _ => {
                return Chain {
                    end: i + 1,
                    helper: false,
                    callee: String::new(),
                };
            }
        };
        let mut members: Vec<usize> = Vec::new();
        let mut called = false;
        loop {
            if (self.is_punct(j, ".") || self.is_punct(j, "?."))
                && self.kind(j + 1) == Some(Tk::Ident)
            {
                if !called {
                    if members.len() < 2 {
                        members.push(j + 1);
                    }
                    if callee.len() < 64 {
                        callee.push('.');
                        callee.push_str(self.text(j + 1));
                    }
                }
                j += 2;
            } else if self.is_punct(j, "!")
                && (self.is_punct(j + 1, ".") || self.kind(j + 1) == Some(Tk::Open(Delim::Paren)))
            {
                j += 1;
            } else if let Some(close) = self.group(j, Delim::Paren) {
                called = true;
                j = close + 1;
            } else if let Some(close) = self.group(j, Delim::Bracket) {
                if !called && callee.len() < 64 {
                    callee.push_str("[…]");
                }
                j = close + 1;
            } else if matches!(self.kind(j), Some(Tk::Template | Tk::TemplateHead)) {
                called = true;
                j = self.skip(j);
            } else {
                break;
            }
        }
        let root = if self.kind(i) == Some(Tk::Ident) {
            self.text(i)
        } else {
            ""
        };
        let member = |k: usize| members.get(k).map_or("", |m| self.text(*m));
        let harmless = HARMLESS.contains(&root)
            || (root == "test"
                && (PLAYWRIGHT_HARMLESS.contains(&member(0))
                    || (member(0) == "describe" && member(1) == "configure")));
        Chain {
            end: j,
            helper: called && !harmless,
            callee: bounded(&callee, 60),
        }
    }

    /// The test call whose callee starts at `i` (the rules on the page of the
    /// module), and the token after it; none when there is none there.
    fn test_call(&self, i: usize) -> Option<(Call, usize)> {
        let word = self.text(i);
        let mut role = if DESCRIBES.contains(&word) {
            Role::Describe
        } else if TESTS.contains(&word) {
            Role::Test
        } else {
            return None;
        };
        if self.after_dot(i)
            || (i > 0 && (self.is_word(i - 1, "function") || self.is_word(i - 1, "class")))
        {
            return None;
        }
        let mut j = i + 1;
        let mut playwright = false;
        let mut annotation = false;
        let mut first = true;
        while self.is_punct(j, ".") && self.kind(j + 1) == Some(Tk::Ident) {
            let member = self.text(j + 1);
            if first && word == "test" && member == "describe" {
                role = Role::Describe;
                playwright = true;
                first = false;
                j += 2;
                continue;
            }
            first = false;
            let modifier = if playwright {
                PLAYWRIGHT_DESCRIBE_MODIFIERS.contains(&member)
            } else {
                MODIFIERS.contains(&member)
                    || (role == Role::Test && TEST_MODIFIERS.contains(&member))
            };
            if modifier {
                // Only Playwright's `test` has annotations.
                annotation |= word == "test" && role == Role::Test && ANNOTATIONS.contains(&member);
                j += 2;
            } else if !playwright && matches!(member, "skipIf" | "runIf") {
                j = self.group(j + 2, Delim::Paren)? + 1;
            } else if !playwright && member == "each" {
                j += 2;
                if let Some(close) = self.group(j, Delim::Paren) {
                    j = close + 1;
                } else if matches!(self.kind(j), Some(Tk::Template | Tk::TemplateHead)) {
                    j = self.skip(j);
                }
                if let Some(close) = self.group(j, Delim::Paren) {
                    j = close + 1;
                }
                return Some((Call::Each(role), j));
            } else {
                return None;
            }
        }
        if self.is_punct(j, "<") {
            match self.skip_angles(j) {
                Angles::Ends(after) => j = after,
                Angles::NoList => return None,
                // A test may be there: its call is not read, and is told so.
                Angles::TooLong => return Some((Call::TooLong(role), j + 1)),
            }
        }
        let close = self.group(j, Delim::Paren)?;
        let first_arg = j + 1;
        let comma = self.next_comma(first_arg, close);
        let title = if comma == first_arg + 1 {
            match self.kind(first_arg) {
                Some(Tk::Str) => decode(strip_ends(self.text(first_arg)), false),
                Some(Tk::Template) => decode(strip_ends(self.text(first_arg)), true),
                _ => None,
            }
        } else {
            None
        };
        if title.is_none() && annotation && self.annotation_args(first_arg, comma, close) {
            return Some((Call::Harmless, close + 1));
        }
        let body = match role {
            Role::Describe => self.callback(comma, close),
            Role::Test => Body::None,
        };
        Some((
            Call::Made {
                role,
                close,
                title,
                body,
            },
            close + 1,
        ))
    }

    /// The first `,` at the top of the arguments from `from` to `close`, or
    /// `close`.
    fn next_comma(&self, from: usize, close: usize) -> usize {
        let mut k = from;
        while k < close && !self.is_punct(k, ",") {
            k = self.skip(k);
        }
        k
    }

    /// Whether the arguments of a call of Playwright's `test.skip` (and its kin) from
    /// `first` to `close`, its first ending at `comma`, are those of an annotation,
    /// not of a test whose title is not literal: none; a callback first
    /// (`({ browserName }) => …`); or a first argument that is no string or
    /// template, then a literal description and nothing more (`isMobile, "why"`).
    /// One argument that is not a callback (`test.skip(name)`) may be a title.
    fn annotation_args(&self, first: usize, comma: usize, close: usize) -> bool {
        if first >= close {
            return true;
        }
        let mut k = first;
        let mut callback = self.is_word(first, "function")
            || (self.is_word(first, "async") && self.is_word(first + 1, "function"));
        while k < comma && !callback {
            callback = self.is_punct(k, "=>");
            k = self.skip(k);
        }
        if callback {
            return true;
        }
        if comma >= close
            || matches!(
                self.kind(first),
                Some(Tk::Str | Tk::Template | Tk::TemplateHead)
            )
        {
            return false;
        }
        let second = comma + 1;
        self.next_comma(second, close) == second + 1
            && second + 1 == close
            && matches!(self.kind(second), Some(Tk::Str | Tk::Template))
    }

    /// The body of the callback among the arguments after the title of a
    /// `describe`, from the `,` at `comma` to the `)` at `close`.
    fn callback(&self, comma: usize, close: usize) -> Body {
        if comma >= close {
            return Body::None;
        }
        let mut m = comma + 1;
        while m < close {
            if self.is_word(m, "function")
                && let Some(open) = self.function_params(m)
                && let Some(body) = self.body_after(self.t.partner(open) + 1, close)
            {
                return Body::Brace(body);
            }
            if self.is_punct(m, "=>") && self.kind(m + 1) == Some(Tk::Open(Delim::Brace)) {
                return Body::Brace(m + 1);
            }
            m = self.skip(m);
        }
        if close == comma + 1 {
            // A `,` that ends the list, and nothing after it.
            Body::None
        } else {
            Body::Unreadable
        }
    }

    /// The index of the file: the top level, and the body of every `describe` with
    /// a literal title and a readable callback, each scanned once.
    fn index(&self) -> Vec<Level> {
        let mut levels = vec![Level::default()];
        let mut queue = Queue {
            next_id: 1,
            work: vec![(0, 0, self.t.len())],
            at: 0,
            parents: Vec::new(),
        };
        while let Some((id, lo, hi)) = queue.work.pop() {
            let mut level = Level::default();
            queue.at = id;
            self.scan(lo, hi, &mut level, &mut queue);
            levels.resize_with(queue.next_id.max(levels.len()), Level::default);
            if let Some(slot) = levels.get_mut(id) {
                *slot = level;
            }
        }
        for (id, parent) in queue.parents {
            if let Some(level) = levels.get_mut(id) {
                level.parent = Some(parent);
            }
        }
        levels
    }

    /// The token after a unit whose last token is at `last`: past the `;` after it,
    /// when one is.
    fn past_unit(&self, last: usize) -> usize {
        if self.is_punct(last + 1, ";") {
            last + 2
        } else {
            last + 1
        }
    }

    /// Indexes the level of tokens `lo..hi` into `level`, with the blocks of its
    /// statements, in the order of the file: one loop over its tokens, a group not
    /// read being one; each `describe` it holds with a body is given the next id
    /// and left in `queue`.
    fn scan(&self, lo: usize, hi: usize, level: &mut Level, queue: &mut Queue) {
        let mut i = lo;
        let mut colon = usize::MAX;
        while i < hi {
            match self.kind(i) {
                Some(Tk::Open(Delim::Brace))
                    if self.opens(i, &Around::level(lo, colon)) == Opens::LevelBlock =>
                {
                    i += 1;
                }
                Some(Tk::Close(Delim::Brace)) => i += 1,
                Some(Tk::Open(Delim::Paren | Delim::Bracket))
                    if self.starts_statement(i, lo, colon) =>
                {
                    let chain = self.chain(i);
                    if chain.helper {
                        level.helpers.add(Maker {
                            what: What::Helper,
                            at: narrow(i),
                        });
                    }
                    i = chain.end.max(i + 1);
                }
                Some(Tk::Ident) => i = self.scan_word(i, (lo, hi), &mut colon, level, queue),
                _ => i = self.skip(i),
            }
        }
    }

    /// Indexes what starts with the name at `i` on a level, and gives the token
    /// after it; the level is the tokens `lo..hi`.
    fn scan_word(
        &self,
        i: usize,
        (lo, hi): (usize, usize),
        colon: &mut usize,
        level: &mut Level,
        queue: &mut Queue,
    ) -> usize {
        if self.after_dot(i) {
            return i + 1;
        }
        let word = self.text(i);
        if word == "function" {
            return self.skip_function(i, hi);
        }
        if let Some((call, end)) = self.test_call(i) {
            let at = narrow(i);
            // A test call or a `describe` call is a unit, with the `;` after it; an
            // annotation, and a call not read (its type arguments too long), are not.
            let unit = match &call {
                Call::Made { role, close, .. } => Some((*role, self.past_unit(*close))),
                Call::Each(role) => Some((*role, self.past_unit(end.saturating_sub(1)))),
                Call::Harmless | Call::TooLong(_) => None,
            };
            let mut body_level = None;
            match call {
                Call::Made {
                    role, title: None, ..
                } => level.roles[role.slot()].add(Maker {
                    what: What::NotLiteral,
                    at,
                }),
                Call::Made {
                    role: Role::Test,
                    close,
                    title: Some(title),
                    ..
                } => level
                    .tests
                    .entry(title)
                    .or_default()
                    .push((at, narrow(close))),
                Call::Made {
                    role: Role::Describe,
                    title: Some(title),
                    body,
                    ..
                } => match body {
                    Body::Brace(brace) => {
                        let id = queue.next_id;
                        queue.next_id += 1;
                        queue.work.push((id, brace + 1, self.t.partner(brace)));
                        queue.parents.push((id, queue.at));
                        body_level = Some(id);
                        level
                            .describes
                            .entry(title)
                            .or_default()
                            .push(Child::Level(id));
                    }
                    Body::Unreadable => level
                        .describes
                        .entry(title)
                        .or_default()
                        .push(Child::Unreadable(at)),
                    Body::None => {}
                },
                Call::Each(role) => level.roles[role.slot()].add(Maker {
                    what: What::Each,
                    at,
                }),
                Call::TooLong(role) => level.roles[role.slot()].add(Maker {
                    what: What::TooLong,
                    at,
                }),
                Call::Harmless => {}
            }
            if let Some((role, past)) = unit {
                level.units.push(Unit {
                    role,
                    start: at,
                    end: narrow(past),
                    body: body_level,
                });
            }
            return end;
        }
        // A keyword is looked at before the start of a statement is, which walks
        // back over `await`s: a run of them is walked once, not once each.
        let case = matches!(word, "case" | "default");
        if (KEYWORDS.contains(&word) && !case) || !self.starts_statement(i, lo, *colon) {
            return i + 1;
        }
        if let Some(found) = self.statement_colon(i, hi) {
            *colon = found;
            // A label's name and `:`; a case's word alone.
            return if case { i + 1 } else { i + 2 };
        }
        let chain = self.chain(i);
        if chain.helper {
            level.helpers.add(Maker {
                what: What::Helper,
                at: narrow(i),
            });
        }
        chain.end.max(i + 1)
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use sha2::{Digest, Sha256};
    use whyshelf_core::domain::shelf::artifact::{ArtifactState, LinePrefix, NamePrefix, Untold};

    use whyshelf_core::domain::nonempty::NonEmptySet;

    use super::super::conformance;
    use super::super::file::ScanLimits;
    use super::super::test_held::MAX_HELD_FETCHES;
    use super::*;

    fn n(text: &str) -> ArtifactName {
        ArtifactName::new(text).unwrap()
    }

    /// The bound of bytes of the files of the conformance test.
    const MAX_TEST_FILE: u64 = 256;

    /// The tests of the conformance test: one, one in a `describe`, twins, and one
    /// whose title holds a `:`.
    const TESTS: &str = "test(\"one\", () => {\n  expect(1).toBe(1);\n});\n\ndescribe(\"group\", () => {\n  it(\"inner\", () => {});\n});\n\ntest(\"twin\", () => {});\ntest(\"twin\", () => {});\n\ntest(\"a:b\", () => {});\n";

    /// The hook of the conformance test: the tests above, a file that cannot be read,
    /// one past the bound, one that nests one past the depth, and a link out of the
    /// root.
    struct Tests;

    impl conformance::Hook for Tests {
        fn space(&self) -> &'static str {
            JS_TEST_SPACE
        }

        fn source(&self) -> &'static str {
            include_str!("js_test.rs")
        }

        fn bounds(&self) -> Vec<&'static str> {
            vec!["a file"]
        }

        fn unread(&self) -> conformance::Unread {
            conformance::Unread::CannotTell
        }

        fn walks_nesting(&self) -> bool {
            true
        }

        fn lists(&self) -> bool {
            false
        }

        fn places(&self) -> bool {
            true
        }

        fn adapter_at(&self, dir: &Path) -> super::super::Adapter {
            super::super::Adapter::JsTest(JsTestSpace {
                max_file: MAX_TEST_FILE,
                ..JsTestSpace::new(dir.to_path_buf())
            })
        }

        /// It reads the files of tests themselves.
        async fn basis(&self, _: &Path) -> conformance::Basis {
            conformance::Basis::Sources
        }

        async fn tree(&self, dir: &Path) -> conformance::Tree {
            let root = dir.join("root");
            write(&root, "src/a.test.ts", TESTS).await;
            write(&root, "src/locked.test.ts", "test(\"t\", () => {});\n").await;
            let pad = "/".repeat(usize::try_from(MAX_TEST_FILE).unwrap());
            write(
                &root,
                "src/big.test.ts",
                &format!("test(\"t\", () => {{}});\n{pad}\n"),
            )
            .await;
            let deep = format!(
                "test(\"t\", () => {{ {}{} }});\n",
                "(".repeat(MAX_DEPTH),
                ")".repeat(MAX_DEPTH)
            );
            write(&root, "src/deep.test.ts", &deep).await;

            let mut tree = conformance::Tree::of(self.adapter_at(&root));
            tree.present = vec![n("src/a.test.ts::one"), n("src/a.test.ts::group::inner")];
            tree.absent = vec![n("src/a.test.ts::missing"), n("src/none.test.ts::t")];
            tree.not_names = vec![
                n("src/a.test.ts"),
                n("src/a.txt::t"),
                n("src/a.test.ts::a\\b"),
            ];
            // A test lives in the file it names, there or not.
            let only = |file: &str| {
                Placement::Only(NonEmptySet::new(file.parse::<RelPath>().unwrap(), []))
            };
            tree.placed = vec![
                (n("src/a.test.ts::group::inner"), only("src/a.test.ts")),
                (n("src/none.test.ts::t"), only("src/none.test.ts")),
            ];
            tree.over_bytes = vec![conformance::OverBytes::Name {
                bound: "a file",
                name: n("src/big.test.ts::t"),
            }];
            tree.too_deep = Some(n("src/deep.test.ts::t"));
            tree.two_things = Some(n("src/a.test.ts::twin"));
            tree.spellings = Some((n("src/a.test.ts::a:b"), n("src/a.test.ts::a\\:b")));
            tree.prefix = Some((
                PrefixMove::new(
                    NamePrefix::new("src/a.test.ts::group").unwrap(),
                    NamePrefix::new("src/a.test.ts::suite").unwrap(),
                )
                .unwrap(),
                n("src/a.test.ts::group::inner"),
                n("src/a.test.ts::suite::inner"),
            ));
            // The walk of what one test holds has a bound of its own: a chain of helper
            // modules one past it, which a test reaches from its first, and two tests
            // that reach its last three, one named before that test and one after it.
            let chain = MAX_HELD_FETCHES + 1;
            for i in 0..chain {
                let next = if i + 1 < chain {
                    format!("import \"./f{}\";\n", i + 1)
                } else {
                    String::new()
                };
                write(
                    &root,
                    &format!("src/testing/f{i}.ts"),
                    &format!("{next}export const f{i} = {i};\n"),
                )
                .await;
            }
            let loads = |first: usize| {
                format!("import \"../testing/f{first}\";\ntest(\"t\", () => {{}});\n")
            };
            write(&root, "src/held/a.test.ts", &loads(chain - 3)).await;
            write(&root, "src/held/b.test.ts", &loads(0)).await;
            write(&root, "src/held/c.test.ts", &loads(chain - 3)).await;
            tree.held = Some(conformance::HeldCase {
                past: n("src/held/b.test.ts::t"),
                beside: vec![n("src/held/a.test.ts::t"), n("src/held/c.test.ts::t")],
            });
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                write(dir, "outside/x.test.ts", "test(\"t\", () => {});\n").await;
                // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
                tokio::fs::symlink(dir.join("outside"), root.join("out"))
                    .await
                    .unwrap();
                tree.outside = Some(n("out/x.test.ts::t"));
                // A test read through a link inside the root lives in the link and in
                // the file it leads to.
                // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
                tokio::fs::symlink("a.test.ts", root.join("src/link.test.ts"))
                    .await
                    .unwrap();
                tree.present.push(n("src/link.test.ts::one"));
                let both = NonEmptySet::new(
                    "src/a.test.ts".parse::<RelPath>().unwrap(),
                    ["src/link.test.ts".parse::<RelPath>().unwrap()],
                );
                tree.placed
                    .push((n("src/link.test.ts::one"), Placement::Only(both)));
                tree.linked = Some(n("src/link.test.ts::one"));
                let locked = root.join("src/locked.test.ts");
                // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
                tokio::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000))
                    .await
                    .unwrap();
                // Run as a user every file opens to (root), it is no name to test.
                // arch-lint: allow(readers-read-through-the-state) reason="a test asks whether its tree locks a file"
                if tokio::fs::File::open(&locked).await.is_err() {
                    tree.unreadable = Some(n("src/locked.test.ts::t"));
                }
            }
            tree
        }
    }

    #[tokio::test]
    async fn the_adapter_keeps_the_contract_of_an_adapter() {
        conformance::check(&Tests).await;
    }

    fn asks(names: &[&str]) -> SpaceAsks {
        names
            .iter()
            .map(|t| (n(t), BTreeSet::from([Comparison::Bytes])))
            .collect()
    }

    pub(super) async fn write(dir: &Path, at: &str, text: &str) {
        let full = dir.join(at);
        if let Some(parent) = full.parent() {
            // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
            tokio::fs::create_dir_all(parent).await.unwrap();
        }
        // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
        tokio::fs::write(full, text).await.unwrap();
    }

    async fn text(root: &Path, name: &str) -> Option<String> {
        JsTestSpace::new(root.to_path_buf())
            .current(&n(name))
            .await
            .unwrap()
            .map(|b| String::from_utf8(b).unwrap())
    }

    pub(super) async fn reading(root: &Path, name: &str) -> ArtifactReading {
        let found = JsTestSpace::new(root.to_path_buf())
            .resolve(&asks(&[name]))
            .await
            .unwrap();
        found[&n(name)].clone()
    }

    pub(super) async fn unknown_why(root: &Path, name: &str) -> String {
        match reading(root, name).await.state(&Comparison::Bytes) {
            ArtifactState::Unknown(Untold::Said(why)) => why.as_str().to_owned(),
            other => panic!("{name}: {other:?}"),
        }
    }

    /// What the test of `titles` (the describes, then the test) comes to in the
    /// source `text` of a file at `file`: the text of its call alone (version 1).
    fn in_file(file: &str, text: &str, titles: &[&str]) -> Found {
        let (test, describes) = titles.split_last().unwrap();
        let wanted = [Wanted {
            describes: describes.iter().map(|d| (*d).to_owned()).collect(),
            test: (*test).to_owned(),
        }];
        let path: RelPath = file.parse().unwrap();
        match look_up(&path, text.as_bytes().to_vec(), &wanted, Holding::Own).remove(0) {
            Looked::Found(found) => found,
            Looked::Holding(_) => panic!("{titles:?}: nothing is held under version 1"),
        }
    }

    /// The text of the test call of `name` under version 1 (what is held left out),
    /// as the project at `root` is.
    async fn own_text(root: &Path, name: &str) -> Option<String> {
        JsTestSpace::new(root.to_path_buf())
            .current_at(Side::After, &n(name), Holding::Own)
            .await
            .unwrap()
            .map(|b| String::from_utf8(b).unwrap())
    }

    /// The frames of a text that holds more than its call, each as its mark (`@`,
    /// `=`, `!`), its path, and what it carries (the text, the hex, or nothing), read
    /// by the lengths they carry.
    fn frames(text: &str) -> Vec<(char, String, String)> {
        let mut out = Vec::new();
        let mut rest = text;
        while !rest.is_empty() {
            let mark = rest[..3]
                .chars()
                .nth(1)
                .unwrap_or_else(|| panic!("{rest:?}"));
            let (count, after) = rest[3..].split_once(' ').unwrap();
            let path_len: usize = count.parse().unwrap();
            match mark {
                '@' => {
                    let (count, after) = after.split_once(' ').unwrap();
                    let text_len: usize = count.parse().unwrap();
                    let path = &after[..path_len];
                    assert_eq!(&after[path_len..=path_len], "\n", "{rest:?}");
                    let body = &after[path_len + 1..path_len + 1 + text_len];
                    out.push(('@', path.to_owned(), body.to_owned()));
                    rest = &after[path_len + 1 + text_len..];
                }
                '=' => {
                    let path = &after[..path_len];
                    let hex = &after[path_len + 1..path_len + 65];
                    out.push(('=', path.to_owned(), hex.to_owned()));
                    rest = &after[path_len + 66..];
                }
                '!' => {
                    let path = &after[..path_len];
                    out.push(('!', path.to_owned(), String::new()));
                    rest = &after[path_len + 1..];
                }
                other => panic!("no frame starts with {other:?}: {rest:?}"),
            }
        }
        out
    }

    /// The marks and paths of the frames of `text`.
    fn framed(text: &str) -> Vec<(char, String)> {
        frames(text)
            .into_iter()
            .map(|(mark, path, _)| (mark, path))
            .collect()
    }

    /// The mark and path of a frame, as [`framed`] gives it.
    fn f(mark: char, path: &str) -> (char, String) {
        (mark, path.to_owned())
    }

    /// The same, in a `.test.ts` file.
    fn in_source(text: &str, titles: &[&str]) -> Found {
        in_file("t.test.ts", text, titles)
    }

    fn text_of(text: &str, titles: &[&str]) -> String {
        match in_source(text, titles) {
            Found::Text(t) => t,
            other => panic!("{titles:?}: {other:?}"),
        }
    }

    fn cannot_tell(found: &Found) -> String {
        match found {
            Found::CannotTell(why) => why.to_string(),
            other => panic!("{other:?}"),
        }
    }

    /// The kinds and texts of the tokens of `src`, read as a file that may hold JSX
    /// when `jsx`.
    fn tokens_as(src: &str, jsx: bool) -> Vec<(Tk, String)> {
        let lexed = Lexer::run(src, jsx).unwrap();
        (0..lexed.t.len())
            .map(|i| (lexed.t.t[i].kind, lexed.text(i).to_owned()))
            .collect()
    }

    fn tokens(src: &str) -> Vec<(Tk, String)> {
        tokens_as(src, false)
    }

    fn regexes_as(src: &str, jsx: bool) -> Vec<String> {
        tokens_as(src, jsx)
            .into_iter()
            .filter(|(k, _)| *k == Tk::Regex)
            .map(|(_, t)| t)
            .collect()
    }

    fn regexes(src: &str) -> Vec<String> {
        regexes_as(src, false)
    }

    const SOURCE: &str = r#"import { describe, it, test, expect, beforeEach } from "vitest";

// A comment at the top.
const helper = (x: number) => x + 1;

describe("basket", () => {
  beforeEach(() => {
    reset();
  });

  it("adds an item", () => {
    // A comment inside.
    expect(helper(1)).toBe(2);
  });

  it.only('keeps the order', async () => {
    expect([1, 2].map(helper)).toEqual([2, 3]);
  });

  describe(`nested`, function () {
    test.skip("is skipped", () => {});
    test.concurrent("runs at once", () => {});
    test.skipIf(process.env.CI)("unless on CI", () => {});
    it.runIf(true).concurrent("only when run", () => {});
    it.todo("is to do");
  });
});

test("Cart A \x42 \"q\"", () => {
  expect(1 / 2 / 3).toBeLessThan(1);
});

test('a \\ b', () => {});
"#;

    #[test]
    fn the_adapter_offers_the_preset_js_test_for_its_space() {
        assert_eq!(
            presets(),
            BuiltinPresets::from([(
                PresetName::new(JS_TEST_PRESET).unwrap(),
                PresetValues {
                    space: Some("js-test".to_owned()),
                    compare: Some("bytes".to_owned()),
                    ignore: None,
                    means: Some(Propagation::Depends),
                }
            )])
        );
        assert_eq!(MAX_FILE_BYTES, ScanLimits::default().file_bytes);
        assert_eq!(std::mem::size_of::<Token>(), 12);
    }

    /// The built-in presets of the space as released, `(name, space, compare,
    /// ignore, means)`: a row is never changed, and a preset of a new name adds one.
    type PresetRow = (
        &'static str,
        &'static str,
        &'static str,
        Option<&'static [&'static str]>,
        Propagation,
    );
    const PRESETS: &[PresetRow] = &[("js-test", "js-test", "bytes", None, Propagation::Depends)];

    #[test]
    fn the_built_in_presets_of_js_test_keep_their_values() {
        let fixed: BuiltinPresets = PRESETS
            .iter()
            .map(|(name, space, compare, ignore, means)| {
                let values = PresetValues {
                    space: Some((*space).to_owned()),
                    compare: Some((*compare).to_owned()),
                    ignore: ignore.map(|i| i.iter().map(|p| (*p).to_owned()).collect()),
                    means: Some(*means),
                };
                (PresetName::new(name).unwrap(), values)
            })
            .collect();
        assert_eq!(fixed.len(), PRESETS.len(), "a name of two rows");
        assert_eq!(
            presets(),
            fixed,
            "a built-in preset's values are fixed once released: add a preset of a new name instead"
        );
    }

    /// The SHA-256 of `bytes` in hex, of no kind and no version: what a golden row
    /// holds.
    fn sha256_hex(bytes: &[u8]) -> String {
        Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    /// What a golden row expects a fixture to be extracted as: the SHA-256 of the
    /// text, or the text itself, which the test hashes and compares, so that a change
    /// is shown as text.
    enum Expected {
        Sha(&'static str),
        Text(&'static str),
        /// A text that holds a file by its bytes: `before`, the lower-hex SHA-256 the
        /// test makes of `bytes` (what it writes the file with), then `after`. Every
        /// other byte of it is a literal.
        TextSha {
            before: &'static str,
            bytes: &'static str,
            after: &'static str,
        },
    }

    /// The bytes of the fixture a golden row holds by its bytes.
    const N_JSON: &str = "{\"n\": 1}\n";

    impl Expected {
        /// The text a row of text expects; none for a row of a hash.
        fn text(&self) -> Option<String> {
            match self {
                Self::Sha(_) => None,
                Self::Text(text) => Some((*text).to_owned()),
                Self::TextSha {
                    before,
                    bytes,
                    after,
                } => Some(format!("{before}{}{after}", sha256_hex(bytes.as_bytes()))),
            }
        }
    }

    /// What the space extracted of each fixture, by the version of
    /// [`INTERPRETATION`] it was fixed at, `(version, fixture, expected)`. Append
    /// only: a row of a past version is kept, and a change adds the rows of a new
    /// version. The rows of version 1 are checked against version 1 as the space
    /// keeps it ([`EARLIER`], what `resolve_earlier` reads), on every run.
    const EXTRACTED: &[(u32, &str, Expected)] = &[
        (
            1,
            "tests/basket.test.ts::basket::adds an item",
            Expected::Sha("30a247a80462546bbb7d26d82378a6dbe571822b871e8cbc33ee6dcdcfe8b454"),
        ),
        (
            1,
            "tests/basket.test.ts::basket::keeps the order",
            Expected::Sha("653681d48238ca6ee1ed8a9f3b8ebb2f266c350e287a02b4daecbac424fa59e2"),
        ),
        (
            1,
            "tests/basket.test.ts::basket::nested::is skipped",
            Expected::Sha("c1309c7c99d1481c7b87b30b4f2ecbaa539beb6c7067def7184f310487ae6a1a"),
        ),
        (
            1,
            "tests/basket.test.ts::basket::nested::runs at once",
            Expected::Sha("8f7a743974532df30125e2a9822852d27696c98b2ebd7fed9a1846f2a9dbb56b"),
        ),
        (
            1,
            "tests/basket.test.ts::basket::nested::unless on CI",
            Expected::Sha("9d28d553013b826108f6c6c36b86f78c926a5e193988eab8dab05bd521915105"),
        ),
        (
            1,
            "tests/basket.test.ts::basket::nested::only when run",
            Expected::Sha("d6d51b6d06a27250ff7cee7bd9dcdc23a6e0c310e3e8459a273e5f4180792b28"),
        ),
        (
            1,
            "tests/basket.test.ts::basket::nested::is to do",
            Expected::Sha("b7216d4d9d1009a5b87cd0a816866b409000883d83f7c6397e8f2f75daf55e16"),
        ),
        (
            1,
            "tests/basket.test.ts::Cart A B \"q\"",
            Expected::Sha("2cbd4697911b89ebe2f63baa2c90c695b1878557fe511a6babd303e530ba6a3d"),
        ),
        (
            1,
            "tests/basket.test.ts::a \\\\ b",
            Expected::Sha("a425b9bd8c1d20f61af7ddf5caa773582f3730ce1c06ef9a316fe6654d6919e8"),
        ),
        (
            1,
            "src/a.test.ts::one",
            Expected::Sha("00660ece56c2222c4134d03c65b34a8c66dae4c1cce3feec33395d49f9074c1d"),
        ),
        (
            1,
            "src/a.test.ts::group::inner",
            Expected::Sha("cca2a0ed14bdcf7fe1c9ebbaee2872917ae697d05eab68a9c8405d0cb314d6e4"),
        ),
        (
            1,
            "src/a.test.ts::twin",
            Expected::Sha("516c5adedd12cf70356649035f8625313d695055a5a1c510297388c2721a92d3"),
        ),
        (
            1,
            "src/a.test.ts::a:b",
            Expected::Sha("203ae48216bbf0e8c992859966ed92e7f78e00b1247cee4106262d18ea2a011c"),
        ),
        (
            1,
            "twins.test.ts::a",
            Expected::Sha("040bd5d33dff5d648da40f12e6ade2f2795529dc1b0765fbb62404fdc0887e62"),
        ),
        (
            1,
            "lines.test.ts::t",
            Expected::Sha("ce4c69d74c822ab10657b36d93868e4a287c98caf470e1f8508ae7390ea273a8"),
        ),
        (
            1,
            "t.test.tsx::x",
            Expected::Sha("d9ebd1821cdea9d06d699e05ef628bfa85f1cb3aa1addebd982473a1bb7be92a"),
        ),
        (
            1,
            "hooks.test.ts::d::t",
            Expected::Text("it ( \"t\" , ( ) => { } )"),
        ),
        (
            1,
            "same.test.ts::d::t",
            Expected::Text("it ( \"t\" , ( ) => { 1 ; } )\nit ( \"t\" , ( ) => { 2 ; } )"),
        ),
        (
            1,
            "web/cart.test.ts::adds",
            Expected::Text("it ( \"adds\" , ( ) => { total ( add ( two ) ) ; } )"),
        ),
        (
            1,
            "web/load.test.ts::loads",
            Expected::Text("it ( \"loads\" , ( ) => { require ( \"./load.spec.js\" ) ; } )"),
        ),
        (
            1,
            "web/data.test.ts::reads",
            Expected::Text("it ( \"reads\" , ( ) => { } )"),
        ),
        (
            1,
            "web/esm.test.ts::sums",
            Expected::Text("it ( \"sums\" , ( ) => { total ( 1 ) ; } )"),
        ),
        (
            1,
            "web/both.test.ts::both",
            Expected::Text("it ( \"both\" , ( ) => { } )"),
        ),
        (
            1,
            "web/loader.test.ts::loads",
            Expected::Text("it ( \"loads\" , ( ) => { new Loader ( ) ; } )"),
        ),
        (
            1,
            "web/sig.test.ts::types",
            Expected::Text("it ( \"types\" , ( ) => { } )"),
        ),
        (
            2,
            "tests/basket.test.ts::basket::adds an item",
            Expected::Text(concat!(
                "#@ 20 73 tests/basket.test.ts\n",
                "it ( \"adds an item\" , ( ) => { expect ( helper ( 1 ) ) . toBe ( 2 ) ; } )",
                "#@ 20 187 tests/basket.test.ts\n",
                "import { describe , it , test , expect , beforeEach } from \"vitest\" ; const helper = ( x : number ) => x + 1 ; describe ( \"basket\" , ( ) => { beforeEach ( ( ) => { reset ( ) ; } ) ; } ) ;",
            )),
        ),
        (
            2,
            "tests/basket.test.ts::basket::keeps the order",
            Expected::Text(concat!(
                "#@ 20 114 tests/basket.test.ts\n",
                "it . only ( 'keeps the order' , async ( ) => { expect ( [ 1 , 2 ] . map ( helper ) ) . toEqual ( [ 2 , 3 ] ) ; } )",
                "#@ 20 187 tests/basket.test.ts\n",
                "import { describe , it , test , expect , beforeEach } from \"vitest\" ; const helper = ( x : number ) => x + 1 ; describe ( \"basket\" , ( ) => { beforeEach ( ( ) => { reset ( ) ; } ) ; } ) ;",
            )),
        ),
        (
            2,
            "tests/basket.test.ts::basket::nested::is skipped",
            Expected::Text(concat!(
                "#@ 20 41 tests/basket.test.ts\n",
                "test . skip ( \"is skipped\" , ( ) => { } )",
                "#@ 20 230 tests/basket.test.ts\n",
                "import { describe , it , test , expect , beforeEach } from \"vitest\" ; const helper = ( x : number ) => x + 1 ; describe ( \"basket\" , ( ) => { beforeEach ( ( ) => { reset ( ) ; } ) ; describe ( `nested` , function ( ) { } ) ; } ) ;",
            )),
        ),
        (
            2,
            "tests/basket.test.ts::basket::nested::runs at once",
            Expected::Text(concat!(
                "#@ 20 49 tests/basket.test.ts\n",
                "test . concurrent ( \"runs at once\" , ( ) => { } )",
                "#@ 20 230 tests/basket.test.ts\n",
                "import { describe , it , test , expect , beforeEach } from \"vitest\" ; const helper = ( x : number ) => x + 1 ; describe ( \"basket\" , ( ) => { beforeEach ( ( ) => { reset ( ) ; } ) ; describe ( `nested` , function ( ) { } ) ; } ) ;",
            )),
        ),
        (
            2,
            "tests/basket.test.ts::basket::nested::unless on CI",
            Expected::Text(concat!(
                "#@ 20 68 tests/basket.test.ts\n",
                "test . skipIf ( process . env . CI ) ( \"unless on CI\" , ( ) => { } )",
                "#@ 20 230 tests/basket.test.ts\n",
                "import { describe , it , test , expect , beforeEach } from \"vitest\" ; const helper = ( x : number ) => x + 1 ; describe ( \"basket\" , ( ) => { beforeEach ( ( ) => { reset ( ) ; } ) ; describe ( `nested` , function ( ) { } ) ; } ) ;",
            )),
        ),
        (
            2,
            "tests/basket.test.ts::basket::nested::only when run",
            Expected::Text(concat!(
                "#@ 20 65 tests/basket.test.ts\n",
                "it . runIf ( true ) . concurrent ( \"only when run\" , ( ) => { } )",
                "#@ 20 230 tests/basket.test.ts\n",
                "import { describe , it , test , expect , beforeEach } from \"vitest\" ; const helper = ( x : number ) => x + 1 ; describe ( \"basket\" , ( ) => { beforeEach ( ( ) => { reset ( ) ; } ) ; describe ( `nested` , function ( ) { } ) ; } ) ;",
            )),
        ),
        (
            2,
            "tests/basket.test.ts::basket::nested::is to do",
            Expected::Text(concat!(
                "#@ 20 24 tests/basket.test.ts\n",
                "it . todo ( \"is to do\" )",
                "#@ 20 230 tests/basket.test.ts\n",
                "import { describe , it , test , expect , beforeEach } from \"vitest\" ; const helper = ( x : number ) => x + 1 ; describe ( \"basket\" , ( ) => { beforeEach ( ( ) => { reset ( ) ; } ) ; describe ( `nested` , function ( ) { } ) ; } ) ;",
            )),
        ),
        (
            2,
            "tests/basket.test.ts::Cart A B \"q\"",
            Expected::Text(concat!(
                "#@ 20 85 tests/basket.test.ts\n",
                "test ( \"Cart A \\x42 \\\"q\\\"\" , ( ) => { expect ( 1 / 2 / 3 ) . toBeLessThan ( 1 ) ; } )",
                "#@ 20 110 tests/basket.test.ts\n",
                "import { describe , it , test , expect , beforeEach } from \"vitest\" ; const helper = ( x : number ) => x + 1 ;",
            )),
        ),
        (
            2,
            "tests/basket.test.ts::a \\\\ b",
            Expected::Text(concat!(
                "#@ 20 30 tests/basket.test.ts\n",
                "test ( 'a \\\\ b' , ( ) => { } )",
                "#@ 20 110 tests/basket.test.ts\n",
                "import { describe , it , test , expect , beforeEach } from \"vitest\" ; const helper = ( x : number ) => x + 1 ;",
            )),
        ),
        // Every token of the file is a test's: its own file holds no frame of context,
        // and the text is the text of its call alone.
        (
            2,
            "src/a.test.ts::one",
            Expected::Text("test ( \"one\" , ( ) => { expect ( 1 ) . toBe ( 1 ) ; } )"),
        ),
        (
            2,
            "src/a.test.ts::group::inner",
            Expected::Text(concat!(
                "#@ 13 27 src/a.test.ts\n",
                "it ( \"inner\" , ( ) => { } )",
                "#@ 13 35 src/a.test.ts\n",
                "describe ( \"group\" , ( ) => { } ) ;",
            )),
        ),
        (
            2,
            "src/a.test.ts::twin",
            Expected::Text("test ( \"twin\" , ( ) => { } )\ntest ( \"twin\" , ( ) => { } )"),
        ),
        (
            2,
            "src/a.test.ts::a:b",
            Expected::Text("test ( \"a:b\" , ( ) => { } )"),
        ),
        (
            2,
            "twins.test.ts::a",
            Expected::Text("test ( 'a' , ( ) => { 1 ; } )\ntest . skip ( 'a' , ( ) => { 2 ; } )"),
        ),
        (
            2,
            "lines.test.ts::t",
            Expected::Text("it ( 't' , ( ) => { return\nv ; } )"),
        ),
        (
            2,
            "t.test.tsx::x",
            Expected::Text(
                "it ( 'x' , ( ) => { render ( < Wrap { ... props } / > ) ; expect ( a / b ) . toBe ( 1 ) ; } )",
            ),
        ),
        // The hooks of the file and of the `describe` on the way; the `describe` off
        // the way cut with its hook.
        (
            2,
            "hooks.test.ts::d::t",
            Expected::Text(concat!(
                "#@ 13 23 hooks.test.ts\n",
                "it ( \"t\" , ( ) => { } )",
                "#@ 13 122 hooks.test.ts\n",
                "const seed = 1 ; beforeEach ( ( ) => { seed ; } ) ; describe ( \"d\" , ( ) => { beforeEach ( ( ) => { open ( ) ; } ) ; } ) ;",
            )),
        ),
        // Two `describe`s of one title that hold the test are both on its way; a third,
        // which does not hold it, is cut.
        (
            2,
            "same.test.ts::d::t",
            Expected::Text(concat!(
                "#@ 12 55 same.test.ts\n",
                "it ( \"t\" , ( ) => { 1 ; } )\nit ( \"t\" , ( ) => { 2 ; } )",
                "#@ 12 139 same.test.ts\n",
                "describe ( \"d\" , ( ) => { beforeEach ( ( ) => { one ( ) ; } ) ; } ) ; describe ( \"d\" , ( ) => { beforeEach ( ( ) => { two ( ) ; } ) ; } ) ;",
            )),
        ),
        // A constant of the file, a module of the test side, a package and a module
        // tried (not held), the manual mock of a module mocked, and a path of the
        // test side that holds no file; the frames of other files in the order of
        // their paths.
        (
            2,
            "web/cart.test.ts::adds",
            Expected::Text(concat!(
                "#@ 16 50 web/cart.test.ts\n",
                "it ( \"adds\" , ( ) => { total ( add ( two ) ) ; } )",
                "#@ 16 181 web/cart.test.ts\n",
                "import { it } from \"vitest\" ; import { total } from \"./test-utils\" ; import { add } from \"../src/cart\" ; import \"./fixtures/later.css\" ; vi . mock ( \"../src/api\" ) ; const two = 2 ;",
                "#@ 20 29 src/__mocks__/api.ts\n",
                "export const get = ( ) => 0 ;",
                "#! 22 web/fixtures/later.css\n",
                "#@ 17 42 web/test-utils.ts\n",
                "export const total = ( n : number ) => n ;",
            )),
        ),
        // No context of its own file (every token is its test's), a file of the test
        // side by the word `spec`.
        (
            2,
            "web/load.test.ts::loads",
            Expected::Text(concat!(
                "#@ 16 58 web/load.test.ts\n",
                "it ( \"loads\" , ( ) => { require ( \"./load.spec.js\" ) ; } )",
                "#@ 16 22 web/load.spec.js\n",
                "module . exports = 1 ;",
            )),
        ),
        // A fixture of the test side that the space does not lex, held by its bytes.
        (
            2,
            "web/data.test.ts::reads",
            Expected::TextSha {
                before: concat!(
                    "#@ 16 27 web/data.test.ts\n",
                    "it ( \"reads\" , ( ) => { } )",
                    "#@ 16 28 web/data.test.ts\n",
                    "import \"./fixtures/n.json\" ;",
                    "#= 19 web/fixtures/n.json ",
                ),
                bytes: N_JSON,
                after: "\n",
            },
        ),
        // A helper imported by a JavaScript ending, whose file has the TypeScript
        // ending: held from that file.
        (
            2,
            "web/esm.test.ts::sums",
            Expected::Text(concat!(
                "#@ 15 40 web/esm.test.ts\n",
                "it ( \"sums\" , ( ) => { total ( 1 ) ; } )",
                "#@ 15 41 web/esm.test.ts\n",
                "import { total } from \"./test-utils.js\" ;",
                "#@ 17 42 web/test-utils.ts\n",
                "export const total = ( n : number ) => n ;",
            )),
        ),
        // The file as written and both its TypeScript substitutes, all there: each
        // held, in the order of their paths.
        (
            2,
            "web/both.test.ts::both",
            Expected::Text(concat!(
                "#@ 16 26 web/both.test.ts\n",
                "it ( \"both\" , ( ) => { } )",
                "#@ 16 25 web/both.test.ts\n",
                "import \"./testing/h.js\" ;",
                "#@ 16 22 web/testing/h.js\n",
                "module . exports = 1 ;",
                "#@ 16 20 web/testing/h.ts\n",
                "export const h = 1 ;",
                "#@ 17 20 web/testing/h.tsx\n",
                "export const h = 2 ;",
            )),
        ),
        // A helper of the test side whose method after a decorator is named
        // `require`: a definition, which loads nothing.
        (
            2,
            "web/loader.test.ts::loads",
            Expected::Text(concat!(
                "#@ 18 44 web/loader.test.ts\n",
                "it ( \"loads\" , ( ) => { new Loader ( ) ; } )",
                "#@ 18 43 web/loader.test.ts\n",
                "import { Loader } from \"./testing/loader\" ;",
                "#@ 21 93 web/testing/loader.ts\n",
                "export class Loader { @ bound require ( name : string ) : Module { return lookUp ( name ) } }",
            )),
        ),
        // A signature named `require` after a line with no `;`: a definition.
        (
            2,
            "web/sig.test.ts::types",
            Expected::Text(concat!(
                "#@ 15 27 web/sig.test.ts\n",
                "it ( \"types\" , ( ) => { } )",
                "#@ 15 63 web/sig.test.ts\n",
                "interface Resolver { a : string require ( id : string ) : any }",
            )),
        ),
    ];

    /// What each fixture is extracted as under `version`, against the rows of
    /// [`EXTRACTED`] of that version: every mismatch (a row of text shown as text), a
    /// row of the version for each fixture, and a fixture for each row of it. A
    /// fixture of which nothing is extracted is no fixture of what is extracted.
    fn golden_wrongs(version: u32, extracted: &[(&str, Option<Vec<u8>>)]) -> Vec<String> {
        let mut wrong = Vec::new();
        for (v, fixture, _) in EXTRACTED {
            if *v == version && !extracted.iter().any(|(f, _)| f == fixture) {
                wrong.push(format!(
                    "a row of version {version} of {fixture:?}, no fixture"
                ));
            }
        }
        for (fixture, bytes) in extracted {
            let Some(bytes) = bytes else {
                wrong.push(format!(
                    "{fixture:?}: nothing is extracted of it under version {version}"
                ));
                continue;
            };
            let now = String::from_utf8_lossy(bytes);
            let row = EXTRACTED
                .iter()
                .find(|(v, f, _)| *v == version && f == fixture);
            match row {
                Some((_, _, Expected::Sha(sha))) if *sha == sha256_hex(bytes) => {}
                Some((_, _, Expected::Sha(sha))) => wrong.push(format!(
                    "{fixture:?} of version {version} was {sha}, now {} of the text {now:?}",
                    sha256_hex(bytes)
                )),
                Some((_, _, expected @ (Expected::Text(_) | Expected::TextSha { .. }))) => {
                    let text = expected.text().unwrap_or_default();
                    if sha256_hex(text.as_bytes()) != sha256_hex(bytes) {
                        wrong.push(format!(
                            "{fixture:?} of version {version}:\n  was {text:?}\n  now {now:?}"
                        ));
                    }
                }
                None => wrong.push(format!(
                    "{fixture:?} has no row of version {version}, now: ({version}, {fixture:?}, Expected::Text({now:?})),"
                )),
            }
        }
        wrong
    }

    /// The fixtures walk the module page: a test call's tokens, comments and white
    /// space left out; titles from strings and templates with their escapes; the
    /// aliases and modifiers of a callee (`it.only`, `test.skipIf(…)(…)`,
    /// `it.todo`); a `describe` nested; twins joined in the order of the file; a line
    /// end kept where it changes what the code does; and JSX in a `.tsx` file; and
    /// what runs with a test: the hooks of the file and of a `describe` on its way,
    /// two `describe`s of one title, a constant of the file, a module of the test
    /// side, a package and a module tried, a manual mock, a path that holds no file,
    /// a file that holds no context of its own, a helper imported by a JavaScript
    /// ending held from its TypeScript file, a file as written held with its
    /// substitutes, and a member named `require` after a decorator or after a line
    /// with no `;`, which loads nothing. Each fixture is the name asked.
    /// Each is checked under the current version and under version 1, which the space
    /// keeps.
    #[tokio::test]
    async fn what_the_js_test_space_extracts_is_fixed_for_its_interpretation() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        write(r, "tests/basket.test.ts", SOURCE).await;
        write(r, "src/a.test.ts", TESTS).await;
        write(
            r,
            "twins.test.ts",
            "test('a', () => { 1; });\ntest.skip('a', () => { 2; });\n",
        )
        .await;
        write(r, "lines.test.ts", "it('t', () => { return\n v; });").await;
        write(
            r,
            "t.test.tsx",
            "it('x', () => { render(<Wrap {...props} />); expect(a / b).toBe(1); });",
        )
        .await;
        let names = [
            "tests/basket.test.ts::basket::adds an item",
            "tests/basket.test.ts::basket::keeps the order",
            "tests/basket.test.ts::basket::nested::is skipped",
            "tests/basket.test.ts::basket::nested::runs at once",
            "tests/basket.test.ts::basket::nested::unless on CI",
            "tests/basket.test.ts::basket::nested::only when run",
            "tests/basket.test.ts::basket::nested::is to do",
            "tests/basket.test.ts::Cart A B \"q\"",
            "tests/basket.test.ts::a \\\\ b",
            "src/a.test.ts::one",
            "src/a.test.ts::group::inner",
            "src/a.test.ts::twin",
            "src/a.test.ts::a:b",
            "twins.test.ts::a",
            "lines.test.ts::t",
            "t.test.tsx::x",
            "hooks.test.ts::d::t",
            "same.test.ts::d::t",
            "web/cart.test.ts::adds",
            "web/load.test.ts::loads",
            "web/data.test.ts::reads",
            "web/esm.test.ts::sums",
            "web/both.test.ts::both",
            "web/loader.test.ts::loads",
            "web/sig.test.ts::types",
        ];
        write(
            r,
            "web/loader.test.ts",
            "import { Loader } from \"./testing/loader\";\nit(\"loads\", () => { new Loader(); });\n",
        )
        .await;
        write(
            r,
            "web/testing/loader.ts",
            "export class Loader {\n  @bound\n  require(name: string): Module { return lookUp(name) }\n}\n",
        )
        .await;
        write(
            r,
            "web/sig.test.ts",
            "interface Resolver {\n  a: string\n  require(id: string): any\n}\nit(\"types\", () => {});\n",
        )
        .await;
        write(
            r,
            "web/esm.test.ts",
            "import { total } from \"./test-utils.js\";\nit(\"sums\", () => { total(1); });\n",
        )
        .await;
        write(
            r,
            "web/both.test.ts",
            "import \"./testing/h.js\";\nit(\"both\", () => {});\n",
        )
        .await;
        write(r, "web/testing/h.js", "module.exports = 1;\n").await;
        write(r, "web/testing/h.ts", "export const h = 1;\n").await;
        write(r, "web/testing/h.tsx", "export const h = 2;\n").await;
        write(
            r,
            "web/data.test.ts",
            "import \"./fixtures/n.json\";\nit(\"reads\", () => {});\n",
        )
        .await;
        write(r, "web/fixtures/n.json", N_JSON).await;
        write(
            r,
            "hooks.test.ts",
            "const seed = 1;\nbeforeEach(() => { seed; });\ndescribe(\"d\", () => {\n  beforeEach(() => { open(); });\n  it(\"t\", () => {});\n  describe(\"e\", () => {\n    afterEach(() => { close(); });\n    it(\"u\", () => {});\n  });\n});\n",
        )
        .await;
        write(
            r,
            "same.test.ts",
            "describe(\"d\", () => { beforeEach(() => { one(); }); it(\"t\", () => { 1; }); });\ndescribe(\"d\", () => { beforeEach(() => { two(); }); it(\"t\", () => { 2; }); });\ndescribe(\"d\", () => { it(\"u\", () => {}); });\n",
        )
        .await;
        write(
            r,
            "web/cart.test.ts",
            "import { it } from \"vitest\";\nimport { total } from \"./test-utils\";\nimport { add } from \"../src/cart\";\nimport \"./fixtures/later.css\";\nvi.mock(\"../src/api\");\nconst two = 2;\nit(\"adds\", () => { total(add(two)); });\n",
        )
        .await;
        write(
            r,
            "web/test-utils.ts",
            "export const total = (n: number) => n;\n",
        )
        .await;
        write(
            r,
            "src/cart.ts",
            "export const add = (n: number) => n + 1;\n",
        )
        .await;
        write(r, "src/api.ts", "export const get = () => 1;\n").await;
        write(r, "src/__mocks__/api.ts", "export const get = () => 0;\n").await;
        write(
            r,
            "web/load.test.ts",
            "it(\"loads\", () => { require(\"./load.spec.js\"); });\n",
        )
        .await;
        write(r, "web/load.spec.js", "module.exports = 1;\n").await;
        let space = JsTestSpace::new(r.to_path_buf());
        let mut now = Vec::new();
        let mut earlier = Vec::new();
        for name in names {
            now.push((name, space.current(&n(name)).await.unwrap()));
            earlier.push((
                name,
                space
                    .current_at(Side::After, &n(name), Holding::Own)
                    .await
                    .unwrap(),
            ));
        }
        // What `resolve` and `resolve_earlier` answer are the hashes of the texts
        // checked against the rows.
        let asked = asks(&names);
        let read = space.resolve(&asked).await.unwrap();
        let read_earlier =
            SpaceEarlier::resolve_earlier(&space, EARLIER, Side::After, &asked, &Vouched::none())
                .await
                .unwrap()
                .answer;
        let bytes = BTreeSet::from([Comparison::Bytes]);
        for ((name, text), (_, earlier_text)) in now.iter().zip(&earlier) {
            let (Some(text), Some(earlier_text)) = (text, earlier_text) else {
                continue;
            };
            assert_eq!(
                read[&n(name)],
                ArtifactReading::of_bytes(text, &bytes, None),
                "{name}"
            );
            assert_eq!(
                read_earlier[&n(name)],
                ArtifactReading::of_bytes(earlier_text, &bytes, None),
                "{name}"
            );
        }
        let current = INTERPRETATION.get();
        let mut wrong = Vec::new();
        for (version, fixture, _) in EXTRACTED {
            if *version > current {
                wrong.push(format!(
                    "a row of {fixture:?} of version {version}, past {current}"
                ));
            }
        }
        for version in 1..=current {
            if !EXTRACTED.iter().any(|(v, _, _)| *v == version) {
                wrong.push(format!("no row of version {version}: keep the old rows"));
            }
        }
        wrong.extend(golden_wrongs(current, &now));
        wrong.extend(golden_wrongs(EARLIER.get(), &earlier));
        assert!(
            wrong.is_empty(),
            "what the js-test space extracts changed: raise INTERPRETATION and add rows for the new version (keep the old rows)\n{}",
            wrong.join("\n")
        );
    }

    #[test]
    fn holds_its_shipped_rows() {
        use whyshelf_test_support::shipped::{self, OwnerName};
        let rows: Vec<shipped::Row> = EXTRACTED
            .iter()
            .map(|(version, fixture, expected)| {
                let hex = match expected {
                    Expected::Sha(sha) => (*sha).to_owned(),
                    text => sha256_hex(text.text().expect("a row of text").as_bytes()),
                };
                shipped::Row::of_hex(*version, fixture, &hex).expect("a row")
            })
            .collect();
        shipped::hold_shipped(OwnerName::new(JS_TEST_SPACE).expect("a name"), &rows);
    }

    #[tokio::test]
    async fn a_test_found_is_there_with_the_hash_of_its_text() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        write(r, "tests/basket.test.ts", SOURCE).await;
        let present = [
            "tests/basket.test.ts::basket::adds an item",
            "tests/basket.test.ts::basket::keeps the order",
            "tests/basket.test.ts::basket::nested::is skipped",
            "tests/basket.test.ts::basket::nested::runs at once",
            "tests/basket.test.ts::basket::nested::unless on CI",
            "tests/basket.test.ts::basket::nested::only when run",
            "tests/basket.test.ts::basket::nested::is to do",
            "tests/basket.test.ts::Cart A B \"q\"",
            "tests/basket.test.ts::a \\\\ b",
        ];
        let found = JsTestSpace::new(r.to_path_buf())
            .resolve(&asks(&present))
            .await
            .unwrap();
        for name in present {
            let text = text(r, name).await.unwrap_or_else(|| panic!("{name}"));
            assert_eq!(
                found[&n(name)],
                ArtifactReading::of_bytes(
                    text.as_bytes(),
                    &BTreeSet::from([Comparison::Bytes]),
                    None
                ),
                "{name}"
            );
        }
        // The text of the call, which comes first.
        assert_eq!(
            own_text(r, "tests/basket.test.ts::basket::adds an item")
                .await
                .unwrap(),
            "it ( \"adds an item\" , ( ) => { expect ( helper ( 1 ) ) . toBe ( 2 ) ; } )"
        );
        assert_eq!(
            own_text(r, "tests/basket.test.ts::basket::nested::unless on CI")
                .await
                .unwrap(),
            "test . skipIf ( process . env . CI ) ( \"unless on CI\" , ( ) => { } )"
        );
        assert_eq!(
            own_text(r, "tests/basket.test.ts::basket::nested::is to do")
                .await
                .unwrap(),
            "it . todo ( \"is to do\" )"
        );
        let held = text(r, "tests/basket.test.ts::basket::nested::is to do")
            .await
            .unwrap();
        assert_eq!(frames(&held)[0].2, "it . todo ( \"is to do\" )");
    }

    #[test]
    fn titles_are_read_from_strings_and_templates_with_their_escapes() {
        for (source, title) in [
            ("it('it\\'s', () => {});", "it's"),
            ("it(\"tab\\there\", () => {});", "tab\there"),
            ("it(`plain`, () => {});", "plain"),
            ("it(`a\\`b`, () => {});", "a`b"),
            (
                "it('\\u{1F600} \\uD83D\\uDE00', () => {});",
                "\u{1F600} \u{1F600}",
            ),
            ("it('\\101\\0', () => {});", "A\0"),
            ("it('line\\\ncontinued', () => {});", "linecontinued"),
            ("it('a::b', () => {});", "a::b"),
            ("it(`two\r\nlines`, () => {});", "two\nlines"),
        ] {
            assert!(
                matches!(in_source(source, &[title]), Found::Text(_)),
                "{source}"
            );
        }
        let name = TestName::parse("a.ts::a\\:\\:b::c\\\\d\\:").unwrap();
        assert_eq!(name.wanted.describes, vec!["a::b".to_owned()]);
        assert_eq!(name.wanted.test, "c\\d:");
        let name = TestName::parse("a.ts::a\\:::b").unwrap();
        assert_eq!(name.wanted.describes, vec!["a:".to_owned()]);
        let name = TestName::parse("a.ts::a:::b").unwrap();
        assert_eq!(name.wanted.describes, vec!["a".to_owned()]);
        assert_eq!(name.wanted.test, ":b");
        // A lone surrogate is no text: the title is not literal.
        assert!(matches!(
            in_source("it('\\uD83D', () => {});", &["x"]),
            Found::CannotTell(_)
        ));
    }

    #[test]
    fn the_aliases_modifiers_and_type_arguments_of_a_callee_are_read() {
        for (source, titles) in [
            ("suite('s', () => { it('x', () => {}) });", &["s", "x"][..]),
            (
                "context('s', () => { specify('x', () => {}) });",
                &["s", "x"],
            ),
            ("xdescribe('s', () => { xit('x', () => {}) });", &["s", "x"]),
            ("fdescribe('s', () => { fit('x', () => {}) });", &["s", "x"]),
            (
                "xcontext('s', () => { xspecify('x', () => {}) });",
                &["s", "x"],
            ),
            ("xtest('x', () => {});", &["x"]),
            ("test.fails('x', () => {});", &["x"]),
            ("test.failing('x', () => {});", &["x"]),
            ("it.concurrent.only('x', () => {});", &["x"]),
            ("it<Ctx>('x', ({ a }) => {});", &["x"]),
            (
                "test.extendable<{ a: Map<string, Array<number>> }>('x', () => {});",
                &["y"],
            ),
            (
                "describe<Ctx>('s', () => { it<A<B>>('x', () => {}) });",
                &["s", "x"],
            ),
        ] {
            let found = in_source(source, titles);
            if source.contains("extendable") {
                // An unknown member is no test call.
                assert_eq!(found, Found::Absent, "{source}");
            } else {
                assert!(matches!(found, Found::Text(_)), "{source}: {found:?}");
            }
        }
        assert_eq!(
            text_of("it<Ctx>('x', () => {});", &["x"]),
            "it < Ctx > ( 'x' , ( ) => { } )"
        );
    }

    #[test]
    fn playwright_describes_annotations_and_hooks_are_read() {
        let source = r#"import { test, expect } from "@playwright/test";

test.describe.configure({ mode: "serial" });
test.use({ viewport: { width: 1, height: 1 } });
test.beforeEach(async ({ page }) => { await page.goto("/"); });

test.describe("the page", () => {
  test.slow();
  test.skip(isMobile, "not on phones");
  test.skip(({ browserName }) => browserName === "webkit");
  test.setTimeout(10_000);
  test("opens", async ({ page }) => { await expect(page).toHaveTitle(/x/); });
  test.fixme("is to fix", async () => {});
  test.fail("fails", async () => {});
  test.slow("is slow", async () => {});
  test.describe.serial.only("in turn", () => {
    test("first", async () => {});
  });
  test.describe.parallel("at once", () => {
    test("one", async () => {});
  });
  test.describe.fixme("broken", () => {
    test("two", async () => {});
  });
});
"#;
        for titles in [
            &["the page", "opens"][..],
            &["the page", "is to fix"],
            &["the page", "fails"],
            &["the page", "is slow"],
            &["the page", "in turn", "first"],
            &["the page", "at once", "one"],
            &["the page", "broken", "two"],
        ] {
            assert!(
                matches!(in_source(source, titles), Found::Text(_)),
                "{titles:?}"
            );
        }
        // The hooks, the settings and the annotations make nothing.
        assert_eq!(in_source(source, &["the page", "missing"]), Found::Absent);
        assert_eq!(in_source(source, &["missing"]), Found::Absent);
        // A test of Jest's `skip` with a title that is not literal still may make one.
        let why = cannot_tell(&in_source("test.skip(name, () => {});", &["x"]));
        assert!(why.contains("`test.skip`"), "{why}");
    }

    #[test]
    fn only_playwrights_test_has_annotations_and_one_that_may_be_a_title_may_make_a_test() {
        // Annotations: no argument, a callback, a condition and a description.
        for source in [
            "test.skip();",
            "test.fixme();",
            "test.slow();",
            "test.skip(({ browserName }) => browserName === 'webkit');",
            "test.skip(async function () { return true; });",
            "test.skip(isMobile, 'not on phones');",
            "test.fixme(a && b, `broken`);",
        ] {
            assert_eq!(in_source(source, &["x"]), Found::Absent, "{source}");
        }
        // A single argument that may be a title, another callee, or a string-like
        // first argument: a test whose title is not literal.
        for (source, says) in [
            ("test.skip(name);", "`test.skip`"),
            ("test.fixme(name);", "`test.fixme`"),
            ("it.skip(name);", "`it.skip`"),
            ("it.skip(isMobile, 'why');", "`it.skip`"),
            ("xit.skip();", "`xit.skip`"),
            ("test.skip(`a ${b}`, 'why');", "`test.skip`"),
            ("test.skip(name, () => {});", "`test.skip`"),
            ("test.skip(name, 'why', 1);", "`test.skip`"),
        ] {
            let why = cannot_tell(&in_source(source, &["x"]));
            assert!(why.contains(says), "{source}: {why}");
            assert!(why.contains("whose title is not a literal"), "{why}");
        }
    }

    #[test]
    fn type_arguments_too_long_to_step_over_may_make_a_test() {
        let long = format!(
            "it<{}A>('x', () => {{}});\n",
            "A | ".repeat(MAX_TYPE_ARGUMENTS)
        );
        let why = cannot_tell(&in_source(&long, &["x"]));
        assert!(
            why.contains(
                "`it` (line 1, column 1), whose type arguments are longer than 256 tokens"
            ),
            "{why}"
        );
        let long = format!(
            "describe<{}A>('d', () => {{}});\n",
            "A | ".repeat(MAX_TYPE_ARGUMENTS)
        );
        assert!(cannot_tell(&in_source(&long, &["d", "x"])).contains("`describe`"));
        // Within the bound the call is read; with no list at all it is none.
        let within = format!("it<{}A>('x', () => {{}});\n", "A | ".repeat(100));
        assert!(matches!(in_source(&within, &["x"]), Found::Text(_)));
        assert_eq!(in_source("x = it < 3;\n", &["x"]), Found::Absent);
    }

    #[tokio::test]
    async fn an_edit_of_white_space_comments_or_another_test_keeps_the_text() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        let name = "t.test.ts::basket::adds an item";
        write(r, "t.test.ts", SOURCE).await;
        let before = text(r, name).await.unwrap();

        let respaced = SOURCE.replace(
            "  it(\"adds an item\", () => {\n    // A comment inside.\n    expect(helper(1)).toBe(2);\n  });",
            "  it(  \"adds an item\",()=>{ /* another */ expect( helper(1) )\n.toBe(2)\n\n; } );",
        );
        assert_ne!(respaced, SOURCE);
        write(r, "t.test.ts", &respaced).await;
        assert_eq!(text(r, name).await.unwrap(), before);

        let commented = SOURCE.replace("// A comment at the top.", "/* Another,\n spread. */");
        write(r, "t.test.ts", &commented).await;
        assert_eq!(text(r, name).await.unwrap(), before);

        let other = SOURCE.replace("toEqual([2, 3])", "toEqual([2, 4])");
        write(r, "t.test.ts", &other).await;
        assert_eq!(text(r, name).await.unwrap(), before);
        let other = SOURCE.replace("test.skip(\"is skipped\", () => {});", "");
        write(r, "t.test.ts", &other).await;
        assert_eq!(text(r, name).await.unwrap(), before);
        // A hook of a `describe` on its way runs with it: it is held (version 2).
        let hook = SOURCE.replace("reset();", "reset(1);");
        write(r, "t.test.ts", &hook).await;
        assert_ne!(text(r, name).await.unwrap(), before);
        let call = own_text(r, name).await.unwrap();
        write(r, "t.test.ts", SOURCE).await;
        assert_eq!(
            call,
            own_text(r, name).await.unwrap(),
            "the text of the call"
        );

        // Its body, its title, its modifiers.
        let body = SOURCE.replace("toBe(2)", "toBe(3)");
        write(r, "t.test.ts", &body).await;
        assert_ne!(text(r, name).await.unwrap(), before);
        let only = SOURCE.replace("it(\"adds an item\"", "it.only(\"adds an item\"");
        write(r, "t.test.ts", &only).await;
        assert_ne!(text(r, name).await.unwrap(), before);
        let quoted = SOURCE.replace("it(\"adds an item\"", "it('adds an item'");
        write(r, "t.test.ts", &quoted).await;
        assert_ne!(text(r, name).await.unwrap(), before);
        let renamed = SOURCE.replace("\"adds an item\"", "\"counts all baskets\"");
        write(r, "t.test.ts", &renamed).await;
        assert_eq!(text(r, name).await, None);
        // A string's contents are kept as written.
        let a = text_of("it('t', () => { s('a  b'); });", &["t"]);
        let b = text_of("it('t', () => { s('a b'); });", &["t"]);
        assert_ne!(a, b);
        let a = text_of("it('t', () => { s(`a  ${x}  b`); });", &["t"]);
        let b = text_of("it('t', () => { s(`a ${x} b`); });", &["t"]);
        assert_ne!(a, b);
        assert_eq!(a, "it ( 't' , ( ) => { s ( `a  ${ x }  b` ) ; } )");
    }

    #[test]
    fn a_line_end_is_kept_where_it_changes_what_the_code_does() {
        let joined = text_of("it('t', () => { return v; });", &["t"]);
        let broken = text_of("it('t', () => { return\n v; });", &["t"]);
        assert_ne!(joined, broken);
        assert_eq!(broken, "it ( 't' , ( ) => { return\nv ; } )");
        let postfix = text_of("it('t', () => { a\n++b; });", &["t"]);
        assert_ne!(postfix, text_of("it('t', () => { a ++b; });", &["t"]));
        for (one, other) in [
            ("throw e;", "throw\ne;"),
            ("break a;", "break\na;"),
            ("continue a;", "continue\na;"),
            ("yield v;", "yield\nv;"),
        ] {
            assert_ne!(
                text_of(&format!("it('t', () => {{ {one} }});"), &["t"]),
                text_of(&format!("it('t', () => {{ {other} }});"), &["t"]),
                "{other}"
            );
        }
        // Elsewhere a line end is white space.
        assert_eq!(
            text_of("it('t', () => { expect(a)\n  .toBe(b); });", &["t"]),
            text_of("it('t', () => { expect(a).toBe(b); });", &["t"])
        );
    }

    #[tokio::test]
    async fn a_test_that_is_not_there_is_absent() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        write(r, "t.test.ts", SOURCE).await;
        let absent = [
            "t.test.ts::basket::missing",
            "t.test.ts::adds an item",
            "t.test.ts::other::adds an item",
            "t.test.ts::basket::nested::adds an item",
            "t.test.ts::basket::Counts the baskets",
            "t.test.ts::Basket::adds an item",
            "gone.test.ts::basket::adds an item",
            "T.test.ts::basket::adds an item",
        ];
        let found = JsTestSpace::new(r.to_path_buf())
            .resolve(&asks(&absent))
            .await
            .unwrap();
        for name in absent {
            assert_eq!(found[&n(name)], ArtifactReading::absent(), "{name}");
            assert_eq!(text(r, name).await, None, "{name}");
        }
        assert_eq!(in_source(SOURCE, &["basket"]), Found::Absent);
        assert_eq!(
            in_source(SOURCE, &["basket", "adds an item", "x"]),
            Found::Absent
        );
    }

    #[test]
    fn twin_describes_are_each_searched_and_twin_tests_are_one() {
        let source = "if (a) { describe('d', () => { it('x', () => { 1; }); }); }\nelse { describe('d', () => { it('y', () => {}); it('x', () => { 2; }); }); }\n";
        assert_eq!(text_of(source, &["d", "y"]), "it ( 'y' , ( ) => { } )");
        assert_eq!(
            text_of(source, &["d", "x"]),
            "it ( 'x' , ( ) => { 1 ; } )\nit ( 'x' , ( ) => { 2 ; } )"
        );
        let source = "test('a', () => { 1; });\ntest.skip('a', () => { 2; });\n";
        assert_eq!(
            text_of(source, &["a"]),
            "test ( 'a' , ( ) => { 1 ; } )\ntest . skip ( 'a' , ( ) => { 2 ; } )"
        );
    }

    #[test]
    fn the_blocks_of_a_level_are_read_and_a_function_body_is_not() {
        for source in [
            "if (a) { it('a', () => {}); }",
            "if (a) {} else { it('a', () => {}); }",
            "for (const x of xs) { it('a', () => {}); }",
            "try { it('a', () => {}); } finally {}",
            "{ it('a', () => {}); }",
            "switch (k) { case \"a\": { it('a', () => {}); break; } }",
            "switch (k) { case a ? b : c: { it('a', () => {}); } default: { } }",
            "switch (k) { default: { it('a', () => {}); } }",
            "outer: { it('a', () => {}); }",
            "namespace X.Y { it('a', () => {}); }",
            "declare module \"m\" { it('a', () => {}); }",
        ] {
            assert!(
                matches!(in_source(source, &["a"]), Found::Text(_)),
                "{source}"
            );
        }
        for source in [
            "function f() { it('a', () => {}); }",
            "function f(): { done: boolean } { it('a', () => {}); }",
            "function f(): A | { x: 1 } { it('a', () => {}); }",
            "async function* g<T>(x: T): AsyncGenerator<{ a: 1 }> { it('a', () => {}); }",
            "const f = function (): { a: 1 } { it('a', () => {}); };",
            "class A { m() { it('a', () => {}); } }",
            "const f = () => { it('a', () => {}); };",
        ] {
            assert_eq!(in_source(source, &["a"]), Found::Absent, "{source}");
        }
        // After a function's body, the level goes on.
        assert!(matches!(
            in_source(
                "function f(): { done: boolean } { x(); }\nit('a', () => {});",
                &["a"]
            ),
            Found::Text(_)
        ));
        // A describe's callback may be a function, with a name or a type.
        for source in [
            "describe('d', function () { it('a', () => {}); });",
            "describe('d', function named(): void { it('a', () => {}); });",
            "describe('d', function (): { a: 1 } { it('a', () => {}); });",
            "describe('d', { timeout: 1 }, async () => { it('a', () => {}); });",
            "describe.skip.concurrent('d', (): void => { it('a', () => {}); }, 1000);",
        ] {
            assert!(
                matches!(in_source(source, &["d", "a"]), Found::Text(_)),
                "{source}"
            );
        }
    }

    /// The index of the `n`-th token (from 0) of `lexed` whose text is `text`.
    fn nth(lexed: &Lexed<'_>, text: &str, n: usize) -> usize {
        (0..lexed.t.len())
            .filter(|i| lexed.text(*i) == text)
            .nth(n)
            .unwrap_or_else(|| panic!("no {n}-th {text:?}"))
    }

    /// What `around` is in a list that holds members, statements or neither.
    fn around(statements: bool, members: bool, typed: bool) -> Around {
        Around {
            statements,
            members,
            lo: 0,
            colon: usize::MAX,
            object_close: usize::MAX,
            body: None,
            typed,
        }
    }

    /// What the `n`-th `{` of `src` opens, `around` told of its list.
    fn opens_in(src: &str, n: usize, around: Around) -> Opens {
        let lexed = Lexer::run(src, false).unwrap();
        lexed.opens(nth(&lexed, "{", n), &around)
    }

    #[test]
    fn what_a_brace_opens_is_answered_once() {
        let level = Around::level(0, usize::MAX);
        // The body of a class first, even after a `)`.
        let lexed = Lexer::run("class C extends mixin(A) {}", false).unwrap();
        let class = Around {
            body: lexed.body_of(nth(&lexed, "class", 0)),
            ..level
        };
        assert_eq!(lexed.opens(nth(&lexed, "{", 0), &class), Opens::Members);
        assert_eq!(lexed.opens(nth(&lexed, "{", 0), &level), Opens::Body);
        // A block of a list of statements: the start, after `;`, `{`, a `}` of a
        // block, the `:` of a case or a label, a head, a keyword.
        for (src, n) in [
            ("{}", 0),
            ("a; {}", 0),
            ("{ {} }", 1),
            ("if (a) {} {}", 1),
            ("if (a) {}", 0),
            ("switch (k) { }", 0),
            ("try {} catch (e) {} finally {}", 2),
            ("else {}", 0),
            ("namespace A.B {}", 0),
            ("declare module \"m\" {}", 0),
        ] {
            assert_eq!(opens_in(src, n, level), Opens::LevelBlock, "{src}");
        }
        for src in ["case f(x): {}", "outer: {}"] {
            let lexed = Lexer::run(src, false).unwrap();
            let colon = Around::level(0, nth(&lexed, ":", 0));
            assert_eq!(
                lexed.opens(nth(&lexed, "{", 0), &colon),
                Opens::LevelBlock,
                "{src}"
            );
        }
        // A `}` of no block is no start of one (`<div>{a}{ … }</div>`).
        let lexed = Lexer::run("x = {} {}", false).unwrap();
        let object = Around {
            object_close: nth(&lexed, "}", 0),
            ..level
        };
        assert_eq!(lexed.opens(nth(&lexed, "{", 1), &object), Opens::Other);
        // A class's static block; only in a list of members.
        assert_eq!(
            opens_in("static {}", 0, around(false, true, false)),
            Opens::LevelBlock
        );
        assert_eq!(
            opens_in("static {}", 0, around(false, false, false)),
            Opens::Other
        );
        // A body: after `)`, after `=>`, after a return type of a signature pending.
        assert_eq!(opens_in("f() {}", 0, level), Opens::Body);
        assert_eq!(opens_in("() => {}", 0, level), Opens::Body);
        let typed = around(false, true, true);
        assert_eq!(opens_in("m(): T {}", 0, typed), Opens::Body);
        assert_eq!(opens_in("m(): { a: 1 } {}", 0, typed), Opens::Other);
        assert_eq!(opens_in("m(): { a: 1 } {}", 1, typed), Opens::Body);
        assert_eq!(opens_in("m(): Promise<T> {}", 0, typed), Opens::Body);
        // Anything else.
        for src in ["x = {}", "return {}", "x as {}"] {
            assert_eq!(opens_in(src, 0, level), Opens::Other, "{src}");
            assert_eq!(
                opens_in(src, 0, around(false, false, false)),
                Opens::Other,
                "{src}"
            );
        }
        // Outside a list of statements, none of the blocks of one.
        assert_eq!(
            opens_in("a; {}", 0, around(false, false, false)),
            Opens::Other
        );
    }

    #[test]
    fn the_body_of_a_class_is_found_from_its_keyword() {
        for (src, word, n) in [
            ("class C<T> { }", "class", 0),
            ("class C extends mixin(A, B) { }", "class", 0),
            ("class C extends (Base as any) { }", "class", 0),
            ("class C extends B.C<T>[0] { }", "class", 0),
            ("class C implements I<{ a: 1 }>, J { }", "class", 1),
            ("class X<T extends { a: 1 }> { }", "class", 1),
            ("const A = class { };", "class", 0),
            ("const A = class extends B { };", "class", 0),
            ("interface I extends A<B>, C { }", "interface", 0),
            ("const enum E { A }", "enum", 0),
        ] {
            let lexed = Lexer::run(src, false).unwrap();
            let k = nth(&lexed, word, 0);
            assert_eq!(lexed.body_of(k), Some(nth(&lexed, "{", n)), "{src}");
        }
        // A word of a class that heads no body; another class's keyword ends the
        // head of the first.
        for src in [
            "x = { class: 1 }",
            "var interface = { a: 1 }",
            "class class C {}",
        ] {
            let lexed = Lexer::run(src, false).unwrap();
            let word = (0..lexed.t.len())
                .find(|i| CLASS_KEYWORDS.contains(&lexed.text(*i)))
                .unwrap();
            assert_eq!(lexed.body_of(word), None, "{src}");
        }
    }

    #[test]
    fn the_body_of_a_class_is_none_when_a_semicolon_comes_first() {
        let src = "declare class C;\n{\n  const m = require(name)\n  {\n  }\n}\n";
        for src in [
            src,
            "class C extends B;\n{ }\n",
            "interface I extends A;\n{ }\n",
        ] {
            let lexed = Lexer::run(src, false).unwrap();
            let k = (0..lexed.t.len())
                .find(|i| CLASS_KEYWORDS.contains(&lexed.text(*i)))
                .unwrap();
            assert_eq!(lexed.body_of(k), None, "{src}");
        }
        // So the block after it is a block of the top, no list of members, and a
        // load of no literal in it is a call.
        let lexed = Lexer::run(src, false).unwrap();
        let all = [TokenRange {
            start: 0,
            end: lexed.t.len(),
        }];
        assert!(matches!(
            specifier::written(&lexed, &all).as_slice(),
            [specifier::Written::Dynamic(_)]
        ));
    }

    #[test]
    fn a_brace_of_a_type_is_told_by_one_rule() {
        let src = "function f(): { done: boolean } {\n  const m = require(name)\n  {\n  }\n}\n";
        let lexed = Lexer::run(src, false).unwrap();
        let (typed, body) = (nth(&lexed, "{", 0), nth(&lexed, "{", 1));
        assert!(lexed.typed_brace(typed));
        assert!(!lexed.typed_brace(body));
        // Through the index's search for the body of a function.
        let params = nth(&lexed, ")", 0);
        assert_eq!(lexed.body_after(params + 1, lexed.t.len()), Some(body));
        // Through the reading of a load: the body holds statements, so the load is
        // a call.
        let all = [TokenRange {
            start: 0,
            end: lexed.t.len(),
        }];
        assert!(matches!(
            specifier::written(&lexed, &all).as_slice(),
            [specifier::Written::Dynamic(_)]
        ));
        // After `>` the brace is no type's.
        let lexed = Lexer::run("f(): Promise<T> {}", false).unwrap();
        assert!(!lexed.typed_brace(nth(&lexed, "{", 0)));
        assert!(!lexed.signature_type_brace(nth(&lexed, "{", 0)));
        // After `>>` or `>>>`, it is no type's for a signature waiting for its body,
        // by the one rule of what closes type arguments; the index keeps `>` alone,
        // and finds what it found.
        for src in ["f(): Promise<A<T>> {}", "f(): A<B<C<T>>> {}"] {
            let lexed = Lexer::run(src, false).unwrap();
            let brace = nth(&lexed, "{", 0);
            assert!(lexed.closes_type_arguments(brace - 1), "{src}");
            assert!(!lexed.signature_type_brace(brace), "{src}");
            assert!(lexed.typed_brace(brace), "{src}");
        }
        let lexed = Lexer::run("a >= b {}", false).unwrap();
        assert!(!lexed.closes_type_arguments(1));
        assert!(
            lexed.signature_type_brace(nth(&lexed, "{", 0))
                == lexed.typed_brace(nth(&lexed, "{", 0))
        );
        assert_eq!(
            in_source("function f(): Promise<A<T>> { it('a', () => {}); }", &["a"]),
            Found::Absent
        );
    }

    #[test]
    fn a_case_default_or_label_colon_is_found_by_one_rule() {
        for (src, colon) in [
            ("case a ? b : c: x;", 1),
            ("case f(x): x;", 0),
            ("default: x;", 0),
            ("outer: x;", 0),
        ] {
            let lexed = Lexer::run(src, false).unwrap();
            assert_eq!(
                lexed.statement_colon(0, lexed.t.len()),
                Some(nth(&lexed, ":", colon)),
                "{src}"
            );
        }
        // A case whose colon is not found before a `;`.
        let lexed = Lexer::run("case a; b: c", false).unwrap();
        assert_eq!(lexed.statement_colon(0, lexed.t.len()), Some(usize::MAX));
        // No colon of a statement: a keyword, a name after `.`, a name with no `:`.
        for (src, at) in [("if: x", 0), ("a.b: x", 2), ("f(x)", 0)] {
            let lexed = Lexer::run(src, false).unwrap();
            assert_eq!(lexed.statement_colon(at, lexed.t.len()), None, "{src}");
        }
        // The index reads the same colon: a block after it is of the level.
        assert!(matches!(
            in_source("outer: { it('a', () => {}); }", &["a"]),
            Found::Text(_)
        ));
    }

    #[test]
    fn a_line_end_ends_a_statement_by_one_rule() {
        for (src, at, ends) in [
            ("a\nb", 1, true),
            ("f()\nb", 3, true),
            ("'s'\nb", 1, true),
            ("x++\nb", 2, true),
            ("a b", 1, false),
            ("a =\nb", 2, false),
            ("Array<T>\nb", 4, false),
            ("a\n(b)", 1, false),
        ] {
            let lexed = Lexer::run(src, false).unwrap();
            assert_eq!(lexed.line_ends_statement(at), ends, "{src}");
        }
        // The index reads the same rule: a call that starts a line after an operand
        // starts a statement, and may make a test.
        assert!(matches!(
            in_source("x\nmakeTests()", &["a"]),
            Found::CannotTell(_)
        ));
    }

    #[test]
    fn a_test_not_found_where_something_may_make_it_cannot_be_told() {
        let cases = [
            (
                "it(name, () => {});\n",
                &["x"][..],
                "`it` (line 1, column 1), whose title is not a literal",
            ),
            (
                "it(`a ${b}`, () => {});\n",
                &["x"],
                "whose title is not a literal",
            ),
            (
                "it('a' + b, () => {});\n",
                &["x"],
                "whose title is not a literal",
            ),
            (
                "describe(Foo, () => {});\n",
                &["d", "x"],
                "`describe` (line 1, column 1)",
            ),
            (
                "it.each([1, 2])('n %i', (n) => {});\n",
                &["x"],
                "`it.each` (line 1, column 1)",
            ),
            (
                "test.each`a\n${1}`('n', () => {});\n",
                &["x"],
                "`test.each` (line 1",
            ),
            (
                "describe.each([1])('d', () => {});\n",
                &["d", "x"],
                "`describe.each`",
            ),
            (
                "describe('d', () => {\n  shared();\n});\n",
                &["d", "x"],
                "the call of `shared` (line 2, column 3)",
            ),
            (
                "cases.forEach((c) => it(c, () => {}));\n",
                &["x"],
                "`cases.forEach`",
            ),
            (
                "[1, 2].map((n) => test(`${n}`, () => {}));\n",
                &["x"],
                "`[…].map`",
            ),
            ("await defineTests();\n", &["x"], "`defineTests`"),
            ("x = 1\nmakeTests()\n", &["x"], "`makeTests` (line 2"),
            ("if (a) runAll();\n", &["x"], "`runAll`"),
            (
                "test.extend({})('x2', () => {});\n",
                &["x"],
                "`test.extend`",
            ),
            (
                "describe('d', makeCases);\n",
                &["d", "x"],
                "whose callback is not a function",
            ),
            (
                "for (const c of cs) { it(c.name, () => {}); }\n",
                &["x"],
                "whose title is not a literal",
            ),
            ("switch (k) { case 1: run(); }\n", &["x"], "`run`"),
        ];
        for (source, titles, says) in cases {
            let found = in_source(source, titles);
            let why = cannot_tell(&found);
            assert!(why.contains(says), "{source}: {why}");
            assert!(why.contains("may make one"), "{why}");
        }
        for (source, titles) in [
            (
                "it('a', () => { helper(); cases.forEach(c => it(c)); });\n",
                &["x"][..],
            ),
            (
                "beforeEach(() => reset());\nafterAll(cleanup);\nvi.mock('./x');\njest.setTimeout(1);\nexpect.extend({});\n",
                &["x"],
            ),
            (
                "const server = setupServer();\nlet x = make(1), y = f();\n",
                &["x"],
            ),
            (
                "function helper() { it(name, () => {}); helper2(); }\n",
                &["x"],
            ),
            ("describe(name, () => {});\n", &["x"]),
            (
                "describe('d', () => { it(name, () => {}); });\n",
                &["e", "x"],
            ),
            ("import('./x');\nexport default {};\nnew Foo();\n", &["x"]),
            ("describe.todo('d');\n", &["d", "x"]),
            ("it.each([1])('t %i', () => {});\n", &["d", "x"]),
        ] {
            assert_eq!(in_source(source, titles), Found::Absent, "{source}");
        }
        assert!(matches!(
            in_source(
                "shared();\nit(name, () => {});\nit('x', () => {});\n",
                &["x"]
            ),
            Found::Text(_)
        ));
    }

    #[test]
    fn the_reason_names_the_first_few_makers_and_counts_each_other_once() {
        let mut source = String::new();
        for i in 0..20_000 {
            source.push_str(&format!("helper{i}();\nit(name{i}, () => {{}});\n"));
        }
        let why = cannot_tell(&in_source(&source, &["x"]));
        assert!(why.len() < 700, "{} bytes: {why}", why.len());
        assert!(why.ends_with("; and 39995 more"), "{why}");
        assert!(!why.contains(",;") && !why.contains(",,"), "{why}");
        assert_eq!(why.matches("; ").count(), 5, "{why}");
        // Five on one line are five, each with its column, and the rest counted.
        let why = cannot_tell(&in_source("f(); f(); f(); f(); f(); f(); f();\n", &["x"]));
        assert!(why.contains("(line 1, column 6)"), "{why}");
        assert!(why.ends_with("; and 2 more"), "{why}");
        // Across the levels of the way, too.
        let source = "a();\ndescribe('d', () => { b(); c(); });\n";
        let why = cannot_tell(&in_source(source, &["d", "x"]));
        assert!(
            why.contains("`a`") && why.contains("`b`") && why.contains("`c`"),
            "{why}"
        );
        assert!(!why.contains("more"), "{why}");
        let long = format!("{}();\n", "a".repeat(10_000));
        let why = cannot_tell(&in_source(&long, &["x"]));
        assert!(why.len() < 300, "{why}");
    }

    #[test]
    fn the_regex_and_the_division_are_told_by_the_token_before() {
        let division = |src: &str| {
            let t = tokens(src);
            assert!(t.iter().all(|(k, _)| *k != Tk::Regex), "{src}: {t:?}");
            t.iter()
                .filter(|(k, s)| *k == Tk::Punct && s == "/")
                .count()
        };
        assert_eq!(division("a / b / c"), 2);
        assert_eq!(division("f(x) / 2 / g"), 2);
        assert_eq!(division("(a) / (b) / c"), 2);
        assert_eq!(division("x = {} / 2 / 1"), 2);
        assert_eq!(division("a[0] / 2 / 1"), 2);
        assert_eq!(division("x++ / 2 / 1"), 2);
        assert_eq!(division("a.return / 2 / 1"), 2);
        assert_eq!(division("this / 2 / 1"), 2);
        assert_eq!(division("1 / 2 / 3"), 2);
        assert_eq!(division("'s' / 2 / 1"), 2);
        assert_eq!(division("x /= 2 / 1"), 1);
        // TypeScript's non-null, and `of` as a name.
        assert_eq!(division("total! / 2 / n"), 2);
        assert_eq!(division("f(x)! / 2 / n"), 2);
        assert_eq!(division("a[0]! / 2 / n"), 2);
        assert_eq!(division("const of = 4; of / 2 / 1"), 2);
        assert_eq!(regexes("x = ! /re/.test(s)"), ["/re/"]);
        assert_eq!(regexes("for (const x of /a/.exec(s)) {}"), ["/a/"]);
        assert_eq!(regexes("x = /re/g"), ["/re/g"]);
        assert_eq!(regexes("if (a) /re/.test(s)"), ["/re/"]);
        assert_eq!(regexes("while (a) /a\\/b/.exec(s)"), ["/a\\/b/"]);
        assert_eq!(regexes("function f() {}\n/re/.test(s)"), ["/re/"]);
        assert_eq!(regexes("{}\n/re/i.test(s)"), ["/re/i"]);
        assert_eq!(regexes("return /re/"), ["/re/"]);
        assert_eq!(regexes("f(/[/]/, typeof /x/)"), ["/[/]/", "/x/"]);
        assert_eq!(regexes("a = b ? /x/ : /y/"), ["/x/", "/y/"]);
        assert_eq!(regexes("`${/x/}`"), ["/x/"]);
        assert_eq!(regexes("/=/.test(s)"), ["/=/"]);
        // The body of a class, an interface or an enum is a block.
        assert_eq!(
            regexes("class A extends Base<T> {}\n/re/.test(s)"),
            ["/re/"]
        );
        assert_eq!(
            regexes("class A<T> implements I<T> { m() {} }\n/re/.test(s)"),
            ["/re/"]
        );
        assert_eq!(regexes("enum E { A }\n/re/.test(s)"), ["/re/"]);
        assert_eq!(regexes("x = /* c */ /re/"), ["/re/"]);
        assert_eq!(division("a /* c */ / b"), 1);
    }

    #[test]
    fn jsx_is_read_in_the_files_that_may_hold_it() {
        let in_jsx = |src: &str| tokens_as(src, true);
        // A closing tag, a spread, text with a quote, a slash or `//`.
        for src in [
            "render(<div>hi</div>)",
            "render(<Wrap {...props} />)",
            "render(<Wrap {...props}/>)",
            "render(<a b={c} d=\"e\"/>)",
            "render(<p>don't</p>)",
            "render(<p>/home</p>)",
            "render(<p>see // not a comment</p>)",
            "render(<><A /><B>{x / 2}</B></>)",
            "render(<a title=\"two\nlines\">{`t${1}`}</a>)",
            "const f = <T,>(x: T) => x / 2;",
            "const g = <T extends unknown>(x: T) => x / 2;",
        ] {
            let t = in_jsx(src);
            assert!(t.iter().all(|(k, _)| *k != Tk::Regex), "{src}: {t:?}");
        }
        let t = in_jsx("render(<p> don't </p>)");
        assert!(t.contains(&(Tk::JsxText, "don't".to_owned())), "{t:?}");
        assert_eq!(regexes_as("render(<a>{/re/.test(s)}</a>)", true), ["/re/"]);
        assert!(matches!(
            in_file(
                "t.test.tsx",
                "it('x', () => { render(<Wrap {...props} />); expect(a / b).toBe(1); });",
                &["x"]
            ),
            Found::Text(_)
        ));
        assert!(matches!(
            in_file(
                "t.test.jsx",
                "it('x', () => { render(<p>don't</p>); });",
                &["x"]
            ),
            Found::Text(_)
        ));
        // In TypeScript's own files `<T>x` is a cast, not a tag.
        assert!(matches!(
            in_file("t.test.ts", "const a = <any>b;\nit('x', () => {});", &["x"]),
            Found::Text(_)
        ));
        // An element not closed does not lex.
        let why = cannot_tell(&in_file("t.test.tsx", "x = <p>open\n", &["x"]));
        assert!(why.contains("an element of JSX is not closed"), "{why}");
    }

    #[test]
    fn the_lexer_reads_each_kind_of_token() {
        let t = tokens(
            "#!/usr/bin/env node\na?.b ?? c?.5:1; x >>>= 0x1F + 1.5e-3 + 10n; #p; `a${`b${c}`}d`; @dec",
        );
        let texts: Vec<&str> = t.iter().map(|(_, s)| s.as_str()).collect();
        assert_eq!(
            texts,
            [
                "a", "?.", "b", "??", "c", "?", ".5", ":", "1", ";", "x", ">>>=", "0x1F", "+",
                "1.5e-3", "+", "10n", ";", "#p", ";", "`a${", "`b${", "c", "}`", "}d`", ";", "@",
                "dec"
            ]
        );
        assert_eq!(t[20].0, Tk::TemplateHead);
        assert_eq!(t[23].0, Tk::TemplateTail);
        assert_eq!(t[24].0, Tk::TemplateTail);
        let t = tokens("`${ {a: 1}.a }`");
        assert_eq!(t.len(), 9, "{t:?}");
        assert_eq!(t[8], (Tk::TemplateTail, "}`".to_owned()));
    }

    #[tokio::test]
    async fn a_file_that_cannot_be_read_as_a_script_cannot_be_told() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        for (source, says) in [
            (
                "it('x', () => {\n",
                "a `{` is not closed (at line 1, column 15)",
            ),
            (
                "it('x', () => {});\n'open\n",
                "a string is not closed on its line (at line 2, column 1)",
            ),
            (
                "it('x', () => {});\n`open ${\n",
                "a template literal is not closed (at line 2, column 1)",
            ),
            ("x = /open\n", "a regular expression is not closed"),
            ("/* open\n", "a block comment is not closed"),
            ("it('x', () => {});\n)", "a `)` closes nothing"),
            ("(]", "a `]` closes another kind of bracket"),
            ("a \u{7} b", "the character '\\u{7}' starts no token"),
        ] {
            write(r, "bad.test.ts", source).await;
            let why = unknown_why(r, "bad.test.ts::x").await;
            assert!(
                why.starts_with("bad.test.ts does not lex as JavaScript or TypeScript"),
                "{why}"
            );
            assert!(why.contains(says), "{source:?}: {why}");
        }
        // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
        tokio::fs::write(r.join("bytes.test.ts"), b"it('x', () => {});\xff")
            .await
            .unwrap();
        let why = unknown_why(r, "bytes.test.ts::x").await;
        assert!(why.contains("not UTF-8"), "{why}");
        for (open, close) in [("(", ")"), ("[", "]"), ("{", "}"), ("`${", "}`")] {
            let deep = format!(
                "it('x', () => {{}});\nx = {}1{};\n",
                open.repeat(200),
                close.repeat(200)
            );
            write(r, "deep.test.ts", &deep).await;
            let why = unknown_why(r, "deep.test.ts::x").await;
            assert!(why.contains("deeper than 128"), "{open}: {why}");
        }
        let deep = format!(
            "it('x', () => {{}});\nx = {}{};\n",
            "<a>".repeat(200),
            "</a>".repeat(200)
        );
        write(r, "deep.test.tsx", &deep).await;
        let why = unknown_why(r, "deep.test.tsx::x").await;
        assert!(why.contains("deeper than 128"), "{why}");
        let within = format!(
            "it('x', () => {{ y = {}1{}; }});\n",
            "(".repeat(120),
            ")".repeat(120)
        );
        write(r, "within.test.ts", &within).await;
        assert!(reading(r, "within.test.ts::x").await.is_present());
        let small = JsTestSpace {
            max_file: 100,
            ..JsTestSpace::new(r.to_path_buf())
        };
        write(r, "big.test.ts", SOURCE).await;
        let found = small.resolve(&asks(&["big.test.ts::a"])).await.unwrap();
        match found[&n("big.test.ts::a")].state(&Comparison::Bytes) {
            ArtifactState::Unknown(Untold::Said(why)) => {
                assert!(why.as_str().contains("larger than 100 bytes"), "{why}");
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(small.current(&n("big.test.ts::a")).await.unwrap(), None);
    }

    /// Sources that nest or run long, each answered without a crash: nothing
    /// recurses on them, and nothing costs the square of their length.
    #[tokio::test]
    async fn a_hostile_file_is_answered_without_a_crash() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        let tail = "\nit('a', () => {});\n";
        let hostile = [
            format!("x = {}1;{tail}", "-".repeat(200_000)),
            format!("x = {}1;{tail}", "!".repeat(200_000)),
            format!("x = {}1;{tail}", "a => ".repeat(100_000)),
            format!("{}x;{tail}", "await ".repeat(100_000)),
            format!("{}x;{tail}", "void ".repeat(100_000)),
            format!("x = 1{};{tail}", " / 2".repeat(100_000)),
            format!("x = 1{};{tail}", " + a.b".repeat(100_000)),
            format!("x = '{}';{tail}", "s".repeat(4_000_000)),
            format!("x = `{}`;{tail}", "t\n".repeat(2_000_000)),
            format!("x = {}1{};{tail}", "`${".repeat(100), "}`".repeat(100)),
            format!("{}{tail}", "f();".repeat(200_000)),
            format!("{}{tail}", "{}".repeat(200_000)),
            format!("{}{tail}", "x\n".repeat(200_000)),
            format!("x = /{}/;{tail}", "[/]".repeat(100_000)),
            format!("x = {};{tail}", "it < ".repeat(100_000)),
            format!("{}{tail}", "case ".repeat(100_000)),
            format!("{};{tail}", "namespace a.b ".repeat(50_000)),
            format!("{}{{}}{tail}", "a.".repeat(100_000)),
            format!("{}{tail}", "function f(): ".repeat(50_000)),
        ];
        for (i, source) in hostile.iter().enumerate() {
            let file = format!("h{i}.test.ts");
            write(r, &file, source).await;
            let started = std::time::Instant::now();
            assert!(reading(r, &format!("{file}::a")).await.is_present(), "{i}");
            let other = reading(r, &format!("{file}::b")).await;
            assert!(!other.is_present(), "{i}");
            assert!(
                started.elapsed().as_secs() < 20,
                "{i}: {:?}",
                started.elapsed()
            );
        }
    }

    /// Many names of one file cost the file once, then each name's way.
    #[tokio::test]
    async fn many_names_of_one_file_are_found_in_one_index() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        let mut source = String::from("describe('d', () => {\n");
        for i in 0..4_000 {
            source.push_str(&format!(
                "  it('t{i}', () => {{ expect({i}).toBe({i}); }});\n"
            ));
        }
        source.push_str("});\n");
        write(r, "many.test.ts", &source).await;
        let names: Vec<String> = (0..4_000)
            .map(|i| format!("many.test.ts::d::t{i}"))
            .collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let started = std::time::Instant::now();
        let found = JsTestSpace::new(r.to_path_buf())
            .resolve(&asks(&names))
            .await
            .unwrap();
        assert!(started.elapsed().as_secs() < 10, "{:?}", started.elapsed());
        assert!(names.iter().all(|name| found[&n(name)].is_present()));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_file_through_a_link_out_of_the_root_cannot_be_told() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        write(outside.path(), "a.test.ts", SOURCE).await;
        // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
        tokio::fs::symlink(outside.path(), root.path().join("out"))
            .await
            .unwrap();
        let why = unknown_why(root.path(), "out/a.test.ts::a \\\\ b").await;
        assert!(why.contains("leads outside the root"), "{why}");
        write(root.path(), "src/a.test.ts", SOURCE).await;
        // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
        tokio::fs::symlink(root.path().join("src"), root.path().join("in"))
            .await
            .unwrap();
        assert!(
            reading(root.path(), "in/a.test.ts::a \\\\ b")
                .await
                .is_present()
        );
    }

    #[tokio::test]
    async fn a_text_out_of_the_grammar_is_not_a_name() {
        let nowhere = tempfile::tempdir().unwrap();
        let wrongs = [
            ("a.test.ts", "no `::` follows"),
            ("a.test::x", "does not end in `.ts`"),
            ("a.test.rs::x", "does not end in `.ts`"),
            ("a.test.TS::x", "does not end in `.ts`"),
            ("/a.test.ts::x", "no path under the root"),
            ("src/../a.test.ts::x", "no path under the root"),
            ("./a.test.ts::x", "no path under the root"),
            ("src\\a.test.ts::x", "no path under the root"),
            ("a.test.ts::", "empty"),
            ("a.test.ts::d::", "empty"),
            ("a.test.ts::::x", "empty"),
            ("a.test.ts::a\\b", "holds `\\b`"),
            ("a.test.ts::a\\", "holds `\\`"),
            ("a.test.ts::a\\n", "holds `\\n`"),
        ];
        let names: Vec<&str> = wrongs.iter().map(|(w, _)| *w).collect();
        let source = JsTestSpace::new(nowhere.path().to_path_buf());
        let found = source.resolve(&asks(&names)).await.unwrap();
        for (wrong, says) in wrongs {
            let why = found[&n(wrong)].not_a_name_why().map(|w| w.as_str());
            assert!(
                why.is_some_and(|w| w.starts_with("no test name") && w.contains(says)),
                "{wrong}: {why:?}"
            );
            assert_eq!(source.current(&n(wrong)).await.unwrap(), None);
        }
        for ext in EXTENSIONS {
            assert!(TestName::parse(&format!("a{ext}::x")).is_ok(), "{ext}");
        }
    }

    #[test]
    fn a_hashbang_and_a_mark_of_order_are_skipped() {
        for source in [
            "#!/usr/bin/env node\nit('a', () => {});\n",
            "\u{feff}it('a', () => {});\n",
        ] {
            assert_eq!(
                in_source(source, &["a"]),
                Found::Text("it ( 'a' , ( ) => { } )".to_owned()),
                "{source:?}"
            );
        }
    }

    #[test]
    fn a_construct_swallows_no_next_test() {
        for before in [
            "describe.each([1])('d', () => {})",
            "it.each`a`('t', () => {})",
            "helper()",
            "helper\n",
            "it.only",
            "const test = 1",
            "function test() {}",
            "function f(): { a: 1 }",
            "x.test('a')",
            "/re/.test('a')",
            "class A { test() {} }",
            "describe('d')",
            "describe('d',)",
            "it(`t`)",
            "if (a) b\n",
            "test.skipIf(a)",
            "it<A",
            "switch (k) { case 1: }",
            "label: x",
        ] {
            let source = format!("{before};\nit('a', () => {{}});\n");
            assert_eq!(
                text_of(&source, &["a"]),
                "it ( 'a' , ( ) => { } )",
                "{before}"
            );
        }
    }

    #[test]
    fn the_tokens_held_of_a_file_are_printed_as_one_run_at_every_border() {
        let r = |start, end| TokenRange { start, end };
        let lexed = Lexer::run("a b c", false).unwrap();
        assert_eq!(lexed.print_ranges(&[r(0, 1), r(2, 3)]), "a c");
        // Two tokens are never run together at a border.
        let ab = Lexer::run("ab x c", false).unwrap();
        let bc = Lexer::run("a x bc", false).unwrap();
        assert_eq!(ab.print_ranges(&[r(0, 1), r(2, 3)]), "ab c");
        assert_eq!(bc.print_ranges(&[r(0, 1), r(2, 3)]), "a bc");
        // A line end in what is cut is kept where it changes what the code does,
        // judged against the token printed before.
        let after_return = Lexer::run("return x\ny", false).unwrap();
        assert_eq!(after_return.print_ranges(&[r(0, 1), r(2, 3)]), "return\ny");
        let plain = Lexer::run("a x\ny", false).unwrap();
        assert_eq!(plain.print_ranges(&[r(0, 1), r(2, 3)]), "a y");
        let increment = Lexer::run("a x\n++b", false).unwrap();
        assert_eq!(increment.print_ranges(&[r(0, 1), r(2, 4)]), "a\n++ b");
        let member = Lexer::run("a.return x\ny", false).unwrap();
        assert_eq!(member.print_ranges(&[r(0, 3), r(4, 5)]), "a . return y");
        // Inside one range, what `print` prints.
        let source = Lexer::run(SOURCE, false).unwrap();
        let all = source.t.len();
        assert_eq!(source.print_ranges(&[r(0, all)]), source.print(0, all - 1));
        assert_eq!(source.print_ranges(&[]), "");
    }

    /// A file of tests whose test `cart::adds` holds the hooks of the file and of its
    /// `describe`, a constant, a module of the test side (which loads a fixture in
    /// turn), fixtures by their bytes, a path of the test side that holds no file and
    /// a manual mock; and loads a module tried, a path tried that holds no file, a
    /// stylesheet tried and a package, none of which it holds.
    const CART: &str = r#"import { describe, it, expect, beforeEach } from "vitest";
import { add } from "../src/cart";
import { basket } from "./test-utils";
import data from "./fixtures/data.json";
import "./fixtures/later.json";
import "../src/gone";
import "../src/cart.css";
import logo from "./fixtures/logo.svg";
vi.mock("../src/api");

const seed = 1;

beforeEach(() => { seed; });

describe("cart", () => {
  beforeEach(() => { open(); });
  it("adds", () => { expect(add(basket(seed))).toBe(data.n); });
  describe("empty", () => {
    beforeEach(() => { clear(); });
    it("has none", () => {});
  });
});

describe("other", () => {
  beforeEach(() => { other(); });
  it("adds", () => { require(name); });
});
"#;

    /// The module of the test side [`CART`] loads.
    const UTILS: &str = "import seedData from \"./fixtures/seed.json\";\nexport const basket = (n: number) => n + seedData.n;\n";

    /// The test of [`CART`] the tests of what is held ask about.
    const CART_ADDS: &str = "web/cart.test.ts::cart::adds";

    /// The tree of [`CART`]: what it loads, two manual mocks of the module it mocks
    /// (the first in Jest's order is held), and the module tried.
    async fn cart_tree(r: &Path) {
        write(r, "web/cart.test.ts", CART).await;
        write(r, "web/test-utils.ts", UTILS).await;
        write(r, "web/fixtures/data.json", "{\"n\": 2}\n").await;
        write(r, "web/fixtures/seed.json", "{\"n\": 1}\n").await;
        write(r, "web/fixtures/logo.svg", "<svg/>\n").await;
        write(r, "src/cart.ts", "export const add = (n: number) => n;\n").await;
        write(r, "src/cart.css", "a { color: red; }\n").await;
        write(r, "src/api.ts", "export const get = () => 1;\n").await;
        write(
            r,
            "src/__mocks__/api.js",
            "module.exports = { get: () => 0 };\n",
        )
        .await;
        write(r, "src/__mocks__/api.ts", "export const get = () => 2;\n").await;
    }

    #[tokio::test]
    async fn a_test_holds_its_way_its_file_and_what_it_loads_from_the_test_side() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        cart_tree(r).await;
        let held = text(r, CART_ADDS).await.unwrap();
        // Its own file twice (its call, then the context), then the other files in
        // the order of their paths, whatever the order they were reached in.
        assert_eq!(
            framed(&held),
            [
                f('@', "web/cart.test.ts"),
                f('@', "web/cart.test.ts"),
                f('@', "src/__mocks__/api.js"),
                f('=', "web/fixtures/data.json"),
                f('!', "web/fixtures/later.json"),
                f('=', "web/fixtures/logo.svg"),
                f('=', "web/fixtures/seed.json"),
                f('@', "web/test-utils.ts"),
            ]
        );
        let frames = frames(&held);
        assert_eq!(Some(frames[0].2.clone()), own_text(r, CART_ADDS).await);
        let context = &frames[1].2;
        for kept in [
            "import { add } from \"../src/cart\" ;",
            "vi . mock ( \"../src/api\" ) ;",
            "const seed = 1 ;",
            "beforeEach ( ( ) => { seed ; } ) ;",
            "describe ( \"cart\" , ( ) => { beforeEach ( ( ) => { open ( ) ; } ) ; } ) ;",
        ] {
            assert!(context.contains(kept), "{kept}: {context}");
        }
        for cut in [
            "clear",
            "other",
            "has none",
            "empty",
            "it ( \"adds\"",
            "require",
        ] {
            assert!(!context.contains(cut), "{cut}: {context}");
        }
        assert_eq!(
            frames[7].2,
            "import seedData from \"./fixtures/seed.json\" ; export const basket = ( n : number ) => n + seedData . n ;"
        );
        assert_eq!(frames[3].2, sha256_hex(b"{\"n\": 2}\n"));
        assert_eq!(frames[2].2, "module . exports = { get : ( ) => 0 } ;");
    }

    #[tokio::test]
    async fn an_edit_of_what_runs_with_a_test_changes_its_text_and_of_nothing_else_does_not() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        cart_tree(r).await;
        let before = text(r, CART_ADDS).await.unwrap();
        // Off its way, tried, or not the first manual mock: nothing it holds.
        let unheld = [
            (
                "web/cart.test.ts",
                CART.replace("clear();", "clear(1);"),
                CART.to_owned(),
            ),
            (
                "web/cart.test.ts",
                CART.replace("other();", "other(1);"),
                CART.to_owned(),
            ),
            (
                "web/cart.test.ts",
                CART.replace(
                    "it(\"has none\", () => {});",
                    "it(\"has none\", () => { 1; });",
                ),
                CART.to_owned(),
            ),
            (
                "src/cart.ts",
                "export const add = (n: number) => n + 1;\n".to_owned(),
                "export const add = (n: number) => n;\n".to_owned(),
            ),
            (
                "src/cart.css",
                "a { color: blue; }\n".to_owned(),
                "a { color: red; }\n".to_owned(),
            ),
            (
                "src/__mocks__/api.ts",
                "export const get = () => 3;\n".to_owned(),
                "export const get = () => 2;\n".to_owned(),
            ),
        ];
        for (path, edited, was) in &unheld {
            write(r, path, edited).await;
            assert_eq!(
                text(r, CART_ADDS).await.unwrap(),
                before,
                "{path}: {edited}"
            );
            write(r, path, was).await;
        }
        // A hook on its way, a constant, a mock of its file; a module of the test
        // side and the fixture it loads; a fixture by its bytes; the manual mock.
        let held = [
            (
                "web/cart.test.ts",
                CART.replace("open();", "open(1);"),
                CART.to_owned(),
            ),
            (
                "web/cart.test.ts",
                CART.replace("const seed = 1;", "const seed = 2;"),
                CART.to_owned(),
            ),
            (
                "web/cart.test.ts",
                CART.replace(
                    "vi.mock(\"../src/api\");",
                    "vi.mock(\"../src/api\", () => ({}));",
                ),
                CART.to_owned(),
            ),
            (
                "web/test-utils.ts",
                UTILS.replace("+ seedData.n", "- seedData.n"),
                UTILS.to_owned(),
            ),
            (
                "web/fixtures/seed.json",
                "{\"n\": 3}\n".to_owned(),
                "{\"n\": 1}\n".to_owned(),
            ),
            (
                "web/fixtures/data.json",
                "{\"n\": 3}\n".to_owned(),
                "{\"n\": 2}\n".to_owned(),
            ),
            (
                "web/fixtures/logo.svg",
                "<svg />\n".to_owned(),
                "<svg/>\n".to_owned(),
            ),
            (
                "src/__mocks__/api.js",
                "module.exports = { get: () => 1 };\n".to_owned(),
                "module.exports = { get: () => 0 };\n".to_owned(),
            ),
        ];
        for (path, edited, was) in &held {
            write(r, path, edited).await;
            assert_ne!(
                text(r, CART_ADDS).await.unwrap(),
                before,
                "{path}: {edited}"
            );
            write(r, path, was).await;
        }
        assert_eq!(text(r, CART_ADDS).await.unwrap(), before);
    }

    #[tokio::test]
    async fn a_path_of_the_test_side_that_holds_no_file_is_held_by_its_absence() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        cart_tree(r).await;
        // Held by its absence, the test is there: it is not told as cannot tell.
        assert!(reading(r, CART_ADDS).await.is_present());
        let before = text(r, CART_ADDS).await.unwrap();
        // A path tried that holds no file is not held: a file put there changes
        // nothing.
        write(r, "src/gone.ts", "export const x = 1;\n").await;
        assert_eq!(text(r, CART_ADDS).await.unwrap(), before);
        // A file put at the path of the test side is held by its bytes.
        write(r, "web/fixtures/later.json", "{}\n").await;
        let after = text(r, CART_ADDS).await.unwrap();
        assert_ne!(after, before);
        let framed = framed(&after);
        assert!(
            framed.contains(&f('=', "web/fixtures/later.json")),
            "{framed:?}"
        );
        assert!(
            !framed.contains(&f('!', "web/fixtures/later.json")),
            "{framed:?}"
        );
    }

    #[tokio::test]
    async fn the_paths_of_a_specifier_and_of_a_manual_mock_are_looked_at_in_their_order() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        write(
            r,
            "web/order.test.ts",
            "import \"./testing/a\";\nimport \"./testing/b\";\nimport \"./testing/c.ts\";\njest.mock(\"./api\");\nit(\"t\", () => {});\n",
        )
        .await;
        for path in [
            "web/testing/a.tsx",
            "web/testing/a.js",
            "web/testing/b/index.ts",
            "web/testing/b/index.js",
            "web/testing/c.ts",
            "web/api.ts",
            "web/__mocks__/api.mjs",
            "web/__mocks__/api.ts",
        ] {
            write(r, path, "export const x = 1;\n").await;
        }
        // `.tsx` before `.js`; `/index` once no ending finds a file; the path as
        // written first; `.mjs` before `.ts` for a manual mock.
        assert_eq!(
            framed(&text(r, "web/order.test.ts::t").await.unwrap()),
            [
                f('@', "web/order.test.ts"),
                f('@', "web/order.test.ts"),
                f('@', "web/__mocks__/api.mjs"),
                f('@', "web/testing/a.tsx"),
                f('@', "web/testing/b/index.ts"),
                f('@', "web/testing/c.ts"),
            ]
        );
    }

    #[tokio::test]
    async fn two_describes_of_one_title_that_hold_a_test_are_both_on_its_way() {
        const SAME: &str = "describe(\"d\", () => { beforeEach(() => { one(); }); it(\"t\", () => { 1; }); });\ndescribe(\"d\", () => { beforeEach(() => { two(); }); it(\"t\", () => { 2; }); });\ndescribe(\"d\", () => { beforeEach(() => { three(); }); it(\"u\", () => {}); });\n";
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        let name = "same.test.ts::d::t";
        write(r, "same.test.ts", SAME).await;
        let before = text(r, name).await.unwrap();
        for hook in ["one();", "two();"] {
            write(r, "same.test.ts", &SAME.replace(hook, "changed();")).await;
            assert_ne!(text(r, name).await.unwrap(), before, "{hook}");
        }
        write(r, "same.test.ts", &SAME.replace("three();", "changed();")).await;
        assert_eq!(text(r, name).await.unwrap(), before);
    }

    #[tokio::test]
    async fn what_a_test_holds_that_cannot_be_read_makes_it_cannot_tell() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        let loads = |specifier: &str| format!("import \"{specifier}\";\nit(\"t\", () => {{}});\n");
        write(r, "web/lex.test.ts", &loads("./testing/open")).await;
        write(r, "web/testing/open.ts", "x = (\n").await;
        write(r, "web/utf8.test.ts", &loads("./testing/bytes")).await;
        // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
        tokio::fs::write(r.join("web/testing/bytes.ts"), b"x = 1;\xff")
            .await
            .unwrap();
        write(r, "web/deep.test.ts", &loads("./testing/deep")).await;
        let deep = format!("x = {}1{};\n", "(".repeat(200), ")".repeat(200));
        write(r, "web/testing/deep.ts", &deep).await;
        write(r, "web/large.test.ts", &loads("./fixtures/large.json")).await;
        write(r, "web/fixtures/large.json", &"1".repeat(9_000)).await;
        let mut many = String::new();
        for i in 0..=MAX_HELD_FETCHES {
            many.push_str(&format!("import \"./fixtures/f{i}.json\";\n"));
            write(r, &format!("web/fixtures/f{i}.json"), "1\n").await;
        }
        many.push_str("it(\"t\", () => {});\n");
        write(r, "web/many.test.ts", &many).await;
        write(
            r,
            "web/dynamic.test.ts",
            "it(\"t\", () => { require(name); });\nit(\"u\", async () => { await import(`./fixtures/${n}.json`); });\nit(\"v\", () => {});\n",
        )
        .await;
        // Each file of tests here is within the bound, the large fixture past it.
        let space = JsTestSpace {
            max_file: 8_192,
            ..JsTestSpace::new(r.to_path_buf())
        };
        let cases = [
            (
                "web/lex.test.ts::t",
                "web/testing/open.ts, which the test holds, cannot be read: it does not lex as JavaScript or TypeScript: a `(` is not closed",
            ),
            (
                "web/utf8.test.ts::t",
                "web/testing/bytes.ts, which the test holds, cannot be read: it is not UTF-8",
            ),
            (
                "web/deep.test.ts::t",
                "web/testing/deep.ts, which the test holds, cannot be read: it nests brackets, substitutions of templates or elements deeper than 128",
            ),
            (
                "web/large.test.ts::t",
                "web/fixtures/large.json, which the test holds, cannot be read: it is larger than 8192 bytes",
            ),
            (
                "web/many.test.ts::t",
                "past the most files, or bytes of them, the walk of one test reads",
            ),
            (
                "web/dynamic.test.ts::t",
                "web/dynamic.test.ts loads a module by a name that is not a literal (at line 1, column 17)",
            ),
            (
                "web/dynamic.test.ts::u",
                "web/dynamic.test.ts loads a module by a name that is not a literal (at line 2, column 29)",
            ),
        ];
        let names: Vec<&str> = cases.iter().map(|(name, _)| *name).collect();
        let asked = asks(&names);
        let found = space.resolve(&asked).await.unwrap();
        let earlier =
            SpaceEarlier::resolve_earlier(&space, EARLIER, Side::After, &asked, &Vouched::none())
                .await
                .unwrap()
                .answer;
        for (name, says) in cases {
            match found[&n(name)].state(&Comparison::Bytes) {
                ArtifactState::Unknown(Untold::Said(why)) => {
                    assert!(why.as_str().contains(says), "{name}: {why}");
                }
                other => panic!("{name}: {other:?}"),
            }
            // Under version 1 the test is there: its call alone.
            assert!(earlier[&n(name)].is_present(), "{name}");
        }
        // A load by no literal in another test is cut with it.
        assert!(
            space
                .resolve(&asks(&["web/dynamic.test.ts::v"]))
                .await
                .unwrap()[&n("web/dynamic.test.ts::v")]
                .is_present()
        );
    }

    #[tokio::test]
    async fn a_test_lives_in_its_own_file_and_each_file_whose_tokens_or_bytes_it_holds() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        cart_tree(r).await;
        let only = |files: &[&str]| {
            let mut paths = files.iter().map(|f| f.parse::<RelPath>().unwrap());
            let first = paths.next().unwrap();
            Placement::Only(NonEmptySet::new(first, paths))
        };
        let names = BTreeSet::from([n(CART_ADDS), n("web/cart.test.ts::missing")]);
        let placed = NamePlaces::places(&JsTestSpace::new(r.to_path_buf()), Side::After, &names)
            .await
            .unwrap();
        // Not the path held by its absence, nor what is tried.
        assert_eq!(
            placed[&n(CART_ADDS)],
            only(&[
                "web/cart.test.ts",
                "src/__mocks__/api.js",
                "web/fixtures/data.json",
                "web/fixtures/logo.svg",
                "web/fixtures/seed.json",
                "web/test-utils.ts",
            ])
        );
        // A test that is not there lives where its own file would be.
        assert_eq!(
            placed[&n("web/cart.test.ts::missing")],
            only(&["web/cart.test.ts"])
        );
    }

    #[tokio::test]
    async fn an_edit_of_a_module_of_the_test_side_changes_only_the_tests_that_load_it() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        write(
            r,
            "web/a.test.ts",
            "import { basket } from \"./test-utils\";\nit(\"one\", () => { basket(1); });\nit(\"two\", () => {});\n",
        )
        .await;
        write(r, "web/b.test.ts", "it(\"three\", () => {});\n").await;
        write(r, "web/test-utils.ts", UTILS).await;
        write(r, "web/fixtures/seed.json", "{\"n\": 1}\n").await;
        let names = [
            "web/a.test.ts::one",
            "web/a.test.ts::two",
            "web/b.test.ts::three",
        ];
        let mut before = Vec::new();
        for name in names {
            before.push(text(r, name).await.unwrap());
        }
        write(r, "web/test-utils.ts", &UTILS.replace('+', "-")).await;
        let mut after = Vec::new();
        for name in names {
            after.push(text(r, name).await.unwrap());
        }
        assert_ne!(before[0], after[0]);
        assert_ne!(before[1], after[1]);
        assert_eq!(before[2], after[2]);
    }

    /// The places of a test that lives in `files`.
    fn lives_in(files: &[&str]) -> Placement {
        let mut paths = files.iter().map(|f| f.parse::<RelPath>().unwrap());
        let first = paths.next().unwrap();
        Placement::Only(NonEmptySet::new(first, paths))
    }

    /// Where the test `name` lives, as the project at `r` is.
    async fn places_of(r: &Path, name: &str) -> Placement {
        let names = BTreeSet::from([n(name)]);
        let placed = NamePlaces::places(&JsTestSpace::new(r.to_path_buf()), Side::After, &names)
            .await
            .unwrap();
        placed[&n(name)].clone()
    }

    #[tokio::test]
    async fn a_helper_imported_with_a_javascript_ending_is_held_from_its_typescript_file() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        let name = "web/esm.test.ts::sums";
        write(
            r,
            "web/esm.test.ts",
            "import { total } from \"./test-utils.js\";\nit(\"sums\", () => { total(1); });\n",
        )
        .await;
        write(
            r,
            "web/test-utils.ts",
            "export const total = (n: number) => n;\n",
        )
        .await;
        let before = text(r, name).await.unwrap();
        // Held by its file, not by the absence of the path as written.
        assert_eq!(
            framed(&before),
            [
                f('@', "web/esm.test.ts"),
                f('@', "web/esm.test.ts"),
                f('@', "web/test-utils.ts"),
            ]
        );
        assert_eq!(
            frames(&before)[2].2,
            "export const total = ( n : number ) => n ;"
        );
        write(
            r,
            "web/test-utils.ts",
            "export const total = (n: number) => n + 1;\n",
        )
        .await;
        assert_ne!(text(r, name).await.unwrap(), before);
        assert_eq!(
            places_of(r, name).await,
            lives_in(&["web/esm.test.ts", "web/test-utils.ts"])
        );
    }

    #[tokio::test]
    async fn the_file_as_written_and_every_typescript_substitute_are_held() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        write(
            r,
            "web/one.test.ts",
            "import \"./testing/one.js\";\nit(\"t\", () => {});\n",
        )
        .await;
        write(
            r,
            "web/all.test.ts",
            "import \"./testing/all.js\";\nit(\"t\", () => {});\n",
        )
        .await;
        let files = [
            "web/testing/one.js",
            "web/testing/one.ts",
            "web/testing/all.js",
            "web/testing/all.ts",
            "web/testing/all.tsx",
        ];
        for path in files {
            write(r, path, "export const x = 1;\n").await;
        }
        // The file as written and one substitute; the file as written and both.
        let cases: [(&str, &[&str]); 2] = [
            ("web/one.test.ts", &files[..2]),
            ("web/all.test.ts", &files[2..]),
        ];
        for (own, held) in cases {
            let name = format!("{own}::t");
            let before = text(r, &name).await.unwrap();
            let mut wanted = vec![f('@', own), f('@', own)];
            wanted.extend(held.iter().map(|path| f('@', path)));
            assert_eq!(framed(&before), wanted, "{own}");
            // An edit of any of them changes the text.
            for path in held {
                write(r, path, "export const x = 2;\n").await;
                assert_ne!(text(r, &name).await.unwrap(), before, "{path}");
                write(r, path, "export const x = 1;\n").await;
            }
            assert_eq!(text(r, &name).await.unwrap(), before);
            let mut lives = vec![own];
            lives.extend(held.iter().copied());
            assert_eq!(places_of(r, &name).await, lives_in(&lives), "{own}");
        }
    }

    #[tokio::test]
    async fn each_javascript_ending_finds_its_typescript_files() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        write(
            r,
            "web/ends.test.ts",
            "import \"./testing/a.jsx\";\nimport \"./testing/b.js\";\nimport \"./testing/c.mjs\";\nimport \"./testing/d.cjs\";\nimport \"./testing/e.js\";\nit(\"t\", () => {});\n",
        )
        .await;
        // `.jsx`: `.tsx` and `.ts`; `.js`: `.tsx` alone; `.mjs`: `.mts`; `.cjs`:
        // `.cts`; `.js`: `.ts` and `.tsx`. No file as written is there.
        let held = [
            "web/testing/a.ts",
            "web/testing/a.tsx",
            "web/testing/b.tsx",
            "web/testing/c.mts",
            "web/testing/d.cts",
            "web/testing/e.ts",
            "web/testing/e.tsx",
        ];
        for path in held {
            write(r, path, "export const x = 1;\n").await;
        }
        let mut wanted = vec![f('@', "web/ends.test.ts"), f('@', "web/ends.test.ts")];
        wanted.extend(held.iter().map(|path| f('@', path)));
        let ends = text(r, "web/ends.test.ts::t").await.unwrap();
        assert_eq!(framed(&ends), wanted);
    }

    #[tokio::test]
    async fn a_typescript_substitute_comes_before_an_ending_added_to_the_path_as_written() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        write(
            r,
            "web/first.test.ts",
            "import \"./testing/h.js\";\nit(\"t\", () => {});\n",
        )
        .await;
        write(r, "web/testing/h.ts", "export const x = 1;\n").await;
        write(r, "web/testing/h.js.ts", "export const x = 2;\n").await;
        let held = text(r, "web/first.test.ts::t").await.unwrap();
        assert_eq!(
            framed(&held),
            [
                f('@', "web/first.test.ts"),
                f('@', "web/first.test.ts"),
                f('@', "web/testing/h.ts"),
            ]
        );
    }

    #[tokio::test]
    async fn a_substitute_not_of_the_test_side_is_not_held() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        write(
            r,
            "web/tried.test.ts",
            "import \"../src/cart.js\";\nit(\"t\", () => {});\n",
        )
        .await;
        write(r, "src/cart.ts", "export const add = 1;\n").await;
        let held = text(r, "web/tried.test.ts::t").await.unwrap();
        assert_eq!(
            framed(&held),
            [f('@', "web/tried.test.ts"), f('@', "web/tried.test.ts")]
        );
        // An edit of it changes nothing.
        write(r, "src/cart.ts", "export const add = 2;\n").await;
        assert_eq!(text(r, "web/tried.test.ts::t").await.unwrap(), held);
    }

    #[tokio::test]
    async fn a_substitute_that_does_not_lex_makes_the_test_cannot_tell() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        // The file as written there too; the substitute alone.
        write(
            r,
            "web/there.test.ts",
            "import \"./testing/a.js\";\nit(\"t\", () => {});\n",
        )
        .await;
        write(r, "web/testing/a.js", "export const a = 1;\n").await;
        write(r, "web/testing/a.ts", "x = (\n").await;
        write(
            r,
            "web/alone.test.ts",
            "import \"./testing/b.js\";\nit(\"t\", () => {});\n",
        )
        .await;
        write(r, "web/testing/b.ts", "x = (\n").await;
        for (name, path) in [
            ("web/there.test.ts::t", "web/testing/a.ts"),
            ("web/alone.test.ts::t", "web/testing/b.ts"),
        ] {
            let why = unknown_why(r, name).await;
            let said = format!("{path}, which the test holds, cannot be read");
            assert!(why.contains(&said), "{name}: {why}");
            assert!(why.contains("it does not lex"), "{name}: {why}");
        }
    }

    #[tokio::test]
    async fn a_manual_mock_is_found_for_a_module_mocked_with_a_javascript_ending() {
        // The module as written and its substitute; the substitute alone.
        let both = ["web/api.js", "web/api.ts"];
        let alone = ["web/api.ts"];
        for modules in [&both[..], &alone[..]] {
            let root = tempfile::tempdir().unwrap();
            let r = root.path();
            write(
                r,
                "web/api.test.ts",
                "jest.mock(\"./api.js\");\nit(\"t\", () => {});\n",
            )
            .await;
            for module in modules {
                write(r, module, "export const get = () => 1;\n").await;
            }
            write(r, "web/__mocks__/api.ts", "export const get = () => 0;\n").await;
            let held = text(r, "web/api.test.ts::t").await.unwrap();
            assert_eq!(
                framed(&held),
                [
                    f('@', "web/api.test.ts"),
                    f('@', "web/api.test.ts"),
                    f('@', "web/__mocks__/api.ts"),
                ],
                "{modules:?}"
            );
        }
    }

    /// A tree for the bound of the walk of one test: a chain `src/testing/f0.ts`, …,
    /// one shorter than the bound, each importing the next by its `.ts` ending (one
    /// path each) and the last `./h.js`; `helpers` in `src/testing`, which import
    /// nothing; and a test `src/b<k>.test.ts::t` that imports `f<k>` for each `k` of
    /// 0, 1 and 2, whose walk so asks for 127, 126 or 125 paths of the chain (its own
    /// file is not one of them).
    async fn bound_tree(r: &Path, helpers: &[&str]) {
        let chain = MAX_HELD_FETCHES - 1;
        for i in 0..chain {
            let next = if i + 1 < chain {
                format!("import \"./f{}.ts\";\n", i + 1)
            } else {
                "import \"./h.js\";\n".to_owned()
            };
            write(
                r,
                &format!("src/testing/f{i}.ts"),
                &format!("{next}export const f{i} = {i};\n"),
            )
            .await;
        }
        for name in helpers {
            write(r, &format!("src/testing/{name}"), "export const h = 1;\n").await;
        }
        for k in 0..3 {
            write(
                r,
                &format!("src/b{k}.test.ts"),
                &format!("import \"./testing/f{k}.ts\";\ntest(\"t\", () => {{}});\n"),
            )
            .await;
        }
    }

    #[tokio::test]
    async fn a_substitute_past_the_bound_of_the_walk_makes_the_test_cannot_tell() {
        // The file as written and a substitute: after 127 paths of the chain, `h.js` is
        // the 128th path and `h.ts` the 129th; after 126, `h.tsx` is the 129th.
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        bound_tree(r, &["h.js", "h.ts"]).await;
        for (name, past) in [
            ("src/b0.test.ts::t", "src/testing/h.ts"),
            ("src/b1.test.ts::t", "src/testing/h.tsx"),
        ] {
            let why = unknown_why(r, name).await;
            assert!(why.contains(&format!("goes past {past}:")), "{name}: {why}");
        }
        // A substitute alone: after 125 paths of the chain, `h.js`, `h.ts` and `h.tsx`
        // are the 126th to the 128th, and the test is there; after 126, `h.tsx` is the
        // 129th.
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        bound_tree(r, &["h.ts"]).await;
        let held = text(r, "src/b2.test.ts::t").await.unwrap();
        let framed = framed(&held);
        assert!(framed.contains(&f('@', "src/testing/h.ts")), "{framed:?}");
        assert!(!framed.iter().any(|(mark, _)| *mark == '!'), "{framed:?}");
        let why = unknown_why(r, "src/b1.test.ts::t").await;
        assert!(why.contains("goes past src/testing/h.tsx:"), "{why}");
    }

    #[tokio::test]
    async fn version_1_reads_no_substitute() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        let name = "web/one.test.ts::t";
        write(
            r,
            "web/one.test.ts",
            "import \"./testing/h.js\";\nit(\"t\", () => {});\n",
        )
        .await;
        // A substitute that does not lex: version 2 cannot tell; version 1 does not
        // read it.
        write(r, "web/testing/h.ts", "x = (\n").await;
        let space = JsTestSpace::new(r.to_path_buf());
        let asked = asks(&[name]);
        let earlier =
            SpaceEarlier::resolve_earlier(&space, EARLIER, Side::After, &asked, &Vouched::none())
                .await
                .unwrap()
                .answer;
        assert!(earlier[&n(name)].is_present());
        assert_eq!(
            own_text(r, name).await.unwrap(),
            "it ( \"t\" , ( ) => { } )"
        );
        assert!(unknown_why(r, name).await.contains("web/testing/h.ts"));
    }

    #[tokio::test]
    async fn an_import_whose_substitute_is_the_tests_own_file_adds_nothing() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        write(
            r,
            "web/self.test.ts",
            "import \"./self.test.js\";\nit(\"t\", () => {});\n",
        )
        .await;
        let held = text(r, "web/self.test.ts::t").await.unwrap();
        // Its own file, walked already, is not held again; the path as written, which
        // holds no file, is not held by its absence.
        assert_eq!(
            framed(&held),
            [f('@', "web/self.test.ts"), f('@', "web/self.test.ts")]
        );
        assert_eq!(
            places_of(r, "web/self.test.ts::t").await,
            lives_in(&["web/self.test.ts"])
        );
    }

    /// The rows of js-test in the table of the answers of version 1 and of version 2
    /// (the design of the raise), each once per condition: version 1 is what
    /// `resolve_earlier` reads, version 2 what `resolve` does.
    #[tokio::test]
    async fn each_answer_of_version_1_comes_to_its_answer_of_version_2() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        write(r, "web/plain.test.ts", "it(\"t\", () => {});\n").await;
        write(r, "web/broken.test.ts", "it(\"t\", () => {\n").await;
        write(r, "web/made.test.ts", "it(name, () => {});\n").await;
        write(
            r,
            "web/hooked.test.ts",
            "beforeEach(() => {});\nit(\"t\", () => {});\n",
        )
        .await;
        write(
            r,
            "web/absent.test.ts",
            "import \"./fixtures/none.json\";\nit(\"t\", () => {});\n",
        )
        .await;
        write(
            r,
            "web/bytes.test.ts",
            "import \"./fixtures/one.json\";\nit(\"t\", () => {});\n",
        )
        .await;
        write(r, "web/fixtures/one.json", "1\n").await;
        write(
            r,
            "web/tried.test.ts",
            "import \"../src/cart\";\nimport \"../src/gone\";\nimport \"vitest\";\nit(\"t\", () => {});\n",
        )
        .await;
        write(
            r,
            "web/inner.test.ts",
            "it(\"t\", () => { require(\"../src/cart\"); require(\"vitest\"); });\n",
        )
        .await;
        write(r, "src/cart.ts", "export const add = 1;\n").await;
        write(
            r,
            "web/unread.test.ts",
            "import \"./testing/open\";\nit(\"t\", () => {});\n",
        )
        .await;
        write(r, "web/testing/open.ts", "x = (\n").await;
        write(
            r,
            "web/twins.test.ts",
            "it(\"t\", () => { 1; });\nit.skip(\"t\", () => { 2; });\n",
        )
        .await;
        write(
            r,
            "web/same.test.ts",
            "describe(\"d\", () => { it(\"t\", () => { 1; }); });\ndescribe(\"d\", () => { it(\"t\", () => { 2; }); });\n",
        )
        .await;
        let ignore: BTreeSet<LinePrefix> = ["#", "it", "beforeEach"]
            .iter()
            .map(|p| LinePrefix::new(p).unwrap())
            .collect();
        let lines = Comparison::Lines { ignore };
        let compared = BTreeSet::from([Comparison::Bytes, Comparison::Presence, lines.clone()]);
        let names = [
            "web/plain.test.ts",
            "web/none.test.ts::t",
            "web/plain.test.ts::missing",
            "web/broken.test.ts::t",
            "web/made.test.ts::x",
            "web/plain.test.ts::t",
            "web/hooked.test.ts::t",
            "web/absent.test.ts::t",
            "web/bytes.test.ts::t",
            "web/tried.test.ts::t",
            "web/inner.test.ts::t",
            "web/unread.test.ts::t",
            "web/twins.test.ts::t",
            "web/same.test.ts::d::t",
        ];
        let asked: SpaceAsks = names
            .iter()
            .map(|name| (n(name), compared.clone()))
            .collect();
        let space = JsTestSpace::new(r.to_path_buf());
        let two = space.resolve(&asked).await.unwrap();
        let one =
            SpaceEarlier::resolve_earlier(&space, EARLIER, Side::After, &asked, &Vouched::none())
                .await
                .unwrap()
                .answer;
        let same = |name: &str| assert_eq!(one[&n(name)], two[&n(name)], "{name}");
        let differ = |name: &str| {
            assert_ne!(
                one[&n(name)].state(&Comparison::Bytes),
                two[&n(name)].state(&Comparison::Bytes),
                "{name}"
            );
        };
        // 1: not a name.
        same("web/plain.test.ts");
        assert!(two[&n("web/plain.test.ts")].not_a_name_why().is_some());
        // 2: no file; 3: not found, and nothing may make it.
        for name in ["web/none.test.ts::t", "web/plain.test.ts::missing"] {
            same(name);
            assert_eq!(two[&n(name)], ArtifactReading::absent(), "{name}");
        }
        // 4: the file does not lex; 5: something may make the test.
        for name in ["web/broken.test.ts::t", "web/made.test.ts::x"] {
            same(name);
            assert!(
                matches!(
                    two[&n(name)].state(&Comparison::Bytes),
                    ArtifactState::Unknown(Untold::Said(_))
                ),
                "{name}"
            );
        }
        // 7: nothing held, the same hash; a module and a path tried, and a package,
        // held nothing (8c, as 7).
        same("web/plain.test.ts::t");
        same("web/inner.test.ts::t");
        // 7 for twins that hold nothing (their texts joined, the same hash).
        same("web/twins.test.ts::t");
        // 8 for twins in two `describe`s of one title: both are on the way, so their
        // heads are held, and the hash differs.
        differ("web/same.test.ts::d::t");
        let held = text(r, "web/same.test.ts::d::t").await.unwrap();
        assert_eq!(
            framed(&held),
            [f('@', "web/same.test.ts"), f('@', "web/same.test.ts")]
        );
        assert_eq!(
            frames(&held)[1].2,
            "describe ( \"d\" , ( ) => { } ) ; describe ( \"d\" , ( ) => { } ) ;"
        );
        // 7 under `lines` that drop every line, and under `presence`; 8 under `bytes`.
        let hooked = n("web/hooked.test.ts::t");
        differ("web/hooked.test.ts::t");
        assert_eq!(one[&hooked].state(&lines), two[&hooked].state(&lines));
        assert_eq!(
            one[&hooked].state(&Comparison::Presence),
            two[&hooked].state(&Comparison::Presence)
        );
        // 8a: a path of the test side that holds no file; 8b: a file not lexed of the
        // test side; 8c: what is tried and a package hold no frame (as 8, by its
        // context).
        for (name, frame) in [
            ("web/absent.test.ts::t", f('!', "web/fixtures/none.json")),
            ("web/bytes.test.ts::t", f('=', "web/fixtures/one.json")),
        ] {
            differ(name);
            assert!(two[&n(name)].is_present(), "{name}");
            assert!(
                framed(&text(r, name).await.unwrap()).contains(&frame),
                "{name}"
            );
        }
        differ("web/tried.test.ts::t");
        assert_eq!(
            framed(&text(r, "web/tried.test.ts::t").await.unwrap()),
            [f('@', "web/tried.test.ts"), f('@', "web/tried.test.ts")]
        );
        // 9: what it holds cannot be told.
        assert!(one[&n("web/unread.test.ts::t")].is_present());
        assert!(matches!(
            two[&n("web/unread.test.ts::t")].state(&Comparison::Bytes),
            ArtifactState::Unknown(Untold::Said(_))
        ));
        // 10: no listing, under either.
        fn lists_nothing<A: SpaceAdapter<List = CannotList>>() {}
        lists_nothing::<JsTestSpace>();
        // 11: where a test lives is the files it holds (the test above). 12: `current`
        // is the text of version 2.
        assert_ne!(
            text(r, "web/hooked.test.ts::t").await,
            own_text(r, "web/hooked.test.ts::t").await
        );
        assert_eq!(
            text(r, "web/plain.test.ts::t").await,
            own_text(r, "web/plain.test.ts::t").await
        );
    }
}
