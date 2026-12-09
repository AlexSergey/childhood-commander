import { expect, type Page, test } from '@playwright/test';

import type { Event, KeyBinding, Snapshot } from '../src/ipc/bindings.generated';

import { answering, pushEvent } from './core-mock';
import { browseSnapshot } from './fixtures/browse';
import { asked, askingDictionary, closed, openAsking, questions, titles } from './fixtures/questions';
import {
  cancelledAtItsQuestion,
  operationRunning,
  operationStarted,
  outcomeDone,
  outcomeRefused,
} from './fixtures/screens';
import { argsOf, openBrowse, settled } from './open-browse';

// The operations on the mocked core: the module's keys come from the snapshot's keymap, the core answers with the
// events it would send.

const bound = (key: string, action: string): KeyBinding => ({
  chord: { key, modifiers: [] },
  command: { action, kind: 'run-action' },
});

const withOperationKeys = (): Snapshot => {
  const snapshot = browseSnapshot();

  return {
    ...snapshot,
    keymap: [...snapshot.keymap, bound('F5', 'file-operations.copy'), bound('F7', 'file-operations.make-folder')],
  };
};

const progressOf = (events: readonly Event[]): Extract<Event, { type: 'operation-progress' }> => {
  const event = events.at(-1);
  if (event?.type !== 'operation-progress') {
    throw new Error('the fixture ends with no progress');
  }

  return event;
};

const finishOf = (events: readonly Event[]): Event => {
  const event = events.at(-1);
  if (event?.type !== 'operation-finished') {
    throw new Error('the fixture ends with no finish');
  }

  return event;
};

const firstProgress = progressOf(operationRunning);

const pushEach = async (page: Page, events: readonly Event[]): Promise<void> => {
  for (const event of events) {
    await pushEvent(page, event);
  }
};

// The refused copy as operation `id`: a closed outcome stays closed, so each refusal is another operation.
const refusedAs = (id: number): readonly Event[] =>
  outcomeRefused.map((event) => ('operation' in event ? { ...event, operation: id } : event));

type Sent = { readonly answer: string; readonly values: readonly unknown[] };

const answersSent = async (page: Page): Promise<readonly Sent[]> => (await argsOf(page, 'answer_question')) as Sent[];

test.describe('negative cases', () => {
  test('Escape on the transfer question sends Cancel and the cancelled outcome is shown', async ({ page }) => {
    // The core closes the question, then ends the operation as cancelled, as it does on the real disk.
    const dialog = await openAsking(page, questions.copy, titles.copy, {
      answerQuestion: answering(null, [closed(1), cancelledAtItsQuestion]),
    });

    await page.keyboard.press('Escape');

    await expect(dialog).toBeHidden();
    expect(await answersSent(page)).toMatchObject([{ answer: 'cancel', values: [] }]);
    await expect(page.getByRole('status')).toContainText('Cancelled after 0 items.');
  });

  test('Enter on the no-Trash question sends Cancel', async ({ page }) => {
    await openAsking(page, questions.noTrash, titles.noTrash, { answerQuestion: answering(null, [closed(1)]) });

    await page.keyboard.press('Enter');

    await expect.poll(() => answersSent(page)).toHaveLength(1);
    expect(await answersSent(page)).toMatchObject([{ answer: 'cancel', values: [] }]);
  });

  test('a refused outcome is told in a dialog, not the strip, and no key reaches the core while it is open', async ({
    page,
  }) => {
    await openBrowse(page);
    await pushEach(page, outcomeRefused);
    const dialog = page.getByRole('alertdialog', { name: 'Nothing was copied.' });

    await expect(dialog).toBeVisible();
    await expect(dialog.getByText('Refused')).toBeVisible();
    await expect(
      dialog.getByText('The items are already in that folder; use Copy as to copy under a new name.'),
    ).toBeVisible();
    await expect(page.getByRole('status').filter({ hasText: 'Nothing was copied.' })).toHaveCount(0);
    await expect(dialog.getByRole('button', { name: 'OK' })).toBeFocused();

    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('Tab');
    await settled(page);

    await expect(dialog).toBeVisible();
    expect(await argsOf(page, 'move_cursor')).toEqual([]);
    expect(await argsOf(page, 'activate_panel')).toEqual([]);
  });
});

