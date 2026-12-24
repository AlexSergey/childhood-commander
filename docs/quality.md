# Code quality tooling

What checks the code, when, and why. Configs live next to the code they check; this page explains them.

Set up by plan [001](./plans/001-repository-setup/readme.md), ported from the reference project's setup: a six-layer
defence, with the Rust equivalent of every TypeScript tool.

Not set up yet: the release workflow, the README, licence notice, version, text and flag checks, the bundle check and
the design system's guards ([`deferred/`](./deferred/)).

## Layer 1. Formatting and consistency

| Tool                           | Checks                                             | Command                   |
| ------------------------------ | -------------------------------------------------- | ------------------------- |
| EditorConfig (`.editorconfig`) | indentation, line endings, final newline           | the editor                |
| rustfmt (`rustfmt.toml`)       | Rust formatting, 120 columns                       | `cargo fmt --all`         |
| Prettier (`.prettierrc`)       | TS, TSX, JSON, YAML, CSS, Markdown outside `docs/` | `npm run format:prettier` |
| taplo (`.taplo.toml`)          | TOML formatting                                    | `taplo fmt`               |

`npm run format` runs them all, ESLint's fixes included.

**`docs/` is excluded from Prettier** (`.prettierignore`): the documents keep their style by hand — 120 columns,
aligned tables — and neither the hooks nor `npm run format` touch them.

## Layer 2. Static analysis

### Rust

| Tool                                         | What it is                                                          | Command                                                          |
| -------------------------------------------- | ------------------------------------------------------------------- | ---------------------------------------------------------------- |
| `rust-toolchain.toml`                        | pins the compiler (1.99.1) with `rustfmt`, `clippy`, llvm tools     | installed by `rustup` on first use                               |
| compiler lints (`[workspace.lints.rust]`)    | stricter compiler warnings; `unsafe_code = "deny"` (see below)      | part of every build                                              |
| Clippy (`clippy.toml` + `[workspace.lints]`) | `all` + `pedantic` + picked restriction lints                       | `cargo clippy --workspace --all-targets --locked -- -D warnings` |
| cargo-deny (`deny.toml`)                     | licences, security advisories, duplicate and banned crates, sources | `npm run check:deny`                                             |
| cargo-machete                                | dependencies a crate declares and never uses                        | `npm run check:machete`                                          |

Every crate opts in with `[lints] workspace = true`. What the Rust lints enforce:

- **Clippy `all` + `pedantic`**; the pedantic lints that only add noise are allowed one by one in `Cargo.toml`.
- **No `unwrap()` / `expect()` / `panic!` / `todo!` / `unimplemented!` / `dbg!` / `println!` / `eprintln!`** outside
  tests (`clippy.toml` allows them in tests): errors are returned, output goes through `tracing`.
- **No `unsafe` code**: `unsafe_code = "deny"` in the workspace, and `#![forbid(unsafe_code)]` at the root of every
  crate, checked by the crate dependency guard. The one exception is `commander-macos`: its root has
  `#![deny(unsafe_code)]` and only its private `ffi` module allows `unsafe` (`#[expect(unsafe_code, reason = ...)]`),
  with one unsafe operation per block and a `// SAFETY:` comment (Clippy's `multiple_unsafe_ops_per_block` and
  `undocumented_unsafe_blocks`).
