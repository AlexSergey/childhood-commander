# 010/07/03 — The tabs

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** core, engine, modules, control,
testing, e2e, app, ui, docs

The favourites as tabs after the zones in each panel's tab row (decision 9): `+` adds the panel's folder and asks its
name in a small dialog, the folder's name selected (decision 14); a click opens the favourite in that panel, a
both-panels one sets both; the right-click menu opens it in the other panel, renames it, removes it; a group's tab
opens a menu of its folders; dragging a tab moves it. The list is loaded at the start, read-only when its file is
newer, and an empty list with a notice when it is broken. The agent reads the tabs and never edits them. The design:
[`../00-design.md`](../00-design.md), "Favourites as tabs", "Favourites" (the views, `FavouriteEdit`,
`favourite_question`, `MenuItem::Favourite`), "Commands" (`add-favourite`, `add-favourite-both`), "Events and the
snapshot", "The engine" (`open_favourite`, `edit_favourites`, `favourite_menu`, Askers, the start), "The agent", "The
UI", "The keys", "Dictionary keys"; decisions 9 and 14; agent's calls 9, 13 and 18.

**After this step** the user adds, opens, renames, moves and removes favourites from the tab row, kept between
launches.

**The largest step of the plan; one commit** (it changes the IPC, so the UI's `ipc` and its users land with it; knip
refuses an IPC function no one calls).

## Consumes

- 07/01: `KeptFolder::same_volume`, `inner_path`, `location_of` with the UUID.
- 07/02: `Favourites` and its methods, `FavouriteId`, `Favourite`, `FavouritePlace`, `FavouriteItem`,
  `FavouriteProblem`, `NavigationStore::{load_favourites, save_favourites}`, `MemoryNavigation::{with_favourites,
  answering_favourites, failing_favourites, favourites_saves}`.
- 06/02: `kept_of`, `location_of`, `State.navigation`, the start in `Engine::start`.
- 05/01: `PickTarget::{ThisPanel, OtherPanel}`, `Arrival::Picked`, the text `core.picker.name` (`{name}`).
- 02/01: the Go menu's group 1 (`go-back` …); history written for `Arrival::Picked`.
- As built: `Asker`, `Pending::own`, `QuestionQueue::push` (`crates/engine/src/questions.rs`), `answer_as`,
  `Engine::hello` and its `function_keys_notice` (the model of a notice given once), `zone_menu_of`
  (`crates/engine/src/menus.rs`), `MenuItem::ZoneAct` (`crates/core/src/menu.rs`), `name_field`, `TextRule::Required`,
  `Question::built`, `cancel_answer` (`crates/core/src/{name_question,form,question,answer}.rs`), `agent_may_answer`,
  `AskedBy` (`crates/core/src/agent.rs`), `NOT_EXPOSED` (`crates/control/src/tools.rs`), `WindowRead`
  (`crates/control/src/words.rs`), `useZoneTabs`, `popZoneMenu`, `use-native-menu.ts` (`z:` ids), `ZoneTabsProps`,
  `ZoneTabModel`.

## Files

- Core: `crates/core/src/favourites.rs` (the views, `FavouriteEdit`, `FavouriteName`, `favourite_question`),
  `menu.rs` (`MenuItem::Favourite`, `FavouriteAct`), `keymap.rs` (`KeyCommand::AddFavourite`), `commands.rs` (two
  rows), `command.rs` (`Snapshot.favourites`), `event.rs` (`FavouritesChanged`), `panel.rs` (`PanelView.favourite`),
  `error.rs` (five errors), `agent.rs` (`AskedBy::Favourites`) and `agent/tests.rs`, `texts.rs`, `locales/en.json`,
  `lib.rs`.
- Engine: `crates/engine/src/navigation/favourites.rs` (new), `navigation.rs`, `engine.rs` (`Inner.favourites_updates`,
  the start, `hello`, the three methods, `answer_as`, the snapshot), `questions.rs` (`Asker::Favourite`), `menus.rs`
  (`favourite_menu_of`), `state.rs` (`panel_view`), `crates/engine/tests/it/favourites.rs` (new), `tests/it/main.rs`.
