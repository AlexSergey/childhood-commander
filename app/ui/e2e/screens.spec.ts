import { expect, type Locator, type Page, test } from '@playwright/test';

import type { Event } from '../src/ipc/bindings.generated';

import { volumeZone } from '../src/test/fixtures';
import { trashQuestion } from '../src/test/questions';
import { answering, holding, inSequence, pushEvent, refusing, windowed } from './core-mock';
import { breakdownSnapshot, COUNTING_BREAKDOWN } from './fixtures/breakdown';
import { appInfo, browseSnapshot, openFailed, sortedBySize } from './fixtures/browse';
import { buttonsSnapshot, manyButtonsSnapshot } from './fixtures/buttons';
import { HUGE } from './fixtures/huge-folder';
import {
  commandsPage,
  commandsPageWithButton,
  commandsSettings,
  keyEditorWithWarning,
  keysSettings,
  panelsSettings,
} from './fixtures/keys';
import { functionKeysNotice, programOutput } from './fixtures/menus';
import { emptyQueryLines, nfLines, paletteSnapshot } from './fixtures/palette';
import { closed, nameTaken, openAsking, questions, titles } from './fixtures/questions';
import {
  countingSizes,
  DEEP_SEGMENTS,
  emptyFolder,
  failedFolder,
  hugeFolder,
  hugeView,
  loadingFolder,
  LONG_NAMES,
  longNames,
  operationCopying,
  operationPlanning,
  operationRunning,
  outcomeCancelled,
  outcomeDone,
  outcomeDryRun,
  outcomeFailed,
  outcomeRefused,
  outcomeWarning,
  phoneNotReady,
  phoneStorages,
  selection,
  selectionUnderCursor,
  silentShare,
  volumeKinds,
} from './fixtures/screens';
import { openBrowse, settled } from './open-browse';

// The core's events, delivered one after another.
const pushEach = async (page: Page, events: readonly Event[]): Promise<void> => {
  for (const event of events) {
    await pushEvent(page, event);
  }
};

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

// The names of the panel's tabs that are cut, each with whether two letters and the ellipsis have room in it.
const cutNames = (panel: Locator): Promise<readonly { name: string; readable: boolean }[]> =>
  panel.locator('.mk-zone-name > span').evaluateAll((names) =>
    names
      .filter((name) => name.scrollWidth > name.clientWidth)
      .map((name) => {
        const probe = document.createElement('span');
        probe.textContent = `${name.textContent.slice(0, 2)}…`;
        probe.style.position = 'absolute';
        name.parentElement?.prepend(probe);
        const { width } = probe.getBoundingClientRect();
        probe.remove();

        return { name: name.textContent, readable: width <= name.getBoundingClientRect().width };
      }),
  );

const gear = (page: Page): Locator => page.getByRole('button', { exact: true, name: 'Settings' });
const settings = (page: Page): Locator => page.getByRole('region', { name: 'Settings' });
const search = (page: Page): Locator => page.getByRole('searchbox', { name: 'Search settings' });

