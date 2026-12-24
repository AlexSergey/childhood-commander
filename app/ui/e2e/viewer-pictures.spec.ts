import { expect, type Locator, type Page, test } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

import type { ViewerView } from '../src/ipc/bindings.generated';

import { viewerSettings } from '../src/test/fixtures';
import { browsing, type FolderPicture, pushEvent, viewing } from './core-mock';
import { browseSnapshot, entry, NOTES, panelView, settingsWithDivider } from './fixtures/browse';
import { asked, questions } from './fixtures/questions';
import { brokenName, pictureOf } from './fixtures/viewer';
import { argsOf, openBrowse } from './open-browse';

/** A picture of fixtures/viewer/pictures as the address the mock gives for it. */
const dataOf = (name: string, media: string): string => {
  const bytes = readFileSync(fileURLToPath(new URL(`../../../fixtures/viewer/pictures/${name}`, import.meta.url)));

  return `data:${media};base64,${bytes.toString('base64')}`;
};

// 1200 × 800: red, green and blue quarters and a clear one.
const PHOTO = pictureOf(dataOf('picture.png', 'image/png'));
// 48 × 32 as it is stored, black on the left; it says that it stands turned to the right.
const TURNED = pictureOf(dataOf('picture.jpg', 'image/jpeg'), 'photo.jpg');

const viewer = (page: Page): Locator => page.getByRole('region', { name: 'Viewer' });
const picture = (page: Page, name = 'photo.png'): Locator =>
  viewer(page).getByRole('img', { name: `Picture: ${name}` });

// Three pictures of one folder, their rows after a text's.
const NAMES = ['a.png', 'b.png', 'c.png'] as const;
const ROWS = NAMES.map((name, at) => entry(10 + at, 'file', name, { extension: 'png' }));
const folderAt = (at: number): ReturnType<typeof panelView> =>
  panelView({ cursor: 10 + at, entries: [NOTES, ...ROWS] });
const FOLDER: readonly FolderPicture[] = NAMES.map((name, at) => ({
  panel: folderAt(at),
  view: pictureOf(dataOf(at === 1 ? 'picture.webp' : 'picture.png', at === 1 ? 'image/webp' : 'image/png'), name),
}));

const place = (page: Page): Locator => viewer(page).getByRole('status').filter({ hasText: ' of ' });

/** Opens the first picture of the folder, three seconds for each in a slideshow. */
const openFolder = async (page: Page): Promise<void> => {
  const settings = settingsWithDivider(500);

  await openBrowse(
    page,
    { moveCursor: null, viewer: browsing(FOLDER) },
    {
      settings: { ...settings, settings: [...settings.settings, ...viewerSettings({ seconds: 3 })] },
      snapshot: browseSnapshot({ left: folderAt(0) }),
    },
  );
  await expect(page.getByRole('option', { selected: true })).toBeVisible();
  await page.keyboard.press('F3');
  await expect(picture(page, 'a.png')).toBeVisible();
  await expect(place(page)).toHaveText('1 of 3');
};

const steps = async (page: Page): Promise<number> =>
  (await argsOf(page, 'viewer')).filter((args) => JSON.stringify(args).includes('"browse"')).length;

const openOn = async (page: Page, shown: ViewerView): Promise<void> => {
  await openBrowse(page, { moveCursor: null, viewer: viewing(shown) }, { snapshot: browseSnapshot({}, NOTES.id) });
  await expect(page.getByRole('region', { name: 'Left panel' }).getByRole('option', { selected: true })).toBeVisible();
  await page.keyboard.press('F3');
  await expect(viewer(page).getByRole('document')).toBeFocused();
  // The viewer slides in: what is measured on it is measured once it stands still.
  await viewer(page).evaluate((element) => Promise.all(element.getAnimations().map((animation) => animation.finished)));
};

type Drawn = { readonly height: number; readonly width: number; readonly x: number; readonly y: number };

/** Where the picture lies on the screen, from the middle of its area. */
const drawn = (image: Locator): Promise<Drawn> =>
  image.evaluate((element) => {
    const box = element.getBoundingClientRect();
    const area = element.parentElement?.getBoundingClientRect() ?? box;

    return {
      height: box.height,
      width: box.width,
      x: box.x + box.width / 2 - area.x - area.width / 2,
      y: box.y + box.height / 2 - area.y - area.height / 2,
    };
  });

