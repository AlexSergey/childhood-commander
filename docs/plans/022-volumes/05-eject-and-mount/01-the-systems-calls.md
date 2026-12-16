# 022/05/01 — The system's calls

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-14 · **Modules:** core, macos, operations, testing,
app, scripts, docs

`MacDisks::act` asks macOS to eject, unmount or mount and says in the port's words why it did not. `GuardedDisks` stands
in front of it: a development build acts on disk images alone. The calls that could do it another way are banned, and
each ban is proved. The design: [`../00-design.md`](../00-design.md), "The Mac's disks", "A development build",
"Guards", "Limits", "Dictionary keys".

**After this step** nobody calls `act` yet: the engine does from 05/02 on.

## Consumes

- 01/01: `Disks`, `DiskId`, `DiskInfo`, `VolumeKind`, `ZoneAct`, `DiskError` (`crates/core/src/disks.rs`); `MacDisks`
  with its `Table`; `ffi::disks::{mounts, Mount}`; the dependencies `objc2-disk-arbitration`, `objc2-core-foundation`
  and `block2`.
- 02/01: `HostDisks { Real(Arc<MacDisks>), Simulated(Arc<dyn Disks>) }`, `Host.disks`, `Composition.disks`,
  `LocalZones::new` over `Arc<dyn Disks>`; `FakeDisks` (`with`, `plug`, `unplug`, `remount`), `disk`, `startup_volume`.
- As built: `ffi::file_url`; `CancelToken`; `GuardedPrograms` and `zone_rule` (`app/tauri/src/compose.rs`) as the
  pattern of the guard and of its choice; `MacTrash` (`crates/macos/src/trash.rs`) as the pattern of an `NSError` read
  by a pure function; `DELETION_POINT_ALLOWLIST` (`scripts/check-crate-deps.ts`).

## Files

- `crates/core/src/disks.rs` — `DiskError::text`; `crates/core/src/texts.rs`, `crates/core/locales/en.json` — the keys.
- `crates/macos/src/ffi/acts.rs` (new) — the two calls and the program's name; `crates/macos/src/ffi.rs` — `mod acts;`.
- `crates/macos/src/disks/acts.rs` (new) — what is asked, and the waiting; `crates/macos/src/disks/errors.rs` (new) —
  the pure errors; `crates/macos/src/disks.rs` — `act`; `crates/macos/src/disks/table.rs` — `mount_of`.
- `Cargo.toml` — the features below; `Cargo.lock`.
- `crates/operations/src/guarded_disks.rs`, `guarded_disks/tests.rs` (new); `crates/operations/src/lib.rs` — the
  module, the exports, the first lines' list.
- `crates/testing/src/fake_disks.rs` — its acts (02/01 answers `Unsupported`).
- `app/tauri/src/compose.rs` — `disk_rule`, `GuardedDisks` around the host's disks; `app/tauri/src/compose/tests.rs`.
- `clippy.toml`, `scripts/check-crate-deps.ts`, `scripts/check-crate-deps.test.ts`.
- `docs/restrictions/deletion-safety.md`, `docs/architecture/README.md`, `docs/dependencies.md`, `docs/testing.md`,
  `docs/plans/022-volumes/00-design.md` (only what the pinned bindings prove wrong).

**Features** added, no new crate: `objc2-foundation` `block2`, `NSDictionary`, `NSValue`, `FoundationErrors`;
`objc2-core-foundation` `CFDate` (`CFRunLoop::run_in_mode` needs it); `objc2-disk-arbitration` `DADissenter`, `libc`,
which 01/01 left out as nothing used them yet.

## Produces

### The names of the bindings

Read in the sources of the pinned crates, `objc2-foundation` 0.3.2 and `objc2-disk-arbitration` 0.3.2:

