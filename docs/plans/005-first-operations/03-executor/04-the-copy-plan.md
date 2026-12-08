# 005/03/04 — The copy's plan and its question

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-08 · **Modules:** operations, core, docs

The first two phases of a copy and a move, nothing written: the sources walked without following a link (a move
within one volume does not walk, call 12), special files refused, the mask keeping the matching files and the folders
that hold one, items and bytes summed; the destination's `VolumeFacts` read once (a read-only volume refuses the run),
a destination inside a source refused, a copy into its own folder refused; each target name checked against the
destination's limits and listed `Refused`; the existing targets found and counted; the space compared. Then the one
transfer question with its three fields, the refused names and the notes — and, when the user edited the destination,
the plan made again against the new folder and the question asked again with the values kept. A confirmed plan ends
here with `Unavailable` until step 05 acts on it. The design: [`../00-design.md`](../00-design.md), "Implementation"
("The executor": phases 1 and 2, "The questions this plan adds": `transfer_fields`, `destination_answer`,
`TransferFacts`); decision 12; agent's calls 12, 13, 16 and 17 of the design; agent's calls 7, 8 and 14 of
[the plan](./readme.md); review focus 1, 5, 6 and 7 of [the global plan](../readme.md).

## Consumes

Step 03/03: `walk::{look, walk, Found, FoundKind, unchanged}`, `Run::line`. Step 03/02: `Run` (`admit`, `tell`,
`ask`), `core.operation.refused.read-only`, `tests/support` (`sandbox`, `fakes`, `run`, `confirm`, `Meanwhile`).
Plan 01: `Operation::{Copy, Move}`, `Destination::{Into, As}` (`folder`, `target_of`, `is_rename_of`), `CopyOptions
{ only, verify }`, `NamePattern` (`parse`, `matches`, `is_everything`), `transfer_question(…, TransferFacts {
refused, notes })`, `transfer_fields(destination)`, `destination_answer(value, shown, source_folder)`,
`DestinationAnswer::{Proposed, Path}`, `DestinationProblem` (`text`), `RefusedView`, `conflicts_note(count)`,
`space_note(needed, free)`, `OperationReport.written_to`. Plan 02: `Volumes::facts`, `VolumeFacts { device,
read_only, clones, free, limits }`, `DestinationLimits::{check_name, check_size, case_clashes}`, `LimitProblem::text`,
`FakeVolumes::with`, `apfs_volume`. Plan 006: `Transfer::{Copy, Move}`, `ItemFacts`,
`ConflictPair`, `Prefix::NotChecked`, `Field`, `FieldKind`, `Values::{text, check}`, `FieldProblem`,
`Question::with_problems`.

## Files

- `crates/operations/src/executor/plan.rs` (new) — the transfer's plan and its question.
- `crates/operations/src/executor/copy.rs` (new) — `pub(crate) fn run(run: &mut Run, items, to, options, transfer:
  Transfer)`: plan, confirm, then `Err(Unavailable)` (step 05 acts).
