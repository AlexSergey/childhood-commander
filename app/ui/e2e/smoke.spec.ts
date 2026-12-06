import { expect, test } from '@playwright/test';

import { appInfo, demoDictionary, dictionary, events, settingsView, snapshot } from '../src/test/fixtures';
import { mockCore, pushEvent } from './core-mock';

const ANSWERS = {
  appInfo,
  getDictionary: { ...dictionary, ...demoDictionary },
  getSettings: settingsView,
  hello: { ...snapshot, theme: 'modern' },
};

test.describe('negative cases', () => {
  test('shows why the start failed when the core refuses it', async ({ page }) => {
    await mockCore(page, {});
    await page.goto('/');

    await expect(page.getByRole('alert')).toContainText('The app could not start.');
    await expect(page.getByText('Connecting to the core…')).toBeHidden();
  });
});

test.describe('positive cases', () => {
  test('shows the name and the version from the core', async ({ page }) => {
    await mockCore(page, ANSWERS);
    await page.goto('/');

    await expect(page.getByRole('heading', { name: 'Childhood Commander · Version 1.0.0' })).toBeVisible();
    await expect(page.getByText('notes.txt')).toBeVisible();
  });

  test('shows a module view the core opens in a dialog', async ({ page }) => {
    await mockCore(page, ANSWERS);
    await page.goto('/');
    await expect(page.getByText('notes.txt')).toBeVisible();

    await pushEvent(page, events.moduleShows);

    await expect(page.getByRole('dialog', { name: 'Demo' })).toContainText('Hello from the demo');
  });

  test('the screen looks the same', async ({ page }) => {
    await mockCore(page, ANSWERS);
    await page.goto('/');
    await expect(page.getByText('notes.txt')).toBeVisible();

    await expect(page).toHaveScreenshot('screen.png');
  });
});
