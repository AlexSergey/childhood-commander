import { renderHook, waitFor } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { calls, mockCore, refuse } from '../ipc/mock';
import { createCoreStore } from '../state/store';
import { coreWrapper, storeWith } from '../test/core-wrapper';
import { FILE_ENTRIES, FOLDER_ENTRY, leftPanel, snapshot } from '../test/fixtures';
import { usePanel } from './use-panel';

const sent = (): readonly string[] => calls().map((call) => call.command);

describe('usePanel', () => {
  describe('negative cases', () => {
    it('is null before the snapshot', () => {
      const { result } = renderHook(() => usePanel('left'), { wrapper: coreWrapper(createCoreStore()) });

      expect(result.current).toBeNull();
    });

    it('shows no free space for a zone that does not know it', () => {
      const { result } = renderHook(() => usePanel('left'), {
        wrapper: coreWrapper(storeWith({ ...snapshot, left: { ...leftPanel, space: null } })),
      });

      expect(result.current?.freeSpace).toBeNull();
    });

    it('a refused command shows in the state, not as an exception', async () => {
      mockCore({ openEntry: () => refuse('not-openable') });
      const store = storeWith(snapshot);
      const { result } = renderHook(() => usePanel('left'), { wrapper: coreWrapper(store) });

      result.current?.open(FOLDER_ENTRY.id);

      await waitFor(() => {
        expect(store.getState().refusal?.code).toBe('not-openable');
      });
    });
  });

  describe('positive cases', () => {
    it('the panel model marks the cursor and the selection', () => {
      const selected = FILE_ENTRIES[0]?.id ?? 0;
      const { result } = renderHook(() => usePanel('left'), {
        wrapper: coreWrapper(storeWith({ ...snapshot, left: { ...leftPanel, selected: [selected] } })),
      });
      const model = result.current;

      expect(model?.active).toBe(true);
      expect(model?.path).toEqual(['Users', 'me']);
      expect(model?.freeSpace).toBe('400 kB free of 1 MB');
      expect(model?.entries.map((entry) => [entry.name, entry.atCursor, entry.selected, entry.size])).toEqual([
        ['Documents', true, false, ''],
        ['notes.txt', false, true, '120 byte'],
        ['photo.png', false, false, '4.1 kB'],
      ]);
    });

    it('clicking an entry moves the cursor to it', async () => {
      mockCore({ moveCursor: () => null });
      const { result } = renderHook(() => usePanel('left'), { wrapper: coreWrapper(storeWith(snapshot)) });

      result.current?.moveCursorTo(11);

      await waitFor(() => {
        expect(calls().at(-1)).toEqual({
          args: { panel: 'left', to: { entry: 11, kind: 'to' } },
          command: 'move_cursor',
        });
      });
    });

    it('activates, opens and toggles through the core', async () => {
      mockCore({ activatePanel: () => null, openEntry: () => null, toggleSelect: () => null });
      const { result } = renderHook(() => usePanel('right'), { wrapper: coreWrapper(storeWith(snapshot)) });

      result.current?.activate();
      result.current?.open(5);
      result.current?.toggleSelect(6);

      await waitFor(() => {
        expect(sent()).toEqual(['activate_panel', 'open_entry', 'toggle_select']);
      });
    });
  });
});
