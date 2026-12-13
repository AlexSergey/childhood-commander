# 023/04/07 — Copy to a phone

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-13 · **Modules:** operations, testing, e2e, docs

Files and folders copied to a phone, from the Mac and from another phone. A phone that renames gets each file as 04/06
places it; one that cannot rename gets it under its real name, and replacing there needs the old one deleted first,
which a question of its own asks every time, Skip by default. What may be left behind is always named. The question's
notes say what a phone does not keep, and the whole order is proved on the wire. The design:
[`../00-design.md`](../00-design.md), "The operations" ("Planning and asking", "A replacement"); decision 8; agent's
calls 3, 10–12, 14.

**After this step** a release build copies to a phone; a development build only to the tests' own. Its review starts
from the tables here and in 04/06, and no build of it is given to anyone before 01/03 has run on the phones (the
design's "Measured first").

## Consumes

- 04/06: `proof_of`, `stands`, `put_aside`, `acted`, `stands_alone`, step L, R whole. 04/05: `delete_first`,
  `conflict_without`, `delete_first_question`, the notes, `write_new`, `make_folder`. 04/04: the plan, the question.
- 02/02: `FakePhone`'s faults, abilities and `when`.

## Files

- `crates/operations/src/zones/place.rs` — `Placing::Direct`; `zones/{conflict,plan}.rs`, `zones/plan/confirm.rs`;
  `zones.rs` — the dispatch: a phone as the destination of a `Copy` with `Into` runs.
- `crates/operations/tests/it/zones/{to_phone,delete_first}.rs` (new), `replace.rs`, `support.rs` — the memory is a
  `Phone` from here, `to_zone.rs` joined into `to_phone.rs`.
- `crates/e2e/tests/it/phones/copy_to.rs` (new); `phones/support.rs` — `file_calls`; `phones/browsing.rs` — a copy to
  the phone leaves the list of the refused.

## Produces

### One file to a phone that cannot rename

With the acts, the proof and step L of 04/06; `C(x)` as there.

**D, a free name.** 1–4; `look(T)`; 5 **`write_new(T)`** under the real name; 6; 7; 8. A failure: step L, or the line
`left-unfinished` naming `T`.

**D, a Replace.** The conflict's question offers no Rename the existing (`conflict_without`). Replace, also one stored
"for all", leads to `RunPolicies::delete_first`; Keep both and Skip there mean what they say; Delete the old one does,
in this order:

| #  | Act                                                                                                  | Checked right before                          | When it fails, and what is there then                                                                          |
| -- | ---------------------------------------------------------------------------------------------------- | --------------------------------------------- | -------------------------------------------------------------------------------------------------------------- |
| d1 | `look(S)` as planned; `open(S)` **and its first bytes read**, as `proof_of` judges it (d5 goes on with the same reader) |                                               | the old one untouched: the error's line                                                                        |
| d2 | `facts` and `check_size`: the free space and the old one's size hold the new one                      |                                               | the old one untouched: `failed.no-space`, `failed.too-large`                                                   |
| d3 | stop if cancelled                                                                                    |                                               | the old one untouched                                                                                          |
| d4 | `look(T)` is the item answered about, its size and date too, and stands alone; **`remove_in_zone(T)`**                  | `C`: still itself                             | refused: untouched, the error's line, nothing written. No answer: `unknown`, nothing written, the run `Failed` |
| d5 | **`write_new(T)`**, then 6, 7, 8                                                                     | `C`: the name free                            | the old one is gone, as the question said; step L or `left-unfinished`; the source is whole                     |

After 8, as ruled in the review: **`stands(T)`** with the proof of `S`; then it counts. "Only said" and the rest as in
the table of 04/06:

| Act | Refused | Only said | Cancelled |
| --- | ------- | --------- | --------- |
| d4 `T` deleted | `T` whole | still listed: nothing written, said so | d3 before it |
| d5 `T` written | nothing at `T`, as the question said | as 5, then `stands`: `failed.changed`, `T` named; the source is the copy | step L, said |

A cancel in d5 is the user's: the line of the item says it was not written. Retry after d4 starts at d1 with the name
free.

**What each stop leaves**, for D; and every row of 04/06 that says "R and D" for D, every `…_wire` of it:

| When                                                     | On the phone                                              | Said                                 | Test                                                                    |
| -------------------------------------------------------- | --------------------------------------------------------- | ------------------------------------ | ----------------------------------------------------------------------- |
| cancel while sending, D, a free name                     | as before                                                 | `Cancelled`                          | `a_cancel_under_the_real_name_removes_what_was_sent`                     |
| unplugged while sending, D                               | perhaps a part at `T`                                     | `left-unfinished` naming `T`         | `an_unplug_under_the_real_name_is_named`                                |
| D: the source cannot be read, or no room                 | the old one                                               | the error                            | `nothing_is_deleted_before_the_source_was_read`, `…_before_the_room_is_known` |
| D: cancel after d4                                       | nothing at `T`; the source whole                          | `failed.cancelled`, `Cancelled`      | `a_cancel_after_delete_first_is_said`                                   |
| D: unplugged after d4                                    | perhaps a part at `T`                                     | `left-unfinished`; the run `Failed`  | `after_delete_first_an_unplug_names_the_part`                           |
| D: d4's answer lost                                      | the old one or nothing                                    | `unknown`; nothing written           | `a_lost_delete_writes_nothing`                                          |
| D: the old one is an entry without its file, its delete "done", still listed  | the entry; nothing written                                | `failed.still-listed`                | `an_old_entry_without_its_file_costs_nothing` (D) |

### The plan and the notes

- The destination's zone: `may_change` first, then `read_only` → `Refused` `OPERATION_REFUSED_READ_ONLY_ZONE` (the disk
  keeps its own words). Two zones of one `device`: `Unavailable` until 04/10. All before the question.
