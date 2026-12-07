import { renderHook } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { createCoreStore } from '../state/store';
import { coreWrapper } from '../test/core-wrapper';
import { events } from '../test/fixtures';
import { useNotice } from './use-notice';

describe('useNotice', () => {
  describe('negative cases', () => {
    it('is null without a notice', () => {
      const { result } = renderHook(() => useNotice(), { wrapper: coreWrapper(createCoreStore()) });

      expect(result.current).toBeNull();
    });
  });

  describe('positive cases', () => {
    it("the notice resolves the refusal's text", () => {
      const store = createCoreStore();

      store.dispatch({
        refusal: {
          code: 'not-openable',
          fields: [],
          text: { args: { count: { kind: 'count', value: 2 } }, key: 'core.files.count' },
        },
        type: 'command-refused',
      });
      const { result } = renderHook(() => useNotice(), { wrapper: coreWrapper(store) });

      expect(result.current).toBe('2 files');
    });

    it("resolves a failed action's reason", () => {
      const store = createCoreStore();

      store.dispatch(events.actionFailed);
      const { result } = renderHook(() => useNotice(), { wrapper: coreWrapper(store) });

      expect(result.current).toBe('demo.error.failed');
    });
  });
});
