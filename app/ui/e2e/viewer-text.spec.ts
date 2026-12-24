import { expect, type Locator, type Page, test } from '@playwright/test';

import { pushEvent, reading } from './core-mock';
import { browseSnapshot, NOTES } from './fixtures/browse';
import { textOfFile } from './fixtures/viewer';
import { argsOf, commandNames, openBrowse, settled } from './open-browse';
import { coloured, openSource, sourceRows, viewerSettingsOf } from './open-source';

const viewer = (page: Page): Locator => page.getByRole('region', { name: 'Viewer' });
const rows = (page: Page): Locator => viewer(page).getByRole('document', { name: 'notes.txt' });
const encodings = (page: Page): Locator => viewer(page).getByRole('combobox', { name: 'Encoding' });
const bar = (page: Page): Locator => viewer(page).getByRole('scrollbar', { name: 'Place in the file' });
const sideBar = (page: Page): Locator => viewer(page).getByRole('scrollbar', { name: 'Place in the lines' });
const cursor = (page: Page): Locator =>
  page.getByRole('region', { name: 'Left panel' }).getByRole('option', { selected: true });

// Some lines wrap, some are empty: no two windows have the same height.
const line = (index: number): string =>
  `line ${String(index)}${index % 7 === 0 ? ` ${'goes on '.repeat(40)}` : ''}${index % 11 === 0 ? '\tтекст 文字' : ''}`;
const LINES = Array.from({ length: 5_000 }, (_, index) => (index % 13 === 5 ? '' : line(index)));
const starts: number[] = [0];
for (const text of LINES) {
  starts.push((starts.at(-1) ?? 0) + new TextEncoder().encode(text).length + 1);
}

const openOn = async (page: Page, texts: readonly string[] = LINES, wrap = true, late = 0): Promise<void> => {
  await openBrowse(
    page,
    { answerQuestion: null, moveCursor: null, updateSetting: null, viewer: reading(textOfFile, texts, late) },
    { settings: viewerSettingsOf(wrap), snapshot: browseSnapshot({}, NOTES.id) },
  );
  await expect(cursor(page)).toBeVisible();
  await page.keyboard.press('F3');
  await expect(rows(page)).toBeFocused();
  // It comes in with a move: what is measured meanwhile is not where it stays.
  await viewer(page).evaluate((element) => Promise.all(element.getAnimations().map((each) => each.finished)));
};

type Top = { readonly index: number; readonly y: number };

/** The first row that is seen, by its line, and its height in the view. */
const topOf = async (page: Page): Promise<Top> => {
  const { offset, y } = await rows(page).evaluate((element) => {
    const from = element.getBoundingClientRect().top;
    const top = [...element.querySelectorAll('.mk-text-row')].find(
      (row) => row.getBoundingClientRect().bottom > from + 0.5,
    );

    return {
      offset: Number((top as HTMLElement | undefined)?.dataset.offset ?? -1),
      y: (top?.getBoundingClientRect().top ?? 0) - from,
    };
  });

  return { index: starts.indexOf(offset), y };
};

/** How far the rows are scrolled to the side. */
const sideOf = (page: Page): Promise<number> => rows(page).evaluate((element) => element.scrollLeft);

/** Where the text of a row lies, from the left of the rows. */
const spanOf = (page: Page, text: string): Promise<{ readonly from: number; readonly to: number }> =>
  rows(page).evaluate((element, wanted) => {
    const row = [...element.querySelectorAll('.mk-text-row')].find(
      (each) => each.lastElementChild?.textContent.startsWith(wanted) === true,
    );
    const range = document.createRange();
    range.selectNodeContents(row?.lastElementChild ?? element);
    const { left, right } = range.getBoundingClientRect();
    const start = element.getBoundingClientRect().left;

    return { from: left - start, to: right - start };
  }, text);

type Place = { readonly height: number; readonly width: number; readonly x: number; readonly y: number };

const placeOf = (drawn: Locator): Promise<Place> =>
  drawn.evaluate((element) => {
    const { height, width, x, y } = element.getBoundingClientRect();

    return { height, width, x, y };
  });

/** Steps of the wheel, down and now and then back. */
const STEPS = Array.from({ length: 400 }, (_, turn) => (turn % 80 < 60 ? 72 : -54));

