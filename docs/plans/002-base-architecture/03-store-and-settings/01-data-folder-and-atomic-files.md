# 002/03/01 — Data folder and atomic files

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** store

The new crate `commander-store` and its file primitives: the data folder, an atomic write and a read. The design:
[`../00-design.md`](../00-design.md), "Settings and the app's own data";
[`privacy.md`](../../../restrictions/privacy.md), "Local data only".

## Consumes

Plan 01: `StoreError`.

## Files

- `crates/store/Cargo.toml` — `commander-store`, description "The only crate that touches the app's own data folder:
  settings and other versioned files."; workspace fields, `[lints] workspace = true`; dependencies `commander-core`
  (path), `serde_json`, `tempfile`, `thiserror` (add `serde` only in a step where the store derives
  `Serialize`/`Deserialize` itself, or `cargo machete` fails); dev-dependency `commander-testing` (path).
- `crates/store/src/lib.rs` — `#![forbid(unsafe_code)]`, the crate doc, `pub use`.
- `crates/store/src/data_folder.rs` — `DataFolder`, `DataFolderError`.
- `crates/store/src/atomic.rs` — `write_atomic`, `read_file` (crate-private).

## Produces

```rust
/// The app's own folder (`~/Library/Application Support/<app id>/`, given by the app; a temporary folder in tests).
pub struct DataFolder { path: PathBuf }
impl DataFolder {
    /// Refuses a relative path, a path that is a symbolic link or not a folder; creates a missing folder with mode
    /// `0700` whatever the umask; opens an existing one as it is.
    pub fn open(path: PathBuf) -> Result<Self, DataFolderError>;
    pub fn path(&self) -> &Path;
    /// Joins a plain file name only: no separator, not `.` or `..`, not empty.
    pub(crate) fn file(&self, name: &str) -> Result<PathBuf, DataFolderError>;
}
#[derive(Debug, thiserror::Error)]
pub enum DataFolderError { Relative, Symlink, NotAFolder, BadFileName { name: String }, Io { kind: ErrorKind } }

/// A temporary file `.<name>.<random>.tmp` in the folder, written, synced, renamed over `name`, then the folder
/// synced; on any failure before the rename the old file is untouched and the temporary file is gone. The written
/// file is `0600`.
pub(crate) fn write_atomic(folder: &DataFolder, name: &str, bytes: &[u8]) -> Result<(), StoreError>;
/// `None` for a missing file.
pub(crate) fn read_file(folder: &DataFolder, name: &str) -> Result<Option<Vec<u8>>, StoreError>;
```

The temporary file is removed by `tempfile` when the write fails (its own drop); the store itself calls no delete
function, so `clippy.toml` needs no exception.

## Tests

On temporary folders from `commander-testing`'s `FixtureTree`:

- Negative: `refuses_a_relative_data_folder`, `refuses_a_data_folder_that_is_a_symlink`,
  `refuses_a_data_folder_that_is_a_file`, `refuses_a_file_name_with_a_separator`, `refuses_dot_dot_as_a_file_name`,
  `a_failed_write_leaves_the_old_file_intact` (the folder made read-only during the write),
  `leaves_no_temporary_file_behind`.
- Positive: `creates_the_folder_private_to_the_user`, `writes_and_reads_back`, `a_missing_file_reads_as_none`,
  `the_written_file_is_private_to_the_user`.

## Checks

- `cargo nextest run -p commander-store`
- `cargo clippy --workspace --all-targets -- -D warnings`, `npm run check:crate-deps`, `npm run check:machete`,
  `npm run check:deny`

## Docs

- [`../../../dependencies.md`](../../../dependencies.md): `tempfile` moves to "Shipped with the app" (used by store;
  testing); `serde_json`, `thiserror` used by store too.
- [`../../../architecture/README.md`](../../../architecture/README.md), "Crates": `commander-store` is "built".

## Commit

`feat(store): the data folder and atomic writes`

## Notes from the implementation

- `serde_json` was added to the store only in the next step that used it (an unused dependency fails `check:machete`);
  the step's items carried a `dead_code` expectation that step 03/02 removed.
- A bad file name maps to `StoreError::Io` (`InvalidInput`): the store error has no closer variant.
