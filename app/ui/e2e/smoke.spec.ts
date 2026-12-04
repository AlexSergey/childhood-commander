import { expect, test } from '@playwright/test';

import { mockCore } from './core-mock';

const INFO = { name: 'Childhood Commander', version: '0.0.1' };

test.describe('negative cases', () => {
  test('waits for the core when it does not answer', async ({ page }) => {
    await mockCore(page, {});
    await page.goto('/');

    await expect(page.getByText('Connecting to the core…')).toBeVisible();
  });
});

test.describe('positive cases', () => {
  test('shows the name and the version from the core', async ({ page }) => {
    await mockCore(page, { appInfo: INFO });
    await page.goto('/');

    await expect(page.getByRole('heading', { name: 'Childhood Commander' })).toBeVisible();
    await expect(page.getByText('Version 0.0.1')).toBeVisible();
  });

  test('the start screen looks the same', async ({ page }) => {
    await mockCore(page, { appInfo: INFO });
    await page.goto('/');
    await expect(page.getByText('Version 0.0.1')).toBeVisible();

    await expect(page).toHaveScreenshot('start-screen.png');
  });
});
