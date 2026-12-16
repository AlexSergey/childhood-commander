# 022/05/02 — The engine

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-14 · **Modules:** core, system, engine, operations,
testing, e2e, app, ui, docs

`act_on_zone`: accepted or refused at once, then our own readers let go of the disk and a worker asks macOS. An
operation on the disk refuses it, also one that waits for its answer and one whose folder was typed in the question. The
whole way through the IPC is in this step; what a person presses comes with 05/03. The design:
[`../00-design.md`](../00-design.md), "The engine" ("Acts", "A folder typed in the question"), "The IPC and the UI",
"Limits", "Dictionary keys"; agent's calls 2 and 10.

## Consumes

- 05/01: `DiskError::text`, `core.error.zone-act-not-offered`, `GuardedDisks` in the app, the acts of `FakeDisks`.
- 02/01: `LocalZones` over `Disks` and how it makes a zone's key, `ZoneInfo.epoch`. 02/02: `ZoneInfo.volume`
  (`VolumeInfo { kind, read_only, device, acts }`), `VolumeView`, `refused_by_zones` (`operations.rs`).
- 03/01: `Inner.zone_wakes`, `ZoneWakes::wake`, `look_at_zones`, `Workers`. 03/03: `refused_by_zones` by a zone's state.
- As built: `ZoneTable` (`crates/engine/src/zones.rs`); `State`, `Inner`, `Workers::spawn`; `finish`, `end_listing`,
  `prepare_listing`, `prepare_refresh`, `Refresh`, `Keep` (`listing.rs`); `cancel_sizings`, `sort_by_size`
  (`sizes.rs`); `breakdown::zones_changed`; `ListRead`, `State.list_reads`, `State.list_results` (`lists.rs`);
  `RunningOperation`, `zones_gone`, `Throttle`, `destination_zone`, `share_paths` (`operations.rs`); `Run::tell` of both
  executors (`crates/operations/src/executor.rs`, `zones/run.rs`); `JoinedZones`.

## Files

- `crates/core/src/zone.rs` — `Zones::act`; `joined_zones.rs` — hands it on; `disks.rs` — the derives of `ZoneAct`;
  `source.rs` — `SourceError::Leaving`; `error.rs` — two refusals; `event.rs` — `ZoneActFailed`; `operation.rs` —
  `OperationProgress.written_to`; `texts.rs`, `locales/en.json`.
- `crates/system/src/local_zones.rs` — `act`. `crates/mtp/src/files.rs` — its match of every `SourceError` (with
  `Failed`).
- `crates/engine/src/zone_acts.rs`, `readers.rs` (new), each with its tests; `zones.rs`, `state.rs`, `engine.rs`,
  `lib.rs`, `listing.rs`, `sizes.rs`, `breakdown.rs`, `lists.rs`, `actions.rs`, `programs.rs`, `operations.rs`;
  `crates/engine/tests/it/zone_acts.rs` (new), `main.rs`.
- `crates/operations/src/executor.rs`, `zones/run.rs` — the new field in `tell`.
- Every other place that writes an `OperationProgress` whole (`written_to: None`):
  `crates/core/src/{event,operation}.rs`, `crates/testing/src/recording_operations.rs`,
  `crates/engine/src/operations.rs`, `crates/engine/tests/it/questions.rs`,
  `crates/operations/tests/it/zones/parity/facts.rs`,
  `crates/e2e/tests/it/{lines/mod.rs,sandboxes.rs,sandboxes/run.rs}`.
- `crates/testing/src/fake_zones.rs` — the acts.
- `app/tauri/src/commands.rs`, `lib.rs`, `build.rs`, `capabilities/default.json`, `tests/bindings.rs`.
- `app/ui/src/ipc/{bindings.generated.ts (generated),commands.ts,index.ts,index.test.ts}`,
  `app/ui/src/state/{reduce.ts,reduce.test.ts}`, `app/ui/src/test/fixtures.ts`.
- `crates/e2e/tests/it/lines/mod.rs` — the line of the event.
- `docs/architecture/README.md`, `docs/restrictions/deletion-safety.md`.

## Produces

### The core

