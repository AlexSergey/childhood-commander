# 021/01/06 — The key editor's IPC

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, app, ui, sandbox,
e2e, docs

The key editor's page and its changes, whole through the stack but not drawn yet: the core's `KeyEditorView` (a row
per command with its chords, a warning on a reserved chord, whether the user changed it, the dropped bindings, the
function-key notice) and `KeymapEdit` (bind, unbind, reset); the engine's `key_editor` and `edit_keymap` (a chord
taken by another command refused `key-taken` with that command's title, the changes written to `hotkeys.changes`
through the settings path); two shell commands; a module's settings section that names its editor; the UI's `ipc/`,
the model `useKeyEditor` and `chord-of.ts`. The sandbox gains `bind`, `unbind` and `reset-keys` and `hotkeys.toml`
its cases that use them. The design: [`../00-design.md`](../00-design.md), "Implementation", "The core: settings,
the descriptor, questions, the snapshot and the events" (`KeyEditorView`, `KeymapEdit`, `SectionEditor`,
`error.rs`), "The engine" (`edit_keymap`), "The shell" ("Commands"), "The UI" (`ipc/`, `chord-of.ts`,
`use-key-editor.ts`), "Dictionary keys", "The sandbox cases"; agent's call 9.

## Consumes

01/01: `Structured::new`, `Shape::KeyChanges`. 01/02: `KeyChord::{label, is_function_key}`, `KeyContext`,
`KeyChange`, `KeyCommand`, `chord_taken`, `Dropped::text`, `Keymaps::{reserved, changes_setting, preset_setting}`,
`core_commands` (`CoreCommand::id`). 01/03: `Registry::{keymaps, described, knows}`, `State.keys`, `merged_keymap`,
`refresh_keys`, `KeymapChanged`. 01/04: `HotkeysModule`, `Step::{Key, Setting}`, `hotkeys.toml`. 01/05:
`settings::write`, `State.function_keys`, `core.keys.function-keys.text`. As built: `CommandError` (`code`, `CODES`,
`text`, `refusal`, `UnknownAction`), `SettingSectionView`, `SettingsSchema::sections`, `settings::view`;
`app/tauri/src/{commands.rs, lib.rs}`, `build.rs`, `capabilities/default.json`, `tests/{bindings.rs, config.rs}`;
`app/ui/src/ipc/{commands.ts, index.ts, mock.ts}`, `logic/settings-search.ts` (`normalizeQuery`, `findRanges`,
`markParts`), `logic/key-label.ts`, `logic/use-keymap.ts` (`matches`), `logic/models.ts`, `state/connect.ts`
(`send`).

## Files

- `crates/core/src/command.rs` — `KeyEditorView`, `KeyRow`, `ChordView`, `KeymapEdit`, `SectionEditor`,
  `SettingSectionView.editor`; `crates/core/src/settings/schema.rs` — `sections` sets `editor: None`.
- `crates/core/src/error.rs` — `KeyTaken`, `UnknownCommand`, `NotAProvider`, their codes in `CODES`, their texts.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — `ERROR_KEY_TAKEN`, `ERROR_UNKNOWN_COMMAND`,
  `ERROR_NO_PROVIDER`.
- `crates/engine/src/keys.rs` — `key_editor_view`, `edit`; `crates/engine/src/engine.rs` — `Engine::{key_editor,
  edit_keymap}`; `crates/engine/src/settings.rs` — `view` sets the provider's section `editor: Some(Keys)`; `write`
  calls `refresh_keys` after it applies (as `update` does).
- `crates/engine/tests/keymap.rs` — the tests below.
- `app/tauri/src/commands.rs` — `get_key_editor`, `edit_keymap` and their tests; `lib.rs` — the handlers after
  `answer_question`; `build.rs` — `"get_key_editor"`, `"edit_keymap"`; `capabilities/default.json` —
  `"allow-get-key-editor"`, `"allow-edit-keymap"`; `tests/bindings.rs` — `listed::<KeyContext>`, `KeyChange`
  not listed (it crosses no command), `ChordView`, `KeyRow`, `KeyEditorView`, `KeymapEdit`, `SectionEditor`.
- `app/ui/src/ipc/bindings.generated.ts` — regenerated; `ipc/commands.ts` — `editKeymap: 'edit_keymap'`,
  `getKeyEditor: 'get_key_editor'`; `ipc/index.ts` — `getKeyEditor`, `editKeymap`; `ipc/index.test.ts`;
  `ipc/mock.ts` — answers both (an empty editor, `null`).
- `app/ui/src/logic/chord-of.ts` (new) and its test; `app/ui/src/logic/use-key-editor.ts` (new) and its test;
  `app/ui/src/logic/models.ts` — `KeyEditorModel`, `KeyRowModel`, `ChordModel`; `app/ui/src/logic/index.ts` —
  `useKeyEditor`.
