/** What is asked of the selection in the text shown. */
export type SelectionAct = 'copy' | 'select-all';

// The keys and the palette reach the selection by this event of the window.
const SELECTION = 'viewer-text-selection';

export const askSelection = (act: SelectionAct): void => {
  window.dispatchEvent(new CustomEvent<SelectionAct>(SELECTION, { detail: act }));
};

/** Has `run` called for each act asked for, until what is returned is. */
export const onSelection = (run: (act: SelectionAct) => void): (() => void) => {
  const onAct = (event: Event): void => {
    run((event as CustomEvent<SelectionAct>).detail);
  };

  window.addEventListener(SELECTION, onAct);

  return (): void => {
    window.removeEventListener(SELECTION, onAct);
  };
};
