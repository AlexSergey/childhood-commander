import { expect, type Locator, type Page, test } from '@playwright/test';

import type { Event } from '../src/ipc/bindings.generated';

import { answering } from './core-mock';
import { DOCUMENTS, documentsView, panelView, PARENT, text, wentUpFromDocuments } from './fixtures/browse';
import { changed, navigationSnapshot } from './fixtures/navigation';
import { argsOf, openBrowse, settled } from './open-browse';

// ⌘[ and ⌘] on the mocked core: which folder comes back is the core's. The list of the history (⌥↓), a folder of it
// that is gone among them, is in `pickers.spec.ts`.

const LEFT = { panel: 'left' };

const rows = (page: Page): Locator => page.getByRole('region', { name: 'Left panel' }).getByRole('option');

/** Back over folders that are all gone: the panel listed where it was, then why. */
const gone: Event = { panel: 'left', reason: text('core.history.gone'), type: 'open-failed' };

test.describe('negative cases', () => {
  test('back at the start sends go_back and nothing moves', async ({ page }) => {
    await openBrowse(page, { goBack: null }, { snapshot: navigationSnapshot() });
    await expect(rows(page)).toHaveCount(5);

    await page.keyboard.press('Meta+[');

    await expect.poll(() => argsOf(page, 'go_back')).toEqual([LEFT]);
    await settled(page);
    await expect(rows(page)).toHaveCount(5);
    await expect(page.getByRole('status')).toHaveCount(0);
  });

  test('back with every folder gone says so and stays', async ({ page }) => {
    await openBrowse(page, { goBack: answering(null, [gone]) }, { snapshot: navigationSnapshot() });

    await page.keyboard.press('Meta+[');

    await expect(page.getByRole('status')).toHaveText('The folders back there are gone.');
    await expect(rows(page)).toHaveCount(5);
  });
});

test.describe('positive cases', () => {
  test('⌘[ and ⌘] send go_back and go_forward', async ({ page }) => {
    const forward = changed('left', panelView({ cursor: PARENT.id, entries: [], segments: ['Users', 'me', 'Photos'] }));
    await openBrowse(
      page,
      { goBack: answering(null, [wentUpFromDocuments]), goForward: answering(null, [forward]) },
      { snapshot: navigationSnapshot({ left: documentsView() }) },
    );
    await expect(rows(page)).toHaveText([/\.\./u, /report/u]);

    await page.keyboard.press('Meta+[');

    // The cursor is on the folder left.
    await expect(rows(page).filter({ hasText: DOCUMENTS.name })).toHaveAttribute('aria-selected', 'true');

    await page.keyboard.press('Meta+]');

    await expect(rows(page)).toHaveCount(1);
    expect(await argsOf(page, 'go_back')).toEqual([LEFT]);
    expect(await argsOf(page, 'go_forward')).toEqual([LEFT]);
  });
});
