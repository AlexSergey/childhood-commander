# 005/04/02 — Progress and outcome in every kit

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-08 · **Modules:** ui, docs

The UI draws what plan 01 already stores. The running operation: its title (the core's `OperationStarted.title`),
the item being handled, the items or the bytes done of their total, the time left the engine computed, "Counting…"
while it plans, and Cancel. Its outcome when it ends: the core's summary in a tone (done, done with warnings, failed,
cancelled, refused), the report's lines behind "Details", the dry run's note, and Close; it stays until the next
operation starts or the user closes it. Both kits draw both; the new screenshots and the operations' UI e2e are
recorded on the mocked core. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The app and the
UI": `useOperation`, `useOutcome`, the screenshots, the UI e2e; "Dictionary keys": UI; "Tests": ui); agent's call 21
of the design; agent's calls 3–5 of [the plan](./readme.md); review focus 2 of [the global plan](../readme.md).

## Consumes

Plan 01/03: the bindings `OperationKind`, `Phase`, `OperationView { id, kind, title, progress }`, `ReportLine`,
`LineKind`, `OperationProgress { phase, itemsDone, itemsTotal, bytesDone, bytesTotal, current, secondsLeft }`,
`OperationReport { itemsDone, bytesDone, lines, dryRun }`, the events `operation-started { operation, kind, title }`
and `operation-finished { operation, outcome, summary }`; `state/core-state.ts`' `operation: null | { id, kind,
title, progress }` and `lastOutcome: null | { id, outcome, summary }` (stored, drawn here), `lastOutcome`
cleared on `operation-started`. Plan 01/04: the question bodies' `refused`, `moreRefused`, `notes` (drawn by
`question-body.tsx`), `name_question`'s form, `no_trash_question`'s body, `src/test/questions.ts`' builder
`copyRefusedQuestion`. Plan 003: `useI18n` (`t`, `tText`), `useSend`, `cancelOperation`, the kit contract, the
plain kit, `e2e/core-mock.ts` (`pushEvent`, `answering`), `e2e/open-browse.ts`, `e2e/fixtures/screens.ts`,
`e2e/fixtures/questions.ts` (`openAsking`, `questions`, `titles`).

## Files

- `app/ui/src/logic/models.ts` — `OperationModel` grown, `OutcomeModel` (new).
- `app/ui/src/logic/use-operation.ts` — the model below; `app/ui/src/logic/use-outcome.ts` (new);
  `app/ui/src/logic/index.ts` — `export { useOutcome } from './use-outcome';`.
- `app/ui/src/i18n/format.ts` — `formatDuration` (plan's call 4); `app/ui/src/i18n/format.test.ts` — its tests.
- `app/ui/src/kit/contract.ts` — `ProgressProps` gains `current` and `detail`; `OutcomeProps` (new); `ThemeKit`
  gains `Outcome`; `FrameProps.operation`'s comment: the progress while one runs, else the outcome, else null.
- `app/ui/src/themes/modern/progress.tsx` — draws `current` and `detail`; `app/ui/src/themes/modern/module-view.tsx` —
  its progress body passes `current={null}` and `detail={null}`.
- `app/ui/src/themes/modern/outcome.tsx` (new) — `Outcome`; `app/ui/src/themes/modern/operation.css` (new) — the
  progress's detail and the outcome, semantic tokens only, every class `mk-outcome-*` or `mk-progress-*`;
  `app/ui/src/themes/modern/index.ts` — registers `Outcome`, imports `operation.css`.
- `app/ui/src/test/plain-kit/index.tsx` — `Progress` draws `current` and `detail`; `Outcome` (a `role="status"` with
  the summary, the lines in a `<details>`, Close).
- `app/ui/src/app/screen.tsx` — the `operation` slot: `kit.Progress` while `useOperation()` is not null, else
  `kit.Outcome` while `useOutcome()` is not null, else null.
- `app/ui/src/locales/en.json` — `ui.operation.items` "{done} of {total}", `ui.operation.bytes` "{done} of {total}",
  `ui.operation.time-left` "{amount}, about {time} left", `ui.operation.planning` "Counting…", `ui.outcome.close`
  "Close", `ui.outcome.lines` "Details"; `ui.operation.running` removed (nothing reads it; `keys.test.ts` checks),
  `ui.operation.total-unknown` kept.
- `app/ui/src/test/questions.ts` — builders `noTrashQuestion` and `nameQuestion(purpose)` (views as the core's
  builders make them; `copyRefusedQuestion` exists, plan 01).
- `app/ui/src/logic/use-operation.test.tsx`, `app/ui/src/logic/use-outcome.test.tsx` (new),
  `app/ui/src/themes/modern/outcome.test.tsx` (new), `app/ui/src/app/kit-swap.test.tsx`,
  `app/ui/src/app/screen.test.tsx`.
- `app/ui/e2e/fixtures/screens.ts` — `operationStarted`, `operationPlanning`, `operationCopying` (current
  `holiday.mov`, bytes, `secondsLeft` 150), `outcomeDone`, `outcomeWarning`, `outcomeFailed`, `outcomeCancelled`,
  `outcomeDryRun` (events as the core sends them, texts from the core's dictionary); `operationRunning` follows the
  grown progress.
- `app/ui/e2e/fixtures/questions.ts` — `questions.copyRefused`, `questions.noTrash`, `questions.nameNewFolder`,
  `questions.nameRename` and their `titles`.
- `app/ui/e2e/screens.spec.ts` — the new screenshot tests; `app/ui/e2e/operations.spec.ts` (new).
- `app/ui/e2e/screenshots/screens.spec.ts/modern/*.png` — new images (below), `progress-*.png` rewritten.
- `docs/deferred/operation-outcome-in-ui.md` removed and its row in `docs/deferred/README.md`;
  `docs/architecture/README.md` — below.

## Produces

```ts
// logic/models.ts
export type OperationModel = {
  readonly cancel: () => void;
  /** The item being handled, its display name; null between items and while planning. */
  readonly current: null | string;
  /** `ui.operation.planning` while planning; else the bytes or the items done, with the time left when known. */
  readonly detail: string;
  readonly done: number;
  /** The core's title of the operation (`OperationStarted.title`), resolved. */
  readonly title: string;
  readonly total: null | number;
};
export type OutcomeTone = 'cancelled' | 'done' | 'failed' | 'refused' | 'warning';
export type OutcomeModel = {
  readonly close: () => void;
  /** `core.operation.dry-run`, resolved, for a dry run's report; null otherwise. */
  readonly dryRun: null | string;
  /** The report's lines, resolved, in the core's order. */
  readonly lines: readonly { readonly kind: LineKind; readonly text: string }[];
  /** The core's summary, resolved; a failure's or a refusal's reason is the first of `lines`. */
  readonly summary: string;
  readonly tone: OutcomeTone;
};

