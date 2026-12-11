# 009/04/03 — The operation `MoveToNewFolder`

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-11 · **Modules:** core, operations, engine, app, ui,
docs

Move to a new folder as one operation: `Operation::MoveToNewFolder { items, parent, name }` and its kind; the name
question of a move into a new folder, which names the items and is the confirmation (no transfer question); the
executor asks it as a new folder's name is asked, makes the folder exclusively, plans the items into it and moves them;
the dry run and the guard know the kind; the engine lists `parent` again and lands on the new folder. Nothing requests
it yet: 04/04's action does. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The core":
`operation.rs`, `listed.rs`, `report.rs`, `name_question.rs`; "The engine": Move to a new folder; "The operations":
`MoveToNewFolder`, `done`, Dry run; "Dictionary keys"); decisions 10 and 16; agent's call 17.

## Consumes

- 01/03: `OperationReport.done`, set by `move_within` (and `copy::act`) for each top item moved whole.
- 03/04: `Operation::WriteText`, `OperationKind::WriteText` (`report.rs`'s `KINDS` at 9), the dry run's and the
  guard's arms for it, `touched_folders`/`landing_folder`'s arms for it.
- The executor as built: `make::{run, create, a_folder_not_a_link, taken_names, unreadable}`, `Run::{admit, ask, tell,
  stop_if_cancelled, line}`, `plan::plan(run, items, destination, Transfer::Move, None) -> Result<TransferPlan,
  PlanRefusal>`, `PlanRefusal::into_error`, `transfer::{run_move, move_within}`, `copy::{act, Acts::Move}`,
  `name_of`; core `name_question`, `NamePurpose`, `Selection::All`, `check_listed`, `report::{KINDS, segment,
  operation_title}`; engine `operations::{touched_folders, landing_folder}`.

## Files

- `crates/core/src/operation.rs` — `Operation::MoveToNewFolder`, `locations()` (the items, then `parent`), `kind()`;
  `OperationKind::MoveToNewFolder` (last); tests.
- `crates/core/src/report.rs` — `KINDS: [OperationKind; 10]` (`MoveToNewFolder` last), `segment` →
  `"move-to-new-folder"`, `operation_title` counts the items; tests.
- `crates/core/src/listed.rs` — the rule below; tests.
- `crates/core/src/name_question.rs` — `NamePurpose::MoveToNewFolder`, its wording, `into_new_folder_question`; the
  shared body of both questions moved into a private `name_parts`; tests.
- `crates/core/src/lib.rs` — `into_new_folder_question` exported.
- `crates/core/src/texts.rs` — catalog `QUESTION_NAME_MOVE_TO_NEW_FOLDER_TITLE`,
  `QUESTION_NAME_MOVE_TO_NEW_FOLDER_MESSAGE`.
- `crates/core/locales/en.json` — the keys below.
- `crates/operations/src/executor.rs` — the arm `Operation::MoveToNewFolder { items, parent, name } =>
  make::run_into_new_folder(&mut run, items, parent, name)`.
- `crates/operations/src/executor/make.rs` — `run_into_new_folder`.
- `crates/operations/src/executor/transfer.rs` — `move_planned`; `run_move` ends with it.
- `crates/operations/src/dry_run.rs` — `would_be_acts`'s arm; `crates/operations/src/dry_run/tests.rs` — tests.
- `crates/operations/src/guarded.rs` — `each_path` treats `MoveToNewFolder` as a move; `crates/operations/src/guarded/
  tests.rs` — a test.
- `crates/operations/tests/move_to_new_folder.rs` (new) — the executor's tests below.
- `crates/engine/src/operations.rs` — `touched_folders` and `landing_folder`: `parent` for `MoveToNewFolder`; a test.
- `crates/engine/src/selection.rs` — `KEEPING` gains `OperationKind::MoveToNewFolder` (it acts on the selected items:
  Restore brings them back, ruling C5); a test.
- `app/ui/src/ipc/bindings.generated.ts` — regenerated (`OperationKind` gains `"move-to-new-folder"`).

## Produces

```rust
// crates/core/src/operation.rs
pub enum Operation { /* … WriteText (03/04), then: */
    /// Ask the folder's name (`name` proposed), make it in `parent` and move `items` (all in `parent`) into it.
    MoveToNewFolder { items: Vec<Location>, parent: Location, name: String },
}
pub enum OperationKind { /* … WriteText, then: */
    /// Move the items into a new folder.
    MoveToNewFolder,   // "move-to-new-folder"
}

// crates/core/src/listed.rs, check_listed's match
Operation::MoveToNewFolder { items, parent, name } => {
    !items.is_empty()
        && items.iter().all(listed)
        && items.iter().all(|item| item.zone == parent.zone && item.path.parent() == Some(parent.path.as_path()))
        && shown(parent)
        && is_plain_name(OsStr::new(name))
}

// crates/core/src/report.rs
// operation_title: Operation::MoveToNewFolder { items, .. } => items.len()

// crates/core/src/name_question.rs
pub enum NamePurpose { /* … */
    /// The new folder a move puts its items into.
    MoveToNewFolder,
}
// wording: (QUESTION_NAME_MOVE_TO_NEW_FOLDER_TITLE, ANSWER_MOVE_LABEL, ANSWER_MOVE_KEY, Selection::All)

/// The name question of a move into a new folder: `name_question(MoveToNewFolder, value, Folder, taken)` with a
/// message naming the items: `core.question.name.move-to-new-folder.message` with `count` (plural) and `name`, the
/// first item's; no message for no item.
pub fn into_new_folder_question(value: &str, taken: NameSet, items: &[String]) -> Question;

// crates/core/src/texts.rs (catalog)
/// The title of the name question of a move into a new folder.
QUESTION_NAME_MOVE_TO_NEW_FOLDER_TITLE = "core.question.name.move-to-new-folder.title";
/// Its message: the items moved; `count` (plural) and `name`, the first one.
QUESTION_NAME_MOVE_TO_NEW_FOLDER_MESSAGE = "core.question.name.move-to-new-folder.message";
```

`crates/core/locales/en.json`:

| Key                                                         | English                                              |
| ----------------------------------------------------------- | ---------------------------------------------------- |
| `core.question.name.move-to-new-folder.title`               | Move to a new folder                                 |
| `core.question.name.move-to-new-folder.message.one`         | “{name}” moves into it.                              |
| `core.question.name.move-to-new-folder.message.other`       | {count} items move into it, “{name}” first.          |
| `core.operation.title.move-to-new-folder.one` / `.other`    | Moving {count} item into a new folder / Moving {count} items into a new folder |
| `core.outcome.move-to-new-folder.done.one` / `.other`       | Moved {count} item into the new folder. / Moved {count} items into the new folder. |
| `core.outcome.move-to-new-folder.cancelled.one` / `.other`  | Cancelled after {count} item. / Cancelled after {count} items. |
| `core.outcome.move-to-new-folder.failed.one` / `.other`     | Stopped after {count} item; {failed} failed. / Stopped after {count} items; {failed} failed. |
| `core.outcome.move-to-new-folder.refused`                   | Nothing was moved.                                   |

```rust
// crates/operations/src/executor/make.rs
/// Asks the new folder's name with the items named (`into_new_folder_question`), makes the folder in `parent`
/// exclusively, then plans `items` into it and moves them, with no transfer question; lands on the folder. A failure
/// after the folder was made leaves it, with what was moved.
pub(crate) fn run_into_new_folder(
    run: &mut Run<'_>,
    items: &[Location],
    parent: &Location,
    name: &str,
) -> Result<OperationReport, OperationError>;

// crates/operations/src/executor/transfer.rs
/// The confirmed plan acted as a move: renames within one volume (`move_within`), else the copy's acts with
/// `Acts::Move`.
pub(super) fn move_planned(run: &mut Run<'_>, plan: &TransferPlan, options: &CopyOptions) -> Result<(), OperationError>;
```

`run_into_new_folder`, in order:

1. No item → `Ok(report)` (nothing asked, nothing made).
2. `tell(Planning)`; `admit(parent.join(name), Role::New)`; `a_folder_not_a_link(parent)`; the volume's facts (a
   read-only volume refuses with `OPERATION_REFUSED_READ_ONLY`); `taken_names(parent)`.
