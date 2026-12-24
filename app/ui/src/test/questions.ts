import type {
  Answer,
  AnswerKey,
  Dictionary,
  FieldView,
  ForAll,
  ItemFacts,
  MaskMode,
  Newer,
  QuestionView,
  RefusedView,
  Text,
  TextArg,
  TextRange,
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
  cancel: 'button',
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
  body: { kind: 'delete', mode: 'trash', notes: [], size: QUESTION_SIZE, ...firstNames(names), count: names.length },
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
    body: { count: 1, kind: 'delete', mode: 'permanent', more: null, names, notes: [], size: QUESTION_SIZE },
    danger: said('core.question.delete.danger'),
    default: 'cancel',
    id,
    message: sizeLine,
    title: said('core.question.delete.title', count(names)),
  };
};

/** Delete one of two entries that may be one file, with its note. */
export const oneFileQuestion = (id = 1): QuestionView => {
  const view = permanentQuestion(id);
  const value = (name: string): { readonly kind: 'text'; readonly value: string } => ({ kind: 'text', value: name });
  const note = said('core.question.one-file', { name: value('a.jpg'), other: value('A.JPG'), zone: value('My phone') });

  return view.body.kind === 'delete' ? { ...view, body: { ...view.body, names: ['a.jpg'], notes: [note] } } : view;
};

/** Where the transfer fixtures copy to. */
const DESTINATION = '/Users/me/Documents';

// The transfer dialog's two fields, as `transfer_fields` words them: the destination (the caret at the end) and
// "Verify" (off).
const transferFields: readonly FieldView[] = [
  {
    hint: null,
    id: 'destination',
    kind: {
      completes: false,
      kind: 'text',
      placeholder: null,
      selection: { end: DESTINATION.length, start: DESTINATION.length },
      suggestions: [],
      value: DESTINATION,
    },
    label: said('core.field.destination.label'),
  },
  { hint: null, id: 'verify', kind: { kind: 'check', on: false }, label: said('core.field.verify.label') },
];

/** Copy two items, with the two fields. */
export const copyQuestion = (id = 1): QuestionView => {
  const names = ['notes.txt', 'photo.png'];

  return {
    ...base,
    answers: [
      { key: 'confirm', label: said('core.answer.copy.label'), letter: said('core.answer.copy.key'), tone: 'normal' },
      cancel,
    ],
    body: {
      count: 2,
      kind: 'transfer',
      more: null,
      moreRefused: null,
      names,
      notes: [],
      refused: [],
      size: QUESTION_SIZE,
      transfer: 'copy',
    },
    default: 'confirm',
    fields: [...transferFields],
    id,
    message: sizeLine,
    title: said('core.question.copy.title', count(names)),
  };
};

/** Bytes the refused copy needs and finds free. */
const NEEDED = 4_000_000;
const FREE = 1_000_000;

/** The copy with `refused` items the destination cannot take (the first `FIRST_NAMES` listed, "and N more" for the
 * rest) and both notes: three items already there, and the space. */
