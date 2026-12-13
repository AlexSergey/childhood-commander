import { expect, test } from '@playwright/test';

import { answering, inSequence, pushEvent, windowed } from './core-mock';
import { browseSnapshot, DOCUMENTS, documentsView, panelView, PARENT, PHOTOS } from './fixtures/browse';
import { HUGE } from './fixtures/huge-folder';
import { hugeFolder, hugeView, phoneNotReady, phoneRefused } from './fixtures/screens';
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
    expect(names).not.toContain('select');
  });

  test('a phone that is not ready: its tab sends open_zone and the panel keeps its folder', async ({ page }) => {
    await openBrowse(page, { openZone: answering(null, [phoneRefused]) }, { snapshot: phoneNotReady() });
    const panel = page.getByRole('region', { name: 'Left panel' });
    const before = await panel.getByRole('option').allTextContents();

    await panel.getByRole('tab', { name: 'My phone' }).click();

    await expect(page.locator('.mk-frame-notice')).toContainText('Unlock the phone and allow access to its files');
    expect(await argsOf(page, 'open_zone')).toEqual([{ ...LEFT, zone: 3 }]);
    await expect(panel.getByRole('option')).toHaveText(before);
    await expect(panel.getByRole('tab', { name: 'Macintosh HD' })).toHaveAttribute('aria-selected', 'true');

    // The press left the focus on the tab: the message goes with the pointer all the same.
    await expect(panel.getByRole('tooltip')).toBeVisible();
    await panel.getByRole('option').first().hover();
    await expect(panel.getByRole('tooltip')).toHaveCount(0);
  });

  test('a tab that comes or goes after the others moves none of them', async ({ page }) => {
    await openBrowse(page, {}, {});
    const tabs = page.getByRole('region', { name: 'Left panel' }).getByRole('tab');
    const boxes = async (): Promise<readonly unknown[]> => [
      await tabs.nth(0).boundingBox(),
      await tabs.nth(1).boundingBox(),
    ];
    const before = await boxes();

    const { zones } = phoneNotReady();
    await pushEvent(page, { type: 'zones-changed', zones });
    await expect(tabs).toHaveCount(3);
    expect(await boxes()).toEqual(before);

    await pushEvent(page, { type: 'zones-changed', zones: zones.slice(0, 2) });
    await expect(tabs).toHaveCount(2);
    expect(await boxes()).toEqual(before);
  });

  test('a double click whose rows moved between its clicks opens nothing', async ({ page }) => {
    const moved = panelView({ cursor: DOCUMENTS.id, entries: [PHOTOS, DOCUMENTS] });
    await openBrowse(page, {
      activatePanel: null,
      moveCursor: inSequence(
        answering(null, [{ panel: 'left', type: 'panel-changed', view: moved }]),
        answering(null, []),
      ),
      openEntry: null,
    });
    const rows = page.getByRole('region', { name: 'Left panel' }).getByRole('option');
    await rows.filter({ hasText: 'Documents' }).hover();

    await page.mouse.down({ clickCount: 1 });
    await page.mouse.up({ clickCount: 1 });
    await expect(rows).toHaveText([/\.\./u, /Photos/u, /Documents/u]);
    await page.mouse.down({ clickCount: 2 });
    await page.mouse.up({ clickCount: 2 });

    // A whole double click on the same row is the only one that opens.
    await rows.filter({ hasText: 'Photos' }).dblclick();
    await expect.poll(() => argsOf(page, 'open_entry')).toEqual([{ ...LEFT, entry: PHOTOS.id }]);
    expect(await argsOf(page, 'move_cursor')).toEqual(
      [DOCUMENTS, PHOTOS, PHOTOS, PHOTOS].map(({ id }) => ({ ...LEFT, to: { entry: id, kind: 'to' } })),
    );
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
