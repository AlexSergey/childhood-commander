# 010/01/02 — The filters

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** core, engine, modules, control,
e2e, app, ui

The two filters of a panel: the quick filter, a text typed in a bar over the panel (`⌘F`), cleared when the panel
leaves the folder or by `Escape`; and the mask filter, asked in a dialog of the engine's own, which stays on the panel
from folder to folder until cleared and never hides a folder. "Clear the filters" ends both. The design:
[`../00-design.md`](../00-design.md), "Behaviour" (Filters), "What a panel shows", "Commands", "The engine"
(`filter`, `filter_by_mask`), "The UI", "The keys", "Dictionary keys"; decision 13; agent's calls 1 to 3 and 15.

**After this step** `⌘F` opens the bar of the active panel with the focus in its field; what is typed filters the
rows at once; "Filter by mask…" (View menu, the palette) asks a mask and shows only the files it matches, with every
folder; the status line and the bar say how many rows are not shown.

## Consumes

- 01/01: `PanelFilter` (all of it), `FilterView`, `Panel::{with_filter, filter, set_filter, left_out, reshow}`,
  `crates/engine/src/navigation.rs` and `navigation/filters.rs`, the `.filtered` statuses, `View 3, 0`.
- As built: `MASK_FIELD`, `mask_proposal`, `TextRule::Pattern`, `FIELD_MASK_LABEL`, `FIELD_MASK_HINT`,
  `RecentLists::remember_mask`, `Ports.recent`, the mask dialog's flow (`crates/engine/src/masks.rs`,
  `Engine::answer_as`'s `Asker::Mask` arm), `Pending::own`, `Engine::change_panel`, the kit's slot form (`zoneTabs`).

## Files

- `crates/core/src/filter.rs`, `crates/core/src/lib.rs`, `crates/core/src/keymap.rs`, `crates/core/src/commands.rs`,
  `crates/core/src/texts.rs`, `crates/core/locales/en.json`.
- `crates/engine/src/navigation/filters.rs`, `crates/engine/src/navigation.rs`, `crates/engine/src/panels.rs`
  (`arrive`), `crates/engine/src/panels/shown.rs` (`filter_for`), `crates/engine/src/listing.rs`,
  `crates/engine/src/questions.rs`, `crates/engine/src/engine.rs`, `crates/engine/tests/it/filters.rs`.
- `modules/hotkeys/src/presets.rs`.
- `crates/control/src/player/calls.rs`, `crates/control/src/player/calls/tests.rs`.
- `fixtures/golden/menu-bar-{classic,mac}.json`, `fixtures/sandboxes/golden/*.json` rewritten.
- `app/tauri/src/{commands,lib}.rs`, `app/tauri/build.rs`, `app/tauri/capabilities/default.json`,
  `app/tauri/tests/bindings.rs`.
- `app/ui/src/ipc/{bindings.generated,commands,index,index.test}.ts`, `app/ui/src/logic/{use-keymap,use-keymap.test}`,
  `app/ui/src/logic/use-filter.ts` (new), `app/ui/src/logic/use-filter.test.tsx` (new),
  `app/ui/src/logic/{models,index}.ts`, `app/ui/src/kit/contract.ts`, `app/ui/src/app/screen.tsx`,
  `app/ui/src/themes/modern/{filter-bar.tsx,filter-bar.test.tsx}` (new), `app/ui/src/themes/modern/{panel,index}.tsx` or
  `.ts` as they are, `app/ui/src/themes/modern/modern.css`, `app/ui/src/locales/en.json`, `app/ui/e2e/sandbox-cases.ts`.

## Produces

### The core

```rust
// crates/core/src/filter.rs
/// A change to a panel's filter, as the UI and the agent ask it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum FilterRequest {
    /// The quick filter's text; an empty one clears it.
    Quick { text: String },
    /// The quick filter cleared.
    ClearQuick,
    /// The mask cleared.
    ClearMask,
    /// Both cleared; "Show hidden files" is a setting and stays.
    ClearAll,
}

/// The mask filter's dialog: title `core.question.filter-by-mask.title`, a text field `mask` (`MASK_FIELD`, label
/// `FIELD_MASK_LABEL`, hint `FIELD_MASK_HINT`, `proposal` all selected, rule `TextRule::Pattern`, suggestions `recent`),
/// Filter (Confirm, `core.answer.filter.label`) and Cancel, the default Filter. No check box: folders are always shown.
/// No confirmation: no setting skips it.
pub fn filter_question(proposal: &str, recent: &[String]) -> Question;
```

