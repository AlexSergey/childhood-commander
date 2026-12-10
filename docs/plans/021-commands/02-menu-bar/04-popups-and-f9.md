# 021/02/04 — Popups and F9

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** app, ui, e2e, docs

A menu can pop up at a point of the window: the shell's `popup_menu` builds a native menu the same way as the bar and
shows it with `popup_menu_at`; a chosen item comes back as `menu-activated` like the bar's. F9 (`show-menu`, the
classic preset) pops the whole bar up as one menu at the active panel's top-left corner: macOS gives no way to open
the menu bar itself. The user menu (F2) and the context menu (⇧F10) use the same popup in plans 03 and 04. The design:
[`../00-design.md`](../00-design.md), "Implementation", "The shell" ("Popups"), "The UI" (`use-keymap.ts`:
`show-menu`; `use-native-menu.ts`: `popup`); decision 10; agent's call 7.

## Consumes

02/03: `NativeItem`, `NativeMenu`, `plan_bar`'s item planning and `build`'s item building (`app/tauri/src/menu.rs`),
`MenuActivated` through `on_menu_event`, `useNativeMenu` (`commandOf`, the declared `popup` and `showBar`),
`useKeymap`'s `menu` option and `runCommand`. 02/02: `snapshot.menu`. 01/02: `KeyCommand::ShowMenu`. 01/04: F9 bound
to `show-menu`. As built: `kit/contract.ts` (`PanelProps`), `themes/modern/panel.tsx`, `test/plain-kit/index.tsx`.

## Files

- `app/tauri/src/menu.rs` — `popup_menu`, `plan_items` (the part of `plan_bar` that plans one list of items, now
  shared); `app/tauri/src/menu/tests.rs` — the tests below.
- `app/tauri/src/lib.rs` — `menu::popup_menu` in the handler list; `build.rs` — `"popup_menu"`;
  `capabilities/default.json` — `"allow-popup-menu"`.
- `app/ui/src/ipc/commands.ts` — `popupMenu: 'popup_menu'`; `ipc/index.ts` — `popupMenu`; `ipc/index.test.ts`;
  `ipc/mock.ts`.
- `app/ui/src/logic/use-native-menu.ts` — `popup`, `showBar`; `app/ui/src/logic/panel-anchor.ts` (new) — `panelAnchor`;
  tests.
- `app/ui/src/logic/use-keymap.ts` — `case 'show-menu'` → `menu.showBar()`; its test.
- `app/ui/src/kit/contract.ts` — the doc of `PanelProps`: the kit's panel root carries `data-panel` (the panel's id);
  `app/ui/src/themes/modern/panel.tsx` and `app/ui/src/test/plain-kit/index.tsx` — the attribute.
- `app/ui/e2e/core-mock.ts` — `popupMenu` among the answered commands; `app/ui/e2e/menu.spec.ts` (new).

## Produces

```rust
// app/tauri/src/menu.rs
/// Pops `menu`'s items up in the main window at the logical point (`x`, `y`): built on the main thread as the bar's
/// items are (`Menu::with_items`), shown with `popup_menu_at(&menu, LogicalPosition::new(x, y))`; waits for the
/// build, not for a choice. `menu.id` and `menu.title` are not shown. A failure is `internal`.
#[tauri::command(async)]
pub(crate) fn popup_menu(app: AppHandle, menu: NativeMenu, x: f64, y: f64) -> Result<(), Refusal>;
```

