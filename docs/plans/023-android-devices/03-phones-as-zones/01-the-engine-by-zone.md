# 023/03/01 — The engine by zone

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-12 · **Modules:** core, engine, testing, e2e, app, docs

Every place of the engine that takes a listed path for the Mac's learns the zone. The core gains the write port
`ZoneFiles` with its types and the port `ZoneOperations`; the engine resolves the zones of an operation under its lock
(`ZonePlaces`) and chooses the port in one function; the end of an operation compares paths only within one ground; a
list is read from its own zone; a user command is refused when a path of its would not be the Mac's. All on fake zones:
no phone exists for the app yet, and the app composes `NoZoneOperations`, which refuses every run until 04/04. The
design: [`../00-design.md`](../00-design.md), "Implementation" ("The core: zones", "The operations", "The engine");
agent's calls 6 and 16.

**After this step** the app works exactly as before: every zone it lists is on the disk.

## Consumes

Nothing of plans 01 and 02. The code as built: `Operation::locations`, `Operations`, `OperationError::Unavailable`
(`crates/core/src/operation.rs`); `ZoneKey`, `ZoneKind`, `ZoneInfo`, `Zones` (`zone.rs`); `DestinationLimits`
(`volume.rs`); `Why` (`run_policies.rs`); `Head`, `ContentError` (`content.rs`); `RunPlaces`, `invocation_of`,
`ENV_OTHER_FOLDER` (`user_command.rs`); `OPERATION_ZONE_GONE`; the engine's `Launch`, `request`, `launch`, `run`, `end`
(`operations.rs`), `ZoneTable` (`zones.rs`), `ListRead`, `load_list`, `load` (`lists.rs`), `start_user_command`
(`programs.rs`), `Engine::shutdown`; `FakeZones`, `RecordingOperations`, `FakeContent`, `FakePrograms`.

`ZoneInfo.state` may exist already (02/04); this step neither reads nor changes it.

## Files

- `crates/core/src/zone.rs` — `ZoneKind::is_on_disk`; `Zones::files` with its default.
- `crates/core/src/zone_files.rs` (new) — `FIRST_BYTES`, `ItemId`, `ZoneItem`, `Placing`, `ZoneFacts`, `NewFile`,
  `Leftover`, `WriteFailure`, `ZoneError`, `ZoneFiles`, `zone_head`; unit tests of the pure parts.
- `crates/core/src/zone_operations.rs` (new) — `ZonePlace`, `ZonePlaces`, `ZoneOperations`, `NoZoneOperations`; tests.
- `crates/core/src/error.rs` — `CommandError::NotOnDisk`; `CODES`; `every_error`.
- `crates/core/src/user_command.rs`, `user_command/tests.rs` — `UserCommand::uses_other_panel`,
  `RunPlaces.other_on_disk`, `invocation_of`.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — the six keys below.
- `crates/core/src/lib.rs` — the two modules and their exports.
- `crates/engine/src/engine.rs` — `Ports.zone_operations`; `shutdown` cancels the list reads.
- `crates/engine/src/zones.rs` — `ZoneTable::{place, is_on_disk}`.
- `crates/engine/src/operations.rs` — `places_of`, `run_on`, `share_paths`, `Launch.places`, `end`.
- `crates/engine/src/lists.rs` — `ListPlace`, the read by zone.
- `crates/engine/src/state.rs` — `list_reads`.
- `crates/engine/src/programs.rs` — `on_the_disk`, called by `start_user_command`.
- `crates/testing/src/memory_zone_files.rs` (new) — `MemoryZoneFiles`, its reading half; `lib.rs` exports it.
- `crates/testing/src/fake_zones.rs` — `FakeZones::with_files`, `set_files`, `files`.
- `crates/testing/src/recording_operations.rs` — `RecordingOperations` implements `ZoneOperations` too; `places()`.
- The fixtures that build `Ports`, each given `zone_operations: Arc::new(NoZoneOperations)`:
  `crates/engine/src/testing.rs` (`assemble`), `crates/engine/tests/it/support/mod.rs` (`ports_over`),
  `crates/e2e/tests/it/{browse,menu,menu_changes}.rs`, `crates/e2e/tests/it/support/mod.rs`.
