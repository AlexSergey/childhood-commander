# 023/04/09 — Moves across devices

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-13 · **Modules:** operations, testing, e2e, docs

The first operation that removes a source. Across devices a move is a copy, checked, then read in its place, then the
source looked at again and removed; a folder goes last, when it is empty. The route of each run is chosen here, once.
The design: [`../00-design.md`](../00-design.md), "The operations" ("Moves and deletes", "What can go wrong"); agent's
calls 4 and 49.

**After this step** files and folders move between the Mac and a phone and between two phones. A move and a copy within
a phone are still `Unavailable`.

## Consumes

- 04/03: `DiskFiles::settle`, `LOCKED`; 04/04: the plan, the acts of one file, the folders; 04/06: `proof_of`, `stands`,
  `acted`, the replacement r1–r6; 04/07: D, the notes, `file_calls`; 04/08: the removal of an entry, `one_file_notes`,
  `one_file_lines`.
- As built: `Transfer`, `REPORT_KEPT_SOURCE_CHANGED`, `REPORT_FAILED_LOCKED`.

## Files

- `crates/operations/src/zones/route.rs`, `zones/transfer.rs` (new); `zones/{plan,copy,place}.rs`, `zones.rs` — a
  `Move` with `Into` by `Route::Stream`; every other route `Unavailable` until 04/10.
- `crates/operations/tests/it/zones/move_across.rs` (new), `zones/parity.rs`.
- `crates/e2e/tests/it/phones/moves.rs` (new); `phones/browsing.rs` — a move across leaves the list of the refused.

## Produces

```rust
// crates/operations/src/zones/route.rs
/// How the items of a run get from one side to the other; chosen once, before the question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Route {
    /// The bytes are read from one side and written to the other (04/04, 04/06, 04/07).
    Stream,
    /// The device copies within itself.
    Within,
    /// The zone moves the item itself.
    Move,
}
/// `None` when the device can do neither: `Unavailable` here, a refusal with its words from 04/10.
pub(crate) fn route(from: &ZoneFacts, to: &ZoneFacts, same_zone: bool, moving: bool) -> Option<Route>;
```

| The two sides                                                    | A copy                                 | A move                                                            |
| ---------------------------------------------------------------- | -------------------------------------- | ----------------------------------------------------------------- |
| `device` differs, or is `None` (the Mac)                         | `Stream`                               | `Stream`, then the source removed                                 |
| one zone                                                         | `Within` with `copies_within`, else no | `Move` with `moves`; else `Within` with `copies_within`; else no  |
| two zones of one `device` (two storages)                         | `Within` with `copies_within`, else no | `Within` with `copies_within`, then the source removed; else no   |

Two zones of one `device` are never `Stream`: the reader would wait for the turn the writer holds. Both read-only checks
are made before the question: a move needs its **source's** zone writable as well (`may_change` and `read_only` of both
sides).

### A move across devices

Each file is the whole of 04/04, or of 04/06 and 04/07, first, then its source. `before` is the source as act 2 saw it.

| #  | Act                                                                                                      | Checked right before                                                | When it fails, and what is there then                                                                               |
| -- | -------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------- |
| m1 | the copy placed under its name, its size read back (its content with verify), the old item put away      | as a copy                                                           | the source untouched; the copy's line                                                                               |
| m2 | to the Mac: `settle(F)`: the file was on the disk already (`sync_all`), now its name is                  |                                                                     | the source kept: the error's line                                                                                   |
| m3 | `stands(T)` (04/06): the item just placed, of its whole size, opened at its place, with the proof of `S`. Always, though act 10 or r5 did it: `o` was removed since. To the Mac after a swap the item compared is a `look(T)` taken right after the swap, as the swap changes a file's status change and so its id (04/03) and answers no item: of the whole size, and proved |      | the source kept: `core.report.failed.changed`, as no copy can be vouched for                                        |
| m4 | `look(S)` equals `before`: the id, the kind, the size, the date                                          |                                                                     | the source kept: `core.report.kept.source-changed`                                                                  |
| m5 | **`remove_in_zone(S)`**                                                                                   | admitted; `C`: still itself (on the Mac its status change too)      | refused: both stay, the error's line (`failed.locked` for a locked one on the Mac). No answer: `core.report.unknown` |

