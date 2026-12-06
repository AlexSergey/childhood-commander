import { useCallback, useState } from 'react';

import type { SettingView } from '../ipc/bindings.generated';
import type { DividerModel } from './models';

import { useI18n } from '../i18n';
import { updateSetting } from '../ipc';
import { send } from '../state/connect';
import { useCore } from '../state/store';
import { useCoreStore } from './use-send';

const KEY = 'core.ui.divider';
const PER_MILLE = 1000;

const findDivider = (settings: readonly SettingView[] | undefined): null | SettingView =>
  settings?.find((setting) => setting.key === KEY) ?? null;

/** The divider between the panels, read from the core's setting `core.ui.divider` (per mille of the width). */
export const useDivider = (): DividerModel | null => {
  const setting = useCore((state) => findDivider(state.settings?.settings));
  const store = useCoreStore();
  const { tText } = useI18n();
  // The place just committed, shown until the core answers: the stored value comes back by `setting-changed`.
  const [pending, setPending] = useState<null | number>(null);

  const commit = useCallback(
    (fraction: number): void => {
      setPending(fraction);
      void send(store, () => updateSetting({ key: KEY, value: Math.round(fraction * PER_MILLE) })).then(() => {
        setPending(null);
      });
    },
    [store],
  );

  if (setting?.kind.kind !== 'number' || typeof setting.value !== 'number') {
    return null;
  }

  return {
    commit,
    fraction: pending ?? setting.value / PER_MILLE,
    label: tText(setting.label),
    max: setting.kind.max / PER_MILLE,
    min: setting.kind.min / PER_MILLE,
    steps: PER_MILLE,
  };
};
