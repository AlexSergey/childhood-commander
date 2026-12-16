# 022/05/03 — The tab

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-14 · **Modules:** core, engine, modules, e2e, app, ui,
docs

What a person presses: a button after each tab that can be ejected, `⌘E`, the File menu and the palette for the active
panel's zone, and the menu of a tab, by a right-click or by the context menu's key, in both kits. The design:
[`../00-design.md`](../00-design.md), "The IPC and the UI" ("Commands", "The button", "The menu"), "Dictionary keys";
agent's calls 2 and 4.

## Consumes

- 05/02: `Engine::act_on_zone`, `ZoneTable::is_acted_on`, the command `act_on_zone`, `actOnZone`, the event in `reduce`.
- 02/02: `ZoneView.volume` (`VolumeView { kind, readOnly, canEject, what }`), `VolumeInfo.acts`, `ZoneTabModel.volume`
  (`VolumeModel`, without `canEject`), `iconForZone`, the tab's lock and bubble in both kits.
- As built: `MenuItem`, `MenuPlace` (`crates/core/src/menu.rs`); `core_commands` (`commands.rs`); `KeyCommand`
  (`keymap.rs`); the presets (`modules/hotkeys/src/presets.rs`); `useNativeMenu`, `useKeymap`, `useZoneTabs`,
  `panel-anchor.ts`, `PanelSlot` (`app/ui/src/app/screen.tsx`); `popup_menu` (`app/tauri/src/menu.rs`).

**Read in the code, 2026-12-14:**

- **`⌘E` is free**: neither preset binds the key `e`, `reserved.rs` does not hold it, and no `SystemItem` of the native
  menu has it as macOS's own key (Undo, Redo, Cut, Copy, Paste, Select All, Hide, Quit, Minimise, full screen).
- **The File menu's last group** is 6 (Trash, Delete); the new one is 7.
- **A right-click on a tab reaches the panel today**: both kits' panel root has an `onContextMenu` that asks for the
  background's menu, and the tabs are inside it. The tab's own handler stops the event.
- **`popup_menu` needs no change**: it builds any `NativeItem`, and a chosen item comes back as `menu-activated` with
  the id the UI gave.
- **`⌃Enter`, the Mac preset's key of the context menu, never reaches the keymap on a focused button**
  (`isButtonActivation`), and would press the tab. `⇧F10` of the classic one does.

## Files

- `crates/core/src/menu.rs` — `MenuItem::ZoneAct`, `zone_menu`, the comment of `ContextPlace`; `keymap.rs` —
  `KeyCommand::EjectZone`; `commands.rs` — its entry; `disks.rs` — `ZoneAct::title`; `texts.rs`, `locales/en.json`.
- `crates/engine/src/menus.rs` — `zone_menu_of`; `engine.rs` — `Engine::zone_menu`.
- `modules/hotkeys/src/presets.rs` — the row and both expected lists.
- `app/tauri/src/commands.rs`, `lib.rs`, `build.rs`, `capabilities/default.json`, `tests/bindings.rs`.
- `app/ui/src/ipc/` (the bindings generated, `commands.ts`, `index.ts`, `index.test.ts`);
  `app/ui/src/logic/{models.ts,use-zone-tabs.ts,use-native-menu.ts,use-keymap.ts,panel-anchor.ts}` and their tests;
  `app/ui/src/app/screen.tsx`; `app/ui/src/locales/en.json`.
- `app/ui/src/themes/modern/{zone-tabs.tsx,zone-tabs.css,zone-tabs.test.tsx,icons.tsx,icons.test.tsx,modern.test.tsx}`;
  `app/ui/src/test/plain-kit/index.tsx`; `app/ui/src/app/kit-swap.test.tsx`.
- `app/ui/e2e/eject.spec.ts` (new), `e2e/sandbox-cases.ts`, `e2e/fixtures/browse.ts`; the screenshots that change.
- `crates/e2e/tests/it/sandboxes/run.rs` — the core call of the key; the goldens.
- `docs/architecture/README.md`.

## Produces

### The core

```rust
// crates/core/src/menu.rs, MenuItem
/// An act on a zone, in the menu of its tab: a command of the keymap cannot name a zone of this session.
ZoneAct { act: ZoneAct, zone: ZoneId, title: Text, enabled: bool },

/// Pure: the menu of a zone's tab, its acts in the order the zone offers them.
pub fn zone_menu(zone: ZoneId, acts: &[ZoneAct], enabled: bool) -> Vec<MenuItem>;

// crates/core/src/disks.rs
impl ZoneAct { /// `core.zone-act.<act>`.
    pub fn title(self) -> Text; }

// crates/core/src/keymap.rs, KeyCommand
/// The UI ejects the active panel's zone (`act_on_zone`); the engine never receives it.
EjectZone,

// crates/engine/src/engine.rs
/// The menu of `zone`'s tab: what can be done to it, nothing for a zone that offers no act. `UnknownZone`. It changes
/// nothing: neither the active panel nor a cursor.
pub fn zone_menu(&self, zone: ZoneId) -> Result<Vec<MenuItem>, CommandError>;
```