- `app/ui/src/locales/en.json` — `ui.keys.*` (below).
- `app/ui/e2e/core-mock.ts` — `getKeyEditor` and `editKeymap` in its answers' type (no spec uses them yet).
- `crates/sandbox/src/case_file.rs` — `Step::{Bind, Unbind, ResetKeys}`; `crates/sandbox/src/checklist.rs` — their
  lines; `crates/e2e/tests/sandboxes/run.rs` — their play and words; `fixtures/sandboxes/hotkeys.toml` — the cases
  below; its goldens rewritten.
- `app/ui/e2e/sandbox-cases.ts` — the three step kinds in `SandboxStep`; `CORE_ONLY_STEPS` (01/04) gains `bind`,
  `unbind`, `reset-keys`.

## Produces

```rust
// crates/core/src/command.rs
/// The editor a settings section shows after its settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum SectionEditor { Keys, Commands }                 // plan 04 sets `Commands`
pub struct SettingSectionView { /* id, kind, title, description, then: */ pub editor: Option<SectionEditor> }

/// The key editor's page (`get_key_editor`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct KeyEditorView {
    /// The preset in use (`classic`, `mac`).
    pub preset: String,
    pub rows: Vec<KeyRow>,
    /// The dropped bindings, in the core's words (`core.keys.dropped.*`).
    pub dropped: Vec<Text>,
    /// `core.keys.function-keys.text` when the preference sends the media keys.
    pub notice: Option<Text>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct KeyRow {
    pub command: KeyCommand, pub context: KeyContext, pub title: Text, pub description: Text,
    /// The chords the merged keymap binds to the command, in keymap order.
    pub chords: Vec<ChordView>,
    /// Whether a stored change binds the command, or frees a chord the preset binds to it.
    pub changed: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ChordView {
    pub chord: KeyChord,
    /// `core.keys.reserved` (`chord` = its label) when the provider lists it as reserved.
    pub warning: Option<Text>,
}
/// A change of the keymap (`edit_keymap`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum KeymapEdit {
    /// {"kind":"bind","context":"panels","chord":{…},"command":{…}}
    Bind { context: KeyContext, chord: KeyChord, command: KeyCommand },
    /// {"kind":"unbind","context":"panels","chord":{…}}
    Unbind { context: KeyContext, chord: KeyChord },
    /// {"kind":"reset"}
    Reset,
}

// crates/core/src/error.rs — CommandError gains:
//   KeyTaken { chord: KeyChord, command: Text } → "key-taken": core.error.key-taken,
//       chord = TextArg::Text(chord.label()), command = TextArg::List(vec![command])
//   UnknownCommand { command: u32 }             → "unknown-command": core.error.unknown-command
//   NotAProvider                                → "no-provider":     core.error.no-provider

// crates/engine/src/engine.rs
impl Engine {
    /// `no-provider` without a keymap provider.
    pub fn key_editor(&self) -> Result<KeyEditorView, CommandError>;
    /// `no-provider`; `settings-read-only`; `Bind`: `unknown-action` (an undeclared `RunAction`), `unknown-command`
    /// (a `RunUserCommand` that is not defined), `key-taken` (the chord runs another command in the context, named by
    /// its title), nothing written when the chord already runs the command; `Unbind`: nothing written when the chord
    /// is free; `Reset`: the changes become `[]`. A write saves, sends `SettingChanged` and `KeymapChanged`.
    pub fn edit_keymap(&self, edit: KeymapEdit) -> Result<(), CommandError>;
}

// crates/engine/src/keys.rs
pub(crate) fn key_editor_view(registry: &Registry, state: &State) -> Result<KeyEditorView, CommandError>;
/// The changes after `edit`, or `None` when nothing is to be written; refusals as `edit_keymap`'s.
pub(crate) fn edit(registry: &Registry, state: &State, edit: &KeymapEdit)
    -> Result<Option<Vec<KeyChange>>, CommandError>;
```

- **Rows**: one per `Registry::described()` command, in that order, context `Panels` (plan 04 adds a row per user
  command). A described command with no chord has `chords: []`.
- **The stored changes** stay compact: `Bind` and `Unbind` first remove every stored change of the same context and
  chord, then `Bind` appends `{ chord, command: Some }`; `Unbind` appends `{ chord, command: None }` only when the
  merge without it would still bind the chord (the preset or a default key binds it).
- **The section**: `settings::view` sets `editor: Some(SectionEditor::Keys)` on the section `module.<provider id>`.

