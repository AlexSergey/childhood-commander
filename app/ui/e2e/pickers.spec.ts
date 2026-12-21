import { expect, type Locator, type Page, test } from '@playwright/test';

import type { PickerView, Refusal } from '../src/ipc/bindings.generated';

import { answering, inSequence, pushEvent, refusing, type Scripted } from './core-mock';
import { text } from './fixtures/browse';
import { FAVOURITES, GROUP, HISTORY, pickersSnapshot, PLACES } from './fixtures/pickers';
import { argsOf, commandNames, openBrowse, settled, takenKeys, watchKeys } from './open-browse';

// The pickers on the mocked core, by the keyboard alone: ⌥↓ and ⌥F1 open a list, typing filters it or picks by a
// letter, ↓ and Enter pick, Escape closes. What a list holds and the filter are the core's; the highlight is the UI's.

const left = (page: Page): Locator => page.getByRole('region', { name: 'Left panel' });
const list = (page: Page, title: string): Locator => left(page).getByRole('listbox', { name: title });

const shown = (picker: null | PickerView): Scripted => answering(null, [{ picker, type: 'picker-changed' }]);

/** What the core says of a pick of a folder that is gone. */
const gone: Refusal = { code: 'place-missing', fields: [], text: text('core.error.place-missing') };

/** Opens the app with the pickers' keys bound; the core answers `picker` with `answers` in turn, the first opens. */
const open = async (page: Page, ...answers: readonly Scripted[]): Promise<void> => {
  await openBrowse(page, { picker: inSequence(...answers) }, { snapshot: pickersSnapshot() });
};

