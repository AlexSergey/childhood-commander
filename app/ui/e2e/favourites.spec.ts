import { expect, type Locator, type Page, test } from '@playwright/test';

import type { FavouriteTabView, NativeMenu, Refusal, Snapshot } from '../src/ipc/bindings.generated';

import { volumeZone, ZONE_STARTUP } from '../src/test/fixtures';
import { answering, pushEvent, refusing } from './core-mock';
import { documentsView, enteredDocuments, text } from './fixtures/browse';
import {
  DOCS,
  docsMenu,
  favouriteQuestion,
  navigationSnapshot,
  PAIR,
  PROJECTS,
  projectsMenu,
  STICK,
  withFavourites,
} from './fixtures/navigation';
import { asked, askingDictionary, closed } from './fixtures/questions';
import { argsOf, openBrowse, settled } from './open-browse';

// The favourites as tabs beside the places, on the mocked core. The list, its menus and what a tab opens are the
// core's; the edits made in the favourites picker are in `pickers.spec.ts`.

type Popup = { readonly menu: NativeMenu; readonly x: number; readonly y: number };

const left = (page: Page): Locator => page.getByRole('region', { name: 'Left panel' });
const row = (page: Page): Locator => left(page).getByRole('tablist');
const tab = (page: Page, { name }: FavouriteTabView): Locator => left(page).getByRole('tab', { exact: true, name });
const favouriteTabs = (page: Page): Locator => left(page).locator('[data-favourite]');
const add = (page: Page): Locator => left(page).getByRole('button', { name: 'Add the folder to favourites' });

const popups = async (page: Page): Promise<readonly Popup[]> => (await argsOf(page, 'popup_menu')) as Popup[];

/** The commands of the one menu popped up, once it is. */
const shownMenu = async (
  page: Page,
): Promise<readonly { readonly enabled: boolean; readonly id: string; readonly title: string }[]> => {
  await expect.poll(async () => (await popups(page)).length).toBe(1);

  return ((await popups(page))[0]?.menu.items ?? []).flatMap((item) => (item.kind === 'command' ? [item] : []));
};

const choose = (page: Page, items: Awaited<ReturnType<typeof shownMenu>>, title: string): Promise<void> =>
  pushEvent(page, { item: items.find((item) => item.title === title)?.id ?? '', type: 'menu-activated' });

/** An empty name, under its field. */
const emptyName: Refusal = {
  code: 'invalid-fields',
  fields: [{ field: 'name', text: text('core.field.problem.empty') }],
  text: text('core.error.invalid-fields'),
};

/** What the row of the left panel shows: its tabs, `+` and the free space against the parts that hold them. */
type Row = {
  /** The names cut with an ellipsis. */
  readonly cut: readonly string[];
  /** The ends of the scrolled part that fade. */
  readonly fades: readonly string[];
  /** How far the middle of `+` is from the middle of the tabs. */
  readonly offLine: number;
  /** Whether the tabs do not fit and scroll. */
  readonly scrolls: boolean;
};

const rowOf = (page: Page): Promise<Row> =>
  left(page)
    .locator('.mk-zones-row')
    .evaluate((shown) => {
      const [tabs, plus] = [shown.querySelector('.mk-zones'), shown.querySelector('.mk-favourite-add')];
      if (tabs === null || plus === null) {
        throw new Error('no row of tabs');
      }
      const middle = (part: Element | null): number => {
        const box = part?.getBoundingClientRect();

        return ((box?.top ?? 0) + (box?.bottom ?? 0)) / 2;
      };
      const style = getComputedStyle(tabs);

      return {
        cut: Array.from(shown.querySelectorAll('.mk-zone-name > span'))
          .filter((name) => name.scrollWidth > name.clientWidth)
          .map((name) => name.textContent),
        fades: style.maskImage === 'none' ? [] : (tabs.getAttribute('data-more') ?? '').split(' '),
        offLine: Math.abs(middle(plus) - middle(shown.querySelector('.mk-zone-slot'))),
        scrolls: tabs.scrollWidth > tabs.clientWidth,
      };
    });

