# 023/04/02 — The files of a phone

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-13 · **Modules:** core, mtp, testing, scripts, e2e,
docs

`PhoneFiles` is the phone's `ZoneFiles`: it reads, and it holds the three guarded acts (remove, rename, move), each with
its check in the same turn; the requests themselves are sent by one file, `acts.rs`, banned everywhere else. The design:
[`../00-design.md`](../00-design.md), "Phones as zones" ("Paths and handles"), "The operations" ("The deletion point").

**After this step** a saved list on a phone loads. Every operation on a phone is still refused: the app composes
`NoZoneOperations` (03/01), so none of the acts below can be reached.

## Consumes

- 04/01: `zone_acts`, the allowlist and the bans' test. 03/01: `ZoneFiles` and its types, `FIRST_BYTES`, `ZoneError`
  (`of`, `into_io`, `text`, `OnlySaid`), `zone_head`, `Zones::files`.
- 03/03: `Tree`, `Object { raw, listed, .. }`, the walk of a path in `PhoneFolders`, `distinct_names` over a folder;
  02/01: `same_name`, `phone_limits`, `encode_name`, `Property`; 02/03: `Session::turn`, `Turn::{ask, read, write,
  storages, handles, object, block}`, `Abilities`, `Epoch`, `ObjectSize`, "What an error of an act means"; 02/04:
  `PhoneZones`, `Shared`, `phone_key`; 02/02: `FakePhone` (`calls`, `fail`, `fail_at`, `when`, `cancel_at`,
  `add_on_phone`, `assert_kept`), `FakeUsbBus`, `Fault`, `PhoneOperation`.
- 01/01: `Op`, `Handle`, `ObjectInfo`, `StorageInfo`. 01/03: `probe/writing.rs` (`FencedTurn`) and the calls it sends.

## Files

- `crates/mtp/src/acts.rs` (new) — the three requests that change an existing object.
- `crates/mtp/src/tree.rs` — `Tree::put`.
- `crates/mtp/src/zones/hold.rs` — the hold of a run beside that of a listing; `crates/mtp/src/zones/keeper/tests.rs`.
- `crates/mtp/src/files.rs` (new), `files/reading.rs` (new) — `PhoneFiles` and its reader; `crates/mtp/src/folders.rs` —
  the walk of a path and the reading of a folder shared with `PhoneFiles`, not written twice; `crates/mtp/src/zones.rs`
  — `PhoneZones` answers `Zones::files`.
- `crates/mtp/src/probe/writing.rs` (release only) — its deletes, renames and moves go through `acts`, each with its
  `#[expect]`, right after its fence as before.
- `crates/mtp/tests/it/files/{mod,reading,acts}.rs` (new), declared in `main.rs`; `mod.rs` has `file_calls`.
- `clippy.toml`; `scripts/check-crate-deps.ts`, `scripts/check-crate-deps.test.ts`.
- `crates/e2e/tests/it/phones/lists.rs` (new, declared in `phones/mod.rs`); `phones/browsing.rs` — its test
  `a_list_on_the_phone_says_unreadable_and_the_macs_list_of_the_same_name_is_not_read` goes: the list loads now.

## Produces

### The phone's files

```rust
// crates/mtp/src/acts.rs: the only place that sends them, each called by files.rs alone (banned elsewhere)
/// `DeleteObject(handle, 0)`: a folder goes with everything in it, so the caller has just found it empty.
pub(crate) fn delete_object(turn: &mut Turn<'_>, handle: Handle) -> Result<(), ActError>;
/// `SetObjectPropValue(handle, 0xDC07)` with `encode_name(name)`.
pub(crate) fn set_file_name(turn: &mut Turn<'_>, handle: Handle, name: &str) -> Result<(), ActError>;
/// `MoveObject(handle, storage, parent)`; `None` is the root, sent as `0`.
pub(crate) fn move_object(turn: &mut Turn<'_>, handle: Handle, storage: u32, parent: Option<Handle>)
    -> Result<(), ActError>;

// crates/mtp/src/tree.rs
impl Tree {
    /// One object as the phone has just said it, after an act of ours: its new name or its new folder.
    pub(crate) fn put(&mut self, parent: Option<Handle>, object: Object);
}

// crates/mtp/src/files.rs
/// The files of one storage of a phone, for the operations.
pub(crate) struct PhoneFiles { /* the phone's shared state and the storage */ }
```

