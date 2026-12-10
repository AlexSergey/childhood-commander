# 026/02/01 — The copy loses its mask

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, operations, engine, sandbox,
e2e, ui, docs

The copy's and the move's confirmation keeps the destination and Verify; "Only files matching" goes, with
`CopyOptions::only`, its words, and everything the executor did only under a mask (the masked walk, keeping the folders
that hold a match, dropping the folders left empty, the masked move within one volume). A move within one volume
always renames its top items whole again. `NamePattern`, `PatternProblem` and `TextRule::Pattern` stay (the mask
dialog). The sandbox's case p5 becomes "a selection by mask, then a copy, takes only the selected". The design:
[`../00-design.md`](../00-design.md), "Implementation" ("The copy without its mask", "The sandbox cases": p5);
decisions 2 and 4; agent's call 9.

## Consumes

01/04: the case-file step `select-by-mask` and the runner's mask answer. Plan 005: `CopyOptions`, `transfer_fields`,
the executor's `plan.rs`, `plan/select.rs`, `plan/confirm.rs`, `copy.rs` (`Acts`), `transfer.rs`, and their tests.

## Files

- `crates/core/src/operation.rs` — `CopyOptions { verify: bool }` (doc: "The options of a copy or a move."); the
  `NamePattern` import goes if unused.
