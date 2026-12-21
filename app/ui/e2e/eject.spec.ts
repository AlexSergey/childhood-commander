import { expect, type Locator, type Page, test } from '@playwright/test';

import type { MenuItem, NativeMenu, PanelId, PanelView, Snapshot, Text } from '../src/ipc/bindings.generated';

import { translateText } from '../src/i18n/translate';
import { notMountedZone, volumeZone, ZONE_STARTUP } from '../src/test/fixtures';
import { answering, pushEvent, refusing } from './core-mock';
import { browseSnapshot, dictionary, panelView, text } from './fixtures/browse';
import { argsOf, openBrowse, settled } from './open-browse';

// Ejecting a disk by the keyboard alone, on the mocked core; what the core itself does is in its own tests.

const words = dictionary();

const wordsOf = (said: Text): string => translateText(words, 'en', said);

const CARD = volumeZone(2, 'CARD', 'removable');

const STICK = notMountedZone(3, 'STICK', 'removable');

const region = (page: Page, panel: PanelId): Locator =>
  page.getByRole('region', { name: panel === 'left' ? 'Left panel' : 'Right panel' });

const tab = (page: Page, panel: PanelId, name: string): Locator =>
  region(page, panel).getByRole('tab', { exact: true, name });

// The left panel shows the card; the right one is at home.
const onTheCard = (): Snapshot => ({
  ...browseSnapshot({ left: panelView({ entries: [], segments: [], zone: CARD.id }) }),
  zones: [ZONE_STARTUP, CARD],
});

// The left panel shows the card; a stick that is not mounted beside it.
const withAStick = (): Snapshot => ({ ...onTheCard(), zones: [ZONE_STARTUP, CARD, STICK] });

const home: PanelView = panelView({ entries: [] });

// What the core says of a card's tab: eject and unmount.
const cardMenu = (): MenuItem[] =>
  (['eject', 'unmount'] as const).map((act) => ({
    act,
    enabled: true,
    kind: 'zone-act',
    title: text(`core.zone-act.${act}`),
    zone: CARD.id,
  }));

type Popup = { readonly menu: NativeMenu; readonly x: number; readonly y: number };

const popups = async (page: Page): Promise<readonly Popup[]> => (await argsOf(page, 'popup_menu')) as Popup[];

const titlesOf = (popup: Popup | undefined): readonly string[] =>
  (popup?.menu.items ?? []).flatMap((item) => (item.kind === 'command' ? [item.title] : []));

test.describe('negative cases', () => {
  test('an eject in use says what runs', async ({ page }) => {
    const said = text('core.error.zone-in-use', {
      operation: { kind: 'text', value: 'Copy' },
      zone: { kind: 'text', value: CARD.name },
    });
    await openBrowse(
      page,
      { actOnZone: refusing({ code: 'zone-in-use', fields: [], text: said }) },
      { snapshot: onTheCard() },
    );

    await page.keyboard.press('Meta+e');

    await expect(page.getByRole('status')).toContainText(wordsOf(said));
    expect(await argsOf(page, 'act_on_zone')).toEqual([{ act: 'eject', zone: CARD.id }]);
    await expect(tab(page, 'left', CARD.name)).toHaveAttribute('aria-selected', 'true');
  });

  test('an eject macOS refuses names the program', async ({ page }) => {
    const reason = text('core.disk.in-use-by', {
      program: { kind: 'text', value: 'Preview' },
      zone: { kind: 'text', value: CARD.name },
    });
    await openBrowse(
      page,
      { actOnZone: answering(null, [{ reason, type: 'zone-act-failed', zone: CARD.id }]) },
      { snapshot: onTheCard() },
    );

    await page.keyboard.press('Meta+e');

    await expect(page.getByRole('status')).toContainText(wordsOf(reason));
    await expect(tab(page, 'left', CARD.name)).toHaveAttribute('aria-selected', 'true');
  });

  test('Enter on a tab that is not mounted says what to do', async ({ page }) => {
    const said = text('core.source.not-mounted');
    await openBrowse(
      page,
      { activatePanel: answering(null, []), openZone: refusing({ code: 'source', fields: [], text: said }) },
      { snapshot: withAStick() },
    );
    await tab(page, 'left', STICK.name).focus();

    await page.keyboard.press('Enter');

    await expect(page.getByRole('status')).toContainText(wordsOf(said));
    expect(await argsOf(page, 'open_zone')).toEqual([{ panel: 'left', zone: STICK.id }]);
    await expect(tab(page, 'left', CARD.name)).toHaveAttribute('aria-selected', 'true');
    await expect(region(page, 'left').getByTitle(`Eject ${STICK.name}`)).toHaveCount(0);
  });
});