On the wire: `{ "kind": "zone-act", "act": "eject", "zone": 4, "title": { "key": "core.zone-act.eject", "args": {} },
"enabled": true }`, and the command `{ "kind": "eject-zone" }`.

- `enabled` is false only while something is being done to the zone. An operation on it leaves the item enabled: the
  refusal names the operation, a grey item says nothing.
- The core command: `id` `eject-zone`, `Applies::Anywhere`, `MenuPlace::new(MenuId::File, 7, 0)`, no context menu, after
  `cancel-sizing` in the list. On a zone without the act the core refuses it in words (`zone-act-not-offered`).
- The presets: `row(KeyCommand::EjectZone, &[("e", COMMAND)], &[("e", COMMAND)])` after the context menu's row.

| Key | English |
| --- | --- |
| `core.zone-act.eject` / `.unmount` / `.mount` | Eject / Unmount / Mount |
| `core.command.eject-zone.name` | Eject |
| `core.command.eject-zone.description` | Eject the disk the panel shows. |
| `ui.zone.eject` | Eject {name} |

### The IPC and the logic

- The command `zone_menu { zone }` → `MenuItem[]`, after `context_menu`; `zoneMenu(zone: ZoneId): Promise<MenuItem[]>`.
  Thirty-nine commands become **forty**.

```ts
// app/ui/src/logic/models.ts, ZoneTabModel gains
/** Ejects the place; `null` when it cannot be. `label` names it: "Eject CARD". */
readonly eject: null | { readonly label: string; readonly run: () => void };
/** Pops the place's own menu up at the point. */
readonly menu: (point: MenuPoint) => void;

// app/ui/src/logic/use-zone-tabs.ts
export const useZoneTabs = (panel: PanelId, popup: NativeMenuApi['popup']): readonly ZoneTabModel[];

// app/ui/src/logic/use-native-menu.ts
export type ZoneActChoice = { readonly act: ZoneAct; readonly zone: ZoneId };
// NativeMenuApi gains
/** The act on a zone that an item id names (`z:` and its wire form); `null` for any other id. */
readonly zoneActOf: (id: string) => null | ZoneActChoice;

// app/ui/src/logic/panel-anchor.ts
/** The tab of a place that `target` is in: its zone, and the point under it where its menu opens; `null` elsewhere. */
export const zoneTabAt = (target: EventTarget | null): null | { readonly point: MenuPoint; readonly zone: ZoneId };
```

- `wordItem` turns a `zone-act` into a native `command` item: the id `z:{"act":"eject","zone":4}`, no chord, no check.
  `zoneActOf` takes only the three acts and a whole number, so a foreign id runs nothing. A menu that stays open while
  the disk goes names a zone that no longer is: the core answers `unknown-zone`.
- `useKeymap` runs a chosen item of either kind through one function: nothing while paused, the open breakdown closed
  first (the rule of `runCommand`). `eject-zone` sends `actOnZone(snapshot[active].zone, 'eject')` and is in
  `ONCE_PER_PRESS`: a held key asks once.
- **The context menu's key on a tab**: before `isAppKey`, when `zoneTabAt(event.target)` is a tab and the chord pressed
  is bound to `context-menu`, the default is prevented (so `⌃Enter` does not press the tab) and `zone_menu` of that tab
  pops up under it. Any other key goes its way of today.
- `eject` is made where `zone.volume?.canEject` is true. `menu` and `eject.run` go through `useSend`, so a refusal is
  shown in the notice line.

### The kits

Both kits mark each tab with `data-zone={tab.id}`; `kit/contract.ts` says so, as it does of `data-panel`.

- **The right-click** on a tab: `preventDefault`, `stopPropagation`, `tab.menu({ x: clientX, y: clientY })`. A zone
  without acts pops up nothing, and never the panel's menu.
- **The button**, when `tab.eject` is not `null`: a
  `<button type="button" tabIndex={-1} aria-label={label} title={label}>` beside the tab's, never in it, with the new
  icon `eject`. Its press does not take the focus (`onMouseDown` prevented, as the column headers do) and does not open
  the place.
