import { expect, type Locator, type Page } from '@playwright/test';

import type { Dictionary, Event, QuestionView, Refusal } from '../../src/ipc/bindings.generated';

import {
  compareQuestion,
  conflictVariants,
  copyQuestion,
  copyRefusedQuestion,
  errorQuestion,
  formQuestion,
  maskQuestion,
  nameQuestion,
  noTrashQuestion,
  permanentQuestion,
  programQuestion,
  protectedQuestion,
  quitQuestion,
  saveQuestion,
  trashQuestion,
} from '../../src/test/questions';
import { pushEvent } from '../core-mock';
import { openBrowse } from '../open-browse';
import { dictionary } from './browse';

/** `question-asked` with the view. */
export const asked = (question: QuestionView): Event => ({ question, type: 'question-asked' });

/** `question-closed` of an id. */
export const closed = (id: number): Event => ({ question: id, type: 'question-closed' });

const MANY = 42;
const names = (count: number): readonly string[] =>
  Array.from({ length: count }, (_, index) => `item-${index + 1}.txt`);

/** The words of the screens: the core's and the demo's, as their files hold them. */
export const askingDictionary = (): Dictionary => dictionary();

const copied = copyQuestion();
const moveQuestion: QuestionView = {
  ...copied,
  answers: copied.answers.map((answer) =>
    answer.key === 'confirm'
      ? {
          ...answer,
          label: { args: {}, key: 'core.answer.move.label' },
          letter: { args: {}, key: 'core.answer.move.key' },
        }
      : answer,
  ),
  body: copied.body.kind === 'transfer' ? { ...copied.body, transfer: 'move' } : copied.body,
  title: { args: { count: { kind: 'count', value: 2 } }, key: 'core.question.move.title' },
};

/** Every question the core can ask, each in the states the screenshots show. */
export const questions = {
  comparePanels: compareQuestion(),
  conflict: conflictVariants.incomingNewer(),
  conflictDateUnknown: conflictVariants.dateUnknown(),
  conflictEveryAnswer: conflictVariants.everyAnswer(),
  conflictKindDiffers: conflictVariants.kindDiffers(),
  copy: copyQuestion(),
  copyRefused: copyRefusedQuestion(12),
  deletePermanent: permanentQuestion(),
  error: errorQuestion(false),
  errorSkipAll: errorQuestion(true),
  form: formQuestion(),
  move: moveQuestion,
  nameNewFolder: nameQuestion('new-folder'),
  nameRename: nameQuestion('rename'),
  noTrash: noTrashQuestion(['Photos', 'notes.txt'], 'The disk has no Trash.'),
  program: programQuestion(),
  protectedLocked: protectedQuestion('locked'),
  protectedReadOnly: protectedQuestion('read-only'),
  quit: quitQuestion(),
  saveSelection: saveQuestion(),
  selectByMask: maskQuestion('add', '*.txt'),
  selectByMaskRecent: maskQuestion('add', '*.txt', 1, ['*.md', '*.jpg']),
  trash: trashQuestion(['Photos', 'notes.txt']),
  trashMany: trashQuestion(names(MANY)),
} as const satisfies Record<string, QuestionView>;

/** The refusal of a form's answer: `invalid-fields` with `core.field.problem.taken` under `name`. */
export const nameTaken: Refusal = {
  code: 'invalid-fields',
  fields: [
    { field: 'name', text: { args: { name: { kind: 'text', value: 'Photos' } }, key: 'core.field.problem.taken' } },
  ],
  text: { args: {}, key: 'core.error.invalid-fields' },
};

/** The dialog titles of the questions above, as the dictionaries word them. */
export const titles = {
  comparePanels: 'Compare the panels',
  conflict: '“notes.txt” already exists',
  copy: 'Copy 2 items?',
  deletePermanent: 'Delete 1 item permanently?',
  error: '“notes.txt” could not be done',
  form: 'Make something',
  move: 'Move 2 items?',
  nameNewFolder: 'New folder',
  nameRename: 'Rename',
  noTrash: 'The Trash cannot take 2 items',
  program: 'Run “Write args”?',
  protectedLocked: '“notes.txt” is locked. Replace it anyway?',
  protectedReadOnly: '“notes.txt” is read-only. Replace it anyway?',
  quit: 'Quit Childhood Commander?',
  saveSelection: 'Save the selection',
  selectByMask: 'Select by mask',
  trash: 'Move 2 items to the Trash?',
  trashMany: 'Move 42 items to the Trash?',
} as const;

type Answers = Parameters<typeof openBrowse>[1];

/** Opens the app on the mocked core, has the core ask `question` and waits for the dialog named `name`. */
export const openAsking = async (
  page: Page,
  question: QuestionView,
  name: string,
  answers: Answers = {},
): Promise<Locator> => {
  await openBrowse(page, { getDictionary: askingDictionary(), ...answers });
  await pushEvent(page, asked(question));
  const dialog = page.getByRole(question.danger === null ? 'dialog' : 'alertdialog', { name });

  await expect(dialog).toBeVisible();

  return dialog;
};
