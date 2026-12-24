import { expect, type Locator, type Page, test } from '@playwright/test';

import type { CopyWhat, SettingsView, ViewerRequest } from '../src/ipc/bindings.generated';

import { viewerSettings } from '../src/test/fixtures';
import { reading } from './core-mock';
import { browseSnapshot, NOTES, settingsWithDivider } from './fixtures/browse';
import { textOfFile } from './fixtures/viewer';
import { argsOf, openBrowse, settled, takenKeys, watchKeys } from './open-browse';

const viewer = (page: Page): Locator => page.getByRole('region', { name: 'Viewer' });
const rows = (page: Page): Locator => viewer(page).getByRole('document', { name: 'notes.txt' });
const selected = (page: Page): Locator => rows(page).locator('.mk-text-selected');

const LINES = Array.from({ length: 3_000 }, (_, index) =>
  index === 2 ? `wrapped 😀 ${'goes on '.repeat(60)}end` : index === 4 ? '' : `line ${String(index)} of the notes`,
);
const starts: number[] = [0];
for (const text of LINES) {
  starts.push((starts.at(-1) ?? 0) + new TextEncoder().encode(text).length + 1);
}

// Both directions, also after characters that have none, and with a tab.
const SCRIPTS = [
  'left to right',
  'שלום עולם',
  'مرحبا بالعالم',
  '... שלום',
  '... 12 left',
  '\tשלום עולם',
  'שלום\tעולם',
  '\tleft',
];

const isRightToLeft = (text: string): boolean => /^[^a-z]*[\u0590-\u06ff]/u.test(text);

const settingsOf = (wrap: boolean): SettingsView => {
  const settings = settingsWithDivider(500);

  return { ...settings, settings: [...settings.settings, ...viewerSettings({ wrap })] };
};

const openOn = async (page: Page, wrap = true, texts: readonly string[] = LINES): Promise<void> => {
  await openBrowse(
    page,
    { answerQuestion: null, moveCursor: null, updateSetting: null, viewer: reading(textOfFile, texts) },
    { settings: settingsOf(wrap), snapshot: browseSnapshot({}, NOTES.id) },
  );
  await expect(page.getByRole('region', { name: 'Left panel' }).getByRole('option', { selected: true })).toBeVisible();
  await page.keyboard.press('F3');
  await expect(rows(page)).toBeFocused();
  await viewer(page).evaluate((element) => Promise.all(element.getAnimations().map((each) => each.finished)));
};

type Spot = { readonly x: number; readonly y: number };

/** Where the character at `column` of a line begins on screen; an empty line's own start. */
const spotOf = (page: Page, line: number, column: number): Promise<Spot> =>
  rows(page).evaluate(
    (element, { column: at, offset }) => {
      const text = element.querySelector(`[data-offset="${String(offset)}"]`)?.lastElementChild ?? element;
      const walker = document.createTreeWalker(text, NodeFilter.SHOW_TEXT);
      let left = at;
      let node = walker.nextNode();

      while (node !== null && (node.textContent ?? '').length <= left) {
        left -= (node.textContent ?? '').length;
        node = walker.nextNode();
      }
      const range = document.createRange();

      if (node === null) {
        range.selectNodeContents(text);
      } else {
        range.setStart(node, left);
        range.setEnd(node, left + 1);
      }
      const drawn = range.getClientRects()[0] ?? text.getBoundingClientRect();

      return { x: drawn.left + 1, y: drawn.top + drawn.height / 2 };
    },
    { column, offset: starts[line] ?? 0 },
  );

/** The two ends of a line on screen, just inside its text: where one that reads from the right starts is on the right. */
const edgesOf = async (
  page: Page,
  line: number,
  isFromRight: boolean,
): Promise<{ readonly end: Spot; readonly start: Spot }> => {
  const { left, right, y } = await rows(page).evaluate((element, index) => {
    const range = document.createRange();
    range.selectNodeContents(element.querySelectorAll('.mk-text-line')[index] ?? element);
    const box = range.getBoundingClientRect();

    return { left: box.left, right: box.right, y: box.top + box.height / 2 };
  }, line);
  const [onLeft, onRight] = [
    { x: left + 1, y },
    { x: right - 1, y },
  ];

  return isFromRight ? { end: onLeft, start: onRight } : { end: onRight, start: onLeft };
};