- `crates/engine/tests/it/zones.rs` (new, declared in `main.rs`) — the integration tests; `support/mod.rs` gains
  `engine_with_phone`.
- `app/tauri/src/compose.rs` — `zone_operations: Arc::new(NoZoneOperations)` and its line in `compose`'s doc.

`crates/operations` does not change by a line.

## Produces

### The core

`ZoneFiles` and its types are the design's, verbatim ("The core: zones", the block `crates/core/src/zone_files.rs`).
Completed where it is silent:

```rust
// crates/core/src/zone.rs
impl ZoneKind {
    /// Whether the zone's paths are paths of the Mac's file system: the startup disk and the volumes.
    pub fn is_on_disk(self) -> bool { matches!(self, Self::StartupDisk | Self::Volume) }
}
// trait Zones gains, after `source`:
/// The files of `zone` for the operations; `None` for a zone on the disk and for one that is gone.
fn files(&self, zone: &ZoneKey) -> Option<Arc<dyn ZoneFiles>> { let _ = zone; None }

// crates/core/src/zone_files.rs
// ItemId, Placing, ZoneFacts, NewFile: Clone, Debug, PartialEq, Eq (Placing also Copy); ItemId also Hash.
impl ItemId { pub fn new(id: impl Into<String>) -> Self; pub fn as_str(&self) -> &str; }

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ZoneError {
    Cancelled, Gone, Silent, Busy, Locked, NotFound, Changed, Exists, NotEmpty, NoSpace, TooLarge, PermissionDenied,
    Unsupported,
    /// An act was sent and nobody knows whether it was done, in whole or in part; never called `Silent`.
    Unconfirmed,
    /// An act was answered as done, and the zone shows otherwise.
    OnlySaid,
    /// Any other failure, by the kind the system or the protocol gives it.
    Failed { kind: String },
}
impl ZoneError {
    /// What a report says of the item `name` on the zone named `zone`.
    pub fn text(&self, name: &str, zone: &str) -> Text;
    /// The error as a reader returns it. Never of the kind `Interrupted`, which a reader's caller tries again.
    pub fn into_io(self) -> io::Error { io::Error::other(self) }
    /// The `ZoneError` inside `error`, else `Failed` with the error's kind.
    pub fn of(error: &io::Error) -> Self;
}

/// At most `limit` bytes of the file `path`, as `ContentSource::read_head` answers.
pub fn zone_head(files: &dyn ZoneFiles, path: &Path, limit: u64, cancel: &CancelToken) -> Result<Head, ContentError>;
```

- `swap`, `set_permissions` answer `Err(ZoneError::Unsupported)` by default; `copy_within` answers
  `Err(WriteFailure { error: ZoneError::Unsupported, left: Leftover::Nothing })`.