- **`#[allow(...)]` needs a reason**: `#[expect(lint, reason = "...")]`.
- **Nothing deletes but the single deletion point**: `clippy.toml` (`disallowed-methods`) bans every call that removes,
  replaces or renames: `std::fs::{remove_file, remove_dir, remove_dir_all, rename, copy}`,
  `rustix::fs::{unlink, unlinkat, rmdir, rename, renameat, renameat_with}`, their `libc` twins with `renamex_np`,
  `renameatx_np`, `copyfile` and `fcopyfile`, `tempfile`'s `persist`, `NSFileManager`'s remove, trash, move and
  replace methods, the same acts on the files of a zone, `ZoneFiles::{remove, rename, move_to, swap}`, the three
  requests behind them on a phone, `commander_mtp::acts::{delete_object, set_file_name, move_object}`, and the two
  that make an object there, `commander_mtp::acts::{announce, send_object}`: a phone puts it over another case of
  its name. Only the files of an allowlist silence it, each call with a reasoned `#[expect]`: the single deletion point
  (`crates/operations/src/deletion.rs`, four calls on the disk and four on a zone), the system's Trash
  (`crates/macos/src/trash.rs`), the ACL copy (`crates/macos/src/ffi.rs`), the tests' `FixtureTree::rename` and their
  four calls on a zone (`crates/testing/src/zone_acts.rs`), the files of a phone (`crates/mtp/src/files.rs`, three;
  `crates/mtp/src/files/writing.rs`, two), the writing probe behind its fence (`crates/mtp/src/probe/writing.rs`,
  three), the raw rename of the disks' writing probe (`crates/operations/src/volume_probe/ground.rs`), the store's own
  data folder (`crates/store/src/settings_file.rs`, `crates/store/src/atomic.rs`), the debug journal's rotation
  (`crates/store/src/journal/rotate.rs`, one), the removal of the socket an agent connects to
  (`app/tauri/src/control/socket.rs`, one) and the home lookup (`app/tauri/src/lib.rs`);
  `npm run check:crate-deps` enforces the allowlist with each file's count of `#[expect]`s (one per banned call),
  refuses an inner `#![...]` naming the lint in any file (it would lift the ban for a whole crate), refuses silencing
  the lint's groups and refuses a `clippy.toml` that lost a ban of the zones' or the phones' acts. It also refuses what
  a lint cannot see: a request that changes a phone (read from `Op::changes`) handed to a turn outside
  `crates/mtp/src/acts.rs`, and any mention of a delete, a rename or a move in a source that has no reason to name one;
  only the writing probe and the session's own tests may send those that make or write an
  object.
- **No network socket**: `clippy.toml` (`disallowed-types`) bans `std::net::{TcpListener, TcpStream, UdpSocket}`
  everywhere: the only listener, the one an agent connects to, is a Unix domain socket
  ([`restrictions/privacy.md`](./restrictions/privacy.md)).
- **The home folder is looked up once**: `std::env::home_dir` and Tauri's `PathResolver::home_dir` are disallowed by
  `clippy.toml`; the app's setup will carry the one `#[expect]`, and everything else gets its roots injected, so a test
  or a module cannot reach the real home.
- **Nothing sleeps**: `std::thread::sleep` is disallowed by `clippy.toml`, in tests too: a test waits on a channel, a
  barrier or an event, never on the clock, so it is neither slow nor flaky (the reviews of plans 003 and 006 kept
  finding it).
- **Release profile**: thin LTO, one codegen unit, stripped symbols. Debug builds keep line tables only and optimize
  the dependencies (`opt-level = 2`), not the workspace's own code.

### TypeScript (the UI and the scripts)

`eslint.config.ts`, adapted for React, Vitest and Playwright:

- `typescript-eslint` `strictTypeChecked` + `stylisticTypeChecked`
- `@eslint-react/eslint-plugin` (`recommended-type-checked`, the rules of hooks included) and `eslint-plugin-jsx-a11y-x`
  — React correctness and accessibility
- `eslint-plugin-import-lite` — no default exports (config files excepted)
- `eslint-plugin-perfectionist` — sorted imports and object keys
- `eslint-plugin-sonarjs` — bug and code smell rules, cognitive complexity ≤ 20
- `eslint-plugin-unicorn` — picked best-practice rules
- `eslint-plugin-regexp` — regular expressions
- `eslint-plugin-check-file` — kebab-case file and folder names
- `eslint-plugin-no-only-tests`, `@vitest/eslint-plugin`, `eslint-plugin-testing-library`, `eslint-plugin-playwright`
  — test files; the e2e rules the preset only warns on are errors: a test without an assertion, a conditional or a
  conditional assertion, a wait on a timeout, a forced click, a useless `not`
