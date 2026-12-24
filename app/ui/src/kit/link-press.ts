import { type KeyboardEvent, type MouseEvent, useRef } from 'react';

type LinkPress = {
  readonly onClick: (event: MouseEvent) => void;
  readonly onKeyDown: (event: KeyboardEvent) => void;
  readonly onMouseDown: () => void;
};

/** Where the selection begins and ends; nothing when nothing is selected. */
const selected = (): readonly unknown[] => {
  const selection = window.getSelection();

  return selection === null || selection.isCollapsed
    ? []
    : [selection.anchorNode, selection.anchorOffset, selection.focusNode, selection.focusOffset];
};

/**
 * The handlers of a link of a document: a press and Enter follow it. A press that selected some words does not, and one
 * in a `summary` does not open its details too.
 */
export const useLinkPress = (follow: () => void): LinkPress => {
  const beforeRef = useRef<readonly unknown[]>([]);

  return {
    onClick: (event): void => {
      const now = selected();

      event.preventDefault();
      // What was selected before may still be: not every web view drops it before the click.
      if (now.every((part, at) => part === beforeRef.current[at])) {
        follow();
      }
    },
    onKeyDown: (event): void => {
      if (event.key === 'Enter') {
        event.preventDefault();
        // Held, it would ask again as soon as the question it asked is cancelled.
        if (!event.repeat) {
          follow();
        }
      }
    },
    onMouseDown: (): void => {
      beforeRef.current = selected();
    },
  };
};
