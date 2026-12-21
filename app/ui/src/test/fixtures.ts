import type {
  AppInfo,
  BreakdownView,
  Dictionary,
  EntryView,
  Event,
  ModuleView,
  OperationProgress,
  PanelView,
  PickerView,
  SettingsView,
  SizeView,
  Snapshot,
  Text,
  TextArg,
  VolumeKind,
  ZoneView,
} from '../ipc/bindings.generated';
import type { OpenView, RunningOperation } from '../state/core-state';

import { formQuestion } from './questions';

// What the core would send in a test: a two-panel snapshot and the events that follow it.

export const text = (key: string, args: Readonly<Record<string, TextArg>> = {}): Text => ({ args: { ...args }, key });

export const ZONE_STARTUP: ZoneView = {
  id: 1,
  kind: 'startup-disk',
  name: 'Macintosh HD',
  notice: null,
  parts: null,
  space: { free: 400_000, total: 1_000_000 },
  volume: null,
};

/** A phone that shows no storage yet. */
export const ZONE_LOCKED: ZoneView = {
  id: 3,
  kind: 'phone',
  name: 'My phone',
  notice: text('core.source.locked'),
  parts: null,
  space: null,
  volume: null,
};

/** The breakdown of `docs`: two lines, a folder counted and a file. */
export const breakdownView: BreakdownView = {
  lines: [
    { kind: 'folder', line: 1, name: 'inner', share: 600, size: { bytes: 600, kind: 'counted', partial: false } },
    { kind: 'file', line: 0, name: 'big.bin', share: 400, size: { bytes: 400, kind: 'bytes' } },
  ],
  note: null,
  others: null,
  panel: 'left',
  segments: ['docs'],
  title: text('core.breakdown.title', { name: { kind: 'text', value: 'docs' } }),
  total: { bytes: 1000, kind: 'counted', partial: false },
};

/** The places picker of the left panel: the disk shown (current), a folder, one missing and a disk not connected. */
export const pickerView: PickerView = {
  editable: false,
  group: null,
  groupFavourite: null,
  items: [
    {
      current: true,
      detail: null,
      favourite: null,
      id: 1,
      kind: 'zone',
      label: text('core.picker.name', { name: { kind: 'text', value: 'Macintosh HD' } }),
      letter: 'a',
      state: 'here',
    },
    {
      current: false,
      detail: '~',
      favourite: null,
      id: 2,
      kind: 'place',
      label: text('core.place.home'),
      letter: 'h',
      state: 'here',
    },
    {
      current: false,
      detail: '~/Documents',
      favourite: null,
      id: 3,
      kind: 'place',
      label: text('core.place.documents'),
      letter: 'd',
      state: 'missing',
    },
    {
      current: false,
      detail: null,
      favourite: null,
      id: 4,
      kind: 'zone',
      label: text('core.picker.name', { name: { kind: 'text', value: 'Stick' } }),
      letter: 'b',
      state: 'zone-absent',
    },
  ],
  kind: 'places',
  panel: 'left',
  title: text('core.picker.places'),
  typed: '',
};

/** Two storages of one phone with a long name. */
export const PHONE_STORAGES: readonly ZoneView[] = ['Internal shared storage', 'SD card'].map((storage, index) => ({
  id: 4 + index,
  kind: 'phone',
  name: `Pocket Phone 12 Ultra Plus — ${storage}`,
  notice: null,
  parts: { device: 'Pocket Phone 12 Ultra Plus', storage },
  space: null,
  volume: null,
}));

/** A mounted volume of `kind`, writable unless said otherwise. */
export const volumeZone = (id: number, name: string, kind: VolumeKind, readOnly = false): ZoneView => ({
  id,
  kind: 'volume',
  name,
  notice: null,
  parts: null,
  space: null,
  volume: { canEject: kind !== 'internal', kind, mounted: true, readOnly, what: text(`core.volume.${kind}`) },
});

/** A volume of `kind` that is not mounted: muted, Mount in its menu. */
export const notMountedZone = (id: number, name: string, kind: VolumeKind): ZoneView => ({
  id,
  kind: 'volume',
  name,
  notice: text('core.source.not-mounted'),
  parts: null,
  space: null,
  volume: { canEject: false, kind, mounted: false, readOnly: false, what: text(`core.volume.${kind}`) },
});

