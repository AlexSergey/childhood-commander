# 007/01/04 — The sort remembered, folders mixed

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-12 · **Modules:** core, engine, store, docs

Three settings: "Folders before files" for both panels, and each panel's sort, hidden, read at the start and written
after each `sort_by`. A panel sorted by size takes its folders' new sizes into account when their sizing ends. The
design: [`../00-design.md`](../00-design.md), "Implementation" ("Sizes still being computed", "Settings and the stored
form", "Words"); goal 3; decisions 3, 5 and 8; agent's calls 5 and 6.

## Consumes

01/02: `Sort::stored`, `from_stored`, `Order`. 01/03: `prepare_sort`, `run_sorts`, `spawn_sorts`, `with_order`, `asked`.
The settings as built: `core_settings` (`crates/core/src/settings/core_settings.rs`), `SettingsState`, `write_computed`,
`save_many` (`crates/engine/src/settings.rs`); `end`, `finish_counting`, `cancel_sizing` (`sizes.rs`).

## Files

- `crates/core/src/settings/mod.rs` — `FOLDERS_FIRST_SETTING`, `LEFT_SORT_SETTING`, `RIGHT_SORT_SETTING`,
  `sort_setting`.
- `crates/core/src/settings/core_settings.rs` — the three settings after `core.panels.space-sizes-folder`, in the order
  folders-first, left-sort, right-sort; its tests.
- `crates/core/src/settings/schema.rs` — the tests that list the keys or count the views (`views[9]` is `views[12]`).
- `crates/core/src/lib.rs` — the new names; `crates/core/locales/en.json` — the 22 words of the three settings, from the
  design's "Words" (two labels and two descriptions of the sorts, sixteen options, the toggle's two).
- `crates/engine/src/settings.rs` — `SettingsState::order`; `save_many` spawns what `after_setting` gives.
- `crates/engine/src/sorting.rs` — `sort_by` saves; `after_setting`, `toggle_folders_first`.
- `crates/engine/src/panels.rs` — `ask_folders_first`; `crates/engine/src/engine.rs` — the panels start
  `with_order(loaded.order(panel))`, `Engine::toggle_folders_first`.
- `crates/engine/src/sizes.rs` — the sort at the end of a sizing, a count and a cancel.
- `crates/engine/tests/it/sorting.rs` — the tests below.

## Produces

```rust
// crates/core/src/settings/mod.rs
pub const FOLDERS_FIRST_SETTING: &str = "core.panels.folders-first";
pub const LEFT_SORT_SETTING: &str = "core.panels.left-sort";
pub const RIGHT_SORT_SETTING: &str = "core.panels.right-sort";
/// The hidden setting that remembers `panel`'s sort.
pub fn sort_setting(panel: PanelId) -> &'static str;

// crates/engine/src/settings.rs
impl SettingsState {
    /// `panel`'s order as stored; a value that does not read is the default.
    pub(crate) fn order(&self, panel: PanelId) -> Order;
}

// crates/engine/src/sorting.rs
/// Under the lock, after `key` took its value: the sorts of both panels, left first, when it is "Folders before files".
pub(crate) fn after_setting(state: &mut State, key: &str) -> Vec<SortJob>;
pub(crate) fn toggle_folders_first(inner: &Arc<Inner>) -> Result<(), CommandError>;
```

- `sort_by`, in this order: under the lock `ask_sort`; unlocked, `write_computed(inner, sort_setting(panel), …)` whose
  value is the panel's `asked().sort.stored()` read then (`None` when it is already the setting's value), its error
  dropped; under the lock `prepare_sort` (nothing when the engine was shut down meanwhile); `spawn_sorts`.
- `toggle_folders_first`: `Ok(())` after shutdown, nothing written;
  `write_computed(FOLDERS_FIRST_SETTING, the opposite of the value)`, its error returned; the sorts come from
  `save_many`.
- `save_many`: after `state.settings.apply`, collects `after_setting(&mut state, &key)`; after `send_events`,
  `spawn_sorts`. `after_setting` publishes both panels even when the value did not change, and gives no job
  after shutdown.
- `sizes::end` and `finish_counting`, when the token was not cancelled and the panel's `asked` key is `Size`: the sizes
  and the status are set and a job prepared under the lock, the panel **not** queued; unlocked, `run_sorts` on this
  worker publishes it. Any other sort: as today.
- `sizes::cancel_sizing` (the command): after its publish, `spawn_sorts` of one job when the key is `Size` and something
  was cancelled. `cancel_sizings` (called when the rows are about to be replaced) sorts nothing.

## Tests

`crates/core/src/settings/core_settings.rs`, negative: `the_remembered_sorts_are_not_shown`. Positive:
`the_core_declares_its_settings_in_order` (twelve), `folders_first_is_a_shown_toggle_in_panels_on_by_default`,
`every_stored_sort_is_an_option` (both keys, the eight forms, default `name-ascending`).

`crates/engine/src/settings.rs`, negative: `a_damaged_stored_sort_is_by_name_and_kept_in_the_file` (`"kind-up"`; another
setting saved: the file still holds it).

`crates/engine/tests/it/sorting.rs`, negative:

- `a_read_only_file_still_sorts_and_saves_nothing`
- `a_failed_save_still_sorts`
- `two_quick_presses_save_the_last_order` (Size twice without waiting: the last of `store.saved()` is `size-ascending`)
- `turning_folders_first_over_is_refused_on_a_read_only_file`
- `rows_stay_while_a_folder_is_sized` (by size, a held source: the `Counting` view has the rows where they were)

Positive:

- `each_panel_starts_in_its_stored_order`
- `a_sort_is_saved_for_its_own_panel` (`store.saved()`)
- `the_setting_comes_before_the_panel` (`SettingChanged`, then the `PanelChanged`)
- `folders_first_off_mixes_both_panels_left_then_right`
- `a_sizings_end_puts_the_folder_in_its_place` (one `PanelChanged` at the end, the cursor on its entry)
- `cancelling_a_sizing_orders_the_folders_already_sized`

## Pre-flight

- **Saves cannot end out of order**: `write_computed` holds `settings_updates` from reading `asked` to the save, so each
  save writes the order asked at that moment and the last save the last one; a press whose value an earlier save
  already wrote writes nothing.
- **Lock order**: `settings_updates`, then the state, as today. `sort_by` lets the state go before it saves; sorts run
  on the caller's thread (no worker started) take the state only, so `save_many` may call them.
- **The end of a sizing against a press**: the later number wins and its job was prepared with the sizes already stored,
  so dropping the sizing's own sort loses nothing. A new listing clears the number and the sizes go with the rows. The
  token is dropped before the sort runs, as `end` does today.
- **A stored value is refused twice**: the schema's options are the eight forms, so an unknown one is already the
  default when `order` reads it; `from_stored` failing there is the default too.

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-store`
- `cargo nextest run -p commander-app`
- `npm run test:e2e:core` (no golden changes)
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`

## Docs

`docs/architecture/README.md`: "The panels" (sizes computed while sorted by size), "The app's data folder and settings"
(the three keys, what a damaged, older or newer value becomes, the silent save).

## Commit

`feat(engine): each panel's sort survives a restart; folders may mix with files`
