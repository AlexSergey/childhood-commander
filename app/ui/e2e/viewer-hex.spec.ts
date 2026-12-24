import { expect, type Locator, type Page, test } from '@playwright/test';

import type { CopyWhat, ViewerRequest, ViewerView } from '../src/ipc/bindings.generated';

import { reading } from './core-mock';
import { browseSnapshot, NOTES } from './fixtures/browse';
import { bytesOfFile, textOfFile } from './fixtures/viewer';
import { argsOf, openBrowse, settled } from './open-browse';

const viewer = (page: Page): Locator => page.getByRole('region', { name: 'Viewer' });
const rows = (page: Page): Locator => viewer(page).getByRole('document', { name: 'notes.txt' });
const row = (page: Page, offset: string): Locator =>
  rows(page)
    .locator('.mk-text-row')
    .filter({ has: page.getByText(offset, { exact: true }) });
const tab = (page: Page, name: string): Locator => viewer(page).getByRole('tab', { name });
const bar = (page: Page): Locator => viewer(page).getByRole('search', { name: 'Find' });
const field = (page: Page): Locator => bar(page).getByRole('searchbox', { name: 'Find' });
const current = (page: Page): Locator => rows(page).locator('mark[data-current]');
const selected = (page: Page, pane: 'bytes' | 'text'): Locator =>
  rows(page).locator(`.mk-hex-${pane} .mk-text-selected`);

// 64 bytes a line, so a line is four rows; the first one begins as a program does, and one is far below.
const line = (text: string): string => text.padEnd(63, '.');
const LINES = [
  line('MZ\u0001\u0002\u0000\u0000 a program'),
  ...Array.from({ length: 2_998 }, (_, index) =>
    line(index === 1_500 ? 'the Needle is here' : `line ${String(index)}`),
  ),
  'the end',
];
const SIZE = 2_999 * 64 + 8;

const openOn = async (page: Page, view: ViewerView = bytesOfFile): Promise<void> => {
  await openBrowse(
    page,
    { answerQuestion: null, moveCursor: null, updateSetting: null, viewer: reading(view, LINES) },
    { snapshot: browseSnapshot({}, NOTES.id) },
  );
  await expect(page.getByRole('region', { name: 'Left panel' }).getByRole('option', { selected: true })).toBeVisible();
  await page.keyboard.press('F3');
  await expect(rows(page)).toBeFocused();
  await viewer(page).evaluate((element) => Promise.all(element.getAnimations().map((each) => each.finished)));
};

/** The offset of the row at the top of the view. */
const topOffset = (page: Page): Promise<null | string> =>
  rows(page).evaluate((element) => {
    const { top } = element.getBoundingClientRect();
    const first = [...element.querySelectorAll('.mk-text-row')].find(
      (each) => each.getBoundingClientRect().bottom > top + 1,
    );

    return first?.firstElementChild?.textContent ?? null;
  });

const requests = async (page: Page): Promise<readonly ViewerRequest[]> =>
  (await argsOf(page, 'viewer')).map((args) => (args as { readonly request: ViewerRequest }).request);
const copies = async (page: Page): Promise<readonly CopyWhat[]> =>
  (await requests(page)).flatMap((request) => (request.kind === 'copy' ? [request.what] : []));

/** Drags in a pane from the start of one byte to the end of another, each by its row and its place there. */
const drag = async (
  page: Page,
  pane: 'bytes' | 'text',
  from: readonly [string, number],
  to: readonly [string, number],
): Promise<void> => {
  const spot = async (
    [offset, byte]: readonly [string, number],
    isEnd: boolean,
  ): Promise<readonly [number, number]> => {
    const box = await row(page, offset).locator(`.mk-hex-${pane}`).boundingBox();
    const { height, width, x, y } = box ?? { height: 0, width: 0, x: 0, y: 0 };
    const [column, wide, all] = pane === 'bytes' ? [byte * 3 + (byte > 7 ? 1 : 0), 2, 48] : [byte, 1, 16];

    return [x + ((column + (isEnd ? wide - 0.2 : 0.2)) * width) / all, y + height / 2];
  };
  const [first, last] = [await spot(from, false), await spot(to, true)];

  await page.mouse.move(...first);
  await page.mouse.down();
  await page.mouse.move(...last, { steps: 4 });
  await page.mouse.up();
};

const find = async (page: Page, text: string, asBytes: boolean): Promise<void> => {
  await page.keyboard.press('Meta+f');
  await expect(field(page)).toBeFocused();
  if (asBytes) {
    await bar(page).getByRole('button', { name: 'Bytes' }).click();
  }
  await field(page).fill(text);
  await page.keyboard.press('Enter');
};

test.describe('negative cases', () => {
  test('w and e do nothing over bytes', async ({ page }) => {
    await openOn(page);

    await page.keyboard.press('w');
    await page.keyboard.press('e');
    await settled(page);

    expect(await argsOf(page, 'update_setting')).toEqual([]);
    await expect(rows(page)).toBeFocused();
  });

  test('half a byte is said to be none, and the rows stay', async ({ page }) => {
    await openOn(page);

    await find(page, '4D 5', true);

    await expect(bar(page).getByRole('status')).toHaveText('Bytes are written like 4D 5A.');
    expect(await topOffset(page)).toBe('00000000');
  });

  test('in the narrowest window no row is wider than the view', async ({ page }) => {
    await page.setViewportSize({ height: 600, width: 900 });
    await openOn(page);

    expect(await rows(page).evaluate((element) => element.scrollWidth - element.clientWidth)).toBe(0);
    await expect(viewer(page).getByRole('scrollbar', { name: 'Place in the lines' })).toHaveCount(0);
  });

  test('a short last row leaves the panes where they are', async ({ page }) => {
    await openOn(page);
    await page.keyboard.press('End');
    const last = SIZE - 8;
    const name = last.toString(16).toUpperCase().padStart(8, '0');
    const above = (last - 16).toString(16).toUpperCase().padStart(8, '0');
    await expect(row(page, name)).toBeInViewport();

    for (const pane of ['bytes', 'text']) {
      const [short, full] = await Promise.all(
        [name, above].map((each) => row(page, each).locator(`.mk-hex-${pane}`).boundingBox()),
      );

      expect([short?.x, short?.width]).toEqual([full?.x, full?.width]);
    }
  });
});

