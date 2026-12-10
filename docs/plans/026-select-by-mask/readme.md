# 026 — Select by mask

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, operations,
modules, testing, sandbox, e2e, app, ui, docs

**Updated:** 2026-12-10 — approved by the user ("take the recommended decisions"); the design's "Implementation", the
two plans and their six steps.

## Goal

`+` selects the entries a mask matches, `-` unselects them; the mask proposed is `*.<ext>` of the file under the
cursor, else `*.txt`. The copy loses its own mask and copies the selection. The design:
[`00-design.md`](./00-design.md).

## Plans

Proposed in the design's "Implementation" ([`00-design.md`](./00-design.md), "Plans"); each folder holds its readme and
one file per step.

| #   | Plan                                                       | Status         | Steps | Depends on | What                                                                 |
| --- | ---------------------------------------------------------- | -------------- | ----- | ---------- | -------------------------------------------------------------------- |
| 01  | [`01-select-by-mask`](./01-select-by-mask/readme.md)       | 🔨 in progress  | 4     | —          | the core's mask, the engine's dialog, the keys and command, the cases |
| 02  | [`02-copy-without-mask`](./02-copy-without-mask/readme.md) | 🔨 in progress  | 2     | 01         | the copy's mask removed, case p5 replaced; the docs, the checkpoint  |

The steps, one commit each, in order:

1. [01/01 The core's mask](./01-select-by-mask/01-the-cores-mask.md) — `NamePattern::selects`, `MaskMode`,
   `mask_proposal`, `mask_question`, the words.
2. [01/02 The engine asks and selects](./01-select-by-mask/02-the-engine-asks-and-selects.md) — `Asker::Mask`,
   `Engine::select_by_mask`, the answer applied under the lock, the status line.
3. [01/03 The keys and the command through the stack](./01-select-by-mask/03-the-keys-and-the-command.md) — the one
   IPC change: `KeyCommand::SelectByMask` on `+`/`-`, `select_by_mask`, the bindings, the UI, the e2e, the goldens'
   keymap.
4. [01/04 The case file](./01-select-by-mask/04-the-case-file.md) — the steps `select-by-mask`/`unselect-by-mask`,
   `select-by-mask.toml` and its goldens, the UI playing them.
5. [02/01 The copy loses its mask](./02-copy-without-mask/01-the-copy-loses-its-mask.md) — `only` gone from the core,
   the executor and the UI; case p5 replaced; three screenshots redrawn.
6. [02/02 Docs and the checkpoint](./02-copy-without-mask/02-docs-and-the-checkpoint.md) — the docs checked,
   `npm run pre-push`, `npm run test:e2e`.

## Acceptance

- On `a.jpg`, `+` then Enter selects every `.jpg` file of the panel; `-` then Enter unselects them.
- Not on a file, the dialog proposes `*.txt`; an invalid mask is refused and changes nothing; `..` is never selected.
- The copy's confirmation has no mask field; a copy takes exactly the selection.
- Every case passes in the sandbox, negatives first.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Built in 6 steps, commits `2edf300..e8e8179`, plus the final review's fix wave. Results: `npm run pre-push` green (1526
Rust tests, 692 UI unit tests), e2e core 41, e2e UI 394. One fix round (Task 5: the nested limits test restored). The
final review found no Critical or Important issue.

Deviations from the design:

- The mask comes back as the dialog's answer; the draft's `pattern` argument of the command is dropped.
- The mask is trimmed before use (`apply_mask`), so the proposal falls back to `*.txt` for an extension with
  surrounding whitespace.
- A selection by mask clears the "zone gone" status, as any command does.
- Four files changed beyond the "Where the code lives" table: `crates/core/src/form.rs`,
  `crates/engine/src/operations.rs`, `app/tauri/tests/config.rs` and `docs/testing.md`.
- The nested-limits test was restored without a mask, and its behaviour is a known issue
  ([`operations-nested-entry-refused-leaves-empty-folder`](../../known-issues/operations-nested-entry-refused-leaves-empty-folder.md)).
- `NamePattern::excludes` and `is_everything` were removed: they served only the copy's mask.

The user's look: pending. Try `npm run sandbox -- select-by-mask` and the copy's case p5.