`PhoneZones::files(key)` is `Some(PhoneFiles)` for a storage of a ready phone, `None` otherwise; like `source`, it takes
the list's lock alone and asks nothing of the phone.

**The hold of a run.** `PhoneZones::files` makes one `PhoneFiles` for each side of a run, and the `PhoneFiles` holds its
phone's session (03/03, `zones/hold.rs`) from its first question until it is dropped: with the end of the run, whatever
the end, its cancel included, and through every question to the user. So a phone whose events fail in the middle is
opened anew only after the run, by the wake the last hold's drop sends. A list read by `zone_head` holds it the same
way, for as long as its file is open.

- **No limit.** The 5 000 questions of a listing (`PUT_OFF`) are not a run's: they are blocks of 4 MiB here, and a copy
  that was cut cannot begin again by itself.
- **Listings go on beside a run.** In 03/03 no listing begins once the phone is to be opened anew, so that they cannot
  put it off one after another. While a run holds the session they are let in again: else the other panel would wait for
  the whole copy. `Hold` therefore counts the runs apart from the listings.
- **A run may take the hold while the reopening only waits.** Once the session is being closed, the first question waits
  for the next one (`PhoneSource::another_session`) as a listing does; nothing was done yet, so nothing is lost.
- **What the user sees late** on a phone that nobody hears, until the run ends: a card that came or went has its tab or
  loses it only then; a file made, renamed or deleted on the phone is seen when its folder is listed again, not before.
  The free space follows our own acts as ever.
- **What ends a run at once all the same.** The hold only keeps `commander-phones` from closing the session by itself. A
  `Stuck` session and a pulled cable end it under the hold: the next question is refused unsent, the run ends in the
  words of its tables, and the phone is opened anew or leaves the list without waiting for the run's thread. The hold of
  an ended session counts for nothing.

**The id.** `<epoch>:<handle>`, the root's `<epoch>:<storage>:root`: every storage has a root at the same path, and no
handle tells them apart. An act on an item of an earlier epoch is `Changed` before any request.

**"Still itself"** (`same_object`, the one check every act uses): `GetObjectInfo(handle)`; `InvalidObjectHandle` is
`NotFound`; the raw name the tree remembers for the handle (`Tree::given`, which an event does not drop), the parent,
the kind and, for a file, the size (the property over 4 GiB) and the date must be the item's, else `Changed`. The raw
name and not the listed one, so the second of two equal names is itself although it is listed with a number.

