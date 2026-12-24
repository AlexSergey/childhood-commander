// The keys, the palette and the menus reach the list of the text shown by this event of the window.
const ENCODINGS = 'viewer-text-encodings';

/** Gives the focus to the list of the encodings, if a text is shown. */
export const focusEncodings = (): void => {
  window.dispatchEvent(new Event(ENCODINGS));
};

/** Has `focus` called each time the list is asked for, until what is returned is. */
export const onEncodings = (focus: () => void): (() => void) => {
  window.addEventListener(ENCODINGS, focus);

  return (): void => {
    window.removeEventListener(ENCODINGS, focus);
  };
};
