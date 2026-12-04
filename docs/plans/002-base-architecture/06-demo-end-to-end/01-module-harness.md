# 002/06/01 — The module harness

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** testing

What every module's tests run on, in `commander-testing`: run an action on a fixture tree and collect its outcomes,
and assert the module contract — texts complete, keys in its namespace, actions described. The design:
[`../00-design.md`](../00-design.md), "The module kit".

## Consumes

Plan 01: `Module`, `ModuleDescriptor`, `ModuleContext`, `ModuleSettings`, `Target`, `EntryRef`, `Location`, `ZoneId`,
`EntryId`, `Outcome`, `SourceError`, `Dictionary`, `Locale`, `CancelToken`; plan 02/01: `FakeFolderSource`, `FakeClock`;
plan 03/03: `SettingsSchema` (a module's defaults); plan 04/01: `core_keys`, `shipped_locales`; plan 04/02:
`ModuleDescriptor::check_texts`, `TextProblem`.

## Files

- `crates/testing/src/harness.rs` — `ModuleHarness`, `HarnessRun`, `ContractProblem`.
- `crates/testing/src/lib.rs` — `pub use`; the crate doc names the harness.
- **Debug**: the workspace lints `missing_debug_implementations` under `-D warnings`; a public type holding a trait
  object gets a hand-written `Debug` (`f.debug_struct(..).finish_non_exhaustive()`), never an `#[allow]`. Here:
  `ModuleHarness`.

`check_module` does not re-implement the text rules: it calls the core's `ModuleDescriptor::check_texts(
&shipped_locales())` (step 04/02, the same function `Registry::register` calls) and maps each `TextProblem` to a
`ContractProblem::Texts`; the harness adds only its own extras (`UnusedText`, `NoActions`, outcome texts).

## Produces

```rust
/// A module on a fake folder source: the panel shows `folder`, the cursor and the selection are given by name.
pub struct ModuleHarness<'m> { .. }
impl<'m> ModuleHarness<'m> {
    pub fn new(module: &'m dyn Module, source: FakeFolderSource, folder: &Path) -> Self;
    pub fn cursor(self, name: &str) -> Self;                     // an entry of `folder`
    pub fn select(self, names: &[&str]) -> Self;
    pub fn setting(self, key: &str, value: SettingValue) -> Self;   // over the descriptors' defaults
    pub fn clock(self, secs: u64) -> Self;
    /// Builds the `Target` the engine would (ids in listing order, the folder's entries listed through the source),
    /// runs the action, returns what it produced. A cursor or selected name not in the folder, an unknown action or a
    /// folder the source cannot list is a `HarnessError`: library code, so no panic.
    pub fn run(&self, action: &str) -> Result<HarnessRun, HarnessError>;
}
#[derive(Debug, thiserror::Error)]
pub enum HarnessError { NoSuchEntry { name: String }, UnknownAction { action: String }, Source(SourceError) }
pub struct HarnessRun { pub outcomes: Vec<Outcome>, pub result: Result<(), ModuleError> }
impl HarnessRun {
    /// A stable plain-text report of the outcomes (views with their texts' keys and arguments), for golden tests.
    pub fn report(&self) -> String;
}

/// Checks the contract a module must keep; empty when it does.
pub fn check_module(module: &dyn Module) -> Vec<ContractProblem>;
#[derive(Debug, PartialEq, Eq)]
pub enum ContractProblem {
    Texts(TextProblem),                             // from `check_texts`: dictionary, missing key, translation, locale
    UnusedText { key: String },                     // an English key the descriptor does not require
    NoActions,
    TextOfOtherModule { key: String },              // a shown or failed text outside the namespace and not a core key
}
/// The outcomes' texts all lie in the module's namespace or are core keys.
pub fn check_outcome_texts(module: &dyn Module, run: &HarnessRun) -> Vec<ContractProblem>;
```

## Tests

On a test module defined in the file's tests:

- Negative: `reports_a_missing_action_name`, `reports_an_unused_english_key`,
  `reports_a_dictionary_outside_the_namespace`, `reports_a_module_without_actions`,
  `reports_a_shown_text_of_another_module`, `a_cursor_name_not_in_the_folder_is_an_error`,
  `an_unknown_action_is_an_error`.
- Positive: `a_complete_module_has_no_problems`, `runs_an_action_on_the_cursor_entry`,
  `passes_the_selection_in_listing_order`, `a_setting_overrides_its_default`, `the_report_is_stable`.

## Checks

- `cargo nextest run -p commander-testing`
- `cargo clippy --workspace --all-targets -- -D warnings`, `npm run check:crate-deps`

## Docs

- [`../../../testing.md`](../../../testing.md), "Where things live": the module harness.

## Commit

`feat(testing): the module harness and the module contract check`

## Notes from the implementation

- The review found the harness allowing core keys the engine refuses. Ruled: one rule in the core (`is_own_text`,
  `foreign_texts`, `is_inside` in `module_texts.rs`), called by the engine and the harness; `run` refuses what the
  engine would, `run_unchecked` shows it.
- Step 06/02 added `cancelled()` and `listing_fails(SourceError)`, so every module test goes through `run`.
- The final review added the operations to the shared rule: `run` applies the core's `check_listed` to every
  `Outcome::Request` against the harness's own target, and refuses an action whose `Applies` the cursor and selection do
  not meet (`HarnessError::NotApplicable`).