```rust
// crates/core/src/disks.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum ZoneAct { Eject, Unmount, Mount }

// crates/core/src/zone.rs, trait Zones
/// Ejects, unmounts or mounts `zone`; waits for the system's answer, hears `cancel`, never forces.
fn act(&self, zone: &ZoneKey, act: ZoneAct, cancel: &CancelToken) -> Result<(), DiskError> {
    let _ = (zone, act, cancel);
    Err(DiskError::Unsupported)
}

// crates/core/src/source.rs: `leaving`, `is_of_the_source` true
/// The disk is being ejected or unmounted.
Leaving,

// crates/core/src/error.rs: `zone-act-not-offered`, `zone-in-use`, both in `CODES`
/// The act is not one the zone offers.
ZoneActNotOffered { zone: String, act: ZoneAct },
/// An operation uses the disk; its title.
ZoneInUse { zone: String, operation: Text },

// crates/core/src/event.rs
/// A zone was not ejected, unmounted or mounted.
#[serde(rename_all = "camelCase")]
ZoneActFailed { zone: ZoneId, reason: Text },

// crates/core/src/operation.rs, OperationProgress
/// The folder the user typed in the question, once it is answered; never sent.
#[serde(skip)] #[ts(skip)]
pub written_to: Option<PathBuf>,
```

| Key | English | Arguments |
| --- | --- | --- |
| `core.source.leaving` | This disk is being ejected. | — |
| `core.error.zone-in-use` | “{zone}” is in use: {operation}. Wait for its end or cancel it. | `operation`: `TextArg::List` of the title, as `key-taken` words a command |

The event on the wire: `{ "type": "zone-act-failed", "zone": 4, "reason": { "key": "core.disk.in-use", "args": … } }`.

`JoinedZones::act` asks the first part whose `list()` holds the key, and no other; `DiskError::Gone` when none does.
`LocalZones::act` finds the disk whose zone has the key by the one function that makes the keys, and calls
`Disks::act` with its `DiskId`, no lock held; `Gone` when there is none. `PhoneZones` keeps the default.

### The zones that are leaving

```rust
// crates/engine/src/zones.rs
/// What is being done to a zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Doing { /// The system was asked or will be.
    Now(ZoneAct), /// It said yes; the next look at the zones shows it.
    Done(ZoneAct) }
impl ZoneTable {                                              // gains `doing: BTreeMap<ZoneId, Doing>`
    /// The zones `act` on `zone` takes: an eject every zone of its `device`, the others `zone` alone.
    pub(crate) fn taken_by(&self, zone: ZoneId, act: ZoneAct) -> Vec<ZoneId>;
    pub(crate) fn begin_act(&mut self, zones: &[ZoneId], act: ZoneAct);
    pub(crate) fn act_failed(&mut self, zones: &[ZoneId]);
    pub(crate) fn act_done(&mut self, zones: &[ZoneId]);
    pub(crate) fn is_acted_on(&self, zone: ZoneId) -> bool;
    /// Why nothing of the zone may be opened or read, whatever its source would say: `Leaving` from an eject's or an
    /// unmount's start until the zone is gone or the act failed.
    pub(crate) fn closed(&self, zone: ZoneId) -> Option<SourceError>;
    /// The mounted zone of the disk whose root is the longest above `path`. A zone without a root is never it.
    pub(crate) fn zone_at(&self, path: &Path) -> Option<ZoneId>;
}
```

- `views` gives the notice of `closed` before the one of the zone's state; `is_ready` is false for a closed zone.
- `refresh` forgets the mark of a zone that is gone and every `Done`: after a success the tab keeps its notice until the
  zones are read again, which the act's end asks for, so it never looks usable in between.
- `Path::starts_with("")` is true of every path, so `zone_at` leaves out an empty root by name.

**Nothing begins on a closed zone**: `prepare_listing` (an open, a navigation, a refresh), `start_action`,
`start_user_command` (for each zone it uses) and `breakdown::request` answer
`CommandError::Source(SourceError::Leaving)`; `prepare_sizing` and `count_entries` start nothing; `load_list` says
`core.panel.list.unreadable`; `request` ends the operation `Refused` with the closed zone's text, in `refused_by_zones`,
for every zone it names. **Its order is: closed, then not answering (03/03), then read only (02/02)**, each over all the
zones before the next. A listing that the engine asks for itself (after a run, after an answer of 03/03) on a closed
zone is not begun, and says nothing.