test.describe('positive cases', () => {
  test("Command+E ejects the panel's disk and the panel goes home", async ({ page }) => {
    await openBrowse(
      page,
      {
        actOnZone: answering(null, [
          { type: 'zones-changed', zones: [ZONE_STARTUP] },
          { panel: 'left', type: 'panel-changed', view: home },
        ]),
      },
      { snapshot: onTheCard() },
    );

    await page.keyboard.press('Meta+e');

    await expect(tab(page, 'left', CARD.name)).toHaveCount(0);
    await expect(tab(page, 'left', ZONE_STARTUP.name)).toHaveAttribute('aria-selected', 'true');
    expect(await argsOf(page, 'act_on_zone')).toEqual([{ act: 'eject', zone: CARD.id }]);
  });

  test("the context menu's key on a tab offers Eject and Unmount", async ({ page }) => {
    await openBrowse(page, { zoneMenu: answering(cardMenu(), []) }, { snapshot: onTheCard() });
    await tab(page, 'left', CARD.name).focus();

    await page.keyboard.press('Shift+F10');

    await expect.poll(async () => (await popups(page)).length).toBe(1);
    const [popup] = await popups(page);
    expect(titlesOf(popup)).toEqual(['Eject', 'Unmount']);
    expect(await argsOf(page, 'zone_menu')).toEqual([{ zone: CARD.id }]);
    expect(await argsOf(page, 'context_menu')).toEqual([]);
    expect(await argsOf(page, 'open_zone')).toEqual([]);
    const [eject] = popup?.menu.items ?? [];
    expect(eject?.kind === 'command' ? eject.id : '').toBe(`z:{"act":"eject","zone":${CARD.id}}`);
  });

  test('a right-click on a tab pops up its menu', async ({ page }) => {
    await openBrowse(
      page,
      { actOnZone: answering(null, []), zoneMenu: answering(cardMenu(), []) },
      { snapshot: onTheCard() },
    );
    const card = tab(page, 'left', CARD.name);
    const box = await card.boundingBox();

    await card.click({ button: 'right', position: { x: 12, y: 8 } });

    await expect.poll(async () => (await popups(page)).length).toBe(1);
    const [popup] = await popups(page);
    expect(titlesOf(popup)).toEqual(['Eject', 'Unmount']);
    expect(Math.abs((popup?.x ?? 0) - ((box?.x ?? 0) + 12))).toBeLessThanOrEqual(2);
    expect(Math.abs((popup?.y ?? 0) - ((box?.y ?? 0) + 8))).toBeLessThanOrEqual(2);
    expect(await argsOf(page, 'context_menu')).toEqual([]);
    const unmount = (popup?.menu.items ?? []).flatMap((item) => (item.kind === 'command' ? [item] : []))[1];

    await pushEvent(page, { item: unmount?.id ?? '', type: 'menu-activated' });

    await expect.poll(() => argsOf(page, 'act_on_zone')).toEqual([{ act: 'unmount', zone: CARD.id }]);
  });

  test("a right-click on a tab's name marks no word of it", async ({ page }) => {
    await openBrowse(page, { zoneMenu: answering(cardMenu(), []) }, { snapshot: onTheCard() });

    await tab(page, 'left', CARD.name).getByText(CARD.name).click({ button: 'right' });

    await expect.poll(async () => (await popups(page)).length).toBe(1);
    expect(await page.evaluate(() => getSelection()?.toString())).toBe('');
  });

  test("Mount in the tab's menu asks the core", async ({ page }) => {
    const mount: MenuItem = {
      act: 'mount',
      enabled: true,
      kind: 'zone-act',
      title: text('core.zone-act.mount'),
      zone: STICK.id,
    };
    await openBrowse(
      page,
      { actOnZone: answering(null, []), zoneMenu: answering([mount], []) },
      { snapshot: withAStick() },
    );

    await tab(page, 'left', STICK.name).click({ button: 'right' });

    await expect.poll(async () => (await popups(page)).length).toBe(1);
    const [popup] = await popups(page);
    expect(titlesOf(popup)).toEqual(['Mount']);
    const [item] = (popup?.menu.items ?? []).flatMap((one) => (one.kind === 'command' ? [one] : []));
    await pushEvent(page, { item: item?.id ?? '', type: 'menu-activated' });
    await expect.poll(() => argsOf(page, 'act_on_zone')).toEqual([{ act: 'mount', zone: STICK.id }]);
    expect(await argsOf(page, 'open_zone')).toEqual([]);
  });

  test('a tab that is not mounted is muted', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: withAStick() });
    await expect(tab(page, 'left', STICK.name)).toBeVisible();
    await settled(page);

    await expect(region(page, 'left').getByRole('tablist')).toHaveScreenshot(['modern', 'zone-not-mounted.png']);
  });

  test('a row with a card and its button looks the same', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: onTheCard() });
    await expect(region(page, 'left').getByTitle('Eject CARD')).toBeVisible();
    await settled(page);

    await expect(region(page, 'left').getByRole('tablist')).toHaveScreenshot(['modern', 'zone-eject-button.png']);
  });
});
