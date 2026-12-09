import { expect, type Locator, type Page, test } from '@playwright/test';

import { answering, holding, pushEvent, refusing } from './core-mock';
import { asked, askingDictionary, closed, nameTaken, openAsking, questions, titles } from './fixtures/questions';
import { argsOf, commandNames, openBrowse } from './open-browse';

const closing = { answerQuestion: answering(null, [closed(1)]) };

type Sent = { readonly answer: string; readonly forAll: boolean; readonly values: readonly unknown[] };

const answersSent = async (page: Page): Promise<readonly Sent[]> => (await argsOf(page, 'answer_question')) as Sent[];

const focusedIn = (dialog: Locator): Promise<boolean> =>
  dialog.evaluate((element) => element.contains(document.activeElement));

test.describe('negative cases', () => {
  test('Enter on a permanent delete sends Cancel', async ({ page }) => {
    await openAsking(page, questions.deletePermanent, titles.deletePermanent, closing);

    await page.keyboard.press('Enter');

    await expect.poll(() => answersSent(page)).toHaveLength(1);
    expect(await answersSent(page)).toMatchObject([{ answer: 'cancel', values: [] }]);
  });

  test('a letter typed in the name field types and answers nothing', async ({ page }) => {
    const dialog = await openAsking(page, questions.form, titles.form, closing);
    const name = dialog.getByRole('textbox', { name: 'Name' });
    await expect(name).toBeFocused();

    await page.keyboard.type('k');

    await expect(name).toHaveValue('k');
    expect(await answersSent(page)).toEqual([]);
  });

  test('a letter with ⌘ answers nothing', async ({ page }) => {
    await openAsking(page, questions.trash, titles.trash, closing);

    await page.keyboard.press('Meta+T');
    // The barrier: Escape is answered after the letter, so a letter that answered would be the first answer sent.
    await page.keyboard.press('Escape');

    await expect.poll(() => answersSent(page)).toHaveLength(1);
    expect(await answersSent(page)).toMatchObject([{ answer: 'cancel', values: [] }]);
  });

  test('a second Enter while an answer is in flight sends nothing', async ({ page }) => {
    const dialog = await openAsking(page, questions.trash, titles.trash, { answerQuestion: holding() });

    await page.keyboard.press('Enter');
    await expect(dialog.getByRole('button', { name: 'Move to the Trash' })).toBeDisabled();
    await page.keyboard.press('Enter');
    // The guard is synchronous: a second answer is refused before the page calls the core, so the call is recorded
    // (or not) within the key press.

    expect(await answersSent(page)).toMatchObject([{ answer: 'confirm' }]);
  });

  test('Tab never leaves the dialog', async ({ page }) => {
    const dialog = await openAsking(page, questions.form, titles.form, closing);
    const controls = await dialog.locator('button, input, select, [tabindex="0"], [role="radio"]').count();

    for (let press = 0; press <= controls + 1; press += 1) {
      await page.keyboard.press('Tab');
      expect(await focusedIn(dialog)).toBe(true);
    }
    for (let press = 0; press <= controls + 1; press += 1) {
      await page.keyboard.press('Shift+Tab');
      expect(await focusedIn(dialog)).toBe(true);
    }
  });

  test('a locked item draws no Cancel button, and Escape still sends Cancel', async ({ page }) => {
    const dialog = await openAsking(page, questions.protectedLocked, titles.protectedLocked, closing);

    await expect(dialog.getByRole('button', { name: /^No/u })).toBeFocused();
    await expect(dialog.getByRole('button', { name: 'Cancel' })).toHaveCount(0);
    await page.keyboard.press('Escape');

    await expect.poll(() => answersSent(page)).toHaveLength(1);
    expect(await answersSent(page)).toMatchObject([{ answer: 'cancel', values: [] }]);
  });

  test("a locked item's close button sends Cancel", async ({ page }) => {
    const dialog = await openAsking(page, questions.protectedLocked, titles.protectedLocked, closing);

    await dialog.getByRole('button', { name: 'Close' }).click();

    await expect.poll(() => answersSent(page)).toHaveLength(1);
    expect(await answersSent(page)).toMatchObject([{ answer: 'cancel', values: [] }]);
  });

  test('no panel key reaches the core while a question is shown', async ({ page }) => {
    await openAsking(page, questions.trash, titles.trash, closing);
    const before = await commandNames(page);

    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('Tab');
    await page.keyboard.press('F2');
    // The barrier: Escape answers Cancel, so once that answer is recorded every key before it has been handled.
    await page.keyboard.press('Escape');

    await expect.poll(() => answersSent(page)).toHaveLength(1);
    expect((await commandNames(page)).slice(before.length)).toEqual(['answer_question']);
  });
});