const copies = async (page: Page): Promise<readonly CopyWhat[]> =>
  (await argsOf(page, 'viewer'))
    .map((args) => (args as { readonly request: ViewerRequest }).request)
    .flatMap((request) => (request.kind === 'copy' ? [request.what] : []));

const drag = async (page: Page, from: Spot, to: Spot): Promise<void> => {
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(to.x, to.y, { steps: 4 });
  await page.mouse.up();
};

const at = (line: number, column: number): { readonly column: number; readonly offset: number } => ({
  column,
  offset: starts[line] ?? 0,
});

test.describe('negative cases', () => {
  test('a click selects nothing, and ⌘C copies nothing then', async ({ page }) => {
    await openOn(page);
    const { x, y } = await spotOf(page, 1, 3);

    await page.mouse.click(x, y);
    await page.keyboard.press('Meta+c');
    await settled(page);

    await expect(selected(page)).toHaveCount(0);
    expect(await copies(page)).toEqual([]);
  });

  test('the chords are the viewer’s: neither reaches the browser or the panels', async ({ page }) => {
    await openOn(page);
    await watchKeys(page);

    await page.keyboard.press('Meta+a');
    await page.keyboard.press('Meta+c');

    expect(await takenKeys(page)).toEqual(['a:true', 'c:true']);
    expect(await argsOf(page, 'run_command')).toEqual([]);
  });

  test('the button let go outside the window ends the drag', async ({ page }) => {
    await openOn(page);
    const from = await spotOf(page, 0, 2);
    await page.mouse.move(from.x, from.y);
    await page.mouse.down();
    await page.mouse.move(from.x, 900, { steps: 3 });
    await expect.poll(() => rows(page).evaluate((element) => element.scrollTop)).toBeGreaterThan(0);

    await page.mouse.up();
    await settled(page);
    const top = await rows(page).evaluate((element) => element.scrollTop);
    const drawn = await rows(page).innerHTML();
    await page.mouse.move(from.x, 300);
    await settled(page);

    expect(await rows(page).evaluate((element) => element.scrollTop)).toBe(top);
    expect(await rows(page).innerHTML()).toBe(drawn);
  });

  test('a new encoding takes the selection away', async ({ page }) => {
    await openOn(page);
    await drag(page, await spotOf(page, 0, 0), await spotOf(page, 1, 4));
    await expect(selected(page)).not.toHaveCount(0);

    await viewer(page).getByRole('combobox', { name: 'Encoding' }).selectOption('KOI8-R');

    await expect(selected(page)).toHaveCount(0);
  });
});

