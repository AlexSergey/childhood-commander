import type { Event, KeyChord, MenuBar } from '../../src/ipc/bindings.generated';

import { browseSnapshot, text, VIEWER_KEYMAP } from './browse';
import { NEW_FOLDER } from './keys';

// The bar the core sends with the classic preset and with the Mac preset (File with New folder and its chord), the
// event that switches one to the other, and the two views a module shows: a user command's output and the notice about
// the function keys.

const CLASSIC_CHORD: KeyChord = { key: 'F7', modifiers: [] };
const MAC_CHORD: KeyChord = { key: 'n', modifiers: ['shift', 'command'] };

const fileBar = (chord: KeyChord): MenuBar => ({
  menus: [
    {
      id: 'file',
      items: [
        {
          checked: null,
          chord,
          command: NEW_FOLDER,
          enabled: true,
          kind: 'command',
          title: text('file-operations.action.make-folder.name'),
        },
      ],
      title: text('core.menu.file'),
    },
  ],
  user: [],
});

/** File with New folder on `F7`. */
export const classicBar = (): MenuBar => fileBar(CLASSIC_CHORD);

/** File with New folder on `⇧⌘N`. */
const macBar = (): MenuBar => fileBar(MAC_CHORD);

/** `keymap-changed` of the Mac preset: no function key is bound, New folder is on `⇧⌘N`, the bar shows it. */
export const macKeymapChanged = (): Event => ({
  actions: [],
  keymap: browseSnapshot().keymap.filter((binding) => !/^F\d+$/u.test(binding.chord.key)),
  menu: macBar(),
  type: 'keymap-changed',
  viewerKeymap: VIEWER_KEYMAP.filter((binding) => !/^F\d+$/u.test(binding.chord.key)),
});

const shown = (title: ReturnType<typeof text>, output: string): Event => ({
  content: {
    body: { kind: 'text', text: text('core.program.output.body', { output: { kind: 'text', value: output } }) },
    title,
  },
  module: 'commands',
  type: 'module-shows',
  view: 11,
});

/** The output of `Write args`, which ended with code 1. */
export const programOutput = (): Event =>
  shown(
    text('core.program.output.title', {
      code: { kind: 'text', value: '1' },
      name: { kind: 'text', value: 'Write args' },
    }),
    'write-args: no such file: /Users/me/Documents\nwrite-args: 1 argument was not used',
  );

/** The notice that the function keys control the Mac. */
export const functionKeysNotice = (): Event => ({
  content: {
    body: { kind: 'text', text: text('core.keys.function-keys.text') },
    title: text('core.keys.function-keys.title'),
  },
  module: 'hotkeys',
  type: 'module-shows',
  view: 12,
});
