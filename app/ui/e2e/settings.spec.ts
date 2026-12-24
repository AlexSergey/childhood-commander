import { expect, type Locator, type Page, test } from '@playwright/test';

import { text as coreText, viewerSettings } from '../src/test/fixtures';
import { pushEvent, refusing, windowed } from './core-mock';
import {
  brokenSettings,
  browseSnapshot,
  DOCUMENTS,
  documentsView,
  localeRefused,
  panelView,
  PHOTOS,
  readOnlySettings,
  settingsWithDivider,
} from './fixtures/browse';
import { HUGE } from './fixtures/huge-folder';
import { hugeFolder, hugeView } from './fixtures/screens';
import { argsOf, commandNames, openBrowse, settled } from './open-browse';

const ANSWERS = { activatePanel: null, moveCursor: null, updateSetting: null };

const gear = (page: Page): Locator => page.getByRole('button', { exact: true, name: 'Settings' });
const region = (page: Page): Locator => page.getByRole('region', { name: 'Settings' });
const search = (page: Page): Locator => page.getByRole('searchbox', { name: 'Search settings' });
const sections = (page: Page): Locator =>
  page.getByRole('navigation', { name: 'Settings sections' }).getByRole('button');
const currentSection = (page: Page): Locator => sections(page).and(page.locator('[aria-current="page"]'));
const rows = (page: Page): Locator => region(page).locator('[data-setting]');
const panel = (page: Page, name: 'Left panel' | 'Right panel'): Locator => page.getByRole('region', { name });

const openSettings = async (page: Page): Promise<void> => {
  await gear(page).click();
  await expect(region(page)).toBeVisible();
  await expect(currentSection(page)).toBeFocused();
};

const typeInSearch = async (page: Page, text: string): Promise<void> => {
  await search(page).focus();
  await page.keyboard.type(text);
};

