# 021/02/03 — The native bar

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, app, ui, e2e, docs

The bar reaches the screen. The UI resolves every `Text` of `snapshot.menu` in the current locale into a
`NativeMenuBar`, each command item's id naming its command, and sends it with `set_menu`; the shell builds a
`tauri::menu::Menu` on the main thread and sets it as the app's menu (Window and Help as the system's window and help
menus), with each chord as the item's accelerator unless it would take typing from a field. A chosen item comes back as
`Event::MenuActivated { item }` on the one event channel, and the UI runs its command through the keymap's own path,
dropped while the keymap is paused. The design: [`../00-design.md`](../00-design.md), "Implementation", "The core: menus
and the palette" (the native shapes), "The shell" ("The native bar", "Accelerators", "Menu events"), "The UI"
(`use-native-menu.ts`, `runCommand`), "End to end" (the shell); agent's calls 5, 6.

## Consumes

02/01: `MenuId`, `MenuItem`, `SystemItem`. 02/02: `Snapshot.menu`, `MenuChanged`, the store's `snapshot.menu`.
01/02: `KeyChord::{is_plain, key, modifiers}`, `Modifier`. 01/04: `HotkeysModule` (its presets, for the
accelerators' test). As built: `app/tauri/src/events.rs` (`EventForwarder::{start, replace}`, its failed-send rule),
`lib.rs` (`setup`, `run`, `generate_handler!`), `commands.rs`, `build.rs`, `capabilities/default.json`,
`tests/{bindings.rs, config.rs}`; `tauri::menu` of Tauri 2.12.5 (`Menu`, `Submenu`, `MenuItem`, `CheckMenuItem`,
`PredefinedMenuItem`, `AppHandle::set_menu`, `on_menu_event`, `run_on_main_thread`); the UI's `ipc/`, `state/store.ts`
(`createCoreStore`), `state/reduce.ts`, `logic/use-keymap.ts` (`commandFor`, the pause rule), `i18n` (`tText`),
`app/screen.tsx`.

## Files

- `crates/core/src/menu.rs` — `NativeItem`, `NativeMenu`, `NativeMenuBar`; `crates/core/src/event.rs` —
  `MenuActivated`; `crates/core/src/lib.rs` — their `pub use`.
- `app/tauri/src/menu.rs` (new) — `MenuState`, `set_menu`, `plan_bar`, `same_shape`, `build`; `app/tauri/src/menu/
  accelerator.rs` (new) — `accelerator`; `app/tauri/src/menu/tests.rs` (new).
- `app/tauri/src/events.rs` — `EventForwarder::send`; its test.
- `app/tauri/src/lib.rs` — `mod menu;`, `app.manage(MenuState::default())`, the menu-event handler forwarding
  `MenuActivated`, `menu::set_menu` in the handler list; `build.rs` — `"set_menu"`; `capabilities/default.json` —
  `"allow-set-menu"`; `tests/bindings.rs` — `listed::<NativeItem>`, `listed::<NativeMenu>`,
  `listed::<NativeMenuBar>`; regenerated bindings.
- `app/ui/src/ipc/commands.ts` — `setMenu: 'set_menu'`; `ipc/index.ts` — `setMenu`; `ipc/index.test.ts`;
  `ipc/mock.ts` — answers it with `null`.
- `app/ui/src/state/store.ts` — `CoreStore.listen`; `state/reduce.ts` — `menu-activated` changes nothing; tests.
- `app/ui/src/logic/use-keymap.ts` — `useKeymap` takes the native menu, listens for activations, returns
  `runCommand`; tests.
- `app/ui/src/logic/use-native-menu.ts` (new) and its test; `app/ui/src/logic/index.ts` — `useNativeMenu`.
- `app/ui/src/app/screen.tsx` — `const menu = useNativeMenu()`, `const { runCommand } = useKeymap({ …, menu })`.
- `app/ui/e2e/core-mock.ts` — `setMenu` among the answered commands (recorded, answered `null`).

## Produces

```rust
// crates/core/src/menu.rs — what the UI sends the shell after it resolved every Text.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum NativeItem {
    /// `id`: the UI's handle, echoed in `MenuActivated`.
    Command { id: String, title: String, chord: Option<KeyChord>, enabled: bool, checked: Option<bool> },
    Submenu { title: String, items: Vec<NativeItem> },
    Separator,
    System { item: SystemItem },
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NativeMenu { pub id: MenuId, pub title: String, pub items: Vec<NativeItem> }
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NativeMenuBar { pub menus: Vec<NativeMenu> }

// crates/core/src/event.rs
pub enum Event { /* … */
    /// Sent by the shell only, never by the engine: a native menu item was chosen; `item` is the UI's id.
    #[serde(rename_all = "camelCase")]
    MenuActivated { item: String },                       // {"type":"menu-activated","item":"m12"}
}

// app/tauri/src/menu/accelerator.rs
/// The chord in Tauri's accelerator syntax: the modifiers `Ctrl`, `Alt`, `Shift`, `Cmd` in that order, then the key,
/// joined by `+` (`Shift+F6`, `Cmd+Shift+N` is written `Shift+Cmd+N`, `Cmd+Backspace`, `Alt+Cmd+Backspace`,
/// `Cmd+Comma`). Keys: a letter upper-cased, a digit, `F1`–`F20` (`KeyChord::is_function_key`), `Enter`, `Tab`,
/// `Space`, `Backspace`, `Delete`, `Insert`, `Home`, `End`, `PageUp`, `PageDown`, `ArrowUp`/`Down`/`Left`/`Right` as
/// `Up`/`Down`/`Left`/`Right`, `Escape`, and the punctuation `,` `Comma`, `.` `Period`, `-` `Minus`, `=` `Equal`, `/`
/// `Slash`, `;` `Semicolon`, `'` `Quote`, `[` `BracketLeft`, `]` `BracketRight`, `\` `Backslash`, `` ` `` `Backquote`.
/// Only a chord holding Command, or a function key F1–F20 with any modifiers, gets one: any other chord types, moves or
/// edits in a field (Control letters are macOS's text-editing keys: ⌃A, ⌃E, ⌃K; the controller's ruling at the final
/// review); `None` too for a key not listed (`+`).
pub(crate) fn accelerator(chord: &KeyChord) -> Option<String>;

// app/tauri/src/menu.rs
/// The last bar built and the built menu, kept by Tauri as state.
#[derive(Default)]
pub(crate) struct MenuState { /* Mutex<Option<(NativeMenuBar, tauri::menu::Menu<Wry>)>> */ }

/// What the shell builds, decided without Tauri (so the tests run off the main thread): per menu its title and
/// items, a command as `Planned::Item { id, title, enabled, accelerator }` or `Planned::Check { …, checked }`, a
/// system item as `Planned::System(SystemItem)`, `Planned::Separator`, `Planned::Submenu { title, items }`; and
/// which menu is the window menu (`MenuId::Window`) and which the help menu (`MenuId::Help`).
pub(crate) fn plan_bar(bar: &NativeMenuBar) -> BarPlan;
/// Whether two bars differ only in their items' `enabled` and `checked`.
pub(crate) fn same_shape(old: &NativeMenuBar, new: &NativeMenuBar) -> bool;

/// Sets the app's menu bar: on the main thread (`run_on_main_thread`, the command waits for its result) either
/// builds the plan (`Menu`, `Submenu`, `MenuItem::with_id`, `CheckMenuItem::with_id`, the `PredefinedMenuItem` of
/// each `SystemItem` with the system's own title, separators), sets it with `AppHandle::set_menu` and marks Window
/// and Help with `set_as_windows_menu_for_nsapp` and `set_as_help_menu_for_nsapp`; or, for a bar of the same shape,
/// only calls `set_enabled` and `set_checked` on the items that changed. A failure is `internal`.
#[tauri::command(async)]
pub(crate) fn set_menu(app: AppHandle, state: State<'_, MenuState>, menu: NativeMenuBar) -> Result<(), Refusal>;

// app/tauri/src/events.rs
impl EventForwarder {
    /// Sends one event of the shell's own to the current channel, as the engine's are sent (dropped without one; a
    /// refused send drops the channel).
    pub(crate) fn send(&self, event: Event);
}
```

- **`SystemItem` → `PredefinedMenuItem`**: About `about(None, None)`, Services `services`, Hide `hide`, HideOthers
  `hide_others`, ShowAll `show_all`, Quit `quit`, Undo `undo`, Redo `redo`, Cut `cut`, Copy `copy`, Paste `paste`,
  SelectAll `select_all`, Minimise `minimize`, Zoom the constructor Tauri 2.12.5 gives macOS's Zoom (`maximize`),
  BringAllToFront `bring_all_to_front`, EnterFullScreen `fullscreen`; each with its title `None` (the system's).
- **Menu events**: in `setup`, `app.on_menu_event(|handle, event| …)` hands `Event::MenuActivated { item:
  event.id().0.clone() }` to `handle.state::<EventForwarder>().send(…)`; a predefined item never reaches it.
- **The App menu's title** is the one macOS shows (the app's name); the bar's `core.menu.app` is sent and ignored by
  macOS.

```ts
// app/ui/src/ipc/index.ts
export const setMenu = (menu: NativeMenuBar): Promise<void> => call('setMenu', { menu });

// app/ui/src/state/store.ts
export type CoreSignal = Extract<Event, { type: 'menu-activated' }>;   // plan 02/05 adds nothing: quit ends the app
export type CoreStore = { /* dispatch, getState, subscribe, then: */
  /** Hands each signal event to `listener` as it is dispatched; signals change no state. */
  readonly listen: (listener: (signal: CoreSignal) => void) => () => void;
};

// app/ui/src/logic/use-native-menu.ts (new)
/** A point of the window in logical pixels, from its top-left: where a popup opens. */
export type MenuPoint = { readonly x: number; readonly y: number };
export type NativeMenuApi = {
  /** The command an item id names (`m:` and the command's wire form); `null` for an id that names none. */
  readonly commandOf: (id: string) => KeyCommand | null;
  /** 02/04: pops `items` up at `point` (logical pixels of the window); ids `p:` and the command's wire form. */
  readonly popup: (items: readonly MenuItem[], point: MenuPoint) => void;
  /** 02/04: pops the whole bar up as one menu at the active panel. */
  readonly showBar: () => void;
};
/** Sends the bar (`setMenu`) once the snapshot and the dictionary are loaded and again whenever `snapshot.menu` or
 * the locale changes (an unchanged resolved bar is not sent again); each command item's id is `m:` and its
 * command's wire form, so an activation from an older bar still names what it showed (fix round 2 of 02/03); one
 * bar at a time, the newest waiting, and a refused bar is sent again on the next change. */
export const useNativeMenu = (): NativeMenuApi;

// app/ui/src/logic/use-keymap.ts
type KeymapOptions = { /* onOpenSettings, onShowKeys, paused, then: */ readonly menu: NativeMenuApi };
export type KeymapApi = {
  /** Runs a command as its key would: nothing while paused, while a module view is open or before the snapshot. */
  readonly runCommand: (command: KeyCommand) => void;
};
/** As today, and: listens (`store.listen`) for `menu-activated` and runs `menu.commandOf(item)` through
 * `runCommand` (an unknown id, or any while paused, runs nothing). */
export const useKeymap = (options: KeymapOptions): KeymapApi;
// app/ui/src/app/screen.tsx: const menu = useNativeMenu(); const { runCommand } = useKeymap({ …, menu });
```

(`popup` and `showBar` are declared here and built in 02/04; in this step they do nothing.)

## Tests

- `app/tauri/src/menu/tests.rs`:
  - negative: `plain_chords_get_no_accelerator` (`Enter`, `+`, `a`, `Space`), `a_shift_only_letter_gets_no_accelerator`
    (`⇧a`), `a_shift_only_typing_key_gets_no_accelerator` (`⇧Delete`, `⇧Space`, `⇧Tab`, `⇧Enter`; the controller's
    ruling), `an_option_shift_or_plain_chord_on_a_typing_key_gets_no_accelerator` (`⌥A`, `⌥⇧A`, `⇧Delete`, `A`),
    `a_control_chord_without_command_on_a_typing_key_gets_no_accelerator` (`⌃A`, `⌃K`, `⌃⇧E`, `⌃Enter`; the final
    review's ruling), `a_function_key_beyond_f20_gets_no_accelerator` (`⌘F21`, `F24`),
    `an_unnamed_key_gets_no_accelerator` (`⇧+`), `a_bar_that_changes_a_title_is_not_the_same_shape`.
  - positive: `a_command_or_function_key_chord_gets_its_accelerator` (`⌘A`, `⌃⌘A`, `⌃F5`, `⌥F5`, `F5`),
    `a_shift_only_function_key_gets_its_accelerator` (`⇧F6` → `Shift+F6`),
    `every_preset_chord_gets_its_expected_accelerator` (each binding of the classic and the Mac presets of
    `HotkeysModule`; a literal table of the expected strings, `F2` → `F2`, `⇧F6` → `Shift+F6`, `⇧⌘n` → `Shift+Cmd+N`,
    `⌥⌘Backspace` → `Alt+Cmd+Backspace`, `⌘,` → `Cmd+Comma`, `⌘ArrowUp` → `Cmd+Up`, `⌃Enter` → none since the final
    review), `a_bar_with_every_system_item_plans_each_as_predefined`, `a_toggle_is_planned_as_a_check_item`,
    `window_and_help_are_marked`, `enabled_and_checked_changes_keep_the_shape`, `the_accelerators_parse` (each expected
    string accepted by the accelerator parser Tauri 2.12.5 exposes, without building a menu; if it exposes none, the
    test is left out, the hand check covers it and the conclusions say so — no new dependency is added for it).
- `app/tauri/src/events.rs`: positive `send_forwards_a_shell_event` (`MenuActivated` reaches the channel as
  `{"type":"menu-activated","item":"m3"}`); negative `send_without_a_channel_drops_the_event`.
- `crates/core/src/menu.rs`: positive `a_native_bar_deserializes` (a JSON of each item kind).
- `app/ui/src/ipc/index.test.ts`: positive `sends set_menu with the bar`.
- `app/ui/src/state/store.test.tsx`: positive `a menu-activated reaches the listeners and changes no state`;
  negative `an unsubscribed listener hears nothing`.
- `app/ui/src/logic/use-keymap.test.tsx`: negative `runCommand does nothing while paused`, `runCommand does nothing
  while a module view is open`, `a menu activation of an unknown id runs nothing`, `a menu activation while paused
  runs nothing`; positive `runCommand sends the command of a run-action`, `a menu activation runs the item's
  command`.
- `app/ui/src/logic/use-native-menu.test.tsx`: negative `nothing is sent before the dictionary is loaded`, `an
  unchanged bar is not sent again`, `commandOf of an unknown id is null`, `a bar is not sent while the one before is
  unanswered, and only the newest follows`, `a refused bar is sent again on the next change`; positive `the bar is
  sent resolved, each command item named by its command` (titles in English, `m:{"kind":"open"}` …, the chord
  kept), `an id of an older bar of another shape still runs its own command`, `a menu-changed sends the bar again`,
  `a locale change sends it again`, `commandOf gives an item's command`.

## Checks

- `cargo nextest run -p commander-core -p commander-app`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then `cargo nextest run -p commander-app`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src/ipc src/state src/logic src/app` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`,
  `npx knip`; `npm run test:e2e:ui` (no screenshot changes: the bar is native)
- **By hand** (`npm run dev` in a sandbox, reported for the plan's conclusions): the bar shows File, Edit, Selection,
  Commands, View, Go, Window and Help with the chords of the classic preset; Rename is greyed on the parent row and
  enabled on a file; choosing File › New folder asks for a name; ⇧⌘N on the panels runs New folder once (the page
  handles it, the menu does not run it again); ⇧⌘N typed in the settings' search field does nothing (the menu's
  `menu-activated` is dropped while paused); the Mac preset changes the chords in the bar.

## Docs

`docs/architecture/README.md`, "Menus": the UI words the bar and sends it with `set_menu`, the shell builds it
natively, an activation comes back as `menu-activated` and runs through the keymap's path; only a chord holding ⌘,
or a function key F1–F20, is a key equivalent. "Events and commands": twenty-two commands, `set_menu`; the
event `menu-activated` sent by the shell.

## Commit

`feat(app): the native menu bar`

## Pre-flight

- `MenuPoint` is exported here (`use-native-menu.ts`); 02/04's `panelAnchor` and 03/02's `cursorAnchor` return it.
- `useKeymap`'s options after this step: `{ onOpenSettings, onShowKeys, paused, menu }` (01/07 added `onShowKeys`);
  05/04 adds `onOpenPalette`.
- The screen mounts `useNativeMenu` once and hands its `NativeMenuApi` down (to `useKeymap` here, to `usePanel` in
  03/02); no second instance numbers the items.
