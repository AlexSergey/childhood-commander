import type {
  AppInfo,
  Dictionary,
  EntryView,
  Event,
  ModuleView,
  OperationProgress,
  PanelView,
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

export const FOLDER_ENTRY: EntryView = { id: 10, kind: 'folder', name: 'Documents', size: null };

export const FILE_ENTRIES: readonly EntryView[] = [
  { id: 11, kind: 'file', name: 'notes.txt', size: 120 },
  { id: 12, kind: 'file', name: 'photo.png', size: 4096 },
];

export const leftPanel: PanelView = {
  cursor: FOLDER_ENTRY.id,
  entries: [FOLDER_ENTRY, ...FILE_ENTRIES],
  folder: { segments: ['Users', 'me'] },
  listing: 'ready',
  selected: [],
  sort: { direction: 'ascending', key: 'name' },
  space: ZONE_STARTUP.space,
  status: text('core.files.count'),
  zone: 1,
};

export const rightPanel: PanelView = {
  ...leftPanel,
  cursor: null,
  entries: [],
  folder: { segments: [] },
  status: text('core.files.empty'),
  zone: 2,
};

export const snapshot: Snapshot = {
  actions: [],
  active: 'left',
  keymap: [],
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
};

/** The words of the demo module's texts, for tests that draw them. */
export const demoDictionary: Dictionary = {
  'demo.error.failed': 'The demo failed',
  'demo.view.hello': 'Hello from the demo',
  'demo.view.title': 'Demo',
};

export const appInfo: AppInfo = { name: 'Childhood Commander', version: '1.0.0' };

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
  operationFinished: {
    operation: 3,
    outcome: { kind: 'done', report: { failures: [], itemsDone: 4 } },
    type: 'operation-finished',
  },
  operationProgress: { operation: 3, progress, type: 'operation-progress' },
  panelChanged: { panel: 'left', type: 'panel-changed', view: { ...leftPanel, cursor: FILE_ENTRIES[0]?.id ?? null } },
  themeChanged: { theme: 'dark', type: 'theme-changed' },
  viewClosed: { type: 'view-closed', view: 7 },
  zonesChanged: { type: 'zones-changed', zones: [ZONE_STARTUP] },
} as const satisfies Record<string, Event>;

export const openView: OpenView = { content: moduleView, id: 7, module: 'demo' };

export const runningOperation: RunningOperation = { id: 3, progress };
