// The keys of the viewer reach the page shown by this event of the window.
const LEND = 'viewer-page-focus';

/**
 * Gives the focus to the page shown for the chord whose keydown is under way, so that what the web view or the native
 * menu does by it is done in the page. Whether it did: only a page that was pressed takes it.
 */
export const lendPageFocus = (): boolean => !window.dispatchEvent(new CustomEvent(LEND, { cancelable: true }));

/** Has `run` called when the focus is to be lent, until what is returned is; it tells whether it took it. */
export const onLendPageFocus = (run: () => boolean): (() => void) => {
  const onLend = (event: Event): void => {
    if (run()) {
      event.preventDefault();
    }
  };

  window.addEventListener(LEND, onLend);

  return (): void => {
    window.removeEventListener(LEND, onLend);
  };
};
