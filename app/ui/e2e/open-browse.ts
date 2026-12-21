import { expect, type Page } from '@playwright/test';

import type { SettingsView, Snapshot } from '../src/ipc/bindings.generated';

import { coreCalls, mockCore } from './core-mock';
import { appInfo, browseSnapshot, dictionary, settingsWithDivider } from './fixtures/browse';

type Answers = Parameters<typeof mockCore>[1];

const TITLE = 'Childhood Commander · Version 0.1.0';

type Options = {
  /** Where the divider is, per mille of the width; the middle by default. */
  readonly divider?: number;
  /** The settings `get_settings` answers; the divider's at the middle by default. */
  readonly settings?: SettingsView;
  readonly snapshot?: Snapshot;
};

/** Opens the app on the mocked core over the home folder (or the snapshot given) and waits for the connected screen. */
export const openBrowse = async (page: Page, answers: Answers = {}, options: Options = {}): Promise<void> => {
  await mockCore(page, {
    appInfo,
    getDictionary: dictionary(),
    getSettings: options.settings ?? settingsWithDivider(options.divider ?? 500),
    hello: options.snapshot ?? browseSnapshot(),
    ...answers,
  });
  await page.goto('/');
  await expect(page.getByRole('heading', { name: TITLE })).toBeVisible();
};

/** The names of the commands the page sent, in order. */
export const commandNames = async (page: Page): Promise<readonly string[]> =>
  (await coreCalls(page)).map((call) => call.command);

/** The arguments of the commands named `command`, in order. */
export const argsOf = async (page: Page, command: string): Promise<readonly unknown[]> =>
  (await coreCalls(page)).filter((call) => call.command === command).map((call) => call.args);

/** A frame drawn after the page was told: what the page was going to do on its own has been done. */
export const settled = (page: Page): Promise<void> =>
  page.evaluate(
    () =>
      new Promise<void>((resolve) => {
        requestAnimationFrame(() => {
          requestAnimationFrame(() => {
            resolve();
          });
        });
      }),
  );

/**
 * Presses Tab, or Shift+Tab `back`, so that it reaches buttons too: WebKit stops at them only when the Mac's "Keyboard
 * navigation" is on, but always with Option held.
 */
export const pressTab = async (page: Page, back = false): Promise<void> => {
  const webkit = page.context().browser()?.browserType().name() === 'webkit';

  await page.keyboard.press(`${webkit ? 'Alt+' : ''}${back ? 'Shift+' : ''}Tab`);
};

/** Records of each key press from now on whether the page took it: one it leaves goes on to the native menu. */
export const watchKeys = (page: Page): Promise<void> =>
  page.evaluate(() => {
    window.addEventListener('keydown', (event) => {
      const kept = document.body.dataset.taken ?? '';
      document.body.dataset.taken = `${kept}${event.key}:${String(event.defaultPrevented)} `;
    });
  });

/** The keys recorded, a modifier's own press left out: `F8:true` for one taken. */
export const takenKeys = async (page: Page): Promise<readonly string[]> =>
  ((await page.locator('body').getAttribute('data-taken')) ?? '')
    .split(' ')
    .filter((key) => !/^(?:(?:Alt|Control|Meta|Shift):.*)?$/u.test(key));
