import type { KeyCommand, MenuBar, PaletteEntry, Snapshot } from '../../src/ipc/bindings.generated';

import { browseSnapshot, text } from './browse';

// The command palette on the mocked core: the lines of an empty query and of `nf`, and the Commands menu that opens it.

const MAKE_FOLDER: KeyCommand = { action: 'file-operations.make-folder', kind: 'run-action' };

const line = (command: KeyCommand, title: PaletteEntry['title'], over: Partial<PaletteEntry> = {}): PaletteEntry => ({
  chord: null,
  command,
  enabled: true,
  marks: [],
  place: [],
  title,
  ...over,
});

const settings = line({ kind: 'open-settings' }, text('core.command.open-settings.name'), {
  chord: { key: ',', modifiers: ['command'] },
  place: [text('core.menu.app')],
});

const newFolder = line(MAKE_FOLDER, text('file-operations.action.make-folder.name'), {
  chord: { key: 'F7', modifiers: [] },
  place: [text('core.menu.file')],
});

const rename = line(
  { action: 'file-operations.rename', kind: 'run-action' },
  text('file-operations.action.rename.name'),
  { chord: { key: 'F6', modifiers: ['shift'] }, enabled: false, place: [text('core.menu.file')] },
);

const findCommand = line({ kind: 'open-palette' }, text('core.command.open-palette.name'), {
  chord: { key: 'p', modifiers: ['shift', 'command'] },
  place: [text('core.menu.commands')],
});

/** What the core answers to an empty query: Settings…, New folder (F7), Rename (greyed) and Find a command…. */
export const emptyQueryLines = (): readonly PaletteEntry[] => [settings, newFolder, rename, findCommand];

/** What the core answers to `nf`: New folder with its N and f marked, then the greyed Rename. */
export const nfLines = (): readonly PaletteEntry[] => [
  {
    ...newFolder,
    marks: [
      [0, 1],
      [4, 5],
    ],
  },
  {
    ...rename,
    marks: [
      [2, 3],
      [3, 4],
    ],
  },
];

/** The Commands menu holding Find a command…, as the core sends it. */
const commandsMenu = (): MenuBar => ({
  menus: [
    {
      id: 'commands',
      items: [
        {
          checked: null,
          chord: { key: 'p', modifiers: ['shift', 'command'] },
          command: { kind: 'open-palette' },
          enabled: true,
          kind: 'command',
          title: text('core.command.open-palette.name'),
        },
      ],
      title: text('core.menu.commands'),
    },
  ],
  user: [],
});

/** Two panels over the home folder and the Commands menu. */
export const paletteSnapshot = (): Snapshot => browseSnapshot({ menu: commandsMenu() });
