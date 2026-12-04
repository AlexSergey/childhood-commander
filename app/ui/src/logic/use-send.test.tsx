import { renderHook } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { createCoreStore } from '../state/store';
import { coreWrapper } from '../test/core-wrapper';
import { useCoreStore, useSend } from './use-send';

afterEach(() => {
  vi.restoreAllMocks();
});

describe('useSend', () => {
  describe('negative cases', () => {
    it('the store hook throws outside a CoreContext provider', () => {
      vi.spyOn(console, 'error').mockImplementation(() => undefined);

      expect(() => renderHook(() => useCoreStore())).toThrow('CoreContext');
    });
  });

  describe('positive cases', () => {
    it('the store hook gives the store of the provider', () => {
      const store = createCoreStore();
      const { result } = renderHook(() => useCoreStore(), { wrapper: coreWrapper(store) });

      expect(result.current).toBe(store);
    });

    it('runs the command it is given', async () => {
      const store = createCoreStore();
      const command = vi.fn(() => Promise.resolve());
      const { result } = renderHook(() => useSend(), { wrapper: coreWrapper(store) });

      result.current(command);

      await vi.waitFor(() => {
        expect(command).toHaveBeenCalledOnce();
      });
    });
  });
});
