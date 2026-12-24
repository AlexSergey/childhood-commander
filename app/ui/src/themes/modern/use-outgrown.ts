import { type RefObject, useCallback, useEffect, useState } from 'react';

/**
 * Whether the box `ref` is larger than its place, so that it is to be a stop of Tab for the keys to scroll it, and what
 * it does when it loses the focus. It keeps the focus that it has though it comes to fit: without, the keys would go
 * nowhere. `isLarger` stays the same function.
 */
export const useOutgrown = (
  ref: RefObject<HTMLElement | null>,
  isLarger: (box: HTMLElement) => boolean,
): readonly [isStop: boolean, onBlur: () => void] => {
  const [isStop, setIsStop] = useState(false);

  useEffect(() => {
    const box = ref.current;

    if (box === null || typeof ResizeObserver === 'undefined') {
      return;
    }
    // Told at first, and as the window or what is drawn of the box changes.
    const observer = new ResizeObserver(() => {
      setIsStop(isLarger(box) || box === document.activeElement);
    });

    observer.observe(box);

    return (): void => {
      observer.disconnect();
    };
  }, [isLarger, ref]);

  const onBlur = useCallback((): void => {
    setIsStop(ref.current !== null && isLarger(ref.current));
  }, [isLarger, ref]);

  return [isStop, onBlur];
};
