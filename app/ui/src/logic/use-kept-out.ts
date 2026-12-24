import { useEffect } from 'react';

const QUICK_VIEW = '[data-quick-view]';

const isInside = (element: Element | null): element is HTMLElement =>
  element instanceof HTMLElement && element.closest(QUICK_VIEW) !== null;

/**
 * Keeps the keys out of the quick view while it is `shown`: what gets the focus in it loses it at once. A frame takes
 * the focus on a click whatever its parent does, and tells of it only by the window that loses it: it then gives the
 * focus back to the window.
 */
export const useKeptOut = (shown: boolean): void => {
  useEffect(() => {
    if (!shown) {
      return;
    }
    let turn = 0;
    const onFocusIn = ({ target }: FocusEvent): void => {
      if (target instanceof Element && !(target instanceof HTMLIFrameElement) && isInside(target)) {
        target.blur();
      }
    };
    const onBlur = (): void => {
      // Not before the press is over with: the web view would give the keys to the frame after all.
      turn = requestAnimationFrame(() => {
        const focused = document.activeElement;

        if (focused instanceof HTMLIFrameElement && isInside(focused)) {
          focused.blur();
          window.focus();
        }
      });
    };

    window.addEventListener('focusin', onFocusIn);
    window.addEventListener('blur', onBlur);

    return (): void => {
      cancelAnimationFrame(turn);
      window.removeEventListener('focusin', onFocusIn);
      window.removeEventListener('blur', onBlur);
    };
  }, [shown]);
};
