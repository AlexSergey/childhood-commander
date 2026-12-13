# 023/04/08 — Delete, new, rename

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-12 · **Modules:** core, operations, testing, e2e, docs

What a panel does to the items of a phone in place: a permanent delete, entry by entry, children first, each folder
found empty right before; the Trash refused before any question, as a phone has none; a new folder and a new file; a
rename; a saved list (`WriteText`). The design: [`../00-design.md`](../00-design.md), "The operations" ("Moves and
deletes", "Planning and asking", "What can go wrong"), "What each feature does on a phone"; agent's call 20.

**After this step** everything but a move and a copy within a phone works on one.

## Consumes

- 04/01, 04/02: `remove_in_zone`, `rename_in_zone`, `PhoneFiles::{remove, rename}` with their checks; 04/04:
  `ZoneExecutor`, `ZoneRun`, `ItemEnd`, the walk of `zones/plan.rs`, `zones/conflict.rs`; 04/05 to 04/07: `write_new`,
  `make_folder`, one file placed and its Replace (`zones/{place,replace,leftover}.rs`), `conflict_without`,
  `REPORT_UNKNOWN`, `OPERATION_REFUSED_READ_ONLY_ZONE`.
- As built: `delete_question`, `name_question`, `name_field`, `NamePurpose`, `NameProblem`, `NameSet`, `free_name`,
  `OPERATION_REFUSED_NOT_A_FILE`, `REPORT_KEPT_NEW_ITEMS`, `REPORT_SKIPPED_CHANGED`, `ErrorDecision`.

## Files

- `crates/operations/src/zones/delete.rs`, `zones/make.rs`, `zones/rename.rs`, `zones/write.rs` (new); `zones.rs` —
  their arms.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — four keys; `crates/core/src/question.rs` — the note of
  the delete's question.
- `crates/operations/tests/it/zones/{delete,make,rename,write_text}.rs` (new), `zones/parity.rs` — its rows.
- `crates/e2e/tests/it/phones/in_place.rs` (new); `phones/browsing.rs` — its operations leave the list of the refused.

## Produces

| Constant                       | Key                                | English                                                                          |
| ------------------------------ | ---------------------------------- | -------------------------------------------------------------------------------- |
| `OPERATION_REFUSED_NO_TRASH`   | `core.operation.refused.no-trash`  | {zone} has no Trash; nothing was done. Delete permanently is a separate command. |
| `OPERATION_REFUSED_NO_RENAME`  | `core.operation.refused.no-rename` | {zone} cannot rename; nothing was done.                                          |
| `QUESTION_ONE_FILE`            | `core.question.one-file`           | “{name}” and “{other}” may be one file on {zone}: deleting or moving one may take both. |
| `REPORT_ONE_FILE_TAKEN`        | `core.report.one-file-taken`       | “{name}” may have been one file with “{other}” on {zone}: look at “{other}” there. |

```rust
// crates/operations/src/zones/{delete,make,rename,write}.rs
pub(crate) fn delete::run(run: &mut ZoneRun<'_>, side: &Side, items: &[Location], mode: DeleteMode)
    -> Result<OperationReport, OperationError>;
pub(crate) fn make::run(run: &mut ZoneRun<'_>, side: &Side, purpose: NamePurpose, parent: &Location, name: &str)
    -> Result<OperationReport, OperationError>;
/// `Move` with `Destination::As` in the item's own folder.
pub(crate) fn rename::run(run: &mut ZoneRun<'_>, side: &Side, item: &Location, name: &OsStr)
    -> Result<OperationReport, OperationError>;
pub(crate) fn write::run(run: &mut ZoneRun<'_>, side: &Side, parent: &Location, name: &str, lines: &[String])
    -> Result<OperationReport, OperationError>;
```

Each begins with `may_change`, then `facts`: read only → `OPERATION_REFUSED_READ_ONLY_ZONE` (the disk: its own). An
act's answer that is `Unconfirmed`, `Silent` (its check got no answer) or `Gone` is the line `core.report.unknown`, and
the run ends `Failed` as 04/04 says;
nothing after it is tried.

### Delete

- **To the Trash**: `Refused` `OPERATION_REFUSED_NO_TRASH` before anything is asked of the zone or of the user. Nothing
  turns it into a permanent delete: no question offers one, no setting makes one.
- **Permanent**: plan, question, acts.
  1. Each item `look`ed at and walked through `children` (04/04's walk: a folder before its content, a folder that holds
     itself refused). Nothing is listed again later: what the walk named is all that may go.
  2. `delete_question(Permanent, …)`, always asked, Cancel by default. **Two entries of one file** (seen on the first
     phone, 01/03): for each item the plan keeps with a name in `one_file_with` **or in `twins`** (04/02) that is not
     one the plan keeps too, the question has the note `core.question.one-file` with both names, one note a pair. Twins
     are in it because a phone whose storage is a true file system can hold two entries of exactly one name in a folder
     only as one file; where they are two files the note is one too many. An item that was selected but refused or left
     out by the plan is not among them. `one_file_notes(kept)` in `zones/plan/confirm.rs` makes them, for a move's
     question too (04/09).
  3. Item by item; its entries in the walk's order **reversed**, so children first. For each entry: stop if cancelled;
     an entry whose content was kept is kept, with no line of its own; a token of its own; **`remove_in_zone`**.

`remove_in_zone` is the act and its check in one turn (04/02): still the same handle, name, folder, kind, size and date;
a folder's children asked, and **anything found keeps it**, since `DeleteObject` would take it too. An object is deleted
without being listed only when the walk and the phone's answer right before both say that it is a file (04/02); a list
that is refused or broken keeps the folder. The other entry of a file that went answers `NotFound`, is refused, or is
"done" and listed on: its line is the table's, and a folder that still lists it stays.

| The zone's answer          | The entry                                     | Line                                            | Then                                       |
| -------------------------- | --------------------------------------------- | ----------------------------------------------- | ------------------------------------------ |
| done                       | removed                                       |                                                 | the next                                   |
| done, listed on at the end | unknown, not counted                          | `core.report.unknown`                           | the run ends as it would                   |
| `Changed`, `NotFound`      | kept (or gone already)                        | `core.report.skipped.changed`                   | its folders kept, the next                 |
| `NotEmpty`                 | kept with what was added                      | `core.report.kept.new-items`                    | its folders kept, the next                 |
| `PermissionDenied`         | kept                                          | the error question: Retry (from the check again), Skip | the next                            |
| another refusal            | kept                                          | the error's words                               | its folders kept, the next                 |
| `Unconfirmed`, `Silent`, `Gone` | unknown                                       | `core.report.unknown`                           | the run `Failed`; the rest as it was       |
| a cancel between two       | kept                                          |                                                 | `Cancelled`; what is gone is counted only when a whole item went |

`items_done` and `done` name the items whose root went.

### A new folder, a new file

1. The names of `parent` by `children`, read from the phone in this run (04/02); the name question with them, the start
   name proposed.
2. The answer: `check_name` of the zone's limits, else asked again under the field. Stop if cancelled.
3. **`make_folder`**, or **`write_new`** of no bytes and no date, under the answer: an empty file is no half file, so it
   gets its real name at once. The zone looks at the name right before, by its own rule: `Exists` → the names read
   again, asked again under the field, nothing written.
4. Lands on the name. A failure: `Failed` with its words. No answer: `core.report.unknown`, `Failed`.

A write that stopped, also one whose announcement alone came, leaves its leftover to step L of 04/06: an empty file
under its own name is removed only when it is surely ours.

### Rename

1. `placing == Direct` → `Refused` `OPERATION_REFUSED_NO_RENAME`, before the question. A rename is never made of a copy
   and a delete in silence.
2. `look(item)`; the names of its folder but its own; the name question. The same name does nothing.
3. `check_name`; stop if cancelled.
4. **`rename_proved`** (04/06). In the same turn the zone finds no other item of that name by its own rule, so another
   case or another form of an accent is `Exists` → asked again under the field; a change of case of the item itself
   passes.
5. `Changed`, `NotFound` → `skipped.changed`, nothing done. **An item that cannot be read under its new name is not
   renamed**: the phone may have changed its list alone, its old name would look free, and the next file of that name
   would replace it in silence. It is given its name back once; the line is `failed.changed`, and it names where the
   item is listed when that failed too. `Done` lands on the new name. An item with `one_file_with` or `twins` gets the
   line `REPORT_ONE_FILE_TAKEN` for each of them: its file has the new name now, and the other entry perhaps none.
   `one_file_lines(item, kept)` beside `one_file_notes` makes it, for a move too (04/09).

### `WriteText`

As the disk's: `parent` a folder; `check_name`; `look(target)`: a folder or a link there → `Refused`
`OPERATION_REFUSED_NOT_A_FILE`; a file → the conflict question, its incoming side the text's length, no date, no "for
all", no Resume. Then one file of 04/06 and 04/07 whose source is the text: no `look(S)`, no verify.

- R: under a hidden name, read back, then its name; a Replace by r1–r6, the old list kept until the new one is whole and
  was opened under its name (the proof is the text's own, taken as it is written).
- An item that does not stand alone is never replaced by a list either (`stands_alone`, 04/06).
- **D: a list never replaces.** The text exists only in memory, so there would be no copy left while it is written: the
  question comes from `conflict_without([Replace, ReplaceIfOlder, ReplaceIfSizeDiffers, RenameExisting])`, Keep both and
  Skip stay. A free name is written directly.

## Tests

`crates/operations/tests/it/zones/`, on `MemoryZoneFiles`; every refusal and Cancel asserts `acts()` empty and the files
as before.

- `delete.rs`, negative: `a_delete_to_the_trash_is_refused_before_any_question` (`calls()` empty too),
  `the_permanent_delete_defaults_to_cancel`, `cancel_on_the_question_changes_nothing`,
  `a_folder_that_gained_an_item_after_the_question_stays` (its other children go, a file an app added stays),
  `a_folder_that_gained_an_item_right_before_its_own_delete_stays` (`adding_before(Remove, n)`),
  `an_item_replaced_after_the_question_is_skipped`, `an_item_gone_is_skipped`,
  `an_item_of_an_earlier_connection_is_skipped`, `a_lost_answer_is_unknown_and_nothing_more_is_tried`,
  `an_unplug_between_two_entries_keeps_the_rest`, `a_cancel_between_two_entries_keeps_the_rest`,
  `a_kept_child_keeps_its_folders_and_goes_on_with_the_next_item`, `a_retry_checks_the_item_again`,
  `a_folder_that_holds_itself_is_refused`, `an_item_that_shares_its_file_is_said_in_the_question` (the other not among
  the items; both among them: no note; one of the two refused by the
  plan: the note; three entries, two of them chosen: a note for each with the third; one of two twins: the note),
  `a_read_only_zone_is_refused`, `a_zone_the_rule_does_not_name_is_refused`; positive: `removes_a_tree_children_first`
  (`acts()` exactly: each child before its folder, one `Remove` an entry, never one for a whole folder),
  `names_each_item_removed_whole`, `the_question_names_the_items_and_their_size`.
- `make.rs`, negative: `a_taken_name_in_another_case_is_asked_again_and_nothing_is_written`,
  `a_name_taken_after_the_question_is_asked_again`, `a_name_the_phone_refuses_is_asked_again`, `cancel_makes_nothing`,
  `a_lost_answer_is_unknown`; positive: `makes_a_folder_and_lands_on_it`, `makes_an_empty_file_and_lands_on_it`.
- `rename.rs`, negative: `a_zone_that_cannot_rename_is_refused_before_the_question`,
  `another_case_of_another_item_is_asked_again_and_that_item_keeps_its_bytes`,
  `an_item_changed_in_the_question_is_skipped`, `a_rename_in_the_list_alone_is_said_and_its_name_given_back`
  (`changing_the_list_alone(Rename, 1)`, a file and a folder with a file, each `LeftoverActs`; no Retry asked, no
  success said), `a_lost_answer_is_unknown`, `its_own_name_does_nothing`; positive:
  `a_rename_of_one_of_two_entries_of_one_file_is_said` (and of one of two twins),
  `a_change_of_case_renames_the_item_itself`, `a_folder_is_renamed_with_its_content`, `lands_on_the_new_name`.
- `write_text.rs`, negative: `cancel_on_the_conflict_changes_nothing`, `a_folder_at_the_name_refuses_the_run`,
  `a_list_never_replaces_on_a_phone_that_cannot_rename` (the answers offered; `acts()` without a `Remove`),
  `an_unplug_while_writing_keeps_the_old_list`, `a_new_list_that_cannot_be_read_keeps_the_old_one`,
  `a_list_never_replaces_what_does_not_stand_alone`; positive: `writes_a_new_list_under_a_hidden_name_first`,
  `replace_keeps_the_old_list_until_the_new_one_is_checked`.
- `parity.rs`, new rows: a tree deleted; a folder that gained an item; an item replaced since; a cancel between two
  items; a folder, a file and a name taken; a rename, a change of case, a name taken; a list new, replaced, kept both.

`crates/e2e/tests/it/phones/in_place.rs`, on `FakePhone`, the recorded order, negative:

- `a_delete_never_sends_a_folder_that_holds_something`: for a tree of two folders and three files, each `DeleteObject`
  of a folder is right after a `GetObjectHandles` of that folder that answered none; each of a file right after its
  `GetObjectInfo`; as many `DeleteObject`s as entries; no handle `0` or `0xFFFF_FFFF`
- `what_is_called_a_file_by_now_is_never_deleted_with_what_it_holds` (`mistake_kind` on a full folder, after the walk),
  `a_broken_list_keeps_its_folder` (`TrailingBytes`)
- `one_of_two_handles_of_one_file_is_deleted_once_and_its_folder_stays` (`like_the_first`, each `Leftover`)
- `a_folder_is_never_made_where_the_phone_puts_it_elsewhere` (`PutsElsewhere`: said, nothing deleted)
- `the_trash_sends_nothing` (no request at all from the command on)
- `an_unplug_after_the_first_delete_leaves_the_rest`, `a_replug_in_the_question_deletes_nothing` (every handle means
  another file)
- `one_of_two_equal_names_is_deleted_by_its_own_handle`
- `a_rename_onto_another_case_never_reaches_the_phone`,
  `a_name_renamed_on_the_phone_after_the_panel_listed_it_is_asked_again` (a rename, a new folder, a new file; the event
  held, and never sent)

positive: `a_new_folder_a_new_file_and_a_rename_show_in_the_panel` (the engine over the phone: listed again, the cursor
on the new name), `a_list_saved_on_the_phone_loads_again`.

## Checks

- `cargo nextest run -p commander-core -p commander-operations`
- `npm run test:e2e:core` (every golden unchanged)
- `npm run lint:rust`, `npm run check:crate-deps`; 04/03's `git diff` check, empty

## Docs

- `docs/restrictions/deletion-safety.md`: "Trash first" — a zone without a Trash refuses the delete, no question turns
  it into a permanent one; "Only on an explicit action" — the zones' delete, its walk and its check; "On a phone" —
  children first, a folder found empty in the same turn, an answer that did not come; "No half file" — a saved list on a
  phone.
- `docs/architecture/README.md`, "Modules and operations": the five operations on a zone.

## Commit

`feat(operations): delete, make and rename on a phone`

## Pre-flight

Checked against the other steps, the design and the code; each ruling binds this step.

- **The hold** (04/02): a delete holds the session from the walk before its question to its last entry, so that the ids
  the question was about are still those of the acts; a new folder, a new file, a rename and a saved list from the first
  look to the last check. A cancel lets go of it after the entry under way; a `Stuck` or a pulled cable ends the run at
  once, what was not reached stays.
- The recorded order is read through `file_calls` (04/07): the storages are asked again after each delete.
- The order 05/01 relies on: the Trash and a rename without the ability end `Refused` before any question (n4, n17); the
  permanent delete always asks (n5, n15).
- No refusal here falls back to another act: no Trash turned into a delete, no rename made of a copy and a delete.

## Notes from the implementation

The step is built in three parts, one commit each:

| Part | What                                                                                                                |
| ---- | ------------------------------------------------------------------------------------------------------------------- |
| A    | the Trash refused, the permanent delete, a new folder, a new file, their tests and their rows of the parity table   |
| B    | the rename, `one_file_lines`, their tests and their rows of the parity table                                        |
| C    | the saved list (`WriteText`) and what is left of the tests                                                          |

Part A, where the code differs from the text, or the text left it open.

- **The note is a line of the question of its own.** `QuestionBody::Delete` has `notes`, as a transfer's has: its
  `danger` and its message were taken. So the bindings and both kits draw it (the app was not in the list of modules).
  `delete_question` keeps its arguments; `Question::with_delete_notes` adds them.
- **`may_change` comes before the Trash's refusal**; neither asks the zone anything.
- **What is called deleted is looked at once more** (ruled after the review): one listing of the chosen items' folder,
  after the last entry, for all of them that were answered as done; never one for each item. The first phone calls the
  delete of a second entry done and lists it on. Told by the id, not by `same_place`, which finds the other entry there.
  `OnlySaid` does not end a run: such an item is said as unknown and not counted, and the run ends as it would. A cancel
  leaves the look out. A zone lost in it ends the run, what was answered as done stays counted; any other failure has
  the line `core.report.not-looked-again` (new: “{name}” on {zone} could not be listed again after the delete. Look
  whether the items are gone.). An entry inside a folder is not looked for, as it keeps its folder.
- **`core.report.kept.new-items` says that the folder is not empty**, and that something may have been added: an entry
  without its file keeps it too.
- **Of more than ten notes the first ten are shown**, and "and N more". The dialog is described by them too
  (`aria-describedby`), in both kits, a transfer's as well.
- **`PUT_ELSEWHERE` and `NOT_AS_SENT` are the core's constants**: the zone says them and `make.rs` reads them.
- **`Busy` and `Locked` after an act are unknown too**, by `acted` (04/06), and end the run.
- **A refusal that says nothing was done stays possible after a name was taken**: the zone then sent nothing, so the run
  counts as not begun until another answer comes.
- **A new item whose folder went away in the question** fails in the words of the folder, not of the new name.
- **`make_folder` hands nothing back**: after `put-elsewhere` and `not-as-sent` the report names where a folder may be.
  A file that stopped without an answer has that line and the one that says that its end is unknown.
- **The zone's own words for a read-only destination** are used for every plan of `plan.rs`, a copy's too.
- The delete tells its progress entry by entry. This and three more differences from the disk are rows of `parity.rs`.
- `strasse` beside `straße` stands in for the forms of an accent on the fake phone: the end-to-end tests compose no
  accents.

Part B, where the code differs from the text, or the text left it open.

- **What nobody vouches for is not `failed.changed`**, whose words are those of a copy ("changed while it was copied").
  An act without an answer, one that could not be taken back and an item that is not at its new name any more have
  `core.report.one-of-two`, which names both places (since the fix round of 04/06). One that was read at its old name
  again (`Renamed::GivenBack`) has `core.report.unknown` with that name alone.
- **An item is read before its rename**: one that cannot be read is not renamed, and the run fails in the zone's words.
  One that changed right before the act, which sent nothing, is `skipped.changed`.
- **The item is the one the question was about by its id too**, not by `same_place`: after a replug it is skipped.
- **An act without an answer and an item that was not proved both end the run `Failed`**, with their lines; the second
  with the reason `core.operation.rename-not-sure`. Ended as done it was headed "Renamed.". One that is listed under the
  new name still has the cursor there.
- **A rename that ended as done and renamed nothing** (its own name, an item that changed) has a summary of its own,
  `core.outcome.rename.done-nothing`, the disk's too.
- **An item found under another path than the one the panel shows is `skipped.changed`**, and nothing is asked: the zone
  finds a name in any case, so it may be another item.
- **The line of another entry that may have lost its file is a note** (`LineKind::Note`): the rename did not fail.
- **A folder's date is not compared** (`same_facts`): it changes with its content, so one that gained a photo while its
  name was asked is renamed all the same, as on the disk.
- **After a name was taken the run has not begun**: the zone said so before it sent anything, as with a new folder.
- **`Direct` is refused after the folder was looked at**, before the item and the question.
- `one_file_lines` takes what the plan keeps, as `one_file_notes` does; both ask `others_left`.

Part C, the saved list, where the code differs from the text, or the text left it open.

- **`zones/write.rs` is one file of 04/06 and 04/07 whose source is a text.** It shares the write under a hidden name,
  the naming and the clean-up (`name_or_clean`), and on a phone that cannot rename the send (`write_directly`); what it
  has of its own is the question, the reading back and the words.
- **What was written is read back whole** before it takes its name, not its first bytes alone: there is no other copy of
  the text. Under the name its first bytes are read again, as of every file.
- **No question whether to try again**, as the disk's has none: a refusal ends the run with the zone's words.
- **"Changed while it was copied" is not said of a list**: each such line and end is `core.report.failed.list-not-sure`.
- **A name taken between the question and the write is asked about**, where the disk's fails the run.
- **A list tells its bytes as they go** (a row of `parity.rs`).
- From the reviews of 04/07 and of part A: a removal that is only said names the hidden file alone; a phone lost after
  a whole send leaves it unknown whether the new file was written; an item made anew under the name of a deleted one is
  not taken for it.
