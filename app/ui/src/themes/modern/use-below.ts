import { type RefObject, useCallback, useEffect, useState } from 'react';

/** What of a box that scrolls is below its view: `none` when it fits, `end` when it does not and its end is in view. */
export type Below = 'end' | 'more' | 'none';

const belowOf = (box: HTMLElement): Below => {
  if (box.scrollHeight <= box.clientHeight) {
    return 'none';
  }

  // The place of a scroll may be a part of a pixel, and in a zoomed page it stops a whole one short of the end.
  return box.scrollHeight - box.clientHeight - box.scrollTop <= 1 ? 'end' : 'more';
};

/** What of the box `ref` is below its view, as it scrolls and as its place changes; and what it does on a scroll. */
export const useBelow = (ref: RefObject<HTMLElement | null>): readonly [below: Below, look: () => void] => {
  const [below, setBelow] = useState<Below>('none');
  const look = useCallback((): void => {
    if (ref.current !== null) {
      setBelow(belowOf(ref.current));
    }
  }, [ref]);

  useEffect(() => {
    const box = ref.current;

    if (box === null || typeof ResizeObserver === 'undefined') {
      return;
    }
    const observer = new ResizeObserver(look);

    observer.observe(box);

    return (): void => {
      observer.disconnect();
    };
  }, [look, ref]);

  return [below, look];
};
