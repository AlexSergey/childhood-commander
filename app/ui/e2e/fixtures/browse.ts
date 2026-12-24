import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

import type {
  Dictionary,
  EntryView,
  Event,
  KeyBinding,
  MenuBar,
  MenuItem,
  PanelId,
  PanelView,
  PathView,
  Refusal,
  SettingsView,
  Snapshot,
  Text,
  ZoneView,
} from '../../src/ipc/bindings.generated';

import { appInfo, bytes, settingsView, UNKNOWN_SIZE, ZONE_STARTUP, ZONES } from '../../src/test/fixtures';

// Browsing: two panels over a small home below the zone's root, and the events the core sends as the user moves.

export { appInfo };

const readLocale = (path: string): Dictionary =>
  JSON.parse(readFileSync(fileURLToPath(new URL(path, import.meta.url)), 'utf8')) as Dictionary;

/** The English words of the core and of the demo module, read from their files, and the one setting only tests have. */
export const dictionary = (): Dictionary => ({
  ...readLocale('../../../../crates/core/locales/en.json'),
  ...readLocale('../../../../modules/commands/locales/en.json'),
  ...readLocale('../../../../modules/demo/locales/en.json'),
  ...readLocale('../../../../modules/file-operations/locales/en.json'),
  ...readLocale('../../../../modules/hotkeys/locales/en.json'),
  'demo.flag.description': 'A setting only the tests have.',
  'demo.flag.label': 'Demo flag',
  'demo.module.description': 'What the demo module does.',
  'demo.module.name': 'Demo',
});

export const text = (key: string, args: Text['args'] = {}): Text => ({ args, key });

export const entry = (id: number, kind: EntryView['kind'], name: string, over: Partial<EntryView> = {}): EntryView => ({
  extension: null,
  hidden: false,
  id,
  kind,
  modified: null,
  name,
  selected: false,
  size: UNKNOWN_SIZE,
  ...over,
});

/** The row `..` the core adds above the entries of a folder below its zone's root. */
export const PARENT = entry(900, 'parent', '..');
export const DOCUMENTS = entry(1, 'folder', 'Documents');
export const PHOTOS = entry(2, 'folder', 'Photos');
export const NOTES = entry(3, 'file', 'notes.txt', { extension: 'txt', modified: 1_700_000_000, size: bytes(120) });
export const README = entry(4, 'file', 'README.md', { extension: 'md', modified: 1_700_086_400, size: bytes(2048) });

export const HOME = ['Users', 'me'];

/** The path as the core starts it: at the home folder `home` when the folder is it or below it on the startup disk. */
export const pathView = (segments: readonly string[], zone: number, home: readonly string[] = HOME): PathView => {
  const inHome = zone === ZONE_STARTUP.id && home.length > 0 && home.every((name, at) => segments[at] === name);

  return { segments: [...segments], start: inHome ? { depth: home.length, kind: 'home' } : { kind: 'zone-root' } };
};

const summary = (count: number): Text =>
  text('core.panel.summary', { count: { kind: 'count', value: count }, selected: { kind: 'count', value: 0 } });

type PanelOptions = {
  readonly cursor?: null | number;
  readonly entries: readonly EntryView[];
  /** The home folder's segments below the startup disk's root; `HOME` unless given. */
  readonly home?: readonly string[];
  readonly listing?: PanelView['listing'];
  /** Whether the parent row is drawn; the core sends none for a failed or a first-loading panel. */
  readonly parent?: boolean;
  readonly segments?: readonly string[];
  /** The zone does not answer: the rows may be out of date. */
  readonly stale?: boolean;
  readonly status?: Text;
  readonly zone?: number;
};

