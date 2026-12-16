# 029/04/02 — The list

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-16 · **Modules:** ui, docs

Under the panels, while an agent is connected, "What the agent did" lists each command of the agent as it happens: its
number, its tool's words, its details and its outcome ("Done", "Refused: …", "Still running", "Not reached in time"),
the newest last and in view; its header folds it to one line. An answer the agent may not give says the core's reason,
so the user sees that the question waits for them; the report of an operation then says which answers were the
agent's, in the outcome as any line. The design: [`../00-design.md`](../00-design.md), "Turned on by the user, local
only, a mark while connected" (the list), "The window" (the list, the kit's contract), "Dictionary keys", "Limits"
(`AGENT_LINES`).

**After this step** the user sees everything the agent does in the window, until the session ends.

## Consumes

- 04/01: `useAgent`, `AgentModel`, `AgentSlots`, `FrameProps.agent`, the e2e `fixtures/agent.ts`, `agent.spec.ts`.
- 01/02: `AgentView.lines: AgentLine[]` (`{ number, tool: Text, details: string[], outcome }`, `outcome` `{ kind:
  'done' } | { kind: 'refused', reason: Text } | { kind: 'running' } | { kind: 'not-reached' }`), `AgentView.dropped`,
  the reducer's `agent-command` (the line appended, the oldest gone past 500, `dropped` counted); the report's line
  `core.report.answered-by-agent` (a `note` of the operation's report) and its English.
- As built: `useI18n` (`t`, `tText`), the outcome's lines (`ui.outcome.kind.note`), `OutcomeDialog`.

## Files

- `app/ui/src/logic/use-agent.ts`, `use-agent.test.tsx`, `app/ui/src/logic/models.ts` (`AgentLineModel`,
  `AgentModel.log`).
- `app/ui/src/kit/contract.ts` (`AgentLogProps`, `AgentSlots.log`, `ThemeKit.AgentLog`).
- `app/ui/src/app/screen.tsx`, `screen.test.tsx`.
- `app/ui/src/themes/modern/agent-log.tsx` (new), `agent-log.test.tsx` (new), `frame.tsx`, `index.ts`, `modern.css`
  (the grid's row `agent`).
- `app/ui/src/test/plain-kit/index.tsx` (`AgentLog`).
- `app/ui/src/state/reduce.test.ts` (only what 01/02 left out; gap 19).
- `app/ui/src/locales/en.json`.
- `app/ui/e2e/agent.spec.ts`, `app/ui/e2e/fixtures/agent.ts`, screenshots `app/ui/e2e/screenshots/agent.spec.ts/
  modern/*.png`.
- Docs, below.

## Produces

```ts
// app/ui/src/logic/models.ts
/** One command of the agent, worded. */
export type AgentLineModel = {
  readonly number: number;
  /** The tool's words (`core.agent.tool.*`, resolved). */
  readonly tool: string;
  /** Its details joined by " · "; empty when it has none. */
  readonly details: string;
  /** `ui.agent.done`, `ui.agent.refused` with the reason resolved, `ui.agent.running` or `ui.agent.not-reached`. */
  readonly outcome: string;
  /** The outcome's kind, for its look; the words above say it. */
  readonly kind: AgentOutcome['kind'];
};

export type AgentModel = {
  readonly disconnect: () => void;
  /** The list, the newest last. */
  readonly log: {
    readonly lines: readonly AgentLineModel[];
    /** `ui.agent.dropped` with the core's `dropped`; null when none were dropped. */
    readonly dropped: null | string;
    /** Folded to its header; the UI's own, starts unfolded, gone with the session. */
    readonly folded: boolean;
    readonly toggle: () => void;
  };
};

// app/ui/src/kit/contract.ts
/** The list of what the agent did, under the panels: the header (a button that folds it) and the lines, the newest in
 * view. */
export type AgentLogProps = {
  readonly dropped: null | string;
  readonly folded: boolean;
  readonly lines: readonly AgentLineModel[];
  readonly onToggle: () => void;
};

export type AgentSlots = { readonly log: ReactNode; readonly mark: ReactNode };

export type ThemeKit = {
  // …as built, and:
  readonly AgentLog: ComponentType<AgentLogProps>;
};
```

- **The screen** gives `log: <kit.AgentLog dropped={…} folded={…} lines={…} onToggle={…} />` beside the mark.
- **The modern kit's list** (`agent-log.tsx`): a `<section aria-labelledby>` whose header is `<button type="button"
  aria-expanded>` with `ui.agent.log`; `dropped` (when set) and an `<ol role="log">` of the lines, kept mounted and
  `hidden` while folded (as built, the controller's ruling of this step), each
  `{number}`, the tool's words, the details and the outcome, its kind in `data-outcome`. A new line scrolls the list
  to its end (an effect on the lines' length); its height is at most a few lines, then it scrolls.
- **Its place** (`modern.css`): a new row of the grid, `agent`, right under `panels` and above `notice`, `operation`
  and `actions`: `'titlebar' 'banner' 'buttons' 'panels' 'agent' 'notice' 'operation' 'actions'`, its height `auto`
  (gap 15). With no agent the slot draws nothing and the row takes no space.
- **The plain kit**: the header button and an `<ol>` of the lines' text.
- **The report** says "The agent answered “{question}” with “{answer}”." as a `note` line of the outcome; nothing of
  the outcome's drawing changes, the Playwright test below proves it.

| Key | English |
| --- | --- |
| `ui.agent.log` | What the agent did |
| `ui.agent.done` | Done |
| `ui.agent.refused` | Refused: {reason} |
| `ui.agent.running` | Still running |
| `ui.agent.not-reached` | Not reached in time |
| `ui.agent.dropped.one` | {count} earlier line is not shown |
| `ui.agent.dropped.other` | {count} earlier lines are not shown |

## Tests

Vitest `app/ui/src/logic/use-agent.test.tsx`. Negative: `says nothing of earlier lines when none were dropped`, `an
empty session has no lines`, `the fold is gone with the session` (a new session starts unfolded). Positive:

- `words each line: its number, its tool, its details joined and its outcome`
- `words a refusal with its reason` (`needs-the-user`: "Refused: Only you can answer this. The question stays in the
  window for you.")
- `words a line still running and one not reached`
- `says how many earlier lines are not shown` (one and many)
- `folds and unfolds the list`

`app/ui/src/themes/modern/agent-log.test.tsx`. Negative: `a folded list shows only its header`. Positive: `the header
says whether it is folded`, `the lines are a log in their order`, `a new line is scrolled into view`, and (as built)
`at the cap, a new line after the oldest was dropped is scrolled into view`.

`app/ui/src/app/screen.test.tsx`, positive: `the screen passes the agent's list to the frame`.

`app/ui/src/state/reduce.test.ts`: only the cases of `agent-command` that 01/02 did not write (look first); the design
lists none of its own here.

Playwright `app/ui/e2e/agent.spec.ts`. Positive:

- `lists each command with its outcome` (three `agent-command` events pushed: done, running, not reached)
- `says a refused answer was the user's` (an `agent-command` of `answer` refused `needs-the-user`, its words; the
  question's dialog still shown)
- `the report says which answer was the agent's` (an `operation-finished` whose report holds the `note`
  `core.report.answered-by-agent`: its words in the outcome)
- `the list is gone with the session`
- screenshots: `modern/agent-log.png` (the list with each outcome), `modern/agent-log-folded.png`,
  `modern/agent-log-dropped.png`, in WebKit and Chromium.

## Checks

- `npx vitest run src/logic/use-agent.test.tsx src/themes/modern/agent-log.test.tsx src/app/screen.test.tsx
  src/state/reduce.test.ts` (in `app/ui`), then `npm run test:ui`
- `npm run lint:ts`, `npm run lint:code`, `npm run knip`
- Playwright `agent.spec.ts` with `--update-snapshots=missing` the first time, then without it; every other spec's
  screenshots unchanged (no agent, no row) — by the scratchpad's config on port 4391, never 4173
- `npm run pre-push` before the commit: the last step of plan 04

## Docs

- `docs/architecture/README.md`, "UI": the list under the panels while `snapshot.agent` is set, its lines from the
  core, folded by its header, gone with the session.
- `docs/testing.md`: the agent's screenshots in `app/ui/e2e/screenshots/agent.spec.ts/`.

## Commit

`feat(ui): the list of what the agent did, under the panels`

## Pre-flight

- The list's words are the core's: the tool's `Text`, the details as the core gave them (a secret's value never
  reaches the UI: 02/02 leaves it out), the reason's `Text`. The UI only joins the details and picks the outcome's key.
- `role="log"` is a polite live region: each new line is heard once; the folded list still holds its lines, unseen.
- The fold is the only state of the UI's own here, as the palette's open state; it is not stored.