export const ZONES: readonly ZoneView[] = [ZONE_STARTUP, volumeZone(2, 'Backup', 'external')];

export const bytes = (value: number): SizeView => ({ bytes: value, kind: 'bytes' });

export const UNKNOWN_SIZE: SizeView = { kind: 'unknown' };

const entryView = (
  id: number,
  kind: EntryView['kind'],
  name: string,
  size: SizeView,
  over: Partial<EntryView> = {},
): EntryView => ({ extension: null, hidden: false, id, kind, modified: null, name, selected: false, size, ...over });

/** The row `..` of a folder below its zone's root. */
export const PARENT_ENTRY: EntryView = entryView(9, 'parent', '..', UNKNOWN_SIZE);

export const FOLDER_ENTRY: EntryView = entryView(10, 'folder', 'Documents', UNKNOWN_SIZE);

export const FILE_ENTRIES: readonly EntryView[] = [
  entryView(11, 'file', 'notes.txt', bytes(120), { extension: 'txt', modified: 86_400 + 13 * 3600 + 300 }),
  entryView(12, 'file', 'photo.png', bytes(4096), { extension: 'png', hidden: true }),
];

export const leftPanel: PanelView = {
  cursor: { entry: FOLDER_ENTRY.id, index: 1 },
  favourite: null,
  filter: { leftOut: 0, mask: null, quick: null },
  folder: { segments: ['Users', 'me'], start: { kind: 'zone-root' } },
  listing: 'ready',
  rows: { entries: [PARENT_ENTRY, FOLDER_ENTRY, ...FILE_ENTRIES], first: 0 },
  selected: 0,
  sort: { direction: 'ascending', key: 'name' },
  space: ZONE_STARTUP.space,
  stale: false,
  status: { args: { count: { kind: 'count', value: 4 } }, key: 'core.files.count' },
  total: 4,
  zone: 1,
};

export const rightPanel: PanelView = {
  ...leftPanel,
  cursor: null,
  folder: { segments: [], start: { kind: 'zone-root' } },
  rows: { entries: [], first: 0 },
  status: text('core.files.empty'),
  total: 0,
  zone: 2,
};

export const snapshot: Snapshot = {
  actions: [],
  active: 'left',
  agent: null,
  breakdown: null,
  buttons: { buttons: [], setting: 'commands.button-bar', shown: false },
  favourites: { readOnly: false, tabs: [] },
  functionKeys: 'standard',
  keymap: [{ chord: { key: ',', modifiers: ['command'] }, command: { kind: 'open-settings' } }],
  left: leftPanel,
  linked: false,
  locale: 'en',
  menu: { menus: [], user: [] },
  operation: null,
  picker: null,
  question: null,
  right: rightPanel,
  theme: 'modern',
  zones: [...ZONES],
};

