# 022/03/02 — The space beside it

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-14 · **Modules:** core, engine, system, testing, e2e,
docs

The space of a volume is read on a thread of its own, so neither the list nor a panel ever waits for it. A volume that
does not answer keeps its last space. The engine asks for it anew after a listing, while an operation writes and at its
end. The design: [`../00-design.md`](../00-design.md), "The zones of the disk" ("The space"), "The engine" ("The space
again"), "Limits"; agent's calls 3 and 15.

**After this step** `LocalZones::list` and `source` never wait for a disk, and the free space goes down while a copy
runs.

## Consumes

- 03/01: the worker, `ZoneWakes`. 02/01: `LocalZones::new(disks, probe)`, `ZoneInfo.epoch`, `FakeDisks`, `FakeSpace`.
- 02/03: `SystemSpace` with the available capacity.
- As built: `Throttle` (one progress a second by the injected clock), `destination_zone`, `ZonePlaces`, `Gate`,
  `is_only_space` of the sandboxes' runner.

## Files

- `crates/core/src/zone.rs` (`look_again`), `joined_zones.rs`.
- `crates/system/src/spaces.rs` (new), `local_zones.rs`, `lib.rs`.
- `crates/engine/src/listing.rs`, `operations.rs`.
- `crates/testing/src/fake_space.rs` (`held`), `fake_zones.rs` (`looks`).
- `crates/e2e/tests/it/support/mod.rs` (`settle_with_space`), `browse.rs`, `sandboxes/run.rs`, `phones/support.rs`.

## Produces

```rust
// crates/core/src/zone.rs, in Zones
/// Asks for the space of `zone` anew and comes back at once; the watcher is called when it changed.
fn look_again(&self, zone: &ZoneKey) { let _ = zone; }
// JoinedZones hands it to the part whose source the zone has, as `files`.

// crates/system/src/spaces.rs
/// The last space of each volume, read on threads of its own. One entry a mount: the key and the epoch.
pub(crate) struct Spaces { probe: Arc<dyn SpaceProbe>, known: Mutex<BTreeMap<ZoneKey, Known>>, told: Told }
struct Known { epoch: u64, root: PathBuf, space: Option<Space>, under_way: bool, again: bool }
impl Spaces {
    pub(crate) fn new(probe: Arc<dyn SpaceProbe>, told: Told) -> Arc<Self>;
    /// The last space of each of `mounted`, in order. One not seen before has none yet and its reading begins; one that
    /// is not among them, or has another epoch, is forgotten.
    pub(crate) fn of(self: &Arc<Self>, mounted: &[Mounted<'_>]) -> Vec<Option<Space>>;
    /// Reads it again; when a reading is under way, once more after it.
    pub(crate) fn look_again(self: &Arc<Self>, zone: &ZoneKey);
}
pub(crate) struct Mounted<'a> { pub(crate) key: ZoneKey, pub(crate) epoch: u64, pub(crate) root: &'a Path }
/// The watcher of the zones, shared by what may change them; called with no lock held.
#[derive(Clone, Default)]
pub(crate) struct Told(Arc<Mutex<Option<Arc<dyn Fn() + Send + Sync>>>>);

// crates/testing
impl FakeSpace { /// The answers under `prefix` wait at the gate.
    pub fn held(self, prefix: &Path) -> (Self, Arc<Gate>);
    pub fn set(&self, prefix: &Path, space: Option<Space>); }
impl FakeZones { /// The zones `look_again` was asked for, in order.
    pub fn looks(&self) -> Vec<ZoneKey>; }
```

**One thread, no waiter.** A reading is the thread `commander-space`: it asks the probe, takes the lock, and when its
key still has its epoch keeps the answer and, if it differs, tells. Nobody waits for the answer, so it has no limit: the
last space stays from the first moment, and a late answer is taken when it comes. A dead volume costs one thread a
mount.

- `again`: what is asked during a reading is not lost, or the last look of a copy would show the space from before its
  last file. Many askings are one reading more.
- `None` after `Some`: a probe that could not read keeps the last space.
- A thread that cannot start, or a probe that panics, ends the reading: a drop guard takes `under_way` away.
- The thread holds the probe and a `Weak<Spaces>`.

**The engine asks**: after each listing that ended, for its zone (`finish`, after the wake, with no lock held); with
each progress `Throttle` sends in the phase `Acting`, for the destination's zone (so at most once a second by the
clock); at the end of a run, for every zone it names, as no panel may show them. A zone off the disk: the default does
nothing, and a phone's storage is read by its listings as today.

