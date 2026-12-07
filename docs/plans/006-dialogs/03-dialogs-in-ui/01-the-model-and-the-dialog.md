# 006/03/01 — The question's model, its keys and the dialog

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** ui, docs

The shown question becomes a model with its texts resolved and its answers bound to `answerQuestion`; a pure function
decides what each key does; the kit contract gains the `Question` component and the frame's `question` slot; the screen
pauses the keymap while a question is shown. The modern kit draws the dialog with the delete, transfer, error and form
bodies and the text field; the plain test kit draws every body and field in plain markup. The design:
[`../00-design.md`](../00-design.md), "Design" (modal, accessible, the modern theme), "Implementation" ("The UI",
"Dictionary keys"); agent's calls 8 and 18 of the design; agent's calls 1–4, 6–8 and 11 of [the plan](./readme.md);
review focus 2 and 4.

## Consumes

Plan 02: the generated types (02/01) `QuestionId`, `QuestionView` (`forAll: ForAll | null`), `QuestionBody` (the
delete's and the transfer's `more: Text | null`), `Answer`, `AnswerKey`, `ForAll`, `Tone`, `DeleteMode`, `Transfer`,
`ItemFacts`, `Newer`, `Why`, `FieldView`, `FieldViewKind` (a text's `selection: TextRange`), `TextRange`,
`ChoiceOption`, `FieldProblem`, and (02/04) `FieldAnswer`, `FieldValue` (`app/ui/src/ipc/bindings.generated.ts`);
`CoreState.question` fed by `snapshot-loaded`, `question-asked` and `question-closed` (`state/`, 02/01);
`Refusal.fields`, `asRefusal` keeping it and `refuse(code, text, fields)` in `ipc/mock.ts` (02/01); `answerQuestion(id,
answer, forAll, values)` in `ipc/index.ts` (02/04; `ipc/mock.ts`' `CoreAnswers` takes it from `COMMANDS`). Plan 01: the
core's keys `core.answer.*`, `core.question.*` in `crates/core/locales/en.json`; the builders' shapes (the size in
`message`, "and N more" in `more`, a protected item's reason in `message`, the text field's range in `selection`), which
`src/test/questions.ts` copies. Existing: `useI18n` (`t`, `tText`), `formatSize`, `formatDateTime`, `send` and
`useCoreStore` (`state/connect.ts`, `logic/use-send.ts`), `useKeymap({ paused })`, the modern `Dialog`
(`themes/modern/dialog.tsx`) and the plain kit's `Dialog`, the modern `Icon`, the button variants and `.mk-dialog` of
`dialogs.css`, `kit/virtual-range.ts` as the pattern of a pure kit helper.

## Files

- `app/ui/src/logic/models.ts` — `AnswerModel`, `FieldModel`, `ItemModel`, `QuestionBodyModel`, `QuestionModel`
  (below).
- `app/ui/src/logic/question-keys.ts` (new) — `KeyPress`, `QuestionKeys`, `KeyOutcome`, `keyOutcome`, `keyPressOf`.
- `app/ui/src/logic/question-model.ts` (new) — `questionModel`, `fieldAnswers` (pure).
- `app/ui/src/logic/use-question.ts` (new) — `useQuestion`.
- `app/ui/src/logic/index.ts` — exports `useQuestion`.
- `app/ui/src/kit/focus-trap.ts` (new) — `nextFocus`.
- `app/ui/src/kit/contract.ts` — `QuestionProps`; `ThemeKit.Question`; `FrameProps.question`; `DialogProps` gains
  the optional `busy`, `describedBy`, `onKeyDown` and `role` (ruling R6, below). `Confirm` stays until 03/03.
- `app/ui/src/kit/index.ts` — exports `QuestionProps`, `nextFocus`.
- `app/ui/src/kit/kit-context.test.tsx` — its stub kit gains `Question`.
- `app/ui/src/themes/modern/modern.test.tsx` — the `Frame` it draws gets `question={null}`.
- `app/ui/src/app/screen.tsx` — `const question = useQuestion()`; `question={question === null ? null :
  <kit.Question question={question} />}`; `useKeymap({ onOpenSettings: settings.show, paused: settings.open ||
  question !== null })`.
- `app/ui/src/themes/modern/dialog.tsx` — `Dialog` takes the four new props (below); with none of them it behaves as
  today, so the module views do not change.
- `app/ui/src/themes/modern/question.tsx` (new) — `Question`: drawn inside the kit's `Dialog` (ruling R6: no second
  `<dialog>` with its own open, focus and close logic): message, body, fields, danger, answers, "for all".
- `app/ui/src/themes/modern/question-body.tsx` (new) — `QuestionBody`: delete, transfer, error, form (empty); the
  conflict and the protected item draw their names only until 03/02.
- `app/ui/src/themes/modern/question-fields.tsx` (new) — `QuestionFields`: the text field; the other kinds until
  03/02 draw their label only.
- `app/ui/src/themes/modern/dialogs.css` — the question's rules (below).
- `app/ui/src/themes/modern/frame.tsx` — draws `{question}` after `{views}`.
- `app/ui/src/themes/modern/index.ts` — `Question` in `modernKit`.
- `app/ui/src/test/plain-kit/index.tsx` — `Question` (every body and field kind, plain markup, the same roles and
  names), drawn inside the plain kit's own `Dialog`, which takes the same four props; its `Frame` draws `question`
  last.
- `app/ui/src/test/questions.ts` (new) — the unit tests' question views, shaped as the core's builders make them:
  `trashQuestion(names)`, `permanentQuestion()`, `copyQuestion()`, `conflictQuestion(over)`, `errorQuestion(forAll)`,
  `protectedQuestion(why)`, `formQuestion()` (the demo's four fields), each a `QuestionView` with `id` 1 unless given,
  its texts as the builders write them (`message` `core.question.size`, `more` `core.question.more-names` with
  `count` 32 for 42 items, `forAll` `{ label, letter }`, a protected item's `message`
  `core.question.protected.why.<why>`, a text field's `selection` as `Selection::range` gives it).
- `app/ui/src/locales/en.json` — `ui.question.press` ("Press {key}").
- Tests: `logic/question-keys.test.ts`, `logic/question-model.test.ts`, `logic/use-question.test.tsx`,
  `kit/focus-trap.test.ts`, `themes/modern/question.test.tsx` (new); `themes/modern/modern.test.tsx` (the `Dialog`
  cases below); `app/screen.test.tsx`, `state/reduce.test.ts` unchanged but for the shared fixtures.
- `docs/plans/006-dialogs/00-design.md` — "The UI" already holds `toggle-focused`, `KeyPress`, `QuestionKeys` and
  `ItemModel.kind` (written with the rulings); a contract this step changes beyond them changes there in this commit.
- `docs/architecture/README.md` — "UI" (below).

## Produces

```ts
// logic/models.ts
export type AnswerModel = {
  readonly choose: () => void;
  /** The core's default: Enter chooses it; the kit marks it `data-default` and focuses it. */
  readonly default: boolean;
  readonly key: AnswerKey;
  readonly label: string;
  /** The resolved letter (`core.answer.<key>.key`); `null` for Cancel and a form's confirm. */
  readonly letter: null | string;
  readonly tone: Tone;
};
type FieldCore = { readonly hint: null | string; readonly id: string; readonly label: string;
                   readonly problem: null | string };
export type FieldModel = FieldCore & (
  | { readonly change: (value: string) => void; readonly kind: 'text'; readonly placeholder: null | string;
      /** What is selected when the dialog opens: the core's `selection` as `[start, end]`; the UI computes none. */
      readonly selection: readonly [number, number]; readonly value: string }
  | { readonly choose: (value: string) => void; readonly kind: 'choice';
      readonly options: readonly { readonly label: string; readonly value: string }[]; readonly selected: string }
  | { readonly change: (value: string) => void; readonly kind: 'secret'; readonly value: string }
  | { readonly kind: 'check'; readonly on: boolean; readonly toggle: () => void });
export type ItemModel = {
  readonly kind: EntryKind; readonly modified: string; readonly name: string; readonly newer: boolean;
  readonly size: string;
};
export type QuestionBodyModel =
  | { readonly kind: 'delete'; readonly mode: DeleteMode; readonly more: null | string;
      readonly names: readonly string[] }
  | { readonly kind: 'transfer'; readonly more: null | string; readonly names: readonly string[] }
  | { readonly existing: ItemModel; readonly incoming: ItemModel; readonly kind: 'conflict' }
  | { readonly item: string; readonly kind: 'error'; readonly reason: string }
  | { readonly item: string; readonly kind: 'protected' }
  | { readonly kind: 'form' };
export type QuestionModel = {
  readonly answers: readonly AnswerModel[];
  readonly body: QuestionBodyModel;
  /** Escape and the dialog's own cancel: the Cancel answer. */
  readonly cancel: () => void;
  readonly danger: null | string;
  readonly fields: readonly FieldModel[];
  /** The core's `forAll`, its label and letter resolved; `null` when the core offers none. */
  readonly forAll: null | { readonly label: string; readonly letter: string; readonly on: boolean;
                            readonly toggle: () => void };
  readonly id: number;
  readonly message: null | string;
  /** Answers each key the question takes; the kit attaches it to the dialog (`event.nativeEvent`). */
  readonly onKeyDown: (event: KeyboardEvent) => void;
  /** An answer was sent and not yet settled: the answers and fields are disabled. */
  readonly pending: boolean;
  readonly title: string;
};

// logic/question-keys.ts (pure)
/** Where the focus is, as the keys need it. */
export type FocusKind = 'button' | 'check' | 'other' | 'text';
export type KeyPress = { readonly alt: boolean; readonly ctrl: boolean; readonly focus: FocusKind;
                         readonly key: string; readonly meta: boolean };
export type QuestionKeys = {
  readonly answers: readonly { readonly key: AnswerKey; readonly letter: null | string }[];
  readonly default: AnswerKey;
  /** The "for all" letter when the check box is offered. */
  readonly forAll: null | string;
};
export type KeyOutcome =
  | { readonly key: AnswerKey; readonly kind: 'answer' }
  | { readonly kind: 'toggle-focused' }
  | { readonly kind: 'toggle-for-all' }
  | null;
export function keyOutcome(press: KeyPress, question: QuestionKeys): KeyOutcome;
/** `input[type=checkbox]` and `role=switch|checkbox` → 'check'; another input, a textarea → 'text'. */
export function keyPressOf(event: KeyboardEvent): KeyPress;

// logic/question-model.ts (pure)
export type QuestionLocal = { readonly forAll: boolean; readonly pending: boolean;
  readonly problems: readonly FieldProblem[]; readonly values: Readonly<Record<string, boolean | string>> };
export type QuestionActions = { readonly answer: (key: AnswerKey) => void; readonly setValue: (field: string,
  value: boolean | string) => void; readonly toggleForAll: () => void };
export function questionModel(view: QuestionView, local: QuestionLocal, actions: QuestionActions,
  i18n: Pick<I18n, 'locale' | 't' | 'tText'>): QuestionModel;
/** Every field's current value as the core takes it; `[]` for Cancel. */
export function fieldAnswers(view: QuestionView, local: QuestionLocal, answer: AnswerKey): readonly FieldAnswer[];

// logic/use-question.ts
/** The shown question with its texts resolved; the values typed so far and the core's refusals under the fields. */
export function useQuestion(): null | QuestionModel;

// kit/focus-trap.ts (pure)
/** The index that takes the focus after Tab (`back` for Shift+Tab) among `count` controls, wrapping; 0 when
 *  `current` is outside. */
export function nextFocus(count: number, current: number, back: boolean): number;

// kit/contract.ts
export type QuestionProps = { readonly question: QuestionModel };
export type DialogProps = {
  /** `aria-busy` while an answer is in flight. */
  readonly busy?: boolean;
  readonly children: ReactNode;
  /** The ids of the message and the danger (`aria-describedby`). */
  readonly describedBy?: string;
  /** Called on every key inside the dialog before the dialog's own Escape; a handled key calls `preventDefault`. */
  readonly onKeyDown?: (event: KeyboardEvent) => void;
  /** Escape (not prevented by `onKeyDown`), the `cancel` event and the close button. */
  readonly onClose: () => void;
  /** `alertdialog` when the question states a danger; `dialog` by default. */
  readonly role?: 'alertdialog' | 'dialog';
  readonly title: string;
};
// ThemeKit + readonly Question: ComponentType<QuestionProps>;
// FrameProps + /** The shown question, drawn over everything; `null` when none. */ readonly question: ReactNode;
```

- **The keys** (`keyOutcome`), in this order: a press with ⌘, Control or Option is `null`; `Escape` is Cancel;
  `Enter` on `button` is `null` (the button's own), on `check` is `toggle-focused`, elsewhere the default; a
  one-character key on `text` is `null` (it types); a key equal, case ignored (`toLocaleLowerCase`), to the "for
  all" letter is `toggle-for-all`; to an answer's letter is that answer; anything else (Tab included) is `null`.
  Shift is not a modifier here: `Shift+R` is `R`.
- **`onKeyDown`** applies the outcome and calls `preventDefault` when it is not `null`; while `pending`, an `answer`
  does nothing (the double Enter of review focus 2). `toggle-focused` clicks the focused element.
- **The model** computes nothing from counts, sizes or names (rulings R1 and R2): every label, letter, the danger,
  the message (the size line, a protected item's reason) and the "for all" label and letter by `tText`; the answers
  in the core's order; `default` from `view.default`; a body's `more` its `more` by `tText`, else `null`; an error's
  `reason` by `tText`; a text field's `selection` `[selection.start, selection.end]` as the core sent it; an item's
  `size` `formatSize` or `ui.question.size-unknown`, `modified` `formatDateTime` or `ui.question.date-unknown`,
  `newer` from the body's `newer` (03/02 adds those two keys; until then the conflict model is built and drawn by
  name only). A field's `problem` is the local problem's text, else the view's.
- **The state** (`useQuestion`): `{ id, values, forAll, pending, problems }`, started again whenever `view.id`
  changes: `values` from each field's initial value (a secret `''`), `forAll` off, `problems` the view's. `answer`
  sets `pending`, clears the problems and sends `answerQuestion(id, key, forAll && view.forAll !== null,
  fieldAnswers(…))` through `send`; once settled, `pending` is off and, when the store's `refusal.code` is
  `invalid-fields`, its `fields` are the problems. The typed values stay (review focus 5: typed again).
- **The dialog is the kit's `Dialog`** (ruling R6): `<Dialog busy={pending} describedBy={…} onClose={cancel}
  onKeyDown={onKeyDown} role={danger === null ? 'dialog' : 'alertdialog'} title={title}>`. It keeps its one
  `showModal()`, its focus of the first `[data-default]` on open, its focus back on close, its `cancel` event and its
  close button (`ui.kit.close`); Escape and the close button call the question's `cancel`. When the question has
  fields its first field carries `data-default` (it comes before the answers, so it takes the focus) and applies the
  core's `selection` when focused; else the default answer's button has it.
- **Accessibility**: `role="alertdialog"` when `danger` is set,
  `aria-labelledby` the title, `aria-describedby` the message and the danger, `aria-busy` while pending; each answer
  a `<button>` with `aria-keyshortcuts` its letter and a `<kbd aria-hidden>` beside its label, the letter's accessible
  text `ui.question.press`; a field's input `aria-describedby` its hint and problem, `aria-invalid` with a problem; on
  open the focus as agent's call 4 of the plan, on close back to what had it.
- **The modern kit**: inside `Dialog`, a `.mk-question` grid with `data-danger`; Tab and Shift+Tab are trapped by
  `nextFocus` over the dialog's enabled controls (the close button included) in the question's `onKeyDown`; the
  answers in one row, the default `data-variant="primary"` and `data-default`, a `danger` tone
  `data-variant="danger"`, the others `secondary`; the danger a line with the warning icon, in words.

```css
.mk-question                 /* the dialog's grid: gap --space-3; animation mk-question-enter --duration-3 --ease-enter */
@keyframes mk-question-enter /* from opacity 0, translateY(--distance-1); at rest under reduced motion */
.mk-question-names           /* the first names: margin 0; padding-inline-start --space-6 */
.mk-question-more, .mk-question-size  /* --text-secondary */
.mk-question-danger          /* flex, gap --space-2; --text-danger; the icon */
.mk-question-answers         /* flex; justify-content flex-end; gap --space-2; margin-top --space-2 */
.mk-question-key             /* the <kbd>: --text-tertiary, label type, margin-inline-start --space-1-5 */
.mk-question-for-all         /* flex; gap --space-2; align-items center */
.mk-field                    /* grid; gap --space-1 */
.mk-field-input              /* the text and secret input: the search field's look of plan 008, 1px --border-subtle */
.mk-field-hint               /* --text-secondary */
.mk-field-problem            /* --text-danger */
```

Only tokens; no colour, no raw length but `1px`; Safari 16 features only.

## Tests

`logic/question-keys.test.ts`:

- Negative: `Enter on a button is the button's own` (`null`), `a letter in a text field types`,
  `a letter in a secret field types` (focus `text`), `a letter with ⌘ answers nothing`,
  `a letter with Control or Option answers nothing`, `a letter no answer has is nothing`,
  `Cancel and a form's confirm have no letter`, `Tab is left to the kit`.
- Positive: `Escape is Cancel`, `Enter chooses the default` (the permanent delete's: Cancel),
  `Enter on a check box toggles it`, `a letter chooses its answer, case ignored`, `Shift with a letter is the letter`,
  `the "for all" letter toggles the check box`, `key press of reads the focus` (a checkbox, a switch, a text input, a
  button, the body).

`logic/question-model.test.ts`:

- Negative: `a secret field starts empty and its value is never in the view`, `Cancel sends no value`,
  `no more line when the core sends none`, `no "for all" when the core offers none`.
- Positive: `texts and letters are resolved` (`Move to the Trash`, `T`), `the permanent delete has its danger and Cancel
  as its default`, `the more line is the core's text` (42 items: "and 32 more" from `more`, with no arithmetic), `the
  size line is the message`, `a text field takes the core's selection` (`[0, 5]` as sent), `the "for all" box takes the
  core's label and letter`, `field answers carry every field` (text, choice, secret, check, each with its kind), `a
  local problem wins over the views`.

`logic/use-question.test.tsx` (over `ipc/mock.ts`):

- Negative: `no question is null`, `a second answer while pending sends nothing`,
  `a refused answer keeps the typed values` (the store's refusal `invalid-fields` with a problem under `name`; the
  value typed stays, the problem is shown), `a new question starts fresh` (another id: values, problems and "for all"
  reset), `the problems clear on the next answer`.
- Positive: `an answer sends its key for all and values`, `Escape sends Cancel`, `the "for all" letter toggles it and
  the answer carries it`, `pending is on until the reply settles`.

`kit/focus-trap.test.ts`:

- Negative: `no control gives zero`, `a current outside gives zero`.
- Positive: `Tab moves on and wraps`, `Shift+Tab moves back and wraps`.

`themes/modern/question.test.tsx` (happy-dom with the `showModal` shim of `modern.test.tsx`):

- Negative: `a permanent delete never makes delete the default` (Cancel holds `data-default` and the focus; Delete is
  `data-variant="danger"`), `no alertdialog without danger`, `the buttons are disabled while pending`,
  `Tab never leaves the dialog` (from the last control to the first and back), `there is one dialog element` (the
  question is inside the kit's `Dialog`, no second `<dialog>`).
- Positive: `a trash question focuses its default`, `alertdialog on danger and the danger in words`,
  `labelled by the title and described by message and danger`, `each letter is a kbd and a keyshortcut`,
  `a form focuses its first field with its selection` (`selectionStart`, `selectionEnd`),
  `a field problem is described and invalid`, `Escape calls cancel`, `the close button calls cancel`,
  `the focus returns on close`.

`themes/modern/modern.test.tsx` (`Dialog`): negative `a key prevented by onKeyDown does not close`; positive
`Dialog takes a role, a description and busy`, `Dialog without the new props draws as before` (the module view's
cases unchanged).

`app/screen.test.tsx`:

- Negative: `keys do not reach the core while a question is shown` (F2 and ArrowDown send nothing; the keymap is
  paused).
- Positive: `the question slot draws the shown question`, `the keys come back when the question closes`.

## Checks

- `npx vitest run src/logic src/kit src/themes src/app src/state` (in `app/ui`)
- `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npm run test:e2e:ui` (no screenshot changes: no spec shows a question yet)
- No component calls `invoke`; every string on screen is a `tText` of the core or a `ui.*` key
  (`i18n/keys.test.ts`).

## Docs

- `docs/architecture/README.md`, "UI": `ThemeKit.Question` and `FrameProps.question`, `useQuestion` (the model, the
  state it keeps: typed values, pending, the problems), `logic/question-keys.ts` (the keys' rules),
  `kit/focus-trap.ts` (beside `virtual-range.ts`), the keymap paused while a question is shown.

## Commit

`feat(ui): the question dialog, its model and its keys`
