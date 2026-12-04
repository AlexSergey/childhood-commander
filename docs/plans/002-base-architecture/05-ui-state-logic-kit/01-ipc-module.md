# 002/05/01 — The IPC module

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** ui

Every command of plan 002 typed in `src/ipc/`, still the only module that talks to the Tauri API; the event channel;
a refusal as a typed error; the mocks for unit tests. The design: [`../00-design.md`](../00-design.md), "Events and
commands"; [`architecture/README.md`](../../../architecture/README.md), "IPC".

## Consumes

Plan 01/09: the generated types (`Snapshot`, `Event`, `Dictionary`, `SettingsView`, `SettingUpdate`, `PanelId`,
`ZoneId`, `EntryId`, `CursorMove`, `ViewId`, `OperationId`, `Refusal`).

## Files

- `app/ui/src/ipc/index.ts` — `COMMANDS` and one typed function per command; `subscribe`.
- `app/ui/src/ipc/refusal.ts` — `CommandRefused`, `asRefusal`.
- `app/ui/src/ipc/mock.ts` — `mockCore` answers by the new keys and keeps the subscribed channel; `pushEvents`;
  `refuse`; `calls()` records every command and its arguments.
- `app/ui/src/ipc/index.test.ts` — the functions against `mockCore`.

## Produces

```ts
// The Rust names, the only place they are spelled (plan 06 builds the commands under these names).
export const COMMANDS = {
  activatePanel: 'activate_panel', appInfo: 'app_info', cancelOperation: 'cancel_operation',
  closeView: 'close_view', getDictionary: 'get_dictionary', getSettings: 'get_settings', hello: 'hello',
  moveCursor: 'move_cursor', openEntry: 'open_entry', openZone: 'open_zone', runAction: 'run_action',
  subscribe: 'subscribe', toggleSelect: 'toggle_select', updateSetting: 'update_setting',
} as const;
export type CommandKey = keyof typeof COMMANDS;

export const getAppInfo: () => Promise<AppInfo>;
export const subscribe: (onEvent: (event: Event) => void) => Promise<void>;       // a `Channel<Event>`
export const hello: (languages: readonly string[]) => Promise<Snapshot>;
export const getDictionary: (locale: Locale) => Promise<Dictionary>;
export const getSettings: () => Promise<SettingsView>;
export const updateSetting: (update: SettingUpdate) => Promise<void>;
export const openZone: (panel: PanelId, zone: ZoneId) => Promise<void>;
export const openEntry: (panel: PanelId, entry: EntryId) => Promise<void>;
export const moveCursor: (panel: PanelId, to: CursorMove) => Promise<void>;
export const toggleSelect: (panel: PanelId, entry: EntryId) => Promise<void>;
export const activatePanel: (panel: PanelId) => Promise<void>;
export const runAction: (action: string, panel: PanelId) => Promise<void>;
export const closeView: (view: ViewId) => Promise<void>;
export const cancelOperation: (operation: OperationId) => Promise<void>;

/** A command the core refused, with the core's code and text; any other failure is `internal`. */
export class CommandRefused extends Error { readonly refusal: Refusal; }
```

Every function goes through one `call(command, args)` that turns a rejection into `CommandRefused`.

## Tests

- Negative: `turns a refusal into CommandRefused with the core's text`, `turns any other failure into an internal
  refusal`, `fails a command the mock has no answer for`.
- Positive: `sends each command under its Rust name with its arguments`, `subscribe delivers pushed events in order`,
  `hello passes the languages through`.

## Checks

- `npx vitest run src/ipc` (in `app/ui`)
- `npm run lint:ts`, `npm run lint:code` (only `src/ipc/` imports `@tauri-apps/api`)

## Docs

None (plan 07 rewrites "IPC").

## Commit

`feat(ui): type every command of the core in the IPC module`

## Notes from the implementation

- The review found `subscribe` sending `onEvent` where the Rust parameter is `channel`; fixed, and `COMMANDS` moved to
  `ipc/commands.ts` so the mock imports it without a cycle.
- Every argument of a command is one word today, so Tauri's camelCase conversion changes nothing; a test tying the UI's
  argument names to the Rust parameters is deferred ([deferred](../../../deferred/ipc-argument-names-test.md)).
