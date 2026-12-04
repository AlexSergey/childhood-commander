# 002/02/02 — Registry and event bus

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** engine

The new crate `commander-engine` with its first two parts: the registry that takes modules and checks them, and the
bus every event goes up through. The design: [`../00-design.md`](../00-design.md), "A module", "Events and commands".

## Consumes

Plan 01: `Module`, `ModuleDescriptor`, `ModuleId`, `ActionId`, `ActionView`, `KeyBinding`, `KeyCommand`,
`default_keymap`, `Dictionary`, `DictionaryError`, `Event`.

## Files

- `crates/engine/Cargo.toml` — `commander-engine`, description "The engine of Childhood Commander: modules, the event
  bus, the panels' model, one operation at a time."; `edition`, `rust-version`, `license`, `publish` and `version`
  from the workspace; `[lints] workspace = true`; dependencies `commander-core` (path), `thiserror`; dev-dependency
  `commander-testing` (path). It falls under `crates/*`: the root `Cargo.toml` does not change.
- `crates/engine/src/lib.rs` — `#![forbid(unsafe_code)]`, the crate doc, `pub use` of the API.
- `crates/engine/src/registry.rs` — `Registry`, `RegistryError`.
- `crates/engine/src/bus.rs` — `EventBus`.
- `crates/engine/src/testing.rs` — `#[cfg(test)]`: `TestModule`, a module a test builds from a descriptor and a
  closure. Unit tests only: a `#[cfg(test)]` module of `src/` does not exist for the crate's `tests/*.rs` (those get
  their own helpers in `tests/support/mod.rs`, step 04).
- **Debug**: the workspace lints `missing_debug_implementations` under `-D warnings`; a public type holding a trait
  object gets a hand-written `Debug` (`f.debug_struct(..).finish_non_exhaustive()`), never an `#[allow]`. Here:
  `Registry` (it holds `Box<dyn Module>`) and `EventBus`.

## Produces

```rust
/// The modules of the app, checked as they are registered; a refused module leaves the registry as it was.
#[derive(Default)]
pub struct Registry { .. }
impl Registry {
    pub fn new() -> Self;
    /// Refuses a second module of one id, a dictionary that does not parse inside the module's namespace, a
    /// dictionary missing a key the descriptor requires (`required_keys`), and a default key already bound.
    pub fn register(&mut self, module: Box<dyn Module>) -> Result<(), RegistryError>;
    pub fn modules(&self) -> impl Iterator<Item = &dyn Module>;                // in registration order
    pub fn module(&self, id: &ModuleId) -> Option<&dyn Module>;
    pub fn action(&self, id: &ActionId) -> Option<(&dyn Module, &ActionDescriptor)>;
    /// `default_keymap()` followed by every action's default key, in registration order.
    pub fn keymap(&self) -> Vec<KeyBinding>;
    pub fn actions(&self) -> Vec<ActionView>;
    /// The modules' English dictionaries merged (plan 04 adds the core's and the translations).
    pub fn english(&self) -> &Dictionary;
}
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum RegistryError {
    DuplicateModule { id: String },
    Dictionary { module: String, error: DictionaryError },
    MissingText { module: String, key: String },
    KeyTaken { module: String, key: String },
}

/// Fans every event out to every live subscriber; never blocks, drops subscribers whose receiver is gone.
#[derive(Default)]
pub struct EventBus { .. }                         // Mutex<Vec<Sender<Event>>>
impl EventBus {
    pub fn subscribe(&self) -> Receiver<Event>;
    pub fn publish(&self, event: &Event);
}
```

## Tests

- Negative: `refuses_a_second_module_with_the_same_id`, `refuses_a_dictionary_key_outside_the_module_namespace`,
  `refuses_a_dictionary_that_is_not_flat_json`, `refuses_a_module_missing_an_action_name`,
  `refuses_a_default_key_bound_by_the_core` (an action on `Enter`), `refuses_a_default_key_bound_by_another_module`,
  `a_refused_module_leaves_the_registry_unchanged`, `a_dropped_subscriber_does_not_stop_the_others`.
- Positive: `lists_modules_in_registration_order`, `finds_an_action_by_id`,
  `the_keymap_adds_module_keys_after_the_defaults`, `merges_the_dictionaries_of_two_modules`,
  `every_subscriber_receives_every_event_in_order`.

## Checks

- `cargo nextest run -p commander-engine`
- `cargo clippy --workspace --all-targets -- -D warnings`, `npm run check:crate-deps`, `npm run check:machete`

## Docs

- [`../../../architecture/README.md`](../../../architecture/README.md), "Crates": `commander-engine` is "built".
- [`../../../dependencies.md`](../../../dependencies.md): `thiserror` used by engine too.

## Commit

`feat(engine): the module registry and the event bus`

## Notes from the implementation

- `Registry::register` checks everything before it changes anything, so a refused module leaves the registry as it was.
  The bus drops dead senders on publish and tolerates a poisoned lock.
- `RegistryError::KeyTaken` names the chord's key without its modifiers. Step 04/02 made `Registry::new` fallible (it
  starts with the core's English dictionary) and moved the text checks to the core.
