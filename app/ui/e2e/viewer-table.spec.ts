import { expect, type Locator, type Page, test } from '@playwright/test';

import type { ViewerRequest } from '../src/ipc/bindings.generated';

import { tabling, viewing } from './core-mock';
import { browseSnapshot, NOTES } from './fixtures/browse';
import { noTable, PRICES, pricesTable } from './fixtures/tables';
import { argsOf, openBrowse, pressTab, settled } from './open-browse';

const viewer = (page: Page): Locator => page.getByRole('region', { name: 'Viewer' });
const grid = (page: Page): Locator => viewer(page).getByRole('grid', { name: 'Table of prices.csv' });
const cell = (page: Page, name: string): Locator => grid(page).getByRole('gridcell', { exact: true, name });
const header = (page: Page, name: string): Locator => grid(page).getByRole('columnheader', { exact: true, name });
const chosen = (page: Page): Locator => grid(page).locator('[data-chosen]');

const requests = async (page: Page): Promise<readonly ViewerRequest[]> =>
  (await argsOf(page, 'viewer')).map((args) => (args as { readonly request: ViewerRequest }).request);
const ofKind = async (page: Page, kind: ViewerRequest['kind']): Promise<readonly ViewerRequest[]> =>
  (await requests(page)).filter((request) => request.kind === kind);

const open = async (page: Page, answer: unknown = tabling(pricesTable, PRICES)): Promise<void> => {
  await openBrowse(
    page,
    { answerQuestion: null, moveCursor: null, updateSetting: null, viewer: answer },
    { snapshot: browseSnapshot({}, NOTES.id) },
  );
  await expect(page.getByRole('region', { name: 'Left panel' }).getByRole('option', { selected: true })).toBeVisible();
  await page.keyboard.press('F3');
  await expect(viewer(page)).toBeVisible();
  await viewer(page).evaluate((element) => Promise.all(element.getAnimations().map((each) => each.finished)));
};

/** The numbers of the rows that are drawn whole below the names. */
const seen = (page: Page): Promise<readonly number[]> =>
  grid(page).evaluate((element) => {
    const { bottom, top } = element.getBoundingClientRect();

    return [...element.querySelectorAll('[role="rowheader"]')]
      .filter((each) => {
        const box = each.getBoundingClientRect();

        return box.top >= top + 23 && box.bottom <= bottom + 1;
      })
      .map((each) => Number(each.textContent));
  });

test.describe('negative cases', () => {
  test('a file that is no table is shown as text and says so', async ({ page }) => {
    await open(page, viewing(noTable));

    await expect(viewer(page).getByText('Not a table: shown as text.')).toBeVisible();
    await expect(viewer(page).getByRole('document', { name: 'prices.csv' })).toBeFocused();
    await expect(viewer(page).getByRole('tab', { name: 'Table' })).toHaveCount(0);
  });

  test('markup and a line end in a cell are drawn as text, on one line', async ({ page }) => {
    await open(page);

    await expect(cell(page, '<b onclick="alert(1)">bold</b>')).toBeVisible();
    await expect(grid(page).locator('b')).toHaveCount(0);
    await expect(cell(page, 'two␊lines')).toBeVisible();
  });

  test('only what is in view is in the document', async ({ page }) => {
    await open(page);

    await expect(header(page, 'Name')).toBeVisible();
    await expect(header(page, 'Column 20')).toHaveCount(0);
    expect(await grid(page).getByRole('row').count()).toBeLessThan(60);
    await expect(grid(page)).toHaveAttribute('aria-rowcount', '3001');
  });

  test('its keys reach no panel, and ⌘L has nothing to go to', async ({ page }) => {
    await open(page);

    for (const key of ['ArrowDown', 'PageDown', 'End', 'Home', 'ArrowLeft', 'Meta+l']) {
      await page.keyboard.press(key);
    }
    await settled(page);

    expect(await argsOf(page, 'move_cursor')).toEqual([]);
    await expect(viewer(page).getByRole('search')).toHaveCount(0);
    await expect(grid(page)).toBeFocused();
  });
});

