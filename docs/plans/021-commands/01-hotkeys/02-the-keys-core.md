# 021/01/02 — The keys' core

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, app, ui

The core's pure model of keys, with no engine change yet: chords and commands deserialize (a stored change is read
back), `KeyCommand` gains every kind this global plan needs, the contexts, presets and the user's changes are data,
`merge_keymap` and `chord_taken` are pure, the core's own commands are described as actions are
(`core_commands`), and a module can declare that it owns the keymap (`ModuleDescriptor::with_keymaps`). The new
`KeyCommand` kinds cross the IPC, so the bindings are regenerated and the UI's `commandFor` knows them (each does
nothing until its step). The design: [`../00-design.md`](../00-design.md), "Implementation", "The core: keys", "The
core's own commands", "The core: settings, the descriptor…" (`module.rs`), "Dictionary keys"; agent's calls 3, 4, 8.

## Consumes

01/01: `Shape::KeyChanges`, `Shape::check`, `Structured`, `SettingKind::Structured`, `SettingError::StructuredShown`.
As built: `crates/core/src/keymap.rs` (`Modifier`, `KeyChord::{new, key, modifiers}`, `KeyChordError`, `KeyCommand`
with its eight kinds, `KeyBinding`, `default_keymap`), `ids.rs` (`ActionId`, `EntryId`), `panel.rs` (`CursorMove`),
`mask_question.rs` (`MaskMode`), `module.rs` (`Applies`, `ActionDescriptor`, `ModuleDescriptor::new`,
`DescriptorError`), `texts.rs` (`catalog!`, `CoreKey`, `core_text`), `text.rs` (`Text::with`, `TextArg::Text`).
The UI: `app/ui/src/logic/use-keymap.ts` (`commandFor`).

## Files

- `crates/core/src/keymap.rs` — `Deserialize` on `Modifier`, `KeyChord`, `KeyCommand`, `KeyBinding`; `Ord`, `Hash`
  on `KeyCommand`; the lower-casing in `KeyChord::new`; `is_plain`, `is_function_key`, `label`; the eight new kinds;
  tests.
- `crates/core/src/panel.rs` — `CursorMove` gains `PartialOrd, Ord, Hash`; `ids.rs` — `EntryId` gains them if it
  lacks them; `mask_question.rs` — `MaskMode` gains `PartialOrd, Ord, Hash`.
- `crates/core/src/keymaps.rs` (new) — `KeyContext`, `Keymap`, `Preset`, `Keymaps`, `KeyChange`, `Dropped`,
  `MergedKeymap`, `merge_keymap`, `chord_taken`, `FunctionKeys`; tests.
- `crates/core/src/commands.rs` (new) — `CoreCommand`, `core_commands`, `Described`; tests.
- `crates/core/src/user_command.rs` (new) — `UserCommandId` alone; plan 04 fills the file.
- `crates/core/src/module.rs` — `ModuleDescriptor::{with_keymaps, keymaps}`, `DescriptorError::Provision`; tests.
- `crates/core/src/settings/mod.rs` — `Shape::KeyChanges` checks `Vec<KeyChange>`; test.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — the keys below.
- `crates/core/src/lib.rs` — `mod keymaps; mod commands; mod user_command;` and their `pub use`.
- `app/tauri/tests/bindings.rs` — `listed::<UserCommandId>` before `listed::<KeyCommand>`.
- `app/ui/src/ipc/bindings.generated.ts` — regenerated.
- `app/ui/src/logic/use-keymap.ts` — `commandFor`'s new cases; `app/ui/src/logic/use-keymap.test.tsx` — a test.

## Produces

```rust
// crates/core/src/keymap.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Modifier { Control, Option, Shift, Command }

/// Deserializes through `KeyChord::new` (`#[serde(try_from = "ChordParts")]`, a private
/// `{ key: String, modifiers: Vec<Modifier> }`), so a stored or sent chord is checked and its modifiers sorted.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", try_from = "ChordParts")]
pub struct KeyChord { key: String, modifiers: Vec<Modifier> }

