# 010/05/01 — The picker in the core

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** core, engine, system, testing,
modules, app, ui, docs

The picker is one overlay of the core, as the breakdown is: one request (`PickerRequest`), one view in the snapshot
(`Snapshot.picker`), one event (`PickerChanged`). It lists the panel's history, the recent folders or the places; a
pick opens the item in this panel or the other. A history or recent picker that opens asks, on a worker, whether each
folder of the Mac's disks is still there, and marks the gone ones `missing` in a second `PickerChanged`. The design:
[`../00-design.md`](../00-design.md), "Pickers", `FolderSource::is_folder`, "Commands" (`ShowPicker`), "The look",
`Engine::picker`, "Events and the snapshot", "The keys", "Dictionary keys", "Limits"; agent's calls 11 and 12.

**After this step** the core opens, filters and picks the three lists; the window draws them in 05/02.

## Consumes

- 01/01: `NavigationState` (`State.navigation`), which gains the open picker here.
- 02/01: `State.navigation.history: [History<Location>; 2]`, `History::{back_list, forward_list}`; the arrivals that
  write history (02/01's match): `Picked` joins `Opened` there.
- 02/02: `Place`, `navigation::places::place_of` (`pub(crate)`: the location `Engine::open_place` lists for a place,
  under the lock), `EngineConfig.applications`.
- 03/02, 04/01: `core_commands()`'s order up to `go-to-folder`.
- 02/03: `State.navigation.recent: Vec<Location>` and its remembering on a landing: `Picked` joins `Opened` there.
- 04/01: `field_folder` (how a folder of the startup disk is written).
- As built: `Engine::open_zone`'s rule (its location is taken out into `zone_location`), `ZoneTable::{views, info,
  is_on_disk, startup_disk}`, `session_id!`, `IdCounter`, `inner.workers.spawn`, `prepare` / `spawn_prepared`,
  `breakdown::zones_changed`'s place in `refresh_table`, `fold_name`.

## Files

- `crates/core/src/picker.rs` (new), `crates/core/src/ids.rs` (`PickerItemId`), `crates/core/src/lib.rs`,
  `crates/core/src/keymap.rs`, `crates/core/src/commands.rs`, `crates/core/src/command.rs` (`Snapshot.picker`),
  `crates/core/src/event.rs`, `crates/core/src/error.rs`, `crates/core/src/source.rs` (`is_folder`),
  `crates/core/src/texts.rs`, `crates/core/locales/en.json`.
- `crates/system/src/local_source.rs` (`is_folder`). `crates/testing/src/fake_source.rs` (`is_folder`).
- `crates/engine/src/navigation/pickers.rs` (new; declared in `navigation.rs`), `crates/engine/src/navigation.rs`
  (`NavigationState.picker`, `picker_items`), `crates/engine/src/listing.rs` (`Arrival::Picked`),
  `crates/engine/src/panels.rs` (the arrival's matches), `crates/engine/src/engine.rs` (`picker`, `zone_location`,
  the snapshot, `refresh_table`), `crates/engine/tests/it/pickers.rs` (new) and `main.rs`.
- `modules/hotkeys/src/presets.rs` (the rows and the two table tests).
- `crates/control/src/player/calls.rs` (`CoreCall::ShowPicker`), `crates/control/src/player/calls/tests.rs`
  (`the_core_calls_play` gains it; ruling C9).
- `app/tauri/src/commands.rs`, `lib.rs`, `build.rs`, `capabilities/default.json`, `app/tauri/tests/bindings.rs`,
  `app/ui/src/ipc/bindings.generated.ts` (regenerated).
- `app/ui/src/ipc/{commands,index}.ts`, `app/ui/src/state/reduce.ts` and `reduce.test.ts`,
  `app/ui/src/logic/use-keymap.ts` and its test, `app/ui/src/test/fixtures.ts` (`picker: null` in the snapshot),
  `app/ui/e2e/fixtures/browse.ts` (the same), `app/ui/e2e/sandbox-cases.ts` (`effective`, `coreOnly`).
- `fixtures/golden/menu-bar-classic.json`, `fixtures/golden/menu-bar-mac.json`.

## Produces

```rust
// crates/core/src/ids.rs
session_id!(
    /// An item of the open picker; valid while that picker is open.
    PickerItemId
);

