import { expect, type Page, test } from '@playwright/test';

import { answering, coreCalls, mockCore, refusing } from './core-mock';
import {
  appInfo,
  demoDictionary,
  demoSnapshot,
  notAFolderView,
  notApplicable,
  NOTES,
  photosView,
  settingsView,
  viewClosed,
} from './fixtures/demo';

// The demo flow: F2 → `run_action` → the core's `module-shows` → a dialog drawn by the modern kit → Escape →
// `close_view` → `view-closed`. The page is used only once the connected screen (the full title) is up.
const TITLE = 'Childhood Commander · Version 0.1.0';

const open = async (page: Page, answers: Parameters<typeof mockCore>[1], cursor?: number): Promise<void> => {
  await mockCore(page, {
    appInfo,
    getDictionary: demoDictionary(),
    getSettings: settingsView,
    hello: demoSnapshot(cursor),
    ...answers,
  });
  await page.goto('/');
  await expect(page.getByRole('heading', { name: TITLE })).toBeVisible();
};

const commands = async (page: Page): Promise<readonly string[]> => (await coreCalls(page)).map((call) => call.command);

test.describe('negative cases', () => {
  test("F2 on a file shows the module's text, not a list", async ({ page }) => {
    await open(page, { runAction: answering(null, [notAFolderView]) }, NOTES.id);

    await page.keyboard.press('F2');

    const dialog = page.getByRole('dialog', { name: 'Inside notes.txt' });

    await expect(dialog).toContainText('Nothing to peek into: that is not a folder.');
    await expect(dialog.getByRole('listitem')).toHaveCount(0);
  });

  test("a refused run_action shows the core's refusal text", async ({ page }) => {
    await open(page, { runAction: refusing(notApplicable) });

    await page.keyboard.press('F2');

    await expect(page.getByRole('status')).toHaveText('The action demo.peek does not apply here.');
    await expect(page.getByRole('dialog')).toHaveCount(0);
  });

  test('keys typed while a view is open do not move the cursor', async ({ page }) => {
    await open(page, { activatePanel: null, moveCursor: null, runAction: answering(null, [photosView]) });
    await page.keyboard.press('F2');
    await expect(page.getByRole('dialog', { name: 'Inside photos' })).toBeVisible();

    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('Tab');

    expect(await commands(page)).not.toContain('move_cursor');
    expect(await commands(page)).not.toContain('activate_panel');
  });
});

test.describe('positive cases', () => {
  test("F2 shows the folder's entries in a dialog", async ({ page }) => {
    await open(page, { runAction: answering(null, [photosView]) });

    await page.keyboard.press('F2');

    const dialog = page.getByRole('dialog', { name: 'Inside photos' });

    await expect(dialog.getByRole('listitem')).toHaveText(['summer', 'cover.png (2.05 kB)']);
    expect((await coreCalls(page)).find((call) => call.command === 'run_action')?.args).toEqual({
      action: 'demo.peek',
      panel: 'left',
    });
  });

  test('Escape closes the view through the core', async ({ page }) => {
    await open(page, { closeView: answering(null, [viewClosed]), runAction: answering(null, [photosView]) });
    await page.keyboard.press('F2');
    await expect(page.getByRole('dialog', { name: 'Inside photos' })).toBeVisible();

    await page.keyboard.press('Escape');

    await expect(page.getByRole('dialog')).toHaveCount(0);
    expect((await coreCalls(page)).find((call) => call.command === 'close_view')?.args).toEqual({ view: 7 });
  });

  test('ArrowDown and Tab send move_cursor and activate_panel', async ({ page }) => {
    await open(page, { activatePanel: null, moveCursor: null });

    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('Tab');

    const calls = await coreCalls(page);

    expect(calls.find((call) => call.command === 'move_cursor')?.args).toEqual({
      panel: 'left',
      to: { kind: 'next' },
    });
    expect(calls.find((call) => call.command === 'activate_panel')?.args).toEqual({ panel: 'right' });
  });

  test('the panels look the same', async ({ page }) => {
    await open(page, {});

    await expect(page).toHaveScreenshot(['modern', 'panels.png']);
  });

  test('the demo view looks the same', async ({ page }) => {
    await open(page, { runAction: answering(null, [photosView]) });
    await page.keyboard.press('F2');
    await expect(page.getByRole('dialog', { name: 'Inside photos' })).toBeVisible();

    await expect(page).toHaveScreenshot(['modern', 'demo-view.png']);
  });
});
