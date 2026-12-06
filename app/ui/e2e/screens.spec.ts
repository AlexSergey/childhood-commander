import { expect, type Locator, type Page, test } from '@playwright/test';

import { windowed } from './core-mock';
import { HUGE } from './fixtures/huge-folder';
import {
  DEEP_SEGMENTS,
  emptyFolder,
  failedFolder,
  hugeFolder,
  hugeView,
  loadingFolder,
  LONG_NAMES,
  longNames,
} from './fixtures/screens';
import { openBrowse } from './open-browse';

const left = (page: Page): Locator => page.getByRole('region', { name: 'Left panel' });
const right = (page: Page): Locator => page.getByRole('region', { name: 'Right panel' });

// The header cells drawn (a column that gave way is `display: none`) and their boxes.
const headerBoxes = async (panel: Locator): Promise<readonly { name: string; width: number; x: number }[]> => {
  const cells = await panel.locator('.mk-columns > span').filter({ visible: true }).all();

  return Promise.all(
    cells.map(async (cell) => {
      const box = await cell.boundingBox();

      return { name: (await cell.textContent()) ?? '', width: box?.width ?? 0, x: box?.x ?? 0 };
    }),
  );
};

const expectDisjoint = async (panel: Locator): Promise<readonly string[]> => {
  const boxes = await headerBoxes(panel);

  boxes.forEach((box, index) => {
    expect(box.width).toBeGreaterThan(0);
    const next = boxes[index + 1];
    if (next !== undefined) {
      expect(box.x + box.width).toBeLessThanOrEqual(next.x + 0.5);
    }
  });

  return boxes.map((box) => box.name);
};

test.describe('positive cases', () => {
  test('the main window looks the same', async ({ page }) => {
    await openBrowse(page);
    await expect(left(page).getByRole('option', { name: /notes/u })).toBeVisible();

    await expect(page).toHaveScreenshot(['modern', 'main-window.png']);
  });

  test('the empty folder looks the same', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: emptyFolder() });
    await expect(left(page).getByText('This folder is empty')).toBeVisible();

    await expect(page).toHaveScreenshot(['modern', 'empty-folder.png']);
  });

  test('the failed folder looks the same', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: failedFolder() });
    await expect(left(page).locator('.mk-list-message')).toHaveText('You may not open that folder.');
    await expect(left(page).getByRole('option')).toHaveCount(0);

    await expect(page).toHaveScreenshot(['modern', 'failed-folder.png']);
  });

  test('the loading folder looks the same', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: loadingFolder() });
    await expect(left(page)).toHaveAttribute('aria-busy', 'true');
    await expect(left(page).locator('.mk-status')).toHaveText('Loading...');
    await expect(left(page).getByRole('option')).toHaveCount(0);

    await expect(page).toHaveScreenshot(['modern', 'loading.png']);
  });

  test('the huge folder scrolled to row 50 000 looks the same', async ({ page }) => {
    await openBrowse(page, { showRows: windowed(HUGE.panel, hugeView(50_000)) }, { snapshot: hugeFolder(50_000) });
    const cursor = left(page).getByRole('option', { selected: true });
    await expect(cursor).toContainText('file-050000');
    await expect(cursor).toHaveAttribute('aria-posinset', '50001');
    await expect(left(page).locator('.mk-status')).toHaveText('100,000 items, 0 selected');
    await expect(page.locator('[data-placeholder]')).toHaveCount(0);

    await expect(page).toHaveScreenshot(['modern', 'huge-folder-middle.png']);
  });

  test('names that do not fit keep their extension and the long path collapses in the middle', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: longNames() });
    const rows = left(page).getByRole('option');
    await expect(rows).toHaveCount(LONG_NAMES.length + 1);

    for (const row of await rows.filter({ has: page.locator('.mk-entry-tail') }).all()) {
      const name = await row.locator('.mk-entry-name').boundingBox();
      const tail = await row.locator('.mk-entry-tail').boundingBox();
      const cell = await row.locator('.mk-cell-name').boundingBox();
      const stem = row.locator('.mk-entry-stem');

      expect(await stem.evaluate((element) => element.scrollWidth > element.clientWidth)).toBe(true);
      expect(tail).not.toBeNull();
      expect((tail?.x ?? 0) + (tail?.width ?? 0)).toBeLessThanOrEqual((cell?.x ?? 0) + (cell?.width ?? 0) + 0.5);
      expect(name?.width ?? 0).toBeLessThanOrEqual(cell?.width ?? 0);
      await expect(row.locator('.mk-entry-tail')).toBeVisible();
    }

    // The row drawn, not the hidden copy the bar measures.
    const path = left(page).getByRole('navigation', { name: 'Path' }).locator('.mk-path:not(.mk-path-copy)');
    await expect(path.getByText('…', { exact: true })).toBeVisible();
    await expect(path.getByRole('button', { name: 'Macintosh HD' })).toBeVisible();
    await expect(path.locator('.mk-path-current')).toHaveText(DEEP_SEGMENTS.at(-1) ?? '');
    expect(await path.locator('li').count()).toBeLessThan(DEEP_SEGMENTS.length);
    expect(await path.evaluate((list) => list.scrollWidth <= list.clientWidth)).toBe(true);

    await expect(page).toHaveScreenshot(['modern', 'long-names.png']);
  });
});

test.describe('the narrowest window', () => {
  test.use({ viewport: { height: 600, width: 900 } });

  test('no column overlaps and Extension hides first; the window looks the same', async ({ page }) => {
    await openBrowse(page);
    await expect(left(page).getByRole('option', { name: /notes/u })).toBeVisible();

    const names = await expectDisjoint(left(page));

    expect(names).toEqual(['Name', 'Size', 'Modified']);
    expect(await expectDisjoint(right(page))).toEqual(['Name', 'Size', 'Modified']);
    await expect(left(page).locator('.mk-columns > .mk-cell-ext')).toBeHidden();

    await expect(page).toHaveScreenshot(['modern', 'narrow-window.png']);
  });

  test('with the divider at 20 % no column overlaps', async ({ page }) => {
    await openBrowse(page, {}, { divider: 200 });
    await expect(left(page).getByRole('option', { name: /Documents/u })).toBeVisible();

    expect(await expectDisjoint(left(page))).toEqual(['Name']);
    expect(await expectDisjoint(right(page))).toEqual(['Name', 'Ext', 'Size', 'Modified']);
  });

  test('with the divider at 80 % no column overlaps', async ({ page }) => {
    await openBrowse(page, {}, { divider: 800 });
    await expect(left(page).getByRole('option', { name: /Documents/u })).toBeVisible();

    expect(await expectDisjoint(left(page))).toEqual(['Name', 'Ext', 'Size', 'Modified']);
    expect(await expectDisjoint(right(page))).toEqual(['Name']);
  });
});