const freeSpace = (page: Page): Locator => left(page).getByText('400 kB free of 1 MB', { exact: true });

/** The middle of `shown` is inside the part of the row that is not faded. */
const clearOfTheFade = (shown: Locator): Promise<boolean> =>
  shown.evaluate((button) => {
    const [box, part] = [button.getBoundingClientRect(), button.closest('.mk-zones')?.getBoundingClientRect()];
    const fade = 24;

    return box.left >= (part?.left ?? 0) + fade - 1 && box.right <= (part?.right ?? 0) - fade + 1;
  });

/** More places and favourites than half a window holds, a card with its eject button among them. */
const crowded = (favourite: null | number = null): Snapshot => ({
  ...withFavourites({
    tabs: [
      DOCS,
      PAIR,
      PROJECTS,
      STICK,
      ...['Invoices 2026', 'Photos of the summer', 'Music', 'Downloads'].map((name, index): FavouriteTabView => ({
        available: true,
        id: 20 + index,
        kind: 'folder',
        name,
      })),
    ],
  }),
  left: { ...documentsView(), favourite },
  zones: [ZONE_STARTUP, volumeZone(2, 'CARD', 'removable'), volumeZone(3, 'Backup', 'external')],
});

test.describe('negative cases', () => {
  test('a favourite whose volume is away is greyed and inert', async ({ page }) => {
    await openBrowse(page, { activatePanel: null }, { snapshot: withFavourites() });
    await expect(tab(page, STICK)).toHaveAttribute('aria-disabled', 'true');

    // Playwright's own click waits for an enabled element: the pointer presses where the tab is.
    const box = await tab(page, STICK).boundingBox();
    await page.mouse.click((box?.x ?? 0) + 12, (box?.y ?? 0) + 8);
    await tab(page, STICK).focus();
    await page.keyboard.press('Enter');
    await settled(page);

    expect(await argsOf(page, 'open_favourite')).toEqual([]);
    expect(await argsOf(page, 'favourite_menu')).toEqual([]);
    await expect(page.getByRole('status')).toHaveCount(0);
  });

  test('a list that cannot be changed takes no new favourite and no drag', async ({ page }) => {
    await openBrowse(
      page,
      { favouriteMenu: answering(docsMenu(false), []) },
      { snapshot: withFavourites({ readOnly: true }) },
    );
    await expect(add(page)).toBeDisabled();
    await expect(tab(page, DOCS)).toHaveAttribute('draggable', 'false');

    await tab(page, DOCS).dragTo(tab(page, PROJECTS));
    await tab(page, DOCS).click({ button: 'right' });

    const items = await shownMenu(page);
    expect(items.map(({ enabled, title }) => [title, enabled])).toEqual([
      ['Open in the other panel', true],
      ['Rename…', false],
      ['Remove', false],
    ]);
    expect(await argsOf(page, 'edit_favourites')).toEqual([]);
    await expect(left(page).locator('.mk-zones-row')).toHaveScreenshot(['modern', 'favourite-tabs-read-only.png']);
  });

  test('`+` keeps the focus when the list can no longer be changed', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: withFavourites() });
    await add(page).focus();

    await pushEvent(page, {
      favourites: { readOnly: true, tabs: [DOCS, PAIR, PROJECTS, STICK] },
      removed: null,
      type: 'favourites-changed',
    });
    await expect(add(page)).toBeDisabled();
    await expect(add(page)).toBeFocused();
    await page.keyboard.press('Enter');
    await settled(page);

    expect(await argsOf(page, 'edit_favourites')).toEqual([]);
  });

  test('under increased contrast a crowded row fades no name, a line marks the end', async ({ page }) => {
    await page.emulateMedia({ contrast: 'more' });
    await openBrowse(page, {}, { snapshot: crowded() });
    await expect(favouriteTabs(page)).toHaveCount(8);
    await settled(page);

    expect(await rowOf(page)).toMatchObject({ fades: [], scrolls: true });
    await expect(left(page).locator('.mk-zones-row')).toHaveScreenshot(['modern', 'favourite-tabs-contrast-more.png']);
  });

  test('⌃⌘T on a list that cannot be changed says why', async ({ page }) => {
    const refusal = { code: 'favourites-read-only', fields: [], text: text('core.error.favourites-read-only') };
    await openBrowse(page, { editFavourites: refusing(refusal) }, { snapshot: withFavourites({ readOnly: true }) });

    await page.keyboard.press('Control+Meta+t');

    await expect(page.getByRole('status')).toContainText('The favourites cannot be changed here');
    await expect(page.getByRole('dialog')).toHaveCount(0);
  });

  test('the name dialog refuses an empty name', async ({ page }) => {
    await openBrowse(
      page,
      {
        answerQuestion: refusing(emptyName),
        editFavourites: answering(null, [asked(favouriteQuestion('Documents'))]),
        getDictionary: askingDictionary(),
      },
      { snapshot: navigationSnapshot({ left: documentsView() }) },
    );
    await page.keyboard.press('Control+Meta+t');
    const dialog = page.getByRole('dialog', { name: 'Add to favourites' });
    await expect(dialog.getByRole('textbox', { name: 'Name' })).toBeFocused();

    await page.keyboard.press('Backspace');
    await page.keyboard.press('Enter');

    await expect(dialog.getByText('This cannot be empty.')).toBeVisible();
    await expect(dialog.getByRole('textbox', { name: 'Name' })).toHaveAttribute('aria-invalid', 'true');
    await expect(favouriteTabs(page)).toHaveCount(0);
  });

  test('a favourite removed with its folder is named', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: withFavourites() });
    await expect(favouriteTabs(page)).toHaveCount(4);
    const docs = text('core.picker.name', { name: { kind: 'text', value: DOCS.name } });

    await pushEvent(page, {
      favourites: { readOnly: false, tabs: [PAIR, PROJECTS, STICK] },
      removed: text('core.favourites.removed', { names: { kind: 'list', value: [docs] } }),
      type: 'favourites-changed',
    });

    await expect(page.getByRole('status')).toHaveText('Removed from favourites, as the folder is gone: Docs');
    await expect(favouriteTabs(page)).toHaveText(['Pair', 'Projects', 'Stick']);
  });
});

