# 009/03/04 — `WriteText`

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-11 · **Modules:** core, engine, operations, app,
ui, docs

A new operation, `Operation::WriteText { parent, name, lines }`: the core's kind, check, title and summaries;
`commander-operations` writes it like every write — admitted by the reach, the parent read as itself, a read-only
volume and a name the volume refuses refused, the text written under a temporary name and renamed into place, an
existing file asked about by plan 006's conflict question (the protected question first), a Replace swapping the new
file in and putting the old one away through the single deletion point; the dry run logs it and the guard admits it.
The engine lists the folder again with the cursor on the written file and keeps the selection. Nothing requests the
operation yet: 03/05 does. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The core":
`operation.rs`, `listed.rs`, `report.rs`; "The operations": "`WriteText`", "Dry run"; "The engine": "Move to a new
folder" for `touched_folders` and `landing_folder`); decision 6; agent's call 11.

## Consumes

01/02: `operations::request(state, action, panel, operation)` (the engine's unit tests request through their test
action, as the operations tests do; `Requester` comes with 03/05) and `selection::keep`, whose `KEEPING` kinds do not
hold `WriteText`. 01/03: `OperationReport.done`, `Keep::{None, AllBut}` and `Arrival::Refreshed { keep: Keep }` in
`end`. The core as built: `Operation`, `OperationKind`, `Operation::{locations, kind}`
(`crates/core/src/operation.rs`), `check_listed` and `is_plain_name` (`listed.rs`), `KINDS`, `segment`,
`operation_title`, `summary` (`report.rs`), `ConflictPair`, `ItemFacts`, `Prefix::NotChecked` (`conflict.rs`). The
executor as built: `Run` (`admit`, `tell`, `ask`, `line`, `stop_if_cancelled`, `report`, `number`, `policies`,
`ports.volumes`), `make::{a_folder_not_a_link, unreadable}`, `temp_name`, `walk::look` and `Found::identity`,
`conflict::{protection_of, facts, free, renaming, clear_lock, restore_flags}`, `copy::rename_existing`,
`copy::file::put_away_old`, `deletion::{rename_new, swap, remove, Removal}`, `said`; `dry_run::would_be_acts`,
`guarded::each_path`; `crates/operations/tests/support` (`sandbox`, `fakes`, `run`, `confirm`).

## Files

- `crates/core/src/operation.rs` — `Operation::WriteText`, `OperationKind::WriteText` (after `DeletePermanently`),
  their arms in `locations` and `kind`; tests.
- `crates/core/src/report.rs` — `KINDS: [OperationKind; 9]`, `segment` `"write-text"`, `operation_title`'s count 1;
  tests.
- `crates/core/src/listed.rs` — `check_listed`'s arm; tests.
- `crates/core/src/texts.rs` — `OPERATION_REFUSED_NOT_A_FILE`.
- `crates/core/locales/en.json` — the title, the summaries and the refusal below.
- `crates/operations/src/executor/write.rs` (new) — `run`; unit tests of the temporary file.
- `crates/operations/src/executor.rs` — `mod write;`, the dispatch arm.
- `crates/operations/src/executor/conflict.rs` — `decide_written`.
- `crates/operations/src/executor/make.rs` — `a_folder_not_a_link` becomes `pub(super)`.
- `crates/operations/src/executor/copy/file.rs` — `put_away_old` becomes `pub(in crate::executor)`.
- `crates/operations/src/dry_run.rs` — `would_be_acts`' arm; `crates/operations/src/dry_run/tests.rs` — a test.
- `crates/operations/src/guarded/tests.rs` — a test (`each_path` needs no change: `to` is admitted as new).
- `crates/operations/tests/write_text.rs` (new) — the executor's tests on fixture sandboxes.
- `crates/engine/src/operations.rs` — `touched_folders`, `landing_folder`, `end`'s `Keep` for `WriteText`; tests.
- `app/ui/src/ipc/bindings.generated.ts` — regenerated (`OperationKind` gains `"write-text"`), never edited.

## Produces

```rust
// crates/core/src/operation.rs
pub enum Operation { /* … as today, then: */
    /// Write `lines` (each followed by `\n`) as the file `name` in `parent`; an existing file is asked about.
    WriteText {
        /// The folder to write it in.
        parent: Location,
        /// The file's name.
        name: String,
        /// The lines, without their line ends.
        lines: Vec<String>,
    },
}
pub enum OperationKind { /* … */
    /// Write a text file (a saved list).
    WriteText,
}
// locations: WriteText { parent, .. } => vec![parent]; kind: WriteText { .. } => OperationKind::WriteText.
// Wire form of the kind: "write-text".

// crates/core/src/listed.rs, check_listed:
// Operation::WriteText { parent, name, .. } => shown(parent) && is_plain_name(OsStr::new(name))

// crates/core/src/texts.rs
/// The refusal of a write onto a folder, a link or anything that is not a file: `{name}`.
OPERATION_REFUSED_NOT_A_FILE = "core.operation.refused.not-a-file";
```

English (`crates/core/locales/en.json`):

