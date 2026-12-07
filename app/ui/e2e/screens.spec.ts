import { expect, type Locator, type Page, test } from '@playwright/test';

import { pushEvent, windowed } from './core-mock';
import { appInfo, openFailed } from './fixtures/browse';
import { HUGE } from './fixtures/huge-folder';
import {
  confirmation,
  DEEP_SEGMENTS,
  emptyFolder,
  failedFolder,
  hugeFolder,
  hugeView,
  loadingFolder,
  LONG_NAMES,
  longNames,
  operationRunning,
  selection,
} from './fixtures/screens';
import { openBrowse, settled } from './open-browse';

const left = (page: Page): Locator => page.getByRole('region', { name: 'Left panel' });
const right = (page: Page): Locator => page.getByRole('region', { name: 'Right panel' });

// The header cells drawn (a column that gave way is `display: none`) and their boxes.
const headerBoxes = async (panel: Locator): Promise<readonly { name: string; width: number; x: number }[]> => {
  const cells = await panel.locator('.mk-columns > span').filter({ visible: true }).all();

  return Promise.all(
    cells.map(async (cell) => {
      const box = await cell.boundingBox();

      return { name: (await cell.textContent()) ?? '', width: box?.width ?? 0, x: box?.x ?? 0 };
    }),
  );
};

const expectDisjoint = async (panel: Locator): Promise<readonly string[]> => {
  const boxes = await headerBoxes(panel);

  boxes.forEach((box, index) => {
    expect(box.width).toBeGreaterThan(0);
    const next = boxes[index + 1];
    if (next !== undefined) {
      expect(box.x + box.width).toBeLessThanOrEqual(next.x + 0.5);
    }
  });

  return boxes.map((box) => box.name);
};

const gear = (page: Page): Locator => page.getByRole('button', { exact: true, name: 'Settings' });
const settings = (page: Page): Locator => page.getByRole('region', { name: 'Settings' });
const search = (page: Page): Locator => page.getByRole('searchbox', { name: 'Search settings' });

const openSettings = async (page: Page): Promise<void> => {
  await gear(page).click();
  await expect(settings(page)).toBeVisible();
  await expect(search(page)).toBeFocused();
};

const openDemoSection = async (page: Page): Promise<void> => {
  await page.getByRole('navigation', { name: 'Settings sections' }).getByRole('button', { name: /Demo/u }).click();
  await expect(page.getByRole('switch', { name: 'Demo flag' })).toBeVisible();
};

type Shadow = { readonly blur: number; readonly spread: number };

// The computed `box-shadow` of the element, or of one of its pseudo-elements (`''` for the element itself): every
// shadow's blur and spread. A computed shadow is `color x y blur spread`, with `inset` somewhere.
const shadowsOf = async (target: Locator, pseudo: '' | '::after' | '::before'): Promise<readonly Shadow[]> => {
  const value = await target.evaluate((element, which) => getComputedStyle(element, which).boxShadow, pseudo);

  if (value === 'none') {
    return [];
  }

  return value
    .replaceAll(/\([^)]*\)/gu, '')
    .split(',')
    .map((shadow) => {
      const lengths = shadow
        .split(/\s+/u)
        .filter((token) => token.endsWith('px'))
        .map((token) => Number.parseFloat(token));

      return { blur: lengths[2] ?? 0, spread: lengths[3] ?? 0 };
    });
};

// Where every glow sits: the element and its two pseudo-elements; the blur radii above 0 found there.
const blursAboveZero = async (target: Locator): Promise<readonly number[]> =>
  (await Promise.all((['', '::before', '::after'] as const).map((pseudo) => shadowsOf(target, pseudo))))
    .flatMap((shadows) => shadows.map((shadow) => shadow.blur))
    .filter((blur) => blur > 0);

