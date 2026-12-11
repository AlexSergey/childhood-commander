import { expect, type Locator, type Page, test } from '@playwright/test';

import type { EntryView, Event, MenuBar, NativeMenuBar, SizeView } from '../src/ipc/bindings.generated';

import { answering, pushEvent } from './core-mock';
import { browseSnapshot, DOCUMENTS, NOTES, panelView, PARENT, PHOTOS, README, text } from './fixtures/browse';
import { asked, askingDictionary, closed, questions, titles } from './fixtures/questions';
import { argsOf, openBrowse } from './open-browse';

// The keys of the selection and of the folder sizes ask the core; its answers and the panels it sends are mocked.

const left = (page: Page): Locator => page.getByRole('region', { name: 'Left panel' });

const count = (value: number): { readonly kind: 'count'; readonly value: number } => ({ kind: 'count', value });

const documentsRow = (page: Page): Locator => left(page).getByRole('option', { name: /Documents/ });

/**
 * The left panel with `Documents` as `size` and selected or not, the cursor on `cursor`, the status as the core says.
 */
const leftWith = (size: SizeView, selected: boolean, cursor: number, status: ReturnType<typeof text>): Event => {
  const documents: EntryView = { ...DOCUMENTS, selected, size };

  return {
    panel: 'left',
    type: 'panel-changed',
    view: {
      ...panelView({ cursor, entries: [documents, PHOTOS, NOTES, README], status }),
      selected: selected ? 1 : 0,
    },
  };
};

const summary = (key: string, size: boolean): ReturnType<typeof text> =>
  text(key, {
    count: count(4),
    selected: count(1),
    ...(size ? { size: { kind: 'size' as const, value: key.endsWith('at-least') ? 0 : 4096 } } : {}),
  });

const counting = leftWith({ kind: 'counting' }, true, PHOTOS.id, summary('core.panel.summary.at-least', true));
const sized = leftWith(
  { bytes: 4096, kind: 'counted', partial: false },
  true,
  PHOTOS.id,
  summary('core.panel.summary.sized', true),
);
const cancelled = leftWith({ kind: 'unknown' }, false, DOCUMENTS.id, summary('core.panel.summary', false));

const sizeCell = (page: Page): Locator => documentsRow(page).locator('.mk-cell-size');

/** The bar with the compare's menu item, as the core sends it. */
const compareBar: MenuBar = {
  menus: [
    {
      id: 'selection',
      items: [
        {
          checked: null,
          chord: null,
          command: { kind: 'compare-panels' },
          enabled: true,
          kind: 'command',
          title: text('core.command.compare-panels.name'),
        },
      ],
      title: text('core.menu.selection'),
    },
  ],
  user: [],
};

/** The left panel on `notes.txt`; `compare_panels` asks the compare form and `answer_question` closes it. */
const openComparing = (page: Page, answered: readonly Event[]): Promise<void> =>
  openBrowse(
    page,
    {
      answerQuestion: answering(null, answered),
      comparePanels: answering(null, [asked(questions.comparePanels)]),
      getDictionary: askingDictionary(),
    },
    { snapshot: { ...browseSnapshot({}, NOTES.id), menu: compareBar } },
  );

/** Chooses the compare in the menu: the id the shell was given for it is activated. */
const chooseCompare = async (page: Page): Promise<Locator> => {
  const compareItem = async (): Promise<null | string> => {
    const sent = (await argsOf(page, 'set_menu')) as readonly { menu: NativeMenuBar }[];
    const item = sent
      .flatMap((call) => call.menu.menus)
      .flatMap((menu) => menu.items)
      .find((candidate) => candidate.kind === 'command' && candidate.title === 'Compare the panels…');

    return item?.kind === 'command' ? item.id : null;
  };

  await expect.poll(compareItem).not.toBeNull();
  await pushEvent(page, { item: (await compareItem()) ?? '', type: 'menu-activated' });
  const dialog = page.getByRole('dialog', { name: titles.comparePanels });

  await expect(dialog).toBeVisible();

  return dialog;
};

/** The left panel once the compare selected `notes.txt`: the status is the core's. */
const compared: Event = {
  panel: 'left',
  type: 'panel-changed',
  view: {
    ...panelView({
      cursor: NOTES.id,
      entries: [DOCUMENTS, PHOTOS, { ...NOTES, selected: true }, README],
      status: text('core.panel.compared', { count: count(1) }),
    }),
    selected: 1,
  },
};

/** The left panel with `selected` entries marked, the cursor on `cursor`, the status as the core says. */
const leftSelecting = (entries: readonly EntryView[], cursor: number, status: ReturnType<typeof text>): Event => ({
  panel: 'left',
  type: 'panel-changed',
  view: {
    ...panelView({ cursor, entries, status }),
    selected: entries.filter((entry) => entry.selected).length,
  },
});