| What | Name |
| --- | --- |
| The unmount | `unsafe NSFileManager::unmountVolumeAtURL_options_completionHandler(&self, url: &NSURL, mask: NSFileManagerUnmountOptions, completion_handler: &block2::DynBlock<dyn Fn(*mut NSError)>)`; the block must be sendable |
| Its options | `NSFileManagerUnmountOptions::{AllPartitionsAndEjectDisk, WithoutUI}`; neither is a force |
| Its error | domain `NSCocoaErrorDomain`; `NSFileManagerUnmountBusyError` 769, `NSFileManagerUnmountUnknownError` 768 (`NSInteger`) |
| The process that refused | the static `NSFileManagerUnmountDissentingProcessIdentifierErrorKey` in `NSError::userInfo()`, an `NSNumber` (`intValue`) |
| The program's name | `libc::proc_name(pid, buffer, size)`, at most 32 bytes; 0 when it cannot say |
| A disk by its short name | `unsafe DADisk::from_bsd_name(None, &session, NonNull<c_char>) -> Option<CFRetained<DADisk>>` |
| The mount | `unsafe DADisk::mount(&self, path: Option<&CFURL>, options: DADiskMountOptions, callback: DADiskMountCallback, context: *mut c_void)`, with `None` and `kDADiskMountOptionDefault` |
| Its answer | `DADiskMountCallback = Option<unsafe extern "C-unwind" fn(NonNull<DADisk>, *const DADissenter, *mut c_void)>`; a null dissenter is a success |
| The dissenter | `unsafe DADissenter::status(&self) -> DAReturn` (`c_int`, behind the feature `libc`); `unsafe status_string(&self) -> Option<CFRetained<CFString>>` |
| Its status | `kDAReturnBusy` −119930878 (`0xF8DA0002`), `kDAReturnNotFound` −119930874 (`…06`), `kDAReturnNotMounted` −119930873 (`…07`), `kDAReturnNotPermitted` (`…08`), `kDAReturnNotPrivileged` (`…09`); a system's `errno` is written `unix_err`, `0xC000 \| errno`, so `EBUSY` is `0xC010` |
| The loop | `CFRunLoop::run_in_mode(kCFRunLoopDefaultMode, seconds, true) -> CFRunLoopRunResult`: `TimedOut`, `HandledSource`, `Stopped`, `Finished` |

### The core

```rust
// crates/core/src/disks.rs
impl DiskError {
    /// Why `act` on the zone named `zone` did not happen, in the core's words.
    pub fn text(&self, zone: &str, act: ZoneAct) -> Text;
}
```

| Error | Act | Key | English |
| --- | --- | --- | --- |
| `InUse { None }` | eject | `core.disk.in-use` | “{zone}” was not ejected: a file on it is open. |
| `InUse { Some }` | eject | `core.disk.in-use-by` | “{zone}” was not ejected: {program} uses it. |
| `InUse { None }` | unmount | `core.disk.not-unmounted` | “{zone}” was not unmounted: a file on it is open. |
| `InUse { Some }` | unmount | `core.disk.not-unmounted-by` | “{zone}” was not unmounted: {program} uses it. |
| `InUse` | mount | `core.disk.busy` | macOS is busy with “{zone}”. Try again in a moment. |
| `Refused` | any | `core.disk.refused` | macOS refused for “{zone}”: {detail} |
| `NoAnswer`, `Cancelled` | any | `core.disk.no-answer` | macOS has not finished with “{zone}” yet. Do not unplug it while its tab is here. |
| `Gone` | any | `core.disk.gone` | “{zone}” is not there any more. |
| `Development` | any | `core.disk.development` | A development build does not do that to “{zone}”. |
| `Unsupported` | any | `core.error.zone-act-not-offered` | That cannot be done to “{zone}”. |

`zone`, `program` and `detail` are `TextArg::Text`. `Cancelled` comes only at the quit, when nobody reads it.

### The calls

```rust
// crates/macos/src/ffi/acts.rs
/// What macOS said when it did not unmount.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct UnmountFailure { pub(crate) domain: String, pub(crate) code: isize,
    /// The process that refused, when macOS names it.
    pub(crate) process: Option<i32>, /// The system's own words.
    pub(crate) detail: String }
/// Asks macOS to unmount the volume at `root`, with `whole_disk` every volume of its disk and then the disk's eject;
/// never with macOS's own window. Returns at once; the answer comes once through `answer`, from a thread of the
/// system's. An error: the path has a NUL byte.
pub(crate) fn unmount(root: &Path, whole_disk: bool, answer: Sender<Result<(), UnmountFailure>>) -> io::Result<()>;

/// What DiskArbitration said when it did not mount.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MountFailure { pub(crate) status: i32, pub(crate) detail: Option<String> }
/// Asks for the mount of the volume `disk` (`disk4s1`) at the place macOS chooses, in a session of its own on this
/// thread's run loop, run in slices of `slice`. `goes_on` is asked after each slice without an answer; `None` once it
/// says no. The session is unscheduled before this returns, also after a panic, so a late answer reaches nobody.
pub(crate) fn mount(disk: &str, slice: Duration, goes_on: &mut dyn FnMut() -> bool)
    -> io::Result<Option<Result<(), MountFailure>>>;
/// The name of the program of `process`; `None` when the system does not say.
pub(crate) fn program_name(process: i32) -> Option<String>;
```

