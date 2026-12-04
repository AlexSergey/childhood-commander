# 002/05/03 — The logic: theme-free hooks

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** ui

`src/logic/`: what each element does, as data and callbacks, the same for every theme. A kit only binds them to its
drawing. Texts are resolved here, so kits get strings. The design: [`../00-design.md`](../00-design.md), "Themes: the
kit" (`logic/`); decision 1.

## Consumes

Step 02: `useCore`, `send`, `CoreState`; step 01: the command functions; plan 04/03: `useI18n`; plan 01/09:
`PanelId`, `EntryKind`, `KeyChord`, `KeyCommand`, `Modifier`, `ZoneKind`, `Tone`.

## Files

- `app/ui/src/logic/models.ts` — the models below (the types the kit contract of step 04 uses).
- `app/ui/src/logic/use-panel.ts` — `usePanel(panel)`.
- `app/ui/src/logic/use-zone-tabs.ts` — `useZoneTabs(panel)`.
- `app/ui/src/logic/use-action-bar.ts` — `useActionBar()`.
- `app/ui/src/logic/use-module-views.ts` — `useModuleViews()`.
- `app/ui/src/logic/use-operation.ts` — `useOperation()`.
- `app/ui/src/logic/use-notice.ts` — `useNotice()`: the state's `notice` resolved to a string.
- `app/ui/src/logic/use-keymap.ts` — `useKeymap()`, `matches(event, chord)`.
- `app/ui/src/logic/index.ts` — the folder's exports.
- `app/ui/src/locales/en.json` — the texts the models need: `ui.panel.free-space` (`{free}`, `{total}`) and
  `ui.operation.running` (`{done}`, `{total}`), the label of a running operation.
- `app/ui/src/test/fixtures.ts` — extended (created by step 05/02) with a running operation and an open module view.
- Tests next to each file, on `mockCore` and a store with the fixture snapshot.

## Produces

```ts
export type EntryModel = { readonly id: number; readonly name: string; readonly kind: EntryKind;
                           readonly size: string; readonly atCursor: boolean; readonly selected: boolean };
export type PanelModel = {
  readonly id: PanelId; readonly active: boolean; readonly path: readonly string[];
  readonly entries: readonly EntryModel[]; readonly status: string; readonly loading: boolean;
  readonly freeSpace: string | null;      // the zone's `Space` as `ui.panel.free-space`: "59.87 GB free of 494.38 GB"
  readonly activate: () => void; readonly moveCursorTo: (entry: number) => void;
  readonly open: (entry: number) => void; readonly toggleSelect: (entry: number) => void;
};
export type ZoneTabModel = { readonly id: number; readonly kind: ZoneKind; readonly name: string;
                             readonly current: boolean; readonly open: () => void };
export type ActionModel = { readonly id: string; readonly key: string | null; readonly name: string;
                            readonly description: string; readonly run: () => void };
export type ModuleViewModel = { readonly id: number; readonly title: string; readonly body: ViewBodyModel;
                                readonly close: () => void };
export type ViewBodyModel =
  | { readonly kind: 'text'; readonly text: string }
  | { readonly kind: 'list'; readonly items: readonly string[] }
  | { readonly kind: 'progress'; readonly label: string; readonly done: number; readonly total: number | null }
  | { readonly kind: 'confirm'; readonly question: string; readonly items: readonly string[];
      readonly confirm: string; readonly tone: Tone; readonly answer: () => void };
/** `label`: `ui.operation.running` with the progress's items done and total. */
export type OperationModel = { readonly label: string; readonly done: number; readonly total: number | null;
                               readonly cancel: () => void };

export const usePanel: (panel: PanelId) => PanelModel | null;          // null before the snapshot
export const useZoneTabs: (panel: PanelId) => readonly ZoneTabModel[];
export const useActionBar: () => readonly ActionModel[];               // the action's key as "F2", "⇧F6"
export const useModuleViews: () => readonly ModuleViewModel[];
export const useOperation: () => OperationModel | null;
export const useNotice: () => string | null;            // the core's text of the last refusal or failed action
/** Binds a `keydown` listener on `window`; a matched chord sends its command on the active panel. */
export const useKeymap: () => void;
export const matches: (event: KeyboardEvent, chord: KeyChord) => boolean;
```

Key commands map to the existing commands: `move-cursor` → `moveCursor(active, to)`, `toggle-select` →
`toggleSelect(active, cursor)`, `open` → `openEntry(active, cursor)`, `switch-panel` → `activatePanel(other)`,
`run-action` → `runAction(action, active)`. A matched key calls `preventDefault`; an unmatched key is left alone; a
key typed into an `input` or `textarea` is never matched; **while a module view is open (the state's `views` not
empty) nothing is matched**, because a modal `<dialog>` does not stop `keydown` from reaching `window`.

## Tests

- Negative: `usePanel is null before the snapshot`, `an unbound key sends nothing`, `a key in a text field sends
  nothing`, `a chord with a missing modifier does not match`, `toggle-select without a cursor sends nothing`,
  `a refused command shows in the state, not as an exception`, `a key while a module view is open sends nothing`.
- Positive: `the panel model marks the cursor and the selection`, `clicking an entry moves the cursor to it`,
  `Enter opens the entry under the cursor`, `Tab activates the other panel`, `F2 runs the bound action on the active
  panel`, `Space matches the chord written Space`, `zone tabs mark the panel's zone and open another`,
  `module views resolve their texts`, `the operation model cancels its operation`,
  `the operation label comes from ui.operation.running`, `the notice resolves the refusal's text`.

## Checks

- `npx vitest run src/logic` (in `app/ui`)
- `npm run lint:ts`, `npm run lint:code`

## Docs

None.

## Commit

`feat(ui): theme-free hooks for panels, zones, actions, views and keys`

## Notes from the implementation

- Beyond the step: `use-send.ts` (every command through the state's `send`) and `key-label.ts` (`F2`, `⇧F6`). An unknown
  operation total is a UI key (`ui.operation.total-unknown`), not a literal.
- No key is matched while a module view is open; select, textarea and contenteditable elements count as text fields.