const marked = (entry: EntryView): EntryView => ({ ...entry, selected: true });

/** The status the core words for the panel: the sized form with 1 000 bytes, or the at-least one. */
const sizedStatus = (key: string): ReturnType<typeof text> =>
  text(key, { count: count(4), selected: count(2), size: { kind: 'size', value: 1000 } });

/** Opens the app on the home folder, the cursor on `notes.txt`, `answers` given to the core. */
const openOnNotes = (page: Page, answers: Parameters<typeof openBrowse>[1] = {}): Promise<void> =>
  openBrowse(page, answers, { snapshot: browseSnapshot({}, NOTES.id) });

test.describe('negative cases', () => {
  test('Escape on the compare form selects nothing', async ({ page }) => {
    await openComparing(page, [closed(1)]);
    const dialog = await chooseCompare(page);

    await page.keyboard.press('Escape');

    await expect(dialog).toHaveCount(0);
    await expect.poll(() => argsOf(page, 'answer_question')).toMatchObject([{ answer: 'cancel' }]);
    await expect(left(page).getByRole('option')).toHaveCount(5);
    await expect(left(page).locator('[data-selected]')).toHaveCount(0);
    await expect(left(page).locator('.mk-status')).toHaveText('4 items, 0 selected');
  });

  test('Meta+A in the mask field selects its text and sends no select', async ({ page }) => {
    await openOnNotes(page, {
      getDictionary: askingDictionary(),
      select: answering(null, []),
      selectByMask: answering(null, [asked(questions.selectByMask)]),
    });

    await page.keyboard.press('Shift+Equal');
    const dialog = page.getByRole('dialog', { name: titles.selectByMask });
    const mask = dialog.getByRole('textbox', { name: 'Mask' });

    await expect(mask).toBeFocused();
    await page.keyboard.press('ArrowLeft');
    await expect.poll(() => mask.evaluate((field: HTMLInputElement) => field.selectionEnd)).toBe(0);
    await page.keyboard.press('Meta+A');

    await expect
      .poll(() =>
        mask.evaluate((field: HTMLInputElement) => [field.selectionStart, field.selectionEnd, field.value.length]),
      )
      .toEqual([0, 5, 5]);
    expect(await argsOf(page, 'select')).toEqual([]);
  });

  test('Space on the parent row sends toggle-by-key and selects nothing', async ({ page }) => {
    await openBrowse(
      page,
      {
        select: answering(null, [
          leftSelecting([DOCUMENTS, PHOTOS, NOTES, README], PARENT.id, summary('core.panel.summary', false)),
        ]),
      },
      { snapshot: browseSnapshot({}, PARENT.id) },
    );

    await page.keyboard.press('Space');

    await expect
      .poll(() => argsOf(page, 'select'))
      .toEqual([{ panel: 'left', request: { entry: PARENT.id, kind: 'toggle-by-key' } }]);
    await expect(left(page).getByRole('option')).toHaveCount(5);
    await expect(left(page).locator('[data-selected]')).toHaveCount(0);
  });

  test('Escape stops the sizing and the size is empty again', async ({ page }) => {
    await openBrowse(page, {
      cancelSizing: answering(null, [cancelled]),
      select: answering(null, [
        leftWith({ kind: 'counting' }, false, DOCUMENTS.id, summary('core.panel.summary', false)),
      ]),
    });

    await page.keyboard.press('Space');
    await expect(sizeCell(page)).toHaveText('Counting…');
    await page.keyboard.press('Escape');

    await expect.poll(() => argsOf(page, 'cancel_sizing')).toEqual([{ panel: 'left' }]);
    await expect(sizeCell(page)).toHaveText('');
  });
});

