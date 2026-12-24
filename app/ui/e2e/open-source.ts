import { expect, type Locator, type Page } from '@playwright/test';

import type { SettingsView } from '../src/ipc/bindings.generated';

import { viewerSettings } from '../src/test/fixtures';
import { reading } from './core-mock';
import { browseSnapshot, NOTES, settingsWithDivider } from './fixtures/browse';
import { textOfFile } from './fixtures/viewer';
import { openBrowse } from './open-browse';

/** The rows of the source file shown. */
export const sourceRows = (page: Page): Locator =>
  page.getByRole('region', { name: 'Viewer' }).getByRole('document', { name: 'main.rs' });

/** What is drawn in one of the colours of a language. */
export const coloured = (page: Page, kind: string): Locator => sourceRows(page).locator(`.tok-${kind}`);

export const viewerSettingsOf = (wrap: boolean): SettingsView => {
  const settings = settingsWithDivider(500);

  return { ...settings, settings: [...settings.settings, ...viewerSettings({ wrap })] };
};

/**
 * Opens the viewer over a source file of the lines `texts`, its core keeping the whole text; returns the scripts loaded
 * since, those of a worker too, and what the console said.
 */
export const openSource = async (
  page: Page,
  language: null | string,
  texts: readonly string[],
): Promise<{ readonly said: string[]; readonly scripts: string[] }> => {
  const scripts: string[] = [];
  const said: string[] = [];

  page.on('request', (request) => {
    if (request.url().endsWith('.js')) {
      scripts.push(new URL(request.url()).pathname);
    }
  });
  page.on('console', (message) => {
    said.push(message.text());
  });
  await openBrowse(
    page,
    {
      answerQuestion: null,
      moveCursor: null,
      readViewerText: texts.map((text) => `${text}\n`).join(''),
      updateSetting: null,
      viewer: reading({ ...textOfFile, name: 'main.rs' }, texts, 0, language),
    },
    { settings: viewerSettingsOf(true), snapshot: browseSnapshot({}, NOTES.id) },
  );
  await expect(page.getByRole('region', { name: 'Left panel' }).getByRole('option', { selected: true })).toBeVisible();
  scripts.length = 0;
  said.length = 0;
  await page.keyboard.press('F3');
  await expect(sourceRows(page)).toBeFocused();
  await page
    .getByRole('region', { name: 'Viewer' })
    .evaluate((element) => Promise.all(element.getAnimations().map((each) => each.finished)));

  return { said, scripts };
};