- `no-restricted-syntax` — no UI text outside the dictionary: a letter in JSX text, or a literal `alt`, `aria-label`,
  `aria-description`, `placeholder` or `title`, in a component of `app/ui/src/` (tests and `src/test/` excepted)
- `no-restricted-globals`, `no-restricted-properties`, `no-restricted-syntax` — nothing in `app/ui/src/` navigates the
  window: no `location`, `navigation` or `open`, no `a`, `area`, `base` or `form` with an address but `#…`, no `href`
  assigned (tested by `scripts/eslint-boundaries.test.ts`; why:
  [`restrictions/shown-files.md`](./restrictions/shown-files.md))
- the CSS guard (`app/ui/src/test/css-guard.test.ts`, run with the UI's unit tests) — every CSS file of `src/` stays on
  the Safari 16 baseline of macOS 13 and moves only `transform`, `opacity` and colours
- `eslint-plugin-package-json`, `@eslint/json` — `package.json` and JSON files
- `eslint-plugin-prettier` — Prettier as a lint rule
- `@typescript-eslint/no-restricted-imports` — the UI's import boundaries (`eslint.config.ts`, tested by
  `scripts/eslint-boundaries.test.ts`): only `app/ui/src/ipc/` talks to the Tauri API (`@tauri-apps/api`); a theme and
  the kit import neither `ipc/`, `state/`, `app/` nor (themes) another theme, and `logic/` only as types; `logic/` and
  `state/` never import a theme or `app/`; `i18n/` imports no other layer. The generated IPC types
  (`ipc/bindings.generated`) may be imported as types everywhere, never as values. `test/` is not restricted: it is the
  plain kit and the test helpers
- `tsc --noEmit` — the type check, for the root (scripts and configs) and for `app/ui`
- knip (`knip.json`) — unused files, exports and dependencies; the unused types of the generated IPC bindings
  (`app/ui/src/ipc/bindings.generated.ts`) are not reported (`ignoreIssues`), because the file lists every IPC type of
  the core, whether the UI names it or not

### Whole repository

| Tool                   | What it stops                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | Command                    |
| ---------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------- |
| gitleaks               | keys, tokens and passwords in staged changes                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | `npm run check:secrets`    |
| typos (`_typos.toml`)  | misspellings in code and docs (Rust, TS, Markdown)                                                                                                                                                                                                                                                                                                                                                                                                                                                             | `npm run check:typos`      |
| staged-files guard     | a file over 1 MiB (the app icon excepted), a database file (`*.db`, `*.sqlite`, `*.sqlite3`), a signing key or certificate (`*.p12`, `*.p8`, `*.cer`, provisioning profiles), an `.env` file other than `.env.example` (`scripts/check-staged.ts`)                                                                                                                                                                                                                                                             | `npm run check:staged`     |
| crate dependency guard | an edge between workspace crates outside the dependency table (the `operations`, `sandbox` and `system` rows: core, macos), a crate missing from it; a crate root without `#![forbid(unsafe_code)]` among its leading attributes (`commander-macos` excepted); and, for the modules, a module depending on another module, on a third-party crate outside its short list or having a build script, a module's source naming `std::process` or `std::env`, and a program started by its bare name; an `#[expect(clippy::disallowed_methods` outside the deletion point's allowlist or past its file's count, an inner `#![...]` naming it, or an `#[allow]` of it or an `allow`/`expect` of `clippy::all`, `clippy::style` or `warnings` anywhere, `cfg_attr` included; a lost ban of a zone's or a phone's act; a crate other than `commander-app` and `commander-e2e` depending on `commander-control` (a normal, dev or build dependency); a request that changes a phone sent or mentioned outside `crates/mtp/src/acts.rs`, the tests and the sources that only speak of it aside (`scripts/check-crate-deps.ts`) | `npm run check:crate-deps` |
| lock check             | a `package-lock.json` package resolved from outside `https://registry.npmjs.org/` or without an integrity, a local package that is not a workspace; a `Cargo.lock` crate from outside crates.io or without a checksum (`scripts/check-locks.ts`)                                                                                                                                                                                                                                                               | `npm run check:locks`      |

