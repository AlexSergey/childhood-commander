import { expect, type Locator, type Page, test } from '@playwright/test';

import type { Snapshot, ViewerView } from '../src/ipc/bindings.generated';

import { htmlView, textBody, viewerView } from '../src/test/fixtures';
import { pushEvent } from './core-mock';
import { browseSnapshot, entry, NOTES, panelView, text } from './fixtures/browse';
import { everyBlock } from './fixtures/documents';
import { argsOf, commandNames, openBrowse, settled } from './open-browse';

const LINES = ['Boots, two pairs', 'A map of the hills', 'Rope, thirty metres', 'Matches in a tin box'];

const rows = LINES.map((line, at) => ({
  end: (at + 1) * 32,
  line: at + 1,
  marks: [],
  offset: at * 32,
  start: at * 32,
  text: line,
}));

/** The quick view of `notes.txt`, the left panel followed. */
const shown: ViewerView = {
  ...viewerView,
  body: textBody({ endings: 'lf', rows, size: 128, whole: true }),
  mode: 'text',
  modes: ['text', 'hex', 'info'],
  name: 'notes.txt',
  notes: [text('core.viewer.note.changed')],
};

/** A page, whose frame stays empty, as nobody answers for the channel here. */
const page_: ViewerView = { ...htmlView, name: 'index.html' };

const MANY = Array.from({ length: 200 }, (_, index) => entry(2000 + index, 'file', `file-${String(index)}.txt`));

const snapshot = (): Snapshot => ({
  ...browseSnapshot({}, NOTES.id),
  right: panelView({ entries: MANY }),
});

const panel = (page: Page, side: 'Left' | 'Right'): Locator => page.getByRole('region', { name: `${side} panel` });
const quick = (page: Page): Locator => page.getByRole('region', { name: /^Quick view/u });
const covered = (page: Page): Locator => page.locator('[data-panel="right"]');
const scroller = (page: Page): Locator => page.locator('[data-panel="right"] .mk-list');

const open = async (page: Page): Promise<void> => {
  await openBrowse(
    page,
    { activatePanel: null, moveCursor: null, showRows: null, viewer: null },
    { snapshot: snapshot() },
  );
  await expect(panel(page, 'Left').getByRole('option', { selected: true })).toBeVisible();
};

const show = async (page: Page, view: null | ViewerView = shown): Promise<void> => {
  await pushEvent(page, { quickView: view, type: 'quick-view-changed' });
  if (view === null) {
    await expect(quick(page)).toHaveCount(0);
  } else {
    await expect(quick(page)).toBeVisible();
    await quick(page).evaluate((element) => Promise.all(element.getAnimations().map((each) => each.finished)));
  }
  await settled(page);
};

const requests = async (page: Page): Promise<readonly unknown[]> =>
  (await argsOf(page, 'viewer')).map((args) => (args as { readonly request: unknown }).request);

test.describe('negative cases', () => {
  test('the label of a footnote has the colour of its words, as nothing is there to press', async ({ page }) => {
    await open(page);
    await show(page, everyBlock);

    const colours = await quick(page)
      .locator('[data-footnote]')
      .evaluate((note) => [...note.children].map((part) => getComputedStyle(part).color));

    expect(colours).toHaveLength(2);
    expect(new Set(colours).size).toBe(1);
  });

  test('Tab after a click in the quick view still goes to the panels', async ({ page }) => {
    await open(page);
    await show(page, page_);

    await quick(page).locator('iframe').click();
    await expect.poll(() => page.evaluate(() => document.activeElement === document.body)).toBe(true);
    await page.keyboard.press('Tab');

    await expect.poll(() => argsOf(page, 'activate_panel')).toEqual([{ panel: 'right' }]);
  });

  test('a click on a tab or on the text leaves the focus and the keys where they were', async ({ page }) => {
    await open(page);
    await show(page);

    await quick(page).getByRole('tab', { name: 'Hex' }).click();
    await quick(page).getByText('A map of the hills').click();
    await page.keyboard.press('ArrowDown');

    await expect.poll(() => argsOf(page, 'move_cursor')).toHaveLength(1);
    expect(await page.evaluate(() => document.activeElement === document.body)).toBe(true);
    await expect(quick(page).locator('select')).toHaveCount(0);
  });

  test('the body stays where it is while the next file is opened', async ({ page }) => {
    const opening: ViewerView = { ...shown, body: { kind: 'opening' }, mode: 'info', modes: ['info'], notes: [] };
    const read: ViewerView = { ...shown, notes: [] };
    const topOfBody = async (): Promise<number> => {
      const box = await quick(page).locator('.mk-viewer-body, .mk-viewer-text').boundingBox();

      return box?.y ?? -1;
    };

    await open(page);
    await show(page, read);
    const before = await topOfBody();
    await show(page, opening);
    const meanwhile = await topOfBody();
    await show(page, read);

    expect(before).toBeGreaterThan(0);
    expect(meanwhile).toBe(before);
    expect(await topOfBody()).toBe(before);
  });

  test('the covered panel is inert and hidden, and its scroll is the same to the pixel after it', async ({ page }) => {
    await open(page);
    await scroller(page).evaluate((element) => {
      element.scrollTop = 337;
    });
    await settled(page);
    const asked = (await commandNames(page)).filter((command) => command === 'show_rows').length;
    const top = await scroller(page).evaluate((element) => element.scrollTop);

    const inside = covered(page).getByRole('button').first();
    await inside.focus();
    await expect(inside).toBeFocused();

    await show(page);
    await expect.poll(() => page.evaluate(() => document.activeElement === document.body)).toBe(true);
    await expect(covered(page)).toHaveAttribute('inert', '');
    await expect(covered(page)).toBeHidden();
    await show(page, null);

    await expect(covered(page)).toBeVisible();
    expect(top).toBe(337);
    expect(await scroller(page).evaluate((element) => element.scrollTop)).toBe(top);
    expect((await commandNames(page)).filter((command) => command === 'show_rows')).toHaveLength(asked);
  });
});

test.describe('positive cases', () => {
  for (const [key, sent] of [
    ['Control+Meta+v', 'viewer'],
    ['Shift+F3', 'viewer'],
    ['Tab', 'activate_panel'],
    ['Escape', 'cancel_sizing'],
  ] as const) {
    test(`is turned on by its key and off by ${key}`, async ({ page }) => {
      await openBrowse(
        page,
        { activatePanel: null, cancelSizing: null, moveCursor: null, showRows: null, viewer: null },
        { snapshot: snapshot() },
      );
      await expect(panel(page, 'Left').getByRole('option', { selected: true })).toBeVisible();
      await page.keyboard.press('Control+Meta+v');
      await expect.poll(() => requests(page)).toEqual([{ kind: 'toggle-quick-view' }]);
      await show(page);
      await expect(quick(page)).toHaveAccessibleName('Quick view of notes.txt');

      await page.keyboard.press(key);

      await expect.poll(async () => (await argsOf(page, sent)).length).toBe(sent === 'viewer' ? 2 : 1);
      await show(page, null);
      await expect(panel(page, 'Right')).toBeVisible();
    });
  }

  for (const scheme of ['light', 'dark'] as const) {
    test(`the text of the file under the cursor in the other panel, in the ${scheme} system`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: scheme });
      await open(page);
      await show(page);

      await expect(page).toHaveScreenshot(['modern', `quick-view-${scheme}.png`]);
    });
  }
});
