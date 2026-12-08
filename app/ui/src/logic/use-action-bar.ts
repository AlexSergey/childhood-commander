import type { ActionModel } from './models';

import { useI18n } from '../i18n';
import { runAction } from '../ipc';
import { useCore } from '../state/store';
import { keyLabel } from './key-label';
import { useSend } from './use-send';

/** The actions of the bar, each run on the active panel. */
export const useActionBar = (): readonly ActionModel[] => {
  const snapshot = useCore((state) => state.snapshot);
  const { tText } = useI18n();
  const send = useSend();

  if (snapshot === null) {
    return [];
  }

  const { active } = snapshot;

  return snapshot.actions.map((action) => {
    const [first] = action.keys;

    return {
      description: tText(action.description),
      id: action.id,
      key: first === undefined ? null : keyLabel(first),
      name: tText(action.name),
      run: (): void => {
        send(() => runAction(action.id, active));
      },
    };
  });
};