impl KeyChord {
    /// As today, and a one-character key that is a letter is stored lower-case (`N` → `n`).
    pub fn new(key: &str, modifiers: &[Modifier]) -> Result<Self, KeyChordError>;
    /// Whether the chord has no modifier and is not a function key: it types into a field and is never a menu's key
    /// equivalent.
    pub fn is_plain(&self) -> bool;
    /// Whether the key is F1–F20.
    pub fn is_function_key(&self) -> bool;
    /// The chord as the UI's `keyLabel` writes it: ⌃⌥⇧⌘ in that order, then the key, a one-character key upper-cased
    /// (`⇧⌘N`, `⇧F6`, `Space`); for the texts that name a chord (`{chord}`).
    pub fn label(&self) -> String;
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum KeyCommand {
    MoveCursor { to: CursorMove }, ToggleSelect, Open, SwitchPanel, OpenParent, OpenSettings,
    RunAction { action: ActionId }, SelectByMask { mode: MaskMode },
    /// Runs a user command on the active panel.
    RunUserCommand { command: UserCommandId },            // {"kind":"run-user-command","command":3}
    /// The UI pops up the user menu at the active panel.
    UserMenu,                                             // {"kind":"user-menu"}
    /// The UI pops up the whole menu bar as one menu at the active panel (F9).
    ShowMenu,
    /// The UI asks for the context menu of the cursor's entry and pops it up.
    ContextMenu,
    /// The UI opens the command palette.
    OpenPalette,
    /// The UI opens the settings at the keys' section.
    ShowKeys,
    /// Shows or hides the button bar (the setting `commands.button-bar`).
    ToggleButtonBar,
    /// Asks whether to quit (F10); ⌘Q is the system's Quit and does not ask.
    Quit,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct KeyBinding { pub chord: KeyChord, pub command: KeyCommand }
// default_keymap() is unchanged: the keymap when no module provides one.

// crates/core/src/user_command.rs (new; plan 04 adds the rest)
/// A user command's id: numbered by the engine when it is saved, stable in the settings file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
pub struct UserCommandId(u32);                            // a number on the wire
impl UserCommandId { pub fn new(value: u32) -> Self; pub fn get(self) -> u32; }

// crates/core/src/keymaps.rs (new)
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum KeyContext { Panels }                            // "panels"

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keymap { pub context: KeyContext, pub bindings: Vec<KeyBinding> }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preset { pub id: &'static str, pub keymaps: Vec<Keymap> }
impl Preset {
    /// The bindings of `context`; empty when the preset has none.
    pub fn bindings(&self, context: KeyContext) -> &[KeyBinding];
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keymaps {
    pub presets: Vec<Preset>, pub reserved: Vec<KeyChord>,
    pub preset_setting: SettingKey, pub changes_setting: SettingKey, pub notice_setting: SettingKey,
}

/// One change of the user's: `command: None` frees the chord.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct KeyChange { pub context: KeyContext, pub chord: KeyChord, pub command: Option<KeyCommand> }
// {"context":"panels","chord":{"key":"F5","modifiers":[]},
//  "command":{"kind":"run-action","action":"file-operations.make-folder"}}

/// A binding that was left out, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dropped {
    /// A change runs an action no module declares, or a user command that is gone.
    UnknownCommand { chord: KeyChord, command: KeyCommand },
    /// Two changes bind the chord (a hand-edited file); the first is kept.
    Twice { chord: KeyChord },
}
impl Dropped {
    /// `core.keys.dropped.unknown` or `core.keys.dropped.twice`, `chord` = `TextArg::Text(chord.label())`.
    pub fn text(&self) -> Text;
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MergedKeymap { pub bindings: Vec<KeyBinding>, pub dropped: Vec<Dropped> }

/// Pure. `base` (the preset's bindings of one context, or `default_keymap()`) in order, a base binding whose
/// command is not `known` left out silently; then `changes` (the user's, of the same context) in order: a second
/// change of a chord already changed is `Dropped::Twice` and skipped; `Some(command)` not `known` is
/// `Dropped::UnknownCommand` and skipped; `Some(command)` replaces the chord's binding in place or appends it;
/// `None` removes the chord's binding. Then for each `(command, chords)` of `defaults` in order whose command is named
/// by no base binding and no change, each chord not yet bound and not named by a change is appended.
pub fn merge_keymap(
    base: &[KeyBinding],
    changes: &[KeyChange],
    defaults: &[(KeyCommand, Vec<KeyChord>)],
    known: &dyn Fn(&KeyCommand) -> bool,
) -> MergedKeymap;

/// The command `chord` runs in `bindings` when it is not `command`; `None` when the chord is free or already runs
/// `command`.
pub fn chord_taken(bindings: &[KeyBinding], chord: &KeyChord, command: &KeyCommand) -> Option<KeyCommand>;

/// Whether the system's function-key preference sends F1–F12 to the app (read in 01/05).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum FunctionKeys { Standard, Media }

// crates/core/src/commands.rs (new)
/// A command of the core's, described as an action is. Plan 02's first step adds `menu: Option<MenuPlace>` and
/// `context: Vec<ContextPlace>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoreCommand {
    /// The kebab-case id: `core.command.<id>.name`, the sandbox's `bind { command = "<id>" }`.
    pub id: &'static str,
    pub command: KeyCommand, pub name: CoreKey, pub description: CoreKey, pub applies: Applies,
}
/// Every command of the core's, in the key editor's order (below).
pub fn core_commands() -> Vec<CoreCommand>;
/// A described command: the core's or an action, with its texts and the applies rule; plan 02 adds `menu` and
/// `context`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Described { pub command: KeyCommand, pub title: Text, pub description: Text, pub applies: Applies }
impl CoreCommand { pub fn described(&self) -> Described; }

// crates/core/src/module.rs
pub enum DescriptorError { /* … as today, then: */
    /// A provision names a setting that is not the module's own of the right kind, or a preset id that is not an
    /// option of the preset setting.
    #[error("`{key}` does not fit the module's provision")]
    Provision { key: String },
}
impl ModuleDescriptor {
    /// Refused `Provision { key }` when: `presets` is empty; a preset has two keymaps of one context; the preset
    /// setting is not one of the module's settings, not a shown `Choice`, or its options are not exactly the presets'
    /// ids in order; the changes setting is not the module's hidden `Structured { shape: KeyChanges }`; the notice
    /// setting is not the module's hidden `Toggle`.
    pub fn with_keymaps(self, keymaps: Keymaps) -> Result<Self, DescriptorError>;
    pub fn keymaps(&self) -> Option<&Keymaps>;
}
```

**The core's commands** (`core_commands()`, in this order; `id` — `KeyCommand` — `Applies`):
`move-cursor-previous`, `move-cursor-next`, `move-cursor-first`, `move-cursor-last`, `move-cursor-page-up`,
`move-cursor-page-down` — `MoveCursor { to }` — Anywhere; `open` — `Open` — Entry; `open-parent` — `OpenParent` —
Anywhere; `switch-panel` — Anywhere; `toggle-select` — Entry; `select-by-mask` — `SelectByMask { mode: Add }` —
Anywhere; `unselect-by-mask` — `SelectByMask { mode: Remove }` — Anywhere; `open-settings`, `show-keys`, `user-menu`,
`show-menu`, `context-menu`, `open-palette`, `toggle-button-bar`, `quit` — Anywhere. Twenty commands.

**Dictionary keys** (catalog constants `COMMAND_<ID>_NAME` / `_DESCRIPTION`, `KEYS_RESERVED`,
`KEYS_DROPPED_UNKNOWN`, `KEYS_DROPPED_TWICE`; English in `crates/core/locales/en.json`, in key order):

| Key | English |
| --- | --- |
| `core.command.move-cursor-previous.name` / `.description` | Previous entry / Moves the cursor to the entry above. |
| `core.command.move-cursor-next.name` / `.description` | Next entry / Moves the cursor to the entry below. |
| `core.command.move-cursor-first.name` / `.description` | First entry / Moves the cursor to the first entry. |
| `core.command.move-cursor-last.name` / `.description` | Last entry / Moves the cursor to the last entry. |
| `core.command.move-cursor-page-up.name` / `.description` | Page up / Moves the cursor one page up. |
| `core.command.move-cursor-page-down.name` / `.description` | Page down / Moves the cursor one page down. |
| `core.command.open.name` / `.description` | Open / Opens the folder or the file under the cursor. |
| `core.command.open-parent.name` / `.description` | Up / Goes up to the enclosing folder. |
| `core.command.switch-panel.name` / `.description` | Switch to the other panel / Makes the other panel the active one. |
| `core.command.toggle-select.name` / `.description` | Select or unselect the entry / Selects the entry under the cursor, or unselects it. |
| `core.command.select-by-mask.name` / `.description` | Select by mask… / Selects the entries whose names match a mask. |
| `core.command.unselect-by-mask.name` / `.description` | Unselect by mask… / Unselects the entries whose names match a mask. |
| `core.command.open-settings.name` / `.description` | Settings… / Opens the settings. |
| `core.command.show-keys.name` / `.description` | Keyboard shortcuts / Shows which key runs which command. |
| `core.command.user-menu.name` / `.description` | User menu / Shows the menu of your own commands. |
| `core.command.show-menu.name` / `.description` | Show the menu / Shows the menu bar's commands as one menu. |
| `core.command.context-menu.name` / `.description` | Context menu / Shows the menu of the entry under the cursor. |
| `core.command.open-palette.name` / `.description` | Find a command… / Finds any command by its name. |
| `core.command.toggle-button-bar.name` / `.description` | Show the button bar / Shows or hides the row of buttons above the panels. |
| `core.command.quit.name` / `.description` | Quit / Quits the app after asking. |
| `core.keys.reserved` | macOS uses {chord} itself; the app may never get it. |
| `core.keys.dropped.unknown` | {chord} was bound to a command that is gone. |
| `core.keys.dropped.twice` | {chord} was bound twice; the first binding is kept. |

**The UI** (`commandFor` in `use-keymap.ts`): `run-user-command`, `user-menu`, `show-menu`, `context-menu`,
`open-palette`, `show-keys`, `toggle-button-bar` and `quit` return `null` (nothing is sent) until the step that wires
each; the `switch` stays exhaustive.

## Tests

- `crates/core/src/keymap.rs`: negative `a_chord_with_whitespace_does_not_deserialize`
  (`{"key":"a b","modifiers":[]}` → error); positive `a_letter_key_is_stored_lower_case` (`N` with Shift and Command →
  key `n`), `a_chord_deserializes_with_its_modifiers_sorted` (`["command","shift"]` → `[shift, command]`),
  `every_command_round_trips_through_json` (each of the 16 kinds), `run_user_command_is_tagged_on_the_wire`
  (`{"kind":"run-user-command","command":3}`), `plain_and_function_keys` (`a`, `+`, `Enter` plain; `F5`, `⇧a`, `⌘a`
  not; `F1`, `F20` function keys, `F21`, `Fn`, `f5` not), `labels_follow_the_order_of_macos` (`⇧⌘N`, `⇧F6`, `Space`,
  `⌃⌥⇧⌘K`).
- `crates/core/src/keymaps.rs`: negative `a_change_to_an_unknown_action_is_dropped_and_reported`,
  `a_second_change_of_one_chord_is_dropped_as_twice`, `a_base_binding_to_an_unknown_action_is_left_out_silently`,
  `a_default_key_already_bound_is_not_used`, `a_command_unbound_by_the_user_gets_no_default_key_back`,
  `chord_taken_is_none_for_a_free_chord_and_for_the_same_command`; positive `the_base_is_kept_in_order`,
  `a_change_rebinds_a_chord_in_place`, `a_change_binds_a_new_chord_at_the_end`, `a_none_change_frees_the_chord`,
  `a_free_default_key_is_appended_after_the_changes`, `chord_taken_names_the_other_command`,
  `a_key_change_round_trips_through_json` (the wire form above), `dropped_texts_name_the_chord`.
- `crates/core/src/commands.rs`: negative `no_core_command_id_is_repeated`, `no_core_command_is_repeated`; positive
  `the_core_commands_are_the_twenty_in_order`, `each_core_command_has_its_name_and_description_keys`
  (`core.command.<id>.name`), `described_resolves_the_core_keys`.
- `crates/core/src/module.rs`: negative `with_keymaps_refuses_a_preset_setting_of_another_module`,
  `with_keymaps_refuses_options_that_are_not_the_presets`, `with_keymaps_refuses_a_shown_changes_setting`,
  `with_keymaps_refuses_a_changes_setting_of_another_shape`, `with_keymaps_refuses_no_preset`; positive
  `with_keymaps_keeps_the_provision`.
- `crates/core/src/settings/mod.rs`: negative `key_changes_refuse_a_list_with_one_bad_change` (one change whose
  chord has an empty key); positive `key_changes_take_a_list_of_changes`.
- `crates/core/src/texts.rs`: the existing `every_key_the_core_emits_is_in_english` and
  `english_has_no_key_the_core_never_emits` cover the new keys.
- `app/ui/src/logic/use-keymap.test.tsx`: negative `a key bound to a command of a later step sends nothing`
  (a binding of `F9` to `{ kind: 'show-menu' }` in the fixture's keymap: no call, the event default prevented).

## Checks

- `cargo nextest run -p commander-core`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then `cargo nextest run -p commander-app`
- `cargo nextest run --workspace` compiles every `KeyCommand` match (the engine and the sandbox match none
  exhaustively today; a match that breaks gets an arm that does nothing, named in the commit)
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src/logic/use-keymap.test.tsx` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npm run test:e2e:core` (no golden changes: the keymap is still `default_keymap()` plus the actions' keys)

## Docs

`docs/architecture/README.md`, "The keymap": the commands a key may run (the sixteen kinds), a letter stored
lower-case; the keymap's contexts, presets and the user's changes are the core's data, merged by `merge_keymap`
(the engine uses it from 01/03).

## Commit

`feat(core): key contexts, presets, changes and their merge`

## Pre-flight

- This step is the birthplace of `UserCommandId` (`user_command.rs`, with `new` and `get`), `CoreCommand` (with
  `id`), `Described` (in `commands.rs`) and `DescriptorError::Provision`: 02/01 adds `menu` and `context` to the two
  structs, 04/01 fills `user_command.rs` and `with_user_commands` reuses `Provision`; none of them is created again.
- `ActionId` already derives `Ord` and `Hash`; only `CursorMove` and `MaskMode` gain them.
