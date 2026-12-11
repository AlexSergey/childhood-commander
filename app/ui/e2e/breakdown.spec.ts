import { expect, type Locator, type Page, test } from '@playwright/test';

import type { MenuItem, NativeItem, NativeMenu } from '../src/ipc/bindings.generated';

import { answering, pushEvent } from './core-mock';
import { breakdownSnapshot, DOCS_BREAKDOWN, INNER_BREAKDOWN, INNER_LINE } from './fixtures/breakdown';
import { text } from './fixtures/browse';
import { argsOf, commandNames, openBrowse, settled } from './open-browse';

// The breakdown on the mocked core: the lines, ↑ ↓, Enter, Backspace and Escape wherever the focus is, the clicks,
// and a command from a menu, which closes it first.

const left = (page: Page): Locator => page.getByRole('region', { name: 'Left panel' });
const breakdown = (page: Page): Locator => left(page).getByRole('region', { name: 'Where the space goes' });
const list = (page: Page): Locator => breakdown(page).getByRole('listbox');
const rows = (page: Page): Locator => list(page).getByRole('option');

const right = (page: Page): Locator => page.getByRole('region', { name: 'Right panel' });

const COPY: MenuItem = {
  checked: null,
  chord: null,
  command: { action: 'file-operations.copy', kind: 'run-action' },
  enabled: true,
  kind: 'command',
  title: text('file-operations.action.copy.name'),
};

/** The id of the first command of the last menu popped up. */
const poppedCommand = async (page: Page): Promise<string> => {
  const popups = (await argsOf(page, 'popup_menu')) as readonly { readonly menu: NativeMenu }[];
  const item = popups.at(-1)?.menu.items.find((candidate: NativeItem) => candidate.kind === 'command');

  return item?.kind === 'command' ? item.id : '';
};

const open = async (page: Page, answers: Parameters<typeof openBrowse>[1] = {}): Promise<void> => {
  await openBrowse(page, { breakdown: null, ...answers }, { snapshot: breakdownSnapshot(DOCS_BREAKDOWN) });
  await expect(list(page)).toBeFocused();
};

test.describe('negative cases', () => {
  test("Enter on a file's line sends nothing", async ({ page }) => {
    await open(page);

    await page.keyboard.press('ArrowDown');
    await expect(rows(page).nth(1)).toHaveAttribute('aria-selected', 'true');
    await page.keyboard.press('Enter');

    await settled(page);
    expect(await argsOf(page, 'breakdown')).toEqual([]);
  });

  test("a single click on a folder's line highlights it and does not go into it", async ({ page }) => {
    await open(page);

    await rows(page).nth(1).click();
    await rows(page).nth(0).click();

    await settled(page);
    await expect(rows(page).nth(0)).toHaveAttribute('aria-selected', 'true');
    expect(await argsOf(page, 'breakdown')).toEqual([]);
  });

  test('the keymap is paused while it is open', async ({ page }) => {
    await open(page);

    await page.keyboard.press('Tab');

    await settled(page);
    expect(await commandNames(page)).not.toContain('activate_panel');
  });
});

