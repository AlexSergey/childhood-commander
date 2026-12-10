# 021/03/02 — The right-click and ⇧F10

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** ui, e2e, docs

The UI opens the context menu: a right-click (a ⌃-click is a right-click on macOS: the page gets `contextmenu`) on a
row asks `contextMenu(panel, entry)`, on the panel's background `contextMenu(panel, null)`, and pops the answer up at
the pointer through plan 02's popup; the keymap's `context-menu` command (⇧F10 classic, ⌃Enter Mac) asks for the
cursor's entry of the active panel and pops it up under the cursor's row. A chosen item comes back as
`menu-activated` and runs through `runCommand` (02/03), dropped while the keymap is paused. The design:
[`../00-design.md`](../00-design.md), "The context menu", "Implementation" ("The UI": `use-keymap.ts`, the kit);
agent's call 5.

## Consumes

- 03/01: `contextMenu(panel: PanelId, entry: EntryId | null): Promise<MenuItem[]>` (`app/ui/src/ipc/index.ts`); the
  engine moves the cursor and activates the panel before it answers.
- 01/02 and 01/03: `KeyCommand` `{ kind: 'context-menu' }` in the bindings; the snapshot's keymap binds ⇧F10 (classic)
  and ⌃Enter (Mac) to it; `commandFor` in `app/ui/src/logic/use-keymap.ts` has a placeholder case for it (no command).
- 02/03: `useNativeMenu` (`app/ui/src/logic/use-native-menu.ts`): `NativeMenuApi.popup(items, point: MenuPoint)`
  names each item `p:` and its command's wire form and calls `popupMenu`; `useKeymap` runs the chosen id's command
  through `runCommand` on
  `menu-activated`, dropped while paused; `MenuPoint` (`{ readonly x: number; readonly y: number }`, logical pixels
  from the window's top-left) exported from the same file; `useKeymap({ …, menu })`, whose `commandFor` reaches
  `menu.popup`; the screen mounts `useNativeMenu` once.
- 02/04: `panelAnchor(panel): MenuPoint` in `app/ui/src/logic/panel-anchor.ts` (the element `[data-panel="<id>"]`);
  every kit's panel root carries `data-panel` (written in `kit/contract.ts`).
- The UI as built: `usePanel` (`app/ui/src/logic/use-panel.ts`, `send`), `PanelModel` (`logic/models.ts`), the kit's
  `EntryRowProps` (`kit/contract.ts`), the modern `EntryRow` and `Panel` (`themes/modern/entry-row.tsx`, `panel.tsx`),
  the plain test kit (`test/plain-kit/index.tsx`); e2e `core-mock.ts` (`answering`, `coreCalls`, `pushEvent`),
  `open-browse.ts`, `fixtures/browse.ts` (`browseSnapshot`, `NOTES`, `README`, the keymap `KEYMAP`, which holds ⇧F10
  since plan 01).

## Files

- `app/ui/src/logic/models.ts` — `PanelModel.contextMenu` (below).
- `app/ui/src/logic/use-panel.ts` — `usePanel(panel, popup)` and `contextMenu`; `app/ui/src/logic/use-panel.test.tsx`
  — its tests; `app/ui/src/app/screen.tsx` — `PanelSlot` gets `popup` (`menu.popup` of the screen's one
  `useNativeMenu`) and passes it to `usePanel`.
- `app/ui/src/logic/panel-anchor.ts` (02/04's) — `cursorAnchor`; `app/ui/src/logic/panel-anchor.test.ts` — its
  tests.
- `app/ui/src/logic/use-keymap.ts` — `case 'context-menu'`; `app/ui/src/logic/use-keymap.test.tsx` — its tests.
- `app/ui/src/kit/contract.ts` — `EntryRowProps.onMenu`.
- `app/ui/src/themes/modern/entry-row.tsx`, `panel.tsx` — `onContextMenu`; `panel.test.tsx` — the tests below.
- `app/ui/src/test/plain-kit/index.tsx` — the same two handlers.
- `app/ui/e2e/context-menu.spec.ts` (new) — below.

## Produces

```ts
// app/ui/src/logic/models.ts
export type PanelModel = {
  // … as today, then:
  /** Asks the core for the context menu of `entry` (`null`: the background) and pops it up at `point`. */
  readonly contextMenu: (entry: EntryId | null, point: MenuPoint) => void;
};

// app/ui/src/kit/contract.ts
export type EntryRowProps = {
  // … as today, then:
  /** A right-click on the row, at the pointer (the page's coordinates). */
  readonly onMenu: (point: MenuPoint) => void;
};

// app/ui/src/logic/panel-anchor.ts
/** Where the keymap's context menu opens: the bottom-left corner of `panel`'s cursor row
 * (`[data-panel="<panel>"] [role="option"][aria-selected="true"]`), else the panel's top-left, else the window's. */
export const cursorAnchor = (panel: PanelId): MenuPoint;

// app/ui/src/logic/use-panel.ts
export const usePanel = (panel: PanelId, popup: NativeMenuApi['popup']): null | PanelModel;
// in the model:
contextMenu: (entry, point): void => {
  send(async () => {
    popup(await contextMenu(panel, entry), point);
  });
},

// app/ui/src/logic/use-keymap.ts, commandFor
case 'context-menu': {
  return async (): Promise<void> => {
    menu.popup(await contextMenu(active, cursor), cursorAnchor(active));
  };
}
```

- The kits: a row's `onContextMenu` calls `event.preventDefault()`, `event.stopPropagation()` and `onMenu({ x:
  event.clientX, y: event.clientY })`; the panel's outer element's `onContextMenu` calls `event.preventDefault()` and
  `panel.contextMenu(null, { x: event.clientX, y: event.clientY })`. A right-click never calls `toggleSelect` and
  never `moveCursorTo`: the core moves the cursor (03/01).
- `usePanel` gets `popup` as its second argument (the screen's one `useNativeMenu`); a refused `contextMenu`
  (`unknown-entry` for a row that just went stale) is a refusal like any other (`send`): no popup.
- An empty answer pops nothing up.

## Tests

- `app/ui/src/logic/use-panel.test.tsx`, negative `a refused context menu pops nothing up` (`contextMenu` refused
  `unknown-entry` → no `popup_menu` call, the refusal's text is the notice); positive `the context menu of a row is
  asked and popped up at the point` (`context_menu` with `{ entry: 3, panel: 'left' }`, then `popup_menu` with the
  resolved items and `{ x: 40, y: 120 }`), `the background's menu is asked with a null entry`.