/** How far the rows that are not wrapped are scrolled down the whole file. */
const depthOf = async (page: Page): Promise<number> => {
  const { index, y } = await topOf(page);

  return index * 18 - y;
};

type Box = { readonly height: number; readonly x: number; readonly y: number };

/** Where the bar lies; `x` is its middle. */
const boxOf = async (page: Page): Promise<Box> => {
  const box = await bar(page).boundingBox();

  if (box === null) {
    throw new Error('the bar is not drawn');
  }

  return { height: box.height, x: box.x + box.width / 2, y: box.y };
};

const yOf = (page: Page, index: number): Promise<number> =>
  rows(page).evaluate((element, offset) => {
    const row = element.querySelector(`[data-offset="${String(offset)}"]`);

    return (row?.getBoundingClientRect().top ?? Number.NaN) - element.getBoundingClientRect().top;
  }, starts[index]);

/** How far the rows are from their end, in pixels. */
const leftBelow = (page: Page): Promise<number> =>
  rows(page).evaluate((element) => element.scrollHeight - element.clientHeight - element.scrollTop);

// What a text of a language is shown with: a comment, words of the language, a string and a number on each screen.
const CODE = [
  '// The greeting of a panel.',
  'use std::path::Path;',
  '',
  "pub struct Greeting<'a> {",
  "    name: &'a str,",
  '    times: u32,',
  '}',
  '',
  'fn main() {',
  '    let greeting = Greeting { name: "world 😀", times: 3 };',
  '',
  '    for turn in 0..greeting.times {',
  '        println!("hello, {} ({turn})", greeting.name);',
  '    }',
  '}',
];

