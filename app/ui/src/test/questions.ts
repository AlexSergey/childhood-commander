import type {
  Answer,
  AnswerKey,
  Dictionary,
  ForAll,
  ItemFacts,
  Newer,
  QuestionView,
  Text,
  TextArg,
  Why,
} from '../ipc/bindings.generated';

import demoLocale from '../../../../modules/demo/locales/en.json' with { type: 'json' };

// The unit tests' questions, shaped as the core's builders make them: the size in `message`, "and N more" in `more`,
// a protected item's reason in `message`, a text field's range in `selection`. Each has `id` 1 unless given.

const FIRST_NAMES = 10;

// The demo's form words come from the module's own locale file, the one place that holds them.
const demoWords: Dictionary = Object.fromEntries(
  Object.entries(demoLocale as Dictionary).filter(([key]) => key.startsWith('demo.ask.')),
);

const said = (key: string, args: Readonly<Record<string, TextArg>> = {}): Text => ({ args: { ...args }, key });

const cancel: Answer = { key: 'cancel', label: said('core.answer.cancel.label'), letter: null, tone: 'normal' };

const WRITES_OVER: readonly AnswerKey[] = ['replace', 'replace-if-older', 'replace-if-size-differs', 'resume'];

// The run questions' answers: each with its label and letter, a danger when it writes over an item, then Cancel.
const runAnswers = (keys: readonly AnswerKey[]): Answer[] => [
  ...keys.map((key): Answer => ({
    key,
    label: said(`core.answer.${key}.label`),
    letter: said(`core.answer.${key}.key`),
    tone: WRITES_OVER.includes(key) ? 'danger' : 'normal',
  })),
  cancel,
];

const runForAll: ForAll = { label: said('core.question.for-all.label'), letter: said('core.question.for-all.key') };

// The first names and "and {count} more" for the rest.
const firstNames = (names: readonly string[]): { readonly more: null | Text; readonly names: string[] } => {
  const left = names.length - FIRST_NAMES;

  return {
    more: left > 0 ? said('core.question.more-names', { count: { kind: 'count', value: left } }) : null,
    names: names.slice(0, FIRST_NAMES),
  };
};

const count = (names: readonly string[]): Readonly<Record<string, TextArg>> => ({
  count: { kind: 'count', value: names.length },
});

/** The total size of every fixture's items. */
export const QUESTION_SIZE = 2_048_000;

const sizeLine = said('core.question.size', { size: { kind: 'size', value: QUESTION_SIZE } });

const base = {
  danger: null,
  fields: [],
  forAll: null,
  message: null,
  problems: [],
} as const satisfies Partial<QuestionView>;

/** Move the items to the Trash: the default is to move. */
export const trashQuestion = (names: readonly string[], id = 1): QuestionView => ({
  ...base,
  answers: [
    { key: 'confirm', label: said('core.answer.trash.label'), letter: said('core.answer.trash.key'), tone: 'normal' },
    cancel,
  ],
  body: { kind: 'delete', mode: 'trash', size: QUESTION_SIZE, ...firstNames(names), count: names.length },
  default: 'confirm',
  id,
  message: sizeLine,
  title: said('core.question.trash.title', count(names)),
});

/** Delete one item permanently: Cancel is the default and the danger is said in words. */
export const permanentQuestion = (id = 1): QuestionView => {
  const names = ['report.pdf'];

  return {
    ...base,
    answers: [
      {
        key: 'confirm',
        label: said('core.answer.delete.label'),
        letter: said('core.answer.delete.key'),
        tone: 'danger',
      },
      cancel,
    ],
    body: { count: 1, kind: 'delete', mode: 'permanent', more: null, names, size: QUESTION_SIZE },
    danger: said('core.question.delete.danger'),
    default: 'cancel',
    id,
    message: sizeLine,
    title: said('core.question.delete.title', count(names)),
  };
};

/** Copy two items. */
export const copyQuestion = (id = 1): QuestionView => {
  const names = ['notes.txt', 'photo.png'];

  return {
    ...base,
    answers: [
      { key: 'confirm', label: said('core.answer.copy.label'), letter: said('core.answer.copy.key'), tone: 'normal' },
      cancel,
    ],
    body: { count: 2, kind: 'transfer', more: null, names, size: QUESTION_SIZE, transfer: 'copy' },
    default: 'confirm',
    id,
    message: sizeLine,
    title: said('core.question.copy.title', count(names)),
  };
};

type ConflictOver = {
  readonly answers?: readonly AnswerKey[];
  readonly existing?: Partial<ItemFacts>;
  readonly incoming?: Partial<ItemFacts>;
  readonly newer?: Newer | null;
};

/** Two files named `notes.txt`, the incoming one newer and larger, with the "for all" box. */
export const conflictQuestion = (over: ConflictOver = {}, id = 1): QuestionView => {
  const existing: ItemFacts = { kind: 'file', modified: 86_400, name: 'notes.txt', size: 120, ...over.existing };
  const incoming: ItemFacts = { kind: 'file', modified: 172_800, name: 'notes.txt', size: 4096, ...over.incoming };

  return {
    ...base,
    answers: runAnswers(
      over.answers ?? [
        'replace',
        'keep-both',
        'rename-existing',
        'replace-if-older',
        'replace-if-size-differs',
        'skip',
      ],
    ),
    body: { existing, incoming, kind: 'conflict', newer: over.newer === undefined ? 'incoming' : over.newer },
    default: 'skip',
    forAll: runForAll,
    id,
    title: said('core.question.conflict.title', { name: { kind: 'text', value: existing.name } }),
  };
};

