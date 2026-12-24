import { act, fireEvent, renderHook, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';

import type { FindState, TableBody, ViewerRequest, ViewerView } from '../ipc/bindings.generated';

import { calls, mockCore, refuse } from '../ipc/mock';
import { coreWrapper, storeWith } from '../test/core-wrapper';
import { snapshot, tableRows, tableView, text, textBody, viewerView } from '../test/fixtures';
import { createAskNumbers } from './ask-numbers';
import { useTable } from './use-table';
import { useViewer } from './use-viewer';
import { useViewerKeys } from './use-viewer-keys';

type Model = NonNullable<Tabled['model']>;
type Mounted = {
  readonly model: () => Model;
  readonly result: { readonly current: Tabled };
  readonly show: (view: null | ViewerView, paused?: boolean) => void;
};

type Tabled = ReturnType<typeof useTable>;

/** 256 rows of 10 000 from `first`. */
const windowOf = (first: number, over: Partial<TableBody> = {}): Partial<TableBody> => ({
  first,
  rows: tableRows(first, 256),
  total: 10_000,
  ...over,
});

const mounted = (view: null | ViewerView = tableView(windowOf(0))): Mounted => {
  const store = storeWith({ ...snapshot, viewer: view });
  const numbers = createAskNumbers();
  const { rerender, result } = renderHook(
    (props: { readonly paused: boolean; readonly view: null | ViewerView }) =>
      useTable(props.view, props.paused, numbers),
    { initialProps: { paused: false, view }, wrapper: coreWrapper(store) },
  );

  return {
    model: (): Model => {
      if (result.current.model === null) {
        throw new Error('no table');
      }

      return result.current.model;
    },
    result,
    show: (next, paused = false): void => {
      rerender({ paused, view: next });
    },
  };
};

const requests = (): readonly ViewerRequest[] =>
  calls().map(({ args }) => (args as { readonly request: ViewerRequest }).request);
const showOf = (asked: number, row: number, fills = false): object => ({
  asked,
  at: { kind: 'row', row },
  before: 96,
  fills,
  kind: 'show',
  viewer: 1,
});
const press = (key: string, init: KeyboardEventInit = {}): boolean =>
  !fireEvent.keyDown(document.body, { key, ...init });
const flush = (): Promise<void> => act(() => Promise.resolve());
const accepts = (): void => {
  mockCore({ viewer: () => null });
};
const finding = (state: FindState): Pick<ViewerView, 'find'> => ({
  find: { query: { how: 'text', matchCase: false, text: 'x', wholeWords: false }, state },
});
const foundAt = (offset: number): FindState => ({ column: 0, kind: 'found', offset, to: { column: 0, offset } });

afterEach(() => {
  document.body.replaceChildren();
});

describe('useTable', () => {
  describe('negative cases', () => {
    it('is null without a table', () => {
      expect(mounted(null).result.current.model).toBeNull();
      expect(mounted(viewerView).result.current.model).toBeNull();
      expect(mounted(viewerView).result.current.chosen()).toBeNull();
    });

    it('asks for no row it holds', async () => {
      accepts();
      const { model } = mounted();

      act(() => {
        model().showRows(0, 20);
        model().showRows(150, 20);
      });
      await flush();

      expect(requests()).toEqual([]);
    });

    it('an empty table has no cursor', () => {
      const { model, result } = mounted(tableView());

      act(() => {
        model().point(0, 0);
      });
      press('ArrowDown');

      expect(model().cursor).toBeNull();
      expect(result.current.chosen()).toBeNull();
    });

    it('asks for one window at a time, and not again for what was refused', async () => {
      mockCore({ viewer: () => refuse('unknown-viewer', text('core.error.unknown-viewer')) });
      const { model, show } = mounted();
      accepts();

      act(() => {
        model().showRows(3_000, 20);
        model().showRows(5_000, 20);
      });
      await flush();
      expect(requests()).toEqual([showOf(1, 3_000)]);
      show(tableView(windowOf(2_904, { answers: 1 })));
      await flush();

      expect(requests()).toEqual([showOf(1, 3_000), showOf(2, 5_000)]);
    });

    it('a cursor at an edge stays in the table', () => {
      const { model } = mounted(tableView({ rows: tableRows(0, 2) }));

      press('ArrowUp');
      press('ArrowLeft');
      press('ArrowLeft');
      expect(model().cursor).toEqual({ at: 0, column: null });
      press('PageDown');
      press('ArrowDown');
      press('ArrowRight');
      press('ArrowRight');
      press('ArrowRight');

      expect(model().cursor).toEqual({ at: 1, column: 1 });
    });

    it('no key moves it while a sheet is over it, with a modifier, or in another mode', () => {
      const { model, show } = mounted();

      expect(press('ArrowDown', { metaKey: true })).toBe(false);
      expect(press('ArrowDown', { altKey: true })).toBe(false);
      expect(press('a')).toBe(false);
      show(tableView(windowOf(0)), true);
      expect(press('ArrowDown')).toBe(false);
      expect(model().cursor).toEqual({ at: 0, column: 0 });
      show(viewerView);

      expect(press('ArrowDown')).toBe(false);
    });

    it('a place found that the user left since is not gone to', async () => {
      accepts();
      const { model, result, show } = mounted();
      act(() => {
        model().showRows(0, 20);
      });
      const { asked } = result.current.beginFind(true);
      press('ArrowDown');

      show({ ...tableView(windowOf(4_904, { answers: asked, gone: asked })), ...finding(foundAt(5_000)) });
      await flush();

      expect(model().cursor).toEqual({ at: 1, column: 0 });
      // The rows it is at are asked for again.
      expect(requests().at(-1)).toEqual(showOf(3, 0));
    });

    it('no row of the order before stays beside those of a new one', async () => {
      accepts();
      const { model, show } = mounted();
      act(() => {
        model().showRows(90, 20);
        model().columns[1]?.sortBy();
      });
      // The user goes on, so the view stays where it is.
      press('ArrowDown');
      await flush();

      const rows = tableRows(5_000, 5);
      show(tableView({ answers: 2, first: 100, rows, sort: { column: 1, descending: false }, total: 10_000 }));

      expect([90, 99, 100, 104, 105].map((at) => model().rowAt(at)?.number ?? null)).toEqual([
        null,
        null,
        5_001,
        5_005,
        null,
      ]);
    });

    it('after a sort that the user left nothing is copied until the row under the cursor is there', async () => {
      accepts();
      const { model, result, show } = mounted();
      const sort = { column: 1, descending: false };
      act(() => {
        model().showRows(90, 20);
        model().point(95, 0);
        model().columns[1]?.sortBy();
      });
      press('ArrowDown');
      await flush();
      expect(result.current.chosen()).toEqual({ column: 0, kind: 'cell', row: 96 });

      show(tableView({ answers: 2, first: 100, rows: tableRows(5_000, 5), sort, total: 10_000 }));
      expect(model().cursor).toEqual({ at: 96, column: 0 });
      expect(result.current.chosen()).toBeNull();
      show(tableView({ answers: 3, first: 90, rows: tableRows(7_000, 10), sort, total: 10_000 }));

      expect(result.current.chosen()).toEqual({ column: 0, kind: 'cell', row: 7_006 });
    });

    it('rows of an older request end no wait for those asked for', async () => {
      accepts();
      const { model, show } = mounted();
      act(() => {
        model().showRows(3_000, 20);
      });

      show(tableView(windowOf(0)));
      act(() => {
        model().showRows(5_000, 20);
      });
      await flush();
      expect(requests()).toEqual([showOf(1, 3_000)]);
      show(tableView(windowOf(2_904, { answers: 1 })));
      await flush();

      expect(requests()).toEqual([showOf(1, 3_000), showOf(2, 5_000)]);
    });

    it('nothing is copied of a row that is not there yet', () => {
      accepts();
      const { result } = mounted();

      press('End');

      expect(result.current.chosen()).toBeNull();
    });

    it('a table sorted no more begins at its first row', () => {
      const sort = { column: 1, descending: false };
      const { model, show } = mounted(tableView(windowOf(0, { sort })));
      act(() => {
        model().point(9, 1);
      });

      show(tableView(windowOf(0, { read: 2 })));

      expect(model().cursor).toEqual({ at: 0, column: 1 });
    });
  });

  describe('positive cases', () => {
    it.each([
      ['ArrowDown', { at: 101, column: 0 }],
      ['ArrowUp', { at: 99, column: 0 }],
      ['ArrowLeft', { at: 100, column: null }],
      ['ArrowRight', { at: 100, column: 1 }],
      ['PageDown', { at: 119, column: 0 }],
      ['PageUp', { at: 81, column: 0 }],
      ['Home', { at: 0, column: 0 }],
      ['End', { at: 9_999, column: 0 }],
    ] as const)('%s moves the cursor', (key, to) => {
      accepts();
      const { model } = mounted();
      act(() => {
        model().showRows(90, 20);
        model().point(100, 0);
      });
      const { moves } = model();

      expect(press(key)).toBe(true);

      expect(model().cursor).toEqual(to);
      expect(model().moves).toBe(moves + 1);
    });

    it('the rows about the view are put together from as many windows as it takes', async () => {
      accepts();
      const { model, show } = mounted();
      const few = (first: number, asked: number): ViewerView =>
        tableView({ answers: asked, first, rows: tableRows(first, 60), total: 10_000 });
      act(() => {
        model().showRows(3_000, 20);
      });

      show(few(3_000, 1));
      show(few(2_952, 2));
      await flush();

      expect(requests()).toEqual([showOf(1, 3_000), showOf(2, 2_952), showOf(3, 3_060)]);
      expect([2_952, 3_000, 3_059].map((at) => model().rowAt(at)?.number)).toEqual([2_953, 3_001, 3_060]);
    });

    it('a table drawn anew asks with numbers above those the core knows', async () => {
      accepts();
      const { model } = mounted(tableView(windowOf(0, { answers: 7 })));

      act(() => {
        model().showRows(3_000, 20);
      });
      await flush();

      expect(requests()).toEqual([showOf(8, 3_000)]);
    });

    it('a column is sorted by, and the table goes to its first row', async () => {
      accepts();
      const { model, show } = mounted();
      act(() => {
        model().showRows(90, 20);
        model().point(100, 1);
        model().columns[1]?.sortBy();
      });
      await flush();
      expect(requests()).toEqual([{ asked: 1, column: 1, kind: 'sort-table', viewer: 1 }]);
      const { moves } = model();

      show(tableView(windowOf(0, { answers: 1, gone: 1, sort: { column: 1, descending: false } })));

      expect(model().columns.map(({ sort }) => sort)).toEqual([null, 'ascending']);
      expect(model().cursor).toEqual({ at: 0, column: 1 });
      expect(model().moves).toBe(moves + 1);
    });

    it('a search begins at the row with the cursor and goes to the row found', async () => {
      accepts();
      const { model, result, show } = mounted();
      act(() => {
        model().showRows(0, 20);
      });
      press('ArrowDown');
      const { asked } = result.current.beginFind(false);
      await flush();
      expect(requests()).toEqual([showOf(1, 1)]);

      show({ ...tableView(windowOf(4_904, { answers: asked, gone: asked })), ...finding(foundAt(5_000)) });
      await flush();

      expect(model()).toMatchObject({ cursor: { at: 5_000, column: 0 }, top: 5_000 });
      // The rows seen before are asked for no more.
      expect(requests()).toHaveLength(1);
      expect(result.current.chosen()).toEqual({ column: 0, kind: 'cell', row: 5_000 });
    });

    it('rows that only fill the view while a search goes on say so', async () => {
      accepts();
      const { model, result, show } = mounted();
      act(() => {
        model().showRows(0, 20);
      });
      result.current.beginFind(true);

      show({ ...tableView({ rows: tableRows(0, 10), total: 10_000 }), ...finding({ done: 0, kind: 'searching' }) });
      await flush();

      expect(requests()).toEqual([showOf(2, 10, true)]);
    });

    it('the rows held are asked for again once others are marked', async () => {
      accepts();
      const { model, show } = mounted();
      act(() => {
        model().showRows(230, 20);
      });
      await flush();
      show(tableView(windowOf(160, { answers: 1 })));

      show({ ...tableView(windowOf(300, { answers: 1 })), ...finding(foundAt(300)) });
      await flush();

      expect(requests()).toEqual([showOf(1, 256), showOf(2, 230)]);
    });

    it('the cursor and the place are there again after another mode', () => {
      const { model, show } = mounted();
      act(() => {
        model().showRows(90, 20);
        model().point(100, 1);
      });
      show({ ...tableView(), body: textBody(), mode: 'text' });

      show(tableView(windowOf(0)));

      expect(model()).toMatchObject({ cursor: { at: 100, column: 1 }, top: 90 });
    });

    it('a row chosen in a sorted table is copied by its number in the file', () => {
      const rows = tableRows(0, 3).map((row, at) => ({ ...row, row: 7 - at }));
      const { model, result } = mounted(tableView({ rows, sort: { column: 0, descending: true } }));

      act(() => {
        model().point(2, null);
      });

      expect(result.current.chosen()).toEqual({ kind: 'row', row: 5 });
    });
  });
});

describe('useViewer over a table', () => {
  const viewing = (view: ViewerView): { readonly body: () => NonNullable<ReturnType<typeof useViewer>>['body'] } => {
    accepts();
    const chord = (key: string): { key: string; modifiers: ['command'] } => ({ key, modifiers: ['command'] });
    const store = storeWith({
      ...snapshot,
      viewer: view,
      viewerKeymap: [
        { chord: chord('a'), command: { act: 'select-all', kind: 'viewer' } },
        { chord: chord('c'), command: { act: 'copy', kind: 'viewer' } },
      ],
    });
    const { result } = renderHook(
      () => {
        useViewerKeys({ paused: false });

        return useViewer({ paused: false });
      },
      { wrapper: coreWrapper(store) },
    );

    return {
      body: () => result.current?.body ?? { kind: 'opening' },
    };
  };
  const command = (key: string): void => {
    press(key, { metaKey: true });
    fireEvent.keyUp(document.body, { key });
  };
  const copied = (): readonly unknown[] =>
    requests().flatMap((request) => (request.kind === 'copy' ? [[request.what, request.read]] : []));

  describe('negative cases', () => {
    it('⌘C over an empty table copies nothing', async () => {
      viewing(tableView());

      command('c');
      await flush();

      expect(copied()).toEqual([]);
    });
  });

  describe('positive cases', () => {
    it('⌘C copies the cell, the row, and after ⌘A all, until the cursor moves', async () => {
      const { body } = viewing(tableView({ read: 4, rows: tableRows(0, 3) }));
      const isAll = (): boolean => {
        const shown = body();

        return shown.kind === 'table' && shown.table.all;
      };

      press('ArrowDown');
      command('c');
      press('ArrowLeft');
      command('c');
      command('a');
      expect(isAll()).toBe(true);
      command('c');
      press('ArrowDown');
      expect(isAll()).toBe(false);
      command('c');

      await waitFor(() => {
        expect(copied()).toEqual([
          [{ column: 0, kind: 'cell', row: 1 }, 4],
          [{ kind: 'row', row: 1 }, 4],
          [{ kind: 'all' }, 4],
          [{ kind: 'row', row: 2 }, 4],
        ]);
      });
    });
  });
});
