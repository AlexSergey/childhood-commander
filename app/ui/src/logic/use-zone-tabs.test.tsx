import { renderHook, waitFor } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { calls, mockCore } from '../ipc/mock';
import { createCoreStore } from '../state/store';
import { coreWrapper, storeWith } from '../test/core-wrapper';
import { snapshot } from '../test/fixtures';
import { useZoneTabs } from './use-zone-tabs';

describe('useZoneTabs', () => {
  describe('negative cases', () => {
    it('has no tabs before the snapshot', () => {
      const { result } = renderHook(() => useZoneTabs('left'), { wrapper: coreWrapper(createCoreStore()) });

      expect(result.current).toEqual([]);
    });
  });

  describe('positive cases', () => {
    it("zone tabs mark the panel's zone and open another", async () => {
      mockCore({ openZone: () => null });
      const { result } = renderHook(() => useZoneTabs('left'), { wrapper: coreWrapper(storeWith(snapshot)) });

      expect(result.current.map((tab) => [tab.name, tab.current])).toEqual([
        ['Macintosh HD', true],
        ['Backup', false],
      ]);

      result.current[1]?.open();

      await waitFor(() => {
        expect(calls().at(-1)).toEqual({ args: { panel: 'left', zone: 2 }, command: 'open_zone' });
      });
    });
  });
});