/** The conflicts the dialog's tests draw: the core decides which answers and which item is newer, the UI renders. */
export const conflictVariants = {
  dateUnknown: (): QuestionView =>
    conflictQuestion({ existing: { modified: null, size: null }, incoming: { modified: null }, newer: null }),
  everyAnswer: (): QuestionView =>
    conflictQuestion({
      answers: [
        'replace',
        'keep-both',
        'rename-existing',
        'replace-if-older',
        'replace-if-size-differs',
        'resume',
        'skip',
      ],
    }),
  incomingNewer: (): QuestionView => conflictQuestion({ newer: 'incoming' }),
  kindDiffers: (): QuestionView =>
    conflictQuestion({
      answers: ['keep-both', 'rename-existing', 'skip'],
      existing: { kind: 'folder', size: null },
      newer: null,
    }),
} as const;

/** A failed item: Retry, Skip, Skip all when `forAll`, Cancel; the default Retry; never the "for all" box. */
export const errorQuestion = (forAll: boolean, id = 1): QuestionView => ({
  ...base,
  answers: runAnswers(forAll ? ['retry', 'skip', 'skip-all'] : ['retry', 'skip']),
  body: { item: '/Users/me/notes.txt', kind: 'error', reason: said('core.source.permission-denied') },
  default: 'retry',
  id,
  title: said('core.question.error.title', { name: { kind: 'text', value: 'notes.txt' } }),
});

/** A protected item: Replace unless another user's, Skip, Cancel; the default Skip; the reason in the message. */
export const protectedQuestion = (why: Why, id = 1): QuestionView => ({
  ...base,
  answers: runAnswers(why === 'not-owner' ? ['skip'] : ['replace', 'skip']),
  body: { item: '/Users/me/notes.txt', kind: 'protected', why },
  default: 'skip',
  forAll: runForAll,
  id,
  message: said(`core.question.protected.why.${why}`),
  title: said('core.question.protected.title', { name: { kind: 'text', value: 'notes.txt' } }),
});

/** The demo's form: a new name (all of it selected), a kind, a password and a check box. */
export const formQuestion = (id = 1): QuestionView => ({
  ...base,
  answers: [{ key: 'confirm', label: said('demo.ask.confirm'), letter: null, tone: 'normal' }, cancel],
  body: { kind: 'form' },
  default: 'confirm',
  fields: [
    {
      hint: null,
      id: 'name',
      kind: { kind: 'text', placeholder: null, selection: { end: 0, start: 0 }, value: '' },
      label: said('demo.ask.name.label'),
    },
    {
      hint: null,
      id: 'kind',
      kind: {
        kind: 'choice',
        options: [
          { label: said('demo.ask.kind.folder'), value: 'folder' },
          { label: said('demo.ask.kind.file'), value: 'file' },
        ],
        selected: 'folder',
      },
      label: said('demo.ask.kind.label'),
    },
    { hint: null, id: 'password', kind: { kind: 'secret' }, label: said('demo.ask.password.label') },
    { hint: null, id: 'open', kind: { kind: 'check', on: false }, label: said('demo.ask.open.label') },
  ],
  id,
  title: said('demo.ask.title'),
});

/** The words of the questions' texts, as the core's dictionary and the demo's file hold them. */
export const questionDictionary: Dictionary = {
  ...demoWords,
  'core.answer.cancel.label': 'Cancel',
  'core.answer.copy.key': 'C',
  'core.answer.copy.label': 'Copy',
  'core.answer.delete.key': 'D',
  'core.answer.delete.label': 'Delete',
  'core.answer.keep-both.key': 'K',
  'core.answer.keep-both.label': 'Keep both',
  'core.answer.rename-existing.key': 'E',
  'core.answer.rename-existing.label': 'Rename the existing',
  'core.answer.replace-if-older.key': 'O',
  'core.answer.replace-if-older.label': 'Replace if older',
  'core.answer.replace-if-size-differs.key': 'Z',
  'core.answer.replace-if-size-differs.label': 'Replace if the size differs',
  'core.answer.replace.key': 'R',
  'core.answer.replace.label': 'Replace',
  'core.answer.resume.key': 'U',
  'core.answer.resume.label': 'Resume',
  'core.answer.retry.key': 'R',
  'core.answer.retry.label': 'Retry',
  'core.answer.skip-all.key': 'A',
  'core.answer.skip-all.label': 'Skip all',
  'core.answer.skip.key': 'S',
  'core.answer.skip.label': 'Skip',
  'core.answer.trash.key': 'T',
  'core.answer.trash.label': 'Move to the Trash',
  'core.question.conflict.title': '“{name}” already exists',
  'core.question.copy.title.one': 'Copy {count} item?',
  'core.question.copy.title.other': 'Copy {count} items?',
  'core.question.delete.danger': 'This cannot be undone.',
  'core.question.delete.title.one': 'Delete {count} item permanently?',
  'core.question.delete.title.other': 'Delete {count} items permanently?',
  'core.question.error.title': '“{name}” could not be done',
  'core.question.for-all.key': 'A',
  'core.question.for-all.label': 'Do the same for the remaining items',
  'core.question.more-names': 'and {count} more',
  'core.question.protected.title': '“{name}” is protected',
  'core.question.protected.why.locked': 'It is locked.',
  'core.question.protected.why.not-owner': 'It belongs to another user.',
  'core.question.protected.why.read-only': 'It is read-only.',
  'core.question.size': '{size} in all',
  'core.question.trash.title.one': 'Move {count} item to the Trash?',
  'core.question.trash.title.other': 'Move {count} items to the Trash?',
  'core.source.permission-denied': 'You may not open that folder.',
  'ui.question.date-unknown': 'Date unknown',
  'ui.question.existing': 'Existing',
  'ui.question.incoming': 'Incoming',
  'ui.question.newer': 'Newer',
  'ui.question.size-unknown': 'Size unknown',
};
