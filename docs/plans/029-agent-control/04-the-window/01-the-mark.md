# 029/04/01 — The mark

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-16 · **Modules:** ui, docs

While an agent is connected, the window's title bar says "An agent controls this window", with an icon, and offers
Disconnect, which ends the session at once. The mark comes with `agent-connected` (or a snapshot that holds an agent)
and goes with `agent-disconnected`. The design: [`../00-design.md`](../00-design.md), "Turned on by the user, local
only, a mark while connected" (the mark), "The window" (the mark, the kit's contract), "Dictionary keys".

**After this step** the user always sees when an agent is connected and can end its session with one click.

## Consumes

- 01/02: `Snapshot.agent: AgentView | null` (`{ session, place, lines, dropped }`), the events `agent-connected`
  (`agent`), `agent-command` (`line`), `agent-disconnected` (`session`), and the reducer that keeps them in
  `state.snapshot.agent`; the UI fixtures' snapshots with `agent: null`.
- 03/02: `disconnectAgent()` of `app/ui/src/ipc`, `COMMANDS.disconnectAgent`; the core's `disconnect_agent` refused
  `no-agent` when no session is open.
- As built: `send` (`state/connect.ts`), `useCore`, `useI18n`, the kit's `Icon`, the e2e `mockCore`, `answering`,
  `refusing`, `pushEvent`.

## Files

- `app/ui/src/logic/use-agent.ts` (new), `app/ui/src/logic/use-agent.test.tsx` (new), `app/ui/src/logic/index.ts`,
  `app/ui/src/logic/models.ts` (`AgentModel`).
- `app/ui/src/kit/contract.ts` (`AgentMarkProps`, `AgentSlots`, `FrameProps.agent`, `ThemeKit.AgentMark`).
- `app/ui/src/app/screen.tsx`, `app/ui/src/app/screen.test.tsx`.
- `app/ui/src/themes/modern/agent-mark.tsx` (new), `agent-mark.test.tsx` (new), `frame.tsx`, `index.ts`,
  `modern.css`, `icons.tsx` (the icon `agent`), `icons.test.tsx`.
