//! The adapter of the space `rust-item`: the items of the Rust crates of a project,
//! by their path, as the documentation `cargo doc` writes knows them.
//!
//! | what | what it does | with |
//! |---|---|---|
//! | [`RustItemSpace::resolve`] | finds the build directory of the project at a side, looks up each path in the HTML rustdoc wrote under it, and reads what the item promises from its page | the tree of the project ([`ProjectTree`]) and of its built docs, `toml` |
//! | [`RustItemSpace::current`] | the text of what an item promises now | the same |
//! | [`NamePlaces`] | where an item is defined: the file its page links to as its source, under the directory the manifests give its crate | the same, and the manifests (`Cargo.toml`) of the project, `toml` |
//! | [`SpaceSuggest`] | for each gone name, the names there are now in the docs that end as it does, found by their content when an approval pinned some | the same |
//! | [`presets`] | the presets `rustdoc` (the space, `compare = "presence"`, `means = "depends"`) and `rustdoc-promise` (the space, `compare = "lines"`, `means = "depends"`) | values |
//!
//! ```text
//!   name ──a Rust path?── no ──► not a name (why)
//!     │ yes
//!   the build directory: CARGO_TARGET_DIR | build.target-dir of the root's cargo
//!   config | the conventional one beside the root's Cargo.toml
//!     ├─ none of them ──► cannot tell, each name
//!     └─ its doc directory, held against the sources of the side, once a side
//!        ├─ a page of the source is not as its file ──► cannot tell (not of its
//!        │                                              sources), each name
//!        └─ the directory of the crate in it
//!          ├─ no index.html, or one rustdoc did not write ──► cannot tell
//!          ├─ a crate that is none of the project's ──► cannot tell (not of its sources)
//!          └─ the path, segment by segment, in the HTML ──► absent | cannot tell (why)
//!               │ there                                      (a place: page, kind, member)
//!               └─ the promise of the place, read from its page
//!                    ├─ a promise ──► its text, hashed by each comparison asked
//!                    └─ not readable ──► there, for presence only (why)
//! ```
//!
//! Resolving runs no program: it reads the environment it is given, the files of
//! the project's cargo settings, and the HTML. A repository is read, never executed,
//! even by a command that only reads.
//!
//! # The names of the space
//!
//! A name is a Rust path: identifiers separated by `::`, the first the name of a
//! crate as rustdoc writes it (`whyshelf_core`, with `_` where the package name
//! has `-`), the last an item or a member of a type (`Type::method`,
//! `Enum::Variant`, `Struct::field`). There are no generics, no leading `::`, no
//! raw identifier (`r#type`), and no `crate`, `self`, `super` or `Self`. Any other
//! text is not a name of the space, and the adapter says so with why. A crate's own
//! name is a path too: its index.
//!
//! # Positions
//!
//! A name holds no position in a page or in the source: it names an item whole.
//!
//! # Equal names
//!
//! Segments are compared as written, case included. A name through a re-export and
//! the name of the item it leads to name one item, and have its promise (below). A
//! crate is written as rustdoc writes it (`whyshelf_core`), and a raw identifier is
//! no name, so no other spelling of a segment names the same item. No name is
//! rewritten into another.
//!
//! # One thing for a name
//!
//! A segment before the last is a module first, then an item whose members the last
//! segment names; an item is looked up in the order of [`ITEM_KINDS`]. Members of one
//! name on a page (`method.from` and `method.from-1`) are told by the first the page
//! has, and members of one name and two kinds by the order of [`MEMBER_KINDS`] (Known
//! limits, below).
//!
//! # Prefixes of the names
//!
//! `judge moved --prefix` moves every name under a prefix at once, and this adapter
//! says which names are under it and what each becomes
//! ([`NamePrefixes`]).
//! A prefix is a Rust path of one segment or more, read by the rules of a name's path
//! (so `crate::m`, a raw identifier or a directory is none). A name is under it when
//! its segments start with all of the prefix's: `app::m` is a prefix of `app::m`,
//! `app::m::f` and `app::m::Type::member`, and of no `app::mx::f`; the same name under
//! `to` is the segments of `to` and the rest of the name's. A `from` that is no Rust
//! path is no prefix of the space's names, and a `to` that is none makes each name
//! under `from` unbuildable, with why. Nothing is read of the docs: the answer is of
//! the names alone, and `resolve` tells whether each new name is there.
//!
//! # Suggesting moves
//!
//! `moves` asks where the names of approvals that nothing is behind now may have
//! moved ([`SpaceSuggest`]). The docs have no history, so a candidate is found by the
//! form of a name and, when an approval pinned content, by the content:
//!
//! 1. The names there are now are the modules and the items of the crates rustdoc
//!    wrote, from the listing of their directories: a module is a directory with an
//!    `index.html`, an item is a page `<kind>.<Name>.html` of a kind in
//!    [`ITEM_KINDS`], each by the rules a name is looked up by (the same files, the
//!    same order, the same places). No re-export, no page that only redirects and no
//!    path that leaves the root of the project and the build directory is a name, and
//!    no name of a crate that is none of the project's; the crates of the gone names
//!    are walked first. Every name is one `resolve` tells is there.
//! 2. The candidates of a gone name are the names that end as it does: the most
//!    segments, counted from the last, that any name of a crate has in common with it,
//!    and those names alone, in each crate (`app::old::m::Foo` has `app::new::m::Foo`
//!    and `app::new::sub::m::Foo`, and not `app::other::Foo`, when it has the first).
//!    The count is of a crate, the first segment of a name, so that a name that ends
//!    alike in more segments in another crate (`http::Error` for `myapp::http::Error`)
//!    does not hide one of the crate of the gone name that ends alike in fewer
//!    (`myapp::net::Error`). A name is never a candidate of itself or of another gone
//!    name.
//! 3. A member (`old::Type::m`) has as candidates the members of that name of the types
//!    that end as `old::Type` does, when the page of such a type has the anchor of the
//!    member, as a lookup of the member reads one; and of those, the most segments in
//!    common in each crate, as in 2 (counted among the types that have the anchor, so
//!    a type that ends alike in more segments and has no such member does not hide one
//!    that has it). The names that end as the member does, as a whole (a
//!    function `m`, say, ends alike in one segment), are candidates as any other, by
//!    the count of 2 together with these members; so when no type has the anchor of the
//!    member, they are all the candidates it has.
//! 4. A candidate is found by its content when an approval that pinned the gone name
//!    compares more than presence and the promise of the candidate (what an item
//!    promises, below), hashed as that approval hashed it, is the hash pinned: it is
//!    the same content. Any other candidate is found by the end of its name only,
//!    which is the form of a name and nothing more: it is no evidence that it is the
//!    same thing.
//! 5. A gone name keeps at most 16 candidates: the same content first, then the ones
//!    of the end only, a name in the crate of the gone one before another, then by
//!    name. That order decides only which candidates are kept within the bound; the
//!    answer is in the order of candidates (how each was found), and of one rank by
//!    name. The content of every candidate is looked at before any is cut, so one of
//!    the same content is never lost to the sixteen; the pages are read within the
//!    bounds below, shared by every gone name, the names searched one after another;
//!    within one gone name, those of the candidates in its crate before the others, and
//!    a page read already (the page of a member's type) is used whatever the bound. So a
//!    bound spent on the names searched before can leave a later name's candidate found
//!    by the end of its name only, with the note that the search stopped. More names
//!    found than kept is said, with how many were found.
//!
//! Each candidate carries every move of a prefix that leads from the gone name to it,
//! the widest first. A move is a leading part of each of the two names, or the whole of
//! it, with the same segments after it in both: the two names end with some segments
//! alike, and the segments left out of the parts are some of that end, from all of it
//! (or as many as leave a segment in each part) down to none. Left out none, the parts
//! are the whole of both names: the name moved as itself, which every candidate has,
//! and the only move of a candidate that ends alike in no segment. So a module that
//! keeps its name under another parent (`app::x::Foo` to `domain::x::Foo`) has the move
//! of the parents (`app` to `domain`), the move of the module (`app::x` to
//! `domain::x`) and the move of the name; the second stands where the first is refused
//! because another pinned item is still under `app`, and for the module itself
//! (`app::x` to `domain::x`) it is the move of its whole name. When one name ends with
//! all of the other (`app::parser::Token` and `parser::Token`), the moves are the
//! leading parts that keep one segment of that end on each side (`app::parser` to
//! `parser`) and the whole name. Each is made by
//! the rules a prefix of names is read by ([`NamePrefixes`], above) and kept only when
//! those rules take the gone name to exactly the candidate. The use case tries the moves that
//! more than one gone name has, the one a candidate found the best way carries first (a
//! move of the same content before one of the end only), then the one the most names
//! have, and suggests those that stand against what is there now: it does not try
//! whether the actor is admitted to declare them.
//!
//! The search is held to bounds, and a bound is a note, never an error: no more than
//! 20,000 names, 64 modules deep, 2,000 pages and 512 MiB of them in all, and a page
//! of at most [`MAX_PAGE_BYTES`]. A search that stops at one says it stopped (and how
//! many it had), a directory or a page that cannot be read is counted, and so is a
//! page that is too large; the candidates found until then stand. When where the docs
//! are cannot be told, or there is no directory of them, the note says so and nothing
//! is searched. A pin of presence only has no content to look for, and every candidate
//! of it is found by the end of its name.
//!
//! KNOWN LIMITATION: a name that was renamed where it stands (`m::Foo` to `m::Bar`) has
//! no candidate, since no segment at the end is alike; a name that is only reachable
//! by a public re-export (it has no page of its own, nor a module that holds it) is no
//! candidate, though a lookup of it says it is there. Docs that are not of the sources
//! are not searched (below, "What it stands on"), and the note `search_unavailable`
//! says why; the docs of a crate that is none of the manifests read are not walked,
//! so none of its names is a candidate. A gone name counts toward a move of a prefix only through the candidates
//! kept (at most 16):
//! one whose candidate was cut does not, and a move that fewer of them carry for that
//! is not tried. This is
//! a search for where a gone name moved and no list of the names there are: the space
//! still lists none ([`CannotList`]).
//!
//! # Where the docs are
//!
//! The build directory is the first of these that can be told, and the docs are in
//! its directory `doc`:
//!
//! 1. `CARGO_TARGET_DIR`, as the caller read it from the environment;
//! 2. `build.target-dir` in the cargo settings at the root of the project
//!    (`.cargo/config` when it is there, as cargo uses it over
//!    `.cargo/config.toml` when both are, else `.cargo/config.toml`), read as TOML;
//! 3. the directory [`TARGET_DIR_NAME`] beside the `Cargo.toml` at the root.
//!
//! Each side of a change tells its own: the settings and the `Cargo.toml` are read
//! from the tree of that side, and a relative directory is taken from its root. When
//! none can be told (no variable, no setting, no `Cargo.toml` at the root), or the
//! settings cannot be read, are larger than [`MAX_SETTINGS_BYTES`], or are reached
//! through a symbolic link that leaves the root, no name can be told.
//! Cargo settings in the directories above the
//! root or in cargo's home, and docs built for another target triple (`--target`),
//! are not read.
//!
//! Where the docs are is found by names of the side's tree: a relative directory is a
//! name under its top, and an absolute one is one only under a side read from a
//! directory. Docs under the root of the side, reached through no link out of it, are
//! read through the project's tree, so each side reads its own; docs elsewhere are
//! read on the file system where they are, and a run that reads two sides of a change
//! reads them at neither (each of their names cannot be told, with the one reason of
//! the tree: the place outside the project is of neither side). A run of one side
//! reads them as before. A run that reads a commit holds no build: docs inside the
//! project are read from the commit, where nothing was built, and docs outside are
//! told at neither side.
//!
//! The docs are held against the sources of the side before any page of them is read
//! (below, "What it stands on"): docs that are not of the sources as they are answer
//! no name, there or absent. Building them again is the project's: this adapter runs
//! no program and writes nothing, and says what to do instead.
//!
//! # What it stands on
//!
//! | sources (files of the side) | derived from them |
//! |---|---|
//! | the `.rs` files of the crates of the project, its manifests (`Cargo.toml`), and its cargo settings (`.cargo/config` and `.cargo/config.toml`) | the HTML `cargo doc` wrote |
//!
//! `CARGO_TARGET_DIR` says only where the derived docs are; it decides no answer.
//!
//! The docs are held against the sources by content, the whole build at once, once
//! for each side a run reads: rustdoc writes, for each file of a crate it documents, a
//! page of the source (`src/<crate>/<path>.html`) whose code block is the text of the
//! file as the compiler read it (a byte order mark at its start dropped, each CRLF as
//! LF, the last line break as it is). For each crate of the project in the docs (a
//! directory of a crate with its index, or a directory of its pages of the source),
//! every such page is laid beside the file of the side it is of (the rules are on the
//! page of the module that reads the manifests, `crates`, private: a page of the
//! output of a build script, under the build directory by its whole path, is not
//! compared, and any other page under the root by its whole path is, wherever the
//! build directory is, the root itself or a directory above it included) and compared
//! byte for byte. One page not as its file makes every name read from those docs one
//! that cannot be told, not of its sources ([`Untold::NotOfSources`]), with the first
//! such page in the order of their paths: a re-export crosses crates, so no crate is
//! told apart. So is a crate of the project whose docs hold no page of the source, a
//! name two packages give their crates, a page whose file climbs out of the project, a
//! manifest that cannot be read, and a crate in the docs whose package depends by a
//! path on a crate of the project whose pages of the source the docs do not hold
//! (built with `cargo doc -p <crate>`, rustdoc writes what a crate re-exports from
//! another into the docs of the first, with no page of the other's source). The crates
//! of the project are those of the manifests read ("Where a name lives", below); the
//! docs of any other crate (a dependency's, or one of a package those manifests do not
//! reach) are not held, and each of their names cannot be told, not of its sources:
//! nothing those manifests name is their source. A directory of the docs that cannot
//! be listed whole (an error, or a listing cut at its bound) cannot be held, and says
//! why. The holding reads at most 2,000 pages and 512 MiB of them in all, each page of
//! at most [`MAX_PAGE_BYTES`], 64 directories deep; past a bound, the docs cannot be
//! held, and no name of them is told. Docs with no directory at all are not built, as
//! before.
//!
//! KNOWN LIMITATION: what is held is that the files of the project the docs hold a
//! copy of are as they are. These are not held, and an answer from them can be old
//! with nothing said: a source a build script made, and what a macro reads from
//! outside the sources; a file read by `include_str!` or `include_bytes!` (a README);
//! an item re-exported from a dependency, whose version `Cargo.lock` may have moved;
//! docs built from the same sources with other features, `cfg` or toolchain. And these
//! are told as not of their sources though they may be (on the safe side): a crate
//! with two files that are one page once their `..` is dropped (`src/outside/near.rs`
//! and `outside/near.rs`: rustdoc writes one over the other); a build whose crate
//! reads, by `include!` or `#[path]`, a file outside both the project and the build
//! directory; a tree moved elsewhere with its build directory (building the docs
//! again mends it); docs built not to write the pages of the source; and the crates of
//! a package the manifests read do not reach (one deeper than a directory at the top
//! of a project with no manifest at its root, or one no workspace names). Building the
//! docs again is the project's: the recipe a check runs builds them first (this
//! repository's `just check` does, as its CI does), and a Git hook can help (one is
//! not copied by a clone, so it is no more than a help).
//!
//! # Reading the HTML
//!
//! rustdoc's HTML is no documented contract: this adapter reads the layout rustdoc
//! writes today, and a layout it does not find is "cannot tell" or "absent" as
//! below, never an error. The index of each crate must carry rustdoc's mark
//! ([`GENERATOR_MARK`]); a crate whose index does not is not read, and each of its
//! names cannot be told. Each name of a directory is compared as written, case
//! included, from the listing of its directory, so a file system that does not tell
//! case apart answers as one that does. A page larger than [`MAX_PAGE_BYTES`] is
//! not read, and what it would tell cannot be told. Neither is a page, or the
//! directory of a module, that leads outside both the root of the project and the
//! build directory once symbolic links are resolved: the build directory may be
//! outside the root, and is read where it is.
//!
//! | a segment | is found as |
//! |---|---|
//! | the crate | the directory of the crate with an `index.html` that rustdoc wrote |
//! | a module | a directory `<name>/` with an `index.html`, in its module's directory (a private module has none: rustdoc writes only pages that redirect) |
//! | an item | a file `<kind>.<Name>.html` in its module's directory, for each kind rustdoc writes ([`ITEM_KINDS`]) |
//! | an item re-exported with no page of its own | the anchor `id="reexport.<Name>"` in its module's `index.html`, whose link is followed to the item's page |
//! | a member of a type | an anchor `id="<kind>.<name>"` in the type's page, for each kind of member ([`MEMBER_KINDS`]) |
//!
//! A segment before the last is a module first, then an item whose members the
//! last segment names. A path is there when every segment is found, and absent when
//! the docs of its crate are there and a segment is not. It cannot be told when the
//! docs of its crate are not built or not rustdoc's, when a directory or a page on
//! the way cannot be read, or when it goes on through a re-export whose link leads
//! nowhere readable (another crate whose docs are not built, a URL, or a place
//! outside the docs once symbolic links are resolved). A link is followed with `/`
//! and `\` both read as separators.
//!
//! # What an item promises
//!
//! What an item promises is its declaration and its docs, as its page says them:
//!
//! | of | the declaration | the docs |
//! |---|---|---|
//! | an item (a struct, an enum, a trait, a function, a macro, ...) | the `item-decl` of its page | its top doc |
//! | a member (a method, a field, a variant, ...) | its code header | the docblock right after it (a method's, inside its toggle) |
//! | a variant | its code header | the docblock, then the fields the page lists under it |
//! | a module, a crate, a primitive type, a keyword | none: they have none | their top doc |
//!
//! The body of a function, the list of the impls of a type, the other members of its
//! page, the line `Source` and the sidebar are not in it. An edit of a function's
//! body, of an inherent method or of an impl changes nothing of the type. The
//! declaration of a type as rustdoc writes it lists its public fields (a struct), its
//! variants (an enum) and, for a trait, the signatures of its items (`fn resolve(&self)
//! -> u32;`, `type Item;`), so those are part of the type's promise: a public field,
//! a variant or a trait item added, dropped or retyped makes an approval that names
//! the type stale. The declaration of a constant holds its value (`pub const MAX:
//! u32 = 1;`, an associated constant's too), so a changed value does the same. A
//! member named on its own is its own promise. An item with no docs promises that,
//! and is told so: writing docs for it, or taking them away, is a change of its
//! promise. The text is the declaration and the docs, each line after `decl ` or
//! `doc ` (an empty line, empty), with the line breaks rustdoc wrote and no white
//! space collapsed by this adapter; whether white space and blank lines count is the
//! link's `compare` (`lines` collapses white space and leaves out blank lines,
//! `bytes` does neither). The rules of the text are on the page of the module that
//! reads a page (`promise`, private).
//!
//! # Known limits
//!
//! - A name reached only through a glob re-export of a public module
//!   (`pub use module::*`) reads as absent: rustdoc writes no anchor of its own for it.
//! - A member reached only through a type alias reads as absent: rustdoc writes the
//!   members of the aliased type outside the page of the alias.
//! - An item hidden from the docs (`#[doc(hidden)]`) reads as absent.
//! - A member that a type has through `Deref`, or through a blanket impl, reads as
//!   there: rustdoc writes it on the type's page.
//! - A raw identifier (`r#type`) is not a name.
//! - rustdoc's HTML is no contract: the layout read is the one of today. After the
//!   toolchain is raised, a declaration written another way (or a layout this adapter
//!   no longer reads) can make an approval stale, or an item unreadable, with no
//!   change of the code; this repository's end-to-end tests run `cargo doc` and watch
//!   the layout of the pinned toolchain.
//! - Members of one name (`method.from` and `method.from-1`) are told by the first the
//!   page has: the promise is that one's. Members of one name and two kinds (a field
//!   and a method `len`) are told by the order of [`MEMBER_KINDS`], not of the page:
//!   the promise is the method's.
//! - The docs of a method of a trait impl or of a blanket impl are the trait's (the
//!   text of the standard library, with its "Read more", included) and can change
//!   with the toolchain.
//! - What `span.item-info` says (deprecated, a feature a thing needs) is not in the
//!   promise.
//! - The impls of a type (the traits it implements, the methods it gains or loses)
//!   are not in the promise of the type: name a member to pin it. Its public fields,
//!   its variants and (a trait) its items' signatures are, for they are in its
//!   declaration.
//! - The value of a constant is in its declaration (`pub const MAX: u32 = 1;`, an
//!   associated constant's too), so a changed value is a change of its promise.
//! - A re-export is the promise of the item it leads to. A name through a glob
//!   re-export, a type alias or `#[doc(hidden)]` is as above. An item a macro makes
//!   is as rustdoc drew it.
//!
//! # What a reading has
//!
//! An item that is there and whose promise is read has the hashes of that promise's
//! text under each comparison asked ([`ArtifactReading::of_bytes`]): the preset
//! `rustdoc` (`presence`) tells only that it is there, and its page is not read when
//! presence is all that is asked; an edit of its docs or declaration is a change for
//! `lines` and `bytes`, and an edit of a body is not. One whose page cannot be read, or
//! has no declaration where its kind has one, or is laid out another way, has the hash
//! of [`Comparison::Presence`] only ([`ArtifactReading::there`]), and says why for any
//! other comparison: it is told as cannot tell, not as changed. There is no address,
//! and nothing is read back; but [`RustItemSpace::current`] returns the text of the
//! promise now, whatever the link compares, so the library's diff report item of an
//! approval of a link of any comparison, `presence` of the preset `rustdoc` included,
//! carries the text of what the item promises now (`current`). The `diff` command
//! shows none: it shows the current text only when the approved text can be read
//! back, and no text is kept at approval (see DEC-83's revisit). An approval's
//! freshness is still the comparison's, not the text's: an edit of the docs leaves a
//! `presence` approval fresh.
//!
//! # The answers
//!
//! | answer | when |
//! |---|---|
//! | there | every segment is found; with the hashes of its promise, or, when its page cannot be read as a promise (or only presence is asked), for presence only, with why |
//! | absent | the docs of its crate are there and rustdoc's, and a segment is not found |
//! | cannot tell | where the docs are cannot be told; the docs are not of the sources as they are, or its crate is none of the project's (not of its sources, above); the docs of its crate are not built or not rustdoc's; a directory or a page on the way cannot be read, is too large, or leads outside the root and the build directory; or it goes on through a re-export whose link leads nowhere readable |
//! | not a name | the text is no Rust path of the grammar above |
//!
//! # What is compared
//!
//! The content of a name is the text of what its item promises (above), read from a
//! page of at most [`MAX_PAGE_BYTES`]; the cargo settings are read up to
//! [`MAX_SETTINGS_BYTES`]. What of the text counts is the link's comparison.
//!
//! # Where it reads
//!
//! The cargo settings at the root of the project, and the docs in the build
//! directory it declares there or the caller gives (where the docs are, above),
//! which may be outside the root; nothing outside the root and that directory. Where
//! a name lives (below) reads the manifests of the project too.
//!
//! # Where a name lives
//!
//! An item lives in part in the file of the project that its page in the docs links to
//! as its source ([`Placement::Partly`]): the line `Source` of the heading of its page,
//! or of the element of a member (a field and a variant, declared in the body of their
//! type, take their type's), names a page `src/<crate>/<path>.html` of the docs, and
//! the file is the one that page is of, by the rules the docs are held against the
//! sources by (above, "What it stands on"): under the directory of the root file of
//! `<crate>`, or, for a file outside it, under the first directory above that holds
//! it; a part `up` read as `..`. That file is looked at in the tree of the side as the
//! space `file` looks at one: the placement is its path, or, through links inside the
//! root, each link entry and the name they lead to; it must be a file there. The thing
//! a name names is in part elsewhere: its docs are made by the build.
//!
//! Which directory holds a crate is read from the manifests: the `Cargo.toml` at the
//! root (its package) and those of the members of its workspace, each read as the
//! cargo settings are (through no link out of the root, at most
//! [`MAX_SETTINGS_BYTES`]). A member is a path, or a pattern of `*` and `?` in its
//! parts, the directories it matches that hold a `Cargo.toml`; a directory under a
//! path of `exclude` is taken out of what a pattern matches, and a member written as a
//! path stays. When the root has no `Cargo.toml`, the manifest of each directory at the
//! top of the tree (but one whose name starts with `.`) is read the same way, its
//! package and the members of its workspace, from that directory: a project whose
//! crate is in a directory of its own (`crate/Cargo.toml`) is read so, and one deeper
//! is not. The space `rust-test` reads the crates of the project by this one rule too.
//! The dependencies of a package are not read as crates of the project: an
//! item of one is none; a dependency by a path on a package of the project is read as
//! an edge between the two, for the holding of the docs (above).
//!
//! The crates of a package are as cargo makes them:
//!
//! - its library: the name and the path of `[lib]`; else, unless `autolib = false`,
//!   when the package has a file `src/lib.rs`, the name of the package with `-` as `_`
//!   and `src/lib.rs`;
//! - its binaries: those cargo finds by the layout (`src/main.rs` by the name of the
//!   package, and each `src/bin/<name>.rs` and `src/bin/<name>/main.rs` by its name),
//!   unless `autobins = false`, or the package is of the edition 2015 (the edition
//!   when none is written, or the workspace's when it is inherited) and declares a
//!   `[[bin]]` and does not say `autobins = true`; and each `[[bin]]`, in the place of
//!   a found one of its name, by its path, else the found one's, else `src/main.rs`
//!   when it has the name of the package, else `src/bin/<name>.rs` or
//!   `src/bin/<name>/main.rs`, whichever is there;
//! - a library and a binary of one name are the library, the one `cargo doc`
//!   documents.
//!
//! A name cannot be placed ([`Placement::Unplaced`], with why) when it is no Rust
//! path; when the docs cannot be read or the item is not in them (absent, or cannot
//! be told, as `resolve` says); when its page cannot be read or links to no page of
//! the source; when the docs are not of the sources as they are, or the crate is none
//! of the manifests read (a dependency's, or one they do not reach), two packages have
//! it, or something that might have
//! it cannot be read (a manifest, a member written with `**` or `[`, a member directory
//! that is a symbolic link, a directory of a package's source that cannot be listed);
//! when the path leads out of the project; or when the file is no file of the project,
//! or is read through a link that leaves the root or is broken. A source a build
//! writes is named by rustdoc by its whole path, under the build directory, so it is
//! no file of the project, and the reason does not repeat the path.
//!
//! [`Placement::Partly`]: whyshelf_core::domain::shelf::placement::Placement::Partly
//! [`Placement::Unplaced`]: whyshelf_core::domain::shelf::placement::Placement::Unplaced
//! [`Comparison::Presence`]: whyshelf_core::domain::shelf::artifact::Comparison::Presence
//! [`Untold::NotOfSources`]: whyshelf_core::domain::shelf::artifact::Untold::NotOfSources
//! [`ArtifactReading::of_bytes`]: whyshelf_core::domain::shelf::artifact::ArtifactReading::of_bytes