test.describe('positive cases', () => {
  test("+ asks the name with the folder's name selected", async ({ page }) => {
    const tabs = [{ ...DOCS, name: 'Papers' }];
    await openBrowse(
      page,
      {
        answerQuestion: answering(null, [
          closed(1),
          { favourites: { readOnly: false, tabs }, removed: null, type: 'favourites-changed' },
        ]),
        editFavourites: answering(null, [asked(favouriteQuestion('Documents'))]),
        getDictionary: askingDictionary(),
      },
      { snapshot: navigationSnapshot({ left: documentsView() }) },
    );

    await add(page).focus();
    await page.keyboard.press('Enter');

    const dialog = page.getByRole('dialog', { name: 'Add to favourites' });
    const name = dialog.getByRole('textbox', { name: 'Name' });
    await expect(name).toBeFocused();
    await expect(name).toHaveValue('Documents');
    expect(await name.evaluate((field: HTMLInputElement) => [field.selectionStart, field.selectionEnd])).toEqual([
      0, 9,
    ]);
    expect(await argsOf(page, 'edit_favourites')).toEqual([{ edit: { both: false, kind: 'add', panel: 'left' } }]);
    await expect(dialog).toHaveScreenshot(['modern', 'favourite-add.png'], { caret: 'hide' });

    await page.keyboard.type('Papers');
    await page.keyboard.press('Enter');

    await expect(dialog).toHaveCount(0);
    await expect(favouriteTabs(page)).toHaveText(['Papers']);
    expect(await argsOf(page, 'answer_question')).toMatchObject([
      { answer: 'confirm', values: [{ field: 'name', value: { kind: 'text', value: 'Papers' } }] },
    ]);
  });

  test('the tabs show each kind, the one away and the current one', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: withFavourites() });

    await expect(favouriteTabs(page)).toHaveText(['Docs', 'Pair', 'Projects', 'Stick']);
    await expect(tab(page, DOCS)).toHaveAttribute('aria-current', 'true');
    await expect(left(page).locator('[data-favourite][aria-current]')).toHaveCount(1);
    // The place stays the one selected tab.
    await expect(row(page).getByRole('tab', { selected: true })).toHaveText('Macintosh HD');
    // The other panel shows another folder: none of its tabs is current.
    await expect(
      page.getByRole('region', { name: 'Right panel' }).locator('[data-favourite][aria-current]'),
    ).toHaveCount(0);
    await settled(page);
    await expect(left(page).locator('.mk-zones-row')).toHaveScreenshot(['modern', 'favourite-tabs.png']);
  });

  test("the current favourite's name is underlined, not told by colour alone", async ({ page }) => {
    await openBrowse(page, {}, { snapshot: withFavourites() });
    const name = tab(page, DOCS).locator('.mk-zone-name');
    await settled(page);
    const drawn = await name.screenshot();

    await name.locator('span').evaluate((word) => {
      word.style.textDecoration = 'none';
    });

    expect(Buffer.compare(await name.screenshot(), drawn)).not.toBe(0);
  });

  test('a favourite tab opens its folder', async ({ page }) => {
    await openBrowse(
      page,
      { activatePanel: null, openFavourite: answering(null, [enteredDocuments]) },
      { snapshot: { ...withFavourites(), left: navigationSnapshot().left } },
    );
    await expect(tab(page, DOCS)).not.toHaveAttribute('aria-current');

    await tab(page, DOCS).click();

    await expect(left(page).getByRole('option', { name: /report/u })).toBeVisible();
    expect(await argsOf(page, 'open_favourite')).toEqual([{ favourite: DOCS.id, panel: 'left', target: 'this-panel' }]);
  });

  test('the arrows reach a favourite and Enter opens it', async ({ page }) => {
    await openBrowse(page, { openFavourite: answering(null, []) }, { snapshot: withFavourites() });
    await row(page).getByRole('tab', { name: 'Macintosh HD' }).focus();

    // Past the other place and Docs.
    for (const reached of ['Backup', 'Docs', 'Pair']) {
      await page.keyboard.press('ArrowRight');
      await expect(row(page).getByRole('tab', { exact: true, name: reached })).toBeFocused();
    }
    await page.keyboard.press('Enter');

    await expect
      .poll(() => argsOf(page, 'open_favourite'))
      .toEqual([{ favourite: PAIR.id, panel: 'left', target: 'this-panel' }]);
  });

  test("a group's tab opens its items", async ({ page }) => {
    await openBrowse(
      page,
      { favouriteMenu: answering(projectsMenu(), []), openFavourite: answering(null, []) },
      { snapshot: withFavourites() },
    );
    // The row scrolls to it first: where it is after that is where the menu drops from.
    await tab(page, PROJECTS).scrollIntoViewIfNeeded();
    const box = await tab(page, PROJECTS).boundingBox();

    await tab(page, PROJECTS).click();

    const items = await shownMenu(page);
    expect(items.map((item) => item.title)).toEqual(['Commander', 'Site', 'Rename…', 'Remove']);
    expect(await argsOf(page, 'favourite_menu')).toEqual([{ favourite: PROJECTS.id, panel: 'left' }]);
    // Dropped down under the tab.
    const [popup] = await popups(page);
    expect(Math.abs((popup?.x ?? 0) - (box?.x ?? 0))).toBeLessThanOrEqual(2);
    expect(Math.abs((popup?.y ?? 0) - ((box?.y ?? 0) + (box?.height ?? 0)))).toBeLessThanOrEqual(2);

    await choose(page, items, 'Site');

    await expect
      .poll(() => argsOf(page, 'open_favourite'))
      .toEqual([{ favourite: 11, panel: 'left', target: 'this-panel' }]);
  });

  for (const [title, command, args] of [
    ['Open in the other panel', 'open_favourite', { favourite: DOCS.id, panel: 'left', target: 'other-panel' }],
    ['Rename…', 'edit_favourites', { edit: { favourite: DOCS.id, kind: 'rename' } }],
    ['Remove', 'edit_favourites', { edit: { favourite: DOCS.id, kind: 'remove' } }],
  ] as const) {
    test(`a right-click on a favourite offers ${title}`, async ({ page }) => {
      await openBrowse(
        page,
        {
          editFavourites: answering(null, []),
          favouriteMenu: answering(docsMenu(), []),
          openFavourite: answering(null, []),
        },
        { snapshot: withFavourites() },
      );

      await tab(page, DOCS).click({ button: 'right' });
      await choose(page, await shownMenu(page), title);

      await expect.poll(() => argsOf(page, command)).toEqual([args]);
      expect(await argsOf(page, 'context_menu')).toEqual([]);
    });
  }

  test("the context menu's key on a favourite opens its menu, not the panel's", async ({ page }) => {
    await openBrowse(page, { favouriteMenu: answering(docsMenu(), []) }, { snapshot: withFavourites() });
    await tab(page, DOCS).focus();

    await page.keyboard.press('Shift+F10');

    expect((await shownMenu(page)).map((item) => item.title)).toEqual(['Open in the other panel', 'Rename…', 'Remove']);
    expect(await argsOf(page, 'context_menu')).toEqual([]);
  });

  test('a favourite dragged onto another takes its place', async ({ page }) => {
    await openBrowse(page, { editFavourites: answering(null, []) }, { snapshot: withFavourites() });

    // Both in sight before the drag, as the row scrolls.
    await tab(page, PROJECTS).scrollIntoViewIfNeeded();

    await tab(page, DOCS).dragTo(tab(page, PROJECTS));

    await expect
      .poll(() => argsOf(page, 'edit_favourites'))
      .toEqual([{ edit: { favourite: DOCS.id, group: null, index: 2, kind: 'move' } }]);
    expect(await argsOf(page, 'open_favourite')).toEqual([]);
  });

  test('a crowded row keeps + in sight and scrolls to its last favourite', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: crowded() });
    await expect(favouriteTabs(page)).toHaveCount(8);
    await expect(add(page)).toBeInViewport({ ratio: 1 });
    await expect(freeSpace(page)).toBeInViewport({ ratio: 1 });
    await settled(page);
    // Every name whole; more behind the end alone.
    expect(await rowOf(page)).toEqual({ cut: [], fades: ['end'], offLine: 0, scrolls: true });

    await expect(left(page).locator('.mk-zones-row')).toHaveScreenshot(['modern', 'favourite-tabs-crowded.png']);

    await row(page).getByRole('tab', { name: 'Macintosh HD' }).focus();
    await page.keyboard.press('End');

    await expect(favouriteTabs(page).last()).toBeFocused();
    await expect(favouriteTabs(page).last()).toBeInViewport({ ratio: 1 });
    await expect(add(page)).toBeInViewport({ ratio: 1 });
    await expect(freeSpace(page)).toBeInViewport({ ratio: 1 });
    await expect.poll(async () => (await rowOf(page)).fades).toEqual(['start']);
    await expect(left(page).locator('.mk-zones-row')).toHaveScreenshot(['modern', 'favourite-tabs-scrolled.png']);

    // In the middle both ends have more behind them, and the focused tab is clear of either fade.
    for (let step = 0; step < 3; step += 1) {
      await page.keyboard.press('ArrowLeft');
    }
    const middle = favouriteTabs(page).filter({ hasText: 'Invoices 2026' });
    await expect(middle).toBeFocused();
    await expect.poll(async () => (await rowOf(page)).fades).toEqual(['start', 'end']);
    expect(await clearOfTheFade(middle)).toBe(true);
  });

  test('a narrow panel gives up the free space before `+`, and the names stay whole', async ({ page }) => {
    await page.setViewportSize({ height: 760, width: 900 });
    await openBrowse(page, {}, { snapshot: crowded() });
    await expect(favouriteTabs(page)).toHaveCount(8);
    await settled(page);

    expect(await rowOf(page)).toEqual({ cut: [], fades: ['end'], offLine: 0, scrolls: true });
    await expect(add(page)).toBeInViewport({ ratio: 1 });
    // Whole or not at all: the text is wrapped out of its one line.
    const wrappedOut = await freeSpace(page).evaluate((line) => {
      const words = document.createRange();
      words.selectNodeContents(line);

      return words.getBoundingClientRect().top >= line.getBoundingClientRect().bottom;
    });
    expect(wrappedOut).toBe(true);
    await expect(left(page).locator('.mk-zones-row')).toHaveScreenshot(['modern', 'favourite-tabs-narrow.png']);
  });

  test('the favourite or the place the panel goes to is scrolled into view', async ({ page }) => {
    const snapshot = crowded();
    await openBrowse(page, {}, { snapshot });
    const music = favouriteTabs(page).filter({ hasText: 'Music' });
    const disk = row(page).getByRole('tab', { name: 'Macintosh HD' });
    await expect(disk).toBeInViewport({ ratio: 1 });
    await expect(music).not.toBeInViewport();

    await pushEvent(page, { panel: 'left', type: 'panel-changed', view: { ...snapshot.left, favourite: 22 } });
    await expect(music).toBeInViewport({ ratio: 1 });
    await expect(music).toHaveAttribute('aria-current', 'true');
    // Into a folder of it: no favourite any more, and the row stays where it is.
    await pushEvent(page, { panel: 'left', type: 'panel-changed', view: { ...snapshot.left, favourite: null } });
    await expect(music).not.toHaveAttribute('aria-current');
    await settled(page);
    await expect(music).toBeInViewport({ ratio: 1 });

    await pushEvent(page, {
      panel: 'left',
      type: 'panel-changed',
      view: { ...snapshot.left, favourite: null, zone: 2 },
    });
    await expect(row(page).getByRole('tab', { name: 'CARD' })).toBeInViewport({ ratio: 1 });
  });

  test("a place's bubble stays under its tab as the row scrolls", async ({ page }) => {
    await openBrowse(page, {}, { snapshot: crowded() });
    const backup = row(page).getByRole('tab', { name: 'Backup' });
    // By the keyboard: a pointer would be over another tab once the row has scrolled.
    await row(page).getByRole('tab', { name: 'CARD' }).focus();
    await page.keyboard.press('ArrowRight');
    await expect(backup).toBeFocused();
    const bubble = left(page).getByRole('tooltip');
    await expect(bubble).toBeVisible();
    const apart = async (): Promise<number> =>
      Math.abs(((await bubble.boundingBox())?.x ?? 0) - ((await backup.boundingBox())?.x ?? 0));
    expect(await apart()).toBeLessThanOrEqual(2);

    await row(page).evaluate((tabs) => {
      tabs.scrollLeft += 40;
    });

    await expect.poll(apart).toBeLessThanOrEqual(2);
    // Under the row, not over the tabs.
    expect((await bubble.boundingBox())?.y ?? 0).toBeGreaterThan((await backup.boundingBox())?.y ?? Infinity);
  });
});
