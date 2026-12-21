import type { FavouriteId, MenuItem, PanelId, ZoneId } from '../ipc/bindings.generated';
import type { MenuPoint, NativeMenuApi } from './use-native-menu';

import { favouriteMenu, zoneMenu } from '../ipc';

// The newest request: one menu is open at a time, so an older answer arriving after a newer one is dropped.
let newest = 0;

// Asks for a tab's menu and pops it up at `point`, unless a later request of either kind came meanwhile.
const popNewest = async (
  ask: () => Promise<MenuItem[]>,
  point: MenuPoint,
  popup: NativeMenuApi['popup'],
): Promise<void> => {
  newest += 1;
  const mine = newest;
  const items = await ask();

  if (mine === newest) {
    popup(items, point);
  }
};

/** Asks the core for the menu of `zone`'s tab and pops it up at `point`, unless a later request came meanwhile. */
export const popZoneMenu = (zone: ZoneId, point: MenuPoint, popup: NativeMenuApi['popup']): Promise<void> =>
  popNewest(() => zoneMenu(zone), point, popup);

/** The same of a favourite's tab in `panel`'s row. */
export const popFavouriteMenu = (
  panel: PanelId,
  favourite: FavouriteId,
  point: MenuPoint,
  popup: NativeMenuApi['popup'],
): Promise<void> => popNewest(() => favouriteMenu(panel, favourite), point, popup);
