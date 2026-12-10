import type { ButtonBarView, ButtonView, Event, MenuBar, Snapshot } from '../../src/ipc/bindings.generated';

import { browseSnapshot, PARENT, text } from './browse';

// The button bar of the design: New folder, a command of the user's and an action for an entry, greyed on `..`.

const SETTING = 'commands.button-bar';

const newFolder: ButtonView = {
  enabled: true,
  id: 1,
  label: '',
  runs: { action: 'file-operations.make-folder', kind: 'run-action' },
  symbol: 'folder',
  title: text('file-operations.action.make-folder.name'),
};

const openInEditor: ButtonView = {
  enabled: true,
  id: 2,
  label: 'Open in editor',
  runs: { command: 1, kind: 'run-user-command' },
  symbol: 'terminal',
  title: text('core.command.user.name', { name: { kind: 'text', value: 'Open in editor' } }),
};

const rename: ButtonView = {
  enabled: false,
  id: 3,
  label: '',
  runs: { action: 'file-operations.rename', kind: 'run-action' },
  symbol: null,
  title: text('file-operations.action.rename.name'),
};

/** The bar as the core sends it, the buttons in the order given (New folder, Open in editor, Rename by default). */
const buttonsShown = (order: readonly ButtonView[] = [newFolder, openInEditor, rename]): ButtonBarView => ({
  buttons: [...order],
  setting: SETTING,
  shown: true,
});

/** The same bar with the first two buttons swapped: the answer to moving New folder one place on. */
export const buttonsSwapped = (): ButtonBarView => buttonsShown([openInEditor, newFolder, rename]);

/** `buttons-changed` with the bar shown. */
export const buttonsChanged = (buttons: ButtonBarView = buttonsShown()): Event => ({
  buttons,
  type: 'buttons-changed',
});

/** The View menu holding the toggle, as the core sends it while the bar is hidden. */
const viewMenu = (): MenuBar => ({
  menus: [
    {
      id: 'view',
      items: [
        {
          checked: false,
          chord: null,
          command: { kind: 'toggle-button-bar' },
          enabled: true,
          kind: 'command',
          title: text('core.command.toggle-button-bar.name'),
        },
      ],
      title: text('core.menu.view'),
    },
  ],
  user: [],
});

/** Two panels with the cursor on `..` of the left one, the bar shown or hidden, and the View menu. */
export const buttonsSnapshot = (shown: boolean): Snapshot => ({
  ...browseSnapshot({ menu: viewMenu() }, PARENT.id),
  buttons: shown ? buttonsShown() : { buttons: [], setting: SETTING, shown: false },
});

/** A bar of 30 buttons, far more than the window holds, shown. */
export const manyButtonsSnapshot = (): Snapshot => ({
  ...buttonsSnapshot(false),
  buttons: {
    buttons: Array.from({ length: 30 }, (_, index) => ({ ...newFolder, id: index + 1, label: `Button ${index + 1}` })),
    setting: SETTING,
    shown: true,
  },
});
