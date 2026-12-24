import type { KeyboardEvent, MouseEvent } from 'react';

/** The click sorts and the focus stays where it was, so Enter and Space stay the list's. */
export const keepFocus = (event: MouseEvent): void => {
  event.preventDefault();
};

/**
 * A button is pressed again on every repeat of a held Enter (Space presses it once, when released): one press, one
 * sort.
 */
export const pressOnce = (event: KeyboardEvent): void => {
  if (event.repeat && event.key === 'Enter') {
    event.preventDefault();
  }
};
