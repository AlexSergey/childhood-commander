# 006/03/04 — Every dialog's screenshot and the keyboard end to end

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** ui, docs

Every question the core can ask is drawn on the mocked core in WebKit and Chromium and kept as a screenshot, each
state of it included (many names, a refused field, an answer in flight, "for all" on, more contrast); and the dialog
is driven by the keyboard alone, its negative cases first: Enter on a permanent delete cancels, a letter in a field
types, ⌘ with a letter answers nothing, a second Enter sends nothing, Tab stays inside, no panel key reaches the core.
The design: [`../00-design.md`](../00-design.md), "Implementation" ("Screenshots and e2e (modern kit, WebKit and
Chromium)"); the acceptance lines "usable from the keyboard alone" and "screenshots of every dialog in every state"
and review focus 2 and 4 of [`../readme.md`](../readme.md); agent's call 9 of [the plan](./readme.md).

## Consumes

Steps 03/01–03/03: both kits' `Question`, `src/test/questions.ts`. Plan 02/04: `answerQuestion` among the e2e
mock's command keys. Existing: `e2e/core-mock.ts` (`mockCore`, `answering`, `refusing`, `pushEvent`, `coreCalls`),
`e2e/open-browse.ts` (`openBrowse`, `commandNames`, `argsOf`, `settled`), `e2e/fixtures/browse.ts` (`dictionary()`,
`browseSnapshot`).

## Files

- `app/ui/e2e/core-mock.ts` — `holding()` (below) and its handling in the page: the returned promise never settles.
- `app/ui/e2e/fixtures/questions.ts` (new) — the events below, built on `src/test/questions.ts`'s views.
- `app/ui/e2e/screens.spec.ts` — the screenshots below, in a `test.describe('questions')`.
- `app/ui/e2e/questions.spec.ts` (new) — the keyboard tests below.
- `app/ui/e2e/screenshots/screens.spec.ts/modern/question-*-{webkit,chromium}.png` (new) — written by `npx
  playwright test --update-snapshots=all` (in `app/ui`), each looked at.
- `docs/testing.md` — "Where things live" (below).

## Produces

```ts
// e2e/core-mock.ts
type Holding = { readonly holding: true };
/** A command the core takes and never answers: the UI stays waiting (an answer in flight). */
export const holding = (): Holding;

// e2e/fixtures/questions.ts
/** `question-asked` with the view; `question-closed` of an id. */
export const asked = (question: QuestionView): Event;
export const closed = (id: number): Event;
export const questions: {
  readonly trash: QuestionView;            // two names, 2 KB in all
  readonly trashMany: QuestionView;        // 42 items: the first ten names and "and 32 more"
  readonly deletePermanent: QuestionView;  // the danger, Cancel the default
  readonly copy: QuestionView;             // the destination text field
  readonly move: QuestionView;
  readonly conflict: QuestionView;         // the incoming newer
  readonly conflictEveryAnswer: QuestionView; // Resume offered, "for all" shown
  readonly conflictDateUnknown: QuestionView;
  readonly conflictKindDiffers: QuestionView;
  readonly error: QuestionView;
  readonly errorSkipAll: QuestionView;
  readonly protectedLocked: QuestionView;
  readonly protectedReadOnly: QuestionView;
  readonly form: QuestionView;             // name, kind, password, open
};
/** The refusal of a form's answer: `invalid-fields` with `core.field.problem.taken` under `name`. */
export const nameTaken: Refusal;
```

Screenshots (`screens.spec.ts`, each `await pushEvent(page, asked(…))`, the dialog's title visible, then
`toHaveScreenshot(['modern', '<name>.png'])`): `question-trash`, `question-trash-many`, `question-delete-permanent`,
`question-copy`, `question-move`, `question-conflict`, `question-conflict-every-answer`,
`question-conflict-for-all-on` (`A` pressed), `question-conflict-date-unknown`, `question-conflict-kind-differs`,
`question-error`, `question-error-skip-all`, `question-protected-locked`, `question-protected-read-only`,
`question-form`, `question-form-refused` (an answer refused by `nameTaken`, the problem under the name),
`question-pending` (`answerQuestion: holding()`, Enter pressed, the buttons disabled), `question-contrast-more`
(the conflict under `page.emulateMedia({ contrast: 'more' })`). 18 images per browser.

## Tests

`e2e/questions.spec.ts`, keyboard only (`page.keyboard`), each test opening the app with `openBrowse` and
`answerQuestion` answered `answering(null, [closed(id)])` unless said:

- `test.describe('negative cases')`:
  - `Enter on a permanent delete sends Cancel` (`argsOf(page, 'answer_question')` is `[{ answer: 'cancel', … }]`)
  - `a letter typed in the name field types and answers nothing` (the form: `k` typed lands in the field; no
    `answer_question`)
  - `a letter with ⌘ answers nothing` (`Meta+T` on the trash question)
  - `a second Enter while an answer is in flight sends nothing` (`holding()`: one `answer_question`)
  - `Tab never leaves the dialog` (Tab as many times as the controls, the `Dialog`'s close button included, and one
    more: the focus is inside)
  - `no panel key reaches the core while a question is shown` (ArrowDown, Tab, F2: no `move_cursor`,
    `activate_panel`, `run_action`)
- `test.describe('positive cases')`:
  - `Enter sends the default` (trash: `confirm`)
  - `Escape sends Cancel` (`values: []`)
  - `each letter sends its answer` (the conflict's R, K, E, O, Z, U, S, each on a fresh page)
  - `A toggles "for all" and the answer carries it` (`forAll: true`)
  - `a refused field shows its text and keeps the typed values` (`refusing(nameTaken)`: the problem's text under
    the name, `aria-invalid="true"`, the typed name kept, the dialog still open)
  - `the focus returns to the panel after the dialog closes` (the left panel's list has it)

Every wait is Playwright's `expect`; no fixed delay.

## Checks

- `npx playwright test e2e/questions.spec.ts e2e/screens.spec.ts` (in `app/ui`), then once with
  `--update-snapshots=all`; every new image looked at in both browsers, no file deleted by the update
- `npm run test:e2e:ui`
- `npm run lint:ts`, `npm run lint:code`, `npx knip`

## Docs

- `docs/testing.md`, "Where things live": the UI e2e gains `e2e/questions.spec.ts` (the dialog by the keyboard) and
  `e2e/fixtures/questions.ts`; the screenshots of `screens.spec.ts` include every question (`question-*.png`).

## Commit

`test(ui): every dialog's screenshot and the keyboard end to end`

## Notes from the implementation

- The test `the focus returns to the panel after the dialog closes` is `the focus returns to what had it after the
  dialog closes`: the panels have no focusable list (the keys go to the page), so the test focuses the gear, opens the
  question and checks the gear has the focus after Escape.
- An `invalid-fields` refusal of an answer stays in the dialog: the reducer records the refusal for the field problems
  and leaves the notice line alone; other refusals still go to the notice line.
- The "for all" check box is styled by the kit (it was the native one in WebKit) and the answer letters on the accent
  and danger buttons read in the on-accent colour.
