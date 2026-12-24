import type {
  ChordView,
  KeyChord,
  KeyCommand,
  KeyEditorView,
  KeyRow,
  Refusal,
  SettingsView,
  UserCommandsView,
} from '../../src/ipc/bindings.generated';

import { settingsWithDivider, text } from './browse';

// The keys' section of the settings and the key editor's page, with the English of every core text they name in the
// dictionary the mocked core gives (core/locales, modules/*/locales).

const chord = (key: string, modifiers: KeyChord['modifiers'] = []): KeyChord => ({ key, modifiers });

const view = (key: KeyChord, warning: ChordView['warning'] = null): ChordView => ({ chord: key, warning });

const row = (
  command: KeyCommand,
  names: { readonly description: string; readonly title: string },
  chords: readonly ChordView[],
  context: KeyRow['context'] = 'panels',
): KeyRow => ({
  changed: false,
  chords: [...chords],
  command,
  context,
  description: text(names.description),
  title: text(names.title),
});

const KEYS_SECTION = 'module.hotkeys';

/** The settings with the keys' section after the demo's: its preset choice and the editor after it. */
export const keysSettings = (): SettingsView => {
  const settings = settingsWithDivider(500);

  return {
    ...settings,
    sections: [
      ...settings.sections,
      {
        description: text('hotkeys.module.description'),
        editor: 'keys',
        id: KEYS_SECTION,
        kind: 'module',
        title: text('hotkeys.module.name'),
      },
    ],
    settings: [
      ...settings.settings,
      {
        description: text('hotkeys.preset.description'),
        key: 'hotkeys.preset',
        kind: { kind: 'choice', options: ['classic', 'mac'] },
        label: text('hotkeys.preset.label'),
        options: [
          { label: text('hotkeys.preset.option.classic'), value: 'classic' },
          { label: text('hotkeys.preset.option.mac'), value: 'mac' },
        ],
        problem: null,
        section: KEYS_SECTION,
        shown: true,
        value: 'classic',
      },
    ],
  };
};

/** The settings with the Panels section: the Space key's two toggles and "Folders before files", on. */
export const panelsSettings = (): SettingsView => {
  const settings = settingsWithDivider(500);
  const toggle = (key: string): SettingsView['settings'][number] => ({
    description: text(`${key}.description`),
    key,
    kind: { kind: 'toggle' },
    label: text(`${key}.label`),
    options: [],
    problem: null,
    section: 'panels',
    shown: true,
    value: true,
  });

  const [general, ...others] = settings.sections;

  return {
    ...settings,
    // The core's order: General, Panels, Confirmations, then the modules.
    sections: [
      ...(general === undefined ? [] : [general]),
      {
        description: text('core.setting.section.panels.description'),
        editor: null,
        id: 'panels',
        kind: 'core',
        title: text('core.setting.section.panels.title'),
      },
      ...others,
    ],
    settings: [
      ...settings.settings,
      toggle('core.panels.space-advances'),
      toggle('core.panels.space-sizes-folder'),
      toggle('core.panels.folders-first'),
      toggle('core.panels.show-hidden'),
      toggle('core.panels.keep-history'),
    ],
  };
};

const COPY: KeyCommand = { action: 'file-operations.copy', kind: 'run-action' };
export const NEW_FOLDER: KeyCommand = { action: 'file-operations.make-folder', kind: 'run-action' };

const OPEN_ROW = row(
  { kind: 'open' },
  { description: 'core.command.open.description', title: 'core.command.open.name' },
  [view(chord('Enter')), view(chord('ArrowDown', ['command']))],
);
const COPY_ROW = row(
  COPY,
  { description: 'file-operations.action.copy.description', title: 'file-operations.action.copy.name' },
  [view(chord('F5')), view(chord('c', ['shift', 'command']))],
);
const NEW_FOLDER_ROW = row(
  NEW_FOLDER,
  { description: 'file-operations.action.make-folder.description', title: 'file-operations.action.make-folder.name' },
  [view(chord('F7')), view(chord('n', ['shift', 'command']))],
);
const KEYS_ROW = row(
  { kind: 'show-keys' },
  { description: 'core.command.show-keys.description', title: 'core.command.show-keys.name' },
  [],
);

/** The key editor's page: Open, Copy, New folder and the command with no key. */
export const keyEditor = (over: Partial<KeyEditorView> = {}): KeyEditorView => ({
  dropped: [],
  notice: null,
  preset: 'classic',
  rows: [OPEN_ROW, COPY_ROW, NEW_FOLDER_ROW, KEYS_ROW],
  ...over,
});

