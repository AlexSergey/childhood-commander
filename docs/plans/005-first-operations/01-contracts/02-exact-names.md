# 005/01/02 — Exact names

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-08 · **Modules:** core, system, engine, testing, docs

An entry keeps the system's exact name when it is not valid UTF-8, and every path the panel hands out (each
`EntryRef.location`, each going up) is joined from that exact name, so two lossy names never share a path and no
operation ever acts on a name the user did not see. The display name stays lossy wherever it is shown. This fixes the
known issue [`system-non-utf8-names.md`](../../../known-issues/fixed/system-non-utf8-names.md) and closes the deferred item
`non-utf8-names.md`, which this step removes. No IPC type changes: `exact` is never sent, `EntryView.name`
stays the lossy name.

The design: [`../00-design.md`](../00-design.md), "Implementation" ("Exact names", the `entry.rs` tests, the engine's
`two_lossy_names_never_share_a_path`); agent's call 20; [this plan's](./readme.md) calls 5 and 6; review focus 6 (a
non-UTF-8 name, through the fakes).

## Consumes

Plan 002: `Entry`, `Panel::listed`, `Panel::ancestor`, `Arrival`, `LocalFolderSource::entry_of`, `FakeFolderSource`.
Plan 003: `with_modified`, `with_hidden`, `extension_of`. 01/01: `Destination::target_of` (its exact-name test is the
model).

## Files

- `crates/core/src/entry.rs` — `Entry.exact`, `Entry::from_os`, `Entry::os_name`.
- `crates/system/src/local_source.rs` — `entry_of` builds with `Entry::from_os`; a test that a FIFO is listed as a file.
- `crates/engine/src/panels.rs` — `listed` joins `entry.os_name()` and lands by the row's file name; `ancestor` joins
  the exact components; `land_on` becomes `Option<OsString>`.
- `crates/engine/src/listing.rs`, `crates/engine/src/engine.rs` — `Arrival::Up { left: OsString }` passed through.
- `crates/testing/src/fake_source.rs` — `with_exact`; `children` builds with `Entry::from_os`.
- `crates/testing/src/fixture_tree.rs` — `FixtureTree::fifo`, the one way every later test makes a FIFO.
- `crates/testing/src/tree_snapshot.rs` — a FIFO, a socket or a device is recorded `Special { mode, modified }`,
  never opened (today a FIFO of size 0 would be read and block every snapshot of a tree holding one, and the tests of
  plans 02 and 03 snapshot trees that hold one); its doc comment says so.
- `docs/known-issues/system-non-utf8-names.md` → `docs/known-issues/fixed/system-non-utf8-names.md` (status `fixed`,
  the link to this step), its row moved in `docs/known-issues/README.md` to the fixed table (created if missing).
- `docs/deferred/non-utf8-names.md` deleted; its row removed from `docs/deferred/README.md`.

## Produces

```rust
// commander-core, entry.rs — as the design spells them
pub struct Entry {
    pub name: String,            // lossy (U+FFFD) when the system's name is not valid UTF-8
    pub exact: Option<OsString>, // set only when `name` differs from it
    pub kind: EntryKind, pub size: u64, pub modified: Option<Timestamp>, pub hidden: bool,
}
impl Entry {
    pub fn from_os(name: &OsStr, kind: EntryKind, size: u64) -> Entry;   // a leading `.` byte hides, as `new`
    pub fn os_name(&self) -> &OsStr;                                     // `exact` or `name`
}
// commander-engine, panels.rs (crate-private)
pub(crate) fn listed(&mut self, entries: Vec<Entry>, ids: &mut IdCounter, land_on: Option<&OsStr>)
    -> Result<(), CommandError>;
pub(crate) fn ancestor(&self, depth: u32) -> Option<(Location, OsString)>;
pub(crate) fn land_on(&mut self, name: OsString);
pub(crate) fn take_land_on(&mut self) -> Option<OsString>;
// commander-testing, fake_source.rs
impl FakeFolderSource {
    /// Renames the node at `path` (relative to the root) to the exact bytes `name` in the same folder; a node that is
    /// not in the tree is ignored.
    #[must_use] pub fn with_exact(self, path: &str, name: &[u8]) -> Self;
}
// commander-testing, fixture_tree.rs
impl FixtureTree {
    /// Makes a FIFO at `relative` (inside the root) with `/usr/bin/mkfifo`, by its full path; never opens it.
    pub fn fifo(&self, relative: &str) -> Result<PathBuf, FixtureError>;
}
```

- `Entry::new` stays (a UTF-8 name, `exact: None`); `from_os` sets `exact` only when `name.to_str()` is `None`.
- `listed`: each row's path is `self.location.path.join(entry.os_name())`; the landing row is the first non-parent row
  whose path's `file_name()` equals `land_on`.
- `ancestor`: the path below the root is walked by `Path::components`, the exact `Component::Normal` parts joined;
  `left` is the exact part after them. `path_view` keeps its lossy segments for display.
- `Entry` keeps `Hash` and `Eq` (an `OsString` has both).

## Tests

- core `entry.rs`, negative: `a_lossy_name_keeps_its_exact_bytes` (`b"bad\xff.txt"`: `name` holds U+FFFD, `os_name()`
  the bytes); positive: `a_utf8_name_has_no_exact`, `from_os_hides_a_dot_name`.
- system `local_source.rs`, negative: `a_fifo_is_listed_as_a_file` (a FIFO made by `FixtureTree::fifo` in a
  fixture tree is listed `File`, size 0, and listing never opens it); positive: `lists_a_utf8_name_without_exact`.
- engine `panels.rs`, negative: `two_lossy_names_never_share_a_path` (`b"a\xff"` and `b"a\xfe"`: both shown `a�`, two
  different `EntryRef` locations), `a_lossy_name_keeps_its_exact_path`; positive: `lands_on_an_exact_name`,
  `going_up_from_a_lossy_folder_lands_on_it` (the ancestor's `left` is the exact name and the cursor lands on its row).
- testing `fixture_tree.rs`, negative: `fifo_refuses_a_path_outside_the_root`; positive: `fifo_makes_a_fifo`
  (`symlink_metadata` is a FIFO). `tree_snapshot.rs`, negative: `a_fifo_is_recorded_never_opened` (`take` returns,
  the FIFO is a `Special`).
- testing `fake_source.rs`, positive: `with_exact_lists_the_exact_name` (the entry's `os_name()` has the bytes, its
  `name` is lossy).

APFS refuses names that are not UTF-8, so every exact-name test runs through `FakeFolderSource` or on `Entry`
directly; the local source's tests stay on UTF-8 names.

## Checks

- `cargo nextest run -p commander-core -p commander-system -p commander-engine -p commander-testing`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`

## Docs

The known issue moved to `fixed/` with its row; the deferred item and its row removed (the files above).
`docs/architecture/README.md`, "The panels": a row's path is joined from the system's exact name. The design already
records the ancestor's exact join and the test `a_fifo_is_listed_as_a_file` ([this plan's](./readme.md) calls 5 and
6).

## Commit

`fix(core): entries keep the system's exact name; no path is joined from a lossy one`