test.describe('positive cases', () => {
  test("the lines are drawn in the core's order with their shares", async ({ page }) => {
    await open(page);

    await expect(rows(page)).toHaveCount(3);
    await expect(rows(page).nth(0)).toContainText('inner');
    await expect(rows(page).nth(0)).toContainText('60%');
    await expect(rows(page).nth(1)).toContainText('big.bin');
    await expect(rows(page).nth(1)).toContainText('30%');
    await expect(rows(page).nth(2)).toContainText('notes.txt');
    await expect(rows(page).nth(2)).toContainText('10%');
    await expect(breakdown(page)).toContainText('1 kB in all');
    await expect(list(page)).toBeFocused();
  });

  test('Enter goes into the highlighted folder', async ({ page }) => {
    await open(page, {
      breakdown: answering(null, [{ breakdown: INNER_BREAKDOWN, type: 'breakdown-changed' }]),
    });

    await page.keyboard.press('Enter');

    await expect.poll(() => argsOf(page, 'breakdown')).toEqual([{ request: { kind: 'into', line: INNER_LINE } }]);
    await expect(breakdown(page)).toContainText('Where the space goes in “inner”');
    await expect(rows(page)).toHaveCount(1);
    await expect(rows(page).first()).toContainText('c.txt');
  });

  test('Backspace goes back', async ({ page }) => {
    await openBrowse(
      page,
      { breakdown: answering(null, [{ breakdown: DOCS_BREAKDOWN, type: 'breakdown-changed' }]) },
      { snapshot: breakdownSnapshot(INNER_BREAKDOWN) },
    );
    await expect(list(page)).toBeFocused();

    await page.keyboard.press('Backspace');

    await expect.poll(() => argsOf(page, 'breakdown')).toEqual([{ request: { kind: 'back' } }]);
    await expect(rows(page)).toHaveCount(3);
  });

  test("a double click on a folder's line goes into it", async ({ page }) => {
    await open(page, {
      breakdown: answering(null, [{ breakdown: INNER_BREAKDOWN, type: 'breakdown-changed' }]),
    });

    await rows(page).nth(0).dblclick();

    await expect.poll(() => argsOf(page, 'breakdown')).toEqual([{ request: { kind: 'into', line: INNER_LINE } }]);
    await expect(rows(page)).toHaveCount(1);
  });

  test('after a click on Back, Escape still closes', async ({ page }) => {
    await openBrowse(
      page,
      { breakdown: answering(null, [{ breakdown: DOCS_BREAKDOWN, type: 'breakdown-changed' }]) },
      { snapshot: breakdownSnapshot(INNER_BREAKDOWN) },
    );

    await breakdown(page).getByRole('button', { name: 'Back' }).click();
    await expect(rows(page)).toHaveCount(3);
    await expect(list(page)).toBeFocused();
    await page.keyboard.press('Escape');

    await expect
      .poll(() => argsOf(page, 'breakdown'))
      .toEqual([{ request: { kind: 'back' } }, { request: { kind: 'close' } }]);
  });

  test('with a click in the other panel its keys still reach it', async ({ page }) => {
    await open(page, {
      activatePanel: null,
      breakdown: answering(null, [{ breakdown: null, type: 'breakdown-changed' }]),
    });

    await right(page).getByRole('option').first().click();
    await page.keyboard.press('Escape');

    await expect.poll(() => argsOf(page, 'breakdown')).toEqual([{ request: { kind: 'close' } }]);
    await expect(breakdown(page)).toHaveCount(0);
  });

  test('a choice in the context menu closes it, then runs', async ({ page }) => {
    await open(page, {
      activatePanel: null,
      breakdown: answering(null, [{ breakdown: null, type: 'breakdown-changed' }]),
      contextMenu: answering([COPY], []),
      runAction: null,
    });

    await right(page).getByRole('option').first().click({ button: 'right' });
    await expect.poll(async () => (await argsOf(page, 'popup_menu')).length).toBe(1);
    await pushEvent(page, { item: await poppedCommand(page), type: 'menu-activated' });

    await expect
      .poll(async () => (await commandNames(page)).filter((name) => name === 'breakdown' || name === 'run_action'))
      .toEqual(['breakdown', 'run_action']);
    expect(await argsOf(page, 'breakdown')).toEqual([{ request: { kind: 'close' } }]);
    await expect(breakdown(page)).toHaveCount(0);
  });

  test('Escape closes and the rows come back', async ({ page }) => {
    await open(page, { breakdown: answering(null, [{ breakdown: null, type: 'breakdown-changed' }]) });

    await page.keyboard.press('Escape');

    await expect.poll(() => argsOf(page, 'breakdown')).toEqual([{ request: { kind: 'close' } }]);
    await expect(breakdown(page)).toHaveCount(0);
    await expect(left(page).getByRole('option', { name: /Documents/ })).toBeVisible();
  });

  test('the focus goes back to the panel when it closes', async ({ page }) => {
    await openBrowse(page, { breakdown: answering(null, [{ breakdown: null, type: 'breakdown-changed' }]) });
    // The panel's list is not focusable: the focus goes back to what held it, here the panel's zone tab.
    const panel = left(page).getByRole('tab', { selected: true });

    await panel.focus();
    await expect(panel).toBeFocused();
    await pushEvent(page, { breakdown: DOCS_BREAKDOWN, type: 'breakdown-changed' });
    await expect(list(page)).toBeFocused();
    await page.keyboard.press('Escape');

    await expect(breakdown(page)).toHaveCount(0);
    await expect(panel).toBeFocused();
  });
});
