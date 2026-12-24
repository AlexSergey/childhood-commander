import { type RefObject, useEffect } from 'react';

import { onLendPageFocus } from './page-focus';

/** The `sandbox` of the page's frame: every restriction, no exception. */
export const PAGE_SANDBOX = '';

/**
 * How long the page has the focus for a chord, in milliseconds: until the native menu, which gets the key after the
 * window, has done its Copy or Select All. No event tells the end: the keys are let go in the page. A key pressed
 * meanwhile is the page's, so it is shorter than the time from one chord to the next key.
 */
const LENT_FOR = 100;

/**
 * Keeps the keys the viewer's while a page is shown in `frame`, inside the document `sheet`. A frame with the focus
 * hands no key to the window, and a page without scripts cannot either: so a press in it gives the focus back to
 * `sheet`, with what it selects left selected. Until something else of the viewer is pressed or has the focus, the page
 * then gets it for each chord that copies or selects (`lendPageFocus`). Tab alone takes the focus into the page to stay,
 * and the one that leaves the page does not leave the viewer. Not while it is not `listening`: the quick view's page
 * has no keys to keep.
 */
export const usePageFocus = (
  frame: RefObject<HTMLIFrameElement | null>,
  sheet: RefObject<HTMLElement | null>,
  listening: boolean,
): void => {
  useEffect(() => {
    if (!listening) {
      return;
    }
    let isTab = false;
    let isInside = false;
    let isLent = false;
    let pressed: HTMLIFrameElement | null = null;
    let turn = 0;
    let lent = 0;

    const onKeyDown = ({ key }: KeyboardEvent): void => {
      isTab = key === 'Tab';
    };
    const onKeyUp = (): void => {
      isTab = false;
    };
    const giveBack = (): void => {
      isLent = false;
      if (document.activeElement === frame.current) {
        sheet.current?.focus();
      }
    };
    const onBlur = (): void => {
      if (!isLent && frame.current !== null && document.activeElement === frame.current) {
        isInside = isTab;
        pressed = isTab ? null : frame.current;
        if (!isTab) {
          // Not before the press is over with: the web view would give the keys to the frame after all.
          turn = requestAnimationFrame(giveBack);
        }
      }
      // The frame has the key let go.
      isTab = false;
    };
    const lend = (): boolean => {
      // The page read anew stands in another frame.
      if (pressed === null || pressed !== frame.current) {
        return false;
      }
      isLent = true;
      pressed.focus();
      clearTimeout(lent);
      lent = window.setTimeout(giveBack, LENT_FOR);

      return true;
    };
    const onPointerDown = (): void => {
      pressed = null;
    };
    const onFocusIn = ({ target }: FocusEvent): void => {
      if (target !== frame.current && target !== sheet.current) {
        pressed = null;
      }
      if (!isInside || target === frame.current) {
        return;
      }
      isInside = false;
      const viewer = sheet.current?.closest('section') ?? sheet.current;

      if (target instanceof Element && viewer?.contains(target) !== true && target.closest('dialog') === null) {
        sheet.current?.focus();
      }
    };
    const stopLending = onLendPageFocus(lend);

    window.addEventListener('keydown', onKeyDown, true);
    window.addEventListener('keyup', onKeyUp, true);
    window.addEventListener('blur', onBlur);
    window.addEventListener('pointerdown', onPointerDown, true);
    window.addEventListener('focusin', onFocusIn);

    return (): void => {
      stopLending();
      clearTimeout(lent);
      cancelAnimationFrame(turn);
      window.removeEventListener('keydown', onKeyDown, true);
      window.removeEventListener('keyup', onKeyUp, true);
      window.removeEventListener('blur', onBlur);
      window.removeEventListener('pointerdown', onPointerDown, true);
      window.removeEventListener('focusin', onFocusIn);
    };
  }, [frame, listening, sheet]);
};
