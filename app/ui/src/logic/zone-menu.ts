import type { ZoneId } from '../ipc/bindings.generated';
import type { MenuPoint, NativeMenuApi } from './use-native-menu';

import { zoneMenu } from '../ipc';

// The newest request: one menu is open at a time, so an older answer arriving after a newer one is dropped.
let newest = 0;

/** Asks the core for the menu of `zone`'s tab and pops it up at `point`, unless a later request came meanwhile. */
export const popZoneMenu = async (zone: ZoneId, point: MenuPoint, popup: NativeMenuApi['popup']): Promise<void> => {
  newest += 1;
  const mine = newest;
  const items = await zoneMenu(zone);

  if (mine === newest) {
    popup(items, point);
  }
};
