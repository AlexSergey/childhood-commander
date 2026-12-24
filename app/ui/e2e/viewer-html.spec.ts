import { expect, type Locator, type Page, test } from '@playwright/test';

import type { ViewerRequest, ViewerView } from '../src/ipc/bindings.generated';

import { htmlView } from '../src/test/fixtures';
import { pushEvent, viewing } from './core-mock';
import { browseSnapshot, NOTES, text } from './fixtures/browse';
import { argsOf, openBrowse, pressTab, settled } from './open-browse';

/** A page with scripts, which are left out of it. */
const shown: ViewerView = { ...htmlView, notes: [text('core.viewer.note.scripts')] };

const viewer = (page: Page): Locator => page.getByRole('region', { name: 'Viewer' });
const sheet = (page: Page): Locator => viewer(page).getByRole('document', { name: 'index.html' });
const sandboxed = (page: Page): Locator => viewer(page).locator('iframe');

/** What the window asked of the core about the viewer, but for the opening. */
const requests = async (page: Page): Promise<readonly ViewerRequest[]> =>
  (await argsOf(page, 'viewer'))
    .map((args) => (args as { readonly request: ViewerRequest }).request)
    .filter(({ kind }) => kind !== 'open');

type Box = { readonly bottom: number; readonly top: number; readonly width: number };

/** Where `part` lies, inside its border. */
const boxOf = (part: Locator): Promise<Box> =>
  part.evaluate((element) => {
    const top = element.getBoundingClientRect().top + element.clientTop;

    return { bottom: top + element.clientHeight, top, width: element.clientWidth };
  });

/** F3 on a page; its frame stays empty, as nobody answers for the channel here. */
const open = async (page: Page): Promise<void> => {
  await openBrowse(page, { moveCursor: null, viewer: viewing(shown) }, { snapshot: browseSnapshot({}, NOTES.id) });
  await expect(page.getByRole('region', { name: 'Left panel' }).getByRole('option', { selected: true })).toBeVisible();
  await page.keyboard.press('F3');
  await expect(sheet(page)).toBeFocused();
  await viewer(page).evaluate((element) => Promise.all(element.getAnimations().map((each) => each.finished)));
};

/** The same page anew, at another address. */
const showAnew = async (page: Page): Promise<void> => {
  const address = 'view://localhost/another/f/index.html';

  await pushEvent(page, {
    type: 'viewer-changed',
    viewer: { ...shown, body: { ...htmlView.body, address } as ViewerView['body'] },
  });
  await expect(sandboxed(page)).toHaveAttribute('src', address);
  await settled(page);
};

test.describe('negative cases', () => {
  test('Escape closes though the page that had the focus is shown anew', async ({ page }) => {
    await open(page);
    await pressTab(page);
    await expect(sandboxed(page)).toBeFocused();

    await showAnew(page);

    await expect(sheet(page)).toBeFocused();
    await page.keyboard.press('Escape');
    await expect(viewer(page)).toHaveCount(0);
  });

  test('a page shown anew takes the focus from nothing that has it', async ({ page }) => {
    await open(page);
    const close = viewer(page).getByRole('button', { name: 'Close' });
    await close.focus();

    await showAnew(page);

    await expect(close).toBeFocused();
  });

  for (const clickCount of [1, 2]) {
    test(`Escape closes after ${String(clickCount)} presses in the page`, async ({ page }) => {
      await open(page);

      await sandboxed(page).click({ clickCount });
      await settled(page);
      await expect(sheet(page)).toBeFocused();
      await page.keyboard.press('Escape');

      await expect(viewer(page)).toHaveCount(0);
      expect(await requests(page)).toEqual([{ kind: 'close' }]);
    });
  }

  test('Tab goes into the page and does not leave the viewer after it', async ({ page }) => {
    await open(page);

    await pressTab(page);
    await expect(sandboxed(page)).toBeFocused();
    await pressTab(page);
    await settled(page);

    const isInside = await viewer(page).evaluate((element) => element.contains(document.activeElement));
    expect(isInside).toBe(true);
  });
});

test.describe('positive cases', () => {
  test('⌘A after a press in the page goes to the page, and Escape closes after it', async ({ page }) => {
    await open(page);
    await sandboxed(page).click();
    await settled(page);
    await expect(sheet(page)).toBeFocused();
    await page.evaluate(() => {
      document.addEventListener(
        'focusin',
        ({ target }) => {
          document.body.dataset.went = (target as Element).tagName;
        },
        { once: true },
      );
    });

    await page.keyboard.press('Meta+a');
    await expect(sheet(page)).toBeFocused();
    await expect(page.locator('body')).toHaveAttribute('data-went', 'IFRAME');
    await page.keyboard.press('Escape');

    await expect(viewer(page)).toHaveCount(0);
  });

  test('a page stands under what was left out of it, and fills the rest', async ({ page }) => {
    await open(page);

    await expect(sandboxed(page)).toHaveAttribute('sandbox', '');
    await expect(viewer(page).getByRole('status', { name: 'Notes' })).toContainText('Scripts are never run.');
    const [notes, box, whole] = await Promise.all(
      [viewer(page).getByRole('status', { name: 'Notes' }), sandboxed(page), viewer(page)].map(boxOf),
    );

    expect(box?.top).toBeGreaterThanOrEqual(notes?.bottom ?? Infinity);
    expect(box?.bottom).toBeCloseTo(whole?.bottom ?? 0, 0);
    expect(box?.width).toBe(whole?.width);
  });
});