// Every element under `root` whose transition or animation lasts: its tag and class.
const movingIn = (root: Locator): Promise<readonly string[]> =>
  root.locator('*').evaluateAll((elements) =>
    elements.flatMap((element) => {
      const style = getComputedStyle(element);
      const durations = `${style.transitionDuration},${style.animationDuration}`.split(',');

      return durations.every((duration) => duration.trim() === '0s')
        ? []
        : [`${element.tagName}.${element.getAttribute('class') ?? ''}`];
    }),
  );

const boxesOf = (page: Page): Promise<readonly string[]> =>
  page.evaluate(() =>
    ['.mk-settings-screen', '.mk-segment-indicator', '.mk-segment[aria-checked="true"]'].map((selector) => {
      const element = document.querySelector(selector);

      if (element === null) {
        throw new Error(`${selector} is not on the screen`);
      }
      const box = element.getBoundingClientRect();

      return `${selector} ${box.x} ${box.y} ${box.width} ${box.height}`;
    }),
  );

test.describe('negative cases', () => {
  test('under increased contrast nothing glows', async ({ page }) => {
    await openBrowse(page);
    const cursor = left(page).getByRole('option', { selected: true });
    await expect(cursor).toContainText('Documents');
    // The reading sees a glow when there is one: the cursor row glows before the media is set.
    expect(await blursAboveZero(cursor)).not.toEqual([]);

    await page.emulateMedia({ contrast: 'more' });

    expect(await blursAboveZero(cursor)).toEqual([]);

    await openSettings(page);
    await openDemoSection(page);
    const flag = page.getByRole('switch', { name: 'Demo flag' });
    await expect(flag).toBeChecked();
    expect(await blursAboveZero(flag)).toEqual([]);

    await page.getByRole('button', { name: 'Back to the panels' }).click();
    await pushEvent(page, confirmation('normal'));
    const primary = page
      .getByRole('dialog', { name: 'Move to the Trash' })
      .getByRole('button', { name: 'Move to the Trash' });
    await expect(primary).toHaveAttribute('data-variant', 'primary');
    expect(await blursAboveZero(primary)).toEqual([]);
  });

  test('under reduced motion nothing moves', async ({ page }) => {
    await openBrowse(page);
    await openSettings(page);
    // The reader sees a movement when there is one: the segment and the thumb move before the media is set.
    const before = await movingIn(settings(page));
    expect(before.some((element) => element.includes('mk-segment'))).toBe(true);
    await openDemoSection(page);
    expect((await movingIn(settings(page))).some((element) => element.includes('mk-switch-thumb'))).toBe(true);
    await page.getByRole('button', { name: 'Back to the panels' }).click();
    await expect(settings(page)).toBeHidden();

    await page.emulateMedia({ reducedMotion: 'reduce' });
    await openSettings(page);

    // The first frame read is the final one: nothing is on its way.
    const first = await boxesOf(page);
    await settled(page);
    expect(await boxesOf(page)).toEqual(first);
    expect(await movingIn(settings(page))).toEqual([]);

    await openDemoSection(page);

    expect(await movingIn(settings(page))).toEqual([]);
    await expect(settings(page).locator('.mk-switch-thumb')).toHaveCount(1);
  });
});