- Hotkeys: `modules/hotkeys/src/presets.rs` (⌃⌘T in both presets) and its tests.
- Control: `crates/control/src/tools.rs` (`NOT_EXPOSED`), `words.rs` (`FavouriteRead`, `WindowRead.favourites`),
  `tools/reads.rs`; `crates/e2e/tests/it/agent/{acts,reads}.rs`, `crates/e2e/tests/it/lines/mod.rs` (the
  `favourites-changed` line).
- App: `app/tauri/src/commands.rs` (three commands and their tests), `app/tauri/src/lib.rs`, `app/tauri/build.rs`,
  `app/tauri/capabilities/default.json`, `app/tauri/tests/bindings.rs` (the new types listed),
  `app/ui/src/ipc/bindings.generated.ts` (regenerated).
- UI: `app/ui/src/ipc/{commands,index,mock}.ts`, `state/reduce.ts` (and its test), `logic/use-favourite-tabs.ts` (new)
  and its test, `logic/models.ts` (`FavouriteTabModel`), `logic/index.ts`, `logic/use-native-menu.ts` (`f:` ids) and
  its test, `logic/use-keymap.ts` (`add-favourite`, the `f:` choices) and its test, `app/screen.tsx`, `kit/contract.ts`
  (`ZoneTabsProps`), `themes/modern/zone-tabs.tsx`, `zone-tabs.css`, `zone-tabs.test.tsx`,
  `test/plain-kit/index.tsx`, `test/fixtures.ts`, `app/ui/e2e/core-mock.ts`, `app/ui/e2e/fixtures/*.ts` (the
  snapshots' `favourites`, the panels' `favourite`), `app/ui/e2e/sandbox-cases.ts` (`effective`: `add-favourite` →
  `null`), `app/ui/src/locales/en.json`.
- Goldens: `fixtures/golden/menu-bar-classic.json`, `menu-bar-mac.json`, the sandboxes' goldens that list the keymap or
  the Go menu (`UPDATE_GOLDEN=1 npm run test:e2e:core`; every change read).

## Produces

