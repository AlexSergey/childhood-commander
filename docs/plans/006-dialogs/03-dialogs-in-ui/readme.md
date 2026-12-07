# 006/03 — The dialogs in the UI

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, testing, engine, app, ui, docs

The question the engine shows (plan 02: `QuestionAsked`, `Snapshot.question`, `answer_question`) becomes a dialog
every kit draws and the keyboard alone answers. The logic turns the core's `QuestionView` into a model with its texts
resolved, keeps only what is typed and whether an answer is in flight, and decides each key by a pure function
(`keyOutcome`); the kit draws the model in a modal `<dialog>` with its focus trapped. The modern kit draws every body
(delete, transfer, conflict, error, protected, form) and every field (text, choice, secret, check box); the plain test
kit draws the same in plain markup. The old confirm (`ViewBody::Confirm`, `ConfirmView`, the kit's `Confirm`) leaves
the whole stack, and the plan ends with every dialog's screenshot and the keyboard's end-to-end tests. The design:
[`../00-design.md`](../00-design.md), "Design", "Implementation" ("The UI", "Dictionary keys", "Screenshots and
e2e", "Tests" — ui); decisions 2 and 8; agent's calls 8, 12 and 18 of the design; review focus 1, 2 and 4, and the
acceptance lines "usable from the keyboard alone" and "screenshots of every dialog in every state" of
[`../readme.md`](../readme.md).

Depends on plan 01 (the core's question texts in `crates/core/locales/en.json`, the builders whose shapes the
fixtures copy: the size in `message`, "and N more" in `more`, `forAll` with its letter, a protected item's reason in
`message`, a text field's `selection` range) and plan 02 (the IPC: `QuestionView` and its types in
`bindings.generated.ts`, `CoreState.question`, `Refusal.fields` and `refuse(…, fields)` in `ipc/mock.ts` (02/01);
`answerQuestion` in `ipc/` and the eighteenth command, which `ipc/mock.ts` and `e2e/core-mock.ts` take from
`COMMANDS` (02/04)).

## Steps

| #   | Step                                                                          | Status      | Consumes             |
| --- | ----------------------------------------------------------------------------- | ----------- | -------------------- |
| 01  | [The question's model, its keys and the dialog](./01-the-model-and-the-dialog.md) | ✔️ done     | plans 01, 02         |
| 02  | [The conflict, the protected item and every field](./02-conflict-protected-and-fields.md) | ✔️ done     | 03/01                |
| 03  | [The old confirm removed](./03-the-old-confirm-removed.md)                     | ✔️ done     | 03/01, 03/02, 02/02  |
| 04  | [Every dialog's screenshot and the keyboard end to end](./04-screenshots-and-keyboard-e2e.md) | ✔️ done     | 03/01–03/03, 02/04   |

The steps run in order: 02 and 03 both edit `themes/modern/` and the plain kit, 04 draws what 01–03 built.

## Agent's calls (to check)

1. **The model's builder is its own pure file**: `logic/question-model.ts` turns a `QuestionView` and the typed
   state into the `QuestionModel`; `use-question.ts` holds only the state and the sending, so both stay small and the
   builder is tested without React (03/01). Beyond the design's file list.
2. **`KeyOutcome` gains `{ kind: 'toggle-focused' }`**: Enter on a check box toggles it, which the native control does
   on Space only; the hook clicks the focused check box. The design's type changes in `00-design.md` in the same
   commit (03/01).
3. **The size line and "and N more" are the core's texts** (rulings R1 and R5): the size is in the question's
   `message` (`core.question.size`), "and N more" is the body's `more`, a protected item's reason is the `message`;
   the model resolves them with `tText` and computes nothing from counts or sizes. `ItemModel` carries `kind:
   EntryKind` so a pair of another kind says so. `00-design.md` holds the models as written with the rulings.
4. **The focus on open**: the first field when the question has fields (a form, a transfer's destination), else the
   default answer's button; a text field's selection is the core's `selection` range (ruling R2), applied with
   `setSelectionRange`; the UI computes no range and holds no copy of `extension_of` (03/01).
5. **Choice and check box fields reuse the settings' controls** (`SettingControl`'s segmented, select and switch of
   plan 008), fed by a `ChoiceControl` or a `ToggleControl` made from the field's model, disabled while an answer is
   in flight; no second control is drawn (03/02).
6. **A field refusal stays local**: the hook sends through `send` (the notice line shows the core's
   `core.error.invalid-fields` as for every refusal) and, once the send settles, when the store's `refusal.code` is
   `invalid-fields`, keeps its `fields` as the problems under the fields until the next answer (03/01).
7. **Cancel sends no value**: the Cancel answer goes with `values: []`, so a typed secret is never sent for nothing
   (03/01).
8. **`ui.question.press` is added with the letters in 03/01**, as the `<kbd>`'s accessible text; the other
   `ui.question.*` keys come with the bodies that use them (03/02), as the keys test asks every key to be used.
9. **A held answer in the e2e mock**: `e2e/core-mock.ts` gains `holding()`, an answer that never settles, for the
   `question-pending` screenshot and the double Enter test (03/04).
10. **The old confirm's screenshots and mockups**: `confirm-*.png` and `confirm-danger-*.png` are removed with
    `git rm` in 03/03; `docs/mockups/0.2.0/confirm*.png` stay, as a released mockup changes only with the user's
    approval (04/03 offers the new ones).

11. **The question is drawn inside each kit's existing `Dialog`** (ruling R6): `DialogProps` gain the optional
    `busy`, `describedBy`, `onKeyDown` and `role`; no second `<dialog>` repeats its open, focus and close logic
    (03/01).

## Conclusions

Built in 4 steps, 8 commits (steps 01, 02 and 04 with their review's fixes, step 02 in two rounds), on
`feat/006-dialogs` (`30e1136`, `0f4553f`, `20f3194`, `4f592d9`, `7093b4f`, `8434a08`, `b3e6746`, `213d176`).

- **Built**: `logic/question-model.ts`, `logic/use-question.ts` and `logic/question-keys.ts` (`keyOutcome`,
  `keyPressOf`), `kit/focus-trap.ts`, `ThemeKit.Question` in the frame's slot `FrameProps.question`, drawn inside each
  kit's `Dialog`; the modern kit's bodies (delete, transfer, conflict with both items side by side, error, protected,
  form) and fields (text with the core's selection, choice and check box reusing the settings' controls, secret);
  the plain kit's question; `ViewBody::Confirm`, `ConfirmView` and the kit's `Confirm` removed through the whole stack
  with the `confirm*` screenshots; `kit-swap` over every kind of question; the e2e mock's `holding()`,
  `e2e/fixtures/questions.ts`, 18 `question-*` screenshots in each browser and `e2e/questions.spec.ts`.
- **Decided** (the rulings of the reviews): what was typed, a secret included, is dropped as soon as its question
  closes or another is shown, and kept only across a refusal of the same question; a press while an input method
  composes answers nothing, and a select or an editable text types like an input; after a refusal the focus goes to
  the first refused field, else back to the control that had it; a focused choice option keeps its Enter and takes no
  answer letter; the `<kbd>`'s text is its `title`, the shortcut announced by `aria-keyshortcuts`; an
  `invalid-fields` refusal stays in the dialog under its fields and not on the page's notice line, which the dialog
  would hide; the "for all" box is styled with tokens (`--size-check`) and the letters on an accent or danger button
  read `--text-on-accent`; the keyboard test checks that the focus returns to what had it before the dialog (the
  panels hold no focusable list), as the step's notes say.
- **Parked** (review minors, none a breach): only a text first field gets `data-default`; the settle-after-close race
  of `useQuestion` has no test and `waitedRef` persists across a question switch while pending; a folder's size
  reads "Size unknown"; the "no Replace" test asserts only the fixture's list; a doc comment over 120 columns in
  `question-keys.ts`; the second-Enter barrier of `kit-swap.test.tsx` is weak if `aria-busy` were never set; the
  invalid-fields notice rule keys on the refusal's code, not the command; the brief's `ChoiceField`, `CheckField` and
  `SecretField` are merged into `OptionField` and `TextInput` (one text input serves text and secret).
- **Left for later**: the `question-*` screenshots are offered to the user as the next mockups; the released `0.2.0`
  mockups keep their `confirm*.png` until the user approves (`docs/mockups/README.md` unchanged).