export const dictionary: Dictionary = {
  'core.agent.tool.answer': 'Answered the question',
  'core.agent.tool.open': 'Opened a folder',
  'core.agent.tool.read-window': 'Read the window',
  'core.agent.tool.wait-until': 'Waited',
  'core.breakdown.others.one': '{count} smaller item',
  'core.breakdown.others.other': '{count} smaller items',
  'core.breakdown.title': 'Where the space goes in “{name}”',
  'core.breakdown.unreadable': 'This folder could not be read.',
  'core.confirm.always.conflict.label': 'When an item already exists',
  'core.confirm.always.conflict.reason': 'Writing over an item is never assumed.',
  'core.confirm.always.permanent-delete.label': 'Before deleting permanently',
  'core.confirm.always.permanent-delete.reason': 'A permanent delete cannot be undone, so it is always asked.',
  'core.confirm.always.protected.label': 'Before changing a locked or read-only item',
  'core.confirm.always.protected.reason': 'A protected item is changed only on your answer.',
  'core.confirm.copy.description': 'Ask before items are copied, with the destination to check.',
  'core.confirm.copy.label': 'Before copying',
  'core.confirm.drop.description': 'Ask before dropped items are copied or moved.',
  'core.confirm.drop.label': 'Before a drag and drop',
  'core.confirm.move.description': 'Ask before items are moved, with the destination to check.',
  'core.confirm.move.label': 'Before moving',
  'core.confirm.trash.description': 'Ask before items are moved to the Trash.',
  'core.confirm.trash.label': 'Before moving to the Trash',
  'core.error.needs-the-user': 'Only you can answer this. The question stays in the window for you.',
  'core.files.count.one': '{count} file',
  'core.files.count.other': '{count} files',
  'core.files.empty': 'Empty',
  'core.metadata.tags': 'its Finder tags',
  'core.operation.dry-run': 'A dry run: everything was checked and nothing was changed.',
  'core.operation.refused.same-folder': 'The items are already in that folder; use Copy as to copy under a new name.',
  'core.operation.title.copy.one': 'Copying {count} item',
  'core.operation.title.copy.other': 'Copying {count} items',
  'core.operation.zone-gone': 'The place of the operation is gone.',
  'core.outcome.copy.cancelled.one': 'Cancelled after {count} item.',
  'core.outcome.copy.cancelled.other': 'Cancelled after {count} items.',
  'core.outcome.copy.done.one': 'Copied {count} item.',
  'core.outcome.copy.done.other': 'Copied {count} items.',
  'core.outcome.copy.failed.one': 'Stopped after {count} item; {failed} failed.',
  'core.outcome.copy.failed.other': 'Stopped after {count} items; {failed} failed.',
  'core.outcome.copy.refused': 'Nothing was copied.',
  'core.picker.name': '{name}',
  'core.picker.places': 'Places',
  'core.place.documents': 'Documents',
  'core.place.home': 'Home',
  'core.report.deleted-permanently': '“{name}” was deleted permanently: the Trash could not take it.',
  'core.report.failed.no-space': '“{name}” did not fit on the disk.',
  'core.report.kept-partly': '“{name}” was copied without {lost}.',
  'core.report.skipped.answered': '“{name}” was skipped.',
  'core.setting.file.newer-version.title': 'The settings were saved by a newer version of the app',
  'core.setting.file.read-only.text': 'The settings cannot be changed now. Restart or update the app, then try again.',
  'core.setting.problem.wrong-type': 'The stored value has the wrong type',
  'core.setting.section.confirmations.description': 'The questions the app asks before it acts. Some are always asked.',
  'core.setting.section.confirmations.title': 'Confirmations',
  'core.setting.section.general.description': 'How the app looks and which language it speaks.',
  'core.setting.section.general.title': 'General',
  'core.source.locked':
    'Unlock the phone and allow access to its files, or choose File transfer in its USB notification.',
  'core.source.not-mounted': 'This disk is not mounted. Choose Mount in the menu of its tab.',
  'core.ui.divider.description': 'Where the line between the panels sits; drag it to move it.',
  'core.ui.divider.label': 'Divider position',
  'core.ui.locale.description': "The language of the app's texts. “Same as the system” follows your Mac.",
  'core.ui.locale.label': 'Language',
  'core.ui.locale.option.en': 'English',
  'core.ui.locale.option.system': 'System',
  'core.ui.theme.description': 'The look of the whole window.',
  'core.ui.theme.label': 'Theme',
  'core.ui.theme.option.modern': 'Modern',
  'core.volume.disk-image': 'Disk image',
  'core.volume.external': 'External disk',
  'core.volume.internal': 'Disk in this Mac',
  'core.volume.network': 'Network disk',
  'core.volume.removable': 'Removable disk',
  'demo.flag.description': 'A setting only the tests have.',
  'demo.flag.label': 'Demo flag',
  'demo.module.description': 'What the demo module does.',
  'demo.module.name': 'Demo',
};

/** The words of the demo module's texts, for tests that draw them. */
export const demoDictionary: Dictionary = {
  'demo.error.failed': 'The demo failed',
  'demo.view.hello': 'Hello from the demo',
  'demo.view.title': 'Demo',
};

export const appInfo: AppInfo = { build: { kind: 'release' }, name: 'Childhood Commander', version: '0.1.0' };

