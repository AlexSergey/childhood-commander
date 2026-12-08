# 005/02/02 — The Trash port in the core

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-08 · **Modules:** core, macos, operations, testing,
docs

The `Trash` port moves into the core with its error, so its fake lives in `commander-testing` and a volume without a
Trash is an answer (`Unavailable`), not a failure. The system's Trash is `MacTrash` in `commander-macos`
(`NSFileManager`'s `trashItemAtURL:resultingItemURL:error:`, which keeps Put Back), built on the exact bytes of the
path. The sandbox's Trash is fixed: its kind comes from `symlink_metadata` (a FIFO, a socket or a device is refused,
never counted as a folder), it numbers with the core's `free_name`, and it takes its name by an exclusive rename
(`RENAME_EXCL`), taking the next free name when one appears meanwhile. Nothing composes `MacTrash` yet (plan 03's
composition does, in a release build only); no test calls it.

The design: [`../00-design.md`](../00-design.md), "Implementation" ("The executor's ports" (`Trash`, `TrashError`),
"`commander-macos`" (`trash.rs`, `file_url`), the `SandboxTrash` and `TrashError` lines of "The single deletion point",
the `trash.rs` and macos tests, `FakeTrash` of the testing line); agent's calls 7 and 8; [this plan's](./readme.md)
calls 1 and 4–8; review focus 4.

## Consumes

02/01: `commander-macos`, `ffi.rs`. Plan 004: `SandboxTrash`, `RefusingTrash`, `SandboxRoot` (`home`, `trash`),
`ensure_trash`, `test_sandbox`. Plan 006: `free_name`, `NameSet`. Plan 002: `EntryKind`, `Text`, the catalog.

## Files

