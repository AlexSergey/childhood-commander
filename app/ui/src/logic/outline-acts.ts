/** What is asked of the outline of the document shown: `turn` shows it or hides it. */
export type OutlineAct = 'hide' | 'turn';

// The keys and the palette reach the outline of the document shown by this event of the window.
const OUTLINE = 'viewer-document-outline';

/** Asks for `act`; whether there was an outline to do it. */
export const askOutline = (act: OutlineAct): boolean =>
  !window.dispatchEvent(new CustomEvent<OutlineAct>(OUTLINE, { cancelable: true, detail: act }));

/** Has `run` called for each act asked for, until what is returned is; it tells whether it did it. */
export const onOutline = (run: (act: OutlineAct) => boolean): (() => void) => {
  const onAct = (event: Event): void => {
    if (run((event as CustomEvent<OutlineAct>).detail)) {
      event.preventDefault();
    }
  };

  window.addEventListener(OUTLINE, onAct);

  return (): void => {
    window.removeEventListener(OUTLINE, onAct);
  };
};