/** A panel as the core builds it: the parent row first below the zone's root, the cursor's index counted in the rows. */
export const panelView = ({
  cursor = null,
  entries,
  home = HOME,
  listing = 'ready',
  segments = HOME,
  parent = segments.length > 0,
  stale = false,
  status,
  zone = 1,
}: PanelOptions): PanelView => {
  const rows = parent ? [PARENT, ...entries] : [...entries];

  return {
    cursor: cursor === null ? null : { entry: cursor, index: rows.findIndex((row) => row.id === cursor) },
    favourite: null,
    filter: { leftOut: 0, mask: null, quick: null },
    folder: pathView(segments, zone, home),
    listing,
    rows: { entries: rows, first: 0 },
    selected: 0,
    sort: { direction: 'ascending', key: 'name' },
    space: ZONE_STARTUP.space,
    stale,
    status: status ?? summary(entries.length),
    total: rows.length,
    zone,
  };
};

const HOME_ENTRIES = [DOCUMENTS, PHOTOS, NOTES, README];

/** The home folder sorted by size: the folders, not sized, stay before the files. */
export const sortedBySize = (direction: PanelView['sort']['direction']): PanelView => ({
  ...panelView({
    cursor: DOCUMENTS.id,
    entries: [DOCUMENTS, PHOTOS, ...(direction === 'ascending' ? [NOTES, README] : [README, NOTES])],
  }),
  sort: { direction, key: 'size' },
});

const chord = (key: string, modifiers: KeyBinding['chord']['modifiers'] = []): KeyBinding['chord'] => ({
  key,
  modifiers,
});