- `ZoneError::text`: every text has `name`; those of a key with `{zone}` have `zone`.

  | Error                                           | Key                                                     |
  | ----------------------------------------------- | ------------------------------------------------------- |
  | `Cancelled`                                     | `core.report.failed.cancelled`                          |
  | `Gone`, `Locked`, `Busy`                        | `core.report.failed.gone`                               |
  | `Silent`                                        | `core.report.failed.silent`                             |
  | `Unconfirmed`                                   | `core.report.unknown`                                   |
  | `NotFound`, `Changed`                           | `core.report.skipped.changed`                           |
  | `OnlySaid`                                      | `core.report.failed.changed`                            |
  | `Exists`                                        | `core.report.failed.exists`                             |
  | `NotEmpty`                                      | `core.report.kept.new-items`                            |
  | `NoSpace`, `PermissionDenied`                   | `core.report.failed.no-space`, `.permission-denied`     |
  | `TooLarge`, `Unsupported`                       | `core.report.failed.too-large`, `.unsupported`          |
  | `Failed { kind }`                               | `core.report.failed.failed` (with `kind`)               |

  `ZoneError::source` (a listing's words) comes with `SourceError`'s new variants, in 03/02.
- `zone_head`: `look(path)`; `None` is `NotFound`, an item that is not a `File` is `NotAFile`; then `open` read up to
  `limit` bytes and one byte more to know `whole`. `ZoneError::NotFound` is `ContentError::NotFound`, `PermissionDenied`
  is `PermissionDenied`, any other `Failed`. It never reads the size it was told as a promise: the reader's end decides.

```rust
// crates/core/src/zone_operations.rs — ZonePlace, ZonePlaces, ZoneOperations as in the design, and:
impl ZonePlaces {
    pub fn new(places: BTreeMap<ZoneId, ZonePlace>) -> Self;
    /// Whether every zone is on the disk; `false` when there is none: nothing known is never taken for the Mac.
    pub fn all_on_disk(&self) -> bool;
    pub fn get(&self, zone: ZoneId) -> Option<&ZonePlace>;
}
/// Refuses every run as `Unavailable`: the app's port until the phones' executor exists, and the tests'.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoZoneOperations;

// crates/core/src/error.rs
/// A program cannot open files on a zone that is not on the disk.
#[error("a program cannot open files on `{zone}`")]
NotOnDisk { /// The zone's name.
    zone: String },                                        // code `not-on-disk`, text `core.error.not-on-disk` {zone}

// crates/core/src/user_command.rs
impl UserCommand {
    /// Whether an argument or the folder is the other panel's (`OtherFolder`, `OtherCursorPath`).
    pub fn uses_other_panel(&self) -> bool;
}
pub struct RunPlaces { /* as today, then: */
    /// Whether the other panel's folder is on the disk; else its variable is not set.
    pub other_on_disk: bool }
```

`invocation_of` sets `ENV_OTHER_FOLDER` only when `other_on_disk`: today every program gets it, used or not, so a
command that never names the other panel would still be handed a phone's path as one of the Mac's. The doc of
`Invocation.env` says it.

Dictionary keys (`crates/core/src/texts.rs` → `crates/core/locales/en.json`):

| Constant                    | Key                              | English                                                            |
| --------------------------- | -------------------------------- | ------------------------------------------------------------------ |
| `ERROR_NOT_ON_DISK`         | `core.error.not-on-disk`         | A program cannot open files on {zone}. Copy them to the Mac first. |
| `REPORT_FAILED_GONE`        | `core.report.failed.gone`        | “{name}” was not finished: the phone or the server went away.      |
| `REPORT_FAILED_SILENT`      | `core.report.failed.silent`      | “{name}” was not finished: {zone} stopped answering.               |
| `REPORT_FAILED_TOO_LARGE`   | `core.report.failed.too-large`   | “{name}” is larger than {zone} takes.                              |
| `REPORT_FAILED_UNSUPPORTED` | `core.report.failed.unsupported` | “{name}”: {zone} cannot do that.                                   |
| `REPORT_UNKNOWN`            | `core.report.unknown`            | {zone} did not say whether “{name}” was done. Look at it again.    |

### The engine: the port of an operation

```rust
// crates/engine/src/engine.rs, Ports, after `operations`:
/// The operations that touch a zone that is not on the disk.
pub zone_operations: Arc<dyn ZoneOperations>,

// crates/engine/src/zones.rs
impl ZoneTable {
    /// The zone as an operation names it; `None` when it is gone.
    pub(crate) fn place(&self, zone: ZoneId) -> Option<ZonePlace>;
    /// Whether the zone is listed and on the disk.
    pub(crate) fn is_on_disk(&self, zone: ZoneId) -> bool;
}

// crates/engine/src/operations.rs
pub(crate) struct Launch { id: OperationId, operation: Operation, places: ZonePlaces, cancel: CancelToken }
/// Every zone `operation` names, as the table holds it now; `None` when one is not there.
fn places_of(zones: &ZoneTable, operation: &Operation) -> Option<ZonePlaces>;
/// Runs `operation` on the port of its zones, the one place that chooses: the disk's only when every zone it names is
/// on the disk, else the zones' own. The disk's port takes a path for one of the Mac's whatever its zone.
fn run_on(ports: &Ports, operation: &Operation, places: &ZonePlaces, cancel: &CancelToken,
    progress: &mut dyn ProgressSink, questions: &dyn Questions) -> Result<OperationReport, OperationError>;
/// Whether a path of the operation's zone `of` names the same item in the zone `shown`: one zone, or both on the disk.
fn share_paths(zones: &ZoneTable, places: &ZonePlaces, of: ZoneId, shown: ZoneId) -> bool;
```

- `request`, under the lock it already holds, in this order: the id; busy; `check_listed`; `places_of`. A zone that is
  not in the table refuses the run before it starts:
  `OperationOutcome::Refused { reason: core_text(OPERATION_ZONE_GONE) }`, nothing kept, no `OperationStarted`.
- The kinds are read in the same critical section that accepts the operation, and a `ZoneId` is never used again, so no
  zone can change its ground between the choice and the run. A zone that goes away afterwards cancels the run as today.
- `run` takes `&Launch` (id, operation, places, cancel) and calls `run_on` inside the `catch_unwind`. `ports.operations`
  is named nowhere else in the crate.
- `end` takes the places too. `written_to` lists a panel again when the path is equal **and** `share_paths(destination's
  zone, shown.zone)`; `done` unselects names only when `share_paths(sources' zone, shown.zone)`, else it counts as
  empty. The destination's zone is `to.folder().zone`, or `parent.zone`; the sources' is the first item's (the engine
  accepts items of one panel only). `touched_folders` compares whole `Location`s and stays.

