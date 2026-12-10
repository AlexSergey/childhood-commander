import { createContext, use, useSyncExternalStore } from 'react';

import type { Event } from '../ipc/bindings.generated';

import { type CoreState, initialState } from './core-state';
import { type Action, reduce } from './reduce';

/** An event that asks the UI to act and changes no state: handed to its hook, not stored. */
export type CoreSignal = Extract<Event, { type: 'menu-activated' }>;

export type CoreStore = {
  readonly dispatch: (action: Action) => void;
  readonly getState: () => CoreState;
  /** Hands each signal event to `listener` as it is dispatched; signals change no state. */
  readonly listen: (listener: (signal: CoreSignal) => void) => () => void;
  readonly subscribe: (listener: () => void) => () => void;
};

const isSignal = (action: Action): action is CoreSignal => action.type === 'menu-activated';

export const createCoreStore = (): CoreStore => {
  let state = initialState;
  const listeners = new Set<() => void>();
  const signalListeners = new Set<(signal: CoreSignal) => void>();

  return {
    dispatch: (action): void => {
      if (isSignal(action)) {
        signalListeners.forEach((listener) => {
          listener(action);
        });

        return;
      }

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
    listen: (listener) => {
      signalListeners.add(listener);

      return () => {
        signalListeners.delete(listener);
      };
    },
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
