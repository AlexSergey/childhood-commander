import { expect, type Page } from '@playwright/test';

import type { SettingsView, Snapshot } from '../src/ipc/bindings.generated';

import { coreCalls, mockCore } from './core-mock';
import { appInfo, browseSnapshot, dictionary, settingsWithDivider } from './fixtures/browse';

type Answers = Parameters<typeof mockCore>[1];

const TITLE = 'Childhood Commander · Version 1.0.0';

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
