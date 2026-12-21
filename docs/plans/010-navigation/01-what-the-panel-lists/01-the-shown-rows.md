# 010/01/01 — The shown rows

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** core, engine, modules, control,
e2e, app, ui

A panel's rows become two lists: every row of the listing in the order shown (`all`), and the rows the panel's filter
keeps (`entries`), which is what the cursor, the selection, the counts and every `Target` read. The first filter that
works is "Show hidden files": a setting of the Panels section, on by default, and the command `toggle-hidden` (`⇧⌘.`)
that turns it over, checked in the View menu. The design: [`../00-design.md`](../00-design.md), "Behaviour" (Hidden
files), "What a panel shows", "Commands", "Settings", "The keys", "Dictionary keys", "Risks" (the rows split in two);
decisions 2 to 4; agent's calls 15 and 18.

**After this step** "Show hidden files" off leaves every dot name and every entry macOS marks hidden out of both
panels, their counts and their selection; on, they are back where the sort puts them.

## Consumes

Nothing of 010. As built: `EntryView.hidden` (the dot name or `UF_HIDDEN`, `crates/system/src/local_source.rs`),
`NamePattern::{parse, matches}`, `fold_name`, `Panel` (`crates/engine/src/panels.rs`), `toggle_folders_first` and
`after_setting` (`crates/engine/src/sorting.rs`), `settings::write_computed`, `menu_bar_of`'s `checked` and
`refresh_check` (`crates/engine/src/menus.rs`), `FakeFolderSource::with_hidden`.

## Files

