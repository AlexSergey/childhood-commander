import { useEffect, useLayoutEffect, useRef } from 'react';

import type { PanelId } from '../ipc/bindings.generated';

import { isComposing } from '../kit/composing';
import { isFilterKeyIn } from './filter-keys';
import { isAppKey, isFileCommand, runnable } from './use-keymap';
import { useCoreStore } from './use-send';

/**
 * While `open`, the focus goes back to what had it when the view opened, as the view closes; not when something else
 * took it meanwhile (the view's own list, gone, leaves it to the body).
 */
export const useFocusReturn = (open: boolean): void => {
  const returnToRef = useRef<Element | null>(null);

  // Taken before the view's own list takes the focus (layout effects run before the children's effects).
  useLayoutEffect(() => {
    if (open) {
      returnToRef.current = document.activeElement;
    }
  }, [open]);

  useEffect(() => {
    if (!open) {
      return;
    }

    return (): void => {
      if (returnToRef.current instanceof HTMLElement && document.activeElement === document.body) {
        returnToRef.current.focus();
      }
    };
  }, [open]);
};

/**
 * Binds `keys` of the view over `panel` on the window while `open` and not `paused`: only the app's keys reach it
 * (`isAppKey`), and the keys of the panel's filter field that are not its text's (`isFilterKeyIn`), as the rows they
 * act on are covered. It is the one of the last render, the listener staying bound. A file command's key is always
 * taken: left alone, the native menu would run it on the panel, on entries the open view covers. Any other key of an
 * input method composing is its own.
 */
export const useWindowKeys = (
  panel: PanelId,
  open: boolean,
  paused: boolean,
  keys: ((event: KeyboardEvent) => void) | null,
): void => {
  const store = useCoreStore();
  const keysRef = useRef<((event: KeyboardEvent) => void) | null>(null);

  useLayoutEffect(() => {
    keysRef.current = keys;
  });

  useEffect(() => {
    if (!open || paused) {
      return;
    }

    const onKeyDown = (event: KeyboardEvent): void => {
      const snapshot = runnable(store.getState(), false);

      // With the viewer open over it the keys are the viewer's (`useViewerKeys`).
      if (snapshot?.viewer !== null || !(isAppKey(event) || isFilterKeyIn(panel, event))) {
        return;
      }
      if (isFileCommand(event, snapshot)) {
        event.preventDefault();
      }

      if (!isComposing(event)) {
        keysRef.current?.(event);
      }
    };

    window.addEventListener('keydown', onKeyDown);

    return (): void => {
      window.removeEventListener('keydown', onKeyDown);
    };
  }, [open, panel, paused, store]);
};
