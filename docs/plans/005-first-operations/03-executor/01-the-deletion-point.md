# 005/03/01 — The single deletion point and the widened ban

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-08 · **Modules:** operations, macos, testing, store,
sandbox, docs

The single deletion point: `crates/operations/src/deletion.rs`, the only code that removes, trashes or renames onto
a name, each function taking `Admitted` paths. It starts with its first caller's function, the exclusive rename
(`rename_new`), which the sandbox's Trash now uses; `remove` and `trash` come with the delete (03/03), `swap` with the
copy's acts (03/05), `rename_case` with the rename (03/06), so no commit holds dead code. The `clippy.toml` ban widens
to every call that removes, replaces or renames, the one Trash call of `commander-macos` and the settings file's move
aside get their reasoned `#[expect]`, the tests' renames go through `FixtureTree::rename`, and
`scripts/check-crate-deps.ts` fails on any `#[expect(clippy::disallowed_methods` outside its allowlist. No executor
yet. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The single deletion point"); agent's calls
7 and 22 of the design; agent's calls 1–3 of [the plan](./readme.md); review focus 4 of [the global
plan](../readme.md).

## Consumes

Plan 02: `SandboxTrash` (02/02's private `rename_exclusive`, the core's `free_name`; 02/03's `SandboxTrash::new(root,
volumes)`), `MacTrash`'s one `trashItemAtURL_resultingItemURL_error` call (`crates/macos/src/trash.rs`), `rustix`
(`fs`) as a dependency of `commander-operations`, `apfs_volume`, `FakeVolumes`. Plan 004: `Reach`, `Admitted`,
`Role`, `ReachError` (`code`), `SandboxRoot`, `test_sandbox`, `FixtureTree`, `FixtureError`, `TreeSnapshot`, the
crate guard of `scripts/check-crate-deps.ts` (`SourceFile`, `Violation`, `rustFiles`).

## Files

- `clippy.toml` — `disallowed-methods` gains `std::fs::rename`, `std::fs::copy`, `rustix::fs::unlink`,
  `rustix::fs::unlinkat`, `rustix::fs::rmdir`, `rustix::fs::rename`, `rustix::fs::renameat`,
  `rustix::fs::renameat_with`, and `objc2_foundation::NSFileManager::{removeItemAtURL_error, removeItemAtPath_error,
  trashItemAtURL_resultingItemURL_error, moveItemAtURL_toURL_error,
  replaceItemAtURL_withItemAtURL_backupItemName_options_resultingItemURL_error}`, each with the reason "only the
  single deletion point removes, replaces or renames (docs/restrictions/deletion-safety.md)"; the comment above
  names `crates/operations/src/deletion.rs` and drops "until that crate exists, no code may delete".
- `crates/operations/src/deletion.rs` (new) — below; its unit tests in `crates/operations/src/deletion/tests.rs`.
- `crates/operations/src/lib.rs` — `mod deletion;`; the crate's doc comment names the single deletion point.
- `crates/operations/src/trash.rs` — `SandboxTrash::trash` admits the item and each candidate in `home/.Trash` with
  `Reach::Sandbox(self.root.clone())` and calls `deletion::rename_new`; on `RenameError::Exists` it takes the next
  `free_name`; the private `rename_exclusive` is removed, no `renameat_with` is left here. Its tests' `fs::rename`
  calls become `FixtureTree::rename`.
- `crates/macos/src/trash.rs` — the one `trashItemAtURL_resultingItemURL_error` call gains
  `#[expect(clippy::disallowed_methods, reason = "the single deletion point: the system's Trash")]`.
- `crates/store/src/settings_file.rs` — `keep_aside`'s `fs::rename` gains
  `#[expect(clippy::disallowed_methods, reason = "the app's own data folder, never a user file")]` (plan's call 1).
- `crates/testing/src/fixture_tree.rs` — `FixtureTree::rename` (the type is already exported).
- `crates/operations/src/guarded/tests.rs`, `crates/operations/src/reach/tests.rs`, `crates/sandbox/src/cli.rs`
  (its test module), `crates/sandbox/src/generate/tests.rs` — every `fs::rename` becomes `FixtureTree::rename`.
- `scripts/check-crate-deps.ts`, `scripts/check-crate-deps.test.ts` — the deletion point's guard.
- `docs/restrictions/deletion-safety.md`, `docs/quality.md`, `docs/architecture/README.md` — below.

## Produces

```rust
// crates/operations/src/deletion.rs — the only code that removes or replaces an entry; every function takes
// `Admitted` paths. This step holds the exclusive rename; the rest lands with its first caller (above).
/// `renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE)` (macOS' `RENAME_EXCL`): `from` takes the name `to`
/// only if nothing is there; never follows a link.
pub(crate) fn rename_new(from: &Admitted, to: &Admitted) -> Result<(), RenameError>;
#[derive(Debug, thiserror::Error)]
pub(crate) enum RenameError {
    #[error("the name is taken")]             Exists,                   // EEXIST
    #[error("the item could not be renamed")] Io(#[from] std::io::Error),
}
```