// The classic preset's keymap of the panels (modules/hotkeys/src/presets.rs), as the app binds it.
const KEYMAP: KeyBinding[] = [
  { chord: chord('ArrowUp'), command: { kind: 'move-cursor', to: { kind: 'previous' } } },
  { chord: chord('ArrowDown'), command: { kind: 'move-cursor', to: { kind: 'next' } } },
  { chord: chord('Home'), command: { kind: 'move-cursor', to: { kind: 'first' } } },
  { chord: chord('End'), command: { kind: 'move-cursor', to: { kind: 'last' } } },
  { chord: chord('PageUp'), command: { kind: 'move-cursor', to: { kind: 'page-up' } } },
  { chord: chord('PageDown'), command: { kind: 'move-cursor', to: { kind: 'page-down' } } },
  { chord: chord('Enter'), command: { kind: 'open' } },
  { chord: chord('ArrowDown', ['command']), command: { kind: 'open' } },
  { chord: chord('Backspace'), command: { kind: 'open-parent' } },
  { chord: chord('ArrowUp', ['command']), command: { kind: 'open-parent' } },
  { chord: chord('Tab'), command: { kind: 'switch-panel' } },
  { chord: chord('Space'), command: { kind: 'toggle-select' } },
  { chord: chord('Insert'), command: { kind: 'toggle-select' } },
  { chord: chord('=', ['command']), command: { kind: 'select-by-mask', mode: 'add' } },
  { chord: chord('+'), command: { kind: 'select-by-mask', mode: 'add' } },
  { chord: chord('+', ['shift']), command: { kind: 'select-by-mask', mode: 'add' } },
  { chord: chord('-', ['command']), command: { kind: 'select-by-mask', mode: 'remove' } },
  { chord: chord('-'), command: { kind: 'select-by-mask', mode: 'remove' } },
  { chord: chord('-', ['shift']), command: { kind: 'select-by-mask', mode: 'remove' } },
  { chord: chord('ArrowUp', ['shift']), command: { how: { kind: 'sweep', to: { kind: 'previous' } }, kind: 'select' } },
  { chord: chord('ArrowDown', ['shift']), command: { how: { kind: 'sweep', to: { kind: 'next' } }, kind: 'select' } },
  { chord: chord('a', ['command']), command: { how: { kind: 'all' }, kind: 'select' } },
  { chord: chord('a', ['shift', 'command']), command: { how: { kind: 'none' }, kind: 'select' } },
  { chord: chord('i', ['shift', 'command']), command: { how: { kind: 'invert' }, kind: 'select' } },
  { chord: chord('*'), command: { how: { kind: 'invert' }, kind: 'select' } },
  { chord: chord('=', ['control', 'command']), command: { how: { kind: 'same-extension' }, kind: 'select' } },
  { chord: chord('r', ['control', 'command']), command: { how: { kind: 'restore' }, kind: 'select' } },
  { chord: chord('Enter', ['option', 'shift']), command: { kind: 'size-folders', which: 'all' } },
  { chord: chord('Escape'), command: { kind: 'cancel-sizing' } },
  { chord: chord('e', ['command']), command: { kind: 'eject-zone' } },
  { chord: chord('1', ['control', 'option', 'command']), command: { key: 'name', kind: 'sort-by' } },
  { chord: chord('2', ['control', 'option', 'command']), command: { key: 'extension', kind: 'sort-by' } },
  { chord: chord('6', ['control', 'option', 'command']), command: { key: 'size', kind: 'sort-by' } },
  { chord: chord('5', ['control', 'option', 'command']), command: { key: 'modified', kind: 'sort-by' } },
  { chord: chord(',', ['command']), command: { kind: 'open-settings' } },
  { chord: chord('F2'), command: { kind: 'user-menu' } },
  { chord: chord('u', ['shift', 'command']), command: { kind: 'user-menu' } },
  { chord: chord('F4', ['shift']), command: { action: 'file-operations.make-file', kind: 'run-action' } },
  { chord: chord('n', ['control', 'command']), command: { action: 'file-operations.make-file', kind: 'run-action' } },
  { chord: chord('F5'), command: { action: 'file-operations.copy', kind: 'run-action' } },
  { chord: chord('c', ['shift', 'command']), command: { action: 'file-operations.copy', kind: 'run-action' } },
  { chord: chord('F5', ['shift']), command: { action: 'file-operations.copy-as', kind: 'run-action' } },
  { chord: chord('d', ['command']), command: { action: 'file-operations.copy-as', kind: 'run-action' } },
  { chord: chord('F6'), command: { action: 'file-operations.move', kind: 'run-action' } },
  { chord: chord('m', ['shift', 'command']), command: { action: 'file-operations.move', kind: 'run-action' } },
  { chord: chord('F6', ['shift']), command: { action: 'file-operations.rename', kind: 'run-action' } },
  { chord: chord('r', ['command']), command: { action: 'file-operations.rename', kind: 'run-action' } },
  { chord: chord('F7'), command: { action: 'file-operations.make-folder', kind: 'run-action' } },
  { chord: chord('n', ['shift', 'command']), command: { action: 'file-operations.make-folder', kind: 'run-action' } },
  { chord: chord('F8'), command: { action: 'file-operations.trash', kind: 'run-action' } },
  { chord: chord('Delete'), command: { action: 'file-operations.trash', kind: 'run-action' } },
  { chord: chord('Backspace', ['command']), command: { action: 'file-operations.trash', kind: 'run-action' } },
  { chord: chord('F8', ['shift']), command: { action: 'file-operations.delete', kind: 'run-action' } },
  { chord: chord('Delete', ['shift']), command: { action: 'file-operations.delete', kind: 'run-action' } },
  {
    chord: chord('Backspace', ['option', 'command']),
    command: { action: 'file-operations.delete', kind: 'run-action' },
  },
  { chord: chord('F9'), command: { kind: 'show-menu' } },
  { chord: chord('F10'), command: { kind: 'quit' } },
  { chord: chord('F10', ['shift']), command: { kind: 'context-menu' } },
  { chord: chord('p', ['shift', 'command']), command: { kind: 'open-palette' } },
  { chord: chord('F3'), command: { kind: 'view' } },
  { chord: chord('y', ['command']), command: { kind: 'view' } },
  { chord: chord('v', ['control', 'command']), command: { kind: 'quick-view' } },
  { chord: chord('F3', ['shift']), command: { kind: 'quick-view' } },
];