### The engine: lists and user commands

```rust
// crates/engine/src/lists.rs
/// Where a list is read from, resolved under the lock.
enum ListPlace { Disk, Zone(ZoneKey) }
// ListRead gains `place: ListPlace` and `cancel: CancelToken`.
// crates/engine/src/state.rs
/// The running list read of each panel.
pub(crate) list_reads: BTreeMap<PanelId, CancelToken>,

// crates/engine/src/programs.rs
/// Refuses `NotOnDisk`, naming the zone, when the active panel's zone is not on the disk, or the other's is not and
/// `command` uses it; `UnknownZone` for a zone that is gone.
fn on_the_disk(zones: &ZoneTable, command: &UserCommand, active: ZoneId, other: ZoneId) -> Result<(), CommandError>;
```

- `load`: `Disk` → `ports.content.read_head`; `Zone(key)` → `ports.zones.files(&key)`, `None` is `ContentError::Failed`
  (the status says the list could not be read), else `zone_head`. A panel whose zone is not in the table says the same
  and starts nothing: it never falls back to the disk.
- A read on a phone may wait behind a long transaction, so it has a token: a newer load of the same panel cancels it,
  `shutdown` cancels every one, and a cancelled read says nothing. The entry is dropped when its read ends (only its
  own token: a newer one stays).
- `apply_save` does not change: `WriteText` is an operation, so `run_on` sends it to the zone's port.
- `start_user_command` calls `on_the_disk` right after the command is found, before the "applies" check, the action
  slot, the questions and the list file. `RunPlaces.other_on_disk` is `zones.is_on_disk(other zone)`.

### The doubles (`commander-testing`)

