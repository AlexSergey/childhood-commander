# 021/01/04 — The module `hotkeys`

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** modules, app, sandbox, e2e, ui,
docs

The crate `commander-module-hotkeys`: no actions, a keymap provision with the two presets of the design's table and
the reserved chords, three settings. It is registered first in every build, so the keymap becomes the classic
preset: F2 the user menu, Insert selects, F9 the menu, F10 quit, ⇧F10 the context menu, ⇧⌘P the palette, and the ⌘
twins of the file operations (each of these does nothing until its step). A letter chord now matches in either case
(⇧⌘N arrives as key `N`). The sandbox gains the steps `key` and `setting` and a first `hotkeys.toml`. The design:
[`../00-design.md`](../00-design.md), "Implementation", "The modules" (`commander-module-hotkeys`), "The presets",
"Dictionary keys" (the modules'), "The sandbox cases"; decisions 2, 3, 10; agent's calls 2, 8, 9.

## Consumes

01/01: `SettingKind::Structured`, `Shape::KeyChanges`, `Structured::empty`. 01/02: `KeyChord::{new, label}`,
`Modifier` (Deserialize), `KeyCommand` (every kind), `KeyBinding`, `KeyContext`, `Keymap`, `Preset`, `Keymaps`,
`ModuleDescriptor::with_keymaps`, `core_commands` (the ids). 01/03: `Registry::{register, keymaps}`, the merged
keymap in the snapshot, `KeymapChanged`. As built: `modules/demo` (the template: `Cargo.toml`, `lib.rs`,
`locales/en.json`), `ModuleError::Failed { reason }`, `SettingDescriptor::{new, hidden}`, `SettingKey::new`,
`commander_testing::check_module`; `app/tauri/src/compose.rs` (`registry`, `module_ids`), `app/tauri/Cargo.toml`;
`crates/sandbox/src/case_file.rs` (`Step`, `#[serde(tag = "do", rename_all = "kebab-case", deny_unknown_fields)]`),
`crates/e2e/tests/sandboxes/run.rs` (`play`, `step_words`, `step_side`), `crates/e2e/tests/sandboxes.rs` (`TESTED`);
the UI's `app/ui/e2e/sandbox-cases.ts` (`SandboxStep`, `playable`), `sandboxes.spec.ts`, `src/logic/use-keymap.ts`
(`matches`).

## Files

- `modules/hotkeys/Cargo.toml` (new) — `commander-module-hotkeys`, as `modules/file-operations/Cargo.toml` (only
  `commander-core`; dev `commander-testing`), description "The keymap: which key runs which command, the classic and
  the Mac layouts and the user's changes."
- `modules/hotkeys/src/lib.rs` (new) — `HotkeysModule`; tests.
- `modules/hotkeys/src/presets.rs` (new) — `classic()`, `mac()`; tests.
- `modules/hotkeys/src/reserved.rs` (new) — `reserved()`; tests.
- `modules/hotkeys/locales/en.json` (new) — the module's words.
- `app/tauri/Cargo.toml` — `commander-module-hotkeys`; `app/tauri/src/compose.rs` — registered first; the doc
  comments of `compose` and `module_ids`; `app/tauri/src/compose/tests.rs` — the tests below.
- `crates/testing/src/harness.rs` — `check_module` does not report `NoActions` for a module whose descriptor has
  `keymaps()` (04/04 adds `user_commands()`); a test.
- `crates/testing/src/tree_snapshot.rs` — `TreeSnapshot::without(self, folder: &Path) -> TreeSnapshot` (every entry
  at or under `folder` left out); a test.
- `crates/sandbox/src/case_file.rs` — `Step::Key`, `Step::Setting`; their parse tests.
- `crates/sandbox/src/checklist.rs` — their lines (its `match` on `Step` is exhaustive); a test.
- `crates/e2e/tests/sandboxes/run.rs` — `play`, `step_words`, `step_side` for the two steps; the before and after
  snapshots of the sandbox are taken `.without(root.data_folder())`, so a setting a case writes is not a change of
  the tree (the negative "in the Mac preset F7 does nothing" writes `hotkeys.preset`).
- `crates/e2e/tests/lines/mod.rs` — `event_line` writes `KeymapChanged` as `keymap-changed bindings=<n>
  actions=<n>` (its `Debug` would be the whole keymap on one line); `FunctionKeysChanged` (01/05) and later events
  keep the `Debug` form.
- `crates/e2e/tests/sandboxes.rs` — `TESTED` gains `hotkeys` (sorted: `demo`, `file-operations`, `hotkeys`,
  `panels`, `select-by-mask`).
- `fixtures/sandboxes/hotkeys.toml` (new), `fixtures/sandboxes/golden/hotkeys.{txt,json}` (new, written by
  `UPDATE_GOLDEN=1`); every other `fixtures/sandboxes/golden/*.json` rewritten (the `keymap` and the actions' `keys`).
- `app/ui/src/logic/use-keymap.ts` — `matches` compares a one-letter key in either case; its tests.
- `app/ui/e2e/fixtures/browse.ts` — `KEYMAP` becomes the classic preset's panels keymap (its comment points at
  `modules/hotkeys/src/presets.rs`), the actions' `keys` with it, so every later spec presses the chords the app
  binds (F2, F9, F10, ⇧F10, ⇧⌘P …); the screenshots do not change (the action bar shows each action's first key).
- `app/ui/e2e/sandbox-cases.ts` — `SandboxStep` gains `key` and `setting`; `CORE_ONLY_STEPS` and `coreOnly(case)`;
  `playable` and the turns (below).
- `app/ui/e2e/sandboxes.spec.ts` — plays a `key` step by pressing its chord; skips a core-only case.

## Produces

```rust
// modules/hotkeys/src/lib.rs
/// The keymap's owner: no action, the two presets, the reserved chords, three settings.
#[derive(Debug)]
pub struct HotkeysModule { descriptor: ModuleDescriptor }
impl HotkeysModule {
    /// The id `hotkeys`; settings `hotkeys.preset` (a shown choice `classic`, `mac`; default `classic`),
    /// `hotkeys.changes` (hidden, `Structured { shape: KeyChanges }`, default `[]`), `hotkeys.function-keys-notice`
    /// (a hidden toggle, default off); texts `hotkeys.module.failed`; `with_keymaps` of `presets::classic()`,
    /// `presets::mac()` and `reserved::reserved()`.
    pub fn new() -> Result<Self, DescriptorError>;
}
impl Module for HotkeysModule {
    /// Never called (no action): `ModuleError::Failed` with `hotkeys.module.failed`.
    fn run(&self, …) -> Result<(), ModuleError>;
}

// modules/hotkeys/src/presets.rs
pub(crate) const CLASSIC: &str = "classic";
pub(crate) const MAC: &str = "mac";
pub(crate) fn classic() -> Result<Preset, DescriptorError>;   // one Keymap of KeyContext::Panels
pub(crate) fn mac() -> Result<Preset, DescriptorError>;
// modules/hotkeys/src/reserved.rs
pub(crate) fn reserved() -> Result<Vec<KeyChord>, DescriptorError>;
```

A refused chord literal maps to `DescriptorError::Provision { key: <the key> }` (as the demo maps its literals).

**The presets**, in this order; the key as `KeyboardEvent.key` names it (a letter lower-case), `⇧` Shift, `⌘`
Command, `⌃` Control, `⌥` Option; `file-operations.<name>` is a `RunAction`:

| Command | Classic | Mac |
| --- | --- | --- |
| move-cursor previous, next, first, last, page-up, page-down | `ArrowUp`, `ArrowDown`, `Home`, `End`, `PageUp`, `PageDown` | the same |
| open | `Enter`, `⌘ArrowDown` | `Enter`, `⌘ArrowDown`, `⌘o` |
| open-parent | `Backspace`, `⌘ArrowUp` | `⌘ArrowUp` |
| switch-panel | `Tab` | `Tab` |
| toggle-select | `Space`, `Insert` | `Space` |
| select-by-mask add | `+`, `⇧+` | `+`, `⇧+` |
| select-by-mask remove | `-`, `⇧-` | `-`, `⇧-` |
| open-settings | `⌘,` | `⌘,` |
| user-menu | `F2`, `⇧⌘u` | `⇧⌘u` |
| `file-operations.make-file` | `⇧F4`, `⌃⌘n` | `⌃⌘n` |
| `file-operations.copy` | `F5`, `⇧⌘c` | `⇧⌘c` |
| `file-operations.copy-as` | `⇧F5`, `⌘d` | `⌘d` |
| `file-operations.move` | `F6`, `⇧⌘m` | `⇧⌘m` |
| `file-operations.rename` | `⇧F6`, `⌘r` | `⌘r` |
| `file-operations.make-folder` | `F7`, `⇧⌘n` | `⇧⌘n` |
| `file-operations.trash` | `F8`, `Delete`, `⌘Backspace` | `⌘Backspace` |
| `file-operations.delete` | `⇧F8`, `⇧Delete`, `⌥⌘Backspace` | `⌥⌘Backspace` |
| show-menu | `F9` | — |
| quit | `F10` | — |
| context-menu | `⇧F10` | `⌃Enter` |
| open-palette | `⇧⌘p` | `⇧⌘p` |

**Reserved** (`reserved()`, in this order): `⌘Tab`, `⇧⌘Tab`, `⌘Space`, `⌃Space`, `⌃ArrowLeft`, `⌃ArrowRight`,
`⌃ArrowUp`, `⌃ArrowDown`, `⇧⌘3`, `⇧⌘4`, `⇧⌘5`, `⌘h`, `⌥⌘h`, `⌘m`, `⌘q`, `` ⌘` ``.

**The module's words** (`modules/hotkeys/locales/en.json`): `hotkeys.module.name` Keys, `hotkeys.module.description`
Which key runs which command, and the key layout., `hotkeys.preset.label` Key layout, `hotkeys.preset.description`
The keys you start from; any key can be changed below., `hotkeys.preset.option.classic` Classic two-panel,
`hotkeys.preset.option.mac` Mac, `hotkeys.changes.label` Changed keys, `hotkeys.changes.description` Your changes to
the key layout., `hotkeys.function-keys-notice.label` Function keys explained,
`hotkeys.function-keys-notice.description` Whether the note about the function keys was shown., `hotkeys.module.failed`
The keys module does not run commands.

**The composition**: `registry()` registers `HotkeysModule` first, then `file-operations`, then (debug) `demo`;
`module_ids()` is `hotkeys`, `file-operations`[, `demo`]. In a debug build the demo's `F2` is taken by the user menu
and `demo.peek` has no key (the design's "the demo's F2 yields"); the UI's mocked `demo.spec.ts` keeps its own
fixture keymap.

**The sandbox steps** (`crates/sandbox/src/case_file.rs`):

```rust
pub enum Step { /* … as today, then: */
    /// Press a chord on `panel` (made active first): the runner looks it up in the snapshot's keymap and calls what
    /// the UI would.
    Key { panel: Side, key: String, #[serde(default)] modifiers: Vec<Modifier> },
    /// Set a setting, as the settings screen does (`update_setting`).
    Setting { key: String, value: SettingValue },
}
```

```toml
[[case.step]]
do = "key"
panel = "left"
key = "F6"
modifiers = ["shift"]
[[case.step]]
do = "setting"
key = "hotkeys.preset"
value = "mac"
```

The runner (`run.rs`): `Key` activates the panel when it is not the active one, builds the chord with
`KeyChord::new` (a bad key fails the case), finds its binding in `engine.snapshot()?.keymap` and calls:
`MoveCursor` → `move_cursor`; `Open` → `open_entry` of the cursor's entry (none: nothing); `OpenParent` →
`open_parent`; `SwitchPanel` → `activate_panel` of the other; `ToggleSelect` → `toggle_select` of the cursor's entry;
`SelectByMask` → `select_by_mask`; `RunAction` → `run_action`; every other kind is the UI's own and calls nothing.
Report words (`step_words`): `key left ⇧F6` (the chord's `label`), followed by ` unbound` when no binding has it and
` ui-only` for a command the UI handles itself; `setting hotkeys.preset mac` (the value as JSON for a structured one).
`step_side`: `Key` → its panel, `Setting` → `None`. The checklist's lines: `Key` "In the left panel, press `⇧F6`."
(the chord's `label`); `Setting` "Open the settings (⌘,) and set `hotkeys.preset` to `mac`." (the value as JSON for a
structured one).

**`hotkeys.toml`** (feature `hotkeys`; each case's files under `home/<case>/`):
negative 1 `in the Mac preset F7 does nothing` (`setting hotkeys.preset "mac"`, `key left F7` → `unbound`; the tree
unchanged); positive 1 `F7 then a name makes a folder` (`key left F7`, `answer confirm` with `name = "Reports"`;
`home/p1/Reports/` made), 2 `shift F6 renames` (`cursor left notes.txt`, `key left F6 [shift]`, `answer confirm`
with `name = "memo.txt"`), 3 `the Mac preset: shift command N makes a folder` (`setting hotkeys.preset "mac"`,
`key left n [shift, command]`, `answer confirm` with `name = "Reports"`). The cases with `bind` and `unbind` come
with them in 01/06.

**The UI**: `matches` compares `event.key` and `chord.key` lower-cased when both are one character long (so `⇧⌘n`
matches `N` with Shift and Command); every other key exactly. The sandbox replay: `SandboxStep` gains
`(PanelStep & { do: 'key'; key: string; modifiers: readonly Modifier[] })` and
`{ do: 'setting'; key: string; value: SettingValue }`; `sandbox-cases.ts` exports `CORE_ONLY_STEPS:
ReadonlySet<SandboxStep['do']>` (`setting` here; 01/06 adds `bind`, `unbind`, `reset-keys`; 04/04 `save-command`,
`run-command`) and `coreOnly(sandboxCase): boolean`; a case holding such a step is not played by the UI (its keymap
or its settings change under the replay's fixed snapshot): `sandboxes.spec.ts` skips it with `test.skip` and the
reason "a step only the core's runner plays"; a `key` step is pressed (`page.keyboard.press`, the modifiers as
`Shift+Meta+…`) and answered as the step of its binding's command (`run-action` → the `run` turn, `open` → `open`,
`toggle-select` → `select`), the binding found in the case's `keymap`.

## Tests

- `modules/hotkeys/src/presets.rs`: negative `no_preset_binds_a_chord_twice`, `no_preset_binds_a_reserved_chord`,
  `no_preset_binds_an_option_letter_chord` (⌥ with a one-letter key); positive `the_classic_preset_is_the_table`,
  `the_mac_preset_is_the_table` (each a literal list of `(label, command)` pairs compared whole),
  `every_classic_function_key_command_but_three_has_a_command_chord` (F9, F10, ⇧F10 excepted).
- `modules/hotkeys/src/reserved.rs`: negative `no_reserved_chord_is_repeated`; positive
  `the_reserved_chords_are_the_list`.
- `modules/hotkeys/src/lib.rs`: negative `run_fails_with_its_text`, `the_module_passes_the_contract`
  (`check_module` is empty); positive `the_preset_choice_lists_classic_then_mac`, `the_changes_are_hidden_and_empty`,
  `the_notice_is_a_hidden_toggle_that_is_off`, `the_provision_names_the_three_settings`.
- `app/tauri/src/compose/tests.rs`: negative `the_release_keymap_drops_no_binding` (the registry of `hotkeys` and
  `file-operations` with each preset: `merge_keymap` over its `Panels` bindings with no change drops nothing and every
  base command is known); positive `hotkeys_is_registered_first`.
- `crates/sandbox/src/case_file.rs`: negative `a_key_step_with_an_unknown_modifier_is_refused`; positive
  `a_key_step_reads_its_modifiers`, `a_setting_step_reads_its_value`.
- `crates/sandbox/src/checklist.rs`: positive `a_key_step_names_its_chord`, `a_setting_step_names_its_key_and_value`.
- `crates/testing/src/harness.rs`: positive `a_module_owning_the_keymap_needs_no_action` (the existing
  `NoActions` test keeps a module with neither).
- `crates/testing/src/tree_snapshot.rs`: positive `without_leaves_a_folder_out`.
- `crates/e2e/tests/sandboxes.rs`: `TESTED` with `hotkeys`; `every_registered_module_has_a_case_file` now covers it.
- `app/ui/src/logic/use-keymap.test.tsx`: negative `a letter chord does not match another letter`; positive
  `a letter chord matches its key in either case` (`n` with Shift and Command matches `N`).
- `app/ui/e2e/sandboxes.spec.ts`: the `hotkeys` cases without a `setting` step play; the others are reported skipped.

## Checks

- `cargo nextest run -p commander-module-hotkeys -p commander-sandbox -p commander-testing -p commander-app`
- `npm run test:e2e:core` (fails on the `.json` goldens' keymap and actions' keys and on the missing `hotkeys`
  goldens), `UPDATE_GOLDEN=1 npm run test:e2e:core`, the diff read (only `keymap`, the actions' `keys`, the new
  `hotkeys.*`), `npm run test:e2e:core` again
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`, `npm run check:crate-deps`,
  `npm run check:machete`
- `npx vitest run src/logic/use-keymap.test.tsx` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npm run test:e2e:ui` (the sandbox replay; no screenshot changes)

## Docs

`docs/architecture/README.md`: "Crates" — the module `hotkeys`; "The keymap" — the module owns it, the classic preset
by default, the Mac preset, a letter matching in either case. `docs/architecture/modules.md` — the keymap provision
(`with_keymaps`) beside the actions. `docs/testing.md`, "Sandboxes" — the steps `key` and `setting`, and that the UI
does not replay a case that changes a setting.

## Commit

`feat(modules): the hotkeys module with the classic and Mac layouts`

## Pre-flight

- `check_module` reports `NoActions` for a module without actions (`crates/testing/src/harness.rs`): without the
  exemption made here, `the_module_passes_the_contract` fails. 04/04 extends it to `user_commands()`.
- `checklist.rs`'s `step_line` matches every `Step`: each new step kind gets its line in the step that adds it (here
  `key`, `setting`; 01/06 `bind`, `unbind`, `reset-keys`; 04/04 `save-command`, `run-command`).
- The runner's tree snapshots cover the whole sandbox, the data folder included: a negative case that writes a
  setting would fail as "changed the sandbox". The snapshots leave the data folder out from this step (the design's
  agent's call 30); the canary outside the sandbox is unchanged.
- The UI's replay skips a core-only case through one list, `CORE_ONLY_STEPS`, that 01/06 and 04/04 extend.
- The crate guard needs no edit: a `commander-module-*` crate is checked by its prefix (`MODULE_ALLOWED`).
- The UI's e2e fixture keymap (`fixtures/browse.ts`) mirrors `default_keymap()` today; it becomes the classic preset
  here, once, so the specs of 01/07, 02/04, 02/05, 03/02, 04/06 and 05/04 press real chords without each editing it.