| Key                                              | English                                                   |
| ------------------------------------------------ | --------------------------------------------------------- |
| `core.operation.title.write-text`                | Saving a list                                             |
| `core.outcome.write-text.done.one` / `.other`    | Saved the list. / Saved {count} lists.                    |
| `core.outcome.write-text.cancelled.one` / `.other` | Cancelled after {count} item. / Cancelled after {count} items. |
| `core.outcome.write-text.failed.one` / `.other`  | Stopped after {count} item; {failed} failed. / Stopped after {count} items; {failed} failed. |
| `core.outcome.write-text.refused`                | The list was not saved.                                   |
| `core.operation.refused.not-a-file`              | “{name}” is there and is not a file; nothing was written. |

```rust
// crates/operations/src/executor.rs, Operations::run
Operation::WriteText { parent, name, lines } => write::run(&mut run, parent, name, lines),

// crates/operations/src/executor/write.rs (new)
/// Writes `lines`, each followed by `\n`, as the file `name` in `parent`: under a temporary name, then renamed into
/// place; an existing file is asked about first. Lands on the written name.
pub(crate) fn run(run: &mut Run<'_>, parent: &Location, name: &str, lines: &[String])
    -> Result<OperationReport, OperationError>;

// crates/operations/src/executor/conflict.rs
/// What to do with the file `existing` a written text would take the name of: the protected question first (another
/// user's file skipped without a question), then the conflict's question with `incoming`, no Resume (`Prefix::NotChecked`),
/// no "for all" (`more` false). Merge and Resume never come back.
pub(crate) fn decide_written(run: &mut Run<'_>, existing: &Found, incoming: ItemFacts)
    -> Result<Resolution, OperationError>;
```

- `write::run`, in order: `tell(Planning)`; `admit(parent.join(name), Role::New)` (the walk refuses a link on the
  way); `a_folder_not_a_link(parent)`; the volume's facts (`unreadable` when they cannot be read); `read_only` →
  `Refused` `OPERATION_REFUSED_READ_ONLY`; `facts.limits.check_name(name)` → `Refused` with the problem's text; the
  bytes: every line and `\n`. Then `look(target)`: not there → placement new; a regular file → `tell(Confirming)` and
  `decide_written(run, &found, ItemFacts { name, kind: File, size: Some(bytes' length), modified: None })`; anything
  else (a folder, a link, never followed, a FIFO) → `Refused` `OPERATION_REFUSED_NOT_A_FILE`. A resolution:
  `Skip(text)` → a `Skipped` line, `Ok` with `items_done` 0 (a `Done` run); `Fail(text)` → `Failed` with that text;
  `KeepBoth(free)` → the new name `free`; `RenameExisting(free)` → `copy::rename_existing(target, free)` first (its
  failure fails the run), then new; `Replace { unlock, answered }` → replace; `Merge` and `Resume` → `Failed` with
  `CommandError::Internal`'s text. `stop_if_cancelled`, then `tell(Acting, name)`.
- The temporary file: `temp_name(name, run.number, n, &facts.limits)` in `parent`, `n` from 1, admitted `New`; a name
  already there is someone else's: `n + 1`. Created by `openat` on the parent opened `RDONLY | DIRECTORY | NOFOLLOW |
  CLOEXEC`, flags `CREATE | EXCL | WRONLY | NOFOLLOW | CLOEXEC`, mode `0o666` under the umask (`EEXIST` → `n + 1`),
  every byte written, `sync_all`, closed; a failure removes it through the deletion point (`deletion::remove(..,
  Removal::File)`) and fails the run with the error's words (`errno_error`). `bytes_done` the bytes' length.
- Placing it: new → `rename_new(temp, admit(target, New))`; a name taken meanwhile (`RenameError::Exists`) → the
  temporary file removed, `Failed` `core.report.failed.exists`. Replace → `look(target)` must still be `answered`
  (else the temporary file removed, `Failed` `core.report.failed.exists`); the lock cleared when `unlock`
  (`clear_lock`, set back on a failed swap with `restore_flags`); `swap(temp, admit(target, Existing))`; then
  `put_away_old(run, temp.path(), &target, Removal::File)` (the old file at the temporary name, through the single
  deletion point; one that stays gets its line). Placed: `items_done` 1, `land_on` the placed name; `done` stays empty
  (the list is not one of the run's own items).

```rust
// crates/operations/src/dry_run.rs, would_be_acts
Operation::WriteText { parent, name, .. } => vec![WouldBe { act, from: None, to: Some(parent.path.join(name)) }],
// the log's record: {"seq":n,"operation":"write-text","acts":[{"act":"write-text","to":"<parent>/<name>","check":"ok"}]}

