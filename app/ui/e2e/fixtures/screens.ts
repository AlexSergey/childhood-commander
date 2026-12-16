import type {
  Event,
  OperationOutcome,
  OperationProgress,
  OperationReport,
  OutcomeDisplay,
  PanelView,
  ReportLine,
  Snapshot,
  Text,
} from '../../src/ipc/bindings.generated';

import { bytes, PHONE_STORAGES, volumeZone, ZONE_LOCKED, ZONE_STARTUP, ZONES } from '../../src/test/fixtures';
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
  entry(31, 'file', LONGEST, { extension: 'txt', modified: 1_700_000_000, size: bytes(10) }),
  entry(32, 'file', EMOJI, { extension: 'png', modified: 1_700_000_000, size: bytes(2048) }),
  entry(33, 'file', RIGHT_TO_LEFT, { extension: 'txt', modified: 1_700_000_000, size: bytes(4096) }),
];

/** A path of 30 folders, deeper than the panel's row holds. */
export const DEEP_SEGMENTS = Array.from({ length: 30 }, (_, depth) => `folder-${depth + 1}`);

const withLeft = (left: PanelView): Snapshot => browseSnapshot({ left });

export const emptyFolder = (): Snapshot => withLeft(panelView({ entries: [] }));

export const failedFolder = (): Snapshot =>
  withLeft(panelView({ entries: [], listing: 'failed', parent: false, status: text('core.source.permission-denied') }));

/** A phone that shows no storage, after the disk and the volume. */
export const phoneNotReady = (): Snapshot => {
  const snapshot = browseSnapshot();

  return { ...snapshot, zones: [...snapshot.zones, ZONE_LOCKED] };
};

/** A volume of each kind after the startup disk, the card read only. */
export const volumeKinds = (): Snapshot => ({
  ...browseSnapshot(),
  zones: [
    ZONE_STARTUP,
    volumeZone(2, 'Data', 'internal'),
    volumeZone(3, 'Work', 'external'),
    volumeZone(4, 'CARD', 'removable', true),
    volumeZone(5, 'Share', 'network'),
    volumeZone(6, 'Image', 'disk-image'),
  ],
});

/**
 * A share that does not answer in the active left panel, its rows not current: a selected file, a hidden one, the cursor
 * on a folder. The right panel is at home.
 */
export const silentShare = (): Snapshot => {
  const entries = [DOCUMENTS, PHOTOS, entry(60, 'file', '.index', { hidden: true, size: bytes(64) })];
  const chosen = [...entries, { ...NOTES, selected: true }, README];
  const status = text('core.panel.summary', {
    count: { kind: 'count', value: chosen.length },
    selected: { kind: 'count', value: 1 },
  });
  const notice = text('core.source.not-answering');
  const left = panelView({ cursor: DOCUMENTS.id, entries: chosen, segments: [], stale: true, status, zone: 5 });

  return {
    ...browseSnapshot({ left: { ...left, space: null } }),
    zones: [...ZONES, { ...volumeZone(5, 'Share', 'network'), notice }],
  };
};

/** One phone with a long name and two storages, after the disk and the volume. */
export const phoneStorages = (): Snapshot => {
  const snapshot = browseSnapshot();

  return { ...snapshot, zones: [...snapshot.zones, ...PHONE_STORAGES] };
};

/** The core's answer to opening it: the reason, the panel unchanged. */
export const phoneRefused: Event = { panel: 'left', reason: text('core.source.locked'), type: 'open-failed' };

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

/**
 * A folder and a file selected in the active left panel, its cursor on `cursor` (a folder that is not selected by
 * default), and a cursor in the inactive right panel.
 */
export const selection = (cursor: number = DOCUMENTS.id): Snapshot => {
  const chosen = [DOCUMENTS, { ...PHOTOS, selected: true }, { ...NOTES, selected: true }, README];
  const status = text('core.panel.summary', {
    count: { kind: 'count', value: chosen.length },
    selected: { kind: 'count', value: 2 },
  });

  return browseSnapshot({
    left: panelView({ cursor, entries: chosen, status }),
    right: panelView({ cursor: NOTES.id, entries: [DOCUMENTS, PHOTOS, NOTES, README], zone: 2 }),
  });
};

/** As `selection`, the left cursor on the selected `notes`. */
export const selectionUnderCursor = (): Snapshot => selection(NOTES.id);

/**
 * The left panel while sizing: `Documents` counting, `Photos` counted but partial and selected, the status at least.
 */
export const countingSizes = (): Snapshot => {
  const entries = [
    { ...DOCUMENTS, size: { kind: 'counting' as const } },
    { ...PHOTOS, selected: true, size: { bytes: 2_048_000, kind: 'counted' as const, partial: true } },
    NOTES,
    README,
  ];
  const status = text('core.panel.summary.at-least', {
    count: { kind: 'count', value: entries.length },
    selected: { kind: 'count', value: 1 },
    size: { kind: 'size', value: 2_048_000 },
  });

  return browseSnapshot({ left: { ...panelView({ cursor: DOCUMENTS.id, entries, status }), selected: 1 } });
};

