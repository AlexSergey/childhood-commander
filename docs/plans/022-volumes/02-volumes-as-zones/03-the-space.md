# 022/02/03 — The space

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-14 · **Modules:** macos, system, docs

The free space is what macOS calls available, with the space it can purge, and `statfs` where macOS does not say. One
function gives it to the tab and to the question of a copy, so the two never differ. The design:
[`../00-design.md`](../00-design.md), "Design" ("Space"), "The Mac's disks" (`available`), "The zones of the disk";
decision 1; agent's call 14.

**After this step** the startup disk's tab shows the number of the system's own windows.

## Consumes

- 02/01: `SpaceProbe` (core), `SystemSpace` (`crates/system/src/probe.rs`).
- 01/01: `objc2-foundation` as a dependency of `commander-macos`, `ffi::file_url`.
- As built: `LocalVolumes::facts` (`VolumeFacts.free`).

## Files

- `crates/macos/src/space.rs` (new), `ffi.rs`, `lib.rs`; `Cargo.toml` (a feature, if the key needs one more).
- `crates/system/src/probe.rs`, `local_volumes.rs`.

## Produces

```rust
// crates/macos/src/space.rs
/// The capacity "for important usage" of the volume at `root`, in bytes: what is free and what macOS would purge for a
/// file the user asked for. `None` when the call fails or says 0, as on every disk image. May wait for the disk.
pub fn available(root: &Path) -> Option<u64>;

// crates/system/src/probe.rs
/// The space of a volume from what the system said: `available` where it is there, else what `statfs` calls free; the
/// total always `statfs`'s.
fn space_of(available: Option<u64>, free: u64, total: u64) -> Space;
/// What an ordinary user may still take on the volume that holds `path`: the one rule of the tab and of the question.
pub(crate) fn free_on(path: &Path, statfs_free: Option<u64>) -> Option<u64>;
```

- `SystemSpace::space` is `statfs`, then `available`: without a `statfs` there is no space at all.
- `Volumes::device` (fix round 1): the device alone, for the executor's source folders, so the space is asked of the
  destination only. `space_of` and `free_on` cut free to the total.
- `LocalVolumes::facts` takes `free` from `free_on(path, statfs's free, statfs's total)`. It stays a note in the question: nothing is refused
  for it, and a full disk ends its file as today.
- `ffi`: one function, `volumeAvailableCapacityForImportantUsage` of an `NSURL` made **anew for each call** from the
  path's exact bytes, inside an `autoreleasepool`.

## Concurrency: what the tests must prove

| Risk | Rule |
| --- | --- |
| a stale result | an `NSURL` keeps the values it read until its thread's run loop turns, and our threads have none: so none is kept between two calls |
| memory that grows on a thread without a pool | the `autoreleasepool` is inside the function |
| a call that never returns on a dead network volume | not closed here: it has the caller's thread, as `statfs` has today; 03/02 takes it off that thread |
| the tab and the question read at two moments | they may differ by what was written between, never by the rule |

## Tests

`crates/macos/src/space.rs`, negative: `a_missing_path_has_no_available_space`,
`a_path_that_is_not_utf8_does_not_panic`; positive: `a_temporary_folder_answers_the_same_kind_of_number_twice` (both
`Some` or both `None`: a build machine's value is never asserted).

`crates/system/src/probe.rs`, negative: `without_an_available_capacity_the_free_space_is_statfs`,
`an_overflow_is_no_space`, `a_missing_path_has_no_space`; positive: `the_available_capacity_wins_over_statfs`,
`the_total_is_always_statfs`.

`crates/system/src/local_volumes.rs`, positive: `the_free_space_of_the_question_is_the_tabs` (over `space_of` and
`free_on` with the same made-up numbers, not two readings of a disk in use).

## Checks

- `cargo nextest run -p commander-macos -p commander-system`
- `npm run lint:rust`, `npm run check:crate-deps`
- `npm run test:e2e:core` (no golden changes: the tests have `FakeSpace`)

## Docs

- `docs/known-issues/system-free-space-purgeable.md`: `fixed` by this step, moved to `fixed/` with its row; the links to
  it in `docs/plans/003-base-ui/` and `docs/plans/005-first-operations/` follow it.
- `docs/architecture/README.md`: "Zones" (where the space comes from), the row of `commander-macos` (`available`).
- `docs/restrictions/privacy.md`: the space is read unasked. Whether macOS asks the user for access because of it is not
  measured; 06/03 sees it on a real stick. If it does, the space of a removable or a network volume is read only after
  its first opening, and the design is changed first.

## Commit

`feat(system): the free space is what macOS calls available`