// crates/engine/src/operations.rs
// touched_folders: Operation::WriteText { parent, .. } => vec![parent.clone()]
// landing_folder:  Operation::WriteText { parent, .. } => Some(parent)
// end: the arrival is Arrival::Refreshed { keep: Keep::AllBut(Vec::new()) } for OperationKind::WriteText,
//      whatever the outcome (ruling C5); every other kind as 01/03 left it.
```

## Tests

- `crates/core/src/operation.rs`, positive `write_text_is_its_own_kind_and_reads_its_parent`.
- `crates/core/src/report.rs`, positive `write_text_has_a_title_and_its_summaries` (title key, `count` 1; done with
  `items_done` 1 → `core.outcome.write-text.done` `count=1`; refused → `core.outcome.write-text.refused`); the
  catalog's test (kept) finds the new keys in English.
- `crates/core/src/listed.rs`, negative `write_text_into_a_folder_not_shown_is_refused`,
  `write_text_with_a_name_that_is_not_plain_is_refused` (`a/b`, `..`, empty); positive
  `write_text_into_the_shown_folder_is_accepted` (nothing selected, no cursor needed).
- `crates/operations/tests/write_text.rs` (support's `sandbox`; questions scripted), negative:
  `cancel_on_the_conflict_changes_nothing` (`home/selection.txt` "old" → `Cancelled`, the tree unchanged),
  `skip_leaves_the_existing_file_unchanged` (`Ok`, `items_done` 0, one `Skipped` line `core.report.skipped.answered`,
  the file still "old", no temporary file), `a_folder_at_the_name_refuses_the_run`,
  `a_link_at_the_name_refuses_the_run_and_is_not_followed` (a link to `home/target.txt` → `Refused`
  `core.operation.refused.not-a-file`, the target unchanged), `a_parent_through_a_link_is_refused`,
  `a_read_only_volume_refuses_the_write` (`FakeVolumes` read only), `a_name_the_volume_refuses_is_refused`
  (`FakeVolumes` refusing `:`), `a_locked_existing_file_is_asked_as_protected_before_the_conflict` (Skip on the
  protected question → unchanged). Positive: `writes_a_new_file_and_lands_on_it` (`["a.txt", "b.txt"]` →
  `"a.txt\nb.txt\n"`, `items_done` 1, `land_on` `selection.txt`, `done` empty), `an_empty_list_writes_an_empty_file`,
  `the_conflict_question_names_the_existing_file_and_the_texts_size` (the asked pair: existing `selection.txt` with its
  size; incoming the text's length, no date; no "for all"; no Resume), `replace_writes_over_the_existing_file` (the new
  text, one file, no hidden file left), `keep_both_writes_under_the_free_name` (`selection (2).txt`, the old file
  unchanged, `land_on` the new name), `rename_existing_renames_the_old_file_first` (`selection (2).txt` holds "old"),
  `the_phases_are_told_in_order` (Planning, Confirming, Acting with an existing file; Planning, Acting without).
- `crates/operations/src/dry_run/tests.rs`, positive `write_text_is_logged_as_one_act`.
- `crates/operations/src/guarded/tests.rs`, negative `write_text_outside_the_sandbox_is_refused`.
- `crates/engine/src/operations.rs` (as its tests request an operation, through the test action), positive
  `a_written_list_lists_its_folder_again_and_lands_on_it` (`RecordingOperations` answering `land_on`
  `selection.txt`), `a_written_list_keeps_the_selection` (two entries selected; `Done` → both still selected after the
  `Ready` listing), `a_written_list_keeps_no_names_for_restore` (after it, `Restore` brings back the names the last
  copy kept, not the list's).

## Checks

- `cargo nextest run -p commander-core -p commander-operations -p commander-engine`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings` (`OperationKind` gains `write-text`), then
  `cargo nextest run -p commander-app`
- `npm run test:e2e:core` (every golden unchanged)
- `cargo clippy --workspace --all-targets -- -D warnings` (the `clippy.toml` deletion rule: only `deletion.rs`
  removes), `cargo fmt --all --check`
- `npm run lint:ts` and `npx vitest run src/state` (in `app/ui`): the regenerated bindings type-check

## Docs

`docs/architecture/README.md`, "Modules and operations": the operation kinds gain `WriteText` (requested by the engine
itself, 03/05): the text under a temporary name, then the exclusive rename or, after Replace, the swap; a folder or a
link at the name refuses the run. `docs/restrictions/deletion-safety.md`: a written list replaces an existing file only
after the conflict question (and the protected one), the old file put away through the single deletion point, a link at
the name never followed.

## Commit

`feat(operations): write a text file through the operations`

## Pre-flight

Cross-check of 2026-12-11 (`NO_COMMIT/009-plan-notes/preflight.md`):

- Ruling C5 is in the design already ("What an operation leaves selected"; agent's call 22): this commit does not
  change the design. `selection::keep` keeps no names for `WriteText` (01/02's `KEEPING`).
- `Requester` is not built yet (ruling C11: it comes with its first caller, 03/05); this step's engine tests request
  through the test action as the existing operations tests do.
- Deletion: the temporary file of a failed write and the old file of a Replace go only through `deletion.rs`
  (`deletion::remove`, `put_away_old`); a Replace happens only after the conflict question (and the protected one)
  answered Replace; a link or a folder at the name refuses the run, never followed (`O_NOFOLLOW`, `look`).
- `rustix` is already a dependency of `commander-operations`: none added.
- The UI type-checks with `OperationKind`'s new member (`npm run lint:ts`); no `.json` golden changes (no case writes
  a list before 05/01).
