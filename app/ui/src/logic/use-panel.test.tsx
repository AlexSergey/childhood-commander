import { fireEvent, renderHook, waitFor } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import type { EntryView, MenuItem, PathView } from '../ipc/bindings.generated';
import type { EntryModel, PanelModel } from './models';

import { calls, mockCore, refuse } from '../ipc/mock';
import { createCoreStore } from '../state/store';
import { coreWrapper, storeWith } from '../test/core-wrapper';
import {
  breakdownView,
  events,
  FILE_ENTRIES,
  FOLDER_ENTRY,
  leftPanel,
  PARENT_ENTRY,
  pickerView,
  snapshot,
} from '../test/fixtures';
import { usePanel } from './use-panel';

const rows = (model: null | PanelModel): readonly (EntryModel | null | undefined)[] =>
  Array.from({ length: model?.total ?? 0 }, (_, index) => model?.rowAt(index));

const rowNamed = (model: null | PanelModel, name: string): EntryModel | undefined =>
  rows(model).find((row) => row?.name === name) ?? undefined;

const popup = vi.fn();

const sent = (): readonly string[] => calls().map((call) => call.command);

/** What a kit's rows call for a double click: each click points at the entry under it, then the last one opens. */
const doubleClick = (model: null | PanelModel, first: number, second: number): void => {
  model?.moveCursorTo(first);
  model?.moveCursorTo(second);
  model?.open(second);
};

