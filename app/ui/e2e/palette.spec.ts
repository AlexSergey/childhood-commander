import { expect, type Locator, type Page, test } from '@playwright/test';

import type { NativeMenuBar } from '../src/ipc/bindings.generated';

import { answering, inSequence, pushEvent } from './core-mock';
import { emptyQueryLines, nfLines, paletteSnapshot } from './fixtures/palette';
import { asked, askingDictionary, questions, titles } from './fixtures/questions';
import { argsOf, commandNames, openBrowse, settled } from './open-browse';

// The command palette on the mocked core: ⇧⌘P, the lines of a query, the highlight, Enter and Escape.

type Answers = Parameters<typeof openBrowse>[1];

const open = (page: Page, answers: Answers = {}): Promise<void> =>
  openBrowse(
    page,
    {
      findCommands: inSequence(answering(emptyQueryLines(), []), answering(nfLines(), [])),
      getDictionary: askingDictionary(),
      runAction: null,
      ...answers,
    },
    { snapshot: paletteSnapshot() },
  );

const palette = (page: Page): Locator => page.getByRole('dialog', { name: 'Find a command' });
const field = (page: Page): Locator => palette(page).getByRole('combobox');
const lines = (page: Page): Locator => palette(page).getByRole('option');

/** The id the shell was given for the item titled `title` in the last bar sent. */
const idOfItem = async (page: Page, title: string): Promise<string> => {
  const sent = (await argsOf(page, 'set_menu')) as readonly { menu: NativeMenuBar }[];
  const item = sent
    .at(-1)
    ?.menu.menus.flatMap((entry) => entry.items)
    .find((candidate) => candidate.kind === 'command' && candidate.title === title);

  if (item?.kind !== 'command') {
    throw new Error(`The bar has no item "${title}"`);
  }

  return item.id;
};

/** The palette opened by its key, with the lines of the empty query shown. */
const openPalette = async (page: Page): Promise<void> => {
  await page.keyboard.press('Meta+Shift+P');
  await expect(palette(page)).toBeVisible();
  await expect(lines(page)).toHaveCount(4);
};

test.describe('negative cases', () => {
  test('⇧⌘P does nothing while a question is shown', async ({ page }) => {
    await open(page);
    await pushEvent(page, asked(questions.trash));
    await expect(page.getByRole('dialog', { name: titles.trash })).toBeVisible();

    await page.keyboard.press('Meta+Shift+P');

    await settled(page);
    await expect(palette(page)).toHaveCount(0);
    expect(await commandNames(page)).not.toContain('find_commands');
  });

  test('Enter on a greyed line runs nothing and the palette stays', async ({ page }) => {
    await open(page);
    await openPalette(page);
    await field(page).fill('nf');
    await expect(lines(page)).toHaveCount(2);

    await page.keyboard.press('ArrowDown');
    await expect(lines(page).nth(1)).toHaveAttribute('aria-selected', 'true');
    await page.keyboard.press('Enter');

    await settled(page);
    await expect(palette(page)).toBeVisible();
    expect(await commandNames(page)).not.toContain('run_action');
  });

  test('Escape closes it, nothing runs and the focus is back in the panel', async ({ page }) => {
    await open(page);
    // The panels hold no focusable list: the focus is on a zone tab of the panel, and comes back to it.
    const segment = page.getByRole('region', { name: 'Left panel' }).getByRole('tab', { name: 'Macintosh HD' });

    await segment.focus();
    await openPalette(page);
    await page.keyboard.press('Escape');

    await expect(palette(page)).toHaveCount(0);
    await expect(segment).toBeFocused();
    expect(await commandNames(page)).not.toContain('run_action');
  });

  test('a query that matches nothing says so', async ({ page }) => {
    await open(page, { findCommands: inSequence(answering(emptyQueryLines(), []), answering([], [])) });
    await openPalette(page);

    await field(page).fill('zzz');

    await expect(palette(page).getByText('No command matches')).toBeVisible();
    await expect(lines(page)).toHaveCount(0);
  });
});

test.describe('positive cases', () => {
  test('⇧⌘P opens it and lists the lines of an empty query', async ({ page }) => {
    await open(page);

    await openPalette(page);

    await expect(field(page)).toBeFocused();
    await expect(lines(page)).toContainText(['Settings…', 'New folder', 'Rename', 'Find a command…']);
    await expect(lines(page).nth(1)).toContainText('F7');
    await expect(lines(page).nth(2)).toHaveAttribute('aria-disabled', 'true');
    expect(await argsOf(page, 'find_commands')).toEqual([{ query: '' }]);
  });

  test('typing narrows the lines and marks the matched letters', async ({ page }) => {
    await open(page);
    await openPalette(page);

    await field(page).fill('nf');

    await expect(lines(page)).toHaveCount(2);
    await expect(lines(page).first().locator('mark')).toHaveText(['N', 'f']);
    await expect(lines(page).first()).toHaveAttribute('aria-selected', 'true');
    expect(await argsOf(page, 'find_commands')).toEqual([{ query: '' }, { query: 'nf' }]);
  });

  test("↓ then Enter runs the line's command and closes", async ({ page }) => {
    await open(page);
    await openPalette(page);

    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('Enter');

    await expect(palette(page)).toHaveCount(0);
    await expect
      .poll(() => argsOf(page, 'run_action'))
      .toEqual([{ action: 'file-operations.make-folder', panel: 'left' }]);
  });

  test('a core command runs as its key would', async ({ page }) => {
    await open(page);
    await openPalette(page);

    await page.keyboard.press('Enter');

    await expect(palette(page)).toHaveCount(0);
    await expect(page.getByRole('region', { name: 'Settings' })).toBeVisible();
  });

  test('Commands › Find a command… opens it', async ({ page }) => {
    await open(page);
    await pushEvent(page, { item: await idOfItem(page, 'Find a command…'), type: 'menu-activated' });

    await expect(palette(page)).toBeVisible();
    await expect(field(page)).toBeFocused();
  });
});
