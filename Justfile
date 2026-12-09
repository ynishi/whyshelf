
# `check` is the definition of green. CI runs it and nothing else, so a gate
# added here is picked up there without a second edit.

set shell := ["bash", "-euo", "pipefail", "-c"]

default:
    @just --list

# Everything a change owes before it is handed over. The docs are built before
# the tests, which resolve the books' Rust paths in them.
check: rust-fmt-check rust-clippy rust-doc rust-test deny books

# The repository's own books pass the gate on the work tree: they are sound,
# every document is in the one form (DEC-52), and every approval in them still
# holds (DEC-26). The answer is printed only when it fails the recipe, in words
# (its `text`), or as it is when it has none.
books:
    @out="$(cargo run -q -p whyshelf-cli -- --root . gate)" || { printf '%s\n' "$out" | jq -er '.text // empty' 2>/dev/null || printf '%s\n' "$out"; exit 1; }

# The checks of the code that `check` makes, for the stage where the books are
# not approved yet and `check` often cannot pass (its gate on the books fails
# while an approval the change made stale is not approved again): format,
# clippy, the docs and the tests, without `deny` and without `books`. It runs
# every step even when an earlier one fails, and every test binary, so one run
# shows every failure; it fails when any step did. `check` stays what CI runs.
rust-check:
    #!/usr/bin/env bash
    set -uo pipefail
    failed=""
    step() {
        echo "rust-check: $1"
        just "$@" || failed="$failed $1"
    }
    step rust-fmt-check
    step rust-clippy
    step rust-doc
    step rust-test --no-fail-fast
    if [ -n "$failed" ]; then
        echo "rust-check: failed:$failed" >&2
        exit 1
    fi
    echo "rust-check: ok"

rust-fmt-check:
    cargo fmt --all -- --check

rust-clippy:
    cargo clippy --workspace --all-targets -- -D warnings

# Arguments go to `cargo test` (`rust-check` passes `--no-fail-fast`); `check`
# gives none.
rust-test *args:
    cargo test --workspace {{args}}

# The documentation is the rustdoc, and it builds without a warning (a broken
# link counts). The `whyshelf` binary and the umbrella library are both named
# `whyshelf`, so cargo would write both into one directory; the command line's page
# is built apart, into a target directory of its own. The docs are removed
# first, so the space `rust-item` (`just books`) reads the docs of this tree
# only, never pages left by an earlier build of an item or a crate since gone.
rust-doc:
    rm -rf "${CARGO_TARGET_DIR:-target}/doc"
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --exclude whyshelf-cli --no-deps
    RUSTDOCFLAGS="-D warnings" cargo doc -p whyshelf-cli --no-deps --target-dir target/doc-cli

deny:
    cargo deny check

