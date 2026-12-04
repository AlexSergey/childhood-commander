import type { OperationModel } from './models';

import { useI18n } from '../i18n';
import { cancelOperation } from '../ipc';
import { useCore } from '../state/store';
import { useSend } from './use-send';

/** The running operation, if any. */
export const useOperation = (): null | OperationModel => {
  const operation = useCore((state) => state.operation);
  const { t } = useI18n();
  const send = useSend();

  if (operation === null) {
    return null;
  }

  const { itemsDone, itemsTotal } = operation.progress;

  return {
    cancel: (): void => {
      send(() => cancelOperation(operation.id));
    },
    done: itemsDone,
    label: t('ui.operation.running', {
      done: { kind: 'count', value: itemsDone },
      total:
        itemsTotal === null
          ? { kind: 'text', value: t('ui.operation.total-unknown') }
          : { kind: 'count', value: itemsTotal },
    }),
    total: itemsTotal,
  };
};