Wire: `{"kind":"quick","text":"rep"}`, `{"kind":"clear-quick"}`, `{"kind":"clear-mask"}`, `{"kind":"clear-all"}`.
`lib.rs` exports `FilterRequest`, `filter_question`.

`KeyCommand`, after `ToggleHidden`: `QuickFilter` ("The UI opens the active panel's quick filter and puts the focus in
it; the engine never receives it."), `FilterByMask` ("Asks a mask and shows only the files of the active panel it
matches."), `ClearFilters` ("Clears the active panel's quick filter and mask."). `core_commands()`, after
`toggle-hidden`, each `Applies::Anywhere`, no context: `quick-filter` (View 3, 1), `filter-by-mask` (View 3, 2),
`clear-filters` (View 3, 3).

| Key (`texts.rs` constant) | English |
| --- | --- |
| `core.command.quick-filter.name` / `.description` (`COMMAND_QUICK_FILTER_*`) | Quick filter / Shows only the entries of the folder whose name holds what you type. |
| `core.command.filter-by-mask.name` / `.description` (`COMMAND_FILTER_BY_MASK_*`) | Filter by mask… / Shows only the files a mask matches; folders stay shown, from folder to folder until cleared. |
| `core.command.clear-filters.name` / `.description` (`COMMAND_CLEAR_FILTERS_*`) | Clear the filters / Shows every entry of the folder again: the quick filter and the mask are cleared. |
| `core.question.filter-by-mask.title` (`QUESTION_FILTER_BY_MASK_TITLE`) | Show only |
| `core.answer.filter.label` (`ANSWER_FILTER_LABEL`) | Filter |
| `ui.filter.field` (UI) | Quick filter |
| `ui.filter.clear` (UI) | Clear the filter |
| `ui.filter.left-out` (UI), `.one` / `.other`, `{count}` | {count} not shown / {count} not shown |

### The engine

- **The panel left its folder** (ruling C13): `Panel::arrive` tells it, and this step makes the hook every later
  arrival uses:

  ```rust
  // crates/engine/src/panels.rs
  /// What a pending open that arrived moved the panel from. 02/01 adds the arrival it came by.
  #[derive(Clone, Debug, PartialEq, Eq)]
  pub(crate) struct Arrived { pub(crate) left: Location }
  /// Was `()`: `Some` when a pending open arrived, with the folder shown until then; `None` when nothing was pending.
  pub(crate) fn arrive(&mut self) -> Option<Arrived>;

  // crates/engine/src/navigation/filters.rs
  /// Under the lock, from `end_listing` right after `arrive` and before `listed`: the quick text is cleared when
  /// `arrived.left` is not the folder the panel is in now. Every arrival kind passes here, those of later steps too
  /// (`Back`, `Forward`, `Linked`, `GoneTo`, `Picked`, `Restored`: ruling C8).
  pub(crate) fn arrived(panel: &mut Panel, arrived: &Arrived);
  ```

  `end_listing`'s `Ok` branch: `if let Some(arrived) = shown.arrive() { navigation::filters::arrived(shown,
  &arrived) }`, then `listed` as today. The tests of `panels.rs` that call `arrive()` take its `Option`.
  **`shown.rs`**: `pub(crate) fn filter_for(&self, location: &Location) -> PanelFilter` — the filter a panel made anew
  at `location` takes: this one, its quick text dropped unless `location` is the folder shown. `prepare_listing` uses
  it in place of 01/01's `filter().clone()`.
- **`navigation/filters.rs`**:

  ```rust
  /// What a mask filter's dialog was asked for.
  #[derive(Clone, Debug, PartialEq, Eq)]
  pub(crate) struct FilterMaskAsk { pub(crate) panel: PanelId }
  /// `Engine::filter`, under the lock: the request applied (`set_filter`), the panel queued, `check_availability`.
  pub(crate) fn filter(inner: &Arc<Inner>, panel: PanelId, request: FilterRequest) -> Result<(), CommandError>;
  /// Queues the dialog with the panel's mask, else `mask_proposal` of its cursor; after shutdown asks nothing.
  pub(crate) fn ask_filter_mask(state: &mut State, panel: PanelId) -> Result<(), CommandError>;
  /// The answered mask becomes the panel's (parsed again; the field's rule refused one that does not parse), the
  /// panel is queued, the mask remembered; returns the lists to save. `None` when nothing was applied.
  pub(crate) fn apply_filter_mask(state: &mut State, ask: &FilterMaskAsk, reply: &Reply) -> Option<RecentLists>;
  ```
- **`Asker::FilterMask(FilterMaskAsk)`** (`questions.rs`): `asked_by` → `AskedBy::Dialog`; `may_ask` → `false`;
  `answer_as` gains its arm beside `Asker::Mask` (`remembered = apply_filter_mask(..)`), saved by the same
  `ports.recent.save` after the lock.
- **`Engine`**:

  ```rust
  /// Changes `panel`'s quick filter or mask and publishes the panel; the rows follow at once, under the lock. After
  /// shutdown nothing changes.
  pub fn filter(&self, panel: PanelId, request: FilterRequest) -> Result<(), CommandError>;
  /// Asks the mask for `panel`'s filter; returns once asked. The answer, through `answer_question`, sets the panel's
  /// mask and remembers it in `recent.json`; Cancel changes nothing.
  pub fn filter_by_mask(&self, panel: PanelId) -> Result<(), CommandError>;
  ```

### The keys

`row(KeyCommand::QuickFilter, &[("f", COMMAND)], &[("f", COMMAND)])` after the row of `ToggleHidden`.
`filter-by-mask` and `clear-filters` have no key (the View menu, the palette).

### The agent

`core_call`: `FilterByMask` → `engine.filter_by_mask(panel)`, `own_question` as for `SelectByMask`, `End::Nothing`;
`ClearFilters` → `engine.filter(panel, FilterRequest::ClearAll)`, `End::Nothing`. `QuickFilter` is the window's own:
it does not play (`the_windows_own_commands_do_not_play` lists it).

### The app and the UI

- `#[tauri::command] filter(engine, panel: PanelId, request: FilterRequest)` and `filter_by_mask(engine, panel)`, each
  `Result<(), Refusal>`, in `invoke_handler`, `build.rs`, `capabilities` (`allow-filter`, `allow-filter-by-mask`).
  `bindings.rs` lists `FilterRequest`.