const openDemoSection = async (page: Page): Promise<void> => {
  await sections(page).filter({ hasText: 'Demo' }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Demo' })).toBeVisible();
};

test.describe('negative cases', () => {
  test('keys typed while the settings are open send nothing', async ({ page }) => {
    await openBrowse(page, ANSWERS);
    await openSettings(page);
    const before = await commandNames(page);

    for (const key of ['ArrowDown', 'Tab', 'PageDown', 'End', 'F2', 'x']) {
      await search(page).focus();
      await page.keyboard.press(key);
    }

    // Off the search field too: a button of the screen leaves the keys to the window.
    await page.getByRole('button', { name: 'Back to the panels' }).focus();
    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('Home');

    await settled(page);
    expect(await commandNames(page)).toEqual(before);
  });

  test('a search that matches nothing hides every section, says so, and Enter does nothing', async ({ page }) => {
    await openBrowse(page, ANSWERS);
    await openSettings(page);

    await typeInSearch(page, 'xyz');

    await expect(sections(page)).toHaveCount(0);
    await expect(page.getByRole('heading', { name: 'Nothing matches “xyz”' })).toBeVisible();
    await expect(region(page)).toContainText('Esc clears the search.');
    const before = await commandNames(page);

    await page.keyboard.press('Enter');

    await expect(search(page)).toBeFocused();
    await settled(page);
    expect(await commandNames(page)).toEqual(before);
  });

  test('Escape in a non-empty search clears it and the settings stay open', async ({ page }) => {
    await openBrowse(page, ANSWERS);
    await openSettings(page);
    await typeInSearch(page, 'lang');
    await expect(sections(page)).toHaveCount(1);

    await page.keyboard.press('Escape');

    await expect(search(page)).toHaveValue('');
    await expect(search(page)).toBeFocused();
    await expect(sections(page)).toHaveText(['General', 'Confirmations', 'Demo']);
    await expect(region(page)).toBeVisible();
  });

  test('a read-only settings file disables every control, says why and sends no update_setting', async ({ page }) => {
    await openBrowse(page, ANSWERS, { settings: readOnlySettings('newer-version') });
    await openSettings(page);

    await expect(region(page)).toContainText('The settings were saved by a newer version of the app');
    await expect(region(page)).toContainText(
      'The settings cannot be changed now. Restart or update the app, then try again.',
    );

    await expect(page.getByRole('radio')).toHaveCount(3);
    for (const radio of await page.getByRole('radio').all()) {
      await expect(radio).toBeDisabled();
    }

    await openDemoSection(page);
    await expect(page.getByRole('switch', { name: 'Demo flag' })).toBeDisabled();
    await sections(page).filter({ hasText: 'General' }).click();

    // A plain click waits for an enabled button and times out: the click is forced on purpose.
    // eslint-disable-next-line playwright/no-force-option -- the control is disabled, and the test is that nothing is sent
    await page.getByRole('radio', { name: 'English' }).click({ force: true });

    await settled(page);
    expect(await argsOf(page, 'update_setting')).toEqual([]);
  });

  test("a refused update_setting shows the core's text under the settings", async ({ page }) => {
    await openBrowse(page, { ...ANSWERS, updateSetting: refusing(localeRefused) });
    await openSettings(page);

    await page.getByRole('radio', { name: 'English' }).click();

    await expect(page.getByRole('status')).toHaveText('The settings cannot be saved.');
    await expect(region(page)).toBeVisible();
  });

  test('no show_rows is sent while the settings are open', async ({ page }) => {
    await openBrowse(
      page,
      { ...ANSWERS, showRows: windowed(HUGE.panel, hugeView(50_000)) },
      {
        snapshot: hugeFolder(50_000),
      },
    );
    await expect(panel(page, 'Left panel').getByRole('option', { selected: true })).toContainText('file-050000');
    await settled(page);
    const before = await commandNames(page);

    await openSettings(page);
    await typeInSearch(page, 'lang');
    await settled(page);

    expect(await commandNames(page)).toEqual(before);
  });
});

test.describe('positive cases', () => {
  test('the gear opens the settings with the current section focused', async ({ page }) => {
    await openBrowse(page, ANSWERS);

    await openSettings(page);

    await expect(gear(page)).toHaveAttribute('aria-pressed', 'true');
    await expect(region(page)).toContainText('Language');
  });

  test('⌘, opens them', async ({ page }) => {
    await openBrowse(page, ANSWERS);

    await page.keyboard.press('Meta+Comma');

    await expect(region(page)).toBeVisible();
    await expect(currentSection(page)).toBeFocused();
  });

  test('opened by ⌘,, Escape with an empty search closes them and the panels have the keys again', async ({ page }) => {
    await openBrowse(page, ANSWERS);
    await page.keyboard.press('Meta+Comma');
    await expect(region(page)).toBeVisible();

    await page.keyboard.press('Escape');

    await expect(region(page)).toHaveCount(0);
    // The panels hold no focusable list: the focus is on the page, not on the gear.
    await expect(page.locator('body')).toBeFocused();
    await expect(gear(page)).not.toBeFocused();
    await expect(gear(page)).toHaveAttribute('aria-pressed', 'false');

    await page.keyboard.press('ArrowDown');

    await expect.poll(() => argsOf(page, 'move_cursor')).toEqual([{ panel: 'left', to: { kind: 'next' } }]);
  });

  test('opened by the gear, Escape closes them and the focus is back on the gear', async ({ page }) => {
    await openBrowse(page, ANSWERS);
    // Opened from the keyboard: Enter and Space press the gear, so the keymap ignores them.
    await gear(page).focus();
    await page.keyboard.press('Enter');
    await expect(region(page)).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(region(page)).toHaveCount(0);
    await expect(gear(page)).toBeFocused();
    await page.keyboard.press('Space');
    await expect(region(page)).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(gear(page)).toBeFocused();
    await settled(page);
    expect(await commandNames(page)).not.toContain('open_entry');
    expect(await commandNames(page)).not.toContain('select');

    await page.keyboard.press('ArrowDown');

    await expect.poll(() => argsOf(page, 'move_cursor')).toEqual([{ panel: 'left', to: { kind: 'next' } }]);
  });

  test('the Back button closes them', async ({ page }) => {
    await openBrowse(page, ANSWERS);
    await openSettings(page);

    await page.getByRole('button', { name: 'Back to the panels' }).click();

    await expect(region(page)).toHaveCount(0);
    await expect(gear(page)).toHaveAttribute('aria-pressed', 'false');
  });

  test('the gear pressed again closes them', async ({ page }) => {
    await openBrowse(page, ANSWERS);
    await openSettings(page);

    await gear(page).click();

    await expect(region(page)).toHaveCount(0);
    await expect(gear(page)).toBeFocused();
  });

  test('the panels come back as they were', async ({ page }) => {
    await openBrowse(
      page,
      { ...ANSWERS, showRows: windowed(HUGE.panel, hugeView(50_000)) },
      {
        snapshot: hugeFolder(50_000),
      },
    );
    const left = panel(page, 'Left panel');
    const cursor = left.getByRole('option', { selected: true });
    await expect(cursor).toContainText('file-050000');
    await expect(cursor).toHaveAttribute('aria-posinset', '50001');
    const drawn = left.getByRole('option');
    const edges = async (): Promise<readonly (null | string)[]> => [
      await drawn.first().textContent(),
      await drawn.last().textContent(),
      await cursor.getAttribute('aria-posinset'),
    ];
    const before = await edges();
    await settled(page);
    const asked = (await argsOf(page, 'show_rows')).length;

    await openSettings(page);
    await settled(page);
    expect(await argsOf(page, 'show_rows')).toHaveLength(asked);
    await page.keyboard.press('Escape');

    await expect(region(page)).toHaveCount(0);
    await expect(cursor).toHaveAttribute('aria-posinset', '50001');
    expect(await edges()).toEqual(before);
    await expect(page.locator('[data-placeholder]')).toHaveCount(0);

    await page.keyboard.press('ArrowDown');

    await expect.poll(() => argsOf(page, 'move_cursor')).toEqual([{ panel: 'left', to: { kind: 'next' } }]);
  });

  test('an event that arrives while the settings are open shows when they close', async ({ page }) => {
    await openBrowse(page, ANSWERS, { snapshot: browseSnapshot({ right: documentsView() }) });
    const path = panel(page, 'Right panel')
      .getByRole('navigation', { name: 'Path' })
      .locator('.mk-path:not(.mk-path-copy)');
    await expect(path).toContainText('Documents');
    await openSettings(page);

    // A zone ejected while the settings are open: its panel goes home.
    await pushEvent(page, {
      panel: 'right',
      type: 'panel-changed',
      view: panelView({ cursor: null, entries: [DOCUMENTS, PHOTOS] }),
    });
    await page.keyboard.press('Escape');

    await expect(region(page)).toHaveCount(0);
    await expect(path.locator('li').last()).toHaveText('me');
    await expect(path).not.toContainText('Documents');
  });

  test('a broken settings file says the defaults are in use and stays editable', async ({ page }) => {
    await openBrowse(page, ANSWERS, { settings: brokenSettings() });
    await openSettings(page);

    await expect(region(page)).toContainText('The settings file was damaged');
    await expect(region(page)).toContainText('It was set aside and the defaults are in use.');
    await page.getByRole('radio', { name: 'English' }).click();

    await expect
      .poll(() => argsOf(page, 'update_setting'))
      .toEqual([{ update: { key: 'core.ui.locale', value: 'en' } }]);
  });

  test('ArrowDown in the sections opens the module section', async ({ page }) => {
    await openBrowse(page, ANSWERS);
    await openSettings(page);
    const confirmations = sections(page).filter({ hasText: 'Confirmations' });
    await confirmations.focus();

    await page.keyboard.press('ArrowDown');

    await expect(sections(page).filter({ hasText: 'Demo' })).toHaveAttribute('aria-current', 'page');
    await expect(page.getByRole('heading', { level: 1, name: 'Demo' })).toBeVisible();
    await expect(page.getByRole('group', { name: 'Demo flag' })).toBeVisible();
  });

  test('"LANG" keeps the language row, Enter focuses its control, Escape clears the query, then closes', async ({
    page,
  }) => {
    await openBrowse(page, ANSWERS);
    await openSettings(page);

    await typeInSearch(page, 'LANG');

    await expect(sections(page)).toHaveCount(1);
    await expect(sections(page)).toContainText('General');
    await expect(rows(page)).toHaveCount(1);
    await expect(rows(page)).toHaveAttribute('data-setting', 'core.ui.locale');
    await expect(rows(page).locator('.mk-settings-row-label mark')).toHaveText('Lang');

    await page.keyboard.press('Enter');

    await expect(page.getByRole('radio', { checked: true })).toBeFocused();

    await page.keyboard.press('ArrowRight');

    await expect
      .poll(() => argsOf(page, 'update_setting'))
      .toEqual([{ update: { key: 'core.ui.locale', value: 'en' } }]);

    // The focus is on the row's control: the first Escape clears the query and keeps the screen.
    await page.keyboard.press('Escape');

    await expect(region(page)).toBeVisible();
    await expect(search(page)).toHaveValue('');
    await expect(search(page)).toBeFocused();
    await expect(sections(page)).toHaveText(['General', 'Confirmations', 'Demo']);

    await page.keyboard.press('Escape');

    await expect(region(page)).toHaveCount(0);

    await page.keyboard.press('ArrowDown');

    await expect.poll(() => argsOf(page, 'move_cursor')).toEqual([{ panel: 'left', to: { kind: 'next' } }]);
  });

  test('clearing the search brings every section back', async ({ page }) => {
    await openBrowse(page, ANSWERS);
    await openSettings(page);
    await typeInSearch(page, 'lang');
    await expect(sections(page)).toHaveCount(1);

    await page.getByRole('button', { name: 'Clear the search' }).click();

    await expect(sections(page)).toHaveText(['General', 'Confirmations', 'Demo']);
    await expect(sections(page).first()).toHaveAttribute('aria-current', 'page');
  });

  test('choosing a language sends update_setting core.ui.locale', async ({ page }) => {
    await openBrowse(page, ANSWERS);
    await openSettings(page);

    await page.getByRole('radio', { name: 'English' }).click();

    await expect
      .poll(() => argsOf(page, 'update_setting'))
      .toEqual([{ update: { key: 'core.ui.locale', value: 'en' } }]);
  });

  test("the module's switch sends update_setting demo.flag", async ({ page }) => {
    await openBrowse(page, ANSWERS);
    await openSettings(page);
    await openDemoSection(page);

    await page.getByRole('switch', { name: 'Demo flag' }).click();

    await expect.poll(() => argsOf(page, 'update_setting')).toEqual([{ update: { key: 'demo.flag', value: false } }]);
  });

  test('at 900 × 600 the sidebar and the page fit and a long description wraps beside its control', async ({
    page,
  }) => {
    await page.setViewportSize({ height: 600, width: 900 });
    await openBrowse(page, ANSWERS);
    await openSettings(page);

    const box = await region(page).boundingBox();
    const sidebar = await region(page).locator('.mk-settings-sidebar').boundingBox();
    expect(box).not.toBeNull();
    expect(sidebar).not.toBeNull();
    expect(box?.x ?? -1).toBeGreaterThanOrEqual(0);
    expect(box?.y ?? -1).toBeGreaterThanOrEqual(0);
    expect((box?.x ?? Infinity) + (box?.width ?? Infinity)).toBeLessThanOrEqual(900);
    expect((box?.y ?? Infinity) + (box?.height ?? Infinity)).toBeLessThanOrEqual(600);
    expect((sidebar?.x ?? Infinity) + (sidebar?.width ?? Infinity)).toBeLessThanOrEqual(
      (box?.x ?? -1) + (box?.width ?? -1),
    );

    await expect(rows(page)).toHaveCount(2);
    const lines: number[] = [];

    for (const row of await rows(page).all()) {
      const description = row.locator('.mk-settings-row-description');
      const text = await description.boundingBox();
      const control = await row.locator('.mk-settings-row-control').boundingBox();
      const line = await description.evaluate((element) => Number.parseFloat(getComputedStyle(element).lineHeight));

      expect(text).not.toBeNull();
      expect(control).not.toBeNull();
      expect((text?.x ?? Infinity) + (text?.width ?? Infinity)).toBeLessThanOrEqual(control?.x ?? -1);
      lines.push((text?.height ?? 0) / line);
    }

    // The language description is long: it takes more than one line.
    expect(Math.max(...lines)).toBeGreaterThan(1.5);
  });

  test('the settings look the same', async ({ page }) => {
    await openBrowse(page, ANSWERS);
    await openSettings(page);
    await expect(page.getByRole('radio', { name: 'English' })).toBeVisible();

    await expect(page).toHaveScreenshot(['modern', 'settings.png']);
  });

  test('the settings while searching look the same', async ({ page }) => {
    await openBrowse(page, ANSWERS);
    await openSettings(page);

    await typeInSearch(page, 'lang');
    await expect(region(page).locator('mark').first()).toBeVisible();

    await expect(page).toHaveScreenshot(['modern', 'settings-search.png']);
  });

  test("a module's section looks the same", async ({ page }) => {
    await openBrowse(page, ANSWERS);
    await openSettings(page);
    await openDemoSection(page);
    await expect(page.getByRole('switch', { name: 'Demo flag' })).toBeVisible();

    await expect(page).toHaveScreenshot(['modern', 'settings-module.png']);
  });

  test('a read-only settings file looks the same', async ({ page }) => {
    await openBrowse(page, ANSWERS, { settings: readOnlySettings('newer-version') });
    await openSettings(page);
    await expect(region(page)).toContainText('The settings were saved by a newer version of the app');

    await expect(page).toHaveScreenshot(['modern', 'settings-read-only.png']);
  });

  test('the Confirmations section lists the always-asked questions', async ({ page }) => {
    await openBrowse(page, ANSWERS);
    await openSettings(page);
    await sections(page).filter({ hasText: 'Confirmations' }).click();

    const labels = [
      'Before deleting permanently',
      'When an item already exists',
      'Before changing a locked or read-only item',
    ];
    for (const label of labels) {
      const row = page.getByRole('group', { name: label });
      await expect(row).toContainText('Always asked');
      await expect(row.getByRole('switch')).toHaveCount(0);
    }
    await expect(region(page).getByRole('switch')).toHaveCount(4);

    await expect(page).toHaveScreenshot(['modern', 'settings-confirmations.png']);
  });

  test('the Viewer section holds its four settings', async ({ page }) => {
    const settings = settingsWithDivider(500);
    const section = {
      description: coreText('core.setting.section.viewer.description'),
      editor: null,
      id: 'viewer',
      kind: 'core',
      title: coreText('core.setting.section.viewer.title'),
    } as const;
    await openBrowse(page, ANSWERS, {
      settings: {
        ...settings,
        sections: [...settings.sections.slice(0, 2), section, ...settings.sections.slice(2)],
        settings: [...settings.settings, ...viewerSettings({})],
      },
    });
    await openSettings(page);

    await sections(page).filter({ hasText: 'Viewer' }).click();

    await expect(rows(page)).toHaveCount(4);
    for (const row of await rows(page).all()) {
      const offset = await row.evaluate((element) => {
        const middle = (of: Element | null): number => {
          const box = of?.getBoundingClientRect() ?? new DOMRect();

          return box.y + box.height / 2;
        };

        return Math.abs(middle(element.querySelector('.mk-switch, .mk-stepper')) - middle(element));
      });

      expect(offset, 'a control stands in the middle of its row').toBeLessThan(1);
    }
    await page.getByRole('switch', { name: 'Go from the last picture to the first' }).click();
    expect(await argsOf(page, 'update_setting')).toEqual([{ update: { key: 'core.viewer.around', value: true } }]);
    const seconds = page.getByRole('spinbutton', { name: 'Seconds per picture in a slideshow' });
    await expect(seconds).toHaveText('5');
    await seconds.press('ArrowUp');
    await page.getByRole('button', { name: 'Less' }).click();
    expect((await argsOf(page, 'update_setting')).slice(1)).toEqual(
      [6, 4].map((value) => ({ update: { key: 'core.viewer.slideshow-seconds', value } })),
    );

    await page.mouse.move(600, 600);
    await expect(page).toHaveScreenshot(['modern', 'settings-viewer.png']);
  });
});
