# 022/03/03 — The limit of a listing

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-14 · **Modules:** core, engine, system, mtp, testing,
e2e, app, ui, docs

A listing of a network volume that gives nothing for five seconds is refused: the volume is `NotAnswering`, its tab says
so, a panel that shows it keeps its rows marked as not current, and no operation begins there. When it answers again the
panel is listed again by itself. The design: [`../00-design.md`](../00-design.md), "The core: disks" (`ZoneState`), "The
zones of the disk" (`LimitedSource`), "The engine" ("Refused when accepted", "The last listing"), "The IPC and the UI"
("A stale panel"); decision 2; agent's calls 11 and 15.

**After this step** a share that went away never holds a panel on its own tab longer than five seconds. One reached by a
path of the startup disk's zone (`/Volumes/SHARE`, a link) has no limit:
[a known issue](../../../known-issues/system-dead-share-through-the-startup-disk.md).

## Consumes

- 03/01: the worker. 03/02: `Told`, the wiring of `LocalZones`. 02/02: `VolumeInfo.kind`, `refused_by_zones`.
- As built: `FolderSource`, `ListingSink`, `LocalFolderSource`, `end_listing`, `prepare_listing`, `list_again`,
  `Arrival`, `Panel::{abandon, failed, listed, begin}`, `SourceError::is_of_the_source` (ends a walk), `Gate`.

## Files

- `crates/core/src/`: `zone.rs`, `source.rs`, `panel.rs`, `texts.rs`; `locales/en.json`.
- `crates/mtp/src/files.rs`: its match of every `SourceError` (a phone never gives the new one; it goes with `Failed`).
- `crates/system/src/slow_source.rs` (new), `local_source.rs`, `local_zones.rs`, `lib.rs`.
- `crates/engine/src/`: `listing.rs`, `panels.rs`, `state.rs`, `engine.rs`, `operations.rs`.
- `crates/testing/src/fake_zones.rs` (`set_state`); `app/tauri/src/compose.rs` (`Host.slow`), its tests' hosts, and the
  hosts of `crates/e2e`.
- `app/ui/src/`: `ipc/bindings.generated.ts` (by its command), `logic/models.ts`, `logic/use-panel.ts`,
  `kit/contract.ts`, `themes/modern/{panel,status-bar}.tsx`, `modern.css`, `test/plain-kit/index.tsx`,
  `test/fixtures.ts`, `locales/en.json`; `app/ui/e2e/fixtures/{browse,demo}.ts`.

**It lands as two commits, each a task of its own:**

| Part | What | Files |
| --- | --- | --- |
| **A** | the two new states, `LimitedSource`, `Pages`, the refusal in `refused_by_zones`; a panel keeps its rows and says why, as for any failed open | `core`: `zone.rs`, `source.rs`, `texts.rs`, `en.json`; `mtp`; `system`; `engine/src/operations.rs`; `testing`; `app/tauri`; the hosts of `crates/e2e` |
| **B** | `stale`, `Missed`, `Arrival::AnswersAgain`, the listing again, the IPC and the UI | `core/src/panel.rs`; `engine/src/{listing,panels,state,engine}.rs`; `app/ui` with the bindings and the fixtures |

Tests of A: those of `slow_source.rs`, `local_source.rs`, `local_zones.rs`, and of `slow_volumes.rs`
`an_operation_on_a_silent_volume_is_refused_also_a_copy_from_it`, `a_run_under_way_goes_on`,
`shutdown_does_not_wait_for_a_silent_volume`. All others are B's.

## Produces

