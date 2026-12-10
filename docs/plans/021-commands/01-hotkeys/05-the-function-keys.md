# 021/01/05 — The function keys

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, macos, testing, app,
ui, e2e, docs

The third port, `KeyboardSettings`: whether the system's "Use F1, F2, etc. keys as standard function keys" is on.
`commander-macos` reads it through `NSUserDefaults` (one more feature of `objc2-foundation`), `commander-testing`
fakes it. The engine reads it when it starts and when the app becomes active (`app_activated`, sending
`FunctionKeysChanged` when it differs), the snapshot carries it, and when the keys go to the Mac's media controls
while the classic preset binds a function key, the user is told once, as a view of the hotkeys module, at `hello`.
The design: [`../00-design.md`](../00-design.md), "Implementation", "The core: keys" (`keyboard.rs`,
`FunctionKeys`), "The engine" ("The function keys"), "The adapters" (`MacKeyboard`, the fakes), "The shell"
("Activation", "Composition"), "Dictionary keys"; decision 4; agent's call 16.

## Consumes

01/02: `FunctionKeys`, `KeyChord::is_function_key`, `Keymaps::notice_setting`. 01/03: `State.keys`,
`Registry::keymaps`, `snapshot_of`, `SettingsState::value`. 01/04: `HotkeysModule` (the notice setting
`hotkeys.function-keys-notice`). As built: `crates/engine/src/engine.rs` (`Ports`, `Engine::{start, hello}`),
`state.rs` (`view_ids`, `views`, `queue`), `settings.rs` (`update`'s save path), `Event::ModuleShows { view, module,
content }`, `ModuleView`, `ViewBody::Text { text }`; `crates/macos/src/ffi.rs` (the one `unsafe` module),
`crates/macos/Cargo.toml`, the workspace's `objc2-foundation` features; `app/tauri/src/compose.rs` (`Host`,
`Host::system`, `test_host`, `compose`), `app/tauri/src/lib.rs` (`run`); every `Ports { … }`:
`crates/engine/src/testing.rs`, `crates/engine/tests/support/mod.rs`, `crates/e2e/tests/support/mod.rs`,
`crates/e2e/tests/browse.rs`; the sandbox runner's `Host { … }` (`crates/e2e/tests/sandboxes/run.rs`).

## Files

- `crates/core/src/keyboard.rs` (new) — `KeyboardSettings`; `crates/core/src/lib.rs` — `mod keyboard;`, `pub use`.
- `crates/core/src/command.rs` — `Snapshot.function_keys`; `crates/core/src/event.rs` — `FunctionKeysChanged`.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — `KEYS_FUNCTION_KEYS_TITLE`, `KEYS_FUNCTION_KEYS_TEXT`.
- `crates/engine/src/engine.rs` — `Ports.keyboard`; `Engine::app_activated`; `hello` shows the notice.
- `crates/engine/src/keys.rs` — `function_keys_notice`; `crates/engine/src/state.rs` — `State.function_keys`.
- `crates/engine/src/settings.rs` — `pub(crate) fn write(inner, key, value)`: the save-then-apply path of `update`
  without its refusal of a structured key or a hidden one, for the engine's own writes (this step's notice, 01/06's
  changes).
- `crates/testing/src/fake_keyboard.rs` (new) — `FixedKeyboard`; `crates/testing/src/lib.rs` — `pub use`.
- `crates/macos/src/keyboard.rs` (new) — `MacKeyboard`; `crates/macos/src/ffi.rs` — `global_bool`;
  `crates/macos/src/lib.rs` — `pub use keyboard::MacKeyboard`.
- `Cargo.toml` (workspace) — `objc2-foundation` gains the feature `NSUserDefaults`; `docs/dependencies.md` — its row.
- Every `Ports { … }` above gains `keyboard: Arc::new(FixedKeyboard::new(FunctionKeys::Standard))`.
- `app/tauri/src/compose.rs` — `Host.keyboard`; `Host::system()` gives `MacKeyboard`; `test_host()` gives
  `FixedKeyboard` (Standard); `compose` passes it to `Ports`. `crates/e2e/tests/sandboxes/run.rs` — the same in its
  `Host`.
- `app/tauri/src/lib.rs` — `.on_window_event`: `WindowEvent::Focused(true)` → `engine.app_activated()`.
- `app/tauri/tests/bindings.rs` — `listed::<FunctionKeys>` before `listed::<Snapshot>`; regenerated bindings.
- `app/ui/src/state/reduce.ts` — `case 'function-keys-changed'`; its tests.
- Every TypeScript `Snapshot` fixture gains `functionKeys: 'standard'`: `app/ui/src/test/fixtures.ts`,
  `app/ui/e2e/fixtures/browse.ts` (`browseSnapshot`), `app/ui/e2e/sandbox-cases.ts` (`caseSnapshot`), and any other
  the type check finds.

## Produces

```rust
// crates/core/src/keyboard.rs (new)
/// The system's keyboard preferences; `commander-macos` reads them, `commander-testing` fakes them.
pub trait KeyboardSettings: Send + Sync {
    /// Read now: the global preference "Use F1, F2, etc. keys as standard function keys".
    fn function_keys(&self) -> FunctionKeys;
}

