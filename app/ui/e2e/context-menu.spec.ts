import { expect, type Locator, type Page, test } from '@playwright/test';

import type { KeyChord, KeyCommand, MenuItem, NativeItem, NativeMenu } from '../src/ipc/bindings.generated';

import { answering, pushEvent } from './core-mock';
import { browseSnapshot, DOCUMENTS, NOTES, panelView, PHOTOS, README, text } from './fixtures/browse';
import { argsOf, openBrowse, settled } from './open-browse';

// The right-click and Shift+F10 ask the core for the menu; its answer is mocked and popped up natively.

type Popup = { readonly menu: NativeMenu; readonly x: number; readonly y: number };

const command = (
  name: string,
  action: KeyCommand,
  chord: KeyChord | null,
  enabled = true,
): Extract<MenuItem, { kind: 'command' }> => ({
  checked: null,
  chord,
  command: action,
  enabled,
  kind: 'command',
  title: text(name),
});

/** The menu of a file: Open, a separator, Copy (F5), Move to Trash (F8), Delete permanently (Shift+F8). */
const fileMenu = (copyEnabled = true): MenuItem[] => [
  command('core.command.open.name', { kind: 'open' }, { key: 'Enter', modifiers: [] }),
  { kind: 'separator' },
  command(
    'file-operations.action.copy.name',
    { action: 'file-operations.copy', kind: 'run-action' },
    { key: 'F5', modifiers: [] },
    copyEnabled,
  ),
  command(
    'file-operations.action.trash.name',
    { action: 'file-operations.trash', kind: 'run-action' },
    { key: 'F8', modifiers: [] },
  ),
  command(
    'file-operations.action.delete.name',
    { action: 'file-operations.delete', kind: 'run-action' },
    { key: 'F8', modifiers: ['shift'] },
  ),
];

const open = (page: Page, items: MenuItem[] = fileMenu(), readmeSelected = false): Promise<void> =>
  openBrowse(
    page,
    { contextMenu: answering(items, []), runAction: null },
    {
      snapshot: browseSnapshot(
        {
          left: panelView({
            cursor: NOTES.id,
            entries: [DOCUMENTS, PHOTOS, NOTES, { ...README, selected: readmeSelected }],
          }),
        },
        NOTES.id,
      ),
    },
  );

const popups = async (page: Page): Promise<readonly Popup[]> => (await argsOf(page, 'popup_menu')) as Popup[];

const row = (page: Page, name: RegExp): Locator =>
  page.getByRole('region', { name: 'Left panel' }).getByRole('option', { name }).first();

const boxOf = async (locator: Locator): Promise<NonNullable<Awaited<ReturnType<Locator['boundingBox']>>>> => {
  const box = await locator.boundingBox();

  if (box === null) {
    throw new Error('the element is not drawn');
  }

  return box;
};

const commands = (popup: Popup | undefined): readonly Extract<NativeItem, { kind: 'command' }>[] =>
  (popup?.menu.items ?? []).flatMap((item) => (item.kind === 'command' ? [item] : []));

test.describe('negative cases', () => {
  test('a right-click keeps the selection', async ({ page }) => {
    await open(page, fileMenu(), true);
    const readme = row(page, /README/u);
    await expect(readme).toHaveAttribute('data-selected', '');

    await readme.click({ button: 'right' });

    await expect.poll(async () => (await popups(page)).length).toBe(1);
    expect(await argsOf(page, 'toggle_select')).toEqual([]);
    expect(await argsOf(page, 'move_cursor')).toEqual([]);
    await expect(readme).toHaveAttribute('data-selected', '');
  });

  test('a disabled item is sent disabled', async ({ page }) => {
    await open(page, fileMenu(false));

    await row(page, /notes/u).click({ button: 'right' });

    await expect.poll(async () => (await popups(page)).length).toBe(1);
    const copy = commands((await popups(page))[0]).find((item) => item.title === 'Copy');

    expect(copy?.enabled).toBe(false);
  });

  test('no choice runs nothing', async ({ page }) => {
    await open(page);

    await row(page, /notes/u).click({ button: 'right' });
    await expect.poll(async () => (await popups(page)).length).toBe(1);
    await settled(page);

    expect(await argsOf(page, 'run_action')).toEqual([]);
  });
});

test.describe('positive cases', () => {
  test('a right-click on a row asks its menu and pops it up at the pointer', async ({ page }) => {
    await open(page);
    const notes = row(page, /notes/u);
    const box = await boxOf(notes);

    const at = { x: 30, y: 10 };

    await notes.click({ button: 'right', position: at });

    expect(await argsOf(page, 'context_menu')).toEqual([{ entry: NOTES.id, panel: 'left' }]);
    await expect.poll(async () => (await popups(page)).length).toBe(1);
    const [popup] = await popups(page);

    expect(commands(popup).map((item) => [item.title, item.chord?.key, item.chord?.modifiers])).toEqual([
      ['Open', 'Enter', []],
      ['Copy', 'F5', []],
      ['Move to Trash', 'F8', []],
      ['Delete permanently', 'F8', ['shift']],
    ]);
    expect(Math.abs((popup?.x ?? 0) - (box.x + at.x))).toBeLessThanOrEqual(2);
    expect(Math.abs((popup?.y ?? 0) - (box.y + at.y))).toBeLessThanOrEqual(2);
  });

  test('choosing an item runs it', async ({ page }) => {
    await open(page);
    await row(page, /notes/u).click({ button: 'right' });
    await expect.poll(async () => (await popups(page)).length).toBe(1);
    const copy = commands((await popups(page))[0]).find((item) => item.title === 'Copy');

    await pushEvent(page, { item: copy?.id ?? '', type: 'menu-activated' });

    await expect.poll(() => argsOf(page, 'run_action')).toEqual([{ action: 'file-operations.copy', panel: 'left' }]);
  });

  test("Shift+F10 pops the cursor's menu under its row", async ({ page }) => {
    await open(page);
    const box = await boxOf(row(page, /notes/u));

    await page.keyboard.press('Shift+F10');

    await expect.poll(async () => (await popups(page)).length).toBe(1);
    const [popup] = await popups(page);

    expect(await argsOf(page, 'context_menu')).toEqual([{ entry: NOTES.id, panel: 'left' }]);
    expect(Math.abs((popup?.x ?? 0) - box.x)).toBeLessThanOrEqual(2);
    expect(Math.abs((popup?.y ?? 0) - (box.y + box.height))).toBeLessThanOrEqual(2);
  });

  test("a right-click on the empty part of the list asks the background's menu", async ({ page }) => {
    await open(page);
    const list = page.getByRole('region', { name: 'Left panel' }).locator('.mk-list');
    const box = await boxOf(list);

    await list.click({ button: 'right', position: { x: 20, y: box.height - 10 } });

    await expect.poll(async () => (await popups(page)).length).toBe(1);
    expect(await argsOf(page, 'context_menu')).toEqual([{ entry: null, panel: 'left' }]);
  });
});
