import { useEffect } from 'react';

import { isAppKey } from './use-keymap';
import { useCoreStore } from './use-send';
import { viewerBinding } from './viewer-binding';

/** Whether the notes have the key: they scroll in a place of their own. */
const isInNotes = ({ target }: KeyboardEvent): boolean =>
  target instanceof Element && target.closest('[role="status"]') !== null;

/** Whether a modifier other than ⌥ is held. */
const isModified = (event: KeyboardEvent): boolean => event.ctrlKey || event.metaKey || event.shiftKey;

/**
 * Gives `onKey` the keys that move the rows shown, wherever the focus is in the viewer, while it `isListening`: none of
 * a field, of the notes or bound to an act of the viewer. A key it has a use for is taken.
 */
export const useRowsKeys = (isListening: boolean, onKey: (key: string, withOption: boolean) => boolean): void => {
  const store = useCoreStore();

  useEffect(() => {
    if (!isListening) {
      return;
    }
    const onKeyDown = (event: KeyboardEvent): void => {
      const isBound = viewerBinding(event, store.getState().snapshot?.viewerKeymap ?? []) !== undefined;

      if (event.defaultPrevented || isModified(event) || !isAppKey(event) || isInNotes(event) || isBound) {
        return;
      }
      if (onKey(event.key, event.altKey)) {
        event.preventDefault();
      }
    };

    window.addEventListener('keydown', onKeyDown);

    return (): void => {
      window.removeEventListener('keydown', onKeyDown);
    };
  }, [isListening, onKey, store]);
};
