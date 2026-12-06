import { expect, test } from '@playwright/test';

import { answering } from './core-mock';
import {
  browseSnapshot,
  DOCUMENTS,
  documentsView,
  enteredDocuments,
  openFailed,
  panelView,
  PARENT,
  wentUpFromDocuments,
} from './fixtures/browse';
import { argsOf, commandNames, openBrowse } from './open-browse';

const LEFT = { panel: 'left' };

test.describe('negative cases', () => {
  test("an open that fails keeps the panel and shows the core's text", async ({ page }) => {
    await openBrowse(page, { moveCursor: null, openEntry: answering(null, [openFailed]) });
    const rows = page.getByRole('region', { name: 'Left panel' }).getByRole('option');
    await expect(rows).toHaveCount(5);

    await page.keyboard.press('Enter');

    await expect(page.getByRole('status')).toHaveText('You may not open that folder.');
    await expect(rows).toHaveText([/\.\./u, /Documents/u, /Photos/u, /notes/u, /README\.md/u]);

    await page.keyboard.press('ArrowDown');

    expect(await argsOf(page, 'move_cursor')).toEqual([{ ...LEFT, to: { kind: 'next' } }]);
  });

  test("Backspace at the zone's root changes nothing and shows no notice", async ({ page }) => {
    const root = panelView({ cursor: DOCUMENTS.id, entries: [DOCUMENTS], segments: [] });
    await openBrowse(page, {}, { snapshot: browseSnapshot({ left: root }) });
    const rows = page.getByRole('region', { name: 'Left panel' }).getByRole('option');
    await expect(rows).toHaveCount(1);

    await page.keyboard.press('Backspace');

    await expect.poll(() => commandNames(page)).toContain('open_parent');
    await expect(page.getByRole('status')).toHaveCount(0);
    await expect(rows).toHaveCount(1);
    await expect(rows.first()).toHaveAttribute('aria-selected', 'true');
  });
});

test.describe('positive cases', () => {
  test('ArrowUp, ArrowDown, PageUp, PageDown, Home and End send move_cursor with their move', async ({ page }) => {
    await openBrowse(page, { moveCursor: null });

    for (const key of ['ArrowUp', 'ArrowDown', 'PageUp', 'PageDown', 'Home', 'End']) {
      await page.keyboard.press(key);
    }

    await expect.poll(async () => (await argsOf(page, 'move_cursor')).length).toBe(6);
    expect(await argsOf(page, 'move_cursor')).toEqual(
      ['previous', 'next', 'page-up', 'page-down', 'first', 'last'].map((kind) => ({ ...LEFT, to: { kind } })),
    );
  });

  test('Enter on a folder sends open_entry', async ({ page }) => {
    await openBrowse(page, { openEntry: null });

    await page.keyboard.press('Enter');

    await expect.poll(() => argsOf(page, 'open_entry')).toEqual([{ ...LEFT, entry: DOCUMENTS.id }]);
  });

  test("Enter on .. sends open_entry with the parent row's id and goes up with the cursor on the folder left", async ({
    page,
  }) => {
    await openBrowse(
      page,
      { openEntry: answering(null, [wentUpFromDocuments]) },
      { snapshot: browseSnapshot({ left: documentsView() }) },
    );
    const left = page.getByRole('region', { name: 'Left panel' });
    await expect(left.getByRole('option', { name: /report/u })).toBeVisible();

    await page.keyboard.press('Enter');

    await expect.poll(() => argsOf(page, 'open_entry')).toEqual([{ ...LEFT, entry: PARENT.id }]);
    await expect(left.getByRole('option', { name: /Documents/u })).toHaveAttribute('aria-selected', 'true');
    await expect(left.getByRole('option', { name: /report/u })).toHaveCount(0);
  });

  test('Enter on a folder shows what the core opened', async ({ page }) => {
    await openBrowse(page, { openEntry: answering(null, [enteredDocuments]) });

    await page.keyboard.press('Enter');

    await expect(
      page.getByRole('region', { name: 'Left panel' }).getByRole('option', { name: /report/u }),
    ).toBeVisible();
  });

  test('Backspace and ⌘↑ send open_parent', async ({ page }) => {
    await openBrowse(page);

    await page.keyboard.press('Backspace');
    await page.keyboard.press('Meta+ArrowUp');

    await expect.poll(() => argsOf(page, 'open_parent')).toEqual([LEFT, LEFT]);
  });

  test('Tab makes the other panel active', async ({ page }) => {
    await openBrowse(page, {
      activatePanel: answering(null, [{ panel: 'right', type: 'active-panel-changed' }]),
    });
    const right = page.getByRole('region', { name: 'Right panel' });
    await expect(right).not.toHaveAttribute('data-active', '');

    await page.keyboard.press('Tab');

    await expect(right).toHaveAttribute('data-active', '');
    expect(await argsOf(page, 'activate_panel')).toEqual([{ panel: 'right' }]);
  });
});
