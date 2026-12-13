import type { PanelId } from '../ipc/bindings.generated';
import type { ZoneTabModel } from './models';

import { useI18n } from '../i18n';
import { openZone } from '../ipc';
import { useCore } from '../state/store';
import { useSend } from './use-send';

/** The zones as tabs of a panel, the panel's own zone marked. */
export const useZoneTabs = (panel: PanelId): readonly ZoneTabModel[] => {
  const snapshot = useCore((state) => state.snapshot);
  const send = useSend();
  const { tText } = useI18n();

  if (snapshot === null) {
    return [];
  }

  return snapshot.zones.map((zone) => ({
    current: snapshot[panel].zone === zone.id,
    id: zone.id,
    kind: zone.kind,
    name: zone.name,
    notice: zone.notice === null ? null : tText(zone.notice),
    open: (): void => {
      send(() => openZone(panel, zone.id));
    },
    parts: zone.parts,
  }));
};