// The operations of the screens: a copy of eight items, operation 3, its events as the core sends them.

const OPERATION = 3;
const ITEMS = 8;

const counted = (key: string, args: Record<string, number>): Text =>
  text(key, Object.fromEntries(Object.entries(args).map(([name, value]) => [name, { kind: 'count', value }])));

/** `operation-started` of the copy, titled by the core. */
export const operationStarted: Event = {
  kind: 'copy',
  operation: OPERATION,
  title: counted('core.operation.title.copy', { count: ITEMS }),
  type: 'operation-started',
};

const progressed = (progress: OperationProgress): Event => ({
  operation: OPERATION,
  progress,
  type: 'operation-progress',
});

/** The copy while the engine counts what it is to do. */
export const operationPlanning: readonly Event[] = [
  operationStarted,
  progressed({
    bytesDone: 0,
    bytesTotal: null,
    current: null,
    itemsDone: 0,
    itemsTotal: null,
    phase: 'planning',
    secondsLeft: null,
  }),
];

/** The copy three items into eight: its start, then its progress. */
export const operationRunning: readonly Event[] = [
  operationStarted,
  progressed({
    bytesDone: 3000,
    bytesTotal: 8000,
    current: 'notes.txt',
    itemsDone: 3,
    itemsTotal: ITEMS,
    phase: 'acting',
    secondsLeft: 5,
  }),
];

/** The copy in a large file, the bytes counted and the time left known. */
export const operationCopying: readonly Event[] = [
  operationStarted,
  progressed({
    bytesDone: 1_200_000_000,
    bytesTotal: 3_400_000_000,
    current: 'holiday.mov',
    itemsDone: 2,
    itemsTotal: ITEMS,
    phase: 'acting',
    secondsLeft: 150,
  }),
];

const named = (key: string, name: string, more: Text['args'] = {}): Text =>
  text(key, { name: { kind: 'text', value: name }, ...more });

const report = (itemsDone: number, lines: readonly ReportLine[] = [], dryRun = false): OperationReport => ({
  bytesDone: itemsDone * 1000,
  dryRun,
  itemsDone,
  lines: [...lines],
});

// The core's summary of the copy's end (`core::summary`): the items done and the failed lines, none for a refusal.
const summaryOf = (outcome: OperationOutcome): Text =>
  outcome.kind === 'refused'
    ? text('core.outcome.copy.refused')
    : counted(`core.outcome.copy.${outcome.kind}`, {
        count: outcome.report.itemsDone,
        failed: outcome.report.lines.filter((line) => line.kind === 'failed').length,
      });

// Where the core shows the end (`OperationOutcome::display`): the strip unless a fixture says otherwise.
const finishedEvent = (outcome: OperationOutcome, display: OutcomeDisplay = 'strip'): Event => ({
  display,
  operation: OPERATION,
  outcome,
  summary: summaryOf(outcome),
  type: 'operation-finished',
});

const finished = (outcome: OperationOutcome, display: OutcomeDisplay = 'strip'): readonly Event[] => [
  operationStarted,
  finishedEvent(outcome, display),
];

/** The copy done, nothing to report. */
export const outcomeDone = finished({ kind: 'done', report: report(ITEMS) });

/** The copy done with a skipped item and one copied without some of its metadata. */
export const outcomeWarning = finished({
  kind: 'done',
  report: report(7, [
    { kind: 'skipped', text: named('core.report.skipped.answered', 'notes.txt') },
    {
      kind: 'kept-partly',
      text: named('core.report.kept-partly', 'holiday.mov', {
        lost: { kind: 'list', value: [text('core.metadata.tags'), text('core.metadata.acl')] },
      }),
    },
  ]),
});

/** The copy stopped: its place went away, after an item that did not fit. */
export const outcomeFailed = finished({
  kind: 'failed',
  reason: text('core.operation.zone-gone'),
  report: report(2, [{ kind: 'failed', text: named('core.report.failed.no-space', 'holiday.mov') }]),
});

/** The copy cancelled at its question, nothing done: the core ends it with its outcome all the same. */
export const cancelledAtItsQuestion: Event = finishedEvent({ kind: 'cancelled', report: report(0) });

/** The copy cancelled after three items. */
export const outcomeCancelled = finished({ kind: 'cancelled', report: report(3) });

/** The copy checked in a development build outside a sandbox: nothing written. */
export const outcomeDryRun = finished({ kind: 'done', report: report(ITEMS, [], true) });

/** The copy refused before it started: the items are already in that folder; told in a dialog. */
export const outcomeRefused = finished(
  { kind: 'refused', reason: text('core.operation.refused.same-folder') },
  'dialog',
);