describe('usePanel', () => {
  describe('negative cases', () => {
    it('carries no picker when none is open', () => {
      const { result } = renderHook(() => usePanel('left', popup, false), {
        wrapper: coreWrapper(storeWith(snapshot)),
      });

      expect(result.current?.picker).toBeNull();
    });

    it("carries no breakdown when none is open or it is the other panel's", () => {
      const view = renderHook(() => usePanel('right', popup, false), {
        wrapper: coreWrapper(storeWith({ ...snapshot, breakdown: breakdownView })),
      });
      const utils = renderHook(() => usePanel('left', popup, false), { wrapper: coreWrapper(storeWith(snapshot)) });

      expect(view.result.current?.breakdown).toBeNull();
      expect(utils.result.current?.breakdown).toBeNull();
    });

    it('a column the panel is not sorted by has no direction', () => {
      const left = { ...leftPanel, sort: { direction: 'descending', key: 'size' } } as const;
      const { result } = renderHook(() => usePanel('left', popup, false), {
        wrapper: coreWrapper(storeWith({ ...snapshot, left })),
      });

      expect(result.current?.columns.filter((column) => column.sorted === null).map((column) => column.id)).toEqual([
        'name',
        'extension',
        'modified',
      ]);
    });

    it('is null before the snapshot', () => {
      const { result } = renderHook(() => usePanel('left', popup, false), { wrapper: coreWrapper(createCoreStore()) });

      expect(result.current).toBeNull();
    });

    it('an entry without a date shows an empty date', () => {
      const { result } = renderHook(() => usePanel('left', popup, false), {
        wrapper: coreWrapper(storeWith(snapshot)),
      });

      expect(rowNamed(result.current, 'photo.png')?.modified).toBe('');
    });

    it('a folder shows no extension', () => {
      const { result } = renderHook(() => usePanel('left', popup, false), {
        wrapper: coreWrapper(storeWith(snapshot)),
      });

      expect(rowNamed(result.current, 'Documents')?.extension).toBe('');
    });

    it('shows no free space for a zone that does not know it', () => {
      const { result } = renderHook(() => usePanel('left', popup, false), {
        wrapper: coreWrapper(storeWith({ ...snapshot, left: { ...leftPanel, space: null } })),
      });

      expect(result.current?.freeSpace).toBeNull();
    });

    it('a panel is not linked while the panels are not', () => {
      const { result } = renderHook(() => usePanel('left', popup, false), {
        wrapper: coreWrapper(storeWith(snapshot)),
      });

      expect(result.current?.linked).toBe(false);
    });

    it('a panel whose zone answers is current', () => {
      const { result } = renderHook(() => usePanel('left', popup, false), {
        wrapper: coreWrapper(storeWith(snapshot)),
      });

      expect(result.current?.stale).toBe(false);
    });

    it('a ready or loading listing is not marked failed', () => {
      const loading = { ...leftPanel, listing: 'loading' } as const;
      const { result } = renderHook(() => usePanel('left', popup, false), {
        wrapper: coreWrapper(storeWith({ ...snapshot, left: loading })),
      });

      expect(result.current?.failed).toBe(false);
    });

    it('rowAt outside the window is null', () => {
      const left = { ...leftPanel, rows: { entries: [...FILE_ENTRIES], first: 5 }, total: 20 };
      const { result } = renderHook(() => usePanel('left', popup, false), {
        wrapper: coreWrapper(storeWith({ ...snapshot, left })),
      });

      expect([4, 7, 19, -1].map((index) => result.current?.rowAt(index))).toEqual([null, null, null, null]);
    });

    it('a panel without a cursor has a null cursor index', () => {
      const { result } = renderHook(() => usePanel('right', popup, false), {
        wrapper: coreWrapper(storeWith(snapshot)),
      });

      expect(result.current?.cursorIndex).toBeNull();
    });

    it('a folder with entries is not empty, nor one with a single entry that is not the parent row', () => {
      const single = { ...leftPanel, rows: { entries: [FOLDER_ENTRY], first: 0 }, total: 1 };
      const { result: full } = renderHook(() => usePanel('left', popup, false), {
        wrapper: coreWrapper(storeWith(snapshot)),
      });
      const { result: one } = renderHook(() => usePanel('left', popup, false), {
        wrapper: coreWrapper(storeWith({ ...snapshot, left: single })),
      });

      expect([full.current?.empty, one.current?.empty]).toEqual([false, false]);
    });

    it('the parent row has no size, extension or date', () => {
      const { result } = renderHook(() => usePanel('left', popup, false), {
        wrapper: coreWrapper(storeWith(snapshot)),
      });

      expect(rowNamed(result.current, '..')).toMatchObject({ extension: '', kind: 'parent', modified: '', size: '' });
    });

    it('a panel whose zone is not listed names its path from an empty zone name', () => {
      const { result } = renderHook(() => usePanel('left', popup, false), {
        wrapper: coreWrapper(storeWith({ ...snapshot, zones: [] })),
      });

      expect(result.current?.path.map((segment) => segment.name)).toEqual(['', 'Users', 'me']);
    });

    it('a refused command shows in the state, not as an exception', async () => {
      mockCore({ moveCursor: () => null, openEntry: () => refuse('not-openable') });
      const store = storeWith(snapshot);
      const { result } = renderHook(() => usePanel('left', popup, false), { wrapper: coreWrapper(store) });

      doubleClick(result.current, FOLDER_ENTRY.id, FOLDER_ENTRY.id);

      await waitFor(() => {
        expect(store.getState().refusal?.code).toBe('not-openable');
      });
    });

    it('a double click whose rows moved between its clicks opens nothing', async () => {
      mockCore({ moveCursor: () => null, openEntry: () => null });
      const { result } = renderHook(() => usePanel('left', popup, false), {
        wrapper: coreWrapper(storeWith(snapshot)),
      });

      // An earlier click on the second row does not count for the double click that began on the first.
      result.current?.moveCursorTo(6);
      doubleClick(result.current, 5, 6);

      await waitFor(() => {
        expect(sent()).toEqual(['move_cursor', 'move_cursor', 'move_cursor']);
      });
    });

    it('a refused context menu pops nothing up', async () => {
      mockCore({ contextMenu: () => refuse('unknown-entry', { args: {}, key: 'core.error.unknown-entry' }) });
      popup.mockClear();
      const store = storeWith(snapshot);
      const { result } = renderHook(() => usePanel('left', popup, false), { wrapper: coreWrapper(store) });

      result.current?.contextMenu(3, { x: 40, y: 120 });

      await waitFor(() => {
        expect(store.getState().refusal?.code).toBe('unknown-entry');
      });
      expect(popup).not.toHaveBeenCalled();
    });

    it('a row request of the list does not clear the reason an open failed', async () => {
      mockCore({ showRows: () => null });
      const store = storeWith(snapshot);
      store.dispatch(events.openFailed);
      const { result } = renderHook(() => usePanel('left', popup, false), { wrapper: coreWrapper(store) });

      result.current?.showRows(40, 30);
      await waitFor(() => {
        expect(sent()).toContain('show_rows');
      });
      // A task runs after every pending reply: the row request has finished.
      await new Promise((resolve) => {
        setTimeout(resolve, 0);
      });

      expect(store.getState().notice).toEqual(events.openFailed.reason);
    });
  });

  describe('positive cases', () => {
    it('both panels are linked while the snapshot says so', () => {
      for (const panel of ['left', 'right'] as const) {
        const { result } = renderHook(() => usePanel(panel, popup, false), {
          wrapper: coreWrapper(storeWith({ ...snapshot, linked: true })),
        });

        expect(result.current?.linked).toBe(true);
      }
    });

    it('a panel the core calls stale is stale, its rows and its status as they were', () => {
      const { result } = renderHook(() => usePanel('left', popup, false), {
        wrapper: coreWrapper(storeWith({ ...snapshot, left: { ...leftPanel, stale: true } })),
      });

      expect(result.current?.stale).toBe(true);
      expect(result.current?.status).toBe('4 files');
      expect(rowNamed(result.current, 'Documents')).toBeDefined();
    });

    it('the columns come in the order shown with the sorted one marked', () => {
      const left = { ...leftPanel, sort: { direction: 'descending', key: 'modified' } } as const;
      const { result } = renderHook(() => usePanel('left', popup, false), {
        wrapper: coreWrapper(storeWith({ ...snapshot, left })),
      });

      expect(result.current?.columns.map(({ id, label, sorted }) => ({ id, label, sorted }))).toEqual([
        { id: 'name', label: 'Name', sorted: null },
        { id: 'extension', label: 'Ext', sorted: null },
        { id: 'size', label: 'Size', sorted: null },
        { id: 'modified', label: 'Modified', sorted: 'descending' },
      ]);
    });

    it('sorting a column sends sort_by for its panel', async () => {
      mockCore({ sortBy: () => null });
      const { result } = renderHook(() => usePanel('right', popup, false), {
        wrapper: coreWrapper(storeWith(snapshot)),
      });

      result.current?.columns.forEach((column) => {
        column.sort();
      });

      await waitFor(() => {
        expect(calls()).toEqual(
          ['name', 'extension', 'size', 'modified'].map((key) => ({
            args: { key, panel: 'right' },
            command: 'sort_by',
          })),
        );
      });
    });

    it('the panel model marks the cursor and the selection', () => {
      const entries = leftPanel.rows.entries.map((entry) => ({ ...entry, selected: entry.id === FILE_ENTRIES[0]?.id }));
      const left = { ...leftPanel, rows: { ...leftPanel.rows, entries }, selected: 1 };
      const { result } = renderHook(() => usePanel('left', popup, false), {
        wrapper: coreWrapper(storeWith({ ...snapshot, left })),
      });
      const model = result.current;

      expect(model?.active).toBe(true);
      expect(model?.path.map((segment) => segment.name)).toEqual(['Macintosh HD', 'Users', 'me']);
      expect(model?.freeSpace).toBe('400 kB free of 1 MB');
      expect(rows(model).map((entry) => [entry?.name, entry?.atCursor, entry?.selected, entry?.size])).toEqual([
        [PARENT_ENTRY.name, false, false, ''],
        ['Documents', true, false, ''],
        ['notes.txt', false, true, '120 bytes'],
        ['photo.png', false, false, '4.1 kB'],
      ]);
    });

    it("shows a counted folder's size and a counting folder's word", () => {
      const sized = (size: EntryView['size']): readonly (EntryModel | null | undefined)[] => {
        const entries = leftPanel.rows.entries.map((entry) =>
          entry.id === FOLDER_ENTRY.id ? { ...entry, size } : entry,
        );
        const { result } = renderHook(() => usePanel('left', popup, false), {
          wrapper: coreWrapper(
            storeWith({ ...snapshot, left: { ...leftPanel, rows: { ...leftPanel.rows, entries } } }),
          ),
        });

        return rows(result.current);
      };

      expect(sized({ bytes: 4096, kind: 'counted', partial: false })[1]?.size).toBe('4.1 kB');
      expect(sized({ kind: 'counting' })[1]?.size).toBe('Counting…');
    });

    it('maps the extension, date and hidden flag of a row', () => {
      const { result } = renderHook(() => usePanel('left', popup, false), {
        wrapper: coreWrapper(storeWith(snapshot)),
      });
      const [, , notes, photo] = rows(result.current);

      expect([notes?.extension, notes?.hidden, photo?.extension, photo?.hidden]).toEqual(['txt', false, 'png', true]);
      expect(notes?.modified).toContain('1:05');
    });

    it('a failed listing marks the panel failed', () => {
      const { result } = renderHook(() => usePanel('left', popup, false), {
        wrapper: coreWrapper(storeWith({ ...snapshot, left: { ...leftPanel, listing: 'failed' } })),
      });

      expect(result.current?.failed).toBe(true);
    });

    it('a folder with no rows, or only the parent row, is empty', () => {
      const parentOnly = { ...leftPanel, rows: { entries: [PARENT_ENTRY], first: 0 }, total: 1 };
      const { result: none } = renderHook(() => usePanel('right', popup, false), {
        wrapper: coreWrapper(storeWith(snapshot)),
      });
      const { result: parent } = renderHook(() => usePanel('left', popup, false), {
        wrapper: coreWrapper(storeWith({ ...snapshot, left: parentOnly })),
      });

      expect([none.current?.empty, parent.current?.empty]).toEqual([true, true]);
    });

    it('rowAt maps the windows rows by their index', () => {
      const left = { ...leftPanel, rows: { entries: [...FILE_ENTRIES], first: 5 }, total: 20 };
      const { result } = renderHook(() => usePanel('left', popup, false), {
        wrapper: coreWrapper(storeWith({ ...snapshot, left })),
      });

      expect([5, 6].map((index) => result.current?.rowAt(index)?.name)).toEqual(['notes.txt', 'photo.png']);
      expect([result.current?.total, result.current?.cursorIndex]).toEqual([20, 1]);
    });

    it('the path starts with the zone name and opens each ancestor', async () => {
      mockCore({ openAncestor: () => null });
      const { result } = renderHook(() => usePanel('left', popup, false), {
        wrapper: coreWrapper(storeWith(snapshot)),
      });

      result.current?.path.forEach((segment) => {
        segment.open();
      });

      await waitFor(() => {
        expect(calls()).toEqual(
          [0, 1, 2].map((depth) => ({ args: { depth, panel: 'left' }, command: 'open_ancestor' })),
        );
      });
    });

    it('a path from home starts at the home folder and opens each folder at its depth below the zone root', async () => {
      mockCore({ openAncestor: () => null });
      const folder: PathView = { segments: ['Users', 'me', 'Documents', 'Work'], start: { depth: 2, kind: 'home' } };
      const left = { ...leftPanel, folder };
      const { result } = renderHook(() => usePanel('left', popup, false), {
        wrapper: coreWrapper(storeWith({ ...snapshot, left })),
      });

      expect(result.current?.path.map((segment) => segment.name)).toEqual(['me', 'Documents', 'Work']);
      result.current?.path.forEach((segment) => {
        segment.open();
      });

      await waitFor(() => {
        expect(calls()).toEqual(
          [2, 3, 4].map((depth) => ({ args: { depth, panel: 'left' }, command: 'open_ancestor' })),
        );
      });
    });

    it('the home folder itself is the whole path', () => {
      const folder: PathView = { segments: ['Users', 'me'], start: { depth: 2, kind: 'home' } };
      const left = { ...leftPanel, folder };
      const { result } = renderHook(() => usePanel('left', popup, false), {
        wrapper: coreWrapper(storeWith({ ...snapshot, left })),
      });

      expect(result.current?.path.map((segment) => segment.name)).toEqual(['me']);
    });

    it('openParent sends the command', async () => {
      mockCore({ openParent: () => null });
      const { result } = renderHook(() => usePanel('left', popup, false), {
        wrapper: coreWrapper(storeWith(snapshot)),
      });

      result.current?.openParent();

      await waitFor(() => {
        expect(calls().at(-1)).toEqual({ args: { panel: 'left' }, command: 'open_parent' });
      });
    });

    it('the context menu of a row is asked and popped up at the point', async () => {
      const items: MenuItem[] = [{ kind: 'separator' }];
      mockCore({ contextMenu: () => items });
      popup.mockClear();
      const { result } = renderHook(() => usePanel('left', popup, false), {
        wrapper: coreWrapper(storeWith(snapshot)),
      });

      result.current?.contextMenu(3, { x: 40, y: 120 });

      await waitFor(() => {
        expect(popup).toHaveBeenCalledWith(items, { x: 40, y: 120 });
      });
      expect(calls().at(-1)).toEqual({ args: { entry: 3, panel: 'left' }, command: 'context_menu' });
    });

    it("the background's menu is asked with a null entry", async () => {
      mockCore({ contextMenu: () => [] });
      const { result } = renderHook(() => usePanel('right', popup, false), {
        wrapper: coreWrapper(storeWith(snapshot)),
      });

      result.current?.contextMenu(null, { x: 5, y: 6 });

      await waitFor(() => {
        expect(calls().at(-1)).toEqual({ args: { entry: null, panel: 'right' }, command: 'context_menu' });
      });
    });

    it('showRows sends the window the kit asked for', async () => {
      mockCore({ showRows: () => null });
      const { result } = renderHook(() => usePanel('left', popup, false), {
        wrapper: coreWrapper(storeWith(snapshot)),
      });

      result.current?.showRows(40, 30);

      await waitFor(() => {
        expect(calls().at(-1)).toEqual({ args: { count: 30, first: 40, panel: 'left' }, command: 'show_rows' });
      });
    });

    it('clicking an entry moves the cursor to it', async () => {
      mockCore({ moveCursor: () => null });
      const { result } = renderHook(() => usePanel('left', popup, false), {
        wrapper: coreWrapper(storeWith(snapshot)),
      });

      result.current?.moveCursorTo(11);

      await waitFor(() => {
        expect(calls().at(-1)).toEqual({
          args: { panel: 'left', to: { entry: 11, kind: 'to' } },
          command: 'move_cursor',
        });
      });
    });

    it('the picker is the panel of its own and only while it is open over it', () => {
      const wrapper = coreWrapper(storeWith({ ...snapshot, picker: pickerView }));
      const view = renderHook(() => usePanel('left', popup, false), { wrapper });
      const utils = renderHook(() => usePanel('right', popup, false), { wrapper });

      expect(view.result.current?.picker?.rows.map((row) => row.label)).toEqual([
        'Macintosh HD',
        'Home',
        'Documents',
        'Stick',
      ]);
      expect(utils.result.current?.picker).toBeNull();
    });

    it('the panel carries the breakdown open over it', () => {
      const { result } = renderHook(() => usePanel('left', popup, false), {
        wrapper: coreWrapper(storeWith({ ...snapshot, breakdown: breakdownView })),
      });

      expect(result.current?.breakdown?.lines.map((line) => line.name)).toEqual(['inner', 'big.bin']);
    });

    it('toggleSelect sends select toggle with the entry', async () => {
      mockCore({ select: () => null });
      const { result } = renderHook(() => usePanel('right', popup, false), {
        wrapper: coreWrapper(storeWith(snapshot)),
      });

      result.current?.toggleSelect(6);

      await waitFor(() => {
        expect(calls()).toEqual([
          { args: { panel: 'right', request: { entry: 6, kind: 'toggle' } }, command: 'select' },
        ]);
      });
    });

    it('a double click whose first click never reached the page opens its entry', async () => {
      mockCore({ moveCursor: () => null, openEntry: () => null });
      const { result } = renderHook(() => usePanel('left', popup, false), {
        wrapper: coreWrapper(storeWith(snapshot)),
      });

      // The first click only activated the window.
      result.current?.moveCursorTo(5);
      result.current?.open(5);

      await waitFor(() => {
        expect(sent()).toEqual(['move_cursor', 'open_entry']);
      });
    });

    it('a click from before the window lost the focus does not refuse a double click', async () => {
      mockCore({ moveCursor: () => null, openEntry: () => null });
      const { result } = renderHook(() => usePanel('left', popup, false), {
        wrapper: coreWrapper(storeWith(snapshot)),
      });

      result.current?.moveCursorTo(6);
      fireEvent.blur(window);
      result.current?.moveCursorTo(5);
      result.current?.open(5);

      await waitFor(() => {
        expect(sent()).toEqual(['move_cursor', 'move_cursor', 'open_entry']);
      });
    });

    it('activates, opens and toggles through the core', async () => {
      mockCore({ activatePanel: () => null, moveCursor: () => null, openEntry: () => null, select: () => null });
      const { result } = renderHook(() => usePanel('right', popup, false), {
        wrapper: coreWrapper(storeWith(snapshot)),
      });

      result.current?.activate();
      doubleClick(result.current, 5, 5);
      result.current?.toggleSelect(6);

      await waitFor(() => {
        expect(sent()).toEqual(['activate_panel', 'move_cursor', 'move_cursor', 'open_entry', 'select']);
      });
    });
  });
});
