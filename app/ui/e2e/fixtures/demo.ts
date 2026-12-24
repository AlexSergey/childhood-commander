import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

import type {
  Dictionary,
  EntryView,
  Event,
  KeyBinding,
  PanelView,
  Refusal,
  Snapshot,
  Text,
} from '../../src/ipc/bindings.generated';

import { appInfo, settingsView, ZONE_STARTUP, ZONES } from '../../src/test/fixtures';
import { pathView } from './browse';

// The demo flow's data: two panels with a folder `photos` under the cursor, and what the demo module and the core say.

export { appInfo, settingsView };

const readLocale = (path: string): Dictionary =>
  JSON.parse(readFileSync(fileURLToPath(new URL(path, import.meta.url)), 'utf8')) as Dictionary;

/** The English words of the core and of the demo module, read from their files so the mock never drifts from them. */
export const demoDictionary = (): Dictionary => ({
  ...readLocale('../../../../crates/core/locales/en.json'),
  ...readLocale('../../../../modules/demo/locales/en.json'),
});

const text = (key: string, args: Text['args'] = {}): Text => ({ args, key });

const entry = (
  id: number,
  kind: EntryView['kind'],
  name: string,
  size: null | number,
  extension: null | string,
): EntryView => ({
  extension,
  hidden: false,
  id,
  kind,
  modified: null,
  name,
  selected: false,
  size: size === null ? { kind: 'unknown' } : { bytes: size, kind: 'bytes' },
});

/** The row `..` the core adds above the entries of a folder below its zone's root. */
const parentRow = (zone: number): EntryView => entry(100 + zone, 'parent', '..', null, null);

const PHOTOS = entry(1, 'folder', 'photos', null, null);
export const NOTES = entry(2, 'file', 'notes.txt', 120, 'txt');

const sort: PanelView['sort'] = { direction: 'ascending', key: 'name' };

const panel = (zone: number, entries: EntryView[], cursor: null | number, segments: string[]): PanelView => {
  const rows = segments.length > 0 ? [parentRow(zone), ...entries] : entries;

  return {
    cursor: cursor === null ? null : { entry: cursor, index: rows.findIndex((row) => row.id === cursor) },
    favourite: null,
    filter: { leftOut: 0, mask: null, quick: null },
    folder: pathView(segments, zone),
    listing: 'ready',
    rows: { entries: rows, first: 0 },
    selected: 0,
    sort,
    space: ZONE_STARTUP.space,
    stale: false,
    status: text('core.panel.summary', {
      count: { kind: 'count', value: entries.length },
      selected: { kind: 'count', value: 0 },
    }),
    total: rows.length,
    zone,
  };
};

const chord = (key: string): KeyBinding['chord'] => ({ key, modifiers: [] });

const KEYMAP: KeyBinding[] = [
  { chord: chord('F2'), command: { action: 'demo.peek', kind: 'run-action' } },
  { chord: chord('ArrowDown'), command: { kind: 'move-cursor', to: { kind: 'next' } } },
  { chord: chord('Tab'), command: { kind: 'switch-panel' } },
  { chord: chord('Backspace'), command: { kind: 'open-parent' } },
];

/** Two panels; the left one lists `photos` and `notes.txt`, with the cursor on the entry given. */
export const demoSnapshot = (cursor: number = PHOTOS.id): Snapshot => ({
  actions: [
    {
      applies: 'entry',
      description: text('demo.action.peek.description'),
      id: 'demo.peek',
      keys: [chord('F2')],
      name: text('demo.action.peek.name'),
    },
  ],
  active: 'left',
  agent: null,
  breakdown: null,
  buttons: { buttons: [], setting: 'commands.button-bar', shown: false },
  favourites: { readOnly: false, tabs: [] },
  fileCommandKinds: ['run-action', 'run-user-command', 'save-selection'],
  functionKeys: 'standard',
  keymap: KEYMAP,
  left: panel(1, [PHOTOS, NOTES], cursor, ['Users', 'me']),
  linked: false,
  locale: 'en',
  menu: { menus: [], user: [] },
  operation: null,
  picker: null,
  question: null,
  quickView: null,
  right: panel(2, [], null, ['Volumes', 'Backup']),
  theme: 'modern',
  viewer: null,
  viewerKeymap: [],
  zones: [...ZONES],
});

const isTexts = (body: readonly Text[] | Text): body is readonly Text[] => Array.isArray(body);

const peek = (name: string, body: readonly Text[] | Text): Event => ({
  content: {
    body: isTexts(body) ? { items: body.map((item) => ({ text: item })), kind: 'list' } : { kind: 'text', text: body },
    title: text('demo.peek.title', { name: { kind: 'text', value: name } }),
  },
  module: 'demo',
  type: 'module-shows',
  view: 7,
});

const named = (key: string, name: string): Text => text(key, { name: { kind: 'text', value: name } });

/** What the demo module shows for the folder `photos`: its entries as a list. */
export const photosView: Event = peek('photos', [
  named('demo.peek.item', 'summer'),
  {
    args: { name: { kind: 'text', value: 'cover.png' }, size: { kind: 'size', value: 2048 } },
    key: 'demo.peek.item-with-size',
  },
]);

/** What the demo module shows for a file: its text, not a list. */
export const notAFolderView: Event = peek('notes.txt', text('demo.peek.not-a-folder'));

export const viewClosed: Event = { type: 'view-closed', view: 7 };

/** The core's refusal of an action that does not apply. */
export const notApplicable: Refusal = {
  code: 'not-applicable',
  fields: [],
  text: text('core.error.not-applicable', { action: { kind: 'text', value: 'demo.peek' } }),
};