3. The question `into_new_folder_question(name, taken, &items' name_of)`; the loop of `make::run`: `tell(Confirming)`,
   ask (Cancel ends cancelled, nothing made); a name the volume's limits refuse, or `EXIST` at the act, is asked again
   with the problem under the field (`into_new_folder_question(answer, taken, names).with_problems(..)`, `taken`
   read again on `EXIST`); `stop_if_cancelled`; `tell(Acting, answer)`; admit; `create(&target, &answer,
   NamePurpose::MoveToNewFolder)` (a folder: `mkdirat`); another errno → `Failed` with the report so far.
4. Made: `land_on = Some(answer)`; `plan::plan(run, items, &parent.join(&answer), Transfer::Move, None)` (a refusal →
   `into_error`, the folder left); each refused item a `Refused` line; `items_total`, `bytes_total` from the plan;
   `move_planned(run, &plan, &CopyOptions::default())`; `Ok(report)` (`items_done` the items moved whole, `done` their
   paths, through 01/03).

`dry_run.rs`, `would_be_acts`: `MoveToNewFolder { items, parent, name }` → first `WouldBe { act, from: None, to:
Some(parent.path.join(name)) }`, then per item `WouldBe { act, from: Some(item.path), to: item.path.file_name().map(
|own| parent.path.join(name).join(own)) }`. `guarded.rs`, `each_path`: `OperationKind::MoveToNewFolder` joins the kinds
for which a `from` with no `to` is not plain.