// The classic preset's keymap of the viewer, as the app binds it.
export const VIEWER_KEYMAP: KeyBinding[] = [
  { chord: chord('Escape'), command: { act: 'close', kind: 'viewer' } },
  { chord: chord('F3'), command: { act: 'close', kind: 'viewer' } },
  { chord: chord('y', ['command']), command: { act: 'close', kind: 'viewer' } },
  { chord: chord('1'), command: { act: 'rendered', kind: 'viewer' } },
  { chord: chord('2'), command: { act: 'text', kind: 'viewer' } },
  { chord: chord('3'), command: { act: 'hex', kind: 'viewer' } },
  { chord: chord('4'), command: { act: 'info', kind: 'viewer' } },
  { chord: chord('r', ['command']), command: { act: 'reload', kind: 'viewer' } },
  { chord: chord('=', ['command']), command: { act: 'zoom-in', kind: 'viewer' } },
  { chord: chord('-', ['command']), command: { act: 'zoom-out', kind: 'viewer' } },
  { chord: chord('0', ['command']), command: { act: 'actual-size', kind: 'viewer' } },
  { chord: chord('9', ['command']), command: { act: 'fit', kind: 'viewer' } },
  { chord: chord('r'), command: { act: 'rotate-right', kind: 'viewer' } },
  { chord: chord('r', ['shift']), command: { act: 'rotate-left', kind: 'viewer' } },
  { chord: chord('n'), command: { act: 'next', kind: 'viewer' } },
  { chord: chord('p'), command: { act: 'previous', kind: 'viewer' } },
  { chord: chord('m'), command: { act: 'mark', kind: 'viewer' } },
  { chord: chord('Insert'), command: { act: 'mark', kind: 'viewer' } },
  { chord: chord('s'), command: { act: 'slideshow', kind: 'viewer' } },
  { chord: chord('w'), command: { act: 'wrap', kind: 'viewer' } },
  { chord: chord('e'), command: { act: 'encoding', kind: 'viewer' } },
  { chord: chord('f', ['command']), command: { act: 'find', kind: 'viewer' } },
  { chord: chord('F7'), command: { act: 'find', kind: 'viewer' } },
  { chord: chord('g', ['command']), command: { act: 'find-next', kind: 'viewer' } },
  { chord: chord('g', ['shift', 'command']), command: { act: 'find-previous', kind: 'viewer' } },
  { chord: chord('l', ['command']), command: { act: 'go-to', kind: 'viewer' } },
  { chord: chord('a', ['command']), command: { act: 'select-all', kind: 'viewer' } },
  { chord: chord('c', ['command']), command: { act: 'copy', kind: 'viewer' } },
  { chord: chord('o'), command: { act: 'outline', kind: 'viewer' } },
  { chord: chord('[', ['command']), command: { act: 'back', kind: 'viewer' } },
  { chord: chord('Space'), command: { act: 'quick-look', kind: 'viewer' } },
];

const userName = (name: string): Text => text('core.command.user.name', { name: { kind: 'text', value: name } });

const userItem = (command: number, name: string): MenuItem => ({
  checked: null,
  chord: null,
  command: { command, kind: 'run-user-command' },
  enabled: true,
  kind: 'command',
  title: userName(name),
});

/** The user menu of two commands: `Write args`, and `Note` in the submenu `Tools`. */
export const userMenu = (): MenuBar => ({
  menus: [],
  user: [userItem(1, 'Write args'), { items: [userItem(2, 'Note')], kind: 'submenu', title: userName('Tools') }],
});

