# 023/04/10 — Moves and copies within

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-12 · **Modules:** core, operations, mtp, testing, e2e,
docs

What never leaves the phone. Within one storage the phone moves the item itself, or, when it cannot, copies within and
then removes. Between two storages of one phone it is always a copy, a check and a removal. A copy within the phone, a
copy under a new name and a move into a new folder use the same acts. The design: [`../00-design.md`](../00-design.md),
"The protocol" ("The abilities"), "The operations" ("Moves and deletes", "What can go wrong"); agent's calls 4 and 13.

**After this step** every operation of the app works on a phone.

## Consumes

- 04/02: `move_in_zone` (04/01), `PhoneFiles::move_to`; 04/04: the plan, the folders; 04/05: `write_new`'s checks, what
  a stopped send leaves and when our own entry is deleted; 04/06: `proof_of`, `stands`, `reads`, `rename_proved`,
  `put_aside`, `acted`, r1–r6, step L; 04/07: `delete_first`; 04/08: `zones/make.rs`, `zones/rename.rs`, the removal of
  an entry; 04/09: `route`, m3 to m5, the notes of a move.
- 02/03: `Turn::{ask, read, write}`, the abilities (the edit group, `GetPartialObject64`, `MoveObject`).
- As built: `into_new_folder_question`, `name_question` (`CopyAs`).

## Files

- `crates/mtp/src/files/within.rs` (new) — `copy_within`; `files.rs` — `facts` says `moves` and `copies_within`;
  `crates/mtp/tests/it/files/within.rs` (new).
- `crates/operations/src/zones/within.rs` (new); `zones/{route,transfer,plan,copy,place,make}.rs`, `zones.rs` — every
  arm built, `Unavailable` gone from the dispatch.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — one key; `crates/core/src/name_question.rs` and its tests
  — `into_new_folder_question` takes a `danger: Option<Text>`, the line a question has already; its callers.
- `crates/operations/tests/it/zones/{move_within,copy_within,to_new_folder}.rs` (new), `zones/parity.rs`.
- `crates/e2e/tests/it/phones/moves.rs`; `phones/browsing.rs` — its test of the refused operations goes: none is left.
- `crates/mtp/src/lib.rs`, `codes.rs` — the last `expect(dead_code)` lines.

## Produces

| Constant                           | Key                                     | English                                                                    |
| ---------------------------------- | --------------------------------------- | -------------------------------------------------------------------------- |
| `OPERATION_REFUSED_NO_COPY_WITHIN` | `core.operation.refused.no-copy-within` | {zone} cannot copy within itself; nothing was done. Copy to the Mac first. |

The routes `Within` and `Move` (04/09) run from here; `None` is refused with the words above, before the question.

### A move within one storage

`S` in folder `A`, `T` its name in folder `B`. Into itself, and its own folder (nothing to do), were judged by the plan;
a folder is one item, not walked, so the question says no size.

1. Stop if cancelled; `look(S)` as planned, else `skipped.changed`.
2. `look(T)`; something there → the conflict (Resume never), else 4.
3. By the answer:
   - **Merge** (two folders): each child of `S` by `children`, the same way; then `S` removed when it is empty and
     everything moved and was read in its new place (act 4): a child moved in the list alone lies in `S` still, which
     then lists nothing, and the delete of `S` would take it.
   - An old item that does not stand alone: Rename the existing and Replace skip it, before any act (`stands_alone`,
     04/06).
   - **For each other answer, first the source**, in this order; nothing is touched yet:
     - s1: `proof_of(S)` (04/06). An entry without its file fails here, in its error's words.
     - s2, `S` without its `own_name`: R, **`rename_proved(S → its listed name)`**, as `MoveObject` would land it under
       the other one's; D, the error's line. Only after s1, and before the target: else a D phone would have deleted the
       old one for a move that cannot be. If the item fails later, `S` stays in `A` under its listed name, now its own.
   - **Rename the existing**: `put_aside(T → free)` (04/06); then 4. If 4 is refused the old one keeps its new name,
     said by the line, and `S` is in `A`.
   - **Keep both**: a number free in `A` **and** in `B`; **`rename_proved(S → numbered)`** in `A`; then 4 under that
     name. If 4 is refused, **`rename_proved`** back; refused too (as it is when another entry of one file has the
     name), the item stays in `A` under the number, said by the error's line with that name. A zone without rename
     copies within under the number, then removes (below).
   - **Replace**, R: r1, r2 (`T → o`), then **4 in place of r3**, then r4 to r6 as in 04/06, with the proof of s1: r4
     only when `acted` says that 4 was `Refused`. A move called done, whose item is not seen in `B` (`OnlySaid`) or does
     not stand there, gives `T`'s name to nobody: `S` may lie there. `o` gets a visible free name (`kept.replaced`), the
     item fails. Where 04/06 says `left-replacing` of both hidden names, there is no `t` here: the line names `S` where
     it was listed last.
   - **Replace**, D: the delete-first question; `look(S)` as it was, s1 again; `look(T)` as it was, and stands alone;
     **`remove_in_zone(T)`**; then 4. If 4 is refused the source is whole in `A`, and the line says it. `Exists` after
     that delete (the phone lists the old entry still) is not asked again: `failed.still-listed`, the source in `A`.