```rust
// crates/core/src
pub enum ZoneState { /* as today, then: */ /// A network volume that did not answer.
    NotAnswering }                                   // refusal(): SourceError::NotAnswering
pub enum SourceError { /* as today, then: */ /// The volume did not answer within the limit.
    NotAnswering }                                   // "not-answering", core.source.not-answering, is_of_the_source
pub struct PanelView { /* as today, then: */ /// The rows may be out of date: the zone does not answer.
    pub stale: bool }

// crates/system/src/slow_source.rs
/// How long a slow volume is waited for; given by the app: 5 s.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlowLimits { /// A listing of a network volume without an entry read or an end.
    pub listing: Duration }
/// A source whose listings run on a thread of their own and are refused when nothing comes within the limit.
pub(crate) struct LimitedSource { inner: Arc<dyn FolderSource>, answers: Arc<Answers>, limit: Duration }
/// Whether one mount answers; kept by `LocalZones` by key and epoch, as `source` is asked for anew by each listing.
pub(crate) struct Answers { heard: Mutex<Heard>, told: Told }
impl Answers { pub(crate) fn state(&self) -> ZoneState; }

// crates/system/src/local_source.rs
/// The folder's entries in pages of `size`; `strict`: an entry that fails by anything but "gone" or "not allowed"
/// ends it.
pub(crate) struct Pages { pub(crate) size: usize, pub(crate) strict: bool }

// crates/system/src/local_zones.rs
impl LocalZones { pub fn new(disks: Arc<dyn Disks>, probe: Arc<dyn SpaceProbe>, limits: SlowLimits) -> Self; }

// crates/engine
pub(crate) enum Arrival { /* as today, then: */ /// The zone answers again: as `Refreshed`, all that is selected kept.
    AnswersAgain }
// Panel: `missed: Option<Missed>`, set by a listing of the zone it shows that ended `NotAnswering`.
pub(crate) enum Missed { /// Listed again when the zone answers.
    Waits, /// That listing was not answered either: the next one is the user's.
    GaveUp }
```

| Key | English |
| --- | --- |
| `core.source.not-answering` | This disk does not answer. What you see may be out of date. |
| `ui.panel.not-current` | Not current |

**`LimitedSource::list`.** Only `VolumeKind::Network` has it (a disk on a cable may sleep ten seconds). The caller waits
on a channel in slices of at most 50 ms and looks at its token between two; the thread `commander-slow-listing` lists
with a token of its own, in pages of 32.

1. A listing of this mount, also a cancelled one, is over its limit and has not come back → the mount is silent (told
   when that is new), `NotAnswering` at once, no thread.
2. An entry read: the limit begins anew, its page full or not (`ListingSink::entry_read`). A page: handed on. The end:
   its result.
3. The caller's token: the thread's token is cancelled, `Cancelled`. The thread is not over its limit yet, so another
   listing may begin; from the moment it is, rule 1 holds for it too.
4. Nothing within the limit → under the lock: has the thread ended meanwhile, its result is taken; else it is **given
   up**, the mount is silent, the watcher is told, `NotAnswering`.
5. A given-up thread, or a cancelled one that made the mount silent, that reads an entry or brings an end: the mount
   answers again, the watcher is told, and the thread is cancelled; its entries are dropped, as they belong to a moment
   that is over. `Ok`, `NotFound`, `NotAFolder` and `PermissionDenied` are answers; `Failed`, a panic and `Cancelled`
   (it may have looked at its token alone) are none, and leave the mount silent with no thread in it, so the next
   listing asks it anew.
6. Any later listing that is answered makes it `Ready`.

**A network folder read in part is no listing.** Today an entry that fails is left out, also when the disk stopped
answering in the middle, and the panel would show a part as the whole. `Pages { strict: true }` ends with the error; the
disks on a cable keep today's rule for an entry. **A change of behaviour on every disk**: an error of the folder's own
read ends the listing (`Failed`, or what the error says), where today it is swallowed and the part is shown as the
whole. A walk of sizes counts such a folder as one it could not read. An entry that is gone, or that the user may not
look at, is left out on both: the disk answered. When one was gone, the folder is looked at once more at the end, on
every disk: gone, or another at its path, the listing fails.

**The engine.**

- `stale` is: the panel has rows, and its zone is `NotAnswering` in the table or `missed` is set. The second is needed
  as the panel is told before the worker looks.
- `end_listing` with `NotAnswering`, when the zone shown is the one that failed: `missed` is `Waits`, or `GaveUp` when
  the listing was `AnswersAgain`. Only a listing of the folder shown that succeeds, or another open of the user's that
  ends, takes it away or sets it anew. A panel that shows
  another zone has none: its open failed, as today.
- The look at the zones (`refresh_table`), for each panel whose zone is `Ready`: `missed` is `Waits`, or there is none
  and the zone was `NotAnswering` in the table before; never with `GaveUp` → it is listed again, `AnswersAgain`; not
  while the user opens another folder. This is asked of the state, not of a change seen: the volume may answer before
  the failed listing reached its panel, and no look would ever see it silent.
- So a volume that always answers a little too late is asked again **once**, not for ever.
- `refused_by_zones`: an operation with any zone, also one it only reads, that is `NotAnswering` is refused with
  `core.source.not-answering`. It is looked at before read only (02/02). Phones keep their own words from their
  executor.
