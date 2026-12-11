import { expect, type Locator, type Page, test } from '@playwright/test';

import type { Event, Refusal } from '../src/ipc/bindings.generated';

import { maskQuestion } from '../src/test/questions';
import { answering, refusing } from './core-mock';
import { browseSnapshot, DOCUMENTS, NOTES, panelView, PHOTOS, README, text } from './fixtures/browse';
import { asked, askingDictionary, closed, questions, titles } from './fixtures/questions';
import { argsOf, openBrowse } from './open-browse';

// The keys ask the core for the mask dialog; the core's question, its answer and the panel it sends back are mocked.

type Answers = Parameters<typeof openBrowse>[1];

const left = (page: Page): Locator => page.getByRole('region', { name: 'Left panel' });

const count = (value: number): { readonly kind: 'count'; readonly value: number } => ({ kind: 'count', value });

/** The panel once `*.txt` has selected `notes.txt`: the row marked, one selected, the status the core words. */
const maskApplied: Event = {
  panel: 'left',
  type: 'panel-changed',
  view: {
    ...panelView({
      cursor: NOTES.id,
      entries: [DOCUMENTS, PHOTOS, { ...NOTES, selected: true }, README],
      status: text('core.panel.mask.matched', {
        count: count(1),
        mask: { kind: 'text', value: '*.txt' },
        selected: count(1),
      }),
    }),
    selected: 1,
  },
};

/** The refusal of a mask with two bars, under the field. */
const twoBars: Refusal = {
  code: 'invalid-fields',
  fields: [{ field: 'mask', text: text('core.field.problem.pattern.two-bars') }],
  text: text('core.error.invalid-fields'),
};

const asking = { selectByMask: answering(null, [asked(questions.selectByMask)]) };

/** Opens the app with the cursor on `notes.txt` and the mask dialog answered by `answers`. */
const openOnNotes = async (page: Page, answers: Answers = {}): Promise<void> => {
  await openBrowse(
    page,
    { getDictionary: askingDictionary(), ...asking, ...answers },
    { snapshot: browseSnapshot({}, NOTES.id) },
  );
};

/** Presses `key` and waits for the mask dialog. */
const ask = async (page: Page, key: string): Promise<Locator> => {
  await page.keyboard.press(key);
  const dialog = page.getByRole('dialog', { name: titles.selectByMask });

  await expect(dialog).toBeVisible();

  return dialog;
};

test.describe('negative cases', () => {
  test('without remembered masks no list is shown', async ({ page }) => {
    await openOnNotes(page);
    const dialog = await ask(page, 'Shift+Equal');

    await expect(dialog.getByRole('textbox', { name: 'Mask' })).toBeVisible();
    await expect(dialog.getByRole('list', { name: 'Recent' })).toHaveCount(0);
  });

  test('an invalid mask keeps the dialog with the problem under the field', async ({ page }) => {
    await openOnNotes(page, { answerQuestion: refusing(twoBars) });
    const dialog = await ask(page, 'Shift+Equal');
    const mask = dialog.getByRole('textbox', { name: 'Mask' });

    await expect(mask).toBeFocused();
    await page.keyboard.type('*.txt|a|b');
    await page.keyboard.press('Enter');

    await expect(dialog.getByText('Use “|” only once: the masks after it are left out.')).toBeVisible();
    await expect(mask).toHaveAttribute('aria-invalid', 'true');
    await expect(mask).toHaveValue('*.txt|a|b');
    await expect(dialog).toBeVisible();
    expect(await argsOf(page, 'answer_question')).toHaveLength(1);
  });

  test('Escape cancels and nothing is selected', async ({ page }) => {
    await openOnNotes(page, { answerQuestion: answering(null, [closed(1)]) });
    const dialog = await ask(page, 'Shift+Equal');

    await page.keyboard.press('Escape');

    await expect(dialog).toHaveCount(0);
    expect(await argsOf(page, 'answer_question')).toMatchObject([{ answer: 'cancel', values: [] }]);
    await expect(left(page).locator('[data-selected]')).toHaveCount(0);
  });
});