test.describe('positive cases', () => {
  test('under increased contrast the focus ring is still visible', async ({ page }) => {
    await page.emulateMedia({ contrast: 'more' });
    await openBrowse(page);

    await openSettings(page);

    const ring = await shadowsOf(search(page), '');
    expect(ring.some((shadow) => shadow.spread === 4)).toBe(true);
    expect(ring.map((shadow) => shadow.blur)).toEqual(ring.map(() => 0));
  });

  test('the main window under increased contrast looks the same', async ({ page }) => {
    await page.emulateMedia({ contrast: 'more' });
    await openBrowse(page);
    await expect(left(page).getByRole('option', { name: /notes/u })).toBeVisible();

    await expect(page).toHaveScreenshot(['modern', 'main-window-contrast-more.png']);
  });

  test('the selection and the inactive cursor look the same', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: selection() });
    await expect(left(page).locator('[data-selected]')).toHaveCount(2);
    await expect(right(page).getByRole('option', { selected: true })).toContainText('notes.txt');
    await expect(left(page).locator('.mk-status')).toHaveText('4 items, 2 selected');

    await expect(page).toHaveScreenshot(['modern', 'main-window-selection.png']);
  });

  test("the dry run's banner looks the same", async ({ page }) => {
    await openBrowse(page, { appInfo: { ...appInfo, build: { kind: 'dry-run' } } });

    await expect(page.getByRole('note')).toBeVisible();
    await expect(page).toHaveScreenshot(['modern', 'banner-dry-run.png']);
  });

  test("a sandbox's banner looks the same", async ({ page }) => {
    const build = { kind: 'sandbox', path: '/Users/me/Projects/childhood-commander/sandbox/demo' } as const;

    await openBrowse(page, { appInfo: { ...appInfo, build } });

    await expect(page.getByRole('note')).toBeVisible();
    await expect(page).toHaveScreenshot(['modern', 'banner-sandbox.png']);
  });

  test("the frame's notice looks the same", async ({ page }) => {
    await openBrowse(page);

    await pushEvent(page, openFailed);

    await expect(page.getByRole('status').filter({ hasText: 'You may not open that folder.' })).toBeVisible();
    await expect(page).toHaveScreenshot(['modern', 'main-window-notice.png']);
  });

  test('a confirmation looks the same', async ({ page }) => {
    await openBrowse(page);

    await pushEvent(page, confirmation('normal'));

    const dialog = page.getByRole('dialog', { name: 'Move to the Trash' });
    await expect(dialog.getByRole('listitem')).toHaveText(['Photos', 'notes.txt']);
    await expect(page).toHaveScreenshot(['modern', 'confirm.png']);
  });

  test('a dangerous confirmation looks the same', async ({ page }) => {
    await openBrowse(page);

    await pushEvent(page, confirmation('danger'));

    const dialog = page.getByRole('dialog', { name: 'Move to the Trash' });
    await expect(dialog.getByRole('button', { name: 'Move to the Trash' })).toHaveAttribute('data-variant', 'danger');
    await expect(page).toHaveScreenshot(['modern', 'confirm-danger.png']);
  });

  test('a running operation looks the same', async ({ page }) => {
    await openBrowse(page);

    await pushEvent(page, operationRunning);

    await expect(page.getByRole('progressbar', { name: '3 of 8 done' })).toBeVisible();
    await expect(page).toHaveScreenshot(['modern', 'progress.png']);
  });

  test('the main window looks the same', async ({ page }) => {
    await openBrowse(page);
    await expect(left(page).getByRole('option', { name: /notes/u })).toBeVisible();

    await expect(page).toHaveScreenshot(['modern', 'main-window.png']);
  });

  test('the empty folder looks the same', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: emptyFolder() });
    await expect(left(page).getByText('This folder is empty')).toBeVisible();

    await expect(page).toHaveScreenshot(['modern', 'empty-folder.png']);
  });

  test('the failed folder looks the same', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: failedFolder() });
    await expect(left(page).locator('.mk-list-message')).toHaveText('You may not open that folder.');
    await expect(left(page).getByRole('option')).toHaveCount(0);

    await expect(page).toHaveScreenshot(['modern', 'failed-folder.png']);
  });

  test('the loading folder looks the same', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: loadingFolder() });
    await expect(left(page)).toHaveAttribute('aria-busy', 'true');
    await expect(left(page).locator('.mk-status')).toHaveText('Loading...');
    await expect(left(page).getByRole('option')).toHaveCount(0);

    await expect(page).toHaveScreenshot(['modern', 'loading.png']);
  });

  test('the huge folder scrolled to row 50 000 looks the same', async ({ page }) => {
    await openBrowse(page, { showRows: windowed(HUGE.panel, hugeView(50_000)) }, { snapshot: hugeFolder(50_000) });
    const cursor = left(page).getByRole('option', { selected: true });
    await expect(cursor).toContainText('file-050000');
    await expect(cursor).toHaveAttribute('aria-posinset', '50001');
    await expect(left(page).locator('.mk-status')).toHaveText('100,000 items, 0 selected');
    await expect(page.locator('[data-placeholder]')).toHaveCount(0);

    await expect(page).toHaveScreenshot(['modern', 'huge-folder-middle.png']);
  });

  test('names that do not fit keep their extension and the long path collapses in the middle', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: longNames() });
    const rows = left(page).getByRole('option');
    await expect(rows).toHaveCount(LONG_NAMES.length + 1);

    for (const row of await rows.filter({ has: page.locator('.mk-entry-tail') }).all()) {
      const name = await row.locator('.mk-entry-name').boundingBox();
      const tail = await row.locator('.mk-entry-tail').boundingBox();
      const cell = await row.locator('.mk-cell-name').boundingBox();
      const stem = row.locator('.mk-entry-stem');

      expect(await stem.evaluate((element) => element.scrollWidth > element.clientWidth)).toBe(true);
      expect(tail).not.toBeNull();
      expect((tail?.x ?? 0) + (tail?.width ?? 0)).toBeLessThanOrEqual((cell?.x ?? 0) + (cell?.width ?? 0) + 0.5);
      expect(name?.width ?? 0).toBeLessThanOrEqual(cell?.width ?? 0);
      await expect(row.locator('.mk-entry-tail')).toBeVisible();
    }

    // The row drawn, not the hidden copy the bar measures.
    const path = left(page).getByRole('navigation', { name: 'Path' }).locator('.mk-path:not(.mk-path-copy)');
    await expect(path.getByText('…', { exact: true })).toBeVisible();
    await expect(path.getByRole('button', { name: 'Macintosh HD' })).toBeVisible();
    await expect(path.locator('.mk-path-current')).toHaveText(DEEP_SEGMENTS.at(-1) ?? '');
    expect(await path.locator('li').count()).toBeLessThan(DEEP_SEGMENTS.length);
    expect(await path.evaluate((list) => list.scrollWidth <= list.clientWidth)).toBe(true);

    await expect(page).toHaveScreenshot(['modern', 'long-names.png']);
  });
});