mod catalog;
mod crates;
mod docs_path;
mod docs_tree;
#[cfg(test)]
pub(crate) mod fixture;
mod held;
mod layout;
mod lookup;
mod moves;
mod outside_docs;
mod path;
mod promise;
mod sited;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tokio::sync::OnceCell;

use whyshelf_core::app::shelf::{
    Answers, Beyond, CannotList, DirListing, NamePlaces, NamePrefixes, NoReadBack, Side,
    SpaceAdapter, SpaceSuggest, StateList, VouchesNothing,
};
use whyshelf_core::domain::error::ValueError;
use whyshelf_core::domain::location::{PathLiteral, RelPath};
use whyshelf_core::domain::nonempty::{NonBlank, TextLiteral};
use whyshelf_core::domain::shelf::artifact::{
    ArtifactName, ArtifactReading, Comparison, InterpretationVersion, NotOfSources, PrefixMove,
    SpaceAsks, SpacePrefixes, SpaceReadings, SpaceRenamed, Vouched,
};
use whyshelf_core::domain::shelf::ledger::{GoneName, NameSuggestions};
use whyshelf_core::domain::shelf::placement::Placement;
use whyshelf_core::domain::shelf::schema::{BuiltinPresets, PresetName, PresetValues, Propagation};
use whyshelf_core::domain::shelf::store::Noticed;

