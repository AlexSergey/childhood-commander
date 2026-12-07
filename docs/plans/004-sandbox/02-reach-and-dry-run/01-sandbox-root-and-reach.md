# 004/02/01 — The sandbox root and the reach

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** operations, core, docs

The crate `commander-operations` begins: a sandbox's folder opened once (`SandboxRoot`), and the reach that admits a
path for an act only strictly inside its `home`, never through a link, never the sandbox's own files (`home` itself,
its Trash itself, the marker, `EXPECTED.md`, the data folder, anything else at the top), and only while its marker is
still valid; the only way to a path for a change is the `Admitted` token it hands out. The real disk's reach
exists only in a release build. The core gains the seven refusal texts. The design:
[`../00-design.md`](../00-design.md), "Sandbox mode of the app" ("Reach"), "Implementation" ("The crates", "The
reach", the operations' `sandbox_root.rs` and `reach.rs` tests); agent's calls 9–11 of the design; agent's calls 1, 3,
4 and 5 of [the plan](./readme.md); review focus 1, 2 (a link between the root and an item, a link as the item) and 3
of [the global plan](../readme.md).

## Consumes

01/01: `SandboxMarker` (`parse`, `render`, `new`), `MarkerError`, `SANDBOX_MARKER`, `SANDBOX_MARKER_LIMIT`. Plan 002:
`Text`, `TextArg::Path`, `core_text`, the `catalog!` of `texts.rs`, `FixtureTree`, `Timestamp`.

## Files

- `crates/operations/Cargo.toml` (new) — `commander-operations`, description "The file operations of Childhood
  Commander: how far they may reach, the dry run, the Trash port and the guard; the executor comes with plan 005.";
  the workspace's package fields, `[lints] workspace = true`; dependencies `commander-core` (path), `thiserror`;
  dev-dependency `commander-testing` (path).
- `crates/operations/src/lib.rs` (new) — crate docs, `#![forbid(unsafe_code)]`, `#![warn(missing_docs)]`, the
  exports below.
- `crates/operations/src/sandbox_root.rs` (new) — `SandboxRoot`, `SandboxError`.
- `crates/operations/src/reach.rs` (new) — `Reach`, `Role`, `Admitted`, `ReachError`; the checks.
- `crates/operations/src/test_sandbox.rs` (new, `#[cfg(test)]`) — the tests' sandbox (below).
- `crates/core/src/texts.rs` — seven catalog keys.
- `crates/core/locales/en.json` — their English, in its sorted order.
- `Cargo.lock` — gains the `commander-operations` package.

## Produces

```rust
// sandbox_root.rs — as the design spells them
#[derive(Clone, Debug)]
pub struct SandboxRoot { root: PathBuf }
impl SandboxRoot {
    pub fn open(path: &Path) -> Result<SandboxRoot, SandboxError>;
    pub fn path(&self) -> &Path;
    pub fn home(&self) -> PathBuf;          // <root>/home
    pub fn data_folder(&self) -> PathBuf;   // <root>/.commander-data
    pub fn trash(&self) -> PathBuf;         // <root>/home/.Trash
    pub fn check_marker(&self) -> Result<SandboxMarker, SandboxError>;
}
#[derive(Debug, thiserror::Error)]
pub enum SandboxError { NotAbsolute { path }, NotAFolder { path }, IsALink { path }, NoMarker { path },
                        Marker { path, error: MarkerError }, Unreadable { path, source: std::io::Error } }
```

- `open`: relative → `NotAbsolute`; `symlink_metadata(path)`: an error → `Unreadable`, a link → `IsALink`, not a
  folder → `NotAFolder`; then `fs::canonicalize` (a link above the folder, `/var` → `/private/var`, is resolved
  here, once); then `check_marker`.
- `check_marker`: `symlink_metadata(<root>/.commander-sandbox)`: missing, a link, not a regular file or longer than
  `SANDBOX_MARKER_LIMIT` → `NoMarker`; read at most `SANDBOX_MARKER_LIMIT + 1` bytes (`Read::take`), not UTF-8 →
  `NoMarker`; `SandboxMarker::parse` refuses → `Marker`; any other IO error → `Unreadable`.

```rust
// reach.rs — as the design spells them, without the dry run (step 02)
#[derive(Clone, Debug)]
pub enum Reach {
    Sandbox(SandboxRoot),
    #[cfg(not(debug_assertions))]
    RealDisk,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role { Existing, New }
#[derive(Debug, PartialEq, Eq)]
pub struct Admitted { path: PathBuf }      // made only in reach.rs
impl Admitted { pub fn path(&self) -> &Path; }
impl Reach {
    pub fn check(&self, path: &Path, role: Role) -> Result<(), ReachError>;
    pub fn admit(&self, path: &Path, role: Role) -> Result<Admitted, ReachError>;
}
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ReachError { NotPlain { path }, OutsideSandbox { path }, SandboxOwn { path },
                      ThroughLink { path, link }, Missing { path }, Unreadable { path, kind: std::io::ErrorKind },
                      Marker }                   // the design's messages; `DryRun` comes with step 02
impl ReachError {
    pub fn code(&self) -> &'static str;   // "not-plain", "outside-sandbox", "sandbox-own", "through-link",
                                          // "missing", "unreadable", "sandbox-marker"
    pub fn text(&self) -> Text;           // core_text(OPERATION_REFUSED_<CODE>), `.with("path", TextArg::Path(..))`
}                                         // where the variant has a path (`path.to_string_lossy()`)
// lib.rs: pub use reach::{Admitted, Reach, ReachError, Role};
//         pub use sandbox_root::{SandboxError, SandboxRoot};
```

The checks, each a private function of `reach.rs`:

- **Plain**: `path.is_absolute()`, no `Component::ParentDir`, and
  `path.as_os_str() == path.components().collect::<PathBuf>().as_os_str()` (so `a/./b`, `a//b` and a trailing `/` are
  not plain) — `NotPlain { path }`.
- **Inside** (by names, `Path::starts_with` on the canonical root): the path starts with the root and is not the root
  — else `OutsideSandbox { path }`; a sibling `demo-old` of `demo` is not inside (`starts_with` compares whole
  components).
- **The sandbox's own**: a path inside the root is admitted only when it is strictly inside `<root>/home`
  (`starts_with(root.home())` and not `root.home()`) and is not `root.trash()` itself; everything else inside the
  root — `home` itself, the marker, `EXPECTED.md`, `.commander-data` and everything below it, any other entry at the
  sandbox's top level, `home/.Trash` itself — is `SandboxOwn { path }`. An item inside the Trash is not the sandbox's
  own. The Trash's name is compared ignoring ASCII case (`.TRASH` is the Trash), and after the link walk a name in
  `home` that is the same file as the Trash (device and inode) is `SandboxOwn` too.
- **No link on the way**: every component below the walk's start down to the path's folder (`path.parent()`), read with
  `symlink_metadata`: a link → `ThroughLink { path, link: <that component> }`, `NotFound` →
  `Missing { path: <that component> }`, another error or a non-folder → `Unreadable { path: <that component>, kind }`
  (`kind` `NotADirectory` for a non-folder). The walk starts at the root for a path strictly inside it, at `/`
  otherwise. The path itself is never followed.
- **There**: `Existing`: `symlink_metadata(path)` (a link is there as itself): `NotFound` → `Missing { path }`, another
  error → `Unreadable`. `New`: the path's folder was walked above; the path itself may or may not exist (a conflict
  is the executor's and plan 006's).
