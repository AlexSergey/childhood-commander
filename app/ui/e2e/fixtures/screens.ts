import type { Event, PanelView, Snapshot, Text } from '../../src/ipc/bindings.generated';

import { browseSnapshot, DOCUMENTS, entry, HOME, NOTES, panelView, PHOTOS, README, text } from './browse';
import { HUGE, hugeRow } from './huge-folder';

// The states of the screens of the design, each as the snapshot the core would send at start. A failed panel and a
// panel at its first listing hold no rows, not even the parent row.

const WHOLE = 255;

// Exactly 255 characters with the extension, the longest name a folder holds.
const LONGEST = `${'x'.repeat(WHOLE - '.txt'.length)}.txt`;
const EMOJI = `${'🎉 party 📸 '.repeat(8)}.png`;
// Hebrew: a long right-to-left name with a Latin extension.
const RIGHT_TO_LEFT = `${'מסמך חשוב מאוד '.repeat(6)}.txt`;

/** Names that do not fit a row: a 255-character name, one with emoji, a right-to-left one. */
export const LONG_NAMES = [
  entry(31, 'file', LONGEST, { extension: 'txt', modified: 1_700_000_000, size: 10 }),
  entry(32, 'file', EMOJI, { extension: 'png', modified: 1_700_000_000, size: 2048 }),
  entry(33, 'file', RIGHT_TO_LEFT, { extension: 'txt', modified: 1_700_000_000, size: 4096 }),
];

/** A path of 30 folders, deeper than the panel's row holds. */
export const DEEP_SEGMENTS = Array.from({ length: 30 }, (_, depth) => `folder-${depth + 1}`);

const withLeft = (left: PanelView): Snapshot => browseSnapshot({ left });

export const emptyFolder = (): Snapshot => withLeft(panelView({ entries: [] }));

export const failedFolder = (): Snapshot =>
  withLeft(panelView({ entries: [], listing: 'failed', parent: false, status: text('core.source.permission-denied') }));

export const loadingFolder = (): Snapshot =>
  withLeft(panelView({ entries: [], listing: 'loading', parent: false, status: text('core.panel.loading') }));

export const longNames = (): Snapshot =>
  withLeft(
    panelView({ cursor: LONG_NAMES[0]?.id ?? null, entries: LONG_NAMES, segments: [...HOME, ...DEEP_SEGMENTS] }),
  );

/** The huge folder as the left panel's view, the cursor on row `at`; only the rows around the cursor are in it. */
export const hugeView = (at: number): PanelView => {
  const first = Math.max(0, at - 16);

  return {
    ...panelView({ entries: [], segments: [] }),
    cursor: { entry: hugeRow(at).id, index: at },
    rows: { entries: Array.from({ length: 33 }, (_, offset) => hugeRow(first + offset)), first },
    status: text('core.panel.summary', {
      count: { kind: 'count', value: HUGE.total },
      selected: { kind: 'count', value: 0 },
    }),
    total: HUGE.total,
  };
};

export const hugeFolder = (at: number): Snapshot => browseSnapshot({ left: hugeView(at) });

/** Two folders and a file selected in the active left panel; the cursor on a folder, and one in the inactive right panel. */
export const selection = (): Snapshot => {
  const chosen = [DOCUMENTS, { ...PHOTOS, selected: true }, { ...NOTES, selected: true }, README];
  const status = text('core.panel.summary', {
    count: { kind: 'count', value: chosen.length },
    selected: { kind: 'count', value: 2 },
  });

  return browseSnapshot({
    left: panelView({ cursor: DOCUMENTS.id, entries: chosen, status }),
    right: panelView({ cursor: NOTES.id, entries: [DOCUMENTS, PHOTOS, NOTES, README], zone: 2 }),
  });
};

const named = (value: string): Text => text('demo.peek.item', { name: { kind: 'text', value } });

/** A confirmation the core asks, naming the items; a plain one has a primary button, a dangerous one a red one. */
export const confirmation = (tone: 'danger' | 'normal'): Event => ({
  content: {
    body: {
      confirm: text('demo.confirm.confirm'),
      items: [named('Photos'), named('notes.txt')],
      kind: 'confirm',
      question: text('demo.confirm.question'),
      tone,
    },
    title: text('demo.confirm.title'),
  },
  module: 'demo',
  type: 'module-shows',
  view: 8,
});

/** An operation three items into eight. */
export const operationRunning: Event = {
  operation: 3,
  progress: { bytesDone: 3000, bytesTotal: 8000, itemsDone: 3, itemsTotal: 8 },
  type: 'operation-progress',
};