test.describe('positive cases', () => {
  test("+ asks with the core's proposal selected whole and Enter selects", async ({ page }) => {
    await openOnNotes(page, { answerQuestion: answering(null, [closed(1), maskApplied]) });
    const dialog = await ask(page, 'Shift+Equal');
    const mask = dialog.getByRole('textbox', { name: 'Mask' });

    expect(await argsOf(page, 'select_by_mask')).toEqual([{ mode: 'add', panel: 'left' }]);
    await expect(mask).toHaveValue('*.txt');
    expect(await mask.evaluate((field: HTMLInputElement) => [field.selectionStart, field.selectionEnd])).toEqual([
      0, 5,
    ]);
    await page.keyboard.press('Enter');

    await expect(dialog).toHaveCount(0);
    expect(await argsOf(page, 'answer_question')).toMatchObject([
      {
        answer: 'confirm',
        values: [
          { field: 'mask', value: { kind: 'text', value: '*.txt' } },
          { field: 'folders', value: { kind: 'check', value: false } },
        ],
      },
    ]);
    await expect(left(page).locator('[data-selected]')).toHaveCount(1);
    await expect(left(page).locator('[data-selected]')).toContainText('notes');
    await expect(left(page).locator('.mk-status')).toHaveText('“*.txt” matches 1 entry, 1 selected');
  });

  test('Folders too is answered with the mask', async ({ page }) => {
    await openOnNotes(page, { answerQuestion: answering(null, [closed(1), maskApplied]) });
    const dialog = await ask(page, 'Shift+Equal');

    await dialog.getByRole('switch', { name: 'Folders too' }).focus();
    await page.keyboard.press('Space');
    // Enter on the switch would toggle it back: the answer is Enter in the field.
    await dialog.getByRole('textbox', { name: 'Mask' }).focus();
    await page.keyboard.press('Enter');

    await expect(dialog).toHaveCount(0);
    expect(await argsOf(page, 'answer_question')).toMatchObject([
      {
        answer: 'confirm',
        values: [
          { field: 'mask', value: { kind: 'text', value: '*.txt' } },
          { field: 'folders', value: { kind: 'check', value: true } },
        ],
      },
    ]);
  });

  test('a remembered mask is picked with ArrowDown and Enter', async ({ page }) => {
    await openOnNotes(page, {
      answerQuestion: answering(null, [closed(1), maskApplied]),
      selectByMask: answering(null, [asked(questions.selectByMaskRecent)]),
    });
    const dialog = await ask(page, 'Shift+Equal');
    const mask = dialog.getByRole('textbox', { name: 'Mask' });

    await expect(dialog.getByRole('list', { name: 'Recent' }).getByRole('button')).toHaveText(['*.md', '*.jpg']);
    await page.keyboard.press('ArrowDown');
    await expect(dialog.getByRole('button', { name: '*.md' })).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(mask).toHaveValue('*.md');
    await expect(mask).toBeFocused();
    await page.keyboard.press('Enter');

    await expect(dialog).toHaveCount(0);
    expect(await argsOf(page, 'answer_question')).toMatchObject([
      { answer: 'confirm', values: [{ field: 'mask', value: { kind: 'text', value: '*.md' } }, { field: 'folders' }] },
    ]);
  });

  test('keypad + asks the same', async ({ page }) => {
    await openOnNotes(page);

    await ask(page, 'NumpadAdd');

    expect(await argsOf(page, 'select_by_mask')).toEqual([{ mode: 'add', panel: 'left' }]);
  });

  test('- asks to unselect by mask', async ({ page }) => {
    await openOnNotes(page, { selectByMask: answering(null, [asked(maskQuestion('remove', '*.txt'))]) });

    await page.keyboard.press('Minus');
    const dialog = page.getByRole('dialog', { name: 'Unselect by mask' });

    await expect(dialog).toBeVisible();
    await expect(dialog.getByRole('button', { name: 'Unselect' })).toBeVisible();
    expect(await argsOf(page, 'select_by_mask')).toEqual([{ mode: 'remove', panel: 'left' }]);
  });
});