const areaOf = async (page: Page): Promise<{ height: number; width: number; x: number; y: number }> => {
  const box = await viewer(page).locator('.mk-picture').boundingBox();

  if (box === null) {
    throw new Error('no area of a picture');
  }

  return box;
};

test.describe('negative cases', () => {
  test('→ at the last picture stays', async ({ page }) => {
    await openFolder(page);
    await page.keyboard.press('ArrowRight');
    await expect(place(page)).toHaveText('2 of 3');
    await page.keyboard.press('ArrowRight');
    await expect(place(page)).toHaveText('3 of 3');

    await page.keyboard.press('ArrowRight');
    await expect.poll(() => steps(page)).toBe(3);

    await expect(place(page)).toHaveText('3 of 3');
    await expect(picture(page, 'c.png')).toBeVisible();
  });

  test('→ moves a zoomed picture and shows no other', async ({ page }) => {
    await openFolder(page);
    await page.keyboard.press('Meta+0');
    await page.keyboard.press('Meta+=');
    await expect.poll(async () => (await drawn(picture(page, 'a.png'))).width).toBeCloseTo(1500, 0);

    await page.keyboard.press('ArrowRight');

    await expect.poll(async () => (await drawn(picture(page, 'a.png'))).x).toBeCloseTo(-64, 0);
    expect(await steps(page)).toBe(0);
  });

  test('the four modes, a place and a slideshow leave the narrowest header its height and its button', async ({
    page,
  }) => {
    await page.setViewportSize({ height: 600, width: 900 });
    await openFolder(page);
    const header = viewer(page).locator('.mk-viewer-header');
    const plain = (await header.boundingBox())?.height ?? 0;
    await page.keyboard.press('s');

    await pushEvent(page, {
      type: 'viewer-changed',
      viewer: {
        ...pictureOf(dataOf('picture.png', 'image/png')),
        browse: { at: 1, marked: true, of: 3 },
        name: brokenName.name,
      },
    });

    await expect(viewer(page).getByRole('button', { name: 'Stop the slideshow' })).toBeInViewport({ ratio: 1 });
    await expect(place(page)).toHaveText('1 of 3 Selected');
    await expect(viewer(page).getByRole('tab')).toHaveText(['Picture', 'Text', 'Hex', 'Info']);
    for (const tab of await viewer(page).getByRole('tab').all()) {
      await expect(tab).toBeInViewport({ ratio: 1 });
    }
    expect((await header.boundingBox())?.height).toBeLessThanOrEqual(plain + 8);
    const close = viewer(page).getByRole('button', { name: 'Close the viewer' });
    await expect(close).toBeInViewport({ ratio: 1 });
    await close.click();
    await expect(viewer(page)).toBeHidden();
  });

  test('a question over a slideshow holds it', async ({ page }) => {
    await page.clock.install();
    await openFolder(page);
    await page.keyboard.press('s');
    await expect(viewer(page).getByRole('button', { name: 'Stop the slideshow' })).toBeVisible();

    await pushEvent(page, asked(questions.quit));
    await expect(page.getByRole('dialog')).toBeVisible();
    await page.clock.runFor(30_000);

    expect(await steps(page)).toBe(0);
  });

  test('a picture that does not load says so', async ({ page }) => {
    await openOn(page, pictureOf('data:image/png;base64,bm90IGEgcGljdHVyZQ=='));

    await expect(viewer(page).getByRole('alert')).toHaveText('The picture could not be drawn.');
    await expect(viewer(page).getByRole('img')).toHaveCount(0);
    await viewer(page).getByRole('tab', { name: 'Info' }).click();
    await expect(viewer(page).getByRole('definition').first()).toHaveText('photo.png');
  });

  test('the wheel over a picture scrolls and zooms nothing but it', async ({ page }) => {
    await openOn(page, PHOTO);
    await expect(picture(page)).toBeVisible();
    const fitted = await drawn(picture(page));
    const area = await areaOf(page);
    // Every wheel's event is kept as it comes, and those that travel on to the window are counted.
    await page.evaluate(() => {
      const heard: Event[] = [];
      let passed = 0;

      window.addEventListener('wheel', (event) => heard.push(event), { capture: true, passive: true });
      window.addEventListener('wheel', () => (passed += 1), { passive: true });
      Object.assign(window, { wheels: () => [heard.map((event) => event.defaultPrevented), passed] });
    });
    const wheels = (): Promise<unknown> =>
      page.evaluate(() => (window as unknown as { wheels: () => unknown }).wheels());

    await page.mouse.move(area.x + area.width / 2, area.y + area.height / 2);
    await page.mouse.wheel(300, 300);
    await expect.poll(wheels).toEqual([[true], 0]);
    expect(await drawn(picture(page))).toEqual(fitted);

    await page.keyboard.press('Meta+0');
    await expect.poll(async () => (await drawn(picture(page))).width).toBeCloseTo(1200, 0);
    await page.mouse.wheel(10, 20);
    await expect.poll(async () => (await drawn(picture(page))).x).toBeCloseTo(-10, 0);

    expect(await wheels()).toEqual([[true, true], 0]);
    expect(await page.evaluate(() => [window.scrollX, window.scrollY])).toEqual([0, 0]);
  });
});

