/** What is asked of the bar over the text shown. */
export type FindAct = 'close' | 'go-to' | 'next' | 'open' | 'previous';

// The keys, the palette and the menus reach the bar over the text shown by this event of the window.
const FIND = 'viewer-text-find';

/** Asks for `act`; whether there was a bar to do it. */
export const askFind = (act: FindAct): boolean =>
  !window.dispatchEvent(new CustomEvent<FindAct>(FIND, { cancelable: true, detail: act }));

/** Has `run` called for each act asked for, until what is returned is; it tells whether it did it. */
export const onFind = (run: (act: FindAct) => boolean): (() => void) => {
  const onAct = (event: Event): void => {
    if (run((event as CustomEvent<FindAct>).detail)) {
      event.preventDefault();
    }
  };

  window.addEventListener(FIND, onAct);

  return (): void => {
    window.removeEventListener(FIND, onAct);
  };
};
