import { createContext, use, useSyncExternalStore } from 'react';

import { type CoreState, initialState } from './core-state';
import { type Action, reduce } from './reduce';

export type CoreStore = {
  readonly dispatch: (action: Action) => void;
  readonly getState: () => CoreState;
  readonly subscribe: (listener: () => void) => () => void;
};

export const createCoreStore = (): CoreStore => {
  let state = initialState;
  const listeners = new Set<() => void>();

  return {
    dispatch: (action): void => {
      const next = reduce(state, action);

      if (next === state) {
        return;
      }

      state = next;
      listeners.forEach((listener) => {
        listener();
      });
    },
    getState: () => state,
    subscribe: (listener) => {
      listeners.add(listener);

      return () => {
        listeners.delete(listener);
      };
    },
  };
};

export const CoreContext = createContext<CoreStore | null>(null);

/** Reads a part of the state; the selector must return a part of the state itself, not a new object. */
export const useCore = <T>(selector: (state: CoreState) => T): T => {
  const store = use(CoreContext);

  if (store === null) {
    throw new Error('useCore needs a CoreContext provider');
  }

  return useSyncExternalStore(store.subscribe, () => selector(store.getState()));
};