const CLOSE_ROW = row(
  { act: 'close', kind: 'viewer' },
  { description: 'core.command.viewer-close.description', title: 'core.command.viewer-close.name' },
  [view(chord('Escape')), view(chord('F3')), view(chord('y', ['command']))],
  'viewer',
);
const HEX_ROW = row(
  { act: 'hex', kind: 'viewer' },
  { description: 'core.command.viewer-hex.description', title: 'core.command.viewer-hex.name' },
  [view(chord('3'))],
  'viewer',
);

/** The page with rows of both contexts: the panels' and the viewer's. */
export const keyEditorOfBothContexts = (): KeyEditorView =>
  keyEditor({ rows: [OPEN_ROW, COPY_ROW, CLOSE_ROW, HEX_ROW] });

/** The page with the reserved `⌘Space` on the Open row, so its warning shows. */
export const keyEditorWithWarning = (): KeyEditorView =>
  keyEditor({
    rows: [
      {
        ...OPEN_ROW,
        chords: [
          ...OPEN_ROW.chords,
          view(chord('Space', ['command']), text('core.keys.reserved', { chord: { kind: 'text', value: '⌘Space' } })),
        ],
      },
      COPY_ROW,
      NEW_FOLDER_ROW,
      KEYS_ROW,
    ],
  });

/** The page after `⌃⌘K` was bound to New folder. */
export const keyEditorWithBoundKey = (): KeyEditorView =>
  keyEditor({
    rows: [
      OPEN_ROW,
      COPY_ROW,
      {
        ...NEW_FOLDER_ROW,
        changed: true,
        chords: [...NEW_FOLDER_ROW.chords, view(chord('k', ['control', 'command']))],
      },
      KEYS_ROW,
    ],
  });

/** The core's refusal of a chord another command already has: `F5` runs Copy. */
export const keyTaken: Refusal = {
  code: 'key-taken',
  fields: [],
  text: {
    args: {
      chord: { kind: 'text', value: 'F5' },
      command: { kind: 'list', value: [text('file-operations.action.copy.name')] },
    },
    key: 'core.error.key-taken',
  },
};

const COMMANDS_SECTION = 'module.commands';

/** The settings with the commands' section after the demo's: its toggle and the commands' editor after it. */
export const commandsSettings = (): SettingsView => {
  const settings = settingsWithDivider(500);

  return {
    ...settings,
    sections: [
      ...settings.sections,
      {
        description: text('commands.module.description'),
        editor: 'commands',
        id: COMMANDS_SECTION,
        kind: 'module',
        title: text('commands.module.name'),
      },
    ],
    settings: [
      ...settings.settings,
      {
        description: text('commands.button-bar.description'),
        key: 'commands.button-bar',
        kind: { kind: 'toggle' },
        label: text('commands.button-bar.label'),
        options: [],
        problem: null,
        section: COMMANDS_SECTION,
        shown: true,
        value: false,
      },
    ],
  };
};

/** The commands' page: one command with a submenu, a path placeholder and an asked one. */
export const commandsPage = (): UserCommandsView => ({
  buttons: [],
  commands: [
    {
      args: [
        { kind: 'literal', text: '--' },
        { kind: 'placeholder', placeholder: { kind: 'cursor-path' } },
        { kind: 'placeholder', placeholder: { kind: 'asked', prompt: 'Message' } },
      ],
      folder: { kind: 'active-folder' },
      group: 'Tools',
      id: 1,
      name: 'Write args',
      output: 'hidden',
      program: '/usr/local/bin/write-args',
    },
  ],
  placeholders: [
    { label: text('core.placeholder.cursor-path'), placeholder: { kind: 'cursor-path' } },
    { label: text('core.placeholder.asked'), placeholder: { kind: 'asked', prompt: '' } },
  ],
  runnable: [],
});

/** The same page with a button of New folder, and what a button may run. */
export const commandsPageWithButton = (): UserCommandsView => ({
  ...commandsPage(),
  buttons: [{ id: 1, label: '', runs: NEW_FOLDER, symbol: 'folder' }],
  runnable: [
    { command: NEW_FOLDER, title: text('file-operations.action.make-folder.name') },
    {
      command: { command: 1, kind: 'run-user-command' },
      title: text('core.command.user.name', { name: { kind: 'text', value: 'Write args' } }),
    },
  ],
});
