import { expect, type Locator, type Page, test } from '@playwright/test';

import type { Event, PanelView, Refusal, Snapshot } from '../src/ipc/bindings.generated';

import { answering, inSequence, pushEvent, refusing } from './core-mock';
import { DOCUMENTS, NOTES, panelView, PHOTOS, README, text } from './fixtures/browse';
import { changed, filtered, filterQuestion, macKeys, navigationSnapshot } from './fixtures/navigation';
import { HISTORY } from './fixtures/pickers';
import { asked, askingDictionary } from './fixtures/questions';
import { argsOf, openBrowse, settled, takenKeys, watchKeys } from './open-browse';

// ⌘F opens the quick filter's bar, the mask is asked in a dialog, a letter typed in the panel searches. What a filter
// keeps and where a search goes are the core's: here they are mocked.

const LEFT = { panel: 'left' };

const left = (page: Page): Locator => page.getByRole('region', { name: 'Left panel' });
const field = (page: Page): Locator => left(page).getByRole('searchbox', { name: 'Quick filter' });
const rows = (page: Page): Locator => left(page).getByRole('option');

/** The home folder by `*.md` alone, then by the text typed too. */
const MASKED = filtered({ leftOut: 1, mask: '*.md', quick: null });
const byText = (quick: string): Event => changed('left', filtered({ leftOut: 3, mask: '*.md', quick }));

const whole: PanelView = panelView({ cursor: DOCUMENTS.id, entries: [DOCUMENTS, PHOTOS, NOTES, README] });

/** The refusal of a mask with two bars, under the field. */
const twoBars: Refusal = {
  code: 'invalid-fields',
  fields: [{ field: 'mask', text: text('core.field.problem.pattern.two-bars') }],
  text: text('core.error.invalid-fields'),
};

