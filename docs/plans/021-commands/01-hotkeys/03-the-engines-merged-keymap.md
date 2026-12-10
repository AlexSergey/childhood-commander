# 021/01/03 — The engine's merged keymap

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** engine, core, app, ui, docs

The keymap moves from the registry into the engine's state. The registry admits at most one module that owns the
keymap (`ProvidedTwice`) and no longer refuses a taken default key (`KeyTaken` goes: a taken default key is simply
not used). The engine merges the chosen preset (or `default_keymap()` without a provider), the user's changes and the
free default keys with `merge_keymap` when it starts and whenever the preset or the changes setting changes, keeps it
in `State.keys`, gives it in the snapshot (the actions' keys come from it) and sends `KeymapChanged`. No module
provides a keymap yet, so the keymap the user sees is the one of today and no golden changes. The design:
[`../00-design.md`](../00-design.md), "Implementation", "The engine" (the registry, the merged keymap), "The core:
settings, the descriptor, questions, the snapshot and the events" (`event.rs`); agent's calls 3 and 20.

## Consumes

01/01: `SettingValue::Structured`, `ModuleSettings::structured`, `Structured::value`. 01/02: `KeyContext`,
`KeyChange`, `Keymaps`, `Preset::bindings`, `MergedKeymap`, `merge_keymap`, `core_commands`, `CoreCommand::described`,
`Described`, `ModuleDescriptor::keymaps`. As built: `crates/engine/src/registry.rs` (`Registry::{register, keymap,
actions, action, modules}`, `RegistryError::KeyTaken` and its four tests), `engine.rs` (`snapshot`, `hello`,
`snapshot_of`, `Engine::start`), `state.rs` (`State::new`, `queue`), `settings.rs` (`SettingsState::{apply,
module}`, `update`), `crates/engine/src/testing.rs` (`TestModule`, `descriptor`, `with_keys`), the UI's
`state/reduce.ts`.

## Files

- `crates/engine/src/registry.rs` — `KeyTaken` and its check go; `ProvidedTwice`; `keymaps`, `described`,
  `default_keys`, `knows`; `actions` takes the keymap; tests rewritten (below).
- `crates/engine/src/keys.rs` (new) — `Keys`, `merged_keymap`, `refresh_keys`; tests.
- `crates/engine/src/state.rs` — `State.keys: Keys`; `State::new` takes it.
- `crates/engine/src/engine.rs` — `Engine::start` computes the keys after loading the settings; `snapshot`, `hello`
  and `snapshot_of` take the keymap from `State.keys` and the actions from `registry.actions(&keymap)`.
- `crates/engine/src/settings.rs` — `update` calls `keys::refresh_keys` after `apply`, under the same lock.
- `crates/engine/src/lib.rs` — `mod keys;`; `RegistryError` exported as before.
- `crates/engine/src/testing.rs` — `keymap_provider(id, presets)`: a test descriptor owning a keymap (three
  settings `<id>.preset` choice, `<id>.changes` hidden structured, `<id>.notice` hidden toggle).
- `crates/engine/tests/keymap.rs` (new) — the integration tests below; `crates/engine/tests/support/mod.rs` gains
  `engine_with_modules_and_settings` if the existing helpers do not cover a stored preset.
- `crates/core/src/event.rs` — `Event::KeymapChanged`; test.
- `app/tauri/tests/bindings.rs` — no new type (`Event` changes in place); the file is regenerated.
- `app/ui/src/ipc/bindings.generated.ts` — regenerated.
- `app/ui/src/state/reduce.ts` — `case 'keymap-changed'`; `app/ui/src/state/reduce.test.ts` — its tests.

## Produces

```rust
// crates/engine/src/registry.rs
pub enum RegistryError {
    DuplicateModule { id: String },
    /// A second module owns what only one may own: `what` is `keymaps` (plan 04 adds `user-commands`).
    #[error("`{module}` provides the {what}, which another module already provides")]
    ProvidedTwice { what: &'static str, module: String },
    CoreDictionary(DictionaryError),
    Texts { module: String, problems: Vec<TextProblem> },
}
impl Registry {
    /// Refuses a second module of one id, texts with problems, a second keymap provider.
    pub fn register(&mut self, module: Box<dyn Module>) -> Result<(), RegistryError>;
    /// The module that owns the keymap and its provision.
    pub fn keymaps(&self) -> Option<(&ModuleId, &Keymaps)>;
    /// The core's commands (`core_commands`, described), then every action in registration order (title
    /// `<module>.action.<name>.name`, description `.description`, its `applies`): the key editor's order.
    pub fn described(&self) -> Vec<Described>;
    /// Every action's `RunAction` with its default keys, in registration order.
    pub fn default_keys(&self) -> Vec<(KeyCommand, Vec<KeyChord>)>;
    /// Whether a command exists: every core command, an action a module declares; `RunUserCommand` is false
    /// (plan 04 asks the user commands).
    pub fn knows(&self, command: &KeyCommand) -> bool;
    /// Every action, as the action bar shows it; `keys` = every chord `keymap` binds to its `RunAction`, in order.
    pub fn actions(&self, keymap: &[KeyBinding]) -> Vec<ActionView>;
}
// `Registry::keymap()` goes; its one caller is the engine.

// crates/engine/src/keys.rs (new)
/// The keymap in use; design: `Keys { merged, editor }` — the editor's page is computed on demand (01/06), so only
/// the merge is kept.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Keys { pub(crate) merged: MergedKeymap }

/// The merge of today: base = the provider's preset named by its preset setting (a value that is no preset id
/// falls back to the first preset) at `KeyContext::Panels`, or `default_keymap()` without a provider; changes = the
/// changes setting's `KeyChange`s of `Panels` (a value that does not parse is no change: the schema has already
/// replaced it by its default); defaults = `registry.default_keys()`; known = `registry.knows`.
pub(crate) fn merged_keymap(registry: &Registry, settings: &SettingsState) -> MergedKeymap;

/// After a setting changed: when `key` is the provider's preset or changes setting, merges again and, when the
/// bindings differ, stores them and queues `KeymapChanged` with `registry.actions` of the new keymap.
pub(crate) fn refresh_keys(registry: &Registry, state: &mut State, key: &str);

// crates/core/src/event.rs
pub enum Event { /* … as today, then: */
    /// The keymap or the actions' keys changed (a preset, a change). Plan 02 adds `menu: MenuBar`.
    #[serde(rename_all = "camelCase")]
    KeymapChanged { keymap: Vec<KeyBinding>, actions: Vec<ActionView> },   // {"type":"keymap-changed",…}
}
```

- **`SettingsState`** gains `pub(crate) fn value(&self, key: &str) -> Option<&SettingValue>` (the resolved value) for
  `merged_keymap`; nothing else of the settings changes.
- **The snapshot**: `snapshot_of(state: &State, actions: Vec<ActionView>) -> Snapshot` with `keymap:
  state.keys.merged.bindings.clone()`; `snapshot` and `hello` call `registry.actions(&state.keys.merged.bindings)`
  under the lock.
- **The UI**: `reduce` on `keymap-changed` replaces `snapshot.keymap` and `snapshot.actions` (`withSnapshot`); an event
  before the snapshot is ignored, as every event.

## Tests

- `crates/engine/src/registry.rs` — the four `KeyTaken` tests and `a_refused_module_leaves_the_registry_unchanged`
  are rewritten. Negative: `refuses_a_second_keymap_provider` (`ProvidedTwice { what: "keymaps", module: "second" }`),
  `a_refused_module_leaves_the_registry_unchanged` (now refused for its texts), `knows_no_undeclared_action`,
  `knows_no_user_command`. Positive: `a_default_key_bound_by_the_core_is_accepted` (`demo.peek` on `Enter` registers),
  `described_lists_the_core_commands_then_the_actions`, `default_keys_follow_the_registration_order`,
  `actions_take_their_keys_from_the_given_keymap`.
- `crates/engine/src/keys.rs` — negative `a_preset_value_that_is_no_preset_falls_back_to_the_first`,
  `a_default_key_taken_by_the_core_is_not_used` (`Enter` stays `open`), `another_setting_changes_nothing`
  (`refresh_keys` with `core.ui.theme`: no event); positive `without_a_provider_the_keymap_is_the_default_and_the_keys`
  (equal to today's: `default_keymap()` then every action's default keys), `the_chosen_preset_is_the_base`,
  `stored_changes_apply_over_the_preset`.
- `crates/engine/tests/keymap.rs` — negative `an_update_of_another_setting_sends_no_keymap_changed`; positive
  `a_preset_change_sends_keymap_changed_and_the_snapshot_follows` (a provider with presets `one` (F3 → open-settings)
  and `two` (F4 → open-settings); `update_setting(<id>.preset, "two")` → `KeymapChanged` whose keymap binds F4; the
  next `snapshot().keymap` equals it), `the_actions_keys_follow_the_merged_keymap`.
- `crates/core/src/event.rs` — positive `keymap_changed_is_tagged_with_its_fields`.
- `app/ui/src/state/reduce.test.ts` — negative `keymap-changed before the snapshot changes nothing`; positive
  `keymap-changed replaces the keymap and the actions`.

## Checks

- `cargo nextest run -p commander-core -p commander-engine`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then `cargo nextest run -p commander-app`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src/state` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`
- `npm run test:e2e:core` passes with no golden rewritten (the keymap is unchanged without a provider)

## Docs

`docs/architecture/README.md`, "The keymap": the engine merges the keymap (the owner module's preset, the user's
changes, the free default keys) and sends `KeymapChanged`; "Events and commands": the new event.
`docs/architecture/modules.md`, "Registering": a default key already bound is not used (no refusal); one module owns
the keymap.

## Commit

`feat(engine): the merged keymap in the engine's state`