### The act

```rust
// crates/engine/src/engine.rs
/// Ejects, unmounts or mounts `zone`: refused at once, or accepted; what the system refuses comes as `ZoneActFailed`,
/// a success as the change of the zones. An operation on the disk refuses it and goes on. Nothing after shutdown.
pub fn act_on_zone(&self, zone: ZoneId, act: ZoneAct) -> Result<(), CommandError>;

// crates/engine/src/readers.rs
/// The engine's threads that read a zone now.
#[derive(Debug, Default)]
pub(crate) struct Readers { /* zones: Mutex<BTreeMap<ZoneKey, usize>>, left: Condvar; shared with each Reading */ }
impl Readers {
    pub(crate) fn enter(&self, zone: &ZoneKey) -> Reading;
    /// Waits until nobody reads `zones`, at most `limit`; whether nobody does.
    pub(crate) fn wait(&self, zones: &[ZoneKey], limit: Duration) -> bool;
}
/// One thread's reading; dropping it, also by a panic, leaves.
pub(crate) struct Reading { /* … */ }
```

`act_on_zone`, under the lock, the first line that holds:

| Case | Answer |
| --- | --- |
| the engine is shut down | `Ok`, nothing |
| the zone is unknown | `UnknownZone` |
| something is being done to the zone already: the same act, or an unmount during an eject | `Ok`, nothing more |
| something else is being done to the zone, or to another zone of `taken_by` | `DiskBusy` with the busy zone's name |
| the act is not in `volume.acts` | `ZoneActNotOffered` |
| the running operation, also one that waits for an answer, has a zone of `taken_by` | `ZoneInUse` with its title |
| else | accepted |

**Accepted**, under the same lock, for an eject and an unmount: `begin_act` on `taken_by`; `ZonesChanged` queued; then
all of ours on those zones is let go:

- **A listing** (the panel's folder or the one it is opening is there): its token is cancelled and a fresh one takes its
  place in `State.listings`. Once the lock is free, `finish` is called with the fresh token and
  `Err(SourceError::Leaving)`: the panel that was opening a folder shows its old one and says why (`OpenFailed`), one
  that had nothing to show is `Failed`, and the sort by size is made as for any failed open. A folder that the user
  opens elsewhere meanwhile cancels the fresh token, so it wins.
- **Sizings and counts** of a panel that shows one of them: as `Engine::cancel_sizing` ends them, its sort included.
- **The breakdown**: `breakdown::zones_changed`, which asks `is_ready`.
- **A list read** whose folder is there: cancelled and dropped, with a result that waits; the panel stops saying that it
  reads, and says `core.panel.list.unreadable`.
- A module's action and a user's program are **not** cancelled: the first reads for a moment and may wait for an answer,
  the second is the user's. Whatever they hold open, macOS refuses for.

A mount lets go of nothing and closes nothing: only its mark is set.

**The worker** `commander-zone-act`, started through `Workers::spawn`: 1 `Readers::wait` on the keys of the zones, at
most `Limits.readers`, whatever it answers · 2 `Zones::act` with the act's token, under `catch_unwind` · 3 under the
lock, unless the engine is shut down:

- a success: `act_done`, then `zone_wakes.wake()`. No event of its own: the zones tell it, and the panels go
  home as for any zone that went.
- a failure: `act_failed`, `ZonesChanged`, `ZoneActFailed { zone, reason: error.text(name, act) }` (a panic:
  `core.error.internal`), and each panel that shows a folder of those zones is listed again, its selection and its
  cursor kept (`prepare_refresh` with `Keep::AllBut(Vec::new())`).

A worker that cannot start is such a failure at once, with `core.error.internal`.

- **Every reading thread enters before it looks at its token, and reads only when the token is not set**: the listing,
  the sizing, the count, the breakdown's walk and the list read (which keeps its zone's key for it). The act sets the
  tokens before it waits, so a thread that enters late sees its own set and reads nothing. No `Reading` is held while a
  thread waits for the engine's lock or publishes.
