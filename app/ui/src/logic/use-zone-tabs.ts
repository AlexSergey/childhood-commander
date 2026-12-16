import type { PanelId } from '../ipc/bindings.generated';
import type { ZoneTabModel } from './models';
import type { NativeMenuApi } from './use-native-menu';

import { useI18n } from '../i18n';
import { actOnZone, openZone } from '../ipc';
import { useCore } from '../state/store';
import { useSend } from './use-send';
import { popZoneMenu } from './zone-menu';

/** The zones as tabs of a panel, the panel's own zone marked. */
export const useZoneTabs = (panel: PanelId, popup: NativeMenuApi['popup']): readonly ZoneTabModel[] => {
  const snapshot = useCore((state) => state.snapshot);
  const send = useSend();
  const { t, tText } = useI18n();

  if (snapshot === null) {
    return [];
  }

  return snapshot.zones.map((zone) => ({
    current: snapshot[panel].zone === zone.id,
    eject: zone.volume?.canEject
      ? {
          label: t('ui.zone.eject', { name: { kind: 'text', value: zone.name } }),
          run: (): void => {
            send(() => actOnZone(zone.id, 'eject'));
          },
        }
      : null,
    id: zone.id,
    kind: zone.kind,
    menu: (point): void => {
      send(async () => {
        await popZoneMenu(zone.id, point, popup);
      });
    },
    name: zone.name,
    notice: zone.notice === null ? null : tText(zone.notice),
    open: (): void => {
      send(() => openZone(panel, zone.id));
    },
    parts: zone.parts,
    volume:
      zone.volume === null
        ? null
        : {
            kind: zone.volume.kind,
            mounted: zone.volume.mounted,
            readOnly: zone.volume.readOnly,
            what: tText(zone.volume.what),
          },
  }));
};