- One `unsafe` operation a block, each with its `// SAFETY:`. The block given to `unmount` owns its `Sender` and turns
  the `NSError` into an `UnmountFailure` before it sends, so no object of the system's crosses a thread. Nobody
  receiving any more is no failure.
- The mount's `context` is a pointer to a cell of this function's own. It is sound because the callback runs only inside
  this thread's slices: a guard whose `Drop` unschedules the session is made before the call and outlived by the cell.
- `HandledSource` without an answer is not a slice: the loop runs on. `Finished` (the loop has no session) is an error,
  never a busy loop.

### What is asked

```rust
// crates/macos/src/disks/acts.rs
/// How long an act may take: a stick writes its cache first.
const ACT: Duration = Duration::from_secs(60);
/// How often a waiting act looks at its token.
const LOOK: Duration = Duration::from_millis(250);

/// The looks an act has left.
pub(super) struct Patience<'a> { /* looks: u32, cancel: &CancelToken */ }
impl Patience<'_> {
    /// `Cancelled` once the token is set, `NoAnswer` with no look left; else one look is taken.
    pub(super) fn look(&mut self) -> Result<(), DiskError>;
}
/// What an act needs of macOS.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Asked { Unmount { root: PathBuf, whole_disk: bool }, Mount { disk: String }, /// Mounted already.
    Nothing }
/// Pure: what `act` on `disk` asks for, from the list of now.
pub(super) fn asked(list: &[DiskInfo], disk: &DiskId, act: ZoneAct) -> Result<Asked, DiskError>;
/// The unmount's answer, waited for with `patience`.
pub(super) fn answer_of(answers: &Receiver<Result<(), UnmountFailure>>, slice: Duration, patience: &mut Patience<'_>)
    -> Result<(), DiskError>;

// crates/macos/src/disks/errors.rs — pure
pub(super) fn unmount_error(failure: UnmountFailure, program: impl FnOnce(i32) -> Option<String>) -> DiskError;
pub(super) fn mount_error(failure: MountFailure) -> DiskError;

// crates/macos/src/disks/table.rs
/// The mount the listed disk `id` was made of.
pub(crate) fn mount_of(&self, id: &DiskId) -> Option<&Mount>;
/// Pure: at `was.root` is still that mount, by its `device` and its `disk`.
pub(crate) fn is_still(was: &Mount, now: &[Mount]) -> bool;
```

`asked`, the first line that holds:

| Case | Answer |
| --- | --- |
| the id is not listed | `Gone` |
| the disk, or for an eject any volume of its `device`, is the startup disk or `Internal` | `Unsupported` |
| eject, mounted | `Unmount { whole_disk: true }`; of a `Network` volume `whole_disk: false`, as it has no disk |
| unmount, mounted | `Unmount { whole_disk: false }` |
| eject or unmount, not mounted | `Gone` |
| mount, not mounted | `Mount` by the id |
| mount, mounted already | `Nothing`, which is `Ok` |

`MacDisks::act`: 1 `asked`, the lock held for that moment alone · 2 for an unmount the mount table is read again: no
mount at the root, or another one than `mount_of` gives (`is_still`), is `Gone`, so an act never reaches a
disk that took the place of the one the user saw · 3 the call, with no lock held · 4 after a success the mounts are read
again and the list changed as after a notice, the watcher called when it differs, **before** `act` returns: the list is
true for whoever asked. A failure of step 4's read leaves the list to the next notice.

The errors:

| What macOS said | Error |
| --- | --- |
| `NSCocoaErrorDomain` 769; `NSPOSIXErrorDomain` 16 (`EBUSY`) | `InUse`, the program by `program_name` of the process, when there is one |
| any other `NSError` | `Refused`: its `localizedDescription`, or `<domain> <code>` when that is empty |
| status `kDAReturnBusy`, or `unix_err(EBUSY)` | `InUse { program: None }` |
| `kDAReturnNotFound`, `kDAReturnNotMounted` | `Gone` |
| any other status | `Refused`: the dissenter's text, or the code as `0xF8DA0009` |
| a call that could not be made (`io::Error`) | `Refused` with the error's kind |

A `detail` may hold the disk's name: it is shown, never logged.

### The guard of the mode

