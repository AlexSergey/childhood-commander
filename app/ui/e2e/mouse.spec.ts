import { expect, test } from '@playwright/test';

import { windowed } from './core-mock';
import { browseSnapshot, DOCUMENTS, documentsView, panelView, PARENT, PHOTOS } from './fixtures/browse';
import { HUGE } from './fixtures/huge-folder';
import { hugeFolder, hugeView } from './fixtures/screens';
import { argsOf, commandNames, openBrowse } from './open-browse';

const LEFT = { panel: 'left' };
const ROW_HEIGHT = 24;

test.describe('negative cases', () => {
  test('a click on a placeholder row sends nothing', async ({ page }) => {
    await openBrowse(page, { moveCursor: null, openEntry: null }, { snapshot: hugeFolder(50_000) });
    const list = page.getByRole('region', { name: 'Left panel' }).locator('.mk-list');
    await list.evaluate((element, top) => {
      element.scrollTop = top;
    }, 70_000 * ROW_HEIGHT);
    const placeholder = page.locator('[data-placeholder]').first();
    await expect(placeholder).toBeVisible();

    await placeholder.click();

    const names = await commandNames(page);
    expect(names).not.toContain('move_cursor');
    expect(names).not.toContain('open_entry');
    expect(names).not.toContain('toggle_select');
  });
});

test.describe('positive cases', () => {
  test('a click points the cursor', async ({ page }) => {
    await openBrowse(page, { moveCursor: null });

    await page
      .getByRole('option', { name: /Photos/u })
      .first()
      .click();

    expect(await argsOf(page, 'move_cursor')).toEqual([{ ...LEFT, to: { entry: PHOTOS.id, kind: 'to' } }]);
  });

  test('a double click on a folder opens it', async ({ page }) => {
    await openBrowse(page, { moveCursor: null, openEntry: null });

    await page
      .getByRole('option', { name: /Documents/u })
      .first()
      .dblclick();

    expect(await argsOf(page, 'open_entry')).toEqual([{ ...LEFT, entry: DOCUMENTS.id }]);
  });

  test("a double click on .. sends open_entry with the parent row's id", async ({ page }) => {
    await openBrowse(page, { moveCursor: null, openEntry: null });

    await page.getByRole('option', { name: /\.\./u }).first().dblclick();

    expect(await argsOf(page, 'open_entry')).toEqual([{ ...LEFT, entry: PARENT.id }]);
  });

  test('below home the path starts at the home folder, which sends open_ancestor with its depth', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: browseSnapshot({ left: documentsView() }) });
    const left = page.getByRole('region', { name: 'Left panel' });
    await expect(left.getByRole('button', { name: 'Macintosh HD' })).toHaveCount(0);
    await expect(left.getByRole('button', { name: 'Users' })).toHaveCount(0);

    await left.getByRole('button', { exact: true, name: 'me' }).click();

    expect(await argsOf(page, 'open_ancestor')).toEqual([{ ...LEFT, depth: 2 }]);
  });

  test("above home the path starts at the zone's name, which sends open_ancestor with depth 0", async ({ page }) => {
    const above = panelView({ cursor: null, entries: [DOCUMENTS], segments: ['Users'] });
    await openBrowse(page, {}, { snapshot: browseSnapshot({ left: above }) });

    await page.getByRole('region', { name: 'Left panel' }).getByRole('button', { name: 'Macintosh HD' }).click();

    expect(await argsOf(page, 'open_ancestor')).toEqual([{ ...LEFT, depth: 0 }]);
  });

  test('a zone tab sends open_zone', async ({ page }) => {
    await openBrowse(page, { openZone: null });

    await page.getByRole('region', { name: 'Left panel' }).getByRole('tab', { name: 'Backup' }).click();

    expect(await argsOf(page, 'open_zone')).toEqual([{ ...LEFT, zone: 2 }]);
  });

  test('scrolling the huge folder asks show_rows for the rows in view', async ({ page }) => {
    await openBrowse(page, { showRows: windowed(HUGE.panel, hugeView(0)) }, { snapshot: hugeFolder(0) });
    const list = page.getByRole('region', { name: 'Left panel' }).locator('.mk-list');
    await expect(page.getByText('file-000000', { exact: true })).toBeVisible();

    await list.evaluate((element, top) => {
      element.scrollTop = top;
    }, 20_000 * ROW_HEIGHT);

    await expect(page.getByText('file-020000', { exact: true })).toBeVisible();
    const asked = (await argsOf(page, 'show_rows')) as { count: number; first: number }[];
    expect(asked.length).toBeGreaterThan(0);
    expect(asked.every(({ count }) => count > 0 && count <= 256)).toBe(true);
    expect(asked.some(({ first }) => first > 19_000 && first < HUGE.total)).toBe(true);
  });
});