4. A free name: s1, then s2, if `S` has not its own. **`move_in_zone(S, B, T)`**. In one turn the phone finds `S` and
   `B` themselves (`B` still a folder, under its name and in its place) and no such name in `B`, by the phone's rule of
   names, then moves: the first phone replaces another case in silence (01/03). `Exists` → 2 again (3 times at most). No
   answer → `core.report.unknown`, the run `Failed`: the item is in `A` or in `B`, whole. `Unsupported` cannot come
   after s2; if it does, it is a refusal.
   - **The moved item is read in its new place, always**: by `stands` with the proof of s1, which every move takes, that
     of a folder onto a free name too; on R and on D; before r5 and before `S` of a merge goes. A folder that listed
     something and lists nothing after the move does not stand. Not so: `failed.changed`, no Retry, the item not
     counted, nothing removed for it, its folder in `A` kept. It may lie in `A` still, where a later delete of the
     emptied folder would take it, so the user must be told. An entry without its file ends so too, or at s1.
5. `done`.

### A copy within the phone

`PhoneFiles::copy_within(item, path, cancel, written)`: `item` of this phone, `path` in this storage.

| # | Request                                                                                                               | Its turn                | If not                                                    |
| - | --------------------------------------------------------------------------------------------------------------------- | ----------------------- | --------------------------------------------------------- |
| 1 | `same_object(item)`; a file; `GetStorageInfo`; `same_object(folder)` unless the root, `names(folder)` (04/02): no `same_name` | one, with 2             | `Changed`, `NoSpace`, `Exists`; nothing sent              |
| 2 | **`SendObjectInfo`** of no bytes, no date; its answer checked as 4a of 04/05; **`SendObject`** with an empty phase | the same                | as `write_new`                                            |
| 3 | **`BeginEditObject(new)`**                                                                                            | one                     | stopped (below)                                           |
| 4 | for each block of 4 MiB (`READ_BLOCK`; 01/03 tried the partial send with 16 bytes only, 05/03 tries this size), the token looked at first: `GetPartialObject64(item)`, then **`SendPartialObject(new)`**; the number the phone answers to it is not compared, as nobody measured what it counts (6 judges the size)      | one a block, the epoch compared | a short read: `Changed`; stopped                  |
| 5 | **`EndEditObject(new)`**                                                                                              | one                     | stopped                                                   |
| 6 | the size of `new` read back is `item.size`; `same_object(item)`                                                       | one                     | `Failed { kind: "not-as-sent" }`, `Changed`; `Leftover::Item`. Then `Tree::put` and `Shared::refresh_storages` |

**What proves the new object ours** is the rule of 04/05, above each `Leftover::Item` of this step, 6 included:
`Leftover::Item` is answered only when the phone, asked for the object anew, says of it all that was sent: the name, the
parent and the kind; its handle was nobody's in this session before; its size is no more than the bytes handed over;
**and** its first bytes, at most 64 KiB, are the ones we sent. A folder only when it is listed empty. Else `Unknown`:
left and named. The item is built from that answer, never from the one to `SendObjectInfo`. Here the
bytes we sent are the first that 4 read of `item`.

Stopped: `EndEditObject(new)` first (a phone keeps the object open otherwise), then what is left, as in 04/05, its own
announced entry deleted by the same rule alone: an entry that 2 left without its `SendObject`, or one another case came
beside, may stand for an old file. The object that is read is never opened for editing. Other work on the phone gets its
turn between two blocks.

