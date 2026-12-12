import { expect, type Locator, type Page, test } from '@playwright/test';

import type { Event, PanelView } from '../src/ipc/bindings.generated';

import { trashQuestion } from '../src/test/questions';
import { answering, inSequence, pushEvent, refusing } from './core-mock';
import { browseSnapshot, DOCUMENTS, entry, panelView, sortedBySize, text } from './fixtures/browse';
import { asked, closed } from './fixtures/questions';
import { argsOf, commandNames, openBrowse } from './open-browse';

const left = (page: Page): Locator => page.getByRole('region', { name: 'Left panel' });
const right = (page: Page): Locator => page.getByRole('region', { name: 'Right panel' });
const header = (panel: Locator, name: string): Locator => panel.getByRole('columnheader', { name });
const tab = (panel: Locator, name: string): Locator => panel.getByRole('button', { exact: true, name });

/** Moves the focus onto the left panel's Size header with the keyboard, from the header after it. */
const reachSize = async (page: Page): Promise<void> => {
  await tab(left(page), 'Modified').focus();
  await page.keyboard.press('Shift+Tab');
  await expect(tab(left(page), 'Size')).toBeFocused();
};

const changed = (view: PanelView): Event => ({ panel: 'left', type: 'panel-changed', view });

test.describe('negative cases', () => {
  test('a refused sort says so and leaves the header', async ({ page }) => {
    await openBrowse(page, {
      activatePanel: null,
      sortBy: refusing({ code: 'internal', fields: [], text: text('core.error.internal') }),
    });

    await tab(left(page), 'Size').click();

    await expect(page.getByRole('status')).toHaveText('Something went wrong inside the app.');
    await expect(header(left(page), 'Name')).toHaveAttribute('aria-sort', 'ascending');
    await expect(header(left(page), 'Size')).not.toHaveAttribute('aria-sort');
  });

  test('while a question is shown ⌃⌥⌘6 sends nothing', async ({ page }) => {
    const question = trashQuestion(['Photos']);
    await openBrowse(page, { sortBy: null });
    await pushEvent(page, asked(question));
    await expect(page.getByRole('dialog')).toBeVisible();

    await page.keyboard.press('Control+Alt+Meta+Digit6');

    // The same key once the question is closed is the only one sent.
    await pushEvent(page, closed(question.id));
    await expect(page.getByRole('dialog')).toHaveCount(0);
    expect(await argsOf(page, 'sort_by')).toEqual([]);
    await page.keyboard.press('Control+Alt+Meta+Digit6');
    await expect.poll(() => argsOf(page, 'sort_by')).toEqual([{ key: 'size', panel: 'left' }]);
  });

  test('Enter held on a header reached by the keyboard sorts once', async ({ page }) => {
    await openBrowse(page, { sortBy: null });
    await reachSize(page);

    await page.keyboard.down('Enter');
    await page.keyboard.down('Enter');
    await page.keyboard.down('Enter');
    await page.keyboard.up('Enter');

    // Pressed again it sorts again: the repeats would have been sent before it.
    await page.keyboard.press('Enter');
    await expect
      .poll(() => argsOf(page, 'sort_by'))
      .toEqual([
        { key: 'size', panel: 'left' },
        { key: 'size', panel: 'left' },
      ]);
  });
});