- `keeps_dates` is known only after a write of this session: the first copy's question cannot say it, its report does;
  every later question does. So it is on the first phone.
- The notes, in this order: `zone_note` for a destination off the disk; `only_content_note` when the sources are the
  Mac's; `no_dates_note` when `keeps_dates == Some(false)`; the conflicts; the space (the bytes of every item: an old
  one is still there while its new one is written).
- The date's line of each item, as 04/04 says, once the zone is known not to keep dates (a date, `S.modified`, was there
  to lose).

## Tests

- `crates/operations/tests/it/zones/`: the rows above and those of 04/06 for D; and `to_phone.rs`, negative:
  `a_read_only_zone_is_refused_before_the_question`, `a_zone_the_rule_does_not_name_is_refused_before_the_question`,
  `a_link_is_refused_by_name`, `a_hidden_name_already_there_is_left_alone`; positive:
  `the_notes_say_what_the_zone_keeps`, `a_date_not_kept_is_a_line`, `copies_a_tree_and_merges_a_folder`,
  `keep_both_is_numbered_on_the_phone`, `keep_both_beside_two_entries_of_one_file_touches_neither`; `delete_first.rs`,
  negative: `replace_for_all_still_asks_to_delete_first`, `skip_keeps_the_old_one`, `rename_existing_is_not_offered`;
  positive: `delete_the_old_one_then_writes` with `acts()` exactly `Remove(T)`, `WriteNew(T)`.
- `crates/e2e/tests/it/phones/copy_to.rs`: the rows with "wire"; and the recorded order on the fake phone. The thread of
  the phones reads the storages after a write whenever it gets its turn, so `support.rs` gives `file_calls(&phone)`:
  `calls()` without `GetStorageIds` and `GetStorageInfo`, all else in order.
  - `a_replacement_deletes_only_after_the_new_size_was_read`: of `calls()`, the requests that change are exactly
    `SendObjectInfo(t)`, `SendObject`, `SetObjectPropValue(old, o)`, `SetObjectPropValue(new, T)`, `DeleteObject(old)`;
    the `GetObjectInfo(new)` that gave the size is before the first rename; a `GetPartialObject64(old)` is before the
    first rename and one between the two, one of `new` after the second, each of 64 KiB at most; the request before each
    rename is the folder's `GetObjectHandles` (or the reading of its names that followed it), and the one before
    `DeleteObject(old)` is `GetObjectInfo(old)`;
  - `without_rename_nothing_is_deleted_before_its_question` (Skip: no request that changes), then
    `without_rename_the_old_one_is_deleted_then_the_new_one_sent`: `DeleteObject(old)`, `SendObjectInfo(T)`,
    `SendObject`;
  - `between_two_phones_neither_waits_for_the_other`, `the_first_phones_unplug_removes_the_part_on_the_second`;
  - `another_case_of_a_name_is_asked_about_and_never_emptied` (`ignoring_case`);
  - `one_of_two_entries_of_one_file_is_never_replaced_wire` (`like_the_first`, R and D, each `Leftover`, Replace also
    for all: no request that changes, both entries with their bytes, the line; D: no delete-first question);
  - `another_case_renamed_on_the_phone_after_the_panel_listed_it_is_asked_about` (its event held, and never sent);
  - `on_a_phone_like_the_first_the_first_copy_reports_the_date_and_the_second_question_says_it` (`like_the_first`).

## Checks