- A cancel is looked at before m1 and inside the copy, not between m2 and m5: after the copy is placed the item is
  finished or its source is kept.
- **One of two entries of one file** (`one_file_with` or `twins`, 04/02), an other not among the items the plan keeps:
  the question has the delete's note (`one_file_notes`, 04/08), as m5 or the phone's own move may take what the other
  entry showed. So has every move's question, within a phone too; the one of a move into a new folder has the first such
  note as its `danger`. And each such item, once it is moved, has the line `REPORT_ONE_FILE_TAKEN` (`one_file_lines`):
  with the move's confirmation off (`core.confirm.move`) the question answers itself and nobody saw the note. The
  setting is respected, the line is always there. An other that was selected and that the plan left out, as its name
  clashes at the target, is not among them: the note and the line name it. With both kept there is none: the first is
  moved whole, the second may then be gone, which its line says; no byte is lost.
- An item counts (`items_done`, `done`) only after m5 was answered. Skipped, failed or cancelled, it keeps its source. A
  conflict never offers Resume.
- **A D phone as the destination, Delete the old one**: the source is the only copy while it is written, so m3 is what
  allows m5.
- **A folder's source** goes last, after its content: only when every entry inside was moved, by **`remove_in_zone`**,
  which finds it empty; `NotEmpty` keeps it, with the line `core.report.kept.new-items` (the disk's says nothing). A
  folder on the Mac is removed by the system's own "only if empty".

**What each stop leaves.** Tests on `MemoryZoneFiles`, "wire" on `FakePhone`; what is said of `copy_within` is 04/10's:

| When                                                     | What is there                                         | Said                                  | Test                                                                  |
| -------------------------------------------------------- | ----------------------------------------------------- | ------------------------------------- | --------------------------------------------------------------------- |
| cancel while the copy of a move is sent                  | the source, no copy                                   | `Cancelled`                           | `a_cancelled_move_keeps_its_source`                                   |
| the copy's size or content differs                       | the source, no copy                                   | the copy's line                       | `a_copy_that_fails_its_check_keeps_the_source`                        |
| a conflict skipped                                       | both as they were                                     | `skipped.answered`                    | `a_skipped_item_keeps_its_source_and_its_folder`                      |
| unplugged after the copy was placed, before m5           | the source and the copy                               | the run `Failed`, the item not counted | `an_unplug_before_the_removal_keeps_both`, `…_wire`                   |
| the Mac's folder cannot be settled                       | both                                                  | the error                             | `a_folder_not_settled_keeps_the_source`                               |
| the source written since its copy began                  | both                                                  | `kept.source-changed`                 | `a_source_written_after_its_copy_is_kept` (the phone's, the Mac's)    |
| the copy gone or replaced before m5                      | the source                                            | `failed.changed`                      | `a_copy_that_is_not_there_any_more_keeps_the_source`                  |
| the copy renamed in the list alone, or its file gone, its entry as before | the source                           | `failed.changed`                      | `a_copy_that_cannot_be_read_in_its_place_keeps_the_source` (R: `changing_the_list_alone`, with a free name and a Replace; R and D: `lose_file`; across and by `copy_within`), `…_wire` (the file goes) |
| m5 refused                                               | both                                                  | `kept.source-not-removed` and why, `failed.locked` | `a_source_that_cannot_be_removed_is_said`                             |
| m5's answer lost                                         | the copy, perhaps the source                          | `unknown`                             | `a_lost_removal_is_unknown_and_not_counted`                           |
| a child of a folder kept, or added meanwhile             | the folder with it                                    | the child's line; `kept.new-items` of the folder when something was added | `a_folder_that_still_holds_something_stays`                           |
| D destination, unplugged after the old one was deleted   | the source, perhaps a part                            | `left-unfinished`                     | `after_delete_first_a_move_keeps_its_source`                          |

**Each act of a removal, once more.** `S`, `T`, `o` and `t` as in 04/06, whose table holds for the copy's own acts.
"Only said": answered as done, the disk as it was, whatever the list says. No cancel is looked at from the first act
that changes something to the item's end, but inside a copy.

| Act | Refused | No answer | Only said | So the whole copy is |
| --- | ------- | --------- | --------- | -------------------- |
| across, or by `copy_within`: the copy placed (m1) | the copy's rows | `S` kept | m3 cannot open `T`: `S` kept | `S` |
| m5, `S` removed | both stay | the copy, perhaps `S` | both stay, `S` listed again | the copy, opened at `T` |
| a folder of the source, empty by its list | it stays | perhaps gone | it stays | each file inside, by its own m3 |

## Tests

- `crates/operations/src/zones/route.rs`: the table, negative rows first (`two_storages_of_one_phone_never_stream`,
  `a_phone_that_can_do_neither_is_refused`); positive `each_pair_of_sides_has_its_route`.
- `move_across.rs`, negative: the rows above; `one_of_two_entries_moved_alone_is_said_in_the_question` (to the Mac,
  within and into a new folder in 04/10; a second entry and a twin; both among the items: no note; one of them left out
  by the plan: the note; Cancel changes nothing), `with_the_confirmation_off_it_is_said_in_the_report` (nothing asked,
  the line); `a_move_from_a_read_only_phone_is_refused_before_the_question`, `a_move_never_offers_resume`,
  `a_move_into_the_zone_the_rule_does_not_name_is_refused`; positive: `the_source_goes_after_its_copy_is_under_its_name`
  — by `watching(Remove, 1)` on the phone, the Mac's file is at `T`, whole, with no hidden name beside it; and on a
  phone as the destination, its `acts()` end before the Mac's source is gone; `a_folder_moved_whole_leaves_no_source`,
  `a_locked_source_on_the_mac_is_kept_and_said`, `a_move_that_replaces_on_the_mac_removes_its_source` (after the swap
  the id is another one).
- `parity.rs`, new rows: a tree moved across two volumes; a source written since; a folder with a skipped child; a
  cancel mid-file.
- `crates/e2e/tests/it/phones/moves.rs`, the recorded order on the fake phone, negative: the rows with "wire";
  `two_handles_of_one_file_moved_to_the_mac_lose_no_byte` (`like_the_first`: the first copy whole, the second item's own
  line), `a_move_to_the_mac_deletes_after_the_file_is_whole` — of `calls()`, the last `GetPartialObject64` is before the
  only `DeleteObject`, and the request right before it is `GetObjectInfo` of the same handle;
  `a_move_between_two_phones_deletes_after_the_other_read_its_size` (`when(DeleteObject, 1)` on the first phone looks at
  the second: the file there is under its name with all its bytes, and its size was asked and its first bytes read);
  `an_unplug_of_either_phone_never_loses_the_file` (a table of `UnplugAfter` at every request of the move of one file:
  after each, the file is whole on one of the two under a name the report or the panel shows); positive:
  `two_equal_names_are_both_moved_to_the_mac` (two files, each with its own bytes).

**A table of "every request"**, this one and the one of 04/10, is the plan's last word on losing a file: the run is made
once to count its requests, then once for each of them and each of `UnplugAfter`, `Silent` and `Refuse`, on fresh
phones; afterwards the file's bytes are looked for on every side (`objects`, `content`, the Mac's tree). `fail_at(n,
..)` counts by operation, so `n` runs to how often that operation was counted and never further: a cue that never
happens fails the test (`assert_kept`). `SendObject` is cut before its first byte (`UnplugAfter` 0, `Refuse`) and in the
middle.