- `admit` on `Sandbox`: plain → `check_marker` (any `SandboxError` → `Marker`) → inside → own → the link walk → there;
  then `Admitted { path }`. `check` on any reach: plain → the link walk → there. `RealDisk` (release only): `admit` is
  `check` then `Admitted`; every `match` on `Reach` puts its `RealDisk` arm under the same `cfg`.

```rust
// texts.rs, the catalog; en.json gains the design's English
OPERATION_REFUSED_NOT_PLAIN = "core.operation.refused.not-plain";             // {path}
OPERATION_REFUSED_OUTSIDE_SANDBOX = "core.operation.refused.outside-sandbox"; // {path}
OPERATION_REFUSED_SANDBOX_OWN = "core.operation.refused.sandbox-own";         // {path}
OPERATION_REFUSED_THROUGH_LINK = "core.operation.refused.through-link";       // {path}
OPERATION_REFUSED_MISSING = "core.operation.refused.missing";                 // {path}
OPERATION_REFUSED_UNREADABLE = "core.operation.refused.unreadable";           // {path}
OPERATION_REFUSED_SANDBOX_MARKER = "core.operation.refused.sandbox-marker";
```

```rust
// test_sandbox.rs, #[cfg(test)], shared by the crate's tests
pub(crate) struct TestSandbox { pub(crate) tree: FixtureTree, pub(crate) root: SandboxRoot }
/// `<tree>/sandbox` with the marker (`SandboxMarker::new(Timestamp::from_secs(1_700_000_000), ["demo"])`,
/// rendered and written by the test), `EXPECTED.md`, `home/`, `home/.Trash/`, `home/a.txt`, `home/docs/b.txt`,
/// `.commander-data/`.
pub(crate) fn test_sandbox() -> TestSandbox;
impl TestSandbox { pub(crate) fn path(&self, relative: &str) -> PathBuf; }   // under the canonical root
```