# Its build directory is its own (`target` inside it), seeded from this
# checkout's when cargo-shared-target is installed, so that its first build
# reuses what was built here and shares the storage where the filesystem allows.
# One worktree per issue, cut from a freshly fetched origin/main.
[positional-arguments]
worktree-new type slug:
    #!/usr/bin/env bash
    set -euo pipefail
    type="$1" slug="$2"
    case "$slug" in ''|*/*|.*) echo "worktree-new: '$slug' cannot name a worktree (no '/', no leading '.')" >&2; exit 1;; esac
    git fetch origin
    git worktree add ".worktrees/$slug" -b "$type/$slug" origin/main
    (cd ".worktrees/$slug" && just branch-check)
    if [ -n "${CARGO_TARGET_DIR:-}" ]; then
        echo "worktree-new: CARGO_TARGET_DIR is set, so the worktree builds there; nothing seeded"
    elif [ ! -d target ]; then
        echo "worktree-new: no target directory here to seed from; the first build in the worktree starts from nothing"
    elif cargo shared-target --version >/dev/null 2>&1; then
        cargo shared-target --src target --dest ".worktrees/$slug/target"
    else
        echo "worktree-new: cargo-shared-target is not installed, so nothing is seeded; the first build in the worktree starts from nothing"
    fi

# Refuses a branch origin/main does not hold, a worktree with changes not
# committed, and a run from inside the worktree.
# Removes a merged branch's worktree, its build directory with it, and the branch.
[positional-arguments]
worktree-remove slug from=invocation_directory():
    #!/usr/bin/env bash
    set -euo pipefail
    slug="$1"
    case "$slug" in ''|*/*|.*) echo "worktree-remove: '$slug' is not the name of a worktree" >&2; exit 1;; esac
    dir=".worktrees/$slug"
    [ -d "$dir" ] || { echo "worktree-remove: no $dir in $(pwd); run it from the main checkout" >&2; exit 1; }
    case "$2/" in "$(cd "$dir" && pwd -P)"/*)
        echo "worktree-remove: run it from the main checkout, not from inside $dir" >&2; exit 1;;
    esac
    [ -z "$(git -C "$dir" status --porcelain)" ] || { echo "worktree-remove: $dir has changes not committed" >&2; exit 1; }
    branch="$(git -C "$dir" symbolic-ref --short -q HEAD)" || { echo "worktree-remove: $dir is on no branch" >&2; exit 1; }
    git fetch origin
    git merge-base --is-ancestor "$(git -C "$dir" rev-parse HEAD)" origin/main || { echo "worktree-remove: origin/main does not hold $branch" >&2; exit 1; }
    git worktree remove "$dir"
    # An editor's build can make the directory again while it is removed.
    if [ -e "$dir" ]; then rm -rf "$dir"; fi
    git branch -d "$branch"

# Storage a seeded directory clones from another is counted in each, a file it
# shares by a hard link once, so the sum is an upper bound.
# The disk each build directory takes: this checkout's and every worktree's.
worktree-disk:
    #!/usr/bin/env bash
    set -euo pipefail
    shopt -s nullglob
    dirs=()
    [ ! -d target ] || dirs+=(target)
    [ -z "${CARGO_TARGET_DIR:-}" ] || [ ! -d "$CARGO_TARGET_DIR" ] || dirs+=("$CARGO_TARGET_DIR")
    dirs+=(.worktrees/*/target)
    if [ "${#dirs[@]}" -eq 0 ]; then echo "worktree-disk: no build directory"; else du -sh "${dirs[@]}"; fi

# Refuses main, and a branch that does not contain origin/main.
branch-check:
    #!/usr/bin/env bash
    set -euo pipefail
    branch="$(git rev-parse --abbrev-ref HEAD)"
    if [ "$branch" = "main" ]; then
        echo "branch-check: on main; cut a branch with 'just worktree-new'" >&2
        exit 1
    fi
    if git rev-parse --verify --quiet origin/main >/dev/null; then
        git merge-base --is-ancestor origin/main HEAD || {
            echo "branch-check: $branch does not contain origin/main; rebase or recut" >&2
            exit 1
        }
    fi
    echo "branch-check: $branch ok"

# Commit messages on this branch carry no AI attribution (CONTRIBUTING.md).
commit-msg-check:
    #!/usr/bin/env bash
    set -euo pipefail
    range="origin/main..HEAD"
    git rev-parse --verify --quiet origin/main >/dev/null || range="HEAD"
    if git log --format=%B "$range" | grep -inE '^(co-authored-by|signed-off-by):|generated with'; then
        echo "commit-msg-check: attribution lines found in $range" >&2
        exit 1
    fi
    echo "commit-msg-check: $range ok"

# The site (site/, Hugo and Hextra). The tool versions are in site/.hugo-version
# and site/.vale-version; a recipe stops when the tool on the path differs.
# Its gate, `site-check`, is run by the job `site` of the workflow `check`.
[private]
site-tools-check tool:
    #!/usr/bin/env bash
    set -euo pipefail
    case "{{tool}}" in
        hugo)
            want="$(tr -d '[:space:]' < site/.hugo-version)"
            have="$(hugo version)"
            # A release binary prints "hugo v<version>-<commit>+extended ...";
            # a build from source, as Homebrew's, has no commit.
            case "$have" in "hugo v$want"[-+\ ]*) ;; *) echo "site: site/.hugo-version says $want, but 'hugo version' says: $have" >&2; exit 1;; esac ;;
        vale)
            want="$(tr -d '[:space:]' < site/.vale-version)"
            have="$(vale --version)"
            case "$have" in *" $want") ;; *) echo "site: site/.vale-version says $want, but 'vale --version' says: $have" >&2; exit 1;; esac ;;
        *)
            echo "site: no version check for the tool '{{tool}}'" >&2; exit 1 ;;
    esac

