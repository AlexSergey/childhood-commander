# 002/05/02 — The state: the client's view of the core

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** ui

`src/state/`: subscribes to the events, holds the last snapshot and the views the core sent, the dictionary and the
last refusal; sends nothing on its own beyond the start. The UI owns only what changes nothing for a command. The
design: [`../00-design.md`](../00-design.md), "Themes: the kit" (`state/`), "The panels' model lives in the core";
decision 1.

## Consumes

Step 01: the IPC functions, `CommandRefused`; plan 01/09: `AppInfo`, `Snapshot`, `Event`, `Dictionary`, `ModuleView`,
`ViewId`, `OperationProgress`, `OperationOutcome`, `Refusal`, `Text`.

## Files

- `app/ui/src/state/core-state.ts` — `CoreState`, `initialState`.
- `app/ui/src/state/reduce.ts` — `reduce(state, action)`, pure.
- `app/ui/src/state/store.ts` — `createCoreStore`, `CoreStore`, `CoreContext`, `useCore(selector)`.
- `app/ui/src/state/connect.ts` — `connectCore(store)`: subscribe first, then `hello(navigator.languages)`, then
  `getDictionary(snapshot.locale)` and `getAppInfo()`; once per store, even under React's `StrictMode`; a
  `locale-changed` event loads the new dictionary.
- `app/ui/src/test/fixtures.ts` — created here: a two-panel `Snapshot` (a folder and files in the left panel, the
  cursor on the folder), a small `Dictionary`, and the events the tests push. Later steps (05/03, 05/06) extend it.
- Tests next to each file.

## Produces

```ts
export type OpenView = { readonly id: ViewId; readonly module: string; readonly content: ModuleView };
export type RunningOperation = { readonly id: OperationId; readonly progress: OperationProgress };
export type CoreState = {
  readonly appInfo: AppInfo | null;               // the window's title
  readonly snapshot: Snapshot | null;              // panels, zones, keymap, actions, locale, theme
  readonly dictionary: Dictionary | null;
  readonly views: readonly OpenView[];             // in the order shown
  readonly operation: RunningOperation | null;
  readonly lastOutcome: OperationOutcome | null;
  readonly refusal: Refusal | null;                // the last refused command, until the next command succeeds
  /** What the UI must tell the user: a refused command's text or a failed action's reason (`action-failed`); cleared
   *  by the next successful command. The screen draws it (steps 05/03–05/06). */
  readonly notice: Text | null;
};
export type Action =
  | Event
  | { readonly type: 'app-info-loaded'; readonly info: AppInfo }
  | { readonly type: 'snapshot-loaded'; readonly snapshot: Snapshot }
  | { readonly type: 'dictionary-loaded'; readonly dictionary: Dictionary }
  | { readonly type: 'command-refused'; readonly refusal: Refusal }
  | { readonly type: 'command-done' };
export const reduce: (state: CoreState, action: Action) => CoreState;

export type CoreStore = { readonly getState: () => CoreState; readonly dispatch: (action: Action) => void;
                          readonly subscribe: (listener: () => void) => () => void };
export const createCoreStore: () => CoreStore;
export const useCore: <T>(selector: (state: CoreState) => T) => T;
export const connectCore: (store: CoreStore) => Promise<void>;
/** Sends a command, records its refusal or clears the last one. The only way `logic/` sends commands. */
export const send: (store: CoreStore, command: () => Promise<void>) => Promise<void>;
```

Every `Event` variant has a branch (`switch` with `@typescript-eslint/switch-exhaustiveness-check`): an event before
the snapshot is ignored (the snapshot that follows holds it).

## Tests

- Negative: `ignores a panel event before the snapshot`, `ignores a view-closed of an unknown view`,
  `keeps the snapshot when a command is refused and records the refusal and its notice`,
  `connects once under StrictMode`,
  `keeps waiting when the core does not answer hello`.
- Positive: `replaces a panel on panel-changed`, `moves the active panel`, `replaces the zones`,
  `adds a view on module-shows and removes it on view-closed`, `tracks an operation from progress to finished`,
  `updates the theme and the locale`, `loads the new dictionary on locale-changed`, `subscribes before hello`,
  `action-failed sets the notice to its reason`, `a successful command clears the notice`.

## Checks

- `npx vitest run src/state` (in `app/ui`)
- `npm run lint:ts`, `npm run lint:code`

## Docs

None.

## Commit

`feat(ui): the client's state of the core, kept by events`

## Notes from the implementation

- The review found three correctness bugs, fixed in the step: events between the subscription and the snapshot are
  buffered and replayed after it (safe, since every later change sends a later event); an older dictionary load never
  overwrites a newer locale's; a failure at start is recorded once, never an unobserved rejection. `send` lives in
  `connect.ts`.
- The final review fixed two more: `command-done` clears the notice only when it is still the one seen when the command
  was sent, so a failure that arrives before the reply stays on screen; and a failed start stops buffering events, and
  the connecting screen shows the failure as an alert instead of waiting forever (`ui.app.start-failed`).