```rust
/// Files of a zone in memory. This step reads; 04/01 adds the writes, `Placing`, `failing` and `adding_before`.
/// Its items have no `one_file_with`, no `twins` and their `own_name` until 04/01.
pub struct MemoryZoneFiles;
impl MemoryZoneFiles {
    pub fn new(files: &[(&str, &[u8])]) -> Self;           // absolute paths in the zone, parents made
    pub fn held(self) -> (Self, Arc<Gate>);                 // `open` waits on the gate, or the token (`Cancelled`)
    pub fn reads(&self) -> Vec<PathBuf>;                    // every path opened
}
impl FakeZones {
    pub fn with_files(self, key: &ZoneKey, files: Arc<dyn ZoneFiles>) -> Self;
    pub fn set_files(&self, key: &ZoneKey, files: Arc<dyn ZoneFiles>);      // never calls the watcher
}
impl RecordingOperations { pub fn places(&self) -> Vec<ZonePlaces>; }       // of the runs it got as `ZoneOperations`
```

`MemoryZoneFiles` answers `Unsupported` to every write until 04/01. In the engine's `support/mod.rs`,
`engine_with_phone(tree, modules)` gives a `PhoneSetup`: the `Setup`, the phone's `ZoneId`, and the recorders of the two
operation ports (`on_disk`, `on_zones`). It builds **the trap**: the startup disk and a zone of kind `Phone` (key
`phone:00112233aabbccdd:1`, name `My phone — Internal`) with the **same root and the same paths**, so only the zone
tells them apart; the two operation ports are two `RecordingOperations`, the disk's content a `FakeContent` that holds
another list at the same path.

## Tests

`crates/core/src/zone_operations.rs`, negative: `no_place_at_all_is_not_on_disk`,
`one_phone_among_disks_is_not_on_disk`, `no_zone_operations_refuses_every_run`; positive: `two_volumes_are_on_disk`.

`crates/core/src/zone.rs`, negative: `a_phone_and_a_server_are_not_on_disk`, `zones_have_no_files_unless_told`;
positive: `the_startup_disk_and_a_volume_are_on_disk`.

`crates/core/src/zone_files.rs`, negative: `a_zone_error_in_a_reader_is_never_interrupted`,
`an_io_error_without_a_zone_error_is_failed_with_its_kind`; positive: `a_zone_error_comes_back_from_an_io_error`,
`every_zone_error_has_its_text` (the table above, each placeholder of the English filled).

`crates/core/src/error.rs`: `every_error` holds `NotOnDisk`; positive `not_on_disk_names_the_zone`.

`crates/core/src/user_command/tests.rs`, negative: `the_other_folder_off_the_disk_is_in_no_variable`,
`a_command_without_the_other_panel_does_not_use_it`; positive:
`the_other_folder_its_cursor_and_the_run_folder_use_the_other_panel`.

`crates/testing/src/memory_zone_files.rs`, negative: `the_head_of_a_missing_file_is_not_found`,
`the_head_of_a_folder_is_not_a_file`, `a_cancelled_read_fails_and_ends`, `every_write_is_unsupported`; positive:
`the_head_stops_at_the_limit_and_says_so`, `the_head_of_a_file_as_long_as_the_limit_is_whole`.

`crates/engine/src/operations.rs`, negative:
- `no_operation_that_names_a_phone_reaches_the_disks_port`: `run_on` over a table of all seven variants, `Into` and
  `As`, both delete modes, with the phone as the source, as the destination, as both, and two phones; the disk's
  recorder stays empty and the zones' recorder has each run with its places. A `match` without a wildcard over
  `Operation` in the table's builder makes a new variant fail to compile until it has its rows.
- `an_operation_whose_zone_is_gone_is_refused_and_reaches_no_port`
- `a_folder_of_the_same_path_in_another_zone_is_not_listed_again` (`written_to`)
- `a_finished_name_of_the_same_path_in_another_zone_stays_selected` (`done`)

positive: `operations_between_two_disks_go_to_the_disks_port`, `a_typed_folder_on_another_volume_is_listed_again`
(two disk zones share their paths).