test.describe('positive cases', () => {
  // Past the pair of the emoji; in a later line of the screen when it wraps.
  for (const { column, how, wrap } of [
    { column: 400, how: 'wrapped', wrap: true },
    { column: 12, how: 'not wrapped', wrap: false },
  ]) {
    test(`a drag over rows sends its two places, ${how}`, async ({ page }) => {
      await openOn(page, wrap);

      await drag(page, await spotOf(page, 5, 4), await spotOf(page, 2, column));

      await expect(selected(page)).toHaveText([(LINES[2] ?? '').slice(column), LINES[3] ?? '', 'line']);
      await page.keyboard.press('Meta+c');
      await expect.poll(() => copies(page)).toEqual([{ from: at(5, 4), kind: 'text', to: at(2, column) }]);
    });
  }

  for (const { how, wrap } of [
    { how: 'wrapped', wrap: true },
    { how: 'not wrapped', wrap: false },
  ]) {
    test(`a press at an edge of a line is at that end in either direction of its text, ${how}`, async ({ page }) => {
      await openOn(page, wrap, SCRIPTS);

      const wanted: CopyWhat[] = [];
      let offset = 0;

      for (const [line, text] of SCRIPTS.entries()) {
        const { end, start } = await edgesOf(page, line, isRightToLeft(text));

        await drag(page, start, end);
        await expect(selected(page)).toHaveText([text]);
        await page.keyboard.press('Meta+c');

        wanted.push({ from: { column: 0, offset }, kind: 'text', to: { column: text.length, offset } });
        offset += new TextEncoder().encode(text).length + 1;
      }

      await expect.poll(() => copies(page)).toEqual(wanted);
    });

    test(`the selection is as high as the rows, with nothing between them, ${how}`, async ({ page }) => {
      const texts = ['first', ...SCRIPTS, `文字 😀 ${'e\u0301 goes on '.repeat(60)}`, '文字かな', '', 'last'];
      await openOn(page, wrap, texts);

      await page.keyboard.press('Meta+a');
      await expect(selected(page).first()).toBeVisible();

      const { bottom, gaps, top } = await rows(page).evaluate((element) => {
        const rects = [...element.querySelectorAll('.mk-text-selected')].flatMap((each) => [...each.getClientRects()]);
        const lines = [...new Map(rects.map((rect) => [Math.round(rect.top * 8), rect])).values()];
        const sides = lines.toSorted((one, other) => one.top - other.top);
        const drawn = [...element.querySelectorAll('.mk-text-row')].map((row) => row.getBoundingClientRect());

        return {
          bottom: (sides.at(-1)?.bottom ?? 0) - (drawn.at(-1)?.bottom ?? 0),
          // The empty row has a block of its own, so there the next one is a row away.
          gaps: sides.slice(1).map((rect, index) => rect.top - (sides[index]?.bottom ?? 0)),
          top: (sides[0]?.top ?? 0) - (drawn[0]?.top ?? 0),
        };
      });
      const line = await rows(page).evaluate((element) => Number.parseFloat(getComputedStyle(element).lineHeight));

      expect(top).toBeCloseTo(0, 1);
      expect(bottom).toBeCloseTo(0, 1);
      expect(gaps.map((gap) => Math.round(gap * 10) / 10)).toEqual([...gaps.slice(1).map(() => 0), line]);
    });
  }

  test('a drag past the edge goes on over a slide, and keeps where it began', async ({ page }) => {
    await openOn(page);
    const from = await spotOf(page, 1, 5);
    const first = rows(page).locator(`[data-offset="${String(starts[1])}"]`);
    const box = await rows(page).boundingBox();
    const bottom = (box?.y ?? 0) + (box?.height ?? 0);

    await page.mouse.move(from.x, from.y);
    await page.mouse.down();
    await page.mouse.move(from.x, bottom + 300, { steps: 3 });
    // The row it began in is drawn no more.
    await expect(first).toHaveCount(0, { timeout: 15_000 });
    await page.mouse.move(from.x, bottom - 60);
    await settled(page);
    await page.mouse.up();
    await settled(page);
    const last = await selected(page).last().textContent();
    await page.keyboard.press('Meta+c');

    await expect.poll(async () => (await copies(page)).length).toBe(1);
    const [what] = await copies(page);
    const { from: began, to } = what as Extract<CopyWhat, { readonly kind: 'text' }>;
    expect(began).toEqual(at(1, 5));
    expect(to.offset).toBeGreaterThan(starts[200] ?? 0);
    expect((LINES[starts.indexOf(to.offset)] ?? '').slice(0, to.column)).toBe(last);
  });

  test('a double click selects the word, a triple one the row, and ⇧ moves the end', async ({ page }) => {
    await openOn(page);
    const { x, y } = await spotOf(page, 3, 12);

    await page.mouse.dblclick(x, y);
    await expect(selected(page)).toHaveText(['the']);

    await page.mouse.click(x, y, { clickCount: 3 });
    await expect(selected(page)).toHaveText([LINES[3] ?? '']);

    const end = await spotOf(page, 5, 4);
    await page.keyboard.down('Shift');
    await page.mouse.click(end.x, end.y);
    await page.keyboard.up('Shift');
    await expect(selected(page)).toHaveText([LINES[3] ?? '', 'line']);
  });

  test('⌘A and ⌘C copy the whole file and say so', async ({ page }) => {
    await openOn(page);

    await page.keyboard.press('Meta+a');
    await page.keyboard.press('Meta+c');

    await expect(viewer(page).getByText('Copied.')).toBeVisible();
    expect(await copies(page)).toEqual([{ kind: 'all' }]);
  });

  test('a selection and what came of its copy on screen', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await openOn(page);
    await page.keyboard.press('Meta+f');
    await viewer(page).getByRole('searchbox', { name: 'Find' }).fill('goes');
    await page.keyboard.press('Enter');
    await expect(rows(page).locator('mark[data-current]')).toBeVisible();
    await drag(page, await spotOf(page, 1, 5), await spotOf(page, 6, 4));
    await page.keyboard.press('Meta+c');
    await expect(viewer(page).getByText('Copied.')).toBeVisible();
    await page.mouse.move(0, 0);
    await settled(page);

    await expect(page).toHaveScreenshot(['modern', 'viewer-copy-dark.png']);
  });
});