test.describe('negative cases', () => {
  test('⌘⌫ held removes one favourite, and the next row is the highlighted one', async ({ page }) => {
    const without: PickerView = { ...FAVOURITES, items: FAVOURITES.items.filter((item) => item.id !== 2) };
    await openBrowse(
      page,
      {
        editFavourites: inSequence(answering(null, [{ picker: without, type: 'picker-changed' }]), answering(null, [])),
        picker: inSequence(shown(FAVOURITES)),
      },
      { snapshot: pickersSnapshot() },
    );
    await page.keyboard.press('Alt+ArrowDown');
    await expect(list(page, 'Favourites')).toBeFocused();
    await page.keyboard.press('ArrowDown');

    await page.keyboard.down('Meta');
    await page.keyboard.down('Backspace');
    await expect(list(page, 'Favourites').getByRole('option')).toHaveCount(2);
    // Down again without going up: the browser's own repeat.
    await page.keyboard.down('Backspace');
    await page.keyboard.down('Backspace');
    await page.keyboard.up('Backspace');
    await page.keyboard.up('Meta');
    await settled(page);

    expect(await argsOf(page, 'edit_favourites')).toEqual([{ edit: { favourite: 2, kind: 'remove' } }]);
    await expect(list(page, 'Favourites').getByRole('option', { selected: true })).toContainText('Projects');
  });

  test('another list opened after ↓ ↓ and Escape starts on its first row', async ({ page }) => {
    const places: PickerView = { ...PLACES, items: PLACES.items.map((item) => ({ ...item, id: item.id + 100 })) };
    await open(page, shown(HISTORY), shown(null), shown(places), answering(null, []));
    await page.keyboard.press('Alt+ArrowDown');
    await expect(list(page, 'History')).toBeFocused();
    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('ArrowDown');
    await expect(list(page, 'History').getByRole('option', { selected: true })).toContainText('Old project');
    await page.keyboard.press('Escape');
    await expect(list(page, 'History')).toHaveCount(0);

    await page.keyboard.press('Alt+F1');

    await expect(list(page, 'Places').getByRole('option', { selected: true })).toContainText('Macintosh HD');
    await page.keyboard.press('Enter');
    await expect
      .poll(async () => (await argsOf(page, 'picker')).at(-1))
      .toEqual({ request: { item: 101, kind: 'pick', target: 'this-panel' } });
  });

  test('↓ right after ⌘⌫ keeps the row it goes to', async ({ page }) => {
    const without: PickerView = { ...FAVOURITES, items: FAVOURITES.items.filter((item) => item.id !== 2) };
    await openBrowse(
      page,
      { editFavourites: null, picker: inSequence(shown(FAVOURITES)) },
      { snapshot: pickersSnapshot() },
    );
    await page.keyboard.press('Alt+ArrowDown');
    await expect(list(page, 'Favourites')).toBeFocused();

    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('Meta+Backspace');
    await page.keyboard.press('ArrowDown');
    await pushEvent(page, { picker: without, type: 'picker-changed' });

    await expect(list(page, 'Favourites').getByRole('option')).toHaveCount(2);
    await expect(list(page, 'Favourites').getByRole('option', { selected: true })).toContainText('Projects');
  });

  test("the files' keys do nothing over a list, ⌘Q is left to the app", async ({ page }) => {
    await open(page, shown({ ...HISTORY, typed: 'o' }));
    await page.keyboard.press('Alt+ArrowDown');
    await expect(list(page, 'History')).toBeFocused();
    await watchKeys(page);

    for (const key of ['Meta+Backspace', 'Alt+Meta+Backspace', 'F5', 'F6', 'F7', 'F8']) {
      await page.keyboard.press(key);
    }
    await page.keyboard.press('Meta+q');
    await settled(page);

    expect(await takenKeys(page)).toEqual([
      'Backspace:true',
      'Backspace:true',
      'F5:true',
      'F6:true',
      'F7:true',
      'F8:true',
      'q:false',
    ]);
    expect(await argsOf(page, 'run_action')).toEqual([]);
    expect(await argsOf(page, 'picker')).toHaveLength(1);
    await expect(list(page, 'History')).toBeVisible();
  });

  test('a missing item is greyed and not picked', async ({ page }) => {
    await open(page, shown(HISTORY), refusing(gone));
    await page.keyboard.press('Alt+ArrowDown');
    await expect(list(page, 'History')).toBeFocused();

    const project = list(page, 'History').getByRole('option', { name: /Old project/u });
    await expect(project).toHaveAttribute('aria-disabled', 'true');
    await expect(project).toContainText('Not there now');

    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('Enter');

    await expect(page.getByRole('status')).toHaveText('This folder is not there, or its disk is not connected.');
    await expect(list(page, 'History')).toBeVisible();
    await expect(list(page, 'History').getByRole('option', { selected: true })).toContainText('Old project');
    expect(await argsOf(page, 'picker')).toEqual([
      { request: { kind: 'open', list: 'history', panel: 'left' } },
      { request: { item: 3, kind: 'pick', target: 'this-panel' } },
    ]);
  });

  test('Escape leaves a group, then closes', async ({ page }) => {
    await open(page, shown(FAVOURITES), shown(GROUP), shown(FAVOURITES), shown(null));
    await page.keyboard.press('Alt+ArrowDown');
    await expect(list(page, 'Favourites')).toBeFocused();
    await page.keyboard.press('ArrowUp');
    await page.keyboard.press('Enter');
    await expect(list(page, 'Favourites › Projects').getByRole('option')).toHaveCount(1);

    await page.keyboard.press('Escape');
    await expect(list(page, 'Favourites').getByRole('option')).toHaveCount(3);
    await page.keyboard.press('Escape');

    await expect(left(page).getByRole('option', { name: /Documents/u })).toBeVisible();
    expect((await argsOf(page, 'picker')).slice(1)).toEqual([
      { request: { item: 3, kind: 'pick', target: 'this-panel' } },
      { request: { group: null, kind: 'enter' } },
      { request: { kind: 'close' } },
    ]);
  });

  test('Escape closes the list and gives the keys back to the panel', async ({ page }) => {
    await open(page, shown(HISTORY), shown(null));
    await page.keyboard.press('Alt+ArrowDown');
    await expect(list(page, 'History')).toBeVisible();

    await page.keyboard.press('Tab');
    await settled(page);
    expect(await commandNames(page)).not.toContain('activate_panel');
    await page.keyboard.press('Escape');

    await expect(list(page, 'History')).toHaveCount(0);
    await expect(left(page).getByRole('option', { name: /Documents/u })).toBeVisible();
    await page.keyboard.press('Tab');
    await expect.poll(() => commandNames(page)).toContain('activate_panel');
  });
});