- `crates/core/src/filter.rs` (new), `crates/core/src/lib.rs`, `crates/core/src/panel.rs` (`PanelView.filter`),
  `crates/core/src/settings/{mod,core_settings,schema}.rs`, `crates/core/src/keymap.rs`, `crates/core/src/commands.rs`,
  `crates/core/src/texts.rs`, `crates/core/locales/en.json`, `crates/core/src/command.rs` (its test's literal).
- `crates/engine/src/panels.rs`, `crates/engine/src/panels/shown.rs` (new), `crates/engine/src/panels/shown_tests.rs`
  (new), `crates/engine/src/navigation.rs` (new), `crates/engine/src/navigation/filters.rs` (new),
  `crates/engine/src/state.rs` (`State.navigation`), `crates/engine/src/lib.rs`, `crates/engine/src/engine.rs`
  (`toggle_hidden`, the start), `crates/engine/src/listing.rs` (`prepare_listing` carries the filter),
  `crates/engine/src/settings.rs` (`save_many` calls the hook), `crates/engine/src/menus.rs`,
  `crates/engine/tests/it/{main,filters}.rs` (`filters.rs` new); every literal of `PanelView` in the tests gains
  `filter`.
- `modules/hotkeys/src/presets.rs`.
- `crates/control/src/player/calls.rs`, `crates/control/src/player/calls/tests.rs`, `crates/control/src/tools.rs`
  (`NOT_EXPOSED`).
- `crates/e2e/tests/it/agent/{acts,reads}.rs`, `crates/e2e/tests/it/lines/mod.rs`; the goldens rewritten:
  `fixtures/golden/menu-bar-{classic,mac}.json`, `fixtures/sandboxes/golden/*.json` (the keymap).
- `app/tauri/src/{commands,lib}.rs`, `app/tauri/build.rs`, `app/tauri/capabilities/default.json`,
  `app/tauri/tests/bindings.rs`.
- `app/ui/src/ipc/{bindings.generated,commands,index,index.test}.ts`, `app/ui/src/logic/use-keymap.ts`,
  `app/ui/src/logic/use-keymap.test.tsx`, `app/ui/e2e/sandbox-cases.ts`, the fixtures that build a `PanelView`
  (`app/ui/src/test/fixtures.ts`, `app/ui/e2e/fixtures/{browse,screens,demo}.ts`, the test files that write one).

## Produces

### The core

```rust
// crates/core/src/filter.rs
/// What a panel leaves out: entries whose name the quick text or the mask refuses, and hidden ones while
/// `core.panels.show-hidden` is off. `..` is always shown; folders are always shown under a mask.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelFilter { pub quick: Option<String>, pub mask: Option<(String, NamePattern)>, pub show_hidden: bool }

/// Open: no quick text, no mask, hidden entries shown (written by hand: a derived default would hide them).
impl Default for PanelFilter { fn default() -> Self { Self { quick: None, mask: None, show_hidden: true } } }

impl PanelFilter {
    /// Pure. The parent row: always. Hidden: `entry.hidden && !show_hidden` leaves it out. The quick text: a name
    /// holding it, both through `fold_name`; a text with `*` or `?` is a mask (`NamePattern::parse`, then `matches`), and
    /// one that does not parse keeps nothing but `..`. The mask: `NamePattern::matches` for a file and a link, a folder
    /// always kept. An entry is shown when all three keep it.
    pub fn shows(&self, entry: &EntryView) -> bool;
    /// No quick text, no mask, hidden shown.
    pub fn is_open(&self) -> bool;
    /// The view of it, with `left_out` rows not shown.
    pub fn view(&self, left_out: u32) -> FilterView;
}

/// The filter as the panel's view carries it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FilterView {
    /// The quick filter's text, while one is typed.
    pub quick: Option<String>,
    /// The mask's text, while one filters.
    pub mask: Option<String>,
    /// The rows the filter or the hidden setting leaves out; never `..`.
    pub left_out: u32,
}
```

`lib.rs`: `mod filter; pub use filter::{FilterView, PanelFilter};`. `PanelView` gains, after `stale`:
`pub filter: FilterView` ("What the panel leaves out: the quick text, the mask and how many rows are not shown.").
Wire: `"filter":{"quick":null,"mask":null,"leftOut":0}`.

- **`SHOW_HIDDEN_SETTING: &str = "core.panels.show-hidden"`** (`settings/mod.rs`, exported): "Hidden files and folders
  are listed in both panels (a toggle, on by default)." `core_settings()` adds `panels_toggle(SHOW_HIDDEN_SETTING)`
  right after `FOLDERS_FIRST_SETTING`; its doc comment names it.
- **`KeyCommand::ToggleHidden`**, after `ToggleFoldersFirst`: "Shows or leaves out the hidden files and folders in both
  panels (the setting `core.panels.show-hidden`)." Wire `{"kind":"toggle-hidden"}`.
- **`core_commands()`**, right after `toggle-folders-first`: `CoreCommand { id: "toggle-hidden", command:
  KeyCommand::ToggleHidden, name: COMMAND_TOGGLE_HIDDEN_NAME, description: COMMAND_TOGGLE_HIDDEN_DESCRIPTION, applies:
  Applies::Anywhere, menu: Some(MenuPlace::new(MenuId::View, 3, 0)), context: Vec::new() }`.

| Key (`texts.rs` constant) | Arguments | English |
| --- | --- | --- |
| `core.command.toggle-hidden.name` (`COMMAND_TOGGLE_HIDDEN_NAME`) | — | Show hidden files |
| `core.command.toggle-hidden.description` (`COMMAND_TOGGLE_HIDDEN_DESCRIPTION`) | — | Lists the files and folders whose name starts with a dot or that macOS marks hidden, in both panels, or leaves them out. |
| `core.panels.show-hidden.label` | — | Show hidden files |
| `core.panels.show-hidden.description` | — | Lists the files and folders whose name starts with a dot or that macOS marks hidden. |
| `core.panel.summary.filtered` (`PANEL_SUMMARY_FILTERED`), `.one` / `.other` | `count`, `selected`, `left_out` | {count} item, {selected} selected · {left_out} not shown / {count} items, {selected} selected · {left_out} not shown |
| `core.panel.summary.sized.filtered` (`PANEL_SUMMARY_SIZED_FILTERED`), `.one` / `.other` | `count`, `selected`, `size`, `left_out` | {count} item, {selected} selected, {size} · {left_out} not shown / {count} items, {selected} selected, {size} · {left_out} not shown |
| `core.panel.summary.at-least.filtered` (`PANEL_SUMMARY_AT_LEAST_FILTERED`), `.one` / `.other` | `count`, `selected`, `size`, `left_out` | {count} item, {selected} selected, at least {size} · {left_out} not shown / {count} items, {selected} selected, at least {size} · {left_out} not shown |

### The engine

- **`Panel`** (`panels.rs`) gains `all: Vec<(EntryView, PathBuf)>` (every row of the listing, `..` first, in the order
  shown) and `filter: PanelFilter`; `entries` stays and holds the rows `all` keeps through `filter`, in the same order.
  `Panel::loading` starts with `PanelFilter::default()`.
- **`crates/engine/src/panels/shown.rs`** (`impl Panel`, a child module so the fields stay private):

  ```rust
  /// The same panel with `filter`; its rows (none yet) follow it.
  pub(crate) fn with_filter(self, filter: PanelFilter) -> Self;
  /// The panel's filter.
  pub(crate) fn filter(&self) -> &PanelFilter;
  /// Takes `filter` and shows the rows again (`reshow`); nothing when it is the same.
  pub(crate) fn set_filter(&mut self, filter: PanelFilter);
  /// The rows not shown: `all` less `entries`.
  pub(crate) fn left_out(&self) -> u32;
  /// `entries` made again from `all` through the filter, never reading the disk. Ids stay. A selected row left out
  /// leaves the selection; a cursor on a row left out goes to the next shown row after its place in `all`, else to the
  /// last shown one, else to the first; the window keeps the cursor in view; the status is refreshed (a `Ready` panel).
  fn reshow(&mut self);
  ```
- **Who writes `all`**: `listed` builds the rows into `all`, then `reshow` before the cursor lands (a `land_on` name the
  filter leaves out lands on the first row); `arrange` arranges `all` (the parent row first, then `places`), then
  `reshow`; `failed` clears both. `set_size` and `forget_counting` change the row in `all` and in `entries` alike, by
  id, with no `reshow`. `kept_sizes` and `start_sort`'s counted folders read `all` (a folder left out keeps its size and
  its place in a sort). Every other reader keeps reading `entries`.