const openSettings = async (page: Page): Promise<void> => {
  await gear(page).click();
  await expect(settings(page)).toBeVisible();
  await expect(page.locator('.mk-settings-nav [aria-current="page"]')).toBeFocused();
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
    await pushEvent(page, { question: trashQuestion(['Photos', 'notes.txt']), type: 'question-asked' });
    const primary = page
      .getByRole('dialog', { name: 'Move 2 items to the Trash?' })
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
    await search(page).focus();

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

  test('a selected row is in the selection colour in every cell, under the cursor too', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: selectionUnderCursor() });
    const colours = (name: RegExp): Promise<readonly string[]> =>
      left(page)
        .getByRole('option', { name })
        .locator('.mk-cell-name, .mk-cell-ext, .mk-cell-size, .mk-cell-date')
        .evaluateAll((cells) => cells.map((cell) => getComputedStyle(cell).color));
    const plain = await colours(/README/u);

    for (const name of [/Photos/u, /notes/u]) {
      const cells = await colours(name);
      expect(new Set(cells).size, String(name)).toBe(1);
      expect(cells[2], String(name)).not.toBe(plain[2]);
    }
  });

  test('the selection under the cursor looks the same under increased contrast', async ({ page }) => {
    await page.emulateMedia({ contrast: 'more' });
    await openBrowse(page, {}, { snapshot: selectionUnderCursor() });
    await expect(left(page).getByRole('option', { selected: true })).toContainText('notes');

    await expect(page).toHaveScreenshot(['modern', 'main-window-selection-contrast-more.png']);
  });

  test('a counting size cell looks the same', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: countingSizes() });
    await expect(left(page).getByRole('option', { name: /Documents/u })).toContainText('Counting…');
    await expect(left(page).getByRole('option', { name: /Photos/u })).toContainText('≥ 2.05 MB');
    await expect(left(page).locator('.mk-status')).toHaveText('4 items, 1 selected, at least 2.05 MB');

    await expect(page).toHaveScreenshot(['modern', 'main-window-counting.png']);
  });

  test('the breakdown looks the same', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: breakdownSnapshot(COUNTING_BREAKDOWN) });
    await expect(left(page).getByRole('region', { name: 'Where the space goes' })).toBeVisible();
    await expect(left(page).getByRole('option', { name: /inner/u })).toContainText('Counting…');

    await expect(page).toHaveScreenshot(['modern', 'breakdown.png']);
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

  test('a running operation looks the same', async ({ page }) => {
    await openBrowse(page);

    await pushEach(page, operationRunning);

    await expect(page.getByRole('progressbar', { name: 'Copying 8 items' })).toBeVisible();
    await expect(page.getByText('3 kB of 8 kB, about 5 seconds left')).toBeVisible();
    await expect(page).toHaveScreenshot(['modern', 'progress.png']);
  });

  test('operation-planning looks the same', async ({ page }) => {
    await openBrowse(page);

    await pushEach(page, operationPlanning);

    await expect(page.getByRole('progressbar', { name: 'Copying 8 items' })).toBeVisible();
    await expect(page.getByText('Counting…')).toBeVisible();
    await expect(page).toHaveScreenshot(['modern', 'operation-planning.png']);
  });

  test('operation-copying looks the same', async ({ page }) => {
    await openBrowse(page);

    await pushEach(page, operationCopying);

    await expect(page.getByText('holiday.mov')).toBeVisible();
    await expect(page.getByText('1.2 GB of 3.4 GB, about 3 minutes left')).toBeVisible();
    await expect(page).toHaveScreenshot(['modern', 'operation-copying.png']);
  });

  const outcomes: readonly (readonly [string, readonly Event[], string])[] = [
    ['outcome-done', outcomeDone, 'Copied 8 items.'],
    ['outcome-failed', outcomeFailed, 'Stopped after 2 items; 1 failed.'],
    ['outcome-cancelled', outcomeCancelled, 'Cancelled after 3 items.'],
    ['outcome-dry-run', outcomeDryRun, 'Copied 8 items.'],
  ];

  for (const [image, events, summary] of outcomes) {
    test(`${image} looks the same`, async ({ page }) => {
      await openBrowse(page);

      await pushEach(page, events);

      await expect(page.getByRole('status')).toContainText(summary);
      await expect(page).toHaveScreenshot(['modern', `${image}.png`]);
    });
  }

  test('outcome-warning looks the same', async ({ page }) => {
    await openBrowse(page);
    await pushEach(page, outcomeWarning);
    const outcome = page.getByRole('status');

    await outcome.getByText('Details').click();

    await expect(outcome.getByText('“notes.txt” was skipped.')).toBeVisible();
    await expect(
      outcome.getByText('“holiday.mov” was copied without its Finder tags and its access rules.'),
    ).toBeVisible();
    await expect(page).toHaveScreenshot(['modern', 'outcome-warning.png']);
  });

  test('outcome-refused-dialog looks the same', async ({ page }) => {
    await openBrowse(page);
    await pushEach(page, outcomeRefused);
    const dialog = page.getByRole('alertdialog', { name: 'Nothing was copied.' });

    await expect(dialog.getByRole('button', { name: 'OK' })).toBeFocused();
    await expect(page).toHaveScreenshot(['modern', 'outcome-refused-dialog.png']);
  });

  test('the main window looks the same', async ({ page }) => {
    await openBrowse(page);
    await expect(left(page).getByRole('option', { name: /notes/u })).toBeVisible();

    await expect(page).toHaveScreenshot(['modern', 'main-window.png']);
  });

  test('the panel sorted by size looks the same', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: browseSnapshot({ left: sortedBySize('descending') }) });
    await expect(left(page).getByRole('columnheader', { name: 'Size' })).toHaveAttribute('aria-sort', 'descending');
    await expect(left(page).getByRole('option', { name: /README/u })).toBeVisible();

    await expect(page).toHaveScreenshot(['modern', 'sorted-by-size.png']);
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
    // The Extension column shows the extension: the name leaves it out until that column gives way.
    await expect(rows.locator('.mk-entry-tail').first()).toBeHidden();
    await page.setViewportSize({ height: 760, width: 900 });
    await expect(left(page).locator('.mk-columns .mk-cell-ext')).toBeHidden();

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
    // The path starts at the home folder: the user's name is kept first.
    await expect(path.getByRole('button', { exact: true, name: 'me' })).toBeVisible();
    await expect(path.getByRole('button', { name: 'Macintosh HD' })).toHaveCount(0);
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

