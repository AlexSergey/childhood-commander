import { expect, type Page, test } from '@playwright/test';

import { settled } from './open-browse';
import { coloured, openSource, sourceRows } from './open-source';

/** The longest that the window's thread may be held, in milliseconds: a parser on it held it for seconds. */
const HELD = 1_000;

/** From now on `heldFor` tells the longest time between two turns of the window's thread. */
const watchThread = async (page: Page): Promise<void> => {
  await page.addInitScript(() => {
    let [last, longest, turns] = [performance.now(), 0, 0];
    const turn = (): void => {
      const now = performance.now();

      longest = Math.max(longest, now - last);
      last = now;
      turns += 1;
      Object.assign(window, { __held: Math.round(longest), __turns: turns });
      setTimeout(turn, 0);
    };

    window.addEventListener(
      'keydown',
      () => {
        [last, longest] = [performance.now(), 0];
      },
      { capture: true, once: true },
    );
    turn();
  });
};

const heldFor = (page: Page): Promise<number> => page.evaluate(() => (window as unknown as { __held: number }).__held);

const turnsOf = (page: Page): Promise<number> =>
  page.evaluate(() => (window as unknown as { __turns: number }).__turns);

/** The thread of the window comes round some more times, whatever else goes on. */
const goOn = async (page: Page): Promise<void> => {
  const from = await turnsOf(page);

  await expect.poll(() => turnsOf(page)).toBeGreaterThan(from + 100);
};

test.describe('negative cases', () => {
  for (const [what, language, texts] of [
    ['the digits that a parser takes seconds for', 'CMake', ['0'.repeat(3_999)]],
    ['two megabytes of tags that never end', 'HTML', Array.from({ length: 1_000 }, () => '<a>'.repeat(660))],
  ] as const) {
    test(`${what} leave the window free`, async ({ page }) => {
      await watchThread(page);
      await openSource(page, language, texts);
      await expect.poll(() => page.workers()).toHaveLength(1);
      await goOn(page);

      await page.keyboard.press('Escape');

      await expect(sourceRows(page)).toHaveCount(0);
      await expect.poll(() => page.workers()).toHaveLength(0);
      expect(await heldFor(page)).toBeLessThan(HELD);
    });
  }

  test('a window of rows with a thousand numbers each has the colours of some', async ({ page }) => {
    await watchThread(page);
    await openSource(page, 'JSON', ['[', ...Array.from({ length: 300 }, () => '1,'.repeat(995)), '1]']);

    await expect(coloured(page, 'number').first()).toBeAttached({ timeout: 20_000 });

    expect(await sourceRows(page).locator('[class*="tok-"]').count()).toBeLessThanOrEqual(20_000);
    expect(await heldFor(page)).toBeLessThan(HELD);
  });

  test('a parser that does not know a kind of word says nothing of it', async ({ page }) => {
    const { said } = await openSource(page, 'diff', ['--- a', '+++ b', '-old ', '+new  ', ' same']);

    await expect(coloured(page, 'inserted').first()).toBeAttached();

    expect(said).toEqual([]);
  });

  test('a worker that does not come leaves the text plain without a word', async ({ page }) => {
    const failed: string[] = [];

    page.on('pageerror', (error) => failed.push(error.message));
    await page.route('**/highlight-worker*.js', (route) =>
      route.fulfill({ body: 'throw new Error("broken");', contentType: 'text/javascript' }),
    );
    const { scripts } = await openSource(page, 'Rust', ['fn main() {}']);
    await expect.poll(() => scripts).toHaveLength(1);
    await settled(page);

    await expect(sourceRows(page)).toContainText('fn main() {}');
    await expect(coloured(page, 'keyword')).toHaveCount(0);
    expect(failed).toEqual([]);
  });
});

test.describe('positive cases', () => {
  test('a long table of a Markdown text has its colours', async ({ page }) => {
    await openSource(page, 'Markdown', [
      '# The crates',
      '',
      '| Crate | What |',
      '| --- | --- |',
      ...Array.from(
        { length: 400 },
        (_, index) => `| \`crate-${String(index)}\` | does **much** and more of the work |`,
      ),
    ]);

    await expect(coloured(page, 'heading').filter({ hasText: 'The crates' })).toHaveCount(1);
    await expect(coloured(page, 'strong').first()).toBeAttached();
  });

  test('colours that come later move nothing', async ({ page }) => {
    let go: () => void = () => undefined;
    const isTold = new Promise<void>((resolve) => {
      go = resolve;
    });

    await page.route('**/highlight-worker*.js', async (route) => {
      await isTold;
      await route.continue();
    });
    // Some lines wrap.
    await openSource(
      page,
      'Rust',
      Array.from(
        { length: 2_000 },
        (_, index) => `let a${String(index)} = "${'word '.repeat((index % 5) * 20)}"; // 😀`,
      ),
    );
    await sourceRows(page).hover();
    await page.mouse.wheel(0, 2_345);
    await expect.poll(() => sourceRows(page).evaluate((element) => element.scrollTop)).toBeGreaterThan(2_000);
    await settled(page);
    const laidOut = (): Promise<unknown> =>
      sourceRows(page).evaluate((element) => ({
        rows: [...element.querySelectorAll('.mk-text-row')].map((row) => {
          const { height, top } = row.getBoundingClientRect();

          return [height, top];
        }),
        scrollTop: element.scrollTop,
      }));
    const before = await laidOut();
    await expect(coloured(page, 'keyword')).toHaveCount(0);

    go();
    await expect(coloured(page, 'keyword').first()).toBeAttached();
    await settled(page);

    expect(await laidOut()).toEqual(before);
  });

  test('the end of a long line of numbers has its colours, and its start again', async ({ page }) => {
    // One window of rows, which is never sent anew, with many times the runs that are drawn at once.
    await openSource(page, 'JSON', ['[', ...Array.from({ length: 170 }, () => '1,'.repeat(4_096)), '1234567]']);
    const atTheEnd = coloured(page, 'number').getByText('1234567', { exact: true });
    await expect(coloured(page, 'number').first()).toBeAttached();
    await expect(atTheEnd).toHaveCount(0);

    await page.keyboard.press('End');
    await expect(atTheEnd).toBeInViewport();
    await page.keyboard.press('Home');
    await expect(coloured(page, 'punctuation').getByText('[', { exact: true })).toBeInViewport();

    expect(await sourceRows(page).locator('[class*="tok-"]').count()).toBeLessThanOrEqual(20_000);
    expect(page.workers()).toHaveLength(1);
  });

  test('the rows of each place gone to have their colours, by one worker', async ({ page }) => {
    const { scripts } = await openSource(
      page,
      'Rust',
      Array.from({ length: 5_000 }, (_, index) => `let a = ${String(index)};`),
    );

    for (const [key, number] of [
      ['End', '4999'],
      ['Home', '0'],
      ['End', '4999'],
    ] as const) {
      await page.keyboard.press(key);
      await expect(coloured(page, 'number').getByText(number, { exact: true })).toBeInViewport();
    }

    expect(scripts.filter((name) => name.includes('highlight-worker'))).toHaveLength(1);
    expect(page.workers()).toHaveLength(1);
    await page.keyboard.press('Escape');
    await expect.poll(() => page.workers()).toHaveLength(0);
  });
});