- `crates/core/src/question.rs` — `transfer_fields` returns `destination` and `verify`; its doc says so; the
  `FIELD_ONLY_*` imports go. `crates/core/src/question/tests.rs` — `a_bad_pattern_is_refused_under_only` removed
  (01/01's `a_bad_mask_is_refused_under_the_field` holds the rule); the fields test expects `["destination",
  "verify"]` and their labels; the test that answered `only` with `*` answers `verify` instead.
- `crates/core/src/form.rs` — `TextRule::Pattern`'s doc: "A name pattern (the mask dialog's field): refused as
  `NamePattern::parse` refuses it."
- `crates/core/src/name_pattern.rs` — the module doc: "Masks of names: which names to take, which to leave out. No
  IO."; `NamePattern`'s doc no longer says "a copy".
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — `FIELD_ONLY_LABEL`, `FIELD_ONLY_HINT` and
  `core.field.only.*` removed.
- `crates/operations/src/executor/plan.rs` — `mask()` and the `pattern` of `plan()` go: a move within one volume
  always takes the unwalked branch (`moving && source.same_volume`); every walked entry is a candidate (no
  `kept`); no `holding`, no `without_emptied_folders`; the module doc no longer names the mask; `NamePattern` and
  `CopyOptions` imports adjusted (`plan` keeps its `options` parameter only if something still reads it, else it goes
  with its callers' argument).
- `crates/operations/src/executor/plan/select.rs` — `kept_by_mask`, `holding`, `without_emptied_folders` and `hold`
  removed (`below` stays: `within_limits` and `without_clashes` use it); the module doc starts at the limits.
- `crates/operations/src/executor/plan/confirm.rs` — `ONLY_FIELD` and `TransferValues.only` go; `TransferValues {
  verify }`; `Confirmed.options` is `CopyOptions { verify }`; a `Proposed` destination ends the loop (`confirmed =
  wanted; break`), another destination is planned again with the values kept; the module doc no longer says "or
  mask".
- `crates/operations/src/executor/copy.rs` — `Acts::MoveWithin`, its arm in the act's match and in `moves()` removed.
- `crates/operations/src/executor/transfer.rs` — `run_move`: across volumes `copy::act(.., Acts::Move)`, else
  `move_within`; the module doc no longer names the mask.
- `crates/operations/src/executor/plan/tests.rs` — `planned(sandbox, item, to, transfer)`; the mask tests removed
  (`a_folder_the_mask_leaves_empty_is_dropped`, `an_exclusion_reaches_into_folders`,
  `a_folders_only_exclusion_drops_the_folder_and_its_content`, `an_exclusion_reaches_into_a_folder_kept_whole`,
  `a_folders_only_mask_keeps_the_folder_whole`); `a_move_within_a_volume_plans_the_top_item_only` moves to `negative`
  as `a_move_within_a_volume_never_walks_its_top_folder`; new positive `a_copy_walks_every_entry_of_a_folder`.
- `crates/operations/tests/copy_plan.rs` — `fields(shown, verify)`; `a_bad_mask_is_refused_under_only` and
  `the_mask_keeps_matching_files_and_their_folders` removed; the edited-values test answers `destination` and
  `verify` only.
- `crates/operations/tests/copy.rs` — `only()` and `copies_by_mask_without_empty_folders` removed.
- `crates/operations/tests/transfer.rs` — `only()`, `a_masked_move_within_a_volume_moves_the_matching_entries`,
  `a_masked_move_within_a_volume_keeps_an_excluded_folder`, `a_masked_move_of_a_folder_alone_moves_it_whole` removed.
- `crates/engine/src/operations.rs` — the two tests building `CopyOptions { only: …, verify: true }` build
  `CopyOptions { verify: true }`; the `NamePattern` import goes.
- `fixtures/sandboxes/file-operations.toml` — case p5 replaced (below); `fixtures/sandboxes/golden/file-operations
  .{txt,json}` rewritten.
- `app/ui/src/test/questions.ts` — `transferFields` without `only`; `core.field.only.*` out of its words.
- `app/ui/src/app/kit-swap.test.tsx` — the copy's sent values without `only`.
- `app/ui/e2e/screenshots/screens.spec.ts/modern/question-{copy,move,copy-refused}-{chromium,webkit}.png` —
  rewritten (the field gone), looked at before the commit.

## Produces

```rust
pub struct CopyOptions {
    /// Read every written file back and compare.
    pub verify: bool,
}
/// The fields of the transfer dialog, worded by the core: `destination` (text, required, the caret at the end) and
/// `verify` (a check box, off).
pub fn transfer_fields(destination: &str) -> Vec<Field>;
```

The new case p5 of `file-operations.toml`, in place of the old one (same folder `home/p5/`):

```toml
[[case]]
name = "a selection by mask, then a copy, takes only the selected"
kind = "positive"
[[case.dir]]
path = "home/p5/dst"
[[case.file]]
path = "home/p5/src/a.txt"
text = "a"
[[case.file]]
path = "home/p5/src/b.jpg"
text = "b"
[[case.file]]
path = "home/p5/src/c.txt"
text = "c"
# open left p5, open left src, open right p5, open right dst, cursor left a.txt,
# select-by-mask left, answer confirm (the proposal *.txt), run left file-operations.copy, answer confirm
[case.expect]
after = [
  { path = "home/p5/dst/a.txt", text = "a" },
  { path = "home/p5/dst/c.txt", text = "c" },
  { path = "home/p5/dst/b.jpg", absent = true },
  { path = "home/p5/src/b.jpg", text = "b" },
]
```

(the comment stands for the `[[case.step]]` tables, written out as the other cases write them).

## Tests

- `crates/operations/src/executor/plan/tests.rs`: negative `a_move_within_a_volume_never_walks_its_top_folder`
  (`t/a.txt`, `t/b/c.txt` moved into `dst` → acts `["t"]`, `unwalked`, `needed(Move) == 0`); positive
  `a_copy_walks_every_entry_of_a_folder` (the same tree copied → `["t", "t/a.txt", "t/b", "t/b/c.txt"]`),
  `an_unchanged_destination_keeps_its_exact_path` (kept).
- `crates/core/src/question/tests.rs`: the transfer fields test with `destination` and `verify`.
- Every other test of `commander-operations`, `commander-engine`, `commander-core` and `commander-module-file-operations`
  passes unchanged in meaning; `the_file_operations_cases_hold` with the new p5.

## Checks

- `cargo nextest run -p commander-core -p commander-operations -p commander-engine -p commander-module-file-operations -p commander-testing`
- `git grep -nE "(\{ |pub |, |^ +)only: |ONLY_FIELD|FIELD_ONLY|core\.field\.only|kept_by_mask|MoveWithin|without_emptied_folders" -- crates modules app fixtures`
  is empty (comments such as "a change of case only:" and `read_only:` are not matched)
- `npm run test:e2e:core` (fails only on `file-operations.{txt,json}`), `UPDATE_GOLDEN=1 npm run test:e2e:core`, the
  diff read (the transfer questions without `only`, case p5 as above, nothing else), `npm run test:e2e:core` again
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`, `npm run check:machete`
- `npx vitest run src/app src/themes src/logic` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npm run test:e2e:update --workspace app/ui` (only the three transfer screenshots change; look at all six), then
  `npm run test:e2e:ui`

## Docs

`docs/architecture/README.md`: "The operation's shapes" — `CopyOptions` holds the verify flag only; the executor's plan
paragraph — no "(a move within one volume walks only under a mask), keeps what the mask matches", "a destination or a
mask the user edits" becomes "a destination the user edits"; the move paragraph — the sentence "Under a mask the folders
are walked …" goes. `docs/testing.md`: the `file-operations` counts unchanged (16 negative, 19 positive), the case p5
named as it is now if the doc names it.

## Commit

`feat(operations): the copy copies the selection; its own mask is gone`