// crates/core/src/picker.rs — as the design writes them, but for the field `list` (a `kind` field cannot live in an
// enum tagged by `kind`)
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum PickerKind { Favourites, History, Recent, Places }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum PickTarget { ThisPanel, OtherPanel }

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum PickerRequest {
    /// Opens `list` for `panel` (another picker open is closed).
    Open { panel: PanelId, list: PickerKind },
    /// The whole text typed. While nothing was typed before, one character that is an item's letter picks it for
    /// `target`; otherwise the items are filtered (a name or a detail holding the text, case folded).
    Typed { text: String, target: PickTarget },
    /// A group's items; `None`: back to the top level (07/04 fills the groups).
    Enter { group: Option<PickerItemId> },
    Pick { item: PickerItemId, target: PickTarget },
    Close,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PickerView {
    pub kind: PickerKind, pub panel: PanelId, pub title: Text,
    /// The group shown, its name; `None` at the top level (always, until 07/04).
    pub group: Option<String>,
    pub typed: String,
    /// After the filter, in order; at most `PICKER_ITEMS`.
    pub items: Vec<PickerItemView>,
    /// The favourites picker while its file may be written (false until 07/04).
    pub editable: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PickerItemView {
    pub id: PickerItemId, pub kind: PickerItemKind,
    /// A folder's or a zone's name as `core.picker.name` (`{name}`), a place's own text (`core.place.<place>`).
    pub label: Text,
    /// Where it leads: `~/Documents/Work`, `/Library`, `STICK/Photos`; `None` for a zone and a group.
    pub detail: Option<String>,
    pub letter: Option<char>,
    pub state: PlaceState,
    /// The folder (a zone: the zone) the panel shows.
    pub current: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum PickerItemKind { Folder, Both, Group, Zone, Place }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum PlaceState { Here, Missing, ZoneAbsent }

pub const PICKER_ITEMS: usize = 500;

/// The letters of the places' zones, in turn, the Mac's folders' own skipped.
pub const ZONE_LETTERS: &str = "abcefgijklmnqrstuvxyz";

impl Place {
    /// `core.place.<place>`; the letter in the places list: `h`, `d`, `o`, `w`, `p` (none for `Root`).
    pub fn text(self) -> Text;
    pub fn letter(self) -> Option<char>;
}

/// Pure: whether an item named `name` with `detail` is kept by the typed `text` (folded, `fold_name`; empty keeps all).
pub fn picker_keeps(text: &str, name: &str, detail: Option<&str>) -> bool;

// crates/core/src/keymap.rs, KeyCommand
    /// Opens a picker: `list`, for `panel` (`None`: the active one).
    ShowPicker { list: PickerKind, panel: Option<PanelId> },

// crates/control/src/player/calls.rs
CoreCall::ShowPicker { list, panel }  // engine.picker(Open { panel: panel.unwrap_or(given), list }), End::Nothing

// crates/core/src/source.rs, FolderSource
    /// Whether `path` is a folder now, looked at by itself, never followed: `Ok(true)` a folder, `Ok(false)` something
    /// else (a file, a link wherever it points), `Err(SourceError::NotFound)` nothing at all there (ruling C18). By
    /// default `Err(SourceError::Failed)`: the source cannot tell, and nothing is looked at.
    fn is_folder(&self, path: &Path) -> Result<bool, SourceError> { let _ = path; Err(SourceError::Failed) }

// crates/core/src/command.rs, Snapshot
    /// The picker open now, if any.
    pub picker: Option<PickerView>,

// crates/core/src/event.rs, Event
    /// The picker opened, changed or closed (`None`).
    #[serde(rename_all = "camelCase")]
    PickerChanged { picker: Option<PickerView> },   // {"type":"picker-changed","picker":{…}|null}

// crates/core/src/error.rs, CommandError
    /// No picker is open.
    NoPicker,                                         // `no-picker`
    /// The open picker has no such item.
    UnknownPickerItem { item: PickerItemId },        // `unknown-picker-item`
    /// The item's folder was found gone, or its zone is not here.
    PlaceMissing,                                     // `place-missing`
```

`core_commands()` gains, after `go-to-folder` (04/01), in this order (`Applies::Anywhere`, no context):

| id | command | menu |
| --- | --- | --- |
| `show-history` | `ShowPicker { list: History, panel: None }` | Go 1, 2 |
| `show-recent` | `ShowPicker { list: Recent, panel: None }` | Go 1, 3 |
| `show-places` | `ShowPicker { list: Places, panel: None }` | Go 2, 6 |
| `show-places-left` | `ShowPicker { list: Places, panel: Some(Left) }` | none |
| `show-places-right` | `ShowPicker { list: Places, panel: Some(Right) }` | none |

Keys (`presets.rs`; a `const OPTION: &[Modifier] = &[Modifier::Option]`):
`show-history` `("ArrowDown", OPTION)` in both; `show-recent` `("r", SHIFT_COMMAND)` in both; `show-places-left`
`("F1", OPTION)` and `show-places-right` `("F2", OPTION)` in classic only; `show-places` none.

```rust
// crates/engine/src/navigation/pickers.rs
/// The picker open now: its panel, list, the typed text, every item before the filter, its number (none is reused)
/// and the token of its look.
#[derive(Debug)]
pub(crate) struct OpenPicker { panel: PanelId, list: PickerKind, typed: String, items: Vec<Item>, number: u64,
    look: Option<CancelToken> }

/// One item and where it leads.
#[derive(Debug)]
struct Item { id: PickerItemId, kind: PickerItemKind, label: Text, name: String, detail: Option<String>,
    letter: Option<char>, state: PlaceState, to: Leads }

#[derive(Clone, Debug)]
enum Leads { Folder(Location), Zone(ZoneId), Place(Place) }

impl OpenPicker {
    /// The view: the items `picker_keeps` keeps, the first `PICKER_ITEMS`; `current` from the panel's location.
    pub(crate) fn view(&self, state: &State) -> PickerView;
    pub(crate) fn cancel(&self);
}

/// `Engine::picker` under the lock (`inner`: the home and the Applications folder `place_of` reads); returns the look
/// to start and the listing to spawn after it.
pub(crate) fn request(inner: &Inner, state: &mut State, request: &PickerRequest)
    -> Result<(Option<Look>, Option<Prepared>), CommandError>;

/// After the zones changed: an open places list is made anew (the typed text kept), a history or recent list's
/// `zone-absent` told again; `PickerChanged` when the view differs.
pub(crate) fn zones_changed(state: &mut State);

// crates/engine/src/navigation.rs, NavigationState
    pub(crate) picker: Option<OpenPicker>,
    pub(crate) picker_items: IdCounter,

// crates/engine/src/listing.rs
Arrival::Picked   // as Opened everywhere (is_users, user_open, asker_of, prepare_listing, arrive, history, recent)

// crates/engine/src/engine.rs
impl Engine {
    /// The picker: `PickerChanged` after each request; `NoPicker`, `UnknownPickerItem`, `PlaceMissing`.
    pub fn picker(&self, request: PickerRequest) -> Result<(), CommandError>;
}
/// The folder `open_zone` lists for `zone` in `panel` (decision 11), under the lock; `UnknownZone`.
pub(crate) fn zone_location(state: &State, panel: PanelId, zone: ZoneId) -> Result<Location, CommandError>;
```

**The lists** (made under the lock at `Open`, never reading the disk):

- **History**: `forward_list` farthest first, then the current folder (`current`), then `back_list` newest first: one
  line of time, the newest on top. **Recent**: `navigation.recent`, newest first. Both: `kind: Folder`, no letter,
  `label` `core.picker.name` with the folder's name (a zone's root: the zone's name), `detail` by `written`, `state`
  `ZoneAbsent` when the location's zone is not in the table or not mounted, else `Here`.
- **Places**: the zones in `ZoneTable::views()`'s order, `kind: Zone`, label `core.picker.name` with the zone's name,
  `detail: None`, letters from `ZONE_LETTERS` in turn (none past them), `state: Here`; then Home, Desktop, Documents,
  Downloads, Applications, `kind: Place`, `label: place.text()`, `detail` by `written`, `letter: place.letter()`; the
  location by 02/02's `place_of`.
- **Favourites**: no item until 07/04.
- `written(location)`: on the startup disk `field_folder(path, home, true)`; on another zone `<zone name>/<path below
  its root>` (its root alone: the name).

**The requests:**

- `Open`: a look or a picker open is cancelled; the new one gets `number` and its items; `PickerChanged`. History and
  Recent start the look.
- `Typed`: `NoPicker` without one. Was `typed` empty, is `text` one character and some item's `letter` that character
  (case folded) → as `Pick` of it for `target`. Else `typed = text`, `PickerChanged`.
- `Enter { None }`: nothing. `Enter { Some(item) }`: `UnknownPickerItem` (no group before 07/04).
- `Pick`: `NoPicker`; `UnknownPickerItem` for an id not among the shown items; `PlaceMissing` for `Missing` or
  `ZoneAbsent` (the picker stays). Else the target panel (`ThisPanel`: the picker's, made active; `OtherPanel`: its
  other, the active one unchanged) lists `Folder(l)` → `l`; `Zone(z)` → `zone_location`; `Place(p)` → `place_of`; with
  `Arrival::Picked`. The picker closes (`PickerChanged { None }`) and the look is cancelled. A listing that cannot be
  prepared refuses as `open_zone` does and leaves the picker open.
- `Close`: the look cancelled, `PickerChanged { None }`; nothing without a picker.

**The look** (`commander-picker`): for each `Folder` item `Here` whose zone `is_on_disk`, `source.is_folder(path)`,
the cancel looked at between items, no lock held; then once under the lock, only while the open picker's `number` is
the look's: each `Err(NotFound)` (nothing there) turns `Missing`, and one `PickerChanged` when any did. `Ok(true)`,
`Ok(false)` (a link the user went through, a file: picking it fails as an open would) and any other error keep the item
`Here` (ruling C18).

**`is_folder`**: `LocalFolderSource` answers by `fs::symlink_metadata` (`Ok(file_type.is_dir())`; `NotFound` and
`ENOTDIR` → `Err(SourceError::NotFound)`; any other error its `SourceError`). `LimitedSource`, the phones' sources and
the others keep the default. `FakeFolderSource` answers from its tree: the root and a folder `Ok(true)`, a file and a
link `Ok(false)`, a path not in it or removed by 02/01's `remove` `Err(NotFound)`, `Err(Gone)` after `disappear`.

**IPC**: `picker(request)` (`allow-picker`, `COMMANDS.picker`, `picker(request)` in `ipc/index.ts`); `reduce.ts`:
`picker-changed` sets `snapshot.picker`; `use-keymap.ts`: `case 'show-picker'` → `picker({ kind: 'open', list:
command.list, panel: command.panel ?? active })`. The UI's replay: `effective` returns `null` for `show-picker`, and
`coreOnly` is true for a case with a `key` step bound to it.

| Key | English |
| --- | --- |
| `core.command.show-history.name` / `.description` | History… / Lists the folders this panel was in, to go back to one. |
| `core.command.show-recent.name` / `.description` | Recent folders… / Lists the folders both panels were in lately. |
| `core.command.show-places.name` / `.description` | Places… / Lists the disks, the phones and the Mac's own folders. |
| `core.command.show-places-left.name` / `.description` | Places in the left panel / Lists the places to open one in the left panel. |
| `core.command.show-places-right.name` / `.description` | Places in the right panel / Lists the places to open one in the right panel. |
| `core.picker.favourites` / `.history` / `.recent` / `.places` | Favourites / History / Recent folders / Places |
| `core.picker.name` | {name} |
| `core.place.home` / `.desktop` / `.documents` / `.downloads` / `.applications` / `.root` | Home / Desktop / Documents / Downloads / Applications / The disk's root |
| `core.error.no-picker` | No list is open. |
| `core.error.unknown-picker-item` | This item is no longer in the list. |
| `core.error.place-missing` | This folder is not there, or its disk is not connected. |

## Tests

`crates/core/src/picker.rs`, negative: `a_typed_text_held_by_no_name_keeps_nothing`,
`the_zone_letters_never_take_a_folders_letter`. Positive: `an_empty_text_keeps_all`,
`a_text_is_held_by_a_name_or_a_detail_case_folded`, `the_requests_are_kebab_case_on_the_wire` (`{"kind":"open",
"panel":"left","list":"places"}`, `{"kind":"pick","item":3,"target":"other-panel"}`), `the_view_is_camel_case`.

`crates/system/src/local_source.rs` (a temporary folder), negative: `a_link_to_a_folder_is_no_folder` (`Ok(false)`),
`a_missing_path_is_not_found` (`Err(NotFound)`, a missing parent too), `a_file_is_no_folder`. Positive:
`a_folder_is_a_folder`.
`crates/testing/src/fake_source.rs`: `the_fake_tells_a_folder_from_its_tree`.

`crates/engine/tests/it/pickers.rs`, negative: `a_pick_without_a_picker_is_refused` (`NoPicker`),
`a_missing_item_is_refused_with_its_reason` (`PlaceMissing`, the picker still open),
`a_letter_after_typing_filters_instead_of_picking`, `an_unknown_item_is_refused`, `a_look_after_close_changes_nothing`
(the picker closed before the look takes the lock: no `PickerChanged` follows the close). Positive:
`a_letter_with_command_picks_for_the_other_panel` (`Typed { "h", OtherPanel }`: the right panel lists home, the left
stays active), `places_list_the_zones_then_the_macs_folders` (letters `a`, `b`, then `h d o w p`),
`a_zone_picked_opens_as_its_tab` (the other panel's folder when it is in that zone),
`history_items_found_gone_turn_missing` (a second `PickerChanged`, the item kept),
`a_link_or_a_file_in_the_history_stays_here`, `history_lists_forward_current_then_back`, `a_pick_is_in_the_history`,
`a_places_list_follows_the_zones`.

`modules/hotkeys/src/presets.rs`: both table tests with the new chords. `use-keymap.test.tsx`: `show-picker` opens the
list for the active panel, or the panel it names. `reduce.test.ts`: `picker-changed` sets and clears the picker.

## Checks

- `cargo nextest run -p commander-core -p commander-system -p commander-testing -p commander-engine
  -p commander-module-hotkeys -p commander-control -p commander-app`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, the diff read: the picker's types,
  `show-picker`, `picker-changed`, `Snapshot.picker`
- `UPDATE_GOLDEN=1 npm run test:e2e:core`, the diff read: the two menu bars gain History…, Recent folders…, Places…;
  nothing else; then `npm run test:e2e:core`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src/ipc src/state src/logic` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip`

## Docs

`docs/architecture/README.md`: "Events and commands" — `picker` (`request`: open, typed, enter, pick, close; the view
comes by `PickerChanged`), `Snapshot.picker`; the engine's threads — `commander-picker` (the look of an open history or
recent list; never under the lock, never on a phone or a network volume); `commander-system` — `LocalFolderSource`
answers `is_folder` by `symlink_metadata`.

## Commit

`feat(engine): the history, recent folders and places pickers`

## Pre-flight

- `KeyCommand` derives `Ord` and `Hash`: `PickerKind` and `Option<PanelId>` have them.
- The `kind` field of the design's `ShowPicker` and `Open` is `list` here: both enums are tagged by `kind`, and serde
  refuses a field of the tag's name. The design's text is changed in the same commit.
- `zone_location` is `open_zone`'s body taken out, unchanged; `open_zone` calls it.
- The look's `is_folder` on the Mac's disk is one `lstat` a folder: 129 of history at most, 100 recent. Its body is
  inside `catch_unwind(AssertUnwindSafe(..))`; it stops at its cancel token between items.
- `run_command` plays the five `show-*` from this step on (ruling C9); `read_window` shows the picker from 05/03 on.
- No sandbox case opens a picker before 05/03, which writes the `picker-changed` line: no golden records its `Debug`.
- `is_folder` tells "nothing there" (`Err(NotFound)`) from "not a folder" (`Ok(false)`) so that neither a picker nor
  07/05's look takes a link or a file for a gone folder (ruling C18); the design is changed in the same commit.
