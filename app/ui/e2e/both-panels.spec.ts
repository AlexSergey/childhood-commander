import { expect, type Locator, type Page, test } from '@playwright/test';

import type { PanelId } from '../src/ipc/bindings.generated';

import { answering, refusing } from './core-mock';
import { documentsView, enteredDocuments, text } from './fixtures/browse';
import { changed, navigationSnapshot } from './fixtures/navigation';
import { argsOf, openBrowse, settled } from './open-browse';

// The commands on both panels, by their keys, on the mocked core.

const region = (page: Page, panel: PanelId): Locator =>
  page.getByRole('region', { name: panel === 'left' ? 'Left panel' : 'Right panel' });

const report = (page: Page, panel: PanelId): Locator => region(page, panel).getByRole('option', { name: /report/u });

const inTheRight = changed('right', documentsView());

test.describe('negative cases', () => {
  test('open in the other panel on a file is refused with its notice', async ({ page }) => {
    const refusal = { code: 'not-a-folder', fields: [], text: text('core.error.not-a-folder') };
    await openBrowse(page, { openInOther: refusing(refusal) }, { snapshot: navigationSnapshot() });

    await page.keyboard.press('Alt+Meta+ArrowRight');

    await expect(page.getByRole('status')).toHaveText('That is not a folder.');
    expect(await argsOf(page, 'open_in_other')).toEqual([{ panel: 'left' }]);
    await expect(region(page, 'right').getByRole('option')).toHaveCount(5);
  });

  test('the link that turned off says why and its marks go', async ({ page }) => {
    const reason = text('core.linked.off', { name: { kind: 'text', value: 'Documents' } });
    await openBrowse(
      page,
      { openEntry: answering(null, [{ linked: false, reason, type: 'linked-changed' }, enteredDocuments]) },
      { snapshot: { ...navigationSnapshot(), linked: true } },
    );
    await expect(page.getByText('Linked', { exact: true })).toHaveCount(2);

    await page.keyboard.press('Enter');

    await expect(page.getByRole('status')).toHaveText(
      'The panels are no longer linked: the other has no folder “Documents”.',
    );
    await expect(page.getByText('Linked', { exact: true })).toHaveCount(0);
    await expect(report(page, 'left')).toBeVisible();
  });
});

test.describe('positive cases', () => {
  test('⌘U sends swap_panels', async ({ page }) => {
    const { left, right } = navigationSnapshot({ left: documentsView() });
    await openBrowse(
      page,
      { swapPanels: answering(null, [changed('left', right), changed('right', left)]) },
      { snapshot: navigationSnapshot({ left: documentsView() }) },
    );
    await expect(report(page, 'left')).toBeVisible();

    await page.keyboard.press('Meta+u');

    await expect(report(page, 'right')).toBeVisible();
    await expect(report(page, 'left')).toHaveCount(0);
    expect(await argsOf(page, 'swap_panels')).toEqual([{}]);
  });

  test('⌥⌘↓ sends mirror_panel', async ({ page }) => {
    await openBrowse(
      page,
      { mirrorPanel: answering(null, [inTheRight]) },
      { snapshot: navigationSnapshot({ left: documentsView() }) },
    );

    await page.keyboard.press('Alt+Meta+ArrowDown');

    await expect(report(page, 'right')).toBeVisible();
    expect(await argsOf(page, 'mirror_panel')).toEqual([{ panel: 'left' }]);
  });

  test('⌥⌘→ opens the folder under the cursor in the other panel', async ({ page }) => {
    await openBrowse(page, { openInOther: answering(null, [inTheRight]) }, { snapshot: navigationSnapshot() });

    await page.keyboard.press('Alt+Meta+ArrowRight');

    await expect(report(page, 'right')).toBeVisible();
    await expect(report(page, 'left')).toHaveCount(0);
    expect(await argsOf(page, 'open_in_other')).toEqual([{ panel: 'left' }]);
  });

  test('⌃⌘L marks both panels linked', async ({ page }) => {
    await openBrowse(
      page,
      { toggleLinked: answering(null, [{ linked: true, reason: null, type: 'linked-changed' }]) },
      { snapshot: navigationSnapshot() },
    );

    await page.keyboard.press('Control+Meta+l');

    await expect(region(page, 'left').getByText('Linked', { exact: true })).toBeVisible();
    await expect(region(page, 'right').getByText('Linked', { exact: true })).toBeVisible();
    expect(await argsOf(page, 'toggle_linked')).toEqual([{}]);
    await settled(page);
    await expect(page).toHaveScreenshot(['modern', 'linked.png']);
  });
});