- A run under way goes on: only a listing marks the volume, and a run is never cancelled for it.

**The UI.** `PanelModel.stale`; `StatusBarProps` gains `stale`. Both kits write `ui.panel.not-current` before the
status, in an element of its own, and the modern kit mutes the rows (`data-stale` on the panel, the text token of
secondary text). The tab has its mark and its notice by `ZoneView.notice`, with no change.

## Concurrency: what the tests must prove

| Risk | Rule | Test |
| --- | --- | --- |
| the thread ends in the instant its waiter gives up: the volume stays silent for ever | one lock decides: ended first, or given up first | `a_listing_that_ended_as_it_was_given_up_is_taken` (over `Heard`, both orders) |
| a thread that never returns, and one more at each try | rule 1 | `a_silent_volume_refuses_at_once_and_starts_no_thread` |
| quick cancels pile up threads on a dead volume | rule 3 | `a_cancelled_listing_over_its_limit_refuses_the_next` |
| a stale result applied late | the entries of a given-up listing are never shown | `a_late_listing_gives_the_volume_back_and_no_rows` |
| a late answer of an earlier mount | `Answers` is the mount's: the thread holds the old one | `an_answer_of_an_earlier_mount_does_not_change_the_new_one` |
| the answer comes before the failed panel is stored: a wake lost | `missed` is looked at at every look, and each listing's end wakes one | `a_volume_that_answers_before_its_panel_failed_is_listed_again` |
| an endless turn of late answers | `GaveUp` | `a_panel_not_answered_twice_waits_for_the_user` |
| shutdown while a listing hangs | the waiter hears the token; the thread is left | `shutdown_does_not_wait_for_a_silent_volume` |
| lock order | `told` after the lock of `Answers` is free; the limit is never waited for under a lock | `the_watcher_may_list_the_zones` |

## Tests

`crates/system/src/slow_source.rs`: the first five rows and the last of the table, over `FakeFolderSource::held` with a
limit of `Duration::ZERO`, and, negative: `a_silent_listing_is_not_answering`, `a_panic_is_a_failed_listing`,
`a_cancel_ends_a_listing_that_hangs`, `a_late_failure_leaves_it_silent_and_asks_anew`; positive, with `Duration::MAX`:
`a_listing_in_pages_comes_whole_and_in_order`, `a_later_listing_makes_it_ready`, `a_page_begins_the_limit_anew` (the
pure function of what is left, with made-up instants).

`crates/system/src/local_source.rs`, negative: `a_strict_listing_ends_at_an_entry_the_disk_could_not_read`,
`a_strict_listing_leaves_out_an_entry_that_is_gone`, `an_error_of_the_folders_own_read_ends_the_listing` (pure, over
made-up results). `crates/system/src/local_zones.rs`, negative: `a_disk_on_a_cable_has_no_limit`; positive:
`a_silent_network_volume_is_not_answering_in_the_list`.

`crates/engine/tests/it/slow_volumes.rs` (new; `FakeZones::set_state` and a source that answers what the test says, so
no limit is in play), negative: `a_panel_keeps_its_rows_and_says_they_are_not_current`,
`a_panel_without_rows_is_failed_and_not_stale`, `an_operation_on_a_silent_volume_is_refused_also_a_copy_from_it`,
`a_panel_on_another_zone_is_not_stale`, and the table's rows of the engine; positive:
`a_volume_that_answers_again_lists_its_panels_with_the_selection_kept`,
`a_folder_the_user_is_opening_is_not_dropped_when_the_volume_answers`, `a_run_under_way_goes_on`.

`app/ui`: `use-panel.test.tsx`, negative: `a panel whose zone answers is current`; `panel.test.tsx`: `a stale panel says
so before its status and not by colour alone`; `kit-swap.test.tsx`: `both kits say that a panel is not current`.
Screenshot `panel-stale.png`.

## Checks

- `cargo nextest run -p commander-core -p commander-system -p commander-engine -p commander-mtp -p commander-testing
  -p commander-app`
- `cargo nextest run -p commander-system -p commander-engine --stress-count 20 slow`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then without the variable
- `npm run test:e2e:core` (no golden changes), `npm run test:ui`, `npm run test:e2e:ui`, `npm run lint`, `npx knip`

## Docs

`docs/architecture/README.md`: "Zones" (the limit, `NotAnswering`, `stale`, the listing again), the threads.
`docs/testing.md`: a slow volume in the tests, the two limits of a host.