test.describe('positive cases', () => {
  for (const key of ['Enter', 'Space']) {
    test(`${key} on a header reached by the keyboard sorts by it`, async ({ page }) => {
      await openBrowse(page, { sortBy: answering(null, [changed(sortedBySize('descending'))]) });
      await reachSize(page);

      await page.keyboard.press(key);

      await expect(header(left(page), 'Size')).toHaveAttribute('aria-sort', 'descending');
      await expect(tab(left(page), 'Size')).toBeFocused();
      expect(await argsOf(page, 'sort_by')).toEqual([{ key: 'size', panel: 'left' }]);
      // Neither key is the list's while a header has the focus.
      expect(await commandNames(page)).not.toContain('open_entry');
      expect(await commandNames(page)).not.toContain('select');
    });
  }

  test('a click on Size sorts the panel, the largest first', async ({ page }) => {
    await openBrowse(page, {
      activatePanel: null,
      sortBy: answering(null, [changed(sortedBySize('descending'))]),
    });

    await tab(left(page), 'Size').click();

    await expect(header(left(page), 'Size')).toHaveAttribute('aria-sort', 'descending');
    await expect(header(left(page), 'Name')).not.toHaveAttribute('aria-sort');
    await expect(left(page).getByRole('option')).toHaveText([/\.\./u, /Documents/u, /Photos/u, /README/u, /notes/u]);
    await expect(header(right(page), 'Name')).toHaveAttribute('aria-sort', 'ascending');
    expect(await argsOf(page, 'sort_by')).toEqual([{ key: 'size', panel: 'left' }]);
  });

  test('a second click turns it round', async ({ page }) => {
    await openBrowse(page, {
      activatePanel: null,
      sortBy: inSequence(
        answering(null, [changed(sortedBySize('descending'))]),
        answering(null, [changed(sortedBySize('ascending'))]),
      ),
    });

    await tab(left(page), 'Size').click();
    await expect(header(left(page), 'Size')).toHaveAttribute('aria-sort', 'descending');
    await tab(left(page), 'Size').click();

    await expect(header(left(page), 'Size')).toHaveAttribute('aria-sort', 'ascending');
    await expect(left(page).getByRole('option')).toHaveText([/\.\./u, /Documents/u, /Photos/u, /notes/u, /README/u]);
    // The UI sends the same key twice: the direction is the core's.
    expect(await argsOf(page, 'sort_by')).toEqual([
      { key: 'size', panel: 'left' },
      { key: 'size', panel: 'left' },
    ]);
  });

  test("Enter after a click on a header opens the cursor's entry", async ({ page }) => {
    await openBrowse(page, { activatePanel: null, openEntry: null, sortBy: null });

    await tab(left(page), 'Size').click();
    await expect(tab(left(page), 'Size')).not.toBeFocused();
    await page.keyboard.press('Enter');

    await expect.poll(() => argsOf(page, 'open_entry')).toEqual([{ entry: DOCUMENTS.id, panel: 'left' }]);
    expect(await argsOf(page, 'sort_by')).toHaveLength(1);
  });

  test('a header of the other panel makes it active', async ({ page }) => {
    await openBrowse(page, {
      activatePanel: answering(null, [{ panel: 'right', type: 'active-panel-changed' }]),
      sortBy: null,
    });

    await tab(right(page), 'Modified').click();

    await expect(right(page)).toHaveAttribute('data-active');
    await expect(left(page)).not.toHaveAttribute('data-active');
    expect(await argsOf(page, 'sort_by')).toEqual([{ key: 'modified', panel: 'right' }]);
    expect(await argsOf(page, 'activate_panel')).toEqual([{ panel: 'right' }]);
  });

  test('⌃⌥⌘5 sorts by date', async ({ page }) => {
    await openBrowse(page, { sortBy: null });

    await page.keyboard.press('Control+Alt+Meta+Digit5');

    await expect.poll(() => argsOf(page, 'sort_by')).toEqual([{ key: 'modified', panel: 'left' }]);
    expect(await commandNames(page)).not.toContain('activate_panel');
  });

  test("the cursor's row stays in view after a sort", async ({ page }) => {
    const entries = Array.from({ length: 100 }, (_, index) => entry(1000 + index, 'file', `item-${index}`));
    const cursor = 1002;
    const [pointed] = entries.splice(2, 1);
    const at = (index: number): PanelView =>
      panelView({
        cursor,
        entries: pointed === undefined ? [] : entries.toSpliced(index, 0, pointed),
        segments: [],
      });
    const sorted: PanelView = { ...at(90), sort: { direction: 'descending', key: 'size' } };
    await openBrowse(
      page,
      { activatePanel: null, sortBy: answering(null, [changed(sorted)]) },
      { snapshot: browseSnapshot({ left: at(2) }) },
    );
    const row = left(page).getByRole('option', { selected: true });
    await expect(row).toHaveAttribute('aria-posinset', '3');

    await tab(left(page), 'Size').click();

    await expect(row).toHaveAttribute('aria-posinset', '91');
    await expect(row).toContainText('item-2');
    await expect(row).toBeInViewport({ ratio: 1 });
  });
});
