import type { Event, Refusal } from '../ipc/bindings.generated';
import type { CoreStore } from './store';

import { asRefusal, CommandRefused, getAppInfo, getDictionary, getSettings, hello, subscribe } from '../ipc';

const refusedOrThrow = (store: CoreStore, error: unknown): Refusal => {
  if (!(error instanceof CommandRefused)) {
    throw error;
  }

  store.dispatch({ refusal: error.refusal, type: 'command-refused' });

  return error.refusal;
};

/**
 * What a command that succeeds does to the notice: a user's command clears it; a row request the list makes as it
 * scrolls or resizes keeps it, as the user did nothing the notice was about.
 */
export type NoticeRule = 'clears' | 'keeps';

/**
 * Sends a command, records its refusal or clears the last one, and returns this command's own refusal (null when it
 * succeeded). The only way `logic/` sends commands.
 */
export const send = async (
  store: CoreStore,
  command: () => Promise<void>,
  notice: NoticeRule = 'clears',
): Promise<null | Refusal> => {
  const before = store.getState().notice;

  try {
    await command();
    if (notice === 'clears') {
      store.dispatch({ before, type: 'command-done' });
    }

    return null;
  } catch (error) {
    return refusedOrThrow(store, error);
  }
};

const connections = new WeakMap<CoreStore, Promise<void>>();

// A dictionary applies only while its locale is the current one: a slower, older load never overwrites a newer one.
const loadDictionary = async (store: CoreStore, locale: string): Promise<void> => {
  try {
    const dictionary = await getDictionary(locale);

    if (store.getState().snapshot?.locale === locale) {
      store.dispatch({ dictionary, type: 'dictionary-loaded' });
    }
  } catch (error) {
    refusedOrThrow(store, error);
  }
};

// A refused read leaves the settings null and shows the notice; the start goes on.
const loadSettings = async (store: CoreStore): Promise<void> => {
  try {
    store.dispatch({ settings: await getSettings(), type: 'settings-loaded' });
  } catch (error) {
    refusedOrThrow(store, error);
  }
};

const start = async (store: CoreStore): Promise<void> => {
  // Events that arrive before the snapshot is applied wait here; they are replayed on top of it, in order.
  let waiting: Event[] | null = [];

  const apply = (event: Event): void => {
    store.dispatch(event);

    if (event.type === 'locale-changed') {
      void loadDictionary(store, event.locale);
    }
  };

  try {
    await subscribe((event) => {
      if (waiting === null) {
        apply(event);
      } else {
        waiting.push(event);
      }
    });

    const snapshot = await hello(navigator.languages);

    store.dispatch({ snapshot, type: 'snapshot-loaded' });

    const replay = waiting;

    waiting = null;
    replay.forEach(apply);

    const [, , info] = await Promise.all([
      loadDictionary(store, store.getState().snapshot?.locale ?? snapshot.locale),
      loadSettings(store),
      getAppInfo(),
    ]);

    store.dispatch({ info, type: 'app-info-loaded' });
  } catch (error) {
    // Whatever failed is shown to the user once; the connection never ends as an unobserved rejection. Events no
    // longer wait for a snapshot that may never come.
    waiting = null;
    store.dispatch({ refusal: asRefusal(error), type: 'command-refused' });
  }
};

/**
 * Subscribes to the core's events first, then asks `hello` and loads the dictionary, the settings and the app info. Runs once per
 * store, so React's `StrictMode` does not connect twice.
 */
export const connectCore = (store: CoreStore): Promise<void> => {
  const existing = connections.get(store);

  if (existing !== undefined) {
    return existing;
  }

  const connection = start(store);

  connections.set(store, connection);

  return connection;
};
