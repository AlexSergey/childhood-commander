# 026/01 — Select by mask

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, sandbox, e2e, app,
ui, docs

`+` asks for a mask and selects what it matches, `-` unselects it. The core holds the rule (`NamePattern::selects`),
the proposal (`mask_proposal`) and the dialog (`mask_question`, a `Form` of plan 006); the engine asks it as a question
of its own and applies the answer under its lock; the keymap binds `+` and `-`, one IPC command `select_by_mask` asks;
the case file `select-by-mask.toml` proves it in the sandbox and the UI plays it. The design:
[`../00-design.md`](../00-design.md), "Implementation" ("The core", "The engine", "The command and the UI", "The
sandbox cases", "Tests"); decisions 1 and 5–9; agent's calls 1–8.

**Depends on:** nothing of this global plan; plan 006 (`Form`, `TextRule::Pattern`, the question queue) and plan 005
(`NamePattern`) are built.

## Steps

| #   | Step                                                                 | Status         | Consumes     |
| --- | -------------------------------------------------------------------- | -------------- | ------------ |
| 01  | [The core's mask](./01-the-cores-mask.md)                            | ✔️ done        | plans 005, 006 |
| 02  | [The engine asks and selects](./02-the-engine-asks-and-selects.md)   | ✔️ done        | 01/01        |
| 03  | [The keys and the command through the stack](./03-the-keys-and-the-command.md) | ✔️ done | 01/01, 01/02 |
| 04  | [The case file](./04-the-case-file.md)                               | ✔️ done        | 01/02, 01/03 |

The steps run in the order of the table: 02 builds on 01's question and rule, 03 is the one IPC change (the keymap's
new command and `select_by_mask`, the bindings, the UI, the e2e and the `.json` goldens' keymap) and needs 02's engine
command, 04 plays 03's command in the case files.

## Agent's calls (to check)

None beyond the design's.

## Conclusions

Built in four steps. The core holds the rule (`NamePattern::selects`), the proposal (`mask_proposal`) and the dialog
(`mask_question`, a form of plan 006); the engine asks it as a question of its own and applies the answer under its
lock (`select_by_mask`, `apply_mask`); `+` and `-` are bound and one IPC command, `select_by_mask`, asks; the case file
`select-by-mask.toml` proves it in the sandbox and the UI plays it.

Deviations from the design: the mask comes back as the dialog's answer, so the draft's `pattern` argument of the
command is gone; the mask is trimmed before use (`apply_mask`); a selection by mask clears the "zone gone" status, as
any command does; the proposal falls back to `*.txt` also for an extension with surrounding whitespace, which the
trimmed mask would miss. `NamePattern::excludes` and `is_everything` served only the removed copy mask and were
deleted in the final review's fix wave.

