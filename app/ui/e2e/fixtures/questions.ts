import { expect, type Locator, type Page } from '@playwright/test';

import type { Dictionary, Event, QuestionView, Refusal } from '../../src/ipc/bindings.generated';

import {
  conflictVariants,
  copyQuestion,
  errorQuestion,
  formQuestion,
  permanentQuestion,
  protectedQuestion,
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

const DESTINATION = 'e2e.destination.label';

/** The words of the screens (the core's and the demo's, as their files hold them) and the destination label. */
export const askingDictionary = (): Dictionary => ({
  ...dictionary(),
  [DESTINATION]: 'Destination',
});

const withDestination = (question: QuestionView): QuestionView => ({
  ...question,
  fields: [
    {
      hint: null,
      id: 'destination',
      kind: { kind: 'text', placeholder: null, selection: { end: 0, start: 0 }, value: '/Users/me/Documents' },
      label: { args: {}, key: DESTINATION },
    },
  ],
});

const copied = copyQuestion();
const moveQuestion: QuestionView = withDestination({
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
});

/** Every question the core can ask, each in the states the screenshots show. */
export const questions = {
  conflict: conflictVariants.incomingNewer(),
  conflictDateUnknown: conflictVariants.dateUnknown(),
  conflictEveryAnswer: conflictVariants.everyAnswer(),
  conflictKindDiffers: conflictVariants.kindDiffers(),
  copy: withDestination(copyQuestion()),
  deletePermanent: permanentQuestion(),
  error: errorQuestion(false),
  errorSkipAll: errorQuestion(true),
  form: formQuestion(),
  move: moveQuestion,
  protectedLocked: protectedQuestion('locked'),
  protectedReadOnly: protectedQuestion('read-only'),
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
  conflict: '“notes.txt” already exists',
  copy: 'Copy 2 items?',
  deletePermanent: 'Delete 1 item permanently?',
  error: '“notes.txt” could not be done',
  form: 'Make something',
  move: 'Move 2 items?',
  protected: '“notes.txt” is protected',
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
