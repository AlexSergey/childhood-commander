import { useCallback, useEffect, useRef } from 'react';

import type { CoreState } from '../state/core-state';

import { useCoreStore } from './use-send';

// The physical key: a modifier pressed or released meanwhile changes `key`, never `code`.
const keyOf = (event: KeyboardEvent): string => (event.code === '' ? event.key : event.code);

const never = (): boolean => false;

/**
 * Keeps a key that the viewer or a question took from going on to what lies under it once it has closed: its repeats
 * run nothing, whatever modifiers are held by then. Returns what takes a press. While `isHeard`, which stays the same
 * function, the listeners of the page are still told of the repeats.
 *
 * A key is let go by its `keyup`, a blur of the window, or a new press of it, which is judged anew: so a `keyup` that
 * WebKit never sends, as for a letter let go while ⌘ is held, leaves nothing stuck.
 */
export const useTakenKeys = (isHeard: (state: CoreState) => boolean = never): ((event: KeyboardEvent) => void) => {
  const store = useCoreStore();
  const takenRef = useRef(new Set<string>());

  useEffect(() => {
    const taken = takenRef.current;
    // In the capture phase: before any listener of what lies under.
    const onKeyDown = (event: KeyboardEvent): void => {
      if (!event.repeat) {
        taken.delete(keyOf(event));

        return;
      }
      if (!taken.has(keyOf(event))) {
        return;
      }
      // Always: a question pauses the viewer's keys, and a held ⌘Q left alone is the system's Quit.
      event.preventDefault();
      if (!isHeard(store.getState())) {
        event.stopImmediatePropagation();
      }
    };
    const onKeyUp = (event: KeyboardEvent): void => {
      taken.delete(keyOf(event));
    };
    const onBlur = (): void => {
      taken.clear();
    };

    window.addEventListener('keydown', onKeyDown, true);
    window.addEventListener('keyup', onKeyUp, true);
    window.addEventListener('blur', onBlur);

    return (): void => {
      window.removeEventListener('keydown', onKeyDown, true);
      window.removeEventListener('keyup', onKeyUp, true);
      window.removeEventListener('blur', onBlur);
    };
  }, [isHeard, store]);

  return useCallback((event: KeyboardEvent): void => {
    if (!event.repeat) {
      takenRef.current.add(keyOf(event));
    }
  }, []);
};