// logic/use-operation.ts
export const useOperation = (): null | OperationModel;
// logic/use-outcome.ts
/** The last outcome until Close or the next operation starts (the closed one's id kept in React state). */
export const useOutcome = (): null | OutcomeModel;

// i18n/format.ts
/** "45 seconds", "3 minutes", "2 hours, 5 minutes" by `Intl.NumberFormat` units, long display. */
export const formatDuration = (seconds: number, locale: Locale): string;

// kit/contract.ts
export type ProgressProps = {
  readonly current: null | string;
  readonly detail: null | string;
  readonly done: number;
  readonly label: string;
  readonly onCancel: (() => void) | null;
  readonly total: null | number;
};
export type OutcomeProps = { readonly outcome: OutcomeModel };
// ThemeKit gains: readonly Outcome: ComponentType<OutcomeProps>;

// themes/modern/outcome.tsx
export function Outcome({ outcome }: OutcomeProps): ReactElement;
```

- **`useOperation`**: `title` = `tText(operation.title)`; while `phase` is `planning`, `detail` =
  `ui.operation.planning` and the bar is indeterminate (`total` null); else the amount is `ui.operation.bytes`
  (`done` and `total` as `size` arguments) when `bytesTotal` is not null, else `ui.operation.items` (`count`
  arguments; an unknown `itemsTotal` passes `total` as the text `ui.operation.total-unknown`, kept, as today);
  with `secondsLeft` not null, `detail` =
  `ui.operation.time-left` with `amount` and `time` = `formatDuration(secondsLeft, locale)`; `cancel` sends
  `cancelOperation(id)` through `useSend`. The screen passes `label={title}`.
- **`useOutcome`**: from `lastOutcome`: `Done` with no line → `done`; `Done` with lines → `warning`; `Failed` →
  `failed` (its `reason` first in `lines`, kind `failed`); `Cancelled` → `cancelled`; `Refused` → `refused` (its
  `reason` the one line, kind `refused`); `summary` = `tText(summary)`; each line `{ kind, text: tText(line.text) }`;
  `dryRun` from `report.dryRun`; `close` keeps `lastOutcome.id` as closed in a `useState`; a `lastOutcome` whose id is
  the closed one gives `null`.
- **`Outcome`** (modern): a `role="status"` strip in the frame's operation slot (`aria-live="polite"`): an icon by
  tone (`check`, `alert`, `x`, `minus` of `icons.tsx`; added there if missing), the summary (body-strong), the dry
  run's note (footnote, secondary), a `<details>` with `<summary>{t('ui.outcome.lines')}</summary>` and one `<li>` per
  line (each line's kind as a small caps label from the line's tone, the text) when there are lines, and a ghost
  Close button (`ui.outcome.close`). Escape does nothing here (it is not a dialog). Tones read only semantic tokens
  (`--text-danger`, `--text-warning`, `--text-secondary`, `--accent-text`); no raw colour, no px but `1px`.
- **`Progress`** (modern): the title as the bar's accessible name and visible label, under it `current` (one line,
  `text-overflow: ellipsis`) and `detail` (footnote, secondary, tabular numbers).

## Tests

- `logic/use-operation.test.tsx`, negative: `is null while nothing runs`, `counts while planning and draws no total`
  (`phase: 'planning'`: detail "Counting…", total null), `shows no time left before the engine has one`
  (`secondsLeft: null`: detail without "about"); positive: `the title is the core's text`, `the bytes come before the
  items when known` ("1 KB of 8 KB"), `the time left follows the amount` ("3 KB of 8 KB, about 3 minutes left" for
  150 s), `the current item is the core's name`, `cancel sends cancel_operation with its id` (kept).