**One file, `Within`**: the acts of 04/06 and 04/07 with `proof_of(S)` in place of 4 (and of d1's reader, as both are
one phone's) and `copy_within(S → t)` in place of 5 (`T` itself on a D phone), the same checks, the same replacement,
the same leftovers. An empty `S` sends no block in `copy_within`, so `proof_of` is what asks for it. The date is lost:
`Kept::Partly { lost: [Modified] }` for each file that had one. With verify both sides are read back over the cable. A
move then goes on with m3, m4, m5.

**Copy under a new name** (`Copy` with `As`, in the item's own folder): refused before the question without
`copies_within`; the name question as the disk's; a name taken, at the plan or at the act, is asked again, never as a
conflict; a folder is made, then its content copied within. **Move to a new folder**: `into_new_folder_question`;
`make_folder`; the items moved into it by their route, with no other question; a refusal after the folder is made ends
`Failed` with the report, the folder and what was moved staying. The route is judged before the name is asked, so no
folder is made for a move that cannot be.

**What each stop leaves.** Tests on `MemoryZoneFiles`, "wire" on `FakePhone`; and the rows of 04/09 that name
`copy_within`:

| When                                                     | What is there                                         | Said                                  | Test                                                                  |
| -------------------------------------------------------- | ----------------------------------------------------- | ------------------------------------- | --------------------------------------------------------------------- |
| within: the move refused after the old one went to `o`   | the source in `A`, the old one back at `T`            | the error                             | `a_refused_move_gives_the_old_one_its_name`, `…_wire`                  |
| within: unplugged between the rename and the move        | the source in `A`, the old one at `o`                 | `left-replacing`                      | `an_unplug_in_a_replacing_move_names_both`                            |
| within: the source is an entry without its file, any answer to a conflict | all as before                          | the error, `failed.changed`           | `a_source_without_its_file_never_costs_the_last_copy` (R and D, of 3 bytes with each `LeftoverActs`, of 0 bytes with `Refused`; by the move and by `copy_within`: Replace, Delete the old one, Rename the existing, Keep both; the file at `T` its only copy; `acts()` empty), `…_wire` (`Leftover::Refused` too) |
| within: the source's file goes after s1, the move "done" | R: the old one under a visible name; the empty entry at `T` | `kept.replaced`, `failed.changed`  | `a_move_that_was_only_called_done_removes_nothing` (R; `lose_file` by `watching(MoveTo, 1)`), `…_wire`; D: `a_move_called_done_is_not_counted_when_it_cannot_be_read` |
| within: the move changed the list alone                  | the source on the disk in `A`; R: the old one whole, visible | `kept.replaced`, `failed.changed` | `a_move_in_the_list_alone_never_gives_the_name_back` (`changing_the_list_alone(MoveTo, 1)`; each answer, R and D) |
| within: the old one renamed in the list alone            | the source in `A`, the old one whole on the disk at `T` | the error                           | `an_old_one_renamed_in_the_list_alone_is_never_moved_onto` (Replace, Rename the existing) |
| within: a move to a free name in the list alone          | it in `A` on the disk, its folder never removed by us | `failed.changed`, not counted         | `a_move_to_a_free_name_in_the_list_alone_is_not_counted` (R and D, a file, a folder with a file, into a new folder too; no Retry asked; every file still in `files()`) |
| within: S's own rename (s2, Keep both) in the list alone | it in `A`, whole, its name given back or named        | `failed.changed`                      | `a_source_renamed_in_the_list_alone_is_not_moved` |
| `copy_within`: an announcement whose send never came, or another case beside it | the source; the old file with its bytes; the entry removed, or left and named | the error, perhaps `left-unfinished` | `a_copy_within_never_deletes_what_may_stand_for_an_old_file` (after 0 bytes and after a part), `…_wire` (`Refuse` of `SendObject`; `ignoring_case`) |
| within: a child of a merge moved in the list alone       | it and its folder in `A`                              | `failed.changed`                      | `a_merged_folder_stays_when_a_move_inside_was_only_called_done` (a file, a folder with a file; R and D) |
| within: the old one is an entry without its file         | the source in `A`                                     | the error, or `failed.exists`         | `an_old_entry_without_its_file_costs_a_move_nothing` (R and D, each `LeftoverActs`), `…_wire` |
| source and target one file through two entries of one folder | all as before                                     | `Refused`, `same-folder` or `into-itself` | `one_file_by_two_paths_is_never_replaced_by_itself` (R and D; a move and a copy within; `with_second_entry` of the folder), `…_wire` (two folders `Camera` and `camera`, each with `x`: no request that changes) |
| within: the old one has a twin or a second entry, or gets one before r2 or the delete | all as before            | `skipped.twin`, `skipped.one-file`    | `a_move_never_replaces_what_does_not_stand_alone` (R and D; also by `watching`), `…_wire` |
| within, D: the source is listed under a number           | all as before                                         | the error                             | `a_numbered_source_is_refused_before_the_old_one_is_deleted`, `…_wire` |
| within, R: the same, the move refused after s2           | the source in `A` under its listed name, the old one at `T` | the error                       | `a_numbered_source_keeps_its_listed_name_when_the_move_is_refused` |
| within: the move's answer lost                           | the item in `A` or `B`, the old one at `o` if any     | `unknown`, or `left-replacing`        | `a_lost_move_never_removes_the_old_one`                               |
| within: Keep both, the move refused                      | the source in `A` under its own name                  | the error                             | `a_refused_keep_both_gives_the_source_its_name`                       |
| `copy_within` cancelled between two blocks               | the source, no copy                                   | `Cancelled`                           | `a_cancelled_copy_within_leaves_nothing`, `…_wire`                     |
| `copy_within` unplugged                                  | the source, perhaps the hidden part                   | `left-unfinished`                     | `an_unplug_in_a_copy_within_names_the_part`                           |

**Each act of a removal, once more.** `S`, `T`, `o` and `t` as in 04/06, whose table holds for the copy's own acts.
"Only said": answered as done, the disk as it was, whatever the list says. No cancel is looked at from the first act
that changes something to the item's end, but inside a copy.

| Act | Refused | No answer | Only said | So the whole copy is |
| --- | ------- | --------- | --------- | -------------------- |
| within: s2, `S` given its listed name | `S` in `A` | in `A`, one name or the other | the move is refused or does not stand | `S` in `A` |
| within: Keep both, `S` numbered | `S` in `A` | in `A`, one name or the other | the same | `S` in `A` |
| within: the old one put aside (r2, Rename the existing) | both as before | `S` in `A`, the old one at `T` or `o` | it does not stand: nothing takes its name | both, each on its own |
| within, R: the move | r4: both as before | `S` in `A` or `B`, the old one at `o` | `S` on the disk in `A`, the old one visible | both |
| within, R: r5, `o` removed | `o` visible | perhaps gone | `o` stays, hidden | `S`, opened at `T` |
| within, D: `T` deleted | both as before | `S` in `A`, nothing sent after it | `Exists`: `S` in `A`, `T` as it was | `S`, read right before |
| within, D: the move | `S` in `A`, `T` gone as its question said | `S` in `A` or `B` | `S` on the disk in `A`, said | `S` |
| within: a merge's child, then its folder | the child and the folder stay | the run ends, the folder stays | the child does not stand: the folder stays | the child |

## Tests

- `move_within.rs`, negative: the rows; `one_of_two_entries_moved_alone_is_said_in_the_question` (within, and into a
  new folder as its `danger`); `a_folder_into_itself_is_refused`, `another_case_at_the_target_is_asked_about`,
  `a_number_taken_in_either_folder_is_not_used`,
  `an_item_listed_under_a_number_is_named_so_before_it_moves` (`with_twin`; `acts()`: `Rename`, `MoveTo`, and with a
  Replace the `Rename(S)` before the `Rename(T → o)`), `a_keep_both_that_cannot_be_undone_names_where_the_item_is` (a
  second entry of the source has its name), `without_a_rename_a_replace_asks_to_delete_first`; positive:
  `a_move_is_one_act` (`acts()` exactly `MoveTo`), `replace_moves_between_the_two_renames_of_the_old_one` (`Rename(T →
  o)`, `MoveTo`, `Remove(o)`), `merges_two_folders`, `without_the_move_it_copies_within_then_removes`,
  `its_own_folder_does_nothing`.
- `copy_within.rs`, negative: the rows; `a_copy_within_that_cannot_be_is_refused_before_the_question`,
  `a_new_name_taken_meanwhile_is_asked_again`; positive: `bytes_never_stream_between_two_storages` (`WriteNew` in
  neither `calls()`; each `Open` is a proof's), `the_lost_date_is_a_line`, `copies_a_folder_under_a_new_name`,
  `moves_between_two_storages_after_the_check`.
- `to_new_folder.rs`, negative: `a_move_that_cannot_be_makes_no_folder`,
  `a_refusal_after_the_folder_ends_failed_with_its_report`, `cancel_makes_and_moves_nothing`; positive:
  `moves_the_items_and_lands_on_the_folder`.
- `parity.rs`, new rows: a move to a new folder across; a copy under a new name.
- `crates/mtp/tests/it/files/within.rs`, negative: `a_taken_name_sends_nothing`,
  `a_target_folder_that_is_another_by_now_gets_nothing`, `no_bytes_follow_an_answer_that_names_another_place`
  (`PutsElsewhere`: neither `SendObject` nor an edit), `a_broken_list_of_the_folder_sends_nothing`,
  `no_room_sends_nothing`, `a_source_that_shrank_leaves_nothing`, `a_stop_ends_the_edit_before_it_looks`,
  `a_replug_between_two_blocks_is_changed`; positive: `the_order_of_a_copy_within` (the table's requests),
  `the_number_answered_to_a_partial_send_is_not_compared`, `past_4_gib_the_offsets_are_64_bits`,
  `another_listing_gets_its_turn_between_two_blocks`.
- `crates/e2e/tests/it/phones/moves.rs`, negative: the rows with "wire";
  `a_move_into_a_folder_that_is_another_by_now_moves_nothing`,
  `a_name_renamed_on_the_phone_after_the_panel_listed_it_stops_a_move_and_a_copy_within` (`rename_on_phone` to another
  case of the target, its event held, and never sent: a conflict, the file there keeps its bytes),
  `a_moved_folder_is_removed_only_when_it_lists_nothing` (`mistake_kind`, `TrailingBytes`: it stays, said),
  `the_same_at_every_request_of_a_replacement` (the table of 04/09 over every request of a replacing copy and of a
  replacing move within, on R and on D, its source there as the whole copy: the old or the new one is whole, always),
  run again with a source, then with an old one, that is an entry without its file, each `LeftoverActs` and
  `Leftover::Refused`; positive: `a_move_within_is_one_move_object` (of the requests that change; the moved item is read
  after it), `two_equal_names_are_both_moved_within` (two files, each with its own bytes),
  `a_move_to_the_other_storage_copies_checks_and_deletes`.

## Checks

- `cargo nextest run -p commander-core -p commander-mtp -p commander-operations -p commander-app`
- `npm run test:e2e:core` (every golden unchanged)
- `grep -rn "Unavailable" crates/operations/src/zones` names nothing; no `expect(dead_code` is left in
  `crates/operations/src` nor on `acts`, `files` of `crates/mtp/src`
- `git grep -n "expect(dead_code" -- crates/mtp/src`: none on a module; an operation only the probes send is marked by
  itself, with that reason
- `npm run lint:rust`, `npm run check:crate-deps`, `npm run check:machete`; 04/03's `git diff` check, empty
- `npm run pre-push:affected`: the sub-plan is whole

## Docs

- `docs/restrictions/deletion-safety.md`, "On a phone": a move within, between its storages, what each stop leaves.
- `docs/architecture/README.md`, "Modules and operations": the two routes within. `docs/testing.md`: the second table of
  every request.
- This plan's `readme.md`: its statuses, "Conclusions".

## Notes from the implementation

Built in three parts, each a commit. **Part A**, `feat(mtp): copy a file within a phone`: `crates/mtp` alone, so
`PhoneFiles::copy_within`, the two facts, their tests, the bans of the three editing requests, and "A copy within the
phone" in the deletion safety page. **Part B**, `feat(operations): move within a phone`: the route `Move`, its
tests and its part of the docs. **Part C**, `feat(operations): copy within a phone` and `feat(operations): a new name
and a new folder on a phone`: the route `Within` with the table of every request of a replacement, then the two
operations that make a name of their own.

Part A, where it differs from the text, or the text left it open:

- **Right before `BeginEditObject`**, in its turn, two questions come that the table does not have: `same_object(item)`,
  as a new entry that stands for the source's file has emptied it, then the info of the new handle. It must be a file of
  0 bytes under the name and in the folder that were sent. That the handle is not the source's own is certain before:
  one known in this session is refused at the answer to the announcement, and no byte is sent.
- **Between two blocks** the new object is asked about once more, right before its `SendPartialObject`, when an event
  named it since, or on a phone that tells no change. It must be as long as what was handed over, or empty, as a phone
  may say the old size until the edit ends. A quiet phone that tells its changes gets exactly the table's requests.
- **An empty file is not opened for editing**: `SendObject` with its empty phase has made it.
- The room is asked for the whole size, though what is announced has none.
- `written` is called between two turns, once for each block the phone took.
- A source of another storage of the phone is found by its handle and its path in that storage's tree
  (`Trees::storage_of`).
- `EndEditObject` is sent once for a copy. Refused at the end of a whole copy it is not asked again: what is there is
  looked at, and is `Unknown` where the phone says an old size beside bytes it has. After a `BeginEditObject` that was
  refused by a code that says so there is nothing to end.
- A source that is gone by the last check is `NotFound`, as in every check of an item; the report's line is the same.
- A phone lost after the announcement is `Unconfirmed` or `Gone`, never `Silent`.
- No module of `crates/mtp` has an `expect(dead_code)` any more; `GetObjectPropsSupported`, which the probes alone send,
  has its own.
- `another_listing_gets_its_turn_between_two_blocks` is with the keeper's tests (`src/zones/keeper/tests/runs.rs`), as
  only they can wait until a listing waits.

Part B, where it differs from the text, or the text left it open:

- **The source is read after the last answer**, not before the delete-first question, so once is enough: nothing is
  asked between its read and the delete, and the read is of the very item, by its size and date.
- **One look more, right before the move of a Replace**: the old one was put aside meanwhile. A phone lost there has
  moved nothing for sure, and `left-replacing` names both. A phone lost in the move itself may have done it.
- **A move that was not answered or not proved is said with both places** (`one-of-two`), not as `unknown`, and of a
  Replace the old one is named beside it (`kept.replaced`), not `left-replacing`, which would say as a fact where the
  source is. The ruling on renames, taken for the move too. A move that is only said, its item read where it was, has
  `failed.changed` alone.
- **A refused Replace is not looked at again** also when the name was taken (`Exists`), as that of a copy is not: the
  old one gets its name back, or a visible one.
- **A source listed under a number, not proved under its listed name**: its file may lie at the name it has on the
  phone. That is its twin's, which is named and shut too. With the twin gone nobody here knows it: `unknown`.
- **Keep both on a phone that cannot rename** ends `failed.unsupported`, nothing touched. Part C copies within there.
- **An emptied folder that another entry may be too stays** (`core.report.kept.one-folder`, a key of its own): the phone
  deletes a folder with all that is in it, also what only the other entry lists. The emptied folder of a move between
  two devices has no such check.
- **An emptied folder that lists something again has a line** (`kept.new-items`), so that no item stays in silence.
- **Items in the destination already** are passed over only when the two folders are one by their path, for every move.
- **What a move takes with it is named by what it was when it was found**: the answer to a rename says no company.
- **The places of the code**: `zones/within.rs` the item's way, `zones/within/own.rs` the source and its names;
  `hide_the_old` (`replace.rs`) and `remove_moved` (`transfer.rs`) are split out for both. The tests with "wire" are in
  `phones/moves/within.rs`, every call of every way in `zones/move_within/sweep.rs`.

Part C, where it differs from the text, or the text left it open:

- **One act differs between a streamed copy and one within**: `Bytes` (`zones/bytes.rs`) is a reader or a proof, and
  `send` calls `write_new` or `copy_within` by it. There is no second executor of a copy, so `zones/within.rs` holds the
  moves of the phone's own alone.
- **A source that gives no byte** ends `failed.changed` here, not `skipped.changed` as a streamed copy whose reader
  finds it changed: a short read is not told from a file that went.
- **The question of a copy within says that the dates are lost** (`core.question.transfer.no-dates`): it is known
  before.
- **An item found under another path than the panel showed** is skipped in a copy within and a copy under a new name
  too. A streamed copy goes on by the name it finds, as before.
- **Keep both on a phone that moves and cannot rename** copies the source, a folder item by item, and removes each item
  after its copy was read. A source listed under a number goes this way too: nothing has to be renamed for it.
- **The check for another entry of an emptied folder** is one function, `remove_emptied` (`zones/transfer.rs`), also for
  a move to the Mac and between two phones. The Mac's own folders are not asked.
- **A move into a new folder is planned before its question**, as if into a folder of the proposed name; the targets are
  put right once the folder has its name. A move of nothing, or of what is left out alone, asks nothing and makes no
  folder. The danger is one line, so of several such items the question names the first and counts the others; the
  report has a line for each.
- **In a new folder each item is read before its move**, not only after it, and a folder without a file that listed
  something has to list something in its new place (`Proof::NoFile`). Since the review every move does so.
- **A name typed for a copy that is taken** is an end of its own (`ItemEnd::Taken`), raised where a conflict would be
  asked about, so nothing of the copy's way had to be written twice.
- **The operations that were `Unavailable`** are gone from the dispatch; one item under a new name in another folder is
  refused as no plain path, as the disk's executor does.
- The tests of a copy under a new name are in `copy_as.rs`, those with "wire" in `phones/moves/by_a_copy.rs`, the table
  in `phones/moves/replacement.rs`. Two storages are two folders of one zone in memory (`zones/storages.rs`).

After the review of part B:

- **Every item is read before it moves**, a folder onto a free name too. The text asked only for a read after it there,
  and a folder that moved in the list alone and lists nothing in its new place passed as an empty one: a merge then
  deleted the folder its files still lay in. `reads` is gone.
- **Nothing is merged into a folder that does not stand alone**, on every route, also those of 04/04 to 04/07
  (`resolve_without`), with the line that a file has for it.
- **Rename the existing where the existing folder holds the incoming file** (`F/F` moved to where `F` is) skips the
  file: it would go along with the folder.
- **The question of a move within has no "verify"**: no byte is copied.
- **Not closed**: a second entry of an emptied folder that comes between the look and the delete is not seen. The turn
  of the delete asks for the folder's own content, not for the names beside it.

After the review of part C:

- **Nothing is written into a folder that has a double** (`stands_apart`, `zones/plan.rs`), for every operation and
  route, as `destination` is the one way to a folder. So the two paths of one file never get as far as the check of one
  place. It costs one look for each folder above the destination. The own folder of an item is asked only where the item
  gets a name in it, and an item may leave a doubled folder.
- **An item listed under a number is left out of a move into a new folder** where nothing can be renamed; alone it asks
  nothing and makes no folder. A plain move of it is asked and then fails, as before: no folder is made for it.
- **The verify is offered in a move within** where Keep both would copy, so on a phone that cannot rename and copies.
- **The tables judge every file after a run**: whole, or named in the report. On the wire each fault has to happen, up
  to the last request that changes something or reads a file. After it come looks and lists, the last of the run and
  those of the panels, which list their folders again: a fault may wait in vain there, and that is the one exception.
- **A copy under a new name whose folder got another case of its name** while it was asked is skipped as changed.

## Commit

`feat(operations): move and copy within a phone`

## Pre-flight

Checked against the other steps, the design and the code; each ruling binds this step.

- **The hold** (04/02): one phone, held once by each side of the run, to its end. `copy_within` asks and sends in a turn
  for each block, so the object it opened for editing lives through all of them only in one session; the removal of the
  source after it too. A `Stuck` or a pulled cable ends the run at once, what was begun is named as the table says.
- A move within the phone gives the second of two equal names its listed name first, as `MoveObject` would land it on
  the first.
- A source is removed by m5 after m3 and m4; the folder of a merge within, only when each child was read in its new
  place. An unknown answer anywhere before keeps it.
- What the checks rest on is in one place each: `open` asks an empty file (04/02), `same_place` judges two paths
  (04/02), `proof_of`, `stands`, `rename_proved` and `put_aside` read before something goes, `acted` says what
  an answer means (04/06). This step calls them.
- What is left and cannot be closed by the protocol: a program on the phone that deletes the source between s1 (or d1)
  and the move (or `copy_within`) on a D phone, whose old one was deleted in between; an entry without its file that
  says 0 bytes and whose read is called done. 05/02 says both.