- `crates/operations/src/executor.rs` — `Copy` and `Move` with `Destination::Into` dispatched to `copy::run`
  (`Transfer::Copy` / `Transfer::Move`); `As` stays `Unavailable` until step 06.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — `core.operation.refused.into-itself` ("“{name}” cannot
  be copied into itself; nothing was done."), `.same-folder` ("The items are already in that folder; use Copy as to
  copy under a new name.").
- `crates/operations/tests/copy_plan.rs` (new).

## Produces

```rust
// crates/operations/src/executor/plan.rs
/// What a copy or a move will do, found before anything is written.
pub(crate) struct TransferPlan {
    pub destination: PathBuf,
    pub facts: VolumeFacts,
    /// In the walk's order: each kept item with its target path; folders before their content.
    pub acts: Vec<PlannedAct>,
    /// Every item left out, in the walk's order: a name the destination refuses (`LimitProblem::text(name)`) or a
    /// special file (`core.report.failed.special`); the question's `refused` and the report's `Refused` lines both.
    pub refused: Vec<RefusedView>,
    pub conflicts: u64,
    pub items: u64,                             // top items kept
    pub bytes: u64,                             // the files' bytes kept
    pub needed: u64,                            // bytes not cloned: 0 within one APFS volume
    pub same_volume: bool,
}
pub(crate) struct PlannedAct { pub source: Found, pub target: PathBuf, pub top: bool, pub exists: Option<Found> }
pub(crate) enum PlanRefusal { ReadOnly, IntoItself { name: String }, SameFolder, Missing(ReachError) }
/// Plans `items` into `destination`: no write, every read through `symlink_metadata`.
pub(crate) fn plan(run: &mut Run, items: &[Location], destination: &Path, options: &CopyOptions,
                   transfer: Transfer) -> Result<TransferPlan, PlanRefusal>;
/// The question of a plan: `transfer_question(transfer, items, Some(bytes), names, fields, facts)`; `fields` from
/// `transfer_fields(<destination shown>)` with `only` and `verify` set to `values` (the values kept on asking again).
pub(crate) fn question(plan: &TransferPlan, transfer: Transfer, shown: &str, values: &TransferValues)
    -> Result<Question, QuestionError>;
/// The answers kept when the question is asked again (not the core's `Kept`, which is about metadata).
pub(crate) struct TransferValues { pub only: String, pub verify: bool }   // `*` and `false` the first time
/// Asks until the destination stands: an edited one is planned again, a refused one asked again under its field.
pub(crate) fn confirm(run: &mut Run, items: &[Location], proposed: &Location, options: &CopyOptions,
                      transfer: Transfer) -> Result<Confirmed, OperationError>;
pub(crate) struct Confirmed { pub plan: TransferPlan, pub options: CopyOptions }
```

Under the global rule (dead code is a warning), the counts are read from `acts` where they can be (`items` the top
acts, `conflicts` the acts whose `exists` is not a merge), and a field this step writes but no code of it reads yet
(`PlannedAct.target`, `Confirmed.options`) lands with step 05, which reads it.

**The plan**, in order (`tell(Planning)` first, `current` the item being walked):

1. The destination folder admitted `Role::Existing` and read with `symlink_metadata` (a folder, not a link);
   `Volumes::facts(destination)`; `read_only` → `PlanRefusal::ReadOnly` (`core.operation.refused.read-only`).
2. Each source admitted `Role::Existing` (a refusal: `PlanRefusal::Missing(error)`, the reach's text) and `look`ed; for
   a copy, and for a move whose source's device differs from the destination's, folders are `walk`ed; a move on one
   volume keeps the top items only (call 12).
3. A source that is the destination or holds it (`destination.starts_with(source)`, by whole components, after both
   are canonical) → `IntoItself`; a copy whose sources' folder is the destination → `SameFolder`. A move into the
   folder it is already in is a plan of zero acts (nothing to do, `Done`).
4. `Special` → a `RefusedView` with `core.report.failed.special`, left out (plan's call 8).
5. The mask (`options.only`, `None` or `is_everything` keeps all): a file is kept when it `matches(name, File)`; a
   folder is kept when it `matches(name, Folder)` as a whole or holds a kept file below it; a link counts as a file.
   Empty folders under a mask are dropped (decision 6). As built: a folder that `NamePattern::excludes` is dropped
   with its content, and the exclusions still apply below a folder kept whole.
6. Each kept item's target: `destination.join(<its path below the source's folder>)`, the names from
   `Path::file_name` (exact `OsStr`). Each target name (lossy) is checked with `limits.check_name`, each file's size
   with `check_size`, and each folder's incoming names with `case_clashes` among themselves (as built: an incoming
   name that matches the destination folder's listing only by case is a conflict, asked, two folders merged, not a
   `case-clash`); a refused item is a `RefusedView { name, reason: problem.text(name) }`,
   left out with everything below it.
7. Each target read with `symlink_metadata`: an existing one is kept in `exists` and counted in `conflicts` (an
   existing folder against an incoming folder is a merge, not counted).
8. `needed` = the kept files' bytes, or 0 when `same_volume` and `facts.clones`.

**The question** (`tell(Confirming)`): when the plan keeps nothing, none is asked and the run ends `Done` with the
refused lines (plan's call 7). Otherwise `question(…)`: `TransferFacts { refused: plan.refused, notes }`, `notes`
holding `conflicts_note(conflicts)` when `conflicts > 0` and `space_note(needed, free)` when `free < needed` (call 13:
a note, never a refusal). Each refused item becomes a `Refused` report line (`run.line(Refused, view.reason)`) once
the plan is confirmed. The reply:

- `destination_answer(values.text("destination"), shown, <sources' folder>)`:
  `Proposed` → the plan stands (the proposed location's exact path, call 17); `Path(p)` → `p` admitted
  `Role::Existing`; missing → the question asked again `with_problems` under `destination`
  (`DestinationProblem::Missing.text()`), not a folder → `NotAFolder`; else the plan is made again against `p`, its
  refusals and notes recomputed, and the question asked again with `shown = p` and the values kept; `Err(problem)` →
  asked again under `destination`.
- `values.text("only")` parsed with `NamePattern::parse` (the field's `TextRule::Pattern` already refused a bad one);
  a changed mask plans again as an edited destination does.
- `values.check("verify")` → `options.verify`.
- Confirmed: when the destination is not the proposed one, `run.report.written_to = Some(<destination>)`.

A refused run (`PlanRefusal`) ends `Err(OperationError::Refused { reason })` with its text before any question.

## Tests

`crates/operations/tests/copy_plan.rs`, on `support::sandbox` with `support::fakes`; `FakeVolumes::with` per test
where the destination's volume differs. Each test checks the asked questions and that the tree is unchanged
(`TreeSnapshot`): nothing is written by a plan.

- Negative:
  - `a_copy_into_its_own_child_is_refused` (`home/t` into `home/t/inner`: `Refused` `.into-itself`, no question).
  - `a_copy_into_its_own_folder_is_refused` (`home/a.txt` into `home`: `.same-folder`).
  - `a_read_only_volume_is_refused` (`FakeVolumes` answering `read_only: true` for `home/dst`: `.read-only`).
  - `refused_names_are_listed_before_anything_is_written` (`FakeVolumes` with `DestinationLimits::of("msdos",
    Some(255), Some(false), Some(32))` for `home/fat`; sources `a:b.txt`, `CON?`, `ok.txt`: the question's
    `refused` names `a:b.txt` and `CON?` with `core.report.refused.invalid-character`; `count` 1).
  - `two_names_that_differ_in_case_clash_on_an_insensitive_volume` (`Photo` and `photo` from two folders into one
    `msdos` destination: the second listed `case-clash`).
  - `a_name_that_differs_from_the_listing_only_in_case_is_a_conflict` (as built, replacing
    `a_name_that_clashes_with_the_listing_is_refused`: the existing entry is the same name on that volume).
  - `a_4_gib_file_is_refused_on_fat32` (a sparse `Node::File("big.iso", 5 << 30)`: `too-large`).
  - `a_long_name_counts_units_on_exfat` (`exfat` with `name_max` 100: a name of 60 `é`, 120 bytes but 60 units, is
    accepted; a name of 101 `a` is `name-too-long`; the sandbox's APFS holds at most 255 bytes, so a longer source
    cannot exist).
  - `a_fifo_is_refused_in_the_plan` (a FIFO made by `FixtureTree::fifo` among the sources: a refused line
    `special`, never opened).
  - `everything_refused_asks_nothing` (only `a:b.txt` to `msdos`: no question, `Done`, one `Refused` line).
  - `cancel_on_the_question_changes_nothing` (Escape is Cancel: `Cancelled`, the tree unchanged).
  - `a_missing_typed_destination_is_asked_again_under_its_field` (answer `destination = "nowhere"`: the second
    question has the problem `core.field.problem.destination.missing` under `destination`; Cancel).
  - `a_typed_destination_through_a_link_is_refused` (`home/l` → `home/dst`: the reach's `through-link` text under the
    field or as the run's refusal — the run never writes through it).
  - `a_bad_mask_is_refused_under_only` (`only = "a||b"`: `check` refuses it, the next scripted answer is taken).
- Positive:
  - `counts_items_and_bytes_of_a_tree` (`home/t/{a.txt 3, b/c.txt 4}`: `count` 1, `size` 7, `items_total` 1 in the
    first `Acting`-less progress).
  - `a_link_is_counted_as_itself` (`home/l` → a 1 MB file outside: its own size, its target never read).
  - `the_mask_keeps_matching_files_and_their_folders` (`*.txt` over `t/{a.txt, b.jpg, sub/c.txt, empty/,
    other/d.jpg}`: the acts are `t`, `t/a.txt`, `t/sub`, `t/sub/c.txt`; no `empty`, no `other`).
  - `conflicts_are_counted_in_a_note` (two existing targets: the note `core.question.transfer.conflicts` with
    `count` 2; an existing folder for an incoming folder is not counted).
  - `too_little_space_is_a_note_not_a_refusal` (`free` 1 byte: the note `core.question.transfer.space`; Confirm
    reaches the act phase — `Unavailable` in this step).
  - `nothing_is_needed_within_one_apfs_volume` (no space note with `free` 0 when `clones` and the same device).
  - `an_edited_destination_is_planned_again` (answer `destination = "../other"` relative to the sources' folder:
    the second question shows `<home>/other`, keeps `only = "*.txt"` and `verify = true` from the first answer, and
    its `count` follows the new folder's conflicts).
  - `an_unchanged_destination_keeps_its_exact_path` (the field answered with the value shown: `written_to` stays
    `None` and the plan's destination is the proposed `Location.path`, compared as `OsStr`, never parsed back from
    the shown text — call 17).
  - `a_typed_destination_is_written_to` (`written_to` = the typed folder after Confirm).
  - `a_move_within_a_volume_does_not_walk` (a move of `home/t` to `home/dst` on one device: one act, `t`).

## Checks

- `cargo nextest run -p commander-operations -p commander-core`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`

## Docs

- `docs/restrictions/deletion-safety.md`: "Never into the source itself": enforced by the copy's plan
  (`.into-itself`); "Links copied as links": the walk never follows a link.
- `docs/architecture/README.md`, "Modules and operations": the four phases (plan, confirm, act, report), what the plan
  finds (limits, conflicts, space) and that a typed destination is planned again.

## Commit

`feat(operations): the copy's plan — walk, mask, limits, conflicts, space and the transfer question`