`crates/engine/tests/it/zones.rs`, negative:
- `a_copy_from_a_phone_never_reaches_the_disks_port`, `a_copy_to_a_phone_never_reaches_the_disks_port`,
  `a_delete_on_a_phone_never_reaches_the_disks_port`, `a_saved_list_on_a_phone_never_reaches_the_disks_port` (through
  the engine's public commands)
- `without_zone_operations_a_run_on_a_phone_is_refused_as_unavailable`
- `a_listing_of_a_phone_never_asks_the_disks_source`
- `a_list_on_a_phone_is_never_read_from_the_disk` (`FakeContent::reads()` empty, the disk's decoy list not applied)
- `a_list_on_a_phone_without_files_says_unreadable`
- `shutdown_ends_a_list_read_that_waits`, `a_newer_load_ends_the_waiting_one`
- `a_command_on_a_phone_panel_is_refused_and_writes_no_list` (`MemorySelectionList::writes()` empty, no question, the
  action slot free)
- `a_command_that_uses_the_other_panel_on_a_phone_is_refused` (the folder, the cursor, the run folder)
- `a_command_never_gets_a_path_of_a_phone` (the other panel on the phone, a command that does not use it runs: no
  argument, variable or folder of the invocation names it)

positive: `a_list_on_a_phone_selects_what_it_names`, `a_command_on_the_disk_runs_beside_a_phone`.

No existing test changes but for the new field of `Ports` and of `RunPlaces`.

## Checks

- `cargo nextest run -p commander-core -p commander-testing -p commander-engine -p commander-app`
- `npm run test:e2e:core` (every golden unchanged)
- `git diff --stat` shows nothing under `crates/operations/`
- `grep -rn "ports.operations" crates/engine/src` names `run_on` alone; the same for `ports.content` (`load`) and
  `ports.programs` (`confirm_and_run`)
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings` → no change (no new type on the wire)
- `npm run lint:rust`, `npm run check:crate-deps`

## Docs

- `docs/architecture/README.md`: the layers' ports and `Ports { … }` gain `zone_operations`; "Zones": a zone's paths are
  the Mac's only for the startup disk and the volumes, `Zones::files`; the engine's operations: the one choice of the
  port; "Load a selection": the zone's own files; the refusal `not-on-disk`.
- `docs/restrictions/deletion-safety.md`, "One single deletion point": a path of a zone off the disk never reaches the
  disk's executor, enforced by `run_on` and its test.
- `docs/restrictions/privacy.md`, "Programs only the user set": a program never gets a path of a phone.
- `docs/testing.md`: `MemoryZoneFiles`, `FakeZones::with_files`, `RecordingOperations` as both ports.

## Commit

`feat(engine): choose the port of an operation by its zones`

## Pre-flight

Checked against the other steps, the design and the code; each ruling binds this step.

- Ruled: no known place is not "on the disk"; an operation with an unknown zone is refused; a program never gets a
  phone's path, so the other folder's variable is left unset rather than refused.
- `ZoneError::text` needs the four `core.report.failed.*` keys and `core.report.unknown` here; plan 04 uses them and
  adds none of the five again.
- Ruled (2026-12-12): an act whose result nobody knows has a word of its own, `ZoneError::Unconfirmed`.
- The list read runs inside `catch_unwind` as today; its new token is dropped with its entry on every way out.

## Notes from the implementation

- `Leftover::Item` holds a `Box<ZoneItem>`: unboxed, the error of `write_new` is over clippy's limit for a `Result`.
- `WriteFailure` is an error too (`thiserror`), as `ZoneError` is.
- `Gate::wait_until_left` was added: a test sees a read behind a closed gate end by its cancel, without a clock.
- A read cancelled is one that a newer load replaced, or the shutdown: so the entry of `list_reads` is dropped only by a
  read whose own token is not cancelled.
