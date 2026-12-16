import { renderHook, waitFor } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import type { MenuItem } from '../ipc/bindings.generated';

import { calls, mockCore, refuse } from '../ipc/mock';
import { createCoreStore } from '../state/store';
import { coreWrapper, storeWith } from '../test/core-wrapper';
import { dictionary, notMountedZone, PHONE_STORAGES, snapshot, text, volumeZone, ZONE_LOCKED } from '../test/fixtures';
import { useZoneTabs } from './use-zone-tabs';

const popup = vi.fn();

const withPhone = { ...snapshot, zones: [...snapshot.zones, ZONE_LOCKED] };

describe('useZoneTabs', () => {
  describe('negative cases', () => {
    it('has no tabs before the snapshot', () => {
      const { result } = renderHook(() => useZoneTabs('left', popup), { wrapper: coreWrapper(createCoreStore()) });

      expect(result.current).toEqual([]);
    });

    it('a zone that is no volume has none', () => {
      const { result } = renderHook(() => useZoneTabs('left', popup), { wrapper: coreWrapper(storeWith(withPhone)) });

      expect([result.current[0]?.volume, result.current.at(-1)?.volume]).toEqual([null, null]);
    });

    it('has no eject for a place that cannot be ejected', () => {
      const zones = [...snapshot.zones, ZONE_LOCKED, volumeZone(7, 'Inside', 'internal')];
      const { result } = renderHook(() => useZoneTabs('left', popup), {
        wrapper: coreWrapper(storeWith({ ...snapshot, zones })),
      });

      expect(result.current.map((tab) => [tab.name, tab.eject])).toEqual([
        ['Macintosh HD', null],
        ['Backup', expect.objectContaining({ label: 'Eject Backup' })],
        ['My phone', null],
        ['Inside', null],
      ]);
    });

    it('says a refused eject in the notice', async () => {
      mockCore({ actOnZone: () => refuse('zone-in-use') });
      const store = storeWith(snapshot);
      const { result } = renderHook(() => useZoneTabs('left', popup), { wrapper: coreWrapper(store) });

      result.current[1]?.eject?.run();

      await waitFor(() => {
        expect(store.getState().refusal?.code).toBe('zone-in-use');
      });
    });

    it('says a refused menu in the notice', async () => {
      mockCore({ zoneMenu: () => refuse('unknown-zone') });
      const store = storeWith(snapshot);
      const { result } = renderHook(() => useZoneTabs('left', popup), { wrapper: coreWrapper(store) });

      result.current[1]?.menu({ x: 0, y: 0 });

      await waitFor(() => {
        expect(store.getState().refusal?.code).toBe('unknown-zone');
      });
      expect(popup).not.toHaveBeenCalled();
    });

    it('a zone that is not ready has its notice in words', () => {
      const { result } = renderHook(() => useZoneTabs('left', popup), { wrapper: coreWrapper(storeWith(withPhone)) });

      expect(result.current.at(-1)?.notice).toBe(dictionary['core.source.locked']);
    });
  });

  describe('positive cases', () => {
    it('a volume has its kind in words', () => {
      const zones = [
        ...snapshot.zones,
        volumeZone(6, 'CARD', 'removable', true),
        notMountedZone(7, 'STICK', 'removable'),
      ];
      const { result } = renderHook(() => useZoneTabs('left', popup), {
        wrapper: coreWrapper(storeWith({ ...snapshot, zones })),
      });

      expect(result.current.slice(1).map((tab) => tab.volume)).toEqual([
        { kind: 'external', mounted: true, readOnly: false, what: 'External disk' },
        { kind: 'removable', mounted: true, readOnly: true, what: 'Removable disk' },
        { kind: 'removable', mounted: false, readOnly: false, what: 'Removable disk' },
      ]);
      expect(result.current.at(-1)?.notice).toBe(dictionary['core.source.not-mounted']);
      expect(result.current.at(-1)?.eject).toBeNull();
    });

    it('a zone that is not ready still opens', async () => {
      mockCore({ openZone: () => null });
      const { result } = renderHook(() => useZoneTabs('left', popup), { wrapper: coreWrapper(storeWith(withPhone)) });

      result.current.at(-1)?.open();

      await waitFor(() => {
        expect(calls().at(-1)).toEqual({ args: { panel: 'left', zone: ZONE_LOCKED.id }, command: 'open_zone' });
      });
    });

    it('a storage of a phone keeps the halves of its name', () => {
      const zones = [...snapshot.zones, ...PHONE_STORAGES];
      const { result } = renderHook(() => useZoneTabs('left', popup), {
        wrapper: coreWrapper(storeWith({ ...snapshot, zones })),
      });

      expect(result.current.map((tab) => tab.parts?.storage ?? null)).toEqual([
        null,
        null,
        'Internal shared storage',
        'SD card',
      ]);
    });

    it('ejects its own place, not the active one', async () => {
      mockCore({ actOnZone: () => null });
      const { result } = renderHook(() => useZoneTabs('left', popup), { wrapper: coreWrapper(storeWith(snapshot)) });

      result.current[1]?.eject?.run();

      await waitFor(() => {
        expect(calls()).toEqual([{ args: { act: 'eject', zone: 2 }, command: 'act_on_zone' }]);
      });
    });

    it("pops up its own place's menu at the point", async () => {
      const items: MenuItem[] = [
        { act: 'eject', enabled: true, kind: 'zone-act', title: text('core.zone-act.eject'), zone: 2 },
      ];
      mockCore({ zoneMenu: () => items });
      const { result } = renderHook(() => useZoneTabs('left', popup), { wrapper: coreWrapper(storeWith(snapshot)) });

      result.current[1]?.menu({ x: 30, y: 40 });

      await waitFor(() => {
        expect(popup).toHaveBeenCalledWith(items, { x: 30, y: 40 });
      });
      expect(calls()).toEqual([{ args: { zone: 2 }, command: 'zone_menu' }]);
    });

    it('a ready zone has no notice', () => {
      const { result } = renderHook(() => useZoneTabs('left', popup), { wrapper: coreWrapper(storeWith(withPhone)) });

      expect(result.current.slice(0, 2).map((tab) => tab.notice)).toEqual([null, null]);
    });

    it("zone tabs mark the panel's zone and open another", async () => {
      mockCore({ openZone: () => null });
      const { result } = renderHook(() => useZoneTabs('left', popup), { wrapper: coreWrapper(storeWith(snapshot)) });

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
