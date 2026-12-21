import type { FavouriteTabView, PanelId } from '../ipc/bindings.generated';
import type { FavouriteTabsModel } from './models';
import type { NativeMenuApi } from './use-native-menu';

import { useI18n } from '../i18n';
import { editFavourites, openFavourite } from '../ipc';
import { useCore } from '../state/store';
import { useSend } from './use-send';
import { popFavouriteMenu } from './zone-menu';

// No tabs before the snapshot: one array, so the selector returns the same value each time.
const NONE: readonly FavouriteTabView[] = [];

/**
 * The favourites as tabs of a panel's row: a folder's or a both-panels tab opens it in the panel, a group's pops its
 * folders up, a right-click pops the tab's menu up (the newest request wins); a tab not available does nothing on a
 * click. `+` adds the panel's folder; a drop moves a tab among the favourites; neither while the list is read-only.
 */
export const useFavouriteTabs = (panel: PanelId, popup: NativeMenuApi['popup']): FavouriteTabsModel => {
  const favourites = useCore((state) => state.snapshot?.favourites.tabs ?? NONE);
  const readOnly = useCore((state) => state.snapshot?.favourites.readOnly ?? false);
  const shown = useCore((state) => state.snapshot?.[panel].favourite ?? null);
  const send = useSend();
  const { t } = useI18n();

  const menu = (id: number, point: { readonly x: number; readonly y: number }): void => {
    send(async () => {
      await popFavouriteMenu(panel, id, point, popup);
    });
  };

  return {
    add: (): void => {
      if (!readOnly) {
        send(() => editFavourites({ both: false, kind: 'add', panel }));
      }
    },
    addLabel: t('ui.favourites.add'),
    move: (favourite, index): void => {
      if (!readOnly) {
        send(() => editFavourites({ favourite, group: null, index, kind: 'move' }));
      }
    },
    readOnly,
    tabs: favourites.map((tab) => ({
      available: tab.available,
      current: shown === tab.id,
      id: tab.id,
      kind: tab.kind,
      menu: (point): void => {
        menu(tab.id, point);
      },
      name: tab.name,
      open: (point): void => {
        if (tab.kind === 'group') {
          menu(tab.id, point);
        } else if (tab.available) {
          send(() => openFavourite(panel, tab.id, 'this-panel'));
        }
      },
    })),
  };
};