/** The settings the core reports at start: theme, locale, the hidden divider and a toggle with a problem. */
export const settingsView: SettingsView = {
  alwaysAsked: ['permanent-delete', 'conflict', 'protected'].map((id) => ({
    id,
    label: text(`core.confirm.always.${id}.label`),
    reason: text(`core.confirm.always.${id}.reason`),
    section: 'confirmations',
  })),
  file: 'loaded',
  notice: null,
  readOnly: false,
  sections: [
    {
      description: text('core.setting.section.general.description'),
      editor: null,
      id: 'general',
      kind: 'core',
      title: text('core.setting.section.general.title'),
    },
    {
      description: text('core.setting.section.confirmations.description'),
      editor: null,
      id: 'confirmations',
      kind: 'core',
      title: text('core.setting.section.confirmations.title'),
    },
    {
      description: text('demo.module.description'),
      editor: null,
      id: 'module.demo',
      kind: 'module',
      title: text('demo.module.name'),
    },
  ],
  settings: [
    {
      description: text('core.ui.theme.description'),
      key: 'core.ui.theme',
      kind: { kind: 'choice', options: ['modern'] },
      label: text('core.ui.theme.label'),
      options: [{ label: text('core.ui.theme.option.modern'), value: 'modern' }],
      problem: null,
      section: 'general',
      shown: true,
      value: 'modern',
    },
    {
      description: text('core.ui.locale.description'),
      key: 'core.ui.locale',
      kind: { kind: 'choice', options: ['system', 'en'] },
      label: text('core.ui.locale.label'),
      options: [
        { label: text('core.ui.locale.option.system'), value: 'system' },
        { label: text('core.ui.locale.option.en'), value: 'en' },
      ],
      problem: null,
      section: 'general',
      shown: true,
      value: 'system',
    },
    {
      description: text('core.ui.divider.description'),
      key: 'core.ui.divider',
      kind: { kind: 'number', max: 800, min: 200 },
      label: text('core.ui.divider.label'),
      options: [],
      problem: null,
      section: 'panels',
      shown: false,
      value: 500,
    },
    {
      description: text('core.confirm.trash.description'),
      key: 'core.confirm.trash',
      kind: { kind: 'toggle' },
      label: text('core.confirm.trash.label'),
      options: [],
      problem: null,
      section: 'confirmations',
      shown: true,
      value: true,
    },
    {
      description: text('core.confirm.copy.description'),
      key: 'core.confirm.copy',
      kind: { kind: 'toggle' },
      label: text('core.confirm.copy.label'),
      options: [],
      problem: null,
      section: 'confirmations',
      shown: true,
      value: true,
    },
    {
      description: text('core.confirm.move.description'),
      key: 'core.confirm.move',
      kind: { kind: 'toggle' },
      label: text('core.confirm.move.label'),
      options: [],
      problem: null,
      section: 'confirmations',
      shown: true,
      value: true,
    },
    {
      description: text('core.confirm.drop.description'),
      key: 'core.confirm.drop',
      kind: { kind: 'toggle' },
      label: text('core.confirm.drop.label'),
      options: [],
      problem: null,
      section: 'confirmations',
      shown: true,
      value: true,
    },
    {
      description: text('demo.flag.description'),
      key: 'demo.flag',
      kind: { kind: 'toggle' },
      label: text('demo.flag.label'),
      options: [],
      problem: { code: 'wrong-type', text: text('core.setting.problem.wrong-type') },
      section: 'module.demo',
      shown: true,
      value: true,
    },
  ],
};

/** The settings of a file a newer version wrote: read-only, with the notice the core gives. */
export const readOnlySettingsView: SettingsView = {
  ...settingsView,
  file: 'newer-version',
  notice: { text: text('core.setting.file.read-only.text'), title: text('core.setting.file.newer-version.title') },
  readOnly: true,
};

export const moduleView: ModuleView = {
  body: { kind: 'text', text: text('demo.view.hello') },
  title: text('demo.view.title'),
};

export const progress: OperationProgress = {
  bytesDone: 10,
  bytesTotal: 100,
  current: 'a.txt',
  itemsDone: 1,
  itemsTotal: 4,
  phase: 'acting',
  secondsLeft: null,
};