test.describe('negative cases', () => {
  test('Escape in the quick filter clears it and gives the focus back', async ({ page }) => {
    const quick = filtered({ leftOut: 2, mask: null, quick: 'd' });
    await openBrowse(
      page,
      {
        filter: inSequence(answering(null, [changed('left', quick)]), answering(null, [changed('left', whole)])),
        moveCursor: null,
      },
      { snapshot: navigationSnapshot() },
    );
    await page.keyboard.press('Meta+f');
    await expect(field(page)).toBeFocused();
    await page.keyboard.type('d');
    await expect(rows(page)).toHaveText([/\.\./u, /Documents/u, /README\.md/u]);

    await page.keyboard.press('Escape');

    await expect(field(page)).toHaveCount(0);
    await expect(rows(page)).toHaveCount(5);
    expect(await argsOf(page, 'filter')).toEqual([
      { ...LEFT, request: { kind: 'quick', text: 'd' } },
      { ...LEFT, request: { kind: 'clear-quick' } },
    ]);
    // The keys are the panel's again.
    await page.keyboard.press('ArrowDown');
    await expect.poll(() => argsOf(page, 'move_cursor')).toEqual([{ ...LEFT, to: { kind: 'next' } }]);
  });

  test('a mask that does not parse stays in its dialog', async ({ page }) => {
    await openBrowse(
      page,
      {
        answerQuestion: refusing(twoBars),
        filterByMask: answering(null, [asked(filterQuestion('*'))]),
        getDictionary: askingDictionary(),
      },
      { snapshot: navigationSnapshot() },
    );
    await page.keyboard.press('Alt+Meta+m');
    const dialog = page.getByRole('dialog', { name: 'Show only' });
    const mask = dialog.getByRole('textbox', { name: 'Mask' });
    await expect(mask).toBeFocused();

    await page.keyboard.type('*.txt|a|b');
    await page.keyboard.press('Enter');

    await expect(dialog.getByText('Use “|” only once: the masks after it are left out.')).toBeVisible();
    await expect(mask).toHaveAttribute('aria-invalid', 'true');
    await expect(mask).toHaveValue('*.txt|a|b');
    expect(await argsOf(page, 'filter_by_mask')).toEqual([LEFT]);
    await expect(rows(page)).toHaveCount(5);
  });

  test('a long mask and a long text not found stay inside the panel', async ({ page }) => {
    await page.clock.install();
    await page.setViewportSize({ height: 760, width: 900 });
    const mask = '*.jpeg;*.jpg;*.png;*.heic;*.tiff;*.webp;*.gif;*.bmp;*.raw;*.cr2;*.nef;*.arw';
    await openBrowse(
      page,
      { quickSearch: false },
      { snapshot: navigationSnapshot({ left: filtered({ leftOut: 1, mask, quick: null }) }) },
    );

    const [name, clearMask, count, clear, panel] = await Promise.all(
      [
        left(page).getByText(mask, { exact: true }),
        left(page).getByRole('button', { name: `Clear the filter ${mask}` }),
        left(page).getByText('1 not shown', { exact: true }),
        left(page).getByRole('button', { exact: true, name: 'Clear the filter' }),
        left(page),
      ].map((shown) => shown.boundingBox()),
    );
    const end = (box: Awaited<ReturnType<Locator['boundingBox']>> | undefined): number =>
      (box?.x ?? 0) + (box?.width ?? 0);
    expect(end(name)).toBeLessThanOrEqual(clearMask?.x ?? 0);
    expect(end(clearMask)).toBeLessThanOrEqual(count?.x ?? 0);
    expect(end(clear)).toBeLessThan(end(panel));

    await page.keyboard.type('a-name-that-no-entry-of-this-folder-begins-with-or-holds');

    const search = left(page).getByRole('status', { name: 'Quick search' });
    await expect(search).toContainText('No name holds');
    expect(await search.evaluate((box) => box.scrollWidth - box.clientWidth)).toBe(0);
  });

  test('Backspace held empties the quick search and stays in the folder', async ({ page }) => {
    await page.clock.install();
    await openBrowse(page, { openParent: null, quickSearch: true }, { snapshot: navigationSnapshot() });
    const search = left(page).getByRole('status', { name: 'Quick search' });
    await page.keyboard.type('my-');
    // `-` alone asks for a mask; while a name is typed it is a character of it.
    await expect(search).toHaveText('my-');

    // Down again without going up: the browser's own repeat.
    for (let press = 0; press < 6; press += 1) {
      await page.keyboard.down('Backspace');
    }
    await page.keyboard.up('Backspace');
    await expect(search).toHaveCount(0);
    await settled(page);
    expect(await argsOf(page, 'open_parent')).toEqual([]);
    expect(await argsOf(page, 'select_by_mask')).toEqual([]);

    await page.keyboard.press('Backspace');
    await expect.poll(() => argsOf(page, 'open_parent')).toEqual([LEFT]);
  });

  test('a quick search nothing holds says so and leaves the rows', async ({ page }) => {
    await page.clock.install();
    await openBrowse(page, { quickSearch: false }, { snapshot: navigationSnapshot() });

    await page.keyboard.type('zz');

    await expect(left(page).getByRole('status', { name: 'Quick search' })).toContainText('No name holds “zz”');
    await expect(rows(page)).toHaveCount(5);
    await expect(rows(page).nth(1)).toHaveAttribute('aria-selected', 'true');
  });
});