test.describe('positive cases', () => {
  test('Space on a folder selects it, moves on and shows its size', async ({ page }) => {
    await openBrowse(page, { select: answering(null, [counting]) });
    const status = left(page).locator('.mk-status');

    await page.keyboard.press('Space');

    await expect
      .poll(() => argsOf(page, 'select'))
      .toEqual([{ panel: 'left', request: { entry: DOCUMENTS.id, kind: 'toggle-by-key' } }]);
    await expect(sizeCell(page)).toHaveText('Counting…');
    await expect(status).toHaveText('4 items, 1 selected, at least 0 bytes');

    await pushEvent(page, sized);

    await expect(sizeCell(page)).toHaveText('4.1 kB');
    await expect(status).toHaveText('4 items, 1 selected, 4.1 kB');
  });

  test('Meta+A selects every entry with one select', async ({ page }) => {
    const everything = [DOCUMENTS, PHOTOS, NOTES, README].map(marked);

    await openOnNotes(page, {
      select: answering(null, [leftSelecting(everything, NOTES.id, summary('core.panel.summary', false))]),
    });

    await page.keyboard.press('Meta+A');

    await expect.poll(() => argsOf(page, 'select')).toEqual([{ panel: 'left', request: { kind: 'all' } }]);
    await expect(left(page).locator('[data-selected]')).toHaveCount(4);
    await expect(left(page).getByRole('option', { name: /\.\./u })).not.toHaveAttribute('data-selected');
  });

  test('keypad * inverts the selection', async ({ page }) => {
    await openOnNotes(page, { select: answering(null, []) });

    await page.keyboard.press('NumpadMultiply');

    await expect.poll(() => argsOf(page, 'select')).toEqual([{ panel: 'left', request: { kind: 'invert' } }]);
  });

  test('Shift+ArrowDown selects as the cursor moves', async ({ page }) => {
    await openBrowse(page, {
      select: answering(null, [leftWith({ kind: 'unknown' }, true, PHOTOS.id, summary('core.panel.summary', false))]),
    });

    await page.keyboard.press('Shift+ArrowDown');

    await expect
      .poll(() => argsOf(page, 'select'))
      .toEqual([{ panel: 'left', request: { kind: 'sweep', to: { kind: 'next' } } }]);
    await expect(documentsRow(page)).toHaveAttribute('data-selected');
    await expect(left(page).getByRole('option', { selected: true })).toContainText('Photos');
  });

  test('Control+Meta+R restores the selection', async ({ page }) => {
    await openOnNotes(page, { select: answering(null, []) });

    await page.keyboard.press('Control+Meta+R');

    await expect.poll(() => argsOf(page, 'select')).toEqual([{ panel: 'left', request: { kind: 'restore' } }]);
  });

  test('the status line says the selected size', async ({ page }) => {
    const chosen = [marked(DOCUMENTS), marked(PHOTOS), NOTES, README];
    const status = left(page).locator('.mk-status');

    await openOnNotes(page);
    await pushEvent(page, leftSelecting(chosen, NOTES.id, sizedStatus('core.panel.summary.sized')));

    await expect(status).toHaveText('4 items, 2 selected, 1 kB');

    await pushEvent(page, leftSelecting(chosen, NOTES.id, sizedStatus('core.panel.summary.at-least')));

    await expect(status).toHaveText('4 items, 2 selected, at least 1 kB');
  });

  test('Option Shift Enter computes every folder’s size', async ({ page }) => {
    await openBrowse(page, { sizeFolders: answering(null, []) }, { snapshot: browseSnapshot({}, DOCUMENTS.id) });

    await page.keyboard.press('Alt+Shift+Enter');

    await expect.poll(() => argsOf(page, 'size_folders')).toEqual([{ panel: 'left', which: 'all' }]);
  });

  test("the menu's compare asks the form and Enter compares", async ({ page }) => {
    await openComparing(page, [closed(1), compared]);
    const dialog = await chooseCompare(page);

    await expect.poll(() => argsOf(page, 'compare_panels')).toEqual([{}]);
    await expect(dialog.getByRole('combobox', { name: 'Also select' })).toHaveValue('newer');
    await expect(dialog.getByRole('option', { name: 'The newer file' })).toBeAttached();
    await expect(dialog.getByRole('switch', { name: 'Folders too' })).not.toBeChecked();
    await expect(dialog.getByRole('switch', { name: 'Ignore case' })).toBeChecked();
    await page.keyboard.press('Enter');

    await expect(dialog).toHaveCount(0);
    await expect.poll(() => argsOf(page, 'answer_question')).toMatchObject([{ answer: 'confirm' }]);
    await expect(left(page).locator('[data-selected]')).toHaveCount(1);
    await expect(left(page).locator('[data-selected]')).toContainText('notes');
    await expect(left(page).locator('.mk-status')).toHaveText('1 entry differs from the other panel');
  });

  test('the choice and the boxes are sent as set', async ({ page }) => {
    await openComparing(page, [closed(1), compared]);
    const dialog = await chooseCompare(page);

    await dialog.getByRole('combobox', { name: 'Also select' }).selectOption({ label: 'Files of another size' });
    await dialog.getByRole('switch', { name: 'Folders too' }).focus();
    await page.keyboard.press('Space');
    await dialog.getByRole('button', { name: 'Compare' }).click();

    await expect(dialog).toHaveCount(0);
    await expect
      .poll(() => argsOf(page, 'answer_question'))
      .toMatchObject([
        {
          answer: 'confirm',
          values: [
            { field: 'differ', value: { kind: 'choice', value: 'size' } },
            { field: 'folders', value: { kind: 'check', value: true } },
            { field: 'ignore-case', value: { kind: 'check', value: true } },
          ],
        },
      ]);
  });
});