```rust
// crates/core/src/favourites.rs (07/02's file, extended)
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum FavouriteEdit {
    /// Asks the name (`favourite_question`); `both`: both panels' folders.
    Add { panel: PanelId, both: bool },
    /// Asks the new name.
    Rename { favourite: FavouriteId },
    SetLetter { favourite: FavouriteId, letter: Option<char> },
    Move { favourite: FavouriteId, group: Option<FavouriteId>, index: u32 },
    /// Asks the group's name.
    NewGroup,
    Remove { favourite: FavouriteId },
}

/// A tab of the row: a folder, both panels' folders, or a group (its menu).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FavouriteTabView { pub id: FavouriteId, pub name: String, pub kind: FavouriteKind, pub available: bool }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum FavouriteKind { Folder, Both, Group }

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FavouritesView { pub tabs: Vec<FavouriteTabView>, pub read_only: bool }

/// Which name the dialog asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FavouriteName { Add, Rename, Group }

/// The name dialog: title `core.question.favourite.<add|rename|group>.title`, a text field `name` (`name_field()`,
/// label `core.field.name.label`, `proposal`, all selected, rule `Required`); Add, Rename or Create (Confirm) and
/// Cancel, the default the Confirm. No setting skips it.
pub fn favourite_question(name: FavouriteName, proposal: &str) -> Question;

// crates/core/src/menu.rs
pub enum MenuItem { /* …, */
    /// An act on a favourite, in the menu of its tab: a command of the keymap cannot name a favourite.
    Favourite { act: FavouriteAct, panel: PanelId, favourite: FavouriteId, title: Text, enabled: bool },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum FavouriteAct { Open, OpenInOther, Rename, Remove }

// crates/core/src/keymap.rs
pub enum KeyCommand { /* …, */ AddFavourite { both: bool } }   // {"kind":"add-favourite","both":false}

// crates/core/src/command.rs, Snapshot
    /// The favourites' tabs, and whether the list may be changed.
    pub favourites: FavouritesView,
// crates/core/src/panel.rs, PanelView
    /// The top-level folder favourite whose folder the panel shows, for its tab's mark.
    pub favourite: Option<FavouriteId>,
// crates/core/src/event.rs
    /// The favourites changed; `removed`: a notice the UI shows (`core.favourites.removed`, `core.favourites.broken`).
    FavouritesChanged { favourites: FavouritesView, removed: Option<Text> },
    // {"type":"favourites-changed","favourites":{"tabs":[…],"readOnly":false},"removed":null}

// crates/core/src/error.rs, CommandError
    UnknownFavourite { favourite: FavouriteId },          // unknown-favourite
    FavouritesReadOnly,                                   // favourites-read-only
    FavouritesUnwritable { detail: String },              // favourites-unwritable
    FavouriteLetterTaken { letter: char },                // favourite-letter-taken (gap 07-8)
    GroupInGroup,                                         // group-in-group (gap 07-8)

// crates/core/src/agent.rs
pub enum AskedBy { /* …, */
    /// The favourites' name dialog: the user's own list. An agent may only cancel it.
    Favourites,
}
// agent_may_answer: `AskedBy::Program | AskedBy::Quit | AskedBy::Favourites` → false (Cancel stays true).

// crates/engine/src/engine.rs
impl Engine {
    /// A favourite's tab clicked, or its menu's Open / Open in the other panel; a both-panels one sets both, whatever
    /// `target`. `UnknownFavourite`; a group: `UnknownFavourite`; a favourite not available: `Source(NotMounted)` when
    /// its zone is listed and not mounted, else `Source(Gone)`.
    pub fn open_favourite(&self, panel: PanelId, favourite: FavouriteId, target: PickTarget)
        -> Result<(), CommandError>;
    /// Changes the list: an edit that asks returns once asked; the others save, then `FavouritesChanged`.
    /// `FavouritesReadOnly` for a newer file; `FavouritesUnwritable` when the save failed (nothing changed).
    pub fn edit_favourites(&self, edit: FavouriteEdit) -> Result<(), CommandError>;
    /// The tab's menu for `panel`'s row: a folder's Open in the other panel, Rename…, Remove; a both-panels one's
    /// Rename…, Remove; a group's folders (Open each), a separator, Rename…, Remove (gap 07-9).
    pub fn favourite_menu(&self, panel: PanelId, favourite: FavouriteId) -> Result<Vec<MenuItem>, CommandError>;
}

// crates/engine/src/navigation/favourites.rs
/// What the name dialog was asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum FavouriteAsk { Add { place: FavouritePlace }, Rename { favourite: FavouriteId }, Group }
/// The tabs as the UI draws them: the top level in order; `available` by `location_of` (both halves for a
/// both-panels one); a group is available.
pub(crate) fn view_of(state: &State) -> FavouritesView;
/// The top-level folder favourite at `panel`'s folder (`same_volume`, the same `inner_path`).
pub(crate) fn shown_by(state: &State, panel: PanelId) -> Option<FavouriteId>;
/// One change at a time (`Inner.favourites_updates`, then the state's lock): `change` works on a copy of the list;
/// `Ok(None)` changes nothing; the copy is saved with the lock released; once saved, it becomes the list and
/// `FavouritesChanged` (with `removed`) and both panels are queued. Read-only → `FavouritesReadOnly`; the save's
/// `NewerVersion` makes the list read-only and is `FavouritesReadOnly`; any other failure `FavouritesUnwritable
/// { detail }`, the list as it was.
pub(crate) fn update(inner: &Inner, removed: Option<Text>,
    change: impl FnOnce(&Favourites) -> Result<Option<Favourites>, CommandError>) -> Result<(), CommandError>;