## Checks

- `cargo nextest run -p commander-operations`
- `npm run test:e2e:core` (every golden unchanged)
- `npm run lint:rust`, `npm run check:crate-deps`; 04/03's `git diff` check, empty

## Docs

- `docs/restrictions/deletion-safety.md`: "A move across volumes removes a source only after its copy is checked" —
  between zones, m1–m5, the Mac's folder settled first.
- `docs/architecture/README.md`, "Modules and operations": the routes. `docs/testing.md`: the table of every request.

## Commit

`feat(operations): move to and from a phone`

## Pre-flight

Checked against the other steps, the design and the code; each ruling binds this step.

- **The hold** (04/02): each phone of the move is held from the plan until the last source and the emptied folders are
  gone. The check of the copy and the removal of its source (m3 to m5) are several turns and belong to one session:
  after a new one the source is `Changed` and stays. A `Stuck` or a pulled cable between them ends the run at once, the
  source kept.
- 03/03 keeps the second number of two equal names after the first is moved, so `look(S)` still finds it and m4 does not
  skip it.
- The recorded order is read through `file_calls` (04/07), here as well: what `commander-phones` asks is not a step of
  the move and is not counted.
- A source is removed on one condition only, m5 after m3 and m4. An unknown answer anywhere before keeps it.

