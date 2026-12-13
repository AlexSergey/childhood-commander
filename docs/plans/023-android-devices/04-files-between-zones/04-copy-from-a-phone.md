# 023/04/04 — Copy from a phone

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-13 · **Modules:** core, operations, app, e2e, docs

The executor of the zones and its first operation: a copy from a phone into a folder of the Mac. The sources are walked
on the phone, checked against the Mac's limits and asked about in the usual question; each file is written under a
hidden name, checked, verified when asked, and takes its name by the exclusive rename or, after Replace, by the swap.
The app composes it with the rule of its build; a dry run checks and logs, and asks the phone nothing. The design:
[`../00-design.md`](../00-design.md), "The operations" (`ZoneExecutor`, "Planning and asking", "A new file", "A
replacement": `Swap`, "What can go wrong"), "Testing"; agent's calls 11 and 18.

**After this step** the first useful build: files and folders copied from a phone, in a development build too (into the
sandbox's `home`). Nothing on a phone changes. Every other operation on one is refused as not available yet.

## Consumes

- 04/01, 04/02: `ZoneReach`, `ZoneRule`, `ZoneSide`, `ZoneAdmitted`, `remove_in_zone`, `rename_in_zone`, `swap_in_zone`,
  `PhoneFiles`, `MemoryZoneFiles`. 04/03: `DiskFiles` (`open_written`, `is_special`, `LOCKED`, `LEFT_UNLOCKED`),
  `executor::verify::hash`, `temp_name`.
- 03/01: `ZoneOperations`, `ZonePlaces`, `NoZoneOperations`, `Ports.zone_operations`, `run_on`, `end` by zone. 03/02:
  `JoinedZones`, `Host.usb` (`Usb::Real`, `Usb::Simulated`), `SourceError::{Locked, Busy, Silent}` and their texts.
- As built: `RunPolicies`, `ConflictPair`, `ItemFacts`, `Prefix::NotChecked`, `free_name`, `NameSet`,
  `DestinationLimits`, `transfer_question`, `transfer_fields`, `conflicts_note`, `space_note`, `destination_answer`,
  `Kept::Partly`, `would_be_acts`, `DryRun`, `ActRecord`, `OPERATION_ZONE_GONE`.

## Files

- `crates/operations/src/zones.rs` — `ZoneExecutor`, the dispatch; `lib.rs` — `pub use zones::ZoneExecutor`, the
  `expect` of 04/03 removed, the crate's doc.
- New in `crates/operations/src/zones/`: `run.rs` (`ZoneRun`, `ItemEnd`), `side.rs` (the sides of a run), `dry_run.rs`,
  `plan.rs`, `plan/select.rs`, `plan/confirm.rs`, `conflict.rs`, `copy.rs` (the loop and the folders), `place.rs` (one
  file), `check.rs`; unit tests beside each.
- `crates/operations/tests/it/zones/{mod,support,copy,conflict,plan,parity,dry_run}.rs` (new), declared in `main.rs`.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — `REPORT_REFUSED_LINK`.
- `app/tauri/src/compose.rs` — the port composed, the rule by mode and bus; `compose/tests.rs`.
- `crates/e2e/tests/it/phones/copy_from.rs` (new); `phones/support.rs` grows; `phones/browsing.rs` — a copy from the
  phone leaves the list of `every_operation_on_a_phone_is_refused_as_not_available_and_changes_neither_side` (so does
  each later step's operation in its own step; 06 removes the test).

## Produces

```rust
// crates/operations/src/zones.rs
/// Runs the operations that touch a zone off the disk, each side through its `ZoneFiles`.
pub struct ZoneExecutor { reach: ZoneReach, zones: Arc<dyn Zones>, disk: Arc<DiskPorts>, runs: AtomicU64 }
impl ZoneExecutor { pub fn new(reach: ZoneReach, zones: Arc<dyn Zones>, disk: DiskPorts) -> ZoneExecutor; }
impl ZoneOperations for ZoneExecutor { /* run */ }

// crates/operations/src/zones/side.rs
/// One side of a run: the zone, its files and, for the Mac, its own.
pub(crate) struct Side { pub(crate) zone: ZoneSide, pub(crate) disk: Option<Arc<DiskFiles>> }
impl Side { pub(crate) fn name(&self) -> &str; pub(crate) fn same_zone(&self, other: &Side) -> bool; }

// crates/operations/src/zones/run.rs
/// One run's context, as the disk's `Run`, over two sides.
pub(crate) struct ZoneRun<'a> { number: u64, reach: &'a ZoneReach, cancel: &'a CancelToken,
    progress: &'a mut dyn ProgressSink, questions: &'a dyn Questions,
    report: OperationReport, policies: RunPolicies, items_total: Option<u64>,
    bytes_total: Option<ByteSize>, /// An act was made: from here a refusal of the reach ends the run failed.
    acted: bool }
/// Why one item was not done.
pub(crate) enum ItemEnd {
    Skip(Text), Fail(Text), Cancelled,
    /// The reach refused a path.
    Refused(Text),
    /// A zone stopped answering or is gone: the run ends `Failed` with these words.
    Lost(Text),
}

// crates/operations/src/zones/plan.rs
pub(crate) struct ZonePlan { pub(crate) folder: ZoneItem, pub(crate) facts: ZoneFacts,
    pub(crate) acts: Vec<PlannedItem>, pub(crate) refused: Vec<RefusedView> }
pub(crate) struct PlannedItem { pub(crate) source: ZoneItem, pub(crate) target: PathBuf, pub(crate) top: bool,
    pub(crate) exists: Option<ZoneItem> }

// crates/operations/src/zones/conflict.rs
pub(crate) enum Resolution { Skip(Text), Fail(Text), Merge, Replace { answered: ZoneItem }, KeepBoth(OsString),
    RenameExisting(OsString) }
```

| Constant              | Key                        | English                                       |
| --------------------- | -------------------------- | --------------------------------------------- |
| `REPORT_REFUSED_LINK` | `core.report.refused.link` | “{name}” is a link, which {zone} cannot keep. |

### The run

1. **A dry run** (`reach.disk()` is `DryRun`): answered here, below.
2. The sides: the zone of the items and of the destination, from `places`; a zone on the disk gets `DiskFiles` for its
   folder (the destination's made again for a typed destination), another `zones.files(&key)`. Each side is asked for
   **once a run**: a phone's files remember which names they have read (04/02). `None` there, or a place missing:
   `Refused` with `OPERATION_ZONE_GONE`, nothing done. Items of two zones: `Refused` as not plain (the engine accepts
   one panel's only).
3. `Copy` with `Into` a folder of a zone that places by `Swap` runs (the disk, and the tests' memory where the disk
   cannot be made to fail); everything else is `OperationError::Unavailable` until its step.
4. The plan, the question, the acts.

**How a run ends.** `Done`; `Cancelled` with the report; a side `Gone` → `Failed { OPERATION_ZONE_GONE }`; `Silent`,
`Unconfirmed`, `Busy`, `Locked` → `Failed` with that `SourceError`'s text (`Unconfirmed`: that of `Silent`); a refusal
of the reach → `Refused` before the first act, `Failed` with the report after it. The engine puts `OPERATION_ZONE_GONE`
over a cancel or a failure when the zone left its list (as built). Items not begun get no line: the summary's count says
it.

### The plan (writes nothing)

In this order: `Planning` told; `facts` of the destination, read only → `Refused` `OPERATION_REFUSED_READ_ONLY`; the
destination admitted by a path inside it (`admit_new(folder/<the first item's name>)`, as today's) and looked at: not
there → missing, not a folder → unreadable; then for each item: on the disk `admit_item`; `look` (gone →
`OPERATION_REFUSED_MISSING` with its path); the two judgements below; its walk.

- **Into itself, same folder** are judged by `ZoneFiles::same_place` (04/02), the id or the whole path by the zone's
  rule of names, when both sides are one zone: `look` at the destination and at each folder above it; one of them is the
  source's place → `into-itself`; the source's folder is the destination's place → `same-folder`. So a source and a
  target that are one file through two entries of one folder never meet an act, in this step and in 04/06 to 04/10. Two
  zones on the disk are judged as one zone, as their ids are the disk's own.
- **The walk** goes through `children`, depth first, a folder before its content, names in byte order, the token between
  two entries, `Planning` told with the name. An id met again on the way down from the source ends the plan (`Failed {
  kind: "malformed" }` in the error's words, as a refusal): a phone that says a folder holds itself never fills the
  memory. A link is a `Refused` line (`core.report.refused.link`: `ZoneFiles` writes none, and its target is never
  copied instead; only the Mac has links); a special file is refused as today.
- The limits (`check_name`, `check_size`), what is there (`look`, only inside the destination and the folders merged),
  the clashes of names: the disk's three passes of `plan/select.rs`, on `ZoneItem`.
- The question: `transfer_question` with `transfer_fields`, the notes `conflicts_note` and, when the free space is less
  than the bytes, `space_note`. A plan that keeps nothing asks nothing and ends `Done` with its `Refused` lines, as the
  disk's does: not a `Refused` end.
- **A typed path belongs to the destination's zone.** A relative one is joined to the sources' folder when both sides
  are one zone, else to the folder proposed: the sources' folder is no path there. `.` and `..` are resolved by the
  words of the path on a phone; on the disk only a real folder is climbed out of so, and the reach refuses a link. It is
  planned again and asked again, as today's. `written_to` is set when the folder confirmed has another `ItemId` than the
  one proposed.

### One file, act by act

`S` the source on the phone, `T` the target, `F` its folder, `t` the hidden name `temp_name(name, run, n, limits)`.
Every `look` asks the zone now. **Bold** changes something; each bold act has its own token, made right before it.

| #  | Act                                                                        | Checked right before                              | When it fails                                                                 |
| -- | -------------------------------------------------------------------------- | ------------------------------------------------- | ----------------------------------------------------------------------------- |
| 1  | stop if cancelled                                                          |                                                   | `Cancelled`, nothing begun                                                    |
| 2  | `look(S)`: id, kind, size and date as planned; after a Retry the id may be another, at the same place                              |                                                   | `skipped.changed`                                                             |
| 3  | `look(T)`; something there → the conflict (below), which changes nothing yet |                                                 | the answer                                                                    |
| 4  | `open(S)`                                                                  | `PhoneFiles`: still itself, an empty one asked for a byte (04/02) | nothing is made yet: the error's line                         |
| 5  | **`write_new(t, S.size, S.date)`**, `n` grown while `Exists`               | admitted new; created exclusively                 | its `Leftover` removed (step L), the error's end                              |
| 6  | the size read back is `S.size`                                             |                                                   | step L, `failed.changed`                                                      |
| 7  | with verify: `S` read again, `t` read back (`open_written` on the disk, `open` elsewhere), two BLAKE3 equal |                                                   | step L, `failed.verify`; a cancel: step L                                     |
| 8  | `look(S)` again: as in 2                                                   |                                                   | step L, `failed.changed`                                                      |
| 9  | stop if cancelled                                                          |                                                   | step L, `Cancelled`. From here the item is finished, whatever is pressed      |
| 10 | a free name: **`rename_in_zone(t → T)`**, exclusive                        | admitted; `t` still itself                        | `Exists`: step 3 for what is there now, `t` kept, at most 3 times, then step L and `failed.exists`; else step L |
| 11 | a Replace: `look(T)` is still the item answered about; **`swap_in_zone(t, T)`** | admitted; both still themselves; its lock cleared only now | another item there: asked again (3); a failed swap: the lock back, step L     |
| 12 | after 11: `look(t)`, the old item now; **`remove_in_zone`**                | still itself                                      | given a visible free name by **`rename_in_zone`** and said (`kept.replaced`), or its hidden path said |
| L  | `look(left)`; **`remove_in_zone(left)`**, with a token of its own          | still itself                                      | `core.report.kept.temporary` with its path                                    |

- The bytes come by 64 KiB first, then by blocks of 4 MiB (04/02), each a turn of its own: a cancel is answered after
  the block under way, about an eighth of a second on the first phone.
- The reader of `S` is dropped before act 6: on a phone without the partial read it holds that phone's turn.
- In act 7 each reader is wrapped so that its `ZoneError` is kept: `hash` answers a `CopyError`, which would turn an
  unplugged phone into a fault of the file.
- Bytes told for a failed attempt are taken back; Retry (the error question, as today's) begins again at 2. Asked: an
  error that is none of a cancel, a lost zone, `NoSpace`, `TooLarge`, `Changed`, `NotFound`, `OnlySaid`. So no Retry
  ever follows an item that does not stand where the phone said it is: `stands` answers `Changed` (04/06).
- The item placed is remembered: a clash the plan missed that meets an item of this run fails (`failed.exists`), never
  replaces. It is looked at again at `T` after act 10 or 11 (`swap` returns no item).
- **One item is told by `same_place`**, on the Mac by device and inode, here and for "the old item now" of act 12: never
  by `==` of two ids, items or paths. A swap, a rename and an indexer's touch change a file's id on the disk, and `look`
  gives the path as asked while `children` gives the listed one. In memory neither shows, so the tests of both run on
  `DiskFiles` too. "Still the one answered about" (act 11) is the strict one: the id.
- **`Leftover::Unknown` on the Mac** (04/03): the half file was moved, or its folder renamed, while it was written. It
  is said with the path it had (`core.report.kept.temporary`), and nothing is removed.
- `LEFT_UNLOCKED` (04/03) gets words of its own, as `LOCKED` has, and is never offered a Retry: the old file is whole
  and has lost its lock.
- A folder is made under its real name (`make_folder`), an existing one merged, a name taken by a file asked about; what
  is inside a skipped or failed folder is left out. `items_done` and `done` name the top items copied whole. A folder
  keeps no date.
- The conflict: an existing item `protected` asks the protected question first (`NotOwner` skipped without one); then
  `RunPolicies::conflict` with `Prefix::NotChecked`, so Resume is never offered. Two folders merge. The free name is
  numbered against `children(F)`. **Rename the existing is done only right before act 10**, not at act 3: `look(T)` is
  still the one answered about (another by then: asked again as in 11, `t` kept; gone: 10), **`rename_in_zone(T →
  free)`**, then 10; so a source that cannot be read renames nothing. If 10 fails then, the old one keeps its new name,
  and the line says it. On a phone more is asked of `T`: `put_aside` (04/06).
- The date: the disk keeps it. Where a zone says `keeps_dates == Some(false)` after the write and `S` has a date, the
  item gets `Kept::Partly { lost: [Modified] }`'s line (used from 04/07). A copy **from** a phone keeps the date the
  phone says: for a file once sent to one that keeps none, like the first, that is the moment it was sent there.

**What each stop leaves:**

| When                                                   | On the Mac                                        | On the phone | Said                                          | Test                                                               |
| ------------------------------------------------------ | ------------------------------------------------- | ------------ | --------------------------------------------- | ------------------------------------------------------------------ |
| cancel while reading                                   | nothing of the item; those before it whole        | untouched    | `Cancelled`, the count                        | `a_cancel_while_reading_leaves_no_half_file`                       |
| cancel in the verify                                   | nothing of the item                               | untouched    | the same                                      | `a_cancel_in_the_verify_leaves_no_half_file`                       |
| unplugged while reading                                | nothing of the item: step L is on the Mac         | untouched    | `failed.gone`; the run `Failed`               | `an_unplug_while_reading_removes_the_macs_temporary_file`          |
| unplugged between two files                            | the first whole                                   | untouched    | the run `Failed`, one item                    | `an_unplug_between_two_files_keeps_the_first`                      |
| unplugged before the swap of a Replace                 | the old file, whole                               | untouched    | the run `Failed`                              | `an_unplug_before_a_replace_keeps_the_old_file`                    |
| the phone stops answering                              | as unplugged                                      | untouched    | `failed.silent`; the run `Failed`             | `a_silent_phone_ends_the_run_with_its_words`                       |
| `S` written, renamed or removed while it is read       | nothing of the item                               | as it is     | `failed.changed`                              | `a_source_that_changed_while_it_was_read_never_takes_its_name`     |
| the Mac full                                           | nothing of the item; the run goes on              | untouched    | `failed.no-space`                             | `a_full_disk_fails_the_item_and_goes_on`                           |
| `S` is an entry without its file (`with_leftover` of 3 bytes with each `LeftoverActs`, of 0 bytes with `Refused`) | the old file, whole, under its name; nothing new | untouched | the error | `a_source_without_its_file_replaces_nothing_on_the_mac` (Replace, also for all; Rename the existing), `…_wire` (each `Leftover`) |
| the swap fails                                         | the old file, whole, its lock back                | untouched    | the error's line                              | `a_failed_swap_keeps_the_old_file`                                 |
| the old file cannot be removed after the swap          | the new one at `T`, the old one at a visible name | untouched    | `kept.replaced`                               | `an_old_file_that_stays_gets_a_visible_name`                       |
| the sandbox's marker is lost after the first file      | the first file whole                              | untouched    | the run `Failed` with its report              | `a_refusal_after_an_act_ends_failed_with_its_report`               |

### The dry run

Each act of `would_be_acts`, with the zone of its `from` and of its `to`: a path of the Mac's is checked by
`Reach::check`; a path of a zone off the disk is checked plain, and the zone is asked nothing. The record is today's
`DryRunRecord`; a path of a zone is written `<the zone's shown name>:<path>`. The report is `dry_run`, each refusal a
`Refused` line.

### The composition

`compose` builds `ZoneExecutor::new(ZoneReach::new(reach.clone(), zone_rule(&mode, &host.usb)), joined, DiskPorts { ..
})` in place of `NoZoneOperations`, with the same Trash, copier and volumes as the disk's.

```rust
// app/tauri/src/compose.rs
/// What this build may change off the disk: a development build only the phone a test simulates, whose keys start with
/// `phone:`; a release build every zone. No variable and no setting widens it.
fn zone_rule(mode: &Mode, usb: &Usb) -> ZoneRule;
```

| Mode               | `Usb::Real` | `Usb::Simulated` |
| ------------------ | ----------- | ---------------- |
| `DryRun`           | `ReadOnly`  | `ReadOnly`       |
| `Sandbox`          | `ReadOnly`  | `Only(phone:…)`  |
| `Release`          | `All`       | `Only(phone:…)`  |

## Tests

`crates/operations/tests/it/zones/`, on `MemoryZoneFiles` (key `phone:test:1`) and a sandbox on the disk. Every test
ends with `the_phone_is_untouched` (`acts()` empty, `files()` as before) and with no `.ccpart-` name left but where it
says so.

- `copy.rs`, negative: `an_unplug_in_the_verify_ends_the_run_as_gone`; the rows of the table (a full disk, a failed
  swap and a removal that fails on a `MemoryZoneFiles` that places by `Swap`: the real disk cannot be told to fail);
  `a_changed_source_is_skipped`, `a_verify_mismatch_never_takes_the_real_name` (`FakeCopier::corrupting_byte` has no
  hand in `write_new`, so the memory answers other bytes to the second read),
  `an_item_already_at_the_temporary_name_is_left_alone`, `a_retry_reads_the_source_again`,
  `nothing_is_made_when_the_source_cannot_be_opened`,
  `the_existing_one_keeps_its_name_when_the_source_cannot_be_read`,
  `another_item_at_the_name_by_the_rename_of_the_existing_is_asked_about`, `a_write_outside_the_sandbox_is_refused`,
  `every_other_operation_is_unavailable` (a `match` over `Operation` without a wildcard); positive:
  `copies_a_file_with_its_date`, `copies_a_tree`, `copies_an_empty_file`, `the_order_of_one_file` (`calls()` is exactly
  `Look(S)`, `Open(S)`, `Look(S)` from the first act on, the Mac's file at `T` absent at each, by `watching`),
  `verify_reads_the_phone_twice`, `the_items_and_bytes_are_told`, `the_report_names_the_items_copied_whole`.
- `conflict.rs`, negative: `skip_keeps_the_existing_file`, `resume_is_never_offered` (a true prefix),
  `an_item_put_there_after_the_answer_is_asked_about_again`,
  `a_locked_file_is_asked_before_replace_and_stays_locked_on_skip`, `another_users_file_is_skipped_without_a_question`,
  `a_name_that_keeps_coming_back_fails_after_three_times`, `two_names_of_one_run_never_replace_each_other`; positive:
  `replace_swaps_then_removes_the_old`, `keep_both_numbers`, `rename_existing_then_writes`, `merges_two_folders`,
  `a_name_taken_meanwhile_is_asked_as_a_conflict`.
- `plan.rs`, negative: `a_missing_source_is_refused`, `a_read_only_volume_is_refused_before_the_question`,
  `a_folder_that_holds_itself_ends_the_plan`, `two_entries_of_one_folder_are_one_place` (the judgement alone, one zone
  on both sides, `with_second_entry` and `with_twin` of a folder: `same-folder`, and `into-itself` below it),
  `a_name_the_disk_refuses_is_listed`, `two_names_that_differ_in_case_clash`, `cancel_on_the_question_changes_nothing`,
  `a_gone_zone_is_refused`, `a_link_is_refused_and_its_target_never_read` (both sides on the disk),
  `a_plan_that_keeps_nothing_is_done_with_its_refused_lines_and_asks_nothing`,
  `a_typed_destination_outside_the_sandbox_is_asked_again_under_its_field`; positive:
  `a_relative_destination_is_below_the_proposed_one`, `a_typed_destination_is_written_to`, `too_little_space_is_a_note`.
- `parity.rs` — a table over the disk's `Executor` and the `ZoneExecutor` with **both** sides on the disk, two
  `FakeVolumes` devices: the same answers, then equal `TreeSnapshot`s (dates of files included) and equal lines, counts
  and ends. Its rows: a tree; skip; replace; replace if older, for all; keep both; rename the existing; merge; a name
  taken meanwhile; a locked existing file; a cancel mid-file; a name the limits refuse; a case clash. A full disk and a
  failed verify are two rows more, the disk's side failing by `FakeCopier` and the zones' by the memory: the lines and
  the ends compared. What differs by design is a list in the file: links, metadata beyond the date, the date of folders,
  Resume, clones, `bytes_total` within one volume.
- `dry_run.rs`, negative: `a_dry_run_asks_the_phone_nothing_and_asks_no_question` (`calls()` empty),
  `a_path_that_is_not_plain_is_a_refused_line`; positive: `the_log_names_the_zone_before_its_path`.

`app/tauri/src/compose/tests.rs`, negative: `a_development_build_never_changes_a_real_phone` (the table, by asking the
rule), `a_key_that_is_no_phones_is_never_changed`; positive: `a_simulated_phone_may_be_changed_in_a_sandbox`,
`a_copy_from_a_simulated_phone_lands_in_the_sandbox`.

`crates/e2e/tests/it/phones/copy_from.rs`, on `FakePhone`, negative: `unplugged_while_reading_leaves_no_file_on_the_mac`
(`UnplugAfter` in the second block), `a_silent_phone_leaves_no_file_on_the_mac`,
`a_replug_in_the_question_skips_the_item` (the old handle is another file now; the file copied is never that one);
`a_source_cut_behind_the_offset_never_takes_its_name` (`ignoring_case`, `add_on_phone` of a shorter file under another
case inside `when`: zeros come, act 8 stops it); positive: `two_equal_names_are_two_files_on_the_mac`,
`a_copy_sends_nothing_that_changes_the_phone` — the recorded order for one file, from the confirm on (the plan has read
the names of the folder): `GetObjectHandles` and `GetObjectInfo` of the source (act 2), its `GetObjectInfo` (`open`),
`GetPartialObject64` of 64 KiB and per block, the first two again; none of `SendObjectInfo`, `SendObject`,
`DeleteObject`, `SetObjectPropValue`, `MoveObject`, `BeginEditObject`.

## Checks

- `cargo nextest run -p commander-operations -p commander-app`
- `npm run test:e2e:core` (every golden unchanged)
- `cargo nextest run -p commander-app --release compose` (the release row of the rule)
- 04/03's `git diff` check, now empty; `npm run lint:rust`, `npm run check:crate-deps`, `npm run check:machete`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings` → no change

## Docs

- `docs/architecture/README.md`: the layers (the second executor beside the guarded one), "Modules and operations" (a
  copy from a zone, act by act, in short), "Development builds" (the rule by mode and bus).
- `docs/restrictions/deletion-safety.md`: "No half file under a real name" and "Overwrite is asked" gain the zones'
  executor and its tests. `docs/testing.md`: `tests/it/zones/`, the parity table and what it leaves out,
  `crates/e2e/tests/it/phones/`.

## Commit

`feat(operations): copy from a phone to the Mac`

## Pre-flight

Checked against the other steps, the design and the code; each ruling binds this step.

- **The hold** (04/02): `ZoneRun` asks `Zones::files` once for each side and keeps its two `Side`s to its end: from the
  plan through the question, every file, the verify and step L. It is never dropped between two items, as each `open`,
  block and `look` is a turn of its own and the phone could be opened anew between them; every item's id would be
  `Changed` then. A cancel ends the run and the hold after step L. Unplugged or `Stuck`, the run ends by the table above
  at once. Test, `phones/copy_from.rs`: `events_that_fail_in_the_middle_of_a_copy_do_not_end_it` (between two blocks and
  while the question is open; the copy is whole, then the phone is opened anew).
- The order of refusals 05/01 relies on: a read-only zone, a missing item, into itself and the same folder end `Refused`
  before a question; a name, a size or a link refused is a line, and when nothing is left the run is `Done` without a
  question; too little space is a note, then each file's own `no-space`.
- `core.report.refused.link` is made here and is the only text for a link, from the Mac to a phone too (05/01, n7).
- `run` is called inside the engine's `catch_unwind`. A panic may leave a hidden file; nothing stands under a real name
  before its check.
- The composed rule gives a development build `ReadOnly` for every real phone.
  `a_development_build_never_changes_a_real_phone` is the test this plan may never lose.

## Notes from the implementation

The step is built in three parts, one commit each:

| Part | What                                                                                                             |
| ---- | ---------------------------------------------------------------------------------------------------------------- |
| A    | `ZoneExecutor` and its dispatch, the sides, how a run ends, the dry run, the plan and its question               |
| B    | the acts: `conflict.rs`, `copy.rs`, `place.rs`, `check.rs`, with `copy.rs` and `conflict.rs` of `tests/it/zones/` |
| C    | `parity.rs`, the composition in the app, the tests on the fake phone, the documents                              |

Part A, where the code differs from the text, or the text left it open.

- **`written_to` is set by `same_place`**, not by another `ItemId`: places are compared by it alone.
- **A refusal after the first act has words of its own**, `OPERATION_STOPPED` (`core.operation.stopped`): those of the
  reach say that nothing was done. `ZoneRun::refused` chooses them, `ZoneRun::ended` gives the run's end.
- **The facts of a destination that cannot be read** are told only after it was admitted and looked at: a volume says
  nothing of a folder that is not there, and the user is to read that it is missing.
- **An item of the Mac's is admitted before it is looked at**, by the disk's reach itself, as `admit_item` wants the
  item. One of a phone is checked plain, whatever the rule of the zones says: a plan only reads.
- **Whether the destination places by `Swap`** is asked before the plan (the disk is not asked), then `may_change`.
- **An entry of a zone that does not lie below its folder** ends the plan as `malformed`, as a folder that holds itself.
- What a plan cannot look at inside the destination is no conflict in the question, as in the disk's plan: act 3 looks
  again. A zone that stopped answering ends the run.
- `zones/plan/select.rs` and the question stand beside the disk's, whose code stays as it is: its passes take what the
  disk's walk found. The rules themselves (`check_name`, `check_size`, `case_clashes`, the words) are the core's.
- `every_other_operation_is_unavailable` is a unit test (`zones/tests.rs`), as it needs no written file.

Part B, the same:

- **Two texts are new.** `REPORT_FAILED_LEFT_UNLOCKED` (`core.report.failed.left-unlocked`), the words `LEFT_UNLOCKED`
  was to get; `REPORT_KEPT_RENAMED` (`core.report.kept.renamed`), the line of an existing item that was renamed for a
  copy that then did not take its name.
- **`t` is looked at again right before acts 7, 10 and 11**, by `same_place` with its kind, size and date, and the item
  found is the one admitted: a program that only touches the new file would fail its copy otherwise.
- "Still the one answered about" is the id and also the kind, the size, the date and the protection: in memory, as on a
  phone, a file written over in place keeps its id.
- **"At most 3 times" is the disk's count**: the third time the name is found taken the item fails without a question.
- **An unknown act is said by `core.report.unknown`**, then what may be left at the hidden name by its path: after a
  swap as the replaced file, unless it is the copy for sure, so that nobody deletes the old file as an unfinished copy.
- A zone lost at acts 2 and 3 ends the run without a line of the item: nothing of it was begun. From act 4 on it has
  one.
- `Changed` and `NotFound` are `skipped.changed` up to act 4, `failed.changed` after it.
- **A removal of the old file that ends the run** (no answer, or the reach refuses) leaves the new one copied: it is
  counted, then the run ends.
- Retry begins again at act 2, so the conflict is asked again unless it was answered for all.
- **A Retry takes the source anew** (ruled after part C): a permission that was mended changes the id of a file of the
  disk, so at the same place (`same_place`), with the same kind, size and date, the item as it is now is the source for
  acts 4 to 8 of that attempt, and for the removal of a move (04/09). With another id the date has to be known, else
  nothing tells that it is the same file. Any other difference is `skipped.changed`, and without a Retry the id has to
  be the planned one, and the item planned is the source, not the one found: renamed in its case alone, it is skipped.
- At most 1000 hidden names are tried, so a zone that calls every name taken does not hold the run.
- `make_room`, the rename of an existing item, is one function for a file and for a folder.

Part C, the same:

- **A typed path with `..`** is resolved by its words on a phone only. On a side of the disk the disk's own rule holds:
  only a real folder is climbed out of so, else the path stays as typed and the reach refuses it. It is the disk's own
  function, `executor::without_dots`.
- **Every item is looked at and judged before the first is walked**, so the progress names the items first.
- **An entry that does not lie in its own folder** ends the plan as `malformed`, not only one outside the item's.
- **`parity.rs` compares the questions and the last progress too**, and has a second table: a row for each difference by
  design that one disk can show, with the parts that differ. It showed one that nobody had named, on a side of the disk
  as the source, so for a copy to a phone (04/07): the question says the date of a source that may not be read, where
  the disk's says none.
- **A replug that the list tells as two changes ends the run** as gone, by the engine: the zone left its list. Only one
  told as a single change skips the item; its test keeps the thread that lists the phones busy for that.
- **The reason of a run that a silent phone ended** is the phone's silence or that its zone is gone, whichever the
  engine hears first: such a phone loses its storages' zones. The line of the file always says the silence.

After the review of part B:

- **What the run gave another name is remembered as what it placed is**: an existing item renamed to make room, and an
  old file kept under a visible name. A later item of the run that lands on one fails (`failed.exists`), whatever was
  answered for all. The disk's executor does not do so yet:
  [`operations-replace-for-all-reaches-a-renamed-item`](../../../known-issues/operations-replace-for-all-reaches-a-renamed-item.md).
- **A removal in step L that nobody answered is said by `core.report.unknown`** with the hidden name, and ends the run
  after the item's own line; so does a zone lost at the look before it, whose hidden file is said as left.
- Another program's file at the hidden name is neither removed nor said: the line would have its owner delete it.
- **The names of a folder are read once a run** for the free names, with what the run adds. The name chosen is looked
  at; one that is taken by then has them read again, once a run. A name the look finds counts as taken though the names
  read do not show it: they are compared without their Unicode form, and the zone finds either.
- **An item that appears after an answer for all is decided by it**, without a question, as on the disk.