The three scripts have their own tests (`scripts/*.test.ts`, `npm run test:scripts`).

## Layer 3. Pre-commit (Husky + lint-staged)

`.husky/pre-commit` runs the repository guards (`npm run check:repo`: the staged-files guard, gitleaks, typos), then
lint-staged (`.lintstagedrc.cjs`), which runs only on the staged files:

| Staged files                            | Runs                                                                        |
| --------------------------------------- | --------------------------------------------------------------------------- |
| `*.rs`                                  | `rustfmt` on the files, then Clippy once over the workspace (`-D warnings`) |
| `*.{ts,tsx}` but `*.generated.ts`       | `prettier --write`, `eslint --fix` on the files, then `tsc --noEmit` once   |
| `*.generated.ts`                        | `tsc --noEmit` once; no formatter touches a generated file                  |
| `*.{js,cjs,mjs}`, `*.json`              | `prettier --write`, `eslint --fix`                                          |
| `*.{md,yml,yaml,css,html}`              | `prettier --write` (`docs/` is ignored)                                     |
| `*.toml`                                | `taplo fmt`                                                                 |
| `*.sh`                                  | `shellcheck`                                                                |
| `Cargo.toml`, `Cargo.lock`, `deny.toml` | `cargo deny check` and `cargo machete`                                      |

Clippy and `tsc` are whole-project checks by nature: lint-staged runs them once when a matching file is staged, not once
per file.

## Layer 4. Commit messages (commitlint)

`.husky/commit-msg` rejects AI attribution trailers (a `Co-Authored-By:`, `Generated-By:` or `Assisted-By:` line naming
Claude or Anthropic), then commitlint (`.commitlintrc.cjs`) enforces Conventional Commits: `type(scope): subject`.

- Types: `chore`, `ci`, `docs`, `feat`, `fix`, `perf`, `refactor`, `revert`, `style`, `test`.
- Scopes (optional): `app`, `ci`, `content`, `control`, `core`, `deps`, `docs`, `e2e`, `engine`, `html`, `macos`,
  `markdown`, `modules`, `mtp`, `operations`, `repo`, `sandbox`, `store`, `system`, `testing`, `ui`. Some name crates
  that do not exist yet; they are reserved for them.

## Layer 5. Pre-push and CI

`.husky/pre-push` runs `npm run pre-push:affected`: the checks below, with step 6 limited to what the changes can
break (`npm run test:affected`, [`scripts/test-affected.ts`](../scripts/test-affected.ts)). The changes are taken
since where HEAD left `origin/main` (or `AFFECTED_BASE`, when set; no base means a full run): a changed crate runs with
every crate that depends on it, dev-dependencies included; a workspace-wide file (`Cargo.toml`, `Cargo.lock`, the
toolchain, `clippy.toml`, `.config/`, `.cargo/`, `fixtures/`) runs every crate; a change under `app/ui/` or to the npm
manifests runs the UI's tests. Each part keeps its coverage floor. `npm run pre-push` is the full run, used before a
squash-merge and, step for step, by CI:

1. `npm run lint` — `cargo fmt --check`, Clippy, `tsc` (root and UI), ESLint
2. `npm run check:crate-deps` (the crate dependencies, `unsafe`, the modules' sources and the deletion point's
   allowlist) and `npm run check:locks`