test.describe('positive cases', () => {
  for (const scheme of ['light', 'dark'] as const) {
    test(`a table, its cursor and what was found, in the ${scheme} system`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: scheme });
      await open(page);
      await header(page, 'Price').getByRole('button').click();
      await expect(header(page, 'Price')).toHaveAttribute('aria-sort', 'ascending');
      await page.keyboard.press('Meta+f');
      await viewer(page).getByRole('searchbox', { name: 'Find' }).fill('Lamp');
      await page.keyboard.press('Enter');
      await expect(grid(page).locator('[data-marked]').first()).toBeVisible();
      await cell(page, '0.19').click();
      await expect(grid(page)).toBeFocused();
      await settled(page);

      await expect(page).toHaveScreenshot(['modern', `viewer-table-${scheme}.png`]);
    });
  }

  test('a click on a name sorts, and the focus stays in the table', async ({ page }) => {
    await open(page);
    await page.keyboard.press('PageDown');
    await page.keyboard.press('PageDown');

    await header(page, 'Price').getByRole('button').click();

    await expect(header(page, 'Price')).toHaveAttribute('aria-sort', 'ascending');
    expect(await ofKind(page, 'sort-table')).toMatchObject([{ column: 1, kind: 'sort-table', viewer: 1 }]);
    await expect(grid(page)).toBeFocused();
    // The one without a price, which the mock puts first.
    await expect.poll(async () => (await seen(page))[0]).toBe(1);
    await expect.poll(() => grid(page).evaluate((element) => element.scrollTop)).toBe(0);
    await header(page, 'Price').getByRole('button').click();
    await expect(header(page, 'Price')).toHaveAttribute('aria-sort', 'descending');
    await header(page, 'Price').getByRole('button').click();
    await expect(header(page, 'Price')).not.toHaveAttribute('aria-sort');
  });

  test('a name is reached by Tab and sorts by Enter', async ({ page }) => {
    await open(page);

    await pressTab(page);
    await page.keyboard.press('Enter');

    await expect(header(page, 'Name')).toHaveAttribute('aria-sort', 'ascending');
  });

  test('a scroll asks for the rows that come into view, and leaves no hole', async ({ page }) => {
    await open(page);
    await grid(page).hover();

    for (let turns = 0; turns < 14; turns += 1) {
      await page.mouse.wheel(0, 900);
      await settled(page);
    }

    await expect.poll(async () => (await seen(page))[0]).toBeGreaterThan(300);
    const rows = await seen(page);
    expect(rows).toEqual(rows.map((_, index) => (rows[0] ?? 0) + index));
    expect((await ofKind(page, 'show')).at(-1)).toMatchObject({ at: { kind: 'row' }, fills: false });
  });

  test('End, the arrows and a page go to a cell, which is in sight each time', async ({ page }) => {
    await open(page);

    await page.keyboard.press('End');
    await expect(chosen(page)).toHaveText('Glass vase 3000');
    await expect(chosen(page)).toBeInViewport({ ratio: 1 });
    for (let steps = 0; steps < 12; steps += 1) {
      await page.keyboard.press('ArrowRight');
    }
    await expect(chosen(page)).toHaveText('r2999 c8');
    await expect(chosen(page)).toBeInViewport({ ratio: 1 });
    await page.keyboard.press('PageUp');
    await expect(chosen(page)).toBeInViewport({ ratio: 1 });
    await page.keyboard.press('Home');

    await expect(chosen(page)).toHaveText('r0 c8');
    await expect(chosen(page)).toBeInViewport({ ratio: 1 });
  });

  test('a cell, a row and all of it are copied', async ({ page }) => {
    await open(page);
    const copies = async (): Promise<readonly unknown[]> =>
      (await ofKind(page, 'copy')).flatMap((request) => (request.kind === 'copy' ? [request.what] : []));

    await cell(page, 'Pine table 2').click();
    await page.keyboard.press('Meta+c');
    await expect(viewer(page).getByText('Copied')).toBeVisible();
    await grid(page).getByRole('rowheader', { exact: true, name: '3' }).click();
    await page.keyboard.press('Meta+c');
    await page.keyboard.press('Meta+a');
    await page.keyboard.press('Meta+c');

    await expect.poll(copies).toEqual([{ column: 0, kind: 'cell', row: 1 }, { kind: 'row', row: 2 }, { kind: 'all' }]);
  });

  test('a row far below is found, marked and in sight', async ({ page }) => {
    await open(page);
    await page.keyboard.press('Meta+f');
    await viewer(page).getByRole('searchbox', { name: 'Find' }).fill('Needle');

    await page.keyboard.press('Enter');

    await expect(grid(page).getByRole('rowheader', { exact: true, name: '2501' })).toBeInViewport();
    await expect(grid(page).locator('[data-marked]')).toHaveCount(1);
  });

  test('the place and the cursor are there again after another mode', async ({ page }) => {
    await open(page);
    for (let pages = 0; pages < 4; pages += 1) {
      await page.keyboard.press('PageDown');
    }
    await expect(chosen(page)).toBeInViewport();
    const [rows, name] = [await seen(page), await chosen(page).textContent()];

    await viewer(page).getByRole('tab', { name: 'Info' }).click();
    await expect(grid(page)).toHaveCount(0);
    await viewer(page).getByRole('tab', { name: 'Table' }).click();

    await expect(chosen(page)).toHaveText(name ?? '');
    await expect.poll(() => seen(page)).toEqual(rows);
  });
});