# Serve the site on this machine, with drafts and live reload.
site-serve: (site-tools-check "hugo")
    cd site && HUGO_ENVIRONMENT=development hugo server --buildDrafts

# Build the site into site/public. The one way to make the site's output: the
# gate and the deploy both run it, and differ only in base_url. Hextra lets
# search engines index the pages only in the production environment, so it is
# set here rather than left to the caller's environment.
site-build $base_url="": (site-tools-check "hugo")
    #!/usr/bin/env bash
    set -euo pipefail
    cd site
    export HUGO_ENVIRONMENT=production
    if [ -n "$base_url" ]; then
        hugo --gc --minify --baseURL "$base_url"
    else
        hugo --gc --minify
    fi

# Vale on the site's pages and on the writing rules,
# and the words of the ways past the gate, which the site shows from the list's data.
site-lint: (site-tools-check "vale")
    cd site && vale sync && vale content WRITING.md ../crates/whyshelf-cli/tests/gate/scenarios.md

# The site's gate: it builds, and its words pass Vale.
site-check: site-build site-lint

# Which gates a change needs, from the files it changed since the revision
# `base`: prints the changed files, then `code=` (run `check`) and `site=`
# (run `site-check`), each `true` or `false`. The one place these lists live:
# the job `changes` of the workflow `check` and `pre-push` both ask this recipe.
# `check` runs unless every changed file is in `skip`; `site-check` runs unless
# no changed file is in `site_files`. An empty base, a base that cannot be
# read or an empty change runs both. The site reads the list's data and Vale its
# words under crates/whyshelf-cli/tests/gate/. The page of the file formats
# shows the files of schemas/, so a change of them runs the site too.
changes $base="":
    #!/usr/bin/env bash
    set -euo pipefail
    skip='^(\.claude/|docs/|site/|AGENTS\.md$|CHANGELOG\.md$|CONTRIBUTING\.md$|LICENSE-APACHE$|LICENSE-MIT$|PUBLIC_DEVELOPMENT\.md$|README\.md$|SECURITY\.md$)'
    site_files='^(site/|schemas/|crates/whyshelf-cli/tests/gate/|Justfile$|\.github/workflows/|\.github/actions/)'
    code=true
    site=true
    changed=''
    # Both sides of a rename are named; no pipe, so an early exit of grep
    # cannot be read as "every file is in the list".
    if [ -n "$base" ] && changed="$(git diff --no-renames --name-only "$base" HEAD)" && [ -n "$changed" ]; then
        grep -qvE "$skip" <<<"$changed" || code=false
        grep -qE "$site_files" <<<"$changed" || site=false
    fi
    printf 'changed:\n%s\n' "$changed"
    echo "code=$code"
    echo "site=$site"

# The gate before a hand-over: run it after the last commit, over the tree
# that is actually handed over. It runs the gates the branch's change needs
# since it left origin/main, as CI does (`changes`): `check` for a change
# outside the `skip` list, `site-check` for a change the site depends on.
pre-push: branch-check commit-msg-check
    #!/usr/bin/env bash
    set -euo pipefail
    base="$(git merge-base origin/main HEAD 2>/dev/null || true)"
    answer="$(just changes "$base")"
    printf '%s\n' "$answer"
    if grep -qx 'code=false' <<<"$answer"; then
        echo "pre-push: every changed file is in the skip list; check not run"
    else
        just check
    fi
    if grep -qx 'site=false' <<<"$answer"; then
        echo "pre-push: no change the site depends on; site-check not run"
    else
        just site-check
    fi