- `COMMANDS.filter = 'filter'`, `COMMANDS.filterByMask = 'filter_by_mask'`;
  `filter = (panel: PanelId, request: FilterRequest): Promise<void>`, `filterByMask = (panel: PanelId): Promise<void>`.
- `use-keymap.ts`: `KeymapOptions` gains `readonly onQuickFilter: (panel: PanelId) => void`; `quick-filter` calls it
  with the active panel, `filter-by-mask` sends `filterByMask(active)`, `clear-filters` sends
  `filter(active, { kind: 'clear-all' })`. `effective` (`sandbox-cases.ts`): the three return `null`.
- **Kit** (`contract.ts`): `FilterBarProps = { readonly model: FilterBarModel }`; `ThemeKit.FilterBar`; `PanelProps`
  gains `readonly filterBar: ReactNode` (drawn above the rows; `null`: no bar). The field carries
  `data-filter-field`, through which the logic gives it the focus.
- **`FilterBarModel`** (`models.ts`):

  ```ts
  export type FilterBarModel = {
    readonly clear: () => void; // the bar's ×: clears both (`clear-all`) and closes it
    readonly clearLabel: string; // ui.filter.clear
    readonly clearMask: () => void; // the mask chip's ×: `clear-mask`
    readonly fieldLabel: string; // ui.filter.field
    readonly leftOut: null | string; // ui.filter.left-out of `leftOut`; null at 0
    readonly mask: null | string; // the mask's chip; null without one
    readonly onKeyDown: (event: KeyboardEvent) => void;
    readonly setText: (text: string) => void;
    readonly text: string;
  };
  ```
- **`use-filter.ts`**: `useFilter(panel: PanelId, asked: boolean, onClosed: () => void): FilterBarModel | null` — the
  bar while it was asked or the core's `filter` has a quick text or a mask, else `null`. Each change of the text sends
  `filter(panel, { kind: 'quick', text })`. ↑, ↓, PageUp, PageDown, Home and End send the panel's `moveCursor`; Enter
  opens the cursor's entry (`openEntry`); Escape sends `clear-quick`, closes the bar (`onClosed`) and gives the focus
  back to the panel. When `asked` turns true the field takes the focus.