test.describe('questions', () => {
  const closing = { answerQuestion: answering(null, [closed(1)]) };

  const shown: readonly (readonly [string, keyof typeof questions, string])[] = [
    ['question-trash', 'trash', titles.trash],
    ['question-trash-many', 'trashMany', titles.trashMany],
    ['question-delete-permanent', 'deletePermanent', titles.deletePermanent],
    ['question-copy', 'copy', titles.copy],
    ['question-move', 'move', titles.move],
    ['question-copy-refused', 'copyRefused', titles.copy],
    ['question-no-trash', 'noTrash', titles.noTrash],
    ['question-name-new-folder', 'nameNewFolder', titles.nameNewFolder],
    ['question-name-rename', 'nameRename', titles.nameRename],
    ['question-conflict', 'conflict', titles.conflict],
    ['question-conflict-every-answer', 'conflictEveryAnswer', titles.conflict],
    ['question-conflict-date-unknown', 'conflictDateUnknown', titles.conflict],
    ['question-conflict-kind-differs', 'conflictKindDiffers', titles.conflict],
    ['question-error', 'error', titles.error],
    ['question-error-skip-all', 'errorSkipAll', titles.error],
    ['question-protected-locked', 'protectedLocked', titles.protectedLocked],
    ['question-protected-read-only', 'protectedReadOnly', titles.protectedReadOnly],
    ['question-form', 'form', titles.form],
    ['question-compare', 'comparePanels', titles.comparePanels],
    ['question-save-selection', 'saveSelection', titles.saveSelection],
    ['question-select-by-mask', 'selectByMask', titles.selectByMask],
    ['question-select-by-mask-recent', 'selectByMaskRecent', titles.selectByMask],
    ['question-program', 'program', titles.program],
  ];

  for (const [image, key, title] of shown) {
    test(`${image} looks the same`, async ({ page }) => {
      const dialog = await openAsking(page, questions[key], title, closing);

      await expect(dialog.getByRole('heading', { name: title })).toBeVisible();
      await expect(page).toHaveScreenshot(['modern', `${image}.png`]);
    });
  }

  test('a question taller than the window keeps its title and its answers in view', async ({ page }) => {
    const dialog = await openAsking(page, questions.copyRefused, titles.copy, closing);

    await expect(dialog.getByRole('heading', { name: titles.copy })).toBeInViewport({ ratio: 1 });
    await expect(dialog.getByRole('button', { name: /^Copy/u })).toBeInViewport({ ratio: 1 });
    await expect(dialog.getByRole('button', { name: 'Cancel' })).toBeInViewport({ ratio: 1 });
  });

  test('question-conflict-for-all-on looks the same', async ({ page }) => {
    const dialog = await openAsking(page, questions.conflict, titles.conflict, closing);

    await page.keyboard.press('A');

    await expect(dialog.getByRole('checkbox')).toBeChecked();
    await expect(page).toHaveScreenshot(['modern', 'question-conflict-for-all-on.png']);
  });

  test('question-form-refused looks the same', async ({ page }) => {
    const dialog = await openAsking(page, questions.form, titles.form, { answerQuestion: refusing(nameTaken) });

    await expect(dialog.getByRole('textbox', { name: 'Name' })).toBeFocused();
    await page.keyboard.type('Photos');
    await page.keyboard.press('Enter');

    await expect(dialog.getByText('“Photos” is already taken here.')).toBeVisible();
    await expect(page).toHaveScreenshot(['modern', 'question-form-refused.png']);
  });

  test('question-pending looks the same', async ({ page }) => {
    const dialog = await openAsking(page, questions.trash, titles.trash, { answerQuestion: holding() });

    await page.keyboard.press('Enter');

    await expect(dialog.getByRole('button', { name: 'Move to the Trash' })).toBeDisabled();
    await expect(dialog.getByRole('button', { name: 'Cancel' })).toBeDisabled();
    await expect(page).toHaveScreenshot(['modern', 'question-pending.png']);
  });

  test('question-contrast-more looks the same', async ({ page }) => {
    await page.emulateMedia({ contrast: 'more' });

    await openAsking(page, questions.conflict, titles.conflict, closing);

    await expect(page).toHaveScreenshot(['modern', 'question-contrast-more.png']);
  });

  test('key-editor looks the same', async ({ page }) => {
    await openBrowse(page, { getKeyEditor: keyEditorWithWarning() }, { settings: keysSettings() });
    await openSettings(page);
    await page.getByRole('navigation', { name: 'Settings sections' }).getByRole('button', { name: 'Keys' }).click();
    await expect(page.getByRole('listitem').filter({ hasText: 'Keyboard shortcuts' })).toBeVisible();

    await expect(page).toHaveScreenshot(['modern', 'key-editor.png']);
  });

  test('the button bar looks the same', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: buttonsSnapshot(true) });
    await expect(page.getByRole('toolbar', { name: 'Buttons' })).toBeVisible();

    await expect(page).toHaveScreenshot(['modern', 'button-bar.png']);
  });

  test('the button bar while arranging looks the same', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: buttonsSnapshot(true) });
    await page.getByRole('button', { name: 'Arrange the buttons' }).click();
    await expect(page.getByRole('button', { name: 'Done' })).toBeVisible();
    // Reached by the keyboard, so the focus ring shows.
    await page.getByRole('button', { name: 'New folder' }).focus();
    await page.keyboard.press('ArrowRight');
    await page.keyboard.press('ArrowLeft');
    await expect(page.getByRole('button', { name: 'New folder' })).toBeFocused();

    await expect(page).toHaveScreenshot(['modern', 'button-bar-arranging.png']);
  });

  test('the button bar with many buttons keeps its arrange button in view', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: manyButtonsSnapshot() });
    await expect(page.getByRole('button', { name: 'Arrange the buttons' })).toBeInViewport();

    await expect(page).toHaveScreenshot(['modern', 'button-bar-many.png']);
  });

  test('the palette looks the same', async ({ page }) => {
    await openBrowse(
      page,
      { findCommands: inSequence(answering(emptyQueryLines(), []), answering(nfLines(), [])) },
      { snapshot: paletteSnapshot() },
    );
    await page.keyboard.press('Meta+Shift+P');
    const palette = page.getByRole('dialog', { name: 'Find a command' });

    await palette.getByRole('combobox').fill('nf');
    await expect(palette.getByRole('option')).toHaveCount(2);
    await settled(page);

    await expect(page).toHaveScreenshot(['modern', 'palette.png']);
  });

  test('commands-editor looks the same', async ({ page }) => {
    await openBrowse(page, { getUserCommands: commandsPage() }, { settings: commandsSettings() });
    await openSettings(page);
    await page.getByRole('navigation', { name: 'Settings sections' }).getByRole('button', { name: 'Commands' }).click();
    await page.getByRole('button', { name: 'Edit' }).click();
    await expect(page.getByRole('textbox', { name: 'Name' })).toHaveValue('Write args');

    await expect(page).toHaveScreenshot(['modern', 'commands-editor.png']);
  });

  test('commands-editor-end looks the same', async ({ page }) => {
    await openBrowse(page, { getUserCommands: commandsPage() }, { settings: commandsSettings() });
    await openSettings(page);
    await page.getByRole('navigation', { name: 'Settings sections' }).getByRole('button', { name: 'Commands' }).click();
    await page.getByRole('button', { name: 'Edit' }).click();
    await page.getByRole('button', { name: 'Add a placeholder' }).click();
    await page.getByRole('button', { name: 'Save' }).scrollIntoViewIfNeeded();

    await expect(page).toHaveScreenshot(['modern', 'commands-editor-end.png']);
  });

  test("the commands' settings section looks the same", async ({ page }) => {
    await openBrowse(page, { getUserCommands: commandsPageWithButton() }, { settings: commandsSettings() });
    await openSettings(page);
    await page.getByRole('navigation', { name: 'Settings sections' }).getByRole('button', { name: 'Commands' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Commands' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Edit' })).toBeVisible();
    await settled(page);

    await expect(page).toHaveScreenshot(['modern', 'settings-commands.png']);
  });

  test('the Panels settings section looks the same', async ({ page }) => {
    await openBrowse(page, {}, { settings: panelsSettings() });
    await openSettings(page);
    await page.getByRole('navigation', { name: 'Settings sections' }).getByRole('button', { name: 'Panels' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Panels' })).toBeVisible();
    await expect(page.getByRole('switch', { name: 'Space moves to the next entry' })).toBeChecked();
    await expect(page.getByRole('switch', { name: "Space computes a folder's size" })).toBeChecked();
    await expect(page.getByRole('switch', { name: 'Folders before files' })).toBeChecked();
    await expect(page.getByRole('switch', { name: 'Show hidden files' })).toBeChecked();
    await expect(page.getByRole('switch', { name: 'Keep the history between launches' })).toBeChecked();
    await settled(page);

    await expect(page).toHaveScreenshot(['modern', 'settings-panels.png']);
  });

  for (const [size, width] of [
    ['default', 1200],
    ['narrowest', 900],
  ] as const) {
    test(`two storages of a phone with a long name are told apart at the ${size} width`, async ({ page }) => {
      await page.setViewportSize({ height: 760, width });
      await openBrowse(page, {}, { snapshot: phoneStorages() });
      const card = left(page).getByRole('tab', { name: 'SD card' });
      await card.hover();
      await expect(left(page).getByRole('tooltip')).toHaveText('Pocket Phone 12 Ultra Plus — SD card');
      for (const storage of ['Internal shared storage', 'SD card']) {
        const text = left(page).getByText(storage, { exact: true });
        await expect(text).toBeInViewport({ ratio: 1 });
      }
      const cut = await cutNames(left(page));
      expect(cut.map(({ name }) => name)).toContain('Macintosh HD');
      expect(cut.filter(({ readable }) => !readable)).toEqual([]);

      await expect(page).toHaveScreenshot(['modern', `zone-storages-${size}.png`]);
    });
  }

  test("two storages of a phone fit the tabs' row at the default width", async ({ page }) => {
    const { zones, ...rest } = phoneStorages();
    // The premise is the names: no tab here has a button.
    await openBrowse(page, {}, { snapshot: { ...rest, zones: zones.filter(({ volume }) => !volume?.canEject) } });
    const row = left(page).getByRole('tablist');
    await expect(row.getByRole('tab')).toHaveCount(3);

    expect(await row.evaluate((element) => element.scrollWidth - element.clientWidth)).toBe(0);
  });

  for (const [title, snapshot] of [
    ['a volume of each kind', volumeKinds],
    ['a disk and the storages of a phone', phoneStorages],
  ] as const) {
    test(`${title} fit the tabs' row whole, the eject buttons and + too`, async ({ page }) => {
      await openBrowse(page, {}, { snapshot: snapshot() });

      for (const panel of [left(page), right(page)]) {
        const row = panel.getByRole('tablist');
        expect(await row.evaluate((element) => element.scrollWidth - element.clientWidth)).toBe(0);
        const [tabs, plus, whole] = await Promise.all(
          [row, panel.getByRole('button', { name: 'Add the folder to favourites' }), panel].map((part) =>
            part.boundingBox(),
          ),
        );
        // Apart from the tabs and inside the panel.
        expect(plus?.width).toBeGreaterThanOrEqual(16);
        expect(plus?.x).toBeGreaterThanOrEqual((tabs?.x ?? Infinity) + (tabs?.width ?? 0));
        expect((plus?.x ?? Infinity) + (plus?.width ?? 0)).toBeLessThan((whole?.x ?? 0) + (whole?.width ?? 0));
      }
    });
  }

  test('the eject buttons stay whole when the row has no room and scrolls', async ({ page }) => {
    await page.setViewportSize({ height: 760, width: 900 });
    const { zones, ...rest } = volumeKinds();
    const more = ['Alpha', 'Bravo', 'Charlie', 'Delta'].map((name, index) => volumeZone(10 + index, name, 'external'));
    await openBrowse(page, {}, { snapshot: { ...rest, zones: [...zones, ...more] } });
    const row = left(page).getByRole('tablist');
    expect(await row.evaluate((element) => element.scrollWidth - element.clientWidth)).toBeGreaterThan(0);

    const buttons = row.getByTitle(/^Eject /);
    const count = await buttons.count();
    expect(count).toBeGreaterThan(5);
    for (let at = 0; at < count; at += 1) {
      const box = await buttons.nth(at).boundingBox();
      expect(box?.width).toBe(24);
      expect(box?.height).toBe(24);
    }
  });

  test('a phone that is not ready looks the same', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: phoneNotReady() });
    await expect(left(page).getByRole('tab', { name: 'My phone' })).toBeVisible();
    await settled(page);

    await expect(page).toHaveScreenshot(['modern', 'zone-not-ready.png']);
  });

  test('its message looks the same on keyboard focus', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: phoneNotReady() });
    await left(page).getByRole('tab', { name: 'Macintosh HD' }).focus();
    await page.keyboard.press('End');
    await expect(left(page).getByRole('tab', { name: 'My phone' })).toBeFocused();
    await expect(left(page).getByRole('tooltip')).toBeVisible();

    await expect(page).toHaveScreenshot(['modern', 'zone-not-ready-message.png']);
  });

  test('the kinds of volumes look the same, the read-only one with its bubble', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: volumeKinds() });
    const card = left(page).getByRole('tab', { name: 'CARD' });
    await expect(card).toHaveAccessibleDescription('Removable disk Read only');
    await card.hover();
    await expect(left(page).getByRole('tooltip').getByText('Read only', { exact: true })).toBeVisible();
    await settled(page);

    await expect(page).toHaveScreenshot(['modern', 'zone-kinds.png']);
  });

  test('a panel that is not current looks the same', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: silentShare() });
    await expect(left(page).getByText('Not current', { exact: true })).toBeVisible();
    await expect(right(page).getByText('Not current', { exact: true })).toHaveCount(0);
    await settled(page);

    await expect(page).toHaveScreenshot(['modern', 'panel-stale.png']);
  });

  test("a user command's output looks the same", async ({ page }) => {
    await openBrowse(page);
    await pushEvent(page, programOutput());
    const dialog = page.getByRole('dialog', { name: '“Write args” ended with code 1' });

    await expect(dialog).toBeVisible();
    // The output keeps its lines: two of them are drawn one under the other.
    await expect(dialog.locator('p')).toHaveCSS('white-space', 'pre-wrap');

    await expect(page).toHaveScreenshot(['modern', 'program-output.png']);
  });

  test('the function-key notice looks the same', async ({ page }) => {
    await openBrowse(page);
    await pushEvent(page, functionKeysNotice());
    await expect(page.getByRole('dialog', { name: 'The function keys control the Mac' })).toBeVisible();

    await expect(page).toHaveScreenshot(['modern', 'function-keys-notice.png']);
  });
});
