import { useEffect } from 'react';

import type { Completions } from './models';

import { CommandRefused, completeFolder } from '../ipc';
import { useCore } from '../state/store';
import { NO_COMPLETIONS } from './question-model';
import { useSend } from './use-send';

/**
 * The folders that complete the text of `field` in the question `question`: each change of a field that completes asks
 * the core, and the answer is given only while it is for the field's current text (`pending` until it comes). A field
 * that does not complete, or none, asks nothing.
 */
export const useCompletions = (
  field: null | { readonly completes: boolean; readonly text: string },
  question: null | number,
): Completions => {
  const answered = useCore((state) => state.completions);
  const send = useSend();
  const asking = field?.completes === true && question !== null;
  const text = field?.text ?? '';

  useEffect(() => {
    if (asking) {
      // A request of the UI's own: it keeps the notice, and one that comes after its dialog is answered or closed
      // (`unknown-question`) says nothing.
      send(async () => {
        try {
          await completeFolder(question, text);
        } catch (error) {
          if (!(error instanceof CommandRefused && error.refusal.code === 'unknown-question')) {
            throw error;
          }
        }
      }, 'keeps');
    }
  }, [asking, question, send, text]);

  if (!asking) {
    return NO_COMPLETIONS;
  }

  return answered?.question === question && answered.text === text
    ? { common: answered.common, items: answered.items, pending: false }
    : { ...NO_COMPLETIONS, pending: true };
};
