import { expect, type Locator, type Page, test } from '@playwright/test';

import type { NativeItem, NativeMenu, Refusal } from '../src/ipc/bindings.generated';

import { answering, inSequence, pushEvent, refusing } from './core-mock';
import { browseSnapshot, text, userMenu } from './fixtures/browse';
import { commandsPage, commandsSettings } from './fixtures/keys';
import { asked, askingDictionary, closed, questions, titles } from './fixtures/questions';
import { argsOf, openBrowse, settled } from './open-browse';

// The user menu and the commands' editor, on the mocked core; the keyboard only.

type Answers = Parameters<typeof openBrowse>[1];
type Popup = { readonly menu: NativeMenu; readonly x: number; readonly y: number };
type Sent = { readonly answer: string };

const closing = { answerQuestion: answering(null, [closed(1)]) };
const firstRun = answering(null, [asked(questions.program)]);

const open = (page: Page, answers: Answers = {}): Promise<void> =>
  openBrowse(
    page,
    { getDictionary: askingDictionary(), ...closing, ...answers },
    { snapshot: browseSnapshot({ menu: userMenu() }) },
  );

const popups = async (page: Page): Promise<readonly Popup[]> => (await argsOf(page, 'popup_menu')) as Popup[];
const answersSent = async (page: Page): Promise<readonly Sent[]> => (await argsOf(page, 'answer_question')) as Sent[];

const commandItem = (items: readonly NativeItem[] | undefined, title: string): NativeItem | undefined =>
  items?.find((item) => item.kind === 'command' && item.title === title);

/** F2, then the choice of `Write args` as the shell reports it: the item's own id comes back as `menu-activated`. */
const chooseWriteArgs = async (page: Page): Promise<void> => {
  const before = (await popups(page)).length;

  await page.keyboard.press('F2');
  await expect.poll(async () => (await popups(page)).length).toBe(before + 1);
  const item = commandItem((await popups(page)).at(-1)?.menu.items, 'Write args');

  await pushEvent(page, { item: item?.kind === 'command' ? item.id : '', type: 'menu-activated' });
};

const dialogOf = (page: Page): Locator => page.getByRole('dialog', { name: titles.program });

const notApplicable: Refusal = {
  code: 'command-not-applicable',
  fields: [],
  text: text('core.error.command-not-applicable', { name: { kind: 'text', value: 'Write args' } }),
};

// Tabs until `target` has the focus (at most `limit` times): a section's controls are reached with the keyboard alone.
const tabTo = async (page: Page, target: Locator, limit = 30): Promise<void> => {
  for (let step = 0; step < limit; step += 1) {
    if (await target.evaluate((element) => element === document.activeElement)) {
      return;
    }

    await page.keyboard.press('Tab');
  }

  await expect(target).toBeFocused();
};

test.describe('negative cases', () => {
  test("Escape at the first run's question runs nothing", async ({ page }) => {
    await open(page, { runUserCommand: firstRun });
    await chooseWriteArgs(page);
    await expect(dialogOf(page)).toBeVisible();

    await page.keyboard.press('Escape');

    await expect(dialogOf(page)).toHaveCount(0);
    expect(await answersSent(page)).toMatchObject([{ answer: 'cancel' }]);
    await settled(page);
    expect(await argsOf(page, 'run_user_command')).toEqual([{ command: 1, panel: 'left' }]);
  });

  test('a command that cannot run here is said in the core words', async ({ page }) => {
    await open(page, { runUserCommand: refusing(notApplicable) });

    await chooseWriteArgs(page);

    await expect(page.locator('.mk-frame-notice')).toHaveText('“Write args” needs an item that is not here.');
  });

  test("the question's default is Cancel", async ({ page }) => {
    await open(page, { runUserCommand: firstRun });
    await chooseWriteArgs(page);
    await expect(dialogOf(page)).toBeVisible();

    await page.keyboard.press('Enter');

    await expect(dialogOf(page)).toHaveCount(0);
    expect(await answersSent(page)).toMatchObject([{ answer: 'cancel' }]);
  });
});