test.describe('the narrowest window', () => {
  test.use({ viewport: { height: 600, width: 900 } });

  test('no column overlaps and Extension hides first; the window looks the same', async ({ page }) => {
    await openBrowse(page);
    await expect(left(page).getByRole('option', { name: /notes/u })).toBeVisible();

    const names = await expectDisjoint(left(page));

    expect(names).toEqual(['Name', 'Size', 'Modified']);
    expect(await expectDisjoint(right(page))).toEqual(['Name', 'Size', 'Modified']);
    await expect(left(page).locator('.mk-columns > .mk-cell-ext')).toBeHidden();

    await expect(page).toHaveScreenshot(['modern', 'narrow-window.png']);
  });

  test('with the divider at 20 % no column overlaps', async ({ page }) => {
    await openBrowse(page, {}, { divider: 200 });
    await expect(left(page).getByRole('option', { name: /Documents/u })).toBeVisible();

    expect(await expectDisjoint(left(page))).toEqual(['Name']);
    expect(await expectDisjoint(right(page))).toEqual(['Name', 'Ext', 'Size', 'Modified']);
  });

  test('with the divider at 80 % no column overlaps', async ({ page }) => {
    await openBrowse(page, {}, { divider: 800 });
    await expect(left(page).getByRole('option', { name: /Documents/u })).toBeVisible();

    expect(await expectDisjoint(left(page))).toEqual(['Name', 'Ext', 'Size', 'Modified']);
    expect(await expectDisjoint(right(page))).toEqual(['Name']);
  });
});
