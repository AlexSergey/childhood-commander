# 023/04/06 — Replace by two renames

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-13 · **Modules:** operations, testing, docs

One file placed on a zone that renames: written under a hidden name, checked, then renamed; a replacement keeps the old
file until the new one is whole, checked and read under its name, by two renames. And the one place that says what an
answer proves: the first bytes of a file, read before something goes for it. The design:
[`../00-design.md`](../00-design.md), "Phones as zones" ("What is read before something goes"), "The operations" ("A new
file", "A replacement", "What can go wrong"); agent's calls 10–12, 46, 49 and 51.

**After this step** a copy to a phone is still `Unavailable`. **This is the first code that can lose a file on a
phone**: its review starts from the tables below.

## Consumes

- 04/01: the four functions of the deletion point, `MemoryZoneFiles`, `ZoneReach::may_change`. 04/03: `DiskFiles`,
  `verify::hash`. 04/04: `ZoneExecutor`, `ZoneRun`, `ItemEnd`, the plan, `Resolution`, the acts 1–12 and L of one file.
- 04/05: `conflict_without`, the report's keys, what `Leftover` says and when `remove` refuses our own entry. 03/01:
  `FIRST_BYTES`, `ZoneError::OnlySaid`.

## Files

- `crates/operations/src/zones/proof.rs` (new) — what an item gave when it was read; `zones/replace.rs` (new) — the two
  renames, `acted`; `zones/leftover.rs` (new) — step L; `zones/place.rs` — `Placing::Rename`; `zones/conflict.rs` —
  `stands_alone`; `zones.rs` — the dispatch, below.
- `crates/operations/tests/it/zones/{to_zone,replace}.rs` (new).

## Produces

**The dispatch.** `Copy` with `Into` a folder of a zone that places by `Rename` runs, but for a zone of the kind
`Phone`, which stays `Unavailable` until 04/07; so does a zone that places by `Direct`. The tests of this step give
their memory the kind `Remote`, which no composition makes yet. A release build can reach none of this.

### What is read before something goes

An entry can be listed when its file is gone, and a phone may call a rename or a move done that changed its list and not
its disk. So no info proves a file, and no answer proves a rename. One file holds the proof, one the acts that need it;
every step names them:

```rust
// crates/operations/src/zones/proof.rs
/// What an item gave when it was read.
pub(crate) enum Proof {
    /// The BLAKE3 of its first `FIRST_BYTES` (64 KiB, 03/01: what a reader asks first), of all when it has fewer.
    File(blake3::Hash),
    /// The first file in it that gives a byte, by its path inside, an empty one only when it has no other; `None` when
    /// it holds no file at all.
    Folder(Option<(PathBuf, blake3::Hash)>),
}
/// Opens `item` and reads its first bytes (`verify::hash` of the reader, cut at `FIRST_BYTES`).
/// A folder that holds files and gives the bytes of none is the last one's error: nothing would be proved.
pub(crate) fn proof_of(side: &Side, item: &ZoneItem, cancel: &CancelToken) -> Result<Proof, ZoneError>;
/// `placed` is at its path now, as `look` says it, and gives what `proof` holds.
pub(crate) fn stands(side: &Side, placed: &ZoneItem, proof: &Proof) -> Result<(), ZoneError>;
/// `stands` where nothing was read before: `placed` is at its path and gives its first bytes, a folder those of one file
/// in it; a folder without a file has nothing to prove.
pub(crate) fn reads(side: &Side, placed: &ZoneItem) -> Result<(), ZoneError>;

// crates/operations/src/zones/replace.rs
/// What became of an act that renames, moves or removes, by its answer alone; the one place that tells them apart.
pub(crate) enum Acted<T> {
    Done(T),
    /// The zone, or a check right before, said no: it is not done.
    Refused(ZoneError),
    /// Answered as done, and the zone shows otherwise (`ZoneError::OnlySaid`): nobody knows what the disk did.
    OnlySaid,
    /// No answer (`Unconfirmed`, `Gone`, or `Silent` of the check right before; `Busy` and `Locked`, which may have been
    /// said after the act): done or not.
    Unknown(ZoneError),
}
pub(crate) fn acted<T>(answer: Result<T, ZoneError>) -> Acted<T>;
/// `item` takes the free name `to` (`rename_in_zone`) and `stands` there with `proof`; without one it is read before, and
/// one that cannot be read is not renamed. One that does not stand is given its old name back, once, and read there. An
/// error is the reach's: nothing was renamed.
pub(crate) fn rename_proved(run: &mut ZoneRun<'_>, side: &Side, item: &ZoneItem, to: &Path, proof: Option<&Proof>)
    -> Result<Renamed, ItemEnd>;
pub(crate) enum Renamed {
    Done(ZoneItem),
    /// Nothing was renamed: refused, or it could not be read, was not itself or its zone was lost before.
    NotDone(ZoneError),
    /// Called done, or only said, and not proved; read under its old name again.
    GivenBack,
    /// Not proved, and it may be at either name: nothing may take one.
    Unproved,
    /// Not proved and not at `to` any more: nothing is there, or another item, which is left alone. Not back at its old
    /// name either, which nothing may take.
    Elsewhere,
    Unknown(ZoneError),
}
/// The old item makes room: `T` is still the one answered about and is `to` from now on, or nothing was taken. An error
/// is of before the rename.
pub(crate) fn put_aside(run: &mut ZoneRun<'_>, side: &Side, old: &ZoneItem, to: &Path) -> Result<Aside, Stop>;
pub(crate) enum Aside {
    /// Read under its new name; its proof too, for the way back.
    Done(ZoneItem, Proof),
    /// Another item is at `T` by now, the old one changed, or `to` was taken: the conflict is looked at again.
    Another,
    /// Nothing is at `T` any more.
    Gone,
    /// As the same of `Renamed`.
    Unproved,
    Elsewhere,
    Unknown(ZoneError),
}
```

- **`stands` and `reads` answer `Changed` for every refusal, every other block and every entry without its file**, and
  keep only `Silent`, `Gone`, `Busy` and `Locked`. So such an item is said as `failed.changed` and no Retry is offered
  (04/04): a Retry would find the name free in the list and land on the file that lies there.
- `acted`: `Unconfirmed`, `Silent`, `Gone`, `Busy`, `Locked` are `Unknown`; 04/02 says `Unconfirmed` also for a refusal
  that may mean "in part"; `OnlySaid` is itself; every other error is `Refused`, `Exists`, `Changed` and `NotFound` of a
  check before the act among them.

- The reader is dropped before either returns: the next act on that phone needs its turn. `proof_of` keeps its
  `ZoneError`, as act 7 does. An entry without its file fails `proof_of` whether the phone refuses the read or calls it
  done and gives nothing (`Changed`); an empty file is asked by `open` (04/02). What stays unseen is an entry that says
  0 bytes and whose read is called done: it looks like an empty file in all.
- `stands` and `reads` have a token of their own that is never set: they stand where no cancel is looked at.
- **A copy needs no request more for the proof of its source**: the reader that wraps `S` (04/04) hashes the first
  `FIRST_BYTES` as they pass to `write_new`. `copy_within` (04/10) hands no byte over, so there act 4 is `proof_of(S)`.
- What each is used for: the source before a target is touched (act 4 and d1 here, s1 in 04/10); the old one put aside
  (r1, r2; Rename the existing); the new one under its name (10, r5), before the old one goes and before the user is
  told that it is there; the moved one before its source goes (m3), and every item moved within or renamed (04/10,
  04/08): the next act, of the user's too, takes the list at its word.
- On a phone without `GetPartialObject64` each proof of a file over 64 KiB is a read broken off, about 1.3 s; a
  replacement has four. One that does not come back between r2 and r3 leaves both files under hidden names, said.

### One file to a zone that renames

The acts 1–12 and L of 04/04 with these differences. `T` and `t` are on the phone. D is 04/07. `C(x)` are the checks
`PhoneFiles` makes in the same turn right before the request it names.

**An item that does not stand alone** (`one_file_with` or `twins` not empty, 04/02). With two entries of one file the
delete of one or its rename would take both; with a twin the other would stay; and either way another object would stand
in the way of the new one, when the old one is gone already. So when the item at `T` has either, each answer that
touches that item (Replace, If older, If the sizes differ, Rename the existing; asked now or stored for all) is
**`Resolution::Skip`** with `REPORT_SKIPPED_ONE_FILE`, else `REPORT_SKIPPED_TWIN`, for R and for D, before anything is
written and before the delete-first question; Keep both, Skip and Cancel mean what they say. It is one function,
`stands_alone(&ZoneItem)` in `zones/conflict.rs`, so every replacement of this step, of a saved list (04/08) and of a
move (04/09, 04/10) has it. It is asked again right before r2, right before Rename the existing and right before d4 (by
the `look` each has): an item that has got company since is left as it is, step L for `t`, the same line.

**The source before the target.** For R the whole source is read into `t` before r1; for D d1 reads its first bytes
before anything is deleted.

**The old one is put aside** (`put_aside(T → to)`, R alone), for a Replace and for Rename the existing:

1. `proof_of(T)`; an error but `Changed` and `NotFound`, which the `look` judges, ends the item: nothing is touched yet.
2. `look(T)` is the item answered about, its size and date too, and stands alone. Another, or changed: `Another`, the
   conflict is asked again, `t` kept (3 times at most); gone: `Gone`, act 10.
3. **`rename_proved(T → to)`**, the proof of 1 compared (`stands` in place of `reads`), before anything takes the name
   `T`. Not proved: the phone changed its list alone, or the file went, and what comes to `T` could replace the old one
   in silence. So nothing takes the name; the old one is given it back once; refused, it stays listed as `to`, said. The
   item fails with `failed.changed`, and no Retry is asked.

Rename the existing is done right before act 10 (04/04): `put_aside(T → free)`, then 10. If 10 fails, the old one keeps
its new name, and the line says it.

**R, a free name.** 1–4; 5 **`write_new(t)`**; 6 the size (`C`: step 6 above); 7 the verify, `t` read back over the
cable; 8 `look(S)`; 9 the last look at the token; 10 `look(T)`, then **`rename_in_zone(t → T)`**, then `stands(T)` with
the proof of `S`. Only then is it done: the user may delete the source next. Not so: `failed.changed`, nothing more is
sent for the item, and `left-unfinished` names `T`.

**R, a Replace**, after 9. From here no cancel is looked at until the item's end:

| #   | Act                                                                     | Checked right before                                              | When it fails, and what is there then                                                                                                                                         |
| --- | ----------------------------------------------------------------------- | ----------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| r1  | `put_aside`, 1 and 2: `T` gives its first bytes, is the item answered about and stands alone |                                                   | as `put_aside` says; the item ended: step L                                                                                                                                    |
| r2  | `put_aside`, 3: **`rename_proved(T → o)`**, `o` = `.<name>.ccold-<run>-<n>` | `C`: still itself; no such name in the folder | refused: the old one at `T`; step L for `t`. `NotDone`: the same, the old one at `T` again. `Unproved`: nothing takes `T`; step L for `t`; `kept.replaced` names `o`, where the old one is listed, `failed.changed`. No answer: r6                                                                                   |
| r3  | **`rename_in_zone(t → T)`**                                              | `C`: the new one still itself, its size too; the name free         | by `acted`: `Refused`: r4. `OnlySaid`: `o` gets a visible free name, never `T` (`kept.replaced`). No answer: r6                                       |
| r4  | only after r3 was `Refused`, so nothing took the name: **`rename_in_zone(o → T)`**, then step L | `C`: the old one still itself; the name free                      | the name taken by another item since: the old one gets a visible free name, said (`kept.replaced`); still refused: `left-replacing` with both hidden names                     |
| r5  | `stands(T)`: the new one, of its whole size, with the proof of `S`; **`remove_in_zone(o)`** | `C`: the old one still itself                            | it does not stand: `o` is **not** removed, it gets a visible free name (`kept.replaced`), never `T`, where something may lie; the item fails, `failed.changed`. Refused: a visible free name, `kept.replaced`. No answer: `core.report.unknown` naming `o`; the item is done |
| r6  | the zone is lost between r2 and r5                                       |                                                                   | nothing more is sent. `left-replacing` names where each may be; both files are whole. The run `Failed`                                                                         |

The old item is removed by r5 alone: after the new one was read back with its size (6), renamed, and opened under the
name. `o` is made by `temp_name`, its `.ccpart-` written `.ccold-` (one byte shorter, so it fits).

**What each act costs when the phone says one thing and does another.** In every row the source is whole; a move adds
its own acts (04/09, 04/10). "Only said": answered as done, the disk as it was, whatever the list says.

| Act | Refused | Only said | Cancelled |
| --- | ------- | --------- | --------- |
| 5 `t` written | `T` whole | 6 sees no item or another size: step L. Seen whole by its info alone: verify, else r5 | step L |
| r2 `T → o` | `T` whole | the list unchanged: `OnlySaid`, step L and the item ends. The list alone: not proved, its name given back or `o` named: the old one whole on the disk at `T` | waits for the end |
| r3 `t → T` | r4: `T` whole | `OnlySaid`, or r5's `stands` fails: the old one whole under a visible name | waits |
| r4 `o → T` | a visible name; refused too: named at `o` | as r2: the old one whole, where the disk has it | waits |
| r5 `o` removed | a visible name | `o` stays, hidden; the new one whole | waits |
| Rename the existing | `T` whole | as r2 | waits |
| 10 `t → T`, a free name | step L | `OnlySaid`: step L. The list alone: `stands` fails, not counted, `T` named; the source whole | finished |

**Step L on a phone** (`leftover.rs`): `Nothing` → no line. `Item` → **`remove_in_zone`** (admitted, still itself, and
ours alone by a new reading of the names, "When our own entry may be deleted"); done → `look(left)`, still listed →
`left-unfinished`; refused → `left-unfinished`; no answer → `left-unfinished`. An item whose leftover stays at its real
name `T` (D) is offered no Retry: the name is taken by it. `Unknown` → `left-unfinished` with the name it was written
under. Never twice.

**What each stop leaves.** Tests on `MemoryZoneFiles`. "R and D" rows are written here for R and get their D in 04/07; a
test whose name ends with "wire" (`FakePhone`, e2e) comes with 04/07 too:

| When                                                     | On the phone                                              | Said                                 | Test                                                                    |
| -------------------------------------------------------- | --------------------------------------------------------- | ------------------------------------ | ----------------------------------------------------------------------- |
| cancel while sending, R                                  | as before                                                 | `Cancelled`                          | `a_cancel_while_sending_leaves_nothing`, `…_wire`                        |
| the phone does not come back from the cancel             | perhaps `t` (R), a part at `T` (D); an old one whole (R)  | `Cancelled`, `left-unfinished`       | `what_is_not_surely_ours_is_never_removed_wire` (`NoCancel`, `KeepsPartial`) |
| unplugged while sending, R                               | perhaps `t`; `T` as before                                | `left-unfinished` naming `t`         | `an_unplug_while_sending_never_leaves_a_real_name`, `…_wire`             |
| unplugged at 6 (the send done, not read back)            | `t` whole, the old one at `T`                             | `left-unfinished`                    | `a_send_not_read_back_replaces_nothing`                                 |
| the size read back differs                               | `t` removed, the old one at `T`                           | `failed.failed`                      | `a_short_object_never_replaces`, `…_wire`                               |
| verify differs                                           | the same                                                  | `failed.verify`                      | `a_verify_mismatch_never_replaces`                                      |
| cancel between 9 and the end of a Replace                | the new one at `T`, the old one removed                   | the item done, then `Cancelled`      | `a_cancel_in_a_replacement_waits_for_its_end`                           |
| r2 refused                                               | the old one at `T`, `t` removed                           | the error                            | `a_refused_first_rename_keeps_the_old_one`                              |
| r2's answer lost                                         | the old one at `T` or `o`, `t`                            | `one-of-two` (`T`, `o`), `left-unfinished` `t` | `a_lost_first_rename_names_both_files`                                  |
| unplugged between r2 and r3                              | `o` and `t`, both whole                                   | `o` not read yet: as above; read: `kept.replaced` `o`, `one-of-two` (`t`, `T`) | `an_unplug_between_the_renames_names_both_files`, `…_wire`               |
| r3 refused                                               | the old one back at `T`, `t` removed                      | the error                            | `a_refused_second_rename_gives_the_old_one_its_name`, `…_wire`           |
| r3 refused, an app made a file at `T`                    | that file, the old one at `name (2)`                      | `failed.exists`, `kept.replaced`     | `a_name_taken_between_the_renames_loses_nothing`                        |
| r3's answer lost                                         | the new one at `T` or `t`, `o`                            | `kept.replaced` `o`, `one-of-two` (`t`, `T`) | `a_lost_second_rename_never_removes_the_old_one`                        |
| r5: something else at `T`                                | it, the old one visible                                   | `failed.changed`, `kept.replaced`    | `the_old_one_stays_when_the_new_one_is_not_seen`                        |
| r2 changed the list alone                                | the old one whole on the disk at `T`, `t` removed or named | `failed.changed`, perhaps `one-of-two` (`T`, `o`) | `an_old_one_renamed_in_the_list_alone_is_never_written_over` (`changing_the_list_alone(Rename, 1)`, each `LeftoverActs`; Replace and Rename the existing; every question of an error answered **Retry**: none is asked, the old file keeps its bytes) |
| the old one's file goes between r2 and its proof         | `t` removed; nothing took the name                        | `one-of-two` (`T`, `o`), `failed.changed` | `an_old_one_that_cannot_be_read_under_its_new_name_stops_the_item`, `…_wire` |
| r3 changed the list alone, or the new one's file goes before r5 | the old one whole, visible                         | `kept.replaced`, `one-of-two` (`t`, `T`), `failed.changed` | `a_new_one_that_cannot_be_read_under_the_name_removes_nothing` (`changing_the_list_alone(Rename, 2)`, `lose_file`), `…_wire` (the file goes) |
| 10 changed the list alone                                | `t` whole on the disk, the entry at `T`; the source whole | `one-of-two` (`t`, `T`), `failed.changed` | `a_new_one_that_cannot_be_read_is_not_counted` (and no Retry is asked)  |
| the send failed before its first byte: a cancel, the source, `SendObject` refused | as before; the entry removed, or left and named when its delete does not take it | the error, perhaps `left-unfinished` | `an_announced_entry_is_cleaned_up_or_named` (`stopping_after(0, ..)`; R and D), `…_wire` (each `Leftover`) |
| the same, and another case of the name is there by then  | that file with its bytes, the entry beside it             | `left-unfinished`                    | `a_leftover_that_may_stand_for_an_old_file_is_never_deleted` (R at `t`, D at `T`; after 0 bytes, after a part, after a verify that differs), `…_wire` (`ignoring_case`) |
| by Rename the existing the old one is another, or has company | all as before                                        | asked again; `skipped.twin`, `skipped.one-file` | `rename_existing_looks_at_the_old_one_once_more`                  |
| r5 refused                                               | the new one at `T`, the old one visible                   | `kept.replaced`                      | `an_old_file_that_stays_gets_a_visible_name_on_the_phone`               |
| the phone full                                           | as before                                                 | `failed.no-space`; the run goes on   | `a_full_phone_fails_the_item_before_it_sends`, `…_wire`                  |
| a Replace of one of two entries of one file, R and D     | both entries and their bytes as before                    | `skipped.one-file`                   | `one_of_two_entries_of_one_file_is_never_replaced`, `…_wire`            |
| a Replace of one of two twins, R and D                   | both as before                                            | `skipped.twin`                       | `one_of_two_twins_is_never_replaced`, `…_wire`                          |
| a second entry or a twin comes before r2 or before d4    | all there as before, `t` removed                          | `skipped.one-file`, `skipped.twin`   | `company_that_comes_after_the_answer_stops_the_replacement` (`watching`, `add_second_entry`, `add_twin`; R and D), `…_wire` |
| the old one is an entry without its file, R              | it, `t` removed; r1 could not read it                     | the error                            | `an_old_entry_without_its_file_costs_nothing` (R and D, each `LeftoverActs`), `…_wire` |
| the source is an entry without its file                  | the old one, whole                                        | the error                            | `a_source_without_its_file_replaces_nothing` (R and D, of 3 bytes with each `LeftoverActs`, of 0 bytes with `Refused`; Replace, Rename the existing), `…_wire` (`Leftover::Refused` too) |
| a replug in the question                                 | as before                                                 | `skipped.changed`, or asked again    | `a_replug_never_acts_on_an_old_handle_wire`                             |

## Tests

- `crates/operations/src/zones/proof.rs`, negative: `an_entry_without_its_file_gives_no_proof` (each `LeftoverActs`; of
  0 bytes, `Refused`), `a_folder_of_which_no_file_can_be_read_gives_no_proof`, `other_first_bytes_do_not_stand`,
  `a_file_that_went_does_not_stand`, `a_folder_that_moved_in_the_list_alone_does_not_stand`,
  `every_refusal_is_changed_and_a_lost_zone_is_itself` (`stands` and `reads`, a table over `ZoneError`); positive:
  `an_item_stands_after_its_rename`, `a_folder_is_proved_by_its_first_readable_file`,
  `a_folder_without_a_file_has_nothing_to_prove`, `the_reader_of_a_copy_gives_the_same_proof` (a file of 0, 1 and more
  than `FIRST_BYTES`).
- `crates/operations/src/zones/replace.rs`, negative: `what_an_answer_means` (the table of `acted` over every
  `ZoneError`, a `match` without a wildcard), `a_rename_not_proved_is_given_its_name_back_once`; positive:
  `a_rename_is_read_under_its_new_name`.
- `crates/operations/tests/it/zones/`: the rows above; `to_zone.rs`, negative:
  `a_phone_as_the_destination_is_unavailable`, `a_hidden_name_already_there_is_left_alone`; positive:
  `keep_both_is_numbered_on_the_phone`, `keep_both_beside_two_entries_of_one_file_touches_neither`.
- The order, on `MemoryZoneFiles` (`replace.rs`): `the_old_one_goes_last` — `acts()` is exactly `WriteNew(t)`, `Rename(T
  → o)`, `Rename(t → T)`, `Remove(o)`; by `watching(Rename, 1)`, `t` is whole when the old one is first touched; of
  `calls()`, `Open(o)` is between the two renames and `Open(T)` between the second and `Remove(o)`. Each proof of a
  large file is one read of `FIRST_BYTES`.

## Checks

- `cargo nextest run -p commander-operations`
- `npm run lint:rust`, `npm run check:crate-deps`; 04/03's `git diff` check, empty
- `npm run test:e2e:core`: every golden unchanged, and the copy to a phone still among the refused of
  `phones/browsing.rs`

## Docs

- `docs/restrictions/deletion-safety.md`: "Overwrite is asked" (an item that does not stand alone never replaced; the
  source read before the old one is touched; the old one read under its new name before its own is taken, the new one
  before the old one goes); "No half file under a real name" (R).

## Commit

`feat(operations): replace a file by two renames, the old one last`

## Pre-flight

Checked against the other steps, the design and the code; each ruling binds this step.

- **The hold** (04/02) covers the whole row r1 to r6 and step L: between the two renames the old file has a hidden name,
  and a session closed there by ourselves would leave it so. `Stuck` and a pulled cable still can, at once: the tables
  above are for them.
- What an act's answer means is `acted`'s alone: r2, r3 and r5 go on as "not done" only after `Refused`.

## Notes from the implementation

The step is built in two parts, one commit each:

| Part | What                                                                                                             |
| ---- | ---------------------------------------------------------------------------------------------------------------- |
| A    | `proof.rs`, `acted` and `rename_proved`, step L, `Placing::Rename` for a free name, `stands_alone`, the dispatch |
| B    | `put_aside`, the Replace (r1 to r6), Rename the existing, their rows of the table and the order                  |

Part A, where the code differs from the text, or the text left it open.

- **`rename_proved` looks at the item itself** before it renames: a zone lost there is `NotDone` with that error, as
  nothing was sent; one lost in the rename or after it is `Unknown`. So is a zone that is `Busy` or `Locked` in either.
- **A name is given back only to the item that had it**, told by its id: at one path two items are at one place. Another
  item at `to`, or none, is `Renamed::Elsewhere`: nothing is renamed, and it is not called back at its old name. One
  that was written to meanwhile stays at `to` (`Unproved`).
- **A folder is proved by its first file of a byte or more**; an empty one counts only when there is no other, and no
  file without its bytes: a `.nomedia` would prove every picture folder.
- **`stands` and `reads` want the item listed under that very name**: `look` finds a name in any case, so a rename that
  was to change the case alone and changed nothing would look done.
- `stands` of a folder reads the file that the proof names, not the first one that can be read now.
- **A folder in which something cannot be listed and no file can be read** gives that error, not `None`.
- **Step L does not look before it removes** (`PhoneFiles` checks in the same turn), and an item that is `NotFound` by
  then needs no line. After it the id tells what is listed there: another program's file is no part of ours.
- **`stands_alone` answers with the company**, which has the report's words. It is asked after the rule of "If older"
  and "If the sizes differ": an item that the rule leaves alone anyway is skipped with the rule's own reason.
- `core.report.left-unfinished` gets the whole path as `left`.
- The rows of the table that a free name has too are tested in `to_phone.rs`.

Part B.

- **`put_aside` tells more ends than the text had**: no answer (`Unknown`), and `Elsewhere`. A zone lost before the
  rename is the item's own error, with step L.
- **The look of `put_aside` is the last before the rename**, so the company is asked of what is renamed.
- **A rename that is only said is proved too**: an item that can be read at its old name is `GivenBack`, else
  `Unproved`.
- **Each old file gets a number of its own in the run**, so that no hidden name is tried twice: what the list does not
  show may lie there. `.ccold-` is written over the last `.ccpart-`, as a file's own name may hold one.
- **r4 and every visible name go through `rename_proved`**, with the old one's proof.
- **When the old one can be given neither its name nor a visible one, the new one is not removed**: `left-replacing`
  names both, and no Retry is asked.
- **Another program's file at `T`** is never called ours, so nothing is said of the new one then.
- **The item is done once the new one was read under its name.** A zone lost after it ends the run, and `kept.replaced`
  names `o`.
- **Another program's file at `o`** is neither removed nor renamed; `one-of-two` names `T` and `o`.
- An old file given its own name back is not remembered as placed: it is as it was, and a Retry may replace it.
- A Retry after a refused r2 or r3 asks the conflict again, as the disk's does.
- The tests of the Replace and of Rename the existing are in `replace.rs`, those of a free name in `to_phone.rs`.

After the review of part B.

- **A name under doubt is shut for the rest of the run** (`zones/shut.rs`, in the run itself): both names of every
  rename that was sent and not proved, whatever its end, the name of a file that does not stand, of a delete that is
  only said and of a part that may be left. It takes in what is below it. `ZoneFiles::path_key` is one for all the paths
  that are one by the zone's own rule, whatever is listed, and asks nothing. `rename_once` sends nothing onto one; an
  item's own target, a folder and a number are judged before anything is asked or sent, and the item fails with
  `failed.exists`.
- So a later item of the name fails also after an old file was proved to be back at it (`GivenBack`): the phone that did
  this is not trusted with that name again.
- **What was not proved is never said as a fact**: `core.report.one-of-two` names both places, for the old file and for
  the new one, in place of `core.report.unknown` and of `left-replacing`. The latter is for the case that neither an own
  nor a visible name could be given, or that the zone was lost before that: both places are certain then.
- **The way back is read too**, so an old file whose bytes are at neither name gets the line of two names.
- **The old one gets its own name back, numbered names are made from its own name, and its lines name it**: the incoming
  one may have another case. Rename the existing numbers the existing item's name as well.
- **An item listed under a name that is not its own** (`own_name`: a twin's number, which stays when the other is gone)
  is never put aside, renamed for another nor deleted first, whatever was answered: `stands_alone` says so, and it is
  skipped with `core.report.skipped.not-its-name`. After an unproved rename its file would lie at its real name, which
  nothing in the run knows, so nothing could be shut. Nor is one sent back to it by a rename (04/08).
- **A merge goes on in the path the zone lists**, and so does a folder that was made: one folder has one path in the
  run, and what was placed in it is known again.
- **`kept.replaced` and `left-replacing` only where the old file was seen at its hidden name.** Another program's file
  there, or nothing, has `one-of-two`. A removal that is only said, after the new one was read at the name, has
  `core.report.unknown` with the hidden name alone (04/08).
- **Nothing is merged into a folder that is listed under a number** (ruled after the second review): two entries of
  exactly one name are one folder on the disk, so a name shut below the one was open below the other. The source folder
  is left out whole (`skipped.not-its-name-folder`), also when the other entry is gone by now, as a new session numbers
  anew. Opened as the destination, such a folder takes what is put into it only when no other entry beside it may be the
  same folder: 04/10 refuses a destination that has a double, before the question.
- A number that would make a name longer than the zone takes is none (`failed.no-free-name`; an old file stays hidden
  and is named): a name of 251 bytes or more on a phone.
- `reads` has no caller until 04/10: an item is read before its rename, so `rename_proved` always has a proof.
- The old file's way back, its visible name and its removal are in `zones/old_file.rs`.
