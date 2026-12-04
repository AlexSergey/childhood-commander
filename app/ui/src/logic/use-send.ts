import { use, useCallback } from 'react';

import { send } from '../state/connect';
import { CoreContext, type CoreStore } from '../state/store';

/** The store the logic sends through; the hooks never build a command outside `send`. */
export const useCoreStore = (): CoreStore => {
  const store = use(CoreContext);

  if (store === null) {
    throw new Error('The logic hooks need a CoreContext provider');
  }

  return store;
};

/** Sends a command through the store: its refusal lands in the state, not in an exception. */
export const useSend = (): ((command: () => Promise<void>) => void) => {
  const store = useCoreStore();

  return useCallback(
    (command) => {
      void send(store, command);
    },
    [store],
  );
};