- `cargo nextest run -p commander-core -p commander-mtp -p commander-operations -p commander-app`
- `npm run test:e2e:core` (every golden unchanged)
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings` → no change
- `npm run lint:rust`, `npm run check:crate-deps`; 04/03's `git diff` check, empty
- No real phone: the run by hand is 05/03

## Docs

- `docs/restrictions/deletion-safety.md`: "Overwrite is asked" (`delete_first`, always asked, never decided by another
  answer); "No half file under a real name" (the exception of a D phone, named in the report); "On a phone" — the tables
  in short, the instant of an app on the phone between the check and the rename, where another case of the name may be
  replaced.
- `docs/architecture/README.md`, "Modules and operations": the copy to a zone. `docs/testing.md`: the tests by wire.

## Notes from the implementation

Two commits; the first is a fix of the phone's own side (`fix(mtp): a newcomer without a name is company too`). Where
the code differs from the text, or the text left it open:

- **A phone that cannot rename has a file of its own**, `zones/direct.rs`; `place.rs` hands it the item and shares the
  look, the open, the send and the checks.
- **Where the room is not known** (the zone does not say how much is free) the old file goes only for a new one that is
  no larger: the item fails with `failed.failed` (`free-space-unknown`), and Keep both is the way. A phone was never
  seen to say so.
- **A delete that the zone itself calls only said** ends the item with `failed.still-listed` without a look: its file
  may lie at the name, listed or not.
- **After the delete every end of the item has its line**, not only a cancel while the bytes go: also a cancel in the
  question whether to try again, and a zone lost at a look, which says nothing elsewhere.
- **What stays at the real name is remembered** (`ZoneRun::shut`): a later item that lands there fails with
  `failed.exists`, also after a Replace for all, as what lies there may stand for an old file.
- **A folder that the zone put elsewhere, or does not show as it was sent**, is named by `left-unfinished`, gets no
  content and no Retry: another try would merge into what lies there. One that nobody answered for, `Busy`, `Locked` and
  `Silent` too, is `core.report.unknown` and ends the run.
- **The notes on what is kept are one or the other, never both.** What is known of the dates chooses: until a write
  showed that they are dropped, `only_content_note`, which says nothing of them and is for the Mac's items alone; then
  `no_dates_note`, for every source. Both texts changed, in the design's table too.
- **Two zones of one device** are told by `ZoneFacts::device`, right after the rule, so before a read-only zone is said.
- **The first bytes of the source are read once**: the reader keeps them and gives them again to the send
  (`Proving::read_ahead`).
- On the wire an entry of 0 bytes without its file (`Leftover::Refused`) refuses its delete with `0x2012`, which may
  mean "in part": on a phone that cannot rename such an old entry ends the run as unknown, with nothing written.
- The recorded order is compared as the whole list of requests after the last answer, on a phone whose events
  do not come, as one repeats a question.

After the review:

- **Once an old file went and its new one was not written**, `RunPolicies::delete_first_each_time` forgets the stored
  answer and offers none for all again: a phone that takes no file any more would else lose one old file after another.
  So it is, too, when the old one is listed on after its delete.
- **Every end after the delete without the new file has `core.report.deleted-first`** beside the line of its cause, and
  is never of the kind `Skipped`. Where the phone was lost after the send began and something may lie at the name (in
  the send, in the checks, in the clean-up), the line says that it is not known whether the new one was written.
- **The old one of each try is told by its id**: one that an earlier try deleted and this one finds listed is
  `failed.still-listed`, and a second one that is listed on does not take the line of the first, which did go.
- **An old one that is listed on** is said so (`failed.still-listed`): no item "appeared", as `failed.exists` has it.
- **The new file is read back under its name** (`stands`, with the proof of the source) after the checks. One that does
  not stand is named, not removed, and gets no Retry; a phone lost there is `core.report.unknown`.
- **A phone lost at a look after the delete** is said by its own error, so one that fell silent did not "go away".
- **Only the name in doubt is shut**, and what is below it (`zones/shut.rs`, 04/06), compared as two paths by the zone's
  own rule. A first version gave the path the id of its folder, and two items of one id are one place: every later item
  failed. The name of an old file whose delete is only said is shut too.

## Commit

`feat(operations): copy to a phone, keeping the old file until the new one is checked`

## Pre-flight

Checked against the other steps, the design and the code; each ruling binds this step.

- **The hold** (04/02): between two phones each side has its own, both from the plan to the end of the run. On a phone
  that cannot rename it covers d1 to d5, and so the time between the delete of the old file and the new one whole, also
  while the delete-first question waits. A `Stuck` or a pulled cable of either phone ends the run at once.
- d4 goes on as "not done" only after `Refused` (`acted`, 04/06).
- The reader kept from d1 to d5 is of another device than `T`, so it never waits for the turn d4 needs.
