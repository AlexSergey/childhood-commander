import { expect, type Locator, type Page, test } from '@playwright/test';

import type { Event, PanelId, PanelView, QuestionView, Text } from '../src/ipc/bindings.generated';

import { translateText } from '../src/i18n/translate';
import { ZONE_LOCKED } from '../src/test/fixtures';
import { answering, inSequence, pushEvent } from './core-mock';
import { dictionary, MY_PHONE, OTHER_PHONE, panelView, phoneRoot, PHOTOS, text, twoPhones } from './fixtures/browse';
import { asked, closed } from './fixtures/questions';
import { phoneNotReady, phoneRefused } from './fixtures/screens';
import { argsOf, openBrowse } from './open-browse';
import { sandboxCases } from './sandbox-cases';

// Phones by the keyboard alone, on the mocked core; what the core itself says of them is in the replayed cases.

const words = dictionary();

const wordsOf = (said: Text): string => translateText(words, 'en', said);

const region = (page: Page, panel: PanelId): Locator =>
  page.getByRole('region', { name: panel === 'left' ? 'Left panel' : 'Right panel' });

const rows = (page: Page, panel: PanelId): Locator => region(page, panel).getByRole('option');

const tab = (page: Page, panel: PanelId, name: string): Locator =>
  region(page, panel).getByRole('tab', { exact: true, name });

const shows = (panel: PanelId, view: PanelView): Event => ({ panel, type: 'panel-changed', view });

// Opens the last place but `back` of the panel's, from the tab it shows now.
const openFromTheEnd = async (page: Page, panel: PanelId, back: number): Promise<void> => {
  await tab(page, panel, 'Macintosh HD').focus();
  await page.keyboard.press('End');
  for (let step = 0; step < back; step += 1) {
    await page.keyboard.press('ArrowLeft');
  }
  await page.keyboard.press('Enter');
};

// The question as the core asked it in a case of `android.toml`.
const deleteFirst = (): QuestionView => {
  const events = sandboxCases()
    .filter(({ feature }) => feature === 'android')
    .flatMap(({ cases }) => cases.flatMap(({ steps }) => steps.flatMap((step) => step.events)));
  const question = events
    .filter((event) => event.type === 'question-asked')
    .find((event) => event.question.title.key === 'core.question.delete-first.title');

  if (question === undefined) {
    throw new Error('No case of a phone asks the delete-first question');
  }

  return question.question;
};

// The delete-first question on the screen.
const askDeleteFirst = async (page: Page): Promise<Locator> => {
  const question = deleteFirst();
  const byDefault = question.answers.find(({ key }) => key === question.default);

  if (question.message === null || byDefault === undefined) {
    throw new Error('The delete-first question says nothing or has no default answer');
  }

  await openBrowse(page, { answerQuestion: answering(null, [closed(question.id)]) }, { snapshot: twoPhones() });
  await pushEvent(page, asked(question));
  const dialog = page
    .getByRole('dialog')
    .or(page.getByRole('alertdialog'))
    .and(page.getByLabel(wordsOf(question.title)));

  await expect(dialog).toContainText(wordsOf(question.message));
  await expect(dialog.getByRole('button', { exact: true, name: wordsOf(byDefault.label) })).toBeFocused();

  return dialog;
};

test.describe('negative cases', () => {
  test("a locked phone's tab says why and keeps the panel", async ({ page }) => {
    await openBrowse(page, { openZone: answering(null, [phoneRefused]) }, { snapshot: phoneNotReady() });
    await expect(rows(page, 'left')).not.toHaveCount(0);
    const before = await rows(page, 'left').allTextContents();

    await expect(tab(page, 'left', ZONE_LOCKED.name)).toHaveAccessibleDescription(words['core.source.locked'] ?? '');
    await openFromTheEnd(page, 'left', 0);

    await expect(page.getByRole('status')).toContainText(words['core.source.locked'] ?? '');
    expect(await argsOf(page, 'open_zone')).toEqual([{ panel: 'left', zone: ZONE_LOCKED.id }]);
    await expect(rows(page, 'left')).toHaveText(before);
    await expect(tab(page, 'left', 'Macintosh HD')).toHaveAttribute('aria-selected', 'true');
  });

  for (const [key, answer] of [
    ['Escape', 'cancel'],
    ['Enter', 'skip'],
  ] as const) {
    test(`${key} on the delete-first question ${answer === 'cancel' ? 'sends cancel' : 'skips'}`, async ({ page }) => {
      const dialog = await askDeleteFirst(page);

      await page.keyboard.press(key);

      await expect(dialog).toHaveCount(0);
      expect(await argsOf(page, 'answer_question')).toMatchObject([{ answer, forAll: false }]);
    });
  }
});

test.describe('positive cases', () => {
  test('two phones stand in the two panels', async ({ page }) => {
    const openZone = inSequence(
      answering(null, [shows('left', phoneRoot(MY_PHONE, ['DCIM', 'Music']))]),
      answering(null, [shows('right', phoneRoot(OTHER_PHONE, ['Movies']))]),
    );
    await openBrowse(page, { openZone }, { snapshot: twoPhones() });

    await openFromTheEnd(page, 'left', 1);
    await expect(rows(page, 'left').locator('.mk-entry-name')).toHaveText(['DCIM', 'Music']);
    await openFromTheEnd(page, 'right', 0);
    await expect(rows(page, 'right').locator('.mk-entry-name')).toHaveText(['Movies']);

    expect(await argsOf(page, 'open_zone')).toEqual([
      { panel: 'left', zone: MY_PHONE.id },
      { panel: 'right', zone: OTHER_PHONE.id },
    ]);
    await expect(tab(page, 'left', MY_PHONE.name)).toHaveAttribute('aria-selected', 'true');
    await expect(tab(page, 'right', OTHER_PHONE.name)).toHaveAttribute('aria-selected', 'true');
  });

  test('a phone that goes away leaves the tabs and its panel goes home', async ({ page }) => {
    const snapshot = twoPhones({ left: phoneRoot(MY_PHONE, ['DCIM']), right: phoneRoot(OTHER_PHONE, ['Movies']) });
    await openBrowse(page, {}, { snapshot });
    await expect(tab(page, 'left', MY_PHONE.name)).toHaveAttribute('aria-selected', 'true');

    await pushEvent(page, { type: 'zones-changed', zones: snapshot.zones.filter((zone) => zone.id !== MY_PHONE.id) });
    const home = panelView({ cursor: PHOTOS.id, entries: [PHOTOS], status: text('core.panel.zone-gone') });
    await pushEvent(page, shows('left', home));

    for (const panel of ['left', 'right'] as const) {
      await expect(region(page, panel).getByRole('tab')).toHaveCount(3);
      await expect(tab(page, panel, MY_PHONE.name)).toHaveCount(0);
    }
    await expect(tab(page, 'left', 'Macintosh HD')).toHaveAttribute('aria-selected', 'true');
    await expect(rows(page, 'left').locator('.mk-entry-name')).toHaveText(['..', 'Photos']);
    await expect(region(page, 'left').getByText(words['core.panel.zone-gone'] ?? '', { exact: true })).toBeVisible();
    await expect(tab(page, 'right', OTHER_PHONE.name)).toHaveAttribute('aria-selected', 'true');
    await expect(rows(page, 'right').locator('.mk-entry-name')).toHaveText(['Movies']);
  });
});