use super::super::state::files::FileStates;
use super::super::state::{ProjectTree, StateError};
use super::file::{self, Bounded};
use catalog::CatalogLimits;
use crates::{Crates, SourceOf};
use docs_tree::{DocsAt, DocsTree, placed};
use held::{HeldDocs, HoldLimits};
pub use layout::{GENERATOR_MARK, ITEM_KINDS, MEMBER_KINDS};
use lookup::{Found, Lookup};
#[cfg(test)]
use outside_docs::list;
use path::RustPath;
use promise::{Promise, Unreadable};
use sited::Sited;

/// The name of the space this adapter resolves names in.
pub const RUST_ITEM_SPACE: &str = "rust-item";

/// The name of the preset of a link that stands on an item being there.
pub const RUSTDOC_PRESET: &str = "rustdoc";

/// The name of the preset of a link that stands on what an item promises (its
/// declaration and its docs).
pub const RUSTDOC_PROMISE_PRESET: &str = "rustdoc-promise";

/// The version of what this space extracts of a name, the text of what an item
/// promises read from its page, before a comparison makes a hash of it: raised when
/// that changes (the golden test of this module fixes it).
const INTERPRETATION: InterpretationVersion = InterpretationVersion::FIRST;

/// The name of the build directory cargo uses beside a `Cargo.toml` when nothing
/// names another.
pub const TARGET_DIR_NAME: &str = "target";

/// The most bytes of a page this adapter reads; a larger one cannot be told.
pub const MAX_PAGE_BYTES: u64 = 32 * 1024 * 1024;

/// The most bytes of a file of cargo settings this adapter reads; with a larger one,
/// where the docs are cannot be told. Settings are far smaller, and a file this small
/// is read and parsed where it is asked for.
pub const MAX_SETTINGS_BYTES: u64 = 1024 * 1024;

/// What a reading asked of presence only says of any other comparison.
const PRESENCE_ONLY: &str = "only presence was asked of the item, so what it promises was not read";