// The same field in both layouts: the files' keys that reach the native menu are swallowed, the text's are the text's.
for (const [layout, keys, files] of [
  [
    'classic',
    (shown: Snapshot): Snapshot => shown,
    ['Shift+F4', 'F5', 'Shift+F5', 'F6', 'Shift+F6', 'F7', 'F8', 'Shift+F8'],
  ],
  ['Mac', macKeys, ['Control+Meta+n', 'Shift+Meta+c', 'Meta+d', 'Shift+Meta+m', 'Meta+r', 'Shift+Meta+n']],
] as const) {
  test.describe(`the filter's field in the ${layout} layout`, () => {
    /** The bar open with `report` typed and shown by the core. */
    const typed = async (page: Page, over: Partial<Snapshot> = {}): Promise<void> => {
      await openBrowse(
        page,
        { filter: null, moveCursor: null, openEntry: null, picker: null },
        { snapshot: keys({ ...navigationSnapshot({ left: MASKED }), ...over }) },
      );
      await field(page).focus();
      await page.keyboard.type('report');
      await expect(field(page)).toHaveValue('report');
    };
    const lastFilter = async (page: Page): Promise<unknown> => (await argsOf(page, 'filter')).at(-1);

    test("a file command's key is swallowed and leaves the text", async ({ page }) => {
      await typed(page);
      await watchKeys(page);

      for (const file of [...files, 'Alt+Meta+Backspace']) {
        await page.keyboard.press(file);
      }
      await settled(page);

      const taken = await takenKeys(page);
      expect(taken).toHaveLength(files.length + 1);
      expect(taken.filter((key) => !key.endsWith(':true'))).toEqual([]);
      expect(await argsOf(page, 'run_action')).toEqual([]);
      await expect(field(page)).toHaveValue('report');
    });

    test('⌘⌫ deletes from the caret to the start, or what is selected, and the filter follows', async ({ page }) => {
      await typed(page);
      await watchKeys(page);
      await page.keyboard.press('ArrowLeft');
      await page.keyboard.press('ArrowLeft');

      await page.keyboard.press('Meta+Backspace');

      await expect(field(page)).toHaveValue('rt');
      await expect.poll(() => lastFilter(page)).toEqual({ ...LEFT, request: { kind: 'quick', text: 'rt' } });
      // The caret is at the start: the next letter goes there, and ⌘⌫ there does nothing more.
      await page.keyboard.press('Meta+Backspace');
      await page.keyboard.type('a');
      await expect(field(page)).toHaveValue('art');

      await page.keyboard.press('Shift+ArrowRight');
      await page.keyboard.press('Meta+Backspace');
      await expect(field(page)).toHaveValue('at');
      expect((await takenKeys(page)).filter((key) => key.startsWith('Backspace'))).toEqual(
        Array.from({ length: 3 }, () => 'Backspace:true'),
      );
      await expect(field(page)).toBeFocused();
    });

    test("Delete and ⌘A are the text's", async ({ page }) => {
      await typed(page);
      for (const key of ['ArrowLeft', 'Delete']) {
        for (let press = 0; press < 4; press += 1) {
          await page.keyboard.press(key);
        }
      }
      await expect(field(page)).toHaveValue('re');

      await watchKeys(page);
      for (const key of ['a', 'c', 'x', 'v', 'z', 'Shift+z']) {
        await page.keyboard.press(`Meta+${key}`);
      }

      expect((await takenKeys(page)).filter((key) => key.endsWith(':true'))).toEqual([]);
      expect(await argsOf(page, 'run_action')).toEqual([]);
    });

    test("with a list open the keys are the list's, never the covered rows'", async ({ page }) => {
      await typed(page, { picker: HISTORY });
      const list = left(page).getByRole('listbox', { name: 'History' });
      await expect(list).toBeVisible();
      await field(page).focus();
      await watchKeys(page);

      await page.keyboard.press(files[0]);
      await page.keyboard.press('ArrowDown');
      await expect(list.getByRole('option', { selected: true })).toContainText('Work');
      for (const key of ['ArrowUp', 'ArrowDown', 'PageDown', 'PageUp', 'Home', 'End', 'Enter', 'Escape']) {
        await page.keyboard.press(key);
      }
      await settled(page);

      expect(await argsOf(page, 'picker')).toEqual([
        { request: { item: 2, kind: 'pick', target: 'this-panel' } },
        { request: { kind: 'close' } },
      ]);
      expect((await takenKeys(page))[0]).toMatch(/:true$/u);
      expect(await argsOf(page, 'move_cursor')).toEqual([]);
      expect(await argsOf(page, 'open_entry')).toEqual([]);
      await expect(field(page)).toHaveValue('report');
    });
  });
}

