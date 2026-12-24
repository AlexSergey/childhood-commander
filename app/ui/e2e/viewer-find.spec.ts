import { expect, type Locator, type Page, test } from '@playwright/test';

import type { SettingsView } from '../src/ipc/bindings.generated';

import { viewerSettings } from '../src/test/fixtures';
import { reading } from './core-mock';
import { browseSnapshot, NOTES, settingsWithDivider } from './fixtures/browse';
import { textOfFile } from './fixtures/viewer';
import { argsOf, commandNames, openBrowse, settled } from './open-browse';

const viewer = (page: Page): Locator => page.getByRole('region', { name: 'Viewer' });
const rows = (page: Page): Locator => viewer(page).getByRole('document', { name: 'notes.txt' });
const bar = (page: Page): Locator => viewer(page).getByRole('search', { name: 'Find' });
const field = (page: Page): Locator => bar(page).getByRole('searchbox', { name: 'Find' });
const said = (page: Page): Locator => bar(page).getByRole('status');
const placeBar = (page: Page): Locator => viewer(page).getByRole('search', { name: 'Line, part or offset' });
const placeField = (page: Page): Locator => placeBar(page).getByRole('searchbox');

/** How far the row that says `text` is under the top of the rows, as a part of their height. */
const depthOfRow = (page: Page, text: string): Promise<number> =>
  rows(page)
    .getByText(text, { exact: true })
    .evaluate((row) => {
      const view = row.closest('[role="document"]')?.getBoundingClientRect() ?? new DOMRect(0, 0, 1, 1);

      return (row.getBoundingClientRect().top - view.top) / view.height;
    });
const current = (page: Page): Locator => rows(page).locator('mark[data-current]');

// A needle in three lines far from each other, the last two times in one line.
const LINES = Array.from({ length: 3_000 }, (_, index) =>
  index === 700
    ? 'the first 😀 Needle here'
    : index === 2_000
      ? `${'far '.repeat(60)}needle, needles`
      : `line ${String(index)}`,
);

/** The line that holds the byte at the middle of the file. */
const HALF = ((): string => {
  const sizes = LINES.map((line) => new TextEncoder().encode(line).length + 1);
  const half = sizes.reduce((sum, size) => sum + size, 0) / 2;
  let end = 0;

  return LINES[sizes.findIndex((size) => (end += size) > half)] ?? '';
})();

const settingsOf = (wrap: boolean): SettingsView => {
  const settings = settingsWithDivider(500);

  return { ...settings, settings: [...settings.settings, ...viewerSettings({ wrap })] };
};

const openOn = async (page: Page, wrap = true): Promise<void> => {
  await openBrowse(
    page,
    { answerQuestion: null, moveCursor: null, updateSetting: null, viewer: reading(textOfFile, LINES) },
    { settings: settingsOf(wrap), snapshot: browseSnapshot({}, NOTES.id) },
  );
  await expect(page.getByRole('region', { name: 'Left panel' }).getByRole('option', { selected: true })).toBeVisible();
  await page.keyboard.press('F3');
  await expect(rows(page)).toBeFocused();
  await viewer(page).evaluate((element) => Promise.all(element.getAnimations().map((each) => each.finished)));
};

const find = async (page: Page, text: string): Promise<void> => {
  await page.keyboard.press('Meta+f');
  await expect(field(page)).toBeFocused();
  await field(page).fill(text);
  await page.keyboard.press('Enter');
};

/** The line the current place is in, once it is seen. */
const placeOf = async (page: Page): Promise<string> => {
  await expect(current(page)).toBeInViewport();

  return current(page).evaluate((mark) => mark.closest('.mk-text-row')?.firstElementChild?.textContent ?? '');
};

/** How far the current place is under the top of the rows, as a part of their height. */
const depthOf = (page: Page): Promise<number> =>
  current(page).evaluate((mark) => {
    const view = mark.closest('[role="document"]')?.getBoundingClientRect() ?? new DOMRect(0, 0, 1, 1);

    return (mark.getBoundingClientRect().top - view.top) / view.height;
  });

/** Presses the key at the place `code` that types `key` where the focus is, as a layout that is not Latin does. */
const pressIn = (page: Page, code: string, key: string, meta = false): Promise<boolean> =>
  page.evaluate(
    (init) =>
      document.activeElement?.dispatchEvent(
        new KeyboardEvent('keydown', { ...init, bubbles: true, cancelable: true }),
      ) ?? false,
    { code, key, metaKey: meta },
  );