- **`refresh_status`** counts `entries` (as now); with `left_out() > 0` it takes the `.filtered` twin of the key it
  chose, with `left_out` as `TextArg::Count`.
- **`view`** sets `filter: self.filter.view(self.left_out())`.
- **`prepare_listing`** (`listing.rs`): a panel made anew (`Panel::loading`, `moved_home`) is
  `.with_order(asked).with_filter(shown.filter().clone())`.
- **`Engine::start`**: each panel is `Panel::loading(..).with_order(..).with_filter(PanelFilter { show_hidden:
  loaded.is_on(SHOW_HIDDEN_SETTING), ..PanelFilter::default() })`.
- **`crates/engine/src/navigation.rs`**: `mod filters; pub(crate) use filters::{after_setting, toggle_hidden};`, and
  the navigation's state (ruling C13), empty until 02/01 gives it its first field:

  ```rust
  /// What the navigation keeps in memory beside the panels: history, recent folders, the picker, the favourites, the
  /// link. A panel's filter is not here: it is the panel's own (`Panel.filter`, ruling C8).
  #[derive(Debug, Default)]
  pub(crate) struct NavigationState {}
  ```

  `State` (`crates/engine/src/state.rs`) gains `pub(crate) navigation: NavigationState`, set by `State::new` to
  `NavigationState::default()`, under `#[expect(dead_code, reason = "read from 02/01 on: the panels' history")]`;
  02/01 removes the `expect`.