```rust
// crates/operations/src/guarded_disks.rs
/// Which disks this build may eject, unmount and mount.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiskRule { /// None: a dry run.
    Nothing, /// Disk images alone: a sandbox on the Mac's own disks.
    ImagesOnly, /// Every one: the disks are a test's.
    Simulated, /// Every one. The variant exists only in a release build.
    #[cfg(not(debug_assertions))] All }
/// The disks with their acts behind `rule`; what is listed is not guarded.
pub struct GuardedDisks { rule: DiskRule, disks: Arc<dyn Disks> }
impl GuardedDisks { pub fn new(rule: DiskRule, disks: Arc<dyn Disks>) -> GuardedDisks; }
impl Disks for GuardedDisks {}

// app/tauri/src/compose.rs
/// Which disks this build acts on, by the mode and by whether the disks are real. No variable and no setting widens it.
fn disk_rule(mode: &Mode, disks: &HostDisks) -> DiskRule;
```

`ImagesOnly` looks at the list at the moment of the act: the disk, and for an eject every volume of its `device`, is a
`DiskImage`, else `DiskError::Development`; an id not listed is `Gone`. A kind not told yet is not an image.

| Mode | Real disks | Simulated ones |
| --- | --- | --- |
| dry run | `Nothing` | `Nothing` |
| sandbox | `ImagesOnly` | `Simulated` |
| release | `All` | `Simulated` |

`compose` takes the disks out of `HostDisks`, hands `LocalZones` the `GuardedDisks` around them and nothing else;
`Composition.disks` and the close at the quit stay as 02/01 made them.

### The double

```rust
// crates/testing/src/fake_disks.rs
impl FakeDisks {
    /// The next `act` is answered with `error`, once; the disks stay as they are.
    #[must_use] pub fn refusing(self, act: ZoneAct, error: DiskError) -> Self;
    /// Every `act` waits at the gate, or until its token is set (`DiskError::Cancelled`).
    #[must_use] pub fn held(self, act: ZoneAct) -> (Self, Arc<Gate>);
    /// The acts asked so far, in order, the refused ones too.
    pub fn acts(&self) -> Vec<(DiskId, ZoneAct)>;
    /// Panics when a refusal was never asked for.
    pub fn assert_kept(&self);
}
```

A success does to the list what macOS would, and calls the watcher before it returns: an eject takes away every volume
of the `device`; an unmount sets `root` to `None`; a mount gives the path it had, with the next epoch. One that never
had a path is refused `Unsupported`, an id not listed `Gone`.

### The bans

`clippy.toml`, each with the reason `only crates/macos/src/ffi/acts.rs unmounts and mounts, never by force
(docs/restrictions/deletion-safety.md)`:

```text
objc2_foundation::NSFileManager::unmountVolumeAtURL_options_completionHandler
objc2_disk_arbitration::DADisk::mount
objc2_disk_arbitration::DADisk::mount_with_arguments
objc2_disk_arbitration::DADisk::unmount
objc2_disk_arbitration::DADisk::eject
objc2_disk_arbitration::DADisk::rename
objc2_disk_arbitration::DADiskMount
objc2_disk_arbitration::DADiskMountWithArguments
objc2_disk_arbitration::DADiskUnmount
objc2_disk_arbitration::DADiskEject
objc2_disk_arbitration::DADiskRename
libc::unmount
libc::mount
```

`DADisk`'s functions are inherent methods (`src/generated/mod.rs` of the crate), re-exported at its root, as the free
functions are: these are the paths a caller writes. `DELETION_POINT_ALLOWLIST` gets a row `crates/macos/src/ffi/acts.rs`
with 2 (the unmount, `DADisk::mount`); `crates/macos/src/ffi.rs` stays 1.

**The proof.** Clippy says nothing of a path that names no function, so each ban is seen to refuse once: the implementer
writes a throw-away function in `ffi/acts.rs` that calls all thirteen (never run, never committed), runs
`cargo clippy -p commander-macos --all-targets --locked -- -D warnings`, sees thirteen `disallowed_methods` besides the
two expected ones, and removes it. The free functions of the crate also warn that they are deprecated: that is another
lint, and does not count. The report holds the thirteen names.

**Changes of the design**, made in it already: the row is `ffi/acts.rs` with 2 instead of `ffi.rs` with 3; the
bans `rename`, `DADiskRename`, `libc::unmount` and `libc::mount`; the three keys `core.disk.not-unmounted`,
`.not-unmounted-by` and `.busy`.

## Tests

- `crates/core/src/disks.rs`, negative: `an_act_that_is_cancelled_or_unanswered_says_not_to_unplug`,
  `a_busy_mount_never_says_ejected`. Positive: `every_error_names_the_zone` (each row of the table, its key and args).
- `crates/macos/src/disks/errors.rs`, negative: `an_error_without_words_gives_its_code`,
  `a_busy_code_of_another_domain_is_refused`, `a_process_without_a_name_is_still_in_use`,
  `a_refused_permission_is_the_systems_words`. Positive: `a_busy_volume_names_its_program`,
  `a_busy_errno_is_in_use`, `a_disk_not_found_or_not_mounted_is_gone`.
