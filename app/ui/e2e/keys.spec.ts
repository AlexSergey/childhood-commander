import { expect, type Locator, type Page, test } from '@playwright/test';

import type { Event } from '../src/ipc/bindings.generated';

import { answering, inSequence, refusing } from './core-mock';
import { browseSnapshot, text } from './fixtures/browse';
import {
  keyEditor,
  keyEditorOfBothContexts,
  keyEditorWithBoundKey,
  keysSettings,
  keyTaken,
  NEW_FOLDER,
} from './fixtures/keys';
import { argsOf, commandNames, openBrowse, settled } from './open-browse';

const region = (page: Page): Locator => page.getByRole('region', { name: 'Settings' });
const sections = (page: Page): Locator =>
  page.getByRole('navigation', { name: 'Settings sections' }).getByRole('button');
const rowOf = (page: Page, title: string): Locator =>
  region(page)
    .getByRole('listitem')
    .filter({ has: page.getByText(title, { exact: true }) });
const adding = (page: Page, title: string): Locator =>
  rowOf(page, title).getByRole('button', { name: /^(Add a key|Press the keys…)$/u });
const edits = (page: Page): Promise<readonly unknown[]> => argsOf(page, 'edit_keymap');

const keymapChanged = (): Event => ({
  actions: [],
  keymap: browseSnapshot().keymap,
  menu: { menus: [], user: [] },
  type: 'keymap-changed',
  viewerKeymap: browseSnapshot().viewerKeymap,
});

// The settings opened by the keyboard, the keys' section reached by the arrows of the sections' list.
const openKeys = async (page: Page, answers: Parameters<typeof openBrowse>[1] = {}): Promise<void> => {
  await openBrowse(page, { editKeymap: null, getKeyEditor: keyEditor(), ...answers }, { settings: keysSettings() });
  await page.keyboard.press('Meta+Comma');
  await expect(region(page)).toBeVisible();
  for (let step = 0; step < 3; step += 1) {
    await page.keyboard.press('ArrowDown');
  }
  await expect(page.getByRole('heading', { level: 1, name: 'Keys' })).toBeVisible();
  await expect(rowOf(page, 'Copy')).toBeVisible();
};

const record = async (page: Page, title: string): Promise<void> => {
  await adding(page, title).focus();
  await page.keyboard.press('Enter');
  await expect(adding(page, title)).toHaveText('Press the keys…');
};

test.describe('negative cases', () => {
  test('a taken chord is refused under its row', async ({ page }) => {
    await openKeys(page, { editKeymap: refusing(keyTaken) });

    await record(page, 'New folder');
    await page.keyboard.press('F5');

    await expect(rowOf(page, 'New folder').getByRole('alert')).toHaveText('F5 already runs “Copy”.');
    expect(await edits(page)).toEqual([
      { edit: { chord: { key: 'F5', modifiers: [] }, command: NEW_FOLDER, context: 'panels', kind: 'bind' } },
    ]);
    await expect(rowOf(page, 'New folder').locator('kbd')).toHaveText(['F7', '⇧⌘N']);
  });

  test('Escape stops recording and the settings stay open', async ({ page }) => {
    await openKeys(page);
    await record(page, 'New folder');

    await page.keyboard.press('Escape');

    await expect(adding(page, 'New folder')).toHaveText('Add a key');
    await expect(region(page)).toBeVisible();
    await settled(page);
    expect(await edits(page)).toEqual([]);
  });

  test('a modifier alone keeps recording', async ({ page }) => {
    await openKeys(page);
    await record(page, 'New folder');

    await page.keyboard.press('Shift');

    await expect(adding(page, 'New folder')).toHaveText('Press the keys…');
    await settled(page);
    expect(await edits(page)).toEqual([]);
  });
});

test.describe('positive cases', () => {
  test('a recorded chord is bound', async ({ page }) => {
    await openKeys(page, {
      editKeymap: answering(null, [keymapChanged()]),
      getKeyEditor: inSequence(answering(keyEditor(), []), answering(keyEditorWithBoundKey(), [])),
    });

    await record(page, 'New folder');
    await page.keyboard.press('Control+Meta+K');

    await expect(rowOf(page, 'New folder').locator('kbd')).toHaveText(['F7', '⇧⌘N', '⌃⌘K']);
    expect(await edits(page)).toEqual([
      {
        edit: {
          chord: { key: 'k', modifiers: ['control', 'command'] },
          command: NEW_FOLDER,
          context: 'panels',
          kind: 'bind',
        },
      },
    ]);
  });

  test('remove sends unbind', async ({ page }) => {
    await openKeys(page);

    await rowOf(page, 'New folder').getByRole('button', { name: 'Remove F7' }).focus();
    await page.keyboard.press('Enter');

    await expect
      .poll(() => edits(page))
      .toEqual([{ edit: { chord: { key: 'F7', modifiers: [] }, context: 'panels', kind: 'unbind' } }]);
    await expect(adding(page, 'New folder')).toBeFocused();
  });

  test('reset sends reset', async ({ page }) => {
    await openKeys(page);

    await region(page).getByRole('button', { name: 'Reset to the layout' }).focus();
    await page.keyboard.press('Enter');

    await expect.poll(() => edits(page)).toEqual([{ edit: { kind: 'reset' } }]);
  });

  test("the viewer's keys are a group of their own", async ({ page }) => {
    await openKeys(page, { getKeyEditor: keyEditorOfBothContexts() });

    await expect(region(page).getByRole('heading', { level: 2, name: /^(Panels|Viewer)$/u })).toHaveText([
      'Panels',
      'Viewer',
    ]);
    await expect(page).toHaveScreenshot(['modern', 'keys-of-both-contexts.png']);
  });

  test('the search narrows the rows', async ({ page }) => {
    await openKeys(page);

    await region(page).getByRole('searchbox', { name: 'Search the commands' }).focus();
    await page.keyboard.type('copy');

    await expect(region(page).getByRole('listitem')).toHaveCount(1);
    await expect(rowOf(page, 'Copy')).toBeVisible();
  });

  test('the function-key notice is shown', async ({ page }) => {
    await openKeys(page, { getKeyEditor: keyEditor({ notice: text('core.keys.function-keys.title') }) });

    await expect(region(page).getByRole('status')).toHaveText('The function keys control the Mac');
  });

  test('show-keys opens the settings at the keys', async ({ page }) => {
    const snapshot = browseSnapshot();

    await openBrowse(
      page,
      { getKeyEditor: keyEditor() },
      {
        settings: keysSettings(),
        snapshot: {
          ...snapshot,
          keymap: [...snapshot.keymap, { chord: { key: 'F1', modifiers: [] }, command: { kind: 'show-keys' } }],
        },
      },
    );
    const before = await commandNames(page);

    await page.keyboard.press('F1');

    await expect(region(page)).toBeVisible();
    await expect(sections(page).and(page.locator('[aria-current="page"]'))).toHaveText('Keys');
    await expect(rowOf(page, 'Copy')).toBeVisible();
    expect((await commandNames(page)).filter((name) => !before.includes(name))).not.toContain('move_cursor');
  });
});