test.describe('positive cases', () => {
  test('a file of unknown bytes opens on them', async ({ page }) => {
    await openOn(page);
    await expect(row(page, '00000000').locator('.mk-hex-bytes')).toHaveText(
      '4D 5A 01 02 00 00 20 61  20 70 72 6F 67 72 61 6D',
    );
    await expect(row(page, '00000000').locator('.mk-hex-text')).toHaveText('MZ.... a program');

    await drag(page, 'bytes', ['00000010', 4], ['00000020', 9]);
    await find(page, '4D 5A', true);
    await expect(current(page).first()).toHaveText('4D 5A');
    await settled(page);

    await expect(page).toHaveScreenshot(['modern', 'viewer-hex-dark.png']);
  });

  test('slides under the wheel without a hole, and goes to the end and back', async ({ page }) => {
    await openOn(page);
    await rows(page).hover();

    for (let turns = 0; turns < 12; turns += 1) {
      await page.mouse.wheel(0, 900);
      await settled(page);
    }

    await expect.poll(async () => Number.parseInt((await topOffset(page)) ?? '0', 16)).toBeGreaterThan(4_096);
    const offsets = await rows(page)
      .locator('.mk-text-row')
      .evaluateAll((all) => all.map((each) => Number((each as HTMLElement).dataset.offset)));
    expect(offsets.every((offset, index) => index === 0 || offset === (offsets[index - 1] ?? 0) + 16)).toBe(true);

    await page.keyboard.press('End');
    await expect(rows(page).getByText('the end.', { exact: true })).toBeInViewport();
    await page.keyboard.press('Home');
    await expect.poll(() => topOffset(page)).toBe('00000000');
  });

  test('⌘L goes to an offset, written as hex or as a number alone', async ({ page }) => {
    await openOn(page);

    for (const [typed, top] of [
      ['0x1F05', '00001F00'],
      ['100', '00000060'],
    ] as const) {
      await page.keyboard.press('Meta+l');
      const place = viewer(page).getByRole('searchbox', { name: 'Part or offset' });
      await expect(place).toBeFocused();
      await place.fill(typed);
      await page.keyboard.press('Enter');

      await expect.poll(() => topOffset(page)).toBe(top);
      await expect(rows(page)).toBeFocused();
    }
  });

  test('what is no offset is refused in the words of bytes', async ({ page }) => {
    await openOn(page);
    await page.keyboard.press('Meta+l');
    await viewer(page).getByRole('searchbox', { name: 'Part or offset' }).fill('1e3');

    await page.keyboard.press('Enter');

    await expect(viewer(page).getByRole('search').getByRole('status')).toHaveText(
      'Type an offset such as 0x1F00, or a part such as 50%.',
    );
  });

  test('bytes far below are found, over two rows, and marked in both panes', async ({ page }) => {
    await openOn(page);

    // "here" and the first dots after it, which go on in the next row.
    await find(page, '68 65 72 65 2E', true);

    await expect(current(page).first()).toBeInViewport();
    await expect(current(page)).toHaveText(['68 65', 'he', '72 65 2E', 're.']);
  });

  for (const { asText, pane } of [
    { asText: false, pane: 'bytes' },
    { asText: true, pane: 'text' },
  ] as const) {
    test(`a drag in the pane of the ${pane} copies as it, and shows in both`, async ({ page }) => {
      await openOn(page);

      await drag(page, pane, ['00000000', 8], ['00000010', 1]);

      await expect(selected(page, 'bytes')).toHaveText(['20 70 72 6F 67 72 61 6D', '2E 2E']);
      await expect(selected(page, 'text')).toHaveText([' program', '..']);
      const [strong, weak] = await Promise.all(
        [pane, pane === 'bytes' ? ('text' as const) : ('bytes' as const)].map((each) =>
          selected(page, each)
            .first()
            .evaluate((element) => getComputedStyle(element).backgroundColor),
        ),
      );
      expect(strong).not.toBe(weak);

      await page.keyboard.press('Meta+c');
      await expect.poll(() => copies(page)).toEqual([{ asText, from: 8, kind: 'bytes', to: 18 }]);
      await expect(viewer(page).getByText('Copied.')).toBeVisible();
    });
  }

  test('2 and 3 show the same place, also far from where the core was asked', async ({ page }) => {
    await openOn(page, textOfFile);
    // A line is 64 bytes: the rows of 200 lines are held at once, and those of the bytes are fewer than that.
    for (let pages = 0; pages < 6; pages += 1) {
      await page.keyboard.press('PageDown');
    }
    await settled(page);
    const before = await topOffset(page);
    const offset = (Number(before) - 1) * 64;

    await page.keyboard.press('3');
    await expect(tab(page, 'Hex')).toHaveAttribute('aria-selected', 'true');
    await expect.poll(() => topOffset(page)).toBe(offset.toString(16).toUpperCase().padStart(8, '0'));
    await expect(rows(page)).toBeFocused();
    await page.keyboard.press('2');

    await expect(tab(page, 'Text')).toHaveAttribute('aria-selected', 'true');
    await expect.poll(() => topOffset(page)).toBe(before);
  });
});
