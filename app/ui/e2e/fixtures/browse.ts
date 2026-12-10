import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

import type {
  Dictionary,
  EntryView,
  Event,
  KeyBinding,
  PanelId,
  PanelView,
  PathView,
  Refusal,
  SettingsView,
  Snapshot,
  Text,
} from '../../src/ipc/bindings.generated';

import { appInfo, settingsView, ZONE_STARTUP, ZONES } from '../../src/test/fixtures';

// Browsing: two panels over a small home below the zone's root, and the events the core sends as the user moves.

export { appInfo };

const readLocale = (path: string): Dictionary =>
  JSON.parse(readFileSync(fileURLToPath(new URL(path, import.meta.url)), 'utf8')) as Dictionary;

/** The English words of the core and of the demo module, read from their files, and the one setting only tests have. */
export const dictionary = (): Dictionary => ({
  ...readLocale('../../../../crates/core/locales/en.json'),
  ...readLocale('../../../../modules/demo/locales/en.json'),
  ...readLocale('../../../../modules/file-operations/locales/en.json'),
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
  size: null,
  ...over,
});

/** The row `..` the core adds above the entries of a folder below its zone's root. */
export const PARENT = entry(900, 'parent', '..');
export const DOCUMENTS = entry(1, 'folder', 'Documents');
export const PHOTOS = entry(2, 'folder', 'Photos');
export const NOTES = entry(3, 'file', 'notes.txt', { extension: 'txt', modified: 1_700_000_000, size: 120 });
export const README = entry(4, 'file', 'README.md', { extension: 'md', modified: 1_700_086_400, size: 2048 });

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
  status,
  zone = 1,
}: PanelOptions): PanelView => {
  const rows = parent ? [PARENT, ...entries] : [...entries];

  return {
    cursor: cursor === null ? null : { entry: cursor, index: rows.findIndex((row) => row.id === cursor) },
    folder: pathView(segments, zone, home),
    listing,
    rows: { entries: rows, first: 0 },
    selected: 0,
    sort: { direction: 'ascending', key: 'name' },
    space: ZONE_STARTUP.space,
    status: status ?? summary(entries.length),
    total: rows.length,
    zone,
  };
};

const HOME_ENTRIES = [DOCUMENTS, PHOTOS, NOTES, README];

const chord = (key: string, modifiers: KeyBinding['chord']['modifiers'] = []): KeyBinding['chord'] => ({
  key,
  modifiers,
});

// The core's default keymap (crates/core/src/keymap.rs).
const KEYMAP: KeyBinding[] = [
  { chord: chord('ArrowUp'), command: { kind: 'move-cursor', to: { kind: 'previous' } } },
  { chord: chord('ArrowDown'), command: { kind: 'move-cursor', to: { kind: 'next' } } },
  { chord: chord('Home'), command: { kind: 'move-cursor', to: { kind: 'first' } } },
  { chord: chord('End'), command: { kind: 'move-cursor', to: { kind: 'last' } } },
  { chord: chord('PageUp'), command: { kind: 'move-cursor', to: { kind: 'page-up' } } },
  { chord: chord('PageDown'), command: { kind: 'move-cursor', to: { kind: 'page-down' } } },
  { chord: chord('Enter'), command: { kind: 'open' } },
  { chord: chord('Tab'), command: { kind: 'switch-panel' } },
  { chord: chord('Space'), command: { kind: 'toggle-select' } },
  { chord: chord('+'), command: { kind: 'select-by-mask', mode: 'add' } },
  { chord: chord('+', ['shift']), command: { kind: 'select-by-mask', mode: 'add' } },
  { chord: chord('-'), command: { kind: 'select-by-mask', mode: 'remove' } },
  { chord: chord('-', ['shift']), command: { kind: 'select-by-mask', mode: 'remove' } },
  { chord: chord('Backspace'), command: { kind: 'open-parent' } },
  { chord: chord('ArrowUp', ['command']), command: { kind: 'open-parent' } },
  { chord: chord('ArrowDown', ['command']), command: { kind: 'open' } },
  { chord: chord(',', ['command']), command: { kind: 'open-settings' } },
];

/** Two panels over the home folder, the left one active with the cursor on `cursor`. */
export const browseSnapshot = (
  over: { left?: PanelView; right?: PanelView } = {},
  cursor: number = DOCUMENTS.id,
): Snapshot => ({
  actions: [],
  active: 'left',
  keymap: KEYMAP,
  left: over.left ?? panelView({ cursor, entries: HOME_ENTRIES }),
  locale: 'en',
  operation: null,
  question: null,
  right: over.right ?? panelView({ cursor: null, entries: HOME_ENTRIES }),
  theme: 'modern',
  zones: [...ZONES],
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
    entries: [entry(20, 'file', 'report.pdf', { extension: 'pdf', modified: 1_700_000_000, size: 4096 })],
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