- The modern kit puts a tab and its button in a `<span className="mk-zone-slot" role="presentation">`, one grid item of
  `.mk-track`; the current one's highlight covers both. The arrows, Home and End still go from tab to tab. In a narrow
  panel the name is cut first and the button stays whole. Tokens only, no new colour.

## Tests

- `crates/core/src/menu.rs`, negative: `a_zone_without_acts_has_an_empty_menu`. Positive:
  `the_menu_of_a_zone_names_it_in_each_item`, `a_zone_act_serializes_with_its_zone`. `commands.rs`: the list, the place,
  `eject_is_the_last_of_the_file_menu`. `keymap.rs`: the new command's wire form.
- `modules/hotkeys`: both expected lists gain `pair("⌘E", &KeyCommand::EjectZone)`; the tests that no chord is bound
  twice or reserved stay as they are.
- `crates/engine/tests/it/context_menu.rs`, negative: `the_menu_of_an_unknown_zone_is_refused`,
  `the_menu_of_the_startup_disk_is_empty`, `a_zone_being_ejected_has_its_items_disabled`,
  `a_zones_menu_moves_no_cursor_and_no_focus`. Positive: `a_card_offers_eject_and_unmount`.
- `app/tauri/src/commands.rs`, negative: `zone_menu_refuses_an_unknown_zone`.
- `app/ui/src/logic`: `use-native-menu.test.tsx`, negative `names no act for a foreign id`, `names no act for an unknown
  act or a broken number`, positive `names a zone act by its zone`; `use-keymap.test.tsx`, negative `runs no zone act
  while paused`, `asks to eject once while the key is held`, `leaves Enter on a tab to the tab`, positive `sends
  act_on_zone for eject-zone with the active panel's zone`, `pops up the tab's menu for the context menu's key` (`⇧F10`
  and `⌃Enter`), `runs a chosen zone act`; `use-zone-tabs.test.tsx`, negative `has no eject for a place that cannot be
  ejected`, `says a refused eject in the notice`, positive `ejects its own place, not the active one`.
- `themes/modern/zone-tabs.test.tsx`, negative: `shows no button for a place that cannot be ejected`, `a right-click on
  a tab does not ask for the panel's menu`, `the button is not in the tab order`, `the button does not open the place`.
  Positive: `the button names its place`, `a right-click asks for the tab's menu at the pointer`, `the arrows go from
  tab to tab over the buttons`.
- `app/kit-swap.test.tsx`, positive: both kits send the same for the button, the right-click and the key.
- `app/ui/e2e/eject.spec.ts`, by the keyboard alone but for the last, negative: `an eject in use says what runs`,
  `an eject macOS refuses names the program`. Positive: `Command+E ejects the panel's disk and the panel goes home`,
  `the context menu's key on a tab offers Eject and Unmount`, `a right-click on a tab pops up its menu`. One screenshot
  of a row with a card and its button, in each theme the specs draw.

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-module-hotkeys -p commander-app`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`; `UPDATE_GOLDEN=1 npm run test:e2e:core`, the
  diff read: only the menu's new item, the new binding and the key editor's new row (`fixtures/golden/menu-bar-*.json`,
  `fixtures/sandboxes/golden/`); then `npm run test:e2e:core`
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `npm run lint:ts`,
  `npm run lint:code`, `npx knip`, `npm run test:ui`, `npm run test:e2e:ui`; every rewritten picture opened

## Docs

- `docs/architecture/README.md`: "Events and commands" (`zone_menu`, the number of commands, the item `zone-act` and the
  ids `z:`, the command `eject-zone`), "UI" (the button, the tab's menu, its key, `data-zone`).

## Commit

`feat(ui): a disk is ejected from its tab`

**It lands as two commits, each a task of its own:**

| Part | What | Commit |
| --- | --- | --- |
| **A** | `KeyCommand::EjectZone` with its entry, its place in the File menu, the presets, `eject-zone` in `useKeymap`; `ZoneTabModel.eject` and the button in both kits; the goldens of the menu bar and the key editor; the first three of `eject.spec.ts` | `feat(ui): a disk is ejected from its tab` |
| **B** | `MenuItem::ZoneAct`, `zone_menu`, `ZoneAct::title` with its three keys, `Engine::zone_menu`, the command, `zoneActOf`, `zoneTabAt`, `data-zone`, `ZoneTabModel.menu`, the right-click and the key on a tab; the last two of `eject.spec.ts` | `feat(ui): the menu of a zone's tab` |

Each test goes with what it tests; each part changes the bindings, the fixtures and the goldens of its own.

## Pre-flight

- `useZoneTabs` gets its second argument, `popup`, in part B.
- In part A a right-click on a tab still opens the panel's menu, as today.
- The goldens of the menu bar change in A alone: `zone_menu` is in no golden.