- `crates/macos/src/disks/acts.rs`, negative: `the_startup_disk_is_never_asked_for`,
  `an_internal_disk_is_never_asked_for`, `an_eject_is_refused_when_one_volume_of_the_disk_is_internal`,
  `a_disk_not_listed_is_gone`, `an_eject_of_a_volume_not_mounted_is_gone`, `a_cancelled_act_is_heard_at_the_next_look`,
  `an_act_without_an_answer_ends_after_its_looks` (zero looks, a slice of zero), `a_late_answer_is_dropped`. Positive:
  `an_eject_asks_for_the_whole_disk`, `an_eject_of_a_network_volume_asks_for_it_alone`,
  `an_unmount_asks_for_the_volume_alone`, `a_mount_asks_by_the_short_name`, `a_volume_mounted_already_needs_nothing`.
- `crates/macos/src/disks/table.rs`, negative: `another_disk_at_the_same_root_is_not_the_one_asked_about`,
  `a_mount_that_is_gone_is_not_still_there`. Positive: `a_listed_disk_has_its_mount`.
- `crates/macos/src/disks.rs` (the disks that hear from a channel, 01/01): `an_act_is_unsupported` becomes
  `an_act_on_the_startup_disk_is_unsupported`.
- `crates/macos/src/ffi/acts.rs`, negative: `a_process_that_is_not_there_has_no_name` (`i32::MAX`). Positive:
  `the_program_of_this_test_has_a_name`.
- `crates/testing/src/fake_disks.rs`: `an_act_is_unsupported` (02/01) goes; negative: `a_refusal_changes_nothing`,
  `a_refusal_never_asked_for_is_not_kept`, `a_held_act_hears_its_token`. Positive:
  `an_eject_takes_every_volume_of_the_device`, `an_unmount_and_a_mount_keep_the_path_and_change_the_epoch`.
- `crates/operations/src/guarded_disks/tests.rs` (over `FakeDisks`), negative: `a_dry_run_acts_on_nothing`,
  `a_sandbox_does_not_eject_a_stick`, `a_disk_without_a_kind_is_not_an_image`,
  `an_eject_is_refused_when_one_volume_of_the_disk_is_no_image`, `a_disk_not_listed_is_gone`; each asserts that
  `FakeDisks::acts()` is empty. Positive: `a_sandbox_ejects_unmounts_and_mounts_an_image`,
  `simulated_disks_take_every_act`, `the_list_and_the_watcher_are_the_disks_own`, `the_inner_error_comes_through`.
- `app/tauri/src/compose/tests.rs`, negative: `a_debug_build_never_acts_on_a_real_stick` (`disk_rule` of every mode a
  debug build has). Positive: `the_rule_of_the_disks_follows_the_mode`.
- `scripts/check-crate-deps.test.ts`, negative: a second `expect` in `crates/macos/src/ffi.rs` and a third in
  `ffi/acts.rs` are violations; a `clippy.toml` without the bans is not looked at here, the proof above is.

No test calls `ffi::acts::{unmount, mount}` nor `MacDisks::new`.

## Checks

- `cargo nextest run -p commander-core -p commander-macos -p commander-testing -p commander-operations -p commander-app`
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, and
  `cargo clippy --release -p commander-operations -p commander-app --all-targets --locked -- -D warnings` (the variant
  `All`)
- `npm run test:scripts`, `npm run check:crate-deps`, `npm run check:deny`, `npm run check:machete`,
  `npm run check:typos`, `taplo fmt --check`
- The proof of the bans, once; then `git diff` shows nothing of it

## Docs

- `docs/restrictions/deletion-safety.md`: a section "Ejecting a disk": never by force, the one file, the bans, what a
  development build ejects (the table of the modes), never the Mac's own disk.
- `docs/architecture/README.md`, "Development builds and sandboxes": `GuardedDisks` and its table beside the zones'
  rule; "Crates": what `commander-macos` and `commander-operations` hold now.
- `docs/dependencies.md`: the features added. `docs/testing.md`: the acts of `FakeDisks`.

## Commit

`feat(macos): eject, unmount and mount through macOS`

## Pre-flight

- 02/01's `FakeDisks` answers `Unsupported`; from here on its acts work, `refusing`, `held`, `acts` and `assert_kept`
  are born here, and its test `an_act_is_unsupported` goes.
- A volume whose mount has no short name (`Mount.disk` is `None`) is told by its `device` alone.
- The proof of the bans calls nothing: the throw-away function is compiled by Clippy, never run.
