import type {
  AppInfo,
  Dictionary,
  EntryView,
  Event,
  ModuleView,
  OperationProgress,
  PanelView,
  SettingsView,
  Snapshot,
  Text,
  ZoneView,
} from '../ipc/bindings.generated';
import type { OpenView, RunningOperation } from '../state/core-state';

// What the core would send in a test: a two-panel snapshot and the events that follow it.

export const text = (key: string): Text => ({ args: {}, key });

export const ZONE_STARTUP: ZoneView = {
  id: 1,
  kind: 'startup-disk',
  name: 'Macintosh HD',
  space: { free: 400_000, total: 1_000_000 },
};

export const ZONES: readonly ZoneView[] = [ZONE_STARTUP, { id: 2, kind: 'volume', name: 'Backup', space: null }];

const entryView = (
  id: number,
  kind: EntryView['kind'],
  name: string,
  size: null | number,
  over: Partial<EntryView> = {},
): EntryView => ({ extension: null, hidden: false, id, kind, modified: null, name, selected: false, size, ...over });

/** The row `..` of a folder below its zone's root. */
export const PARENT_ENTRY: EntryView = entryView(9, 'parent', '..', null);

export const FOLDER_ENTRY: EntryView = entryView(10, 'folder', 'Documents', null);

export const FILE_ENTRIES: readonly EntryView[] = [
  entryView(11, 'file', 'notes.txt', 120, { extension: 'txt', modified: 86_400 + 13 * 3600 + 300 }),
  entryView(12, 'file', 'photo.png', 4096, { extension: 'png', hidden: true }),
];

export const leftPanel: PanelView = {
  cursor: { entry: FOLDER_ENTRY.id, index: 1 },
  folder: { segments: ['Users', 'me'] },
  listing: 'ready',
  rows: { entries: [PARENT_ENTRY, FOLDER_ENTRY, ...FILE_ENTRIES], first: 0 },
  selected: 0,
  sort: { direction: 'ascending', key: 'name' },
  space: ZONE_STARTUP.space,
  status: { args: { count: { kind: 'count', value: 4 } }, key: 'core.files.count' },
  total: 4,
  zone: 1,
};

export const rightPanel: PanelView = {
  ...leftPanel,
  cursor: null,
  folder: { segments: [] },
  rows: { entries: [], first: 0 },
  status: text('core.files.empty'),
  total: 0,
  zone: 2,
};

export const snapshot: Snapshot = {
  actions: [],
  active: 'left',
  keymap: [{ chord: { key: ',', modifiers: ['command'] }, command: { kind: 'open-settings' } }],
  left: leftPanel,
  locale: 'en',
  right: rightPanel,
  theme: 'modern',
  zones: [...ZONES],
};

export const dictionary: Dictionary = {
  'core.files.count.one': '{count} file',
  'core.files.count.other': '{count} files',
  'core.files.empty': 'Empty',
  'core.setting.problem.wrong-type': 'The stored value has the wrong type',
  'core.ui.divider.label': 'Divider position',
  'core.ui.locale.label': 'Language',
  'core.ui.locale.option.en': 'English',
  'core.ui.locale.option.system': 'System',
  'core.ui.theme.label': 'Theme',
  'core.ui.theme.option.modern': 'Modern',
  'demo.flag.label': 'Demo flag',
};

/** The words of the demo module's texts, for tests that draw them. */
export const demoDictionary: Dictionary = {
  'demo.error.failed': 'The demo failed',
  'demo.view.hello': 'Hello from the demo',
  'demo.view.title': 'Demo',
};

export const appInfo: AppInfo = { name: 'Childhood Commander', version: '1.0.0' };

/** The settings the core reports at start: theme, locale, the hidden divider and a toggle with a problem. */
export const settingsView: SettingsView = {
  file: 'loaded',
  settings: [
    {
      key: 'core.ui.theme',
      kind: { kind: 'choice', options: ['modern'] },
      label: text('core.ui.theme.label'),
      options: [{ label: text('core.ui.theme.option.modern'), value: 'modern' }],
      problem: null,
      shown: true,
      value: 'modern',
    },
    {
      key: 'core.ui.locale',
      kind: { kind: 'choice', options: ['system', 'en'] },
      label: text('core.ui.locale.label'),
      options: [
        { label: text('core.ui.locale.option.system'), value: 'system' },
        { label: text('core.ui.locale.option.en'), value: 'en' },
      ],
      problem: null,
      shown: true,
      value: 'system',
    },
    {
      key: 'core.ui.divider',
      kind: { kind: 'number', max: 800, min: 200 },
      label: text('core.ui.divider.label'),
      options: [],
      problem: null,
      shown: false,
      value: 500,
    },
    {
      key: 'demo.flag',
      kind: { kind: 'toggle' },
      label: text('demo.flag.label'),
      options: [],
      problem: { code: 'wrong-type', text: text('core.setting.problem.wrong-type') },
      shown: true,
      value: true,
    },
  ],
};

export const moduleView: ModuleView = {
  body: { kind: 'text', text: text('demo.view.hello') },
  title: text('demo.view.title'),
};

export const progress: OperationProgress = { bytesDone: 10, bytesTotal: 100, itemsDone: 1, itemsTotal: 4 };

export const events = {
  actionFailed: { action: 'demo.peek', reason: text('demo.error.failed'), type: 'action-failed' },
  activePanelChanged: { panel: 'right', type: 'active-panel-changed' },
  localeChanged: { locale: 'ru', type: 'locale-changed' },
  moduleShows: { content: moduleView, module: 'demo', type: 'module-shows', view: 7 },
  openFailed: { panel: 'left', reason: text('core.source.permission-denied'), type: 'open-failed' },
  operationFinished: {
    operation: 3,
    outcome: { kind: 'done', report: { failures: [], itemsDone: 4 } },
    type: 'operation-finished',
  },
  operationProgress: { operation: 3, progress, type: 'operation-progress' },
  panelChanged: {
    panel: 'left',
    type: 'panel-changed',
    view: { ...leftPanel, cursor: { entry: FILE_ENTRIES[0]?.id ?? 0, index: 2 } },
  },
  themeChanged: { theme: 'dark', type: 'theme-changed' },
  viewClosed: { type: 'view-closed', view: 7 },
  zonesChanged: { type: 'zones-changed', zones: [ZONE_STARTUP] },
} as const satisfies Record<string, Event>;

export const openView: OpenView = { content: moduleView, id: 7, module: 'demo' };

export const runningOperation: RunningOperation = { id: 3, progress };
