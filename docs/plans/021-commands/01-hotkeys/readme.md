# 021/01 — The hotkeys module

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, macos, store,
testing, modules, sandbox, e2e, app, ui, docs

The keymap leaves the registry and becomes the hotkeys module's: settings can hold a structured value; the core
describes contexts, presets, the user's changes and their merge, and its own commands like actions; the engine keeps
the merged keymap and sends `KeymapChanged` when it changes; the module `hotkeys` brings the classic and the Mac
presets and the reserved chords; the function-key preference is read and explained; the key editor on the module's
settings section records, removes and resets keys. The design: [`../00-design.md`](../00-design.md), "Implementation"
("The core: keys", "The core's own commands", "The core: settings, the descriptor…", "The engine", "The modules",
"The presets", "The adapters": `MacKeyboard`, "The UI", "Dictionary keys", "The sandbox cases": `hotkeys.toml`);
decisions 1–4, 9, 13; agent's calls 1–4, 8, 9, 16, 20.

**Depends on:** nothing of this global plan. Plans 002–008 and 026 are built (`KeyCommand::SelectByMask`, the
settings schema and screen, the question queue).

## Steps

| #   | Step                                                          | Status      | Consumes          |
| --- | ------------------------------------------------------------- | ----------- | ----------------- |
| 01  | [Structured settings](./01-structured-settings.md)            | ✅ approved | plan 008          |
| 02  | [The keys' core](./02-the-keys-core.md)                       | ✅ approved | 01/01             |
| 03  | [The engine's merged keymap](./03-the-engines-merged-keymap.md) | ✅ approved | 01/01, 01/02      |
| 04  | [The module `hotkeys`](./04-the-hotkeys-module.md)            | ✅ approved | 01/02, 01/03      |
| 05  | [The function keys](./05-the-function-keys.md)                | ✅ approved | 01/02–01/04       |
| 06  | [The key editor's IPC](./06-the-key-editors-ipc.md)           | ✅ approved | 01/01–01/05       |
| 07  | [The key editor on screen](./07-the-key-editor-on-screen.md)  | ✅ approved | 01/06             |

The steps run in this order. 01 lets a setting hold a list; 02 is the core's pure model of keys (and the IPC change of
the new `KeyCommand` kinds); 03 moves the keymap into the engine's state, no module provides one yet, so the keymap
is the same as before; 04 registers the module and the keymap becomes the classic preset; 05 adds the third port;
06 is the editor's IPC; 07 draws it.

## Agent's calls (to check)

Taken while splitting the design into steps (each also in `NO_COMMIT/021-plan-notes/gaps-01-02.md`):

1. **`Shape::check` grows with its types**: 01/01 checks only that a structured value is a JSON list; 01/02 makes
   `KeyChanges` a list of `KeyChange`; plan 04 makes the other three shapes exact.
2. **`Structured` is typed `Array<unknown>` in TypeScript**, not `unknown`: an `unknown` member would swallow the
   whole `SettingValue` union on the UI's side. Every shape is a list, so this is exact.
3. **`UserCommandId` is born in 01/02** (`crates/core/src/user_command.rs` with the id alone), since
   `KeyCommand::RunUserCommand` needs it; plan 04 fills the file.
4. **`CoreCommand` and `Described` are born without places** (01/02, `commands.rs`): `MenuPlace` and
   `ContextPlace` come with plan 02, whose first step adds the two fields.
5. **`KeymapChanged` carries `keymap` and `actions` in 01/03**; plan 02 adds `menu`; plan 05 sends
   `ButtonsChanged` with it.
6. **The sandbox's `bind`, `unbind` and `reset-keys` steps come in 01/06** with `edit_keymap`, not in 01/04; 01/04
   has `key` and `setting`, the runner's tree without the data folder and the UI replay's `CORE_ONLY_STEPS`.
7. **A letter matches in either case from 01/04**, the first step that binds a letter chord (⇧⌘N), not 01/07.
8. **`KeyChord::label`** writes a chord as the UI's `keyLabel` does, for the texts that name a chord.

## Conclusions

Built in seven steps. A setting may hold a list (`Structured`, `Shape`); the core holds the keys' model (`KeyChord`,
`KeyCommand`, `merge_keymap`, `core_commands`); the engine merges and keeps the keymap and sends `KeymapChanged`; the
module `hotkeys` owns the classic and the Mac presets and the chords macOS keeps; the function-key preference is read
through `KeyboardSettings`; the key editor edits the keymap through one IPC command and draws it in the settings.

Decided during the build: key labels write the modifiers ⌃⌥⇧⌘; an edit never overwrites a stored list that failed its
check, and (final review) a refused stored value is written back unchanged by every save until it is set; a chord the
user freed is never given to another action's default key (final review). Caught by the reviews: a non-atomic keymap
edit, and the key recording that captured the next field's typing after a click in WebKit (it now stops on a press
anywhere). Hand check pending: 01/05, the function-key notice.
