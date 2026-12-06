import { expect, type Page, test } from '@playwright/test';

import { argsOf, commandNames, openBrowse } from './open-browse';

const ANSWERS = { activatePanel: null, moveCursor: null, updateSetting: null };

const openSheet = async (page: Page): Promise<void> => {
  await page.getByRole('button', { name: 'Settings' }).click();
  await expect(page.getByRole('dialog', { name: 'Settings' })).toBeVisible();
};

test.describe('negative cases', () => {
  test('keys typed while the sheet is open send nothing', async ({ page }) => {
    await openBrowse(page, ANSWERS);
    await openSheet(page);
    const before = await commandNames(page);

    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('Tab');
    await page.keyboard.press('PageDown');
    await page.keyboard.press('End');

    expect(await commandNames(page)).toEqual(before);
  });
});

test.describe('positive cases', () => {
  test('the button opens the sheet', async ({ page }) => {
    await openBrowse(page, ANSWERS);

    await openSheet(page);

    await expect(page.getByRole('dialog', { name: 'Settings' })).toContainText('Language');
  });

  test('⌘, opens it', async ({ page }) => {
    await openBrowse(page, ANSWERS);

    await page.keyboard.press('Meta+Comma');

    await expect(page.getByRole('dialog', { name: 'Settings' })).toBeVisible();
  });

  test('Escape closes it and the focus is back on the button', async ({ page }) => {
    await openBrowse(page, ANSWERS);
    // Opened from the keyboard.
    await page.getByRole('button', { name: 'Settings' }).focus();
    await page.keyboard.press('Enter');
    await expect(page.getByRole('dialog', { name: 'Settings' })).toBeVisible();

    await page.keyboard.press('Escape');

    await expect(page.getByRole('dialog')).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Settings' })).toBeFocused();
  });

  test('opened by a click, Escape gives the focus back to the button', async ({ page }) => {
    await openBrowse(page, ANSWERS);
    await openSheet(page);

    await page.keyboard.press('Escape');

    await expect(page.getByRole('dialog')).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Settings' })).toBeFocused();
  });

  test('choosing a language sends update_setting core.ui.locale', async ({ page }) => {
    await openBrowse(page, ANSWERS);
    await openSheet(page);

    await page.getByRole('radio', { name: 'English' }).click();

    expect(await argsOf(page, 'update_setting')).toEqual([{ update: { key: 'core.ui.locale', value: 'en' } }]);
  });

  test('the settings look the same', async ({ page }) => {
    await openBrowse(page, ANSWERS);
    await openSheet(page);
    await expect(page.getByRole('radio', { name: 'English' })).toBeVisible();

    await expect(page).toHaveScreenshot(['modern', 'settings.png']);
  });
});
