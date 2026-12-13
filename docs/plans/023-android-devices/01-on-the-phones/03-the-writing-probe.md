# 023/01/03 — The writing probe

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-12 · **Modules:** mtp, docs

What a real phone does when it is written to: dates, rename, move, edit, two names that differ in case, a cancel, an
unplug, the speed. The second `#[ignore]`d test, run by hand. **It writes only in a new folder it makes inside a folder
the user made for it, removes only the objects it made itself, by their handles, and exists only in a release build.**

**The step stops before the first run**: the implementer builds the probe, passes the checks and reports that it is
ready; the controller asks the user for the go-ahead and for the folder; only then does anything open the phone. No
go-ahead is no run: the step is committed with the probe unrun and its status ⏸ hold, the design's assumptions stand,
and no build that writes to a phone is given to anyone until it has run. The design:
[`../00-design.md`](../00-design.md), "Implementation" ("Measured first", "The protocol", "Paths and handles", "The
reach").

## Consumes

01/01: the codec (`Encoder` too), the container, the datasets, `Handle`, `Op`, `MORE`, `FORMAT_UNDEFINED`,
`FORMAT_FOLDER`, `UsbLink`. 01/02: `Turn` (`recover` too), `Limits`, `MtpError`, `Property`, `ScriptedLink`, `Report`,
`Value`, `Asked`, `the_phone`. 01/02's run: reading works with the screen locked, the largest file read had 4 MB and the
largest folder 219 entries; so writing with the screen locked, a big file both ways and 1 000 entries are this step's.

## Files

- `crates/mtp/src/session/turn.rs` — `write`. `crates/mtp/src/error.rs` — `SourceEnded`.
- `crates/mtp/src/datasets.rs` — `NewObject`.
- `crates/mtp/src/probe.rs` — `What::Write`, the parts, the test `writes_in_its_own_folder`;
  `crates/mtp/src/probe/fence.rs` (new) — what may be touched, pure, in every test build;
  `crates/mtp/src/probe/writing.rs` (new, `#[cfg(not(debug_assertions))]`) — the runs.
- `fixtures/mtp/recorded-*.hex` — below.
- `docs/plans/023-android-devices/00-design.md`, this plan's `readme.md`, `docs/testing.md`,
  `docs/restrictions/deletion-safety.md`.

## Produces

```rust
// crates/mtp/src/error.rs: `SourceEnded`, the reader failed or gave fewer bytes than the size said

// crates/mtp/src/datasets.rs
/// What we say of a new object. `size: None` is a folder. The date is the protocol's text here, as the probe sends forms
/// the app never does; the app will give it 02/01's `written_date`.
pub(crate) struct NewObject<'a> { pub(crate) name: &'a str, pub(crate) size: Option<u64>,
    pub(crate) modified: Option<&'a str> }
impl NewObject<'_> { /// The `ObjectInfo` of `SendObjectInfo`, the size `MORE` when it does not fit a `u32`.
    pub(crate) fn encode(&self) -> Result<Vec<u8>, MtpError>; }

// crates/mtp/src/session/turn.rs
impl Turn<'_> {
    /// An operation with exactly `size` bytes of `data` for the phone; `written` gets each block's bytes once taken.
    pub(crate) fn write(&mut self, op: Op, params: &[u32], size: u64, data: &mut dyn Read,
        written: &mut dyn FnMut(u64)) -> Result<[u32; 5], MtpError>;
}
```

- **`write`**: the header and the first bytes in one transfer, 512 KiB at most each; only the last is short; a phase
  that fills its packets ends with an empty transfer; a size of 0 is the header alone. A phase longer than a `u32` has
  the length `MORE`. A reader that fails or ends early recovers (01/02), then `SourceEnded`: a short object is never
  left as if whole. The `cancel` part below stops a send by such a reader, the way the app's own cancel will.

```rust
// crates/mtp/src/probe/fence.rs
/// Every act of the writing probe is asked here first. It knows the storage, the probe's own folder and what it made.
pub(crate) struct Fence { /* storage, user_folder, own: Option<Handle>, made and deleted: BTreeSet<Handle> */ }
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Fenced { /// The target is not one the probe made in this session.
    NotMade, /// The new place is not its own folder or a folder it made.
    Outside, /// The folder is not empty: deleting it would delete what is inside.
    NotEmpty }
impl Fence {
    pub(crate) fn new(storage: u32, user_folder: Handle) -> Self;
    /// The one thing made outside: its own folder, in the user's, once.
    pub(crate) fn may_start(&self) -> Result<Handle, Fenced>;
    /// As `made`, for the own folder.
    pub(crate) fn started(&mut self, own: Handle, name: &str, info: &ObjectInfo, before: &[u32]) -> Result<(), Fenced>;
    pub(crate) fn may_put_into(&self, folder: Handle) -> Result<(), Fenced>;
    /// Taken as made only when the phone's own answer about `object` has the name and the parent just sent and it was not
    /// in that folder before; else `NotMade`, and it is never touched again.
    pub(crate) fn made(&mut self, object: Handle, sent: (&str, Handle), info: &ObjectInfo, before: &[u32])
        -> Result<(), Fenced>;
    pub(crate) fn may_change(&self, object: Handle) -> Result<(), Fenced>;
    /// `children`: what the phone listed in it right before; a file has none.
    pub(crate) fn may_delete(&self, object: Handle, children: &[u32]) -> Result<(), Fenced>;
    pub(crate) fn deleted(&mut self, object: Handle);
    /// What is left to delete, the latest first, its own folder last.
    pub(crate) fn left(&self) -> Vec<Handle>;
}
/// The folder the user named, checked: one folder at the storage's root, holding nothing but the probe's own earlier
/// folders (`commander-probe-<n>`).
pub(crate) fn user_folder_is_fit(names: &[String]) -> bool;
pub(crate) fn own_name(names: &[String]) -> String;       // `commander-probe-<n>`, the first free `n` from 1

// crates/mtp/src/probe/writing.rs, release only
/// The only place of the probe that sends an operation that changes; each passes the fence right before it is sent.
struct FencedTurn<'a> { turn: Turn<'a>, fence: Fence }
```

**How it is run.** `COMMANDER_PROBE=write`, `COMMANDER_PROBE_FOLDER=<the folder's name>` and
`COMMANDER_PROBE_PART=<a part below>`; one missing, and the test fails with how to run it and opens nothing. A debug
build has no such test. The folder is a plain name, exactly one folder of that name at the first storage's root, and
`user_folder_is_fit`; else the probe says which of these failed and stops, nothing written. It also stops when the free
space is under twice what the part writes.

**How it ends.** A part deletes what it made: `fence.left()` in order, each folder listed right before and left where it
is if it holds anything the probe did not make; then the session is closed. So it does after a failure too. After an
unplug the handles are another session's, so nothing is deleted: the probe says the number of its folder, and the user
deletes it on the phone.

**The parts**, in this order, each a run of its own. Every name, byte and date is the probe's (`a.bin`, the bytes a
counter's):

| Part       | What it does in its own folder                                                                                                             | What it answers                                                                                       |
| ---------- | ------------------------------------------------------------------------------------------------------------------------------------------ | ----------------------------------------------------------------------------------------------------- |
| `basics`   | sends 16 bytes dated `20200102T030405Z`, the same without `Z`, an empty file; reads size and date by info and by property                    | are dates kept, by how many minutes off; is an empty file an object                                   |
|            | renames `a.bin` to `b.bin`; then onto the name of another file; then `c.bin` to another case of that file's name                             | rename; the same handle or not; the date after it; what a taken name does (both files read back)      |
|            | sends `photo.jpg`, 5 bytes, then `PHOTO.JPG`, 3 bytes; then `photo.jpg` again                                                                | is another case of a name emptied; what the same name twice gives                                     |
|            | moves a file between two folders it made, then onto another case of a name there                                                           | move; the handle and the date after it; whether the file there is replaced                            |
|            | begins an edit of an empty file, sends two parts at offsets, cuts it, ends; reads it back                                                    | the edit group; the date after it                                                                     |
|            | sends names of 254 and 255 bytes, and with each of `" * : < > ? \ \|`                                                                        | what the phone refuses, with its code, or changes silently                                            |
| `cancel`   | sends 64 MiB and cancels after 8; cancels a read of the same; then a question                                                              | is the phone back within 5 s in the same session; is the partial object gone                          |
| `speed`    | one file of 2 GiB and 1 000 of 100 kB: sent, read back by blocks of 1 and 4 MiB and whole, compared; 1 000 entries listed by both ways; deleted | MB/s both ways; the block's size; the better listing on a folder that holds no pictures               |
| `locked`   | sends 1 GiB; at its first block the probe says `NOW: lock the phone's screen`; reads it back and compares. Then, the screen still locked: a folder, 16 bytes sent dated, a rename, a move, a listing, the deletes | does writing go on when the screen locks, and begin with it locked, at what speed (the user's decision 10) |
| `large`    | one file of 4 GiB and 1 MiB; its size by info and by property; its last block read back                                                     | the size over 4 GiB                                                                                   |
| `unplug`   | sends 2 GiB; the user pulls the cable when told                                                                                            | the error, how soon; nothing is deleted                                                               |
| `replug`   | reads only: finds its folder by name, lists it                                                                                             | what an unplug leaves: nothing, a part, under which name                                              |

- `speed` is the first measurement of a big file in either direction: its 2 GiB are the probe's own, so no file of the
  user's has to be large. Read back by blocks of 4 MiB, another part of the file than by 1 MiB, so the phone's memory
  does not answer for the cable.
- The probe cannot see the screen: that it was locked is the user's word, and the report says so.
- Never tried: deleting a folder that holds something (that it deletes all of it is taken from the phones' source). Nor,
  as it would leave the fence, a move to the storage's root (whose parent is `0` for a move, by the phones'
  source), a move or a copy between two storages. 05/03 tries the first by the app itself, on a file made for it.
- The output is `Report`'s: labels, codes, numbers, and the probe's own names as `Value::Word`. A date is said as
  minutes off the date sent, never as the phone's text.

**Recorded fixtures**, only from objects the probe made, so every name and date in them is its own:
`recorded-object-info.hex`, `recorded-object-info-folder.hex`, `recorded-handles.hex`, `recorded-prop-list-name.hex`,
`-size.hex`, `-format.hex`, `-date.hex` (a folder of three files; the property list of the folder's own entry is cut
when it names anything else). 01/02 counted one element more than the handles in each list: the probe says whether its
handle is the folder's own, as 03/03 takes it to be. Printed as hex by `basics`, read by eye, then committed.

## Tests

All run by the hooks, in a debug build, without a phone.

- `crates/mtp/src/probe/fence.rs`, negative: `nothing_is_made_outside_the_own_folder` (the user's folder included, after
  the start), `an_object_it_did_not_make_is_never_changed`, `an_object_it_did_not_make_is_never_deleted`,
  `a_folder_that_holds_anything_is_never_deleted`, `the_users_folder_is_never_changed_or_deleted`,
  `a_second_own_folder_is_refused`, `a_handle_whose_name_or_parent_is_another_is_not_taken_as_made`,
  `a_handle_that_was_there_before_is_not_taken_as_made`, `a_folder_with_anything_else_in_it_is_not_fit`. Positive:
  `what_is_left_is_the_latest_first_and_the_own_folder_last`, `its_own_earlier_folders_do_not_stand_in_the_way`,
  `the_own_name_is_the_first_free_one`.
- `crates/mtp/src/session/turn.rs`, negative: `a_source_that_ends_early_is_cancelled_with_its_transaction_and_said`,
  `a_source_that_fails_is_cancelled_and_said`. Positive: `only_the_last_transfer_is_short`,
  `a_phase_that_fills_its_packets_ends_with_an_empty_transfer`, `an_empty_file_is_the_header_alone`,
  `a_size_past_a_u32_is_sent_as_more` (only counted), `the_next_question_after_a_stopped_send_is_answered`.
- `crates/mtp/src/datasets.rs`, positive: `a_new_object_is_the_fixtures_bytes` (`data-object-info`, 01/01, but its
  storage and its parent, which are 0), `the_recorded_objects_are_read`.
- `crates/mtp/src/probe.rs`, negative: `a_write_without_a_folder_or_a_part_opens_nothing`.
- In release, by hand, on `ScriptedLink` (`probe/writing.rs`, `#[cfg(not(debug_assertions))]`), negative:
  `every_changing_command_names_only_handles_it_made` (the commands sent by `basics`, read back one by one),
  `a_folder_that_is_not_fit_is_never_written_to`, `a_run_that_fails_deletes_what_it_made`.

`writes_in_its_own_folder` is ignored with the reason "writes to the phone plugged in; run by hand with the user's
go-ahead (plan 023, 01/03)".

## Checks

Before the stop:

- `cargo nextest run -p commander-mtp`; `cargo nextest run --release -p commander-mtp` (the writing probe's own tests;
  no phone is opened)
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo clippy --release -p commander-mtp
  --all-targets --locked -- -D warnings` (the hooks never compile the writing probe), `cargo fmt --all --check`
- `cargo nextest list -p commander-mtp --run-ignored only` has no `writes_in_its_own_folder`; with `--release` it has
- `git grep -nE "DeleteObject|MoveObject|SetObjectPropValue|SendObject|SendPartialObject|TruncateObject" --
  crates/mtp/src/probe`: outside the tests, only in `FencedTurn`'s methods, each after its fence

**Stop: report "ready, nothing was run", and wait for the user's go-ahead through the controller.** The controller tells
the user what each part writes (the `speed` part about 2.1 GB, `locked` 1 GB, `large` 4 GB), asks for the folder, made
by the user at the root of the phone's internal storage and empty, and for the parts allowed. An earlier yes, to the
plan or to the reading probe, is not this one.

After the go-ahead, per part:

- `COMMANDER_PROBE=write COMMANDER_PROBE_FOLDER=… COMMANDER_PROBE_PART=basics cargo nextest run --release
  -p commander-mtp --run-ignored only --no-capture -E 'test(=probe::writes_in_its_own_folder)'`
- The user looks at the folder on the phone: empty after every part but `unplug`
- The recorded fixtures read by eye before they are staged; `cargo nextest run -p commander-mtp` again

## Docs

- `00-design.md`: the rest of "Measured first" for the first phone; each assumption that did not hold corrected where it
  is used ("Time limits", "The protocol", "Names", "Dates", "The abilities", "A new file", "A replacement") and listed
  in this plan's conclusions. The link's transfer size and the block of a read set from `speed`; the speed bar (agent's
  call 5) written beside it. **If a decision of the user's no longer holds, the controller asks the user before 02/01.**
- This plan's `readme.md`, "Conclusions": the numbers, "on the first phone only; the second in 05/03".
- `docs/testing.md`, "Measurements": the writing probe, its three words, release only, that it needs the user's go-ahead
  each time.
- `docs/restrictions/deletion-safety.md`, "One single deletion point": the writing probe deletes on a phone outside the
  deletion point, only what it made, by handle, never in a development build (04/02 adds its row to the allowlist).

## Commit

`test(mtp): a probe that writes in a folder of its own on a phone, and what the first one did`

## Pre-flight

Checked against the other steps, the design and the code; each ruling binds this step.

- The implementer stops where "Checks" says. Without a go-ahead the step is committed as it is: code, tests, "not
  measured", no recorded fixture (nor its test `the_recorded_objects_are_read`), the status ⏸ hold. Plan 02 needs
  `Turn::write` and `NewObject` either way.
- Until 04/02 `FencedTurn` sends `DeleteObject`, `MoveObject` and `SetObjectPropValue` itself. 04/02 moves the three
  into `acts` and adds the probe's row to the allowlist; the fence stays right before each.
- No other file of the crate may hand one of those three operations to `ask`, `read` or `write` by name, tests included:
  04/02's script refuses it.

## Notes from the implementation

- Run on the first phone on 2026-12-12, each part after the user's go-ahead. The answers are in this plan's
  [conclusions](./readme.md#the-writing-probe-0103).
- The fence grew in review: it keeps of each object the name, the place and the kind it was **sent** as, checks the
  answer to `SendObjectInfo` before any byte (`reserved`) and the folder written or moved into (`is_still`).
  `Fence::new`, `started`, `made` and `may_delete` take more than "Produces" says. 04/02 uses `FencedTurn` alone.
- `datasets::object_handles` is the one reader of a handle list; 02/03 uses it.
- `FencedTurn` holds the reading probe's `Reading`, not a bare `Turn`: the same list of reading operations, time limit
  and recovery. Its one way to the turn exists in a release build alone.
- A part is stopped after ten minutes and its bytes both ways at 10 MB/s; the deletes have five minutes of their own.
- In the recorded fixtures the dates are replaced: the phone had put the moment of the run in place of the probe's.
- The last line never says that nothing is left once the phone put an object elsewhere than asked. `LOOK ON THE WHOLE
  PHONE` is said also when the phone only gave a handle it had given before: the line above it, the storage and the
  folder as asked, tells the two apart.
- Left as they are, from the last review: the parent of a file is not asked about before the file is changed (two
  handles would have to change their meaning in one session); an info that cannot be read ends the whole clean-up (a
  phone that answers so is sent no more deletes).
