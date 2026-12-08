import type { I18n } from '../i18n/i18n-context';
import type { Args } from '../i18n/translate';
import type { OperationProgress } from '../ipc/bindings.generated';
import type { OperationModel } from './models';

import { formatDuration, useI18n } from '../i18n';
import { cancelOperation } from '../ipc';
import { useCore } from '../state/store';
import { useSend } from './use-send';

type Amount = { readonly detail: string; readonly done: number; readonly total: null | number };

// The bytes when their total is known, else the items; an unknown item total is the dictionary's text.
const amountOf = (progress: OperationProgress, { t }: I18n): Amount => {
  if (progress.bytesTotal !== null) {
    const args: Args = {
      done: { kind: 'size', value: progress.bytesDone },
      total: { kind: 'size', value: progress.bytesTotal },
    };

    return { detail: t('ui.operation.bytes', args), done: progress.bytesDone, total: progress.bytesTotal };
  }
  const args: Args = {
    done: { kind: 'count', value: progress.itemsDone },
    total:
      progress.itemsTotal === null
        ? { kind: 'text', value: t('ui.operation.total-unknown') }
        : { kind: 'count', value: progress.itemsTotal },
  };

  return { detail: t('ui.operation.items', args), done: progress.itemsDone, total: progress.itemsTotal };
};

// Before its first progress an operation is planning, as it is while its phase says so.
const measure = (progress: null | OperationProgress, i18n: I18n): Amount => {
  if (progress === null || progress.phase === 'planning') {
    return { detail: i18n.t('ui.operation.planning'), done: 0, total: null };
  }
  const amount = amountOf(progress, i18n);
  if (progress.secondsLeft === null) {
    return amount;
  }

  return {
    ...amount,
    detail: i18n.t('ui.operation.time-left', {
      amount: { kind: 'text', value: amount.detail },
      time: { kind: 'text', value: formatDuration(progress.secondsLeft, i18n.locale) },
    }),
  };
};

/** The running operation, if any: its title, the item being handled and how far it is. */
export const useOperation = (): null | OperationModel => {
  const operation = useCore((state) => state.operation);
  const i18n = useI18n();
  const send = useSend();

  if (operation === null) {
    return null;
  }
  const { progress } = operation;

  return {
    cancel: (): void => {
      send(() => cancelOperation(operation.id));
    },
    current: progress?.phase === 'planning' ? null : (progress?.current ?? null),
    ...measure(progress, i18n),
    title: i18n.tText(operation.title),
  };
};
