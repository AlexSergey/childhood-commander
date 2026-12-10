import { useState } from 'react';

import type { KeyCommand } from '../ipc/bindings.generated';
import type { ButtonBarModel } from './models';

import { useI18n } from '../i18n';
import { editUserCommands } from '../ipc';
import { useCore } from '../state/store';
import { useSend } from './use-send';

/** The bar of `snapshot.buttons`, `null` while it is hidden or before the snapshot. */
export const useButtonBar = (runCommand: (command: KeyCommand) => void): ButtonBarModel | null => {
  const bar = useCore((state) => state.snapshot?.buttons ?? null);
  const { t, tText } = useI18n();
  const send = useSend();
  const [arranging, setArranging] = useState(false);

  if (!bar?.shown) {
    // A hidden bar is not being arranged: it comes back as it is used, not as it was left.
    if (arranging) {
      setArranging(false);
    }

    return null;
  }

  return {
    arrangeHint: t('ui.buttons.arrange-hint'),
    arrangeLabel: t('ui.buttons.edit'),
    arranging,
    buttons: bar.buttons.map((button) => {
      const title = tText(button.title);

      return {
        enabled: button.enabled,
        id: button.id,
        label: button.label === '' ? title : button.label,
        run: (): void => {
          if (button.enabled && !arranging) {
            runCommand(button.runs);
          }
        },
        symbol: button.symbol,
        title,
      };
    }),
    doneLabel: t('ui.buttons.done'),
    label: t('ui.kit.buttons'),
    move: (id, to): void => {
      send(() => editUserCommands({ id, kind: 'move-button', to }));
    },
    startArranging: (): void => {
      setArranging(true);
    },
    stopArranging: (): void => {
      setArranging(false);
    },
  };
};