The one call of `renameat_with` carries `#[expect(clippy::disallowed_methods, reason = "the single deletion point")]`;
every later function of this file carries the same on its banned call.

**`SandboxTrash::trash`** keeps 02/02's and 02/03's order (the volume's Trash, inside `home`, not in the Trash,
`ensure_trash`, the kind from `symlink_metadata`), then: the item admitted `Role::Existing` and the candidate
`home/.Trash/<exact name>` admitted `Role::New` by `Reach::Sandbox(self.root.clone())` (a refusal is `Failed { kind:
<ReachError::code()> }`, e.g. `sandbox-marker`); `deletion::rename_new`; `Exists` → the Trash's names read into a
`NameSet`, `free_name(lossy name, kind, taken)` admitted and tried, each taken one added to the set, until a rename
succeeds or `free_name` gives `None` (`no-free-name`); `Io` → `Failed { kind }` (the `io::ErrorKind` in kebab case).

```rust
// crates/testing/src/fixture_tree.rs
impl FixtureTree {
    /// Renames `from` to `to`, both relative to the root and inside it (std's rename: it replaces `to`).
    pub fn rename(&self, from: &str, to: &str) -> Result<(), FixtureError>;
}
// the one call carries #[expect(clippy::disallowed_methods, reason = "tests rename inside their own fixture tree")]
```

**The guard** (`scripts/check-crate-deps.ts`):

```ts
// The only files that may silence the ban of clippy.toml's disallowed-methods.
const DELETION_POINT_ALLOWLIST: readonly string[] = [
  'crates/operations/src/deletion.rs',
  'crates/macos/src/trash.rs',
  'crates/testing/src/fixture_tree.rs',
  'crates/store/src/settings_file.rs',
  'app/tauri/src/lib.rs',
];
/** Every `expect(clippy::disallowed_methods` outside the allowlist, and every `allow(clippy::disallowed_methods`
 * anywhere, in a Rust file of the workspace (paths relative to the repository root); a comment is not code. */
export const findDeletionPointViolations = (files: readonly SourceFile[]): Violation[];
```

The main run adds it over `rustFiles` of `crates/`, `modules/` and `app/tauri/src`; a violation reads
`<path> silences clippy::disallowed_methods: only the single deletion point may (docs/restrictions/deletion-safety.md)`.

## Tests

- `crates/operations/src/deletion/tests.rs`, on `test_sandbox()` (every path admitted by `Reach::Sandbox`):
  negative `rename_new_never_replaces` (`home/a.txt` onto `home/docs/b.txt`: `Exists`, both unchanged by
  `TreeSnapshot`), `rename_new_moves_a_link_as_itself` (a link renamed: its target untouched); positive
  `rename_new_takes_a_free_name`.
- `crates/operations/src/trash.rs`: the tests of 02/02 and 02/03 pass unchanged through `deletion::rename_new`
  (`a_name_taken_meanwhile_takes_the_next_free_name`, `numbers_with_the_cores_free_name`, …); negative
  `a_damaged_marker_refuses_the_trash` (the marker moved aside with `FixtureTree::rename`: `Failed { kind:
  "sandbox-marker" }`, the item in place).
- `crates/testing/src/fixture_tree.rs`: negative `rename_refuses_a_path_outside_the_root` (`../x`:
  `PathOutsideRoot`); positive `rename_moves_inside_the_tree`.
- `scripts/check-crate-deps.test.ts`, `describe('findDeletionPointViolations')`:
  - negative `fails on an expect of disallowed_methods outside the deletion point` (a stray
    `#[expect(clippy::disallowed_methods, reason = "x")]` in `crates/engine/src/panels.rs`), `fails on an allow of
    disallowed_methods even in an allowlisted file`.
  - positive `passes the allowlisted files`, `ignores a comment that names the lint`.

## Checks

- `cargo nextest run -p commander-operations -p commander-testing -p commander-store -p commander-sandbox
  -p commander-macos`
- `cargo check -p commander-operations --release`
- `cargo clippy --workspace --all-targets -- -D warnings` (proves the widened ban: no call outside the allowlist, and
  every `#[expect]` fulfilled), `cargo fmt --all --check`
- `npm run check:crate-deps`, `npm run test:scripts`, `npm run check:machete`

## Docs

- `docs/restrictions/deletion-safety.md`, "Only one place deletes": enforced now by `deletion.rs`, the widened ban
  (its list) and the guard of `check-crate-deps.ts` with its allowlist; the "Not covered yet" lines about
  `std::fs::rename` and the `ffi` of `commander-macos` removed (the async file system crate stays held by review).
- `docs/quality.md`, "Layer 2 / Rust": the widened `disallowed-methods` and the allowlist; "Layer 5": the new check of
  `check:crate-deps`.
- `docs/architecture/README.md`, the `commander-operations` row: the single deletion point (the sandbox's Trash
  renames through it); the row stays "built in part".

## Commit

`feat(operations): the single deletion point, the widened ban and its guard`