**Which object is listed before its delete** (the first of the design's four rules): every one but a file that is a file
by the item, by the tree **and** by the phone's answer in `same_object`. `same_object` compares the kind, so an item the
phone calls another kind by now is `Changed` and nothing is sent; what is a folder by either is never deleted without
its list. The list is `Turn::handles`, every number of it: one that can be no handle counts, and a list that is refused,
cut or longer than its count is no empty folder: the delete is not sent.

**The names of a folder, read in this run** (`PhoneFiles::names`, the one function behind every check of a taken name
and behind `look` and `children`). `PhoneZones::files` makes a new `PhoneFiles` each time and a run asks once for each
side, so what one has read, it has read in this run; nothing of the tree's names counts before. In the turn of the
caller:

1. `GetObjectHandles(folder)`, always.
2. The names are still good when this `PhoneFiles` read them all **in this epoch**, the handles are those of that
   reading with our own acts since (what we made, renamed, moved, removed), and no event named the folder or anything in
   it since the reading began (`Tree::mark`). A replug can give the same numbers to other files, so the epoch is
   compared first.
3. Else a **new reading**, of every name, whatever an earlier one knew: `GetObjectPropList(folder, 0xDC07, depth 1)`
   when the phone can and the folder is not the root; else, or when it is refused, one `GetObjectInfo` per handle; so is
   a handle missing from the list. Within one reading no handle is asked twice: the infos `children` needs are the same
   ones. An object an event names while the reading runs is asked by its info once more before the act. A list that
   cannot be read is `Silent`, and nothing is sent.
4. A name that is not the tree's makes the object be asked by its info and put anew.

Each name is folded once a reading, `folded` (02/01, opened to the crate here), and compared so: it is what `same_name`
compares, and a folder of 10 000 names is not folded again for each file sent.

**Two entries of one file** (a storage that ignores case; "Paths and handles" in the design): each is itself by its own
handle and raw name. `look` and `children` fill `ZoneItem` from the same names: `one_file_with`, the listed names of all
other objects of the folder that are `same_name` with another raw name; `twins`, those with exactly its raw name;
`own_name`, whether it is listed under its raw one. What is done about it is the executor's (04/06 to 04/10). After a
`remove` of one the other may be `NotFound`, be refused, or be "removed" as well and listed on; each is an answer like
any other. A folder that still lists it is `NotEmpty` and stays: we cannot tell it from something new. How long that
lasts is not known (01/03).

**One place under two paths** (`ZoneFiles::same_place(a, b)`, by the ids alone until this step). On a storage that
ignores case `DCIM/Camera` and `DCIM/camera`, or two folders of exactly one name, can be two entries of one folder, so
`Camera/x` and `camera/x` one file with two ids, each alone in its folder. `PhoneFiles`: the ids are equal, or the paths
have as many components and at each depth the two raw names (`Tree::given`; the listed one where the tree knows none)
are `same_name`. A name listed as `Object <handle>` is one with itself alone, as the raw one may be empty. It asks the
phone nothing. Too many matches only refuse. The plan of 04/04 is its caller.

**What `look` finds** is named as it is listed: `ZoneItem.path` is the folder joined with its listed name, whatever form
or case the path asked had. A name is looked for among the listed ones exactly, then by `same_name` among the listed and
the raw ones: the second of two equal names still stands in the way of a new `a.jpg` when the first is gone.

| Call                 | In one turn, in this order                                                                                                                                                                                                                                                                                             |
| -------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `facts`              | `GetStorageInfo`. `device`: the phone's key (`phone_key`). `read_only`: the storage says so, or `SendObject` or `DeleteObject` is missing. `limits`: `phone_limits()`, and a largest file of 4 GiB − 2 without `GetObjectPropValue`. `placing`: `Rename` with `SetObjectPropValue`, else `Direct`. `keeps_dates`: the session's |
| `look(path)`         | from the root, for each component: `names` of the folder; the name found exactly, else by `same_name`, the lowest handle of several; then the info of the item itself. The root asks nothing                                                                              |
| `children(folder)`   | `same_object(folder)`; `names`; the infos not known; the listed names of 03/03                                                                                                                                                                                                                             |
| `remove(item)`       | 1 the epoch · 2 `same_object(item)` · 3 unless a file by all that is known: `GetObjectHandles(storage, all formats, item)`, any number in it is `NotEmpty` (04/05 adds a check here for what we made ourselves) · 4 **`DeleteObject`** · 5 the tree forgets it; after the turn `Shared::refresh_storages`, for the space shown                                                                                                                                          |
| `rename(item, name)` | 1 the epoch · 2 `same_object(item)` · 3 `names(parent)`; a child that is not `item` and is `same_name` is `Exists` · 4 **`SetObjectPropValue`** · 5 `GetObjectInfo(item)`: the name read back must be `name`, else `OnlySaid`, and so when this question is refused; `Tree::put`                                      |
| `move_to(item, to)`  | 1 both epochs, one storage, the item's listed name its raw one (else `Unsupported`) · 2 `same_object(item)` · 3 `same_object(to)` unless the root, a folder · 4 `names(to)`; a `same_name` is `Exists` · 5 **`MoveObject`** · 6 `GetObjectInfo(item)`: its parent must be `to`, else `OnlySaid`, and so when this question is refused; `Tree::put`           |

- **The act is the request right after its last check**, in the same turn. Nothing is sent twice. The turn's token is
  one of `PhoneFiles`' own that is never set: these calls take none, and an act is not cut in the middle (02/03).
- The three go by `Turn::act` and `act_with` (02/03). `ActError::NotDone(Refused)` is a refusal, by the codes below.
  **`ActError::Unknown` is never one**, also when the phone did answer with a code (`0x2012` deleted a part, `0x2002` of
  a delete or a move says nothing): `Unconfirmed` to the caller, which says "unknown", while the session goes on.
  `Link(Gone)`, and `Link(Failed)` of a phone the bus no longer lists (02/04's `Shared::is_there`: so it was when the
  first phone left USB by itself), are `Gone`; every other `Link(_)` and `Malformed` are `Unconfirmed`. After either the
  act may be done or not, and the caller says "unknown".
- **An item listed under a name that is not its own** (the second of two equal names, `Object <handle>`) is not moved:
  `MoveObject` keeps the phone's name, so it would land under another one than the one asked about. Its `own_name` is
  `false`; `move_to` answers `Unsupported` and sends nothing; 04/10 gives it its listed name first.
- Rename and move are `Unsupported`, with no request, without their ability; `swap` and `copy_within` are the trait's
  defaults; `write_new` and `make_folder` answer `Unsupported` until 04/05.
- Response codes: `ObjectWriteProtected`, `StoreReadOnly`, `AccessDenied` → `PermissionDenied`; `StoreFull` → `NoSpace`;
  `ObjectTooLarge` → `TooLarge`; `InvalidObjectHandle` → `NotFound`; `StoreNotAvailable` → `Locked` only when the phone,
  asked again, has no storage at all (03/03), else `Failed { kind: "store-not-available" }`, the phone staying `Ready`;
  `PartialDeletion` comes only as `Unknown`, so it has no words of its own; another → `Failed { kind: "mtp-<hex code>"
  }`.

**Reading.** `open(item)`: `same_object(item)`, then a reader that ends at exactly `item.size`:

- **A file of 0 bytes is asked for a byte by `open` itself**, in the turn of `same_object`: `GetPartialObject64(item, 0,
  1 byte)`, or `GetObject` without the ability. A refusal is `open`'s error, a byte that comes is `Changed`, and only
  then is there a reader, at its end from the start. An entry whose file is gone may say 0 bytes, and a reader that ends
  at once would never have asked. So an opened file was always read or is about to be.
- With `GetPartialObject64`: **first at most `FIRST_BYTES` (64 KiB, 03/01)**, then blocks of 4 MiB (`READ_BLOCK`, 02/03)
  from there, each a turn of its own, the token looked at before each. A proof (04/06) reads the first alone and drops
  the reader, so it costs no more than 64 KiB; a larger file pays one small request. A block that is empty or short
  before the size is reached is `Changed`: the file shrank, and a short copy must never pass for a whole one. The epoch
  is compared in every block. Nothing is asked from past `item.size`; of a file that shrank behind our offset a phone
  may give zeros and call it done (02/02), which no reader can tell: so a read to the end proves no unchanged file, and
  who copies asks the item again after it (act 8 of 04/04, act 6 of 04/10).
- Without it: one `GetObject`. `Turn::read` pushes and `Read` pulls, so a thread `commander-phone-read` holds the turn
  and hands on its blocks through a channel of one. A reader dropped early closes the channel: the thread's closure
  answers `Break`, the session recovers (02/03), and the drop waits for the thread, so the next question gets its turn.
  Nothing else may be asked of that phone while such a reader lives. A proof of a file over 64 KiB is then a read broken
  off, about 1.3 s of recovery on the first phone (01/03, `cancel`), which has the ability. The thread's work is inside
  `catch_unwind`; a channel closed before `item.size` bytes came and without an error is `Failed`, never an end of the
  file.
- A file said to be `0xFFFF_FFFF` bytes by a phone without `GetObjectPropValue` has no size we can check a copy by:
  `open` answers `Unsupported` and reads nothing.
- A failure is `ZoneError::into_io`.

### The bans

`clippy.toml`, with the words of 04/01: `commander_mtp::acts::{delete_object, set_file_name, move_object}`. Tried on
2026-12-12: a function of a private module is refused inside its own crate. The script closes what a lint cannot see,
the same request sent by hand:

```ts
// scripts/check-crate-deps.ts
// DELETION_POINT_ALLOWLIST, new:
['crates/mtp/src/files.rs', 3], ['crates/mtp/src/probe/writing.rs', 3],
/** Every request that changes a phone, by the arm of `Op::changes` in `crates/mtp/src/codes.rs` and no list of its own,
 * named in a call of a turn outside `crates/mtp/src/acts.rs`. The writing probe and the session's own tests may send
 * what makes or writes an object, never one of the three. */
export const findPhoneActViolations = (files: readonly SourceFile[]): Violation[];
```

It reads the code with comments and strings blanked (`blankNotCode`) and matches
`\.\s*(?:act|act_with|ask|ask_plainly|read|read_all|read_as|write|write_plainly)\s*\(\s*(?:\w+\s*::\s*)*(?:DeleteObject|SetObjectPropValue|MoveObject)\b`
in `crates/mtp/src/`; asking the abilities about an operation is no match.

**The proof**, run by the implementer and written in this step's report, not committed: one line in
`crates/mtp/src/folders.rs` for each function of `acts`; Clippy refuses each of the three by its name. What stays in the
repository is the guard's own test over `clippy.toml` and over sources that must be refused.

## Tests

`crates/mtp/tests/it/files/acts.rs`, on `FakePhone`, negative. Each asserts the whole of `file_calls(&phone)` after the
setup, so that the request that changes is absent. `file_calls` is `calls()` without `GetStorageIds` and
`GetStorageInfo`, which `commander-phones` asks whenever it gets its turn:

- in `zones/keeper/tests.rs`, the hold: `events_that_fail_in_a_run_do_not_end_its_session` (between two blocks, more
  than `PUT_OFF` of them too), `a_listing_beside_a_run_is_let_in_though_the_phone_is_to_be_opened_anew`,
  `the_end_of_a_run_lets_the_phone_be_opened_anew` (done, failed and cancelled),
  `a_run_that_begins_as_the_session_closes_waits_for_the_next`, `a_stuck_session_and_an_unplug_end_a_run_at_once`
- `an_item_of_an_earlier_connection_is_changed_and_nothing_is_sent` (`replug`: the same handle is now another file)
- `an_item_renamed_moved_rewritten_or_gone_is_never_removed` (a table: `Changed` ×3, `NotFound`)
- `a_folder_that_gained_an_item_is_never_deleted` (added between `children` and `remove`)
- `what_is_called_another_kind_by_now_is_never_deleted` (`mistake_kind`, a full folder and a file)
- `a_folder_whose_list_is_refused_or_broken_is_never_deleted` (`Refuse`, `TrailingBytes`, `Malformed`)
- `a_rename_and_a_move_beside_a_broken_list_send_nothing` (the list of handles and the list of names, each with
  `Refuse`, `TrailingBytes`, `Malformed`: read as empty, they would mean a silent replacement; a refused list of names
  falls back to the infos)
- `a_name_taken_on_the_phone_since_the_panel_listed_it_is_seen` (a rename and a move; listed through `PhoneFolders`,
  then `rename_on_phone` to another case of the target's name, its event held, and never sent: `Exists`, nothing sent,
  the file there keeps its bytes)
- `a_folder_that_lists_a_number_that_is_no_handle_is_never_deleted`
- `a_move_into_a_folder_that_is_another_by_now_is_not_sent` (renamed, moved, a file; `when(GetObjectInfo, 1)`)
- `the_other_handle_of_a_deleted_file_is_not_found_or_refused_and_its_folder_stays` (each `Leftover`)
- `a_rename_onto_another_case_of_a_name_is_refused_before_it_is_sent` (`ignoring_case`: the other file keeps its bytes)
- `a_rename_onto_the_same_name_in_another_form_of_its_accents_is_refused_before_it_is_sent`
- `a_move_onto_another_case_of_a_name_is_refused_before_it_is_sent`
- `a_move_to_another_storage_is_unsupported_and_sends_nothing`
- `an_item_listed_under_a_number_is_not_moved_and_nothing_is_sent`
- `the_second_of_two_equal_names_stands_in_the_way_of_the_name` (the first gone: `look` finds it, a rename is `Exists`)
- `without_its_ability_an_act_sends_nothing`
- `a_refused_act_is_not_unknown` (`Refuse` with each code of 02/03's list), `a_refusal_in_part_is_unknown` (`0x2012`,
  `0x2007`, `0x2002` of a delete and of a move; the session goes on)
- `an_act_whose_result_is_not_seen_is_only_said` (a rename and a move of an entry without its file that is `Unknown` by
  then, `Refuse` of the `GetObjectInfo` that follows: `OnlySaid`, never a refusal)
- `a_lost_answer_is_silent_and_never_sent_again` (each act: the request once in `calls()`)
- `a_write_protected_object_is_permission_denied`

positive, the recorded order, each after a `look` into the folders by the same `PhoneFiles`, so that the names are read
already (`Set…` is the fake's `SetPropertyValue`; every test on the fake ends with `assert_kept()`):

- `a_file_is_asked_about_right_before_it_is_deleted`: `GetObjectInfo(h)`, `DeleteObject(h)`
- `a_folder_is_found_empty_right_before_it_is_deleted`: `GetObjectInfo(h)`, `GetObjectHandles(h)`, `DeleteObject(h)`
- `a_rename_looks_at_the_folder_right_before`: `GetObjectInfo(h)`, `GetObjectHandles(parent)`, `SetObjectPropValue(h)`,
  `GetObjectInfo(h)`
- `a_move_looks_at_the_target_right_before`: `GetObjectInfo(h)`, `GetObjectInfo(folder)`, `GetObjectHandles(folder)`,
  `MoveObject(h, folder)`, `GetObjectInfo(h)`
- `two_paths_of_one_folder_are_one_place` (`Camera/x` and `camera/x`, another form of an accent, the folder's twin
  listed as `Camera (2)`: yes; `Camera/x` and `Camera/y`, two names without a character: no; nothing is asked)
- `the_names_are_read_once_in_a_run` (two renames in one folder: one list of names, then the handles alone),
  `a_changed_handle_list_reads_the_names_again`, `an_event_in_the_folder_reads_the_names_again` (both in a folder, at
  the root and without the lists: a name asked by its info before is asked again, and another case is `Exists`),
  `a_replug_whose_handles_keep_their_numbers_reads_the_names_again` (`keeping_handles`: a new file after it, beside one
  renamed meanwhile to another case: `Exists`), `an_event_while_the_names_are_read_asks_that_name_again`,
  `another_run_reads_the_names_again`, `at_the_root_and_without_the_lists_each_name_is_asked_by_its_info`,
  `our_own_act_does_not_read_the_names_again`
- `two_entries_of_one_file_name_each_other` (two and three of them), `twins_name_each_other`,
  `a_numbered_item_has_not_its_own_name` (also after the first twin is gone)
- `a_move_to_the_root_names_it_zero`, `a_change_of_case_renames_the_item_itself`
- `a_renamed_item_is_found_under_its_new_name_and_can_be_renamed_again` (the tree took the new name)
- `the_second_of_two_equal_names_is_removed_by_its_own_handle`

`crates/mtp/tests/it/files/reading.rs`, negative: `a_file_that_shrank_fails_and_is_never_whole` (within the block asked:
it comes short), `a_replug_between_two_blocks_is_changed`, `an_unplug_between_two_blocks_is_gone`,
`a_cancel_stops_before_the_next_block`, `a_reading_thread_that_ends_early_is_never_a_whole_file`,
`a_reader_dropped_early_leaves_the_session_usable`, `a_locked_phone_has_no_files`,
`a_file_of_unknown_size_is_not_opened`, `an_entry_of_0_bytes_without_its_file_is_not_opened` (`Leftover::Refused`, with
and without the partial read), `an_empty_file_that_gives_a_byte_is_changed` (`ignoring_case`; `add_on_phone` of 3 bytes
under another case inside `when`, both ways); positive: `an_empty_file_is_opened_by_one_read` (`GetObjectInfo`, one
`GetPartialObject64` of 1 byte or one `GetObject`, then nothing), `reads_64_kibibytes_then_blocks_of_4_mebibytes` (a
file of 64 KiB, one byte more, over 4 MiB), `a_reader_dropped_after_its_first_bytes_asked_for_no_more`,
`reads_whole_without_the_partial_read`, `reads_past_4_gib_by_the_property` (a sparse node),
`another_listing_gets_its_turn_between_two_blocks`, `looks_up_a_path_by_the_phones_rule_of_names`,
`the_facts_follow_the_abilities` (a table).

`scripts/check-crate-deps.test.ts`, negative: `refuses a phone act sent outside its file` (each of the three, across
lines, with `Op::` and without), `refuses a lost ban` grows to all seven; positive: `accepts asking the abilities about
an act`, `accepts a comment that names an act`.

`crates/e2e/tests/it/phones/lists.rs`, the engine over `PhoneZones` on a `FakePhone`, positive:
`a_saved_list_on_the_phone_selects_its_names`.

## Checks

- `cargo nextest run -p commander-mtp -p commander-core`
- `npm run test:e2e:core` (every golden unchanged)
- `npm run test:scripts`, `npm run check:crate-deps`, `npm run check:machete`
- `npm run lint:rust`; once with each line of "The proof", its refusals in the report
- `cargo clippy -p commander-mtp --release --all-targets -- -D warnings` and `cargo nextest run --release -p
  commander-mtp probe::writing` (its tests on `ScriptedLink`; no phone): compiled only there

## Docs

- `docs/restrictions/deletion-safety.md`: "One single deletion point" — the three bans more, the script's check, the
  allowlist's rows (the probe's with its fence); a new section "On a phone": what is asked right before each act, that a
  folder's delete takes what it holds, so it is found empty in the same turn, and that what an app on the phone adds in
  that instant is lost with it.
- `docs/architecture/README.md`: the crate table (`commander-mtp`), `PhoneFiles`. `docs/quality.md`: the bans' list and
  the guard's new check.

## Commit

`feat(mtp): the files of a phone, each act checked in its own turn`

## Pre-flight

Checked against the other steps, the design and the code; each ruling binds this step.

- Ruled after 03/03: work of several turns holds the session; the steps after this one name where. A run on a phone that
  is not heard learns of no change by an event, so "no event named the folder" in "The names of a folder" says less
  there: a name changed under the same handle between two acts is seen only when the list of handles changes too. That
  is the case the design already leaves open for an event that comes late or never.
- The script's check reads the tests of `crates/mtp/src` too: 02/03 keeps the three operations out of its own, and the
  probe's go through `acts` here.
- A delete frees space, so `remove` asks for the storages again; the tests compare `file_calls`, never `calls()` whole,
  wherever a write or a delete came before.
- The tree must take a new name or folder from our own act (`Tree::put`): events of our acts do not come, and 04/06's
  second rename looks for the item under the first one's result.
- The fake phone refuses a name that a **folder** has in another case (`0x2002`), which nobody measured, and lists the
  entry of a new folder all the same (02/02). No step relies on it: the names read in the turn answer `Exists` before
  anything is sent, and each test of another case, for a folder too, asserts that no request that changes was sent.
- 03/03's number kept for the session makes a listed name differ from the phone's: every check goes by the raw name and
  the handle, and a move of such an item is refused here rather than landing under a name nobody saw.

## Notes from the implementation

The step lands as two commits. **A** (`feat(mtp): read the files of a phone, held for a whole run`) is what only reads:
the hold, `PhoneFiles` with `facts`, `look`, `children`, `same_place` and `open`, `names` and `same_object`, and the
saved list. **B** is what changes the phone: `acts.rs`, the three acts, the bans, the script's check, the probe and the
proof. After A `remove`, `rename` and `move_to` answer `Unsupported` and send nothing.

Part A, where it differs from the text or the text left it open:

- **A phone that nobody hears** (its events failed, or it does not offer `0x4007`) has the names of the folder an act
  lands in read anew at every question, not only when the handles change: decided inside `names`, from the session's
  trees, so no act can forget it. This replaces the first ruling of "Pre-flight" for such a phone. An act there costs
  one list of the names more. The folders above it on the path of a `look` go by this run's reading
  (`names_on_the_way`, never for an act); each is asked by its info whether it is still itself.
- `names` and `same_object` take the caller's `Turn`, so an act calls them in its own. A `Names` answers for a name
  (`same_as`: every entry in its way, by the raw and the listed name) and for an item (`others_of`).
- **The tree remembers the folder too** (`Tree::given`: the folder, the raw and the listed name). An item whose path is
  no longer the one its handle was listed at last, one of its folders included, is `Changed` before any request: else a
  file renamed on the phone and listed anew by the other panel would pass for the one that was looked at. So after a
  folder is renamed or moved by an act, what was looked at below it must be looked at again.
- `Tree::put` is here already: an object asked again by its info is put anew by it (rule 4 of "The names of a folder").
- An event heard while the names are read has its object asked once more whatever folder it was in, as a new file is in
  no list yet. Of equal names without a known kind the info is asked too: the place of a number depends on the kind.
- The names and the hold belong to one `Held`, one per session, so no name outlives a session. After a replug a
  `PhoneFiles` goes on with the new plug of its zone's key, where each item looked at before is `Changed`. A phone that
  is not ready is not tried again by a run.
- **The hold** has three states: not wanted, waited for, begun. `commander-phones` looks once more inside the turn in
  which it closes the session, so a run that came in between keeps it. A listing that waits already for the next session
  is let in when a run begins, within a slice of 250 ms.
- `0x2008` has the storages asked as `0x2013` has: a phone without any is `Locked`. With others it is `mtp-2008`.
- `children` of a folder of which the phone names something and nothing is left is `Failed`, never empty, as a listing.
- `facts` says `copies_within: false` until 04/10 and `keeps_dates: None` until 04/05.
- **The read in one transaction** begins with the first `read`, not with `open`. Its last bytes are handed on only after
  the phone's answer. Its drop has a token of its own that cuts a silent phone. While it lives every other question of
  the same `PhoneFiles` is refused at once (`a-file-is-being-read`), as it would wait for its own caller.
- What the two sides share is `folders/objects.rs`. The tests of the hold are in `zones/keeper/tests/runs.rs`, those of
  the names in `crates/mtp/tests/it/files/names.rs`. `reads_past_4_gib_by_the_property` starts one block before 4 GiB,
  inside the crate: the whole file takes the fake most of a minute.
- `FakePhone::with_content` gives a file the bytes of a test: the saved list needs a text.

Part B, where it differs from the text or the text left it open:

- **The root's id names its storage** ("The id"): with one id for every root a move to the card's root would have landed
  in the root of the item's own storage. Whether an item or a folder is of another storage is known from its id, or from
  the tree that listed its handle, before anything is asked; `move_to` says `Unsupported` then, the other two `Changed`.
- **An act marks the tree** (`Tree::acted_on`), in the turn of the act, also when nobody knows its end. A listing that
  began before and ends after it leaves that object as the act left it. For every other `PhoneFiles` the mark is as an
  event: the names of that folder are read again, as a run has one for each side.
- **The names follow our own act** (`Held::follow`) and are not read again, unless an event named the folder or
  something in it since they were read, the act's own time included: then they are forgotten.
- **An act nobody knows the end of** leaves nothing known: the object is forgotten in the tree, and the names of the
  folders it touched with it.
- After the act the object must be in its folder **and** under its name, after a rename as after a move, else
  `OnlySaid`. When that question is lost, not refused, the answer is `Unconfirmed` (`Gone` of a phone that left), never
  `Silent`.
- A rename compares the item's entry among the names just read with the answer of `same_object`: one renamed or moved
  between the two questions is `Changed`.
- A folder is listed before its delete also when only the tree calls it a folder. What the tree does not know goes by
  the item and the phone's answer.
- The root, a name that is none (empty, `.`, `..`, with a `/` or NUL, no text) and one too long to say are
  `Unsupported`, nothing asked.
- `StoreNotAvailable` (`0x2013`) in answer to an act is `Unconfirmed`: by 02/03 it says nothing of the act. The words
  above are those of a question.
- **The guard reads all of `Op::changes`**, so a send by hand is refused too. 04/05 puts its requests into `acts.rs`, or
  gives its file to the guard's `PHONE_WRITERS`.
- The probe's three go through `Turn::acted` of `probe/turn.rs`, which gives the plain error: what a refusal means is
  what the probe measures.
- `FakePhone::list_a_number` makes a folder list a number that can be no handle. The tests of an act beside a listing
  and beside an event are in `zones/keeper/tests/acts.rs`, as they need the keeper's hands.

After the review of part A:

- **Every event heard up to the end of a reading is in it.** What an event named is asked once more until no new one
  came; an event that names the folder itself has it read again from its handles on. After 8 rounds without an end the
  answer is `Changed` and nothing is sent. A quiet phone is asked nothing more.
- `look` tries the next entry of the same name when the first is gone by the time its info is asked.
- A listing that began before an event does not give the object's old name back to the tree (`Tree::fill`).
- The questions and acts without a token (`facts`, the three acts) wait for their turn as long as whoever has it works;
  each question of that work has its limit. One run at a time never waits for itself so.
- A test that hangs fails after two minutes (`.config/nextest.toml`); the probes of a real phone are never cut.

After the review of part B:

- **On a phone that nobody hears the item is asked once more**, after the names and right before the request of a rename
  and of a move: no event says there that it got another name while the names were read, and a move would land under
  that name, perhaps over a file. One request more, there alone.
- **An event on the item or on the target folder refuses no act by itself** (`names_for_an_act`): a phone may name a
  folder each time something lands in it, and a long move would lose items. What was named since it was looked at is
  asked again, and only a true difference is `Changed`. An event heard during that question has the names looked at
  again, so every event heard up to the last answer before the request counts. All of it shares the 8 rounds of one
  reading; after them the answer is `Changed`, nothing sent. The rounds count events from anywhere on the phone.
- **Names known already are good up to the moment before the handles were asked.** An object that came while they were
  answered is in no list yet, so its event names nothing the run knows: an act asks for the handles again then.
- **A delete has the same rule** (`found_fit_to_go`): what came into a folder while its empty list was answered, its
  event heard, would go with it. So the item and the list are asked again, within the same 8 rounds, when anything was
  heard meanwhile; of a file, when the event named the file.
- When the events fail in the middle of an act, names taken before that are read anew: the one that was lost may be of
  the name.
- The guard also refuses any mention of a delete, a rename or a move outside `acts.rs`, the tests and six sources that
  only speak of them (`PHONE_ACT_NAMERS`), so an operation in a variable is seen where it is named.
