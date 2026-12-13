import { act, renderHook } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import type { OperationOutcome, OperationReport, OutcomeDisplay, ReportLine } from '../ipc/bindings.generated';

import { createCoreStore } from '../state/store';
import { coreWrapper } from '../test/core-wrapper';
import { events } from '../test/fixtures';
import { useOutcome } from './use-outcome';

const named = (key: string, name: string): ReportLine['text'] => ({
  args: { name: { kind: 'text', value: name } },
  key,
});

const skipped: ReportLine = { kind: 'skipped', text: named('core.report.skipped.answered', 'a.txt') };
const keptPartly: ReportLine = {
  kind: 'kept-partly',
  text: {
    args: {
      lost: { kind: 'list', value: [{ args: {}, key: 'core.metadata.tags' }] },
      name: { kind: 'text', value: 'b.txt' },
    },
    key: 'core.report.kept-partly',
  },
};
const noSpace: ReportLine = { kind: 'failed', text: named('core.report.failed.no-space', 'c.mov') };

const report = (over: Partial<OperationReport> = {}): OperationReport => ({
  bytesDone: 0,
  dryRun: false,
  itemsDone: 2,
  lines: [],
  ...over,
});

// The store after operation `id` ended with `outcome`, its summary the copy's for that end, shown where `display` says.
type Ended = {
  readonly display?: OutcomeDisplay;
  readonly id?: number;
  readonly store?: ReturnType<typeof createCoreStore>;
};

const ended = (
  outcome: OperationOutcome,
  { display = 'strip', id = 3, store = createCoreStore() }: Ended = {},
): ReturnType<typeof createCoreStore> => {
  store.dispatch({
    display,
    operation: id,
    outcome,
    summary: {
      args: outcome.kind === 'refused' ? {} : { count: { kind: 'count', value: outcome.report.itemsDone } },
      key: `core.outcome.copy.${outcome.kind}`,
    },
    type: 'operation-finished',
  });

  return store;
};

const render = (
  store: ReturnType<typeof createCoreStore>,
): ReturnType<typeof renderHook<ReturnType<typeof useOutcome>, unknown>> =>
  renderHook(() => useOutcome(), { wrapper: coreWrapper(store) });

describe('useOutcome', () => {
  describe('negative cases', () => {
    it('is null before any run', () => {
      expect(render(createCoreStore()).result.current).toBeNull();
    });

    it('a refused outcome is refused and shows its reason', () => {
      const store = ended({
        kind: 'refused',
        reason: { args: {}, key: 'core.operation.refused.same-folder' },
      });

      expect(render(store).result.current).toMatchObject({
        dryRun: null,
        lines: [
          {
            kind: 'refused',
            label: 'Refused',
            text: 'The items are already in that folder; use Copy as to copy under a new name.',
          },
        ],
        linesOpen: true,
        summary: 'Nothing was copied.',
        tone: 'refused',
      });
    });

    it('a closed outcome stays closed until another operation ends', () => {
      const store = ended({ kind: 'done', report: report() });
      const { result } = render(store);

      act(() => {
        result.current?.close();
      });

      expect(result.current).toBeNull();

      act(() => {
        ended({ kind: 'done', report: report({ itemsDone: 1 }) }, { id: 4, store });
      });

      expect(result.current?.summary).toBe('Copied 1 item.');
    });

    it("the next operation's start hides it", () => {
      const store = ended({ kind: 'done', report: report() });
      const { result } = render(store);

      act(() => {
        store.dispatch({ ...events.operationStarted, operation: 4 });
      });

      expect(result.current).toBeNull();
    });

    it('a failed outcome is failed and its reason comes first', () => {
      const store = ended({
        kind: 'failed',
        reason: { args: {}, key: 'core.operation.zone-gone' },
        report: report({ lines: [noSpace] }),
      });

      expect(render(store).result.current).toMatchObject({
        lines: [
          { kind: 'failed', label: 'Failed', text: 'The place of the operation is gone.' },
          { kind: 'failed', label: 'Failed', text: '“c.mov” did not fit on the disk.' },
        ],
        linesOpen: true,
        tone: 'failed',
      });
    });
  });

  describe('positive cases', () => {
    it("carries the core's display: a refusal in a dialog, a success in the strip", () => {
      const refused = ended(
        { kind: 'refused', reason: { args: {}, key: 'core.operation.refused.same-folder' } },
        { display: 'dialog' },
      );

      expect(render(refused).result.current?.display).toBe('dialog');
      expect(render(ended({ kind: 'done', report: report() })).result.current?.display).toBe('strip');
    });

    it('a done report without lines is done', () => {
      expect(render(ended({ kind: 'done', report: report() })).result.current).toMatchObject({
        dryRun: null,
        lines: [],
        linesOpen: false,
        summary: 'Copied 2 items.',
        tone: 'done',
      });
    });

    it('a done report with lines is a warning and lists them in order', () => {
      const store = ended({ kind: 'done', report: report({ lines: [skipped, keptPartly] }) });

      expect(render(store).result.current).toMatchObject({
        lines: [
          { kind: 'skipped', label: 'Skipped', text: '“a.txt” was skipped.' },
          { kind: 'kept-partly', label: 'Kept in part', text: '“b.txt” was copied without its Finder tags.' },
        ],
        linesOpen: false,
        tone: 'warning',
      });
    });

    it('an item deleted permanently instead of the Trash is a warning line of its own', () => {
      const deleted: ReportLine = {
        kind: 'deleted-permanently',
        text: named('core.report.deleted-permanently', 'd.txt'),
      };
      const store = ended({ kind: 'done', report: report({ lines: [deleted] }) });

      expect(render(store).result.current).toMatchObject({
        lines: [
          {
            kind: 'deleted-permanently',
            label: 'Deleted permanently',
            text: '“d.txt” was deleted permanently: the Trash could not take it.',
          },
        ],
        tone: 'warning',
      });
    });

    it('an item done with something to look at beside it is a note', () => {
      const note: ReportLine = {
        kind: 'note',
        text: named('core.report.skipped.answered', 'a.txt'),
      };

      expect(render(ended({ kind: 'done', report: report({ lines: [note] }) })).result.current).toMatchObject({
        lines: [{ kind: 'note', label: 'Note', text: '“a.txt” was skipped.' }],
        tone: 'warning',
      });
    });

    it("a dry run adds the core's note", () => {
      const store = ended({ kind: 'done', report: report({ dryRun: true }) });

      expect(render(store).result.current?.dryRun).toBe('A dry run: everything was checked and nothing was changed.');
    });

    it('a cancelled report keeps its lines', () => {
      const store = ended({ kind: 'cancelled', report: report({ itemsDone: 1, lines: [skipped] }) });

      expect(render(store).result.current).toMatchObject({
        lines: [{ kind: 'skipped', label: 'Skipped', text: '“a.txt” was skipped.' }],
        linesOpen: false,
        summary: 'Cancelled after 1 item.',
        tone: 'cancelled',
      });
    });
  });
});
