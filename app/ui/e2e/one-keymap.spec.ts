import { expect, type Locator, type Page, test } from '@playwright/test';

import type { NativeItem, NativeMenuBar } from '../src/ipc/bindings.generated';

import { answering, pushEvent } from './core-mock';
import { buttonsSnapshot } from './fixtures/buttons';
import { classicBar } from './fixtures/menus';
import { emptyQueryLines } from './fixtures/palette';
import { argsOf, commandNames, openBrowse, settled } from './open-browse';

// One keymap: the key, the menu item, the button and the palette's line of New folder send the same command.

const NEW_FOLDER_SENT = { action: 'file-operations.make-folder', panel: 'left' };

const open = (page: Page): Promise<void> =>
  openBrowse(
    page,
    { findCommands: answering(emptyQueryLines(), []), runAction: null },
    { snapshot: { ...buttonsSnapshot(true), menu: classicBar() } },
  );

const palette = (page: Page): Locator => page.getByRole('dialog', { name: 'Find a command' });
const lines = (page: Page): Locator => palette(page).getByRole('option');
const button = (page: Page, name: string): Locator =>
  page.getByRole('toolbar', { name: 'Buttons' }).getByRole('button', { name });

const openPalette = async (page: Page): Promise<void> => {
  await page.keyboard.press('Meta+Shift+P');
  await expect(palette(page)).toBeVisible();
  await expect(lines(page)).toHaveCount(4);
};

/** The id the shell was given for the item titled `title` in the last bar sent. */
const idOfItem = async (page: Page, title: string): Promise<string> => {
  const sent = (await argsOf(page, 'set_menu')) as readonly { menu: NativeMenuBar }[];
  const items = sent.at(-1)?.menu.menus.flatMap((entry) => entry.items) ?? [];
  const item: NativeItem | undefined = items.find(
    (candidate) => candidate.kind === 'command' && candidate.title === title,
  );

  if (item?.kind !== 'command') {
    throw new Error(`The bar has no item "${title}"`);
  }

  return item.id;
};

test.describe('negative cases', () => {
  test('a greyed button and a greyed palette line send nothing', async ({ page }) => {
    await open(page);
    await expect(button(page, 'Rename')).toHaveAttribute('aria-disabled', 'true');
    await button(page, 'Rename').focus();
    await page.keyboard.press('Enter');

    await openPalette(page);
    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('ArrowDown');
    await expect(lines(page).nth(2)).toHaveAttribute('aria-selected', 'true');
    await expect(lines(page).nth(2)).toHaveAttribute('aria-disabled', 'true');
    await page.keyboard.press('Enter');

    await settled(page);
    await expect(palette(page)).toBeVisible();
    expect(await commandNames(page)).not.toContain('run_action');
  });
});

test.describe('positive cases', () => {
  test('F7, the menu item, the button and the palette line send the same run_action', async ({ page }) => {
    await open(page);
    const sent = (): Promise<readonly unknown[]> => argsOf(page, 'run_action');

    await page.keyboard.press('F7');
    await expect.poll(sent).toEqual([NEW_FOLDER_SENT]);

    const id = await idOfItem(page, 'New folder');

    expect(id.startsWith('m:')).toBe(true);
    await pushEvent(page, { item: id, type: 'menu-activated' });
    await expect.poll(sent).toEqual([NEW_FOLDER_SENT, NEW_FOLDER_SENT]);

    await button(page, 'New folder').focus();
    await page.keyboard.press('Enter');
    await expect.poll(sent).toEqual([NEW_FOLDER_SENT, NEW_FOLDER_SENT, NEW_FOLDER_SENT]);

    await openPalette(page);
    await page.keyboard.press('ArrowDown');
    await expect(lines(page).nth(1)).toContainText('New folder');
    await page.keyboard.press('Enter');
    await expect(palette(page)).toHaveCount(0);
    await expect.poll(sent).toEqual([NEW_FOLDER_SENT, NEW_FOLDER_SENT, NEW_FOLDER_SENT, NEW_FOLDER_SENT]);
  });
});