```rust
// app/tauri/src/commands.rs
/// The key editor's page.
#[tauri::command(async)]
pub(crate) fn get_key_editor(engine: State<'_, Engine>) -> Result<KeyEditorView, Refusal>;
/// Binds, unbinds or resets keys.
#[tauri::command(async)]
pub(crate) fn edit_keymap(engine: State<'_, Engine>, edit: KeymapEdit) -> Result<(), Refusal>;
```

```ts
// app/ui/src/ipc/index.ts
export const getKeyEditor = (): Promise<KeyEditorView> => call('getKeyEditor');
export const editKeymap = (edit: KeymapEdit): Promise<void> => call('editKeymap', { edit });

// app/ui/src/logic/chord-of.ts (new)
/** The chord of a key press as `matches` reads it (a one-letter key lower-cased, `' '` as `Space`, the modifiers
 * held in the core's order); `null` for a modifier alone (`Shift`, `Meta`, `Control`, `Alt`, `CapsLock`, `Fn`). */
export const chordOf = (event: KeyboardEvent): KeyChord | null;

// app/ui/src/logic/models.ts
export type ChordModel = { readonly label: string; readonly remove: () => void; readonly removeLabel: string;
  readonly warning: null | string };
export type KeyRowModel = {
  readonly changed: boolean;
  readonly chords: readonly ChordModel[];
  readonly description: readonly TextPart[];
  /** A stable id of the row: its command as JSON. */
  readonly id: string;
  /** The core's `key-taken` (or any refusal) under the row, in its words; `null` when none. */
  readonly problem: null | string;
  readonly record: () => void;
  readonly recording: boolean;
  readonly title: readonly TextPart[];
};
export type KeyEditorModel = {
  readonly dropped: readonly string[];
  readonly notice: null | string;
  readonly query: string;
  readonly reset: () => void;
  readonly rows: readonly KeyRowModel[];
  readonly search: (query: string) => void;
  readonly stopRecording: () => void;
};

// app/ui/src/logic/use-key-editor.ts (new)
/** The keys' section: `getKeyEditor` on mount and after each change of `snapshot.keymap`; `null` until loaded. */
export const useKeyEditor = (): KeyEditorModel | null;
```

- **`useKeyEditor`**: rows filtered by the settings search rule (`normalizeQuery`; a row stays when its title, its
  description or one of its chords' `keyLabel` holds the query; its title and description marked by `findRanges`
  and `markParts`). `record()` makes that row the recording one (one at a time); while recording, a `keydown` on
  `window` (capture, `preventDefault`) is read with `chordOf`: `null` waits, Escape without modifiers stops,
  anything else sends `editKeymap({ kind: 'bind', context: 'panels', chord, command })` through `send` and stops. A
  refusal is kept as the row's `problem` (`tText(refusal.text)`) until the next edit. `remove` sends `unbind`,
  `reset` sends `reset`. `removeLabel` is `ui.keys.remove` with `chord` = the label. `notice` and `dropped` are
  `tText` of the core's texts.

**The UI's words** (`app/ui/src/locales/en.json`): `ui.keys.search` Search the commands, `ui.keys.record` Add a key,
`ui.keys.recording` Press the keys…, `ui.keys.remove` Remove {chord}, `ui.keys.reset` Reset to the layout,
`ui.keys.changed` Changed, `ui.keys.none` No key.

**The core's words**: `core.error.key-taken` {chord} already runs “{command}”.; `core.error.unknown-command` This
command is gone.; `core.error.no-provider` No module keeps the keys or the commands.