// crates/engine/src/questions.rs
pub(crate) enum Asker { /* …, */
    /// The engine itself: the favourite's name dialog, answered under the lock.
    Favourite(FavouriteAsk),
}
// asked_by: Favourite → AskedBy::Favourites; may_ask: Favourite → false.
```

**`State.navigation`** gains `favourites: Favourites`, `favourites_read_only: bool`, `favourites_notice: Option<Text>`.

**The start** (`Engine::start`, after 06/02's session): `ports.navigation.load_favourites()`: `Ok` → the list;
`NewerVersion` → the empty list (nothing of a newer form is read) and `favourites_read_only` (the file is never
written); `Broken` → the empty list, `favourites_notice` `core.favourites.broken` (the store keeps the file
aside at the first save); `Io` → the empty list, read-only for this launch (a list that could not be read is never
written over). **The first `hello`** queues `FavouritesChanged { removed: favourites_notice.take() }` when a notice
waits, as `function_keys_notice` is shown once (gap 07-7).

**Zones that change** (`refresh_table`): when `view_of` differs after the refresh (a zone came, went, or its UUID came
in), `FavouritesChanged { removed: None }` is queued and both panels with it.

**The edits** (`edit_favourites`), every one refused with `FavouritesReadOnly` first when the list is read-only:

| Edit | What it does |
| --- | --- |
| `Add { panel, both }` | `kept_of` the panel's folder (`both`: the left and the right panel's, `Both { left, right }`); not kept (its zone gone): `Source(Gone)`. Asks `favourite_question(Add, proposal)`, `proposal` the panel's folder's name (`file_name`, lossy), or its zone's name at the zone's root. |
| `Rename { favourite }` | `UnknownFavourite`; asks `favourite_question(Rename, current name)`. |
| `NewGroup` | asks `favourite_question(Group, "")`. |
| `SetLetter`, `Move`, `Remove` | `update` with the method; `Unknown` → `UnknownFavourite`, `LetterTaken` → `FavouriteLetterTaken`, `GroupInGroup` → `GroupInGroup`. |

**The answer** (`answer_as`, `Asker::Favourite`): Cancel does nothing. Confirm takes the field `name`, trimmed, line
breaks made spaces, cut to `FAVOURITE_NAME_LIMIT` characters (so nothing is refused once the dialog closed, gap 07-10),
and after the lock is released calls `update` with `add(name, place, None)`, `rename` or `group`; its error is the
answer's (`answer_question` returns it; the UI shows the refusal).

**Opening**: `open_favourite` lists with `Arrival::Picked` (history written): `One` in `panel` (`ThisPanel`) or in
`panel.other()` (`OtherPanel`); `Both` its left half in the left panel and its right half in the right one. A favourite
that is not available is refused before anything moves.

**The menu items' titles**: `core.menu.favourite.open-in-other`, `.rename`, `.remove`; a group's folder:
`core.picker.name` (`{name}`). `Open` and `OpenInOther` enabled while the favourite is available; `Rename` and
`Remove` while the list is not read-only. The UI runs `MenuItem::Favourite` by its act: `Open` → `open_favourite(panel,
favourite, this-panel)`, `OpenInOther` → `open_favourite(panel, favourite, other-panel)`, `Rename` and `Remove` →
`edit_favourites`.

**The command** (`commands.rs`, `presets.rs`):

| `KeyCommand` | id | Applies | Menu place | Classic | Mac |
| --- | --- | --- | --- | --- | --- |
| `AddFavourite { both: false }` | `add-favourite` | Anywhere | Go 4, 1 | ⌃⌘T | ⌃⌘T |
| `AddFavourite { both: true }` | `add-favourite-both` | Anywhere | Go 4, 2 | — | — |

Both rows come after `show-places-right` (05/01) in `core_commands()` and in the presets. The UI's `use-keymap.ts`:
`add-favourite` → `editFavourites({ kind: 'add', panel: <active>, both: command.both })`.

**The sandbox's line** (`lines/mod.rs`): `favourites-changed tabs=[<name>(<kind>)[:greyed], ..] read-only=<bool>
removed=<text_line, or none>`, so no golden records the event's `Debug` form.

**IPC** (one line each in `commands.rs`, `lib.rs`, `build.rs`, `capabilities/default.json` and `COMMANDS`):
`open_favourite { panel, favourite, target }`, `edit_favourites { edit }`, `favourite_menu { panel, favourite }`.
The mock (`ipc/mock.ts`, `e2e/core-mock.ts`) answers them and holds `favourites` in its snapshot.

**The UI**:

- `FavouriteTabModel = { id, name, kind, available, current, open(point), menu(point) }` (`current`: the panel's
  `favourite` is its id; `open` takes the point under the tab, where a group's menu drops). `ZoneTabsProps` gains
  `favourites: readonly FavouriteTabModel[]`, `favouritesReadOnly: boolean` (`+` and the drags off), `onAdd: () =>
  void`, `onMove: (favourite: number, index: number) => void` and `addLabel: string` (`ui.favourites.add`).
- `use-favourite-tabs.ts` (`useFavouriteTabs(panel, popup)`): a click on a folder or both-panels tab →
  `openFavourite(panel, id, 'this-panel')`; a click on a group's tab and a right-click on any → `favouriteMenu(panel,
  id)` popped at the point (newest request wins, as `popZoneMenu`); `+` → `editFavourites({ kind: 'add', panel, both:
  false })`; a drop at `index` → `editFavourites({ kind: 'move', favourite, group: null, index })`. A tab not
  `available` is drawn greyed and its click does nothing.
- `use-native-menu.ts`: a `favourite` item is worded with the id `f:{"act":…,"favourite":…,"panel":…}`;
  `favouriteActOf(id)` reads it back (only the four acts, a panel, a whole number); `use-keymap.ts` runs it, and the
  context menu's key on a focused favourite tab pops its menu (`favouriteTabAt`, `panel-anchor.ts`).
- `reduce.ts`: `favourites-changed` sets `snapshot.favourites`, and `notice` when `removed` is not null.
- The modern kit draws the favourites after the zones, then `+` (its title `ui.favourites.add`) in a column of its own
  outside the scrolling tabs, focusable, off (`aria-disabled`) while the list is read-only; a tab is draggable within
  the favourites; the current favourite is `aria-current` (never a second selected tab), marked by its underlined name
  as well as its colour. No logic in a component.

**The agent**: `read_window` gains `favourites: [{ name, kind, available }]` (the tabs in order); `NOT_EXPOSED` gains
`add-favourite` and `add-favourite-both` (fifteen ids; `reads.rs`'s `[&str; 15]`); `core_call` gives `AddFavourite`
no call. An agent's Confirm of the name
dialog is `NeedsTheUser` (`AskedBy::Favourites`).

| Key | English |
| --- | --- |
| `core.command.add-favourite.name` / `.description` | Add to favourites / Adds the panel's folder as a favourite tab, named in a small dialog. |
| `core.command.add-favourite-both.name` / `.description` | Add both panels to favourites / Adds a favourite that opens both panels' folders. |
| `core.question.favourite.add.title` / `.rename.title` / `.group.title` | Add to favourites / Rename the favourite / New group |
| `core.answer.add.label` / `core.answer.add.key` | Add / A |
| `core.menu.favourite.open-in-other` / `.rename` / `.remove` | Open in the other panel / Rename… / Remove |
| `core.favourites.broken` | The favourites file was damaged; it is kept as favourites.broken.json. |
| `core.error.unknown-favourite` | No such favourite. |
| `core.error.favourites-read-only` | The favourites cannot be changed here: their file was saved by a newer version of the app, or it could not be read. |
| `core.error.favourites-unwritable` | The favourites could not be saved: {detail} |
| `core.error.favourite-letter-taken` | Another favourite has the letter “{letter}”. |
| `core.error.group-in-group` | A group cannot hold another group. |
| `ui.favourites.add` | Add the folder to favourites |

## Tests

`crates/core/src/favourites.rs`: negative `the_name_dialog_refuses_an_empty_name` (its `Required` rule); positive
`each_name_dialog_has_its_title_and_confirm`, `favourite_edit_reads_its_wire_form`.
`crates/core/src/event.rs`: positive `favourites_changed_is_tagged`. `crates/core/src/agent/tests.rs`: negative
`an_agent_never_confirms_a_favourites_name`; positive `an_agent_may_cancel_a_favourites_name`.
`crates/core/src/commands.rs`: the places of the two rows.

`crates/engine/tests/it/favourites.rs`, negative:

- `an_edit_that_cannot_be_saved_changes_nothing` (`failing_favourites(Io)`: `FavouritesUnwritable`, no event, the list
  as it was)
- `a_newer_favourites_file_refuses_every_edit`
- `a_broken_favourites_file_is_said_once` (the first `hello` queues the notice, the second not)
- `a_favourite_on_a_volume_not_mounted_stays_greyed` (`available: false`; its open refused with `Source(NotMounted)`)
- `an_unknown_favourite_is_refused`
- `an_agent_cannot_confirm_a_favourites_name` (`answer_as(Answerer::Agent…)` → `NeedsTheUser`)
- `a_cancelled_name_adds_nothing`

Positive:

- `plus_asks_the_name_with_the_folders_name` (the root: the zone's name)
- `a_both_panels_favourite_sets_both`
- `a_favourite_opens_in_the_panel_clicked`, `open_in_other_opens_in_the_other_panel`
- `the_panel_marks_its_favourite`
- `rename_asks_the_current_name_and_saves`, `a_drag_moves_the_tab`, `remove_asks_nothing`
- `a_groups_menu_lists_its_folders`

`modules/hotkeys`: the preset tests list ⌃⌘T for `add-favourite` in both presets.

`app/tauri/src/commands.rs`: negative `favourite_menu_refuses_an_unknown_favourite`.

Vitest: `app/ui/src/logic/use-favourite-tabs.test.tsx` (negative: a greyed tab's click calls nothing; a stale menu
answer is dropped; positive: click, right-click, `+`, drop), `use-native-menu.test.tsx` (`favouriteActOf` refuses
another prefix, an unknown act, a panel that is not one, a negative id), `use-keymap.test.tsx` (`add-favourite`; an
`f:` choice runs its act), `reduce.test.ts` (`favourites-changed` with and without `removed`),
`themes/modern/zone-tabs.test.tsx` (the favourites after the zones, `+` last, greyed, current).

`crates/e2e/tests/it/agent/acts.rs`: negative `add_favourite_is_not_exposed` (and `add-favourite-both`);
`crates/e2e/tests/it/agent/reads.rs`: positive `read_window_reads_the_favourites`.

## Checks

- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then without it
- `cargo nextest run -p commander-core -p commander-engine -p commander-module-hotkeys -p commander-control
  -p commander-app`
- `UPDATE_GOLDEN=1 npm run test:e2e:core`, every golden change read (the Go menu, the keymaps), then
  `npm run test:e2e:core`; `fixtures/control/tools.json` unchanged (no new tool)
- `npm run test:ui`, `npm run lint`, `npm run knip`
- `npm run test:e2e:ui` (every spec as before; the tab row's screenshots change only by `+`: updated by
  `npm run test:e2e:update --workspace app/ui`, each new image looked at)

## Docs

- `docs/architecture/README.md`: the favourites' tabs, `FavouritesChanged`, the three IPC commands,
  `MenuItem::Favourite`. The rest is 08/02's.
- `docs/restrictions/privacy.md`, "Local data only": `favourites.json`, the user's own list, on this Mac only.

## Commit

`feat(engine): favourites as tabs beside the zones`

## Pre-flight

- `update` holds `favourites_updates` before the state's lock and never the other way round; nothing else takes it.
- Every `PanelView {` literal (tests, the UI's fixtures) gains `favourite: None` (`favourite: null`); every
  `Snapshot {` the empty `FavouritesView`.
- A tab's drag gives the index among the favourites alone (the zones' tabs do not count).
- `MenuItem::Favourite` carries the panel (gap 07-9): the native popup's choice comes back without one.
- An agent may only cancel the name dialog (`AskedBy::Favourites`, gap 07-16): in a case played by an agent, its
  `answer confirm` is left to the user, as the runner leaves any answer the agent may not give (ruling C21).
- The start's notices wait in `favourites_notice` for the first `hello` (gap 07-7): an event before it would be lost.
- The edits and the start never write `favourites.json` while it is read-only (newer, or unreadable at the load).