/** Two panels over the home folder, the left one active with the cursor on `cursor`. */
export const browseSnapshot = (
  over: { left?: PanelView; menu?: MenuBar; right?: PanelView } = {},
  cursor: number = DOCUMENTS.id,
): Snapshot => ({
  actions: [],
  active: 'left',
  agent: null,
  breakdown: null,
  buttons: { buttons: [], setting: 'commands.button-bar', shown: false },
  favourites: { readOnly: false, tabs: [] },
  fileCommandKinds: ['run-action', 'run-user-command', 'save-selection'],
  functionKeys: 'standard',
  keymap: KEYMAP,
  left: over.left ?? panelView({ cursor, entries: HOME_ENTRIES }),
  linked: false,
  locale: 'en',
  menu: over.menu ?? { menus: [], user: [] },
  operation: null,
  picker: null,
  question: null,
  quickView: null,
  right: over.right ?? panelView({ cursor: null, entries: HOME_ENTRIES }),
  theme: 'modern',
  viewer: null,
  viewerKeymap: VIEWER_KEYMAP,
  zones: [...ZONES],
});

const storageOf = (id: number, device: string): ZoneView => ({
  id,
  kind: 'phone',
  name: `${device} — Internal`,
  notice: null,
  parts: { device, storage: 'Internal' },
  space: { free: 1_000_000_000, total: 2_000_000_000 },
  volume: null,
});

/** Two phones after the disk and the volume, each with one storage. */
export const MY_PHONE = storageOf(3, 'My phone');
export const OTHER_PHONE = storageOf(4, 'Other phone');

/** Both panels at home, two phones plugged in. */
export const twoPhones = (over: { left?: PanelView; right?: PanelView } = {}): Snapshot => ({
  ...browseSnapshot(over),
  zones: [...ZONES, MY_PHONE, OTHER_PHONE],
});

/** The root of a phone's storage, with `names` as its folders. */
export const phoneRoot = (zone: ZoneView, names: readonly string[]): PanelView => ({
  ...panelView({
    cursor: 50,
    entries: names.map((name, index) => entry(50 + index, 'folder', name)),
    segments: [],
    zone: zone.id,
  }),
  space: zone.space,
});

/** The core's settings, the divider at `divider` per mille of the width. */
export const settingsWithDivider = (divider: number): SettingsView => ({
  ...settingsView,
  settings: settingsView.settings.map((setting) =>
    setting.key === 'core.ui.divider' ? { ...setting, value: divider } : setting,
  ),
});

/** The settings of a file the core cannot write to: a newer version's, or one it could not read. */
export const readOnlySettings = (file: 'newer-version' | 'unreadable'): SettingsView => ({
  ...settingsWithDivider(500),
  file,
  notice: { text: text('core.setting.file.read-only.text'), title: text(`core.setting.file.${file}.title`) },
  readOnly: true,
});

/** The settings of a damaged file: the defaults are in use and what is changed is saved. */
export const brokenSettings = (): SettingsView => ({
  ...settingsWithDivider(500),
  file: 'broken',
  notice: { text: text('core.setting.file.broken.text'), title: text('core.setting.file.broken.title') },
});

/** The core's refusal of an update it cannot write. */
export const localeRefused: Refusal = {
  code: 'settings-read-only',
  fields: [],
  text: text('core.error.settings-read-only'),
};

const changed = (panel: PanelId, view: PanelView): Event => ({ panel, type: 'panel-changed', view });

/** The cursor moved to the entry `id` in the left panel. */
const cursorMoved = (id: number): Event => changed('left', panelView({ cursor: id, entries: HOME_ENTRIES }));

/** `Documents` listed: its entries below the parent row, the cursor on the parent row. */
export const documentsView = (): PanelView =>
  panelView({
    cursor: PARENT.id,
    entries: [entry(20, 'file', 'report.pdf', { extension: 'pdf', modified: 1_700_000_000, size: bytes(4096) })],
    segments: [...HOME, 'Documents'],
  });

/** `Documents` entered in the left panel. */
export const enteredDocuments: Event = changed('left', documentsView());

/** Gone up from `Documents`: the home again with the cursor on the folder left. */
export const wentUpFromDocuments: Event = cursorMoved(DOCUMENTS.id);

/** The folder could not be opened: the core's text, the panel unchanged. */
export const openFailed: Event = {
  panel: 'left',
  reason: text('core.source.permission-denied'),
  type: 'open-failed',
};