- `navigation/filters.rs`:

  ```rust
  /// `Engine::toggle_hidden`: writes the setting turned over (`settings::write_computed`), as
  /// `toggle_folders_first` does; the panels follow in `after_setting`. After shutdown nothing.
  pub(crate) fn toggle_hidden(inner: &Arc<Inner>) -> Result<(), CommandError>;
  /// Under the lock, after `key` took its value: for `core.panels.show-hidden` both panels take it
  /// (`set_filter` with `show_hidden`), left then right, each queued; then `check_availability`. Any other key: nothing.
  pub(crate) fn after_setting(registry: &Registry, state: &mut State, key: &str);
  ```
  `settings::save_many` calls it in its loop, after `refresh_check`, so the settings screen's toggle and the command
  are one value.
- **`Engine::toggle_hidden(&self) -> Result<(), CommandError>`**: "Turns "Show hidden files" over for both panels,
  saved as `update_setting` saves: `SettingsReadOnly` when the file may not be written. Both panels are published, the
  left one first. After shutdown nothing changes."
- **`menus.rs`**: `checked` gains `KeyCommand::ToggleHidden => Some(state.settings.is_on(SHOW_HIDDEN_SETTING))`;
  `refresh_check` sends the bar for `SHOW_HIDDEN_SETTING` too; the doc comments name the new check.

### The keys (`modules/hotkeys/src/presets.rs`)

`row(KeyCommand::ToggleHidden, &[(".", SHIFT_COMMAND)], &[(".", SHIFT_COMMAND)])`, after the row of `OpenPalette`.

### The app and the UI

- `#[tauri::command] pub(crate) fn toggle_hidden(engine: State<'_, Engine>) -> Result<(), Refusal>` (as
  `toggle_folders_first`), in `invoke_handler`, `build.rs` (`"toggle_hidden"`) and `capabilities/default.json`
  (`"allow-toggle-hidden"`). `bindings.rs` lists `FilterView` (after `FieldViewKind` in its order); the file is
  regenerated.
- `COMMANDS.toggleHidden = 'toggle_hidden'`; `export const toggleHidden = (): Promise<void> => call('toggleHidden');`.
- `use-keymap.ts`: `case 'toggle-hidden': return (): Promise<void> => toggleHidden();`, and `'toggle-hidden'` in
  `ONCE_PER_PRESS`. `sandbox-cases.ts`'s `effective`: `'toggle-hidden'` with the commands that return `null`.

### The agent and the runner

- `core_call`: `KeyCommand::ToggleHidden => CoreCall::ToggleHidden`, played as `self.engine.toggle_hidden()` then
  `self.finish(result, &End::Nothing, witness)`. `NOT_EXPOSED` gains `"toggle-hidden"` after `"toggle-folders-first"`
  (in `crates/control/src/tools.rs` and in `crates/e2e/tests/it/agent/reads.rs`, `[&str; 12]`).
- The `panel-changed` line (`crates/e2e/tests/it/lines/mod.rs`) gains, after the sort, ` filter=<quick>|<mask>|<n>`
  only when `view.filter != FilterView::default()`: `quick` and `mask` as given or `-`, `n` the rows left out
  (`filter=-|*.md|3`). Every golden but those that filter stays as it is.

## Tests

`crates/core/src/filter.rs`, negative: `the_parent_row_is_always_shown` (under a quick text, a mask, hidden off),
`a_hidden_entry_is_left_out_while_hidden_is_off`, `a_quick_text_that_is_a_broken_mask_keeps_only_the_parent`
(`*|a|b`), `a_mask_never_leaves_a_folder_out`. Positive: `a_quick_text_keeps_names_holding_it_case_folded`
(`ÄB` keeps `xäbx`), `a_quick_text_with_a_star_is_a_mask`, `the_default_is_open_and_shows_everything`.