`crates/engine/src/operations.rs`: `touched_folders` → `vec![parent.clone()]`; `landing_folder` → `Some(parent)`.

## Tests

- `crates/core/src/operation.rs`, positive `a_move_to_a_new_folder_is_its_own_kind_and_names_its_locations`.
- `crates/core/src/report.rs`: `each_kind_has_its_done_summary` and `every_summary_key_is_in_english` over the ten
  kinds; positive `the_title_counts_the_items` gains `MoveToNewFolder` of two items → count 2.
- `crates/core/src/listed.rs`, negative `a_move_to_a_new_folder_without_items_is_refused`,
  `a_move_to_a_new_folder_of_an_item_outside_its_parent_is_refused`,
  `a_move_to_a_new_folder_of_an_unlisted_item_is_refused`, `a_move_to_a_new_folder_named_with_a_separator_is_refused`;
  positive `a_move_to_a_new_folder_of_the_selection_in_the_shown_folder_is_accepted`.
- `crates/core/src/name_question.rs`, negative `a_move_into_a_new_folder_of_no_item_has_no_message`; positive
  `the_move_into_a_new_folder_question_names_its_one_item` (message `….message` with `count` 1, `name` `a.txt`; title
  `….move-to-new-folder.title`; Confirm `core.answer.move.label` with the letter; the value selected whole),
  `the_move_into_a_new_folder_question_names_the_count_and_the_first`.