test.describe('negative cases', () => {
  test('Cyrillic letters typed in the field are text, and ⌘С and ⌘М there are the field’s', async ({ page }) => {
    await openOn(page);
    await page.keyboard.press('Meta+f');
    await expect(field(page)).toBeFocused();
    const before = await commandNames(page);

    // Nobody keeps the browser from any of them.
    expect(await pressIn(page, 'KeyW', 'ц')).toBe(true);
    expect(await pressIn(page, 'KeyC', 'с', true)).toBe(true);
    expect(await pressIn(page, 'KeyV', 'м', true)).toBe(true);
    await page.keyboard.type('цвет');
    await settled(page);

    await expect(field(page)).toHaveValue('цвет');
    await expect(field(page)).toBeFocused();
    expect((await commandNames(page)).slice(before.length)).toEqual([]);
  });

  test('a text that is not there is said not to be, and the rows stay', async ({ page }) => {
    await openOn(page);

    await find(page, 'haystack');

    await expect(said(page)).toHaveText('Not found');
    await expect(rows(page).locator('mark')).toHaveCount(0);
    await expect(rows(page).getByText('line 0', { exact: true })).toBeInViewport();
  });

  test('a wrong expression says so', async ({ page }) => {
    await openOn(page);
    await page.keyboard.press('Meta+f');
    await bar(page).getByRole('button', { name: 'Regular expression' }).click();
    await expect(field(page)).toBeFocused();

    await find(page, '(needle');

    await expect(said(page)).toHaveText('Not a valid regular expression.');
  });

  test('Escape closes the bar, then the viewer, and the text has the keys between them', async ({ page }) => {
    await openOn(page);
    await find(page, 'needle');
    await expect(current(page)).toHaveText('Needle');

    await page.keyboard.press('Escape');
    await expect(bar(page)).toHaveCount(0);
    await expect(rows(page)).toBeFocused();
    await expect(rows(page).locator('mark')).toHaveCount(0);
    await page.keyboard.press('Escape');

    await expect(viewer(page)).toHaveCount(0);
  });

  test('what is no place is refused in words, and the field stays; then a line is shown', async ({ page }) => {
    await openOn(page);
    await page.keyboard.press('Meta+l');
    await expect(placeField(page)).toBeFocused();
    await placeField(page).fill('1e3');

    await page.keyboard.press('Enter');

    await expect(placeBar(page).getByRole('status')).toHaveText(
      'Type a line, a part such as 50%, or an offset such as 0x1F00.',
    );
    await expect(placeField(page)).toHaveValue('1e3');
    await expect(rows(page).getByText('line 0', { exact: true })).toBeInViewport();

    // A line that the rows held have already comes to the top all the same.
    await placeField(page).fill('121');
    await page.keyboard.press('Enter');

    await expect(placeBar(page)).toHaveCount(0);
    await expect(rows(page)).toBeFocused();
    await expect(rows(page).getByText('line 120', { exact: true })).toBeInViewport();
    await expect.poll(() => depthOfRow(page, 'line 120')).toBeCloseTo(0, 1);
  });

  test('no key typed in the field reaches the panels', async ({ page }) => {
    await openOn(page);
    await page.keyboard.press('Meta+f');
    await field(page).fill('needle');
    const before = (await commandNames(page)).length;

    for (const key of ['Meta+Backspace', 'F8', 'F5', 'Meta+d', 'Tab', 'Shift+Tab', 'ArrowDown', 'Space', 'Delete']) {
      await page.keyboard.press(key);
    }
    await settled(page);

    expect((await commandNames(page)).slice(before)).toEqual([]);
    await expect(field(page)).toHaveValue(' ');
  });
});