- `Inner.limits: Limits { shutdown: Duration, readers: Duration }` (crate-private) in place of `shutdown_limit`: 5 s and
  2 s; the tests give them.
- `State.zone_acts: Vec<CancelToken>`: the running acts' tokens, set at shutdown, each taken out at its end.
- **Lock order**: the engine's lock is never held while `Readers` is waited for or `Zones::act` runs; `Readers` has its
  own lock, held for a moment and never with another taken under it.

### A folder typed in the question

Both executors' `tell` sends `written_to: self.report.written_to.clone()`. The plan sets it when the question is
answered, and the acting phase is told before the first act (`end` in `operations.rs` rests on the same), so the engine
hears it before anything is written.

`Throttle::progress` handles it before it throttles, under the lock, once a run, and only when the operation's
destination zone is on the disk (a typed folder of a phone is the phone's path): `zone_at(path)` joins
`RunningOperation.zones`. From then an act on that volume is refused, and its going ends the run
(`zones_gone`). When that zone is **closed** by then, or no zone holds the path, nothing joins; for the closed one the
run ends as for a zone that is gone: `zone_gone` set and its token cancelled, so it writes nothing there and ends
`core.operation.zone-gone`.

### The IPC

- The command `act_on_zone { zone, act }` → `null`, off the main thread (`#[tauri::command(async)]`), one line into the
  engine; in `generate_handler!`, `build.rs` and `capabilities/default.json` (`allow-act-on-zone`) after `open_zone`.
- The number of commands goes from thirty-eight to **thirty-nine**.
- The bindings: `ZoneAct` (`"eject" | "unmount" | "mount"`), the event. `OperationProgress` does not change there.
- `ipc/index.ts`: `actOnZone(zone: ZoneId, act: ZoneAct): Promise<void>`; `COMMANDS.actOnZone = 'act_on_zone'`.
- `reduce`: `zone-act-failed` sets the notice to its reason.
- The line of the event in a case's report: `zone-act-failed zone=<name, else id> reason=<text>`, in `event_line_in`.

### The double

```rust
// crates/testing/src/fake_zones.rs
impl FakeZones {
    /// Every later act on `key` is refused with `error`.
    pub fn refuse_acts(&self, key: &ZoneKey, error: DiskError);
    /// Acts wait at the gate returned, or until their token is set (`DiskError::Cancelled`).
    pub fn hold_acts(&self) -> Arc<Gate>;
    /// The acts asked so far, in order.
    pub fn acts(&self) -> Vec<(ZoneKey, ZoneAct)>;
}
```

A successful eject takes away every zone of the `device`, an unmount the zone alone, and the watcher is called.

**Changes of the design**, made in it already: an unmount takes its own zone, not the `device`'s; `written_to` is
never sent; the tab keeps the notice after a success until the zones are read.

## Tests

- `crates/core`: `disks.rs` `zone_acts_are_kebab_case`; `joined_zones.rs`, negative `an_act_never_reaches_another_part`,
  `an_act_on_a_key_nobody_lists_is_gone`, positive `an_act_goes_to_the_part_that_lists_the_key`; `zone.rs`, negative
  `zones_offer_no_act_unless_told`; `source.rs`, `error.rs`, `event.rs`, `operation.rs`: the new rows of their tables,
  and `a_typed_folder_is_never_sent` (the JSON of a progress).
- `crates/system/src/local_zones.rs`, negative: `an_act_on_an_unknown_zone_is_gone`,
  `an_act_on_the_startup_disk_is_the_disks_to_refuse`. Positive: `an_act_goes_to_the_disk_of_the_zone`.
- `crates/engine/src/readers.rs`, negative: `a_reader_that_stays_ends_the_wait_at_its_limit` (zero),
  `a_reading_that_panics_leaves`, `a_reader_of_another_zone_is_not_waited_for`. Positive:
  `the_wait_ends_when_the_last_reader_leaves`.
- `crates/engine/src/zones.rs`, negative: `a_zone_without_a_root_holds_no_path`,
  `a_phones_root_holds_no_path_of_the_mac`, `an_unmount_takes_no_other_zone_of_the_disk`,
  `a_failed_act_opens_the_zone_again`. Positive: `an_eject_takes_every_zone_of_the_device`, `the_longest_root_wins`,
  `a_closed_zone_says_it_is_leaving`, `a_done_act_is_forgotten_at_the_next_look`.
- `crates/engine/tests/it/zone_acts.rs`, negative: `an_unknown_zone_is_refused`, `the_startup_disk_offers_no_act`,
  `an_operation_on_the_disk_refuses_the_eject_by_its_title`, `one_that_waits_for_its_answer_refuses_it_too`,
  `an_operation_on_the_other_volume_of_the_disk_refuses_it`, `one_on_another_disk_does_not`,
  `a_folder_typed_on_the_volume_refuses_its_eject`, `a_folder_typed_on_a_phone_joins_no_volume`,
  `a_run_whose_typed_folder_is_leaving_writes_nothing`, `nothing_opens_on_a_leaving_zone` (an open, an action, a user
  command, a breakdown, a list, a sizing, an operation), `a_refused_eject_is_said_and_the_panels_are_listed_again`,
  `a_second_eject_is_accepted_and_asks_once`, `an_act_that_panics_is_said`,
  `shutdown_ends_a_waiting_act_without_a_word`, `a_reader_that_does_not_stop_is_not_waited_for_past_the_limit` (zero).
  Positive: `an_eject_sends_both_panels_home`,
  `an_eject_cancels_the_listing_the_sizing_the_count_and_the_breakdown_first` (the gates of `FakeFolderSource` are left
  before `acts()` holds the eject), `a_panel_that_opened_a_folder_there_shows_its_old_one`,
  `a_folder_opened_elsewhere_meanwhile_wins`, `an_unmount_leaves_the_other_volume_alone`,
  `the_notice_stays_until_the_zones_are_read`.
- `crates/operations`, both executors, positive: `the_typed_folder_is_told_before_the_first_act`
  (`crates/operations/tests/it/`, beside the tests of the typed destination, and `zones/`).
- `app/tauri/src/commands.rs`, negative: `act_on_zone_refuses_an_unknown_zone`.
- `app/ui`: `ipc/index.test.ts` `sends act_on_zone with the zone and the act`; `state/reduce.test.ts`
  `zone-act-failed sets the notice to its reason`.

No test waits for time: an event is awaited, "no event" is a barrier.

## Checks

- `cargo nextest run -p commander-core -p commander-system -p commander-engine -p commander-operations
  -p commander-testing -p commander-app`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, the diff read; `npm run test:e2e:core` without
  `UPDATE_GOLDEN`: no golden changes
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `npm run lint:ts`,
  `npm run lint:code`, `npx knip`, `npm run test:ui`

## Docs

- `docs/architecture/README.md`: "Zones" (acts, leaving, what is let go, the readers), "Events and commands" (the
  command, the event, the number of commands), "Modules and operations" (the typed folder's zone), the list of the
  engine's threads.
- `docs/restrictions/deletion-safety.md`, "Ejecting a disk": an operation is never cancelled for an eject; a folder
  typed on a leaving disk gets nothing.

## Commit

`feat(engine): a zone is ejected once nothing of ours reads it`

The step is one task, as part A is small; it may land as two commits: A `OperationProgress.written_to`, the joined zone
and its tests (`feat(engine): a run holds the volume of a typed folder`), B everything else. In A no zone is ever
closed, so the run whose typed folder is leaving is B's.

## Pre-flight

- The e2e mock of the UI (`app/ui/e2e/core-mock.ts`) takes every key of `COMMANDS`, so it needs no change; nothing in
  the UI sends `act_on_zone` before 05/03.
- An eject is accepted for a network volume that does not answer: its slow thread is none of the engine's readers, and
  macOS decides.
- `NoAnswer` after 60 s opens the zones again, with the words not to unplug the disk while its tab is there.
- The act on a zone is under the lock with the running operation, and `request` too: one of the two is always first.
