import { renderHook, waitFor } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { calls, mockCore } from '../ipc/mock';
import { createCoreStore } from '../state/store';
import { coreWrapper, storeWith } from '../test/core-wrapper';
import { dictionary, PHONE_STORAGES, snapshot, ZONE_LOCKED } from '../test/fixtures';
import { useZoneTabs } from './use-zone-tabs';

const withPhone = { ...snapshot, zones: [...snapshot.zones, ZONE_LOCKED] };

describe('useZoneTabs', () => {
  describe('negative cases', () => {
    it('has no tabs before the snapshot', () => {
      const { result } = renderHook(() => useZoneTabs('left'), { wrapper: coreWrapper(createCoreStore()) });

      expect(result.current).toEqual([]);
    });

    it('a zone that is not ready has its notice in words', () => {
      const { result } = renderHook(() => useZoneTabs('left'), { wrapper: coreWrapper(storeWith(withPhone)) });

      expect(result.current.at(-1)?.notice).toBe(dictionary['core.source.locked']);
    });
  });

  describe('positive cases', () => {
    it('a zone that is not ready still opens', async () => {
      mockCore({ openZone: () => null });
      const { result } = renderHook(() => useZoneTabs('left'), { wrapper: coreWrapper(storeWith(withPhone)) });

      result.current.at(-1)?.open();

      await waitFor(() => {
        expect(calls().at(-1)).toEqual({ args: { panel: 'left', zone: ZONE_LOCKED.id }, command: 'open_zone' });
      });
    });

    it('a storage of a phone keeps the halves of its name', () => {
      const zones = [...snapshot.zones, ...PHONE_STORAGES];
      const { result } = renderHook(() => useZoneTabs('left'), {
        wrapper: coreWrapper(storeWith({ ...snapshot, zones })),
      });

      expect(result.current.map((tab) => tab.parts?.storage ?? null)).toEqual([
        null,
        null,
        'Internal shared storage',
        'SD card',
      ]);
    });

    it('a ready zone has no notice', () => {
      const { result } = renderHook(() => useZoneTabs('left'), { wrapper: coreWrapper(storeWith(withPhone)) });

      expect(result.current.slice(0, 2).map((tab) => tab.notice)).toEqual([null, null]);
    });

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
