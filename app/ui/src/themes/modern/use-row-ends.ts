import { type RefObject, useCallback, useLayoutEffect, useState } from 'react';

// Sizes are fractions of a pixel: a rest this small is no more of the row.
const REST = 1;

type Ends = {
  /** The ends of the scrolled row with more behind them: `start`, `end`, `start end`; undefined for none. */
  readonly more: string | undefined;
  /** Looks again, as the row scrolls. */
  readonly onScroll: () => void;
};

/** Which ends of a row that scrolls sideways have more behind them: on each drawing, each new width and each scroll. */
export const useRowEnds = (row: RefObject<HTMLElement | null>): Ends => {
  const [more, setMore] = useState<string>();

  const look = useCallback((): void => {
    const shown = row.current;
    if (shown === null) {
      return;
    }
    const before = shown.scrollLeft;
    const after = shown.scrollWidth - shown.clientWidth - before;
    const ends = [...(before > REST ? ['start'] : []), ...(after > REST ? ['end'] : [])].join(' ');
    setMore(ends === '' ? undefined : ends);
  }, [row]);

  useLayoutEffect(look);

  useLayoutEffect(() => {
    const shown = row.current;
    const observer = typeof ResizeObserver === 'undefined' || shown === null ? null : new ResizeObserver(look);
    if (shown !== null) {
      observer?.observe(shown);
    }

    return (): void => {
      observer?.disconnect();
    };
  }, [look, row]);

  return { more, onScroll: look };
};
