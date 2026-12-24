import { expect, type Locator, type Page, test } from '@playwright/test';

import type { ViewerRequest, ViewerView } from '../src/ipc/bindings.generated';

import { textBody } from '../src/test/fixtures';
import { pushEvent, viewing } from './core-mock';
import { browseSnapshot, NOTES } from './fixtures/browse';
import { everyBlock, longDocument, webImages, wideCode } from './fixtures/documents';
import { argsOf, openBrowse, settled } from './open-browse';

/** The longest that the window may be held on the way to a far heading, in milliseconds. */
const HELD = 500;

const viewer = (page: Page): Locator => page.getByRole('region', { name: 'Viewer' });
const sheet = (page: Page): Locator => viewer(page).getByRole('document', { name: 'notes.txt' });
const outline = (page: Page): Locator => viewer(page).getByRole('listbox', { name: 'Outline' });

const requests = async (page: Page): Promise<readonly ViewerRequest[]> =>
  (await argsOf(page, 'viewer')).map((args) => (args as { readonly request: ViewerRequest }).request);

const open = async (page: Page, view: ViewerView = everyBlock): Promise<void> => {
  await openBrowse(
    page,
    { answerQuestion: null, moveCursor: null, updateSetting: null, viewer: viewing(view) },
    { snapshot: browseSnapshot({}, NOTES.id) },
  );
  await expect(page.getByRole('region', { name: 'Left panel' }).getByRole('option', { selected: true })).toBeVisible();
  await page.keyboard.press('F3');
  await expect(sheet(page)).toBeFocused();
  await viewer(page).evaluate((element) => Promise.all(element.getAnimations().map((each) => each.finished)));
};

const topOf = (page: Page): Promise<number> => sheet(page).evaluate((element) => element.scrollTop);

/** Waits until a document that is being drawn towards a place would have got there. */
const atRest = (page: Page): Promise<void> =>
  page.evaluate(
    () =>
      new Promise((resolve) => {
        let left = 120;
        const turn = (): void => {
          left -= 1;
          if (left === 0) {
            resolve();
          } else {
            requestAnimationFrame(turn);
          }
        };

        turn();
      }),
  );

type Way = { readonly held: number; readonly took: number };

/**
 * Enter in the outline, and what its page itself saw until the document was scrolled and painted: the longest time
 * between two turns of its thread, and all of it. What the test asks of so large a page would hold it as well.
 */
const goFar = (page: Page): Promise<Way> =>
  sheet(page).evaluate(
    (element) =>
      new Promise<Way>((resolve) => {
        const begun = performance.now();
        let [held, last, turnsLeft] = [0, begun, 3];
        const turn = (): void => {
          const now = performance.now();

          held = Math.max(held, now - last);
          last = now;
          turnsLeft -= element.scrollTop > 0 ? 1 : 0;
          if (turnsLeft === 0) {
            resolve({ held: Math.round(held), took: Math.round(now - begun) });
          } else {
            requestAnimationFrame(turn);
          }
        };

        document.activeElement?.dispatchEvent(
          new KeyboardEvent('keydown', { bubbles: true, cancelable: true, key: 'Enter' }),
        );
        turn();
      }),
  );

test.describe('negative cases', () => {
  test('no request leaves the page while a document with images on the web is shown', async ({ page }) => {
    await open(page, webImages);
    const asked: string[] = [];
    page.on('request', (request) => {
      asked.push(request.url());
    });

    await page.keyboard.press('End');
    await settled(page);

    await expect(viewer(page).getByText('2 images on the web are not loaded.')).toBeVisible();
    await expect(sheet(page).getByText('A chart')).toBeVisible();
    await expect(sheet(page).getByText('<img src="https://example.com/x.png" onerror="alert(1)">')).toBeVisible();
    await expect(sheet(page).locator('img, a, iframe, script, style')).toHaveCount(0);
    expect(asked.filter((url) => !url.startsWith('http://localhost'))).toEqual([]);
  });

  test('a document of 20 000 blocks is not drawn whole', async ({ page }) => {
    await open(page, longDocument);

    expect(await sheet(page).locator('p').count()).toBeLessThan(200);
    await expect(sheet(page).getByText('Paragraph 19999 ')).toHaveCount(0);
  });

  test('its keys reach no panel, and a press beside a link follows none', async ({ page }) => {
    await open(page);

    for (const key of ['ArrowDown', 'PageDown', 'End', 'ArrowRight', 'Home', 'ArrowLeft', 'Enter', 'Meta+l']) {
      await page.keyboard.press(key);
    }
    await sheet(page).getByText('two days').click();
    await settled(page);

    expect([await argsOf(page, 'move_cursor'), await argsOf(page, 'open_entry')]).toEqual([[], []]);
    expect((await requests(page)).map(({ kind }) => kind)).toEqual(['open']);
    await expect(sheet(page)).toBeFocused();
  });

  test('⌘C with a part selected asks the core for nothing', async ({ page }) => {
    await open(page);
    await sheet(page).getByText('The sea is where the road ends.').click({ clickCount: 3 });
    expect(await page.evaluate(() => window.getSelection()?.toString())).toContain('The sea is where the road ends.');

    await page.keyboard.press('Meta+c');
    await settled(page);

    expect((await requests(page)).map(({ kind }) => kind)).toEqual(['open']);
  });
});