test.describe('positive cases', () => {
  test('Enter sends the default', async ({ page }) => {
    await openAsking(page, questions.trash, titles.trash, closing);

    await page.keyboard.press('Enter');

    await expect.poll(() => answersSent(page)).toHaveLength(1);
    expect(await answersSent(page)).toMatchObject([{ answer: 'confirm', forAll: false, values: [] }]);
  });

  test('Escape sends Cancel', async ({ page }) => {
    await openAsking(page, questions.trash, titles.trash, closing);

    await page.keyboard.press('Escape');

    await expect.poll(() => answersSent(page)).toHaveLength(1);
    expect(await answersSent(page)).toMatchObject([{ answer: 'cancel', values: [] }]);
  });

  for (const [letter, answer] of [
    ['R', 'replace'],
    ['K', 'keep-both'],
    ['E', 'rename-existing'],
    ['O', 'replace-if-older'],
    ['Z', 'replace-if-size-differs'],
    ['U', 'resume'],
    ['S', 'skip'],
  ] as const) {
    test(`the letter ${letter} sends ${answer}`, async ({ page }) => {
      await openAsking(page, questions.conflictEveryAnswer, titles.conflict, closing);

      await page.keyboard.press(letter);

      await expect.poll(() => answersSent(page)).toHaveLength(1);
      expect(await answersSent(page)).toMatchObject([{ answer, forAll: false }]);
    });
  }

  for (const [letter, answer] of [
    ['Y', 'replace'],
    ['N', 'skip'],
  ] as const) {
    test(`on a locked item the letter ${letter} sends ${answer}`, async ({ page }) => {
      await openAsking(page, questions.protectedLocked, titles.protectedLocked, closing);

      await page.keyboard.press(letter);

      await expect.poll(() => answersSent(page)).toHaveLength(1);
      expect(await answersSent(page)).toMatchObject([{ answer, forAll: false }]);
    });
  }

  test('Enter on a locked item sends No', async ({ page }) => {
    await openAsking(page, questions.protectedLocked, titles.protectedLocked, closing);

    await page.keyboard.press('Enter');

    await expect.poll(() => answersSent(page)).toHaveLength(1);
    expect(await answersSent(page)).toMatchObject([{ answer: 'skip' }]);
  });

  test('A toggles "for all" and the answer carries it', async ({ page }) => {
    const dialog = await openAsking(page, questions.conflict, titles.conflict, closing);
    const forAll = dialog.getByRole('checkbox', { name: 'Do the same for the remaining items' });

    await page.keyboard.press('A');
    await expect(forAll).toBeChecked();
    await page.keyboard.press('K');

    await expect.poll(() => answersSent(page)).toHaveLength(1);
    expect(await answersSent(page)).toMatchObject([{ answer: 'keep-both', forAll: true }]);
  });

  test('a refused field shows its text and keeps the typed values', async ({ page }) => {
    const dialog = await openAsking(page, questions.form, titles.form, { answerQuestion: refusing(nameTaken) });
    const name = dialog.getByRole('textbox', { name: 'Name' });

    await expect(name).toBeFocused();
    await page.keyboard.type('Photos');
    await page.keyboard.press('Enter');

    await expect(dialog.getByText('“Photos” is already taken here.')).toBeVisible();
    await expect(name).toHaveAttribute('aria-invalid', 'true');
    await expect(name).toHaveValue('Photos');
    await expect(dialog).toBeVisible();
    await expect(page.locator('.mk-notice')).toHaveCount(0);
    expect(await answersSent(page)).toHaveLength(1);
  });

  // The panels hold no focusable list (the keys go to the page), so the focus returns to what had it before the dialog.
  test('the focus returns to what had it after the dialog closes', async ({ page }) => {
    await openBrowse(page, { getDictionary: askingDictionary(), ...closing });
    const gear = page.getByRole('button', { exact: true, name: 'Settings' });
    await gear.focus();
    await pushEvent(page, asked(questions.trash));
    const dialog = page.getByRole('dialog', { name: titles.trash });
    await expect(dialog.getByRole('button', { name: 'Move to the Trash' })).toBeFocused();

    await page.keyboard.press('Escape');

    await expect(dialog).toBeHidden();
    await expect(gear).toBeFocused();
  });
});