test.describe('positive cases', () => {
  test('a filter set from outside shows its text in the field', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: navigationSnapshot() });
    await expect(field(page)).toHaveCount(0);

    await pushEvent(page, byText('rep'));

    await expect(field(page)).toHaveValue('rep');
    await expect(left(page).getByText('3 not shown', { exact: true })).toBeVisible();
  });

  test('the quick search hides the status line it lies on', async ({ page }) => {
    await page.clock.install();
    await openBrowse(page, { quickSearch: true }, { snapshot: navigationSnapshot() });
    const status = left(page).getByText('4 items, 0 selected', { exact: true });
    await expect(status).toBeVisible();

    await page.keyboard.type('r');

    const search = left(page).getByRole('status', { name: 'Quick search' });
    await expect(search).toHaveText('r');
    // The words themselves, without the line's own padding.
    const words = await status.evaluate((line) => {
      const range = document.createRange();
      range.selectNodeContents(line);
      const { bottom, top } = range.getBoundingClientRect();

      return { bottom, top };
    });
    const box = await search.boundingBox();
    expect(box?.y ?? Infinity).toBeLessThanOrEqual(words.top);
    expect((box?.y ?? 0) + (box?.height ?? 0)).toBeGreaterThanOrEqual(words.bottom);
  });

  test('⌘F opens the bar with the focus and filters as typed', async ({ page }) => {
    await openBrowse(
      page,
      { filter: inSequence(answering(null, [byText('r')]), answering(null, [byText('re')])) },
      { snapshot: navigationSnapshot({ left: MASKED }) },
    );
    await expect(rows(page)).toHaveCount(4);

    await page.keyboard.press('Meta+f');
    await expect(field(page)).toBeFocused();
    await page.keyboard.type('re');

    await expect(rows(page)).toHaveText([/\.\./u, /README\.md/u]);
    await expect(field(page)).toHaveValue('re');
    expect(await argsOf(page, 'filter')).toEqual([
      { ...LEFT, request: { kind: 'quick', text: 'r' } },
      { ...LEFT, request: { kind: 'quick', text: 're' } },
    ]);
    // The text typed and the mask's chip, side by side.
    await expect(left(page).getByText('*.md', { exact: true })).toBeVisible();
    await expect(left(page)).toHaveScreenshot(['modern', 'filter-bar.png'], { caret: 'hide' });
  });

  test("the mask's chip clears the mask", async ({ page }) => {
    await openBrowse(
      page,
      { filter: answering(null, [changed('left', whole)]) },
      { snapshot: navigationSnapshot({ left: MASKED }) },
    );
    await expect(rows(page)).toHaveCount(4);

    await left(page).getByRole('button', { name: 'Clear the filter *.md' }).focus();
    await page.keyboard.press('Enter');

    await expect(rows(page)).toHaveCount(5);
    await expect(field(page)).toHaveCount(0);
    expect(await argsOf(page, 'filter')).toEqual([{ ...LEFT, request: { kind: 'clear-mask' } }]);
  });

  test('quick search shows its text while it is typed', async ({ page }) => {
    // The text is forgotten after a pause: the page's clock stands still for the screenshot.
    await page.clock.install();
    const found = changed('left', panelView({ cursor: README.id, entries: [DOCUMENTS, PHOTOS, NOTES, README] }));
    await openBrowse(page, { quickSearch: answering(true, [found]) }, { snapshot: navigationSnapshot() });

    await page.keyboard.type('re');

    const search = left(page).getByRole('status', { name: 'Quick search' });
    await expect(search).toHaveText('re');
    await expect(rows(page).nth(4)).toHaveAttribute('aria-selected', 'true');
    expect(await argsOf(page, 'quick_search')).toEqual([
      { ...LEFT, text: 'r' },
      { ...LEFT, text: 're' },
    ]);
    await expect(left(page)).toHaveScreenshot(['modern', 'quick-search.png']);

    await page.clock.fastForward(1000);
    await settled(page);

    await expect(search).toHaveCount(0);
  });
});
