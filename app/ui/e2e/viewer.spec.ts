import { expect, type Locator, type Page, test } from '@playwright/test';

import { pushEvent, viewing } from './core-mock';
import { browseSnapshot, DOCUMENTS, NOTES, text } from './fixtures/browse';
import { asked, questions } from './fixtures/questions';
import { brokenName, failedFile, infoOfFile, infoOfFolder, infoOfPdf, longNotes, openingFile } from './fixtures/viewer';
import { argsOf, commandNames, openBrowse, pressTab, settled } from './open-browse';

const viewer = (page: Page): Locator => page.getByRole('region', { name: 'Viewer' });
const body = (page: Page): Locator => viewer(page).getByRole('document');
const cursor = (page: Page): Locator =>
  page.getByRole('region', { name: 'Left panel' }).getByRole('option', { selected: true });

const openOn = async (
  page: Page,
  entry: number,
  shown = infoOfFile,
  snapshot = browseSnapshot({}, entry),
): Promise<void> => {
  await openBrowse(page, { answerQuestion: null, moveCursor: null, viewer: viewing(shown) }, { snapshot });
  await expect(cursor(page)).toBeVisible();
  await page.keyboard.press('F3');
  await expect(viewer(page)).toBeVisible();
  await expect(body(page)).toBeFocused();
};

const overflow = (page: Page): Promise<number> =>
  page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);

test.describe('negative cases', () => {
  test('a file that is gone says so', async ({ page }) => {
    await openOn(page, NOTES.id, failedFile);

    await expect(viewer(page).getByRole('alert')).toHaveText('The file is no longer there.');
    await expect(viewer(page).getByRole('definition')).toHaveText(['notes.txt']);
  });

  test('F8 under the viewer deletes nothing', async ({ page }) => {
    await openOn(page, NOTES.id);
    const before = await commandNames(page);

    for (const key of ['F8', 'Shift+F8', 'Delete', 'Meta+Backspace', 'ArrowDown', 'Enter']) {
      await page.keyboard.press(key);
    }
    await settled(page);

    expect(await commandNames(page)).toEqual(before);
    expect(await argsOf(page, 'run_action')).toEqual([]);
  });

  test('neither the mouse nor Tab reaches what the viewer covers', async ({ page }) => {
    const trash = {
      applies: 'entry' as const,
      description: text('core.command.quit.description'),
      id: 'file-operations.trash',
      keys: [],
      name: text('core.command.quit.name'),
    };

    await openOn(page, NOTES.id, infoOfFile, { ...browseSnapshot({}, NOTES.id), actions: [trash] });
    const before = await commandNames(page);
    // Hidden, the bar keeps its place: a press there must meet nothing.
    const covered = await page.locator('.mk-frame-actions button').boundingBox();
    const close = viewer(page).getByRole('button', { name: 'Close the viewer' });

    await expect(page.getByRole('toolbar', { name: 'Actions' })).toBeHidden();
    await page.mouse.click((covered?.x ?? 0) + 4, (covered?.y ?? 0) + 4);
    const quickLook = viewer(page).getByRole('button', { name: 'Quick Look' });
    const inside = body(page);
    for (const [back, stops] of [
      [true, [close, quickLook, inside]],
      [false, [quickLook, close, inside]],
    ] as const) {
      for (const stop of stops) {
        await pressTab(page, back);
        await expect(stop).toBeFocused();
      }
    }
    await settled(page);

    expect(covered).not.toBeNull();
    expect(await commandNames(page)).toEqual(before);
  });

  test('a name with line breaks leaves the header its height and the close button in the window', async ({ page }) => {
    await page.setViewportSize({ height: 600, width: 900 });
    await openOn(page, NOTES.id);
    const header = viewer(page).locator('.mk-viewer-header');
    const close = viewer(page).getByRole('button', { name: 'Close the viewer' });
    const plain = (await header.boundingBox())?.height ?? 0;

    await pushEvent(page, { type: 'viewer-changed', viewer: brokenName });
    await expect(viewer(page).getByRole('tablist')).toBeVisible();

    expect((await header.boundingBox())?.height).toBeLessThanOrEqual(plain + 8);
    await expect(close).toBeInViewport({ ratio: 1 });
    await expect(viewer(page).getByRole('tab', { name: 'Info' })).toBeInViewport({ ratio: 1 });
    expect((await body(page).boundingBox())?.height).toBeGreaterThan(300);
    await close.click();
    await expect(viewer(page)).toBeHidden();
  });

  for (const [what, shown] of [
    ['a target with line separators', brokenName],
    ['very long paths', longNotes],
  ] as const) {
    test(`notes of ${what} leave the body its height`, async ({ page }) => {
      await page.setViewportSize({ height: 600, width: 900 });
      await openOn(page, NOTES.id, shown);
      await expect(viewer(page).getByRole('status')).toContainText('This is what the link');

      expect((await body(page).boundingBox())?.height).toBeGreaterThan(300);
      await viewer(page).getByRole('button', { name: 'Close the viewer' }).click();
      await expect(viewer(page)).toBeHidden();
    });
  }

  test('notes longer than their place scroll by the keys', async ({ page }) => {
    await page.setViewportSize({ height: 600, width: 900 });
    await openOn(page, NOTES.id, longNotes);
    const notes = viewer(page).getByRole('status', { name: 'Notes' });

    // Backwards from the body: the notes are the stop before it.
    await pressTab(page, true);
    await expect(notes).toBeFocused();
    await page.keyboard.press('End');

    await expect.poll(() => notes.evaluate((element) => element.scrollTop)).toBeGreaterThan(0);
  });

  test('Escape in a question over the viewer closes the question alone', async ({ page }) => {
    await openOn(page, NOTES.id);
    await pushEvent(page, asked(questions.trash));
    const dialog = page.getByRole('dialog').or(page.getByRole('alertdialog'));
    await expect(dialog).toBeVisible();

    await page.keyboard.press('Escape');
    await expect.poll(async () => (await argsOf(page, 'answer_question')).length).toBe(1);
    await pushEvent(page, { question: questions.trash.id, type: 'question-closed' });

    await expect(dialog).toBeHidden();
    await expect(viewer(page)).toBeVisible();
    await expect(body(page)).toBeFocused();
    expect(await argsOf(page, 'viewer')).toEqual([{ request: { kind: 'open', panel: 'left' } }]);
  });
});