test.describe('positive cases', () => {
  test('→ shows the next and says its place', async ({ page }) => {
    await openFolder(page);

    await page.keyboard.press('ArrowRight');

    await expect(picture(page, 'b.png')).toBeVisible();
    await expect(place(page)).toHaveText('2 of 3');
    await expect(viewer(page).getByRole('heading', { name: 'b.png' })).toBeVisible();
    await page.keyboard.press('ArrowLeft');
    await expect(picture(page, 'a.png')).toBeVisible();
    await expect(place(page)).toHaveText('1 of 3');
  });

  test('m selects', async ({ page }) => {
    await openFolder(page);

    await page.keyboard.press('m');
    await expect(place(page)).toHaveText('1 of 3 Selected');
    await page.keyboard.press('ArrowRight');
    await expect(place(page)).toHaveText('2 of 3');
    await page.keyboard.press('ArrowLeft');
    await expect(place(page)).toHaveText('1 of 3 Selected');
    await page.keyboard.press('m');

    await expect(place(page)).toHaveText('1 of 3');
  });

  test('the slideshow goes on and stops', async ({ page }) => {
    await page.clock.install();
    await openFolder(page);
    const stop = viewer(page).getByRole('button', { name: 'Stop the slideshow' });
    await expect(stop).toHaveCount(0);

    await page.keyboard.press('s');
    await expect(stop).toBeVisible();
    await page.clock.runFor(3100);
    await expect(picture(page, 'b.png')).toBeVisible();
    await expect(place(page)).toHaveText('2 of 3');
    await stop.click();

    await expect(stop).toHaveCount(0);
    await expect(viewer(page).getByRole('document')).toBeFocused();
    await page.clock.runFor(30_000);
    expect(await steps(page)).toBe(1);

    await page.keyboard.press('s');
    await page.clock.runFor(3100);
    await expect(picture(page, 'c.png')).toBeVisible();
    await page.clock.runFor(3100);
    await expect(stop).toHaveCount(0);
    expect(await steps(page)).toBe(2);
  });

  test('Escape leaves the cursor on the last picture', async ({ page }) => {
    await openFolder(page);
    await page.keyboard.press('ArrowRight');
    await expect(place(page)).toHaveText('2 of 3');

    await page.keyboard.press('Escape');

    await expect(viewer(page)).toHaveCount(0);
    await expect(
      page.getByRole('region', { name: 'Left panel' }).getByRole('option', { selected: true }),
    ).toContainText('b.png');
  });

  test('F3 shows the picture fitted', async ({ page }) => {
    await openOn(page, PHOTO);
    await expect(picture(page)).toBeVisible();
    const area = await areaOf(page);
    const shown = await drawn(picture(page));

    expect(shown.width / shown.height).toBeCloseTo(1.5, 2);
    expect(Math.min(area.width - shown.width, area.height - shown.height)).toBeCloseTo(0, 0);
    expect(shown.width).toBeLessThanOrEqual(area.width + 0.5);
    expect(shown.x).toBeCloseTo(0, 0);
    expect(shown.y).toBeCloseTo(0, 0);
  });

  test('⌘= and the wheel zoom around the pointer', async ({ page }) => {
    await openOn(page, PHOTO);
    await expect(picture(page)).toBeVisible();
    const fitted = await drawn(picture(page));

    await page.keyboard.press('Meta+=');
    await expect.poll(async () => (await drawn(picture(page))).width).toBeCloseTo(fitted.width * 1.25, 0);

    await page.keyboard.press('Meta+0');
    await expect.poll(async () => (await drawn(picture(page))).width).toBeCloseTo(1200, 0);

    const area = await areaOf(page);
    const middle = { x: area.x + area.width / 2, y: area.y + area.height / 2 };
    // Whole pixels, which is what a wheel's event says of the pointer in one of the engines.
    const pointer = { x: Math.round(middle.x + 100), y: Math.round(middle.y + 60) };
    const at = { x: pointer.x - middle.x, y: pointer.y - middle.y };
    const before = await drawn(picture(page));

    await page.mouse.move(pointer.x, pointer.y);
    await page.keyboard.down('Meta');
    await page.mouse.wheel(0, -100);
    await page.keyboard.up('Meta');
    await expect.poll(async () => (await drawn(picture(page))).width).toBeGreaterThan(before.width * 1.5);
    const after = await drawn(picture(page));
    const factor = after.width / before.width;

    expect(after.x).toBeCloseTo(at.x - (at.x - before.x) * factor, 0);
    expect(after.y).toBeCloseTo(at.y - (at.y - before.y) * factor, 0);
  });

  test('a drag moves a zoomed picture', async ({ page }) => {
    await openOn(page, PHOTO);
    await expect(picture(page)).toBeVisible();
    await page.keyboard.press('Meta+0');
    await page.keyboard.press('Meta+=');
    await expect.poll(async () => (await drawn(picture(page))).width).toBeCloseTo(1500, 0);
    const area = await areaOf(page);
    const middle = { x: Math.round(area.x + area.width / 2), y: Math.round(area.y + area.height / 2) };

    await page.mouse.move(middle.x, middle.y);
    await page.mouse.down();
    await page.mouse.move(middle.x + 40, middle.y - 30, { steps: 4 });
    await page.mouse.up();

    await expect.poll(async () => (await drawn(picture(page))).x).toBeCloseTo(40, 0);
    expect((await drawn(picture(page))).y).toBeCloseTo(-30, 0);
    await page.keyboard.press('ArrowRight');
    await expect.poll(async () => (await drawn(picture(page))).x).toBeCloseTo(-24, 0);
  });

  test('r turns it', async ({ page }) => {
    await openOn(page, PHOTO);
    await expect(picture(page)).toBeVisible();

    await page.keyboard.press('r');
    await expect
      .poll(async () => {
        const { height, width } = await drawn(picture(page));

        return width / height;
      })
      .toBeCloseTo(2 / 3, 2);
    await page.keyboard.press('Shift+R');

    await expect
      .poll(async () => {
        const { height, width } = await drawn(picture(page));

        return width / height;
      })
      .toBeCloseTo(1.5, 2);
  });

  test('4 shows the info', async ({ page }) => {
    await openOn(page, PHOTO);
    await expect(picture(page)).toBeVisible();

    await page.keyboard.press('4');

    await expect(viewer(page).getByRole('definition').first()).toHaveText('photo.png');
    await expect(picture(page)).toHaveCount(0);
  });

  test('a photo that says it is turned stands upright, turned once', async ({ page }) => {
    await openOn(page, TURNED);
    const image = picture(page, 'photo.jpg');
    await expect(image).toBeVisible();

    const shown = await drawn(image);

    expect([shown.width, shown.height].map(Math.round)).toEqual([32, 48]);
  });

  for (const scheme of ['light', 'dark'] as const) {
    test(`a marked picture of a folder in a slideshow, ${scheme}`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: scheme });
      await page.clock.install();
      await openFolder(page);
      await page.keyboard.press('m');
      await page.keyboard.press('s');
      await expect(place(page)).toHaveText('1 of 3 Selected');
      await expect(viewer(page).getByRole('button', { name: 'Stop the slideshow' })).toBeVisible();
      await page.clock.runFor(1000);

      await expect(page).toHaveScreenshot(['modern', `viewer-slideshow-${scheme}.png`]);
    });

    test(`a picture on screen, ${scheme}`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: scheme });
      await openOn(page, PHOTO);
      await expect(picture(page)).toBeVisible();

      await expect(page).toHaveScreenshot(['modern', `viewer-picture-${scheme}.png`]);
    });
  }
});