`crates/engine/src/panels/shown_tests.rs` (on `Panel` with hidden entries, `show_hidden` off), negative:
`a_filtered_entry_is_never_in_a_target`, `a_selected_entry_the_filter_hides_is_unselected`,
`a_cursor_on_a_row_left_out_goes_to_the_next_shown_row`, `a_land_on_name_left_out_lands_on_the_first_row`.
Positive: `the_counts_are_of_the_shown_rows` (the status is `core.panel.summary.filtered` with `left_out`),
`a_sort_keeps_the_filter`, `a_size_of_a_folder_left_out_is_kept`, `turning_hidden_on_shows_the_rows_in_their_order`.

`crates/engine/tests/it/filters.rs` (new; in `main.rs`), negative: `toggle_hidden_refuses_a_read_only_settings_file`
(`SettingsReadOnly`, nothing saved, no event), `after_shutdown_hidden_is_not_turned_over`. Positive:
`turning_hidden_off_leaves_dot_and_flagged_entries_out` (`.git` and a `with_hidden` entry, both panels, the setting
saved, `SettingChanged` before both `PanelChanged`), `the_setting_from_the_settings_screen_filters_too`
(`update_setting`), `turning_hidden_over_sends_the_menu_with_its_check`, `the_start_reads_the_setting`.

`crates/core/src/{commands,keymap}.rs`, `settings/core_settings.rs`: the lists and places of the existing tests gain
the new id, the wire form `{"kind":"toggle-hidden"}`, the setting in order and in `Panels`.
`modules/hotkeys/src/presets.rs`: the tables of both presets gain `⇧⌘.`.
`crates/control/src/player/calls/tests.rs`: `the_core_calls_play` gains `ToggleHidden`.
`crates/e2e/tests/it/agent/acts.rs`, negative: `toggle_hidden_is_not_exposed` (refused `not-exposed`, `settings.json`
unchanged). `app/tauri/src/commands.rs`: `toggle_hidden_saves_the_setting`. Vitest: `index.test.ts` "sends
toggle_hidden"; `use-keymap.test.tsx` "sends toggle_hidden from the menu's item", "sends nothing for a repeated key
bound to toggle-hidden but still takes the key".

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-module-hotkeys -p commander-control -p
  commander-app`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then without it
- `UPDATE_GOLDEN=1 npm run test:e2e:core`, the diff read (only the keymap's new binding and the menus' new line), then
  `npm run test:e2e:core`
- `npx vitest run src/ipc/index.test.ts src/logic/use-keymap.test.tsx` (in `app/ui`); `npm run test:e2e:ui`; a
  settings screenshot that changes by the new toggle is rewritten (`npm run test:e2e:update --workspace app/ui`) and
  looked at
- `npm run lint`, `npm run knip`

## Docs

- `docs/architecture/README.md`, "The panels": the rows a panel lists and the rows it shows (`all`, `entries`, the
  filter applied under the lock, never reading the disk), `PanelView.filter`, the `.filtered` statuses, the setting
  "Show hidden files"; "Events and commands": `toggle_hidden`. 08/02 reads it again against the code of the whole plan.

## Commit

`feat(engine): the panel shows the rows its filter keeps, and "Show hidden files"`

## Pre-flight

- `NavigationState` and `State.navigation` are born here (ruling C13), empty and under an `expect(dead_code)` that
  02/01 removes; no step after this one makes them again. The panel's filter is `Panel.filter`, never a field of
  `NavigationState` (ruling C8).
- `PanelFilter`'s `Default` is written by hand with `show_hidden: true` (ruling C7): a derived one would hide every dot
  entry of every existing test.
- Every `PanelView` literal of the Rust tests and of the UI's fixtures (`app/ui/src/test/fixtures.ts`,
  `app/ui/e2e/fixtures/*.ts`, `app/ui/e2e/core-mock.ts`) gains `filter`; `tsc` and the compiler find them all.
- The settings screen's screenshot changes by the new toggle only; every other screenshot stays.