- `crates/core/src/disk.rs` (new) — `Trash`, `TrashError`, `TrashError::text`.
- `crates/core/src/lib.rs` — `mod disk;`, exports `Trash`, `TrashError`.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — `core.report.trash-unavailable` ("“{name}” was not moved
  to the Trash: {detail}"), `core.report.failed.failed` ("“{name}” failed ({kind})."); `core.operation.unavailable`
  exists.
- `Cargo.toml` — `objc2 = "=0.6.5"`, `objc2-foundation = { version = "=0.3.2", default-features = false, features =
  ["std", "NSError", "NSFileManager", "NSString", "NSURL"] }` in `[workspace.dependencies]`.
- `crates/macos/Cargo.toml` — `objc2`, `objc2-foundation`.
- `crates/macos/src/ffi.rs` — `file_url`, `url_path`.
- `crates/macos/src/trash.rs` (new) — `MacTrash`, `trash_error`.
- `crates/macos/src/lib.rs` — `mod trash;`, exports `MacTrash`.
- `crates/operations/Cargo.toml` — `rustix.workspace = true`.
- `crates/operations/src/trash.rs` — `SandboxTrash` and `RefusingTrash` implement the core's `Trash`; the old `Trash`,
  `TrashError` removed; the private `rename_exclusive`.
- `crates/operations/src/lib.rs` — `pub use trash::{RefusingTrash, SandboxTrash};`.
- `crates/testing/src/fake_trash.rs` (new), `crates/testing/src/lib.rs` — `FakeTrash`.
- `docs/dependencies.md` — the `objc2` and `objc2-foundation` rows (MIT, used by macos); `rustix` used by operations.
- `docs/architecture/README.md` — the `commander-macos` row (`MacTrash`), the `commander-operations` row (the Trash
  port is the core's), the core's ports.
- `docs/testing.md` — `FakeTrash` in the `commander-testing` list.

## Produces

```rust
// commander-core, disk.rs — as the design spells them
pub trait Trash: Send + Sync {
    fn trash(&self, item: &Path) -> Result<PathBuf, TrashError>;
}
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TrashError {
    #[error("the Trash cannot take the item: {detail}")] Unavailable { detail: String },
    #[error("this build has no Trash")]                   Refused,
    #[error("the move to the Trash failed: {kind}")]      Failed { kind: String },
}
impl TrashError {
    /// The report's words for the item `name`: `core.report.trash-unavailable` (`name`, `detail`),
    /// `core.report.failed.failed` (`name`, `kind`), or `core.operation.unavailable`.
    pub fn text(&self, name: &str) -> Text;
}

// commander-macos
/// The system's Trash with Put Back. Constructed only by the app in a release build.
#[derive(Clone, Copy, Debug, Default)] pub struct MacTrash;
impl commander_core::Trash for MacTrash { fn trash(&self, item: &Path) -> Result<PathBuf, TrashError>; }
/// Pure: an `NSError`'s domain, code and localized description → the port's error.
pub(crate) fn trash_error(domain: &str, code: isize, detail: String) -> TrashError;
// ffi.rs
pub(crate) fn file_url(path: &Path) -> Option<Retained<NSURL>>;  // fileURLWithFileSystemRepresentation:…; `None`
                                                            // for a NUL in the path (as built)
pub(crate) fn url_path(url: &NSURL) -> Option<PathBuf>;     // fileSystemRepresentation, its bytes copied

// commander-operations, trash.rs
impl SandboxTrash { pub fn new(root: SandboxRoot) -> SandboxTrash; }   // gains `volumes` in 02/03
impl Trash for SandboxTrash { … }
impl Trash for RefusingTrash { … }   // always `Refused`
/// `renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE)`: `Ok(false)` when `to` exists, nothing replaced.
fn rename_exclusive(from: &Path, to: &Path) -> io::Result<bool>;

// commander-testing, fake_trash.rs
#[derive(Debug, Default)] pub struct FakeTrash { … }
impl FakeTrash {
    pub fn new() -> FakeTrash;
    /// These items answer `Unavailable { detail }` and are not recorded.
    #[must_use] pub fn unavailable_for(self, items: &[&Path], detail: &str) -> FakeTrash;
    /// Every item given and taken, in order.
    pub fn trashed(&self) -> Vec<PathBuf>;
}
impl Trash for FakeTrash { … }   // records and answers `/fake-trash/<file name>`; touches no file
```

- **`MacTrash::trash`**: `NSFileManager::defaultManager()`, `trashItemAtURL_resultingItemURL_error(&file_url(item),
  Some(&mut resulting))` (a path `file_url` cannot take, a NUL in it, is `Failed { kind: "invalid-input" }`); `Ok` →
  `url_path(resulting)` (or `Failed { kind: "no-resulting-url" }`); an `NSError` → `trash_error(domain, code,
  localizedDescription)`: `NSCocoaErrorDomain` and `NSFeatureUnsupportedError` (3328) → `Unavailable { detail }`, any
  other → `Failed { kind: "<domain> <code>" }`.
- **`SandboxTrash::trash`**, in order: strictly inside `home` (else `Failed { kind: "outside-sandbox" }`); not the
  Trash or below it (`in-trash`); `ensure_trash` (a link or a file there: `bad-trash`); the kind from
  `symlink_metadata` without following: a link is `Link`, a folder `Folder`, a regular file `File`, anything else
  `Failed { kind: "special" }`; the exact file name tried first with `rename_exclusive`; when taken, the Trash's
  names read into a `NameSet` (lossy, call 20 of the design) and `free_name(lossy name, kind, taken)` tried, each
  taken one added to the set, until a rename succeeds or `free_name` gives `None` (`no-free-name`). An IO error is
  `Failed { kind }`, the `io::ErrorKind` in kebab case.
- The rename is the only change: no copy, no delete, no following a link. Until plan 03 creates the single deletion
  point and widens the ban (03/01), `rename_exclusive` is a private function of `trash.rs`; this step adds no
  `#[expect(clippy::disallowed_methods)]` anywhere (with no ban an expectation is unfulfilled, itself a warning), the
  `MacTrash` call included.
- That a real volume without a Trash answers 3328 is not provable by a test (no test calls `MacTrash`): plan 04's
  `EXPECTED.md` marks it as checked by hand.

## Tests

- core `disk.rs`, negative: `an_unavailable_trash_keeps_the_systems_words` (the text carries `detail`),
  `a_failure_names_its_kind_never_a_path`; positive: `each_error_has_its_text`.
- macos `trash.rs` (pure; no test calls `MacTrash`), negative: `an_nserror_of_a_volume_without_a_trash_is_unavailable`
  (`"NSCocoaErrorDomain"`, 3328), `another_cocoa_error_fails_with_its_code` (4 → `Failed { kind: "NSCocoaErrorDomain 4"
  }`); positive: `file_url_keeps_the_exact_bytes` (a path with `b"bad\xff"` round-trips through `file_url` and
  `url_path` unchanged; no file is opened).
- operations `trash.rs` (on `test_sandbox()`), negative: `the_refusing_trash_refuses`,
  `an_item_outside_the_sandbox_is_refused`, `an_item_in_the_trash_is_refused`, `a_trash_that_is_a_link_is_refused`,
  `a_fifo_is_refused_not_counted_as_a_folder` (a FIFO by `FixtureTree::fifo` → `Failed { kind: "special" }`, still in
  place), `a_taken_name_is_never_replaced`, `a_name_taken_meanwhile_takes_the_next_free_name` (`a.txt` and `a 2.txt`
  already in the Trash → `a 3.txt`; the two untouched); positive: `moves_an_item_into_the_trash`,
  `makes_the_trash_when_missing`, `numbers_with_the_cores_free_name` (`a.tar.gz` taken → `a.tar 2.gz`, the core's rule;
  `.zshrc` → `.zshrc 2`; a folder `docs` → `docs 2`), `moves_a_link_as_a_link`.
- testing `fake_trash.rs`, negative: `an_unavailable_item_is_not_recorded` (its error carries the given detail);
  positive: `records_each_item_in_order` (the fixture file still exists).

## Checks

- `cargo nextest run -p commander-core -p commander-macos -p commander-operations -p commander-testing`
- `cargo check -p commander-operations --release`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npm run check:crate-deps`, `npm run check:machete`, `npm run check:deny`

## Docs

As listed under Files. `docs/restrictions/deletion-safety.md` is rewritten by plan 03 with the deletion point; this
step adds nothing to it.

## Commit

`feat(core): the Trash port in the core, the system's Trash, the sandbox's exclusive rename`
