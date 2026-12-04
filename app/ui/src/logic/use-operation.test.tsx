import { renderHook, waitFor } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { calls, mockCore } from '../ipc/mock';
import { createCoreStore } from '../state/store';
import { coreWrapper } from '../test/core-wrapper';
import { events } from '../test/fixtures';
import { useOperation } from './use-operation';

describe('useOperation', () => {
  describe('negative cases', () => {
    it('is null while nothing runs', () => {
      const { result } = renderHook(() => useOperation(), { wrapper: coreWrapper(createCoreStore()) });

      expect(result.current).toBeNull();
    });

    it('takes the text of an unknown total from the dictionary', () => {
      const store = createCoreStore();

      store.dispatch({
        operation: 3,
        progress: { bytesDone: 0, bytesTotal: null, itemsDone: 2, itemsTotal: null },
        type: 'operation-progress',
      });
      const { result } = renderHook(() => useOperation(), { wrapper: coreWrapper(store) });

      expect(result.current?.label).toBe('2 of ? done');
    });
  });

  describe('positive cases', () => {
    it('the operation label comes from ui.operation.running', () => {
      const store = createCoreStore();

      store.dispatch(events.operationProgress);
      const { result } = renderHook(() => useOperation(), { wrapper: coreWrapper(store) });

      expect(result.current).toMatchObject({ done: 1, label: '1 of 4 done', total: 4 });
    });

    it('the operation model cancels its operation', async () => {
      mockCore({ cancelOperation: () => null });
      const store = createCoreStore();

      store.dispatch(events.operationProgress);
      const { result } = renderHook(() => useOperation(), { wrapper: coreWrapper(store) });

      result.current?.cancel();

      await waitFor(() => {
        expect(calls().at(-1)).toEqual({ args: { operation: 3 }, command: 'cancel_operation' });
      });
    });
  });
});