**The sandbox steps**: `bind { chord, command }` — `chord` as `{ key = "F5", modifiers = [] }`, `command` a core
command's id (`open`, `quit`, …) or an action id (`file-operations.make-folder`; one with a dot); `unbind { chord }`;
`reset-keys` (no field; `ResetKeys` in `Step`, the key editor's "Reset to the layout"). The runner calls
`edit_keymap` (context `panels`; `Reset` for `reset-keys`, `End::Nothing`); words: `bind F5 file-operations.make-folder`
(a refusal is reported as every step's), then, when `key_editor()` shows a warning on the chord, a line
`warning <the English of the warning>`; `unbind F8`; `reset-keys`. The checklist's lines: "Open the settings (⌘,),
choose “Keys” and add `F5` to `file-operations.make-folder`.", "… remove `F8`.", "… press “Reset to the layout”.".
`hotkeys.toml` gains: negative 2 `binding F5 to New folder is refused and F5 still asks to copy` (`key-taken`; then
`cursor` on a file, `key left F5` → the copy question, `answer cancel`: a negative case leaves the tree unchanged);
negative 3 `F8 unbound then pressed trashes nothing` (`unbind F8`, `key left F8` → `unbound`); negative 4
`a reserved chord is bound with its warning and changes nothing on disk` (`bind ⌘Space file-operations.make-folder` →
the warning line); positive 4 `New folder bound to control command K makes a folder` (`bind ⌃⌘k`,
`key left k [control, command]`, `answer confirm` with a name); positive 5 `reset brings F7 back` (`unbind F7`,
`reset-keys`, `key left F7`, `answer confirm` with a name). Every case of the file keeps the negatives first.

## Tests

- `crates/core/src/error.rs`: positive `key_taken_names_the_chord_and_the_command`, the codes test covers the three.
- `crates/engine/tests/keymap.rs` (the hotkeys module and file-operations registered): negative
  `key_editor_without_a_provider_is_no_provider`, `bind_refuses_a_chord_of_another_command_as_key_taken` (F5 →
  make-folder; the text names Copy), `bind_refuses_an_undeclared_action`, `bind_refuses_an_unknown_user_command`,
  `bind_on_a_read_only_file_is_refused`, `bind_of_a_chord_already_on_the_command_writes_nothing`,
  `unbind_of_a_free_chord_writes_nothing`; positive `bind_adds_a_chord_and_sends_keymap_changed`,
  `unbind_frees_a_preset_chord_and_marks_the_row_changed`, `reset_brings_the_preset_back`,
  `a_reserved_chord_carries_its_warning`, `the_notice_is_given_for_media_keys`,
  `the_rows_follow_the_described_order`, `the_keys_section_names_its_editor` (`settings()`'s section
  `module.hotkeys` has `editor: keys`, the others none), `changes_survive_a_restart` (a second engine on the same
  store has the bound chord).
- `app/tauri/src/commands.rs`: positive `get_key_editor_lists_the_rows`, `edit_keymap_binds_a_chord`; negative
  `edit_keymap_refuses_a_taken_chord`.
- `app/tauri/tests/config.rs`: the existing checks (handler = manifest = capability = UI `COMMANDS`) cover the two.
- `app/ui/src/ipc/index.test.ts`: positive `sends get_key_editor`, `sends edit_keymap with the edit`.
- `app/ui/src/logic/chord-of.test.ts`: negative `a modifier alone is no chord`; positive `a letter with Shift and
  Command is lower-cased with both`, `the space bar is Space`, `F6 with Shift is ⇧F6`.
- `app/ui/src/logic/use-key-editor.test.tsx`: negative `nothing before the page loads`, `Escape stops recording and
  sends nothing`, `a modifier alone keeps recording`, `a refused bind shows the core's words under its row`; positive
  `record then a chord sends bind`, `remove sends unbind`, `reset sends reset`, `the search keeps the rows whose
  title or chord holds the query`, `the page is asked again after keymap-changed`.
- `crates/sandbox/src/case_file.rs`: negative `rejects_a_reset_keys_step_with_a_panel`; positive
  `a_bind_step_reads_its_chord_and_command`, `an_unbind_step_reads_its_chord`, `a_reset_keys_step_has_no_field`.
- `crates/sandbox/src/checklist.rs`: positive `bind_unbind_and_reset_keys_say_where_to_press`.

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-sandbox`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then `cargo nextest run -p commander-app`
- `npm run test:e2e:core`, `UPDATE_GOLDEN=1 npm run test:e2e:core` (only `hotkeys.{txt,json}` change), the diff
  read, `npm run test:e2e:core` again
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src/ipc src/logic` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip` (the hook is
  exported from `logic/index.ts` and drawn in 01/07; an "unused export" here is listed in the step's commit body and
  gone after 01/07)
- `npm run test:e2e:ui`

## Docs

`docs/architecture/README.md`: "Events and commands" — twenty-one commands, `get_key_editor` and `edit_keymap`;
the three refusal codes. `docs/testing.md`, "Sandboxes" — the steps `bind`, `unbind`, `reset-keys`.

## Commit

`feat(engine): the key editor's page and its edits`

## Pre-flight

- `reset-keys` is born here (the controller's ruling: the three steps that need `edit_keymap` come with it), with
  its checklist line; 06/01 adds no step kind for the keys.
- The design's negative "binding F5 to New folder is refused and F5 still copies" would copy a file in a negative
  case, which the runner fails ("a negative case changed the sandbox"): it ends with the copy question answered
  Cancel. The `bind`/`unbind` steps write `hotkeys.changes` into the data folder, which the runner leaves out of the
  tree since 01/04.
- The final `hotkeys.toml` after this step: negatives 1 (01/04) and 2–4, positives 1–3 (01/04) and 4–5; 06/01 checks
  it and adds no case to it.
- `npx knip` may report `useKeyEditor` unused until 01/07 draws it; knip runs at `pre-push`, not at commit, so the
  step names it in its commit body and 01/07 clears it.