## Notes from the implementation

Where the code differs from the text, or the text left it open:

- **The route** is asked of the facts of two phones alone: a side on the disk is a device of its own, and a folder that
  is not there has no facts. Two sides without a device are `Stream` by the first row of the table, also when they are
  one zone; a phone always has a device. The `copies_within` that counts is that of the zone that gets the copy.
- **`transfer.rs` has the start of a copy and of a move** (`copy_into` of `zones.rs` before) and m2 to m5 (`Moving`).
  The walk over the plan stays one, in `copy.rs`.
- **What m3 compares** is the item as it was checked, at its new path, also after the swap on the Mac: `stands` tells
  one item by its place, its size and its date, so a look right after the swap would add nothing, and would take what a
  program wrote there meanwhile for ours.
- **m2 settles the new folders too.** A folder that the run made is a name in the folder above it, which the sync of the
  file's own folder does not hold. Each such name is settled once, before the first source below it goes.
- **A source that is listed on after its removal was called done** is said as unknown and not counted, by one look right
  after it: in a folder it would else keep the folder without a word. The look is not made on the Mac, and one that
  fails changes nothing.
- **A zone lost before m5** has the item's line too (`failed.gone`, `failed.silent`), beside the end of the run.
- **An old file of a Replace whose removal nobody answered ends the run before m2**, so its source stays.
- `Changed` and `NotFound` at m5 are `kept.source-changed`, as at m4. A refused removal is not asked about.
- **The source's zone is asked whether it is read only** once its items were looked at, so that one that is missing is
  said as missing. The disk's executor does not ask it.
- **The notes of the question** come after those of the zone, the first ten and "and N more" (`first_notes`, which the
  delete's question uses too). The lines of the report are of the source as it was right before it went, so they name
  company that came after the question too.
- `with_the_confirmation_off_it_is_said_in_the_report` is in `phones/moves.rs`: the engine answers such a question.
- The table of every request is made for a free name and for a Replace, to the Mac, from it and between two phones, for
  a phone that renames and for one that cannot.
- **After the join with 04/08**: what `one_file_lines` says is a `Note`, as the item was moved. A folder that meets one
  listed under a number is not merged into it, so its source stays whole. A folder's date is compared nowhere: what goes
  out of it changes it, and that it is empty the zone finds right before its removal. Where a file landed is told by
  `Placed`, for a saved list too.

After the review.

- **The copy on the Mac is proved by tests inside the crate** (`zones/transfer/tests.rs`): nothing from outside comes
  between its placing and m3.
- **An item found under another path than the panel showed is skipped** in the plan of a move and of a delete, as the
  rename does: `as_shown`, one function for the three. The question does not name it.
- **m4 compares the path too**: a source that an app gave another case of its name meanwhile has its id still.
- `Changed` and `NotFound` as the answer of m4's look are `kept.source-changed` too.
- **A run that ends on the old file of a Replace says it of the item** (`core.report.kept.source-stopped`, new:
  “{name}” was copied, and the original was kept: the move ended before it was to go.).
- **The other entry of a file is named also when nobody knows whether the source went**: its file may be gone there too.
- Two hard links of the Mac's moved together: the second is skipped as changed, a row of `parity.rs`.

After the final review.

- **A source that stayed says that its copy is there** (`kept` and `not_settled`, `zones/transfer.rs`):
  `core.report.kept.source-not-removed` with the reason, of a folder `core.report.kept.folder-not-removed`. Before, it
  said that the file could not be written. A locked source and a changed one keep their own lines.
- **A folder that gained something is said**, the innermost alone, and not when the plan itself left something of it
  out.
