import { describe, expect, it, vi } from 'vitest';

import type { MenuItem } from '../ipc/bindings.generated';

import { mockCore, refuse } from '../ipc/mock';
import { text } from '../test/fixtures';
import { popZoneMenu } from './zone-menu';

const item = (zone: number): MenuItem => ({
  act: 'eject',
  enabled: true,
  kind: 'zone-act',
  title: text('core.zone-act.eject'),
  zone,
});

describe('popZoneMenu', () => {
  describe('negative cases', () => {
    it('shows only the later menu when two are asked for and the first answer comes last', async () => {
      const waiting = new Map<number, (items: MenuItem[]) => void>();
      mockCore({
        zoneMenu: (args) =>
          new Promise<MenuItem[]>((resolve) => {
            waiting.set((args as { zone: number }).zone, resolve);
          }),
      });
      const popup = vi.fn();

      const first = popZoneMenu(1, { x: 1, y: 1 }, popup);
      const second = popZoneMenu(2, { x: 2, y: 2 }, popup);
      waiting.get(2)?.([item(2)]);
      await second;
      waiting.get(1)?.([item(1)]);
      await first;

      expect(popup.mock.calls).toEqual([[[item(2)], { x: 2, y: 2 }]]);
    });

    it('shows nothing when the core refuses', async () => {
      mockCore({ zoneMenu: () => refuse('unknown-zone') });
      const popup = vi.fn();

      await expect(popZoneMenu(1, { x: 0, y: 0 }, popup)).rejects.toMatchObject({ refusal: { code: 'unknown-zone' } });

      expect(popup).not.toHaveBeenCalled();
    });
  });

  describe('positive cases', () => {
    it('shows each menu when one is answered before the next is asked for', async () => {
      mockCore({ zoneMenu: (args) => [item((args as { zone: number }).zone)] });
      const popup = vi.fn();

      await popZoneMenu(1, { x: 1, y: 1 }, popup);
      await popZoneMenu(2, { x: 2, y: 2 }, popup);

      expect(popup.mock.calls).toEqual([
        [[item(1)], { x: 1, y: 1 }],
        [[item(2)], { x: 2, y: 2 }],
      ]);
    });
  });
});