test.describe('one wish at a time', () => {
  test('after the outline and a scroll another mode gives the place left', async ({ page }) => {
    await open(page, longDocument);
    await page.keyboard.press('o');
    await expect(outline(page)).toBeFocused();
    for (let step = 0; step < 3; step += 1) {
      await page.keyboard.press('ArrowDown');
    }
    await page.keyboard.press('Enter');
    await expect(sheet(page).getByRole('heading', { name: 'Chapter 4' })).toBeInViewport();
    await settled(page);
    await sheet(page).evaluate((element) => {
      element.scrollTop = 200;
    });
    await settled(page);

    await page.keyboard.press('4');
    await expect(sheet(page).locator('p')).toHaveCount(0);
    await page.keyboard.press('1');
    await expect(sheet(page).getByText('Paragraph 1 ').first()).toBeAttached();
    await atRest(page);

    expect(await topOf(page)).toBe(200);
  });

  test('End and then Home is at the top', async ({ page }) => {
    await open(page, longDocument);

    await page.keyboard.press('End');
    await page.keyboard.press('Home');
    await atRest(page);

    expect(await topOf(page)).toBe(0);
    await expect(sheet(page).getByText('Paragraph 19999 ')).toHaveCount(0);
  });
});

test.describe('positive cases', () => {
  test('wide code is scrolled sideways by the keys, and the page is not', async ({ page }) => {
    await open(page, wideCode);
    const code = sheet(page).getByRole('group', { name: 'Code' });
    await page.keyboard.press('Tab');
    await expect(code).toBeFocused();

    await page.keyboard.press('ArrowRight');
    await expect.poll(() => code.evaluate((element) => element.scrollLeft)).toBeGreaterThan(0);
    await page.keyboard.press('ArrowLeft');
    await expect.poll(() => code.evaluate((element) => element.scrollLeft)).toBe(0);
    await page.keyboard.press('ArrowLeft');
    await atRest(page);

    expect(await sheet(page).evaluate((element) => [element.scrollLeft, element.scrollTop])).toEqual([0, 0]);
    expect((await requests(page)).map(({ kind }) => kind)).toEqual(['open']);
  });

  test('Home and End in wide code scrolled sideways are those of the page', async ({ page }) => {
    await open(page, wideCode);
    const code = sheet(page).getByRole('group', { name: 'Code' });
    await page.keyboard.press('Tab');
    await expect(code).toBeFocused();
    await page.keyboard.press('ArrowRight');
    await atRest(page);

    await page.keyboard.press('End');
    await expect(sheet(page).getByText('Paragraph 39')).toBeInViewport();
    await page.keyboard.press('Home');
    await atRest(page);

    expect(await topOf(page)).toBe(0);
    expect(await code.evaluate((element) => element.scrollLeft)).toBeGreaterThan(0);
  });

  test('code that has the focus keeps it when the window grows, and the keys are the page’s', async ({ page }) => {
    await page.setViewportSize({ height: 500, width: 500 });
    await open(page, {
      ...wideCode,
      body:
        wideCode.body.kind === 'markdown'
          ? {
              ...wideCode.body,
              document: {
                ...wideCode.body.document,
                blocks: [
                  { kind: 'code', language: null, text: 'code of some width '.repeat(4) },
                  ...wideCode.body.document.blocks.slice(1),
                ],
              },
            }
          : wideCode.body,
    });
    const code = sheet(page).getByRole('group', { name: 'Code' });
    await page.keyboard.press('Tab');
    await expect(code).toBeFocused();

    await page.setViewportSize({ height: 500, width: 1_600 });
    await expect
      .poll(() =>
        sheet(page)
          .locator('pre')
          .evaluate((element) => element.scrollWidth <= element.clientWidth),
      )
      .toBe(true);
    await settled(page);

    await expect(code).toBeFocused();
    await page.keyboard.press('End');
    await expect(sheet(page).getByText('Paragraph 39')).toBeInViewport();
  });

  test('Escape hides the outline and then closes the viewer', async ({ page }) => {
    await open(page);
    await page.keyboard.press('o');
    await expect(outline(page)).toBeFocused();

    await page.keyboard.press('Escape');
    await expect(outline(page)).toHaveCount(0);
    await expect(sheet(page)).toBeFocused();
    await page.keyboard.press('Escape');

    await expect(viewer(page)).toHaveCount(0);
  });

  test('a long document is scrolled to its end', async ({ page }) => {
    test.slow();
    await open(page, longDocument);

    await sheet(page).hover();
    for (let step = 0; step < 20; step += 1) {
      const before = await sheet(page).evaluate((element) => element.scrollHeight);

      // A wheel that comes as the page grows goes to its old end only: a hand rolls it again after a moment.
      await expect(async () => {
        await page.mouse.wheel(0, 100_000);
        await expect
          .poll(() => sheet(page).evaluate((element) => element.scrollHeight), { timeout: 1_000 })
          .toBeGreaterThan(before);
      }).toPass({ timeout: 10_000 });
    }
    await page.keyboard.press('End');

    await expect(sheet(page).getByText('Paragraph 19999 ')).toBeInViewport({ timeout: 30_000 });
  });

  test('the outline goes to a far heading by the keys, and the window is not held', async ({ page }) => {
    await open(page, longDocument);
    await page.keyboard.press('o');
    await expect(outline(page)).toBeFocused();
    await page.keyboard.press('End');
    await expect(outline(page).getByRole('option', { selected: true })).toHaveText('Chapter 200');

    const { held, took } = await goFar(page);

    await expect(sheet(page).getByRole('heading', { name: 'Chapter 200' })).toBeInViewport({ ratio: 1 });
    test.info().annotations.push({ description: `held ${String(held)} ms, there in ${String(took)} ms`, type: 'far' });
    expect(held).toBeLessThan(HELD);
    await expect(outline(page)).toHaveCount(0);
    await expect(sheet(page)).toBeFocused();
  });

  test('its place is kept over another mode', async ({ page }) => {
    await open(page, longDocument);
    await sheet(page).evaluate((element) => {
      element.scrollTop = 1_500;
    });
    await settled(page);
    const before = await topOf(page);
    expect(before).toBe(1_500);

    await page.keyboard.press('4');
    await expect(sheet(page).locator('p')).toHaveCount(0);
    await page.keyboard.press('1');

    await expect.poll(() => topOf(page)).toBe(before);
  });

  test('⌘F shows the text and opens the bar there', async ({ page }) => {
    await open(page);

    await page.keyboard.press('Meta+f');
    await expect.poll(async () => (await requests(page)).at(-1)).toEqual({ kind: 'set-mode', mode: 'text', viewer: 1 });
    await settled(page);
    await pushEvent(page, {
      type: 'viewer-changed',
      viewer: { ...everyBlock, body: textBody(), mode: 'text' },
    });

    await expect(viewer(page).getByRole('searchbox', { name: 'Find' })).toBeFocused();
  });

  test('the mark of a footnote has no gap beside it, and what is pressed is wider than its label', async ({ page }) => {
    await open(page);

    const [label, button] = await sheet(page)
      .locator('[data-footnote-mark]')
      .evaluate((element) => {
        const parent = element.parentElement;
        const range = document.createRange();
        range.selectNodeContents(parent?.firstElementChild ?? element);

        return [
          (parent?.getBoundingClientRect().width ?? 0) - range.getBoundingClientRect().width,
          element.getBoundingClientRect().width - (parent?.getBoundingClientRect().width ?? 0),
        ];
      });

    expect(label).toBeCloseTo(0, 1);
    expect(button).toBeGreaterThan(2);
  });

  test('a footnote is gone to and back from, and Tab reaches the summary', async ({ page }) => {
    await page.setViewportSize({ height: 500, width: 1_000 });
    await open(page);

    await sheet(page).getByRole('button', { name: '1' }).first().click();
    await expect(sheet(page).getByText('Counted by a watch.')).toBeInViewport();
    await sheet(page).getByRole('button', { name: '1' }).last().click();
    await expect(sheet(page).getByText('two days')).toBeInViewport();

    await sheet(page).locator('summary').focus();
    await page.keyboard.press('Enter');
    await expect(sheet(page).getByText('Bread, cheese and two apples.')).toBeVisible();
    await page.keyboard.press('Tab');
    await expect(sheet(page).getByRole('button', { name: '1' }).last()).toBeFocused();
  });

  for (const scheme of ['light', 'dark'] as const) {
    test(`a document and its outline, in the ${scheme} system`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: scheme });
      await page.setViewportSize({ height: 1_500, width: 1_200 });
      await open(page);
      await expect(sheet(page).locator('.tok-keyword').first()).toBeVisible();
      await expect(sheet(page).getByRole('img', { name: 'Two hills under a sun' })).toBeVisible();
      await settled(page);
      await expect(page).toHaveScreenshot(['modern', `viewer-markdown-${scheme}.png`]);

      await page.keyboard.press('o');
      await expect(outline(page)).toBeFocused();
      await settled(page);

      await expect(page).toHaveScreenshot(['modern', `viewer-markdown-outline-${scheme}.png`]);
    });
  }
});