**The first space** comes a moment after the zone: the start sends `ZonesChanged` once more with it.

## Concurrency: what the tests must prove

| Risk | Rule | Test |
| --- | --- | --- |
| a stale result applied late: the answer of a stick pulled since, for the one now at its path | the epoch is compared under the lock | `an_answer_for_an_earlier_mount_is_dropped` |
| an asking lost during a reading | `again` | `what_is_asked_during_a_reading_is_read_after_it` |
| a thread that never returns, and one more at each listing | `under_way` | `a_volume_that_hangs_has_one_thread` (the probe's calls are counted) |
| a dead volume delays another | one thread a mount | `the_space_of_one_comes_while_another_hangs` |
| lock order: the watcher is called under the spaces' lock | `Told` clones the watcher out of its own lock, after the spaces' is free | `the_watcher_may_list_the_zones` |
| `LocalZones` dropped while a reading hangs | a `Weak`, and nothing is joined | `the_zones_are_dropped_while_a_reading_hangs` |
| an endless turn: a look, a change, a look | `look_again` is asked by listings and runs, never by a look at the zones | `a_changed_space_asks_for_no_other` |

## Tests

`crates/system/src/spaces.rs` has the table's tests as its negative ones, and `an_unreadable_space_keeps_the_last_one`,
`a_probe_that_panics_can_be_asked_again`, `the_same_space_is_not_told`; positive: `the_first_list_begins_the_reading`,
`a_changed_space_is_told_and_listed`. `crates/system/src/local_zones.rs`, negative:
`the_list_comes_while_every_space_hangs`.

`crates/core/src/joined_zones.rs`, negative: `a_zone_nobody_lists_is_asked_of_nobody`; positive:
`the_space_is_asked_of_the_part_that_has_the_zone`.

`crates/engine/src/operations.rs`, negative: `a_planning_run_asks_for_no_space`, `progress_within_a_second_asks_once`;
positive: `a_copy_asks_for_the_space_of_its_destination`, `the_end_of_a_run_asks_for_every_zone_it_named`.
`crates/engine/src/listing.rs`, positive: `a_listing_asks_for_the_space_of_its_zone`.

`crates/e2e`: `settle_with_space` is `settle`, then waits for the events until every zone on the disk has its space,
then `settle` again; used wherever `LocalZones` is composed. A space that comes later is constant there, so it changes
no golden; the runner's `is_only_space` stays the second guard.

## Checks

- `cargo nextest run -p commander-core -p commander-system -p commander-engine -p commander-testing -p commander-app`
- `cargo nextest run -p commander-system --stress-count 20 spaces`
- `npm run test:e2e:core`, `git diff --stat -- fixtures`: empty; `npm run lint:rust`

## Docs

- `docs/known-issues/engine-zones-list-delays-listings.md`: `fixed` by this step, moved to `fixed/` with its row and
  links.
- `docs/architecture/README.md`: "Zones" (the space, when it is asked), the threads.
- `docs/testing.md`: `FakeSpace::held`, `settle_with_space`.

## Commit

`feat(system): the space of a volume is read beside the list`

## Pre-flight

- `settle_with_space` waits for the space of each zone that is mounted and has a probe's answer: 05/04 lists zones that
  never have one, so it must ask `volume` and the fake, not "every zone".

## Notes from the implementation

- A run that changed nothing (refused, or cancelled before it acted) asks for no space at its end, as it lists no panel
  again.
- A probe that panics loses what was asked during that reading too; the next listing asks again.
- Of two mounts with one key (two paths that differ only in bytes that are not valid UTF-8) the first is the key's: else
  each list would forget the other one and begin a reading, without an end.
- `Spaces::of` is for one thread at a time, as the engine lists the zones.
- `ZonePlaces::values` is new in the core, for the end of a run.
- `settle_with_space` asks every zone on the disk: none is listed that is not mounted, and its probe answers for every
  path. 05/04 leaves out those that are not mounted.