- **`screen.tsx`**: keeps the panel whose bar was asked for (`useState<null | PanelId>`), set by `onQuickFilter`,
  cleared by `onClosed`; `PanelSlot` gives `kit.Panel` its `filterBar`.
- The modern kit: `filter-bar.tsx` (the field with its label, the chip with its × named by `clearLabel`, the count),
  its styles in `modern.css`; its `Panel` draws the slot.

## Tests

`crates/core/src/filter.rs`, negative: `filter_question_has_no_folders_box`. Positive:
`filter_question_proposes_and_suggests`.

`crates/engine/tests/it/filters.rs`, negative: `a_cancelled_mask_dialog_changes_nothing`,
`a_mask_that_does_not_parse_stays_in_its_dialog` (`InvalidFields`, `core.field.problem.pattern.two-bars`),
`a_filter_after_shutdown_changes_nothing`, `an_empty_quick_text_clears_it`. Positive:
`the_quick_filter_clears_when_the_panel_leaves` (open, up, a failed open of another folder keeps it, a re-read of the
same folder keeps it),
`the_mask_filter_stays_across_folders`, `a_folder_stays_shown_under_a_mask`, `the_mask_is_remembered_in_recent`,
`clear_filters_shows_every_row_and_keeps_hidden_off`, `a_sort_keeps_the_filter`.

`crates/core/src/{commands,keymap}.rs`, `modules/hotkeys/src/presets.rs`, `crates/control/src/player/calls/tests.rs`:
the lists of 01/01's tests gain the three ids, `⌘F`, `FilterByMask` and `ClearFilters` (play), `QuickFilter` (does
not). `app/tauri/src/commands.rs`: `filter_by_mask_asks_the_dialog`, `filter_clear_all_without_a_filter_is_ok`.

Vitest, negative first: `use-filter.test.tsx` — "is null while nothing filters and the bar was not asked for", "sends
nothing for a key it does not take", "Escape clears the quick text, closes and gives the focus back"; then "sends each
change of the text", "passes ↑, ↓, the pages, Home and End to the panel and Enter opens", "the mask's × clears the
mask", "says how many rows are not shown", "takes the focus when asked". `filter-bar.test.tsx` (the kit's
accessible names). `use-keymap.test.tsx`: "quick-filter asks the bar of the active panel", "filter-by-mask and
clear-filters send their commands". `index.test.ts`: "sends filter", "sends filter_by_mask".

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-module-hotkeys -p commander-control -p
  commander-app`; `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then without it
- `UPDATE_GOLDEN=1 npm run test:e2e:core`, the diff read (the keymap's `⌘F`, the View menu's lines), then without it
- `npx vitest run src/logic/use-filter.test.tsx src/logic/use-keymap.test.tsx src/ipc/index.test.ts
  src/themes/modern/filter-bar.test.tsx` (in `app/ui`); `npm run test:e2e:ui`
- `npm run lint`, `npm run knip`

## Docs

- `docs/architecture/README.md`, "The panels": the quick filter and the mask filter, what clears each; "Events and
  commands": `filter`, `filter_by_mask`; "UI": the filter bar's slot and `use-filter.ts`.

## Commit

`feat(engine): a quick filter and a filter by mask over the panel's folder`

## Pre-flight

- `Arrived` and `arrive() -> Option<Arrived>` are born here (ruling C13), with `left` alone, read by
  `filters::arrived`; 02/01 adds `arrival` and its own reader beside it, never a second hook.
- `FilterMaskAsk` holds the panel alone (gap 01-4): the mask stays across folders, so the folder asked from is never
  read. The dialog is `filter_question`, not the select-by-mask form: its "Folders too" box means nothing under a
  filter that always shows folders (gap 01-3).
- The bar says “{count} not shown” (`ui.filter.left-out`), not "12 of 340" (gap 01-5): the UI computes nothing.
- `clear-filters` clears the quick text and the mask; "Show hidden files" stays, a setting the agent may not turn
  (gap 01-12).
- `quick-filter` is the window's own: `core_call` gives it no call and `the_windows_own_commands_do_not_play` lists it;
  `filter-by-mask` and `clear-filters` play from this step on (ruling C9).
- No sleep in the tests: the bar's focus is asserted on the element, not on time.
