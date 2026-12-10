# 021/06/03 — The docs

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** docs

The docs the design lists, read against what was built and completed where a step's own "Docs" left a gap; the
measurements the conclusions need; `npm run pre-push` on the whole branch. The conclusions of the six plans and of the
global plan are the controller's, written after this step. No code. The design:
[`../00-design.md`](../00-design.md), "Implementation" ("Docs changed by the plan");
[`../../README.md`](../../README.md), "Format" (a plan is done when its conclusions are written and the user has looked
at its result).

## Consumes

Every step of plans 01–06 and its conclusions; each step's "Docs" as written by it.

## Files

- `docs/architecture/README.md` — "Layers" (the shell's 29 commands), "Crates" (`commander-module-hotkeys`,
  `commander-module-commands`; the new ports `Programs`, `SelectionList`, `KeyboardSettings` and their adapters
  `SystemPrograms`, `GuardedPrograms`, `FileSelectionList`, `MacKeyboard`, and the fakes), "Events and commands" (29
  commands; the events `keymap-changed`, `menu-changed`, `buttons-changed`, `function-keys-changed`,
  `program-failed`, `quit-confirmed`, `menu-activated` sent by the shell), "The keymap" (owned by the module `hotkeys`:
  the presets, the user's changes, the merge, a free default key, the function keys), a new paragraph "Menus" (the
  bar, the context menu and the user menu built by the core from the described commands, worded by the UI, drawn
  natively by the shell, a plain chord never a key equivalent, an activation run through the keymap's path), "UI" (the
  kit's `KeyEditor`, `CommandsEditor`, `Palette`, `ButtonBar`, the frame's `buttonBar` slot, the settings screen's
  section editor, the program question).
- `docs/architecture/modules.md` — the two provisions (`with_keymaps`, `with_user_commands`: one provider each, data
  only), `ActionDescriptor.menu` and `.context`, a default key used only when the preset leaves it free.
- `docs/testing.md` — the sandbox steps (`key`, `bind`, `unbind`, `setting`, `reset-keys`, `save-command`,
  `run-command`), the features `hotkeys` and `commands`, the fakes (`FakePrograms`, `FixedKeyboard`,
  `MemorySelectionList`), the menu goldens, the shell's menu tests, the new specs.
- `docs/dependencies.md` — `objc2-foundation`'s `NSUserDefaults` feature (checked: written by 01/05).
- `docs/restrictions/privacy.md` — a section "User commands": the app runs only the program the user set, directly,
  never through a shell, with an argument list; the first run and every change ask, naming the program and its
  arguments; the selection list lives in the app's data folder and is emptied after the run.
- `docs/restrictions/deletion-safety.md` — the selection list is overwritten and emptied, never removed: the single
  deletion point stays the only code that removes a file.
- `docs/plans/README.md` — 021's row: stays 🔨 in progress until the user has looked; then ✔️ done.
- `docs/plans/021-commands/readme.md` and each plan's `readme.md` — nothing: their "Conclusions" (what was built,
  the deviations, the measurements, the hand checks) and the steps' ✔️ status are written by the controller.
- `docs/known-issues/`, `docs/hacks/`, `docs/deferred/` — a row for anything the plan left (none expected beyond the
  two deferred files the design names: `button-bar-drop-and-app-icons.md`, `context-menu-services.md`).

## Produces

Docs only, and the numbers rule 3 asks for, reported to the controller for the conclusions: the time of
`find_commands` on the release build's commands (measured once with the engine's tests in release) and the
snapshot's size before and after the plan.

## Tests

None new.

## Checks

- `npm run pre-push` (lint, crate guard, locks, knip, machete, deny, the scripts' tests, coverage ≥ 90 % in the Rust
  crates and the UI)
- `npm run test:e2e` (the core's and the UI's)
- `npx prettier --check docs`, `npm run check:typos`
- every link of the changed docs opens (relative paths checked by hand or by the docs' link check if the hooks run one)

## Docs

The step is the docs.

## Commit

`docs(docs): plan 021's docs`

## Pre-flight

- The conclusions are the controller's (the task list's global constraint), so this step writes the docs and the
  measurements, not the readmes' "Conclusions".
