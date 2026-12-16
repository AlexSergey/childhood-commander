import { expect, type Page, test } from '@playwright/test';

import { answering, pushEvent } from './core-mock';
import {
  agentCommand,
  agentConnected,
  agentDisconnected,
  agentLine,
  agentListing,
  agentSnapshot,
  everyOutcome,
} from './fixtures/agent';
import { asked, questions, titles } from './fixtures/questions';
import { operationStarted } from './fixtures/screens';
import { argsOf, openBrowse } from './open-browse';

// The mark in the title bar and the list under the panels while an agent controls the window, on the mocked core.

const MARK = 'An agent controls this window';

const list = (page: Page): ReturnType<Page['getByRole']> => page.getByRole('log');

const mark = (page: Page): ReturnType<Page['getByText']> => page.getByText(MARK);

test.describe('negative cases', () => {
  test('shows no mark without an agent', async ({ page }) => {
    await openBrowse(page);

    await expect(mark(page)).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Disconnect' })).toHaveCount(0);
    await expect(list(page)).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'What the agent did' })).toHaveCount(0);
  });
});

test.describe('positive cases', () => {
  test('shows the mark while an agent is connected', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: agentSnapshot() });

    await expect(mark(page)).toBeVisible();

    await pushEvent(page, agentDisconnected);
    await expect(mark(page)).toHaveCount(0);

    await pushEvent(page, agentConnected);
    await expect(mark(page)).toBeVisible();
  });

  test('disconnects from the mark', async ({ page }) => {
    await openBrowse(page, { disconnectAgent: answering(null, [agentDisconnected]) }, { snapshot: agentSnapshot() });

    await page.getByRole('button', { name: 'Disconnect' }).click();

    await expect(mark(page)).toHaveCount(0);
    expect(await argsOf(page, 'disconnect_agent')).toEqual([{}]);
  });

  test('Disconnect follows the panels in document order and takes focus', async ({ page }) => {
    // Tab is the keymap's key (it switches the panels), so the order is read from the page: the mark follows the panels
    // in the document and no tabindex above 0 moves it; the keyboard route to end a session is the Help item.
    await openBrowse(page, {}, { snapshot: agentSnapshot() });
    const disconnect = page.getByRole('button', { name: 'Disconnect' });

    const afterPanels = await disconnect.evaluate(
      (button) =>
        (document.querySelector('main')?.compareDocumentPosition(button) ?? 0) & Node.DOCUMENT_POSITION_FOLLOWING,
    );
    const positive = await page.evaluate(() =>
      [...document.querySelectorAll('[tabindex]')].some((node) => Number(node.getAttribute('tabindex')) > 0),
    );
    await disconnect.focus();

    expect(afterPanels).not.toBe(0);
    expect(positive).toBe(false);
    await expect(disconnect).toBeFocused();
  });

  test('the title bar with the mark', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: agentSnapshot() });

    await expect(page).toHaveScreenshot(['modern', 'agent-mark.png']);
  });

  test('the title bar with the mark at the narrowest window', async ({ page }) => {
    await page.setViewportSize({ height: 600, width: 900 });
    await openBrowse(page, {}, { snapshot: agentSnapshot() });

    await expect(page).toHaveScreenshot(['modern', 'agent-mark-narrow.png']);
  });

  test('lists each command with its outcome', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: agentSnapshot() });

    await pushEvent(page, agentCommand(agentLine(1, 'open', { kind: 'done' }, ['left', 'Documents'])));
    await pushEvent(page, agentCommand(agentLine(2, 'run-command', { kind: 'running' }, ['copy'])));
    await pushEvent(page, agentCommand(agentLine(3, 'wait-until', { kind: 'not-reached' })));

    const items = list(page).getByRole('listitem');
    await expect(items).toHaveCount(3);
    await expect(items.nth(0)).toContainText('Opened a folder');
    await expect(items.nth(0)).toContainText('left · Documents');
    await expect(items.nth(0)).toContainText('Done');
    await expect(items.nth(1)).toContainText('Ran a command');
    await expect(items.nth(1)).toContainText('Still running');
    await expect(items.nth(2)).toContainText('Waited');
    await expect(items.nth(2)).toContainText('Not reached in time');
  });

  test("says a refused answer was the user's", async ({ page }) => {
    await openBrowse(page, {}, { snapshot: agentSnapshot() });
    await pushEvent(page, asked(questions.trash));

    await pushEvent(
      page,
      agentCommand(
        agentLine(1, 'answer', { kind: 'refused', reason: { args: {}, key: 'core.error.needs-the-user' } }, ['Trash']),
      ),
    );

    await expect(list(page)).toContainText(
      'Refused: Only you can answer this. The question stays in the window for you.',
    );
    await expect(page.getByRole('dialog', { name: titles.trash })).toBeVisible();
  });

  test('the report says which answer was the agent’s', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: agentSnapshot() });
    await pushEvent(page, operationStarted);

    await pushEvent(page, {
      display: 'strip',
      operation: 3,
      outcome: {
        kind: 'done',
        report: {
          bytesDone: 1000,
          dryRun: false,
          itemsDone: 1,
          lines: [
            {
              kind: 'note',
              text: {
                args: {
                  answer: { kind: 'text', value: 'Replace' },
                  question: { kind: 'text', value: 'notes.txt exists' },
                },
                key: 'core.report.answered-by-agent',
              },
            },
          ],
        },
      },
      summary: {
        args: { count: { kind: 'count', value: 1 }, failed: { kind: 'count', value: 0 } },
        key: 'core.outcome.copy.done',
      },
      type: 'operation-finished',
    });

    const outcome = page.getByRole('status').filter({ hasText: 'Copied 1 item.' });
    await outcome.getByText('Details').click();
    await expect(outcome.getByText('The agent answered “notes.txt exists” with “Replace”.')).toBeVisible();
  });

  test('the list is gone with the session', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: agentListing(everyOutcome) });
    await expect(list(page)).toBeVisible();

    await pushEvent(page, agentDisconnected);

    await expect(list(page)).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'What the agent did' })).toHaveCount(0);
  });

  test('the list with each outcome', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: agentListing(everyOutcome) });

    await expect(list(page).getByRole('listitem')).toHaveCount(4);
    await expect(page).toHaveScreenshot(['modern', 'agent-log.png']);
  });

  test('the list folded to its header', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: agentListing(everyOutcome) });

    await page.getByRole('button', { name: 'What the agent did' }).click();

    await expect(list(page)).toHaveCount(0);
    // The panels grew under the pointer, which now rests on the divider: it is moved away, as a hover is not the subject.
    await page.mouse.move(0, 0);
    await expect(page).toHaveScreenshot(['modern', 'agent-log-folded.png']);
  });

  test('the list says earlier lines are not shown', async ({ page }) => {
    await openBrowse(page, {}, { snapshot: agentListing(everyOutcome, 12) });

    await expect(page.getByText('12 earlier lines are not shown')).toBeVisible();
    await expect(page).toHaveScreenshot(['modern', 'agent-log-dropped.png']);
  });
});