- `app/ui/src/test/plain-kit/index.tsx` (`AgentMark`, the frame's `agent`).
- `app/ui/src/locales/en.json`.
- `app/ui/e2e/agent.spec.ts` (new), `app/ui/e2e/fixtures/agent.ts` (new), screenshots
  `app/ui/e2e/screenshots/agent.spec.ts/modern/*.png` (new).
- Docs, below.

## Produces

```ts
// app/ui/src/logic/models.ts
/** An agent's session as the window shows it; `null` while no agent is connected. */
export type AgentModel = {
  /** Ends the session (`disconnectAgent`); a refusal shows in the notice line. */
  readonly disconnect: () => void;
};

// app/ui/src/logic/use-agent.ts
/** The agent's session from `snapshot.agent`, or null: none connected, or no snapshot yet. */
export const useAgent = (): AgentModel | null;

// app/ui/src/kit/contract.ts
/** The mark while an agent is connected: its words and icon, and Disconnect. Drawn by `Frame` in the title bar. */
export type AgentMarkProps = { readonly onDisconnect: () => void };

/** What the frame draws while an agent is connected. */
export type AgentSlots = { readonly mark: ReactNode };

export type FrameProps = {
  // …as built, and:
  /** The agent's mark; `null` while no agent is connected. */
  readonly agent: AgentSlots | null;
};

export type ThemeKit = {
  // …as built, and:
  readonly AgentMark: ComponentType<AgentMarkProps>;
};
```

- **The screen** (`screen.tsx`): `const agent = useAgent();` and `agent={agent === null ? null : { mark:
  <kit.AgentMark onDisconnect={agent.disconnect} /> }}`.
- **The modern kit's mark** (`agent-mark.tsx`): `<div className="mk-agent-mark" role="status">` holding the icon
  `agent` (`aria-hidden`), the words `ui.agent.mark`, and `<button type="button">` with `ui.agent.disconnect`.
- **Its place** (`frame.tsx`, `modern.css`): drawn in the DOM after the panels' `<main>` and the notice line (Tab is
  the keymap's panel switch and never reaches it, as for every control of the title bar; the keyboard's way to end a
  session is the Help menu's and the palette's `toggle-agent-control`, the controller's ruling of this step), and
  laid in the grid's `titlebar` area at its end, before the gear (`grid-area:
  titlebar; justify-self: end`, its margin the gear's width and a step of space), above the drag region; the window
  can still be dragged by the rest of the strip (gap 16). Its tone is the warning's tokens, as the build banner's, and
  its words are never cut but by an ellipsis at the narrowest window.
- **The plain kit**: the mark as `<p role="status">` with its words and the button, after the panels.
- **The icon** `agent`: a line drawing of our own in `icons.tsx`, as the others.

| Key | English |
| --- | --- |
| `ui.agent.mark` | An agent controls this window |
| `ui.agent.disconnect` | Disconnect |

## Tests

Vitest `app/ui/src/logic/use-agent.test.tsx`. Negative: `is null without an agent`, `is null before the snapshot`,
`is null again after the agent disconnected`, `shows a refused disconnect in the notice line` (`refuse('no-agent')`).
Positive: `is set by a snapshot that holds an agent`, `is set by agent-connected`, `disconnects through the core`
(`disconnect_agent` called once, no argument).

`app/ui/src/themes/modern/agent-mark.test.tsx`. Negative: `the mark says it in words, not by colour alone` (its text
and an icon hidden from the reader). Positive: `disconnect calls onDisconnect`, `the mark is a status`.

`app/ui/src/app/screen.test.tsx`. Negative: `draws no mark without an agent`. Positive: `the screen passes the agent's
mark to the frame`.

`app/ui/src/themes/modern/icons.test.tsx`: the icon `agent` among the icons as built.

Playwright `app/ui/e2e/agent.spec.ts` on the mocked core (`fixtures/agent.ts`: the snapshot with `agent` set, an
`AgentView` of session 1, place `real-disk`). Negative: `shows no mark without an agent`. Positive:

- `shows the mark while an agent is connected` (by the snapshot; and by a pushed `agent-connected`)
- `disconnects from the mark` (`disconnectAgent: answering(null, [{ type: 'agent-disconnected', session: 1 }])`: the
  call recorded, the mark gone)
- `Disconnect follows the panels in document order and takes focus` (as built: renamed to what it proves; Tab never
  reaches the mark)
- screenshots: `modern/agent-mark.png` (the title bar with the mark) and `modern/agent-mark-narrow.png` (the narrowest
  window), in WebKit and Chromium.

## Checks

- `npx vitest run src/logic/use-agent.test.tsx src/themes/modern/agent-mark.test.tsx src/app/screen.test.tsx
  src/themes/modern/icons.test.tsx` (in `app/ui`), then `npm run test:ui` (the kit's contract touches every kit's
  test, the token and contrast tests, the CSS guard)
- `npm run lint:ts`, `npm run lint:code`, `npm run knip`
- Playwright `agent.spec.ts` with `--update-snapshots=missing` the first time, then again without it; and the specs
  whose screenshots hold the title bar (`screens.spec.ts`) unchanged — by the scratchpad's config on port 4391, never
  4173

## Docs

- `docs/architecture/README.md`, "UI": the mark in the title bar while `snapshot.agent` is set, and `useAgent`.

## Commit

`feat(ui): the mark while an agent controls the window`

## Pre-flight

- The mark's place is the title bar, and its place in the document is after the panels': only CSS puts it there; no
  `tabindex` above 0. Tab does not reach it (the keymap's panel switch); the keyboard's way is `toggle-agent-control`.
- `role="status"` makes the mark's coming heard once; its words do not change while it is shown.
- The kit's contract changes for every kit: the plain kit (`app/ui/src/test/plain-kit`) implements `AgentMark` in the
  same commit, or the app's tests do not compile.