test.describe('negative cases', () => {
  test('a text of no language loads no parser and is not asked for', async ({ page }) => {
    const { scripts } = await openSource(page, null, CODE);

    await expect(sourceRows(page)).toContainText('fn main');
    await expect(coloured(page, 'keyword')).toHaveCount(0);
    expect(await commandNames(page)).not.toContain('read_viewer_text');
    expect(scripts).toEqual([]);
  });

  test('what looks like a page or hides itself is drawn as text', async ({ page }) => {
    const hostile = '<img src=x onerror="document.title=1"><script>document.title=2</script>';
    await openOn(page, [hostile, 'a\u202Egpj.exe\u202C', '\u001B[31mred']);

    await expect(rows(page)).toContainText(hostile);
    await expect(rows(page)).toContainText('a\uFFFDgpj.exe\uFFFD');
    await expect(rows(page)).toContainText('␛[31mred');
    await expect(rows(page).locator('img, script')).toHaveCount(0);
    await expect(bar(page)).toHaveCount(0);
  });

  test('the keys of the rows reach no panel', async ({ page }) => {
    await openOn(page);
    const before = (await commandNames(page)).filter((name) => name !== 'viewer');

    for (const key of ['ArrowDown', 'ArrowUp', 'PageDown', 'PageUp', 'End', 'Home', 'F8', 'Delete', 'Enter']) {
      await page.keyboard.press(key);
    }
    await settled(page);

    expect((await commandNames(page)).filter((name) => name !== 'viewer')).toEqual(before);
  });

  test('a line longer than the window breaks inside it', async ({ page }) => {
    await openOn(page, ['x'.repeat(16_000), 'y'.repeat(16_000), 'end']);

    expect(await rows(page).evaluate((element) => element.scrollWidth - element.clientWidth)).toBe(0);
    await page.keyboard.press('End');
    await expect.poll(() => leftBelow(page)).toBeLessThanOrEqual(1);
    await expect(rows(page).getByText('end')).toBeInViewport();
  });

  test('nothing below says that a line goes on when none does', async ({ page }) => {
    await openOn(page, ['short', 'lines'], false);
    await expect(sideBar(page)).toHaveCount(0);
    await expect(rows(page)).toHaveAttribute('data-wrapped', 'false');
  });

  test('wrapped lines have no bar below', async ({ page }) => {
    await openOn(page);
    await expect(bar(page)).toHaveCount(1);
    await expect(sideBar(page)).toHaveCount(0);
  });

  test('a right-to-left line that is not wrapped begins at the edge of the others', async ({ page }) => {
    await openOn(
      page,
      ['left to right', 'שלום עולם', 'مرحبا بالعالم', '... שלום', '12 left', 'x'.repeat(4_000)],
      false,
    );
    const { from } = await spanOf(page, 'left');

    for (const text of ['שלום', 'مرحبا', '... ש', '12', 'xxx']) {
      expect((await spanOf(page, text)).from).toBeCloseTo(from, 0);
    }
    const width = await rows(page).evaluate((element) => element.clientWidth);
    expect((await spanOf(page, 'שלום')).to).toBeLessThan(width);
  });

  test('the keys of the list of encodings reach neither the viewer nor a panel', async ({ page }) => {
    await openOn(page);
    await page.keyboard.press('e');
    await expect(encodings(page)).toBeFocused();
    const before = (await commandNames(page)).filter((name) => name !== 'viewer');

    // A letter goes to the encoding it begins: the list is the one that takes it.
    for (const key of ['w', 'm', '4', 'F8', 'Escape']) {
      await encodings(page).press(key);
    }
    await settled(page);

    await expect(rows(page)).toBeFocused();
    expect((await commandNames(page)).filter((name) => name !== 'viewer')).toEqual(before);
    const asked = (await argsOf(page, 'viewer')).slice(1).map((args) => JSON.stringify(args));
    expect(asked.filter((args) => !args.includes('"set-encoding"') && !args.includes('"show"'))).toEqual([]);
  });

  test('at rest nothing more is asked for', async ({ page }) => {
    await openOn(page);
    await page.keyboard.press('End');
    await expect(rows(page)).toContainText('line 4999');
    await settled(page);
    const asked = (await argsOf(page, 'viewer')).length;

    // Some frames, in each of which a scroll would be told of.
    await rows(page).evaluate(async () => {
      for (let turn = 0; turn < 20; turn += 1) {
        await new Promise((done) => requestAnimationFrame(done));
      }
    });

    expect(await argsOf(page, 'viewer')).toHaveLength(asked);
  });

  for (const [lines, height, wrap] of [
    [213, 4_000, false],
    // More than a window has.
    [300, 5_600, false],
    [430, 8_000, true],
  ] as const) {
    test(`a view of about ${String(lines)} lines comes to rest where it was put, and is scrolled on`, async ({
      page,
    }) => {
      await page.setViewportSize({ height, width: 1_280 });
      await openOn(page, LINES, wrap);
      const { height: length, x, y } = await boxOf(page);
      await page.mouse.click(x, y + length / 2);
      await expect.poll(async () => (await topOf(page)).index).toBeGreaterThan(1_000);
      await settled(page);
      const put = await topOf(page);
      const asked = (await argsOf(page, 'viewer')).length;

      await rows(page).evaluate(async () => {
        for (let turn = 0; turn < 20; turn += 1) {
          await new Promise((done) => requestAnimationFrame(done));
        }
      });
      expect(await topOf(page)).toEqual(put);
      expect(await argsOf(page, 'viewer')).toHaveLength(asked);
      expect(asked).toBeLessThanOrEqual(5);

      await rows(page).hover();
      for (const by of [180, 180, 180, -180, -180, -180]) {
        // A row that is held before and after.
        const index = (await topOf(page)).index + 50;
        const before = await yOf(page, index);
        await page.mouse.wheel(0, by);
        await expect.poll(() => yOf(page, index)).toBeCloseTo(before - by, 0);
        await settled(page);
      }
    });
  }

  // A step takes far longer in the high view.
  for (const { height, steps } of [
    { height: 700, steps: STEPS },
    { height: 5_600, steps: STEPS.slice(0, 160) },
  ]) {
    test(`no step of the wheel is lost while the rows slide in a view of ${String(height)} px`, async ({ page }) => {
      test.slow();
      await page.setViewportSize({ height, width: 1_280 });
      // Rows that come late, and a page that is busy as each scroll is told of.
      await openOn(page, LINES, false, 25);
      await rows(page).evaluate((element) => {
        element.addEventListener('scroll', () => {
          const end = performance.now() + 12;
          while (performance.now() < end);
        });
      });
      await rows(page).hover();
      const before = await depthOf(page);

      for (const [turn, by] of steps.entries()) {
        await page.mouse.wheel(0, by);
        // Now a frame apart, now less.
        await page.evaluate((wait) => new Promise((done) => setTimeout(done, wait)), (turn * 7) % 40);
      }

      const gone = steps.reduce((sum, by) => sum + by, 0);
      await expect.poll(() => depthOf(page)).toBeCloseTo(before + gone, 0);
    });
  }

  test('nothing is above the first row nor under the last one, after a jump too', async ({ page }) => {
    await openOn(page);
    await page.keyboard.press('End');
    await expect(rows(page).getByText('line 4999')).toBeInViewport();
    await rows(page).hover();
    await page.mouse.wheel(0, 2_000);
    await settled(page);
    expect(await leftBelow(page)).toBeLessThanOrEqual(1);
    await expect(rows(page).getByText('line 4999')).toBeInViewport();

    // Near the start by the bar: the rows lie in the middle of their sheet.
    const { height, x, y } = await boxOf(page);
    await page.mouse.click(x, y + height * 0.05);
    await expect.poll(async () => (await topOf(page)).index).toBeLessThan(400);
    await rows(page).hover();
    for (let turn = 0; turn < 60; turn += 1) {
      await page.mouse.wheel(0, -300);
      await settled(page);
      expect((await topOf(page)).y).toBeLessThanOrEqual(12);
    }
    expect(await topOf(page)).toEqual({ index: 0, y: 12 });
    await page.mouse.wheel(0, 100);

    await expect.poll(() => yOf(page, 0)).toBe(-88);
  });
});