export const operationTitle: Text = { args: { count: { kind: 'count', value: 4 } }, key: 'core.operation.title.copy' };

export const events = {
  actionFailed: { action: 'demo.peek', reason: text('demo.error.failed'), type: 'action-failed' },
  activePanelChanged: { panel: 'right', type: 'active-panel-changed' },
  agentCommand: {
    line: { details: ['left', 'docs'], number: 1, outcome: { kind: 'done' }, tool: text('core.agent.tool.open') },
    type: 'agent-command',
  },
  agentConnected: { agent: { dropped: 0, lines: [], place: 'real-disk', session: 1 }, type: 'agent-connected' },
  agentDisconnected: { session: 1, type: 'agent-disconnected' },
  breakdownChanged: { breakdown: breakdownView, type: 'breakdown-changed' },
  buttonsChanged: {
    buttons: {
      buttons: [
        {
          enabled: true,
          id: 1,
          label: '',
          runs: { kind: 'user-menu' },
          symbol: 'star',
          title: text('core.command.user-menu.name'),
        },
      ],
      setting: 'commands.button-bar',
      shown: true,
    },
    type: 'buttons-changed',
  },
  folderCompletions: {
    common: '~/Do',
    items: ['~/Documents/', '~/Downloads/'],
    question: 5,
    text: '~/Do',
    type: 'folder-completions',
  },
  functionKeysChanged: { functionKeys: 'media', type: 'function-keys-changed' },
  keymapChanged: {
    actions: [],
    keymap: [{ chord: { key: 'F4', modifiers: [] }, command: { kind: 'open-settings' } }],
    menu: { menus: [], user: [{ kind: 'separator' }] },
    type: 'keymap-changed',
  },
  localeChanged: { locale: 'ru', type: 'locale-changed' },
  menuActivated: { item: 'm3', type: 'menu-activated' },
  menuChanged: { menu: { menus: [], user: [{ kind: 'separator' }] }, type: 'menu-changed' },
  moduleShows: { content: moduleView, module: 'demo', type: 'module-shows', view: 7 },
  openFailed: { panel: 'left', reason: text('core.source.permission-denied'), type: 'open-failed' },
  operationFinished: {
    display: 'strip',
    operation: 3,
    outcome: { kind: 'done', report: { bytesDone: 100, dryRun: false, itemsDone: 4, lines: [] } },
    summary: {
      args: { count: { kind: 'count', value: 4 }, failed: { kind: 'count', value: 0 } },
      key: 'core.outcome.copy.done',
    },
    type: 'operation-finished',
  },
  operationProgress: { operation: 3, progress, type: 'operation-progress' },
  operationRefused: {
    display: 'dialog',
    operation: 3,
    outcome: { kind: 'refused', reason: text('core.operation.refused.same-folder') },
    summary: text('core.outcome.copy.refused'),
    type: 'operation-finished',
  },
  operationStarted: { kind: 'copy', operation: 3, title: operationTitle, type: 'operation-started' },
  panelChanged: {
    panel: 'left',
    type: 'panel-changed',
    view: { ...leftPanel, cursor: { entry: FILE_ENTRIES[0]?.id ?? 0, index: 2 } },
  },
  programFailed: { command: 1, reason: text('core.program.failed.not-found'), type: 'program-failed' },
  questionAsked: { question: formQuestion(5), type: 'question-asked' },
  questionClosed: { question: 5, type: 'question-closed' },
  quitConfirmed: { type: 'quit-confirmed' },
  themeChanged: { theme: 'dark', type: 'theme-changed' },
  viewClosed: { type: 'view-closed', view: 7 },
  zoneActFailed: { reason: text('core.disk.in-use'), type: 'zone-act-failed', zone: 4 },
  zonesChanged: { type: 'zones-changed', zones: [ZONE_STARTUP] },
} as const satisfies Record<string, Event>;

export const openView: OpenView = { content: moduleView, id: 7, module: 'demo' };

export const runningOperation: RunningOperation = { id: 3, kind: 'copy', progress, title: operationTitle };
