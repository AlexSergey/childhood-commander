import type { Thumb } from '../../logic/sliding-rows';
import type { PlaceBarModel } from '../../logic/sliding-text';

/** Rows that scroll to the side while they are not wrapped: their bar, and the place, which other rows do not move. */
export type SideScroll = {
  readonly bar: PlaceBarModel;
  /** Other rows are drawn, or the view or the numbers have another width. */
  readonly onLaidOut: () => void;
  /** The rows of another file, which begin at their start; `null` once they are gone. */
  readonly onRows: (rows: HTMLElement | null) => void;
  readonly onScrolled: () => void;
};

/** What the rows are kept as wide as at least, so that shorter ones do not move the place. */
const LEAST_WIDTH = '--least-width';

const thumbOf = (rows: HTMLElement | null): null | Thumb =>
  rows === null || rows.dataset.wrapped === 'true' || rows.scrollWidth <= rows.clientWidth
    ? null
    : { from: rows.scrollLeft / rows.scrollWidth, length: rows.clientWidth / rows.scrollWidth };

export const createSideScroll = (): SideScroll => {
  const listeners = new Set<() => void>();
  let element: HTMLElement | null = null;
  let place = 0;
  let thumb: null | Thumb = null;

  const draw = (): void => {
    const next = thumbOf(element);

    if (next?.from !== thumb?.from || next?.length !== thumb?.length) {
      thumb = next;
      listeners.forEach((changed) => {
        changed();
      });
    }
  };

  const scrolled = (): void => {
    if (element === null) {
      return;
    }
    place = element.scrollLeft;
    if (place === 0) {
      element.style.removeProperty(LEAST_WIDTH);
    }
    draw();
  };

  return {
    bar: {
      onDrop: () => undefined,
      onGrab: () => undefined,
      onMove: (travel): void => {
        if (element !== null) {
          element.scrollLeft = travel * (element.scrollWidth - element.clientWidth);
          scrolled();
        }
      },
      subscribe: (changed) => {
        listeners.add(changed);

        return (): void => {
          listeners.delete(changed);
        };
      },
      thumb: () => thumb,
    },
    onLaidOut: (): void => {
      if (element === null) {
        return;
      }
      // Shorter rows end before the place, and the web view went back to their end. A scroll that no event has told of
      // yet is kept.
      const isAtTheEnd = element.scrollLeft >= element.scrollWidth - element.clientWidth - 1;

      if (element.dataset.wrapped === 'true' || !isAtTheEnd || element.scrollLeft > place) {
        place = element.scrollLeft;
      }
      if (place > 0) {
        element.style.setProperty(LEAST_WIDTH, `${String(place + element.clientWidth)}px`);
        element.scrollLeft = place;
      } else {
        element.style.removeProperty(LEAST_WIDTH);
      }
      draw();
    },
    onRows: (rows): void => {
      element = rows;
      place = 0;
      if (rows !== null) {
        rows.style.removeProperty(LEAST_WIDTH);
        rows.scrollLeft = 0;
      }
    },
    onScrolled: scrolled,
  };
};