## Commit

Part A: `feat(system): a listing of a network volume has a limit`. Part B:
`feat(engine): a panel that is not current says so`.

## Pre-flight

- **The limit of the hosts**: `Host.slow` is 5 s in `Host::system`; the test hosts of `app/tauri` and every host of
  `crates/e2e`, the sandbox cases' too, have `SlowLimits { listing: Duration::MAX }`. Case p8 of 06/01 opens a network
  disk that answers: with zero its golden would be a race. The waiter's slices stay 50 ms, and an instant that cannot be
  reckoned with `Duration::MAX` is "no end".
- `thread commander-slow-listing` runs the source under `catch_unwind`; a panic is `Failed` and no answer.
- Part A has no `missed`: between the parts a panel of a silent volume is refreshed by the user alone.
- No golden holds a panel's view as a whole, so `stale` changes none; should one differ, its diff is read and named. The
  tests of `crates/core/src/{command,panel}.rs` write a `PanelView` whole and gain the field.

## Notes from the implementation

Part A:

- A thread and its waiter decide everything in `Heard`, under one lock; pages and the end are sent under it. A given-up
  listing has no mark of its own: it is one that nobody waits for and that is over its limit, as a cancelled one becomes.
- A given-up thread is not cancelled before it brings something: it could not say then whether the volume answers.
- A listing that was begun before the volume fell silent and brings a page after it makes the volume `Ready`, though
  another thread may still hang; the next listing is then refused by rule 1 and the volume is silent again. Each turn
  needs a listing, so it ends.
- An error of a source that is none of rule 5's (`Gone`, a `Cancelled` nobody asked for) is no answer, as `Failed`.
- `crates/mtp/src/files.rs` needed no change (its last arm has every other error); `zones/keeper.rs` matches every
  `ZoneState` and gained the new one.
- `FakeZones::set_state` calls the watcher, as the zones of the disk do.
- `an_answer_of_an_earlier_mount_does_not_change_the_new_one` stands in `local_zones.rs`, which keeps the mounts apart.
- An open breakdown of a volume that falls silent ends as it is, as a phone's does (`breakdown::zones_changed`).

Part B:

- `stale` is read from the panel alone: a listing is in and `missed` is set. A look that finds the zone `NotAnswering`
  sets `missed` under the lock that takes the table, so the state of the zone needs no second look in the view, and a
  folder just listed is not marked until the next look. An empty folder is stale too: "This folder is empty" may be out
  of date as rows may.
- That look also keeps what "the zone was `NotAnswering` in the table before" would lose: the volume answers while the
  user opens another folder, and that open fails.
- `AnswersAgain` that fails with any error is `GaveUp`, not only with `NotAnswering`: a folder that is gone by then would
  be asked for at every look. A panel without rows is made anew by a listing, so it is `GaveUp` from its beginning.
- A failed open of the user's, in the zone shown, puts `Waits` back whatever its error; one of another zone changes
  nothing.
- A panel is not listed again while any listing of it is under way, not only the user's: else each look would begin the
  listing again anew.
- A name a failed listing was to land on is forgotten when the user moves the cursor, or the listing again would take
  the cursor from where it was put.
- Operations are refused by the state of the zone alone. In a panel that gave up, on a volume that is `Ready` again, they
  are accepted, as on any rows read some time ago: the executor looks at each item anew.
- A folder listed again, by itself or after a run, keeps the window of rows it sent: the core moved it to the cursor, and
  a scrolled list was blank until it was scrolled. The modern kit also asks again for a range whose rows went.
- The last part of a stale panel's path lists it again in place (`Arrival::AskedAgain`). When that fails `missed` stays as
  it was, so it never gives the one try back. It does nothing while the panel is being listed.
- The counted sizes of the folders stay by name when a panel is listed again for its zone, not after a run.
- A run's refresh that is not answered is made up for when the zone answers: the cursor lands on the run's item, and the
  whole selection stays, as what the run finished is not kept so long.

After the review of part A (rulings C28 to C30):

- The limit counts from the last entry read, not the last page: on a slow link 32 entries, each a question of its own, may
  need more than 5 s. The thread says each under the lock of `Heard`, as it does a page, so no second clock is needed.
- A folder renamed while it is read is listed whole: the system looks at its entries by the open folder, not by path. One
  that is removed loses its entries first, and is what the last look finds.
