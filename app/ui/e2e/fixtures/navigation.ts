import type {
  Event,
  FavouriteTabView,
  KeyBinding,
  KeyCommand,
  MenuItem,
  Modifier,
  PanelView,
  QuestionView,
  Snapshot,
} from '../../src/ipc/bindings.generated';

import { maskQuestion, nameQuestion } from '../../src/test/questions';
import { browseSnapshot, DOCUMENTS, HOME, panelView, PHOTOS, README, text } from './browse';

// The navigation on the mocked core: its keys as the presets bind them, a filter, the favourites, the link on.

const key = (chord: string, modifiers: readonly Modifier[], command: KeyCommand): KeyBinding => ({
  chord: { key: chord, modifiers: [...modifiers] },
  command,
});

/** The navigation's keys, and one of the test's own (`⌥⌘M`) for the mask filter, which no preset binds. */
const KEYS: readonly KeyBinding[] = [
  key('[', ['command'], { kind: 'go-back' }),
  key(']', ['command'], { kind: 'go-forward' }),
  key('f', ['command'], { kind: 'quick-filter' }),
  key('m', ['option', 'command'], { kind: 'filter-by-mask' }),
  key('u', ['command'], { kind: 'swap-panels' }),
  key('ArrowDown', ['option', 'command'], { kind: 'mirror-panel' }),
  key('ArrowRight', ['option', 'command'], { kind: 'open-in-other' }),
  key('l', ['control', 'command'], { kind: 'toggle-linked' }),
  key('t', ['control', 'command'], { both: false, kind: 'add-favourite' }),
];

/** The browse snapshot with the navigation's keys bound. */
export const navigationSnapshot = (over: Parameters<typeof browseSnapshot>[0] = {}): Snapshot => {
  const shown = browseSnapshot(over);

  return { ...shown, keymap: [...shown.keymap, ...KEYS] };
};

const run = (chord: string, modifiers: readonly Modifier[], action: string): KeyBinding =>
  key(chord, modifiers, { action: `file-operations.${action}`, kind: 'run-action' });

/** The files' keys of the Mac layout; the browse snapshot has the classic one's. */
const MAC_FILE_KEYS: readonly KeyBinding[] = [
  run('n', ['control', 'command'], 'make-file'),
  run('c', ['shift', 'command'], 'copy'),
  run('d', ['command'], 'copy-as'),
  run('m', ['shift', 'command'], 'move'),
  run('r', ['command'], 'rename'),
  run('n', ['shift', 'command'], 'make-folder'),
  run('Backspace', ['command'], 'trash'),
  run('Backspace', ['option', 'command'], 'delete'),
];

/** `snapshot` with the files' keys of the Mac layout in place of the classic one's. */
export const macKeys = (snapshot: Snapshot): Snapshot => ({
  ...snapshot,
  keymap: [...snapshot.keymap.filter(({ command }) => command.kind !== 'run-action'), ...MAC_FILE_KEYS],
});

/** `panel` as the core sends it: `panel-changed`. */
export const changed = (panel: 'left' | 'right', view: PanelView): Event => ({ panel, type: 'panel-changed', view });

/** The home folder as `filter` leaves it: the names holding `quick` among the folders and the files `mask` matches. */
export const filtered = (filter: PanelView['filter']): PanelView => {
  const named = [DOCUMENTS, PHOTOS, README].filter((row) =>
    row.name.toLowerCase().includes((filter.quick ?? '').toLowerCase()),
  );
  const count = { kind: 'count', value: named.length } as const;

  return {
    ...panelView({
      cursor: named[0]?.id ?? null,
      entries: named,
      status: text('core.panel.summary.filtered', {
        count,
        ['left_out']: { kind: 'count', value: filter.leftOut },
        selected: { kind: 'count', value: 0 },
      }),
    }),
    filter,
  };
};

/** The mask filter's dialog: its one field, the mask in use proposed. */
export const filterQuestion = (proposal: string): QuestionView => {
  const asked = maskQuestion('add', proposal);

  return {
    ...asked,
    answers: asked.answers.map((answer) =>
      answer.key === 'confirm' ? { ...answer, label: text('core.answer.filter.label') } : answer,
    ),
    fields: asked.fields.filter((field) => field.id === 'mask'),
    title: text('core.question.filter-by-mask.title'),
  };
};

/** A favourite's name dialog: the folder's name proposed, selected whole. */
export const favouriteQuestion = (proposal: string): QuestionView => {
  const asked = nameQuestion('new-folder');

  return {
    ...asked,
    answers: asked.answers.map((answer) =>
      answer.key === 'confirm'
        ? { ...answer, label: text('core.answer.add.label'), letter: text('core.answer.add.key') }
        : answer,
    ),
    fields: asked.fields.map((field) =>
      field.kind.kind === 'text'
        ? { ...field, kind: { ...field.kind, selection: { end: proposal.length, start: 0 }, value: proposal } }
        : field,
    ),
    message: null,
    title: text('core.question.favourite.add.title'),
  };
};

export const DOCS: FavouriteTabView = { available: true, id: 1, kind: 'folder', name: 'Docs' };
export const PAIR: FavouriteTabView = { available: true, id: 2, kind: 'both', name: 'Pair' };
export const PROJECTS: FavouriteTabView = { available: true, id: 3, kind: 'group', name: 'Projects' };
export const STICK: FavouriteTabView = { available: false, id: 4, kind: 'folder', name: 'Stick' };

/** A favourite of each kind, one on a volume that is away; the left panel shows the folder of `DOCS`. */
export const withFavourites = (over: Partial<Snapshot['favourites']> = {}): Snapshot => ({
  ...navigationSnapshot({
    left: { ...panelView({ cursor: null, entries: [], segments: [...HOME, 'Documents'] }), favourite: DOCS.id },
  }),
  favourites: { readOnly: false, tabs: [DOCS, PAIR, PROJECTS, STICK], ...over },
});

/** The menu the core gives of `DOCS` in the left panel's row; its edits off while the list is read-only. */
export const docsMenu = (editable = true): MenuItem[] =>
  (
    [
      ['open-in-other', true],
      ['rename', editable],
      ['remove', editable],
    ] as const
  ).map(([act, enabled]) => ({
    act,
    enabled,
    favourite: DOCS.id,
    kind: 'favourite',
    panel: 'left',
    title: text(`core.menu.favourite.${act}`),
  }));

/** The menu of the group `PROJECTS`: its two folders, then its edits. */
export const projectsMenu = (): MenuItem[] => [
  ...(
    [
      [10, 'Commander'],
      [11, 'Site'],
    ] as const
  ).map(([favourite, name]): MenuItem => ({
    act: 'open',
    enabled: true,
    favourite,
    kind: 'favourite',
    panel: 'left',
    title: text('core.picker.name', { name: { kind: 'text', value: name } }),
  })),
  { kind: 'separator' },
  ...(['rename', 'remove'] as const).map((act): MenuItem => ({
    act,
    enabled: true,
    favourite: PROJECTS.id,
    kind: 'favourite',
    panel: 'left',
    title: text(`core.menu.favourite.${act}`),
  })),
];