test.describe('positive cases', () => {
  test('the colours of one language come under the policy of the app', async ({ page }) => {
    const { said, scripts } = await openSource(page, 'Rust', CODE);

    await expect(coloured(page, 'keyword').filter({ hasText: /^fn$/u })).toHaveCount(1);
    await expect(coloured(page, 'string').first()).toContainText('world 😀');
    await expect(coloured(page, 'comment')).toHaveText('// The greeting of a panel.');
    // The worker, what the parsers share and the one language: the others are not loaded.
    expect(scripts.filter((name) => name.includes('highlight-worker'))).toHaveLength(1);
    expect(scripts.length).toBeLessThanOrEqual(4);
    expect(said).toEqual([]);
    expect((await commandNames(page)).filter((name) => name === 'read_viewer_text')).toHaveLength(1);
  });

  for (const wrap of [true, false]) {
    test(`the row at the top stays at its height when the window slides, ${wrap ? 'wrapped' : 'not wrapped'}`, async ({
      page,
    }) => {
      await openOn(page, LINES, wrap);
      const windowStart = (): Promise<number> =>
        rows(page).evaluate((element) => Number((element.querySelector('.mk-text-row') as HTMLElement).dataset.offset));

      // As the web view scrolls: no more than one frame's worth at a time, and what is drawn is looked at at once.
      const jumps = await rows(page).evaluate(async (element) => {
        const found: number[] = [];
        const frame = (): Promise<unknown> => new Promise((done) => requestAnimationFrame(done));

        for (let turn = 0; turn < 400; turn += 1) {
          const from = element.getBoundingClientRect().top;
          const top = [...element.querySelectorAll('.mk-text-row')].find(
            (row) => row.getBoundingClientRect().bottom > from,
          ) as HTMLElement;
          const before = top.getBoundingClientRect().top;

          element.scrollTop += 37;
          await frame();
          const now = element.querySelector(`[data-offset="${top.dataset.offset ?? ''}"]`);

          if (now !== null) {
            found.push(Math.abs(now.getBoundingClientRect().top - before + 37));
          } else {
            found.push(Number.POSITIVE_INFINITY);
          }
        }

        return found;
      });

      expect(await windowStart()).toBeGreaterThan(0);
      expect(Math.max(...jumps)).toBeLessThanOrEqual(1);
    });
  }

  test('the wheel goes through 2 000 rows, each of them met in order', async ({ page }) => {
    await openOn(page);
    await rows(page).hover();
    let last = (await topOf(page)).index;
    const height = await rows(page).evaluate((element) => element.clientHeight);

    while (last < 2_000) {
      await page.mouse.wheel(0, height - 40);
      await expect.poll(async () => (await topOf(page)).index).toBeGreaterThan(last);
      await settled(page);
      const { index } = await topOf(page);
      // A view holds fewer rows than this: none is passed over.
      expect(index - last).toBeLessThanOrEqual(Math.ceil(height / 18));
      last = index;
    }
  });

  test('End, Home, the arrows and the page keys', async ({ page }) => {
    await openOn(page);

    await page.keyboard.press('End');
    await expect(rows(page).getByText('line 4999')).toBeInViewport();
    expect(await leftBelow(page)).toBeLessThanOrEqual(1);
    await expect(bar(page)).toHaveAttribute('aria-valuenow', '100');
    await page.keyboard.press('Home');
    await expect.poll(async () => (await topOf(page)).index).toBe(0);
    await expect(bar(page)).toHaveAttribute('aria-valuenow', '0');

    const before = await yOf(page, 3);
    await page.keyboard.press('ArrowDown');
    expect(before - (await yOf(page, 3))).toBeCloseTo(18);
    await viewer(page).getByRole('tab', { name: 'Text' }).focus();
    await page.keyboard.press('PageDown');
    const height = await rows(page).evaluate((element) => element.clientHeight);
    expect(before - (await yOf(page, 3))).toBeCloseTo(height);
  });

  test('a drag of the bar goes anywhere and the bar and the text agree', async ({ page }) => {
    await openOn(page);
    const box = await boxOf(page);

    await page.mouse.move(box.x, box.y + 5);
    await page.mouse.down();
    await page.mouse.move(box.x, box.y + box.height / 2, { steps: 10 });
    await settled(page);
    await expect.poll(async () => (await topOf(page)).index).toBeGreaterThan(2_200);
    expect((await topOf(page)).index).toBeLessThan(2_800);
    const held = Number(await bar(page).getAttribute('aria-valuenow'));
    await page.mouse.up();
    expect(Math.abs(Number(await bar(page).getAttribute('aria-valuenow')) - held)).toBeLessThanOrEqual(1);

    await page.mouse.click(box.x, box.y + box.height - 1);
    await expect(rows(page).getByText('line 4999')).toBeInViewport();
    await expect(rows(page)).toBeFocused();
  });

  test('another encoding is chosen by the keys, and the place stays', async ({ page }) => {
    await openOn(page);
    await page.keyboard.press('PageDown');
    const before = await topOf(page);

    await page.keyboard.press('e');
    await expect(encodings(page)).toBeFocused();
    // The list itself is the system's: a browser that is driven chooses in it so.
    await encodings(page).selectOption('KOI8-R');
    await expect(encodings(page)).toHaveValue('KOI8-R');
    await encodings(page).press('Escape');

    await expect(rows(page)).toBeFocused();
    expect(await argsOf(page, 'viewer')).toContainEqual({
      request: { encoding: 'KOI8-R', kind: 'set-encoding', viewer: textOfFile.viewer },
    });
    expect(await topOf(page)).toEqual(before);
  });

  test('w turns the wrap over: the row at the top stays, and long lines go to the side', async ({ page }) => {
    await openOn(page);
    await page.keyboard.press('PageDown');
    await page.keyboard.press('PageDown');
    const before = await topOf(page);

    await page.keyboard.press('w');
    await expect
      .poll(() => argsOf(page, 'update_setting'))
      .toEqual([{ update: { key: 'core.viewer.wrap', value: false } }]);
    await pushEvent(page, { key: 'core.viewer.wrap', type: 'setting-changed', value: false });
    await expect(rows(page)).toHaveAttribute('data-wrapped', 'false');
    expect((await topOf(page)).index).toBe(before.index);

    // The numbers stay at the edge.
    const number = rows(page).getByText(String(before.index + 2), { exact: true });
    const x = (await number.boundingBox())?.x;
    await rows(page).evaluate((element) => {
      element.scrollLeft = 600;
    });
    expect(await rows(page).evaluate((element) => element.scrollLeft)).toBe(600);
    expect((await number.boundingBox())?.x).toBe(x);
    expect((await topOf(page)).index).toBe(before.index);

    await page.keyboard.press('w');
    await expect
      .poll(async () => (await argsOf(page, 'update_setting')).at(-1))
      .toEqual({
        update: { key: 'core.viewer.wrap', value: true },
      });
    await pushEvent(page, { key: 'core.viewer.wrap', type: 'setting-changed', value: true });
    await expect(rows(page)).toHaveAttribute('data-wrapped', 'true');
    expect((await topOf(page)).index).toBe(before.index);
  });

  test('a line that goes on to the side is told by a bar, clear of the last row and of the place in the file', async ({
    page,
  }) => {
    await openOn(page, LINES, false);
    const side = await placeOf(sideBar(page));
    const place = await placeOf(bar(page));
    expect(side.x + side.width).toBeLessThanOrEqual(place.x);
    // No character lies under the bar of the place, however far the text is scrolled.
    const text = await placeOf(rows(page));
    expect(text.x + text.width).toBeLessThanOrEqual(place.x);

    const y = side.y + side.height / 2;
    await page.mouse.move(side.x + 10, y);
    await page.mouse.down();
    await page.mouse.move(side.x + side.width - 1, y, { steps: 5 });
    await page.mouse.up();
    await expect(sideBar(page)).toHaveAttribute('aria-valuenow', '100');
    expect(await rows(page).evaluate((e) => e.scrollWidth - e.clientWidth - e.scrollLeft)).toBeLessThanOrEqual(1);

    await page.keyboard.press('End');
    const last = await placeOf(rows(page).getByText('line 4999'));
    expect(last.y + last.height).toBeLessThanOrEqual(side.y);
  });

  test('⌥→ and ⌥← go to the end and the start of the widest line in sight', async ({ page }) => {
    // The widest of the file is far below.
    const texts = Array.from(
      { length: 200 },
      (_, index) => `${String(index)} ${'a '.repeat(index === 190 ? 4_000 : 0)}`,
    );
    texts[3] = `wide ${'b '.repeat(600)}end`;
    await openOn(page, texts, false);

    await page.keyboard.press('Alt+ArrowRight');
    const width = await rows(page).evaluate((element) => element.clientWidth);
    expect((await spanOf(page, 'wide')).to).toBeCloseTo(width, 0);
    await expect(sideBar(page)).not.toHaveAttribute('aria-valuenow', '100');
    await page.keyboard.press('Alt+ArrowLeft');

    expect(await sideOf(page)).toBe(0);
    await expect(sideBar(page)).toHaveAttribute('aria-valuenow', '0');
  });

  test('the place to the side stays while the window slides over shorter lines', async ({ page }) => {
    const texts = Array.from({ length: 3_000 }, (_, index) =>
      index < 20 ? 'wide '.repeat(1_000) : `line ${String(index)}`,
    );
    await openOn(page, texts, false);
    await rows(page).evaluate((element) => {
      element.scrollLeft = 5_000;
    });
    await settled(page);

    await page.keyboard.press('End');
    await expect(rows(page)).toContainText('line 2999');
    await settled(page);

    expect(await sideOf(page)).toBe(5_000);
    await page.keyboard.press('Alt+ArrowLeft');
    await expect(rows(page).getByText('line 2999')).toBeInViewport();
    await expect(sideBar(page)).toHaveCount(0);
  });

  test('the place is kept while the info is shown', async ({ page }) => {
    await openOn(page);
    await page.keyboard.press('End');
    await expect(rows(page).getByText('line 4999')).toBeInViewport();
    await page.keyboard.press('PageUp');
    await settled(page);
    const before = await topOf(page);

    await viewer(page).getByRole('tab', { name: 'Info' }).click();
    await expect(viewer(page).getByRole('definition').first()).toBeVisible();
    await viewer(page).getByRole('tab', { name: 'Text' }).click();
    // The info is a document of the same name.
    await expect(rows(page)).toContainText('line 4999');

    expect(await topOf(page)).toEqual(before);
  });

  test('a source text on screen', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await openSource(page, 'Rust', CODE);
    await expect(coloured(page, 'comment')).toHaveCount(1);
    await page.mouse.move(0, 0);
    await settled(page);

    await expect(page).toHaveScreenshot(['modern', 'viewer-text-code.png']);
  });

  test('a text in the middle of its file on screen', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await openOn(page);
    const box = await boxOf(page);
    await page.mouse.click(box.x, box.y + box.height / 3);
    await expect.poll(async () => (await topOf(page)).index).toBeGreaterThan(1_000);
    await page.mouse.move(0, 0);
    await settled(page);

    await expect(page).toHaveScreenshot(['modern', 'viewer-text-dark.png']);
  });

  test('long lines that are not wrapped on screen', async ({ page }) => {
    await openOn(page, LINES, false);
    await rows(page).evaluate((element) => {
      element.scrollLeft = 200;
    });
    await settled(page);

    await expect(page).toHaveScreenshot(['modern', 'viewer-text-not-wrapped.png']);
  });
});