/// The presets this adapter offers, both `space` [`RUST_ITEM_SPACE`] and
/// `means = "depends"`:
///
/// - [`RUSTDOC_PRESET`], for a link to the items whose docs state a rule, that stands
///   on their being there (`compare = "presence"`): an edit of an item changes
///   nothing, and an item that goes away breaks the approvals that stand on it;
/// - [`RUSTDOC_PROMISE_PRESET`], for a link that stands on what an item promises
///   (`compare = "lines"`): a change of its declaration or its docs makes the
///   approvals that stand on it stale, and an edit of a body does not.
pub fn presets() -> BuiltinPresets {
    let preset = |name: &str, compare: &str| {
        let values = PresetValues {
            space: Some(RUST_ITEM_SPACE.to_owned()),
            compare: Some(compare.to_owned()),
            ignore: None,
            means: Some(Propagation::Depends),
        };
        // Not a name: no preset. The test of this module holds both to be names.
        PresetName::new(name).ok().map(|name| (name, values))
    };
    [
        preset(RUSTDOC_PRESET, "presence"),
        preset(RUSTDOC_PROMISE_PRESET, "lines"),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Why the items could not be resolved.
#[derive(Debug, thiserror::Error)]
pub enum RustItemError {
    /// The domain refused a reason this adapter gave (a bug if it ever happens: the
    /// reason is never blank).
    #[error("the domain refused a reason of the adapter")]
    Reason(#[source] ValueError),
    /// The state of the project could not be read at the side asked.
    #[error(transparent)]
    State(#[from] StateError),
}

/// The space [`RUST_ITEM_SPACE`]: it answers a move of a prefix, suggests where an
/// item moved (the names there are now in the docs that end as a gone one does, see
/// the module page, "Suggesting moves"), keeps nothing by address, lists no names
/// ([`CannotList`]), and says where an item is defined in part (the module page,
/// "Where a name lives").
impl SpaceAdapter for RustItemSpace {
    type Error = RustItemError;
    type Prefixes = Answers;
    type Suggest = Answers;
    type ReadBack = NoReadBack;
    type List = CannotList;
    type Places = Answers;
    type Earlier = whyshelf_core::app::shelf::NoEarlier;
    type Vouch = VouchesNothing;

    fn space(&self) -> &str {
        RUST_ITEM_SPACE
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
    ) -> Result<Noticed<SpaceReadings>, RustItemError> {
        self.resolve_at(side, asks).await.map(Noticed::quiet)
    }

    async fn current(
        &self,
        side: Side,
        name: &ArtifactName,
        _: &Vouched,
    ) -> Result<Option<Vec<u8>>, RustItemError> {
        self.current_at(side, name).await
    }
}

impl NamePrefixes for RustItemSpace {
    fn renamed(
        &self,
        names: &BTreeSet<ArtifactName>,
        of: &PrefixMove,
    ) -> Result<(SpacePrefixes, SpaceRenamed), RustItemError> {
        path::renamed(names, of).map_err(RustItemError::Reason)
    }
}

impl NamePlaces for RustItemSpace {
    async fn places(
        &self,
        side: Side,
        names: &BTreeSet<ArtifactName>,
    ) -> Result<BTreeMap<ArtifactName, Placement>, RustItemError> {
        self.places_at(side, names).await
    }
}

impl SpaceSuggest for RustItemSpace {
    /// The search reads the built docs, not the store of content by address: it tells
    /// nothing of the store.
    async fn suggest(
        &self,
        gone: &[GoneName],
    ) -> Result<Noticed<BTreeMap<ArtifactName, NameSuggestions>>, RustItemError> {
        let limits = CatalogLimits {
            page_bytes: self.max_page,
            ..CatalogLimits::default()
        };
        // The search reads the docs of the project as it is, through the space's own
        // state, as a reading of it does: docs not of the sources are not searched, and
        // the note says why.
        let lookup = self
            .lookup_at(Side::After)
            .await?
            .map_err(|none| none.to_string());
        moves::suggest(lookup, &limits, gone)
            .await
            .map(Noticed::quiet)
            .map_err(RustItemError::Reason)
    }
}

/// The items of the Rust crates of a project, as their built docs know them.
#[derive(Debug, Clone)]
pub struct RustItemSpace {
    /// The state of the project the settings of the build, and the built docs in it,
    /// are read from: every reading of the space, its search for moves too.
    state: ProjectTree,
    /// `CARGO_TARGET_DIR`, as the caller read it.
    target_dir: Option<PathBuf>,
    /// The most bytes of a page read.
    max_page: u64,
    /// Whether the docs of each side are of its sources, held once for the run. This is
    /// the one thing the space keeps between asks: the holding reads every page of the
    /// source, and `current` is asked once a name, while a command that reads writes
    /// nothing, so the sources and the docs do not change during a run and the answer
    /// is the same each time it would be made. The composition root makes one space a
    /// run; a test that changes a file makes the space again.
    held: Arc<HeldSides>,
}

/// The holding of the docs of each side, made at most once ([`OnceCell`]).
#[derive(Debug, Default)]
struct HeldSides {
    after: OnceCell<Result<HeldDocs, NoLookup>>,
    before: OnceCell<Result<HeldDocs, NoLookup>>,
}

/// Why no lookup of the docs of a side is made: where they are cannot be told or read,
/// or they are not of the sources of the side.
#[derive(Debug, Clone)]
enum NoLookup {
    Untold(String),
    NotOfSources(NotOfSources),
}

impl std::fmt::Display for NoLookup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Untold(why) => f.write_str(why),
            Self::NotOfSources(not) => write!(f, "{not}"),
        }
    }
}

impl RustItemSpace {
    /// The items of the project at `root`, read at one side (the root as it is), with
    /// `target_dir` the value of `CARGO_TARGET_DIR` (read by the caller; none when it
    /// is not set).
    ///
    /// The space holds the docs of each side against its sources once, the first time
    /// it reads them, and keeps what it found for its whole life (a clone shares it):
    /// one space serves one run, which writes nothing. A caller that changes the sources
    /// or the docs and asks again makes the space again; one it keeps answers from the
    /// first holding.
    pub fn new(root: PathBuf, target_dir: Option<PathBuf>) -> Self {
        Self::on(ProjectTree::files(FileStates::new(root)), target_dir)
    }

    /// The items of the project `state` reads, with `target_dir` as for
    /// [`new`](Self::new); the holding of the docs is kept for the life of the space,
    /// as there.
    pub fn on(state: ProjectTree, target_dir: Option<PathBuf>) -> Self {
        Self {
            state,
            target_dir: target_dir.filter(|dir| !dir.as_os_str().is_empty()),
            max_page: MAX_PAGE_BYTES,
            held: Arc::default(),
        }
    }

    /// For each name, as the project is ([`Side::After`]): not a name (no Rust path),
    /// there (with the hash of what it promises under each comparison asked, or under
    /// presence only, with why, when its page cannot be read), absent, or cannot tell
    /// (with why). Every name asked about has an answer.
    pub async fn resolve(&self, asks: &SpaceAsks) -> Result<SpaceReadings, RustItemError> {
        self.resolve_at(Side::After, asks).await
    }

    /// The text of what an item promises as the project is ([`Side::After`], what a
    /// link that compares its text compares), or none when the name is none, or the
    /// item is not there, or its promise cannot be told.
    ///
    /// None does not say which: the current bytes of the contract are bytes or none
    /// ([`SpaceAdapter::current`]), with no reason. Why an item that is there has no
    /// promise to read (its page cannot be read, is too large, or is laid out another
    /// way) is said by [`resolve`](Self::resolve), whose reading of it is there for
    /// presence and cannot be told, with why, for any other comparison.
    pub async fn current(&self, name: &ArtifactName) -> Result<Option<Vec<u8>>, RustItemError> {
        self.current_at(Side::After, name).await
    }

    /// [`resolve`](Self::resolve), at `side`.
    async fn resolve_at(
        &self,
        side: Side,
        asks: &SpaceAsks,
    ) -> Result<SpaceReadings, RustItemError> {
        self.state.reads(side)?;
        let mut readings = SpaceReadings::new();
        let mut paths = Vec::new();
        for (name, comparisons) in asks {
            match RustPath::parse(name.as_str()) {
                Ok(path) => paths.push((name, comparisons, path)),
                Err(why) => {
                    readings.insert(name.clone(), ArtifactReading::not_a_name(reason(why)?));
                }
            }
        }
        if paths.is_empty() {
            return Ok(readings);
        }
        let mut lookup = match self.lookup_at(side).await? {
            Ok(lookup) => lookup,
            Err(none) => {
                let reading = match none {
                    NoLookup::Untold(why) => ArtifactReading::cannot_tell(reason(why)?),
                    NoLookup::NotOfSources(not) => ArtifactReading::not_of_sources(not),
                };
                for (name, _, _) in paths {
                    readings.insert(name.clone(), reading.clone());
                }
                return Ok(readings);
            }
        };
        let presence_only = reason(PRESENCE_ONLY.to_owned())?;
        for (name, comparisons, path) in paths {
            let reading = match lookup.find(&path).await {
                // Only presence asked (the preset `rustdoc`): its page is not read.
                Found::There(_) if comparisons.iter().all(|c| *c == Comparison::Presence) => {
                    ArtifactReading::there(presence_only.clone())
                }
                Found::There(place) => {
                    let promise = lookup.promise(&place).await;
                    reading_of(promise, comparisons).await?
                }
                Found::Unread(why) => ArtifactReading::there(reason(why)?),
                Found::Absent => ArtifactReading::absent(),
                Found::CannotTell(why) => ArtifactReading::cannot_tell(reason(why)?),
                Found::NotOfSources(not) => ArtifactReading::not_of_sources(not),
            };
            readings.insert(name.clone(), reading);
        }
        Ok(readings)
    }

    /// [`current`](Self::current), at `side`.
    async fn current_at(
        &self,
        side: Side,
        name: &ArtifactName,
    ) -> Result<Option<Vec<u8>>, RustItemError> {
        self.state.reads(side)?;
        let Ok(path) = RustPath::parse(name.as_str()) else {
            return Ok(None);
        };
        let Ok(mut lookup) = self.lookup_at(side).await? else {
            return Ok(None);
        };
        Ok(match lookup.find(&path).await {
            Found::There(place) => match lookup.promise(&place).await {
                Ok(promise) => Some(promise.text().into_bytes()),
                // The port has no place for why (see `current`): `resolve` says it.
                Err(_unreadable) => None,
            },
            Found::Unread(_) | Found::Absent | Found::CannotTell(_) | Found::NotOfSources(_) => {
                None
            }
        })
    }

    /// Where each of `names` lives at `side`, by the rule on the page of the module
    /// ("Where a name lives"): the file of the project its page links to as its
    /// source, in part; or, with why, unplaced. Every name has an answer; the docs and
    /// the manifests are read once for them all.
    async fn places_at(
        &self,
        side: Side,
        names: &BTreeSet<ArtifactName>,
    ) -> Result<BTreeMap<ArtifactName, Placement>, RustItemError> {
        /// What an item that is not in the docs is placed as.
        const NOT_IN_THE_DOCS: TextLiteral =
            TextLiteral::new("no item of the built docs has the name, so its source is not known");
        self.state.reads(side)?;
        let mut placed = BTreeMap::new();
        let mut paths = Vec::new();
        for name in names {
            match RustPath::parse(name.as_str()) {
                Ok(path) => paths.push((name, path)),
                Err(why) => {
                    placed.insert(name.clone(), Placement::Unplaced(reason(why)?));
                }
            }
        }
        if paths.is_empty() {
            return Ok(placed);
        }
        let mut lookup = match self.lookup_at(side).await? {
            Ok(lookup) => lookup,
            Err(none) => {
                let why = reason(none.to_string())?;
                for (name, _) in paths {
                    placed.insert(name.clone(), Placement::Unplaced(why.clone()));
                }
                return Ok(placed);
            }
        };
        for (name, path) in paths {
            let file = match lookup.find(&path).await {
                Found::There(place) => match lookup.source(&place).await {
                    // What the page of the source is of, by the rule the holding of the
                    // docs reads it by.
                    Ok(source) => {
                        let (crates, sited) = lookup.held().sources();
                        match crates.file_of(&source, sited).await {
                            SourceOf::File(file) => Ok(file),
                            other => Err(other.unplaced(&source).unwrap_or_default()),
                        }
                    }
                    Err(why) => Err(why),
                },
                Found::Unread(why) | Found::CannotTell(why) => Err(why),
                Found::NotOfSources(not) => Err(not.to_string()),
                Found::Absent => Err(NonBlank::from(NOT_IN_THE_DOCS).into_string()),
            };
            // The file is looked at in the tree of the side, as the space `file` looks
            // at one: through no link out of the root, and a file of the project.
            let placement = match file {
                Ok(file) => match file::placed_within(&self.state, side, &file).await {
                    file::Placed::Files { files, there: true } => Placement::Partly(files),
                    file::Placed::Files { there: false, .. } => {
                        Placement::Unplaced(reason(crates::NOT_A_FILE.to_owned())?)
                    }
                    file::Placed::Unplaced(why) => Placement::Unplaced(reason(why)?),
                },
                Err(why) => Placement::Unplaced(reason(why)?),
            };
            placed.insert(name.clone(), placement);
        }
        Ok(placed)
    }

    /// The lookup of the built docs of `side`, or why there is none: where they are
    /// cannot be told ([`docs_at`](Self::docs_at)), they are where the run cannot read
    /// them ([`DocsAt::Untold`]: outside the project in a run of two sides), or they are
    /// not of the sources of the side ([`held::hold`]). Every reading of the docs
    /// (`resolve`, `current`, where names live, the search for moves) has its lookup
    /// here, so none reads a page of docs not held against the sources.
    async fn lookup_at(&self, side: Side) -> Result<Result<Lookup, NoLookup>, RustItemError> {
        let cell = match side {
            Side::After => &self.held.after,
            Side::Before => &self.held.before,
        };
        let held = cell.get_or_try_init(|| self.held_at(side)).await?;
        Ok(held.clone().map(|held| Lookup::on(held, self.max_page)))
    }

    /// The docs of `side` held against its sources, or why no lookup is made: the one
    /// place the holding is asked, and where the build directory and the root it is
    /// held by are found ([`Sited`], from [`docs_at`](Self::docs_at)).
    async fn held_at(&self, side: Side) -> Result<Result<HeldDocs, NoLookup>, RustItemError> {
        let at = match self.docs_at(side).await {
            Ok(at) => at,
            Err(why) => return Ok(Err(NoLookup::Untold(why))),
        };
        let docs = match DocsTree::of(&self.state, side, at).await? {
            Ok(docs) => docs,
            Err(why) => return Ok(Err(NoLookup::Untold(why.as_str().into_owned()))),
        };
        let sited = Sited::of(&self.state, side, &docs).await?;
        let crates = Crates::of(&self.state, side).await;
        Ok(held::hold(
            &self.state,
            side,
            docs,
            crates,
            sited,
            &HoldLimits::default(),
        )
        .await
        .map_err(NoLookup::NotOfSources))
    }

    /// The directory rustdoc writes the docs of the project in, as the project is
    /// ([`Side::After`]), as a path of the file system: what a test asks of where the
    /// space reads.
    #[cfg(test)]
    async fn docs(&self) -> Result<PathBuf, String> {
        match self.docs_at(Side::After).await? {
            DocsAt::Inside(docs) => self
                .state
                .path_of(Side::After, &docs)
                .map_err(|e| e.to_string()),
            DocsAt::Outside { docs, .. } => Ok(docs),
            DocsAt::Untold(why) => Err(why.as_str().into_owned()),
        }
    }

    /// Where rustdoc writes the docs of the project at `side` (the rule on the page
    /// of the module, each place read from the tree of that side), or why it cannot be
    /// told: `CARGO_TARGET_DIR`, then the cargo settings, then beside a `Cargo.toml`.
    /// Which of them names the directory is told here; where that directory is, by
    /// names of the side's tree, is told by `placed` alone.
    async fn docs_at(&self, side: Side) -> Result<DocsAt, String> {
        self.state.reads(side).map_err(|e| e.to_string())?;
        let dir = match &self.target_dir {
            Some(dir) => Some(dir.clone()),
            None => self.configured_target_dir(side).await?,
        };
        let docs = match dir {
            Some(dir) => dir.join("doc"),
            None => {
                let beside = match self.state.list(side, None).await {
                    Ok(DirListing::All(entries) | DirListing::Cut { entries, .. }) => entries
                        .named
                        .contains_key(&RelPath::from(PathLiteral::new("Cargo.toml"))),
                    Ok(DirListing::NotADir(_)) | Err(_) => false,
                };
                if !beside {
                    let top = self
                        .state
                        .beyond_path(
                            side,
                            &Beyond {
                                dir: None,
                                parts: Vec::new(),
                            },
                        )
                        .map_err(|e| e.to_string())?;
                    return Err(format!(
                        "where the docs are built is not known: CARGO_TARGET_DIR is not set, no cargo setting at {} names build.target-dir, and it has no Cargo.toml",
                        top.display()
                    ));
                }
                Path::new(TARGET_DIR_NAME).join("doc")
            }
        };
        placed(&self.state, side, docs)
            .await
            .map_err(|e| e.to_string())
    }

    /// `build.target-dir` of the first cargo settings file at the root of `side`, if
    /// one names it; why, when a file there cannot be read as settings.
    async fn configured_target_dir(&self, side: Side) -> Result<Option<PathBuf>, String> {
        // Cargo uses the legacy name when both are there (with a warning).
        // Read by the rules of the space `file`: nothing through a link that leaves the
        // root, and within a bound of bytes.
        const SETTINGS: [PathLiteral; 2] = [
            PathLiteral::new(".cargo/config"),
            PathLiteral::new(".cargo/config.toml"),
        ];
        for at in SETTINGS {
            let at = RelPath::from(at);
            let file = self.state.path_of(side, &at).map_err(|e| e.to_string())?;
            let text = match file::read_within(&self.state, side, &at, MAX_SETTINGS_BYTES).await {
                Ok(Bounded::Bytes(bytes)) => bytes,
                Ok(Bounded::NoFile) => continue,
                Ok(Bounded::Outside) => {
                    return Err(format!(
                        "{} leads outside the root of the project, or is broken: nothing is read through it",
                        file.display()
                    ));
                }
                Ok(Bounded::TooLarge) => {
                    return Err(format!(
                        "{} is larger than {MAX_SETTINGS_BYTES} bytes, and is not read",
                        file.display()
                    ));
                }
                Ok(Bounded::Untold(why)) => {
                    return Err(format!("{} cannot be read: {why}", file.display()));
                }
                Err(e) => return Err(format!("{} cannot be read: {e}", file.display())),
            };
            let text = String::from_utf8(text)
                .map_err(|_| format!("{} is not UTF-8 text", file.display()))?;
            let settings: toml::Table = text
                .parse()
                .map_err(|e| format!("{} is not TOML: {e}", file.display()))?;
            return match settings.get("build").and_then(|b| b.get("target-dir")) {
                None => Ok(None),
                Some(toml::Value::String(dir)) if !dir.is_empty() => Ok(Some(PathBuf::from(dir))),
                Some(_) => Err(format!(
                    "{} names a build.target-dir that is no directory",
                    file.display()
                )),
            };
        }
        Ok(None)
    }
}

/// The domain's reason of a text this adapter wrote.
fn reason(why: String) -> Result<NonBlank, RustItemError> {
    NonBlank::new(why).map_err(RustItemError::Reason)
}

/// The reading of an item that is there: the one place it is made. The text of its
/// promise is hashed as each comparison asked counts it, on a blocking thread (a
/// text may be as large as its page); a promise that cannot be read is there for
/// presence only, and any other comparison cannot be told, for that reason.
async fn reading_of(
    promise: Result<Promise, Unreadable>,
    comparisons: &BTreeSet<Comparison>,
) -> Result<ArtifactReading, RustItemError> {
    match promise {
        Ok(promise) => {
            let text = promise.text();
            let asked = comparisons.clone();
            match super::on_blocking(text.len(), move || {
                ArtifactReading::of_bytes(text.as_bytes(), &asked, None)
            })
            .await
            {
                Ok(reading) => Ok(reading),
                Err(why) => Ok(ArtifactReading::there(reason(format!(
                    "the hash of what the item promises stopped: {why}"
                ))?)),
            }
        }
        Err(unreadable) => Ok(ArtifactReading::there(reason(unreadable.to_string())?)),
    }
}

#[cfg(test)]
mod tests {
    //! The pages of these tests are written by hand, in the layout rustdoc 1.95
    //! writes (its classes and the order of its elements), with words of this
    //! repository only: no page rustdoc wrote, and no text of the standard library,
    //! is copied into one. Most of them are only as much of a page as finding a name
    //! needs (so what they promise cannot be read, and each says so); the pages of
    //! the tests of `promise` and of what an item promises below are laid out whole.
    //! The end-to-end tests of the command line run `cargo doc` on a crate and watch
    //! the layout of the real thing.

    use std::path::Path;

    use sha2::{Digest, Sha256};
    use whyshelf_core::domain::nonempty::NonEmptySet;
    use whyshelf_core::domain::shelf::artifact::{ArtifactState, Comparison, NamePrefix, Untold};

    use super::super::conformance;
    use super::*;

    fn n(text: &str) -> ArtifactName {
        ArtifactName::new(text).unwrap()
    }

    fn asks(names: &[&str]) -> SpaceAsks {
        names
            .iter()
            .map(|t| (n(t), BTreeSet::from([Comparison::Presence])))
            .collect()
    }

    /// The names asked under presence and under the comparisons of a text.
    fn asks_text(names: &[&str]) -> SpaceAsks {
        let comparisons = BTreeSet::from([Comparison::Presence, Comparison::Bytes, lines()]);
        names.iter().map(|t| (n(t), comparisons.clone())).collect()
    }

    /// The items whose docs are under `target`, given as `CARGO_TARGET_DIR`, of the
    /// project in the directory `project` under it (outside of which the docs are): the sources
    /// [`fixture::sources`] writes there.
    fn at_target(target: &Path) -> RustItemSpace {
        RustItemSpace::new(target.join("project"), Some(target.to_path_buf()))
    }

    /// The sources of the docs under `target` of the crates `crates`, as
    /// [`at_target`] reads them.
    async fn sourced(target: &Path, crates: &[&str]) {
        fixture::sources(&target.join("project"), &target.join("doc"), crates).await;
    }

    /// Whether the reading tells the thing is there under presence, with the one
    /// hash presence has.
    fn is_there(reading: &ArtifactReading) -> bool {
        reading.state(&Comparison::Presence)
            == ArtifactState::Present(Comparison::Presence.fingerprint(&[]))
    }

    /// Why the reading cannot tell the thing under `comparison`, when it cannot.
    fn untold_why(reading: &ArtifactReading, comparison: &Comparison) -> Option<String> {
        match reading.state(comparison) {
            ArtifactState::Unknown(Untold::Said(why)) => Some(why.as_str().to_owned()),
            _ => None,
        }
    }

    fn lines() -> Comparison {
        Comparison::Lines {
            ignore: BTreeSet::new(),
        }
    }

    /// The hash of `text` under `comparison`.
    fn hash_of(text: &[u8], comparison: &Comparison) -> ArtifactState {
        ArtifactState::Present(comparison.fingerprint(text))
    }

    async fn write(dir: &Path, at: &str, text: &str) {
        let full = dir.join(at);
        if let Some(parent) = full.parent() {
            // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
            tokio::fs::create_dir_all(parent).await.unwrap();
        }
        // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
        tokio::fs::write(full, text).await.unwrap();
    }

    /// A page with these anchors, as rustdoc writes them.
    fn page(ids: &[&str]) -> String {
        let anchors: String = ids
            .iter()
            .map(|id| format!("<section id=\"{id}\" class=\"method\"></section>"))
            .collect();
        format!(
            "<!DOCTYPE html><html><head>{GENERATOR_MARK}</head><body><main>{anchors}</main></body></html>"
        )
    }

    /// The index of a module with these re-exports, each `(name, link)`.
    fn index(reexports: &[(&str, Option<&str>)]) -> String {
        let entries: String = reexports
            .iter()
            .map(|(name, link)| match link {
                Some(href) => format!(
                    "<dt id=\"reexport.{name}\"><code>pub use inner::<a class=\"struct\" href=\"{href}\" title=\"x\">{name}</a>;</code></dt>"
                ),
                None => format!("<dt id=\"reexport.{name}\"><code>pub use {name};</code></dt>"),
            })
            .collect();
        format!(
            "<!DOCTYPE html><html><head>{GENERATOR_MARK}</head><body><h2 id=\"reexports\">Re-exports</h2><dl>{entries}</dl></body></html>"
        )
    }

    /// A page rustdoc writes for an item of a private module: it only redirects.
    fn redirect(to: &str) -> String {
        format!(
            "<!DOCTYPE html><html><head><meta http-equiv=\"refresh\" content=\"0;URL={to}\"><title>Redirection</title></head><body><p>Redirecting to <a href=\"{to}\">{to}</a>...</p></body></html>"
        )
    }

    /// A build directory with the docs of the crate `demo`, laid out as rustdoc
    /// writes them; the crate `other` is not built, and `fake` is not rustdoc's.
    async fn demo() -> tempfile::TempDir {
        let target = tempfile::tempdir().unwrap();
        let d = target.path();
        write(
            d,
            "doc/demo/index.html",
            &index(&[
                ("Thing", Some("inner/struct.Thing.html")),
                ("Back", Some("inner\\struct.Thing.html")),
                ("infra", Some("../demo_infra/index.html")),
                ("ext", Some("../other/index.html")),
                (
                    "Far",
                    Some("https://docs.rs/far/latest/far/struct.Far.html"),
                ),
                ("bare", None),
            ]),
        )
        .await;
        write(
            d,
            "doc/demo/struct.Shelf.html",
            &page(&[
                "method.build",
                "structfield.root",
                "associatedconstant.MAX",
                "method.fmt-1",
            ]),
        )
        .await;
        write(
            d,
            "doc/demo/enum.Cause.html",
            &page(&["variant.Gone", "method.severity"]),
        )
        .await;
        write(
            d,
            "doc/demo/trait.Source.html",
            &page(&["tymethod.resolve", "method.spaces", "associatedtype.Error"]),
        )
        .await;
        for kind_and_name in [
            "fn.expand",
            "type.Asks",
            "constant.MAX",
            "static.COUNT",
            "macro.shelf",
            "union.Raw",
            "attr.marker",
            "derive.Shelfish",
        ] {
            write(d, &format!("doc/demo/{kind_and_name}.html"), &page(&[])).await;
        }
        write(d, "doc/demo/sidebar-items.js", "").await;
        write(d, "doc/demo/inner/index.html", &index(&[])).await;
        write(
            d,
            "doc/demo/inner/struct.Thing.html",
            &page(&["method.new"]),
        )
        .await;
        write(d, "doc/demo/inner/fn.helper.html", &page(&[])).await;
        // A private module: no index, only pages that redirect to the item's place.
        write(
            d,
            "doc/demo/hidden/fn.expand.html",
            &redirect("../../demo/fn.expand.html"),
        )
        .await;
        write(d, "doc/demo_infra/index.html", &index(&[])).await;
        write(d, "doc/demo_infra/fn.open.html", &page(&[])).await;
        write(
            d,
            "doc/fake/index.html",
            "<!DOCTYPE html><html><head></head><body></body></html>",
        )
        .await;
        write(d, "doc/fake/struct.A.html", &page(&[])).await;
        sourced(d, &["demo", "demo_infra", "fake"]).await;
        target
    }

    fn unknown_why(reading: &ArtifactReading) -> Option<String> {
        match reading.state(&Comparison::Presence) {
            ArtifactState::Unknown(Untold::Said(why)) => Some(why.as_str().to_owned()),
            _ => None,
        }
    }

    #[test]
    fn the_adapter_offers_the_presets_rustdoc_and_rustdoc_promise_for_its_space() {
        let values = |compare: &str| PresetValues {
            space: Some("rust-item".to_owned()),
            compare: Some(compare.to_owned()),
            ignore: None,
            means: Some(Propagation::Depends),
        };
        assert_eq!(
            presets(),
            BuiltinPresets::from([
                (PresetName::new(RUSTDOC_PRESET).unwrap(), values("presence")),
                (
                    PresetName::new(RUSTDOC_PROMISE_PRESET).unwrap(),
                    values("lines")
                ),
            ])
        );
        assert_eq!(RUSTDOC_PRESET, "rustdoc");
        assert_eq!(RUSTDOC_PROMISE_PRESET, "rustdoc-promise");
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
    const PRESETS: &[PresetRow] = &[
        (
            "rustdoc",
            "rust-item",
            "presence",
            None,
            Propagation::Depends,
        ),
        (
            "rustdoc-promise",
            "rust-item",
            "lines",
            None,
            Propagation::Depends,
        ),
    ];

    #[test]
    fn the_built_in_presets_of_rust_item_keep_their_values() {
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

    /// What the space extracted of each fixture, by the version of
    /// [`INTERPRETATION`] it was fixed at, `(version, fixture, sha256)`. Append only:
    /// a row of a past version is kept, and a change adds the rows of a new version.
    const EXTRACTED: &[(u32, &str, &str)] = &[
        (
            1,
            "docs demo",
            "959e1f00bec07eb4aa680b098f75a9b3bfd7c45659178c87d192bd6d33381b53",
        ),
        (
            1,
            "docs demo::Shelf",
            "66738ae405a3b076685a29df652d919497948a8214cd97d374f6378c3ef80f10",
        ),
        (
            1,
            "docs demo::Shelf::put",
            "1fc845e0b071409c81fb27971b43b6adcdc1236c3c87e2eef44a2d7dfc3b39b3",
        ),
        (
            1,
            "docs demo::Shelf::bare",
            "8dcbc66b0aabd94e8bdb6938e78c74b24d5683fdb92c4f74088dd9c2a5496708",
        ),
        (
            1,
            "docs demo::free",
            "a31481f64d77b32dfed42ec957f330860148b37d510399d67133d51b9ddab44b",
        ),
        (
            1,
            // The hash of no bytes: what is extracted of this item is empty.
            "docs demo::inner",
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        ),
        (
            1,
            "no docs demo::Shelf",
            "6f72f8ca3387185ee8550fda28bca5e3441ff285fa23ebc9776d34032801d30a",
        ),
    ];

    /// What each fixture is extracted as now, against the rows of [`EXTRACTED`]:
    /// every mismatch, a row of each version up to the current one, and a row of
    /// the current one for each fixture. A fixture of which nothing is extracted is
    /// no fixture of what is extracted.
    fn golden_wrongs(extracted: &[(String, Option<Vec<u8>>)]) -> Vec<String> {
        let current = INTERPRETATION.get();
        let mut wrong = Vec::new();
        let mut now = Vec::new();
        for (fixture, bytes) in extracted {
            match bytes {
                Some(bytes) => now.push((fixture.as_str(), sha256_hex(bytes))),
                None => wrong.push(format!("{fixture:?}: nothing is extracted of it")),
            }
        }
        for version in 1..=current {
            if !EXTRACTED.iter().any(|(v, _, _)| *v == version) {
                wrong.push(format!("no row of version {version}: keep the old rows"));
            }
        }
        for (version, fixture, _) in EXTRACTED {
            if *version > current {
                wrong.push(format!(
                    "a row of {fixture:?} of version {version}, past {current}"
                ));
            } else if *version == current && !now.iter().any(|(f, _)| f == fixture) {
                wrong.push(format!(
                    "a row of version {current} of {fixture:?}, no fixture"
                ));
            }
        }
        for (fixture, hex) in &now {
            let row = EXTRACTED
                .iter()
                .find(|(v, f, _)| *v == current && f == fixture);
            match row {
                Some((_, _, expected)) if *expected == hex.as_str() => {}
                Some((_, _, expected)) => wrong.push(format!(
                    "{fixture:?} was {expected}, now: ({current}, {fixture:?}, {hex:?}),"
                )),
                None => wrong.push(format!(
                    "{fixture:?} has no row, now: ({current}, {fixture:?}, {hex:?}),"
                )),
            }
        }
        wrong
    }

    /// The fixtures walk the module page, "What an item promises": a crate and a
    /// module (their top doc only, none for `inner`), a struct (its declaration and
    /// a top doc of two paragraphs), a method with docs and one without (its code
    /// header, then its docblock), and a function; the trait impl after the methods
    /// is in none of them. Then a struct with no docs, which promises that.
    #[tokio::test]
    async fn what_the_rust_item_space_extracts_is_fixed_for_its_interpretation() {
        let documented = shelf_page(
            Some("A shelf of books.</p>\n<p>It has a root."),
            &shelf_methods(PUT, "Puts a book.", 20),
            TRAIT_IMPL,
        );
        let trees = [
            ("docs", documented, &PROMISED[..]),
            ("no docs", shelf_page(None, "", ""), &["demo::Shelf"][..]),
        ];
        let mut extracted = Vec::new();
        for (tree, page, names) in trees {
            let target = promising(&page).await;
            let source = at_target(target.path());
            for name in names {
                let bytes = source.current(&n(name)).await.unwrap();
                extracted.push((format!("{tree} {name}"), bytes));
            }
        }
        let wrong = golden_wrongs(&extracted);
        assert!(
            wrong.is_empty(),
            "what the rust-item space extracts changed: raise INTERPRETATION and add rows for the new version (keep the old rows)\n{}",
            wrong.join("\n")
        );
    }

    #[test]
    fn holds_its_shipped_rows() {
        use whyshelf_test_support::shipped::{self, OwnerName};
        let rows: Vec<shipped::Row> = EXTRACTED
            .iter()
            .map(|&(version, fixture, sha)| {
                shipped::Row::of_hex(version, fixture, sha).expect("a row")
            })
            .collect();
        shipped::hold_shipped(OwnerName::new(RUST_ITEM_SPACE).expect("a name"), &rows);
    }

    #[tokio::test]
    async fn a_path_found_in_the_docs_is_there_and_tells_presence_whatever_its_page_is() {
        let target = demo().await;
        let source = at_target(target.path());
        let present = [
            "demo",
            "demo::inner",
            "demo::Shelf",
            "demo::Shelf::build",
            "demo::Shelf::root",
            "demo::Shelf::MAX",
            "demo::Cause",
            "demo::Cause::Gone",
            "demo::Cause::severity",
            "demo::Source",
            "demo::Source::resolve",
            "demo::Source::spaces",
            "demo::Source::Error",
            "demo::expand",
            "demo::Asks",
            "demo::MAX",
            "demo::COUNT",
            "demo::shelf",
            "demo::Raw",
            "demo::marker",
            "demo::Shelfish",
            "demo::inner::Thing",
            "demo::inner::Thing::new",
            "demo::inner::helper",
            // Re-exported with no page of its own: found through the index, and
            // followed to the page or the module it links.
            "demo::Thing",
            "demo::Thing::new",
            "demo::Back::new",
            "demo::infra",
            "demo::infra::open",
            "demo::ext",
            "demo::Far",
            "demo::bare",
        ];
        let found = source.resolve(&asks(&present)).await.unwrap();
        for name in present {
            assert!(is_there(&found[&n(name)]), "{name}");
        }
        // Asked of presence only, no page is read for what the item promises.
        let why = untold_why(&found[&n("demo::Shelf")], &Comparison::Bytes).unwrap();
        assert!(why.contains("only presence was asked"), "{why}");
        // The pages of this tree are not laid out as rustdoc's (no main content, no
        // declaration): what the items promise cannot be read, so any comparison but
        // presence cannot be told, and says why.
        let found = source.resolve(&asks_text(&present)).await.unwrap();
        for name in present {
            assert!(is_there(&found[&n(name)]), "{name}");
        }
        for name in ["demo::Shelf", "demo::Shelf::build", "demo::inner"] {
            let why = untold_why(&found[&n(name)], &Comparison::Bytes).unwrap();
            assert!(
                why.contains("not laid out as this adapter reads"),
                "{name}: {why}"
            );
            assert!(untold_why(&found[&n(name)], &lines()).is_some(), "{name}");
        }
        // A re-export into docs that are not here has no page to read.
        let why = untold_why(&found[&n("demo::ext")], &Comparison::Bytes).unwrap();
        assert!(why.contains("from docs that are not here"), "{why}");
    }

    #[tokio::test]
    async fn a_path_the_built_docs_do_not_have_is_absent() {
        let target = demo().await;
        let source = at_target(target.path());
        let absent = [
            "demo::nowhere",
            "demo::nowhere::Shelf",
            "demo::Missing",
            "demo::Shelf::missing",
            // A member of a page that is no type's, and under a member.
            "demo::expand::x",
            "demo::Shelf::build::x",
            "demo::Asks::len",
            // Compared as written, on every file system.
            "demo::shelF",
            "demo::Shelf::Build",
            "demo::INNER",
            // A page that is no item's, and an anchor that is no member's.
            "demo::sidebar",
            "demo::Thing::missing",
            "demo::infra::close",
            // Through a private module, whose pages only redirect.
            "demo::hidden",
            "demo::hidden::expand",
        ];
        let found = source.resolve(&asks(&absent)).await.unwrap();
        for name in absent {
            assert_eq!(found[&n(name)], ArtifactReading::absent(), "{name}");
        }
    }

    #[tokio::test]
    async fn a_crate_whose_docs_are_not_built_cannot_be_told() {
        let target = demo().await;
        let source = at_target(target.path());
        let names = [
            "other",
            "other::Item",
            // Through a re-export into docs that are not built, or not here.
            "demo::ext::Item",
            "demo::Far::new",
            "demo::bare::x",
        ];
        let found = source.resolve(&asks(&names)).await.unwrap();
        for name in names {
            assert!(unknown_why(&found[&n(name)]).is_some(), "{name}");
        }
        let why = unknown_why(&found[&n("other::Item")]).unwrap();
        assert!(
            why.contains("the docs of the crate `other` are not built"),
            "{why}"
        );
        // A crate directory without its index is not built either.
        write(target.path(), "doc/half/struct.A.html", &page(&[])).await;
        let found = source.resolve(&asks(&["half::A"])).await.unwrap();
        assert!(unknown_why(&found[&n("half::A")]).is_some());
        // Nor is anything, with no docs at all.
        let empty = tempfile::tempdir().unwrap();
        let found = at_target(empty.path())
            .resolve(&asks(&["demo::Shelf"]))
            .await
            .unwrap();
        assert!(unknown_why(&found[&n("demo::Shelf")]).is_some());
    }

    #[tokio::test]
    async fn a_layout_that_is_not_rustdocs_cannot_be_told() {
        let target = demo().await;
        let source = at_target(target.path());
        let found = source
            .resolve(&asks(&["fake", "fake::A", "fake::Missing"]))
            .await
            .unwrap();
        for name in ["fake", "fake::A", "fake::Missing"] {
            let why = unknown_why(&found[&n(name)]);
            assert!(
                why.as_deref()
                    .is_some_and(|w| w.contains("is not rustdoc's")),
                "{name}: {why:?}"
            );
        }
    }

    #[tokio::test]
    async fn a_page_larger_than_the_most_read_cannot_be_told() {
        let target = demo().await;
        let source = RustItemSpace {
            max_page: 200,
            ..at_target(target.path())
        };
        write(
            target.path(),
            "doc/tiny/index.html",
            &format!("<html><head>{GENERATOR_MARK}</head></html>"),
        )
        .await;
        write(
            target.path(),
            "doc/tiny/struct.Big.html",
            &page(&["method.x"; 20]),
        )
        .await;
        sourced(target.path(), &["demo", "demo_infra", "fake", "tiny"]).await;
        let found = source
            .resolve(&asks_text(&["tiny::Big", "tiny::Big::x", "demo::Shelf"]))
            .await
            .unwrap();
        // The page is listed, so the item is there: only what the page would tell
        // cannot be told (its promise too), and neither can anything of a crate whose
        // index is large.
        assert!(is_there(&found[&n("tiny::Big")]));
        let why = untold_why(&found[&n("tiny::Big")], &Comparison::Bytes).unwrap();
        assert!(why.contains("larger than 200 bytes"), "{why}");
        assert_eq!(source.current(&n("tiny::Big")).await.unwrap(), None);
        for name in ["tiny::Big::x", "demo::Shelf"] {
            let why = unknown_why(&found[&n(name)]).unwrap();
            assert!(why.contains("larger than 200 bytes"), "{name}: {why}");
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_link_through_a_symbolic_link_out_of_the_docs_is_not_followed() {
        let target = demo().await;
        let outside = tempfile::tempdir().unwrap();
        write(outside.path(), "struct.Esc.html", &page(&["method.new"])).await;
        // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
        tokio::fs::symlink(outside.path(), target.path().join("doc/demo/out"))
            .await
            .unwrap();
        write(
            target.path(),
            "doc/demo/index.html",
            &index(&[("Esc", Some("out/struct.Esc.html"))]),
        )
        .await;
        let found = at_target(target.path())
            .resolve(&asks(&["demo::Esc", "demo::Esc::new"]))
            .await
            .unwrap();
        assert!(is_there(&found[&n("demo::Esc")]));
        let why = untold_why(&found[&n("demo::Esc")], &Comparison::Bytes).unwrap();
        assert!(why.contains("from docs that are not here"), "{why}");
        let why = unknown_why(&found[&n("demo::Esc::new")]).unwrap();
        assert!(why.contains("from docs that are not here"), "{why}");
    }

    #[tokio::test]
    async fn a_text_that_is_no_rust_path_is_not_a_name() {
        // No build directory is looked for for a text that is no name, so one that
        // cannot be found changes nothing for it.
        let nowhere = tempfile::tempdir().unwrap();
        let wrongs = [
            ("demo::", "empty"),
            ("::demo", "empty"),
            ("demo:::Shelf", "no identifier"),
            ("demo:Shelf", "no identifier"),
            ("demo::Vec<T>", "no identifier"),
            ("demo::a b", "no identifier"),
            ("demo/Shelf", "no identifier"),
            ("demo::1st", "no identifier"),
            ("demo::_", "no identifier"),
            ("demo::r#type", "raw identifier"),
            ("crate::Shelf", "relative"),
            ("self::Shelf", "relative"),
            ("demo::super::Shelf", "relative"),
            ("demo::Shelf::Self", "relative"),
            ("my-crate::Shelf", "with `_` for `-` (`my_crate`)"),
            ("demo::my-mod", "no identifier"),
        ];
        let names: Vec<&str> = wrongs.iter().map(|(w, _)| *w).collect();
        let target = demo().await;
        for source in [
            at_target(target.path()),
            RustItemSpace::new(nowhere.path().to_path_buf(), None),
        ] {
            let found = source.resolve(&asks(&names)).await.unwrap();
            for (wrong, says) in wrongs {
                let why = found[&n(wrong)].not_a_name_why().map(|w| w.as_str());
                assert!(
                    why.is_some_and(|w| w.starts_with("no Rust path") && w.contains(says)),
                    "{wrong}: {why:?}"
                );
            }
            // A text that is no name has no promise now; so has no build directory,
            // and so has a page that is not laid out as rustdoc's.
            for name in ["demo::Vec<T>", "demo::Shelf"] {
                assert_eq!(source.current(&n(name)).await.unwrap(), None, "{name}");
            }
        }
    }

    #[tokio::test]
    async fn the_build_directory_is_the_variable_then_the_setting_then_beside_cargo_toml() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        let docs = |space: RustItemSpace| async move { space.docs().await };
        // Nothing to tell it by.
        let why = docs(RustItemSpace::new(r.to_path_buf(), None))
            .await
            .unwrap_err();
        assert!(
            why.contains("where the docs are built is not known"),
            "{why}"
        );
        // Beside the Cargo.toml.
        write(r, "Cargo.toml", "[workspace]\n").await;
        assert_eq!(
            docs(RustItemSpace::new(r.to_path_buf(), None)).await,
            Ok(r.join(TARGET_DIR_NAME).join("doc"))
        );
        // The settings, by their name of today; then, with both names there, the
        // legacy one, which cargo uses (with a warning) when it finds both.
        write(r, ".cargo/config.toml", "[build]\ntarget-dir = \"built\"\n").await;
        assert_eq!(
            docs(RustItemSpace::new(r.to_path_buf(), None)).await,
            Ok(r.join("built/doc"))
        );
        write(r, ".cargo/config", "[build]\ntarget-dir = \"old\"\n").await;
        assert_eq!(
            docs(RustItemSpace::new(r.to_path_buf(), None)).await,
            Ok(r.join("old/doc"))
        );
        // A legacy file that names no build directory leaves it to none: cargo
        // reads one of the two, not both.
        write(r, ".cargo/config", "[build]\njobs = 2\n").await;
        assert_eq!(
            docs(RustItemSpace::new(r.to_path_buf(), None)).await,
            Ok(r.join(TARGET_DIR_NAME).join("doc"))
        );
        // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
        tokio::fs::remove_file(r.join(".cargo/config"))
            .await
            .unwrap();
        // The variable wins, relative to the root or not.
        assert_eq!(
            docs(RustItemSpace::new(
                r.to_path_buf(),
                Some(PathBuf::from("env"))
            ))
            .await,
            Ok(r.join("env/doc"))
        );
        assert_eq!(
            docs(RustItemSpace::new(
                r.to_path_buf(),
                Some(PathBuf::from("/abs/dir"))
            ))
            .await,
            Ok(PathBuf::from("/abs/dir/doc"))
        );
        // An empty variable is none.
        assert_eq!(
            docs(RustItemSpace::new(r.to_path_buf(), Some(PathBuf::new()))).await,
            Ok(r.join("built/doc"))
        );
        // Settings that cannot be read tell nothing.
        write(r, ".cargo/config.toml", "[build\n").await;
        let why = docs(RustItemSpace::new(r.to_path_buf(), None))
            .await
            .unwrap_err();
        assert!(why.contains("is not TOML"), "{why}");
        write(r, ".cargo/config.toml", "[build]\ntarget-dir = 3\n").await;
        let why = docs(RustItemSpace::new(r.to_path_buf(), None))
            .await
            .unwrap_err();
        assert!(why.contains("no directory"), "{why}");
        // And every name it is asked of cannot be told.
        let found = RustItemSpace::new(r.to_path_buf(), None)
            .resolve(&asks(&["demo::Shelf"]))
            .await
            .unwrap();
        assert!(unknown_why(&found[&n("demo::Shelf")]).is_some());
    }

    #[tokio::test]
    async fn a_build_directory_written_with_a_leading_dot_is_inside_the_project() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        write(r, "target/doc/demo/index.html", "").await;
        for written in ["./target", "target"] {
            let space = RustItemSpace::new(r.to_path_buf(), Some(PathBuf::from(written)));
            assert_eq!(
                space.docs_at(Side::After).await,
                Ok(DocsAt::Inside("target/doc".parse().unwrap())),
                "{written}"
            );
        }
    }

    /// A page laid out whole, as rustdoc lays out that of an item: a sidebar with a
    /// heading, then the main content.
    fn whole(main: &str) -> String {
        format!(
            "<!DOCTYPE html><html><head>{GENERATOR_MARK}</head><body><nav class=\"sidebar\"><h2 class=\"location\">Sidebar</h2></nav><main><section id=\"main-content\" class=\"content\"><div class=\"main-heading\"><h1>Item</h1><span class=\"sub-heading\"><a class=\"src\" href=\"s.html#1\">Source</a> </span></div>{main}</section></main></body></html>"
        )
    }

    /// The top doc of an item, in one paragraph.
    fn top_doc(text: &str) -> String {
        format!(
            "<details class=\"toggle top-doc\" open><summary class=\"hideme\"><span>Expand description</span></summary><div class=\"docblock\"><p>{text}</p>\n</div></details>"
        )
    }

    /// A method as the page of its type lays it out: in a toggle when it has docs
    /// (`<p>` after `docs`, with the lines `Source` going to `at`).
    fn method(name: &str, signature: &str, docs: Option<&str>, at: u32) -> String {
        let section = format!(
            "<section id=\"method.{name}\" class=\"method\"><a class=\"src rightside\" href=\"s.html#{at}\">Source</a><h4 class=\"code-header\">{signature}</h4></section>"
        );
        match docs {
            Some(docs) => format!(
                "<details class=\"toggle method-toggle\" open><summary>{section}</summary><div class=\"docblock\"><p>{docs}</p>\n</div></details>"
            ),
            None => section,
        }
    }

    const SHELF_DECL: &str = "<pre class=\"rust item-decl\"><code>pub struct Shelf { <span class=\"comment\">/* private fields */</span> }</code></pre>";

    /// The page of the struct `Shelf`: its docs (none: no top doc), the methods
    /// of its impl, and what comes after them.
    fn shelf_page(docs: Option<&str>, methods: &str, tail: &str) -> String {
        let docs = docs.map(top_doc).unwrap_or_default();
        whole(&format!(
            "{SHELF_DECL}{docs}<h2 id=\"implementations\" class=\"section-header\">Implementations<a href=\"#implementations\" class=\"anchor\">§</a></h2><div id=\"implementations-list\"><details class=\"toggle implementors-toggle\" open><summary><section id=\"impl-Shelf\" class=\"impl\"><h3 class=\"code-header\">impl Shelf</h3></section></summary><div class=\"impl-items\">{methods}</div></details></div>{tail}"
        ))
    }

    /// The methods of `Shelf`: `put` has docs, `bare` has none and is the last.
    fn shelf_methods(put_signature: &str, put_docs: &str, at: u32) -> String {
        format!(
            "{}{}",
            method("put", put_signature, Some(put_docs), at),
            method(
                "bare",
                "pub fn <a href=\"#method.bare\">bare</a>(&amp;self)",
                None,
                at + 9
            )
        )
    }

    const PUT: &str = "pub fn <a href=\"#method.put\" class=\"fn\">put</a>(&amp;mut self)";

    /// A trait impl after the methods, as rustdoc writes it.
    const TRAIT_IMPL: &str = "<h2 id=\"trait-implementations\" class=\"section-header\">Trait Implementations</h2><div id=\"trait-implementations-list\"><details class=\"toggle implementors-toggle\" open><summary><section id=\"impl-Clone-for-Shelf\" class=\"impl\"><h3 class=\"code-header\">impl Clone for Shelf</h3></section></summary><div class='docblock'>Not a member's.</div></details></div>";

    /// The docs of the crate `demo`, with the module `inner` (no docs), the function
    /// `free` (no docs) and the struct `Shelf` as this page has it.
    async fn promising(shelf: &str) -> tempfile::TempDir {
        let target = tempfile::tempdir().unwrap();
        let d = target.path();
        let index = whole(&format!(
            "{}<h2 id=\"modules\" class=\"section-header\">Modules</h2>",
            top_doc("The demo crate.")
        ));
        write(d, "doc/demo/index.html", &index).await;
        write(d, "doc/demo/struct.Shelf.html", shelf).await;
        write(
            d,
            "doc/demo/fn.free.html",
            &whole("<pre class=\"rust item-decl\"><code>pub fn free()</code></pre>"),
        )
        .await;
        write(
            d,
            "doc/demo/inner/index.html",
            &whole("<h2 id=\"structs\" class=\"section-header\">Structs</h2>"),
        )
        .await;
        sourced(d, &["demo"]).await;
        target
    }

    const PROMISED: [&str; 6] = [
        "demo",
        "demo::Shelf",
        "demo::Shelf::put",
        "demo::Shelf::bare",
        "demo::free",
        "demo::inner",
    ];

    /// The readings of the names in `PROMISED`, each asked under all three
    /// comparisons.
    async fn promised(target: &Path) -> SpaceReadings {
        let comparisons = BTreeSet::from([Comparison::Presence, Comparison::Bytes, lines()]);
        let asks: SpaceAsks = PROMISED
            .iter()
            .map(|name| (n(name), comparisons.clone()))
            .collect();
        at_target(target).resolve(&asks).await.unwrap()
    }

    #[tokio::test]
    async fn an_item_is_there_with_the_hash_of_what_it_promises() {
        let shelf = shelf_page(
            Some("A shelf of books."),
            &shelf_methods(PUT, "Puts a book.", 20),
            "",
        );
        let target = promising(&shelf).await;
        let found = promised(target.path()).await;
        let texts = [
            ("demo", "doc The demo crate.\n"),
            (
                "demo::Shelf",
                "decl pub struct Shelf { /* private fields */ }\ndoc A shelf of books.\n",
            ),
            (
                "demo::Shelf::put",
                "decl pub fn put(&mut self)\ndoc Puts a book.\n",
            ),
            ("demo::Shelf::bare", "decl pub fn bare(&self)\n"),
            ("demo::free", "decl pub fn free()\n"),
            // A module with no docs promises that.
            ("demo::inner", ""),
        ];
        let source = at_target(target.path());
        for (name, text) in texts {
            let reading = &found[&n(name)];
            assert!(is_there(reading), "{name}");
            for comparison in [Comparison::Bytes, lines()] {
                assert_eq!(
                    reading.state(&comparison),
                    hash_of(text.as_bytes(), &comparison),
                    "{name}"
                );
            }
            // What `current` returns, for a link of any comparison.
            assert_eq!(
                source.current(&n(name)).await.unwrap(),
                Some(text.as_bytes().to_vec()),
                "{name}"
            );
        }
    }

    #[tokio::test]
    async fn an_edit_of_a_body_changes_no_hash_and_one_of_docs_or_a_declaration_does() {
        let hashes = |found: &SpaceReadings, comparison: &Comparison| -> Vec<ArtifactState> {
            PROMISED
                .iter()
                .map(|name| found[&n(name)].state(comparison))
                .collect()
        };
        let base_page = shelf_page(
            Some("A shelf of books."),
            &shelf_methods(PUT, "Puts a book.", 20),
            "",
        );
        let target = promising(&base_page).await;
        let base = promised(target.path()).await;
        let page_at = "doc/demo/struct.Shelf.html";

        // A body that grew: every line `Source` goes to moves, nothing else does.
        let grown = shelf_page(
            Some("A shelf of books."),
            &shelf_methods(PUT, "Puts a book.", 40),
            "",
        );
        write(target.path(), page_at, &grown).await;
        let after = promised(target.path()).await;
        for comparison in [Comparison::Bytes, lines()] {
            assert_eq!(hashes(&base, &comparison), hashes(&after, &comparison));
        }

        // An impl added after the last method leaves the text of every method, and
        // of the type, as it was.
        let with_impl = shelf_page(
            Some("A shelf of books."),
            &shelf_methods(PUT, "Puts a book.", 20),
            TRAIT_IMPL,
        );
        write(target.path(), page_at, &with_impl).await;
        let after = promised(target.path()).await;
        for comparison in [Comparison::Bytes, lines()] {
            assert_eq!(hashes(&base, &comparison), hashes(&after, &comparison));
        }

        // Each of these changes the promise of what it names, for both comparisons,
        // and of nothing else.
        let changed = [
            (
                "the docs of the type",
                shelf_page(
                    Some("A shelf of old books."),
                    &shelf_methods(PUT, "Puts a book.", 20),
                    "",
                ),
                "demo::Shelf",
            ),
            (
                "no docs of the type",
                shelf_page(None, &shelf_methods(PUT, "Puts a book.", 20), ""),
                "demo::Shelf",
            ),
            (
                "the docs of a method",
                shelf_page(
                    Some("A shelf of books."),
                    &shelf_methods(PUT, "Puts a book away.", 20),
                    "",
                ),
                "demo::Shelf::put",
            ),
            (
                "the signature of a method",
                shelf_page(
                    Some("A shelf of books."),
                    &shelf_methods(
                        "pub fn <a href=\"#method.put\" class=\"fn\">put</a>(&amp;mut self, n: u8)",
                        "Puts a book.",
                        20,
                    ),
                    "",
                ),
                "demo::Shelf::put",
            ),
            (
                "docs given to a method that had none",
                shelf_page(
                    Some("A shelf of books."),
                    &format!(
                        "{}{}",
                        method("put", PUT, Some("Puts a book."), 20),
                        method(
                            "bare",
                            "pub fn <a href=\"#method.bare\">bare</a>(&amp;self)",
                            Some("Now said."),
                            29
                        )
                    ),
                    "",
                ),
                "demo::Shelf::bare",
            ),
            (
                "the declaration of the type",
                shelf_page(
                    Some("A shelf of books."),
                    &shelf_methods(PUT, "Puts a book.", 20),
                    "",
                )
                .replace("pub struct Shelf", "pub struct Shelf2"),
                "demo::Shelf",
            ),
        ];
        for (what, html, name) in changed {
            write(target.path(), page_at, &html).await;
            let after = promised(target.path()).await;
            for comparison in [Comparison::Bytes, lines()] {
                for other in PROMISED {
                    let (was, is) = (
                        base[&n(other)].state(&comparison),
                        after[&n(other)].state(&comparison),
                    );
                    assert_eq!(was != is, other == name, "{what}: {other}");
                }
            }
        }
    }

    #[tokio::test]
    async fn a_blank_line_added_to_the_docs_is_a_change_for_bytes_and_none_for_lines() {
        let one = shelf_page(
            Some("A shelf of books.</p>\n<p>It has a root."),
            &shelf_methods(PUT, "Puts a book.", 20),
            "",
        );
        let two = one.replace("</p>\n<p>It", "</p>\n\n<p>It");
        assert_ne!(one, two);
        let target = promising(&one).await;
        let before = promised(target.path()).await;
        write(target.path(), "doc/demo/struct.Shelf.html", &two).await;
        let after = promised(target.path()).await;
        let shelf = n("demo::Shelf");
        assert_eq!(
            before[&shelf].state(&lines()),
            after[&shelf].state(&lines())
        );
        assert_ne!(
            before[&shelf].state(&Comparison::Bytes),
            after[&shelf].state(&Comparison::Bytes)
        );
    }

    #[tokio::test]
    async fn a_kind_with_a_declaration_and_a_page_without_one_is_there_and_cannot_be_told() {
        // No `item-decl` in the page of a struct and of a method.
        let shelf = whole(&format!(
            "{}{}",
            top_doc("A shelf of books."),
            "<section id=\"method.put\" class=\"method\"></section>"
        ));
        let target = promising(&shelf).await;
        let found = promised(target.path()).await;
        for name in ["demo::Shelf", "demo::Shelf::put"] {
            let reading = &found[&n(name)];
            assert!(is_there(reading), "{name}");
            for comparison in [Comparison::Bytes, lines()] {
                let why = untold_why(reading, &comparison).unwrap();
                assert!(why.contains("has no declaration"), "{name}: {why}");
            }
        }
        // The kinds with none read the same way as before.
        for name in ["demo", "demo::inner"] {
            assert!(matches!(
                found[&n(name)].state(&lines()),
                ArtifactState::Present(_)
            ));
        }
        let source = at_target(target.path());
        assert_eq!(source.current(&n("demo::Shelf")).await.unwrap(), None);
        assert_eq!(source.current(&n("demo::Shelf::put")).await.unwrap(), None);
        // A module with no docs has the empty text.
        assert_eq!(
            source.current(&n("demo::inner")).await.unwrap(),
            Some(Vec::new())
        );
    }

    #[tokio::test]
    async fn what_is_absent_or_cannot_be_told_has_no_text_now() {
        let target = promising(&shelf_page(None, "", "")).await;
        let source = at_target(target.path());
        for name in ["demo::Missing", "demo::Shelf::missing", "other::Item"] {
            assert_eq!(source.current(&n(name)).await.unwrap(), None, "{name}");
        }
        assert_eq!(
            source.current(&n("demo::Shelf")).await.unwrap(),
            Some(b"decl pub struct Shelf { /* private fields */ }\n".to_vec())
        );
    }

    /// The bound of a page of the conformance test.
    const MAX_TEST_PAGE: u64 = 8192;

    /// The page of a function `name` of the crate `demo`, whose line `Source` links to
    /// `src/<name>.rs` of the crate.
    fn sourced_fn(name: &str) -> String {
        sourced_fn_at(name, name)
    }

    /// The page of a function `name` of the crate `demo`, whose line `Source` links to
    /// the page of the source `src/demo/<source>.rs.html`.
    fn sourced_fn_at(name: &str, source: &str) -> String {
        format!(
            "<!DOCTYPE html><html><head>{GENERATOR_MARK}</head><body><main><section id=\"main-content\" class=\"content\"><div class=\"main-heading\"><h1>Function</h1><span class=\"sub-heading\"><a class=\"src\" href=\"../src/demo/{source}.rs.html#1-2\">Source</a></span></div><pre class=\"rust item-decl\"><code>pub fn {name}()</code></pre></section></main></body></html>"
        )
    }

    /// A project at `root`, the package `demo`, with the docs of its crate beside its
    /// `Cargo.toml`: a re-export of `inner::Thing`, two methods `put` on `Shelf`
    /// (`method.put` and `method.put-1`), and a function `located` whose page links to
    /// its source, `src/located.rs`.
    async fn conformance_docs(root: &Path) {
        write(root, "Cargo.toml", "[package]\nname = \"demo\"\n").await;
        write(root, "src/lib.rs", "mod located;\n").await;
        let d = root.join(TARGET_DIR_NAME);
        let index = whole(&format!(
            "{}<h2 id=\"reexports\" class=\"section-header\">Re-exports</h2><dl><dt id=\"reexport.Thing\"><code>pub use inner::<a class=\"struct\" href=\"inner/struct.Thing.html\" title=\"x\">Thing</a>;</code></dt></dl>",
            top_doc("The demo crate.")
        ));
        write(&d, "doc/demo/index.html", &index).await;
        let methods = format!(
            "{}{}",
            shelf_methods(PUT, "Puts a book.", 20),
            method(
                "put-1",
                "pub fn <a href=\"#method.put-1\">put</a>(&amp;self, n: u8)",
                Some("Puts many."),
                40
            )
        );
        write(
            &d,
            "doc/demo/struct.Shelf.html",
            &shelf_page(Some("A shelf of books."), &methods, ""),
        )
        .await;
        write(
            &d,
            "doc/demo/fn.free.html",
            &whole("<pre class=\"rust item-decl\"><code>pub fn free()</code></pre>"),
        )
        .await;
        write(&d, "doc/demo/fn.located.html", &sourced_fn("located")).await;
        write(root, "src/located.rs", "pub fn located() {}\n").await;
        // The pages of the source: the docs are of these sources.
        for (file, text) in [
            ("lib.rs", "mod located;\n"),
            ("located.rs", "pub fn located() {}\n"),
        ] {
            write(
                &d,
                &format!("doc/src/demo/{file}.html"),
                &fixture::source_page(text),
            )
            .await;
        }
        // A source a build wrote, outside the directory of the crate's root file:
        // rustdoc names it by the parts of its whole path, under the build directory,
        // which no file of the project is at. Its page is not held against a file (its
        // text would be no file's).
        let built = format!(
            "{}/debug/build/demo-0123456789abcdef/out/built",
            d.display().to_string().trim_start_matches('/')
        );
        write(
            &d,
            "doc/demo/fn.built.html",
            &sourced_fn_at("built", &built),
        )
        .await;
        write(
            &d,
            &format!("doc/src/demo/{built}.rs.html"),
            &fixture::source_page("pub fn built() {}\n"),
        )
        .await;
        write(
            &d,
            "doc/demo/inner/index.html",
            &whole("<h2 id=\"structs\" class=\"section-header\">Structs</h2>"),
        )
        .await;
        write(
            &d,
            "doc/demo/inner/struct.Thing.html",
            &whole(&format!(
                "<pre class=\"rust item-decl\"><code>pub struct Thing;</code></pre>{}",
                top_doc("A thing.")
            )),
        )
        .await;
    }

    /// The hook of the conformance test: the docs above, a page past the bound, one
    /// that cannot be read, one linked from outside the root and the build directory,
    /// and a root whose cargo settings are past their bound.
    struct Items;

    impl conformance::Hook for Items {
        fn space(&self) -> &'static str {
            RUST_ITEM_SPACE
        }

        fn source(&self) -> &'static str {
            include_str!("rust_item.rs")
        }

        fn bounds(&self) -> Vec<&'static str> {
            vec!["a page", "the cargo settings"]
        }

        /// DEC-54: an item whose page cannot be read is there for presence.
        fn unread(&self) -> conformance::Unread {
            conformance::Unread::ThereForPresence
        }

        fn walks_nesting(&self) -> bool {
            false
        }

        fn lists(&self) -> bool {
            false
        }

        fn places(&self) -> bool {
            true
        }

        fn adapter_at(&self, dir: &Path) -> super::super::Adapter {
            super::super::Adapter::RustItem(RustItemSpace {
                max_page: MAX_TEST_PAGE,
                ..RustItemSpace::new(dir.to_path_buf(), None)
            })
        }

        /// The docs are derived from the sources: here, docs whose page of the source is
        /// of the crate before an edit of it.
        async fn basis(&self, dir: &Path) -> conformance::Basis {
            write(dir, "Cargo.toml", "[package]\nname = \"demo\"\n").await;
            write(
                dir,
                "src/lib.rs",
                "//! The demo crate.\npub struct Shelf;\n",
            )
            .await;
            let d = dir.join(TARGET_DIR_NAME);
            write(
                &d,
                "doc/demo/index.html",
                &whole(&top_doc("The demo crate.")),
            )
            .await;
            write(
                &d,
                "doc/demo/struct.Shelf.html",
                &whole("<pre class=\"rust item-decl\"><code>pub struct Shelf;</code></pre>"),
            )
            .await;
            write(
                &d,
                "doc/src/demo/lib.rs.html",
                &fixture::source_page("//! The demo crate.\n"),
            )
            .await;
            conformance::Basis::Derived(Box::new(conformance::Shifted {
                adapter: self.adapter_at(dir),
                names: vec![n("demo"), n("demo::Shelf"), n("demo::Missing")],
            }))
        }

        async fn tree(&self, dir: &Path) -> conformance::Tree {
            let root = dir.join("root");
            conformance_docs(&root).await;
            let d = root.join(TARGET_DIR_NAME);
            let over = usize::try_from(MAX_TEST_PAGE).unwrap() + 1;
            write(&d, "doc/demo/struct.Big.html", &whole(&"x".repeat(over))).await;
            let locked = "<pre class=\"rust item-decl\"><code>pub struct Locked;</code></pre>";
            write(&d, "doc/demo/struct.Locked.html", &whole(locked)).await;
            // The docs are there: only the settings, past their bound, keep them from
            // being found.
            let settings = dir.join("settings");
            conformance_docs(&settings).await;
            let past = usize::try_from(MAX_SETTINGS_BYTES).unwrap() + 1;
            write(&settings, ".cargo/config.toml", &"#".repeat(past)).await;

            let mut tree = conformance::Tree::of(self.adapter_at(&root));
            tree.present = vec![
                n("demo"),
                n("demo::Shelf"),
                n("demo::Shelf::bare"),
                n("demo::free"),
                n("demo::inner"),
                n("demo::located"),
                n("demo::built"),
            ];
            tree.absent = vec![n("demo::Missing"), n("demo::Shelf::missing")];
            // An item lives in part in the file its page links to as its source; one
            // not in the docs has no place, nor one whose source is no file of the
            // project (said with no path).
            let located: RelPath = "src/located.rs".parse().unwrap();
            tree.placed = vec![
                (
                    n("demo::located"),
                    Placement::Partly(NonEmptySet::new(located, [])),
                ),
                (
                    n("demo::built"),
                    Placement::Unplaced(NonBlank::new(crates::NOT_A_FILE).unwrap()),
                ),
                (
                    n("demo::Missing"),
                    Placement::Unplaced(
                        NonBlank::new(
                            "no item of the built docs has the name, so its source is not known",
                        )
                        .unwrap(),
                    ),
                ),
            ];
            tree.not_names = vec![n("demo::r#type"), n("demo::"), n("crate::demo")];
            tree.over_bytes = vec![
                conformance::OverBytes::Name {
                    bound: "a page",
                    name: n("demo::Big"),
                },
                conformance::OverBytes::Root {
                    bound: "the cargo settings",
                    adapter: self.adapter_at(&settings),
                    names: vec![n("demo"), n("demo::Shelf")],
                },
            ];
            tree.two_things = Some(n("demo::Shelf::put"));
            tree.spellings = Some((n("demo::Thing"), n("demo::inner::Thing")));
            tree.prefix = Some((
                PrefixMove::new(
                    NamePrefix::new("demo::inner").unwrap(),
                    NamePrefix::new("demo::outer").unwrap(),
                )
                .unwrap(),
                n("demo::inner::Thing"),
                n("demo::outer::Thing"),
            ));
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let decl = "<pre class=\"rust item-decl\"><code>pub struct Esc;</code></pre>";
                write(dir, "outside/struct.Esc.html", &whole(decl)).await;
                // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
                tokio::fs::symlink(
                    dir.join("outside/struct.Esc.html"),
                    d.join("doc/demo/struct.Esc.html"),
                )
                .await
                .unwrap();
                tree.outside = Some(n("demo::Esc"));
                // An item whose source is read through a link inside the root lives in
                // the link and its target; one whose source leads out of it, nowhere.
                write(&root, "src/real.rs", "pub fn linked() {}\n").await;
                // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
                tokio::fs::symlink("real.rs", root.join("src/linked.rs"))
                    .await
                    .unwrap();
                write(&d, "doc/demo/fn.linked.html", &sourced_fn("linked")).await;
                write(dir, "outside/far.rs", "pub fn far() {}\n").await;
                // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
                tokio::fs::symlink(dir.join("outside/far.rs"), root.join("src/far.rs"))
                    .await
                    .unwrap();
                write(&d, "doc/demo/fn.far.html", &sourced_fn("far")).await;
                tree.present.extend([n("demo::linked"), n("demo::far")]);
                let both = NonEmptySet::new(
                    "src/linked.rs".parse::<RelPath>().unwrap(),
                    ["src/real.rs".parse::<RelPath>().unwrap()],
                );
                tree.placed
                    .push((n("demo::linked"), Placement::Partly(both)));
                tree.placed.push((
                    n("demo::far"),
                    Placement::Unplaced(NonBlank::new(file::OUTSIDE).unwrap()),
                ));
                tree.linked = Some(n("demo::linked"));
                let page = d.join("doc/demo/struct.Locked.html");
                // arch-lint: allow(readers-read-through-the-state) reason="a test sets up its tree on the file system"
                tokio::fs::set_permissions(&page, std::fs::Permissions::from_mode(0o000))
                    .await
                    .unwrap();
                // Run as a user every file opens to (root), it is no name to test.
                // arch-lint: allow(readers-read-through-the-state) reason="a test asks whether its tree locks a file"
                if tokio::fs::File::open(&page).await.is_err() {
                    tree.unreadable = Some(n("demo::Locked"));
                }
            }
            tree
        }
    }

    #[tokio::test]
    async fn the_adapter_keeps_the_contract_of_an_adapter() {
        conformance::check(&Items).await;
    }

    /// The `rustdoc` paths the decisions of this repository list, each with the key
    /// of its decision.
    async fn decisions_rustdoc(root: &Path) -> Vec<(String, String)> {
        let mut paths = Vec::new();
        // arch-lint: allow(readers-read-through-the-state) reason="a test reads this repository's decisions, not a tree a reader reads"
        let mut entries = tokio::fs::read_dir(root.join("books/decision"))
            .await
            .unwrap();
        while let Some(entry) = entries.next_entry().await.unwrap() {
            let file = entry.file_name().into_string().unwrap();
            let Some(key) = file.strip_suffix(".md") else {
                continue;
            };
            // arch-lint: allow(readers-read-through-the-state) reason="a test reads this repository's decisions, not a tree a reader reads"
            let text = tokio::fs::read_to_string(entry.path()).await.unwrap();
            for line in text.lines() {
                if let Some(list) = line.strip_prefix("rustdoc: ") {
                    let items: Vec<String> = serde_json::from_str(list).unwrap();
                    paths.extend(items.into_iter().map(|p| (key.to_owned(), p)));
                }
            }
        }
        paths.sort();
        paths
    }

    /// Every `rustdoc` path of this repository's decisions resolves in the docs
    /// built here (`just rust-doc` builds them). Skipped, with a note, only when
    /// they are not built.
    #[tokio::test]
    async fn the_rustdoc_paths_of_this_repository_resolve_in_its_built_docs() {
        // arch-lint: allow(readers-read-through-the-state) reason="a test finds this repository's root, not a tree a reader reads"
        let root = tokio::fs::canonicalize(whyshelf_test_support::workspace())
            .await
            .unwrap();
        let source = RustItemSpace::new(
            root.clone(),
            std::env::var_os("CARGO_TARGET_DIR").map(PathBuf::from),
        );
        let docs = source.docs().await.unwrap();
        if list(&docs.join("whyshelf_core")).await.is_none() {
            eprintln!(
                "skipped: the docs of this repository are not built (`just rust-doc` builds them)"
            );
            return;
        }
        let paths = decisions_rustdoc(&root).await;
        assert!(!paths.is_empty());
        let names: SpaceAsks = paths
            .iter()
            .map(|(_, p)| (n(p), BTreeSet::from([Comparison::Presence])))
            .collect();
        let found = source.resolve(&names).await.unwrap();
        let wrong: Vec<String> = paths
            .iter()
            .filter_map(|(key, path)| {
                let reading = &found[&n(path)];
                if let Some(why) = reading.not_a_name_why() {
                    return Some(format!("{key}: {path}: not a name: {why}"));
                }
                match reading.state(&Comparison::Presence) {
                    ArtifactState::Present(_) => None,
                    ArtifactState::Absent => Some(format!("{key}: {path}: absent")),
                    ArtifactState::Unknown(why) => {
                        Some(format!("{key}: {path}: cannot tell: {why}"))
                    }
                }
            })
            .collect();
        assert!(
            wrong.is_empty(),
            "rustdoc paths that do not resolve:\n{}",
            wrong.join("\n")
        );
    }
}