3. `npm run knip` and `cargo machete`
4. `cargo deny check`
5. `npm run test:scripts` — the repository scripts' tests
6. `npm run test:cov` — Rust tests with coverage (`cargo llvm-cov nextest`, lines ≥ 90 %) and the UI unit tests with
   coverage (Vitest, ≥ 90 % on every metric)

The e2e suites (`npm run test:e2e`) are run by hand and in CI, not in the hook: the UI e2e needs a browser.

CI (GitHub Actions) runs the same on every pull request and on `main`. The workflows live in `.github/workflows/`;
every action is pinned to a full commit SHA with its version in a comment, and every tool is installed at an exact
version, checked against its checksum (nothing is downloaded and run unverified): the cargo tools and typos through
`taiki-e/install-action`, actionlint from its release archive against a SHA-256 pinned in the workflow.

| Workflow         | Job        | Runs                                                                                                                                                                                    |
| ---------------- | ---------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `ci.yml`         | `lint`     | actionlint, `npm run lint`, the crate dependency guard, the lock check, knip, cargo-machete, cargo-deny, typos, `npm audit`                                                             |
|                  | `test`     | `npm run test:scripts`, `npm run test:cov`; the coverage and JUnit reports kept as an artifact for 14 days                                                                              |
|                  | `e2e`      | the UI e2e split by browser into two parallel jobs (WebKit, Chromium; two workers each; screenshots not compared); the core e2e in the WebKit job; the report kept on failure or cancel |
|                  | `build`    | `npm run build`: the app bundle, signed ad hoc with the hardened runtime                                                                                                                |
| `codeql.yml`     | `analyze`  | CodeQL (`security-extended`) for the workflows, TypeScript and Rust; on pull requests, on `main` and weekly                                                                             |
| `advisories.yml` | advisories | `cargo deny check advisories` and `npm audit --omit=dev`, weekly or by hand: an advisory published after the last push                                                                  |

The `ci.yml` jobs run one after another on `macos-latest`. Each starts with `.github/actions/setup`: Node from `.nvmrc`,
the Rust toolchain from `rust-toolchain.toml`, the npm and cargo caches, `npm ci`. The cargo tools are installed at the
versions used locally; nextest runs with its `ci` profile (`.config/nextest.toml`: no fail-fast, no retries, a JUnit
report). `npm audit` runs with `--omit=dev --audit-level=high`. The e2e job turns on full keyboard access first, as on a
developer's Mac. CodeQL compiles nothing (`build-mode: none`), so it runs on Linux.

## Layer 6. Dependency locking

- Exact versions in `package.json` (`.npmrc`: `save-exact=true`, `engine-strict=true`), `package-lock.json`
  committed, `npm ci` in CI.
- Exact versions in `Cargo.toml` (`=x.y.z`), `Cargo.lock` committed; every cargo command in hooks and CI runs with
  `--locked`, `npm run build` too (`tauri build -- --locked`).
- `npm run build` remaps the home folder to `~` in the binary's paths (`--remap-path-prefix`), so the bundle names no
  account and does not depend on where it was built.
- The Rust toolchain is pinned in `rust-toolchain.toml`; `rust-version` in the workspace is raised in the same change.
- The Node version is pinned exactly in `.nvmrc` (CI's version) and as a minimum in `engines`.
- Updates are taken by hand (`npx npm-check-updates`, `cargo update`), each major with its changelog read; the
  inventory is [`dependencies.md`](./dependencies.md).

## Setting up a machine

1. Rust: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`; any `cargo` command then installs the pinned
   toolchain.
2. Cargo tools: `cargo install --locked cargo-deny cargo-machete cargo-nextest cargo-llvm-cov`
3. Repository tools: `brew install gitleaks typos-cli taplo actionlint shellcheck`
4. Node (version in `.nvmrc`), then `npm install` at the root — it installs the git hooks (`prepare`).
5. For the UI e2e: `npm exec --workspace app/ui -- playwright install webkit chromium` once.