export const copyRefusedQuestion = (refused = 2, id = 1): QuestionView => {
  const copied = copyQuestion(id);
  const every = Array.from({ length: refused }, (_, index): RefusedView => ({
    name: `refused-${index + 1}.txt`,
    reason: said('core.field.problem.too-long'),
  }));
  const left = refused - FIRST_NAMES;
  const notes = [
    said('core.question.transfer.conflicts', { count: { kind: 'count', value: 3 } }),
    said('core.question.transfer.space', {
      free: { kind: 'size', value: FREE },
      needed: { kind: 'size', value: NEEDED },
    }),
  ];

  return {
    ...copied,
    body:
      copied.body.kind === 'transfer'
        ? {
            ...copied.body,
            moreRefused:
              left > 0 ? said('core.question.transfer.more-refused', { count: { kind: 'count', value: left } }) : null,
            notes,
            refused: every.slice(0, FIRST_NAMES),
          }
        : copied.body,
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

// A locked or read-only item's answers: "Yes, replace" (a danger), "No" (Skip), then Cancel, drawn as no button.
const yesOrNo: Answer[] = [
  {
    key: 'replace',
    label: said('core.question.protected.yes.label'),
    letter: said('core.question.protected.yes.key'),
    tone: 'danger',
  },
  {
    key: 'skip',
    label: said('core.question.protected.no.label'),
    letter: said('core.question.protected.no.key'),
    tone: 'normal',
  },
  cancel,
];

/** A protected item: a locked or read-only one "Yes, replace" and "No" with Cancel close-only, another user's Skip and
 * a Cancel button; the default Skip; the reason in the message. */
export const protectedQuestion = (why: Why, id = 1): QuestionView => ({
  ...base,
  answers: why === 'not-owner' ? runAnswers(['skip']) : yesOrNo,
  body: { item: '/Users/me/notes.txt', kind: 'protected', why },
  cancel: why === 'not-owner' ? 'button' : 'close-only',
  default: 'skip',
  forAll: runForAll,
  id,
  message: said(`core.question.protected.${why}.message`),
  title: said(`core.question.protected.${why}.title`, { name: { kind: 'text', value: 'notes.txt' } }),
});

/** The Trash cannot take the items: a permanent delete's names, `detail` as the message, the danger said, the default
 * Cancel. */
export const noTrashQuestion = (names: readonly string[], detail: string, id = 1): QuestionView => ({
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
  body: {
    kind: 'delete',
    mode: 'permanent',
    notes: [],
    size: QUESTION_SIZE,
    ...firstNames(names),
    count: names.length,
  },
  danger: said('core.question.no-trash.danger'),
  default: 'cancel',
  id,
  message: said('core.question.no-trash.message', { detail: { kind: 'text', value: detail } }),
  title: said('core.question.no-trash.title', count(names)),
});

/** What a name question is for, as the core's `NamePurpose`. */
type NamePurpose = 'copy-as' | 'new-file' | 'new-folder' | 'rename';

// Each purpose's title, its confirm's word and the name proposed: a new item's start name selected whole, an existing
// file's name selected up to its extension.
const NAMED: Readonly<
  Record<NamePurpose, { readonly answer: string; readonly selection: TextRange; readonly value: string }>
> = {
  'copy-as': { answer: 'copy', selection: { end: 5, start: 0 }, value: 'notes.txt' },
  'new-file': { answer: 'create', selection: { end: 8, start: 0 }, value: 'New file' },
  'new-folder': { answer: 'create', selection: { end: 10, start: 0 }, value: 'New folder' },
  rename: { answer: 'rename', selection: { end: 5, start: 0 }, value: 'notes.txt' },
};

/** The executor's name question: one `name` field with the proposed name, Confirm by the purpose's word, Cancel. */
export const nameQuestion = (purpose: NamePurpose, id = 1): QuestionView => {
  const { answer, selection, value } = NAMED[purpose];

  return {
    ...base,
    answers: [
      {
        key: 'confirm',
        label: said(`core.answer.${answer}.label`),
        letter: said(`core.answer.${answer}.key`),
        tone: 'normal',
      },
      cancel,
    ],
    body: { kind: 'form' },
    default: 'confirm',
    fields: [
      {
        hint: null,
        id: 'name',
        kind: { completes: false, kind: 'text', placeholder: null, selection, suggestions: [], value },
        label: said('core.field.name.label'),
      },
    ],
    id,
    title: said(`core.question.name.${purpose}.title`),
  };
};

/** A copy under a new name on a phone that loses the date, which is said above the field. */
export const notedNameQuestion = (id = 1): QuestionView => ({
  ...nameQuestion('copy-as', id),
  body: {
    kind: 'notes',
    notes: [said('core.question.transfer.no-dates', { zone: { kind: 'text', value: 'My phone' } })],
  },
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
      kind: {
        completes: false,
        kind: 'text',
        placeholder: null,
        selection: { end: 0, start: 0 },
        suggestions: [],
        value: '',
      },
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

// Each mode's title and Confirm word, as `mask_question` words them.
const MASKED: Readonly<Record<MaskMode, { readonly answer: string; readonly title: string }>> = {
  add: { answer: 'select', title: 'select-by-mask' },
  remove: { answer: 'unselect', title: 'unselect-by-mask' },
};

/**
 * The mask dialog: the `mask` field with the proposal selected whole and the remembered masks as suggestions, then the
 * `folders` check box (off); Confirm by the mode's word (no letter), Cancel.
 */
export const maskQuestion = (
  mode: MaskMode,
  proposal: string,
  id = 1,
  suggestions: readonly string[] = [],
): QuestionView => {
  const { answer, title } = MASKED[mode];

  return {
    ...base,
    answers: [{ key: 'confirm', label: said(`core.answer.${answer}.label`), letter: null, tone: 'normal' }, cancel],
    body: { kind: 'form' },
    default: 'confirm',
    fields: [
      {
        hint: said('core.field.mask.hint'),
        id: 'mask',
        kind: {
          completes: false,
          kind: 'text',
          placeholder: null,
          selection: { end: proposal.length, start: 0 },
          suggestions: [...suggestions],
          value: proposal,
        },
        label: said('core.field.mask.label'),
      },
      { hint: null, id: 'folders', kind: { kind: 'check', on: false }, label: said('core.field.mask-folders.label') },
    ],
    id,
    title: said(`core.question.${title}.title`),
  };
};

/** Go to folder: the `folder` field that completes, the recent folders suggested; Go, Cancel. */
export const goToQuestion = (proposal: string, id = 1, suggestions: readonly string[] = []): QuestionView => ({
  ...base,
  answers: [{ key: 'confirm', label: said('core.answer.go.label'), letter: null, tone: 'normal' }, cancel],
  body: { kind: 'form' },
  default: 'confirm',
  fields: [
    {
      hint: null,
      id: 'folder',
      kind: {
        completes: true,
        kind: 'text',
        placeholder: null,
        selection: { end: proposal.length, start: 0 },
        suggestions: [...suggestions],
        value: proposal,
      },
      label: said('core.field.go-to.label'),
    },
  ],
  id,
  title: said('core.question.go-to.title'),
});

const compareCheck = (id: string, label: string, on: boolean): FieldView => ({
  hint: null,
  id,
  kind: { kind: 'check', on },
  label: said(label),
});

/**
 * The compare form, as `compare_question(default)` gives it: the choice `differ` on "the newer file", the check boxes
 * `folders` (off) and `ignore-case` (on); Compare (no letter), Cancel.
 */
export const compareQuestion = (id = 1): QuestionView => ({
  ...base,
  answers: [{ key: 'confirm', label: said('core.answer.compare.label'), letter: null, tone: 'normal' }, cancel],
  body: { kind: 'form' },
  default: 'confirm',
  fields: [
    {
      hint: null,
      id: 'differ',
      kind: {
        kind: 'choice',
        options: ['none', 'size', 'date', 'newer'].map((value) => ({
          label: said(`core.field.differ.option.${value}`),
          value,
        })),
        selected: 'newer',
      },
      label: said('core.field.differ.label'),
    },
    compareCheck('folders', 'core.field.folders-too.label', false),
    compareCheck('ignore-case', 'core.field.ignore-case.label', true),
  ],
  id,
  title: said('core.question.compare.title'),
});

/**
 * The save form, as `save_question()` gives it: the text field `file` (`selection.txt`, its stem selected) and the
 * choice `form` (`names` selected, or `paths`); Save (no letter, the default), Cancel.
 */
export const saveQuestion = (id = 1): QuestionView => ({
  ...base,
  answers: [{ key: 'confirm', label: said('core.answer.save.label'), letter: null, tone: 'normal' }, cancel],
  body: { kind: 'form' },
  default: 'confirm',
  fields: [
    {
      hint: null,
      id: 'file',
      kind: {
        completes: false,
        kind: 'text',
        placeholder: null,
        selection: { end: 9, start: 0 },
        suggestions: [],
        value: 'selection.txt',
      },
      label: said('core.field.file.label'),
    },
    {
      hint: null,
      id: 'form',
      kind: {
        kind: 'choice',
        options: ['names', 'paths'].map((value) => ({ label: said(`core.field.list-form.option.${value}`), value })),
        selected: 'names',
      },
      label: said('core.field.list-form.label'),
    },
  ],
  id,
  title: said('core.question.save-selection.title'),
});

/** "Quit Childhood Commander?": a form without fields, Quit with its letter (the default) and Cancel. */
export const quitQuestion = (id = 1): QuestionView => ({
  ...base,
  answers: [
    { key: 'confirm', label: said('core.answer.quit.label'), letter: said('core.answer.quit.key'), tone: 'normal' },
    cancel,
  ],
  body: { kind: 'form' },
  default: 'confirm',
  id,
  title: said('core.question.quit.title'),
});

/** The program question of the user command "Write args": the program, three arguments (one with a line break) and
 * the folder; Cancel is the default and Run is dangerous. */
export const programQuestion = (id = 1): QuestionView => ({
  ...base,
  answers: [
    { key: 'confirm', label: said('core.answer.run.label'), letter: said('core.answer.run.key'), tone: 'danger' },
    cancel,
  ],
  body: {
    args: ['-n', '/Users/me/a b "c"\nd.txt', '', 'Hello'],
    folder: '/Users/me',
    kind: 'program',
    name: 'Write args',
    note: said('core.question.program.note'),
    program: '/Users/me/bin/write-args.sh',
  },
  default: 'cancel',
  id,
  title: said('core.question.program.title', { name: { kind: 'text', value: 'Write args' } }),
});

/** Whether another program is to open `address`; `host` is the ASCII form of one that is not ASCII. */
export const addressQuestion = (address: string, host: null | string = null, id = 1): QuestionView => ({
  ...base,
  answers: [{ key: 'confirm', label: said('core.question.open-address.open'), letter: null, tone: 'normal' }, cancel],
  body: { by: address.startsWith('mailto:') ? 'mail' : 'browser', kind: 'address' },
  danger: host === null ? null : said('core.question.open-address.host', { host: { kind: 'text', value: host } }),
  default: 'cancel',
  id,
  message: said('core.question.open-address.text', { address: { kind: 'text', value: address } }),
  title: said(
    address.startsWith('mailto:') ? 'core.question.open-address.mail-title' : 'core.question.open-address.title',
  ),
});

/** The words of the questions' texts, as the core's dictionary and the demo's file hold them. */
export const questionDictionary: Dictionary = {
  ...demoWords,
  'core.answer.cancel.label': 'Cancel',
  'core.answer.compare.label': 'Compare',
  'core.answer.copy.key': 'C',
  'core.answer.copy.label': 'Copy',
  'core.answer.delete.key': 'D',
  'core.answer.delete.label': 'Delete',
  'core.answer.go.label': 'Go',
  'core.answer.keep-both.key': 'K',
  'core.answer.keep-both.label': 'Keep both',
  'core.answer.quit.key': 'Q',
  'core.answer.quit.label': 'Quit',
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
  'core.answer.run.key': 'R',
  'core.answer.run.label': 'Run',
  'core.answer.save.label': 'Save',
  'core.answer.select.label': 'Select',
  'core.answer.skip-all.key': 'A',
  'core.answer.skip-all.label': 'Skip all',
  'core.answer.skip.key': 'S',
  'core.answer.skip.label': 'Skip',
  'core.answer.trash.key': 'T',
  'core.answer.trash.label': 'Move to the Trash',
  'core.answer.unselect.label': 'Unselect',
  'core.field.destination.label': 'To',
  'core.field.differ.label': 'Also select',
  'core.field.differ.option.date': 'Files of another date',
  'core.field.differ.option.newer': 'The newer file',
  'core.field.differ.option.none': 'Nothing more',
  'core.field.differ.option.size': 'Files of another size',
  'core.field.file.label': 'File',
  'core.field.folders-too.label': 'Folders too',
  'core.field.go-to.label': 'Folder',
  'core.field.ignore-case.label': 'Ignore case',
  'core.field.list-form.label': 'Write',
  'core.field.list-form.option.names': 'Names',
  'core.field.list-form.option.paths': 'Full paths',
  'core.field.mask-folders.label': 'Folders too',
  'core.field.mask.hint':
    'Masks such as *.txt; separate them with “;”, exclude with “|”, end one with “/” for folders.',
  'core.field.mask.label': 'Mask',
  'core.field.problem.too-long': 'The name is too long.',
  'core.field.verify.label': 'Verify each file after copying',
  'core.panel.compared.none': 'Nothing differs from the other panel',
  'core.panel.compared.one': '{count} entry differs from the other panel',
  'core.panel.compared.other': '{count} entries differ from the other panel',
  'core.panel.mask.matched.one': '“{mask}” matches {count} entry, {selected} selected',
  'core.panel.mask.matched.other': '“{mask}” matches {count} entries, {selected} selected',
  'core.panel.mask.none': 'Nothing matches “{mask}”, {selected} selected',
  'core.panel.save.unlistable':
    'A selected name holds a line break or is not plain text, so the list cannot be written. Nothing was saved.',
  'core.question.compare.title': 'Compare the panels',
  'core.question.conflict.title': '“{name}” already exists',
  'core.question.copy.title.one': 'Copy {count} item?',
  'core.question.copy.title.other': 'Copy {count} items?',
  'core.question.delete.danger': 'This cannot be undone.',
  'core.question.delete.title.one': 'Delete {count} item permanently?',
  'core.question.delete.title.other': 'Delete {count} items permanently?',
  'core.question.error.title': '“{name}” could not be done',
  'core.question.for-all.key': 'A',
  'core.question.for-all.label': 'Do the same for the remaining items',
  'core.question.go-to.title': 'Go to folder',
  'core.question.more-names': 'and {count} more',
  'core.question.one-file': '“{name}” and “{other}” may be one file on {zone}: deleting or moving one may take both.',
  'core.question.open-address.host': 'In ASCII letters it goes to: {host}',
  'core.question.open-address.mail-title': 'Write a mail?',
  'core.question.open-address.open': 'Open',
  'core.question.open-address.text': '{address}',
  'core.question.open-address.title': 'Open in your browser?',
  'core.question.program.note':
    'The app cannot see what the program changes. It asks again whenever the command changes.',
  'core.question.program.title': 'Run “{name}”?',
  'core.question.protected.locked.message':
    'The item is locked against changes. Replacing it removes the old item with its lock.',
  'core.question.protected.locked.title': '“{name}” is locked. Replace it anyway?',
  'core.question.protected.no.key': 'N',
  'core.question.protected.no.label': 'No',
  'core.question.protected.not-owner.message': "Another user's item is never changed; it can only be skipped.",
  'core.question.protected.not-owner.title': '“{name}” belongs to another user',
  'core.question.protected.read-only.message': 'The item is read-only. Replacing it removes the old read-only item.',
  'core.question.protected.read-only.title': '“{name}” is read-only. Replace it anyway?',
  'core.question.protected.yes.key': 'Y',
  'core.question.protected.yes.label': 'Yes, replace',
  'core.question.quit.title': 'Quit Childhood Commander?',
  'core.question.save-selection.title': 'Save the selection',
  'core.question.select-by-mask.title': 'Select by mask',
  'core.question.size': '{size} in all',
  'core.question.transfer.conflicts.one': '{count} item already exists there; you will be asked about it',
  'core.question.transfer.conflicts.other': '{count} items already exist there; you will be asked about each',
  'core.question.transfer.more-refused': 'and {count} more that cannot be written there',
  'core.question.transfer.no-dates': '{zone} keeps the name and the content of files, not their dates or other marks.',
  'core.question.transfer.space': '{needed} needed, {free} free',
  'core.question.trash.title.one': 'Move {count} item to the Trash?',
  'core.question.trash.title.other': 'Move {count} items to the Trash?',
  'core.question.unselect-by-mask.title': 'Unselect by mask',
  'core.source.permission-denied': 'You may not open that folder.',
  'ui.question.completions': 'Folders',
  'ui.question.date-unknown': 'Date unknown',
  'ui.question.empty-argument': '(empty)',
  'ui.question.existing': 'Existing',
  'ui.question.incoming': 'Incoming',
  'ui.question.newer': 'Newer',
  'ui.question.size-unknown': 'Size unknown',
  'ui.question.suggestions': 'Recent',
};