test.describe('positive cases', () => {
  test('F3 shows the info of the file', async ({ page }) => {
    await openOn(page, NOTES.id);

    await expect(viewer(page).getByRole('heading', { level: 2, name: 'notes.txt' })).toBeVisible();
    await expect(viewer(page).getByRole('term')).toContainText(['Name', 'Kind', 'Size', 'Modified']);
    await expect(viewer(page).getByRole('definition').nth(1)).toHaveText('Text');
    await expect(viewer(page).getByRole('tablist')).toHaveCount(0);
  });

  test('Space and the button ask for the Quick Look panel, and Space goes to no panel of ours', async ({ page }) => {
    await openOn(page, NOTES.id);
    const quickLook = { request: { kind: 'quick-look', viewer: 1 } };
    const before = await commandNames(page);

    await page.keyboard.press('Space');
    await viewer(page).getByRole('button', { name: 'Quick Look' }).click();
    // The click left the focus in the body: the key is the viewer's again.
    await page.keyboard.press('Space');

    await expect.poll(async () => (await argsOf(page, 'viewer')).slice(-3)).toEqual([quickLook, quickLook, quickLook]);
    expect((await commandNames(page)).slice(before.length)).toEqual(['viewer', 'viewer', 'viewer']);
  });

  test('Escape goes back with the cursor where it was', async ({ page }) => {
    await openOn(page, NOTES.id);

    await page.keyboard.press('Escape');

    await expect(viewer(page)).toBeHidden();
    await expect(cursor(page)).toContainText('notes');
    expect((await argsOf(page, 'viewer')).at(-1)).toEqual({ request: { kind: 'close' } });
    expect(await argsOf(page, 'move_cursor')).toEqual([]);

    // The panels have their keys again.
    await page.keyboard.press('ArrowDown');

    await expect.poll(async () => (await argsOf(page, 'move_cursor')).length).toBe(1);
  });

  test('F3 on a folder shows what it holds', async ({ page }) => {
    await openOn(page, DOCUMENTS.id, infoOfFolder);

    await expect(viewer(page).getByRole('heading', { level: 2, name: 'Documents' })).toBeVisible();
    await expect(viewer(page).getByRole('definition').last()).toHaveText('42 items');
  });

  test('a close by the button', async ({ page }) => {
    await openOn(page, NOTES.id);

    await viewer(page).getByRole('button', { name: 'Close the viewer' }).click();

    await expect(viewer(page)).toBeHidden();
    await expect(page.getByRole('region', { name: 'Left panel' })).toBeVisible();
  });

  test('a very long name keeps the close button in the narrowest window', async ({ page }) => {
    await page.setViewportSize({ height: 600, width: 900 });
    await openOn(page, NOTES.id, openingFile);

    await expect(viewer(page).getByRole('button', { name: 'Close the viewer' })).toBeInViewport({ ratio: 1 });
    await expect(body(page)).toContainText('Reading…');
    expect(await overflow(page)).toBe(0);
  });

  for (const scheme of ['light', 'dark'] as const) {
    test(`the info on screen, ${scheme}`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: scheme });
      await openOn(page, NOTES.id);
      await expect(viewer(page).getByRole('definition')).toHaveCount(7);

      await expect(page).toHaveScreenshot(['modern', `viewer-info-${scheme}.png`]);
    });

    test(`the info of a PDF with its preview on screen, ${scheme}`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: scheme });
      await openOn(page, NOTES.id, infoOfPdf);
      await expect(viewer(page).getByRole('definition')).toHaveCount(5);
      const preview = body(page).getByRole('presentation');
      await expect(preview).toBeInViewport({ ratio: 1 });
      await expect(preview).toHaveJSProperty('complete', true);
      expect(await overflow(page)).toBe(0);

      await expect(page).toHaveScreenshot(['modern', `viewer-info-preview-${scheme}.png`]);
    });

    test(`a failed file on screen, ${scheme}`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: scheme });
      await openOn(page, NOTES.id, failedFile);
      await expect(viewer(page).getByRole('alert')).toBeVisible();

      await expect(page).toHaveScreenshot(['modern', `viewer-failed-${scheme}.png`]);
    });
  }
});