test.describe('positive cases', () => {
  test('in a Cyrillic layout Ц turns the wrap over and ⌘А opens the field', async ({ page }) => {
    await openOn(page);

    expect(await pressIn(page, 'KeyW', 'ц')).toBe(false);
    await expect.poll(() => argsOf(page, 'update_setting')).toHaveLength(1);
    expect(await pressIn(page, 'KeyF', 'а', true)).toBe(false);

    await expect(field(page)).toBeFocused();
  });

  for (const key of ['ArrowDown', 'PageDown']) {
    test(`a held ${key} goes on through the text`, async ({ page }) => {
      await openOn(page);
      const top = (): Promise<number> =>
        rows(page).evaluate((element) => {
          const { top: edge } = element.getBoundingClientRect();
          const first = [...element.querySelectorAll('.mk-text-row')].find(
            (row) => row.getBoundingClientRect().bottom > edge + 1,
          );

          return Number(first?.firstElementChild?.textContent ?? -1);
        });
      let before = await top();

      for (let repeat = 0; repeat < 3; repeat += 1) {
        // One arrow goes on by less than a row.
        await page.keyboard.down(key);
        await page.keyboard.down(key);
        await page.keyboard.down(key);
        await expect.poll(top).toBeGreaterThan(before);
        before = await top();
      }
      await page.keyboard.up(key);
    });
  }

  test('goes to a line, a part and an offset far from each other', async ({ page }) => {
    await openOn(page);

    for (const [typed, line] of [
      ['2500', 'line 2499'],
      ['50%', HALF],
      ['0x0', 'line 0'],
    ] as const) {
      await page.keyboard.press('Meta+l');
      await expect(placeField(page)).toBeFocused();
      await placeField(page).fill(typed);
      await page.keyboard.press('Enter');

      await expect(placeBar(page)).toHaveCount(0);
      await expect.poll(() => depthOfRow(page, line)).toBeCloseTo(0, 1);
    }
  });

  test('the field that goes to a place on screen', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await openOn(page);
    await page.keyboard.press('Meta+l');
    await expect(placeField(page)).toBeFocused();
    await placeField(page).fill('1e3');
    await page.keyboard.press('Enter');
    await expect(placeBar(page).getByRole('status')).toHaveText(/^Type a line/u);
    await settled(page);

    await expect(page).toHaveScreenshot(['modern', 'viewer-go-to-dark.png']);
  });

  test('goes from place to place and around the end, forward and back', async ({ page }) => {
    await openOn(page);

    await find(page, 'needle');
    expect(await placeOf(page)).toBe('701');
    expect(await depthOf(page)).toBeCloseTo(1 / 3, 1);
    await page.keyboard.press('Enter');
    expect(await placeOf(page)).toBe('2001');
    await expect(rows(page).locator('mark')).toHaveCount(2);
    await page.keyboard.press('Meta+g');
    await expect(rows(page).locator('mark').nth(1)).toHaveAttribute('data-current');
    await bar(page).getByRole('button', { name: 'Next' }).click();
    await expect(current(page)).toHaveText('Needle');
    await page.keyboard.press('Shift+Enter');
    await expect(rows(page).locator('mark').nth(1)).toHaveAttribute('data-current');

    expect(await placeOf(page)).toBe('2001');
  });

  test('a place that is seen already moves nothing', async ({ page }) => {
    await openOn(page);
    await find(page, 'line 12');
    await expect(current(page)).toHaveText('line 12');

    await expect(rows(page).getByText('line 0', { exact: true })).toBeInViewport();
  });

  test('begins at the row at the top', async ({ page }) => {
    await openOn(page);
    await page.keyboard.press('End');
    await expect(rows(page).getByText('line 2999')).toBeInViewport();

    await find(page, 'line');

    await expect(current(page)).toBeInViewport();
    expect(Number(await placeOf(page))).toBeGreaterThan(2_900);
    expect((await argsOf(page, 'viewer')).slice(-2)).toMatchObject([
      { request: { before: 96, kind: 'show' } },
      { request: { back: false, kind: 'find' } },
    ]);
  });

  test('a place far to the side of a line that is not wrapped comes into sight', async ({ page }) => {
    await openOn(page, false);
    await find(page, 'needles');

    expect(await placeOf(page)).toBe('2001');
    expect(await rows(page).evaluate((element) => element.scrollLeft)).toBeGreaterThan(0);
  });

  test('the places found on screen', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await openOn(page);
    await find(page, 'needle');
    await expect(current(page)).toHaveText('Needle');
    await page.keyboard.press('Enter');
    await expect(current(page)).toHaveText('needle');
    await expect(current(page)).toBeInViewport();
    await settled(page);

    await expect(page).toHaveScreenshot(['modern', 'viewer-find-dark.png']);
  });
});