- `app/ui/src/logic/panel-anchor.test.ts`, negative `without a panel element it is the window's top-left`; positive
  `it is the bottom-left of the active panel's cursor row`, `without a cursor row it is the panel's top-left`.
- `app/ui/src/logic/use-keymap.test.tsx`, negative `sends nothing for Shift+F10 while paused`; positive `Shift+F10 asks
  the cursor's context menu and pops it up under the row`, `Shift+F10 on an empty folder asks the background's menu`.
- `app/ui/src/themes/modern/panel.test.tsx`, negative `a right-click on a row does not select it or move the cursor
  by itself` (no `toggleSelect`, no `moveCursorTo`); positive `a right-click on a row asks its menu at the pointer`,
  `a right-click on the background asks the background's menu`.
- `app/ui/e2e/context-menu.spec.ts` (cursor on `notes.txt`; `contextMenu` answered with the items of a file, `[open,
  separator, copy (F5), …, trash (F8), delete (⇧F8)]`, `copy` disabled in one test), `describe('negative cases')`:
  `a right-click keeps the selection` (`readme.md` selected, a right-click on it → no `toggle_select` sent, the row
  still `[data-selected]`), `a disabled item is sent disabled` (`popup_menu`'s `menu.items` holds `copy` with
  `enabled: false`), `no choice runs nothing` (no `menu-activated` pushed → no `run_action` sent);
  `describe('positive cases')`: `a right-click on a row asks its menu and pops it up at the pointer`
  (`context_menu` with `{ entry: NOTES.id, panel: 'left' }`; `popup_menu` with the titles in English, the chords,
  `x` and `y` near the click), `choosing an item runs it` (the mock pushes `{ type: 'menu-activated', item: 'p2' }` →
  `run_action` with `file-operations.copy` on `left`), `Shift+F10 pops the cursor's menu under its row`, `a right-click
  on the empty part of the list asks the background's menu` (`{ entry: null, panel: 'left' }`).

## Checks

- `npx vitest run src/logic src/themes/modern src/test` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`,
  `npx knip`
- `npm run test:e2e:ui` (no screenshot changes: the native menu is not drawn in the page)

## Docs

- `docs/architecture/README.md`, "UI": the right-click and the keymap's `context-menu` ask the core and pop the
  answer up natively; a kit's rows and panel call `onMenu` and `contextMenu`; every kit's panel carries `data-panel`.

## Commit

`feat(ui): the right-click and Shift+F10 open the context menu`

## Pre-flight

- The anchors share one file, `logic/panel-anchor.ts` (02/04's `panelAnchor`, this step's `cursorAnchor`), and one
  point type, 02/03's `MenuPoint`; `data-panel` is already on every kit's panel root since 02/04.
- `usePanel` takes the screen's `popup` as an argument instead of mounting a second `useNativeMenu`, so the `p:`
  ids `menu-activated` echoes are the ones `useKeymap` resolves.