test.describe('positive cases', () => {
  test("a command is made on the commands' section with the keyboard only", async ({ page }) => {
    await openBrowse(
      page,
      {
        editUserCommands: null,
        getUserCommands: { buttons: [], commands: [], placeholders: commandsPage().placeholders, runnable: [] },
      },
      { settings: commandsSettings() },
    );
    await page.keyboard.press('Meta+Comma');
    await expect(page.locator('.mk-settings-nav [aria-current="page"]')).toBeFocused();
    await page.keyboard.press('End');
    await expect(page.locator('.mk-settings-nav [aria-current="page"]')).toHaveText('Commands');

    await tabTo(page, page.getByRole('button', { name: 'New command' }));
    await page.keyboard.press('Enter');
    await tabTo(page, page.getByRole('textbox', { name: 'Name' }));
    await page.keyboard.type('Write args');
    await tabTo(page, page.getByRole('textbox', { name: 'Program' }));
    await page.keyboard.type('/Users/me/bin/write-args.sh');
    await tabTo(page, page.getByRole('button', { name: 'Add a placeholder' }));
    await page.keyboard.press('Enter');
    await expect(page.getByRole('menuitem', { name: 'The path under the cursor' })).toBeFocused();
    await page.keyboard.press('Enter');
    await tabTo(page, page.getByRole('button', { name: 'Save' }));
    await page.keyboard.press('Enter');

    await expect
      .poll(() => argsOf(page, 'edit_user_commands'))
      .toEqual([
        {
          edit: {
            command: {
              args: [{ kind: 'placeholder', placeholder: { kind: 'cursor-path' } }],
              folder: { kind: 'active-folder' },
              group: null,
              id: null,
              name: 'Write args',
              output: 'hidden',
              program: '/Users/me/bin/write-args.sh',
            },
            kind: 'save-command',
          },
        },
      ]);
  });

  test('F2 pops the user menu up', async ({ page }) => {
    await open(page);

    await page.keyboard.press('F2');

    await expect.poll(async () => (await popups(page)).length).toBe(1);
    const items = (await popups(page))[0]?.menu.items ?? [];

    expect(items.map((item) => (item.kind === 'command' || item.kind === 'submenu' ? item.title : item.kind))).toEqual([
      'Write args',
      'Tools',
    ]);
    const tools = items[1];

    expect(
      tools?.kind === 'submenu' ? tools.items.map((item) => (item.kind === 'command' ? item.title : '')) : [],
    ).toEqual(['Note']);
  });

  test("choosing a command asks the first run's question", async ({ page }) => {
    await open(page, { runUserCommand: firstRun });

    await chooseWriteArgs(page);

    const dialog = dialogOf(page);

    await expect(dialog).toBeVisible();
    expect(await argsOf(page, 'run_user_command')).toEqual([{ command: 1, panel: 'left' }]);
    await expect(dialog.getByText('/Users/me/bin/write-args.sh', { exact: true })).toBeVisible();
    await expect(dialog.getByRole('list', { name: 'Arguments' }).getByRole('listitem')).toHaveCount(4);
    await expect(dialog.getByText('/Users/me', { exact: true })).toBeVisible();

    await page.keyboard.press('R');

    await expect(dialog).toHaveCount(0);
    expect(await answersSent(page)).toMatchObject([{ answer: 'confirm' }]);
  });

  test('the second run asks nothing', async ({ page }) => {
    await open(page, { runUserCommand: inSequence(firstRun, answering(null, [])) });
    await chooseWriteArgs(page);
    await expect(dialogOf(page)).toBeVisible();
    await page.keyboard.press('R');
    await expect(dialogOf(page)).toHaveCount(0);

    await chooseWriteArgs(page);

    await expect.poll(() => argsOf(page, 'run_user_command')).toHaveLength(2);
    await settled(page);
    await expect(page.getByRole('dialog')).toHaveCount(0);
    expect(await answersSent(page)).toHaveLength(1);
  });
});
