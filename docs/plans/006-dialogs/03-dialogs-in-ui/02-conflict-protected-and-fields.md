# 006/03/02 — The conflict, the protected item and every field

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** ui, docs

The modern kit draws the two bodies 03/01 left by name only and the three field kinds it left by label: the conflict as
two columns, "Existing" and "Incoming", each with its kind, size and date and the newer one marked in words; the
protected item with its path (why is the question's message); a choice, a secret and a check box. Both kits gain the
`ui.question.*` words. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The UI": the modern kit,
"Dictionary keys" UI); agent's calls 7, 9 and 10 of the design; agent's calls 3 and 5 of [the plan](./readme.md); review
focus 4 and 5.

## Consumes

Step 03/01: `QuestionModel`, `QuestionBodyModel` (`conflict`, `protected`), `ItemModel`, `FieldModel` (`choice`,
`secret`, `check`), `questionModel`, `QuestionBody`, `QuestionFields`, `src/test/questions.ts`, the plain kit's
`Question`. Plan 008: `SettingControl` (`themes/modern/setting-control.tsx`: segmented up to three options, select
above, switch) and its `ChoiceControl`, `ToggleControl` models. Plan 01: `core.question.protected.why.*`, the protected
question's `message` (its reason, ruling R4).

## Files

- `app/ui/src/logic/question-model.ts` — the conflict's `ItemModel`s (size, date, kind, newer) with the keys below.
- `app/ui/src/themes/modern/question-body.tsx` — `ConflictBody` (a two-column `<dl>`-like grid, a column per item:
  its heading `ui.question.existing` / `ui.question.incoming`, the name, the kind's icon, the size, the date, and
  `ui.question.newer` beside the newer one's date), `ProtectedBody` (the path; why is the question's `message`,
  drawn by `Question` as every message is).
- `app/ui/src/themes/modern/question-fields.tsx` — `ChoiceField` and `CheckField` through `SettingControl` (a
  `ChoiceControl` `{ choose, disabled: pending, kind: 'choice', options, value: selected }`, a `ToggleControl`
  `{ disabled: pending, kind: 'toggle', set: () => toggle(), value: on }`), labelled by the field's label;
  `SecretField` an `<input type="password" autocomplete="off">` with the text field's look and no value from the
  core.
- `app/ui/src/themes/modern/dialogs.css` — `.mk-question-pair`, `.mk-question-item`, `.mk-question-item-heading`,
  `.mk-question-newer`, `.mk-question-path` (below).
- `app/ui/src/test/plain-kit/index.tsx` — the conflict's column headings and "Newer" in the plain kit too.
- `app/ui/src/locales/en.json` — `ui.question.existing` ("Existing"), `ui.question.incoming` ("Incoming"),
  `ui.question.newer` ("Newer"), `ui.question.size-unknown` ("Size unknown"), `ui.question.date-unknown` ("Date
  unknown").
- `app/ui/src/test/questions.ts` — `conflictQuestion` variants: `incomingNewer`, `everyAnswer` (Resume offered, "for
  all"), `dateUnknown`, `kindDiffers` (a file against a folder).
- Tests: `logic/question-model.test.ts`, `themes/modern/question.test.tsx`.

## Produces

```ts
// question-model.ts: an ItemModel from ItemFacts and the body's `newer`
const itemModel = (facts: ItemFacts, newer: boolean, i18n): ItemModel;
//   size: facts.size === null ? t('ui.question.size-unknown') : formatSize(facts.size, locale)
//   modified: facts.modified === null ? t('ui.question.date-unknown') : formatDateTime(facts.modified, locale)
//   newer: Newer 'existing' marks existing, 'incoming' marks incoming, 'same' and null mark neither
```

```css
.mk-question-pair          /* grid; two equal columns; gap --space-4 */
.mk-question-item          /* grid; gap --space-1; padding --space-3; 1px --border-subtle; radius --radius-6 */
.mk-question-item-heading  /* label type; --text-secondary */
.mk-question-newer         /* --accent-text; the word, never colour alone */
.mk-question-path          /* the protected item's and the error's path: break-word, --text-secondary */
```

- A conflict never draws a Replace button when the core did not offer it: the answers are the core's (call 9 of the
  design); the body only shows the facts.
- The secret's input value lives in the model's state only; nothing writes it into an attribute, a `title` or a
  log.

## Tests

`logic/question-model.test.ts`:

- Negative: `an unknown size and date say so in words`, `the same date marks neither item newer`, `no date marks
  neither item newer`.
- Positive: `the incoming newer item is marked`, `a folder against a file keeps each item's kind`, `a protected
  item's reason is its message` (each `Why`: the message resolves `core.question.protected.why.<why>`; the body holds
  the path only).

`themes/modern/question.test.tsx`:

- Negative: `a kind that differs offers no Replace button` (from `kindDiffers`), `a secret field shows no value
  from the core and its typed value is no attribute`, `a choice and a check box are disabled while pending`.
- Positive: `the conflict draws Existing and Incoming side by side with Newer in words`, `every answer of a pair is
  drawn in the core's order with its letter` (`everyAnswer`: R, K, E, O, Z, U, S, then Cancel), `a choice is a
  segmented control and chooses`, `a check box is a switch and toggles`, `a secret is a password input that types`,
  `the protected item shows its path and why`.

## Checks

- `npx vitest run src/logic src/themes src/i18n` (in `app/ui`)
- `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npx vitest run src/themes/modern/tokens src/test/css-guard.test.ts` (tokens only, no raw length, Safari 16)

## Docs

None (03/01 described the dialog; 03/04 lists the screenshots).

## Commit

`feat(ui): the conflict, the protected item and every field kind in the dialog`
