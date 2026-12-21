import { renderHook, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { FavouritesView, MenuItem, Snapshot } from '../ipc/bindings.generated';

import { calls, mockCore } from '../ipc/mock';
import { createCoreStore } from '../state/store';
import { coreWrapper, storeWith } from '../test/core-wrapper';
import { leftPanel, snapshot, text } from '../test/fixtures';
import { useFavouriteTabs } from './use-favourite-tabs';

const popup = vi.fn();

const favourites: FavouritesView = {
  readOnly: false,
  tabs: [
    { available: true, id: 1, kind: 'folder', name: 'Docs' },
    { available: false, id: 2, kind: 'folder', name: 'Photos' },
    { available: true, id: 3, kind: 'group', name: 'Work' },
    { available: true, id: 4, kind: 'both', name: 'Pair' },
  ],
};

const withFavourites: Snapshot = { ...snapshot, favourites, left: { ...leftPanel, favourite: 1 } };

const itemOf = (favourite: number): MenuItem => ({
  act: 'open',
  enabled: true,
  favourite,
  kind: 'favourite',
  panel: 'left',
  title: text('core.picker.name', { name: { kind: 'text', value: 'Docs' } }),
});

const mounted = (shown: Snapshot = withFavourites): ReturnType<typeof useFavouriteTabs> =>
  renderHook(() => useFavouriteTabs('left', popup), { wrapper: coreWrapper(storeWith(shown)) }).result.current;

afterEach(() => {
  popup.mockClear();
});

describe('useFavouriteTabs', () => {
  describe('negative cases', () => {
    it('has no tabs before the snapshot', () => {
      const { result } = renderHook(() => useFavouriteTabs('left', popup), {
        wrapper: coreWrapper(createCoreStore()),
      });

      expect(result.current.tabs).toEqual([]);
    });

    it("a greyed tab's click calls nothing", () => {
      mockCore({});
      const model = mounted();

      model.tabs[1]?.open({ x: 0, y: 0 });

      expect(model.tabs[1]?.available).toBe(false);
      expect(calls()).toEqual([]);
    });

    it('a read-only list adds and moves nothing', () => {
      mockCore({});
      const model = mounted({ ...withFavourites, favourites: { ...favourites, readOnly: true } });

      model.add();
      model.move(3, 0);

      expect(model.readOnly).toBe(true);
      expect(calls()).toEqual([]);
    });

    it('drops a stale menu answer', async () => {
      let answer: (items: MenuItem[]) => void = () => undefined;
      const first = new Promise<MenuItem[]>((resolve) => {
        answer = resolve;
      });
      let turn = 0;
      mockCore({
        favouriteMenu: () => {
          turn += 1;

          return turn === 1 ? first : [itemOf(4)];
        },
      });
      const model = mounted();

      model.tabs[0]?.menu({ x: 1, y: 1 });
      model.tabs[3]?.menu({ x: 2, y: 2 });
      await waitFor(() => {
        expect(popup).toHaveBeenCalledWith([itemOf(4)], { x: 2, y: 2 });
      });
      answer([itemOf(1)]);
      await first;

      expect(popup).toHaveBeenCalledTimes(1);
    });
  });

  describe('positive cases', () => {
    it('reads the tabs, the panel marking its own', () => {
      const model = mounted();

      expect(model.tabs.map((tab) => [tab.id, tab.name, tab.kind, tab.available, tab.current])).toEqual([
        [1, 'Docs', 'folder', true, true],
        [2, 'Photos', 'folder', false, false],
        [3, 'Work', 'group', true, false],
        [4, 'Pair', 'both', true, false],
      ]);
      expect(model.addLabel).toBe('Add the folder to favourites');
      expect(model.readOnly).toBe(false);
    });

    it('a click opens the favourite in the panel', async () => {
      mockCore({ openFavourite: () => null });
      const model = mounted();

      model.tabs[3]?.open({ x: 0, y: 0 });

      await waitFor(() => {
        expect(calls()).toEqual([
          { args: { favourite: 4, panel: 'left', target: 'this-panel' }, command: 'open_favourite' },
        ]);
      });
    });

    it("a group's click and a right-click pop the tab's menu up at the point", async () => {
      mockCore({ favouriteMenu: (args) => [itemOf(Number(args.favourite))] });
      const model = mounted();

      model.tabs[2]?.open({ x: 5, y: 6 });
      await waitFor(() => {
        expect(popup).toHaveBeenCalledWith([itemOf(3)], { x: 5, y: 6 });
      });
      model.tabs[1]?.menu({ x: 7, y: 8 });

      await waitFor(() => {
        expect(popup).toHaveBeenLastCalledWith([itemOf(2)], { x: 7, y: 8 });
      });
      expect(calls()).toEqual([
        { args: { favourite: 3, panel: 'left' }, command: 'favourite_menu' },
        { args: { favourite: 2, panel: 'left' }, command: 'favourite_menu' },
      ]);
    });

    it("+ adds the panel's folder and a drop moves the tab", async () => {
      mockCore({ editFavourites: () => null });
      const model = mounted();

      model.add();
      model.move(3, 0);

      await waitFor(() => {
        expect(calls()).toEqual([
          { args: { edit: { both: false, kind: 'add', panel: 'left' } }, command: 'edit_favourites' },
          { args: { edit: { favourite: 3, group: null, index: 0, kind: 'move' } }, command: 'edit_favourites' },
        ]);
      });
    });
  });
});