test.describe('positive cases', () => {
  test('⌥↓ shows the history, ↓ and Enter pick', async ({ page }) => {
    await open(page, shown(HISTORY), answering(null, []));

    await page.keyboard.press('Alt+ArrowDown');

    const rows = list(page, 'History').getByRole('option');
    await expect(rows).toHaveCount(3);
    await expect(rows.nth(0)).toContainText('Home');
    await expect(rows.nth(0)).toHaveAttribute('aria-selected', 'true');
    await expect(rows.nth(2)).toContainText('Not there now');

    await page.keyboard.press('ArrowDown');
    await expect(rows.nth(1)).toHaveAttribute('aria-selected', 'true');
    await expect(left(page)).toHaveScreenshot(['modern', 'picker-history.png']);
    await page.keyboard.press('Enter');

    await expect
      .poll(() => argsOf(page, 'picker'))
      .toEqual([
        { request: { kind: 'open', list: 'history', panel: 'left' } },
        { request: { item: 2, kind: 'pick', target: 'this-panel' } },
      ]);
  });

  test('a letter picks a place', async ({ page }) => {
    await open(page, shown(PLACES), shown(null));

    await page.keyboard.press('Alt+F1');

    const rows = list(page, 'Places').getByRole('option');
    await expect(rows).toHaveCount(5);
    await expect(rows.nth(1)).toContainText('Its disk is not connected');

    await page.keyboard.press('ArrowDown');
    await expect(rows.nth(1)).toHaveAttribute('aria-selected', 'true');
    await expect(left(page)).toHaveScreenshot(['modern', 'picker-places.png']);

    await page.keyboard.press('h');

    await expect
      .poll(() => argsOf(page, 'picker'))
      .toEqual([
        { request: { kind: 'open', list: 'places', panel: 'left' } },
        { request: { kind: 'typed', target: 'this-panel', text: 'h' } },
      ]);
    // The core opened the place and closed the list: the rows are back and the keys are the panel's.
    await expect(list(page, 'Places')).toHaveCount(0);
    await expect(left(page).getByRole('option', { name: /Documents/u })).toBeVisible();
  });

  test('typing filters the places', async ({ page }) => {
    // `u` is no place's letter: the core filters by it at once.
    const typed = (letters: string, ids: readonly number[]): PickerView => ({
      ...PLACES,
      items: PLACES.items.filter((item) => ids.includes(item.id)),
      typed: letters,
    });
    await open(page, shown(PLACES), shown(typed('u', [2, 4])), shown(typed('up', [2])), shown(typed('u', [2, 4])));
    await page.keyboard.press('Alt+F1');
    const rows = list(page, 'Places').getByRole('option');
    await expect(rows).toHaveCount(5);

    await page.keyboard.type('up');

    await expect(rows).toHaveText([/Backup/u]);
    await expect(left(page).getByText('up', { exact: true })).toBeVisible();

    await page.keyboard.press('Backspace');

    await expect(rows).toHaveText([/Backup/u, /Documents/u]);
    expect((await argsOf(page, 'picker')).slice(1)).toEqual(
      ['u', 'up', 'u'].map((letters) => ({ request: { kind: 'typed', target: 'this-panel', text: letters } })),
    );
  });

  test('⌘ with a letter picks for the other panel', async ({ page }) => {
    await open(page, shown(PLACES), answering(null, []));
    await page.keyboard.press('Alt+F1');
    await expect(list(page, 'Places')).toBeFocused();

    await page.keyboard.press('Meta+d');

    await expect
      .poll(() => argsOf(page, 'picker'))
      .toEqual([
        { request: { kind: 'open', list: 'places', panel: 'left' } },
        { request: { kind: 'typed', target: 'other-panel', text: 'd' } },
      ]);
  });

  test('a favourite dragged onto a group moves into it', async ({ page }) => {
    await openBrowse(
      page,
      { editFavourites: answering(null, []), picker: inSequence(shown(FAVOURITES)) },
      { snapshot: pickersSnapshot() },
    );
    await page.keyboard.press('Alt+ArrowDown');
    const rows = list(page, 'Favourites').getByRole('option');
    await expect(rows).toHaveCount(3);

    await rows.nth(1).dragTo(rows.nth(2));

    await expect
      .poll(() => argsOf(page, 'edit_favourites'))
      .toEqual([{ edit: { favourite: 2, group: 3, index: 4_294_967_295, kind: 'move' } }]);
    await expect(list(page, 'Favourites')).toBeFocused();
  });
});