// crates/core/src/command.rs
pub struct Snapshot { /* … as today, then: */ pub function_keys: FunctionKeys }   // "functionKeys":"standard"
// crates/core/src/event.rs
pub enum Event { /* … */
    /// The function-key preference changed (read on activation).
    #[serde(rename_all = "camelCase")]
    FunctionKeysChanged { function_keys: FunctionKeys },  // {"type":"function-keys-changed","functionKeys":"media"}
}

// crates/engine/src/engine.rs
pub struct Ports { pub zones, pub clock, pub operations, pub settings,
    /// The system's keyboard preferences.
    pub keyboard: Arc<dyn KeyboardSettings> }
impl Engine {
    /// The app became active: reads the function-key preference again; `FunctionKeysChanged` when it differs.
    pub fn app_activated(&self);
}

// crates/engine/src/keys.rs
/// At `hello`: when `function_keys` is `Media`, a provider owns the keymap, the merged keymap binds a function key
/// and the provider's notice setting is off, queues `ModuleShows` of the provider (a new view id from
/// `State.view_ids`, kept in `State.views`; title `core.keys.function-keys.title`, body `ViewBody::Text` of
/// `core.keys.function-keys.text`) and returns the notice setting's key to set to `Toggle(true)` after the lock.
pub(crate) fn function_keys_notice(registry: &Registry, state: &mut State) -> Option<String>;

// crates/testing/src/fake_keyboard.rs (new)
/// A keyboard preference the test sets.
#[derive(Debug)]
pub struct FixedKeyboard { /* Mutex<FunctionKeys> */ }
impl FixedKeyboard { pub fn new(keys: FunctionKeys) -> Self; pub fn set(&self, keys: FunctionKeys); }
impl KeyboardSettings for FixedKeyboard {}

// crates/macos/src/keyboard.rs (new)
/// `NSUserDefaults.standardUserDefaults` `boolForKey: "com.apple.keyboard.fnState"` (found in the global domain):
/// true → `Standard`, false or absent → `Media`.
#[derive(Debug, Default)]
pub struct MacKeyboard;
impl KeyboardSettings for MacKeyboard {}

// crates/macos/src/ffi.rs
/// The boolean of the user's defaults at `key` (the app's domain, then the global one); false when absent.
pub(crate) fn global_bool(key: &str) -> bool;
```

- **`hello`** reads nothing new: `State.function_keys` is read in `Engine::start` (`ports.keyboard.function_keys()`).
  After the snapshot is built (it shows the state before the notice), `hello` calls `function_keys_notice` under the
  lock; when it returns a key, it drops the lock, writes `Toggle(true)` through `settings::write` (a failed save is
  ignored: the notice shows again next start), then sends the events. A second `hello` shows nothing (the setting is
  on).
- **`app_activated`**: reads the port outside the lock, stores and queues `FunctionKeysChanged` when it differs,
  sends the events; never fails (a poisoned lock is ignored, as `send_events` does).
- **`ffi`**: `NSUserDefaults::standardUserDefaults()` and `boolForKey(&NSString::from_str(key))`; a call the binding
  marks `unsafe` gets its own block with a `// SAFETY:` comment. The value is read each time it is asked.
- **The UI**: the store keeps `functionKeys` in the snapshot and replaces it on `function-keys-changed`; 01/07 shows
  it in the key editor through the core's notice; nothing else reads it.

**Dictionary keys**: `core.keys.function-keys.title` The function keys control the Mac; `core.keys.function-keys.text`
F1–F12 now change the brightness, the sound and more. Hold fn with them, turn on “Use F1, F2, etc. keys as standard
function keys” in the system's Keyboard settings, or use the ⌘ keys.

## Tests

- `crates/engine/tests/keymap.rs` (or a new `crates/engine/tests/function_keys.rs`): negative
  `standard_keys_show_no_notice`, `media_keys_without_a_function_key_bound_show_no_notice` (a provider whose preset
  binds none), `the_notice_is_shown_once` (a second `hello` shows nothing; the setting is on in the store),
  `app_activated_with_the_same_preference_sends_nothing`; positive `media_keys_show_the_notice_at_hello` (the
  `ModuleShows` of the provider with the two texts), `app_activated_sends_the_new_preference` (`FixedKeyboard::set`
  then `app_activated` → `FunctionKeysChanged { Media }`; the snapshot follows), `the_snapshot_carries_the_preference`.
- `crates/testing/src/fake_keyboard.rs`: positive `set_changes_what_is_read`.
- `crates/macos/src/keyboard.rs`: positive `reading_the_preference_gives_one_of_the_two` (reads the real defaults,
  asserts nothing about which; never writes).
- `crates/core/src/event.rs`: positive `function_keys_changed_is_tagged`.
- `app/ui/src/state/reduce.test.ts`: positive `function-keys-changed replaces the preference`.

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-testing -p commander-macos -p commander-app`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then `cargo nextest run -p commander-app`
- `npm run test:e2e:core` (no golden changes: the runner's keyboard is `Standard`)
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`, `npm run check:deny`,
  `npm run check:locks`
- `npx vitest run src/state` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`; `npm run test:e2e:ui`
- By hand (reported to the controller for the plan's conclusions): with the system setting off, a fresh data folder
  shows the notice once; turning it on while the app runs and coming back to the app sends `function-keys-changed`.

## Docs

`docs/dependencies.md` — `objc2-foundation`'s features add `NSUserDefaults` (the function-key preference).
`docs/architecture/README.md` — the port `KeyboardSettings` among the ports; "The keymap" — the function-key
preference and its one-time notice.

## Commit

`feat(macos): read the function-key preference and explain it once`
