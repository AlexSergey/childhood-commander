import { expect, type Locator, type Page, test } from '@playwright/test';

import { answering } from './core-mock';
import { browseSnapshot, NOTES } from './fixtures/browse';
import { asked, askingDictionary, closed, questions, titles } from './fixtures/questions';
import { argsOf, openBrowse } from './open-browse';

// F10 asks the core to quit; the core's question, its answer and the closing are mocked. The app ends in the shell.

type Answers = Parameters<typeof openBrowse>[1];

/** Opens the app with the quit question asked by `ask_quit`. */
const open = async (page: Page, answers: Answers = {}): Promise<void> => {
  await openBrowse(
    page,
    { askQuit: answering(null, [asked(questions.quit)]), getDictionary: askingDictionary(), ...answers },
    { snapshot: browseSnapshot({}, NOTES.id) },
  );
};

/** Presses F10 and waits for the quit dialog. */
const ask = async (page: Page): Promise<Locator> => {
  await page.keyboard.press('F10');
  const dialog = page.getByRole('dialog', { name: titles.quit });

  await expect(dialog).toBeVisible();

  return dialog;
};

test.describe('negative cases', () => {
  test('Escape on the quit question cancels', async ({ page }) => {
    await open(page, { answerQuestion: answering(null, [closed(1)]) });
    const dialog = await ask(page);

    await page.keyboard.press('Escape');

    await expect(dialog).toHaveCount(0);
    expect(await argsOf(page, 'answer_question')).toMatchObject([{ answer: 'cancel', values: [] }]);
  });
});

test.describe('positive cases', () => {
  test('F10 asks to quit with Quit as the default', async ({ page }) => {
    await open(page);
    const dialog = await ask(page);

    expect(await argsOf(page, 'ask_quit')).toHaveLength(1);
    await expect(dialog.getByRole('button', { name: 'Quit' })).toBeFocused();
  });

  test('Enter answers Quit', async ({ page }) => {
    await open(page, { answerQuestion: answering(null, [closed(1), { type: 'quit-confirmed' }]) });
    const dialog = await ask(page);

    await page.keyboard.press('Enter');

    await expect(dialog).toHaveCount(0);
    expect(await argsOf(page, 'answer_question')).toMatchObject([{ answer: 'confirm', values: [] }]);
  });
});
