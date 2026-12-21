# 010/07/05 — A favourite follows its folder

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** core, engine, testing, docs

A favourite follows its folder within the app (decision 10): a rename or a move done by the app's operations carries
the favourites at that folder or below it; a delete by the app removes them. The operation's report drives it, never a
watcher. At the start and when a zone comes, a worker `commander-favourites` looks at each favourite of a ready disk
zone it surely matches: a folder not there removes it, with a notice that names it once; an error keeps it; a volume
not mounted keeps it, greyed. A phone's favourite goes only when an open of it finds nothing. The design:
[`../00-design.md`](../00-design.md), "A favourite follows its folder", "The engine" (The favourites follow, The look),
"Risks" (a rename by a conflict's answer); decisions 10 and 15; agent's call 12.

**After this step** a favourite never points at a folder the app moved, renamed or deleted, and one whose folder is
gone from its own volume is removed at the next start.

## Consumes

- 07/01: `KeptFolder::{same_volume, inner_path}`, `VolumeInfo.uuid`, `ZoneTable::with_volume`, `location_of`.
- 07/02: `Favourites::{moved, gone, items}`.
- 07/03: `navigation/favourites.rs` (`update`, `view_of`), `State.navigation.{favourites, favourites_read_only,
  favourites_notice}`, `FavouritesChanged`, the first `hello`'s notice.
- 05/01: `FolderSource::is_folder` (`Ok(true)` a folder, `Ok(false)` a file or a link, `Err(NotFound)` nothing there,
  any other error "cannot tell"), `FakeFolderSource`'s answer from its tree.
- 06/02: `kept_of`.
- As built: `operations::end` (`crates/engine/src/operations.rs`), `OperationReport::{done, land_on, written_to,
  dry_run}`, `Operation::{Move, Delete, MoveToNewFolder}`, `Operation::kind()` (`Rename`), `Destination::target_of`,
  `ZoneTable::{refresh, zone_at, info, is_ready}`, `refresh_table` (`crates/engine/src/engine.rs`), `Workers::spawn`,
  `spawn_listing`, `finish` (`crates/engine/src/listing.rs`), `ZoneKind::is_on_disk`.

## Files

- `crates/engine/src/navigation/favourites.rs` (`follow`, `look`, `open_failed`), `crates/engine/src/operations.rs`
  (`end` hands the follow over), `crates/engine/src/zones.rs` (`Refreshed.came`), `crates/engine/src/engine.rs` (the
  look at the start and in `refresh_table`), `crates/engine/src/listing.rs` (`finish` gets the folder; a phone's
  `NotFound`).
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` (`core.favourites.removed`).
- `crates/engine/tests/it/favourites.rs`.
- `docs/architecture/README.md`, `docs/restrictions/deletion-safety.md` (a line: favourites are no file; their removal
  touches no folder).

## Produces

```rust
// crates/engine/src/zones.rs, Refreshed
    /// The zones new to the table, and those whose volume's UUID became known: the favourites' look asks of them.
    pub(crate) came: Vec<ZoneId>,

// crates/engine/src/navigation/favourites.rs
/// What an operation's end changes in the list: each folder moved from → to, each folder gone.
pub(crate) struct Followed { moved: Vec<(KeptFolder, KeptFolder)>, gone: Vec<KeptFolder> }
/// Under the state's lock, at an operation's end: what its report says moved or went (below); empty for a dry run,
/// a refused run, a read-only list.
pub(crate) fn followed(state: &State, operation: &Operation, report: &OperationReport) -> Followed;
/// With the lock released: `update` with `moved` then `gone` applied; `removed` names the gone ones. A failed save is
/// silent: the list stays as it was, and the next look removes what is gone.
pub(crate) fn follow(inner: &Inner, followed: Followed);
/// Starts `commander-favourites` for `zones` (all at the start): the favourites it may look at are taken under the
/// lock, each asked `is_folder` with the lock released, and those answered `Err(NotFound)` removed by one `update`.
/// Nothing after shutdown.
pub(crate) fn look(inner: &Arc<Inner>, zones: Option<Vec<ZoneId>>);
/// An open of `folder` on a phone's zone `zone` found nothing: a favourite whose half is exactly there is removed.
pub(crate) fn open_failed(inner: &Inner, zone: &ZoneKey, folder: &Path);
```

**What a report says** (`followed`, kept folders by `kept_of` under the same lock):

| Operation | Moved or gone |
| --- | --- |
| `Move` of kind `Rename`, outcome `Done`, `land_on` set | the item → its folder joined with `land_on` (the name the user typed; a rename's source is not in `done`, gap 07-14) |
| `Move` (any other) | each path of `done` → `Destination::target_of(path)` on the destination whose folder is `written_to` when set (its zone `zone_at(written_to)`), else the destination's |
| `MoveToNewFolder` with `land_on` | each path of `done` → `parent.join(land_on).join(its name)` (gap 07-15) |
| `Delete` (Trash or permanent) | each path of `done` gone |
| a dry run (`report.dry_run`), `Refused`, `Copy`, the others | nothing |

`operations::end` takes `followed` under its lock, before `OperationFinished` is queued; it calls `follow` after the
lock is released and the events are sent, so `FavouritesChanged` comes right after `OperationFinished` (gap 07-13). A
move whose conflict answer renamed the item (keep both, rename the existing) is not carried: its final name is in no
report (the design's risk); the next look removes the favourite if its folder is gone. An item a Keep both answer put
beside the one already there (the operation's own or inside it, Apply to all included) is named by the report's
`kept_both`, as its source path: no favourite at or below it is carried, as the destination's path is the other item;
every other item of `done` is (review of 07/05).

**The look** (`look`):

- **When**: once at the start, after both panels' listings are spawned (all zones); after a `refresh_table` whose
  `came` is not empty (those zones).
- **Which**: every half of every favourite (both levels) whose `location_of` names a zone of the set that is on the
  disk (`is_on_disk`), ready (`is_ready`) and **surely its volume**: the kept folder's UUID equals the zone's, or
  neither has one. A kept folder without a UUID on a zone that now has one, and one with a UUID on a zone whose UUID is
  not known yet, are not looked at (gap 07-2): a look never removes on a guess.
- **How**: `source(key).is_folder(path)` for each, with the lock released, one after the other; only
  `Err(SourceError::NotFound)` (nothing at all at the path) → gone; `Ok(true)`, `Ok(false)` (a link or a file is there:
  the favourite stays, inert) and any other error → kept (ruling C18). A phone's zone is never looked at (seconds per
  look).
- **Then**: one `update` of `gone` for each gone half; `removed` = `core.favourites.removed` with `names`, a list of
  `core.picker.name` texts. Before the first `hello` the notice waits in `favourites_notice` (07/03); after it,
  `FavouritesChanged` carries it.

**A phone's favourite** (`listing.rs`): `spawn_listing` passes its folder to `finish`; after the listing settled, an
`Err(NotFound)` on a zone of kind `Phone` calls `open_failed`, which removes a favourite whose half `same_volume` and
has the same `inner_path` (its folders below too, by `gone`), with the same notice.

| Key | English |
| --- | --- |
| `core.favourites.removed` | Removed from favourites, as the folder is gone: {names} |

## Tests

`crates/engine/tests/it/favourites.rs`, negative:

- `a_favourite_of_another_volume_of_the_same_name_is_kept` (a stick with another UUID at the kept mount point, the
  folder not there: the favourite stays)
- `a_favourite_on_a_volume_not_mounted_is_kept`
- `a_look_that_fails_keeps_the_favourite` (a source whose `is_folder` errs)
- `a_favourite_whose_path_is_a_link_or_a_file_is_kept` (ruling C18)
- `a_favourite_of_a_volume_whose_uuid_is_not_known_yet_is_not_looked_at`
- `a_dry_run_carries_nothing`, `a_refused_move_carries_nothing`, `a_copy_carries_nothing`
- `a_conflicts_rename_is_not_carried` (the known risk, pinned)
- `a_failed_save_of_a_follow_is_silent`
- `a_restore_from_the_trash_does_not_bring_the_favourite_back` (a delete to the fake Trash, the folder put back by
  the test: the list stays without it)

Then the design's names, negative first: `a_favourite_whose_folder_is_gone_is_removed_with_a_notice` (the start's look;
the notice after the first `hello`, once), `a_delete_by_the_app_removes_the_favourite` (Trash and permanent, a folder
above it too).

Positive:

- `a_rename_by_the_app_carries_the_favourite`
- `a_move_by_the_app_carries_the_favourites_below`, `a_move_to_a_typed_destination_carries_it`
- `a_move_into_a_new_folder_carries_it`
- `a_both_panels_favourite_follows_each_half`
- `a_zone_that_comes_is_looked_at` (`FakeZones` gains a stick whose favourite's folder is gone)
- `a_phones_favourite_goes_when_its_open_finds_nothing`

`crates/engine/src/zones.rs`: negative `a_zone_that_stays_has_not_come`; positive
`a_new_zone_and_a_uuid_that_came_in_are_came`.

## Checks

- `cargo nextest run -p commander-engine -p commander-core`
- `npm run test:e2e:core` (goldens unchanged: no sandbox case has favourites yet; 08/01 adds them)
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`

## Docs

- `docs/architecture/README.md`: the thread `commander-favourites`, and that the operations' reports carry the
  favourites. The rest is 08/02's.
- `docs/restrictions/deletion-safety.md`: a favourite is a line of `favourites.json`; the app removes one when its
  folder is gone and never touches the folder for it.

## Commit

`feat(engine): a favourite follows its folder`

## Pre-flight

- A favourite is removed only when its volume is surely the one kept (both UUIDs equal, or neither has one) and nothing
  at all is at its path (rulings C17, C18); a UUID that comes in later puts its zone in `Refreshed.came`, so the look
  runs again for it.
- The follow-up of an operation is computed under the lock and saved through 07/03's one-at-a-time `update`
  (`Inner.favourites_updates`) after it; `FavouritesChanged` comes right after `OperationFinished` (ruling C19). A
  rename follows by its `land_on`.
- The look and the follow write `favourites.json` alone and touch no folder (rule 1; decision 10 is the user's word for
  removing a favourite whose folder is gone). The look's body is inside `catch_unwind(AssertUnwindSafe(..))`; it looks
  nothing up after shutdown.
