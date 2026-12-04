import type { ReactElement, ReactNode } from 'react';

import type { Snapshot } from '../ipc/bindings.generated';
import type { CoreStore } from '../state/store';

import { I18nProvider } from '../i18n';
import { CoreContext, createCoreStore } from '../state/store';
import { dictionary } from '../test/fixtures';

/** A wrapper for `renderHook`: the store and the English dictionary of the fixtures. */
export const coreWrapper =
  (store: CoreStore) =>
  ({ children }: { readonly children: ReactNode }): ReactElement => (
    <CoreContext value={store}>
      <I18nProvider core={dictionary} locale="en">
        {children}
      </I18nProvider>
    </CoreContext>
  );

/** A store that already holds the snapshot, as after `hello`. */
export const storeWith = (snapshot: Snapshot): CoreStore => {
  const store = createCoreStore();

  store.dispatch({ snapshot, type: 'snapshot-loaded' });

  return store;
};
