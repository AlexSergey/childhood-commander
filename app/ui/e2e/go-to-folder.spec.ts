import { expect, type Locator, type Page, test } from '@playwright/test';

import type { KeyBinding, QuestionView, Refusal, Snapshot } from '../src/ipc/bindings.generated';

import { answering, inSequence, pushEvent, refusing } from './core-mock';
import { browseSnapshot, HOME, panelView, text } from './fixtures/browse';
import { asked, askingDictionary, closed } from './fixtures/questions';
import { argsOf, openBrowse, settled } from './open-browse';

// ⇧⌘G asks the core for Go to folder; the core's question, its refusal and the panel it lists are mocked. The keyboard
// alone drives the dialog.

type Answers = Parameters<typeof openBrowse>[1];

const TITLE = 'Go to folder';

const goToKey: KeyBinding = { chord: { key: 'g', modifiers: ['shift', 'command'] }, command: { kind: 'go-to-folder' } };

const said = (key: string): QuestionView['title'] => ({ args: {}, key });

/** The dialog as the core asks it: the panel's folder proposed, selected whole, the recent folders suggested. */
const goToQuestion = (proposal: string, suggestions: readonly string[] = []): QuestionView => ({
  answers: [
    { key: 'confirm', label: said('core.answer.go.label'), letter: null, tone: 'normal' },
    { key: 'cancel', label: said('core.answer.cancel.label'), letter: null, tone: 'normal' },
  ],
  body: { kind: 'form' },
  cancel: 'button',
  danger: null,
  default: 'confirm',
  fields: [
    {
      hint: null,
      id: 'folder',
      kind: {
        completes: true,
        kind: 'text',
        placeholder: said('core.field.go-to.placeholder'),
        selection: { end: proposal.length, start: 0 },
        suggestions: [...suggestions],
        value: proposal,
      },
      label: said('core.field.go-to.label'),
    },
  ],
  forAll: null,
  id: 1,
  message: null,
  problems: [],
  title: said('core.question.go-to.title'),
});

/** The refusal of a path no disk of the Mac holds, under the field. */
const outside: Refusal = {
  code: 'invalid-fields',
  fields: [{ field: 'folder', text: text('core.field.problem.go-to.outside-zones') }],
  text: text('core.error.invalid-fields'),
};

/** The home folder with ⇧⌘G bound, as both presets bind it. */
const snapshot = (): Snapshot => {
  const shown = browseSnapshot();

  return { ...shown, keymap: [...shown.keymap, goToKey] };
};

const open = async (page: Page, answers: Answers = {}): Promise<void> => {
  await openBrowse(
    page,
    {
      getDictionary: askingDictionary(),
      goToFolder: answering(null, [asked(goToQuestion('~', ['~/Documents', '/Volumes/Stick']))]),
      ...answers,
    },
    { snapshot: snapshot() },
  );
};

/** Presses ⇧⌘G and waits for the dialog. */
const ask = async (page: Page): Promise<Locator> => {
  await page.keyboard.press('Shift+Meta+G');
  const dialog = page.getByRole('dialog', { name: TITLE });

  await expect(dialog).toBeVisible();

  return dialog;
};

test.describe('negative cases', () => {
  test('a refused path stays in the dialog with its problem', async ({ page }) => {
    await open(page, { answerQuestion: refusing(outside) });
    const dialog = await ask(page);
    const folder = dialog.getByRole('textbox', { name: 'Folder' });

    await page.keyboard.type('/etc');
    await page.keyboard.press('Enter');

    await expect(dialog.getByText('No disk of this Mac holds this path.')).toBeVisible();
    await expect(folder).toHaveAttribute('aria-invalid', 'true');
    await expect(folder).toHaveValue('/etc');
    await expect(dialog).toBeVisible();
    expect(await argsOf(page, 'answer_question')).toHaveLength(1);
  });

  test('a completion for another text is dropped', async ({ page }) => {
    const late = {
      common: '~/Do',
      items: ['~/Documents/', '~/Downloads/'],
      question: 1,
      text: '~/D',
      type: 'folder-completions' as const,
    };
    await open(page, { completeFolder: null });
    const dialog = await ask(page);
    const folder = dialog.getByRole('textbox', { name: 'Folder' });
    await page.keyboard.type('~/P');

    // What the core answered to a text typed before.
    await pushEvent(page, late);
    await settled(page);

    await expect(dialog.getByRole('list', { name: 'Folders' })).toHaveCount(0);
    await page.keyboard.press('Tab');
    await expect(folder).toHaveValue('~/P');
  });
});

test.describe('positive cases', () => {
  test('typing lists the folders, Tab completes', async ({ page }) => {
    const folders = {
      common: '~/Do',
      items: ['~/Documents/', '~/Downloads/'],
      question: 1,
      text: '~/D',
      type: 'folder-completions' as const,
    };
    const narrowed = { ...folders, common: '~/Documents/', items: ['~/Documents/'], text: '~/Do' };
    // The core is asked for each text: the proposal `~`, then `~/`, `~/D` and, after Tab, `~/Do`, which it answers.
    await open(page, {
      completeFolder: inSequence(
        answering(null, []),
        answering(null, []),
        answering(null, [folders]),
        answering(null, [narrowed]),
      ),
    });
    const dialog = await ask(page);
    const folder = dialog.getByRole('textbox', { name: 'Folder' });

    await page.keyboard.type('~/D');

    const list = dialog.getByRole('list', { name: 'Folders' });
    await expect(list.getByRole('button')).toHaveText(['~/Documents/', '~/Downloads/']);
    await expect(dialog).toHaveScreenshot(['modern', 'go-to-folder-completions.png']);

    await page.keyboard.press('Tab');

    await expect(folder).toHaveValue('~/Do');
    await expect(folder).toBeFocused();
    expect(await argsOf(page, 'complete_folder')).toEqual([
      { question: 1, text: '~' },
      { question: 1, text: '~/' },
      { question: 1, text: '~/D' },
      { question: 1, text: '~/Do' },
    ]);

    await expect(list.getByRole('button')).toHaveText(['~/Documents/']);
    await list.getByRole('button', { name: '~/Documents/' }).click();

    await expect(folder).toHaveValue('~/Documents/');
  });

  test('⇧⌘G asks, Enter sends the typed path', async ({ page }) => {
    const documents = {
      panel: 'left' as const,
      type: 'panel-changed' as const,
      view: panelView({ entries: [], segments: [...HOME, 'Documents'] }),
    };
    await open(page, { answerQuestion: answering(null, [closed(1), documents]) });
    const dialog = await ask(page);
    const folder = dialog.getByRole('textbox', { name: 'Folder' });

    expect(await argsOf(page, 'go_to_folder')).toEqual([{ panel: 'left' }]);
    await expect(folder).toHaveValue('~');
    expect(await folder.evaluate((field: HTMLInputElement) => [field.selectionStart, field.selectionEnd])).toEqual([
      0, 1,
    ]);
    await expect(dialog.getByRole('list', { name: 'Recent' }).getByRole('button')).toHaveText([
      '~/Documents',
      '/Volumes/Stick',
    ]);
    await expect(dialog).toHaveScreenshot(['modern', 'go-to-folder.png']);

    await page.keyboard.type('~/Documents');
    await page.keyboard.press('Enter');

    await expect(dialog).toHaveCount(0);
    expect(await argsOf(page, 'answer_question')).toMatchObject([
      { answer: 'confirm', values: [{ field: 'folder', value: { kind: 'text', value: '~/Documents' } }] },
    ]);
    await expect(page.getByRole('region', { name: 'Left panel' })).toContainText('Documents');
  });
});
