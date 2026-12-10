import { expect, type Page, test } from '@playwright/test';

import type { MenuBar, NativeItem, NativeMenu, NativeMenuBar } from '../src/ipc/bindings.generated';

import { answering, pushEvent } from './core-mock';
import { browseSnapshot, text } from './fixtures/browse';
import { keyEditor, keysSettings } from './fixtures/keys';
import { classicBar, macKeymapChanged } from './fixtures/menus';
import { asked, questions, titles } from './fixtures/questions';
import { argsOf, commandNames, openBrowse, settled } from './open-browse';

// The bar the core sends: File with New folder, Help with the keyboard shortcuts.
const bar: MenuBar = {
  menus: [
    {
      id: 'file',
      items: [
        {
          checked: null,
          chord: { key: 'F7', modifiers: [] },
          command: { action: 'file-operations.make-folder', kind: 'run-action' },
          enabled: true,
          kind: 'command',
          title: text('file-operations.action.make-folder.name'),
        },
      ],
      title: text('core.menu.file'),
    },
    {
      id: 'help',
      items: [
        {
          checked: null,
          chord: null,
          command: { kind: 'show-keys' },
          enabled: true,
          kind: 'command',
          title: text('core.command.show-keys.name'),
        },
      ],
      title: text('core.menu.help'),
    },
  ],
  user: [],
};

type Popup = { readonly menu: NativeMenu; readonly x: number; readonly y: number };

const open = (page: Page): Promise<void> =>
  openBrowse(
    page,
    { activatePanel: answering(null, [{ panel: 'right', type: 'active-panel-changed' }]), runAction: null },
    { snapshot: { ...browseSnapshot(), menu: bar } },
  );

const popups = async (page: Page): Promise<readonly Popup[]> => (await argsOf(page, 'popup_menu')) as Popup[];

// The ids of the popup's File menu, as the shell gets them.
const fileItems = (popup: Popup | undefined): readonly NativeItem[] => {
  const file = popup?.menu.items[0];

  return file?.kind === 'submenu' ? file.items : [];
};

const box = async (page: Page, name: string): Promise<{ height: number; width: number; x: number; y: number }> => {
  const found = await page.getByRole('region', { name }).boundingBox();

  if (found === null) {
    throw new Error(`${name} is not drawn`);
  }

  return found;
};

// The id the shell was given for New folder in the last bar sent, and its chord.
const newFolderInBar = async (page: Page, nth: 'first' | 'last'): Promise<NativeItem> => {
  const sent = (await argsOf(page, 'set_menu')) as readonly { menu: NativeMenuBar }[];
  const menu = (nth === 'first' ? sent[0] : sent.at(-1))?.menu;
  const item = menu?.menus
    .flatMap((entry) => entry.items)
    .find((candidate) => candidate.kind === 'command' && candidate.title === 'New folder');

  if (item === undefined) {
    throw new Error('The bar has no New folder');
  }

  return item;
};

test.describe('negative cases', () => {
  test('a menu activation while a question is shown runs nothing', async ({ page }) => {
    await open(page);
    const item = await newFolderInBar(page, 'first');
    await pushEvent(page, asked(questions.trash));
    await expect(page.getByRole('dialog', { name: titles.trash })).toBeVisible();

    await pushEvent(page, { item: item.kind === 'command' ? item.id : '', type: 'menu-activated' });

    await settled(page);
    expect(await commandNames(page)).not.toContain('run_action');
  });

  test('F9 while the settings are open pops nothing up', async ({ page }) => {
    await open(page);
    await page.keyboard.press('Meta+Comma');
    await expect(page.getByRole('region', { name: 'Settings' })).toBeVisible();

    await page.keyboard.press('F9');
    await settled(page);

    expect(await popups(page)).toEqual([]);
  });
});

test.describe('positive cases', () => {
  test("the bar is set after hello with the keymap's chords", async ({ page }) => {
    await open(page);

    await expect.poll(async () => (await argsOf(page, 'set_menu')).length).toBeGreaterThan(0);
    const item = await newFolderInBar(page, 'first');

    expect(item).toMatchObject({ chord: { key: 'F7', modifiers: [] }, enabled: true, kind: 'command' });
    expect(item.kind === 'command' ? item.id : '').toMatch(/^m:/u);
  });

  test("the Mac preset moves New folder's key in the menu and F7 sends nothing", async ({ page }) => {
    await openBrowse(
      page,
      {
        getKeyEditor: keyEditor(),
        runAction: null,
        updateSetting: answering(null, [macKeymapChanged()]),
      },
      { settings: keysSettings(), snapshot: { ...browseSnapshot(), menu: classicBar() } },
    );
    await page.keyboard.press('Meta+Comma');
    await expect(page.getByRole('region', { name: 'Settings' })).toBeVisible();
    for (let step = 0; step < 3; step += 1) {
      await page.keyboard.press('ArrowDown');
    }
    await expect(page.getByRole('heading', { level: 1, name: 'Keys' })).toBeVisible();
    await page.getByRole('radio', { checked: true }).focus();

    await page.keyboard.press('ArrowRight');

    await expect
      .poll(() => argsOf(page, 'update_setting'))
      .toEqual([{ update: { key: 'hotkeys.preset', value: 'mac' } }]);
    await expect
      .poll(async () => {
        const item = await newFolderInBar(page, 'last');

        return item.kind === 'command' ? item.chord : null;
      })
      .toEqual({ key: 'n', modifiers: ['shift', 'command'] });
    await page.keyboard.press('Escape');
    await expect(page.getByRole('region', { name: 'Settings' })).toHaveCount(0);

    await page.keyboard.press('F7');

    await settled(page);
    expect(await commandNames(page)).not.toContain('run_action');
    await page.keyboard.press('Meta+Shift+N');
    await expect
      .poll(() => argsOf(page, 'run_action'))
      .toEqual([{ action: 'file-operations.make-folder', panel: 'left' }]);
  });

  test('F9 pops the bar up at the active panel', async ({ page }) => {
    await open(page);

    await page.keyboard.press('F9');

    await expect.poll(async () => (await popups(page)).length).toBe(1);
    const [left] = await popups(page);
    const leftBox = await box(page, 'Left panel');

    expect(left?.menu.items.map((item) => (item.kind === 'submenu' ? item.title : item.kind))).toEqual([
      'File',
      'Help',
    ]);
    expect(left?.x).toBeGreaterThan(leftBox.x);
    expect(left?.x).toBeLessThan(leftBox.x + leftBox.width);
    expect(left?.y).toBeGreaterThan(leftBox.y);
    expect(left?.y).toBeLessThan(leftBox.y + leftBox.height);

    await page.keyboard.press('Tab');
    await page.keyboard.press('F9');

    await expect.poll(async () => (await popups(page)).length).toBe(2);
    const right = (await popups(page))[1];
    const rightBox = await box(page, 'Right panel');

    expect(right?.x).toBeGreaterThan(rightBox.x);
    expect(right?.x).toBeLessThan(rightBox.x + rightBox.width);
  });

  test('an activation of a popup item runs its command', async ({ page }) => {
    await open(page);
    await page.keyboard.press('F9');
    await expect.poll(async () => (await popups(page)).length).toBe(1);
    const [popup] = await popups(page);
    const newFolder = fileItems(popup)[0];

    expect(newFolder?.kind).toBe('command');
    await pushEvent(page, { item: newFolder?.kind === 'command' ? newFolder.id : '', type: 'menu-activated' });

    await expect
      .poll(() => argsOf(page, 'run_action'))
      .toEqual([{ action: 'file-operations.make-folder', panel: 'left' }]);
  });
});