test.describe('positive cases', () => {
  test("the progress's Cancel sends cancel_operation", async ({ page }) => {
    await openBrowse(page, { cancelOperation: null });
    await pushEach(page, operationRunning);

    await page.getByRole('button', { name: 'Cancel' }).click();

    await expect.poll(() => argsOf(page, 'cancel_operation')).toEqual([{ operation: 3 }]);
  });

  test('F5 asks, the progress runs, the outcome is shown', async ({ page }) => {
    await openBrowse(
      page,
      {
        answerQuestion: answering(null, [closed(1), operationStarted, firstProgress]),
        getDictionary: askingDictionary(),
        runAction: answering(null, [asked(questions.copy)]),
      },
      { snapshot: withOperationKeys() },
    );

    await page.keyboard.press('F5');
    const dialog = page.getByRole('dialog', { name: titles.copy });
    await expect(dialog).toBeVisible();
    expect(await argsOf(page, 'run_action')).toEqual([{ action: 'file-operations.copy', panel: 'left' }]);
    await page.keyboard.press('Enter');

    await expect(dialog).toBeHidden();
    await expect(page.getByRole('progressbar', { name: 'Copying 8 items' })).toBeVisible();
    await expect(page.getByText('3 kB of 8 kB, about 5 seconds left')).toBeVisible();

    await pushEvent(page, { ...firstProgress, progress: { ...firstProgress.progress, bytesDone: 6000 } });
    await expect(page.getByText('6 kB of 8 kB, about 5 seconds left')).toBeVisible();
    await pushEvent(page, finishOf(outcomeDone));

    await expect(page.getByRole('progressbar')).toHaveCount(0);
    await expect(page.getByRole('status')).toContainText('Copied 8 items.');
  });

  test('F7 types a name', async ({ page }) => {
    await openBrowse(
      page,
      {
        answerQuestion: answering(null, [closed(1)]),
        getDictionary: askingDictionary(),
        runAction: answering(null, [asked(questions.nameNewFolder)]),
      },
      { snapshot: withOperationKeys() },
    );

    await page.keyboard.press('F7');
    const name = page.getByRole('dialog', { name: titles.nameNewFolder }).getByRole('textbox', { name: 'Name' });
    await expect(name).toBeFocused();
    await page.keyboard.type('new');
    await page.keyboard.press('Enter');

    await expect.poll(() => answersSent(page)).toHaveLength(1);
    expect(await answersSent(page)).toMatchObject([
      { answer: 'confirm', values: [{ field: 'name', value: { kind: 'text', value: 'new' } }] },
    ]);
  });

  test("the refusal's dialog closes by OK, Enter or Escape, and the keys come back", async ({ page }) => {
    await openBrowse(page, { moveCursor: null });
    const dialog = page.getByRole('alertdialog', { name: 'Nothing was copied.' });

    await pushEach(page, refusedAs(11));
    await dialog.getByRole('button', { name: 'OK' }).click();
    await expect(dialog).toBeHidden();

    for (const [id, key] of [
      [12, 'Enter'],
      [13, 'Escape'],
    ] as const) {
      await pushEach(page, refusedAs(id));
      await expect(dialog).toBeVisible();
      await page.keyboard.press(key);
      await expect(dialog).toBeHidden();
    }

    await page.keyboard.press('ArrowDown');

    await expect.poll(async () => (await argsOf(page, 'move_cursor')).length).toBe(1);
  });

  test('the outcome closes', async ({ page }) => {
    await openBrowse(page);
    await pushEach(page, outcomeDone);
    const outcome = page.getByRole('status');
    await expect(outcome).toContainText('Copied 8 items.');

    await outcome.getByRole('button', { name: 'Close' }).click();

    await expect(outcome).toHaveCount(0);
  });
});
