import type { PointerModel } from '../../logic/models';

/** The selecting pointer over the rows. */
export type TextDrag = {
  readonly dispose: () => void;
  /** The rows were scrolled: another text is under the pointer. */
  readonly onScrolled: () => void;
};

/** How far a millisecond scrolls for each pixel that the pointer is past the edge, and at most. */
const SPEED = 0.02;
const FASTEST = 4;

/** The longest time between two frames that is scrolled for: after a pause the text does not leap. */
const LONGEST = 50;

/** How far `at` is past the edges, below 0 before the first one. */
const pastEdges = (at: number, first: number, last: number): number =>
  at < first ? at - first : at > last ? at - last : 0;

const wayOf = (past: number, ms: number): number =>
  Math.sign(past) * Math.ceil(Math.min(Math.abs(past) * SPEED, FASTEST) * ms);

/**
 * Has the pointer select in the rows of `element`, where `at` tells what is under it: a press, a drag, which goes on
 * outside the window until the button is let go, and past an edge of the rows a scroll for as long as it is there. The
 * web view selects nothing itself.
 */
export const createTextDrag = <Point>(
  element: HTMLElement,
  pointer: PointerModel<Point>,
  at: (element: HTMLElement, x: number, y: number) => null | Point,
): TextDrag => {
  // Where the pointer is while it drags.
  let held: null | { readonly x: number; readonly y: number } = null;
  let frame: null | number = null;
  let before: null | number = null;

  const stopScroll = (): void => {
    if (frame !== null) {
      cancelAnimationFrame(frame);
    }
    frame = null;
    before = null;
  };
  const end = (): void => {
    held = null;
    stopScroll();
  };
  const follow = (): void => {
    const point = held === null ? null : at(element, held.x, held.y);

    if (point !== null) {
      pointer.onDrag(point);
    }
  };
  /** How far the pointer is past the edges, each way the rows scroll. */
  const past = (): { readonly x: number; readonly y: number } => {
    if (held === null) {
      return { x: 0, y: 0 };
    }
    const { bottom, left, right, top } = element.getBoundingClientRect();

    return {
      x: element.dataset.wrapped === 'false' ? pastEdges(held.x, left, right) : 0,
      y: pastEdges(held.y, top, bottom),
    };
  };
  const scroll = (now: number): void => {
    const { x, y } = past();

    if (x === 0 && y === 0) {
      stopScroll();

      return;
    }
    const ms = Math.min(before === null ? 0 : now - before, LONGEST);

    before = now;
    // The rows tell of the scroll, and the end of the selection follows.
    element.scrollTop += wayOf(y, ms);
    element.scrollLeft += wayOf(x, ms);
    frame = requestAnimationFrame(scroll);
  };

  const onPointerDown = (event: PointerEvent): void => {
    if (event.button === 0) {
      element.setPointerCapture(event.pointerId);
    }
  };
  // It counts the clicks, which `pointerdown` does not.
  const onMouseDown = (event: MouseEvent): void => {
    end();
    // ⌃ with a click asks for a menu.
    const point = event.button === 0 && !event.ctrlKey ? at(element, event.clientX, event.clientY) : null;

    if (point === null) {
      return;
    }
    pointer.onPress(point, event.detail, event.shiftKey);
    // A pointer that trembles after a double click would take the word away.
    held = event.detail > 1 ? null : { x: event.clientX, y: event.clientY };
  };
  const onPointerMove = (event: MouseEvent): void => {
    if (held === null) {
      return;
    }
    // A release is not always delivered: a menu may take it.
    if ((event.buttons & 1) === 0) {
      end();

      return;
    }
    held = { x: event.clientX, y: event.clientY };
    follow();

    const { x, y } = past();

    if (frame === null && (x !== 0 || y !== 0)) {
      frame = requestAnimationFrame(scroll);
    }
  };
  const onSelectStart = (event: Event): void => {
    event.preventDefault();
  };

  const ends = ['pointerup', 'pointercancel', 'lostpointercapture'] as const;

  element.addEventListener('pointerdown', onPointerDown);
  element.addEventListener('mousedown', onMouseDown);
  element.addEventListener('pointermove', onPointerMove);
  element.addEventListener('selectstart', onSelectStart);
  ends.forEach((type) => {
    element.addEventListener(type, end);
  });
  window.addEventListener('blur', end);

  return {
    dispose: (): void => {
      end();
      element.removeEventListener('pointerdown', onPointerDown);
      element.removeEventListener('mousedown', onMouseDown);
      element.removeEventListener('pointermove', onPointerMove);
      element.removeEventListener('selectstart', onSelectStart);
      ends.forEach((type) => {
        element.removeEventListener(type, end);
      });
      window.removeEventListener('blur', end);
    },
    onScrolled: follow,
  };
};
