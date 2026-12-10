import { expect, type Locator, type Page, test } from '@playwright/test';

import type { NativeItem, NativeMenuBar } from '../src/ipc/bindings.generated';

import { answering, pushEvent } from './core-mock';
import { buttonsChanged, buttonsSnapshot, buttonsSwapped } from './fixtures/buttons';
import { asked, askingDictionary, questions, titles } from './fixtures/questions';
import { argsOf, commandNames, openBrowse, settled } from './open-browse';

// The button bar on the mocked core: its toggle in the View menu, a click and Enter, a greyed button, arranging.

type Answers = Parameters<typeof openBrowse>[1];

const open = (page: Page, shown: boolean, answers: Answers = {}): Promise<void> =>
  openBrowse(
    page,
    { getDictionary: askingDictionary(), runAction: null, runUserCommand: null, ...answers },
    {
      snapshot: buttonsSnapshot(shown),
    },
  );

const bar = (page: Page): Locator => page.getByRole('toolbar', { name: 'Buttons' });
const button = (page: Page, name: string): Locator => bar(page).getByRole('button', { name });

const menuItems = (menu: NativeMenuBar): readonly NativeItem[] =>
  menu.menus.flatMap((entry) => entry.items.flatMap((item) => (item.kind === 'submenu' ? item.items : [item])));

/** The id the shell was given for the item titled `title` in the last bar sent. */
const idOfItem = async (page: Page, title: string): Promise<string> => {
  const sent = (await argsOf(page, 'set_menu')) as readonly { menu: NativeMenuBar }[];
  const item = menuItems(sent.at(-1)?.menu ?? { menus: [] }).find(
    (candidate) => candidate.kind === 'command' && candidate.title === title,
  );

  if (item?.kind !== 'command') {
    throw new Error(`The bar has no item "${title}"`);
  }

  return item.id;
};

test.describe('negative cases', () => {
  test('with the bar hidden no toolbar is drawn', async ({ page }) => {
    await open(page, false);

    await expect(page.getByRole('toolbar', { name: 'Actions' })).toBeVisible();
    await expect(bar(page)).toHaveCount(0);
  });

  test('a greyed button sends nothing', async ({ page }) => {
    await open(page, true);
    await expect(button(page, 'Rename')).toHaveAttribute('aria-disabled', 'true');

    // A plain click waits for an enabled button: a greyed one is aria-disabled, and the click is forced on purpose.
    // eslint-disable-next-line playwright/no-force-option -- the button is greyed, and the test is that nothing is sent
    await button(page, 'Rename').click({ force: true });
    await button(page, 'Rename').focus();
    await page.keyboard.press('Enter');

    await settled(page);
    expect(await commandNames(page)).not.toContain('run_action');
  });

  test('a button pressed while a question is shown sends nothing', async ({ page }) => {
    await open(page, true);
    await pushEvent(page, asked(questions.trash));
    await expect(page.getByRole('dialog', { name: titles.trash })).toBeVisible();

    await button(page, 'New folder').dispatchEvent('click');

    await settled(page);
    expect(await commandNames(page)).not.toContain('run_action');
  });
});

test.describe('positive cases', () => {
  test('View › Show the button bar shows the bar', async ({ page }) => {
    await open(page, false, { updateSetting: answering(null, [buttonsChanged()]) });
    await expect(bar(page)).toHaveCount(0);

    await pushEvent(page, { item: await idOfItem(page, 'Show the button bar'), type: 'menu-activated' });

    await expect
      .poll(() => argsOf(page, 'update_setting'))
      .toEqual([{ update: { key: 'commands.button-bar', value: true } }]);
    await expect(bar(page)).toBeVisible();
    await expect(button(page, 'New folder')).toBeVisible();
  });

  test('a click runs its command', async ({ page }) => {
    await open(page, true);

    await button(page, 'New folder').click();

    await expect
      .poll(() => argsOf(page, 'run_action'))
      .toEqual([{ action: 'file-operations.make-folder', panel: 'left' }]);
  });

  test('Enter on a focused button runs it', async ({ page }) => {
    await open(page, true);
    await button(page, 'New folder').focus();

    await page.keyboard.press('Enter');

    await expect
      .poll(() => argsOf(page, 'run_action'))
      .toEqual([{ action: 'file-operations.make-folder', panel: 'left' }]);
  });

  test("a user command's button runs it", async ({ page }) => {
    await open(page, true);

    await button(page, 'Open in editor').click();

    await expect.poll(() => argsOf(page, 'run_user_command')).toEqual([{ command: 1, panel: 'left' }]);
  });

  test('arranging moves a button with ⇧→ and Done ends it', async ({ page }) => {
    await open(page, true, { editUserCommands: answering(null, [buttonsChanged(buttonsSwapped())]) });
    await button(page, 'Arrange the buttons').click();
    await button(page, 'New folder').focus();

    await page.keyboard.press('Shift+ArrowRight');

    await expect
      .poll(() => argsOf(page, 'edit_user_commands'))
      .toEqual([{ edit: { id: 1, kind: 'move-button', to: 1 } }]);
    await expect(bar(page).getByRole('button')).toHaveText(['Open in editor', 'New folder', 'Rename', 'Done']);
    await expect(button(page, 'New folder')).toBeFocused();

    await button(page, 'Done').click();

    await expect(button(page, 'Arrange the buttons')).toBeVisible();
  });
});