- `logic/use-outcome.test.tsx`, negative: `is null before any run`, `a refused outcome is refused and shows its
  reason`, `a closed outcome stays closed until another operation ends`, `the next operation's start hides it`
  (`operation-started` reduced: null); positive: `a done report without lines is done`, `a done report with lines is
  a warning and lists them in order`, `a dry run adds the core's note`, `a cancelled report keeps its lines`.
- `i18n/format.test.ts`, negative `zero seconds reads as 0 seconds`, `a fraction rounds up`; positive `45 seconds`,
  `150 seconds read as 3 minutes`, `7500 seconds read as 2 hours, 5 minutes`.
- `themes/modern/outcome.test.tsx`, negative `draws no details without lines`, `close is the only button`; positive
  `draws the summary as a status`, `lists the lines behind Details`, `marks the tone` (`data-tone`), `close calls the
  model`.
- `app/kit-swap.test.tsx`: positive `a running operation is drawn with its title and detail` (grown from the
  progress test), `an outcome is drawn after the operation ends and closes` (both kits).
- `app/screen.test.tsx`: negative `no outcome while an operation runs`; positive `the outcome replaces the progress
  when the operation ends`.
- `e2e/operations.spec.ts` (mocked core, both browsers), negative: `Escape on the transfer question sends Cancel and
  the cancelled outcome is shown` (the mock answers with `question-closed`, then the `operation-finished` cancelled
  that the core always sends; corrected by the final review, which found "no outcome is shown" was never what the core
  does), `Enter on the no-Trash question sends Cancel`
  (`answer_question` with `cancel`), `the progress's Cancel sends cancel_operation`, `a refused outcome shows its
  reason`; positive: `F5 asks, the progress runs, the outcome is shown` (F5 sends `run_action` of
  `file-operations.copy` from the snapshot's keymap; the mock pushes `question-asked`, then on `answer_question`
  `operation-started`, two `operation-progress`, `operation-finished`: the dialog closes, the bar shows the title,
  the outcome its summary), `F7 types a name` (the name form's field receives "new" and `answer_question` carries it),
  `the outcome closes`.
- `e2e/screens.spec.ts`: `operation-planning`, `operation-copying` (current file, bytes, time left), `outcome-done`,
  `outcome-warning` (a skipped and a kept-partly line, Details opened), `outcome-failed`, `outcome-cancelled`,
  `outcome-dry-run`, `question-copy-refused` (refused names and both notes), `question-no-trash`,
  `question-name-new-folder`, `question-name-rename` (the stem selected) — each `looks the same` in the modern kit,
  WebKit and Chromium; `progress` (existing) rewritten.

## Checks

- `npx vitest run src/logic/use-operation.test.tsx src/logic/use-outcome.test.tsx src/i18n/format.test.ts
  src/themes/modern/outcome.test.tsx src/app/kit-swap.test.tsx src/app/screen.test.tsx src/i18n/keys.test.ts
  src/test/css-guard.test.ts` (in `app/ui`)
- `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npx playwright test --update-snapshots=all` in `app/ui` for the new and rewritten images only (never deleting a
  file), every new image looked at; then `npm run test:e2e:ui`
- `npm run test:cov:ui` (the UI's coverage stays at 90 % or more)

## Docs

- `docs/architecture/README.md`, "UI": `useOperation` (title, current, detail, time left — all the core's or a
  `ui.*` text), `useOutcome` and the kit's `Outcome` drawn in the frame's operation slot; "Events and commands":
  the UI draws `operation-started` and `operation-finished`'s summary.
- `docs/deferred/`: `operation-outcome-in-ui.md` removed with its row.

## Commit

`feat(ui): the operation's progress and its outcome in every kit`