## Tests

All on `test_sandbox()`; a path is built under the canonical root unless the test says otherwise.

- `sandbox_root.rs` — negative `refuses_a_relative_path` (`NotAbsolute`), `refuses_a_file` (`NotAFolder`),
  `refuses_a_link` (a link to the sandbox: `IsALink`), `refuses_a_folder_without_a_marker` (`NoMarker`),
  `refuses_a_damaged_marker` (`Marker { error: Signature }`), `refuses_a_marker_that_is_a_link` (`NoMarker`),
  `refuses_a_marker_over_the_limit` (a valid text padded past 4 096 bytes: `NoMarker`); positive
  `opens_a_generated_sandbox_canonically` (opened through the tree's own spelling, `path()` is
  `fs::canonicalize(<tree>/sandbox)`; `home`, `data_folder`, `trash` under it).
- `reach.rs` — negative `a_relative_path_is_not_plain`, `a_path_with_dot_dot_is_not_plain`
  (`<root>/home/../home/a.txt`: `NotPlain`, though it lands inside), `the_root_itself_is_outside`,
  `a_sibling_with_the_roots_name_as_prefix_is_outside` (`<tree>/sandbox-old/a.txt`, made: `OutsideSandbox`),
  `another_spelling_of_the_root_is_outside` (a link `<tree>/alias` → `<tree>/sandbox`, then `<alias>/home/a.txt`:
  `OutsideSandbox`, the alias never read), `home_itself_is_the_sandboxs_own` (`<root>/home`: `SandboxOwn`),
  `the_marker_is_the_sandboxs_own`, `expected_md_is_the_sandboxs_own` (`<root>/EXPECTED.md`: `SandboxOwn`),
  `the_data_folder_is_the_sandboxs_own` (the folder and a file below it),
  `anything_else_at_the_top_is_the_sandboxs_own` (`<root>/new.txt`, `New`, and `<root>/home2/x`: both `SandboxOwn`),
  `the_trash_itself_is_the_sandboxs_own`, `a_link_on_the_way_is_refused`
  (`home/via` → `home/docs`, then `home/via/b.txt`: `ThroughLink { link: …/home/via }`), `a_missing_item_is_refused`
  (`Missing`), `a_new_path_without_its_folder_is_refused` (`home/none/x`, `New`: `Missing { path: …/home/none }`),
  `a_marker_removed_since_opening_refuses_every_act` (the marker moved out of the sandbox with `fs::rename`: two
  `admit`s of two inside paths are both `Marker`), `a_marker_damaged_since_opening_refuses_every_act` (the marker
  rewritten to `broken`: both `Marker`); positive `an_item_inside_is_admitted` (`admit(home/a.txt, Existing)`'s
  `path()` is that path), `a_link_itself_is_admitted_as_itself` (`home/out` → `/etc`, `Existing`: admitted as
  `…/home/out`), `a_new_path_in_an_existing_folder_is_admitted` (`home/docs/new.txt`, `New`),
  `an_item_in_the_trash_is_admitted` (`home/.Trash/old.txt`), `each_error_has_its_code_and_text` (each variant's
  code, and its text's key and `path` argument), `check_accepts_a_path_outside_that_admit_refuses` (a canonical
  path in `<tree>/outside/`: `check` is `Ok`, `admit` is `OutsideSandbox`).
- `texts.rs`: `every_key_the_core_emits_is_in_english` and `english_has_no_key_the_core_never_emits` cover the seven
  keys.

## Checks

- `cargo nextest run -p commander-operations -p commander-core`
- `cargo check -p commander-operations --release` (the `RealDisk` arm compiles)
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npm run check:crate-deps`, `npm run check:machete`, `npm run check:locks`
- `npm run test:e2e:ui` (the mocked core reads the core's `en.json`)

## Docs

- `docs/architecture/README.md` — the crate table: `commander-operations` is built in part ("how far the operations
  may reach: `SandboxRoot`, `Reach` (strictly inside a sandbox's `home`), `Admitted`; the executor and the single
  deletion point come with plan 005"); this step owns the row, 02/02–02/04 extend it. The bullet "No file operations
  yet" says the crate holds the reach only and the app still plugs `NoOperations` (03/01 rewrites it when the guard
  is composed).
- `docs/dependencies.md` — `thiserror` names `operations` in its "Used by".

## Commit

`feat(operations): the sandbox root and the reach of the file operations`