```ts
// app/ui/src/ipc/index.ts
export const popupMenu = (menu: NativeMenu, x: number, y: number): Promise<void> => call('popupMenu', { menu, x, y });

// app/ui/src/logic/panel-anchor.ts (new)
/** The point a menu of `panel` pops up at: 8 logical pixels inside the top-left corner of the element marked
 * `data-panel={panel}`; the window's 8, 8 when none is drawn. (03/02 adds `cursorAnchor` to this file.) */
export const panelAnchor = (panel: PanelId): MenuPoint;

// app/ui/src/logic/use-native-menu.ts
// popup(items, point): resolves `items` (titles by tText) into a NativeMenu `{ id: 'commands', title: '', items }`,
//   leaving out the `system` items (they act on the app, the bar keeps them) and the separators they leave first,
//   last or doubled; names each command item `p:` and its command's wire form (as the bar's `m:`: a stale id never
//   resolves to another command) and calls popupMenu.
//   An empty popup is not shown.
// showBar(): popup of one submenu per menu of `snapshot.menu.menus` (its title, its items) at
//   panelAnchor(snapshot.active).
```

- **The kit contract**: the element that holds a panel (`kit.Panel`'s root) carries `data-panel="left"` or
  `"right"`; the logic finds the anchor through it, never through a kit's class name.
- **F9** in the classic preset (`show-menu`) → `menu.showBar()`; nothing is sent to the core. In the Mac preset F9 is
  unbound. While paused nothing pops up.
- **`menu.id`** of a popup is ignored by the shell; the UI sends `commands` (a `MenuId` is required by the shape).

## Tests

- `app/tauri/src/menu/tests.rs`: negative `a_popup_plans_no_window_or_help_menu`; positive
  `a_popup_plans_its_items_as_the_bar_does` (a submenu, a check item, an accelerator).
- `app/ui/src/ipc/index.test.ts`: positive `sends popup_menu with the menu and the point`.
- `app/ui/src/logic/panel-anchor.test.ts`: negative `without the panel's element the window's corner is used`;
  positive `the anchor is inside the panel's corner`.
- `app/ui/src/themes/modern/panel.test.tsx`: positive `the panel carries data-panel`.
- `app/ui/src/logic/use-native-menu.test.tsx`: negative `a popup leaves the system items out`, `an empty popup is not
  shown`; positive `showBar pops up one submenu per menu at the active panel`, `a popup names its items by their
  commands`,
  `commandOf finds a popup item's command`.
- `app/ui/src/logic/use-keymap.test.tsx`: negative `F9 while paused pops nothing up`; positive `show-menu calls
  showBar and sends nothing to the core`.
- `app/ui/e2e/menu.spec.ts` (mocked core, keyboard only): `describe('negative cases')`: `F9 while the settings are
  open pops nothing up`; `describe('positive cases')`: `F9 pops the bar up at the active panel` (`popup_menu` sent
  with submenus File … Help, the point inside the left panel; Tab then F9 → inside the right one), `an activation of a
  popup item runs its command` (the mock pushes `menu-activated` with the id of File › New folder → `run_action`
  `file-operations.make-folder` on the active panel).

## Checks

- `cargo nextest run -p commander-app`; `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --all --check`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings` (no type changes; the file stays the same),
  then `cargo nextest run -p commander-app` (the config test: handler = manifest = capability = `COMMANDS`)
- `npx vitest run src/ipc src/logic src/themes/modern/panel.test.tsx` (in `app/ui`), `npm run lint:ts`,
  `npm run lint:code`, `npx knip`
- `npm run test:e2e:ui` (no screenshot changes: `data-panel` draws nothing)
- **By hand** (reported to the controller for the plan's conclusions): F9 in the app pops the menu up at the active
  panel, the arrows move in it, Enter runs the item, Escape closes it with nothing run.

## Docs

`docs/architecture/README.md`: "Menus" — popups (`popup_menu`), F9; "Events and commands" — twenty-three commands,
`popup_menu`; "UI" — the kit's panel root carries `data-panel`.

## Commit

`feat(app): pop menus up; F9 shows the menu bar's commands`

## Pre-flight

- `app/ui/e2e/menu.spec.ts` is the one spec of the menus: 06/02 adds its remaining flows to this file (no second
  `menus.spec.ts`); F10's flow stays in 02/05's `quit.spec.ts`.
- `panelAnchor` lives in `logic/panel-anchor.ts`; 03/02 puts `cursorAnchor` beside it (no `menu-anchor.ts`).
