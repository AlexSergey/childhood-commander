import { renderHook, waitFor } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import type { OperationProgress } from '../ipc/bindings.generated';

import { calls, mockCore } from '../ipc/mock';
import { createCoreStore } from '../state/store';
import { coreWrapper } from '../test/core-wrapper';
import { events, progress } from '../test/fixtures';
import { useOperation } from './use-operation';

// The operation started, then at `over` of the fixture's progress.
const runningAt = (over: Partial<OperationProgress>): ReturnType<typeof createCoreStore> => {
  const store = createCoreStore();

  store.dispatch(events.operationStarted);
  store.dispatch({ operation: 3, progress: { ...progress, ...over }, type: 'operation-progress' });

  return store;
};

const modelOf = (store: ReturnType<typeof createCoreStore>): ReturnType<typeof useOperation> =>
  renderHook(() => useOperation(), { wrapper: coreWrapper(store) }).result.current;

describe('useOperation', () => {
  describe('negative cases', () => {
    it('is null while nothing runs', () => {
      expect(modelOf(createCoreStore())).toBeNull();
    });

    it('counts while planning and draws no total', () => {
      const model = modelOf(runningAt({ phase: 'planning' }));

      expect(model).toMatchObject({ detail: 'Counting…', total: null });
    });

    it('shows no time left before the engine has one', () => {
      const model = modelOf(runningAt({ bytesDone: 3000, bytesTotal: 8000, secondsLeft: null }));

      expect(model?.detail).toBe('3 kB of 8 kB');
    });

    it('a started operation without progress counts', () => {
      const store = createCoreStore();

      store.dispatch(events.operationStarted);

      expect(modelOf(store)).toMatchObject({ current: null, detail: 'Counting…', done: 0, total: null });
    });

    it('takes the text of an unknown item total from the dictionary', () => {
      const model = modelOf(runningAt({ bytesTotal: null, itemsDone: 2, itemsTotal: null }));

      expect(model).toMatchObject({ detail: '2 of ?', total: null });
    });
  });

  describe('positive cases', () => {
    it("the title is the core's text", () => {
      expect(modelOf(runningAt({}))?.title).toBe('Copying 4 items');
    });

    it('the bytes come before the items when known', () => {
      const model = modelOf(runningAt({ bytesDone: 1000, bytesTotal: 8000, itemsDone: 1, itemsTotal: 4 }));

      expect(model).toMatchObject({ detail: '1 kB of 8 kB', done: 1000, total: 8000 });
    });

    it('the items count when no byte total is known', () => {
      const model = modelOf(runningAt({ bytesTotal: null, itemsDone: 1, itemsTotal: 4 }));

      expect(model).toMatchObject({ detail: '1 of 4', done: 1, total: 4 });
    });

    it('the time left follows the amount', () => {
      const model = modelOf(runningAt({ bytesDone: 3000, bytesTotal: 8000, secondsLeft: 150 }));

      expect(model?.detail).toBe('3 kB of 8 kB, about 3 minutes left');
    });

    it("the current item is the core's name", () => {
      expect(modelOf(runningAt({ current: 'holiday.mov' }))?.current).toBe('holiday.mov');
    });

    it('cancel sends cancel_operation with its id', async () => {
      mockCore({ cancelOperation: () => null });

      modelOf(runningAt({}))?.cancel();

      await waitFor(() => {
        expect(calls().at(-1)).toEqual({ args: { operation: 3 }, command: 'cancel_operation' });
      });
    });
  });
});