- `crates/operations/tests/move_to_new_folder.rs` (fixture sandbox: `home/a.txt` "a", `home/b.txt` "b", `home/c.txt`
  "c", `home/photos/p.jpg` "p", the link `home/to-c` → `c.txt`; `name(value)` replies), negative:
  `cancel_on_the_name_question_makes_nothing_and_moves_nothing` (the tree unchanged, `TreeSnapshot` equal),
  `a_taken_name_is_asked_again_with_the_items_named` (answer `photos` → the second question is
  `into_new_folder_question("photos", taken, ["a.txt"])` with `NameProblem::Taken` under `name`, then `batch` → made),
  `a_name_the_volume_refuses_is_asked_again`, `a_read_only_volume_is_refused_before_the_question` (no question asked,
  nothing made), `a_parent_through_a_link_is_refused`,
  `an_item_gone_once_the_folder_is_made_refuses_the_move_and_leaves_the_folder` (`Meanwhile` removes `b.txt` when the
  name is answered → `Refused`, `home/batch` an empty folder, `a.txt` in place). Positive:
  `moves_the_items_into_the_new_folder_and_lands_on_it` (`a.txt` and `photos` into `batch` → `batch/a.txt`,
  `batch/photos/p.jpg`, `b.txt` and `c.txt` where they were; `items_done` 2, `land_on` `batch`, `done` the two
  paths), `only_the_name_question_is_asked` (one question, its body `Form`, no `Move` confirmation),
  `a_link_moves_as_the_link` (`to-c` into `batch` → `batch/to-c` a link to `c.txt`, `c.txt` untouched).
- `crates/operations/src/dry_run/tests.rs`, positive `the_record_names_each_operations_kind` gains it;
  `a_move_to_a_new_folder_would_make_the_folder_then_move_each_item`.
- `crates/operations/src/guarded/tests.rs`, negative `a_move_to_a_new_folder_of_an_item_with_no_name_is_not_plain`.
- `crates/engine/src/selection.rs`, positive `a_move_to_a_new_folder_keeps_the_names_for_restore`.
- `crates/engine/src/operations.rs`, positive `the_panel_lands_on_the_folder_a_move_to_a_new_folder_made` (as
  `the_panel_lands_on_the_new_folder`, the module requesting `MoveToNewFolder { items: [cursor], parent, name:
  "New folder" }`, the report `land_on` `new`).

## Checks

- `cargo nextest run -p commander-core -p commander-operations -p commander-engine`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, the diff read (`OperationKind` only), then
  `cargo nextest run -p commander-app`
- `npm run test:e2e:core` (no golden changes)
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npm run lint:ts`

## Docs

`docs/architecture/README.md`, "Modules and operations": the kind `MoveToNewFolder` (the name question names the items
and is its confirmation; the folder made exclusively, then the items planned and moved as a move; a failure after the
folder was made leaves it with what was moved); `docs/restrictions/deletion-safety.md`, "Overwrite is asked, never
assumed": the new folder is made exclusively, so nothing is moved onto an existing item.

## Commit

`feat(operations): move the items into a new folder as one operation`

## Pre-flight

Cross-check of 2026-12-11 (`NO_COMMIT/009-plan-notes/preflight.md`):

- `KEEPING` (01/02) gains `MoveToNewFolder` here (ruling C5), so Restore brings back what a move into a new folder
  took.
- Safety: the folder is made exclusively (`mkdirat`, `EXIST` asked again), so nothing is moved onto an existing item;
  the name question names the items and is the confirmation (no destructive act before it is answered); a move
  deletes nothing (`move_within` renames; a cross-volume move goes through `copy::act` with `Acts::Move` and its
  existing single deletion point); a plan refused after the folder was made leaves the empty folder the user named
  and moves nothing.
- `OperationKind` gains a member: the bindings in this commit; the UI type-checks (`npm run lint:ts`).

## Notes from the implementation

- Fix round 1 (review of 35a80e8): the guard admitted each item act's `to` (`<parent>/<name>/<own>`) as `New`, and
  the reach's link walk refused it as missing, the new folder not being there before the run: every real run was
  refused. `each_path` now admits the new folder (`to`'s parent) as `New` for a `MoveToNewFolder` item act, and `to`
  itself only once something is at the folder's name (a link there is refused); `would_be_acts` is unchanged. Tests:
  a guarded run in a sandbox reaches the executor, a dry run checks every act `ok`, a link at the name is refused.
- A plan refused after the folder was made ends `Failed { reason, report }` (report with `land_on`) instead of
  `Refused`, so the engine lists the parent again and lands on the folder; a plan with no act left ends there.
